//! Shared typed multi-layer background and mask ASTs (`BackgroundStack`, `MaskStack`, `PaintImageSpec`).
//!
//! Both `background-image` and `mask-image` share [`PaintImageSpec`] / [`GradientSpec`] /
//! [`ImageSource`], supporting arbitrary multi-layer stacks, repeating gradients, N-stop
//! gradients with transition midpoint hints, and typed image assets.

use std::sync::Arc;

use crate::color::{parse_arbitrary_color, parse_color_token, IssColor};
use crate::storage::{CowStr, OwnedStorage, SmallCopyCow, SmallCow, StaticStorage, Storage};
use crate::values::{ColorExpr, LengthExpr, ResolvedLength};
use crate::{
    BgAttachment, BgBlendMode, BgClip, BgOrigin, BgRepeat, BgSize,
    GradientDirection, GradientInterp, MaskClip, MaskComposite, MaskMode, MaskOrigin, MaskRepeat,
    RadialExtent, RadialShape,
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

impl<S: Storage> ImageSource<S> {
    pub fn to_owned_source(&self) -> ImageSource<OwnedStorage> {
        match self {
            Self::LocalFile { path, format } => ImageSource::LocalFile {
                path: Arc::from(path.as_ref()),
                format: *format,
            },
            Self::InlineBytes { bytes, format } => ImageSource::InlineBytes {
                bytes: Arc::from(bytes.as_ref()),
                format: *format,
            },
            Self::InlineSvg { data } => ImageSource::InlineSvg {
                data: Arc::from(data.as_ref()),
            },
        }
    }
}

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

impl<S: Storage> RadialSizeSpec<S> {
    pub fn to_owned_spec(&self) -> RadialSizeSpec<OwnedStorage> {
        match self {
            Self::Extent(e) => RadialSizeSpec::Extent(*e),
            Self::ExplicitCircle(r) => RadialSizeSpec::ExplicitCircle(r.to_owned_expr()),
            Self::ExplicitEllipse(rx, ry) => {
                RadialSizeSpec::ExplicitEllipse(rx.to_owned_expr(), ry.to_owned_expr())
            }
        }
    }
}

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

impl<S: Storage> GradientKind<S> {
    pub fn to_owned_spec(&self) -> GradientKind<OwnedStorage> {
        match self {
            Self::Linear { direction } => GradientKind::Linear {
                direction: *direction,
            },
            Self::Radial {
                shape,
                size,
                center,
            } => GradientKind::Radial {
                shape: *shape,
                size: size.to_owned_spec(),
                center: (center.0.to_owned_expr(), center.1.to_owned_expr()),
            },
            Self::Conic {
                from_angle_deg,
                center,
            } => GradientKind::Conic {
                from_angle_deg: *from_angle_deg,
                center: (center.0.to_owned_expr(), center.1.to_owned_expr()),
            },
        }
    }
}

/// Authored gradient color stop (supports double-position stops and midpoint hints).
#[derive(Debug, Clone, PartialEq)]
pub struct GradientStopSpec<S: Storage> {
    pub color: ColorExpr<S>,
    pub position: Option<LengthExpr<S>>,
    pub position_end: Option<LengthExpr<S>>,
    pub hint: Option<LengthExpr<S>>,
}

impl Copy for GradientStopSpec<StaticStorage> {}

impl<S: Storage> GradientStopSpec<S> {
    pub fn to_owned_spec(&self) -> GradientStopSpec<OwnedStorage> {
        GradientStopSpec {
            color: self.color.to_owned_expr(),
            position: self.position.as_ref().map(LengthExpr::to_owned_expr),
            position_end: self.position_end.as_ref().map(LengthExpr::to_owned_expr),
            hint: self.hint.as_ref().map(LengthExpr::to_owned_expr),
        }
    }
}

/// Authored gradient AST (arbitrary N stops, repeating or non-repeating).
#[derive(Debug, Clone, PartialEq)]
pub struct GradientSpec<S: Storage> {
    pub kind: GradientKind<S>,
    pub repeating: bool,
    pub interp: GradientInterp,
    pub stops: S::Slice<GradientStopSpec<S>>,
}

impl Copy for GradientSpec<StaticStorage> {}

impl<S: Storage> GradientSpec<S> {
    pub fn to_owned_spec(&self) -> GradientSpec<OwnedStorage> {
        let stops: Vec<GradientStopSpec<OwnedStorage>> = self
            .stops
            .as_ref()
            .iter()
            .map(GradientStopSpec::to_owned_spec)
            .collect();
        GradientSpec {
            kind: self.kind.to_owned_spec(),
            repeating: self.repeating,
            interp: self.interp,
            stops: Arc::from(stops),
        }
    }
}

/// Shared paintable image AST for both `background-image` and `mask-image`.
#[derive(Debug, Clone, PartialEq)]
pub enum PaintImageSpec<S: Storage> {
    Gradient(GradientSpec<S>),
    Image(ImageSource<S>),
}

impl Copy for PaintImageSpec<StaticStorage> {}

impl<S: Storage> PaintImageSpec<S> {
    pub fn to_owned_spec(&self) -> PaintImageSpec<OwnedStorage> {
        match self {
            Self::Gradient(g) => PaintImageSpec::Gradient(g.to_owned_spec()),
            Self::Image(i) => PaintImageSpec::Image(i.to_owned_source()),
        }
    }
}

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

impl<S: Storage> BgLayerSpec<S> {
    pub fn to_owned_spec(&self) -> BgLayerSpec<OwnedStorage> {
        BgLayerSpec {
            source: self.source.to_owned_spec(),
            size: self.size,
            position: (self.position.0.to_owned_expr(), self.position.1.to_owned_expr()),
            repeat: self.repeat,
            origin: self.origin,
            clip: self.clip,
            attachment: self.attachment,
            blend: self.blend,
        }
    }
}

/// Algebraic `via-*` / `via-none` slot state (closes dead `via_cleared` flag cleanly).
#[derive(Debug, Clone, PartialEq)]
pub enum ViaSlot<S: Storage> {
    Unset,
    Cleared,
    Set(GradientStopSpec<S>),
}

impl Copy for ViaSlot<StaticStorage> {}

impl<S: Storage> ViaSlot<S> {
    pub fn to_owned_slot(&self) -> ViaSlot<OwnedStorage> {
        match self {
            Self::Unset => ViaSlot::Unset,
            Self::Cleared => ViaSlot::Cleared,
            Self::Set(stop) => ViaSlot::Set(stop.to_owned_spec()),
        }
    }
}

impl ViaSlot<OwnedStorage> {
    #[inline]
    pub fn overlay(&self, other: &Self) -> Self {
        match other {
            Self::Unset => self.clone(),
            Self::Cleared => Self::Cleared,
            Self::Set(s) => Self::Set(s.clone()),
        }
    }
}

/// Composable Tailwind v4 background gradient utility slots (`bg-linear-to-r`, `from-*`, `via-*`, `to-*`).
///
/// Layer modifiers (`size`, `position`, `repeat`, `origin`, `attachment`, `blend`) live
/// orthogonally in [`BgModifiers`] so image source resets never interfere with modifier associativity.
#[derive(Debug, Clone, PartialEq)]
pub struct BgGradientSlots<S: Storage> {
    pub kind: Option<GradientKind<S>>,
    pub radial_shape: Option<RadialShape>,
    pub radial_extent: Option<RadialExtent>,
    pub interp: Option<GradientInterp>,
    pub grad_at: Option<(LengthExpr<S>, LengthExpr<S>)>,
    pub from: Option<GradientStopSpec<S>>,
    pub from_pos: Option<LengthExpr<S>>,
    pub via: ViaSlot<S>,
    pub via_pos: Option<LengthExpr<S>>,
    pub to: Option<GradientStopSpec<S>>,
    pub to_pos: Option<LengthExpr<S>>,
}

impl Copy for BgGradientSlots<StaticStorage> {}

impl<S: Storage> BgGradientSlots<S> {
    pub const fn empty() -> Self {
        Self {
            kind: None,
            radial_shape: None,
            radial_extent: None,
            interp: None,
            grad_at: None,
            from: None,
            from_pos: None,
            via: ViaSlot::Unset,
            via_pos: None,
            to: None,
            to_pos: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.kind.is_none()
            && self.radial_shape.is_none()
            && self.radial_extent.is_none()
            && self.interp.is_none()
            && self.grad_at.is_none()
            && self.from.is_none()
            && self.from_pos.is_none()
            && matches!(self.via, ViaSlot::Unset)
            && self.via_pos.is_none()
            && self.to.is_none()
            && self.to_pos.is_none()
    }

    pub fn to_owned_slots(&self) -> BgGradientSlots<OwnedStorage> {
        BgGradientSlots {
            kind: self.kind.as_ref().map(GradientKind::to_owned_spec),
            radial_shape: self.radial_shape,
            radial_extent: self.radial_extent,
            interp: self.interp,
            grad_at: self
                .grad_at
                .as_ref()
                .map(|(x, y)| (x.to_owned_expr(), y.to_owned_expr())),
            from: self.from.as_ref().map(GradientStopSpec::to_owned_spec),
            from_pos: self.from_pos.as_ref().map(LengthExpr::to_owned_expr),
            via: self.via.to_owned_slot(),
            via_pos: self.via_pos.as_ref().map(LengthExpr::to_owned_expr),
            to: self.to.as_ref().map(GradientStopSpec::to_owned_spec),
            to_pos: self.to_pos.as_ref().map(LengthExpr::to_owned_expr),
        }
    }
}

impl BgGradientSlots<OwnedStorage> {
    /// Right-biased per-slot overlay preserving `via-none` (`ViaSlot::Cleared`).
    pub fn overlay(&self, other: &Self) -> Self {
        Self {
            kind: other.kind.clone().or_else(|| self.kind.clone()),
            radial_shape: other.radial_shape.or(self.radial_shape),
            radial_extent: other.radial_extent.or(self.radial_extent),
            interp: other.interp.or(self.interp),
            grad_at: other.grad_at.clone().or_else(|| self.grad_at.clone()),
            from: other.from.clone().or_else(|| self.from.clone()),
            from_pos: other.from_pos.clone().or_else(|| self.from_pos.clone()),
            via: self.via.overlay(&other.via),
            via_pos: other.via_pos.clone().or_else(|| self.via_pos.clone()),
            to: other.to.clone().or_else(|| self.to.clone()),
            to_pos: other.to_pos.clone().or_else(|| self.to_pos.clone()),
        }
    }
}

/// 2D background position coordinate pair `(x, y)`.
pub type BgPosExpr<S> = (LengthExpr<S>, LengthExpr<S>);

/// Orthogonal background layer modifiers (`size`, `position`, `repeat`, `origin`, `attachment`, `blend`).
///
/// Composes via pointwise right-biased overlay independently of [`BgImageSource`], guaranteeing
/// strict monoid associativity across `Explicit`, `None`, `Unset`, and `Slots`.
#[derive(Debug, Clone, PartialEq)]
pub struct BgModifiers<S: Storage> {
    pub size: Option<BgSize>,
    pub size_list: Option<S::Slice<BgSize>>,
    pub position: Option<BgPosExpr<S>>,
    pub position_list: Option<S::Slice<BgPosExpr<S>>>,
    pub repeat: Option<BgRepeat>,
    pub repeat_list: Option<S::Slice<BgRepeat>>,
    pub origin: Option<BgOrigin>,
    pub origin_list: Option<S::Slice<BgOrigin>>,
    pub attachment: Option<BgAttachment>,
    pub blend: Option<BgBlendMode>,
    pub blend_list: Option<S::Slice<BgBlendMode>>,
}

impl Copy for BgModifiers<StaticStorage> {}

impl<S: Storage> BgModifiers<S> {
    pub const fn empty() -> Self {
        Self {
            size: None,
            size_list: None,
            position: None,
            position_list: None,
            repeat: None,
            repeat_list: None,
            origin: None,
            origin_list: None,
            attachment: None,
            blend: None,
            blend_list: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.size.is_none()
            && self.size_list.is_none()
            && self.position.is_none()
            && self.position_list.is_none()
            && self.repeat.is_none()
            && self.repeat_list.is_none()
            && self.origin.is_none()
            && self.origin_list.is_none()
            && self.attachment.is_none()
            && self.blend.is_none()
            && self.blend_list.is_none()
    }

    pub fn to_owned_mods(&self) -> BgModifiers<OwnedStorage> {
        BgModifiers {
            size: self.size,
            size_list: self.size_list.as_ref().map(|s| Arc::from(s.as_ref())),
            position: self
                .position
                .as_ref()
                .map(|(x, y)| (x.to_owned_expr(), y.to_owned_expr())),
            position_list: self.position_list.as_ref().map(|s| {
                Arc::from(
                    s.as_ref()
                        .iter()
                        .map(|(x, y)| (x.to_owned_expr(), y.to_owned_expr()))
                        .collect::<Vec<_>>(),
                )
            }),
            repeat: self.repeat,
            repeat_list: self.repeat_list.as_ref().map(|s| Arc::from(s.as_ref())),
            origin: self.origin,
            origin_list: self.origin_list.as_ref().map(|s| Arc::from(s.as_ref())),
            attachment: self.attachment,
            blend: self.blend,
            blend_list: self.blend_list.as_ref().map(|s| Arc::from(s.as_ref())),
        }
    }
}

impl BgModifiers<OwnedStorage> {
    pub fn overlay(&self, other: &Self) -> Self {
        Self {
            size: if other.size_list.is_some() {
                other.size_list.as_ref().and_then(|v| v.first().copied())
            } else {
                other.size.or(self.size)
            },
            size_list: if other.size_list.is_some() {
                other.size_list.clone()
            } else if other.size.is_some() {
                None
            } else {
                self.size_list.clone()
            },
            position: if other.position_list.is_some() {
                other.position_list.as_ref().and_then(|v| v.first().cloned())
            } else {
                other.position.clone().or_else(|| self.position.clone())
            },
            position_list: if other.position_list.is_some() {
                other.position_list.clone()
            } else if other.position.is_some() {
                None
            } else {
                self.position_list.clone()
            },
            repeat: if other.repeat_list.is_some() {
                other.repeat_list.as_ref().and_then(|v| v.first().copied())
            } else {
                other.repeat.or(self.repeat)
            },
            repeat_list: if other.repeat_list.is_some() {
                other.repeat_list.clone()
            } else if other.repeat.is_some() {
                None
            } else {
                self.repeat_list.clone()
            },
            origin: if other.origin_list.is_some() {
                other.origin_list.as_ref().and_then(|v| v.first().copied())
            } else {
                other.origin.or(self.origin)
            },
            origin_list: if other.origin_list.is_some() {
                other.origin_list.clone()
            } else if other.origin.is_some() {
                None
            } else {
                self.origin_list.clone()
            },
            attachment: other.attachment.or(self.attachment),
            blend: if other.blend_list.is_some() {
                other.blend_list.as_ref().and_then(|v| v.first().copied())
            } else {
                other.blend.or(self.blend)
            },
            blend_list: if other.blend_list.is_some() {
                other.blend_list.clone()
            } else if other.blend.is_some() {
                None
            } else {
                self.blend_list.clone()
            },
        }
    }
}

/// Authored background-image source component (Reset-Barrier Monoid with `Unset` identity).
#[derive(Debug, Clone, PartialEq)]
pub enum BgImageSource<S: Storage> {
    Unset,
    None,
    Explicit(S::Slice<BgLayerSpec<S>>),
    Slots {
        slots: S::Ref<BgGradientSlots<S>>,
        resets_prior: bool,
    },
}

impl Copy for BgImageSource<StaticStorage> {}

impl<S: Storage> BgImageSource<S> {
    pub fn to_owned_source(&self) -> BgImageSource<OwnedStorage> {
        match self {
            Self::Unset => BgImageSource::Unset,
            Self::None => BgImageSource::None,
            Self::Explicit(layers) => {
                let owned: Vec<BgLayerSpec<OwnedStorage>> =
                    layers.as_ref().iter().map(BgLayerSpec::to_owned_spec).collect();
                BgImageSource::Explicit(Arc::from(owned))
            }
            Self::Slots {
                slots,
                resets_prior,
            } => BgImageSource::Slots {
                slots: Arc::new(slots.to_owned_slots()),
                resets_prior: *resets_prior,
            },
        }
    }
}

/// Authored background-image declaration: product monoid of `(source, modifiers)`.
#[derive(Debug, Clone, PartialEq)]
pub struct BgImageDecl<S: Storage> {
    pub source: BgImageSource<S>,
    pub modifiers: Option<S::Ref<BgModifiers<S>>>,
}

impl Copy for BgImageDecl<StaticStorage> {}

impl<S: Storage> BgImageDecl<S> {
    pub fn to_owned_decl(&self) -> BgImageDecl<OwnedStorage> {
        BgImageDecl {
            source: self.source.to_owned_source(),
            modifiers: self.modifiers.as_ref().map(|m| Arc::new(m.to_owned_mods())),
        }
    }
}

impl BgImageDecl<OwnedStorage> {
    #[inline]
    pub fn none() -> Self {
        Self {
            source: BgImageSource::None,
            modifiers: None,
        }
    }

    #[inline]
    pub fn explicit(layers: Arc<[BgLayerSpec<OwnedStorage>]>) -> Self {
        Self {
            source: BgImageSource::Explicit(layers),
            modifiers: None,
        }
    }

    #[inline]
    pub fn slots(slots: BgGradientSlots<OwnedStorage>, resets_prior: bool) -> Self {
        Self {
            source: BgImageSource::Slots {
                slots: Arc::new(slots),
                resets_prior,
            },
            modifiers: None,
        }
    }

    #[inline]
    pub fn modifiers(mods: BgModifiers<OwnedStorage>) -> Self {
        Self {
            source: BgImageSource::Unset,
            modifiers: Some(Arc::new(mods)),
        }
    }
}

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

impl<S: Storage> MaskLayerSpec<S> {
    pub fn to_owned_spec(&self) -> MaskLayerSpec<OwnedStorage> {
        MaskLayerSpec {
            source: self.source.to_owned_spec(),
            mode: self.mode,
            composite: self.composite,
            size: self.size,
            position: (self.position.0.to_owned_expr(), self.position.1.to_owned_expr()),
            repeat: self.repeat,
            origin: self.origin,
            clip: self.clip,
        }
    }
}

/// Single edge-mask stop configuration for Tailwind v4.1 `mask-{t,r,b,l}-{from,to}-*`.
#[derive(Debug, Clone, PartialEq)]
pub struct MaskEdgeStopSpec<S: Storage> {
    pub from_color: Option<ColorExpr<S>>,
    pub from_pos: Option<LengthExpr<S>>,
    pub to_color: Option<ColorExpr<S>>,
    pub to_pos: Option<LengthExpr<S>>,
}

impl Copy for MaskEdgeStopSpec<StaticStorage> {}

impl<S: Storage> MaskEdgeStopSpec<S> {
    pub const fn empty() -> Self {
        Self {
            from_color: None,
            from_pos: None,
            to_color: None,
            to_pos: None,
        }
    }

    pub fn to_owned_spec(&self) -> MaskEdgeStopSpec<OwnedStorage> {
        MaskEdgeStopSpec {
            from_color: self.from_color.as_ref().map(ColorExpr::to_owned_expr),
            from_pos: self.from_pos.as_ref().map(LengthExpr::to_owned_expr),
            to_color: self.to_color.as_ref().map(ColorExpr::to_owned_expr),
            to_pos: self.to_pos.as_ref().map(LengthExpr::to_owned_expr),
        }
    }
}

impl MaskEdgeStopSpec<OwnedStorage> {
    pub fn overlay(&self, other: &Self) -> Self {
        Self {
            from_color: other.from_color.clone().or_else(|| self.from_color.clone()),
            from_pos: other.from_pos.clone().or_else(|| self.from_pos.clone()),
            to_color: other.to_color.clone().or_else(|| self.to_color.clone()),
            to_pos: other.to_pos.clone().or_else(|| self.to_pos.clone()),
        }
    }
}

/// Composable Tailwind v4 mask gradient utility slots (`mask-linear-*`, `mask-radial-*`,
/// `mask-conic-*`, `mask-t-from-*`, etc.) with independent per-layer stop colors and positions.
///
/// Layer modifiers (`mode`, `mask_type`, `composite`, `composite_list`, `size`, `position`,
/// `repeat`, `origin`, `clip`) live orthogonally in [`MaskModifiers`] so image source resets
/// never break associativity.
#[derive(Debug, Clone, PartialEq)]
pub struct MaskGradientSlots<S: Storage> {
    /// Explicit angle for `mask-linear` / `mask-linear-<deg>`.
    pub linear_angle: Option<f32>,
    /// Independent from/to stops for `mask-linear-{from,to}-*`.
    pub linear_stops: Option<MaskEdgeStopSpec<S>>,
    /// Explicit activation for bare `mask-radial` / `mask-radial-[...]`.
    pub radial_explicit: bool,
    pub radial_shape: Option<RadialShape>,
    pub radial_extent: Option<RadialExtent>,
    pub radial_at: Option<(LengthExpr<S>, LengthExpr<S>)>,
    /// Independent from/to stops for `mask-radial-{from,to}-*`.
    pub radial_stops: Option<MaskEdgeStopSpec<S>>,
    /// Explicit starting angle for `mask-conic` / `mask-conic-<deg>`.
    pub conic_angle: Option<f32>,
    /// Independent from/to stops for `mask-conic-{from,to}-*`.
    pub conic_stops: Option<MaskEdgeStopSpec<S>>,
    /// Per-edge masks `[top, right, bottom, left]` for Tailwind v4.1 `mask-{t,r,b,l,x,y}-*`.
    pub edge_stops: [Option<MaskEdgeStopSpec<S>>; 4],
}

impl Copy for MaskGradientSlots<StaticStorage> {}

impl<S: Storage> MaskGradientSlots<S> {
    pub const fn empty() -> Self {
        Self {
            linear_angle: None,
            linear_stops: None,
            radial_explicit: false,
            radial_shape: None,
            radial_extent: None,
            radial_at: None,
            radial_stops: None,
            conic_angle: None,
            conic_stops: None,
            edge_stops: [None, None, None, None],
        }
    }

    pub fn is_empty(&self) -> bool {
        self.linear_angle.is_none()
            && self.linear_stops.is_none()
            && !self.radial_explicit
            && self.radial_shape.is_none()
            && self.radial_extent.is_none()
            && self.radial_at.is_none()
            && self.radial_stops.is_none()
            && self.conic_angle.is_none()
            && self.conic_stops.is_none()
            && self.edge_stops.iter().all(Option::is_none)
    }

    pub fn to_owned_slots(&self) -> MaskGradientSlots<OwnedStorage> {
        MaskGradientSlots {
            linear_angle: self.linear_angle,
            linear_stops: self.linear_stops.as_ref().map(MaskEdgeStopSpec::to_owned_spec),
            radial_explicit: self.radial_explicit,
            radial_shape: self.radial_shape,
            radial_extent: self.radial_extent,
            radial_at: self
                .radial_at
                .as_ref()
                .map(|(x, y)| (x.to_owned_expr(), y.to_owned_expr())),
            radial_stops: self.radial_stops.as_ref().map(MaskEdgeStopSpec::to_owned_spec),
            conic_angle: self.conic_angle,
            conic_stops: self.conic_stops.as_ref().map(MaskEdgeStopSpec::to_owned_spec),
            edge_stops: [
                self.edge_stops[0].as_ref().map(MaskEdgeStopSpec::to_owned_spec),
                self.edge_stops[1].as_ref().map(MaskEdgeStopSpec::to_owned_spec),
                self.edge_stops[2].as_ref().map(MaskEdgeStopSpec::to_owned_spec),
                self.edge_stops[3].as_ref().map(MaskEdgeStopSpec::to_owned_spec),
            ],
        }
    }
}

impl MaskGradientSlots<OwnedStorage> {
    pub fn overlay(&self, other: &Self) -> Self {
        let merge_stop = |a: &Option<MaskEdgeStopSpec<OwnedStorage>>,
                          b: &Option<MaskEdgeStopSpec<OwnedStorage>>| match (a, b) {
            (Some(x), Some(y)) => Some(x.overlay(y)),
            (None, Some(y)) => Some(y.clone()),
            (Some(x), None) => Some(x.clone()),
            (None, None) => None,
        };
        Self {
            linear_angle: other.linear_angle.or(self.linear_angle),
            linear_stops: merge_stop(&self.linear_stops, &other.linear_stops),
            radial_explicit: other.radial_explicit || self.radial_explicit,
            radial_shape: other.radial_shape.or(self.radial_shape),
            radial_extent: other.radial_extent.or(self.radial_extent),
            radial_at: other.radial_at.clone().or_else(|| self.radial_at.clone()),
            radial_stops: merge_stop(&self.radial_stops, &other.radial_stops),
            conic_angle: other.conic_angle.or(self.conic_angle),
            conic_stops: merge_stop(&self.conic_stops, &other.conic_stops),
            edge_stops: [
                merge_stop(&self.edge_stops[0], &other.edge_stops[0]),
                merge_stop(&self.edge_stops[1], &other.edge_stops[1]),
                merge_stop(&self.edge_stops[2], &other.edge_stops[2]),
                merge_stop(&self.edge_stops[3], &other.edge_stops[3]),
            ],
        }
    }
}

/// Orthogonal mask layer modifiers (`mode`, `mask_type`, `composite`, `size`, `position`,
/// `repeat`, `origin`, `clip`, and per-layer comma-separated lists).
#[derive(Debug, Clone, PartialEq)]
pub struct MaskModifiers<S: Storage> {
    pub mode: Option<MaskMode>,
    pub mode_list: Option<S::Slice<MaskMode>>,
    pub mask_type: Option<crate::MaskType>,
    pub composite: Option<MaskComposite>,
    /// Multi-layer per-layer `mask-composite` list (e.g. `[mask-composite:add,exclude]`),
    /// cyclically applied across layers per CSS Masking Level 1 7.13.
    pub composite_list: Option<S::Slice<MaskComposite>>,
    pub size: Option<BgSize>,
    pub size_list: Option<S::Slice<BgSize>>,
    pub position: Option<BgPosExpr<S>>,
    pub position_list: Option<S::Slice<BgPosExpr<S>>>,
    pub repeat: Option<MaskRepeat>,
    pub repeat_list: Option<S::Slice<MaskRepeat>>,
    pub origin: Option<MaskOrigin>,
    pub origin_list: Option<S::Slice<MaskOrigin>>,
    pub clip: Option<MaskClip>,
    pub clip_list: Option<S::Slice<MaskClip>>,
}

impl Copy for MaskModifiers<StaticStorage> {}

impl<S: Storage> MaskModifiers<S> {
    pub const fn empty() -> Self {
        Self {
            mode: None,
            mode_list: None,
            mask_type: None,
            composite: None,
            composite_list: None,
            size: None,
            size_list: None,
            position: None,
            position_list: None,
            repeat: None,
            repeat_list: None,
            origin: None,
            origin_list: None,
            clip: None,
            clip_list: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.mode.is_none()
            && self.mode_list.is_none()
            && self.mask_type.is_none()
            && self.composite.is_none()
            && self.composite_list.is_none()
            && self.size.is_none()
            && self.size_list.is_none()
            && self.position.is_none()
            && self.position_list.is_none()
            && self.repeat.is_none()
            && self.repeat_list.is_none()
            && self.origin.is_none()
            && self.origin_list.is_none()
            && self.clip.is_none()
            && self.clip_list.is_none()
    }

    pub fn to_owned_mods(&self) -> MaskModifiers<OwnedStorage> {
        MaskModifiers {
            mode: self.mode,
            mode_list: self.mode_list.as_ref().map(|sl| Arc::from(sl.as_ref())),
            mask_type: self.mask_type,
            composite: self.composite,
            composite_list: self
                .composite_list
                .as_ref()
                .map(|sl| Arc::from(sl.as_ref())),
            size: self.size,
            size_list: self.size_list.as_ref().map(|sl| Arc::from(sl.as_ref())),
            position: self
                .position
                .as_ref()
                .map(|(x, y)| (x.to_owned_expr(), y.to_owned_expr())),
            position_list: self.position_list.as_ref().map(|sl| {
                Arc::from(
                    sl.as_ref()
                        .iter()
                        .map(|(x, y)| (x.to_owned_expr(), y.to_owned_expr()))
                        .collect::<Vec<_>>(),
                )
            }),
            repeat: self.repeat,
            repeat_list: self.repeat_list.as_ref().map(|sl| Arc::from(sl.as_ref())),
            origin: self.origin,
            origin_list: self.origin_list.as_ref().map(|sl| Arc::from(sl.as_ref())),
            clip: self.clip,
            clip_list: self.clip_list.as_ref().map(|sl| Arc::from(sl.as_ref())),
        }
    }
}

impl MaskModifiers<OwnedStorage> {
    pub fn overlay(&self, other: &Self) -> Self {
        let (mode, mode_list) = if other.mode_list.is_some() {
            (
                other.mode_list.as_ref().and_then(|v| v.first().copied()),
                other.mode_list.clone(),
            )
        } else if other.mode.is_some() {
            (other.mode, None)
        } else {
            (self.mode, self.mode_list.clone())
        };
        let (composite, composite_list) = if other.composite_list.is_some() {
            (None, other.composite_list.clone())
        } else if other.composite.is_some() {
            (other.composite, None)
        } else {
            (self.composite, self.composite_list.clone())
        };
        let (size, size_list) = if other.size_list.is_some() {
            (
                other.size_list.as_ref().and_then(|v| v.first().copied()),
                other.size_list.clone(),
            )
        } else if other.size.is_some() {
            (other.size, None)
        } else {
            (self.size, self.size_list.clone())
        };
        let (position, position_list) = if other.position_list.is_some() {
            (
                other
                    .position_list
                    .as_ref()
                    .and_then(|v| v.first().cloned()),
                other.position_list.clone(),
            )
        } else if other.position.is_some() {
            (other.position.clone(), None)
        } else {
            (self.position.clone(), self.position_list.clone())
        };
        let (repeat, repeat_list) = if other.repeat_list.is_some() {
            (
                other.repeat_list.as_ref().and_then(|v| v.first().copied()),
                other.repeat_list.clone(),
            )
        } else if other.repeat.is_some() {
            (other.repeat, None)
        } else {
            (self.repeat, self.repeat_list.clone())
        };
        let (origin, origin_list) = if other.origin_list.is_some() {
            (
                other.origin_list.as_ref().and_then(|v| v.first().copied()),
                other.origin_list.clone(),
            )
        } else if other.origin.is_some() {
            (other.origin, None)
        } else {
            (self.origin, self.origin_list.clone())
        };
        let (clip, clip_list) = if other.clip_list.is_some() {
            (
                other.clip_list.as_ref().and_then(|v| v.first().copied()),
                other.clip_list.clone(),
            )
        } else if other.clip.is_some() {
            (other.clip, None)
        } else {
            (self.clip, self.clip_list.clone())
        };
        Self {
            mode,
            mode_list,
            mask_type: other.mask_type.or(self.mask_type),
            composite,
            composite_list,
            size,
            size_list,
            position,
            position_list,
            repeat,
            repeat_list,
            origin,
            origin_list,
            clip,
            clip_list,
        }
    }
}

/// Authored mask-image source component (Reset-Barrier Monoid with `Unset` identity).
#[derive(Debug, Clone, PartialEq)]
pub enum MaskImageSource<S: Storage> {
    Unset,
    None,
    Explicit(S::Slice<MaskLayerSpec<S>>),
    Slots {
        slots: S::Ref<MaskGradientSlots<S>>,
        resets_prior: bool,
    },
}

impl Copy for MaskImageSource<StaticStorage> {}

impl<S: Storage> MaskImageSource<S> {
    pub fn to_owned_source(&self) -> MaskImageSource<OwnedStorage> {
        match self {
            Self::Unset => MaskImageSource::Unset,
            Self::None => MaskImageSource::None,
            Self::Explicit(layers) => {
                let owned: Vec<MaskLayerSpec<OwnedStorage>> =
                    layers.as_ref().iter().map(MaskLayerSpec::to_owned_spec).collect();
                MaskImageSource::Explicit(Arc::from(owned))
            }
            Self::Slots {
                slots,
                resets_prior,
            } => MaskImageSource::Slots {
                slots: Arc::new(slots.to_owned_slots()),
                resets_prior: *resets_prior,
            },
        }
    }
}

/// Authored mask-image declaration: product monoid of `(source, modifiers)`.
#[derive(Debug, Clone, PartialEq)]
pub struct MaskImageDecl<S: Storage> {
    pub source: MaskImageSource<S>,
    pub modifiers: Option<S::Ref<MaskModifiers<S>>>,
}

impl Copy for MaskImageDecl<StaticStorage> {}

impl<S: Storage> MaskImageDecl<S> {
    pub fn to_owned_decl(&self) -> MaskImageDecl<OwnedStorage> {
        MaskImageDecl {
            source: self.source.to_owned_source(),
            modifiers: self.modifiers.as_ref().map(|m| Arc::new(m.to_owned_mods())),
        }
    }
}

impl MaskImageDecl<OwnedStorage> {
    #[inline]
    pub fn none() -> Self {
        Self {
            source: MaskImageSource::None,
            modifiers: None,
        }
    }

    #[inline]
    pub fn explicit(layers: Arc<[MaskLayerSpec<OwnedStorage>]>) -> Self {
        Self {
            source: MaskImageSource::Explicit(layers),
            modifiers: None,
        }
    }

    #[inline]
    pub fn slots(slots: MaskGradientSlots<OwnedStorage>, resets_prior: bool) -> Self {
        Self {
            source: MaskImageSource::Slots {
                slots: Arc::new(slots),
                resets_prior,
            },
            modifiers: None,
        }
    }

    #[inline]
    pub fn modifiers(mods: MaskModifiers<OwnedStorage>) -> Self {
        Self {
            source: MaskImageSource::Unset,
            modifiers: Some(Arc::new(mods)),
        }
    }
}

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
    /// Token-resolved authored gradient spec for exact tile-size resolution
    /// (preserves pixel stops, double-position stops, midpoint hints, corner
    /// directions, and radial shape/extent across arbitrary `(tile_w, tile_h)`).
    pub tile_spec: Option<Arc<GradientSpec<OwnedStorage>>>,
}

impl ConcreteGradient {
    /// Resolves this gradient against a concrete pixel tile size `(tw, th)`.
    /// Uses exact CSS Images Level 4 geometry and stop fixup whenever `tile_spec` is present;
    /// otherwise scales the unit-space preview geometry directly.
    pub fn resolve_for_tile(&self, tw: f32, th: f32) -> ConcreteGradient {
        if let Some(ref spec) = self.tile_spec {
            return resolve_gradient_to_concrete(spec, tw, th, IssColor::TRANSPARENT);
        }
        let mut out = self.clone();
        out.kind = match self.kind {
            ResolvedGradientKind::Linear { p0, p1 } => {
                let vx = p1[0] - p0[0];
                let vy = p1[1] - p0[1];
                let vlen = (vx * vx + vy * vy).sqrt().max(1e-6);
                let dx = vx / vlen;
                let dy = vy / vlen;
                let half_len = 0.5 * (dx.abs() * tw + dy.abs() * th);
                let cx = 0.5 * tw;
                let cy = 0.5 * th;
                ResolvedGradientKind::Linear {
                    p0: [cx - dx * half_len, cy - dy * half_len],
                    p1: [cx + dx * half_len, cy + dy * half_len],
                }
            }
            ResolvedGradientKind::Radial { center, rx, ry } => ResolvedGradientKind::Radial {
                center: [center[0] * tw, center[1] * th],
                rx: rx * tw,
                ry: ry * th,
            },
            ResolvedGradientKind::Conic {
                center,
                from_angle_rad,
            } => ResolvedGradientKind::Conic {
                center: [center[0] * tw, center[1] * th],
                from_angle_rad,
            },
        };
        out
    }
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

// ============================================================================
// Shared CSS PaintImage Parser & ConcreteGradient Resolver
// ============================================================================

/// Pure-Rust RFC 4648 base64 decoder ignoring ASCII whitespace.
pub fn decode_base64_bytes(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for &b in input.as_bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Some(out)
}

fn decode_percent_utf8(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16)?;
            let lo = (bytes[i + 2] as char).to_digit(16)?;
            out.push(((hi << 4) | lo) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn split_top_level_commas(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut start = 0usize;
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'\'' | b'"' => quote = Some(b),
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                out.push(raw[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    let tail = raw[start..].trim();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}

fn split_top_level_ws(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut start: Option<usize> = None;
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'\'' | b'"' => {
                if start.is_none() {
                    start = Some(i);
                }
                quote = Some(b);
            }
            b'(' => {
                if start.is_none() {
                    start = Some(i);
                }
                depth += 1;
            }
            b')' => depth = depth.saturating_sub(1),
            b' ' | b'\t' | b'\n' | b'\r' if depth == 0 => {
                if let Some(st) = start.take() {
                    out.push(&raw[st..i]);
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(i);
                }
            }
        }
        i += 1;
    }
    if let Some(st) = start {
        out.push(&raw[st..]);
    }
    out
}

fn parse_angle_deg(tok: &str) -> Option<f32> {
    let t = tok.trim();
    if t == "0" {
        return Some(0.0);
    }
    let deg = if let Some(s) = t.strip_suffix("deg") {
        s.trim().parse::<f32>().ok()?
    } else if let Some(s) = t.strip_suffix("turn") {
        s.trim().parse::<f32>().ok()? * 360.0
    } else if let Some(s) = t.strip_suffix("rad") {
        s.trim().parse::<f32>().ok()?.to_degrees()
    } else {
        t.strip_suffix("grad")?.trim().parse::<f32>().ok()? * 0.9
    };
    deg.is_finite().then_some(deg)
}

fn parse_stop_length(tok: &str, is_conic: bool) -> Option<LengthExpr<OwnedStorage>> {
    let t = tok.trim();
    if is_conic
        && let Some(deg) = parse_angle_deg(t) {
            return Some(LengthExpr::Percent(deg / 3.6));
        }
    if t == "0" {
        return Some(LengthExpr::Px(0.0));
    }
    if let Some(s) = t.strip_suffix('%') {
        let v: f32 = s.trim().parse().ok()?;
        return v.is_finite().then_some(LengthExpr::Percent(v));
    }
    if let Some(s) = t.strip_suffix("px") {
        let v: f32 = s.trim().parse().ok()?;
        return v.is_finite().then_some(LengthExpr::Px(v));
    }
    if let Some(s) = t.strip_suffix("rem") {
        let v: f32 = s.trim().parse().ok()?;
        return v.is_finite().then_some(LengthExpr::Rem(v));
    }
    if let Some(s) = t.strip_suffix("em") {
        let v: f32 = s.trim().parse().ok()?;
        return v.is_finite().then_some(LengthExpr::Em(v));
    }
    None
}

fn parse_css_named_color(tok: &str) -> Option<IssColor> {
    match tok.to_ascii_lowercase().as_str() {
        "transparent" => Some(IssColor::TRANSPARENT),
        "black" => Some(IssColor::BLACK),
        "white" => Some(IssColor::WHITE),
        "red" => Some(IssColor::rgba(255, 0, 0, 255)),
        "lime" => Some(IssColor::rgba(0, 255, 0, 255)),
        "green" => Some(IssColor::rgba(0, 128, 0, 255)),
        "blue" => Some(IssColor::rgba(0, 0, 255, 255)),
        "yellow" => Some(IssColor::rgba(255, 255, 0, 255)),
        "cyan" | "aqua" => Some(IssColor::rgba(0, 255, 255, 255)),
        "magenta" | "fuchsia" => Some(IssColor::rgba(255, 0, 255, 255)),
        "silver" => Some(IssColor::rgba(192, 192, 192, 255)),
        "gray" | "grey" => Some(IssColor::rgba(128, 128, 128, 255)),
        "maroon" => Some(IssColor::rgba(128, 0, 0, 255)),
        "olive" => Some(IssColor::rgba(128, 128, 0, 255)),
        "purple" => Some(IssColor::rgba(128, 0, 128, 255)),
        "teal" => Some(IssColor::rgba(0, 128, 128, 255)),
        "navy" => Some(IssColor::rgba(0, 0, 128, 255)),
        "orange" => Some(IssColor::rgba(255, 165, 0, 255)),
        "pink" => Some(IssColor::rgba(255, 192, 203, 255)),
        "indigo" => Some(IssColor::rgba(75, 0, 130, 255)),
        "violet" => Some(IssColor::rgba(238, 130, 238, 255)),
        "gold" => Some(IssColor::rgba(255, 215, 0, 255)),
        "coral" => Some(IssColor::rgba(255, 127, 80, 255)),
        "crimson" => Some(IssColor::rgba(220, 20, 60, 255)),
        "tomato" => Some(IssColor::rgba(255, 99, 71, 255)),
        "salmon" => Some(IssColor::rgba(250, 128, 114, 255)),
        _ => None,
    }
}

fn parse_stop_color_expr(tok: &str) -> Option<ColorExpr<OwnedStorage>> {
    let t = tok.trim();
    if t.eq_ignore_ascii_case("currentcolor") {
        return Some(ColorExpr::CurrentColor { alpha: None });
    }
    if let Some(c) = parse_css_named_color(t) {
        return Some(ColorExpr::Solid(c));
    }
    if let Some(c) = parse_arbitrary_color(t) {
        return Some(ColorExpr::Solid(c));
    }
    if let Some(c) = parse_color_token(t) {
        return Some(ColorExpr::Solid(c));
    }
    None
}

fn parse_interp_clause(tokens: &[&str], idx: &mut usize) -> Option<GradientInterp> {
    if *idx + 1 >= tokens.len() || !tokens[*idx].eq_ignore_ascii_case("in") {
        return None;
    }
    let space = tokens[*idx + 1].to_ascii_lowercase();
    let mut consumed = 2usize;
    let hue_mode = if *idx + 3 < tokens.len() && tokens[*idx + 3].eq_ignore_ascii_case("hue") {
        let mode = tokens[*idx + 2].to_ascii_lowercase();
        consumed = 4;
        Some(mode)
    } else {
        None
    };
    let interp = match (space.as_str(), hue_mode.as_deref()) {
        ("srgb" | "srgb-linear", _) => GradientInterp::Srgb,
        ("oklab" | "lab", _) => GradientInterp::Oklab,
        ("oklch" | "lch", None | Some("shorter")) => GradientInterp::OklchShorter,
        ("oklch" | "lch", Some("longer")) => GradientInterp::OklchLonger,
        ("oklch" | "lch", Some("increasing")) => GradientInterp::OklchIncreasing,
        ("oklch" | "lch", Some("decreasing")) => GradientInterp::OklchDecreasing,
        ("hsl" | "hwb", None | Some("shorter")) => GradientInterp::HslShorter,
        ("hsl" | "hwb", Some("longer")) => GradientInterp::HslLonger,
        ("hsl" | "hwb", Some("increasing")) => GradientInterp::HslIncreasing,
        ("hsl" | "hwb", Some("decreasing")) => GradientInterp::HslDecreasing,
        _ => return None,
    };
    *idx += consumed;
    Some(interp)
}

fn parse_position_axis(tok: &str, is_y: bool) -> Option<LengthExpr<OwnedStorage>> {
    match tok.to_ascii_lowercase().as_str() {
        "center" => Some(LengthExpr::Percent(50.0)),
        "left" if !is_y => Some(LengthExpr::Percent(0.0)),
        "right" if !is_y => Some(LengthExpr::Percent(100.0)),
        "top" if is_y => Some(LengthExpr::Percent(0.0)),
        "bottom" if is_y => Some(LengthExpr::Percent(100.0)),
        _ => parse_stop_length(tok, false),
    }
}

fn parse_at_position(tokens: &[&str]) -> Option<(LengthExpr<OwnedStorage>, LengthExpr<OwnedStorage>)> {
    if tokens.is_empty() {
        return None;
    }
    if tokens.len() == 1 {
        let t = tokens[0].to_ascii_lowercase();
        return match t.as_str() {
            "left" => Some((LengthExpr::Percent(0.0), LengthExpr::Percent(50.0))),
            "right" => Some((LengthExpr::Percent(100.0), LengthExpr::Percent(50.0))),
            "top" => Some((LengthExpr::Percent(50.0), LengthExpr::Percent(0.0))),
            "bottom" => Some((LengthExpr::Percent(50.0), LengthExpr::Percent(100.0))),
            "center" => Some((LengthExpr::Percent(50.0), LengthExpr::Percent(50.0))),
            _ => parse_stop_length(tokens[0], false)
                .map(|x| (x, LengthExpr::Percent(50.0))),
        };
    }
    // Two tokens: handle swapped `top left` / `bottom right` keywords cleanly.
    let t0 = tokens[0].to_ascii_lowercase();
    let t1 = tokens[1].to_ascii_lowercase();
    if matches!(t0.as_str(), "top" | "bottom") || matches!(t1.as_str(), "left" | "right") {
        let y = parse_position_axis(tokens[0], true)?;
        let x = parse_position_axis(tokens[1], false)?;
        Some((x, y))
    } else {
        let x = parse_position_axis(tokens[0], false)?;
        let y = parse_position_axis(tokens[1], true)?;
        Some((x, y))
    }
}

fn parse_stops_and_hints(
    args: &[&str],
    is_conic: bool,
) -> Option<Vec<GradientStopSpec<OwnedStorage>>> {
    let mut stops: Vec<GradientStopSpec<OwnedStorage>> = Vec::with_capacity(args.len());
    for &arg in args {
        let parts = split_top_level_ws(arg);
        if parts.is_empty() {
            return None;
        }
        // Pure transition midpoint hint between two color stops: e.g. `25%` or `40px`.
        if parts.len() == 1
            && let Some(hint_len) = parse_stop_length(parts[0], is_conic) {
                if let Some(prev) = stops.last_mut()
                    && prev.hint.is_none() {
                        prev.hint = Some(hint_len);
                        continue;
                    }
                return None;
            }
        let color = parse_stop_color_expr(parts[0])?;
        let position = if parts.len() >= 2 {
            Some(parse_stop_length(parts[1], is_conic)?)
        } else {
            None
        };
        let position_end = if parts.len() >= 3 {
            Some(parse_stop_length(parts[2], is_conic)?)
        } else {
            None
        };
        if parts.len() > 3 {
            return None;
        }
        stops.push(GradientStopSpec {
            color,
            position,
            position_end,
            hint: None,
        });
    }
    if stops.len() < 2 {
        // CSS Images 4 allows 1-stop gradient only if double-position expands it, otherwise invalid.
        if stops.len() == 1 && stops[0].position_end.is_some() {
            return Some(stops);
        }
        return None;
    }
    Some(stops)
}

fn parse_linear_header(
    arg: &str,
) -> Option<(LinearDirection, GradientInterp)> {
    let tokens = split_top_level_ws(arg);
    if tokens.is_empty() {
        return None;
    }
    let mut dir: Option<LinearDirection> = None;
    let mut interp: Option<GradientInterp> = None;
    let mut i = 0usize;
    while i < tokens.len() {
        if let Some(ic) = parse_interp_clause(&tokens, &mut i) {
            interp = Some(ic);
            continue;
        }
        if tokens[i].eq_ignore_ascii_case("to") {
            let side_a: Option<&str>;
            let mut side_b: Option<&str> = None;
            if i + 1 < tokens.len() {
                let s1 = tokens[i + 1];
                if matches!(
                    s1.to_ascii_lowercase().as_str(),
                    "top" | "bottom" | "left" | "right"
                ) {
                    side_a = Some(s1);
                    i += 2;
                    if i < tokens.len()
                        && matches!(
                            tokens[i].to_ascii_lowercase().as_str(),
                            "top" | "bottom" | "left" | "right"
                        )
                    {
                        side_b = Some(tokens[i]);
                        i += 1;
                    }
                } else {
                    return None;
                }
            } else {
                return None;
            }
            let gd = match (
                side_a.map(str::to_ascii_lowercase).as_deref(),
                side_b.map(str::to_ascii_lowercase).as_deref(),
            ) {
                (Some("top"), None) => GradientDirection::ToT,
                (Some("bottom"), None) => GradientDirection::ToB,
                (Some("left"), None) => GradientDirection::ToL,
                (Some("right"), None) => GradientDirection::ToR,
                (Some("top"), Some("right")) | (Some("right"), Some("top")) => {
                    GradientDirection::ToTr
                }
                (Some("bottom"), Some("right")) | (Some("right"), Some("bottom")) => {
                    GradientDirection::ToBr
                }
                (Some("bottom"), Some("left")) | (Some("left"), Some("bottom")) => {
                    GradientDirection::ToBl
                }
                (Some("top"), Some("left")) | (Some("left"), Some("top")) => {
                    GradientDirection::ToTl
                }
                _ => return None,
            };
            dir = Some(LinearDirection::SideOrCorner(gd));
            continue;
        }
        if let Some(deg) = parse_angle_deg(tokens[i]) {
            dir = Some(LinearDirection::AngleDeg(deg));
            i += 1;
            continue;
        }
        return None;
    }
    if dir.is_none() && interp.is_none() {
        return None;
    }
    Some((
        dir.unwrap_or(LinearDirection::SideOrCorner(GradientDirection::ToB)),
        interp.unwrap_or(GradientInterp::Srgb),
    ))
}

type RadialHeaderParsed = (
    RadialShape,
    RadialSizeSpec<OwnedStorage>,
    (LengthExpr<OwnedStorage>, LengthExpr<OwnedStorage>),
    GradientInterp,
);

fn parse_radial_header(arg: &str) -> Option<RadialHeaderParsed> {
    let tokens = split_top_level_ws(arg);
    if tokens.is_empty() {
        return None;
    }
    // Reject if the first token is a valid stop color (it's a color stop, not a prelude).
    if parse_stop_color_expr(tokens[0]).is_some() {
        return None;
    }
    let mut shape: Option<RadialShape> = None;
    let mut extent: Option<RadialExtent> = None;
    let mut explicit_lens: Vec<LengthExpr<OwnedStorage>> = Vec::new();
    let mut center: Option<(LengthExpr<OwnedStorage>, LengthExpr<OwnedStorage>)> = None;
    let mut interp: Option<GradientInterp> = None;
    let mut matched_any = false;

    let mut i = 0usize;
    while i < tokens.len() {
        if let Some(ic) = parse_interp_clause(&tokens, &mut i) {
            interp = Some(ic);
            matched_any = true;
            continue;
        }
        if tokens[i].eq_ignore_ascii_case("at") {
            let mut pos_toks = Vec::new();
            i += 1;
            while i < tokens.len() && !tokens[i].eq_ignore_ascii_case("in") {
                pos_toks.push(tokens[i]);
                i += 1;
            }
            center = Some(parse_at_position(&pos_toks)?);
            matched_any = true;
            continue;
        }
        match tokens[i].to_ascii_lowercase().as_str() {
            "circle" => {
                shape = Some(RadialShape::Circle);
                matched_any = true;
                i += 1;
            }
            "ellipse" => {
                shape = Some(RadialShape::Ellipse);
                matched_any = true;
                i += 1;
            }
            "closest-side" => {
                extent = Some(RadialExtent::ClosestSide);
                matched_any = true;
                i += 1;
            }
            "farthest-side" => {
                extent = Some(RadialExtent::FarthestSide);
                matched_any = true;
                i += 1;
            }
            "closest-corner" => {
                extent = Some(RadialExtent::ClosestCorner);
                matched_any = true;
                i += 1;
            }
            "farthest-corner" => {
                extent = Some(RadialExtent::FarthestCorner);
                matched_any = true;
                i += 1;
            }
            _ => {
                let len = parse_stop_length(tokens[i], false)?;
                explicit_lens.push(len);
                matched_any = true;
                i += 1;
            }
        }
    }
    if !matched_any {
        return None;
    }
    let (final_shape, size) = match explicit_lens.len() {
        0 => (
            shape.unwrap_or(RadialShape::Ellipse),
            RadialSizeSpec::Extent(extent.unwrap_or(RadialExtent::FarthestCorner)),
        ),
        1 => (
            shape.unwrap_or(RadialShape::Circle),
            RadialSizeSpec::ExplicitCircle(explicit_lens.remove(0)),
        ),
        2 => {
            let ly = explicit_lens.remove(1);
            let lx = explicit_lens.remove(0);
            (
                shape.unwrap_or(RadialShape::Ellipse),
                RadialSizeSpec::ExplicitEllipse(lx, ly),
            )
        }
        _ => return None,
    };
    Some((
        final_shape,
        size,
        center.unwrap_or((LengthExpr::Percent(50.0), LengthExpr::Percent(50.0))),
        interp.unwrap_or(GradientInterp::Srgb),
    ))
}

type ConicHeaderParsed = (
    f32,
    (LengthExpr<OwnedStorage>, LengthExpr<OwnedStorage>),
    GradientInterp,
);

fn parse_conic_header(arg: &str) -> Option<ConicHeaderParsed> {
    let tokens = split_top_level_ws(arg);
    if tokens.is_empty() {
        return None;
    }
    if parse_stop_color_expr(tokens[0]).is_some() {
        return None;
    }
    let mut from_deg = 0.0f32;
    let mut center = (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0));
    let mut interp = GradientInterp::Srgb;
    let mut matched_any = false;
    let mut i = 0usize;
    while i < tokens.len() {
        if let Some(ic) = parse_interp_clause(&tokens, &mut i) {
            interp = ic;
            matched_any = true;
            continue;
        }
        if tokens[i].eq_ignore_ascii_case("from") && i + 1 < tokens.len() {
            from_deg = parse_angle_deg(tokens[i + 1])?;
            matched_any = true;
            i += 2;
            continue;
        }
        if tokens[i].eq_ignore_ascii_case("at") {
            let mut pos_toks = Vec::new();
            i += 1;
            while i < tokens.len() && !tokens[i].eq_ignore_ascii_case("in") {
                pos_toks.push(tokens[i]);
                i += 1;
            }
            center = parse_at_position(&pos_toks)?;
            matched_any = true;
            continue;
        }
        return None;
    }
    matched_any.then_some((from_deg, center, interp))
}

fn parse_url_image_source(raw: &str) -> Option<ImageSource<OwnedStorage>> {
    let trimmed = raw.trim();
    let inner = trimmed
        .strip_prefix("url(")
        .or_else(|| trimmed.strip_prefix("URL("))?
        .strip_suffix(')')?
        .trim();
    let unquoted = if (inner.starts_with('\'') && inner.ends_with('\'') && inner.len() >= 2)
        || (inner.starts_with('"') && inner.ends_with('"') && inner.len() >= 2)
    {
        &inner[1..inner.len() - 1]
    } else {
        inner
    };
    let clean = unquoted.trim();
    if clean.is_empty() {
        return None;
    }
    let lower = clean.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("ftp://")
        || lower.starts_with("//")
    {
        return None;
    }
    if let Some(rest) = clean
        .strip_prefix("data:")
        .or_else(|| clean.strip_prefix("DATA:"))
    {
        let (meta, payload) = rest.split_once(',')?;
        let meta_lower = meta.to_ascii_lowercase();
        let is_base64 = meta_lower.contains(";base64");
        if meta_lower.starts_with("image/svg+xml") {
            let svg_str = if is_base64 {
                let bytes = decode_base64_bytes(payload)?;
                String::from_utf8(bytes).ok()?
            } else {
                decode_percent_utf8(payload)?
            };
            return Some(ImageSource::InlineSvg {
                data: Arc::from(svg_str),
            });
        }
        if !is_base64 {
            return None;
        }
        let format = if meta_lower.starts_with("image/png") {
            ImageFormat::Png
        } else if meta_lower.starts_with("image/jpeg") || meta_lower.starts_with("image/jpg") {
            ImageFormat::Jpeg
        } else if meta_lower.starts_with("image/webp") {
            ImageFormat::Webp
        } else {
            return None;
        };
        let bytes = decode_base64_bytes(payload)?;
        return Some(ImageSource::InlineBytes {
            bytes: Arc::from(bytes),
            format,
        });
    }
    let path = clean.strip_prefix("file://").unwrap_or(clean);
    let path_lower = path.to_ascii_lowercase();
    let format = if path_lower.ends_with(".svg") {
        ImageFormat::Svg
    } else if path_lower.ends_with(".jpg") || path_lower.ends_with(".jpeg") {
        ImageFormat::Jpeg
    } else if path_lower.ends_with(".webp") {
        ImageFormat::Webp
    } else {
        ImageFormat::Png
    };
    Some(ImageSource::LocalFile {
        path: Arc::from(path),
        format,
    })
}

fn parse_single_paint_image(raw: &str) -> Option<PaintImageSpec<OwnedStorage>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("url(") {
        return parse_url_image_source(trimmed).map(PaintImageSpec::Image);
    }

    let (fn_name, inner) = {
        let open = trimmed.find('(')?;
        if !trimmed.ends_with(')') {
            return None;
        }
        (
            trimmed[..open].trim().to_ascii_lowercase(),
            &trimmed[open + 1..trimmed.len() - 1],
        )
    };
    let args = split_top_level_commas(inner);
    if args.is_empty() {
        return None;
    }

    match fn_name.as_str() {
        "linear-gradient" | "repeating-linear-gradient" => {
            let repeating = fn_name.starts_with("repeating-");
            let (direction, interp, stop_args) = if let Some((d, ic)) = parse_linear_header(args[0])
            {
                (d, ic, &args[1..])
            } else {
                (
                    LinearDirection::SideOrCorner(GradientDirection::ToB),
                    GradientInterp::Srgb,
                    &args[..],
                )
            };
            let stops = parse_stops_and_hints(stop_args, false)?;
            Some(PaintImageSpec::Gradient(GradientSpec {
                kind: GradientKind::Linear { direction },
                repeating,
                interp,
                stops: Arc::from(stops),
            }))
        }
        "radial-gradient" | "repeating-radial-gradient" => {
            let repeating = fn_name.starts_with("repeating-");
            let (shape, size, center, interp, stop_args) =
                if let Some((sh, sz, ct, ic)) = parse_radial_header(args[0]) {
                    (sh, sz, ct, ic, &args[1..])
                } else {
                    (
                        RadialShape::Ellipse,
                        RadialSizeSpec::Extent(RadialExtent::FarthestCorner),
                        (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)),
                        GradientInterp::Srgb,
                        &args[..],
                    )
                };
            let stops = parse_stops_and_hints(stop_args, false)?;
            Some(PaintImageSpec::Gradient(GradientSpec {
                kind: GradientKind::Radial {
                    shape,
                    size,
                    center,
                },
                repeating,
                interp,
                stops: Arc::from(stops),
            }))
        }
        "conic-gradient" | "repeating-conic-gradient" => {
            let repeating = fn_name.starts_with("repeating-");
            let (from_angle_deg, center, interp, stop_args) =
                if let Some((deg, ct, ic)) = parse_conic_header(args[0]) {
                    (deg, ct, ic, &args[1..])
                } else {
                    (
                        0.0,
                        (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)),
                        GradientInterp::Srgb,
                        &args[..],
                    )
                };
            let stops = parse_stops_and_hints(stop_args, true)?;
            Some(PaintImageSpec::Gradient(GradientSpec {
                kind: GradientKind::Conic {
                    from_angle_deg,
                    center,
                },
                repeating,
                interp,
                stops: Arc::from(stops),
            }))
        }
        _ => None,
    }
}

/// Parses a CSS comma-separated `background-image` or `mask-image` layer list into typed
/// [`PaintImageSpec`] layers (index 0 = topmost per CSS Backgrounds L3 / Masking L1).
///
/// Supports arbitrary multi-layer stacks (`radial-gradient(...), linear-gradient(...)`),
/// repeating gradients (`repeating-linear-gradient`, `repeating-radial-gradient`,
/// `repeating-conic-gradient`), arbitrary N stops with double-position syntax and midpoint
/// hints, and local/data-URI `url(...)` images.
pub fn parse_css_paint_image_list(raw: &str) -> Option<Vec<PaintImageSpec<OwnedStorage>>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let parts = split_top_level_commas(trimmed);
    if parts.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(parts.len());
    for part in parts {
        if part.eq_ignore_ascii_case("none") {
            continue;
        }
        out.push(parse_single_paint_image(part)?);
    }
    Some(out)
}

/// Converts an authored [`ImageSource<S>`] into a [`ResolvedImageSource`].
pub fn resolve_image_source<S: Storage>(src: &ImageSource<S>) -> ResolvedImageSource {
    match src {
        ImageSource::LocalFile { path, format } => ResolvedImageSource::LocalFile {
            path: S::to_cow_str(path),
            format: *format,
        },
        ImageSource::InlineBytes { bytes, format } => ResolvedImageSource::InlineBytes {
            bytes: Arc::from(bytes.as_ref()),
            format: *format,
        },
        ImageSource::InlineSvg { data } => ResolvedImageSource::InlineSvg {
            data: S::to_cow_str(data),
        },
    }
}

#[inline]
fn resolve_length_expr_px(expr: &LengthExpr<OwnedStorage>, basis_px: f32) -> f32 {
    match expr {
        LengthExpr::Px(v) => *v,
        LengthExpr::Rem(v) => *v * 16.0,
        LengthExpr::Em(v) => *v * 16.0,
        LengthExpr::Lh(v) => *v * 24.0,
        LengthExpr::Percent(p) => basis_px * (*p * 0.01),
        LengthExpr::Linear { pct, px } => basis_px * (*pct * 0.01) + *px,
        LengthExpr::Viewport(_, _) | LengthExpr::Container(_, _) | LengthExpr::Token { .. } => 0.0,
        LengthExpr::Calc(_) => 0.0,
    }
}

#[inline]
fn resolve_stop_t(expr: &LengthExpr<OwnedStorage>, grad_len: f32) -> f32 {
    match expr {
        LengthExpr::Percent(p) => *p * 0.01,
        LengthExpr::Px(px) => *px / grad_len.max(1e-4),
        LengthExpr::Rem(r) => (*r * 16.0) / grad_len.max(1e-4),
        LengthExpr::Em(e) => (*e * 16.0) / grad_len.max(1e-4),
        LengthExpr::Lh(l) => (*l * 24.0) / grad_len.max(1e-4),
        LengthExpr::Linear { pct, px } => *pct * 0.01 + *px / grad_len.max(1e-4),
        _ => 0.0,
    }
}

/// Resolves a typed [`GradientSpec`] against a concrete tile size `(tile_w, tile_h)` and
/// `current_color` into a pixel-space [`ConcreteGradient`] following CSS Images Level 4 stop fixup.
pub fn resolve_gradient_to_concrete(
    spec: &GradientSpec<OwnedStorage>,
    tile_w: f32,
    tile_h: f32,
    current_color: IssColor,
) -> ConcreteGradient {
    let tw = tile_w.max(1.0);
    let th = tile_h.max(1.0);

    let (kind, grad_len) = match &spec.kind {
        GradientKind::Linear { direction } => {
            let (rx, ry) = match *direction {
                LinearDirection::AngleDeg(deg) => {
                    let rad = deg.to_radians();
                    (rad.sin(), -rad.cos())
                }
                LinearDirection::SideOrCorner(dir) => match dir {
                    GradientDirection::ToT => (0.0, -1.0),
                    GradientDirection::ToB => (0.0, 1.0),
                    GradientDirection::ToR => (1.0, 0.0),
                    GradientDirection::ToL => (-1.0, 0.0),
                    GradientDirection::ToTr => {
                        let l = (tw * tw + th * th).sqrt().max(1e-4);
                        (th / l, -tw / l)
                    }
                    GradientDirection::ToBr => {
                        let l = (tw * tw + th * th).sqrt().max(1e-4);
                        (th / l, tw / l)
                    }
                    GradientDirection::ToBl => {
                        let l = (tw * tw + th * th).sqrt().max(1e-4);
                        (-th / l, tw / l)
                    }
                    GradientDirection::ToTl => {
                        let l = (tw * tw + th * th).sqrt().max(1e-4);
                        (-th / l, -tw / l)
                    }
                },
            };
            let len = (tw * rx.abs() + th * ry.abs()).max(1e-4);
            let hx = rx * (len * 0.5);
            let hy = ry * (len * 0.5);
            let cx = tw * 0.5;
            let cy = th * 0.5;
            (
                ResolvedGradientKind::Linear {
                    p0: [cx - hx, cy - hy],
                    p1: [cx + hx, cy + hy],
                },
                len,
            )
        }
        GradientKind::Radial {
            shape,
            size,
            center,
        } => {
            let cx = resolve_length_expr_px(&center.0, tw);
            let cy = resolve_length_expr_px(&center.1, th);
            let (rx, ry) = match size {
                RadialSizeSpec::ExplicitCircle(len) => {
                    let r = resolve_length_expr_px(len, tw).max(1e-4);
                    (r, r)
                }
                RadialSizeSpec::ExplicitEllipse(lx, ly) => (
                    resolve_length_expr_px(lx, tw).max(1e-4),
                    resolve_length_expr_px(ly, th).max(1e-4),
                ),
                RadialSizeSpec::Extent(ext) => {
                    let dx_min = cx.abs().min((tw - cx).abs());
                    let dx_max = cx.abs().max((tw - cx).abs());
                    let dy_min = cy.abs().min((th - cy).abs());
                    let dy_max = cy.abs().max((th - cy).abs());
                    let (rx, ry) = match (*shape, *ext) {
                        (RadialShape::Circle, RadialExtent::ClosestSide) => {
                            let r = dx_min.min(dy_min);
                            (r, r)
                        }
                        (RadialShape::Circle, RadialExtent::FarthestSide) => {
                            let r = dx_max.max(dy_max);
                            (r, r)
                        }
                        (RadialShape::Circle, RadialExtent::ClosestCorner) => {
                            let r = (dx_min * dx_min + dy_min * dy_min).sqrt();
                            (r, r)
                        }
                        (RadialShape::Circle, RadialExtent::FarthestCorner) => {
                            let r = (dx_max * dx_max + dy_max * dy_max).sqrt();
                            (r, r)
                        }
                        (RadialShape::Ellipse, RadialExtent::ClosestSide) => (dx_min, dy_min),
                        (RadialShape::Ellipse, RadialExtent::FarthestSide) => (dx_max, dy_max),
                        (RadialShape::Ellipse, RadialExtent::ClosestCorner) => {
                            let s = core::f32::consts::SQRT_2;
                            (dx_min * s, dy_min * s)
                        }
                        (RadialShape::Ellipse, RadialExtent::FarthestCorner) => {
                            let s = core::f32::consts::SQRT_2;
                            (dx_max * s, dy_max * s)
                        }
                    };
                    (rx.max(1e-4), ry.max(1e-4))
                }
            };
            (
                ResolvedGradientKind::Radial {
                    center: [cx, cy],
                    rx,
                    ry,
                },
                rx,
            )
        }
        GradientKind::Conic {
            from_angle_deg,
            center,
        } => {
            let cx = resolve_length_expr_px(&center.0, tw);
            let cy = resolve_length_expr_px(&center.1, th);
            (
                ResolvedGradientKind::Conic {
                    center: [cx, cy],
                    from_angle_rad: from_angle_deg.to_radians(),
                },
                1.0,
            )
        }
    };

    // 1. Expand double-position stops.
    struct PendingStop {
        color: IssColor,
        t: Option<f32>,
        hint_t: Option<f32>,
    }
    let mut expanded: Vec<PendingStop> = Vec::with_capacity(spec.stops.len() * 2);
    for st in spec.stops.iter() {
        let color = st.color.resolve_concrete(current_color).unwrap_or(current_color);
        let t0 = st.position.as_ref().map(|p| resolve_stop_t(p, grad_len));
        let t1 = st
            .position_end
            .as_ref()
            .map(|p| resolve_stop_t(p, grad_len));
        let hint_t = st.hint.as_ref().map(|h| resolve_stop_t(h, grad_len));
        if let Some(end_t) = t1 {
            expanded.push(PendingStop {
                color,
                t: t0,
                hint_t: None,
            });
            expanded.push(PendingStop {
                color,
                t: Some(end_t),
                hint_t,
            });
        } else {
            expanded.push(PendingStop {
                color,
                t: t0,
                hint_t,
            });
        }
    }

    if expanded.is_empty() {
        return ConcreteGradient {
            kind,
            repeating: false,
            interp: spec.interp,
            repeat_start: 0.0,
            repeat_span: 1.0,
            stops: SmallCopyCow::EMPTY,
            tile_spec: None,
        };
    }

    // 2. CSS Images 4 stop position fixup.
    if expanded[0].t.is_none() {
        expanded[0].t = Some(0.0);
    }
    let last_idx = expanded.len() - 1;
    if expanded[last_idx].t.is_none() {
        expanded[last_idx].t = Some(1.0);
    }

    // Enforce monotonicity on explicit stops.
    let mut max_pos = expanded[0].t.unwrap_or(0.0);
    for item in &mut expanded[1..] {
        if let Some(p) = item.t {
            if p < max_pos {
                item.t = Some(max_pos);
            } else {
                max_pos = p;
            }
        }
    }

    // Fill missing stop positions by even linear distribution between surrounding explicit stops.
    let mut i = 0usize;
    while i < expanded.len() {
        if expanded[i].t.is_none() {
            let start_idx = i.saturating_sub(1);
            let mut end_idx = i + 1;
            while end_idx < expanded.len() && expanded[end_idx].t.is_none() {
                end_idx += 1;
            }
            let start_t = expanded[start_idx].t.unwrap_or(0.0);
            let end_t = expanded[end_idx.min(last_idx)].t.unwrap_or(1.0);
            let count = (end_idx - start_idx) as f32;
            for (offset, item) in expanded[(start_idx + 1)..end_idx].iter_mut().enumerate() {
                let frac = (offset + 1) as f32 / count.max(1.0);
                item.t = Some(start_t + (end_t - start_t) * frac);
            }
            i = end_idx;
        } else {
            i += 1;
        }
    }

    // 3. Build resolved stops with normalized midpoint hint ratios.
    let mut resolved = Vec::with_capacity(expanded.len());
    for idx in 0..expanded.len() {
        let t_cur = expanded[idx].t.unwrap_or(0.0);
        let hint_ratio = if let Some(ht) = expanded[idx].hint_t {
            if idx + 1 < expanded.len() {
                let t_next = expanded[idx + 1].t.unwrap_or(t_cur);
                let span = t_next - t_cur;
                if span > 1e-6 {
                    ((ht - t_cur) / span).clamp(0.0, 1.0)
                } else {
                    0.5
                }
            } else {
                0.5
            }
        } else {
            0.5
        };
        resolved.push(ResolvedGradientStop {
            color: expanded[idx].color,
            t: t_cur,
            hint_ratio,
        });
    }

    let repeat_start = resolved.first().map_or(0.0, |s| s.t);
    let repeat_end = resolved.last().map_or(1.0, |s| s.t);
    let repeat_span = repeat_end - repeat_start;
    let repeating = spec.repeating && repeat_span > 1e-6;

    ConcreteGradient {
        kind,
        repeating,
        interp: spec.interp,
        repeat_start,
        repeat_span: if repeating { repeat_span } else { 1.0 },
        stops: SmallCopyCow::from_slice(&resolved),
        tile_spec: None,
    }
}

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

    #[test]
    fn parses_multilayer_radial_and_linear_stack() {
        let layers = parse_css_paint_image_list(
            "radial-gradient(circle at 20% 20%, rgba(255,0,0,0.5), transparent 60%), linear-gradient(135deg, #111827, #1e293b)",
        )
        .expect("multilayer gradient parses");
        assert_eq!(layers.len(), 2);
        assert!(matches!(
            layers[0],
            PaintImageSpec::Gradient(GradientSpec {
                kind: GradientKind::Radial { .. },
                repeating: false,
                ..
            })
        ));
        assert!(matches!(
            layers[1],
            PaintImageSpec::Gradient(GradientSpec {
                kind: GradientKind::Linear { .. },
                repeating: false,
                ..
            })
        ));
    }

    #[test]
    fn parses_repeating_linear_barcode_with_double_position_stops() {
        let layers = parse_css_paint_image_list(
            "repeating-linear-gradient(90deg, #111 0px 4px, transparent 4px 10px)",
        )
        .expect("repeating barcode parses");
        assert_eq!(layers.len(), 1);
        let PaintImageSpec::Gradient(ref spec) = layers[0] else {
            panic!("expected gradient");
        };
        assert!(spec.repeating);
        let concrete = resolve_gradient_to_concrete(spec, 200.0, 40.0, IssColor::BLACK);
        assert!(concrete.repeating);
        assert_eq!(concrete.stops.len(), 4);
        assert!((concrete.stops.as_slice()[0].t - 0.0).abs() < 1e-5);
        assert!((concrete.stops.as_slice()[1].t - 4.0 / 200.0).abs() < 1e-5);
        assert!((concrete.stops.as_slice()[2].t - 4.0 / 200.0).abs() < 1e-5);
        assert!((concrete.stops.as_slice()[3].t - 10.0 / 200.0).abs() < 1e-5);
        assert!((concrete.repeat_span - 10.0 / 200.0).abs() < 1e-5);
    }

    #[test]
    fn preserves_all_four_stops_on_scroll_fade_mask() {
        let layers = parse_css_paint_image_list(
            "linear-gradient(transparent, black 10%, black 90%, transparent)",
        )
        .expect("4-stop fade mask parses");
        assert_eq!(layers.len(), 1);
        let PaintImageSpec::Gradient(ref spec) = layers[0] else {
            panic!("expected gradient");
        };
        let concrete = resolve_gradient_to_concrete(spec, 200.0, 100.0, IssColor::BLACK);
        let stops = concrete.stops.as_slice();
        assert_eq!(stops.len(), 4);
        assert!((stops[0].t - 0.0).abs() < 1e-5);
        assert_eq!(stops[0].color.a, 0);
        assert!((stops[1].t - 0.1).abs() < 1e-5);
        assert_eq!(stops[1].color.a, 255);
        assert!((stops[2].t - 0.9).abs() < 1e-5);
        assert_eq!(stops[2].color.a, 255);
        assert!((stops[3].t - 1.0).abs() < 1e-5);
        assert_eq!(stops[3].color.a, 0);
    }

    #[test]
    fn rejects_network_urls_and_accepts_inline_svg_and_local_assets() {
        assert!(parse_css_paint_image_list("url('https://example.com/a.png')").is_none());
        assert!(parse_css_paint_image_list("url('//cdn.example.com/a.webp')").is_none());

        let svg = parse_css_paint_image_list(
            "url('data:image/svg+xml,%3Csvg%20width%3D%228%22%20height%3D%228%22%3E%3C/svg%3E')",
        )
        .expect("inline svg parses");
        assert!(matches!(
            svg.as_slice(),
            [PaintImageSpec::Image(ImageSource::InlineSvg { .. })]
        ));

        let webp = parse_css_paint_image_list("url('/assets/hero.webp')").expect("local webp");
        assert!(matches!(
            webp.as_slice(),
            [PaintImageSpec::Image(ImageSource::LocalFile {
                format: ImageFormat::Webp,
                ..
            })]
        ));
    }
}
