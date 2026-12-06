//! `iss-core`: zero-dependency Tailwind CSS v4 utility parser, typed Rust builders,
//! color palette, and inline CSS emitter over the unified [`IssStyle`] IR.
//!
//! # Architecture
//! - [`style`]: compact `HotStyle` / out-of-line cold slab IR, `StyleOp` schema, and variant resolution.
//! - [`parser`]: strict Tailwind CSS v4 class parser with CSS `calc()` and typo diagnostics.
//! - [`builder`]: fluent typed Rust builders over `IssStyle` and `VariantBuilder`.
//! - [`color`] and [`palette`]: sRGB/OKLCH/HSL color parsing and Tailwind v4 color constants.
//! - [`css`]: exact inline CSS serializer used by the 1:1 browser parity harness.

#![forbid(unsafe_code)]

pub mod builder;
pub mod color;
pub mod css;
pub mod palette;
pub mod parser;
pub mod style;
pub mod theme;

pub use builder::{Px, TwUnit, VariantBuilder};
pub use color::{parse_alpha_modifier_value, parse_arbitrary_color, IssColor};
pub use parser::{parse_classes, ParseError};
pub use theme::{IntoThemeEase, IssTheme, ThemeValue};
pub use style::{
    compute_features, compute_features_all, compute_features_full, escape_css_class_ident,
    format_selector_css, format_selector_css_with_theme_mode, query_cascade_key, AccentColor, AlignContent,
    AlignItems, AlignSelf, AnPlusB, AnimationPreset, Appearance, AspectRatio, AttrKind,
    AttrTarget, Axes, BackfaceVisibility, BgAttachment, BgBlendMode, BgClip, BgColorKeyword, BgCoord,
    BgImageKind, BgOrigin, BgPositionPreset, BgRepeat, BgSize, BgSizeDim, BgSizePreset,
    BorderCollapse, BorderColorKeyword, BorderStyle, BoxDecorationBreak, BoxSizing, BreakEdge,
    BreakInside, Breakpoint, CaptionSide, CaretColor, ChildPosition, Clear, ColdBackground,
    ColdBorderOutline, ColdEffects, ColdFilters, ColdFull, ColdGrid, ColdInteractivity, ColdLayout,
    ColdMotionSvg, ColdStorage, ColdTextStrings, ColdTransforms, ColdTypoStorage,
    ColdTypoWithStrings, ColdTypography, ColorScheme, Columns, CompactGridTrack, CompactShadow,
    CompiledStyle, ContainerBreakpoint, ContainerType, ContentValue, Corners, Cursor,
    DecorationColor, Display, DropShadowPreset, ExtendedVariantEntry, FeatureFlags, FieldSizing,
    FlexDirection, FlexWrap, Float, FontFamily, FontSmoothing, FontStretch, FontStyle,
    FontVariantNumeric, FontWeight, ForcedColorAdjust, GradientDirection, GradientInterp,
    GridAutoFlow, GridLine, GridTemplate, GridTrack, GridTrackBound, HotStyle, Hyphens, InlineStr,
    InsetShadowPreset, IntoOptionalStyle, Isolation, IssContrast, IssDirection, IssLength, IssOffset, IssStyle, IssThemeMode,
    JustifyContent, JustifyItems, JustifySelf, LetterSpacing, LineClamp, LineHeight,
    ListStyleImage, ListStylePosition, ListStyleType, MaskClip, MaskComposite, MaskMode,
    MaskOrigin, MaskRepeat, MaskStops, MaskType, MediaPref, MixBlendMode, NodeAttr,
    NodeStateFlags, ObjectFit, ObjectPosition, OptF32, OutlineColor, OutlineStyle, Overflow,
    OverflowWrap, OverscrollBehavior, OwnedExtendedVariants, PointerEvents, Position,
    PseudoElement, RadialExtent, RadialShape, Resize, ResolvedStyle, ScrollBehavior,
    ScrollSnapAlign, ScrollSnapStop, ScrollSnapStrictness, ScrollSnapType, ScrollbarColorPart,
    ScrollbarGutter, ScrollbarWidth, SelectorAtom, SelectorChain, SelectorEvalContext,
    SelectorMarkers, ShadowColor, ShadowPreset, Sides, SimpleState, StateStyle, StaticCold,
    StaticExtendedVariants, StaticTypo, StepPosition, StyleFlags, StyleOp, StyleRef, SvgPaint,
    TableLayout, TextAlign, TextColorKeyword, TextDecorationLine, TextDecorationStyle,
    TextDecorationThickness, TextOverflow, TextShadowPreset, TextStrSlot, TextTransform,
    TextUnderlineOffset, TextWrap, ThemeVarBinding, ThemeVarTarget, TouchAction, TransformStyle,
    TransitionBehavior,
    TransitionProperty, TransitionTiming, TwStyle, UserSelect, VariantEntry, VariantKey,
    VariantStorage, VerticalAlign, ViewportResolveCtx, Visibility, WhiteSpace, WillChange,
    WordBreak, ZIndex, DEFAULT_BORDER_COLOR, DEFAULT_RING_COLOR, MAX_GRID_TRACKS,
};

#[cfg(test)]
mod tests;
