//! ISS (Iced Style Sheet) — One unified [`IssStyle`] IR for Iced 0.13 with two ergonomic,
//! zero-duplication entrypoints:
//!
//! 1. **Tailwind surface** (compile-time [`tw!`] + dynamic `.tw("...")`):
//! ```
//! use iss::{tw, IssStyle};
//!
//! const CARD: IssStyle = tw!("p-4 bg-zinc-900 border border-zinc-800 rounded-xl shadow-md");
//! assert_eq!(CARD.pad_top, Some(16.0));
//! ```
//!
//! 2. **Typed Rust builder surface** (`iss::typed::*` / `iss::short::*`, full rust-analyzer
//! autocomplete & zero strings):
//! ```
//! use iss::typed::*;
//! use iss::tw;
//!
//! let typed = IssStyle::new()
//!     .p(4)
//!     .bg(palette::ZINC_900)
//!     .rounded_xl()
//!     .hover(|s| s.bg(palette::ZINC_800));
//!
//! assert_eq!(typed, tw!("p-4 bg-zinc-900 rounded-xl hover:bg-zinc-800"));
//! ```
//!
//! Invalid classes in [`tw!`] fail to compile with an exact diagnostic:
//! ```compile_fail
//! use iss::tw;
//! let _ = tw!("p-4 bg-banana-500");
//! ```

extern crate self as iss;

mod decorators;
mod sized;

use iced::alignment;
use iced::border::{Border, Radius};
use iced::font::{Family, Font, Weight};
use iced::widget::{
    button, container, scrollable, text, text_input, Button, Column, Container, Row, Scrollable,
    Space, Text, TextInput,
};
use iced::{Background, Color, Element, Length, Padding, Pixels, Shadow, Vector};

#[doc(hidden)]
pub use iss_core as __private_core;
pub use iss_core::{
    palette, parse_classes, AlignItems, FlexDirection, FontFamily, FontWeight, IssColor,
    IssLength, IssStyle, JustifyContent, LineHeight, Overflow, ParseError, Px, ShadowPreset,
    StateStyle, TextAlign, TwUnit, DEFAULT_BORDER_COLOR, DEFAULT_RING_COLOR,
};
pub use iss_macros::tw;

/// Clean prelude for the typed Rust builder surface (`use iss::typed::*;`).
///
/// Unused surfaces tree-shake cleanly to 0 bytes with `lto = "thin"`.
pub mod typed {
    pub use crate::{
        box_tw, button_tw, col_tw, grid_tw, input_tw, palette, row_tw, text_tw, FontFamily,
        IntoIss, IssColor, IssLength, IssStyle, LineHeight, Overflow, Px, ShadowPreset,
        StateStyle, TwExt, TwUnit,
    };

    /// Starts a new typed [`IssStyle`] builder (`IssStyle::new()`).
    #[inline]
    pub const fn style() -> IssStyle {
        IssStyle::new()
    }
}

/// Concise shorthand prelude (`use iss::short::*;`) exposing `s()`, `hex(...)`, `palette`,
/// `tw!`, and widget constructors over the single [`IssStyle`] IR.
pub mod short {
    pub use crate::{
        box_tw, button_tw, col_tw, grid_tw, input_tw, palette, row_tw, text_tw, tw, IntoIss,
        IssColor, IssStyle, Px, StateStyle, TwExt, TwUnit,
    };

    /// Shorthand for `IssStyle::new()`.
    #[inline]
    pub const fn s() -> IssStyle {
        IssStyle::new()
    }

    /// Shorthand for `IssColor::hex(0xRRGGBB)`.
    #[inline]
    pub const fn hex(rgb: u32) -> IssColor {
        IssColor::hex(rgb)
    }
}

use crate::decorators::{IssAlignSnap, IssClip, IssRing};
use crate::sized::IssSized;

/// Unified input trait accepting compile-time [`IssStyle`] (from [`tw!`]) or dynamic `&str`.
///
/// Both paths share the exact same single Tailwind CSS v4 utility grammar.
pub trait IntoIss {
    fn into_iss(self) -> IssStyle;
}

impl IntoIss for IssStyle {
    #[inline]
    fn into_iss(self) -> IssStyle {
        self
    }
}

impl IntoIss for &IssStyle {
    #[inline]
    fn into_iss(self) -> IssStyle {
        *self
    }
}

impl IntoIss for &str {
    fn into_iss(self) -> IssStyle {
        match parse_classes(self) {
            Ok(style) => style,
            Err(err) => panic!("ISS runtime class parse error: {err}"),
        }
    }
}

impl IntoIss for String {
    fn into_iss(self) -> IssStyle {
        self.as_str().into_iss()
    }
}

/// Extension trait adding `.tw(...)` styling to any Iced widget or [`Element`].
pub trait TwExt<'a, Message, Theme, Renderer>: Sized
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::Renderer + 'a,
{
    /// Wraps this widget in a styled Tailwind container.
    fn tw(self, classes: impl IntoIss) -> Element<'a, Message, Theme, Renderer>;
}

impl<'a, T, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer> for T
where
    T: Into<Element<'a, Message, Theme, Renderer>>,
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn tw(self, classes: impl IntoIss) -> Element<'a, Message, Theme, Renderer> {
        box_tw(self, classes)
    }
}

/// Converts an [`IssColor`] into an [`iced::Color`].
#[inline]
pub fn to_iced_color(c: IssColor) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, f32::from(c.a) / 255.0)
}

/// Converts a [`FontWeight`] into an [`iced::font::Weight`].
#[inline]
pub fn to_iced_weight(w: FontWeight) -> Weight {
    match w {
        FontWeight::Normal => Weight::Normal,
        FontWeight::Medium => Weight::Medium,
        FontWeight::Semibold => Weight::Semibold,
        FontWeight::Bold => Weight::Bold,
    }
}

/// Converts a [`FontFamily`] into an [`iced::font::Family`].
#[inline]
pub fn to_iced_family(f: FontFamily) -> Family {
    match f {
        FontFamily::Sans => Family::SansSerif,
        FontFamily::Mono => Family::Monospace,
    }
}

/// Converts a [`LineHeight`] into an [`iced::widget::text::LineHeight`].
#[inline]
pub fn to_iced_line_height(lh: LineHeight) -> text::LineHeight {
    match lh {
        LineHeight::Relative(r) => text::LineHeight::Relative(r),
        LineHeight::Absolute(px) => text::LineHeight::Absolute(Pixels(px)),
    }
}

/// Converts a [`ShadowPreset`] into an [`iced::Shadow`].
#[inline]
pub fn to_iced_shadow(preset: ShadowPreset, opacity: Option<f32>) -> Shadow {
    let (ox, oy, blur, alpha) = preset.to_iced_params();
    let final_alpha = alpha * opacity.unwrap_or(1.0).clamp(0.0, 1.0);
    Shadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, final_alpha),
        offset: Vector::new(ox, oy),
        blur_radius: blur,
    }
}

fn user_padding(style: &IssStyle) -> Padding {
    let [t, r, b, l] = style.resolved_padding();
    Padding {
        top: t,
        right: r,
        bottom: b,
        left: l,
    }
}

fn effective_padding(style: &IssStyle) -> Padding {
    let [t, r, b, l] = style.resolved_padding();
    // CSS `box-sizing: border-box` places padding inside the border; Iced's Container
    // draws border inside bounds without offsetting padding, so we add border_width.
    let bw = style.border_width.unwrap_or(0.0);
    Padding {
        top: t + bw,
        right: r + bw,
        bottom: b + bw,
        left: l + bw,
    }
}

fn resolve_box_lengths(style: &IssStyle) -> (Length, Length, bool) {
    let needs_sized_wrapper = matches!(style.width, Some(IssLength::Fraction(_, _)))
        || matches!(style.height, Some(IssLength::Fraction(_, _)))
        || style.min_width.is_some()
        || style.min_height.is_some();

    let mut w = match style.width {
        Some(IssLength::Px(px)) => Length::Fixed(px),
        Some(IssLength::Full) | Some(IssLength::Fraction(_, _)) => Length::Fill,
        Some(IssLength::Auto) | None => Length::Shrink,
    };

    let mut h = match style.height {
        Some(IssLength::Px(px)) => Length::Fixed(px),
        Some(IssLength::Full) | Some(IssLength::Fraction(_, _)) => Length::Fill,
        Some(IssLength::Auto) | None => Length::Shrink,
    };

    if style.flex_grow {
        match (style.width, style.height) {
            (None, Some(_)) => w = Length::Fill,
            (Some(_), None) => h = Length::Fill,
            (None, None) => w = Length::Fill,
            (Some(_), Some(_)) => {}
        }
    }

    (w, h, needs_sized_wrapper)
}

fn build_container_style(style: &IssStyle) -> container::Style {
    let background = style
        .resolved_bg(None)
        .map(|c| Background::Color(to_iced_color(c)));

    let bw = style.border_width.unwrap_or(0.0);
    let border_color = if bw > 0.0 {
        let c = style.resolved_border_color(None).unwrap_or_else(|| {
            match style.opacity {
                Some(op) => DEFAULT_BORDER_COLOR.with_opacity(op),
                None => DEFAULT_BORDER_COLOR,
            }
        });
        to_iced_color(c)
    } else {
        Color::TRANSPARENT
    };

    let border = Border {
        color: border_color,
        width: bw,
        radius: Radius::new(style.border_radius.unwrap_or(0.0)),
    };

    let shadow = style
        .shadow
        .map(|sh| to_iced_shadow(sh, style.opacity))
        .unwrap_or_default();

    let text_color = style.resolved_text_color(None).map(to_iced_color);

    container::Style {
        text_color,
        background,
        border,
        shadow,
    }
}

fn slim_scrollbar() -> scrollable::Scrollbar {
    scrollable::Scrollbar::new()
        .width(4)
        .scroller_width(4)
        .margin(2)
}

fn slim_scrollable_style(status: scrollable::Status) -> scrollable::Style {
    let scroller_color = match status {
        scrollable::Status::Active => Color::TRANSPARENT,
        scrollable::Status::Hovered { .. } => Color::from_rgba8(161, 161, 170, 0.35),
        scrollable::Status::Dragged { .. } => Color::from_rgba8(161, 161, 170, 0.65),
    };
    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            color: scroller_color,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: Radius::from(4.0),
            },
        },
    };
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
    }
}

fn apply_outer_margin<'a, Message, Theme, Renderer>(
    elem: Element<'a, Message, Theme, Renderer>,
    style: &IssStyle,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::Renderer + 'a,
{
    if !style.has_margin() && !style.margin_x_auto {
        return elem;
    }

    let [mt, mr, mb, ml] = style.resolved_margin();
    let inner_hint = elem.as_widget().size_hint();

    if style.margin_x_auto {
        let aligned: Element<'a, Message, Theme, Renderer> =
            IssAlignSnap::new(elem, Some(alignment::Horizontal::Center), None).into();
        let mut outer = Container::new(aligned)
            .padding(Padding {
                top: mt,
                right: 0.0,
                bottom: mb,
                left: 0.0,
            })
            .width(Length::Fill)
            .height(if inner_hint.height.is_fill() {
                Length::Fill
            } else {
                Length::Shrink
            });
        if style.flex_grow && !inner_hint.height.is_fill() {
            outer = outer.width(Length::Fill);
        }
        outer.into()
    } else {
        let outer_w = if inner_hint.width.is_fill() || style.flex_grow {
            Length::Fill
        } else {
            Length::Shrink
        };
        let outer_h = if inner_hint.height.is_fill() {
            Length::Fill
        } else {
            Length::Shrink
        };
        Container::new(elem)
            .padding(Padding {
                top: mt,
                right: mr,
                bottom: mb,
                left: ml,
            })
            .width(outer_w)
            .height(outer_h)
            .into()
    }
}

fn wrap_in_styled_container<'a, Message, Theme, Renderer>(
    content: Element<'a, Message, Theme, Renderer>,
    style: IssStyle,
    align_x_override: Option<alignment::Horizontal>,
    align_y_override: Option<alignment::Vertical>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::Renderer + 'a,
{
    let (width, height, needs_sized) = resolve_box_lengths(&style);
    let cstyle = build_container_style(&style);
    let bw = style.border_width.unwrap_or(0.0);

    let mut ctr = if style.is_scrollable() {
        let dir = match (style.overflow_x, style.overflow_y) {
            (Some(Overflow::Auto), Some(Overflow::Auto)) => scrollable::Direction::Both {
                vertical: slim_scrollbar(),
                horizontal: slim_scrollbar(),
            },
            (Some(Overflow::Auto), _) => scrollable::Direction::Horizontal(slim_scrollbar()),
            _ => scrollable::Direction::Vertical(slim_scrollbar()),
        };

        let inner_w = if content.as_widget().size_hint().width.is_fill()
            || align_x_override.is_some()
            || !matches!(style.overflow_x, Some(Overflow::Auto))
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
            .padding(user_padding(&style))
            .width(inner_w)
            .height(inner_h);
        if let Some(ax) = align_x_override {
            padded_inner = padded_inner.align_x(ax);
        }
        if let Some(ay) = align_y_override {
            padded_inner = padded_inner.align_y(ay);
        }

        let scroller = Scrollable::new(padded_inner)
            .direction(dir)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_theme: &Theme, status| slim_scrollable_style(status));

        Container::new(scroller)
            .padding(Padding::new(bw))
            .width(width)
            .height(height)
            .clip(true)
            .style(move |_theme: &Theme| cstyle)
    } else if style.is_clipped() {
        let clip_x = matches!(style.overflow_x, Some(Overflow::Hidden)) || style.truncate;
        let clip_y = matches!(style.overflow_y, Some(Overflow::Hidden));

        let hint = content.as_widget().size_hint();
        let inner_w = if hint.width.is_fill() || align_x_override.is_some() {
            Length::Fill
        } else {
            Length::Shrink
        };
        let inner_h = if hint.height.is_fill() || align_y_override.is_some() {
            Length::Fill
        } else {
            Length::Shrink
        };

        let mut padded_inner = Container::new(content)
            .padding(user_padding(&style))
            .width(inner_w)
            .height(inner_h);
        if let Some(ax) = align_x_override {
            padded_inner = padded_inner.align_x(ax);
        }
        if let Some(ay) = align_y_override {
            padded_inner = padded_inner.align_y(ay);
        }

        let clipped = IssClip::new(padded_inner.into(), clip_x, clip_y);

        Container::new(clipped)
            .padding(Padding::new(bw))
            .width(width)
            .height(height)
            .clip(true)
            .style(move |_theme: &Theme| cstyle)
    } else {
        let aligned_content = if align_x_override.is_some() || align_y_override.is_some() {
            IssAlignSnap::new(content, align_x_override, align_y_override).into()
        } else {
            content
        };
        Container::new(aligned_content)
            .padding(effective_padding(&style))
            .width(width)
            .height(height)
            .style(move |_theme: &Theme| cstyle)
    };

    if let Some(IssLength::Px(mw)) = style.max_width {
        ctr = ctr.max_width(mw);
    }
    if let Some(IssLength::Px(mh)) = style.max_height {
        ctr = ctr.max_height(mh);
    }

    let mut elem: Element<'a, Message, Theme, Renderer> = ctr.into();

    if needs_sized {
        elem = IssSized::new(
            elem,
            style.width,
            style.height,
            style.min_width,
            style.max_width,
            style.min_height,
            style.max_height,
            style.flex_grow,
        )
        .into();
    }

    if let Some(rw) = style.ring_width {
        if rw > 0.0 {
            let rc = to_iced_color(style.resolved_ring_color(None));
            elem = IssRing::new(elem, rw, rc, style.border_radius.unwrap_or(0.0)).into();
        }
    }

    apply_outer_margin(elem, &style)
}

fn make_divider<'a, Message, Theme, Renderer>(
    width: Length,
    height: Length,
    color: Color,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::Renderer + 'a,
{
    Container::new(Space::new(0, 0))
        .width(width)
        .height(height)
        .style(move |_theme: &Theme| container::Style {
            background: Some(Background::Color(color)),
            ..Default::default()
        })
        .into()
}

/// Wraps any element in a Tailwind-styled [`Container`].
pub fn box_tw<'a, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::Renderer + 'a,
{
    let style = classes.into_iss();
    let align_x = match style.justify_content {
        Some(JustifyContent::Center) => Some(alignment::Horizontal::Center),
        Some(JustifyContent::End) => Some(alignment::Horizontal::Right),
        _ => None,
    };
    let align_y = match style.align_items {
        Some(AlignItems::Center) => Some(alignment::Vertical::Center),
        Some(AlignItems::End) => Some(alignment::Vertical::Bottom),
        _ => None,
    };
    wrap_in_styled_container(content.into(), style, align_x, align_y)
}

/// Creates a Tailwind-styled horizontal flex container (`flex-row`) with `gap-*`, `items-*`,
/// `justify-*`, `divide-x`, `p-*`, `m-*`, `w-*`, `h-*`, `bg-*`, `border-*`, `ring-*`, `rounded-*`,
/// `overflow-*`, and `shadow-*`.
pub fn row_tw<'a, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::Renderer + 'a,
{
    let style = classes.into_iss();
    let children_vec: Vec<Element<'a, Message, Theme, Renderer>> = children.into_iter().collect();
    let has_fill_child = children_vec
        .iter()
        .any(|c| c.as_widget().size_hint().width.is_fill());

    let gap = style.gap_x.unwrap_or(0.0);
    let justify = style.justify_content.unwrap_or(JustifyContent::Start);
    let divide_w = style.divide_x.filter(|&w| w > 0.0);

    let (row_children, effective_spacing) = if let Some(dw) = divide_w {
        if children_vec.len() >= 2 {
            let dcol = to_iced_color(style.resolved_divide_color());
            let mut out = Vec::with_capacity(children_vec.len() * 3);
            let last_idx = children_vec.len() - 1;
            for (idx, child) in children_vec.into_iter().enumerate() {
                out.push(child);
                if idx < last_idx {
                    if justify == JustifyContent::Between {
                        out.push(Space::with_width(Length::Fill).into());
                    } else if gap > 0.0 {
                        out.push(Space::with_width(Length::Fixed(gap)).into());
                    }
                    out.push(make_divider(Length::Fixed(dw), Length::Fill, dcol));
                }
            }
            (out, 0.0)
        } else {
            (children_vec, gap)
        }
    } else {
        match justify {
            JustifyContent::Between if children_vec.len() >= 2 => {
                let mut spaced = Vec::with_capacity(children_vec.len() * 2 - 1);
                let last_idx = children_vec.len() - 1;
                for (idx, child) in children_vec.into_iter().enumerate() {
                    spaced.push(child);
                    if idx < last_idx {
                        spaced.push(Space::with_width(Length::Fill).into());
                    }
                }
                (spaced, gap / 2.0)
            }
            _ => (children_vec, gap),
        }
    };

    let outer_has_width = matches!(
        style.width,
        Some(IssLength::Px(_) | IssLength::Full | IssLength::Fraction(_, _))
    ) || style.flex_grow;
    let outer_has_height = matches!(
        style.height,
        Some(IssLength::Px(_) | IssLength::Full | IssLength::Fraction(_, _))
    );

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

    let align_y = match style.align_items {
        Some(AlignItems::Center) => alignment::Vertical::Center,
        Some(AlignItems::End) => alignment::Vertical::Bottom,
        Some(AlignItems::Start) | None => alignment::Vertical::Top,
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

    wrap_in_styled_container(row.into(), style, ctr_align_x, None)
}

/// Creates a Tailwind-styled vertical flex container (`flex-col`) with `gap-*`, `items-*`,
/// `justify-*`, `divide-y`, `p-*`, `m-*`, `w-*`, `h-*`, `bg-*`, `border-*`, `ring-*`, `rounded-*`,
/// `overflow-*`, and `shadow-*`.
pub fn col_tw<'a, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::Renderer + 'a,
{
    let style = classes.into_iss();
    let children_vec: Vec<Element<'a, Message, Theme, Renderer>> = children.into_iter().collect();
    let has_fill_child = children_vec
        .iter()
        .any(|c| c.as_widget().size_hint().height.is_fill());

    let gap = style.gap_y.unwrap_or(0.0);
    let justify = style.justify_content.unwrap_or(JustifyContent::Start);
    let divide_w = style.divide_y.filter(|&w| w > 0.0);

    let (col_children, effective_spacing) = if let Some(dw) = divide_w {
        if children_vec.len() >= 2 {
            let dcol = to_iced_color(style.resolved_divide_color());
            let mut out = Vec::with_capacity(children_vec.len() * 3);
            let last_idx = children_vec.len() - 1;
            for (idx, child) in children_vec.into_iter().enumerate() {
                out.push(child);
                if idx < last_idx {
                    if justify == JustifyContent::Between {
                        out.push(Space::with_height(Length::Fill).into());
                    } else if gap > 0.0 {
                        out.push(Space::with_height(Length::Fixed(gap)).into());
                    }
                    out.push(make_divider(Length::Fill, Length::Fixed(dw), dcol));
                }
            }
            (out, 0.0)
        } else {
            (children_vec, gap)
        }
    } else {
        match justify {
            JustifyContent::Between if children_vec.len() >= 2 => {
                let mut spaced = Vec::with_capacity(children_vec.len() * 2 - 1);
                let last_idx = children_vec.len() - 1;
                for (idx, child) in children_vec.into_iter().enumerate() {
                    spaced.push(child);
                    if idx < last_idx {
                        spaced.push(Space::with_height(Length::Fill).into());
                    }
                }
                (spaced, gap / 2.0)
            }
            _ => (children_vec, gap),
        }
    };

    let outer_has_width = matches!(
        style.width,
        Some(IssLength::Px(_) | IssLength::Full | IssLength::Fraction(_, _))
    ) || style.flex_grow;
    let outer_has_height = matches!(
        style.height,
        Some(IssLength::Px(_) | IssLength::Full | IssLength::Fraction(_, _))
    );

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

    let align_x = match style.align_items {
        Some(AlignItems::Center) => alignment::Horizontal::Center,
        Some(AlignItems::End) => alignment::Horizontal::Right,
        Some(AlignItems::Start) | None => alignment::Horizontal::Left,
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

    wrap_in_styled_container(col.into(), style, None, ctr_align_y)
}

/// Creates a Tailwind-styled equal-column CSS Grid (`grid`, `grid-cols-1..6`, `gap-*`,
/// `gap-x-*`, `gap-y-*`) matching `display: grid; grid-template-columns: repeat(N, minmax(0, 1fr))`.
pub fn grid_tw<'a, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::Renderer + 'a,
{
    let style = classes.into_iss();
    let cols = usize::from(style.grid_cols.unwrap_or(1).max(1));
    let gx = style.gap_x.unwrap_or(0.0);
    let gy = style.gap_y.unwrap_or(0.0);
    let align_y = match style.align_items {
        Some(AlignItems::Center) => alignment::Vertical::Center,
        Some(AlignItems::End) => alignment::Vertical::Bottom,
        Some(AlignItems::Start) | None => alignment::Vertical::Top,
    };

    let mut iter = children.into_iter().peekable();
    let mut rows: Vec<Element<'a, Message, Theme, Renderer>> = Vec::new();

    while iter.peek().is_some() {
        let mut cells: Vec<Element<'a, Message, Theme, Renderer>> = Vec::with_capacity(cols);
        for _ in 0..cols {
            if let Some(child) = iter.next() {
                cells.push(Container::new(child).width(Length::Fill).into());
            } else {
                cells.push(Space::with_width(Length::Fill).into());
            }
        }
        rows.push(
            Row::with_children(cells)
                .spacing(gx)
                .align_y(align_y)
                .width(Length::Fill)
                .into(),
        );
    }

    let grid_col = Column::with_children(rows)
        .spacing(gy)
        .width(Length::Fill)
        .height(Length::Shrink);

    wrap_in_styled_container(grid_col.into(), style, None, None)
}

/// Creates a Tailwind-styled [`Text`] widget (`text-*` size/paired line-height/color/alignment,
/// `leading-*`, `font-*` weight & family, `whitespace-nowrap`, `truncate`, `w-*`/`h-*`).
pub fn text_tw<'a, Theme, Renderer>(
    content: impl text::IntoFragment<'a>,
    classes: impl IntoIss,
) -> Text<'a, Theme, Renderer>
where
    Theme: text::Catalog + 'a,
    Theme::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>,
{
    let style = classes.into_iss();
    let mut t = Text::new(content).shaping(text::Shaping::Advanced);

    if let Some(sz) = style.font_size {
        t = t.size(sz);
    }
    if let Some(lh) = style.resolved_line_height() {
        let iced_lh = match (lh, style.font_size) {
            // Snap relative line-height to integer pixels when font size is known so stacked
            // elements match Chromium's integer line-box rounding without subpixel border blur.
            (LineHeight::Relative(r), Some(sz)) => {
                text::LineHeight::Absolute(Pixels((sz * r).round()))
            }
            _ => to_iced_line_height(lh),
        };
        t = t.line_height(iced_lh);
    }
    if style.font_weight.is_some() || style.font_family.is_some() {
        let family = style
            .font_family
            .map(to_iced_family)
            .unwrap_or(Family::SansSerif);
        let weight = style
            .font_weight
            .map(to_iced_weight)
            .unwrap_or(Weight::Normal);
        t = t.font(Font {
            family,
            weight,
            ..Font::DEFAULT
        });
    }
    if let Some(color) = style.resolved_text_color(None) {
        t = t.color(to_iced_color(color));
    }
    if let Some(align) = style.text_align {
        t = t.align_x(match align {
            TextAlign::Left => alignment::Horizontal::Left,
            TextAlign::Center => alignment::Horizontal::Center,
            TextAlign::Right => alignment::Horizontal::Right,
        });
    }
    if style.whitespace_nowrap || style.truncate {
        t = t.wrapping(text::Wrapping::None);
    }
    if let Some(w) = style.width {
        if !(style.whitespace_nowrap || style.truncate) {
            t = t.width(match w {
                IssLength::Px(px) => Length::Fixed(px),
                IssLength::Full | IssLength::Fraction(_, _) => Length::Fill,
                IssLength::Auto => Length::Shrink,
            });
        }
    }
    if let Some(h) = style.height {
        t = t.height(match h {
            IssLength::Px(px) => Length::Fixed(px),
            IssLength::Full | IssLength::Fraction(_, _) => Length::Fill,
            IssLength::Auto => Length::Shrink,
        });
    }

    t
}

fn merge_state(base: &StateStyle, overlay: &StateStyle) -> StateStyle {
    StateStyle {
        bg: overlay.bg.or(base.bg),
        text_color: overlay.text_color.or(base.text_color),
        border_color: overlay.border_color.or(base.border_color),
        border_width: overlay.border_width.or(base.border_width),
        border_radius: overlay.border_radius.or(base.border_radius),
        ring_width: overlay.ring_width.or(base.ring_width),
        ring_color: overlay.ring_color.or(base.ring_color),
        shadow: overlay.shadow.or(base.shadow),
        opacity: overlay.opacity.or(base.opacity),
    }
}

fn button_style_for_status(style: &IssStyle, status: button::Status) -> button::Style {
    let active_overlay = merge_state(&style.hover, &style.active);
    let state_opt: Option<&StateStyle> = match status {
        button::Status::Active => None,
        button::Status::Hovered => Some(&style.hover),
        button::Status::Pressed => Some(&active_overlay),
        button::Status::Disabled => Some(&style.disabled),
    };

    let opacity = state_opt.and_then(|s| s.opacity).or(style.opacity);
    let background = style
        .resolved_bg(state_opt)
        .map(|c| Background::Color(to_iced_color(c)));

    let text_color = style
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
        .and_then(|s| s.border_width)
        .or(style.border_width)
        .unwrap_or(0.0);

    let border_color = if bw > 0.0 {
        let c = style.resolved_border_color(state_opt).unwrap_or_else(|| {
            match opacity {
                Some(op) => DEFAULT_BORDER_COLOR.with_opacity(op),
                None => DEFAULT_BORDER_COLOR,
            }
        });
        to_iced_color(c)
    } else {
        Color::TRANSPARENT
    };

    let radius = state_opt
        .and_then(|s| s.border_radius)
        .or(style.border_radius)
        .unwrap_or(0.0);

    let shadow = state_opt
        .and_then(|s| s.shadow)
        .or(style.shadow)
        .map(|sh| to_iced_shadow(sh, opacity))
        .unwrap_or_default();

    button::Style {
        background,
        text_color,
        border: Border {
            color: border_color,
            width: bw,
            radius: Radius::new(radius),
        },
        shadow,
    }
}

/// Creates a Tailwind-styled [`Button`] with full `hover:*`, `active:*`, and `disabled:*` states.
pub fn button_tw<'a, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss,
) -> Button<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: button::Catalog + 'a,
    Theme::Class<'a>: From<button::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::Renderer + 'a,
{
    let style = classes.into_iss();
    let (width, height, _) = resolve_box_lengths(&style);

    Button::new(content)
        .padding(effective_padding(&style))
        .width(width)
        .height(height)
        .style(move |_theme: &Theme, status| button_style_for_status(&style, status))
}

fn input_style_for_status(style: &IssStyle, status: text_input::Status) -> text_input::Style {
    let state_opt: Option<&StateStyle> = match status {
        text_input::Status::Active => None,
        text_input::Status::Hovered => Some(&style.hover),
        text_input::Status::Focused => Some(&style.focus),
        text_input::Status::Disabled => Some(&style.disabled),
    };

    let opacity = state_opt.and_then(|s| s.opacity).or(style.opacity);
    let background = style
        .resolved_bg(state_opt)
        .map(|c| Background::Color(to_iced_color(c)))
        .unwrap_or(Background::Color(Color::TRANSPARENT));

    let value = style
        .resolved_text_color(state_opt)
        .map(to_iced_color)
        .unwrap_or_else(|| {
            let mut c = Color::WHITE;
            if let Some(op) = opacity {
                c.a *= op.clamp(0.0, 1.0);
            }
            c
        });

    let placeholder = Color {
        a: value.a * 0.5,
        ..value
    };

    let mut bw = state_opt
        .and_then(|s| s.border_width)
        .or(style.border_width)
        .unwrap_or(0.0);

    let mut border_color = if bw > 0.0 {
        let c = style.resolved_border_color(state_opt).unwrap_or_else(|| {
            match opacity {
                Some(op) => DEFAULT_BORDER_COLOR.with_opacity(op),
                None => DEFAULT_BORDER_COLOR,
            }
        });
        to_iced_color(c)
    } else {
        Color::TRANSPARENT
    };

    // If a state sets a focus/hover ring without an explicit border override, surface it cleanly
    if let Some(rw) = state_opt.and_then(|s| s.ring_width).filter(|&w| w > 0.0) {
        if state_opt.and_then(|s| s.border_width).is_none()
            && state_opt.and_then(|s| s.border_color).is_none()
        {
            bw = rw;
            border_color = to_iced_color(style.resolved_ring_color(state_opt));
        }
    }

    let radius = state_opt
        .and_then(|s| s.border_radius)
        .or(style.border_radius)
        .unwrap_or(0.0);

    let selection = Color::from_rgba(0.23, 0.51, 0.96, 0.35);

    text_input::Style {
        background,
        border: Border {
            color: border_color,
            width: bw,
            radius: Radius::new(radius),
        },
        icon: placeholder,
        placeholder,
        value,
        selection,
    }
}

/// Creates a Tailwind-styled [`TextInput`] with full `hover:*`, `focus:*`, and `disabled:*` states.
pub fn input_tw<'a, Message, Theme, Renderer>(
    placeholder: &str,
    value: &str,
    classes: impl IntoIss,
) -> TextInput<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: text_input::Catalog + 'a,
    Theme::Class<'a>: From<text_input::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font> + 'a,
{
    let style = classes.into_iss();
    let (width, _, _) = resolve_box_lengths(&style);

    let mut pad = effective_padding(&style);
    if let Some(IssLength::Px(target_h)) = style.height {
        if style.pad_top.is_none() && style.pad_bottom.is_none() {
            let font_sz = style.font_size.unwrap_or(16.0);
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

    let mut input = TextInput::new(placeholder, value)
        .width(width)
        .padding(pad)
        .style(move |_theme: &Theme, status| input_style_for_status(&style, status));

    if let Some(sz) = style.font_size {
        input = input.size(sz);
    }
    if let Some(lh) = style.resolved_line_height() {
        input = input.line_height(to_iced_line_height(lh));
    }
    if style.font_weight.is_some() || style.font_family.is_some() {
        let family = style
            .font_family
            .map(to_iced_family)
            .unwrap_or(Family::SansSerif);
        let weight = style
            .font_weight
            .map(to_iced_weight)
            .unwrap_or(Weight::Normal);
        input = input.font(Font {
            family,
            weight,
            ..Font::DEFAULT
        });
    }
    if let Some(align) = style.text_align {
        input = input.align_x(match align {
            TextAlign::Left => alignment::Horizontal::Left,
            TextAlign::Center => alignment::Horizontal::Center,
            TextAlign::Right => alignment::Horizontal::Right,
        });
    }

    input
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMPILE_TIME_CARD: IssStyle = tw!(
        "p-4 bg-zinc-900 border border-zinc-700 rounded-xl shadow-md \
         hover:bg-zinc-800 active:bg-zinc-700 focus:border-[#F5E027] disabled:opacity-50"
    );

    const COMPILE_TIME_M2: IssStyle = tw!(
        "m-2 mx-auto grid grid-cols-3 gap-3 overflow-hidden ring-2 ring-amber-400 \
         divide-y divide-zinc-800 text-sm leading-tight font-mono truncate"
    );

    #[test]
    fn compile_time_tw_matches_runtime_parser_and_typed_builder() {
        let runtime = "p-4 bg-zinc-900 border border-zinc-700 rounded-xl shadow-md \
            hover:bg-zinc-800 active:bg-zinc-700 focus:border-[#F5E027] disabled:opacity-50"
            .into_iss();
        let typed = IssStyle::new()
            .p(4)
            .bg(palette::ZINC_900)
            .border()
            .border_color(palette::ZINC_700)
            .rounded_xl()
            .shadow_md()
            .hover(|s| s.bg(palette::ZINC_800))
            .active(|s| s.bg(palette::ZINC_700))
            .focus(|s| s.border_color(IssColor::hex(0xF5E027)))
            .disabled(|s| s.opacity(50));

        assert_eq!(COMPILE_TIME_CARD, runtime);
        assert_eq!(COMPILE_TIME_CARD, typed);

        let typed_m2 = IssStyle::new()
            .m(2)
            .mx_auto()
            .grid()
            .grid_cols(3)
            .gap(3)
            .overflow_hidden()
            .ring_2()
            .ring_color(palette::AMBER_400)
            .divide_y()
            .divide_color(palette::ZINC_800)
            .text_sm()
            .leading_tight()
            .font_mono()
            .truncate();
        assert_eq!(COMPILE_TIME_M2, typed_m2);
    }

    #[test]
    fn typed_and_short_preludes_pass_into_tw_ergonomically() {
        let typed_card: Element<'_, (), iced::Theme, iced::Renderer> = {
            use crate::typed::*;
            let s = style()
                .p(4)
                .bg(palette::ZINC_900)
                .rounded_xl()
                .hover(|h| h.bg(palette::ZINC_800));
            iced::widget::text("Typed surface").tw(s)
        };
        let _short_box: Element<'_, (), iced::Theme, iced::Renderer> = {
            use crate::short::*;
            typed_card.tw(s().p(2).bg(hex(0x141416)).border().border_color(palette::ZINC_800))
        };
    }

    #[test]
    fn button_and_input_state_transitions_apply_overrides() {
        let idle = button_style_for_status(&COMPILE_TIME_CARD, button::Status::Active);
        let hovered = button_style_for_status(&COMPILE_TIME_CARD, button::Status::Hovered);
        let pressed = button_style_for_status(&COMPILE_TIME_CARD, button::Status::Pressed);
        let disabled = button_style_for_status(&COMPILE_TIME_CARD, button::Status::Disabled);

        assert_eq!(
            idle.background,
            Some(Background::Color(to_iced_color(IssColor::from_hex_u32(0x18181b))))
        );
        assert_eq!(
            hovered.background,
            Some(Background::Color(to_iced_color(IssColor::from_hex_u32(0x27272a))))
        );
        assert_eq!(
            pressed.background,
            Some(Background::Color(to_iced_color(IssColor::from_hex_u32(0x3f3f46))))
        );
        assert_eq!(
            disabled.background,
            Some(Background::Color(to_iced_color(
                IssColor::from_hex_u32(0x18181b).with_opacity(0.5)
            )))
        );

        let focused = input_style_for_status(&COMPILE_TIME_CARD, text_input::Status::Focused);
        assert_eq!(
            focused.border.color,
            to_iced_color(IssColor::from_hex_u32(0xf5e027))
        );

        // Glass input preset state calibration
        let glass_in = tw!("glass-input-dark");
        let glass_focused = input_style_for_status(&glass_in, text_input::Status::Focused);
        assert_eq!(glass_focused.border.width, 1.25);
        assert_eq!(
            glass_focused.border.color,
            to_iced_color(IssColor::rgba(245, 224, 39, 166))
        );
    }

    #[test]
    fn widget_constructors_compile_with_default_iced_renderer() {
        let label = text_tw::<iced::Theme, iced::Renderer>(
            "ISS Ready",
            tw!("text-sm leading-tight font-bold font-mono truncate text-white"),
        );
        let btn: Element<'_, (), iced::Theme, iced::Renderer> =
            button_tw(label, tw!("px-4 py-2 bg-[#F5E027] hover:bg-yellow-300 text-[#141416] rounded-lg"))
                .on_press(())
                .into();
        let inp: Element<'_, (), iced::Theme, iced::Renderer> =
            input_tw("Placeholder", "", tw!("w-full px-3 py-2 glass-input-dark"))
                .into();
        let grid: Element<'_, (), iced::Theme, iced::Renderer> = grid_tw(
            [
                box_tw(Space::new(0, 0), tw!("w-full h-8 bg-zinc-800 rounded-lg")),
                box_tw(Space::new(0, 0), tw!("w-full h-8 bg-zinc-800 rounded-lg")),
            ],
            tw!("w-full grid-cols-2 gap-3"),
        );
        let _tree: Element<'_, (), iced::Theme, iced::Renderer> = col_tw(
            [
                row_tw([btn], tw!("w-full items-center justify-between gap-3")),
                grid,
                inp,
            ],
            tw!("w-full p-4 gap-3 bg-zinc-950 divide-y divide-zinc-800 overflow-y-auto"),
        );
        let _ext: Element<'_, (), iced::Theme, iced::Renderer> =
            iced::widget::text("Dynamic").tw("p-2 m-2 bg-zinc-800 rounded-md ring-2 ring-amber-400");
    }
}
