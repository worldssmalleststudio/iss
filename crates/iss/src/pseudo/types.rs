//! Extracted pseudo-element metadata and lightweight leaf widgets for [`super::IssPseudoBox`]
//! and [`crate::IssText`].

use std::cell::RefCell;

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
    AlignItems, AuthoredCorners, ContentValue, Display, Float, IssOffset, IssStyle, LetterSpacing,
    LineHeight, Position, PseudoElement, ResolvedCorners, SelectorEvalContext, StyleRef,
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
    if sr.content_value() == Some(ContentValue::None) {
        return None;
    }
    let raw = sr.content_str().unwrap_or("");
    let bg = sr.resolved_bg(None).map(to_iced_color);
    let pad = sr.resolved_padding();
    if sr.content_value().is_none()
        && raw.is_empty()
        && bg.is_none()
        && pad == [0.0; 4]
        && sr.effective_width().is_none()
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
    })
}

/// Resolves a `before:` or `after:` pseudo-element style against `ctx`, following Tailwind CSS v4
/// semantics where `before:*` / `after:*` automatically default `content` to `""` unless
/// explicitly suppressed with `content-none` (`ContentValue::None`).
pub(crate) fn resolve_generated_pseudo_style(
    base: &StyleRef<'_>,
    host_effective: &IssStyle,
    pseudo: PseudoElement,
    ctx: &SelectorEvalContext,
) -> Option<IssStyle> {
    let mut ps = base.resolve_pseudo_style(pseudo, ctx)?;
    if ps.as_style_ref().content_value() == Some(ContentValue::None) {
        return None;
    }
    let host_ref = host_effective.as_style_ref();
    if ps.hot.font_size.is_none() {
        ps.hot.font_size = host_effective.hot.font_size;
    }
    if !ps.hot.flags.has_text_color() && host_effective.hot.flags.has_text_color() {
        ps.hot.text_color = host_effective.hot.text_color;
        ps.hot.flags.set_has_text_color(true);
    }
    if ps.hot.flags.font_weight().is_none() {
        ps.hot.flags.set_font_weight(host_ref.font_weight());
    }
    if ps.hot.flags.font_family().is_none() {
        ps.hot.flags.set_font_family(host_ref.font_family());
    }
    if ps.hot.line_height.is_none() && ps.hot.flags.paired_line_height_idx() == 0 {
        ps.hot.line_height = host_effective.hot.line_height;
        ps.hot
            .flags
            .set_line_height_is_relative(host_effective.hot.flags.line_height_is_relative());
        ps.hot
            .flags
            .set_paired_line_height_idx(host_effective.hot.flags.paired_line_height_idx());
    }
    ps.recompute_features();
    Some(ps)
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
    color: Option<Color>,
    align: alignment::Horizontal,
}

struct PseudoTextState<P: Paragraph> {
    para: Option<P>,
}

impl<P: Paragraph> Default for PseudoTextState<P> {
    fn default() -> Self {
        Self { para: None }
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
        let lh = match self.line_height {
            Some(LineHeight::Absolute(px)) => adv_text::LineHeight::Absolute(Pixels(px)),
            Some(LineHeight::Relative(r)) => {
                adv_text::LineHeight::Absolute(Pixels((size * r).round()))
            }
            None => adv_text::LineHeight::Absolute(Pixels((size * 1.3).round())),
        };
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
        tree.state
            .downcast_mut::<PseudoTextState<Renderer::Paragraph>>()
            .para = Some(para);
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
        let Some(ref para) = st.para else { return };
        let bounds = layout.bounds();
        let anchor = bounds.anchor(para.min_bounds(), para.align_x(), para.align_y());
        let col = self.color.unwrap_or(defaults.text_color);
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
    let cfg = build_iss_box_config_and_inner(&sref, align_x, align_y, false, false);
    IssBox::new(inner, cfg)
}

const MAX_PSEUDO_SOLID_CACHE_ENTRIES: usize = 64;
const MAX_PSEUDO_SOLID_CACHE_BYTES: usize = 4 * 1024 * 1024;

#[inline]
fn f32_norm_bits(v: f32) -> u32 {
    if v == 0.0 {
        0
    } else {
        v.to_bits()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PseudoSolidCacheKey {
    w: u32,
    h: u32,
    inner_rel: [u32; 4],
    al_rel: [u32; 4],
    inner_r: [u32; 4],
    self_r: [u32; 4],
    rgb: [u8; 3],
    base_a_bits: u32,
}

struct CachedPseudoSolidEntry {
    key: PseudoSolidCacheKey,
    handle: widget_image::Handle,
    byte_size: usize,
}

struct PseudoSolidCache {
    entries: Vec<CachedPseudoSolidEntry>,
    total_bytes: usize,
}

impl PseudoSolidCache {
    const fn new() -> Self {
        Self {
            entries: Vec::new(),
            total_bytes: 0,
        }
    }

    fn get(&mut self, key: PseudoSolidCacheKey) -> Option<widget_image::Handle> {
        let pos = self.entries.iter().position(|e| e.key == key)?;
        let last = self.entries.len() - 1;
        if pos != last {
            self.entries[pos..].rotate_left(1);
        }
        Some(self.entries[last].handle.clone())
    }

    fn insert(&mut self, entry: CachedPseudoSolidEntry) {
        if entry.byte_size > MAX_PSEUDO_SOLID_CACHE_BYTES {
            return;
        }
        while !self.entries.is_empty()
            && (self.entries.len() >= MAX_PSEUDO_SOLID_CACHE_ENTRIES
                || self.total_bytes.saturating_add(entry.byte_size)
                    > MAX_PSEUDO_SOLID_CACHE_BYTES)
        {
            let evicted = self.entries.remove(0);
            self.total_bytes = self.total_bytes.saturating_sub(evicted.byte_size);
        }
        self.total_bytes = self.total_bytes.saturating_add(entry.byte_size);
        self.entries.push(entry);
    }
}

thread_local! {
    static PSEUDO_SOLID_CACHE: RefCell<PseudoSolidCache> = const { RefCell::new(PseudoSolidCache::new()) };
}

/// Rasterizes a solid-color decorative absolute `::before`/`::after` pseudo-element clipped
/// against its host's rounded inner padding-box (`overflow-hidden` + `rounded-*`).
///
/// Necessary because `iced::Renderer::fill_quad` clamps a narrow quad's corner radii to half its
/// own width (e.g., a 4px `before:w-1` accent bar inside a `rounded-lg` 7px inner corner),
/// whereas CSS `overflow: hidden` clips the strip strictly against the host's full 7px arc.
pub(crate) fn try_draw_rounded_clipped_solid_pseudo<Renderer>(
    renderer: &mut Renderer,
    ps: &IssStyle,
    al_bounds: Rectangle,
    inner_bounds: Rectangle,
    inner_r: ResolvedCorners,
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    let sref = ps.as_style_ref();
    if sref.content_str().is_some_and(|t| !t.is_empty()) {
        return false;
    }
    let Some(bg_c) = sref.bg() else {
        return false;
    };
    if sref.effective_border_widths().iter().any(|&w| w > 0.0)
        || sref.cold_bg().is_some()
        || sref.cold_effects().is_some()
        || sref.cold_filters().is_some()
        || sref.cold_transforms().is_some()
        || sref.shadow().is_some()
    {
        return false;
    }
    let Some(rect) = al_bounds.intersection(&inner_bounds) else {
        return true;
    };
    let x0 = rect.x.floor();
    let y0 = rect.y.floor();
    let x1 = (rect.x + rect.width).ceil();
    let y1 = (rect.y + rect.height).ceil();
    let w = (x1 - x0).max(0.0) as u32;
    let h = (y1 - y0).max(0.0) as u32;
    if w == 0 || h == 0 || (w as usize).saturating_mul(h as usize) > 1_048_576 {
        return false;
    }
    let opacity = sref.opacity().unwrap_or(1.0).clamp(0.0, 1.0);
    let base_a = (f32::from(bg_c.a) / 255.0) * opacity;
    if base_a <= 0.0 {
        return true;
    }
    let self_r = sref.resolve_border_radius(al_bounds.width, al_bounds.height);
    let inner_r_arr = inner_r.to_array();
    let self_r_arr = self_r.to_array();
    let cache_key = PseudoSolidCacheKey {
        w,
        h,
        inner_rel: [
            f32_norm_bits(inner_bounds.x - x0),
            f32_norm_bits(inner_bounds.y - y0),
            f32_norm_bits(inner_bounds.width),
            f32_norm_bits(inner_bounds.height),
        ],
        al_rel: [
            f32_norm_bits(al_bounds.x - x0),
            f32_norm_bits(al_bounds.y - y0),
            f32_norm_bits(al_bounds.width),
            f32_norm_bits(al_bounds.height),
        ],
        inner_r: [
            f32_norm_bits(inner_r_arr[0]),
            f32_norm_bits(inner_r_arr[1]),
            f32_norm_bits(inner_r_arr[2]),
            f32_norm_bits(inner_r_arr[3]),
        ],
        self_r: [
            f32_norm_bits(self_r_arr[0]),
            f32_norm_bits(self_r_arr[1]),
            f32_norm_bits(self_r_arr[2]),
            f32_norm_bits(self_r_arr[3]),
        ],
        rgb: [bg_c.r, bg_c.g, bg_c.b],
        base_a_bits: f32_norm_bits(base_a),
    };

    let handle = PSEUDO_SOLID_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(cached) = cache.get(cache_key) {
            return cached;
        }
        let has_self_r = !self_r.is_zero();
        let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
        for iy in 0..h {
            let py = y0 + iy as f32 + 0.5;
            let gy = py - inner_bounds.y;
            let ly = py - al_bounds.y;
            for ix in 0..w {
                let px = x0 + ix as f32 + 0.5;
                let gx = px - inner_bounds.x;
                let clip_d = crate::effects::rounded_rect_sdf(
                    gx,
                    gy,
                    inner_bounds.width,
                    inner_bounds.height,
                    inner_r,
                );
                let box_d = if has_self_r {
                    crate::effects::rounded_rect_sdf(
                        px - al_bounds.x,
                        ly,
                        al_bounds.width,
                        al_bounds.height,
                        self_r,
                    )
                } else {
                    let dx = (al_bounds.x - px).max(px - (al_bounds.x + al_bounds.width));
                    let dy = (al_bounds.y - py).max(py - (al_bounds.y + al_bounds.height));
                    dx.max(dy)
                };
                let cov = (0.5 - clip_d.max(box_d)).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let off = ((iy * w + ix) as usize) * 4;
                    rgba[off] = bg_c.r;
                    rgba[off + 1] = bg_c.g;
                    rgba[off + 2] = bg_c.b;
                    rgba[off + 3] = (base_a * cov * 255.0).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        let byte_size = rgba.len();
        let handle = widget_image::Handle::from_rgba(w, h, rgba);
        cache.insert(CachedPseudoSolidEntry {
            key: cache_key,
            handle: handle.clone(),
            byte_size,
        });
        handle
    });
    let dst = Rectangle {
        x: x0,
        y: y0,
        width: w as f32,
        height: h as f32,
    };
    renderer.draw_image(
        adv_image::Image {
            handle,
            filter_method: adv_image::FilterMethod::Nearest,
            rotation: iced::Radians(0.0),
            border_radius: iced::border::Radius::default(),
            opacity: 1.0,
            snap: true,
        },
        dst,
        dst,
    );
    true
}

