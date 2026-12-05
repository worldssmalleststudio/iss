//! Styled layout widget constructors (`row_tw`, `col_tw`, `flex_tw`, `grid_tw`, `stack_tw`,
//! `flow_tw`, `image_tw`, `columns_tw`, and `inline_box_tw`).

use iced::alignment;
use iced::font::Font;
use iced::widget::{container, image as iced_widget_image, scrollable, text, Column, Row, Space};
use iced::{Color, Element, Length, Padding, Shadow, Size};

use iss_core::*;

use crate::decorators::{IssClipRadiusHook, IssStack};
use crate::flex_grid::{FlexGridItemMeta, IssFlex, IssGrid};
use crate::iss_box::{IssBox, IssBoxConfig, IssBoxExtras, IssDynamicBoxTag, IssItemMeta, PosMode};
use crate::layout_m5::{is_hidden_element, IssFloatFlow, IssHidden, IssImage};
use crate::layout_widgets::{IssBoxDecoration, IssColumns};
use crate::selector_ctx::IssNodeState;
use crate::{to_iced_color, to_iced_shadow, IntoIss};
use super::text_and_controls::text_tw;
use super::container::{
    build_flex_grid_meta, is_out_of_flow_position, make_divider, resolve_border_color,
    resolve_box_lengths, user_padding, wrap_in_styled_container,
    wrap_in_styled_container_with_state,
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
    if style.is_hidden() || style.is_sr_only() {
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

    let gap_x = style.gap_x().unwrap_or(0.0) + style.space_x().unwrap_or(0.0);
    let gap_y = style.gap_y().unwrap_or(0.0);
    let justify = style.justify_content().unwrap_or(JustifyContent::Start);
    let divide_style = style.divide_style().unwrap_or(BorderStyle::Solid);
    let divide_w = if matches!(divide_style, BorderStyle::None | BorderStyle::Hidden) {
        None
    } else {
        style.divide_x().filter(|&w| w > 0.0)
    };

    if let Some(dw) = divide_w {
        let clip_hook = style.is_clipped() && style.has_border_radius();
        let (row_children, effective_spacing) = if children_vec.len() >= 2 {
            let dcol = to_iced_color(style.resolved_divide_color());
            let mut out = Vec::with_capacity(children_vec.len() * 3);
            let last_idx = children_vec.len() - 1;
            for (idx, child) in children_vec.into_iter().enumerate() {
                out.push(if clip_hook {
                    IssClipRadiusHook::new(child).into()
                } else {
                    child
                });
                if idx < last_idx {
                    if justify == JustifyContent::Between {
                        out.push(Space::new().width(Length::Fill).into());
                    } else if gap_x > 0.0 {
                        out.push(Space::new().width(Length::Fixed(gap_x)).into());
                    }
                    out.push(make_divider(
                        Length::Fixed(dw),
                        Length::Fill,
                        dw,
                        false,
                        dcol,
                        divide_style,
                    ));
                }
            }
            (out, 0.0)
        } else {
            (children_vec, gap_x)
        };

        let inner_width = match justify {
            JustifyContent::Between if outer_has_width => Length::Fill,
            JustifyContent::Start if outer_has_width && has_fill_child => Length::Fill,
            _ if has_fill_child => Length::Fill,
            _ => Length::Shrink,
        };
        let inner_height = if outer_has_height {
            Length::Fill
        } else {
            Length::Shrink
        };
        let align_y = match style.align_items() {
            Some(AlignItems::Center) => alignment::Vertical::Center,
            Some(AlignItems::End) => alignment::Vertical::Bottom,
            _ => alignment::Vertical::Top,
        };
        let row = Row::with_children(row_children)
            .spacing(effective_spacing)
            .align_y(align_y)
            .width(inner_width)
            .height(inner_height);
        let ctr_align_x = match justify {
            JustifyContent::Center if !has_fill_child => Some(alignment::Horizontal::Center),
            JustifyContent::End if !has_fill_child => Some(alignment::Horizontal::Right),
            _ => None,
        };
        return wrap_in_styled_container(row.into(), style, ctr_align_x, None, false, force_iss_box);
    }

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
    let align_items = style.align_items().unwrap_or(AlignItems::Start);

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
    .with_rtl_flipped(style.rtl_flipped());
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
    if style.is_hidden() || style.is_sr_only() {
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
    let gap_y = style.gap_y().unwrap_or(0.0) + style.space_y().unwrap_or(0.0);
    let justify = style.justify_content().unwrap_or(JustifyContent::Start);
    let divide_style = style.divide_style().unwrap_or(BorderStyle::Solid);
    let divide_w = if matches!(divide_style, BorderStyle::None | BorderStyle::Hidden) {
        None
    } else {
        style.divide_y().filter(|&w| w > 0.0)
    };

    if let Some(dw) = divide_w {
        let clip_hook = style.is_clipped() && style.has_border_radius();
        let (col_children, effective_spacing) = if children_vec.len() >= 2 {
            let dcol = to_iced_color(style.resolved_divide_color());
            let mut out = Vec::with_capacity(children_vec.len() * 3);
            let last_idx = children_vec.len() - 1;
            for (idx, child) in children_vec.into_iter().enumerate() {
                out.push(if clip_hook {
                    IssClipRadiusHook::new(child).into()
                } else {
                    child
                });
                if idx < last_idx {
                    if justify == JustifyContent::Between {
                        out.push(Space::new().height(Length::Fill).into());
                    } else if gap_y > 0.0 {
                        out.push(Space::new().height(Length::Fixed(gap_y)).into());
                    }
                    out.push(make_divider(
                        Length::Fill,
                        Length::Fixed(dw),
                        dw,
                        true,
                        dcol,
                        divide_style,
                    ));
                }
            }
            (out, 0.0)
        } else {
            (children_vec, gap_y)
        };

        let inner_width = if outer_has_width {
            Length::Fill
        } else {
            Length::Shrink
        };
        let inner_height = if style.is_scrollable() {
            Length::Shrink
        } else {
            match justify {
                JustifyContent::Between if outer_has_height => Length::Fill,
                JustifyContent::Start if outer_has_height && has_fill_child => Length::Fill,
                _ if has_fill_child => Length::Fill,
                _ => Length::Shrink,
            }
        };
        let align_x = match style.align_items() {
            Some(AlignItems::Center) => alignment::Horizontal::Center,
            Some(AlignItems::End) => alignment::Horizontal::Right,
            _ => alignment::Horizontal::Left,
        };
        let col = Column::with_children(col_children)
            .spacing(effective_spacing)
            .align_x(align_x)
            .width(inner_width)
            .height(inner_height);
        let ctr_align_y = match justify {
            JustifyContent::Center if !has_fill_child => Some(alignment::Vertical::Center),
            JustifyContent::End if !has_fill_child => Some(alignment::Vertical::Bottom),
            _ => None,
        };
        return wrap_in_styled_container(col.into(), style, None, ctr_align_y, false, force_iss_box);
    }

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
    let align_items = style.align_items().unwrap_or(AlignItems::Start);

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
    .with_rtl_flipped(style.rtl_flipped());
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
        Some(FlexDirection::Row | FlexDirection::RowReverse) => {
            row_tw_impl_state(children, &style, false, state)
        }
        _ => col_tw_impl_state(children, &style, false, state),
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
    if style.is_hidden() || style.is_sr_only() {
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

    let isolated = style.isolation() == Some(Isolation::Isolate)
        || matches!(style.z_index(), Some(ZIndex::Value(_)));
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
    if style.is_hidden() || style.is_sr_only() {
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
    if style.is_hidden() || style.is_sr_only() {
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
    let pos = style.object_position().unwrap_or(ObjectPosition::Center);
    // Avoid double-multiplying opacity when `IssBox` composites the subtree via `tiny-skia`.
    let img_opacity = if cfg!(feature = "tiny-skia") {
        1.0
    } else {
        style.opacity().unwrap_or(1.0)
    };
    let img = IssImage::new(handle.into(), fit, pos, img_opacity, inner_w, inner_h)
        .with_border_radius(style.resolved_border_radius());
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
    if style.is_hidden() || style.is_sr_only() {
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
        || has_flex_grow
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

    let grid = IssGrid::new(
        children_vec,
        style.grid_template_columns(),
        style.grid_template_rows(),
        style.grid_auto_flow().unwrap_or(GridAutoFlow::Row),
        style.grid_auto_columns().unwrap_or(GridTrack::Auto),
        style.grid_auto_rows().unwrap_or(GridTrack::Auto),
        style.gap_x().unwrap_or(0.0),
        style.gap_y().unwrap_or(0.0),
        style.justify_content().unwrap_or(JustifyContent::Normal),
        style.align_content().unwrap_or(AlignContent::Normal),
        style.justify_items().unwrap_or(JustifyItems::Stretch),
        style.align_items().unwrap_or(AlignItems::Start),
        inner_w,
        inner_h,
    );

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
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let children_vec: Vec<Element<'a, Message, Theme, Renderer>> = children
        .into_iter()
        .filter(|c| !is_hidden_element(c))
        .collect();
    let cols_spec = style.columns().unwrap_or(Columns::Auto);
    let col_gap = style.gap_x().unwrap_or(16.0);
    let (_, box_h, _) = resolve_box_lengths(&style);
    let inner_h = if !matches!(box_h, Length::Shrink) {
        Length::Fill
    } else {
        Length::Shrink
    };

    let multicol = IssColumns::new(children_vec, cols_spec, col_gap, Length::Fill, inner_h);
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
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let mode = style
        .box_decoration_break()
        .unwrap_or(BoxDecorationBreak::Slice);
    let font_sz = style.font_size().unwrap_or(16.0);
    let line_h = match style.resolved_line_height() {
        Some(LineHeight::Absolute(px)) => px,
        Some(LineHeight::Relative(r)) => (font_sz * r).round(),
        None => (font_sz * 1.3).round(),
    };
    let content_h = (font_sz * 1.21).round();

    let mut line_style = style.clone().into_owned();
    line_style.hot.flags.set_whitespace_nowrap(true);
    line_style.hot.width = None;
    line_style.hot.height = None;
    line_style.apply_op(StyleOp::LineHeight(LineHeight::Absolute(line_h)));

    let lines: Vec<Element<'a, Message, Theme, Renderer>> = content
        .split('\n')
        .map(|segment| text_tw(segment, &line_style).into())
        .collect();

    let bg = style.resolved_bg(None).map(to_iced_color);
    let border_widths = style.resolved_border_widths();
    let border_color = resolve_border_color(&style);
    let border_radius = style.resolved_border_radius();
    let shadow = style
        .shadow()
        .map(|sh| to_iced_shadow(sh, style.opacity()))
        .unwrap_or_default();
    let text_align = style.text_align().unwrap_or(TextAlign::Left);
    let width = match style.effective_width() {
        Some(IssLength::Px(px)) => Length::Fixed(px),
        Some(IssLength::Ch(c)) => Length::Fixed(c * 8.0),
        Some(
            IssLength::Full
            | IssLength::Fraction(_, _)
            | IssLength::Percent(_)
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

    let elem: Element<'a, Message, Theme, Renderer> = IssBoxDecoration::new(
        lines,
        mode,
        style.resolved_padding(),
        border_widths,
        border_color,
        border_radius,
        bg,
        shadow,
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
    let cfg = IssBoxConfig {
        width: hint.width,
        height: hint.height,
        max_width: f32::INFINITY,
        max_height: f32::INFINITY,
        border_pad: Padding::ZERO,
        user_pad: Padding::ZERO,
        align_x: None,
        align_y: None,
        content_is_layout_delegate: true,
        background: None,
        cold_bg: None,
        cold_effects: None,
        cold_filters: style.cold_filters().copied(),
        cold_transforms: style.cold_transforms().copied(),
        shadow_preset: None,
        opacity: 1.0,
        border_widths: [0.0; 4],
        border_colors: [Color::TRANSPARENT; 4],
        border_style: BorderStyle::Solid,
        border_radius: [0.0; 4],
        shadow: Shadow::default(),
        text_color: None,
        outline: None,
        is_scrollable: false,
        is_clipped: false,
        clip_x: false,
        clip_y: false,
        clip_rounded: false,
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
        ring_color: Color::TRANSPARENT,
        ring_inset: false,
        inset_ring_width: 0.0,
        inset_ring_color: Some(Color::TRANSPARENT),
        visibility: Visibility::Visible,
        margin,
        has_margin: style.has_margin(),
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
        will_change: style.will_change(),
        forced_color_adjust: style.forced_color_adjust(),
        extras: {
            let hs = (!style.variants().is_empty()
                && style
                    .variants()
                    .iter()
                    .any(|v| v.key.contains(VariantKey::HOVER)))
            .then(|| style.hover_state())
            .filter(|hs| !hs.is_empty());
            IssBoxExtras::pack(
                style.transform_arbitrary().map(str::to_owned),
                style.bg_arbitrary_image().map(str::to_owned),
                style.cursor_custom().map(str::to_owned),
                hs.and_then(|s| s.cursor),
                hs,
            )
        },
        meta: IssItemMeta {
            has_position: pos_mode != PosMode::None,
            is_relative: false,
            z_index,
            z_explicit,
            isolated: false,
            has_mix_blend: false,
            has_backdrop_filter: style
                .cold_filters()
                .is_some_and(ColdFilters::has_active_backdrop_filter),
            opaque_surface: false,
            is_clipped: false,
            has_pointer_events_auto: style.pointer_events() == Some(PointerEvents::Auto),
            float: style.float(),
            clear: style.clear(),
            break_before: style.break_before(),
            break_after: style.break_after(),
            break_inside: style.break_inside(),
            margin_bottom: margin[2],
            has_flex_grid,
            flex_grid: if has_flex_grid {
                build_flex_grid_meta(&style)
            } else {
                FlexGridItemMeta::default()
            },
            scroll_snap_align: style.scroll_snap_align(),
            scroll_snap_stop: style.scroll_snap_stop(),
            scroll_margin: {
                let sm = style.scroll_margin();
                [
                    sm[0].unwrap_or(0.0),
                    sm[1].unwrap_or(0.0),
                    sm[2].unwrap_or(0.0),
                    sm[3].unwrap_or(0.0),
                ]
            },
        },
    };
    IssBox::new(elem, cfg).into()
}
