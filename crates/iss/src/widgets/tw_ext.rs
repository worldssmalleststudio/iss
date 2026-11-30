//! First-class native Iced `.tw(...)` widget ergonomics ([`TwExt`]).
//!
//! Styling native Iced 0.13 widgets directly with `.tw(tw!("..."))`, `.tw(IssStyle::new()...)`,
//! or `.tw(vp.tw(tw!("...")))` applies ISS styles **directly** onto the underlying native widget
//! without redundant wrapper layers whenever possible:
//!
//! ```no_run
//! use iced::widget::{button, checkbox, container, text, text_input};
//! use iss::{tw, TwExt};
//!
//! #[derive(Clone)]
//! enum Msg { Save, Toggle(bool), Edit(String) }
//!
//! fn demo<'a>() -> iced::Element<'a, Msg> {
//!     button(text("Save").tw(tw!("text-sm font-semibold text-white")))
//!         .on_press(Msg::Save)
//!         .tw(tw!("px-4 py-2 bg-sky-500 hover:bg-sky-400 active:bg-sky-600 rounded-lg"))
//! }
//! ```
//!
//! # Why `row_tw` / `col_tw` / `flex_tw` / `grid_tw` still exist
//! Iced keeps `iced::widget::Row` and `iced::widget::Column` children private, so CSS flex-wrap,
//! 2D grid tracks, dividers (`divide-y`), structural child positions (`first:*`, `odd:*`, `nth-*`),
//! `peer` sibling propagation, and direct-child `*:*` utilities cannot inspect children inside an
//! already-built `Row`/`Column`. Use `row_tw`, `col_tw`, `flex_tw`, `grid_tw`, and `list_tw` for
//! multi-child CSS flex/grid/list containers, and `.tw(...)` directly on native Iced widgets.

use iced::alignment;
use iced::border::{Border, Radius};
use iced::font::Font;
use iced::widget::{
    button, checkbox, container, image as iced_widget_image, scrollable, svg as iced_svg, text,
    text_input, Button, Checkbox, Column, Container, Row, Scrollable, Space, Stack, Svg, Text,
    TextInput,
};
use iced::{Background, Color, ContentFit, Element, Length, Shadow};

use iss_core::*;

use crate::decorators::{corners_to_radius, current_child_clamp_radius, current_z_pass};
use crate::interactivity::ScrollbarStyleSnapshot;
use crate::layout_m5::IssHidden;
use crate::selector_ctx::IssNodeState;
use crate::typography::{
    resolve_fast_wrapping, resolve_horizontal_align, resolve_iced_font, IssText,
};
use crate::{to_iced_color, to_iced_line_height, to_iced_shadow, IntoIss};
use super::container::{
    box_tw, box_tw_state, effective_padding, resolve_border_color, resolve_box_lengths,
    wrap_in_styled_container_with_state,
};
use super::text_and_controls::InteractiveSnapshot;

/// Extension trait adding direct Tailwind CSS v4 `.tw(...)` styling to native Iced 0.13 widgets
/// and [`Element`]s.
///
/// Accepts compile-time `tw!("...")`, typed [`IssStyle`] builders, responsive `vp.tw(...)`, and
/// dynamic `&str` classes via [`IntoIss`].
///
/// Native widgets (`Button`, `Text`, `TextInput`, `Checkbox`, `Container`, `Scrollable`, `Svg`)
/// receive ISS styles directly on their native properties and style closures with zero extra
/// wrapper overhead unless outer box features (margin, ring, outline, transforms, effects, or
/// extended selector states) require an [`crate::IssBox`].
///
/// For multi-child CSS flex/grid/list containers (`gap-*`, `flex-wrap`, `grid-cols-*`, `divide-*`,
/// `first:*`/`odd:*`/`nth-*`, `peer-*`, `*:*`), use [`crate::row_tw`], [`crate::col_tw`],
/// [`crate::flex_tw`], [`crate::grid_tw`], and [`crate::list_tw`] (since Iced keeps `Row` and
/// `Column` children private).
pub trait TwExt<'a, Message, Theme, Renderer>: Sized
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    /// Styles this widget directly using Tailwind CSS v4 utilities or a typed [`IssStyle`].
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer>;

    /// Styles this widget with an explicit deterministic [`IssNodeState`] (e.g. `hovered`,
    /// `focused`, `checked`, `invalid`) for controlled interactive states and static parity renders.
    fn tw_state<'s>(
        self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer>;
}

/// Returns `true` if a native control (`Button`, `TextInput`, `Checkbox`) needs an outer
/// `IssBox`/`IssSelectorBox` wrapper beyond what the native widget's own style closure renders.
#[inline]
fn control_needs_outer_wrapper(style: &StyleRef<'_>, state: &IssNodeState) -> bool {
    if !state.is_empty()
        || style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || style.has_before_or_after()
    {
        return true;
    }
    let f = style.features();
    if f.contains(FeatureFlags::HAS_MARGIN)
        || f.contains(FeatureFlags::HAS_RING)
        || f.contains(FeatureFlags::HAS_BORDER_OUTLINE)
        || f.contains(FeatureFlags::HAS_BG_EFFECTS)
        || f.contains(FeatureFlags::HAS_EFFECTS)
        || f.contains(FeatureFlags::HAS_FILTERS)
        || f.contains(FeatureFlags::HAS_TRANSFORMS)
        || f.contains(FeatureFlags::HAS_ANIMATION)
        || f.contains(FeatureFlags::HAS_POSITION)
        || f.contains(FeatureFlags::HAS_VISIBILITY_OR_HIDDEN)
        || f.contains(FeatureFlags::HAS_ISOLATION)
        || f.contains(FeatureFlags::HAS_FLOAT_OR_CLEAR)
        || f.contains(FeatureFlags::HAS_BREAK_META)
        || f.contains(FeatureFlags::HAS_FLEX_GRID_META)
        || f.contains(FeatureFlags::HAS_PER_SIDE_BORDER)
    {
        return true;
    }
    if f.contains(FeatureFlags::HAS_INTERACTIVITY)
        && (style.cursor().is_some() || style.pointer_events().is_some())
    {
        return true;
    }
    let vars = style.variants();
    if !vars.is_empty() {
        for v in vars {
            if matches!(
                v.op,
                StyleOp::Cursor(_)
                    | StyleOp::PointerEvents(_)
                    | StyleOp::Scale(_)
                    | StyleOp::ScaleX(_)
                    | StyleOp::ScaleY(_)
                    | StyleOp::Rotate(_)
                    | StyleOp::TranslateX(_)
                    | StyleOp::TranslateY(_)
                    | StyleOp::RingWidth(_)
            ) {
                return true;
            }
        }
    }
    false
}

/// Builds an outer-only `IssStyle` stripping surface properties already rendered by the native widget.
fn strip_control_surface_for_outer(style: &StyleRef<'_>) -> IssStyle {
    let mut outer = style.clone().into_owned();
    outer.hot.pad = [OptF32::NONE; 4];
    outer.hot.border_width = [OptF32::NONE; 4];
    outer.hot.border_radius = [OptF32::NONE; 4];
    outer.hot.flags.set_has_bg(false);
    outer.hot.flags.set_has_border_color(false);
    outer.hot.flags.set_shadow(None);
    outer.hot.width = None;
    outer.hot.height = None;
    outer.recompute_features();
    outer
}

/// Returns `true` if `Text` styling also includes container/box properties requiring an outer box.
#[inline]
fn text_style_needs_box_wrapper(style: &StyleRef<'_>, state: &IssNodeState) -> bool {
    if !state.is_empty()
        || style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || style.has_before_or_after()
    {
        return true;
    }
    style.has_padding()
        || style.has_margin()
        || style.bg().is_some()
        || style.has_border()
        || style.has_border_radius()
        || style.shadow().is_some()
        || (style.features().0 & FeatureFlags::CONTAINER_MASK) != 0
}

#[inline]
fn length_for_native_text(len: IssLength) -> Length {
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

#[cold]
#[inline(never)]
fn style_native_button_selector<'a, Message, Theme, Renderer>(
    btn: Button<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: button::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as button::Catalog>::Class<'a>: From<button::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    let (width, height, _) = resolve_box_lengths(style);
    let owned = style.clone().into_owned();
    let closure_state = state.clone();
    let mut styled = btn
        .padding(effective_padding(style))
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
                button::Status::Disabled => self_f = self_f.union(NodeStateFlags::DISABLED),
                button::Status::Active => {
                    if !self_f.contains(NodeStateFlags::DISABLED) {
                        self_f = self_f.union(NodeStateFlags::ENABLED);
                    }
                }
            }
            let (ctx, desc_ops, direct_ops) = crate::selector_ctx::snapshot_current_selector_env(
                self_f,
                closure_state.attrs(),
                NodeStateFlags::NONE,
                &[],
                false,
            );
            let eff =
                crate::selector_ctx::resolve_cascaded_style(&owned, &ctx, &desc_ops, &direct_ops);
            InteractiveSnapshot::from_style(&eff.as_style_ref()).button_style(status)
        });
    if style.is_clipped() {
        styled = styled.clip(true);
    }
    let outer = strip_control_surface_for_outer(style);
    wrap_in_styled_container_with_state(
        styled.into(),
        &outer.as_style_ref(),
        None,
        None,
        false,
        false,
        state,
        false,
    )
}

/// Applies ISS style directly onto a native `iced::widget::Button` preserving `.on_press(...)`.
#[inline]
fn style_native_button<'a, Message, Theme, Renderer>(
    btn: Button<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: button::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as button::Catalog>::Class<'a>: From<button::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    if style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
    {
        return style_native_button_selector(btn, style, state);
    }
    let (width, height, _) = resolve_box_lengths(style);
    let snap = InteractiveSnapshot::from_style(style);
    let mut styled = btn
        .padding(effective_padding(style))
        .width(width)
        .height(height)
        .style(move |_theme: &Theme, status| snap.button_style(status));
    if style.is_clipped() {
        styled = styled.clip(true);
    }
    if control_needs_outer_wrapper(style, &state) {
        let outer = strip_control_surface_for_outer(style);
        wrap_in_styled_container_with_state(
            styled.into(),
            &outer.as_style_ref(),
            None,
            None,
            false,
            false,
            state,
            false,
        )
    } else {
        styled.into()
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for Button<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: button::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as button::Catalog>::Class<'a>: From<button::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_button(self, &style, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_button(self, &style, state)
    }
}

/// Applies ISS typography (and optional box wrapper if bg/padding/border/margin are set)
/// directly onto a native `iced::widget::Text`.
fn style_native_text<'a, Message, Theme, Renderer>(
    mut t: Text<'a, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: text::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as text::Catalog>::Class<'a>: From<text::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    t = t.shaping(text::Shaping::Advanced);
    if let Some(sz) = style.font_size() {
        t = t.size(sz);
    }
    if let Some(lh) = style.resolved_line_height() {
        let iced_lh = match (lh, style.font_size()) {
            (LineHeight::Relative(r), Some(sz)) => {
                text::LineHeight::Absolute(iced::Pixels((sz * r).round()))
            }
            _ => to_iced_line_height(lh),
        };
        t = t.line_height(iced_lh);
    }
    if let Some(font) = resolve_iced_font(style) {
        t = t.font(font);
    }
    let has_dynamic_text_color = (style.has_selector_features()
        && style
            .extended_variants()
            .iter()
            .any(|e| matches!(e.op, StyleOp::TextColor(_))))
        || (style.has_unresolved_dark()
            && style
                .variants()
                .iter()
                .any(|e| e.key.has_dark() && matches!(e.op, StyleOp::TextColor(_))));
    if !has_dynamic_text_color {
        if let Some(c) = style.resolved_text_color(None) {
            t = t.color(to_iced_color(c));
        }
    }
    let align_x = style.text_align();
    let needs_box = text_style_needs_box_wrapper(style, &state);
    if !needs_box {
        let width = match style.effective_width() {
            Some(l) => length_for_native_text(l),
            None => {
                if matches!(
                    align_x,
                    Some(TextAlign::Center | TextAlign::Right | TextAlign::End)
                ) {
                    Length::Fill
                } else {
                    Length::Shrink
                }
            }
        };
        t = t.width(width);
        if let Some(hl) = style.effective_height() {
            t = t.height(length_for_native_text(hl));
        }
    }
    if let Some(a) = align_x {
        t = t.align_x(resolve_horizontal_align(Some(a)));
    }
    t = t.wrapping(resolve_fast_wrapping(style));

    if needs_box {
        wrap_in_styled_container_with_state(
            t.into(),
            style,
            None,
            None,
            false,
            false,
            state,
            false,
        )
    } else {
        t.into()
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer> for Text<'a, Theme, Renderer>
where
    Message: 'a,
    Theme: text::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as text::Catalog>::Class<'a>: From<text::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_text(self, &style, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_text(self, &style, state)
    }
}

/// Applies ISS styling directly onto a native `iced::widget::TextInput` preserving `.on_input(...)` etc.
fn style_native_text_input<'a, Message, Theme, Renderer>(
    input: TextInput<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: text_input::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as text_input::Catalog>::Class<'a>: From<text_input::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let (mut width, _, _) = resolve_box_lengths(style);
    if style.effective_width().is_none() && style.field_sizing() == Some(FieldSizing::Content) {
        width = Length::Shrink;
    }

    let mut pad = effective_padding(style);
    if let Some(IssLength::Px(target_h)) = style.height() {
        if style.pad_top().is_none() && style.pad_bottom().is_none() {
            let font_sz = style.font_size().unwrap_or(16.0);
            let line_h = match style.resolved_line_height() {
                Some(LineHeight::Absolute(px)) => px,
                Some(LineHeight::Relative(r)) => font_sz * r,
                None => font_sz * 1.3,
            };
            let extra = ((target_h - line_h) / 2.0).max(0.0);
            pad.top = extra;
            pad.bottom = extra;
        }
    }

    let mut styled = if style.has_selector_features()
        || style.has_unresolved_dark()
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
                text_input::Status::Focused => {
                    self_f = self_f
                        .union(NodeStateFlags::FOCUS)
                        .union(NodeStateFlags::ENABLED);
                }
                text_input::Status::Disabled => self_f = self_f.union(NodeStateFlags::DISABLED),
                text_input::Status::Active => {
                    if !self_f.contains(NodeStateFlags::DISABLED) {
                        self_f = self_f.union(NodeStateFlags::ENABLED);
                    }
                }
            }
            let (ctx, desc_ops, direct_ops) = crate::selector_ctx::snapshot_current_selector_env(
                self_f,
                closure_state.attrs(),
                NodeStateFlags::NONE,
                &[],
                false,
            );
            let eff =
                crate::selector_ctx::resolve_cascaded_style(&owned, &ctx, &desc_ops, &direct_ops);
            InteractiveSnapshot::from_style(&eff.as_style_ref()).input_style(status)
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
    if let Some(lh) = style.resolved_line_height() {
        styled = styled.line_height(to_iced_line_height(lh));
    }
    if state.flags().contains(NodeStateFlags::PLACEHOLDER_SHOWN)
        && style.has_pseudo_element(PseudoElement::Placeholder)
    {
        if let Some(ps) =
            style.resolve_pseudo_style(PseudoElement::Placeholder, &SelectorEvalContext::new())
        {
            if let Some(pfont) = resolve_iced_font(&ps.as_style_ref()) {
                styled = styled.font(pfont);
            } else if let Some(font) = resolve_iced_font(style) {
                styled = styled.font(font);
            }
        } else if let Some(font) = resolve_iced_font(style) {
            styled = styled.font(font);
        }
    } else if let Some(font) = resolve_iced_font(style) {
        styled = styled.font(font);
    }
    if let Some(align) = style.text_align() {
        styled = styled.align_x(resolve_horizontal_align(Some(align)));
    }

    if control_needs_outer_wrapper(style, &state) {
        let outer = strip_control_surface_for_outer(style);
        wrap_in_styled_container_with_state(
            styled.into(),
            &outer.as_style_ref(),
            None,
            None,
            false,
            false,
            state,
            false,
        )
    } else {
        styled.into()
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for TextInput<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: text_input::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as text_input::Catalog>::Class<'a>: From<text_input::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_text_input(self, &style, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_text_input(self, &style, state)
    }
}

/// Applies ISS `accent-*`, border, radius, text color, font, and spacing directly onto a native `Checkbox`.
fn style_native_checkbox<'a, Message, Theme, Renderer>(
    cb: Checkbox<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: checkbox::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as checkbox::Catalog>::Class<'a>: From<checkbox::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let accent = match style.accent_color() {
        Some(AccentColor::Color(c)) => to_iced_color(c),
        _ => Color::from_rgba8(59, 130, 246, 1.0),
    };
    let hover_accent = match style.hover_state().accent_color {
        Some(AccentColor::Color(c)) => Some(to_iced_color(c)),
        _ => None,
    };
    let is_dark_scheme = matches!(
        style.color_scheme(),
        Some(ColorScheme::Dark | ColorScheme::OnlyDark)
    );
    let is_appearance_none = style.appearance() == Some(Appearance::None);
    let unchecked_bg = style.bg().map(to_iced_color).unwrap_or_else(|| {
        if is_appearance_none {
            Color::TRANSPARENT
        } else if is_dark_scheme {
            to_iced_color(IssColor::hex(0x18181b))
        } else {
            Color::WHITE
        }
    });
    let border_color = style.border_color().map(to_iced_color).unwrap_or_else(|| {
        if is_dark_scheme {
            to_iced_color(IssColor::hex(0x52525b))
        } else {
            to_iced_color(DEFAULT_BORDER_COLOR)
        }
    });
    let bw = style.uniform_border_width().unwrap_or(1.5);
    let radius = if style.has_border_radius() {
        corners_to_radius(style.resolved_border_radius())
    } else {
        Radius::from(4.0)
    };
    let text_color = style.text_color().map(to_iced_color);
    let size = match style.effective_width() {
        Some(IssLength::Px(px)) if px > 0.0 => px,
        _ => 16.0,
    };

    let mut styled = if style.has_selector_features()
        || style.has_unresolved_dark()
        || !state.is_empty()
    {
        let owned = style.clone().into_owned();
        let closure_state = state.clone();
        cb.size(size)
            .text_shaping(text::Shaping::Advanced)
            .style(move |_theme: &Theme, status| {
                let (checked, hovered, disabled) = match status {
                    checkbox::Status::Active { is_checked } => (is_checked, false, false),
                    checkbox::Status::Hovered { is_checked } => (is_checked, true, false),
                    checkbox::Status::Disabled { is_checked } => (is_checked, false, true),
                };
                let mut self_f = closure_state.flags();
                if checked {
                    self_f = self_f.union(NodeStateFlags::CHECKED);
                }
                if hovered {
                    self_f = self_f.union(NodeStateFlags::HOVER);
                }
                if disabled {
                    self_f = self_f.union(NodeStateFlags::DISABLED);
                } else if !self_f.contains(NodeStateFlags::DISABLED) {
                    self_f = self_f.union(NodeStateFlags::ENABLED);
                }
                let (ctx, desc_ops, direct_ops) = crate::selector_ctx::snapshot_current_selector_env(
                    self_f,
                    closure_state.attrs(),
                    NodeStateFlags::NONE,
                    &[],
                    false,
                );
                let eff = crate::selector_ctx::resolve_cascaded_style(
                    &owned,
                    &ctx,
                    &desc_ops,
                    &direct_ops,
                );
                let er = eff.as_style_ref();
                let eff_accent = match er.accent_color() {
                    Some(AccentColor::Color(c)) => to_iced_color(c),
                    _ => {
                        if hovered {
                            hover_accent.unwrap_or(accent)
                        } else {
                            accent
                        }
                    }
                };
                let eff_bg = er.resolved_bg(None).map(to_iced_color);
                let bg = if checked {
                    let base = eff_bg.unwrap_or(eff_accent);
                    if disabled {
                        Color { a: base.a * 0.5, ..base }
                    } else {
                        base
                    }
                } else {
                    eff_bg.unwrap_or(unchecked_bg)
                };
                let bcol = er
                    .resolved_border_color(None)
                    .map(to_iced_color)
                    .unwrap_or_else(|| if checked { eff_accent } else { border_color });
                let eff_bw = er.uniform_border_width().unwrap_or(bw);
                let eff_rad = if er.has_border_radius() {
                    corners_to_radius(er.resolved_border_radius())
                } else {
                    radius
                };
                let eff_tc = er.resolved_text_color(None).map(to_iced_color).or(text_color);
                checkbox::Style {
                    background: Background::Color(bg),
                    icon_color: Color::WHITE,
                    border: Border {
                        radius: eff_rad,
                        width: eff_bw,
                        color: bcol,
                    },
                    text_color: eff_tc,
                }
            })
    } else {
        cb.size(size)
            .text_shaping(text::Shaping::Advanced)
            .style(move |_theme: &Theme, status| {
                let (checked, hovered, disabled) = match status {
                    checkbox::Status::Active { is_checked } => (is_checked, false, false),
                    checkbox::Status::Hovered { is_checked } => (is_checked, true, false),
                    checkbox::Status::Disabled { is_checked } => (is_checked, false, true),
                };
                let eff_accent = if hovered {
                    hover_accent.unwrap_or(accent)
                } else {
                    accent
                };
                let bg = if checked {
                    if disabled {
                        Color {
                            a: eff_accent.a * 0.5,
                            ..eff_accent
                        }
                    } else {
                        eff_accent
                    }
                } else {
                    unchecked_bg
                };
                let bcol = if checked { eff_accent } else { border_color };
                checkbox::Style {
                    background: Background::Color(bg),
                    icon_color: Color::WHITE,
                    border: Border {
                        radius,
                        width: bw,
                        color: bcol,
                    },
                    text_color,
                }
            })
    };

    if let Some(sz) = style.font_size() {
        styled = styled.text_size(sz);
    }
    if let Some(lh) = style.resolved_line_height() {
        let iced_lh = match (lh, style.font_size()) {
            (LineHeight::Relative(r), Some(sz)) => {
                text::LineHeight::Absolute(iced::Pixels((sz * r).round()))
            }
            _ => to_iced_line_height(lh),
        };
        styled = styled.text_line_height(iced_lh);
    }
    if let Some(font) = resolve_iced_font(style) {
        styled = styled.font(font);
    }
    if let Some(gap) = style.gap_x() {
        styled = styled.spacing(gap);
    }

    if control_needs_outer_wrapper(style, &state) || style.has_padding() {
        let mut outer = strip_control_surface_for_outer(style);
        if style.has_padding() {
            outer.hot.pad = style.hot().pad;
            outer.recompute_features();
        }
        wrap_in_styled_container_with_state(
            styled.into(),
            &outer.as_style_ref(),
            None,
            None,
            false,
            false,
            state,
            false,
        )
    } else {
        styled.into()
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for Checkbox<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: checkbox::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as checkbox::Catalog>::Class<'a>: From<checkbox::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_checkbox(self, &style, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_checkbox(self, &style, state)
    }
}

/// Applies ISS styling directly onto a native `iced::widget::Container` (zero extra wrapper on
/// `FeatureFlags::NONE`, full `IssBox`/`IssSelectorBox` fallback when advanced features are used).
fn style_native_container<'a, Message, Theme, Renderer>(
    mut c: Container<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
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
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let container_features = FeatureFlags(style.features().0 & FeatureFlags::CONTAINER_MASK);
    let align_x = match style.justify_content() {
        Some(JustifyContent::Center) => Some(alignment::Horizontal::Center),
        Some(JustifyContent::End) => Some(alignment::Horizontal::Right),
        _ => None,
    };
    let align_y = match style.align_items() {
        Some(AlignItems::Center) => Some(alignment::Vertical::Center),
        Some(AlignItems::End) => Some(alignment::Vertical::Bottom),
        _ => None,
    };
    let eff_features = if align_x.is_none() && align_y.is_none() {
        container_features.without(FeatureFlags::HAS_ALIGN_SNAP)
    } else {
        container_features
    };
    let has_hover = !style.variants().is_empty()
        && style
            .variants()
            .iter()
            .any(|v| v.key.contains(VariantKey::HOVER));
    if state.is_empty()
        && !style.has_selector_features()
        && eff_features.is_none()
        && !has_hover
    {
        let (width, height, _) = resolve_box_lengths(style);
        let max_width = match style.effective_max_width() {
            Some(IssLength::Px(mw)) => mw,
            Some(IssLength::Ch(ch)) => ch * 8.0,
            _ => f32::INFINITY,
        };
        c = c
            .padding(effective_padding(style))
            .width(width)
            .height(height);
        if max_width.is_finite() {
            c = c.max_width(max_width);
        }
        if let Some(ax) = align_x {
            c = c.align_x(ax);
        }
        if let Some(ay) = align_y {
            c = c.align_y(ay);
        }
        let bg = style.resolved_bg(None).map(to_iced_color);
        let bw = style.uniform_border_width().unwrap_or(0.0);
        let border_color = if bw > 0.0 {
            resolve_border_color(style)
        } else {
            Color::TRANSPARENT
        };
        let shadow = match style.shadow() {
            Some(sh) => to_iced_shadow(sh, style.opacity()),
            None => Shadow::default(),
        };
        let text_color = style.resolved_text_color(None).map(to_iced_color);
        let has_visual = bg.is_some()
            || (bw > 0.0 && border_color.a > 0.0)
            || shadow.color.a > 0.0
            || text_color.is_some();
        if has_visual {
            let border_radius = style.resolved_border_radius();
            c = c.style(move |_theme: &Theme| {
                if current_z_pass().is_some_and(|z| z != 0) {
                    return container::Style::default();
                }
                let eff_r = match current_child_clamp_radius() {
                    Some(clamped) => [
                        border_radius[0].max(clamped[0]),
                        border_radius[1].max(clamped[1]),
                        border_radius[2].max(clamped[2]),
                        border_radius[3].max(clamped[3]),
                    ],
                    None => border_radius,
                };
                container::Style {
                    text_color,
                    background: bg.map(Background::Color),
                    border: Border {
                        color: border_color,
                        width: bw,
                        radius: corners_to_radius(eff_r),
                    },
                    shadow,
                }
            });
        }
        return c.into();
    }
    wrap_in_styled_container_with_state(
        c.into(),
        style,
        align_x,
        align_y,
        false,
        false,
        state,
        false,
    )
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for Container<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_container(self, &style, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_container(self, &style, state)
    }
}

/// Applies scrollbar + container ISS styling directly onto a native `iced::widget::Scrollable`.
fn style_native_scrollable<'a, Message, Theme, Renderer>(
    mut scroller: Scrollable<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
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
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let sb_snap = ScrollbarStyleSnapshot::from_style(style);
    if sb_snap.has_custom_styling
        || matches!(style.overflow_x(), Some(Overflow::Auto | Overflow::Scroll))
        || matches!(style.overflow_y(), Some(Overflow::Auto | Overflow::Scroll))
    {
        let scroll_x = matches!(style.overflow_x(), Some(Overflow::Auto | Overflow::Scroll));
        let scroll_y = matches!(style.overflow_y(), Some(Overflow::Auto | Overflow::Scroll))
            || !scroll_x;
        let bar = sb_snap.scrollbar();
        let dir = match (scroll_x, scroll_y) {
            (true, true) => scrollable::Direction::Both {
                vertical: bar,
                horizontal: bar,
            },
            (true, false) => scrollable::Direction::Horizontal(bar),
            _ => scrollable::Direction::Vertical(bar),
        };
        scroller = scroller
            .direction(dir)
            .style(move |_theme: &Theme, status| sb_snap.to_iced_style(status));
    }

    let needs_outer = !state.is_empty()
        || style.has_selector_features()
        || style.has_padding()
        || style.has_margin()
        || style.bg().is_some()
        || style.has_border()
        || style.has_border_radius()
        || style.shadow().is_some()
        || (style.features().0
            & FeatureFlags::CONTAINER_MASK
            & !FeatureFlags::HAS_CLIP_OR_SCROLL.0
            & !FeatureFlags::HAS_INTERACTIVITY.0)
            != 0;
    if needs_outer {
        let mut outer = style.clone().into_owned();
        outer.hot.flags.set_overflow_x(Some(Overflow::Hidden));
        outer.hot.flags.set_overflow_y(Some(Overflow::Hidden));
        outer.recompute_features();
        let (w, h, _) = resolve_box_lengths(style);
        if !matches!(w, Length::Shrink) {
            scroller = scroller.width(Length::Fill);
        }
        if !matches!(h, Length::Shrink) {
            scroller = scroller.height(Length::Fill);
        }
        wrap_in_styled_container_with_state(
            scroller.into(),
            &outer.as_style_ref(),
            None,
            None,
            false,
            false,
            state,
            false,
        )
    } else {
        let (w, h, _) = resolve_box_lengths(style);
        if style.effective_width().is_some() {
            scroller = scroller.width(w);
        }
        if style.effective_height().is_some() {
            scroller = scroller.height(h);
        }
        scroller.into()
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for Scrollable<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_scrollable(self, &style, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_scrollable(self, &style, state)
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer> for Svg<'a, Theme>
where
    Message: 'a,
    Theme: iced_svg::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as iced_svg::Catalog>::Class<'a>: From<iced_svg::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::svg::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        self.tw_state(classes, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        mut self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        if style.is_hidden() || style.is_sr_only() {
            return IssHidden::new().into();
        }
        let (w, h, _) = resolve_box_lengths(&style);
        if style.effective_width().is_some() {
            self = self.width(w);
        }
        if style.effective_height().is_some() {
            self = self.height(h);
        }
        if let Some(fit) = style.object_fit() {
            self = self.content_fit(match fit {
                ObjectFit::Contain => ContentFit::Contain,
                ObjectFit::Cover => ContentFit::Cover,
                ObjectFit::Fill => ContentFit::Fill,
                ObjectFit::None => ContentFit::None,
                ObjectFit::ScaleDown => ContentFit::ScaleDown,
            });
        }
        if let Some(op) = style.opacity() {
            self = self.opacity(op.clamp(0.0, 1.0));
        }
        let tint = match style.svg_fill() {
            Some(SvgPaint::Color(c)) => Some(to_iced_color(c)),
            Some(SvgPaint::Current) => style.text_color().map(to_iced_color),
            _ => style.text_color().map(to_iced_color),
        };
        if let Some(color) = tint {
            self = self.style(move |_theme: &Theme, _status| iced_svg::Style { color: Some(color) });
        }
        if control_needs_outer_wrapper(&style, &state)
            || style.has_padding()
            || style.bg().is_some()
            || style.has_border()
            || style.has_border_radius()
        {
            wrap_in_styled_container_with_state(
                self.into(),
                &style,
                None,
                None,
                false,
                false,
                state,
                false,
            )
        } else {
            self.into()
        }
    }
}

macro_rules! impl_tw_ext_wrap {
    ($($ty:ty),* $(,)?) => {
        $(
            impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer> for $ty
            where
                Message: 'a,
                Theme: container::Catalog + scrollable::Catalog + 'a,
                <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
                <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
                Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
            {
                fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
                    box_tw(self, classes)
                }

                fn tw_state<'s>(
                    self,
                    classes: impl IntoIss<'s>,
                    state: IssNodeState,
                ) -> Element<'a, Message, Theme, Renderer> {
                    box_tw_state(self, classes, state)
                }
            }
        )*
    };
}

impl_tw_ext_wrap!(
    Element<'a, Message, Theme, Renderer>,
    Row<'a, Message, Theme, Renderer>,
    Column<'a, Message, Theme, Renderer>,
    Stack<'a, Message, Theme, Renderer>,
    Space,
    crate::IssBox<'a, Message, Theme, Renderer>,
    crate::IssFlex<'a, Message, Theme, Renderer>,
    crate::IssGrid<'a, Message, Theme, Renderer>,
    crate::IssSvg,
    crate::IssImage,
);

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for IssText<'a, Theme, Renderer>
where
    Message: 'a,
    Theme: text::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as text::Catalog>::Class<'a>: From<text::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        box_tw(self, classes)
    }

    fn tw_state<'s>(
        self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        box_tw_state(self, classes, state)
    }
}
