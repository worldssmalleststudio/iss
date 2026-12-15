//! Extracted pseudo-element metadata and lightweight leaf widgets for [`super::IssPseudoBox`]
//! and [`crate::IssText`].


use iced::advanced::image as adv_image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::text::{self as adv_text, Paragraph};
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::Widget;
use iced::alignment;
use iced::font::Font;
use iced::widget::{image as widget_image, Space};
use iced::{mouse, Color, Element, Length, Pixels, Rectangle, Size};

use iss_core::{
    AlignItems, AuthoredCorners, BoxSizing, ContentValue, Display, Float, IssLength, IssOffset,
    IssStyle, LetterSpacing, LineHeight, Position, PseudoElement, SelectorEvalContext, StyleRef,
    TextTransform, ZIndex,
};

use crate::iss_box::IssBox;
use crate::to_iced_color;
use crate::typography::{apply_text_transform, resolve_horizontal_align_dir, resolve_iced_font};
use crate::widgets::build_iss_box_config_and_inner;

/// Extracted `::first-line` style overrides for [`crate::IssText`].
#[derive(Debug, Clone)]
pub(crate) struct FirstLineStyle {
    pub(crate) color: Option<Color>,
    pub(crate) font: Option<Font>,
    pub(crate) font_size: Option<f32>,
    pub(crate) text_transform: Option<TextTransform>,
    pub(crate) letter_spacing: Option<LetterSpacing>,
}

/// Extracted `::first-letter` style overrides (including `float-left` drop-caps) for [`crate::IssText`].
#[derive(Debug, Clone)]
pub(crate) struct FirstLetterStyle {
    pub(crate) color: Option<Color>,
    pub(crate) font: Option<Font>,
    pub(crate) font_size: Option<f32>,
    pub(crate) line_height: Option<LineHeight>,
    pub(crate) text_transform: Option<TextTransform>,
    pub(crate) float_left: bool,
    pub(crate) margin: [f32; 4],
    pub(crate) pad: [f32; 4],
    pub(crate) bg: Option<Color>,
    pub(crate) radius: AuthoredCorners,
}

/// Combined `::first-line` / `::first-letter` configuration boxed onto `ExtendedConfig`.
#[derive(Debug, Clone)]
pub(crate) struct FirstPseudoConfig {
    pub(crate) first_line: Option<FirstLineStyle>,
    pub(crate) first_letter: Option<FirstLetterStyle>,
}

/// Extracted inline `::before` or `::after` run rendered inside [`crate::IssText`].
#[derive(Debug, Clone)]
pub(crate) struct InlinePseudoRun {
    pub(crate) text: String,
    pub(crate) color: Option<Color>,
    pub(crate) font: Option<Font>,
    pub(crate) font_size: Option<f32>,
    pub(crate) bg: Option<Color>,
    pub(crate) pad: [f32; 4],
    pub(crate) margin: [f32; 4],
    pub(crate) radius: AuthoredCorners,
    pub(crate) width: Option<f32>,
    pub(crate) height: Option<f32>,
    pub(crate) border_widths: [f32; 4],
    pub(crate) border_color: Option<Color>,
    pub(crate) is_inline_block: bool,
    pub(crate) box_sizing: BoxSizing,
}

/// Extracts `::first-line` and `::first-letter` overrides from `style` if present.
pub(crate) fn extract_first_pseudo_config(
    style: &StyleRef<'_>,
    ctx: &SelectorEvalContext,
) -> Option<Box<FirstPseudoConfig>> {
    let fl = style
        .resolve_pseudo_style(PseudoElement::FirstLine, ctx)
        .map(|s| {
            let sr = s.as_style_ref();
            FirstLineStyle {
                color: sr.resolved_text_color(None).map(to_iced_color),
                font: resolve_iced_font(&sr),
                font_size: sr.font_size(),
                text_transform: sr.text_transform(),
                letter_spacing: sr.letter_spacing(),
            }
        });
    let flet = style
        .resolve_pseudo_style(PseudoElement::FirstLetter, ctx)
        .map(|s| {
            let sr = s.as_style_ref();
            FirstLetterStyle {
                color: sr.resolved_text_color(None).map(to_iced_color),
                font: resolve_iced_font(&sr),
                font_size: sr.font_size(),
                line_height: sr.resolved_line_height(),
                text_transform: sr.text_transform(),
                float_left: matches!(sr.float(), Some(Float::Left | Float::Start)),
                margin: sr.resolved_margin(),
                pad: sr.resolved_padding(),
                bg: sr.resolved_bg(None).map(to_iced_color),
                radius: sr.authored_border_radius(),
            }
        });
    if fl.is_none() && flet.is_none() {
        None
    } else {
        Some(Box::new(FirstPseudoConfig {
            first_line: fl,
            first_letter: flet,
        }))
    }
}

/// Extracts an inline `::before` or `::after` text run from `style` (following Tailwind CSS v4
/// default `content: ""` semantics; suppressed by `content-none`).
pub(crate) fn extract_inline_pseudo_run(
    style: &StyleRef<'_>,
    pseudo: PseudoElement,
    ctx: &SelectorEvalContext,
) -> Option<InlinePseudoRun> {
    let ps = style.resolve_pseudo_style(pseudo, ctx)?;
    let sr = ps.as_style_ref();
    let cv = sr.content_value();
    if matches!(cv, Some(ContentValue::None)) {
        return None;
    }
    let raw = sr.content_str().unwrap_or("");
    let bg = sr.resolved_bg(None).map(to_iced_color);
    let pad = sr.resolved_padding();
    let width = sr.effective_width().and_then(|l| match l {
        IssLength::Px(px) => Some(px),
        _ => None,
    });
    let height = sr.effective_height().and_then(|l| match l {
        IssLength::Px(px) => Some(px),
        _ => None,
    });
    let border_widths = sr.effective_border_widths();
    let border_color = sr.resolved_border_color(None).map(to_iced_color);
    let is_inline_block = matches!(
        sr.display(),
        Some(Display::InlineBlock | Display::Block | Display::InlineFlex | Display::Flex)
    );
    let box_sizing = sr.box_sizing().unwrap_or(BoxSizing::Border);
    if cv.is_none()
        && raw.is_empty()
        && bg.is_none()
        && pad == [0.0; 4]
        && border_widths == [0.0; 4]
        && width.is_none()
        && height.is_none()
    {
        return None;
    }
    let text = apply_text_transform(raw, sr.text_transform());
    Some(InlinePseudoRun {
        text,
        color: sr.resolved_text_color(None).map(to_iced_color),
        font: resolve_iced_font(&sr),
        font_size: sr.font_size(),
        bg,
        pad,
        margin: sr.resolved_margin(),
        radius: sr.authored_border_radius(),
        width,
        height,
        border_widths,
        border_color,
        is_inline_block,
        box_sizing,
    })
}

/// Resolves a `before:` or `after:` pseudo-element style against `ctx`, following Tailwind CSS v4
/// semantics where `before:*` / `after:*` automatically default `content` to `""` unless
/// explicitly suppressed with `content-none`.
pub(crate) fn resolve_generated_pseudo_style(
    base: &StyleRef<'_>,
    host_effective: &IssStyle,
    pseudo: PseudoElement,
    ctx: &SelectorEvalContext,
) -> Option<IssStyle> {
    let ps = base.resolve_pseudo_style(pseudo, ctx)?;
    if matches!(ps.as_style_ref().content_value(), Some(ContentValue::None)) {
        return None;
    }
    let mut keep = iss_core::schema::PropBitSet::EMPTY;
    keep.insert(iss_core::schema::PropId::FontSize);
    keep.insert(iss_core::schema::PropId::Color);
    keep.insert(iss_core::schema::PropId::FontWeight);
    keep.insert(iss_core::schema::PropId::FontFamily);
    keep.insert(iss_core::schema::PropId::LineHeight);
    let inherited = host_effective.keep_props(keep);
    Some(inherited.with(&ps))
}

#[inline]
pub(crate) fn resolve_offset_px(off: Option<IssOffset>, container_px: f32) -> Option<f32> {
    off?.resolve(container_px)
}

#[inline]
pub(crate) fn is_pseudo_absolute(style: &IssStyle) -> bool {
    matches!(
        style.as_style_ref().position(),
        Some(Position::Absolute | Position::Fixed)
    )
}

#[inline]
pub(crate) fn is_pseudo_block(style: &IssStyle) -> bool {
    style.as_style_ref().display() == Some(Display::Block)
}

#[inline]
pub(crate) fn pseudo_z_index(style: &IssStyle) -> i16 {
    match style.as_style_ref().z_index() {
        Some(ZIndex::Value(v)) => v,
        _ => 0,
    }
}

/// Lightweight text leaf for generated `::before`/`::after` strings requiring NO `Theme: text::Catalog`.
struct PseudoTextLeaf {
    content: String,
    font: Option<Font>,
    font_size: Option<f32>,
    line_height: Option<LineHeight>,
    letter_spacing: Option<LetterSpacing>,
    color: Option<Color>,
    align: alignment::Horizontal,
}

struct PseudoTextState<P: Paragraph> {
    para: Option<P>,
    tracked_chars: Vec<(f32, P)>,
    tracked_size: Size,
}

impl<P: Paragraph> Default for PseudoTextState<P> {
    fn default() -> Self {
        Self {
            para: None,
            tracked_chars: Vec::new(),
            tracked_size: Size::ZERO,
        }
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for PseudoTextLeaf
where
    Renderer: adv_text::Renderer<Font = Font> + 'static,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<PseudoTextState<Renderer::Paragraph>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(PseudoTextState::<Renderer::Paragraph>::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let font = self.font.unwrap_or_else(|| renderer.default_font());
        let size = self.font_size.unwrap_or_else(|| renderer.default_size().0);
        let lh = crate::typography::shaper::resolve_iced_line_height(self.line_height, size);
        let tracking_px = self.letter_spacing.map_or(0.0, |ls| ls.resolve_px(size));
        let st = tree
            .state
            .downcast_mut::<PseudoTextState<Renderer::Paragraph>>();
        if tracking_px.abs() >= 1e-4 && !self.content.is_empty() {
            let mut chars_out = Vec::with_capacity(self.content.chars().count());
            let mut cx = 0.0_f32;
            let mut max_h = 0.0_f32;
            let total = self.content.chars().count();
            for (idx, ch) in self.content.chars().enumerate() {
                let mut buf = [0u8; 4];
                let cs = ch.encode_utf8(&mut buf);
                let cp = Renderer::Paragraph::with_text(adv_text::Text {
                    content: cs,
                    bounds: Size::INFINITE,
                    size: Pixels(size),
                    line_height: lh,
                    font,
                    align_x: adv_text::Alignment::Left,
                    align_y: alignment::Vertical::Top,
                    shaping: adv_text::Shaping::Advanced,
                    wrapping: adv_text::Wrapping::None,
                });
                let mb = cp.min_bounds();
                max_h = max_h.max(mb.height);
                chars_out.push((cx, cp));
                cx += mb.width;
                if idx + 1 < total {
                    cx += tracking_px;
                }
            }
            let min_b = Size::new(cx.max(0.0), max_h);
            st.para = None;
            st.tracked_chars = chars_out;
            st.tracked_size = min_b;
            return layout::Node::new(limits.resolve(Length::Shrink, Length::Shrink, min_b));
        }
        let bounds = limits.max();
        let para = Renderer::Paragraph::with_text(adv_text::Text {
            content: &self.content,
            bounds,
            size: Pixels(size),
            line_height: lh,
            font,
            align_x: self.align.into(),
            align_y: alignment::Vertical::Top,
            shaping: adv_text::Shaping::Advanced,
            wrapping: adv_text::Wrapping::None,
        });
        let min_b = para.min_bounds();
        st.para = Some(para);
        st.tracked_chars.clear();
        st.tracked_size = Size::ZERO;
        layout::Node::new(limits.resolve(Length::Shrink, Length::Shrink, min_b))
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        defaults: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let st = tree
            .state
            .downcast_ref::<PseudoTextState<Renderer::Paragraph>>();
        let bounds = layout.bounds();
        let col = self.color.unwrap_or(defaults.text_color);
        if !st.tracked_chars.is_empty() {
            let align_x = match self.align {
                alignment::Horizontal::Center => {
                    ((bounds.width - st.tracked_size.width) * 0.5).max(0.0)
                }
                alignment::Horizontal::Right => (bounds.width - st.tracked_size.width).max(0.0),
                alignment::Horizontal::Left => 0.0,
            };
            for (x_off, cp) in &st.tracked_chars {
                renderer.fill_paragraph(
                    cp,
                    iced::Point::new(bounds.x + align_x + *x_off, bounds.y),
                    col,
                    *viewport,
                );
            }
            return;
        }
        let Some(ref para) = st.para else { return };
        let anchor = bounds.anchor(para.min_bounds(), para.align_x(), para.align_y());
        renderer.fill_paragraph(para, anchor, col, *viewport);
    }
}

pub(crate) fn build_pseudo_box<'a, Message, Theme, Renderer>(
    ps: &IssStyle,
    rtl: bool,
) -> IssBox<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: adv_text::Renderer<Font = Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    build_pseudo_box_inner(ps, rtl, false)
}

pub(crate) fn build_inflow_pseudo_box<'a, Message, Theme, Renderer>(
    ps: &IssStyle,
    rtl: bool,
) -> IssBox<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: adv_text::Renderer<Font = Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    build_pseudo_box_inner(ps, rtl, true)
}

fn build_pseudo_box_inner<'a, Message, Theme, Renderer>(
    ps: &IssStyle,
    rtl: bool,
    strip_auto_margin: bool,
) -> IssBox<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: adv_text::Renderer<Font = Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    let sref = ps.as_style_ref();
    let raw_txt = sref.content_str().unwrap_or("");
    let inner: Element<'a, Message, Theme, Renderer> = if raw_txt.is_empty() {
        Space::new().into()
    } else {
        let txt = apply_text_transform(raw_txt, sref.text_transform());
        Element::new(PseudoTextLeaf {
            content: txt,
            font: resolve_iced_font(&sref),
            font_size: sref.font_size(),
            line_height: sref.resolved_line_height(),
            letter_spacing: sref.letter_spacing(),
            color: sref.resolved_text_color(None).map(to_iced_color),
            align: resolve_horizontal_align_dir(sref.text_align(), rtl),
        })
    };
    let align_x = match sref.justify_content() {
        Some(iss_core::JustifyContent::Center) => Some(alignment::Horizontal::Center),
        Some(iss_core::JustifyContent::End) => Some(alignment::Horizontal::Right),
        _ => None,
    };
    let align_y = match sref.align_items() {
        Some(AlignItems::Center) => Some(alignment::Vertical::Center),
        Some(AlignItems::End) => Some(alignment::Vertical::Bottom),
        _ => None,
    };
    let mut cfg = build_iss_box_config_and_inner(&sref, align_x, align_y, false, false);
    // Single-owner positioning: `layout_abs_pseudo` owns absolute/fixed placement and inset
    // stretch for generated pseudo boxes, so strip absolute/fixed mode and insets from the
    // inner `IssBoxConfig` to prevent double-applied offsets and stretch.
    if matches!(
        cfg.pos_mode,
        crate::iss_box::PosMode::Absolute | crate::iss_box::PosMode::Fixed
    ) {
        cfg.pos_mode = crate::iss_box::PosMode::None;
        cfg.meta.is_absolute = false;
        cfg.pos_top = None;
        cfg.pos_right = None;
        cfg.pos_bottom = None;
        cfg.pos_left = None;
    }
    if strip_auto_margin {
        cfg.margin_auto_mask = 0;
    }
    IssBox::new(inner, cfg)
}

