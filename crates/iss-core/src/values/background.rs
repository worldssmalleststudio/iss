//! Shared typed multi-layer background and mask ASTs (`BackgroundStack`, `MaskStack`, `PaintImageSpec`).
//!
//! Both `background-image` and `mask-image` share [`PaintImageSpec`] / [`GradientSpec`] /
//! [`ImageSource`], supporting arbitrary multi-layer stacks, repeating gradients, N-stop
//! gradients with transition midpoint hints, and typed image assets.

use std::sync::Arc;

use crate::color::IssColor;
use crate::storage::{CowStr, SmallCopyCow, SmallCow, StaticStorage, Storage};
use crate::values::{ColorExpr, LengthExpr, ResolvedLength};
use crate::{
    BgAttachment, BgBlendMode, BgClip, BgOrigin, BgRepeat, BgSize, GradientDirection,
    GradientInterp, MaskClip, MaskComposite, MaskMode, MaskOrigin, MaskRepeat, RadialExtent,
    RadialShape,
};

/// Supported local/inline image decoding formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Webp,
    Svg,
}

/// Authored image asset source inside `StyleSpecData<S>`.
#[derive(Debug, Clone, PartialEq)]
pub enum ImageSource<S: Storage> {
    LocalFile { path: S::Str, format: ImageFormat },
    InlineBytes { bytes: S::Slice<u8>, format: ImageFormat },
    InlineSvg { data: S::Str },
}

impl Copy for ImageSource<StaticStorage> {}

/// Resolved image source carried in `ComputedStyle` and `PaintPlan`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ResolvedImageSource {
    LocalFile { path: CowStr, format: ImageFormat },
    InlineBytes { bytes: Arc<[u8]>, format: ImageFormat },
    InlineSvg { data: CowStr },
}

/// Linear gradient direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LinearDirection {
    AngleDeg(f32),
    SideOrCorner(GradientDirection),
}

/// Authored radial gradient size.
#[derive(Debug, Clone, PartialEq)]
pub enum RadialSizeSpec<S: Storage> {
    Extent(RadialExtent),
    ExplicitCircle(LengthExpr<S>),
    ExplicitEllipse(LengthExpr<S>, LengthExpr<S>),
}

impl Copy for RadialSizeSpec<StaticStorage> {}

/// Resolved radial gradient size.
#[derive(Debug, Clone, PartialEq)]
pub enum ResolvedRadialSize {
    Extent(RadialExtent),
    ExplicitCircle(ResolvedLength),
    ExplicitEllipse(ResolvedLength, ResolvedLength),
}

/// Authored gradient geometry kind.
#[derive(Debug, Clone, PartialEq)]
pub enum GradientKind<S: Storage> {
    Linear {
        direction: LinearDirection,
    },
    Radial {
        shape: RadialShape,
        size: RadialSizeSpec<S>,
        center: (LengthExpr<S>, LengthExpr<S>),
    },
    Conic {
        from_angle_deg: f32,
        center: (LengthExpr<S>, LengthExpr<S>),
    },
}

impl Copy for GradientKind<StaticStorage> {}

/// Authored gradient color stop (supports double-position stops and midpoint hints).
#[derive(Debug, Clone, PartialEq)]
pub struct GradientStopSpec<S: Storage> {
    pub color: ColorExpr<S>,
    pub position: Option<LengthExpr<S>>,
    pub position_end: Option<LengthExpr<S>>,
    pub hint: Option<LengthExpr<S>>,
}

impl Copy for GradientStopSpec<StaticStorage> {}

/// Authored gradient AST (arbitrary N stops, repeating or non-repeating).
#[derive(Debug, Clone, PartialEq)]
pub struct GradientSpec<S: Storage> {
    pub kind: GradientKind<S>,
    pub repeating: bool,
    pub interp: GradientInterp,
    pub stops: S::Slice<GradientStopSpec<S>>,
}

impl Copy for GradientSpec<StaticStorage> {}

/// Shared paintable image AST for both `background-image` and `mask-image`.
#[derive(Debug, Clone, PartialEq)]
pub enum PaintImageSpec<S: Storage> {
    Gradient(GradientSpec<S>),
    Image(ImageSource<S>),
}

impl Copy for PaintImageSpec<StaticStorage> {}

/// Authored background layer inside `StyleSpecData<S>`.
#[derive(Debug, Clone, PartialEq)]
pub struct BgLayerSpec<S: Storage> {
    pub source: PaintImageSpec<S>,
    pub size: BgSize,
    pub position: (LengthExpr<S>, LengthExpr<S>),
    pub repeat: BgRepeat,
    pub origin: BgOrigin,
    pub clip: BgClip,
    pub attachment: BgAttachment,
    pub blend: BgBlendMode,
}

impl Copy for BgLayerSpec<StaticStorage> {}

/// Authored background-image declaration (Reset-Barrier Monoid).
#[derive(Debug, Clone, PartialEq)]
pub enum BgImageDecl<S: Storage> {
    None,
    Explicit(S::Slice<BgLayerSpec<S>>),
}

impl Copy for BgImageDecl<StaticStorage> {}

/// Authored mask layer sharing [`PaintImageSpec`] with backgrounds.
#[derive(Debug, Clone, PartialEq)]
pub struct MaskLayerSpec<S: Storage> {
    pub source: PaintImageSpec<S>,
    pub mode: MaskMode,
    pub composite: MaskComposite,
    pub size: BgSize,
    pub position: (LengthExpr<S>, LengthExpr<S>),
    pub repeat: MaskRepeat,
    pub origin: MaskOrigin,
    pub clip: MaskClip,
}

impl Copy for MaskLayerSpec<StaticStorage> {}

/// Authored mask-image declaration.
#[derive(Debug, Clone, PartialEq)]
pub enum MaskImageDecl<S: Storage> {
    None,
    Explicit(S::Slice<MaskLayerSpec<S>>),
}

impl Copy for MaskImageDecl<StaticStorage> {}

// --- Resolved forms in ComputedStyle & PaintPlan ---

/// Concrete resolved gradient color stop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedGradientStop {
    pub color: IssColor,
    /// Normalized stop position along the gradient line (may be outside `[0, 1]` before repeat wrap).
    pub t: f32,
    /// CSS Images 4 color transition midpoint hint ratio in `(0.0, 1.0)` (`0.5` = linear midpoint).
    pub hint_ratio: f32,
}

impl Default for ResolvedGradientStop {
    #[inline]
    fn default() -> Self {
        Self {
            color: IssColor::TRANSPARENT,
            t: 0.0,
            hint_ratio: 0.5,
        }
    }
}

/// Box-local resolved gradient geometry in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResolvedGradientKind {
    Linear { p0: [f32; 2], p1: [f32; 2] },
    Radial { center: [f32; 2], rx: f32, ry: f32 },
    Conic { center: [f32; 2], from_angle_rad: f32 },
}

/// Concrete pixel-space gradient ready for both `GRADIENT_WGSL` and `SkiaBackend`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConcreteGradient {
    pub kind: ResolvedGradientKind,
    pub repeating: bool,
    pub interp: GradientInterp,
    pub repeat_start: f32,
    pub repeat_span: f32,
    pub stops: SmallCopyCow<ResolvedGradientStop, 4>,
}

/// Resolved paint image (shared by `ComputedBgLayer` and `ComputedMaskLayer`).
#[derive(Debug, Clone, PartialEq)]
pub enum PaintImage {
    Gradient(ConcreteGradient),
    Image(ResolvedImageSource),
}

/// Resolved background layer (index 0 = topmost per CSS Backgrounds L3; painted back-to-front).
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedBgLayer {
    pub source: PaintImage,
    pub size: BgSize,
    pub position: (ResolvedLength, ResolvedLength),
    pub repeat: BgRepeat,
    pub origin: BgOrigin,
    pub clip: BgClip,
    pub attachment: BgAttachment,
    pub blend: BgBlendMode,
}

/// Resolved mask layer (preserves all N stops and compositing mode).
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedMaskLayer {
    pub source: PaintImage,
    pub mode: MaskMode,
    pub composite: MaskComposite,
    pub size: BgSize,
    pub position: (ResolvedLength, ResolvedLength),
    pub repeat: MaskRepeat,
    pub origin: MaskOrigin,
    pub clip: MaskClip,
}

/// Ordered resolved background layers (index 0 = topmost per CSS Backgrounds L3).
pub type BackgroundStack = SmallCow<ComputedBgLayer, 2>;

/// Ordered resolved mask layers (index 0 = topmost per CSS Masking L1).
pub type MaskStack = SmallCow<ComputedMaskLayer, 2>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_background_and_mask_decls_need_no_drop() {
        assert!(!core::mem::needs_drop::<BgImageDecl<StaticStorage>>());
        assert!(!core::mem::needs_drop::<MaskImageDecl<StaticStorage>>());
        assert!(!core::mem::needs_drop::<GradientSpec<StaticStorage>>());
        assert!(!core::mem::needs_drop::<ImageSource<StaticStorage>>());
    }
}
