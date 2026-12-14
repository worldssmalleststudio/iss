//! Algebraic Reset-Barrier Monoid composition for [`StyleSpec`].
//!
//! Covers all 6 slot families cleanly:
//! 1. Atomic scalar properties (right-biased replace)
//! 2. 4-edge box properties (canonical `(Predicate, DirMask, PropId)` with `Ltr`/`Rtl` split & `Both` coalescing)
//! 3. Transform channels ([`TransformDecl`] Reset-Barrier `▷` + per-axis `TransformSlots::overlay`)
//! 4. Filter & backdrop-filter chains ([`FilterDecl`] / [`BackdropFilterDecl`] Reset-Barrier `▷`)
//! 5. Multi-layer backgrounds, masks & shadows ([`BgImageDecl`], [`MaskImageDecl`], [`BoxShadowDecl`] Reset-Barrier `▷`)
//! 6. Custom token bindings ([`TokenRule`] canonical `(Predicate, DirMask, TokenId)` with `Both` coalescing)

use std::sync::Arc;

use crate::schema::{PropBitSet, PropId, PropValue};
use crate::storage::OwnedStorage;
use crate::style::spec::{
    DirMask, IntraTier, OwnedStyleSpec, Predicate, Rule, SelectorMarkers, StyleSpec, TokenRule,
};
use crate::style::PropertyOrder;
use crate::token::{TokenExpr, TokenId, TokenRef};
use crate::values::{
    BgImageDecl, BoxShadowDecl, FilterDecl, MaskImageDecl, ScrollbarColorsSpec,
    TransformDecl,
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

fn bg_slots_is_modifier_only(s: &crate::values::BgGradientSlots<OwnedStorage>) -> bool {
    s.kind.is_none()
        && s.from.is_none()
        && matches!(s.via, crate::values::ViaSlot::Unset)
        && s.to.is_none()
        && s.from_pos.is_none()
        && s.via_pos.is_none()
        && s.to_pos.is_none()
}

fn mask_slots_is_modifier_only(s: &crate::values::MaskGradientSlots<OwnedStorage>) -> bool {
    s.kind.is_none()
        && s.implicit_kind.is_none()
        && s.from.is_none()
        && s.to.is_none()
        && s.from_pos.is_none()
        && s.to_pos.is_none()
        && s.edge_stops.iter().all(Option::is_none)
}

/// Reset-Barrier binary operator `▷` on [`BgImageDecl`].
pub fn compose_bg_image_decl(
    lhs: &BgImageDecl<OwnedStorage>,
    rhs: &BgImageDecl<OwnedStorage>,
) -> BgImageDecl<OwnedStorage> {
    match (lhs, rhs) {
        (_, BgImageDecl::None) => BgImageDecl::None,
        (_, BgImageDecl::Explicit(layers)) => BgImageDecl::Explicit(Arc::clone(layers)),
        (
            BgImageDecl::Explicit(layers),
            BgImageDecl::Slots {
                slots,
                resets_prior: false,
            },
        ) if bg_slots_is_modifier_only(slots) => {
            let updated: Vec<crate::values::BgLayerSpec<OwnedStorage>> = layers
                .iter()
                .enumerate()
                .map(|(idx, l)| {
                    let mut n = l.clone();
                    if let Some(sz) = slots.size {
                        n.size = sz;
                    }
                    if let Some(ref pos) = slots.position {
                        n.position = pos.clone();
                    }
                    if let Some(rep) = slots.repeat {
                        n.repeat = rep;
                    }
                    if let Some(orig) = slots.origin {
                        n.origin = orig;
                    }
                    if let Some(cl) = slots.clip {
                        n.clip = cl;
                    }
                    if let Some(att) = slots.attachment {
                        n.attachment = att;
                    }
                    if let Some(ref bls) = slots.blend_list {
                        if !bls.is_empty() {
                            n.blend = bls[idx % bls.len()];
                        }
                    } else if let Some(bl) = slots.blend {
                        n.blend = bl;
                    }
                    n
                })
                .collect();
            BgImageDecl::Explicit(Arc::from(updated))
        }
        (BgImageDecl::None | BgImageDecl::Explicit(_), BgImageDecl::Slots { slots, .. }) => {
            BgImageDecl::Slots {
                slots: Arc::clone(slots),
                resets_prior: true,
            }
        }
        (
            BgImageDecl::Slots { .. },
            BgImageDecl::Slots {
                slots,
                resets_prior: true,
            },
        ) => BgImageDecl::Slots {
            slots: Arc::clone(slots),
            resets_prior: true,
        },
        (
            BgImageDecl::Slots {
                slots: x,
                resets_prior: rx,
            },
            BgImageDecl::Slots {
                slots: y,
                resets_prior: false,
            },
        ) => BgImageDecl::Slots {
            slots: Arc::new(x.overlay(y)),
            resets_prior: *rx,
        },
    }
}

/// Reset-Barrier binary operator `▷` on [`MaskImageDecl`].
pub fn compose_mask_image_decl(
    lhs: &MaskImageDecl<OwnedStorage>,
    rhs: &MaskImageDecl<OwnedStorage>,
) -> MaskImageDecl<OwnedStorage> {
    match (lhs, rhs) {
        (_, MaskImageDecl::None) => MaskImageDecl::None,
        (_, MaskImageDecl::Explicit(layers)) => MaskImageDecl::Explicit(Arc::clone(layers)),
        (
            MaskImageDecl::Explicit(layers),
            MaskImageDecl::Slots {
                slots,
                resets_prior: false,
            },
        ) if mask_slots_is_modifier_only(slots) => {
            let eff_mode = match slots.mode {
                Some(crate::MaskMode::MatchSource) | None => match slots.mask_type {
                    Some(crate::MaskType::Luminance) => Some(crate::MaskMode::Luminance),
                    Some(crate::MaskType::Alpha) => Some(crate::MaskMode::Alpha),
                    None => slots.mode,
                },
                other => other,
            };
            let updated: Vec<crate::values::MaskLayerSpec<OwnedStorage>> = layers
                .iter()
                .map(|l| {
                    let mut n = l.clone();
                    if let Some(m) = eff_mode {
                        n.mode = m;
                    }
                    if let Some(c) = slots.composite {
                        n.composite = c;
                    }
                    if let Some(sz) = slots.size {
                        n.size = sz;
                    }
                    if let Some(ref pos) = slots.position {
                        n.position = pos.clone();
                    }
                    if let Some(rep) = slots.repeat {
                        n.repeat = rep;
                    }
                    if let Some(orig) = slots.origin {
                        n.origin = orig;
                    }
                    if let Some(cl) = slots.clip {
                        n.clip = cl;
                    }
                    n
                })
                .collect();
            MaskImageDecl::Explicit(Arc::from(updated))
        }
        (MaskImageDecl::None | MaskImageDecl::Explicit(_), MaskImageDecl::Slots { slots, .. }) => {
            MaskImageDecl::Slots {
                slots: Arc::clone(slots),
                resets_prior: true,
            }
        }
        (
            MaskImageDecl::Slots { .. },
            MaskImageDecl::Slots {
                slots,
                resets_prior: true,
            },
        ) => MaskImageDecl::Slots {
            slots: Arc::clone(slots),
            resets_prior: true,
        },
        (
            MaskImageDecl::Slots {
                slots: x,
                resets_prior: rx,
            },
            MaskImageDecl::Slots {
                slots: y,
                resets_prior: false,
            },
        ) => MaskImageDecl::Slots {
            slots: Arc::new(x.overlay(y)),
            resets_prior: *rx,
        },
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
        (BoxShadowDecl::None, BoxShadowDecl::Slots { slots, .. }) => {
            let mut s = (**slots).clone();
            if s.outer_preset.is_none() {
                s.outer_preset = Some(crate::ShadowPreset::None);
            }
            BoxShadowDecl::Slots {
                slots: Arc::new(s),
                resets_prior: true,
            }
        }
        (BoxShadowDecl::Explicit(_), BoxShadowDecl::Slots { slots, .. }) => {
            BoxShadowDecl::Slots {
                slots: Arc::clone(slots),
                resets_prior: true,
            }
        }
        (
            BoxShadowDecl::Slots { .. },
            BoxShadowDecl::Slots {
                slots,
                resets_prior: true,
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
/// Applies the Reset-Barrier Monoid on all composable slot families and right-biased replace on
/// all atomic scalar / 4-edge box properties.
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
        (PropValue::Ring(a), PropValue::Ring(b)) => PropValue::Ring(a.overlay(b)),
        (PropValue::ScrollbarColor(a), PropValue::ScrollbarColor(b)) => {
            PropValue::ScrollbarColor(match (a, b) {
                (_, ScrollbarColorsSpec::Auto) => ScrollbarColorsSpec::Auto,
                (ScrollbarColorsSpec::Auto, ScrollbarColorsSpec::Custom { thumb, track }) => {
                    ScrollbarColorsSpec::Custom {
                        thumb: thumb.clone(),
                        track: track.clone(),
                    }
                }
                (
                    ScrollbarColorsSpec::Custom { thumb: t1, track: k1 },
                    ScrollbarColorsSpec::Custom { thumb: t2, track: k2 },
                ) => ScrollbarColorsSpec::Custom {
                    thumb: t2.clone().or_else(|| t1.clone()),
                    track: k2.clone().or_else(|| k1.clone()),
                },
            })
        }
        (PropValue::FontVariantNumeric(a), PropValue::FontVariantNumeric(b)) => {
            if *b == crate::FontVariantNumeric::NORMAL || *a == crate::FontVariantNumeric::NORMAL {
                PropValue::FontVariantNumeric(*b)
            } else {
                PropValue::FontVariantNumeric(crate::FontVariantNumeric(a.0 | b.0))
            }
        }
        (PropValue::TextDecorationLine(a), PropValue::TextDecorationLine(b)) => {
            if *b == crate::TextDecorationLine::NONE || *a == crate::TextDecorationLine::NONE {
                PropValue::TextDecorationLine(*b)
            } else {
                PropValue::TextDecorationLine(crate::TextDecorationLine(a.0 | b.0))
            }
        }
        (PropValue::TouchAction(a), PropValue::TouchAction(b)) => {
            if *b == crate::TouchAction::AUTO
                || *b == crate::TouchAction::NONE
                || *b == crate::TouchAction::MANIPULATION
                || *a == crate::TouchAction::AUTO
                || *a == crate::TouchAction::NONE
                || *a == crate::TouchAction::MANIPULATION
            {
                PropValue::TouchAction(*b)
            } else {
                PropValue::TouchAction(crate::TouchAction(a.0 | b.0))
            }
        }
        (_, r) => r.clone(),
    }
}

/// Directional slot pair `(ltr, rtl)` for one `(Predicate, PropId)` key.
struct DirPair<T> {
    ltr: Option<(T, IntraTier)>,
    rtl: Option<(T, IntraTier)>,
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
    fn insert_with<F>(&mut self, dir: DirMask, val: T, tier: IntraTier, compose: F)
    where
        F: Fn(&T, &T) -> T,
    {
        if dir.has_ltr() {
            self.ltr = Some(match &self.ltr {
                Some((prev, prev_tier)) if *prev_tier == IntraTier::Important && tier == IntraTier::Normal => {
                    (compose(&val, prev), *prev_tier)
                }
                Some((prev, prev_tier)) if *prev_tier == IntraTier::Normal && tier == IntraTier::Important => {
                    (compose(prev, &val), tier)
                }
                Some((prev, _)) => (compose(prev, &val), tier),
                None => (val.clone(), tier),
            });
        }
        if dir.has_rtl() {
            self.rtl = Some(match &self.rtl {
                Some((prev, prev_tier)) if *prev_tier == IntraTier::Important && tier == IntraTier::Normal => {
                    (compose(&val, prev), *prev_tier)
                }
                Some((prev, prev_tier)) if *prev_tier == IntraTier::Normal && tier == IntraTier::Important => {
                    (compose(prev, &val), tier)
                }
                Some((prev, _)) => (compose(prev, &val), tier),
                None => (val, tier),
            });
        }
    }

    /// Emits canonical disjoint `DirMask` entries, coalescing equal `Ltr` and `Rtl` into `Both`.
    fn emit_canonical<F>(self, mut push: F)
    where
        F: FnMut(DirMask, T, IntraTier),
    {
        match (self.ltr, self.rtl) {
            (Some((vl, tl)), Some((vr, tr))) if vl == vr && tl == tr => {
                push(DirMask::Both, vl, tl);
            }
            (ltr, rtl) => {
                if let Some((vl, tl)) = ltr {
                    push(DirMask::Ltr, vl, tl);
                }
                if let Some((vr, tr)) = rtl {
                    push(DirMask::Rtl, vr, tr);
                }
            }
        }
    }
}

fn merge_rules(
    lhs: &[Rule<OwnedStorage>],
    rhs: &[Rule<OwnedStorage>],
) -> Vec<Rule<OwnedStorage>> {
    // Collect distinct `(Predicate, PropId)` groups in canonical sorted order.
    let mut groups: Vec<(Predicate<OwnedStorage>, PropId, DirPair<PropValue<OwnedStorage>>)> =
        Vec::with_capacity(lhs.len() + rhs.len());

    let mut apply_rule = |r: &Rule<OwnedStorage>| {
        let key = (&r.predicate, r.prop);
        match groups.binary_search_by(|(p, id, _)| p.cmp(key.0).then_with(|| id.cmp(&key.1))) {
            Ok(idx) => {
                groups[idx].2.insert_with(
                    r.dir,
                    r.value.clone(),
                    r.tier,
                    compose_prop_values,
                );
            }
            Err(idx) => {
                let mut pair = DirPair::new();
                pair.insert_with(r.dir, r.value.clone(), r.tier, compose_prop_values);
                groups.insert(idx, (r.predicate.clone(), r.prop, pair));
            }
        }
    };

    for r in lhs {
        apply_rule(r);
    }
    for r in rhs {
        apply_rule(r);
    }

    let mut out = Vec::with_capacity(groups.len());
    for (predicate, prop, pair) in groups {
        pair.emit_canonical(|dir, value, tier| {
            out.push(Rule {
                predicate: predicate.clone(),
                dir,
                prop,
                tier,
                value,
            });
        });
    }
    out
}

fn merge_tokens(
    lhs: &[TokenRule<OwnedStorage>],
    rhs: &[TokenRule<OwnedStorage>],
) -> Vec<TokenRule<OwnedStorage>> {
    type TokenPayload = (TokenRef<OwnedStorage>, TokenExpr<OwnedStorage>);
    let mut groups: Vec<(Predicate<OwnedStorage>, TokenId, DirPair<TokenPayload>)> =
        Vec::with_capacity(lhs.len() + rhs.len());

    let replace_token = |_prev: &TokenPayload, next: &TokenPayload| next.clone();

    let mut apply_tok = |t: &TokenRule<OwnedStorage>| {
        let key = (&t.predicate, t.token.id);
        match groups.binary_search_by(|(p, id, _)| p.cmp(key.0).then_with(|| id.cmp(&key.1))) {
            Ok(idx) => {
                groups[idx].2.insert_with(
                    t.dir,
                    (t.token.clone(), t.value.clone()),
                    t.tier,
                    replace_token,
                );
            }
            Err(idx) => {
                let mut pair = DirPair::new();
                pair.insert_with(
                    t.dir,
                    (t.token.clone(), t.value.clone()),
                    t.tier,
                    replace_token,
                );
                groups.insert(idx, (t.predicate.clone(), t.token.id, pair));
            }
        }
    };

    for t in lhs {
        apply_tok(t);
    }
    for t in rhs {
        apply_tok(t);
    }

    let mut out = Vec::with_capacity(groups.len());
    for (predicate, _id, pair) in groups {
        pair.emit_canonical(|dir, (token, value), tier| {
            out.push(TokenRule {
                predicate: predicate.clone(),
                dir,
                token,
                tier,
                value,
            });
        });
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
    raw_tokens: Vec<TokenRule<OwnedStorage>>,
    markers: SelectorMarkers<OwnedStorage>,
) -> OwnedStyleSpec {
    // Stable sort by `(tier, order)` so higher Tailwind v4 PropertyOrder (and `!important`)
    // is applied later and wins over lower-order shorthands, while equal-order utilities
    // preserve authored source order!
    raw_rules.sort_by_key(|r| (r.tier, r.order));

    let ordered_rules: Vec<Rule<OwnedStorage>> = raw_rules
        .into_iter()
        .map(|r| Rule {
            predicate: r.predicate,
            dir: r.dir,
            prop: r.prop,
            tier: r.tier,
            value: r.value,
        })
        .collect();

    let mut raw_tokens = raw_tokens;
    raw_tokens.sort_by_key(|t| t.tier);
    let canonical_rules = merge_rules(&[], &ordered_rules);
    let canonical_tokens = merge_tokens(&[], &raw_tokens);
    OwnedStyleSpec::from_canonical(canonical_rules, canonical_tokens, markers)
}

/// Canonicalizes an arbitrary list of [`Rule<OwnedStorage>`] / [`TokenRule<OwnedStorage>`]
/// in lexical order (right-biased) into a canonical [`OwnedStyleSpec`].
pub fn canonicalize_rules(
    rules: &[Rule<OwnedStorage>],
    tokens: &[TokenRule<OwnedStorage>],
    markers: SelectorMarkers<OwnedStorage>,
) -> OwnedStyleSpec {
    OwnedStyleSpec::from_canonical(merge_rules(&[], rules), merge_tokens(&[], tokens), markers)
}

impl StyleSpec {
    /// True algebraic monoid composition: pointwise right-biased union on `(Predicate, Direction, PropId)`
    /// with Reset-Barrier composition on all 6 composable slot families.
    ///
    /// Satisfies Identity, Associativity, Idempotency, and Congruence unconditionally.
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
            .contains(crate::style::spec::PredicateFlags::RTL_RESOLVED);
        let rhs_rtl = other
            .predicate_flags()
            .contains(crate::style::spec::PredicateFlags::RTL_RESOLVED);
        if lhs_rtl || rhs_rtl {
            let mut l = self.clone();
            let mut r = other;
            if !lhs_rtl {
                l.flip_logical_for_rtl();
            }
            if !rhs_rtl {
                r.flip_logical_for_rtl();
            }
            let lhs = l.to_owned_arc();
            let rhs = r.to_owned_arc();
            let rules = merge_rules(&lhs.rules, &rhs.rules);
            let tokens = merge_tokens(&lhs.tokens, &rhs.tokens);
            let markers = lhs.markers.union(&rhs.markers);
            let mut owned = OwnedStyleSpec::from_canonical(rules, tokens, markers);
            owned.predicate_flags = owned
                .predicate_flags
                .union(crate::style::spec::PredicateFlags::RTL_RESOLVED);
            return StyleSpec::from(owned);
        }
        let lhs = self.to_owned_arc();
        let rhs = other.to_owned_arc();
        let rules = merge_rules(&lhs.rules, &rhs.rules);
        let tokens = merge_tokens(&lhs.tokens, &rhs.tokens);
        let markers = lhs.markers.union(&rhs.markers);
        StyleSpec::from(OwnedStyleSpec::from_canonical(rules, tokens, markers))
    }

    /// Explicit caller-override combinator replacing CSS `!important` wars:
    /// strips ALL predicates in `self` (base, responsive, state, etc.) for any `PropId`
    /// present in `other`'s base rules (and any `TokenId` present in `other`'s base tokens),
    /// then performs `self_stripped.with(other)`.
    pub fn with_override(&self, other: impl Into<StyleSpec>) -> StyleSpec {
        let other = other.into();
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self.clone();
        }
        let lhs = self.to_owned_arc();
        let rhs = other.to_owned_arc();

        let mut base_props = PropBitSet::EMPTY;
        for r in rhs.rules.iter() {
            if r.predicate.is_base() {
                base_props.insert(r.prop);
            }
        }
        let mut base_tokens: Vec<TokenId> = Vec::new();
        for t in rhs.tokens.iter() {
            if t.predicate.is_base() && !base_tokens.contains(&t.token.id) {
                base_tokens.push(t.token.id);
            }
        }

        let stripped_rules: Vec<Rule<OwnedStorage>> = lhs
            .rules
            .iter()
            .filter(|r| !base_props.contains(r.prop))
            .cloned()
            .collect();
        let stripped_tokens: Vec<TokenRule<OwnedStorage>> = lhs
            .tokens
            .iter()
            .filter(|t| !base_tokens.contains(&t.token.id))
            .cloned()
            .collect();

        let rules = merge_rules(&stripped_rules, &rhs.rules);
        let tokens = merge_tokens(&stripped_tokens, &rhs.tokens);
        let markers = lhs.markers.union(&rhs.markers);
        StyleSpec::from(OwnedStyleSpec::from_canonical(rules, tokens, markers))
    }

    /// Opt-in raw Tailwind CSS stylesheet concatenation (re-applies Tailwind v4 `PropertyOrder`
    /// across both inputs rather than lexical right-biased monoid override).
    pub fn concat_tw_cascade(&self, other: impl Into<StyleSpec>) -> StyleSpec {
        let other = other.into();
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self.clone();
        }
        let lhs = self.to_owned_arc();
        let rhs = other.to_owned_arc();

        let mut raw = Vec::with_capacity(lhs.rules.len() + rhs.rules.len());
        for r in lhs.rules.iter().chain(rhs.rules.iter()) {
            raw.push(RawTwRule {
                predicate: r.predicate.clone(),
                dir: r.dir,
                prop: r.prop,
                tier: r.tier,
                order: r.prop.meta().order,
                value: r.value.clone(),
            });
        }
        let tokens = merge_tokens(&lhs.tokens, &rhs.tokens);
        let markers = lhs.markers.union(&rhs.markers);
        StyleSpec::from(canonicalize_intra_tw(raw, tokens, markers))
    }
}
