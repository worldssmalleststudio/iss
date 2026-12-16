//! Styled text, list, button, and text-input constructors plus [`InteractiveSnapshot`].


use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::text as adv_text;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::border::Border;
use iced::font::Font;
use iced::widget::{button, container, image as iced_widget_image, scrollable, text, text_input, Button, TextInput};
use iced::{alignment, mouse, Background, Color, Element, Event, Length, Padding, Pixels, Point, Rectangle, Size, Vector};

use iss_core::*;

use crate::decorators::{corners_to_radius, IssAlignSnap};
use crate::layout_m5::{is_hidden_element, IssHidden};
use crate::iss_box::{IssBox, IssDynamicBoxTag};
use crate::selector_ctx::IssNodeState;
use crate::typography::{
    resolve_iced_font, FontOverride, IssList, IssListItem, IssText, ListItemOverride,
};
use crate::{
    to_iced_color, to_iced_shadow, IntoIss,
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
    if style.is_statically_hidden() {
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
    let computed = style.compute_default();
    let mut counter_style = if style.prop_mask().contains(iss_core::schema::PropId::ListStyleType) {
        CounterStyle::from_resolved(&computed.text.env.list_style_type)
    } else {
        CounterStyle::Disc
    };
    let position = style
        .list_style_position()
        .unwrap_or(ListStylePosition::Outside);
    let font = resolve_iced_font(&style).unwrap_or(Font::DEFAULT);
    let font_size = style.font_size().unwrap_or(14.0);
    let line_height =
        crate::typography::shaper::resolve_line_height_px(style.resolved_line_height(), font_size);
    let list_scope = crate::frame_context::ListScope {
        font_override: FontOverride::from_style(&style),
        font_size: style.font_size(),
        line_height: style.resolved_line_height(),
        text_color: style.resolved_text_color(None).map(to_iced_color),
    };
    let mut marker_color = style.resolved_text_color(None).map(to_iced_color);
    let mut marker_font = font;
    let mut marker_font_size = font_size;
    if style.has_pseudo_element(PseudoElement::Marker) {
        let (mctx, _, _) = crate::selector_ctx::snapshot_current_selector_env_with_theme(
            NodeStateFlags::NONE,
            &[],
            NodeStateFlags::NONE,
            &[],
            false,
            0,
        );
        let vp_w = mctx.viewport_width.unwrap_or(1280.0);
        let vp_h = mctx.viewport_height.unwrap_or(720.0);
        let resolved = crate::theme_scope::with_active_theme_and_tokens(vp_w, vp_h, |tokens, themes| {
            let mut eval_ctx =
                iss_core::EvalCtx::from_selector_ctx(&mctx).with_pseudo(PseudoElement::Marker);
            if !themes.is_empty() {
                eval_ctx.themes = themes;
            }
            if let Some(t) = tokens {
                eval_ctx = eval_ctx.with_token_table(t);
            }
            iss_core::evaluate_pseudo(&style, &eval_ctx)
        });
        if let Some(ms) = resolved {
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
            if msr.content_value() == Some(ContentValue::Text)
                && let Some(cs) = msr.content_str()
            {
                counter_style = CounterStyle::CustomString(iss_core::storage::CowStr::from_owned(
                    cs.to_owned(),
                ));
            }
        }
    }
    let gap_y = style.gap_y().unwrap_or(0.0) + style.space_y().unwrap_or(0.0);
    let (box_w, box_h, _) = resolve_box_lengths(&style);
    let inner_w = if matches!(style.effective_width(), None | Some(IssLength::Auto))
        || !matches!(box_w, Length::Shrink)
    {
        Length::Fill
    } else {
        Length::Shrink
    };
    let inner_h = if !matches!(box_h, Length::Shrink) {
        Length::Fill
    } else {
        Length::Shrink
    };
    let list_image_source = if style.prop_mask().contains(iss_core::schema::PropId::ListStyleImage) {
        computed.text.env.list_style_image.clone()
    } else {
        None
    };
    let marker_style_src = if style.has_pseudo_element(PseudoElement::Marker)
        && (style.has_unresolved_dark()
            || style.has_theme_tokens()
            || style.has_selector_features()
            || (style.features().contains(FeatureFlags::HAS_LOGICAL_PROPS) && !style.rtl_flipped()))
    {
        Some(Box::new(style.clone().into_owned()))
    } else {
        None
    };
    let list = IssList::new(
        items_vec,
        counter_style,
        list_image_source,
        position,
        marker_font,
        marker_font_size,
        line_height,
        marker_color,
        marker_style_src,
        list_scope,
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
    if style.is_statically_hidden() {
        return IssHidden::new().into();
    }
    let needs_box = style.has_padding()
        || style.has_margin()
        || style.bg().is_some()
        || style.bg_color_keyword().is_some()
        || style.has_border()
        || style.has_border_radius()
        || style.is_sr_only()
        || style.has_state_variants()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || style.has_selector_features()
        || style.has_conditional_decls()
        || style.shadow().is_some()
        || style.opacity().is_some()
        || style.ring_width().is_some()
        || style.inset_ring_width().is_some()
        || style.outline_width().is_some()
        || style.outline_style().is_some()
        || style.features().contains(FeatureFlags::HAS_TRANSFORMS)
        || style.features().contains(FeatureFlags::HAS_FILTERS)
        || style.features().contains(FeatureFlags::HAS_EFFECTS)
        || style.features().contains(FeatureFlags::HAS_BG_EFFECTS)
        || style.features().contains(FeatureFlags::HAS_INTERACTIVITY);

    let mut ov = ListItemOverride {
        counter_style: style
            .prop_mask()
            .contains(iss_core::schema::PropId::ListStyleType)
            .then(|| CounterStyle::from_resolved(&style.compute_default().text.env.list_style_type)),
        list_position: style.list_style_position(),
        has_explicit_width: style.has_authored_base_width(),
        content_insets: if needs_box {
            let p = style.resolved_padding();
            let b = style.effective_border_widths();
            [p[0] + b[0], p[1] + b[1], p[2] + b[2], p[3] + b[3]]
        } else {
            [0.0; 4]
        },
        ..ListItemOverride::default()
    };
    if style.has_pseudo_element(PseudoElement::Marker) {
        let (mctx, _, _) = crate::selector_ctx::snapshot_current_selector_env_with_theme(
            NodeStateFlags::NONE,
            &[],
            NodeStateFlags::NONE,
            &[],
            false,
            0,
        );
        let vp_w = mctx.viewport_width.unwrap_or(1280.0);
        let vp_h = mctx.viewport_height.unwrap_or(720.0);
        let resolved = crate::theme_scope::with_active_theme_and_tokens(vp_w, vp_h, |tokens, themes| {
            let mut eval_ctx =
                iss_core::EvalCtx::from_selector_ctx(&mctx).with_pseudo(PseudoElement::Marker);
            if !themes.is_empty() {
                eval_ctx.themes = themes;
            }
            if let Some(t) = tokens {
                eval_ctx = eval_ctx.with_token_table(t);
            }
            iss_core::evaluate_pseudo(&style, &eval_ctx)
        });
        if let Some(ms) = resolved {
            let msr = ms.as_style_ref();
            if let Some(mc) = msr.resolved_text_color(None) {
                ov.marker_color = Some(to_iced_color(mc));
            }
            if let Some(mf) = resolve_iced_font(&msr) {
                ov.marker_font = Some(mf);
            }
            if let Some(msz) = msr.font_size() {
                ov.marker_font_size = Some(msz);
            }
            if msr.content_value() == Some(ContentValue::Text)
                && let Some(cs) = msr.content_str()
            {
                ov.marker_content = Some(cs.to_owned());
            }
        }
    }

    let txt: Element<'a, Message, Theme, Renderer> =
        IssText::from_style_list_item(content, &style, !needs_box).into();
    let elem = if needs_box {
        wrap_in_styled_container(txt, &style, None, None, false, false)
    } else {
        txt
    };
    IssListItem::new(elem, ov).into()
}

/// Lightweight evaluated painting snapshot for native Iced controls (`Button`, `TextInput`, `Checkbox`),
/// extracted directly from `iss_core::evaluate_ref(style, &EvalCtx)` so every interactive state
/// honors combined variants (`hover:active:*`, `hover:focus:*`, `dark:hover:*`), RTL logical
/// properties (`hover:border-s-4`), `!important`, and exact Tailwind CSS v4 LVFHA ordering.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ControlVisuals {
    pub(crate) bg: Option<IssColor>,
    pub(crate) bg_is_current: bool,
    pub(crate) text_color: Option<IssColor>,
    pub(crate) border_color: Option<IssColor>,
    pub(crate) border_is_current: bool,
    pub(crate) border_width: f32,
    pub(crate) border_widths: [f32; 4],
    pub(crate) has_border_width: bool,
    pub(crate) border_radius: iss_core::ResolvedCorners,
    pub(crate) has_border_radius: bool,
    pub(crate) shadow: Option<ShadowPreset>,
    pub(crate) opacity: Option<f32>,
    pub(crate) caret_color: Option<CaretColor>,
    pub(crate) accent_color: Option<AccentColor>,
}

impl ControlVisuals {
    #[inline]
    pub(crate) fn from_style(style: &StyleRef<'_>) -> Self {
        let border_widths = style.effective_border_widths();
        let border_width = border_widths[0]
            .max(border_widths[1])
            .max(border_widths[2])
            .max(border_widths[3]);
        let authored_r = style.authored_border_radius();
        let border_radius = if authored_r.has_percent() {
            match (style.effective_width(), style.effective_height()) {
                (Some(IssLength::Px(w)), Some(IssLength::Px(h))) => authored_r.resolve(w, h),
                _ => authored_r.resolve_px_only(),
            }
        } else {
            authored_r.resolve_px_only()
        };
        Self {
            bg: style.bg(),
            bg_is_current: style.bg_color_keyword().is_some(),
            text_color: style.text_color(),
            border_color: style.border_color(),
            border_is_current: style.border_color_keyword().is_some(),
            border_width,
            border_widths,
            has_border_width: style.has_any_border_width_set(),
            border_radius,
            has_border_radius: style.has_border_radius(),
            shadow: style.shadow(),
            opacity: style.opacity(),
            caret_color: style.caret_color(),
            accent_color: style.accent_color(),
        }
    }

    #[inline]
    pub(crate) fn eval_for_states(
        style: &StyleRef<'_>,
        ctx: &SelectorEvalContext,
        extra_states: NodeStateFlags,
    ) -> Self {
        let combined = ctx.self_states.union(extra_states);
        if style.has_selector_features() {
            let mut sctx = ctx.clone();
            sctx.self_states = combined;
            let eval_ctx = iss_core::EvalCtx::from_selector_ctx(&sctx);
            let resolved = iss_core::style::evaluate(style, &eval_ctx);
            Self::from_style(&resolved.as_style_ref())
        } else {
            let mut eval_ctx = iss_core::EvalCtx::from_selector_ctx(ctx);
            eval_ctx.active_states = combined.to_variant_key();
            let resolved = iss_core::style::evaluate(style, &eval_ctx);
            Self::from_style(&resolved.as_style_ref())
        }
    }

    #[inline]
    fn resolved_bg(&self, fallback_text: Color) -> Option<Color> {
        let op = self.opacity;
        let apply_iss = |c: IssColor| {
            to_iced_color(match op {
                Some(o) => c.with_opacity(o),
                None => c,
            })
        };
        if let Some(c) = self.bg {
            Some(apply_iss(c))
        } else if self.bg_is_current {
            Some(match self.text_color {
                Some(tc) => apply_iss(tc),
                None => {
                    let mut c = fallback_text;
                    if let Some(o) = op {
                        c.a = (c.a * o).clamp(0.0, 1.0);
                    }
                    c
                }
            })
        } else {
            None
        }
    }

    #[inline]
    fn resolved_text_color(&self) -> Option<IssColor> {
        let base = self.text_color?;
        Some(match self.opacity {
            Some(o) => base.with_opacity(o),
            None => base,
        })
    }

    #[inline]
    fn resolved_border_color(&self, current_color: Color) -> Color {
        if let Some(c) = self.border_color {
            to_iced_color(match self.opacity {
                Some(o) => c.with_opacity(o),
                None => c,
            })
        } else if self.border_is_current {
            current_color
        } else {
            // Tailwind CSS v4 default: bare `border` and `border-current` use `currentColor`.
            current_color
        }
    }
}

/// Compact `'static` `Copy` interactive snapshot captured by `button_tw` and `input_tw` closures,
/// backed directly by [`iss_core::style::evaluate_ref`] via [`ControlVisuals`].
#[derive(Clone, Copy)]
pub(crate) struct InteractiveSnapshot {
    base: ControlVisuals,
    hover: ControlVisuals,
    pressed: ControlVisuals,
    focused: ControlVisuals,
    focused_hovered: ControlVisuals,
    disabled: ControlVisuals,
    caret_selection: Color,
    placeholder_color: Option<IssColor>,
    selection_bg: Option<IssColor>,
    is_appearance_none: bool,
    forced_color_adjust: Option<ForcedColorAdjust>,
}

#[inline]
pub(super) fn style_ref_variant_key_union(style: &StyleRef<'_>) -> u16 {
    style.variant_key_union()
}

#[inline]
pub(super) fn style_ref_has_selector_chains(style: &StyleRef<'_>) -> bool {
    style.has_selector_chains()
}

impl InteractiveSnapshot {
    #[inline]
    pub(crate) fn from_style(style: &StyleRef<'_>) -> Self {
        Self::from_style_with_ctx_inner(style, &SelectorEvalContext::new(), false)
    }

    #[inline]
    pub(crate) fn from_style_for_button(style: &StyleRef<'_>) -> Self {
        Self::from_style_with_ctx_inner(style, &SelectorEvalContext::new(), true)
    }

    #[cfg(test)]
    #[inline]
    pub(crate) fn from_style_with_ctx(style: &StyleRef<'_>, ctx: &SelectorEvalContext) -> Self {
        Self::from_style_with_ctx_inner(style, ctx, false)
    }

    #[inline]
    pub(crate) fn from_style_with_ctx_for_button(
        style: &StyleRef<'_>,
        ctx: &SelectorEvalContext,
    ) -> Self {
        Self::from_style_with_ctx_inner(style, ctx, true)
    }

    fn from_style_with_ctx_inner(
        style: &StyleRef<'_>,
        ctx: &SelectorEvalContext,
        for_button: bool,
    ) -> Self {
        let vku = style_ref_variant_key_union(style);
        let has_chains = style_ref_has_selector_chains(style);
        let needs_rtl = ctx.direction.is_rtl()
            && style.features().contains(FeatureFlags::HAS_LOGICAL_PROPS)
            && !style.rtl_flipped();
        let ctx_state_bits =
            ctx.self_states.to_variant_key().0 & iss_core::VariantKey::STATE_MASK;
        let base_needs_eval = needs_rtl
            || has_chains
            || (ctx.is_dark.is_some() && (vku & iss_core::VariantKey::DARK.0) != 0)
            || (ctx.viewport_width.is_some()
                && (vku & iss_core::VariantKey::BREAKPOINT_MASK) != 0)
            || (ctx_state_bits != 0 && (vku & ctx_state_bits) != 0);

        let base = if base_needs_eval {
            ControlVisuals::eval_for_states(style, ctx, NodeStateFlags::NONE)
        } else {
            ControlVisuals::from_style(style)
        };

        let has_hover = has_chains || (vku & iss_core::VariantKey::HOVER.0) != 0;
        let has_active = has_chains || (vku & iss_core::VariantKey::ACTIVE.0) != 0;
        let has_focus = !for_button
            && (has_chains
                || (vku
                    & (iss_core::VariantKey::FOCUS.0 | iss_core::VariantKey::FOCUS_VISIBLE.0))
                    != 0);
        let has_disabled = has_chains || (vku & iss_core::VariantKey::DISABLED.0) != 0;

        let hover = if has_hover {
            ControlVisuals::eval_for_states(style, ctx, NodeStateFlags::HOVER)
        } else {
            base
        };
        let pressed = if has_active {
            ControlVisuals::eval_for_states(
                style,
                ctx,
                NodeStateFlags::HOVER.union(NodeStateFlags::ACTIVE),
            )
        } else {
            hover
        };
        let focus_flags = NodeStateFlags::FOCUS.union(NodeStateFlags::FOCUS_VISIBLE);
        let focused = if has_focus {
            ControlVisuals::eval_for_states(style, ctx, focus_flags)
        } else {
            base
        };
        let focused_hovered = if for_button {
            base
        } else if has_focus && has_hover {
            ControlVisuals::eval_for_states(style, ctx, focus_flags.union(NodeStateFlags::HOVER))
        } else if has_focus {
            focused
        } else {
            hover
        };
        let disabled = if has_disabled {
            ControlVisuals::eval_for_states(style, ctx, NodeStateFlags::DISABLED)
        } else {
            base
        };

        let (placeholder_color, selection_bg) = if for_button {
            (None, None)
        } else {
            Self::extract_pseudo_colors(style, ctx)
        };
        Self {
            base,
            hover,
            pressed,
            focused,
            focused_hovered,
            disabled,
            caret_selection: if for_button {
                Color::TRANSPARENT
            } else {
                crate::interactivity::resolve_caret_selection_tint(style)
            },
            placeholder_color,
            selection_bg,
            is_appearance_none: style.appearance() == Some(Appearance::None),
            forced_color_adjust: style.forced_color_adjust(),
        }
    }

    fn extract_pseudo_colors(
        style: &StyleRef<'_>,
        ctx: &SelectorEvalContext,
    ) -> (Option<IssColor>, Option<IssColor>) {
        let placeholder_color = if style.has_pseudo_element(PseudoElement::Placeholder) {
            style
                .resolve_pseudo_style(PseudoElement::Placeholder, ctx)
                .and_then(|ps| ps.as_style_ref().resolved_text_color(None))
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
        (placeholder_color, selection_bg)
    }

    #[cfg(test)]
    #[inline]
    pub(crate) fn visuals_for_button(&self, status: button::Status) -> ControlVisuals {
        match status {
            button::Status::Active => self.base,
            button::Status::Hovered => self.hover,
            button::Status::Pressed => self.pressed,
            button::Status::Disabled => self.disabled,
        }
    }

    fn build_button_style(
        v: &ControlVisuals,
        forced_color_adjust: Option<ForcedColorAdjust>,
        status: button::Status,
    ) -> button::Style {
        let opacity = v.opacity;
        let text_color = v
            .resolved_text_color()
            .map(to_iced_color)
            .unwrap_or_else(|| {
                let mut c = Color::WHITE;
                if let Some(op) = opacity {
                    c.a *= op.clamp(0.0, 1.0);
                }
                c
            });
        let background = v.resolved_bg(Color::WHITE).map(Background::Color);

        let bw = v.border_width;
        let border_color = if bw > 0.0 {
            v.resolved_border_color(text_color)
        } else {
            Color::TRANSPARENT
        };

        let mut radius = v.border_radius;
        if let Some(clamped) = crate::decorators::current_child_clamp_radius() {
            radius = radius.max_with(clamped);
        }

        let shadow = v
            .shadow
            .map(|sh| to_iced_shadow(sh, opacity))
            .unwrap_or_default();

        if let Some(pal) =
            crate::selector_ctx::effective_forced_colors_palette(forced_color_adjust)
        {
            let has_visible_bg = background.is_some_and(|bg| match bg {
                Background::Color(c) => c.a > 0.001,
                Background::Gradient(_) => true,
            });
            let fc_bg = has_visible_bg.then_some(Background::Color(pal.canvas));
            let fc_bw = if bw > 0.0 {
                bw
            } else if has_visible_bg {
                1.0
            } else {
                0.0
            };
            let fc_border_color = if fc_bw > 0.0 {
                match status {
                    button::Status::Hovered | button::Status::Pressed => pal.highlight,
                    _ => pal.canvas_text,
                }
            } else {
                Color::TRANSPARENT
            };
            return button::Style {
                background: fc_bg,
                text_color: pal.canvas_text,
                border: Border {
                    color: fc_border_color,
                    width: fc_bw,
                    radius: corners_to_radius(radius),
                },
                shadow: iced::Shadow::default(),
                snap: false,
            };
        }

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

    pub(crate) fn button_style(&self, status: button::Status) -> button::Style {
        let v = match status {
            button::Status::Active => &self.base,
            button::Status::Hovered => &self.hover,
            button::Status::Pressed => &self.pressed,
            button::Status::Disabled => &self.disabled,
        };
        Self::build_button_style(v, self.forced_color_adjust, status)
    }

    #[inline]
    pub(crate) fn button_style_from_resolved(
        style: &StyleRef<'_>,
        status: button::Status,
    ) -> button::Style {
        let v = ControlVisuals::from_style(style);
        Self::build_button_style(&v, style.forced_color_adjust(), status)
    }

    #[allow(clippy::too_many_arguments)]
    fn build_input_style(
        v: &ControlVisuals,
        caret_selection: Color,
        placeholder_color: Option<IssColor>,
        selection_bg: Option<IssColor>,
        is_appearance_none: bool,
        forced_color_adjust: Option<ForcedColorAdjust>,
        status: text_input::Status,
    ) -> text_input::Style {
        let opacity = v.opacity;
        let value = v
            .resolved_text_color()
            .map(to_iced_color)
            .unwrap_or_else(|| {
                let mut c = Color::WHITE;
                if let Some(op) = opacity {
                    c.a *= op.clamp(0.0, 1.0);
                }
                c
            });
        let background = v
            .resolved_bg(Color::WHITE)
            .map(Background::Color)
            .unwrap_or(Background::Color(Color::TRANSPARENT));

        let placeholder = match placeholder_color {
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

        let bw = v.border_width;
        let mut border_color = if bw > 0.0 {
            v.resolved_border_color(value)
        } else {
            Color::TRANSPARENT
        };

        let mut radius = v.border_radius;
        if let Some(clamped) = crate::decorators::current_child_clamp_radius() {
            radius = radius.max_with(clamped);
        }

        let selection = match selection_bg {
            Some(c) => to_iced_color(c),
            None => match v.caret_color {
                Some(CaretColor::Color(c)) => {
                    let mut col = to_iced_color(c);
                    col.a = (col.a * 0.35).clamp(0.15, 0.65);
                    col
                }
                _ => caret_selection,
            },
        };
        if is_appearance_none && bw == 0.0 {
            border_color = Color::TRANSPARENT;
        }

        if let Some(pal) =
            crate::selector_ctx::effective_forced_colors_palette(forced_color_adjust)
        {
            let fc_bw = bw.max(1.0);
            let fc_border_color = match status {
                text_input::Status::Focused { .. } | text_input::Status::Hovered => pal.highlight,
                _ => pal.canvas_text,
            };
            let fc_placeholder = Color {
                a: 0.7,
                ..pal.canvas_text
            };
            return text_input::Style {
                background: Background::Color(pal.canvas),
                border: Border {
                    color: fc_border_color,
                    width: fc_bw,
                    radius: corners_to_radius(radius),
                },
                icon: fc_placeholder,
                placeholder: fc_placeholder,
                value: pal.canvas_text,
                selection: Color {
                    a: 0.4,
                    ..pal.highlight
                },
            };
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

    pub(crate) fn input_style(&self, status: text_input::Status) -> text_input::Style {
        let v = match status {
            text_input::Status::Active => &self.base,
            text_input::Status::Hovered => &self.hover,
            text_input::Status::Focused { is_hovered: false } => &self.focused,
            text_input::Status::Focused { is_hovered: true } => &self.focused_hovered,
            text_input::Status::Disabled => &self.disabled,
        };
        Self::build_input_style(
            v,
            self.caret_selection,
            self.placeholder_color,
            self.selection_bg,
            self.is_appearance_none,
            self.forced_color_adjust,
            status,
        )
    }

    pub(crate) fn input_style_from_resolved(
        style: &StyleRef<'_>,
        ctx: &SelectorEvalContext,
        status: text_input::Status,
    ) -> text_input::Style {
        let v = ControlVisuals::from_style(style);
        let (placeholder_color, selection_bg) = Self::extract_pseudo_colors(style, ctx);
        Self::build_input_style(
            &v,
            crate::interactivity::resolve_caret_selection_tint(style),
            placeholder_color,
            selection_bg,
            style.appearance() == Some(Appearance::None),
            style.forced_color_adjust(),
            status,
        )
    }
}

#[derive(Default)]
struct IssRtlPadInnerState {
    is_hovered: bool,
    is_pressed: bool,
}

/// Lightweight inner padding wrapper used inside [`button_tw_state`] (and scrollable `StaticLogical`
/// `box_tw`) when a style carries unflipped logical properties (`ps-*`, `pe-*`, `border-s-*`, etc.),
/// so `dir_rtl(...)` flips padding and per-side borders live at `layout()`/`draw()` time while
/// preserving native widget return types (`Button`, `Scrollable`).
pub(crate) struct IssRtlPadInner<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    ltr_pad: Padding,
    rtl_pad: Padding,
    dyn_style: Option<Box<(IssStyle, IssNodeState)>>,
    paint_per_side_border: bool,
    user_padding_only: bool,
    fill_w: bool,
    fill_h: bool,
}

/// Returns `true` when `style` contains conditional or `@theme`-token padding or border-width
/// declarations (`rtl:px-*`, `dark:p-*`, `hover:px-*`, `p-(--sp)`, etc.) whose resolved padding
/// can change dynamically at `layout()` time.
#[inline]
pub(crate) fn style_has_dynamic_padding(style: &StyleRef<'_>) -> bool {
    style.has_conditional_padding_or_border_rule()
}

impl<'a, Message, Theme, Renderer> IssRtlPadInner<'a, Message, Theme, Renderer> {
    #[inline]
    pub(crate) fn new_static_rtl(
        content: Element<'a, Message, Theme, Renderer>,
        ltr_pad: Padding,
        rtl_pad: Padding,
    ) -> Self {
        Self {
            content,
            ltr_pad,
            rtl_pad,
            dyn_style: None,
            paint_per_side_border: false,
            user_padding_only: true,
            fill_w: false,
            fill_h: false,
        }
    }

    #[inline]
    pub(crate) fn new_dynamic_user_pad(
        content: Element<'a, Message, Theme, Renderer>,
        ltr_pad: Padding,
        rtl_pad: Padding,
        style: IssStyle,
        state: IssNodeState,
    ) -> Self {
        Self {
            content,
            ltr_pad,
            rtl_pad,
            dyn_style: Some(Box::new((style, state))),
            paint_per_side_border: false,
            user_padding_only: true,
            fill_w: false,
            fill_h: false,
        }
    }

    #[inline]
    fn resolve_live_style(&self, is_hovered: bool, is_pressed: bool) -> Option<IssStyle> {
        let dyn_st = self.dyn_style.as_deref()?;
        let mut self_f = dyn_st.1.flags();
        if is_pressed {
            self_f = self_f
                .union(NodeStateFlags::HOVER)
                .union(NodeStateFlags::ACTIVE)
                .union(NodeStateFlags::ENABLED);
        } else if is_hovered {
            self_f = self_f
                .union(NodeStateFlags::HOVER)
                .union(NodeStateFlags::ENABLED);
        } else if !self_f.contains(NodeStateFlags::DISABLED) {
            self_f = self_f.union(NodeStateFlags::ENABLED);
        }
        let (ctx, desc_ops, direct_ops) =
            crate::selector_ctx::snapshot_current_selector_env_with_theme(
                self_f,
                dyn_st.1.attrs(),
                NodeStateFlags::NONE,
                &[],
                false,
                dyn_st.1.theme_scope_raw(),
            );
        Some(crate::selector_ctx::resolve_cascaded_style(
            &dyn_st.0,
            &ctx,
            &desc_ops,
            &direct_ops,
        ))
    }

    #[inline]
    fn resolve_pad(&self, is_hovered: bool, is_pressed: bool) -> Padding {
        if let Some(eff) = self.resolve_live_style(is_hovered, is_pressed) {
            return if self.user_padding_only {
                super::container::user_padding(&eff.as_style_ref())
            } else {
                effective_padding(&eff.as_style_ref())
            };
        }
        if crate::selector_ctx::is_current_direction_rtl() {
            self.rtl_pad
        } else {
            self.ltr_pad
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssRtlPadInner<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    #[inline] fn tag(&self) -> tree::Tag { tree::Tag::of::<IssRtlPadInnerState>() }
    #[inline] fn state(&self) -> tree::State { tree::State::new(IssRtlPadInnerState::default()) }
    #[inline] fn children(&self) -> Vec<Tree> { vec![Tree::new(&self.content)] }
    #[inline] fn diff(&self, tree: &mut Tree) { tree.diff_children(std::slice::from_ref(&self.content)); }
    #[inline]
    fn size(&self) -> Size<Length> {
        let cs = self.content.as_widget().size();
        Size::new(
            if self.fill_w {
                Length::Fill
            } else if matches!(cs.width, Length::Fill | Length::FillPortion(_)) {
                cs.width
            } else {
                Length::Shrink
            },
            if self.fill_h {
                Length::Fill
            } else if matches!(cs.height, Length::Fill | Length::FillPortion(_)) {
                cs.height
            } else {
                Length::Shrink
            },
        )
    }
    #[inline]
    fn size_hint(&self) -> Size<Length> {
        let cs = self.content.as_widget().size_hint();
        Size::new(
            if self.fill_w {
                Length::Fill
            } else if matches!(cs.width, Length::Fill | Length::FillPortion(_)) {
                cs.width
            } else {
                Length::Shrink
            },
            if self.fill_h {
                Length::Fill
            } else if matches!(cs.height, Length::Fill | Length::FillPortion(_)) {
                cs.height
            } else {
                Length::Shrink
            },
        )
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let st = tree.state.downcast_ref::<IssRtlPadInnerState>();
        let pad = self.resolve_pad(st.is_hovered, st.is_pressed);
        let pad_h = pad.left + pad.right;
        let pad_v = pad.top + pad.bottom;
        let inner_limits = limits.shrink(Size::new(pad_h, pad_v));
        let child = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, &inner_limits);
        let csize = child.size();
        let req = self.size();
        let total = limits.resolve(
            req.width,
            req.height,
            Size::new(csize.width + pad_h, csize.height + pad_v),
        );
        layout::Node::with_children(total, vec![child.move_to(Point::new(pad.left, pad.top))])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.traverse(&mut |operation| {
            if let Some(child_layout) = layout.children().next() {
                self.content
                    .as_widget_mut()
                    .operate(&mut tree.children[0], child_layout, renderer, operation);
            }
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if self.dyn_style.is_some() {
            let st = tree.state.downcast_mut::<IssRtlPadInnerState>();
            let prev = (st.is_hovered, st.is_pressed);
            match event {
                Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                    st.is_hovered = cursor.is_over(layout.bounds());
                }
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                    if cursor.is_over(layout.bounds()) {
                        st.is_hovered = true;
                        st.is_pressed = true;
                    }
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    st.is_pressed = false;
                    st.is_hovered = cursor.is_over(layout.bounds());
                }
                Event::Mouse(mouse::Event::CursorLeft) => {
                    st.is_hovered = false;
                    st.is_pressed = false;
                }
                _ => {}
            }
            if prev != (st.is_hovered, st.is_pressed) {
                shell.invalidate_layout();
                shell.request_redraw();
            }
        }
        if let Some(child_layout) = layout.children().next() {
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                child_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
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
        if let Some(child_layout) = layout.children().next() {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                child_layout,
                cursor,
                viewport,
            );
        }
        if self.paint_per_side_border {
            let st = tree.state.downcast_ref::<IssRtlPadInnerState>();
            let is_hovered = st.is_hovered || cursor.is_over(layout.bounds());
            if let Some(eff) = self.resolve_live_style(is_hovered, st.is_pressed) {
                let er = eff.as_style_ref();
                let widths = er.resolved_border_widths();
                let bounds = layout.bounds();
                let opacity = er.opacity().map(|o| o.clamp(0.0, 1.0)).unwrap_or(1.0);
                let text_col = er
                    .resolved_text_color(None)
                    .map(to_iced_color)
                    .unwrap_or(style.text_color);
                let base_col = er
                    .border_color()
                    .map(to_iced_color)
                    .unwrap_or(text_col);
                let side_cols = er.border_side_colors();
                let mut colors = [base_col; 4];
                for i in 0..4 {
                    if let Some(sc) = side_cols[i] {
                        colors[i] = to_iced_color(sc);
                    }
                    colors[i].a *= opacity;
                }
                let rects = [
                    Rectangle::new(bounds.position(), Size::new(bounds.width, widths[0])),
                    Rectangle::new(
                        Point::new(bounds.x + bounds.width - widths[1], bounds.y),
                        Size::new(widths[1], bounds.height),
                    ),
                    Rectangle::new(
                        Point::new(bounds.x, bounds.y + bounds.height - widths[2]),
                        Size::new(bounds.width, widths[2]),
                    ),
                    Rectangle::new(bounds.position(), Size::new(widths[3], bounds.height)),
                ];
                for i in 0..4 {
                    if widths[i] > 0.0 && colors[i].a > 0.0 {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: rects[i],
                                border: Border::default(),
                                shadow: iced::Shadow::default(),
                                snap: true,
                            },
                            Background::Color(colors[i]),
                        );
                    }
                }
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if let Some(child_layout) = layout.children().next() {
            self.content.as_widget().mouse_interaction(
                &tree.children[0],
                child_layout,
                cursor,
                viewport,
                renderer,
            )
        } else {
            mouse::Interaction::None
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let child_layout = layout.children().next()?;
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            child_layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<IssRtlPadInner<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    #[inline]
    fn from(w: IssRtlPadInner<'a, Message, Theme, Renderer>) -> Self {
        Element::new(w)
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
    let mut inner: Element<'a, Message, Theme, Renderer> = if align_x.is_some() || align_y.is_some() {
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

    let has_unflipped_logical =
        style.features().contains(FeatureFlags::HAS_LOGICAL_PROPS) && !style.rtl_flipped();
    let has_per_side_border = style.features().contains(FeatureFlags::HAS_PER_SIDE_BORDER);
    let has_dyn_pad_ops = style_has_dynamic_padding(&style);
    let needs_dyn_pad = has_per_side_border
        || has_dyn_pad_ops
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || style.has_selector_features()
        || style.has_conditional_decls()
        || !state.is_empty();
    let btn_pad = if has_unflipped_logical || has_per_side_border || has_dyn_pad_ops {
        let ltr_pad = effective_padding(&style);
        let rtl_ctx = iss_core::EvalCtx {
            direction: iss_core::IssDirection::Rtl,
            ..iss_core::EvalCtx::default()
        };
        let rtl_pad = effective_padding(&iss_core::evaluate(&style, &rtl_ctx).as_style_ref());
        let dyn_style =
            needs_dyn_pad.then(|| Box::new((style.clone().into_owned(), state.clone())));
        inner = Element::new(IssRtlPadInner {
            content: inner,
            ltr_pad,
            rtl_pad,
            dyn_style,
            paint_per_side_border: has_per_side_border,
            user_padding_only: false,
            fill_w: !matches!(width, Length::Shrink),
            fill_h: !matches!(height, Length::Shrink),
        });
        Padding::ZERO
    } else {
        effective_padding(&style)
    };

    if style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || has_per_side_border
        || has_unflipped_logical
        || !state.is_empty()
    {
        let owned = style.clone().into_owned();
        let closure_state = state;
        Button::new(inner)
            .padding(btn_pad)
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
                let mut bs =
                    InteractiveSnapshot::button_style_from_resolved(&eff.as_style_ref(), status);
                if has_per_side_border {
                    bs.border.width = 0.0;
                    bs.border.color = Color::TRANSPARENT;
                }
                bs
            })
    } else {
        let snap = InteractiveSnapshot::from_style_for_button(&style);
        Button::new(inner)
            .padding(btn_pad)
            .width(width)
            .height(height)
            .style(move |_theme: &Theme, status| snap.button_style(status))
    }
}

pub(crate) type FieldWidthCacheKey = (&'static str, Font, u32, u8, u32, String);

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

    if let Some(cached) = crate::frame_context::FrameContext::with(|ctx| {
        let entries = ctx.field_content_width_cache.borrow();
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

    crate::frame_context::FrameContext::with(|ctx| {
        let mut entries = ctx.field_content_width_cache.borrow_mut();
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
pub(crate) fn resolve_input_font(
    style: &StyleRef<'_>,
    use_placeholder_font: bool,
) -> Option<Font> {
    if use_placeholder_font && style.has_pseudo_element(PseudoElement::Placeholder) {
        let (pctx, _, _) = crate::selector_ctx::snapshot_current_selector_env_with_theme(
            NodeStateFlags::NONE,
            &[],
            NodeStateFlags::NONE,
            &[],
            false,
            0,
        );
        let vp_w = pctx.viewport_width.unwrap_or(1280.0);
        let vp_h = pctx.viewport_height.unwrap_or(720.0);
        let resolved = crate::theme_scope::with_active_theme_and_tokens(vp_w, vp_h, |tokens, themes| {
            let mut eval_ctx =
                iss_core::EvalCtx::from_selector_ctx(&pctx).with_pseudo(PseudoElement::Placeholder);
            if !themes.is_empty() {
                eval_ctx.themes = themes;
            }
            if let Some(t) = tokens {
                eval_ctx = eval_ctx.with_token_table(t);
            }
            iss_core::evaluate_pseudo(style, &eval_ctx)
        });
        if let Some(ps) = resolved
            && let Some(pfont) = resolve_iced_font(&ps.as_style_ref()) {
                return Some(pfont);
            }
    }
    resolve_iced_font(style)
}

/// Computes content-fitted pixel width and right-padding caret borrow for `field-sizing-content`
/// (`#166`) from the actual rendered glyph advance of the active `value` / `placeholder` string,
/// horizontal padding, border width, and minimal 1px caret allowance, clamped strictly to
/// `min-w-*` and `max-w-*`.
///
/// `iced::widget::TextInput` scrolls left whenever `caret_x + 5.0 > text_bounds.width`. To match
/// Chrome's symmetric `padding-left == padding-right` (with only a 1px caret allowance) without
/// triggering left scroll clipping, up to 4px of user `padding-right` is borrowed into `text_bounds`
/// while the box is below `max-w-*`, leaving the visual right gap equal to `padding-right + 1px`.
pub(crate) fn measure_field_content_metrics<P: adv_text::Paragraph<Font = Font>>(
    text: &str,
    style: &StyleRef<'_>,
    pad: iced::Padding,
    font: Font,
    line_height: adv_text::LineHeight,
) -> (f32, f32) {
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
    // (`pad.left = pl + bl`, `pad.right = pr + br`). Borrow up to 4px from user `pr` (never from
    // border width) so `text_bounds.width >= text_w + 5.0` keeps `scroll_offset == 0.0` while
    // outer box width stays tight at `text_w + pad.left + pad.right + 1.0` (1px caret).
    let chrome = pad.left + pad.right;
    let user_pad_right = style.resolved_padding()[1].max(0.0);
    let max_borrow = user_pad_right.min(4.0);
    let extra_caret = (5.0_f32 - max_borrow).max(1.0);
    let min_floor = if text.is_empty() {
        (chrome + extra_caret).max(24.0)
    } else {
        (chrome + extra_caret).max(16.0)
    };
    let raw_w = (text_w + chrome + extra_caret).max(min_floor);
    let mut w = raw_w;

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
    let mut clamped_by_max = false;
    if let Some(max_len) = style.effective_max_width() {
        let max_px = match max_len {
            IssLength::Px(px) => Some(px),
            IssLength::Ch(c) => Some(c * zero_ch_px() + chrome),
            _ => None,
        };
        if let Some(m) = max_px
            && w > m {
                w = m;
                clamped_by_max = true;
            }
    }
    let right_borrow = if clamped_by_max { 0.0 } else { max_borrow };
    (w.ceil(), right_borrow)
}

/// Computes effective `TextInput` padding for `style`, optionally excluding border widths when
/// an outer `IssBox` owns per-side borders (`TextInput::tw` with `border-s-*` / `border-t-*`).
pub(crate) fn compute_input_padding_inner(style: &StyleRef<'_>, exclude_border: bool) -> Padding {
    let mut pad = if exclude_border {
        let [t, r, b, l] = style.resolved_padding();
        Padding {
            top: t,
            right: r,
            bottom: b,
            left: l,
        }
    } else {
        effective_padding(style)
    };
    if let Some(IssLength::Px(target_h)) = style.effective_height() {
        let font_sz = style.font_size().unwrap_or(16.0);
        let line_h = crate::typography::shaper::resolve_line_height_px(
            style.resolved_line_height(),
            font_sz,
        );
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
    pad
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
    apply_input_style_inner(input, style, state, use_placeholder_font, content_text, false)
}

pub(crate) fn apply_input_style_inner<'a, Message, Theme, Renderer>(
    input: TextInput<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: &IssNodeState,
    use_placeholder_font: bool,
    content_text: Option<&str>,
    hide_border: bool,
) -> TextInput<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: text_input::Catalog + 'a,
    Theme::Class<'a>: From<text_input::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font> + 'a,
{
    let (mut width, _, _) = resolve_box_lengths(style);
    if hide_border && !matches!(width, Length::Shrink) {
        width = Length::Fill;
    }
    let mut pad = if style.features().contains(FeatureFlags::HAS_LOGICAL_PROPS)
        && !style.rtl_flipped()
        && crate::selector_ctx::is_current_direction_rtl()
    {
        let rtl_ctx = iss_core::EvalCtx {
            direction: iss_core::IssDirection::Rtl,
            ..iss_core::EvalCtx::default()
        };
        compute_input_padding_inner(&iss_core::evaluate(style, &rtl_ctx).as_style_ref(), hide_border)
    } else {
        compute_input_padding_inner(style, hide_border)
    };
    let resolved_font = resolve_input_font(style, use_placeholder_font);
    let resolved_lh = crate::typography::shaper::resolve_iced_line_height(
        style.resolved_line_height(),
        style.font_size().unwrap_or(16.0),
    );
    if style.effective_width().is_none() && style.field_sizing() == Some(FieldSizing::Content) {
        width = match content_text {
            Some(txt) => {
                let (measured_w, right_borrow) =
                    measure_field_content_metrics::<Renderer::Paragraph>(
                        txt,
                        style,
                        pad,
                        resolved_font.unwrap_or(Font::DEFAULT),
                        resolved_lh,
                    );
                pad.right = (pad.right - right_borrow).max(0.0);
                Length::Fixed(measured_w)
            }
            None => Length::Shrink,
        };
    }

    let eval_dyn_input = |owned: &IssStyle,
                          closure_state: &IssNodeState,
                          status: text_input::Status,
                          hide_border: bool| {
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
                if crate::frame_context::FrameContext::with(
                    crate::frame_context::FrameContext::is_keyboard_focus_modality,
                ) {
                    self_f = self_f.union(NodeStateFlags::FOCUS_VISIBLE);
                }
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
            crate::selector_ctx::resolve_cascaded_style(owned, &ctx, &desc_ops, &direct_ops);
        let mut ts = InteractiveSnapshot::input_style_from_resolved(
            &eff.as_style_ref(),
            &ctx,
            status,
        );
        if hide_border {
            ts.border.width = 0.0;
            ts.border.color = Color::TRANSPARENT;
        }
        ts
    };

    let mut styled = if style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || (style.variant_key_union() & iss_core::VariantKey::FOCUS_VISIBLE.0) != 0
        || (style.features().contains(FeatureFlags::HAS_LOGICAL_PROPS) && !style.rtl_flipped())
        || !state.is_empty()
    {
        let owned = style.clone().into_owned();
        let closure_state = state.clone();
        input.width(width).padding(pad).style(move |_theme: &Theme, status| {
            eval_dyn_input(&owned, &closure_state, status, hide_border)
        })
    } else {
        let snap = InteractiveSnapshot::from_style(style);
        let owned = style.clone().into_owned();
        input
            .width(width)
            .padding(pad)
            .style(move |_theme: &Theme, status| {
                if crate::selector_ctx::has_active_inherited_ops() {
                    return eval_dyn_input(&owned, &IssNodeState::NONE, status, hide_border);
                }
                let mut ts = snap.input_style(status);
                if hide_border {
                    ts.border.width = 0.0;
                    ts.border.color = Color::TRANSPARENT;
                }
                ts
            })
    };

    if let Some(sz) = style.font_size() {
        styled = styled.size(sz);
    }
    styled = styled.line_height(resolved_lh);
    if let Some(font) = resolved_font {
        styled = styled.font(font);
    }
    if let Some(align) = style.text_align() {
        styled = styled.align_x(crate::typography::resolve_horizontal_align(Some(align)));
    }

    styled
}

/// Creates a Tailwind-styled [`TextInput`] with full `hover:*`, `focus:*`, and `disabled:*` states.
///
/// Note: because this returns a bare `iced::widget::TextInput` (whose private `padding` field is
/// fixed at construction time), widget-scoped `dir_rtl(...)` logical padding (`ps-*`/`pe-*`)
/// should use `text_input(...).tw(...)` or `with_direction(IssDirection::Rtl, || input_tw(...))`.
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
