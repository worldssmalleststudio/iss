//! Styled text decorations (solid/double/dotted/dashed/wavy), gradient text clip, and [`IssText`].

use std::borrow::Cow;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::text::{self as adv_text, Paragraph};
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::Widget;
use iced::alignment;
use iced::border::Border;
use iced::font::Font;
use iced::widget::{text, Text};
use iced::{mouse, Background, Color, Element, Length, Pixels, Point, Rectangle, Shadow, Size};

use iss_core::{
    BgClip, ContentValue, FeatureFlags, FontVariantNumeric, IssLength, LineClamp, LineHeight,
    PseudoElement, SelectorEvalContext, StyleRef, TextAlign, TextDecorationStyle,
    TextDecorationThickness, TextOverflow, TextUnderlineOffset, WhiteSpace,
};

use crate::decorators::corners_to_radius;
use crate::pseudo::{extract_first_pseudo_config, extract_inline_pseudo_run};
use crate::selector_ctx::IssNodeState;
use crate::to_iced_color;
use super::extended::{quick_hash, ExtendedConfig, ExtendedState, ExtendedText};
use super::{
    apply_text_transform_cow, current_list_inside_indent, normalize_whitespace_cow,
    resolve_fast_wrapping, resolve_horizontal_align, resolve_horizontal_align_dir,
    resolve_iced_font,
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
                                radius: corners_to_radius(dc.radius),
                            },
                            shadow: Shadow::default(),
                        },
                        Background::Color(bg),
                    );
                }
                renderer.fill_paragraph(
                    &dc.para,
                    Point::new(bounds.x + dc.x, bounds.y + dc.y),
                    dc.color.unwrap_or(color),
                    clip,
                );
            }
            for (idx, line) in state.lines.iter().enumerate() {
                let avail_w = (bounds.width - line.indent).max(0.0);
                let align_x = match resolve_horizontal_align_dir(
                    Some(self.cfg.text_align),
                    state.cached_rtl,
                ) {
                    alignment::Horizontal::Center => ((avail_w - line.width) * 0.5).max(0.0),
                    alignment::Horizontal::Right => (avail_w - line.width).max(0.0),
                    alignment::Horizontal::Left => 0.0,
                };
                let lx = bounds.x + line.indent + align_x;
                let ly = bounds.y + (idx as f32) * state.line_h_px;
                let ty = ly + text_y_cal;
                for (span_idx, span) in line.spans.iter().enumerate() {
                    if let Some((bg, pad, rad, bw, bh)) = span.bg_box {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle {
                                    x: lx + span.x_offset - pad[3],
                                    y: ly + span.y_offset - pad[0],
                                    width: bw,
                                    height: bh,
                                },
                                border: Border {
                                    color: Color::TRANSPARENT,
                                    width: 0.0,
                                    radius: corners_to_radius(rad),
                                },
                                shadow: Shadow::default(),
                            },
                            Background::Color(bg),
                        );
                    }
                    let base_span_color = span.color_override.unwrap_or(color);
                    let span_color = if let Some(ref cb) = self.cfg.bg_clip_gradient {
                        if base_span_color.a < 0.999 {
                            let sx = lx + span.x_offset + span.para.min_width() * 0.5;
                            let sy = ly + state.line_h_px * 0.5;
                            let g = crate::backgrounds::sample_bg_gradient_color(
                                cb,
                                bounds,
                                sx,
                                sy,
                                self.cfg.opacity,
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
                                        (base_span_color.r * base_span_color.a + g.r * g.a * inv) / out_a,
                                        (base_span_color.g * base_span_color.a + g.g * g.a * inv) / out_a,
                                        (base_span_color.b * base_span_color.a + g.b * g.a * inv) / out_a,
                                        out_a,
                                    )
                                }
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
                        crate::effects::draw_paragraph_text_shadow(
                            renderer,
                            &span.para,
                            Point::new(lx + span.x_offset, ty + span.y_offset),
                            clip,
                            span_hash,
                            &text_shadows,
                        );
                    }
                    renderer.fill_paragraph(
                        &span.para,
                        Point::new(lx + span.x_offset, ty + span.y_offset),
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

struct DynamicText<'a, Theme, Renderer>
where
    Theme: text::Catalog,
    Renderer: adv_text::Renderer<Font = Font>,
{
    raw_content: String,
    base_style: Box<iss_core::IssStyle>,
    forced_state: IssNodeState,
    class: Theme::Class<'a>,
    _marker: std::marker::PhantomData<Renderer>,
}

impl<'a, Theme, Renderer> DynamicText<'a, Theme, Renderer>
where
    Theme: text::Catalog + 'a,
    Theme::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: adv_text::Renderer<Font = Font> + 'static,
{
    fn build_extended(&self) -> Option<ExtendedText<'a, Theme, Renderer>> {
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
        if sref.is_hidden() || sref.is_sr_only() {
            return None;
        }
        let ext = IssText::from_style_opts_with_ctx(
            self.raw_content.clone(),
            &sref,
            &base_src.as_style_ref(),
            Some(&ctx),
            true,
        );
        match ext.inner {
            IssTextInner::Extended(e) => Some(e),
            _ => None,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for DynamicText<'a, Theme, Renderer>
where
    Theme: text::Catalog + 'a,
    Theme::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: adv_text::Renderer<Font = Font> + 'static,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ExtendedState<Renderer::Paragraph>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ExtendedState::<Renderer::Paragraph>::default())
    }

    fn size(&self) -> Size<Length> {
        let sref = self.base_style.as_style_ref();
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

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let Some(ext) = self.build_extended() else {
            return layout::Node::new(Size::ZERO);
        };
        <ExtendedText<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::layout(
            &ext, tree, renderer, limits,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        defaults: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let Some(mut ext) = self.build_extended() else {
            return;
        };
        let _ = &self.class;
        // Ensure paragraph matches the resolved dynamic text style when state changes on draw.
        ext.class = Theme::default();
        <ExtendedText<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
            &ext, tree, renderer, theme, defaults, layout, cursor, viewport,
        );
    }
}

enum IssTextInner<'a, Theme, Renderer>
where
    Theme: text::Catalog,
    Renderer: adv_text::Renderer<Font = Font>,
{
    Fast(Text<'a, Theme, Renderer>),
    Extended(ExtendedText<'a, Theme, Renderer>),
    Dynamic(Box<DynamicText<'a, Theme, Renderer>>),
    Hidden(crate::layout_m5::IssHidden),
}

/// Dual-path ISS text widget returned by [`crate::text_tw`].
///
/// Takes the zero-overhead native Iced [`Text`] fast path when no extended typography
/// features are active, and switches to the internal `ExtendedText` widget automatically for decorations,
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
    #[inline]
    pub(crate) fn from_style(
        content: impl text::IntoFragment<'a>,
        style: &StyleRef<'_>,
    ) -> Self {
        if style.features().is_none()
            && !style.is_hidden()
            && !style.truncate()
            && !matches!(style.text_align(), Some(TextAlign::Start | TextAlign::End))
        {
            return Self::build_fast_text(content, style);
        }
        Self::from_style_with_state(content, style, IssNodeState::NONE)
    }

    #[inline]
    fn build_fast_text(
        content: impl text::IntoFragment<'a>,
        style: &StyleRef<'_>,
    ) -> Self {
        let fast_wrapping = resolve_fast_wrapping(style);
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
        Self {
            inner: IssTextInner::Fast(t),
        }
    }

    #[cold]
    #[inline(never)]
    fn from_style_dynamic(
        content: impl text::IntoFragment<'a>,
        style: &StyleRef<'_>,
        forced_state: IssNodeState,
    ) -> Self {
        let frag = content.into_fragment();
        Self {
            inner: IssTextInner::Dynamic(Box::new(DynamicText {
                raw_content: frag.into_owned(),
                base_style: Box::new(style.clone().into_owned()),
                forced_state,
                class: Theme::default(),
                _marker: std::marker::PhantomData,
            })),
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
            || !forced_state.is_empty()
            || (matches!(style.text_align(), Some(TextAlign::Start | TextAlign::End))
                && !style.rtl_flipped())
        {
            return Self::from_style_dynamic(content, style, forced_state);
        }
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

    #[inline]
    fn from_style_opts(
        content: impl text::IntoFragment<'a>,
        style: &StyleRef<'_>,
        force_extended: bool,
    ) -> Self {
        Self::from_style_opts_with_ctx(content, style, style, None, force_extended)
    }

    fn from_style_opts_with_ctx(
        content: impl text::IntoFragment<'a>,
        style: &StyleRef<'_>,
        pseudo_source: &StyleRef<'_>,
        ctx: Option<&SelectorEvalContext>,
        force_extended: bool,
    ) -> Self {
        if style.is_hidden() || style.is_sr_only() {
            return Self {
                inner: IssTextInner::Hidden(crate::layout_m5::IssHidden::new()),
            };
        }

        let has_text_pseudos = pseudo_source
            .features()
            .contains(FeatureFlags::HAS_PSEUDO_ELEMENT)
            && (pseudo_source.has_pseudo_element(PseudoElement::FirstLine)
                || pseudo_source.has_pseudo_element(PseudoElement::FirstLetter)
                || pseudo_source.has_before_or_after());

        let needs_extended = force_extended
            || style.features().contains(FeatureFlags::HAS_EXTENDED_TYPOGRAPHY)
            || style.truncate()
            || has_text_pseudos;

        if !needs_extended {
            return Self::build_fast_text(content, style);
        }
        let fast_wrapping = resolve_fast_wrapping(style);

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
                extract_inline_pseudo_run(pseudo_source, PseudoElement::Before, eval_ctx)
                    .map(Box::new),
                extract_inline_pseudo_run(pseudo_source, PseudoElement::After, eval_ctx)
                    .map(Box::new),
            )
        } else {
            (None, None, None)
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
            first_pseudo,
            before_run,
            after_run,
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
    Theme: text::Catalog + 'a,
    Theme::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: adv_text::Renderer<Font = Font> + 'static,
{
    fn tag(&self) -> tree::Tag {
        match &self.inner {
            IssTextInner::Fast(t) => <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::tag(t),
            IssTextInner::Extended(e) => <ExtendedText<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::tag(e),
            IssTextInner::Dynamic(d) => <DynamicText<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::tag(d),
            IssTextInner::Hidden(h) => <crate::layout_m5::IssHidden as Widget<Message, Theme, Renderer>>::tag(h),
        }
    }

    fn state(&self) -> tree::State {
        match &self.inner {
            IssTextInner::Fast(t) => <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::state(t),
            IssTextInner::Extended(e) => <ExtendedText<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::state(e),
            IssTextInner::Dynamic(d) => <DynamicText<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::state(d),
            IssTextInner::Hidden(h) => <crate::layout_m5::IssHidden as Widget<Message, Theme, Renderer>>::state(h),
        }
    }

    fn size(&self) -> Size<Length> {
        match &self.inner {
            IssTextInner::Fast(t) => <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::size(t),
            IssTextInner::Extended(e) => <ExtendedText<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::size(e),
            IssTextInner::Dynamic(d) => <DynamicText<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::size(d),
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
            IssTextInner::Dynamic(d) => {
                <DynamicText<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::layout(
                    d, tree, renderer, limits,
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
            IssTextInner::Dynamic(d) => {
                <DynamicText<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
                    d, tree, renderer, theme, style, layout, cursor, viewport,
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
    Theme::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: adv_text::Renderer<Font = Font> + 'static,
{
    fn from(t: IssText<'a, Theme, Renderer>) -> Self {
        Element::new(t)
    }
}
