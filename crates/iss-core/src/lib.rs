//! `iss-core`: zero-dependency Tailwind CSS v4 utility parser, typed Rust builders,
//! color palette, Ladybird-style 3-phase cascade engine, and runtime-verified CSS serializer.

#![forbid(unsafe_code)]

pub mod builder;
pub mod color;
pub mod css;
pub mod css_color;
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
    lint_classes, parse_classes, parse_classes_spec, parse_classes_spec_with_lints,
    parse_classes_spec_with_theme, parse_classes_spec_with_theme_and_lints,
    parse_classes_with_theme, validate_runtime_selectors, ParseError, TwLintDiagnostic, TwLintKind,
};
pub use schema::{
    ConsumerWitness, Handled, PropBitSet, PropId, PropMeta, PropValue, VerifiedRuntime,
};
pub use style::{
    compute_data, compute_data_with_ctx, escape_css_class_ident, evaluate, evaluate_pseudo,
    evaluate_ref, forward_nested_inherited, resolve_border_radius_for_size, AccentColor,
    AlignContent, AlignItems, AlignSelf, AnPlusB, AnimationPreset, Appearance, AspectRatio,
    AttrKind, AttrTarget, AuthoredCorners, Axes, BackfaceVisibility, BasePropRef, BgAttachment,
    BgBlendMode, BgClip, BgColorKeyword, BgCoord, BgImageKind, BgOrigin, BgPositionPreset,
    BgRepeat, BgSize, BgSizeDim, BgSizePreset, BorderCollapse, BorderColorKeyword, BorderStyle,
    BorderStyles,
    BoxDecorationBreak, BoxSizing, BreakEdge, BreakInside, Breakpoint, CaptionSide, CaretColor,
    ChildPosition, Clear, ColorScheme, ColumnFill, ColumnSpan, Columns, CompactGridTrack,
    CompactShadow, ComputedAnimation,
    ComputedEffects, ComputedInteraction, ComputedLayout, ComputedStyle, ComputedSurface,
    ComputedText, ComputedTextReset, ContainerBreakpoint, ContainerType, ContentValue, Corners,
    Cursor, DecorationColor, DirMask, Display, DropShadowPreset, EvalCtx, EvalEnv, FeatureFlags,
    FieldSizing, FlexDirection, FlexWrap, Float, FontFamily, FontSmoothing, FontStretch, FontStyle,
    FontVariantNumeric, FontWeight, ForcedColorAdjust, GradientDirection, GradientInterp,
    GridAutoFlow, GridLine, GridTemplate, GridTrack, GridTrackBound, Hyphens, InheritedEnv,
    InheritedInteraction, InsetShadowPreset, IntoOptionalStyle, IntraTier, Isolation, IssContrast,
    IssDirection, IssLength, IssOffset, IssPointerKind, IssStyle, IssThemeMode, JustifyContent,
    JustifyItems, JustifySelf, LetterSpacing, LineClamp, LineHeight, ListStyleImage,
    ListStylePosition, ListStyleType, MaskClip, MaskComposite, MaskMode, MaskOrigin, MaskRepeat,
    MaskStops, MaskType, MediaFlags, MediaPref, MixBlendMode, NodeAttr, NodeStateFlags, ObjectFit,
    ObjectPosition, OptF32, OutlineColor, OutlineStyle, Overflow, OverflowWrap, OverscrollBehavior,
    OwnedStyleSpec, PointerEvents, PosAxis, Position, Position2D, Predicate, PredicateFlags, PropertyOrder,
    PseudoElement, RadialExtent, RadialShape, Resize, ResolvedCorners, ResolvedEllipticalCorners,
    ResolvedLineHeight,
    ResolvedStyle, Rule, ScrollBehavior, ScrollSnapAlign, ScrollSnapStop, ScrollSnapStrictness,
    ScrollSnapType, ScrollbarColorPart, ScrollbarGutter, ScrollbarWidth, SelectorAtom,
    SelectorEvalContext, SelectorMarkers, ShadowColor, ShadowPreset, ShapeOutside, Sides,
    SimpleState, StaticStyleSpec, StepPosition, StyleRef, StyleSpec, StyleSpecData, SvgPaint,
    TableLayout, TextAlign, TextColorKeyword, TextDecorationLine, TextDecorationSkipInk,
    TextDecorationStyle, TextDecorationThickness, TextEnv, TextOrientation, TextOverflow,
    TextShadowPreset, TextTransform, TextUnderlineOffset, TextWrap, TokenRule, TouchAction,
    TransformStyle, TransitionBehavior, TransitionProperty, TransitionTiming, TwStyle, UserSelect,
    VariantKey, VerticalAlign, ViewportResolveCtx, Visibility, WhiteSpace, WillChange, WordBreak,
    WritingMode, ZIndex, DEFAULT_BORDER_COLOR,
    DEFAULT_RING_COLOR, MAX_GRID_TRACKS,
};
pub use theme::{IntoThemeEase, IssTheme, ThemeValue};
pub use token::{
    Token, TokenExpr, TokenId, TokenRef, TokenSettable, TokenTable, TokenTyped, TokenValue,
};
pub use values::length::builders as length;
pub use values::{CounterStyle, EasingSpec, LengthExpr, ResolvedLength};

#[cfg(test)]
mod tests;
