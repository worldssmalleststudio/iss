//! Clean prelude for the typed Rust builder surface (`use iss::typed::*;`).
//!
//! Unused surfaces tree-shake cleanly to 0 bytes with `lto = "thin"`.

pub use crate::{
    box_tw, box_tw_state, button_tw, checkbox_tw, col_tw, col_tw_state, columns_tw,
    cursor_to_iced_interaction, cursor_with_custom_to_iced_interaction, dark_scope, dir_ltr,
    dir_rtl, eval_animation, eval_animation_frame, eval_cubic_bezier, eval_steps, eval_timing,
    flex_tw, flex_tw_state, flow_tw, grid_tw, grid_tw_state, image_tw, inline_box_tw, input_tw,
    interpolate_styles, light_scope, list_item_tw, list_tw, palette, row_tw, row_tw_state,
    scroll_box_tw, scrollbar_gutter_insets, snap_offset_for_items, stack_tw, svg_handle_tw,
    svg_tw, table_caption_tw, table_cell_tw, table_header_cell_tw, table_row_tw, table_tw,
    table_with_caption_tw, text_tw, text_tw_state, theme, theme_provider, theme_scope, tw_resolve,
    tw_responsive, tw_themed, with_container_width, with_direction, with_group_state,
    with_iss_theme, with_media_prefs, with_theme_scope, AccentColor, AlignContent, AlignItems, AlignSelf, AnimationFrame,
    AnimationPreset, Appearance, AspectRatio, AttrKind, AttrTarget, BackfaceVisibility,
    BgAttachment, BgBlendMode, BgClip, BgColorKeyword, BgCoord, BgImageKind, BgOrigin,
    BgPositionPreset, BgRepeat, BgSize, BgSizeDim, BgSizePreset, BorderCollapse,
    BorderColorKeyword, BorderStyle, BoxDecorationBreak, BoxSizing, BreakEdge, BreakInside,
    Breakpoint, CaptionSide, CaretColor, Clear, ColorScheme, Columns, CompactShadow,
    ContainerBreakpoint, ContainerQueryFrame, ContainerQueryStack, ContainerType, ContentValue,
    Cursor, DecorationColor, Display, DropShadowPreset, FeatureFlags, FieldSizing, FlexDirection,
    FlexWrap, Float, FontFamily, FontSmoothing, FontStretch, FontStyle, FontVariantNumeric,
    FontWeight, ForcedColorAdjust, GradientDirection, GradientInterp, GridAutoFlow, GridLine,
    GridTemplate, GridTrack, GridTrackBound, Hyphens, InsetShadowPreset, IntoIss, Isolation,
    IssAspectRatio, IssBox, IssBoxDecoration, IssColor, IssColumns, IssContext, IssContrast,
    IssDirScope, IssDirection, IssFlex, IssFloatFlow, IssGrid, IssGroupState, IssHidden, IssImage,
    IssLength, IssList, IssNodeState, IssOffset, IssPseudoBox, IssRoundedClip, IssScrollable,
    IssSelectorBox, IssStyle, IssSvg, IssTable, IssTableCaption, IssTableCell, IssTableRow,
    IssText, IssTheme, IssThemeMode, IssThemeProvider, IssThemeScope, IssViewport, IssVisibility,
    JustifyContent,
    JustifyItems, JustifySelf, LetterSpacing, LineClamp, LineHeight, ListStyleImage,
    ListStylePosition, ListStyleType, MaskClip, MaskComposite, MaskMode, MaskOrigin, MaskRepeat,
    MaskStops, MaskType, MediaPref, MixBlendMode, NodeAttr, NodeStateFlags, ObjectFit,
    ObjectPosition, OptF32, OutlineColor, OutlineStyle, Overflow, OverflowWrap, OverscrollBehavior,
    PointerEvents, Position, PseudoElement, Px, RadialExtent, RadialShape, Resize, ResolvedStyle,
    ScrollBehavior, ScrollSnapAlign, ScrollSnapStop, ScrollSnapStrictness, ScrollSnapType,
    ScrollbarColorPart, ScrollbarGutter, ScrollbarStyleSnapshot, ScrollbarWidth, ShadowColor,
    ShadowPreset, SimpleState, StateStyle, StepPosition, StyleRef, SvgFillRule, SvgLineCap,
    SvgLineJoin, SvgPaint, SvgScene, SvgShape, TableLayout, TextAlign, TextColorKeyword,
    TextDecorationLine, TextDecorationStyle, TextDecorationThickness, TextOverflow,
    TextShadowPreset, TextTransform, TextUnderlineOffset, TextWrap, ThemeValue, ThemeVarBinding,
    ThemeVarTarget, TouchAction, TransformStyle,
    TransitionBehavior, TransitionProperty, TransitionTiming, TwExt, TwStyle, TwUnit, UserSelect,
    VariantBuilder, VariantKey, VerticalAlign, ViewportResolveCtx, Visibility, WhiteSpace,
    WillChange, WordBreak, ZIndex,
};

    /// Starts a new typed [`IssStyle`] builder (`IssStyle::new()`).
    #[inline]
    pub const fn style() -> IssStyle {
    IssStyle::new()
    }
