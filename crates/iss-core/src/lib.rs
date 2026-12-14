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
#[cfg(feature = "macro-emit")]
pub mod emit_const;
pub mod palette;
pub mod parser;
pub mod schema;
pub mod storage;
pub mod style;
pub mod theme;
pub mod token;
pub mod values;

pub use builder::{Px, TwUnit, VariantBuilder};
pub use color::{parse_alpha_modifier_value, parse_arbitrary_color, IssColor};
pub use parser::{
    parse_classes, parse_classes_spec, parse_classes_spec_with_theme, parse_classes_with_theme,
    ParseError,
};
pub use theme::{IntoThemeEase, IssTheme, ThemeValue};
pub use style::{
    compute_features, compute_features_all, compute_features_full, escape_css_class_ident,
    format_selector_css, format_selector_css_with_theme_mode, AccentColor, AlignContent,
    AlignItems, AlignSelf, AnPlusB, AnimationPreset, Appearance, AspectRatio, AttrKind,
    AttrTarget, AuthoredCorners, Axes, BackfaceVisibility, BgAttachment, BgBlendMode, BgClip, BgColorKeyword, BgCoord,
    BgImageKind, BgOrigin, BgPositionPreset, BgRepeat, BgSize, BgSizeDim, BgSizePreset,
    BorderCollapse, BorderColorKeyword, BorderStyle, BoxDecorationBreak, BoxSizing, BreakEdge,
    BreakInside, Breakpoint, CaptionSide, CaretColor, CascadeKey, ChildPosition, Clear, ColdBackground,
    ColdBorderOutline, ColdEffects, ColdFilters, ColdFull, ColdGrid, ColdInteractivity, ColdLayout,
    ColdMotionSvg, ColdPresentMask, ColdStorage, ColdTextStrings, ColdTransforms, ColdTypoStorage,
    ColdTypoWithStrings, ColdTypography, ColorScheme, Columns, CompactGridTrack, CompactShadow,
    CompiledStyle, ContainerBreakpoint, ContainerType, ContentValue, Corners, Cursor, Decl,
    DeclStorage, DecorationColor, Display, DropShadowPreset, EvalCtx, ExtendedVariantEntry,
    FeatureFlags, FieldSizing, FlexDirection, FlexWrap, Float, FontFamily, FontSmoothing,
    FontStretch, FontStyle, FontVariantNumeric, FontWeight, ForcedColorAdjust, GradientDirection,
    GradientInterp, GridAutoFlow, GridLine, GridTemplate, GridTrack, GridTrackBound, HotStyle,
    Hyphens, InheritedDecl, InlineStr, InsetShadowPreset, IntoOptionalStyle, Isolation, IssContrast,
    IssDirection, IssLength, IssOffset, IssPointerKind, IssStyle, IssThemeMode, JustifyContent, JustifyItems,
    JustifySelf, LetterSpacing, LineClamp, LineHeight, ListStyleImage, ListStylePosition,
    ListStyleType, MaskClip, MaskComposite, MaskMode, MaskOrigin, MaskRepeat, MaskStops, MaskType,
    MediaPref, MixBlendMode, NodeAttr, NodeStateFlags, ObjectFit, ObjectPosition, OptF32,
    OutlineColor, OutlineStyle, Overflow, OverflowWrap, OverscrollBehavior, OwnedDeclSet,
    PointerEvents, Position, PropertyOrder, PseudoElement, RadialExtent, RadialShape, Resize,
    ResolvedCorners, ResolvedStyle, ScrollBehavior, ScrollSnapAlign, ScrollSnapStop, ScrollSnapStrictness,
    ScrollSnapType, ScrollbarColorPart, ScrollbarGutter, ScrollbarWidth, SelectorAtom,
    SelectorChain, SelectorEvalContext, SelectorMarkers, ShadowColor, ShadowPreset, Sides,
    SimpleState, StateStyle, StaticCold, StaticDeclBundle, StaticTypo, StepPosition, StyleFlags,
    StyleOp, StyleOpMeta, StyleRef, SvgPaint, TableLayout, TextAlign, TextColorKeyword,
    TextDecorationLine,
    TextDecorationStyle, TextDecorationThickness, TextOverflow, TextShadowPreset, TextStrSlot,
    TextTransform, TextUnderlineOffset, TextWrap, ThemeVarBinding, ThemeVarPayload,
    ThemeVarTarget, TouchAction, TransformStyle, TransitionBehavior, TransitionProperty,
    TransitionTiming, TwStyle, UserSelect, VariantEntry, VariantKey, VerticalAlign,
    ViewportResolveCtx, Visibility, WhiteSpace, WillChange, WordBreak, ZIndex,
    resolve_border_radius_for_size, evaluate, evaluate_pseudo, evaluate_ref,
    forward_nested_inherited,
    DEFAULT_BORDER_COLOR,
    DEFAULT_RING_COLOR, MAX_GRID_TRACKS,
};

#[cfg(test)]
mod tests;
