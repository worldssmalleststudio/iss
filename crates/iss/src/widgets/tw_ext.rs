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

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::alignment;
use iced::font::Font;
use iced::widget::{
    button, checkbox, container, image as iced_widget_image, scrollable, svg as iced_svg, text,
    text_input, Button, Checkbox, Column, Container, Row, Scrollable, Space, Stack, Svg, Text,
    TextInput,
};
use iced::{event, mouse, ContentFit, Element, Event, Length, Padding, Point, Rectangle, Size, Vector};

use iss_core::*;

use crate::interactivity::{
    apply_checkbox_style, apply_scrollable_style, strip_scroll_overflow_for_outer,
};
use crate::layout_m5::IssHidden;
use crate::selector_ctx::IssNodeState;
use crate::typography::{
    resolve_fast_wrapping, resolve_horizontal_align, resolve_iced_font, IssText,
};
use crate::{to_iced_color, to_iced_line_height, IntoIss};
use super::container::{
    apply_native_container_fast, box_tw, box_tw_state, effective_padding, resolve_box_lengths,
    wrap_in_styled_container_with_state,
};
use super::text_and_controls::{apply_input_style, InteractiveSnapshot};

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
        || f.contains(FeatureFlags::HAS_ASPECT_OR_SIZED)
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
                    | StyleOp::ScaleZ(_)
                    | StyleOp::Scale3d
                    | StyleOp::ScaleNone
                    | StyleOp::Rotate(_)
                    | StyleOp::RotateX(_)
                    | StyleOp::RotateY(_)
                    | StyleOp::RotateZ(_)
                    | StyleOp::RotateNone
                    | StyleOp::Translate(_)
                    | StyleOp::TranslateX(_)
                    | StyleOp::TranslateY(_)
                    | StyleOp::TranslateZ(_)
                    | StyleOp::Translate3d
                    | StyleOp::TranslateNone
                    | StyleOp::Skew(_)
                    | StyleOp::SkewX(_)
                    | StyleOp::SkewY(_)
                    | StyleOp::Zoom(_)
                    | StyleOp::ZoomNormal
                    | StyleOp::RingWidth(_)
                    | StyleOp::RingColor(_)
                    | StyleOp::RingInset
                    | StyleOp::InsetRingWidth(_)
                    | StyleOp::InsetRingColor(_)
                    | StyleOp::OutlineWidth(_)
                    | StyleOp::OutlineColor(_)
                    | StyleOp::OutlineStyle(_)
                    | StyleOp::OutlineOffset(_)
                    | StyleOp::Margin { .. }
                    | StyleOp::MarginLogical { .. }
                    | StyleOp::FilterBlur(_)
                    | StyleOp::FilterBrightness(_)
                    | StyleOp::FilterContrast(_)
                    | StyleOp::FilterGrayscale(_)
                    | StyleOp::FilterSaturate(_)
                    | StyleOp::FilterHueRotate(_)
                    | StyleOp::FilterInvert(_)
                    | StyleOp::FilterSepia(_)
                    | StyleOp::BackdropBlur(_)
                    | StyleOp::BackdropBrightness(_)
                    | StyleOp::BackdropContrast(_)
            ) {
                return true;
            }
        }
    }
    false
}

/// Returns `true` if `op` is a control-surface property already owned by a native Iced widget
/// (`Button`, `TextInput`, `Checkbox`) and therefore must be stripped from its outer wrapper
/// (across base, `variants`, and `extended_variants`) so the outer box never paints a duplicate
/// or square surface behind the rounded native control on state transitions.
#[inline]
fn is_control_surface_op(op: &StyleOp, strip_pad: bool) -> bool {
    match op {
        StyleOp::Bg(_)
        | StyleOp::BgColorKeyword(_)
        | StyleOp::BorderColor(_)
        | StyleOp::BorderSideColor { .. }
        | StyleOp::BorderSideColorLogical { .. }
        | StyleOp::BorderSideColorKeyword { .. }
        | StyleOp::BorderSideColorKeywordLogical { .. }
        | StyleOp::BorderColorKeyword(_)
        | StyleOp::BorderWidth { .. }
        | StyleOp::BorderWidthLogical { .. }
        | StyleOp::BorderStyle(_)
        | StyleOp::Shadow(_)
        | StyleOp::ShadowColor(_)
        | StyleOp::ShadowAlpha(_)
        | StyleOp::ShadowCustom(_)
        | StyleOp::Opacity(_)
        | StyleOp::Width(_)
        | StyleOp::Height(_)
        | StyleOp::InlineSize(_)
        | StyleOp::BlockSize(_)
        | StyleOp::TextColor(_)
        | StyleOp::TextColorKeyword(_)
        | StyleOp::AccentColor(_)
        | StyleOp::CaretColor(_) => true,
        StyleOp::Pad { .. } | StyleOp::PadLogical { .. } => strip_pad,
        _ => false,
    }
}

/// Returns `true` if a theme-variable binding targets a control-surface property owned by the
/// native widget rather than the outer wrapper.
#[inline]
fn is_control_surface_theme_target(target: ThemeVarTarget, strip_pad: bool) -> bool {
    match target {
        ThemeVarTarget::Bg
        | ThemeVarTarget::TextColor
        | ThemeVarTarget::BorderColor
        | ThemeVarTarget::BorderSideColor
        | ThemeVarTarget::BorderSideColorLogical
        | ThemeVarTarget::BorderWidth
        | ThemeVarTarget::BorderWidthLogical
        | ThemeVarTarget::ShadowColor
        | ThemeVarTarget::BoxShadow
        | ThemeVarTarget::Width
        | ThemeVarTarget::Height
        | ThemeVarTarget::InlineSize
        | ThemeVarTarget::BlockSize
        | ThemeVarTarget::AccentColor
        | ThemeVarTarget::CaretColor => true,
        ThemeVarTarget::Pad | ThemeVarTarget::PadLogical => strip_pad,
        _ => false,
    }
}

/// Builds an outer-only `IssStyle` stripping base AND conditional/variant surface properties
/// already rendered by the native widget (`bg`, `border`, `shadow`, `opacity`, `width`/`height`,
/// and optionally `pad`) while **preserving `border_radius`** (plus `outline`, `ring`, `transform`,
/// `cursor`, `margin`, `backdrop-filter`, `markers`, and `::before`/`::after`) so outer rings,
/// outlines, and clips follow the control's rounded corners without painting a ghost surface.
pub(crate) fn strip_control_surface_for_outer(style: &StyleRef<'_>, keep_pad: bool) -> IssStyle {
    let strip_pad = !keep_pad;
    let mut outer = style.clone().into_owned();
    if strip_pad {
        outer.hot.pad = [OptF32::NONE; 4];
    }
    outer.hot.border_width = [OptF32::NONE; 4];
    // Preserve `outer.hot.border_radius` so outer `outline-*`, `ring-*`, `backdrop-blur-*`,
    // and rounded clipping match the native control's rounded corners.
    outer.hot.flags.set_has_bg(false);
    outer.hot.flags.set_has_border_color(false);
    outer.hot.flags.set_shadow(None);
    outer.hot.opacity = OptF32::NONE;
    outer.hot.width = None;
    outer.hot.height = None;
    if outer.cold.border_ref().is_some() {
        let bo = outer.cold.make_mut_border();
        bo.side_color_meta = 0;
        bo.border_color_keyword = None;
        bo.border_style = None;
    }
    if outer.cold.effects_ref().is_some() {
        let ef = outer.cold.make_mut_effects();
        ef.outer_shadow_custom = CompactShadow::ZERO;
    }
    outer.variants.retain_ops(
        |op| !is_control_surface_op(op, strip_pad),
        |b| !is_control_surface_theme_target(b.target, strip_pad),
    );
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

/// Resolves horizontal and vertical child alignment for buttons (`Button::tw` and `button_tw`)
/// honoring Tailwind flex alignment (`flex`, `flex-col`, `items-*`, `justify-*`, `place-items-*`)
/// and `text-center`/`text-right`/`text-end` fallbacks.
pub(crate) fn resolve_button_alignment(
    style: &StyleRef<'_>,
) -> (Option<alignment::Horizontal>, Option<alignment::Vertical>) {
    let is_col = matches!(
        style.flex_direction(),
        Some(FlexDirection::Col | FlexDirection::ColReverse)
    );
    let align_x = if is_col {
        match style.align_items() {
            Some(AlignItems::Center) => Some(alignment::Horizontal::Center),
            Some(AlignItems::End) => Some(alignment::Horizontal::Right),
            Some(AlignItems::Start) => Some(alignment::Horizontal::Left),
            _ => None,
        }
    } else {
        match style.justify_content() {
            Some(JustifyContent::Center | JustifyContent::Around | JustifyContent::Evenly) => {
                Some(alignment::Horizontal::Center)
            }
            Some(JustifyContent::End) => Some(alignment::Horizontal::Right),
            Some(JustifyContent::Start) => Some(alignment::Horizontal::Left),
            _ => None,
        }
    }
    .or_else(|| match style.justify_items() {
        Some(JustifyItems::Center) => Some(alignment::Horizontal::Center),
        Some(JustifyItems::End) => Some(alignment::Horizontal::Right),
        _ => None,
    })
    .or_else(|| match style.text_align() {
        Some(TextAlign::Center) => Some(alignment::Horizontal::Center),
        Some(TextAlign::Right | TextAlign::End) => Some(alignment::Horizontal::Right),
        _ => None,
    });
    let align_y = if is_col {
        match style.justify_content() {
            Some(JustifyContent::Center | JustifyContent::Around | JustifyContent::Evenly) => {
                Some(alignment::Vertical::Center)
            }
            Some(JustifyContent::End) => Some(alignment::Vertical::Bottom),
            Some(JustifyContent::Start) => Some(alignment::Vertical::Top),
            _ => None,
        }
    } else {
        match style.align_items() {
            Some(AlignItems::Center) => Some(alignment::Vertical::Center),
            Some(AlignItems::End) => Some(alignment::Vertical::Bottom),
            Some(AlignItems::Start) => Some(alignment::Vertical::Top),
            _ => None,
        }
    };
    (align_x, align_y)
}

/// Zero-tree-overhead wrapper around native `iced::widget::Button` that:
/// 1. Applies padding deterministically in one place (never leaking Iced's `DEFAULT_PADDING`).
/// 2. Passes loose `(0, 0)` min limits to the button's child (matching `Container` and CSS
///    `<button>`) so fixed-size children such as `svg_tw(..., tw!("w-[16px] h-[16px]"))` never
///    stretch up to the button's fixed dimensions (`w-10 h-10`), while `w-full`/`h-full` children
///    still fill the inner content area.
/// 3. Positions the child inside the button's padded content box using Tailwind `items-*`,
///    `justify-*`, `place-items-*`, and `text-*` alignment snapped to integer pixels.
struct IssAlignedButton<'a, Message, Theme, Renderer>
where
    Theme: button::Catalog,
    Renderer: iced::advanced::Renderer,
{
    inner: Button<'a, Message, Theme, Renderer>,
    width: Length,
    height: Length,
    padding: Padding,
    align_x: Option<alignment::Horizontal>,
    align_y: Option<alignment::Vertical>,
}

impl<'a, Message, Theme, Renderer> IssAlignedButton<'a, Message, Theme, Renderer>
where
    Theme: button::Catalog,
    Renderer: iced::advanced::Renderer,
{
    #[inline]
    fn new(
        inner: Button<'a, Message, Theme, Renderer>,
        width: Length,
        height: Length,
        padding: Padding,
        align_x: Option<alignment::Horizontal>,
        align_y: Option<alignment::Vertical>,
    ) -> Self {
        Self {
            inner: inner
                .width(Length::Shrink)
                .height(Length::Shrink)
                .padding(Padding::ZERO),
            width,
            height,
            padding,
            align_x,
            align_y,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssAlignedButton<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: button::Catalog + 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    #[inline]
    fn tag(&self) -> tree::Tag {
        <Button<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::tag(&self.inner)
    }

    #[inline]
    fn state(&self) -> tree::State {
        <Button<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::state(
            &self.inner,
        )
    }

    #[inline]
    fn children(&self) -> Vec<Tree> {
        <Button<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::children(
            &self.inner,
        )
    }

    #[inline]
    fn diff(&self, tree: &mut Tree) {
        <Button<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::diff(
            &self.inner,
            tree,
        );
    }

    #[inline]
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    #[inline]
    fn size_hint(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let limits = limits.width(self.width).height(self.height);
        let pad = self.padding;
        let pad_h = pad.left + pad.right;
        let pad_v = pad.top + pad.bottom;

        // Pass loose `(0, 0)` min limits with padded max bounds so fixed-size children like
        // `svg_tw(..., tw!("w-[16px] h-[16px]"))` keep their intrinsic/fixed size instead of
        // stretching to `w-10 h-10`, while `w-full`/`h-full` children still fill the inner box.
        let inner_max = limits.shrink(Size::new(pad_h, pad_v)).max();
        let content_limits = layout::Limits::new(Size::ZERO, inner_max);

        let btn_node =
            <Button<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::layout(
                &self.inner,
                tree,
                renderer,
                &content_limits,
            );

        let Some(content_node) = btn_node.children().first().cloned() else {
            let size = limits.resolve(self.width, self.height, Size::new(pad_h, pad_v));
            return layout::Node::new(size);
        };

        let csize = content_node.size();
        let intrinsic = Size::new(csize.width + pad_h, csize.height + pad_v);
        let total_size = limits.resolve(self.width, self.height, intrinsic);

        let avail_w = total_size.width - pad_h;
        let avail_h = total_size.height - pad_v;

        let x = if avail_w >= csize.width {
            let dx = match self.align_x {
                Some(alignment::Horizontal::Center) => ((avail_w - csize.width) * 0.5).round(),
                Some(alignment::Horizontal::Right) => (avail_w - csize.width).round(),
                _ => 0.0,
            };
            pad.left + dx.max(0.0)
        } else {
            match self.align_x {
                Some(alignment::Horizontal::Center) => {
                    ((total_size.width - csize.width) * 0.5).round().max(0.0)
                }
                Some(alignment::Horizontal::Right) => {
                    (total_size.width - pad.right - csize.width).round().max(0.0)
                }
                _ => pad.fit(csize, total_size).left,
            }
        };

        let y = if avail_h >= csize.height {
            let dy = match self.align_y {
                Some(alignment::Vertical::Center) => ((avail_h - csize.height) * 0.5).round(),
                Some(alignment::Vertical::Bottom) => (avail_h - csize.height).round(),
                _ => 0.0,
            };
            pad.top + dy.max(0.0)
        } else {
            match self.align_y {
                Some(alignment::Vertical::Center) => {
                    ((total_size.height - csize.height) * 0.5).round().max(0.0)
                }
                Some(alignment::Vertical::Bottom) => {
                    (total_size.height - pad.bottom - csize.height).round().max(0.0)
                }
                _ => pad.fit(csize, total_size).top,
            }
        };

        let moved = content_node.move_to(Point::new(x, y));
        layout::Node::with_children(total_size, vec![moved])
    }

    #[inline]
    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        <Button<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::operate(
            &self.inner,
            tree,
            layout,
            renderer,
            operation,
        );
    }

    #[inline]
    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        <Button<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::on_event(
            &mut self.inner,
            tree,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        )
    }

    #[inline]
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
        <Button<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
            &self.inner,
            tree,
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    #[inline]
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        <Button<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::mouse_interaction(
            &self.inner,
            tree,
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    #[inline]
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        <Button<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::overlay(
            &mut self.inner,
            tree,
            layout,
            renderer,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<IssAlignedButton<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: button::Catalog + 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    #[inline]
    fn from(btn: IssAlignedButton<'a, Message, Theme, Renderer>) -> Self {
        Element::new(btn)
    }
}

/// Shared finalizer for `Button::tw` (both static and selector/theme paths), guaranteeing one
/// deterministic padding, alignment, sizing, and outer-wrapper path regardless of `hover:` or
/// dynamic variants.
fn finish_styled_button<'a, Message, Theme, Renderer>(
    mut btn: Button<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
    force_outer: bool,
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
    let (width, height, needs_sized) = resolve_box_lengths(style);
    let pad = effective_padding(style);
    let (align_x, align_y) = resolve_button_alignment(style);
    if style.is_clipped() {
        btn = btn.clip(true);
    }
    let aligned: Element<'a, Message, Theme, Renderer> =
        IssAlignedButton::new(btn, width, height, pad, align_x, align_y).into();

    if force_outer || needs_sized || control_needs_outer_wrapper(style, &state) {
        let mut outer = strip_control_surface_for_outer(style, false);
        // Preserve non-content-box width/height on the outer wrapper so `IssBox::size()` and
        // `FlexGridItemMeta` (`has_explicit_width`/`has_explicit_height`) accurately reflect
        // `w-full`, `w-10 h-10`, and fractional widths (`w-1/2`) to parent `IssFlex`/`IssGrid`.
        if style.box_sizing() != Some(BoxSizing::Content) {
            outer.hot.width = style.effective_width();
            outer.hot.height = style.effective_height();
            outer.recompute_features();
        }
        wrap_in_styled_container_with_state(
            aligned,
            &outer.as_style_ref(),
            None,
            None,
            false,
            false,
            state,
            false,
        )
    } else {
        aligned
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
    let owned = style.clone().into_owned();
    let closure_state = state.clone();
    let styled = btn.style(move |_theme: &Theme, status| {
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
        InteractiveSnapshot::from_style(&eff.as_style_ref()).button_style(status)
    });
    finish_styled_button(styled, style, state, true)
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
        || !state.is_empty()
    {
        return style_native_button_selector(btn, style, state);
    }
    let snap = InteractiveSnapshot::from_style(style);
    let styled = btn.style(move |_theme: &Theme, status| snap.button_style(status));
    finish_styled_button(styled, style, state, false)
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
    let styled = apply_input_style(
        input,
        style,
        &state,
        state.flags().contains(NodeStateFlags::PLACEHOLDER_SHOWN),
    );

    if control_needs_outer_wrapper(style, &state) {
        let outer = strip_control_surface_for_outer(style, false);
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
    let styled = apply_checkbox_style(cb, style, &state);

    if control_needs_outer_wrapper(style, &state) || style.has_padding() {
        let outer = strip_control_surface_for_outer(style, true);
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
    c: Container<'a, Message, Theme, Renderer>,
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
    let has_interactive_variants = !style.variants().is_empty()
        && style.variants().iter().any(|v| v.key.has_states());
    if state.is_empty()
        && !style.has_selector_features()
        && !style.has_unresolved_dark()
        && !style.has_theme_tokens()
        && !style.has_before_or_after()
        && eff_features.is_none()
        && !has_interactive_variants
        && !crate::effects::needs_custom_outer_shadow(style.shadow(), style.cold_effects())
    {
        return apply_native_container_fast(
            c,
            style,
            align_x,
            align_y,
            false,
            style.has_border_radius(),
        );
    }
    // Reset native container padding before wrapping so `hover:` / outer-wrapper path never
    // stacks any pre-existing container padding on top of ISS `p-*` padding (matching the fast path).
    wrap_in_styled_container_with_state(
        c.padding(Padding::ZERO).into(),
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
    scroller: Scrollable<'a, Message, Theme, Renderer>,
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
    let mut scroller = apply_scrollable_style(scroller, style, false);

    let has_interactive_variants = !style.variants().is_empty()
        && style.variants().iter().any(|v| v.key.has_states());
    let needs_outer = !state.is_empty()
        || style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || style.has_before_or_after()
        || has_interactive_variants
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
        let outer = strip_scroll_overflow_for_outer(style, false);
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
