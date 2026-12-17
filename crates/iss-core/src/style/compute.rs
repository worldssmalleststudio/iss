//! Ladybird-inspired 3-phase [`StyleSpec::compute`] engine (Gate (b): exhaustive match on
//! every [`PropValue<S>`] variant with zero wildcards).
//!
//! - **Phase 0 (Token Cascade):** resolves matching `TokenRule<S>` entries (including conditional
//!   breakpoints and `Alias` chains with cycle detection) into structurally shared `Arc<TokenTable>`.
//! - **Phase 1 (Inherited Font, Direction & Color):** fast-skips in O(1) when no inherited text
//!   properties are present; otherwise resolves `direction`, `font-size`, `line-height`, `color`.
//! - **Phase 2 (All Remaining Longhands):** resolves active rules in active direction, folding
//!   `rem`/`em`/`lh`/viewport/container units, `TokenTable` lookups, flat RPN `calc()`, and
//!   all 6 Reset-Barrier slot families into flat, structurally shared [`ComputedStyle`].

#![deny(clippy::wildcard_enum_match_arm, unreachable_patterns)]

use std::sync::Arc;

use crate::color::IssColor;
use crate::schema::{PropBitSet, PropId, PropValue};
use crate::storage::{OwnedStorage, SmallCopyCow, SmallCow, Storage};
use crate::style::computed::{
    ComputedAnimation, ComputedEffects, ComputedInteraction, ComputedLayout, ComputedStyle,
    ComputedSurface, ComputedText, ComputedTextReset, EvalEnv, InheritedEnv,
};
use crate::style::spec::{
    MediaFlags, Predicate, Rule, StyleSpec, StyleSpecData, TokenRule,
};
use crate::style::{
    BgAttachment, BgBlendMode, BgClip, BgOrigin, BgRepeat, BgSize, BorderStyle, GradientInterp,
    IssDirection,
    MaskClip, MaskComposite, MaskMode, MaskOrigin, MaskRepeat, OutlineStyle, PseudoElement,
    RadialExtent, RadialShape, SelectorEvalContext, ShadowPreset,
};
use crate::token::{TokenExpr, TokenId, TokenTable, TokenValue};
use crate::values::{
    resolve_gradient_to_concrete, resolve_image_source, BackgroundStack, BgImageDecl, BoxShadowDecl,
    BoxShadowList, ClipRadius,
    ClipRadiusSpec, ClipShape, ClipShapeSpec, ColorExpr, ColorOrAuto, ComputedBgLayer,
    ComputedMaskLayer, ConcreteGradient, DropShadowOp, FilterChain, FilterChainSpec, FilterDecl,
    FilterOp, FilterOpSpec, FontFamilyEntry, FontFamilyEntrySpec, GradientKind, GradientSpec,
    GradientStopSpec,
    GridTemplateSpec, GridTrackBoundSpec, GridTrackSpec, LengthExpr, LetterSpacingExpr,
    LineHeightExpr, LinearDirection, MaskImageDecl, MaskStack, OffsetExpr, PaintImage,
    PaintImageSpec, RadialSizeSpec, ResolvedBorderImage, ResolvedBorderImageOutset,
    ResolvedBorderImageOutsetDim, ResolvedBorderImageWidth, ResolvedBorderImageWidthDim,
    ResolvedBoxShadow, ResolvedColumnRule, ResolvedCornerRadius, ResolvedGradientKind,
    ResolvedGradientStop,
    ResolvedGridTemplate, ResolvedGridTrack, ResolvedGridTrackBound, ResolvedLength,
    ResolvedLineHeight, ResolvedOffset, ResolvedOutline, ResolvedRing, ResolvedScrollbarColors,
    ResolvedSize, RingDecl, ScrollbarColorsSpec, SizeExpr, TransformDecl, TransformList,
    TransformOp, TransformOpSpec, ViaSlot,
};
use crate::DEFAULT_RING_COLOR;

impl<S: Storage> Predicate<S> {
    /// Returns `true` when this predicate matches the live evaluation environment `env`.
    #[inline]
    pub fn matches(&self, env: &EvalEnv) -> bool {
        if self.vp_min_q != 0 {
            let min_px = f32::from(self.vp_min_q) * 0.5;
            if env.viewport_w_px < min_px {
                return false;
            }
        }
        if self.vp_max_q != 0 {
            let max_px = f32::from(u16::MAX.saturating_sub(self.vp_max_q)) * 0.5;
            if env.viewport_w_px >= max_px {
                return false;
            }
        }
        if self.cq_min_q != 0 {
            let min_px = f32::from(self.cq_min_q) * 0.5;
            if env.container_w_px < min_px {
                return false;
            }
        }
        if self.cq_max_q != 0 {
            let max_px = f32::from(u16::MAX.saturating_sub(self.cq_max_q)) * 0.5;
            if env.container_w_px >= max_px {
                return false;
            }
        }
        if self.media_flags != MediaFlags::NONE {
            if (self.media_flags & MediaFlags::DARK) != 0 && !env.dark {
                return false;
            }
            if (self.media_flags & MediaFlags::MOTION_REDUCE) != 0 && !env.reduced_motion {
                return false;
            }
            if (self.media_flags & MediaFlags::MOTION_SAFE) != 0 && env.reduced_motion {
                return false;
            }
            if (self.media_flags & MediaFlags::CONTRAST_MORE) != 0 && !env.contrast_more {
                return false;
            }
            if (self.media_flags & MediaFlags::CONTRAST_LESS) != 0 && !env.contrast_less {
                return false;
            }
            if (self.media_flags & MediaFlags::FORCED_COLORS) != 0 && !env.forced_colors {
                return false;
            }
        }
        if !self.state_mask.is_empty() && !env.states.contains(self.state_mask) {
            return false;
        }
        // Reject pseudo-element, child/descendant combinator, and extended selector chains
        // when no `SelectorEvalContext` is supplied.
        if !self.chain.as_ref().is_empty() {
            return false;
        }
        true
    }

    /// Returns `true` when this predicate matches `(env, sel_ctx, target_pseudo)`.
    #[inline]
    pub fn matches_with_ctx(
        &self,
        env: &EvalEnv,
        sel_ctx: Option<&SelectorEvalContext>,
        target_pseudo: Option<PseudoElement>,
    ) -> bool {
        if let Some(ctx) = sel_ctx {
            ctx.matches_predicate_with_pseudo(self, target_pseudo)
        } else if target_pseudo.is_some() {
            false
        } else {
            self.matches(env)
        }
    }
}

struct ResolveCtx<'a> {
    env: &'a EvalEnv,
    tokens: &'a TokenTable,
    font_size_px: f32,
    line_height_px: f32,
    current_color: IssColor,
    inherited_color: IssColor,
    inherited_accent_color: Option<IssColor>,
    /// Used `color-scheme` is dark, selecting the dark branch of CSS Color 5 `light-dark()`.
    dark_scheme: bool,
}

/// Whether a used `color-scheme` selects the dark branch of `light-dark()`: explicit `dark` /
/// `only dark` always does, explicit `light` / `only light` never does, and `normal` /
/// `light dark` follow the environment's preferred scheme (`EvalEnv::dark`).
#[inline]
fn scheme_is_dark(scheme: crate::style::ColorScheme, env: &EvalEnv) -> bool {
    use crate::style::ColorScheme;
    match scheme {
        ColorScheme::Dark | ColorScheme::OnlyDark => true,
        ColorScheme::Light | ColorScheme::OnlyLight => false,
        ColorScheme::Normal | ColorScheme::LightDark => env.dark,
    }
}

impl<'a> ResolveCtx<'a> {
    #[inline]
    fn length<S: Storage>(&self, expr: &LengthExpr<S>) -> ResolvedLength {
        expr.resolve_with_container_axes(
            self.env.root_font_size_px,
            self.font_size_px,
            self.line_height_px,
            self.env.viewport_w_px,
            self.env.viewport_h_px,
            self.env.container_w_px,
            self.env.container_h_px,
            self.env.container_vertical,
            |id| self.tokens.get_length(id),
        )
    }

    #[inline]
    fn length_px<S: Storage>(&self, expr: &LengthExpr<S>) -> f32 {
        self.length(expr).resolve_px(0.0)
    }

    #[inline]
    fn color<S: Storage>(&self, expr: &ColorExpr<S>) -> Option<IssColor> {
        expr.resolve_with_scheme(
            self.current_color,
            self.inherited_color,
            self.dark_scheme,
            |id| self.tokens.get_color(id),
        )
    }

    #[inline]
    fn size<S: Storage>(&self, expr: &SizeExpr<S>) -> ResolvedSize {
        match expr {
            SizeExpr::Auto => ResolvedSize::Auto,
            SizeExpr::None => ResolvedSize::None,
            SizeExpr::Length(l) => ResolvedSize::Length(self.length(l)),
            SizeExpr::MinContent => ResolvedSize::MinContent,
            SizeExpr::MaxContent => ResolvedSize::MaxContent,
            SizeExpr::FitContent => ResolvedSize::FitContent,
            SizeExpr::Ch(v) => ResolvedSize::Ch(*v),
        }
    }

    #[inline]
    fn offset<S: Storage>(&self, expr: &OffsetExpr<S>) -> ResolvedOffset {
        match expr {
            OffsetExpr::Auto => ResolvedOffset::Auto,
            OffsetExpr::Length(l) => ResolvedOffset::Length(self.length(l)),
        }
    }

    fn grid_track_bound<S: Storage>(&self, b: &GridTrackBoundSpec<S>) -> ResolvedGridTrackBound {
        match b {
            GridTrackBoundSpec::Auto => ResolvedGridTrackBound::Auto,
            GridTrackBoundSpec::MinContent => ResolvedGridTrackBound::MinContent,
            GridTrackBoundSpec::MaxContent => ResolvedGridTrackBound::MaxContent,
            GridTrackBoundSpec::Fr(v) => ResolvedGridTrackBound::Fr(*v),
            GridTrackBoundSpec::Length(l) => ResolvedGridTrackBound::Length(self.length(l)),
        }
    }

    fn grid_track<S: Storage>(&self, t: &GridTrackSpec<S>) -> ResolvedGridTrack {
        match t {
            GridTrackSpec::Auto => ResolvedGridTrack::Auto,
            GridTrackSpec::MinContent => ResolvedGridTrack::MinContent,
            GridTrackSpec::MaxContent => ResolvedGridTrack::MaxContent,
            GridTrackSpec::Fr(v) => ResolvedGridTrack::Fr(*v),
            GridTrackSpec::Length(l) => ResolvedGridTrack::Length(self.length(l)),
            GridTrackSpec::MinMax { min, max } => ResolvedGridTrack::MinMax {
                min: self.grid_track_bound(min),
                max: self.grid_track_bound(max),
            },
        }
    }

    fn grid_template<S: Storage>(&self, tpl: &GridTemplateSpec<S>) -> ResolvedGridTemplate {
        match tpl {
            GridTemplateSpec::None => ResolvedGridTemplate::None,
            GridTemplateSpec::Subgrid => ResolvedGridTemplate::Subgrid,
            GridTemplateSpec::RepeatEqual(n) => ResolvedGridTemplate::RepeatEqual(*n),
            GridTemplateSpec::Tracks(ts) => {
                let resolved: Vec<ResolvedGridTrack> =
                    ts.as_ref().iter().map(|t| self.grid_track(t)).collect();
                ResolvedGridTemplate::Tracks(SmallCow::from_vec(resolved))
            }
            GridTemplateSpec::AutoRepeat { kind, tracks } => {
                let resolved: Vec<ResolvedGridTrack> =
                    tracks.as_ref().iter().map(|t| self.grid_track(t)).collect();
                ResolvedGridTemplate::AutoRepeat {
                    kind: *kind,
                    tracks: SmallCow::from_vec(resolved),
                }
            }
        }
    }

    fn filter_decl<S: Storage>(&self, decl: &FilterDecl<S>) -> FilterChain {
        match decl {
            FilterDecl::Explicit(FilterChainSpec::Concrete(ops)) => S::to_small_copy_cow(ops),
            FilterDecl::Explicit(FilterChainSpec::Expr(ops)) => {
                let resolved: Vec<FilterOp> = ops
                    .as_ref()
                    .iter()
                    .map(|op| match op {
                        FilterOpSpec::Blur(l) => FilterOp::Blur(self.length_px(l).max(0.0)),
                        FilterOpSpec::Brightness(v) => FilterOp::Brightness(*v),
                        FilterOpSpec::Contrast(v) => FilterOp::Contrast(*v),
                        FilterOpSpec::Grayscale(v) => FilterOp::Grayscale(*v),
                        FilterOpSpec::HueRotateDeg(v) => FilterOp::HueRotateDeg(*v),
                        FilterOpSpec::Invert(v) => FilterOp::Invert(*v),
                        FilterOpSpec::Opacity(v) => FilterOp::Opacity(*v),
                        FilterOpSpec::Saturate(v) => FilterOp::Saturate(*v),
                        FilterOpSpec::Sepia(v) => FilterOp::Sepia(*v),
                        FilterOpSpec::DropShadow {
                            offset_x,
                            offset_y,
                            blur_sigma,
                            color,
                        } => FilterOp::DropShadow(DropShadowOp {
                            offset_x: self.length_px(offset_x),
                            offset_y: self.length_px(offset_y),
                            blur_sigma: self.length_px(blur_sigma).max(0.0),
                            color: self.color(color).unwrap_or(self.current_color),
                        }),
                    })
                    .collect();
                SmallCopyCow::from_vec(resolved)
            }
            FilterDecl::Slots { slots, .. } => {
                // Canonical Tailwind CSS v4 filter utility evaluation order.
                let mut ops = Vec::with_capacity(4);
                if let Some(ref b) = slots.blur {
                    let px = self.length_px(b).max(0.0);
                    if px > 0.0 {
                        ops.push(FilterOp::Blur(px));
                    }
                }
                if let Some(v) = slots.brightness
                    && (v - 1.0).abs() > 1e-4 {
                        ops.push(FilterOp::Brightness(v));
                    }
                if let Some(v) = slots.contrast
                    && (v - 1.0).abs() > 1e-4 {
                        ops.push(FilterOp::Contrast(v));
                    }
                if let Some(v) = slots.grayscale
                    && v > 0.0 {
                        ops.push(FilterOp::Grayscale(v));
                    }
                if let Some(v) = slots.hue_rotate_deg
                    && v.abs() > 1e-4 {
                        ops.push(FilterOp::HueRotateDeg(v));
                    }
                if let Some(v) = slots.invert
                    && v > 0.0 {
                        ops.push(FilterOp::Invert(v));
                    }
                if let Some(v) = slots.opacity
                    && (v - 1.0).abs() > 1e-4 {
                        ops.push(FilterOp::Opacity(v));
                    }
                if let Some(v) = slots.saturate
                    && (v - 1.0).abs() > 1e-4 {
                        ops.push(FilterOp::Saturate(v));
                    }
                if let Some(v) = slots.sepia
                    && v > 0.0 {
                        ops.push(FilterOp::Sepia(v));
                    }
                if let Some(ds) = slots.drop_shadow {
                    ops.push(FilterOp::DropShadow(ds));
                } else if let Some(preset) = slots.drop_shadow_preset
                    && let Some((ox, oy, blur, default_alpha)) = preset.layer() {
                        let base_col = slots
                            .drop_shadow_color
                            .as_ref()
                            .and_then(|c| self.color(c));
                        let color = match base_col {
                            Some(c) => match slots.drop_shadow_alpha {
                                Some(a) => c.with_opacity(a),
                                None => c,
                            },
                            None => IssColor::BLACK
                                .with_opacity(slots.drop_shadow_alpha.unwrap_or(default_alpha)),
                        };
                        ops.push(FilterOp::DropShadow(DropShadowOp {
                            offset_x: ox,
                            offset_y: oy,
                            blur_sigma: blur,
                            color,
                        }));
                    }
                SmallCopyCow::from_vec(ops)
            }
        }
    }

    fn transform_decl<S: Storage>(&self, decl: &TransformDecl<S>) -> TransformList {
        let split_axis = |l: &LengthExpr<S>| -> (f32, f32) {
            match self.length(l) {
                ResolvedLength::Px(px) => (px, 0.0),
                ResolvedLength::Percent(pct) => (0.0, pct),
                ResolvedLength::Linear { pct, px } => (px, pct),
                other => (other.resolve_px(0.0), 0.0),
            }
        };
        match decl {
            TransformDecl::None => TransformList::EMPTY,
            TransformDecl::Explicit(ops) => {
                let mut resolved: Vec<TransformOp> = Vec::with_capacity(ops.as_ref().len());
                for op in ops.as_ref() {
                    match op {
                        TransformOpSpec::Translate3d(x, y, z) => {
                            let (px, pct_x) = split_axis(x);
                            let (py, pct_y) = split_axis(y);
                            let pz = self.length_px(z);
                            if pct_x != 0.0 || pct_y != 0.0 {
                                resolved.push(TransformOp::TranslatePct(pct_x, pct_y));
                            }
                            if px != 0.0 || py != 0.0 || pz != 0.0 || (pct_x == 0.0 && pct_y == 0.0)
                            {
                                resolved.push(TransformOp::Translate3d(px, py, pz));
                            }
                        }
                        TransformOpSpec::Scale3d(x, y, z) => {
                            resolved.push(TransformOp::Scale3d(*x, *y, *z));
                        }
                        TransformOpSpec::Rotate3d(x, y, z, deg) => {
                            resolved.push(TransformOp::Rotate3d(*x, *y, *z, *deg));
                        }
                        TransformOpSpec::Skew(x, y) => {
                            resolved.push(TransformOp::Skew(*x, *y));
                        }
                        TransformOpSpec::Perspective(l) => {
                            resolved.push(TransformOp::Perspective(self.length_px(l)));
                        }
                        TransformOpSpec::Matrix3d(m) => {
                            resolved.push(TransformOp::Matrix3d(*m));
                        }
                    }
                }
                SmallCopyCow::from_vec(resolved)
            }
            TransformDecl::Slots { slots, .. } => {
                let mut ops = Vec::with_capacity(6);
                if slots.translate_x.is_some()
                    || slots.translate_y.is_some()
                    || slots.translate_z.is_some()
                {
                    let (px, pct_x) = slots
                        .translate_x
                        .as_ref()
                        .map_or((0.0, 0.0), split_axis);
                    let (py, pct_y) = slots
                        .translate_y
                        .as_ref()
                        .map_or((0.0, 0.0), split_axis);
                    let pz = slots
                        .translate_z
                        .as_ref()
                        .map_or(0.0, |l| self.length_px(l));
                    if pct_x != 0.0 || pct_y != 0.0 {
                        ops.push(TransformOp::TranslatePct(pct_x, pct_y));
                    }
                    if px != 0.0 || py != 0.0 || pz != 0.0 {
                        ops.push(TransformOp::Translate3d(px, py, pz));
                    }
                }
                if let Some(rz) = slots.rotate_z_deg {
                    ops.push(TransformOp::Rotate3d(0.0, 0.0, 1.0, rz));
                }
                if slots.scale_x.is_some() || slots.scale_y.is_some() || slots.scale_z.is_some() {
                    ops.push(TransformOp::Scale3d(
                        slots.scale_x.unwrap_or(1.0),
                        slots.scale_y.unwrap_or(1.0),
                        slots.scale_z.unwrap_or(1.0),
                    ));
                }
                if let Some(rx) = slots.rotate_x_deg {
                    ops.push(TransformOp::Rotate3d(1.0, 0.0, 0.0, rx));
                }
                if let Some(ry) = slots.rotate_y_deg {
                    ops.push(TransformOp::Rotate3d(0.0, 1.0, 0.0, ry));
                }
                if let Some(kx) = slots.skew_x_deg {
                    ops.push(TransformOp::Skew(kx, 0.0));
                }
                if let Some(ky) = slots.skew_y_deg {
                    ops.push(TransformOp::Skew(0.0, ky));
                }
                SmallCopyCow::from_vec(ops)
            }
        }
    }

    fn box_shadow_decl<S: Storage>(&self, decl: &BoxShadowDecl<S>) -> BoxShadowList {
        match decl {
            BoxShadowDecl::None => BoxShadowList::EMPTY,
            BoxShadowDecl::Explicit(items) => {
                let resolved: Vec<ResolvedBoxShadow> = items
                    .as_ref()
                    .iter()
                    .map(|item| ResolvedBoxShadow {
                        inset: item.inset,
                        offset_x: self.length_px(&item.offset_x),
                        offset_y: self.length_px(&item.offset_y),
                        blur: self.length_px(&item.blur).max(0.0),
                        spread: self.length_px(&item.spread),
                        color: self.color(&item.color).unwrap_or(self.current_color),
                    })
                    .collect();
                SmallCopyCow::from_vec(resolved)
            }
            BoxShadowDecl::Slots { slots, .. } => {
                let mut out = Vec::new();
                if let Some(preset) = slots.outer_preset
                    && !matches!(preset, ShadowPreset::None | ShadowPreset::Custom) {
                        let base_color = slots
                            .outer_color
                            .as_ref()
                            .and_then(|c| self.color(c));
                        for &(ox, oy, blur, spread, default_alpha) in preset.layers() {
                            let color = match base_color {
                                Some(c) => match slots.outer_alpha {
                                    Some(a) => c.with_opacity(a),
                                    None => c,
                                },
                                None => IssColor::BLACK
                                    .with_opacity(slots.outer_alpha.unwrap_or(default_alpha)),
                            };
                            out.push(ResolvedBoxShadow {
                                inset: false,
                                offset_x: ox,
                                offset_y: oy,
                                blur,
                                spread,
                                color,
                            });
                        }
                    }
                if let Some(preset) = slots.inset_preset
                    && !matches!(preset, ShadowPreset::None | ShadowPreset::Custom) {
                        let base_color = slots
                            .inset_color
                            .as_ref()
                            .and_then(|c| self.color(c));
                        for &(ox, oy, blur, spread, default_alpha) in preset.inset_layers() {
                            let color = match base_color {
                                Some(c) => match slots.inset_alpha {
                                    Some(a) => c.with_opacity(a),
                                    None => c,
                                },
                                None => IssColor::BLACK
                                    .with_opacity(slots.inset_alpha.unwrap_or(default_alpha)),
                            };
                            out.push(ResolvedBoxShadow {
                                inset: true,
                                offset_x: ox,
                                offset_y: oy,
                                blur,
                                spread,
                                color,
                            });
                        }
                    }
                SmallCopyCow::from_vec(out)
            }
        }
    }

    fn text_shadow_decl<S: Storage>(&self, decl: &BoxShadowDecl<S>) -> BoxShadowList {
        match decl {
            BoxShadowDecl::None => BoxShadowList::EMPTY,
            BoxShadowDecl::Explicit(_) => self.box_shadow_decl(decl),
            BoxShadowDecl::Slots { slots, .. } => {
                let mut out = Vec::new();
                if let Some(preset) = slots.outer_preset {
                    let ts_preset = match preset {
                        ShadowPreset::None => crate::TextShadowPreset::None,
                        ShadowPreset::TwoXs => crate::TextShadowPreset::TwoXs,
                        ShadowPreset::Xs => crate::TextShadowPreset::Xs,
                        ShadowPreset::Sm => crate::TextShadowPreset::Sm,
                        ShadowPreset::Md => crate::TextShadowPreset::Md,
                        ShadowPreset::Lg => crate::TextShadowPreset::Lg,
                        ShadowPreset::Xl | ShadowPreset::TwoXl | ShadowPreset::Custom => {
                            crate::TextShadowPreset::Custom
                        }
                    };
                    if !matches!(
                        ts_preset,
                        crate::TextShadowPreset::None | crate::TextShadowPreset::Custom
                    ) {
                        let base_color = slots.outer_color.as_ref().and_then(|c| self.color(c));
                        for &(ox, oy, blur, default_alpha) in ts_preset.layers() {
                            let color = match base_color {
                                Some(c) => match slots.outer_alpha {
                                    Some(a) => c.with_opacity(a),
                                    None => c,
                                },
                                None => IssColor::BLACK
                                    .with_opacity(slots.outer_alpha.unwrap_or(default_alpha)),
                            };
                            out.push(ResolvedBoxShadow {
                                inset: false,
                                offset_x: ox,
                                offset_y: oy,
                                blur,
                                spread: 0.0,
                                color,
                            });
                        }
                    }
                }
                SmallCopyCow::from_vec(out)
            }
        }
    }

    fn resolve_length_to_expr<S: Storage>(
        &self,
        expr: &LengthExpr<S>,
    ) -> LengthExpr<OwnedStorage> {
        match self.length(expr) {
            ResolvedLength::Px(v) => LengthExpr::Px(v),
            ResolvedLength::Percent(p) => LengthExpr::Percent(p),
            ResolvedLength::Linear { pct, px } => LengthExpr::Linear { pct, px },
            ResolvedLength::Calc(c) => LengthExpr::Px(ResolvedLength::Calc(c).resolve_px(0.0)),
        }
    }

    fn resolve_gradient_kind<S: Storage>(
        &self,
        kind: &GradientKind<S>,
        center_override: Option<&(LengthExpr<S>, LengthExpr<S>)>,
    ) -> GradientKind<OwnedStorage> {
        match kind {
            GradientKind::Linear { direction } => GradientKind::Linear {
                direction: *direction,
            },
            GradientKind::Radial {
                shape,
                size,
                center,
            } => {
                let c = center_override.unwrap_or(center);
                let owned_size = match size {
                    RadialSizeSpec::Extent(e) => RadialSizeSpec::Extent(*e),
                    RadialSizeSpec::ExplicitCircle(l) => {
                        RadialSizeSpec::ExplicitCircle(self.resolve_length_to_expr(l))
                    }
                    RadialSizeSpec::ExplicitEllipse(lx, ly) => RadialSizeSpec::ExplicitEllipse(
                        self.resolve_length_to_expr(lx),
                        self.resolve_length_to_expr(ly),
                    ),
                };
                GradientKind::Radial {
                    shape: *shape,
                    size: owned_size,
                    center: (
                        self.resolve_length_to_expr(&c.0),
                        self.resolve_length_to_expr(&c.1),
                    ),
                }
            }
            GradientKind::Conic {
                from_angle_deg,
                center,
            } => {
                let c = center_override.unwrap_or(center);
                GradientKind::Conic {
                    from_angle_deg: *from_angle_deg,
                    center: (
                        self.resolve_length_to_expr(&c.0),
                        self.resolve_length_to_expr(&c.1),
                    ),
                }
            }
        }
    }

    fn gradient_spec<S: Storage>(&self, spec: &GradientSpec<S>) -> ConcreteGradient {
        let resolved_stops: Vec<GradientStopSpec<OwnedStorage>> = spec
            .stops
            .as_ref()
            .iter()
            .map(|st| GradientStopSpec {
                color: ColorExpr::Solid(self.color(&st.color).unwrap_or(IssColor::TRANSPARENT)),
                position: st.position.as_ref().map(|p| self.resolve_length_to_expr(p)),
                position_end: st
                    .position_end
                    .as_ref()
                    .map(|p| self.resolve_length_to_expr(p)),
                hint: st.hint.as_ref().map(|h| self.resolve_length_to_expr(h)),
            })
            .collect();
        let resolved_spec = GradientSpec {
            kind: self.resolve_gradient_kind(&spec.kind, None),
            repeating: spec.repeating,
            interp: spec.interp,
            stops: Arc::from(resolved_stops),
        };
        let mut preview =
            resolve_gradient_to_concrete(&resolved_spec, 1.0, 1.0, self.current_color);
        preview.tile_spec = Some(Arc::new(resolved_spec));
        preview
    }

    fn paint_image<S: Storage>(&self, img: &PaintImageSpec<S>) -> PaintImage {
        match img {
            PaintImageSpec::Gradient(g) => PaintImage::Gradient(self.gradient_spec(g)),
            PaintImageSpec::Image(src) => PaintImage::Image(resolve_image_source(src)),
        }
    }

    fn resolve_stop_spec<S: Storage>(
        &self,
        st: &GradientStopSpec<S>,
        default_t: f32,
    ) -> ResolvedGradientStop {
        let color = self.color(&st.color).unwrap_or(IssColor::TRANSPARENT);
        let t = st
            .position
            .as_ref()
            .map_or(default_t, |p| self.length(p).resolve_px(100.0) * 0.01);
        ResolvedGradientStop {
            color,
            t,
            hint_ratio: 0.5,
        }
    }

    fn bg_image_decl<S: Storage>(&self, decl: &BgImageDecl<S>) -> BackgroundStack {
        let mods = decl.modifiers.as_deref();
        match &decl.source {
            crate::values::BgImageSource::Unset | crate::values::BgImageSource::None => {
                BackgroundStack::EMPTY
            }
            crate::values::BgImageSource::Explicit(layers) => {
                let resolved: Vec<ComputedBgLayer> = layers
                    .as_ref()
                    .iter()
                    .enumerate()
                    .map(|(idx, l)| {
                        let size = mods
                            .and_then(|m| {
                                if let Some(ref sl) = m.size_list {
                                    let s = sl.as_ref();
                                    if !s.is_empty() {
                                        return Some(s[idx % s.len()]);
                                    }
                                }
                                m.size
                            })
                            .unwrap_or(l.size);
                        let position = mods
                            .and_then(|m| {
                                if let Some(ref pl) = m.position_list {
                                    let s = pl.as_ref();
                                    if !s.is_empty() {
                                        let (ref x, ref y) = s[idx % s.len()];
                                        return Some((self.length(x), self.length(y)));
                                    }
                                }
                                m.position
                                    .as_ref()
                                    .map(|(x, y)| (self.length(x), self.length(y)))
                            })
                            .unwrap_or_else(|| (self.length(&l.position.0), self.length(&l.position.1)));
                        let repeat = mods
                            .and_then(|m| {
                                if let Some(ref rl) = m.repeat_list {
                                    let s = rl.as_ref();
                                    if !s.is_empty() {
                                        return Some(s[idx % s.len()]);
                                    }
                                }
                                m.repeat
                            })
                            .unwrap_or(l.repeat);
                        let origin = mods
                            .and_then(|m| {
                                if let Some(ref ol) = m.origin_list {
                                    let s = ol.as_ref();
                                    if !s.is_empty() {
                                        return Some(s[idx % s.len()]);
                                    }
                                }
                                m.origin
                            })
                            .unwrap_or(l.origin);
                        let attachment = mods.and_then(|m| m.attachment).unwrap_or(l.attachment);
                        let blend = mods
                            .and_then(|m| {
                                if let Some(ref bls) = m.blend_list {
                                    let s = bls.as_ref();
                                    if !s.is_empty() {
                                        return Some(s[idx % s.len()]);
                                    }
                                }
                                m.blend
                            })
                            .unwrap_or(l.blend);
                        ComputedBgLayer {
                            source: self.paint_image(&l.source),
                            size,
                            position,
                            repeat,
                            origin,
                            clip: l.clip,
                            attachment,
                            blend,
                        }
                    })
                    .collect();
                SmallCow::from_vec(resolved)
            }
            crate::values::BgImageSource::Slots { slots, .. } => {
                let Some(ref kind) = slots.kind else {
                    return BackgroundStack::EMPTY;
                };
                let mut stops = Vec::with_capacity(3);
                if let Some(ref from) = slots.from {
                    let mut st = self.resolve_stop_spec(from, 0.0);
                    if let Some(ref p) = slots.from_pos {
                        st.t = self.length(p).resolve_px(100.0) * 0.01;
                    }
                    stops.push(st);
                }
                match &slots.via {
                    ViaSlot::Set(via) => {
                        let mut st = self.resolve_stop_spec(via, 0.5);
                        if let Some(ref p) = slots.via_pos {
                            st.t = self.length(p).resolve_px(100.0) * 0.01;
                        }
                        stops.push(st);
                    }
                    ViaSlot::Unset | ViaSlot::Cleared => {}
                }
                if let Some(ref to) = slots.to {
                    let mut st = self.resolve_stop_spec(to, 1.0);
                    if let Some(ref p) = slots.to_pos {
                        st.t = self.length(p).resolve_px(100.0) * 0.01;
                    }
                    stops.push(st);
                }
                let grad_kind = match kind {
                    GradientKind::Linear { direction } => {
                        let deg = match direction {
                            LinearDirection::AngleDeg(d) => *d,
                            LinearDirection::SideOrCorner(dir) => dir.angle_deg(),
                        };
                        let rad = deg.to_radians();
                        let dx = rad.sin();
                        let dy = -rad.cos();
                        ResolvedGradientKind::Linear {
                            p0: [0.5 - 0.5 * dx, 0.5 - 0.5 * dy],
                            p1: [0.5 + 0.5 * dx, 0.5 + 0.5 * dy],
                        }
                    }
                    GradientKind::Radial { center, .. } => {
                        let c = slots.grad_at.as_ref().unwrap_or(center);
                        ResolvedGradientKind::Radial {
                            center: [
                                self.length(&c.0).resolve_px(1.0),
                                self.length(&c.1).resolve_px(1.0),
                            ],
                            rx: 0.5,
                            ry: 0.5,
                        }
                    }
                    GradientKind::Conic {
                        from_angle_deg,
                        center,
                    } => {
                        let c = slots.grad_at.as_ref().unwrap_or(center);
                        ResolvedGradientKind::Conic {
                            center: [
                                self.length(&c.0).resolve_px(1.0),
                                self.length(&c.1).resolve_px(1.0),
                            ],
                            from_angle_rad: from_angle_deg.to_radians(),
                        }
                    }
                };
                let mut spec_stops = Vec::with_capacity(stops.len());
                for st in &stops {
                    spec_stops.push(GradientStopSpec {
                        color: ColorExpr::Solid(st.color),
                        position: Some(LengthExpr::Percent(st.t * 100.0)),
                        position_end: None,
                        hint: None,
                    });
                }
                let mut spec_kind = self.resolve_gradient_kind(kind, slots.grad_at.as_ref());
                // `bg-radial-circle` / `bg-radial-closest-side` slots override the authored
                // radial shape and extent (the CSS emitter already honors them).
                if let GradientKind::Radial { shape, size, .. } = &mut spec_kind {
                    if let Some(sh) = slots.radial_shape {
                        *shape = sh;
                    }
                    if let Some(ex) = slots.radial_extent {
                        *size = RadialSizeSpec::Extent(ex);
                    }
                }
                let resolved_spec = GradientSpec {
                    kind: spec_kind,
                    repeating: false,
                    interp: slots.interp.unwrap_or(GradientInterp::Oklab),
                    stops: Arc::from(spec_stops),
                };
                let grad = ConcreteGradient {
                    kind: grad_kind,
                    repeating: false,
                    interp: slots.interp.unwrap_or(GradientInterp::Oklab),
                    repeat_start: 0.0,
                    repeat_span: 1.0,
                    stops: SmallCopyCow::from_vec(stops),
                    tile_spec: Some(Arc::new(resolved_spec)),
                };
                let pos = mods
                    .and_then(|m| m.position.as_ref())
                    .map_or((ResolvedLength::ZERO, ResolvedLength::ZERO), |(x, y)| {
                        (self.length(x), self.length(y))
                    });
                SmallCow::from_vec(vec![ComputedBgLayer {
                    source: PaintImage::Gradient(grad),
                    size: mods.and_then(|m| m.size).unwrap_or(BgSize::Auto),
                    position: pos,
                    repeat: mods.and_then(|m| m.repeat).unwrap_or(BgRepeat::Repeat),
                    origin: mods.and_then(|m| m.origin).unwrap_or(BgOrigin::Padding),
                    clip: BgClip::Border,
                    attachment: mods
                        .and_then(|m| m.attachment)
                        .unwrap_or(BgAttachment::Scroll),
                    blend: mods
                        .and_then(|m| {
                            m.blend_list
                                .as_ref()
                                .and_then(|v| v.as_ref().first().copied())
                                .or(m.blend)
                        })
                        .unwrap_or(BgBlendMode::Normal),
                }])
            }
        }
    }

    fn mask_image_decl<S: Storage>(&self, decl: &MaskImageDecl<S>) -> MaskStack {
        let mods = decl.modifiers.as_deref();
        let resolve_mode = |raw_opt: Option<MaskMode>, fallback: MaskMode| -> MaskMode {
            let eff = match raw_opt {
                Some(MaskMode::MatchSource) | None => match mods.and_then(|m| m.mask_type) {
                    Some(crate::MaskType::Luminance) => Some(MaskMode::Luminance),
                    Some(crate::MaskType::Alpha) => Some(MaskMode::Alpha),
                    None => raw_opt,
                },
                other => other,
            };
            eff.unwrap_or(fallback)
        };
        let mode_for = |idx: usize, fallback: MaskMode| -> MaskMode {
            if let Some(list) = mods.and_then(|m| m.mode_list.as_ref()) {
                let sl = list.as_ref();
                if !sl.is_empty() {
                    return resolve_mode(Some(sl[idx % sl.len()]), fallback);
                }
            }
            resolve_mode(mods.and_then(|m| m.mode), fallback)
        };
        let composite_for = |idx: usize, fallback: MaskComposite| -> MaskComposite {
            if let Some(list) = mods.and_then(|m| m.composite_list.as_ref()) {
                let sl = list.as_ref();
                if !sl.is_empty() {
                    return sl[idx % sl.len()];
                }
            }
            mods.and_then(|m| m.composite).unwrap_or(fallback)
        };
        let size_for = |idx: usize, fallback: BgSize| -> BgSize {
            if let Some(list) = mods.and_then(|m| m.size_list.as_ref()) {
                let sl = list.as_ref();
                if !sl.is_empty() {
                    return sl[idx % sl.len()];
                }
            }
            mods.and_then(|m| m.size).unwrap_or(fallback)
        };
        let pos_for =
            |idx: usize, fallback: (&LengthExpr<S>, &LengthExpr<S>)| -> (ResolvedLength, ResolvedLength) {
                if let Some(list) = mods.and_then(|m| m.position_list.as_ref()) {
                    let sl = list.as_ref();
                    if !sl.is_empty() {
                        let (ref x, ref y) = sl[idx % sl.len()];
                        return (self.length(x), self.length(y));
                    }
                }
                mods.and_then(|m| m.position.as_ref()).map_or_else(
                    || (self.length(fallback.0), self.length(fallback.1)),
                    |(x, y)| (self.length(x), self.length(y)),
                )
            };
        let repeat_for = |idx: usize, fallback: MaskRepeat| -> MaskRepeat {
            if let Some(list) = mods.and_then(|m| m.repeat_list.as_ref()) {
                let sl = list.as_ref();
                if !sl.is_empty() {
                    return sl[idx % sl.len()];
                }
            }
            mods.and_then(|m| m.repeat).unwrap_or(fallback)
        };
        let origin_for = |idx: usize, fallback: MaskOrigin| -> MaskOrigin {
            if let Some(list) = mods.and_then(|m| m.origin_list.as_ref()) {
                let sl = list.as_ref();
                if !sl.is_empty() {
                    return sl[idx % sl.len()];
                }
            }
            mods.and_then(|m| m.origin).unwrap_or(fallback)
        };
        let clip_for = |idx: usize, fallback: MaskClip| -> MaskClip {
            if let Some(list) = mods.and_then(|m| m.clip_list.as_ref()) {
                let sl = list.as_ref();
                if !sl.is_empty() {
                    return sl[idx % sl.len()];
                }
            }
            mods.and_then(|m| m.clip).unwrap_or(fallback)
        };
        match &decl.source {
            crate::values::MaskImageSource::Unset | crate::values::MaskImageSource::None => {
                MaskStack::EMPTY
            }
            crate::values::MaskImageSource::Explicit(layers) => {
                let resolved: Vec<ComputedMaskLayer> = layers
                    .as_ref()
                    .iter()
                    .enumerate()
                    .map(|(idx, l)| ComputedMaskLayer {
                        source: self.paint_image(&l.source),
                        mode: mode_for(idx, l.mode),
                        composite: composite_for(idx, l.composite),
                        size: size_for(idx, l.size),
                        position: pos_for(idx, (&l.position.0, &l.position.1)),
                        repeat: repeat_for(idx, l.repeat),
                        origin: origin_for(idx, l.origin),
                        clip: clip_for(idx, l.clip),
                    })
                    .collect();
                SmallCow::from_vec(resolved)
            }
            crate::values::MaskImageSource::Slots { slots, .. } => {
                let mut layers = Vec::new();
                let pos = mods
                    .and_then(|m| m.position.as_ref())
                    .map_or((ResolvedLength::ZERO, ResolvedLength::ZERO), |(x, y)| {
                        (self.length(x), self.length(y))
                    });
                let eff_mode = mode_for(0, MaskMode::MatchSource);
                let eff_size = mods.and_then(|m| m.size).unwrap_or(BgSize::Auto);
                let eff_repeat = mods.and_then(|m| m.repeat).unwrap_or(MaskRepeat::Repeat);
                let eff_origin = mods.and_then(|m| m.origin).unwrap_or(MaskOrigin::Border);
                let eff_clip = mods.and_then(|m| m.clip).unwrap_or(MaskClip::Border);

                let resolve_stop_len = |opt: Option<&LengthExpr<S>>, default_pct: f32| -> (f32, LengthExpr<OwnedStorage>) {
                    match opt {
                        Some(p) => {
                            let rl = self.length(p);
                            let t = rl.resolve_px(100.0) * 0.01;
                            let expr = match rl {
                                ResolvedLength::Px(v) => LengthExpr::Px(v),
                                ResolvedLength::Percent(pct) => LengthExpr::Percent(pct),
                                ResolvedLength::Linear { pct, px } => LengthExpr::Linear { pct, px },
                                ResolvedLength::Calc(_) => LengthExpr::Px(rl.resolve_px(0.0)),
                            };
                            (t, expr)
                        }
                        None => (default_pct * 0.01, LengthExpr::Percent(default_pct)),
                    }
                };
                let resolve_stop_pair = |opt_es: Option<&crate::values::MaskEdgeStopSpec<S>>| {
                    let from_c = opt_es
                        .and_then(|es| es.from_color.as_ref())
                        .and_then(|c| self.color(c))
                        .unwrap_or(IssColor::BLACK);
                    let to_c = opt_es
                        .and_then(|es| es.to_color.as_ref())
                        .and_then(|c| self.color(c))
                        .unwrap_or(IssColor::TRANSPARENT);
                    let (from_t, from_expr) =
                        resolve_stop_len(opt_es.and_then(|es| es.from_pos.as_ref()), 0.0);
                    let (to_t, to_expr) =
                        resolve_stop_len(opt_es.and_then(|es| es.to_pos.as_ref()), 100.0);
                    let stops = SmallCopyCow::from_vec(vec![
                        ResolvedGradientStop {
                            color: from_c,
                            t: from_t,
                            hint_ratio: 0.5,
                        },
                        ResolvedGradientStop {
                            color: to_c,
                            t: to_t,
                            hint_ratio: 0.5,
                        },
                    ]);
                    let spec_stops: Arc<[GradientStopSpec<OwnedStorage>]> = Arc::from(vec![
                        GradientStopSpec {
                            color: ColorExpr::Solid(from_c),
                            position: Some(from_expr),
                            position_end: None,
                            hint: None,
                        },
                        GradientStopSpec {
                            color: ColorExpr::Solid(to_c),
                            position: Some(to_expr),
                            position_end: None,
                            hint: None,
                        },
                    ]);
                    (from_t, to_t, stops, spec_stops)
                };

                // 1. Edge masks `[top, right, bottom, left]` (`mask-{t,r,b,l,x,y}-*`).
                let edge_dirs = [
                    crate::GradientDirection::ToT,
                    crate::GradientDirection::ToR,
                    crate::GradientDirection::ToB,
                    crate::GradientDirection::ToL,
                ];
                for (edge, opt_es) in slots.edge_stops.iter().enumerate() {
                    if let Some(es) = opt_es {
                        let rad = edge_dirs[edge].angle_deg().to_radians();
                        let dx = rad.sin();
                        let dy = -rad.cos();
                        let (from_t, to_t, stops, spec_stops) = resolve_stop_pair(Some(es));
                        let spec = GradientSpec {
                            kind: GradientKind::Linear {
                                direction: LinearDirection::SideOrCorner(edge_dirs[edge]),
                            },
                            repeating: false,
                            interp: GradientInterp::Srgb,
                            stops: spec_stops,
                        };
                        let grad = ConcreteGradient {
                            kind: ResolvedGradientKind::Linear {
                                p0: [0.5 - 0.5 * dx, 0.5 - 0.5 * dy],
                                p1: [0.5 + 0.5 * dx, 0.5 + 0.5 * dy],
                            },
                            repeating: false,
                            interp: GradientInterp::Srgb,
                            repeat_start: from_t,
                            repeat_span: (to_t - from_t).max(1e-4),
                            stops,
                            tile_spec: Some(Arc::new(spec)),
                        };
                        let idx = layers.len();
                        layers.push(ComputedMaskLayer {
                            source: PaintImage::Gradient(grad),
                            mode: eff_mode,
                            composite: composite_for(idx, MaskComposite::Intersect),
                            size: eff_size,
                            position: pos.clone(),
                            repeat: eff_repeat,
                            origin: eff_origin,
                            clip: eff_clip,
                        });
                    }
                }

                // 2. Linear mask layer (`mask-linear-*`).
                if slots.linear_angle.is_some() || slots.linear_stops.is_some() {
                    let deg = slots.linear_angle.unwrap_or(0.0);
                    let rad = deg.to_radians();
                    let dx = rad.sin();
                    let dy = -rad.cos();
                    let (from_t, to_t, stops, spec_stops) =
                        resolve_stop_pair(slots.linear_stops.as_ref());
                    let spec = GradientSpec {
                        kind: GradientKind::Linear {
                            direction: LinearDirection::AngleDeg(deg),
                        },
                        repeating: false,
                        interp: GradientInterp::Srgb,
                        stops: spec_stops,
                    };
                    let grad = ConcreteGradient {
                        kind: ResolvedGradientKind::Linear {
                            p0: [0.5 - 0.5 * dx, 0.5 - 0.5 * dy],
                            p1: [0.5 + 0.5 * dx, 0.5 + 0.5 * dy],
                        },
                        repeating: false,
                        interp: GradientInterp::Srgb,
                        repeat_start: from_t,
                        repeat_span: (to_t - from_t).max(1e-4),
                        stops,
                        tile_spec: Some(Arc::new(spec)),
                    };
                    let idx = layers.len();
                    layers.push(ComputedMaskLayer {
                        source: PaintImage::Gradient(grad),
                        mode: eff_mode,
                        composite: composite_for(idx, MaskComposite::Intersect),
                        size: eff_size,
                        position: pos.clone(),
                        repeat: eff_repeat,
                        origin: eff_origin,
                        clip: eff_clip,
                    });
                }

                // 3. Radial mask layer (`mask-radial-*`, `mask-circle`, `mask-ellipse`).
                let has_radial = slots.radial_explicit
                    || slots.radial_stops.is_some()
                    || (layers.is_empty()
                        && slots.conic_angle.is_none()
                        && slots.conic_stops.is_none()
                        && (slots.radial_shape.is_some()
                            || slots.radial_extent.is_some()
                            || slots.radial_at.is_some()));
                if has_radial {
                    let shape = slots.radial_shape.unwrap_or(RadialShape::Ellipse);
                    let extent = slots.radial_extent.unwrap_or(RadialExtent::FarthestCorner);
                    let default_center =
                        (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0));
                    let c = slots.radial_at.as_ref().unwrap_or(&default_center);
                    let cx_rl = self.length(&c.0);
                    let cy_rl = self.length(&c.1);
                    let cx = cx_rl.resolve_px(1.0);
                    let cy = cy_rl.resolve_px(1.0);
                    let (rx, ry) = match extent {
                        RadialExtent::ClosestSide => {
                            (cx.min(1.0 - cx).max(1e-4), cy.min(1.0 - cy).max(1e-4))
                        }
                        RadialExtent::FarthestSide => {
                            (cx.max(1.0 - cx).max(1e-4), cy.max(1.0 - cy).max(1e-4))
                        }
                        RadialExtent::ClosestCorner => {
                            let d = cx.min(1.0 - cx).hypot(cy.min(1.0 - cy)).max(1e-4);
                            (d, d)
                        }
                        RadialExtent::FarthestCorner => {
                            let d = cx.max(1.0 - cx).hypot(cy.max(1.0 - cy)).max(1e-4);
                            (d, d)
                        }
                    };
                    let resolved_center = (
                        match cx_rl {
                            ResolvedLength::Px(v) => LengthExpr::Px(v),
                            ResolvedLength::Percent(p) => LengthExpr::Percent(p),
                            ResolvedLength::Linear { pct, px } => LengthExpr::Linear { pct, px },
                            ResolvedLength::Calc(_) => LengthExpr::Px(cx_rl.resolve_px(0.0)),
                        },
                        match cy_rl {
                            ResolvedLength::Px(v) => LengthExpr::Px(v),
                            ResolvedLength::Percent(p) => LengthExpr::Percent(p),
                            ResolvedLength::Linear { pct, px } => LengthExpr::Linear { pct, px },
                            ResolvedLength::Calc(_) => LengthExpr::Px(cy_rl.resolve_px(0.0)),
                        },
                    );
                    let (from_t, to_t, stops, spec_stops) =
                        resolve_stop_pair(slots.radial_stops.as_ref());
                    let spec = GradientSpec {
                        kind: GradientKind::Radial {
                            shape,
                            size: RadialSizeSpec::Extent(extent),
                            center: resolved_center,
                        },
                        repeating: false,
                        interp: GradientInterp::Srgb,
                        stops: spec_stops,
                    };
                    let grad = ConcreteGradient {
                        kind: ResolvedGradientKind::Radial {
                            center: [cx, cy],
                            rx,
                            ry,
                        },
                        repeating: false,
                        interp: GradientInterp::Srgb,
                        repeat_start: from_t,
                        repeat_span: (to_t - from_t).max(1e-4),
                        stops,
                        tile_spec: Some(Arc::new(spec)),
                    };
                    let idx = layers.len();
                    layers.push(ComputedMaskLayer {
                        source: PaintImage::Gradient(grad),
                        mode: eff_mode,
                        composite: composite_for(idx, MaskComposite::Intersect),
                        size: eff_size,
                        position: pos.clone(),
                        repeat: eff_repeat,
                        origin: eff_origin,
                        clip: eff_clip,
                    });
                }

                // 4. Conic mask layer (`mask-conic-*`).
                if slots.conic_angle.is_some() || slots.conic_stops.is_some() {
                    let deg = slots.conic_angle.unwrap_or(0.0);
                    let default_center =
                        (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0));
                    let c = slots.radial_at.as_ref().unwrap_or(&default_center);
                    let cx_rl = self.length(&c.0);
                    let cy_rl = self.length(&c.1);
                    let resolved_center = (
                        match cx_rl {
                            ResolvedLength::Px(v) => LengthExpr::Px(v),
                            ResolvedLength::Percent(p) => LengthExpr::Percent(p),
                            ResolvedLength::Linear { pct, px } => LengthExpr::Linear { pct, px },
                            ResolvedLength::Calc(_) => LengthExpr::Px(cx_rl.resolve_px(0.0)),
                        },
                        match cy_rl {
                            ResolvedLength::Px(v) => LengthExpr::Px(v),
                            ResolvedLength::Percent(p) => LengthExpr::Percent(p),
                            ResolvedLength::Linear { pct, px } => LengthExpr::Linear { pct, px },
                            ResolvedLength::Calc(_) => LengthExpr::Px(cy_rl.resolve_px(0.0)),
                        },
                    );
                    let (from_t, to_t, stops, spec_stops) =
                        resolve_stop_pair(slots.conic_stops.as_ref());
                    let spec = GradientSpec {
                        kind: GradientKind::Conic {
                            from_angle_deg: deg,
                            center: resolved_center,
                        },
                        repeating: false,
                        interp: GradientInterp::Srgb,
                        stops: spec_stops,
                    };
                    let grad = ConcreteGradient {
                        kind: ResolvedGradientKind::Conic {
                            center: [cx_rl.resolve_px(1.0), cy_rl.resolve_px(1.0)],
                            from_angle_rad: deg.to_radians(),
                        },
                        repeating: false,
                        interp: GradientInterp::Srgb,
                        repeat_start: from_t,
                        repeat_span: (to_t - from_t).max(1e-4),
                        stops,
                        tile_spec: Some(Arc::new(spec)),
                    };
                    let idx = layers.len();
                    layers.push(ComputedMaskLayer {
                        source: PaintImage::Gradient(grad),
                        mode: eff_mode,
                        composite: composite_for(idx, MaskComposite::Intersect),
                        size: eff_size,
                        position: pos,
                        repeat: eff_repeat,
                        origin: eff_origin,
                        clip: eff_clip,
                    });
                }

                if layers.is_empty() {
                    MaskStack::EMPTY
                } else {
                    SmallCow::from_vec(layers)
                }
            }
        }
    }

    fn clip_radius<S: Storage>(&self, r: &ClipRadiusSpec<S>) -> ClipRadius {
        match r {
            ClipRadiusSpec::Length(l) => ClipRadius::Length(self.length(l)),
            ClipRadiusSpec::ClosestSide => ClipRadius::ClosestSide,
            ClipRadiusSpec::FarthestSide => ClipRadius::FarthestSide,
        }
    }

    fn clip_shape<S: Storage>(&self, spec: &ClipShapeSpec<S>) -> ClipShape {
        match spec {
            ClipShapeSpec::None => ClipShape::None,
            ClipShapeSpec::Inset {
                top,
                right,
                bottom,
                left,
                radius,
                ref_box,
            } => ClipShape::Inset {
                top: self.length(top),
                right: self.length(right),
                bottom: self.length(bottom),
                left: self.length(left),
                radius: [
                    self.length(&radius[0]),
                    self.length(&radius[1]),
                    self.length(&radius[2]),
                    self.length(&radius[3]),
                ],
                ref_box: *ref_box,
            },
            ClipShapeSpec::Circle {
                radius,
                center,
                ref_box,
            } => ClipShape::Circle {
                radius: self.clip_radius(radius),
                center: (self.length(&center.0), self.length(&center.1)),
                ref_box: *ref_box,
            },
            ClipShapeSpec::Ellipse {
                rx,
                ry,
                center,
                ref_box,
            } => ClipShape::Ellipse {
                rx: self.clip_radius(rx),
                ry: self.clip_radius(ry),
                center: (self.length(&center.0), self.length(&center.1)),
                ref_box: *ref_box,
            },
            ClipShapeSpec::Polygon {
                fill_rule,
                points,
                ref_box,
            } => {
                let resolved: Vec<(ResolvedLength, ResolvedLength)> = points
                    .as_ref()
                    .iter()
                    .map(|(x, y)| (self.length(x), self.length(y)))
                    .collect();
                ClipShape::Polygon {
                    fill_rule: *fill_rule,
                    points: SmallCow::from_vec(resolved),
                    ref_box: *ref_box,
                }
            }
            ClipShapeSpec::Path {
                fill_rule,
                verbs,
                ref_box,
            } => ClipShape::Path {
                fill_rule: *fill_rule,
                verbs: S::to_small_copy_cow(verbs),
                ref_box: *ref_box,
            },
        }
    }

    fn ring_decl<S: Storage>(&self, decl: &RingDecl<S>) -> Option<ResolvedRing> {
        let width_px = decl
            .width
            .as_ref()
            .map(|w| self.length_px(w).max(0.0))
            .unwrap_or(0.0);
        let inset_width_px = decl
            .inset_width
            .as_ref()
            .map(|w| self.length_px(w).max(0.0))
            .unwrap_or(0.0);
        if width_px <= 0.0 && inset_width_px <= 0.0 {
            return None;
        }
        let color = decl
            .color
            .as_ref()
            .and_then(|c| self.color(c))
            .unwrap_or(DEFAULT_RING_COLOR);
        let inset_color = decl
            .inset_color
            .as_ref()
            .and_then(|c| self.color(c))
            .unwrap_or(DEFAULT_RING_COLOR);
        Some(ResolvedRing {
            width_px,
            color,
            inset: decl.inset.unwrap_or(false),
            inset_width_px,
            inset_color,
        })
    }
}

/// Phase 0: Resolves matching scoped [`TokenRule<S>`] bindings into an inherited [`TokenTable`].
fn compute_phase_0_tokens<S: Storage>(
    rules: &[TokenRule<S>],
    parent: &InheritedEnv,
    env: &EvalEnv,
    active_dir: IssDirection,
    used_dark_scheme: bool,
    sel_ctx: Option<&SelectorEvalContext>,
    target_pseudo: Option<PseudoElement>,
) -> Arc<TokenTable> {
    if rules.is_empty() {
        return Arc::clone(&parent.tokens);
    }

    // Select winning rule per TokenId by highest `(tier, predicate)`.
    let mut winners: Vec<(TokenId, &TokenRule<S>)> = Vec::new();
    for rule in rules {
        if !rule.dir.matches(active_dir)
            || !rule.predicate.matches_with_ctx(env, sel_ctx, target_pseudo)
        {
            continue;
        }
        match winners.binary_search_by_key(&rule.token.id, |(id, _)| *id) {
            Ok(idx) => {
                let prev = winners[idx].1;
                if (rule.tier, &rule.predicate) >= (prev.tier, &prev.predicate) {
                    winners[idx].1 = rule;
                }
            }
            Err(idx) => winners.insert(idx, (rule.token.id, rule)),
        }
    }

    if winners.is_empty() {
        return Arc::clone(&parent.tokens);
    }

    let base_lh = parent
        .text
        .line_height
        .to_abs_px(parent.text.font_size_px);
    let mut resolved_pairs: Vec<(TokenId, TokenValue)> = Vec::with_capacity(winners.len());

    // Pass 1: resolve non-alias token expressions against parent table.
    let mut aliases: Vec<(TokenId, &TokenRule<S>)> = Vec::new();
    {
        let ctx = ResolveCtx {
            env,
            tokens: &parent.tokens,
            font_size_px: parent.text.font_size_px,
            line_height_px: base_lh,
            current_color: parent.text.color,
            inherited_color: parent.text.color,
            inherited_accent_color: parent.accent_color,
            dark_scheme: used_dark_scheme,
        };
        for &(id, rule) in &winners {
            match &rule.value {
                TokenExpr::Color(c) => {
                    if let Some(col) = ctx.color(c) {
                        resolved_pairs.push((id, TokenValue::Color(col)));
                    }
                }
                TokenExpr::Length(l) => {
                    resolved_pairs.push((id, TokenValue::Length(ctx.length(l))));
                }
                TokenExpr::Number(n) => {
                    resolved_pairs.push((id, TokenValue::Number(*n)));
                }
                TokenExpr::FontStack(fs) => {
                    let entries: Vec<FontFamilyEntry> =
                        fs.as_ref().iter().map(|e| e.resolve()).collect();
                    resolved_pairs.push((id, TokenValue::FontStack(SmallCow::from_vec(entries))));
                }
                TokenExpr::Shadow(s) => {
                    resolved_pairs.push((id, TokenValue::Shadow(ctx.box_shadow_decl(s))));
                }
                TokenExpr::Easing(e) => {
                    resolved_pairs.push((id, TokenValue::Easing(*e)));
                }
                TokenExpr::Image(img) => {
                    resolved_pairs.push((id, TokenValue::Image(ctx.paint_image(img))));
                }
                TokenExpr::Filter(f) => {
                    resolved_pairs.push((id, TokenValue::Filter(ctx.filter_decl(f))));
                }
                TokenExpr::Alias { .. } => {
                    aliases.push((id, rule));
                }
            }
        }
    }

    // Pass 2: resolve chained alias rules (`[--c:#ff0000] [--b:var(--c)] [--a:var(--b)]` and
    // fallback chains `var(--a, var(--b))`) via bounded fixed-point iteration (up to 8 hops)
    // with cycle protection.
    if !aliases.is_empty() {
        let mut table = TokenTable::extend(&parent.tokens, &resolved_pairs);
        let mut unresolved = aliases;
        for _hop in 0..8 {
            if unresolved.is_empty() {
                break;
            }
            let pending_ids: Vec<TokenId> = unresolved.iter().map(|&(id, _)| id).collect();
            let mut newly_resolved: Vec<(TokenId, TokenValue)> = Vec::new();
            let mut next_unresolved: Vec<(TokenId, &TokenRule<S>)> = Vec::new();
            for (id, rule) in unresolved {
                if let TokenExpr::Alias { chain } = &rule.value {
                    let mut visited = vec![id];
                    let mut found: Option<TokenValue> = None;
                    for target in chain.as_ref() {
                        if visited.contains(&target.id) {
                            continue;
                        }
                        visited.push(target.id);
                        if let Some(v) = table.get(target.id) {
                            found = Some(v.clone());
                            break;
                        }
                        if pending_ids.contains(&target.id) {
                            break;
                        }
                    }
                    if let Some(val) = found {
                        newly_resolved.push((id, val));
                    } else {
                        next_unresolved.push((id, rule));
                    }
                }
            }
            if newly_resolved.is_empty() {
                unresolved = next_unresolved;
                break;
            }
            table = TokenTable::extend(&table, &newly_resolved);
            unresolved = next_unresolved;
        }
        // Final fallback pass for any aliases whose primary target was cyclic/missing
        // but a later fallback in `var(--cycle, var(--fallback))` is available in `table`.
        if !unresolved.is_empty() {
            let mut fallback_resolved: Vec<(TokenId, TokenValue)> = Vec::new();
            for (id, rule) in unresolved {
                if let TokenExpr::Alias { chain } = &rule.value {
                    let mut visited = vec![id];
                    for target in chain.as_ref() {
                        if visited.contains(&target.id) {
                            continue;
                        }
                        visited.push(target.id);
                        if let Some(v) = table.get(target.id) {
                            fallback_resolved.push((id, v.clone()));
                            break;
                        }
                    }
                }
            }
            if !fallback_resolved.is_empty() {
                table = TokenTable::extend(&table, &fallback_resolved);
            }
        }
        return table;
    }

    TokenTable::extend(&parent.tokens, &resolved_pairs)
}

/// Finds the winning matching rule for a single `PropId` in `active_dir`.
fn find_winner<'a, S: Storage>(
    rules: &'a [Rule<S>],
    prop: PropId,
    active_dir: IssDirection,
    env: &EvalEnv,
    sel_ctx: Option<&SelectorEvalContext>,
    target_pseudo: Option<PseudoElement>,
) -> Option<&'a Rule<S>> {
    let mut best: Option<&'a Rule<S>> = None;
    for r in rules {
        if r.prop != prop
            || !r.dir.matches(active_dir)
            || !r.predicate.matches_with_ctx(env, sel_ctx, target_pseudo)
        {
            continue;
        }
        match best {
            None => best = Some(r),
            Some(prev) => {
                if (r.tier, &r.predicate) >= (prev.tier, &prev.predicate) {
                    best = Some(r);
                }
            }
        }
    }
    best
}

/// Executes Ladybird's 3-phase computation pipeline generic over [`Storage`].
pub fn compute_data<S: Storage>(
    data: &StyleSpecData<S>,
    parent: &InheritedEnv,
    env: &EvalEnv,
) -> ComputedStyle {
    compute_data_with_ctx(data, parent, env, None, None)
}

/// Executes Ladybird's 3-phase computation pipeline with optional full [`SelectorEvalContext`]
/// and optional [`PseudoElement`] target.
pub fn compute_data_with_ctx<S: Storage>(
    data: &StyleSpecData<S>,
    parent: &InheritedEnv,
    env: &EvalEnv,
    sel_ctx: Option<&SelectorEvalContext>,
    target_pseudo: Option<PseudoElement>,
) -> ComputedStyle {
    let rules = data.rules.as_ref();

    // Determine effective writing direction first (needed for DirMask filtering in Phase 0 and 2).
    let base_dir = sel_ctx.map_or(parent.text.direction, |c| c.direction);
    let active_dir = if data.present_mask.contains(PropId::Direction) {
        match find_winner(rules, PropId::Direction, base_dir, env, sel_ctx, target_pseudo) {
            Some(Rule {
                value: PropValue::Direction(d),
                ..
            }) => *d,
            _ => base_dir,
        }
    } else {
        base_dir
    };

    // Used `color-scheme` (own winning declaration or the inherited ancestor scheme), needed by
    // CSS Color 5 `light-dark()` in every color-valued property including `color` itself.
    let used_scheme = if data.present_mask.contains(PropId::ColorScheme) {
        match find_winner(rules, PropId::ColorScheme, active_dir, env, sel_ctx, target_pseudo) {
            Some(Rule {
                value: PropValue::ColorScheme(cs),
                ..
            }) => *cs,
            _ => parent.color_scheme,
        }
    } else {
        parent.color_scheme
    };
    let used_dark_scheme = scheme_is_dark(used_scheme, env);

    // === Phase 0: Token Cascade ===
    // Runs after the used scheme is known so `[--x:light-dark(..)]` follows the element's own
    // `color-scheme`, not just the inherited one.
    let tokens = compute_phase_0_tokens(
        data.tokens.as_ref(),
        parent,
        env,
        active_dir,
        used_dark_scheme,
        sel_ctx,
        target_pseudo,
    );

    // === Phase 1: Inherited Font, Direction & Color ===
    let mut text_env_arc = Arc::clone(&parent.text);
    let has_inherited_text = data.present_mask.intersects(PropBitSet::INHERITED_TEXT);
    if has_inherited_text {
        let mut dir_changed = active_dir != parent.text.direction;
        let w_font_size = if data.present_mask.contains(PropId::FontSize) {
            find_winner(rules, PropId::FontSize, active_dir, env, sel_ctx, target_pseudo)
        } else {
            None
        };
        let w_line_height = if data.present_mask.contains(PropId::LineHeight) {
            find_winner(rules, PropId::LineHeight, active_dir, env, sel_ctx, target_pseudo)
        } else {
            None
        };
        let w_color = if data.present_mask.contains(PropId::Color) {
            find_winner(rules, PropId::Color, active_dir, env, sel_ctx, target_pseudo)
        } else {
            None
        };

        if dir_changed || w_font_size.is_some() || w_line_height.is_some() || w_color.is_some() {
            let mut t = (*parent.text).clone();
            if dir_changed {
                t.direction = active_dir;
                dir_changed = false;
                let _ = dir_changed;
            }
            let parent_lh_px = parent
                .text
                .line_height
                .to_abs_px(parent.text.font_size_px);
            if let Some(Rule {
                value: PropValue::FontSize(expr),
                ..
            }) = w_font_size
            {
                let resolved = expr.resolve_with_container_axes(
                    env.root_font_size_px,
                    parent.text.font_size_px,
                    parent_lh_px,
                    env.viewport_w_px,
                    env.viewport_h_px,
                    env.container_w_px,
                    env.container_h_px,
                    env.container_vertical,
                    |id| tokens.get_length(id),
                );
                t.font_size_px = resolved.resolve_px(parent.text.font_size_px).max(0.0);
            }
            if let Some(Rule {
                value: PropValue::LineHeight(expr),
                ..
            }) = w_line_height
            {
                t.line_height = match expr {
                    LineHeightExpr::Normal => ResolvedLineHeight::Relative(1.5),
                    LineHeightExpr::Relative(r) => ResolvedLineHeight::Relative(*r),
                    LineHeightExpr::Length(l) => {
                        let num_lh = match l {
                            LengthExpr::Token { token, .. } => tokens.get_number(token.id),
                            LengthExpr::Px(_)
                            | LengthExpr::Rem(_)
                            | LengthExpr::Em(_)
                            | LengthExpr::Lh(_)
                            | LengthExpr::Percent(_)
                            | LengthExpr::Viewport(_, _)
                            | LengthExpr::Container(_, _)
                            | LengthExpr::Linear { .. }
                            | LengthExpr::Calc(_) => None,
                        };
                        if let Some(n) = num_lh {
                            ResolvedLineHeight::Relative(n)
                        } else {
                            let resolved = l.resolve_with_container_axes(
                                env.root_font_size_px,
                                t.font_size_px,
                                parent_lh_px,
                                env.viewport_w_px,
                                env.viewport_h_px,
                                env.container_w_px,
                                env.container_h_px,
                                env.container_vertical,
                                |id| tokens.get_length(id),
                            );
                            ResolvedLineHeight::AbsolutePx(
                                resolved.resolve_px(t.font_size_px).max(0.0),
                            )
                        }
                    }
                };
            }
            if let Some(Rule {
                value: PropValue::Color(expr),
                ..
            }) = w_color
                && let Some(col) = expr.resolve_with_scheme(
                    parent.text.color,
                    parent.text.color,
                    used_dark_scheme,
                    |id| tokens.get_color(id),
                )
                {
                    t.color = col;
                }
            text_env_arc = Arc::new(t);
        }
    }

    // === Phase 2: All Remaining Longhands ===
    let mut layout = ComputedLayout::default();
    let mut surface = ComputedSurface::initial(text_env_arc.color);
    let mut interaction = ComputedInteraction::from_inherited(parent);
    let mut effects: Option<ComputedEffects> = None;
    let mut text_reset: Option<ComputedTextReset> = None;
    let mut animation: Option<ComputedAnimation> = None;

    // Outline longhands accumulate and materialize into `surface.outline` if active.
    struct OutlineAcc {
        width_px: f32,
        width_set: bool,
        style: OutlineStyle,
        style_set: bool,
        color: IssColor,
        offset_px: f32,
        touched: bool,
    }
    let mut outline = OutlineAcc {
        width_px: 0.0_f32,
        width_set: false,
        style: OutlineStyle::None,
        style_set: false,
        color: text_env_arc.color,
        offset_px: 0.0_f32,
        touched: false,
    };
    struct ColumnRuleAcc {
        width_px: f32,
        width_set: bool,
        style: BorderStyle,
        color: IssColor,
        touched: bool,
    }
    let mut column_rule = ColumnRuleAcc {
        width_px: 0.0_f32,
        width_set: false,
        style: BorderStyle::None,
        color: text_env_arc.color,
        touched: false,
    };
    let mut bg_clip_explicit = false;

    if !rules.is_empty() {
        enum WinningEntry<'a, S: Storage> {
            Single(&'a Rule<S>),
            Multiple(PropId, Vec<&'a Rule<S>>),
        }
        impl<'a, S: Storage> WinningEntry<'a, S> {
            #[inline]
            fn prop(&self) -> PropId {
                match self {
                    Self::Single(r) => r.prop,
                    Self::Multiple(p, _) => *p,
                }
            }
        }

        // Select winning rule(s) per PropId in ONE linear pass over sorted `rules`.
        // Composable slot-packed PropIds collect all matching rules and fold them in ascending
        // `(tier, predicate)` order via `compose_prop_values` so cross-predicate hover/responsive
        // rules preserve base slots instead of dropping them.
        let mut winning_rules: Vec<WinningEntry<'_, S>> = Vec::with_capacity(rules.len().min(32));
        for rule in rules {
            if !rule.dir.matches(active_dir)
                || !rule.predicate.matches_with_ctx(env, sel_ctx, target_pseudo)
            {
                continue;
            }
            match winning_rules.binary_search_by_key(&rule.prop, WinningEntry::prop) {
                Ok(idx) => {
                    if rule.prop.is_composable_slot_family() {
                        match &mut winning_rules[idx] {
                            WinningEntry::Single(prev) => {
                                let prev_ref = *prev;
                                winning_rules[idx] =
                                    WinningEntry::Multiple(rule.prop, vec![prev_ref, rule]);
                            }
                            WinningEntry::Multiple(_, list) => {
                                list.push(rule);
                            }
                        }
                    } else if let WinningEntry::Single(prev) = winning_rules[idx]
                        && (rule.tier, &rule.predicate) >= (prev.tier, &prev.predicate) {
                            winning_rules[idx] = WinningEntry::Single(rule);
                        }
                }
                Err(idx) => winning_rules.insert(idx, WinningEntry::Single(rule)),
            }
        }

        // CSS cascade: a `border-style` shorthand declared in a strictly higher-ranked
        // `(tier, predicate)` context (e.g. `hover:border-solid`) must override per-side
        // `border-*-style` longhands from lower-ranked contexts. Canonical apply order always
        // runs the shorthand first, so drop the losing longhands before application.
        if let Ok(sh_idx) = winning_rules.binary_search_by_key(&PropId::BorderStyle, WinningEntry::prop)
            && let WinningEntry::Single(sh) = winning_rules[sh_idx]
        {
            winning_rules.retain(|e| match e {
                WinningEntry::Single(r)
                    if matches!(
                        r.prop,
                        PropId::BorderTopStyle
                            | PropId::BorderRightStyle
                            | PropId::BorderBottomStyle
                            | PropId::BorderLeftStyle
                    ) =>
                {
                    (r.tier, &r.predicate) >= (sh.tier, &sh.predicate)
                }
                WinningEntry::Single(_) | WinningEntry::Multiple(..) => true,
            });
        }

        let ctx = ResolveCtx {
            env,
            tokens: &tokens,
            font_size_px: text_env_arc.font_size_px,
            line_height_px: text_env_arc
                .line_height
                .to_abs_px(text_env_arc.font_size_px),
            current_color: text_env_arc.color,
            inherited_color: parent.text.color,
            inherited_accent_color: parent.accent_color,
            dark_scheme: used_dark_scheme,
        };

        let mut text_env_mut: Option<crate::values::TextEnv> = None;

        #[allow(clippy::too_many_arguments)]
        fn apply_phase2_value<S: Storage>(
            value: &PropValue<S>,
            layout: &mut ComputedLayout,
            surface: &mut ComputedSurface,
            interaction: &mut ComputedInteraction,
            effects: &mut Option<ComputedEffects>,
            text_reset: &mut Option<ComputedTextReset>,
            animation: &mut Option<ComputedAnimation>,
            outline: &mut OutlineAcc,
            column_rule: &mut ColumnRuleAcc,
            bg_clip_explicit: &mut bool,
            mut text_env_mut: &mut Option<crate::values::TextEnv>,
            text_env_arc: &Arc<crate::values::TextEnv>,
            tokens: &Arc<TokenTable>,
            ctx: &ResolveCtx<'_>,
        ) {
            fn get_text_env<'a>(
                slot: &'a mut &mut Option<crate::values::TextEnv>,
                base: &Arc<crate::values::TextEnv>,
            ) -> &'a mut crate::values::TextEnv {
                slot.get_or_insert_with(|| (**base).clone())
            }

            match value {
                // Phase 1 properties already resolved above.
                PropValue::Direction(_)
                | PropValue::FontSize(_)
                | PropValue::LineHeight(_)
                | PropValue::Color(_) => {}

                // === Band 1: Layout ===
                PropValue::Display(v) => layout.display = *v,
                PropValue::BoxSizing(v) => layout.box_sizing = *v,
                PropValue::Position(v) => layout.position = *v,
                PropValue::InsetTop(v) => layout.inset.top = ctx.offset(v),
                PropValue::InsetRight(v) => layout.inset.right = ctx.offset(v),
                PropValue::InsetBottom(v) => layout.inset.bottom = ctx.offset(v),
                PropValue::InsetLeft(v) => layout.inset.left = ctx.offset(v),
                PropValue::ZIndex(v) => layout.z_index = *v,
                PropValue::PaddingTop(v) => layout.padding.top = ctx.length(v),
                PropValue::PaddingRight(v) => layout.padding.right = ctx.length(v),
                PropValue::PaddingBottom(v) => layout.padding.bottom = ctx.length(v),
                PropValue::PaddingLeft(v) => layout.padding.left = ctx.length(v),
                PropValue::MarginTop(v) => layout.margin.top = ctx.offset(v),
                PropValue::MarginRight(v) => layout.margin.right = ctx.offset(v),
                PropValue::MarginBottom(v) => layout.margin.bottom = ctx.offset(v),
                PropValue::MarginLeft(v) => layout.margin.left = ctx.offset(v),
                PropValue::SpaceX(v) => layout.space_x = ctx.length(v),
                PropValue::SpaceY(v) => layout.space_y = ctx.length(v),
                PropValue::SpaceXReverse(v) => layout.space_x_reverse = *v,
                PropValue::SpaceYReverse(v) => layout.space_y_reverse = *v,
                PropValue::Width(v) => layout.width = ctx.size(v),
                PropValue::Height(v) => layout.height = ctx.size(v),
                PropValue::MinWidth(v) => layout.min_width = ctx.size(v),
                PropValue::MaxWidth(v) => layout.max_width = ctx.size(v),
                PropValue::MinHeight(v) => layout.min_height = ctx.size(v),
                PropValue::MaxHeight(v) => layout.max_height = ctx.size(v),
                PropValue::AspectRatio(v) => layout.aspect_ratio = *v,
                PropValue::GapX(v) => layout.gap_x = ctx.length(v),
                PropValue::GapY(v) => layout.gap_y = ctx.length(v),
                PropValue::FlexDirection(v) => layout.flex_direction = *v,
                PropValue::FlexWrap(v) => layout.flex_wrap = *v,
                PropValue::FlexBasis(v) => layout.flex_basis = ctx.size(v),
                PropValue::FlexGrow(v) => layout.flex_grow = *v,
                PropValue::FlexShrink(v) => layout.flex_shrink = *v,
                PropValue::Order(v) => layout.order = *v,
                PropValue::GridTemplateColumns(v) => {
                    layout.grid_template_columns = ctx.grid_template(v);
                }
                PropValue::GridTemplateRows(v) => {
                    layout.grid_template_rows = ctx.grid_template(v);
                }
                PropValue::GridColumnStart(v) => layout.grid_column_start = *v,
                PropValue::GridColumnEnd(v) => layout.grid_column_end = *v,
                PropValue::GridRowStart(v) => layout.grid_row_start = *v,
                PropValue::GridRowEnd(v) => layout.grid_row_end = *v,
                PropValue::GridAutoFlow(v) => layout.grid_auto_flow = *v,
                PropValue::GridAutoColumns(v) => layout.grid_auto_columns = ctx.grid_track(v),
                PropValue::GridAutoRows(v) => layout.grid_auto_rows = ctx.grid_track(v),
                PropValue::JustifyContent(v) => layout.justify_content = *v,
                PropValue::JustifyItems(v) => layout.justify_items = *v,
                PropValue::JustifySelf(v) => layout.justify_self = *v,
                PropValue::AlignContent(v) => layout.align_content = *v,
                PropValue::AlignItems(v) => layout.align_items = *v,
                PropValue::AlignSelf(v) => layout.align_self = *v,
                PropValue::OverflowX(v) => layout.overflow_x = *v,
                PropValue::OverflowY(v) => layout.overflow_y = *v,
                PropValue::OverflowClipMargin(v) => layout.overflow_clip_margin = ctx.length(v),
                PropValue::OverscrollX(v) => layout.overscroll_x = *v,
                PropValue::OverscrollY(v) => layout.overscroll_y = *v,
                PropValue::Float(v) => layout.float = *v,
                PropValue::Clear(v) => layout.clear = *v,
                PropValue::ShapeOutside(v) => layout.shape_outside = *v,
                PropValue::ObjectFit(v) => layout.object_fit = *v,
                PropValue::ObjectPosition(v) => layout.object_position = *v,
                PropValue::Columns(v) => layout.columns = *v,
                PropValue::ColumnFill(v) => layout.column_fill = *v,
                PropValue::ColumnSpan(v) => layout.column_span = *v,
                PropValue::BreakBefore(v) => layout.break_before = *v,
                PropValue::BreakAfter(v) => layout.break_after = *v,
                PropValue::BreakInside(v) => layout.break_inside = *v,
                PropValue::BoxDecorationBreak(v) => layout.box_decoration_break = *v,
                PropValue::BorderCollapse(v) => layout.border_collapse = *v,
                PropValue::BorderSpacingX(v) => layout.border_spacing_x = ctx.length(v),
                PropValue::BorderSpacingY(v) => layout.border_spacing_y = ctx.length(v),
                PropValue::TableLayout(v) => layout.table_layout = *v,
                PropValue::CaptionSide(v) => layout.caption_side = *v,
                PropValue::ContainerType(v) => layout.container_type = *v,
                PropValue::ContainerName(v) => layout.container_name = v.resolve(),
                PropValue::Zoom(v) => layout.zoom = *v,

                // === Band 2: Paint (Surface) ===
                PropValue::BackgroundColor(v) => surface.background_color = ctx.color(v),
                PropValue::BackgroundImage(v) => {
                    if !*bg_clip_explicit
                        && let crate::values::BgImageSource::Explicit(layers) = &v.source {
                            let fallback_clip =
                                layers.as_ref().first().map_or(BgClip::Border, |l| l.clip);
                            if fallback_clip != BgClip::Border {
                                surface.background_clip = fallback_clip;
                            }
                        }
                    surface.background_layers = ctx.bg_image_decl(v);
                }
                PropValue::BackgroundClip(v) => {
                    surface.background_clip = *v;
                    *bg_clip_explicit = true;
                }
                PropValue::BorderTopWidth(v) => surface.border_widths.top = ctx.length_px(v).max(0.0),
                PropValue::BorderRightWidth(v) => {
                    surface.border_widths.right = ctx.length_px(v).max(0.0);
                }
                PropValue::BorderBottomWidth(v) => {
                    surface.border_widths.bottom = ctx.length_px(v).max(0.0);
                }
                PropValue::BorderLeftWidth(v) => {
                    surface.border_widths.left = ctx.length_px(v).max(0.0);
                }
                PropValue::BorderTopColor(v) => {
                    if let Some(c) = ctx.color(v) {
                        surface.border_colors.top = c;
                    }
                }
                PropValue::BorderRightColor(v) => {
                    if let Some(c) = ctx.color(v) {
                        surface.border_colors.right = c;
                    }
                }
                PropValue::BorderBottomColor(v) => {
                    if let Some(c) = ctx.color(v) {
                        surface.border_colors.bottom = c;
                    }
                }
                PropValue::BorderLeftColor(v) => {
                    if let Some(c) = ctx.color(v) {
                        surface.border_colors.left = c;
                    }
                }
                PropValue::BorderStyle(v) => {
                    surface.border_style = *v;
                    surface.border_styles = crate::style::BorderStyles::uniform(*v);
                }
                PropValue::BorderTopStyle(v) => {
                    surface.border_styles = surface.border_styles.with_side(0, *v);
                    surface.border_style = surface.border_styles.side(0);
                }
                PropValue::BorderRightStyle(v) => {
                    surface.border_styles = surface.border_styles.with_side(1, *v);
                    if let Some(u) = surface.border_styles.uniform_style() {
                        surface.border_style = u;
                    }
                }
                PropValue::BorderBottomStyle(v) => {
                    surface.border_styles = surface.border_styles.with_side(2, *v);
                    if let Some(u) = surface.border_styles.uniform_style() {
                        surface.border_style = u;
                    }
                }
                PropValue::BorderLeftStyle(v) => {
                    surface.border_styles = surface.border_styles.with_side(3, *v);
                    if let Some(u) = surface.border_styles.uniform_style() {
                        surface.border_style = u;
                    }
                }
                PropValue::BorderTopLeftRadius(v) => {
                    let x = ctx.length(&v.x);
                    let y = v.y.as_ref().map_or_else(|| x.clone(), |ly| ctx.length(&**ly));
                    surface.border_radius.top_left = ResolvedCornerRadius::elliptical(x, y);
                }
                PropValue::BorderTopRightRadius(v) => {
                    let x = ctx.length(&v.x);
                    let y = v.y.as_ref().map_or_else(|| x.clone(), |ly| ctx.length(&**ly));
                    surface.border_radius.top_right = ResolvedCornerRadius::elliptical(x, y);
                }
                PropValue::BorderBottomRightRadius(v) => {
                    let x = ctx.length(&v.x);
                    let y = v.y.as_ref().map_or_else(|| x.clone(), |ly| ctx.length(&**ly));
                    surface.border_radius.bottom_right = ResolvedCornerRadius::elliptical(x, y);
                }
                PropValue::BorderBottomLeftRadius(v) => {
                    let x = ctx.length(&v.x);
                    let y = v.y.as_ref().map_or_else(|| x.clone(), |ly| ctx.length(&**ly));
                    surface.border_radius.bottom_left = ResolvedCornerRadius::elliptical(x, y);
                }
                PropValue::BorderImageSource(v) => {
                    let src = match v {
                        crate::values::BorderImageSourceSpec::None => None,
                        crate::values::BorderImageSourceSpec::Image(img) => {
                            Some(ctx.paint_image(&**img))
                        }
                    };
                    Arc::make_mut(
                        surface
                            .border_image
                            .get_or_insert_with(|| Arc::new(ResolvedBorderImage::default())),
                    )
                    .source = src;
                }
                PropValue::BorderImageSlice(v) => {
                    Arc::make_mut(
                        surface
                            .border_image
                            .get_or_insert_with(|| Arc::new(ResolvedBorderImage::default())),
                    )
                    .slice = *v;
                }
                PropValue::BorderImageWidth(v) => {
                    let sides = std::array::from_fn(|i| match &v.sides[i] {
                        crate::values::BorderImageWidthDim::Number(n) => {
                            ResolvedBorderImageWidthDim::Number(*n)
                        }
                        crate::values::BorderImageWidthDim::Length(l) => {
                            ResolvedBorderImageWidthDim::Length(ctx.length(l))
                        }
                        crate::values::BorderImageWidthDim::Auto => {
                            ResolvedBorderImageWidthDim::Auto
                        }
                    });
                    Arc::make_mut(
                        surface
                            .border_image
                            .get_or_insert_with(|| Arc::new(ResolvedBorderImage::default())),
                    )
                    .width = ResolvedBorderImageWidth { sides };
                }
                PropValue::BorderImageOutset(v) => {
                    let sides = std::array::from_fn(|i| match &v.sides[i] {
                        crate::values::BorderImageOutsetDim::Number(n) => {
                            ResolvedBorderImageOutsetDim::Number(*n)
                        }
                        crate::values::BorderImageOutsetDim::Length(l) => {
                            ResolvedBorderImageOutsetDim::Px(ctx.length_px(l).max(0.0))
                        }
                    });
                    Arc::make_mut(
                        surface
                            .border_image
                            .get_or_insert_with(|| Arc::new(ResolvedBorderImage::default())),
                    )
                    .outset = ResolvedBorderImageOutset { sides };
                }
                PropValue::BorderImageRepeat(v) => {
                    Arc::make_mut(
                        surface
                            .border_image
                            .get_or_insert_with(|| Arc::new(ResolvedBorderImage::default())),
                    )
                    .repeat = *v;
                }
                PropValue::BoxShadow(v) => surface.box_shadows = ctx.box_shadow_decl(v),
                PropValue::OutlineWidth(v) => {
                    outline.width_px = ctx.length_px(v).max(0.0);
                    outline.width_set = true;
                    outline.touched = true;
                }
                PropValue::OutlineStyle(v) => {
                    outline.style = *v;
                    outline.style_set = true;
                    outline.touched = true;
                }
                PropValue::OutlineColor(v) => {
                    if let Some(c) = ctx.color(v) {
                        outline.color = c;
                    }
                    outline.touched = true;
                }
                PropValue::OutlineOffset(v) => {
                    outline.offset_px = ctx.length_px(v);
                    outline.touched = true;
                }
                PropValue::ColumnRuleWidth(v) => {
                    column_rule.width_px = ctx.length_px(v).max(0.0);
                    column_rule.width_set = true;
                    column_rule.touched = true;
                }
                PropValue::ColumnRuleStyle(v) => {
                    column_rule.style = *v;
                    column_rule.touched = true;
                }
                PropValue::ColumnRuleColor(v) => {
                    if let Some(c) = ctx.color(v) {
                        column_rule.color = c;
                    }
                    column_rule.touched = true;
                }
                PropValue::Ring(v) => surface.ring = ctx.ring_decl(v),
                PropValue::DivideX(v) => {
                    surface.divide_x = v.as_ref().map(|l| ctx.length_px(l).max(0.0));
                }
                PropValue::DivideY(v) => {
                    surface.divide_y = v.as_ref().map(|l| ctx.length_px(l).max(0.0));
                }
                PropValue::DivideColor(v) => {
                    if let Some(c) = ctx.color(v) {
                        surface.divide_color = c;
                    }
                }
                PropValue::DivideStyle(v) => surface.divide_style = *v,
                PropValue::DivideXReverse(v) => surface.divide_x_reverse = *v,
                PropValue::DivideYReverse(v) => surface.divide_y_reverse = *v,
                PropValue::SvgFill(v) => {
                    surface.svg_fill = v.resolve_with_scheme(
                        ctx.current_color,
                        ctx.dark_scheme,
                        |id| tokens.get_color(id),
                    );
                }
                PropValue::SvgStroke(v) => {
                    surface.svg_stroke = v.resolve_with_scheme(
                        ctx.current_color,
                        ctx.dark_scheme,
                        |id| tokens.get_color(id),
                    );
                }
                PropValue::SvgStrokeWidth(v) => {
                    surface.svg_stroke_width = v.as_ref().map(|l| ctx.length_px(l).max(0.0));
                }

                // === Band 2: Paint (Effects) ===
                PropValue::Opacity(v) => {
                    effects.get_or_insert_with(ComputedEffects::default).opacity =
                        v.clamp(0.0, 1.0);
                }
                PropValue::MixBlendMode(v) => {
                    effects
                        .get_or_insert_with(ComputedEffects::default)
                        .mix_blend_mode = *v;
                }
                PropValue::Isolation(v) => {
                    effects
                        .get_or_insert_with(ComputedEffects::default)
                        .isolation = *v;
                }
                PropValue::Filter(v) => {
                    effects.get_or_insert_with(ComputedEffects::default).filters =
                        ctx.filter_decl(v);
                }
                PropValue::BackdropFilter(v) => {
                    effects
                        .get_or_insert_with(ComputedEffects::default)
                        .backdrop_filters = ctx.filter_decl(v);
                }
                PropValue::ClipPath(v) => {
                    effects
                        .get_or_insert_with(ComputedEffects::default)
                        .clip_path = ctx.clip_shape(&v.0);
                }
                PropValue::MaskImage(v) => {
                    effects.get_or_insert_with(ComputedEffects::default).mask =
                        ctx.mask_image_decl(v);
                }
                PropValue::Transform(v) => {
                    effects
                        .get_or_insert_with(ComputedEffects::default)
                        .transforms = ctx.transform_decl(v);
                }
                PropValue::TransformOrigin(v) => {
                    effects
                        .get_or_insert_with(ComputedEffects::default)
                        .transform_origin = [ctx.length(&v[0]), ctx.length(&v[1]), ctx.length(&v[2])];
                }
                PropValue::Perspective(v) => {
                    effects
                        .get_or_insert_with(ComputedEffects::default)
                        .perspective_px = v.as_ref().map(|l| ctx.length_px(l).max(0.0));
                }
                PropValue::PerspectiveOrigin(v) => {
                    effects
                        .get_or_insert_with(ComputedEffects::default)
                        .perspective_origin = [ctx.length(&v[0]), ctx.length(&v[1])];
                }
                PropValue::TransformStyle(v) => {
                    effects
                        .get_or_insert_with(ComputedEffects::default)
                        .transform_style = *v;
                }
                PropValue::BackfaceVisibility(v) => {
                    effects
                        .get_or_insert_with(ComputedEffects::default)
                        .backface_visibility = *v;
                }
                PropValue::CompositorHint(v) => {
                    effects
                        .get_or_insert_with(ComputedEffects::default)
                        .compositor_hint = *v;
                }

                // === Band 3: Animation ===
                PropValue::TransitionProperty(v) => {
                    animation
                        .get_or_insert_with(ComputedAnimation::default)
                        .transition_property = v.resolve();
                }
                PropValue::TransitionBehavior(v) => {
                    animation
                        .get_or_insert_with(ComputedAnimation::default)
                        .transition_behavior = *v;
                }
                PropValue::TransitionDuration(v) => {
                    animation
                        .get_or_insert_with(ComputedAnimation::default)
                        .transition_duration_ms = v.resolve(tokens, 150.0).max(0.0);
                }
                PropValue::TransitionDelay(v) => {
                    animation
                        .get_or_insert_with(ComputedAnimation::default)
                        .transition_delay_ms = v.resolve(tokens, 0.0);
                }
                PropValue::TransitionTiming(v) => {
                    animation
                        .get_or_insert_with(ComputedAnimation::default)
                        .transition_timing = *v;
                }
                PropValue::Animation(v) => {
                    animation
                        .get_or_insert_with(ComputedAnimation::default)
                        .animation = v.resolve();
                }

                // === Band 4: Text (Reset) ===
                PropValue::TextDecorationLine(v) => {
                    text_reset
                        .get_or_insert_with(|| ComputedTextReset::initial(ctx.current_color))
                        .decoration_line = *v;
                }
                PropValue::TextDecorationStyle(v) => {
                    text_reset
                        .get_or_insert_with(|| ComputedTextReset::initial(ctx.current_color))
                        .decoration_style = *v;
                }
                PropValue::TextDecorationColor(v) => {
                    if let Some(c) = ctx.color(v) {
                        text_reset
                            .get_or_insert_with(|| ComputedTextReset::initial(ctx.current_color))
                            .decoration_color = c;
                    }
                }
                PropValue::TextDecorationThickness(v) => {
                    text_reset
                        .get_or_insert_with(|| ComputedTextReset::initial(ctx.current_color))
                        .decoration_thickness = *v;
                }
                PropValue::TextUnderlineOffset(v) => {
                    text_reset
                        .get_or_insert_with(|| ComputedTextReset::initial(ctx.current_color))
                        .underline_offset = *v;
                }
                PropValue::TextDecorationSkipInk(v) => {
                    text_reset
                        .get_or_insert_with(|| ComputedTextReset::initial(ctx.current_color))
                        .decoration_skip_ink = *v;
                }
                PropValue::TextOverflow(v) => {
                    text_reset
                        .get_or_insert_with(|| ComputedTextReset::initial(ctx.current_color))
                        .text_overflow = *v;
                }
                PropValue::LineClamp(v) => {
                    text_reset
                        .get_or_insert_with(|| ComputedTextReset::initial(ctx.current_color))
                        .line_clamp = *v;
                }
                PropValue::TextShadow(v) => {
                    text_reset
                        .get_or_insert_with(|| ComputedTextReset::initial(ctx.current_color))
                        .text_shadows = ctx.text_shadow_decl(v);
                }
                PropValue::VerticalAlign(v) => {
                    text_reset
                        .get_or_insert_with(|| ComputedTextReset::initial(ctx.current_color))
                        .vertical_align = *v;
                }
                PropValue::Content(v) => {
                    text_reset
                        .get_or_insert_with(|| ComputedTextReset::initial(ctx.current_color))
                        .content = v.resolve();
                }

                // === Band 4: Text (Inherited, Phase 2) ===
                PropValue::LetterSpacing(v) => {
                    let px = match v {
                        LetterSpacingExpr::Normal => 0.0,
                        LetterSpacingExpr::Length(l) => ctx.length_px(l),
                    };
                    get_text_env(&mut text_env_mut, text_env_arc).letter_spacing_px = px;
                }
                PropValue::WordSpacing(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).word_spacing_px =
                        ctx.length_px(v);
                }
                PropValue::FontFamily(v) => {
                    let mut entries: Vec<FontFamilyEntry> = Vec::with_capacity(v.0.as_ref().len());
                    for entry in v.0.as_ref() {
                        match entry {
                            FontFamilyEntrySpec::Named(name) if name.as_ref().starts_with("--") => {
                                if let Some(TokenValue::FontStack(stack)) =
                                    ctx.tokens.get(TokenId::from_name(name.as_ref()))
                                {
                                    for fe in stack.iter() {
                                        match fe {
                                            FontFamilyEntry::Sans => {
                                                entries.push(FontFamilyEntry::Sans);
                                            }
                                            FontFamilyEntry::Serif => {
                                                entries.push(FontFamilyEntry::Serif);
                                            }
                                            FontFamilyEntry::Mono => {
                                                entries.push(FontFamilyEntry::Mono);
                                            }
                                            FontFamilyEntry::Named(n) => {
                                                match n.as_str().trim().to_ascii_lowercase().as_str()
                                                {
                                                    "sans-serif" | "ui-sans-serif" => {
                                                        entries.push(FontFamilyEntry::Sans);
                                                    }
                                                    "serif" | "ui-serif" => {
                                                        entries.push(FontFamilyEntry::Serif);
                                                    }
                                                    "monospace" | "ui-monospace" => {
                                                        entries.push(FontFamilyEntry::Mono);
                                                    }
                                                    _ => entries.push(fe.clone()),
                                                }
                                            }
                                        }
                                    }
                                } else {
                                    entries.push(entry.resolve());
                                }
                            }
                            FontFamilyEntrySpec::Sans
                            | FontFamilyEntrySpec::Serif
                            | FontFamilyEntrySpec::Mono
                            | FontFamilyEntrySpec::Named(_) => {
                                entries.push(entry.resolve());
                            }
                        }
                    }
                    get_text_env(&mut text_env_mut, text_env_arc).font_family =
                        SmallCow::from_vec(entries);
                }
                PropValue::FontWeight(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).font_weight = *v;
                }
                PropValue::FontStyle(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).font_style = *v;
                }
                PropValue::FontStretch(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).font_stretch = *v;
                }
                PropValue::FontVariantNumeric(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).font_variant_numeric =
                        v.resolved();
                }
                PropValue::FontFeatures(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).font_features =
                        S::to_small_copy_cow(&v.0);
                }
                PropValue::FontSmoothing(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).font_smoothing = *v;
                }
                PropValue::TextAlign(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).text_align = *v;
                }
                PropValue::TextTransform(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).text_transform = *v;
                }
                PropValue::TextWrap(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).text_wrap = *v;
                }
                PropValue::WhiteSpace(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).white_space = *v;
                }
                PropValue::WordBreak(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).word_break = *v;
                }
                PropValue::OverflowWrap(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).overflow_wrap = *v;
                }
                PropValue::Hyphens(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).hyphens = *v;
                }
                PropValue::TextIndent(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).text_indent_px =
                        ctx.length_px(v);
                }
                PropValue::TabSize(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).tab_size = *v;
                }
                PropValue::ListStyleType(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).list_style_type = v.resolve();
                }
                PropValue::ListStylePosition(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).list_style_position = *v;
                }
                PropValue::ListStyleImage(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).list_style_image =
                        v.as_ref().map(resolve_image_source);
                }
                PropValue::WritingMode(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).writing_mode = *v;
                }
                PropValue::TextOrientation(v) => {
                    get_text_env(&mut text_env_mut, text_env_arc).text_orientation = *v;
                }

                // === Band 5: Interaction (Inherited) ===
                PropValue::Visibility(v) => interaction.inherited.visibility = *v,
                PropValue::PointerEvents(v) => interaction.inherited.pointer_events = *v,
                PropValue::Cursor(v) => {
                    let resolved = v.resolve();
                    interaction.inherited.cursor = resolved.fallback_keyword();
                    interaction.cursor = resolved;
                }
                PropValue::UserSelect(v) => interaction.user_select = *v,
                PropValue::ColorScheme(v) => interaction.color_scheme = *v,
                PropValue::AccentColor(v) => {
                    interaction.accent_color = match v {
                        ColorOrAuto::Auto => None,
                        ColorOrAuto::Color(ColorExpr::Inherit) => ctx.inherited_accent_color,
                        ColorOrAuto::Color(c) => ctx.color(c),
                    };
                }
                PropValue::CaretColor(v) => {
                    interaction.caret_color = match v {
                        ColorOrAuto::Auto => None,
                        ColorOrAuto::Color(c) => ctx.color(c),
                    };
                }
                PropValue::ForcedColorAdjust(v) => interaction.forced_color_adjust = *v,

                // === Band 5: Interaction (Reset) ===
                PropValue::Appearance(v) => interaction.appearance = *v,
                PropValue::FieldSizing(v) => interaction.field_sizing = *v,
                PropValue::Resize(v) => interaction.resize = *v,
                PropValue::ScrollBehavior(v) => interaction.scroll_behavior = *v,
                PropValue::ScrollbarColor(v) => {
                    interaction.scrollbar_color = match &**v {
                        ScrollbarColorsSpec::Auto => ResolvedScrollbarColors::Auto,
                        ScrollbarColorsSpec::Custom {
                            thumb,
                            track,
                            resets_prior: _,
                        } => {
                            ResolvedScrollbarColors::Custom {
                                thumb: thumb
                                    .as_ref()
                                    .and_then(|c| ctx.color(c))
                                    .unwrap_or(ctx.current_color),
                                track: track
                                    .as_ref()
                                    .and_then(|c| ctx.color(c))
                                    .unwrap_or(IssColor::TRANSPARENT),
                            }
                        }
                    };
                }
                PropValue::ScrollbarWidth(v) => interaction.scrollbar_width = *v,
                PropValue::ScrollbarGutter(v) => interaction.scrollbar_gutter = *v,
                PropValue::ScrollMarginTop(v) => interaction.scroll_margin.top = ctx.length(v),
                PropValue::ScrollMarginRight(v) => interaction.scroll_margin.right = ctx.length(v),
                PropValue::ScrollMarginBottom(v) => {
                    interaction.scroll_margin.bottom = ctx.length(v);
                }
                PropValue::ScrollMarginLeft(v) => interaction.scroll_margin.left = ctx.length(v),
                PropValue::ScrollPaddingTop(v) => interaction.scroll_padding.top = ctx.length(v),
                PropValue::ScrollPaddingRight(v) => {
                    interaction.scroll_padding.right = ctx.length(v);
                }
                PropValue::ScrollPaddingBottom(v) => {
                    interaction.scroll_padding.bottom = ctx.length(v);
                }
                PropValue::ScrollPaddingLeft(v) => interaction.scroll_padding.left = ctx.length(v),
                PropValue::ScrollSnapAlign(v) => interaction.scroll_snap_align = *v,
                PropValue::ScrollSnapStop(v) => interaction.scroll_snap_stop = *v,
                PropValue::ScrollSnapType(v) => interaction.scroll_snap_type = *v,
                PropValue::ScrollSnapStrictness(v) => interaction.scroll_snap_strictness = *v,
                PropValue::TouchAction(v) => interaction.touch_action = v.resolved(),
                PropValue::SrOnly(v) => interaction.sr_only = *v,
            }
        }

        for entry in winning_rules {
            match entry {
                WinningEntry::Single(rule) => apply_phase2_value(
                    &rule.value,
                    &mut layout,
                    &mut surface,
                    &mut interaction,
                    &mut effects,
                    &mut text_reset,
                    &mut animation,
                    &mut outline,
                    &mut column_rule,
                    &mut bg_clip_explicit,
                    &mut text_env_mut,
                    &text_env_arc,
                    &tokens,
                    &ctx,
                ),
                WinningEntry::Multiple(_, mut list) => {
                    list.sort_by(|a, b| (a.tier, &a.predicate).cmp(&(b.tier, &b.predicate)));
                    let mut folded = list[0].value.to_owned_value();
                    for r in &list[1..] {
                        let rhs = r.value.to_owned_value();
                        folded = crate::style::monoid::compose_prop_values(&folded, &rhs);
                    }
                    apply_phase2_value(
                        &folded,
                        &mut layout,
                        &mut surface,
                        &mut interaction,
                        &mut effects,
                        &mut text_reset,
                        &mut animation,
                        &mut outline,
                        &mut column_rule,
                        &mut bg_clip_explicit,
                        &mut text_env_mut,
                        &text_env_arc,
                        &tokens,
                        &ctx,
                    );
                }
            }
        }

        if bg_clip_explicit && !surface.background_layers.is_empty() {
            let clip = surface.background_clip;
            let updated: Vec<_> = surface
                .background_layers
                .iter()
                .cloned()
                .map(|mut layer| {
                    layer.clip = clip;
                    layer
                })
                .collect();
            surface.background_layers = SmallCow::from_vec(updated);
        }

        if let Some(updated_text) = text_env_mut {
            text_env_arc = Arc::new(updated_text);
        }
    }

    if outline.touched && !outline.style_set && outline.width_px > 0.0 {
        outline.style = OutlineStyle::Solid;
    }
    if outline.touched
        && !outline.width_set
        && !matches!(outline.style, OutlineStyle::None | OutlineStyle::Hidden)
    {
        outline.width_px = 3.0;
    }
    if outline.touched && !matches!(outline.style, OutlineStyle::None) && outline.width_px > 0.0 {
        surface.outline = Some(ResolvedOutline {
            width_px: outline.width_px,
            style: outline.style,
            color: outline.color,
            offset_px: outline.offset_px,
        });
    }
    if column_rule.touched
        && !column_rule.width_set
        && !matches!(column_rule.style, BorderStyle::None | BorderStyle::Hidden)
    {
        column_rule.width_px = 3.0;
    }
    if column_rule.touched
        && !matches!(column_rule.style, BorderStyle::None | BorderStyle::Hidden)
        && column_rule.width_px > 0.0
    {
        surface.column_rule = Some(ResolvedColumnRule {
            width_px: column_rule.width_px,
            style: column_rule.style,
            color: column_rule.color,
        });
    }

    ComputedStyle {
        layout,
        surface,
        effects: effects.map(Arc::new),
        text: ComputedText {
            env: text_env_arc,
            reset: text_reset.map(Arc::new),
        },
        interaction,
        animation: animation.map(Arc::new),
        tokens,
    }
}

impl StyleSpec {
    /// Resolves this authored [`StyleSpec`] into an immutable, flat, structurally shared
    /// [`ComputedStyle`] using Ladybird's 3-phase computation order.
    pub fn compute(&self, parent: &InheritedEnv, env: &EvalEnv) -> ComputedStyle {
        match self {
            Self::Static(s) => compute_data(s, parent, env),
            Self::Owned(o) => compute_data(o, parent, env),
        }
    }

    /// Resolves this authored [`StyleSpec`] against a full [`SelectorEvalContext`].
    pub fn compute_with_ctx(
        &self,
        parent: &InheritedEnv,
        env: &EvalEnv,
        sel_ctx: &SelectorEvalContext,
    ) -> ComputedStyle {
        match self {
            Self::Static(s) => compute_data_with_ctx(s, parent, env, Some(sel_ctx), None),
            Self::Owned(o) => compute_data_with_ctx(o, parent, env, Some(sel_ctx), None),
        }
    }

    /// Resolves a specific [`PseudoElement`] (`::before`, `::after`, `::placeholder`, etc.)
    /// directly into a [`ComputedStyle`].
    pub fn compute_pseudo_with_ctx(
        &self,
        pseudo: PseudoElement,
        parent: &InheritedEnv,
        env: &EvalEnv,
        sel_ctx: &SelectorEvalContext,
    ) -> ComputedStyle {
        match self {
            Self::Static(s) => compute_data_with_ctx(s, parent, env, Some(sel_ctx), Some(pseudo)),
            Self::Owned(o) => compute_data_with_ctx(o, parent, env, Some(sel_ctx), Some(pseudo)),
        }
    }
}

impl crate::style::spec::TwStyle {
    /// Resolves this `.rodata` [`TwStyle`] directly into a [`ComputedStyle`] with zero
    /// intermediate heap copies for static concrete ASTs.
    #[inline]
    pub fn compute(self, parent: &InheritedEnv, env: &EvalEnv) -> ComputedStyle {
        compute_data(self.0, parent, env)
    }

    /// Resolves this `.rodata` [`TwStyle`] against a full [`SelectorEvalContext`].
    #[inline]
    pub fn compute_with_ctx(
        self,
        parent: &InheritedEnv,
        env: &EvalEnv,
        sel_ctx: &SelectorEvalContext,
    ) -> ComputedStyle {
        compute_data_with_ctx(self.0, parent, env, Some(sel_ctx), None)
    }
}
