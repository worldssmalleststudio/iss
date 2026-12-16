//! Draw-time deferred colors.
//!
//! Some authored colors cannot be resolved when a widget is built because they depend on
//! inherited state that only exists while the widget tree is laid out and drawn:
//!
//! - `currentColor` with an opacity modifier (`bg-current/25`, `border-current/40`), which
//!   Tailwind CSS v4 lowers to `color-mix(in oklab, currentcolor 25%, transparent)` and which
//!   resolves against the element's inherited `color`;
//! - CSS Color 5 `light-dark(<light>, <dark>)`, which resolves against the element's used
//!   `color-scheme` (its own `scheme-*` or the ancestor scheme propagated through
//!   [`crate::frame_context::ControlCtxGuard`]).
//!
//! Widgets keep a [`DeferredColor`] next to their static colors and resolve it while drawing.

use iced::Color;
use iss_core::schema::PropId;
use iss_core::{ColorScheme, StyleRef};

use crate::to_iced_color;

/// A color resolved at draw time against the inherited text color or used color-scheme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum DeferredColor {
    /// `currentColor` scaled by an alpha multiplier (premultiplied `color-mix()` with
    /// `transparent` keeps the hue and scales alpha only).
    Current { alpha: f32 },
    /// CSS Color 5 `light-dark(<light>, <dark>)`.
    LightDark { light: Color, dark: Color },
}

impl DeferredColor {
    /// Extracts the deferred color authored on the base declaration of `prop`, if any.
    #[inline]
    pub(crate) fn from_style(style: &StyleRef<'_>, prop: PropId) -> Option<Self> {
        if let Some((light, dark)) = style.light_dark_color(prop) {
            return Some(Self::LightDark {
                light: to_iced_color(light),
                dark: to_iced_color(dark),
            });
        }
        style
            .current_color_alpha(prop)
            .map(|alpha| Self::Current { alpha })
    }

    /// Resolves against the element's current (inherited) text color and its own `scheme-*`
    /// (falling back to the inherited ancestor color-scheme and then the active theme).
    #[inline]
    pub(crate) fn resolve(self, current: Color, own_scheme: Option<ColorScheme>) -> Color {
        match self {
            Self::Current { alpha } => Color {
                a: (current.a * alpha).clamp(0.0, 1.0),
                ..current
            },
            Self::LightDark { light, dark } => {
                if crate::interactivity::effective_dark_color_scheme(own_scheme) {
                    dark
                } else {
                    light
                }
            }
        }
    }

    /// Stable hash discriminant used by surface visual hashes.
    #[inline]
    pub(crate) fn hash_words(self) -> [u32; 5] {
        match self {
            Self::Current { alpha } => [1, alpha.to_bits(), 0, 0, 0],
            Self::LightDark { light, dark } => [
                2,
                light.into_rgba8().iter().fold(0u32, |h, &b| (h << 8) | u32::from(b)),
                dark.into_rgba8().iter().fold(0u32, |h, &b| (h << 8) | u32::from(b)),
                0,
                0,
            ],
        }
    }
}

/// Resolves an optional deferred color or falls back to `fallback`.
#[inline]
pub(crate) fn resolve_or(
    deferred: Option<DeferredColor>,
    fallback: Color,
    current: Color,
    own_scheme: Option<ColorScheme>,
) -> Color {
    deferred.map_or(fallback, |d| d.resolve(current, own_scheme))
}
