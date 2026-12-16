//! Paragraph measurement, word/character wrapping, ellipsis truncation, and unified cosmic-text spans.


use iced::advanced::text::{self as adv_text, Paragraph};
use iced::alignment;
use iced::font::Font;
use iced::{Pixels, Size};

use iss_core::storage::SmallCopyCow;
use iss_core::values::FontFeatureTag;
use iss_core::{FontSmoothing, TextAlign};

use super::extended::{PlacedSpan, SpanExtra};
use super::shaper::shape_raw_text_buffer;

pub(crate) type MeasureWidthEntry = (&'static str, Font, u32, u8, u32, String, f32, u64);

pub(crate) const MEASURE_WIDTH_CACHE_CAP: usize = 2048;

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

/// Bundled line-wrapping and glyph-measurement parameters for [`wrap_paragraph`],
/// [`truncate_line_with_ellipsis`], and [`measure_str_width`].
#[derive(Debug, Clone)]
pub(super) struct WrapConfig {
    pub(super) allow_wrap: bool,
    pub(super) break_all: bool,
    pub(super) break_word: bool,
    pub(super) hyphens_manual: bool,
    pub(super) hyphens_auto: bool,
    pub(super) preserve_spaces: bool,
    pub(super) break_spaces: bool,
    pub(super) font: Font,
    pub(super) size: f32,
    pub(super) line_height: adv_text::LineHeight,
    pub(super) tracking_px: f32,
    pub(super) word_spacing_px: f32,
    pub(super) tabular_nums: bool,
    pub(super) smoothing: Option<FontSmoothing>,
    pub(super) features: SmallCopyCow<FontFeatureTag, 4>,
}

impl WrapConfig {
    #[inline]
    fn needs_raw_shaper(&self) -> bool {
        self.tracking_px.abs() >= 1e-4
            || self.tabular_nums
            || self.smoothing.is_some()
            || !self.features.is_empty()
    }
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
        shaping: adv_text::Shaping::Advanced,
        wrapping: adv_text::Wrapping::None,
    });
    let w = p.min_width();
    (w, p)
}

pub(crate) fn measure_str_plain_width<P: Paragraph<Font = Font>>(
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
    if let Some(hit) = crate::frame_context::FrameContext::with(|ctx| {
        let mut map = ctx.measure_width_cache.borrow_mut();
        map.get_mut(&h).and_then(|e| {
            if e.0 == p_name
                && e.1 == font
                && e.2 == size_bits
                && e.3 == lh_tag
                && e.4 == lh_bits
                && e.5 == s
            {
                let tick = ctx.measure_width_tick.get().wrapping_add(1);
                ctx.measure_width_tick.set(tick);
                e.7 = tick;
                Some(e.6)
            } else {
                None
            }
        })
    }) {
        return hit;
    }
    let (w, _) = measure_str_plain::<P>(s, font, size, line_height);
    crate::frame_context::FrameContext::with(|ctx| {
        let mut map = ctx.measure_width_cache.borrow_mut();
        if map.len() >= MEASURE_WIDTH_CACHE_CAP {
            let mut ticks: Vec<u64> = map.values().map(|e| e.7).collect();
            let half = ticks.len() / 2;
            let (_, &mut cutoff, _) = ticks.select_nth_unstable(half);
            map.retain(|_, e| e.7 > cutoff);
            if map.len() >= MEASURE_WIDTH_CACHE_CAP {
                map.retain(|_, e| e.7 >= cutoff);
                while map.len() >= MEASURE_WIDTH_CACHE_CAP {
                    if let Some(&k) = map.keys().next() {
                        map.remove(&k);
                    } else {
                        break;
                    }
                }
            }
        }
        let tick = ctx.measure_width_tick.get().wrapping_add(1);
        ctx.measure_width_tick.set(tick);
        map.insert(
            h,
            (p_name, font, size_bits, lh_tag, lh_bits, s.to_owned(), w, tick),
        );
    });
    w
}

pub(super) fn measure_str_width<P: Paragraph<Font = Font>>(s: &str, cfg: &WrapConfig) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    let word_delta = if cfg.word_spacing_px.abs() > 1e-4 {
        (s.bytes().filter(|&b| b == b' ').count() as f32) * cfg.word_spacing_px
    } else {
        0.0
    };
    if cfg.needs_raw_shaper() {
        let raw = shape_raw_text_buffer(
            s,
            cfg.font,
            cfg.size,
            cfg.line_height,
            cfg.tracking_px,
            Size::new(f32::INFINITY, f32::INFINITY),
            adv_text::Wrapping::None,
            adv_text::Alignment::Left,
            alignment::Vertical::Top,
            cfg.smoothing,
            cfg.features.as_slice(),
        );
        return (raw.min_bounds.width + word_delta).max(0.0);
    }
    let base_w = measure_str_plain_width::<P>(s, cfg.font, cfg.size, cfg.line_height);
    if cfg.tracking_px.abs() < 1e-4 {
        return (base_w + word_delta).max(0.0);
    }
    let n = s.chars().count();
    if n > 1 {
        (base_w + cfg.tracking_px * ((n - 1) as f32) + word_delta).max(0.0)
    } else {
        (base_w + word_delta).max(0.0)
    }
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
    wrap_paragraph_with_floats::<P>(raw, max_w, first_indent, cfg, None)
}

/// Like [`wrap_paragraph`], optionally consulting active scoped [`crate::frame_context::FloatExclusionList`]
/// bands `(exclusions, start_y, line_h_px)` line by line so lines wrap around floats and widen
/// back to full container width below the float bottom.
pub(super) fn wrap_paragraph_with_floats<P: Paragraph<Font = Font>>(
    raw: &str,
    max_w: f32,
    first_indent: f32,
    cfg: &WrapConfig,
    float_ctx: Option<(&crate::frame_context::FloatExclusionList, f32, f32)>,
) -> Vec<(String, f32, f32)> {
    let measure = |s: &str| measure_str_width::<P>(s, cfg);

    let band_for = |idx: usize| -> (f32, f32) {
        let base_indent = if idx == 0 { first_indent } else { 0.0 };
        if let Some((excl, y_start, line_h)) = float_ctx
            && max_w.is_finite()
        {
            let y0 = y_start + (idx as f32) * line_h;
            let (lx, rx) = excl.band_edges(y0, y0 + line_h, max_w);
            let ind = lx + base_indent;
            let avail = (rx - ind).max(1.0);
            (ind, avail)
        } else {
            let avail = (max_w - base_indent).max(1.0);
            (base_indent, avail)
        }
    };

    if !cfg.allow_wrap || !max_w.is_finite() {
        let clean = strip_soft_hyphens(raw);
        let w = measure(&clean);
        let (ind0, _) = band_for(0);
        return vec![(clean, w, ind0)];
    }

    {
        let (ind0, avail0) = band_for(0);
        let clean_all = strip_soft_hyphens(raw);
        let trimmed_all = if cfg.preserve_spaces {
            clean_all
        } else {
            clean_all.trim_end_matches(' ').to_owned()
        };
        let full_w = measure(&trimmed_all);
        if full_w <= avail0 + 0.25 {
            return vec![(trimmed_all, full_w, ind0)];
        }
    }

    let mut out: Vec<(String, f32, f32)> = Vec::new();
    let mut cur_line = String::new();
    let mut line_idx = 0usize;

    let indent_for = |idx: usize| -> f32 { band_for(idx).0 };
    let avail_for = |idx: usize| -> f32 { band_for(idx).1 };

    if cfg.break_all {
        let clean = strip_soft_hyphens(raw);
        for ch in clean.chars() {
            let prev_len = cur_line.len();
            cur_line.push(ch);
            let avail = avail_for(line_idx);
            if prev_len > 0 && measure(&cur_line) > avail + 0.25 {
                cur_line.truncate(prev_len);
                let w = measure(&cur_line);
                let ind = indent_for(line_idx);
                out.push((cur_line.clone(), w, ind));
                cur_line.clear();
                line_idx += 1;
                if ch != ' ' || cfg.preserve_spaces {
                    cur_line.push(ch);
                }
            }
        }
        let w = measure(&cur_line);
        let ind = indent_for(line_idx);
        out.push((cur_line, w, ind));
        return out;
    }

    let mut tokens: Vec<&str> = Vec::new();
    let mut tok_start: Option<usize> = None;
    let mut in_space = false;
    for (idx, ch) in raw.char_indices() {
        let is_sp = ch == ' ';
        match tok_start {
            None => {
                tok_start = Some(idx);
                in_space = is_sp;
            }
            Some(start) if is_sp != in_space => {
                tokens.push(&raw[start..idx]);
                tok_start = Some(idx);
                in_space = is_sp;
            }
            Some(_) => {}
        }
    }
    if let Some(start) = tok_start {
        tokens.push(&raw[start..]);
    }
    if tokens.is_empty() {
        return vec![(String::new(), 0.0, indent_for(0))];
    }

    let mut i = 0usize;
    let mut pending_tok: Option<&str> = None;
    while pending_tok.is_some() || i < tokens.len() {
        let from_pending = pending_tok.is_some();
        let tok = match pending_tok.take() {
            Some(p) => p,
            None => {
                let t = tokens[i];
                i += 1;
                t
            }
        };
        let is_sp = tok.starts_with(' ');
        if is_sp && cur_line.is_empty() && !cfg.preserve_spaces {
            continue;
        }
        let prev_len = cur_line.len();
        if tok.contains('\u{00AD}') {
            for part in tok.split('\u{00AD}') {
                cur_line.push_str(part);
            }
        } else {
            cur_line.push_str(tok);
        }
        let avail = avail_for(line_idx);

        if measure(&cur_line) <= avail + 0.25 {
            continue;
        }
        cur_line.truncate(prev_len);

        if is_sp {
            if !cfg.preserve_spaces {
                let trimmed = cur_line.trim_end_matches(' ').to_owned();
                let w = measure(&trimmed);
                let ind = indent_for(line_idx);
                out.push((trimmed, w, ind));
                cur_line.clear();
                line_idx += 1;
                continue;
            }
            if cfg.break_spaces {
                let mut rem = tok;
                while !rem.is_empty() {
                    let cur_avail = avail_for(line_idx);
                    let mut fit_bytes = 0usize;
                    for (b_idx, ch) in rem.char_indices() {
                        let next_end = b_idx + ch.len_utf8();
                        let trial_len = cur_line.len();
                        cur_line.push_str(&rem[..next_end]);
                        let fits = measure(&cur_line) <= cur_avail + 0.25;
                        cur_line.truncate(trial_len);
                        if fits {
                            fit_bytes = next_end;
                        } else {
                            break;
                        }
                    }
                    if fit_bytes == 0 && cur_line.is_empty() {
                        fit_bytes = rem.chars().next().map_or(rem.len(), char::len_utf8);
                    }
                    if fit_bytes > 0 {
                        cur_line.push_str(&rem[..fit_bytes]);
                        rem = &rem[fit_bytes..];
                    }
                    if !rem.is_empty() {
                        let w = measure(&cur_line);
                        let ind = indent_for(line_idx);
                        out.push((cur_line.clone(), w, ind));
                        cur_line.clear();
                        line_idx += 1;
                    }
                }
                continue;
            }
            if !cur_line.is_empty() {
                let w = measure(&cur_line);
                let ind = indent_for(line_idx);
                out.push((cur_line.clone(), w, ind));
                cur_line.clear();
                line_idx += 1;
            } else {
                let w = measure(tok);
                let ind = indent_for(line_idx);
                out.push((tok.to_owned(), w, ind));
                line_idx += 1;
            }
            continue;
        }

        let allow_shy_here =
            (cfg.hyphens_manual || (cfg.hyphens_auto && cur_line.is_empty())) && tok.contains('\u{00AD}');
        if allow_shy_here {
            let mut best_split: Option<usize> = None;
            let mut prev_seg_start = 0usize;
            let base_len = cur_line.len();
            for (shy_pos, _) in tok.match_indices('\u{00AD}') {
                cur_line.push_str(&tok[prev_seg_start..shy_pos]);
                prev_seg_start = shy_pos + '\u{00AD}'.len_utf8();
                let len_before_hyphen = cur_line.len();
                cur_line.push('-');
                if measure(&cur_line) <= avail + 0.25 {
                    best_split = Some(shy_pos);
                    cur_line.truncate(len_before_hyphen);
                } else {
                    break;
                }
            }
            cur_line.truncate(base_len);
            if let Some(split_pos) = best_split {
                for part in tok[..split_pos].split('\u{00AD}') {
                    cur_line.push_str(part);
                }
                cur_line.push('-');
                let w = measure(&cur_line);
                let ind = indent_for(line_idx);
                out.push((cur_line.clone(), w, ind));
                cur_line.clear();
                line_idx += 1;
                let remainder = &tok[split_pos + '\u{00AD}'.len_utf8()..];
                if !remainder.is_empty() {
                    pending_tok = Some(remainder);
                }
                continue;
            }
        }

        if !cur_line.is_empty() {
            let flushed = if cfg.preserve_spaces {
                let s = cur_line.clone();
                cur_line.clear();
                s
            } else {
                let t = cur_line.trim_end_matches(' ').to_owned();
                cur_line.clear();
                t
            };
            let w = measure(&flushed);
            let ind = indent_for(line_idx);
            out.push((flushed, w, ind));
            line_idx += 1;
            if from_pending {
                pending_tok = Some(tok);
            } else {
                i -= 1;
            }
            continue;
        }

        if cfg.break_word {
            for part in tok.split('\u{00AD}') {
                for ch in part.chars() {
                    let prev_char_len = cur_line.len();
                    cur_line.push(ch);
                    let av = avail_for(line_idx);
                    if prev_char_len > 0 && measure(&cur_line) > av + 0.25 {
                        cur_line.truncate(prev_char_len);
                        let w = measure(&cur_line);
                        let ind = indent_for(line_idx);
                        out.push((cur_line.clone(), w, ind));
                        cur_line.clear();
                        line_idx += 1;
                        cur_line.push(ch);
                    }
                }
            }
        } else if tok.contains('\u{00AD}') {
            for part in tok.split('\u{00AD}') {
                cur_line.push_str(part);
            }
        } else {
            cur_line.push_str(tok);
        }
    }

    if !cur_line.is_empty() || out.is_empty() {
        let flushed = if cfg.preserve_spaces {
            cur_line
        } else {
            cur_line.trim_end_matches(' ').to_owned()
        };
        let w = measure(&flushed);
        let ind = indent_for(line_idx);
        out.push((flushed, w, ind));
    }
    out
}

/// Knuth-Plass-style dynamic-programming line breaker for CSS `text-wrap: pretty`.
///
/// Minimizes squared raggedness across lines while heavily penalizing single-word orphan last
/// lines, without increasing total line count above greedy wrapping.
pub(super) fn wrap_paragraph_pretty<P: Paragraph<Font = Font>>(
    raw: &str,
    max_w: f32,
    first_indent: f32,
    cfg: &WrapConfig,
    greedy: &[(String, f32, f32)],
) -> Option<Vec<(String, f32, f32)>> {
    if !cfg.allow_wrap || !max_w.is_finite() || cfg.preserve_spaces || cfg.break_all {
        return None;
    }
    let greedy_lines = greedy.len();
    if !(2..=8).contains(&greedy_lines) {
        return None;
    }
    let clean = strip_soft_hyphens(raw);
    let words: Vec<&str> = clean.split(' ').filter(|w| !w.is_empty()).collect();
    let n = words.len();
    if !(3..=48).contains(&n) {
        return None;
    }
    let measure = |s: &str| measure_str_width::<P>(s, cfg);
    let space_w = measure(" ");
    let word_w: Vec<f32> = words.iter().map(|w| measure(w)).collect();
    // If any single word overflows the line, defer to greedy (which handles break-word/hyphens).
    if word_w.iter().any(|&w| w > max_w + 0.25) {
        return None;
    }

    // `dp[k][j]` = minimum penalty to wrap `words[0..j]` into exactly `k` lines (`k <= greedy_lines`).
    let inf = f64::INFINITY;
    let mut dp = vec![vec![inf; n + 1]; greedy_lines + 1];
    let mut prev = vec![vec![0usize; n + 1]; greedy_lines + 1];
    dp[0][0] = 0.0;

    let orphan_penalty = (f64::from(max_w) * 1.15).powi(2);

    for k in 1..=greedy_lines {
        let ind = if k == 1 { first_indent } else { 0.0 };
        let avail = (max_w - ind).max(1.0);
        for i in 0..n {
            if !dp[k - 1][i].is_finite() {
                continue;
            }
            let mut line_w = 0.0_f32;
            for j in (i + 1)..=n {
                if j == i + 1 {
                    line_w = word_w[j - 1];
                } else {
                    line_w += space_w + word_w[j - 1];
                }
                if line_w > avail + 0.25 {
                    break;
                }
                let slack = f64::from((avail - line_w).max(0.0));
                let cost = if j == n {
                    if j - i == 1 {
                        orphan_penalty + (slack * 0.25).powi(2)
                    } else {
                        (slack * 0.20).powi(2)
                    }
                } else {
                    slack.powi(2)
                };
                let total = dp[k - 1][i] + cost;
                if total < dp[k][j] {
                    dp[k][j] = total;
                    prev[k][j] = i;
                }
            }
        }
    }

    let mut best_k = 0usize;
    let mut best_cost = inf;
    for (k, row) in dp.iter().enumerate().take(greedy_lines + 1).skip(1) {
        if row[n] < best_cost {
            best_cost = row[n];
            best_k = k;
        }
    }
    if best_k == 0 || !best_cost.is_finite() {
        return None;
    }

    let mut ranges: Vec<(usize, usize)> = Vec::with_capacity(best_k);
    let mut cur = n;
    for k in (1..=best_k).rev() {
        let start = prev[k][cur];
        ranges.push((start, cur));
        cur = start;
    }
    ranges.reverse();

    let mut out = Vec::with_capacity(ranges.len());
    for (line_idx, (s, e)) in ranges.into_iter().enumerate() {
        let line = words[s..e].join(" ");
        let w = measure(&line);
        let ind = if line_idx == 0 { first_indent } else { 0.0 };
        out.push((line, w, ind));
    }
    Some(out)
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

/// Splits a line into per-character spans strictly for `bg-clip-text` gradient sampling.
fn build_gradient_char_spans<P: Paragraph<Font = Font>>(
    line_text: &str,
    cfg: &WrapConfig,
) -> Vec<PlacedSpan<P>> {
    let mut spans = Vec::with_capacity(line_text.chars().count());
    let mut cx = 0.0_f32;
    let total = line_text.chars().count();
    for (idx, ch) in line_text.chars().enumerate() {
        let mut buf = [0u8; 4];
        let cs = ch.encode_utf8(&mut buf);
        let (cw, cp) = measure_str_plain::<P>(cs, cfg.font, cfg.size, cfg.line_height);
        spans.push(PlacedSpan {
            x_offset: cx,
            y_offset: 0.0,
            para: cp,
            raw_buf: None,
            color_override: None,
            bg_box: None,
            extra: SpanExtra::None,
        });
        cx += cw;
        if idx + 1 < total {
            cx += cfg.tracking_px;
        }
    }
    spans
}

pub(super) fn build_line_spans<P: Paragraph<Font = Font>>(
    line_text: &str,
    is_last_in_paragraph: bool,
    avail_w: f32,
    text_align: TextAlign,
    per_char: bool,
    supports_raw_text: bool,
    cfg: &WrapConfig,
) -> Vec<PlacedSpan<P>> {
    if line_text.is_empty() {
        return Vec::new();
    }

    // 1. Per-character spans only for `bg-clip-text` gradient text sampling.
    if per_char {
        return build_gradient_char_spans::<P>(line_text, cfg);
    }

    // 2. Justified multi-word non-final line.
    if text_align == TextAlign::Justify && !is_last_in_paragraph {
        let words: Vec<&str> = line_text.split_whitespace().collect();
        if words.len() >= 2 {
            let mut sum_w = 0.0_f32;
            let mut shaped_words = Vec::with_capacity(words.len());
            for w_str in &words {
                let (ww, wp, raw_buf) = if supports_raw_text {
                    let raw = shape_raw_text_buffer(
                        w_str,
                        cfg.font,
                        cfg.size,
                        cfg.line_height,
                        cfg.tracking_px,
                        Size::new(f32::INFINITY, f32::INFINITY),
                        adv_text::Wrapping::None,
                        adv_text::Alignment::Left,
                        alignment::Vertical::Top,
                        cfg.smoothing,
                        cfg.features.as_slice(),
                    );
                    let ww = if cfg.needs_raw_shaper() {
                        raw.min_bounds.width.max(0.0)
                    } else {
                        measure_str_width::<P>(w_str, cfg)
                    };
                    (ww, P::default(), Some(raw))
                } else {
                    let (_, wp) = measure_str_plain::<P>(w_str, cfg.font, cfg.size, cfg.line_height);
                    let raw_buf = cfg.needs_raw_shaper().then(|| {
                        shape_raw_text_buffer(
                            w_str,
                            cfg.font,
                            cfg.size,
                            cfg.line_height,
                            cfg.tracking_px,
                            Size::new(f32::INFINITY, f32::INFINITY),
                            adv_text::Wrapping::None,
                            adv_text::Alignment::Left,
                            alignment::Vertical::Top,
                            cfg.smoothing,
                            cfg.features.as_slice(),
                        )
                    });
                    let ww = if let Some(ref raw) = raw_buf {
                        raw.min_bounds.width.max(0.0)
                    } else {
                        wp.min_width().max(0.0)
                    };
                    (ww, wp, raw_buf)
                };
                sum_w += ww;
                shaped_words.push((ww, wp, raw_buf));
            }
            let gap = ((avail_w - sum_w) / ((words.len() - 1) as f32)).max(0.0);
            let mut spans = Vec::with_capacity(shaped_words.len());
            let mut cx = 0.0_f32;
            for (ww, wp, raw_buf) in shaped_words {
                spans.push(PlacedSpan {
                    x_offset: cx,
                    y_offset: 0.0,
                    para: wp,
                    raw_buf,
                    color_override: None,
                    bg_box: None,
                    extra: SpanExtra::None,
                });
                cx += ww + gap;
            }
            return spans;
        }
    }

    // 2.5. Non-zero CSS `word-spacing`: split at `' '` boundaries while shaping each word in full
    //      through HarfBuzz/cosmic-text so intra-word GPOS kerning & OpenType features stay intact.
    if cfg.word_spacing_px.abs() > 1e-4 && line_text.contains(' ') {
        let mut word_cfg = cfg.clone();
        word_cfg.word_spacing_px = 0.0;
        let base_sp_w = measure_str_width::<P>(" ", &word_cfg);
        let step_sp_w = (base_sp_w + cfg.word_spacing_px).max(0.0);
        let mut spans = Vec::new();
        let mut cx = 0.0_f32;
        for (idx, word) in line_text.split(' ').enumerate() {
            if idx > 0 {
                cx += step_sp_w;
            }
            if word.is_empty() {
                continue;
            }
            let (ww, wp, raw_buf) = if supports_raw_text {
                let raw = shape_raw_text_buffer(
                    word,
                    cfg.font,
                    cfg.size,
                    cfg.line_height,
                    cfg.tracking_px,
                    Size::new(f32::INFINITY, f32::INFINITY),
                    adv_text::Wrapping::None,
                    adv_text::Alignment::Left,
                    alignment::Vertical::Top,
                    cfg.smoothing,
                    cfg.features.as_slice(),
                );
                let ww = if word_cfg.needs_raw_shaper() {
                    raw.min_bounds.width.max(0.0)
                } else {
                    measure_str_width::<P>(word, &word_cfg)
                };
                (ww, P::default(), Some(raw))
            } else {
                let (_, wp) = measure_str_plain::<P>(word, cfg.font, cfg.size, cfg.line_height);
                let raw = shape_raw_text_buffer(
                    word,
                    cfg.font,
                    cfg.size,
                    cfg.line_height,
                    cfg.tracking_px,
                    Size::new(f32::INFINITY, f32::INFINITY),
                    adv_text::Wrapping::None,
                    adv_text::Alignment::Left,
                    alignment::Vertical::Top,
                    cfg.smoothing,
                    cfg.features.as_slice(),
                );
                let ww = if word_cfg.needs_raw_shaper() {
                    raw.min_bounds.width.max(0.0)
                } else {
                    wp.min_width().max(0.0)
                };
                (ww, wp, Some(raw))
            };
            spans.push(PlacedSpan {
                x_offset: cx,
                y_offset: 0.0,
                para: wp,
                raw_buf,
                color_override: None,
                bg_box: None,
                extra: SpanExtra::None,
            });
            cx += ww;
        }
        return spans;
    }

    // 3. Unified single-span line shaped directly by `cosmic-text 0.15` (preserving GPOS kerning,
    //    `Attrs::letter_spacing`, and OpenType `tnum` / font features with zero duplicate shaping).
    let p = if supports_raw_text {
        P::default()
    } else {
        measure_str_plain::<P>(line_text, cfg.font, cfg.size, cfg.line_height).1
    };
    let raw_buf = Some(shape_raw_text_buffer(
        line_text,
        cfg.font,
        cfg.size,
        cfg.line_height,
        cfg.tracking_px,
        Size::new(f32::INFINITY, f32::INFINITY),
        adv_text::Wrapping::None,
        adv_text::Alignment::Left,
        alignment::Vertical::Top,
        cfg.smoothing,
        cfg.features.as_slice(),
    ));
    vec![PlacedSpan {
        x_offset: 0.0,
        y_offset: 0.0,
        para: p,
        raw_buf,
        color_override: None,
        bg_box: None,
        extra: SpanExtra::None,
    }]
}
