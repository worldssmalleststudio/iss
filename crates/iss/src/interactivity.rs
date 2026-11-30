//! Section 13 Interactivity runtime wiring (`#161..#180`, zero `unsafe`, full `wgpu` + `tiny-skia` support).
//!
//! Provides:
//! - Exact CSS `cursor-*` -> `iced::mouse::Interaction` mapping ([`cursor_to_iced_interaction`])
//! - CSS-spec-compliant `pointer-events-none` / nested `pointer-events-auto` event & hit-test
//!   suppression ([`PointerEventsGuard`], [`subtree_has_pointer_events_auto`])
//! - Scrollbar width/color/gutter styling helpers for Iced [`Scrollable`] ([`scrollable_config_from_style`], [`scroll_box_tw`])
//! - Styled form control helper ([`checkbox_tw`]) honoring `accent-color`, `color-scheme`, and `appearance-none`
//! - Pure CSS Scroll Snap target solver ([`snap_offset_for_items`])

use std::cell::Cell;

use iced::advanced::widget::tree::{self, Tree};
use iced::border::{Border, Radius};
use iced::font::Font;
use iced::widget::{
    checkbox, container, image as iced_widget_image, scrollable, Checkbox, Container, Scrollable,
};
use iced::{mouse, Background, Color, Element, Length, Padding};

use iss_core::{
    AccentColor, Appearance, ColorScheme, Cursor, IssColor, Overflow, PointerEvents,
    ScrollSnapAlign, ScrollSnapStrictness, ScrollbarColorPart, ScrollbarGutter, ScrollbarWidth,
    StyleRef, DEFAULT_BORDER_COLOR,
};

use crate::decorators::corners_to_radius;
use crate::iss_box::IssItemMeta;
use crate::{resolve_iced_font, to_iced_color, to_iced_line_height, IntoIss};

/// Maps all 37 Tailwind CSS v4 `cursor-*` variants onto exact `iced 0.13` [`mouse::Interaction`] variants.
#[inline]
pub fn cursor_to_iced_interaction(cursor: Cursor) -> mouse::Interaction {
    match cursor {
        Cursor::Auto | Cursor::None => mouse::Interaction::None,
        Cursor::Default => mouse::Interaction::Idle,
        Cursor::Pointer | Cursor::ContextMenu => mouse::Interaction::Pointer,
        Cursor::Wait | Cursor::Progress => mouse::Interaction::Working,
        Cursor::Text | Cursor::VerticalText => mouse::Interaction::Text,
        Cursor::Move | Cursor::AllScroll => mouse::Interaction::Move,
        Cursor::Help => mouse::Interaction::Help,
        Cursor::NotAllowed | Cursor::NoDrop => mouse::Interaction::NotAllowed,
        Cursor::Cell => mouse::Interaction::Cell,
        Cursor::Crosshair => mouse::Interaction::Crosshair,
        Cursor::Alias | Cursor::Copy => mouse::Interaction::Copy,
        Cursor::Grab => mouse::Interaction::Grab,
        Cursor::Grabbing => mouse::Interaction::Grabbing,
        Cursor::ColResize | Cursor::EResize | Cursor::WResize | Cursor::EwResize => {
            mouse::Interaction::ResizingHorizontally
        }
        Cursor::RowResize | Cursor::NResize | Cursor::SResize | Cursor::NsResize => {
            mouse::Interaction::ResizingVertically
        }
        Cursor::NeResize | Cursor::SwResize | Cursor::NeswResize => {
            mouse::Interaction::ResizingDiagonallyUp
        }
        Cursor::NwResize | Cursor::SeResize | Cursor::NwseResize => {
            mouse::Interaction::ResizingDiagonallyDown
        }
        Cursor::ZoomIn => mouse::Interaction::ZoomIn,
        Cursor::ZoomOut => mouse::Interaction::ZoomOut,
        Cursor::Custom => mouse::Interaction::Pointer,
    }
}

/// Maps `cursor-*` including arbitrary `cursor-[url(...),_grab]` fallback keywords onto [`mouse::Interaction`].
pub fn cursor_with_custom_to_iced_interaction(
    cursor: Cursor,
    custom: Option<&str>,
) -> mouse::Interaction {
    if cursor != Cursor::Custom {
        return cursor_to_iced_interaction(cursor);
    }
    let Some(raw) = custom else {
        return mouse::Interaction::Pointer;
    };
    let fallback = raw.rsplit(',').next().map(str::trim).unwrap_or("");
    match fallback {
        "auto" | "none" => mouse::Interaction::None,
        "default" => mouse::Interaction::Idle,
        "pointer" | "context-menu" => mouse::Interaction::Pointer,
        "wait" | "progress" => mouse::Interaction::Working,
        "text" | "vertical-text" => mouse::Interaction::Text,
        "move" | "all-scroll" => mouse::Interaction::Move,
        "help" => mouse::Interaction::Help,
        "not-allowed" | "no-drop" => mouse::Interaction::NotAllowed,
        "cell" => mouse::Interaction::Cell,
        "crosshair" => mouse::Interaction::Crosshair,
        "alias" | "copy" => mouse::Interaction::Copy,
        "grab" => mouse::Interaction::Grab,
        "grabbing" => mouse::Interaction::Grabbing,
        "col-resize" | "e-resize" | "w-resize" | "ew-resize" => {
            mouse::Interaction::ResizingHorizontally
        }
        "row-resize" | "n-resize" | "s-resize" | "ns-resize" => {
            mouse::Interaction::ResizingVertically
        }
        "ne-resize" | "sw-resize" | "nesw-resize" => mouse::Interaction::ResizingDiagonallyUp,
        "nw-resize" | "se-resize" | "nwse-resize" => mouse::Interaction::ResizingDiagonallyDown,
        "zoom-in" => mouse::Interaction::ZoomIn,
        "zoom-out" => mouse::Interaction::ZoomOut,
        _ => mouse::Interaction::Pointer,
    }
}

thread_local! {
    static PE_SUPPRESSED: Cell<bool> = const { Cell::new(false) };
    static PE_SAVED_CURSOR: Cell<mouse::Cursor> = const { Cell::new(mouse::Cursor::Unavailable) };
}

/// Fast-path check returning `true` only while an ancestor [`crate::IssBox`] has suppressed
/// pointer events via `pointer-events-none`.
#[inline]
pub(crate) fn is_pointer_events_suppressed() -> bool {
    PE_SUPPRESSED.with(Cell::get)
}

/// Zero-`unsafe` RAII guard propagating CSS `pointer-events: none` inheritance while preserving
/// the real pointer cursor so nested `pointer-events: auto` descendants opt back in cleanly.
pub(crate) struct PointerEventsGuard {
    prev_suppressed: bool,
    prev_cursor: mouse::Cursor,
}

impl PointerEventsGuard {
    /// Enters a `pointer-events` scope, returning `(guard, effective_suppressed, effective_cursor)`.
    #[inline]
    pub(crate) fn enter(
        local: Option<PointerEvents>,
        incoming_cursor: mouse::Cursor,
    ) -> (Self, bool, mouse::Cursor) {
        let prev_suppressed = PE_SUPPRESSED.with(Cell::get);
        let prev_cursor = PE_SAVED_CURSOR.with(Cell::get);

        // Preserve the outermost available cursor so nested `pointer-events-auto` restores it.
        let real_cursor = if matches!(incoming_cursor, mouse::Cursor::Available(_)) {
            incoming_cursor
        } else {
            prev_cursor
        };

        let next_suppressed = match local {
            Some(PointerEvents::None) => true,
            Some(PointerEvents::Auto) => false,
            None => prev_suppressed,
        };

        PE_SUPPRESSED.with(|c| c.set(next_suppressed));
        PE_SAVED_CURSOR.with(|c| c.set(real_cursor));

        let effective_cursor = if next_suppressed {
            mouse::Cursor::Unavailable
        } else {
            real_cursor
        };

        (
            Self {
                prev_suppressed,
                prev_cursor,
            },
            next_suppressed,
            effective_cursor,
        )
    }
}

impl Drop for PointerEventsGuard {
    #[inline]
    fn drop(&mut self) {
        PE_SUPPRESSED.with(|c| c.set(self.prev_suppressed));
        PE_SAVED_CURSOR.with(|c| c.set(self.prev_cursor));
    }
}

/// Returns `true` if any descendant [`crate::IssBox`] explicitly sets `pointer-events-auto`.
pub(crate) fn subtree_has_pointer_events_auto(tree: &Tree) -> bool {
    if tree.tag == tree::Tag::of::<IssItemMeta>() {
        let meta = tree.state.downcast_ref::<IssItemMeta>();
        if meta.has_pointer_events_auto {
            return true;
        }
    }
    for child in &tree.children {
        if subtree_has_pointer_events_auto(child) {
            return true;
        }
    }
    false
}

/// Compact `Copy` scrollbar styling snapshot extracted from [`StyleRef`] for Iced [`Scrollable`].
#[derive(Debug, Clone, Copy)]
pub struct ScrollbarStyleSnapshot {
    pub width_mode: Option<ScrollbarWidth>,
    pub thumb_color: Option<Color>,
    pub track_color: Option<Color>,
    pub is_dark_scheme: bool,
    pub has_custom_styling: bool,
}

impl ScrollbarStyleSnapshot {
    /// Extracts scrollbar width/color/scheme styling from an ISS style.
    pub fn from_style(style: &StyleRef<'_>) -> Self {
        let width_mode = style.scrollbar_width();
        let text_fallback = style
            .text_color()
            .map(to_iced_color)
            .unwrap_or_else(|| Color::from_rgba8(161, 161, 170, 0.75));
        let thumb_color = match style.scrollbar_thumb() {
            Some(ScrollbarColorPart::Color(c)) => Some(to_iced_color(c)),
            Some(ScrollbarColorPart::Current) => Some(text_fallback),
            _ => None,
        };
        let track_color = match style.scrollbar_track() {
            Some(ScrollbarColorPart::Color(c)) => Some(to_iced_color(c)),
            Some(ScrollbarColorPart::Current) => Some(text_fallback),
            _ => None,
        };
        let is_dark_scheme = matches!(
            style.color_scheme(),
            Some(ColorScheme::Dark | ColorScheme::OnlyDark)
        );
        let has_custom_styling = width_mode.is_some()
            || thumb_color.is_some()
            || track_color.is_some()
            || style.color_scheme().is_some();
        Self {
            width_mode,
            thumb_color,
            track_color,
            is_dark_scheme,
            has_custom_styling,
        }
    }

    /// Builds the Iced [`scrollable::Scrollbar`] rail dimensions matching `scrollbar-auto/thin/none`.
    #[inline]
    pub fn scrollbar(self) -> scrollable::Scrollbar {
        match self.width_mode {
            Some(ScrollbarWidth::None) => scrollable::Scrollbar::new()
                .width(0)
                .scroller_width(0)
                .margin(0),
            Some(ScrollbarWidth::Thin) => scrollable::Scrollbar::new()
                .width(6)
                .scroller_width(6)
                .margin(1),
            Some(ScrollbarWidth::Auto) if self.thumb_color.is_some() || self.track_color.is_some() => {
                scrollable::Scrollbar::new()
                    .width(8)
                    .scroller_width(8)
                    .margin(1)
            }
            _ => scrollable::Scrollbar::new()
                .width(4)
                .scroller_width(4)
                .margin(2),
        }
    }

    /// Computes Iced [`scrollable::Style`] honoring `scrollbar-width`, `scrollbar-thumb-*`,
    /// `scrollbar-track-*`, and `color-scheme`.
    pub fn to_iced_style(self, status: scrollable::Status) -> scrollable::Style {
        if self.width_mode == Some(ScrollbarWidth::None) {
            let empty_rail = scrollable::Rail {
                background: None,
                border: Border::default(),
                scroller: scrollable::Scroller {
                    color: Color::TRANSPARENT,
                    border: Border::default(),
                },
            };
            return scrollable::Style {
                container: container::Style::default(),
                vertical_rail: empty_rail,
                horizontal_rail: empty_rail,
                gap: None,
            };
        }

        if !self.has_custom_styling {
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
            return scrollable::Style {
                container: container::Style::default(),
                vertical_rail: rail,
                horizontal_rail: rail,
                gap: None,
            };
        }

        let base_thumb = self.thumb_color.unwrap_or_else(|| {
            if self.is_dark_scheme {
                Color::from_rgba8(113, 113, 122, 0.85)
            } else {
                Color::from_rgba8(161, 161, 170, 0.75)
            }
        });
        let thumb = match status {
            scrollable::Status::Active => base_thumb,
            scrollable::Status::Hovered { .. } => Color {
                a: (base_thumb.a * 1.1).min(1.0),
                ..base_thumb
            },
            scrollable::Status::Dragged { .. } => Color {
                a: (base_thumb.a * 1.25).min(1.0),
                ..base_thumb
            },
        };
        let track_bg = self
            .track_color
            .filter(|c| c.a > 0.001)
            .map(Background::Color);
        let rail = scrollable::Rail {
            background: track_bg,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: Radius::from(3.0),
            },
            scroller: scrollable::Scroller {
                color: thumb,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: Radius::from(3.0),
                },
            },
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: track_bg,
        }
    }
}

/// Computes reserved `(left, right)` scrollbar gutter width in pixels for `scrollbar-gutter-*`.
#[inline]
pub fn scrollbar_gutter_insets(style: &StyleRef<'_>) -> (f32, f32) {
    let gutter = match style.scrollbar_gutter() {
        Some(g) => g,
        None => return (0.0, 0.0),
    };
    if style.scrollbar_width() == Some(ScrollbarWidth::None) {
        return (0.0, 0.0);
    }
    let w = match style.scrollbar_width() {
        Some(ScrollbarWidth::Thin) => 8.0,
        _ => 12.0,
    };
    match gutter {
        ScrollbarGutter::Auto => (0.0, 0.0),
        ScrollbarGutter::Stable => (0.0, w),
        ScrollbarGutter::StableBothEdges => (w, w),
    }
}

/// Computes the CSS Scroll Snap target scroll offset for a list of `(item_start, item_size)` spans
/// along the scroll axis, honoring `scroll-snap-align`, `scroll-padding`, and `scroll-snap-type` strictness.
pub fn snap_offset_for_items(
    current_offset: f32,
    items: &[(f32, f32)],
    viewport_extent: f32,
    align: ScrollSnapAlign,
    scroll_pad_start: f32,
    scroll_pad_end: f32,
    strictness: ScrollSnapStrictness,
) -> f32 {
    if items.is_empty() || align == ScrollSnapAlign::None {
        return current_offset;
    }
    let snapport = (viewport_extent - scroll_pad_start - scroll_pad_end).max(0.0);
    let mut best_target = current_offset;
    let mut best_dist = f32::INFINITY;

    for &(start, size) in items {
        let target = match align {
            ScrollSnapAlign::Start => (start - scroll_pad_start).max(0.0),
            ScrollSnapAlign::End => (start + size - (viewport_extent - scroll_pad_end)).max(0.0),
            ScrollSnapAlign::Center => {
                (start + size * 0.5 - (scroll_pad_start + snapport * 0.5)).max(0.0)
            }
            ScrollSnapAlign::None => continue,
        };
        let dist = (target - current_offset).abs();
        if dist < best_dist {
            best_dist = dist;
            best_target = target;
        }
    }

    match strictness {
        ScrollSnapStrictness::Mandatory => best_target,
        ScrollSnapStrictness::Proximity => {
            if best_dist <= viewport_extent * 0.3 {
                best_target
            } else {
                current_offset
            }
        }
    }
}

/// Creates a Tailwind-styled Iced [`Checkbox`] applying `accent-*`, `color-scheme` (`scheme-dark`/`light`),
/// `appearance-none`, `text-*`, `rounded-*`, `border-*`, and `hover:*`/`disabled:*` states.
pub fn checkbox_tw<'a, 's, Message, Theme, Renderer>(
    label: impl Into<String>,
    is_checked: bool,
    classes: impl IntoIss<'s>,
) -> Checkbox<'a, Message, Theme, Renderer>
where
    Theme: checkbox::Catalog + 'a,
    Theme::Class<'a>: From<checkbox::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font> + 'a,
{
    let style = classes.into_iss();
    let accent = match style.accent_color() {
        Some(AccentColor::Color(c)) => to_iced_color(c),
        Some(AccentColor::Current) => style
            .text_color()
            .map(to_iced_color)
            .unwrap_or_else(|| to_iced_color(IssColor::hex(0x0ea5e9))),
        _ => to_iced_color(IssColor::hex(0x0ea5e9)),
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
    let border_color = style
        .border_color()
        .map(to_iced_color)
        .unwrap_or_else(|| {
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
        Some(iss_core::IssLength::Px(px)) if px > 0.0 => px,
        _ => 16.0,
    };

    let mut cb = Checkbox::new(label, is_checked)
        .size(size)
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
        });

    if let Some(sz) = style.font_size() {
        cb = cb.text_size(sz);
    }
    if let Some(lh) = style.resolved_line_height() {
        cb = cb.text_line_height(to_iced_line_height(lh));
    }
    if let Some(font) = resolve_iced_font(&style) {
        cb = cb.font(font);
    }
    if let Some(gap) = style.gap_x() {
        cb = cb.spacing(gap);
    }
    cb
}

/// Creates a Tailwind-styled scrollable box honoring `overflow-*`, `scrollbar-auto/thin/none`,
/// `scrollbar-thumb-*`, `scrollbar-track-*`, `scrollbar-gutter-*`, `scroll-p-*`, and `snap-*`.
pub fn scroll_box_tw<'a, 's, Message, Theme, Renderer>(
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
    let scroll_x = matches!(style.overflow_x(), Some(Overflow::Auto | Overflow::Scroll))
        || matches!(
            style.scroll_snap_type(),
            Some(iss_core::ScrollSnapType::X | iss_core::ScrollSnapType::Both)
        );
    let scroll_y = matches!(style.overflow_y(), Some(Overflow::Auto | Overflow::Scroll))
        || matches!(
            style.scroll_snap_type(),
            Some(iss_core::ScrollSnapType::Y | iss_core::ScrollSnapType::Both)
        )
        || !scroll_x;

    let sb_snap = ScrollbarStyleSnapshot::from_style(&style);
    let bar = sb_snap.scrollbar();
    let dir = match (scroll_x, scroll_y) {
        (true, true) => scrollable::Direction::Both {
            vertical: bar,
            horizontal: bar,
        },
        (true, false) => scrollable::Direction::Horizontal(bar),
        _ => scrollable::Direction::Vertical(bar),
    };

    let [sp_t, sp_r, sp_b, sp_l] = style.scroll_padding();
    let (g_l, g_r) = scrollbar_gutter_insets(&style);
    let [pt, pr, pb, pl] = style.resolved_padding();
    let inner_pad = Padding {
        top: pt + sp_t.unwrap_or(0.0),
        right: pr + sp_r.unwrap_or(0.0) + g_r,
        bottom: pb + sp_b.unwrap_or(0.0),
        left: pl + sp_l.unwrap_or(0.0) + g_l,
    };

    let inner = Container::new(content)
        .padding(inner_pad)
        .width(if scroll_x { Length::Shrink } else { Length::Fill })
        .height(if scroll_y { Length::Shrink } else { Length::Fill });

    let scroller: Element<'a, Message, Theme, Renderer> = Scrollable::new(inner)
        .direction(dir)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_theme: &Theme, status| sb_snap.to_iced_style(status))
        .into();

    // Strip padding & overflow from outer box wrapper so the inner Scrollable owns scrolling.
    let mut outer = style.into_owned();
    outer.hot.pad = [iss_core::OptF32::NONE; 4];
    outer.hot.flags.set_overflow_x(Some(Overflow::Hidden));
    outer.hot.flags.set_overflow_y(Some(Overflow::Hidden));
    outer.recompute_features();
    crate::box_tw(scroller, outer)
}

/// Resolves the effective caret highlight color for `input_tw` (`caret-*`).
#[inline]
pub(crate) fn resolve_caret_selection_tint(style: &StyleRef<'_>) -> Color {
    match style.caret_color() {
        Some(iss_core::CaretColor::Color(c)) => {
            let mut col = to_iced_color(c);
            col.a = (col.a * 0.35).clamp(0.15, 0.65);
            col
        }
        _ => Color::from_rgba(0.23, 0.51, 0.96, 0.35),
    }
}
