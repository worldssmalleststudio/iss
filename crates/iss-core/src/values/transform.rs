//! Typed 2D/3D transform ASTs (`TransformDecl<S>`, `TransformList`) and `CompositorHint` bitflags.

use crate::storage::{SmallCopyCow, StaticStorage, Storage};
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

/// Composable Tailwind v4 utility transform slots.
#[derive(Debug, Clone, PartialEq)]
pub struct TransformSlots<S: Storage> {
    pub translate: Option<(LengthExpr<S>, LengthExpr<S>, LengthExpr<S>)>,
    pub scale: Option<(f32, f32, f32)>,
    pub rotate_deg: Option<(f32, f32, f32)>,
    pub skew_deg: Option<(f32, f32)>,
}

impl Copy for TransformSlots<StaticStorage> {}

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
