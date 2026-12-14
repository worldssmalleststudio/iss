//! Typed 2D/3D transform ASTs (`TransformDecl<S>`, `TransformList`) and `CompositorHint` bitflags.

use std::sync::Arc;

use crate::storage::{OwnedStorage, SmallCopyCow, StaticStorage, Storage};
use crate::values::LengthExpr;

/// Authored transform op (complete 2D + 3D support; closes dead `scale_3d` / `translate_3d` fields).
#[derive(Debug, Clone, PartialEq)]
pub enum TransformOpSpec<S: Storage> {
    Translate3d(LengthExpr<S>, LengthExpr<S>, LengthExpr<S>),
    Scale3d(f32, f32, f32),
    Rotate3d(f32, f32, f32, f32),
    Skew(f32, f32),
    Perspective(LengthExpr<S>),
    Matrix3d([f32; 16]),
}

impl Copy for TransformOpSpec<StaticStorage> {}

impl<S: Storage> TransformOpSpec<S> {
    pub fn to_owned_spec(&self) -> TransformOpSpec<OwnedStorage> {
        match self {
            Self::Translate3d(x, y, z) => TransformOpSpec::Translate3d(
                x.to_owned_expr(),
                y.to_owned_expr(),
                z.to_owned_expr(),
            ),
            Self::Scale3d(x, y, z) => TransformOpSpec::Scale3d(*x, *y, *z),
            Self::Rotate3d(x, y, z, deg) => TransformOpSpec::Rotate3d(*x, *y, *z, *deg),
            Self::Skew(x, y) => TransformOpSpec::Skew(*x, *y),
            Self::Perspective(l) => TransformOpSpec::Perspective(l.to_owned_expr()),
            Self::Matrix3d(m) => TransformOpSpec::Matrix3d(*m),
        }
    }
}

/// Resolved concrete transform op stored in `ComputedEffects`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TransformOp {
    Translate3d(f32, f32, f32),
    Scale3d(f32, f32, f32),
    Rotate3d(f32, f32, f32, f32),
    Skew(f32, f32),
    Perspective(f32),
    Matrix3d([f32; 16]),
}

impl Default for TransformOp {
    #[inline]
    fn default() -> Self {
        Self::Scale3d(1.0, 1.0, 1.0)
    }
}

/// Composable Tailwind v4 utility transform channels (`translate-*`, `scale-*`, `rotate-*`, `skew-*`).
#[derive(Debug, Clone, PartialEq)]
pub struct TransformSlots<S: Storage> {
    pub translate_x: Option<LengthExpr<S>>,
    pub translate_y: Option<LengthExpr<S>>,
    pub translate_z: Option<LengthExpr<S>>,
    pub scale_x: Option<f32>,
    pub scale_y: Option<f32>,
    pub scale_z: Option<f32>,
    pub rotate_x_deg: Option<f32>,
    pub rotate_y_deg: Option<f32>,
    pub rotate_z_deg: Option<f32>,
    pub skew_x_deg: Option<f32>,
    pub skew_y_deg: Option<f32>,
}

impl Copy for TransformSlots<StaticStorage> {}

impl<S: Storage> TransformSlots<S> {
    pub const fn empty() -> Self {
        Self {
            translate_x: None,
            translate_y: None,
            translate_z: None,
            scale_x: None,
            scale_y: None,
            scale_z: None,
            rotate_x_deg: None,
            rotate_y_deg: None,
            rotate_z_deg: None,
            skew_x_deg: None,
            skew_y_deg: None,
        }
    }

    pub fn to_owned_slots(&self) -> TransformSlots<OwnedStorage> {
        TransformSlots {
            translate_x: self.translate_x.as_ref().map(LengthExpr::to_owned_expr),
            translate_y: self.translate_y.as_ref().map(LengthExpr::to_owned_expr),
            translate_z: self.translate_z.as_ref().map(LengthExpr::to_owned_expr),
            scale_x: self.scale_x,
            scale_y: self.scale_y,
            scale_z: self.scale_z,
            rotate_x_deg: self.rotate_x_deg,
            rotate_y_deg: self.rotate_y_deg,
            rotate_z_deg: self.rotate_z_deg,
            skew_x_deg: self.skew_x_deg,
            skew_y_deg: self.skew_y_deg,
        }
    }
}

impl TransformSlots<OwnedStorage> {
    /// Right-biased per-channel overlay (`other` overrides `self` where `Some`).
    pub fn overlay(&self, other: &Self) -> Self {
        Self {
            translate_x: other.translate_x.clone().or_else(|| self.translate_x.clone()),
            translate_y: other.translate_y.clone().or_else(|| self.translate_y.clone()),
            translate_z: other.translate_z.clone().or_else(|| self.translate_z.clone()),
            scale_x: other.scale_x.or(self.scale_x),
            scale_y: other.scale_y.or(self.scale_y),
            scale_z: other.scale_z.or(self.scale_z),
            rotate_x_deg: other.rotate_x_deg.or(self.rotate_x_deg),
            rotate_y_deg: other.rotate_y_deg.or(self.rotate_y_deg),
            rotate_z_deg: other.rotate_z_deg.or(self.rotate_z_deg),
            skew_x_deg: other.skew_x_deg.or(self.skew_x_deg),
            skew_y_deg: other.skew_y_deg.or(self.skew_y_deg),
        }
    }
}

/// Authored transform declaration (Reset-Barrier Monoid, zero `Box` in `StaticStorage`).
#[derive(Debug, Clone, PartialEq)]
pub enum TransformDecl<S: Storage> {
    None,
    Explicit(S::Slice<TransformOpSpec<S>>),
    Slots {
        slots: S::Ref<TransformSlots<S>>,
        resets_prior: bool,
    },
}

impl Copy for TransformDecl<StaticStorage> {}

impl<S: Storage> TransformDecl<S> {
    pub fn to_owned_decl(&self) -> TransformDecl<OwnedStorage> {
        match self {
            Self::None => TransformDecl::None,
            Self::Explicit(ops) => {
                let owned: Vec<TransformOpSpec<OwnedStorage>> =
                    ops.as_ref().iter().map(TransformOpSpec::to_owned_spec).collect();
                TransformDecl::Explicit(Arc::from(owned))
            }
            Self::Slots {
                slots,
                resets_prior,
            } => TransformDecl::Slots {
                slots: Arc::new(slots.to_owned_slots()),
                resets_prior: *resets_prior,
            },
        }
    }
}

/// Resolved ordered transform list.
pub type TransformList = SmallCopyCow<TransformOp, 4>;

/// Bitflags closing `transform-gpu`, `transform-cpu`, and `will-change-*` compositor hints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct CompositorHint(pub u8);

impl CompositorHint {
    pub const NONE: Self = Self(0);
    pub const AUTO: Self = Self(0);
    pub const FORCE_LAYER: Self = Self(1 << 0);
    pub const PREFER_CPU: Self = Self(1 << 1);
    pub const WILL_CHANGE_TRANSFORM: Self = Self(1 << 2);
    pub const WILL_CHANGE_OPACITY: Self = Self(1 << 3);
    pub const WILL_CHANGE_FILTER: Self = Self(1 << 4);
    pub const WILL_CHANGE_CONTENTS: Self = Self(1 << 5);

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub const fn should_pin_gpu_slot(self) -> bool {
        (self.0
            & (Self::FORCE_LAYER.0
                | Self::WILL_CHANGE_TRANSFORM.0
                | Self::WILL_CHANGE_OPACITY.0
                | Self::WILL_CHANGE_FILTER.0))
            != 0
            && (self.0 & Self::PREFER_CPU.0) == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_transform_decl_needs_no_drop() {
        assert!(!core::mem::needs_drop::<TransformDecl<StaticStorage>>());
        assert!(!core::mem::needs_drop::<TransformSlots<StaticStorage>>());
    }

    #[test]
    fn compositor_hint_pin_logic() {
        assert!(!CompositorHint::NONE.should_pin_gpu_slot());
        assert!(CompositorHint::FORCE_LAYER.should_pin_gpu_slot());
        assert!(CompositorHint::WILL_CHANGE_TRANSFORM.should_pin_gpu_slot());
        assert!(
            !CompositorHint::FORCE_LAYER
                .union(CompositorHint::PREFER_CPU)
                .should_pin_gpu_slot()
        );
    }
}
