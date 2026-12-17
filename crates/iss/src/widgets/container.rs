//! Native Iced `Container` fast path, unified [`IssBox`] fallback wrapper, and box constructors.

use iced::alignment;
use iced::border::Border;
use iced::widget::{container, image as iced_widget_image, scrollable, Container, Scrollable};
use iced::{Background, Color, Element, Length, Padding, Shadow, Size};

use iss_core::*;

use crate::decorators::{
    corners_to_radius, current_child_clamp_radius, current_z_pass,
};
use crate::flex_grid::FlexGridItemMeta;
use crate::iss_box::{IssBox, IssBoxConfig, IssBoxExtras, IssDynamicBoxTag, IssItemMeta, PosMode};
use crate::layout_m5::IssHidden;
use crate::selector_ctx::IssNodeState;
use crate::{
    to_iced_color, to_iced_shadow, IntoIss,
};
use super::layout_builders::{col_tw_impl, row_tw_impl};

pub(super) fn user_padding(style: &StyleRef<'_>) -> Padding {
    let [t, r, b, l] = style.resolved_padding();
    Padding { top: t, right: r, bottom: b, left: l }
}

#[inline]
pub(super) fn effective_padding(style: &StyleRef<'_>) -> Padding {
    let [t, r, b, l] = style.resolved_padding();
    let [bt, br, bb, bl] = style.effective_border_widths();
    Padding {
        top: t + bt,
        right: r + br,
        bottom: b + bb,
        left: l + bl,
    }
}

#[inline]
pub(super) fn content_box_extra(style: &StyleRef<'_>) -> Size {
    if style.box_sizing() == Some(BoxSizing::Content) {
        let [pt, pr, pb, pl] = style.resolved_padding();
        let [bt, br, bb, bl] = style.effective_border_widths();
        Size::new(pl + pr + bl + br, pt + pb + bt + bb)
    } else {
        Size::ZERO
    }
}

#[inline]
pub(super) fn is_out_of_flow_position(pos: Option<Position>) -> bool {
    matches!(pos, Some(Position::Absolute | Position::Fixed))
}

pub(super) fn resolve_box_lengths(style: &StyleRef<'_>) -> (Length, Length, bool) {
    let extra = content_box_extra(style);
    let w_opt = style.effective_width();
    let h_opt = style.effective_height();
    let needs_sized_wrapper = matches!(
        w_opt,
        Some(IssLength::Fraction(_, _) | IssLength::Percent(_) | IssLength::CalcLinear(_, _))
    ) || matches!(
        h_opt,
        Some(IssLength::Fraction(_, _) | IssLength::Percent(_) | IssLength::CalcLinear(_, _))
    ) || style.effective_min_width().is_some()
        || style.effective_min_height().is_some()
        || style.effective_max_width().is_some()
        || style.effective_max_height().is_some()
        || (extra.width > 0.0 && w_opt.is_some())
        || (extra.height > 0.0 && h_opt.is_some());

    let pos = style.position();
    let abs_stretch_x = is_out_of_flow_position(pos)
        && style.pos_left().is_some_and(IssOffset::is_definite)
        && style.pos_right().is_some_and(IssOffset::is_definite);
    let abs_stretch_y = is_out_of_flow_position(pos)
        && style.pos_top().is_some_and(IssOffset::is_definite)
        && style.pos_bottom().is_some_and(IssOffset::is_definite);

    let mut w = match w_opt {
        Some(IssLength::Px(px)) => Length::Fixed(px + extra.width),
        Some(IssLength::Ch(c)) => Length::Fixed(c * 8.0 + extra.width),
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
        | None => {
            if abs_stretch_x
                || (style.display() == Some(Display::Block)
                    && !matches!(
                        style.float(),
                        Some(Float::Left | Float::Right | Float::Start | Float::End)
                    ))
            {
                Length::Fill
            } else {
                Length::Shrink
            }
        }
    };

    let mut h = match h_opt {
        Some(IssLength::Px(px)) => Length::Fixed(px + extra.height),
        Some(IssLength::Ch(c)) => Length::Fixed(c * 8.0 + extra.height),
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
        | None => {
            if abs_stretch_y {
                Length::Fill
            } else {
                Length::Shrink
            }
        }
    };

    if style.is_flex_grow() && style.flex_basis() == Some(IssLength::Percent(0.0)) {
        match (w_opt, h_opt) {
            (None, Some(_)) => w = Length::Fill,
            (Some(_), None) => h = Length::Fill,
            (None, None) => w = Length::Fill,
            (Some(_), Some(_)) => {}
        }
    }

    (w, h, needs_sized_wrapper)
}

#[inline]
pub(super) fn resolve_border_color(style: &StyleRef<'_>) -> Color {
    if style.has_border() {
        let c = style.resolved_border_color(None).unwrap_or_else(|| {
            let base = style.text_color().unwrap_or(DEFAULT_BORDER_COLOR);
            match style.opacity() {
                Some(op) => base.with_opacity(op),
                None => base,
            }
        });
        to_iced_color(c)
    } else {
        Color::TRANSPARENT
    }
}

pub(super) fn build_flex_grid_meta(style: &StyleRef<'_>) -> FlexGridItemMeta {
    let baseline_hint = style.font_size().map(|sz| {
        let [pt, _, pb, _] = style.resolved_padding();
        let [bt, _, bb, _] = style.resolved_border_widths();
        let lh = crate::typography::shaper::resolve_line_height_px(style.resolved_line_height(), sz);
        let content_offset = match (style.align_items(), style.effective_height()) {
            (Some(AlignItems::Center), Some(IssLength::Px(h))) => {
                ((h - bt - bb - pt - pb - lh) * 0.5).max(0.0)
            }
            (Some(AlignItems::End), Some(IssLength::Px(h))) => {
                (h - bt - bb - pt - pb - lh).max(0.0)
            }
            _ => 0.0,
        };
        bt + pt + content_offset + crate::typography::shaper::blink_estimated_baseline_y(sz, lh)
    });
    let [pt, pr, pb, pl] = style.resolved_padding();
    let [bt, br, bb, bl] = style.effective_border_widths();
    let (content_extra_x, content_extra_y) = if style.box_sizing() == Some(BoxSizing::Content) {
        (pl + pr + bl + br, pt + pb + bt + bb)
    } else {
        (0.0, 0.0)
    };
    FlexGridItemMeta {
        flex_basis: style.flex_basis(),
        flex_grow: style.flex_grow(),
        flex_shrink: style.flex_shrink(),
        order: style.order().unwrap_or(0),
        grid_col_start: style.grid_col_start(),
        grid_col_end: style.grid_col_end(),
        grid_row_start: style.grid_row_start(),
        grid_row_end: style.grid_row_end(),
        align_self: style.align_self(),
        justify_self: style.justify_self(),
        has_explicit_width: style.has_authored_base_width(),
        has_explicit_height: style.has_authored_base_height(),
        has_dynamic_width: style.has_conditional_width(),
        has_dynamic_height: style.has_conditional_height(),
        min_width: style.effective_min_width(),
        max_width: style.effective_max_width(),
        min_height: style.effective_min_height(),
        max_height: style.effective_max_height(),
        baseline_hint,
        vertical_align: style.vertical_align(),
        font_size: style.font_size().unwrap_or(16.0),
        min_box_x: pl + pr + bl + br,
        min_box_y: pt + pb + bt + bb,
        content_extra_x,
        content_extra_y,
        margin_auto_mask: style.margin_auto_mask(),
    }
}

/// Resolves single-child box alignment (`align_x`, `align_y`) from Tailwind flex/grid alignment
/// utilities (`flex-col` axis swap, `justify-*`, `items-*`, `justify-items-*`/`place-items-*`)
/// and optional `text-center`/`text-right`/`text-end` fallback. Shared across `box_tw`,
/// `Container::tw`, `Button::tw`, `button_tw`, `Text::tw`, and `Svg::tw`.
pub(crate) fn resolve_box_alignment(
    style: &StyleRef<'_>,
    include_text_align: bool,
) -> (Option<alignment::Horizontal>, Option<alignment::Vertical>) {
    let is_flex = matches!(style.display(), Some(Display::Flex | Display::InlineFlex));
    let is_col = matches!(
        style.flex_direction(),
        Some(FlexDirection::Col | FlexDirection::ColReverse)
    );
    let align_x = if is_col {
        match style.align_items() {
            Some(AlignItems::Center | AlignItems::CenterSafe) => Some(alignment::Horizontal::Center),
            Some(AlignItems::End | AlignItems::EndSafe) => Some(alignment::Horizontal::Right),
            Some(AlignItems::Start) => Some(alignment::Horizontal::Left),
            _ => None,
        }
    } else {
        match style.justify_content() {
            Some(
                JustifyContent::Center
                | JustifyContent::CenterSafe
                | JustifyContent::Around
                | JustifyContent::Evenly,
            ) => Some(alignment::Horizontal::Center),
            Some(JustifyContent::End | JustifyContent::EndSafe) => {
                Some(alignment::Horizontal::Right)
            }
            Some(JustifyContent::Start) => Some(alignment::Horizontal::Left),
            _ => None,
        }
    }
    .or_else(|| {
        // Per CSS Box Alignment Level 3, `justify-items` does NOT apply to flex containers.
        if is_flex {
            None
        } else {
            match style.justify_items() {
                Some(JustifyItems::Center | JustifyItems::CenterSafe) => {
                    Some(alignment::Horizontal::Center)
                }
                Some(JustifyItems::End | JustifyItems::EndSafe) => {
                    Some(alignment::Horizontal::Right)
                }
                Some(JustifyItems::Start) => Some(alignment::Horizontal::Left),
                _ => None,
            }
        }
    })
    .or_else(|| {
        if include_text_align {
            match style.text_align() {
                Some(TextAlign::Center) => Some(alignment::Horizontal::Center),
                Some(TextAlign::Right | TextAlign::End) => Some(alignment::Horizontal::Right),
                _ => None,
            }
        } else {
            None
        }
    });
    let align_y = if is_col {
        match style.justify_content() {
            Some(
                JustifyContent::Center
                | JustifyContent::CenterSafe
                | JustifyContent::Around
                | JustifyContent::Evenly,
            ) => Some(alignment::Vertical::Center),
            Some(JustifyContent::End | JustifyContent::EndSafe) => {
                Some(alignment::Vertical::Bottom)
            }
            Some(JustifyContent::Start) => Some(alignment::Vertical::Top),
            _ => None,
        }
        .or_else(|| {
            if is_flex {
                None
            } else {
                style.justify_items().and_then(|_| match style.align_items() {
                    Some(AlignItems::Center | AlignItems::CenterSafe) => {
                        Some(alignment::Vertical::Center)
                    }
                    Some(AlignItems::End | AlignItems::EndSafe) => {
                        Some(alignment::Vertical::Bottom)
                    }
                    Some(AlignItems::Start) => Some(alignment::Vertical::Top),
                    _ => None,
                })
            }
        })
    } else {
        match style.align_items() {
            Some(AlignItems::Center | AlignItems::CenterSafe) => Some(alignment::Vertical::Center),
            Some(AlignItems::End | AlignItems::EndSafe) => Some(alignment::Vertical::Bottom),
            Some(AlignItems::Start) => Some(alignment::Vertical::Top),
            _ => None,
        }
    };
    (align_x, align_y)
}

#[inline]
pub(crate) fn resolve_box_lengths_pub(style: &StyleRef<'_>) -> (Length, Length, bool) {
    resolve_box_lengths(style)
}

#[inline]
pub(crate) fn wrap_in_styled_container<'a, Message, Theme, Renderer>(
    content: Element<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    align_x_override: Option<alignment::Horizontal>,
    align_y_override: Option<alignment::Vertical>,
    skip_user_padding: bool,
    force_iss_box: bool,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    wrap_in_styled_container_with_state(
        content,
        style,
        align_x_override,
        align_y_override,
        skip_user_padding,
        force_iss_box,
        IssNodeState::NONE,
        false,
    )
}

#[inline]
fn style_is_scrollable_host(style: &StyleRef<'_>) -> bool {
    style.is_scrollable()
        || matches!(
            style.scroll_snap_type(),
            Some(
                iss_core::ScrollSnapType::X
                    | iss_core::ScrollSnapType::Y
                    | iss_core::ScrollSnapType::Both
            )
        )
}

#[inline]
pub(crate) fn style_needs_iss_box_g7(style: &StyleRef<'_>) -> bool {
    style.prop_mask().contains(iss_core::schema::PropId::BackgroundImage)
        || style.bg_attachment().is_some()
        || style.bg_color_keyword().is_some()
        || style.border_color_keyword().is_some()
        || style.border_side_color_keywords().iter().any(Option::is_some)
        || (style.has_border() && style.border_color().is_none())
        || style.has_percent_border_radius()
        || style.has_non_px_box_math()
        || style.has_live_unit_deps()
        || matches!(
            style.effective_width(),
            Some(IssLength::FitContent | IssLength::MinContent | IssLength::MaxContent)
        )
        || matches!(
            style.effective_height(),
            Some(IssLength::FitContent | IssLength::MinContent | IssLength::MaxContent)
        )
        || style.resize().is_some_and(|r| r != iss_core::Resize::None)
        || style.user_select().is_some()
        || !style.touch_action().is_empty()
        || style.will_change().is_some()
        || style.has_scoped_tokens()
        || style.forced_color_adjust().is_some()
        || crate::selector_ctx::is_current_forced_colors()
        || style.scroll_snap_align().is_some()
        || style.scroll_snap_type().is_some()
        || style.scroll_behavior() == Some(iss_core::ScrollBehavior::Smooth)
        || matches!(
            style.position(),
            Some(Position::Relative | Position::Absolute | Position::Sticky | Position::Fixed)
        )
        || {
            let m = style.prop_mask();
            m.contains(iss_core::schema::PropId::TextShadow)
                || m.contains(iss_core::schema::PropId::TextDecorationLine)
                || m.contains(iss_core::schema::PropId::TextDecorationColor)
                || m.contains(iss_core::schema::PropId::TextDecorationStyle)
                || m.contains(iss_core::schema::PropId::TextDecorationThickness)
                || m.contains(iss_core::schema::PropId::TextUnderlineOffset)
                || m.contains(iss_core::schema::PropId::TextDecorationSkipInk)
                || m.contains(iss_core::schema::PropId::LineClamp)
                || m.contains(iss_core::schema::PropId::LetterSpacing)
                || m.contains(iss_core::schema::PropId::WordSpacing)
                || m.contains(iss_core::schema::PropId::TextTransform)
                || m.contains(iss_core::schema::PropId::AccentColor)
                || m.contains(iss_core::schema::PropId::ColorScheme)
        }
}

/// Single unified helper wrapping scrollable box content in `Scrollable(Container(content).padding(u_pad))`
/// for BOTH static and dynamic/selector/pseudo [`IssBox`] nodes so `overflow-y-auto` + `p-*`
/// never drops scrolling or padding under `dark:*`/`hover:*`/`group`/`before:`.
#[allow(clippy::too_many_arguments)]
fn wrap_scrollable_if_needed<'a, Message, Theme, Renderer>(
    content: Element<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    align_x_override: Option<alignment::Horizontal>,
    align_y_override: Option<alignment::Vertical>,
    skip_user_padding: bool,
    forced_state: &IssNodeState,
) -> (Element<'a, Message, Theme, Renderer>, bool)
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    if !style_is_scrollable_host(style) {
        return (content, false);
    }
    let u_pad = if skip_user_padding {
        Padding::ZERO
    } else {
        user_padding(style)
    };
    let (scroll_x, scroll_y, _) = crate::interactivity::scrollable_axes(style);
    let _ = (scroll_x, scroll_y);
    let inner_w = if content.as_widget().size_hint().width.is_fill()
        || align_x_override.is_some()
        || !scroll_x
    {
        Length::Fill
    } else {
        Length::Shrink
    };
    let inner_h = if align_y_override.is_some() {
        Length::Fill
    } else {
        Length::Shrink
    };
    let has_unflipped_logical =
        style.features().contains(FeatureFlags::HAS_LOGICAL_PROPS) && !style.rtl_flipped();
    let has_dyn_pad = super::text_and_controls::style_has_dynamic_padding(style);
    let wrap_live_pad = (has_unflipped_logical || has_dyn_pad) && !skip_user_padding;
    let mut padded_inner = Container::new(content)
        .padding(if skip_user_padding || wrap_live_pad {
            Padding::ZERO
        } else {
            u_pad
        })
        .width(inner_w)
        .height(inner_h);
    if let Some(ax) = align_x_override {
        padded_inner = padded_inner.align_x(ax);
    }
    if let Some(ay) = align_y_override {
        padded_inner = padded_inner.align_y(ay);
    }
    let scroll_content: Element<'a, Message, Theme, Renderer> = if wrap_live_pad {
        let rtl_ctx = iss_core::EvalCtx {
            direction: iss_core::IssDirection::Rtl,
            ..iss_core::EvalCtx::default()
        };
        let rtl_pad = user_padding(&iss_core::evaluate(style, &rtl_ctx).as_style_ref());
        let needs_dyn_eval = has_dyn_pad
            || style.has_unresolved_dark()
            || style.has_theme_tokens()
            || style.has_selector_features()
            || style.has_conditional_decls()
            || !forced_state.is_empty();
        if needs_dyn_eval {
            super::text_and_controls::IssRtlPadInner::new_dynamic_user_pad(
                padded_inner.into(),
                u_pad,
                rtl_pad,
                style.clone().into_owned(),
                forced_state.clone(),
            )
            .into()
        } else {
            super::text_and_controls::IssRtlPadInner::new_static_rtl(
                padded_inner.into(),
                u_pad,
                rtl_pad,
            )
            .into()
        }
    } else {
        padded_inner.into()
    };
    let raw_scroller: Element<'a, Message, Theme, Renderer> =
        crate::interactivity::apply_scrollable_style_with_state(
            Scrollable::new(scroll_content),
            style,
            forced_state,
            true,
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
    let scroller = crate::snap_scroll::IssSnapScrollable::new(
        raw_scroller,
        crate::snap_scroll::SnapScrollConfig::from_style(style),
    )
    .into();
    (scroller, true)
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wrap_in_dynamic_iss_box<'a, Message, Theme, Renderer>(
    content: Element<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    align_x_override: Option<alignment::Horizontal>,
    align_y_override: Option<alignment::Vertical>,
    skip_user_padding: bool,
    forced_state: IssNodeState,
    content_is_layout_delegate: bool,
    has_pseudo: bool,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    let is_empty = forced_state.flags().contains(NodeStateFlags::EMPTY);
    let inner = if !content_is_layout_delegate
        && style.has_direct_child_entries()
        && content.as_widget().tag() != iced::advanced::widget::tree::Tag::of::<IssDynamicBoxTag>()
    {
        IssBox::direct_child_host(content).into()
    } else {
        content
    };
    let (inner_elem, has_wrapped_scrollable) = wrap_scrollable_if_needed(
        inner,
        style,
        align_x_override,
        align_y_override,
        skip_user_padding,
        &forced_state,
    );
    IssBox::new_dynamic(
        inner_elem,
        style.clone().into_owned(),
        align_x_override,
        align_y_override,
        skip_user_padding,
        forced_state,
        content_is_layout_delegate,
        is_empty,
        has_pseudo,
        has_wrapped_scrollable,
    )
    .into()
}

#[cold]
#[inline(never)]
fn wrap_native_with_hint<'a, Message, Theme, Renderer>(
    c: Container<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    bg_iss: Option<IssColor>,
    bw_opt: Option<f32>,
    tc_iss: Option<IssColor>,
    pad_mask: u8,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    let mut extra: u32 = style.shadow().map_or(0, |p| (p as u32) + 1);
    for r in style.authored_border_radius().resolve_px_only().to_array() {
        extra = extra.wrapping_mul(0x0100_0193) ^ r.to_bits();
    }
    if let Some(op) = style.opacity() {
        extra = extra.wrapping_mul(0x0100_0193) ^ op.to_bits();
    }
    let hint = crate::selector_ctx::IssNativeStyleHint::from_parts(
        bg_iss,
        style.resolved_border_color(None),
        bw_opt,
        style.has_border_radius().then(|| style.authored_border_radius()),
        tc_iss,
        pad_mask,
    )
    .with_extra_hash(extra);
    crate::selector_box::IssNativeContainer::new(c, hint).into()
}

#[inline]
fn build_hot_native_container<'a, Message, Theme, Renderer>(
    content: Element<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    content_is_layout_delegate: bool,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::Renderer + 'a,
{
    let bw_opt = style.uniform_border_width();
    let bw = bw_opt.unwrap_or(0.0);
    let pad = Padding {
        top: style.pad_top().unwrap_or(0.0) + bw,
        right: style.pad_right().unwrap_or(0.0) + bw,
        bottom: style.pad_bottom().unwrap_or(0.0) + bw,
        left: style.pad_left().unwrap_or(0.0) + bw,
    };
    let width = match style.width() {
        Some(IssLength::Px(px)) => Length::Fixed(px),
        Some(IssLength::Ch(c)) => Length::Fixed(c * 8.0),
        Some(
            IssLength::Full
            | IssLength::Screen
            | IssLength::Svw
            | IssLength::Lvw
            | IssLength::Dvw
            | IssLength::Svh
            | IssLength::Lvh
            | IssLength::Dvh,
        ) => Length::Fill,
        _ => {
            if style.display() == Some(Display::Block) {
                Length::Fill
            } else {
                Length::Shrink
            }
        }
    };
    let height = match style.height() {
        Some(IssLength::Px(px)) => Length::Fixed(px),
        Some(IssLength::Ch(c)) => Length::Fixed(c * 8.0),
        Some(
            IssLength::Full
            | IssLength::Screen
            | IssLength::Svw
            | IssLength::Lvw
            | IssLength::Dvw
            | IssLength::Svh
            | IssLength::Lvh
            | IssLength::Dvh,
        ) => Length::Fill,
        _ => Length::Shrink,
    };
    let mut c = Container::new(content)
        .padding(pad)
        .width(width)
        .height(height);
    if let Some(mw) = style.effective_max_width() {
        match mw {
            IssLength::Px(px) => c = c.max_width(px),
            IssLength::Ch(ch) => c = c.max_width(ch * 8.0),
            _ => {}
        }
    }
    let bg_iss = style.bg();
    let bg = bg_iss.map(to_iced_color);
    let border_color = if bw > 0.0 {
        to_iced_color(style.border_color().unwrap_or(DEFAULT_BORDER_COLOR))
    } else {
        Color::TRANSPARENT
    };
    let shadow = match style.shadow() {
        Some(sh) => to_iced_shadow(sh, None),
        None => Shadow::default(),
    };
    let tc_iss = style.text_color();
    let text_color = tc_iss.map(to_iced_color);
    let has_visual = bg.is_some()
        || (bw > 0.0 && border_color.a > 0.0)
        || shadow.color.a > 0.0
        || text_color.is_some();
    if has_visual {
        let rad_authored = style.authored_border_radius();
        let border_radius = rad_authored.resolve_px_only();
        let bc_iss = if bw > 0.0 {
            Some(style.border_color().unwrap_or(DEFAULT_BORDER_COLOR))
        } else {
            None
        };
        c = c.style(move |_theme: &Theme| {
            if current_z_pass().is_some_and(|z| z != 0) {
                return container::Style::default();
            }
            if crate::selector_ctx::take_suppress_native_child_surface() {
                return container::Style {
                    text_color,
                    ..container::Style::default()
                };
            }
            let (mut eff_bg, mut eff_bw, mut eff_bc, mut eff_tc, mut eff_rad) =
                (bg, bw, border_color, text_color, border_radius);
            if crate::selector_ctx::has_active_inherited_ops() {
                let hint = crate::selector_ctx::IssNativeStyleHint::from_parts(
                    bg_iss,
                    bc_iss,
                    bw_opt,
                    Some(rad_authored),
                    tc_iss,
                    0,
                );
                let base = hint.to_child_base_style();
                let (ctx, desc_ops, direct_ops) =
                    crate::selector_ctx::snapshot_current_selector_env_with_theme(
                        NodeStateFlags::NONE,
                        &[],
                        NodeStateFlags::NONE,
                        &[],
                        false,
                        0,
                    );
                let cascaded = crate::selector_ctx::resolve_cascaded_style(
                    &base,
                    &ctx,
                    &desc_ops,
                    &direct_ops,
                );
                let csref = cascaded.as_style_ref();
                eff_bg = csref.resolved_bg(None).map(to_iced_color);
                eff_bw = csref.effective_border_widths()[0];
                eff_bc = resolve_border_color(&csref);
                eff_tc = csref.resolved_text_color(None).map(to_iced_color);
                eff_rad = csref.authored_border_radius().resolve_px_only();
            }
            let eff_r = match current_child_clamp_radius() {
                Some(clamped) => eff_rad.max_with(clamped),
                None => eff_rad,
            };
            let inh_op = crate::effects::current_inherited_fallback_opacity();
            let scale_a = |mut c: Color| -> Color {
                if inh_op < 0.999 {
                    c.a = (c.a * inh_op).clamp(0.0, 1.0);
                }
                c
            };
            if let Some(pal) = crate::selector_ctx::effective_forced_colors_palette(None) {
                let fc_bg = eff_bg
                    .filter(|c| c.a > 0.001)
                    .map(|_| Background::Color(scale_a(pal.canvas)));
                let fc_border_col = if eff_bw > 0.0 && eff_bc.a > 0.001 {
                    scale_a(pal.canvas_text)
                } else {
                    Color::TRANSPARENT
                };
                return container::Style {
                    text_color: Some(scale_a(pal.canvas_text)),
                    background: fc_bg,
                    border: Border {
                        color: fc_border_col,
                        width: eff_bw,
                        radius: corners_to_radius(eff_r),
                    },
                    shadow: Shadow::default(),
                    snap: false,
                };
            }
            container::Style {
                text_color: eff_tc.map(scale_a),
                background: eff_bg.map(|c| Background::Color(scale_a(c))),
                border: Border {
                    color: scale_a(eff_bc),
                    width: eff_bw,
                    radius: corners_to_radius(eff_r),
                },
                shadow: Shadow {
                    color: scale_a(shadow.color),
                    ..shadow
                },
                snap: false,
            }
        });
    }
    if !content_is_layout_delegate {
        let mut pad_mask = 0u8;
        if style.pad_top().is_some() { pad_mask |= 1; }
        if style.pad_right().is_some() { pad_mask |= 2; }
        if style.pad_bottom().is_some() { pad_mask |= 4; }
        if style.pad_left().is_some() { pad_mask |= 8; }
        if has_visual || pad_mask != 0 {
            return wrap_native_with_hint(c, style, bg_iss, bw_opt, tc_iss, pad_mask);
        }
    }
    c.into()
}

/// Shared native Iced `Container` fast path used by both `wrap_in_styled_container_with_state`
/// and `Container::tw(...)`. Preserves `current_z_pass()`, `is_suppressing_native_child_surface()`,
/// and `current_child_clamp_radius()`.
#[inline]
pub(crate) fn apply_native_container_fast<'a, Message, Theme, Renderer>(
    mut c: Container<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    align_x: Option<alignment::Horizontal>,
    align_y: Option<alignment::Vertical>,
    content_is_layout_delegate: bool,
    allow_surface_hint: bool,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::Renderer + 'a,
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
    let bg_iss = style.resolved_bg(None);
    let bg = bg_iss.map(to_iced_color);
    let bw_opt = style.uniform_border_width();
    let bw = bw_opt.unwrap_or(0.0);
    let border_color = if bw > 0.0 {
        resolve_border_color(style)
    } else {
        Color::TRANSPARENT
    };
    let shadow = match style.shadow() {
        Some(sh) => to_iced_shadow(sh, style.opacity()),
        None => Shadow::default(),
    };
    let tc_iss = style.resolved_text_color(None);
    let text_color = tc_iss.map(to_iced_color);
    let has_visual = bg.is_some()
        || (bw > 0.0 && border_color.a > 0.0)
        || shadow.color.a > 0.0
        || text_color.is_some();
    if has_visual {
        let border_radius = style.authored_border_radius().resolve_px_only();
        let bc_iss = (bw > 0.0).then(|| {
            style
                .resolved_border_color(None)
                .unwrap_or(DEFAULT_BORDER_COLOR)
        });
        let rad_authored = style.authored_border_radius();
        c = c.style(move |_theme: &Theme| {
            if current_z_pass().is_some_and(|z| z != 0) {
                return container::Style::default();
            }
            if crate::selector_ctx::take_suppress_native_child_surface() {
                return container::Style {
                    text_color,
                    ..container::Style::default()
                };
            }
            let (mut eff_bg, mut eff_bw, mut eff_bc, mut eff_tc, mut eff_rad) =
                (bg, bw, border_color, text_color, border_radius);
            if crate::selector_ctx::has_active_inherited_ops() {
                let hint = crate::selector_ctx::IssNativeStyleHint::from_parts(
                    bg_iss,
                    bc_iss,
                    bw_opt,
                    Some(rad_authored),
                    tc_iss,
                    0,
                );
                let base = hint.to_child_base_style();
                let (ctx, desc_ops, direct_ops) =
                    crate::selector_ctx::snapshot_current_selector_env_with_theme(
                        NodeStateFlags::NONE,
                        &[],
                        NodeStateFlags::NONE,
                        &[],
                        false,
                        0,
                    );
                let cascaded = crate::selector_ctx::resolve_cascaded_style(
                    &base,
                    &ctx,
                    &desc_ops,
                    &direct_ops,
                );
                let csref = cascaded.as_style_ref();
                eff_bg = csref.resolved_bg(None).map(to_iced_color);
                eff_bw = csref.effective_border_widths()[0];
                eff_bc = resolve_border_color(&csref);
                eff_tc = csref.resolved_text_color(None).map(to_iced_color);
                eff_rad = csref.authored_border_radius().resolve_px_only();
            }
            let eff_r = match current_child_clamp_radius() {
                Some(clamped) => eff_rad.max_with(clamped),
                None => eff_rad,
            };
            let inh_op = crate::effects::current_inherited_fallback_opacity();
            let scale_a = |mut c: Color| -> Color {
                if inh_op < 0.999 {
                    c.a = (c.a * inh_op).clamp(0.0, 1.0);
                }
                c
            };
            if let Some(pal) = crate::selector_ctx::effective_forced_colors_palette(None) {
                let fc_bg = eff_bg
                    .filter(|c| c.a > 0.001)
                    .map(|_| Background::Color(scale_a(pal.canvas)));
                let fc_border_col = if eff_bw > 0.0 && eff_bc.a > 0.001 {
                    scale_a(pal.canvas_text)
                } else {
                    Color::TRANSPARENT
                };
                return container::Style {
                    text_color: Some(scale_a(pal.canvas_text)),
                    background: fc_bg,
                    border: Border {
                        color: fc_border_col,
                        width: eff_bw,
                        radius: corners_to_radius(eff_r),
                    },
                    shadow: Shadow::default(),
                    snap: false,
                };
            }
            container::Style {
                text_color: eff_tc.map(scale_a),
                background: eff_bg.map(|c| Background::Color(scale_a(c))),
                border: Border {
                    color: scale_a(eff_bc),
                    width: eff_bw,
                    radius: corners_to_radius(eff_r),
                },
                shadow: Shadow {
                    color: scale_a(shadow.color),
                    ..shadow
                },
                snap: false,
            }
        });
    }
    // Attach a compact inline `Copy` `IssNativeContainer` surface/padding hint on styled or padded
    // leaf containers so an enclosing Tailwind v4 `*:*` host resolves `!important` cascade and
    // skips double-padding without heap allocations.
    if allow_surface_hint && !content_is_layout_delegate {
        let mut pad_mask = 0u8;
        if style.pad_top().is_some() { pad_mask |= 1; }
        if style.pad_right().is_some() { pad_mask |= 2; }
        if style.pad_bottom().is_some() { pad_mask |= 4; }
        if style.pad_left().is_some() { pad_mask |= 8; }
        if has_visual || pad_mask != 0 {
            return wrap_native_with_hint(c, style, bg_iss, bw_opt, tc_iss, pad_mask);
        }
    }
    c.into()
}

/// Returns `true` if `preset` is one of Tailwind's built-in live keyframe animations
/// (`animate-spin`, `animate-ping`, `animate-pulse`, or `animate-bounce`).
#[inline]
pub(crate) fn is_live_animation_preset(preset: iss_core::AnimationPreset) -> bool {
    matches!(
        preset,
        iss_core::AnimationPreset::Spin
            | iss_core::AnimationPreset::Ping
            | iss_core::AnimationPreset::Pulse
            | iss_core::AnimationPreset::Bounce
            | iss_core::AnimationPreset::Custom
    )
}

/// Returns `true` if `style` configures an active Tailwind keyframe animation (`animate-spin`,
/// `animate-ping`, `animate-pulse`, `animate-bounce`, or custom `animate-[...]` / `animate-*`)
/// either at the base level or in any variant/selector rule.
#[inline]
pub(crate) fn style_has_active_animation(style: &StyleRef<'_>) -> bool {
    style.has_active_animation_rule()
}

/// Returns `true` if `style` configures an active CSS transition (`transition-*` other than
/// `transition-none`, or `duration-* > 0`), either at the base level or in any variant.
#[inline]
pub(crate) fn style_has_transition(style: &StyleRef<'_>) -> bool {
    style.has_transition_rule()
}

/// O(1) `TypeId` check detecting when a direct child is an [`IssBox`] (which may carry
/// `mix-blend-*`, `backdrop-filter`, `isolate`, or `block_auto_width`), a block-level auto-width
/// `IssFlex` (`col_tw`), or a transparent scope wrapper (`dark_scope`, `theme_provider`, etc.),
/// so an enclosing hot-only `box_tw` routes through `IssBox` instead of a plain native `Container`.
#[inline]
fn child_needs_iss_box_host<Message, Theme, Renderer: iced::advanced::Renderer>(
    el: &Element<'_, Message, Theme, Renderer>,
) -> bool {
    let t = el.as_widget().tag();
    t == iced::advanced::widget::tree::Tag::of::<crate::iss_box::IssBoxTreeState>()
        || t == iced::advanced::widget::tree::Tag::of::<crate::iss_box::IssDynamicBoxTag>()
        || crate::flex_grid::is_block_flex_tag(t)
        || crate::flex_grid::is_backdrop_host_flex_tag(t)
        || crate::decorators::is_stack_tag(t)
        || t == iced::advanced::widget::tree::Tag::of::<crate::theme_scope::IssTransparentScopeTag>()
        || t == iced::advanced::widget::tree::Tag::of::<crate::layout_widgets::IssBoxDecorationTag>()
}

/// Returns `true` when `el` (or a descendant inside a flex/grid/stack delegate) may require an
/// enclosing [`crate::iss_box::IssBox`] backdrop host (`mix-blend-*` / `backdrop-*`), preventing
/// a styled `bg-*` flex/grid container from downgrading to a plain native `Container`.
#[inline]
fn child_needs_backdrop_host<Message, Theme, Renderer: iced::advanced::Renderer>(
    el: &Element<'_, Message, Theme, Renderer>,
) -> bool {
    crate::flex_grid::element_tag_may_need_backdrop_host(el.as_widget().tag())
}

/// Returns `true` when a layout container paints a visible background or border surface that
/// descendant `mix-blend-*` or `backdrop-*` elements may composite against.
#[inline]
fn style_paints_backdrop_surface(style: &StyleRef<'_>) -> bool {
    style.bg().is_some()
        || style.prop_mask().contains(iss_core::schema::PropId::BackgroundImage)
        || style.has_any_border_width_set()
}

#[inline]
pub(crate) fn style_needs_custom_outer_shadow(style: &StyleRef<'_>) -> bool {
    if !style.prop_mask().contains(iss_core::schema::PropId::BoxShadow) {
        return false;
    }
    let computed = crate::frame_context::compute_style_live(style, None);
    crate::effects::needs_custom_outer_shadow(&computed.surface.box_shadows)
}

/// Returns `true` when a layout-delegate style (`col_tw`, `row_tw`, `flex_tw`, `grid_tw`) carries
/// zero outer box properties (no sizing, padding, border, background, shadow, text color, or
/// container features), allowing the inner layout widget to be returned directly without a
/// redundant `Container` wrapper that would strip tight parent `limits.min()` constraints.
#[inline]
fn is_transparent_delegate_style(style: &StyleRef<'_>) -> bool {
    style.width().is_none()
        && style.height().is_none()
        && style.effective_max_width().is_none()
        && !style.has_padding()
        && !style.has_any_border_width_set()
        && style.bg().is_none()
        && style.border_color().is_none()
        && style.shadow().is_none()
        && style.text_color().is_none()
        && style.display() != Some(Display::Block)
        && !style.has_conditional_decls()
        && !style.has_transition_rule()
        && !style.has_active_animation_rule()
        && !style.features().contains(FeatureFlags::HAS_INTERACTIVITY)
        && !style.prop_mask().contains(iss_core::schema::PropId::BackgroundImage)
        && !style.has_selector_features()
        && !style.has_unresolved_dark()
        && !style.has_theme_tokens()
        && !style.has_before_or_after()
        && !style.is_hidden()
        && !style.is_sr_only()
        && FeatureFlags(style.features().0 & FeatureFlags::CONTAINER_MASK)
            .without(FeatureFlags::HAS_ALIGN_SNAP)
            .is_none()
        && !style_needs_iss_box_g7(style)
        && !style_needs_custom_outer_shadow(style)
}

/// Returns `true` when a layout delegate (`col_tw`, `row_tw`, `flex_tw`, `grid_tw`) relies on
/// parent tight `limits.min()` propagation (e.g. stretched by `grid_tw`, `items-stretch`, or a
/// definite-width `box_tw`) that native `iced::widget::Container::layout` (`&limits.loose()`)
/// would erase.
#[inline]
fn delegate_needs_tight_min_propagation(style: &StyleRef<'_>) -> bool {
    let (box_w, box_h, _) = resolve_box_lengths(style);
    matches!(box_w, Length::Shrink)
        || matches!(box_h, Length::Fixed(_) | Length::Fill)
        || (matches!(box_h, Length::Shrink)
            && (style.justify_content().is_some() || style.align_items().is_some()))
}

#[inline]
#[allow(clippy::too_many_arguments)]
pub(crate) fn wrap_in_styled_container_with_state<'a, Message, Theme, Renderer>(
    content: Element<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    align_x_override: Option<alignment::Horizontal>,
    align_y_override: Option<alignment::Vertical>,
    skip_user_padding: bool,
    force_iss_box: bool,
    forced_state: IssNodeState,
    content_is_layout_delegate: bool,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    // Zero-wrapper path for unstyled layout delegates (`col_tw(..., tw!("gap-2.5 items-center"))`):
    // avoids a redundant native `Container` whose `limits.loose()` would strip tight parent mins.
    if content_is_layout_delegate
        && forced_state.is_empty()
        && align_x_override.is_none()
        && align_y_override.is_none()
        && !force_iss_box
        && !skip_user_padding
        && is_transparent_delegate_style(style)
    {
        return content;
    }

    // CSS `display: contents` pass-through for static containers: omit box wrapper/chrome/insets.
    if style.display() == Some(Display::Contents)
        && !style.is_hidden()
        && !style.is_sr_only()
        && !style.has_conditional_decls()
        && !style.has_selector_features()
        && !style.has_unresolved_dark()
        && !style.has_theme_tokens()
        && !style.has_before_or_after()
        && forced_state.is_empty()
    {
        return content;
    }

    // Ultra-fast single-check path for plain `FeatureFlags::NONE` static boxes (strictly excluding
    // unflipped `HAS_LOGICAL_PROPS`, which route through `IssBoxMode::StaticLogical` so `dir_rtl`
    // flips live at layout/draw time without view-time TLS branching).
    // Note: multi-layer/large shadows (`shadow-lg/xl/2xl`) route through `IssBox` so they hit
    // `SHADOW_CACHE` instead of `iced_tiny_skia`'s uncached per-frame `quad.shadow` blur.
    let has_unflipped_logical =
        style.features().contains(FeatureFlags::HAS_LOGICAL_PROPS) && !style.rtl_flipped();
    if style.features().is_none()
        && style.display() != Some(Display::Contents)
        && !style.has_conditional_decls()
        && !style.has_transition_rule()
        && !style.has_active_animation_rule()
        && !style.prop_mask().contains(iss_core::schema::PropId::BackgroundImage)
        && !style_needs_iss_box_g7(style)
        && forced_state.is_empty()
        && align_x_override.is_none()
        && align_y_override.is_none()
        && !force_iss_box
        && !skip_user_padding
        && !style_needs_custom_outer_shadow(style)
        && if content_is_layout_delegate {
            !delegate_needs_tight_min_propagation(style)
                && !(style_paints_backdrop_surface(style) && child_needs_backdrop_host(&content))
        } else {
            !child_needs_iss_box_host(&content)
        }
    {
        return build_hot_native_container(content, style, content_is_layout_delegate);
    }

    if style.has_theme_tokens() && crate::theme_scope::has_active_iss_theme() {
        let resolved = crate::theme_scope::resolve_with_active_theme(&style.clone().into_owned());
        return wrap_in_styled_container_with_state(
            content,
            &resolved.as_style_ref(),
            align_x_override,
            align_y_override,
            skip_user_padding,
            force_iss_box,
            forced_state,
            content_is_layout_delegate,
        );
    }

    let has_pseudo = style.has_before_or_after();
    if has_pseudo
        || style.has_conditional_decls()
        || style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || style.has_live_unit_deps()
        || !forced_state.is_empty()
        || style.has_state_variants()
        || style_has_transition(style)
        || style_has_active_animation(style)
    {
        return wrap_in_dynamic_iss_box(
            content,
            style,
            align_x_override,
            align_y_override,
            skip_user_padding,
            forced_state,
            content_is_layout_delegate,
            has_pseudo,
        );
    }

    if style.is_statically_hidden() {
        return IssHidden::new().into();
    }

    // Zero-overhead native Iced `Container` fast path when no custom container ISS features
    // or unflipped logical properties are active.
    let container_features = FeatureFlags(style.features().0 & FeatureFlags::CONTAINER_MASK);
    let eff_features = if align_x_override.is_none() && align_y_override.is_none() {
        container_features.without(FeatureFlags::HAS_ALIGN_SNAP)
    } else {
        container_features
    };

    if !force_iss_box
        && !skip_user_padding
        && !has_unflipped_logical
        && eff_features.is_none()
        && !style_needs_iss_box_g7(style)
        && !style_needs_custom_outer_shadow(style)
        && if content_is_layout_delegate {
            !delegate_needs_tight_min_propagation(style)
                && !(style_paints_backdrop_surface(style) && child_needs_backdrop_host(&content))
        } else {
            !child_needs_iss_box_host(&content)
        }
    {
        return apply_native_container_fast(
            Container::new(content),
            style,
            align_x_override,
            align_y_override,
            content_is_layout_delegate,
            true,
        );
    }

    wrap_in_iss_box(
        content,
        style,
        align_x_override,
        align_y_override,
        skip_user_padding,
        content_is_layout_delegate,
    )
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wrap_in_iss_box<'a, Message, Theme, Renderer>(
    content: Element<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    align_x_override: Option<alignment::Horizontal>,
    align_y_override: Option<alignment::Vertical>,
    skip_user_padding: bool,
    content_is_layout_delegate: bool,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    let cfg = build_iss_box_config_and_inner(
        style,
        align_x_override,
        align_y_override,
        skip_user_padding,
        content_is_layout_delegate,
    );
    let (inner_elem, has_wrapped_scrollable) = wrap_scrollable_if_needed(
        content,
        style,
        align_x_override,
        align_y_override,
        skip_user_padding,
        &IssNodeState::NONE,
    );
    if style.features().contains(FeatureFlags::HAS_LOGICAL_PROPS) && !style.rtl_flipped() {
        let rtl_ctx = iss_core::EvalCtx {
            direction: iss_core::IssDirection::Rtl,
            ..iss_core::EvalCtx::default()
        };
        let rtl_style = iss_core::evaluate(style, &rtl_ctx);
        let rtl_sref = rtl_style.as_style_ref();
        let rtl_align_x = if matches!(style.text_align(), Some(TextAlign::Start | TextAlign::End))
            && resolve_box_alignment(style, false).0.is_none()
        {
            match rtl_sref.text_align() {
                Some(TextAlign::Right) => Some(alignment::Horizontal::Right),
                Some(TextAlign::Left) => Some(alignment::Horizontal::Left),
                _ => align_x_override,
            }
        } else {
            align_x_override
        };
        let rtl_cfg = build_iss_box_config_and_inner(
            &rtl_sref,
            rtl_align_x,
            align_y_override,
            skip_user_padding,
            content_is_layout_delegate,
        );
        return IssBox::new_static_logical(inner_elem, cfg, rtl_cfg, has_wrapped_scrollable).into();
    }
    IssBox::new_static(inner_elem, cfg, has_wrapped_scrollable).into()
}

/// Builds a complete [`IssBoxConfig`] from a resolved style using ONE single-pass live
/// `StyleSpec::compute()` + live verified [`crate::runtime::IssRuntime::consume_computed`] call
/// (zero redundant `compute_default()` invocations).
pub(crate) fn build_iss_box_config_and_inner(
    style: &StyleRef<'_>,
    align_x_override: Option<alignment::Horizontal>,
    align_y_override: Option<alignment::Vertical>,
    skip_user_padding: bool,
    content_is_layout_delegate: bool,
) -> IssBoxConfig {
    build_iss_box_config_with_ctx(
        style,
        None,
        align_x_override,
        align_y_override,
        skip_user_padding,
        content_is_layout_delegate,
    )
}

/// Like [`build_iss_box_config_and_inner`], passing an active [`SelectorEvalContext`] directly
/// into the single live `StyleSpec::compute_with_ctx` pass.
pub(crate) fn build_iss_box_config_with_ctx(
    style: &StyleRef<'_>,
    sel_ctx: Option<&SelectorEvalContext>,
    align_x_override: Option<alignment::Horizontal>,
    align_y_override: Option<alignment::Vertical>,
    skip_user_padding: bool,
    content_is_layout_delegate: bool,
) -> IssBoxConfig {
    use iss_core::schema::PropId;
    use iss_core::values::{ResolvedLength, ResolvedSize};

    let mask = style.prop_mask();
    let computed = std::sync::Arc::new(crate::frame_context::compute_style_live(style, sel_ctx));
    let rt = crate::runtime::IssRuntime::consume_computed(&computed);
    let computed_tokens = std::sync::Arc::clone(&computed.tokens);

    let border_styles = rt.border_styles;
    let border_widths = {
        let side_styles = border_styles.sides();
        let mut w = rt.border_widths;
        for i in 0..4 {
            if side_styles[i].is_none_or_hidden() {
                w[i] = 0.0;
            }
        }
        w
    };
    let u_pad = if skip_user_padding {
        Padding::ZERO
    } else {
        Padding {
            top: rt.padding_px[0],
            right: rt.padding_px[1],
            bottom: rt.padding_px[2],
            left: rt.padding_px[3],
        }
    };
    let b_pad = Padding {
        top: border_widths[0],
        right: border_widths[1],
        bottom: border_widths[2],
        left: border_widths[3],
    };
    let extra = if rt.box_sizing == BoxSizing::Content {
        Size::new(
            rt.padding_px[3] + rt.padding_px[1] + border_widths[3] + border_widths[1],
            rt.padding_px[0] + rt.padding_px[2] + border_widths[0] + border_widths[2],
        )
    } else {
        Size::ZERO
    };

    let pos = mask.contains(PropId::Position).then_some(rt.position);
    let abs_stretch_x =
        is_out_of_flow_position(pos) && rt.inset_definite[3] && rt.inset_definite[1];
    let abs_stretch_y =
        is_out_of_flow_position(pos) && rt.inset_definite[0] && rt.inset_definite[2];

    let mut width = match &computed.layout.width {
        ResolvedSize::Length(ResolvedLength::Px(px)) => Length::Fixed(*px + extra.width),
        ResolvedSize::Ch(c) => Length::Fixed(*c * 8.0 + extra.width),
        ResolvedSize::Length(
            ResolvedLength::Percent(_)
            | ResolvedLength::Linear { .. }
            | ResolvedLength::Calc(_),
        ) => Length::Fill,
        ResolvedSize::Auto
        | ResolvedSize::None
        | ResolvedSize::MinContent
        | ResolvedSize::MaxContent
        | ResolvedSize::FitContent => {
            if abs_stretch_x
                || (mask.contains(PropId::Display)
                    && rt.display == Display::Block
                    && !matches!(
                        rt.float,
                        Float::Left | Float::Right | Float::Start | Float::End
                    ))
            {
                Length::Fill
            } else {
                Length::Shrink
            }
        }
    };
    let mut height = match &computed.layout.height {
        ResolvedSize::Length(ResolvedLength::Px(px)) => Length::Fixed(*px + extra.height),
        ResolvedSize::Ch(c) => Length::Fixed(*c * 8.0 + extra.height),
        ResolvedSize::Length(
            ResolvedLength::Percent(_)
            | ResolvedLength::Linear { .. }
            | ResolvedLength::Calc(_),
        ) => Length::Fill,
        ResolvedSize::Auto
        | ResolvedSize::None
        | ResolvedSize::MinContent
        | ResolvedSize::MaxContent
        | ResolvedSize::FitContent => {
            if abs_stretch_y {
                Length::Fill
            } else {
                Length::Shrink
            }
        }
    };
    let is_flex_grow = rt.flex_grow > 0.0;
    let is_flex_1 = is_flex_grow && rt.flex_basis_zero_pct;
    if is_flex_1 {
        let has_w = !matches!(computed.layout.width, ResolvedSize::Auto | ResolvedSize::None);
        let has_h = !matches!(computed.layout.height, ResolvedSize::Auto | ResolvedSize::None);
        match (has_w, has_h) {
            (false, true) => width = Length::Fill,
            (true, false) => height = Length::Fill,
            (false, false) => width = Length::Fill,
            (true, true) => {}
        }
    }
    let needs_sized = rt.needs_sized
        || (extra.width > 0.0 && rt.width_definite)
        || (extra.height > 0.0 && rt.height_definite);

    let max_width = match &computed.layout.max_width {
        ResolvedSize::Length(ResolvedLength::Px(mw)) => *mw + extra.width,
        ResolvedSize::Ch(c) => *c * 8.0 + extra.width,
        _ => f32::INFINITY,
    };
    let max_height = match &computed.layout.max_height {
        ResolvedSize::Length(ResolvedLength::Px(mh)) => *mh + extra.height,
        ResolvedSize::Ch(c) => *c * 8.0 + extra.height,
        _ => f32::INFINITY,
    };

    let border_radius = style.authored_border_radius();
    let has_radius = rt.has_border_radius;
    let is_scrollable = matches!(rt.overflow_x, Overflow::Auto | Overflow::Scroll)
        || matches!(rt.overflow_y, Overflow::Auto | Overflow::Scroll)
        || matches!(
            rt.scroll_snap_type,
            ScrollSnapType::X | ScrollSnapType::Y | ScrollSnapType::Both
        );
    let is_truncate = mask.contains(PropId::TextOverflow)
        && computed
            .text
            .reset
            .as_deref()
            .is_some_and(|r| r.text_overflow == TextOverflow::Ellipsis)
        && matches!(rt.overflow_x, Overflow::Hidden | Overflow::Clip);
    let is_clipped = !is_scrollable
        && (matches!(rt.overflow_x, Overflow::Hidden | Overflow::Clip)
            || matches!(rt.overflow_y, Overflow::Hidden | Overflow::Clip)
            || is_truncate);
    let (clip_x, clip_y, clip_rounded) = if is_scrollable {
        (true, true, has_radius)
    } else if is_clipped {
        let mut cx = matches!(rt.overflow_x, Overflow::Hidden | Overflow::Clip) || is_truncate;
        let mut cy = matches!(rt.overflow_y, Overflow::Hidden | Overflow::Clip);
        if rt.overflow_x == Overflow::Hidden && rt.overflow_y == Overflow::Visible {
            cy = true;
        }
        if rt.overflow_y == Overflow::Hidden && rt.overflow_x == Overflow::Visible {
            cx = true;
        }
        (cx, cy, cx && cy && has_radius)
    } else {
        (false, false, false)
    };
    let clip_margin = if rt.overflow_x == Overflow::Clip || rt.overflow_y == Overflow::Clip {
        rt.overflow_clip_margin_px
    } else {
        0.0
    };
    let (pos_mode, has_position, is_relative) = match pos {
        Some(Position::Absolute) => (PosMode::Absolute, true, false),
        Some(Position::Fixed) => (PosMode::Fixed, true, false),
        Some(Position::Sticky) => (PosMode::Sticky, true, false),
        Some(Position::Relative) => (PosMode::Relative, true, true),
        _ => (PosMode::None, false, false),
    };
    let (z_index, z_explicit) = match rt.z_index {
        ZIndex::Value(v) => (v, true),
        ZIndex::Auto => {
            if matches!(pos_mode, PosMode::Sticky | PosMode::Fixed) {
                (1, true)
            } else {
                (0, false)
            }
        }
    };
    let ring_width = rt.ring_width;
    let ring_inset = rt.ring_inset;
    let ring_color = if ring_width > 0.0 {
        if style.has_explicit_ring_color() {
            rt.ring_color.map(to_iced_color)
        } else {
            None
        }
    } else {
        Some(Color::TRANSPARENT)
    };
    let inset_ring_width = rt.inset_ring_width;
    let inset_ring_color = if inset_ring_width > 0.0 {
        if style.has_explicit_inset_ring_color() {
            rt.inset_ring_color.map(to_iced_color)
        } else {
            None
        }
    } else {
        Some(Color::TRANSPARENT)
    };
    let has_flex_grid = style.has_flex_grid_item_meta();
    let flex_grid = if has_flex_grid {
        let baseline_hint = mask.contains(PropId::FontSize).then(|| {
            let sz = rt.font_size_px;
            let lh = rt.line_height.to_abs_px(sz);
            let content_offset = match (
                mask.contains(PropId::AlignItems).then_some(rt.align_items),
                &computed.layout.height,
            ) {
                (Some(AlignItems::Center), ResolvedSize::Length(ResolvedLength::Px(h))) => {
                    ((*h - border_widths[0] - border_widths[2] - rt.padding_px[0] - rt.padding_px[2] - lh) * 0.5).max(0.0)
                }
                (Some(AlignItems::End), ResolvedSize::Length(ResolvedLength::Px(h))) => {
                    (*h - border_widths[0] - border_widths[2] - rt.padding_px[0] - rt.padding_px[2] - lh).max(0.0)
                }
                _ => 0.0,
            };
            border_widths[0]
                + rt.padding_px[0]
                + content_offset
                + crate::typography::shaper::blink_estimated_baseline_y(sz, lh)
        });
        FlexGridItemMeta {
            flex_basis: style.flex_basis(),
            flex_grow: mask.contains(PropId::FlexGrow).then_some(rt.flex_grow),
            flex_shrink: mask.contains(PropId::FlexShrink).then_some(rt.flex_shrink),
            order: rt.order,
            grid_col_start: mask.contains(PropId::GridColumnStart).then_some(rt.grid_col_start),
            grid_col_end: mask.contains(PropId::GridColumnEnd).then_some(rt.grid_col_end),
            grid_row_start: mask.contains(PropId::GridRowStart).then_some(rt.grid_row_start),
            grid_row_end: mask.contains(PropId::GridRowEnd).then_some(rt.grid_row_end),
            align_self: mask.contains(PropId::AlignSelf).then_some(rt.align_self),
            justify_self: mask.contains(PropId::JustifySelf).then_some(rt.justify_self),
            has_explicit_width: rt.width_definite,
            has_explicit_height: rt.height_definite,
            has_dynamic_width: style.has_conditional_width(),
            has_dynamic_height: style.has_conditional_height(),
            min_width: style.effective_min_width(),
            max_width: style.effective_max_width(),
            min_height: style.effective_min_height(),
            max_height: style.effective_max_height(),
            baseline_hint,
            vertical_align: mask.contains(PropId::VerticalAlign).then_some(rt.vertical_align),
            font_size: rt.font_size_px,
            min_box_x: rt.padding_px[3] + rt.padding_px[1] + border_widths[3] + border_widths[1],
            min_box_y: rt.padding_px[0] + rt.padding_px[2] + border_widths[0] + border_widths[2],
            content_extra_x: extra.width,
            content_extra_y: extra.height,
            margin_auto_mask: rt.margin_auto_mask,
        }
    } else {
        FlexGridItemMeta {
            has_explicit_width: rt.width_definite,
            has_explicit_height: rt.height_definite,
            has_dynamic_width: style.has_conditional_width(),
            has_dynamic_height: style.has_conditional_height(),
            // `vertical-align` positions inline-level boxes in an inline formatting context
            // line box even when no flex/grid item property is authored.
            vertical_align: mask.contains(PropId::VerticalAlign).then_some(rt.vertical_align),
            content_extra_x: extra.width,
            content_extra_y: extra.height,
            margin_auto_mask: rt.margin_auto_mask,
            ..FlexGridItemMeta::default()
        }
    };
    let border_side_props = [
        PropId::BorderTopColor,
        PropId::BorderRightColor,
        PropId::BorderBottomColor,
        PropId::BorderLeftColor,
    ];
    let border_deferred: [Option<crate::deferred_color::DeferredColor>; 4] =
        std::array::from_fn(|i| {
            if mask.contains(border_side_props[i]) {
                crate::deferred_color::DeferredColor::from_style(style, border_side_props[i])
            } else {
                None
            }
        });
    let border_colors = if border_widths.iter().any(|&w| w > 0.0)
        && !border_styles.is_all_none_or_hidden()
    {
        let side_props = [
            PropId::BorderTopColor,
            PropId::BorderRightColor,
            PropId::BorderBottomColor,
            PropId::BorderLeftColor,
        ];
        let side_kws = style.border_side_color_keywords();
        let resolve_side = |idx: usize| {
            if side_kws[idx].is_some() || border_deferred[idx].is_some() {
                None
            } else if mask.contains(side_props[idx]) {
                Some(to_iced_color(rt.border_colors[idx]))
            } else {
                None
            }
        };
        [
            resolve_side(0),
            resolve_side(1),
            resolve_side(2),
            resolve_side(3),
        ]
    } else {
        [Some(Color::TRANSPARENT); 4]
    };
    let outline = computed.surface.outline.map(|o| {
        let opt_col = match style.outline_color() {
            Some(OutlineColor::Current | OutlineColor::Inherit) => None,
            Some(OutlineColor::Color(_)) => Some(to_iced_color(o.color)),
            None if mask.contains(PropId::OutlineColor) => Some(to_iced_color(o.color)),
            None => None,
        };
        (o.width_px, o.style, opt_col, o.offset_px)
    });
    let opacity = rt.opacity;
    let bg_deferred = if mask.contains(PropId::BackgroundColor) {
        crate::deferred_color::DeferredColor::from_style(style, PropId::BackgroundColor)
    } else {
        None
    };
    let bg_is_current = mask.contains(PropId::BackgroundColor)
        && (style.bg_color_keyword().is_some() || bg_deferred.is_some());
    let own_color_scheme = mask
        .contains(PropId::ColorScheme)
        .then_some(computed.interaction.color_scheme);
    let raw_bg = if bg_is_current {
        None
    } else {
        rt.background_color.map(to_iced_color)
    };
    let text_deferred = if mask.contains(PropId::Color) {
        crate::deferred_color::DeferredColor::from_style(style, PropId::Color)
    } else {
        None
    };
    // `text-current` / `text-inherit` and deferred `light-dark()` colors resolve at draw time
    // against the inherited color; baking `rt.color` here would clobber it with the initial color.
    let raw_text_color = (mask.contains(PropId::Color)
        && style.text_color_keyword().is_none()
        && text_deferred.is_none())
    .then(|| to_iced_color(rt.color));
    let (filter_chain, backdrop_filter_chain) = match computed.effects.as_deref() {
        Some(eff) => (eff.filters.clone(), eff.backdrop_filters.clone()),
        None => (
            iss_core::values::FilterChain::EMPTY,
            iss_core::values::FilterChain::EMPTY,
        ),
    };
    let raw_shadow = style
        .shadow()
        .map(|sh| to_iced_shadow(sh, None))
        .unwrap_or_default();
    let has_mix_blend = rt.mix_blend_mode != MixBlendMode::Normal;
    let has_backdrop_filter = rt.has_backdrop_filter;
    let opaque_surface = crate::iss_box::is_opaque_box_surface(
        raw_bg,
        &computed.surface.background_layers,
        opacity,
        has_mix_blend,
        has_backdrop_filter,
    );
    let is_abs_cb = matches!(
        pos,
        Some(Position::Relative | Position::Absolute | Position::Fixed | Position::Sticky)
    ) || rt.has_transforms
        || rt.has_perspective
        || rt.has_filters
        || rt.has_backdrop_filter;
    let has_transform = rt.has_transforms;
    let margin = rt.margin_px;
    let isolated = computed.creates_stacking_context();
    let backdrop_root = computed.creates_backdrop_root();
    let inherited_typo =
        crate::frame_context::InheritedTypoFrame::from_computed(style, &computed).map(Box::new);
    let inherited_control = {
        let has_accent = mask.contains(PropId::AccentColor)
            && !matches!(style.accent_color(), Some(iss_core::AccentColor::Inherit));
        let has_scheme = mask.contains(PropId::ColorScheme);
        if has_accent || has_scheme {
            Some(crate::frame_context::InheritedControlFrame {
                accent: has_accent.then_some(computed.interaction.accent_color),
                color_scheme: has_scheme.then_some(computed.interaction.color_scheme),
            })
        } else {
            None
        }
    };
    let line_height = mask.contains(PropId::LineHeight).then_some(match rt.line_height {
        iss_core::values::ResolvedLineHeight::Relative(r) => LineHeight::Relative(r),
        iss_core::values::ResolvedLineHeight::AbsolutePx(px) => LineHeight::Absolute(px),
    });
    let cursor = mask.contains(PropId::Cursor).then_some(rt.cursor_kind);
    let cursor_custom = style.cursor_custom().map(str::to_owned);
    let pointer_events = mask.contains(PropId::PointerEvents).then_some(rt.pointer_events);
    let resize = mask.contains(PropId::Resize).then_some(rt.resize);
    let user_select = mask.contains(PropId::UserSelect).then_some(rt.user_select);
    let forced_color_adjust = mask
        .contains(PropId::ForcedColorAdjust)
        .then_some(rt.forced_color_adjust);
    let overscroll_x = mask.contains(PropId::OverscrollX).then_some(rt.overscroll_x);
    let overscroll_y = mask.contains(PropId::OverscrollY).then_some(rt.overscroll_y);
    let display_opt = mask.contains(PropId::Display).then_some(rt.display);
    let flex_dir_opt = mask.contains(PropId::FlexDirection).then_some(rt.flex_direction);
    let is_explicit_row_flex = matches!(
        flex_dir_opt,
        Some(FlexDirection::Row | FlexDirection::RowReverse)
    ) || (matches!(display_opt, Some(Display::Flex | Display::InlineFlex))
        && !matches!(
            flex_dir_opt,
            Some(FlexDirection::Col | FlexDirection::ColReverse)
        ));
    let is_block_container = matches!(
        display_opt,
        Some(Display::Block | Display::InlineBlock | Display::Inline)
    );
    let allow_overflow_x = !is_scrollable
        && !clip_x
        && mask.contains(PropId::OverflowX)
        && rt.overflow_x == Overflow::Visible;
    let allow_overflow_y = !is_scrollable
        && !clip_y
        && mask.contains(PropId::OverflowY)
        && rt.overflow_y == Overflow::Visible;
    let will_change = computed
        .effects
        .as_deref()
        .and_then(|e| {
            let h = e.compositor_hint;
            if h.0 & iss_core::values::CompositorHint::WILL_CHANGE_TRANSFORM.0 != 0 {
                Some(WillChange::Transform)
            } else if h.0 & iss_core::values::CompositorHint::WILL_CHANGE_SCROLL.0 != 0 {
                Some(WillChange::Scroll)
            } else if h.0 & iss_core::values::CompositorHint::WILL_CHANGE_CONTENTS.0 != 0 {
                Some(WillChange::Contents)
            } else {
                None
            }
        })
        .or_else(|| crate::interactivity::resolve_effective_will_change(style));

    IssBoxConfig {
        source_spec: style.clone().into_owned(),
        computed,
        width,
        height,
        max_width,
        max_height,
        border_pad: b_pad,
        user_pad: u_pad,
        has_percent_padding: !skip_user_padding && rt.has_percent_padding,
        align_x: align_x_override,
        align_y: align_y_override,
        content_is_layout_delegate,
        is_explicit_row_flex,
        is_block_container,
        background: raw_bg,
        bg_is_current,
        bg_deferred,
        border_deferred,
        text_deferred,
        own_color_scheme,
        bg_current_color_source: style
            .has_bg_image_current_color()
            .then(|| Box::new(style.clone().into_owned())),
        filter_chain,
        backdrop_filter_chain,
        shadow_preset: style.shadow(),
        opacity,
        border_widths,
        border_colors,
        border_styles,
        border_radius,
        shadow: raw_shadow,
        text_color: raw_text_color,
        line_height,
        outline,
        is_scrollable,
        is_clipped,
        clip_x,
        clip_y,
        clip_rounded,
        clip_margin,
        allow_overflow_x,
        allow_overflow_y,
        overscroll_x,
        overscroll_y,
        aspect_ratio: rt.aspect_ratio.ratio(),
        needs_sized,
        style_width: style.effective_width(),
        style_height: style.effective_height(),
        min_width: style.effective_min_width(),
        max_width_len: style.effective_max_width(),
        min_height: style.effective_min_height(),
        max_height_len: style.effective_max_height(),
        content_extra: extra,
        flex_grow: is_flex_grow,
        is_flex_1,
        abs_stretch_x,
        abs_stretch_y,
        ring_width,
        ring_color,
        ring_inset,
        inset_ring_width,
        inset_ring_color,
        visibility: rt.visibility,
        sr_only: rt.sr_only,
        is_contents: display_opt == Some(Display::Contents),
        margin,
        has_margin: rt.has_margin,
        has_percent_margin: rt.has_percent_margin,
        margin_auto_mask: rt.margin_auto_mask,
        pos_mode,
        pos_top: style.pos_top(),
        pos_right: style.pos_right(),
        pos_bottom: style.pos_bottom(),
        pos_left: style.pos_left(),
        cursor,
        pointer_events,
        resize,
        touch_action: rt.touch_action,
        user_select,
        will_change,
        forced_color_adjust,
        inherited_typo,
        inherited_control,
        explicit_direction: style.direction(),
        extras: IssBoxExtras::pack(
            cursor_custom,
            style
                .has_scoped_tokens()
                .then(|| std::sync::Arc::clone(&computed_tokens)),
        ),
        meta: IssItemMeta {
            has_position,
            is_relative,
            is_abs_cb,
            is_absolute: matches!(pos_mode, PosMode::Absolute | PosMode::Fixed),
            has_transform,
            z_index,
            z_explicit,
            isolated,
            backdrop_root,
            has_mix_blend,
            has_backdrop_filter,
            opaque_surface,
            is_clipped: clip_x && clip_y,
            has_pointer_events_auto: pointer_events == Some(PointerEvents::Auto),
            float: mask.contains(PropId::Float).then_some(rt.float),
            clear: mask.contains(PropId::Clear).then_some(rt.clear),
            shape_outside: style.shape_outside().unwrap_or_default(),
            establishes_bfc: clip_x
                || clip_y
                || is_scrollable
                || !mask.contains(PropId::Display)
                || matches!(
                    rt.display,
                    Display::FlowRoot
                        | Display::Flex
                        | Display::Grid
                        | Display::Table
                        | Display::InlineBlock
                        | Display::InlineFlex
                        | Display::InlineGrid
                ),
            is_inline_level: mask.contains(PropId::Display)
                && matches!(
                    rt.display,
                    Display::Inline
                        | Display::InlineBlock
                        | Display::InlineFlex
                        | Display::InlineGrid
                ),
            break_before: mask.contains(PropId::BreakBefore).then_some(rt.break_before),
            break_after: mask.contains(PropId::BreakAfter).then_some(rt.break_after),
            break_inside: mask.contains(PropId::BreakInside).then_some(rt.break_inside),
            column_span: style.column_span().unwrap_or(ColumnSpan::None),
            margin_top: margin[0],
            margin_right: margin[1],
            margin_bottom: margin[2],
            margin_left: margin[3],
            has_flex_grid,
            flex_grid,
            scroll_snap_align: mask.contains(PropId::ScrollSnapAlign).then_some(rt.scroll_snap_align),
            scroll_snap_stop: mask.contains(PropId::ScrollSnapStop).then_some(rt.scroll_snap_stop),
            scroll_margin: rt.scroll_margin_px,
            block_auto_width: false,
            is_sr_only: rt.sr_only,
        },
    }
}

#[inline]
fn wrap_inert_space_if_needed<'a, T, Message, Theme, Renderer>(
    content: T,
) -> Element<'a, Message, Theme, Renderer>
where
    T: Into<Element<'a, Message, Theme, Renderer>>,
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    let is_space = std::mem::size_of::<T>() == std::mem::size_of::<iced::widget::Space>()
        && std::any::type_name::<T>() == std::any::type_name::<iced::widget::Space>();
    let el = content.into();
    if is_space
        && el.as_widget().tag() == iced::advanced::widget::tree::Tag::stateless()
        && el.as_widget().children().is_empty()
    {
        crate::selector_box::IssInertSpace::new(el).into()
    } else {
        el
    }
}

/// Wraps any element in a Tailwind-styled container (zero-overhead native `Container` fast path
/// when `features == FeatureFlags::NONE`, or unified single-allocation [`IssBox`] otherwise).
#[inline]
pub fn box_tw<'a, 's, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    let style = classes.into_iss();
    let content_el = wrap_inert_space_if_needed(content);
    if style.features().is_none()
        && style.display() != Some(Display::Contents)
        && !style.has_conditional_decls()
        && !style.has_transition_rule()
        && !style.has_active_animation_rule()
        && !style.prop_mask().contains(iss_core::schema::PropId::BackgroundImage)
        && !style_needs_iss_box_g7(&style)
        && !style_needs_custom_outer_shadow(&style)
        && !child_needs_iss_box_host(&content_el)
    {
        return build_hot_native_container(content_el, &style, false);
    }
    box_tw_state(content_el, style, IssNodeState::NONE)
}

/// Like [`box_tw`], with an explicit deterministic [`IssNodeState`] (e.g. `hovered`, `checked`,
/// `focused`, `invalid`, `empty`) for controlled interactive states and static parity renders.
#[inline]
pub fn box_tw_state<'a, 's, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
    state: IssNodeState,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    let style = classes.into_iss();
    let content_el = wrap_inert_space_if_needed(content);
    if style.features().is_none()
        && style.display() != Some(Display::Contents)
        && !style.has_conditional_decls()
        && !style.has_transition_rule()
        && !style.has_active_animation_rule()
        && !style.prop_mask().contains(iss_core::schema::PropId::BackgroundImage)
        && !style_needs_iss_box_g7(&style)
        && state.is_empty()
        && !style_needs_custom_outer_shadow(&style)
        && !child_needs_iss_box_host(&content_el)
    {
        return build_hot_native_container(content_el, &style, false);
    }
    let (align_x, align_y) = resolve_box_alignment(&style, false);
    wrap_in_styled_container_with_state(
        content_el,
        &style,
        align_x,
        align_y,
        false,
        false,
        state,
        false,
    )
}

/// Differential-check helper forcing the full [`IssBox`] path even when `features == FeatureFlags::NONE`.
#[doc(hidden)]
pub fn box_tw_force_iss_box<'a, 's, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    let style = classes.into_iss();
    let (align_x, align_y) = resolve_box_alignment(&style, false);
    wrap_in_styled_container(content.into(), &style, align_x, align_y, false, true)
}

/// Differential-check helper for `col_tw` forcing the full [`IssBox`] path.
#[doc(hidden)]
pub fn col_tw_force_iss_box<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    col_tw_impl(children, &classes.into_iss(), true)
}

/// Differential-check helper for `row_tw` forcing the full [`IssBox`] path.
#[doc(hidden)]
pub fn row_tw_force_iss_box<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    row_tw_impl(children, &classes.into_iss(), true)
}
