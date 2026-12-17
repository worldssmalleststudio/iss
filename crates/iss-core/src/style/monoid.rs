//! Algebraic Reset-Barrier Monoid composition for [`StyleSpec`].
//!
//! Covers all 6 slot families cleanly:
//! 1. Atomic scalar properties (right-biased replace)
//! 2. 4-edge box properties (canonical `(Predicate, DirMask, PropId)` with `Ltr`/`Rtl` split & `Both` coalescing)
//! 3. Transform channels ([`TransformDecl`] Reset-Barrier `▷` + per-axis `TransformSlots::overlay`)
//! 4. Filter & backdrop-filter chains ([`FilterDecl`] / [`BackdropFilterDecl`] Reset-Barrier `▷`)
//! 5. Multi-layer backgrounds, masks & shadows ([`BgImageDecl`], [`MaskImageDecl`], [`BoxShadowDecl`] product / Reset-Barrier `▷`)
//! 6. Custom token bindings ([`TokenRule`] canonical `(Predicate, DirMask, TokenId)` with `Both` coalescing)

use core::cmp::Ordering;
use std::sync::Arc;

use crate::schema::{PropId, PropValue};
use crate::storage::{OwnedStorage, RefSpec, Storage};
use crate::style::spec::{
    cmp_predicates, DirMask, IntraTier, OwnedStyleSpec, Predicate, PredicateFlags, Rule,
    SelectorMarkers, StyleSpec, StyleSpecData, TokenRule,
};
use crate::style::PropertyOrder;
use crate::token::{TokenExpr, TokenRef};
use crate::values::{
    BgGradientSlots, BgImageDecl, BgImageSource, BgModifiers, BoxShadowDecl, BoxShadowSlots,
    FilterDecl, FilterSlots, MaskGradientSlots, MaskImageDecl, MaskImageSource, MaskModifiers,
    RingDecl, ScrollbarColorsSpec, TransformDecl, TransformSlots, ViaSlot,
};

/// Reset-Barrier binary operator `▷` on [`FilterDecl`] (shared by `filter` and `backdrop-filter`).
pub fn compose_filter_decl(
    lhs: &FilterDecl<OwnedStorage>,
    rhs: &FilterDecl<OwnedStorage>,
) -> FilterDecl<OwnedStorage> {
    match (lhs, rhs) {
        (_, FilterDecl::Explicit(chain)) => FilterDecl::Explicit(chain.clone()),
        (FilterDecl::Explicit(_), FilterDecl::Slots { slots, .. }) => FilterDecl::Slots {
            slots: Arc::clone(slots),
            resets_prior: true,
        },
        (
            FilterDecl::Slots { .. },
            FilterDecl::Slots {
                slots,
                resets_prior: true,
            },
        ) => FilterDecl::Slots {
            slots: Arc::clone(slots),
            resets_prior: true,
        },
        (
            FilterDecl::Slots {
                slots: x,
                resets_prior: rx,
            },
            FilterDecl::Slots {
                slots: y,
                resets_prior: false,
            },
        ) => FilterDecl::Slots {
            slots: Arc::new(x.overlay(y)),
            resets_prior: *rx,
        },
    }
}

/// Reset-Barrier binary operator `▷` on [`TransformDecl`].
pub fn compose_transform_decl(
    lhs: &TransformDecl<OwnedStorage>,
    rhs: &TransformDecl<OwnedStorage>,
) -> TransformDecl<OwnedStorage> {
    match (lhs, rhs) {
        (_, TransformDecl::None) => TransformDecl::None,
        (_, TransformDecl::Explicit(ops)) => TransformDecl::Explicit(Arc::clone(ops)),
        (TransformDecl::None | TransformDecl::Explicit(_), TransformDecl::Slots { slots, .. }) => {
            TransformDecl::Slots {
                slots: Arc::clone(slots),
                resets_prior: true,
            }
        }
        (
            TransformDecl::Slots { .. },
            TransformDecl::Slots {
                slots,
                resets_prior: true,
            },
        ) => TransformDecl::Slots {
            slots: Arc::clone(slots),
            resets_prior: true,
        },
        (
            TransformDecl::Slots {
                slots: x,
                resets_prior: rx,
            },
            TransformDecl::Slots {
                slots: y,
                resets_prior: false,
            },
        ) => TransformDecl::Slots {
            slots: Arc::new(x.overlay(y)),
            resets_prior: *rx,
        },
    }
}

#[inline]
fn overlay_opt_arc<T, F>(lhs: &Option<Arc<T>>, rhs: &Option<Arc<T>>, overlay: F) -> Option<Arc<T>>
where
    F: FnOnce(&T, &T) -> T,
{
    match (lhs, rhs) {
        (None, None) => None,
        (Some(a), None) => Some(Arc::clone(a)),
        (None, Some(b)) => Some(Arc::clone(b)),
        (Some(a), Some(b)) => Some(Arc::new(overlay(a, b))),
    }
}

fn compose_bg_source(
    lhs: &BgImageSource<OwnedStorage>,
    rhs: &BgImageSource<OwnedStorage>,
) -> BgImageSource<OwnedStorage> {
    match (lhs, rhs) {
        (x, BgImageSource::Unset) => x.clone(),
        (BgImageSource::Unset, y) => y.clone(),
        (_, BgImageSource::None) => BgImageSource::None,
        (_, BgImageSource::Explicit(layers)) => BgImageSource::Explicit(Arc::clone(layers)),
        (
            BgImageSource::None | BgImageSource::Explicit(_),
            BgImageSource::Slots { slots, .. },
        ) => BgImageSource::Slots {
            slots: Arc::clone(slots),
            resets_prior: true,
        },
        (
            BgImageSource::Slots { .. },
            BgImageSource::Slots {
                slots,
                resets_prior: true,
            },
        ) => BgImageSource::Slots {
            slots: Arc::clone(slots),
            resets_prior: true,
        },
        (
            BgImageSource::Slots {
                slots: x,
                resets_prior: rx,
            },
            BgImageSource::Slots {
                slots: y,
                resets_prior: false,
            },
        ) => BgImageSource::Slots {
            slots: Arc::new(x.overlay(y)),
            resets_prior: *rx,
        },
    }
}

/// Product monoid operator `▷` on [`BgImageDecl`]: composes `source` (Reset-Barrier Monoid with
/// `Unset` identity) and `modifiers` (pointwise right-biased overlay) orthogonally so
/// `(a.with(b)).with(c) == a.with(b.with(c))` holds unconditionally.
pub fn compose_bg_image_decl(
    lhs: &BgImageDecl<OwnedStorage>,
    rhs: &BgImageDecl<OwnedStorage>,
) -> BgImageDecl<OwnedStorage> {
    BgImageDecl {
        source: compose_bg_source(&lhs.source, &rhs.source),
        modifiers: overlay_opt_arc(&lhs.modifiers, &rhs.modifiers, BgModifiers::overlay),
    }
}

fn compose_mask_source(
    lhs: &MaskImageSource<OwnedStorage>,
    rhs: &MaskImageSource<OwnedStorage>,
) -> MaskImageSource<OwnedStorage> {
    match (lhs, rhs) {
        (x, MaskImageSource::Unset) => x.clone(),
        (MaskImageSource::Unset, y) => y.clone(),
        (_, MaskImageSource::None) => MaskImageSource::None,
        (_, MaskImageSource::Explicit(layers)) => MaskImageSource::Explicit(Arc::clone(layers)),
        (
            MaskImageSource::None | MaskImageSource::Explicit(_),
            MaskImageSource::Slots { slots, .. },
        ) => MaskImageSource::Slots {
            slots: Arc::clone(slots),
            resets_prior: true,
        },
        (
            MaskImageSource::Slots { .. },
            MaskImageSource::Slots {
                slots,
                resets_prior: true,
            },
        ) => MaskImageSource::Slots {
            slots: Arc::clone(slots),
            resets_prior: true,
        },
        (
            MaskImageSource::Slots {
                slots: x,
                resets_prior: rx,
            },
            MaskImageSource::Slots {
                slots: y,
                resets_prior: false,
            },
        ) => MaskImageSource::Slots {
            slots: Arc::new(x.overlay(y)),
            resets_prior: *rx,
        },
    }
}

/// Product monoid operator `▷` on [`MaskImageDecl`]: composes `source` and `modifiers` orthogonally.
pub fn compose_mask_image_decl(
    lhs: &MaskImageDecl<OwnedStorage>,
    rhs: &MaskImageDecl<OwnedStorage>,
) -> MaskImageDecl<OwnedStorage> {
    MaskImageDecl {
        source: compose_mask_source(&lhs.source, &rhs.source),
        modifiers: overlay_opt_arc(&lhs.modifiers, &rhs.modifiers, MaskModifiers::overlay),
    }
}

/// Reset-Barrier binary operator `▷` on [`BoxShadowDecl`] (shared by `box-shadow` and `text-shadow`).
pub fn compose_box_shadow_decl(
    lhs: &BoxShadowDecl<OwnedStorage>,
    rhs: &BoxShadowDecl<OwnedStorage>,
) -> BoxShadowDecl<OwnedStorage> {
    match (lhs, rhs) {
        (_, BoxShadowDecl::None) => BoxShadowDecl::None,
        (_, BoxShadowDecl::Explicit(items)) => BoxShadowDecl::Explicit(Arc::clone(items)),
        (
            _,
            BoxShadowDecl::Slots {
                slots,
                resets_prior: true,
            },
        ) => BoxShadowDecl::Slots {
            slots: Arc::clone(slots),
            resets_prior: true,
        },
        (
            BoxShadowDecl::None,
            BoxShadowDecl::Slots {
                slots,
                resets_prior: false,
            },
        ) => {
            let mut s = (**slots).clone();
            if s.outer_preset.is_none() {
                s.outer_preset = Some(crate::ShadowPreset::None);
            }
            BoxShadowDecl::Slots {
                slots: Arc::new(s),
                resets_prior: true,
            }
        }
        (
            BoxShadowDecl::Explicit(_),
            BoxShadowDecl::Slots {
                slots,
                resets_prior: false,
            },
        ) => BoxShadowDecl::Slots {
            slots: Arc::clone(slots),
            resets_prior: true,
        },
        (
            BoxShadowDecl::Slots {
                slots: x,
                resets_prior: rx,
            },
            BoxShadowDecl::Slots {
                slots: y,
                resets_prior: false,
            },
        ) => BoxShadowDecl::Slots {
            slots: Arc::new(x.overlay(y)),
            resets_prior: *rx,
        },
    }
}

/// Composes two [`PropValue<OwnedStorage>`] values for the same `(Predicate, Direction, PropId)`.
///
/// Applies the Reset-Barrier / Product Monoid on all composable slot families and right-biased
/// replace on all atomic scalar / 4-edge box properties.
pub fn compose_prop_values(
    lhs: &PropValue<OwnedStorage>,
    rhs: &PropValue<OwnedStorage>,
) -> PropValue<OwnedStorage> {
    match (lhs, rhs) {
        (PropValue::Filter(a), PropValue::Filter(b)) => {
            PropValue::Filter(compose_filter_decl(a, b))
        }
        (PropValue::BackdropFilter(a), PropValue::BackdropFilter(b)) => {
            PropValue::BackdropFilter(compose_filter_decl(a, b))
        }
        (PropValue::Transform(a), PropValue::Transform(b)) => {
            PropValue::Transform(compose_transform_decl(a, b))
        }
        (PropValue::BackgroundImage(a), PropValue::BackgroundImage(b)) => {
            PropValue::BackgroundImage(compose_bg_image_decl(a, b))
        }
        (PropValue::MaskImage(a), PropValue::MaskImage(b)) => {
            PropValue::MaskImage(compose_mask_image_decl(a, b))
        }
        (PropValue::BoxShadow(a), PropValue::BoxShadow(b)) => {
            PropValue::BoxShadow(compose_box_shadow_decl(a, b))
        }
        (PropValue::TextShadow(a), PropValue::TextShadow(b)) => {
            PropValue::TextShadow(compose_box_shadow_decl(a, b))
        }
        (PropValue::Ring(a), PropValue::Ring(b)) => PropValue::Ring(RefSpec::new(a.overlay(b))),
        (PropValue::ScrollbarColor(a), PropValue::ScrollbarColor(b)) => {
            PropValue::ScrollbarColor(RefSpec::new(match (&**a, &**b) {
                (_, ScrollbarColorsSpec::Auto) => ScrollbarColorsSpec::Auto,
                (
                    _,
                    ScrollbarColorsSpec::Custom {
                        thumb,
                        track,
                        resets_prior: true,
                    },
                )
                | (
                    ScrollbarColorsSpec::Auto,
                    ScrollbarColorsSpec::Custom {
                        thumb,
                        track,
                        resets_prior: false,
                    },
                ) => ScrollbarColorsSpec::Custom {
                    thumb: thumb.clone(),
                    track: track.clone(),
                    resets_prior: true,
                },
                (
                    ScrollbarColorsSpec::Custom {
                        thumb: t1,
                        track: k1,
                        resets_prior: r1,
                    },
                    ScrollbarColorsSpec::Custom {
                        thumb: t2,
                        track: k2,
                        resets_prior: false,
                    },
                ) => ScrollbarColorsSpec::Custom {
                    thumb: t2.clone().or_else(|| t1.clone()),
                    track: k2.clone().or_else(|| k1.clone()),
                    resets_prior: *r1,
                },
            }))
        }
        (PropValue::FontVariantNumeric(a), PropValue::FontVariantNumeric(b)) => {
            PropValue::FontVariantNumeric(a.compose(*b))
        }
        (PropValue::TextDecorationLine(_), PropValue::TextDecorationLine(b)) => {
            // Tailwind CSS v4 `underline` / `overline` / `line-through` / `no-underline` each emit
            // a complete `text-decoration-line` declaration (standard CSS last-wins replacement).
            PropValue::TextDecorationLine(*b)
        }
        (PropValue::TouchAction(a), PropValue::TouchAction(b)) => {
            PropValue::TouchAction(a.compose(*b))
        }
        (_, r) => r.clone(),
    }
}

// ============================================================================
// Per-Slot Stripping for `StyleSpec::with_override`
// ============================================================================

fn filter_slots_is_empty(s: &FilterSlots<OwnedStorage>) -> bool {
    s.blur.is_none()
        && s.brightness.is_none()
        && s.contrast.is_none()
        && s.grayscale.is_none()
        && s.hue_rotate_deg.is_none()
        && s.invert.is_none()
        && s.opacity.is_none()
        && s.saturate.is_none()
        && s.sepia.is_none()
        && s.drop_shadow.is_none()
        && s.drop_shadow_preset.is_none()
        && s.drop_shadow_color.is_none()
        && s.drop_shadow_alpha.is_none()
}

fn strip_filter_decl(
    lhs: &FilterDecl<OwnedStorage>,
    rhs: &FilterDecl<OwnedStorage>,
) -> Option<FilterDecl<OwnedStorage>> {
    match (lhs, rhs) {
        (_, FilterDecl::Explicit(_))
        | (
            _,
            FilterDecl::Slots {
                resets_prior: true, ..
            },
        )
        | (FilterDecl::Explicit(_), FilterDecl::Slots { .. }) => None,
        (
            FilterDecl::Slots {
                slots: ls,
                resets_prior,
            },
            FilterDecl::Slots {
                slots: rs,
                resets_prior: false,
            },
        ) => {
            let mut out = (**ls).clone();
            if rs.blur.is_some() {
                out.blur = None;
            }
            if rs.brightness.is_some() {
                out.brightness = None;
            }
            if rs.contrast.is_some() {
                out.contrast = None;
            }
            if rs.grayscale.is_some() {
                out.grayscale = None;
            }
            if rs.hue_rotate_deg.is_some() {
                out.hue_rotate_deg = None;
            }
            if rs.invert.is_some() {
                out.invert = None;
            }
            if rs.opacity.is_some() {
                out.opacity = None;
            }
            if rs.saturate.is_some() {
                out.saturate = None;
            }
            if rs.sepia.is_some() {
                out.sepia = None;
            }
            if rs.drop_shadow.is_some() || rs.drop_shadow_preset.is_some() {
                out.drop_shadow = None;
                out.drop_shadow_preset = None;
                out.drop_shadow_alpha = None;
            }
            if rs.drop_shadow_color.is_some() {
                out.drop_shadow_color = None;
            }
            if rs.drop_shadow_alpha.is_some() {
                out.drop_shadow_alpha = None;
            }
            if filter_slots_is_empty(&out) && !*resets_prior {
                None
            } else {
                Some(FilterDecl::Slots {
                    slots: Arc::new(out),
                    resets_prior: *resets_prior,
                })
            }
        }
    }
}

fn transform_slots_is_empty(s: &TransformSlots<OwnedStorage>) -> bool {
    s.translate_x.is_none()
        && s.translate_y.is_none()
        && s.translate_z.is_none()
        && !s.translate_resets_prior
        && s.scale_x.is_none()
        && s.scale_y.is_none()
        && s.scale_z.is_none()
        && !s.scale_resets_prior
        && s.rotate_x_deg.is_none()
        && s.rotate_y_deg.is_none()
        && s.rotate_z_deg.is_none()
        && !s.rotate_resets_prior
        && s.skew_x_deg.is_none()
        && s.skew_y_deg.is_none()
}

fn strip_transform_decl(
    lhs: &TransformDecl<OwnedStorage>,
    rhs: &TransformDecl<OwnedStorage>,
) -> Option<TransformDecl<OwnedStorage>> {
    match (lhs, rhs) {
        (_, TransformDecl::None | TransformDecl::Explicit(_))
        | (
            _,
            TransformDecl::Slots {
                resets_prior: true, ..
            },
        )
        | (TransformDecl::None | TransformDecl::Explicit(_), TransformDecl::Slots { .. }) => None,
        (
            TransformDecl::Slots {
                slots: ls,
                resets_prior,
            },
            TransformDecl::Slots {
                slots: rs,
                resets_prior: false,
            },
        ) => {
            let mut out = (**ls).clone();
            if rs.translate_resets_prior {
                out.translate_x = None;
                out.translate_y = None;
                out.translate_z = None;
                out.translate_resets_prior = false;
            } else {
                if rs.translate_x.is_some() {
                    out.translate_x = None;
                }
                if rs.translate_y.is_some() {
                    out.translate_y = None;
                }
                if rs.translate_z.is_some() {
                    out.translate_z = None;
                }
            }
            if rs.scale_resets_prior {
                out.scale_x = None;
                out.scale_y = None;
                out.scale_z = None;
                out.scale_resets_prior = false;
            } else {
                if rs.scale_x.is_some() {
                    out.scale_x = None;
                }
                if rs.scale_y.is_some() {
                    out.scale_y = None;
                }
                if rs.scale_z.is_some() {
                    out.scale_z = None;
                }
            }
            if rs.rotate_resets_prior {
                out.rotate_x_deg = None;
                out.rotate_y_deg = None;
                out.rotate_z_deg = None;
                out.rotate_resets_prior = false;
            } else {
                if rs.rotate_x_deg.is_some() {
                    out.rotate_x_deg = None;
                }
                if rs.rotate_y_deg.is_some() {
                    out.rotate_y_deg = None;
                }
                if rs.rotate_z_deg.is_some() {
                    out.rotate_z_deg = None;
                }
            }
            if rs.skew_x_deg.is_some() {
                out.skew_x_deg = None;
            }
            if rs.skew_y_deg.is_some() {
                out.skew_y_deg = None;
            }
            if transform_slots_is_empty(&out) && !*resets_prior {
                None
            } else {
                Some(TransformDecl::Slots {
                    slots: Arc::new(out),
                    resets_prior: *resets_prior,
                })
            }
        }
    }
}

fn box_shadow_slots_is_empty(s: &BoxShadowSlots<OwnedStorage>) -> bool {
    s.outer_preset.is_none()
        && s.outer_color.is_none()
        && s.outer_alpha.is_none()
        && s.inset_preset.is_none()
        && s.inset_color.is_none()
        && s.inset_alpha.is_none()
}

fn strip_box_shadow_decl(
    lhs: &BoxShadowDecl<OwnedStorage>,
    rhs: &BoxShadowDecl<OwnedStorage>,
) -> Option<BoxShadowDecl<OwnedStorage>> {
    match (lhs, rhs) {
        (_, BoxShadowDecl::None | BoxShadowDecl::Explicit(_))
        | (
            _,
            BoxShadowDecl::Slots {
                resets_prior: true, ..
            },
        )
        | (BoxShadowDecl::None | BoxShadowDecl::Explicit(_), BoxShadowDecl::Slots { .. }) => None,
        (
            BoxShadowDecl::Slots {
                slots: ls,
                resets_prior,
            },
            BoxShadowDecl::Slots {
                slots: rs,
                resets_prior: false,
            },
        ) => {
            let mut out = (**ls).clone();
            if rs.outer_preset.is_some() {
                out.outer_preset = None;
                out.outer_alpha = None;
            }
            if rs.outer_color.is_some() {
                out.outer_color = None;
            }
            if rs.outer_alpha.is_some() {
                out.outer_alpha = None;
            }
            if rs.inset_preset.is_some() {
                out.inset_preset = None;
                out.inset_alpha = None;
            }
            if rs.inset_color.is_some() {
                out.inset_color = None;
            }
            if rs.inset_alpha.is_some() {
                out.inset_alpha = None;
            }
            if box_shadow_slots_is_empty(&out) && !*resets_prior {
                None
            } else {
                Some(BoxShadowDecl::Slots {
                    slots: Arc::new(out),
                    resets_prior: *resets_prior,
                })
            }
        }
    }
}

fn strip_bg_image_decl(
    lhs: &BgImageDecl<OwnedStorage>,
    rhs: &BgImageDecl<OwnedStorage>,
) -> Option<BgImageDecl<OwnedStorage>> {
    let source = match (&lhs.source, &rhs.source) {
        (l, BgImageSource::Unset) => l.clone(),
        (_, BgImageSource::None | BgImageSource::Explicit(_))
        | (
            _,
            BgImageSource::Slots {
                resets_prior: true, ..
            },
        )
        | (
            BgImageSource::Unset | BgImageSource::None | BgImageSource::Explicit(_),
            BgImageSource::Slots { .. },
        ) => BgImageSource::Unset,
        (
            BgImageSource::Slots {
                slots: ls,
                resets_prior,
            },
            BgImageSource::Slots {
                slots: rs,
                resets_prior: false,
            },
        ) => {
            let mut out: BgGradientSlots<OwnedStorage> = (**ls).clone();
            if rs.kind.is_some() {
                out.kind = None;
            }
            if rs.radial_shape.is_some() {
                out.radial_shape = None;
            }
            if rs.radial_extent.is_some() {
                out.radial_extent = None;
            }
            if rs.interp.is_some() {
                out.interp = None;
            }
            if rs.grad_at.is_some() {
                out.grad_at = None;
            }
            if rs.from.is_some() {
                out.from = None;
            }
            if rs.from_pos.is_some() {
                out.from_pos = None;
            }
            if !matches!(rs.via, ViaSlot::Unset) {
                out.via = ViaSlot::Unset;
            }
            if rs.via_pos.is_some() {
                out.via_pos = None;
            }
            if rs.to.is_some() {
                out.to = None;
            }
            if rs.to_pos.is_some() {
                out.to_pos = None;
            }
            if out.is_empty() && !*resets_prior {
                BgImageSource::Unset
            } else {
                BgImageSource::Slots {
                    slots: Arc::new(out),
                    resets_prior: *resets_prior,
                }
            }
        }
    };

    let modifiers = match (&lhs.modifiers, &rhs.modifiers) {
        (None, _) => None,
        (Some(lm), None) => Some(Arc::clone(lm)),
        (Some(lm), Some(rm)) => {
            let mut out = (**lm).clone();
            // A modifier overridden by either its scalar or per-layer list form must clear both
            // forms on the stripped side, otherwise the stale list resurrects the loser.
            if rm.size.is_some() || rm.size_list.is_some() {
                out.size = None;
                out.size_list = None;
            }
            if rm.position.is_some() || rm.position_list.is_some() {
                out.position = None;
                out.position_list = None;
            }
            if rm.repeat.is_some() || rm.repeat_list.is_some() {
                out.repeat = None;
                out.repeat_list = None;
            }
            if rm.origin.is_some() || rm.origin_list.is_some() {
                out.origin = None;
                out.origin_list = None;
            }
            if rm.attachment.is_some() {
                out.attachment = None;
            }
            if rm.blend.is_some() || rm.blend_list.is_some() {
                out.blend = None;
                out.blend_list = None;
            }
            if out.is_empty() {
                None
            } else {
                Some(Arc::new(out))
            }
        }
    };

    if matches!(source, BgImageSource::Unset) && modifiers.is_none() {
        None
    } else {
        Some(BgImageDecl { source, modifiers })
    }
}

fn strip_mask_image_decl(
    lhs: &MaskImageDecl<OwnedStorage>,
    rhs: &MaskImageDecl<OwnedStorage>,
) -> Option<MaskImageDecl<OwnedStorage>> {
    let source = match (&lhs.source, &rhs.source) {
        (l, MaskImageSource::Unset) => l.clone(),
        (_, MaskImageSource::None | MaskImageSource::Explicit(_))
        | (
            _,
            MaskImageSource::Slots {
                resets_prior: true, ..
            },
        )
        | (
            MaskImageSource::Unset | MaskImageSource::None | MaskImageSource::Explicit(_),
            MaskImageSource::Slots { .. },
        ) => MaskImageSource::Unset,
        (
            MaskImageSource::Slots {
                slots: ls,
                resets_prior,
            },
            MaskImageSource::Slots {
                slots: rs,
                resets_prior: false,
            },
        ) => {
            let mut out: MaskGradientSlots<OwnedStorage> = (**ls).clone();
            let diff_stop = |le_opt: &mut Option<crate::values::MaskEdgeStopSpec<OwnedStorage>>,
                             re_opt: &Option<crate::values::MaskEdgeStopSpec<OwnedStorage>>| {
                if let (Some(le), Some(re)) = (le_opt.as_mut(), re_opt.as_ref()) {
                    if re.from_color.is_some() {
                        le.from_color = None;
                    }
                    if re.from_pos.is_some() {
                        le.from_pos = None;
                    }
                    if re.to_color.is_some() {
                        le.to_color = None;
                    }
                    if re.to_pos.is_some() {
                        le.to_pos = None;
                    }
                    if le.from_color.is_none()
                        && le.from_pos.is_none()
                        && le.to_color.is_none()
                        && le.to_pos.is_none()
                    {
                        *le_opt = None;
                    }
                }
            };
            if rs.linear_angle.is_some() {
                out.linear_angle = None;
            }
            diff_stop(&mut out.linear_stops, &rs.linear_stops);
            if rs.radial_explicit {
                out.radial_explicit = false;
            }
            if rs.radial_shape.is_some() {
                out.radial_shape = None;
            }
            if rs.radial_extent.is_some() {
                out.radial_extent = None;
            }
            if rs.radial_at.is_some() {
                out.radial_at = None;
            }
            diff_stop(&mut out.radial_stops, &rs.radial_stops);
            if rs.conic_angle.is_some() {
                out.conic_angle = None;
            }
            diff_stop(&mut out.conic_stops, &rs.conic_stops);
            for i in 0..4 {
                diff_stop(&mut out.edge_stops[i], &rs.edge_stops[i]);
            }
            if out.is_empty() && !*resets_prior {
                MaskImageSource::Unset
            } else {
                MaskImageSource::Slots {
                    slots: Arc::new(out),
                    resets_prior: *resets_prior,
                }
            }
        }
    };

    let modifiers = match (&lhs.modifiers, &rhs.modifiers) {
        (None, _) => None,
        (Some(lm), None) => Some(Arc::clone(lm)),
        (Some(lm), Some(rm)) => {
            let mut out = (**lm).clone();
            if rm.mode.is_some() || rm.mode_list.is_some() {
                out.mode = None;
                out.mode_list = None;
            }
            if rm.mask_type.is_some() {
                out.mask_type = None;
            }
            if rm.composite.is_some() || rm.composite_list.is_some() {
                out.composite = None;
                out.composite_list = None;
            }
            if rm.size.is_some() || rm.size_list.is_some() {
                out.size = None;
                out.size_list = None;
            }
            if rm.position.is_some() || rm.position_list.is_some() {
                out.position = None;
                out.position_list = None;
            }
            if rm.repeat.is_some() || rm.repeat_list.is_some() {
                out.repeat = None;
                out.repeat_list = None;
            }
            if rm.origin.is_some() || rm.origin_list.is_some() {
                out.origin = None;
                out.origin_list = None;
            }
            if rm.clip.is_some() || rm.clip_list.is_some() {
                out.clip = None;
                out.clip_list = None;
            }
            if out.is_empty() {
                None
            } else {
                Some(Arc::new(out))
            }
        }
    };

    if matches!(source, MaskImageSource::Unset) && modifiers.is_none() {
        None
    } else {
        Some(MaskImageDecl { source, modifiers })
    }
}

fn strip_ring_decl(
    lhs: &RingDecl<OwnedStorage>,
    rhs: &RingDecl<OwnedStorage>,
) -> Option<RingDecl<OwnedStorage>> {
    let mut out = lhs.clone();
    if rhs.width.is_some() {
        out.width = None;
    }
    if rhs.color.is_some() {
        out.color = None;
    }
    if rhs.inset.is_some() {
        out.inset = None;
    }
    if rhs.inset_width.is_some() {
        out.inset_width = None;
    }
    if rhs.inset_color.is_some() {
        out.inset_color = None;
    }
    if out.width.is_none()
        && out.color.is_none()
        && out.inset.is_none()
        && out.inset_width.is_none()
        && out.inset_color.is_none()
    {
        None
    } else {
        Some(out)
    }
}

fn strip_prop_value_slots(
    lhs: &PropValue<OwnedStorage>,
    rhs: &PropValue<OwnedStorage>,
) -> Option<PropValue<OwnedStorage>> {
    match (lhs, rhs) {
        (PropValue::Filter(a), PropValue::Filter(b)) => {
            strip_filter_decl(a, b).map(PropValue::Filter)
        }
        (PropValue::BackdropFilter(a), PropValue::BackdropFilter(b)) => {
            strip_filter_decl(a, b).map(PropValue::BackdropFilter)
        }
        (PropValue::Transform(a), PropValue::Transform(b)) => {
            strip_transform_decl(a, b).map(PropValue::Transform)
        }
        (PropValue::BoxShadow(a), PropValue::BoxShadow(b)) => {
            strip_box_shadow_decl(a, b).map(PropValue::BoxShadow)
        }
        (PropValue::TextShadow(a), PropValue::TextShadow(b)) => {
            strip_box_shadow_decl(a, b).map(PropValue::TextShadow)
        }
        (PropValue::BackgroundImage(a), PropValue::BackgroundImage(b)) => {
            strip_bg_image_decl(a, b).map(PropValue::BackgroundImage)
        }
        (PropValue::MaskImage(a), PropValue::MaskImage(b)) => {
            strip_mask_image_decl(a, b).map(PropValue::MaskImage)
        }
        (PropValue::Ring(a), PropValue::Ring(b)) => {
            strip_ring_decl(a, b).map(|r| PropValue::Ring(RefSpec::new(r)))
        }
        (PropValue::ScrollbarColor(a), PropValue::ScrollbarColor(b)) => match (&**a, &**b) {
            (
                ScrollbarColorsSpec::Custom {
                    thumb: lt,
                    track: lk,
                    resets_prior,
                },
                ScrollbarColorsSpec::Custom {
                    thumb: rt,
                    track: rk,
                    resets_prior: false,
                },
            ) => {
                let thumb = if rt.is_some() { None } else { lt.clone() };
                let track = if rk.is_some() { None } else { lk.clone() };
                if thumb.is_none() && track.is_none() && !*resets_prior {
                    None
                } else {
                    Some(PropValue::ScrollbarColor(RefSpec::new(
                        ScrollbarColorsSpec::Custom {
                            thumb,
                            track,
                            resets_prior: *resets_prior,
                        },
                    )))
                }
            }
            _ => None,
        },
        (PropValue::FontVariantNumeric(a), PropValue::FontVariantNumeric(b)) => {
            a.strip(*b).map(PropValue::FontVariantNumeric)
        }
        (PropValue::TouchAction(a), PropValue::TouchAction(b)) => {
            a.strip(*b).map(PropValue::TouchAction)
        }
        _ => None,
    }
}

// ============================================================================
// Directional Pair & O(L+R) Two-Pointer / K-Way Merge
// ============================================================================

/// Directional slot pair `(ltr, rtl)` for one `(Predicate, PropId)` or `(Predicate, TokenId)` key.
///
/// Strictly right-biased on `.with()` so `(Value, IntraTier, PropertyOrder)` forms a true
/// associative, idempotent monoid across component boundaries (honoring `spec.rs:54-56`).
struct DirPair<T> {
    ltr: Option<(T, IntraTier, PropertyOrder)>,
    rtl: Option<(T, IntraTier, PropertyOrder)>,
}

impl<T> DirPair<T> {
    #[inline]
    fn new() -> Self {
        Self {
            ltr: None,
            rtl: None,
        }
    }
}

impl<T: Clone + PartialEq> DirPair<T> {
    #[inline]
    fn insert_with<F>(
        &mut self,
        dir: DirMask,
        val: T,
        tier: IntraTier,
        order: PropertyOrder,
        compose: F,
    ) where
        F: Fn(&T, &T) -> T,
    {
        match dir {
            DirMask::Ltr => {
                self.ltr = Some(match &self.ltr {
                    Some((prev, _, _)) => (compose(prev, &val), tier, order),
                    None => (val, tier, order),
                });
            }
            DirMask::Rtl => {
                self.rtl = Some(match &self.rtl {
                    Some((prev, _, _)) => (compose(prev, &val), tier, order),
                    None => (val, tier, order),
                });
            }
            DirMask::Both => {
                let next_ltr = match &self.ltr {
                    Some((prev, _, _)) => (compose(prev, &val), tier, order),
                    None => (val.clone(), tier, order),
                };
                let next_rtl = match &self.rtl {
                    Some((prev, _, _)) => (compose(prev, &val), tier, order),
                    None => (val, tier, order),
                };
                self.ltr = Some(next_ltr);
                self.rtl = Some(next_rtl);
            }
        }
    }

    /// Emits canonical disjoint `DirMask` entries, coalescing equal `Ltr` and `Rtl` into `Both`.
    #[inline]
    fn emit_canonical<F>(self, mut push: F)
    where
        F: FnMut(DirMask, T, IntraTier, PropertyOrder),
    {
        match (self.ltr, self.rtl) {
            (Some((vl, tl, ol)), Some((vr, tr, or))) if vl == vr && tl == tr => {
                push(DirMask::Both, vl, tl, ol.max(or));
            }
            (ltr, rtl) => {
                if let Some((vl, tl, ol)) = ltr {
                    push(DirMask::Ltr, vl, tl, ol);
                }
                if let Some((vr, tr, or)) = rtl {
                    push(DirMask::Rtl, vr, tr, or);
                }
            }
        }
    }
}

#[inline]
fn rule_group_end<S: Storage>(slice: &[Rule<S>], start: usize) -> usize {
    let mut end = start + 1;
    let prop = slice[start].prop;
    let pred = &slice[start].predicate;
    while end < slice.len() && slice[end].prop == prop && slice[end].predicate == *pred {
        end += 1;
    }
    end
}

#[inline]
fn token_group_end<S: Storage>(slice: &[TokenRule<S>], start: usize) -> usize {
    let mut end = start + 1;
    let id = slice[start].token.id;
    let pred = &slice[start].predicate;
    while end < slice.len() && slice[end].token.id == id && slice[end].predicate == *pred {
        end += 1;
    }
    end
}

/// O(L + R) two-pointer merge directly over two canonically sorted rule slices of arbitrary
/// storage (`StaticStorage` or `OwnedStorage`), with zero temporary `OwnedStyleSpec` allocations.
fn merge_canonical_rules<S1: Storage, S2: Storage>(
    lhs: &[Rule<S1>],
    rhs: &[Rule<S2>],
) -> Vec<Rule<OwnedStorage>> {
    let mut out = Vec::with_capacity(lhs.len() + rhs.len());
    let mut i = 0usize;
    let mut j = 0usize;

    while i < lhs.len() && j < rhs.len() {
        let ord = cmp_predicates(&lhs[i].predicate, &rhs[j].predicate)
            .then_with(|| lhs[i].prop.cmp(&rhs[j].prop));
        match ord {
            Ordering::Less => {
                let end = rule_group_end(lhs, i);
                for r in &lhs[i..end] {
                    out.push(r.to_owned_rule());
                }
                i = end;
            }
            Ordering::Greater => {
                let end = rule_group_end(rhs, j);
                for r in &rhs[j..end] {
                    out.push(r.to_owned_rule());
                }
                j = end;
            }
            Ordering::Equal => {
                let i_end = rule_group_end(lhs, i);
                let j_end = rule_group_end(rhs, j);
                let predicate = lhs[i].predicate.to_owned_predicate();
                let prop = lhs[i].prop;
                let mut pair = DirPair::new();
                for r in &lhs[i..i_end] {
                    pair.insert_with(
                        r.dir,
                        r.value.to_owned_value(),
                        r.tier,
                        r.order,
                        compose_prop_values,
                    );
                }
                for r in &rhs[j..j_end] {
                    pair.insert_with(
                        r.dir,
                        r.value.to_owned_value(),
                        r.tier,
                        r.order,
                        compose_prop_values,
                    );
                }
                pair.emit_canonical(|dir, value, tier, order| {
                    out.push(Rule {
                        predicate: predicate.clone(),
                        dir,
                        prop,
                        tier,
                        order,
                        value,
                    });
                });
                i = i_end;
                j = j_end;
            }
        }
    }

    for r in &lhs[i..] {
        out.push(r.to_owned_rule());
    }
    for r in &rhs[j..] {
        out.push(r.to_owned_rule());
    }
    out
}

/// O(L + R) two-pointer merge directly over two canonically sorted token rule slices.
fn merge_canonical_tokens<S1: Storage, S2: Storage>(
    lhs: &[TokenRule<S1>],
    rhs: &[TokenRule<S2>],
) -> Vec<TokenRule<OwnedStorage>> {
    type TokenPayload = (TokenRef<OwnedStorage>, TokenExpr<OwnedStorage>);
    let replace_token = |_prev: &TokenPayload, next: &TokenPayload| next.clone();

    let mut out = Vec::with_capacity(lhs.len() + rhs.len());
    let mut i = 0usize;
    let mut j = 0usize;

    while i < lhs.len() && j < rhs.len() {
        let ord = cmp_predicates(&lhs[i].predicate, &rhs[j].predicate)
            .then_with(|| lhs[i].token.id.cmp(&rhs[j].token.id));
        match ord {
            Ordering::Less => {
                let end = token_group_end(lhs, i);
                for t in &lhs[i..end] {
                    out.push(t.to_owned_rule());
                }
                i = end;
            }
            Ordering::Greater => {
                let end = token_group_end(rhs, j);
                for t in &rhs[j..end] {
                    out.push(t.to_owned_rule());
                }
                j = end;
            }
            Ordering::Equal => {
                let i_end = token_group_end(lhs, i);
                let j_end = token_group_end(rhs, j);
                let predicate = lhs[i].predicate.to_owned_predicate();
                let mut pair = DirPair::new();
                for t in &lhs[i..i_end] {
                    pair.insert_with(
                        t.dir,
                        (t.token.to_owned_ref(), t.value.to_owned_expr()),
                        t.tier,
                        PropertyOrder(0),
                        replace_token,
                    );
                }
                for t in &rhs[j..j_end] {
                    pair.insert_with(
                        t.dir,
                        (t.token.to_owned_ref(), t.value.to_owned_expr()),
                        t.tier,
                        PropertyOrder(0),
                        replace_token,
                    );
                }
                pair.emit_canonical(|dir, (token, value), tier, _| {
                    out.push(TokenRule {
                        predicate: predicate.clone(),
                        dir,
                        token,
                        tier,
                        value,
                    });
                });
                i = i_end;
                j = j_end;
            }
        }
    }

    for t in &lhs[i..] {
        out.push(t.to_owned_rule());
    }
    for t in &rhs[j..] {
        out.push(t.to_owned_rule());
    }
    out
}

fn merge_canonical_specs<S1: Storage, S2: Storage>(
    lhs: &StyleSpecData<S1>,
    rhs: &StyleSpecData<S2>,
) -> OwnedStyleSpec {
    let rules = merge_canonical_rules(lhs.rules.as_ref(), rhs.rules.as_ref());
    let tokens = merge_canonical_tokens(lhs.tokens.as_ref(), rhs.tokens.as_ref());
    let markers = SelectorMarkers::union_borrowed(&lhs.markers, &rhs.markers);
    OwnedStyleSpec::from_canonical(rules, tokens, markers)
}

/// O(N log N) canonicalization for an unsorted list of rules in lexical (right-biased) order.
fn canonicalize_unsorted_rules(rules: &[Rule<OwnedStorage>]) -> Vec<Rule<OwnedStorage>> {
    if rules.is_empty() {
        return Vec::new();
    }
    let mut order_idx: Vec<usize> = (0..rules.len()).collect();
    order_idx.sort_by(|&a, &b| {
        rules[a]
            .predicate
            .cmp(&rules[b].predicate)
            .then_with(|| rules[a].prop.cmp(&rules[b].prop))
            .then_with(|| a.cmp(&b))
    });

    let mut out = Vec::with_capacity(rules.len());
    let mut pos = 0usize;
    while pos < order_idx.len() {
        let first = &rules[order_idx[pos]];
        let mut end = pos + 1;
        while end < order_idx.len() {
            let cur = &rules[order_idx[end]];
            if cur.prop == first.prop && cur.predicate == first.predicate {
                end += 1;
            } else {
                break;
            }
        }
        if end - pos == 1 {
            out.push(first.clone());
        } else {
            let mut pair = DirPair::new();
            for &idx in &order_idx[pos..end] {
                let r = &rules[idx];
                pair.insert_with(
                    r.dir,
                    r.value.clone(),
                    r.tier,
                    r.order,
                    compose_prop_values,
                );
            }
            let predicate = first.predicate.clone();
            let prop = first.prop;
            pair.emit_canonical(|dir, value, tier, order| {
                out.push(Rule {
                    predicate: predicate.clone(),
                    dir,
                    prop,
                    tier,
                    order,
                    value,
                });
            });
        }
        pos = end;
    }
    out
}

/// O(N log N) canonicalization for an unsorted list of token rules in lexical (right-biased) order.
fn canonicalize_unsorted_tokens(tokens: &[TokenRule<OwnedStorage>]) -> Vec<TokenRule<OwnedStorage>> {
    if tokens.is_empty() {
        return Vec::new();
    }
    type TokenPayload = (TokenRef<OwnedStorage>, TokenExpr<OwnedStorage>);
    let replace_token = |_prev: &TokenPayload, next: &TokenPayload| next.clone();

    let mut order_idx: Vec<usize> = (0..tokens.len()).collect();
    order_idx.sort_by(|&a, &b| {
        tokens[a]
            .predicate
            .cmp(&tokens[b].predicate)
            .then_with(|| tokens[a].token.id.cmp(&tokens[b].token.id))
            .then_with(|| a.cmp(&b))
    });

    let mut out = Vec::with_capacity(tokens.len());
    let mut pos = 0usize;
    while pos < order_idx.len() {
        let first = &tokens[order_idx[pos]];
        let mut end = pos + 1;
        while end < order_idx.len() {
            let cur = &tokens[order_idx[end]];
            if cur.token.id == first.token.id && cur.predicate == first.predicate {
                end += 1;
            } else {
                break;
            }
        }
        if end - pos == 1 {
            out.push(first.clone());
        } else {
            let mut pair = DirPair::new();
            for &idx in &order_idx[pos..end] {
                let t = &tokens[idx];
                pair.insert_with(
                    t.dir,
                    (t.token.clone(), t.value.clone()),
                    t.tier,
                    PropertyOrder(0),
                    replace_token,
                );
            }
            let predicate = first.predicate.clone();
            pair.emit_canonical(|dir, (token, value), tier, _| {
                out.push(TokenRule {
                    predicate: predicate.clone(),
                    dir,
                    token,
                    tier,
                    value,
                });
            });
        }
        pos = end;
    }
    out
}

/// Uncanonicalized declaration emitted while parsing a single `tw!("...")` literal,
/// carrying its Tailwind CSS v4 `@layer utilities` [`PropertyOrder`].
#[derive(Debug, Clone, PartialEq)]
pub struct RawTwRule {
    pub predicate: Predicate<OwnedStorage>,
    pub dir: DirMask,
    pub prop: PropId,
    pub tier: IntraTier,
    pub order: PropertyOrder,
    pub value: PropValue<OwnedStorage>,
}

impl RawTwRule {
    #[inline]
    pub fn base(value: PropValue<OwnedStorage>, order: PropertyOrder) -> Self {
        let prop = value.prop_id();
        Self {
            predicate: Predicate::base(),
            dir: DirMask::Both,
            prop,
            tier: IntraTier::Normal,
            order,
            value,
        }
    }
}

/// Canonicalizes a raw intra-`tw!("...")` declaration list using Tailwind CSS v4
/// `@layer utilities` [`PropertyOrder`] and intra-string `!important` precedence.
///
/// For example, `tw!("px-4 p-6")` places `px-4` (`PADDING_AXIS = 101`) ahead of `p-6`
/// (`PADDING_ALL = 100`) on left/right while keeping `p-6` on top/bottom (`[24, 16, 24, 16]`).
pub fn canonicalize_intra_tw(
    mut raw_rules: Vec<RawTwRule>,
    mut raw_tokens: Vec<TokenRule<OwnedStorage>>,
    markers: SelectorMarkers<OwnedStorage>,
) -> OwnedStyleSpec {
    // Stable sort by `(tier, order)` so higher Tailwind v4 PropertyOrder (and `!important`)
    // is applied later and wins over lower-order shorthands, while equal-order utilities
    // preserve authored source order.
    raw_rules.sort_by_key(|r| (r.tier, r.order));

    let ordered_rules: Vec<Rule<OwnedStorage>> = raw_rules
        .into_iter()
        .map(|r| Rule {
            predicate: r.predicate,
            dir: r.dir,
            prop: r.prop,
            tier: r.tier,
            order: r.order,
            value: r.value,
        })
        .collect();

    raw_tokens.sort_by_key(|t| t.tier);
    let canonical_rules = canonicalize_unsorted_rules(&ordered_rules);
    let canonical_tokens = canonicalize_unsorted_tokens(&raw_tokens);
    OwnedStyleSpec::from_canonical(canonical_rules, canonical_tokens, markers)
}

/// Canonicalizes an arbitrary list of [`Rule<OwnedStorage>`] / [`TokenRule<OwnedStorage>`]
/// in lexical order (right-biased) into a canonical [`OwnedStyleSpec`].
pub fn canonicalize_rules(
    rules: &[Rule<OwnedStorage>],
    tokens: &[TokenRule<OwnedStorage>],
    markers: SelectorMarkers<OwnedStorage>,
) -> OwnedStyleSpec {
    OwnedStyleSpec::from_canonical(
        canonicalize_unsorted_rules(rules),
        canonicalize_unsorted_tokens(tokens),
        markers,
    )
}

// ============================================================================
// K-Way Direct Merge Helpers for `StyleSpec::merge_many` & `cn![]`
// ============================================================================

#[inline]
fn spec_rule_len(spec: &StyleSpec) -> usize {
    match spec {
        StyleSpec::Static(s) => s.rules.len(),
        StyleSpec::Owned(o) => o.rules.len(),
    }
}

#[inline]
fn spec_token_len(spec: &StyleSpec) -> usize {
    match spec {
        StyleSpec::Static(s) => s.tokens.len(),
        StyleSpec::Owned(o) => o.tokens.len(),
    }
}

#[inline]
fn cmp_spec_rule_key(a: &StyleSpec, ia: usize, b: &StyleSpec, ib: usize) -> Ordering {
    match (a, b) {
        (StyleSpec::Static(sa), StyleSpec::Static(sb)) => {
            cmp_predicates(&sa.rules[ia].predicate, &sb.rules[ib].predicate)
                .then_with(|| sa.rules[ia].prop.cmp(&sb.rules[ib].prop))
        }
        (StyleSpec::Static(sa), StyleSpec::Owned(sb)) => {
            cmp_predicates(&sa.rules[ia].predicate, &sb.rules[ib].predicate)
                .then_with(|| sa.rules[ia].prop.cmp(&sb.rules[ib].prop))
        }
        (StyleSpec::Owned(sa), StyleSpec::Static(sb)) => {
            cmp_predicates(&sa.rules[ia].predicate, &sb.rules[ib].predicate)
                .then_with(|| sa.rules[ia].prop.cmp(&sb.rules[ib].prop))
        }
        (StyleSpec::Owned(sa), StyleSpec::Owned(sb)) => {
            cmp_predicates(&sa.rules[ia].predicate, &sb.rules[ib].predicate)
                .then_with(|| sa.rules[ia].prop.cmp(&sb.rules[ib].prop))
        }
    }
}

#[inline]
fn cmp_spec_token_key(a: &StyleSpec, ia: usize, b: &StyleSpec, ib: usize) -> Ordering {
    match (a, b) {
        (StyleSpec::Static(sa), StyleSpec::Static(sb)) => {
            cmp_predicates(&sa.tokens[ia].predicate, &sb.tokens[ib].predicate)
                .then_with(|| sa.tokens[ia].token.id.cmp(&sb.tokens[ib].token.id))
        }
        (StyleSpec::Static(sa), StyleSpec::Owned(sb)) => {
            cmp_predicates(&sa.tokens[ia].predicate, &sb.tokens[ib].predicate)
                .then_with(|| sa.tokens[ia].token.id.cmp(&sb.tokens[ib].token.id))
        }
        (StyleSpec::Owned(sa), StyleSpec::Static(sb)) => {
            cmp_predicates(&sa.tokens[ia].predicate, &sb.tokens[ib].predicate)
                .then_with(|| sa.tokens[ia].token.id.cmp(&sb.tokens[ib].token.id))
        }
        (StyleSpec::Owned(sa), StyleSpec::Owned(sb)) => {
            cmp_predicates(&sa.tokens[ia].predicate, &sb.tokens[ib].predicate)
                .then_with(|| sa.tokens[ia].token.id.cmp(&sb.tokens[ib].token.id))
        }
    }
}

fn kway_merge_specs(specs: &[&StyleSpec]) -> OwnedStyleSpec {
    let total_rules: usize = specs.iter().map(|s| spec_rule_len(s)).sum();
    let total_tokens: usize = specs.iter().map(|s| spec_token_len(s)).sum();

    // 1. Single-pass k-way merge of canonically sorted rule slices.
    let mut out_rules = Vec::with_capacity(total_rules);
    let mut cursors = vec![0usize; specs.len()];
    loop {
        let mut min_k: Option<usize> = None;
        for (k, spec) in specs.iter().enumerate() {
            if cursors[k] >= spec_rule_len(spec) {
                continue;
            }
            match min_k {
                None => min_k = Some(k),
                Some(mk) => {
                    if cmp_spec_rule_key(spec, cursors[k], specs[mk], cursors[mk])
                        == Ordering::Less
                    {
                        min_k = Some(k);
                    }
                }
            }
        }
        let Some(first_k) = min_k else {
            break;
        };

        // Count how many specs share this minimum `(predicate, prop)` key.
        let mut match_count = 0usize;
        for (k, spec) in specs.iter().enumerate() {
            if cursors[k] < spec_rule_len(spec)
                && cmp_spec_rule_key(spec, cursors[k], specs[first_k], cursors[first_k])
                    == Ordering::Equal
            {
                match_count += 1;
            }
        }

        if match_count == 1 {
            // Fast path: unique key in one spec, copy group directly without DirPair.
            let idx = cursors[first_k];
            match specs[first_k] {
                StyleSpec::Static(s) => {
                    let end = rule_group_end(s.rules, idx);
                    for r in &s.rules[idx..end] {
                        out_rules.push(r.to_owned_rule());
                    }
                    cursors[first_k] = end;
                }
                StyleSpec::Owned(o) => {
                    let end = rule_group_end(&o.rules, idx);
                    for r in &o.rules[idx..end] {
                        out_rules.push(r.clone());
                    }
                    cursors[first_k] = end;
                }
            }
        } else {
            let (predicate, prop) = match specs[first_k] {
                StyleSpec::Static(s) => (
                    s.rules[cursors[first_k]].predicate.to_owned_predicate(),
                    s.rules[cursors[first_k]].prop,
                ),
                StyleSpec::Owned(o) => (
                    o.rules[cursors[first_k]].predicate.clone(),
                    o.rules[cursors[first_k]].prop,
                ),
            };
            let mut pair = DirPair::new();
            for (k, spec) in specs.iter().enumerate() {
                let idx = cursors[k];
                if idx >= spec_rule_len(spec) {
                    continue;
                }
                let eq = match spec {
                    StyleSpec::Static(s) => {
                        s.rules[idx].prop == prop
                            && cmp_predicates(&s.rules[idx].predicate, &predicate)
                                == Ordering::Equal
                    }
                    StyleSpec::Owned(o) => {
                        o.rules[idx].prop == prop && o.rules[idx].predicate == predicate
                    }
                };
                if !eq {
                    continue;
                }
                match spec {
                    StyleSpec::Static(s) => {
                        let end = rule_group_end(s.rules, idx);
                        for r in &s.rules[idx..end] {
                            pair.insert_with(
                                r.dir,
                                r.value.to_owned_value(),
                                r.tier,
                                r.order,
                                compose_prop_values,
                            );
                        }
                        cursors[k] = end;
                    }
                    StyleSpec::Owned(o) => {
                        let end = rule_group_end(&o.rules, idx);
                        for r in &o.rules[idx..end] {
                            pair.insert_with(
                                r.dir,
                                r.value.clone(),
                                r.tier,
                                r.order,
                                compose_prop_values,
                            );
                        }
                        cursors[k] = end;
                    }
                }
            }
            pair.emit_canonical(|dir, value, tier, order| {
                out_rules.push(Rule {
                    predicate: predicate.clone(),
                    dir,
                    prop,
                    tier,
                    order,
                    value,
                });
            });
        }
    }

    // 2. Single-pass k-way merge of canonically sorted token slices.
    let mut out_tokens = Vec::with_capacity(total_tokens);
    if total_tokens > 0 {
        type TokenPayload = (TokenRef<OwnedStorage>, TokenExpr<OwnedStorage>);
        let replace_token = |_prev: &TokenPayload, next: &TokenPayload| next.clone();
        cursors.fill(0);
        loop {
            let mut min_k: Option<usize> = None;
            for (k, spec) in specs.iter().enumerate() {
                if cursors[k] >= spec_token_len(spec) {
                    continue;
                }
                match min_k {
                    None => min_k = Some(k),
                    Some(mk) => {
                        if cmp_spec_token_key(spec, cursors[k], specs[mk], cursors[mk])
                            == Ordering::Less
                        {
                            min_k = Some(k);
                        }
                    }
                }
            }
            let Some(first_k) = min_k else {
                break;
            };
            let (predicate, tid) = match specs[first_k] {
                StyleSpec::Static(s) => (
                    s.tokens[cursors[first_k]].predicate.to_owned_predicate(),
                    s.tokens[cursors[first_k]].token.id,
                ),
                StyleSpec::Owned(o) => (
                    o.tokens[cursors[first_k]].predicate.clone(),
                    o.tokens[cursors[first_k]].token.id,
                ),
            };
            let mut pair = DirPair::new();
            for (k, spec) in specs.iter().enumerate() {
                let idx = cursors[k];
                if idx >= spec_token_len(spec) {
                    continue;
                }
                let eq = match spec {
                    StyleSpec::Static(s) => {
                        s.tokens[idx].token.id == tid
                            && cmp_predicates(&s.tokens[idx].predicate, &predicate)
                                == Ordering::Equal
                    }
                    StyleSpec::Owned(o) => {
                        o.tokens[idx].token.id == tid && o.tokens[idx].predicate == predicate
                    }
                };
                if !eq {
                    continue;
                }
                match spec {
                    StyleSpec::Static(s) => {
                        let end = token_group_end(s.tokens, idx);
                        for t in &s.tokens[idx..end] {
                            pair.insert_with(
                                t.dir,
                                (t.token.to_owned_ref(), t.value.to_owned_expr()),
                                t.tier,
                                PropertyOrder(0),
                                replace_token,
                            );
                        }
                        cursors[k] = end;
                    }
                    StyleSpec::Owned(o) => {
                        let end = token_group_end(&o.tokens, idx);
                        for t in &o.tokens[idx..end] {
                            pair.insert_with(
                                t.dir,
                                (t.token.clone(), t.value.clone()),
                                t.tier,
                                PropertyOrder(0),
                                replace_token,
                            );
                        }
                        cursors[k] = end;
                    }
                }
            }
            pair.emit_canonical(|dir, (token, value), tier, _| {
                out_tokens.push(TokenRule {
                    predicate: predicate.clone(),
                    dir,
                    token,
                    tier,
                    value,
                });
            });
        }
    }

    // 3. Union markers across all specs directly.
    let mut markers = SelectorMarkers::empty();
    for spec in specs {
        markers = match spec {
            StyleSpec::Static(s) => SelectorMarkers::union_borrowed(&markers, &s.markers),
            StyleSpec::Owned(o) => SelectorMarkers::union_borrowed(&markers, &o.markers),
        };
    }

    OwnedStyleSpec::from_canonical(out_rules, out_tokens, markers)
}

impl StyleSpec {
    /// True algebraic monoid composition: pointwise right-biased union on `(Predicate, Direction, PropId)`
    /// with Reset-Barrier / Product composition on all 6 composable slot families.
    ///
    /// Satisfies Identity, Associativity, Idempotency, and Congruence unconditionally.
    /// Executes in `O(L + R)` time directly over borrowed static or owned rule slices without
    /// temporary `to_owned_arc()` allocations.
    pub fn with(&self, other: impl Into<StyleSpec>) -> StyleSpec {
        let other = other.into();
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self.clone();
        }
        let lhs_rtl = self
            .predicate_flags()
            .contains(PredicateFlags::RTL_RESOLVED);
        let rhs_rtl = other
            .predicate_flags()
            .contains(PredicateFlags::RTL_RESOLVED);
        if lhs_rtl || rhs_rtl {
            let mut l = self.clone();
            let mut r = other;
            if !lhs_rtl {
                l.flip_logical_for_rtl();
            }
            if !rhs_rtl {
                r.flip_logical_for_rtl();
            }
            let mut owned = match (&l, &r) {
                (StyleSpec::Static(ls), StyleSpec::Static(rs)) => merge_canonical_specs(ls, rs),
                (StyleSpec::Static(ls), StyleSpec::Owned(rs)) => merge_canonical_specs(ls, rs),
                (StyleSpec::Owned(ls), StyleSpec::Static(rs)) => merge_canonical_specs(ls, rs),
                (StyleSpec::Owned(ls), StyleSpec::Owned(rs)) => merge_canonical_specs(ls, rs),
            };
            owned.predicate_flags = owned.predicate_flags.union(PredicateFlags::RTL_RESOLVED);
            return StyleSpec::from(owned);
        }
        let owned = match (self, &other) {
            (StyleSpec::Static(ls), StyleSpec::Static(rs)) => merge_canonical_specs(ls, rs),
            (StyleSpec::Static(ls), StyleSpec::Owned(rs)) => merge_canonical_specs(ls, rs),
            (StyleSpec::Owned(ls), StyleSpec::Static(rs)) => merge_canonical_specs(ls, rs),
            (StyleSpec::Owned(ls), StyleSpec::Owned(rs)) => merge_canonical_specs(ls, rs),
        };
        StyleSpec::from(owned)
    }

    /// N-ary right-biased monoid merge avoiding `N - 1` throwaway intermediate [`OwnedStyleSpec`]
    /// allocations (used directly by `cn![...]`).
    pub fn merge_many(specs: &[StyleSpec]) -> StyleSpec {
        let non_empty: Vec<&StyleSpec> = specs.iter().filter(|s| !s.is_empty()).collect();
        match non_empty.as_slice() {
            [] => StyleSpec::EMPTY,
            [single] => (*single).clone(),
            [a, b] => (*a).with((*b).clone()),
            many => {
                let any_rtl = many
                    .iter()
                    .any(|s| s.predicate_flags().contains(PredicateFlags::RTL_RESOLVED));
                if any_rtl {
                    let aligned: Vec<StyleSpec> = many
                        .iter()
                        .map(|s| {
                            let mut owned = (*s).clone();
                            if !owned
                                .predicate_flags()
                                .contains(PredicateFlags::RTL_RESOLVED)
                            {
                                owned.flip_logical_for_rtl();
                            }
                            owned
                        })
                        .collect();
                    let refs: Vec<&StyleSpec> = aligned.iter().collect();
                    let mut owned = kway_merge_specs(&refs);
                    owned.predicate_flags =
                        owned.predicate_flags.union(PredicateFlags::RTL_RESOLVED);
                    StyleSpec::from(owned)
                } else {
                    StyleSpec::from(kway_merge_specs(many))
                }
            }
        }
    }

    /// N-ary merge over optional [`StyleSpec`] slots (stack-friendly backend for `cn![...]`).
    pub fn merge_many_opt(specs: &[Option<StyleSpec>]) -> StyleSpec {
        let non_empty: Vec<&StyleSpec> = specs
            .iter()
            .filter_map(Option::as_ref)
            .filter(|s| !s.is_empty())
            .collect();
        match non_empty.as_slice() {
            [] => StyleSpec::EMPTY,
            [single] => (*single).clone(),
            [a, b] => (*a).with((*b).clone()),
            many => {
                let any_rtl = many
                    .iter()
                    .any(|s| s.predicate_flags().contains(PredicateFlags::RTL_RESOLVED));
                if any_rtl {
                    let aligned: Vec<StyleSpec> = many
                        .iter()
                        .map(|s| {
                            let mut owned = (*s).clone();
                            if !owned
                                .predicate_flags()
                                .contains(PredicateFlags::RTL_RESOLVED)
                            {
                                owned.flip_logical_for_rtl();
                            }
                            owned
                        })
                        .collect();
                    let refs: Vec<&StyleSpec> = aligned.iter().collect();
                    let mut owned = kway_merge_specs(&refs);
                    owned.predicate_flags =
                        owned.predicate_flags.union(PredicateFlags::RTL_RESOLVED);
                    StyleSpec::from(owned)
                } else {
                    StyleSpec::from(kway_merge_specs(many))
                }
            }
        }
    }

    /// Explicit caller-override combinator replacing CSS `!important` wars:
    /// - For any base rule in `other`, strips colliding properties/slots across ALL predicates
    ///   in `self` (performing per-slot stripping on slot-packed families so e.g.
    ///   `tw!("shadow-lg").with_override(tw!("shadow-red-500"))` keeps `shadow-lg` tinted red
    ///   and `tw!("blur-sm hover:brightness-125").with_override(tw!("contrast-110"))` preserves
    ///   `blur-sm` and `hover:brightness-125`).
    /// - For any conditional rule in `other` (e.g. `hover:p-8`), strips colliding same-predicate
    ///   rules in `self` (including `hover:p-4!`) and demotes lower-specificity `!important` on
    ///   the same property so the conditional override takes effect cleanly.
    /// - Preserves `RTL_RESOLVED` alignment identically to [`Self::with`].
    pub fn with_override(&self, other: impl Into<StyleSpec>) -> StyleSpec {
        let other = other.into();
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self.clone();
        }

        let lhs_rtl = self
            .predicate_flags()
            .contains(PredicateFlags::RTL_RESOLVED);
        let rhs_rtl = other
            .predicate_flags()
            .contains(PredicateFlags::RTL_RESOLVED);
        let any_rtl = lhs_rtl || rhs_rtl;

        let mut l_spec = self.clone();
        let mut r_spec = other;
        if any_rtl {
            if !lhs_rtl {
                l_spec.flip_logical_for_rtl();
            }
            if !rhs_rtl {
                r_spec.flip_logical_for_rtl();
            }
        }

        let lhs = l_spec.to_owned_arc();
        let rhs = r_spec.to_owned_arc();

        let strip_rule_for_dir =
            |l_rule: &Rule<OwnedStorage>, dir: DirMask| -> Option<(IntraTier, PropValue<OwnedStorage>)> {
                let mut cur_val = l_rule.value.clone();
                let mut cur_tier = l_rule.tier;

                for r_rule in rhs.rules.iter() {
                    if r_rule.prop != l_rule.prop || (dir as u8 & r_rule.dir as u8) == 0 {
                        continue;
                    }
                    if r_rule.predicate.is_base() || l_rule.predicate == r_rule.predicate {
                        cur_val = strip_prop_value_slots(&cur_val, &r_rule.value)?;
                    } else if l_rule.predicate < r_rule.predicate
                        && cur_tier == IntraTier::Important
                    {
                        // Demote lower-specificity `!important` so caller's conditional override wins.
                        cur_tier = IntraTier::Normal;
                    }
                }
                Some((cur_tier, cur_val))
            };

        let mut stripped_rules: Vec<Rule<OwnedStorage>> = Vec::with_capacity(lhs.rules.len());
        for l_rule in lhs.rules.iter() {
            if l_rule.dir == DirMask::Both {
                let ltr = strip_rule_for_dir(l_rule, DirMask::Ltr);
                let rtl = strip_rule_for_dir(l_rule, DirMask::Rtl);
                if ltr == rtl {
                    if let Some((tier, value)) = ltr {
                        stripped_rules.push(Rule {
                            predicate: l_rule.predicate.clone(),
                            dir: DirMask::Both,
                            prop: l_rule.prop,
                            tier,
                            order: l_rule.order,
                            value,
                        });
                    }
                } else {
                    if let Some((tier, value)) = ltr {
                        stripped_rules.push(Rule {
                            predicate: l_rule.predicate.clone(),
                            dir: DirMask::Ltr,
                            prop: l_rule.prop,
                            tier,
                            order: l_rule.order,
                            value,
                        });
                    }
                    if let Some((tier, value)) = rtl {
                        stripped_rules.push(Rule {
                            predicate: l_rule.predicate.clone(),
                            dir: DirMask::Rtl,
                            prop: l_rule.prop,
                            tier,
                            order: l_rule.order,
                            value,
                        });
                    }
                }
            } else if let Some((tier, value)) = strip_rule_for_dir(l_rule, l_rule.dir) {
                stripped_rules.push(Rule {
                    predicate: l_rule.predicate.clone(),
                    dir: l_rule.dir,
                    prop: l_rule.prop,
                    tier,
                    order: l_rule.order,
                    value,
                });
            }
        }

        let strip_token_for_dir =
            |lt: &TokenRule<OwnedStorage>, dir: DirMask| -> Option<IntraTier> {
                let mut cur_tier = lt.tier;
                for rt in rhs.tokens.iter() {
                    if rt.token.id != lt.token.id || (dir as u8 & rt.dir as u8) == 0 {
                        continue;
                    }
                    if rt.predicate.is_base() || rt.predicate == lt.predicate {
                        return None;
                    } else if lt.predicate < rt.predicate && cur_tier == IntraTier::Important {
                        // Demote lower-specificity `!important` so caller's conditional override wins.
                        cur_tier = IntraTier::Normal;
                    }
                }
                Some(cur_tier)
            };

        let mut stripped_tokens: Vec<TokenRule<OwnedStorage>> =
            Vec::with_capacity(lhs.tokens.len());
        for lt in lhs.tokens.iter() {
            if lt.dir == DirMask::Both {
                let ltr = strip_token_for_dir(lt, DirMask::Ltr);
                let rtl = strip_token_for_dir(lt, DirMask::Rtl);
                if ltr == rtl {
                    if let Some(tier) = ltr {
                        let mut kept = lt.clone();
                        kept.tier = tier;
                        stripped_tokens.push(kept);
                    }
                } else {
                    if let Some(tier) = ltr {
                        let mut narrowed = lt.clone();
                        narrowed.dir = DirMask::Ltr;
                        narrowed.tier = tier;
                        stripped_tokens.push(narrowed);
                    }
                    if let Some(tier) = rtl {
                        let mut narrowed = lt.clone();
                        narrowed.dir = DirMask::Rtl;
                        narrowed.tier = tier;
                        stripped_tokens.push(narrowed);
                    }
                }
            } else if let Some(tier) = strip_token_for_dir(lt, lt.dir) {
                let mut kept = lt.clone();
                kept.tier = tier;
                stripped_tokens.push(kept);
            }
        }

        let rules = merge_canonical_rules(&stripped_rules, &rhs.rules);
        let tokens = merge_canonical_tokens(&stripped_tokens, &rhs.tokens);
        let markers = SelectorMarkers::union_borrowed(&lhs.markers, &rhs.markers);
        let mut owned = OwnedStyleSpec::from_canonical(rules, tokens, markers);
        if any_rtl {
            owned.predicate_flags = owned.predicate_flags.union(PredicateFlags::RTL_RESOLVED);
        }
        StyleSpec::from(owned)
    }

    /// Opt-in raw Tailwind CSS stylesheet concatenation: re-applies Tailwind v4 `PropertyOrder`
    /// and intra-string `!important` precedence across both inputs rather than lexical
    /// right-biased monoid override.
    pub fn concat_tw_cascade(&self, other: impl Into<StyleSpec>) -> StyleSpec {
        let other = other.into();
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self.clone();
        }

        let lhs_rtl = self
            .predicate_flags()
            .contains(PredicateFlags::RTL_RESOLVED);
        let rhs_rtl = other
            .predicate_flags()
            .contains(PredicateFlags::RTL_RESOLVED);
        let any_rtl = lhs_rtl || rhs_rtl;

        let mut l_spec = self.clone();
        let mut r_spec = other;
        if any_rtl {
            if !lhs_rtl {
                l_spec.flip_logical_for_rtl();
            }
            if !rhs_rtl {
                r_spec.flip_logical_for_rtl();
            }
        }

        let lhs = l_spec.to_owned_arc();
        let rhs = r_spec.to_owned_arc();

        let mut raw = Vec::with_capacity(lhs.rules.len() + rhs.rules.len());
        for r in lhs.rules.iter().chain(rhs.rules.iter()) {
            raw.push(RawTwRule {
                predicate: r.predicate.clone(),
                dir: r.dir,
                prop: r.prop,
                tier: r.tier,
                order: r.order,
                value: r.value.clone(),
            });
        }
        let mut raw_tokens = Vec::with_capacity(lhs.tokens.len() + rhs.tokens.len());
        raw_tokens.extend(lhs.tokens.iter().cloned());
        raw_tokens.extend(rhs.tokens.iter().cloned());
        let markers = SelectorMarkers::union_borrowed(&lhs.markers, &rhs.markers);
        let mut owned = canonicalize_intra_tw(raw, raw_tokens, markers);
        if any_rtl {
            owned.predicate_flags = owned.predicate_flags.union(PredicateFlags::RTL_RESOLVED);
        }
        StyleSpec::from(owned)
    }
}
