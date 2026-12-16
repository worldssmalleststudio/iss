//! Typed CSS value ASTs for ISS v0.4 (zero raw-string escape hatches).
//!
//! All authored ASTs are parameterized by [`crate::storage::Storage`] so `StaticStorage`
//! instantiations live cleanly in `.rodata` (`!core::mem::needs_drop()`).

pub mod background;
pub mod clip;
pub mod filter;
pub mod length;
pub mod schema_types;
pub mod transform;

pub use background::{
    decode_base64_bytes, parse_css_paint_image_list,
    resolve_gradient_to_concrete, resolve_image_source, BackgroundStack, BgGradientSlots,
    BgImageDecl, BgImageSource, BgLayerSpec, BgModifiers, ComputedBgLayer, ComputedMaskLayer,
    ConcreteGradient, GradientKind, GradientSpec, GradientStopSpec, ImageFormat, ImageSource,
    LinearDirection, MaskEdgeStopSpec, MaskGradientSlots, MaskImageDecl, MaskImageSource,
    MaskLayerSpec, MaskModifiers, MaskStack, PaintImage, PaintImageSpec, RadialSizeSpec,
    ResolvedGradientKind, ResolvedGradientStop, ResolvedImageSource, ViaSlot,
};
pub use clip::{
    flatten_path_to_subpaths, parse_css_clip_path, parse_svg_path_verbs, rounded_rect_sdf_local,
    ClipBoxRef, ClipFillRule, ClipRadius, ClipRadiusSpec, ClipShape, ClipShapeSpec, PathVerb,
    ResolvedClipGeometry,
};
pub use filter::{
    compile_filter_passes, parse_css_filter_chain, BackdropFilterDecl, ColorFilterOp, DropShadowOp,
    FilterChain, FilterChainSpec, FilterDecl, FilterOp, FilterOpSpec, FilterPass, FilterSlots,
};
pub use length::{
    CalcOp, ContainerUnit, LengthExpr, ResolvedCalcOp, ResolvedLength, RoundStrategy, ViewportUnit,
};
pub use schema_types::{
    AnimationSpec, BorderImageOutsetDim, BorderImageOutsetSpec, BorderImageRepeatMode,
    BorderImageRepeatSpec, BorderImageSliceDim, BorderImageSliceSpec, BorderImageSourceSpec,
    BorderImageWidthDim, BorderImageWidthSpec, BoxShadowDecl, BoxShadowItemSpec, BoxShadowList,
    BoxShadowSlots, ClipPathSpec, ColorOrAuto, ContainerNameSpec, ContentSpec, CounterStyle,
    CursorSpec,
    DurationExpr, EasingSpec, FontFamilyEntrySpec, FontFamilyStackSpec, FontFeatureListSpec,
    GridAutoRepeatKind, GridTemplateSpec, GridTrackBoundSpec, GridTrackSpec, LetterSpacingExpr,
    LineHeightExpr,
    ListStyleTypeSpec, OffsetExpr, ResolvedAnimationSpec, ResolvedBorderImage,
    ResolvedBorderImageOutset, ResolvedBorderImageOutsetDim, ResolvedBorderImageWidth,
    ResolvedBorderImageWidthDim, ResolvedBoxShadow, ResolvedColumnRule, ResolvedContent,
    ResolvedCursor,
    ResolvedGridTemplate, ResolvedGridTrack, ResolvedGridTrackBound, ResolvedListStyleType,
    ResolvedOffset, ResolvedOutline, ResolvedRing, ResolvedScrollbarColors, ResolvedSize,
    ResolvedTransitionTarget, RingDecl, ScrollbarColorsSpec, SizeExpr, SvgPaintSpec,
    TransitionTargetSpec,
};
pub use transform::{
    CompositorHint, TransformDecl, TransformList, TransformOp, TransformOpSpec, TransformSlots,
};

use crate::color::IssColor;
use crate::storage::{CowStr, OwnedStorage, SmallCopyCow, SmallCow, StaticStorage, Storage};
use crate::token::{TokenId, TokenRef};
use crate::{
    Cursor, FontSmoothing, FontStretch, FontStyle, FontVariantNumeric, FontWeight, Hyphens,
    IssDirection, ListStylePosition, OverflowWrap, PointerEvents, TextAlign, TextOrientation,
    TextTransform, TextWrap, Visibility, WhiteSpace, WordBreak, WritingMode,
};

/// Alpha modifier attached to an authored color expression (`/80`, `/[0.37]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AlphaMod {
    Fixed(f32),
}

/// Authored color expression inside `StyleSpecData<S>`.
#[derive(Debug, Clone, PartialEq)]
pub enum ColorExpr<S: Storage> {
    Solid(IssColor),
    CurrentColor { alpha: Option<AlphaMod> },
    Inherit,
    Token {
        token: TokenRef<S>,
        alpha: Option<AlphaMod>,
        fallback: Option<IssColor>,
    },
    /// Nested CSS variable fallback chain `var(--a, var(--b, fallback))`.
    TokenChain {
        tokens: S::Slice<TokenRef<S>>,
        alpha: Option<AlphaMod>,
        fallback: Option<IssColor>,
    },
    /// CSS Color 5 `light-dark(<light>, <dark>)`, resolved against the element's used
    /// `color-scheme` (own `scheme-*` or the inherited ancestor scheme).
    LightDark { light: IssColor, dark: IssColor },
}

impl Copy for ColorExpr<StaticStorage> {}

impl<S: Storage> ColorExpr<S> {
    pub fn to_owned_expr(&self) -> ColorExpr<OwnedStorage> {
        match self {
            Self::Solid(c) => ColorExpr::Solid(*c),
            Self::CurrentColor { alpha } => ColorExpr::CurrentColor { alpha: *alpha },
            Self::Inherit => ColorExpr::Inherit,
            Self::LightDark { light, dark } => ColorExpr::LightDark {
                light: *light,
                dark: *dark,
            },
            Self::Token {
                token,
                alpha,
                fallback,
            } => ColorExpr::Token {
                token: token.to_owned_ref(),
                alpha: *alpha,
                fallback: *fallback,
            },
            Self::TokenChain {
                tokens,
                alpha,
                fallback,
            } => {
                let owned: Vec<TokenRef<OwnedStorage>> =
                    tokens.as_ref().iter().map(TokenRef::to_owned_ref).collect();
                ColorExpr::TokenChain {
                    tokens: std::sync::Arc::from(owned),
                    alpha: *alpha,
                    fallback: *fallback,
                }
            }
        }
    }

    /// Resolves a static concrete color when no token table is needed.
    #[inline]
    pub fn resolve_concrete(&self, current_color: IssColor) -> Option<IssColor> {
        self.resolve_with_tokens(current_color, current_color, |_| None)
    }

    /// Resolves a color expression against `current_color`, `inherited_color`, and a token lookup,
    /// resolving `light-dark()` to its light branch (see [`Self::resolve_with_scheme`]).
    #[inline]
    pub fn resolve_with_tokens<F>(
        &self,
        current_color: IssColor,
        inherited_color: IssColor,
        lookup_token: F,
    ) -> Option<IssColor>
    where
        F: Fn(TokenId) -> Option<IssColor>,
    {
        self.resolve_with_scheme(current_color, inherited_color, false, lookup_token)
    }

    /// Returns the `(light, dark)` branches of a `light-dark()` expression.
    #[inline]
    pub fn light_dark_pair(&self) -> Option<(IssColor, IssColor)> {
        match self {
            Self::LightDark { light, dark } => Some((*light, *dark)),
            _ => None,
        }
    }

    /// Resolves a color expression like [`Self::resolve_with_tokens`], picking the `dark` branch of
    /// `light-dark()` when the used `color-scheme` is dark.
    #[inline]
    pub fn resolve_with_scheme<F>(
        &self,
        current_color: IssColor,
        inherited_color: IssColor,
        dark_scheme: bool,
        lookup_token: F,
    ) -> Option<IssColor>
    where
        F: Fn(TokenId) -> Option<IssColor>,
    {
        match self {
            Self::LightDark { light, dark } => Some(if dark_scheme { *dark } else { *light }),
            Self::Solid(c) => Some(*c),
            Self::CurrentColor { alpha } => Some(match alpha {
                Some(AlphaMod::Fixed(a)) => current_color.with_opacity(*a),
                None => current_color,
            }),
            Self::Inherit => Some(inherited_color),
            Self::Token {
                token,
                alpha,
                fallback,
            } => lookup_token(token.id).or(*fallback).map(|c| match alpha {
                Some(AlphaMod::Fixed(a)) => c.with_opacity(*a),
                None => c,
            }),
            Self::TokenChain {
                tokens,
                alpha,
                fallback,
            } => tokens
                .as_ref()
                .iter()
                .find_map(|t| lookup_token(t.id))
                .or(*fallback)
                .map(|c| match alpha {
                    Some(AlphaMod::Fixed(a)) => c.with_opacity(*a),
                    None => c,
                }),
        }
    }
}

/// Typed OpenType feature tag (`*b"tnum"`, `*b"ss01"`, `*b"cv02"`, `*b"liga"`, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct FontFeatureTag {
    pub tag: [u8; 4],
    pub value: u32,
}

impl FontFeatureTag {
    #[inline]
    pub const fn new(tag: [u8; 4], value: u32) -> Self {
        Self { tag, value }
    }

    /// Parses CSS `font-feature-settings` string into typed [`FontFeatureTag`] entries.
    pub fn parse_css_list(raw: &str) -> SmallCopyCow<Self, 4> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("normal") {
            return SmallCopyCow::EMPTY;
        }
        let mut out = Vec::new();
        for part in trimmed.split(',') {
            let p = part.trim();
            if p.is_empty() {
                continue;
            }
            let bytes = p.as_bytes();
            let (tag_str, rest) = if bytes[0] == b'"' || bytes[0] == b'\'' {
                let q = bytes[0];
                let Some(end) = p[1..].find(q as char) else {
                    continue;
                };
                (&p[1..1 + end], p[2 + end..].trim())
            } else {
                let mut sp = p.split_whitespace();
                let Some(first) = sp.next() else {
                    continue;
                };
                (first, sp.next().unwrap_or(""))
            };
            let tb = tag_str.as_bytes();
            if tb.len() != 4 || !tb.iter().all(|b| b.is_ascii_graphic()) {
                continue;
            }
            let tag = [tb[0], tb[1], tb[2], tb[3]];
            let value = if rest.is_empty() || rest.eq_ignore_ascii_case("on") {
                1
            } else if rest.eq_ignore_ascii_case("off") {
                0
            } else if let Ok(n) = rest.parse::<u32>() {
                n
            } else {
                continue;
            };
            if let Some(existing) = out.iter_mut().find(|f: &&mut FontFeatureTag| f.tag == tag) {
                existing.value = value;
            } else {
                out.push(Self { tag, value });
            }
        }
        SmallCopyCow::from_vec(out)
    }
}

/// Resolved font family stack entry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FontFamilyEntry {
    Sans,
    Serif,
    Mono,
    Named(CowStr),
}

/// Resolved CSS `line-height` stored in [`TextEnv`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResolvedLineHeight {
    Relative(f32),
    AbsolutePx(f32),
}

impl ResolvedLineHeight {
    #[inline]
    pub fn to_abs_px(self, font_size_px: f32) -> f32 {
        match self {
            Self::Relative(r) => font_size_px * r,
            Self::AbsolutePx(px) => px,
        }
    }
}

/// Non-text inherited interaction properties separated from `Arc<TextEnv>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct InheritedInteraction {
    pub visibility: Visibility,
    pub pointer_events: PointerEvents,
    pub cursor: Cursor,
}

impl InheritedInteraction {
    pub const ROOT: Self = Self {
        visibility: Visibility::Visible,
        pointer_events: PointerEvents::Auto,
        cursor: Cursor::Auto,
    };
}

/// Pure inherited typographic environment matching Tailwind CSS v4 Preflight (`@layer base`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextEnv {
    pub color: IssColor,
    pub font_size_px: f32,
    pub line_height: ResolvedLineHeight,
    /// CSS computed `letter-spacing` in px (`em` already resolved against `font_size_px`).
    pub letter_spacing_px: f32,
    pub word_spacing_px: f32,
    pub font_family: SmallCow<FontFamilyEntry, 2>,
    pub font_weight: FontWeight,
    pub font_style: FontStyle,
    pub font_stretch: FontStretch,
    pub font_variant_numeric: FontVariantNumeric,
    pub font_features: SmallCopyCow<FontFeatureTag, 4>,
    pub font_smoothing: Option<FontSmoothing>,
    pub text_align: TextAlign,
    pub text_transform: TextTransform,
    pub text_wrap: TextWrap,
    pub white_space: WhiteSpace,
    pub word_break: WordBreak,
    pub overflow_wrap: OverflowWrap,
    pub hyphens: Hyphens,
    pub text_indent_px: f32,
    pub tab_size: u8,
    pub list_style_type: ResolvedListStyleType,
    pub list_style_position: ListStylePosition,
    pub list_style_image: Option<ResolvedImageSource>,
    pub direction: IssDirection,
    pub writing_mode: WritingMode,
    pub text_orientation: TextOrientation,
}

impl TextEnv {
    /// Tailwind CSS v4 Preflight baseline (`html, :host { line-height: 1.5; font-size: 16px; }`).
    pub const TAILWIND_PREFLIGHT: Self = Self {
        color: IssColor::BLACK,
        font_size_px: 16.0,
        line_height: ResolvedLineHeight::Relative(1.5),
        letter_spacing_px: 0.0,
        word_spacing_px: 0.0,
        font_family: SmallCow::Static(&[FontFamilyEntry::Sans]),
        font_weight: FontWeight::Normal,
        font_style: FontStyle::Normal,
        font_stretch: FontStretch::Normal,
        font_variant_numeric: FontVariantNumeric::NORMAL,
        font_features: SmallCopyCow::EMPTY,
        font_smoothing: None,
        text_align: TextAlign::Start,
        text_transform: TextTransform::None,
        text_wrap: TextWrap::Wrap,
        white_space: WhiteSpace::Normal,
        word_break: WordBreak::Normal,
        overflow_wrap: OverflowWrap::Normal,
        hyphens: Hyphens::None,
        text_indent_px: 0.0,
        tab_size: 4,
        list_style_type: ResolvedListStyleType::None,
        list_style_position: ListStylePosition::Outside,
        list_style_image: None,
        direction: IssDirection::Ltr,
        writing_mode: WritingMode::HorizontalTb,
        text_orientation: TextOrientation::Mixed,
    };
}

impl Default for TextEnv {
    #[inline]
    fn default() -> Self {
        Self::TAILWIND_PREFLIGHT
    }
}

/// Authored CSS corner radius (`rx` and optional vertical `ry` for elliptical `rx / ry` corners).
/// When `y` is `None`, horizontal radius resolves `x` against box width and vertical radius
/// resolves `x` against box height (per W3C CSS Backgrounds & Borders Level 3 §5.1).
#[derive(Debug, Clone, PartialEq)]
pub struct CornerRadiusExpr<S: Storage> {
    pub x: LengthExpr<S>,
    pub y: Option<S::Ref<LengthExpr<S>>>,
}

impl Copy for CornerRadiusExpr<StaticStorage> {}

impl<S: Storage> CornerRadiusExpr<S> {
    #[inline]
    pub const fn uniform(x: LengthExpr<S>) -> Self {
        Self { x, y: None }
    }

    #[inline]
    pub const fn px(v: f32) -> Self {
        Self {
            x: LengthExpr::Px(v),
            y: None,
        }
    }

    #[inline]
    pub fn to_owned_expr(&self) -> CornerRadiusExpr<OwnedStorage> {
        CornerRadiusExpr {
            x: self.x.to_owned_expr(),
            y: self
                .y
                .as_ref()
                .map(|ry| std::sync::Arc::new((**ry).to_owned_expr())),
        }
    }
}

impl CornerRadiusExpr<OwnedStorage> {
    #[inline]
    pub fn elliptical(x: LengthExpr<OwnedStorage>, y: LengthExpr<OwnedStorage>) -> Self {
        Self {
            x,
            y: Some(std::sync::Arc::new(y)),
        }
    }
}

/// Resolved CSS corner radius (`x` resolves against box width, `y` resolves against box height).
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedCornerRadius {
    pub x: ResolvedLength,
    pub y: ResolvedLength,
}

impl ResolvedCornerRadius {
    pub const ZERO: Self = Self {
        x: ResolvedLength::ZERO,
        y: ResolvedLength::ZERO,
    };

    #[inline]
    pub fn uniform(v: ResolvedLength) -> Self {
        Self { x: v.clone(), y: v }
    }

    #[inline]
    pub const fn elliptical(x: ResolvedLength, y: ResolvedLength) -> Self {
        Self { x, y }
    }

    #[inline]
    pub fn resolve_xy(&self, width: f32, height: f32) -> (f32, f32) {
        let rx = if width.is_finite() && width > 0.0 {
            let v = self.x.resolve_px(width);
            if v.is_finite() && v > 0.0 { v } else { 0.0 }
        } else {
            0.0
        };
        let ry = if height.is_finite() && height > 0.0 {
            let v = self.y.resolve_px(height);
            if v.is_finite() && v > 0.0 { v } else { 0.0 }
        } else {
            0.0
        };
        (rx, ry)
    }

    #[inline]
    pub fn has_percent(&self) -> bool {
        matches!(self.x, ResolvedLength::Percent(_) | ResolvedLength::Linear { .. })
            || matches!(self.y, ResolvedLength::Percent(_) | ResolvedLength::Linear { .. })
    }
}

impl Default for ResolvedCornerRadius {
    #[inline]
    fn default() -> Self {
        Self::ZERO
    }
}

// Compile-time `.rodata` promotion invariants across all value ASTs.
const _: () = assert!(!core::mem::needs_drop::<ColorExpr<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<LengthExpr<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<CornerRadiusExpr<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<CalcOp<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<FilterDecl<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<FilterChainSpec<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<FilterOpSpec<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<BgImageDecl<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<MaskImageDecl<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<PaintImageSpec<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<GradientSpec<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<ClipShapeSpec<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<TransformDecl<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<TransformOpSpec<StaticStorage>>());

/// Compact `StaticStorage` type aliases used by `EmitConst` to shrink proc-macro token output.
#[doc(hidden)]
pub type SLen = LengthExpr<StaticStorage>;
#[doc(hidden)]
pub type SCol = ColorExpr<StaticStorage>;
#[doc(hidden)]
pub type SSize = SizeExpr<StaticStorage>;
#[doc(hidden)]
pub type SOff = OffsetExpr<StaticStorage>;
#[doc(hidden)]
pub type SRad = CornerRadiusExpr<StaticStorage>;
#[doc(hidden)]
pub type SColOrAuto = ColorOrAuto<StaticStorage>;
