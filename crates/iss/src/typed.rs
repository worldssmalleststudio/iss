//! Clean prelude for the typed Rust builder surface (`use iss::typed::*;`).
//!
//! Includes [`tw!`] so typed builders and compile-time class strings mix seamlessly.
//! Unused surfaces tree-shake cleanly to 0 bytes with `lto = "thin"`.

pub use crate::{
    backdrop_host, box_tw, box_tw_state, button_tw, button_tw_state, checkbox_tw, cn, col_tw,
    col_tw_state, columns_tw, compute_snap_target, current_direction, current_render_scale,
    current_theme_scope, cursor_to_iced_interaction, cursor_with_custom_to_iced_interaction,
    dark_scope, define_tokens, dir_ltr, dir_rtl, effective_forced_colors_palette, eval_animation,
    eval_animation_frame, eval_cubic_bezier, eval_steps, eval_timing, flex_col_tw,
    flex_col_tw_state, flex_grid_tw, flex_grid_tw_state, flex_row_tw, flex_row_tw_state, flex_tw,
    flex_tw_state, flow_tw, grid_tw, grid_tw_state, image_tw, inline_box_tw, input_tw,
    input_tw_state, interpolate_styles, is_current_direction_rtl, is_current_forced_colors,
    light_scope, length, list_item_tw, list_tw, paint_surface, palette, parse_classes,
    report_cursor_explicit, report_focus_visible, report_focused, resolve_style_in_scope, row_tw,
    row_tw_state, scale_scope, scroll_box_tw, scroll_box_tw_with, scrollbar_gutter_insets,
    snap_offset_for_items, stack_tw, surface, surface_padding, surface_tw, surface_tw_state,
    svg_handle_tw, svg_tw, table_caption_tw, table_cell_tw,
    table_header_cell_tw, table_row_tw, table_tw, table_with_caption_tw, text_tw, text_tw_state,
    theme, theme_provider, theme_scope, touch_action_allows_pinch, touch_action_allows_scroll, tw,
    tw_resolve, tw_responsive, tw_themed, with_container_width, with_direction, with_group_state,
    with_iss_theme, with_media_prefs, with_render_scale, with_theme_scope, AccentColor,
    AlignContent, AlignItems, AlignSelf, AnimationFrame, AnimationPreset, Appearance, AspectRatio,
    AttrKind, AttrTarget, AuthoredCorners, Axes, BackfaceVisibility, BgAttachment, BgBlendMode,
    BgClip, BgColorKeyword, BgCoord, BgImageKind, BgOrigin, BgPositionPreset, BgRepeat, BgSize,
    BgSizeDim, BgSizePreset, BorderCollapse, BorderColorKeyword, BorderStyle, BoxDecorationBreak,
    BoxSizing, BreakEdge, BreakInside, Breakpoint, CaptionSide, CapturedOverlayScope, CaretColor,
    ChildPosition, Clear, ColorScheme, Columns, ContainerBreakpoint, ContainerType, ContentValue,
    Corners, Cursor, DecorationColor, Display, DropShadowPreset, FieldSizing, FlexDirection,
    FlexWrap, Float, FontFamily, FontSmoothing, FontStretch, FontStyle, FontVariantNumeric,
    FontWeight, ForcedColorAdjust, ForcedColorsPalette, GradientDirection, GradientInterp,
    GridAutoFlow, GridLine, GridTemplate, GridTrack, GridTrackBound, Hyphens, InsetShadowPreset,
    IntoIss, IntoOptionalStyle, IntoThemeEase, IntoThemeTokens, Isolation, IssBackdropHost, IssBox, IssColor,
    IssContext, IssContrast, IssDirScope, IssDirection, IssFlex, IssGrid, IssGroupState, IssImage,
    IssLength, IssList, IssNode, IssNodeState, IssOffset, IssPseudoBox, IssScaleScope,
    IssScrollBox, IssSelectorBox, IssStyle, IssSurface, IssSvg, IssTable, IssTableCaption,
    IssTableCell, IssTableRow, IssText, IssTheme, IssThemeMode, IssThemeProvider, IssThemeScope,
    IssViewport, JustifyContent, JustifyItems, JustifySelf, LetterSpacing, LineClamp, LineHeight,
    ListStyleImage, ListStylePosition, ListStyleType, MaskClip, MaskComposite, MaskMode,
    MaskOrigin, MaskRepeat, MaskStops, MaskType, MediaPref, MixBlendMode, NodeAttr, NodeStateFlags,
    ObjectFit, ObjectPosition, OutlineColor, OutlineStyle, Overflow, OverflowWrap,
    OverscrollBehavior, ParseError, PointerEvents, PosAxis, Position, Position2D, PseudoElement, Px, RadialExtent,
    RadialShape, Resize, ResolvedCorners, ResolvedStyle, ScrollBehavior, ScrollSnapAlign,
    ScrollSnapStop, ScrollSnapStrictness, ScrollSnapType, ScrollbarColorPart, ScrollbarGutter,
    ScrollbarStyleSnapshot, ScrollbarWidth, SelectorEvalContext, ShadowColor, ShadowPreset, Sides,
    SimpleState, SnapItem, StepPosition, StyleRef, StyleSpec, SvgFillRule, SvgLineCap,
    SvgLineJoin, SvgPaint, SvgScene, SvgShape, TableLayout, TextAlign, TextColorKeyword,
    TextDecorationLine, TextDecorationStyle, TextDecorationThickness, TextOverflow,
    TextShadowPreset, TextTransform, TextUnderlineOffset, TextWrap, ThemeValue, TouchAction,
    TransformStyle, TransitionBehavior, TransitionProperty,
    TransitionTiming, TwExt, TwStyle, TwUnit, UserSelect, VariantBuilder, VariantKey,
    VerticalAlign, ViewportResolveCtx, Visibility, WhiteSpace, WillChange, WordBreak, ZIndex,
    EasingSpec, LengthExpr, ResolvedLength, Token, TokenExpr, TokenId, TokenRef, TokenSettable,
    TokenTable, TokenTyped, TokenValue,
};

/// Starts a new typed [`IssStyle`] builder (`IssStyle::new()`).
#[inline]
pub const fn style() -> IssStyle {
    IssStyle::new()
}
