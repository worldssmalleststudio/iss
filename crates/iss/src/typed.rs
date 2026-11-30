//! Clean prelude for the typed Rust builder surface (`use iss::typed::*;`).
//!
//! Unused surfaces tree-shake cleanly to 0 bytes with `lto = "thin"`.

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
