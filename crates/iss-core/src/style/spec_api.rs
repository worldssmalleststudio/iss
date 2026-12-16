//! High-level ergonomic API over [`StyleSpec`] (`pub type IssStyle = StyleSpec`),
//! [`StyleRef`], and [`TwStyle`] for composition, selector/viewport/theme resolution,
//! fast-path [`FeatureFlags`] detection, and typed base-property inspection.

use core::ops::Deref;
use std::sync::Arc;

use crate::color::IssColor;
use crate::{ShapeOutside, TextOrientation, WritingMode};
use crate::schema::{PropBitSet, PropId, PropValue};
use crate::storage::{OwnedStorage, RefSpec, StaticStorage, Storage};
use crate::style::compute::compute_data_with_ctx;
use crate::style::computed::{ComputedStyle, EvalEnv, InheritedEnv};
use crate::style::monoid::compose_prop_values;
use crate::style::spec::{
    DirMask, IntraTier, MediaFlags, OwnedStyleSpec, Predicate, PredicateFlags, Rule, SelectorAtom,
    SelectorMarkers, StaticStyleSpec, StyleSpec, StyleSpecData, TwStyle,
};
use crate::style::{
    AccentColor, AlignContent, AlignItems, AlignSelf, Appearance, AspectRatio, AuthoredCorners,
    BackfaceVisibility, BgAttachment, BgBlendMode, BgClip, BgColorKeyword, BgRepeat,
    BgSize, BorderCollapse, BorderColorKeyword, BorderStyle, BorderStyles, BoxDecorationBreak, BoxSizing,
    BreakEdge, BreakInside, CaptionSide, CaretColor, ColorScheme, ColumnFill, ColumnSpan, Columns,
    ContainerType, Cursor,
    Display, FeatureFlags, FieldSizing, FlexDirection, FlexWrap, Float, FontFamily, FontSmoothing,
    FontStretch, FontStyle, FontVariantNumeric, FontWeight, ForcedColorAdjust, GridAutoFlow,
    GridLine, GridTemplate, GridTrack, GridTrackBound, Hyphens, IssContrast, IssDirection,
    IssLength, IssOffset, JustifyContent, JustifyItems, JustifySelf, LineClamp, LineHeight,
    ListStylePosition, MixBlendMode, NodeStateFlags, ObjectFit, ObjectPosition, OutlineColor,
    OutlineStyle, Overflow, OverflowWrap, OverscrollBehavior, PointerEvents, Position,
    PseudoElement, Resize, ResolvedCorners, ScrollBehavior, ScrollSnapAlign, ScrollSnapStop,
    ScrollSnapStrictness, ScrollSnapType, ScrollbarGutter, ScrollbarWidth, SelectorEvalContext,
    ShadowPreset, Sides, SimpleState, SvgPaint, TableLayout, TextAlign, TextColorKeyword,
    TextDecorationLine, TextDecorationSkipInk, TextDecorationStyle, TextDecorationThickness,
    TextOverflow, TextTransform, TextUnderlineOffset, TextWrap, TouchAction, TransformStyle, TransitionBehavior, UserSelect,
    VariantKey, VerticalAlign, ViewportResolveCtx, Visibility, WhiteSpace, WillChange, WordBreak,
    ZIndex, DEFAULT_RING_COLOR,
};
use crate::theme::IssTheme;
use crate::token::{TokenId, TokenTable, TokenValue};
use crate::values::{
    BoxShadowDecl, ColorExpr, ColorOrAuto, CompositorHint, ContentSpec, CursorSpec, EasingSpec,
    FontFamilyEntrySpec, LengthExpr, LineHeightExpr, OffsetExpr, ResolvedAnimationSpec,
    ResolvedContent, ResolvedGridTemplate, ResolvedGridTrack, ResolvedGridTrackBound,
    ResolvedLength, ResolvedOutline, ResolvedTransitionTarget, RingDecl, SizeExpr,
};

/// Canonical authored style type (`StyleSpec`: static `.rodata` borrow or `Arc<OwnedStyleSpec>`).
pub type IssStyle = StyleSpec;

/// Backwards-compatible alias for a resolved [`StyleSpec`].
pub type ResolvedStyle = StyleSpec;

/// Borrowed/static/owned handle around [`StyleSpec`] supporting zero-cost O(1) cloning and
/// direct [`Deref<Target = StyleSpec>`].
#[derive(Debug, Clone)]
pub struct StyleRef<'a> {
    inner: StyleSpec,
    _marker: core::marker::PhantomData<&'a StyleSpec>,
}

impl<'a> StyleRef<'a> {
    #[inline]
    pub const fn static_spec(spec: &'static StaticStyleSpec) -> Self {
        Self {
            inner: StyleSpec::Static(spec),
            _marker: core::marker::PhantomData,
        }
    }

    #[inline]
    pub fn owned(spec: StyleSpec) -> Self {
        Self {
            inner: spec,
            _marker: core::marker::PhantomData,
        }
    }

    #[inline]
    pub fn borrowed(spec: &'a StyleSpec) -> Self {
        Self {
            inner: spec.clone(),
            _marker: core::marker::PhantomData,
        }
    }

    #[inline]
    pub fn as_static(&self) -> Option<&'static StaticStyleSpec> {
        match self.inner {
            StyleSpec::Static(s) => Some(s),
            StyleSpec::Owned(_) => None,
        }
    }

    #[inline]
    pub fn is_static(&self) -> bool {
        matches!(self.inner, StyleSpec::Static(_))
    }

    #[inline]
    pub fn as_spec(&self) -> &StyleSpec {
        &self.inner
    }

    #[inline]
    pub fn into_owned(self) -> StyleSpec {
        self.inner
    }

    #[inline]
    pub fn as_style_ref(&self) -> StyleRef<'_> {
        Self {
            inner: self.inner.clone(),
            _marker: core::marker::PhantomData,
        }
    }

    #[inline]
    pub fn resolve(self, viewport_width: f32, is_dark: bool) -> StyleRef<'a> {
        if !self.inner.needs_viewport_or_dark_eval() {
            return self;
        }
        StyleRef::owned(self.inner.resolve(viewport_width, is_dark))
    }

    #[inline]
    pub fn resolve_for_width(self, viewport_width: f32) -> StyleRef<'a> {
        if !self.inner.predicate_flags().contains(PredicateFlags::HAS_RESPONSIVE) {
            return self;
        }
        StyleRef::owned(self.inner.resolve_for_width(viewport_width))
    }

    #[inline]
    pub fn resolve_dark(self, is_dark: bool) -> StyleRef<'a> {
        if !self.inner.has_unresolved_dark() {
            return self;
        }
        StyleRef::owned(self.inner.resolve_dark(is_dark))
    }

    #[inline]
    pub fn resolve_with_states(
        self,
        viewport_width: f32,
        is_dark: bool,
        active_states: VariantKey,
    ) -> StyleRef<'a> {
        if self.inner.predicate_flags().is_pure_base() && !self.inner.has_theme_tokens() {
            return self;
        }
        StyleRef::owned(
            self.inner
                .resolve_with_states(viewport_width, is_dark, active_states),
        )
    }

    #[inline]
    pub fn resolve_viewport(self, vp: &ViewportResolveCtx) -> StyleRef<'a> {
        if self.inner.predicate_flags().is_pure_base()
            && !self.inner.has_theme_tokens()
            && vp.direction.is_ltr()
        {
            return self;
        }
        StyleRef::owned(self.inner.resolve_viewport(vp))
    }

    #[inline]
    pub fn with(self, other: impl Into<StyleSpec>) -> StyleSpec {
        self.inner.with(other)
    }

    #[inline]
    pub fn with_override(self, other: impl Into<StyleSpec>) -> StyleSpec {
        self.inner.with_override(other)
    }

    #[inline]
    pub fn concat_tw_cascade(self, other: impl Into<StyleSpec>) -> StyleSpec {
        self.inner.concat_tw_cascade(other)
    }

    #[inline]
    pub fn mix<'b>(self, other: impl Into<StyleRef<'b>>) -> StyleSpec {
        self.inner.with(other.into().into_owned())
    }

    #[inline]
    pub fn merge<'b>(self, other: impl Into<StyleRef<'b>>) -> StyleSpec {
        self.inner.with(other.into().into_owned())
    }
}

impl Default for StyleRef<'static> {
    #[inline]
    fn default() -> Self {
        Self::static_spec(&StaticStyleSpec::EMPTY)
    }
}

impl<'a> Deref for StyleRef<'a> {
    type Target = StyleSpec;

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<'a> From<TwStyle> for StyleRef<'a> {
    #[inline]
    fn from(tw: TwStyle) -> Self {
        Self::static_spec(tw.0)
    }
}

impl<'a> From<&TwStyle> for StyleRef<'a> {
    #[inline]
    fn from(tw: &TwStyle) -> Self {
        Self::static_spec(tw.0)
    }
}

impl<'a> From<StyleSpec> for StyleRef<'a> {
    #[inline]
    fn from(spec: StyleSpec) -> Self {
        Self::owned(spec)
    }
}

impl<'a> From<&'a StyleSpec> for StyleRef<'a> {
    #[inline]
    fn from(spec: &'a StyleSpec) -> Self {
        Self::borrowed(spec)
    }
}

impl<'a> From<StyleRef<'a>> for StyleSpec {
    #[inline]
    fn from(sr: StyleRef<'a>) -> Self {
        sr.inner
    }
}

impl<'a> From<&StyleRef<'a>> for StyleSpec {
    #[inline]
    fn from(sr: &StyleRef<'a>) -> Self {
        sr.inner.clone()
    }
}

impl<'a, 'b> PartialEq<StyleRef<'b>> for StyleRef<'a> {
    #[inline]
    fn eq(&self, other: &StyleRef<'b>) -> bool {
        self.inner == other.inner
    }
}

impl<'a> PartialEq<StyleSpec> for StyleRef<'a> {
    #[inline]
    fn eq(&self, other: &StyleSpec) -> bool {
        self.inner == *other
    }
}

impl<'a> PartialEq<TwStyle> for StyleRef<'a> {
    #[inline]
    fn eq(&self, other: &TwStyle) -> bool {
        self.inner == other.as_style_spec()
    }
}

impl PartialEq<StyleSpec> for TwStyle {
    #[inline]
    fn eq(&self, other: &StyleSpec) -> bool {
        self.as_style_spec() == *other
    }
}

impl PartialEq<TwStyle> for StyleSpec {
    #[inline]
    fn eq(&self, other: &TwStyle) -> bool {
        *self == other.as_style_spec()
    }
}

impl From<&TwStyle> for StyleSpec {
    #[inline]
    fn from(tw: &TwStyle) -> Self {
        StyleSpec::Static(tw.0)
    }
}

/// Evaluation context for [`evaluate`], [`evaluate_ref`], and [`evaluate_pseudo`].
#[derive(Debug, Clone)]
pub struct EvalCtx<'a> {
    pub viewport_width: Option<f32>,
    pub viewport_height: Option<f32>,
    pub is_dark: Option<bool>,
    pub direction: IssDirection,
    pub active_states: VariantKey,
    pub selector_ctx: Option<&'a SelectorEvalContext>,
    pub themes: &'a [&'a IssTheme],
    pub tokens: Option<&'a Arc<TokenTable>>,
    pub pseudo: Option<PseudoElement>,
    pub desc_rules: &'a [Rule<OwnedStorage>],
    pub direct_rules: &'a [Rule<OwnedStorage>],
    pub drop_resolved_decls: bool,
    pub reduced_motion: Option<bool>,
    pub contrast: Option<IssContrast>,
    pub forced_colors: Option<bool>,
}

impl<'a> Default for EvalCtx<'a> {
    fn default() -> Self {
        Self {
            viewport_width: None,
            viewport_height: None,
            is_dark: None,
            direction: IssDirection::Ltr,
            active_states: VariantKey::BASE,
            selector_ctx: None,
            themes: &[],
            tokens: None,
            pseudo: None,
            desc_rules: &[],
            direct_rules: &[],
            drop_resolved_decls: false,
            reduced_motion: None,
            contrast: None,
            forced_colors: None,
        }
    }
}

impl<'a> EvalCtx<'a> {
    pub fn from_viewport(vp: &ViewportResolveCtx) -> Self {
        Self {
            viewport_width: (vp.width > 0.0).then_some(vp.width),
            viewport_height: (vp.height > 0.0).then_some(vp.height),
            is_dark: if vp.theme_mode == crate::IssThemeMode::System {
                Some(vp.is_dark)
            } else {
                None
            },
            direction: vp.direction,
            reduced_motion: Some(vp.reduced_motion),
            contrast: Some(vp.contrast),
            forced_colors: Some(vp.forced_colors),
            ..Self::default()
        }
    }

    pub fn from_themes(themes: &'a [&'a IssTheme]) -> Self {
        Self {
            themes,
            ..Self::default()
        }
    }

    pub fn from_token_table(tokens: &'a Arc<TokenTable>) -> Self {
        Self {
            tokens: Some(tokens),
            ..Self::default()
        }
    }

    pub fn from_selector_ctx(ctx: &'a SelectorEvalContext) -> Self {
        Self {
            viewport_width: ctx.viewport_width,
            viewport_height: ctx.viewport_height,
            is_dark: ctx.is_dark,
            direction: ctx.direction,
            active_states: ctx.self_states.to_variant_key(),
            selector_ctx: Some(ctx),
            themes: &[],
            tokens: None,
            pseudo: None,
            desc_rules: &[],
            direct_rules: &[],
            drop_resolved_decls: false,
            reduced_motion: Some(ctx.reduced_motion),
            contrast: Some(ctx.contrast),
            forced_colors: Some(ctx.forced_colors),
        }
    }

    #[inline]
    pub fn with_pseudo(mut self, pseudo: PseudoElement) -> Self {
        self.pseudo = Some(pseudo);
        self
    }

    #[inline]
    pub fn with_themes(mut self, themes: &'a [&'a IssTheme]) -> Self {
        self.themes = themes;
        self
    }

    #[inline]
    pub fn with_token_table(mut self, tokens: &'a Arc<TokenTable>) -> Self {
        self.tokens = Some(tokens);
        self
    }

    #[inline]
    pub fn with_inherited(
        mut self,
        desc_rules: &'a [Rule<OwnedStorage>],
        direct_rules: &'a [Rule<OwnedStorage>],
    ) -> Self {
        self.desc_rules = desc_rules;
        self.direct_rules = direct_rules;
        self
    }

    #[inline]
    pub fn with_drop_resolved_decls(mut self, drop: bool) -> Self {
        self.drop_resolved_decls = drop;
        self
    }
}

impl EvalEnv {
    /// Constructs an [`EvalEnv`] from a [`SelectorEvalContext`].
    pub fn from_selector_ctx(ctx: &SelectorEvalContext) -> Self {
        Self {
            viewport_w_px: ctx.viewport_width.unwrap_or(1280.0),
            viewport_h_px: ctx.viewport_height.unwrap_or(720.0),
            container_w_px: ctx.container_width.unwrap_or(ctx.viewport_width.unwrap_or(1280.0)),
            container_h_px: ctx.container_height.unwrap_or(ctx.viewport_height.unwrap_or(720.0)),
            container_vertical: ctx.container_vertical,
            root_font_size_px: 16.0,
            dark: ctx.is_dark.unwrap_or(false) || ctx.self_states.contains(NodeStateFlags::DARK),
            reduced_motion: ctx.reduced_motion,
            contrast_more: ctx.contrast == IssContrast::More,
            contrast_less: ctx.contrast == IssContrast::Less,
            forced_colors: ctx.forced_colors,
            states: ctx.self_states,
        }
    }

    /// Constructs an [`EvalEnv`] from a [`ViewportResolveCtx`].
    pub fn from_viewport(vp: &ViewportResolveCtx) -> Self {
        Self {
            viewport_w_px: if vp.width > 0.0 { vp.width } else { 1280.0 },
            viewport_h_px: if vp.height > 0.0 { vp.height } else { 720.0 },
            container_w_px: if vp.width > 0.0 { vp.width } else { 1280.0 },
            container_h_px: if vp.height > 0.0 { vp.height } else { 720.0 },
            container_vertical: false,
            root_font_size_px: 16.0,
            dark: vp.is_dark,
            reduced_motion: vp.reduced_motion,
            contrast_more: vp.contrast == IssContrast::More,
            contrast_less: vp.contrast == IssContrast::Less,
            forced_colors: vp.forced_colors,
            states: NodeStateFlags::NONE,
        }
    }
}

/// Converts a legacy [`VariantKey`] bitmask into a canonical [`Predicate<OwnedStorage>`].
pub fn predicate_from_variant_key(key: VariantKey) -> Predicate<OwnedStorage> {
    let mut pred = Predicate::base();
    if let Some(min_px) = key.min_width_px() {
        pred = pred.with_vp_min_px(min_px);
    }
    if key.contains(VariantKey::DARK) {
        pred = pred.with_dark();
    }
    if key.contains(VariantKey::HOVER) {
        pred = pred.with_state(NodeStateFlags::HOVER);
    }
    if key.contains(VariantKey::FOCUS) {
        pred = pred.with_state(NodeStateFlags::FOCUS);
    }
    if key.contains(VariantKey::FOCUS_VISIBLE) {
        pred = pred.with_state(NodeStateFlags::FOCUS_VISIBLE);
    }
    if key.contains(VariantKey::ACTIVE) {
        pred = pred.with_state(NodeStateFlags::ACTIVE);
    }
    if key.contains(VariantKey::DISABLED) {
        pred = pred.with_state(NodeStateFlags::DISABLED);
    }
    pred
}

/// Converts a [`VariantKey`] into [`NodeStateFlags`] for interactive state evaluation.
pub fn variant_key_to_node_states(key: VariantKey) -> NodeStateFlags {
    let mut f = NodeStateFlags::NONE;
    if key.contains(VariantKey::HOVER) {
        f = f.union(NodeStateFlags::HOVER);
    }
    if key.contains(VariantKey::ACTIVE) {
        f = f.union(NodeStateFlags::ACTIVE);
    }
    if key.contains(VariantKey::FOCUS) {
        f = f.union(NodeStateFlags::FOCUS);
    }
    if key.contains(VariantKey::FOCUS_VISIBLE) {
        f = f.union(NodeStateFlags::FOCUS_VISIBLE);
    }
    if key.contains(VariantKey::DISABLED) {
        f = f.union(NodeStateFlags::DISABLED);
    }
    f
}

fn build_token_table_from_themes(themes: &[&IssTheme], vp_w: f32, vp_h: f32) -> Arc<TokenTable> {
    if themes.is_empty() {
        return TokenTable::empty();
    }
    let mut combined = themes[0].to_token_table_with_viewport(vp_w, vp_h);
    for theme in &themes[1..] {
        let next = theme.to_token_table_with_viewport(vp_w, vp_h);
        let pairs: Vec<(TokenId, TokenValue)> = next.flatten_to_vec();
        if !pairs.is_empty() {
            combined = TokenTable::extend(&combined, &pairs);
        }
    }
    combined
}

/// Resolves token expressions inside a single `PropValue<OwnedStorage>` against `tokens` and
/// the live `(font_px, lh_px, vp_w, vp_h, cq_w, cq_h)` dimensions.
#[allow(clippy::too_many_arguments)]
fn fold_prop_tokens(
    val: PropValue<OwnedStorage>,
    tokens: &TokenTable,
    themes: &[&IssTheme],
    current_color: IssColor,
    font_px: f32,
    lh_px: f32,
    vp_w: f32,
    vp_h: f32,
    cq_w: f32,
    cq_h: f32,
    cq_vertical: bool,
    fold_tokens: bool,
    has_explicit_vp: bool,
) -> PropValue<OwnedStorage> {
    let fold_len = |expr: LengthExpr<OwnedStorage>| -> LengthExpr<OwnedStorage> {
        let has_tok = match &expr {
            LengthExpr::Token { .. } => true,
            LengthExpr::Calc(ops) => ops.iter().any(|op| matches!(op, crate::values::CalcOp::Token(_))),
            _ => false,
        };
        let has_vp = matches!(expr, LengthExpr::Viewport(_, _))
            || matches!(&expr, LengthExpr::Calc(ops) if ops.iter().any(|op| matches!(op, crate::values::CalcOp::Viewport(_, _))));
        if has_tok && !fold_tokens {
            return expr;
        }
        if !has_tok && !(has_explicit_vp && has_vp) {
            return expr;
        }
        // Preserve live container / em / lh units inside `calc()` when no token is present.
        if !has_tok
            && matches!(&expr, LengthExpr::Calc(ops) if ops.iter().any(|op| matches!(
                op,
                crate::values::CalcOp::Container(_, _)
                    | crate::values::CalcOp::Em(_)
                    | crate::values::CalcOp::Lh(_)
            )))
        {
            return expr;
        }
        let r = expr.resolve_with_container_axes(
            16.0,
            font_px,
            lh_px,
            vp_w,
            vp_h,
            cq_w,
            cq_h,
            cq_vertical,
            |id| {
                tokens
                    .get_length(id)
                    .or_else(|| tokens.get_number(id).map(ResolvedLength::Px))
            },
        );
        r.to_length_expr()
    };
    let fold_size = |expr: SizeExpr<OwnedStorage>| -> SizeExpr<OwnedStorage> {
        match expr {
            SizeExpr::Length(l) => SizeExpr::Length(fold_len(l)),
            other => other,
        }
    };
    let fold_offset = |expr: OffsetExpr<OwnedStorage>| -> OffsetExpr<OwnedStorage> {
        match expr {
            OffsetExpr::Length(l) => OffsetExpr::Length(fold_len(l)),
            OffsetExpr::Auto => OffsetExpr::Auto,
        }
    };
    let fold_col = |expr: ColorExpr<OwnedStorage>| -> ColorExpr<OwnedStorage> {
        if !fold_tokens {
            return expr;
        }
        match &expr {
            ColorExpr::Token { .. } | ColorExpr::TokenChain { .. } => expr
                .resolve_with_tokens(current_color, current_color, |id| tokens.get_color(id))
                .map_or(expr, ColorExpr::Solid),
            _ => expr,
        }
    };
    let fold_stop = |mut st: crate::values::GradientStopSpec<OwnedStorage>| {
        st.color = fold_col(st.color);
        st.position = st.position.map(fold_len);
        st.position_end = st.position_end.map(fold_len);
        st
    };
    let fold_filter_decl = |decl: crate::values::FilterDecl<OwnedStorage>| match decl {
        crate::values::FilterDecl::Slots { slots, resets_prior } => {
            let mut s = (*slots).clone();
            s.blur = s.blur.map(fold_len);
            s.drop_shadow_color = s.drop_shadow_color.map(fold_col);
            crate::values::FilterDecl::Slots {
                slots: Arc::new(s),
                resets_prior,
            }
        }
        other => other,
    };

    match val {
        PropValue::PaddingTop(v) => PropValue::PaddingTop(fold_len(v)),
        PropValue::PaddingRight(v) => PropValue::PaddingRight(fold_len(v)),
        PropValue::PaddingBottom(v) => PropValue::PaddingBottom(fold_len(v)),
        PropValue::PaddingLeft(v) => PropValue::PaddingLeft(fold_len(v)),
        PropValue::MarginTop(v) => PropValue::MarginTop(fold_offset(v)),
        PropValue::MarginRight(v) => PropValue::MarginRight(fold_offset(v)),
        PropValue::MarginBottom(v) => PropValue::MarginBottom(fold_offset(v)),
        PropValue::MarginLeft(v) => PropValue::MarginLeft(fold_offset(v)),
        PropValue::SpaceX(v) => PropValue::SpaceX(fold_len(v)),
        PropValue::SpaceY(v) => PropValue::SpaceY(fold_len(v)),
        PropValue::Width(v) => PropValue::Width(fold_size(v)),
        PropValue::Height(v) => PropValue::Height(fold_size(v)),
        PropValue::MinWidth(v) => PropValue::MinWidth(fold_size(v)),
        PropValue::MaxWidth(v) => PropValue::MaxWidth(fold_size(v)),
        PropValue::MinHeight(v) => PropValue::MinHeight(fold_size(v)),
        PropValue::MaxHeight(v) => PropValue::MaxHeight(fold_size(v)),
        PropValue::InsetTop(v) => PropValue::InsetTop(fold_offset(v)),
        PropValue::InsetRight(v) => PropValue::InsetRight(fold_offset(v)),
        PropValue::InsetBottom(v) => PropValue::InsetBottom(fold_offset(v)),
        PropValue::InsetLeft(v) => PropValue::InsetLeft(fold_offset(v)),
        PropValue::GapX(v) => PropValue::GapX(fold_len(v)),
        PropValue::GapY(v) => PropValue::GapY(fold_len(v)),
        PropValue::FlexBasis(v) => PropValue::FlexBasis(fold_size(v)),
        PropValue::BackgroundColor(v) => PropValue::BackgroundColor(fold_col(v)),
        PropValue::BackgroundImage(mut decl) => {
            decl.source = match decl.source {
                crate::values::BgImageSource::Explicit(layers) => {
                    let mut expanded = Vec::with_capacity(layers.len());
                    for layer in layers.iter() {
                        if let crate::values::PaintImageSpec::Image(
                            crate::values::ImageSource::LocalFile { path, .. },
                        ) = &layer.source
                            && let Some(var_name) = path
                                .strip_prefix("var(")
                                .and_then(|s| s.strip_suffix(')'))
                            {
                                let mut found = false;
                                for theme in themes.iter().rev() {
                                    if let Some(crate::theme::ThemeValue::Raw(raw)) =
                                        theme.get(var_name)
                                        && let Some(crate::values::BgImageDecl {
                                            source: crate::values::BgImageSource::Explicit(rep),
                                            ..
                                        }) = crate::parser::spec_ast::parse_bg_image_decl_str(raw)
                                        {
                                            expanded.extend(rep.iter().cloned());
                                            found = true;
                                            break;
                                        }
                                }
                                if found {
                                    continue;
                                }
                            }
                        expanded.push(layer.clone());
                    }
                    crate::values::BgImageSource::Explicit(Arc::from(expanded))
                }
                crate::values::BgImageSource::Slots {
                    slots,
                    resets_prior,
                } => {
                    let mut s = (*slots).clone();
                    s.from = s.from.map(fold_stop);
                    s.from_pos = s.from_pos.map(fold_len);
                    s.via = match s.via {
                        crate::values::ViaSlot::Set(st) => {
                            crate::values::ViaSlot::Set(fold_stop(st))
                        }
                        other => other,
                    };
                    s.via_pos = s.via_pos.map(fold_len);
                    s.to = s.to.map(fold_stop);
                    s.to_pos = s.to_pos.map(fold_len);
                    crate::values::BgImageSource::Slots {
                        slots: Arc::new(s),
                        resets_prior,
                    }
                }
                other => other,
            };
            PropValue::BackgroundImage(decl)
        }
        PropValue::Color(v) => PropValue::Color(fold_col(v)),
        PropValue::BorderTopColor(v) => PropValue::BorderTopColor(fold_col(v)),
        PropValue::BorderRightColor(v) => PropValue::BorderRightColor(fold_col(v)),
        PropValue::BorderBottomColor(v) => PropValue::BorderBottomColor(fold_col(v)),
        PropValue::BorderLeftColor(v) => PropValue::BorderLeftColor(fold_col(v)),
        PropValue::BorderTopWidth(v) => PropValue::BorderTopWidth(fold_len(v)),
        PropValue::BorderRightWidth(v) => PropValue::BorderRightWidth(fold_len(v)),
        PropValue::BorderBottomWidth(v) => PropValue::BorderBottomWidth(fold_len(v)),
        PropValue::BorderLeftWidth(v) => PropValue::BorderLeftWidth(fold_len(v)),
        PropValue::BorderTopLeftRadius(v) => PropValue::BorderTopLeftRadius(
            crate::values::CornerRadiusExpr {
                x: fold_len(v.x),
                y: v.y.map(|ly| Arc::new(fold_len((*ly).clone()))),
            },
        ),
        PropValue::BorderTopRightRadius(v) => PropValue::BorderTopRightRadius(
            crate::values::CornerRadiusExpr {
                x: fold_len(v.x),
                y: v.y.map(|ly| Arc::new(fold_len((*ly).clone()))),
            },
        ),
        PropValue::BorderBottomRightRadius(v) => PropValue::BorderBottomRightRadius(
            crate::values::CornerRadiusExpr {
                x: fold_len(v.x),
                y: v.y.map(|ly| Arc::new(fold_len((*ly).clone()))),
            },
        ),
        PropValue::BorderBottomLeftRadius(v) => PropValue::BorderBottomLeftRadius(
            crate::values::CornerRadiusExpr {
                x: fold_len(v.x),
                y: v.y.map(|ly| Arc::new(fold_len((*ly).clone()))),
            },
        ),
        PropValue::OutlineWidth(v) => PropValue::OutlineWidth(fold_len(v)),
        PropValue::OutlineOffset(v) => PropValue::OutlineOffset(fold_len(v)),
        PropValue::OutlineColor(c) => PropValue::OutlineColor(fold_col(c)),
        PropValue::ColumnRuleWidth(v) => PropValue::ColumnRuleWidth(fold_len(v)),
        PropValue::ColumnRuleColor(c) => PropValue::ColumnRuleColor(fold_col(c)),
        PropValue::DivideColor(c) => PropValue::DivideColor(fold_col(c)),
        PropValue::FontSize(v) => PropValue::FontSize(fold_len(v)),
        PropValue::FontFamily(crate::values::FontFamilyStackSpec(entries)) => {
            let mut out = Vec::with_capacity(entries.len());
            for entry in entries.iter() {
                match entry {
                    crate::values::FontFamilyEntrySpec::Named(name) if name.starts_with("--") => {
                        if let Some(TokenValue::FontStack(stack)) =
                            tokens.get(TokenId::from_name(name))
                        {
                            for fe in stack.iter() {
                                match fe {
                                    crate::values::FontFamilyEntry::Sans => {
                                        out.push(crate::values::FontFamilyEntrySpec::Sans);
                                    }
                                    crate::values::FontFamilyEntry::Serif => {
                                        out.push(crate::values::FontFamilyEntrySpec::Serif);
                                    }
                                    crate::values::FontFamilyEntry::Mono => {
                                        out.push(crate::values::FontFamilyEntrySpec::Mono);
                                    }
                                    crate::values::FontFamilyEntry::Named(n) => {
                                        let lower = n.as_str().trim().to_ascii_lowercase();
                                        match lower.as_str() {
                                            "sans-serif" | "ui-sans-serif" => {
                                                out.push(crate::values::FontFamilyEntrySpec::Sans);
                                            }
                                            "serif" | "ui-serif" => {
                                                out.push(crate::values::FontFamilyEntrySpec::Serif);
                                            }
                                            "monospace" | "ui-monospace" => {
                                                out.push(crate::values::FontFamilyEntrySpec::Mono);
                                            }
                                            _ => {
                                                out.push(crate::values::FontFamilyEntrySpec::Named(
                                                    Arc::from(n.as_str()),
                                                ));
                                            }
                                        }
                                    }
                                }
                            }
                        } else {
                            out.push(entry.clone());
                        }
                    }
                    other => out.push(other.clone()),
                }
            }
            PropValue::FontFamily(crate::values::FontFamilyStackSpec(Arc::from(out)))
        }
        PropValue::LineHeight(LineHeightExpr::Length(l)) => match &l {
            LengthExpr::Token { token, .. } => {
                if let Some(n) = tokens.get_number(token.id) {
                    PropValue::LineHeight(LineHeightExpr::Relative(n))
                } else {
                    PropValue::LineHeight(LineHeightExpr::Length(fold_len(l)))
                }
            }
            _ => PropValue::LineHeight(LineHeightExpr::Length(fold_len(l))),
        },
        PropValue::LetterSpacing(crate::values::LetterSpacingExpr::Length(l)) => {
            if let LengthExpr::Token { ref token, .. } = l {
                let name = token.name.as_ref();
                for theme in themes.iter().rev() {
                    if let Some(crate::theme::ThemeValue::Raw(raw)) = theme.get(name) {
                        let t = raw.trim();
                        if let Some(em_s) = t.strip_suffix("em")
                            && !em_s.ends_with('r')
                                && let Ok(v) = em_s.trim().parse::<f32>()
                                    && v.is_finite() {
                                        return PropValue::LetterSpacing(
                                            crate::values::LetterSpacingExpr::Length(
                                                LengthExpr::Em(v),
                                            ),
                                        );
                                    }
                    }
                }
            }
            PropValue::LetterSpacing(crate::values::LetterSpacingExpr::Length(fold_len(l)))
        }
        PropValue::TextDecorationColor(c) => PropValue::TextDecorationColor(fold_col(c)),
        PropValue::AccentColor(ColorOrAuto::Color(c)) => {
            PropValue::AccentColor(ColorOrAuto::Color(fold_col(c)))
        }
        PropValue::CaretColor(ColorOrAuto::Color(c)) => {
            PropValue::CaretColor(ColorOrAuto::Color(fold_col(c)))
        }
        PropValue::SvgFill(crate::values::SvgPaintSpec::Color(c)) => {
            PropValue::SvgFill(crate::values::SvgPaintSpec::Color(fold_col(c)))
        }
        PropValue::SvgStroke(crate::values::SvgPaintSpec::Color(c)) => {
            PropValue::SvgStroke(crate::values::SvgPaintSpec::Color(fold_col(c)))
        }
        PropValue::ScrollbarColor(spec) => match &*spec {
            crate::values::ScrollbarColorsSpec::Custom {
                thumb,
                track,
                resets_prior,
            } => PropValue::ScrollbarColor(RefSpec::new(
                crate::values::ScrollbarColorsSpec::Custom {
                    thumb: thumb.clone().map(fold_col),
                    track: track.clone().map(fold_col),
                    resets_prior: *resets_prior,
                },
            )),
            crate::values::ScrollbarColorsSpec::Auto => PropValue::ScrollbarColor(spec),
        },
        PropValue::TransitionDuration(d) => match d {
            crate::values::DurationExpr::Token { .. } if fold_tokens => {
                PropValue::TransitionDuration(crate::values::DurationExpr::Ms(
                    d.resolve(tokens, 150.0).max(0.0),
                ))
            }
            other => PropValue::TransitionDuration(other),
        },
        PropValue::TransitionDelay(d) => match d {
            crate::values::DurationExpr::Token { .. } if fold_tokens => {
                PropValue::TransitionDelay(crate::values::DurationExpr::Ms(
                    d.resolve(tokens, 0.0),
                ))
            }
            other => PropValue::TransitionDelay(other),
        },
        PropValue::Filter(d) => PropValue::Filter(fold_filter_decl(d)),
        PropValue::BackdropFilter(d) => PropValue::BackdropFilter(fold_filter_decl(d)),
        PropValue::Transform(crate::values::TransformDecl::Slots { slots, resets_prior }) => {
            let mut s = (*slots).clone();
            s.translate_x = s.translate_x.map(fold_len);
            s.translate_y = s.translate_y.map(fold_len);
            s.translate_z = s.translate_z.map(fold_len);
            PropValue::Transform(crate::values::TransformDecl::Slots {
                slots: Arc::new(s),
                resets_prior,
            })
        }
        PropValue::TransformOrigin(orig) => {
            let [x, y, z] = (*orig).clone();
            if let LengthExpr::Token { ref token, .. } = x {
                let name = token.name.as_ref();
                for theme in themes.iter().rev() {
                    if let Some(crate::theme::ThemeValue::Raw(raw)) = theme.get(name) {
                        let toks: Vec<&str> = raw.split_whitespace().collect();
                        let mut ox: Option<LengthExpr<OwnedStorage>> = None;
                        let mut oy: Option<LengthExpr<OwnedStorage>> = None;
                        for t in toks {
                            match t {
                                "left" => ox = Some(LengthExpr::Percent(0.0)),
                                "right" => ox = Some(LengthExpr::Percent(100.0)),
                                "top" => oy = Some(LengthExpr::Percent(0.0)),
                                "bottom" => oy = Some(LengthExpr::Percent(100.0)),
                                "center" => {
                                    if ox.is_none() {
                                        ox = Some(LengthExpr::Percent(50.0));
                                    } else if oy.is_none() {
                                        oy = Some(LengthExpr::Percent(50.0));
                                    }
                                }
                                other => {
                                    if let Some(l) =
                                        crate::parser::spec_ast::parse_css_length_expr(other)
                                    {
                                        if ox.is_none() {
                                            ox = Some(l);
                                        } else if oy.is_none() {
                                            oy = Some(l);
                                        }
                                    }
                                }
                            }
                        }
                        if ox.is_some() || oy.is_some() {
                            return PropValue::TransformOrigin(RefSpec::new([
                                ox.unwrap_or(LengthExpr::Percent(50.0)),
                                oy.unwrap_or(LengthExpr::Percent(50.0)),
                                LengthExpr::Px(0.0),
                            ]));
                        }
                    }
                }
            }
            PropValue::TransformOrigin(RefSpec::new([fold_len(x), fold_len(y), fold_len(z)]))
        }
        PropValue::GridTemplateColumns(crate::values::GridTemplateSpec::Tracks(tracks)) => {
            let folded: Vec<crate::values::GridTrackSpec<OwnedStorage>> = tracks
                .iter()
                .map(|t| match t {
                    crate::values::GridTrackSpec::Length(l) => {
                        crate::values::GridTrackSpec::Length(fold_len(l.clone()))
                    }
                    crate::values::GridTrackSpec::MinMax { min, max } => {
                        let fb = |b: &crate::values::GridTrackBoundSpec<OwnedStorage>| match b {
                            crate::values::GridTrackBoundSpec::Length(l) => {
                                crate::values::GridTrackBoundSpec::Length(fold_len(l.clone()))
                            }
                            other => other.clone(),
                        };
                        crate::values::GridTrackSpec::MinMax {
                            min: fb(min),
                            max: fb(max),
                        }
                    }
                    other => other.clone(),
                })
                .collect();
            PropValue::GridTemplateColumns(crate::values::GridTemplateSpec::Tracks(Arc::from(
                folded,
            )))
        }
        PropValue::GridTemplateColumns(crate::values::GridTemplateSpec::AutoRepeat {
            kind,
            tracks,
        }) => {
            let folded: Vec<crate::values::GridTrackSpec<OwnedStorage>> = tracks
                .iter()
                .map(|t| match t {
                    crate::values::GridTrackSpec::Length(l) => {
                        crate::values::GridTrackSpec::Length(fold_len(l.clone()))
                    }
                    crate::values::GridTrackSpec::MinMax { min, max } => {
                        let fb = |b: &crate::values::GridTrackBoundSpec<OwnedStorage>| match b {
                            crate::values::GridTrackBoundSpec::Length(l) => {
                                crate::values::GridTrackBoundSpec::Length(fold_len(l.clone()))
                            }
                            other => other.clone(),
                        };
                        crate::values::GridTrackSpec::MinMax {
                            min: fb(min),
                            max: fb(max),
                        }
                    }
                    other => other.clone(),
                })
                .collect();
            PropValue::GridTemplateColumns(crate::values::GridTemplateSpec::AutoRepeat {
                kind,
                tracks: Arc::from(folded),
            })
        }
        PropValue::GridTemplateRows(crate::values::GridTemplateSpec::Tracks(tracks)) => {
            let folded: Vec<crate::values::GridTrackSpec<OwnedStorage>> = tracks
                .iter()
                .map(|t| match t {
                    crate::values::GridTrackSpec::Length(l) => {
                        crate::values::GridTrackSpec::Length(fold_len(l.clone()))
                    }
                    crate::values::GridTrackSpec::MinMax { min, max } => {
                        let fb = |b: &crate::values::GridTrackBoundSpec<OwnedStorage>| match b {
                            crate::values::GridTrackBoundSpec::Length(l) => {
                                crate::values::GridTrackBoundSpec::Length(fold_len(l.clone()))
                            }
                            other => other.clone(),
                        };
                        crate::values::GridTrackSpec::MinMax {
                            min: fb(min),
                            max: fb(max),
                        }
                    }
                    other => other.clone(),
                })
                .collect();
            PropValue::GridTemplateRows(crate::values::GridTemplateSpec::Tracks(Arc::from(folded)))
        }
        PropValue::GridTemplateRows(crate::values::GridTemplateSpec::AutoRepeat {
            kind,
            tracks,
        }) => {
            let folded: Vec<crate::values::GridTrackSpec<OwnedStorage>> = tracks
                .iter()
                .map(|t| match t {
                    crate::values::GridTrackSpec::Length(l) => {
                        crate::values::GridTrackSpec::Length(fold_len(l.clone()))
                    }
                    crate::values::GridTrackSpec::MinMax { min, max } => {
                        let fb = |b: &crate::values::GridTrackBoundSpec<OwnedStorage>| match b {
                            crate::values::GridTrackBoundSpec::Length(l) => {
                                crate::values::GridTrackBoundSpec::Length(fold_len(l.clone()))
                            }
                            other => other.clone(),
                        };
                        crate::values::GridTrackSpec::MinMax {
                            min: fb(min),
                            max: fb(max),
                        }
                    }
                    other => other.clone(),
                })
                .collect();
            PropValue::GridTemplateRows(crate::values::GridTemplateSpec::AutoRepeat {
                kind,
                tracks: Arc::from(folded),
            })
        }
        PropValue::Ring(ring) => {
            let RingDecl {
                width,
                color,
                inset,
                inset_width,
                inset_color,
            } = (*ring).clone();
            PropValue::Ring(RefSpec::new(RingDecl {
                width: width.map(fold_len),
                color: color.map(fold_col),
                inset,
                inset_width: inset_width.map(fold_len),
                inset_color: inset_color.map(fold_col),
            }))
        }
        PropValue::BoxShadow(BoxShadowDecl::Slots { slots, resets_prior }) => {
            let mut s = (*slots).clone();
            s.outer_color = s.outer_color.map(fold_col);
            s.inset_color = s.inset_color.map(fold_col);
            PropValue::BoxShadow(BoxShadowDecl::Slots {
                slots: Arc::new(s),
                resets_prior,
            })
        }
        PropValue::BoxShadow(BoxShadowDecl::Explicit(items)) => {
            let folded: Vec<crate::values::BoxShadowItemSpec<OwnedStorage>> = items
                .iter()
                .map(|it| crate::values::BoxShadowItemSpec {
                    inset: it.inset,
                    offset_x: fold_len(it.offset_x.clone()),
                    offset_y: fold_len(it.offset_y.clone()),
                    blur: fold_len(it.blur.clone()),
                    spread: fold_len(it.spread.clone()),
                    color: fold_col(it.color.clone()),
                })
                .collect();
            PropValue::BoxShadow(BoxShadowDecl::Explicit(Arc::from(folded)))
        }
        PropValue::TextShadow(BoxShadowDecl::Slots { slots, resets_prior }) => {
            let mut s = (*slots).clone();
            s.outer_color = s.outer_color.map(fold_col);
            PropValue::TextShadow(BoxShadowDecl::Slots {
                slots: Arc::new(s),
                resets_prior,
            })
        }
        PropValue::TextShadow(BoxShadowDecl::Explicit(items)) => {
            let folded: Vec<crate::values::BoxShadowItemSpec<OwnedStorage>> = items
                .iter()
                .map(|it| crate::values::BoxShadowItemSpec {
                    inset: it.inset,
                    offset_x: fold_len(it.offset_x.clone()),
                    offset_y: fold_len(it.offset_y.clone()),
                    blur: fold_len(it.blur.clone()),
                    spread: fold_len(it.spread.clone()),
                    color: fold_col(it.color.clone()),
                })
                .collect();
            PropValue::TextShadow(BoxShadowDecl::Explicit(Arc::from(folded)))
        }
        PropValue::OverflowClipMargin(v) => PropValue::OverflowClipMargin(fold_len(v)),
        PropValue::BorderSpacingX(v) => PropValue::BorderSpacingX(fold_len(v)),
        PropValue::BorderSpacingY(v) => PropValue::BorderSpacingY(fold_len(v)),
        PropValue::TextIndent(v) => PropValue::TextIndent(fold_len(v)),
        PropValue::WordSpacing(v) => PropValue::WordSpacing(fold_len(v)),
        PropValue::Perspective(Some(v)) => PropValue::Perspective(Some(fold_len(v))),
        PropValue::SvgStrokeWidth(Some(v)) => PropValue::SvgStrokeWidth(Some(fold_len(v))),
        PropValue::DivideX(Some(v)) => PropValue::DivideX(Some(fold_len(v))),
        PropValue::DivideY(Some(v)) => PropValue::DivideY(Some(fold_len(v))),
        PropValue::ScrollMarginTop(v) => PropValue::ScrollMarginTop(fold_len(v)),
        PropValue::ScrollMarginRight(v) => PropValue::ScrollMarginRight(fold_len(v)),
        PropValue::ScrollMarginBottom(v) => PropValue::ScrollMarginBottom(fold_len(v)),
        PropValue::ScrollMarginLeft(v) => PropValue::ScrollMarginLeft(fold_len(v)),
        PropValue::ScrollPaddingTop(v) => PropValue::ScrollPaddingTop(fold_len(v)),
        PropValue::ScrollPaddingRight(v) => PropValue::ScrollPaddingRight(fold_len(v)),
        PropValue::ScrollPaddingBottom(v) => PropValue::ScrollPaddingBottom(fold_len(v)),
        PropValue::ScrollPaddingLeft(v) => PropValue::ScrollPaddingLeft(fold_len(v)),
        other => other,
    }
}

enum PartialEval {
    False,
    True,
    Residual(Predicate<OwnedStorage>, DirMask),
}

fn partial_eval_predicate(
    pred: &Predicate<OwnedStorage>,
    dir: DirMask,
    ctx: &EvalCtx<'_>,
    active_dir: IssDirection,
    resolve_dir: bool,
) -> PartialEval {
    if resolve_dir && !dir.matches(active_dir) {
        return PartialEval::False;
    }

    let mut rem = pred.clone();
    let rem_dir = if resolve_dir { DirMask::Both } else { dir };

    // 1. Viewport width axis
    if let Some(w) = ctx.viewport_width {
        if rem.vp_min_q != 0 {
            let min_px = f32::from(rem.vp_min_q) * 0.5;
            if w < min_px {
                return PartialEval::False;
            }
            rem.vp_min_q = 0;
        }
        if rem.vp_max_q != 0 {
            let max_px = f32::from(u16::MAX.saturating_sub(rem.vp_max_q)) * 0.5;
            if w >= max_px {
                return PartialEval::False;
            }
            rem.vp_max_q = 0;
        }
    }

    // 2. Container width axis (when selector_ctx is present)
    if let Some(sc) = ctx.selector_ctx {
        if rem.cq_min_q != 0 {
            let min_px = f32::from(rem.cq_min_q) * 0.5;
            if sc.container_width.is_none_or(|cw| cw < min_px) {
                return PartialEval::False;
            }
            rem.cq_min_q = 0;
        }
        if rem.cq_max_q != 0 {
            let max_px = f32::from(u16::MAX.saturating_sub(rem.cq_max_q)) * 0.5;
            if sc.container_width.is_none_or(|cw| cw >= max_px) {
                return PartialEval::False;
            }
            rem.cq_max_q = 0;
        }
    }

    // 3. Dark mode axis
    rem.media_flags &= !MediaFlags::RESOLVED_VP;
    let dark_opt = ctx.is_dark.or_else(|| ctx.selector_ctx.and_then(|s| s.is_dark));
    if let Some(is_dark) = dark_opt
        && (rem.media_flags & MediaFlags::DARK) != 0 {
            if !is_dark {
                return PartialEval::False;
            }
            rem.media_flags &= !MediaFlags::DARK;
        }

    // 4. Media preference axes
    let rm_opt = ctx.reduced_motion.or_else(|| ctx.selector_ctx.map(|s| s.reduced_motion));
    if let Some(rm) = rm_opt {
        if (rem.media_flags & MediaFlags::MOTION_REDUCE) != 0 {
            if !rm {
                return PartialEval::False;
            }
            rem.media_flags &= !MediaFlags::MOTION_REDUCE;
        }
        if (rem.media_flags & MediaFlags::MOTION_SAFE) != 0 {
            if rm {
                return PartialEval::False;
            }
            rem.media_flags &= !MediaFlags::MOTION_SAFE;
        }
    }
    let contrast_opt = ctx.contrast.or_else(|| ctx.selector_ctx.map(|s| s.contrast));
    if let Some(contrast) = contrast_opt {
        if (rem.media_flags & MediaFlags::CONTRAST_MORE) != 0 {
            if contrast != IssContrast::More {
                return PartialEval::False;
            }
            rem.media_flags &= !MediaFlags::CONTRAST_MORE;
        }
        if (rem.media_flags & MediaFlags::CONTRAST_LESS) != 0 {
            if contrast != IssContrast::Less {
                return PartialEval::False;
            }
            rem.media_flags &= !MediaFlags::CONTRAST_LESS;
        }
    }
    let fc_opt = ctx.forced_colors.or_else(|| ctx.selector_ctx.map(|s| s.forced_colors));
    if let Some(fc) = fc_opt
        && (rem.media_flags & MediaFlags::FORCED_COLORS) != 0 {
            if !fc {
                return PartialEval::False;
            }
            rem.media_flags &= !MediaFlags::FORCED_COLORS;
        }

    // 5. Interactive state_mask axis (evaluated when selector_ctx is present or active_states != BASE)
    if let Some(sc) = ctx.selector_ctx {
        if !rem.state_mask.is_empty() {
            let eff_states = sc
                .self_states
                .union(variant_key_to_node_states(ctx.active_states));
            if !eff_states.contains(rem.state_mask) {
                return PartialEval::False;
            }
            rem.state_mask = NodeStateFlags::NONE;
        }
    } else if ctx.active_states != VariantKey::BASE {
        let active_flags = variant_key_to_node_states(ctx.active_states);
        if !rem.state_mask.is_empty() {
            if !active_flags.contains(rem.state_mask) {
                return PartialEval::False;
            }
            rem.state_mask = NodeStateFlags::NONE;
        }
    }

    // 6. Selector chain atoms
    if !rem.chain.is_empty() {
        let mut kept_atoms: Vec<SelectorAtom<OwnedStorage>> = Vec::new();
        for atom in rem.chain.iter() {
            match atom {
                SelectorAtom::Pseudo(p) => {
                    if ctx.pseudo == Some(*p) {
                        // Consumed by target pseudo match.
                    } else if ctx.pseudo.is_some() {
                        return PartialEval::False;
                    } else {
                        kept_atoms.push(atom.clone());
                    }
                }
                SelectorAtom::DirectChild | SelectorAtom::AllDescendants => {
                    if ctx.pseudo.is_some() {
                        return PartialEval::False;
                    }
                    kept_atoms.push(atom.clone());
                }
                SelectorAtom::SelfState(SimpleState::Dark) => {
                    if let Some(is_dark) = dark_opt {
                        if !is_dark {
                            return PartialEval::False;
                        }
                    } else {
                        kept_atoms.push(atom.clone());
                    }
                }
                SelectorAtom::Media(m) => {
                    let matched = match m {
                        crate::MediaPref::Portrait => match (ctx.viewport_width, ctx.viewport_height)
                        {
                            (Some(w), Some(h)) => Some(h >= w),
                            _ => None,
                        },
                        crate::MediaPref::Landscape => {
                            match (ctx.viewport_width, ctx.viewport_height) {
                                (Some(w), Some(h)) => Some(w > h),
                                _ => None,
                            }
                        }
                        crate::MediaPref::Rtl => {
                            if resolve_dir {
                                Some(active_dir.is_rtl())
                            } else {
                                None
                            }
                        }
                        crate::MediaPref::Ltr => {
                            if resolve_dir {
                                Some(active_dir.is_ltr())
                            } else {
                                None
                            }
                        }
                        _ => ctx.selector_ctx.map(|sc| {
                            sc.matches_predicate(&Predicate::base().with_atom(atom.clone()))
                        }),
                    };
                    match matched {
                        Some(true) => {}
                        Some(false) => return PartialEval::False,
                        None => kept_atoms.push(atom.clone()),
                    }
                }
                _ => {
                    if let Some(sc) = ctx.selector_ctx {
                        let single = Predicate::base().with_atom(atom.clone());
                        if !sc.matches_predicate(&single) {
                            return PartialEval::False;
                        }
                    } else if ctx.pseudo.is_some() {
                        // Evaluating pseudo without selector_ctx cannot match non-media selector atoms!
                        return PartialEval::False;
                    } else {
                        kept_atoms.push(atom.clone());
                    }
                }
            }
        }
        rem.chain = Arc::from(kept_atoms);
    }

    // Recompute summary fields for residual predicate cleanly
    if rem.vp_min_q == 0
        && rem.vp_max_q == 0
        && rem.cq_min_q == 0
        && rem.cq_max_q == 0
        && rem.media_flags == MediaFlags::NONE
        && rem.state_mask.is_empty()
        && rem.chain.is_empty()
    {
        if rem_dir == DirMask::Both {
            PartialEval::True
        } else {
            rem.specificity = 0;
            rem.state_band = 0;
            rem.state_subrank = 0;
            PartialEval::Residual(rem, rem_dir)
        }
    } else {
        // Recompute canonical specificity/state_band/state_subrank from residual state_mask + chain
        let mut rebuilt = Predicate::base();
        rebuilt.vp_min_q = rem.vp_min_q;
        rebuilt.vp_max_q = rem.vp_max_q;
        rebuilt.cq_min_q = rem.cq_min_q;
        rebuilt.cq_max_q = rem.cq_max_q;
        rebuilt.media_flags = rem.media_flags;
        for flag in [
            NodeStateFlags::HOVER,
            NodeStateFlags::FOCUS,
            NodeStateFlags::FOCUS_VISIBLE,
            NodeStateFlags::ACTIVE,
            NodeStateFlags::DISABLED,
        ] {
            if rem.state_mask.contains(flag) {
                rebuilt = rebuilt.with_state(flag);
            }
        }
        for atom in rem.chain.iter() {
            rebuilt = rebuilt.with_atom(atom.clone());
        }
        PartialEval::Residual(rebuilt, rem_dir)
    }
}

fn evaluate_spec_data<S: Storage>(
    data: &StyleSpecData<S>,
    ctx: &EvalCtx<'_>,
) -> StyleSpec {
    let already_rtl = data.predicate_flags.contains(PredicateFlags::RTL_RESOLVED);
    let active_dir = if already_rtl {
        IssDirection::Rtl
    } else {
        ctx.selector_ctx
            .map_or(ctx.direction, |sc| sc.direction)
    };
    let resolve_dir = active_dir.is_rtl()
        || ctx.selector_ctx.is_some()
        || ctx.drop_resolved_decls;

    let default_sc;
    let effective_sc: Option<&SelectorEvalContext> = if let Some(sc) = ctx.selector_ctx {
        if ctx.active_states != VariantKey::BASE {
            let mut merged = sc.clone();
            merged.self_states = merged
                .self_states
                .union(variant_key_to_node_states(ctx.active_states));
            default_sc = merged;
            Some(&default_sc)
        } else {
            Some(sc)
        }
    } else if ctx.viewport_width.is_some()
        || ctx.viewport_height.is_some()
        || ctx.is_dark.is_some()
        || ctx.direction.is_rtl()
        || ctx.active_states != VariantKey::BASE
        || ctx.pseudo.is_some()
        || ctx.reduced_motion.is_some()
        || ctx.contrast.is_some()
        || ctx.forced_colors.is_some()
    {
        let mut sc = SelectorEvalContext::new().with_direction(active_dir);
        if let Some(w) = ctx.viewport_width {
            sc.viewport_width = Some(w);
        }
        if let Some(h) = ctx.viewport_height {
            sc.viewport_height = Some(h);
        }
        if let Some(d) = ctx.is_dark {
            sc.is_dark = Some(d);
        }
        if let Some(rm) = ctx.reduced_motion {
            sc.reduced_motion = rm;
        }
        if let Some(c) = ctx.contrast {
            sc.contrast = c;
        }
        if let Some(fc) = ctx.forced_colors {
            sc.forced_colors = fc;
        }
        if ctx.active_states != VariantKey::BASE {
            sc.self_states = sc
                .self_states
                .union(variant_key_to_node_states(ctx.active_states));
        }
        default_sc = sc;
        Some(&default_sc)
    } else {
        None
    };

    // Build token table from active `TokenTable` + legacy `IssTheme` stack + matching `TokenRule`s.
    let fold_tokens = ctx.tokens.is_some()
        || !ctx.themes.is_empty()
        || !data.tokens.as_ref().is_empty();
    let env = effective_sc.map_or_else(EvalEnv::default, EvalEnv::from_selector_ctx);
    let vp_w = ctx.viewport_width.unwrap_or(env.viewport_w_px);
    let vp_h = ctx.viewport_height.unwrap_or(env.viewport_h_px);
    let base_tokens = match ctx.tokens {
        Some(t) => Arc::clone(t),
        None => build_token_table_from_themes(ctx.themes, vp_w, vp_h),
    };
    let computed_for_tokens = if fold_tokens {
        let parent = InheritedEnv::root(base_tokens.clone());
        Some(compute_data_with_ctx(
            data,
            &parent,
            &env,
            effective_sc,
            ctx.pseudo,
        ))
    } else {
        None
    };
    let tokens: Arc<TokenTable> = computed_for_tokens
        .as_ref()
        .map_or(base_tokens, |c| Arc::clone(&c.tokens));
    let current_color = computed_for_tokens
        .as_ref()
        .map_or(IssColor::BLACK, |c| c.text.env.color);
    let fold_font_px = computed_for_tokens
        .as_ref()
        .map_or(16.0, |c| c.text.env.font_size_px);
    let fold_lh_px = computed_for_tokens
        .as_ref()
        .map_or(24.0, |c| c.text.env.line_height.to_abs_px(c.text.env.font_size_px));
    let cq_w = env.container_w_px;
    let cq_h = env.container_h_px;
    let cq_vertical = env.container_vertical;
    let has_explicit_vp = ctx.viewport_width.is_some() || ctx.viewport_height.is_some();

    type WinningRuleEntry = (
        PropId,
        IntraTier,
        bool,
        u8,
        Predicate<OwnedStorage>,
        PropValue<OwnedStorage>,
    );
    // Collect winning rules per PropId in canonical order, folding composite declarations.
    // Cascade origin: own (0) < `*:` (1) < `**:` (2).
    let mut winners: Vec<WinningRuleEntry> = Vec::new();
    let mut kept_conditional_rules: Vec<Rule<OwnedStorage>> = Vec::new();
    let mut matched_pseudo = false;

    let mut apply_rule = |rule: Rule<OwnedStorage>, origin: u8, keep_unmatched: bool| {
        let chain = rule.predicate.chain.as_ref();
        let has_pseudo = chain.iter().any(|a| matches!(a, SelectorAtom::Pseudo(_)));
        let is_target_pseudo = match ctx.pseudo {
            Some(tp) => chain.iter().any(|a| matches!(a, SelectorAtom::Pseudo(p) if *p == tp)),
            None => false,
        };
        if ctx.pseudo.is_some() && !is_target_pseudo {
            return;
        }
        let has_combinator = chain
            .iter()
            .any(|a| matches!(a, SelectorAtom::DirectChild | SelectorAtom::AllDescendants));
        if ctx.pseudo.is_some() && has_combinator {
            return;
        }

        let eval_res = partial_eval_predicate(&rule.predicate, rule.dir, ctx, active_dir, resolve_dir);
        match eval_res {
            PartialEval::False => return,
            PartialEval::Residual(rem_pred, rem_dir) => {
                if !keep_unmatched {
                    return;
                }
                // Always keep pseudo-element rules even under `drop_resolved_decls: true` so
                // subsequent `resolve_pseudo_style` calls succeed on evaluated styles.
                if ctx.drop_resolved_decls && !has_pseudo {
                    return;
                }
                let val = if fold_tokens || has_explicit_vp {
                    fold_prop_tokens(
                        rule.value,
                        &tokens,
                        ctx.themes,
                        current_color,
                        fold_font_px,
                        fold_lh_px,
                        vp_w,
                        vp_h,
                        cq_w,
                        cq_h,
                        cq_vertical,
                        fold_tokens,
                        has_explicit_vp,
                    )
                } else {
                    rule.value
                };
                kept_conditional_rules.push(Rule {
                    predicate: rem_pred,
                    dir: rem_dir,
                    prop: rule.prop,
                    tier: rule.tier,
                    order: rule.order,
                    value: val,
                });
                return;
            }
            PartialEval::True => {}
        }

        if is_target_pseudo {
            matched_pseudo = true;
        }
        let val = if fold_tokens || has_explicit_vp {
            fold_prop_tokens(
                rule.value,
                &tokens,
                ctx.themes,
                current_color,
                fold_font_px,
                fold_lh_px,
                vp_w,
                vp_h,
                cq_w,
                cq_h,
                cq_vertical,
                fold_tokens,
                has_explicit_vp,
            )
        } else {
            rule.value
        };
        let pred_owned = rule.predicate;
        let has_dir_var = rule.dir != DirMask::Both;
        match winners.binary_search_by_key(&rule.prop, |(p, _, _, _, _, _)| *p) {
            Ok(idx) => {
                let (_, prev_tier, prev_dir_var, prev_origin, prev_pred, prev_val) =
                    &mut winners[idx];
                let rank_key = |tier: IntraTier,
                                p: &Predicate<OwnedStorage>,
                                dv: bool,
                                orig: u8| {
                    (
                        tier,
                        p.specificity,
                        p.vp_min_q,
                        p.vp_max_q,
                        (p.media_flags & MediaFlags::RESOLVED_VP) != 0,
                        p.cq_min_q,
                        p.cq_max_q,
                        p.media_flags & !MediaFlags::RESOLVED_VP,
                        p.state_band,
                        p.state_subrank,
                        dv,
                        orig,
                    )
                };
                if rank_key(rule.tier, &pred_owned, has_dir_var, origin)
                    >= rank_key(*prev_tier, prev_pred, *prev_dir_var, *prev_origin)
                {
                    let composed = compose_prop_values(prev_val, &val);
                    *prev_tier = rule.tier;
                    *prev_dir_var = has_dir_var;
                    *prev_origin = origin;
                    *prev_pred = pred_owned;
                    *prev_val = composed;
                }
            }
            Err(idx) => {
                winners.insert(
                    idx,
                    (rule.prop, rule.tier, has_dir_var, origin, pred_owned, val),
                );
            }
        }
    };

    for rule in data.rules.as_ref() {
        apply_rule(rule.to_owned_rule(), 0, true);
    }
    for rule in ctx.direct_rules {
        apply_rule(rule.clone(), 1, false);
    }
    for rule in ctx.desc_rules {
        apply_rule(rule.clone(), 2, false);
    }

    if ctx.pseudo.is_some() && !matched_pseudo {
        return StyleSpec::EMPTY;
    }

    let has_deferred_conds = kept_conditional_rules.iter().any(|r| {
        !r.predicate.is_base()
    });
    let flip_row_and_align = active_dir.is_rtl() && !already_rtl;
    let mut out_rules: Vec<Rule<OwnedStorage>> =
        Vec::with_capacity(winners.len() + kept_conditional_rules.len());
    for (prop, tier, _, _, pred_owned, mut value) in winners {
        if flip_row_and_align {
            match &mut value {
                PropValue::FlexDirection(fd) => {
                    *fd = match *fd {
                        FlexDirection::Row => FlexDirection::RowReverse,
                        FlexDirection::RowReverse => FlexDirection::Row,
                        other => other,
                    };
                }
                PropValue::TextAlign(ta) => {
                    *ta = match *ta {
                        TextAlign::Start => TextAlign::Right,
                        TextAlign::End => TextAlign::Left,
                        other => other,
                    };
                }
                PropValue::Float(fl) => {
                    *fl = match *fl {
                        Float::Start => Float::Right,
                        Float::End => Float::Left,
                        other => other,
                    };
                }
                PropValue::Clear(cl) => {
                    *cl = match *cl {
                        crate::style::Clear::Start => crate::style::Clear::Right,
                        crate::style::Clear::End => crate::style::Clear::Left,
                        other => other,
                    };
                }
                _ => {}
            }
        }
        let mut out_pred = Predicate::base();
        if has_deferred_conds
            && (pred_owned.vp_min_q != 0
                || pred_owned.vp_max_q != 0
                || (pred_owned.media_flags & MediaFlags::RESOLVED_VP) != 0)
        {
            out_pred.media_flags |= MediaFlags::RESOLVED_VP;
        }
        out_rules.push(Rule {
            predicate: out_pred,
            dir: DirMask::Both,
            prop,
            tier,
            order: prop.meta().order,
            value,
        });
    }
    out_rules.extend(kept_conditional_rules);

    // Preserve evaluated scoped token rules.
    let mut out_tokens: Vec<crate::style::spec::TokenRule<OwnedStorage>> = Vec::new();
    if ctx.pseudo.is_none() {
        for tr in data.tokens.as_ref() {
            let owned = tr.to_owned_rule();
            match partial_eval_predicate(&owned.predicate, owned.dir, ctx, active_dir, resolve_dir) {
                PartialEval::False => {}
                PartialEval::True => {
                    out_tokens.push(crate::style::spec::TokenRule {
                        predicate: Predicate::base(),
                        dir: DirMask::Both,
                        token: owned.token,
                        tier: owned.tier,
                        value: owned.value,
                    });
                }
                PartialEval::Residual(rem_pred, rem_dir) => {
                    if !ctx.drop_resolved_decls {
                        out_tokens.push(crate::style::spec::TokenRule {
                            predicate: rem_pred,
                            dir: rem_dir,
                            token: owned.token,
                            tier: owned.tier,
                            value: owned.value,
                        });
                    }
                }
            }
        }
    }

    let markers = if ctx.pseudo.is_some() {
        SelectorMarkers::empty()
    } else {
        data.markers.to_owned_markers()
    };

    let mut owned = crate::style::monoid::canonicalize_rules(&out_rules, &out_tokens, markers);
    if active_dir.is_rtl() {
        owned.predicate_flags = owned.predicate_flags.union(PredicateFlags::RTL_RESOLVED);
    }
    StyleSpec::from(owned)
}

/// Evaluates `style` against `ctx`, collapsing matching predicates and theme tokens into base rules.
pub fn evaluate(style: &StyleRef<'_>, ctx: &EvalCtx<'_>) -> StyleSpec {
    match style.as_spec() {
        StyleSpec::Static(s) => evaluate_spec_data(s, ctx),
        StyleSpec::Owned(o) => evaluate_spec_data(o, ctx),
    }
}

/// Zero-copy fast-path evaluation returning `StyleRef<'a>` untouched when no evaluation is needed.
pub fn evaluate_ref<'a>(style: StyleRef<'a>, ctx: &EvalCtx<'_>) -> StyleRef<'a> {
    if ctx.pseudo.is_none()
        && ctx.themes.is_empty()
        && ctx.tokens.is_none()
        && ctx.desc_rules.is_empty()
        && ctx.direct_rules.is_empty()
        && ctx.direction.is_ltr()
        && style.predicate_flags().is_pure_base()
        && !style.has_theme_tokens()
        && !((ctx.viewport_width.is_some() || ctx.viewport_height.is_some())
            && style.has_live_unit_deps())
    {
        return style;
    }
    StyleRef::owned(evaluate(&style, ctx))
}

/// Evaluates rules targeting a [`PseudoElement`] (`::before`, `::after`, `::placeholder`, etc.).
pub fn evaluate_pseudo(style: &StyleRef<'_>, ctx: &EvalCtx<'_>) -> Option<StyleSpec> {
    let spec = evaluate(style, ctx);
    if spec.is_empty() {
        None
    } else {
        Some(spec)
    }
}

/// Extracts `*:*` (direct child) and `**:*` (all descendant) child-forwarding rules from `parent`.
pub fn forward_nested_inherited(parent: &StyleSpec) -> (Option<StyleSpec>, Option<StyleSpec>) {
    fn extract<S: Storage>(data: &StyleSpecData<S>) -> (Option<StyleSpec>, Option<StyleSpec>) {
        if !data.predicate_flags.contains(PredicateFlags::HAS_CHAIN) {
            return (None, None);
        }
        let mut direct_rules = Vec::new();
        let mut desc_rules = Vec::new();
        for rule in data.rules.as_ref() {
            let chain = rule.predicate.chain.as_ref();
            let Some(comb_idx) = chain
                .iter()
                .position(|a| matches!(a, SelectorAtom::DirectChild | SelectorAtom::AllDescendants))
            else {
                continue;
            };
            let is_direct = matches!(chain[comb_idx], SelectorAtom::DirectChild);
            let mut stripped: Vec<SelectorAtom<OwnedStorage>> = Vec::with_capacity(chain.len() - 1);
            for (i, a) in chain.iter().enumerate() {
                if i != comb_idx {
                    stripped.push(a.to_owned_atom());
                }
            }
            let mut pred = rule.predicate.to_owned_predicate();
            pred.chain = Arc::from(stripped);
            let forwarded = Rule {
                predicate: pred,
                dir: rule.dir,
                prop: rule.prop,
                tier: rule.tier,
                order: rule.order,
                value: rule.value.to_owned_value(),
            };
            if is_direct {
                direct_rules.push(forwarded);
            } else {
                desc_rules.push(forwarded);
            }
        }
        let d = if direct_rules.is_empty() {
            None
        } else {
            Some(StyleSpec::from(OwnedStyleSpec::from_canonical(
                direct_rules,
                Vec::new(),
                SelectorMarkers::empty(),
            )))
        };
        let a = if desc_rules.is_empty() {
            None
        } else {
            Some(StyleSpec::from(OwnedStyleSpec::from_canonical(
                desc_rules,
                Vec::new(),
                SelectorMarkers::empty(),
            )))
        };
        (d, a)
    }

    match parent {
        StyleSpec::Static(s) => extract(s),
        StyleSpec::Owned(o) => extract(o),
    }
}

/// Evaluates `LengthExpr` to a concrete px fallback value (only for legacy non-layout helpers).
#[inline]
fn eval_len_px<S: Storage>(expr: &LengthExpr<S>) -> Option<f32> {
    match expr {
        LengthExpr::Px(v) => Some(*v),
        LengthExpr::Rem(v) => Some(*v * 16.0),
        LengthExpr::Em(v) => Some(*v * 16.0),
        LengthExpr::Lh(v) => Some(*v * 24.0),
        LengthExpr::Percent(_) => None,
        LengthExpr::Viewport(u, v) => Some(match u {
            crate::values::ViewportUnit::Vw
            | crate::values::ViewportUnit::Svw
            | crate::values::ViewportUnit::Lvw
            | crate::values::ViewportUnit::Dvw
            | crate::values::ViewportUnit::Vmax => *v * 12.8,
            crate::values::ViewportUnit::Vh
            | crate::values::ViewportUnit::Svh
            | crate::values::ViewportUnit::Lvh
            | crate::values::ViewportUnit::Dvh
            | crate::values::ViewportUnit::Vmin => *v * 7.2,
        }),
        LengthExpr::Container(u, v) => Some(match u {
            crate::values::ContainerUnit::Cqw
            | crate::values::ContainerUnit::Cqi
            | crate::values::ContainerUnit::Cqmax => *v * 12.8,
            crate::values::ContainerUnit::Cqh
            | crate::values::ContainerUnit::Cqb
            | crate::values::ContainerUnit::Cqmin => *v * 7.2,
        }),
        LengthExpr::Linear { px, .. } => Some(*px),
        LengthExpr::Token { fallback_px, .. } => *fallback_px,
        LengthExpr::Calc(_) => {
            let r = expr.resolve_with_tokens(16.0, 16.0, 24.0, 1280.0, 720.0, 1280.0, 720.0, |_| None);
            Some(r.resolve_px(0.0))
        }
    }
}

/// Packs linear `pct%` + `px` terms into a compact [`IssLength`], returning `None` when either
/// term is non-finite or does not fit the quantized `i16` fields (`pct * 100`, `px * 8`).
fn pack_linear_length(pct: f32, px: f32) -> Option<IssLength> {
    if !pct.is_finite() || !px.is_finite() {
        return None;
    }
    if pct.abs() < 1e-4 {
        return Some(IssLength::Px(px));
    }
    let pct_q = (pct * 100.0).round();
    let px_q = (px * 8.0).round();
    let range = f32::from(i16::MIN)..=f32::from(i16::MAX);
    if !range.contains(&pct_q) || !range.contains(&px_q) {
        return None;
    }
    Some(IssLength::CalcLinear(pct_q as i16, px_q as i16))
}

/// Returns `true` when `rl` is exactly representable as `pct% * basis + px` (verified at several
/// bases so `min()` / `max()` / `clamp()` kinks are never mistaken for linear expressions).
fn resolved_length_is_linear(rl: &ResolvedLength, b: f32, slope: f32) -> bool {
    [50.0_f32, 200.0, 1000.0, 10_000.0].into_iter().all(|basis| {
        let got = rl.resolve_px(basis);
        let want = b + slope * basis;
        (got - want).abs() <= 1e-3 * (1.0 + want.abs())
    })
}

/// Legacy compact summary of a [`ResolvedLength`]. Non-linear `calc()` / `min()` / `max()` /
/// `clamp()` mixing `%` and `px` cannot be represented by `Px`/`Percent`/`CalcLinear`; they yield
/// [`IssLength::Auto`] (callers needing the exact value evaluate the resolved tape live).
fn resolved_length_to_iss(rl: ResolvedLength) -> IssLength {
    match rl {
        ResolvedLength::Px(v) => IssLength::Px(v),
        ResolvedLength::Percent(p) => IssLength::Percent(p),
        ResolvedLength::Linear { pct, px } => pack_linear_length(pct, px).unwrap_or(IssLength::Auto),
        ResolvedLength::Calc(_) => {
            let b = rl.resolve_px(0.0);
            let f100 = rl.resolve_px(100.0);
            let pct = f100 - b;
            if !b.is_finite() || !f100.is_finite() {
                return IssLength::Auto;
            }
            if !resolved_length_is_linear(&rl, b, pct / 100.0) {
                return IssLength::Auto;
            }
            pack_linear_length(pct, b).unwrap_or(IssLength::Auto)
        }
    }
}

#[inline]
fn eval_size_to_iss_length<S: Storage>(expr: &SizeExpr<S>) -> IssLength {
    match expr {
        SizeExpr::Auto | SizeExpr::None => IssLength::Auto,
        SizeExpr::MinContent => IssLength::MinContent,
        SizeExpr::MaxContent => IssLength::MaxContent,
        SizeExpr::FitContent => IssLength::FitContent,
        SizeExpr::Ch(n) => IssLength::Ch(*n),
        SizeExpr::Length(l) => match l {
            LengthExpr::Px(v) => IssLength::Px(*v),
            LengthExpr::Rem(v) => IssLength::Px(*v * 16.0),
            LengthExpr::Em(v) => IssLength::Px(*v * 16.0),
            LengthExpr::Percent(p) if (*p - 100.0).abs() < 1e-4 => IssLength::Full,
            LengthExpr::Percent(p) => IssLength::Percent(*p),
            LengthExpr::Linear { pct, px } => {
                pack_linear_length(*pct, *px).unwrap_or(IssLength::Auto)
            }
            LengthExpr::Calc(_) => {
                let rl = l.resolve_to_length(16.0, 16.0, 24.0, 1280.0, 720.0, 1280.0, 720.0);
                resolved_length_to_iss(rl)
            }
            LengthExpr::Viewport(crate::values::ViewportUnit::Vw, v) if (*v - 100.0).abs() < 1e-4 => IssLength::Screen,
            LengthExpr::Viewport(crate::values::ViewportUnit::Svw, v) if (*v - 100.0).abs() < 1e-4 => IssLength::Svw,
            LengthExpr::Viewport(crate::values::ViewportUnit::Lvw, v) if (*v - 100.0).abs() < 1e-4 => IssLength::Lvw,
            LengthExpr::Viewport(crate::values::ViewportUnit::Dvw, v) if (*v - 100.0).abs() < 1e-4 => IssLength::Dvw,
            LengthExpr::Viewport(crate::values::ViewportUnit::Vh, v) if (*v - 100.0).abs() < 1e-4 => IssLength::Screen,
            LengthExpr::Viewport(crate::values::ViewportUnit::Svh, v) if (*v - 100.0).abs() < 1e-4 => IssLength::Svh,
            LengthExpr::Viewport(crate::values::ViewportUnit::Lvh, v) if (*v - 100.0).abs() < 1e-4 => IssLength::Lvh,
            LengthExpr::Viewport(crate::values::ViewportUnit::Dvh, v) if (*v - 100.0).abs() < 1e-4 => IssLength::Dvh,
            other => eval_len_px(other).map_or(IssLength::Auto, IssLength::Px),
        },
    }
}

#[inline]
fn eval_offset_to_iss_offset<S: Storage>(expr: &OffsetExpr<S>) -> IssOffset {
    match expr {
        OffsetExpr::Auto => IssOffset::Auto,
        OffsetExpr::Length(l) => match l {
            LengthExpr::Percent(p) => {
                let n = p.round() as i16;
                let mut a = n.unsigned_abs();
                let mut b = 100u16;
                while b != 0 {
                    let t = a % b;
                    a = b;
                    b = t;
                }
                let g = a.max(1);
                IssOffset::Fraction(n / (g as i16), 100 / g)
            }
            other => eval_len_px(other).map_or(IssOffset::Auto, IssOffset::Px),
        },
    }
}

#[inline]
fn eval_color_literal<S: Storage>(expr: &ColorExpr<S>) -> Option<IssColor> {
    match expr {
        ColorExpr::Solid(c) => Some(*c),
        ColorExpr::LightDark { light, .. } => Some(*light),
        ColorExpr::CurrentColor { .. } | ColorExpr::Inherit => None,
        ColorExpr::Token { fallback, alpha, .. }
        | ColorExpr::TokenChain { fallback, alpha, .. } => fallback.map(|c| match alpha {
            Some(crate::values::AlphaMod::Fixed(a)) => c.with_opacity(*a),
            None => c,
        }),
    }
}

impl StyleSpec {
    /// Creates an empty style (`StyleSpec::EMPTY`).
    #[inline]
    pub const fn new() -> Self {
        Self::EMPTY
    }

    /// Borrows this style as a [`StyleRef`].
    #[inline]
    pub fn as_style_ref(&self) -> StyleRef<'_> {
        StyleRef::borrowed(self)
    }

    /// Clones this style as an owned [`StyleSpec`] (O(1) pointer/`Arc` clone).
    #[inline]
    pub fn into_owned(self) -> Self {
        self
    }

    /// Right-biased monoid merge (alias for [`Self::with`]).
    #[inline]
    pub fn mix<'a>(self, other: impl Into<StyleRef<'a>>) -> Self {
        self.with(other.into().into_owned())
    }

    /// Right-biased monoid merge in place (used by `iss::cn![...]`).
    #[inline]
    pub fn mix_in_place<'a>(&mut self, other: impl Into<StyleRef<'a>>) {
        *self = self.with(other.into().into_owned());
    }

    /// Right-biased monoid merge (alias for [`Self::with`]).
    #[inline]
    pub fn merge<'a>(self, other: impl Into<StyleRef<'a>>) -> Self {
        self.with(other.into().into_owned())
    }

    /// Constructs a single-rule base [`StyleSpec`].
    pub fn from_single_rule(rule: Rule<OwnedStorage>) -> Self {
        Self::from(OwnedStyleSpec::from_canonical(
            vec![rule],
            Vec::new(),
            SelectorMarkers::empty(),
        ))
    }

    /// Constructs a single-token-rule [`StyleSpec`].
    pub fn from_single_token(token_rule: crate::style::spec::TokenRule<OwnedStorage>) -> Self {
        Self::from(OwnedStyleSpec::from_canonical(
            Vec::new(),
            vec![token_rule],
            SelectorMarkers::empty(),
        ))
    }

    /// Returns a copy with rules filtered by predicate `keep`.
    pub fn retain_rules(&self, mut keep: impl FnMut(&Rule<OwnedStorage>) -> bool) -> Self {
        let owned = self.to_owned_spec();
        let rules: Vec<Rule<OwnedStorage>> = owned
            .rules
            .iter()
            .filter(|r| keep(r))
            .cloned()
            .collect();
        Self::from(OwnedStyleSpec::from_canonical(
            rules,
            owned.tokens.to_vec(),
            owned.markers,
        ))
    }

    /// Returns `true` when any rule touches a layout-affecting property (`PropBitSet::AFFECTS_LAYOUT`).
    #[inline]
    pub fn affects_layout(&self) -> bool {
        self.present_mask().intersects(PropBitSet::AFFECTS_LAYOUT)
    }

    /// Evaluates responsive breakpoints and `dark:` mode into base rules.
    pub fn resolve(&self, viewport_width: f32, is_dark: bool) -> Self {
        let ctx = EvalCtx {
            viewport_width: Some(viewport_width),
            is_dark: Some(is_dark),
            ..EvalCtx::default()
        };
        evaluate(&self.as_style_ref(), &ctx)
    }

    /// Evaluates responsive breakpoints for `viewport_width`.
    pub fn resolve_for_width(&self, viewport_width: f32) -> Self {
        let ctx = EvalCtx {
            viewport_width: Some(viewport_width),
            ..EvalCtx::default()
        };
        evaluate(&self.as_style_ref(), &ctx)
    }

    /// Evaluates `dark:` overrides.
    pub fn resolve_dark(&self, is_dark: bool) -> Self {
        let ctx = EvalCtx {
            is_dark: Some(is_dark),
            ..EvalCtx::default()
        };
        evaluate(&self.as_style_ref(), &ctx)
    }

    /// Evaluates responsive breakpoints, `dark:` mode, and interactive states (`VariantKey`).
    pub fn resolve_with_states(
        &self,
        viewport_width: f32,
        is_dark: bool,
        active_states: VariantKey,
    ) -> Self {
        let ctx = EvalCtx {
            viewport_width: Some(viewport_width),
            is_dark: Some(is_dark),
            active_states,
            ..EvalCtx::default()
        };
        evaluate(&self.as_style_ref(), &ctx)
    }

    /// Evaluates all predicates against a full [`SelectorEvalContext`].
    pub fn resolve_with_selector_ctx(&self, sel_ctx: &SelectorEvalContext) -> Self {
        let ctx = EvalCtx::from_selector_ctx(sel_ctx);
        evaluate(&self.as_style_ref(), &ctx)
    }

    /// Evaluates viewport, dark mode, media preferences, and writing direction.
    pub fn resolve_viewport(&self, vp: &ViewportResolveCtx) -> Self {
        let ctx = EvalCtx::from_viewport(vp);
        evaluate(&self.as_style_ref(), &ctx)
    }

    /// Resolves rules targeting `pseudo` (`::before`, `::after`, `::placeholder`, etc.).
    pub fn resolve_pseudo_style(
        &self,
        pseudo: PseudoElement,
        sel_ctx: &SelectorEvalContext,
    ) -> Option<Self> {
        let ctx = EvalCtx::from_selector_ctx(sel_ctx).with_pseudo(pseudo);
        evaluate_pseudo(&self.as_style_ref(), &ctx)
    }

    /// Resolves `@theme` custom variables against `theme`.
    pub fn resolve_theme(&self, theme: &IssTheme) -> Self {
        let themes = [theme];
        let ctx = EvalCtx::default().with_themes(&themes);
        evaluate(&self.as_style_ref(), &ctx)
    }

    /// Resolves `@theme` custom variables against an outer-to-inner theme stack.
    pub fn resolve_theme_with_stack(&self, stack: &[&IssTheme]) -> Self {
        let ctx = EvalCtx::default().with_themes(stack);
        evaluate(&self.as_style_ref(), &ctx)
    }

    /// Resolves `@theme` custom variables + viewport/dark/RTL in a single pass.
    pub fn resolve_theme_and_viewport(&self, stack: &[&IssTheme], vp: &ViewportResolveCtx) -> Self {
        let ctx = EvalCtx::from_viewport(vp).with_themes(stack);
        evaluate(&self.as_style_ref(), &ctx)
    }

    /// Evaluates RTL-sensitive logical rules in place for `dir="rtl"`.
    pub fn flip_logical_for_rtl(&mut self) {
        if self.predicate_flags().contains(PredicateFlags::RTL_RESOLVED) {
            return;
        }
        let ctx = EvalCtx {
            direction: IssDirection::Rtl,
            ..EvalCtx::default()
        };
        *self = evaluate(&self.as_style_ref(), &ctx);
    }

    /// Returns `true` if logical properties were already flattened for RTL.
    #[inline]
    pub fn rtl_flipped(&self) -> bool {
        self.predicate_flags().contains(PredicateFlags::RTL_RESOLVED)
    }

    // -------------------------------------------------------------------------
    // Predicate, Marker & Fast-Path Introspection
    // -------------------------------------------------------------------------

    #[inline]
    pub fn needs_viewport_or_dark_eval(&self) -> bool {
        let pf = self.predicate_flags();
        pf.contains(PredicateFlags::HAS_RESPONSIVE) || self.has_unresolved_dark()
    }

    pub fn has_unresolved_dark(&self) -> bool {
        fn check<S: Storage>(data: &StyleSpecData<S>) -> bool {
            if !data.predicate_flags.contains(PredicateFlags::HAS_MEDIA) {
                return false;
            }
            data.rules
                .as_ref()
                .iter()
                .any(|r| (r.predicate.media_flags & MediaFlags::DARK) != 0)
                || data
                    .tokens
                    .as_ref()
                    .iter()
                    .any(|t| (t.predicate.media_flags & MediaFlags::DARK) != 0)
        }
        match self {
            Self::Static(s) => check(s),
            Self::Owned(o) => check(o),
        }
    }

    #[inline]
    pub fn has_conditional_decls(&self) -> bool {
        (self.predicate_flags().0
            & !(PredicateFlags::HAS_DIR_SENSITIVE.0 | PredicateFlags::RTL_RESOLVED.0))
            != 0
    }

    #[inline]
    pub fn has_state_variants(&self) -> bool {
        self.predicate_flags().contains(PredicateFlags::HAS_STATE)
            || self.predicate_flags().contains(PredicateFlags::HAS_CHAIN)
    }

    #[inline]
    pub fn has_responsive_variants(&self) -> bool {
        self.predicate_flags().contains(PredicateFlags::HAS_RESPONSIVE)
    }

    #[inline]
    pub fn has_container_queries(&self) -> bool {
        self.predicate_flags().contains(PredicateFlags::HAS_CONTAINER)
    }

    #[inline]
    pub fn has_selector_chains(&self) -> bool {
        self.predicate_flags().contains(PredicateFlags::HAS_CHAIN)
    }

    /// Returns `true` if any rule or token references a `--*` CSS custom property.
    pub fn has_theme_tokens(&self) -> bool {
        fn check<S: Storage>(data: &StyleSpecData<S>) -> bool {
            if !data.tokens.as_ref().is_empty() {
                return true;
            }
            data.rules.as_ref().iter().any(|r| prop_has_var(&r.value))
        }
        match self {
            Self::Static(s) => check(s),
            Self::Owned(o) => check(o),
        }
    }

    pub fn has_selector_features(&self) -> bool {
        let pf = self.predicate_flags();
        if pf.contains(PredicateFlags::HAS_CHAIN) || pf.contains(PredicateFlags::HAS_CONTAINER) {
            return true;
        }
        self.is_group() || self.is_peer() || self.is_query_container()
    }

    pub fn has_pseudo_element(&self, pseudo: PseudoElement) -> bool {
        fn check<S: Storage>(data: &StyleSpecData<S>, pseudo: PseudoElement) -> bool {
            if !data.predicate_flags.contains(PredicateFlags::HAS_CHAIN) {
                return false;
            }
            data.rules.as_ref().iter().any(|r| {
                r.predicate.chain.as_ref()
                    .iter()
                    .any(|a| matches!(a, SelectorAtom::Pseudo(p) if *p == pseudo))
            })
        }
        match self {
            Self::Static(s) => check(s, pseudo),
            Self::Owned(o) => check(o, pseudo),
        }
    }

    pub fn has_before_or_after(&self) -> bool {
        self.has_pseudo_element(PseudoElement::Before)
            || self.has_pseudo_element(PseudoElement::After)
    }

    /// Returns a union bitmask of responsive/dark/interactive [`VariantKey`]s present in this style.
    pub fn variant_keys_used(&self) -> VariantKey {
        fn collect<S: Storage>(data: &StyleSpecData<S>) -> VariantKey {
            let mut k = VariantKey::BASE;
            for r in data.rules.as_ref() {
                if r.predicate.vp_min_q != 0 || r.predicate.vp_max_q != 0 {
                    k = VariantKey(k.0 | VariantKey::SM.0);
                }
                if (r.predicate.media_flags & MediaFlags::DARK) != 0 {
                    k = k.union(VariantKey::DARK);
                }
                k = k.union(r.predicate.state_mask.to_variant_key());
            }
            k
        }
        match self {
            Self::Static(s) => collect(s),
            Self::Owned(o) => collect(o),
        }
    }

    #[inline]
    pub fn is_group(&self) -> bool {
        match self {
            Self::Static(s) => s.markers.is_group || !s.markers.group_names.is_empty(),
            Self::Owned(o) => o.markers.is_group || !o.markers.group_names.is_empty(),
        }
    }

    #[inline]
    pub fn group_name(&self) -> Option<&str> {
        match self {
            Self::Static(s) => s.markers.group_names.first().copied(),
            Self::Owned(o) => o.markers.group_names.first().map(AsRef::as_ref),
        }
    }

    #[inline]
    pub fn is_peer(&self) -> bool {
        match self {
            Self::Static(s) => s.markers.is_peer || !s.markers.peer_names.is_empty(),
            Self::Owned(o) => o.markers.is_peer || !o.markers.peer_names.is_empty(),
        }
    }

    #[inline]
    pub fn peer_name(&self) -> Option<&str> {
        match self {
            Self::Static(s) => s.markers.peer_names.first().copied(),
            Self::Owned(o) => o.markers.peer_names.first().map(AsRef::as_ref),
        }
    }

    #[inline]
    pub fn container_type(&self) -> ContainerType {
        let from_prop = self
            .with_base_prop(PropId::ContainerType, |v| match v {
                BasePropRef::Static(PropValue::ContainerType(ct))
                | BasePropRef::Owned(PropValue::ContainerType(ct)) => Some(*ct),
                _ => None,
            })
            .flatten();
        if let Some(ct) = from_prop {
            return ct;
        }
        match self {
            Self::Static(s) => s.markers.container_type,
            Self::Owned(o) => o.markers.container_type,
        }
    }

    #[inline]
    pub fn is_query_container(&self) -> bool {
        matches!(
            self.container_type(),
            ContainerType::InlineSize | ContainerType::Size
        )
    }

    #[inline]
    pub fn is_size_container(&self) -> bool {
        matches!(self.container_type(), ContainerType::Size)
    }

    #[inline]
    pub fn container_name(&self) -> Option<&str> {
        if matches!(self.container_type(), ContainerType::Normal) {
            return None;
        }
        match self {
            Self::Static(s) => {
                if let Some(PropValue::ContainerName(cn)) =
                    find_base_rule(s.rules, PropId::ContainerName)
                {
                    return cn.0;
                }
                s.markers.container_name
            }
            Self::Owned(o) => {
                if let Some(PropValue::ContainerName(cn)) =
                    find_base_rule(&o.rules, PropId::ContainerName)
                {
                    return cn.0.as_deref();
                }
                o.markers.container_name.as_deref()
            }
        }
    }

    /// Computes fast-path [`FeatureFlags`] directly from base rules, `predicate_flags`,
    /// and `markers` (zero legacy cold slabs).
    pub fn features(&self) -> FeatureFlags {
        let mut f = FeatureFlags::NONE;
        let mut mask = PropBitSet::EMPTY;
        match self {
            Self::Static(s) => {
                for r in s.rules {
                    if r.predicate.is_base() {
                        mask.insert(r.prop);
                    }
                }
            }
            Self::Owned(o) => {
                for r in o.rules.iter() {
                    if r.predicate.is_base() {
                        mask.insert(r.prop);
                    }
                }
            }
        }
        let pf = self.predicate_flags();

        if self.bg_clip() == Some(crate::BgClip::Text) {
            f = f.union(FeatureFlags::HAS_EXTENDED_TYPOGRAPHY);
        }
        if mask.contains(PropId::MarginTop)
            || mask.contains(PropId::MarginRight)
            || mask.contains(PropId::MarginBottom)
            || mask.contains(PropId::MarginLeft)
        {
            f = f.union(FeatureFlags::HAS_MARGIN);
        }
        if mask.contains(PropId::OverflowX)
            || mask.contains(PropId::OverflowY)
            || mask.contains(PropId::OverscrollX)
            || mask.contains(PropId::OverscrollY)
        {
            let ox = self.overflow_x();
            let oy = self.overflow_y();
            if matches!(
                ox,
                Some(Overflow::Hidden | Overflow::Clip | Overflow::Scroll | Overflow::Auto)
            ) || matches!(
                oy,
                Some(Overflow::Hidden | Overflow::Clip | Overflow::Scroll | Overflow::Auto)
            ) {
                f = f.union(FeatureFlags::HAS_CLIP_OR_SCROLL);
            }
            if matches!(ox, Some(Overflow::Visible)) || matches!(oy, Some(Overflow::Visible)) {
                f = f.union(FeatureFlags::HAS_OVERFLOW_VISIBLE);
            }
        }
        if self.has_per_side_border() {
            f = f.union(FeatureFlags::HAS_PER_SIDE_BORDER);
        }
        if mask.contains(PropId::AspectRatio)
            || mask.contains(PropId::BoxSizing)
            || mask.contains(PropId::MinWidth)
            || mask.contains(PropId::MaxWidth)
            || mask.contains(PropId::MinHeight)
            || mask.contains(PropId::MaxHeight)
            || matches!(
                self.width(),
                Some(IssLength::Percent(_) | IssLength::Fraction(_, _) | IssLength::CalcLinear(_, _))
            )
            || matches!(
                self.height(),
                Some(IssLength::Percent(_) | IssLength::Fraction(_, _) | IssLength::CalcLinear(_, _))
            )
        {
            f = f.union(FeatureFlags::HAS_ASPECT_OR_SIZED);
        }
        if mask.contains(PropId::Ring) {
            f = f.union(FeatureFlags::HAS_RING);
        }
        if matches!(self.display(), Some(Display::None))
            || matches!(self.visibility(), Some(Visibility::Hidden | Visibility::Collapse))
            || self.is_sr_only()
        {
            f = f.union(FeatureFlags::HAS_VISIBILITY_OR_HIDDEN);
        }
        if matches!(self.isolation(), Some(crate::style::Isolation::Isolate)) {
            f = f.union(FeatureFlags::HAS_ISOLATION);
        }
        if mask.contains(PropId::Float) || mask.contains(PropId::Clear) {
            f = f.union(FeatureFlags::HAS_FLOAT_OR_CLEAR);
        }
        if mask.contains(PropId::Columns)
            || mask.contains(PropId::ColumnFill)
            || mask.contains(PropId::ColumnSpan)
            || mask.contains(PropId::BreakAfter)
            || mask.contains(PropId::BreakBefore)
            || mask.contains(PropId::BreakInside)
            || mask.contains(PropId::BoxDecorationBreak)
        {
            f = f.union(FeatureFlags::HAS_BREAK_META);
        }
        if mask.contains(PropId::JustifyContent)
            || mask.contains(PropId::AlignItems)
            || mask.contains(PropId::AlignContent)
            || mask.contains(PropId::JustifyItems)
        {
            f = f.union(FeatureFlags::HAS_ALIGN_SNAP);
        }
        if mask.contains(PropId::FlexGrow)
            || mask.contains(PropId::FlexShrink)
            || mask.contains(PropId::FlexBasis)
            || mask.contains(PropId::AlignSelf)
            || mask.contains(PropId::JustifySelf)
            || mask.contains(PropId::Order)
            || mask.contains(PropId::GridColumnStart)
            || mask.contains(PropId::GridColumnEnd)
            || mask.contains(PropId::GridRowStart)
            || mask.contains(PropId::GridRowEnd)
        {
            f = f.union(FeatureFlags::HAS_FLEX_GRID_META);
        }
        if matches!(
            self.position(),
            Some(Position::Relative | Position::Absolute | Position::Fixed | Position::Sticky)
        ) || mask.contains(PropId::ZIndex)
            || mask.contains(PropId::InsetTop)
            || mask.contains(PropId::InsetRight)
            || mask.contains(PropId::InsetBottom)
            || mask.contains(PropId::InsetLeft)
        {
            f = f.union(FeatureFlags::HAS_POSITION);
        }
        if mask.contains(PropId::SpaceX) || mask.contains(PropId::SpaceY) {
            f = f.union(FeatureFlags::HAS_SPACE_BETWEEN);
        }
        if mask.contains(PropId::ListStyleType)
            || mask.contains(PropId::ListStylePosition)
            || mask.contains(PropId::ListStyleImage)
        {
            f = f.union(FeatureFlags::HAS_LIST_STYLE);
        }
        if mask.contains(PropId::BackgroundImage)
            
        {
            f = f.union(FeatureFlags::HAS_BG_EFFECTS);
        }
        if mask.contains(PropId::BorderStyle)
            || mask.contains(PropId::BorderTopStyle)
            || mask.contains(PropId::BorderRightStyle)
            || mask.contains(PropId::BorderBottomStyle)
            || mask.contains(PropId::BorderLeftStyle)
            || mask.contains(PropId::OutlineWidth)
            || mask.contains(PropId::OutlineStyle)
            || mask.contains(PropId::OutlineColor)
            || mask.contains(PropId::OutlineOffset)
            || self.has_per_side_border_color()
        {
            f = f.union(FeatureFlags::HAS_BORDER_OUTLINE);
        }
        if mask.contains(PropId::Opacity)
            || mask.contains(PropId::MixBlendMode)
            || mask.contains(PropId::MaskImage)
            || mask.contains(PropId::ClipPath)
            || mask.contains(PropId::TextShadow)
            || self.has_non_plain_shadow()
        {
            f = f.union(FeatureFlags::HAS_EFFECTS);
        }
        if mask.contains(PropId::Filter) || mask.contains(PropId::BackdropFilter) {
            f = f.union(FeatureFlags::HAS_FILTERS);
        }
        if mask.contains(PropId::Transform)
            || mask.contains(PropId::TransformOrigin)
            || mask.contains(PropId::Perspective)
            || mask.contains(PropId::PerspectiveOrigin)
            || mask.contains(PropId::BackfaceVisibility)
            || mask.contains(PropId::TransformStyle)
            || mask.contains(PropId::Zoom)
        {
            f = f.union(FeatureFlags::HAS_TRANSFORMS);
        }
        if mask.contains(PropId::Animation) {
            f = f.union(FeatureFlags::HAS_ANIMATION);
        }
        if mask.contains(PropId::Cursor)
            || mask.contains(PropId::PointerEvents)
            || mask.contains(PropId::UserSelect)
            || mask.contains(PropId::Resize)
            || mask.contains(PropId::TouchAction)
            || mask.contains(PropId::ScrollBehavior)
            || mask.contains(PropId::ScrollSnapType)
            || mask.contains(PropId::ScrollSnapAlign)
            || mask.contains(PropId::ScrollSnapStop)
            || mask.contains(PropId::ScrollSnapStrictness)
            || mask.contains(PropId::ScrollbarWidth)
            || mask.contains(PropId::ScrollbarColor)
            || mask.contains(PropId::ScrollbarGutter)
            || mask.contains(PropId::AccentColor)
            || mask.contains(PropId::CaretColor)
            || mask.contains(PropId::Appearance)
            || mask.contains(PropId::ColorScheme)
            || mask.contains(PropId::FieldSizing)
            || mask.contains(PropId::CompositorHint)
            || mask.contains(PropId::SrOnly)
        {
            f = f.union(FeatureFlags::HAS_INTERACTIVITY);
        }
        if mask.contains(PropId::TextDecorationLine)
            || mask.contains(PropId::TextDecorationColor)
            || mask.contains(PropId::TextDecorationStyle)
            || mask.contains(PropId::TextDecorationThickness)
            || mask.contains(PropId::TextUnderlineOffset)
            || mask.contains(PropId::TextDecorationSkipInk)
            || mask.contains(PropId::LetterSpacing)
            || mask.contains(PropId::WordSpacing)
            || mask.contains(PropId::LineClamp)
            || mask.contains(PropId::TextIndent)
            || mask.contains(PropId::TabSize)
            || mask.contains(PropId::TextTransform)
            || mask.contains(PropId::TextOverflow)
            || mask.contains(PropId::TextWrap)
            || mask.contains(PropId::WordBreak)
            || mask.contains(PropId::OverflowWrap)
            || mask.contains(PropId::Hyphens)
            || mask.contains(PropId::VerticalAlign)
            || mask.contains(PropId::FontVariantNumeric)
            || mask.contains(PropId::FontSmoothing)
            || mask.contains(PropId::FontStretch)
            || mask.contains(PropId::FontFeatures)
            || mask.contains(PropId::Content)
            || mask.contains(PropId::TextShadow)
            || mask.contains(PropId::WritingMode)
            || mask.contains(PropId::TextOrientation)
        {
            f = f.union(FeatureFlags::HAS_EXTENDED_TYPOGRAPHY);
        }
        if pf.contains(PredicateFlags::HAS_DIR_SENSITIVE)
            || mask.contains(PropId::Direction)
            || matches!(self.text_align(), Some(TextAlign::Start | TextAlign::End))
            || matches!(self.float(), Some(Float::Start | Float::End))
            || matches!(
                self.clear(),
                Some(crate::style::Clear::Start | crate::style::Clear::End)
            )
        {
            f = f.union(FeatureFlags::HAS_LOGICAL_PROPS);
        }
        if pf.contains(PredicateFlags::HAS_CHAIN)
            || pf.contains(PredicateFlags::HAS_CONTAINER)
            || self.is_group()
            || self.is_peer()
            || self.is_query_container()
        {
            f = f.union(FeatureFlags::HAS_SELECTOR_STATE);
        }
        if self.has_unresolved_dark() {
            f = f.union(FeatureFlags::HAS_DARK_VARIANT);
        }
        if self.has_theme_tokens() {
            f = f.union(FeatureFlags::HAS_THEME_TOKENS);
        }
        if self.has_before_or_after()
            || self.has_pseudo_element(PseudoElement::Placeholder)
            || self.has_pseudo_element(PseudoElement::Marker)
            || self.has_pseudo_element(PseudoElement::Selection)
            || self.has_pseudo_element(PseudoElement::FirstLine)
            || self.has_pseudo_element(PseudoElement::FirstLetter)
            || self.has_pseudo_element(PseudoElement::File)
            || self.has_pseudo_element(PseudoElement::Backdrop)
        {
            f = f.union(FeatureFlags::HAS_PSEUDO_ELEMENT);
        }
        f
    }

    // -------------------------------------------------------------------------
    // Core Base-Rule Lookup Helper (O(1) bitmask short-circuit)
    // -------------------------------------------------------------------------

    /// Calls `f` with the winning base LTR [`PropValue`] for `prop`, if present.
    #[inline]
    pub fn with_base_prop<R>(
        &self,
        prop: PropId,
        f: impl FnOnce(BasePropRef<'_>) -> R,
    ) -> Option<R> {
        if !self.present_mask().contains(prop) {
            return None;
        }
        match self {
            Self::Static(s) => find_base_rule(s.rules, prop).map(|v| f(BasePropRef::Static(v))),
            Self::Owned(o) => find_base_rule(&o.rules, prop).map(|v| f(BasePropRef::Owned(v))),
        }
    }

    // -------------------------------------------------------------------------
    // Typed Base-Property Accessors (Zero Legacy IR)
    // -------------------------------------------------------------------------

    #[inline]
    pub fn display(&self) -> Option<Display> {
        self.with_base_prop(PropId::Display, |v| match v {
            BasePropRef::Static(PropValue::Display(d)) | BasePropRef::Owned(PropValue::Display(d)) => Some(*d),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn is_hidden(&self) -> bool {
        matches!(self.display(), Some(Display::None))
    }

    #[inline]
    pub fn visibility(&self) -> Option<Visibility> {
        self.with_base_prop(PropId::Visibility, |v| match v {
            BasePropRef::Static(PropValue::Visibility(x)) | BasePropRef::Owned(PropValue::Visibility(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn box_sizing(&self) -> Option<BoxSizing> {
        self.with_base_prop(PropId::BoxSizing, |v| match v {
            BasePropRef::Static(PropValue::BoxSizing(x)) | BasePropRef::Owned(PropValue::BoxSizing(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn position(&self) -> Option<Position> {
        self.with_base_prop(PropId::Position, |v| match v {
            BasePropRef::Static(PropValue::Position(x)) | BasePropRef::Owned(PropValue::Position(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn z_index(&self) -> Option<ZIndex> {
        self.with_base_prop(PropId::ZIndex, |v| match v {
            BasePropRef::Static(PropValue::ZIndex(x)) | BasePropRef::Owned(PropValue::ZIndex(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn isolation(&self) -> Option<crate::style::Isolation> {
        self.with_base_prop(PropId::Isolation, |v| match v {
            BasePropRef::Static(PropValue::Isolation(x)) | BasePropRef::Owned(PropValue::Isolation(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn float(&self) -> Option<Float> {
        self.with_base_prop(PropId::Float, |v| match v {
            BasePropRef::Static(PropValue::Float(x)) | BasePropRef::Owned(PropValue::Float(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn clear(&self) -> Option<crate::style::Clear> {
        self.with_base_prop(PropId::Clear, |v| match v {
            BasePropRef::Static(PropValue::Clear(x)) | BasePropRef::Owned(PropValue::Clear(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn shape_outside(&self) -> Option<ShapeOutside> {
        self.with_base_prop(PropId::ShapeOutside, |v| match v {
            BasePropRef::Static(PropValue::ShapeOutside(x))
            | BasePropRef::Owned(PropValue::ShapeOutside(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn direction(&self) -> Option<IssDirection> {
        self.with_base_prop(PropId::Direction, |v| match v {
            BasePropRef::Static(PropValue::Direction(x))
            | BasePropRef::Owned(PropValue::Direction(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn writing_mode(&self) -> Option<WritingMode> {
        self.with_base_prop(PropId::WritingMode, |v| match v {
            BasePropRef::Static(PropValue::WritingMode(x))
            | BasePropRef::Owned(PropValue::WritingMode(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn text_orientation(&self) -> Option<TextOrientation> {
        self.with_base_prop(PropId::TextOrientation, |v| match v {
            BasePropRef::Static(PropValue::TextOrientation(x))
            | BasePropRef::Owned(PropValue::TextOrientation(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn overflow_x(&self) -> Option<Overflow> {
        self.with_base_prop(PropId::OverflowX, |v| match v {
            BasePropRef::Static(PropValue::OverflowX(x)) | BasePropRef::Owned(PropValue::OverflowX(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn overflow_y(&self) -> Option<Overflow> {
        self.with_base_prop(PropId::OverflowY, |v| match v {
            BasePropRef::Static(PropValue::OverflowY(x)) | BasePropRef::Owned(PropValue::OverflowY(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn overflow_clip_margin(&self) -> Option<f32> {
        self.base_len(PropId::OverflowClipMargin)
            .map(|px| px.max(0.0))
    }

    #[inline]
    pub fn is_clipped(&self) -> bool {
        matches!(self.overflow_x(), Some(Overflow::Hidden | Overflow::Clip))
            || matches!(self.overflow_y(), Some(Overflow::Hidden | Overflow::Clip))
    }

    #[inline]
    pub fn overscroll_x(&self) -> Option<OverscrollBehavior> {
        self.with_base_prop(PropId::OverscrollX, |v| match v {
            BasePropRef::Static(PropValue::OverscrollX(x)) | BasePropRef::Owned(PropValue::OverscrollX(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn overscroll_y(&self) -> Option<OverscrollBehavior> {
        self.with_base_prop(PropId::OverscrollY, |v| match v {
            BasePropRef::Static(PropValue::OverscrollY(x)) | BasePropRef::Owned(PropValue::OverscrollY(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_aspect_ratio(&self) -> Option<AspectRatio> {
        self.with_base_prop(PropId::AspectRatio, |v| match v {
            BasePropRef::Static(PropValue::AspectRatio(x)) | BasePropRef::Owned(PropValue::AspectRatio(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn object_fit(&self) -> Option<ObjectFit> {
        self.with_base_prop(PropId::ObjectFit, |v| match v {
            BasePropRef::Static(PropValue::ObjectFit(x)) | BasePropRef::Owned(PropValue::ObjectFit(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn object_position(&self) -> Option<ObjectPosition> {
        self.with_base_prop(PropId::ObjectPosition, |v| match v {
            BasePropRef::Static(PropValue::ObjectPosition(x)) | BasePropRef::Owned(PropValue::ObjectPosition(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_columns(&self) -> Option<Columns> {
        self.with_base_prop(PropId::Columns, |v| match v {
            BasePropRef::Static(PropValue::Columns(x)) | BasePropRef::Owned(PropValue::Columns(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn column_fill(&self) -> Option<ColumnFill> {
        self.with_base_prop(PropId::ColumnFill, |v| match v {
            BasePropRef::Static(PropValue::ColumnFill(x))
            | BasePropRef::Owned(PropValue::ColumnFill(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn column_span(&self) -> Option<ColumnSpan> {
        self.with_base_prop(PropId::ColumnSpan, |v| match v {
            BasePropRef::Static(PropValue::ColumnSpan(x))
            | BasePropRef::Owned(PropValue::ColumnSpan(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    pub fn resolved_column_rule(&self) -> Option<crate::values::ResolvedColumnRule> {
        if !self.prop_mask().contains(PropId::ColumnRuleStyle)
            && !self.prop_mask().contains(PropId::ColumnRuleWidth)
            && !self.prop_mask().contains(PropId::ColumnRuleColor)
        {
            return None;
        }
        self.compute_default().surface.column_rule
    }

    #[inline]
    pub fn break_after(&self) -> Option<BreakEdge> {
        self.with_base_prop(PropId::BreakAfter, |v| match v {
            BasePropRef::Static(PropValue::BreakAfter(x)) | BasePropRef::Owned(PropValue::BreakAfter(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn break_before(&self) -> Option<BreakEdge> {
        self.with_base_prop(PropId::BreakBefore, |v| match v {
            BasePropRef::Static(PropValue::BreakBefore(x)) | BasePropRef::Owned(PropValue::BreakBefore(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn break_inside(&self) -> Option<BreakInside> {
        self.with_base_prop(PropId::BreakInside, |v| match v {
            BasePropRef::Static(PropValue::BreakInside(x)) | BasePropRef::Owned(PropValue::BreakInside(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn box_decoration_break(&self) -> Option<BoxDecorationBreak> {
        self.with_base_prop(PropId::BoxDecorationBreak, |v| match v {
            BasePropRef::Static(PropValue::BoxDecorationBreak(x))
            | BasePropRef::Owned(PropValue::BoxDecorationBreak(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    // --- Padding ---
    #[inline]
    fn base_len(&self, prop: PropId) -> Option<f32> {
        self.with_base_prop(prop, |v| match v {
            BasePropRef::Static(pv) => extract_len_px(pv),
            BasePropRef::Owned(pv) => extract_len_px(pv),
        })
        .flatten()
    }

    #[inline]
    pub fn p_top(&self) -> Option<f32> {
        self.base_len(PropId::PaddingTop)
    }
    #[inline]
    pub fn p_right(&self) -> Option<f32> {
        self.base_len(PropId::PaddingRight)
    }
    #[inline]
    pub fn p_bottom(&self) -> Option<f32> {
        self.base_len(PropId::PaddingBottom)
    }
    #[inline]
    pub fn p_left(&self) -> Option<f32> {
        self.base_len(PropId::PaddingLeft)
    }
    #[inline]
    pub fn has_padding(&self) -> bool {
        let m = self.present_mask();
        m.contains(PropId::PaddingTop)
            || m.contains(PropId::PaddingRight)
            || m.contains(PropId::PaddingBottom)
            || m.contains(PropId::PaddingLeft)
    }
    #[inline]
    pub fn resolved_padding(&self) -> [f32; 4] {
        [
            self.p_top().unwrap_or(0.0),
            self.p_right().unwrap_or(0.0),
            self.p_bottom().unwrap_or(0.0),
            self.p_left().unwrap_or(0.0),
        ]
    }

    // --- Margin ---
    #[inline]
    fn base_offset(&self, prop: PropId) -> Option<IssOffset> {
        self.with_base_prop(prop, |v| match v {
            BasePropRef::Static(pv) => extract_offset(pv),
            BasePropRef::Owned(pv) => extract_offset(pv),
        })
        .flatten()
    }

    #[inline]
    pub fn m_top(&self) -> Option<f32> {
        match self.base_offset(PropId::MarginTop) {
            Some(IssOffset::Px(v)) => Some(v),
            _ => None,
        }
    }
    #[inline]
    pub fn m_right(&self) -> Option<f32> {
        match self.base_offset(PropId::MarginRight) {
            Some(IssOffset::Px(v)) => Some(v),
            _ => None,
        }
    }
    #[inline]
    pub fn m_bottom(&self) -> Option<f32> {
        match self.base_offset(PropId::MarginBottom) {
            Some(IssOffset::Px(v)) => Some(v),
            _ => None,
        }
    }
    #[inline]
    pub fn m_left(&self) -> Option<f32> {
        match self.base_offset(PropId::MarginLeft) {
            Some(IssOffset::Px(v)) => Some(v),
            _ => None,
        }
    }
    #[inline]
    pub fn has_margin(&self) -> bool {
        let m = self.present_mask();
        m.contains(PropId::MarginTop)
            || m.contains(PropId::MarginRight)
            || m.contains(PropId::MarginBottom)
            || m.contains(PropId::MarginLeft)
    }
    #[inline]
    pub fn margin_auto_mask(&self) -> u8 {
        let mut mask = 0u8;
        if matches!(self.base_offset(PropId::MarginTop), Some(IssOffset::Auto)) {
            mask |= Sides::<()>::TOP;
        }
        if matches!(self.base_offset(PropId::MarginRight), Some(IssOffset::Auto)) {
            mask |= Sides::<()>::RIGHT;
        }
        if matches!(self.base_offset(PropId::MarginBottom), Some(IssOffset::Auto)) {
            mask |= Sides::<()>::BOTTOM;
        }
        if matches!(self.base_offset(PropId::MarginLeft), Some(IssOffset::Auto)) {
            mask |= Sides::<()>::LEFT;
        }
        mask
    }
    #[inline]
    pub fn resolved_margin(&self) -> [f32; 4] {
        [
            self.m_top().unwrap_or(0.0),
            self.m_right().unwrap_or(0.0),
            self.m_bottom().unwrap_or(0.0),
            self.m_left().unwrap_or(0.0),
        ]
    }

    // --- Sizing ---
    #[inline]
    fn base_size(&self, prop: PropId) -> Option<IssLength> {
        self.with_base_prop(prop, |v| match v {
            BasePropRef::Static(pv) => extract_size(pv),
            BasePropRef::Owned(pv) => extract_size(pv),
        })
        .flatten()
    }

    #[inline]
    pub fn width(&self) -> Option<IssLength> {
        self.base_size(PropId::Width)
    }
    #[inline]
    pub fn height(&self) -> Option<IssLength> {
        self.base_size(PropId::Height)
    }
    #[inline]
    pub fn min_width(&self) -> Option<IssLength> {
        self.base_size(PropId::MinWidth)
    }
    #[inline]
    pub fn max_width(&self) -> Option<IssLength> {
        self.base_size(PropId::MaxWidth)
    }
    #[inline]
    pub fn min_height(&self) -> Option<IssLength> {
        self.base_size(PropId::MinHeight)
    }
    #[inline]
    pub fn max_height(&self) -> Option<IssLength> {
        self.base_size(PropId::MaxHeight)
    }
    #[inline]
    pub fn effective_width(&self) -> Option<IssLength> {
        self.width()
    }
    #[inline]
    pub fn effective_height(&self) -> Option<IssLength> {
        self.height()
    }
    #[inline]
    pub fn effective_min_width(&self) -> Option<IssLength> {
        self.min_width()
    }
    #[inline]
    pub fn effective_max_width(&self) -> Option<IssLength> {
        self.max_width()
    }
    #[inline]
    pub fn effective_min_height(&self) -> Option<IssLength> {
        self.min_height()
    }
    #[inline]
    pub fn effective_max_height(&self) -> Option<IssLength> {
        self.max_height()
    }

    /// Returns `true` when any base rule sets an authored non-`auto` `width` (including
    /// `w-(--var)`, `w-[clamp(...)]`, `w-[calc(...)]`, `w-[50cqw]`, `w-fit`, etc.).
    #[inline]
    pub fn has_authored_base_width(&self) -> bool {
        self.with_base_prop(PropId::Width, |v| match v {
            BasePropRef::Static(PropValue::Width(s)) => !matches!(s, SizeExpr::Auto | SizeExpr::None),
            BasePropRef::Owned(PropValue::Width(s)) => !matches!(s, SizeExpr::Auto | SizeExpr::None),
            _ => false,
        })
        .unwrap_or(false)
    }

    /// Returns `true` when any base rule sets an authored non-`auto` `height`.
    #[inline]
    pub fn has_authored_base_height(&self) -> bool {
        self.with_base_prop(PropId::Height, |v| match v {
            BasePropRef::Static(PropValue::Height(s)) => !matches!(s, SizeExpr::Auto | SizeExpr::None),
            BasePropRef::Owned(PropValue::Height(s)) => !matches!(s, SizeExpr::Auto | SizeExpr::None),
            _ => false,
        })
        .unwrap_or(false)
    }

    /// Returns `true` when any conditional rule (such as `@container:w-*` or `dark:w-*`)
    /// targets `PropId::Width`.
    #[inline]
    pub fn has_conditional_width(&self) -> bool {
        fn check<S: Storage>(data: &StyleSpecData<S>) -> bool {
            data.rules
                .as_ref()
                .iter()
                .any(|r| r.prop == PropId::Width && !r.predicate.is_base())
        }
        match self {
            Self::Static(s) => check(s),
            Self::Owned(o) => check(o),
        }
    }

    /// Returns `true` when any conditional rule (such as `@container:h-*` or `dark:h-*`)
    /// targets `PropId::Height`.
    #[inline]
    pub fn has_conditional_height(&self) -> bool {
        fn check<S: Storage>(data: &StyleSpecData<S>) -> bool {
            data.rules
                .as_ref()
                .iter()
                .any(|r| r.prop == PropId::Height && !r.predicate.is_base())
        }
        match self {
            Self::Static(s) => check(s),
            Self::Owned(o) => check(o),
        }
    }

    // --- Insets ---
    #[inline]
    pub fn pos_top(&self) -> Option<IssOffset> {
        self.base_offset(PropId::InsetTop)
    }
    #[inline]
    pub fn pos_right(&self) -> Option<IssOffset> {
        self.base_offset(PropId::InsetRight)
    }
    #[inline]
    pub fn pos_bottom(&self) -> Option<IssOffset> {
        self.base_offset(PropId::InsetBottom)
    }
    #[inline]
    pub fn pos_left(&self) -> Option<IssOffset> {
        self.base_offset(PropId::InsetLeft)
    }

    // --- Flex & Grid ---
    #[inline]
    pub fn flex_direction(&self) -> Option<FlexDirection> {
        self.with_base_prop(PropId::FlexDirection, |v| match v {
            BasePropRef::Static(PropValue::FlexDirection(x))
            | BasePropRef::Owned(PropValue::FlexDirection(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }
    #[inline]
    pub fn get_flex_wrap(&self) -> Option<FlexWrap> {
        self.with_base_prop(PropId::FlexWrap, |v| match v {
            BasePropRef::Static(PropValue::FlexWrap(x))
            | BasePropRef::Owned(PropValue::FlexWrap(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }
    #[inline]
    pub fn flex_grow(&self) -> Option<f32> {
        self.with_base_prop(PropId::FlexGrow, |v| match v {
            BasePropRef::Static(PropValue::FlexGrow(x))
            | BasePropRef::Owned(PropValue::FlexGrow(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }
    #[inline]
    pub fn is_flex_grow(&self) -> bool {
        self.flex_grow().is_some_and(|g| g > 0.0)
    }
    #[inline]
    pub fn flex_shrink(&self) -> Option<f32> {
        self.with_base_prop(PropId::FlexShrink, |v| match v {
            BasePropRef::Static(PropValue::FlexShrink(x))
            | BasePropRef::Owned(PropValue::FlexShrink(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }
    #[inline]
    pub fn flex_basis(&self) -> Option<IssLength> {
        self.base_size(PropId::FlexBasis)
    }
    #[inline]
    pub fn get_order(&self) -> Option<i32> {
        self.with_base_prop(PropId::Order, |v| match v {
            BasePropRef::Static(PropValue::Order(x)) | BasePropRef::Owned(PropValue::Order(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }
    #[inline]
    pub fn align_items(&self) -> Option<AlignItems> {
        self.with_base_prop(PropId::AlignItems, |v| match v {
            BasePropRef::Static(PropValue::AlignItems(x))
            | BasePropRef::Owned(PropValue::AlignItems(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }
    #[inline]
    pub fn align_self(&self) -> Option<AlignSelf> {
        self.with_base_prop(PropId::AlignSelf, |v| match v {
            BasePropRef::Static(PropValue::AlignSelf(x))
            | BasePropRef::Owned(PropValue::AlignSelf(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }
    #[inline]
    pub fn align_content(&self) -> Option<AlignContent> {
        self.with_base_prop(PropId::AlignContent, |v| match v {
            BasePropRef::Static(PropValue::AlignContent(x))
            | BasePropRef::Owned(PropValue::AlignContent(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }
    #[inline]
    pub fn justify_content(&self) -> Option<JustifyContent> {
        self.with_base_prop(PropId::JustifyContent, |v| match v {
            BasePropRef::Static(PropValue::JustifyContent(x))
            | BasePropRef::Owned(PropValue::JustifyContent(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }
    #[inline]
    pub fn justify_items(&self) -> Option<JustifyItems> {
        self.with_base_prop(PropId::JustifyItems, |v| match v {
            BasePropRef::Static(PropValue::JustifyItems(x))
            | BasePropRef::Owned(PropValue::JustifyItems(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }
    #[inline]
    pub fn justify_self(&self) -> Option<JustifySelf> {
        self.with_base_prop(PropId::JustifySelf, |v| match v {
            BasePropRef::Static(PropValue::JustifySelf(x))
            | BasePropRef::Owned(PropValue::JustifySelf(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }
    #[inline]
    pub fn get_gap_x(&self) -> Option<f32> {
        self.base_len(PropId::GapX)
    }
    #[inline]
    pub fn get_gap_y(&self) -> Option<f32> {
        self.base_len(PropId::GapY)
    }
    #[inline]
    pub fn get_gap(&self) -> Option<f32> {
        self.get_gap_x().or_else(|| self.get_gap_y())
    }
    #[inline]
    pub fn get_space_x(&self) -> Option<f32> {
        self.base_len(PropId::SpaceX)
    }
    #[inline]
    pub fn get_space_y(&self) -> Option<f32> {
        self.base_len(PropId::SpaceY)
    }
    #[inline]
    pub fn get_space_x_reverse(&self) -> bool {
        self.with_base_prop(PropId::SpaceXReverse, |v| match v {
            BasePropRef::Static(PropValue::SpaceXReverse(b))
            | BasePropRef::Owned(PropValue::SpaceXReverse(b)) => *b,
            _ => false,
        })
        .unwrap_or(false)
    }
    #[inline]
    pub fn get_space_y_reverse(&self) -> bool {
        self.with_base_prop(PropId::SpaceYReverse, |v| match v {
            BasePropRef::Static(PropValue::SpaceYReverse(b))
            | BasePropRef::Owned(PropValue::SpaceYReverse(b)) => *b,
            _ => false,
        })
        .unwrap_or(false)
    }
    #[inline]
    pub fn has_flex_grid_item_meta(&self) -> bool {
        let m = self.present_mask();
        m.contains(PropId::FlexGrow)
            || m.contains(PropId::FlexShrink)
            || m.contains(PropId::FlexBasis)
            || m.contains(PropId::AlignSelf)
            || m.contains(PropId::JustifySelf)
            || m.contains(PropId::Order)
            || m.contains(PropId::GridColumnStart)
            || m.contains(PropId::GridColumnEnd)
            || m.contains(PropId::GridRowStart)
            || m.contains(PropId::GridRowEnd)
    }
    #[inline]
    pub fn grid_auto_flow(&self) -> Option<GridAutoFlow> {
        self.with_base_prop(PropId::GridAutoFlow, |v| match v {
            BasePropRef::Static(PropValue::GridAutoFlow(x))
            | BasePropRef::Owned(PropValue::GridAutoFlow(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }
    #[inline]
    pub fn grid_col_start(&self) -> Option<GridLine> {
        self.with_base_prop(PropId::GridColumnStart, |v| match v {
            BasePropRef::Static(PropValue::GridColumnStart(x))
            | BasePropRef::Owned(PropValue::GridColumnStart(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }
    #[inline]
    pub fn grid_col_end(&self) -> Option<GridLine> {
        self.with_base_prop(PropId::GridColumnEnd, |v| match v {
            BasePropRef::Static(PropValue::GridColumnEnd(x))
            | BasePropRef::Owned(PropValue::GridColumnEnd(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }
    #[inline]
    pub fn grid_row_start(&self) -> Option<GridLine> {
        self.with_base_prop(PropId::GridRowStart, |v| match v {
            BasePropRef::Static(PropValue::GridRowStart(x))
            | BasePropRef::Owned(PropValue::GridRowStart(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }
    #[inline]
    pub fn grid_row_end(&self) -> Option<GridLine> {
        self.with_base_prop(PropId::GridRowEnd, |v| match v {
            BasePropRef::Static(PropValue::GridRowEnd(x))
            | BasePropRef::Owned(PropValue::GridRowEnd(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    // --- Colors, Backgrounds, Borders, Radius, Shadows, Rings, Outlines ---
    #[inline]
    fn base_color(&self, prop: PropId) -> Option<IssColor> {
        self.with_base_prop(prop, |v| match v {
            BasePropRef::Static(pv) => extract_color(pv),
            BasePropRef::Owned(pv) => extract_color(pv),
        })
        .flatten()
    }

    #[inline]
    pub fn get_bg(&self) -> Option<IssColor> {
        self.base_color(PropId::BackgroundColor)
    }

    /// `(light, dark)` branches of a CSS Color 5 `light-dark()` value authored on the base
    /// (unconditional) declaration of a color property (`background-color`, `color`,
    /// `border-*-color`, divide color).
    #[inline]
    pub fn get_light_dark_color(&self, prop: PropId) -> Option<(IssColor, IssColor)> {
        self.with_base_prop(prop, |v| match v {
            BasePropRef::Static(pv) => color_expr_of(pv).and_then(ColorExpr::light_dark_pair),
            BasePropRef::Owned(pv) => color_expr_of(pv).and_then(ColorExpr::light_dark_pair),
        })
        .flatten()
    }

    /// Alpha multiplier of a `currentColor` value with an opacity modifier (`bg-current/25`,
    /// `border-current/40`) authored on the base declaration of a color property.
    #[inline]
    pub fn get_current_color_alpha(&self, prop: PropId) -> Option<f32> {
        fn alpha_of<S: Storage>(pv: &PropValue<S>) -> Option<f32> {
            match color_expr_of(pv)? {
                ColorExpr::CurrentColor {
                    alpha: Some(crate::values::AlphaMod::Fixed(a)),
                } => Some(*a),
                _ => None,
            }
        }
        self.with_base_prop(prop, |v| match v {
            BasePropRef::Static(pv) => alpha_of(pv),
            BasePropRef::Owned(pv) => alpha_of(pv),
        })
        .flatten()
    }

    #[inline]
    pub fn bg_color_keyword(&self) -> Option<BgColorKeyword> {
        self.with_base_prop(PropId::BackgroundColor, |v| match v {
            BasePropRef::Static(PropValue::BackgroundColor(ColorExpr::CurrentColor { .. }))
            | BasePropRef::Owned(PropValue::BackgroundColor(ColorExpr::CurrentColor { .. })) => {
                Some(BgColorKeyword::Current)
            }
            BasePropRef::Static(PropValue::BackgroundColor(ColorExpr::Inherit))
            | BasePropRef::Owned(PropValue::BackgroundColor(ColorExpr::Inherit)) => {
                Some(BgColorKeyword::Inherit)
            }
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn resolved_bg(&self, current_color: Option<IssColor>) -> Option<IssColor> {
        if let Some(c) = self.get_bg() {
            return Some(c);
        }
        match self.bg_color_keyword() {
            Some(BgColorKeyword::Current) => current_color.or_else(|| self.get_text_color()),
            _ => None,
        }
    }

    #[inline]
    pub fn get_text_color(&self) -> Option<IssColor> {
        self.base_color(PropId::Color)
    }

    #[inline]
    pub fn text_color_keyword(&self) -> Option<TextColorKeyword> {
        self.with_base_prop(PropId::Color, |v| match v {
            BasePropRef::Static(PropValue::Color(ColorExpr::CurrentColor { .. }))
            | BasePropRef::Owned(PropValue::Color(ColorExpr::CurrentColor { .. })) => {
                Some(TextColorKeyword::Current)
            }
            BasePropRef::Static(PropValue::Color(ColorExpr::Inherit))
            | BasePropRef::Owned(PropValue::Color(ColorExpr::Inherit)) => {
                Some(TextColorKeyword::Inherit)
            }
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn resolved_text_color(&self, inherited: Option<IssColor>) -> Option<IssColor> {
        self.get_text_color().or(inherited)
    }

    #[inline]
    pub fn bg_clip(&self) -> Option<BgClip> {
        self.with_base_prop(PropId::BackgroundClip, |v| match v {
            BasePropRef::Static(PropValue::BackgroundClip(c)) => Some(*c),
            BasePropRef::Owned(PropValue::BackgroundClip(c)) => Some(*c),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_bg_repeat(&self) -> Option<BgRepeat> {
        self.with_base_prop(PropId::BackgroundImage, |v| match v {
            BasePropRef::Static(PropValue::BackgroundImage(decl)) => {
                decl.modifiers.as_ref().and_then(|m| m.repeat)
            }
            BasePropRef::Owned(PropValue::BackgroundImage(decl)) => {
                decl.modifiers.as_ref().and_then(|m| m.repeat)
            }
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn bg_attachment(&self) -> Option<BgAttachment> {
        self.with_base_prop(PropId::BackgroundImage, |v| match v {
            BasePropRef::Static(PropValue::BackgroundImage(decl)) => {
                decl.modifiers.as_ref().and_then(|m| m.attachment)
            }
            BasePropRef::Owned(PropValue::BackgroundImage(decl)) => {
                decl.modifiers.as_ref().and_then(|m| m.attachment)
            }
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_bg_size(&self) -> Option<BgSize> {
        self.with_base_prop(PropId::BackgroundImage, |v| match v {
            BasePropRef::Static(PropValue::BackgroundImage(decl)) => {
                decl.modifiers.as_ref().and_then(|m| m.size)
            }
            BasePropRef::Owned(PropValue::BackgroundImage(decl)) => {
                decl.modifiers.as_ref().and_then(|m| m.size)
            }
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn bg_blend_mode(&self) -> Option<BgBlendMode> {
        self.with_base_prop(PropId::BackgroundImage, |v| match v {
            BasePropRef::Static(PropValue::BackgroundImage(decl)) => {
                decl.modifiers.as_ref().and_then(|m| m.blend)
            }
            BasePropRef::Owned(PropValue::BackgroundImage(decl)) => {
                decl.modifiers.as_ref().and_then(|m| m.blend)
            }
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn mix_blend_mode(&self) -> Option<MixBlendMode> {
        self.with_base_prop(PropId::MixBlendMode, |v| match v {
            BasePropRef::Static(PropValue::MixBlendMode(x))
            | BasePropRef::Owned(PropValue::MixBlendMode(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_opacity(&self) -> Option<f32> {
        self.with_base_prop(PropId::Opacity, |v| match v {
            BasePropRef::Static(PropValue::Opacity(x))
            | BasePropRef::Owned(PropValue::Opacity(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    // --- Borders ---
    #[inline]
    pub fn border_top_width(&self) -> Option<f32> {
        self.base_len(PropId::BorderTopWidth)
    }
    #[inline]
    pub fn border_right_width(&self) -> Option<f32> {
        self.base_len(PropId::BorderRightWidth)
    }
    #[inline]
    pub fn border_bottom_width(&self) -> Option<f32> {
        self.base_len(PropId::BorderBottomWidth)
    }
    #[inline]
    pub fn border_left_width(&self) -> Option<f32> {
        self.base_len(PropId::BorderLeftWidth)
    }

    #[inline]
    pub fn resolved_border_widths(&self) -> [f32; 4] {
        [
            self.border_top_width().unwrap_or(0.0),
            self.border_right_width().unwrap_or(0.0),
            self.border_bottom_width().unwrap_or(0.0),
            self.border_left_width().unwrap_or(0.0),
        ]
    }

    #[inline]
    pub fn effective_border_widths(&self) -> [f32; 4] {
        let styles = self.border_styles().sides();
        let mut widths = self.resolved_border_widths();
        for i in 0..4 {
            if styles[i].is_none_or_hidden() {
                widths[i] = 0.0;
            }
        }
        widths
    }

    #[inline]
    pub fn has_border(&self) -> bool {
        self.effective_border_widths().iter().any(|&w| w > 0.0)
    }

    #[inline]
    pub fn uniform_border_width(&self) -> Option<f32> {
        let [t, r, b, l] = self.effective_border_widths();
        if (t - r).abs() < 1e-4 && (t - b).abs() < 1e-4 && (t - l).abs() < 1e-4 {
            Some(t)
        } else {
            None
        }
    }

    #[inline]
    pub fn has_per_side_border(&self) -> bool {
        let [t, r, b, l] = self.resolved_border_widths();
        if !((t - r).abs() < 1e-4 && (t - b).abs() < 1e-4 && (t - l).abs() < 1e-4) {
            return true;
        }
        // Also detect conditional per-side border rules (e.g. `hover:border-s-4`, `rtl:border-e-2`).
        fn cond_per_side<S: Storage>(data: &StyleSpecData<S>) -> bool {
            let mut side_mask = 0u8;
            let mut has_cond = false;
            for r in data.rules.as_ref() {
                if r.predicate.is_base() {
                    continue;
                }
                match r.prop {
                    PropId::BorderTopWidth => { side_mask |= 1; has_cond = true; }
                    PropId::BorderRightWidth => { side_mask |= 2; has_cond = true; }
                    PropId::BorderBottomWidth => { side_mask |= 4; has_cond = true; }
                    PropId::BorderLeftWidth => { side_mask |= 8; has_cond = true; }
                    _ => {}
                }
            }
            has_cond && side_mask != 0b1111
        }
        match self {
            Self::Static(s) => cond_per_side(s),
            Self::Owned(o) => cond_per_side(o),
        }
    }

    #[inline]
    pub fn border_style(&self) -> Option<BorderStyle> {
        self.with_base_prop(PropId::BorderStyle, |v| match v {
            BasePropRef::Static(PropValue::BorderStyle(x))
            | BasePropRef::Owned(PropValue::BorderStyle(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn border_styles(&self) -> BorderStyles {
        let base = self.border_style().unwrap_or(BorderStyle::Solid);
        let side_prop = |id: PropId| -> Option<BorderStyle> {
            self.with_base_prop(id, |v| match v {
                BasePropRef::Static(
                    PropValue::BorderTopStyle(x)
                    | PropValue::BorderRightStyle(x)
                    | PropValue::BorderBottomStyle(x)
                    | PropValue::BorderLeftStyle(x),
                )
                | BasePropRef::Owned(
                    PropValue::BorderTopStyle(x)
                    | PropValue::BorderRightStyle(x)
                    | PropValue::BorderBottomStyle(x)
                    | PropValue::BorderLeftStyle(x),
                ) => Some(*x),
                _ => None,
            })
            .flatten()
        };
        BorderStyles::from_sides([
            side_prop(PropId::BorderTopStyle).unwrap_or(base),
            side_prop(PropId::BorderRightStyle).unwrap_or(base),
            side_prop(PropId::BorderBottomStyle).unwrap_or(base),
            side_prop(PropId::BorderLeftStyle).unwrap_or(base),
        ])
    }

    #[inline]
    pub fn border_side_colors(&self) -> [Option<IssColor>; 4] {
        [
            self.base_color(PropId::BorderTopColor),
            self.base_color(PropId::BorderRightColor),
            self.base_color(PropId::BorderBottomColor),
            self.base_color(PropId::BorderLeftColor),
        ]
    }

    #[inline]
    pub fn get_border_color(&self) -> Option<IssColor> {
        let [t, r, b, l] = self.border_side_colors();
        if r.is_some() && r == b && b == l {
            return r;
        }
        t.or(r).or(b).or(l)
    }

    #[inline]
    pub fn resolved_border_side_colors(&self) -> [IssColor; 4] {
        let c = self.compute_default().surface.border_colors;
        [c.top, c.right, c.bottom, c.left]
    }

    #[inline]
    pub fn has_per_side_border_color(&self) -> bool {
        let [t, r, b, l] = self.border_side_colors();
        !(t == r && t == b && t == l)
    }

    #[inline]
    pub fn border_color_keyword(&self) -> Option<BorderColorKeyword> {
        self.with_base_prop(PropId::BorderTopColor, |v| match v {
            BasePropRef::Static(PropValue::BorderTopColor(ColorExpr::CurrentColor { .. }))
            | BasePropRef::Owned(PropValue::BorderTopColor(ColorExpr::CurrentColor { .. })) => {
                Some(BorderColorKeyword::Current)
            }
            BasePropRef::Static(PropValue::BorderTopColor(ColorExpr::Inherit))
            | BasePropRef::Owned(PropValue::BorderTopColor(ColorExpr::Inherit)) => {
                Some(BorderColorKeyword::Inherit)
            }
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn resolved_border_color(&self, current_color: Option<IssColor>) -> Option<IssColor> {
        if let Some(c) = self.get_border_color() {
            return Some(c);
        }
        if matches!(self.border_color_keyword(), Some(BorderColorKeyword::Current)) {
            return current_color.or_else(|| self.get_text_color());
        }
        None
    }

    // --- Border Radius ---
    #[inline]
    fn base_radius_raw(&self, prop: PropId) -> f32 {
        self.with_base_prop(prop, |v| match v {
            BasePropRef::Static(pv) => extract_radius_authored(pv),
            BasePropRef::Owned(pv) => extract_radius_authored(pv),
        })
        .unwrap_or(0.0)
    }

    #[inline]
    pub fn authored_border_radius(&self) -> AuthoredCorners {
        AuthoredCorners::from_raw_authored([
            self.base_radius_raw(PropId::BorderTopLeftRadius),
            self.base_radius_raw(PropId::BorderTopRightRadius),
            self.base_radius_raw(PropId::BorderBottomRightRadius),
            self.base_radius_raw(PropId::BorderBottomLeftRadius),
        ])
    }

    #[inline]
    pub fn has_border_radius(&self) -> bool {
        let m = self.present_mask();
        if !m.contains(PropId::BorderTopLeftRadius)
            && !m.contains(PropId::BorderTopRightRadius)
            && !m.contains(PropId::BorderBottomRightRadius)
            && !m.contains(PropId::BorderBottomLeftRadius)
        {
            return false;
        }
        let raw = self.authored_border_radius().as_authored_raw();
        raw.iter().any(|&v| v > 0.0) || self.has_percent_border_radius()
    }

    /// Returns `true` if any base `background-image` gradient stop uses `currentColor` (`from-current`/`via-current`/`to-current`).
    pub fn has_bg_image_current_color(&self) -> bool {
        if !self.prop_mask().contains(PropId::BackgroundImage) {
            return false;
        }
        fn check<S: Storage>(data: &StyleSpecData<S>) -> bool {
            let stop_is_cur = |s: &crate::values::GradientStopSpec<S>| {
                matches!(s.color, ColorExpr::CurrentColor { .. })
            };
            data.rules.as_ref().iter().any(|r| {
                r.prop == PropId::BackgroundImage
                    && r.predicate.is_base()
                    && match &r.value {
                        PropValue::BackgroundImage(decl) => match &decl.source {
                            crate::values::BgImageSource::Slots { slots, .. } => {
                                let via_cur = match &slots.via {
                                    crate::values::ViaSlot::Set(s) => stop_is_cur(s),
                                    _ => false,
                                };
                                slots.from.as_ref().is_some_and(stop_is_cur)
                                    || via_cur
                                    || slots.to.as_ref().is_some_and(stop_is_cur)
                            }
                            crate::values::BgImageSource::Explicit(layers) => {
                                layers.as_ref().iter().any(|l| match &l.source {
                                    crate::values::PaintImageSpec::Gradient(g) => {
                                        g.stops.as_ref().iter().any(stop_is_cur)
                                    }
                                    _ => false,
                                })
                            }
                            _ => false,
                        },
                        _ => false,
                    }
            })
        }
        match self {
            Self::Static(s) => check(s),
            Self::Owned(o) => check(o),
        }
    }

    #[inline]
    pub fn resolve_border_radius(&self, w: f32, h: f32) -> ResolvedCorners {
        self.authored_border_radius().resolve(w, h)
    }

    // --- Shadow, Ring, Outline ---
    #[inline]
    pub fn shadow(&self) -> Option<ShadowPreset> {
        self.with_base_prop(PropId::BoxShadow, |v| match v {
            BasePropRef::Static(PropValue::BoxShadow(BoxShadowDecl::None))
            | BasePropRef::Owned(PropValue::BoxShadow(BoxShadowDecl::None)) => {
                Some(ShadowPreset::None)
            }
            BasePropRef::Static(PropValue::BoxShadow(BoxShadowDecl::Slots { slots, .. })) => {
                slots.outer_preset
            }
            BasePropRef::Owned(PropValue::BoxShadow(BoxShadowDecl::Slots { slots, .. })) => {
                slots.outer_preset
            }
            _ => None,
        })
        .flatten()
    }

    fn has_non_plain_shadow(&self) -> bool {
        self.with_base_prop(PropId::BoxShadow, |v| match v {
            BasePropRef::Static(PropValue::BoxShadow(d)) => !is_plain_shadow_decl(d),
            BasePropRef::Owned(PropValue::BoxShadow(d)) => !is_plain_shadow_decl(d),
            _ => false,
        })
        .unwrap_or(false)
    }

    #[inline]
    pub fn ring_width(&self) -> Option<f32> {
        self.with_base_prop(PropId::Ring, |v| match v {
            BasePropRef::Static(PropValue::Ring(r)) => r.width.as_ref().and_then(eval_len_px),
            BasePropRef::Owned(PropValue::Ring(r)) => r.width.as_ref().and_then(eval_len_px),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_ring_color(&self) -> Option<IssColor> {
        self.with_base_prop(PropId::Ring, |v| match v {
            BasePropRef::Static(PropValue::Ring(r)) => r.color.as_ref().and_then(eval_color_literal),
            BasePropRef::Owned(PropValue::Ring(r)) => r.color.as_ref().and_then(eval_color_literal),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn resolved_ring_color(&self) -> IssColor {
        self.get_ring_color()
            .or_else(|| self.get_text_color())
            .unwrap_or(DEFAULT_RING_COLOR)
    }

    #[inline]
    pub fn outline_width(&self) -> Option<f32> {
        self.base_len(PropId::OutlineWidth)
    }
    #[inline]
    pub fn get_outline_offset(&self) -> Option<f32> {
        self.base_len(PropId::OutlineOffset)
    }
    #[inline]
    pub fn outline_style(&self) -> Option<OutlineStyle> {
        self.with_base_prop(PropId::OutlineStyle, |v| match v {
            BasePropRef::Static(PropValue::OutlineStyle(x))
            | BasePropRef::Owned(PropValue::OutlineStyle(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }
    #[inline]
    pub fn get_outline_color(&self) -> Option<OutlineColor> {
        self.with_base_prop(PropId::OutlineColor, |v| match v {
            BasePropRef::Static(PropValue::OutlineColor(ce)) => match ce {
                ColorExpr::CurrentColor { .. } => Some(OutlineColor::Current),
                ColorExpr::Inherit => Some(OutlineColor::Inherit),
                other => eval_color_literal(other).map(OutlineColor::Color),
            },
            BasePropRef::Owned(PropValue::OutlineColor(ce)) => match ce {
                ColorExpr::CurrentColor { .. } => Some(OutlineColor::Current),
                ColorExpr::Inherit => Some(OutlineColor::Inherit),
                other => eval_color_literal(other).map(OutlineColor::Color),
            },
            _ => None,
        })
        .flatten()
    }

    // --- Typography ---
    #[inline]
    pub fn font_size(&self) -> Option<f32> {
        self.base_len(PropId::FontSize)
    }

    #[inline]
    pub fn line_height(&self) -> Option<LineHeight> {
        self.with_base_prop(PropId::LineHeight, |v| match v {
            BasePropRef::Static(PropValue::LineHeight(lh)) => eval_lh(lh),
            BasePropRef::Owned(PropValue::LineHeight(lh)) => eval_lh(lh),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn resolved_line_height(&self) -> Option<LineHeight> {
        self.line_height()
    }

    #[inline]
    pub fn font_weight(&self) -> Option<FontWeight> {
        self.with_base_prop(PropId::FontWeight, |v| match v {
            BasePropRef::Static(PropValue::FontWeight(x))
            | BasePropRef::Owned(PropValue::FontWeight(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn font_style(&self) -> Option<FontStyle> {
        self.with_base_prop(PropId::FontStyle, |v| match v {
            BasePropRef::Static(PropValue::FontStyle(x))
            | BasePropRef::Owned(PropValue::FontStyle(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn font_family(&self) -> Option<FontFamily> {
        self.with_base_prop(PropId::FontFamily, |v| match v {
            BasePropRef::Static(PropValue::FontFamily(fl)) => fl.0.first().and_then(|e| match e {
                FontFamilyEntrySpec::Sans => Some(FontFamily::Sans),
                FontFamilyEntrySpec::Serif => Some(FontFamily::Serif),
                FontFamilyEntrySpec::Mono => Some(FontFamily::Mono),
                FontFamilyEntrySpec::Named(_) => None,
            }),
            BasePropRef::Owned(PropValue::FontFamily(fl)) => fl.0.first().and_then(|e| match e {
                FontFamilyEntrySpec::Sans => Some(FontFamily::Sans),
                FontFamilyEntrySpec::Serif => Some(FontFamily::Serif),
                FontFamilyEntrySpec::Mono => Some(FontFamily::Mono),
                FontFamilyEntrySpec::Named(_) => None,
            }),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_font_family_custom(&self) -> Option<&str> {
        if !self.present_mask().contains(PropId::FontFamily) {
            return None;
        }
        match self {
            Self::Static(s) => match find_base_rule(s.rules, PropId::FontFamily) {
                Some(PropValue::FontFamily(fl)) => fl.0.iter().find_map(|e| match e {
                    FontFamilyEntrySpec::Named(n) => Some(*n),
                    _ => None,
                }),
                _ => None,
            },
            Self::Owned(o) => match find_base_rule(&o.rules, PropId::FontFamily) {
                Some(PropValue::FontFamily(fl)) => fl.0.iter().find_map(|e| match e {
                    FontFamilyEntrySpec::Named(n) => Some(n.as_ref()),
                    _ => None,
                }),
                _ => None,
            },
        }
    }

    #[inline]
    pub fn text_align(&self) -> Option<TextAlign> {
        self.with_base_prop(PropId::TextAlign, |v| match v {
            BasePropRef::Static(PropValue::TextAlign(x))
            | BasePropRef::Owned(PropValue::TextAlign(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn white_space(&self) -> Option<WhiteSpace> {
        self.with_base_prop(PropId::WhiteSpace, |v| match v {
            BasePropRef::Static(PropValue::WhiteSpace(x))
            | BasePropRef::Owned(PropValue::WhiteSpace(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn text_overflow(&self) -> Option<TextOverflow> {
        self.with_base_prop(PropId::TextOverflow, |v| match v {
            BasePropRef::Static(PropValue::TextOverflow(x))
            | BasePropRef::Owned(PropValue::TextOverflow(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_truncate(&self) -> bool {
        matches!(self.text_overflow(), Some(TextOverflow::Ellipsis))
            && matches!(self.white_space(), Some(WhiteSpace::Nowrap))
            && self.is_clipped()
    }

    #[inline]
    pub fn text_transform(&self) -> Option<TextTransform> {
        self.with_base_prop(PropId::TextTransform, |v| match v {
            BasePropRef::Static(PropValue::TextTransform(x))
            | BasePropRef::Owned(PropValue::TextTransform(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_text_wrap(&self) -> Option<TextWrap> {
        self.with_base_prop(PropId::TextWrap, |v| match v {
            BasePropRef::Static(PropValue::TextWrap(x))
            | BasePropRef::Owned(PropValue::TextWrap(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn word_break(&self) -> Option<WordBreak> {
        self.with_base_prop(PropId::WordBreak, |v| match v {
            BasePropRef::Static(PropValue::WordBreak(x))
            | BasePropRef::Owned(PropValue::WordBreak(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn overflow_wrap(&self) -> Option<OverflowWrap> {
        self.with_base_prop(PropId::OverflowWrap, |v| match v {
            BasePropRef::Static(PropValue::OverflowWrap(x))
            | BasePropRef::Owned(PropValue::OverflowWrap(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn hyphens(&self) -> Option<Hyphens> {
        self.with_base_prop(PropId::Hyphens, |v| match v {
            BasePropRef::Static(PropValue::Hyphens(x))
            | BasePropRef::Owned(PropValue::Hyphens(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn vertical_align(&self) -> Option<VerticalAlign> {
        self.with_base_prop(PropId::VerticalAlign, |v| match v {
            BasePropRef::Static(PropValue::VerticalAlign(x))
            | BasePropRef::Owned(PropValue::VerticalAlign(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_line_clamp(&self) -> Option<LineClamp> {
        self.with_base_prop(PropId::LineClamp, |v| match v {
            BasePropRef::Static(PropValue::LineClamp(x))
            | BasePropRef::Owned(PropValue::LineClamp(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn font_smoothing(&self) -> Option<FontSmoothing> {
        self.with_base_prop(PropId::FontSmoothing, |v| match v {
            BasePropRef::Static(PropValue::FontSmoothing(x))
            | BasePropRef::Owned(PropValue::FontSmoothing(x)) => *x,
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn font_stretch(&self) -> Option<FontStretch> {
        self.with_base_prop(PropId::FontStretch, |v| match v {
            BasePropRef::Static(PropValue::FontStretch(x))
            | BasePropRef::Owned(PropValue::FontStretch(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn font_variant_numeric(&self) -> Option<FontVariantNumeric> {
        self.with_base_prop(PropId::FontVariantNumeric, |v| match v {
            BasePropRef::Static(PropValue::FontVariantNumeric(x))
            | BasePropRef::Owned(PropValue::FontVariantNumeric(x)) => Some(x.resolved()),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn text_decoration_line(&self) -> Option<TextDecorationLine> {
        self.with_base_prop(PropId::TextDecorationLine, |v| match v {
            BasePropRef::Static(PropValue::TextDecorationLine(x))
            | BasePropRef::Owned(PropValue::TextDecorationLine(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn text_decoration_style(&self) -> Option<TextDecorationStyle> {
        self.with_base_prop(PropId::TextDecorationStyle, |v| match v {
            BasePropRef::Static(PropValue::TextDecorationStyle(x))
            | BasePropRef::Owned(PropValue::TextDecorationStyle(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn text_decoration_thickness(&self) -> Option<TextDecorationThickness> {
        self.with_base_prop(PropId::TextDecorationThickness, |v| match v {
            BasePropRef::Static(PropValue::TextDecorationThickness(x))
            | BasePropRef::Owned(PropValue::TextDecorationThickness(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn text_underline_offset(&self) -> Option<TextUnderlineOffset> {
        self.with_base_prop(PropId::TextUnderlineOffset, |v| match v {
            BasePropRef::Static(PropValue::TextUnderlineOffset(x))
            | BasePropRef::Owned(PropValue::TextUnderlineOffset(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn text_decoration_skip_ink(&self) -> Option<TextDecorationSkipInk> {
        self.with_base_prop(PropId::TextDecorationSkipInk, |v| match v {
            BasePropRef::Static(PropValue::TextDecorationSkipInk(x))
            | BasePropRef::Owned(PropValue::TextDecorationSkipInk(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn word_spacing_spec(&self) -> Option<crate::LetterSpacing> {
        self.with_base_prop(PropId::WordSpacing, |v| match v {
            BasePropRef::Static(PropValue::WordSpacing(l)) => match l {
                LengthExpr::Em(v) => Some(crate::LetterSpacing::Em(*v)),
                LengthExpr::Px(v) => Some(crate::LetterSpacing::Px(*v)),
                LengthExpr::Rem(v) => Some(crate::LetterSpacing::Px(*v * 16.0)),
                _ => None,
            },
            BasePropRef::Owned(PropValue::WordSpacing(l)) => match l {
                LengthExpr::Em(v) => Some(crate::LetterSpacing::Em(*v)),
                LengthExpr::Px(v) => Some(crate::LetterSpacing::Px(*v)),
                LengthExpr::Rem(v) => Some(crate::LetterSpacing::Px(*v * 16.0)),
                _ => None,
            },
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_content_str(&self) -> Option<&str> {
        if !self.present_mask().contains(PropId::Content) {
            return None;
        }
        match self {
            Self::Static(s) => match find_base_rule(s.rules, PropId::Content) {
                Some(PropValue::Content(ContentSpec::Text(t))) => Some(*t),
                _ => None,
            },
            Self::Owned(o) => match find_base_rule(&o.rules, PropId::Content) {
                Some(PropValue::Content(ContentSpec::Text(t))) => Some(t.as_ref()),
                _ => None,
            },
        }
    }

    // --- Interactivity, Motion, SVG, Tables ---
    #[inline]
    pub fn cursor(&self) -> Option<Cursor> {
        self.with_base_prop(PropId::Cursor, |v| match v {
            BasePropRef::Static(PropValue::Cursor(CursorSpec::Keyword(c)))
            | BasePropRef::Owned(PropValue::Cursor(CursorSpec::Keyword(c))) => Some(*c),
            BasePropRef::Static(PropValue::Cursor(CursorSpec::Url { fallback, .. }))
            | BasePropRef::Owned(PropValue::Cursor(CursorSpec::Url { fallback, .. })) => {
                Some(*fallback)
            }
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn pointer_events(&self) -> Option<PointerEvents> {
        self.with_base_prop(PropId::PointerEvents, |v| match v {
            BasePropRef::Static(PropValue::PointerEvents(x))
            | BasePropRef::Owned(PropValue::PointerEvents(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn user_select(&self) -> Option<UserSelect> {
        self.with_base_prop(PropId::UserSelect, |v| match v {
            BasePropRef::Static(PropValue::UserSelect(x))
            | BasePropRef::Owned(PropValue::UserSelect(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_resize(&self) -> Option<Resize> {
        self.with_base_prop(PropId::Resize, |v| match v {
            BasePropRef::Static(PropValue::Resize(x))
            | BasePropRef::Owned(PropValue::Resize(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn touch_action(&self) -> Option<TouchAction> {
        self.with_base_prop(PropId::TouchAction, |v| match v {
            BasePropRef::Static(PropValue::TouchAction(x))
            | BasePropRef::Owned(PropValue::TouchAction(x)) => Some(x.resolved()),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn appearance(&self) -> Option<Appearance> {
        self.with_base_prop(PropId::Appearance, |v| match v {
            BasePropRef::Static(PropValue::Appearance(x))
            | BasePropRef::Owned(PropValue::Appearance(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn color_scheme(&self) -> Option<ColorScheme> {
        self.with_base_prop(PropId::ColorScheme, |v| match v {
            BasePropRef::Static(PropValue::ColorScheme(x))
            | BasePropRef::Owned(PropValue::ColorScheme(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn forced_color_adjust(&self) -> Option<ForcedColorAdjust> {
        self.with_base_prop(PropId::ForcedColorAdjust, |v| match v {
            BasePropRef::Static(PropValue::ForcedColorAdjust(x))
            | BasePropRef::Owned(PropValue::ForcedColorAdjust(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn field_sizing(&self) -> Option<FieldSizing> {
        self.with_base_prop(PropId::FieldSizing, |v| match v {
            BasePropRef::Static(PropValue::FieldSizing(x))
            | BasePropRef::Owned(PropValue::FieldSizing(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn is_sr_only(&self) -> bool {
        self.with_base_prop(PropId::SrOnly, |v| match v {
            BasePropRef::Static(PropValue::SrOnly(b))
            | BasePropRef::Owned(PropValue::SrOnly(b)) => *b,
            _ => false,
        })
        .unwrap_or(false)
    }

    #[inline]
    pub fn accent_color(&self) -> Option<AccentColor> {
        self.with_base_prop(PropId::AccentColor, |v| match v {
            BasePropRef::Static(PropValue::AccentColor(c)) => match c {
                ColorOrAuto::Auto => Some(AccentColor::Auto),
                ColorOrAuto::Color(ColorExpr::Inherit) => Some(AccentColor::Inherit),
                ColorOrAuto::Color(ColorExpr::CurrentColor { .. }) => Some(AccentColor::Current),
                ColorOrAuto::Color(ce) => eval_color_literal(ce).map(AccentColor::Color),
            },
            BasePropRef::Owned(PropValue::AccentColor(c)) => match c {
                ColorOrAuto::Auto => Some(AccentColor::Auto),
                ColorOrAuto::Color(ColorExpr::Inherit) => Some(AccentColor::Inherit),
                ColorOrAuto::Color(ColorExpr::CurrentColor { .. }) => Some(AccentColor::Current),
                ColorOrAuto::Color(ce) => eval_color_literal(ce).map(AccentColor::Color),
            },
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn caret_color(&self) -> Option<CaretColor> {
        self.with_base_prop(PropId::CaretColor, |v| match v {
            BasePropRef::Static(PropValue::CaretColor(c)) => match c {
                ColorOrAuto::Auto => Some(CaretColor::Auto),
                ColorOrAuto::Color(ColorExpr::Inherit) => Some(CaretColor::Inherit),
                ColorOrAuto::Color(ColorExpr::CurrentColor { .. }) => Some(CaretColor::Current),
                ColorOrAuto::Color(ce) => eval_color_literal(ce).map(CaretColor::Color),
            },
            BasePropRef::Owned(PropValue::CaretColor(c)) => match c {
                ColorOrAuto::Auto => Some(CaretColor::Auto),
                ColorOrAuto::Color(ColorExpr::Inherit) => Some(CaretColor::Inherit),
                ColorOrAuto::Color(ColorExpr::CurrentColor { .. }) => Some(CaretColor::Current),
                ColorOrAuto::Color(ce) => eval_color_literal(ce).map(CaretColor::Color),
            },
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn scrollbar_width(&self) -> Option<ScrollbarWidth> {
        self.with_base_prop(PropId::ScrollbarWidth, |v| match v {
            BasePropRef::Static(PropValue::ScrollbarWidth(x))
            | BasePropRef::Owned(PropValue::ScrollbarWidth(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn scrollbar_gutter(&self) -> Option<ScrollbarGutter> {
        self.with_base_prop(PropId::ScrollbarGutter, |v| match v {
            BasePropRef::Static(PropValue::ScrollbarGutter(x))
            | BasePropRef::Owned(PropValue::ScrollbarGutter(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn scroll_behavior(&self) -> Option<ScrollBehavior> {
        self.with_base_prop(PropId::ScrollBehavior, |v| match v {
            BasePropRef::Static(PropValue::ScrollBehavior(x))
            | BasePropRef::Owned(PropValue::ScrollBehavior(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn scroll_snap_type(&self) -> Option<ScrollSnapType> {
        self.with_base_prop(PropId::ScrollSnapType, |v| match v {
            BasePropRef::Static(PropValue::ScrollSnapType(x))
            | BasePropRef::Owned(PropValue::ScrollSnapType(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn scroll_snap_strictness(&self) -> Option<ScrollSnapStrictness> {
        self.with_base_prop(PropId::ScrollSnapStrictness, |v| match v {
            BasePropRef::Static(PropValue::ScrollSnapStrictness(x))
            | BasePropRef::Owned(PropValue::ScrollSnapStrictness(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn scroll_snap_align(&self) -> Option<ScrollSnapAlign> {
        self.with_base_prop(PropId::ScrollSnapAlign, |v| match v {
            BasePropRef::Static(PropValue::ScrollSnapAlign(x))
            | BasePropRef::Owned(PropValue::ScrollSnapAlign(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn scroll_snap_stop(&self) -> Option<ScrollSnapStop> {
        self.with_base_prop(PropId::ScrollSnapStop, |v| match v {
            BasePropRef::Static(PropValue::ScrollSnapStop(x))
            | BasePropRef::Owned(PropValue::ScrollSnapStop(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn will_change(&self) -> Option<WillChange> {
        self.with_base_prop(PropId::CompositorHint, |v| match v {
            BasePropRef::Static(PropValue::CompositorHint(h))
            | BasePropRef::Owned(PropValue::CompositorHint(h)) => {
                if (h.0 & CompositorHint::WILL_CHANGE_TRANSFORM.0) != 0 {
                    Some(WillChange::Transform)
                } else if (h.0 & CompositorHint::WILL_CHANGE_SCROLL.0) != 0 {
                    Some(WillChange::Scroll)
                } else if (h.0 & CompositorHint::WILL_CHANGE_CONTENTS.0) != 0 {
                    Some(WillChange::Contents)
                } else {
                    Some(WillChange::Auto)
                }
            }
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn svg_fill(&self) -> Option<SvgPaint> {
        self.with_base_prop(PropId::SvgFill, |v| match v {
            BasePropRef::Static(PropValue::SvgFill(x)) => eval_svg_paint(x),
            BasePropRef::Owned(PropValue::SvgFill(x)) => eval_svg_paint(x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn svg_stroke(&self) -> Option<SvgPaint> {
        self.with_base_prop(PropId::SvgStroke, |v| match v {
            BasePropRef::Static(PropValue::SvgStroke(x)) => eval_svg_paint(x),
            BasePropRef::Owned(PropValue::SvgStroke(x)) => eval_svg_paint(x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn svg_stroke_width(&self) -> Option<f32> {
        self.with_base_prop(PropId::SvgStrokeWidth, |v| match v {
            BasePropRef::Static(PropValue::SvgStrokeWidth(Some(l))) => eval_len_px(l),
            BasePropRef::Owned(PropValue::SvgStrokeWidth(Some(l))) => eval_len_px(l),
            _ => None,
        }).flatten()
    }

    #[inline]
    pub fn get_border_collapse(&self) -> Option<BorderCollapse> {
        self.with_base_prop(PropId::BorderCollapse, |v| match v {
            BasePropRef::Static(PropValue::BorderCollapse(x))
            | BasePropRef::Owned(PropValue::BorderCollapse(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn table_layout(&self) -> Option<TableLayout> {
        self.with_base_prop(PropId::TableLayout, |v| match v {
            BasePropRef::Static(PropValue::TableLayout(x))
            | BasePropRef::Owned(PropValue::TableLayout(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn caption_side(&self) -> Option<CaptionSide> {
        self.with_base_prop(PropId::CaptionSide, |v| match v {
            BasePropRef::Static(PropValue::CaptionSide(x))
            | BasePropRef::Owned(PropValue::CaptionSide(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_border_spacing_x(&self) -> Option<f32> {
        self.base_len(PropId::BorderSpacingX)
    }

    #[inline]
    pub fn get_border_spacing_y(&self) -> Option<f32> {
        self.base_len(PropId::BorderSpacingY)
    }

    #[inline]
    pub fn get_zoom(&self) -> Option<f32> {
        self.with_base_prop(PropId::Zoom, |v| match v {
            BasePropRef::Static(PropValue::Zoom(x)) | BasePropRef::Owned(PropValue::Zoom(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn backface_visibility(&self) -> Option<BackfaceVisibility> {
        self.with_base_prop(PropId::BackfaceVisibility, |v| match v {
            BasePropRef::Static(PropValue::BackfaceVisibility(x))
            | BasePropRef::Owned(PropValue::BackfaceVisibility(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn transform_style(&self) -> Option<TransformStyle> {
        self.with_base_prop(PropId::TransformStyle, |v| match v {
            BasePropRef::Static(PropValue::TransformStyle(x))
            | BasePropRef::Owned(PropValue::TransformStyle(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn list_style_position(&self) -> Option<ListStylePosition> {
        self.with_base_prop(PropId::ListStylePosition, |v| match v {
            BasePropRef::Static(PropValue::ListStylePosition(x))
            | BasePropRef::Owned(PropValue::ListStylePosition(x)) => Some(*x),
            _ => None,
        })
        .flatten()
    }
}

/// Borrowed reference to a base [`PropValue`] parameterized by storage.
pub enum BasePropRef<'a> {
    Static(&'a PropValue<StaticStorage>),
    Owned(&'a PropValue<OwnedStorage>),
}

fn find_base_rule<S: Storage>(rules: &[Rule<S>], prop: PropId) -> Option<&PropValue<S>> {
    let mut best: Option<&Rule<S>> = None;
    for r in rules {
        if !r.predicate.is_base() {
            continue;
        }
        if r.prop == prop && r.dir.has_ltr() {
            match best {
                None => best = Some(r),
                Some(prev) if r.tier >= prev.tier => best = Some(r),
                _ => {}
            }
        }
    }
    best.map(|r| &r.value)
}

fn is_plain_shadow_decl<S: Storage>(decl: &BoxShadowDecl<S>) -> bool {
    match decl {
        BoxShadowDecl::None => true,
        BoxShadowDecl::Slots { slots, .. } => {
            slots.outer_color.is_none()
                && slots.outer_alpha.is_none()
                && slots.inset_preset.is_none()
                && slots.inset_color.is_none()
                && slots.inset_alpha.is_none()
        }
        BoxShadowDecl::Explicit(_) => false,
    }
}

fn eval_lh<S: Storage>(lh: &LineHeightExpr<S>) -> Option<LineHeight> {
    match lh {
        LineHeightExpr::Normal => None,
        LineHeightExpr::Relative(r) => Some(LineHeight::Relative(*r)),
        LineHeightExpr::Length(l) => eval_len_px(l).map(LineHeight::Absolute),
    }
}

fn extract_len_px<S: Storage>(pv: &PropValue<S>) -> Option<f32> {
    match pv {
        PropValue::PaddingTop(v)
        | PropValue::PaddingRight(v)
        | PropValue::PaddingBottom(v)
        | PropValue::PaddingLeft(v)
        | PropValue::SpaceX(v)
        | PropValue::SpaceY(v)
        | PropValue::GapX(v)
        | PropValue::GapY(v)
        | PropValue::OverflowClipMargin(v)
        | PropValue::BorderTopWidth(v)
        | PropValue::BorderRightWidth(v)
        | PropValue::BorderBottomWidth(v)
        | PropValue::BorderLeftWidth(v)
        | PropValue::OutlineWidth(v)
        | PropValue::OutlineOffset(v)
        | PropValue::ColumnRuleWidth(v)
        | PropValue::FontSize(v)
        | PropValue::TextIndent(v)
        | PropValue::BorderSpacingX(v)
        | PropValue::BorderSpacingY(v)
        | PropValue::ScrollMarginTop(v)
        | PropValue::ScrollMarginRight(v)
        | PropValue::ScrollMarginBottom(v)
        | PropValue::ScrollMarginLeft(v)
        | PropValue::ScrollPaddingTop(v)
        | PropValue::ScrollPaddingRight(v)
        | PropValue::ScrollPaddingBottom(v)
        | PropValue::ScrollPaddingLeft(v) => eval_len_px(v),
        PropValue::DivideX(v) | PropValue::DivideY(v) => v.as_ref().and_then(eval_len_px),
        _ => None,
    }
}

fn extract_radius_authored<S: Storage>(pv: &PropValue<S>) -> f32 {
    match pv {
        PropValue::BorderTopLeftRadius(cr)
        | PropValue::BorderTopRightRadius(cr)
        | PropValue::BorderBottomRightRadius(cr)
        | PropValue::BorderBottomLeftRadius(cr) => match &cr.x {
            LengthExpr::Percent(p) => -*p,
            other => eval_len_px(other).unwrap_or(0.0),
        },
        _ => 0.0,
    }
}

fn extract_size<S: Storage>(pv: &PropValue<S>) -> Option<IssLength> {
    match pv {
        PropValue::Width(s)
        | PropValue::Height(s)
        | PropValue::MinWidth(s)
        | PropValue::MaxWidth(s)
        | PropValue::MinHeight(s)
        | PropValue::MaxHeight(s)
        | PropValue::FlexBasis(s) => Some(eval_size_to_iss_length(s)),
        _ => None,
    }
}

fn extract_offset<S: Storage>(pv: &PropValue<S>) -> Option<IssOffset> {
    match pv {
        PropValue::MarginTop(o)
        | PropValue::MarginRight(o)
        | PropValue::MarginBottom(o)
        | PropValue::MarginLeft(o)
        | PropValue::InsetTop(o)
        | PropValue::InsetRight(o)
        | PropValue::InsetBottom(o)
        | PropValue::InsetLeft(o) => Some(eval_offset_to_iss_offset(o)),
        _ => None,
    }
}

fn color_expr_of<S: Storage>(pv: &PropValue<S>) -> Option<&ColorExpr<S>> {
    match pv {
        PropValue::BackgroundColor(c)
        | PropValue::Color(c)
        | PropValue::BorderTopColor(c)
        | PropValue::BorderRightColor(c)
        | PropValue::BorderBottomColor(c)
        | PropValue::BorderLeftColor(c)
        | PropValue::DivideColor(c)
        | PropValue::OutlineColor(c)
        | PropValue::ColumnRuleColor(c)
        | PropValue::TextDecorationColor(c) => Some(c),
        PropValue::Ring(r) => r.color.as_ref(),
        _ => None,
    }
}

fn extract_color<S: Storage>(pv: &PropValue<S>) -> Option<IssColor> {
    match pv {
        PropValue::BackgroundColor(c)
        | PropValue::Color(c)
        | PropValue::BorderTopColor(c)
        | PropValue::BorderRightColor(c)
        | PropValue::BorderBottomColor(c)
        | PropValue::BorderLeftColor(c)
        | PropValue::DivideColor(c) => eval_color_literal(c),
        _ => None,
    }
}

fn len_has_var<S: Storage>(l: &LengthExpr<S>) -> bool {
    matches!(l, LengthExpr::Token { .. } | LengthExpr::Calc(_))
}

fn col_has_var<S: Storage>(c: &ColorExpr<S>) -> bool {
    matches!(c, ColorExpr::Token { .. } | ColorExpr::TokenChain { .. })
}

fn prop_has_var<S: Storage>(pv: &PropValue<S>) -> bool {
    match pv {
        PropValue::PaddingTop(v)
        | PropValue::PaddingRight(v)
        | PropValue::PaddingBottom(v)
        | PropValue::PaddingLeft(v)
        | PropValue::SpaceX(v)
        | PropValue::SpaceY(v)
        | PropValue::GapX(v)
        | PropValue::GapY(v)
        | PropValue::OverflowClipMargin(v)
        | PropValue::BorderTopWidth(v)
        | PropValue::BorderRightWidth(v)
        | PropValue::BorderBottomWidth(v)
        | PropValue::BorderLeftWidth(v)
        | PropValue::OutlineWidth(v)
        | PropValue::OutlineOffset(v)
        | PropValue::ColumnRuleWidth(v)
        | PropValue::FontSize(v)
        | PropValue::TextIndent(v)
        | PropValue::ScrollMarginTop(v)
        | PropValue::ScrollMarginRight(v)
        | PropValue::ScrollMarginBottom(v)
        | PropValue::ScrollMarginLeft(v)
        | PropValue::ScrollPaddingTop(v)
        | PropValue::ScrollPaddingRight(v)
        | PropValue::ScrollPaddingBottom(v)
        | PropValue::ScrollPaddingLeft(v) => len_has_var(v),
        PropValue::BorderTopLeftRadius(cr)
        | PropValue::BorderTopRightRadius(cr)
        | PropValue::BorderBottomRightRadius(cr)
        | PropValue::BorderBottomLeftRadius(cr) => {
            len_has_var(&cr.x) || cr.y.as_ref().is_some_and(|ly| len_has_var(&**ly))
        }
        PropValue::MarginTop(OffsetExpr::Length(v))
        | PropValue::MarginRight(OffsetExpr::Length(v))
        | PropValue::MarginBottom(OffsetExpr::Length(v))
        | PropValue::MarginLeft(OffsetExpr::Length(v))
        | PropValue::InsetTop(OffsetExpr::Length(v))
        | PropValue::InsetRight(OffsetExpr::Length(v))
        | PropValue::InsetBottom(OffsetExpr::Length(v))
        | PropValue::InsetLeft(OffsetExpr::Length(v)) => len_has_var(v),
        PropValue::Width(SizeExpr::Length(v))
        | PropValue::Height(SizeExpr::Length(v))
        | PropValue::MinWidth(SizeExpr::Length(v))
        | PropValue::MaxWidth(SizeExpr::Length(v))
        | PropValue::MinHeight(SizeExpr::Length(v))
        | PropValue::MaxHeight(SizeExpr::Length(v))
        | PropValue::FlexBasis(SizeExpr::Length(v)) => len_has_var(v),
        PropValue::BackgroundColor(c)
        | PropValue::Color(c)
        | PropValue::BorderTopColor(c)
        | PropValue::BorderRightColor(c)
        | PropValue::BorderBottomColor(c)
        | PropValue::BorderLeftColor(c) => col_has_var(c),
        PropValue::OutlineColor(c)
        | PropValue::ColumnRuleColor(c)
        | PropValue::TextDecorationColor(c)
        | PropValue::DivideColor(c)
        | PropValue::AccentColor(ColorOrAuto::Color(c))
        | PropValue::CaretColor(ColorOrAuto::Color(c))
        | PropValue::SvgFill(crate::values::SvgPaintSpec::Color(c))
        | PropValue::SvgStroke(crate::values::SvgPaintSpec::Color(c)) => col_has_var(c),
        PropValue::ScrollbarColor(spec) => match &**spec {
            crate::values::ScrollbarColorsSpec::Custom { thumb, track, .. } => {
                thumb.as_ref().is_some_and(col_has_var) || track.as_ref().is_some_and(col_has_var)
            }
            crate::values::ScrollbarColorsSpec::Auto => false,
        },
        PropValue::TransitionDuration(crate::values::DurationExpr::Token { .. })
        | PropValue::TransitionDelay(crate::values::DurationExpr::Token { .. }) => true,
        PropValue::Filter(d) | PropValue::BackdropFilter(d) => match d {
            crate::values::FilterDecl::Explicit(crate::values::FilterChainSpec::Expr(ops)) => {
                ops.as_ref().iter().any(|op| match op {
                    crate::values::FilterOpSpec::Blur(l) => len_has_var(l),
                    crate::values::FilterOpSpec::DropShadow {
                        offset_x,
                        offset_y,
                        blur_sigma,
                        color,
                    } => {
                        len_has_var(offset_x)
                            || len_has_var(offset_y)
                            || len_has_var(blur_sigma)
                            || col_has_var(color)
                    }
                    _ => false,
                })
            }
            crate::values::FilterDecl::Slots { slots, .. } => {
                slots.blur.as_ref().is_some_and(len_has_var)
                    || slots.drop_shadow_color.as_ref().is_some_and(col_has_var)
            }
            _ => false,
        },
        PropValue::FontFamily(crate::values::FontFamilyStackSpec(entries)) => entries.as_ref().iter().any(|e| {
            matches!(e, crate::values::FontFamilyEntrySpec::Named(n) if n.as_ref().starts_with("--"))
        }),
        PropValue::LetterSpacing(crate::values::LetterSpacingExpr::Length(l)) => len_has_var(l),
        PropValue::Transform(crate::values::TransformDecl::Slots { slots, .. }) => {
            slots.translate_x.as_ref().is_some_and(len_has_var)
                || slots.translate_y.as_ref().is_some_and(len_has_var)
                || slots.translate_z.as_ref().is_some_and(len_has_var)
        }
        PropValue::TransformOrigin(orig) => {
            let [x, y, z] = &**orig;
            len_has_var(x) || len_has_var(y) || len_has_var(z)
        }
        PropValue::Ring(r) => {
            r.width.as_ref().is_some_and(len_has_var)
                || r.color.as_ref().is_some_and(col_has_var)
                || r.inset_width.as_ref().is_some_and(len_has_var)
                || r.inset_color.as_ref().is_some_and(col_has_var)
        }
        PropValue::BoxShadow(BoxShadowDecl::Slots { slots, .. })
        | PropValue::TextShadow(BoxShadowDecl::Slots { slots, .. }) => {
            slots.outer_color.as_ref().is_some_and(col_has_var)
                || slots.inset_color.as_ref().is_some_and(col_has_var)
        }
        PropValue::BoxShadow(BoxShadowDecl::Explicit(items))
        | PropValue::TextShadow(BoxShadowDecl::Explicit(items)) => items.as_ref().iter().any(|it| {
            len_has_var(&it.offset_x)
                || len_has_var(&it.offset_y)
                || len_has_var(&it.blur)
                || len_has_var(&it.spread)
                || col_has_var(&it.color)
        }),
        PropValue::BackgroundImage(decl) => match &decl.source {
            crate::values::BgImageSource::Slots { slots, .. } => {
                let stop_has = |s: &crate::values::GradientStopSpec<S>| {
                    col_has_var(&s.color) || s.position.as_ref().is_some_and(len_has_var)
                };
                let via_has = match &slots.via {
                    crate::values::ViaSlot::Set(s) => stop_has(s),
                    _ => false,
                };
                slots.from.as_ref().is_some_and(stop_has)
                    || via_has
                    || slots.to.as_ref().is_some_and(stop_has)
                    || slots.from_pos.as_ref().is_some_and(len_has_var)
                    || slots.via_pos.as_ref().is_some_and(len_has_var)
                    || slots.to_pos.as_ref().is_some_and(len_has_var)
            }
            crate::values::BgImageSource::Explicit(layers) => layers.as_ref().iter().any(|l| {
                match &l.source {
                    crate::values::PaintImageSpec::Image(
                        crate::values::ImageSource::LocalFile { path, .. },
                    ) => path.as_ref().contains("var(--"),
                    crate::values::PaintImageSpec::Gradient(g) => g.stops.as_ref().iter().any(|s| {
                        col_has_var(&s.color) || s.position.as_ref().is_some_and(len_has_var)
                    }),
                    _ => false,
                }
            }),
            _ => false,
        },
        PropValue::LineHeight(LineHeightExpr::Length(v)) => len_has_var(v),
        _ => false,
    }
}

impl TwStyle {
    #[inline]
    pub const fn as_style_ref(self) -> StyleRef<'static> {
        StyleRef::static_spec(self.0)
    }

    #[inline]
    pub const fn to_style(self) -> StyleSpec {
        StyleSpec::Static(self.0)
    }

    #[inline]
    pub fn features(self) -> FeatureFlags {
        self.as_style_spec().features()
    }

    #[inline]
    pub fn has_theme_tokens(self) -> bool {
        self.as_style_spec().has_theme_tokens()
    }

    #[inline]
    pub fn resolve_theme(self, theme: &IssTheme) -> StyleSpec {
        self.as_style_spec().resolve_theme(theme)
    }

    #[inline]
    pub fn resolve(self, viewport_width: f32, is_dark: bool) -> StyleRef<'static> {
        self.as_style_ref().resolve(viewport_width, is_dark)
    }

    #[inline]
    pub fn resolve_for_width(self, viewport_width: f32) -> StyleRef<'static> {
        self.as_style_ref().resolve_for_width(viewport_width)
    }

    #[inline]
    pub fn resolve_dark(self, is_dark: bool) -> StyleRef<'static> {
        self.as_style_ref().resolve_dark(is_dark)
    }

    #[inline]
    pub fn resolve_with_states(
        self,
        viewport_width: f32,
        is_dark: bool,
        active_states: VariantKey,
    ) -> StyleRef<'static> {
        self.as_style_ref()
            .resolve_with_states(viewport_width, is_dark, active_states)
    }

    #[inline]
    pub fn resolve_with_selector_ctx(self, sel_ctx: &SelectorEvalContext) -> StyleSpec {
        self.as_style_spec().resolve_with_selector_ctx(sel_ctx)
    }

    #[inline]
    pub fn mix<'a>(self, other: impl Into<StyleRef<'a>>) -> StyleSpec {
        self.as_style_spec().mix(other)
    }

    #[inline]
    pub fn merge<'a>(self, other: impl Into<StyleRef<'a>>) -> StyleSpec {
        self.as_style_spec().merge(other)
    }

    #[inline]
    pub fn pad_top(self) -> Option<f32> {
        self.as_style_spec().p_top()
    }

    #[inline]
    pub fn pad_right(self) -> Option<f32> {
        self.as_style_spec().p_right()
    }

    #[inline]
    pub fn pad_bottom(self) -> Option<f32> {
        self.as_style_spec().p_bottom()
    }

    #[inline]
    pub fn pad_left(self) -> Option<f32> {
        self.as_style_spec().p_left()
    }
}

impl StyleSpec {
    /// Computes this `StyleSpec` against the default Tailwind Preflight root environment.
    #[inline]
    pub fn compute_default(&self) -> ComputedStyle {
        let parent = InheritedEnv::default();
        let env = EvalEnv::default();
        self.compute(&parent, &env)
    }

    /// Constructs a `StyleSpec` from owned rules (normalizing and sorting canonically).
    pub fn from_rules(rules: Vec<Rule<OwnedStorage>>) -> Self {
        if rules.is_empty() {
            return Self::EMPTY;
        }
        Self::from(OwnedStyleSpec::from_canonical(
            rules,
            Vec::new(),
            SelectorMarkers::empty(),
        ))
    }

    /// Returns a new `StyleSpec` with `rule` appended via canonical monoid composition.
    pub fn with_rule(self, rule: Rule<OwnedStorage>) -> Self {
        let rhs = Self::from_rules(vec![rule]);
        self.with(&rhs)
    }

    /// Returns the bitset of all authored [`PropId`]s across all rules in this spec.
    #[inline]
    pub fn prop_mask(&self) -> PropBitSet {
        match self {
            Self::Static(s) => s.present_mask,
            Self::Owned(o) => o.present_mask,
        }
    }

    /// Returns a new `StyleSpec` with a base (unconditional) property value composed on top.
    #[inline]
    pub fn with_base_value(self, value: PropValue<OwnedStorage>) -> Self {
        self.with_rule(Rule::base(value))
    }

    /// Returns a new `StyleSpec` retaining ONLY rules matching `keep`.
    pub fn keep_props(&self, keep: PropBitSet) -> Self {
        let pm = self.prop_mask();
        if keep.is_empty() || !(0..PropId::BITSET_WORDS).any(|i| (pm.0[i] & keep.0[i]) != 0) {
            return Self::EMPTY;
        }
        fn filter<S: Storage>(data: &StyleSpecData<S>, keep: PropBitSet) -> StyleSpec {
            let rules: Vec<Rule<OwnedStorage>> = data
                .rules
                .as_ref()
                .iter()
                .filter(|r| keep.contains(r.prop))
                .map(Rule::to_owned_rule)
                .collect();
            StyleSpec::from(OwnedStyleSpec::from_canonical(
                rules,
                Vec::new(),
                SelectorMarkers::empty(),
            ))
        }
        match self {
            Self::Static(s) => filter(s, keep),
            Self::Owned(o) => filter(o, keep),
        }
    }

    /// Returns a new `StyleSpec` with all rules matching `remove` removed.
    pub fn without_props(&self, remove: PropBitSet) -> Self {
        let pm = self.prop_mask();
        if remove.is_empty() || !(0..PropId::BITSET_WORDS).any(|i| (pm.0[i] & remove.0[i]) != 0) {
            return self.clone();
        }
        fn filter<S: Storage>(data: &StyleSpecData<S>, remove: PropBitSet) -> StyleSpec {
            let rules: Vec<Rule<OwnedStorage>> = data
                .rules
                .as_ref()
                .iter()
                .filter(|r| !remove.contains(r.prop))
                .map(Rule::to_owned_rule)
                .collect();
            let tokens = data
                .tokens
                .as_ref()
                .iter()
                .map(|t| t.to_owned_rule())
                .collect();
            let markers = data.markers.to_owned_markers();
            StyleSpec::from(OwnedStyleSpec::from_canonical(rules, tokens, markers))
        }
        match self {
            Self::Static(s) => filter(s, remove),
            Self::Owned(o) => filter(o, remove),
        }
    }

    /// Returns a new `StyleSpec` with all rules where `remove(prop)` returns `true` removed.
    pub fn without_props_where(&self, remove: impl Fn(PropId) -> bool) -> Self {
        fn filter<S: Storage>(data: &StyleSpecData<S>, remove: impl Fn(PropId) -> bool) -> StyleSpec {
            let rules: Vec<Rule<OwnedStorage>> = data
                .rules
                .as_ref()
                .iter()
                .filter(|r| !remove(r.prop))
                .map(Rule::to_owned_rule)
                .collect();
            let tokens = data
                .tokens
                .as_ref()
                .iter()
                .map(|t| t.to_owned_rule())
                .collect();
            let markers = data.markers.to_owned_markers();
            StyleSpec::from(OwnedStyleSpec::from_canonical(rules, tokens, markers))
        }
        match self {
            Self::Static(s) => filter(s, remove),
            Self::Owned(o) => filter(o, remove),
        }
    }

    /// Returns owned [`SelectorMarkers`] (`group`, `peer`, `@container`, container name).
    pub fn selector_markers(&self) -> SelectorMarkers<OwnedStorage> {
        match self {
            Self::Static(s) => s.markers.to_owned_markers(),
            Self::Owned(o) => o.markers.clone(),
        }
    }

    /// Returns the union of [`VariantKey`] bits referenced by any rule predicate in this spec.
    pub fn variant_key_union(&self) -> u16 {
        fn scan<S: Storage>(data: &StyleSpecData<S>) -> u16 {
            let mut bits = 0u16;
            for r in data.rules.as_ref() {
                let p = &r.predicate;
                if p.vp_min_q != 0 {
                    bits |= VariantKey::SM.0;
                }
                if (p.media_flags & MediaFlags::DARK) != 0 {
                    bits |= VariantKey::DARK.0;
                }
                bits |= p.state_mask.to_variant_key().0;
            }
            bits
        }
        match self {
            Self::Static(s) => scan(s),
            Self::Owned(o) => scan(o),
        }
    }

    /// Returns `true` if any rule's FIRST combinator is `*:` (direct child combinator).
    pub fn has_direct_child_entries(&self) -> bool {
        fn check<S: Storage>(data: &StyleSpecData<S>) -> bool {
            if !data.predicate_flags.contains(PredicateFlags::HAS_CHAIN) {
                return false;
            }
            data.rules.as_ref().iter().any(|r| {
                r.predicate
                    .chain
                    .as_ref()
                    .iter()
                    .find(|a| {
                        matches!(a, SelectorAtom::DirectChild | SelectorAtom::AllDescendants)
                    })
                    .is_some_and(|a| matches!(a, SelectorAtom::DirectChild))
            })
        }
        match self {
            Self::Static(s) => check(s),
            Self::Owned(o) => check(o),
        }
    }

    /// Alias for [`Self::has_direct_child_entries`].
    #[inline]
    pub fn has_direct_child_combinator(&self) -> bool {
        self.has_direct_child_entries()
    }

    /// Returns `true` if any rule's FIRST combinator is `**:` (all-descendant combinator).
    pub fn has_descendant_entries(&self) -> bool {
        fn check<S: Storage>(data: &StyleSpecData<S>) -> bool {
            if !data.predicate_flags.contains(PredicateFlags::HAS_CHAIN) {
                return false;
            }
            data.rules.as_ref().iter().any(|r| {
                r.predicate
                    .chain
                    .as_ref()
                    .iter()
                    .find(|a| {
                        matches!(a, SelectorAtom::DirectChild | SelectorAtom::AllDescendants)
                    })
                    .is_some_and(|a| matches!(a, SelectorAtom::AllDescendants))
            })
        }
        match self {
            Self::Static(s) => check(s),
            Self::Owned(o) => check(o),
        }
    }

    /// Alias for [`Self::has_descendant_entries`].
    #[inline]
    pub fn has_descendant_combinator(&self) -> bool {
        self.has_descendant_entries()
    }

    /// Returns `true` if any rule uses a `has-*` / `not-has-*` / `group-has-*` / `peer-has-*` selector.
    pub fn has_has_selector(&self) -> bool {
        self.any_chain_atom(|a| {
            matches!(
                a,
                SelectorAtom::HasState(_)
                    | SelectorAtom::NotHas(_)
                    | SelectorAtom::HasArbitrary(_)
                    | SelectorAtom::GroupHas { .. }
                    | SelectorAtom::GroupHasArbitrary { .. }
                    | SelectorAtom::PeerHas { .. }
                    | SelectorAtom::PeerHasArbitrary { .. }
            )
        })
    }

    /// Returns `true` if any rule uses an attribute-targeting `has-*` selector (`has-aria-*`, `has-data-*`, etc.).
    pub fn has_has_attr_selector(&self) -> bool {
        self.any_chain_atom(|a| {
            matches!(
                a,
                SelectorAtom::HasArbitrary(_)
                    | SelectorAtom::GroupHasArbitrary { .. }
                    | SelectorAtom::PeerHasArbitrary { .. }
                    | SelectorAtom::Attr {
                        target: crate::style::AttrTarget::HasDescendant
                            | crate::style::AttrTarget::NotHasDescendant,
                        ..
                    }
            )
        })
    }

    /// Returns `true` if any rule depends on `:hover` or `:active` (directly or via selector chain).
    pub fn has_hover_or_active_rule(&self) -> bool {
        fn scan<S: Storage>(data: &StyleSpecData<S>) -> bool {
            if data.markers.has_any_group() || data.markers.has_any_peer() {
                return true;
            }
            data.rules.as_ref().iter().any(|r| {
                r.predicate.state_mask.contains(NodeStateFlags::HOVER)
                    || r.predicate.state_mask.contains(NodeStateFlags::ACTIVE)
                    || r.predicate.chain.as_ref().iter().any(atom_is_hover_or_active)
            })
        }
        match self {
            Self::Static(s) => scan(s),
            Self::Owned(o) => scan(o),
        }
    }

    /// Returns `true` if any rule depends on `:focus-within`.
    pub fn has_focus_within_rule(&self) -> bool {
        fn scan<S: Storage>(data: &StyleSpecData<S>) -> bool {
            data.rules.as_ref().iter().any(|r| {
                r.predicate.state_mask.contains(NodeStateFlags::FOCUS_WITHIN)
                    || r.predicate.chain.as_ref().iter().any(|atom| {
                        matches!(
                            atom,
                            SelectorAtom::SelfState(SimpleState::FocusWithin)
                                | SelectorAtom::NotState(SimpleState::FocusWithin)
                                | SelectorAtom::InState(SimpleState::FocusWithin)
                                | SelectorAtom::NotIn(SimpleState::FocusWithin)
                        )
                    })
            })
        }
        match self {
            Self::Static(s) => scan(s),
            Self::Owned(o) => scan(o),
        }
    }

    /// Returns compact bitmask summarizing conditional rules:
    /// - bit 0: affects layout (or has theme tokens)
    /// - bit 1: `mix-blend-mode != normal`
    /// - bit 2: `z-index != 0`
    /// - bit 3: `backdrop-filter`
    /// - bit 4: `isolation: isolate`
    /// - bit 5: `in-hover:` / `in-active:` / `in-[...]:` selector atom
    pub fn conditional_hazard_bits(&self) -> u8 {
        fn scan<S: Storage>(data: &StyleSpecData<S>) -> u8 {
            let mut bits = 0u8;
            for r in data.rules.as_ref() {
                if r.predicate.is_base() {
                    continue;
                }
                if r.prop.meta().affects_layout {
                    bits |= 1 << 0;
                }
                match &r.value {
                    PropValue::MixBlendMode(m) if *m != MixBlendMode::Normal => bits |= 1 << 1,
                    PropValue::ZIndex(ZIndex::Value(v)) if *v != 0 => bits |= 1 << 2,
                    PropValue::BackdropFilter(_) => bits |= 1 << 3,
                    PropValue::Isolation(crate::style::Isolation::Isolate) => bits |= 1 << 4,
                    _ => {}
                }
                if r.predicate.chain.as_ref().iter().any(|atom| {
                    matches!(
                        atom,
                        SelectorAtom::InState(SimpleState::Hover | SimpleState::Active)
                            | SelectorAtom::NotIn(SimpleState::Hover | SimpleState::Active)
                            | SelectorAtom::InArbitrary(_)
                    )
                }) {
                    bits |= 1 << 5;
                }
            }
            if !data.tokens.as_ref().is_empty() {
                bits |= 1 << 0;
            }
            bits
        }
        match self {
            Self::Static(s) => scan(s),
            Self::Owned(o) => scan(o),
        }
    }

    /// Returns `true` if any rule can set `display: none` or `sr-only`.
    pub fn may_be_hidden(&self) -> bool {
        fn scan<S: Storage>(data: &StyleSpecData<S>) -> bool {
            data.rules.as_ref().iter().any(|r| {
                matches!(
                    r.value,
                    PropValue::Display(Display::None) | PropValue::SrOnly(true)
                )
            })
        }
        match self {
            Self::Static(s) => scan(s),
            Self::Owned(o) => scan(o),
        }
    }

    fn any_chain_atom(&self, f: impl Fn(&SelectorAtom<OwnedStorage>) -> bool) -> bool {
        match self {
            Self::Static(s) => s.rules.iter().any(|r| {
                r.predicate
                    .chain
                    .iter()
                    .any(|a| f(&a.to_owned_atom()))
            }),
            Self::Owned(o) => o
                .rules
                .iter()
                .any(|r| r.predicate.chain.iter().any(&f)),
        }
    }

    /// Extracts `*:` (direct-child) rules eligible to forward to children under `ctx`.
    pub fn direct_child_rules_for_ctx(&self, ctx: &SelectorEvalContext) -> Vec<Rule<OwnedStorage>> {
        extract_forwarded_rules(self, true, Some(ctx))
    }

    /// Extracts `**:` (all-descendant) rules eligible to forward to descendants under `ctx`.
    pub fn descendant_rules_for_ctx(&self, ctx: &SelectorEvalContext) -> Vec<Rule<OwnedStorage>> {
        extract_forwarded_rules(self, false, Some(ctx))
    }

    #[inline]
    pub fn direct_child_entries(&self) -> Vec<Rule<OwnedStorage>> {
        extract_forwarded_rules(self, true, None)
    }

    #[inline]
    pub fn descendant_entries(&self) -> Vec<Rule<OwnedStorage>> {
        extract_forwarded_rules(self, false, None)
    }

    #[inline]
    pub fn direct_child_entries_for_ctx(
        &self,
        ctx: &SelectorEvalContext,
    ) -> Vec<Rule<OwnedStorage>> {
        self.direct_child_rules_for_ctx(ctx)
    }

    #[inline]
    pub fn descendant_entries_for_ctx(
        &self,
        ctx: &SelectorEvalContext,
    ) -> Vec<Rule<OwnedStorage>> {
        self.descendant_rules_for_ctx(ctx)
    }

    /// Returns per-side `BorderColorKeyword` (`Current`/`Inherit`) when authored on border sides.
    pub fn border_side_color_keywords(&self) -> [Option<BorderColorKeyword>; 4] {
        fn kw<S: Storage>(data: &StyleSpecData<S>, prop: PropId) -> Option<BorderColorKeyword> {
            let mut out = None;
            for r in data.rules.as_ref() {
                if r.prop == prop && r.predicate.is_base() {
                    let c = match &r.value {
                        PropValue::BorderTopColor(c)
                        | PropValue::BorderRightColor(c)
                        | PropValue::BorderBottomColor(c)
                        | PropValue::BorderLeftColor(c) => c,
                        _ => continue,
                    };
                    out = match c {
                        ColorExpr::CurrentColor { .. } => Some(BorderColorKeyword::Current),
                        ColorExpr::Inherit => Some(BorderColorKeyword::Inherit),
                        _ => None,
                    };
                }
            }
            out
        }
        let props = [
            PropId::BorderTopColor,
            PropId::BorderRightColor,
            PropId::BorderBottomColor,
            PropId::BorderLeftColor,
        ];
        match self {
            Self::Static(s) => props.map(|p| kw(s, p)),
            Self::Owned(o) => props.map(|p| kw(o, p)),
        }
    }

    pub fn decoration_line(&self) -> TextDecorationLine {
        self.text_decoration_line()
            .unwrap_or(TextDecorationLine::NONE)
    }

    pub fn decoration_style(&self) -> Option<TextDecorationStyle> {
        self.text_decoration_style()
    }

    pub fn decoration_thickness(&self) -> Option<TextDecorationThickness> {
        self.text_decoration_thickness()
    }

    pub fn get_decoration_color(&self) -> Option<crate::style::DecorationColor> {
        if !self.prop_mask().contains(PropId::TextDecorationColor) {
            return None;
        }
        fn extract<S: Storage>(data: &StyleSpecData<S>) -> Option<crate::style::DecorationColor> {
            let mut out = None;
            for r in data.rules.as_ref() {
                if r.prop == PropId::TextDecorationColor && r.predicate.is_base()
                    && let PropValue::TextDecorationColor(c) = &r.value {
                        out = match c {
                            ColorExpr::Solid(col)
                            | ColorExpr::LightDark { light: col, .. } => {
                                Some(crate::style::DecorationColor::Color(*col))
                            }
                            ColorExpr::CurrentColor { .. } => {
                                Some(crate::style::DecorationColor::Current)
                            }
                            ColorExpr::Inherit => Some(crate::style::DecorationColor::Inherit),
                            ColorExpr::Token { fallback, .. }
                            | ColorExpr::TokenChain { fallback, .. } => {
                                fallback.map(crate::style::DecorationColor::Color)
                            }
                        };
                    }
            }
            out
        }
        match self {
            Self::Static(s) => extract(s),
            Self::Owned(o) => extract(o),
        }
    }

    pub fn get_font_feature_settings(&self) -> Option<String> {
        if !self.prop_mask().contains(PropId::FontFeatures) {
            return None;
        }
        let computed = self.compute_default();
        let tags = &computed.text.env.font_features;
        if tags.is_empty() {
            return None;
        }
        let mut out = String::new();
        for (i, t) in tags.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            let tag_str = core::str::from_utf8(&t.tag).unwrap_or("????");
            out.push('"');
            out.push_str(tag_str);
            out.push_str("\" ");
            out.push_str(&t.value.to_string());
        }
        Some(out)
    }

    pub fn get_whitespace_nowrap(&self) -> bool {
        matches!(self.white_space(), Some(WhiteSpace::Nowrap | WhiteSpace::Pre))
    }

    #[inline]
    pub fn pad_top(&self) -> Option<f32> {
        self.p_top()
    }

    #[inline]
    pub fn pad_right(&self) -> Option<f32> {
        self.p_right()
    }

    #[inline]
    pub fn pad_bottom(&self) -> Option<f32> {
        self.p_bottom()
    }

    #[inline]
    pub fn pad_left(&self) -> Option<f32> {
        self.p_left()
    }

    /// Returns `true` when any border side width is explicitly authored.
    #[inline]
    pub fn has_any_border_width_set(&self) -> bool {
        self.prop_mask().contains(PropId::BorderTopWidth)
            || self.prop_mask().contains(PropId::BorderRightWidth)
            || self.prop_mask().contains(PropId::BorderBottomWidth)
            || self.prop_mask().contains(PropId::BorderLeftWidth)
    }

    /// Returns `true` when any border radius corner is authored as a percentage (O(1) fast-skip).
    pub fn has_percent_border_radius(&self) -> bool {
        let mask = self.prop_mask();
        if !mask.contains(PropId::BorderTopLeftRadius)
            && !mask.contains(PropId::BorderTopRightRadius)
            && !mask.contains(PropId::BorderBottomRightRadius)
            && !mask.contains(PropId::BorderBottomLeftRadius)
        {
            return false;
        }
        fn check<S: Storage>(data: &StyleSpecData<S>) -> bool {
            for r in data.rules.as_ref() {
                if !r.predicate.is_base() {
                    continue;
                }
                if let PropValue::BorderTopLeftRadius(c)
                | PropValue::BorderTopRightRadius(c)
                | PropValue::BorderBottomRightRadius(c)
                | PropValue::BorderBottomLeftRadius(c) = &r.value
                    && (matches!(
                        c.x,
                        LengthExpr::Percent(_) | LengthExpr::Linear { .. } | LengthExpr::Calc(_)
                    ) || c.y.as_ref().is_some_and(|y| {
                        matches!(
                            &**y,
                            LengthExpr::Percent(_)
                                | LengthExpr::Linear { .. }
                                | LengthExpr::Calc(_)
                        )
                    })) {
                        return true;
                    }
            }
            false
        }
        match self {
            Self::Static(s) => check(s),
            Self::Owned(o) => check(o),
        }
    }

    /// Returns `true` when any rule carries live viewport (`vw`/`vh`/`vmin`/`vmax`), container
    /// (`cqw`/`cqh`/`cqi`/`cqb`), inherited font (`em`/`lh`), or `var(--*)` length/calc units
    /// that must evaluate against live `EvalEnv` during widget layout/draw.
    pub fn has_live_unit_deps(&self) -> bool {
        fn check_len<S: Storage>(l: &LengthExpr<S>) -> bool {
            l.has_live_unit()
        }
        fn check<S: Storage>(data: &StyleSpecData<S>) -> bool {
            for r in data.rules.as_ref() {
                let hit = match &r.value {
                    PropValue::Width(SizeExpr::Length(l))
                    | PropValue::Height(SizeExpr::Length(l))
                    | PropValue::MinWidth(SizeExpr::Length(l))
                    | PropValue::MaxWidth(SizeExpr::Length(l))
                    | PropValue::MinHeight(SizeExpr::Length(l))
                    | PropValue::MaxHeight(SizeExpr::Length(l))
                    | PropValue::FlexBasis(SizeExpr::Length(l))
                    | PropValue::PaddingTop(l)
                    | PropValue::PaddingRight(l)
                    | PropValue::PaddingBottom(l)
                    | PropValue::PaddingLeft(l)
                    | PropValue::MarginTop(OffsetExpr::Length(l))
                    | PropValue::MarginRight(OffsetExpr::Length(l))
                    | PropValue::MarginBottom(OffsetExpr::Length(l))
                    | PropValue::MarginLeft(OffsetExpr::Length(l))
                    | PropValue::InsetTop(OffsetExpr::Length(l))
                    | PropValue::InsetRight(OffsetExpr::Length(l))
                    | PropValue::InsetBottom(OffsetExpr::Length(l))
                    | PropValue::InsetLeft(OffsetExpr::Length(l))
                    | PropValue::GapX(l)
                    | PropValue::GapY(l)
                    | PropValue::SpaceX(l)
                    | PropValue::SpaceY(l)
                    | PropValue::OverflowClipMargin(l)
                    | PropValue::BorderTopWidth(l)
                    | PropValue::BorderRightWidth(l)
                    | PropValue::BorderBottomWidth(l)
                    | PropValue::BorderLeftWidth(l)
                    | PropValue::OutlineWidth(l)
                    | PropValue::OutlineOffset(l)
                    | PropValue::ColumnRuleWidth(l)
                    | PropValue::FontSize(l)
                    | PropValue::TextIndent(l)
                    | PropValue::WordSpacing(l)
                    | PropValue::ScrollMarginTop(l)
                    | PropValue::ScrollMarginRight(l)
                    | PropValue::ScrollMarginBottom(l)
                    | PropValue::ScrollMarginLeft(l)
                    | PropValue::ScrollPaddingTop(l)
                    | PropValue::ScrollPaddingRight(l)
                    | PropValue::ScrollPaddingBottom(l)
                    | PropValue::ScrollPaddingLeft(l) => check_len(l),
                    PropValue::BorderTopLeftRadius(c)
                    | PropValue::BorderTopRightRadius(c)
                    | PropValue::BorderBottomRightRadius(c)
                    | PropValue::BorderBottomLeftRadius(c) => {
                        check_len(&c.x) || c.y.as_ref().is_some_and(|y| check_len(&**y))
                    }
                    PropValue::LineHeight(crate::values::LineHeightExpr::Length(l)) => check_len(l),
                    PropValue::LetterSpacing(crate::values::LetterSpacingExpr::Length(l)) => {
                        check_len(l)
                    }
                    PropValue::Transform(d) => d.has_live_unit(),
                    PropValue::ClipPath(c) => c.has_live_unit(),
                    PropValue::Filter(d) | PropValue::BackdropFilter(d) => d.has_live_unit(),
                    PropValue::BoxShadow(d) | PropValue::TextShadow(d) => d.has_live_unit(),
                    PropValue::Ring(r) => r.has_live_unit(),
                    PropValue::GridTemplateColumns(t) | PropValue::GridTemplateRows(t) => {
                        t.has_live_unit()
                    }
                    PropValue::GridAutoColumns(t) | PropValue::GridAutoRows(t) => t.has_live_unit(),
                    _ => false,
                };
                if hit {
                    return true;
                }
            }
            false
        }
        match self {
            Self::Static(s) => check(s),
            Self::Owned(o) => check(o),
        }
    }

    /// Returns `true` when any `display` declaration is gated behind a variant predicate
    /// (`hidden dark:block`, `hidden group-hover:flex`, `hidden md:flex`).
    pub fn has_conditional_display(&self) -> bool {
        fn check<S: Storage>(data: &StyleSpecData<S>) -> bool {
            data.rules
                .as_ref()
                .iter()
                .any(|r| r.prop == PropId::Display && !r.predicate.is_base())
        }
        match self {
            Self::Static(s) => check(s),
            Self::Owned(o) => check(o),
        }
    }

    /// `display: none` that no variant can override: safe to replace the widget with a zero-size
    /// hidden placeholder at build time (a conditional `display` must keep the real widget).
    #[inline]
    pub fn is_statically_hidden(&self) -> bool {
        self.is_hidden() && !self.has_conditional_display()
    }

    /// Returns `true` when any box sizing, padding, margin, or inset rule carries `calc()`,
    /// `min()`, `max()`, `clamp()`, percentage padding/margin, or live viewport/container/em/lh
    /// units that cannot be represented by a flat native `iced::widget::Container`.
    pub fn has_non_px_box_math(&self) -> bool {
        fn check<S: Storage>(data: &StyleSpecData<S>) -> bool {
            for r in data.rules.as_ref() {
                if !r.predicate.is_base() {
                    continue;
                }
                let hit = match &r.value {
                    PropValue::Width(SizeExpr::Length(l))
                    | PropValue::Height(SizeExpr::Length(l))
                    | PropValue::MinWidth(SizeExpr::Length(l))
                    | PropValue::MaxWidth(SizeExpr::Length(l))
                    | PropValue::MinHeight(SizeExpr::Length(l))
                    | PropValue::MaxHeight(SizeExpr::Length(l)) => {
                        matches!(l, LengthExpr::Calc(_) | LengthExpr::Linear { .. })
                            || l.has_live_unit()
                    }
                    PropValue::PaddingTop(l)
                    | PropValue::PaddingRight(l)
                    | PropValue::PaddingBottom(l)
                    | PropValue::PaddingLeft(l)
                    | PropValue::MarginTop(OffsetExpr::Length(l))
                    | PropValue::MarginRight(OffsetExpr::Length(l))
                    | PropValue::MarginBottom(OffsetExpr::Length(l))
                    | PropValue::MarginLeft(OffsetExpr::Length(l))
                    | PropValue::InsetTop(OffsetExpr::Length(l))
                    | PropValue::InsetRight(OffsetExpr::Length(l))
                    | PropValue::InsetBottom(OffsetExpr::Length(l))
                    | PropValue::InsetLeft(OffsetExpr::Length(l)) => l.has_non_px_math(),
                    _ => false,
                };
                if hit {
                    return true;
                }
            }
            false
        }
        match self {
            Self::Static(s) => check(s),
            Self::Owned(o) => check(o),
        }
    }

    /// Returns `true` when either axis has `overflow: auto` or `overflow: scroll`.
    #[inline]
    pub fn is_scrollable(&self) -> bool {
        matches!(
            self.overflow_x(),
            Some(Overflow::Auto | Overflow::Scroll)
        ) || matches!(
            self.overflow_y(),
            Some(Overflow::Auto | Overflow::Scroll)
        )
    }

    #[inline]
    pub fn get_pointer_events(&self) -> Option<PointerEvents> {
        self.pointer_events()
    }

    pub fn scroll_margin(&self) -> Sides<Option<IssLength>> {
        Sides::new(
            self.find_base_len_iss(PropId::ScrollMarginTop),
            self.find_base_len_iss(PropId::ScrollMarginRight),
            self.find_base_len_iss(PropId::ScrollMarginBottom),
            self.find_base_len_iss(PropId::ScrollMarginLeft),
        )
    }

    pub fn scroll_padding(&self) -> Sides<Option<IssLength>> {
        Sides::new(
            self.find_base_len_iss(PropId::ScrollPaddingTop),
            self.find_base_len_iss(PropId::ScrollPaddingRight),
            self.find_base_len_iss(PropId::ScrollPaddingBottom),
            self.find_base_len_iss(PropId::ScrollPaddingLeft),
        )
    }

    fn find_base_len_iss(&self, id: PropId) -> Option<IssLength> {
        if !self.prop_mask().contains(id) {
            return None;
        }
        let c = self.compute_default();
        let rl = match id {
            PropId::ScrollMarginTop => c.interaction.scroll_margin.top,
            PropId::ScrollMarginRight => c.interaction.scroll_margin.right,
            PropId::ScrollMarginBottom => c.interaction.scroll_margin.bottom,
            PropId::ScrollMarginLeft => c.interaction.scroll_margin.left,
            PropId::ScrollPaddingTop => c.interaction.scroll_padding.top,
            PropId::ScrollPaddingRight => c.interaction.scroll_padding.right,
            PropId::ScrollPaddingBottom => c.interaction.scroll_padding.bottom,
            PropId::ScrollPaddingLeft => c.interaction.scroll_padding.left,
            _ => return None,
        };
        Some(resolved_length_to_iss(rl))
    }

    pub fn grid_template_columns(&self) -> Option<GridTemplate> {
        if !self.prop_mask().contains(PropId::GridTemplateColumns) {
            return None;
        }
        Some(resolved_grid_template_to_legacy(
            &self.compute_default().layout.grid_template_columns,
        ))
    }

    pub fn grid_template_rows(&self) -> Option<GridTemplate> {
        if !self.prop_mask().contains(PropId::GridTemplateRows) {
            return None;
        }
        Some(resolved_grid_template_to_legacy(
            &self.compute_default().layout.grid_template_rows,
        ))
    }

    pub fn grid_auto_columns(&self) -> Option<GridTrack> {
        if !self.prop_mask().contains(PropId::GridAutoColumns) {
            return None;
        }
        Some(resolved_grid_track_to_legacy(
            &self.compute_default().layout.grid_auto_columns,
        ))
    }

    pub fn grid_auto_rows(&self) -> Option<GridTrack> {
        if !self.prop_mask().contains(PropId::GridAutoRows) {
            return None;
        }
        Some(resolved_grid_track_to_legacy(
            &self.compute_default().layout.grid_auto_rows,
        ))
    }

    pub fn resolved_outline(&self) -> Option<ResolvedOutline> {
        if !self.prop_mask().contains(PropId::OutlineStyle)
            && !self.prop_mask().contains(PropId::OutlineWidth)
            && !self.prop_mask().contains(PropId::OutlineColor)
            && !self.prop_mask().contains(PropId::OutlineOffset)
        {
            return None;
        }
        self.compute_default().surface.outline
    }

    pub fn inset_ring_width(&self) -> Option<f32> {
        self.with_base_prop(PropId::Ring, |v| match v {
            BasePropRef::Static(PropValue::Ring(r)) => r.inset_width.as_ref().and_then(eval_len_px),
            BasePropRef::Owned(PropValue::Ring(r)) => r.inset_width.as_ref().and_then(eval_len_px),
            _ => None,
        })
        .flatten()
    }

    pub fn divide_style(&self) -> Option<BorderStyle> {
        if !self.prop_mask().contains(PropId::DivideStyle) {
            return None;
        }
        Some(self.compute_default().surface.divide_style)
    }

    pub fn accent_color_custom(&self) -> Option<IssColor> {
        if !self.prop_mask().contains(PropId::AccentColor) {
            return None;
        }
        self.compute_default().interaction.accent_color
    }

    pub fn caret_color_custom(&self) -> Option<IssColor> {
        if !self.prop_mask().contains(PropId::CaretColor) {
            return None;
        }
        self.compute_default().interaction.caret_color
    }

    pub fn content_value(&self) -> Option<crate::style::ContentValue> {
        if !self.prop_mask().contains(PropId::Content) {
            return None;
        }
        match self.compute_default().text.reset.as_ref().map(|r| &r.content) {
            Some(ResolvedContent::None) => Some(crate::style::ContentValue::None),
            Some(ResolvedContent::Text(_)) => Some(crate::style::ContentValue::Text),
            _ => None,
        }
    }

    pub fn letter_spacing(&self) -> Option<crate::style::LetterSpacing> {
        if !self.prop_mask().contains(PropId::LetterSpacing) {
            return None;
        }
        fn extract<S: Storage>(
            data: &StyleSpecData<S>,
            spec: &StyleSpec,
        ) -> Option<crate::style::LetterSpacing> {
            let mut out = None;
            for r in data.rules.as_ref() {
                if r.prop == PropId::LetterSpacing && r.predicate.is_base()
                    && let PropValue::LetterSpacing(ls) = &r.value {
                        out = match ls {
                            crate::values::LetterSpacingExpr::Normal => None,
                            crate::values::LetterSpacingExpr::Length(LengthExpr::Em(e)) => {
                                Some(crate::style::LetterSpacing::Em(*e))
                            }
                            crate::values::LetterSpacingExpr::Length(LengthExpr::Px(px)) => {
                                Some(crate::style::LetterSpacing::Px(*px))
                            }
                            crate::values::LetterSpacingExpr::Length(LengthExpr::Rem(r)) => {
                                Some(crate::style::LetterSpacing::Px(*r * 16.0))
                            }
                            crate::values::LetterSpacingExpr::Length(_) => Some(
                                crate::style::LetterSpacing::Px(
                                    spec.compute_default().text.env.letter_spacing_px,
                                ),
                            ),
                        };
                    }
            }
            out
        }
        match self {
            Self::Static(s) => extract(s, self),
            Self::Owned(o) => extract(o, self),
        }
    }

    pub fn text_indent(&self) -> Option<f32> {
        if !self.prop_mask().contains(PropId::TextIndent) {
            return None;
        }
        Some(self.compute_default().text.env.text_indent_px)
    }

    pub fn underline_offset(&self) -> Option<TextUnderlineOffset> {
        if !self.prop_mask().contains(PropId::TextUnderlineOffset) {
            return None;
        }
        self.compute_default()
            .text
            .reset
            .as_ref()
            .map(|r| r.underline_offset)
    }

    pub fn decoration_skip_ink(&self) -> Option<TextDecorationSkipInk> {
        self.text_decoration_skip_ink()
    }

    pub fn word_spacing(&self) -> Option<crate::LetterSpacing> {
        self.word_spacing_spec()
    }

    pub fn transition_property(&self) -> Option<ResolvedTransitionTarget> {
        if !self.prop_mask().contains(PropId::TransitionProperty) {
            return None;
        }
        self.compute_default()
            .animation
            .as_ref()
            .map(|a| a.transition_property.clone())
    }

    pub fn transition_behavior(&self) -> Option<TransitionBehavior> {
        if !self.prop_mask().contains(PropId::TransitionBehavior) {
            return None;
        }
        self.compute_default()
            .animation
            .as_ref()
            .map(|a| a.transition_behavior)
    }

    pub fn transition_duration_ms(&self) -> Option<f32> {
        if !self.prop_mask().contains(PropId::TransitionDuration) {
            return None;
        }
        self.compute_default()
            .animation
            .as_ref()
            .map(|a| a.transition_duration_ms)
    }

    pub fn transition_delay_ms(&self) -> Option<f32> {
        if !self.prop_mask().contains(PropId::TransitionDelay) {
            return None;
        }
        self.compute_default()
            .animation
            .as_ref()
            .map(|a| a.transition_delay_ms)
    }

    pub fn transition_timing(&self) -> Option<EasingSpec> {
        if !self.prop_mask().contains(PropId::TransitionTiming) {
            return None;
        }
        self.compute_default()
            .animation
            .as_ref()
            .map(|a| a.transition_timing)
    }

    pub fn animation_spec(&self) -> Option<ResolvedAnimationSpec> {
        if !self.prop_mask().contains(PropId::Animation) {
            return None;
        }
        self.compute_default()
            .animation
            .as_ref()
            .map(|a| a.animation.clone())
    }

    /// Returns `true` if this style declares any scoped CSS custom properties (`[--k:v]`).
    #[inline]
    pub fn has_scoped_tokens(&self) -> bool {
        match self {
            Self::Static(s) => !s.tokens.is_empty(),
            Self::Owned(o) => !o.tokens.is_empty(),
        }
    }

    /// Returns `true` if any rule sets a live keyframe animation (`animate-spin`/`ping`/`pulse`/`bounce`/custom).
    pub fn has_active_animation_rule(&self) -> bool {
        if !self.prop_mask().contains(PropId::Animation) {
            return false;
        }
        fn check<S: Storage>(data: &StyleSpecData<S>) -> bool {
            data.rules.as_ref().iter().any(|r| {
                matches!(&r.value, PropValue::Animation(a) if !matches!(&**a, crate::values::AnimationSpec::None))
            })
        }
        match self {
            Self::Static(s) => check(s),
            Self::Owned(o) => check(o),
        }
    }

    /// Returns `true` if any rule configures a live CSS transition (`transition-*` != none or `duration-* > 0`).
    pub fn has_transition_rule(&self) -> bool {
        if !self.prop_mask().contains(PropId::TransitionProperty)
            && !self.prop_mask().contains(PropId::TransitionDuration)
        {
            return false;
        }
        fn check<S: Storage>(data: &StyleSpecData<S>) -> bool {
            data.rules.as_ref().iter().any(|r| match &r.value {
                PropValue::TransitionProperty(tp) => {
                    !matches!(tp, crate::values::TransitionTargetSpec::None)
                }
                PropValue::TransitionDuration(d) => match d {
                    crate::values::DurationExpr::Ms(ms) => *ms > 0.0,
                    crate::values::DurationExpr::Token { .. } => true,
                    crate::values::DurationExpr::Initial => false,
                },
                _ => false,
            })
        }
        match self {
            Self::Static(s) => check(s),
            Self::Owned(o) => check(o),
        }
    }

    /// Returns `true` if any conditional or token-dependent rule sets padding or border width.
    pub fn has_conditional_padding_or_border_rule(&self) -> bool {
        let has_tokens = self.has_theme_tokens();
        fn check<S: Storage>(data: &StyleSpecData<S>, has_tokens: bool) -> bool {
            data.rules.as_ref().iter().any(|r| {
                matches!(
                    r.prop,
                    PropId::PaddingTop
                        | PropId::PaddingRight
                        | PropId::PaddingBottom
                        | PropId::PaddingLeft
                        | PropId::BorderTopWidth
                        | PropId::BorderRightWidth
                        | PropId::BorderBottomWidth
                        | PropId::BorderLeftWidth
                ) && (!r.predicate.is_base() || has_tokens)
            })
        }
        match self {
            Self::Static(s) => check(s, has_tokens),
            Self::Owned(o) => check(o, has_tokens),
        }
    }

    /// Returns `true` if any conditional or token-dependent rule sets text `color`.
    pub fn has_dynamic_text_color_rule(&self) -> bool {
        if !self.prop_mask().contains(PropId::Color) {
            return false;
        }
        let has_tokens = self.has_theme_tokens();
        fn check<S: Storage>(data: &StyleSpecData<S>, has_tokens: bool) -> bool {
            data.rules
                .as_ref()
                .iter()
                .any(|r| r.prop == PropId::Color && (!r.predicate.is_base() || has_tokens))
        }
        match self {
            Self::Static(s) => check(s, has_tokens),
            Self::Owned(o) => check(o, has_tokens),
        }
    }

    /// Returns `true` if any conditional rule targets an outer control-wrapper property
    /// (`transform`, `filter`, `margin`, `ring`, `cursor`, `pointer-events`, `outline`, `sr-only`,
    /// or `display: contents`).
    pub fn has_conditional_control_outer_rule(&self) -> bool {
        fn check<S: Storage>(data: &StyleSpecData<S>) -> bool {
            data.rules.as_ref().iter().any(|r| {
                !r.predicate.is_base()
                    && (matches!(
                        r.prop,
                        PropId::Transform
                            | PropId::TransformOrigin
                            | PropId::Perspective
                            | PropId::PerspectiveOrigin
                            | PropId::TransformStyle
                            | PropId::BackfaceVisibility
                            | PropId::Filter
                            | PropId::BackdropFilter
                            | PropId::MarginTop
                            | PropId::MarginRight
                            | PropId::MarginBottom
                            | PropId::MarginLeft
                            | PropId::Ring
                            | PropId::Cursor
                            | PropId::PointerEvents
                            | PropId::OutlineWidth
                            | PropId::OutlineColor
                            | PropId::OutlineStyle
                            | PropId::OutlineOffset
                            | PropId::SrOnly
                    ) || matches!(r.value, PropValue::Display(Display::Contents)))
            })
        }
        match self {
            Self::Static(s) => check(s),
            Self::Owned(o) => check(o),
        }
    }

    #[inline]
    pub fn rule_count(&self) -> usize {
        match self {
            Self::Static(s) => s.rules.len(),
            Self::Owned(o) => o.rules.len(),
        }
    }

    #[inline]
    pub fn get_divide_x(&self) -> Option<f32> {
        self.base_len(PropId::DivideX)
    }

    #[inline]
    pub fn get_divide_y(&self) -> Option<f32> {
        self.base_len(PropId::DivideY)
    }

    #[inline]
    pub fn get_divide_x_reverse(&self) -> bool {
        self.with_base_prop(PropId::DivideXReverse, |v| match v {
            BasePropRef::Static(PropValue::DivideXReverse(b))
            | BasePropRef::Owned(PropValue::DivideXReverse(b)) => *b,
            _ => false,
        })
        .unwrap_or(false)
    }

    #[inline]
    pub fn get_divide_y_reverse(&self) -> bool {
        self.with_base_prop(PropId::DivideYReverse, |v| match v {
            BasePropRef::Static(PropValue::DivideYReverse(b))
            | BasePropRef::Owned(PropValue::DivideYReverse(b)) => *b,
            _ => false,
        })
        .unwrap_or(false)
    }

    #[inline]
    pub fn get_divide_color(&self) -> Option<IssColor> {
        self.base_color(PropId::DivideColor)
    }

    #[inline]
    pub fn get_ring_inset(&self) -> bool {
        self.with_base_prop(PropId::Ring, |v| match v {
            BasePropRef::Static(PropValue::Ring(r)) => r.inset.unwrap_or(false),
            BasePropRef::Owned(PropValue::Ring(r)) => r.inset.unwrap_or(false),
            _ => false,
        })
        .unwrap_or(false)
    }

    #[inline]
    pub fn has_explicit_ring_color(&self) -> bool {
        self.with_base_prop(PropId::Ring, |v| match v {
            BasePropRef::Static(PropValue::Ring(r)) => matches!(
                r.color,
                Some(ref c)
                    if !matches!(c, ColorExpr::CurrentColor { .. } | ColorExpr::Inherit)
            ),
            BasePropRef::Owned(PropValue::Ring(r)) => matches!(
                r.color,
                Some(ref c)
                    if !matches!(c, ColorExpr::CurrentColor { .. } | ColorExpr::Inherit)
            ),
            _ => false,
        })
        .unwrap_or(false)
    }

    #[inline]
    pub fn has_explicit_inset_ring_color(&self) -> bool {
        self.with_base_prop(PropId::Ring, |v| match v {
            BasePropRef::Static(PropValue::Ring(r)) => matches!(
                r.inset_color,
                Some(ref c)
                    if !matches!(c, ColorExpr::CurrentColor { .. } | ColorExpr::Inherit)
            ),
            BasePropRef::Owned(PropValue::Ring(r)) => matches!(
                r.inset_color,
                Some(ref c)
                    if !matches!(c, ColorExpr::CurrentColor { .. } | ColorExpr::Inherit)
            ),
            _ => false,
        })
        .unwrap_or(false)
    }

    #[inline]
    pub fn get_ring_color_keyword(&self) -> Option<BorderColorKeyword> {
        self.with_base_prop(PropId::Ring, |v| match v {
            BasePropRef::Static(PropValue::Ring(r)) => match r.color {
                Some(ColorExpr::CurrentColor { .. }) => Some(BorderColorKeyword::Current),
                Some(ColorExpr::Inherit) => Some(BorderColorKeyword::Inherit),
                _ => None,
            },
            BasePropRef::Owned(PropValue::Ring(r)) => match r.color {
                Some(ColorExpr::CurrentColor { .. }) => Some(BorderColorKeyword::Current),
                Some(ColorExpr::Inherit) => Some(BorderColorKeyword::Inherit),
                _ => None,
            },
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_inset_ring_color(&self) -> Option<crate::style::ShadowColor> {
        self.with_base_prop(PropId::Ring, |v| match v {
            BasePropRef::Static(PropValue::Ring(r)) => r.inset_color.as_ref().and_then(|c| match c {
                ColorExpr::CurrentColor { .. } => Some(crate::style::ShadowColor::Current),
                ColorExpr::Inherit => Some(crate::style::ShadowColor::Inherit),
                other => eval_color_literal(other).map(crate::style::ShadowColor::Color),
            }),
            BasePropRef::Owned(PropValue::Ring(r)) => r.inset_color.as_ref().and_then(|c| match c {
                ColorExpr::CurrentColor { .. } => Some(crate::style::ShadowColor::Current),
                ColorExpr::Inherit => Some(crate::style::ShadowColor::Inherit),
                other => eval_color_literal(other).map(crate::style::ShadowColor::Color),
            }),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_cursor_custom(&self) -> Option<&str> {
        if !self.prop_mask().contains(PropId::Cursor) {
            return None;
        }
        fn extract<S: Storage>(data: &StyleSpecData<S>) -> Option<&str> {
            let mut out = None;
            for r in data.rules.as_ref() {
                if r.prop == PropId::Cursor && r.predicate.is_base()
                    && let PropValue::Cursor(CursorSpec::Url { src, .. }) = &r.value {
                        out = match src {
                            crate::values::ImageSource::LocalFile { path, .. } => {
                                Some(path.as_ref())
                            }
                            crate::values::ImageSource::InlineSvg { data } => Some(data.as_ref()),
                            crate::values::ImageSource::InlineBytes { .. } => None,
                        };
                    }
            }
            out
        }
        match self {
            Self::Static(s) => extract(s),
            Self::Owned(o) => extract(o),
        }
    }

    #[inline]
    pub fn get_tab_size(&self) -> Option<u8> {
        self.with_base_prop(PropId::TabSize, |v| match v {
            BasePropRef::Static(PropValue::TabSize(n))
            | BasePropRef::Owned(PropValue::TabSize(n)) => Some(*n),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_animation(&self) -> Option<crate::style::AnimationPreset> {
        if !self.prop_mask().contains(PropId::Animation) {
            return None;
        }
        self.with_base_prop(PropId::Animation, |v| match v {
            BasePropRef::Static(PropValue::Animation(a)) => Some(match &**a {
                crate::values::AnimationSpec::None => crate::style::AnimationPreset::None,
                crate::values::AnimationSpec::Spin => crate::style::AnimationPreset::Spin,
                crate::values::AnimationSpec::Ping => crate::style::AnimationPreset::Ping,
                crate::values::AnimationSpec::Pulse => crate::style::AnimationPreset::Pulse,
                crate::values::AnimationSpec::Bounce => crate::style::AnimationPreset::Bounce,
                crate::values::AnimationSpec::Custom { .. } => crate::style::AnimationPreset::Custom,
            }),
            BasePropRef::Owned(PropValue::Animation(a)) => Some(match &**a {
                crate::values::AnimationSpec::None => crate::style::AnimationPreset::None,
                crate::values::AnimationSpec::Spin => crate::style::AnimationPreset::Spin,
                crate::values::AnimationSpec::Ping => crate::style::AnimationPreset::Ping,
                crate::values::AnimationSpec::Pulse => crate::style::AnimationPreset::Pulse,
                crate::values::AnimationSpec::Bounce => crate::style::AnimationPreset::Bounce,
                crate::values::AnimationSpec::Custom { .. } => crate::style::AnimationPreset::Custom,
            }),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_list_style_type(&self) -> Option<crate::style::ListStyleType> {
        self.with_base_prop(PropId::ListStyleType, |v| match v {
            BasePropRef::Static(PropValue::ListStyleType(l)) => Some(match l {
                crate::values::ListStyleTypeSpec::None => crate::style::ListStyleType::None,
                crate::values::ListStyleTypeSpec::Disc => crate::style::ListStyleType::Disc,
                crate::values::ListStyleTypeSpec::Decimal => crate::style::ListStyleType::Decimal,
                crate::values::ListStyleTypeSpec::CounterName(_)
                | crate::values::ListStyleTypeSpec::Literal(_) => crate::style::ListStyleType::Custom,
            }),
            BasePropRef::Owned(PropValue::ListStyleType(l)) => Some(match l {
                crate::values::ListStyleTypeSpec::None => crate::style::ListStyleType::None,
                crate::values::ListStyleTypeSpec::Disc => crate::style::ListStyleType::Disc,
                crate::values::ListStyleTypeSpec::Decimal => crate::style::ListStyleType::Decimal,
                crate::values::ListStyleTypeSpec::CounterName(_)
                | crate::values::ListStyleTypeSpec::Literal(_) => crate::style::ListStyleType::Custom,
            }),
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_list_style_type_custom(&self) -> Option<&str> {
        if !self.prop_mask().contains(PropId::ListStyleType) {
            return None;
        }
        fn extract<S: Storage>(data: &StyleSpecData<S>) -> Option<&str> {
            let mut out = None;
            for r in data.rules.as_ref() {
                if r.prop == PropId::ListStyleType && r.predicate.is_base() {
                    match &r.value {
                        PropValue::ListStyleType(
                            crate::values::ListStyleTypeSpec::CounterName(s)
                            | crate::values::ListStyleTypeSpec::Literal(s),
                        ) => out = Some(s.as_ref()),
                        PropValue::ListStyleType(_) => out = None,
                        _ => {}
                    }
                }
            }
            out
        }
        match self {
            Self::Static(s) => extract(s),
            Self::Owned(o) => extract(o),
        }
    }

    #[inline]
    pub fn get_list_style_image(&self) -> Option<crate::style::ListStyleImage> {
        self.with_base_prop(PropId::ListStyleImage, |v| match v {
            BasePropRef::Static(PropValue::ListStyleImage(Some(_)))
            | BasePropRef::Owned(PropValue::ListStyleImage(Some(_))) => {
                Some(crate::style::ListStyleImage::Custom)
            }
            BasePropRef::Static(PropValue::ListStyleImage(None))
            | BasePropRef::Owned(PropValue::ListStyleImage(None)) => {
                Some(crate::style::ListStyleImage::None)
            }
            _ => None,
        })
        .flatten()
    }

    #[inline]
    pub fn get_list_style_image_custom(&self) -> Option<&str> {
        if !self.prop_mask().contains(PropId::ListStyleImage) {
            return None;
        }
        fn extract<S: Storage>(data: &StyleSpecData<S>) -> Option<&str> {
            let mut out = None;
            for r in data.rules.as_ref() {
                if r.prop == PropId::ListStyleImage && r.predicate.is_base()
                    && let PropValue::ListStyleImage(Some(src)) = &r.value {
                        out = match src {
                            crate::values::ImageSource::LocalFile { path, .. } => Some(path.as_ref()),
                            crate::values::ImageSource::InlineSvg { data } => Some(data.as_ref()),
                            crate::values::ImageSource::InlineBytes { .. } => None,
                        };
                    }
            }
            out
        }
        match self {
            Self::Static(s) => extract(s),
            Self::Owned(o) => extract(o),
        }
    }

    #[inline]
    pub fn margin_x_auto(&self) -> bool {
        (self.margin_auto_mask() & 0b1010) != 0
    }
}

pub fn atom_is_hover_or_active<S: Storage>(atom: &SelectorAtom<S>) -> bool {
    match atom {
        SelectorAtom::SelfState(s)
        | SelectorAtom::NotState(s)
        | SelectorAtom::HasState(s)
        | SelectorAtom::NotHas(s)
        | SelectorAtom::InState(s)
        | SelectorAtom::NotIn(s)
        | SelectorAtom::Group { state: s, .. }
        | SelectorAtom::GroupHas { state: s, .. }
        | SelectorAtom::GroupNot { state: s, .. }
        | SelectorAtom::NotGroup { state: s, .. }
        | SelectorAtom::Peer { state: s, .. }
        | SelectorAtom::PeerHas { state: s, .. }
        | SelectorAtom::PeerNot { state: s, .. }
        | SelectorAtom::NotPeer { state: s, .. } => {
            matches!(s, SimpleState::Hover | SimpleState::Active)
        }
        SelectorAtom::HasArbitrary(_)
        | SelectorAtom::GroupHasArbitrary { .. }
        | SelectorAtom::PeerHasArbitrary { .. }
        | SelectorAtom::NotArbitrary(_)
        | SelectorAtom::InArbitrary(_) => true,
        _ => false,
    }
}

fn extract_forwarded_rules(
    spec: &StyleSpec,
    direct: bool,
    parent_ctx: Option<&SelectorEvalContext>,
) -> Vec<Rule<OwnedStorage>> {
    fn extract<S: Storage>(
        data: &StyleSpecData<S>,
        direct: bool,
        parent_ctx: Option<&SelectorEvalContext>,
    ) -> Vec<Rule<OwnedStorage>> {
        if !data.predicate_flags.contains(PredicateFlags::HAS_CHAIN) {
            return Vec::new();
        }
        let mut out = Vec::new();
        for rule in data.rules.as_ref() {
            let chain = rule.predicate.chain.as_ref();
            let first_comb = chain
                .iter()
                .position(|a| matches!(a, SelectorAtom::DirectChild | SelectorAtom::AllDescendants));
            let Some(comb_idx) = first_comb else {
                continue;
            };
            let is_direct = matches!(chain[comb_idx], SelectorAtom::DirectChild);
            if is_direct != direct {
                continue;
            }
            if let Some(pctx) = parent_ctx {
                if !rule.dir.matches(pctx.direction) {
                    continue;
                }
                // Check parent-scoped conditions (before the combinator + media/vp/cq/state_mask).
                let parent_atoms: Vec<SelectorAtom<OwnedStorage>> = chain[..comb_idx]
                    .iter()
                    .map(SelectorAtom::to_owned_atom)
                    .collect();
                let mut parent_pred = rule.predicate.to_owned_predicate();
                parent_pred.chain = Arc::from(parent_atoms);
                if !pctx.matches_predicate(&parent_pred) {
                    continue;
                }
            }
            let child_atoms: Vec<SelectorAtom<OwnedStorage>> = if parent_ctx.is_some() {
                chain[comb_idx + 1..]
                    .iter()
                    .map(SelectorAtom::to_owned_atom)
                    .collect()
            } else {
                chain
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != comb_idx)
                    .map(|(_, a)| a.to_owned_atom())
                    .collect()
            };
            let mut child_pred = if parent_ctx.is_some() {
                let mut p = Predicate::base();
                // Keep parent specificity so `hover:*:` (specificity 1) beats child base (specificity 0).
                p.specificity = rule.predicate.specificity;
                p.state_band = rule.predicate.state_band;
                p.state_subrank = rule.predicate.state_subrank;
                p
            } else {
                rule.predicate.to_owned_predicate()
            };
            child_pred.chain = Arc::from(child_atoms);
            out.push(Rule {
                predicate: child_pred,
                dir: if parent_ctx.is_some() { DirMask::Both } else { rule.dir },
                prop: rule.prop,
                tier: rule.tier,
                order: rule.order,
                value: rule.value.to_owned_value(),
            });
        }
        out
    }
    match spec {
        StyleSpec::Static(s) => extract(s, direct, parent_ctx),
        StyleSpec::Owned(o) => extract(o, direct, parent_ctx),
    }
}

fn resolved_grid_bound_to_legacy(b: &ResolvedGridTrackBound) -> GridTrackBound {
    match b {
        ResolvedGridTrackBound::Auto => GridTrackBound::Auto,
        ResolvedGridTrackBound::MinContent => GridTrackBound::MinContent,
        ResolvedGridTrackBound::MaxContent => GridTrackBound::MaxContent,
        ResolvedGridTrackBound::Fr(f) => GridTrackBound::Fr(*f),
        ResolvedGridTrackBound::Length(ResolvedLength::Percent(p)) => GridTrackBound::Percent(*p),
        ResolvedGridTrackBound::Length(l) => GridTrackBound::Px(l.resolve_px(0.0)),
    }
}

fn resolved_grid_track_to_legacy(t: &ResolvedGridTrack) -> GridTrack {
    match t {
        ResolvedGridTrack::Auto => GridTrack::Auto,
        ResolvedGridTrack::MinContent => GridTrack::MinContent,
        ResolvedGridTrack::MaxContent => GridTrack::MaxContent,
        ResolvedGridTrack::Fr(f) => GridTrack::Fr(*f),
        ResolvedGridTrack::Length(ResolvedLength::Percent(p)) => GridTrack::Percent(*p),
        ResolvedGridTrack::Length(l) => GridTrack::Px(l.resolve_px(0.0)),
        ResolvedGridTrack::MinMax { min, max } => GridTrack::MinMax(
            resolved_grid_bound_to_legacy(min),
            resolved_grid_bound_to_legacy(max),
        ),
    }
}

fn resolved_grid_template_to_legacy(tpl: &ResolvedGridTemplate) -> GridTemplate {
    match tpl {
        ResolvedGridTemplate::None => GridTemplate::None,
        ResolvedGridTemplate::Subgrid => GridTemplate::Subgrid,
        ResolvedGridTemplate::RepeatEqual(n) => GridTemplate::RepeatEqual((*n).min(u16::from(u8::MAX)) as u8),
        ResolvedGridTemplate::Tracks(ts) => {
            let tracks: Vec<GridTrack> = ts.iter().map(resolved_grid_track_to_legacy).collect();
            GridTemplate::from_tracks(&tracks)
        }
        ResolvedGridTemplate::AutoRepeat { tracks, .. } => {
            let legacy: Vec<GridTrack> = tracks.iter().map(resolved_grid_track_to_legacy).collect();
            GridTemplate::from_tracks(&legacy)
        }
    }
}

impl<'a> StyleRef<'a> {
    #[inline] pub fn space_x(&self) -> Option<f32> { self.inner.get_space_x() }
    #[inline] pub fn space_y(&self) -> Option<f32> { self.inner.get_space_y() }
    #[inline] pub fn space_x_reverse(&self) -> bool { self.inner.get_space_x_reverse() }
    #[inline] pub fn space_y_reverse(&self) -> bool { self.inner.get_space_y_reverse() }
    #[inline] pub fn gap(&self) -> Option<f32> { self.inner.get_gap() }
    #[inline] pub fn gap_x(&self) -> Option<f32> { self.inner.get_gap_x() }
    #[inline] pub fn gap_y(&self) -> Option<f32> { self.inner.get_gap_y() }
    #[inline] pub fn flex_wrap(&self) -> Option<FlexWrap> { self.inner.get_flex_wrap() }
    #[inline] pub fn aspect_ratio(&self) -> Option<AspectRatio> { self.inner.get_aspect_ratio() }
    #[inline] pub fn columns(&self) -> Option<Columns> { self.inner.get_columns() }
    #[inline] pub fn column_fill(&self) -> Option<ColumnFill> { self.inner.column_fill() }
    #[inline] pub fn column_span(&self) -> Option<ColumnSpan> { self.inner.column_span() }
    #[inline] pub fn resolved_column_rule(&self) -> Option<crate::values::ResolvedColumnRule> { self.inner.resolved_column_rule() }
    #[inline] pub fn order(&self) -> Option<i32> { self.inner.get_order() }
    #[inline] pub fn bg(&self) -> Option<IssColor> { self.inner.get_bg() }
    #[inline] pub fn light_dark_color(&self, prop: crate::schema::PropId) -> Option<(IssColor, IssColor)> { self.inner.get_light_dark_color(prop) }
    #[inline] pub fn current_color_alpha(&self, prop: crate::schema::PropId) -> Option<f32> { self.inner.get_current_color_alpha(prop) }
    #[inline] pub fn bg_size(&self) -> Option<BgSize> { self.inner.get_bg_size() }
    #[inline] pub fn opacity(&self) -> Option<f32> { self.inner.get_opacity() }
    #[inline] pub fn bg_repeat(&self) -> Option<BgRepeat> { self.inner.get_bg_repeat() }
    #[inline] pub fn text_wrap(&self) -> Option<TextWrap> { self.inner.get_text_wrap() }
    #[inline] pub fn border_collapse(&self) -> Option<BorderCollapse> { self.inner.get_border_collapse() }
    #[inline] pub fn outline_color(&self) -> Option<OutlineColor> { self.inner.get_outline_color() }
    #[inline] pub fn outline_offset(&self) -> Option<f32> { self.inner.get_outline_offset() }
    #[inline] pub fn border_color(&self) -> Option<IssColor> { self.inner.get_border_color() }
    #[inline] pub fn has_explicit_ring_color(&self) -> bool { self.inner.has_explicit_ring_color() }
    #[inline] pub fn has_explicit_inset_ring_color(&self) -> bool { self.inner.has_explicit_inset_ring_color() }
    #[inline] pub fn ring_color(&self) -> Option<IssColor> { self.inner.get_ring_color() }
    #[inline] pub fn text_color(&self) -> Option<IssColor> { self.inner.get_text_color() }
    #[inline] pub fn font_family_custom(&self) -> Option<&str> { self.inner.get_font_family_custom() }
    #[inline] pub fn line_clamp(&self) -> Option<LineClamp> { self.inner.get_line_clamp() }
    #[inline] pub fn content_str(&self) -> Option<&str> { self.inner.get_content_str() }
    #[inline] pub fn truncate(&self) -> bool { self.inner.get_truncate() }
    #[inline] pub fn border_spacing_x(&self) -> Option<f32> { self.inner.get_border_spacing_x() }
    #[inline] pub fn border_spacing_y(&self) -> Option<f32> { self.inner.get_border_spacing_y() }
    #[inline] pub fn zoom(&self) -> Option<f32> { self.inner.get_zoom() }
    #[inline] pub fn resize(&self) -> Option<Resize> { self.inner.get_resize() }
    #[inline] pub fn decoration_color(&self) -> Option<crate::style::DecorationColor> { self.inner.get_decoration_color() }
    #[inline] pub fn font_feature_settings(&self) -> Option<String> { self.inner.get_font_feature_settings() }
    #[inline] pub fn whitespace_nowrap(&self) -> bool { self.inner.get_whitespace_nowrap() }
    #[inline] pub fn divide_x(&self) -> Option<f32> { self.inner.get_divide_x() }
    #[inline] pub fn divide_y(&self) -> Option<f32> { self.inner.get_divide_y() }
    #[inline] pub fn divide_x_reverse(&self) -> bool { self.inner.get_divide_x_reverse() }
    #[inline] pub fn divide_y_reverse(&self) -> bool { self.inner.get_divide_y_reverse() }
    #[inline] pub fn divide_color(&self) -> Option<IssColor> { self.inner.get_divide_color() }
    #[inline] pub fn ring_inset(&self) -> bool { self.inner.get_ring_inset() }
    #[inline] pub fn ring_color_keyword(&self) -> Option<BorderColorKeyword> { self.inner.get_ring_color_keyword() }
    #[inline] pub fn inset_ring_color(&self) -> Option<crate::style::ShadowColor> { self.inner.get_inset_ring_color() }
    #[inline] pub fn cursor_custom(&self) -> Option<&str> { self.inner.get_cursor_custom() }
    #[inline] pub fn tab_size(&self) -> Option<u8> { self.inner.get_tab_size() }
    #[inline] pub fn touch_action(&self) -> TouchAction { self.inner.touch_action().unwrap_or(TouchAction::EMPTY) }
    #[inline] pub fn font_variant_numeric(&self) -> FontVariantNumeric { self.inner.font_variant_numeric().unwrap_or(FontVariantNumeric::NORMAL) }
    #[inline] pub fn list_style_type(&self) -> Option<crate::style::ListStyleType> { self.inner.get_list_style_type() }
    #[inline] pub fn list_style_type_custom(&self) -> Option<&str> { self.inner.get_list_style_type_custom() }
    #[inline] pub fn list_style_image(&self) -> Option<crate::style::ListStyleImage> { self.inner.get_list_style_image() }
    #[inline] pub fn list_style_image_custom(&self) -> Option<&str> { self.inner.get_list_style_image_custom() }
    #[inline] pub fn overflow_clip_margin(&self) -> Option<f32> { self.inner.overflow_clip_margin() }
    #[inline]
    pub fn creates_stacking_context(&self) -> bool {
        if !self.inner.prop_mask().intersects(crate::schema::PropBitSet::AFFECTS_STACKING) {
            return false;
        }
        self.inner.compute_default().creates_stacking_context()
    }

    #[inline]
    pub fn creates_backdrop_root(&self) -> bool {
        if !self.inner.prop_mask().intersects(crate::schema::PropBitSet::AFFECTS_STACKING) {
            return false;
        }
        self.inner.compute_default().creates_backdrop_root()
    }

    #[inline]
    pub fn clip_path(&self) -> Option<crate::values::ClipShape> {
        if !self.inner.prop_mask().contains(PropId::ClipPath) {
            return None;
        }
        self.inner
            .compute_default()
            .effects
            .as_deref()
            .map(|e| e.clip_path.clone())
            .filter(|c| !c.is_none())
    }
}

fn eval_svg_paint<S: Storage>(p: &crate::values::SvgPaintSpec<S>) -> Option<SvgPaint> {
    match p {
        crate::values::SvgPaintSpec::Unset => None,
        crate::values::SvgPaintSpec::None => Some(SvgPaint::None),
        crate::values::SvgPaintSpec::Inherit => Some(SvgPaint::Inherit),
        crate::values::SvgPaintSpec::Current => Some(SvgPaint::Current),
        crate::values::SvgPaintSpec::Color(c) => eval_color_literal(c).map(SvgPaint::Color),
    }
}

#[cfg(test)]
mod q2_tests {
    use super::*;

    #[test]
    fn packed_linear_lengths_never_wrap_i16() {
        // `px * 8` and `pct * 100` that exceed `i16` must be rejected, not saturated or wrapped.
        assert_eq!(pack_linear_length(50.0, 9000.0), None);
        assert_eq!(pack_linear_length(400.0, 10.0), None);
        assert_eq!(pack_linear_length(f32::NAN, 1.0), None);
        assert_eq!(pack_linear_length(50.0, 12.0), Some(IssLength::CalcLinear(5_000, 96)));
        assert_eq!(pack_linear_length(0.0, -12.0), Some(IssLength::Px(-12.0)));
    }

    #[test]
    fn resolved_calc_summary_rejects_non_linear_tapes() {
        use crate::values::ResolvedCalcOp as Op;
        let min_pct_px = ResolvedLength::Calc(crate::storage::SmallCopyCow::from_vec(vec![
            Op::Percent(100.0),
            Op::Px(400.0),
            Op::Min,
        ]));
        assert_eq!(resolved_length_to_iss(min_pct_px), IssLength::Auto);
        let linear = ResolvedLength::Calc(crate::storage::SmallCopyCow::from_vec(vec![
            Op::Percent(100.0),
            Op::Px(32.0),
            Op::Sub,
        ]));
        assert_eq!(resolved_length_to_iss(linear), IssLength::CalcLinear(10_000, -256));
    }
}

