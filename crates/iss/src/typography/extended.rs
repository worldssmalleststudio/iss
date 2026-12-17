//! Extended text measurement, wrapping, line clamping, truncation, and span layout.

use std::borrow::Cow;
use std::hash::{Hash, Hasher};

use iced::advanced::layout;
use iced::advanced::text::{self as adv_text, Paragraph};
use iced::alignment;
use iced::font::Font;
use iced::widget::text;
use iced::{Color, Length, Pixels, Rectangle, Size};

use iss_core::values::{BackgroundStack, BoxShadowList};
use iss_core::{
    AuthoredCorners, DecorationColor, FontSmoothing, ForcedColorAdjust, Hyphens, IssLength,
    LetterSpacing, LineHeight, OverflowWrap, TextAlign, TextDecorationLine, TextDecorationSkipInk,
    TextDecorationStyle, TextDecorationThickness, TextOrientation, TextOverflow,
    TextUnderlineOffset, TextWrap, WhiteSpace, WordBreak, WritingMode,
};

use crate::pseudo::{FirstPseudoConfig, InlinePseudoRun};
use crate::to_iced_color;
use super::decorations::draw_styled_line;
use super::features::{build_feature_line_spans, ParsedFontFeatures};
use super::shaper::{
    current_inherited_line_height, resolve_iced_line_height, resolve_line_height_px,
};
use super::shaper::{shape_raw_text_buffer, RawTextBuffer};
use super::wrap::{
    build_line_spans, measure_str_plain, measure_str_width, truncate_line_with_ellipsis,
    wrap_paragraph, wrap_paragraph_pretty, wrap_paragraph_with_floats, WrapConfig,
};
use super::{apply_text_transform, resolve_horizontal_align_dir, FontOverride};

/// Byte offset in `para` (always a `char` boundary) just past the characters that produced the
/// wrapped, transformed first line `line0`. The wrapper may strip collapsed whitespace, drop soft
/// hyphens, or append a synthesized trailing `-`, so lengths cannot be compared directly: the
/// original paragraph is walked character by character instead.
pub(super) fn first_line_split_byte(
    para: &str,
    line0: &str,
    transform: Option<iss_core::TextTransform>,
) -> usize {
    let mut want = line0.chars().peekable();
    let mut end = 0usize;
    for (idx, ch) in para.char_indices() {
        let hyphen_only_left = {
            let mut rest = want.clone();
            matches!((rest.next(), rest.next()), (Some('-'), None))
        };
        let exhausted = want.peek().is_none() || hyphen_only_left;
        if ch == '\u{00AD}' {
            // The break happens at the soft hyphen: it belongs to the first line's source text.
            end = idx + ch.len_utf8();
            if exhausted {
                break;
            }
            continue;
        }
        if exhausted {
            break;
        }
        let mut buf = [0u8; 4];
        let transformed = apply_text_transform(ch.encode_utf8(&mut buf), transform);
        let mut cursor = want.clone();
        let mut matched = true;
        for tc in transformed.chars() {
            if cursor.peek() == Some(&tc) {
                cursor.next();
            } else {
                matched = false;
                break;
            }
        }
        if matched {
            want = cursor;
            end = idx + ch.len_utf8();
        } else if ch.is_whitespace() {
            end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    end
}

#[inline]
pub(super) fn f32_bits(v: f32) -> u32 {
    if v == 0.0 {
        0
    } else {
        v.to_bits()
    }
}

/// Deterministic 64-bit FNV-1a [`Hasher`] for turning derived [`TextStyleKey`] values into
/// stable cache hashes (e.g. text-shadow glyph raster cache keys).
pub(super) struct FnvHasher(u64);

impl FnvHasher {
    #[inline]
    pub(super) const fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for FnvHasher {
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

/// Complete derived cache key for every layout-affecting text property (excluding `content`,
/// which lives alongside it in [`TextStyleKey`] so cache hits compare `&str` with zero allocation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct TextStylePropsKey {
    pub(super) native_mode: bool,
    pub(super) font_size_bits: u32,
    pub(super) font: Font,
    pub(super) line_height_kind: u8,
    pub(super) line_height_bits: u32,
    pub(super) letter_spacing_kind: u8,
    pub(super) letter_spacing_bits: u32,
    pub(super) word_spacing_kind: u8,
    pub(super) word_spacing_bits: u32,
    pub(super) tabular_nums: bool,
    pub(super) line_clamp: Option<u16>,
    pub(super) truncate: bool,
    pub(super) text_overflow: u8,
    pub(super) text_align: u8,
    pub(super) white_space: u8,
    pub(super) text_wrap: u8,
    pub(super) word_break: u8,
    pub(super) overflow_wrap: u8,
    pub(super) hyphens: u8,
    pub(super) text_indent_bits: u32,
    pub(super) inside_indent_bits: u32,
    pub(super) rtl: bool,
    pub(super) fast_wrapping: u8,
    pub(super) max_width_bits: u32,
    pub(super) max_height_bits: u32,
    pub(super) bg_clip_gradient: bool,
    pub(super) pseudo_sig: u64,
    pub(super) font_smoothing: u8,
    pub(super) font_features_sig: u64,
    pub(super) inline_deco_sig: u64,
    pub(super) block_box_sig: u64,
    pub(super) multicol_sig: u64,
    pub(super) float_exclusions_sig: u64,
    pub(super) writing_mode: u8,
    pub(super) text_orientation: u8,
}

/// Complete `#[derive(Hash, PartialEq, Eq)]` cache key covering text content AND every
/// layout-affecting typography property so stale cache hits are structurally impossible.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct TextStyleKey {
    pub(super) content: String,
    pub(super) props: TextStylePropsKey,
}

impl TextStyleKey {
    #[inline]
    pub(super) fn hash_u64(&self) -> u64 {
        let mut h = FnvHasher::new();
        self.hash(&mut h);
        h.finish()
    }
}

#[inline]
fn wrapping_tag(w: text::Wrapping) -> u8 {
    match w {
        text::Wrapping::None => 0,
        text::Wrapping::Word => 1,
        text::Wrapping::Glyph => 2,
        text::Wrapping::WordOrGlyph => 3,
    }
}

#[inline]
fn line_height_key(lh: Option<LineHeight>) -> (u8, u32) {
    match lh {
        None => (0, 0),
        Some(LineHeight::Relative(r)) => (1, f32_bits(r)),
        Some(LineHeight::Absolute(px)) => (2, f32_bits(px)),
    }
}

#[inline]
fn letter_spacing_key(ls: Option<LetterSpacing>) -> (u8, u32) {
    match ls {
        None => (0, 0),
        Some(LetterSpacing::Em(e)) => (1, f32_bits(e)),
        Some(LetterSpacing::Px(px)) => (2, f32_bits(px)),
    }
}

fn hash_pseudo_config(cfg: &TextConfig<'_>) -> u64 {
    if cfg.first_pseudo.is_none() && cfg.before_run.is_none() && cfg.after_run.is_none() {
        return 0;
    }
    let mut h = FnvHasher::new();
    if let Some(ref fp) = cfg.first_pseudo {
        1u8.hash(&mut h);
        if let Some(ref fl) = fp.first_line {
            1u8.hash(&mut h);
            fl.font.hash(&mut h);
            fl.font_size.map(f32_bits).hash(&mut h);
            fl.text_transform.map(|t| t as u8).hash(&mut h);
            letter_spacing_key(fl.letter_spacing).hash(&mut h);
        }
        if let Some(ref flet) = fp.first_letter {
            2u8.hash(&mut h);
            flet.font.hash(&mut h);
            flet.font_size.map(f32_bits).hash(&mut h);
            line_height_key(flet.line_height).hash(&mut h);
            flet.text_transform.map(|t| t as u8).hash(&mut h);
            flet.float_left.hash(&mut h);
            flet.margin.map(f32_bits).hash(&mut h);
            flet.pad.map(f32_bits).hash(&mut h);
        }
    }
    for (tag, run_opt) in [(2u8, &cfg.before_run), (3u8, &cfg.after_run)] {
        if let Some(run) = run_opt {
            tag.hash(&mut h);
            run.text.hash(&mut h);
            run.font.hash(&mut h);
            run.font_size.map(f32_bits).hash(&mut h);
            run.pad.map(f32_bits).hash(&mut h);
            run.margin.map(f32_bits).hash(&mut h);
            run.width.map(f32_bits).hash(&mut h);
            run.height.map(f32_bits).hash(&mut h);
            run.border_widths.map(f32_bits).hash(&mut h);
            run.is_inline_block.hash(&mut h);
            (run.box_sizing as u8).hash(&mut h);
        }
    }
    h.finish()
}

impl TextStylePropsKey {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn from_config(
        cfg: &TextConfig<'_>,
        native_mode: bool,
        font_sz_px: f32,
        resolved_font: Font,
        inside_indent: f32,
        rtl: bool,
        max_w: f32,
        max_h: f32,
    ) -> Self {
        let eff_lh = cfg.line_height.or_else(|| {
            Some(match current_inherited_line_height() {
                iss_core::values::ResolvedLineHeight::Relative(r) => LineHeight::Relative(r),
                iss_core::values::ResolvedLineHeight::AbsolutePx(px) => LineHeight::Absolute(px),
            })
        });
        let (lh_kind, lh_bits) = line_height_key(eff_lh);
        let (ls_kind, ls_bits) = letter_spacing_key(cfg.letter_spacing);
        let (ws_kind, ws_bits) = letter_spacing_key(cfg.word_spacing);
        let font_features_sig = if cfg.font_features.is_empty() {
            0
        } else {
            let mut h = FnvHasher::new();
            cfg.font_features.hash(&mut h);
            h.finish()
        };
        let inline_deco_sig = if let Some(ref deco) = cfg.inline_deco {
            let mut h = FnvHasher::new();
            (deco.mode as u8).hash(&mut h);
            for v in deco.padding {
                f32_bits(v).hash(&mut h);
            }
            for v in deco.border_widths {
                f32_bits(v).hash(&mut h);
            }
            h.finish()
        } else {
            0
        };
        let block_box_sig = if let Some(ref bb) = cfg.block_box {
            let mut h = FnvHasher::new();
            (bb.box_sizing as u8).hash(&mut h);
            for v in bb.deco.padding {
                f32_bits(v).hash(&mut h);
            }
            for v in bb.deco.border_widths {
                f32_bits(v).hash(&mut h);
            }
            h.finish()
        } else {
            0
        };
        let multicol_sig = crate::frame_context::FrameContext::with(|fc| {
            if let Some(mc) = fc.multicol_text_ctx.get() {
                let mut h = FnvHasher::new();
                mc.col_count.hash(&mut h);
                f32_bits(mc.col_w).hash(&mut h);
                f32_bits(mc.col_gap).hash(&mut h);
                mc.max_col_h.map(f32_bits).hash(&mut h);
                mc.balance.hash(&mut h);
                h.finish()
            } else {
                0
            }
        });
        let float_exclusions_sig = crate::frame_context::FrameContext::with(|fc| {
            fc.float_exclusions
                .borrow()
                .last()
                .map_or(0, |fl| fl.signature())
        });
        Self {
            native_mode,
            font_size_bits: f32_bits(font_sz_px),
            font: resolved_font,
            line_height_kind: lh_kind,
            line_height_bits: lh_bits,
            letter_spacing_kind: ls_kind,
            letter_spacing_bits: ls_bits,
            word_spacing_kind: ws_kind,
            word_spacing_bits: ws_bits,
            tabular_nums: cfg.tabular_nums,
            line_clamp: cfg.line_clamp,
            truncate: cfg.truncate,
            text_overflow: cfg.text_overflow.map_or(0, |v| v as u8),
            text_align: cfg.text_align as u8,
            white_space: cfg.white_space as u8,
            text_wrap: cfg.text_wrap.map_or(0, |v| v as u8),
            word_break: cfg.word_break.map_or(0, |v| v as u8),
            overflow_wrap: cfg.overflow_wrap.map_or(0, |v| v as u8),
            hyphens: cfg.hyphens.map_or(0, |v| v as u8),
            text_indent_bits: f32_bits(cfg.text_indent),
            inside_indent_bits: f32_bits(inside_indent),
            rtl,
            fast_wrapping: wrapping_tag(cfg.fast_wrapping),
            max_width_bits: f32_bits(max_w),
            max_height_bits: f32_bits(max_h),
            bg_clip_gradient: cfg.bg_clip_gradient.is_some(),
            pseudo_sig: hash_pseudo_config(cfg),
            font_smoothing: cfg.font_smoothing.map_or(0, |s| s as u8),
            font_features_sig,
            inline_deco_sig,
            block_box_sig,
            multicol_sig,
            float_exclusions_sig,
            writing_mode: cfg.writing_mode as u8,
            text_orientation: cfg.text_orientation as u8,
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct TextConfig<'a> {
    pub(super) content: Cow<'a, str>,
    pub(super) style_width: Option<IssLength>,
    pub(super) style_height: Option<IssLength>,
    pub(super) width: Length,
    pub(super) fast_width: Length,
    pub(super) height: Length,
    pub(super) font_size: Option<f32>,
    pub(super) line_height: Option<LineHeight>,
    pub(super) font_override: FontOverride,
    pub(super) color: Option<Color>,
    /// Draw-time `light-dark()` / `currentColor`-alpha text color overriding `color`.
    pub(super) color_deferred: Option<crate::deferred_color::DeferredColor>,
    /// Own authored `scheme-*` used to resolve `color_deferred`.
    pub(super) own_color_scheme: Option<iss_core::ColorScheme>,
    pub(super) text_align: TextAlign,
    pub(super) white_space: WhiteSpace,
    pub(super) truncate: bool,
    pub(super) text_overflow: Option<TextOverflow>,
    pub(super) text_wrap: Option<TextWrap>,
    pub(super) word_break: Option<WordBreak>,
    pub(super) overflow_wrap: Option<OverflowWrap>,
    pub(super) hyphens: Option<Hyphens>,
    pub(super) letter_spacing: Option<LetterSpacing>,
    pub(super) word_spacing: Option<LetterSpacing>,
    pub(super) tabular_nums: bool,
    pub(super) line_clamp: Option<u16>,
    pub(super) has_explicit_line_clamp: bool,
    pub(super) has_explicit_text_transform: bool,
    pub(super) text_indent: f32,
    pub(super) decoration_line: TextDecorationLine,
    pub(super) has_explicit_decoration_line: bool,
    pub(super) decoration_color: Option<DecorationColor>,
    pub(super) decoration_style: TextDecorationStyle,
    pub(super) has_explicit_decoration_style: bool,
    pub(super) decoration_thickness: TextDecorationThickness,
    pub(super) has_explicit_decoration_thickness: bool,
    pub(super) underline_offset: TextUnderlineOffset,
    pub(super) has_explicit_underline_offset: bool,
    pub(super) decoration_skip_ink: TextDecorationSkipInk,
    pub(super) has_explicit_decoration_skip_ink: bool,
    pub(super) clip_overflow: bool,
    pub(super) fast_wrapping: text::Wrapping,
    pub(super) bg_clip_gradient: Option<BackgroundStack>,
    pub(super) text_shadows: BoxShadowList,
    pub(super) has_text_shadow_prop: bool,
    pub(super) has_explicit_text_shadow: bool,
    pub(super) opacity: f32,
    pub(super) first_pseudo: Option<Box<FirstPseudoConfig>>,
    pub(super) before_run: Option<Box<InlinePseudoRun>>,
    pub(super) after_run: Option<Box<InlinePseudoRun>>,
    pub(super) font_smoothing: Option<FontSmoothing>,
    pub(super) font_features: ParsedFontFeatures,
    pub(super) forced_color_adjust: Option<ForcedColorAdjust>,
    pub(super) sr_only: bool,
    pub(super) writing_mode: WritingMode,
    pub(super) has_explicit_writing_mode: bool,
    pub(super) text_orientation: TextOrientation,
    pub(super) has_explicit_text_orientation: bool,
    pub(super) inline_deco: Option<Box<crate::layout_widgets::InlineDecorationStyle>>,
    pub(super) block_box: Option<Box<TextBlockBox>>,
}

#[derive(Debug, Clone)]
pub(super) struct TextBlockBox {
    pub(super) deco: crate::layout_widgets::InlineDecorationStyle,
    pub(super) box_sizing: iss_core::BoxSizing,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct SpanBgBox {
    pub(super) bg: Color,
    pub(super) pad: [f32; 4],
    pub(super) radius: AuthoredCorners,
    pub(super) width: f32,
    pub(super) height: f32,
    pub(super) border_widths: [f32; 4],
    pub(super) border_color: Option<Color>,
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) enum SpanExtra {
    #[default]
    None,
    SlashedZero {
        glyph_w: f32,
    },
    FractionBar {
        bar_x: f32,
        bar_y_off: f32,
        bar_w: f32,
    },
}

pub(super) struct PlacedSpan<P: Paragraph> {
    pub(super) x_offset: f32,
    pub(super) y_offset: f32,
    pub(super) para: P,
    pub(super) raw_buf: Option<RawTextBuffer>,
    pub(super) color_override: Option<Color>,
    pub(super) bg_box: Option<SpanBgBox>,
    pub(super) extra: SpanExtra,
}

pub(super) struct PlacedDropCap<P: Paragraph> {
    pub(super) para: P,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) box_rect: Rectangle,
    pub(super) color: Option<Color>,
    pub(super) bg: Option<Color>,
    pub(super) radius: AuthoredCorners,
}

pub(super) type CachedSkipInkEntry = (u32, u32, u32, Box<[(f32, f32)]>);

pub(super) struct MeasuredLine<P: Paragraph> {
    pub(super) width: f32,
    pub(super) indent: f32,
    pub(super) right_inset: f32,
    pub(super) spans: Vec<PlacedSpan<P>>,
    pub(super) skip_ink_cache: std::sync::Mutex<Option<CachedSkipInkEntry>>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct MultiColLinesLayout {
    pub(super) col_w: f32,
    pub(super) col_gap: f32,
    pub(super) lines_per_col: usize,
    pub(super) cols_used: usize,
}

pub(super) enum VerticalTextLayout<P: Paragraph> {
    Rotated {
        raw: RawTextBuffer,
        clockwise: bool,
    },
    Upright {
        col_w: f32,
        pitch: f32,
        glyphs: Vec<(f32, P, Option<RawTextBuffer>)>,
    },
}

/// Unified `Tree` state for [`crate::IssText`] caching shaped native paragraphs, multi-line
/// spans, full derived [`TextStyleKey`], and `tabular-nums` digit-width measurements.
pub(crate) struct IssTextState<P: Paragraph> {
    pub(super) native_para: Option<P>,
    pub(super) raw_buffer: Option<RawTextBuffer>,
    pub(super) vertical: Option<VerticalTextLayout<P>>,
    pub(super) drop_cap: Option<PlacedDropCap<P>>,
    pub(super) lines: Vec<MeasuredLine<P>>,
    pub(super) multicol_layout: Option<MultiColLinesLayout>,
    pub(super) total_size: Size,
    pub(super) line_h_px: f32,
    pub(super) font_sz_px: f32,
    pub(crate) resolved_font: Font,
    pub(super) cached_key: Option<TextStyleKey>,
    pub(super) cached_hash: u64,
    pub(super) cached_rtl: bool,
    /// Secondary cache slot (`probe` vs `final`) so multi-pass flex/grid probes never thrash
    /// the primary shaped paragraph or extended line-span cache.
    pub(super) alt_native_para: Option<P>,
    pub(super) alt_raw_buffer: Option<RawTextBuffer>,
    pub(super) alt_drop_cap: Option<PlacedDropCap<P>>,
    pub(super) alt_lines: Vec<MeasuredLine<P>>,
    pub(super) alt_multicol_layout: Option<MultiColLinesLayout>,
    pub(super) alt_total_size: Size,
    pub(super) alt_key: Option<TextStyleKey>,
    pub(super) alt_hash: u64,
    pub(crate) shape_count: u64,
    pub(crate) digit_measure_count: u64,
}

impl<P: Paragraph> Default for IssTextState<P> {
    fn default() -> Self {
        Self {
            native_para: None,
            raw_buffer: None,
            vertical: None,
            drop_cap: None,
            lines: Vec::new(),
            multicol_layout: None,
            total_size: Size::ZERO,
            line_h_px: 24.0,
            font_sz_px: 16.0,
            resolved_font: Font::DEFAULT,
            cached_key: None,
            cached_hash: 0,
            cached_rtl: false,
            alt_native_para: None,
            alt_raw_buffer: None,
            alt_drop_cap: None,
            alt_lines: Vec::new(),
            alt_multicol_layout: None,
            alt_total_size: Size::ZERO,
            alt_key: None,
            alt_hash: 0,
            shape_count: 0,
            digit_measure_count: 0,
        }
    }
}

/// Renderer-erased `Tree` wrapper holding [`crate::iss_box::IssItemMeta`] (so parent layout
/// containers like `IssFlex`, `IssGrid`, and `IssFloatFlow` can inspect `ml-auto`, `float`,
/// `clear`, margins, and BFC status on [`crate::IssText`] without knowing `Renderer::Paragraph`)
/// alongside the concrete [`IssTextState`].
pub(crate) struct IssTextTreeState {
    pub(crate) meta: crate::iss_box::IssItemMeta,
    pub(crate) base_sr_only: bool,
    pub(crate) last_hidden: bool,
    inner: iced::advanced::widget::tree::State,
}

impl IssTextTreeState {
    #[inline]
    pub(crate) fn new<P: Paragraph + 'static>(meta: crate::iss_box::IssItemMeta) -> Self {
        Self {
            meta,
            base_sr_only: meta.is_sr_only,
            last_hidden: false,
            inner: iced::advanced::widget::tree::State::new(IssTextState::<P>::default()),
        }
    }

    #[inline]
    pub(crate) fn state_ref<P: Paragraph + 'static>(&self) -> &IssTextState<P> {
        self.inner.downcast_ref::<IssTextState<P>>()
    }

    #[inline]
    pub(crate) fn state_mut<P: Paragraph + 'static>(&mut self) -> &mut IssTextState<P> {
        self.inner.downcast_mut::<IssTextState<P>>()
    }
}

#[inline]
pub(crate) fn read_iss_text_item_meta(
    tree: &iced::advanced::widget::tree::Tree,
) -> Option<crate::iss_box::IssItemMeta> {
    if tree.tag == iced::advanced::widget::tree::Tag::of::<IssTextTreeState>() {
        Some(tree.state.downcast_ref::<IssTextTreeState>().meta)
    } else {
        None
    }
}

#[inline]
pub(crate) fn is_iss_text_tree(tree: &iced::advanced::widget::tree::Tree) -> bool {
    tree.tag == iced::advanced::widget::tree::Tag::of::<IssTextTreeState>()
}

#[inline]
pub(crate) fn is_iss_text_tree_may_hide(tree: &iced::advanced::widget::tree::Tree) -> bool {
    if tree.tag == iced::advanced::widget::tree::Tag::of::<IssTextTreeState>() {
        let ts = tree.state.downcast_ref::<IssTextTreeState>();
        ts.base_sr_only
            || ts.meta.is_sr_only
            || ts.last_hidden
            || crate::selector_ctx::has_active_inherited_ops()
    } else {
        false
    }
}

#[inline]
pub(crate) fn is_iss_text_tree_hidden(tree: &iced::advanced::widget::tree::Tree) -> bool {
    tree.tag == iced::advanced::widget::tree::Tag::of::<IssTextTreeState>()
        && tree.state.downcast_ref::<IssTextTreeState>().last_hidden
}

/// Returns the cached text+style fingerprint hash for an [`IssText`] tree node, if applicable.
#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn iss_text_cached_hash<P: Paragraph + 'static>(tree: &iced::advanced::widget::tree::Tree) -> Option<u64> {
    if tree.tag == iced::advanced::widget::tree::Tag::of::<IssTextTreeState>() {
        let st = tree.state.downcast_ref::<IssTextTreeState>().state_ref::<P>();
        if st.cached_key.is_some() {
            return Some(st.cached_hash);
        }
    }
    None
}

impl<P: Paragraph> IssTextState<P> {
    #[inline]
    pub(super) fn matches_key(&self, content: &str, props: TextStylePropsKey) -> bool {
        self.cached_key
            .as_ref()
            .is_some_and(|k| k.props == props && k.content == content)
    }

    #[inline]
    pub(super) fn store_key(&mut self, content: &str, props: TextStylePropsKey) {
        if let Some(ref mut k) = self.cached_key {
            k.content.clear();
            k.content.push_str(content);
            k.props = props;
            self.cached_hash = k.hash_u64();
        } else {
            let key = TextStyleKey {
                content: content.to_owned(),
                props,
            };
            self.cached_hash = key.hash_u64();
            self.cached_key = Some(key);
        }
    }
}

#[inline]
fn resolve_text_axis_len(opt: Option<IssLength>, base: Length, avail: f32) -> Length {
    if !avail.is_finite() {
        return base;
    }
    match opt {
        Some(IssLength::Fraction(n, d)) if d > 0 => {
            Length::Fixed((avail * (f32::from(n) / f32::from(d))).max(0.0))
        }
        Some(IssLength::Percent(p)) => Length::Fixed((avail * (p / 100.0)).max(0.0)),
        Some(IssLength::CalcLinear(p, x)) => {
            Length::Fixed(IssLength::eval_calc_linear(p, x, avail).max(0.0))
        }
        _ => base,
    }
}

impl<'a> TextConfig<'a> {
    /// Applies active ancestor container typography (`text-shadow`, `text-decoration-*`,
    /// `line-clamp`, `letter-spacing`, `word-spacing`, `text-transform`) when unset on `self`.
    pub(super) fn with_inherited_typo(
        &self,
        inh: &crate::frame_context::InheritedTypoFrame,
    ) -> TextConfig<'a> {
        let mut out = self.clone();
        if !out.has_explicit_text_shadow
            && let Some(ref ts) = inh.text_shadows {
                out.text_shadows = ts.clone();
                out.has_text_shadow_prop = !ts.is_empty();
            }
        if !out.has_explicit_decoration_line
            && let Some(dl) = inh.decoration_line
                && dl.has_any_line() {
                    out.decoration_line = dl;
                    if out.decoration_color.is_none() {
                        out.decoration_color = inh.decoration_color;
                    }
                    if !out.has_explicit_decoration_style
                        && let Some(ds) = inh.decoration_style {
                            out.decoration_style = ds;
                        }
                    if !out.has_explicit_decoration_thickness
                        && let Some(dt) = inh.decoration_thickness {
                            out.decoration_thickness = dt;
                        }
                    if !out.has_explicit_underline_offset
                        && let Some(uo) = inh.underline_offset {
                            out.underline_offset = uo;
                        }
                    if !out.has_explicit_decoration_skip_ink
                        && let Some(sk) = inh.decoration_skip_ink {
                            out.decoration_skip_ink = sk;
                        }
                }
        if !out.has_explicit_line_clamp
            && let Some(iss_core::LineClamp::Lines(n)) = inh.line_clamp
                && n >= 1 {
                    out.line_clamp = Some(n);
                    out.clip_overflow = true;
                }
        if out.letter_spacing.is_none() {
            out.letter_spacing = inh.letter_spacing;
        }
        if out.word_spacing.is_none() {
            out.word_spacing = inh.word_spacing;
        }
        if !out.has_explicit_text_transform
            && let Some(tt) = inh.text_transform {
                out.content = super::apply_text_transform_cow(out.content, Some(tt));
            }
        if !out.has_explicit_writing_mode
            && let Some(wm) = inh.writing_mode {
                out.writing_mode = wm;
            }
        if !out.has_explicit_text_orientation
            && let Some(to) = inh.text_orientation {
                out.text_orientation = to;
            }
        out
    }

    /// Applies active ancestor [`crate::frame_context::ListScope`] typography (`font`, `font-size`,
    /// `line-height`, `color`) from enclosing `<ul>`/`<ol>` when unset on `self`.
    pub(super) fn with_list_scope(&self, scope: crate::frame_context::ListScope) -> TextConfig<'a> {
        let mut out = self.clone();
        if out.font_size.is_none() {
            out.font_size = scope.font_size;
        }
        if out.line_height.is_none() {
            out.line_height = scope.line_height;
        }
        if out.font_override.family.is_none() {
            out.font_override.family = scope.font_override.family;
        }
        if out.font_override.weight.is_none() {
            out.font_override.weight = scope.font_override.weight;
        }
        if out.font_override.stretch.is_none() {
            out.font_override.stretch = scope.font_override.stretch;
        }
        if out.font_override.style.is_none() {
            out.font_override.style = scope.font_override.style;
        }
        if out.color.is_none() {
            out.color = scope.text_color;
        }
        out
    }

    #[inline]
    pub(super) fn can_use_native_paragraph(&self, inside_indent: f32) -> bool {
        !self.decoration_line.has_any_line()
            && self.word_spacing.is_none()
            && !self.font_features.has_custom_span_shaping()
            && self.text_align != TextAlign::Justify
            && self.line_clamp.is_none()
            && !self.truncate
            && self.text_overflow.is_none()
            && self.text_indent == 0.0
            && inside_indent == 0.0
            && !matches!(self.text_wrap, Some(TextWrap::Balance | TextWrap::Pretty))
            && !matches!(self.hyphens, Some(Hyphens::Manual | Hyphens::Auto))
            && matches!(self.white_space, WhiteSpace::Normal | WhiteSpace::Nowrap)
            && !self.clip_overflow
            && self.first_pseudo.is_none()
            && self.before_run.is_none()
            && self.after_run.is_none()
            && !self.writing_mode.is_vertical()
            && self.inline_deco.is_none()
            && self.block_box.is_none()
    }

    pub(super) fn layout_lines<Renderer>(
        &self,
        state: &mut IssTextState<Renderer::Paragraph>,
        renderer: &Renderer,
        limits: &layout::Limits,
        inside_indent: f32,
    ) -> layout::Node
    where
        Renderer: adv_text::Renderer<Font = Font> + 'static,
    {
        let rtl = crate::selector_ctx::is_current_direction_rtl();
        let resolved_font = self.font_override.resolve(renderer.default_font());

        let (probe_mode, in_throwaway_probe) = crate::frame_context::FrameContext::with(|fc| {
            (
                fc.layout_probe_mode.get(),
                fc.throwaway_probe_depth.get() > 0,
            )
        });
        if matches!(
            probe_mode,
            crate::frame_context::LayoutProbeMode::FlexContentMinMain { is_row: true }
        ) && (self.clip_overflow || self.truncate)
        {
            let resolved_size = self
                .font_size
                .unwrap_or_else(|| renderer.default_size().0);
            let lh = resolve_line_height_px(self.line_height, resolved_size);
            return layout::Node::new(Size::new(0.0, lh));
        }
        if matches!(
            probe_mode,
            crate::frame_context::LayoutProbeMode::MinContentWidth
                | crate::frame_context::LayoutProbeMode::FlexContentMinMain { is_row: true }
        ) {
            let resolved_size = self
                .font_size
                .map(Pixels)
                .unwrap_or_else(|| renderer.default_size());
            let iced_lh = resolve_iced_line_height(self.line_height, resolved_size.0);
            crate::frame_context::FrameContext::with(|fc| {
                if fc.first_baseline_probe_active.get() && fc.first_baseline_local_y.get().is_none()
                {
                    let lh_px = resolve_line_height_px(self.line_height, resolved_size.0);
                    fc.first_baseline_local_y.set(Some(
                        crate::typography::shaper::blink_estimated_baseline_y(
                            resolved_size.0,
                            lh_px,
                        ),
                    ));
                }
            });
            if self.writing_mode.is_vertical() {
                let lh_px = resolve_line_height_px(self.line_height, resolved_size.0);
                return layout::Node::new(Size::new(lh_px, lh_px));
            }
            let nowrap = matches!(self.white_space, WhiteSpace::Nowrap | WhiteSpace::Pre)
                || self.truncate;
            let tracking_px = self
                .letter_spacing
                .map_or(0.0, |ls| ls.resolve_px(resolved_size.0));
            if !nowrap
                && (matches!(self.word_break, Some(WordBreak::All))
                    || matches!(self.overflow_wrap, Some(OverflowWrap::Anywhere)))
            {
                let lh_px = resolve_line_height_px(self.line_height, resolved_size.0);
                let mut max_ch_w = 0.0_f32;
                let mut buf = [0u8; 4];
                for ch in self.content.chars() {
                    if ch == '\n' || ch == '\r' {
                        continue;
                    }
                    let cs = ch.encode_utf8(&mut buf);
                    let cw = if tracking_px.abs() > 1e-4
                        || self.tabular_nums
                        || !self.font_features.is_empty()
                    {
                        shape_raw_text_buffer(
                            cs,
                            resolved_font,
                            resolved_size.0,
                            iced_lh,
                            0.0,
                            Size::new(f32::INFINITY, f32::INFINITY),
                            adv_text::Wrapping::None,
                            adv_text::Alignment::Left,
                            alignment::Vertical::Top,
                            self.font_smoothing,
                            self.font_features.tags(),
                        )
                        .min_bounds
                        .width
                    } else {
                        super::wrap::measure_str_plain_width::<Renderer::Paragraph>(
                            cs,
                            resolved_font,
                            resolved_size.0,
                            iced_lh,
                        )
                    };
                    max_ch_w = max_ch_w.max(cw);
                }
                return layout::Node::new(Size::new(max_ch_w, lh_px));
            }
            let wrapping = if nowrap {
                adv_text::Wrapping::None
            } else {
                adv_text::Wrapping::Word
            };
            let probe_bounds = Size::new(if nowrap { f32::INFINITY } else { 1.0 }, f32::INFINITY);
            let sz = if tracking_px.abs() > 1e-4 || self.tabular_nums || !self.font_features.is_empty()
            {
                shape_raw_text_buffer(
                    &self.content,
                    resolved_font,
                    resolved_size.0,
                    iced_lh,
                    tracking_px,
                    probe_bounds,
                    wrapping,
                    adv_text::Alignment::Left,
                    alignment::Vertical::Top,
                    self.font_smoothing,
                    self.font_features.tags(),
                )
                .min_bounds
            } else {
                Renderer::Paragraph::with_text(adv_text::Text {
                    content: &self.content,
                    bounds: probe_bounds,
                    size: resolved_size,
                    line_height: iced_lh,
                    font: resolved_font,
                    align_x: adv_text::Alignment::Left,
                    align_y: alignment::Vertical::Top,
                    shaping: adv_text::Shaping::Advanced,
                    wrapping,
                })
                .min_bounds()
            };
            return layout::Node::new(sz);
        }

        if self.writing_mode.is_vertical() {
            let eff_w = resolve_text_axis_len(self.style_width, self.width, limits.max().width);
            let eff_h = resolve_text_axis_len(self.style_height, self.height, limits.max().height);
            let font_sz = self
                .font_size
                .unwrap_or_else(|| renderer.default_size().0);
            let line_h_px = resolve_line_height_px(self.line_height, font_sz);
            let iced_lh = adv_text::LineHeight::Absolute(Pixels(line_h_px));
            let tracking_px = self
                .letter_spacing
                .map_or(0.0, |ls| ls.resolve_px(font_sz));
            let v_limits = limits.width(eff_w).height(eff_h);
            let props = TextStylePropsKey::from_config(
                self,
                false,
                font_sz,
                resolved_font,
                0.0,
                rtl,
                v_limits.max().width,
                v_limits.max().height,
            );
            if state.vertical.is_some() && state.matches_key(&self.content, props) {
                state.cached_rtl = rtl;
                return layout::Node::new(v_limits.resolve(eff_w, eff_h, state.total_size));
            }
            let is_upright = matches!(
                self.writing_mode,
                WritingMode::VerticalRl | WritingMode::VerticalLr
            ) && self.text_orientation == TextOrientation::Upright;
            let (vert_layout, natural_sz) = if is_upright {
                // OpenType / HarfBuzz synthesized vertical advance for upright Latin glyphs
                // without a `vmtx` table equals `ascender + descender` (~1.23em for Inter).
                let pitch = (font_sz * 1.23 + tracking_px).max(font_sz * 0.9);
                let char_lh_px = pitch.ceil().max(font_sz);
                let char_iced_lh = adv_text::LineHeight::Absolute(Pixels(char_lh_px));
                let mut max_ch_w = 0.0_f32;
                let mut raw_chars: Vec<(f32, Renderer::Paragraph, Option<RawTextBuffer>)> = Vec::new();
                for ch in self.content.chars() {
                    if ch == '\n' || ch == '\r' {
                        continue;
                    }
                    let mut buf = [0u8; 4];
                    let cs = ch.encode_utf8(&mut buf);
                    let raw_c = crate::backend::renderer_supports_raw_text::<Renderer>().then(|| {
                        shape_raw_text_buffer(
                            cs,
                            resolved_font,
                            font_sz,
                            char_iced_lh,
                            0.0,
                            Size::new(f32::INFINITY, f32::INFINITY),
                            adv_text::Wrapping::None,
                            adv_text::Alignment::Left,
                            alignment::Vertical::Top,
                            self.font_smoothing,
                            self.font_features.tags(),
                        )
                    });
                    let (cw, cpara) =
                        measure_str_plain::<Renderer::Paragraph>(cs, resolved_font, font_sz, char_iced_lh);
                    let w = raw_c.as_ref().map_or(cw, |r| r.min_bounds.width);
                    max_ch_w = max_ch_w.max(w);
                    raw_chars.push((w, cpara, raw_c));
                }
                let col_w = line_h_px.max(max_ch_w);
                let glyphs: Vec<(f32, Renderer::Paragraph, Option<RawTextBuffer>)> = raw_chars
                    .into_iter()
                    .map(|(w, p, r)| (((col_w - w) * 0.5).max(0.0), p, r))
                    .collect();
                let total_h = (glyphs.len().max(1) as f32) * pitch;
                (
                    VerticalTextLayout::Upright {
                        col_w,
                        pitch,
                        glyphs,
                    },
                    Size::new(col_w, total_h),
                )
            } else {
                let inline_max = if v_limits.max().height.is_finite() {
                    v_limits.max().height
                } else {
                    f32::INFINITY
                };
                let mut raw = shape_raw_text_buffer(
                    &self.content,
                    resolved_font,
                    font_sz,
                    iced_lh,
                    tracking_px,
                    Size::new(inline_max, f32::INFINITY),
                    self.fast_wrapping,
                    adv_text::Alignment::Left,
                    alignment::Vertical::Top,
                    self.font_smoothing,
                    self.font_features.tags(),
                );
                // Strip any trailing positive letter-spacing and horizontal-wrap safety pad from
                // the rotated inline extent so `justify-center` centers visual glyph ink accurately.
                if let Some(first_run) = raw.buffer.layout_runs().next() {
                    let visual_w = (first_run.line_w - tracking_px.max(0.0)).max(1.0);
                    if visual_w < raw.min_bounds.width {
                        raw.min_bounds.width = visual_w;
                    }
                }
                let sz = Size::new(raw.min_bounds.height, raw.min_bounds.width);
                let clockwise = self.writing_mode != WritingMode::SidewaysLr;
                (VerticalTextLayout::Rotated { raw, clockwise }, sz)
            };
            if !in_throwaway_probe {
                state.native_para = None;
                state.raw_buffer = None;
                state.drop_cap = None;
                state.lines.clear();
                state.multicol_layout = None;
                state.vertical = Some(vert_layout);
                state.total_size = natural_sz;
                state.line_h_px = line_h_px;
                state.font_sz_px = font_sz;
                state.resolved_font = resolved_font;
                state.cached_rtl = rtl;
                state.store_key(&self.content, props);
                state.shape_count = state.shape_count.saturating_add(1);
            }
            return layout::Node::new(v_limits.resolve(eff_w, eff_h, natural_sz));
        }

        let multicol_ctx = crate::frame_context::FrameContext::with(|fc| fc.multicol_text_ctx.get())
            .filter(|mc| mc.col_count > 1 && mc.col_w > 0.0);
        let active_floats = crate::frame_context::FrameContext::with(|fc| {
            fc.float_exclusions
                .borrow()
                .last()
                .filter(|fl| !fl.is_empty())
                .cloned()
        });

        if multicol_ctx.is_none()
            && active_floats.is_none()
            && self.can_use_native_paragraph(inside_indent)
        {
            let eff_w = resolve_text_axis_len(self.style_width, self.fast_width, limits.max().width);
            let eff_h = resolve_text_axis_len(self.style_height, self.height, limits.max().height);
            let resolved_size = self
                .font_size
                .map(Pixels)
                .unwrap_or_else(|| renderer.default_size());
            let iced_lh = resolve_iced_line_height(self.line_height, resolved_size.0);
            crate::frame_context::FrameContext::with(|fc| {
                if fc.first_baseline_probe_active.get() && fc.first_baseline_local_y.get().is_none()
                {
                    let lh_px = resolve_line_height_px(self.line_height, resolved_size.0);
                    fc.first_baseline_local_y.set(Some(
                        crate::typography::shaper::blink_estimated_baseline_y(
                            resolved_size.0,
                            lh_px,
                        ),
                    ));
                }
            });
            let h_align = resolve_horizontal_align_dir(Some(self.text_align), rtl);
            let tracking_px = self
                .letter_spacing
                .map_or(0.0, |ls| ls.resolve_px(resolved_size.0));

            return layout::sized(limits, eff_w, eff_h, |inner_limits| {
                let bounds = inner_limits.max();
                let props = TextStylePropsKey::from_config(
                    self,
                    true,
                    resolved_size.0,
                    resolved_font,
                    0.0,
                    rtl,
                    bounds.width,
                    bounds.height,
                );
                let has_primary = state.native_para.is_some() || state.raw_buffer.is_some();
                if has_primary && state.matches_key(&self.content, props) {
                    return state.total_size;
                }
                if !in_throwaway_probe {
                    let has_alt = state.alt_native_para.is_some() || state.alt_raw_buffer.is_some();
                    if has_alt
                        && state
                            .alt_key
                            .as_ref()
                            .is_some_and(|k| k.props == props && k.content == self.content.as_ref())
                    {
                        std::mem::swap(&mut state.native_para, &mut state.alt_native_para);
                        std::mem::swap(&mut state.raw_buffer, &mut state.alt_raw_buffer);
                        std::mem::swap(&mut state.total_size, &mut state.alt_total_size);
                        std::mem::swap(&mut state.cached_key, &mut state.alt_key);
                        std::mem::swap(&mut state.cached_hash, &mut state.alt_hash);
                        state.font_sz_px = resolved_size.0;
                        state.resolved_font = resolved_font;
                        state.cached_rtl = rtl;
                        return state.total_size;
                    }
                    // Demote previous primary slot into secondary probe/final slot before shaping.
                    if has_primary {
                        state.alt_native_para = state.native_para.take();
                        state.alt_raw_buffer = state.raw_buffer.take();
                        state.alt_total_size = state.total_size;
                        state.alt_key = state.cached_key.take();
                        state.alt_hash = state.cached_hash;
                    }
                }
                let shaping = adv_text::Shaping::Advanced;
                let raw_buf = crate::backend::renderer_supports_raw_text::<Renderer>().then(|| {
                    shape_raw_text_buffer(
                        &self.content,
                        resolved_font,
                        resolved_size.0,
                        iced_lh,
                        tracking_px,
                        bounds,
                        self.fast_wrapping,
                        h_align.into(),
                        alignment::Vertical::Top,
                        self.font_smoothing,
                        self.font_features.tags(),
                    )
                });
                let need_native_para = raw_buf.is_none();
                let para = need_native_para.then(|| {
                    Renderer::Paragraph::with_text(adv_text::Text {
                        content: &self.content,
                        bounds,
                        size: resolved_size,
                        line_height: iced_lh,
                        font: resolved_font,
                        align_x: h_align.into(),
                        align_y: alignment::Vertical::Top,
                        shaping,
                        wrapping: self.fast_wrapping,
                    })
                });
                let mut eff_min_b = raw_buf
                    .as_ref()
                    .map(|r| r.min_bounds)
                    .or_else(|| para.as_ref().map(Paragraph::min_bounds))
                    .unwrap_or(Size::ZERO);
                // CSS Sizing L3 4.1 shrink-to-fit width: when text soft-wraps against a finite
                // `bounds.width` (e.g. `max-w-[76px]`), `min(max-content, available)` equals
                // `bounds.width`, not the shorter wrapped line width.
                if bounds.width.is_finite()
                    && bounds.width > 0.0
                    && self.fast_wrapping != text::Wrapping::None
                {
                    let lh_px = resolve_line_height_px(self.line_height, resolved_size.0).max(1.0);
                    let explicit_paras = self.content.split('\n').count().max(1);
                    let laid_out_lines = (eff_min_b.height / lh_px).round().max(1.0) as usize;
                    if laid_out_lines > explicit_paras {
                        eff_min_b.width = eff_min_b.width.max(bounds.width);
                    }
                }
                if !in_throwaway_probe {
                    state.native_para = para;
                    state.raw_buffer = raw_buf;
                    state.vertical = None;
                    state.drop_cap = None;
                    state.lines.clear();
                    state.total_size = eff_min_b;
                    state.font_sz_px = resolved_size.0;
                    state.resolved_font = resolved_font;
                    state.cached_rtl = rtl;
                    state.store_key(&self.content, props);
                    state.shape_count = state.shape_count.saturating_add(1);
                }
                eff_min_b
            });
        }

        let (bb_inset_h, bb_inset_v, bb_extra_w, bb_extra_h) = if let Some(ref bb) = self.block_box {
            let ih = bb.deco.padding[3]
                + bb.deco.padding[1]
                + bb.deco.border_widths[3]
                + bb.deco.border_widths[1];
            let iv = bb.deco.padding[0]
                + bb.deco.padding[2]
                + bb.deco.border_widths[0]
                + bb.deco.border_widths[2];
            if bb.box_sizing == iss_core::BoxSizing::Content {
                (ih, iv, ih, iv)
            } else {
                (ih, iv, 0.0, 0.0)
            }
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };
        let raw_eff_w = resolve_text_axis_len(self.style_width, self.width, limits.max().width);
        let raw_eff_h = resolve_text_axis_len(self.style_height, self.height, limits.max().height);
        let explicit_outer_w = if self.block_box.is_some() && self.style_width.is_some() {
            match raw_eff_w {
                Length::Fixed(px) => Some((px + bb_extra_w).max(0.0)),
                Length::Fill if limits.max().width.is_finite() => {
                    Some((limits.max().width + bb_extra_w).max(0.0))
                }
                _ => None,
            }
        } else {
            None
        };
        let explicit_outer_h = if self.block_box.is_some() && self.style_height.is_some() {
            match raw_eff_h {
                Length::Fixed(px) => Some((px + bb_extra_h).max(0.0)),
                Length::Fill if limits.max().height.is_finite() => {
                    Some((limits.max().height + bb_extra_h).max(0.0))
                }
                _ => None,
            }
        } else {
            None
        };
        let eff_w = explicit_outer_w.map_or(raw_eff_w, Length::Fixed);
        let eff_h = explicit_outer_h.map_or(raw_eff_h, Length::Fixed);
        let adj_limits = if explicit_outer_w.is_some() || explicit_outer_h.is_some() {
            let max_s = Size::new(
                explicit_outer_w.map_or(limits.max().width, |ow| limits.max().width.max(ow)),
                explicit_outer_h.map_or(limits.max().height, |oh| limits.max().height.max(oh)),
            );
            layout::Limits::new(limits.min(), max_s)
        } else {
            *limits
        };
        let limits = adj_limits.width(eff_w).height(eff_h);
        let max_w = multicol_ctx.map_or_else(
            || {
                let outer_max_w = explicit_outer_w.unwrap_or(limits.max().width);
                if outer_max_w.is_finite() {
                    (outer_max_w - bb_inset_h).max(0.0)
                } else {
                    f32::INFINITY
                }
            },
            |mc| mc.col_w,
        );
        let font_sz = self
            .font_size
            .unwrap_or_else(|| renderer.default_size().0);
        crate::frame_context::FrameContext::with(|fc| {
            if fc.first_baseline_probe_active.get() && fc.first_baseline_local_y.get().is_none() {
                let lh_px = resolve_line_height_px(self.line_height, font_sz);
                fc.first_baseline_local_y.set(Some(
                    crate::typography::shaper::blink_estimated_baseline_y(font_sz, lh_px),
                ));
            }
        });
        // Extended line-wrapping and span widths are independent of `rtl` (only `draw()`
        // horizontal alignment reads `state.cached_rtl`), so pass `rtl = false` in `props`
        // and update `state.cached_rtl` in O(1) on cache hits!
        let props = TextStylePropsKey::from_config(
            self,
            false,
            font_sz,
            resolved_font,
            inside_indent,
            false,
            max_w,
            f32::INFINITY,
        );
        if state.native_para.is_none() && state.matches_key(&self.content, props) {
            if !in_throwaway_probe {
                state.cached_rtl = rtl;
            }
            if let Some(mc_out) = state.multicol_layout {
                crate::frame_context::FrameContext::with(|fc| {
                    fc.multicol_text_used_cols.set(mc_out.cols_used);
                });
                return layout::Node::new(state.total_size);
            }
            let resolved = limits.resolve(eff_w, eff_h, state.total_size);
            return layout::Node::new(resolved);
        }
        // Check secondary 2-slot extended cache (probe vs final) before re-wrapping.
        if state.alt_native_para.is_none()
            && state
                .alt_key
                .as_ref()
                .is_some_and(|k| k.props == props && k.content == self.content.as_ref())
        {
            if in_throwaway_probe {
                if let Some(mc_out) = state.alt_multicol_layout {
                    crate::frame_context::FrameContext::with(|fc| {
                        fc.multicol_text_used_cols.set(mc_out.cols_used);
                    });
                    return layout::Node::new(state.alt_total_size);
                }
                let resolved = limits.resolve(eff_w, eff_h, state.alt_total_size);
                return layout::Node::new(resolved);
            }
            std::mem::swap(&mut state.lines, &mut state.alt_lines);
            std::mem::swap(&mut state.drop_cap, &mut state.alt_drop_cap);
            std::mem::swap(&mut state.multicol_layout, &mut state.alt_multicol_layout);
            std::mem::swap(&mut state.total_size, &mut state.alt_total_size);
            std::mem::swap(&mut state.cached_key, &mut state.alt_key);
            std::mem::swap(&mut state.cached_hash, &mut state.alt_hash);
            state.native_para = None;
            state.raw_buffer = None;
            state.cached_rtl = rtl;
            if let Some(mc_out) = state.multicol_layout {
                crate::frame_context::FrameContext::with(|fc| {
                    fc.multicol_text_used_cols.set(mc_out.cols_used);
                });
                return layout::Node::new(state.total_size);
            }
            let resolved = limits.resolve(eff_w, eff_h, state.total_size);
            return layout::Node::new(resolved);
        }
        if !in_throwaway_probe {
            // Demote current extended primary slot into alt slot before re-wrapping.
            if state.native_para.is_none() && state.cached_key.is_some() {
                state.alt_native_para = None;
                state.alt_raw_buffer = None;
                state.alt_lines = std::mem::take(&mut state.lines);
                state.alt_drop_cap = state.drop_cap.take();
                state.alt_multicol_layout = state.multicol_layout.take();
                state.alt_total_size = state.total_size;
                state.alt_key = state.cached_key.take();
                state.alt_hash = state.cached_hash;
            }

            state.native_para = None;
            state.raw_buffer = None;
            state.vertical = None;
            state.drop_cap = None;
            state.multicol_layout = None;
        }

        let line_h_px = resolve_line_height_px(self.line_height, font_sz);
        let iced_lh = adv_text::LineHeight::Absolute(Pixels(line_h_px));
        let tracking_px = self
            .letter_spacing
            .map_or(0.0, |ls| ls.resolve_px(font_sz));
        let word_spacing_px = self
            .word_spacing
            .map_or(0.0, |ws| ws.resolve_px(font_sz));

        let first_indent = self.text_indent + inside_indent;
        let wrap_cfg = WrapConfig {
            allow_wrap: !self.truncate
                && !matches!(self.white_space, WhiteSpace::Nowrap | WhiteSpace::Pre)
                && !matches!(self.text_wrap, Some(TextWrap::Nowrap)),
            break_all: matches!(self.word_break, Some(WordBreak::All)),
            break_word: matches!(
                self.overflow_wrap,
                Some(OverflowWrap::BreakWord | OverflowWrap::Anywhere)
            ),
            hyphens_manual: matches!(self.hyphens, Some(Hyphens::Manual)),
            hyphens_auto: matches!(self.hyphens, Some(Hyphens::Auto)),
            preserve_spaces: matches!(
                self.white_space,
                WhiteSpace::Pre | WhiteSpace::PreWrap | WhiteSpace::BreakSpaces
            ),
            break_spaces: matches!(self.white_space, WhiteSpace::BreakSpaces),
            font: resolved_font,
            size: font_sz,
            line_height: iced_lh,
            tracking_px,
            word_spacing_px,
            tabular_nums: self.tabular_nums,
            smoothing: self.font_smoothing,
            features: iss_core::storage::SmallCopyCow::from_slice(self.font_features.tags()),
        };

        // Extract optional `::first-letter` drop-cap or inline enlarged first character.
        let fl_cfg = self.first_pseudo.as_deref();
        let first_line_style = fl_cfg.and_then(|c| c.first_line.as_ref());
        let first_letter_style = fl_cfg.and_then(|c| c.first_letter.as_ref());

        let mut drop_cap_indent = 0.0_f32;
        let mut drop_cap_lines = 0usize;
        let mut drop_cap_min_h = 0.0_f32;
        let mut pending_drop_cap: Option<PlacedDropCap<Renderer::Paragraph>> = None;
        let mut inline_first_letter: Option<(PlacedSpan<Renderer::Paragraph>, f32)> = None;
        let mut body_content: &str = &self.content;

        if let Some(flet) = first_letter_style {
            let mut chars = body_content.chars();
            if let Some(first_ch) = chars.next() {
                body_content = chars.as_str();
                let raw_ch = first_ch.to_string();
                let xform = flet
                    .text_transform
                    .or_else(|| first_line_style.and_then(|fl| fl.text_transform));
                let cap_str = apply_text_transform(&raw_ch, xform);
                let cap_font = flet.font.unwrap_or(resolved_font);
                let cap_sz = flet.font_size.unwrap_or(font_sz);
                let cap_lh_px = match flet.line_height {
                    Some(LineHeight::Absolute(px)) => px,
                    Some(LineHeight::Relative(r)) => (cap_sz * r).round(),
                    None => (cap_sz * 1.0).round(),
                };
                let cap_lh = adv_text::LineHeight::Absolute(Pixels(cap_lh_px));
                let (cap_w, cap_para) =
                    measure_str_plain::<Renderer::Paragraph>(&cap_str, cap_font, cap_sz, cap_lh);
                let cap_color = flet
                    .color
                    .or_else(|| first_line_style.and_then(|fl| fl.color));
                if flet.float_left {
                    let cap_box_w = cap_w + flet.pad[3] + flet.pad[1];
                    let cap_box_h = cap_lh_px + flet.pad[0] + flet.pad[2];
                    drop_cap_indent = flet.margin[3] + cap_box_w + flet.margin[1];
                    let total_cap_h = flet.margin[0] + cap_box_h + flet.margin[2];
                    drop_cap_lines = (total_cap_h / line_h_px).ceil().max(1.0) as usize;
                    drop_cap_min_h = total_cap_h;
                    let cap_y_cal = if cap_sz >= 20.0 { -1.0 } else { 0.0 };
                    pending_drop_cap = Some(PlacedDropCap {
                        para: cap_para,
                        x: flet.margin[3] + flet.pad[3],
                        y: flet.margin[0] + flet.pad[0] + cap_y_cal,
                        box_rect: Rectangle {
                            x: flet.margin[3],
                            y: flet.margin[0],
                            width: cap_box_w,
                            height: cap_box_h,
                        },
                        color: cap_color,
                        bg: flet.bg,
                        radius: flet.radius,
                    });
                } else {
                    let cap_adv = flet.margin[3] + cap_w + flet.margin[1];
                    let y_off = ((line_h_px - cap_lh_px) * 0.5).min(0.0);
                    inline_first_letter = Some((
                        PlacedSpan {
                            x_offset: flet.margin[3],
                            y_offset: y_off,
                            para: cap_para,
                            raw_buf: None,
                            color_override: cap_color,
                            bg_box: flet.bg.map(|bg| SpanBgBox {
                                bg,
                                pad: flet.pad,
                                radius: flet.radius,
                                width: cap_w + flet.pad[3] + flet.pad[1],
                                height: cap_lh_px + flet.pad[0] + flet.pad[2],
                                border_widths: [0.0; 4],
                                border_color: None,
                            }),
                            extra: SpanExtra::None,
                        },
                        cap_adv,
                    ));
                }
            }
        }

        // Pre-measure optional inline `::before` and `::after` text runs.
        let measure_inline_pseudo = |run: &crate::pseudo::InlinePseudoRun| {
            let rf = run.font.unwrap_or(resolved_font);
            let rsz = run.font_size.unwrap_or(font_sz);
            let rlh = adv_text::LineHeight::Absolute(Pixels((rsz * 1.25).round()));
            let (rw, rpara) = measure_str_plain::<Renderer::Paragraph>(&run.text, rf, rsz, rlh);
            let b_h = run.border_widths[3] + run.border_widths[1];
            let b_v = run.border_widths[0] + run.border_widths[2];
            let p_h = run.pad[3] + run.pad[1];
            let p_v = run.pad[0] + run.pad[2];
            let use_explicit_box = run.is_inline_block || run.text.is_empty();
            let box_w = if use_explicit_box
                && let Some(w) = run.width
            {
                if run.box_sizing == iss_core::BoxSizing::Content {
                    w + p_h + b_h
                } else {
                    w.max(p_h + b_h)
                }
            } else {
                rw + p_h + b_h
            };
            let box_h = if use_explicit_box
                && let Some(h) = run.height
            {
                if run.box_sizing == iss_core::BoxSizing::Content {
                    h + p_v + b_v
                } else {
                    h.max(p_v + b_v)
                }
            } else if run.text.is_empty() && run.width.is_some() {
                p_v + b_v
            } else {
                (rsz * 1.25).round() + p_v + b_v
            };
            let total_adv = run.margin[3] + box_w + run.margin[1];
            let y_off = if run.is_inline_block && run.text.is_empty() {
                let baseline = super::shaper::blink_estimated_baseline_y(font_sz, line_h_px);
                (baseline - box_h).round()
            } else {
                ((line_h_px - box_h) * 0.5).round()
            };
            let has_border = run.border_widths.iter().any(|&w| w > 0.0)
                && run.border_color.is_some();
            let bg_box = if run.bg.is_some() || has_border {
                Some(SpanBgBox {
                    bg: run.bg.unwrap_or(Color::TRANSPARENT),
                    pad: run.pad,
                    radius: run.radius,
                    width: box_w,
                    height: box_h,
                    border_widths: run.border_widths,
                    border_color: run.border_color,
                })
            } else {
                None
            };
            (
                run.margin[3],
                run.pad,
                run.border_widths,
                bg_box,
                run.color,
                y_off,
                rpara,
                total_adv,
            )
        };
        let before_span_info = self.before_run.as_deref().map(|run| {
            let (ml, pad, bw, bg_box, col, y_off, rpara, total_adv) = measure_inline_pseudo(run);
            (
                PlacedSpan {
                    x_offset: ml + bw[3] + pad[3],
                    y_offset: y_off + bw[0] + pad[0],
                    para: rpara,
                    raw_buf: None,
                    color_override: col,
                    bg_box,
                    extra: SpanExtra::None,
                },
                total_adv,
            )
        });
        let after_span_info = self.after_run.as_deref().map(measure_inline_pseudo);

        let extra_line0_indent = inline_first_letter.as_ref().map_or(0.0, |(_, a)| *a)
            + before_span_info.as_ref().map_or(0.0, |(_, a)| *a);

        let (inline_clone_h_inset, inline_slice_first_indent) = if let Some(ref deco) = self.inline_deco {
            let [_, pr, _, pl] = deco.padding;
            let [_, br, _, bl] = deco.border_widths;
            if deco.mode == iss_core::BoxDecorationBreak::Clone {
                (bl + pl + pr + br, 0.0)
            } else {
                (0.0, bl + pl)
            }
        } else {
            (0.0, 0.0)
        };

        let shifted_floats = active_floats.map(|fl| {
            if let Some(ref bb) = self.block_box {
                let dx = bb.deco.border_widths[3] + bb.deco.padding[3];
                let dy = bb.deco.border_widths[0] + bb.deco.padding[0];
                if dx != 0.0 || dy != 0.0 {
                    fl.shifted(dx, dy)
                } else {
                    fl
                }
            } else {
                fl
            }
        });
        let mut raw_lines: Vec<(String, f32, f32, bool)> = Vec::new();
        let mut did_soft_wrap = false;
        let mut pre_balance_w: f32 = 0.0;
        let paragraphs: Vec<&str> = body_content.split('\n').collect();
        for (p_idx, raw_para_str) in paragraphs.iter().enumerate() {
            let auto_hyph: Cow<'_, str> = if matches!(self.hyphens, Some(Hyphens::Auto)) {
                super::hyphenate::insert_soft_hyphens_auto(raw_para_str)
            } else {
                Cow::Borrowed(*raw_para_str)
            };
            let para_str: &str = auto_hyph.as_ref();
            let para_start_y = (raw_lines.len() as f32) * line_h_px;
            let float_wrap_ctx = shifted_floats
                .as_ref()
                .map(|fl| (fl, para_start_y, line_h_px));
            let p_indent = if p_idx == 0 {
                first_indent + extra_line0_indent + inline_slice_first_indent
            } else {
                0.0
            };
            let base_max_w = if max_w.is_finite() && inline_clone_h_inset > 0.0 {
                (max_w - inline_clone_h_inset).max(1.0)
            } else {
                max_w
            };
            let eff_max_w = if p_idx == 0 && drop_cap_lines > 0 && base_max_w.is_finite() {
                (base_max_w - drop_cap_indent).max(1.0)
            } else {
                base_max_w
            };
            let mut wrapped = if p_idx == 0
                && wrap_cfg.allow_wrap
                && max_w.is_finite()
                && first_line_style.is_some_and(|fl| {
                    fl.text_transform.is_some()
                        || fl.font.is_some()
                        || fl.font_size.is_some()
                        || fl.letter_spacing.is_some()
                })
            {
                let fl = first_line_style.unwrap();
                let fl_font = fl.font.unwrap_or(resolved_font);
                let fl_sz = fl.font_size.unwrap_or(font_sz);
                let fl_track = fl
                    .letter_spacing
                    .map_or(tracking_px, |ls| ls.resolve_px(fl_sz));
                let fl_wrap_cfg = WrapConfig {
                    font: fl_font,
                    size: fl_sz,
                    tracking_px: fl_track,
                    ..wrap_cfg.clone()
                };
                let transformed_para = apply_text_transform(para_str, fl.text_transform);
                let fl_wrapped = wrap_paragraph::<Renderer::Paragraph>(
                    &transformed_para,
                    eff_max_w,
                    p_indent,
                    &fl_wrap_cfg,
                );
                let line0_transformed_len = fl_wrapped.first().map_or(0, |(t, _, _)| t.len());
                if fl_wrapped.len() <= 1 || line0_transformed_len == 0 {
                    fl_wrapped
                } else {
                    // Split original `para_str` at the character boundary corresponding to
                    // `fl_wrapped[0].0` (handling both normal word wraps and mid-word `break-all`
                    // / `break-words` character splits) so lines 1.. stay untransformed.
                    let split_byte =
                        first_line_split_byte(para_str, &fl_wrapped[0].0, fl.text_transform);
                    let line0_raw = para_str[..split_byte].trim_end().to_owned();
                    let rest_raw = para_str[split_byte..].trim_start().to_owned();
                    let line0_w = fl_wrapped[0].1;
                    let line0_ind = fl_wrapped[0].2;
                    let mut out = vec![(line0_raw, line0_w, line0_ind)];
                    if !rest_raw.is_empty() {
                        let rem_max_w = if drop_cap_lines > 1 && max_w.is_finite() {
                            (max_w - drop_cap_indent).max(1.0)
                        } else {
                            max_w
                        };
                        let mut rest_lines = wrap_paragraph::<Renderer::Paragraph>(
                            &rest_raw,
                            rem_max_w,
                            0.0,
                            &wrap_cfg,
                        );
                        out.append(&mut rest_lines);
                    }
                    out
                }
            } else {
                wrap_paragraph_with_floats::<Renderer::Paragraph>(
                    para_str,
                    eff_max_w,
                    p_indent,
                    &wrap_cfg,
                    float_wrap_ctx,
                )
            };
            // If a floated drop-cap covers the first `drop_cap_lines` lines, re-wrap the remaining
            // text at full `max_w` after line `drop_cap_lines` so text flows naturally underneath!
            if p_idx == 0 && drop_cap_lines > 0 && wrapped.len() > drop_cap_lines && max_w.is_finite()
            {
                let mut prefix_lines: Vec<(String, f32, f32)> = wrapped
                    .drain(..drop_cap_lines)
                    .map(|(t, w, ind)| (t, w, ind + drop_cap_indent))
                    .collect();
                let remainder_text: String = wrapped
                    .into_iter()
                    .map(|(t, _, _)| t)
                    .collect::<Vec<_>>()
                    .join(" ");
                let mut rest_wrapped =
                    wrap_paragraph::<Renderer::Paragraph>(&remainder_text, max_w, 0.0, &wrap_cfg);
                prefix_lines.append(&mut rest_wrapped);
                wrapped = prefix_lines;
            } else if p_idx == 0 && drop_cap_lines > 0 {
                for (_, _, ind) in &mut wrapped {
                    *ind += drop_cap_indent;
                }
            }
            // `text-wrap: pretty`: Knuth-Plass-style DP minimizing raggedness and single-word orphans.
            if matches!(self.text_wrap, Some(TextWrap::Pretty))
                && wrap_cfg.allow_wrap
                && max_w.is_finite()
                && shifted_floats.is_none()
                && !(p_idx == 0 && drop_cap_lines > 0)
                && let Some(pretty) = wrap_paragraph_pretty::<Renderer::Paragraph>(
                    para_str,
                    eff_max_w,
                    p_indent,
                    &wrap_cfg,
                    &wrapped,
                )
            {
                wrapped = pretty;
            }
            // `text-wrap: balance`: binary-search narrower width preserving line count (2..=6 lines),
            // keeping any floated `first-letter:float-left` drop-cap exclusion zone intact and
            // preserving pre-balance intrinsic box width per CSS Text 4 §5.2 (`w-fit` never shrinks).
            if matches!(self.text_wrap, Some(TextWrap::Balance))
                && wrap_cfg.allow_wrap
                && max_w.is_finite()
                && (2..=6).contains(&wrapped.len())
            {
                let orig_max_w = wrapped
                    .iter()
                    .fold(0.0_f32, |acc, (_, w, ind)| acc.max(*w + *ind));
                pre_balance_w = pre_balance_w.max(orig_max_w);
                let target_count = wrapped.len();
                let has_dc = p_idx == 0 && drop_cap_lines > 0;
                let mut lo = if has_dc {
                    (max_w * 0.4).max(drop_cap_indent + 1.0).min(max_w)
                } else {
                    max_w * 0.4
                };
                let mut hi = max_w;
                for _ in 0..8 {
                    let mid = (lo + hi) * 0.5;
                    let trial = if has_dc {
                        let mut t = wrap_paragraph::<Renderer::Paragraph>(
                            para_str,
                            (mid - drop_cap_indent).max(1.0),
                            p_indent,
                            &wrap_cfg,
                        );
                        if t.len() > drop_cap_lines {
                            let mut prefix: Vec<(String, f32, f32)> = t
                                .drain(..drop_cap_lines)
                                .map(|(txt, w, ind)| (txt, w, ind + drop_cap_indent))
                                .collect();
                            let rem_text: String = t
                                .into_iter()
                                .map(|(txt, _, _)| txt)
                                .collect::<Vec<_>>()
                                .join(" ");
                            let mut rest = wrap_paragraph::<Renderer::Paragraph>(
                                &rem_text,
                                mid,
                                0.0,
                                &wrap_cfg,
                            );
                            prefix.append(&mut rest);
                            prefix
                        } else {
                            for (_, _, ind) in &mut t {
                                *ind += drop_cap_indent;
                            }
                            t
                        }
                    } else {
                        wrap_paragraph::<Renderer::Paragraph>(para_str, mid, p_indent, &wrap_cfg)
                    };
                    if trial.len() <= target_count {
                        wrapped = trial;
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
            }
            if wrapped.len() > 1 && wrap_cfg.allow_wrap && eff_max_w.is_finite() {
                did_soft_wrap = true;
            }
            let last = wrapped.len().saturating_sub(1);
            for (l_idx, (txt, w, ind)) in wrapped.into_iter().enumerate() {
                raw_lines.push((txt, w, ind, l_idx == last));
            }
        }

        // Apply `line-clamp` (N lines + ellipsis if overflowed, matching Chromium `-webkit-line-clamp`).
        if let Some(clamp_n) = self.line_clamp {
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
                let ell_w = measure_str_width::<Renderer::Paragraph>(&with_ell, &wrap_cfg);
                if ell_w <= avail + 0.25 {
                    *last_txt = with_ell;
                    *last_w = ell_w;
                } else {
                    let (trunc, tw) =
                        truncate_line_with_ellipsis::<Renderer::Paragraph>(last_txt, avail, &wrap_cfg);
                    *last_txt = trunc;
                    *last_w = tw;
                }
                raw_lines[last_idx].3 = true;
            }
        }

        // Apply `truncate` or `text-ellipsis` on single-line nowrap overflow ONLY when overflow
        // clips (`overflow != visible`) per CSS Overflow / MDN `text-overflow` spec!
        let want_ellipsis = self.truncate
            || (self.clip_overflow && matches!(self.text_overflow, Some(TextOverflow::Ellipsis)));
        if want_ellipsis && !wrap_cfg.allow_wrap && max_w.is_finite() {
            for (txt, w, ind, _) in &mut raw_lines {
                let avail = (max_w - *ind).max(1.0);
                if *w > avail + 0.25 {
                    let (trunc, tw) =
                        truncate_line_with_ellipsis::<Renderer::Paragraph>(txt, avail, &wrap_cfg);
                    *txt = trunc;
                    *w = tw;
                }
            }
        }

        if inline_slice_first_indent > 0.0
            && let Some(first_line) = raw_lines.first_mut()
        {
            first_line.2 = (first_line.2 - inline_slice_first_indent).max(0.0);
        }

        let total_raw_lines = raw_lines.len();
        let mut max_line_w: f32 = 0.0;
        for (l_idx, (_, w, ind, _)) in raw_lines.iter().enumerate() {
            let deco_extra = if let Some(ref deco) = self.inline_deco {
                let (pl, pr, bl, br, _) = deco.fragment_edges(l_idx, total_raw_lines);
                bl + pl + pr + br
            } else {
                0.0
            };
            max_line_w = max_line_w.max((*w + *ind + deco_extra).max(0.0));
        }
        if let Some((_, _, _, _, _, _, _, after_adv)) = &after_span_info
            && let Some((_, w, ind, _)) = raw_lines.last() {
                max_line_w = max_line_w.max((*w + *ind + *after_adv).max(0.0));
            }

        if pre_balance_w > 0.0 {
            max_line_w = max_line_w.max(pre_balance_w);
        }
        if (did_soft_wrap || shifted_floats.is_some())
            && max_w.is_finite()
            && self.inline_deco.is_none()
            && !matches!(self.text_wrap, Some(TextWrap::Balance))
        {
            max_line_w = max_line_w.max(max_w);
        }
        let total_h = ((raw_lines.len().max(1) as f32) * line_h_px).max(drop_cap_min_h);
        let final_w = if max_w.is_finite() && (self.clip_overflow || self.truncate) {
            max_line_w.min(max_w)
        } else {
            max_line_w
        };
        let resolved = limits.resolve(
            eff_w,
            eff_h,
            Size::new(final_w + bb_inset_h, total_h + bb_inset_v),
        );

        let mut measured: Vec<MeasuredLine<Renderer::Paragraph>> =
            Vec::with_capacity(raw_lines.len());
        let mut inline_fl = inline_first_letter;
        let mut before_sp = before_span_info;
        let mut after_sp = after_span_info;
        let total_lines = raw_lines.len();
        for (line_idx, (txt, mut w, mut ind, is_last)) in raw_lines.into_iter().enumerate() {
            let (line_txt, line_cfg, line_color) = if line_idx == 0 {
                if let Some(fl) = first_line_style {
                    let ltxt = apply_text_transform(&txt, fl.text_transform);
                    let lf = fl.font.unwrap_or(resolved_font);
                    let lsz = fl.font_size.unwrap_or(font_sz);
                    let ltrack = fl
                        .letter_spacing
                        .map_or(tracking_px, |ls| ls.resolve_px(lsz));
                    let lcfg = WrapConfig {
                        font: lf,
                        size: lsz,
                        tracking_px: ltrack,
                        ..wrap_cfg.clone()
                    };
                    w = measure_str_width::<Renderer::Paragraph>(&ltxt, &lcfg);
                    (ltxt, lcfg, fl.color)
                } else {
                    (txt, wrap_cfg.clone(), None)
                }
            } else {
                (txt, wrap_cfg.clone(), None)
            };
            let right_inset = if let Some(ref excl) = shifted_floats
                && max_w.is_finite()
            {
                let ly0 = (line_idx as f32) * line_h_px;
                let (_, rx) = excl.band_edges(ly0, ly0 + line_h_px, max_w);
                (max_w - rx).max(0.0)
            } else {
                0.0
            };
            let avail_w = (resolved.width - bb_inset_h - ind - right_inset).max(0.0);
            let mut spans = if self.font_features.has_custom_span_shaping()
                && self.bg_clip_gradient.is_none()
            {
                let (feat_spans, feat_w) = build_feature_line_spans::<Renderer::Paragraph>(
                    &line_txt,
                    line_cfg.font,
                    line_cfg.size,
                    line_h_px,
                    line_cfg.tracking_px,
                    &self.font_features,
                );
                w = feat_w;
                feat_spans
            } else {
                build_line_spans::<Renderer::Paragraph>(
                    &line_txt,
                    is_last,
                    avail_w,
                    self.text_align,
                    self.bg_clip_gradient.is_some(),
                    crate::backend::renderer_supports_raw_text::<Renderer>(),
                    &line_cfg,
                )
            };
            if let Some(col) = line_color {
                for sp in &mut spans {
                    sp.color_override = Some(col);
                }
            }
            if line_idx == 0 {
                let mut prefix_shift = 0.0_f32;
                let mut prefix_spans: Vec<PlacedSpan<Renderer::Paragraph>> = Vec::new();
                if let Some((mut bsp, badv)) = before_sp.take() {
                    bsp.x_offset += prefix_shift;
                    prefix_spans.push(bsp);
                    prefix_shift += badv;
                }
                if let Some((mut fsp, fadv)) = inline_fl.take() {
                    fsp.x_offset += prefix_shift;
                    prefix_spans.push(fsp);
                    prefix_shift += fadv;
                }
                if prefix_shift > 0.0 {
                    ind = (ind - prefix_shift).max(0.0);
                    for sp in &mut spans {
                        sp.x_offset += prefix_shift;
                    }
                    prefix_spans.append(&mut spans);
                    spans = prefix_spans;
                    w += prefix_shift;
                }
            }
            if line_idx + 1 == total_lines
                && let Some((ml, pad, bw, bg_box, col, y_off, rpara, aadv)) = after_sp.take()
            {
                spans.push(PlacedSpan {
                    x_offset: w + ml + bw[3] + pad[3],
                    y_offset: y_off + bw[0] + pad[0],
                    para: rpara,
                    raw_buf: None,
                    color_override: col,
                    bg_box,
                    extra: SpanExtra::None,
                });
                w += aadv;
            }
            measured.push(MeasuredLine {
                width: w,
                indent: ind,
                right_inset,
                spans,
                skip_ink_cache: std::sync::Mutex::new(None),
            });
        }

        let final_w = if self.font_features.has_custom_span_shaping() {
            let shaped_max = measured
                .iter()
                .fold(0.0_f32, |acc, l| acc.max((l.width + l.indent).max(0.0)));
            if max_w.is_finite() && (self.clip_overflow || self.truncate) {
                shaped_max.min(max_w)
            } else {
                shaped_max
            }
        } else {
            final_w
        };
        let (resolved, out_total_size, pending_multicol) = if let Some(mc) = multicol_ctx
            && measured.len() > 1
        {
            let total_lines_n = measured.len();
            let lines_per_col = if !mc.balance
                && let Some(cap_h) = mc.max_col_h
            {
                ((cap_h / line_h_px).floor() as usize).max(1)
            } else {
                total_lines_n.div_ceil(mc.col_count).max(1)
            };
            let cols_used = total_lines_n.div_ceil(lines_per_col).max(1);
            let span_w = (mc.col_count as f32) * mc.col_w
                + (mc.col_count.saturating_sub(1) as f32) * mc.col_gap;
            let span_h = (lines_per_col as f32) * line_h_px;
            let mc_layout = MultiColLinesLayout {
                col_w: mc.col_w,
                col_gap: mc.col_gap,
                lines_per_col,
                cols_used,
            };
            crate::frame_context::FrameContext::with(|fc| {
                fc.multicol_text_used_cols.set(cols_used);
            });
            let sz = Size::new(span_w, span_h);
            (sz, sz, Some(mc_layout))
        } else {
            let sz = Size::new(final_w + bb_inset_h, total_h + bb_inset_v);
            let mut rsz = limits.resolve(eff_w, eff_h, sz);
            if let Some(ow) = explicit_outer_w {
                rsz.width = ow;
            }
            if let Some(oh) = explicit_outer_h {
                rsz.height = oh;
            }
            (rsz, sz, None)
        };

        if !in_throwaway_probe {
            state.drop_cap = pending_drop_cap;
            state.multicol_layout = pending_multicol;
            state.lines = measured;
            state.total_size = out_total_size;
            state.line_h_px = line_h_px;
            state.font_sz_px = font_sz;
            state.resolved_font = resolved_font;
            state.cached_rtl = rtl;
            state.store_key(&self.content, props);
            state.shape_count = state.shape_count.saturating_add(1);
        }
        layout::Node::new(resolved)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_decorations<Renderer>(
        &self,
        renderer: &mut Renderer,
        x: f32,
        line_y: f32,
        width: f32,
        font_sz: f32,
        line_h: f32,
        font_weight: iced::font::Weight,
        text_color: Color,
        clip: Rectangle,
        line: &MeasuredLine<Renderer::Paragraph>,
    ) where
        Renderer: adv_text::Renderer<Font = Font>,
    {
        if !self.decoration_line.has_any_line() || width <= 0.0 {
            return;
        }
        let color = match self.decoration_color {
            Some(DecorationColor::Color(c)) => to_iced_color(c),
            _ => text_color,
        };
        if color.a <= 0.0 {
            return;
        }
        let thickness = match self.decoration_thickness {
            TextDecorationThickness::Px(px) => px,
            TextDecorationThickness::FromFont => {
                // Match Inter's `post.underlineThickness` ratio by weight (Bold ~0.0955em,
                // Regular ~0.0682em), rounded to integer CSS px like Blink's ResolveThickness.
                let ratio = match font_weight {
                    iced::font::Weight::Bold
                    | iced::font::Weight::ExtraBold
                    | iced::font::Weight::Black => 0.0955,
                    iced::font::Weight::Semibold => 0.082,
                    _ => 0.0684,
                };
                (font_sz * ratio).round().max(1.0)
            }
            TextDecorationThickness::Auto => (font_sz / 14.0).clamp(1.0, 2.0),
        };
        if thickness <= 0.0 {
            return;
        }

        let baseline_y =
            line_y + super::shaper::blink_estimated_baseline_y(font_sz, line_h);

        let draw_stroke = |renderer: &mut Renderer, sx: f32, sy: f32, sw: f32| {
            draw_styled_line(renderer, sx, sy, sw, thickness, self.decoration_style, color);
        };

        if self.decoration_line.contains(TextDecorationLine::UNDERLINE) {
            let base_under_off = (font_sz * 0.06).max(1.0).round();
            let uy = match self.underline_offset {
                // Explicit CSS `text-underline-offset: <length>` is measured directly from
                // the alphabetic baseline in Blink (zero extra default auto offset).
                TextUnderlineOffset::Px(px) => (baseline_y + px).round(),
                TextUnderlineOffset::Auto => (baseline_y + base_under_off).round(),
            };
            let skip_gaps = if self.decoration_skip_ink != TextDecorationSkipInk::None {
                super::decorations::compute_underline_skip_ink_gaps_cached(
                    line, x, line_y, uy, thickness,
                )
            } else {
                Vec::new()
            };
            if skip_gaps.is_empty() {
                draw_stroke(renderer, x, uy, width);
            } else {
                let mut cur = x;
                let end_x = x + width;
                for (g0, g1) in skip_gaps {
                    let s0 = cur;
                    let s1 = g0.min(end_x);
                    if s1 - s0 >= 0.75 {
                        draw_stroke(renderer, s0, uy, s1 - s0);
                    }
                    cur = cur.max(g1);
                    if cur >= end_x {
                        break;
                    }
                }
                if end_x - cur >= 0.75 {
                    draw_stroke(renderer, cur, uy, end_x - cur);
                }
            }
        }
        if self.decoration_line.contains(TextDecorationLine::OVERLINE) {
            // Overline sits above the em-box ascent line (bottom edge at `baseline - ascent`).
            let oy = (baseline_y - font_sz * (2728.0 / 2816.0) - thickness).round();
            draw_stroke(renderer, x, oy, width);
        }
        if self.decoration_line.contains(TextDecorationLine::LINE_THROUGH) {
            // Inter `OS/2.yStrikeoutPosition = 922 / 2816 = 0.3274em`, centered on strikeout line.
            let sy = (baseline_y - font_sz * 0.3274 - thickness * 0.5).round();
            // Paint `line-through` in a separate layer above glyphs per CSS Text Decoration L3
            // so Iced's quad-before-text layer ordering does not punch glyph holes in the stroke.
            renderer.with_layer(clip, |r| {
                draw_stroke(r, x, sy, width);
            });
        }
    }
}

#[cfg(test)]
mod q2_tests {
    use super::first_line_split_byte;
    use iss_core::TextTransform;

    #[test]
    fn first_line_split_is_char_safe_and_ignores_stripped_or_synthesized_chars() {
        // Plain split: wrapped line `Hello` (trailing space stripped by the wrapper).
        assert_eq!(first_line_split_byte("Hello world", "Hello", None), 5);
        // Leading whitespace stripped by the wrapper does not shift the cut.
        assert_eq!(first_line_split_byte("  Hello world", "Hello", None), 7);
        // Multi-byte characters never produce a mid-codepoint offset.
        let para = "\u{00E9}t\u{00E9} d\u{00E9}j\u{00E0}";
        let cut = first_line_split_byte(para, "\u{00E9}t\u{00E9}", None);
        assert!(para.is_char_boundary(cut));
        assert_eq!(&para[..cut], "\u{00E9}t\u{00E9}");
        // Synthesized hyphen (soft-hyphen wrap) and dropped soft hyphens are not source bytes.
        let hyph = "inter\u{00AD}national";
        let cut = first_line_split_byte(hyph, "inter-", None);
        assert_eq!(&hyph[..cut], "inter\u{00AD}");
        // Transform that changes byte length (`\u{00DF}` uppercases to `SS`).
        let para = "\u{00DF}tra\u{00DF}e";
        let cut = first_line_split_byte(para, "SSTRASS", Some(TextTransform::Uppercase));
        assert!(para.is_char_boundary(cut));
    }
}
