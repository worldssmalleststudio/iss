//! Authored composable style specification (`StyleSpec`, `StyleSpecData<S>`, `TwStyle`).
//!
//! Parameterized by GAT [`crate::storage::Storage`] so `StaticStyleSpec` lives directly in
//! `.rodata` with `!core::mem::needs_drop::<StaticStyleSpec>()` and `size_of::<TwStyle>() == 8`.

use core::cmp::Ordering;
use core::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::schema::{PropBitSet, PropId, PropValue};
use crate::storage::{OwnedStorage, StaticStorage, Storage};
use crate::style::{
    AnPlusB, AttrKind, AttrTarget, ContainerType, IssDirection, MediaPref, NodeStateFlags,
    PropertyOrder, PseudoElement, SimpleState,
};
use crate::token::{TokenExpr, TokenRef};

/// Writing-direction applicability mask.
///
/// Physical properties use [`DirMask::Both`] (1 entry). Logical properties (`ps-4`, `ms-2`,
/// `rounded-ss-lg`) expand at parse time into two physical entries: `(Ltr, physical_ltr)` and
/// `(Rtl, physical_rtl)`. Identical `Ltr` and `Rtl` entries coalesce back to `Both` during
/// canonicalization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum DirMask {
    Ltr = 0b01,
    Rtl = 0b10,
    Both = 0b11,
}

impl DirMask {
    #[inline]
    pub const fn matches(self, dir: IssDirection) -> bool {
        match dir {
            IssDirection::Ltr => (self as u8 & Self::Ltr as u8) != 0,
            IssDirection::Rtl => (self as u8 & Self::Rtl as u8) != 0,
        }
    }

    #[inline]
    pub const fn has_ltr(self) -> bool {
        (self as u8 & Self::Ltr as u8) != 0
    }

    #[inline]
    pub const fn has_rtl(self) -> bool {
        (self as u8 & Self::Rtl as u8) != 0
    }
}

/// Intra-`tw!()` priority tier stored in the map VALUE (never the map KEY).
///
/// Within a single `tw!("hover:p-4! md:p-8")`, `Important` beats `Normal` when both match.
/// Across Rust component boundaries, `a.with(b)` cleanly replaces the `(Predicate, Dir, PropId)`
/// entry without CSS `!important` wars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[repr(u8)]
pub enum IntraTier {
    #[default]
    Normal = 0,
    Important = 1,
}

/// Bitflags for `Predicate::media_flags`.
pub struct MediaFlags;

impl MediaFlags {
    pub const NONE: u8 = 0;
    pub const DARK: u8 = 1 << 0;
    pub const MOTION_REDUCE: u8 = 1 << 1;
    pub const MOTION_SAFE: u8 = 1 << 2;
    pub const CONTRAST_MORE: u8 = 1 << 3;
    pub const CONTRAST_LESS: u8 = 1 << 4;
    pub const FORCED_COLORS: u8 = 1 << 5;
    /// Internal marker preserving responsive viewport precedence across staged partial evaluation
    /// (stripped automatically once no deferred conditional rules remain).
    pub const RESOLVED_VP: u8 = 1 << 7;
}

/// Summary flags describing which predicate classes appear in a [`StyleSpecData`].
///
/// Enables O(1) fast-path evaluation when a style has only unconditional base rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct PredicateFlags(pub u16);

impl PredicateFlags {
    pub const NONE: Self = Self(0);
    pub const HAS_RESPONSIVE: Self = Self(1 << 0);
    pub const HAS_CONTAINER: Self = Self(1 << 1);
    pub const HAS_MEDIA: Self = Self(1 << 2);
    pub const HAS_STATE: Self = Self(1 << 3);
    pub const HAS_CHAIN: Self = Self(1 << 4);
    pub const HAS_DIR_SENSITIVE: Self = Self(1 << 5);
    pub const HAS_IMPORTANT: Self = Self(1 << 6);
    pub const RTL_RESOLVED: Self = Self(1 << 7);

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn is_pure_base(self) -> bool {
        (self.0 & !Self::RTL_RESOLVED.0) == 0
    }
}

/// Storage-parameterized extended selector atom inside [`Predicate::chain`].
///
/// Uses lossless `S::Str` storage for arbitrary selector identifiers and attribute matchers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectorAtom<S: Storage> {
    Structural(SimpleState),
    NthChild(AnPlusB),
    NthLastChild(AnPlusB),
    NthOfType(AnPlusB),
    NthLastOfType(AnPlusB),
    Group {
        state: SimpleState,
        name: Option<S::Str>,
    },
    GroupNot {
        state: SimpleState,
        name: Option<S::Str>,
    },
    Peer {
        state: SimpleState,
        name: Option<S::Str>,
    },
    PeerNot {
        state: SimpleState,
        name: Option<S::Str>,
    },
    DirectChild,
    AllDescendants,
    SelfState(SimpleState),
    NotState(SimpleState),
    Pseudo(PseudoElement),
    Media(MediaPref),
    ContainerMin {
        px_q: u16,
        name: Option<S::Str>,
    },
    ContainerMax {
        px_q: u16,
        name: Option<S::Str>,
    },
    HasState(SimpleState),
    NotHas(SimpleState),
    HasArbitrary(S::Str),
    InState(SimpleState),
    NotIn(SimpleState),
    InArbitrary(S::Str),
    GroupHas {
        state: SimpleState,
        name: Option<S::Str>,
    },
    GroupHasArbitrary {
        raw: S::Str,
        name: Option<S::Str>,
    },
    PeerHas {
        state: SimpleState,
        name: Option<S::Str>,
    },
    PeerHasArbitrary {
        raw: S::Str,
        name: Option<S::Str>,
    },
    NotGroup {
        state: SimpleState,
        name: Option<S::Str>,
    },
    NotPeer {
        state: SimpleState,
        name: Option<S::Str>,
    },
    NotNthChild(AnPlusB),
    NotNthLastChild(AnPlusB),
    NotNthOfType(AnPlusB),
    NotNthLastOfType(AnPlusB),
    NotArbitrary(S::Str),
    Arbitrary(S::Str),
    Attr {
        kind: AttrKind,
        target: AttrTarget,
        key: S::Str,
        value: Option<S::Str>,
        scope_name: Option<S::Str>,
    },
}

impl Copy for SelectorAtom<StaticStorage> {}

impl<S: Storage> SelectorAtom<S> {
    #[inline]
    fn discriminant_rank(&self) -> u8 {
        match self {
            Self::Structural(_) => 0,
            Self::NthChild(_) => 1,
            Self::NthLastChild(_) => 2,
            Self::NthOfType(_) => 3,
            Self::NthLastOfType(_) => 4,
            Self::Group { .. } => 5,
            Self::GroupNot { .. } => 6,
            Self::Peer { .. } => 7,
            Self::PeerNot { .. } => 8,
            Self::DirectChild => 9,
            Self::AllDescendants => 10,
            Self::SelfState(_) => 11,
            Self::NotState(_) => 12,
            Self::Pseudo(_) => 13,
            Self::Media(_) => 14,
            Self::ContainerMin { .. } => 15,
            Self::ContainerMax { .. } => 16,
            Self::HasState(_) => 17,
            Self::NotHas(_) => 18,
            Self::HasArbitrary(_) => 19,
            Self::InState(_) => 20,
            Self::NotIn(_) => 21,
            Self::InArbitrary(_) => 22,
            Self::GroupHas { .. } => 23,
            Self::GroupHasArbitrary { .. } => 24,
            Self::PeerHas { .. } => 25,
            Self::PeerHasArbitrary { .. } => 26,
            Self::NotGroup { .. } => 27,
            Self::NotPeer { .. } => 28,
            Self::NotNthChild(_) => 29,
            Self::NotNthLastChild(_) => 30,
            Self::NotNthOfType(_) => 31,
            Self::NotNthLastOfType(_) => 32,
            Self::NotArbitrary(_) => 33,
            Self::Arbitrary(_) => 34,
            Self::Attr { .. } => 35,
        }
    }

    pub fn to_owned_atom(&self) -> SelectorAtom<OwnedStorage> {
        match self {
            Self::Structural(s) => SelectorAtom::Structural(*s),
            Self::NthChild(ab) => SelectorAtom::NthChild(*ab),
            Self::NthLastChild(ab) => SelectorAtom::NthLastChild(*ab),
            Self::NthOfType(ab) => SelectorAtom::NthOfType(*ab),
            Self::NthLastOfType(ab) => SelectorAtom::NthLastOfType(*ab),
            Self::Group { state, name } => SelectorAtom::Group {
                state: *state,
                name: name.as_ref().map(|n| Arc::from(n.as_ref())),
            },
            Self::GroupNot { state, name } => SelectorAtom::GroupNot {
                state: *state,
                name: name.as_ref().map(|n| Arc::from(n.as_ref())),
            },
            Self::Peer { state, name } => SelectorAtom::Peer {
                state: *state,
                name: name.as_ref().map(|n| Arc::from(n.as_ref())),
            },
            Self::PeerNot { state, name } => SelectorAtom::PeerNot {
                state: *state,
                name: name.as_ref().map(|n| Arc::from(n.as_ref())),
            },
            Self::DirectChild => SelectorAtom::DirectChild,
            Self::AllDescendants => SelectorAtom::AllDescendants,
            Self::SelfState(s) => SelectorAtom::SelfState(*s),
            Self::NotState(s) => SelectorAtom::NotState(*s),
            Self::Pseudo(p) => SelectorAtom::Pseudo(*p),
            Self::Media(m) => SelectorAtom::Media(*m),
            Self::ContainerMin { px_q, name } => SelectorAtom::ContainerMin {
                px_q: *px_q,
                name: name.as_ref().map(|n| Arc::from(n.as_ref())),
            },
            Self::ContainerMax { px_q, name } => SelectorAtom::ContainerMax {
                px_q: *px_q,
                name: name.as_ref().map(|n| Arc::from(n.as_ref())),
            },
            Self::HasState(s) => SelectorAtom::HasState(*s),
            Self::NotHas(s) => SelectorAtom::NotHas(*s),
            Self::HasArbitrary(s) => SelectorAtom::HasArbitrary(Arc::from(s.as_ref())),
            Self::InState(s) => SelectorAtom::InState(*s),
            Self::NotIn(s) => SelectorAtom::NotIn(*s),
            Self::InArbitrary(s) => SelectorAtom::InArbitrary(Arc::from(s.as_ref())),
            Self::GroupHas { state, name } => SelectorAtom::GroupHas {
                state: *state,
                name: name.as_ref().map(|n| Arc::from(n.as_ref())),
            },
            Self::GroupHasArbitrary { raw, name } => SelectorAtom::GroupHasArbitrary {
                raw: Arc::from(raw.as_ref()),
                name: name.as_ref().map(|n| Arc::from(n.as_ref())),
            },
            Self::PeerHas { state, name } => SelectorAtom::PeerHas {
                state: *state,
                name: name.as_ref().map(|n| Arc::from(n.as_ref())),
            },
            Self::PeerHasArbitrary { raw, name } => SelectorAtom::PeerHasArbitrary {
                raw: Arc::from(raw.as_ref()),
                name: name.as_ref().map(|n| Arc::from(n.as_ref())),
            },
            Self::NotGroup { state, name } => SelectorAtom::NotGroup {
                state: *state,
                name: name.as_ref().map(|n| Arc::from(n.as_ref())),
            },
            Self::NotPeer { state, name } => SelectorAtom::NotPeer {
                state: *state,
                name: name.as_ref().map(|n| Arc::from(n.as_ref())),
            },
            Self::NotNthChild(ab) => SelectorAtom::NotNthChild(*ab),
            Self::NotNthLastChild(ab) => SelectorAtom::NotNthLastChild(*ab),
            Self::NotNthOfType(ab) => SelectorAtom::NotNthOfType(*ab),
            Self::NotNthLastOfType(ab) => SelectorAtom::NotNthLastOfType(*ab),
            Self::NotArbitrary(s) => SelectorAtom::NotArbitrary(Arc::from(s.as_ref())),
            Self::Arbitrary(s) => SelectorAtom::Arbitrary(Arc::from(s.as_ref())),
            Self::Attr {
                kind,
                target,
                key,
                value,
                scope_name,
            } => SelectorAtom::Attr {
                kind: *kind,
                target: *target,
                key: Arc::from(key.as_ref()),
                value: value.as_ref().map(|v| Arc::from(v.as_ref())),
                scope_name: scope_name.as_ref().map(|n| Arc::from(n.as_ref())),
            },
        }
    }
}

#[inline]
fn cmp_opt_str_cross<S1: Storage, S2: Storage>(
    a: &Option<S1::Str>,
    b: &Option<S2::Str>,
) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(x), Some(y)) => x.as_ref().cmp(y.as_ref()),
    }
}

/// Cross-storage total ordering over [`SelectorAtom`] (zero-alloc across `StaticStorage` and `OwnedStorage`).
pub fn cmp_selector_atoms<S1: Storage, S2: Storage>(
    a: &SelectorAtom<S1>,
    b: &SelectorAtom<S2>,
) -> Ordering {
    let ord = a.discriminant_rank().cmp(&b.discriminant_rank());
    if ord != Ordering::Equal {
        return ord;
    }
    match (a, b) {
        (SelectorAtom::Structural(a), SelectorAtom::Structural(b)) => a.cmp(b),
        (SelectorAtom::NthChild(a), SelectorAtom::NthChild(b))
        | (SelectorAtom::NthLastChild(a), SelectorAtom::NthLastChild(b))
        | (SelectorAtom::NthOfType(a), SelectorAtom::NthOfType(b))
        | (SelectorAtom::NthLastOfType(a), SelectorAtom::NthLastOfType(b)) => a.cmp(b),
        (
            SelectorAtom::Group { state: s1, name: n1 },
            SelectorAtom::Group { state: s2, name: n2 },
        )
        | (
            SelectorAtom::GroupNot { state: s1, name: n1 },
            SelectorAtom::GroupNot { state: s2, name: n2 },
        )
        | (
            SelectorAtom::Peer { state: s1, name: n1 },
            SelectorAtom::Peer { state: s2, name: n2 },
        )
        | (
            SelectorAtom::PeerNot { state: s1, name: n1 },
            SelectorAtom::PeerNot { state: s2, name: n2 },
        ) => s1
            .cmp(s2)
            .then_with(|| cmp_opt_str_cross::<S1, S2>(n1, n2)),
        (SelectorAtom::DirectChild, SelectorAtom::DirectChild)
        | (SelectorAtom::AllDescendants, SelectorAtom::AllDescendants) => Ordering::Equal,
        (SelectorAtom::SelfState(a), SelectorAtom::SelfState(b))
        | (SelectorAtom::NotState(a), SelectorAtom::NotState(b)) => a.cmp(b),
        (SelectorAtom::Pseudo(a), SelectorAtom::Pseudo(b)) => a.cmp(b),
        (SelectorAtom::Media(a), SelectorAtom::Media(b)) => a.cmp(b),
        (
            SelectorAtom::ContainerMin { px_q: p1, name: n1 },
            SelectorAtom::ContainerMin { px_q: p2, name: n2 },
        )
        | (
            SelectorAtom::ContainerMax { px_q: p1, name: n1 },
            SelectorAtom::ContainerMax { px_q: p2, name: n2 },
        ) => p1
            .cmp(p2)
            .then_with(|| cmp_opt_str_cross::<S1, S2>(n1, n2)),
        (SelectorAtom::HasState(a), SelectorAtom::HasState(b))
        | (SelectorAtom::NotHas(a), SelectorAtom::NotHas(b))
        | (SelectorAtom::InState(a), SelectorAtom::InState(b))
        | (SelectorAtom::NotIn(a), SelectorAtom::NotIn(b)) => a.cmp(b),
        (SelectorAtom::HasArbitrary(a), SelectorAtom::HasArbitrary(b))
        | (SelectorAtom::InArbitrary(a), SelectorAtom::InArbitrary(b))
        | (SelectorAtom::NotArbitrary(a), SelectorAtom::NotArbitrary(b))
        | (SelectorAtom::Arbitrary(a), SelectorAtom::Arbitrary(b)) => a.as_ref().cmp(b.as_ref()),
        (
            SelectorAtom::GroupHas { state: s1, name: n1 },
            SelectorAtom::GroupHas { state: s2, name: n2 },
        )
        | (
            SelectorAtom::PeerHas { state: s1, name: n1 },
            SelectorAtom::PeerHas { state: s2, name: n2 },
        )
        | (
            SelectorAtom::NotGroup { state: s1, name: n1 },
            SelectorAtom::NotGroup { state: s2, name: n2 },
        )
        | (
            SelectorAtom::NotPeer { state: s1, name: n1 },
            SelectorAtom::NotPeer { state: s2, name: n2 },
        ) => s1
            .cmp(s2)
            .then_with(|| cmp_opt_str_cross::<S1, S2>(n1, n2)),
        (
            SelectorAtom::GroupHasArbitrary { raw: r1, name: n1 },
            SelectorAtom::GroupHasArbitrary { raw: r2, name: n2 },
        )
        | (
            SelectorAtom::PeerHasArbitrary { raw: r1, name: n1 },
            SelectorAtom::PeerHasArbitrary { raw: r2, name: n2 },
        ) => r1
            .as_ref()
            .cmp(r2.as_ref())
            .then_with(|| cmp_opt_str_cross::<S1, S2>(n1, n2)),
        (SelectorAtom::NotNthChild(a), SelectorAtom::NotNthChild(b))
        | (SelectorAtom::NotNthLastChild(a), SelectorAtom::NotNthLastChild(b))
        | (SelectorAtom::NotNthOfType(a), SelectorAtom::NotNthOfType(b))
        | (SelectorAtom::NotNthLastOfType(a), SelectorAtom::NotNthLastOfType(b)) => a.cmp(b),
        (
            SelectorAtom::Attr {
                kind: k1,
                target: t1,
                key: key1,
                value: v1,
                scope_name: sc1,
            },
            SelectorAtom::Attr {
                kind: k2,
                target: t2,
                key: key2,
                value: v2,
                scope_name: sc2,
            },
        ) => k1
            .cmp(k2)
            .then_with(|| t1.cmp(t2))
            .then_with(|| key1.as_ref().cmp(key2.as_ref()))
            .then_with(|| cmp_opt_str_cross::<S1, S2>(v1, v2))
            .then_with(|| cmp_opt_str_cross::<S1, S2>(sc1, sc2)),
        _ => Ordering::Equal,
    }
}

/// Cross-storage total ordering over [`Predicate`] (zero-alloc across `StaticStorage` and `OwnedStorage`).
pub fn cmp_predicates<S1: Storage, S2: Storage>(
    a: &Predicate<S1>,
    b: &Predicate<S2>,
) -> Ordering {
    let a_rvp = (a.media_flags & MediaFlags::RESOLVED_VP) != 0;
    let b_rvp = (b.media_flags & MediaFlags::RESOLVED_VP) != 0;
    a.specificity
        .cmp(&b.specificity)
        .then_with(|| a.vp_min_q.cmp(&b.vp_min_q))
        .then_with(|| a.vp_max_q.cmp(&b.vp_max_q))
        .then_with(|| a_rvp.cmp(&b_rvp))
        .then_with(|| a.cq_min_q.cmp(&b.cq_min_q))
        .then_with(|| a.cq_max_q.cmp(&b.cq_max_q))
        .then_with(|| {
            (a.media_flags & !MediaFlags::RESOLVED_VP)
                .cmp(&(b.media_flags & !MediaFlags::RESOLVED_VP))
        })
        .then_with(|| a.state_band.cmp(&b.state_band))
        .then_with(|| a.state_subrank.cmp(&b.state_subrank))
        .then_with(|| a.state_mask.cmp(&b.state_mask))
        .then_with(|| {
            let ca = a.chain.as_ref();
            let cb = b.chain.as_ref();
            for (x, y) in ca.iter().zip(cb.iter()) {
                let ord = cmp_selector_atoms(x, y);
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            ca.len().cmp(&cb.len())
        })
}

impl<S: Storage> PartialOrd for SelectorAtom<S> {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<S: Storage> Ord for SelectorAtom<S> {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        cmp_selector_atoms(self, other)
    }
}

impl<S: Storage> Hash for SelectorAtom<S> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.discriminant_rank().hash(state);
        match self {
            Self::Structural(s) | Self::SelfState(s) | Self::NotState(s) => s.hash(state),
            Self::NthChild(ab)
            | Self::NthLastChild(ab)
            | Self::NthOfType(ab)
            | Self::NthLastOfType(ab) => ab.hash(state),
            Self::Group { state: s, name }
            | Self::GroupNot { state: s, name }
            | Self::Peer { state: s, name }
            | Self::PeerNot { state: s, name } => {
                s.hash(state);
                name.as_ref().map(AsRef::as_ref).hash(state);
            }
            Self::DirectChild | Self::AllDescendants => {}
            Self::Pseudo(p) => p.hash(state),
            Self::Media(m) => m.hash(state),
            Self::ContainerMin { px_q, name } | Self::ContainerMax { px_q, name } => {
                px_q.hash(state);
                name.as_ref().map(AsRef::as_ref).hash(state);
            }
            Self::HasState(s) | Self::NotHas(s) | Self::InState(s) | Self::NotIn(s) => {
                s.hash(state);
            }
            Self::HasArbitrary(s)
            | Self::InArbitrary(s)
            | Self::NotArbitrary(s)
            | Self::Arbitrary(s) => s.as_ref().hash(state),
            Self::GroupHas { state: s, name }
            | Self::PeerHas { state: s, name }
            | Self::NotGroup { state: s, name }
            | Self::NotPeer { state: s, name } => {
                s.hash(state);
                name.as_ref().map(AsRef::as_ref).hash(state);
            }
            Self::GroupHasArbitrary { raw, name } | Self::PeerHasArbitrary { raw, name } => {
                raw.as_ref().hash(state);
                name.as_ref().map(AsRef::as_ref).hash(state);
            }
            Self::NotNthChild(ab)
            | Self::NotNthLastChild(ab)
            | Self::NotNthOfType(ab)
            | Self::NotNthLastOfType(ab) => ab.hash(state),
            Self::Attr {
                kind,
                target,
                key,
                value,
                scope_name,
            } => {
                kind.hash(state);
                target.hash(state);
                key.as_ref().hash(state);
                value.as_ref().map(AsRef::as_ref).hash(state);
                scope_name.as_ref().map(AsRef::as_ref).hash(state);
            }
        }
    }
}

/// Storage-parameterized selector markers (`group`, `group/name`, `peer`, `peer/name`, `@container/name`).
#[derive(Debug, Clone, PartialEq)]
pub struct SelectorMarkers<S: Storage> {
    pub is_group: bool,
    pub is_peer: bool,
    /// Strictly sorted, deduplicated group names.
    pub group_names: S::Slice<S::Str>,
    /// Strictly sorted, deduplicated peer names.
    pub peer_names: S::Slice<S::Str>,
    pub container_type: ContainerType,
    pub container_name: Option<S::Str>,
}

impl Copy for SelectorMarkers<StaticStorage> {}

impl<S: Storage> Eq for SelectorMarkers<S> {}

impl SelectorMarkers<StaticStorage> {
    pub const EMPTY: Self = Self {
        is_group: false,
        is_peer: false,
        group_names: &[],
        peer_names: &[],
        container_type: ContainerType::None,
        container_name: None,
    };
}

impl SelectorMarkers<OwnedStorage> {
    pub fn empty() -> Self {
        Self {
            is_group: false,
            is_peer: false,
            group_names: Arc::from([]),
            peer_names: Arc::from([]),
            container_type: ContainerType::None,
            container_name: None,
        }
    }

    /// Associative, idempotent set union of markers directly over borrowed `S1`/`S2` storage.
    pub fn union_borrowed<S1: Storage, S2: Storage>(
        lhs: &SelectorMarkers<S1>,
        rhs: &SelectorMarkers<S2>,
    ) -> Self {
        if lhs.is_empty() {
            return rhs.to_owned_markers();
        }
        if rhs.is_empty() {
            return lhs.to_owned_markers();
        }
        let mut g: Vec<Arc<str>> = lhs
            .group_names
            .as_ref()
            .iter()
            .map(|s| Arc::from(s.as_ref()))
            .collect();
        for name in rhs.group_names.as_ref() {
            if !g.iter().any(|x| x.as_ref() == name.as_ref()) {
                g.push(Arc::from(name.as_ref()));
            }
        }
        g.sort_unstable_by(|a, b| a.as_ref().cmp(b.as_ref()));

        let mut p: Vec<Arc<str>> = lhs
            .peer_names
            .as_ref()
            .iter()
            .map(|s| Arc::from(s.as_ref()))
            .collect();
        for name in rhs.peer_names.as_ref() {
            if !p.iter().any(|x| x.as_ref() == name.as_ref()) {
                p.push(Arc::from(name.as_ref()));
            }
        }
        p.sort_unstable_by(|a, b| a.as_ref().cmp(b.as_ref()));

        let container_type = if !matches!(rhs.container_type, ContainerType::None) {
            rhs.container_type
        } else {
            lhs.container_type
        };
        let container_name = if !matches!(rhs.container_type, ContainerType::None) {
            rhs.container_name.as_ref().map(|s| Arc::from(s.as_ref()))
        } else {
            rhs.container_name
                .as_ref()
                .map(|s| Arc::from(s.as_ref()))
                .or_else(|| lhs.container_name.as_ref().map(|s| Arc::from(s.as_ref())))
        };

        Self {
            is_group: lhs.is_group || rhs.is_group,
            is_peer: lhs.is_peer || rhs.is_peer,
            group_names: Arc::from(g),
            peer_names: Arc::from(p),
            container_type,
            container_name,
        }
    }

    /// Associative, idempotent set union of markers (with right-biased container override).
    pub fn union(&self, other: &Self) -> Self {
        Self::union_borrowed(self, other)
    }
}

impl Default for SelectorMarkers<OwnedStorage> {
    #[inline]
    fn default() -> Self {
        Self::empty()
    }
}

impl<S: Storage> SelectorMarkers<S> {
    #[inline]
    pub fn is_empty(&self) -> bool {
        !self.is_group
            && !self.is_peer
            && self.group_names.as_ref().is_empty()
            && self.peer_names.as_ref().is_empty()
            && matches!(self.container_type, ContainerType::None)
            && self.container_name.is_none()
    }

    #[inline]
    pub fn has_any_group(&self) -> bool {
        self.is_group || !self.group_names.as_ref().is_empty()
    }

    #[inline]
    pub fn has_any_peer(&self) -> bool {
        self.is_peer || !self.peer_names.as_ref().is_empty()
    }

    #[inline]
    pub fn matches_group_name(&self, name: Option<&str>) -> bool {
        match name {
            None => self.is_group || !self.group_names.as_ref().is_empty(),
            Some(n) => self.group_names.as_ref().iter().any(|g| g.as_ref() == n),
        }
    }

    #[inline]
    pub fn matches_peer_name(&self, name: Option<&str>) -> bool {
        match name {
            None => self.is_peer || !self.peer_names.as_ref().is_empty(),
            Some(n) => self.peer_names.as_ref().iter().any(|p| p.as_ref() == n),
        }
    }

    #[inline]
    pub fn is_query_container(&self) -> bool {
        !matches!(self.container_type, ContainerType::None)
    }

    #[inline]
    pub fn container_name_str(&self) -> Option<&str> {
        self.container_name.as_ref().map(|s| s.as_ref())
    }

    pub fn to_owned_markers(&self) -> SelectorMarkers<OwnedStorage> {
        let mut g: Vec<Arc<str>> = self
            .group_names
            .as_ref()
            .iter()
            .map(|s| Arc::from(s.as_ref()))
            .collect();
        g.sort_unstable_by(|a, b| a.as_ref().cmp(b.as_ref()));
        g.dedup_by(|a, b| a.as_ref() == b.as_ref());

        let mut p: Vec<Arc<str>> = self
            .peer_names
            .as_ref()
            .iter()
            .map(|s| Arc::from(s.as_ref()))
            .collect();
        p.sort_unstable_by(|a, b| a.as_ref().cmp(b.as_ref()));
        p.dedup_by(|a, b| a.as_ref() == b.as_ref());

        SelectorMarkers {
            is_group: self.is_group,
            is_peer: self.is_peer,
            group_names: Arc::from(g),
            peer_names: Arc::from(p),
            container_type: self.container_type,
            container_name: self.container_name.as_ref().map(|s| Arc::from(s.as_ref())),
        }
    }
}

/// Canonical condition predicate (responsive min/max, container min/max, dark/media prefs,
/// interactive states, and extended selector chain).
///
/// `Ord` defines canonical evaluation precedence when two different predicates both match.
#[derive(Debug, Clone, PartialEq)]
pub struct Predicate<S: Storage> {
    pub specificity: u8,
    /// 0.5px quantized min-width (`0` = none; e.g. `md:` 768px = `1536`).
    pub vp_min_q: u16,
    /// 0.5px quantized max-width upper bound (`0` = none; higher = narrower/more specific).
    pub vp_max_q: u16,
    /// 0.5px quantized container min-width (`0` = none).
    pub cq_min_q: u16,
    /// 0.5px quantized container max-width (`0` = none).
    pub cq_max_q: u16,
    /// Bitmask of [`MediaFlags`].
    pub media_flags: u8,
    /// State precedence band (`0 = Base`, `1 = Pseudo/Comb`, `2 = Selector`, `3 = LVFHA State`).
    pub state_band: u8,
    /// LVFHA subrank (`focus-within < hover < focus < focus-visible < active < disabled`).
    pub state_subrank: u8,
    pub state_mask: NodeStateFlags,
    pub chain: S::Slice<SelectorAtom<S>>,
}

impl Copy for Predicate<StaticStorage> {}

impl<S: Storage> Eq for Predicate<S> {}

impl<S: Storage> PartialOrd for Predicate<S> {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<S: Storage> Ord for Predicate<S> {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        cmp_predicates(self, other)
    }
}

impl<S: Storage> Hash for Predicate<S> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.specificity.hash(state);
        self.vp_min_q.hash(state);
        self.vp_max_q.hash(state);
        self.cq_min_q.hash(state);
        self.cq_max_q.hash(state);
        self.media_flags.hash(state);
        self.state_band.hash(state);
        self.state_subrank.hash(state);
        self.state_mask.hash(state);
        self.chain.as_ref().hash(state);
    }
}

impl Predicate<StaticStorage> {
    pub const BASE: Self = Self {
        specificity: 0,
        vp_min_q: 0,
        vp_max_q: 0,
        cq_min_q: 0,
        cq_max_q: 0,
        media_flags: 0,
        state_band: 0,
        state_subrank: 0,
        state_mask: NodeStateFlags::NONE,
        chain: &[],
    };

    /// Compact `const fn` constructor for pure state predicates (`hover:`, `focus:`, `disabled:`).
    #[inline]
    pub const fn state(
        specificity: u8,
        state_band: u8,
        state_subrank: u8,
        state_mask: u32,
    ) -> Self {
        Self {
            specificity,
            vp_min_q: 0,
            vp_max_q: 0,
            cq_min_q: 0,
            cq_max_q: 0,
            media_flags: 0,
            state_band,
            state_subrank,
            state_mask: NodeStateFlags(state_mask),
            chain: &[],
        }
    }

    /// Compact `const fn` constructor for pure media predicates (`dark:`, `motion-reduce:`).
    #[inline]
    pub const fn media(media_flags: u8) -> Self {
        Self {
            specificity: 0,
            vp_min_q: 0,
            vp_max_q: 0,
            cq_min_q: 0,
            cq_max_q: 0,
            media_flags,
            state_band: 0,
            state_subrank: 0,
            state_mask: NodeStateFlags::NONE,
            chain: &[],
        }
    }

    /// Compact `const fn` constructor for pure viewport breakpoint predicates (`sm:`, `md:`, `max-lg:`).
    #[inline]
    pub const fn vp(vp_min_q: u16, vp_max_q: u16) -> Self {
        Self {
            specificity: 0,
            vp_min_q,
            vp_max_q,
            cq_min_q: 0,
            cq_max_q: 0,
            media_flags: 0,
            state_band: 0,
            state_subrank: 0,
            state_mask: NodeStateFlags::NONE,
            chain: &[],
        }
    }

    #[inline]
    pub const fn summary_flags_const(&self) -> PredicateFlags {
        let mut f = PredicateFlags::NONE;
        if self.vp_min_q != 0 || self.vp_max_q != 0 {
            f = f.union(PredicateFlags::HAS_RESPONSIVE);
        }
        if self.cq_min_q != 0 || self.cq_max_q != 0 {
            f = f.union(PredicateFlags::HAS_CONTAINER);
        }
        if (self.media_flags & !MediaFlags::RESOLVED_VP) != 0 {
            f = f.union(PredicateFlags::HAS_MEDIA);
        }
        if self.state_mask.0 != 0 {
            f = f.union(PredicateFlags::HAS_STATE);
        }
        if !self.chain.is_empty() {
            f = f.union(PredicateFlags::HAS_CHAIN);
        }
        f
    }
}

impl Predicate<OwnedStorage> {
    #[inline]
    pub fn base() -> Self {
        Self {
            specificity: 0,
            vp_min_q: 0,
            vp_max_q: 0,
            cq_min_q: 0,
            cq_max_q: 0,
            media_flags: 0,
            state_band: 0,
            state_subrank: 0,
            state_mask: NodeStateFlags::NONE,
            chain: Arc::from([]),
        }
    }

    /// Builder adding a viewport `min-width` breakpoint in CSS px (e.g. `md:` = `768.0`).
    #[inline]
    pub fn with_vp_min_px(mut self, min_px: f32) -> Self {
        self.vp_min_q = (min_px.max(0.0) * 2.0).round() as u16;
        self
    }

    /// Builder adding a viewport `max-width` breakpoint in CSS px (exclusive upper bound).
    #[inline]
    pub fn with_vp_max_px(mut self, max_px: f32) -> Self {
        let q = (max_px.max(0.0) * 2.0).round() as u16;
        self.vp_max_q = u16::MAX.saturating_sub(q).max(1);
        self
    }

    /// Builder adding a container `min-width` breakpoint in CSS px.
    #[inline]
    pub fn with_cq_min_px(mut self, min_px: f32) -> Self {
        self.cq_min_q = (min_px.max(0.0) * 2.0).round() as u16;
        self
    }

    /// Builder adding a container `max-width` breakpoint in CSS px (exclusive upper bound).
    #[inline]
    pub fn with_cq_max_px(mut self, max_px: f32) -> Self {
        let q = (max_px.max(0.0) * 2.0).round() as u16;
        self.cq_max_q = u16::MAX.saturating_sub(q).max(1);
        self
    }

    /// Builder adding `dark:` media flag.
    #[inline]
    pub fn with_dark(mut self) -> Self {
        self.media_flags |= MediaFlags::DARK;
        self
    }

    /// Builder adding a state flag (e.g. `NodeStateFlags::HOVER`) with canonical LVFHA subrank.
    pub fn with_state(mut self, flag: NodeStateFlags) -> Self {
        if !self.state_mask.contains(flag) {
            self.specificity = self.specificity.saturating_add(1);
        }
        self.state_mask = self.state_mask.union(flag);
        self.state_band = self.state_band.max(3);
        let subrank = if flag.contains(NodeStateFlags::DISABLED) {
            6
        } else if flag.contains(NodeStateFlags::ACTIVE) {
            5
        } else if flag.contains(NodeStateFlags::FOCUS_VISIBLE) {
            4
        } else if flag.contains(NodeStateFlags::FOCUS) {
            3
        } else if flag.contains(NodeStateFlags::HOVER) {
            2
        } else {
            1
        };
        self.state_subrank = self.state_subrank.max(subrank);
        self
    }

    /// Canonical helper adding a [`SelectorAtom`] with exact Tailwind CSS v4 specificity,
    /// `state_band`, and LVFHA `state_subrank`. Shared identically by parser and typed builders.
    pub fn with_atom(mut self, atom: SelectorAtom<OwnedStorage>) -> Self {
        let (spec_delta, band, subrank) = match &atom {
            SelectorAtom::Media(_)
            | SelectorAtom::ContainerMin { .. }
            | SelectorAtom::ContainerMax { .. }
            | SelectorAtom::DirectChild
            | SelectorAtom::AllDescendants => (0u8, 0u8, 0u8),
            SelectorAtom::Pseudo(_) => (0u8, 1u8, 0u8),
            SelectorAtom::InState(_)
            | SelectorAtom::NotIn(_)
            | SelectorAtom::InArbitrary(_)
            | SelectorAtom::Attr {
                target: AttrTarget::InAncestor | AttrTarget::NotInAncestor,
                ..
            } => (0u8, 2u8, 0u8),
            SelectorAtom::Attr { target, .. } => {
                let sr = match target {
                    AttrTarget::SelfNode => 0,
                    AttrTarget::Group | AttrTarget::NotGroup => 2,
                    AttrTarget::Peer | AttrTarget::NotPeer => 3,
                    AttrTarget::NotSelf => 4,
                    AttrTarget::HasDescendant | AttrTarget::NotHasDescendant => 5,
                    AttrTarget::InAncestor | AttrTarget::NotInAncestor => 0,
                };
                (1u8, 2u8, sr)
            }
            SelectorAtom::SelfState(st) => match st {
                SimpleState::FocusWithin => (1, 3, 1),
                SimpleState::Hover => (1, 3, 2),
                SimpleState::Focus => (1, 3, 3),
                SimpleState::FocusVisible => (1, 3, 4),
                SimpleState::Active => (1, 3, 5),
                SimpleState::Disabled => (1, 3, 6),
                _ => (1, 2, 1),
            },
            _ => (1u8, 2u8, 0u8),
        };
        self.specificity = self.specificity.saturating_add(spec_delta);
        self.state_band = self.state_band.max(band);
        self.state_subrank = self.state_subrank.max(subrank);
        let mut chain = self.chain.to_vec();
        chain.push(atom);
        self.chain = Arc::from(chain);
        self
    }
}

impl<S: Storage> Predicate<S> {
    #[inline]
    pub fn is_base(&self) -> bool {
        self.specificity == 0
            && self.vp_min_q == 0
            && self.vp_max_q == 0
            && self.cq_min_q == 0
            && self.cq_max_q == 0
            && (self.media_flags & !MediaFlags::RESOLVED_VP) == 0
            && self.state_band == 0
            && self.state_subrank == 0
            && self.state_mask.is_empty()
            && self.chain.as_ref().is_empty()
    }

    #[inline]
    pub fn summary_flags(&self) -> PredicateFlags {
        let mut f = PredicateFlags::NONE;
        if self.vp_min_q != 0 || self.vp_max_q != 0 {
            f = f.union(PredicateFlags::HAS_RESPONSIVE);
        }
        if self.cq_min_q != 0 || self.cq_max_q != 0 {
            f = f.union(PredicateFlags::HAS_CONTAINER);
        }
        if (self.media_flags & !MediaFlags::RESOLVED_VP) != 0 {
            f = f.union(PredicateFlags::HAS_MEDIA);
        }
        if !self.state_mask.is_empty() {
            f = f.union(PredicateFlags::HAS_STATE);
        }
        if !self.chain.as_ref().is_empty() {
            f = f.union(PredicateFlags::HAS_CHAIN);
        }
        f
    }

    pub fn to_owned_predicate(&self) -> Predicate<OwnedStorage> {
        let chain: Vec<SelectorAtom<OwnedStorage>> = self
            .chain
            .as_ref()
            .iter()
            .map(SelectorAtom::to_owned_atom)
            .collect();
        Predicate {
            specificity: self.specificity,
            vp_min_q: self.vp_min_q,
            vp_max_q: self.vp_max_q,
            cq_min_q: self.cq_min_q,
            cq_max_q: self.cq_max_q,
            media_flags: self.media_flags,
            state_band: self.state_band,
            state_subrank: self.state_subrank,
            state_mask: self.state_mask,
            chain: Arc::from(chain),
        }
    }
}

/// One canonical authored CSS declaration inside [`StyleSpecData`].
///
/// `order` preserves Tailwind CSS v4 `@layer utilities` shorthand/axis/side priority for
/// opt-in [`StyleSpec::concat_tw_cascade`] while fitting inside existing alignment padding
/// (0 extra bytes in `Rule<StaticStorage>`). Semantic equality compares
/// `(predicate, dir, prop, tier, value)`.
#[derive(Debug, Clone)]
pub struct Rule<S: Storage> {
    pub predicate: Predicate<S>,
    pub dir: DirMask,
    pub prop: PropId,
    pub tier: IntraTier,
    pub order: PropertyOrder,
    pub value: PropValue<S>,
}

impl<S: Storage> PartialEq for Rule<S> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.predicate == other.predicate
            && self.dir == other.dir
            && self.prop == other.prop
            && self.tier == other.tier
            && self.value == other.value
    }
}

impl Copy for Rule<StaticStorage> {}

impl<S: Storage> Rule<S> {
    pub fn to_owned_rule(&self) -> Rule<OwnedStorage> {
        Rule {
            predicate: self.predicate.to_owned_predicate(),
            dir: self.dir,
            prop: self.prop,
            tier: self.tier,
            order: self.order,
            value: self.value.to_owned_value(),
        }
    }
}

impl Rule<StaticStorage> {
    /// Compact `const fn` constructor for an unconditional base rule with default schema `order`.
    #[inline]
    pub const fn c(value: PropValue<StaticStorage>) -> Self {
        let prop = value.prop_id();
        Self {
            predicate: Predicate::BASE,
            dir: DirMask::Both,
            prop,
            tier: IntraTier::Normal,
            order: prop.meta().order,
            value,
        }
    }

    /// Compact `const fn` constructor for an unconditional base rule with explicit `order`.
    #[inline]
    pub const fn co(order: u16, value: PropValue<StaticStorage>) -> Self {
        let prop = value.prop_id();
        Self {
            predicate: Predicate::BASE,
            dir: DirMask::Both,
            prop,
            tier: IntraTier::Normal,
            order: PropertyOrder(order),
            value,
        }
    }

    /// Compact `const fn` constructor for a conditional rule with `Both`, `Normal`, and default `order`.
    #[inline]
    pub const fn p(predicate: Predicate<StaticStorage>, value: PropValue<StaticStorage>) -> Self {
        let prop = value.prop_id();
        Self {
            predicate,
            dir: DirMask::Both,
            prop,
            tier: IntraTier::Normal,
            order: prop.meta().order,
            value,
        }
    }

    /// Compact `const fn` constructor for a full rule (derives `prop` from `value`).
    #[inline]
    pub const fn f(
        predicate: Predicate<StaticStorage>,
        dir: DirMask,
        tier: IntraTier,
        order: u16,
        value: PropValue<StaticStorage>,
    ) -> Self {
        let prop = value.prop_id();
        Self {
            predicate,
            dir,
            prop,
            tier,
            order: PropertyOrder(order),
            value,
        }
    }
}

impl Rule<OwnedStorage> {
    /// Convenience constructor for an unconditional physical base rule (`Predicate::base()`, `DirMask::Both`).
    #[inline]
    pub fn base(value: PropValue<OwnedStorage>) -> Self {
        let prop = value.prop_id();
        Self {
            predicate: Predicate::base(),
            dir: DirMask::Both,
            prop,
            tier: IntraTier::Normal,
            order: prop.meta().order,
            value,
        }
    }
}

/// One canonical scoped token binding (`[--side-w:216px]`, `md:[--side-w:280px]`).
#[derive(Debug, Clone, PartialEq)]
pub struct TokenRule<S: Storage> {
    pub predicate: Predicate<S>,
    pub dir: DirMask,
    pub token: TokenRef<S>,
    pub tier: IntraTier,
    pub value: TokenExpr<S>,
}

impl Copy for TokenRule<StaticStorage> {}

impl<S: Storage> TokenRule<S> {
    pub fn to_owned_rule(&self) -> TokenRule<OwnedStorage> {
        TokenRule {
            predicate: self.predicate.to_owned_predicate(),
            dir: self.dir,
            token: self.token.to_owned_ref(),
            tier: self.tier,
            value: self.value.to_owned_expr(),
        }
    }
}

/// Canonical authored style specification parameterized by [`Storage`].
#[derive(Debug, Clone, PartialEq)]
pub struct StyleSpecData<S: Storage> {
    /// Strictly sorted and deduplicated by `(predicate, prop, dir)` with disjoint `DirMask`
    /// per `(predicate, prop)` (identical `Ltr`/`Rtl` coalesced into `Both`).
    pub rules: S::Slice<Rule<S>>,
    /// Strictly sorted and deduplicated by `(predicate, token.id, dir)`.
    pub tokens: S::Slice<TokenRule<S>>,
    /// Selector markers (`group`, `group/name`, `peer`, `peer/name`, `@container/name`).
    pub markers: SelectorMarkers<S>,
    /// Bitset of all [`PropId`]s present in `rules` for O(1) fast-path skipping.
    pub present_mask: PropBitSet,
    /// Summary flags of predicates present in `rules` and `tokens`.
    pub predicate_flags: PredicateFlags,
}

impl Copy for StyleSpecData<StaticStorage> {}

pub type StaticStyleSpec = StyleSpecData<StaticStorage>;
pub type OwnedStyleSpec = StyleSpecData<OwnedStorage>;

impl StaticStyleSpec {
    pub const EMPTY: Self = Self {
        rules: &[],
        tokens: &[],
        markers: SelectorMarkers::EMPTY,
        present_mask: PropBitSet::EMPTY,
        predicate_flags: PredicateFlags::NONE,
    };

    /// Constructs a `.rodata` [`StaticStyleSpec`] from canonical rules, tokens, and markers,
    /// deriving `present_mask` and `predicate_flags` at compile time.
    #[inline]
    pub const fn from_parts(
        rules: &'static [Rule<StaticStorage>],
        tokens: &'static [TokenRule<StaticStorage>],
        markers: SelectorMarkers<StaticStorage>,
    ) -> Self {
        let mut present_mask = PropBitSet::EMPTY;
        let mut predicate_flags = PredicateFlags::NONE;
        let mut i = 0;
        while i < rules.len() {
            let r = &rules[i];
            present_mask = present_mask.with(r.prop);
            predicate_flags = predicate_flags.union(r.predicate.summary_flags_const());
            if !matches!(r.dir, DirMask::Both) {
                predicate_flags = predicate_flags.union(PredicateFlags::HAS_DIR_SENSITIVE);
            }
            if matches!(r.tier, IntraTier::Important) {
                predicate_flags = predicate_flags.union(PredicateFlags::HAS_IMPORTANT);
            }
            i += 1;
        }
        let mut j = 0;
        while j < tokens.len() {
            let t = &tokens[j];
            predicate_flags = predicate_flags.union(t.predicate.summary_flags_const());
            if !matches!(t.dir, DirMask::Both) {
                predicate_flags = predicate_flags.union(PredicateFlags::HAS_DIR_SENSITIVE);
            }
            if matches!(t.tier, IntraTier::Important) {
                predicate_flags = predicate_flags.union(PredicateFlags::HAS_IMPORTANT);
            }
            j += 1;
        }
        Self {
            rules,
            tokens,
            markers,
            present_mask,
            predicate_flags,
        }
    }

    /// Compact `const fn` constructor for the common rule-only `.rodata` style (empty tokens & markers).
    #[inline]
    pub const fn from_rules(rules: &'static [Rule<StaticStorage>]) -> Self {
        Self::from_parts(rules, &[], SelectorMarkers::EMPTY)
    }
}

impl<S: Storage> StyleSpecData<S> {
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.rules.as_ref().is_empty()
            && self.tokens.as_ref().is_empty()
            && self.markers.is_empty()
    }

    pub fn to_owned_spec(&self) -> OwnedStyleSpec {
        let rules: Vec<Rule<OwnedStorage>> =
            self.rules.as_ref().iter().map(Rule::to_owned_rule).collect();
        let tokens: Vec<TokenRule<OwnedStorage>> = self
            .tokens
            .as_ref()
            .iter()
            .map(TokenRule::to_owned_rule)
            .collect();
        OwnedStyleSpec {
            rules: Arc::from(rules),
            tokens: Arc::from(tokens),
            markers: self.markers.to_owned_markers(),
            present_mask: self.present_mask,
            predicate_flags: self.predicate_flags,
        }
    }
}

impl OwnedStyleSpec {
    pub fn empty() -> Self {
        Self {
            rules: Arc::from([]),
            tokens: Arc::from([]),
            markers: SelectorMarkers::empty(),
            present_mask: PropBitSet::EMPTY,
            predicate_flags: PredicateFlags::NONE,
        }
    }

    /// Recomputes `present_mask` and `predicate_flags` from canonical sorted slices.
    pub fn from_canonical(
        rules: Vec<Rule<OwnedStorage>>,
        tokens: Vec<TokenRule<OwnedStorage>>,
        markers: SelectorMarkers<OwnedStorage>,
    ) -> Self {
        let mut present_mask = PropBitSet::EMPTY;
        let mut predicate_flags = PredicateFlags::NONE;
        for r in &rules {
            present_mask.insert(r.prop);
            predicate_flags = predicate_flags.union(r.predicate.summary_flags());
            if r.dir != DirMask::Both {
                predicate_flags = predicate_flags.union(PredicateFlags::HAS_DIR_SENSITIVE);
            }
            if r.tier == IntraTier::Important {
                predicate_flags = predicate_flags.union(PredicateFlags::HAS_IMPORTANT);
            }
        }
        for t in &tokens {
            predicate_flags = predicate_flags.union(t.predicate.summary_flags());
            if t.dir != DirMask::Both {
                predicate_flags = predicate_flags.union(PredicateFlags::HAS_DIR_SENSITIVE);
            }
            if t.tier == IntraTier::Important {
                predicate_flags = predicate_flags.union(PredicateFlags::HAS_IMPORTANT);
            }
        }
        Self {
            rules: Arc::from(rules),
            tokens: Arc::from(tokens),
            markers,
            present_mask,
            predicate_flags,
        }
    }
}

/// 8-byte `Copy` `.rodata` handle returned by `tw!("...")` in ISS v0.4.
///
/// Guaranteed `!core::mem::needs_drop::<TwStyle>()` and `size_of::<TwStyle>() == 8` (zero
/// E0716 Drop-in-const promotion traps in `const CARD: TwStyle = tw!("...");`).
#[derive(Debug, Clone, Copy)]
#[repr(transparent)]
pub struct TwStyle(pub &'static StaticStyleSpec);

impl TwStyle {
    pub const EMPTY: Self = Self(&StaticStyleSpec::EMPTY);

    #[inline]
    pub const fn spec(self) -> &'static StaticStyleSpec {
        self.0
    }

    #[inline]
    pub const fn as_style_spec(self) -> StyleSpec {
        StyleSpec::Static(self.0)
    }

    #[inline]
    pub fn with(self, other: impl Into<StyleSpec>) -> StyleSpec {
        StyleSpec::Static(self.0).with(other)
    }

    #[inline]
    pub fn with_override(self, other: impl Into<StyleSpec>) -> StyleSpec {
        StyleSpec::Static(self.0).with_override(other)
    }

    #[inline]
    pub fn concat_tw_cascade(self, other: impl Into<StyleSpec>) -> StyleSpec {
        StyleSpec::Static(self.0).concat_tw_cascade(other)
    }
}

impl PartialEq for TwStyle {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        core::ptr::eq(self.0, other.0) || self.0 == other.0
    }
}

// Mandatory compile-time invariants (RFC-00 / RFC-01 / Stage H1 .rodata budget).
const _: () = assert!(!core::mem::needs_drop::<StaticStyleSpec>());
const _: () = assert!(!core::mem::needs_drop::<TwStyle>());
const _: () = assert!(core::mem::size_of::<TwStyle>() == core::mem::size_of::<usize>());
#[cfg(target_pointer_width = "64")]
const _: () = assert!(core::mem::size_of::<TwStyle>() == 8);
#[cfg(target_pointer_width = "64")]
const _: () = assert!(core::mem::size_of::<PropValue<StaticStorage>>() <= 48);
#[cfg(target_pointer_width = "64")]
const _: () = assert!(core::mem::size_of::<Rule<StaticStorage>>() <= 88);

/// Composable authored style (static `.rodata` borrow or O(1)-cloned `Arc<OwnedStyleSpec>`).
///
/// Forms a proven right-biased monoid `(StyleSpec, with, StyleSpec::EMPTY)` satisfying
/// Identity, Associativity, Idempotency, and Congruence.
#[derive(Debug, Clone)]
pub enum StyleSpec {
    Static(&'static StaticStyleSpec),
    Owned(Arc<OwnedStyleSpec>),
}

impl Default for StyleSpec {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl StyleSpec {
    pub const EMPTY: Self = Self::Static(&StaticStyleSpec::EMPTY);

    #[inline]
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Static(s) => s.is_empty(),
            Self::Owned(o) => o.is_empty(),
        }
    }

    #[inline]
    pub fn present_mask(&self) -> PropBitSet {
        match self {
            Self::Static(s) => s.present_mask,
            Self::Owned(o) => o.present_mask,
        }
    }

    #[inline]
    pub fn predicate_flags(&self) -> PredicateFlags {
        match self {
            Self::Static(s) => s.predicate_flags,
            Self::Owned(o) => o.predicate_flags,
        }
    }

    /// Converts to an `Arc<OwnedStyleSpec>` (O(1) clone when already `Owned`).
    pub fn to_owned_arc(&self) -> Arc<OwnedStyleSpec> {
        match self {
            Self::Static(s) => Arc::new(s.to_owned_spec()),
            Self::Owned(o) => Arc::clone(o),
        }
    }

    /// Converts to an owned [`OwnedStyleSpec`] value.
    pub fn to_owned_spec(&self) -> OwnedStyleSpec {
        match self {
            Self::Static(s) => s.to_owned_spec(),
            Self::Owned(o) => (**o).clone(),
        }
    }
}

impl PartialEq for StyleSpec {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Static(a), Self::Static(b)) => core::ptr::eq(*a, *b) || *a == *b,
            (Self::Owned(a), Self::Owned(b)) => Arc::ptr_eq(a, b) || *a == *b,
            (Self::Static(s), Self::Owned(o)) | (Self::Owned(o), Self::Static(s)) => {
                if s.present_mask != o.present_mask
                    || s.predicate_flags != o.predicate_flags
                    || s.rules.len() != o.rules.len()
                    || s.tokens.len() != o.tokens.len()
                {
                    return false;
                }
                s.to_owned_spec() == **o
            }
        }
    }
}

impl From<TwStyle> for StyleSpec {
    #[inline]
    fn from(tw: TwStyle) -> Self {
        Self::Static(tw.0)
    }
}

impl From<&'static StaticStyleSpec> for StyleSpec {
    #[inline]
    fn from(s: &'static StaticStyleSpec) -> Self {
        Self::Static(s)
    }
}

impl From<OwnedStyleSpec> for StyleSpec {
    #[inline]
    fn from(o: OwnedStyleSpec) -> Self {
        if o.is_empty() {
            Self::EMPTY
        } else {
            Self::Owned(Arc::new(o))
        }
    }
}

impl From<Arc<OwnedStyleSpec>> for StyleSpec {
    #[inline]
    fn from(o: Arc<OwnedStyleSpec>) -> Self {
        if o.is_empty() {
            Self::EMPTY
        } else {
            Self::Owned(o)
        }
    }
}

impl From<&StyleSpec> for StyleSpec {
    #[inline]
    fn from(s: &StyleSpec) -> Self {
        s.clone()
    }
}

// ============================================================================
// EmitConst implementations (behind `feature = "macro-emit"`)
// ============================================================================

#[cfg(feature = "macro-emit")]
mod emit_impls {
    use core::fmt::Write as _;

    use super::*;
    use crate::emit_const::EmitConst;

    impl EmitConst for DirMask {
        #[inline]
        fn emit_const(&self, out: &mut String, root: &str) {
            let _ = write!(out, "{root}::style::spec::DirMask::{self:?}");
        }
    }

    impl EmitConst for IntraTier {
        #[inline]
        fn emit_const(&self, out: &mut String, root: &str) {
            let _ = write!(out, "{root}::style::spec::IntraTier::{self:?}");
        }
    }

    impl EmitConst for PredicateFlags {
        #[inline]
        fn emit_const(&self, out: &mut String, root: &str) {
            let _ = write!(out, "{root}::style::spec::PredicateFlags({}_u16)", self.0);
        }
    }

    impl EmitConst for NodeStateFlags {
        #[inline]
        fn emit_const(&self, out: &mut String, root: &str) {
            let _ = write!(out, "{root}::NodeStateFlags({:#010x}_u32)", self.0);
        }
    }

    impl EmitConst for AnPlusB {
        #[inline]
        fn emit_const(&self, out: &mut String, root: &str) {
            let _ = write!(
                out,
                "{root}::AnPlusB {{ a: {}_i16, b: {}_i16 }}",
                self.a, self.b
            );
        }
    }

    impl EmitConst for SimpleState {
        #[inline]
        fn emit_const(&self, out: &mut String, root: &str) {
            let _ = write!(out, "{root}::SimpleState::{self:?}");
        }
    }

    impl EmitConst for PseudoElement {
        #[inline]
        fn emit_const(&self, out: &mut String, root: &str) {
            let _ = write!(out, "{root}::PseudoElement::{self:?}");
        }
    }

    impl EmitConst for MediaPref {
        #[inline]
        fn emit_const(&self, out: &mut String, root: &str) {
            let _ = write!(out, "{root}::MediaPref::{self:?}");
        }
    }

    impl EmitConst for AttrKind {
        #[inline]
        fn emit_const(&self, out: &mut String, root: &str) {
            let _ = write!(out, "{root}::AttrKind::{self:?}");
        }
    }

    impl EmitConst for AttrTarget {
        #[inline]
        fn emit_const(&self, out: &mut String, root: &str) {
            let _ = write!(out, "{root}::AttrTarget::{self:?}");
        }
    }

    impl EmitConst for SelectorAtom<OwnedStorage> {
        fn emit_const(&self, out: &mut String, root: &str) {
            let p = format!("{root}::style::spec::SelectorAtom::<{root}::storage::StaticStorage>");
            match self {
                Self::Structural(s) => {
                    let _ = write!(out, "{p}::Structural(");
                    s.emit_const(out, root);
                    out.push(')');
                }
                Self::NthChild(ab) => {
                    let _ = write!(out, "{p}::NthChild(");
                    ab.emit_const(out, root);
                    out.push(')');
                }
                Self::NthLastChild(ab) => {
                    let _ = write!(out, "{p}::NthLastChild(");
                    ab.emit_const(out, root);
                    out.push(')');
                }
                Self::NthOfType(ab) => {
                    let _ = write!(out, "{p}::NthOfType(");
                    ab.emit_const(out, root);
                    out.push(')');
                }
                Self::NthLastOfType(ab) => {
                    let _ = write!(out, "{p}::NthLastOfType(");
                    ab.emit_const(out, root);
                    out.push(')');
                }
                Self::Group { state, name } => {
                    let _ = write!(out, "{p}::Group {{ state: ");
                    state.emit_const(out, root);
                    out.push_str(", name: ");
                    name.emit_const(out, root);
                    out.push_str(" }");
                }
                Self::GroupNot { state, name } => {
                    let _ = write!(out, "{p}::GroupNot {{ state: ");
                    state.emit_const(out, root);
                    out.push_str(", name: ");
                    name.emit_const(out, root);
                    out.push_str(" }");
                }
                Self::Peer { state, name } => {
                    let _ = write!(out, "{p}::Peer {{ state: ");
                    state.emit_const(out, root);
                    out.push_str(", name: ");
                    name.emit_const(out, root);
                    out.push_str(" }");
                }
                Self::PeerNot { state, name } => {
                    let _ = write!(out, "{p}::PeerNot {{ state: ");
                    state.emit_const(out, root);
                    out.push_str(", name: ");
                    name.emit_const(out, root);
                    out.push_str(" }");
                }
                Self::DirectChild => {
                    let _ = write!(out, "{p}::DirectChild");
                }
                Self::AllDescendants => {
                    let _ = write!(out, "{p}::AllDescendants");
                }
                Self::SelfState(s) => {
                    let _ = write!(out, "{p}::SelfState(");
                    s.emit_const(out, root);
                    out.push(')');
                }
                Self::NotState(s) => {
                    let _ = write!(out, "{p}::NotState(");
                    s.emit_const(out, root);
                    out.push(')');
                }
                Self::Pseudo(pe) => {
                    let _ = write!(out, "{p}::Pseudo(");
                    pe.emit_const(out, root);
                    out.push(')');
                }
                Self::Media(m) => {
                    let _ = write!(out, "{p}::Media(");
                    m.emit_const(out, root);
                    out.push(')');
                }
                Self::ContainerMin { px_q, name } => {
                    let _ = write!(out, "{p}::ContainerMin {{ px_q: {px_q}_u16, name: ");
                    name.emit_const(out, root);
                    out.push_str(" }");
                }
                Self::ContainerMax { px_q, name } => {
                    let _ = write!(out, "{p}::ContainerMax {{ px_q: {px_q}_u16, name: ");
                    name.emit_const(out, root);
                    out.push_str(" }");
                }
                Self::HasState(s) => {
                    let _ = write!(out, "{p}::HasState(");
                    s.emit_const(out, root);
                    out.push(')');
                }
                Self::NotHas(s) => {
                    let _ = write!(out, "{p}::NotHas(");
                    s.emit_const(out, root);
                    out.push(')');
                }
                Self::HasArbitrary(s) => {
                    let _ = write!(out, "{p}::HasArbitrary(");
                    s.emit_const(out, root);
                    out.push(')');
                }
                Self::InState(s) => {
                    let _ = write!(out, "{p}::InState(");
                    s.emit_const(out, root);
                    out.push(')');
                }
                Self::NotIn(s) => {
                    let _ = write!(out, "{p}::NotIn(");
                    s.emit_const(out, root);
                    out.push(')');
                }
                Self::InArbitrary(s) => {
                    let _ = write!(out, "{p}::InArbitrary(");
                    s.emit_const(out, root);
                    out.push(')');
                }
                Self::GroupHas { state, name } => {
                    let _ = write!(out, "{p}::GroupHas {{ state: ");
                    state.emit_const(out, root);
                    out.push_str(", name: ");
                    name.emit_const(out, root);
                    out.push_str(" }");
                }
                Self::GroupHasArbitrary { raw, name } => {
                    let _ = write!(out, "{p}::GroupHasArbitrary {{ raw: ");
                    raw.emit_const(out, root);
                    out.push_str(", name: ");
                    name.emit_const(out, root);
                    out.push_str(" }");
                }
                Self::PeerHas { state, name } => {
                    let _ = write!(out, "{p}::PeerHas {{ state: ");
                    state.emit_const(out, root);
                    out.push_str(", name: ");
                    name.emit_const(out, root);
                    out.push_str(" }");
                }
                Self::PeerHasArbitrary { raw, name } => {
                    let _ = write!(out, "{p}::PeerHasArbitrary {{ raw: ");
                    raw.emit_const(out, root);
                    out.push_str(", name: ");
                    name.emit_const(out, root);
                    out.push_str(" }");
                }
                Self::NotGroup { state, name } => {
                    let _ = write!(out, "{p}::NotGroup {{ state: ");
                    state.emit_const(out, root);
                    out.push_str(", name: ");
                    name.emit_const(out, root);
                    out.push_str(" }");
                }
                Self::NotPeer { state, name } => {
                    let _ = write!(out, "{p}::NotPeer {{ state: ");
                    state.emit_const(out, root);
                    out.push_str(", name: ");
                    name.emit_const(out, root);
                    out.push_str(" }");
                }
                Self::NotNthChild(ab) => {
                    let _ = write!(out, "{p}::NotNthChild(");
                    ab.emit_const(out, root);
                    out.push(')');
                }
                Self::NotNthLastChild(ab) => {
                    let _ = write!(out, "{p}::NotNthLastChild(");
                    ab.emit_const(out, root);
                    out.push(')');
                }
                Self::NotNthOfType(ab) => {
                    let _ = write!(out, "{p}::NotNthOfType(");
                    ab.emit_const(out, root);
                    out.push(')');
                }
                Self::NotNthLastOfType(ab) => {
                    let _ = write!(out, "{p}::NotNthLastOfType(");
                    ab.emit_const(out, root);
                    out.push(')');
                }
                Self::NotArbitrary(s) => {
                    let _ = write!(out, "{p}::NotArbitrary(");
                    s.emit_const(out, root);
                    out.push(')');
                }
                Self::Arbitrary(s) => {
                    let _ = write!(out, "{p}::Arbitrary(");
                    s.emit_const(out, root);
                    out.push(')');
                }
                Self::Attr {
                    kind,
                    target,
                    key,
                    value,
                    scope_name,
                } => {
                    let _ = write!(out, "{p}::Attr {{ kind: ");
                    kind.emit_const(out, root);
                    out.push_str(", target: ");
                    target.emit_const(out, root);
                    out.push_str(", key: ");
                    key.emit_const(out, root);
                    out.push_str(", value: ");
                    value.emit_const(out, root);
                    out.push_str(", scope_name: ");
                    scope_name.emit_const(out, root);
                    out.push_str(" }");
                }
            }
        }
    }

    impl EmitConst for SelectorMarkers<OwnedStorage> {
        fn emit_const(&self, out: &mut String, root: &str) {
            if self.is_empty() {
                let _ = write!(
                    out,
                    "{root}::style::spec::SelectorMarkers::EMPTY"
                );
                return;
            }
            let _ = write!(
                out,
                "{root}::style::spec::SelectorMarkers::<{root}::storage::StaticStorage> {{ is_group: "
            );
            self.is_group.emit_const(out, root);
            out.push_str(", is_peer: ");
            self.is_peer.emit_const(out, root);
            out.push_str(", group_names: ");
            self.group_names.emit_const(out, root);
            out.push_str(", peer_names: ");
            self.peer_names.emit_const(out, root);
            out.push_str(", container_type: ");
            self.container_type.emit_const(out, root);
            out.push_str(", container_name: ");
            self.container_name.emit_const(out, root);
            out.push_str(" }");
        }
    }

    impl EmitConst for Predicate<OwnedStorage> {
        fn emit_const(&self, out: &mut String, root: &str) {
            if self.is_base() && self.media_flags == 0 {
                let _ = write!(out, "{root}::style::spec::Predicate::BASE");
                return;
            }
            if self.vp_min_q == 0
                && self.vp_max_q == 0
                && self.cq_min_q == 0
                && self.cq_max_q == 0
                && self.media_flags == 0
                && self.chain.is_empty()
            {
                let _ = write!(
                    out,
                    "{root}::style::spec::Predicate::state({},{},{},{:#x})",
                    self.specificity, self.state_band, self.state_subrank, self.state_mask.0
                );
                return;
            }
            if self.specificity == 0
                && self.vp_min_q == 0
                && self.vp_max_q == 0
                && self.cq_min_q == 0
                && self.cq_max_q == 0
                && self.state_band == 0
                && self.state_subrank == 0
                && self.state_mask.0 == 0
                && self.chain.is_empty()
            {
                let _ = write!(
                    out,
                    "{root}::style::spec::Predicate::media({})",
                    self.media_flags
                );
                return;
            }
            if self.specificity == 0
                && self.cq_min_q == 0
                && self.cq_max_q == 0
                && self.media_flags == 0
                && self.state_band == 0
                && self.state_subrank == 0
                && self.state_mask.0 == 0
                && self.chain.is_empty()
            {
                let _ = write!(
                    out,
                    "{root}::style::spec::Predicate::vp({},{})",
                    self.vp_min_q, self.vp_max_q
                );
                return;
            }
            let _ = write!(
                out,
                "{root}::style::spec::Predicate::<{root}::storage::StaticStorage> {{ specificity: {}_u8, vp_min_q: {}_u16, vp_max_q: {}_u16, cq_min_q: {}_u16, cq_max_q: {}_u16, media_flags: {}_u8, state_band: {}_u8, state_subrank: {}_u8, state_mask: ",
                self.specificity,
                self.vp_min_q,
                self.vp_max_q,
                self.cq_min_q,
                self.cq_max_q,
                self.media_flags,
                self.state_band,
                self.state_subrank,
            );
            self.state_mask.emit_const(out, root);
            out.push_str(", chain: ");
            self.chain.emit_const(out, root);
            out.push_str(" }");
        }
    }

    impl EmitConst for Rule<OwnedStorage> {
        fn emit_const(&self, out: &mut String, root: &str) {
            let default_order = self.prop.meta().order;
            let is_pure_base = self.predicate.is_base() && self.predicate.media_flags == 0;
            if is_pure_base && self.dir == DirMask::Both && self.tier == IntraTier::Normal {
                if self.order == default_order {
                    let _ = write!(out, "{root}::style::spec::Rule::c(");
                } else {
                    let _ = write!(out, "{root}::style::spec::Rule::co({},", self.order.0);
                }
                self.value.emit_const(out, root);
                out.push(')');
                return;
            }
            if self.dir == DirMask::Both
                && self.tier == IntraTier::Normal
                && self.order == default_order
            {
                let _ = write!(out, "{root}::style::spec::Rule::p(");
                self.predicate.emit_const(out, root);
                out.push(',');
                self.value.emit_const(out, root);
                out.push(')');
                return;
            }
            let _ = write!(out, "{root}::style::spec::Rule::f(");
            self.predicate.emit_const(out, root);
            out.push(',');
            self.dir.emit_const(out, root);
            out.push(',');
            self.tier.emit_const(out, root);
            let _ = write!(out, ",{},", self.order.0);
            self.value.emit_const(out, root);
            out.push(')');
        }
    }

    impl EmitConst for TokenRule<OwnedStorage> {
        fn emit_const(&self, out: &mut String, root: &str) {
            let _ = write!(
                out,
                "{root}::style::spec::TokenRule::<{root}::storage::StaticStorage> {{ predicate: "
            );
            self.predicate.emit_const(out, root);
            out.push_str(", dir: ");
            self.dir.emit_const(out, root);
            out.push_str(", token: ");
            self.token.emit_const(out, root);
            out.push_str(", tier: ");
            self.tier.emit_const(out, root);
            out.push_str(", value: ");
            self.value.emit_const(out, root);
            out.push_str(" }");
        }
    }

    impl EmitConst for OwnedStyleSpec {
        fn emit_const(&self, out: &mut String, root: &str) {
            if self.is_empty() {
                let _ = write!(out, "{root}::style::spec::StaticStyleSpec::EMPTY");
                return;
            }
            if !self.predicate_flags.contains(PredicateFlags::RTL_RESOLVED) {
                if self.tokens.is_empty() && self.markers.is_empty() {
                    let _ = write!(out, "{root}::style::spec::StaticStyleSpec::from_rules(&[");
                    for (i, r) in self.rules.iter().enumerate() {
                        if i > 0 {
                            out.push(',');
                        }
                        r.emit_const(out, root);
                    }
                    out.push_str("])");
                    return;
                }
                let _ = write!(out, "{root}::style::spec::StaticStyleSpec::from_parts(&[");
                for (i, r) in self.rules.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    r.emit_const(out, root);
                }
                out.push_str("],&[");
                for (i, t) in self.tokens.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    t.emit_const(out, root);
                }
                out.push_str("],");
                self.markers.emit_const(out, root);
                out.push(')');
                return;
            }
            let _ = write!(out, "{root}::style::spec::StaticStyleSpec {{ rules: ");
            self.rules.emit_const(out, root);
            out.push_str(", tokens: ");
            self.tokens.emit_const(out, root);
            out.push_str(", markers: ");
            self.markers.emit_const(out, root);
            out.push_str(", present_mask: ");
            self.present_mask.emit_const(out, root);
            out.push_str(", predicate_flags: ");
            self.predicate_flags.emit_const(out, root);
            out.push_str(" }");
        }
    }
}
