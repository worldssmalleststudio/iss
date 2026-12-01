//! Extended text measurement, wrapping, line clamping, truncation, and span layout.

use std::borrow::Cow;

use iced::advanced::layout;
use iced::advanced::text::{self as adv_text, Paragraph};
use iced::alignment;
use iced::font::Font;
use iced::widget::text;
use iced::{Color, Length, Pixels, Rectangle, Size};

use iss_core::{
    ColdBackground, ColdEffects, DecorationColor, Hyphens, LetterSpacing, LineHeight,
    OverflowWrap, TextAlign, TextDecorationLine, TextDecorationStyle, TextDecorationThickness,
    TextOverflow, TextUnderlineOffset, TextWrap, WhiteSpace, WordBreak,
};

use crate::pseudo::{FirstPseudoConfig, InlinePseudoRun};
use crate::to_iced_color;
use super::decorations::draw_styled_line;
use super::wrap::{
    build_line_spans, compute_max_digit_width, measure_str_plain, measure_str_width,
    truncate_line_with_ellipsis, wrap_paragraph, WrapConfig,
};
use super::{apply_text_transform, resolve_horizontal_align_dir};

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
    pub(super) first_pseudo: Option<Box<FirstPseudoConfig>>,
    pub(super) before_run: Option<Box<InlinePseudoRun>>,
    pub(super) after_run: Option<Box<InlinePseudoRun>>,
}

pub(super) type SpanBgBox = (Color, [f32; 4], [f32; 4], f32, f32);

pub(super) struct PlacedSpan<P: Paragraph> {
    pub(super) x_offset: f32,
    pub(super) y_offset: f32,
    pub(super) para: P,
    pub(super) color_override: Option<Color>,
    pub(super) bg_box: Option<SpanBgBox>,
}

pub(super) struct PlacedDropCap<P: Paragraph> {
    pub(super) para: P,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) box_rect: Rectangle,
    pub(super) color: Option<Color>,
    pub(super) bg: Option<Color>,
    pub(super) radius: [f32; 4],
}

pub(super) struct MeasuredLine<P: Paragraph> {
    pub(super) width: f32,
    pub(super) indent: f32,
    pub(super) spans: Vec<PlacedSpan<P>>,
}

pub(super) struct ExtendedState<P: Paragraph> {
    pub(super) native_para: Option<P>,
    pub(super) drop_cap: Option<PlacedDropCap<P>>,
    pub(super) lines: Vec<MeasuredLine<P>>,
    pub(super) total_size: Size,
    pub(super) line_h_px: f32,
    pub(super) font_sz_px: f32,
    pub(super) resolved_font: Font,
    pub(super) max_digit_w: f32,
    pub(super) cached_max_w: f32,
    pub(super) cached_inside_indent: f32,
    pub(super) cached_content_hash: u64,
    pub(super) cached_rtl: bool,
}

impl<P: Paragraph> Default for ExtendedState<P> {
    fn default() -> Self {
        Self {
            native_para: None,
            drop_cap: None,
            lines: Vec::new(),
            total_size: Size::ZERO,
            line_h_px: 20.8,
            font_sz_px: 16.0,
            resolved_font: Font::DEFAULT,
            max_digit_w: 0.0,
            cached_max_w: -1.0,
            cached_inside_indent: -1.0,
            cached_content_hash: 0,
            cached_rtl: false,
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

pub(super) struct ExtendedText<'a, Theme, Renderer>
where
    Theme: text::Catalog,
    Renderer: adv_text::Renderer<Font = Font>,
{
    pub(super) cfg: ExtendedConfig<'a>,
    pub(super) class: Theme::Class<'a>,
    pub(super) _marker: std::marker::PhantomData<Renderer>,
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
            && self.cfg.first_pseudo.is_none()
            && self.cfg.before_run.is_none()
            && self.cfg.after_run.is_none()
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
        let rtl = crate::selector_ctx::is_current_direction_rtl();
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
            let h_align = resolve_horizontal_align_dir(Some(self.cfg.text_align), rtl);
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
                state.drop_cap = None;
                state.lines.clear();
                state.total_size = min_b;
                state.cached_rtl = rtl;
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
            && state.cached_rtl == rtl
        {
            let resolved = limits.resolve(self.cfg.width, self.cfg.height, state.total_size);
            return layout::Node::new(resolved);
        }
        state.drop_cap = None;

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
        let wrap_cfg = WrapConfig {
            allow_wrap: !self.cfg.truncate
                && !matches!(self.cfg.white_space, WhiteSpace::Nowrap | WhiteSpace::Pre)
                && !matches!(self.cfg.text_wrap, Some(TextWrap::Nowrap)),
            break_all: matches!(self.cfg.word_break, Some(WordBreak::All)),
            break_word: matches!(
                self.cfg.overflow_wrap,
                Some(OverflowWrap::BreakWord | OverflowWrap::Anywhere)
            ),
            hyphens_manual: matches!(self.cfg.hyphens, Some(Hyphens::Manual | Hyphens::Auto)),
            preserve_spaces: matches!(
                self.cfg.white_space,
                WhiteSpace::Pre | WhiteSpace::PreWrap | WhiteSpace::BreakSpaces
            ),
            font: resolved_font,
            size: font_sz,
            line_height: iced_lh,
            tracking_px,
            tabular_nums: self.cfg.tabular_nums,
            max_digit_w,
        };

        // Extract optional `::first-letter` drop-cap or inline enlarged first character.
        let fl_cfg = self.cfg.first_pseudo.as_deref();
        let first_line_style = fl_cfg.and_then(|c| c.first_line.as_ref());
        let first_letter_style = fl_cfg.and_then(|c| c.first_letter.as_ref());

        let mut drop_cap_indent = 0.0_f32;
        let mut drop_cap_lines = 0usize;
        let mut drop_cap_min_h = 0.0_f32;
        let mut inline_first_letter: Option<(PlacedSpan<Renderer::Paragraph>, f32)> = None;
        let mut body_content: &str = &self.cfg.content;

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
                    state.drop_cap = Some(PlacedDropCap {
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
                            color_override: cap_color,
                            bg_box: flet.bg.map(|bg| {
                                (
                                    bg,
                                    flet.pad,
                                    flet.radius,
                                    cap_w + flet.pad[3] + flet.pad[1],
                                    cap_lh_px + flet.pad[0] + flet.pad[2],
                                )
                            }),
                        },
                        cap_adv,
                    ));
                }
            }
        }

        // Pre-measure optional inline `::before` and `::after` text runs.
        let before_span_info = self.cfg.before_run.as_deref().map(|run| {
            let rf = run.font.unwrap_or(resolved_font);
            let rsz = run.font_size.unwrap_or(font_sz);
            let rlh = adv_text::LineHeight::Absolute(Pixels((rsz * 1.25).round()));
            let (rw, rpara) = measure_str_plain::<Renderer::Paragraph>(&run.text, rf, rsz, rlh);
            let box_w = rw + run.pad[3] + run.pad[1];
            let box_h = (rsz * 1.25).round() + run.pad[0] + run.pad[2];
            let total_adv = run.margin[3] + box_w + run.margin[1];
            let y_off = ((line_h_px - box_h) * 0.5).round();
            (
                PlacedSpan {
                    x_offset: run.margin[3] + run.pad[3],
                    y_offset: y_off + run.pad[0],
                    para: rpara,
                    color_override: run.color,
                    bg_box: run.bg.map(|bg| (bg, run.pad, run.radius, box_w, box_h)),
                },
                total_adv,
            )
        });
        let after_span_info = self.cfg.after_run.as_deref().map(|run| {
            let rf = run.font.unwrap_or(resolved_font);
            let rsz = run.font_size.unwrap_or(font_sz);
            let rlh = adv_text::LineHeight::Absolute(Pixels((rsz * 1.25).round()));
            let (rw, rpara) = measure_str_plain::<Renderer::Paragraph>(&run.text, rf, rsz, rlh);
            let box_w = rw + run.pad[3] + run.pad[1];
            let box_h = (rsz * 1.25).round() + run.pad[0] + run.pad[2];
            let total_adv = run.margin[3] + box_w + run.margin[1];
            let y_off = ((line_h_px - box_h) * 0.5).round();
            (run.margin[3], run.pad, run.radius, run.bg, run.color, box_w, box_h, y_off, rpara, total_adv)
        });

        let extra_line0_indent = inline_first_letter.as_ref().map_or(0.0, |(_, a)| *a)
            + before_span_info.as_ref().map_or(0.0, |(_, a)| *a);

        let mut raw_lines: Vec<(String, f32, f32, bool)> = Vec::new();
        let paragraphs: Vec<&str> = body_content.split('\n').collect();
        for (p_idx, para_str) in paragraphs.iter().enumerate() {
            let p_indent = if p_idx == 0 {
                first_indent + extra_line0_indent
            } else {
                0.0
            };
            let eff_max_w = if p_idx == 0 && drop_cap_lines > 0 && max_w.is_finite() {
                (max_w - drop_cap_indent).max(1.0)
            } else {
                max_w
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
                    ..wrap_cfg
                };
                let transformed_para = apply_text_transform(para_str, fl.text_transform);
                let fl_wrapped = wrap_paragraph::<Renderer::Paragraph>(
                    &transformed_para,
                    eff_max_w,
                    p_indent,
                    &fl_wrap_cfg,
                );
                let first_line_words = fl_wrapped
                    .first()
                    .map_or(0, |(t, _, _)| t.split_whitespace().count());
                if fl_wrapped.len() <= 1 || first_line_words == 0 {
                    fl_wrapped
                } else {
                    // Split original `para_str` at `first_line_words` so lines 1.. stay untransformed!
                    let orig_words: Vec<&str> = para_str.split_whitespace().collect();
                    let split_at = first_line_words.min(orig_words.len());
                    let line0_raw = orig_words[..split_at].join(" ");
                    let rest_raw = orig_words[split_at..].join(" ");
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
                wrap_paragraph::<Renderer::Paragraph>(para_str, eff_max_w, p_indent, &wrap_cfg)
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
            // `text-wrap: balance`: binary-search narrower width preserving line count (2..=6 lines).
            if matches!(self.cfg.text_wrap, Some(TextWrap::Balance))
                && wrap_cfg.allow_wrap
                && max_w.is_finite()
                && (2..=6).contains(&wrapped.len())
            {
                let target_count = wrapped.len();
                let mut lo = max_w * 0.4;
                let mut hi = max_w;
                for _ in 0..8 {
                    let mid = (lo + hi) * 0.5;
                    let trial =
                        wrap_paragraph::<Renderer::Paragraph>(para_str, mid, p_indent, &wrap_cfg);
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

        // Apply `truncate` or `text-ellipsis` on single-line nowrap overflow.
        let want_ellipsis =
            self.cfg.truncate || matches!(self.cfg.text_overflow, Some(TextOverflow::Ellipsis));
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

        let mut max_line_w: f32 = 0.0;
        for (_, w, ind, _) in &raw_lines {
            max_line_w = max_line_w.max((*w + *ind).max(0.0));
        }
        if let Some((_, _, _, _, _, _, _, _, _, after_adv)) = &after_span_info {
            if let Some((_, w, ind, _)) = raw_lines.last() {
                max_line_w = max_line_w.max((*w + *ind + *after_adv).max(0.0));
            }
        }

        let total_h = ((raw_lines.len().max(1) as f32) * line_h_px).max(drop_cap_min_h);
        let final_w = if max_w.is_finite() && (self.cfg.clip_overflow || self.cfg.truncate) {
            max_line_w.min(max_w)
        } else {
            max_line_w
        };
        let resolved = limits.resolve(self.cfg.width, self.cfg.height, Size::new(final_w, total_h));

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
                        ..wrap_cfg
                    };
                    w = measure_str_width::<Renderer::Paragraph>(&ltxt, &lcfg);
                    (ltxt, lcfg, fl.color)
                } else {
                    (txt, wrap_cfg, None)
                }
            } else {
                (txt, wrap_cfg, None)
            };
            let avail_w = (resolved.width - ind).max(0.0);
            let mut spans = build_line_spans::<Renderer::Paragraph>(
                &line_txt,
                is_last,
                avail_w,
                self.cfg.text_align,
                self.cfg.bg_clip_gradient.is_some(),
                &line_cfg,
            );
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
            if line_idx + 1 == total_lines {
                if let Some((ml, pad, rad, bg, col, bw, bh, y_off, rpara, aadv)) = after_sp.take() {
                    spans.push(PlacedSpan {
                        x_offset: w + ml + pad[3],
                        y_offset: y_off + pad[0],
                        para: rpara,
                        color_override: col,
                        bg_box: bg.map(|c| (c, pad, rad, bw, bh)),
                    });
                    w += aadv;
                }
            }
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
        state.cached_rtl = rtl;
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
