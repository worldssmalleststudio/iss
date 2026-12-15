//! Single declarative CSS property schema for ISS v0.4 (`define_css_properties!`).
//!
//! Adding ONE entry to [`define_css_properties!`] automatically generates:
//! 1. Contiguous [`PropId`] consumer bands (`Layout`, `Paint`, `Animation`, `Text`, `Interaction`)
//!    AND contiguous inherited band (`FIRST_INHERITED..=LAST_INHERITED`).
//! 2. Dense [`PROP_META`] table, topological [`COMPUTE_ORDER`], and compile-time [`PropBitSet`] masks.
//! 3. Exhaustive [`PropValue<S>`] parameterized by GAT [`crate::storage::Storage`] (`!needs_drop` for `StaticStorage`).
//! 4. Zero-sized proof tokens [`prop_tags`] and `#[must_use]` [`Handled<Tag>`] gated by sealed [`ConsumerWitness`].
//! 5. All 5 zero-default-body sink traits ([`LayoutStyleSink`], [`PaintStyleSink`], [`TextStyleSink`],
//!    [`InteractionStyleSink`], [`AnimationStyleSink`], also aliased as `LayoutSink`..`AnimationSink`)
//!    and [`VerifiedRuntime`].
//! 6. Automatic `EmitConst` implementation for [`PropValue<OwnedStorage>`] behind Cargo feature `macro-emit`.

use core::marker::PhantomData;

use crate::color::IssColor;
use crate::storage::{CowStr, OwnedStorage, RefSpec, SmallCopyCow, SmallCow, StaticStorage, Storage};
use crate::values::{
    AnimationSpec, BackdropFilterDecl, BackgroundStack, BgImageDecl, BorderImageOutsetSpec,
    BorderImageRepeatSpec, BorderImageSliceSpec, BorderImageSourceSpec, BorderImageWidthSpec,
    BoxShadowDecl, BoxShadowList, ClipPathSpec, ClipShape, ColorExpr, ColorOrAuto, CompositorHint,
    ContainerNameSpec, ContentSpec, CornerRadiusExpr, CursorSpec, DurationExpr, EasingSpec,
    FilterChain, FilterDecl, FontFamilyEntry, FontFamilyStackSpec, FontFeatureListSpec,
    FontFeatureTag, GridTemplateSpec, GridTrackSpec, ImageSource, LengthExpr, LetterSpacingExpr,
    LineHeightExpr, ListStyleTypeSpec, MaskImageDecl, MaskStack, OffsetExpr, PaintImage,
    ResolvedAnimationSpec, ResolvedBorderImageOutset, ResolvedBorderImageWidth, ResolvedContent,
    ResolvedCornerRadius, ResolvedCursor, ResolvedGridTemplate, ResolvedGridTrack,
    ResolvedImageSource, ResolvedLength, ResolvedLineHeight, ResolvedListStyleType, ResolvedOffset,
    ResolvedRing, ResolvedScrollbarColors, ResolvedSize, ResolvedTransitionTarget, RingDecl,
    ScrollbarColorsSpec, SizeExpr, SvgPaintSpec, TransformDecl, TransformList,
    TransitionTargetSpec,
};
use crate::{
    AlignContent, AlignItems, AlignSelf, Appearance, AspectRatio, BackfaceVisibility, BgClip,
    BorderCollapse, BorderStyle, BoxDecorationBreak, BoxSizing, BreakEdge, BreakInside,
    CaptionSide, Clear, ColorScheme, ColumnFill, ColumnSpan, Columns, ContainerType, Display,
    FieldSizing, FlexDirection,
    FlexWrap, Float, FontSmoothing, FontStretch, FontStyle, FontVariantNumeric, FontWeight,
    ForcedColorAdjust, GridAutoFlow, GridLine, Hyphens, Isolation, IssDirection, JustifyContent,
    JustifyItems, JustifySelf, LineClamp, ListStylePosition, MixBlendMode, ObjectFit,
    ObjectPosition, OutlineStyle, Overflow, OverflowWrap, OverscrollBehavior, PointerEvents,
    Position, PropertyOrder, Resize, ScrollBehavior, ScrollSnapAlign, ScrollSnapStop,
    ScrollSnapStrictness, ScrollSnapType, ScrollbarGutter, ScrollbarWidth, ShapeOutside, SvgPaint,
    TableLayout, TextAlign, TextDecorationLine, TextDecorationSkipInk, TextDecorationStyle,
    TextDecorationThickness, TextOrientation, TextOverflow, TextTransform, TextUnderlineOffset,
    TextWrap, TouchAction, TransformStyle, TransitionBehavior, UserSelect, VerticalAlign,
    Visibility, WhiteSpace, WordBreak, WritingMode, ZIndex,
};

#[cfg(feature = "macro-emit")]
pub use crate::emit_const::EmitConst;

/// Runtime consumer domain owning a registered CSS property.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ConsumerDomain {
    Layout = 0,
    Paint = 1,
    Animation = 2,
    Text = 3,
    Interaction = 4,
}

/// CSS animation / transition interpolation class (modeled on Ladybird `Properties.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum AnimKind {
    None = 0,
    Discrete = 1,
    ByComputedValue = 2,
    RepeatableList = 3,
    Custom = 4,
}

/// Topological phase inside Ladybird's 3-phase `StyleSpec::compute()`.
///
/// Phase 0 is reserved for `TokenTable` cascade (runs before all CSS properties).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ComputePhase {
    /// Phase 1: `direction`, `font-size`, `line-height`, `color` (inputs to `em`/`lh`/`currentColor`).
    FontAndColor = 1,
    /// Phase 2: all remaining properties resolved against Phase 0 tokens and Phase 1 metrics/color.
    Standard = 2,
}

/// Dense static metadata entry indexed by `PropId as usize`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PropMeta {
    pub id: PropId,
    pub css_name: &'static str,
    pub domain: ConsumerDomain,
    pub inherited: bool,
    pub anim: AnimKind,
    pub affects_layout: bool,
    pub affects_effects: bool,
    pub affects_stacking_context: bool,
    pub affects_hit_testing: bool,
    pub order: PropertyOrder,
    pub phase: ComputePhase,
}

/// Sealed witness token constructed ONLY inside real runtime consumer builders in `crates/iss`.
///
/// Defeats empty `fn visit_foo(&mut self, _: &T) {}` sink stubs at compile time.
#[derive(Debug, Clone, Copy)]
pub struct ConsumerWitness(());

impl ConsumerWitness {
    /// Sealed constructor restricted by workspace hygiene checks to `crates/iss/src/runtime.rs`.
    #[doc(hidden)]
    #[inline]
    pub const fn __iss_internal_builder_seal() -> Self {
        Self(())
    }
}

/// Zero-sized compile-time proof token returned by every required domain sink method.
#[must_use = "every registered CSS property must be recorded into its runtime consumer"]
pub struct Handled<Tag>(PhantomData<Tag>);

impl<Tag> Handled<Tag> {
    /// Mints a proof token from a runtime builder's sealed [`ConsumerWitness`].
    #[inline]
    pub const fn prove(_witness: ConsumerWitness) -> Self {
        Self(PhantomData)
    }
}

/// Helper trait converting any authored property payload from `S: Storage` to `OwnedStorage`.
pub trait ToOwnedProp<S: Storage> {
    type Owned;
    fn to_owned_prop(&self) -> Self::Owned;
}

impl<S: Storage, T> ToOwnedProp<S> for RefSpec<S, T>
where
    T: ToOwnedProp<S> + PartialEq + core::fmt::Debug + 'static,
    T::Owned: PartialEq + core::fmt::Debug + 'static,
{
    type Owned = RefSpec<OwnedStorage, T::Owned>;

    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        RefSpec(std::sync::Arc::new(ToOwnedProp::<S>::to_owned_prop(&*self.0)))
    }
}

macro_rules! impl_copy_to_owned_prop {
    ($($ty:ty),* $(,)?) => {
        $(
            impl<S: Storage> ToOwnedProp<S> for $ty {
                type Owned = $ty;
                #[inline]
                fn to_owned_prop(&self) -> $ty {
                    *self
                }
            }
        )*
    };
}

impl_copy_to_owned_prop!(
    bool,
    u8,
    i32,
    f32,
    Display,
    BoxSizing,
    Position,
    ZIndex,
    AspectRatio,
    FlexDirection,
    FlexWrap,
    GridLine,
    GridAutoFlow,
    JustifyContent,
    JustifyItems,
    JustifySelf,
    AlignContent,
    AlignItems,
    AlignSelf,
    Overflow,
    OverscrollBehavior,
    Float,
    Clear,
    ShapeOutside,
    ObjectFit,
    ObjectPosition,
    Columns,
    ColumnFill,
    ColumnSpan,
    BreakEdge,
    BreakInside,
    BoxDecorationBreak,
    BorderCollapse,
    TableLayout,
    CaptionSide,
    ContainerType,
    BgClip,
    BorderStyle,
    OutlineStyle,
    MixBlendMode,
    Isolation,
    TransformStyle,
    BackfaceVisibility,
    CompositorHint,
    TransitionBehavior,
    EasingSpec,
    TextDecorationLine,
    TextDecorationSkipInk,
    TextDecorationStyle,
    TextDecorationThickness,
    TextUnderlineOffset,
    TextOverflow,
    LineClamp,
    VerticalAlign,
    IssDirection,
    WritingMode,
    TextOrientation,
    FontWeight,
    FontStyle,
    FontStretch,
    FontVariantNumeric,
    Option<FontSmoothing>,
    TextAlign,
    TextTransform,
    TextWrap,
    WhiteSpace,
    WordBreak,
    OverflowWrap,
    Hyphens,
    ListStylePosition,
    Visibility,
    PointerEvents,
    UserSelect,
    ColorScheme,
    ForcedColorAdjust,
    Appearance,
    FieldSizing,
    Resize,
    ScrollBehavior,
    ScrollbarWidth,
    ScrollbarGutter,
    ScrollSnapAlign,
    ScrollSnapStop,
    ScrollSnapType,
    ScrollSnapStrictness,
    TouchAction,
);

impl<S: Storage> ToOwnedProp<S> for LengthExpr<S> {
    type Owned = LengthExpr<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_expr()
    }
}

impl<S: Storage> ToOwnedProp<S> for Option<LengthExpr<S>> {
    type Owned = Option<LengthExpr<OwnedStorage>>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.as_ref().map(LengthExpr::to_owned_expr)
    }
}

impl<S: Storage> ToOwnedProp<S> for [LengthExpr<S>; 2] {
    type Owned = [LengthExpr<OwnedStorage>; 2];
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        [self[0].to_owned_expr(), self[1].to_owned_expr()]
    }
}

impl<S: Storage> ToOwnedProp<S> for [LengthExpr<S>; 3] {
    type Owned = [LengthExpr<OwnedStorage>; 3];
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        [
            self[0].to_owned_expr(),
            self[1].to_owned_expr(),
            self[2].to_owned_expr(),
        ]
    }
}

impl<S: Storage> ToOwnedProp<S> for ColorExpr<S> {
    type Owned = ColorExpr<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_expr()
    }
}

impl<S: Storage> ToOwnedProp<S> for ColorOrAuto<S> {
    type Owned = ColorOrAuto<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_expr()
    }
}

impl<S: Storage> ToOwnedProp<S> for SizeExpr<S> {
    type Owned = SizeExpr<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_expr()
    }
}

impl<S: Storage> ToOwnedProp<S> for OffsetExpr<S> {
    type Owned = OffsetExpr<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_expr()
    }
}

impl<S: Storage> ToOwnedProp<S> for CornerRadiusExpr<S> {
    type Owned = CornerRadiusExpr<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_expr()
    }
}

impl<S: Storage> ToOwnedProp<S> for LineHeightExpr<S> {
    type Owned = LineHeightExpr<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_expr()
    }
}

impl<S: Storage> ToOwnedProp<S> for LetterSpacingExpr<S> {
    type Owned = LetterSpacingExpr<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_expr()
    }
}

impl<S: Storage> ToOwnedProp<S> for BgImageDecl<S> {
    type Owned = BgImageDecl<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_decl()
    }
}

impl<S: Storage> ToOwnedProp<S> for MaskImageDecl<S> {
    type Owned = MaskImageDecl<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_decl()
    }
}

impl<S: Storage> ToOwnedProp<S> for FilterDecl<S> {
    type Owned = FilterDecl<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_decl()
    }
}

impl<S: Storage> ToOwnedProp<S> for TransformDecl<S> {
    type Owned = TransformDecl<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_decl()
    }
}

impl<S: Storage> ToOwnedProp<S> for BorderImageSourceSpec<S> {
    type Owned = BorderImageSourceSpec<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_spec()
    }
}

impl<S: Storage> ToOwnedProp<S> for BorderImageSliceSpec {
    type Owned = Self;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        *self
    }
}

impl<S: Storage> ToOwnedProp<S> for BorderImageWidthSpec<S> {
    type Owned = BorderImageWidthSpec<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_spec()
    }
}

impl<S: Storage> ToOwnedProp<S> for BorderImageOutsetSpec<S> {
    type Owned = BorderImageOutsetSpec<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_spec()
    }
}

impl<S: Storage> ToOwnedProp<S> for BorderImageRepeatSpec {
    type Owned = Self;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        *self
    }
}

impl<S: Storage> ToOwnedProp<S> for BoxShadowDecl<S> {
    type Owned = BoxShadowDecl<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_decl()
    }
}

impl<S: Storage> ToOwnedProp<S> for RingDecl<S> {
    type Owned = RingDecl<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_decl()
    }
}

impl<S: Storage> ToOwnedProp<S> for SvgPaintSpec<S> {
    type Owned = SvgPaintSpec<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_spec()
    }
}

impl<S: Storage> ToOwnedProp<S> for GridTemplateSpec<S> {
    type Owned = GridTemplateSpec<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_spec()
    }
}

impl<S: Storage> ToOwnedProp<S> for GridTrackSpec<S> {
    type Owned = GridTrackSpec<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_spec()
    }
}

impl<S: Storage> ToOwnedProp<S> for DurationExpr<S> {
    type Owned = DurationExpr<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_expr()
    }
}

impl<S: Storage> ToOwnedProp<S> for TransitionTargetSpec<S> {
    type Owned = TransitionTargetSpec<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_spec()
    }
}

impl<S: Storage> ToOwnedProp<S> for AnimationSpec<S> {
    type Owned = AnimationSpec<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_spec()
    }
}

impl<S: Storage> ToOwnedProp<S> for ContentSpec<S> {
    type Owned = ContentSpec<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_spec()
    }
}

impl<S: Storage> ToOwnedProp<S> for ListStyleTypeSpec<S> {
    type Owned = ListStyleTypeSpec<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_spec()
    }
}

impl<S: Storage> ToOwnedProp<S> for CursorSpec<S> {
    type Owned = CursorSpec<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_spec()
    }
}

impl<S: Storage> ToOwnedProp<S> for ScrollbarColorsSpec<S> {
    type Owned = ScrollbarColorsSpec<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_spec()
    }
}

impl<S: Storage> ToOwnedProp<S> for Option<ImageSource<S>> {
    type Owned = Option<ImageSource<OwnedStorage>>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.as_ref().map(ImageSource::to_owned_source)
    }
}

impl<S: Storage> ToOwnedProp<S> for ContainerNameSpec<S> {
    type Owned = ContainerNameSpec<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_spec()
    }
}

impl<S: Storage> ToOwnedProp<S> for ClipPathSpec<S> {
    type Owned = ClipPathSpec<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_spec()
    }
}

impl<S: Storage> ToOwnedProp<S> for FontFamilyStackSpec<S> {
    type Owned = FontFamilyStackSpec<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_spec()
    }
}

impl<S: Storage> ToOwnedProp<S> for FontFeatureListSpec<S> {
    type Owned = FontFeatureListSpec<OwnedStorage>;
    #[inline]
    fn to_owned_prop(&self) -> Self::Owned {
        self.to_owned_spec()
    }
}

/// Canonical single-source-of-truth CSS property schema macro.
///
/// Partitions properties into 5 strictly contiguous [`PropId`] consumer bands
/// (`layout`, `paint`, `animation`, `text`, `interaction`) while ALSO placing
/// `text_inherited` immediately before `interaction_inherited` so all inherited
/// properties form ONE strictly contiguous band (`FIRST_INHERITED..=LAST_INHERITED`).
#[macro_export]
macro_rules! define_css_properties {
    (
        layout {
            $(
                $l_field:ident => $l_var:ident {
                    authored: $l_auth:ty,
                    resolved: $l_res:ty,
                    order: $l_ord:ident,
                    anim: $l_anim:ident,
                    affects_layout: $l_lay:expr,
                    affects_effects: $l_eff:expr,
                    affects_stacking: $l_stk:expr,
                    affects_hit_test: $l_hit:expr,
                    phase: $l_phase:ident,
                    css: $l_css:literal,
                    initial: $l_init:expr,
                }
            ),+ $(,)?
        }
        paint {
            $(
                $p_field:ident => $p_var:ident {
                    authored: $p_auth:ty,
                    resolved: $p_res:ty,
                    order: $p_ord:ident,
                    anim: $p_anim:ident,
                    affects_layout: $p_lay:expr,
                    affects_effects: $p_eff:expr,
                    affects_stacking: $p_stk:expr,
                    affects_hit_test: $p_hit:expr,
                    phase: $p_phase:ident,
                    css: $p_css:literal,
                    initial: $p_init:expr,
                }
            ),+ $(,)?
        }
        animation {
            $(
                $a_field:ident => $a_var:ident {
                    authored: $a_auth:ty,
                    resolved: $a_res:ty,
                    order: $a_ord:ident,
                    anim: $a_anim:ident,
                    affects_layout: $a_lay:expr,
                    affects_effects: $a_eff:expr,
                    affects_stacking: $a_stk:expr,
                    affects_hit_test: $a_hit:expr,
                    phase: $a_phase:ident,
                    css: $a_css:literal,
                    initial: $a_init:expr,
                }
            ),+ $(,)?
        }
        text_reset {
            $(
                $tr_field:ident => $tr_var:ident {
                    authored: $tr_auth:ty,
                    resolved: $tr_res:ty,
                    order: $tr_ord:ident,
                    anim: $tr_anim:ident,
                    affects_layout: $tr_lay:expr,
                    affects_effects: $tr_eff:expr,
                    affects_stacking: $tr_stk:expr,
                    affects_hit_test: $tr_hit:expr,
                    phase: $tr_phase:ident,
                    css: $tr_css:literal,
                    initial: $tr_init:expr,
                }
            ),+ $(,)?
        }
        text_inherited {
            $(
                $ti_field:ident => $ti_var:ident {
                    authored: $ti_auth:ty,
                    resolved: $ti_res:ty,
                    order: $ti_ord:ident,
                    anim: $ti_anim:ident,
                    affects_layout: $ti_lay:expr,
                    affects_effects: $ti_eff:expr,
                    affects_stacking: $ti_stk:expr,
                    affects_hit_test: $ti_hit:expr,
                    phase: $ti_phase:ident,
                    css: $ti_css:literal,
                    initial: $ti_init:expr,
                }
            ),+ $(,)?
        }
        interaction_inherited {
            $(
                $ii_field:ident => $ii_var:ident {
                    authored: $ii_auth:ty,
                    resolved: $ii_res:ty,
                    order: $ii_ord:ident,
                    anim: $ii_anim:ident,
                    affects_layout: $ii_lay:expr,
                    affects_effects: $ii_eff:expr,
                    affects_stacking: $ii_stk:expr,
                    affects_hit_test: $ii_hit:expr,
                    phase: $ii_phase:ident,
                    css: $ii_css:literal,
                    initial: $ii_init:expr,
                }
            ),+ $(,)?
        }
        interaction_reset {
            $(
                $ir_field:ident => $ir_var:ident {
                    authored: $ir_auth:ty,
                    resolved: $ir_res:ty,
                    order: $ir_ord:ident,
                    anim: $ir_anim:ident,
                    affects_layout: $ir_lay:expr,
                    affects_effects: $ir_eff:expr,
                    affects_stacking: $ir_stk:expr,
                    affects_hit_test: $ir_hit:expr,
                    phase: $ir_phase:ident,
                    css: $ir_css:literal,
                    initial: $ir_init:expr,
                }
            ),+ $(,)?
        }
    ) => {
        /// Canonical CSS longhand property identifier partitioned into contiguous
        /// consumer-domain bands AND a contiguous inherited band.
        ///
        /// NEVER marked `#[non_exhaustive]` so adding a property fails exhaustive matches.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[repr(u16)]
        pub enum PropId {
            // Band 1: Layout (all reset)
            $($l_var,)+
            // Band 2: Paint (all reset)
            $($p_var,)+
            // Band 3: Animation (all reset)
            $($a_var,)+
            // Band 4: Text (reset, then inherited)
            $($tr_var,)+
            $($ti_var,)+
            // Band 5: Interaction (inherited, then reset)
            $($ii_var,)+
            $($ir_var,)+
        }

        impl Default for PropId {
            #[inline]
            fn default() -> Self {
                Self::ALL[0]
            }
        }

        impl PropId {
            pub const LAYOUT_COUNT: usize = 0 $(+ { let _ = stringify!($l_var); 1usize })+;
            pub const PAINT_COUNT: usize = 0 $(+ { let _ = stringify!($p_var); 1usize })+;
            pub const ANIMATION_COUNT: usize = 0 $(+ { let _ = stringify!($a_var); 1usize })+;
            pub const TEXT_RESET_COUNT: usize = 0 $(+ { let _ = stringify!($tr_var); 1usize })+;
            pub const TEXT_INHERITED_COUNT: usize = 0 $(+ { let _ = stringify!($ti_var); 1usize })+;
            pub const INTERACTION_INHERITED_COUNT: usize = 0 $(+ { let _ = stringify!($ii_var); 1usize })+;
            pub const INTERACTION_RESET_COUNT: usize = 0 $(+ { let _ = stringify!($ir_var); 1usize })+;

            pub const FIRST_LAYOUT: u16 = 0;
            pub const LAST_LAYOUT: u16 = (Self::LAYOUT_COUNT - 1) as u16;

            pub const FIRST_PAINT: u16 = Self::LAST_LAYOUT + 1;
            pub const LAST_PAINT: u16 = Self::FIRST_PAINT + (Self::PAINT_COUNT - 1) as u16;

            pub const FIRST_ANIMATION: u16 = Self::LAST_PAINT + 1;
            pub const LAST_ANIMATION: u16 = Self::FIRST_ANIMATION + (Self::ANIMATION_COUNT - 1) as u16;

            pub const FIRST_TEXT: u16 = Self::LAST_ANIMATION + 1;
            pub const LAST_TEXT_RESET: u16 = Self::FIRST_TEXT + (Self::TEXT_RESET_COUNT - 1) as u16;
            pub const FIRST_INHERITED_TEXT: u16 = Self::LAST_TEXT_RESET + 1;
            pub const LAST_INHERITED_TEXT: u16 = Self::FIRST_INHERITED_TEXT + (Self::TEXT_INHERITED_COUNT - 1) as u16;
            pub const LAST_TEXT: u16 = Self::LAST_INHERITED_TEXT;

            pub const FIRST_INTERACTION: u16 = Self::LAST_TEXT + 1;
            pub const FIRST_INHERITED_INTERACTION: u16 = Self::FIRST_INTERACTION;
            pub const LAST_INHERITED_INTERACTION: u16 =
                Self::FIRST_INHERITED_INTERACTION + (Self::INTERACTION_INHERITED_COUNT - 1) as u16;
            pub const LAST_INTERACTION: u16 =
                Self::LAST_INHERITED_INTERACTION + (Self::INTERACTION_RESET_COUNT) as u16;

            /// Contiguous inherited property band (`Text` inherited ++ `Interaction` inherited).
            pub const FIRST_INHERITED: u16 = Self::FIRST_INHERITED_TEXT;
            pub const LAST_INHERITED: u16 = Self::LAST_INHERITED_INTERACTION;

            pub const COUNT: usize = Self::LAYOUT_COUNT
                + Self::PAINT_COUNT
                + Self::ANIMATION_COUNT
                + Self::TEXT_RESET_COUNT
                + Self::TEXT_INHERITED_COUNT
                + Self::INTERACTION_INHERITED_COUNT
                + Self::INTERACTION_RESET_COUNT;

            pub const BITSET_WORDS: usize = Self::COUNT.div_ceil(64);

            /// Dense array of all registered `PropId`s in numeric discriminant order.
            pub const ALL: [Self; Self::COUNT] = [
                $(Self::$l_var,)+
                $(Self::$p_var,)+
                $(Self::$a_var,)+
                $(Self::$tr_var,)+
                $(Self::$ti_var,)+
                $(Self::$ii_var,)+
                $(Self::$ir_var,)+
            ];

            /// O(1) 1-instruction range check against the contiguous inherited band.
            #[inline]
            pub const fn is_inherited(self) -> bool {
                let id = self as u16;
                id >= Self::FIRST_INHERITED && id <= Self::LAST_INHERITED
            }

            /// O(1) contiguous band classification for the 5 consumer domains.
            #[inline]
            pub const fn domain(self) -> ConsumerDomain {
                let id = self as u16;
                if id <= Self::LAST_LAYOUT {
                    ConsumerDomain::Layout
                } else if id <= Self::LAST_PAINT {
                    ConsumerDomain::Paint
                } else if id <= Self::LAST_ANIMATION {
                    ConsumerDomain::Animation
                } else if id <= Self::LAST_TEXT {
                    ConsumerDomain::Text
                } else {
                    ConsumerDomain::Interaction
                }
            }

            /// O(1) dense metadata lookup.
            #[inline]
            pub const fn meta(self) -> &'static PropMeta {
                &PROP_META[self as usize]
            }

            /// Converts a raw `u16` discriminant back to [`PropId`].
            #[inline]
            pub const fn from_u16(raw: u16) -> Option<Self> {
                if (raw as usize) < Self::COUNT {
                    Some(Self::ALL[raw as usize])
                } else {
                    None
                }
            }
        }

        /// Dense static metadata table indexed by `PropId as usize`.
        pub const PROP_META: [PropMeta; PropId::COUNT] = [
            $(
                PropMeta {
                    id: PropId::$l_var,
                    css_name: $l_css,
                    domain: ConsumerDomain::Layout,
                    inherited: false,
                    anim: AnimKind::$l_anim,
                    affects_layout: $l_lay,
                    affects_effects: $l_eff,
                    affects_stacking_context: $l_stk,
                    affects_hit_testing: $l_hit,
                    order: PropertyOrder::$l_ord,
                    phase: ComputePhase::$l_phase,
                },
            )+
            $(
                PropMeta {
                    id: PropId::$p_var,
                    css_name: $p_css,
                    domain: ConsumerDomain::Paint,
                    inherited: false,
                    anim: AnimKind::$p_anim,
                    affects_layout: $p_lay,
                    affects_effects: $p_eff,
                    affects_stacking_context: $p_stk,
                    affects_hit_testing: $p_hit,
                    order: PropertyOrder::$p_ord,
                    phase: ComputePhase::$p_phase,
                },
            )+
            $(
                PropMeta {
                    id: PropId::$a_var,
                    css_name: $a_css,
                    domain: ConsumerDomain::Animation,
                    inherited: false,
                    anim: AnimKind::$a_anim,
                    affects_layout: $a_lay,
                    affects_effects: $a_eff,
                    affects_stacking_context: $a_stk,
                    affects_hit_testing: $a_hit,
                    order: PropertyOrder::$a_ord,
                    phase: ComputePhase::$a_phase,
                },
            )+
            $(
                PropMeta {
                    id: PropId::$tr_var,
                    css_name: $tr_css,
                    domain: ConsumerDomain::Text,
                    inherited: false,
                    anim: AnimKind::$tr_anim,
                    affects_layout: $tr_lay,
                    affects_effects: $tr_eff,
                    affects_stacking_context: $tr_stk,
                    affects_hit_testing: $tr_hit,
                    order: PropertyOrder::$tr_ord,
                    phase: ComputePhase::$tr_phase,
                },
            )+
            $(
                PropMeta {
                    id: PropId::$ti_var,
                    css_name: $ti_css,
                    domain: ConsumerDomain::Text,
                    inherited: true,
                    anim: AnimKind::$ti_anim,
                    affects_layout: $ti_lay,
                    affects_effects: $ti_eff,
                    affects_stacking_context: $ti_stk,
                    affects_hit_testing: $ti_hit,
                    order: PropertyOrder::$ti_ord,
                    phase: ComputePhase::$ti_phase,
                },
            )+
            $(
                PropMeta {
                    id: PropId::$ii_var,
                    css_name: $ii_css,
                    domain: ConsumerDomain::Interaction,
                    inherited: true,
                    anim: AnimKind::$ii_anim,
                    affects_layout: $ii_lay,
                    affects_effects: $ii_eff,
                    affects_stacking_context: $ii_stk,
                    affects_hit_testing: $ii_hit,
                    order: PropertyOrder::$ii_ord,
                    phase: ComputePhase::$ii_phase,
                },
            )+
            $(
                PropMeta {
                    id: PropId::$ir_var,
                    css_name: $ir_css,
                    domain: ConsumerDomain::Interaction,
                    inherited: false,
                    anim: AnimKind::$ir_anim,
                    affects_layout: $ir_lay,
                    affects_effects: $ir_eff,
                    affects_stacking_context: $ir_stk,
                    affects_hit_testing: $ir_hit,
                    order: PropertyOrder::$ir_ord,
                    phase: ComputePhase::$ir_phase,
                },
            )+
        ];

        /// Compile-time topological compute order: Phase 1 (`FontAndColor`) before Phase 2 (`Standard`).
        pub const COMPUTE_ORDER: [PropId; PropId::COUNT] = {
            let mut out = PropId::ALL;
            let mut write_idx = 0usize;
            let mut i = 0usize;
            while i < PropId::COUNT {
                if matches!(PROP_META[i].phase, ComputePhase::FontAndColor) {
                    out[write_idx] = PropId::ALL[i];
                    write_idx += 1;
                }
                i += 1;
            }
            let mut j = 0usize;
            while j < PropId::COUNT {
                if !matches!(PROP_META[j].phase, ComputePhase::FontAndColor) {
                    out[write_idx] = PropId::ALL[j];
                    write_idx += 1;
                }
                j += 1;
            }
            out
        };

        /// Fixed-word longhand presence bitset (modeled on Ladybird `cascaded_properties.rs`).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub struct PropBitSet(pub [u64; PropId::BITSET_WORDS]);

        impl PropBitSet {
            pub const EMPTY: Self = Self([0; PropId::BITSET_WORDS]);

            pub const ALL: Self = Self::from_range(0, (PropId::COUNT - 1) as u16);
            pub const LAYOUT: Self = Self::from_range(PropId::FIRST_LAYOUT, PropId::LAST_LAYOUT);
            pub const PAINT: Self = Self::from_range(PropId::FIRST_PAINT, PropId::LAST_PAINT);
            pub const ANIMATION: Self = Self::from_range(PropId::FIRST_ANIMATION, PropId::LAST_ANIMATION);
            pub const TEXT: Self = Self::from_range(PropId::FIRST_TEXT, PropId::LAST_TEXT);
            pub const TEXT_RESET: Self = Self::from_range(PropId::FIRST_TEXT, PropId::LAST_TEXT_RESET);
            pub const INHERITED_TEXT: Self =
                Self::from_range(PropId::FIRST_INHERITED_TEXT, PropId::LAST_INHERITED_TEXT);
            pub const INHERITED_INTERACTION: Self = Self::from_range(
                PropId::FIRST_INHERITED_INTERACTION,
                PropId::LAST_INHERITED_INTERACTION,
            );
            pub const INTERACTION: Self =
                Self::from_range(PropId::FIRST_INTERACTION, PropId::LAST_INTERACTION);
            pub const INHERITED: Self =
                Self::from_range(PropId::FIRST_INHERITED, PropId::LAST_INHERITED);

            pub const AFFECTS_LAYOUT: Self = {
                let mut mask = Self::EMPTY;
                let mut i = 0;
                while i < PropId::COUNT {
                    if PROP_META[i].affects_layout {
                        mask = mask.with(PropId::ALL[i]);
                    }
                    i += 1;
                }
                mask
            };

            pub const AFFECTS_EFFECTS: Self = {
                let mut mask = Self::EMPTY;
                let mut i = 0;
                while i < PropId::COUNT {
                    if PROP_META[i].affects_effects {
                        mask = mask.with(PropId::ALL[i]);
                    }
                    i += 1;
                }
                mask
            };

            pub const AFFECTS_STACKING: Self = {
                let mut mask = Self::EMPTY;
                let mut i = 0;
                while i < PropId::COUNT {
                    if PROP_META[i].affects_stacking_context {
                        mask = mask.with(PropId::ALL[i]);
                    }
                    i += 1;
                }
                mask
            };

            pub const AFFECTS_HIT_TEST: Self = {
                let mut mask = Self::EMPTY;
                let mut i = 0;
                while i < PropId::COUNT {
                    if PROP_META[i].affects_hit_testing {
                        mask = mask.with(PropId::ALL[i]);
                    }
                    i += 1;
                }
                mask
            };

            pub const PHASE_FONT_AND_COLOR: Self = {
                let mut mask = Self::EMPTY;
                let mut i = 0;
                while i < PropId::COUNT {
                    if matches!(PROP_META[i].phase, ComputePhase::FontAndColor) {
                        mask = mask.with(PropId::ALL[i]);
                    }
                    i += 1;
                }
                mask
            };

            pub const ANIMATABLE: Self = {
                let mut mask = Self::EMPTY;
                let mut i = 0;
                while i < PropId::COUNT {
                    if !matches!(PROP_META[i].anim, AnimKind::None) {
                        mask = mask.with(PropId::ALL[i]);
                    }
                    i += 1;
                }
                mask
            };

            #[inline]
            pub const fn from_range(first: u16, last: u16) -> Self {
                let mut mask = Self::EMPTY;
                let mut id = first;
                while id <= last {
                    let idx = id as usize;
                    mask.0[idx / 64] |= 1u64 << (idx % 64);
                    id += 1;
                }
                mask
            }

            #[inline]
            pub const fn with(mut self, id: PropId) -> Self {
                let idx = id as usize;
                self.0[idx / 64] |= 1u64 << (idx % 64);
                self
            }

            #[inline]
            pub fn insert(&mut self, id: PropId) {
                let idx = id as usize;
                self.0[idx / 64] |= 1u64 << (idx % 64);
            }

            #[inline]
            pub fn remove(&mut self, id: PropId) {
                let idx = id as usize;
                self.0[idx / 64] &= !(1u64 << (idx % 64));
            }

            #[inline]
            pub const fn contains(self, id: PropId) -> bool {
                let idx = id as usize;
                (self.0[idx / 64] & (1u64 << (idx % 64))) != 0
            }

            #[inline]
            pub const fn union(self, other: Self) -> Self {
                let mut out = [0u64; PropId::BITSET_WORDS];
                let mut i = 0;
                while i < PropId::BITSET_WORDS {
                    out[i] = self.0[i] | other.0[i];
                    i += 1;
                }
                Self(out)
            }

            #[inline]
            pub const fn intersection(self, other: Self) -> Self {
                let mut out = [0u64; PropId::BITSET_WORDS];
                let mut i = 0;
                while i < PropId::BITSET_WORDS {
                    out[i] = self.0[i] & other.0[i];
                    i += 1;
                }
                Self(out)
            }

            #[inline]
            pub const fn difference(self, other: Self) -> Self {
                let mut out = [0u64; PropId::BITSET_WORDS];
                let mut i = 0;
                while i < PropId::BITSET_WORDS {
                    out[i] = self.0[i] & !other.0[i];
                    i += 1;
                }
                Self(out)
            }

            #[inline]
            pub const fn intersects(self, mask: Self) -> bool {
                let mut i = 0;
                while i < PropId::BITSET_WORDS {
                    if (self.0[i] & mask.0[i]) != 0 {
                        return true;
                    }
                    i += 1;
                }
                false
            }

            #[inline]
            pub const fn is_empty(self) -> bool {
                let mut i = 0;
                while i < PropId::BITSET_WORDS {
                    if self.0[i] != 0 {
                        return false;
                    }
                    i += 1;
                }
                true
            }

            #[inline]
            pub const fn count(self) -> u32 {
                let mut total = 0u32;
                let mut i = 0;
                while i < PropId::BITSET_WORDS {
                    total += self.0[i].count_ones();
                    i += 1;
                }
                total
            }
        }

        /// Type-checked initial value constructors generated directly from the schema.
        pub mod prop_initials {
            use super::*;
            $(#[inline] pub fn $l_field() -> $l_res { $l_init })+
            $(#[inline] pub fn $p_field() -> $p_res { $p_init })+
            $(#[inline] pub fn $a_field() -> $a_res { $a_init })+
            $(#[inline] pub fn $tr_field() -> $tr_res { $tr_init })+
            $(#[inline] pub fn $ti_field() -> $ti_res { $ti_init })+
            $(#[inline] pub fn $ii_field() -> $ii_res { $ii_init })+
            $(#[inline] pub fn $ir_field() -> $ir_res { $ir_init })+
        }

        /// Exhaustive authored property value AST parameterized by GAT [`Storage`].
        ///
        /// NEVER marked `#[non_exhaustive]`. `PropValue<StaticStorage>` is `Copy` and `!needs_drop`.
        #[derive(Debug, Clone, PartialEq)]
        pub enum PropValue<S: Storage> {
            $($l_var($l_auth),)+
            $($p_var($p_auth),)+
            $($a_var($a_auth),)+
            $($tr_var($tr_auth),)+
            $($ti_var($ti_auth),)+
            $($ii_var($ii_auth),)+
            $($ir_var($ir_auth),)+
        }

        impl Copy for PropValue<StaticStorage> {}

        /// Compact alias used by `EmitConst` to keep generated `.rodata` token streams small.
        #[doc(hidden)]
        pub type SVal = PropValue<StaticStorage>;

        impl<S: Storage> PropValue<S> {
            /// Returns the canonical [`PropId`] corresponding to this variant.
            #[inline]
            pub const fn prop_id(&self) -> PropId {
                match self {
                    $(Self::$l_var(_) => PropId::$l_var,)+
                    $(Self::$p_var(_) => PropId::$p_var,)+
                    $(Self::$a_var(_) => PropId::$a_var,)+
                    $(Self::$tr_var(_) => PropId::$tr_var,)+
                    $(Self::$ti_var(_) => PropId::$ti_var,)+
                    $(Self::$ii_var(_) => PropId::$ii_var,)+
                    $(Self::$ir_var(_) => PropId::$ir_var,)+
                }
            }

            /// Converts this authored value from any [`Storage`] into [`OwnedStorage`].
            pub fn to_owned_value(&self) -> PropValue<OwnedStorage> {
                match self {
                    $(Self::$l_var(v) => PropValue::$l_var(ToOwnedProp::<S>::to_owned_prop(v)),)+
                    $(Self::$p_var(v) => PropValue::$p_var(ToOwnedProp::<S>::to_owned_prop(v)),)+
                    $(Self::$a_var(v) => PropValue::$a_var(ToOwnedProp::<S>::to_owned_prop(v)),)+
                    $(Self::$tr_var(v) => PropValue::$tr_var(ToOwnedProp::<S>::to_owned_prop(v)),)+
                    $(Self::$ti_var(v) => PropValue::$ti_var(ToOwnedProp::<S>::to_owned_prop(v)),)+
                    $(Self::$ii_var(v) => PropValue::$ii_var(ToOwnedProp::<S>::to_owned_prop(v)),)+
                    $(Self::$ir_var(v) => PropValue::$ir_var(ToOwnedProp::<S>::to_owned_prop(v)),)+
                }
            }
        }

        #[cfg(feature = "macro-emit")]
        impl EmitConst for PropValue<OwnedStorage> {
            fn emit_const(&self, out: &mut String, root: &str) {
                use core::fmt::Write as _;
                match self {
                    $(
                        Self::$l_var(v) => {
                            let _ = write!(out, "{root}::schema::SVal::{}(", stringify!($l_var));
                            EmitConst::emit_const(v, out, root);
                            out.push(')');
                        }
                    )+
                    $(
                        Self::$p_var(v) => {
                            let _ = write!(out, "{root}::schema::SVal::{}(", stringify!($p_var));
                            EmitConst::emit_const(v, out, root);
                            out.push(')');
                        }
                    )+
                    $(
                        Self::$a_var(v) => {
                            let _ = write!(out, "{root}::schema::SVal::{}(", stringify!($a_var));
                            EmitConst::emit_const(v, out, root);
                            out.push(')');
                        }
                    )+
                    $(
                        Self::$tr_var(v) => {
                            let _ = write!(out, "{root}::schema::SVal::{}(", stringify!($tr_var));
                            EmitConst::emit_const(v, out, root);
                            out.push(')');
                        }
                    )+
                    $(
                        Self::$ti_var(v) => {
                            let _ = write!(out, "{root}::schema::SVal::{}(", stringify!($ti_var));
                            EmitConst::emit_const(v, out, root);
                            out.push(')');
                        }
                    )+
                    $(
                        Self::$ii_var(v) => {
                            let _ = write!(out, "{root}::schema::SVal::{}(", stringify!($ii_var));
                            EmitConst::emit_const(v, out, root);
                            out.push(')');
                        }
                    )+
                    $(
                        Self::$ir_var(v) => {
                            let _ = write!(out, "{root}::schema::SVal::{}(", stringify!($ir_var));
                            EmitConst::emit_const(v, out, root);
                            out.push(')');
                        }
                    )+
                }
            }
        }

        /// Zero-sized tag structs paired 1:1 with every registered CSS property.
        pub mod prop_tags {
            $(pub struct $l_var;)+
            $(pub struct $p_var;)+
            $(pub struct $a_var;)+
            $(pub struct $tr_var;)+
            $(pub struct $ti_var;)+
            $(pub struct $ii_var;)+
            $(pub struct $ir_var;)+
        }

        /// Zero-default-body Layout consumer sink (compile error `E0046` if any Layout property is unhandled).
        pub trait LayoutStyleSink {
            $(fn $l_field(&mut self, v: &$l_res) -> Handled<prop_tags::$l_var>;)+
        }

        /// Zero-default-body Paint consumer sink (compile error `E0046` if any Paint property is unhandled).
        pub trait PaintStyleSink {
            $(fn $p_field(&mut self, v: &$p_res) -> Handled<prop_tags::$p_var>;)+
        }

        /// Zero-default-body Animation consumer sink (compile error `E0046` if any Animation property is unhandled).
        pub trait AnimationStyleSink {
            $(fn $a_field(&mut self, v: &$a_res) -> Handled<prop_tags::$a_var>;)+
        }

        /// Zero-default-body Text consumer sink (compile error `E0046` if any Text property is unhandled).
        pub trait TextStyleSink {
            $(fn $tr_field(&mut self, v: &$tr_res) -> Handled<prop_tags::$tr_var>;)+
            $(fn $ti_field(&mut self, v: &$ti_res) -> Handled<prop_tags::$ti_var>;)+
        }

        /// Zero-default-body Interaction consumer sink (compile error `E0046` if any Interaction property is unhandled).
        pub trait InteractionStyleSink {
            $(fn $ii_field(&mut self, v: &$ii_res) -> Handled<prop_tags::$ii_var>;)+
            $(fn $ir_field(&mut self, v: &$ir_res) -> Handled<prop_tags::$ir_var>;)+
        }

        pub use LayoutStyleSink as LayoutSink;
        pub use PaintStyleSink as PaintSink;
        pub use AnimationStyleSink as AnimationSink;
        pub use TextStyleSink as TextSink;
        pub use InteractionStyleSink as InteractionSink;

        /// Compile-time gate trait proving a runtime implements every registered CSS property
        /// across all 5 consumer domains (gating verified CSS emission).
        pub trait VerifiedRuntime:
            LayoutStyleSink
            + PaintStyleSink
            + TextStyleSink
            + InteractionStyleSink
            + AnimationStyleSink
        {
        }

        /// Crate-internal test witness for `iss-core` unit tests calling `emit_verified_css`.
        /// Invisible outside `iss-core` (`#[cfg(test)] pub(crate)`) so downstream crates MUST
        /// prove completeness through `iss::runtime::IssRuntime`.
        #[cfg(test)]
        pub(crate) struct TestSchemaRuntime;

        #[cfg(test)]
        impl LayoutStyleSink for TestSchemaRuntime {
            $(fn $l_field(&mut self, _v: &$l_res) -> Handled<prop_tags::$l_var> {
                Handled::prove(ConsumerWitness::__iss_internal_builder_seal())
            })+
        }

        #[cfg(test)]
        impl PaintStyleSink for TestSchemaRuntime {
            $(fn $p_field(&mut self, _v: &$p_res) -> Handled<prop_tags::$p_var> {
                Handled::prove(ConsumerWitness::__iss_internal_builder_seal())
            })+
        }

        #[cfg(test)]
        impl AnimationStyleSink for TestSchemaRuntime {
            $(fn $a_field(&mut self, _v: &$a_res) -> Handled<prop_tags::$a_var> {
                Handled::prove(ConsumerWitness::__iss_internal_builder_seal())
            })+
        }

        #[cfg(test)]
        impl TextStyleSink for TestSchemaRuntime {
            $(fn $tr_field(&mut self, _v: &$tr_res) -> Handled<prop_tags::$tr_var> {
                Handled::prove(ConsumerWitness::__iss_internal_builder_seal())
            })+
            $(fn $ti_field(&mut self, _v: &$ti_res) -> Handled<prop_tags::$ti_var> {
                Handled::prove(ConsumerWitness::__iss_internal_builder_seal())
            })+
        }

        #[cfg(test)]
        impl InteractionStyleSink for TestSchemaRuntime {
            $(fn $ii_field(&mut self, _v: &$ii_res) -> Handled<prop_tags::$ii_var> {
                Handled::prove(ConsumerWitness::__iss_internal_builder_seal())
            })+
            $(fn $ir_field(&mut self, _v: &$ir_res) -> Handled<prop_tags::$ir_var> {
                Handled::prove(ConsumerWitness::__iss_internal_builder_seal())
            })+
        }

        #[cfg(test)]
        impl VerifiedRuntime for TestSchemaRuntime {}
    };
}

define_css_properties! {
    layout {
        display => Display {
            authored: Display,
            resolved: Display,
            order: LAYOUT_MISC,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: true,
            phase: Standard,
            css: "display",
            initial: Display::Block,
        },
        box_sizing => BoxSizing {
            authored: BoxSizing,
            resolved: BoxSizing,
            order: LAYOUT_MISC,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "box-sizing",
            initial: BoxSizing::Border,
        },
        position => Position {
            authored: Position,
            resolved: Position,
            order: POSITION,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "position",
            initial: Position::Static,
        },
        inset_top => InsetTop {
            authored: OffsetExpr<S>,
            resolved: ResolvedOffset,
            order: INSET_SIDE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "top",
            initial: ResolvedOffset::Auto,
        },
        inset_right => InsetRight {
            authored: OffsetExpr<S>,
            resolved: ResolvedOffset,
            order: INSET_SIDE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "right",
            initial: ResolvedOffset::Auto,
        },
        inset_bottom => InsetBottom {
            authored: OffsetExpr<S>,
            resolved: ResolvedOffset,
            order: INSET_SIDE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "bottom",
            initial: ResolvedOffset::Auto,
        },
        inset_left => InsetLeft {
            authored: OffsetExpr<S>,
            resolved: ResolvedOffset,
            order: INSET_SIDE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "left",
            initial: ResolvedOffset::Auto,
        },
        z_index => ZIndex {
            authored: ZIndex,
            resolved: ZIndex,
            order: Z_INDEX,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: true,
            affects_hit_test: true,
            phase: Standard,
            css: "z-index",
            initial: ZIndex::Auto,
        },
        padding_top => PaddingTop {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: PADDING_SIDE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "padding-top",
            initial: ResolvedLength::ZERO,
        },
        padding_right => PaddingRight {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: PADDING_SIDE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "padding-right",
            initial: ResolvedLength::ZERO,
        },
        padding_bottom => PaddingBottom {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: PADDING_SIDE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "padding-bottom",
            initial: ResolvedLength::ZERO,
        },
        padding_left => PaddingLeft {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: PADDING_SIDE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "padding-left",
            initial: ResolvedLength::ZERO,
        },
        margin_top => MarginTop {
            authored: OffsetExpr<S>,
            resolved: ResolvedOffset,
            order: MARGIN_SIDE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "margin-top",
            initial: ResolvedOffset::Length(ResolvedLength::ZERO),
        },
        margin_right => MarginRight {
            authored: OffsetExpr<S>,
            resolved: ResolvedOffset,
            order: MARGIN_SIDE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "margin-right",
            initial: ResolvedOffset::Length(ResolvedLength::ZERO),
        },
        margin_bottom => MarginBottom {
            authored: OffsetExpr<S>,
            resolved: ResolvedOffset,
            order: MARGIN_SIDE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "margin-bottom",
            initial: ResolvedOffset::Length(ResolvedLength::ZERO),
        },
        margin_left => MarginLeft {
            authored: OffsetExpr<S>,
            resolved: ResolvedOffset,
            order: MARGIN_SIDE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "margin-left",
            initial: ResolvedOffset::Length(ResolvedLength::ZERO),
        },
        space_x => SpaceX {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: SPACE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "--tw-space-x",
            initial: ResolvedLength::ZERO,
        },
        space_y => SpaceY {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: SPACE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "--tw-space-y",
            initial: ResolvedLength::ZERO,
        },
        space_x_reverse => SpaceXReverse {
            authored: bool,
            resolved: bool,
            order: SPACE,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "--tw-space-x-reverse",
            initial: false,
        },
        space_y_reverse => SpaceYReverse {
            authored: bool,
            resolved: bool,
            order: SPACE,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "--tw-space-y-reverse",
            initial: false,
        },
        width => Width {
            authored: SizeExpr<S>,
            resolved: ResolvedSize,
            order: SIZE_AXIS,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "width",
            initial: ResolvedSize::Auto,
        },
        height => Height {
            authored: SizeExpr<S>,
            resolved: ResolvedSize,
            order: SIZE_AXIS,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "height",
            initial: ResolvedSize::Auto,
        },
        min_width => MinWidth {
            authored: SizeExpr<S>,
            resolved: ResolvedSize,
            order: SIZE_BOUNDS,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "min-width",
            initial: ResolvedSize::Auto,
        },
        max_width => MaxWidth {
            authored: SizeExpr<S>,
            resolved: ResolvedSize,
            order: SIZE_BOUNDS,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "max-width",
            initial: ResolvedSize::None,
        },
        min_height => MinHeight {
            authored: SizeExpr<S>,
            resolved: ResolvedSize,
            order: SIZE_BOUNDS,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "min-height",
            initial: ResolvedSize::Auto,
        },
        max_height => MaxHeight {
            authored: SizeExpr<S>,
            resolved: ResolvedSize,
            order: SIZE_BOUNDS,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "max-height",
            initial: ResolvedSize::None,
        },
        aspect_ratio => AspectRatio {
            authored: AspectRatio,
            resolved: AspectRatio,
            order: ASPECT_RATIO,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "aspect-ratio",
            initial: AspectRatio::Auto,
        },
        gap_x => GapX {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: GAP_AXIS,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "column-gap",
            initial: ResolvedLength::ZERO,
        },
        gap_y => GapY {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: GAP_AXIS,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "row-gap",
            initial: ResolvedLength::ZERO,
        },
        flex_direction => FlexDirection {
            authored: FlexDirection,
            resolved: FlexDirection,
            order: FLEX_CONTAINER,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "flex-direction",
            initial: FlexDirection::Row,
        },
        flex_wrap => FlexWrap {
            authored: FlexWrap,
            resolved: FlexWrap,
            order: FLEX_CONTAINER,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "flex-wrap",
            initial: FlexWrap::Nowrap,
        },
        flex_basis => FlexBasis {
            authored: SizeExpr<S>,
            resolved: ResolvedSize,
            order: FLEX_LONGHAND,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "flex-basis",
            initial: ResolvedSize::Auto,
        },
        flex_grow => FlexGrow {
            authored: f32,
            resolved: f32,
            order: FLEX_LONGHAND,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "flex-grow",
            initial: 0.0_f32,
        },
        flex_shrink => FlexShrink {
            authored: f32,
            resolved: f32,
            order: FLEX_LONGHAND,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "flex-shrink",
            initial: 1.0_f32,
        },
        order => Order {
            authored: i32,
            resolved: i32,
            order: ORDER,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "order",
            initial: 0_i32,
        },
        grid_template_columns => GridTemplateColumns {
            authored: GridTemplateSpec<S>,
            resolved: ResolvedGridTemplate,
            order: GRID_TEMPLATE_COLS,
            anim: Custom,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "grid-template-columns",
            initial: ResolvedGridTemplate::None,
        },
        grid_template_rows => GridTemplateRows {
            authored: GridTemplateSpec<S>,
            resolved: ResolvedGridTemplate,
            order: GRID_TEMPLATE_ROWS,
            anim: Custom,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "grid-template-rows",
            initial: ResolvedGridTemplate::None,
        },
        grid_column_start => GridColumnStart {
            authored: GridLine,
            resolved: GridLine,
            order: GRID_COL_LONGHAND,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "grid-column-start",
            initial: GridLine::Auto,
        },
        grid_column_end => GridColumnEnd {
            authored: GridLine,
            resolved: GridLine,
            order: GRID_COL_LONGHAND,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "grid-column-end",
            initial: GridLine::Auto,
        },
        grid_row_start => GridRowStart {
            authored: GridLine,
            resolved: GridLine,
            order: GRID_ROW_LONGHAND,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "grid-row-start",
            initial: GridLine::Auto,
        },
        grid_row_end => GridRowEnd {
            authored: GridLine,
            resolved: GridLine,
            order: GRID_ROW_LONGHAND,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "grid-row-end",
            initial: GridLine::Auto,
        },
        grid_auto_flow => GridAutoFlow {
            authored: GridAutoFlow,
            resolved: GridAutoFlow,
            order: GRID_AUTO,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "grid-auto-flow",
            initial: GridAutoFlow::Row,
        },
        grid_auto_columns => GridAutoColumns {
            authored: RefSpec<S, GridTrackSpec<S>>,
            resolved: ResolvedGridTrack,
            order: GRID_AUTO,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "grid-auto-columns",
            initial: ResolvedGridTrack::Auto,
        },
        grid_auto_rows => GridAutoRows {
            authored: RefSpec<S, GridTrackSpec<S>>,
            resolved: ResolvedGridTrack,
            order: GRID_AUTO,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "grid-auto-rows",
            initial: ResolvedGridTrack::Auto,
        },
        justify_content => JustifyContent {
            authored: JustifyContent,
            resolved: JustifyContent,
            order: ALIGN_CONTENT,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "justify-content",
            initial: JustifyContent::Normal,
        },
        justify_items => JustifyItems {
            authored: JustifyItems,
            resolved: JustifyItems,
            order: ALIGN_ITEMS,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "justify-items",
            initial: JustifyItems::Normal,
        },
        justify_self => JustifySelf {
            authored: JustifySelf,
            resolved: JustifySelf,
            order: ALIGN_SELF,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "justify-self",
            initial: JustifySelf::Auto,
        },
        align_content => AlignContent {
            authored: AlignContent,
            resolved: AlignContent,
            order: ALIGN_CONTENT,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "align-content",
            initial: AlignContent::Normal,
        },
        align_items => AlignItems {
            authored: AlignItems,
            resolved: AlignItems,
            order: ALIGN_ITEMS,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "align-items",
            initial: AlignItems::Stretch,
        },
        align_self => AlignSelf {
            authored: AlignSelf,
            resolved: AlignSelf,
            order: ALIGN_SELF,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "align-self",
            initial: AlignSelf::Auto,
        },
        overflow_x => OverflowX {
            authored: Overflow,
            resolved: Overflow,
            order: OVERFLOW_AXIS,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: true,
            phase: Standard,
            css: "overflow-x",
            initial: Overflow::Visible,
        },
        overflow_y => OverflowY {
            authored: Overflow,
            resolved: Overflow,
            order: OVERFLOW_AXIS,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: true,
            phase: Standard,
            css: "overflow-y",
            initial: Overflow::Visible,
        },
        overflow_clip_margin => OverflowClipMargin {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: OVERFLOW_AXIS,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: true,
            affects_stacking: false,
            affects_hit_test: true,
            phase: Standard,
            css: "overflow-clip-margin",
            initial: ResolvedLength::ZERO,
        },
        overscroll_x => OverscrollX {
            authored: OverscrollBehavior,
            resolved: OverscrollBehavior,
            order: OVERSCROLL_AXIS,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "overscroll-behavior-x",
            initial: OverscrollBehavior::Auto,
        },
        overscroll_y => OverscrollY {
            authored: OverscrollBehavior,
            resolved: OverscrollBehavior,
            order: OVERSCROLL_AXIS,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "overscroll-behavior-y",
            initial: OverscrollBehavior::Auto,
        },
        float => Float {
            authored: Float,
            resolved: Float,
            order: LAYOUT_MISC,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "float",
            initial: Float::None,
        },
        clear => Clear {
            authored: Clear,
            resolved: Clear,
            order: LAYOUT_MISC,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "clear",
            initial: Clear::None,
        },
        shape_outside => ShapeOutside {
            authored: ShapeOutside,
            resolved: ShapeOutside,
            order: LAYOUT_MISC,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "shape-outside",
            initial: ShapeOutside::None,
        },
        object_fit => ObjectFit {
            authored: ObjectFit,
            resolved: ObjectFit,
            order: LAYOUT_MISC,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "object-fit",
            initial: ObjectFit::Fill,
        },
        object_position => ObjectPosition {
            authored: ObjectPosition,
            resolved: ObjectPosition,
            order: LAYOUT_MISC,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "object-position",
            initial: ObjectPosition::CENTER,
        },
        columns => Columns {
            authored: Columns,
            resolved: Columns,
            order: LAYOUT_MISC,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "columns",
            initial: Columns::Auto,
        },
        column_fill => ColumnFill {
            authored: ColumnFill,
            resolved: ColumnFill,
            order: LAYOUT_MISC,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "column-fill",
            initial: ColumnFill::Balance,
        },
        column_span => ColumnSpan {
            authored: ColumnSpan,
            resolved: ColumnSpan,
            order: LAYOUT_MISC,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "column-span",
            initial: ColumnSpan::None,
        },
        break_before => BreakBefore {
            authored: BreakEdge,
            resolved: BreakEdge,
            order: LAYOUT_MISC,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "break-before",
            initial: BreakEdge::Auto,
        },
        break_after => BreakAfter {
            authored: BreakEdge,
            resolved: BreakEdge,
            order: LAYOUT_MISC,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "break-after",
            initial: BreakEdge::Auto,
        },
        break_inside => BreakInside {
            authored: BreakInside,
            resolved: BreakInside,
            order: LAYOUT_MISC,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "break-inside",
            initial: BreakInside::Auto,
        },
        box_decoration_break => BoxDecorationBreak {
            authored: BoxDecorationBreak,
            resolved: BoxDecorationBreak,
            order: LAYOUT_MISC,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "box-decoration-break",
            initial: BoxDecorationBreak::Slice,
        },
        border_collapse => BorderCollapse {
            authored: BorderCollapse,
            resolved: BorderCollapse,
            order: TABLE_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-collapse",
            initial: BorderCollapse::Separate,
        },
        border_spacing_x => BorderSpacingX {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: BORDER_SPACING_AXIS,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-spacing-x",
            initial: ResolvedLength::ZERO,
        },
        border_spacing_y => BorderSpacingY {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: BORDER_SPACING_AXIS,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-spacing-y",
            initial: ResolvedLength::ZERO,
        },
        table_layout => TableLayout {
            authored: TableLayout,
            resolved: TableLayout,
            order: TABLE_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "table-layout",
            initial: TableLayout::Auto,
        },
        caption_side => CaptionSide {
            authored: CaptionSide,
            resolved: CaptionSide,
            order: TABLE_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "caption-side",
            initial: CaptionSide::Top,
        },
        container_type => ContainerType {
            authored: ContainerType,
            resolved: ContainerType,
            order: CONTAINER,
            anim: None,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "container-type",
            initial: ContainerType::None,
        },
        container_name => ContainerName {
            authored: ContainerNameSpec<S>,
            resolved: Option<CowStr>,
            order: CONTAINER,
            anim: None,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "container-name",
            initial: None,
        },
        zoom => Zoom {
            authored: f32,
            resolved: f32,
            order: TRANSFORM_MISC,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: true,
            phase: Standard,
            css: "zoom",
            initial: 1.0_f32,
        },
    }
    paint {
        background_color => BackgroundColor {
            authored: ColorExpr<S>,
            resolved: Option<IssColor>,
            order: BG_COLOR,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "background-color",
            initial: None,
        },
        background_image => BackgroundImage {
            authored: BgImageDecl<S>,
            resolved: BackgroundStack,
            order: BG_IMAGE,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "background-image",
            initial: BackgroundStack::EMPTY,
        },
        background_clip => BackgroundClip {
            authored: BgClip,
            resolved: BgClip,
            order: BG_MISC,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "background-clip",
            initial: BgClip::Border,
        },
        border_top_width => BorderTopWidth {
            authored: LengthExpr<S>,
            resolved: f32,
            order: BORDER_WIDTH_SIDE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-top-width",
            initial: 0.0_f32,
        },
        border_right_width => BorderRightWidth {
            authored: LengthExpr<S>,
            resolved: f32,
            order: BORDER_WIDTH_SIDE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-right-width",
            initial: 0.0_f32,
        },
        border_bottom_width => BorderBottomWidth {
            authored: LengthExpr<S>,
            resolved: f32,
            order: BORDER_WIDTH_SIDE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-bottom-width",
            initial: 0.0_f32,
        },
        border_left_width => BorderLeftWidth {
            authored: LengthExpr<S>,
            resolved: f32,
            order: BORDER_WIDTH_SIDE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-left-width",
            initial: 0.0_f32,
        },
        border_top_color => BorderTopColor {
            authored: ColorExpr<S>,
            resolved: IssColor,
            order: BORDER_COLOR_SIDE,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-top-color",
            initial: IssColor::BLACK,
        },
        border_right_color => BorderRightColor {
            authored: ColorExpr<S>,
            resolved: IssColor,
            order: BORDER_COLOR_SIDE,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-right-color",
            initial: IssColor::BLACK,
        },
        border_bottom_color => BorderBottomColor {
            authored: ColorExpr<S>,
            resolved: IssColor,
            order: BORDER_COLOR_SIDE,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-bottom-color",
            initial: IssColor::BLACK,
        },
        border_left_color => BorderLeftColor {
            authored: ColorExpr<S>,
            resolved: IssColor,
            order: BORDER_COLOR_SIDE,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-left-color",
            initial: IssColor::BLACK,
        },
        border_style => BorderStyle {
            authored: BorderStyle,
            resolved: BorderStyle,
            order: BORDER_STYLE,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-style",
            initial: BorderStyle::Solid,
        },
        border_top_style => BorderTopStyle {
            authored: BorderStyle,
            resolved: BorderStyle,
            order: BORDER_STYLE_SIDE,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-top-style",
            initial: BorderStyle::Solid,
        },
        border_right_style => BorderRightStyle {
            authored: BorderStyle,
            resolved: BorderStyle,
            order: BORDER_STYLE_SIDE,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-right-style",
            initial: BorderStyle::Solid,
        },
        border_bottom_style => BorderBottomStyle {
            authored: BorderStyle,
            resolved: BorderStyle,
            order: BORDER_STYLE_SIDE,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-bottom-style",
            initial: BorderStyle::Solid,
        },
        border_left_style => BorderLeftStyle {
            authored: BorderStyle,
            resolved: BorderStyle,
            order: BORDER_STYLE_SIDE,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-left-style",
            initial: BorderStyle::Solid,
        },
        border_top_left_radius => BorderTopLeftRadius {
            authored: CornerRadiusExpr<S>,
            resolved: ResolvedCornerRadius,
            order: RADIUS_CORNER,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: true,
            phase: Standard,
            css: "border-top-left-radius",
            initial: ResolvedCornerRadius::ZERO,
        },
        border_top_right_radius => BorderTopRightRadius {
            authored: CornerRadiusExpr<S>,
            resolved: ResolvedCornerRadius,
            order: RADIUS_CORNER,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: true,
            phase: Standard,
            css: "border-top-right-radius",
            initial: ResolvedCornerRadius::ZERO,
        },
        border_bottom_right_radius => BorderBottomRightRadius {
            authored: CornerRadiusExpr<S>,
            resolved: ResolvedCornerRadius,
            order: RADIUS_CORNER,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: true,
            phase: Standard,
            css: "border-bottom-right-radius",
            initial: ResolvedCornerRadius::ZERO,
        },
        border_bottom_left_radius => BorderBottomLeftRadius {
            authored: CornerRadiusExpr<S>,
            resolved: ResolvedCornerRadius,
            order: RADIUS_CORNER,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: true,
            phase: Standard,
            css: "border-bottom-left-radius",
            initial: ResolvedCornerRadius::ZERO,
        },
        border_image_source => BorderImageSource {
            authored: BorderImageSourceSpec<S>,
            resolved: Option<PaintImage>,
            order: BORDER_IMAGE_LONGHAND,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-image-source",
            initial: None,
        },
        border_image_slice => BorderImageSlice {
            authored: BorderImageSliceSpec,
            resolved: BorderImageSliceSpec,
            order: BORDER_IMAGE_LONGHAND,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-image-slice",
            initial: BorderImageSliceSpec::DEFAULT,
        },
        border_image_width => BorderImageWidth {
            authored: RefSpec<S, BorderImageWidthSpec<S>>,
            resolved: ResolvedBorderImageWidth,
            order: BORDER_IMAGE_LONGHAND,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-image-width",
            initial: ResolvedBorderImageWidth::ONE,
        },
        border_image_outset => BorderImageOutset {
            authored: RefSpec<S, BorderImageOutsetSpec<S>>,
            resolved: ResolvedBorderImageOutset,
            order: BORDER_IMAGE_LONGHAND,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-image-outset",
            initial: ResolvedBorderImageOutset::ZERO,
        },
        border_image_repeat => BorderImageRepeat {
            authored: BorderImageRepeatSpec,
            resolved: BorderImageRepeatSpec,
            order: BORDER_IMAGE_LONGHAND,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "border-image-repeat",
            initial: BorderImageRepeatSpec::STRETCH,
        },
        box_shadow => BoxShadow {
            authored: BoxShadowDecl<S>,
            resolved: BoxShadowList,
            order: SHADOW,
            anim: RepeatableList,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "box-shadow",
            initial: BoxShadowList::EMPTY,
        },
        outline_width => OutlineWidth {
            authored: LengthExpr<S>,
            resolved: f32,
            order: OUTLINE_LONGHAND,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "outline-width",
            initial: 0.0_f32,
        },
        outline_style => OutlineStyle {
            authored: OutlineStyle,
            resolved: OutlineStyle,
            order: OUTLINE_LONGHAND,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "outline-style",
            initial: OutlineStyle::None,
        },
        outline_color => OutlineColor {
            authored: ColorExpr<S>,
            resolved: IssColor,
            order: OUTLINE_LONGHAND,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "outline-color",
            initial: IssColor::BLACK,
        },
        outline_offset => OutlineOffset {
            authored: LengthExpr<S>,
            resolved: f32,
            order: OUTLINE_LONGHAND,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "outline-offset",
            initial: 0.0_f32,
        },
        column_rule_width => ColumnRuleWidth {
            authored: LengthExpr<S>,
            resolved: f32,
            order: OUTLINE_LONGHAND,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "column-rule-width",
            initial: 0.0_f32,
        },
        column_rule_style => ColumnRuleStyle {
            authored: BorderStyle,
            resolved: BorderStyle,
            order: OUTLINE_LONGHAND,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "column-rule-style",
            initial: BorderStyle::None,
        },
        column_rule_color => ColumnRuleColor {
            authored: ColorExpr<S>,
            resolved: IssColor,
            order: OUTLINE_LONGHAND,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "column-rule-color",
            initial: IssColor::BLACK,
        },
        ring => Ring {
            authored: RefSpec<S, RingDecl<S>>,
            resolved: Option<ResolvedRing>,
            order: RING,
            anim: Custom,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "--tw-ring",
            initial: None,
        },
        divide_x => DivideX {
            authored: Option<LengthExpr<S>>,
            resolved: Option<f32>,
            order: DIVIDE,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "--tw-divide-x",
            initial: None,
        },
        divide_y => DivideY {
            authored: Option<LengthExpr<S>>,
            resolved: Option<f32>,
            order: DIVIDE,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "--tw-divide-y",
            initial: None,
        },
        divide_color => DivideColor {
            authored: ColorExpr<S>,
            resolved: IssColor,
            order: DIVIDE,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "--tw-divide-color",
            initial: IssColor::BLACK,
        },
        divide_style => DivideStyle {
            authored: BorderStyle,
            resolved: BorderStyle,
            order: DIVIDE,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "--tw-divide-style",
            initial: BorderStyle::Solid,
        },
        divide_x_reverse => DivideXReverse {
            authored: bool,
            resolved: bool,
            order: DIVIDE,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "--tw-divide-x-reverse",
            initial: false,
        },
        divide_y_reverse => DivideYReverse {
            authored: bool,
            resolved: bool,
            order: DIVIDE,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "--tw-divide-y-reverse",
            initial: false,
        },
        svg_fill => SvgFill {
            authored: SvgPaintSpec<S>,
            resolved: Option<SvgPaint>,
            order: SVG,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "fill",
            initial: None,
        },
        svg_stroke => SvgStroke {
            authored: SvgPaintSpec<S>,
            resolved: Option<SvgPaint>,
            order: SVG,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "stroke",
            initial: None,
        },
        svg_stroke_width => SvgStrokeWidth {
            authored: Option<LengthExpr<S>>,
            resolved: Option<f32>,
            order: SVG,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "stroke-width",
            initial: None,
        },
        // Effects sub-group inside Paint (affects_effects: true)
        opacity => Opacity {
            authored: f32,
            resolved: f32,
            order: OPACITY_BLEND,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: true,
            affects_stacking: true,
            affects_hit_test: false,
            phase: Standard,
            css: "opacity",
            initial: 1.0_f32,
        },
        mix_blend_mode => MixBlendMode {
            authored: MixBlendMode,
            resolved: MixBlendMode,
            order: OPACITY_BLEND,
            anim: Discrete,
            affects_layout: false,
            affects_effects: true,
            affects_stacking: true,
            affects_hit_test: false,
            phase: Standard,
            css: "mix-blend-mode",
            initial: MixBlendMode::Normal,
        },
        isolation => Isolation {
            authored: Isolation,
            resolved: Isolation,
            order: LAYOUT_MISC,
            anim: Discrete,
            affects_layout: false,
            affects_effects: true,
            affects_stacking: true,
            affects_hit_test: false,
            phase: Standard,
            css: "isolation",
            initial: Isolation::Auto,
        },
        filter => Filter {
            authored: FilterDecl<S>,
            resolved: FilterChain,
            order: FILTER,
            anim: Custom,
            affects_layout: false,
            affects_effects: true,
            affects_stacking: true,
            affects_hit_test: false,
            phase: Standard,
            css: "filter",
            initial: FilterChain::EMPTY,
        },
        backdrop_filter => BackdropFilter {
            authored: BackdropFilterDecl<S>,
            resolved: FilterChain,
            order: BACKDROP_FILTER,
            anim: Custom,
            affects_layout: false,
            affects_effects: true,
            affects_stacking: true,
            affects_hit_test: false,
            phase: Standard,
            css: "backdrop-filter",
            initial: FilterChain::EMPTY,
        },
        clip_path => ClipPath {
            authored: ClipPathSpec<S>,
            resolved: ClipShape,
            order: CLIP_PATH,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: true,
            affects_stacking: true,
            affects_hit_test: true,
            phase: Standard,
            css: "clip-path",
            initial: ClipShape::None,
        },
        mask_image => MaskImage {
            authored: MaskImageDecl<S>,
            resolved: MaskStack,
            order: MASK_PROP,
            anim: Discrete,
            affects_layout: false,
            affects_effects: true,
            affects_stacking: true,
            affects_hit_test: false,
            phase: Standard,
            css: "mask-image",
            initial: MaskStack::EMPTY,
        },
        transform => Transform {
            authored: TransformDecl<S>,
            resolved: TransformList,
            order: TRANSFORM_FN,
            anim: Custom,
            affects_layout: false,
            affects_effects: true,
            affects_stacking: true,
            affects_hit_test: true,
            phase: Standard,
            css: "transform",
            initial: TransformList::EMPTY,
        },
        transform_origin => TransformOrigin {
            authored: RefSpec<S, [LengthExpr<S>; 3]>,
            resolved: [ResolvedLength; 3],
            order: TRANSFORM_ORIGIN,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: true,
            affects_stacking: false,
            affects_hit_test: true,
            phase: Standard,
            css: "transform-origin",
            initial: [
                ResolvedLength::Percent(50.0),
                ResolvedLength::Percent(50.0),
                ResolvedLength::ZERO,
            ],
        },
        perspective => Perspective {
            authored: Option<LengthExpr<S>>,
            resolved: Option<f32>,
            order: TRANSFORM_MISC,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: true,
            affects_stacking: true,
            affects_hit_test: false,
            phase: Standard,
            css: "perspective",
            initial: None,
        },
        perspective_origin => PerspectiveOrigin {
            authored: RefSpec<S, [LengthExpr<S>; 2]>,
            resolved: [ResolvedLength; 2],
            order: PERSPECTIVE_ORIGIN,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: true,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "perspective-origin",
            initial: [ResolvedLength::Percent(50.0), ResolvedLength::Percent(50.0)],
        },
        transform_style => TransformStyle {
            authored: TransformStyle,
            resolved: TransformStyle,
            order: TRANSFORM_MISC,
            anim: Discrete,
            affects_layout: false,
            affects_effects: true,
            affects_stacking: true,
            affects_hit_test: false,
            phase: Standard,
            css: "transform-style",
            initial: TransformStyle::Flat,
        },
        backface_visibility => BackfaceVisibility {
            authored: BackfaceVisibility,
            resolved: BackfaceVisibility,
            order: TRANSFORM_MISC,
            anim: Discrete,
            affects_layout: false,
            affects_effects: true,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "backface-visibility",
            initial: BackfaceVisibility::Visible,
        },
        compositor_hint => CompositorHint {
            authored: CompositorHint,
            resolved: CompositorHint,
            order: INTERACTIVITY,
            anim: None,
            affects_layout: false,
            affects_effects: true,
            affects_stacking: true,
            affects_hit_test: false,
            phase: Standard,
            css: "will-change",
            initial: CompositorHint::AUTO,
        },
    }
    animation {
        transition_property => TransitionProperty {
            authored: TransitionTargetSpec<S>,
            resolved: ResolvedTransitionTarget,
            order: MOTION,
            anim: None,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "transition-property",
            initial: ResolvedTransitionTarget::None,
        },
        transition_behavior => TransitionBehavior {
            authored: TransitionBehavior,
            resolved: TransitionBehavior,
            order: MOTION,
            anim: None,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "transition-behavior",
            initial: TransitionBehavior::Normal,
        },
        transition_duration => TransitionDuration {
            authored: DurationExpr<S>,
            resolved: f32,
            order: MOTION,
            anim: None,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "transition-duration",
            initial: 0.0_f32,
        },
        transition_delay => TransitionDelay {
            authored: DurationExpr<S>,
            resolved: f32,
            order: MOTION,
            anim: None,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "transition-delay",
            initial: 0.0_f32,
        },
        transition_timing => TransitionTiming {
            authored: EasingSpec,
            resolved: EasingSpec,
            order: MOTION,
            anim: None,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "transition-timing-function",
            initial: EasingSpec::Initial,
        },
        animation => Animation {
            authored: RefSpec<S, AnimationSpec<S>>,
            resolved: ResolvedAnimationSpec,
            order: MOTION,
            anim: None,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "animation",
            initial: ResolvedAnimationSpec::None,
        },
    }
    text_reset {
        text_decoration_line => TextDecorationLine {
            authored: TextDecorationLine,
            resolved: TextDecorationLine,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "text-decoration-line",
            initial: TextDecorationLine::NONE,
        },
        text_decoration_style => TextDecorationStyle {
            authored: TextDecorationStyle,
            resolved: TextDecorationStyle,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "text-decoration-style",
            initial: TextDecorationStyle::Solid,
        },
        text_decoration_color => TextDecorationColor {
            authored: ColorExpr<S>,
            resolved: IssColor,
            order: TYPO_PROP,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "text-decoration-color",
            initial: IssColor::BLACK,
        },
        text_decoration_thickness => TextDecorationThickness {
            authored: TextDecorationThickness,
            resolved: TextDecorationThickness,
            order: TYPO_PROP,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "text-decoration-thickness",
            initial: TextDecorationThickness::Auto,
        },
        text_underline_offset => TextUnderlineOffset {
            authored: TextUnderlineOffset,
            resolved: TextUnderlineOffset,
            order: TYPO_PROP,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "text-underline-offset",
            initial: TextUnderlineOffset::Auto,
        },
        text_decoration_skip_ink => TextDecorationSkipInk {
            authored: TextDecorationSkipInk,
            resolved: TextDecorationSkipInk,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "text-decoration-skip-ink",
            initial: TextDecorationSkipInk::Auto,
        },
        text_overflow => TextOverflow {
            authored: TextOverflow,
            resolved: TextOverflow,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "text-overflow",
            initial: TextOverflow::Clip,
        },
        line_clamp => LineClamp {
            authored: LineClamp,
            resolved: LineClamp,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "-webkit-line-clamp",
            initial: LineClamp::None,
        },
        text_shadow => TextShadow {
            authored: BoxShadowDecl<S>,
            resolved: BoxShadowList,
            order: TEXT_SHADOW,
            anim: RepeatableList,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "text-shadow",
            initial: BoxShadowList::EMPTY,
        },
        vertical_align => VerticalAlign {
            authored: VerticalAlign,
            resolved: VerticalAlign,
            order: TYPO_PROP,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "vertical-align",
            initial: VerticalAlign::Baseline,
        },
        content => Content {
            authored: ContentSpec<S>,
            resolved: ResolvedContent,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "content",
            initial: ResolvedContent::Normal,
        },
    }
    text_inherited {
        direction => Direction {
            authored: IssDirection,
            resolved: IssDirection,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: FontAndColor,
            css: "direction",
            initial: IssDirection::Ltr,
        },
        font_size => FontSize {
            authored: LengthExpr<S>,
            resolved: f32,
            order: FONT_SIZE,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: FontAndColor,
            css: "font-size",
            initial: 16.0_f32,
        },
        line_height => LineHeight {
            authored: LineHeightExpr<S>,
            resolved: ResolvedLineHeight,
            order: LINE_HEIGHT,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: FontAndColor,
            css: "line-height",
            initial: ResolvedLineHeight::Relative(1.5),
        },
        color => Color {
            authored: ColorExpr<S>,
            resolved: IssColor,
            order: TYPO_PROP,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: FontAndColor,
            css: "color",
            initial: IssColor::BLACK,
        },
        letter_spacing => LetterSpacing {
            authored: LetterSpacingExpr<S>,
            resolved: f32,
            order: TYPO_PROP,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "letter-spacing",
            initial: 0.0_f32,
        },
        word_spacing => WordSpacing {
            authored: LengthExpr<S>,
            resolved: f32,
            order: TYPO_PROP,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "word-spacing",
            initial: 0.0_f32,
        },
        font_family => FontFamily {
            authored: FontFamilyStackSpec<S>,
            resolved: SmallCow<FontFamilyEntry, 2>,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "font-family",
            initial: SmallCow::Static(&[FontFamilyEntry::Sans]),
        },
        font_weight => FontWeight {
            authored: FontWeight,
            resolved: FontWeight,
            order: TYPO_PROP,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "font-weight",
            initial: FontWeight::Normal,
        },
        font_style => FontStyle {
            authored: FontStyle,
            resolved: FontStyle,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "font-style",
            initial: FontStyle::Normal,
        },
        font_stretch => FontStretch {
            authored: FontStretch,
            resolved: FontStretch,
            order: TYPO_PROP,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "font-stretch",
            initial: FontStretch::Normal,
        },
        font_variant_numeric => FontVariantNumeric {
            authored: FontVariantNumeric,
            resolved: FontVariantNumeric,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "font-variant-numeric",
            initial: FontVariantNumeric::NORMAL,
        },
        font_features => FontFeatures {
            authored: FontFeatureListSpec<S>,
            resolved: SmallCopyCow<FontFeatureTag, 4>,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "font-feature-settings",
            initial: SmallCopyCow::EMPTY,
        },
        font_smoothing => FontSmoothing {
            authored: Option<FontSmoothing>,
            resolved: Option<FontSmoothing>,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "-webkit-font-smoothing",
            initial: None,
        },
        text_align => TextAlign {
            authored: TextAlign,
            resolved: TextAlign,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "text-align",
            initial: TextAlign::Start,
        },
        text_transform => TextTransform {
            authored: TextTransform,
            resolved: TextTransform,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "text-transform",
            initial: TextTransform::None,
        },
        text_wrap => TextWrap {
            authored: TextWrap,
            resolved: TextWrap,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "text-wrap",
            initial: TextWrap::Wrap,
        },
        white_space => WhiteSpace {
            authored: WhiteSpace,
            resolved: WhiteSpace,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "white-space",
            initial: WhiteSpace::Normal,
        },
        word_break => WordBreak {
            authored: WordBreak,
            resolved: WordBreak,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "word-break",
            initial: WordBreak::Normal,
        },
        overflow_wrap => OverflowWrap {
            authored: OverflowWrap,
            resolved: OverflowWrap,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "overflow-wrap",
            initial: OverflowWrap::Normal,
        },
        hyphens => Hyphens {
            authored: Hyphens,
            resolved: Hyphens,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "hyphens",
            initial: Hyphens::None,
        },
        text_indent => TextIndent {
            authored: LengthExpr<S>,
            resolved: f32,
            order: TYPO_PROP,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "text-indent",
            initial: 0.0_f32,
        },
        tab_size => TabSize {
            authored: u8,
            resolved: u8,
            order: TYPO_PROP,
            anim: ByComputedValue,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "tab-size",
            initial: 4_u8,
        },
        list_style_type => ListStyleType {
            authored: ListStyleTypeSpec<S>,
            resolved: ResolvedListStyleType,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "list-style-type",
            initial: ResolvedListStyleType::None,
        },
        list_style_position => ListStylePosition {
            authored: ListStylePosition,
            resolved: ListStylePosition,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "list-style-position",
            initial: ListStylePosition::Outside,
        },
        list_style_image => ListStyleImage {
            authored: Option<ImageSource<S>>,
            resolved: Option<ResolvedImageSource>,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "list-style-image",
            initial: None,
        },
        writing_mode => WritingMode {
            authored: WritingMode,
            resolved: WritingMode,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "writing-mode",
            initial: WritingMode::HorizontalTb,
        },
        text_orientation => TextOrientation {
            authored: TextOrientation,
            resolved: TextOrientation,
            order: TYPO_PROP,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "text-orientation",
            initial: TextOrientation::Mixed,
        },
    }
    interaction_inherited {
        visibility => Visibility {
            authored: Visibility,
            resolved: Visibility,
            order: LAYOUT_MISC,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: true,
            phase: Standard,
            css: "visibility",
            initial: Visibility::Visible,
        },
        pointer_events => PointerEvents {
            authored: PointerEvents,
            resolved: PointerEvents,
            order: INTERACTIVITY,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: true,
            phase: Standard,
            css: "pointer-events",
            initial: PointerEvents::Auto,
        },
        cursor => Cursor {
            authored: CursorSpec<S>,
            resolved: ResolvedCursor,
            order: INTERACTIVITY,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: true,
            phase: Standard,
            css: "cursor",
            initial: ResolvedCursor::Keyword(crate::Cursor::Auto),
        },
        user_select => UserSelect {
            authored: UserSelect,
            resolved: UserSelect,
            order: INTERACTIVITY,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "user-select",
            initial: UserSelect::Auto,
        },
        color_scheme => ColorScheme {
            authored: ColorScheme,
            resolved: ColorScheme,
            order: INTERACTIVITY,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "color-scheme",
            initial: ColorScheme::Normal,
        },
        accent_color => AccentColor {
            authored: ColorOrAuto<S>,
            resolved: Option<IssColor>,
            order: INTERACTIVITY,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "accent-color",
            initial: None,
        },
        caret_color => CaretColor {
            authored: ColorOrAuto<S>,
            resolved: Option<IssColor>,
            order: INTERACTIVITY,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "caret-color",
            initial: None,
        },
        forced_color_adjust => ForcedColorAdjust {
            authored: ForcedColorAdjust,
            resolved: ForcedColorAdjust,
            order: A11Y,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "forced-color-adjust",
            initial: ForcedColorAdjust::Auto,
        },
    }
    interaction_reset {
        appearance => Appearance {
            authored: Appearance,
            resolved: Appearance,
            order: INTERACTIVITY,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "appearance",
            initial: Appearance::Auto,
        },
        field_sizing => FieldSizing {
            authored: FieldSizing,
            resolved: FieldSizing,
            order: INTERACTIVITY,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "field-sizing",
            initial: FieldSizing::Fixed,
        },
        resize => Resize {
            authored: Resize,
            resolved: Resize,
            order: INTERACTIVITY,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "resize",
            initial: Resize::None,
        },
        scroll_behavior => ScrollBehavior {
            authored: ScrollBehavior,
            resolved: ScrollBehavior,
            order: INTERACTIVITY,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "scroll-behavior",
            initial: ScrollBehavior::Auto,
        },
        scrollbar_color => ScrollbarColor {
            authored: RefSpec<S, ScrollbarColorsSpec<S>>,
            resolved: ResolvedScrollbarColors,
            order: INTERACTIVITY,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "scrollbar-color",
            initial: ResolvedScrollbarColors::Auto,
        },
        scrollbar_width => ScrollbarWidth {
            authored: ScrollbarWidth,
            resolved: ScrollbarWidth,
            order: INTERACTIVITY,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "scrollbar-width",
            initial: ScrollbarWidth::Auto,
        },
        scrollbar_gutter => ScrollbarGutter {
            authored: ScrollbarGutter,
            resolved: ScrollbarGutter,
            order: INTERACTIVITY,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "scrollbar-gutter",
            initial: ScrollbarGutter::Auto,
        },
        scroll_margin_top => ScrollMarginTop {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: SCROLL_MARGIN_SIDE,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "scroll-margin-top",
            initial: ResolvedLength::ZERO,
        },
        scroll_margin_right => ScrollMarginRight {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: SCROLL_MARGIN_SIDE,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "scroll-margin-right",
            initial: ResolvedLength::ZERO,
        },
        scroll_margin_bottom => ScrollMarginBottom {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: SCROLL_MARGIN_SIDE,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "scroll-margin-bottom",
            initial: ResolvedLength::ZERO,
        },
        scroll_margin_left => ScrollMarginLeft {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: SCROLL_MARGIN_SIDE,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "scroll-margin-left",
            initial: ResolvedLength::ZERO,
        },
        scroll_padding_top => ScrollPaddingTop {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: SCROLL_PADDING_SIDE,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "scroll-padding-top",
            initial: ResolvedLength::ZERO,
        },
        scroll_padding_right => ScrollPaddingRight {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: SCROLL_PADDING_SIDE,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "scroll-padding-right",
            initial: ResolvedLength::ZERO,
        },
        scroll_padding_bottom => ScrollPaddingBottom {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: SCROLL_PADDING_SIDE,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "scroll-padding-bottom",
            initial: ResolvedLength::ZERO,
        },
        scroll_padding_left => ScrollPaddingLeft {
            authored: LengthExpr<S>,
            resolved: ResolvedLength,
            order: SCROLL_PADDING_SIDE,
            anim: ByComputedValue,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "scroll-padding-left",
            initial: ResolvedLength::ZERO,
        },
        scroll_snap_align => ScrollSnapAlign {
            authored: ScrollSnapAlign,
            resolved: ScrollSnapAlign,
            order: INTERACTIVITY,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "scroll-snap-align",
            initial: ScrollSnapAlign::None,
        },
        scroll_snap_stop => ScrollSnapStop {
            authored: ScrollSnapStop,
            resolved: ScrollSnapStop,
            order: INTERACTIVITY,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "scroll-snap-stop",
            initial: ScrollSnapStop::Normal,
        },
        scroll_snap_type => ScrollSnapType {
            authored: ScrollSnapType,
            resolved: ScrollSnapType,
            order: INTERACTIVITY,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "scroll-snap-type",
            initial: ScrollSnapType::None,
        },
        scroll_snap_strictness => ScrollSnapStrictness {
            authored: ScrollSnapStrictness,
            resolved: ScrollSnapStrictness,
            order: INTERACTIVITY,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "scroll-snap-strictness",
            initial: ScrollSnapStrictness::Proximity,
        },
        touch_action => TouchAction {
            authored: TouchAction,
            resolved: TouchAction,
            order: INTERACTIVITY,
            anim: Discrete,
            affects_layout: false,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: true,
            phase: Standard,
            css: "touch-action",
            initial: TouchAction::AUTO,
        },
        sr_only => SrOnly {
            authored: bool,
            resolved: bool,
            order: A11Y,
            anim: Discrete,
            affects_layout: true,
            affects_effects: false,
            affects_stacking: false,
            affects_hit_test: false,
            phase: Standard,
            css: "--tw-sr-only",
            initial: false,
        },
    }
}

/// Compile-time transition property bitset presets derived from [`PropId`].
pub struct TransitionMask;

impl TransitionMask {
    pub const NONE: PropBitSet = PropBitSet::EMPTY;
    pub const ALL: PropBitSet = PropBitSet::ANIMATABLE;
    pub const OPACITY: PropBitSet = PropBitSet::EMPTY.with(PropId::Opacity);
    pub const SHADOW: PropBitSet = PropBitSet::EMPTY
        .with(PropId::BoxShadow)
        .with(PropId::TextShadow);
    pub const TRANSFORM: PropBitSet = PropBitSet::EMPTY
        .with(PropId::Transform)
        .with(PropId::TransformOrigin);
    pub const COLORS: PropBitSet = PropBitSet::EMPTY
        .with(PropId::Color)
        .with(PropId::BackgroundColor)
        .with(PropId::BorderTopColor)
        .with(PropId::BorderRightColor)
        .with(PropId::BorderBottomColor)
        .with(PropId::BorderLeftColor)
        .with(PropId::OutlineColor)
        .with(PropId::TextDecorationColor)
        .with(PropId::DivideColor)
        .with(PropId::SvgFill)
        .with(PropId::SvgStroke);
    pub const DEFAULT: PropBitSet = Self::COLORS
        .union(Self::OPACITY)
        .union(Self::SHADOW)
        .union(Self::TRANSFORM)
        .with(PropId::Filter)
        .with(PropId::BackdropFilter);
}

impl PropId {
    /// Returns `true` for slot-packed / bitflag CSS properties whose matching rules across
    /// different predicates must fold via `compose_prop_values` rather than last-rule replace.
    #[inline]
    pub const fn is_composable_slot_family(self) -> bool {
        matches!(
            self,
            Self::Filter
                | Self::BackdropFilter
                | Self::Transform
                | Self::BackgroundImage
                | Self::MaskImage
                | Self::BoxShadow
                | Self::TextShadow
                | Self::Ring
                | Self::ScrollbarColor
                | Self::FontVariantNumeric
                | Self::TouchAction
        )
    }
}

// Compile-time invariants verifying contiguous consumer bands, contiguous inherited band,
// and `.rodata` promotion safety (`!needs_drop`).
const _: () = assert!(!core::mem::needs_drop::<PropId>());
const _: () = assert!(!core::mem::needs_drop::<PropBitSet>());
const _: () = assert!(!core::mem::needs_drop::<PropValue<StaticStorage>>());
const _: () = assert!(PropId::FIRST_LAYOUT == 0);
const _: () = assert!(PropId::LAST_LAYOUT + 1 == PropId::FIRST_PAINT);
const _: () = assert!(PropId::LAST_PAINT + 1 == PropId::FIRST_ANIMATION);
const _: () = assert!(PropId::LAST_ANIMATION + 1 == PropId::FIRST_TEXT);
const _: () = assert!(PropId::LAST_TEXT + 1 == PropId::FIRST_INTERACTION);
const _: () = assert!((PropId::LAST_INTERACTION as usize) + 1 == PropId::COUNT);
const _: () = assert!(PropId::LAST_INHERITED_TEXT + 1 == PropId::FIRST_INHERITED_INTERACTION);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contiguous_consumer_and_inherited_bands_match_meta() {
        for (idx, &id) in PropId::ALL.iter().enumerate() {
            assert_eq!(id as usize, idx);
            assert_eq!(PropId::from_u16(idx as u16), Some(id));
            let meta = id.meta();
            assert_eq!(meta.id, id);
            assert_eq!(meta.domain, id.domain());
            assert_eq!(meta.inherited, id.is_inherited());
            assert_eq!(PropBitSet::INHERITED.contains(id), meta.inherited);
            assert_eq!(PropBitSet::AFFECTS_LAYOUT.contains(id), meta.affects_layout);
            assert_eq!(PropBitSet::AFFECTS_EFFECTS.contains(id), meta.affects_effects);
        }
        assert_eq!(PropId::from_u16(PropId::COUNT as u16), None);
    }

    #[test]
    fn compute_order_places_phase_one_first() {
        let mut saw_phase_two = false;
        let mut phase_one_count = 0usize;
        for &id in &COMPUTE_ORDER {
            match id.meta().phase {
                ComputePhase::FontAndColor => {
                    assert!(
                        !saw_phase_two,
                        "Phase 1 property {id:?} appeared after Phase 2"
                    );
                    phase_one_count += 1;
                }
                ComputePhase::Standard => {
                    saw_phase_two = true;
                }
            }
        }
        assert_eq!(phase_one_count, 4); // direction, font_size, line_height, color
        assert_eq!(PropBitSet::PHASE_FONT_AND_COLOR.count(), 4);
    }

    #[test]
    fn prop_value_round_trips_to_owned() {
        let v: PropValue<StaticStorage> = PropValue::PaddingTop(LengthExpr::Px(16.0));
        assert_eq!(v.prop_id(), PropId::PaddingTop);
        let owned = v.to_owned_value();
        assert_eq!(owned.prop_id(), PropId::PaddingTop);
        assert_eq!(owned, PropValue::PaddingTop(LengthExpr::Px(16.0)));
    }

    #[test]
    fn bitset_domains_partition_all_properties() {
        let union = PropBitSet::LAYOUT
            .union(PropBitSet::PAINT)
            .union(PropBitSet::ANIMATION)
            .union(PropBitSet::TEXT)
            .union(PropBitSet::INTERACTION);
        assert_eq!(union, PropBitSet::ALL);
        assert_eq!(union.count() as usize, PropId::COUNT);

        // Pairwise disjoint consumer bands.
        assert!(!PropBitSet::LAYOUT.intersects(PropBitSet::PAINT));
        assert!(!PropBitSet::PAINT.intersects(PropBitSet::ANIMATION));
        assert!(!PropBitSet::ANIMATION.intersects(PropBitSet::TEXT));
        assert!(!PropBitSet::TEXT.intersects(PropBitSet::INTERACTION));

        // Inherited band equals inherited text + inherited interaction.
        assert_eq!(
            PropBitSet::INHERITED,
            PropBitSet::INHERITED_TEXT.union(PropBitSet::INHERITED_INTERACTION)
        );
        assert!(TransitionMask::DEFAULT.intersects(TransitionMask::COLORS));
        assert!(TransitionMask::DEFAULT.contains(PropId::Filter));
        assert!(TransitionMask::DEFAULT.contains(PropId::BackdropFilter));

        // Handled proof token minting via sealed ConsumerWitness.
        let witness = ConsumerWitness::__iss_internal_builder_seal();
        let _proof: Handled<prop_tags::ClipPath> = Handled::prove(witness);
    }
}
