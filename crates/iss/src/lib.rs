//! ISS (Iced Style Sheet): One unified [`IssStyle`] IR for Iced 0.13 with two ergonomic,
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
mod flex_grid;
mod layout_m5;
mod layout_widgets;
mod sized;

use iced::alignment;
use iced::border::{Border, Radius};
use iced::font::{Family, Font, Weight};
use iced::widget::{
    button, container, image as iced_widget_image, scrollable, text, text_input, Button, Column,
    Container, Row, Scrollable, Space, Text, TextInput,
};
use iced::{Background, Color, Element, Length, Padding, Pixels, Shadow, Size, Vector};

pub use crate::decorators::IssRoundedClip;
pub use crate::flex_grid::{IssFlex, IssGrid};
pub use crate::layout_m5::{IssFloatFlow, IssHidden, IssImage, IssScrollable, IssVisibility};
pub use crate::layout_widgets::{IssAspectRatio, IssBoxDecoration, IssColumns};
#[doc(hidden)]
pub use iss_core as __private_core;
pub use iss_core::{
    palette, parse_classes, AlignContent, AlignItems, AlignSelf, AspectRatio, BoxDecorationBreak,
    BoxSizing, BreakEdge, BreakInside, Breakpoint, Clear, Columns, Display, FlexDirection,
    FlexWrap, Float, FontFamily, FontWeight, GridAutoFlow, GridLine, GridTemplate, GridTrack,
    GridTrackBound, Isolation, IssColor, IssLength, IssOffset, IssStyle, IssTheme, JustifyContent,
    JustifyItems, JustifySelf, LineHeight, ObjectFit, ObjectPosition, Overflow, OverscrollBehavior,
    ParseError, Position, Px, ResolvedStyle, ShadowPreset, StateStyle, StylePatch, TextAlign,
    TwUnit, Visibility, ZIndex, DEFAULT_BORDER_COLOR, DEFAULT_RING_COLOR, MAX_GRID_TRACKS,
};
pub use iss_macros::tw;

/// Clean prelude for the typed Rust builder surface (`use iss::typed::*;`).
///
/// Unused surfaces tree-shake cleanly to 0 bytes with `lto = "thin"`.
pub mod typed {
    pub use crate::{
        box_tw, button_tw, col_tw, columns_tw, flex_tw, flow_tw, grid_tw, image_tw, inline_box_tw,
        input_tw, palette, row_tw, stack_tw, text_tw, tw_resolve, tw_responsive, tw_themed,
        AlignContent, AlignItems, AlignSelf, AspectRatio, BoxDecorationBreak, BoxSizing, BreakEdge,
        BreakInside, Breakpoint, Clear, Columns, Display, FlexDirection, FlexWrap, Float,
        FontFamily, GridAutoFlow, GridLine, GridTemplate, GridTrack, GridTrackBound, IntoIss,
        Isolation, IssAspectRatio, IssBoxDecoration, IssColor, IssColumns, IssFlex, IssFloatFlow,
        IssGrid, IssHidden, IssImage, IssLength, IssOffset, IssRoundedClip, IssScrollable,
        IssStyle, IssTheme, IssViewport, IssVisibility, JustifyContent, JustifyItems, JustifySelf,
        LineHeight, ObjectFit, ObjectPosition, Overflow, OverscrollBehavior, Position, Px,
        ResolvedStyle, ShadowPreset, StateStyle, StylePatch, TwExt, TwUnit, Visibility, ZIndex,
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
        box_tw, button_tw, col_tw, columns_tw, flex_tw, flow_tw, grid_tw, image_tw, inline_box_tw,
        input_tw, palette, row_tw, stack_tw, text_tw, tw, tw_resolve, tw_responsive, tw_themed,
        AlignContent, AlignItems, AlignSelf, AspectRatio, BoxDecorationBreak, BoxSizing, BreakEdge,
        BreakInside, Clear, Columns, Display, FlexDirection, FlexWrap, Float, GridAutoFlow,
        GridLine, GridTemplate, GridTrack, GridTrackBound, IntoIss, Isolation, IssAspectRatio,
        IssBoxDecoration, IssColor, IssColumns, IssFlex, IssFloatFlow, IssGrid, IssHidden,
        IssImage, IssLength, IssOffset, IssScrollable, IssStyle, IssTheme, IssViewport,
        IssVisibility, JustifyContent, JustifyItems, JustifySelf, ObjectFit, ObjectPosition,
        Overflow, OverscrollBehavior, Position, Px, ResolvedStyle, StateStyle, StylePatch, TwExt,
        TwUnit, Visibility, ZIndex,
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

use crate::decorators::{
    corners_to_radius, IssAlignSnap, IssClip, IssIsolate, IssPositioned, IssRing, IssStack,
    IssSurface,
};
use crate::flex_grid::{FlexGridItemMeta, IssFlexGridMeta};
use crate::layout_m5::{is_hidden_element, IssFloatMeta};
use crate::layout_widgets::IssBreakMeta;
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

/// Resolves responsive breakpoints (`sm:`, `md:`, `lg:`, `xl:`) for the given viewport width.
#[inline]
pub fn tw_responsive(classes: impl IntoIss, viewport_width: f32) -> ResolvedStyle {
    classes.into_iss().resolve_for_width(viewport_width)
}

/// Resolves `dark:` theme overrides for the given light/dark mode flag.
#[inline]
pub fn tw_themed(classes: impl IntoIss, is_dark: bool) -> ResolvedStyle {
    classes.into_iss().resolve_dark(is_dark)
}

/// Resolves both responsive breakpoints (`sm:`..`xl:`) and `dark:` overrides in one call.
#[inline]
pub fn tw_resolve(classes: impl IntoIss, viewport_width: f32, is_dark: bool) -> ResolvedStyle {
    classes.into_iss().resolve(viewport_width, is_dark)
}

/// Lightweight viewport + light/dark mode context for resolving responsive and themed styles
/// across an Iced `view()` tree without duplicating conditional style closures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IssViewport {
    pub width: f32,
    pub is_dark: bool,
}

impl IssViewport {
    /// Creates a light-mode viewport context at `width` pixels.
    #[inline]
    pub const fn new(width: f32) -> Self {
        Self {
            width,
            is_dark: false,
        }
    }

    /// Creates a viewport context with explicit `width` and `is_dark` mode.
    #[inline]
    pub const fn with_theme(width: f32, is_dark: bool) -> Self {
        Self { width, is_dark }
    }

    /// Creates a dark-mode viewport context at `width` pixels.
    #[inline]
    pub const fn dark(width: f32) -> Self {
        Self {
            width,
            is_dark: true,
        }
    }

    /// Creates a light-mode viewport context at `width` pixels.
    #[inline]
    pub const fn light(width: f32) -> Self {
        Self {
            width,
            is_dark: false,
        }
    }

    /// Returns the active Tailwind v4 [`Breakpoint`] for this viewport width.
    #[inline]
    pub fn breakpoint(&self) -> Breakpoint {
        Breakpoint::from_width(self.width)
    }

    /// Returns the matching semantic [`IssTheme`] tokens (`DARK` or `LIGHT`).
    #[inline]
    pub const fn theme(&self) -> IssTheme {
        IssTheme::from_dark(self.is_dark)
    }

    /// Resolves responsive breakpoints and `dark:` overrides for any [`IntoIss`] input.
    #[inline]
    pub fn resolve(&self, classes: impl IntoIss) -> ResolvedStyle {
        classes.into_iss().resolve(self.width, self.is_dark)
    }

    /// Shorthand alias for [`Self::resolve`].
    #[inline]
    pub fn tw(&self, classes: impl IntoIss) -> ResolvedStyle {
        self.resolve(classes)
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

/// Converts per-corner radii `[top_left, top_right, bottom_right, bottom_left]` into [`Radius`].
#[inline]
pub fn to_iced_radius(r: [f32; 4]) -> Radius {
    corners_to_radius(r)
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

fn border_padding(style: &IssStyle) -> Padding {
    let [bt, br, bb, bl] = style.resolved_border_widths();
    Padding {
        top: bt,
        right: br,
        bottom: bb,
        left: bl,
    }
}

fn effective_padding(style: &IssStyle) -> Padding {
    let [t, r, b, l] = style.resolved_padding();
    let [bt, br, bb, bl] = style.resolved_border_widths();
    // CSS `box-sizing: border-box` places padding inside the border; Iced draws
    // borders inside bounds without offsetting padding, so we add per-side border widths.
    Padding {
        top: t + bt,
        right: r + br,
        bottom: b + bb,
        left: l + bl,
    }
}

fn content_box_extra(style: &IssStyle) -> Size {
    if style.box_sizing == Some(BoxSizing::Content) {
        let [pt, pr, pb, pl] = style.resolved_padding();
        let [bt, br, bb, bl] = style.resolved_border_widths();
        Size::new(pl + pr + bl + br, pt + pb + bt + bb)
    } else {
        Size::ZERO
    }
}

fn is_out_of_flow_position(pos: Option<Position>) -> bool {
    matches!(pos, Some(Position::Absolute | Position::Fixed))
}

fn resolve_box_lengths(style: &IssStyle) -> (Length, Length, bool) {
    let extra = content_box_extra(style);
    let needs_sized_wrapper = matches!(
        style.width,
        Some(IssLength::Fraction(_, _) | IssLength::Percent(_))
    ) || matches!(
        style.height,
        Some(IssLength::Fraction(_, _) | IssLength::Percent(_))
    ) || style.min_width.is_some()
        || style.min_height.is_some();

    let abs_stretch_x = is_out_of_flow_position(style.position)
        && style.pos_left.is_some_and(IssOffset::is_definite)
        && style.pos_right.is_some_and(IssOffset::is_definite);
    let abs_stretch_y = is_out_of_flow_position(style.position)
        && style.pos_top.is_some_and(IssOffset::is_definite)
        && style.pos_bottom.is_some_and(IssOffset::is_definite);

    let mut w = match style.width {
        Some(IssLength::Px(px)) => Length::Fixed(px + extra.width),
        Some(IssLength::Full | IssLength::Fraction(_, _) | IssLength::Percent(_)) => Length::Fill,
        Some(IssLength::Auto) | None => {
            if abs_stretch_x
                || (style.display == Some(Display::Block)
                    && !matches!(
                        style.float,
                        Some(Float::Left | Float::Right | Float::Start | Float::End)
                    ))
            {
                Length::Fill
            } else {
                Length::Shrink
            }
        }
    };

    let mut h = match style.height {
        Some(IssLength::Px(px)) => Length::Fixed(px + extra.height),
        Some(IssLength::Full | IssLength::Fraction(_, _) | IssLength::Percent(_)) => Length::Fill,
        Some(IssLength::Auto) | None => {
            if abs_stretch_y {
                Length::Fill
            } else {
                Length::Shrink
            }
        }
    };

    if style.is_flex_grow() && style.flex_basis == Some(IssLength::Percent(0.0)) {
        match (style.width, style.height) {
            (None, Some(_)) => w = Length::Fill,
            (Some(_), None) => h = Length::Fill,
            (None, None) => w = Length::Fill,
            (Some(_), Some(_)) => {}
        }
    }

    (w, h, needs_sized_wrapper)
}

fn resolve_border_color(style: &IssStyle) -> Color {
    if style.has_border() {
        let c = style.resolved_border_color(None).unwrap_or_else(|| {
            match style.opacity {
                Some(op) => DEFAULT_BORDER_COLOR.with_opacity(op),
                None => DEFAULT_BORDER_COLOR,
            }
        });
        to_iced_color(c)
    } else {
        Color::TRANSPARENT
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
        if style.is_flex_grow()
            && style.flex_basis == Some(IssLength::Percent(0.0))
            && !inner_hint.height.is_fill()
        {
            outer = outer.width(Length::Fill);
        }
        outer.into()
    } else {
        let outer_w = if inner_hint.width.is_fill()
            || (style.is_flex_grow() && style.flex_basis == Some(IssLength::Percent(0.0)))
        {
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
    skip_user_padding: bool,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::Renderer + 'a,
{
    if style.is_hidden() {
        return IssHidden::new().into();
    }

    let extra = content_box_extra(&style);
    let (width, height, needs_sized) = resolve_box_lengths(&style);
    let bg = style.resolved_bg(None).map(to_iced_color);
    let border_widths = style.resolved_border_widths();
    let border_color = resolve_border_color(&style);
    let border_radius = style.resolved_border_radius();
    let has_radius = style.has_border_radius();
    let shadow = style
        .shadow
        .map(|sh| to_iced_shadow(sh, style.opacity))
        .unwrap_or_default();
    let text_color = style.resolved_text_color(None).map(to_iced_color);
    let max_width = match style.max_width {
        Some(IssLength::Px(mw)) => mw + extra.width,
        _ => f32::INFINITY,
    };
    let max_height = match style.max_height {
        Some(IssLength::Px(mh)) => mh + extra.height,
        _ => f32::INFINITY,
    };
    let u_pad = if skip_user_padding {
        Padding::ZERO
    } else {
        user_padding(&style)
    };
    let b_pad = border_padding(&style);

    let surface: Element<'a, Message, Theme, Renderer> = if style.is_scrollable() {
        let scroll_x = matches!(style.overflow_x, Some(Overflow::Auto | Overflow::Scroll));
        let scroll_y = matches!(style.overflow_y, Some(Overflow::Auto | Overflow::Scroll));
        let dir = match (scroll_x, scroll_y) {
            (true, true) => scrollable::Direction::Both {
                vertical: slim_scrollbar(),
                horizontal: slim_scrollbar(),
            },
            (true, false) => scrollable::Direction::Horizontal(slim_scrollbar()),
            _ => scrollable::Direction::Vertical(slim_scrollbar()),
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
            .style(|_theme: &Theme, status| slim_scrollable_style(status))
            .into();

        let guarded: Element<'a, Message, Theme, Renderer> = if matches!(
            style.overscroll_x,
            Some(OverscrollBehavior::Contain | OverscrollBehavior::None)
        ) || matches!(
            style.overscroll_y,
            Some(OverscrollBehavior::Contain | OverscrollBehavior::None)
        ) {
            IssScrollable::new(scroller, style.overscroll_x, style.overscroll_y).into()
        } else {
            scroller
        };

        IssSurface::new(
            guarded,
            b_pad,
            width,
            height,
            max_width,
            max_height,
            bg,
            border_widths,
            border_color,
            border_radius,
            shadow,
            text_color,
            true,
            true,
            has_radius,
            false,
            false,
        )
        .into()
    } else if style.is_clipped() {
        let mut clip_x =
            matches!(style.overflow_x, Some(Overflow::Hidden | Overflow::Clip)) || style.truncate;
        let mut clip_y = matches!(style.overflow_y, Some(Overflow::Hidden | Overflow::Clip));
        // CSS Overflow Level 3: setting one axis to `hidden` promotes the unspecified/visible
        // perpendicular axis to `auto` (clipping both axes), whereas `clip` stays single-axis.
        if style.overflow_x == Some(Overflow::Hidden)
            && matches!(style.overflow_y, None | Some(Overflow::Visible))
        {
            clip_y = true;
        }
        if style.overflow_y == Some(Overflow::Hidden)
            && matches!(style.overflow_x, None | Some(Overflow::Visible))
        {
            clip_x = true;
        }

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
            .padding(u_pad)
            .width(inner_w)
            .height(inner_h);
        if let Some(ax) = align_x_override {
            padded_inner = padded_inner.align_x(ax);
        }
        if let Some(ay) = align_y_override {
            padded_inner = padded_inner.align_y(ay);
        }

        let clipped = IssClip::new(padded_inner.into(), clip_x, clip_y);

        IssSurface::new(
            clipped.into(),
            b_pad,
            width,
            height,
            max_width,
            max_height,
            bg,
            border_widths,
            border_color,
            border_radius,
            shadow,
            text_color,
            clip_x,
            clip_y,
            clip_x && clip_y && has_radius,
            false,
            false,
        )
        .into()
    } else {
        let allow_overflow_x = matches!(style.overflow_x, Some(Overflow::Visible));
        let allow_overflow_y = matches!(style.overflow_y, Some(Overflow::Visible));
        let aligned_content = if align_x_override.is_some() || align_y_override.is_some() {
            IssAlignSnap::new(content, align_x_override, align_y_override).into()
        } else {
            content
        };
        let total_pad = if skip_user_padding {
            b_pad
        } else {
            effective_padding(&style)
        };
        IssSurface::new(
            aligned_content,
            total_pad,
            width,
            height,
            max_width,
            max_height,
            bg,
            border_widths,
            border_color,
            border_radius,
            shadow,
            text_color,
            false,
            false,
            false,
            allow_overflow_x,
            allow_overflow_y,
        )
        .into()
    };

    let mut elem = surface;

    let abs_stretch_x = is_out_of_flow_position(style.position)
        && style.pos_left.is_some_and(IssOffset::is_definite)
        && style.pos_right.is_some_and(IssOffset::is_definite);
    let abs_stretch_y = is_out_of_flow_position(style.position)
        && style.pos_top.is_some_and(IssOffset::is_definite)
        && style.pos_bottom.is_some_and(IssOffset::is_definite);

    if let Some(ratio) = style.aspect_ratio.and_then(AspectRatio::ratio) {
        elem = IssAspectRatio::new(
            elem,
            ratio,
            style.width,
            style.height,
            style.min_width,
            style.max_width,
            style.min_height,
            style.max_height,
            extra,
            style.is_flex_grow(),
            abs_stretch_x,
            abs_stretch_y,
        )
        .into();
    } else if needs_sized {
        elem = IssSized::new(
            elem,
            style.width,
            style.height,
            style.min_width,
            style.max_width,
            style.min_height,
            style.max_height,
            extra,
            style.is_flex_grow(),
        )
        .into();
    }

    if let Some(rw) = style.ring_width {
        if rw > 0.0 {
            let rc = to_iced_color(style.resolved_ring_color(None));
            elem = IssRing::new(elem, rw, rc, border_radius).into();
        }
    }

    if let Some(vis) = style.visibility {
        if vis != Visibility::Visible {
            elem = IssVisibility::new(elem, vis).into();
        }
    }

    elem = apply_outer_margin(elem, &style);

    if style.isolation == Some(Isolation::Isolate) && !skip_user_padding {
        elem = IssIsolate::new(elem).into();
    }

    if style.float.is_some() || style.clear.is_some() {
        elem = IssFloatMeta::new(elem, style.float, style.clear).into();
    }

    let mb = style.margin_bottom.unwrap_or(0.0);
    if style.break_before.is_some()
        || style.break_after.is_some()
        || style.break_inside.is_some()
        || mb > 0.0
    {
        elem = IssBreakMeta::new(
            elem,
            style.break_before,
            style.break_after,
            style.break_inside,
            mb,
        )
        .into();
    }

    if style.has_flex_grid_item_meta() {
        let baseline_hint = style.font_size.map(|sz| {
            let [pt, _, _, _] = style.resolved_padding();
            let [bt, _, _, _] = style.resolved_border_widths();
            let lh = match style.resolved_line_height() {
                Some(LineHeight::Absolute(px)) => px,
                Some(LineHeight::Relative(r)) => (sz * r).round(),
                None => (sz * 1.3).round(),
            };
            bt + pt + lh * 0.5 + sz * 0.35
        });
        elem = IssFlexGridMeta::new(
            elem,
            FlexGridItemMeta {
                flex_basis: style.flex_basis,
                flex_grow: style.flex_grow,
                flex_shrink: style.flex_shrink,
                order: style.order.unwrap_or(0),
                grid_col_start: style.grid_col_start,
                grid_col_end: style.grid_col_end,
                grid_row_start: style.grid_row_start,
                grid_row_end: style.grid_row_end,
                align_self: style.align_self,
                justify_self: style.justify_self,
                has_explicit_width: style.width.is_some(),
                has_explicit_height: style.height.is_some(),
                min_width: style.min_width,
                max_width: style.max_width,
                min_height: style.min_height,
                max_height: style.max_height,
                baseline_hint,
            },
        )
        .into();
    }

    if matches!(style.position, Some(Position::Absolute | Position::Fixed)) {
        elem = IssPositioned::new(
            elem,
            style.pos_top,
            style.pos_right,
            style.pos_bottom,
            style.pos_left,
            style.z_index,
            false,
        )
        .into();
    } else if style.position == Some(Position::Relative)
        && (style.pos_top.is_some()
            || style.pos_right.is_some()
            || style.pos_bottom.is_some()
            || style.pos_left.is_some()
            || style.z_index.is_some())
    {
        elem = IssPositioned::new(
            elem,
            style.pos_top,
            style.pos_right,
            style.pos_bottom,
            style.pos_left,
            style.z_index,
            true,
        )
        .into();
    }

    elem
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

/// Wraps any element in a Tailwind-styled container.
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
    wrap_in_styled_container(content.into(), style, align_x, align_y, false)
}

/// Creates a Tailwind-styled horizontal flex container (`flex-row` / `flex-row-reverse`) with
/// `flex-wrap`/`flex-wrap-reverse`, `gap-*`, `items-*`, `justify-*`, `content-*`, child `basis-*`/
/// `flex-*`/`grow-*`/`shrink-*`/`order-*`/`self-*`, `divide-x`, `p-*`, `m-*`, `w-*`, `h-*`,
/// `bg-*`, `border-*`, `ring-*`, `rounded-*`, `overflow-*`, and `shadow-*`.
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
    if style.is_hidden() {
        return IssHidden::new().into();
    }
    let children_vec: Vec<Element<'a, Message, Theme, Renderer>> = children
        .into_iter()
        .filter(|c| !is_hidden_element(c))
        .collect();
    let has_fill_child = children_vec
        .iter()
        .any(|c| c.as_widget().size_hint().width.is_fill());

    let (box_w, box_h, _) = resolve_box_lengths(&style);
    let outer_has_width = !matches!(box_w, Length::Shrink)
        || (is_out_of_flow_position(style.position)
            && style.pos_left.is_some_and(IssOffset::is_definite)
            && style.pos_right.is_some_and(IssOffset::is_definite));
    let outer_has_height = !matches!(box_h, Length::Shrink)
        || (is_out_of_flow_position(style.position)
            && style.pos_top.is_some_and(IssOffset::is_definite)
            && style.pos_bottom.is_some_and(IssOffset::is_definite));

    let gap_x = style.gap_x.unwrap_or(0.0);
    let gap_y = style.gap_y.unwrap_or(0.0);
    let justify = style.justify_content.unwrap_or(JustifyContent::Start);
    let divide_w = style.divide_x.filter(|&w| w > 0.0);

    if let Some(dw) = divide_w {
        let (row_children, effective_spacing) = if children_vec.len() >= 2 {
            let dcol = to_iced_color(style.resolved_divide_color());
            let mut out = Vec::with_capacity(children_vec.len() * 3);
            let last_idx = children_vec.len() - 1;
            for (idx, child) in children_vec.into_iter().enumerate() {
                out.push(child);
                if idx < last_idx {
                    if justify == JustifyContent::Between {
                        out.push(Space::with_width(Length::Fill).into());
                    } else if gap_x > 0.0 {
                        out.push(Space::with_width(Length::Fixed(gap_x)).into());
                    }
                    out.push(make_divider(Length::Fixed(dw), Length::Fill, dcol));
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
        let align_y = match style.align_items {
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
        return wrap_in_styled_container(row.into(), style, ctr_align_x, None, false);
    }

    let scroll_x = matches!(style.overflow_x, Some(Overflow::Auto | Overflow::Scroll));
    let scroll_y = matches!(style.overflow_y, Some(Overflow::Auto | Overflow::Scroll));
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
    let dir = match style.flex_direction {
        Some(FlexDirection::RowReverse) => FlexDirection::RowReverse,
        _ => FlexDirection::Row,
    };
    let wrap = style.flex_wrap.unwrap_or(FlexWrap::Nowrap);
    let align_content = style.align_content.unwrap_or(AlignContent::Normal);
    let align_items = style.align_items.unwrap_or(AlignItems::Start);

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
    );
    wrap_in_styled_container(flex.into(), style, None, None, false)
}

/// Creates a Tailwind-styled vertical flex container (`flex-col` / `flex-col-reverse`) with
/// `flex-wrap`/`flex-wrap-reverse`, `gap-*`, `items-*`, `justify-*`, `content-*`, child `basis-*`/
/// `flex-*`/`grow-*`/`shrink-*`/`order-*`/`self-*`, `divide-y`, `p-*`, `m-*`, `w-*`, `h-*`,
/// `bg-*`, `border-*`, `ring-*`, `rounded-*`, `overflow-*`, and `shadow-*`.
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
    if style.is_hidden() {
        return IssHidden::new().into();
    }
    let children_vec: Vec<Element<'a, Message, Theme, Renderer>> = children
        .into_iter()
        .filter(|c| !is_hidden_element(c))
        .collect();
    let has_fill_child = children_vec
        .iter()
        .any(|c| c.as_widget().size_hint().height.is_fill());

    let (box_w, box_h, _) = resolve_box_lengths(&style);
    let outer_has_width = !matches!(box_w, Length::Shrink)
        || (is_out_of_flow_position(style.position)
            && style.pos_left.is_some_and(IssOffset::is_definite)
            && style.pos_right.is_some_and(IssOffset::is_definite));
    let outer_has_height = !matches!(box_h, Length::Shrink)
        || (is_out_of_flow_position(style.position)
            && style.pos_top.is_some_and(IssOffset::is_definite)
            && style.pos_bottom.is_some_and(IssOffset::is_definite));

    let gap_x = style.gap_x.unwrap_or(0.0);
    let gap_y = style.gap_y.unwrap_or(0.0);
    let justify = style.justify_content.unwrap_or(JustifyContent::Start);
    let divide_w = style.divide_y.filter(|&w| w > 0.0);

    if let Some(dw) = divide_w {
        let (col_children, effective_spacing) = if children_vec.len() >= 2 {
            let dcol = to_iced_color(style.resolved_divide_color());
            let mut out = Vec::with_capacity(children_vec.len() * 3);
            let last_idx = children_vec.len() - 1;
            for (idx, child) in children_vec.into_iter().enumerate() {
                out.push(child);
                if idx < last_idx {
                    if justify == JustifyContent::Between {
                        out.push(Space::with_height(Length::Fill).into());
                    } else if gap_y > 0.0 {
                        out.push(Space::with_height(Length::Fixed(gap_y)).into());
                    }
                    out.push(make_divider(Length::Fill, Length::Fixed(dw), dcol));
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
        let align_x = match style.align_items {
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
        return wrap_in_styled_container(col.into(), style, None, ctr_align_y, false);
    }

    let scroll_x = matches!(style.overflow_x, Some(Overflow::Auto | Overflow::Scroll));
    let scroll_y = matches!(style.overflow_y, Some(Overflow::Auto | Overflow::Scroll));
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
    let dir = match style.flex_direction {
        Some(FlexDirection::ColReverse) => FlexDirection::ColReverse,
        _ => FlexDirection::Col,
    };
    let wrap = style.flex_wrap.unwrap_or(FlexWrap::Nowrap);
    let align_content = style.align_content.unwrap_or(AlignContent::Normal);
    let align_items = style.align_items.unwrap_or(AlignItems::Start);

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
    );
    wrap_in_styled_container(flex.into(), style, None, None, false)
}

/// Creates a responsive flex container dispatching to [`row_tw`] when `flex-row`/`flex-row-reverse`
/// is active and [`col_tw`] when `flex-col`/`flex-col-reverse` (or default) is active.
pub fn flex_tw<'a, Message, Theme, Renderer>(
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
    match style.flex_direction {
        Some(FlexDirection::Row | FlexDirection::RowReverse) => row_tw(children, style),
        _ => col_tw(children, style),
    }
}

/// Creates a Tailwind-styled overlay stack (`relative`) supporting `absolute`, `inset-0`,
/// `top-*`, `right-*`, `bottom-*`, `left-*`, and `z-*` child layers.
///
/// Non-positioned base layers respect the container's `p-*` padding, while `absolute` layers
/// position against the full padding box (inside `border`), matching CSS positioning semantics.
pub fn stack_tw<'a, Message, Theme, Renderer>(
    layers: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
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
    if style.is_hidden() {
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

    let isolated = style.isolation == Some(Isolation::Isolate)
        || matches!(style.z_index, Some(ZIndex::Value(_)));
    let stack = IssStack::new(layers_vec, user_padding(&style), inner_w, inner_h, isolated);
    wrap_in_styled_container(stack.into(), style, None, None, true)
}

/// Creates a Tailwind-styled CSS Float/Clear Block Formatting Context (`flow_tw`) supporting
/// `float-left`, `float-right`, `float-start`, `float-end`, `float-none`, and
/// `clear-left`, `clear-right`, `clear-both`, `clear-start`, `clear-end`, `clear-none`.
pub fn flow_tw<'a, Message, Theme, Renderer>(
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
    if style.is_hidden() {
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
    wrap_in_styled_container(flow.into(), style, None, None, false)
}

/// Creates a Tailwind-styled raster image widget (`image_tw`) supporting exact CSS
/// `object-fit` (`object-contain`, `object-cover`, `object-fill`, `object-none`,
/// `object-scale-down`) and `object-position` (`object-top-left`..`object-bottom-right`).
pub fn image_tw<'a, Message, Theme, Renderer>(
    handle: impl Into<iced_widget_image::Handle>,
    classes: impl IntoIss,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'a,
{
    let style = classes.into_iss();
    if style.is_hidden() {
        return IssHidden::new().into();
    }
    let (box_w, box_h, _) = resolve_box_lengths(&style);
    let has_ratio = matches!(style.aspect_ratio, Some(AspectRatio::Ratio(_, _)));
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

    let fit = style.object_fit.unwrap_or(ObjectFit::Fill);
    let pos = style.object_position.unwrap_or(ObjectPosition::Center);
    let opacity = style.opacity.unwrap_or(1.0);
    let img = IssImage::new(handle.into(), fit, pos, opacity, inner_w, inner_h);
    wrap_in_styled_container(img.into(), style, None, None, false)
}

/// Creates a full W3C CSS 2D Grid container (`grid`, `grid-cols-1..12`/`none`/`[...]`,
/// `grid-rows-1..12`/`none`/`[...]`, `col-*`, `row-*`, `grid-flow-*`, `auto-cols-*`,
/// `auto-rows-*`, `gap-*`, `justify-*`, `content-*`, `items-*`, `self-*`, `place-*`).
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
    if style.is_hidden() {
        return IssHidden::new().into();
    }
    let children_vec: Vec<Element<'a, Message, Theme, Renderer>> = children
        .into_iter()
        .filter(|c| !is_hidden_element(c))
        .collect();

    let (box_w, box_h, _) = resolve_box_lengths(&style);
    let outer_has_width = !matches!(box_w, Length::Shrink)
        || (is_out_of_flow_position(style.position)
            && style.pos_left.is_some_and(IssOffset::is_definite)
            && style.pos_right.is_some_and(IssOffset::is_definite));
    let outer_has_height = !matches!(box_h, Length::Shrink)
        || (is_out_of_flow_position(style.position)
            && style.pos_top.is_some_and(IssOffset::is_definite)
            && style.pos_bottom.is_some_and(IssOffset::is_definite));

    let inner_w = if style.display == Some(Display::InlineGrid) && !outer_has_width {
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
        style.grid_template_columns,
        style.grid_template_rows,
        style.grid_auto_flow.unwrap_or(GridAutoFlow::Row),
        style.grid_auto_columns.unwrap_or(GridTrack::Auto),
        style.grid_auto_rows.unwrap_or(GridTrack::Auto),
        style.gap_x.unwrap_or(0.0),
        style.gap_y.unwrap_or(0.0),
        style.justify_content.unwrap_or(JustifyContent::Normal),
        style.align_content.unwrap_or(AlignContent::Normal),
        style.justify_items.unwrap_or(JustifyItems::Stretch),
        style.align_items.unwrap_or(AlignItems::Start),
        inner_w,
        inner_h,
    );

    wrap_in_styled_container(grid.into(), style, None, None, false)
}

/// Creates a Tailwind-styled CSS Multi-column Layout container (`columns-<N>`, `columns-3xs`..`7xl`,
/// `columns-auto`, `columns-[<value>]`) honoring `gap-*` / `gap-x-*` (default `16px` = `1em`),
/// `mb-*` vertical spacing, and child `break-before-*` / `break-after-*` / `break-inside-*` directives.
pub fn columns_tw<'a, Message, Theme, Renderer>(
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
    if style.is_hidden() {
        return IssHidden::new().into();
    }
    let children_vec: Vec<Element<'a, Message, Theme, Renderer>> = children
        .into_iter()
        .filter(|c| !is_hidden_element(c))
        .collect();
    let cols_spec = style.columns.unwrap_or(Columns::Auto);
    let col_gap = style.gap_x.unwrap_or(16.0);
    let (_, box_h, _) = resolve_box_lengths(&style);
    let inner_h = if !matches!(box_h, Length::Shrink) {
        Length::Fill
    } else {
        Length::Shrink
    };

    let multicol = IssColumns::new(children_vec, cols_spec, col_gap, Length::Fill, inner_h);
    wrap_in_styled_container(multicol.into(), style, None, None, false)
}

/// Creates a multi-line styled inline text box honoring CSS `box-decoration-break: clone | slice`
/// (`box-decoration-clone`, `box-decoration-slice`), splitting explicit `\n` lines into independently
/// decorated (`clone`) or sliced (`slice`) fragments with `px-*`, `py-*`, `bg-*`, `border-*`,
/// `rounded-*`, `text-*`, and `leading-*`.
pub fn inline_box_tw<'a, Message, Theme, Renderer>(
    content: &'a str,
    classes: impl IntoIss,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + text::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as text::Catalog>::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font> + 'a,
{
    let style = classes.into_iss();
    if style.is_hidden() {
        return IssHidden::new().into();
    }
    let mode = style
        .box_decoration_break
        .unwrap_or(BoxDecorationBreak::Slice);
    let font_sz = style.font_size.unwrap_or(16.0);
    let line_h = match style.resolved_line_height() {
        Some(LineHeight::Absolute(px)) => px,
        Some(LineHeight::Relative(r)) => (font_sz * r).round(),
        None => (font_sz * 1.3).round(),
    };
    // Exact Inter ascent+descent inline content height ratio (~1.21x font-size).
    let content_h = (font_sz * 1.21).round();

    let mut line_style = style;
    line_style.whitespace_nowrap = true;
    line_style.width = None;
    line_style.height = None;
    line_style.line_height = Some(LineHeight::Absolute(line_h));

    let lines: Vec<Element<'a, Message, Theme, Renderer>> = content
        .split('\n')
        .map(|segment| text_tw(segment, line_style).into())
        .collect();

    let bg = style.resolved_bg(None).map(to_iced_color);
    let border_widths = style.resolved_border_widths();
    let border_color = resolve_border_color(&style);
    let border_radius = style.resolved_border_radius();
    let shadow = style
        .shadow
        .map(|sh| to_iced_shadow(sh, style.opacity))
        .unwrap_or_default();
    let text_align = style.text_align.unwrap_or(TextAlign::Left);
    let width = match style.width {
        Some(IssLength::Px(px)) => Length::Fixed(px),
        Some(IssLength::Full | IssLength::Fraction(_, _) | IssLength::Percent(_)) => Length::Fill,
        Some(IssLength::Auto) | None => Length::Shrink,
    };

    let mut elem: Element<'a, Message, Theme, Renderer> = IssBoxDecoration::new(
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

    elem = apply_outer_margin(elem, &style);

    if style.has_flex_grid_item_meta() {
        let baseline_hint = style.font_size.map(|sz| {
            let [pt, _, _, _] = style.resolved_padding();
            let [bt, _, _, _] = style.resolved_border_widths();
            let lh = match style.resolved_line_height() {
                Some(LineHeight::Absolute(px)) => px,
                Some(LineHeight::Relative(r)) => (sz * r).round(),
                None => (sz * 1.3).round(),
            };
            bt + pt + lh * 0.5 + sz * 0.35
        });
        elem = IssFlexGridMeta::new(
            elem,
            FlexGridItemMeta {
                flex_basis: style.flex_basis,
                flex_grow: style.flex_grow,
                flex_shrink: style.flex_shrink,
                order: style.order.unwrap_or(0),
                grid_col_start: style.grid_col_start,
                grid_col_end: style.grid_col_end,
                grid_row_start: style.grid_row_start,
                grid_row_end: style.grid_row_end,
                align_self: style.align_self,
                justify_self: style.justify_self,
                has_explicit_width: style.width.is_some(),
                has_explicit_height: style.height.is_some(),
                min_width: style.min_width,
                max_width: style.max_width,
                min_height: style.min_height,
                max_height: style.max_height,
                baseline_hint,
            },
        )
        .into();
    }

    if matches!(style.position, Some(Position::Absolute | Position::Fixed)) {
        elem = IssPositioned::new(
            elem,
            style.pos_top,
            style.pos_right,
            style.pos_bottom,
            style.pos_left,
            style.z_index,
            false,
        )
        .into();
    }

    elem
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
                IssLength::Full | IssLength::Fraction(_, _) | IssLength::Percent(_) => Length::Fill,
                IssLength::Auto => Length::Shrink,
            });
        }
    }
    if let Some(h) = style.height {
        t = t.height(match h {
            IssLength::Px(px) => Length::Fixed(px),
            IssLength::Full | IssLength::Fraction(_, _) | IssLength::Percent(_) => Length::Fill,
            IssLength::Auto => Length::Shrink,
        });
    }

    t
}

fn button_style_for_status(style: &IssStyle, status: button::Status) -> button::Style {
    let active_overlay = style.hover.merge(&style.active);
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

    let base_bw = style.uniform_border_width().unwrap_or_else(|| {
        let [t, r, b, l] = style.resolved_border_widths();
        t.max(r).max(b).max(l)
    });
    let bw = state_opt.and_then(|s| s.border_width).unwrap_or(base_bw);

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
        .unwrap_or([0.0; 4]);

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
            radius: corners_to_radius(radius),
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
    let inner: Element<'a, Message, Theme, Renderer> = if align_x.is_some() || align_y.is_some() {
        IssAlignSnap::new(content.into(), align_x, align_y).into()
    } else {
        content.into()
    };

    Button::new(inner)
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

    let base_bw = style.uniform_border_width().unwrap_or_else(|| {
        let [t, r, b, l] = style.resolved_border_widths();
        t.max(r).max(b).max(l)
    });
    let mut bw = state_opt.and_then(|s| s.border_width).unwrap_or(base_bw);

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
        .unwrap_or([0.0; 4]);

    let selection = Color::from_rgba(0.23, 0.51, 0.96, 0.35);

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

    const COMPILE_TIME_M3: IssStyle = tw!(
        "relative w-full p-3 border-b border-l-2 border-zinc-200 rounded-t-2xl rounded-br-lg \
         bg-white text-zinc-900 sm:p-4 md:w-[280px] lg:w-[320px] \
         dark:bg-zinc-900 dark:text-zinc-100 dark:border-zinc-800 dark:hover:bg-zinc-800"
    );

    const COMPILE_TIME_M4: IssStyle = tw!(
        "w-40 aspect-video columns-3 break-before-column break-after-avoid \
         break-inside-avoid-column box-decoration-clone"
    );

    const COMPILE_TIME_M5: IssStyle = tw!(
        "box-content inline-block invisible float-left clear-both isolate \
         object-cover object-top-left overflow-x-clip overscroll-contain \
         fixed top-1/2 left-1/2 -z-10"
    );

    const COMPILE_TIME_M6: IssStyle = tw!(
        "flex-row-reverse flex-wrap-reverse basis-1/3 flex-auto grow-2 shrink-0 -order-1 \
         grid-cols-4 grid-rows-3 col-span-2 row-start-1 row-end-3 grid-flow-dense \
         auto-cols-fr auto-rows-[48px] justify-evenly justify-items-center justify-self-end \
         content-between items-stretch self-center place-items-center place-self-stretch"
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

        let typed_m3 = IssStyle::new()
            .relative()
            .w_full()
            .p(3)
            .border_b()
            .border_l_2()
            .border_color(palette::ZINC_200)
            .rounded_t_2xl()
            .rounded_br_lg()
            .bg(palette::WHITE)
            .text_color(palette::ZINC_900)
            .sm(|p| p.p(4))
            .md(|p| p.w_px(280))
            .lg(|p| p.w_px(320))
            .dark(|p| {
                p.bg(palette::ZINC_900)
                    .text_color(palette::ZINC_100)
                    .border_color(palette::ZINC_800)
            })
            .dark_hover(|h| h.bg(palette::ZINC_800));
        assert_eq!(COMPILE_TIME_M3, typed_m3);

        let typed_m4 = IssStyle::new()
            .w(40)
            .aspect_video()
            .columns(3)
            .break_before_column()
            .break_after_avoid()
            .break_inside_avoid_column()
            .box_decoration_clone();
        assert_eq!(COMPILE_TIME_M4, typed_m4);

        let typed_m5 = IssStyle::new()
            .box_content()
            .inline_block()
            .invisible()
            .float_left()
            .clear_both()
            .isolate()
            .object_cover()
            .object_top_left()
            .overflow_x_clip()
            .overscroll_contain()
            .fixed()
            .top_half()
            .left_half()
            .neg_z_10();
        assert_eq!(COMPILE_TIME_M5, typed_m5);

        let typed_m6 = IssStyle::new()
            .flex_row_reverse()
            .flex_wrap_reverse()
            .basis_third()
            .flex_auto()
            .grow_n(2)
            .shrink_0()
            .order(-1)
            .grid_cols(4)
            .grid_rows(3)
            .col_span(2)
            .row_start(1)
            .row_end(3)
            .grid_flow_dense()
            .auto_cols_fr()
            .auto_rows_px(48)
            .justify_evenly()
            .justify_items_center()
            .justify_self_end()
            .content_between()
            .items_stretch()
            .self_center()
            .place_items_center()
            .place_self_stretch();
        assert_eq!(COMPILE_TIME_M6, typed_m6);

        let vp = IssViewport::dark(800.0);
        assert_eq!(vp.breakpoint(), Breakpoint::Md);
        let resolved = vp.resolve(COMPILE_TIME_M3);
        assert_eq!(resolved.width, Some(IssLength::Px(280.0)));
        assert_eq!(resolved.bg, Some(palette::ZINC_900));
        assert_eq!(resolved.hover.bg, Some(palette::ZINC_800));
        assert_eq!(
            tw_responsive(COMPILE_TIME_M3, 1024.0).width,
            Some(IssLength::Px(320.0))
        );
    }

    #[test]
    fn typed_and_short_preludes_pass_into_tw_ergonomically() {
        let typed_card: Element<'_, (), iced::Theme, iced::Renderer> = {
            use crate::typed::*;
            let s = style()
                .p(4)
                .bg(palette::ZINC_900)
                .rounded_t_2xl()
                .hover(|h| h.bg(palette::ZINC_800));
            iced::widget::text("Typed surface").tw(s)
        };
        let _short_box: Element<'_, (), iced::Theme, iced::Renderer> = {
            use crate::short::*;
            typed_card.tw(s()
                .p(2)
                .bg(hex(0x141416))
                .border_b()
                .border_color(palette::ZINC_800))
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
            Some(Background::Color(to_iced_color(IssColor::from_hex_u32(
                0x18181b
            ))))
        );
        assert_eq!(
            hovered.background,
            Some(Background::Color(to_iced_color(IssColor::from_hex_u32(
                0x27272a
            ))))
        );
        assert_eq!(
            pressed.background,
            Some(Background::Color(to_iced_color(IssColor::from_hex_u32(
                0x3f3f46
            ))))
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
        let btn: Element<'_, (), iced::Theme, iced::Renderer> = button_tw(
            label,
            tw!("px-4 py-2 bg-[#F5E027] hover:bg-yellow-300 text-[#141416] rounded-lg"),
        )
        .on_press(())
        .into();
        let inp: Element<'_, (), iced::Theme, iced::Renderer> =
            input_tw("Placeholder", "", tw!("w-full px-3 py-2 glass-input-dark")).into();
        let grid: Element<'_, (), iced::Theme, iced::Renderer> = grid_tw(
            [
                box_tw(Space::new(0, 0), tw!("w-full h-8 bg-zinc-800 rounded-lg")),
                box_tw(Space::new(0, 0), tw!("w-full h-8 bg-zinc-800 rounded-lg")),
            ],
            tw!("w-full grid-cols-2 gap-3"),
        );
        let overlay: Element<'_, (), iced::Theme, iced::Renderer> = stack_tw(
            [
                box_tw(Space::new(0, 0), tw!("size-12 bg-zinc-800 rounded-xl")),
                box_tw(
                    text_tw("3", tw!("text-xs font-bold text-white")),
                    tw!("absolute -top-1 -right-1 px-1.5 bg-rose-500 rounded-full z-10"),
                ),
            ],
            tw!("relative"),
        );
        let _tree: Element<'_, (), iced::Theme, iced::Renderer> = col_tw(
            [
                flex_tw([btn, overlay], tw!("w-full flex-row items-center justify-between gap-3")),
                grid,
                inp,
            ],
            tw!("w-full p-4 gap-3 bg-zinc-950 divide-y divide-zinc-800 overflow-y-auto"),
        );
        let _ext: Element<'_, (), iced::Theme, iced::Renderer> =
            iced::widget::text("Dynamic")
                .tw("p-2 m-2 bg-zinc-800 rounded-md ring-2 ring-amber-400");
    }
}
