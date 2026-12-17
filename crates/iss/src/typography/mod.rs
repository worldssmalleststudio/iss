//! Typography mapping, extended text layout/decorations ([`IssText`]), and CSS lists ([`IssList`]).

mod decorations;
mod extended;
mod features;
mod hyphenate;
mod list;
pub(crate) mod shaper;
pub(crate) mod wrap;

pub use decorations::{
    iss_text_digit_measure_count, iss_text_resolved_font, iss_text_shape_count, IssText,
};
#[cfg(feature = "wgpu")]
pub(crate) use extended::iss_text_cached_hash;
pub(crate) use extended::{
    is_iss_text_tree, is_iss_text_tree_hidden, is_iss_text_tree_may_hide, read_iss_text_item_meta,
};
pub use shaper::{end_text_frame, warm_text_faces};
pub use shaper::{_raw_text_shape_stats, _reset_raw_text_shape_stats};
pub(crate) use list::{IssListItem, ListItemOverride};
pub use list::IssList;

use std::borrow::Cow;
use std::sync::{Mutex, OnceLock};

use iced::alignment;
use iced::font::{Family, Font, Stretch, Style as FontIcedStyle, Weight};
use iced::widget::text;

use iss_core::{
    FontFamily, FontStretch, FontStyle, FontWeight, StyleRef, TextAlign, TextTransform, TextWrap,
    OverflowWrap, WhiteSpace, WordBreak,
};

pub(super) struct ListInsideIndentGuard(f32);

impl ListInsideIndentGuard {
    fn push(indent: f32) -> Self {
        let prev = crate::frame_context::FrameContext::with(|ctx| {
            ctx.list_inside_first_line_indent.replace(indent)
        });
        Self(prev)
    }
}

impl Drop for ListInsideIndentGuard {
    fn drop(&mut self) {
        let _ = crate::frame_context::FrameContext::try_with(|ctx| {
            ctx.list_inside_first_line_indent.set(self.0);
        });
    }
}

#[inline]
pub(super) fn current_list_inside_indent() -> f32 {
    crate::frame_context::FrameContext::with(|ctx| ctx.list_inside_first_line_indent.get())
}

const MAX_INTERNED_FONTS: usize = 512;

/// Process-wide deduplicated interner for custom runtime font family names (`font-[...]`).
fn intern_font_name(name: &str) -> Option<&'static str> {
    match name {
        "Inter" => return Some("Inter"),
        "Liberation Serif" => return Some("Liberation Serif"),
        "Liberation Mono" => return Some("Liberation Mono"),
        "Liberation Sans" => return Some("Liberation Sans"),
        "Georgia" => return Some("Georgia"),
        "Times New Roman" => return Some("Times New Roman"),
        "Arial" => return Some("Arial"),
        "Helvetica" => return Some("Helvetica"),
        "Courier New" => return Some("Courier New"),
        _ => {}
    }
    static INTERNED: OnceLock<Mutex<Vec<&'static str>>> = OnceLock::new();
    let lock = INTERNED.get_or_init(|| Mutex::new(Vec::new()));
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&existing) = guard.iter().find(|&&s| s == name) {
        return Some(existing);
    }
    if guard.len() >= MAX_INTERNED_FONTS {
        return None;
    }
    let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
    guard.push(leaked);
    Some(leaked)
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

/// Partial font overrides extracted from `font-*`, `italic`/`not-italic`, and font-stretch
/// utilities. Unspecified fields (`None`) inherit from `renderer.default_font()` at layout/draw
/// time so e.g. `font-medium` never silently overwrites a custom application font family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) struct FontOverride {
    pub(crate) family: Option<Family>,
    pub(crate) weight: Option<Weight>,
    pub(crate) stretch: Option<Stretch>,
    pub(crate) style: Option<FontIcedStyle>,
}

impl FontOverride {
    pub(crate) fn from_style(style: &StyleRef<'_>) -> Self {
        let family = if let Some(custom) = style.font_family_custom() {
            let primary = custom.split(',').next().unwrap_or(custom).trim();
            let unquoted = primary
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
                .or_else(|| primary.strip_prefix('"').and_then(|s| s.strip_suffix('"')))
                .unwrap_or(primary);
            match unquoted {
                "sans-serif" => Some(Family::SansSerif),
                "serif" => Some(Family::Serif),
                "monospace" => Some(Family::Monospace),
                "cursive" => Some(Family::Cursive),
                "fantasy" => Some(Family::Fantasy),
                other => intern_font_name(other).map(Family::Name),
            }
        } else {
            style.font_family().map(to_iced_family)
        };
        Self {
            family,
            weight: style.font_weight().map(to_iced_weight),
            stretch: style.font_stretch().map(to_iced_stretch),
            style: style.font_style().map(to_iced_font_style),
        }
    }

    #[inline]
    pub(crate) const fn is_empty(self) -> bool {
        self.family.is_none()
            && self.weight.is_none()
            && self.stretch.is_none()
            && self.style.is_none()
    }

    #[inline]
    pub(crate) const fn resolve(self, base: Font) -> Font {
        Font {
            family: match self.family {
                Some(f) => f,
                None => base.family,
            },
            weight: match self.weight {
                Some(w) => w,
                None => base.weight,
            },
            stretch: match self.stretch {
                Some(s) => s,
                None => base.stretch,
            },
            style: match self.style {
                Some(st) => st,
                None => base.style,
            },
        }
    }
}

/// Resolves the complete Iced [`Font`] (`family`, `weight`, `stretch`, `style`) for a style
/// against `default_font`, inheriting `default_font.family` whenever no `font-*` family is set.
pub fn resolve_iced_font_with_default(style: &StyleRef<'_>, default_font: Font) -> Option<Font> {
    let ov = FontOverride::from_style(style);
    if ov.is_empty() {
        None
    } else {
        Some(ov.resolve(default_font))
    }
}

/// Resolves the complete Iced [`Font`] (`family`, `weight`, `stretch`, `style`) for a style
/// against `Font::DEFAULT`, if any font property is set.
pub fn resolve_iced_font(style: &StyleRef<'_>) -> Option<Font> {
    resolve_iced_font_with_default(style, Font::DEFAULT)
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

/// Resolves horizontal alignment for Iced `Text` (LTR default).
#[inline]
pub fn resolve_horizontal_align(align: Option<TextAlign>) -> alignment::Horizontal {
    resolve_horizontal_align_dir(align, false)
}

/// Resolves horizontal alignment for Iced `Text`, flipping logical `start`/`end` when `rtl == true`.
#[inline]
pub fn resolve_horizontal_align_dir(align: Option<TextAlign>, rtl: bool) -> alignment::Horizontal {
    match align {
        Some(TextAlign::Center) => alignment::Horizontal::Center,
        Some(TextAlign::Right) => alignment::Horizontal::Right,
        Some(TextAlign::Start) => {
            if rtl {
                alignment::Horizontal::Right
            } else {
                alignment::Horizontal::Left
            }
        }
        Some(TextAlign::End) => {
            if rtl {
                alignment::Horizontal::Left
            } else {
                alignment::Horizontal::Right
            }
        }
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
            // UAX #29 Word Boundaries (WB6/WB7): apostrophes (`'` / U+2019) between alphanumeric
            // characters stay inside the word (`don't` -> `Don't`), while hyphens split (`co-op` -> `Co-Op`).
            let chars: Vec<char> = input.chars().collect();
            let mut out = String::with_capacity(input.len());
            let mut at_word_start = true;
            for (i, &ch) in chars.iter().enumerate() {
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
                    let mid_word_apostrophe = matches!(ch, '\'' | '\u{2019}')
                        && i > 0
                        && chars[i - 1].is_alphanumeric()
                        && i + 1 < chars.len()
                        && chars[i + 1].is_alphanumeric();
                    if !mid_word_apostrophe {
                        at_word_start = true;
                    }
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

pub(super) fn apply_text_transform_cow<'a>(
    input: Cow<'a, str>,
    transform: Option<TextTransform>,
) -> Cow<'a, str> {
    match transform {
        None | Some(TextTransform::None) => input,
        _ => Cow::Owned(apply_text_transform(&input, transform)),
    }
}

pub(super) fn normalize_whitespace_cow<'a>(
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
