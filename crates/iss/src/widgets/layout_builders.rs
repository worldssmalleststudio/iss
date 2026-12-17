//! Styled layout widget constructors (`row_tw`, `col_tw`, `flex_tw`, `grid_tw`, `stack_tw`,
//! `flow_tw`, `image_tw`, `columns_tw`, and `inline_box_tw`).

use iced::font::Font;
use iced::widget::{container, image as iced_widget_image, scrollable, text};
use iced::{Color, Element, Length, Padding, Shadow, Size};

use iss_core::*;

use crate::decorators::IssStack;
use crate::flex_grid::{FlexGridItemMeta, IssFlex, IssFlexDivider, IssGrid};
use crate::iss_box::{IssBox, IssBoxConfig, IssBoxExtras, IssDynamicBoxTag, IssItemMeta, PosMode};
use crate::layout_m5::{is_hidden_element, IssFloatFlow, IssHidden, IssImage};
use crate::layout_widgets::{IssBoxDecoration, IssColumns};
use crate::selector_ctx::IssNodeState;
use crate::{to_iced_color, IntoIss};
use super::text_and_controls::text_tw;
use super::container::{
    build_flex_grid_meta, is_out_of_flow_position, resolve_box_lengths,
    user_padding, wrap_in_styled_container_with_state,
};

fn wrap_direct_children_if_needed<'a, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    style: &StyleRef<'_>,
) -> Vec<Element<'a, Message, Theme, Renderer>>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    if !style.has_direct_child_entries() {
        return children
            .into_iter()
            .filter(|c| !is_hidden_element(c))
            .collect();
    }
    children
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
}


pub(super) fn row_tw_impl<'a, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    style: &StyleRef<'_>,
    force_iss_box: bool,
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
    row_tw_impl_state(children, style, force_iss_box, IssNodeState::NONE)
}

fn row_tw_impl_state<'a, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    style: &StyleRef<'_>,
    force_iss_box: bool,
    forced_state: IssNodeState,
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
    if style.is_statically_hidden() {
        return IssHidden::new().into();
    }
    let children_vec = wrap_direct_children_if_needed(children, style);
    let has_fill_child = children_vec
        .iter()
        .any(|c| c.as_widget().size_hint().width.is_fill());

    let (box_w, box_h, _) = resolve_box_lengths(style);
    let pos = style.position();
    let outer_has_width = !matches!(box_w, Length::Shrink)
        || (is_out_of_flow_position(pos)
            && style.pos_left().is_some_and(IssOffset::is_definite)
            && style.pos_right().is_some_and(IssOffset::is_definite));
    let outer_has_height = !matches!(box_h, Length::Shrink)
        || (is_out_of_flow_position(pos)
            && style.pos_top().is_some_and(IssOffset::is_definite)
            && style.pos_bottom().is_some_and(IssOffset::is_definite));

    let gap_x = style.gap_x().unwrap_or(0.0);
    let gap_y = style.gap_y().unwrap_or(0.0);
    let space_x = style.space_x().unwrap_or(0.0);
    let space_x_rev = style.space_x_reverse();
    let justify = style.justify_content().unwrap_or(JustifyContent::Start);
    let divide_style = style.divide_style().unwrap_or(BorderStyle::Solid);
    let divider = if matches!(divide_style, BorderStyle::None | BorderStyle::Hidden) {
        None
    } else {
        style.divide_x().filter(|&w| w > 0.0).map(|w| IssFlexDivider {
            width: w,
            color: style.divide_color().map(to_iced_color),
            style: divide_style,
            reverse: style.divide_x_reverse(),
        })
    };

    let scroll_x = matches!(style.overflow_x(), Some(Overflow::Auto | Overflow::Scroll));
    let scroll_y = matches!(style.overflow_y(), Some(Overflow::Auto | Overflow::Scroll));
    let inner_width = if scroll_x {
        Length::Shrink
    } else if outer_has_width || has_fill_child {
        Length::Fill
    } else {
        Length::Shrink
    };
    let inner_height = if scroll_y {
        Length::Shrink
    } else if outer_has_height {
        Length::Fill
    } else {
        Length::Shrink
    };
    let dir = match style.flex_direction() {
        Some(FlexDirection::RowReverse) => FlexDirection::RowReverse,
        _ => FlexDirection::Row,
    };
    let wrap = style.flex_wrap().unwrap_or(FlexWrap::Nowrap);
    let align_content = style.align_content().unwrap_or(AlignContent::Normal);
    let align_items = style.align_items().unwrap_or(AlignItems::Stretch);
    // A non-flex (`block` / `inline-block` / `flow-root`) row lays its children out as
    // inline-level boxes in one CSS 2.2 Section 10.8 line box (`vertical-align`, strut).
    let inline_formatting = matches!(
        style.display(),
        Some(Display::Block | Display::InlineBlock | Display::Inline | Display::FlowRoot)
    )
    .then(|| crate::flex_grid::InlineFormatting {
        font_size: style.font_size(),
        line_height: style.resolved_line_height(),
    });

    let flex = IssFlex::new(
        children_vec,
        dir,
        wrap,
        gap_x,
        gap_y,
        justify,
        align_content,
        align_items,
        inner_width,
        inner_height,
    )
    .with_rtl_flipped(style.rtl_flipped())
    .with_inline_formatting(inline_formatting)
    .with_space_main(space_x, space_x_rev)
    .with_divider(divider)
    .with_surface_visual_hash(delegate_surface_visual_hash(style));
    wrap_in_styled_container_with_state(
        flex.into(),
        style,
        None,
        None,
        false,
        force_iss_box,
        forced_state,
        true,
    )
}

/// Computes a compact 64-bit visual fingerprint of the surface chrome (`bg-*`, `border-*`,
/// `rounded-*`, `shadow-*`, `text-*`, `opacity-*`, padding) painted by a styled `Container`
/// wrapping an `IssFlex` / `IssGrid` delegate (`row_tw` / `col_tw` / `flex_tw` / `grid_tw`),
/// because Iced 0.14's `Container` forwards `Widget::tag()`/`state()` directly to its inner
/// child.
#[inline]
fn delegate_surface_visual_hash(style: &StyleRef<'_>) -> u64 {
    let bg = style.resolved_bg(None);
    let bw = style.uniform_border_width().unwrap_or(0.0);
    let bc = (bw > 0.0).then(|| style.resolved_border_color(None));
    let tc = style.resolved_text_color(None);
    let sh = style.shadow();
    let rad = style.authored_border_radius().resolve_px_only().to_array();
    let op = style.opacity();
    if bg.is_none() && bw <= 0.0 && tc.is_none() && sh.is_none() && op.is_none() {
        return 0;
    }
    let mix = |acc: u64, v: u64| {
        acc.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(v ^ (v >> 30))
    };
    let mut h: u64 = 0xDE1E_6A7E_u64;
    if let Some(c) = bg {
        h = mix(h, 1);
        h = mix(h, u64::from(u32::from_le_bytes([c.r, c.g, c.b, c.a])));
    } else {
        h = mix(h, 0);
    }
    h = mix(h, u64::from(bw.to_bits()));
    if let Some(Some(c)) = bc {
        h = mix(h, 2);
        h = mix(h, u64::from(u32::from_le_bytes([c.r, c.g, c.b, c.a])));
    } else {
        h = mix(h, u64::from(bc.is_some()));
    }
    if let Some(c) = tc {
        h = mix(h, 3);
        h = mix(h, u64::from(u32::from_le_bytes([c.r, c.g, c.b, c.a])));
    } else {
        h = mix(h, 0);
    }
    h = mix(h, sh.map_or(0, |p| (p as u64) + 1));
    for r in rad {
        h = mix(h, u64::from(r.to_bits()));
    }
    h = mix(h, op.map_or(0, |o| u64::from(o.to_bits()) | (1u64 << 32)));
    if h == 0 { 1 } else { h }
}

/// Creates a Tailwind-styled horizontal flex container (`flex-row` / `flex-row-reverse`).
pub fn row_tw<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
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
    row_tw_impl_state(children, &classes.into_iss(), false, IssNodeState::NONE)
}

/// Like [`row_tw`], with an explicit deterministic [`IssNodeState`].
pub fn row_tw_state<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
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
    row_tw_impl_state(children, &classes.into_iss(), false, state)
}

pub(super) fn col_tw_impl<'a, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    style: &StyleRef<'_>,
    force_iss_box: bool,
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
    col_tw_impl_state(children, style, force_iss_box, IssNodeState::NONE)
}

fn col_tw_impl_state<'a, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    style: &StyleRef<'_>,
    force_iss_box: bool,
    forced_state: IssNodeState,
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
    if style.is_statically_hidden() {
        return IssHidden::new().into();
    }
    let children_vec = wrap_direct_children_if_needed(children, style);
    let has_fill_child = children_vec
        .iter()
        .any(|c| c.as_widget().size_hint().height.is_fill());

    let (box_w, box_h, _) = resolve_box_lengths(style);
    let pos = style.position();
    let outer_has_width = !matches!(box_w, Length::Shrink)
        || (is_out_of_flow_position(pos)
            && style.pos_left().is_some_and(IssOffset::is_definite)
            && style.pos_right().is_some_and(IssOffset::is_definite));
    let outer_has_height = !matches!(box_h, Length::Shrink)
        || (is_out_of_flow_position(pos)
            && style.pos_top().is_some_and(IssOffset::is_definite)
            && style.pos_bottom().is_some_and(IssOffset::is_definite));

    let gap_x = style.gap_x().unwrap_or(0.0);
    let gap_y = style.gap_y().unwrap_or(0.0);
    let space_y = style.space_y().unwrap_or(0.0);
    let space_y_rev = style.space_y_reverse();
    let justify = style.justify_content().unwrap_or(JustifyContent::Start);
    let divide_style = style.divide_style().unwrap_or(BorderStyle::Solid);
    let divider = if matches!(divide_style, BorderStyle::None | BorderStyle::Hidden) {
        None
    } else {
        style.divide_y().filter(|&w| w > 0.0).map(|w| IssFlexDivider {
            width: w,
            color: style.divide_color().map(to_iced_color),
            style: divide_style,
            reverse: style.divide_y_reverse(),
        })
    };

    let scroll_x = matches!(style.overflow_x(), Some(Overflow::Auto | Overflow::Scroll));
    let scroll_y = matches!(style.overflow_y(), Some(Overflow::Auto | Overflow::Scroll));
    let inner_width = if scroll_x {
        Length::Shrink
    } else if outer_has_width {
        Length::Fill
    } else {
        Length::Shrink
    };
    let inner_height = if scroll_y {
        Length::Shrink
    } else if outer_has_height || has_fill_child {
        Length::Fill
    } else {
        Length::Shrink
    };
    let dir = match style.flex_direction() {
        Some(FlexDirection::ColReverse) => FlexDirection::ColReverse,
        _ => FlexDirection::Col,
    };
    let wrap = style.flex_wrap().unwrap_or(FlexWrap::Nowrap);
    let align_content = style.align_content().unwrap_or(AlignContent::Normal);
    let align_items = style.align_items().unwrap_or(AlignItems::Stretch);

    let is_block_auto_width = matches!(style.effective_width(), None | Some(IssLength::Auto))
        && !matches!(
            style.display(),
            Some(
                Display::InlineFlex
                    | Display::Inline
                    | Display::InlineBlock
                    | Display::InlineGrid
            )
        )
        && !matches!(
            style.float(),
            Some(Float::Left | Float::Right | Float::Start | Float::End)
        )
        && !is_out_of_flow_position(pos)
        && !scroll_x;

    let flex = IssFlex::new(
        children_vec,
        dir,
        wrap,
        gap_x,
        gap_y,
        justify,
        align_content,
        align_items,
        inner_width,
        inner_height,
    )
    .with_rtl_flipped(style.rtl_flipped())
    .with_block_auto_width(is_block_auto_width)
    .with_space_main(space_y, space_y_rev)
    .with_divider(divider)
    .with_surface_visual_hash(delegate_surface_visual_hash(style));
    // Vertical flex delegates with definite width and auto height must preserve parent tight
    // `limits.min().height` (e.g. stretched inside a fixed-height `box_tw` or `row_tw`) instead
    // of letting native `Container::layout` erase `min_height` via `limits.loose()`.
    let need_tight_height_box = force_iss_box || (!outer_has_height && outer_has_width);
    wrap_in_styled_container_with_state(
        flex.into(),
        style,
        None,
        None,
        false,
        need_tight_height_box,
        forced_state,
        true,
    )
}

/// Creates a Tailwind-styled vertical flex container (`flex-col` / `flex-col-reverse`).
pub fn col_tw<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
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
    col_tw_impl_state(children, &classes.into_iss(), false, IssNodeState::NONE)
}

/// Like [`col_tw`], with an explicit deterministic [`IssNodeState`].
pub fn col_tw_state<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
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
    col_tw_impl_state(children, &classes.into_iss(), false, state)
}

/// Creates a responsive flex container dispatching to [`row_tw`] or [`col_tw`].
pub fn flex_tw<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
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
    flex_tw_state(children, classes, IssNodeState::NONE)
}

/// Like [`flex_tw`], with an explicit deterministic [`IssNodeState`].
pub fn flex_tw_state<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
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
    let style = classes.into_iss();
    match style.flex_direction() {
        Some(FlexDirection::Col | FlexDirection::ColReverse) => {
            col_tw_impl_state(children, &style, false, state)
        }
        _ => row_tw_impl_state(children, &style, false, state),
    }
}

/// Creates a Tailwind-styled overlay stack (`relative`) supporting `absolute`, `inset-0`,
/// `top-*`, `right-*`, `bottom-*`, `left-*`, and `z-*` child layers.
pub fn stack_tw<'a, 's, Message, Theme, Renderer>(
    layers: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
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
    let layers_vec: Vec<Element<'a, Message, Theme, Renderer>> = layers
        .into_iter()
        .filter(|c| !is_hidden_element(c))
        .collect();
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

    let isolated =
        style.creates_stacking_context() || matches!(style.z_index(), Some(ZIndex::Value(_)));
    let stack = IssStack::new(layers_vec, user_padding(&style), inner_w, inner_h, isolated);
    wrap_in_styled_container_with_state(
        stack.into(),
        &style,
        None,
        None,
        true,
        true,
        IssNodeState::NONE,
        true,
    )
}

/// Creates a Tailwind-styled CSS Float/Clear Block Formatting Context (`flow_tw`).
pub fn flow_tw<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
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
    let children_vec: Vec<Element<'a, Message, Theme, Renderer>> = children
        .into_iter()
        .filter(|c| !is_hidden_element(c))
        .collect();
    let (_, box_h, _) = resolve_box_lengths(&style);
    let inner_h = if !matches!(box_h, Length::Shrink) {
        Length::Fill
    } else {
        Length::Shrink
    };
    let flow = IssFloatFlow::new(children_vec, Length::Fill, inner_h);
    wrap_in_styled_container_with_state(
        flow.into(),
        &style,
        None,
        None,
        false,
        false,
        IssNodeState::NONE,
        true,
    )
}

/// Creates a Tailwind-styled raster image widget (`image_tw`) supporting CSS `object-fit` and `object-position`.
pub fn image_tw<'a, 's, Message, Theme, Renderer>(
    handle: impl Into<iced_widget_image::Handle>,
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
    let (box_w, box_h, _) = resolve_box_lengths(&style);
    let has_ratio = matches!(style.aspect_ratio(), Some(AspectRatio::Ratio(_, _)));
    let inner_w = if !matches!(box_w, Length::Shrink) || has_ratio {
        Length::Fill
    } else {
        Length::Shrink
    };
    let inner_h = if !matches!(box_h, Length::Shrink) || has_ratio {
        Length::Fill
    } else {
        Length::Shrink
    };

    let fit = style.object_fit().unwrap_or(ObjectFit::Fill);
    let pos = style.object_position().unwrap_or(ObjectPosition::CENTER);
    let [pt, pr, pb, pl] = style.resolved_padding();
    let [bt, br, bb, bl] = style.effective_border_widths();
    // `wrap_in_styled_container_with_state` always routes `opacity < 1.0` through `IssBox`,
    // which composites the subtree at `style.opacity()` once on both `wgpu` and `tiny-skia`
    // (and propagates `FallbackOpacityGuard` on fallback renderers, which `IssImage::draw` reads).
    // Passing `1.0` here prevents squaring opacity (`0.5 * 0.5 = 0.25`) in pure-`wgpu` builds.
    let img = IssImage::new(handle.into(), fit, pos, 1.0, inner_w, inner_h)
        .with_border_radius(style.authored_border_radius())
        .with_box_insets([bt + pt, br + pr, bb + pb, bl + pl]);
    wrap_in_styled_container_with_state(
        img.into(),
        &style,
        None,
        None,
        false,
        false,
        IssNodeState::NONE,
        true,
    )
}

/// Creates a full W3C CSS 2D Grid container (`grid_tw`).
pub fn grid_tw<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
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
    grid_tw_state(children, classes, IssNodeState::NONE)
}

/// Like [`grid_tw`], with an explicit deterministic [`IssNodeState`].
pub fn grid_tw_state<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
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
    let style = classes.into_iss();
    if style.is_statically_hidden() {
        return IssHidden::new().into();
    }
    let children_vec = wrap_direct_children_if_needed(children, &style);

    let (box_w, box_h, _) = resolve_box_lengths(&style);
    let pos = style.position();
    let has_flex_grow = style.flex_grow().is_some_and(|g| g > 0.0);
    let outer_has_width = !matches!(box_w, Length::Shrink)
        || has_flex_grow
        || (is_out_of_flow_position(pos)
            && style.pos_left().is_some_and(IssOffset::is_definite)
            && style.pos_right().is_some_and(IssOffset::is_definite));
    let outer_has_height = !matches!(box_h, Length::Shrink)
        || (is_out_of_flow_position(pos)
            && style.pos_top().is_some_and(IssOffset::is_definite)
            && style.pos_bottom().is_some_and(IssOffset::is_definite));

    let inner_w = if style.display() == Some(Display::InlineGrid) && !outer_has_width {
        Length::Shrink
    } else {
        Length::Fill
    };
    let inner_h = if outer_has_height {
        Length::Fill
    } else {
        Length::Shrink
    };

    let computed = crate::frame_context::compute_style_live(&style, None);
    let grid = IssGrid::new(
        children_vec,
        match computed.layout.grid_template_columns {
            iss_core::values::ResolvedGridTemplate::None => None,
            other => Some(other),
        },
        match computed.layout.grid_template_rows {
            iss_core::values::ResolvedGridTemplate::None => None,
            other => Some(other),
        },
        style.grid_auto_flow().unwrap_or(GridAutoFlow::Row),
        style.grid_auto_columns().unwrap_or(GridTrack::Auto),
        style.grid_auto_rows().unwrap_or(GridTrack::Auto),
        style.gap_x().unwrap_or(0.0),
        style.gap_y().unwrap_or(0.0),
        style.justify_content().unwrap_or(JustifyContent::Normal),
        style.align_content().unwrap_or(AlignContent::Normal),
        style.justify_items().unwrap_or(JustifyItems::Stretch),
        style.align_items().unwrap_or(AlignItems::Stretch),
        inner_w,
        inner_h,
    )
    .with_explicit_gaps(style.gap_x().is_some(), style.gap_y().is_some())
    .with_surface_visual_hash(delegate_surface_visual_hash(&style));

    wrap_in_styled_container_with_state(
        grid.into(),
        &style,
        None,
        None,
        false,
        false,
        state,
        true,
    )
}

/// Creates a Tailwind-styled CSS Multi-column Layout container (`columns_tw`).
pub fn columns_tw<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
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
    let children_vec: Vec<Element<'a, Message, Theme, Renderer>> = children
        .into_iter()
        .filter(|c| !is_hidden_element(c))
        .collect();
    let cols_spec = style.columns().unwrap_or(Columns::Auto);
    let col_gap = style.gap_x().unwrap_or(16.0);
    let col_fill = style.column_fill().unwrap_or(ColumnFill::Balance);
    let col_rule = style.resolved_column_rule();
    let (_, box_h, _) = resolve_box_lengths(&style);
    let inner_h = if !matches!(box_h, Length::Shrink) {
        Length::Fill
    } else {
        Length::Shrink
    };

    let multicol = IssColumns::new(children_vec, cols_spec, col_gap, Length::Fill, inner_h)
        .with_column_fill(col_fill)
        .with_column_rule(col_rule);
    wrap_in_styled_container_with_state(
        multicol.into(),
        &style,
        None,
        None,
        false,
        false,
        IssNodeState::NONE,
        true,
    )
}

/// Creates a multi-line styled inline text box honoring CSS `box-decoration-break: clone | slice`.
pub fn inline_box_tw<'a, 's, Message, Theme, Renderer>(
    content: &'a str,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + text::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as text::Catalog>::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    let style = classes.into_iss();
    if style.is_statically_hidden() {
        return IssHidden::new().into();
    }
    let deco = crate::layout_widgets::InlineDecorationStyle::from_style(&style);
    let font_sz = style.font_size().unwrap_or(16.0);
    let line_h =
        crate::typography::shaper::resolve_line_height_px(style.resolved_line_height(), font_sz);
    let content_h = (font_sz * 1.21).round();

    let line_style = style
        .without_props_where(|p| {
            matches!(
                p,
                iss_core::schema::PropId::Width
                    | iss_core::schema::PropId::Height
                    | iss_core::schema::PropId::BoxDecorationBreak
                    | iss_core::schema::PropId::Display
                    | iss_core::schema::PropId::BackgroundColor
                    | iss_core::schema::PropId::BackgroundImage
                    | iss_core::schema::PropId::BorderTopWidth
                    | iss_core::schema::PropId::BorderRightWidth
                    | iss_core::schema::PropId::BorderBottomWidth
                    | iss_core::schema::PropId::BorderLeftWidth
                    | iss_core::schema::PropId::PaddingTop
                    | iss_core::schema::PropId::PaddingRight
                    | iss_core::schema::PropId::PaddingBottom
                    | iss_core::schema::PropId::PaddingLeft
                    | iss_core::schema::PropId::BoxShadow
            )
        })
        .with_base_value(iss_core::schema::PropValue::WhiteSpace(WhiteSpace::Nowrap))
        .with_base_value(iss_core::schema::PropValue::LineHeight(
            iss_core::values::LineHeightExpr::Length(iss_core::values::LengthExpr::Px(line_h)),
        ));

    let lines: Vec<Element<'a, Message, Theme, Renderer>> = content
        .split('\n')
        .map(|segment| text_tw(segment, &line_style).into())
        .collect();

    let text_align = style.text_align().unwrap_or(TextAlign::Left);
    let width = match style.effective_width() {
        Some(IssLength::Px(px)) => Length::Fixed(px),
        Some(IssLength::Ch(c)) => Length::Fixed(c * 8.0),
        Some(
            IssLength::Full
            | IssLength::Fraction(_, _)
            | IssLength::Percent(_)
            | IssLength::CalcLinear(_, _)
            | IssLength::Screen
            | IssLength::Svw
            | IssLength::Lvw
            | IssLength::Dvw
            | IssLength::Svh
            | IssLength::Lvh
            | IssLength::Dvh,
        ) => Length::Fill,
        Some(IssLength::Auto | IssLength::MinContent | IssLength::MaxContent | IssLength::FitContent)
        | None => Length::Shrink,
    };

    let elem: Element<'a, Message, Theme, Renderer> = IssBoxDecoration::from_decoration(
        lines,
        deco,
        line_h,
        content_h,
        text_align,
        width,
    )
    .into();

    let needs_outer = style.has_margin()
        || style.margin_x_auto()
        || style.has_flex_grid_item_meta()
        || is_out_of_flow_position(style.position());
    if !needs_outer {
        return elem;
    }

    let pos_mode = if is_out_of_flow_position(style.position()) {
        PosMode::Absolute
    } else {
        PosMode::None
    };
    let (z_index, z_explicit) = match style.z_index() {
        Some(ZIndex::Value(v)) => (v, true),
        Some(ZIndex::Auto) | None => (0, false),
    };
    let has_flex_grid = style.has_flex_grid_item_meta();
    let margin = style.resolved_margin();
    let hint = elem.as_widget().size();
    let computed = std::sync::Arc::new(crate::frame_context::compute_style_live(&style, None));
    let computed_tokens = std::sync::Arc::clone(&computed.tokens);
    let scroll_margin = [
        computed.interaction.scroll_margin.top.resolve_px(0.0),
        computed.interaction.scroll_margin.right.resolve_px(0.0),
        computed.interaction.scroll_margin.bottom.resolve_px(0.0),
        computed.interaction.scroll_margin.left.resolve_px(0.0),
    ];
    let (filter_chain, backdrop_filter_chain) = match computed.effects.as_deref() {
        Some(eff) => (eff.filters.clone(), eff.backdrop_filters.clone()),
        None => (
            iss_core::values::FilterChain::EMPTY,
            iss_core::values::FilterChain::EMPTY,
        ),
    };
    let has_backdrop_filter = !backdrop_filter_chain.is_empty();
    let inherited_typo =
        crate::frame_context::InheritedTypoFrame::from_computed(&style, &computed).map(Box::new);
    let cfg = IssBoxConfig {
        source_spec: style.clone().into_owned(),
        computed,
        width: hint.width,
        height: hint.height,
        max_width: f32::INFINITY,
        max_height: f32::INFINITY,
        border_pad: Padding::ZERO,
        user_pad: Padding::ZERO,
        has_percent_padding: false,
        align_x: None,
        align_y: None,
        content_is_layout_delegate: true,
        is_explicit_row_flex: false,
        is_block_container: false,
        background: None,
        bg_is_current: false,
        bg_deferred: None,
        border_deferred: [None; 4],
        text_deferred: None,
        own_color_scheme: None,
        bg_current_color_source: None,
        filter_chain,
        backdrop_filter_chain,
        shadow_preset: None,
        opacity: 1.0,
        border_widths: [0.0; 4],
        border_colors: [Some(Color::TRANSPARENT); 4],
        border_styles: iss_core::BorderStyles::SOLID,
        border_radius: iss_core::AuthoredCorners::ZERO,
        shadow: Shadow::default(),
        text_color: None,
        line_height: style.resolved_line_height(),
        outline: None,
        is_scrollable: false,
        is_clipped: false,
        clip_x: false,
        clip_y: false,
        clip_rounded: false,
        clip_margin: 0.0,
        allow_overflow_x: false,
        allow_overflow_y: false,
        overscroll_x: None,
        overscroll_y: None,
        aspect_ratio: None,
        needs_sized: false,
        style_width: style.width(),
        style_height: style.height(),
        min_width: None,
        max_width_len: None,
        min_height: None,
        max_height_len: None,
        content_extra: Size::ZERO,
        flex_grow: style.is_flex_grow(),
        is_flex_1: style.is_flex_grow() && style.flex_basis() == Some(IssLength::Percent(0.0)),
        abs_stretch_x: false,
        abs_stretch_y: false,
        ring_width: 0.0,
        ring_color: Some(Color::TRANSPARENT),
        ring_inset: false,
        inset_ring_width: 0.0,
        inset_ring_color: Some(Color::TRANSPARENT),
        visibility: Visibility::Visible,
        sr_only: style.is_sr_only(),
        is_contents: style.display() == Some(Display::Contents),
        margin,
        has_margin: style.has_margin(),
        has_percent_margin: false,
        margin_auto_mask: style.margin_auto_mask(),
        pos_mode,
        pos_top: style.pos_top(),
        pos_right: style.pos_right(),
        pos_bottom: style.pos_bottom(),
        pos_left: style.pos_left(),
        cursor: style.cursor(),
        pointer_events: style.pointer_events(),
        resize: style.resize(),
        touch_action: style.touch_action(),
        user_select: style.user_select(),
        will_change: crate::interactivity::resolve_effective_will_change(&style),
        forced_color_adjust: style.forced_color_adjust(),
        inherited_typo,
        inherited_control: None,
        explicit_direction: style.direction(),
        extras: IssBoxExtras::pack(
            style.cursor_custom().map(str::to_owned),
            style
                .has_scoped_tokens()
                .then(|| std::sync::Arc::clone(&computed_tokens)),
        ),
        meta: IssItemMeta {
            has_position: pos_mode != PosMode::None,
            is_relative: false,
            is_abs_cb: matches!(pos_mode, PosMode::Absolute | PosMode::Fixed),
            is_absolute: matches!(pos_mode, PosMode::Absolute | PosMode::Fixed),
            has_transform: false,
            z_index,
            z_explicit,
            isolated: false,
            backdrop_root: false,
            has_mix_blend: false,
            has_backdrop_filter,
            opaque_surface: false,
            is_clipped: false,
            has_pointer_events_auto: style.pointer_events() == Some(PointerEvents::Auto),
            float: style.float(),
            clear: style.clear(),
            shape_outside: style.shape_outside().unwrap_or_default(),
            establishes_bfc: true,
            is_inline_level: false,
            break_before: style.break_before(),
            break_after: style.break_after(),
            break_inside: style.break_inside(),
            column_span: style.column_span().unwrap_or(ColumnSpan::None),
            margin_top: margin[0],
            margin_right: margin[1],
            margin_bottom: margin[2],
            margin_left: margin[3],
            has_flex_grid,
            flex_grid: if has_flex_grid {
                build_flex_grid_meta(&style)
            } else {
                FlexGridItemMeta::default()
            },
            scroll_snap_align: style.scroll_snap_align(),
            scroll_snap_stop: style.scroll_snap_stop(),
            scroll_margin,
            block_auto_width: false,
            is_sr_only: style.is_sr_only(),
        },
    };
    IssBox::new(elem, cfg).into()
}

#[cfg(test)]
mod q2_tests {
    use super::*;

    type El = Element<'static, (), iced::Theme, iced::Renderer>;

    fn is_hidden(classes: &str) -> bool {
        let style = iss_core::parse_classes(classes).expect("valid classes");
        let el: El = row_tw(Vec::<El>::new(), style);
        is_hidden_element(&el)
    }

    #[test]
    fn display_none_with_variant_overrides_keeps_the_real_widget() {
        // Plain `hidden` is replaced by the zero-size placeholder at build time.
        assert!(is_hidden("hidden"));
        // `hidden` that a variant can flip back on must stay a real widget so the override works.
        assert!(!is_hidden("hidden dark:block"));
        assert!(!is_hidden("hidden group-hover:flex"));
        assert!(!is_hidden("hidden md:flex"));
        // Unrelated variants do not keep a statically hidden element alive.
        assert!(is_hidden("hidden hover:bg-red-500"));
    }
}

