//! Section 13 Interactivity runtime wiring (`#161..#180`, zero `unsafe`, full `wgpu` + `tiny-skia` support).
//!
//! Provides:
//! - Exact CSS `cursor-*` -> `iced::mouse::Interaction` mapping ([`cursor_to_iced_interaction`])
//! - CSS-spec-compliant `pointer-events-none` / nested `pointer-events-auto` event & hit-test
//!   suppression ([`PointerEventsGuard`], [`subtree_has_pointer_events_auto`])
//! - Scrollbar width/color/gutter styling helpers for Iced [`Scrollable`] ([`scrollable_config_from_style`], [`scroll_box_tw`])
//! - Styled form control helper ([`checkbox_tw`]) honoring `accent-color`, `color-scheme`, and `appearance-none`
//! - Pure CSS Scroll Snap target solver ([`snap_offset_for_items`])


use iced::advanced::widget::tree::Tree;
use iced::border::{Border, Radius};
use iced::font::Font;
use iced::widget::{
    checkbox, container, image as iced_widget_image, scrollable, text, Checkbox, Container,
    Scrollable,
};
use iced::{mouse, touch, Background, Color, Element, Event, Length, Padding, Point};

use iss_core::{
    AccentColor, Appearance, CaretColor, ColorScheme, Cursor, IssColor, IssStyle, LineHeight,
    NodeStateFlags, Overflow, PointerEvents, ScrollSnapAlign, ScrollSnapStrictness,
    ScrollbarGutter, ScrollbarWidth, StyleRef, TouchAction, WillChange,
    DEFAULT_BORDER_COLOR,
};

use crate::decorators::corners_to_radius;
use crate::iss_box::downcast_box_tree_state;
use crate::selector_ctx::IssNodeState;
use crate::{resolve_iced_font, to_iced_color, to_iced_line_height, IntoIss};

/// Maps all 37 Tailwind CSS v4 `cursor-*` variants onto exact `iced 0.14` [`mouse::Interaction`] variants.
#[inline]
pub fn cursor_to_iced_interaction(cursor: Cursor) -> mouse::Interaction {
    match cursor {
        Cursor::Auto => mouse::Interaction::None,
        Cursor::None => mouse::Interaction::Hidden,
        Cursor::Default => mouse::Interaction::Idle,
        Cursor::Pointer | Cursor::ContextMenu => mouse::Interaction::Pointer,
        Cursor::Wait => mouse::Interaction::Wait,
        Cursor::Progress => mouse::Interaction::Progress,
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
        "auto" => mouse::Interaction::None,
        "none" => mouse::Interaction::Hidden,
        "default" => mouse::Interaction::Idle,
        "pointer" | "context-menu" => mouse::Interaction::Pointer,
        "wait" => mouse::Interaction::Wait,
        "progress" => mouse::Interaction::Progress,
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

/// Fast-path check returning `true` only while an ancestor [`crate::IssBox`] has suppressed
/// pointer events via `pointer-events-none`.
#[inline]
pub(crate) fn is_pointer_events_suppressed() -> bool {
    crate::frame_context::FrameContext::with(|ctx| ctx.pe_suppressed.get())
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
        let (prev_suppressed, prev_cursor) = crate::frame_context::FrameContext::with(|ctx| {
            (ctx.pe_suppressed.get(), ctx.pe_saved_cursor.get())
        });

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

        crate::frame_context::FrameContext::with(|ctx| {
            ctx.pe_suppressed.set(next_suppressed);
            ctx.pe_saved_cursor.set(real_cursor);
        });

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
        let _ = crate::frame_context::FrameContext::try_with(|ctx| {
            ctx.pe_suppressed.set(self.prev_suppressed);
            ctx.pe_saved_cursor.set(self.prev_cursor);
        });
    }
}

// ============================================================================
// CSS `touch-action` (`#178`) Runtime Gesture Filter (Dual-Backend)
// ============================================================================

/// Out-of-line active finger tracking state (allocated ONLY on elements with non-default
/// `touch-action`, keeping zero heap cost for `touch-auto` / unset nodes).
#[derive(Debug, Clone)]
pub(crate) struct TouchTrackState {
    fingers: [(touch::Finger, Point); 4],
    count: u8,
}

impl Default for TouchTrackState {
    #[inline]
    fn default() -> Self {
        Self {
            fingers: [(touch::Finger(0), Point::ORIGIN); 4],
            count: 0,
        }
    }
}

impl TouchTrackState {
    #[inline]
    fn record_down(&mut self, id: touch::Finger, pos: Point) {
        for slot in &mut self.fingers[..self.count as usize] {
            if slot.0 == id {
                slot.1 = pos;
                return;
            }
        }
        if (self.count as usize) < self.fingers.len() {
            self.fingers[self.count as usize] = (id, pos);
            self.count += 1;
        }
    }

    #[inline]
    fn update_move(&mut self, id: touch::Finger, pos: Point) -> Option<Point> {
        for slot in &mut self.fingers[..self.count as usize] {
            if slot.0 == id {
                let prev = slot.1;
                slot.1 = pos;
                return Some(prev);
            }
        }
        None
    }

    #[inline]
    fn remove(&mut self, id: touch::Finger) {
        for i in 0..self.count as usize {
            if self.fingers[i].0 == id {
                let last = (self.count as usize) - 1;
                self.fingers[i] = self.fingers[last];
                self.count -= 1;
                return;
            }
        }
    }
}

/// Evaluates whether CSS `touch-action` permits a pan/scroll gesture with delta `(dx, dy)`.
///
/// Sign convention matches both Iced finger drag (`new_pos - prev_pos`) and `mouse::ScrollDelta`:
/// - `dx > 0`: pan-left (finger moves right / viewport scrolls left)
/// - `dx < 0`: pan-right (finger moves left / viewport scrolls right)
/// - `dy > 0`: pan-up (finger moves down / viewport scrolls up)
/// - `dy < 0`: pan-down (finger moves up / viewport scrolls down)
#[inline]
pub fn touch_action_allows_scroll(ta: TouchAction, dx: f32, dy: f32) -> bool {
    if ta.is_empty() || ta == TouchAction::AUTO || ta == TouchAction::MANIPULATION {
        return true;
    }
    if ta == TouchAction::NONE {
        return false;
    }
    let ax = dx.abs();
    let ay = dy.abs();
    if ax <= 1e-4 && ay <= 1e-4 {
        return true;
    }
    let pan_x_code = ta.0 & 0b000_0011;
    let pan_y_code = (ta.0 & 0b000_1100) >> 2;
    let allow_x = match pan_x_code {
        1 => true,          // pan-x
        2 => dx > 0.0,      // pan-left
        3 => dx < 0.0,      // pan-right
        _ => false,
    };
    let allow_y = match pan_y_code {
        1 => true,          // pan-y
        2 => dy > 0.0,      // pan-up
        3 => dy < 0.0,      // pan-down
        _ => false,
    };
    if ax >= ay {
        allow_x
    } else {
        allow_y
    }
}

/// Evaluates whether CSS `touch-action` permits a 2-finger pinch-zoom gesture.
#[inline]
pub fn touch_action_allows_pinch(ta: TouchAction) -> bool {
    if ta.is_empty() || ta == TouchAction::AUTO {
        return true;
    }
    if ta == TouchAction::NONE || ta == TouchAction::MANIPULATION {
        return false;
    }
    ta.has_pinch_zoom()
}

/// Applies CSS `touch-action` (`#178`) filtering to an incoming Iced [`Event`].
///
/// Returns `true` when the gesture is disallowed and must be captured/blocked from reaching
/// underlying scrollables or children; returns `false` when permitted.
pub(crate) fn filter_touch_action_event(
    ta: TouchAction,
    state: &mut Option<Box<TouchTrackState>>,
    event: &Event,
    is_over: bool,
) -> bool {
    if ta.is_empty() || ta == TouchAction::AUTO {
        return false;
    }
    match event {
        Event::Touch(touch::Event::FingerPressed { id, position }) => {
            if is_over {
                let ts = state.get_or_insert_with(|| Box::new(TouchTrackState::default()));
                ts.record_down(*id, *position);
                if ta == TouchAction::NONE {
                    return true;
                }
            }
            false
        }
        Event::Touch(
            touch::Event::FingerLifted { id, .. } | touch::Event::FingerLost { id, .. },
        ) => {
            if let Some(ts) = state.as_deref_mut() {
                ts.remove(*id);
            }
            false
        }
        Event::Touch(touch::Event::FingerMoved { id, position }) => {
            if ta == TouchAction::NONE && is_over {
                return true;
            }
            let Some(ts) = state.as_deref_mut() else {
                return false;
            };
            let Some(prev) = ts.update_move(*id, *position) else {
                return false;
            };
            if ts.count >= 2 {
                return !touch_action_allows_pinch(ta);
            }
            let dx = position.x - prev.x;
            let dy = position.y - prev.y;
            !touch_action_allows_scroll(ta, dx, dy)
        }
        Event::Mouse(mouse::Event::WheelScrolled { delta }) if is_over => {
            let (dx, dy) = match *delta {
                mouse::ScrollDelta::Lines { x, y } => (x, y),
                mouse::ScrollDelta::Pixels { x, y } => (x, y),
            };
            !touch_action_allows_scroll(ta, dx, dy)
        }
        _ => false,
    }
}

// ============================================================================
// CSS `will-change` (`#180`) Ambient GPU Texture Pin Scope (Dual-Backend Safe)
// ============================================================================

/// Returns the active `will-change` compositor surface pin key, if inside a promoted layer.
#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn current_will_change_pin_key() -> Option<u64> {
    crate::frame_context::FrameContext::with(|ctx| ctx.will_change_pin_key.get())
}

/// Zero-`unsafe` RAII guard scoping a `will-change` texture pool pin key during `draw()`.
pub(crate) struct WillChangePinGuard {
    prev: Option<u64>,
}

impl WillChangePinGuard {
    #[inline]
    pub(crate) fn enter(pin_key: Option<u64>) -> Self {
        let prev =
            crate::frame_context::FrameContext::with(|ctx| ctx.will_change_pin_key.replace(pin_key));
        Self { prev }
    }
}

impl Drop for WillChangePinGuard {
    #[inline]
    fn drop(&mut self) {
        let _ = crate::frame_context::FrameContext::try_with(|ctx| ctx.will_change_pin_key.set(self.prev));
    }
}

/// Returns `true` if any descendant [`crate::IssBox`] explicitly sets `pointer-events-auto`.
pub(crate) fn subtree_has_pointer_events_auto(tree: &Tree) -> bool {
    if let Some(st) = downcast_box_tree_state(tree)
        && st.meta.has_pointer_events_auto {
            return true;
        }
    for child in &tree.children {
        if subtree_has_pointer_events_auto(child) {
            return true;
        }
    }
    false
}

#[inline]
fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Computes WCAG 2.1 relative-luminance contrast foreground ink against `bg`:
/// returns dark charcoal `#101010` when `L > 0.36`, else `#ffffff`.
#[inline]
pub(crate) fn wcag_contrast_ink(bg: Color) -> Color {
    let l = 0.2126 * srgb_to_linear(bg.r)
        + 0.7152 * srgb_to_linear(bg.g)
        + 0.0722 * srgb_to_linear(bg.b);
    if l > 0.36 {
        to_iced_color(IssColor::hex(0x101010))
    } else {
        Color::WHITE
    }
}

/// Resolves effective dark color-scheme honoring own `scheme-*`, inherited ancestor `color-scheme`,
/// and active dark theme scope.
#[inline]
pub(crate) fn effective_dark_color_scheme(own: Option<ColorScheme>) -> bool {
    match own.or_else(crate::frame_context::current_inherited_color_scheme) {
        Some(ColorScheme::Dark | ColorScheme::OnlyDark) => true,
        Some(ColorScheme::Light | ColorScheme::OnlyLight) => false,
        _ => crate::selector_ctx::current_effective_dark(),
    }
}

/// Resolves `accent-*` (including `AccentColor::Inherit`, `AccentColor::Current`,
/// `AccentColor::Auto`, and `AccentColor::Custom`) with lexical ancestor inheritance.
pub(crate) fn resolve_accent_color_from_style(style: &StyleRef<'_>, default_accent: Color) -> Color {
    let themed;
    let style = if style.has_theme_tokens() && crate::theme_scope::has_active_iss_theme() {
        themed = crate::theme_scope::resolve_with_active_theme(&style.clone().into_owned());
        themed.as_style_ref()
    } else {
        style.clone()
    };
    let inherited_accent = crate::frame_context::current_inherited_accent_color().map(to_iced_color);
    let effective_default = inherited_accent.unwrap_or(default_accent);
    let text_fallback = style
        .text_color()
        .map(to_iced_color)
        .unwrap_or(effective_default);
    match style.accent_color() {
        Some(AccentColor::Color(c)) => to_iced_color(c),
        Some(AccentColor::Current) => text_fallback,
        Some(AccentColor::Auto) => default_accent,
        Some(AccentColor::Inherit) => effective_default,
        _ => style
            .accent_color_custom()
            .map(to_iced_color)
            .unwrap_or(effective_default),
    }
}

/// Resolves `caret-*` (including `CaretColor::Custom` via `caret_color_custom()`).
pub(crate) fn resolve_caret_color_from_style(
    style: &StyleRef<'_>,
    text_fallback: Color,
) -> Option<Color> {
    let themed;
    let style = if style.has_theme_tokens() && crate::theme_scope::has_active_iss_theme() {
        themed = crate::theme_scope::resolve_with_active_theme(&style.clone().into_owned());
        themed.as_style_ref()
    } else {
        style.clone()
    };
    match style.caret_color() {
        Some(CaretColor::Color(c)) => Some(to_iced_color(c)),
        Some(CaretColor::Current) => Some(text_fallback),
        _ => style.caret_color_custom().map(to_iced_color),
    }
}

/// Compact `Copy` scrollbar styling snapshot extracted from [`StyleRef`] for Iced [`Scrollable`].
#[derive(Debug, Clone, Copy)]
pub struct ScrollbarStyleSnapshot {
    pub width_mode: Option<ScrollbarWidth>,
    pub thumb_color: Option<Color>,
    pub track_color: Option<Color>,
    pub is_dark_scheme: bool,
    pub has_custom_styling: bool,
    pub gutter: Option<ScrollbarGutter>,
    pub corner_inset: f32,
    pub vertical_rail_inset: f32,
}

impl ScrollbarStyleSnapshot {
    /// Computes the vertical top/bottom rail inset (in px) for a slim overlay pill scrollbar
    /// so the vertical thumb never collides with rounded glass pane corners.
    #[inline]
    pub fn vertical_rail_inset_for_corner(
        corner_radius: f32,
        width_mode: Option<ScrollbarWidth>,
    ) -> f32 {
        if width_mode == Some(ScrollbarWidth::None) {
            return 0.0;
        }
        let is_thin = matches!(width_mode, Some(ScrollbarWidth::Thin) | None);
        let base = if is_thin { 4.0 } else { 2.0 };
        if corner_radius <= 0.5 {
            return base;
        }
        // At 2-3px horizontal margin inside a corner of radius `r`, chord clearance plus
        // subtle visual breathing room is cleanly approximated by `0.75 * r`, capped at 20px
        // so `rounded-full` containers still keep a usable vertical track.
        (corner_radius * 0.75).max(base).min(20.0)
    }

    /// Computes horizontal edge margin (in px) for a slim overlay scrollbar away from rounded corners.
    #[inline]
    pub fn horizontal_margin_for_corner(
        corner_radius: f32,
        width_mode: Option<ScrollbarWidth>,
    ) -> f32 {
        if width_mode == Some(ScrollbarWidth::None) {
            return 0.0;
        }
        if corner_radius >= 14.0 {
            3.0
        } else if corner_radius >= 8.0 {
            2.5
        } else {
            2.0
        }
    }

    /// Extracts scrollbar width/color/scheme styling from an ISS style.
    pub fn from_style(style: &StyleRef<'_>) -> Self {
        let width_mode = style.scrollbar_width();
        let gutter = style.scrollbar_gutter();
        let computed = style.compute_default();
        let (thumb_color, track_color, has_custom_color) = match computed.interaction.scrollbar_color
        {
            iss_core::values::ResolvedScrollbarColors::Auto => (None, None, false),
            iss_core::values::ResolvedScrollbarColors::Custom { thumb, track } => {
                (Some(to_iced_color(thumb)), Some(to_iced_color(track)), true)
            }
        };
        let is_dark_scheme = matches!(
            style.color_scheme(),
            Some(ColorScheme::Dark | ColorScheme::OnlyDark)
        );
        // Inset thin overlay scrollbars gently away from rounded shell corners.
        let max_corner = if style.has_border_radius() {
            let r = style.authored_border_radius().resolve_px_only();
            r.top_left()
                .max(r.top_right())
                .max(r.bottom_right())
                .max(r.bottom_left())
        } else {
            0.0
        };
        let corner_inset = Self::horizontal_margin_for_corner(max_corner, width_mode);
        let vertical_rail_inset = Self::vertical_rail_inset_for_corner(max_corner, width_mode);
        let has_custom_styling = width_mode.is_some()
            || thumb_color.is_some()
            || track_color.is_some()
            || has_custom_color
            || style.color_scheme().is_some();
        Self {
            width_mode,
            thumb_color,
            track_color,
            is_dark_scheme,
            has_custom_styling,
            gutter,
            corner_inset,
            vertical_rail_inset,
        }
    }

    /// Returns the vertical scrollbar pill width in px matching [`Self::scrollbar`].
    #[inline]
    pub(crate) fn bar_width_px(self) -> f32 {
        match self.width_mode {
            Some(ScrollbarWidth::None) => 0.0,
            Some(ScrollbarWidth::Auto)
                if self.thumb_color.is_some() || self.track_color.is_some() =>
            {
                6.0
            }
            _ => 4.0,
        }
    }

    /// Builds the Iced [`scrollable::Scrollbar`] rail dimensions matching `scrollbar-auto/thin/none`.
    ///
    /// Uses floating overlay positioning by default (zero layout gutter jump) and switches to
    /// embedded gutter reservation only when `scrollbar-gutter-stable` / `scrollbar-gutter-both`
    /// is explicitly requested.
    #[inline]
    pub fn scrollbar(self) -> scrollable::Scrollbar {
        let stable_gutter = matches!(
            self.gutter,
            Some(ScrollbarGutter::Stable | ScrollbarGutter::StableBothEdges)
        );
        let base = match self.width_mode {
            Some(ScrollbarWidth::None) => scrollable::Scrollbar::new()
                .width(0)
                .scroller_width(0)
                .margin(0),
            Some(ScrollbarWidth::Thin) => scrollable::Scrollbar::new()
                .width(4)
                .scroller_width(4)
                .margin(self.corner_inset),
            Some(ScrollbarWidth::Auto) if self.thumb_color.is_some() || self.track_color.is_some() => {
                scrollable::Scrollbar::new()
                    .width(6)
                    .scroller_width(6)
                    .margin(self.corner_inset)
            }
            _ => scrollable::Scrollbar::new()
                .width(4)
                .scroller_width(4)
                .margin(self.corner_inset),
        };
        if stable_gutter && self.width_mode != Some(ScrollbarWidth::None) {
            base.spacing(0.0)
        } else {
            base
        }
    }

    /// Computes Iced [`scrollable::Style`] honoring `scrollbar-width`, `scrollbar-thumb-*`,
    /// `scrollbar-track-*`, `scrollbar-color-[...]`, and live `dark:` / `color-scheme`.
    pub fn to_iced_style(self, status: scrollable::Status) -> scrollable::Style {
        let auto_scroll = scrollable::AutoScroll {
            background: Background::Color(Color::TRANSPARENT),
            border: Border::default(),
            shadow: iced::Shadow::default(),
            icon: Color::TRANSPARENT,
        };
        if self.width_mode == Some(ScrollbarWidth::None) {
            let empty_rail = scrollable::Rail {
                background: None,
                border: Border::default(),
                scroller: scrollable::Scroller {
                    background: Background::Color(Color::TRANSPARENT),
                    border: Border::default(),
                },
            };
            return scrollable::Style {
                container: container::Style::default(),
                vertical_rail: empty_rail,
                horizontal_rail: empty_rail,
                gap: None,
                auto_scroll,
            };
        }

        let dark = self.is_dark_scheme || crate::selector_ctx::current_effective_dark();
        let pill_radius = Radius::from(999.0);

        if !self.has_custom_styling {
            let scroller_color = match status {
                scrollable::Status::Active { .. } => Color::TRANSPARENT,
                scrollable::Status::Hovered { .. } => {
                    if dark {
                        Color::from_rgba8(255, 255, 255, 0.28)
                    } else {
                        Color::from_rgba8(20, 20, 26, 0.24)
                    }
                }
                scrollable::Status::Dragged { .. } => {
                    if dark {
                        Color::from_rgba8(255, 255, 255, 0.52)
                    } else {
                        Color::from_rgba8(20, 20, 26, 0.48)
                    }
                }
            };
            let rail = scrollable::Rail {
                background: None,
                border: Border::default(),
                scroller: scrollable::Scroller {
                    background: Background::Color(scroller_color),
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: pill_radius,
                    },
                },
            };
            return scrollable::Style {
                container: container::Style::default(),
                vertical_rail: rail,
                horizontal_rail: rail,
                gap: None,
                auto_scroll,
            };
        }

        let base_thumb = self.thumb_color.unwrap_or_else(|| {
            if dark {
                Color::from_rgba8(255, 255, 255, 0.12)
            } else {
                Color::from_rgba8(20, 20, 26, 0.12)
            }
        });
        let thumb = match status {
            scrollable::Status::Active { .. } => base_thumb,
            scrollable::Status::Hovered { .. } => {
                let next_a = if base_thumb.a < 0.30 {
                    (base_thumb.a * 2.4).clamp(base_thumb.a + 0.10, 0.55)
                } else {
                    (base_thumb.a * 1.15).min(1.0)
                };
                Color {
                    a: next_a,
                    ..base_thumb
                }
            }
            scrollable::Status::Dragged { .. } => {
                let next_a = if base_thumb.a < 0.30 {
                    (base_thumb.a * 3.5).clamp(base_thumb.a + 0.22, 0.78)
                } else {
                    (base_thumb.a * 1.3).min(1.0)
                };
                Color {
                    a: next_a,
                    ..base_thumb
                }
            }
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
                radius: pill_radius,
            },
            scroller: scrollable::Scroller {
                background: Background::Color(thumb),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: pill_radius,
                },
            },
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: track_bg,
            auto_scroll,
        }
    }
}

/// Evaluates [`scrollable::Style`] live at draw/status time against the active `IssTheme`,
/// `dark_scope`, selector state, and scroll status (`Active`, `Hovered`, `Dragged`).
pub(crate) fn eval_scrollable_style(
    owned: &iss_core::IssStyle,
    state: &IssNodeState,
    status: scrollable::Status,
) -> scrollable::Style {
    let mut self_f = state.flags();
    if !self_f.contains(NodeStateFlags::DISABLED) {
        self_f = self_f.union(NodeStateFlags::ENABLED);
    }
    match status {
        scrollable::Status::Active { .. } => {}
        scrollable::Status::Hovered { .. } => {
            self_f = self_f.union(NodeStateFlags::HOVER);
        }
        scrollable::Status::Dragged { .. } => {
            self_f = self_f
                .union(NodeStateFlags::HOVER)
                .union(NodeStateFlags::ACTIVE);
        }
    }
    let (ctx, desc_ops, direct_ops) =
        crate::selector_ctx::snapshot_current_selector_env_with_theme(
            self_f,
            state.attrs(),
            NodeStateFlags::NONE,
            &[],
            false,
            state.theme_scope_raw(),
        );
    let eff = crate::selector_ctx::resolve_cascaded_style(owned, &ctx, &desc_ops, &direct_ops);
    ScrollbarStyleSnapshot::from_style(&eff.as_style_ref()).to_iced_style(status)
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
            if best_dist <= crate::snap_scroll::proximity_range(snapport) {
                best_target
            } else {
                current_offset
            }
        }
    }
}

/// Shared checkbox styling helper used by both [`checkbox_tw`] and `Checkbox::tw(...)`.
pub(crate) fn apply_checkbox_style<'a, Message, Theme, Renderer>(
    cb: Checkbox<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: &IssNodeState,
) -> Checkbox<'a, Message, Theme, Renderer>
where
    Theme: checkbox::Catalog + 'a,
    Theme::Class<'a>: From<checkbox::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font> + 'a,
{
    let default_accent = to_iced_color(IssColor::hex(0x0ea5e9));
    let accent = resolve_accent_color_from_style(style, default_accent);
    let own_color_scheme = style.color_scheme();
    let is_appearance_none = style.appearance() == Some(Appearance::None);
    let explicit_unchecked_bg = style
        .bg()
        .or_else(|| style.bg_color_keyword().and_then(|_| style.text_color()))
        .map(to_iced_color);
    let explicit_border_color = style
        .border_color()
        .map(to_iced_color);
    let bw = if style.has_any_border_width_set() {
        style.uniform_border_width().unwrap_or(1.0)
    } else if is_appearance_none {
        0.0
    } else {
        1.0
    };
    let size = match style.effective_width() {
        Some(iss_core::IssLength::Px(px)) if px > 0.0 => px,
        _ => 16.0,
    };
    let radius_arr = if style.has_border_radius() {
        style.resolve_border_radius(size, size)
    } else if is_appearance_none {
        iss_core::ResolvedCorners::uniform(0.0)
    } else {
        iss_core::ResolvedCorners::uniform(2.0)
    };
    let base_opacity = style.opacity();
    let text_color = style.text_color().map(to_iced_color);
    let base_fca = style.forced_color_adjust();

    let eval_dyn_checkbox = move |owned: &iss_core::IssStyle,
                                  closure_state: &IssNodeState,
                                  status: checkbox::Status| {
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
        let (ctx, desc_ops, direct_ops) =
            crate::selector_ctx::snapshot_current_selector_env_with_theme(
                self_f,
                closure_state.attrs(),
                NodeStateFlags::NONE,
                &[],
                false,
                closure_state.theme_scope_raw(),
            );
        let eff = crate::selector_ctx::resolve_cascaded_style(owned, &ctx, &desc_ops, &direct_ops);
        let er = eff.as_style_ref();
        let eff_appearance_none = er.appearance() == Some(Appearance::None);
        let has_explicit_bw = er.has_any_border_width_set();
        let eff_bw = if has_explicit_bw {
            er.uniform_border_width().unwrap_or(bw)
        } else if checked || eff_appearance_none {
            0.0
        } else {
            bw
        };
        let mut eff_rad_arr = if er.has_border_radius() {
            er.resolve_border_radius(size, size)
        } else if eff_appearance_none {
            iss_core::ResolvedCorners::uniform(0.0)
        } else {
            radius_arr
        };
        if let Some(clamped) = crate::decorators::current_child_clamp_radius() {
            eff_rad_arr = eff_rad_arr.max_with(clamped);
        }
        let eff_rad = corners_to_radius(eff_rad_arr);
        if let Some(pal) =
            crate::selector_ctx::effective_forced_colors_palette(er.forced_color_adjust())
        {
            return checkbox::Style {
                background: Background::Color(if checked { pal.highlight } else { pal.canvas }),
                icon_color: if eff_appearance_none {
                    Color::TRANSPARENT
                } else {
                    pal.canvas
                },
                border: Border {
                    radius: eff_rad,
                    width: eff_bw.max(1.0),
                    color: if checked {
                        pal.highlight
                    } else {
                        pal.canvas_text
                    },
                },
                text_color: Some(pal.canvas_text),
            };
        }
        let eff_op = er.opacity();
        let scale_alpha = |mut c: Color| -> Color {
            if let Some(op) = eff_op {
                c.a = (c.a * op).clamp(0.0, 1.0);
            }
            c
        };
        let eff_dark = effective_dark_color_scheme(er.color_scheme());
        let dyn_unchecked_bg = if eff_appearance_none {
            Color::TRANSPARENT
        } else if eff_dark {
            to_iced_color(IssColor::hex(0x3b3b3b))
        } else {
            Color::WHITE
        };
        let dyn_default_border = if eff_dark {
            to_iced_color(IssColor::hex(0x858585))
        } else {
            to_iced_color(DEFAULT_BORDER_COLOR)
        };
        let eff_accent = resolve_accent_color_from_style(&er, default_accent);
        // Draw-time `light-dark()` / `currentColor/alpha` colors resolve against this element's
        // used `color-scheme` (own `scheme-*` or the inherited ancestor scheme).
        let own_scheme = er.color_scheme();
        let defer_current = er.resolved_text_color(None).map(to_iced_color).or(text_color);
        let defer = |prop: iss_core::schema::PropId| -> Option<Color> {
            crate::deferred_color::DeferredColor::from_style(&er, prop)
                .map(|d| d.resolve(defer_current.unwrap_or(Color::BLACK), own_scheme))
        };
        let eff_bg = defer(iss_core::schema::PropId::BackgroundColor)
            .or_else(|| er.resolved_bg(None).map(to_iced_color));
        let has_explicit_accent = matches!(
            er.accent_color(),
            Some(AccentColor::Color(_) | AccentColor::Current | AccentColor::Auto)
        ) || er.accent_color_custom().is_some();
        let bg = if checked {
            let base = if eff_appearance_none {
                eff_bg.unwrap_or(Color::TRANSPARENT)
            } else if has_explicit_accent {
                scale_alpha(eff_accent)
            } else {
                eff_bg.unwrap_or_else(|| scale_alpha(eff_accent))
            };
            if disabled && eff_op.is_none() {
                Color {
                    a: base.a * 0.5,
                    ..base
                }
            } else {
                base
            }
        } else {
            eff_bg.unwrap_or_else(|| scale_alpha(dyn_unchecked_bg))
        };
        let bcol = if checked && !eff_appearance_none && !has_explicit_bw {
            scale_alpha(eff_accent)
        } else if er.border_color().is_some() || has_explicit_bw {
            defer(iss_core::schema::PropId::BorderTopColor).unwrap_or_else(|| {
                to_iced_color(
                    er.resolved_border_color(None)
                        .unwrap_or(iss_core::DEFAULT_BORDER_COLOR),
                )
            })
        } else if eff_appearance_none {
            Color::TRANSPARENT
        } else {
            scale_alpha(if checked {
                eff_accent
            } else {
                dyn_default_border
            })
        };
        let eff_tc = defer(iss_core::schema::PropId::Color)
            .or_else(|| er.resolved_text_color(None).map(to_iced_color))
            .or_else(|| text_color.map(scale_alpha));
        let icon_color = if eff_appearance_none {
            Color::TRANSPARENT
        } else {
            scale_alpha(wcag_contrast_ink(bg))
        };
        checkbox::Style {
            background: Background::Color(bg),
            icon_color,
            border: Border {
                radius: eff_rad,
                width: eff_bw,
                color: bcol,
            },
            text_color: eff_tc,
        }
    };

    let mut styled = if style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || (style.features().contains(iss_core::FeatureFlags::HAS_LOGICAL_PROPS)
            && !style.rtl_flipped())
        || !state.is_empty()
    {
        let owned = style.clone().into_owned();
        let closure_state = state.clone();
        cb.size(size)
            .text_shaping(text::Shaping::Advanced)
            .style(move |_theme: &Theme, status| eval_dyn_checkbox(&owned, &closure_state, status))
    } else {
        let base_ctx = iss_core::SelectorEvalContext::new();
        let (base_vis, hover_vis, disabled_vis) = if style.has_state_variants() {
            (
                crate::widgets::ControlVisuals::eval_for_states(
                    style,
                    &base_ctx,
                    iss_core::NodeStateFlags::ENABLED,
                ),
                crate::widgets::ControlVisuals::eval_for_states(
                    style,
                    &base_ctx,
                    iss_core::NodeStateFlags::HOVER.union(iss_core::NodeStateFlags::ENABLED),
                ),
                crate::widgets::ControlVisuals::eval_for_states(
                    style,
                    &base_ctx,
                    iss_core::NodeStateFlags::DISABLED,
                ),
            )
        } else {
            let b = crate::widgets::ControlVisuals::from_style(style);
            (b, b, b)
        };
        let has_explicit_accent = matches!(
            style.accent_color(),
            Some(AccentColor::Color(_) | AccentColor::Current | AccentColor::Auto)
        ) || style.accent_color_custom().is_some();
        let owned = style.clone().into_owned();
        cb.size(size)
            .text_shaping(text::Shaping::Advanced)
            .style(move |_theme: &Theme, status| {
                if crate::selector_ctx::has_active_inherited_ops() {
                    return eval_dyn_checkbox(&owned, &IssNodeState::NONE, status);
                }
                let (checked, vis, disabled) = match status {
                    checkbox::Status::Active { is_checked } => (is_checked, &base_vis, false),
                    checkbox::Status::Hovered { is_checked } => (is_checked, &hover_vis, false),
                    checkbox::Status::Disabled { is_checked } => (is_checked, &disabled_vis, true),
                };
                let eff_bw = if vis.has_border_width {
                    vis.border_width
                } else if checked || is_appearance_none {
                    0.0
                } else {
                    bw
                };
                let mut eff_rad_arr = if vis.has_border_radius {
                    vis.border_radius
                } else {
                    radius_arr
                };
                if let Some(clamped) = crate::decorators::current_child_clamp_radius() {
                    eff_rad_arr = eff_rad_arr.max_with(clamped);
                }
                let eff_rad = corners_to_radius(eff_rad_arr);
                if let Some(pal) = crate::selector_ctx::effective_forced_colors_palette(base_fca) {
                    return checkbox::Style {
                        background: Background::Color(if checked {
                            pal.highlight
                        } else {
                            pal.canvas
                        }),
                        icon_color: if is_appearance_none {
                            Color::TRANSPARENT
                        } else {
                            pal.canvas
                        },
                        border: Border {
                            radius: eff_rad,
                            width: eff_bw.max(1.0),
                            color: if checked {
                                pal.highlight
                            } else {
                                pal.canvas_text
                            },
                        },
                        text_color: Some(pal.canvas_text),
                    };
                }
                let eff_op = vis.opacity.or(base_opacity);
                let scale_alpha = |mut c: Color| -> Color {
                    if let Some(op) = eff_op {
                        c.a = (c.a * op).clamp(0.0, 1.0);
                    }
                    c
                };
                let eff_dark = effective_dark_color_scheme(own_color_scheme);
                let unchecked_bg = explicit_unchecked_bg.unwrap_or_else(|| {
                    if is_appearance_none {
                        Color::TRANSPARENT
                    } else if eff_dark {
                        to_iced_color(IssColor::hex(0x3b3b3b))
                    } else {
                        Color::WHITE
                    }
                });
                let border_color = explicit_border_color.unwrap_or_else(|| {
                    if eff_dark {
                        to_iced_color(IssColor::hex(0x858585))
                    } else {
                        to_iced_color(DEFAULT_BORDER_COLOR)
                    }
                });
                let live_base_accent = if has_explicit_accent {
                    accent
                } else {
                    crate::frame_context::current_inherited_accent_color()
                        .map(to_iced_color)
                        .unwrap_or(default_accent)
                };
                let eff_accent = match vis.accent_color {
                    Some(AccentColor::Color(c)) => to_iced_color(c),
                    Some(AccentColor::Current) => vis
                        .text_color
                        .map(to_iced_color)
                        .or(text_color)
                        .unwrap_or(live_base_accent),
                    Some(AccentColor::Auto) => default_accent,
                    _ => live_base_accent,
                };
                let state_bg = vis.bg.map(to_iced_color);
                let bg = if checked {
                    let base = if is_appearance_none {
                        scale_alpha(state_bg.unwrap_or(Color::TRANSPARENT))
                    } else if has_explicit_accent {
                        scale_alpha(eff_accent)
                    } else {
                        scale_alpha(state_bg.unwrap_or(eff_accent))
                    };
                    if disabled && eff_op.is_none() {
                        Color {
                            a: base.a * 0.5,
                            ..base
                        }
                    } else {
                        base
                    }
                } else {
                    scale_alpha(state_bg.unwrap_or(unchecked_bg))
                };
                let bcol = if checked && !is_appearance_none && !vis.has_border_width {
                    scale_alpha(eff_accent)
                } else if is_appearance_none && vis.border_color.is_none() && !vis.has_border_width {
                    Color::TRANSPARENT
                } else {
                    scale_alpha(
                        vis.border_color
                            .map(to_iced_color)
                            .unwrap_or_else(|| {
                                if checked && !is_appearance_none {
                                    eff_accent
                                } else {
                                    border_color
                                }
                            }),
                    )
                };
                let eff_tc = vis
                    .text_color
                    .map(to_iced_color)
                    .or(text_color)
                    .map(scale_alpha);
                let icon_color = if is_appearance_none {
                    Color::TRANSPARENT
                } else {
                    scale_alpha(wcag_contrast_ink(bg))
                };
                checkbox::Style {
                    background: Background::Color(bg),
                    icon_color,
                    border: Border {
                        radius: eff_rad,
                        width: eff_bw,
                        color: bcol,
                    },
                    text_color: eff_tc,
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
    if matches!(
        style.white_space(),
        Some(iss_core::WhiteSpace::Nowrap | iss_core::WhiteSpace::Pre)
    ) {
        styled = styled.text_wrapping(text::Wrapping::None);
    }
    styled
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
    apply_checkbox_style(
        Checkbox::new(is_checked).label(label.into()),
        &style,
        &IssNodeState::NONE,
    )
}

/// Computes `(scroll_x, scroll_y, explicit_y)` scroll axes from `overflow-*` and `snap-*`.
#[inline]
pub(crate) fn scrollable_axes(style: &StyleRef<'_>) -> (bool, bool, bool) {
    let scroll_x = matches!(style.overflow_x(), Some(Overflow::Auto | Overflow::Scroll))
        || matches!(
            style.scroll_snap_type(),
            Some(iss_core::ScrollSnapType::X | iss_core::ScrollSnapType::Both)
        );
    let explicit_y = matches!(style.overflow_y(), Some(Overflow::Auto | Overflow::Scroll))
        || matches!(
            style.scroll_snap_type(),
            Some(iss_core::ScrollSnapType::Y | iss_core::ScrollSnapType::Both)
        );
    let scroll_y = explicit_y || !scroll_x;
    (scroll_x, scroll_y, explicit_y)
}

/// Applies scrollbar direction and live draw-time styling onto an Iced [`Scrollable`].
pub(crate) fn apply_scrollable_style<'a, Message, Theme, Renderer>(
    scroller: Scrollable<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    always_configure: bool,
) -> Scrollable<'a, Message, Theme, Renderer>
where
    Theme: scrollable::Catalog + 'a,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer + 'a,
{
    apply_scrollable_style_with_state(scroller, style, &IssNodeState::NONE, always_configure)
}

/// Captured vertical scrollbar rail style intercepted during [`crate::snap_scroll::IssSnapScrollable::draw`]
/// so ISS can paint a cleanly top/bottom rounded-corner-inset pill without altering native Iced
/// scroll physics, drag hit-testing, or direct [`eval_scrollable_style`] callers.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CapturedVerticalRail {
    pub(crate) rail: scrollable::Rail,
    pub(crate) bar_width: f32,
    pub(crate) bar_margin: f32,
    pub(crate) width_mode: Option<ScrollbarWidth>,
    pub(crate) is_disabled: bool,
}

pub(crate) struct VerticalRailInterceptGuard {
    _private: (),
}

impl VerticalRailInterceptGuard {
    #[inline]
    pub(crate) fn enter() -> Self {
        crate::frame_context::FrameContext::with(|ctx| {
            ctx.intercept_vertical_rail_stack.borrow_mut().push(None);
        });
        Self { _private: () }
    }

    #[inline]
    pub(crate) fn take(self) -> Option<CapturedVerticalRail> {
        let captured = crate::frame_context::FrameContext::with(|ctx| {
            ctx.intercept_vertical_rail_stack
                .borrow_mut()
                .pop()
                .flatten()
        });
        std::mem::forget(self);
        captured
    }
}

impl Drop for VerticalRailInterceptGuard {
    #[inline]
    fn drop(&mut self) {
        let _ = crate::frame_context::FrameContext::try_with(|ctx| {
            let _ = ctx.intercept_vertical_rail_stack.borrow_mut().pop();
        });
    }
}

#[inline]
fn maybe_intercept_vertical_rail(
    mut style: scrollable::Style,
    width_mode: Option<ScrollbarWidth>,
    bar_width: f32,
    bar_margin: f32,
    status: scrollable::Status,
) -> scrollable::Style {
    if width_mode == Some(ScrollbarWidth::None) || bar_width <= 0.0 {
        return style;
    }
    let is_disabled = match status {
        scrollable::Status::Active {
            is_vertical_scrollbar_disabled,
            ..
        }
        | scrollable::Status::Hovered {
            is_vertical_scrollbar_disabled,
            ..
        }
        | scrollable::Status::Dragged {
            is_vertical_scrollbar_disabled,
            ..
        } => is_vertical_scrollbar_disabled,
    };
    let intercepted = crate::frame_context::FrameContext::with(|ctx| {
        let mut stack = ctx.intercept_vertical_rail_stack.borrow_mut();
        if let Some(slot) = stack.last_mut() {
            *slot = Some(CapturedVerticalRail {
                rail: style.vertical_rail,
                bar_width,
                bar_margin,
                width_mode,
                is_disabled,
            });
            true
        } else {
            false
        }
    });
    if intercepted {
        style.vertical_rail = scrollable::Rail {
            background: None,
            border: Border::default(),
            scroller: scrollable::Scroller {
                background: Background::Color(Color::TRANSPARENT),
                border: Border::default(),
            },
        };
    }
    style
}

/// Applies scrollbar direction and live draw-time styling (honoring `dark:`, `IssTheme` tokens,
/// `scrollbar-color-[...]`, and `IssNodeState`) onto an Iced [`Scrollable`].
pub(crate) fn apply_scrollable_style_with_state<'a, Message, Theme, Renderer>(
    mut scroller: Scrollable<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: &IssNodeState,
    always_configure: bool,
) -> Scrollable<'a, Message, Theme, Renderer>
where
    Theme: scrollable::Catalog + 'a,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer + 'a,
{
    let (scroll_x, scroll_y, explicit_y) = scrollable_axes(style);
    let sb_snap = ScrollbarStyleSnapshot::from_style(style);
    let is_dynamic = !state.is_empty()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || style.has_selector_features()
        || style.has_state_variants();
    if always_configure || sb_snap.has_custom_styling || is_dynamic || scroll_x || explicit_y {
        let bar = sb_snap.scrollbar();
        let bar_width = sb_snap.bar_width_px();
        let bar_margin = sb_snap.corner_inset;
        let width_mode = sb_snap.width_mode;
        let dir = match (scroll_x, scroll_y) {
            (true, true) => scrollable::Direction::Both {
                vertical: bar,
                horizontal: bar,
            },
            (true, false) => scrollable::Direction::Horizontal(bar),
            _ => scrollable::Direction::Vertical(bar),
        };
        scroller = scroller.direction(dir);
        if is_dynamic {
            let owned = style.clone().into_owned();
            let closure_state = state.clone();
            scroller = scroller.style(move |_theme: &Theme, status| {
                let st = eval_scrollable_style(&owned, &closure_state, status);
                maybe_intercept_vertical_rail(st, width_mode, bar_width, bar_margin, status)
            });
        } else if let Some(compiled) = style.as_static() {
            scroller = scroller.style(move |_theme: &Theme, status| {
                let st = if crate::selector_ctx::has_active_inherited_ops() {
                    let owned = IssStyle::Static(compiled);
                    eval_scrollable_style(&owned, &IssNodeState::NONE, status)
                } else {
                    sb_snap.to_iced_style(status)
                };
                maybe_intercept_vertical_rail(st, width_mode, bar_width, bar_margin, status)
            });
        } else {
            let owned = style.clone().into_owned();
            scroller = scroller.style(move |_theme: &Theme, status| {
                let st = if crate::selector_ctx::has_active_inherited_ops() {
                    eval_scrollable_style(&owned, &IssNodeState::NONE, status)
                } else {
                    sb_snap.to_iced_style(status)
                };
                maybe_intercept_vertical_rail(st, width_mode, bar_width, bar_margin, status)
            });
        }
    }
    scroller
}

/// Builds an outer container style for a scrollable host with overflow stripped so the inner
/// [`Scrollable`] owns scrolling.
pub(crate) fn strip_scroll_overflow_for_outer(
    style: &StyleRef<'_>,
    strip_padding: bool,
) -> IssStyle {
    use iss_core::schema::{PropBitSet, PropId};
    let mut remove = PropBitSet::EMPTY;
    if strip_padding {
        remove.insert(PropId::PaddingTop);
        remove.insert(PropId::PaddingRight);
        remove.insert(PropId::PaddingBottom);
        remove.insert(PropId::PaddingLeft);
    }
    remove.insert(PropId::OverflowX);
    remove.insert(PropId::OverflowY);
    remove.insert(PropId::ScrollSnapType);
    remove.insert(PropId::ScrollSnapStrictness);
    remove.insert(PropId::ScrollBehavior);
    remove.insert(PropId::TouchAction);
    style.as_spec().without_props(remove).overflow_hidden()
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
    scroll_box_tw_with(
        content,
        classes,
        None,
        None::<fn(scrollable::Viewport) -> Message>,
    )
}

/// Like [`scroll_box_tw`], with optional [`iced::widget::Id`] (enabling programmatic
/// `scrollable::scroll_to` / `scrollable::snap_to`) and `on_scroll` viewport observer callback.
pub fn scroll_box_tw_with<'a, 's, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
    id: Option<iced::widget::Id>,
    on_scroll: Option<impl Fn(scrollable::Viewport) -> Message + 'a>,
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
    let (scroll_x, scroll_y, _) = scrollable_axes(&style);

    let sp = style.scroll_padding();
    let sp_px = |l: Option<iss_core::IssLength>| match l {
        Some(iss_core::IssLength::Px(px)) => px,
        _ => 0.0,
    };
    let (g_l, g_r) = scrollbar_gutter_insets(&style);
    let [pt, pr, pb, pl] = style.resolved_padding();
    let inner_pad = Padding {
        top: pt + sp_px(sp.top),
        right: pr + sp_px(sp.right) + g_r,
        bottom: pb + sp_px(sp.bottom),
        left: pl + sp_px(sp.left) + g_l,
    };

    let inner = Container::new(content)
        .padding(inner_pad)
        .width(if scroll_x { Length::Shrink } else { Length::Fill })
        .height(if scroll_y { Length::Shrink } else { Length::Fill });

    let mut scroller = apply_scrollable_style(Scrollable::new(inner), &style, true)
        .width(Length::Fill)
        .height(Length::Fill);
    if let Some(id) = id {
        scroller = scroller.id(id);
    }
    if let Some(on_scroll) = on_scroll {
        scroller = scroller.on_scroll(on_scroll);
    }
    let scroller_elem: Element<'a, Message, Theme, Renderer> =
        crate::snap_scroll::IssSnapScrollable::new(
            scroller.into(),
            crate::snap_scroll::SnapScrollConfig::from_style(&style),
        )
        .into();

    let outer = strip_scroll_overflow_for_outer(&style, true);
    crate::box_tw(scroller_elem, outer)
}

/// Fluent builder for an ISS-styled scrollable container supporting `.id(...)` and `.on_scroll(...)`.
pub struct IssScrollBox<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    style: IssStyle,
    id: Option<iced::widget::Id>,
    on_scroll: Option<Box<dyn Fn(scrollable::Viewport) -> Message + 'a>>,
}

impl<'a, Message, Theme, Renderer> IssScrollBox<'a, Message, Theme, Renderer> {
    /// Creates a new fluent scrollable builder styled with `classes`.
    pub fn new<'s>(
        content: impl Into<Element<'a, Message, Theme, Renderer>>,
        classes: impl IntoIss<'s>,
    ) -> Self {
        Self {
            content: content.into(),
            style: classes.into_iss().into_owned(),
            id: None,
            on_scroll: None,
        }
    }

    /// Sets the inner Iced [`Scrollable`] widget [`iced::widget::Id`] for programmatic scrolling.
    pub fn id(mut self, id: impl Into<iced::widget::Id>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Registers a viewport scroll observer callback on the inner Iced [`Scrollable`].
    pub fn on_scroll(mut self, f: impl Fn(scrollable::Viewport) -> Message + 'a) -> Self {
        self.on_scroll = Some(Box::new(f));
        self
    }
}

impl<'a, Message, Theme, Renderer> From<IssScrollBox<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = iced::font::Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn from(builder: IssScrollBox<'a, Message, Theme, Renderer>) -> Self {
        scroll_box_tw_with(builder.content, builder.style, builder.id, builder.on_scroll)
    }
}

/// Resolves effective `will-change` layer promotion hint.
#[inline]
pub(crate) fn resolve_effective_will_change(style: &StyleRef<'_>) -> Option<WillChange> {
    style.will_change()
}

/// Resolves the effective caret highlight color for `input_tw` (`caret-*`, including `caret-[...]`).
#[inline]
pub(crate) fn resolve_caret_selection_tint(style: &StyleRef<'_>) -> Color {
    let text_fallback = style
        .text_color()
        .map(to_iced_color)
        .unwrap_or_else(|| Color::from_rgba(0.23, 0.51, 0.96, 1.0));
    match resolve_caret_color_from_style(style, text_fallback) {
        Some(mut col) => {
            col.a = (col.a * 0.35).clamp(0.15, 0.65);
            col
        }
        None => Color::from_rgba(0.23, 0.51, 0.96, 0.35),
    }
}
