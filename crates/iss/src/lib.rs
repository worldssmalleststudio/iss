//! ISS (Iced Style Sheet): Tailwind CSS v4 utilities and typed Rust builders for Iced 0.14
//! over one unified [`IssStyle`] IR.
//!
//! # Entrypoints
//!
//! 1. **Tailwind surface** (compile-time [`TwStyle`] via [`tw!`] and dynamic `.tw("...")`):
//! ```
//! use iss::{tw, TwStyle};
//!
//! const CARD: TwStyle = tw!("p-4 bg-zinc-900 border border-zinc-800 rounded-xl shadow-md");
//! assert_eq!(CARD.pad_top(), Some(16.0));
//! assert_eq!(core::mem::size_of::<TwStyle>(), 8);
//! ```
//!
//! 2. **Typed Rust builder surface** (`iss::typed::*` and `iss::short::*` for full autocomplete):
//! ```
//! use iss::typed::*;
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
//! Unknown classes in [`tw!`] fail to compile with a typo or migration diagnostic:
//! ```compile_fail
//! use iss::tw;
//! let _ = tw!("p-4 bg-banana-500");
//! ```

#![forbid(unsafe_code)]

extern crate self as iss;

mod animations;
pub(crate) mod backend;
mod backgrounds;
mod borders;
mod container_query;
mod decorators;
mod deferred_color;
mod effects;
mod filters;
mod flex_grid;
pub(crate) mod frame_context;
#[cfg(feature = "wgpu")]
pub(crate) mod gpu;
mod interactivity;
mod iss_box;
mod layout_m5;
mod layout_widgets;
pub(crate) mod paint_plan;
pub(crate) mod perf_trace;
mod pseudo;
pub mod runtime;
mod selector_box;
mod selector_ctx;
mod snap_scroll;
pub mod surface;
mod svg;
mod tables;
mod theme_scope;
mod transforms;
mod typography;

use iced::border::Radius;
#[cfg(test)]
use iced::widget::image as iced_widget_image;
use iced::widget::text;
#[cfg(test)]
use iced::Element;
use iced::{Color, Pixels, Shadow, Vector};
use crate::decorators::corners_to_radius;

pub use crate::animations::{
    eval_animation, eval_animation_frame, eval_cubic_bezier, eval_custom_animation_frame,
    eval_steps, eval_timing,
    interpolate_styles, AnimationFrame, IssContext,
};
pub use crate::container_query::{with_container_width, ContainerQueryFrame, ContainerQueryStack};
pub use crate::decorators::IssRoundedClip;
pub use crate::effects::{current_render_scale, with_render_scale};
#[cfg(feature = "tiny-skia")]
pub use crate::effects::rasterize_skia_layers_fast;
#[doc(hidden)]
pub use crate::effects::with_fallback_opacity_mode as __with_fallback_opacity_mode;
pub use crate::flex_grid::{IssFlex, IssGrid};
pub use crate::interactivity::{
    checkbox_tw, cursor_to_iced_interaction, cursor_with_custom_to_iced_interaction,
    scroll_box_tw, scroll_box_tw_with, scrollbar_gutter_insets, snap_offset_for_items,
    touch_action_allows_pinch, touch_action_allows_scroll, IssScrollBox, ScrollbarStyleSnapshot,
};
pub use crate::snap_scroll::{compute_snap_target, SnapItem};
pub use crate::iss_box::{report_focus_visible, report_focused, IssBox, IssNode};
pub use crate::layout_m5::{IssFloatFlow, IssHidden, IssImage, IssScrollable, IssVisibility};
pub use crate::layout_widgets::{IssAspectRatio, IssBoxDecoration, IssColumns};
pub use crate::pseudo::IssPseudoBox;
pub use crate::selector_box::IssSelectorBox;
pub use crate::selector_ctx::{
    current_direction, effective_forced_colors_palette, is_current_direction_rtl,
    is_current_forced_colors, resolve_style_in_scope, with_direction, with_group_state,
    with_media_prefs, ForcedColorsPalette, IssGroupState, IssNodeState,
};
pub use crate::surface::{
    flex_col_tw, flex_col_tw_state, flex_grid_tw, flex_grid_tw_state, flex_row_tw,
    flex_row_tw_state, paint_surface, report_cursor_explicit, surface_padding, surface_tw,
    surface_tw_state, IssSurface,
};
pub use crate::svg::{
    svg_handle_tw, svg_tw, IssSvg, SvgFillRule, SvgLineCap, SvgLineJoin, SvgScene, SvgShape,
};
#[cfg(feature = "wgpu")]
#[doc(hidden)]
pub use crate::svg::_svg_wgpu_cache_stats;
#[doc(hidden)]
pub use crate::backgrounds::_bg_url_decode_count;
#[doc(hidden)]
pub use crate::typography::{_raw_text_shape_stats, _reset_raw_text_shape_stats};
pub use crate::tables::{
    table_caption_tw, table_cell_tw, table_header_cell_tw, table_row_tw, table_tw,
    table_with_caption_tw, IssTable, IssTableCaption, IssTableCell, IssTableRow,
};
pub use crate::theme_scope::{
    backdrop_host, current_active_token_table, current_theme_scope, dark_scope, dir_ltr, dir_rtl,
    light_scope, scale_scope, theme_provider, theme_scope, with_iss_theme, with_theme_scope,
    CapturedOverlayScope, IntoThemeTokens, IssBackdropHost, IssDirScope, IssScaleScope,
    IssThemeProvider, IssThemeScope, ThemeTokensInput,
};
pub use crate::typography::{
    end_text_frame, resolve_iced_font, resolve_iced_font_with_default, to_iced_family,
    to_iced_font_style, to_iced_stretch, to_iced_weight, warm_text_faces, IssList, IssText,
};
#[doc(hidden)]
pub use iss_core as __private_core;

/// Low-level compiled style IR, schema, and verified CSS emitter primitives.
pub mod ir {
    pub use iss_core::values::{FilterOp, ResolvedOffset, ResolvedSize, TransformOp};
    pub use iss_core::{
        compute_data, compute_data_with_ctx, escape_css_class_ident, CompactGridTrack,
        CompactShadow, ComputedAnimation, ComputedEffects, ComputedInteraction, ComputedLayout,
        ComputedStyle, ComputedSurface, ComputedText, ComputedTextReset, DirMask, EvalCtx, EvalEnv,
        InheritedEnv, InheritedInteraction, IntraTier, MediaFlags, OwnedStyleSpec, Predicate,
        PredicateFlags, PropBitSet, PropId, PropMeta, PropValue, PropertyOrder, Rule,
        StaticStyleSpec, StyleSpec, StyleSpecData, TextEnv, TokenRule, VerifiedRuntime,
        DEFAULT_BORDER_COLOR, DEFAULT_RING_COLOR, MAX_GRID_TRACKS,
    };
}

/// Emits runtime-verified inline CSS declarations for `style`, statically proven against
/// [`runtime::IssRuntime`] (`VerifiedRuntime`).
#[inline]
pub fn to_inline_css<'a>(style: impl IntoIss<'a>) -> String {
    let sref = style.into_iss();
    iss_core::css::emit_verified_css::<runtime::IssRuntime>(sref.as_spec())
}

/// Emits runtime-verified CSS rules (base + conditional variants) scoped to `scope_selector`,
/// statically proven against [`runtime::IssRuntime`] (`VerifiedRuntime`).
#[inline]
pub fn to_css_rules<'a>(style: impl IntoIss<'a>, scope_selector: &str) -> String {
    let sref = style.into_iss();
    iss_core::css::emit_verified_css_rules::<runtime::IssRuntime>(sref.as_spec(), scope_selector)
        .join("\n")
}

/// Emits runtime-verified CSS rules scoped to `scope_selector` under `theme_mode`,
/// statically proven against [`runtime::IssRuntime`] (`VerifiedRuntime`).
#[inline]
pub fn to_css_rules_with_theme_mode<'a>(
    style: impl IntoIss<'a>,
    scope_selector: &str,
    theme_mode: IssThemeMode,
) -> String {
    let sref = style.into_iss();
    iss_core::css::emit_verified_css_rules_with_theme_mode::<runtime::IssRuntime>(
        sref.as_spec(),
        scope_selector,
        theme_mode,
    )
    .join("\n")
}

pub use iss_core::{
    palette, parse_classes, parse_classes_with_theme, lint_classes, AccentColor, AlignContent, AlignItems,
    AlignSelf, AnPlusB, AnimationPreset, Appearance, AspectRatio, AttrKind, AttrTarget,
    AuthoredCorners, Axes, BackfaceVisibility, BgAttachment, BgBlendMode, BgClip, BgColorKeyword,
    BgCoord, BgImageKind, BgOrigin, BgPositionPreset, BgRepeat, BgSize, BgSizeDim, BgSizePreset,
    BorderCollapse, BorderColorKeyword, BorderStyle, BorderStyles, BoxDecorationBreak, BoxSizing, BreakEdge,
    BreakInside, Breakpoint, CaptionSide, CaretColor, ChildPosition, Clear, ColorScheme, Columns,
    ComputedStyle, ContainerBreakpoint, ContainerType, ContentValue, Corners, Cursor,
    DecorationColor, Display, DropShadowPreset, EvalEnv, FeatureFlags, FieldSizing, FlexDirection,
    FlexWrap, Float, FontFamily, FontSmoothing, FontStretch, FontStyle, FontVariantNumeric,
    FontWeight, ForcedColorAdjust, GradientDirection, GradientInterp, GridAutoFlow, GridLine,
    GridTemplate, GridTrack, GridTrackBound, Hyphens, InheritedEnv, InsetShadowPreset,
    IntoOptionalStyle, IntoThemeEase, Isolation, IssColor, IssContrast, IssDirection, IssLength,
    IssOffset, IssPointerKind, IssStyle, IssTheme, IssThemeMode, JustifyContent, JustifyItems,
    JustifySelf, LetterSpacing, LineClamp, LineHeight, ListStyleImage, ListStylePosition,
    ListStyleType, MaskClip, MaskComposite, MaskMode, MaskOrigin, MaskRepeat, MaskStops, MaskType,
    MediaPref, MixBlendMode, NodeAttr, NodeStateFlags, ObjectFit, ObjectPosition, OptF32,
    OutlineColor, OutlineStyle, Overflow, OverflowWrap, OverscrollBehavior, ParseError,
    PointerEvents, PosAxis, Position, Position2D, PseudoElement, Px, RadialExtent, RadialShape, Resize,
    ResolvedCorners, ResolvedStyle, ScrollBehavior, ScrollSnapAlign, ScrollSnapStop,
    ScrollSnapStrictness, ScrollSnapType, ScrollbarColorPart, ScrollbarGutter, ScrollbarWidth,
    SelectorAtom, SelectorEvalContext, SelectorMarkers, ShadowColor, ShadowPreset, Sides,
    SimpleState, StepPosition, StyleRef, StyleSpec, SvgPaint, TableLayout, TextAlign,
    TextColorKeyword, TextDecorationLine, TextDecorationStyle, TextDecorationThickness,
    TextOverflow, TextShadowPreset, TextTransform, TextUnderlineOffset, TextWrap, ThemeValue,
    TouchAction, TransformStyle, TransitionBehavior, TransitionProperty, TransitionTiming,
    TwLintDiagnostic, TwLintKind, TwStyle, TwUnit, UserSelect, VariantBuilder, VariantKey,
    VerticalAlign, ViewportResolveCtx, Visibility, WhiteSpace, WillChange, WordBreak, ZIndex,
    EasingSpec, LengthExpr, ResolvedLength, Token, TokenExpr, TokenId, TokenRef, TokenSettable,
    TokenTable, TokenTyped, TokenValue,
};
#[doc(hidden)]
pub use iss_macros::{__private_tw, __private_tw_themed};

/// Parses Tailwind CSS v4 utility classes at compile time and returns a `Copy` [`TwStyle`] handle.
///
/// The base cascade is pre-folded into a static `.rodata` `StaticStyleSpec` item. Any unknown class,
/// invalid modifier, or unregistered `[prop:val]` fails at compile time with an actionable diagnostic.
///
/// Also supports:
/// - Inline `@theme` declarations:
///   `tw!(theme = "@theme { --color-frost-shell: #f8f8f69e; --radius-window: 22px; }", "bg-frost-shell rounded-window")`.
/// - Opt-in intra-string dead/duplicate utility lints (`lint = "warn"` or `lint = "deny"`):
///   ```
///   use iss::tw;
///   // Clean, non-shadowed classes pass `lint = "deny"` with zero errors:
///   const OK: iss::TwStyle = tw!(lint = "deny", "p-4 px-6 bg-slate-900 rounded-xl blur-sm brightness-110");
///   assert_eq!(OK.as_style_ref().resolved_padding(), [16.0, 24.0, 16.0, 24.0]);
///   ```
///
/// Unknown classes fail at compile time:
/// ```compile_fail
/// use iss::tw;
/// let _ = tw!("p-4 bg-not-a-color-500");
/// ```
///
/// Unregistered arbitrary `[prop:val]` properties fail at compile time with suggestions:
/// ```compile_fail
/// use iss::tw;
/// let _ = tw!("[clip-pth:polygon(0_0,100%_0,0_100%)]");
/// ```
///
/// Completely unregistered arbitrary `[prop:val]` properties also fail at compile time:
/// ```compile_fail
/// use iss::tw;
/// let _ = tw!("[totally-unregistered-prop:123px]");
/// ```
///
/// Invalid values for registered `[prop:val]` properties fail at compile time:
/// ```compile_fail
/// use iss::tw;
/// let _ = tw!("[visibility:not-a-keyword]");
/// ```
///
/// Opt-in `lint = "deny"` rejects shadowed/dead utilities at compile time:
/// ```compile_fail
/// use iss::tw;
/// let _ = tw!(lint = "deny", "p-4 p-6");
/// ```
///
/// Opt-in `lint = "deny"` rejects duplicate classes at compile time:
/// ```compile_fail
/// use iss::tw;
/// let _ = tw!(lint = "deny", "bg-slate-900 p-4 bg-slate-900");
/// ```
#[macro_export]
macro_rules! tw {
    ($($tt:tt)*) => {
        $crate::__private_tw!($crate; $($tt)*)
    };
}

/// Defines compile-time typed design tokens (`Token<IssColor>`, `Token<ResolvedLength>`,
/// `Token<f32>`, `Token<EasingSpec>`, ...) with a compile-time duplicate `TokenId` assertion
/// and a pre-sorted `default_table() -> Arc<TokenTable>` constructor.
///
/// Tokens defined with `define_tokens!` interoperate 1:1 with `tw!("bg-(--brand) w-(--side-w)")`
/// and with compile-time type-checked [`StyleSpec`] builder methods (`.bg_token(...)`,
/// `.w_token(...)`, `.p_token(...)`, `.set_token(...)`):
///
/// ```
/// use iss::{define_tokens, EvalEnv, InheritedEnv, IssColor, ResolvedLength, StyleSpec};
///
/// define_tokens! {
///     pub mod design_tokens {
///         pub BRAND: IssColor = "--brand" => IssColor::hex(0x1e78b8);
///         pub SIDE_W: ResolvedLength = "--side-w" => ResolvedLength::Px(216.0);
///         pub SCALE_K: f32 = "--scale-k" => 1.25;
///     }
/// }
///
/// let table = design_tokens::default_table();
/// assert_eq!(table.get_typed(design_tokens::SCALE_K), Some(1.25));
///
/// let spec = StyleSpec::new()
///     .bg_token(design_tokens::BRAND)
///     .p_token(design_tokens::SIDE_W);
/// let computed = spec.compute(&InheritedEnv::root(table), &EvalEnv::default());
/// assert_eq!(computed.surface.background_color, Some(IssColor::hex(0x1e78b8)));
/// assert_eq!(computed.layout.padding.top, ResolvedLength::Px(216.0));
/// ```
///
/// Passing a `Token<ResolvedLength>` where a `Token<IssColor>` is required fails at compile time:
/// ```compile_fail,E0308
/// use iss::{define_tokens, ResolvedLength, StyleSpec};
/// define_tokens! {
///     mod t { pub SIDE_W: ResolvedLength = "--side-w" => ResolvedLength::Px(216.0); }
/// }
/// let _ = StyleSpec::new().bg_token(t::SIDE_W);
/// ```
///
/// Passing a `Token<IssColor>` where a `Token<ResolvedLength>` is required fails at compile time:
/// ```compile_fail,E0308
/// use iss::{define_tokens, IssColor, StyleSpec};
/// define_tokens! {
///     mod t { pub BRAND: IssColor = "--brand" => IssColor::hex(0x1e78b8); }
/// }
/// let _ = StyleSpec::new().w_token(t::BRAND);
/// ```
///
/// Assigning a mismatched value type to `.set_token(...)` fails at compile time:
/// ```compile_fail,E0277
/// use iss::{define_tokens, IssColor, ResolvedLength, StyleSpec};
/// define_tokens! {
///     mod t { pub BRAND: IssColor = "--brand" => IssColor::hex(0x1e78b8); }
/// }
/// let _ = StyleSpec::new().set_token(t::BRAND, ResolvedLength::Px(12.0));
/// ```
///
/// Declaring duplicate CSS custom property names in the same `define_tokens!` module fails at compile time:
/// ```compile_fail,E0080
/// use iss::{define_tokens, IssColor};
/// define_tokens! {
///     mod dup {
///         pub A: IssColor = "--accent" => IssColor::hex(0x1e78b8);
///         pub B: IssColor = "--accent" => IssColor::hex(0xb45309);
///     }
/// }
/// ```
#[macro_export]
macro_rules! define_tokens {
    (
        $(#[$mod_meta:meta])*
        $vis:vis mod $mod_name:ident {
            $(
                $(#[$t_meta:meta])*
                $t_vis:vis $const_name:ident : $ty:ty = $css_name:literal => $default:expr;
            )*
        }
    ) => {
        $(#[$mod_meta])*
        $vis mod $mod_name {
            #[allow(unused_imports)]
            use super::*;
            #[allow(unused_imports)]
            use $crate::__private_core::{EasingSpec, IssColor, ResolvedLength};

            $(
                $(#[$t_meta])*
                $t_vis const $const_name: $crate::__private_core::token::Token<$ty> =
                    $crate::__private_core::token::Token::new($css_name);
            )*

            const _: () = $crate::__private_core::token::assert_unique_token_ids(&[
                $($const_name.id,)*
            ]);

            pub fn default_table() -> ::std::sync::Arc<$crate::__private_core::token::TokenTable> {
                $crate::__private_core::token::TokenTable::from_entries([
                    $(
                        (
                            $const_name.id,
                            <$ty as $crate::__private_core::token::TokenTyped>::into_token_value($default),
                        ),
                    )*
                ])
            }
        }
    };
}

/// Defines a reusable compile-time `tw!`-equivalent macro pre-bound to a Tailwind CSS v4 `@theme`
/// token stylesheet so apps can author custom `@theme` utilities (`bg-frost-shell`, `text-ink`,
/// `rounded-window`, `inset-shadow-edge-frost`, `backdrop-blur-frost`) with zero runtime parsing
/// and full compile-time typo validation.
#[macro_export]
macro_rules! define_theme_tw {
    ($name:ident, $theme_css:literal) => {
        macro_rules! $name {
            ($classes:literal) => {
                $crate::__private_tw_themed!($crate; $theme_css; $classes)
            };
        }
    };
}

/// Ergonomic typed CSS length expression constructors (`pct(100.0) - token(SIDE_W)`,
/// `px(16.0) + rem(1.5)`, `clamp_len(px(24.0), vw(3.4), px(56.0))`).
///
/// ```
/// use iss::{define_tokens, length::*, EvalEnv, InheritedEnv, ResolvedLength, StyleSpec};
///
/// define_tokens! {
///     mod t { pub SIDE_W: ResolvedLength = "--side-w" => ResolvedLength::Px(216.0); }
/// }
///
/// let spec = StyleSpec::new()
///     .w_expr(pct(100.0) - token(t::SIDE_W))
///     .p_expr(px(16.0) + rem(1.5));
/// let computed = spec.compute(&InheritedEnv::root(t::default_table()), &EvalEnv::default());
/// assert_eq!(computed.layout.padding.top, ResolvedLength::Px(40.0));
/// assert_eq!(
///     computed.layout.width,
///     iss::ir::ResolvedSize::Length(ResolvedLength::Linear {
///         pct: 100.0,
///         px: -216.0,
///     })
/// );
/// ```
///
/// Passing a `Token<IssColor>` to `length::token(...)` fails at compile time:
/// ```compile_fail,E0308
/// use iss::{define_tokens, length::*, IssColor};
/// define_tokens! {
///     mod t { pub BRAND: IssColor = "--brand" => IssColor::hex(0x1e78b8); }
/// }
/// let _ = pct(100.0) - token(t::BRAND);
/// ```
pub mod length {
    pub use iss_core::length::*;
}

/// Ergonomic `StyleSpec` monoid composition macro (`cn![base, cond.then(|| ...), override_tw]`).
///
/// Lowers directly onto [`StyleSpec::EMPTY`] and [`StyleSpec::with`] (associative, idempotent,
/// congruent right-biased composition) with **zero runtime class string parsing**.
///
/// ```
/// use iss::{cn, tw};
///
/// let active = true;
/// let merged = cn![
///     tw!("p-4 bg-white dark:bg-zinc-900 rounded-xl"),
///     active.then(|| tw!("px-6 rounded-t-none")),
///     None::<iss::TwStyle>,
/// ];
/// assert_eq!(merged.as_style_ref().resolved_padding(), [16.0, 24.0, 16.0, 24.0]);
/// assert_eq!(merged.as_style_ref().authored_border_radius(), iss::AuthoredCorners::from_px([0.0, 0.0, 12.0, 12.0]));
///
/// // Caller `p-6` overrides base `px-4` cleanly via `StyleSpec::with`:
/// let overridden = cn![tw!("px-4"), tw!("p-6")];
/// assert_eq!(overridden.as_style_ref().resolved_padding(), [24.0, 24.0, 24.0, 24.0]);
/// ```
#[macro_export]
macro_rules! cn {
    () => {
        $crate::StyleSpec::EMPTY
    };
    ($($item:expr),+ $(,)?) => {
        $crate::StyleSpec::merge_many_opt(&[
            $(
                $crate::IntoOptionalStyle::into_optional_style($item)
                    .map($crate::StyleRef::into_owned),
            )+
        ])
    };
}

/// Ergonomic macro for building a Tailwind CSS v4 `@theme` [`IssTheme`] token registry.
///
/// Accepts either a Tailwind CSS v4 `@theme { ... }` / CSS custom property string literal:
/// ```
/// use iss::theme;
/// let t = theme!(r#"@theme { --color-primary: #38bdf8; --radius-card: 16px; }"#);
/// assert!(t.get_color("--color-primary").is_some());
/// ```
/// or typed Rust `@theme` namespace entries:
/// ```
/// use iss::{palette, theme};
/// let t = theme! {
///     color "primary" => palette::SKY_400,
///     spacing "card" => 16.0,
///     radius "card" => 12.0,
///     font "display" => "Inter",
///     text "title" => 20.0,
///     "--custom-gap" => 8.0,
/// };
/// assert_eq!(t.get_px("--radius-card"), Some(12.0));
/// ```
#[macro_export]
macro_rules! theme {
    ($css:literal) => {
        $crate::IssTheme::from_css_vars($css)
    };
    ($($tt:tt)*) => {{
        let __iss_theme = $crate::IssTheme::new();
        $crate::__theme_entries!(__iss_theme; $($tt)*)
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __theme_entries {
    ($t:ident;) => { $t };
    ($t:ident; color $name:expr => $val:expr $(, $($rest:tt)*)?) => {{
        let $t = $t.color($name, $val);
        $crate::__theme_entries!($t; $($($rest)*)?)
    }};
    ($t:ident; spacing_base => $val:expr $(, $($rest:tt)*)?) => {{
        let $t = $t.spacing_base($val);
        $crate::__theme_entries!($t; $($($rest)*)?)
    }};
    ($t:ident; spacing $name:expr => $val:expr $(, $($rest:tt)*)?) => {{
        let $t = $t.spacing($name, $val);
        $crate::__theme_entries!($t; $($($rest)*)?)
    }};
    ($t:ident; radius $name:expr => $val:expr $(, $($rest:tt)*)?) => {{
        let $t = $t.radius($name, $val);
        $crate::__theme_entries!($t; $($($rest)*)?)
    }};
    ($t:ident; font $name:expr => $val:expr $(, $($rest:tt)*)?) => {{
        let $t = $t.font($name, $val);
        $crate::__theme_entries!($t; $($($rest)*)?)
    }};
    ($t:ident; text $name:expr => $val:expr $(, $($rest:tt)*)?) => {{
        let $t = $t.text_size($name, $val);
        $crate::__theme_entries!($t; $($($rest)*)?)
    }};
    ($t:ident; shadow $name:expr => $val:expr $(, $($rest:tt)*)?) => {{
        let $t = $t.shadow($name, $val);
        $crate::__theme_entries!($t; $($($rest)*)?)
    }};
    ($t:ident; inset_shadow $name:expr => $val:expr $(, $($rest:tt)*)?) => {{
        let $t = $t.inset_shadow($name, $val);
        $crate::__theme_entries!($t; $($($rest)*)?)
    }};
    ($t:ident; blur $name:expr => $val:expr $(, $($rest:tt)*)?) => {{
        let $t = $t.blur($name, $val);
        $crate::__theme_entries!($t; $($($rest)*)?)
    }};
    ($t:ident; tracking $name:expr => $val:expr $(, $($rest:tt)*)?) => {{
        let $t = $t.tracking($name, $val);
        $crate::__theme_entries!($t; $($($rest)*)?)
    }};
    ($t:ident; animate $name:expr => $val:expr $(, $($rest:tt)*)?) => {{
        let $t = $t.animate($name, $val);
        $crate::__theme_entries!($t; $($($rest)*)?)
    }};
    ($t:ident; ease $name:expr => $val:expr $(, $($rest:tt)*)?) => {{
        let $t = $t.ease($name, $val);
        $crate::__theme_entries!($t; $($($rest)*)?)
    }};
    ($t:ident; breakpoint $name:expr => $val:expr $(, $($rest:tt)*)?) => {{
        let $t = $t.breakpoint($name, $val);
        $crate::__theme_entries!($t; $($($rest)*)?)
    }};
    ($t:ident; container $name:expr => $val:expr $(, $($rest:tt)*)?) => {{
        let $t = $t.container_breakpoint($name, $val);
        $crate::__theme_entries!($t; $($($rest)*)?)
    }};
    ($t:ident; dark => $val:expr $(, $($rest:tt)*)?) => {{
        let $t = $t.with_dark($val);
        $crate::__theme_entries!($t; $($($rest)*)?)
    }};
    ($t:ident; $raw:expr => $val:expr $(, $($rest:tt)*)?) => {{
        let $t = $t.var($raw, $val);
        $crate::__theme_entries!($t; $($($rest)*)?)
    }};
}


pub mod short;
pub mod typed;
mod widgets;

pub use widgets::{
    box_tw, box_tw_state, button_tw, button_tw_state, col_tw, col_tw_state, columns_tw, flex_tw,
    flex_tw_state, flow_tw, grid_tw, grid_tw_state, image_tw, inline_box_tw, input_tw,
    input_tw_state, list_item_tw, list_tw, row_tw, row_tw_state, stack_tw, text_tw, text_tw_state,
    TwExt,
};
pub(crate) use widgets::wrap_in_styled_container;

/// Internal differential-testing and GPU invariant hooks (not part of the public API).
#[doc(hidden)]
pub mod __testing {
    #[cfg(feature = "wgpu")]
    pub type WgpuRenderer = iced_wgpu::Renderer;
    #[cfg(feature = "wgpu")]
    pub use iced_wgpu::{Engine as WgpuEngine, Settings as WgpuSettings};
    pub use crate::perf_trace::{
        reset as reset_skia_perf_stats, set_enabled as set_skia_perf_enabled,
        snapshot as skia_perf_stats, SkiaPerfStats,
    };
    #[cfg(feature = "wgpu")]
    pub mod gpu {
        pub use crate::gpu::{
            _ordered_filter_stats, _reset_ordered_filter_stats, bucket_dim, bytes_per_pixel,
            current_active_gpu_context, downcast_wgpu_mut,
            draw_gpu_blit_rgba, draw_gpu_filter_chain_region, draw_gpu_solid_sdf,
            draw_gpu_transform_warp, gpu_perf_stats, has_active_gpu_backdrop, is_wgpu_renderer,
            physical_size, reset_gpu_perf_stats, wgpu, BlitMode, BlitUniforms,
            ColorFilterUniforms, GaussianBlurUniforms, GpuPerfStats, GpuPixelSource,
            IssGpuPipeline, IssGpuPrimitive, MaskCompositeUniforms, MixBlendUniforms,
            PoolAccounting, TransformUniforms, TransformWarpUniforms, BLIT_SDF_WGSL,
            COLOR_FILTER_WGSL, DEFAULT_MAX_IDLE_FRAMES, DEFAULT_MAX_VRAM_BYTES,
            GAUSSIAN_BLUR_WGSL, MASK_COMPOSITE_WGSL, MIX_BLEND_WGSL, TEXTURE_BUCKET_QUANTUM,
            TRANSFORM_WARP_WGSL,
        };
    }
    pub use crate::typography::{
        end_text_frame, iss_text_digit_measure_count, iss_text_resolved_font, iss_text_shape_count,
    };
    pub use crate::widgets::{
        box_tw_force_iss_box, col_tw_force_iss_box, row_tw_force_iss_box, text_tw_force_extended,
    };
}



/// Zero-copy input trait accepting 8-byte [`TwStyle`] (from [`tw!`]), `&IssStyle`, `IssStyle`,
/// [`StyleRef`], or dynamic `&str` without copying kilobytes by value.
pub trait IntoIss<'a> {
    fn into_iss(self) -> StyleRef<'a>;
}

impl<'a> IntoIss<'a> for TwStyle {
    #[inline]
    fn into_iss(self) -> StyleRef<'a> {
        self.as_style_ref()
    }
}

impl<'a> IntoIss<'a> for &TwStyle {
    #[inline]
    fn into_iss(self) -> StyleRef<'a> {
        self.as_style_ref()
    }
}

impl<'a> IntoIss<'a> for IssStyle {
    #[inline]
    fn into_iss(self) -> StyleRef<'a> {
        StyleRef::owned(self)
    }
}

impl<'a> IntoIss<'a> for &'a IssStyle {
    #[inline]
    fn into_iss(self) -> StyleRef<'a> {
        StyleRef::borrowed(self)
    }
}

impl<'a> IntoIss<'a> for StyleRef<'a> {
    #[inline]
    fn into_iss(self) -> StyleRef<'a> {
        self
    }
}

impl<'a> IntoIss<'a> for &'a StyleRef<'a> {
    #[inline]
    fn into_iss(self) -> StyleRef<'a> {
        self.as_style_ref()
    }
}

impl<'a> IntoIss<'a> for &str {
    #[inline]
    fn into_iss(self) -> StyleRef<'a> {
        match parse_classes(self) {
            Ok(style) => StyleRef::owned(style),
            Err(err) => panic!("ISS runtime class parse error: {err}"),
        }
    }
}

impl<'a> IntoIss<'a> for String {
    #[inline]
    fn into_iss(self) -> StyleRef<'a> {
        self.as_str().into_iss()
    }
}

impl<'a> IntoIss<'a> for &String {
    #[inline]
    fn into_iss(self) -> StyleRef<'a> {
        self.as_str().into_iss()
    }
}

impl<'a> IntoIss<'a> for std::borrow::Cow<'_, str> {
    #[inline]
    fn into_iss(self) -> StyleRef<'a> {
        self.as_ref().into_iss()
    }
}

/// Resolves responsive breakpoints (`sm:`, `md:`, `lg:`, `xl:`) for the given viewport width.
#[inline]
pub fn tw_responsive<'s>(classes: impl IntoIss<'s>, viewport_width: f32) -> StyleRef<'s> {
    classes.into_iss().resolve_for_width(viewport_width)
}

/// Resolves `dark:` theme overrides for the given light/dark mode flag.
#[inline]
pub fn tw_themed<'s>(classes: impl IntoIss<'s>, is_dark: bool) -> StyleRef<'s> {
    classes.into_iss().resolve_dark(is_dark)
}

/// Resolves both responsive breakpoints (`sm:`..`xl:`) and `dark:` overrides in one call.
#[inline]
pub fn tw_resolve<'s>(
    classes: impl IntoIss<'s>,
    viewport_width: f32,
    is_dark: bool,
) -> StyleRef<'s> {
    classes.into_iss().resolve(viewport_width, is_dark)
}

/// Lightweight viewport, direction, theme, and media-preference context for resolving
/// responsive, themed, `rtl:`/`ltr:`, logical-flipped, and media-query styles across an Iced
/// `view()` tree without duplicating conditional style closures.
#[derive(Debug, Clone, PartialEq)]
pub struct IssViewport {
    pub width: f32,
    pub height: f32,
    pub is_dark: bool,
    pub theme_mode: IssThemeMode,
    pub direction: IssDirection,
    pub reduced_motion: bool,
    pub contrast: IssContrast,
    pub forced_colors: bool,
    pub is_print: bool,
    pub is_noscript: bool,
    pub pointer: IssPointerKind,
    pub any_pointer: IssPointerKind,
    pub theme_tokens: Option<std::sync::Arc<IssTheme>>,
}

impl IssViewport {
    #[inline]
    pub const fn new(width: f32) -> Self {
        Self {
            width,
            height: 0.0,
            is_dark: false,
            theme_mode: IssThemeMode::System,
            direction: IssDirection::Ltr,
            reduced_motion: false,
            contrast: IssContrast::NoPreference,
            forced_colors: false,
            is_print: false,
            is_noscript: false,
            pointer: IssPointerKind::Fine,
            any_pointer: IssPointerKind::Fine,
            theme_tokens: None,
        }
    }

    /// Attaches a live Tailwind CSS v4 [`IssTheme`] token registry used to resolve `(--var)` and
    /// `[var(--var, fallback)]` tokens in [`Self::resolve`] / [`Self::tw`].
    #[inline]
    pub fn with_theme_tokens(mut self, theme: impl Into<std::sync::Arc<IssTheme>>) -> Self {
        self.theme_tokens = Some(theme.into());
        self
    }

    /// Configures the Tailwind CSS v4 `dark:*` activation strategy (`System`, `Class`, or `DataAttribute`).
    #[inline]
    pub const fn with_theme_mode(mut self, theme_mode: IssThemeMode) -> Self {
        self.theme_mode = theme_mode;
        self
    }

    /// Enables Tailwind CSS v4 class-based scoped dark mode (`.dark` / `dark_scope`).
    #[inline]
    pub const fn with_class_dark_mode(mut self) -> Self {
        self.theme_mode = IssThemeMode::Class;
        self
    }

    /// Enables Tailwind CSS v4 data-attribute scoped dark mode (`data-theme="dark"` / `dark_scope`).
    #[inline]
    pub const fn with_data_theme_dark_mode(mut self) -> Self {
        self.theme_mode = IssThemeMode::DATA_THEME_DARK;
        self
    }

    #[inline]
    pub const fn with_theme(width: f32, is_dark: bool) -> Self {
        let mut s = Self::new(width);
        s.is_dark = is_dark;
        s
    }

    #[inline]
    pub const fn with_theme_flag(mut self, is_dark: bool) -> Self {
        self.is_dark = is_dark;
        self
    }

    #[inline]
    pub const fn dark(width: f32) -> Self {
        let mut s = Self::new(width);
        s.is_dark = true;
        s
    }

    #[inline]
    pub const fn light(width: f32) -> Self {
        Self::new(width)
    }

    #[inline]
    pub const fn with_size(width: f32, height: f32) -> Self {
        let mut s = Self::new(width);
        s.height = height;
        s
    }

    #[inline]
    pub const fn with_height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    #[inline]
    pub const fn with_direction(mut self, direction: IssDirection) -> Self {
        self.direction = direction;
        self
    }

    #[inline]
    pub const fn rtl(mut self) -> Self {
        self.direction = IssDirection::Rtl;
        self
    }

    #[inline]
    pub const fn ltr(mut self) -> Self {
        self.direction = IssDirection::Ltr;
        self
    }

    #[inline]
    pub const fn with_reduced_motion(mut self, reduced_motion: bool) -> Self {
        self.reduced_motion = reduced_motion;
        self
    }

    #[inline]
    pub const fn with_contrast(mut self, contrast: IssContrast) -> Self {
        self.contrast = contrast;
        self
    }

    #[inline]
    pub const fn with_forced_colors(mut self, forced_colors: bool) -> Self {
        self.forced_colors = forced_colors;
        self
    }

    #[inline]
    pub const fn with_print(mut self, is_print: bool) -> Self {
        self.is_print = is_print;
        self
    }

    #[inline]
    pub const fn with_noscript(mut self, is_noscript: bool) -> Self {
        self.is_noscript = is_noscript;
        self
    }

    #[inline]
    pub const fn with_pointer(mut self, pointer: IssPointerKind) -> Self {
        self.pointer = pointer;
        self
    }

    #[inline]
    pub const fn with_any_pointer(mut self, any_pointer: IssPointerKind) -> Self {
        self.any_pointer = any_pointer;
        self
    }

    #[inline]
    pub const fn to_resolve_ctx(&self) -> ViewportResolveCtx {
        ViewportResolveCtx {
            width: self.width,
            height: self.height,
            is_dark: self.is_dark,
            theme_mode: self.theme_mode,
            direction: self.direction,
            reduced_motion: self.reduced_motion,
            contrast: self.contrast,
            forced_colors: self.forced_colors,
            is_print: self.is_print,
            is_noscript: self.is_noscript,
            pointer: self.pointer,
            any_pointer: self.any_pointer,
        }
    }

    #[inline]
    pub fn breakpoint(&self) -> Breakpoint {
        Breakpoint::from_width(self.width)
    }

    #[inline]
    pub fn theme(&self) -> IssTheme {
        match &self.theme_tokens {
            Some(t) => (**t).clone(),
            None => IssTheme::from_dark(self.is_dark),
        }
    }

    /// Resolves responsive breakpoints, `dark:`, `rtl:`/`ltr:`, logical RTL flipping,
    /// media preferences, and attached [`IssTheme`] token bindings in **0 ns** for static
    /// LTR styles without variants or theme tokens.
    #[inline]
    pub fn resolve<'s>(&self, classes: impl IntoIss<'s>) -> StyleRef<'s> {
        let sref = classes.into_iss();
        if let Some(theme) = &self.theme_tokens
            && sref.has_theme_tokens() {
                return StyleRef::owned(
                    sref.resolve_theme_and_viewport(&[theme.as_ref()], &self.to_resolve_ctx()),
                );
            }
        sref.resolve_viewport(&self.to_resolve_ctx())
    }

    /// Shorthand alias for [`Self::resolve`].
    #[inline]
    pub fn tw<'s>(&self, classes: impl IntoIss<'s>) -> StyleRef<'s> {
        self.resolve(classes)
    }

    /// Promotes this viewport into an [`IssContext`] pinned at animation timestamp `secs`.
    #[inline]
    pub const fn with_animation_time(self, secs: f32) -> IssContext {
        IssContext::from_viewport(self).with_animation_time(secs)
    }
}

/// Converts an [`IssColor`] into an [`iced::Color`].
#[inline]
pub fn to_iced_color(c: IssColor) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, f32::from(c.a) / 255.0)
}

/// Converts an [`iced::Color`] into an [`IssColor`].
#[inline]
pub fn from_iced_color(c: Color) -> IssColor {
    #[inline]
    fn ch(v: f32) -> u8 {
        if v.is_finite() {
            (v.clamp(0.0, 1.0) * 255.0).round() as u8
        } else {
            0
        }
    }
    IssColor::rgba(ch(c.r), ch(c.g), ch(c.b), ch(c.a))
}

/// Converts resolved per-corner pixel radii into [`Radius`].
#[inline]
pub fn to_iced_radius(r: ResolvedCorners) -> Radius {
    corners_to_radius(r)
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


#[cfg(test)]
mod tests;
