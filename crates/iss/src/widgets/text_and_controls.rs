//! Styled text, list, button, and text-input constructors plus [`InteractiveSnapshot`].

use std::cell::RefCell;

use iced::advanced::text as adv_text;
use iced::border::Border;
use iced::font::Font;
use iced::widget::{button, container, image as iced_widget_image, scrollable, text, text_input, Button, TextInput};
use iced::{alignment, Background, Color, Element, Length, Pixels, Size};

use iss_core::*;

use crate::decorators::{corners_to_radius, IssAlignSnap};
use crate::layout_m5::{is_hidden_element, IssHidden};
use crate::iss_box::{IssBox, IssDynamicBoxTag};
use crate::selector_ctx::IssNodeState;
use crate::typography::{resolve_iced_font, IssList, IssText};
use crate::{
    to_iced_color, to_iced_line_height, to_iced_shadow, IntoIss,
};
use super::container::{
    effective_padding, resolve_box_lengths, wrap_in_styled_container,
    wrap_in_styled_container_with_state,
};


/// Creates a Tailwind-styled [`IssText`] widget (takes the zero-overhead native Iced `Text`
/// fast path when no extended typography or extended selector features are active).
pub fn text_tw<'a, 's, Theme, Renderer>(
    content: impl text::IntoFragment<'a>,
    classes: impl IntoIss<'s>,
) -> IssText<'a, Theme, Renderer>
where
    Theme: text::Catalog + 'a,
    Theme::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font> + 'static,
{
    let style = classes.into_iss();
    IssText::from_style(content, &style)
}

/// Like [`text_tw`], with an explicit deterministic [`IssNodeState`].
pub fn text_tw_state<'a, 's, Theme, Renderer>(
    content: impl text::IntoFragment<'a>,
    classes: impl IntoIss<'s>,
    state: IssNodeState,
) -> IssText<'a, Theme, Renderer>
where
    Theme: text::Catalog + 'a,
    Theme::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font> + 'static,
{
    let style = classes.into_iss();
    IssText::from_style_with_state(content, &style, state)
}

/// Differential-testing helper forcing the `ExtendedText` path even for plain styles.
#[doc(hidden)]
pub fn text_tw_force_extended<'a, 's, Theme, Renderer>(
    content: impl text::IntoFragment<'a>,
    classes: impl IntoIss<'s>,
) -> IssText<'a, Theme, Renderer>
where
    Theme: text::Catalog + 'a,
    Theme::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font> + 'static,
{
    let style = classes.into_iss();
    IssText::from_style_forced_extended(content, &style)
}

/// Creates a Tailwind-styled list container (`ul` / `ol`) supporting `list-disc`, `list-decimal`,
/// `list-none`, `list-[...]`, `list-inside`, and `list-outside` markers matching Chromium.
pub fn list_tw<'a, 's, Message, Theme, Renderer>(
    items: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    let style = classes.into_iss();
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let items_vec: Vec<Element<'a, Message, Theme, Renderer>> = if !style.has_direct_child_entries() {
        items
            .into_iter()
            .filter(|c| !is_hidden_element(c))
            .collect()
    } else {
        items
            .into_iter()
            .filter(|c| !is_hidden_element(c))
            .map(|c| {
                if c.as_widget().tag()
                    != iced::advanced::widget::tree::Tag::of::<IssDynamicBoxTag>()
                {
                    IssBox::direct_child_host(c).into()
                } else {
                    c
                }
            })
            .collect()
    };
    let mut list_type = style.list_style_type().unwrap_or(ListStyleType::Disc);
    let mut custom_marker = style.list_style_type_custom().unwrap_or("").to_owned();
    let position = style
        .list_style_position()
        .unwrap_or(ListStylePosition::Outside);
    let font = resolve_iced_font(&style).unwrap_or(Font::DEFAULT);
    let font_size = style.font_size().unwrap_or(14.0);
    let line_height = match style.resolved_line_height() {
        Some(LineHeight::Absolute(px)) => px,
        Some(LineHeight::Relative(r)) => (font_size * r).round(),
        None => (font_size * 1.4).round(),
    };
    let mut marker_color = style.resolved_text_color(None).map(to_iced_color);
    let mut marker_font = font;
    let mut marker_font_size = font_size;
    if style.has_pseudo_element(PseudoElement::Marker) {
        if let Some(ms) = style.resolve_pseudo_style(PseudoElement::Marker, &SelectorEvalContext::new()) {
            let msr = ms.as_style_ref();
            if let Some(mc) = msr.resolved_text_color(None) {
                marker_color = Some(to_iced_color(mc));
            }
            if let Some(mf) = resolve_iced_font(&msr) {
                marker_font = mf;
            }
            if let Some(msz) = msr.font_size() {
                marker_font_size = msz;
            }
            if msr.content_value() == Some(ContentValue::Text) {
                if let Some(cs) = msr.content_str() {
                    list_type = ListStyleType::Custom;
                    custom_marker = cs.to_owned();
                }
            }
        }
    }
    let gap_y = style.gap_y().unwrap_or(0.0) + style.space_y().unwrap_or(0.0);
    let (box_w, box_h, _) = resolve_box_lengths(&style);
    let inner_w = if !matches!(box_w, Length::Shrink) {
        Length::Fill
    } else {
        Length::Shrink
    };
    let inner_h = if !matches!(box_h, Length::Shrink) {
        Length::Fill
    } else {
        Length::Shrink
    };
    let list_image_url = match style.list_style_image() {
        Some(iss_core::ListStyleImage::Custom) => style
            .list_style_image_custom()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned),
        _ => None,
    };
    let list = IssList::new(
        items_vec,
        list_type,
        custom_marker,
        list_image_url,
        position,
        marker_font,
        marker_font_size,
        line_height,
        marker_color,
        gap_y,
        inner_w,
        inner_h,
    );
    wrap_in_styled_container_with_state(
        list.into(),
        &style,
        None,
        None,
        false,
        false,
        IssNodeState::NONE,
        true,
    )
}

/// Creates a Tailwind-styled list item (`li`) for use inside [`list_tw`].
pub fn list_item_tw<'a, 's, Message, Theme, Renderer>(
    content: impl text::IntoFragment<'a>,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + text::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    <Theme as text::Catalog>::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    let style = classes.into_iss();
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let txt: Element<'a, Message, Theme, Renderer> =
        IssText::from_style_list_item(content, &style).into();
    let needs_box = style.has_padding()
        || style.has_margin()
        || style.bg().is_some()
        || style.has_border()
        || style.has_border_radius();
    if needs_box {
        wrap_in_styled_container(txt, &style, None, None, false, false)
    } else {
        txt
    }
}

/// Compact `'static` `Copy` interactive snapshot captured by `button_tw` and `input_tw` closures.
#[derive(Clone, Copy)]
pub(crate) struct InteractiveSnapshot {
    bg: Option<IssColor>,
    text_color: Option<IssColor>,
    border_color: Option<IssColor>,
    base_bw: f32,
    border_radius: Option<[f32; 4]>,
    shadow: Option<ShadowPreset>,
    opacity: Option<f32>,
    caret_selection: Color,
    placeholder_color: Option<IssColor>,
    selection_bg: Option<IssColor>,
    is_appearance_none: bool,
    hover: StateStyle,
    active: StateStyle,
    focus: StateStyle,
    disabled: StateStyle,
}

impl InteractiveSnapshot {
    #[inline]
    pub(crate) fn from_style(style: &StyleRef<'_>) -> Self {
        Self::from_style_with_ctx(style, &SelectorEvalContext::new())
    }

    pub(crate) fn from_style_with_ctx(style: &StyleRef<'_>, ctx: &SelectorEvalContext) -> Self {
        let base_bw = style.uniform_border_width().unwrap_or_else(|| {
            let [t, r, b, l] = style.resolved_border_widths();
            t.max(r).max(b).max(l)
        });
        let has_variants = !style.variants().is_empty();
        let (hover, active, focus, disabled) = if has_variants {
            (
                style.hover_state(),
                style.active_state(),
                style.focus_state().merge(&style.focus_visible_state()),
                style.disabled_state(),
            )
        } else {
            (
                StateStyle::EMPTY,
                StateStyle::EMPTY,
                StateStyle::EMPTY,
                StateStyle::EMPTY,
            )
        };
        let placeholder_color = if style.has_pseudo_element(PseudoElement::Placeholder) {
            style
                .resolve_pseudo_style(PseudoElement::Placeholder, ctx)
                .and_then(|ps| {
                    let sr = ps.as_style_ref();
                    let col = sr.resolved_text_color(None)?;
                    Some(match sr.opacity() {
                        Some(op) => col.with_opacity(op),
                        None => col,
                    })
                })
        } else {
            None
        };
        let selection_bg = if style.user_select() == Some(UserSelect::None) {
            Some(IssColor::TRANSPARENT)
        } else if style.has_pseudo_element(PseudoElement::Selection) {
            style
                .resolve_pseudo_style(PseudoElement::Selection, ctx)
                .and_then(|ss| ss.as_style_ref().resolved_bg(None))
        } else {
            None
        };
        Self {
            bg: style.bg(),
            text_color: style.text_color(),
            border_color: style.border_color(),
            base_bw,
            border_radius: style.border_radius(),
            shadow: style.shadow(),
            opacity: style.opacity(),
            caret_selection: crate::interactivity::resolve_caret_selection_tint(style),
            placeholder_color,
            selection_bg,
            is_appearance_none: style.appearance() == Some(Appearance::None),
            hover,
            active,
            focus,
            disabled,
        }
    }

    fn resolved_bg(&self, st: Option<&StateStyle>) -> Option<IssColor> {
        let base = st.and_then(|s| s.bg).or(self.bg)?;
        let op = st.and_then(|s| s.opacity).or(self.opacity);
        Some(match op {
            Some(o) => base.with_opacity(o),
            None => base,
        })
    }

    fn resolved_text_color(&self, st: Option<&StateStyle>) -> Option<IssColor> {
        let base = st.and_then(|s| s.text_color).or(self.text_color)?;
        let op = st.and_then(|s| s.opacity).or(self.opacity);
        Some(match op {
            Some(o) => base.with_opacity(o),
            None => base,
        })
    }

    fn resolved_border_color(&self, st: Option<&StateStyle>) -> Option<IssColor> {
        let base = st.and_then(|s| s.border_color).or(self.border_color)?;
        let op = st.and_then(|s| s.opacity).or(self.opacity);
        Some(match op {
            Some(o) => base.with_opacity(o),
            None => base,
        })
    }

    pub(crate) fn button_style(&self, status: button::Status) -> button::Style {
        let active_overlay = self.hover.merge(&self.active);
        let state_opt: Option<&StateStyle> = match status {
            button::Status::Active => None,
            button::Status::Hovered => Some(&self.hover),
            button::Status::Pressed => Some(&active_overlay),
            button::Status::Disabled => Some(&self.disabled),
        };
        let opacity = state_opt.and_then(|s| s.opacity).or(self.opacity);
        let background = self
            .resolved_bg(state_opt)
            .map(|c| Background::Color(to_iced_color(c)));

        let text_color = self
            .resolved_text_color(state_opt)
            .map(to_iced_color)
            .unwrap_or_else(|| {
                let mut c = Color::WHITE;
                if let Some(op) = opacity {
                    c.a *= op.clamp(0.0, 1.0);
                }
                c
            });

        let bw = state_opt
            .map_or(self.base_bw, |s| s.resolve_uniform_border_width(self.base_bw));
        let border_color = if bw > 0.0 {
            let c = self.resolved_border_color(state_opt).unwrap_or_else(|| {
                match opacity {
                    Some(op) => DEFAULT_BORDER_COLOR.with_opacity(op),
                    None => DEFAULT_BORDER_COLOR,
                }
            });
            to_iced_color(c)
        } else {
            Color::TRANSPARENT
        };

        let base_r = self.border_radius.unwrap_or([0.0; 4]);
        let mut radius = state_opt.map_or(base_r, |s| s.resolve_border_radius(base_r));
        if let Some(clamped) = crate::decorators::current_child_clamp_radius() {
            for i in 0..4 {
                radius[i] = radius[i].max(clamped[i]);
            }
        }

        let shadow = state_opt
            .and_then(|s| s.shadow)
            .or(self.shadow)
            .map(|sh| to_iced_shadow(sh, opacity))
            .unwrap_or_default();

        button::Style {
            background,
            text_color,
            border: Border {
                color: border_color,
                width: bw,
                radius: corners_to_radius(radius),
            },
            shadow,
            snap: false,
        }
    }

    pub(crate) fn input_style(&self, status: text_input::Status) -> text_input::Style {
        let state_opt: Option<&StateStyle> = match status {
            text_input::Status::Active => None,
            text_input::Status::Hovered => Some(&self.hover),
            text_input::Status::Focused { .. } => Some(&self.focus),
            text_input::Status::Disabled => Some(&self.disabled),
        };
        let opacity = state_opt.and_then(|s| s.opacity).or(self.opacity);
        let background = self
            .resolved_bg(state_opt)
            .map(|c| Background::Color(to_iced_color(c)))
            .unwrap_or(Background::Color(Color::TRANSPARENT));

        let value = self
            .resolved_text_color(state_opt)
            .map(to_iced_color)
            .unwrap_or_else(|| {
                let mut c = Color::WHITE;
                if let Some(op) = opacity {
                    c.a *= op.clamp(0.0, 1.0);
                }
                c
            });

        let placeholder = match self.placeholder_color {
            Some(c) => {
                let mut col = to_iced_color(c);
                if let Some(op) = opacity {
                    col.a *= op.clamp(0.0, 1.0);
                }
                col
            }
            None => Color {
                a: value.a * 0.5,
                ..value
            },
        };

        let bw = state_opt
            .map_or(self.base_bw, |s| s.resolve_uniform_border_width(self.base_bw));
        let mut border_color = if bw > 0.0 {
            let c = self.resolved_border_color(state_opt).unwrap_or_else(|| {
                match opacity {
                    Some(op) => DEFAULT_BORDER_COLOR.with_opacity(op),
                    None => DEFAULT_BORDER_COLOR,
                }
            });
            to_iced_color(c)
        } else {
            Color::TRANSPARENT
        };

        let base_r = self.border_radius.unwrap_or([0.0; 4]);
        let mut radius = state_opt.map_or(base_r, |s| s.resolve_border_radius(base_r));
        if let Some(clamped) = crate::decorators::current_child_clamp_radius() {
            for i in 0..4 {
                radius[i] = radius[i].max(clamped[i]);
            }
        }

        let selection = match self.selection_bg {
            Some(c) => to_iced_color(c),
            None => match state_opt.and_then(|s| s.caret_color) {
                Some(CaretColor::Color(c)) => {
                    let mut col = to_iced_color(c);
                    col.a = (col.a * 0.35).clamp(0.15, 0.65);
                    col
                }
                _ => self.caret_selection,
            },
        };
        if self.is_appearance_none && bw == 0.0 {
            border_color = Color::TRANSPARENT;
        }

        text_input::Style {
            background,
            border: Border {
                color: border_color,
                width: bw,
                radius: corners_to_radius(radius),
            },
            icon: placeholder,
            placeholder,
            value,
            selection,
        }
    }
}

/// Creates a Tailwind-styled [`Button`] with full `hover:*`, `active:*`, and `disabled:*` states.
pub fn button_tw<'a, 's, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> Button<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: button::Catalog + 'a,
    Theme::Class<'a>: From<button::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::Renderer + 'a,
{
    button_tw_state(content, classes, IssNodeState::NONE)
}

/// Like [`button_tw`], with an explicit [`IssNodeState`] (`data-*`, `aria-*`, `invalid`,
/// `disabled`, `loading`, etc.) merged into live button status evaluation.
pub fn button_tw_state<'a, 's, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
    state: IssNodeState,
) -> Button<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: button::Catalog + 'a,
    Theme::Class<'a>: From<button::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::Renderer + 'a,
{
    let style = classes.into_iss();
    let (width, height, _) = resolve_box_lengths(&style);
    let (align_x, align_y) = super::container::resolve_box_alignment(&style, true);
    let inner: Element<'a, Message, Theme, Renderer> = if align_x.is_some() || align_y.is_some() {
        IssAlignSnap::new(
            content.into(),
            align_x,
            align_y,
            !matches!(width, Length::Shrink),
            !matches!(height, Length::Shrink),
        )
        .into()
    } else {
        content.into()
    };

    if style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || !state.is_empty()
    {
        let owned = style.clone().into_owned();
        let closure_state = state;
        Button::new(inner)
            .padding(effective_padding(&style))
            .width(width)
            .height(height)
            .style(move |_theme: &Theme, status| {
                let mut self_f = closure_state.flags();
                match status {
                    button::Status::Hovered => {
                        self_f = self_f
                            .union(NodeStateFlags::HOVER)
                            .union(NodeStateFlags::ENABLED);
                    }
                    button::Status::Pressed => {
                        self_f = self_f
                            .union(NodeStateFlags::HOVER)
                            .union(NodeStateFlags::ACTIVE)
                            .union(NodeStateFlags::ENABLED);
                    }
                    button::Status::Disabled => {
                        self_f = self_f.union(NodeStateFlags::DISABLED);
                    }
                    button::Status::Active => {
                        if !self_f.contains(NodeStateFlags::DISABLED) {
                            self_f = self_f.union(NodeStateFlags::ENABLED);
                        }
                    }
                }
                let (ctx, desc_ops, direct_ops) =
                    crate::selector_ctx::snapshot_current_selector_env_with_theme(
                        self_f,
                        closure_state.attrs(),
                        NodeStateFlags::NONE,
                        &[],
                        false,
                        closure_state.theme_scope_raw(),
                    );
                let eff = crate::selector_ctx::resolve_cascaded_style(
                    &owned,
                    &ctx,
                    &desc_ops,
                    &direct_ops,
                );
                InteractiveSnapshot::from_style_with_ctx(&eff.as_style_ref(), &ctx)
                    .button_style(status)
            })
    } else {
        let snap = InteractiveSnapshot::from_style(&style);
        Button::new(inner)
            .padding(effective_padding(&style))
            .width(width)
            .height(height)
            .style(move |_theme: &Theme, status| snap.button_style(status))
    }
}

type FieldWidthCacheKey = (&'static str, Font, u32, u8, u32, String);

thread_local! {
    static FIELD_CONTENT_WIDTH_CACHE: RefCell<Vec<(FieldWidthCacheKey, f32)>> =
        const { RefCell::new(Vec::new()) };
}

/// Measures the exact rendered pixel width of `text` using the active renderer's
/// `Paragraph` (`cosmic-text` / `Shaping::Advanced`, matching `iced::widget::TextInput::layout`),
/// including trailing spaces via `grapheme_position(0, usize::MAX)`.
///
/// Falls back to a proportional per-character estimate only if the renderer's `Paragraph`
/// implementation is a headless/mock stub returning `0.0` for non-empty text.
fn measure_text_advance<P: adv_text::Paragraph<Font = Font>>(
    text: &str,
    font: Font,
    font_sz: f32,
    line_height: adv_text::LineHeight,
) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let p_name = core::any::type_name::<P>();
    let sz_bits = font_sz.to_bits();
    let (lh_tag, lh_bits) = match line_height {
        adv_text::LineHeight::Relative(r) => (0u8, r.to_bits()),
        adv_text::LineHeight::Absolute(Pixels(px)) => (1u8, px.to_bits()),
    };

    if let Some(cached) = FIELD_CONTENT_WIDTH_CACHE.with(|c| {
        let entries = c.borrow();
        entries.iter().rev().find_map(|(k, w)| {
            if k.0 == p_name
                && k.1 == font
                && k.2 == sz_bits
                && k.3 == lh_tag
                && k.4 == lh_bits
                && k.5 == text
            {
                Some(*w)
            } else {
                None
            }
        })
    }) {
        return cached;
    }

    let p = P::with_text(adv_text::Text {
        content: text,
        bounds: Size::new(f32::INFINITY, f32::INFINITY),
        size: Pixels(font_sz),
        line_height,
        font,
        align_x: adv_text::Alignment::Default,
        align_y: alignment::Vertical::Center,
        shaping: adv_text::Shaping::Advanced,
        wrapping: adv_text::Wrapping::None,
    });
    let end_x = p.grapheme_position(0, usize::MAX).map_or(0.0, |pt| pt.x);
    let mut measured = p.min_width().max(end_x);

    // Mock/headless `Paragraph` implementations without a font backend return 0.0 for non-empty
    // strings; fall back to a proportional estimate only in that case.
    if measured <= 0.0 {
        for ch in text.chars() {
            let factor = match ch {
                ' ' => 0.28,
                'i' | 'l' | 'I' | 'j' | '!' | '.' | ',' | ':' | ';' | '|' | '\'' | '`' => 0.28,
                'f' | 'r' | 't' | '(' | ')' | '[' | ']' | '/' | '\\' | '-' => 0.36,
                'm' | 'w' | 'M' | 'W' | '@' | '%' => 0.80,
                c if c.is_ascii_uppercase() => 0.62,
                c if !c.is_ascii() => 0.95,
                _ => 0.50,
            };
            measured += font_sz * factor;
        }
    }

    FIELD_CONTENT_WIDTH_CACHE.with(|c| {
        let mut entries = c.borrow_mut();
        if entries.len() >= 128 {
            entries.remove(0);
        }
        entries.push((
            (p_name, font, sz_bits, lh_tag, lh_bits, text.to_owned()),
            measured,
        ));
    });

    measured
}

/// Resolves the exact [`Font`] applied to a styled [`TextInput`].
fn resolve_input_font(style: &StyleRef<'_>, use_placeholder_font: bool) -> Option<Font> {
    if use_placeholder_font && style.has_pseudo_element(PseudoElement::Placeholder) {
        let mut pctx = SelectorEvalContext::new();
        pctx.is_dark = crate::theme_scope::current_theme_scope();
        if let Some(ps) = style.resolve_pseudo_style(PseudoElement::Placeholder, &pctx) {
            if let Some(pfont) = resolve_iced_font(&ps.as_style_ref()) {
                return Some(pfont);
            }
        }
    }
    resolve_iced_font(style)
}

/// Computes content-fitted pixel width for `field-sizing-content` (`#166`) from the actual
/// rendered glyph advance of the active `value` / `placeholder` string, horizontal padding,
/// border width, and caret allowance, clamped strictly to `min-w-*` and `max-w-*`.
pub(crate) fn measure_field_content_width<P: adv_text::Paragraph<Font = Font>>(
    text: &str,
    style: &StyleRef<'_>,
    pad: iced::Padding,
    font: Font,
    line_height: adv_text::LineHeight,
) -> f32 {
    let font_sz = style.font_size().unwrap_or(16.0).max(8.0);
    let tracking = match style.letter_spacing() {
        Some(LetterSpacing::Px(px)) => px,
        Some(LetterSpacing::Em(em)) => em * font_sz,
        None => 0.0,
    };
    let mut text_w = measure_text_advance::<P>(text, font, font_sz, line_height);
    if tracking.abs() >= 1e-4 {
        let count = text.chars().count();
        if count > 1 {
            text_w = (text_w + tracking * ((count - 1) as f32)).max(0.0);
        }
    }

    // `pad` comes from `effective_padding(style)` which already includes `effective_border_widths`
    // (`pad.left = pl + bl`, `pad.right = pr + br`). `iced::widget::TextInput` shrinks outer width
    // by `pad.left + pad.right` and scrolls left whenever `caret_x + 5.0 > text_bounds.width`.
    // Adding an exact `5.0`px caret allowance keeps `scroll_offset == 0.0` with zero trailing gap.
    let chrome = pad.left + pad.right;
    let caret_allowance = 5.0_f32;
    let min_floor = (font_sz * 0.6 + chrome + caret_allowance).max(24.0);
    let mut w = (text_w + chrome + caret_allowance).max(min_floor);

    let zero_ch_px = || -> f32 {
        let zw = measure_text_advance::<P>("0", font, font_sz, line_height);
        if zw > 0.0 { zw } else { font_sz * 0.56 }
    };

    if let Some(min_len) = style.effective_min_width() {
        let min_px = match min_len {
            IssLength::Px(px) => Some(px),
            IssLength::Ch(c) => Some(c * zero_ch_px() + chrome),
            _ => None,
        };
        if let Some(m) = min_px {
            w = w.max(m);
        }
    }
    if let Some(max_len) = style.effective_max_width() {
        let max_px = match max_len {
            IssLength::Px(px) => Some(px),
            IssLength::Ch(c) => Some(c * zero_ch_px() + chrome),
            _ => None,
        };
        if let Some(m) = max_px {
            w = w.min(m);
        }
    }
    w.ceil()
}

/// Shared text-input styling helper used by both [`input_tw`] and `TextInput::tw(...)`.
pub(crate) fn apply_input_style<'a, Message, Theme, Renderer>(
    input: TextInput<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: &IssNodeState,
    use_placeholder_font: bool,
    content_text: Option<&str>,
) -> TextInput<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: text_input::Catalog + 'a,
    Theme::Class<'a>: From<text_input::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font> + 'a,
{
    let (mut width, _, _) = resolve_box_lengths(style);
    let mut pad = effective_padding(style);
    let resolved_font = resolve_input_font(style, use_placeholder_font);
    let resolved_lh = style.resolved_line_height().map(to_iced_line_height);
    if style.effective_width().is_none() && style.field_sizing() == Some(FieldSizing::Content) {
        width = match content_text {
            Some(txt) => Length::Fixed(measure_field_content_width::<Renderer::Paragraph>(
                txt,
                style,
                pad,
                resolved_font.unwrap_or(Font::DEFAULT),
                resolved_lh.unwrap_or_default(),
            )),
            None => Length::Shrink,
        };
    }
    if let Some(IssLength::Px(target_h)) = style.effective_height() {
        let font_sz = style.font_size().unwrap_or(16.0);
        let line_h = match style.resolved_line_height() {
            Some(LineHeight::Absolute(px)) => px,
            Some(LineHeight::Relative(r)) => font_sz * r,
            None => font_sz * 1.3,
        };
        let target_v = (target_h - line_h).max(0.0);
        if style.pad_top().is_none() && style.pad_bottom().is_none() {
            pad.top = target_v * 0.5;
            pad.bottom = target_v * 0.5;
        } else {
            let cur_v = pad.top + pad.bottom;
            if (cur_v - target_v).abs() > 1e-3 {
                if (pad.top - pad.bottom).abs() < 1e-3 {
                    pad.top = target_v * 0.5;
                    pad.bottom = target_v * 0.5;
                } else if cur_v > target_v && cur_v > 0.0 {
                    let scale = target_v / cur_v;
                    pad.top *= scale;
                    pad.bottom *= scale;
                } else {
                    let rem = (target_v - cur_v) * 0.5;
                    pad.top += rem;
                    pad.bottom += rem;
                }
            }
        }
    }

    let mut styled = if style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || !state.is_empty()
    {
        let owned = style.clone().into_owned();
        let closure_state = state.clone();
        input.width(width).padding(pad).style(move |_theme: &Theme, status| {
            let mut self_f = closure_state.flags();
            match status {
                text_input::Status::Hovered => {
                    self_f = self_f
                        .union(NodeStateFlags::HOVER)
                        .union(NodeStateFlags::ENABLED);
                }
                text_input::Status::Focused { is_hovered } => {
                    self_f = self_f
                        .union(NodeStateFlags::FOCUS)
                        .union(NodeStateFlags::ENABLED);
                    if is_hovered {
                        self_f = self_f.union(NodeStateFlags::HOVER);
                    }
                }
                text_input::Status::Disabled => self_f = self_f.union(NodeStateFlags::DISABLED),
                text_input::Status::Active => {
                    if !self_f.contains(NodeStateFlags::DISABLED) {
                        self_f = self_f.union(NodeStateFlags::ENABLED);
                    }
                }
            }
            let (ctx, desc_ops, direct_ops) =
                crate::selector_ctx::snapshot_current_selector_env_with_theme(
                    self_f,
                    closure_state.attrs(),
                    NodeStateFlags::NONE,
                    &[],
                    false,
                    closure_state.theme_scope_raw(),
                );
            let eff =
                crate::selector_ctx::resolve_cascaded_style(&owned, &ctx, &desc_ops, &direct_ops);
            InteractiveSnapshot::from_style_with_ctx(&eff.as_style_ref(), &ctx).input_style(status)
        })
    } else {
        let snap = InteractiveSnapshot::from_style(style);
        input
            .width(width)
            .padding(pad)
            .style(move |_theme: &Theme, status| snap.input_style(status))
    };

    if let Some(sz) = style.font_size() {
        styled = styled.size(sz);
    }
    if let Some(lh) = resolved_lh {
        styled = styled.line_height(lh);
    }
    if let Some(font) = resolved_font {
        styled = styled.font(font);
    }
    if let Some(align) = style.text_align() {
        styled = styled.align_x(crate::typography::resolve_horizontal_align(Some(align)));
    }

    styled
}

/// Creates a Tailwind-styled [`TextInput`] with full `hover:*`, `focus:*`, and `disabled:*` states.
pub fn input_tw<'a, 's, Message, Theme, Renderer>(
    placeholder: &str,
    value: &str,
    classes: impl IntoIss<'s>,
) -> TextInput<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: text_input::Catalog + 'a,
    Theme::Class<'a>: From<text_input::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font> + 'a,
{
    input_tw_state(placeholder, value, classes, IssNodeState::NONE)
}

/// Like [`input_tw`], with an explicit [`IssNodeState`] (`invalid`, `required`, `read_only`,
/// `aria-invalid`, `data-*`, etc.) forwarded into live text-input style evaluation.
pub fn input_tw_state<'a, 's, Message, Theme, Renderer>(
    placeholder: &str,
    value: &str,
    classes: impl IntoIss<'s>,
    state: IssNodeState,
) -> TextInput<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: text_input::Catalog + 'a,
    Theme::Class<'a>: From<text_input::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font> + 'a,
{
    let style = classes.into_iss();
    let displayed = if value.is_empty() { placeholder } else { value };
    apply_input_style(
        TextInput::new(placeholder, value),
        &style,
        &state,
        value.is_empty(),
        Some(displayed),
    )
}
