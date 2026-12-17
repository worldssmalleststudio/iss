//! Compile-time `.rodata` Rust token emission (`EmitConst`) gated behind `feature = "macro-emit"`.
//!
//! Enabled ONLY by `iss-macros`; disabled in `iss` runtime and `wasm32` builds so zero
//! codegen strings ship in production binaries.

use core::fmt::Write as _;
use std::sync::Arc;

use crate::color::IssColor;
use crate::schema::{PropBitSet, PropId};
use crate::storage::OwnedStorage;
use crate::token::{TokenExpr, TokenId, TokenRef};
use crate::values::{
    AlphaMod, AnimationSpec, BgGradientSlots, BgImageDecl, BgImageSource, BgLayerSpec, BgModifiers,
    BorderImageOutsetDim,
    BorderImageOutsetSpec, BorderImageRepeatMode, BorderImageRepeatSpec, BorderImageSliceDim,
    BorderImageSliceSpec, BorderImageSourceSpec, BorderImageWidthDim, BorderImageWidthSpec,
    BoxShadowDecl,
    BoxShadowItemSpec, BoxShadowSlots, CalcOp, ClipBoxRef, ClipFillRule, ClipPathSpec,
    ClipRadiusSpec, ClipShapeSpec, ColorExpr, ColorOrAuto, CompositorHint, ContainerNameSpec,
    ContainerUnit, ContentSpec, CornerRadiusExpr, CursorSpec, DropShadowOp, EasingSpec,
    FilterChainSpec, FilterDecl,
    FilterOp, FilterOpSpec, FilterSlots, FontFamilyEntrySpec, FontFamilyStackSpec,
    FontFeatureListSpec, FontFeatureTag, GradientKind, GradientSpec, GradientStopSpec,
    GridTemplateSpec, GridTrackBoundSpec, GridTrackSpec, ImageFormat, ImageSource, LengthExpr,
    LetterSpacingExpr, LineHeightExpr, LinearDirection, ListStyleTypeSpec, MaskEdgeStopSpec,
    MaskGradientSlots,
    MaskImageDecl, MaskImageSource, MaskLayerSpec, MaskModifiers, OffsetExpr, PaintImageSpec,
    PathVerb, RadialSizeSpec, RingDecl,
    ScrollbarColorsSpec, SizeExpr, SvgPaintSpec, TransformDecl, TransformOpSpec, TransformSlots,
    TransitionTargetSpec, ViaSlot, ViewportUnit,
};
use crate::{
    AlignContent, AlignItems, AlignSelf, Appearance, AspectRatio, BackfaceVisibility,
    BgAttachment, BgBlendMode, BgClip, BgOrigin, BgRepeat, BgSize, BgSizeDim, BorderCollapse,
    BorderStyle, BoxDecorationBreak, BoxSizing, BreakEdge, BreakInside, CaptionSide, Clear,
    ColorScheme, ColumnFill, ColumnSpan, Columns, ContainerType, Cursor, Display, FieldSizing,
    FlexDirection, FlexWrap,
    Float, FontSmoothing, FontStretch, FontStyle, FontVariantNumeric, FontWeight,
    ForcedColorAdjust, GradientDirection, GradientInterp, GridAutoFlow, GridLine, Hyphens,
    Isolation, IssDirection, JustifyContent, JustifyItems, JustifySelf, LineClamp,
    ListStylePosition, MaskClip, MaskComposite, MaskMode, MaskOrigin, MaskRepeat, MaskType,
    MixBlendMode,
    ObjectFit, OutlineStyle, Overflow, OverflowWrap, OverscrollBehavior,
    PointerEvents, PosAxis, Position, Position2D, RadialExtent, RadialShape, Resize, ScrollBehavior, ScrollSnapAlign,
    ScrollSnapStop, ScrollSnapStrictness, ScrollSnapType, ScrollbarGutter, ScrollbarWidth,
    DropShadowPreset, ShadowPreset, ShapeOutside, StepPosition, TableLayout, TextAlign, TextDecorationLine,
    TextDecorationSkipInk, TextDecorationStyle,
    TextDecorationThickness, TextOrientation, TextOverflow, TextTransform, TextUnderlineOffset, TextWrap,
    TouchAction, TransformStyle, TransitionBehavior, UserSelect, VerticalAlign, Visibility,
    WritingMode,
    WhiteSpace, WordBreak, ZIndex,
};

/// Appends valid Rust `const` expression tokens constructing the [`crate::storage::StaticStorage`]
/// equivalent of `self`, prefixed by `root` (e.g. `"_i"`).
///
/// Adding any new AST payload type to [`crate::schema::PropValue`] fails `cargo check` with
/// `E0277` under `--features macro-emit` unless `EmitConst` is implemented for it.
pub trait EmitConst {
    fn emit_const(&self, out: &mut String, root: &str);
}

#[inline]
fn emit_f32(v: f32, out: &mut String) {
    if v.is_nan() {
        out.push_str("f32::NAN");
    } else if v.is_infinite() {
        if v.is_sign_positive() {
            out.push_str("f32::INFINITY");
        } else {
            out.push_str("f32::NEG_INFINITY");
        }
    } else {
        let _ = write!(out, "{v:?}_f32");
    }
}

impl EmitConst for bool {
    #[inline]
    fn emit_const(&self, out: &mut String, _root: &str) {
        out.push_str(if *self { "true" } else { "false" });
    }
}

impl EmitConst for u8 {
    #[inline]
    fn emit_const(&self, out: &mut String, _root: &str) {
        let _ = write!(out, "{self}_u8");
    }
}

impl EmitConst for u16 {
    #[inline]
    fn emit_const(&self, out: &mut String, _root: &str) {
        let _ = write!(out, "{self}_u16");
    }
}

impl EmitConst for u32 {
    #[inline]
    fn emit_const(&self, out: &mut String, _root: &str) {
        let _ = write!(out, "{self}_u32");
    }
}

impl EmitConst for u64 {
    #[inline]
    fn emit_const(&self, out: &mut String, _root: &str) {
        let _ = write!(out, "{self:#018x}_u64");
    }
}

impl EmitConst for i16 {
    #[inline]
    fn emit_const(&self, out: &mut String, _root: &str) {
        let _ = write!(out, "{self}_i16");
    }
}

impl EmitConst for i32 {
    #[inline]
    fn emit_const(&self, out: &mut String, _root: &str) {
        let _ = write!(out, "{self}_i32");
    }
}

impl EmitConst for f32 {
    #[inline]
    fn emit_const(&self, out: &mut String, _root: &str) {
        emit_f32(*self, out);
    }
}

impl EmitConst for str {
    #[inline]
    fn emit_const(&self, out: &mut String, _root: &str) {
        let _ = write!(out, "{self:?}");
    }
}

impl EmitConst for Arc<str> {
    #[inline]
    fn emit_const(&self, out: &mut String, _root: &str) {
        let _ = write!(out, "{:?}", self.as_ref());
    }
}

impl<T: EmitConst> EmitConst for Option<T> {
    fn emit_const(&self, out: &mut String, root: &str) {
        match self {
            None => out.push_str("::core::option::Option::None"),
            Some(v) => {
                out.push_str("::core::option::Option::Some(");
                v.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl<T: EmitConst> EmitConst for Arc<T> {
    #[inline]
    fn emit_const(&self, out: &mut String, root: &str) {
        out.push('&');
        (**self).emit_const(out, root);
    }
}

impl<T: EmitConst + PartialEq + core::fmt::Debug + 'static> EmitConst
    for crate::storage::RefSpec<OwnedStorage, T>
{
    #[inline]
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(out, "{root}::storage::RefSpec(&");
        (**self).emit_const(out, root);
        out.push(')');
    }
}

impl<T: EmitConst> EmitConst for Arc<[T]> {
    fn emit_const(&self, out: &mut String, root: &str) {
        out.push_str("&[");
        for (i, item) in self.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            item.emit_const(out, root);
        }
        out.push_str("] as &[_]");
    }
}

impl<T: EmitConst, const N: usize> EmitConst for [T; N] {
    fn emit_const(&self, out: &mut String, root: &str) {
        out.push('[');
        for (i, item) in self.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            item.emit_const(out, root);
        }
        out.push(']');
    }
}

impl<A: EmitConst, B: EmitConst> EmitConst for (A, B) {
    fn emit_const(&self, out: &mut String, root: &str) {
        out.push('(');
        self.0.emit_const(out, root);
        out.push_str(", ");
        self.1.emit_const(out, root);
        out.push(')');
    }
}

impl EmitConst for IssColor {
    #[inline]
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::IssColor::rgba({},{},{},{})",
            self.r, self.g, self.b, self.a
        );
    }
}

impl EmitConst for PropId {
    #[inline]
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(out, "{root}::schema::PropId::{self:?}");
    }
}

impl EmitConst for PropBitSet {
    #[inline]
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(out, "{root}::schema::PropBitSet(");
        self.0.emit_const(out, root);
        out.push(')');
    }
}

impl EmitConst for TokenId {
    #[inline]
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(out, "{root}::token::TokenId({:#018x}_u64)", self.0);
    }
}

impl EmitConst for TokenRef<OwnedStorage> {
    #[inline]
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::token::TokenRef::<{root}::storage::StaticStorage> {{ id: "
        );
        self.id.emit_const(out, root);
        out.push_str(", name: ");
        self.name.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for TokenExpr<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let prefix = format!("{root}::token::TokenExpr::<{root}::storage::StaticStorage>");
        match self {
            Self::Color(c) => {
                let _ = write!(out, "{prefix}::Color(");
                c.emit_const(out, root);
                out.push(')');
            }
            Self::Length(l) => {
                let _ = write!(out, "{prefix}::Length(");
                l.emit_const(out, root);
                out.push(')');
            }
            Self::Number(n) => {
                let _ = write!(out, "{prefix}::Number(");
                n.emit_const(out, root);
                out.push(')');
            }
            Self::FontStack(s) => {
                let _ = write!(out, "{prefix}::FontStack(");
                s.emit_const(out, root);
                out.push(')');
            }
            Self::Shadow(s) => {
                let _ = write!(out, "{prefix}::Shadow(");
                s.emit_const(out, root);
                out.push(')');
            }
            Self::Easing(e) => {
                let _ = write!(out, "{prefix}::Easing(");
                e.emit_const(out, root);
                out.push(')');
            }
            Self::Image(i) => {
                let _ = write!(out, "{prefix}::Image(");
                i.emit_const(out, root);
                out.push(')');
            }
            Self::Filter(f) => {
                let _ = write!(out, "{prefix}::Filter(");
                f.emit_const(out, root);
                out.push(')');
            }
            Self::Alias { chain } => {
                let _ = write!(out, "{prefix}::Alias {{ chain: ");
                chain.emit_const(out, root);
                out.push_str(" }");
            }
        }
    }
}

macro_rules! impl_emit_const_unit_enum {
    ($($ty:ident => $path:literal),* $(,)?) => {
        $(
            impl EmitConst for $ty {
                #[inline]
                fn emit_const(&self, out: &mut String, root: &str) {
                    let _ = write!(out, "{root}::{}::{self:?}", $path);
                }
            }
        )*
    };
}

macro_rules! impl_emit_const_newtype_bits {
    ($($ty:ident => $path:literal),* $(,)?) => {
        $(
            impl EmitConst for $ty {
                #[inline]
                fn emit_const(&self, out: &mut String, root: &str) {
                    let _ = write!(out, "{root}::{}({})", $path, self.0);
                }
            }
        )*
    };
}

impl EmitConst for ShapeOutside {
    #[inline]
    fn emit_const(&self, out: &mut String, root: &str) {
        match self {
            Self::None => {
                let _ = write!(out, "{root}::ShapeOutside::None");
            }
            Self::Circle(bp) => {
                let _ = write!(out, "{root}::ShapeOutside::Circle({bp}u16)");
            }
            Self::Ellipse => {
                let _ = write!(out, "{root}::ShapeOutside::Ellipse");
            }
            Self::MarginBox => {
                let _ = write!(out, "{root}::ShapeOutside::MarginBox");
            }
        }
    }
}

impl_emit_const_unit_enum!(
    Display => "Display",
    BoxSizing => "BoxSizing",
    Position => "Position",
    FlexDirection => "FlexDirection",
    FlexWrap => "FlexWrap",
    GridAutoFlow => "GridAutoFlow",
    JustifyContent => "JustifyContent",
    JustifyItems => "JustifyItems",
    JustifySelf => "JustifySelf",
    AlignContent => "AlignContent",
    AlignItems => "AlignItems",
    AlignSelf => "AlignSelf",
    Overflow => "Overflow",
    OverscrollBehavior => "OverscrollBehavior",
    Float => "Float",
    Clear => "Clear",
    WritingMode => "WritingMode",
    TextOrientation => "TextOrientation",
    ObjectFit => "ObjectFit",
    BreakEdge => "BreakEdge",
    BreakInside => "BreakInside",
    ColumnFill => "ColumnFill",
    ColumnSpan => "ColumnSpan",
    BoxDecorationBreak => "BoxDecorationBreak",
    BorderCollapse => "BorderCollapse",
    TableLayout => "TableLayout",
    CaptionSide => "CaptionSide",
    ContainerType => "ContainerType",
    BorderStyle => "BorderStyle",
    OutlineStyle => "OutlineStyle",
    MixBlendMode => "MixBlendMode",
    Isolation => "Isolation",
    TransformStyle => "TransformStyle",
    BackfaceVisibility => "BackfaceVisibility",
    TransitionBehavior => "TransitionBehavior",
    TextDecorationStyle => "TextDecorationStyle",
    TextOverflow => "TextOverflow",
    IssDirection => "IssDirection",
    FontStyle => "FontStyle",
    FontSmoothing => "FontSmoothing",
    TextAlign => "TextAlign",
    TextTransform => "TextTransform",
    TextWrap => "TextWrap",
    WhiteSpace => "WhiteSpace",
    WordBreak => "WordBreak",
    OverflowWrap => "OverflowWrap",
    Hyphens => "Hyphens",
    ListStylePosition => "ListStylePosition",
    Visibility => "Visibility",
    PointerEvents => "PointerEvents",
    Cursor => "Cursor",
    UserSelect => "UserSelect",
    ColorScheme => "ColorScheme",
    ForcedColorAdjust => "ForcedColorAdjust",
    Appearance => "Appearance",
    FieldSizing => "FieldSizing",
    Resize => "Resize",
    ScrollBehavior => "ScrollBehavior",
    ScrollbarWidth => "ScrollbarWidth",
    ScrollbarGutter => "ScrollbarGutter",
    ScrollSnapAlign => "ScrollSnapAlign",
    ScrollSnapStop => "ScrollSnapStop",
    ScrollSnapType => "ScrollSnapType",
    ScrollSnapStrictness => "ScrollSnapStrictness",
    DropShadowPreset => "DropShadowPreset",
    ShadowPreset => "ShadowPreset",
    StepPosition => "StepPosition",
    GradientDirection => "GradientDirection",
    RadialShape => "RadialShape",
    RadialExtent => "RadialExtent",
    GradientInterp => "GradientInterp",
    BgRepeat => "BgRepeat",
    BgOrigin => "BgOrigin",
    BgClip => "BgClip",
    BgAttachment => "BgAttachment",
    BgBlendMode => "BgBlendMode",
    MaskMode => "MaskMode",
    MaskType => "MaskType",
    MaskComposite => "MaskComposite",
    MaskRepeat => "MaskRepeat",
    MaskOrigin => "MaskOrigin",
    MaskClip => "MaskClip",
    ViewportUnit => "values::ViewportUnit",
    ContainerUnit => "values::ContainerUnit",
    ImageFormat => "values::ImageFormat",
    ClipFillRule => "values::ClipFillRule",
    ClipBoxRef => "values::ClipBoxRef",
);

impl_emit_const_newtype_bits!(
    CompositorHint => "values::CompositorHint",
    TextDecorationLine => "TextDecorationLine",
    FontVariantNumeric => "FontVariantNumeric",
    TouchAction => "TouchAction",
);

impl EmitConst for PosAxis {
    fn emit_const(&self, out: &mut String, root: &str) {
        match self {
            Self::Percent(p) => {
                let _ = write!(out, "{root}::PosAxis::Percent(");
                emit_f32(*p, out);
                out.push(')');
            }
            Self::Px(px) => {
                let _ = write!(out, "{root}::PosAxis::Px(");
                emit_f32(*px, out);
                out.push(')');
            }
        }
    }
}

impl EmitConst for Position2D {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(out, "{root}::Position2D {{ x: ");
        self.x.emit_const(out, root);
        out.push_str(", y: ");
        self.y.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for ZIndex {
    fn emit_const(&self, out: &mut String, root: &str) {
        match self {
            Self::Auto => {
                let _ = write!(out, "{root}::ZIndex::Auto");
            }
            Self::Value(v) => {
                let _ = write!(out, "{root}::ZIndex::Value({v}_i16)");
            }
        }
    }
}

impl EmitConst for AspectRatio {
    fn emit_const(&self, out: &mut String, root: &str) {
        match self {
            Self::Auto => {
                let _ = write!(out, "{root}::AspectRatio::Auto");
            }
            Self::Ratio(w, h) => {
                let _ = write!(out, "{root}::AspectRatio::Ratio(");
                emit_f32(*w, out);
                out.push_str(", ");
                emit_f32(*h, out);
                out.push(')');
            }
        }
    }
}

impl EmitConst for Columns {
    fn emit_const(&self, out: &mut String, root: &str) {
        match self {
            Self::Auto => {
                let _ = write!(out, "{root}::Columns::Auto");
            }
            Self::Count(n) => {
                let _ = write!(out, "{root}::Columns::Count({n}_u16)");
            }
            Self::Width(w) => {
                let _ = write!(out, "{root}::Columns::Width(");
                emit_f32(*w, out);
                out.push(')');
            }
            Self::CountAndWidth(n, w) => {
                let _ = write!(out, "{root}::Columns::CountAndWidth({n}_u16, ");
                emit_f32(*w, out);
                out.push(')');
            }
        }
    }
}

impl EmitConst for GridLine {
    fn emit_const(&self, out: &mut String, root: &str) {
        match self {
            Self::Auto => {
                let _ = write!(out, "{root}::GridLine::Auto");
            }
            Self::Line(n) => {
                let _ = write!(out, "{root}::GridLine::Line({n}_i16)");
            }
            Self::Span(n) => {
                let _ = write!(out, "{root}::GridLine::Span({n}_u16)");
            }
        }
    }
}

impl EmitConst for FontWeight {
    fn emit_const(&self, out: &mut String, root: &str) {
        match self {
            Self::Custom(w) => {
                let _ = write!(out, "{root}::FontWeight::Custom({w}_u16)");
            }
            other => {
                let _ = write!(out, "{root}::FontWeight::{other:?}");
            }
        }
    }
}

impl EmitConst for FontStretch {
    fn emit_const(&self, out: &mut String, root: &str) {
        match self {
            Self::Percent(p) => {
                let _ = write!(out, "{root}::FontStretch::Percent({p}_u16)");
            }
            other => {
                let _ = write!(out, "{root}::FontStretch::{other:?}");
            }
        }
    }
}

impl EmitConst for LineClamp {
    fn emit_const(&self, out: &mut String, root: &str) {
        match self {
            Self::None => {
                let _ = write!(out, "{root}::LineClamp::None");
            }
            Self::Lines(n) => {
                let _ = write!(out, "{root}::LineClamp::Lines({n}_u16)");
            }
        }
    }
}

impl EmitConst for TextDecorationThickness {
    fn emit_const(&self, out: &mut String, root: &str) {
        match self {
            Self::Auto => {
                let _ = write!(out, "{root}::TextDecorationThickness::Auto");
            }
            Self::FromFont => {
                let _ = write!(out, "{root}::TextDecorationThickness::FromFont");
            }
            Self::Px(v) => {
                let _ = write!(out, "{root}::TextDecorationThickness::Px(");
                emit_f32(*v, out);
                out.push(')');
            }
        }
    }
}

impl EmitConst for TextUnderlineOffset {
    fn emit_const(&self, out: &mut String, root: &str) {
        match self {
            Self::Auto => {
                let _ = write!(out, "{root}::TextUnderlineOffset::Auto");
            }
            Self::Px(v) => {
                let _ = write!(out, "{root}::TextUnderlineOffset::Px(");
                emit_f32(*v, out);
                out.push(')');
            }
        }
    }
}

impl EmitConst for TextDecorationSkipInk {
    fn emit_const(&self, out: &mut String, root: &str) {
        let var = match self {
            Self::Auto => "Auto",
            Self::None => "None",
            Self::All => "All",
        };
        let _ = write!(out, "{root}::TextDecorationSkipInk::{var}");
    }
}

impl EmitConst for VerticalAlign {
    fn emit_const(&self, out: &mut String, root: &str) {
        match self {
            Self::Px(v) => {
                let _ = write!(out, "{root}::VerticalAlign::Px(");
                emit_f32(*v, out);
                out.push(')');
            }
            other => {
                let _ = write!(out, "{root}::VerticalAlign::{other:?}");
            }
        }
    }
}

impl EmitConst for BgSizeDim {
    fn emit_const(&self, out: &mut String, root: &str) {
        match self {
            Self::Auto => {
                let _ = write!(out, "{root}::BgSizeDim::Auto");
            }
            Self::Percent(v) => {
                let _ = write!(out, "{root}::BgSizeDim::Percent(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Px(v) => {
                let _ = write!(out, "{root}::BgSizeDim::Px(");
                emit_f32(*v, out);
                out.push(')');
            }
        }
    }
}

impl EmitConst for BgSize {
    fn emit_const(&self, out: &mut String, root: &str) {
        match self {
            Self::Auto => {
                let _ = write!(out, "{root}::BgSize::Auto");
            }
            Self::Cover => {
                let _ = write!(out, "{root}::BgSize::Cover");
            }
            Self::Contain => {
                let _ = write!(out, "{root}::BgSize::Contain");
            }
            Self::Custom(w, h) => {
                let _ = write!(out, "{root}::BgSize::Custom(");
                w.emit_const(out, root);
                out.push_str(", ");
                h.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for AlphaMod {
    fn emit_const(&self, out: &mut String, root: &str) {
        match self {
            Self::Fixed(a) => {
                let _ = write!(out, "{root}::values::AlphaMod::Fixed(");
                emit_f32(*a, out);
                out.push(')');
            }
        }
    }
}

impl EmitConst for ColorExpr<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::SCol");
        match self {
            Self::Solid(c) => {
                let _ = write!(out, "{p}::Solid(");
                c.emit_const(out, root);
                out.push(')');
            }
            Self::CurrentColor { alpha } => {
                let _ = write!(out, "{p}::CurrentColor {{ alpha: ");
                alpha.emit_const(out, root);
                out.push_str(" }");
            }
            Self::Inherit => {
                let _ = write!(out, "{p}::Inherit");
            }
            Self::LightDark { light, dark } => {
                let _ = write!(out, "{p}::LightDark {{ light: ");
                light.emit_const(out, root);
                out.push_str(", dark: ");
                dark.emit_const(out, root);
                out.push_str(" }");
            }
            Self::Token {
                token,
                alpha,
                fallback,
            } => {
                let _ = write!(out, "{p}::Token {{ token: ");
                token.emit_const(out, root);
                out.push_str(", alpha: ");
                alpha.emit_const(out, root);
                out.push_str(", fallback: ");
                fallback.emit_const(out, root);
                out.push_str(" }");
            }
            Self::TokenChain {
                tokens,
                alpha,
                fallback,
            } => {
                let _ = write!(out, "{p}::TokenChain {{ tokens: ");
                tokens.emit_const(out, root);
                out.push_str(", alpha: ");
                alpha.emit_const(out, root);
                out.push_str(", fallback: ");
                fallback.emit_const(out, root);
                out.push_str(" }");
            }
        }
    }
}

impl EmitConst for ColorOrAuto<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::SColOrAuto");
        match self {
            Self::Auto => {
                let _ = write!(out, "{p}::Auto");
            }
            Self::Color(c) => {
                let _ = write!(out, "{p}::Color(");
                c.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for CalcOp<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::CalcOp::<{root}::storage::StaticStorage>");
        match self {
            Self::Px(v) => {
                let _ = write!(out, "{p}::Px(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Rem(v) => {
                let _ = write!(out, "{p}::Rem(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Em(v) => {
                let _ = write!(out, "{p}::Em(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Lh(v) => {
                let _ = write!(out, "{p}::Lh(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Percent(v) => {
                let _ = write!(out, "{p}::Percent(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Viewport(u, v) => {
                let _ = write!(out, "{p}::Viewport(");
                u.emit_const(out, root);
                out.push_str(", ");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Container(u, v) => {
                let _ = write!(out, "{p}::Container(");
                u.emit_const(out, root);
                out.push_str(", ");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Token(t) => {
                let _ = write!(out, "{p}::Token(");
                t.emit_const(out, root);
                out.push(')');
            }
            Self::Fallback => {
                let _ = write!(out, "{p}::Fallback");
            }
            Self::Add => {
                let _ = write!(out, "{p}::Add");
            }
            Self::Sub => {
                let _ = write!(out, "{p}::Sub");
            }
            Self::Mul(k) => {
                let _ = write!(out, "{p}::Mul(");
                emit_f32(*k, out);
                out.push(')');
            }
            Self::Div(k) => {
                let _ = write!(out, "{p}::Div(");
                emit_f32(*k, out);
                out.push(')');
            }
            Self::MulBinary => {
                let _ = write!(out, "{p}::MulBinary");
            }
            Self::DivBinary => {
                let _ = write!(out, "{p}::DivBinary");
            }
            Self::Min => {
                let _ = write!(out, "{p}::Min");
            }
            Self::Max => {
                let _ = write!(out, "{p}::Max");
            }
            Self::Clamp => {
                let _ = write!(out, "{p}::Clamp");
            }
            Self::Round(s) => {
                let _ = write!(out, "{p}::Round({root}::values::RoundStrategy::{s:?})");
            }
            Self::Abs => {
                let _ = write!(out, "{p}::Abs");
            }
            Self::Sign => {
                let _ = write!(out, "{p}::Sign");
            }
            Self::Mod => {
                let _ = write!(out, "{p}::Mod");
            }
            Self::RemOp => {
                let _ = write!(out, "{p}::RemOp");
            }
        }
    }
}

impl EmitConst for CornerRadiusExpr<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        if self.y.is_none() {
            if let LengthExpr::Px(v) = self.x {
                let _ = write!(out, "{root}::values::SRad::px(");
                emit_f32(v, out);
                out.push(')');
                return;
            }
            let _ = write!(out, "{root}::values::SRad::uniform(");
            self.x.emit_const(out, root);
            out.push(')');
            return;
        }
        let _ = write!(out, "{root}::values::SRad {{ x: ");
        self.x.emit_const(out, root);
        out.push_str(", y: ");
        self.y.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for LengthExpr<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::SLen");
        match self {
            Self::Px(v) => {
                let _ = write!(out, "{p}::Px(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Rem(v) => {
                let _ = write!(out, "{p}::Rem(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Em(v) => {
                let _ = write!(out, "{p}::Em(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Lh(v) => {
                let _ = write!(out, "{p}::Lh(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Percent(v) => {
                let _ = write!(out, "{p}::Percent(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Viewport(u, v) => {
                let _ = write!(out, "{p}::Viewport(");
                u.emit_const(out, root);
                out.push_str(", ");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Container(u, v) => {
                let _ = write!(out, "{p}::Container(");
                u.emit_const(out, root);
                out.push_str(", ");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Linear { pct, px } => {
                let _ = write!(out, "{p}::Linear {{ pct: ");
                emit_f32(*pct, out);
                out.push_str(", px: ");
                emit_f32(*px, out);
                out.push_str(" }");
            }
            Self::Token { token, fallback_px } => {
                let _ = write!(out, "{p}::Token {{ token: ");
                token.emit_const(out, root);
                out.push_str(", fallback_px: ");
                fallback_px.emit_const(out, root);
                out.push_str(" }");
            }
            Self::Calc(ops) => {
                let _ = write!(out, "{p}::Calc(");
                ops.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for SizeExpr<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::SSize");
        match self {
            Self::Auto => {
                let _ = write!(out, "{p}::Auto");
            }
            Self::None => {
                let _ = write!(out, "{p}::None");
            }
            Self::Length(l) => {
                let _ = write!(out, "{p}::Length(");
                l.emit_const(out, root);
                out.push(')');
            }
            Self::MinContent => {
                let _ = write!(out, "{p}::MinContent");
            }
            Self::MaxContent => {
                let _ = write!(out, "{p}::MaxContent");
            }
            Self::FitContent => {
                let _ = write!(out, "{p}::FitContent");
            }
            Self::Ch(v) => {
                let _ = write!(out, "{p}::Ch(");
                emit_f32(*v, out);
                out.push(')');
            }
        }
    }
}

impl EmitConst for OffsetExpr<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::SOff");
        match self {
            Self::Auto => {
                let _ = write!(out, "{p}::Auto");
            }
            Self::Length(l) => {
                let _ = write!(out, "{p}::Length(");
                l.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for LineHeightExpr<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::LineHeightExpr::<{root}::storage::StaticStorage>");
        match self {
            Self::Normal => {
                let _ = write!(out, "{p}::Normal");
            }
            Self::Relative(r) => {
                let _ = write!(out, "{p}::Relative(");
                emit_f32(*r, out);
                out.push(')');
            }
            Self::Length(l) => {
                let _ = write!(out, "{p}::Length(");
                l.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for LetterSpacingExpr<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::LetterSpacingExpr::<{root}::storage::StaticStorage>");
        match self {
            Self::Normal => {
                let _ = write!(out, "{p}::Normal");
            }
            Self::Length(l) => {
                let _ = write!(out, "{p}::Length(");
                l.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for FontFeatureTag {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::FontFeatureTag {{ tag: [{}_u8, {}_u8, {}_u8, {}_u8], value: {}_u32 }}",
            self.tag[0], self.tag[1], self.tag[2], self.tag[3], self.value
        );
    }
}

impl EmitConst for FontFamilyEntrySpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::FontFamilyEntrySpec::<{root}::storage::StaticStorage>");
        match self {
            Self::Sans => {
                let _ = write!(out, "{p}::Sans");
            }
            Self::Serif => {
                let _ = write!(out, "{p}::Serif");
            }
            Self::Mono => {
                let _ = write!(out, "{p}::Mono");
            }
            Self::Named(s) => {
                let _ = write!(out, "{p}::Named(");
                s.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for ContentSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::ContentSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::Normal => {
                let _ = write!(out, "{p}::Normal");
            }
            Self::None => {
                let _ = write!(out, "{p}::None");
            }
            Self::Text(s) => {
                let _ = write!(out, "{p}::Text(");
                s.emit_const(out, root);
                out.push(')');
            }
            Self::OpenQuote => {
                let _ = write!(out, "{p}::OpenQuote");
            }
            Self::CloseQuote => {
                let _ = write!(out, "{p}::CloseQuote");
            }
        }
    }
}

impl EmitConst for ListStyleTypeSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::ListStyleTypeSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::None => {
                let _ = write!(out, "{p}::None");
            }
            Self::Disc => {
                let _ = write!(out, "{p}::Disc");
            }
            Self::Decimal => {
                let _ = write!(out, "{p}::Decimal");
            }
            Self::CounterName(s) => {
                let _ = write!(out, "{p}::CounterName(");
                s.emit_const(out, root);
                out.push(')');
            }
            Self::Literal(s) => {
                let _ = write!(out, "{p}::Literal(");
                s.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for ImageSource<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::ImageSource::<{root}::storage::StaticStorage>");
        match self {
            Self::LocalFile { path, format } => {
                let _ = write!(out, "{p}::LocalFile {{ path: ");
                path.emit_const(out, root);
                out.push_str(", format: ");
                format.emit_const(out, root);
                out.push_str(" }");
            }
            Self::InlineBytes { bytes, format } => {
                let _ = write!(out, "{p}::InlineBytes {{ bytes: ");
                bytes.emit_const(out, root);
                out.push_str(", format: ");
                format.emit_const(out, root);
                out.push_str(" }");
            }
            Self::InlineSvg { data } => {
                let _ = write!(out, "{p}::InlineSvg {{ data: ");
                data.emit_const(out, root);
                out.push_str(" }");
            }
        }
    }
}

impl EmitConst for CursorSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::CursorSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::Keyword(c) => {
                let _ = write!(out, "{p}::Keyword(");
                c.emit_const(out, root);
                out.push(')');
            }
            Self::Url {
                src,
                hotspot,
                fallback,
            } => {
                let _ = write!(out, "{p}::Url {{ src: ");
                src.emit_const(out, root);
                out.push_str(", hotspot: ");
                hotspot.emit_const(out, root);
                out.push_str(", fallback: ");
                fallback.emit_const(out, root);
                out.push_str(" }");
            }
        }
    }
}

impl EmitConst for ScrollbarColorsSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::ScrollbarColorsSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::Auto => {
                let _ = write!(out, "{p}::Auto");
            }
            Self::Custom {
                thumb,
                track,
                resets_prior,
            } => {
                let _ = write!(out, "{p}::Custom {{ thumb: ");
                thumb.emit_const(out, root);
                out.push_str(", track: ");
                track.emit_const(out, root);
                let _ = write!(out, ", resets_prior: {resets_prior} }}");
            }
        }
    }
}

impl EmitConst for crate::values::DurationExpr<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::DurationExpr");
        match self {
            Self::Ms(ms) => {
                let _ = write!(out, "{p}::Ms(");
                ms.emit_const(out, root);
                out.push(')');
            }
            Self::Initial => {
                let _ = write!(out, "{p}::Initial");
            }
            Self::Token { token, fallback_ms } => {
                let _ = write!(out, "{p}::Token {{ token: ");
                token.emit_const(out, root);
                out.push_str(", fallback_ms: ");
                fallback_ms.emit_const(out, root);
                out.push_str(" }");
            }
        }
    }
}

impl EmitConst for EasingSpec {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::EasingSpec");
        match self {
            Self::Initial => {
                let _ = write!(out, "{p}::Initial");
            }
            Self::Linear => {
                let _ = write!(out, "{p}::Linear");
            }
            Self::EaseIn => {
                let _ = write!(out, "{p}::EaseIn");
            }
            Self::EaseOut => {
                let _ = write!(out, "{p}::EaseOut");
            }
            Self::EaseInOut => {
                let _ = write!(out, "{p}::EaseInOut");
            }
            Self::CubicBezier(pts) => {
                let _ = write!(out, "{p}::CubicBezier(");
                pts.emit_const(out, root);
                out.push(')');
            }
            Self::Steps { count, pos } => {
                let _ = write!(out, "{p}::Steps {{ count: {count}_u16, pos: ");
                pos.emit_const(out, root);
                out.push_str(" }");
            }
        }
    }
}

impl EmitConst for TransitionTargetSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::TransitionTargetSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::None => {
                let _ = write!(out, "{p}::None");
            }
            Self::Default => {
                let _ = write!(out, "{p}::Default");
            }
            Self::All => {
                let _ = write!(out, "{p}::All");
            }
            Self::Colors => {
                let _ = write!(out, "{p}::Colors");
            }
            Self::Opacity => {
                let _ = write!(out, "{p}::Opacity");
            }
            Self::Shadow => {
                let _ = write!(out, "{p}::Shadow");
            }
            Self::Transform => {
                let _ = write!(out, "{p}::Transform");
            }
            Self::Props(props) => {
                let _ = write!(out, "{p}::Props(");
                props.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for AnimationSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::AnimationSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::None => {
                let _ = write!(out, "{p}::None");
            }
            Self::Spin => {
                let _ = write!(out, "{p}::Spin");
            }
            Self::Ping => {
                let _ = write!(out, "{p}::Ping");
            }
            Self::Pulse => {
                let _ = write!(out, "{p}::Pulse");
            }
            Self::Bounce => {
                let _ = write!(out, "{p}::Bounce");
            }
            Self::Custom {
                name,
                duration_ms,
                delay_ms,
                timing,
                iterations,
            } => {
                let _ = write!(out, "{p}::Custom {{ name: ");
                name.emit_const(out, root);
                out.push_str(", duration_ms: ");
                emit_f32(*duration_ms, out);
                out.push_str(", delay_ms: ");
                emit_f32(*delay_ms, out);
                out.push_str(", timing: ");
                timing.emit_const(out, root);
                out.push_str(", iterations: ");
                emit_f32(*iterations, out);
                out.push_str(" }");
            }
        }
    }
}

impl EmitConst for GridTrackBoundSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::GridTrackBoundSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::Auto => {
                let _ = write!(out, "{p}::Auto");
            }
            Self::MinContent => {
                let _ = write!(out, "{p}::MinContent");
            }
            Self::MaxContent => {
                let _ = write!(out, "{p}::MaxContent");
            }
            Self::Fr(v) => {
                let _ = write!(out, "{p}::Fr(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Length(l) => {
                let _ = write!(out, "{p}::Length(");
                l.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for ContainerNameSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::ContainerNameSpec::<{root}::storage::StaticStorage>("
        );
        self.0.emit_const(out, root);
        out.push(')');
    }
}

impl EmitConst for ClipPathSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::ClipPathSpec::<{root}::storage::StaticStorage>("
        );
        self.0.emit_const(out, root);
        out.push(')');
    }
}

impl EmitConst for FontFamilyStackSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::FontFamilyStackSpec::<{root}::storage::StaticStorage>("
        );
        self.0.emit_const(out, root);
        out.push(')');
    }
}

impl EmitConst for FontFeatureListSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::FontFeatureListSpec::<{root}::storage::StaticStorage>("
        );
        self.0.emit_const(out, root);
        out.push(')');
    }
}

impl EmitConst for GridTrackSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::GridTrackSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::Auto => {
                let _ = write!(out, "{p}::Auto");
            }
            Self::MinContent => {
                let _ = write!(out, "{p}::MinContent");
            }
            Self::MaxContent => {
                let _ = write!(out, "{p}::MaxContent");
            }
            Self::Fr(v) => {
                let _ = write!(out, "{p}::Fr(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Length(l) => {
                let _ = write!(out, "{p}::Length(");
                l.emit_const(out, root);
                out.push(')');
            }
            Self::MinMax { min, max } => {
                let _ = write!(out, "{p}::MinMax {{ min: ");
                min.emit_const(out, root);
                out.push_str(", max: ");
                max.emit_const(out, root);
                out.push_str(" }");
            }
        }
    }
}

impl EmitConst for GridTemplateSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::GridTemplateSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::None => {
                let _ = write!(out, "{p}::None");
            }
            Self::Subgrid => {
                let _ = write!(out, "{p}::Subgrid");
            }
            Self::RepeatEqual(n) => {
                let _ = write!(out, "{p}::RepeatEqual({n}_u16)");
            }
            Self::Tracks(ts) => {
                let _ = write!(out, "{p}::Tracks(");
                ts.emit_const(out, root);
                out.push(')');
            }
            Self::AutoRepeat { kind, tracks } => {
                let k = match kind {
                    crate::values::GridAutoRepeatKind::AutoFit => "AutoFit",
                    crate::values::GridAutoRepeatKind::AutoFill => "AutoFill",
                };
                let _ = write!(
                    out,
                    "{p}::AutoRepeat {{ kind: {root}::values::GridAutoRepeatKind::{k}, tracks: "
                );
                tracks.emit_const(out, root);
                out.push_str(" }");
            }
        }
    }
}

impl EmitConst for DropShadowOp {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(out, "{root}::values::DropShadowOp {{ offset_x: ");
        emit_f32(self.offset_x, out);
        out.push_str(", offset_y: ");
        emit_f32(self.offset_y, out);
        out.push_str(", blur_sigma: ");
        emit_f32(self.blur_sigma, out);
        out.push_str(", color: ");
        self.color.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for FilterOp {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::FilterOp");
        match self {
            Self::Blur(v) => {
                let _ = write!(out, "{p}::Blur(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Brightness(v) => {
                let _ = write!(out, "{p}::Brightness(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Contrast(v) => {
                let _ = write!(out, "{p}::Contrast(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Grayscale(v) => {
                let _ = write!(out, "{p}::Grayscale(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::HueRotateDeg(v) => {
                let _ = write!(out, "{p}::HueRotateDeg(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Invert(v) => {
                let _ = write!(out, "{p}::Invert(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Opacity(v) => {
                let _ = write!(out, "{p}::Opacity(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Saturate(v) => {
                let _ = write!(out, "{p}::Saturate(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Sepia(v) => {
                let _ = write!(out, "{p}::Sepia(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::DropShadow(ds) => {
                let _ = write!(out, "{p}::DropShadow(");
                ds.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for FilterOpSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::FilterOpSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::Blur(l) => {
                let _ = write!(out, "{p}::Blur(");
                l.emit_const(out, root);
                out.push(')');
            }
            Self::Brightness(v) => {
                let _ = write!(out, "{p}::Brightness(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Contrast(v) => {
                let _ = write!(out, "{p}::Contrast(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Grayscale(v) => {
                let _ = write!(out, "{p}::Grayscale(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::HueRotateDeg(v) => {
                let _ = write!(out, "{p}::HueRotateDeg(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Invert(v) => {
                let _ = write!(out, "{p}::Invert(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Opacity(v) => {
                let _ = write!(out, "{p}::Opacity(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Saturate(v) => {
                let _ = write!(out, "{p}::Saturate(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Sepia(v) => {
                let _ = write!(out, "{p}::Sepia(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::DropShadow {
                offset_x,
                offset_y,
                blur_sigma,
                color,
            } => {
                let _ = write!(out, "{p}::DropShadow {{ offset_x: ");
                offset_x.emit_const(out, root);
                out.push_str(", offset_y: ");
                offset_y.emit_const(out, root);
                out.push_str(", blur_sigma: ");
                blur_sigma.emit_const(out, root);
                out.push_str(", color: ");
                color.emit_const(out, root);
                out.push_str(" }");
            }
        }
    }
}

impl EmitConst for FilterSlots<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::FilterSlots::<{root}::storage::StaticStorage> {{ blur: "
        );
        self.blur.emit_const(out, root);
        out.push_str(", brightness: ");
        self.brightness.emit_const(out, root);
        out.push_str(", contrast: ");
        self.contrast.emit_const(out, root);
        out.push_str(", grayscale: ");
        self.grayscale.emit_const(out, root);
        out.push_str(", hue_rotate_deg: ");
        self.hue_rotate_deg.emit_const(out, root);
        out.push_str(", invert: ");
        self.invert.emit_const(out, root);
        out.push_str(", opacity: ");
        self.opacity.emit_const(out, root);
        out.push_str(", saturate: ");
        self.saturate.emit_const(out, root);
        out.push_str(", sepia: ");
        self.sepia.emit_const(out, root);
        out.push_str(", drop_shadow: ");
        self.drop_shadow.emit_const(out, root);
        out.push_str(", drop_shadow_preset: ");
        self.drop_shadow_preset.emit_const(out, root);
        out.push_str(", drop_shadow_color: ");
        self.drop_shadow_color.emit_const(out, root);
        out.push_str(", drop_shadow_alpha: ");
        self.drop_shadow_alpha.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for FilterChainSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::FilterChainSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::Concrete(ops) => {
                let _ = write!(out, "{p}::Concrete(");
                ops.emit_const(out, root);
                out.push(')');
            }
            Self::Expr(ops) => {
                let _ = write!(out, "{p}::Expr(");
                ops.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for FilterDecl<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::FilterDecl::<{root}::storage::StaticStorage>");
        match self {
            Self::Explicit(chain) => {
                let _ = write!(out, "{p}::Explicit(");
                chain.emit_const(out, root);
                out.push(')');
            }
            Self::Slots {
                slots,
                resets_prior,
            } => {
                let _ = write!(out, "{p}::Slots {{ slots: ");
                slots.emit_const(out, root);
                out.push_str(", resets_prior: ");
                resets_prior.emit_const(out, root);
                out.push_str(" }");
            }
        }
    }
}

impl EmitConst for LinearDirection {
    fn emit_const(&self, out: &mut String, root: &str) {
        match self {
            Self::AngleDeg(d) => {
                let _ = write!(out, "{root}::values::LinearDirection::AngleDeg(");
                emit_f32(*d, out);
                out.push(')');
            }
            Self::SideOrCorner(dir) => {
                let _ = write!(out, "{root}::values::LinearDirection::SideOrCorner(");
                dir.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for RadialSizeSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::RadialSizeSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::Extent(e) => {
                let _ = write!(out, "{p}::Extent(");
                e.emit_const(out, root);
                out.push(')');
            }
            Self::ExplicitCircle(r) => {
                let _ = write!(out, "{p}::ExplicitCircle(");
                r.emit_const(out, root);
                out.push(')');
            }
            Self::ExplicitEllipse(rx, ry) => {
                let _ = write!(out, "{p}::ExplicitEllipse(");
                rx.emit_const(out, root);
                out.push_str(", ");
                ry.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for GradientKind<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::GradientKind::<{root}::storage::StaticStorage>");
        match self {
            Self::Linear { direction } => {
                let _ = write!(out, "{p}::Linear {{ direction: ");
                direction.emit_const(out, root);
                out.push_str(" }");
            }
            Self::Radial {
                shape,
                size,
                center,
            } => {
                let _ = write!(out, "{p}::Radial {{ shape: ");
                shape.emit_const(out, root);
                out.push_str(", size: ");
                size.emit_const(out, root);
                out.push_str(", center: ");
                center.emit_const(out, root);
                out.push_str(" }");
            }
            Self::Conic {
                from_angle_deg,
                center,
            } => {
                let _ = write!(out, "{p}::Conic {{ from_angle_deg: ");
                emit_f32(*from_angle_deg, out);
                out.push_str(", center: ");
                center.emit_const(out, root);
                out.push_str(" }");
            }
        }
    }
}

impl EmitConst for GradientStopSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::GradientStopSpec::<{root}::storage::StaticStorage> {{ color: "
        );
        self.color.emit_const(out, root);
        out.push_str(", position: ");
        self.position.emit_const(out, root);
        out.push_str(", position_end: ");
        self.position_end.emit_const(out, root);
        out.push_str(", hint: ");
        self.hint.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for GradientSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::GradientSpec::<{root}::storage::StaticStorage> {{ kind: "
        );
        self.kind.emit_const(out, root);
        out.push_str(", repeating: ");
        self.repeating.emit_const(out, root);
        out.push_str(", interp: ");
        self.interp.emit_const(out, root);
        out.push_str(", stops: ");
        self.stops.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for PaintImageSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::PaintImageSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::Gradient(g) => {
                let _ = write!(out, "{p}::Gradient(");
                g.emit_const(out, root);
                out.push(')');
            }
            Self::Image(i) => {
                let _ = write!(out, "{p}::Image(");
                i.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for BgLayerSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::BgLayerSpec::<{root}::storage::StaticStorage> {{ source: "
        );
        self.source.emit_const(out, root);
        out.push_str(", size: ");
        self.size.emit_const(out, root);
        out.push_str(", position: ");
        self.position.emit_const(out, root);
        out.push_str(", repeat: ");
        self.repeat.emit_const(out, root);
        out.push_str(", origin: ");
        self.origin.emit_const(out, root);
        out.push_str(", clip: ");
        self.clip.emit_const(out, root);
        out.push_str(", attachment: ");
        self.attachment.emit_const(out, root);
        out.push_str(", blend: ");
        self.blend.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for ViaSlot<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::ViaSlot::<{root}::storage::StaticStorage>");
        match self {
            Self::Unset => {
                let _ = write!(out, "{p}::Unset");
            }
            Self::Cleared => {
                let _ = write!(out, "{p}::Cleared");
            }
            Self::Set(s) => {
                let _ = write!(out, "{p}::Set(");
                s.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for BgGradientSlots<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::BgGradientSlots::<{root}::storage::StaticStorage> {{ kind: "
        );
        self.kind.emit_const(out, root);
        out.push_str(", radial_shape: ");
        self.radial_shape.emit_const(out, root);
        out.push_str(", radial_extent: ");
        self.radial_extent.emit_const(out, root);
        out.push_str(", interp: ");
        self.interp.emit_const(out, root);
        out.push_str(", grad_at: ");
        self.grad_at.emit_const(out, root);
        out.push_str(", from: ");
        self.from.emit_const(out, root);
        out.push_str(", from_pos: ");
        self.from_pos.emit_const(out, root);
        out.push_str(", via: ");
        self.via.emit_const(out, root);
        out.push_str(", via_pos: ");
        self.via_pos.emit_const(out, root);
        out.push_str(", to: ");
        self.to.emit_const(out, root);
        out.push_str(", to_pos: ");
        self.to_pos.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for BgModifiers<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::BgModifiers::<{root}::storage::StaticStorage> {{ size: "
        );
        self.size.emit_const(out, root);
        out.push_str(", size_list: ");
        self.size_list.emit_const(out, root);
        out.push_str(", position: ");
        self.position.emit_const(out, root);
        out.push_str(", position_list: ");
        self.position_list.emit_const(out, root);
        out.push_str(", repeat: ");
        self.repeat.emit_const(out, root);
        out.push_str(", repeat_list: ");
        self.repeat_list.emit_const(out, root);
        out.push_str(", origin: ");
        self.origin.emit_const(out, root);
        out.push_str(", origin_list: ");
        self.origin_list.emit_const(out, root);
        out.push_str(", attachment: ");
        self.attachment.emit_const(out, root);
        out.push_str(", blend: ");
        self.blend.emit_const(out, root);
        out.push_str(", blend_list: ");
        self.blend_list.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for BgImageSource<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::BgImageSource::<{root}::storage::StaticStorage>");
        match self {
            Self::Unset => {
                let _ = write!(out, "{p}::Unset");
            }
            Self::None => {
                let _ = write!(out, "{p}::None");
            }
            Self::Explicit(layers) => {
                let _ = write!(out, "{p}::Explicit(");
                layers.emit_const(out, root);
                out.push(')');
            }
            Self::Slots {
                slots,
                resets_prior,
            } => {
                let _ = write!(out, "{p}::Slots {{ slots: ");
                slots.emit_const(out, root);
                out.push_str(", resets_prior: ");
                resets_prior.emit_const(out, root);
                out.push_str(" }");
            }
        }
    }
}

impl EmitConst for BgImageDecl<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::BgImageDecl::<{root}::storage::StaticStorage> {{ source: "
        );
        self.source.emit_const(out, root);
        out.push_str(", modifiers: ");
        self.modifiers.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for MaskLayerSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::MaskLayerSpec::<{root}::storage::StaticStorage> {{ source: "
        );
        self.source.emit_const(out, root);
        out.push_str(", mode: ");
        self.mode.emit_const(out, root);
        out.push_str(", composite: ");
        self.composite.emit_const(out, root);
        out.push_str(", size: ");
        self.size.emit_const(out, root);
        out.push_str(", position: ");
        self.position.emit_const(out, root);
        out.push_str(", repeat: ");
        self.repeat.emit_const(out, root);
        out.push_str(", origin: ");
        self.origin.emit_const(out, root);
        out.push_str(", clip: ");
        self.clip.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for MaskEdgeStopSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::MaskEdgeStopSpec::<{root}::storage::StaticStorage> {{ from_color: "
        );
        self.from_color.emit_const(out, root);
        out.push_str(", from_pos: ");
        self.from_pos.emit_const(out, root);
        out.push_str(", to_color: ");
        self.to_color.emit_const(out, root);
        out.push_str(", to_pos: ");
        self.to_pos.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for MaskGradientSlots<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::MaskGradientSlots::<{root}::storage::StaticStorage> {{ linear_angle: "
        );
        self.linear_angle.emit_const(out, root);
        out.push_str(", linear_stops: ");
        self.linear_stops.emit_const(out, root);
        out.push_str(", radial_explicit: ");
        self.radial_explicit.emit_const(out, root);
        out.push_str(", radial_shape: ");
        self.radial_shape.emit_const(out, root);
        out.push_str(", radial_extent: ");
        self.radial_extent.emit_const(out, root);
        out.push_str(", radial_at: ");
        self.radial_at.emit_const(out, root);
        out.push_str(", radial_stops: ");
        self.radial_stops.emit_const(out, root);
        out.push_str(", conic_angle: ");
        self.conic_angle.emit_const(out, root);
        out.push_str(", conic_stops: ");
        self.conic_stops.emit_const(out, root);
        out.push_str(", edge_stops: ");
        self.edge_stops.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for MaskModifiers<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::MaskModifiers::<{root}::storage::StaticStorage> {{ mode: "
        );
        self.mode.emit_const(out, root);
        out.push_str(", mode_list: ");
        self.mode_list.emit_const(out, root);
        out.push_str(", mask_type: ");
        self.mask_type.emit_const(out, root);
        out.push_str(", composite: ");
        self.composite.emit_const(out, root);
        out.push_str(", composite_list: ");
        self.composite_list.emit_const(out, root);
        out.push_str(", size: ");
        self.size.emit_const(out, root);
        out.push_str(", size_list: ");
        self.size_list.emit_const(out, root);
        out.push_str(", position: ");
        self.position.emit_const(out, root);
        out.push_str(", position_list: ");
        self.position_list.emit_const(out, root);
        out.push_str(", repeat: ");
        self.repeat.emit_const(out, root);
        out.push_str(", repeat_list: ");
        self.repeat_list.emit_const(out, root);
        out.push_str(", origin: ");
        self.origin.emit_const(out, root);
        out.push_str(", origin_list: ");
        self.origin_list.emit_const(out, root);
        out.push_str(", clip: ");
        self.clip.emit_const(out, root);
        out.push_str(", clip_list: ");
        self.clip_list.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for MaskImageSource<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::MaskImageSource::<{root}::storage::StaticStorage>");
        match self {
            Self::Unset => {
                let _ = write!(out, "{p}::Unset");
            }
            Self::None => {
                let _ = write!(out, "{p}::None");
            }
            Self::Explicit(layers) => {
                let _ = write!(out, "{p}::Explicit(");
                layers.emit_const(out, root);
                out.push(')');
            }
            Self::Slots {
                slots,
                resets_prior,
            } => {
                let _ = write!(out, "{p}::Slots {{ slots: ");
                slots.emit_const(out, root);
                out.push_str(", resets_prior: ");
                resets_prior.emit_const(out, root);
                out.push_str(" }");
            }
        }
    }
}

impl EmitConst for MaskImageDecl<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::MaskImageDecl::<{root}::storage::StaticStorage> {{ source: "
        );
        self.source.emit_const(out, root);
        out.push_str(", modifiers: ");
        self.modifiers.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for PathVerb {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::PathVerb");
        match self {
            Self::MoveTo(x, y) => {
                let _ = write!(out, "{p}::MoveTo(");
                emit_f32(*x, out);
                out.push_str(", ");
                emit_f32(*y, out);
                out.push(')');
            }
            Self::LineTo(x, y) => {
                let _ = write!(out, "{p}::LineTo(");
                emit_f32(*x, out);
                out.push_str(", ");
                emit_f32(*y, out);
                out.push(')');
            }
            Self::QuadTo(x1, y1, x2, y2) => {
                let _ = write!(out, "{p}::QuadTo(");
                emit_f32(*x1, out);
                out.push_str(", ");
                emit_f32(*y1, out);
                out.push_str(", ");
                emit_f32(*x2, out);
                out.push_str(", ");
                emit_f32(*y2, out);
                out.push(')');
            }
            Self::CubicTo(x1, y1, x2, y2, x3, y3) => {
                let _ = write!(out, "{p}::CubicTo(");
                emit_f32(*x1, out);
                out.push_str(", ");
                emit_f32(*y1, out);
                out.push_str(", ");
                emit_f32(*x2, out);
                out.push_str(", ");
                emit_f32(*y2, out);
                out.push_str(", ");
                emit_f32(*x3, out);
                out.push_str(", ");
                emit_f32(*y3, out);
                out.push(')');
            }
            Self::Close => {
                let _ = write!(out, "{p}::Close");
            }
        }
    }
}

impl EmitConst for ClipRadiusSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::ClipRadiusSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::Length(l) => {
                let _ = write!(out, "{p}::Length(");
                l.emit_const(out, root);
                out.push(')');
            }
            Self::ClosestSide => {
                let _ = write!(out, "{p}::ClosestSide");
            }
            Self::FarthestSide => {
                let _ = write!(out, "{p}::FarthestSide");
            }
        }
    }
}

impl EmitConst for ClipShapeSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::ClipShapeSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::None => {
                let _ = write!(out, "{p}::None");
            }
            Self::Inset {
                top,
                right,
                bottom,
                left,
                radius,
                ref_box,
            } => {
                let _ = write!(out, "{p}::Inset {{ top: ");
                top.emit_const(out, root);
                out.push_str(", right: ");
                right.emit_const(out, root);
                out.push_str(", bottom: ");
                bottom.emit_const(out, root);
                out.push_str(", left: ");
                left.emit_const(out, root);
                out.push_str(", radius: ");
                radius.emit_const(out, root);
                out.push_str(", ref_box: ");
                ref_box.emit_const(out, root);
                out.push_str(" }");
            }
            Self::Circle {
                radius,
                center,
                ref_box,
            } => {
                let _ = write!(out, "{p}::Circle {{ radius: ");
                radius.emit_const(out, root);
                out.push_str(", center: ");
                center.emit_const(out, root);
                out.push_str(", ref_box: ");
                ref_box.emit_const(out, root);
                out.push_str(" }");
            }
            Self::Ellipse {
                rx,
                ry,
                center,
                ref_box,
            } => {
                let _ = write!(out, "{p}::Ellipse {{ rx: ");
                rx.emit_const(out, root);
                out.push_str(", ry: ");
                ry.emit_const(out, root);
                out.push_str(", center: ");
                center.emit_const(out, root);
                out.push_str(", ref_box: ");
                ref_box.emit_const(out, root);
                out.push_str(" }");
            }
            Self::Polygon {
                fill_rule,
                points,
                ref_box,
            } => {
                let _ = write!(out, "{p}::Polygon {{ fill_rule: ");
                fill_rule.emit_const(out, root);
                out.push_str(", points: ");
                points.emit_const(out, root);
                out.push_str(", ref_box: ");
                ref_box.emit_const(out, root);
                out.push_str(" }");
            }
            Self::Path {
                fill_rule,
                verbs,
                ref_box,
            } => {
                let _ = write!(out, "{p}::Path {{ fill_rule: ");
                fill_rule.emit_const(out, root);
                out.push_str(", verbs: ");
                verbs.emit_const(out, root);
                out.push_str(", ref_box: ");
                ref_box.emit_const(out, root);
                out.push_str(" }");
            }
        }
    }
}

impl EmitConst for TransformOpSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::TransformOpSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::Translate3d(x, y, z) => {
                let _ = write!(out, "{p}::Translate3d(");
                x.emit_const(out, root);
                out.push_str(", ");
                y.emit_const(out, root);
                out.push_str(", ");
                z.emit_const(out, root);
                out.push(')');
            }
            Self::Scale3d(x, y, z) => {
                let _ = write!(out, "{p}::Scale3d(");
                emit_f32(*x, out);
                out.push_str(", ");
                emit_f32(*y, out);
                out.push_str(", ");
                emit_f32(*z, out);
                out.push(')');
            }
            Self::Rotate3d(x, y, z, deg) => {
                let _ = write!(out, "{p}::Rotate3d(");
                emit_f32(*x, out);
                out.push_str(", ");
                emit_f32(*y, out);
                out.push_str(", ");
                emit_f32(*z, out);
                out.push_str(", ");
                emit_f32(*deg, out);
                out.push(')');
            }
            Self::Skew(x, y) => {
                let _ = write!(out, "{p}::Skew(");
                emit_f32(*x, out);
                out.push_str(", ");
                emit_f32(*y, out);
                out.push(')');
            }
            Self::Perspective(l) => {
                let _ = write!(out, "{p}::Perspective(");
                l.emit_const(out, root);
                out.push(')');
            }
            Self::Matrix3d(m) => {
                let _ = write!(out, "{p}::Matrix3d(");
                m.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for TransformSlots<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::TransformSlots::<{root}::storage::StaticStorage> {{ translate_x: "
        );
        self.translate_x.emit_const(out, root);
        out.push_str(", translate_y: ");
        self.translate_y.emit_const(out, root);
        out.push_str(", translate_z: ");
        self.translate_z.emit_const(out, root);
        out.push_str(", translate_resets_prior: ");
        self.translate_resets_prior.emit_const(out, root);
        out.push_str(", scale_x: ");
        self.scale_x.emit_const(out, root);
        out.push_str(", scale_y: ");
        self.scale_y.emit_const(out, root);
        out.push_str(", scale_z: ");
        self.scale_z.emit_const(out, root);
        out.push_str(", scale_resets_prior: ");
        self.scale_resets_prior.emit_const(out, root);
        out.push_str(", rotate_x_deg: ");
        self.rotate_x_deg.emit_const(out, root);
        out.push_str(", rotate_y_deg: ");
        self.rotate_y_deg.emit_const(out, root);
        out.push_str(", rotate_z_deg: ");
        self.rotate_z_deg.emit_const(out, root);
        out.push_str(", rotate_resets_prior: ");
        self.rotate_resets_prior.emit_const(out, root);
        out.push_str(", skew_x_deg: ");
        self.skew_x_deg.emit_const(out, root);
        out.push_str(", skew_y_deg: ");
        self.skew_y_deg.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for TransformDecl<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::TransformDecl::<{root}::storage::StaticStorage>");
        match self {
            Self::None => {
                let _ = write!(out, "{p}::None");
            }
            Self::Explicit(ops) => {
                let _ = write!(out, "{p}::Explicit(");
                ops.emit_const(out, root);
                out.push(')');
            }
            Self::Slots {
                slots,
                resets_prior,
            } => {
                let _ = write!(out, "{p}::Slots {{ slots: ");
                slots.emit_const(out, root);
                out.push_str(", resets_prior: ");
                resets_prior.emit_const(out, root);
                out.push_str(" }");
            }
        }
    }
}

impl EmitConst for BorderImageSourceSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::BorderImageSourceSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::None => {
                let _ = write!(out, "{p}::None");
            }
            Self::Image(img) => {
                let _ = write!(out, "{p}::Image(");
                img.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for BorderImageSliceDim {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::BorderImageSliceDim");
        match self {
            Self::Number(v) => {
                let _ = write!(out, "{p}::Number(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Percent(v) => {
                let _ = write!(out, "{p}::Percent(");
                emit_f32(*v, out);
                out.push(')');
            }
        }
    }
}

impl EmitConst for BorderImageSliceSpec {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(out, "{root}::values::BorderImageSliceSpec {{ sides: [");
        for (i, s) in self.sides.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            s.emit_const(out, root);
        }
        let _ = write!(out, "], fill: {} }}", self.fill);
    }
}

impl EmitConst for BorderImageWidthDim<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::BorderImageWidthDim::<{root}::storage::StaticStorage>");
        match self {
            Self::Number(v) => {
                let _ = write!(out, "{p}::Number(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Length(l) => {
                let _ = write!(out, "{p}::Length(");
                l.emit_const(out, root);
                out.push(')');
            }
            Self::Auto => {
                let _ = write!(out, "{p}::Auto");
            }
        }
    }
}

impl EmitConst for BorderImageWidthSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::BorderImageWidthSpec::<{root}::storage::StaticStorage> {{ sides: ["
        );
        for (i, s) in self.sides.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            s.emit_const(out, root);
        }
        out.push_str("] }");
    }
}

impl EmitConst for BorderImageOutsetDim<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::BorderImageOutsetDim::<{root}::storage::StaticStorage>");
        match self {
            Self::Number(v) => {
                let _ = write!(out, "{p}::Number(");
                emit_f32(*v, out);
                out.push(')');
            }
            Self::Length(l) => {
                let _ = write!(out, "{p}::Length(");
                l.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

impl EmitConst for BorderImageOutsetSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::BorderImageOutsetSpec::<{root}::storage::StaticStorage> {{ sides: ["
        );
        for (i, s) in self.sides.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            s.emit_const(out, root);
        }
        out.push_str("] }");
    }
}

impl EmitConst for BorderImageRepeatMode {
    fn emit_const(&self, out: &mut String, root: &str) {
        let v = match self {
            Self::Stretch => "Stretch",
            Self::Repeat => "Repeat",
            Self::Round => "Round",
            Self::Space => "Space",
        };
        let _ = write!(out, "{root}::values::BorderImageRepeatMode::{v}");
    }
}

impl EmitConst for BorderImageRepeatSpec {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(out, "{root}::values::BorderImageRepeatSpec {{ x: ");
        self.x.emit_const(out, root);
        out.push_str(", y: ");
        self.y.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for BoxShadowItemSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::BoxShadowItemSpec::<{root}::storage::StaticStorage> {{ inset: "
        );
        self.inset.emit_const(out, root);
        out.push_str(", offset_x: ");
        self.offset_x.emit_const(out, root);
        out.push_str(", offset_y: ");
        self.offset_y.emit_const(out, root);
        out.push_str(", blur: ");
        self.blur.emit_const(out, root);
        out.push_str(", spread: ");
        self.spread.emit_const(out, root);
        out.push_str(", color: ");
        self.color.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for BoxShadowSlots<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::BoxShadowSlots::<{root}::storage::StaticStorage> {{ outer_preset: "
        );
        self.outer_preset.emit_const(out, root);
        out.push_str(", outer_color: ");
        self.outer_color.emit_const(out, root);
        out.push_str(", outer_alpha: ");
        self.outer_alpha.emit_const(out, root);
        out.push_str(", inset_preset: ");
        self.inset_preset.emit_const(out, root);
        out.push_str(", inset_color: ");
        self.inset_color.emit_const(out, root);
        out.push_str(", inset_alpha: ");
        self.inset_alpha.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for BoxShadowDecl<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::BoxShadowDecl::<{root}::storage::StaticStorage>");
        match self {
            Self::None => {
                let _ = write!(out, "{p}::None");
            }
            Self::Explicit(items) => {
                let _ = write!(out, "{p}::Explicit(");
                items.emit_const(out, root);
                out.push(')');
            }
            Self::Slots {
                slots,
                resets_prior,
            } => {
                let _ = write!(out, "{p}::Slots {{ slots: ");
                slots.emit_const(out, root);
                out.push_str(", resets_prior: ");
                resets_prior.emit_const(out, root);
                out.push_str(" }");
            }
        }
    }
}

impl EmitConst for RingDecl<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let _ = write!(
            out,
            "{root}::values::RingDecl::<{root}::storage::StaticStorage> {{ width: "
        );
        self.width.emit_const(out, root);
        out.push_str(", color: ");
        self.color.emit_const(out, root);
        out.push_str(", inset: ");
        self.inset.emit_const(out, root);
        out.push_str(", inset_width: ");
        self.inset_width.emit_const(out, root);
        out.push_str(", inset_color: ");
        self.inset_color.emit_const(out, root);
        out.push_str(" }");
    }
}

impl EmitConst for SvgPaintSpec<OwnedStorage> {
    fn emit_const(&self, out: &mut String, root: &str) {
        let p = format!("{root}::values::SvgPaintSpec::<{root}::storage::StaticStorage>");
        match self {
            Self::Unset => {
                let _ = write!(out, "{p}::Unset");
            }
            Self::None => {
                let _ = write!(out, "{p}::None");
            }
            Self::Inherit => {
                let _ = write!(out, "{p}::Inherit");
            }
            Self::Current => {
                let _ = write!(out, "{p}::Current");
            }
            Self::Color(c) => {
                let _ = write!(out, "{p}::Color(");
                c.emit_const(out, root);
                out.push(')');
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::PropValue;

    #[test]
    fn emit_const_formats_prop_value_and_token_ref() {
        let val = PropValue::<OwnedStorage>::BackgroundColor(ColorExpr::Token {
            token: TokenRef::from_owned_name("--brand"),
            alpha: Some(AlphaMod::Fixed(0.8)),
            fallback: None,
        });
        let mut out = String::new();
        val.emit_const(&mut out, "_i");
        assert!(out.contains("_i::schema::SVal::BackgroundColor("));
        assert!(out.contains("_i::values::SCol::Token"));
        assert!(out.contains("\"--brand\""));
        assert!(out.contains("AlphaMod::Fixed(0.8_f32)"));
    }
}
