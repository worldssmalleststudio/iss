//! Styled text decorations (solid/double/dotted/dashed/wavy), gradient text clip, and unified [`IssText`].

use std::borrow::Cow;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::text::{self as adv_text, Paragraph};
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::Widget;
use iced::alignment;
use iced::border::Border;
use iced::font::Font;
use iced::widget::text;
use iced::{mouse, Background, Color, Element, Length, Point, Rectangle, Shadow, Size};

use iss_core::{
    BgClip, ContentValue, FeatureFlags, IssLength, LineClamp, PseudoElement, SelectorEvalContext,
    StyleRef, TextAlign, TextDecorationSkipInk, TextDecorationStyle, TextDecorationThickness,
    TextOverflow, TextUnderlineOffset, WhiteSpace,
};

use crate::decorators::corners_to_radius;
use crate::pseudo::{extract_first_pseudo_config, extract_inline_pseudo_run};
use crate::selector_ctx::IssNodeState;
use crate::to_iced_color;
use super::extended::{IssTextState, IssTextTreeState, SpanExtra, TextConfig, VerticalTextLayout};
use super::features::{
    apply_font_smoothing_color, draw_fraction_bar, draw_slashed_zero_overlay, ParsedFontFeatures,
};
use super::shaper::draw_raw_text;
use super::{
    apply_text_transform_cow, current_list_inside_indent, normalize_whitespace_cow,
    resolve_fast_wrapping, resolve_horizontal_align_dir, FontOverride,
};


pub(super) fn draw_styled_line<Renderer: iced::advanced::Renderer>(
    renderer: &mut Renderer,
    x: f32,
    y: f32,
    width: f32,
    thickness: f32,
    style: TextDecorationStyle,
    color: Color,
) {
    const MAX_DECORATION_STEPS: usize = 4096;
    if !x.is_finite()
        || !y.is_finite()
        || !width.is_finite()
        || !thickness.is_finite()
        || width <= 0.0
        || thickness <= 0.0
    {
        return;
    }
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
                snap: false,
            },
            Background::Color(color),
        );
    };

    match style {
        TextDecorationStyle::Solid => {
            fill_rect(renderer, x, y, width, thickness);
        }
        TextDecorationStyle::Double => {
            let gap = (thickness * 0.5).max(1.0).round();
            fill_rect(renderer, x, y, width, thickness);
            fill_rect(renderer, x, y + thickness + gap, width, thickness);
        }
        TextDecorationStyle::Dotted => {
            let dot = thickness.max(1.0);
            let step = (dot * 2.0).max(2.0);
            if !step.is_finite() || step <= 0.0 {
                fill_rect(renderer, x, y, width, thickness);
                return;
            }
            let count = ((width / step).ceil() as usize).min(MAX_DECORATION_STEPS);
            // Blink/Chromium paints dotted text decorations as crisp square dots (butt cap).
            for i in 0..count {
                let offset = (i as f32) * step;
                if offset >= width {
                    break;
                }
                let dw = dot.min(width - offset);
                fill_rect(renderer, x + offset, y, dw, dot);
            }
        }
        TextDecorationStyle::Dashed => {
            let dash = (thickness * 3.0).max(4.0);
            let gap = (thickness * 2.0).max(3.0);
            let step = dash + gap;
            if !step.is_finite() || step <= 0.0 {
                fill_rect(renderer, x, y, width, thickness);
                return;
            }
            let count = ((width / step).ceil() as usize).min(MAX_DECORATION_STEPS);
            for i in 0..count {
                let offset = (i as f32) * step;
                if offset >= width {
                    break;
                }
                let dw = dash.min(width - offset);
                fill_rect(renderer, x + offset, y, dw, thickness);
            }
        }
        TextDecorationStyle::Wavy => {
            // Blink/Chromium wavy decoration geometry: for 2px stroke, half-amplitude ~2.0px
            // and full wavelength ~11.0px (`5.5 * thickness`), centered at `y + amp + 0.5`.
            let stroke = thickness.max(1.0);
            let amp = (stroke * 1.0).clamp(1.25, 3.0);
            let period = (stroke * 5.5).max(8.0);
            let center_y = y + amp + 1.0;
            let step = 0.5_f32;
            let count = ((width / step).ceil() as usize).min(MAX_DECORATION_STEPS);
            let rad = (stroke * 0.5).into();
            for i in 0..count {
                let offset = (i as f32) * step;
                if offset >= width {
                    break;
                }
                let phase = ((offset - 0.5) / period) * core::f32::consts::TAU;
                let dy = phase.sin() * amp;
                let sw = (step + 0.25).min(width - offset);
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: x + offset,
                            y: center_y + dy - stroke * 0.5,
                            width: sw,
                            height: stroke,
                        },
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: rad,
                        },
                        shadow: Shadow::default(),
                        snap: false,
                    },
                    Background::Color(color),
                );
            }
        }
    }
}

/// Computes horizontal X exclusion intervals `[x0, x1]` where glyph descender ink intersects the
/// underline band `[underline_y .. underline_y + thickness]` for CSS `text-decoration-skip-ink: auto`,
/// caching line-local intervals on [`super::extended::MeasuredLine`] and reusing a thread-local
/// `SwashCache` so warm draw frames perform zero `font_system().write()` locks or glyph rasters.
pub(super) fn compute_underline_skip_ink_gaps_cached<P: Paragraph>(
    line: &super::extended::MeasuredLine<P>,
    lx: f32,
    line_y: f32,
    underline_y: f32,
    thickness: f32,
) -> Vec<(f32, f32)> {
    let lx_base = lx.floor();
    let lx_sub = lx - lx_base;
    let ly_base = line_y.floor();
    let ly_sub = line_y - ly_base;
    let rel_uy = underline_y - ly_base;
    let key_x = crate::effects::f32_q(lx_sub);
    let key_uy = crate::effects::f32_q(rel_uy);
    let key_th = crate::effects::f32_q(thickness);

    if let Ok(guard) = line.skip_ink_cache.try_lock()
        && let Some((kx, kuy, kth, ref rel_gaps)) = *guard
        && kx == key_x
        && kuy == key_uy
        && kth == key_th
    {
        return rel_gaps
            .iter()
            .map(|&(g0, g1)| (lx_base + g0, lx_base + g1))
            .collect();
    }

    let rel_gaps = compute_underline_skip_ink_gaps(&line.spans, lx_sub, ly_sub, rel_uy, thickness);
    if let Ok(mut guard) = line.skip_ink_cache.try_lock() {
        *guard = Some((key_x, key_uy, key_th, rel_gaps.clone().into_boxed_slice()));
    }
    rel_gaps
        .into_iter()
        .map(|(g0, g1)| (lx_base + g0, lx_base + g1))
        .collect()
}

pub(super) fn compute_underline_skip_ink_gaps<P: Paragraph>(
    spans: &[super::extended::PlacedSpan<P>],
    lx: f32,
    line_y: f32,
    underline_y: f32,
    thickness: f32,
) -> Vec<(f32, f32)> {
    use iced_graphics::text as gtext;
    use iced_graphics::text::cosmic_text as ct;

    let mut intervals: Vec<(f32, f32)> = Vec::new();
    // Intersect strictly within the underline ink band (avoiding baseline-overshoot false cutouts
    // on non-descender letters like 'e', 'd', 'o', 's') and use Blink-tight horizontal gap padding.
    let band_top = underline_y + 0.25;
    let band_bot = underline_y + thickness;
    let pad = (thickness * 0.5 + 0.75).clamp(1.0, 2.25);

    let Ok(mut font_system) = gtext::font_system().write() else {
        return intervals;
    };
    crate::frame_context::FrameContext::with(|fc| {
        let mut swash_cache = fc.skip_ink_swash_cache.borrow_mut();

        for span in spans {
            let Some(ref raw) = span.raw_buf else {
                continue;
            };
            let span_x = lx + span.x_offset;
            let span_y = line_y + raw.blink_y_offset + span.y_offset;
            for run in raw.buffer.layout_runs() {
                for glyph in run.glyphs.iter() {
                    let phys = glyph.physical((span_x, span_y + run.line_y), 1.0);
                    let Some(img) = swash_cache.get_image(font_system.raw(), phys.cache_key)
                    else {
                        continue;
                    };
                    let gw = img.placement.width as usize;
                    let gh = img.placement.height as usize;
                    if gw == 0 || gh == 0 {
                        continue;
                    }
                    let gx = (phys.x + img.placement.left) as f32;
                    let gy = (phys.y - img.placement.top) as f32;
                    if gy + (gh as f32) <= band_top || gy >= band_bot {
                        continue;
                    }
                    let r0 = ((band_top - gy).floor().max(0.0) as usize).min(gh);
                    let r1 = ((band_bot - gy).ceil().max(0.0) as usize).min(gh);
                    let mut min_col = usize::MAX;
                    let mut max_col = 0usize;
                    match img.content {
                        ct::SwashContent::Mask => {
                            for r in r0..r1 {
                                let row = r * gw;
                                for c in 0..gw {
                                    if img.data[row + c] >= 64 {
                                        min_col = min_col.min(c);
                                        max_col = max_col.max(c);
                                    }
                                }
                            }
                        }
                        ct::SwashContent::SubpixelMask => {
                            for r in r0..r1 {
                                let row = r * gw * 4;
                                for c in 0..gw {
                                    let i = row + c * 4;
                                    if img.data[i].max(img.data[i + 1]).max(img.data[i + 2]) >= 64 {
                                        min_col = min_col.min(c);
                                        max_col = max_col.max(c);
                                    }
                                }
                            }
                        }
                        ct::SwashContent::Color => {
                            for r in r0..r1 {
                                let row = r * gw * 4;
                                for c in 0..gw {
                                    if img.data[row + c * 4 + 3] >= 64 {
                                        min_col = min_col.min(c);
                                        max_col = max_col.max(c);
                                    }
                                }
                            }
                        }
                    }
                    if min_col <= max_col {
                        intervals.push((
                            gx + (min_col as f32) - pad,
                            gx + (max_col as f32) + 1.0 + pad,
                        ));
                    }
                }
            }
        }
    });

    if intervals.len() <= 1 {
        return intervals;
    }
    intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f32, f32)> = Vec::with_capacity(intervals.len());
    for (a, b) in intervals {
        if let Some(last) = merged.last_mut()
            && a <= last.1 + 1.0 {
                last.1 = last.1.max(b);
                continue;
            }
        merged.push((a, b));
    }
    merged
}

struct DynamicTextSource {
    raw_content: String,
    base_style: Box<iss_core::IssStyle>,
    forced_state: IssNodeState,
    force_extended: bool,
    allow_block_box: bool,
}

impl DynamicTextSource {
    fn resolve_config(&self) -> Option<TextConfig<'_>> {
        let is_empty = self.raw_content.is_empty();
        let (ctx, desc_ops, direct_ops) =
            crate::selector_ctx::snapshot_current_selector_env_with_theme(
                self.forced_state.flags(),
                self.forced_state.attrs(),
                iss_core::NodeStateFlags::NONE,
                &[],
                is_empty,
                self.forced_state.theme_scope_raw(),
            );
        let themed_base;
        let base_src = if self.base_style.has_theme_tokens() {
            themed_base = crate::theme_scope::resolve_with_active_theme(&self.base_style);
            &themed_base
        } else {
            self.base_style.as_ref()
        };
        let resolved = crate::selector_ctx::resolve_cascaded_style(
            base_src,
            &ctx,
            &desc_ops,
            &direct_ops,
        );
        let sref = resolved.as_style_ref();
        if sref.is_hidden() {
            return None;
        }
        Some(build_text_config(
            Cow::Borrowed(self.raw_content.as_str()),
            &sref,
            &base_src.as_style_ref(),
            Some(&ctx),
            self.force_extended,
            self.allow_block_box,
        ))
    }
}

#[allow(clippy::large_enum_variant)]
enum TextSource<'a> {
    Static(TextConfig<'a>),
    Dynamic(Box<DynamicTextSource>),
    Hidden,
}

fn build_text_config<'a>(
    frag: Cow<'a, str>,
    style: &StyleRef<'_>,
    pseudo_source: &StyleRef<'_>,
    ctx: Option<&SelectorEvalContext>,
    force_extended: bool,
    allow_block_box: bool,
) -> TextConfig<'a> {
    let has_text_pseudos = pseudo_source
        .features()
        .contains(FeatureFlags::HAS_PSEUDO_ELEMENT)
        && (pseudo_source.has_pseudo_element(PseudoElement::FirstLine)
            || pseudo_source.has_pseudo_element(PseudoElement::FirstLetter)
            || pseudo_source.has_before_or_after());

    let fast_wrapping = resolve_fast_wrapping(style);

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
    let needs_text_prep = force_extended
        || style.features().contains(FeatureFlags::HAS_EXTENDED_TYPOGRAPHY)
        || style.truncate()
        || ws != WhiteSpace::Normal
        || has_text_pseudos;
    let mut transformed = if needs_text_prep {
        let tab_size = style.tab_size().unwrap_or(8);
        let normalized = normalize_whitespace_cow(raw_content, ws, tab_size);
        apply_text_transform_cow(normalized, style.text_transform())
    } else {
        raw_content
    };
    // CSS Text L3 §5.4: `hyphens: none` suppresses soft hyphen (`U+00AD`) break opportunities
    // everywhere (including the native single-paragraph `raw_buffer` fast path!).
    if matches!(style.hyphens(), Some(iss_core::Hyphens::None)) && transformed.contains('\u{00AD}')
    {
        transformed = Cow::Owned(transformed.replace('\u{00AD}', ""));
    }

    let clamp_n = match style.line_clamp() {
        Some(LineClamp::Lines(n)) if n >= 1 => Some(n),
        _ => None,
    };
    let style_width = style.effective_width();
    let style_height = style.effective_height();
    let has_flex_grow = style.flex_grow().is_some_and(|g| g > 0.0);
    let width = match style_width {
        Some(w) => length_for_text(w),
        None if has_flex_grow => Length::Fill,
        None => Length::Shrink,
    };
    let fast_width = if fast_wrapping == text::Wrapping::None && style_width.is_none() && !has_flex_grow
    {
        Length::Shrink
    } else {
        width
    };
    let height = match style_height {
        Some(h) => length_for_text(h),
        None => Length::Shrink,
    };

    let computed = style.compute_default();
    let is_bg_clip_text = style.bg_clip() == Some(BgClip::Text);
    let bg_clip_gradient = if is_bg_clip_text && !computed.surface.background_layers.is_empty() {
        Some(computed.surface.background_layers.clone())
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

    let (first_pseudo, before_run, after_run) = if has_text_pseudos {
        let fallback_ctx;
        let eval_ctx = match ctx {
            Some(c) => c,
            None => {
                fallback_ctx = SelectorEvalContext::new();
                &fallback_ctx
            }
        };
        (
            extract_first_pseudo_config(pseudo_source, eval_ctx),
            extract_inline_pseudo_run(pseudo_source, PseudoElement::Before, eval_ctx).map(Box::new),
            extract_inline_pseudo_run(pseudo_source, PseudoElement::After, eval_ctx).map(Box::new),
        )
    } else {
        (None, None, None)
    };

    let fvn = style.font_variant_numeric();
    let ffs = style.font_feature_settings();
    let font_features = ParsedFontFeatures::parse(ffs.as_deref(), fvn);
    let tabular_nums = font_features.effective_tabular_nums(fvn);

    let has_inline_deco = !is_bg_clip_text
        && (style.box_decoration_break().is_some()
            || (style.display() == Some(iss_core::Display::Inline)
                && (style.resolved_bg(None).is_some()
                    || !computed.surface.background_layers.is_empty()
                    || style.resolved_border_widths().iter().any(|&w| w > 0.0))));
    let inline_deco = has_inline_deco.then(|| {
        Box::new(crate::layout_widgets::InlineDecorationStyle::from_style(
            style,
        ))
    });
    let has_block_box = allow_block_box
        && !has_inline_deco
        && !is_bg_clip_text
        && (style.resolved_bg(None).is_some()
            || !computed.surface.background_layers.is_empty()
            || style.effective_border_widths().iter().any(|&w| w > 0.0)
            || style.resolved_padding().iter().any(|&p| p > 0.0));
    let block_box = has_block_box.then(|| {
        Box::new(super::extended::TextBlockBox {
            deco: crate::layout_widgets::InlineDecorationStyle::from_style(style),
            box_sizing: style.box_sizing().unwrap_or(iss_core::BoxSizing::Border),
        })
    });

    let mask = style.prop_mask();
    let live_font_size = if style.has_live_unit_deps()
        && mask.contains(iss_core::schema::PropId::FontSize)
    {
        Some(crate::frame_context::compute_style_live(style, None).text.env.font_size_px)
    } else {
        style.font_size()
    };
    TextConfig {
        content: transformed,
        style_width,
        style_height,
        width,
        fast_width,
        height,
        font_size: live_font_size,
        line_height: style.resolved_line_height(),
        font_override: FontOverride::from_style(style),
        color: text_color,
        color_deferred: crate::deferred_color::DeferredColor::from_style(
            style,
            iss_core::schema::PropId::Color,
        ),
        own_color_scheme: style.color_scheme(),
        text_align: style.text_align().unwrap_or(TextAlign::Start),
        white_space: ws,
        truncate: style.truncate(),
        text_overflow: style.text_overflow(),
        text_wrap: style.text_wrap(),
        word_break: style.word_break(),
        overflow_wrap: style.overflow_wrap(),
        hyphens: style.hyphens(),
        letter_spacing: style.letter_spacing(),
        word_spacing: style.word_spacing(),
        tabular_nums,
        line_clamp: clamp_n,
        has_explicit_line_clamp: mask.contains(iss_core::schema::PropId::LineClamp),
        has_explicit_text_transform: mask.contains(iss_core::schema::PropId::TextTransform),
        text_indent: style.text_indent().unwrap_or(0.0),
        decoration_line: style.decoration_line(),
        has_explicit_decoration_line: mask.contains(iss_core::schema::PropId::TextDecorationLine),
        decoration_color: style.decoration_color(),
        decoration_style: style.decoration_style().unwrap_or(TextDecorationStyle::Solid),
        has_explicit_decoration_style: mask.contains(iss_core::schema::PropId::TextDecorationStyle),
        decoration_thickness: style
            .decoration_thickness()
            .unwrap_or(TextDecorationThickness::Auto),
        has_explicit_decoration_thickness: mask
            .contains(iss_core::schema::PropId::TextDecorationThickness),
        underline_offset: style
            .underline_offset()
            .unwrap_or(TextUnderlineOffset::Auto),
        has_explicit_underline_offset: mask.contains(iss_core::schema::PropId::TextUnderlineOffset),
        decoration_skip_ink: style
            .decoration_skip_ink()
            .unwrap_or(TextDecorationSkipInk::Auto),
        has_explicit_decoration_skip_ink: mask
            .contains(iss_core::schema::PropId::TextDecorationSkipInk),
        clip_overflow: style.is_clipped() || clamp_n.is_some() || style.truncate(),
        fast_wrapping,
        bg_clip_gradient,
        text_shadows: computed
            .text
            .reset
            .as_ref()
            .map_or(iss_core::values::BoxShadowList::EMPTY, |r| {
                r.text_shadows.clone()
            }),
        has_text_shadow_prop: computed
            .text
            .reset
            .as_ref()
            .is_some_and(|r| !r.text_shadows.is_empty()),
        has_explicit_text_shadow: mask.contains(iss_core::schema::PropId::TextShadow),
        opacity: style.opacity().unwrap_or(1.0),
        first_pseudo,
        before_run,
        after_run,
        font_smoothing: style.font_smoothing(),
        font_features,
        forced_color_adjust: style.forced_color_adjust(),
        sr_only: style.is_sr_only(),
        writing_mode: style.writing_mode().unwrap_or(iss_core::WritingMode::HorizontalTb),
        has_explicit_writing_mode: mask.contains(iss_core::schema::PropId::WritingMode),
        text_orientation: style
            .text_orientation()
            .unwrap_or(iss_core::TextOrientation::Mixed),
        has_explicit_text_orientation: mask.contains(iss_core::schema::PropId::TextOrientation),
        inline_deco,
        block_box,
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_text_config<Theme, Renderer>(
    cfg: &TextConfig<'_>,
    state: &IssTextState<Renderer::Paragraph>,
    class: &Theme::Class<'_>,
    renderer: &mut Renderer,
    theme: &Theme,
    defaults: &renderer::Style,
    bounds: Rectangle,
    viewport: &Rectangle,
) where
    Theme: text::Catalog,
    Renderer: adv_text::Renderer<Font = Font> + 'static,
{
    let tstyle = theme.style(class);
    let inh_op = crate::effects::current_inherited_fallback_opacity();
    let scale_a = |mut c: Color| -> Color {
        if inh_op < 0.999 {
            c.a = (c.a * inh_op).clamp(0.0, 1.0);
        }
        c
    };
    let forced_pal =
        crate::selector_ctx::effective_forced_colors_palette(cfg.forced_color_adjust);
    let base_color = if let Some(pal) = forced_pal {
        scale_a(pal.canvas_text)
    } else {
        let deferred = cfg
            .color_deferred
            .map(|d| d.resolve(defaults.text_color, cfg.own_color_scheme));
        match deferred.or(cfg.color).or(tstyle.color) {
            Some(c) => scale_a(c),
            // Inherited `defaults.text_color` already carries ancestor `IssBox` fallback opacity.
            None => defaults.text_color,
        }
    };
    let color = apply_font_smoothing_color(base_color, cfg.font_smoothing);
    let eff_opacity = (cfg.opacity * inh_op).clamp(0.0, 1.0);
    let text_shadows = if forced_pal.is_some() || cfg.text_shadows.is_empty() {
        Vec::new()
    } else {
        crate::effects::resolve_text_shadow_layers(&cfg.text_shadows, eff_opacity)
    };

    let base_text_hash = if !text_shadows.is_empty() {
        state.cached_hash
    } else {
        0
    };

    if let Some(ref vert) = state.vertical {
        let clip_bounds = if cfg.clip_overflow || cfg.truncate {
            match bounds.intersection(viewport) {
                Some(r) => r,
                None => return,
            }
        } else {
            *viewport
        };
        match vert {
            VerticalTextLayout::Rotated { raw, clockwise } => {
                if let Some((handle, rot_logical_size, pad_px)) =
                    super::shaper::rasterize_rotated_text_buffer(
                        raw,
                        color,
                        *clockwise,
                        state.cached_hash,
                    )
                {
                    let content_w = raw.min_bounds.height;
                    let content_h = raw.min_bounds.width;
                    let ax = ((bounds.width - content_w) * 0.5).max(0.0);
                    let ay = match resolve_horizontal_align_dir(
                        Some(cfg.text_align),
                        state.cached_rtl,
                    ) {
                        alignment::Horizontal::Center => ((bounds.height - content_h) * 0.5).max(0.0),
                        alignment::Horizontal::Right => (bounds.height - content_h).max(0.0),
                        alignment::Horizontal::Left => 0.0,
                    };
                    let dst_rect = Rectangle {
                        x: (bounds.x + ax - pad_px).round(),
                        y: (bounds.y + ay - pad_px).round(),
                        width: rot_logical_size.width,
                        height: rot_logical_size.height,
                    };
                    let _ = crate::frame_context::FrameContext::with(|fc| {
                        crate::backend::draw_raster_image(
                            renderer,
                            handle,
                            dst_rect,
                            clip_bounds,
                            1.0,
                            false,
                            fc,
                        )
                    });
                }
                return;
            }
            VerticalTextLayout::Upright {
                col_w,
                pitch,
                glyphs,
            } => {
                let total_h = (glyphs.len().max(1) as f32) * pitch;
                let ax = ((bounds.width - *col_w) * 0.5).max(0.0);
                let ay = match resolve_horizontal_align_dir(
                    Some(cfg.text_align),
                    state.cached_rtl,
                ) {
                    alignment::Horizontal::Center => ((bounds.height - total_h) * 0.5).max(0.0),
                    alignment::Horizontal::Right => (bounds.height - total_h).max(0.0),
                    alignment::Horizontal::Left => 0.0,
                };
                for (idx, (gx, para, raw_opt)) in glyphs.iter().enumerate() {
                    let y = bounds.y + ay + (idx as f32) * pitch;
                    let drew_raw = raw_opt.as_ref().is_some_and(|raw| {
                        draw_raw_text(
                            renderer,
                            raw,
                            Point::new(bounds.x + ax + gx, y + raw.blink_y_offset),
                            color,
                            clip_bounds,
                        )
                    });
                    if !drew_raw {
                        renderer.fill_paragraph(
                            para,
                            Point::new(bounds.x + ax + gx, y),
                            color,
                            clip_bounds,
                        );
                    }
                }
                return;
            }
        }
    }

    // Native single-paragraph fast mode (bit-identical to `iced::widget::Text::draw`, cached by `TextStyleKey`).
    // When `font-smoothing` or OpenType `font-feature-settings` are active, dispatches through
    // `iced_graphics::text::Renderer::fill_raw` (`cosmic-text 0.15` + `harfrust` + `swash`).
    if let Some(ref raw) = state.raw_buffer {
        let mut raw_anchor = bounds.anchor(raw.min_bounds, raw.align_x, raw.align_y);
        raw_anchor.y += raw.blink_y_offset;
        if !text_shadows.is_empty() {
            crate::effects::draw_raw_text_shadow(
                renderer,
                &raw.buffer,
                raw.min_bounds,
                raw_anchor,
                *viewport,
                base_text_hash,
                &text_shadows,
            );
        }
        if forced_pal.is_none() && color.a < 0.999 {
            let active_bg_clip_ctx = if let Some(ref layers) = cfg.bg_clip_gradient {
                Some(crate::backgrounds::BgClipTextCtx {
                    bounds,
                    border_widths: [0.0; 4],
                    user_pad: iced::Padding::ZERO,
                    eff_radius: iss_core::ResolvedCorners::ZERO,
                    bg_color: None,
                    layers: layers.clone(),
                    opacity: eff_opacity,
                })
            } else {
                crate::frame_context::FrameContext::with(|fc| {
                    fc.bg_clip_text_stack.borrow().last().cloned()
                })
            };
            if let Some(bg_ctx) = active_bg_clip_ctx
                && let Some((handle, dst_rect)) = crate::backgrounds::rasterize_bg_clip_text_handle(
                    &raw.buffer,
                    raw_anchor,
                    bounds,
                    state.cached_hash,
                    color,
                    &bg_ctx,
                    *viewport,
                ) {
                    let drew = crate::frame_context::FrameContext::with(|fc| {
                        crate::backend::draw_raster_image(
                            renderer, handle, dst_rect, *viewport, 1.0, false, fc,
                        )
                    });
                    if drew {
                        return;
                    }
                }
        }
        if draw_raw_text(renderer, raw, raw_anchor, color, *viewport) {
            return;
        }
    }
    if let Some(ref para) = state.native_para {
        let anchor = bounds.anchor(para.min_bounds(), para.align_x(), para.align_y());
        if !text_shadows.is_empty() {
            crate::effects::draw_paragraph_text_shadow(
                renderer,
                para,
                anchor,
                *viewport,
                base_text_hash,
                &text_shadows,
            );
        }
        renderer.fill_paragraph(para, anchor, color, *viewport);
        return;
    }

    let clip_bounds = if cfg.clip_overflow || cfg.truncate {
        match bounds.intersection(viewport) {
            Some(r) => r,
            None => return,
        }
    } else {
        *viewport
    };

    let draw_lines = |renderer: &mut Renderer, clip: Rectangle| {
        if let Some(ref dc) = state.drop_cap {
            if let Some(bg) = dc.bg {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: bounds.x + dc.box_rect.x,
                            y: bounds.y + dc.box_rect.y,
                            width: dc.box_rect.width,
                            height: dc.box_rect.height,
                        },
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: corners_to_radius(
                                dc.radius.resolve(dc.box_rect.width, dc.box_rect.height),
                            ),
                        },
                        shadow: Shadow::default(),
                        snap: false,
                    },
                    Background::Color(scale_a(bg)),
                );
            }
            renderer.fill_paragraph(
                &dc.para,
                Point::new(bounds.x + dc.x, bounds.y + dc.y),
                dc.color.map(scale_a).unwrap_or(color),
                clip,
            );
        }
        if let Some(ref deco) = cfg.inline_deco {
            let total = state.lines.len();
            let content_h = (state.font_sz_px * 1.21).round();
            let [pt, _pr, pb, _pl] = deco.padding;
            let [bt, _br, bb, _bl] = deco.border_widths;
            let deco_h = content_h + pt + pb + bt + bb;
            let content_offset_y = ((state.line_h_px - content_h) * 0.5).floor();
            let deco_offset_y = content_offset_y - pt - bt;
            let mut fragments = Vec::with_capacity(total);
            for (idx, line) in state.lines.iter().enumerate() {
                let (pl, pr, bl, br, rad) = deco.fragment_edges(idx, total);
                let fw = bl + pl + line.width + pr + br;
                let avail_w = (bounds.width - line.indent - line.right_inset).max(0.0);
                let box_x = match resolve_horizontal_align_dir(Some(cfg.text_align), state.cached_rtl)
                {
                    alignment::Horizontal::Center => ((avail_w - fw) * 0.5).round().max(0.0),
                    alignment::Horizontal::Right => (avail_w - fw).round().max(0.0),
                    alignment::Horizontal::Left => 0.0,
                };
                let ly = bounds.y.floor() + (idx as f32) * state.line_h_px;
                let frag_bounds = Rectangle {
                    x: (bounds.x + line.indent + box_x).round(),
                    y: (ly + deco_offset_y).round(),
                    width: fw.round(),
                    height: deco_h.round(),
                };
                fragments.push((frag_bounds, [bt, br, bb, bl], rad));
            }
            deco.draw_fragments(renderer, &fragments, &clip);
        }
        let (content_ox, content_oy, content_inset_h) = if let Some(ref bb) = cfg.block_box {
            bb.deco.draw_fragments(
                renderer,
                &[(bounds, bb.deco.border_widths, bb.deco.border_radius)],
                &clip,
            );
            (
                bb.deco.border_widths[3] + bb.deco.padding[3],
                bb.deco.border_widths[0] + bb.deco.padding[0],
                bb.deco.border_widths[3]
                    + bb.deco.padding[3]
                    + bb.deco.padding[1]
                    + bb.deco.border_widths[1],
            )
        } else {
            (0.0, 0.0, 0.0)
        };
        for (idx, line) in state.lines.iter().enumerate() {
            let (col_origin_x, col_avail_w, row_idx) = if let Some(mc) = state.multicol_layout {
                let col_idx = idx / mc.lines_per_col;
                let row = idx % mc.lines_per_col;
                (
                    bounds.x + content_ox + (col_idx as f32) * (mc.col_w + mc.col_gap),
                    (mc.col_w - line.indent).max(0.0),
                    row,
                )
            } else {
                (
                    bounds.x + content_ox,
                    (bounds.width - content_inset_h - line.indent - line.right_inset).max(0.0),
                    idx,
                )
            };
            let avail_w = col_avail_w;
            let (align_x, deco_left) = if let Some(ref deco) = cfg.inline_deco {
                let (pl, pr, bl, br, _) = deco.fragment_edges(idx, state.lines.len());
                let fw = bl + pl + line.width + pr + br;
                let bx = match resolve_horizontal_align_dir(Some(cfg.text_align), state.cached_rtl) {
                    alignment::Horizontal::Center => ((avail_w - fw) * 0.5).round().max(0.0),
                    alignment::Horizontal::Right => (avail_w - fw).round().max(0.0),
                    alignment::Horizontal::Left => 0.0,
                };
                (bx, bl + pl)
            } else {
                let ax = match resolve_horizontal_align_dir(Some(cfg.text_align), state.cached_rtl) {
                    alignment::Horizontal::Center => ((avail_w - line.width) * 0.5).max(0.0),
                    alignment::Horizontal::Right => (avail_w - line.width).max(0.0),
                    alignment::Horizontal::Left => 0.0,
                };
                (ax, 0.0)
            };
            let lx = col_origin_x + line.indent + align_x + deco_left;
            let ly = (bounds.y + content_oy).floor() + (row_idx as f32) * state.line_h_px;
            let ty = ly;
            for (span_idx, span) in line.spans.iter().enumerate() {
                if let Some(sb) = span.bg_box {
                    let b_uniform = (sb.border_widths[0] - sb.border_widths[1]).abs() < 1e-3
                        && (sb.border_widths[0] - sb.border_widths[2]).abs() < 1e-3
                        && (sb.border_widths[0] - sb.border_widths[3]).abs() < 1e-3;
                    let border_w = if b_uniform { sb.border_widths[0] } else { 0.0 };
                    let border_c = sb.border_color.map(scale_a).unwrap_or(Color::TRANSPARENT);
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle {
                                x: lx + span.x_offset - sb.pad[3] - sb.border_widths[3],
                                y: ly + span.y_offset - sb.pad[0] - sb.border_widths[0],
                                width: sb.width,
                                height: sb.height,
                            },
                            border: Border {
                                color: border_c,
                                width: border_w,
                                radius: corners_to_radius(sb.radius.resolve(sb.width, sb.height)),
                            },
                            shadow: Shadow::default(),
                            snap: false,
                        },
                        Background::Color(scale_a(sb.bg)),
                    );
                }
                let base_span_color = if forced_pal.is_some() {
                    color
                } else {
                    span.color_override
                        .map(|c| apply_font_smoothing_color(scale_a(c), cfg.font_smoothing))
                        .unwrap_or(color)
                };
                let span_color = if forced_pal.is_none() {
                    if let Some(ref layers) = cfg.bg_clip_gradient {
                        if base_span_color.a < 0.999 {
                            let sw = span
                                .raw_buf
                                .as_ref()
                                .map_or_else(|| span.para.min_width(), |r| r.min_bounds.width);
                            let sx = lx + span.x_offset + sw * 0.5;
                            let sy = ly + state.line_h_px * 0.5;
                            let g = crate::backgrounds::sample_bg_gradient_color(
                                layers,
                                bounds,
                                sx,
                                sy,
                                eff_opacity,
                            );
                            if base_span_color.a < 0.001 {
                                g
                            } else {
                                let inv = 1.0 - base_span_color.a;
                                let out_a = (base_span_color.a + g.a * inv).clamp(0.0, 1.0);
                                if out_a <= 1e-6 {
                                    Color::TRANSPARENT
                                } else {
                                    Color::from_rgba(
                                        (base_span_color.r * base_span_color.a + g.r * g.a * inv)
                                            / out_a,
                                        (base_span_color.g * base_span_color.a + g.g * g.a * inv)
                                            / out_a,
                                        (base_span_color.b * base_span_color.a + g.b * g.a * inv)
                                            / out_a,
                                        out_a,
                                    )
                                }
                            }
                        } else {
                            base_span_color
                        }
                    } else {
                        base_span_color
                    }
                } else {
                    base_span_color
                };
                if !text_shadows.is_empty() {
                    let span_hash = base_text_hash
                        ^ ((idx as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))
                        ^ ((span_idx as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9));
                    if let Some(ref raw) = span.raw_buf {
                        crate::effects::draw_raw_text_shadow(
                            renderer,
                            &raw.buffer,
                            raw.min_bounds,
                            Point::new(lx + span.x_offset, ty + raw.blink_y_offset + span.y_offset),
                            clip,
                            span_hash,
                            &text_shadows,
                        );
                    } else {
                        crate::effects::draw_paragraph_text_shadow(
                            renderer,
                            &span.para,
                            Point::new(lx + span.x_offset, ty + span.y_offset),
                            clip,
                            span_hash,
                            &text_shadows,
                        );
                    }
                }
                let drew_raw = span.raw_buf.as_ref().is_some_and(|raw| {
                    draw_raw_text(
                        renderer,
                        raw,
                        Point::new(lx + span.x_offset, ty + raw.blink_y_offset + span.y_offset),
                        span_color,
                        clip,
                    )
                });
                if !drew_raw {
                    renderer.fill_paragraph(
                        &span.para,
                        Point::new(lx + span.x_offset, ty + span.y_offset),
                        span_color,
                        clip,
                    );
                }
                match span.extra {
                    SpanExtra::None => {}
                    SpanExtra::SlashedZero { glyph_w } => {
                        draw_slashed_zero_overlay(
                            renderer,
                            lx + span.x_offset,
                            ty + span.y_offset,
                            glyph_w,
                            state.font_sz_px,
                            state.line_h_px,
                            span_color,
                        );
                    }
                    SpanExtra::FractionBar {
                        bar_x,
                        bar_y_off,
                        bar_w,
                    } => {
                        draw_fraction_bar(
                            renderer,
                            lx + bar_x,
                            ty + bar_y_off,
                            bar_w,
                            (state.font_sz_px / 15.0).clamp(1.0, 1.5),
                            span_color,
                        );
                    }
                }
            }
            cfg.draw_decorations(
                renderer,
                lx,
                ly,
                line.width,
                state.font_sz_px,
                state.line_h_px,
                state.resolved_font.weight,
                color,
                clip,
                line,
            );
        }
    };

    if cfg.clip_overflow || cfg.truncate {
        renderer.with_layer(clip_bounds, |renderer| {
            draw_lines(renderer, clip_bounds);
        });
    } else {
        draw_lines(renderer, clip_bounds);
    }
}

/// Unified ISS text widget returned by [`crate::text_tw`].
///
/// Combines native single-paragraph fast layout, extended typography (decorations, letter-spacing,
/// `tabular-nums`, `line-clamp`, whitespace/text transforms, text-indent, hyphens, justify,
/// gradient text clip, text shadows, `::first-line`/`::first-letter`/`::before`/`::after`), and
/// dynamic selector/`dark:`/`@theme` resolution into ONE widget pipeline with:
/// - `renderer.default_font().family` inheritance whenever `font-*` family is unset,
/// - a complete `#[derive(Hash, PartialEq, Eq)]` cache key covering every layout-affecting field,
/// - cached native paragraphs and cached `tabular-nums` digit widths in `Tree` state.
fn build_text_item_meta(style: &StyleRef<'_>) -> crate::iss_box::IssItemMeta {
    let mut meta = crate::iss_box::IssItemMeta::from_style(style, false);
    let is_clip = style.is_clipped() || style.is_scrollable() || style.truncate();
    meta.establishes_bfc = is_clip
        || matches!(
            style.display(),
            Some(
                iss_core::Display::FlowRoot
                    | iss_core::Display::Flex
                    | iss_core::Display::InlineFlex
                    | iss_core::Display::Grid
                    | iss_core::Display::InlineGrid
                    | iss_core::Display::Table
                    | iss_core::Display::InlineBlock
            )
        )
        || matches!(
            meta.float,
            Some(
                iss_core::Float::Left
                    | iss_core::Float::Right
                    | iss_core::Float::Start
                    | iss_core::Float::End
            )
        );
    meta
}

pub struct IssText<'a, Theme = iced::Theme, Renderer = iced::Renderer>
where
    Theme: text::Catalog,
    Renderer: adv_text::Renderer<Font = Font>,
{
    source: TextSource<'a>,
    item_meta: crate::iss_box::IssItemMeta,
    is_fast_path: bool,
    class: Theme::Class<'a>,
    _marker: std::marker::PhantomData<Renderer>,
}

impl<'a, Theme, Renderer> IssText<'a, Theme, Renderer>
where
    Theme: text::Catalog + 'a,
    Theme::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: adv_text::Renderer<Font = Font>,
{
    #[inline]
    pub(crate) fn from_style(
        content: impl text::IntoFragment<'a>,
        style: &StyleRef<'_>,
    ) -> Self {
        if style.features().is_none()
            && !style.is_hidden()
            && !style.truncate()
            && !style.has_live_unit_deps()
            && !matches!(style.text_align(), Some(TextAlign::Start | TextAlign::End))
        {
            let cfg = build_text_config(content.into_fragment(), style, style, None, false, true);
            let is_fast = cfg.block_box.is_none()
                && cfg.inline_deco.is_none()
                && !cfg.writing_mode.is_vertical();
            return Self {
                source: TextSource::Static(cfg),
                item_meta: build_text_item_meta(style),
                is_fast_path: is_fast,
                class: Theme::default(),
                _marker: std::marker::PhantomData,
            };
        }
        Self::from_style_with_state(content, style, IssNodeState::NONE)
    }

    #[cold]
    #[inline(never)]
    fn from_style_dynamic(
        content: impl text::IntoFragment<'a>,
        style: &StyleRef<'_>,
        forced_state: IssNodeState,
        force_extended: bool,
        allow_block_box: bool,
    ) -> Self {
        let frag = content.into_fragment();
        Self {
            source: TextSource::Dynamic(Box::new(DynamicTextSource {
                raw_content: frag.into_owned(),
                base_style: Box::new(style.clone().into_owned()),
                forced_state,
                force_extended,
                allow_block_box,
            })),
            item_meta: build_text_item_meta(style),
            is_fast_path: false,
            class: Theme::default(),
            _marker: std::marker::PhantomData,
        }
    }

    #[inline]
    pub(crate) fn from_style_with_state(
        content: impl text::IntoFragment<'a>,
        style: &StyleRef<'_>,
        forced_state: IssNodeState,
    ) -> Self {
        if style.has_theme_tokens() && crate::theme_scope::has_active_iss_theme() {
            let resolved =
                crate::theme_scope::resolve_with_active_theme(&style.clone().into_owned());
            return Self::from_style_with_state(content, &resolved.as_style_ref(), forced_state);
        }
        if style.has_selector_features()
            || style.has_unresolved_dark()
            || style.has_theme_tokens()
            || style.has_live_unit_deps()
            || !forced_state.is_empty()
            || (matches!(style.text_align(), Some(TextAlign::Start | TextAlign::End))
                && !style.rtl_flipped())
        {
            return Self::from_style_dynamic(content, style, forced_state, false, true);
        }
        Self::from_style_static(content, style, false, true)
    }

    pub(crate) fn from_style_list_item(
        content: impl text::IntoFragment<'a>,
        style: &StyleRef<'_>,
        allow_block_box: bool,
    ) -> Self {
        if style.has_selector_features()
            || style.has_unresolved_dark()
            || style.has_theme_tokens()
            || (matches!(style.text_align(), Some(TextAlign::Start | TextAlign::End))
                && !style.rtl_flipped())
        {
            return Self::from_style_dynamic(
                content,
                style,
                IssNodeState::NONE,
                true,
                allow_block_box,
            );
        }
        Self::from_style_static(content, style, true, allow_block_box)
    }

    pub(crate) fn from_style_forced_extended(
        content: impl text::IntoFragment<'a>,
        style: &StyleRef<'_>,
    ) -> Self {
        Self::from_style_static(content, style, true, true)
    }

    fn from_style_static(
        content: impl text::IntoFragment<'a>,
        style: &StyleRef<'_>,
        force_extended: bool,
        allow_block_box: bool,
    ) -> Self {
        if style.is_hidden() {
            return Self {
                source: TextSource::Hidden,
                item_meta: crate::iss_box::IssItemMeta::default(),
                is_fast_path: false,
                class: Theme::default(),
                _marker: std::marker::PhantomData,
            };
        }

        let has_text_pseudos = style
            .features()
            .contains(FeatureFlags::HAS_PSEUDO_ELEMENT)
            && (style.has_pseudo_element(PseudoElement::FirstLine)
                || style.has_pseudo_element(PseudoElement::FirstLetter)
                || style.has_before_or_after());

        let needs_extended = force_extended
            || style.features().contains(FeatureFlags::HAS_EXTENDED_TYPOGRAPHY)
            || style.truncate()
            || has_text_pseudos
            || style.font_feature_settings().is_some();

        let cfg = build_text_config(
            content.into_fragment(),
            style,
            style,
            None,
            force_extended,
            allow_block_box,
        );
        let is_fast = !needs_extended
            && cfg.block_box.is_none()
            && cfg.inline_deco.is_none()
            && !cfg.writing_mode.is_vertical();
        Self {
            source: TextSource::Static(cfg),
            item_meta: build_text_item_meta(style),
            is_fast_path: is_fast,
            class: Theme::default(),
            _marker: std::marker::PhantomData,
        }
    }

    /// Returns `true` when this text widget uses the static native single-paragraph fast path
    /// (zero dynamic selector resolution or extended multi-span typography).
    #[inline]
    pub fn is_fast_path(&self) -> bool {
        self.is_fast_path
    }
}

#[inline]
fn length_for_text(len: IssLength) -> Length {
    match len {
        IssLength::Px(px) => Length::Fixed(px),
        IssLength::Full
        | IssLength::Screen
        | IssLength::Svw
        | IssLength::Lvw
        | IssLength::Dvw
        | IssLength::Svh
        | IssLength::Lvh
        | IssLength::Dvh => Length::Fill,
        IssLength::Ch(c) => Length::Fixed(c * 8.0),
        IssLength::Fraction(_, _)
        | IssLength::Percent(_)
        | IssLength::CalcLinear(_, _)
        | IssLength::Auto
        | IssLength::MinContent
        | IssLength::MaxContent
        | IssLength::FitContent => Length::Shrink,
    }
}

/// Resolves a static [`TextConfig`] against active ancestor `**:*` / `*:*` inherited ops when
/// `has_active_inherited_ops()` is true (zero overhead on the common static path).
#[cold]
#[inline(never)]
fn resolve_static_text_with_inherited<'a>(cfg: &'a TextConfig<'a>) -> Option<TextConfig<'a>> {
    use iced::font::{Family, Style as FontIcedStyle, Weight};
    use iss_core::schema::PropValue;
    use iss_core::values::{
        ColorExpr, FontFamilyEntrySpec, FontFamilyStackSpec, LengthExpr, LetterSpacingExpr,
        LineHeightExpr,
    };
    use iss_core::{FontStyle, FontWeight, IssColor, IssStyle, Rule};

    let mut rules = Vec::new();
    if let Some(w) = cfg.style_width {
        rules.push(Rule::base(PropValue::Width(w.to_size_expr(false))));
    }
    if let Some(h) = cfg.style_height {
        rules.push(Rule::base(PropValue::Height(h.to_size_expr(true))));
    }
    if let Some(sz) = cfg.font_size {
        rules.push(Rule::base(PropValue::FontSize(LengthExpr::Px(sz))));
    }
    if let Some(lh) = cfg.line_height {
        let expr = match lh {
            iss_core::LineHeight::Relative(r) => LineHeightExpr::Relative(r),
            iss_core::LineHeight::Absolute(px) => LineHeightExpr::Length(LengthExpr::Px(px)),
        };
        rules.push(Rule::base(PropValue::LineHeight(expr)));
    }
    if let Some(fam) = cfg.font_override.family {
        let entry = match fam {
            Family::SansSerif => Some(FontFamilyEntrySpec::Sans),
            Family::Serif => Some(FontFamilyEntrySpec::Serif),
            Family::Monospace => Some(FontFamilyEntrySpec::Mono),
            _ => None,
        };
        if let Some(e) = entry {
            rules.push(Rule::base(PropValue::FontFamily(FontFamilyStackSpec(
                std::sync::Arc::from([e]),
            ))));
        }
    }
    if let Some(w) = cfg.font_override.weight {
        let fw = match w {
            Weight::Thin => FontWeight::Thin,
            Weight::ExtraLight => FontWeight::ExtraLight,
            Weight::Light => FontWeight::Light,
            Weight::Normal => FontWeight::Normal,
            Weight::Medium => FontWeight::Medium,
            Weight::Semibold => FontWeight::Semibold,
            Weight::Bold => FontWeight::Bold,
            Weight::ExtraBold => FontWeight::ExtraBold,
            Weight::Black => FontWeight::Black,
        };
        rules.push(Rule::base(PropValue::FontWeight(fw)));
    }
    if let Some(st) = cfg.font_override.style
        && st == FontIcedStyle::Italic {
            rules.push(Rule::base(PropValue::FontStyle(FontStyle::Italic)));
        }
    if let Some(c) = cfg.color {
        rules.push(Rule::base(PropValue::Color(ColorExpr::Solid(
            IssColor::rgba(
                (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
                (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
                (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
                (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
            ),
        ))));
    }
    if cfg.text_align != TextAlign::Start {
        rules.push(Rule::base(PropValue::TextAlign(cfg.text_align)));
    }
    if cfg.white_space != WhiteSpace::Normal {
        rules.push(Rule::base(PropValue::WhiteSpace(cfg.white_space)));
    }
    if cfg.truncate {
        rules.push(Rule::base(PropValue::OverflowX(iss_core::Overflow::Hidden)));
        rules.push(Rule::base(PropValue::OverflowY(iss_core::Overflow::Hidden)));
        rules.push(Rule::base(PropValue::TextOverflow(TextOverflow::Ellipsis)));
        rules.push(Rule::base(PropValue::WhiteSpace(WhiteSpace::Nowrap)));
    }
    if cfg.decoration_line.has_any_line() {
        rules.push(Rule::base(PropValue::TextDecorationLine(cfg.decoration_line)));
    }
    if let Some(dc) = cfg.decoration_color {
        let ce = match dc {
            iss_core::DecorationColor::Color(c) => ColorExpr::Solid(c),
            iss_core::DecorationColor::Current => ColorExpr::CurrentColor { alpha: None },
            iss_core::DecorationColor::Inherit => ColorExpr::Inherit,
        };
        rules.push(Rule::base(PropValue::TextDecorationColor(ce)));
    }
    if cfg.decoration_style != TextDecorationStyle::Solid {
        rules.push(Rule::base(PropValue::TextDecorationStyle(cfg.decoration_style)));
    }
    if let Some(ls) = cfg.letter_spacing {
        let le = match ls {
            iss_core::LetterSpacing::Em(e) => LetterSpacingExpr::Length(LengthExpr::Em(e)),
            iss_core::LetterSpacing::Px(px) => LetterSpacingExpr::Length(LengthExpr::Px(px)),
        };
        rules.push(Rule::base(PropValue::LetterSpacing(le)));
    }
    if (cfg.opacity - 1.0).abs() > 1e-4 {
        rules.push(Rule::base(PropValue::Opacity(cfg.opacity)));
    }
    if cfg.sr_only {
        rules.push(Rule::base(PropValue::SrOnly(true)));
    }
    let base = IssStyle::from_rules(rules);

    let is_empty = cfg.content.is_empty();
    let (ctx, desc_ops, direct_ops) = crate::selector_ctx::snapshot_current_selector_env_with_theme(
        iss_core::NodeStateFlags::NONE,
        &[],
        iss_core::NodeStateFlags::NONE,
        &[],
        is_empty,
        0,
    );
    let resolved = crate::selector_ctx::resolve_cascaded_style(&base, &ctx, &desc_ops, &direct_ops);
    let sref = resolved.as_style_ref();
    if sref.is_hidden() {
        return None;
    }
    Some(build_text_config(
        Cow::Borrowed(cfg.content.as_ref()),
        &sref,
        &sref,
        Some(&ctx),
        false,
        cfg.block_box.is_some(),
    ))
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssText<'a, Theme, Renderer>
where
    Theme: text::Catalog + 'a,
    Theme::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: adv_text::Renderer<Font = Font> + 'static,
{
    fn tag(&self) -> tree::Tag {
        match &self.source {
            TextSource::Hidden => {
                <crate::layout_m5::IssHidden as Widget<Message, Theme, Renderer>>::tag(
                    &crate::layout_m5::IssHidden::new(),
                )
            }
            TextSource::Static(_) | TextSource::Dynamic(_) => {
                tree::Tag::of::<IssTextTreeState>()
            }
        }
    }

    fn state(&self) -> tree::State {
        match &self.source {
            TextSource::Hidden => tree::State::None,
            TextSource::Static(_) | TextSource::Dynamic(_) => {
                tree::State::new(IssTextTreeState::new::<Renderer::Paragraph>(self.item_meta))
            }
        }
    }

    fn diff(&self, tree: &mut Tree) {
        if tree.tag == tree::Tag::of::<IssTextTreeState>() {
            let ts = tree.state.downcast_mut::<IssTextTreeState>();
            ts.meta = self.item_meta;
            ts.base_sr_only = self.item_meta.is_sr_only;
        }
    }

    fn size(&self) -> Size<Length> {
        match &self.source {
            TextSource::Hidden => Size::new(Length::Fixed(0.0), Length::Fixed(0.0)),
            TextSource::Static(cfg) => {
                let (mut w, mut h) = if cfg.can_use_native_paragraph(0.0) {
                    (cfg.fast_width, cfg.height)
                } else {
                    (cfg.width, cfg.height)
                };
                if let Some(ref bb) = cfg.block_box
                    && bb.box_sizing == iss_core::BoxSizing::Content
                {
                    let ih = bb.deco.padding[3]
                        + bb.deco.padding[1]
                        + bb.deco.border_widths[3]
                        + bb.deco.border_widths[1];
                    let iv = bb.deco.padding[0]
                        + bb.deco.padding[2]
                        + bb.deco.border_widths[0]
                        + bb.deco.border_widths[2];
                    if let Length::Fixed(px) = w {
                        w = Length::Fixed(px + ih);
                    }
                    if let Length::Fixed(px) = h {
                        h = Length::Fixed(px + iv);
                    }
                }
                Size::new(w, h)
            }
            TextSource::Dynamic(dyn_src) => {
                let sref = dyn_src.base_style.as_style_ref();
                let w = sref
                    .effective_width()
                    .map(length_for_text)
                    .unwrap_or(Length::Shrink);
                let h = sref
                    .effective_height()
                    .map(length_for_text)
                    .unwrap_or(Length::Shrink);
                Size::new(w, h)
            }
        }
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let inside_indent = current_list_inside_indent();
        let inh_typo = crate::frame_context::current_inherited_typo();
        let list_scope = crate::frame_context::current_list_scope();
        match &self.source {
            TextSource::Hidden => layout::Node::new(Size::ZERO),
            TextSource::Static(cfg) => {
                let ts = tree.state.downcast_mut::<IssTextTreeState>();
                if crate::selector_ctx::has_active_inherited_ops() {
                    let Some(mut live_cfg) = resolve_static_text_with_inherited(cfg) else {
                        ts.meta.is_sr_only = false;
                        ts.last_hidden = true;
                        return layout::Node::new(Size::ZERO);
                    };
                    ts.last_hidden = false;
                    if let Some(scope) = list_scope {
                        live_cfg = live_cfg.with_list_scope(scope);
                    }
                    if let Some(ref inh) = inh_typo {
                        live_cfg = live_cfg.with_inherited_typo(inh);
                    }
                    ts.meta.is_sr_only = live_cfg.sr_only;
                    if live_cfg.sr_only {
                        return layout::Node::new(limits.resolve(
                            Length::Fixed(1.0),
                            Length::Fixed(1.0),
                            Size::new(1.0, 1.0),
                        ));
                    }
                    let state = ts.state_mut::<Renderer::Paragraph>();
                    return live_cfg.layout_lines(state, renderer, limits, inside_indent);
                }
                ts.last_hidden = false;
                ts.meta.is_sr_only = cfg.sr_only;
                if cfg.sr_only {
                    return layout::Node::new(limits.resolve(
                        Length::Fixed(1.0),
                        Length::Fixed(1.0),
                        Size::new(1.0, 1.0),
                    ));
                }
                let state = ts.state_mut::<Renderer::Paragraph>();
                if list_scope.is_some() || inh_typo.is_some() {
                    let mut eff = if let Some(scope) = list_scope {
                        cfg.with_list_scope(scope)
                    } else {
                        cfg.clone()
                    };
                    if let Some(ref inh) = inh_typo {
                        eff = eff.with_inherited_typo(inh);
                    }
                    eff.layout_lines(state, renderer, limits, inside_indent)
                } else {
                    cfg.layout_lines(state, renderer, limits, inside_indent)
                }
            }
            TextSource::Dynamic(dyn_src) => {
                let ts = tree.state.downcast_mut::<IssTextTreeState>();
                let Some(mut cfg) = dyn_src.resolve_config() else {
                    ts.meta.is_sr_only = false;
                    ts.last_hidden = true;
                    return layout::Node::new(Size::ZERO);
                };
                ts.last_hidden = false;
                if let Some(scope) = list_scope {
                    cfg = cfg.with_list_scope(scope);
                }
                if let Some(ref inh) = inh_typo {
                    cfg = cfg.with_inherited_typo(inh);
                }
                ts.meta.is_sr_only = cfg.sr_only;
                if cfg.sr_only {
                    return layout::Node::new(limits.resolve(
                        Length::Fixed(1.0),
                        Length::Fixed(1.0),
                        Size::new(1.0, 1.0),
                    ));
                }
                let state = ts.state_mut::<Renderer::Paragraph>();
                cfg.layout_lines(state, renderer, limits, inside_indent)
            }
        }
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
        if crate::frame_context::FrameContext::with(|fc| fc.draw_abs_escape_cb.get().is_some()) {
            return;
        }
        let bounds = layout.bounds();
        let inh_typo = crate::frame_context::current_inherited_typo();
        let list_scope = crate::frame_context::current_list_scope();
        match &self.source {
            TextSource::Hidden => {}
            TextSource::Static(cfg) => {
                if crate::selector_ctx::has_active_inherited_ops() {
                    let Some(mut live_cfg) = resolve_static_text_with_inherited(cfg) else {
                        return;
                    };
                    if let Some(scope) = list_scope {
                        live_cfg = live_cfg.with_list_scope(scope);
                    }
                    if let Some(ref inh) = inh_typo {
                        live_cfg = live_cfg.with_inherited_typo(inh);
                    }
                    if live_cfg.sr_only {
                        return;
                    }
                    let state = tree
                        .state
                        .downcast_ref::<IssTextTreeState>()
                        .state_ref::<Renderer::Paragraph>();
                    draw_text_config(
                        &live_cfg,
                        state,
                        &self.class,
                        renderer,
                        theme,
                        defaults,
                        bounds,
                        viewport,
                    );
                    return;
                }
                if cfg.sr_only {
                    return;
                }
                let state = tree
                    .state
                    .downcast_ref::<IssTextTreeState>()
                    .state_ref::<Renderer::Paragraph>();
                if list_scope.is_some() || inh_typo.is_some() {
                    let mut eff = if let Some(scope) = list_scope {
                        cfg.with_list_scope(scope)
                    } else {
                        cfg.clone()
                    };
                    if let Some(ref inh) = inh_typo {
                        eff = eff.with_inherited_typo(inh);
                    }
                    draw_text_config(
                        &eff,
                        state,
                        &self.class,
                        renderer,
                        theme,
                        defaults,
                        bounds,
                        viewport,
                    );
                } else {
                    draw_text_config(
                        cfg,
                        state,
                        &self.class,
                        renderer,
                        theme,
                        defaults,
                        bounds,
                        viewport,
                    );
                }
            }
            TextSource::Dynamic(dyn_src) => {
                let Some(mut cfg) = dyn_src.resolve_config() else {
                    return;
                };
                if let Some(scope) = list_scope {
                    cfg = cfg.with_list_scope(scope);
                }
                if let Some(ref inh) = inh_typo {
                    cfg = cfg.with_inherited_typo(inh);
                }
                if cfg.sr_only {
                    return;
                }
                let state = tree
                    .state
                    .downcast_ref::<IssTextTreeState>()
                    .state_ref::<Renderer::Paragraph>();
                draw_text_config(
                    &cfg,
                    state,
                    &self.class,
                    renderer,
                    theme,
                    defaults,
                    bounds,
                    viewport,
                );
            }
        }
    }
}

impl<'a, Message, Theme, Renderer> From<IssText<'a, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: text::Catalog + 'a,
    Theme::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: adv_text::Renderer<Font = Font> + 'static,
{
    fn from(t: IssText<'a, Theme, Renderer>) -> Self {
        Element::new(t)
    }
}

/// Internal testing helpers for verifying `IssText` font inheritance and paragraph/digit caching.
#[doc(hidden)]
pub fn iss_text_resolved_font<P: Paragraph + 'static>(tree: &Tree) -> Option<Font> {
    if tree.tag == tree::Tag::of::<IssTextTreeState>() {
        Some(
            tree.state
                .downcast_ref::<IssTextTreeState>()
                .state_ref::<P>()
                .resolved_font,
        )
    } else {
        None
    }
}

#[doc(hidden)]
pub fn iss_text_shape_count<P: Paragraph + 'static>(tree: &Tree) -> u64 {
    if tree.tag == tree::Tag::of::<IssTextTreeState>() {
        tree.state
            .downcast_ref::<IssTextTreeState>()
            .state_ref::<P>()
            .shape_count
    } else {
        0
    }
}

#[doc(hidden)]
pub fn iss_text_digit_measure_count<P: Paragraph + 'static>(tree: &Tree) -> u64 {
    if tree.tag == tree::Tag::of::<IssTextTreeState>() {
        tree.state
            .downcast_ref::<IssTextTreeState>()
            .state_ref::<P>()
            .digit_measure_count
    } else {
        0
    }
}
