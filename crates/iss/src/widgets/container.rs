//! Native Iced `Container` fast path, unified [`IssBox`] fallback wrapper, and box constructors.

use iced::alignment;
use iced::border::Border;
use iced::widget::{container, image as iced_widget_image, scrollable, Container, Scrollable, Space};
use iced::{Background, Color, Element, Length, Padding, Shadow, Size};

use iss_core::*;

use crate::decorators::{
    corners_to_radius, current_child_clamp_radius, current_z_pass,
};
use crate::flex_grid::FlexGridItemMeta;
use crate::iss_box::{IssBox, IssBoxConfig, IssBoxExtras, IssItemMeta, PosMode};
use crate::layout_m5::IssHidden;
use crate::selector_box::IssSelectorBox;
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
pub(super) fn border_padding(style: &StyleRef<'_>) -> Padding {
    let [bt, br, bb, bl] = style.effective_border_widths();
    Padding { top: bt, right: br, bottom: bb, left: bl }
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
    let needs_sized_wrapper = matches!(w_opt, Some(IssLength::Fraction(_, _) | IssLength::Percent(_)))
        || matches!(h_opt, Some(IssLength::Fraction(_, _) | IssLength::Percent(_)))
        || style.effective_min_width().is_some()
        || style.effective_min_height().is_some()
        || style.effective_max_width().is_some()
        || style.effective_max_height().is_some();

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
            match style.opacity() {
                Some(op) => DEFAULT_BORDER_COLOR.with_opacity(op),
                None => DEFAULT_BORDER_COLOR,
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
        let lh = match style.resolved_line_height() {
            Some(LineHeight::Absolute(px)) => px,
            Some(LineHeight::Relative(r)) => (sz * r).round(),
            None => (sz * 1.3).round(),
        };
        let content_offset = match (style.align_items(), style.effective_height()) {
            (Some(AlignItems::Center), Some(IssLength::Px(h))) => {
                ((h - bt - bb - pt - pb - lh) * 0.5).max(0.0)
            }
            (Some(AlignItems::End), Some(IssLength::Px(h))) => {
                (h - bt - bb - pt - pb - lh).max(0.0)
            }
            _ => 0.0,
        };
        bt + pt + content_offset + lh * 0.5 + sz * 0.35
    });
    let [pt, pr, pb, pl] = style.resolved_padding();
    let [bt, br, bb, bl] = style.effective_border_widths();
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
        has_explicit_width: style.effective_width().is_some(),
        has_explicit_height: style.effective_height().is_some(),
        min_width: style.effective_min_width(),
        max_width: style.effective_max_width(),
        min_height: style.effective_min_height(),
        max_height: style.effective_max_height(),
        baseline_hint,
        vertical_align: style.vertical_align(),
        font_size: style.font_size().unwrap_or(16.0),
        min_box_x: pl + pr + bl + br,
        min_box_y: pt + pb + bt + bb,
    }
}

#[inline]
pub(crate) fn resolve_box_lengths_pub(style: &StyleRef<'_>) -> (Length, Length, bool) {
    resolve_box_lengths(style)
}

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
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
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
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
{
    let has_selector_features = style.has_selector_features() || !forced_state.is_empty();
    if has_selector_features {
        let is_empty = forced_state.flags().contains(NodeStateFlags::EMPTY);
        let direct_entries = style.direct_child_entries();
        let inner = if !content_is_layout_delegate
            && !direct_entries.is_empty()
            && content.as_widget().tag()
                != iced::advanced::widget::tree::Tag::of::<crate::selector_ctx::IssSelectorTreeState>()
        {
            IssSelectorBox::direct_child_host(content).into()
        } else {
            content
        };
        return IssSelectorBox::new(
            inner,
            style.clone().into_owned(),
            align_x_override,
            align_y_override,
            skip_user_padding,
            forced_state.flags(),
            content_is_layout_delegate,
            is_empty,
        )
        .into();
    }

    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }

    // Zero-overhead native Iced `Container` fast path when no custom container ISS features
    // and no `hover:` variants are active. Checking `VariantKey::HOVER` before computing
    // `StateStyle` keeps non-hover responsive/dark cards completely free of hover overhead.
    let container_features = FeatureFlags(style.features().0 & FeatureFlags::CONTAINER_MASK);
    let eff_features = if align_x_override.is_none() && align_y_override.is_none() {
        container_features.without(FeatureFlags::HAS_ALIGN_SNAP)
    } else {
        container_features
    };

    let has_hover_variant = !style.variants().is_empty()
        && style
            .variants()
            .iter()
            .any(|v| v.key.contains(VariantKey::HOVER));

    let hover_state = if has_hover_variant {
        let hs = style.hover_state();
        if hs.is_empty() { None } else { Some(hs) }
    } else {
        None
    };

    if !force_iss_box && !skip_user_padding && eff_features.is_none() && hover_state.is_none() {
        let (width, height, _) = resolve_box_lengths(style);
        let max_width = match style.effective_max_width() {
            Some(IssLength::Px(mw)) => mw,
            Some(IssLength::Ch(c)) => c * 8.0,
            _ => f32::INFINITY,
        };
        let mut c = Container::new(content)
            .padding(effective_padding(style))
            .width(width)
            .height(height);
        if max_width.is_finite() {
            c = c.max_width(max_width);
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
                if crate::selector_ctx::is_suppressing_native_child_surface() {
                    return container::Style {
                        text_color,
                        ..container::Style::default()
                    };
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
        if !content_is_layout_delegate {
            let hint = crate::selector_ctx::IssNativeStyleHint::from_style(style);
            if !hint.is_empty() {
                return crate::selector_box::IssNativeContainer::new(c, hint).into();
            }
        }
        return c.into();
    }

    wrap_in_iss_box(
        content,
        style,
        align_x_override,
        align_y_override,
        skip_user_padding,
        hover_state,
    )
}

#[inline(never)]
fn wrap_in_iss_box<'a, Message, Theme, Renderer>(
    content: Element<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    align_x_override: Option<alignment::Horizontal>,
    align_y_override: Option<alignment::Vertical>,
    skip_user_padding: bool,
    hover_state: Option<StateStyle>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
{

    let extra = content_box_extra(style);
    let (width, height, needs_sized) = resolve_box_lengths(style);
    let border_widths = style.effective_border_widths();
    let border_radius = style.resolved_border_radius();
    let has_radius = style.has_border_radius();
    let max_width = match style.effective_max_width() {
        Some(IssLength::Px(mw)) => mw + extra.width,
        Some(IssLength::Ch(c)) => c * 8.0 + extra.width,
        _ => f32::INFINITY,
    };
    let max_height = match style.effective_max_height() {
        Some(IssLength::Px(mh)) => mh + extra.height,
        Some(IssLength::Ch(c)) => c * 8.0 + extra.height,
        _ => f32::INFINITY,
    };

    // Unified single-allocation `IssBox` path (1 `Box<dyn Widget>` instead of 4-8 wrappers).
    let u_pad = if skip_user_padding {
        Padding::ZERO
    } else {
        user_padding(style)
    };
    let b_pad = border_padding(style);

    let is_scrollable = style.is_scrollable();
    let is_clipped = !is_scrollable && style.is_clipped();

    let (inner_elem, clip_x, clip_y, clip_rounded) = if is_scrollable {
        let scroll_x = matches!(style.overflow_x(), Some(Overflow::Auto | Overflow::Scroll));
        let scroll_y = matches!(style.overflow_y(), Some(Overflow::Auto | Overflow::Scroll));
        let sb_snap = crate::interactivity::ScrollbarStyleSnapshot::from_style(style);
        let bar = sb_snap.scrollbar();
        let dir = match (scroll_x, scroll_y) {
            (true, true) => scrollable::Direction::Both {
                vertical: bar,
                horizontal: bar,
            },
            (true, false) => scrollable::Direction::Horizontal(bar),
            _ => scrollable::Direction::Vertical(bar),
        };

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

        let mut padded_inner = Container::new(content)
            .padding(u_pad)
            .width(inner_w)
            .height(inner_h);
        if let Some(ax) = align_x_override {
            padded_inner = padded_inner.align_x(ax);
        }
        if let Some(ay) = align_y_override {
            padded_inner = padded_inner.align_y(ay);
        }

        let scroller: Element<'a, Message, Theme, Renderer> = Scrollable::new(padded_inner)
            .direction(dir)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_theme: &Theme, status| sb_snap.to_iced_style(status))
            .into();

        (scroller, true, true, has_radius)
    } else if is_clipped {
        let mut cx = matches!(style.overflow_x(), Some(Overflow::Hidden | Overflow::Clip))
            || style.truncate();
        let mut cy = matches!(style.overflow_y(), Some(Overflow::Hidden | Overflow::Clip));
        if style.overflow_x() == Some(Overflow::Hidden)
            && matches!(style.overflow_y(), None | Some(Overflow::Visible))
        {
            cy = true;
        }
        if style.overflow_y() == Some(Overflow::Hidden)
            && matches!(style.overflow_x(), None | Some(Overflow::Visible))
        {
            cx = true;
        }
        (content, cx, cy, cx && cy && has_radius)
    } else {
        (content, false, false, false)
    };

    let pos = style.position();
    let abs_stretch_x = is_out_of_flow_position(pos)
        && style.pos_left().is_some_and(IssOffset::is_definite)
        && style.pos_right().is_some_and(IssOffset::is_definite);
    let abs_stretch_y = is_out_of_flow_position(pos)
        && style.pos_top().is_some_and(IssOffset::is_definite)
        && style.pos_bottom().is_some_and(IssOffset::is_definite);

    let (pos_mode, has_position, is_relative) = match pos {
        Some(Position::Absolute | Position::Fixed) => (PosMode::Absolute, true, false),
        Some(Position::Relative)
            if style.pos_top().is_some()
                || style.pos_right().is_some()
                || style.pos_bottom().is_some()
                || style.pos_left().is_some()
                || style.z_index().is_some() =>
        {
            (PosMode::Relative, true, true)
        }
        _ => (PosMode::None, false, false),
    };
    let (z_index, z_explicit) = match style.z_index() {
        Some(ZIndex::Value(v)) => (v, true),
        Some(ZIndex::Auto) | None => (0, false),
    };

    let ring_width = style.ring_width().filter(|&w| w > 0.0).unwrap_or(0.0);
    let ring_inset = style.ring_inset();
    let ring_color = if ring_width > 0.0 {
        let base_rc = style.ring_color().unwrap_or_else(|| {
            if style.ring_color_keyword() == Some(BorderColorKeyword::Current) {
                style.text_color().unwrap_or(DEFAULT_RING_COLOR)
            } else {
                DEFAULT_RING_COLOR
            }
        });
        to_iced_color(base_rc)
    } else {
        Color::TRANSPARENT
    };
    let inset_ring_width = style.inset_ring_width().filter(|&w| w > 0.0).unwrap_or(0.0);
    let inset_ring_color = if inset_ring_width > 0.0 {
        match style.inset_ring_color() {
            Some(ShadowColor::Color(c)) => Some(to_iced_color(c)),
            // Per CSS & Tailwind v4, `inset-ring` defaults to `currentColor` (inherits ancestor `text-*`).
            Some(ShadowColor::Current | ShadowColor::Inherit | ShadowColor::Initial) | None => {
                style.text_color().map(to_iced_color)
            }
        }
    } else {
        Some(Color::TRANSPARENT)
    };

    let has_flex_grid = style.has_flex_grid_item_meta();
    let flex_grid = if has_flex_grid {
        build_flex_grid_meta(style)
    } else {
        FlexGridItemMeta::default()
    };

    let border_style = style.border_style().unwrap_or(BorderStyle::Solid);
    let border_colors = if border_widths.iter().any(|&w| w > 0.0)
        && !matches!(border_style, BorderStyle::None | BorderStyle::Hidden)
    {
        let fallback = style.border_color().unwrap_or(DEFAULT_BORDER_COLOR);
        let sides = style.border_side_colors();
        [
            to_iced_color(sides[0].unwrap_or(fallback)),
            to_iced_color(sides[1].unwrap_or(fallback)),
            to_iced_color(sides[2].unwrap_or(fallback)),
            to_iced_color(sides[3].unwrap_or(fallback)),
        ]
    } else {
        [Color::TRANSPARENT; 4]
    };
    let outline = style.resolved_outline().map(|(ow, ost, ocol, ooff)| {
        // Store un-attenuated outline color; `IssBox` scales by `opacity` once at composite time.
        let raw_col = match style.outline_color() {
            Some(OutlineColor::Color(c)) => c,
            Some(OutlineColor::Current) => style.text_color().unwrap_or(ocol),
            _ => style.text_color().unwrap_or(ocol),
        };
        (ow, ost, to_iced_color(raw_col), ooff)
    });
    let cold_bg = style.cold_bg().copied();
    let cold_effects = style.cold_effects().copied();
    let cold_filters = style.cold_filters().copied();
    let cold_transforms = style.cold_transforms().copied();
    let transform_arbitrary = style.transform_arbitrary().map(str::to_owned);
    let opacity = style.opacity().unwrap_or(1.0);
    let raw_bg = style.bg().map(to_iced_color);
    let raw_text_color = style.text_color().map(to_iced_color);
    let raw_shadow = style
        .shadow()
        .map(|sh| to_iced_shadow(sh, None))
        .unwrap_or_default();
    let has_mix_blend = cold_effects
        .as_ref()
        .and_then(ColdEffects::mix_blend_mode)
        .is_some_and(|m| m != MixBlendMode::Normal);
    let has_backdrop_filter = cold_filters
        .as_ref()
        .is_some_and(ColdFilters::has_active_backdrop_filter);

    let margin = style.resolved_margin();
    let cfg = IssBoxConfig {
        width,
        height,
        max_width,
        max_height,
        border_pad: b_pad,
        user_pad: u_pad,
        align_x: align_x_override,
        align_y: align_y_override,
        background: raw_bg,
        cold_bg,
        cold_effects,
        cold_filters,
        cold_transforms,
        shadow_preset: style.shadow(),
        opacity,
        border_widths,
        border_colors,
        border_style,
        border_radius,
        shadow: raw_shadow,
        text_color: raw_text_color,
        outline,
        is_scrollable,
        is_clipped,
        clip_x,
        clip_y,
        clip_rounded,
        allow_overflow_x: !is_scrollable
            && !is_clipped
            && matches!(style.overflow_x(), Some(Overflow::Visible)),
        allow_overflow_y: !is_scrollable
            && !is_clipped
            && matches!(style.overflow_y(), Some(Overflow::Visible)),
        overscroll_x: style.overscroll_x(),
        overscroll_y: style.overscroll_y(),
        aspect_ratio: style.aspect_ratio().and_then(AspectRatio::ratio),
        needs_sized,
        style_width: style.effective_width(),
        style_height: style.effective_height(),
        min_width: style.effective_min_width(),
        max_width_len: style.effective_max_width(),
        min_height: style.effective_min_height(),
        max_height_len: style.effective_max_height(),
        content_extra: extra,
        flex_grow: style.is_flex_grow(),
        is_flex_1: style.is_flex_grow() && style.flex_basis() == Some(IssLength::Percent(0.0)),
        abs_stretch_x,
        abs_stretch_y,
        ring_width,
        ring_color,
        ring_inset,
        inset_ring_width,
        inset_ring_color,
        visibility: style.visibility().unwrap_or(Visibility::Visible),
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
        extras: IssBoxExtras::pack(
            transform_arbitrary,
            style.cursor_custom().map(str::to_owned),
            hover_state.and_then(|hs| hs.cursor),
            hover_state,
        ),
        meta: IssItemMeta {
            has_position,
            is_relative,
            z_index,
            z_explicit,
            isolated: style.isolation() == Some(Isolation::Isolate) && !skip_user_padding,
            has_mix_blend,
            has_backdrop_filter,
            has_pointer_events_auto: style.pointer_events() == Some(PointerEvents::Auto),
            float: style.float(),
            clear: style.clear(),
            break_before: style.break_before(),
            break_after: style.break_after(),
            break_inside: style.break_inside(),
            margin_bottom: margin[2],
            has_flex_grid,
            flex_grid,
        },
    };

    IssBox::new(inner_elem, cfg).into()
}

pub(super) fn make_divider<'a, Message, Theme, Renderer>(
    width: Length,
    height: Length,
    thickness: f32,
    horizontal: bool,
    color: Color,
    style: BorderStyle,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::Renderer + 'a,
{
    if style == BorderStyle::Solid {
        Container::new(Space::new(0, 0))
            .width(width)
            .height(height)
            .style(move |_theme: &Theme| container::Style {
                background: Some(Background::Color(color)),
                ..Default::default()
            })
            .into()
    } else {
        crate::borders::IssDivider::new(width, height, thickness, horizontal, color, style).into()
    }
}

/// Builds a complete [`IssBoxConfig`] from a resolved style (shared by [`IssBox`] and [`IssSelectorBox`]).
pub(crate) fn build_iss_box_config_and_inner(
    style: &StyleRef<'_>,
    align_x_override: Option<alignment::Horizontal>,
    align_y_override: Option<alignment::Vertical>,
    skip_user_padding: bool,
    hover_state: Option<StateStyle>,
) -> IssBoxConfig {
    let extra = content_box_extra(style);
    let (width, height, needs_sized) = resolve_box_lengths(style);
    let border_widths = style.effective_border_widths();
    let border_radius = style.resolved_border_radius();
    let has_radius = style.has_border_radius();
    let max_width = match style.effective_max_width() {
        Some(IssLength::Px(mw)) => mw + extra.width,
        Some(IssLength::Ch(c)) => c * 8.0 + extra.width,
        _ => f32::INFINITY,
    };
    let max_height = match style.effective_max_height() {
        Some(IssLength::Px(mh)) => mh + extra.height,
        Some(IssLength::Ch(c)) => c * 8.0 + extra.height,
        _ => f32::INFINITY,
    };
    let u_pad = if skip_user_padding {
        Padding::ZERO
    } else {
        user_padding(style)
    };
    let b_pad = border_padding(style);
    let is_scrollable = style.is_scrollable();
    let is_clipped = !is_scrollable && style.is_clipped();
    let (clip_x, clip_y, clip_rounded) = if is_scrollable {
        (true, true, has_radius)
    } else if is_clipped {
        let mut cx = matches!(style.overflow_x(), Some(Overflow::Hidden | Overflow::Clip))
            || style.truncate();
        let mut cy = matches!(style.overflow_y(), Some(Overflow::Hidden | Overflow::Clip));
        if style.overflow_x() == Some(Overflow::Hidden)
            && matches!(style.overflow_y(), None | Some(Overflow::Visible))
        {
            cy = true;
        }
        if style.overflow_y() == Some(Overflow::Hidden)
            && matches!(style.overflow_x(), None | Some(Overflow::Visible))
        {
            cx = true;
        }
        (cx, cy, cx && cy && has_radius)
    } else {
        (false, false, false)
    };
    let pos = style.position();
    let abs_stretch_x = is_out_of_flow_position(pos)
        && style.pos_left().is_some_and(IssOffset::is_definite)
        && style.pos_right().is_some_and(IssOffset::is_definite);
    let abs_stretch_y = is_out_of_flow_position(pos)
        && style.pos_top().is_some_and(IssOffset::is_definite)
        && style.pos_bottom().is_some_and(IssOffset::is_definite);
    let (pos_mode, has_position, is_relative) = match pos {
        Some(Position::Absolute | Position::Fixed) => (PosMode::Absolute, true, false),
        Some(Position::Relative)
            if style.pos_top().is_some()
                || style.pos_right().is_some()
                || style.pos_bottom().is_some()
                || style.pos_left().is_some()
                || style.z_index().is_some() =>
        {
            (PosMode::Relative, true, true)
        }
        _ => (PosMode::None, false, false),
    };
    let (z_index, z_explicit) = match style.z_index() {
        Some(ZIndex::Value(v)) => (v, true),
        Some(ZIndex::Auto) | None => (0, false),
    };
    let ring_width = style.ring_width().filter(|&w| w > 0.0).unwrap_or(0.0);
    let ring_inset = style.ring_inset();
    let ring_color = if ring_width > 0.0 {
        let base_rc = style.ring_color().unwrap_or_else(|| {
            if style.ring_color_keyword() == Some(BorderColorKeyword::Current) {
                style.text_color().unwrap_or(DEFAULT_RING_COLOR)
            } else {
                DEFAULT_RING_COLOR
            }
        });
        to_iced_color(base_rc)
    } else {
        Color::TRANSPARENT
    };
    let inset_ring_width = style.inset_ring_width().filter(|&w| w > 0.0).unwrap_or(0.0);
    let inset_ring_color = if inset_ring_width > 0.0 {
        match style.inset_ring_color() {
            Some(ShadowColor::Color(c)) => Some(to_iced_color(c)),
            Some(ShadowColor::Current | ShadowColor::Inherit | ShadowColor::Initial) | None => {
                style.text_color().map(to_iced_color)
            }
        }
    } else {
        Some(Color::TRANSPARENT)
    };
    let has_flex_grid = style.has_flex_grid_item_meta();
    let flex_grid = if has_flex_grid {
        build_flex_grid_meta(style)
    } else {
        FlexGridItemMeta::default()
    };
    let border_style = style.border_style().unwrap_or(BorderStyle::Solid);
    let border_colors = if border_widths.iter().any(|&w| w > 0.0)
        && !matches!(border_style, BorderStyle::None | BorderStyle::Hidden)
    {
        let fallback = style.border_color().unwrap_or(DEFAULT_BORDER_COLOR);
        let sides = style.border_side_colors();
        [
            to_iced_color(sides[0].unwrap_or(fallback)),
            to_iced_color(sides[1].unwrap_or(fallback)),
            to_iced_color(sides[2].unwrap_or(fallback)),
            to_iced_color(sides[3].unwrap_or(fallback)),
        ]
    } else {
        [Color::TRANSPARENT; 4]
    };
    let outline = style.resolved_outline().map(|(ow, ost, ocol, ooff)| {
        let raw_col = match style.outline_color() {
            Some(OutlineColor::Color(c)) => c,
            Some(OutlineColor::Current) => style.text_color().unwrap_or(ocol),
            _ => style.text_color().unwrap_or(ocol),
        };
        (ow, ost, to_iced_color(raw_col), ooff)
    });
    let cold_bg = style.cold_bg().copied();
    let cold_effects = style.cold_effects().copied();
    let cold_filters = style.cold_filters().copied();
    let cold_transforms = style.cold_transforms().copied();
    let transform_arbitrary = style.transform_arbitrary().map(str::to_owned);
    let opacity = style.opacity().unwrap_or(1.0);
    let raw_bg = style.bg().map(to_iced_color);
    let raw_text_color = style.text_color().map(to_iced_color);
    let raw_shadow = style
        .shadow()
        .map(|sh| to_iced_shadow(sh, None))
        .unwrap_or_default();
    let has_mix_blend = cold_effects
        .as_ref()
        .and_then(ColdEffects::mix_blend_mode)
        .is_some_and(|m| m != MixBlendMode::Normal);
    let has_backdrop_filter = cold_filters
        .as_ref()
        .is_some_and(ColdFilters::has_active_backdrop_filter);
    let margin = style.resolved_margin();
    IssBoxConfig {
        width,
        height,
        max_width,
        max_height,
        border_pad: b_pad,
        user_pad: u_pad,
        align_x: align_x_override,
        align_y: align_y_override,
        background: raw_bg,
        cold_bg,
        cold_effects,
        cold_filters,
        cold_transforms,
        shadow_preset: style.shadow(),
        opacity,
        border_widths,
        border_colors,
        border_style,
        border_radius,
        shadow: raw_shadow,
        text_color: raw_text_color,
        outline,
        is_scrollable,
        is_clipped,
        clip_x,
        clip_y,
        clip_rounded,
        allow_overflow_x: !is_scrollable
            && !is_clipped
            && matches!(style.overflow_x(), Some(Overflow::Visible)),
        allow_overflow_y: !is_scrollable
            && !is_clipped
            && matches!(style.overflow_y(), Some(Overflow::Visible)),
        overscroll_x: style.overscroll_x(),
        overscroll_y: style.overscroll_y(),
        aspect_ratio: style.aspect_ratio().and_then(AspectRatio::ratio),
        needs_sized,
        style_width: style.effective_width(),
        style_height: style.effective_height(),
        min_width: style.effective_min_width(),
        max_width_len: style.effective_max_width(),
        min_height: style.effective_min_height(),
        max_height_len: style.effective_max_height(),
        content_extra: extra,
        flex_grow: style.is_flex_grow(),
        is_flex_1: style.is_flex_grow() && style.flex_basis() == Some(IssLength::Percent(0.0)),
        abs_stretch_x,
        abs_stretch_y,
        ring_width,
        ring_color,
        ring_inset,
        inset_ring_width,
        inset_ring_color,
        visibility: style.visibility().unwrap_or(Visibility::Visible),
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
        extras: IssBoxExtras::pack(
            transform_arbitrary,
            style.cursor_custom().map(str::to_owned),
            hover_state.and_then(|hs| hs.cursor),
            hover_state,
        ),
        meta: IssItemMeta {
            has_position,
            is_relative,
            z_index,
            z_explicit,
            isolated: style.isolation() == Some(Isolation::Isolate) && !skip_user_padding,
            has_mix_blend,
            has_backdrop_filter,
            has_pointer_events_auto: style.pointer_events() == Some(PointerEvents::Auto),
            float: style.float(),
            clear: style.clear(),
            break_before: style.break_before(),
            break_after: style.break_after(),
            break_inside: style.break_inside(),
            margin_bottom: margin[2],
            has_flex_grid,
            flex_grid,
        },
    }
}

/// Wraps any element in a Tailwind-styled container (zero-overhead native `Container` fast path
/// when `features == FeatureFlags::NONE`, or unified single-allocation [`IssBox`] otherwise).
pub fn box_tw<'a, 's, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
{
    box_tw_state(content, classes, IssNodeState::NONE)
}

/// Like [`box_tw`], with an explicit deterministic [`IssNodeState`] (e.g. `hovered`, `checked`,
/// `focused`, `invalid`, `empty`) for controlled interactive states and static parity renders.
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
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
{
    let style = classes.into_iss();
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
    wrap_in_styled_container_with_state(
        content.into(),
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
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
{
    let style = classes.into_iss();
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
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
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
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
{
    row_tw_impl(children, &classes.into_iss(), true)
}
