//! Milestone 8 Typography & List widgets for ISS:
//! - [`IssText`]: dual-path text widget preserving the zero-overhead native Iced `Text` fast path
//!   when no extended typography features are active, and providing exact Chromium-parity layout
//!   and rendering for `text-decoration-*` (solid/double/dotted/dashed/wavy + thickness + offset),
//!   `tracking-*` (`letter-spacing`), `tabular-nums`, `line-clamp-*`, `truncate` / `text-ellipsis` /
//!   `text-clip`, `text-transform`, `whitespace-*`, `tab-size-*`, `indent-*`, `text-wrap`,
//!   `word-break`, `overflow-wrap`, `hyphens`, `text-align: justify`, `vertical-align`, and `content-*`.
//! - [`IssList`]: CSS list container (`list_tw`) supporting `list-disc`, `list-decimal`, `list-none`,
//!   `list-[...]`, `list-inside`, and `list-outside` markers matching Chromium.

use std::borrow::Cow;
use std::cell::Cell;
use std::sync::{Mutex, OnceLock};

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::text::{self as adv_text, Paragraph};
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::Widget;
use iced::alignment;
use iced::border::{Border, Radius};
use iced::font::{Family, Font, Stretch, Style as FontIcedStyle, Weight};
use iced::widget::{text, Text};
use iced::{mouse, Background, Color, Element, Length, Pixels, Point, Rectangle, Shadow, Size};

use iss_core::{
    BgClip, ColdBackground, ColdEffects, ContentValue, DecorationColor, FeatureFlags, FontFamily,
    FontStretch, FontStyle, FontVariantNumeric, FontWeight, Hyphens, IssLength, LetterSpacing,
    LineClamp, LineHeight, ListStylePosition, ListStyleType, OverflowWrap, StyleRef, TextAlign,
    TextDecorationLine, TextDecorationStyle, TextDecorationThickness, TextOverflow, TextTransform,
    TextUnderlineOffset, TextWrap, WhiteSpace, WordBreak,
};

use crate::to_iced_color;

thread_local! {
    /// Active first-line indent injected by [`IssList`] when `list-style-position: inside` is used.
    static LIST_INSIDE_FIRST_LINE_INDENT: Cell<f32> = const { Cell::new(0.0) };
}

struct ListInsideIndentGuard(f32);

impl ListInsideIndentGuard {
    fn push(indent: f32) -> Self {
        let prev = LIST_INSIDE_FIRST_LINE_INDENT.with(|c| {
            let p = c.get();
            c.set(indent);
            p
        });
        Self(prev)
    }
}

impl Drop for ListInsideIndentGuard {
    fn drop(&mut self) {
        LIST_INSIDE_FIRST_LINE_INDENT.with(|c| c.set(self.0));
    }
}

#[inline]
fn current_list_inside_indent() -> f32 {
    LIST_INSIDE_FIRST_LINE_INDENT.with(Cell::get)
}

/// Process-wide deduplicated interner for custom runtime font family names (`font-[...]`).
fn intern_font_name(name: &str) -> &'static str {
    match name {
        "Inter" => return "Inter",
        "Liberation Serif" => return "Liberation Serif",
        "Liberation Mono" => return "Liberation Mono",
        "Liberation Sans" => return "Liberation Sans",
        "Georgia" => return "Georgia",
        "Times New Roman" => return "Times New Roman",
        "Arial" => return "Arial",
        "Helvetica" => return "Helvetica",
        "Courier New" => return "Courier New",
        _ => {}
    }
    static INTERNED: OnceLock<Mutex<Vec<&'static str>>> = OnceLock::new();
    let lock = INTERNED.get_or_init(|| Mutex::new(Vec::new()));
    let mut guard = lock.lock().expect("lock font interner");
    if let Some(&existing) = guard.iter().find(|&&s| s == name) {
        return existing;
    }
    let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
    guard.push(leaked);
    leaked
}

/// Converts a [`FontWeight`] into an [`iced::font::Weight`].
#[inline]
pub fn to_iced_weight(w: FontWeight) -> Weight {
    match w {
        FontWeight::Thin => Weight::Thin,
        FontWeight::ExtraLight => Weight::ExtraLight,
        FontWeight::Light => Weight::Light,
        FontWeight::Normal => Weight::Normal,
        FontWeight::Medium => Weight::Medium,
        FontWeight::Semibold => Weight::Semibold,
        FontWeight::Bold => Weight::Bold,
        FontWeight::ExtraBold => Weight::ExtraBold,
        FontWeight::Black => Weight::Black,
        FontWeight::Custom(n) => {
            if n <= 150 {
                Weight::Thin
            } else if n <= 250 {
                Weight::ExtraLight
            } else if n <= 350 {
                Weight::Light
            } else if n <= 450 {
                Weight::Normal
            } else if n <= 550 {
                Weight::Medium
            } else if n <= 650 {
                Weight::Semibold
            } else if n <= 750 {
                Weight::Bold
            } else if n <= 850 {
                Weight::ExtraBold
            } else {
                Weight::Black
            }
        }
    }
}

/// Converts a [`FontFamily`] into an [`iced::font::Family`].
#[inline]
pub fn to_iced_family(f: FontFamily) -> Family {
    match f {
        FontFamily::Sans => Family::SansSerif,
        FontFamily::Serif => Family::Serif,
        FontFamily::Mono => Family::Monospace,
    }
}

/// Converts a [`FontStretch`] into an [`iced::font::Stretch`].
#[inline]
pub fn to_iced_stretch(s: FontStretch) -> Stretch {
    match s {
        FontStretch::UltraCondensed => Stretch::UltraCondensed,
        FontStretch::ExtraCondensed => Stretch::ExtraCondensed,
        FontStretch::Condensed => Stretch::Condensed,
        FontStretch::SemiCondensed => Stretch::SemiCondensed,
        FontStretch::Normal => Stretch::Normal,
        FontStretch::SemiExpanded => Stretch::SemiExpanded,
        FontStretch::Expanded => Stretch::Expanded,
        FontStretch::ExtraExpanded => Stretch::ExtraExpanded,
        FontStretch::UltraExpanded => Stretch::UltraExpanded,
        FontStretch::Percent(p) => {
            if p <= 56 {
                Stretch::UltraCondensed
            } else if p <= 68 {
                Stretch::ExtraCondensed
            } else if p <= 81 {
                Stretch::Condensed
            } else if p <= 93 {
                Stretch::SemiCondensed
            } else if p <= 106 {
                Stretch::Normal
            } else if p <= 118 {
                Stretch::SemiExpanded
            } else if p <= 137 {
                Stretch::Expanded
            } else if p <= 175 {
                Stretch::ExtraExpanded
            } else {
                Stretch::UltraExpanded
            }
        }
    }
}

/// Converts a [`FontStyle`] into an [`iced::font::Style`].
#[inline]
pub fn to_iced_font_style(s: FontStyle) -> FontIcedStyle {
    match s {
        FontStyle::Normal => FontIcedStyle::Normal,
        FontStyle::Italic => FontIcedStyle::Italic,
    }
}

/// Resolves the complete Iced [`Font`] (`family`, `weight`, `stretch`, `style`) for a style, if any font property is set.
pub fn resolve_iced_font(style: &StyleRef<'_>) -> Option<Font> {
    let has_any = style.font_weight().is_some()
        || style.font_family().is_some()
        || style.font_family_custom().is_some()
        || style.font_style().is_some()
        || style.font_stretch().is_some();
    if !has_any {
        return None;
    }
    let family = if let Some(custom) = style.font_family_custom() {
        let primary = custom.split(',').next().unwrap_or(custom).trim();
        let unquoted = primary
            .strip_prefix('\'')
            .and_then(|s| s.strip_suffix('\''))
            .or_else(|| primary.strip_prefix('"').and_then(|s| s.strip_suffix('"')))
            .unwrap_or(primary);
        match unquoted {
            "sans-serif" => Family::SansSerif,
            "serif" => Family::Serif,
            "monospace" => Family::Monospace,
            "cursive" => Family::Cursive,
            "fantasy" => Family::Fantasy,
            other => Family::Name(intern_font_name(other)),
        }
    } else {
        style
            .font_family()
            .map(to_iced_family)
            .unwrap_or(Family::SansSerif)
    };
    let weight = style
        .font_weight()
        .map(to_iced_weight)
        .unwrap_or(Weight::Normal);
    let stretch = style
        .font_stretch()
        .map(to_iced_stretch)
        .unwrap_or(Stretch::Normal);
    let font_style = style
        .font_style()
        .map(to_iced_font_style)
        .unwrap_or(FontIcedStyle::Normal);
    Some(Font {
        family,
        weight,
        stretch,
        style: font_style,
    })
}

/// Resolves the [`text::Wrapping`] strategy for native fast-path `Text`.
#[inline]
pub fn resolve_fast_wrapping(style: &StyleRef<'_>) -> text::Wrapping {
    if style.whitespace_nowrap()
        || style.truncate()
        || matches!(style.text_wrap(), Some(TextWrap::Nowrap))
    {
        return text::Wrapping::None;
    }
    if matches!(style.word_break(), Some(WordBreak::All)) {
        return text::Wrapping::Glyph;
    }
    if matches!(
        style.overflow_wrap(),
        Some(OverflowWrap::BreakWord | OverflowWrap::Anywhere)
    ) {
        return text::Wrapping::WordOrGlyph;
    }
    text::Wrapping::Word
}

/// Resolves horizontal alignment for Iced `Text`.
#[inline]
pub fn resolve_horizontal_align(align: Option<TextAlign>) -> alignment::Horizontal {
    match align {
        Some(TextAlign::Center) => alignment::Horizontal::Center,
        Some(TextAlign::Right | TextAlign::End) => alignment::Horizontal::Right,
        _ => alignment::Horizontal::Left,
    }
}

/// Applies CSS `text-transform` (`uppercase`, `lowercase`, `capitalize`, `none`).
pub fn apply_text_transform(input: &str, transform: Option<TextTransform>) -> String {
    match transform {
        None | Some(TextTransform::None) => input.to_owned(),
        Some(TextTransform::Uppercase) => input.to_uppercase(),
        Some(TextTransform::Lowercase) => input.to_lowercase(),
        Some(TextTransform::Capitalize) => {
            let mut out = String::with_capacity(input.len());
            let mut at_word_start = true;
            for ch in input.chars() {
                if ch.is_alphanumeric() {
                    if at_word_start {
                        for uc in ch.to_uppercase() {
                            out.push(uc);
                        }
                        at_word_start = false;
                    } else {
                        out.push(ch);
                    }
                } else {
                    out.push(ch);
                    at_word_start = true;
                }
            }
            out
        }
    }
}

/// Applies CSS `white-space` collapsing and `tab-size` expansion.
pub fn normalize_whitespace(input: &str, ws: WhiteSpace, tab_size: u8) -> String {
    match ws {
        WhiteSpace::Normal | WhiteSpace::Nowrap => {
            let mut out = String::with_capacity(input.len());
            let mut prev_space = true;
            for ch in input.chars() {
                if ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r' {
                    if !prev_space {
                        out.push(' ');
                        prev_space = true;
                    }
                } else {
                    out.push(ch);
                    prev_space = false;
                }
            }
            if out.ends_with(' ') {
                out.pop();
            }
            out
        }
        WhiteSpace::PreLine => {
            let mut lines: Vec<String> = Vec::new();
            for raw_line in input.split('\n') {
                let raw_line = raw_line.trim_end_matches('\r');
                let mut line = String::with_capacity(raw_line.len());
                let mut prev_space = true;
                for ch in raw_line.chars() {
                    if ch == ' ' || ch == '\t' {
                        if !prev_space {
                            line.push(' ');
                            prev_space = true;
                        }
                    } else {
                        line.push(ch);
                        prev_space = false;
                    }
                }
                if line.ends_with(' ') {
                    line.pop();
                }
                lines.push(line);
            }
            lines.join("\n")
        }
        WhiteSpace::Pre | WhiteSpace::PreWrap | WhiteSpace::BreakSpaces => {
            let mut out = String::with_capacity(input.len());
            let mut col: usize = 0;
            let ts = usize::from(tab_size);
            for ch in input.chars() {
                match ch {
                    '\r' => {}
                    '\n' => {
                        out.push('\n');
                        col = 0;
                    }
                    '\t' => {
                        if ts > 0 {
                            let rem = ts - (col % ts);
                            for _ in 0..rem {
                                out.push(' ');
                            }
                            col += rem;
                        }
                    }
                    other => {
                        out.push(other);
                        col += 1;
                    }
                }
            }
            out
        }
    }
}

fn apply_text_transform_cow<'a>(
    input: Cow<'a, str>,
    transform: Option<TextTransform>,
) -> Cow<'a, str> {
    match transform {
        None | Some(TextTransform::None) => input,
        _ => Cow::Owned(apply_text_transform(&input, transform)),
    }
}

fn normalize_whitespace_cow<'a>(
    input: Cow<'a, str>,
    ws: WhiteSpace,
    tab_size: u8,
) -> Cow<'a, str> {
    match ws {
        WhiteSpace::Normal | WhiteSpace::Nowrap => {
            let bytes = input.as_bytes();
            let mut needs_norm = bytes.first() == Some(&b' ') || bytes.last() == Some(&b' ');
            if !needs_norm {
                let mut prev_sp = false;
                for &b in bytes {
                    if b == b'\t' || b == b'\n' || b == b'\r' {
                        needs_norm = true;
                        break;
                    }
                    if b == b' ' {
                        if prev_sp {
                            needs_norm = true;
                            break;
                        }
                        prev_sp = true;
                    } else {
                        prev_sp = false;
                    }
                }
            }
            if !needs_norm {
                return input;
            }
            Cow::Owned(normalize_whitespace(&input, ws, tab_size))
        }
        WhiteSpace::Pre | WhiteSpace::PreWrap | WhiteSpace::BreakSpaces => {
            if !input.as_bytes().iter().any(|&b| b == b'\r' || b == b'\t') {
                return input;
            }
            Cow::Owned(normalize_whitespace(&input, ws, tab_size))
        }
        WhiteSpace::PreLine => Cow::Owned(normalize_whitespace(&input, ws, tab_size)),
    }
}

#[derive(Debug, Clone)]
struct ExtendedConfig<'a> {
    content: Cow<'a, str>,
    width: Length,
    fast_width: Length,
    height: Length,
    font_size: Option<f32>,
    line_height: Option<LineHeight>,
    font: Option<Font>,
    color: Option<Color>,
    text_align: TextAlign,
    white_space: WhiteSpace,
    truncate: bool,
    text_overflow: Option<TextOverflow>,
    text_wrap: Option<TextWrap>,
    word_break: Option<WordBreak>,
    overflow_wrap: Option<OverflowWrap>,
    hyphens: Option<Hyphens>,
    letter_spacing: Option<LetterSpacing>,
    tabular_nums: bool,
    line_clamp: Option<u16>,
    text_indent: f32,
    decoration_line: TextDecorationLine,
    decoration_color: Option<DecorationColor>,
    decoration_style: TextDecorationStyle,
    decoration_thickness: TextDecorationThickness,
    underline_offset: TextUnderlineOffset,
    clip_overflow: bool,
    fast_wrapping: text::Wrapping,
    bg_clip_gradient: Option<ColdBackground>,
    text_shadow_effects: Option<Box<ColdEffects>>,
    has_text_shadow_prop: bool,
    opacity: f32,
}

struct PlacedSpan<P: Paragraph> {
    x_offset: f32,
    para: P,
}

struct MeasuredLine<P: Paragraph> {
    width: f32,
    indent: f32,
    spans: Vec<PlacedSpan<P>>,
}

struct ExtendedState<P: Paragraph> {
    native_para: Option<P>,
    lines: Vec<MeasuredLine<P>>,
    total_size: Size,
    line_h_px: f32,
    font_sz_px: f32,
    resolved_font: Font,
    max_digit_w: f32,
    cached_max_w: f32,
    cached_inside_indent: f32,
    cached_content_hash: u64,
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

fn quick_hash(s: &str, cfg: &ExtendedConfig<'_>) -> u64 {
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

fn measure_str_plain<P: Paragraph<Font = Font>>(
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

struct ExtendedText<'a, Theme, Renderer>
where
    Theme: text::Catalog,
    Renderer: adv_text::Renderer<Font = Font>,
{
    cfg: ExtendedConfig<'a>,
    class: Theme::Class<'a>,
    _marker: std::marker::PhantomData<Renderer>,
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
    fn can_use_native_paragraph(&self, inside_indent: f32) -> bool {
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

    fn layout_lines(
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
    fn draw_decorations(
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

fn draw_styled_line<Renderer: iced::advanced::Renderer>(
    renderer: &mut Renderer,
    x: f32,
    y: f32,
    width: f32,
    thickness: f32,
    style: TextDecorationStyle,
    color: Color,
) {
    let fill_rect = |renderer: &mut Renderer, rx: f32, ry: f32, rw: f32, rh: f32| {
        if rw <= 0.0 || rh <= 0.0 {
            return;
        }
        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle {
                    x: rx,
                    y: ry,
                    width: rw,
                    height: rh,
                },
                border: Border::default(),
                shadow: Shadow::default(),
            },
            Background::Color(color),
        );
    };

    match style {
        TextDecorationStyle::Solid => {
            fill_rect(renderer, x, y, width, thickness);
        }
        TextDecorationStyle::Double => {
            let gap = thickness.max(1.0).round();
            fill_rect(renderer, x, y, width, thickness);
            fill_rect(renderer, x, y + thickness + gap, width, thickness);
        }
        TextDecorationStyle::Dotted => {
            let dot = thickness.max(1.0);
            let step = (dot * 2.0).max(2.5);
            let mut cx = x;
            while cx < x + width {
                let dw = dot.min(x + width - cx);
                fill_rect(renderer, cx, y, dw, thickness);
                cx += step;
            }
        }
        TextDecorationStyle::Dashed => {
            let dash = (thickness * 3.0).max(4.0);
            let gap = (thickness * 2.0).max(3.0);
            let step = dash + gap;
            let mut cx = x;
            while cx < x + width {
                let dw = dash.min(x + width - cx);
                fill_rect(renderer, cx, y, dw, thickness);
                cx += step;
            }
        }
        TextDecorationStyle::Wavy => {
            let amp = (thickness * 0.95).clamp(1.2, 2.5);
            let period = (amp * 4.5).max(6.0);
            let center_y = y + amp + 0.5;
            let mut offset = 0.0_f32;
            while offset < width {
                let phase = (offset / period) * core::f32::consts::TAU;
                let dy = phase.sin() * amp;
                let sw = 1.0_f32.min(width - offset);
                fill_rect(renderer, x + offset, center_y + dy, sw, thickness.max(1.0));
                offset += 1.0;
            }
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for ExtendedText<'a, Theme, Renderer>
where
    Theme: text::Catalog,
    Renderer: adv_text::Renderer<Font = Font> + 'static,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ExtendedState<Renderer::Paragraph>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ExtendedState::<Renderer::Paragraph>::default())
    }

    fn size(&self) -> Size<Length> {
        let w = if self.can_use_native_paragraph(0.0) {
            self.cfg.fast_width
        } else {
            self.cfg.width
        };
        Size::new(w, self.cfg.height)
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let inside_indent = current_list_inside_indent();
        let state = tree
            .state
            .downcast_mut::<ExtendedState<Renderer::Paragraph>>();
        self.layout_lines(state, renderer, limits, inside_indent)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        defaults: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let state = tree
            .state
            .downcast_ref::<ExtendedState<Renderer::Paragraph>>();
        let tstyle = theme.style(&self.class);
        let color = self.cfg.color.or(tstyle.color).unwrap_or(defaults.text_color);
        let text_shadows = self
            .cfg
            .text_shadow_effects
            .as_deref()
            .map(|ef| crate::effects::resolve_text_shadow_layers(ef, color, self.cfg.opacity))
            .unwrap_or_default();

        let base_text_hash = if !text_shadows.is_empty() {
            quick_hash(&self.cfg.content, &self.cfg)
        } else {
            0
        };

        // Native single-paragraph fast mode (100.00% bit-identical to `iced::widget::Text::draw`).
        if let Some(ref para) = state.native_para {
            let x = match para.horizontal_alignment() {
                alignment::Horizontal::Left => bounds.x,
                alignment::Horizontal::Center => bounds.center_x(),
                alignment::Horizontal::Right => bounds.x + bounds.width,
            };
            let y = match para.vertical_alignment() {
                alignment::Vertical::Top => bounds.y,
                alignment::Vertical::Center => bounds.center_y(),
                alignment::Vertical::Bottom => bounds.y + bounds.height,
            };
            if !text_shadows.is_empty() {
                crate::effects::draw_paragraph_text_shadow(
                    renderer,
                    para,
                    Point::new(x, y),
                    *viewport,
                    base_text_hash,
                    &text_shadows,
                );
            }
            renderer.fill_paragraph(para, Point::new(x, y), color, *viewport);
            return;
        }

        let clip_bounds = if self.cfg.clip_overflow || self.cfg.truncate {
            match bounds.intersection(viewport) {
                Some(r) => r,
                None => return,
            }
        } else {
            *viewport
        };

        let text_y_cal = if state.line_h_px - state.font_sz_px * 1.21 >= 2.5 {
            -1.0
        } else {
            0.0
        };

        let draw_lines = |renderer: &mut Renderer, clip: Rectangle| {
            for (idx, line) in state.lines.iter().enumerate() {
                let avail_w = (bounds.width - line.indent).max(0.0);
                let align_x = match self.cfg.text_align {
                    TextAlign::Center => ((avail_w - line.width) * 0.5).max(0.0),
                    TextAlign::Right | TextAlign::End => (avail_w - line.width).max(0.0),
                    _ => 0.0,
                };
                let lx = bounds.x + line.indent + align_x;
                let ly = bounds.y + (idx as f32) * state.line_h_px;
                let ty = ly + text_y_cal;
                for (span_idx, span) in line.spans.iter().enumerate() {
                    let span_color = if let Some(ref cb) = self.cfg.bg_clip_gradient {
                        if color.a < 0.999 {
                            let sx = lx + span.x_offset + span.para.min_width() * 0.5;
                            let sy = ly + state.line_h_px * 0.5;
                            let g = crate::backgrounds::sample_bg_gradient_color(
                                cb,
                                bounds,
                                sx,
                                sy,
                                self.cfg.opacity,
                            );
                            if color.a < 0.001 {
                                g
                            } else {
                                let inv = 1.0 - color.a;
                                let out_a = (color.a + g.a * inv).clamp(0.0, 1.0);
                                if out_a <= 1e-6 {
                                    Color::TRANSPARENT
                                } else {
                                    Color::from_rgba(
                                        (color.r * color.a + g.r * g.a * inv) / out_a,
                                        (color.g * color.a + g.g * g.a * inv) / out_a,
                                        (color.b * color.a + g.b * g.a * inv) / out_a,
                                        out_a,
                                    )
                                }
                            }
                        } else {
                            color
                        }
                    } else {
                        color
                    };
                    if !text_shadows.is_empty() {
                        let span_hash = base_text_hash
                            ^ ((idx as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))
                            ^ ((span_idx as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9));
                        crate::effects::draw_paragraph_text_shadow(
                            renderer,
                            &span.para,
                            Point::new(lx + span.x_offset, ty),
                            clip,
                            span_hash,
                            &text_shadows,
                        );
                    }
                    renderer.fill_paragraph(
                        &span.para,
                        Point::new(lx + span.x_offset, ty),
                        span_color,
                        clip,
                    );
                }
                self.draw_decorations(
                    renderer,
                    lx,
                    ly,
                    line.width,
                    state.font_sz_px,
                    state.line_h_px,
                    color,
                );
            }
        };

        if self.cfg.clip_overflow || self.cfg.truncate {
            renderer.with_layer(clip_bounds, |renderer| {
                draw_lines(renderer, clip_bounds);
            });
        } else {
            draw_lines(renderer, clip_bounds);
        }
    }
}

enum IssTextInner<'a, Theme, Renderer>
where
    Theme: text::Catalog,
    Renderer: adv_text::Renderer<Font = Font>,
{
    Fast(Text<'a, Theme, Renderer>),
    Extended(ExtendedText<'a, Theme, Renderer>),
    Hidden(crate::layout_m5::IssHidden),
}

/// Dual-path ISS text widget returned by [`crate::text_tw`].
///
/// Takes the zero-overhead native Iced [`Text`] fast path when no extended typography
/// features are active, and switches to [`ExtendedText`] automatically for decorations,
/// letter-spacing, tabular numerals, line-clamp, whitespace transforms, text-transform,
/// text-indent, tab-size, hyphens, justify, vertical-align, and custom content.
pub struct IssText<'a, Theme = iced::Theme, Renderer = iced::Renderer>
where
    Theme: text::Catalog,
    Renderer: adv_text::Renderer<Font = Font>,
{
    inner: IssTextInner<'a, Theme, Renderer>,
}

impl<'a, Theme, Renderer> IssText<'a, Theme, Renderer>
where
    Theme: text::Catalog + 'a,
    Theme::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: adv_text::Renderer<Font = Font>,
{
    pub(crate) fn from_style(
        content: impl text::IntoFragment<'a>,
        style: &StyleRef<'_>,
    ) -> Self {
        Self::from_style_opts(content, style, false)
    }

    pub(crate) fn from_style_list_item(
        content: impl text::IntoFragment<'a>,
        style: &StyleRef<'_>,
    ) -> Self {
        Self::from_style_opts(content, style, true)
    }

    pub(crate) fn from_style_forced_extended(
        content: impl text::IntoFragment<'a>,
        style: &StyleRef<'_>,
    ) -> Self {
        Self::from_style_opts(content, style, true)
    }

    fn from_style_opts(
        content: impl text::IntoFragment<'a>,
        style: &StyleRef<'_>,
        force_extended: bool,
    ) -> Self {
        if style.is_hidden() || style.is_sr_only() {
            return Self {
                inner: IssTextInner::Hidden(crate::layout_m5::IssHidden::new()),
            };
        }

        let needs_extended = force_extended
            || style.features().contains(FeatureFlags::HAS_EXTENDED_TYPOGRAPHY)
            || style.truncate();

        let fast_wrapping = resolve_fast_wrapping(style);

        if !needs_extended {
            let mut t = Text::new(content).shaping(text::Shaping::Advanced);
            if let Some(sz) = style.font_size() {
                t = t.size(sz);
            }
            if let Some(lh) = style.resolved_line_height() {
                let iced_lh = match (lh, style.font_size()) {
                    (LineHeight::Relative(r), Some(sz)) => {
                        text::LineHeight::Absolute(Pixels((sz * r).round()))
                    }
                    _ => crate::to_iced_line_height(lh),
                };
                t = t.line_height(iced_lh);
            }
            if let Some(font) = resolve_iced_font(style) {
                t = t.font(font);
            }
            if let Some(color) = style.resolved_text_color(None) {
                t = t.color(to_iced_color(color));
            }
            if let Some(align) = style.text_align() {
                t = t.align_x(resolve_horizontal_align(Some(align)));
            }
            if fast_wrapping != text::Wrapping::Word {
                t = t.wrapping(fast_wrapping);
            }
            if let Some(w) = style.effective_width() {
                if fast_wrapping != text::Wrapping::None {
                    t = t.width(length_for_text(w));
                }
            }
            if let Some(h) = style.effective_height() {
                t = t.height(length_for_text(h));
            }
            return Self {
                inner: IssTextInner::Fast(t),
            };
        }

        let frag = content.into_fragment();
        let raw_content: Cow<'a, str> = match style.content_value() {
            Some(ContentValue::None) => Cow::Borrowed(""),
            Some(ContentValue::Text) => Cow::Owned(style.content_str().unwrap_or("").to_owned()),
            None => frag,
        };

        let ws = if style.truncate() {
            WhiteSpace::Nowrap
        } else {
            style.white_space().unwrap_or(WhiteSpace::Normal)
        };
        let tab_size = style.tab_size().unwrap_or(8);
        let normalized = normalize_whitespace_cow(raw_content, ws, tab_size);
        let transformed = apply_text_transform_cow(normalized, style.text_transform());

        let clamp_n = match style.line_clamp() {
            Some(LineClamp::Lines(n)) if n >= 1 => Some(n),
            _ => None,
        };
        let width = match style.effective_width() {
            Some(w) => length_for_text(w),
            None => Length::Shrink,
        };
        let fast_width = if fast_wrapping == text::Wrapping::None {
            Length::Shrink
        } else {
            width
        };
        let height = match style.effective_height() {
            Some(h) => length_for_text(h),
            None => Length::Shrink,
        };

        let is_bg_clip_text = style.bg_clip() == Some(BgClip::Text);
        let bg_clip_gradient = if is_bg_clip_text {
            style
                .cold_bg()
                .filter(|b| b.has_gradient())
                .copied()
        } else {
            None
        };
        let resolved_text_col = style.resolved_text_color(None);
        let text_color = if is_bg_clip_text
            && bg_clip_gradient.is_none()
            && resolved_text_col.is_none_or(|c| c.a == 0)
        {
            style.resolved_bg(None).map(to_iced_color)
        } else {
            resolved_text_col.map(to_iced_color)
        };

        let cfg = ExtendedConfig {
            content: transformed,
            width,
            fast_width,
            height,
            font_size: style.font_size(),
            line_height: style.resolved_line_height(),
            font: resolve_iced_font(style),
            color: text_color,
            text_align: style.text_align().unwrap_or(TextAlign::Left),
            white_space: ws,
            truncate: style.truncate(),
            text_overflow: style.text_overflow(),
            text_wrap: style.text_wrap(),
            word_break: style.word_break(),
            overflow_wrap: style.overflow_wrap(),
            hyphens: style.hyphens(),
            letter_spacing: style.letter_spacing(),
            tabular_nums: style
                .font_variant_numeric()
                .contains(FontVariantNumeric::TABULAR_NUMS),
            line_clamp: clamp_n,
            text_indent: style.text_indent().unwrap_or(0.0),
            decoration_line: style.decoration_line(),
            decoration_color: style.decoration_color(),
            decoration_style: style.decoration_style().unwrap_or(TextDecorationStyle::Solid),
            decoration_thickness: style
                .decoration_thickness()
                .unwrap_or(TextDecorationThickness::Auto),
            underline_offset: style
                .underline_offset()
                .unwrap_or(TextUnderlineOffset::Auto),
            clip_overflow: style.is_clipped()
                || clamp_n.is_some()
                || matches!(
                    style.text_overflow(),
                    Some(TextOverflow::Clip | TextOverflow::Ellipsis)
                ),
            fast_wrapping,
            bg_clip_gradient,
            text_shadow_effects: style
                .cold_effects()
                .filter(|e| e.has_active_text_shadow())
                .copied()
                .map(Box::new),
            has_text_shadow_prop: style.text_shadow().is_some(),
            opacity: style.opacity().unwrap_or(1.0),
        };

        Self {
            inner: IssTextInner::Extended(ExtendedText {
                cfg,
                class: Theme::default(),
                _marker: std::marker::PhantomData,
            }),
        }
    }

    /// Returns `true` when this text widget uses the zero-overhead native Iced `Text` fast path.
    #[inline]
    pub fn is_fast_path(&self) -> bool {
        matches!(self.inner, IssTextInner::Fast(_))
    }
}

#[inline]
fn length_for_text(len: IssLength) -> Length {
    match len {
        IssLength::Px(px) => Length::Fixed(px),
        IssLength::Full
        | IssLength::Fraction(_, _)
        | IssLength::Percent(_)
        | IssLength::Screen
        | IssLength::Svw
        | IssLength::Lvw
        | IssLength::Dvw
        | IssLength::Svh
        | IssLength::Lvh
        | IssLength::Dvh => Length::Fill,
        IssLength::Ch(c) => Length::Fixed(c * 8.0),
        IssLength::Auto | IssLength::MinContent | IssLength::MaxContent | IssLength::FitContent => {
            Length::Shrink
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssText<'a, Theme, Renderer>
where
    Theme: text::Catalog,
    Renderer: adv_text::Renderer<Font = Font> + 'static,
{
    fn tag(&self) -> tree::Tag {
        match &self.inner {
            IssTextInner::Fast(t) => <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::tag(t),
            IssTextInner::Extended(e) => <ExtendedText<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::tag(e),
            IssTextInner::Hidden(h) => <crate::layout_m5::IssHidden as Widget<Message, Theme, Renderer>>::tag(h),
        }
    }

    fn state(&self) -> tree::State {
        match &self.inner {
            IssTextInner::Fast(t) => <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::state(t),
            IssTextInner::Extended(e) => <ExtendedText<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::state(e),
            IssTextInner::Hidden(h) => <crate::layout_m5::IssHidden as Widget<Message, Theme, Renderer>>::state(h),
        }
    }

    fn size(&self) -> Size<Length> {
        match &self.inner {
            IssTextInner::Fast(t) => <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::size(t),
            IssTextInner::Extended(e) => <ExtendedText<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::size(e),
            IssTextInner::Hidden(h) => <crate::layout_m5::IssHidden as Widget<Message, Theme, Renderer>>::size(h),
        }
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        match &self.inner {
            IssTextInner::Fast(t) => {
                <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::layout(
                    t, tree, renderer, limits,
                )
            }
            IssTextInner::Extended(e) => {
                <ExtendedText<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::layout(
                    e, tree, renderer, limits,
                )
            }
            IssTextInner::Hidden(h) => {
                <crate::layout_m5::IssHidden as Widget<Message, Theme, Renderer>>::layout(
                    h, tree, renderer, limits,
                )
            }
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        match &self.inner {
            IssTextInner::Fast(t) => {
                <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
                    t, tree, renderer, theme, style, layout, cursor, viewport,
                )
            }
            IssTextInner::Extended(e) => {
                <ExtendedText<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
                    e, tree, renderer, theme, style, layout, cursor, viewport,
                )
            }
            IssTextInner::Hidden(_) => {}
        }
    }
}

impl<'a, Message, Theme, Renderer> From<IssText<'a, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: text::Catalog + 'a,
    Renderer: adv_text::Renderer<Font = Font> + 'static,
{
    fn from(t: IssText<'a, Theme, Renderer>) -> Self {
        Element::new(t)
    }
}

/// CSS List widget (`list_tw`) rendering disc bullets, decimal counters, or custom markers
/// in both `list-outside` and `list-inside` positions matching Chromium.
pub struct IssList<'a, Message, Theme, Renderer> {
    items: Vec<Element<'a, Message, Theme, Renderer>>,
    list_type: ListStyleType,
    custom_marker: String,
    position: ListStylePosition,
    font: Font,
    font_size: f32,
    line_height: f32,
    marker_color: Option<Color>,
    gap_y: f32,
    width: Length,
    height: Length,
}

impl<'a, Message, Theme, Renderer> IssList<'a, Message, Theme, Renderer> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        items: Vec<Element<'a, Message, Theme, Renderer>>,
        list_type: ListStyleType,
        custom_marker: String,
        position: ListStylePosition,
        font: Font,
        font_size: f32,
        line_height: f32,
        marker_color: Option<Color>,
        gap_y: f32,
        width: Length,
        height: Length,
    ) -> Self {
        Self {
            items,
            list_type,
            custom_marker,
            position,
            font,
            font_size,
            line_height,
            marker_color,
            gap_y,
            width,
            height,
        }
    }

    fn marker_text(&self, idx: usize) -> Option<String> {
        match self.list_type {
            ListStyleType::None => None,
            ListStyleType::Disc => None, // Drawn as crisp vector disc circle
            ListStyleType::Decimal => Some(format!("{}.", idx + 1)),
            ListStyleType::Custom => {
                let s = self.custom_marker.trim();
                let unquoted = s
                    .strip_prefix('\'')
                    .and_then(|x| x.strip_suffix('\''))
                    .or_else(|| s.strip_prefix('"').and_then(|x| x.strip_suffix('"')))
                    .unwrap_or(s);
                match unquoted {
                    "none" => None,
                    "square" => Some(String::from("\u{25AA}")),
                    "circle" => Some(String::from("\u{25E6}")),
                    "upper-roman" => Some(format!("{}.", to_roman(idx + 1).to_uppercase())),
                    "lower-roman" => Some(format!("{}.", to_roman(idx + 1))),
                    other => Some(other.to_owned()),
                }
            }
        }
    }
}

fn to_roman(mut n: usize) -> String {
    let table = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut out = String::new();
    for &(val, sym) in &table {
        while n >= val {
            out.push_str(sym);
            n -= val;
        }
    }
    out
}

struct IssListState<P: Paragraph> {
    markers: Vec<Option<(f32, P)>>,
}

impl<P: Paragraph> Default for IssListState<P> {
    fn default() -> Self {
        Self {
            markers: Vec::new(),
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssList<'a, Message, Theme, Renderer>
where
    Renderer: adv_text::Renderer<Font = Font>,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<IssListState<Renderer::Paragraph>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(IssListState::<Renderer::Paragraph>::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.items.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.items);
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let limits = limits.width(self.width).height(self.height);
        let max_w = limits.max().width;
        let child_limits = layout::Limits::new(Size::ZERO, Size::new(max_w, f32::INFINITY));
        let lh = adv_text::LineHeight::Absolute(Pixels(self.line_height));

        // Pre-shape and cache decimal/custom list marker paragraphs once in layout
        // so `draw()` performs zero allocations and zero `font_system` locks.
        let list_state = tree
            .state
            .downcast_mut::<IssListState<Renderer::Paragraph>>();
        list_state.markers.clear();
        list_state.markers.reserve(self.items.len());

        let mut nodes: Vec<layout::Node> = Vec::with_capacity(self.items.len());
        let mut cur_y: f32 = 0.0;
        let mut max_child_w: f32 = 0.0;

        for (i, child) in self.items.iter().enumerate() {
            let shaped_marker = match self.list_type {
                ListStyleType::Decimal | ListStyleType::Custom => self.marker_text(i).map(|m| {
                    measure_str_plain::<Renderer::Paragraph>(&m, self.font, self.font_size, lh)
                }),
                _ => None,
            };
            let inside_ind = if self.position == ListStylePosition::Inside {
                match self.list_type {
                    ListStyleType::None => 0.0,
                    ListStyleType::Disc => (self.font_size * 1.45).round(),
                    ListStyleType::Decimal | ListStyleType::Custom => shaped_marker
                        .as_ref()
                        .map_or(0.0, |(mw, _)| (*mw + self.font_size * 0.35).ceil()),
                }
            } else {
                0.0
            };
            list_state.markers.push(shaped_marker);

            let _guard = if inside_ind > 0.0 {
                Some(ListInsideIndentGuard::push(inside_ind))
            } else {
                None
            };
            let node = child
                .as_widget()
                .layout(&mut tree.children[i], renderer, &child_limits);
            let sz = node.size();
            max_child_w = max_child_w.max(sz.width);
            nodes.push(node.move_to(Point::new(0.0, cur_y)));
            cur_y += sz.height;
            if i + 1 < self.items.len() {
                cur_y += self.gap_y;
            }
        }

        let resolved = limits.resolve(self.width, self.height, Size::new(max_child_w, cur_y));
        layout::Node::with_children(resolved, nodes)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let marker_col = self.marker_color.unwrap_or(style.text_color);
        let list_state = tree
            .state
            .downcast_ref::<IssListState<Renderer::Paragraph>>();

        for (i, ((child, child_tree), child_layout)) in self
            .items
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .enumerate()
        {
            let cb = child_layout.bounds();

            // Draw list marker (`disc`, `decimal`, or custom string) with zero per-frame allocations
            match self.list_type {
                ListStyleType::None => {}
                ListStyleType::Disc => {
                    let d = (self.font_size * 0.30).clamp(3.0, 6.0).round();
                    let cy = cb.y + (self.line_height * 0.5).round() - (d * 0.5).floor();
                    let mx = match self.position {
                        ListStylePosition::Outside => (cb.x - self.font_size * 1.25).round(),
                        ListStylePosition::Inside => (cb.x + self.font_size * 0.15).round(),
                    };
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle {
                                x: mx,
                                y: cy,
                                width: d,
                                height: d,
                            },
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: Radius::from(d * 0.5),
                            },
                            shadow: Shadow::default(),
                        },
                        Background::Color(marker_col),
                    );
                }
                ListStyleType::Decimal | ListStyleType::Custom => {
                    if let Some(Some((mw, ref para))) = list_state.markers.get(i) {
                        let mx = match self.position {
                            ListStylePosition::Outside => (cb.x - *mw - self.font_size * 0.45).round(),
                            ListStylePosition::Inside => cb.x,
                        };
                        renderer.fill_paragraph(
                            para,
                            Point::new(mx, cb.y),
                            marker_col,
                            *viewport,
                        );
                    }
                }
            }

            child.as_widget().draw(
                child_tree,
                renderer,
                theme,
                style,
                child_layout,
                cursor,
                viewport,
            );
        }
    }
}

impl<'a, Message, Theme, Renderer> From<IssList<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: adv_text::Renderer<Font = Font> + 'a,
{
    fn from(list: IssList<'a, Message, Theme, Renderer>) -> Self {
        Element::new(list)
    }
}
