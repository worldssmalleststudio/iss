//! ISS (Iced Style Sheet): One compact unified [`IssStyle`] IR for Iced 0.13 with two ergonomic,
//! zero-duplication entrypoints:
//!
//! 1. **Tailwind surface** (compile-time 8-byte `Copy` [`TwStyle`] via [`tw!`] + dynamic `.tw("...")`):
//! ```
//! use iss::{tw, TwStyle};
//!
//! const CARD: TwStyle = tw!("p-4 bg-zinc-900 border border-zinc-800 rounded-xl shadow-md");
//! assert_eq!(CARD.pad_top(), Some(16.0));
//! assert_eq!(core::mem::size_of::<TwStyle>(), 8);
//! ```
//!
//! 2. **Typed Rust builder surface** (`iss::typed::*` / `iss::short::*`, full rust-analyzer
//!    autocomplete & zero strings):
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

mod animations;
mod backgrounds;
mod borders;
mod decorators;
mod effects;
mod filters;
mod flex_grid;
mod interactivity;
mod iss_box;
mod layout_m5;
mod layout_widgets;
mod svg;
mod tables;
mod transforms;
mod typography;

use iced::alignment;
use iced::border::{Border, Radius};
use iced::font::Font;
use iced::widget::{
    button, container, image as iced_widget_image, scrollable, text, text_input, Button, Column,
    Container, Row, Scrollable, Space, TextInput,
};
use iced::{Background, Color, Element, Length, Padding, Pixels, Shadow, Size, Vector};

pub use crate::animations::{
    eval_animation, eval_animation_frame, eval_cubic_bezier, eval_steps, eval_timing,
    interpolate_styles, AnimationFrame, IssContext,
};
pub use crate::decorators::IssRoundedClip;
pub use crate::flex_grid::{IssFlex, IssGrid};
pub use crate::interactivity::{
    checkbox_tw, cursor_to_iced_interaction, cursor_with_custom_to_iced_interaction,
    scroll_box_tw, scrollbar_gutter_insets, snap_offset_for_items, ScrollbarStyleSnapshot,
};
pub use crate::iss_box::IssBox;
pub use crate::layout_m5::{IssFloatFlow, IssHidden, IssImage, IssScrollable, IssVisibility};
pub use crate::layout_widgets::{IssAspectRatio, IssBoxDecoration, IssColumns};
pub use crate::svg::{
    svg_handle_tw, svg_tw, IssSvg, SvgFillRule, SvgLineCap, SvgLineJoin, SvgScene, SvgShape,
};
pub use crate::tables::{
    table_caption_tw, table_cell_tw, table_header_cell_tw, table_row_tw, table_tw,
    table_with_caption_tw, IssTable, IssTableCaption, IssTableCell, IssTableRow,
};
pub use crate::typography::{
    resolve_iced_font, to_iced_family, to_iced_font_style, to_iced_stretch, to_iced_weight,
    IssList, IssText,
};
#[doc(hidden)]
pub use iss_core as __private_core;
pub use iss_core::{
    compute_features, compute_features_all, compute_features_full, palette, parse_classes,
    AccentColor, AlignContent, AlignItems, AlignSelf, AnimationPreset, Appearance, AspectRatio,
    BackfaceVisibility, BgAttachment, BgBlendMode, BgClip, BgColorKeyword, BgCoord, BgImageKind,
    BgOrigin, BgPositionPreset, BgRepeat, BgSize, BgSizeDim, BgSizePreset, BorderCollapse,
    BorderColorKeyword, BorderStyle, BoxDecorationBreak, BoxSizing, BreakEdge, BreakInside,
    Breakpoint, CaptionSide, CaretColor, Clear, ColdBackground, ColdBorderOutline, ColdEffects,
    ColdFilters, ColdFull, ColdGrid, ColdInteractivity, ColdLayout, ColdMotionSvg, ColdStorage,
    ColdTextStrings, ColdTransforms, ColdTypoStorage, ColdTypoWithStrings, ColdTypography,
    ColorScheme, Columns, CompactGridTrack, CompactShadow, CompiledStyle, ContentValue, Cursor,
    DecorationColor, Display, DropShadowPreset, FeatureFlags, FieldSizing, FlexDirection, FlexWrap,
    Float, FontFamily, FontSmoothing, FontStretch, FontStyle, FontVariantNumeric, FontWeight,
    ForcedColorAdjust, GradientDirection, GradientInterp, GridAutoFlow, GridLine, GridTemplate,
    GridTrack, GridTrackBound, HotStyle, Hyphens, InlineStr, InsetShadowPreset, Isolation,
    IssColor, IssLength, IssOffset, IssStyle, IssTheme, JustifyContent, JustifyItems, JustifySelf,
    LetterSpacing, LineClamp, LineHeight, ListStyleImage, ListStylePosition, ListStyleType,
    MaskClip, MaskComposite, MaskMode, MaskOrigin, MaskRepeat, MaskStops, MaskType, MixBlendMode,
    ObjectFit, ObjectPosition, OptF32, OutlineColor, OutlineStyle, Overflow, OverflowWrap,
    OverscrollBehavior, ParseError, PointerEvents, Position, Px, RadialExtent, RadialShape, Resize,
    ResolvedStyle, ScrollBehavior, ScrollSnapAlign, ScrollSnapStop, ScrollSnapStrictness,
    ScrollSnapType, ScrollbarColorPart, ScrollbarGutter, ScrollbarWidth, ShadowColor, ShadowPreset,
    StateStyle, StaticCold, StaticTypo, StepPosition, StyleFlags, StyleOp, StyleRef, SvgPaint,
    TableLayout, TextAlign, TextColorKeyword, TextDecorationLine, TextDecorationStyle,
    TextDecorationThickness, TextOverflow, TextShadowPreset, TextStrSlot, TextTransform,
    TextUnderlineOffset, TextWrap, TouchAction, TransformStyle, TransitionBehavior,
    TransitionProperty, TransitionTiming, TwStyle, TwUnit, UserSelect, VariantBuilder,
    VariantEntry, VariantKey, VariantStorage, VerticalAlign, Visibility, WhiteSpace, WillChange,
    WordBreak, ZIndex, DEFAULT_BORDER_COLOR, DEFAULT_RING_COLOR, MAX_GRID_TRACKS,
};
pub use iss_macros::tw;

/// Clean prelude for the typed Rust builder surface (`use iss::typed::*;`).
///
/// Unused surfaces tree-shake cleanly to 0 bytes with `lto = "thin"`.
pub mod typed {
    pub use crate::{
        box_tw, button_tw, checkbox_tw, col_tw, columns_tw, cursor_to_iced_interaction,
        cursor_with_custom_to_iced_interaction, eval_animation, eval_animation_frame,
        eval_cubic_bezier, eval_steps, eval_timing, flex_tw, flow_tw, grid_tw, image_tw,
        inline_box_tw, input_tw, interpolate_styles, list_item_tw, list_tw, palette, row_tw,
        scroll_box_tw, scrollbar_gutter_insets, snap_offset_for_items, stack_tw, svg_handle_tw,
        svg_tw, table_caption_tw, table_cell_tw, table_header_cell_tw, table_row_tw, table_tw,
        table_with_caption_tw, text_tw, tw_resolve, tw_responsive, tw_themed, AccentColor,
        AlignContent, AlignItems, AlignSelf, AnimationFrame, AnimationPreset, Appearance,
        AspectRatio, BackfaceVisibility, BgAttachment, BgBlendMode, BgClip, BgColorKeyword,
        BgCoord, BgImageKind, BgOrigin, BgPositionPreset, BgRepeat, BgSize, BgSizeDim,
        BgSizePreset, BorderCollapse, BorderColorKeyword, BorderStyle, BoxDecorationBreak,
        BoxSizing, BreakEdge, BreakInside, Breakpoint, CaptionSide, CaretColor, Clear, ColorScheme,
        Columns, CompactShadow, ContentValue, Cursor, DecorationColor, Display, DropShadowPreset,
        FeatureFlags, FieldSizing, FlexDirection, FlexWrap, Float, FontFamily, FontSmoothing,
        FontStretch, FontStyle, FontVariantNumeric, FontWeight, ForcedColorAdjust,
        GradientDirection, GradientInterp, GridAutoFlow, GridLine, GridTemplate, GridTrack,
        GridTrackBound, Hyphens, InsetShadowPreset, IntoIss, Isolation, IssAspectRatio, IssBox,
        IssBoxDecoration, IssColor, IssColumns, IssContext, IssFlex, IssFloatFlow, IssGrid,
        IssHidden, IssImage, IssLength, IssList, IssOffset, IssRoundedClip, IssScrollable,
        IssStyle, IssSvg, IssTable, IssTableCaption, IssTableCell, IssTableRow, IssText, IssTheme,
        IssViewport, IssVisibility, JustifyContent, JustifyItems, JustifySelf, LetterSpacing,
        LineClamp, LineHeight, ListStyleImage, ListStylePosition, ListStyleType, MaskClip,
        MaskComposite, MaskMode, MaskOrigin, MaskRepeat, MaskStops, MaskType, MixBlendMode,
        ObjectFit, ObjectPosition, OptF32, OutlineColor, OutlineStyle, Overflow, OverflowWrap,
        OverscrollBehavior, PointerEvents, Position, Px, RadialExtent, RadialShape, Resize,
        ResolvedStyle, ScrollBehavior, ScrollSnapAlign, ScrollSnapStop, ScrollSnapStrictness,
        ScrollSnapType, ScrollbarColorPart, ScrollbarGutter, ScrollbarStyleSnapshot,
        ScrollbarWidth, ShadowColor, ShadowPreset, StateStyle, StepPosition, StyleRef, SvgFillRule,
        SvgLineCap, SvgLineJoin, SvgPaint, SvgScene, SvgShape, TableLayout, TextAlign,
        TextColorKeyword, TextDecorationLine, TextDecorationStyle, TextDecorationThickness,
        TextOverflow, TextShadowPreset, TextTransform, TextUnderlineOffset, TextWrap, TouchAction,
        TransformStyle, TransitionBehavior, TransitionProperty, TransitionTiming, TwExt, TwStyle,
        TwUnit, UserSelect, VariantBuilder, VariantKey, VerticalAlign, Visibility, WhiteSpace,
        WillChange, WordBreak, ZIndex,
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
        box_tw, button_tw, checkbox_tw, col_tw, columns_tw, cursor_to_iced_interaction,
        cursor_with_custom_to_iced_interaction, eval_animation, eval_animation_frame,
        eval_cubic_bezier, eval_steps, eval_timing, flex_tw, flow_tw, grid_tw, image_tw,
        inline_box_tw, input_tw, interpolate_styles, list_item_tw, list_tw, palette, row_tw,
        scroll_box_tw, scrollbar_gutter_insets, snap_offset_for_items, stack_tw, svg_handle_tw,
        svg_tw, table_caption_tw, table_cell_tw, table_header_cell_tw, table_row_tw, table_tw,
        table_with_caption_tw, text_tw, tw, tw_resolve, tw_responsive, tw_themed, AccentColor,
        AlignContent, AlignItems, AlignSelf, AnimationFrame, AnimationPreset, Appearance,
        AspectRatio, BackfaceVisibility, BgAttachment, BgBlendMode, BgClip, BgColorKeyword,
        BgCoord, BgImageKind, BgOrigin, BgPositionPreset, BgRepeat, BgSize, BgSizeDim,
        BgSizePreset, BorderCollapse, BorderColorKeyword, BorderStyle, BoxDecorationBreak,
        BoxSizing, BreakEdge, BreakInside, Breakpoint, CaptionSide, CaretColor, Clear, ColorScheme,
        Columns, CompactShadow, ContentValue, Cursor, DecorationColor, Display, DropShadowPreset,
        FeatureFlags, FieldSizing, FlexDirection, FlexWrap, Float, FontFamily, FontSmoothing,
        FontStretch, FontStyle, FontVariantNumeric, FontWeight, ForcedColorAdjust,
        GradientDirection, GradientInterp, GridAutoFlow, GridLine, GridTemplate, GridTrack,
        GridTrackBound, Hyphens, InsetShadowPreset, IntoIss, Isolation, IssAspectRatio, IssBox,
        IssBoxDecoration, IssColor, IssColumns, IssContext, IssFlex, IssFloatFlow, IssGrid,
        IssHidden, IssImage, IssLength, IssList, IssOffset, IssRoundedClip, IssScrollable,
        IssStyle, IssSvg, IssTable, IssTableCaption, IssTableCell, IssTableRow, IssText, IssTheme,
        IssViewport, IssVisibility, JustifyContent, JustifyItems, JustifySelf, LetterSpacing,
        LineClamp, LineHeight, ListStyleImage, ListStylePosition, ListStyleType, MaskClip,
        MaskComposite, MaskMode, MaskOrigin, MaskRepeat, MaskStops, MaskType, MixBlendMode,
        ObjectFit, ObjectPosition, OptF32, OutlineColor, OutlineStyle, Overflow, OverflowWrap,
        OverscrollBehavior, PointerEvents, Position, Px, RadialExtent, RadialShape, Resize,
        ResolvedStyle, ScrollBehavior, ScrollSnapAlign, ScrollSnapStop, ScrollSnapStrictness,
        ScrollSnapType, ScrollbarColorPart, ScrollbarGutter, ScrollbarStyleSnapshot,
        ScrollbarWidth, ShadowColor, ShadowPreset, StateStyle, StepPosition, StyleRef, SvgFillRule,
        SvgLineCap, SvgLineJoin, SvgPaint, SvgScene, SvgShape, TableLayout, TextAlign,
        TextColorKeyword, TextDecorationLine, TextDecorationStyle, TextDecorationThickness,
        TextOverflow, TextShadowPreset, TextTransform, TextUnderlineOffset, TextWrap, TouchAction,
        TransformStyle, TransitionBehavior, TransitionProperty, TransitionTiming, TwExt, TwStyle,
        TwUnit, UserSelect, VariantBuilder, VariantKey, VerticalAlign, Visibility, WhiteSpace,
        WillChange, WordBreak, ZIndex,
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
    corners_to_radius, current_child_clamp_radius, current_z_pass, IssAlignSnap,
    IssClipRadiusHook, IssStack,
};
use crate::flex_grid::FlexGridItemMeta;
use crate::iss_box::{IssBoxConfig, IssItemMeta, PosMode};
use crate::layout_m5::is_hidden_element;

/// Zero-copy input trait accepting 8-byte [`TwStyle`] (from [`tw!`]), `&IssStyle`, `IssStyle`,
/// [`StyleRef`], or dynamic `&str` without copying kilobytes by value.
pub trait IntoIss<'a> {
    fn into_iss(self) -> StyleRef<'a>;
}

impl<'a> IntoIss<'a> for TwStyle {
    #[inline]
    fn into_iss(self) -> StyleRef<'a> {
        StyleRef::Static(self.0)
    }
}

impl<'a> IntoIss<'a> for &TwStyle {
    #[inline]
    fn into_iss(self) -> StyleRef<'a> {
        StyleRef::Static(self.0)
    }
}

impl<'a> IntoIss<'a> for IssStyle {
    #[inline]
    fn into_iss(self) -> StyleRef<'a> {
        StyleRef::Owned(self)
    }
}

impl<'a> IntoIss<'a> for &'a IssStyle {
    #[inline]
    fn into_iss(self) -> StyleRef<'a> {
        StyleRef::Borrowed(self)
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
        match self {
            StyleRef::Static(c) => StyleRef::Static(c),
            StyleRef::Borrowed(s) => StyleRef::Borrowed(s),
            StyleRef::Owned(s) => StyleRef::Borrowed(s),
        }
    }
}

impl<'a> IntoIss<'a> for &str {
    #[inline]
    fn into_iss(self) -> StyleRef<'a> {
        match parse_classes(self) {
            Ok(style) => StyleRef::Owned(style),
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

/// Lightweight viewport + light/dark mode context for resolving responsive and themed styles
/// across an Iced `view()` tree without duplicating conditional style closures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IssViewport {
    pub width: f32,
    pub is_dark: bool,
}

impl IssViewport {
    #[inline]
    pub const fn new(width: f32) -> Self {
        Self { width, is_dark: false }
    }

    #[inline]
    pub const fn with_theme(width: f32, is_dark: bool) -> Self {
        Self { width, is_dark }
    }

    #[inline]
    pub const fn dark(width: f32) -> Self {
        Self { width, is_dark: true }
    }

    #[inline]
    pub const fn light(width: f32) -> Self {
        Self { width, is_dark: false }
    }

    #[inline]
    pub fn breakpoint(&self) -> Breakpoint {
        Breakpoint::from_width(self.width)
    }

    #[inline]
    pub const fn theme(&self) -> IssTheme {
        IssTheme::from_dark(self.is_dark)
    }

    /// Resolves responsive breakpoints and `dark:` overrides in **0 ns** for static styles without variants.
    #[inline]
    pub fn resolve<'s>(&self, classes: impl IntoIss<'s>) -> StyleRef<'s> {
        classes.into_iss().resolve(self.width, self.is_dark)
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

/// Extension trait adding `.tw(...)` styling to any Iced widget or [`Element`].
pub trait TwExt<'a, Message, Theme, Renderer>: Sized
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
{
    /// Wraps this widget in a styled Tailwind container.
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer>;
}

impl<'a, T, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer> for T
where
    T: Into<Element<'a, Message, Theme, Renderer>>,
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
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

#[inline]
fn user_padding(style: &StyleRef<'_>) -> Padding {
    let [t, r, b, l] = style.resolved_padding();
    Padding { top: t, right: r, bottom: b, left: l }
}

#[inline]
fn border_padding(style: &StyleRef<'_>) -> Padding {
    let [bt, br, bb, bl] = style.effective_border_widths();
    Padding { top: bt, right: br, bottom: bb, left: bl }
}

#[inline]
fn effective_padding(style: &StyleRef<'_>) -> Padding {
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
fn content_box_extra(style: &StyleRef<'_>) -> Size {
    if style.box_sizing() == Some(BoxSizing::Content) {
        let [pt, pr, pb, pl] = style.resolved_padding();
        let [bt, br, bb, bl] = style.effective_border_widths();
        Size::new(pl + pr + bl + br, pt + pb + bt + bb)
    } else {
        Size::ZERO
    }
}

#[inline]
fn is_out_of_flow_position(pos: Option<Position>) -> bool {
    matches!(pos, Some(Position::Absolute | Position::Fixed))
}

fn resolve_box_lengths(style: &StyleRef<'_>) -> (Length, Length, bool) {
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
fn resolve_border_color(style: &StyleRef<'_>) -> Color {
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

fn build_flex_grid_meta(style: &StyleRef<'_>) -> FlexGridItemMeta {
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
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }

    // Zero-overhead native Iced `Container` fast path when no custom container ISS features are active.
    let container_features = FeatureFlags(style.features().0 & FeatureFlags::CONTAINER_MASK);
    let eff_features = if align_x_override.is_none() && align_y_override.is_none() {
        container_features.without(FeatureFlags::HAS_ALIGN_SNAP)
    } else {
        container_features
    };

    let hover_state = if !style.variants().is_empty() {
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
        return c.into();
    }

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
        transform_arbitrary,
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
        cursor_custom: style.cursor_custom().map(str::to_owned),
        hover_cursor: hover_state.and_then(|hs| hs.cursor),
        hover_state: hover_state.map(Box::new),
        pointer_events: style.pointer_events(),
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

fn make_divider<'a, Message, Theme, Renderer>(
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
    wrap_in_styled_container(content.into(), &style, align_x, align_y, false, false)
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

fn row_tw_impl<'a, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    style: &StyleRef<'_>,
    force_iss_box: bool,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
{
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let children_vec: Vec<Element<'a, Message, Theme, Renderer>> = children
        .into_iter()
        .filter(|c| !is_hidden_element(c))
        .collect();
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
                        out.push(Space::with_width(Length::Fill).into());
                    } else if gap_x > 0.0 {
                        out.push(Space::with_width(Length::Fixed(gap_x)).into());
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
    );
    wrap_in_styled_container(flex.into(), style, None, None, false, force_iss_box)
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
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
{
    row_tw_impl(children, &classes.into_iss(), false)
}

fn col_tw_impl<'a, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    style: &StyleRef<'_>,
    force_iss_box: bool,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
{
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let children_vec: Vec<Element<'a, Message, Theme, Renderer>> = children
        .into_iter()
        .filter(|c| !is_hidden_element(c))
        .collect();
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
                        out.push(Space::with_height(Length::Fill).into());
                    } else if gap_y > 0.0 {
                        out.push(Space::with_height(Length::Fixed(gap_y)).into());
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
    );
    wrap_in_styled_container(flex.into(), style, None, None, false, force_iss_box)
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
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
{
    col_tw_impl(children, &classes.into_iss(), false)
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
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
{
    let style = classes.into_iss();
    match style.flex_direction() {
        Some(FlexDirection::Row | FlexDirection::RowReverse) => row_tw_impl(children, &style, false),
        _ => col_tw_impl(children, &style, false),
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
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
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
    wrap_in_styled_container(stack.into(), &style, None, None, true, true)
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
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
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
    wrap_in_styled_container(flow.into(), &style, None, None, false, false)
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
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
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
    let img = IssImage::new(handle.into(), fit, pos, img_opacity, inner_w, inner_h);
    wrap_in_styled_container(img.into(), &style, None, None, false, false)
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
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
{
    let style = classes.into_iss();
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let children_vec: Vec<Element<'a, Message, Theme, Renderer>> = children
        .into_iter()
        .filter(|c| !is_hidden_element(c))
        .collect();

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

    wrap_in_styled_container(grid.into(), &style, None, None, false, false)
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
    Renderer: iced::advanced::image::Renderer<Handle = iced_widget_image::Handle> + 'static,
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
    wrap_in_styled_container(multicol.into(), &style, None, None, false, false)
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
        background: None,
        cold_bg: None,
        cold_effects: None,
        cold_filters: style.cold_filters().copied(),
        cold_transforms: style.cold_transforms().copied(),
        transform_arbitrary: style.transform_arbitrary().map(str::to_owned),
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
        cursor_custom: style.cursor_custom().map(str::to_owned),
        hover_cursor: (!style.variants().is_empty())
            .then(|| style.hover_state().cursor)
            .flatten(),
        hover_state: (!style.variants().is_empty()).then(|| style.hover_state()).filter(|hs| !hs.is_empty()).map(Box::new),
        pointer_events: style.pointer_events(),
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
        },
    };
    IssBox::new(elem, cfg).into()
}

/// Creates a Tailwind-styled [`IssText`] widget (takes the zero-overhead native Iced `Text`
/// fast path when no extended typography features are active).
pub fn text_tw<'a, 's, Theme, Renderer>(
    content: impl text::IntoFragment<'a>,
    classes: impl IntoIss<'s>,
) -> IssText<'a, Theme, Renderer>
where
    Theme: text::Catalog + 'a,
    Theme::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font> + 'static,
{
    let style = classes.into_iss();
    IssText::from_style(content, &style)
}

/// Differential-testing helper forcing the `ExtendedText` path even for plain styles.
#[doc(hidden)]
pub fn text_tw_force_extended<'a, 's, Theme, Renderer>(
    content: impl text::IntoFragment<'a>,
    classes: impl IntoIss<'s>,
) -> IssText<'a, Theme, Renderer>
where
    Theme: text::Catalog + 'a,
    Theme::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font> + 'static,
{
    let style = classes.into_iss();
    IssText::from_style_forced_extended(content, &style)
}

/// Creates a Tailwind-styled list container (`ul` / `ol`) supporting `list-disc`, `list-decimal`,
/// `list-none`, `list-[...]`, `list-inside`, and `list-outside` markers matching Chromium.
pub fn list_tw<'a, 's, Message, Theme, Renderer>(
    items: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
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
    let items_vec: Vec<Element<'a, Message, Theme, Renderer>> = items
        .into_iter()
        .filter(|c| !is_hidden_element(c))
        .collect();
    let list_type = style.list_style_type().unwrap_or(ListStyleType::Disc);
    let custom_marker = style.list_style_type_custom().unwrap_or("").to_owned();
    let position = style
        .list_style_position()
        .unwrap_or(ListStylePosition::Outside);
    let font = resolve_iced_font(&style).unwrap_or(Font::DEFAULT);
    let font_size = style.font_size().unwrap_or(14.0);
    let line_height = match style.resolved_line_height() {
        Some(LineHeight::Absolute(px)) => px,
        Some(LineHeight::Relative(r)) => (font_size * r).round(),
        None => (font_size * 1.4).round(),
    };
    let marker_color = style.resolved_text_color(None).map(to_iced_color);
    let gap_y = style.gap_y().unwrap_or(0.0) + style.space_y().unwrap_or(0.0);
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
    let list = IssList::new(
        items_vec,
        list_type,
        custom_marker,
        position,
        font,
        font_size,
        line_height,
        marker_color,
        gap_y,
        inner_w,
        inner_h,
    );
    wrap_in_styled_container(list.into(), &style, None, None, false, false)
}

/// Creates a Tailwind-styled list item (`li`) for use inside [`list_tw`].
pub fn list_item_tw<'a, 's, Message, Theme, Renderer>(
    content: impl text::IntoFragment<'a>,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + text::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    <Theme as text::Catalog>::Class<'a>: From<text::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    let style = classes.into_iss();
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let txt: Element<'a, Message, Theme, Renderer> =
        IssText::from_style_list_item(content, &style).into();
    let needs_box = style.has_padding()
        || style.has_margin()
        || style.bg().is_some()
        || style.has_border()
        || style.has_border_radius();
    if needs_box {
        wrap_in_styled_container(txt, &style, None, None, false, false)
    } else {
        txt
    }
}

/// Compact `'static` `Copy` interactive snapshot captured by `button_tw` and `input_tw` closures.
#[derive(Clone, Copy)]
struct InteractiveSnapshot {
    bg: Option<IssColor>,
    text_color: Option<IssColor>,
    border_color: Option<IssColor>,
    base_bw: f32,
    border_radius: Option<[f32; 4]>,
    ring_color: Option<IssColor>,
    shadow: Option<ShadowPreset>,
    opacity: Option<f32>,
    caret_selection: Color,
    is_appearance_none: bool,
    hover: StateStyle,
    active: StateStyle,
    focus: StateStyle,
    disabled: StateStyle,
}

impl InteractiveSnapshot {
    fn from_style(style: &StyleRef<'_>) -> Self {
        let base_bw = style.uniform_border_width().unwrap_or_else(|| {
            let [t, r, b, l] = style.resolved_border_widths();
            t.max(r).max(b).max(l)
        });
        let has_variants = !style.variants().is_empty();
        let (hover, active, focus, disabled) = if has_variants {
            (
                style.hover_state(),
                style.active_state(),
                style.focus_state().merge(&style.focus_visible_state()),
                style.disabled_state(),
            )
        } else {
            (
                StateStyle::EMPTY,
                StateStyle::EMPTY,
                StateStyle::EMPTY,
                StateStyle::EMPTY,
            )
        };
        Self {
            bg: style.bg(),
            text_color: style.text_color(),
            border_color: style.border_color(),
            base_bw,
            border_radius: style.border_radius(),
            ring_color: style.ring_color(),
            shadow: style.shadow(),
            opacity: style.opacity(),
            caret_selection: crate::interactivity::resolve_caret_selection_tint(style),
            is_appearance_none: style.appearance() == Some(Appearance::None),
            hover,
            active,
            focus,
            disabled,
        }
    }

    fn resolved_bg(&self, st: Option<&StateStyle>) -> Option<IssColor> {
        let base = st.and_then(|s| s.bg).or(self.bg)?;
        let op = st.and_then(|s| s.opacity).or(self.opacity);
        Some(match op {
            Some(o) => base.with_opacity(o),
            None => base,
        })
    }

    fn resolved_text_color(&self, st: Option<&StateStyle>) -> Option<IssColor> {
        let base = st.and_then(|s| s.text_color).or(self.text_color)?;
        let op = st.and_then(|s| s.opacity).or(self.opacity);
        Some(match op {
            Some(o) => base.with_opacity(o),
            None => base,
        })
    }

    fn resolved_border_color(&self, st: Option<&StateStyle>) -> Option<IssColor> {
        let base = st.and_then(|s| s.border_color).or(self.border_color)?;
        let op = st.and_then(|s| s.opacity).or(self.opacity);
        Some(match op {
            Some(o) => base.with_opacity(o),
            None => base,
        })
    }

    fn resolved_ring_color(&self, st: Option<&StateStyle>) -> IssColor {
        let base = st
            .and_then(|s| s.ring_color)
            .or(self.ring_color)
            .unwrap_or(DEFAULT_RING_COLOR);
        let op = st.and_then(|s| s.opacity).or(self.opacity);
        match op {
            Some(o) => base.with_opacity(o),
            None => base,
        }
    }

    fn button_style(&self, status: button::Status) -> button::Style {
        let active_overlay = self.hover.merge(&self.active);
        let state_opt: Option<&StateStyle> = match status {
            button::Status::Active => None,
            button::Status::Hovered => Some(&self.hover),
            button::Status::Pressed => Some(&active_overlay),
            button::Status::Disabled => Some(&self.disabled),
        };
        let opacity = state_opt.and_then(|s| s.opacity).or(self.opacity);
        let background = self
            .resolved_bg(state_opt)
            .map(|c| Background::Color(to_iced_color(c)));

        let text_color = self
            .resolved_text_color(state_opt)
            .map(to_iced_color)
            .unwrap_or_else(|| {
                let mut c = Color::WHITE;
                if let Some(op) = opacity {
                    c.a *= op.clamp(0.0, 1.0);
                }
                c
            });

        let bw = state_opt.and_then(|s| s.border_width).unwrap_or(self.base_bw);
        let border_color = if bw > 0.0 {
            let c = self.resolved_border_color(state_opt).unwrap_or_else(|| {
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
            .or(self.border_radius)
            .unwrap_or([0.0; 4]);

        let shadow = state_opt
            .and_then(|s| s.shadow)
            .or(self.shadow)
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

    fn input_style(&self, status: text_input::Status) -> text_input::Style {
        let state_opt: Option<&StateStyle> = match status {
            text_input::Status::Active => None,
            text_input::Status::Hovered => Some(&self.hover),
            text_input::Status::Focused => Some(&self.focus),
            text_input::Status::Disabled => Some(&self.disabled),
        };
        let opacity = state_opt.and_then(|s| s.opacity).or(self.opacity);
        let background = self
            .resolved_bg(state_opt)
            .map(|c| Background::Color(to_iced_color(c)))
            .unwrap_or(Background::Color(Color::TRANSPARENT));

        let value = self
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

        let mut bw = state_opt.and_then(|s| s.border_width).unwrap_or(self.base_bw);
        let mut border_color = if bw > 0.0 {
            let c = self.resolved_border_color(state_opt).unwrap_or_else(|| {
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
                border_color = to_iced_color(self.resolved_ring_color(state_opt));
            }
        }

        let radius = state_opt
            .and_then(|s| s.border_radius)
            .or(self.border_radius)
            .unwrap_or([0.0; 4]);

        let selection = match state_opt.and_then(|s| s.caret_color) {
            Some(CaretColor::Color(c)) => {
                let mut col = to_iced_color(c);
                col.a = (col.a * 0.35).clamp(0.15, 0.65);
                col
            }
            _ => self.caret_selection,
        };
        if self.is_appearance_none && bw == 0.0 {
            border_color = Color::TRANSPARENT;
        }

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
}

/// Creates a Tailwind-styled [`Button`] with full `hover:*`, `active:*`, and `disabled:*` states.
pub fn button_tw<'a, 's, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> Button<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: button::Catalog + 'a,
    Theme::Class<'a>: From<button::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::Renderer + 'a,
{
    let style = classes.into_iss();
    let (width, height, _) = resolve_box_lengths(&style);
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
    let inner: Element<'a, Message, Theme, Renderer> = if align_x.is_some() || align_y.is_some() {
        IssAlignSnap::new(content.into(), align_x, align_y).into()
    } else {
        content.into()
    };

    let snap = InteractiveSnapshot::from_style(&style);
    Button::new(inner)
        .padding(effective_padding(&style))
        .width(width)
        .height(height)
        .style(move |_theme: &Theme, status| snap.button_style(status))
}

/// Creates a Tailwind-styled [`TextInput`] with full `hover:*`, `focus:*`, and `disabled:*` states.
pub fn input_tw<'a, 's, Message, Theme, Renderer>(
    placeholder: &str,
    value: &str,
    classes: impl IntoIss<'s>,
) -> TextInput<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: text_input::Catalog + 'a,
    Theme::Class<'a>: From<text_input::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font> + 'a,
{
    let style = classes.into_iss();
    let (mut width, _, _) = resolve_box_lengths(&style);
    if style.effective_width().is_none() && style.field_sizing() == Some(FieldSizing::Content) {
        width = Length::Shrink;
    }

    let mut pad = effective_padding(&style);
    if let Some(IssLength::Px(target_h)) = style.height() {
        if style.pad_top().is_none() && style.pad_bottom().is_none() {
            let font_sz = style.font_size().unwrap_or(16.0);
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

    let snap = InteractiveSnapshot::from_style(&style);
    let mut input = TextInput::new(placeholder, value)
        .width(width)
        .padding(pad)
        .style(move |_theme: &Theme, status| snap.input_style(status));

    if let Some(sz) = style.font_size() {
        input = input.size(sz);
    }
    if let Some(lh) = style.resolved_line_height() {
        input = input.line_height(to_iced_line_height(lh));
    }
    if let Some(font) = resolve_iced_font(&style) {
        input = input.font(font);
    }
    if let Some(align) = style.text_align() {
        input = input.align_x(crate::typography::resolve_horizontal_align(Some(align)));
    }

    input
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMPILE_TIME_CARD: TwStyle = tw!(
        "p-4 bg-zinc-900 border border-zinc-700 rounded-xl shadow-md \
         hover:bg-zinc-800 active:bg-zinc-700 focus:border-[#F5E027] disabled:opacity-50"
    );

    const COMPILE_TIME_M2: TwStyle = tw!(
        "m-2 mx-auto grid grid-cols-3 gap-3 overflow-hidden ring-2 ring-amber-400 \
         divide-y divide-zinc-800 text-sm leading-tight font-mono truncate"
    );

    const COMPILE_TIME_M3: TwStyle = tw!(
        "relative w-full p-3 border-b border-l-2 border-zinc-200 rounded-t-2xl rounded-br-lg \
         bg-white text-zinc-900 sm:p-4 md:w-[280px] lg:w-[320px] \
         dark:bg-zinc-900 dark:text-zinc-100 dark:border-zinc-800 dark:hover:bg-zinc-800"
    );

    const COMPILE_TIME_M4: TwStyle = tw!(
        "w-40 aspect-video columns-3 break-before-column break-after-avoid \
         break-inside-avoid-column box-decoration-clone"
    );

    const COMPILE_TIME_M5: TwStyle = tw!(
        "box-content inline-block invisible float-left clear-both isolate \
         object-cover object-top-left overflow-x-clip overscroll-contain \
         fixed top-1/2 left-1/2 -z-10"
    );

    const COMPILE_TIME_M6: TwStyle = tw!(
        "flex-row-reverse flex-wrap-reverse basis-1/3 flex-auto grow-2 shrink-0 -order-1 \
         grid-cols-4 grid-rows-3 col-span-2 row-start-1 row-end-3 grid-flow-dense \
         auto-cols-fr auto-rows-[48px] justify-evenly justify-items-center justify-self-end \
         content-between items-stretch self-center place-items-center place-self-stretch"
    );

    #[test]
    fn compile_time_tw_matches_runtime_parser_and_typed_builder() {
        assert_eq!(core::mem::size_of::<TwStyle>(), 8);
        assert_eq!(COMPILE_TIME_CARD.features(), FeatureFlags::NONE);

        let runtime = parse_classes(
            "p-4 bg-zinc-900 border border-zinc-700 rounded-xl shadow-md \
             hover:bg-zinc-800 active:bg-zinc-700 focus:border-[#F5E027] disabled:opacity-50",
        )
        .unwrap();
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
        assert!(matches!(COMPILE_TIME_CARD.resolve(800.0, true), StyleRef::Static(_)));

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
        assert_eq!(resolved.width(), Some(IssLength::Px(280.0)));
        assert_eq!(resolved.bg(), Some(palette::ZINC_900));
        assert_eq!(resolved.hover_state().bg, Some(palette::ZINC_800));
        assert_eq!(
            tw_responsive(COMPILE_TIME_M3, 1024.0).width(),
            Some(IssLength::Px(320.0))
        );

        let mixed = COMPILE_TIME_CARD.mix(tw!("bg-amber-400"));
        assert_eq!(mixed.get_bg(), Some(palette::AMBER_400));
        assert_eq!(mixed.pad_top(), Some(16.0));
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
            iced::widget::text("Typed surface").tw(&s)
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
        let snap = InteractiveSnapshot::from_style(&COMPILE_TIME_CARD.as_style_ref());
        let idle = snap.button_style(button::Status::Active);
        let hovered = snap.button_style(button::Status::Hovered);
        let pressed = snap.button_style(button::Status::Pressed);
        let disabled = snap.button_style(button::Status::Disabled);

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

        let focused = snap.input_style(text_input::Status::Focused);
        assert_eq!(
            focused.border.color,
            to_iced_color(IssColor::from_hex_u32(0xf5e027))
        );

        let glass_in = tw!("glass-input-dark");
        let glass_snap = InteractiveSnapshot::from_style(&glass_in.as_style_ref());
        let glass_focused = glass_snap.input_style(text_input::Status::Focused);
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

    const COMPILE_TIME_M8: TwStyle = tw!(
        "inline-48 block-16 ps-4 pe-3 -mt-2 font-serif italic tracking-wide underline decoration-wavy decoration-amber-400 underline-offset-4 uppercase tabular-nums line-clamp-2"
    );

    #[test]
    fn milestone8_compile_time_macro_and_text_fast_path() {
        let s = COMPILE_TIME_M8.as_style_ref();
        assert_eq!(s.inline_size(), Some(IssLength::Px(192.0)));
        assert_eq!(s.block_size(), Some(IssLength::Px(64.0)));
        assert_eq!(s.pad_left(), Some(16.0));
        assert_eq!(s.pad_right(), Some(12.0));
        assert_eq!(s.margin_top(), Some(-8.0));

        let plain = text_tw::<iced::Theme, iced::Renderer>(
            "Plain fast-path text",
            tw!("text-sm font-bold font-mono text-white leading-6"),
        );
        assert!(plain.is_fast_path(), "Plain text_tw must stay on native Iced Text fast path");

        let styled = text_tw::<iced::Theme, iced::Renderer>(
            "Extended decorated text",
            tw!("text-sm underline decoration-wavy tracking-wide"),
        );
        assert!(
            !styled.is_fast_path(),
            "Decorated/tracked text_tw must dispatch to ExtendedText"
        );

        let _list: Element<'_, (), iced::Theme, iced::Renderer> = list_tw(
            [
                list_item_tw("First item", tw!("text-xs text-zinc-200")),
                list_item_tw("Second item", tw!("text-xs text-zinc-200")),
            ],
            tw!("list-disc list-outside pl-5 text-zinc-200"),
        );
    }

    const COMPILE_TIME_M9_BG: TwStyle = tw!(
        "bg-linear-to-br/oklab from-indigo-500 from-10% via-sky-500 via-50% to-emerald-500 to-90% \
         bg-clip-padding bg-origin-content bg-center bg-no-repeat bg-cover bg-fixed"
    );

    const COMPILE_TIME_M9_BORDERS: TwStyle = tw!(
        "rounded-4xl rounded-ss-lg border-4 border-dashed border-t-rose-500 border-r-sky-500 \
         border-b-emerald-500 border-l-amber-400 outline-2 outline-dotted outline-cyan-400 \
         outline-offset-4 divide-y-2 divide-dashed divide-zinc-700"
    );

    #[test]
    fn milestone9_compile_time_macro_and_typed_builder_parity() {
        let typed_bg = IssStyle::new()
            .bg_linear_to_br()
            .bg_interp(GradientInterp::Oklab)
            .from_color(palette::INDIGO_500)
            .from_pct(10.0)
            .via_color(palette::SKY_500)
            .via_pct(50.0)
            .to_color(palette::EMERALD_500)
            .to_pct(90.0)
            .bg_clip_padding()
            .bg_origin_content()
            .bg_center()
            .bg_no_repeat()
            .bg_cover()
            .bg_fixed();
        assert_eq!(COMPILE_TIME_M9_BG, typed_bg);
        assert!((COMPILE_TIME_M9_BG.features().0 & FeatureFlags::HAS_BG_EFFECTS.0) != 0);
        assert!((COMPILE_TIME_M9_BG.features().0 & FeatureFlags::HAS_BORDER_OUTLINE.0) == 0);

        let typed_borders = IssStyle::new()
            .rounded_4xl()
            .rounded_ss_lg()
            .border_4()
            .border_dashed()
            .border_t_color(palette::ROSE_500)
            .border_r_color(palette::SKY_500)
            .border_b_color(palette::EMERALD_500)
            .border_l_color(palette::AMBER_400)
            .outline_2()
            .outline_dotted()
            .outline_color(palette::CYAN_400)
            .outline_offset_4()
            .divide_y_2()
            .divide_dashed()
            .divide_color(palette::ZINC_700);
        assert_eq!(COMPILE_TIME_M9_BORDERS, typed_borders);
        assert!((COMPILE_TIME_M9_BORDERS.features().0 & FeatureFlags::HAS_BORDER_OUTLINE.0) != 0);
        assert!((COMPILE_TIME_M9_BORDERS.features().0 & FeatureFlags::HAS_BG_EFFECTS.0) == 0);

        // Fast-path preservation: plain border + solid bg keeps FeatureFlags::NONE
        let plain = tw!("p-4 bg-zinc-900 border border-zinc-700 rounded-xl");
        assert_eq!(plain.features(), FeatureFlags::NONE);

        // Widgets build cleanly with default iced::Renderer
        let _grad_card: Element<'_, (), iced::Theme, iced::Renderer> =
            box_tw(Space::new(80, 40), COMPILE_TIME_M9_BG);
        let _border_card: Element<'_, (), iced::Theme, iced::Renderer> =
            box_tw(Space::new(80, 40), COMPILE_TIME_M9_BORDERS);

        // Milestone 9.opt: `bg-clip-text` dispatches to ExtendedText while plain text stays fast-path
        let plain_label: IssText<'_, iced::Theme, iced::Renderer> =
            text_tw("Plain", tw!("text-sm font-semibold text-white"));
        assert!(plain_label.is_fast_path());
        let clip_label: IssText<'_, iced::Theme, iced::Renderer> = text_tw(
            "Gradient Heading",
            tw!("text-xl font-bold bg-linear-to-r from-pink-500 to-violet-500 bg-clip-text text-transparent"),
        );
        assert!(!clip_label.is_fast_path());
        let _clip_el: Element<'_, (), iced::Theme, iced::Renderer> = clip_label.into();

        // Milestone 9.opt: tw!() vs typed builder parity for /increasing, /decreasing, bg-[position:...], outline-hidden
        let m9_opt_macro = tw!(
            "bg-conic/decreasing from-violet-700 via-lime-300 to-violet-700 bg-[position:10px_20px] outline-hidden outline-offset-4"
        );
        let m9_opt_typed = IssStyle::new()
            .bg_conic()
            .bg_interp_decreasing()
            .from_color(palette::VIOLET_700)
            .via_color(palette::LIME_300)
            .to_color(palette::VIOLET_700)
            .bg_position(BgCoord::Px(10.0), BgCoord::Px(20.0))
            .outline_hidden()
            .outline_offset_4();
        assert_eq!(m9_opt_macro, m9_opt_typed);
    }

    const COMPILE_TIME_M10_SHADOWS: TwStyle = tw!(
        "shadow-lg shadow-sky-500/50 inset-shadow-sm inset-shadow-indigo-500/40 \
         inset-ring-2 inset-ring-amber-400 text-shadow-md text-shadow-rose-500/50"
    );

    const COMPILE_TIME_M10_BLEND_MASK: TwStyle = tw!(
        "bg-zinc-900 bg-linear-to-r from-sky-500 to-rose-500 bg-blend-multiply \
         mix-blend-screen opacity-75 mask-x-from-70% mask-clip-padding mask-luminance \
         mask-no-repeat mask-center mask-size-[48px_48px]"
    );

    #[test]
    fn milestone10_compile_time_macro_and_typed_builder_parity() {
        assert!(core::mem::size_of::<ColdEffects>() <= 128);
        assert_eq!(core::mem::size_of::<TwStyle>(), 8);

        let typed_shadows = IssStyle::new()
            .shadow_lg()
            .shadow_color(palette::SKY_500.with_opacity(0.5))
            .inset_shadow_sm()
            .inset_shadow_color(palette::INDIGO_500.with_opacity(0.4))
            .inset_ring_2()
            .inset_ring_color(palette::AMBER_400)
            .text_shadow_md()
            .text_shadow_color(palette::ROSE_500.with_opacity(0.5));
        assert_eq!(COMPILE_TIME_M10_SHADOWS, typed_shadows);
        assert!(COMPILE_TIME_M10_SHADOWS.features().contains(FeatureFlags::HAS_EFFECTS));
        assert!(COMPILE_TIME_M10_SHADOWS
            .features()
            .contains(FeatureFlags::HAS_EXTENDED_TYPOGRAPHY));

        let typed_blend_mask = IssStyle::new()
            .bg(palette::ZINC_900)
            .bg_linear_to_r()
            .from_color(palette::SKY_500)
            .to_color(palette::ROSE_500)
            .bg_blend_multiply()
            .mix_blend_screen()
            .opacity(75)
            .mask_x_from_pct(70.0)
            .mask_clip_padding()
            .mask_luminance()
            .mask_no_repeat()
            .mask_center()
            .mask_size_px(48, 48);
        assert_eq!(COMPILE_TIME_M10_BLEND_MASK, typed_blend_mask);

        // Plain black shadow stays on FeatureFlags::NONE native fast path
        let plain_shadow = tw!("p-4 bg-zinc-900 rounded-xl shadow-md");
        assert_eq!(plain_shadow.features(), FeatureFlags::NONE);

        // Text shadow dispatches to ExtendedText; plain text remains fast-path
        let plain_txt: IssText<'_, iced::Theme, iced::Renderer> =
            text_tw("Plain", tw!("text-sm text-white"));
        assert!(plain_txt.is_fast_path());
        let shadowed_txt: IssText<'_, iced::Theme, iced::Renderer> =
            text_tw("Shadowed", tw!("text-sm text-white text-shadow-md"));
        assert!(!shadowed_txt.is_fast_path());

        let _fx_card: Element<'_, (), iced::Theme, iced::Renderer> =
            box_tw(shadowed_txt, COMPILE_TIME_M10_SHADOWS);
        let _mask_card: Element<'_, (), iced::Theme, iced::Renderer> =
            box_tw(Space::new(64, 40), COMPILE_TIME_M10_BLEND_MASK);
    }

    #[test]
    fn milestone10_opt_non_tiny_skia_wgpu_fallback_safety() {
        use iced::advanced::image as adv_image;
        use iced::advanced::layout;
        use iced::advanced::renderer as adv_renderer;
        use iced::advanced::widget::Tree;
        use iced::{mouse, Background, Point, Rectangle, Size, Transformation};

        #[derive(Default)]
        struct MockWgpuLikeRenderer {
            quads: usize,
            images: usize,
        }

        impl adv_renderer::Renderer for MockWgpuLikeRenderer {
            fn start_layer(&mut self, _bounds: Rectangle) {}
            fn end_layer(&mut self) {}
            fn start_transformation(&mut self, _transformation: Transformation) {}
            fn end_transformation(&mut self) {}
            fn fill_quad(&mut self, _quad: adv_renderer::Quad, _background: impl Into<Background>) {
                self.quads += 1;
            }
            fn clear(&mut self) {}
        }

        impl adv_image::Renderer for MockWgpuLikeRenderer {
            type Handle = iced_widget_image::Handle;
            fn measure_image(&self, _handle: &Self::Handle) -> Size<u32> {
                Size::new(16, 16)
            }
            fn draw_image(&mut self, _image: adv_image::Image<Self::Handle>, _bounds: Rectangle) {
                self.images += 1;
            }
        }

        let draw_box = |tw_style: TwStyle| -> (usize, usize) {
            let elem: Element<'_, (), iced::Theme, MockWgpuLikeRenderer> =
                box_tw(Space::new(40, 24), tw_style);
            let mut tree = Tree::new(&elem);
            let mut renderer = MockWgpuLikeRenderer::default();
            let limits = layout::Limits::new(Size::ZERO, Size::new(200.0, 200.0));
            let node = elem.as_widget().layout(&mut tree, &renderer, &limits);
            let vp = Rectangle::new(Point::ORIGIN, Size::new(200.0, 200.0));
            elem.as_widget().draw(
                &tree,
                &mut renderer,
                &iced::Theme::Dark,
                &adv_renderer::Style {
                    text_color: Color::from_rgb(0.2, 0.6, 1.0),
                },
                layout::Layout::new(&node),
                mouse::Cursor::Unavailable,
                &vp,
            );
            (renderer.quads, renderer.images)
        };

        // 1. `opacity-0` hides the entire subtree cleanly on wgpu/non-tiny-skia too (0 draws)
        assert_eq!(draw_box(tw!("w-16 h-10 bg-sky-500 rounded-lg opacity-0")), (0, 0));

        // 2. `opacity-50`, colored outer shadow, inset shadow, inset-ring (inheriting currentColor),
        //    mix-blend-mode, and mask-* all degrade gracefully with 0 panics and visible draws!
        let (q_op, i_op) = draw_box(tw!("w-16 h-10 bg-sky-500 rounded-lg opacity-50"));
        assert!(q_op + i_op > 0, "opacity-50 fallback must still render visible content");

        let (q_sh, i_sh) = draw_box(tw!(
            "w-16 h-10 bg-white rounded-lg shadow-lg shadow-sky-500/50 inset-shadow-sm inset-ring-2"
        ));
        assert!(q_sh >= 2 && i_sh >= 2, "shadows & inset-ring must render on non-tiny-skia");

        let (q_bm, i_bm) = draw_box(tw!(
            "w-16 h-10 bg-sky-500 rounded-lg mix-blend-multiply mask-b-from-50%"
        ));
        assert!(q_bm + i_bm > 0, "mix-blend/mask fallback must remain visible without panicking");

        // 3. M11 element filters & frosted-glass backdrop filters degrade gracefully on non-tiny-skia (`wgpu`)
        let (q_fi, i_fi) = draw_box(tw!(
            "w-16 h-10 bg-sky-500 rounded-lg blur-sm brightness-125 drop-shadow-lg drop-shadow-sky-500/60"
        ));
        assert!(q_fi + i_fi > 0, "element filter fallback must remain visible without panicking");

        let (q_bd, i_bd) = draw_box(tw!(
            "w-16 h-10 bg-white/20 border border-white/30 rounded-xl backdrop-blur-md backdrop-saturate-150"
        ));
        assert!(q_bd + i_bd > 0, "backdrop-filter fallback must remain visible without panicking");

        // 4. Compile-time `tw!()` stores arbitrary >96B filter string losslessly in 16B `ColdTextStrings::Static`
        const LONG_FILTER: TwStyle = tw!(
            "filter-[url(#compile-time-rodata-svg-filter-name-exceeding-the-legacy-96-byte-inline-buffer-cap-for-m11-opt)]"
        );
        assert_eq!(
            LONG_FILTER.as_style_ref().filter_arbitrary(),
            Some("url(#compile-time-rodata-svg-filter-name-exceeding-the-legacy-96-byte-inline-buffer-cap-for-m11-opt)")
        );

        // 5. M12 transforms & zoom on non-tiny-skia (`wgpu`):
        //    - `rotate-y-180 backface-hidden` culls cleanly to (0, 0) on ALL backends
        //    - `-scale-x-100 backface-hidden` stays visible (Chromium/W3C 2D mirror behavior!)
        //    - 2D/3D transforms + `zoom-125` degrade gracefully with 0 panics and visible content
        assert_eq!(
            draw_box(tw!("w-16 h-10 bg-sky-500 rounded-lg rotate-y-180 backface-hidden")),
            (0, 0),
            "rotate-y-180 backface-hidden must cull even on wgpu"
        );
        let (q_flip, i_flip) = draw_box(tw!(
            "w-16 h-10 bg-sky-500 rounded-lg -scale-x-100 backface-hidden"
        ));
        assert!(
            q_flip + i_flip > 0,
            "-scale-x-100 backface-hidden must remain visible on wgpu"
        );
        let (q_tr, i_tr) = draw_box(tw!(
            "w-16 h-10 bg-sky-500 rounded-lg rotate-12 scale-110 zoom-125"
        ));
        assert!(
            q_tr + i_tr > 0,
            "transforms + zoom fallback must remain visible on wgpu without panicking"
        );
    }

    #[test]
    fn milestone12_compile_time_macro_and_typed_builder_parity() {
        const TW_M12: TwStyle = tw!(
            "table-fixed border-separate border-spacing-x-3 border-spacing-y-1 caption-bottom \
             perspective-near perspective-origin-[25%_50%] transform-3d backface-hidden \
             translate-x-4 rotate-12 rotate-x-30 -scale-x-100 skew-x-6 origin-[10px_20px_5px] zoom-125 \
             sm:origin-[33%_75%] md:rotate-none dark:scale-none md:dark:zoom-normal"
        );
        let runtime = parse_classes(
            "table-fixed border-separate border-spacing-x-3 border-spacing-y-1 caption-bottom \
             perspective-near perspective-origin-[25%_50%] transform-3d backface-hidden \
             translate-x-4 rotate-12 rotate-x-30 -scale-x-100 skew-x-6 origin-[10px_20px_5px] zoom-125 \
             sm:origin-[33%_75%] md:rotate-none dark:scale-none md:dark:zoom-normal",
        )
        .unwrap();
        let typed_s = IssStyle::new()
            .table_fixed()
            .border_separate()
            .border_spacing_x(3)
            .border_spacing_y(1)
            .caption_bottom()
            .perspective_near()
            .perspective_origin(BgCoord::Percent(25.0), BgCoord::Percent(50.0))
            .transform_3d()
            .backface_hidden()
            .translate_x(4)
            .rotate(12)
            .rotate_x(30)
            .scale_x(-100)
            .skew_x(6)
            .origin_3d(BgCoord::Px(10.0), BgCoord::Px(20.0), 5.0)
            .zoom(125)
            .sm(|s| s.origin(BgCoord::Percent(33.0), BgCoord::Percent(75.0)))
            .md(|s| s.rotate_none())
            .dark(|s| s.scale_none())
            .variant(VariantKey::MD.union(VariantKey::DARK), |s| s.zoom_normal());

        assert_eq!(TW_M12.into_iss().to_owned(), runtime);
        assert_eq!(runtime, typed_s);
        let r_md_dark_tw = TW_M12.resolve(800.0, true);
        let r_md_dark_typed = typed_s.resolve(800.0, true);
        assert_eq!(r_md_dark_tw.to_owned(), r_md_dark_typed);
        assert_eq!(r_md_dark_tw.origin_z(), None);
        assert!(r_md_dark_tw.rotate_none());
        assert!(r_md_dark_tw.scale_none());
        assert!(r_md_dark_tw.zoom_normal());
    }

    #[test]
    fn milestone13_macro_animations_transitions_svg_and_a11y() {
        // 1. Compile-time tw!() == parse_classes == typed builders across Sections 11, 14, 15
        const TW_M13: TwStyle = tw!(
            "transition-all transition-discrete duration-400 ease-in-out delay-100 animate-spin \
             fill-amber-400/70 stroke-emerald-500 stroke-[3px] forced-color-adjust-none sr-only \
             sm:not-sr-only md:transition-none dark:animate-none dark:fill-none dark:stroke-none"
        );
        let runtime = parse_classes(
            "transition-all transition-discrete duration-400 ease-in-out delay-100 animate-spin \
             fill-amber-400/70 stroke-emerald-500 stroke-[3px] forced-color-adjust-none sr-only \
             sm:not-sr-only md:transition-none dark:animate-none dark:fill-none dark:stroke-none",
        )
        .unwrap();
        let typed_s = IssStyle::new()
            .transition_all()
            .transition_discrete()
            .duration(400)
            .ease_in_out()
            .delay_100()
            .animate_spin()
            .fill(palette::AMBER_400.alpha(70))
            .stroke(palette::EMERALD_500)
            .stroke_width_px(3)
            .forced_color_adjust_none()
            .sr_only()
            .sm(|s| s.not_sr_only())
            .md(|s| s.transition_none())
            .dark(|s| s.animate_none().fill_none().stroke_none());
        assert_eq!(TW_M13.into_iss().into_owned(), runtime);
        assert_eq!(runtime, typed_s);

        // 2. Cubic-bezier & steps math checks
        assert!((eval_cubic_bezier(0.4, 0.0, 0.2, 1.0, 0.0) - 0.0).abs() < 1e-6);
        assert!((eval_cubic_bezier(0.4, 0.0, 0.2, 1.0, 1.0) - 1.0).abs() < 1e-6);
        let mid_eio = eval_cubic_bezier(0.4, 0.0, 0.2, 1.0, 0.5);
        assert!(mid_eio > 0.7 && mid_eio < 0.85, "ease-in-out(0.5) should be ~0.80, got {mid_eio}");
        assert!((eval_steps(4, StepPosition::JumpEnd, 0.3) - 0.25).abs() < 1e-5);
        assert!((eval_steps(4, StepPosition::JumpStart, 0.3) - 0.5).abs() < 1e-5);

        // 3. Keyframe evaluations (spin, pulse, ping, bounce) + IssContext::with_animation_time
        let ctx_spin = IssContext::new(480.0).with_animation_time(0.25);
        let spun = ctx_spin.resolve(tw!("w-10 h-10 bg-sky-500 animate-spin"));
        assert!((spun.rotate().unwrap() - 90.0).abs() < 0.1);

        let pulsed = eval_animation(tw!("w-10 h-10 bg-sky-500 animate-pulse"), 1.0);
        assert!((pulsed.get_opacity().unwrap() - 0.5).abs() < 0.01);

        let pinged = eval_animation(tw!("w-10 h-10 bg-sky-500 animate-ping"), 0.75);
        assert!((pinged.get_scale_x().unwrap() - 2.0).abs() < 0.01);
        assert!(pinged.get_opacity().unwrap() < 0.01);

        let bounced = eval_animation(tw!("w-10 h-10 bg-sky-500 animate-bounce"), 0.0);
        assert_eq!(bounced.get_translate_y(), Some(BgCoord::Percent(-25.0)));
        let bounced_mid = eval_animation(tw!("w-10 h-10 bg-sky-500 animate-bounce"), 0.5);
        assert_eq!(bounced_mid.get_translate_y(), Some(BgCoord::Percent(0.0)));

        // 4. Transition interpolation honors duration, delay, ease, and transition-property
        let from_s = tw!("w-16 h-10 bg-sky-500 opacity-100 transition-all duration-400 ease-in-out");
        let to_s = tw!("w-32 h-10 bg-emerald-500 opacity-50 transition-all duration-400 ease-in-out");
        let mid_s = interpolate_styles(from_s, to_s, 200.0);
        assert!(matches!(mid_s.width(), Some(IssLength::Px(w)) if w > 100.0 && w < 125.0));
        assert!(mid_s.get_opacity().unwrap() < 0.7 && mid_s.get_opacity().unwrap() > 0.52);

        // `transition-colors` must NOT interpolate width
        let from_c = tw!("w-16 bg-sky-500 transition-colors duration-400 ease-linear");
        let to_c = tw!("w-32 bg-emerald-500 transition-colors duration-400 ease-linear");
        let mid_c = interpolate_styles(from_c, to_c, 200.0);
        assert_eq!(mid_c.width(), Some(IssLength::Px(128.0)));
        assert_ne!(mid_c.get_bg(), from_c.bg());
        assert_ne!(mid_c.get_bg(), to_c.bg());

        // 5. Simple widgets remain on FeatureFlags::NONE fast path when using transition-* / forced-color-adjust-*
        assert_eq!(
            tw!("p-4 bg-zinc-900 rounded-xl transition duration-300 ease-out forced-color-adjust-none")
                .features(),
            FeatureFlags::NONE
        );
    }

    #[test]
    fn milestone13_opt_transition_defaults_fast_paths_and_cold_isolation() {
        // 1. Tailwind v4 default 150ms duration + cubic-bezier(0.4, 0, 0.2, 1) when only `transition` is specified
        let from_def = tw!("opacity-0 transition");
        let to_def = tw!("opacity-100 transition");
        let mid_def = interpolate_styles(from_def, to_def, 75.0);
        let expected_eio = eval_cubic_bezier(0.4, 0.0, 0.2, 1.0, 0.5);
        assert!(
            (mid_def.get_opacity().unwrap() - expected_eio).abs() < 1e-4,
            "default transition must use 150ms + cubic-bezier(0.4, 0, 0.2, 1)"
        );

        // 2. Non-transition ColdMotionSvg fields on `to` (e.g. `fill-emerald-500`) must NOT shadow `from`'s transition
        let from_svg = tw!("fill-sky-500 transition-colors duration-400 ease-linear");
        let to_svg = tw!("fill-emerald-500");
        let mid_svg = interpolate_styles(from_svg, to_svg, 200.0);
        assert_ne!(mid_svg.get_svg_fill(), from_svg.into_iss().svg_fill());
        assert_ne!(mid_svg.get_svg_fill(), to_svg.into_iss().svg_fill());

        // 3. `duration-initial` and `transition-none` snap immediately
        let from_init = tw!("opacity-0 transition duration-initial");
        let to_init = tw!("opacity-100 transition duration-initial");
        assert_eq!(interpolate_styles(from_init, to_init, 10.0).get_opacity(), Some(1.0));

        let from_none = tw!("opacity-0 transition-none duration-500");
        let to_none = tw!("opacity-100 transition-none duration-500");
        assert_eq!(interpolate_styles(from_none, to_none, 250.0).get_opacity(), Some(1.0));

        // 4. Linear 0-iteration fast paths in eval_cubic_bezier
        for &t in &[0.0_f32, 0.125, 0.5, 0.875, 1.0] {
            assert!((eval_cubic_bezier(0.0, 0.0, 1.0, 1.0, t) - t).abs() < 1e-6);
            assert!((eval_cubic_bezier(0.25, 0.25, 0.75, 0.75, t) - t).abs() < 1e-6);
        }

        // 5. ColdTransforms must remain unallocated when interpolating non-transform styles
        let from_col = tw!("bg-sky-500 opacity-50 transition duration-200");
        let to_col = tw!("bg-emerald-500 opacity-100 transition duration-200");
        let mid_col = interpolate_styles(from_col, to_col, 100.0);
        assert!(
            mid_col.as_style_ref().cold_transforms().is_none(),
            "interpolating colors/opacity must not allocate ColdTransforms"
        );
    }

    #[test]
    fn milestone14_interactivity_dual_surface_variants_mix_and_css() {
        // 1. All 20 Interactivity pages (#161..#180) match across tw!(), parse_classes, typed builders, and CSS!
        let cls = "accent-sky-500 appearance-none caret-rose-500 scheme-dark cursor-pointer \
                   field-sizing-content pointer-events-none resize-y scroll-smooth \
                   scrollbar-thin scrollbar-thumb-sky-500 scrollbar-track-zinc-800 scrollbar-gutter-stable \
                   scroll-m-4 -scroll-mt-2 scroll-p-3 scroll-px-6 \
                   snap-x snap-mandatory snap-center snap-always \
                   touch-pan-x touch-pinch-zoom select-none will-change-transform";
        let compiled = tw!(
            "accent-sky-500 appearance-none caret-rose-500 scheme-dark cursor-pointer \
             field-sizing-content pointer-events-none resize-y scroll-smooth \
             scrollbar-thin scrollbar-thumb-sky-500 scrollbar-track-zinc-800 scrollbar-gutter-stable \
             scroll-m-4 -scroll-mt-2 scroll-p-3 scroll-px-6 \
             snap-x snap-mandatory snap-center snap-always \
             touch-pan-x touch-pinch-zoom select-none will-change-transform"
        );
        let parsed = parse_classes(cls).unwrap();
        let typed = IssStyle::new()
            .accent(palette::SKY_500)
            .appearance_none()
            .caret(palette::ROSE_500)
            .scheme_dark()
            .cursor_pointer()
            .field_sizing_content()
            .pointer_events_none()
            .resize_y()
            .scroll_smooth()
            .scrollbar_thin()
            .scrollbar_thumb(palette::SKY_500)
            .scrollbar_track(palette::ZINC_800)
            .scrollbar_gutter_stable()
            .scroll_m(4)
            .scroll_mt(-2)
            .scroll_p(3)
            .scroll_px(6)
            .snap_x()
            .snap_mandatory()
            .snap_center()
            .snap_always()
            .touch_pan_x()
            .touch_pinch_zoom()
            .select_none()
            .will_change_transform();

        assert_eq!(compiled, parsed);
        assert_eq!(compiled, typed);
        assert_eq!(core::mem::size_of::<ColdInteractivity>(), 40);
        assert!(core::mem::size_of::<ColdInteractivity>() <= 40);

        let css = compiled.to_inline_css();
        for expected in [
            "accent-color: #0ea5e9",
            "appearance: none",
            "caret-color: #f43f5e",
            "color-scheme: dark",
            "cursor: pointer",
            "field-sizing: content",
            "pointer-events: none",
            "resize: vertical",
            "scroll-behavior: smooth",
            "scrollbar-color: #0ea5e9 #27272a",
            "scrollbar-width: thin",
            "scrollbar-gutter: stable",
            "scroll-margin-top: -8px",
            "scroll-margin-right: 16px",
            "scroll-padding-left: 24px",
            "scroll-padding-top: 12px",
            "scroll-snap-align: center",
            "scroll-snap-stop: always",
            "scroll-snap-type: x mandatory",
            "touch-action: pan-x pinch-zoom",
            "user-select: none",
            "will-change: transform",
        ] {
            assert!(css.contains(expected), "missing '{expected}' in CSS: {css}");
        }

        // 2. Responsive / dark / hover VariantEntry overlays & resets
        let var_tw = tw!(
            "accent-sky-500 dark:accent-emerald-400 \
             scheme-light dark:scheme-dark \
             cursor-default hover:cursor-pointer \
             pointer-events-none md:pointer-events-auto \
             snap-x snap-mandatory md:snap-none \
             select-none dark:select-auto \
             touch-pan-x dark:touch-none"
        );
        let var_typed = IssStyle::new()
            .accent(palette::SKY_500)
            .scheme_light()
            .cursor_default()
            .pointer_events_none()
            .snap_x()
            .snap_mandatory()
            .select_none()
            .touch_pan_x()
            .dark(|s| {
                s.accent(palette::EMERALD_400)
                    .scheme_dark()
                    .select_auto()
                    .touch_none()
            })
            .hover(|s| s.cursor_pointer())
            .md(|s| s.pointer_events_auto().snap_none());
        assert_eq!(var_tw, var_typed);

        let narrow_light = var_tw.resolve(480.0, false);
        assert_eq!(narrow_light.accent_color(), Some(AccentColor::Color(palette::SKY_500)));
        assert_eq!(narrow_light.color_scheme(), Some(ColorScheme::Light));
        assert_eq!(narrow_light.pointer_events(), Some(PointerEvents::None));
        assert_eq!(narrow_light.scroll_snap_type(), Some(ScrollSnapType::X));
        assert_eq!(narrow_light.user_select(), Some(UserSelect::None));
        assert_eq!(narrow_light.touch_action(), TouchAction::PAN_X);
        assert_eq!(narrow_light.hover_state().cursor, Some(Cursor::Pointer));

        let wide_dark = var_tw.resolve(800.0, true);
        assert_eq!(wide_dark.accent_color(), Some(AccentColor::Color(palette::EMERALD_400)));
        assert_eq!(wide_dark.color_scheme(), Some(ColorScheme::Dark));
        assert_eq!(wide_dark.pointer_events(), Some(PointerEvents::Auto));
        assert_eq!(wide_dark.scroll_snap_type(), Some(ScrollSnapType::None));
        assert_eq!(wide_dark.user_select(), Some(UserSelect::Auto));
        assert_eq!(wide_dark.touch_action(), TouchAction::NONE);

        // 3. `IssStyle::mix()` overlay semantics
        let base = tw!("cursor-grab pointer-events-none select-none scrollbar-thin scrollbar-thumb-sky-500");
        let over = tw!("cursor-grabbing pointer-events-auto select-text scrollbar-none");
        let mixed = base.mix(over);
        assert_eq!(mixed.get_cursor(), Some(Cursor::Grabbing));
        assert_eq!(mixed.get_pointer_events(), Some(PointerEvents::Auto));
        assert_eq!(mixed.get_user_select(), Some(UserSelect::Text));
        assert_eq!(mixed.get_scrollbar_width(), Some(ScrollbarWidth::None));
        assert_eq!(mixed.get_scrollbar_thumb(), Some(ScrollbarColorPart::Color(palette::SKY_500)));

        // 4. All 37 cursor variants map cleanly to Iced mouse::Interaction
        use iced::mouse::Interaction;
        let expected_cursors = [
            (Cursor::Auto, Interaction::None),
            (Cursor::Default, Interaction::Idle),
            (Cursor::Pointer, Interaction::Pointer),
            (Cursor::Wait, Interaction::Working),
            (Cursor::Text, Interaction::Text),
            (Cursor::Move, Interaction::Move),
            (Cursor::Help, Interaction::Help),
            (Cursor::NotAllowed, Interaction::NotAllowed),
            (Cursor::None, Interaction::None),
            (Cursor::ContextMenu, Interaction::Pointer),
            (Cursor::Progress, Interaction::Working),
            (Cursor::Cell, Interaction::Cell),
            (Cursor::Crosshair, Interaction::Crosshair),
            (Cursor::VerticalText, Interaction::Text),
            (Cursor::Alias, Interaction::Copy),
            (Cursor::Copy, Interaction::Copy),
            (Cursor::NoDrop, Interaction::NotAllowed),
            (Cursor::Grab, Interaction::Grab),
            (Cursor::Grabbing, Interaction::Grabbing),
            (Cursor::AllScroll, Interaction::Move),
            (Cursor::ColResize, Interaction::ResizingHorizontally),
            (Cursor::RowResize, Interaction::ResizingVertically),
            (Cursor::NResize, Interaction::ResizingVertically),
            (Cursor::EResize, Interaction::ResizingHorizontally),
            (Cursor::SResize, Interaction::ResizingVertically),
            (Cursor::WResize, Interaction::ResizingHorizontally),
            (Cursor::NeResize, Interaction::ResizingDiagonallyUp),
            (Cursor::NwResize, Interaction::ResizingDiagonallyDown),
            (Cursor::SeResize, Interaction::ResizingDiagonallyDown),
            (Cursor::SwResize, Interaction::ResizingDiagonallyUp),
            (Cursor::EwResize, Interaction::ResizingHorizontally),
            (Cursor::NsResize, Interaction::ResizingVertically),
            (Cursor::NeswResize, Interaction::ResizingDiagonallyUp),
            (Cursor::NwseResize, Interaction::ResizingDiagonallyDown),
            (Cursor::ZoomIn, Interaction::ZoomIn),
            (Cursor::ZoomOut, Interaction::ZoomOut),
            (Cursor::Custom, Interaction::Pointer),
        ];
        for (cur, expected) in expected_cursors {
            assert_eq!(cursor_to_iced_interaction(cur), expected, "cursor {cur:?}");
        }
        assert_eq!(
            cursor_with_custom_to_iced_interaction(Cursor::Custom, Some("url(hand.cur), grab")),
            Interaction::Grab
        );

        // 5. Simple cards stay on FeatureFlags::NONE fast path (0 interactivity overhead)
        let plain = tw!("p-4 bg-zinc-900 border border-zinc-800 rounded-xl");
        assert_eq!(plain.features(), FeatureFlags::NONE);
        assert!(plain.cold_interactivity().is_none());

        // 6. Scroll snap target solver, scrollbar snapshot & control helper checks
        let items = [(0.0, 100.0), (116.0, 100.0), (232.0, 100.0)];
        let snapped = snap_offset_for_items(
            100.0,
            &items,
            200.0,
            ScrollSnapAlign::Start,
            16.0,
            0.0,
            ScrollSnapStrictness::Mandatory,
        );
        assert!((snapped - 100.0).abs() < 1e-4, "expected 100.0 (116 - 16), got {snapped}");

        let sb_style = tw!("overflow-y-auto scrollbar-thin scrollbar-thumb-sky-500 scrollbar-track-zinc-800 scrollbar-gutter-both");
        let sb_snap = ScrollbarStyleSnapshot::from_style(&sb_style.into_iss());
        assert_eq!(sb_snap.width_mode, Some(ScrollbarWidth::Thin));
        assert_eq!(sb_snap.thumb_color, Some(to_iced_color(palette::SKY_500)));
        assert_eq!(sb_snap.track_color, Some(to_iced_color(palette::ZINC_800)));
        assert_eq!(scrollbar_gutter_insets(&sb_style.into_iss()), (8.0, 8.0));

        let _cb: iced::widget::Checkbox<'_, (), iced::Theme, iced::Renderer> =
            checkbox_tw("Enable", true, tw!("accent-sky-500 scheme-dark text-xs text-white"));
        let _sb: Element<'_, (), iced::Theme, iced::Renderer> =
            scroll_box_tw(Space::new(0, 0), tw!("w-40 h-24 overflow-y-auto scrollbar-thin scrollbar-thumb-sky-500 scroll-p-2"));
        let _inp: TextInput<'_, (), iced::Theme, iced::Renderer> =
            input_tw("Type", "", tw!("caret-rose-500 field-sizing-content appearance-none"));
    }

    #[cfg(feature = "tiny-skia")]
    #[test]
    fn milestone14_iss_box_cursor_and_pointer_events_runtime_behavior() {
        use iced::advanced::layout::Limits;
        use iced::advanced::widget::Tree;
        use iced::advanced::{Clipboard, Shell};
        use iced::{event, mouse, Event, Point, Rectangle, Size};

        struct NoopClipboard;
        impl Clipboard for NoopClipboard {
            fn read(&self, _kind: iced::advanced::clipboard::Kind) -> Option<String> { None }
            fn write(&mut self, _kind: iced::advanced::clipboard::Kind, _contents: String) {}
        }

        let renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
        let viewport = Rectangle::new(Point::ORIGIN, Size::new(300.0, 200.0));
        let limits = Limits::new(Size::ZERO, Size::new(300.0, 200.0));

        // 1. Verify IssBox::mouse_interaction returns exact cursor interaction when hovered
        let cursor_box: Element<'_, &'static str, iced::Theme, iced_tiny_skia::Renderer> =
            box_tw(Space::new(0, 0), tw!("w-24 h-12 cursor-grab bg-sky-500"));
        let mut tree = Tree::new(cursor_box.as_widget());
        let layout_node = cursor_box.as_widget().layout(&mut tree, &renderer, &limits);
        let layout = iced::advanced::Layout::new(&layout_node);

        let inside = mouse::Cursor::Available(Point::new(20.0, 20.0));
        let outside = mouse::Cursor::Available(Point::new(200.0, 150.0));
        assert_eq!(
            cursor_box.as_widget().mouse_interaction(&tree, layout, inside, &viewport, &renderer),
            mouse::Interaction::Grab
        );
        assert_eq!(
            cursor_box.as_widget().mouse_interaction(&tree, layout, outside, &viewport, &renderer),
            mouse::Interaction::None
        );

        // 2. Verify `pointer-events-none` suppresses clicks AND cursor interaction on a child Button
        let blocked_btn = button_tw(Space::new(80, 32), tw!("w-20 h-8 bg-sky-500")).on_press("blocked");
        let mut blocked_box: Element<'_, &'static str, iced::Theme, iced_tiny_skia::Renderer> =
            box_tw(blocked_btn, tw!("w-24 h-12 pointer-events-none cursor-pointer"));
        let mut blocked_tree = Tree::new(blocked_box.as_widget());
        let blocked_node = blocked_box.as_widget().layout(&mut blocked_tree, &renderer, &limits);
        let blocked_layout = iced::advanced::Layout::new(&blocked_node);

        assert_eq!(
            blocked_box.as_widget().mouse_interaction(
                &blocked_tree,
                blocked_layout,
                inside,
                &viewport,
                &renderer,
            ),
            mouse::Interaction::None,
            "pointer-events-none must suppress mouse_interaction"
        );

        let mut msgs = Vec::new();
        let mut shell = Shell::new(&mut msgs);
        let mut clip = NoopClipboard;
        let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let release = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
        let s1 = blocked_box.as_widget_mut().on_event(
            &mut blocked_tree,
            press.clone(),
            blocked_layout,
            inside,
            &renderer,
            &mut clip,
            &mut shell,
            &viewport,
        );
        let s2 = blocked_box.as_widget_mut().on_event(
            &mut blocked_tree,
            release.clone(),
            blocked_layout,
            inside,
            &renderer,
            &mut clip,
            &mut shell,
            &viewport,
        );
        assert_eq!(s1, event::Status::Ignored);
        assert_eq!(s2, event::Status::Ignored);
        assert!(msgs.is_empty(), "pointer-events-none must suppress button clicks");

        // 3. Verify nested `pointer-events-auto` descendant inside `pointer-events-none` opts back IN
        // while a plain sibling button inside the same `pointer-events-none` parent stays suppressed!
        let sibling_blocked = button_tw(Space::new(60, 32), tw!("w-[60px] h-8 bg-rose-500"))
            .on_press("sibling_blocked");
        let child_enabled = box_tw(
            button_tw(Space::new(60, 32), tw!("w-[60px] h-8 bg-emerald-500"))
                .on_press("child_enabled"),
            tw!("pointer-events-auto cursor-zoom-in"),
        );
        let mut layered: Element<'_, &'static str, iced::Theme, iced_tiny_skia::Renderer> = box_tw(
            row_tw(vec![sibling_blocked.into(), child_enabled], tw!("gap-2")),
            tw!("w-48 h-12 pointer-events-none"),
        );
        let mut layered_tree = Tree::new(layered.as_widget());
        let layered_node = layered.as_widget().layout(&mut layered_tree, &renderer, &limits);
        let layered_layout = iced::advanced::Layout::new(&layered_node);

        // Over sibling_blocked (x=20, y=16): still suppressed!
        let over_sibling = mouse::Cursor::Available(Point::new(20.0, 16.0));
        assert_eq!(
            layered.as_widget().mouse_interaction(
                &layered_tree,
                layered_layout,
                over_sibling,
                &viewport,
                &renderer,
            ),
            mouse::Interaction::None
        );
        let mut sib_msgs = Vec::new();
        let mut sib_shell = Shell::new(&mut sib_msgs);
        layered.as_widget_mut().on_event(
            &mut layered_tree,
            press.clone(),
            layered_layout,
            over_sibling,
            &renderer,
            &mut clip,
            &mut sib_shell,
            &viewport,
        );
        layered.as_widget_mut().on_event(
            &mut layered_tree,
            release.clone(),
            layered_layout,
            over_sibling,
            &renderer,
            &mut clip,
            &mut sib_shell,
            &viewport,
        );
        assert!(sib_msgs.is_empty(), "plain sibling inside pointer-events-none must stay blocked");

        // Over child_enabled (x=90, y=16): opted back in via pointer-events-auto!
        let over_enabled = mouse::Cursor::Available(Point::new(90.0, 16.0));
        assert_eq!(
            layered.as_widget().mouse_interaction(
                &layered_tree,
                layered_layout,
                over_enabled,
                &viewport,
                &renderer,
            ),
            mouse::Interaction::Pointer,
            "nested pointer-events-auto button must restore interaction"
        );
        let mut ok_msgs = Vec::new();
        let mut ok_shell = Shell::new(&mut ok_msgs);
        let st_p = layered.as_widget_mut().on_event(
            &mut layered_tree,
            press,
            layered_layout,
            over_enabled,
            &renderer,
            &mut clip,
            &mut ok_shell,
            &viewport,
        );
        let st_r = layered.as_widget_mut().on_event(
            &mut layered_tree,
            release,
            layered_layout,
            over_enabled,
            &renderer,
            &mut clip,
            &mut ok_shell,
            &viewport,
        );
        assert_eq!(st_p, event::Status::Captured);
        assert_eq!(st_r, event::Status::Captured);
        assert_eq!(ok_msgs, vec!["child_enabled"]);

        // 4. Verify nested `pointer-events-auto` wrapping non-button widget returns its own `cursor-zoom-in`
        let zoom_child: Element<'_, &'static str, iced::Theme, iced_tiny_skia::Renderer> =
            box_tw(
                box_tw(Space::new(60, 32), tw!("w-[60px] h-8 pointer-events-auto cursor-zoom-in")),
                tw!("w-32 h-12 pointer-events-none"),
            );
        let mut z_tree = Tree::new(zoom_child.as_widget());
        let z_node = zoom_child.as_widget().layout(&mut z_tree, &renderer, &limits);
        let z_layout = iced::advanced::Layout::new(&z_node);
        assert_eq!(
            zoom_child.as_widget().mouse_interaction(
                &z_tree,
                z_layout,
                mouse::Cursor::Available(Point::new(20.0, 16.0)),
                &viewport,
                &renderer,
            ),
            mouse::Interaction::ZoomIn
        );

        // 5. M14.opt: `hover:cursor-pointer` WITHOUT a base `cursor-*` must still route
        // through `IssBox` and return `Interaction::Pointer` on hover!
        let hover_only: Element<'_, &'static str, iced::Theme, iced_tiny_skia::Renderer> =
            box_tw(Space::new(80, 32), tw!("w-20 h-8 hover:cursor-pointer"));
        let mut h_tree = Tree::new(hover_only.as_widget());
        let h_node = hover_only.as_widget().layout(&mut h_tree, &renderer, &limits);
        let h_layout = iced::advanced::Layout::new(&h_node);
        assert_eq!(
            hover_only.as_widget().mouse_interaction(
                &h_tree,
                h_layout,
                mouse::Cursor::Available(Point::new(16.0, 16.0)),
                &viewport,
                &renderer,
            ),
            mouse::Interaction::Pointer,
            "hover:cursor-pointer without base cursor must return Pointer when hovered"
        );
        assert_eq!(
            hover_only.as_widget().mouse_interaction(
                &h_tree,
                h_layout,
                mouse::Cursor::Available(Point::new(200.0, 200.0)),
                &viewport,
                &renderer,
            ),
            mouse::Interaction::None
        );

        // 6. M14.opt: 3-level nesting `pointer-events-none` -> `pointer-events-auto` -> `pointer-events-none`
        // must re-suppress the innermost child while keeping the middle level interactive.
        let inner_suppressed = box_tw(
            button_tw(Space::new(40, 24), tw!("w-10 h-6 bg-rose-500")).on_press("inner_blocked"),
            tw!("pointer-events-none cursor-grab"),
        );
        let middle_enabled = box_tw(
            inner_suppressed,
            tw!("w-24 h-12 pointer-events-auto cursor-zoom-out"),
        );
        let mut tri_nested: Element<'_, &'static str, iced::Theme, iced_tiny_skia::Renderer> =
            box_tw(middle_enabled, tw!("w-32 h-16 pointer-events-none"));
        let mut tri_tree = Tree::new(tri_nested.as_widget());
        let tri_node = tri_nested.as_widget().layout(&mut tri_tree, &renderer, &limits);
        let tri_layout = iced::advanced::Layout::new(&tri_node);

        // Over inner_suppressed (x=10, y=10): innermost button is blocked, middle's ZoomOut applies
        let over_inner = mouse::Cursor::Available(Point::new(10.0, 10.0));
        assert_eq!(
            tri_nested.as_widget().mouse_interaction(
                &tri_tree,
                tri_layout,
                over_inner,
                &viewport,
                &renderer,
            ),
            mouse::Interaction::ZoomOut,
            "inner pointer-events-none must suppress its button and fall through to middle pointer-events-auto cursor"
        );
        let mut tri_msgs = Vec::new();
        let mut tri_shell = Shell::new(&mut tri_msgs);
        let p_ev = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let r_ev = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
        tri_nested.as_widget_mut().on_event(
            &mut tri_tree,
            p_ev,
            tri_layout,
            over_inner,
            &renderer,
            &mut clip,
            &mut tri_shell,
            &viewport,
        );
        tri_nested.as_widget_mut().on_event(
            &mut tri_tree,
            r_ev,
            tri_layout,
            over_inner,
            &renderer,
            &mut clip,
            &mut tri_shell,
            &viewport,
        );
        assert!(
            tri_msgs.is_empty(),
            "innermost pointer-events-none inside pointer-events-auto must block button presses"
        );
    }

    #[test]
    fn milestone15_tw_macro_new_features_and_compactness() {
        // Verify compile-time tw!() handles trailing `!`, `2xl:`, `focus-visible:`, `calc()`,
        // `/[37%]`, `oklch()`, stacked variants, and zero cold slabs on simple styles.
        let simple = tw!("p-4 bg-zinc-900 rounded-xl");
        assert!(simple.cold().is_none());
        assert!(simple.cold_grid().is_none());
        assert!(simple.cold_bg().is_none());
        assert!(simple.typo().is_none());
        assert!(simple.variants().is_empty());

        let grid_only = tw!("grid grid-cols-3 gap-2");
        assert!(grid_only.cold().is_none(), "grid-only style must not emit ColdLayout");
        assert!(grid_only.cold_grid().is_some(), "grid-only style must emit ColdGrid");

        let rich = tw!(
            "p-[calc(1rem+4px)] bg-sky-500/[37%] bg-red-500! bg-blue-500 \
             2xl:p-8 sm:dark:hover:bg-amber-500 sm:dark:hover:bg-emerald-500! dark:focus-visible:outline-2"
        );
        assert_eq!(rich.pad_top(), Some(20.0));
        assert_eq!(rich.bg(), Some(palette::RED_500));
        assert_eq!(rich.resolve(1536.0, false).pad_top(), Some(32.0));
        assert_eq!(
            rich.resolve_with_states(800.0, true, VariantKey::HOVER).bg(),
            Some(palette::EMERALD_500)
        );
        // Non-important hover does NOT beat base `!important`
        let imp_wins = tw!("bg-red-500! sm:dark:hover:bg-emerald-500");
        assert_eq!(
            imp_wins.resolve_with_states(800.0, true, VariantKey::HOVER).bg(),
            Some(palette::RED_500)
        );
        assert_eq!(
            rich.resolve_with_states(800.0, true, VariantKey::FOCUS_VISIBLE).outline_width(),
            Some(2.0)
        );
    }
}
