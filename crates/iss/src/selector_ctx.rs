//! Zero-`unsafe` scoped runtime propagation for Tailwind CSS v4 Core Concepts states:
//! - `group` / `group/<name>` ancestor state & ARIA/data attribute propagation
//! - `peer` / `peer/<name>` preceding sibling state & ARIA/data attribute propagation
//! - Structural child positions (`first`, `last`, `only`, `odd`, `even`, `nth-*`, `nth-last-*`, `empty`)
//! - Direct-child (`*:*`) and all-descendant (`**:*`) cascade inheritance
//! - Relational `has-*`, negation `not-*`, and implicit ancestor `in-*` evaluation
//! - Scoped directionality (`dir_rtl`, `dir_ltr`, `with_direction`) and media preferences (`with_media_prefs`)
//! - Deterministic [`IssNodeState`] & [`IssGroupState`] hooks for both live interactive apps and static renders.


use iced::advanced::widget::tree::{self, Tree};

use iss_core::schema::{PropBitSet, PropId, PropValue};
use iss_core::storage::OwnedStorage;
use iss_core::values::{ColorExpr, LengthExpr};
use iss_core::{
    AttrKind, ChildPosition, IssDirection, IssThemeMode, NodeAttr, NodeStateFlags, Rule,
    SelectorAtom, SelectorEvalContext, SelectorMarkers, ViewportResolveCtx,
};

pub(crate) type OwnedRule = Rule<OwnedStorage>;
pub(crate) type OwnedMarkers = SelectorMarkers<OwnedStorage>;

/// Live or deterministic state flags plus optional ARIA/data attributes attached to a widget node
/// (e.g. `hovered`, `focused`, `checked`, `invalid`, `aria-expanded`, `data-state=open`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IssNodeState {
    flags: NodeStateFlags,
    /// Optional explicit scoped theme override: `0 = unset`, `1 = light`, `2 = dark`.
    theme_scope: u8,
    /// Contiguous `Vec<NodeAttr>` keeps empty states zero-allocation (`Vec::new()` is `const`)
    /// while supporting O(1) amortized pushes and single-allocation [`Self::from_parts`].
    attrs: Vec<NodeAttr>,
}

impl IssNodeState {
    pub const NONE: Self = Self {
        flags: NodeStateFlags::NONE,
        theme_scope: 0,
        attrs: Vec::new(),
    };

    #[inline]
    pub const fn new() -> Self {
        Self::NONE
    }

    #[inline]
    pub const fn from_flags(flags: NodeStateFlags) -> Self {
        Self {
            flags,
            theme_scope: 0,
            attrs: Vec::new(),
        }
    }

    /// Constructs an [`IssNodeState`] from state `flags` and an attribute iterator in a single
    /// allocation (zero allocations when `attrs` is empty).
    ///
    /// Duplicate `(kind, key)` entries follow last-write-wins semantics matching
    /// [`Self::with_data`] and [`Self::with_aria`].
    pub fn from_parts(
        flags: NodeStateFlags,
        attrs: impl IntoIterator<Item = NodeAttr>,
    ) -> Self {
        let iter = attrs.into_iter();
        let (lower, _) = iter.size_hint();
        let mut vec: Vec<NodeAttr> = if lower > 0 {
            Vec::with_capacity(lower)
        } else {
            Vec::new()
        };
        for attr in iter {
            if let Some(existing) = vec
                .iter_mut()
                .find(|a| a.kind == attr.kind && a.key == attr.key)
            {
                *existing = attr;
            } else {
                vec.push(attr);
            }
        }
        Self {
            flags,
            theme_scope: 0,
            attrs: vec,
        }
    }

    #[inline]
    pub const fn flags(&self) -> NodeStateFlags {
        self.flags
    }

    #[inline]
    pub const fn theme_scope_raw(&self) -> u8 {
        self.theme_scope
    }

    #[inline]
    pub fn attrs(&self) -> &[NodeAttr] {
        self.attrs.as_slice()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.flags.is_empty() && self.theme_scope == 0 && self.attrs.is_empty()
    }

    #[inline]
    pub fn union(mut self, other: Self) -> Self {
        self.flags = self.flags.union(other.flags);
        if other.theme_scope != 0 {
            self.theme_scope = other.theme_scope;
        }
        if !other.attrs.is_empty() {
            if self.attrs.is_empty() {
                self.attrs = other.attrs;
            } else {
                self.attrs.reserve(other.attrs.len());
                for attr in other.attrs {
                    self.push_attr(attr);
                }
            }
        }
        self
    }

    /// Appends or replaces an attribute `(kind, key)` in-place with amortized O(1) cost.
    #[inline]
    pub fn push_attr(&mut self, attr: NodeAttr) -> &mut Self {
        if let Some(existing) = self
            .attrs
            .iter_mut()
            .find(|a| a.kind == attr.kind && a.key == attr.key)
        {
            *existing = attr;
        } else {
            self.attrs.push(attr);
        }
        self
    }

    /// Appends or replaces a `data-<key>="<value>"` attribute in-place (`&mut self`).
    #[inline]
    pub fn push_data(&mut self, key: &str, value: &str) -> &mut Self {
        let name = key.strip_prefix("data-").unwrap_or(key);
        self.push_attr(NodeAttr::data(name, value))
    }

    /// Appends or replaces a boolean presence `data-<key>` attribute in-place (`&mut self`).
    #[inline]
    pub fn push_data_flag(&mut self, key: &str) -> &mut Self {
        let name = key.strip_prefix("data-").unwrap_or(key);
        self.push_attr(NodeAttr::data_flag(name))
    }

    /// Appends or replaces an `aria-<key>="<value>"` attribute in-place (`&mut self`).
    #[inline]
    pub fn push_aria(&mut self, key: &str, value: &str) -> &mut Self {
        let name = key.strip_prefix("aria-").unwrap_or(key);
        self.push_attr(NodeAttr::aria(name, value))
    }

    /// Appends or replaces a boolean `aria-<key>="true"` attribute in-place (`&mut self`).
    #[inline]
    pub fn push_aria_flag(&mut self, key: &str) -> &mut Self {
        self.push_aria(key, "true")
    }

    /// Extends attributes from an iterator in-place, pre-reserving from `size_hint`.
    pub fn extend_attrs(&mut self, attrs: impl IntoIterator<Item = NodeAttr>) -> &mut Self {
        let iter = attrs.into_iter();
        let (lower, _) = iter.size_hint();
        if lower > 0 {
            self.attrs.reserve(lower);
        }
        for attr in iter {
            self.push_attr(attr);
        }
        self
    }

    // Core interactive & form states
    #[inline] pub fn hovered(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::HOVER); self }
    #[inline] pub fn focused(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::FOCUS); self }
    #[inline] pub fn focus_within(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::FOCUS_WITHIN); self }
    #[inline] pub fn focus_visible(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::FOCUS_VISIBLE); self }
    #[inline] pub fn active(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::ACTIVE); self }
    #[inline] pub fn disabled(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::DISABLED); self }
    #[inline] pub fn enabled(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::ENABLED); self }
    #[inline] pub fn checked(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::CHECKED); self }
    #[inline] pub fn indeterminate(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::INDETERMINATE); self }
    #[inline] pub fn default_state(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::DEFAULT); self }
    #[inline] pub fn invalid(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::INVALID); self }
    #[inline] pub fn valid(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::VALID); self }
    #[inline] pub fn required(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::REQUIRED); self }
    #[inline] pub fn in_range(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::IN_RANGE); self }
    #[inline] pub fn out_of_range(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::OUT_OF_RANGE); self }
    #[inline] pub fn placeholder_shown(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::PLACEHOLDER_SHOWN); self }
    #[inline] pub fn autofill(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::AUTOFILL); self }
    #[inline] pub fn read_only(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::READ_ONLY); self }
    #[inline] pub fn open(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::OPEN); self }
    #[inline] pub fn inert(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::INERT); self }
    #[inline] pub fn visited(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::VISITED); self }
    #[inline] pub fn target(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::TARGET); self }
    #[inline] pub fn empty(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::EMPTY); self }
    #[inline] pub fn dark(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::DARK); self.theme_scope = 2; self }
    #[inline] pub fn light(mut self) -> Self { self.flags = self.flags.without(NodeStateFlags::DARK); self.theme_scope = 1; self }
    #[inline] pub fn starting(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::STARTING); self }
    #[inline] pub fn rtl(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::RTL); self }
    #[inline] pub fn ltr(mut self) -> Self { self.flags = self.flags.union(NodeStateFlags::LTR); self }

    // ARIA attributes
    #[inline]
    pub fn with_aria(mut self, key: &str, value: &str) -> Self {
        let name = key.strip_prefix("aria-").unwrap_or(key);
        self.push_attr(NodeAttr::aria(name, value));
        self
    }

    #[inline]
    pub fn with_aria_flag(self, key: &str) -> Self {
        self.with_aria(key, "true")
    }

    #[inline] pub fn aria_busy(self) -> Self { self.with_aria("busy", "true") }
    #[inline] pub fn aria_checked(self) -> Self { self.with_aria("checked", "true") }
    #[inline] pub fn aria_disabled(self) -> Self { self.with_aria("disabled", "true") }
    #[inline] pub fn aria_expanded(self) -> Self { self.with_aria("expanded", "true") }
    #[inline] pub fn aria_hidden(self) -> Self { self.with_aria("hidden", "true") }
    #[inline] pub fn aria_invalid(self) -> Self { self.with_aria("invalid", "true") }
    #[inline] pub fn aria_pressed(self) -> Self { self.with_aria("pressed", "true") }
    #[inline] pub fn aria_readonly(self) -> Self { self.with_aria("readonly", "true") }
    #[inline] pub fn aria_required(self) -> Self { self.with_aria("required", "true") }
    #[inline] pub fn aria_selected(self) -> Self { self.with_aria("selected", "true") }

    // Data attributes
    #[inline]
    pub fn with_data(mut self, key: &str, value: &str) -> Self {
        let name = key.strip_prefix("data-").unwrap_or(key);
        self.push_attr(NodeAttr::data(name, value));
        self
    }

    #[inline]
    pub fn with_data_flag(mut self, key: &str) -> Self {
        let name = key.strip_prefix("data-").unwrap_or(key);
        self.push_attr(NodeAttr::data_flag(name));
        self
    }
}

/// Deterministic group/ancestor state snapshot usable with [`crate::IssContext`] or scoped tests.
#[derive(Debug, Clone, Default)]
pub struct IssGroupState {
    pub unnamed_group: NodeStateFlags,
    pub unnamed_group_attrs: Vec<NodeAttr>,
    pub named_groups: Vec<(String, NodeStateFlags)>,
    pub named_group_attrs: Vec<(String, Vec<NodeAttr>)>,
    pub ancestor_states: NodeStateFlags,
    pub ancestor_attrs: Vec<NodeAttr>,
    pub direction: Option<IssDirection>,
}

impl IssGroupState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_group(mut self, state: IssNodeState) -> Self {
        self.unnamed_group = self.unnamed_group.union(state.flags());
        self.ancestor_states = self.ancestor_states.union(state.flags());
        if !state.attrs().is_empty() {
            self.unnamed_group_attrs.extend_from_slice(state.attrs());
            self.ancestor_attrs.extend_from_slice(state.attrs());
        }
        self
    }

    pub fn with_named_group(mut self, name: &str, state: IssNodeState) -> Self {
        let key = name.to_owned();
        if let Some(entry) = self.named_groups.iter_mut().find(|(n, _)| *n == key) {
            entry.1 = entry.1.union(state.flags());
        } else {
            self.named_groups.push((key.clone(), state.flags()));
        }
        if !state.attrs().is_empty() {
            if let Some(entry) = self.named_group_attrs.iter_mut().find(|(n, _)| *n == key) {
                entry.1.extend_from_slice(state.attrs());
            } else {
                self.named_group_attrs.push((key, state.attrs().to_vec()));
            }
            self.ancestor_attrs.extend_from_slice(state.attrs());
        }
        self.ancestor_states = self.ancestor_states.union(state.flags());
        self
    }

    pub fn with_ancestor(mut self, state: IssNodeState) -> Self {
        self.ancestor_states = self.ancestor_states.union(state.flags());
        if !state.attrs().is_empty() {
            self.ancestor_attrs.extend_from_slice(state.attrs());
        }
        self
    }

    pub fn with_direction(mut self, direction: IssDirection) -> Self {
        self.direction = Some(direction);
        self
    }
}

/// Tree-stored dynamic selector metadata embedded inside unified [`crate::iss_box::IssBoxTreeState`].
#[derive(Debug, Clone)]
pub(crate) struct IssSelectorTreeState {
    pub(crate) markers: OwnedMarkers,
    pub(crate) forced_states: NodeStateFlags,
    pub(crate) forced_attrs: Option<Box<[NodeAttr]>>,
    pub(crate) is_empty: bool,
    pub(crate) may_be_hidden: bool,
    pub(crate) last_hidden: bool,
    /// True when this node's visual appearance depends on cursor hover/active/group/peer state.
    pub(crate) hover_sensitive: bool,
    /// True when any conditional branch on this node can set `mix-blend-*`, `isolate`,
    /// non-zero `z-index`, or `backdrop-*` (disqualifying `single_pass` backdrop promotion).
    pub(crate) has_single_pass_hazard: bool,
}

impl IssSelectorTreeState {
    pub(crate) fn new(
        markers: OwnedMarkers,
        forced_states: NodeStateFlags,
        forced_attrs: Option<Box<[NodeAttr]>>,
        is_empty: bool,
        may_be_hidden: bool,
    ) -> Self {
        Self {
            markers,
            forced_states,
            forced_attrs,
            is_empty,
            may_be_hidden,
            last_hidden: false,
            hover_sensitive: true,
            has_single_pass_hazard: false,
        }
    }

    #[inline]
    pub(crate) fn with_hints(
        mut self,
        hover_sensitive: bool,
        has_single_pass_hazard: bool,
    ) -> Self {
        self.hover_sensitive = hover_sensitive;
        self.has_single_pass_hazard = has_single_pass_hazard;
        self
    }

    #[inline]
    pub(crate) fn attrs_slice(&self) -> &[NodeAttr] {
        self.forced_attrs.as_deref().unwrap_or(&[])
    }
}

#[derive(Debug, Clone)]
pub(crate) struct AncestorFrame {
    pub(crate) markers: OwnedMarkers,
    pub(crate) self_states: NodeStateFlags,
    pub(crate) desc_states: NodeStateFlags,
    pub(crate) self_attrs: Vec<NodeAttr>,
}

#[derive(Debug, Clone)]
pub(crate) struct PeerSnapshot {
    pub(crate) markers: OwnedMarkers,
    pub(crate) self_states: NodeStateFlags,
    pub(crate) desc_states: NodeStateFlags,
    pub(crate) self_attrs: Vec<NodeAttr>,
}

static NEXT_SHARED_RULES_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

const SHARED_RULES_HOVER: u8 = 1 << 0;
const SHARED_RULES_COMB: u8 = 1 << 1;
const SHARED_RULES_HAS_ATTR: u8 = 1 << 2;

/// Immutable reference-counted rule slice with a monotonic ABA-free ID and precomputed
/// predicate flags (`hover`, nested combinators, `has-aria-*`/`has-data-*`) so
/// `ChildSelectorGuard::enter` and `compute_resolve_env_key` run in O(1) with zero clones
/// and zero `fmt::Debug` formatting.
#[derive(Debug, Clone)]
pub(crate) struct SharedRules {
    id: u64,
    flags: u8,
    rules: std::sync::Arc<[OwnedRule]>,
}

impl Default for SharedRules {
    #[inline]
    fn default() -> Self {
        Self::empty()
    }
}

impl SharedRules {
    #[inline]
    pub(crate) fn empty() -> Self {
        static EMPTY: std::sync::OnceLock<std::sync::Arc<[OwnedRule]>> =
            std::sync::OnceLock::new();
        let rules = EMPTY.get_or_init(|| std::sync::Arc::from(Vec::<OwnedRule>::new()));
        Self {
            id: 0,
            flags: 0,
            rules: std::sync::Arc::clone(rules),
        }
    }

    pub(crate) fn from_vec(rules: Vec<OwnedRule>) -> Self {
        if rules.is_empty() {
            return Self::empty();
        }
        let mut flags = 0u8;
        for r in &rules {
            if r.predicate.state_mask.contains(NodeStateFlags::HOVER)
                || r.predicate.state_mask.contains(NodeStateFlags::ACTIVE)
                || r.predicate
                    .chain
                    .iter()
                    .any(iss_core::style::spec_api::atom_is_hover_or_active)
            {
                flags |= SHARED_RULES_HOVER;
            }
            for a in r.predicate.chain.iter() {
                if matches!(a, SelectorAtom::DirectChild | SelectorAtom::AllDescendants) {
                    flags |= SHARED_RULES_COMB;
                }
                if matches!(
                    a,
                    SelectorAtom::HasArbitrary(_)
                        | SelectorAtom::GroupHasArbitrary { .. }
                        | SelectorAtom::PeerHasArbitrary { .. }
                        | SelectorAtom::Attr {
                            target: iss_core::AttrTarget::HasDescendant
                                | iss_core::AttrTarget::NotHasDescendant,
                            ..
                        }
                ) {
                    flags |= SHARED_RULES_HAS_ATTR;
                }
            }
        }
        let id = NEXT_SHARED_RULES_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self {
            id,
            flags,
            rules: std::sync::Arc::from(rules),
        }
    }

    #[inline]
    pub(crate) const fn id(&self) -> u64 {
        self.id
    }

    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    #[inline]
    pub(crate) fn as_slice(&self) -> &[OwnedRule] {
        &self.rules
    }

    #[inline]
    pub(crate) const fn has_hover(&self) -> bool {
        (self.flags & SHARED_RULES_HOVER) != 0
    }

    #[inline]
    pub(crate) const fn has_combinator(&self) -> bool {
        (self.flags & SHARED_RULES_COMB) != 0
    }

    #[inline]
    pub(crate) const fn has_attr_selector(&self) -> bool {
        (self.flags & SHARED_RULES_HAS_ATTR) != 0
    }
}

#[inline]
fn empty_peers_arc() -> std::sync::Arc<[PeerSnapshot]> {
    static EMPTY: std::sync::OnceLock<std::sync::Arc<[PeerSnapshot]>> = std::sync::OnceLock::new();
    std::sync::Arc::clone(EMPTY.get_or_init(|| std::sync::Arc::from(Vec::<PeerSnapshot>::new())))
}

#[derive(Debug, Clone)]
pub(crate) struct DirectChildFrame {
    pub(crate) pos: Option<ChildPosition>,
    pub(crate) direct_ops: SharedRules,
    pub(crate) peers: std::sync::Arc<[PeerSnapshot]>,
    pub(crate) peers_len: usize,
}

impl DirectChildFrame {
    #[inline]
    pub(crate) fn peers_slice(&self) -> &[PeerSnapshot] {
        &self.peers[..self.peers_len]
    }
}

#[derive(Default)]
pub(crate) struct SelectorTls {
    ancestors: Vec<AncestorFrame>,
    descendant_ops_stack: Vec<SharedRules>,
    pending_direct_ops: SharedRules,
    current_direct: Option<DirectChildFrame>,
    pub(crate) media_override: Option<ViewportResolveCtx>,
}

/// Zero-overhead RAII guard set during `update()` on ancestors carrying `has-*` selectors so
/// descendants still request redraw on hover transitions while non-`has-*` subtrees stay silent.
pub(crate) struct DescendantHoverObserverGuard(bool);

impl DescendantHoverObserverGuard {
    #[inline]
    pub(crate) fn enter(active: bool) -> Self {
        if active {
            crate::frame_context::FrameContext::with(|ctx| {
                ctx.descendant_hover_observers
                    .set(ctx.descendant_hover_observers.get() + 1);
            });
        }
        Self(active)
    }
}

impl Drop for DescendantHoverObserverGuard {
    #[inline]
    fn drop(&mut self) {
        if self.0 {
            let _ = crate::frame_context::FrameContext::try_with(|ctx| {
                ctx.descendant_hover_observers
                    .set(ctx.descendant_hover_observers.get().saturating_sub(1));
            });
        }
    }
}

/// Compact 20-byte `Copy` surface hint stored in `Tree::state` on fast-path native containers
/// when a child might receive outer `*:*` padding/surface defaults from a parent container.
#[derive(Debug, Clone, Copy)]
pub(crate) struct IssNativeStyleHint {
    pub(crate) bg: iss_core::IssColor,
    pub(crate) border_color: iss_core::IssColor,
    pub(crate) text_color: iss_core::IssColor,
    pub(crate) bw_q4: u16,
    pub(crate) radius_q2: [u8; 4],
    /// Bitflags: 0=has_bg, 1=has_border_color, 2=has_bw, 3=has_radius, 4=has_text_color,
    /// bits 8..11 = pad_mask (top, right, bottom, left).
    pub(crate) flags: u16,
    /// Compact 32-bit fingerprint of shadow preset, exact authored radii, and opacity.
    #[cfg(feature = "wgpu")]
    pub(crate) extra_hash: u32,
}

const _: () = assert!(core::mem::size_of::<IssNativeStyleHint>() <= 24);

impl IssNativeStyleHint {
    const HAS_BG: u16 = 1 << 0;
    const HAS_BC: u16 = 1 << 1;
    const HAS_BW: u16 = 1 << 2;
    const HAS_RAD: u16 = 1 << 3;
    const HAS_TC: u16 = 1 << 4;

    #[inline]
    pub(crate) const fn has_visual(&self) -> bool {
        (self.flags & (Self::HAS_BG | Self::HAS_BW | Self::HAS_TC)) != 0
    }

    #[inline]
    pub(crate) fn from_parts(
        bg: Option<iss_core::IssColor>,
        border_color: Option<iss_core::IssColor>,
        border_width: Option<f32>,
        border_radius: Option<iss_core::AuthoredCorners>,
        text_color: Option<iss_core::IssColor>,
        pad_mask: u8,
    ) -> Self {
        let mut flags = (u16::from(pad_mask & 0x0f)) << 8;
        let bg_c = match bg {
            Some(c) => { flags |= Self::HAS_BG; c }
            None => iss_core::IssColor::TRANSPARENT,
        };
        let bc_c = match border_color {
            Some(c) => { flags |= Self::HAS_BC; c }
            None => iss_core::IssColor::TRANSPARENT,
        };
        let tc_c = match text_color {
            Some(c) => { flags |= Self::HAS_TC; c }
            None => iss_core::IssColor::TRANSPARENT,
        };
        let bw_q4 = match border_width {
            Some(w) => { flags |= Self::HAS_BW; (w.clamp(0.0, 2000.0) * 16.0).round() as u16 }
            None => 0,
        };
        let radius_q2 = match border_radius {
            Some(corners) => {
                let [tl, tr, br, bl] = corners.resolve_px_only().to_array();
                flags |= Self::HAS_RAD;
                [
                    (tl.clamp(0.0, 127.0) * 2.0).round() as u8,
                    (tr.clamp(0.0, 127.0) * 2.0).round() as u8,
                    (br.clamp(0.0, 127.0) * 2.0).round() as u8,
                    (bl.clamp(0.0, 127.0) * 2.0).round() as u8,
                ]
            }
            None => [0; 4],
        };
        Self {
            bg: bg_c,
            border_color: bc_c,
            text_color: tc_c,
            bw_q4,
            radius_q2,
            flags,
            #[cfg(feature = "wgpu")]
            extra_hash: 0,
        }
    }

    #[inline]
    pub(crate) const fn with_extra_hash(self, extra_hash: u32) -> Self {
        #[cfg(feature = "wgpu")]
        {
            let mut this = self;
            this.extra_hash = extra_hash;
            this
        }
        #[cfg(not(feature = "wgpu"))]
        {
            let _ = extra_hash;
            self
        }
    }

    #[cfg(feature = "wgpu")]
    #[inline]
    pub(crate) fn visual_hash(&self) -> u64 {
        let mix = |acc: u64, v: u64| {
            acc.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .wrapping_add(v ^ (v >> 30))
        };
        let mut h: u64 = 0x4A71_C047_u64;
        h = mix(h, u64::from(self.flags));
        h = mix(h, u64::from(u32::from_le_bytes([self.bg.r, self.bg.g, self.bg.b, self.bg.a])));
        h = mix(
            h,
            u64::from(u32::from_le_bytes([
                self.border_color.r,
                self.border_color.g,
                self.border_color.b,
                self.border_color.a,
            ])),
        );
        h = mix(
            h,
            u64::from(u32::from_le_bytes([
                self.text_color.r,
                self.text_color.g,
                self.text_color.b,
                self.text_color.a,
            ])),
        );
        h = mix(h, u64::from(self.bw_q4));
        h = mix(h, u64::from(u32::from_le_bytes(self.radius_q2)));
        h = mix(h, u64::from(self.extra_hash));
        h
    }

    /// Materializes this static native child's own base declarations into an [`iss_core::IssStyle`]
    /// so an enclosing `*:*` host resolves inherited `direct_ops` + `desc_ops` against the child's
    /// own style in ONE unified cascade pass (respecting `!important`, specificity, and `origin`).
    pub(crate) fn to_child_base_style(self) -> iss_core::IssStyle {
        let mut rules = Vec::new();
        if (self.flags & Self::HAS_BG) != 0 {
            rules.push(Rule::base(PropValue::BackgroundColor(ColorExpr::Solid(
                self.bg,
            ))));
        }
        if (self.flags & Self::HAS_BC) != 0 {
            let c = ColorExpr::Solid(self.border_color);
            rules.push(Rule::base(PropValue::BorderTopColor(c.clone())));
            rules.push(Rule::base(PropValue::BorderRightColor(c.clone())));
            rules.push(Rule::base(PropValue::BorderBottomColor(c.clone())));
            rules.push(Rule::base(PropValue::BorderLeftColor(c)));
        }
        if (self.flags & Self::HAS_BW) != 0 {
            let px = LengthExpr::Px(f32::from(self.bw_q4) / 16.0);
            rules.push(Rule::base(PropValue::BorderTopWidth(px.clone())));
            rules.push(Rule::base(PropValue::BorderRightWidth(px.clone())));
            rules.push(Rule::base(PropValue::BorderBottomWidth(px.clone())));
            rules.push(Rule::base(PropValue::BorderLeftWidth(px)));
        }
        if (self.flags & Self::HAS_RAD) != 0 {
            let [tl, tr, br, bl] = self.radius_q2;
            rules.push(Rule::base(PropValue::BorderTopLeftRadius(
                iss_core::values::CornerRadiusExpr::px(f32::from(tl) / 2.0),
            )));
            rules.push(Rule::base(PropValue::BorderTopRightRadius(
                iss_core::values::CornerRadiusExpr::px(f32::from(tr) / 2.0),
            )));
            rules.push(Rule::base(PropValue::BorderBottomRightRadius(
                iss_core::values::CornerRadiusExpr::px(f32::from(br) / 2.0),
            )));
            rules.push(Rule::base(PropValue::BorderBottomLeftRadius(
                iss_core::values::CornerRadiusExpr::px(f32::from(bl) / 2.0),
            )));
        }
        if (self.flags & Self::HAS_TC) != 0 {
            rules.push(Rule::base(PropValue::Color(ColorExpr::Solid(
                self.text_color,
            ))));
        }
        iss_core::IssStyle::from_rules(rules)
    }

    /// Clears inherited padding on sides where the inner native `Container` already applies its
    /// own padding, preventing double-padding on the outer `*:*` host.
    pub(crate) fn clear_child_padded_sides(&self, target: &mut iss_core::IssStyle) {
        let pad_mask = ((self.flags >> 8) & 0x0f) as u8;
        if pad_mask == 0 {
            return;
        }
        let mut remove = PropBitSet::EMPTY;
        if (pad_mask & 1) != 0 {
            remove.insert(PropId::PaddingTop);
        }
        if (pad_mask & 2) != 0 {
            remove.insert(PropId::PaddingRight);
        }
        if (pad_mask & 4) != 0 {
            remove.insert(PropId::PaddingBottom);
        }
        if (pad_mask & 8) != 0 {
            remove.insert(PropId::PaddingLeft);
        }
        *target = target.without_props(remove);
    }
}

/// RAII guard suppressing a direct child's inner native `Container` background/border paint
/// while an enclosing `*:*` host renders the merged surface on the outer bounds.
pub(crate) struct SuppressNativeChildSurfaceGuard(bool);

impl SuppressNativeChildSurfaceGuard {
    #[inline]
    pub(crate) fn enter(suppress: bool) -> Self {
        let prev = crate::frame_context::FrameContext::with(|ctx| {
            ctx.suppress_native_child_surface.replace(suppress)
        });
        Self(prev)
    }
}

impl Drop for SuppressNativeChildSurfaceGuard {
    #[inline]
    fn drop(&mut self) {
        let _ = crate::frame_context::FrameContext::try_with(|ctx| {
            ctx.suppress_native_child_surface.set(self.0);
        });
    }
}

#[inline]
pub(crate) fn is_suppressing_native_child_surface() -> bool {
    crate::frame_context::FrameContext::with(|ctx| ctx.suppress_native_child_surface.get())
}

/// Consumes a one-shot native child surface suppression flag inside a direct child's
/// `Container::style` closure so deeper `IssNativeContainer` descendants are never suppressed.
#[inline]
pub(crate) fn take_suppress_native_child_surface() -> bool {
    crate::frame_context::FrameContext::with(|ctx| ctx.suppress_native_child_surface.replace(false))
}

/// Fast O(1) check returning `true` only when a selector scope is active on the current thread.
#[inline]
pub(crate) fn has_active_selector_context() -> bool {
    crate::frame_context::FrameContext::with(|ctx| ctx.selector_active_depth.get() > 0)
}

/// Returns `true` when an enclosing ancestor pushed `*:*` direct-child or `**:*` descendant ops.
/// Costs a single thread-local `Cell::get()` when no selector scope is active.
#[inline]
pub(crate) fn has_active_inherited_ops() -> bool {
    if !has_active_selector_context() {
        return false;
    }
    crate::frame_context::FrameContext::with(|ctx| {
        let st = ctx.selector_tls.borrow();
        !st.descendant_ops_stack.is_empty()
            || st
                .current_direct
                .as_ref()
                .is_some_and(|d| !d.direct_ops.is_empty())
    })
}

/// Returns `true` if `style` has any hover/active variant key, group/peer marker, or hover/active
/// selector chain.
#[inline]
pub(crate) fn style_has_hover_or_active_dependency(style: &iss_core::IssStyle) -> bool {
    style.has_hover_or_active_rule()
}

/// Returns `true` if `style` has any `focus-within` selector chain.
#[inline]
pub(crate) fn style_has_focus_within(style: &iss_core::IssStyle) -> bool {
    style.has_focus_within_rule()
}

/// Returns `true` when an enclosing ancestor pushed `*:*`/`**:*` ops sensitive to hover/active,
/// or an enclosing `has-*` ancestor is observing descendant states.
#[inline]
pub(crate) fn has_active_inherited_hover_ops() -> bool {
    if crate::frame_context::FrameContext::with(|ctx| ctx.descendant_hover_observers.get() > 0) {
        return true;
    }
    if !has_active_selector_context() {
        return false;
    }
    crate::frame_context::FrameContext::with(|ctx| {
        let st = ctx.selector_tls.borrow();
        st.descendant_ops_stack.iter().any(SharedRules::has_hover)
            || st
                .current_direct
                .as_ref()
                .is_some_and(|frame| frame.direct_ops.has_hover())
    })
}

/// Returns `true` when an enclosing ancestor pushed `*:*`/`**:*` ops with `has-aria-*` or
/// `has-data-*` descendant attribute selectors.
#[inline]
pub(crate) fn has_active_inherited_has_attr_ops() -> bool {
    if !has_active_selector_context() {
        return false;
    }
    crate::frame_context::FrameContext::with(|ctx| {
        let st = ctx.selector_tls.borrow();
        st.descendant_ops_stack
            .iter()
            .any(SharedRules::has_attr_selector)
            || st
                .current_direct
                .as_ref()
                .is_some_and(|frame| frame.direct_ops.has_attr_selector())
    })
}

/// Resolves the ambient dark-mode state honoring `dark_scope()`/`light_scope()` first,
/// then falling back to `IssViewport::is_dark` (`System` mode from `with_media_prefs`).
#[inline]
pub(crate) fn current_effective_dark() -> bool {
    if let Some(explicit) = crate::theme_scope::current_theme_scope() {
        return explicit;
    }
    crate::frame_context::FrameContext::with(|ctx| {
        if !ctx.has_media_override.get() {
            return false;
        }
        ctx.selector_tls
            .borrow()
            .media_override
            .is_some_and(|vp| matches!(vp.theme_mode, IssThemeMode::System) && vp.is_dark)
    })
}

/// Returns the active viewport dimensions `(width, height)` from `with_media_prefs`
/// (defaulting to `(1280.0, 720.0)` when no media viewport override is active).
#[inline]
pub(crate) fn current_media_viewport_dims() -> (f32, f32) {
    crate::frame_context::FrameContext::with(|ctx| {
        if !ctx.has_media_override.get() {
            return (1280.0, 720.0);
        }
        ctx.selector_tls
            .borrow()
            .media_override
            .map_or((1280.0, 720.0), |vp| {
                (
                    if vp.width > 0.0 { vp.width } else { 1280.0 },
                    if vp.height > 0.0 { vp.height } else { 720.0 },
                )
            })
    })
}

#[inline]
pub(crate) fn inc_selector_depth() {
    crate::frame_context::FrameContext::with(|ctx| {
        ctx.selector_active_depth
            .set(ctx.selector_active_depth.get() + 1);
    });
}

#[inline]
pub(crate) fn dec_selector_depth() {
    crate::frame_context::FrameContext::with(|ctx| {
        ctx.selector_active_depth
            .set(ctx.selector_active_depth.get().saturating_sub(1));
    });
}

/// Resolves whether a node's own state flags, explicit `.dark()`/`.light()` scope, or
/// `data-*` attributes establish a dark (`Some(true)`) or light (`Some(false)`) theme override.
pub(crate) fn resolve_node_theme_override(
    self_states: NodeStateFlags,
    self_attrs: &[NodeAttr],
    theme_scope_raw: u8,
    theme_mode: IssThemeMode,
) -> Option<bool> {
    if theme_scope_raw == 2 {
        return Some(true);
    }
    if theme_scope_raw == 1 {
        return Some(false);
    }
    if self_states.contains(NodeStateFlags::DARK) {
        return Some(true);
    }
    if !self_attrs.is_empty() {
        let (target_key, target_val) = match theme_mode {
            IssThemeMode::DataAttribute { name, value } => {
                (name.strip_prefix("data-").unwrap_or(name), value)
            }
            IssThemeMode::System | IssThemeMode::Class => ("theme", "dark"),
        };
        for attr in self_attrs {
            if attr.kind == AttrKind::Data && attr.key.as_str() == target_key {
                return Some(attr.value.as_str() == target_val);
            }
        }
    }
    None
}

#[inline]
pub(crate) fn is_selector_tree_may_hide(tree: &Tree) -> bool {
    let inner = crate::iss_box::unwrap_transparent_scopes(tree);
    crate::iss_box::downcast_box_tree_state(inner)
        .and_then(|st| st.selector.as_deref())
        .is_some_and(|sel| sel.may_be_hidden)
        || crate::typography::is_iss_text_tree_may_hide(inner)
}

#[inline]
pub(crate) fn is_selector_tree_hidden(tree: &Tree) -> bool {
    let inner = crate::iss_box::unwrap_transparent_scopes(tree);
    crate::iss_box::downcast_box_tree_state(inner)
        .and_then(|st| st.selector.as_deref())
        .is_some_and(|sel| sel.last_hidden)
        || crate::typography::is_iss_text_tree_hidden(inner)
}

/// Fast O(1) check returning `true` when an enclosing `dir_rtl` / `with_direction(Rtl)` scope is active.
#[inline]
pub fn is_current_direction_rtl() -> bool {
    crate::frame_context::FrameContext::with(|ctx| ctx.current_dir_rtl.get())
}

/// Returns the active ambient writing direction (`IssDirection::Rtl` inside `dir_rtl` /
/// `with_direction(IssDirection::Rtl, ...)`, otherwise `IssDirection::Ltr`).
#[inline]
pub fn current_direction() -> IssDirection {
    if is_current_direction_rtl() {
        IssDirection::Rtl
    } else {
        IssDirection::Ltr
    }
}

/// RAII guard setting the active writing direction (`LTR` / `RTL`) on the current thread.
pub(crate) struct DirectionGuard(bool);

impl DirectionGuard {
    #[inline]
    pub(crate) fn enter(dir: IssDirection) -> Self {
        let prev = crate::frame_context::FrameContext::with(|ctx| {
            let p = ctx.current_dir_rtl.replace(dir.is_rtl());
            ctx.selector_active_depth
                .set(ctx.selector_active_depth.get() + 1);
            p
        });
        Self(prev)
    }
}

impl Drop for DirectionGuard {
    #[inline]
    fn drop(&mut self) {
        let _ = crate::frame_context::FrameContext::try_with(|ctx| {
            ctx.current_dir_rtl.set(self.0);
            ctx.selector_active_depth
                .set(ctx.selector_active_depth.get().saturating_sub(1));
        });
    }
}

/// Returns the union of descendant [`NodeStateFlags`] across `tree` in O(1) via bottom-up
/// [`crate::iss_box::SubtreeFlags::desc_states`] (for `has-*` / `group-has-*` / `focus-within`).
#[inline]
pub(crate) fn subtree_node_states(tree: &Tree) -> NodeStateFlags {
    crate::iss_box::read_subtree_flags(tree).desc_node_states()
}

/// Collects descendant ARIA/data attributes (for `has-aria-*` / `has-data-*`), pruning every
/// subtree whose bottom-up `SubtreeFlags` reports zero attributes in O(1).
pub(crate) fn subtree_node_attrs(tree: &Tree) -> Vec<NodeAttr> {
    if !crate::iss_box::read_subtree_flags(tree).has_desc_attrs() {
        return Vec::new();
    }
    fn collect(tree: &Tree, out: &mut Vec<NodeAttr>) {
        if !crate::iss_box::read_subtree_flags(tree).has_desc_attrs() {
            return;
        }
        if let Some(st) = crate::iss_box::downcast_box_tree_state(tree) {
            let attrs = st.attrs_slice();
            if !attrs.is_empty() {
                out.extend_from_slice(attrs);
            }
        }
        for child in &tree.children {
            collect(child, out);
        }
    }
    let mut out = Vec::new();
    collect(tree, &mut out);
    out
}

/// Extracts peer metadata from a direct sibling's [`Tree`] if it carries `peer` or `peer/<name>`.
pub(crate) fn sibling_peer_snapshot(tree: &Tree) -> Option<PeerSnapshot> {
    let inner = crate::iss_box::unwrap_transparent_scopes(tree);
    if let Some(st) = crate::iss_box::downcast_box_tree_state(inner) {
        let markers = st.markers();
        if markers.has_any_peer() {
            let desc_states = inner
                .children
                .iter()
                .fold(NodeStateFlags::NONE, |acc, c| acc.union(subtree_node_states(c)));
            return Some(PeerSnapshot {
                markers,
                self_states: st.effective_self_states(),
                desc_states,
                self_attrs: st.attrs_slice().to_vec(),
            });
        }
    }
    None
}

/// Flat O(P + N) preceding-peer storage backed by `Arc<[PeerSnapshot]>` so entering a child
/// scope clones only an `Arc` handle + `usize` prefix length (O(1), zero `Vec` clones).
#[derive(Debug, Clone)]
pub(crate) struct PrecedingPeers {
    peers: std::sync::Arc<[PeerSnapshot]>,
    prefix_lens: Vec<usize>,
}

impl PrecedingPeers {
    #[inline]
    pub(crate) fn slice_arc_for_child(&self, idx: usize) -> (std::sync::Arc<[PeerSnapshot]>, usize) {
        let len = self.prefix_lens.get(idx).copied().unwrap_or(0);
        (std::sync::Arc::clone(&self.peers), len)
    }
}

/// Precomputes preceding peer snapshots for each child index `0..n` in flat O(P + N) space.
/// Returns `None` with zero allocations when no sibling is marked as a `peer`.
pub(crate) fn collect_preceding_peers_flat(child_trees: &[Tree]) -> Option<PrecedingPeers> {
    let mut peers: Vec<PeerSnapshot> = Vec::new();
    let mut prefix_lens: Vec<usize> = Vec::new();
    for (i, t) in child_trees.iter().enumerate() {
        if !peers.is_empty() {
            prefix_lens.push(peers.len());
        }
        if let Some(p) = sibling_peer_snapshot(t) {
            if prefix_lens.is_empty() {
                prefix_lens.resize(i + 1, 0);
            }
            peers.push(p);
        }
    }
    if peers.is_empty() {
        return None;
    }
    Some(PrecedingPeers {
        peers: std::sync::Arc::from(peers),
        prefix_lens,
    })
}

/// Returns `true` if a child tree (unwrapping transparent theme/dir scopes) is a dynamic [`crate::IssBox`].
#[inline]
pub(crate) fn is_selector_tree(tree: &Tree) -> bool {
    crate::iss_box::unwrap_transparent_scopes(tree).tag
        == tree::Tag::of::<crate::iss_box::IssDynamicBoxTag>()
}

/// Takes any pending `*:*` direct-child entries handed off by an enclosing container box.
pub(crate) fn take_pending_direct_ops() -> SharedRules {
    if !has_active_selector_context() {
        return SharedRules::empty();
    }
    crate::frame_context::FrameContext::with(|ctx| {
        core::mem::take(&mut ctx.selector_tls.borrow_mut().pending_direct_ops)
    })
}

/// RAII guard pushing ancestor group/state/attr info and optional `**:*` / pending `*:*` ops.
pub(crate) struct AncestorScopeGuard {
    pushed_ancestor: bool,
    pushed_desc_ops: bool,
    prev_dir_rtl: Option<bool>,
    _theme_guard: crate::theme_scope::ThemeScopeGuard,
    prev_pending_direct: SharedRules,
    prev_current_direct: Option<DirectChildFrame>,
}

impl AncestorScopeGuard {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn enter(
        markers: OwnedMarkers,
        self_states: NodeStateFlags,
        desc_states: NodeStateFlags,
        self_attrs: Vec<NodeAttr>,
        desc_attrs: Vec<NodeAttr>,
        descendant_ops: SharedRules,
        direct_ops: SharedRules,
        content_is_layout_delegate: bool,
        theme_scope_raw: u8,
    ) -> Self {
        let (prev_dir_rtl, active_mode) = crate::frame_context::FrameContext::with(|ctx| {
            ctx.selector_active_depth
                .set(ctx.selector_active_depth.get() + 1);
            let prev_dir = if self_states.contains(NodeStateFlags::RTL) {
                Some(ctx.current_dir_rtl.replace(true))
            } else if self_states.contains(NodeStateFlags::LTR) {
                Some(ctx.current_dir_rtl.replace(false))
            } else {
                None
            };
            let mode = ctx
                .selector_tls
                .borrow()
                .media_override
                .map_or(IssThemeMode::System, |v| v.theme_mode);
            (prev_dir, mode)
        });
        let theme_guard = match resolve_node_theme_override(
            self_states,
            &self_attrs,
            theme_scope_raw,
            active_mode,
        ) {
            Some(is_dark) => crate::theme_scope::ThemeScopeGuard::enter(is_dark),
            None => crate::theme_scope::ThemeScopeGuard::none(),
        };
        crate::frame_context::FrameContext::with(|ctx| {
            let mut st = ctx.selector_tls.borrow_mut();
            let pushed_ancestor = !markers.is_empty()
                || !self_states.is_empty()
                || !desc_states.is_empty()
                || !self_attrs.is_empty()
                || !desc_attrs.is_empty();
            if pushed_ancestor {
                st.ancestors.push(AncestorFrame {
                    markers,
                    self_states,
                    desc_states,
                    self_attrs,
                });
            }
            let pushed_desc_ops = !descendant_ops.is_empty();
            if pushed_desc_ops {
                st.descendant_ops_stack.push(descendant_ops);
            }
            let prev_pending_direct = core::mem::take(&mut st.pending_direct_ops);
            let prev_current_direct = st.current_direct.take();
            if content_is_layout_delegate {
                st.pending_direct_ops = direct_ops;
            } else {
                st.current_direct = Some(DirectChildFrame {
                    pos: Some(ChildPosition::new(0, 1)),
                    direct_ops,
                    peers: empty_peers_arc(),
                    peers_len: 0,
                });
            }
            Self {
                pushed_ancestor,
                pushed_desc_ops,
                prev_dir_rtl,
                _theme_guard: theme_guard,
                prev_pending_direct,
                prev_current_direct,
            }
        })
    }
}

impl Drop for AncestorScopeGuard {
    fn drop(&mut self) {
        let _ = crate::frame_context::FrameContext::try_with(|ctx| {
            if let Some(prev) = self.prev_dir_rtl {
                ctx.current_dir_rtl.set(prev);
            }
            {
                let mut st = ctx.selector_tls.borrow_mut();
                if self.pushed_ancestor {
                    st.ancestors.pop();
                }
                if self.pushed_desc_ops {
                    st.descendant_ops_stack.pop();
                }
                st.pending_direct_ops = core::mem::take(&mut self.prev_pending_direct);
                st.current_direct = self.prev_current_direct.take();
            }
            ctx.selector_active_depth
                .set(ctx.selector_active_depth.get().saturating_sub(1));
        });
    }
}

/// Zero-overhead RAII guard used by static intermediate containers (`IssNativeContainer`,
/// `IssBoxMode::Static`, `IssBoxMode::StaticLogical`) to forward nested inherited combinators
/// (e.g. `**:*:bg-red-500` or `*:*:bg-red-500`) down to children when an ancestor pushed them.
///
/// Costs a single thread-local `Cell::get()` when no selector scope is active.
pub(crate) struct StaticForwardGuard {
    _inner: Option<AncestorScopeGuard>,
}

impl StaticForwardGuard {
    #[inline]
    pub(crate) const fn none() -> Self {
        Self { _inner: None }
    }

    #[inline]
    pub(crate) fn enter_if_needed(content_is_layout_delegate: bool) -> Self {
        if !has_active_selector_context() {
            return Self { _inner: None };
        }
        Self::enter_slow(content_is_layout_delegate, NodeStateFlags::EMPTY)
    }

    #[inline]
    pub(crate) fn enter_if_needed_with_states(
        content_is_layout_delegate: bool,
        self_states: NodeStateFlags,
    ) -> Self {
        if self_states.is_empty() && !has_active_selector_context() {
            return Self { _inner: None };
        }
        Self::enter_slow(content_is_layout_delegate, self_states)
    }

    #[cold]
    fn enter_slow(content_is_layout_delegate: bool, self_states: NodeStateFlags) -> Self {
        let has_nested = has_active_selector_context()
            && crate::frame_context::FrameContext::with(|ctx| {
                let st = ctx.selector_tls.borrow();
                st.descendant_ops_stack
                    .iter()
                    .any(SharedRules::has_combinator)
                    || st
                        .current_direct
                        .as_ref()
                        .is_some_and(|frame| frame.direct_ops.has_combinator())
            });
        let mut desc_entries = Vec::new();
        let mut direct_entries = Vec::new();
        if has_nested {
            let (ctx, desc_ops, direct_ops) = snapshot_current_selector_env_with_theme(
                self_states,
                &[],
                NodeStateFlags::EMPTY,
                &[],
                false,
                0,
            );
            if !desc_ops.is_empty() {
                let s = iss_core::IssStyle::from_rules(desc_ops);
                desc_entries.extend(s.descendant_rules_for_ctx(&ctx));
                direct_entries.extend(s.direct_child_rules_for_ctx(&ctx));
            }
            if !direct_ops.is_empty() {
                let s = iss_core::IssStyle::from_rules(direct_ops);
                desc_entries.extend(s.descendant_rules_for_ctx(&ctx));
                direct_entries.extend(s.direct_child_rules_for_ctx(&ctx));
            }
        }
        if self_states.is_empty() && desc_entries.is_empty() && direct_entries.is_empty() {
            return Self { _inner: None };
        }
        Self {
            _inner: Some(AncestorScopeGuard::enter(
                OwnedMarkers::empty(),
                self_states,
                NodeStateFlags::EMPTY,
                Vec::new(),
                Vec::new(),
                SharedRules::from_vec(desc_entries),
                SharedRules::from_vec(direct_entries),
                content_is_layout_delegate,
                0,
            )),
        }
    }
}

/// RAII guard pushing a direct child's structural position, parent `*:*` ops, and preceding peers
/// in O(1) via `Arc` handles (zero `Vec` clones).
pub(crate) struct ChildSelectorGuard {
    prev_direct: Option<DirectChildFrame>,
    prev_pending: SharedRules,
}

impl ChildSelectorGuard {
    pub(crate) fn enter(
        pos: ChildPosition,
        direct_ops: &SharedRules,
        peers: Option<(&PrecedingPeers, usize)>,
    ) -> Self {
        let (peers_arc, peers_len) = match peers {
            Some((p, idx)) => p.slice_arc_for_child(idx),
            None => (empty_peers_arc(), 0),
        };
        crate::frame_context::FrameContext::with(|ctx| {
            ctx.selector_active_depth
                .set(ctx.selector_active_depth.get() + 1);
            let mut st = ctx.selector_tls.borrow_mut();
            let prev_direct = st.current_direct.take();
            let prev_pending = core::mem::take(&mut st.pending_direct_ops);
            st.current_direct = Some(DirectChildFrame {
                pos: Some(pos),
                direct_ops: direct_ops.clone(),
                peers: peers_arc,
                peers_len,
            });
            Self {
                prev_direct,
                prev_pending,
            }
        })
    }
}

impl Drop for ChildSelectorGuard {
    fn drop(&mut self) {
        let _ = crate::frame_context::FrameContext::try_with(|ctx| {
            {
                let mut st = ctx.selector_tls.borrow_mut();
                st.current_direct = self.prev_direct.take();
                st.pending_direct_ops = core::mem::take(&mut self.prev_pending);
            }
            ctx.selector_active_depth
                .set(ctx.selector_active_depth.get().saturating_sub(1));
        });
    }
}

/// Reads the current thread-local selector stack into a [`SelectorEvalContext`] plus inherited
/// `(descendant_ops, direct_child_ops)` for the current widget node.
#[cfg(test)]
pub(crate) fn snapshot_current_selector_env(
    self_states: NodeStateFlags,
    self_attrs: &[NodeAttr],
    descendant_states: NodeStateFlags,
    descendant_attrs: &[NodeAttr],
    is_empty: bool,
) -> (SelectorEvalContext, Vec<OwnedRule>, Vec<OwnedRule>) {
    snapshot_current_selector_env_with_theme(
        self_states,
        self_attrs,
        descendant_states,
        descendant_attrs,
        is_empty,
        0,
    )
}

/// Like [`snapshot_current_selector_env`], with an explicit node `theme_scope_raw` (`0/1/2`).
pub(crate) fn snapshot_current_selector_env_with_theme(
    self_states: NodeStateFlags,
    self_attrs: &[NodeAttr],
    descendant_states: NodeStateFlags,
    descendant_attrs: &[NodeAttr],
    is_empty: bool,
    theme_scope_raw: u8,
) -> (SelectorEvalContext, Vec<OwnedRule>, Vec<OwnedRule>) {
    let dir = if self_states.contains(NodeStateFlags::RTL) {
        IssDirection::Rtl
    } else if self_states.contains(NodeStateFlags::LTR) {
        IssDirection::Ltr
    } else if is_current_direction_rtl() {
        IssDirection::Rtl
    } else {
        IssDirection::Ltr
    };

    let mut ctx = SelectorEvalContext::new()
        .with_self_states(if is_empty {
            self_states.union(NodeStateFlags::EMPTY)
        } else {
            self_states
        })
        .with_descendant_states(descendant_states)
        .with_direction(dir);

    if !self_attrs.is_empty() {
        ctx.self_attrs.extend_from_slice(self_attrs);
    }
    if !descendant_attrs.is_empty() {
        ctx.descendant_attrs.extend_from_slice(descendant_attrs);
    }

    let self_theme = resolve_node_theme_override(
        self_states,
        self_attrs,
        theme_scope_raw,
        IssThemeMode::System,
    );

    if !has_active_selector_context()
        && !crate::frame_context::FrameContext::with(|fc| fc.has_media_override.get())
    {
        ctx.is_dark = Some(self_theme.unwrap_or(false));
        return (ctx, Vec::new(), Vec::new());
    }

    crate::container_query::snapshot_containers_into(&mut ctx);

    crate::frame_context::FrameContext::with(|fc| {
        let st = fc.selector_tls.borrow();
        let active_mode = st
            .media_override
            .map_or(IssThemeMode::System, |v| v.theme_mode);
        let self_theme_mode = resolve_node_theme_override(
            self_states,
            self_attrs,
            theme_scope_raw,
            active_mode,
        );
        let mut system_dark: Option<bool> = None;
        if let Some(vp) = st.media_override {
            ctx.viewport_width = Some(vp.width);
            ctx.viewport_height = (vp.height > 0.0).then_some(vp.height);
            if matches!(vp.theme_mode, IssThemeMode::System) {
                system_dark = Some(vp.is_dark);
            }
            ctx.reduced_motion = vp.reduced_motion;
            ctx.contrast = vp.contrast;
            ctx.forced_colors = vp.forced_colors;
            ctx.is_print = vp.is_print;
            ctx.is_noscript = vp.is_noscript;
            ctx.pointer = vp.pointer;
            ctx.any_pointer = vp.any_pointer;
        }
        ctx.is_dark = Some(
            self_theme_mode
                .or_else(crate::theme_scope::current_theme_scope)
                .or(system_dark)
                .unwrap_or(false),
        );
        for anc in &st.ancestors {
            ctx.ancestor_states = ctx.ancestor_states.union(anc.self_states);
            if !anc.self_attrs.is_empty() {
                ctx.ancestor_attrs.extend_from_slice(&anc.self_attrs);
            }
            if anc.markers.is_group {
                ctx.has_group = true;
                ctx.group_states = ctx.group_states.union(anc.self_states);
                ctx.group_descendant_states = ctx.group_descendant_states.union(anc.desc_states);
                if !anc.self_attrs.is_empty() {
                    ctx.group_attrs.extend_from_slice(&anc.self_attrs);
                }
            }
            for name in anc.markers.group_names.iter() {
                ctx.push_named_group(name.as_ref(), anc.self_states, anc.desc_states);
                ctx.push_named_group_attrs(name.as_ref(), &anc.self_attrs);
            }
        }
        let mut desc_ops = Vec::new();
        for layer in &st.descendant_ops_stack {
            desc_ops.extend_from_slice(layer.as_slice());
        }
        let mut direct_ops = Vec::new();
        if let Some(cur) = &st.current_direct {
            if let Some(mut pos) = cur.pos {
                pos.is_empty = pos.is_empty || is_empty;
                ctx.child_pos = Some(pos);
            }
            direct_ops.extend_from_slice(cur.direct_ops.as_slice());
            for peer in cur.peers_slice() {
                if peer.markers.is_peer {
                    ctx.has_peer = true;
                    ctx.peer_states = ctx.peer_states.union(peer.self_states);
                    ctx.peer_descendant_states = ctx.peer_descendant_states.union(peer.desc_states);
                    if !peer.self_attrs.is_empty() {
                        ctx.peer_attrs.extend_from_slice(&peer.self_attrs);
                    }
                }
                for name in peer.markers.peer_names.iter() {
                    ctx.push_named_peer(name.as_ref(), peer.self_states, peer.desc_states);
                    ctx.push_named_peer_attrs(name.as_ref(), &peer.self_attrs);
                }
            }
        }
        (ctx, desc_ops, direct_ops)
    })
}

/// Evaluates inherited `**:*` + `*:*` + node's own style against `ctx` in ONE unified
/// [`iss_core::evaluate`] pass (respecting `!important`, viewport/dark/state/chain conditions,
/// active `@theme` tokens on both own and inherited declarations, and RTL logical flipping).
pub(crate) fn resolve_cascaded_style(
    base_style: &iss_core::IssStyle,
    ctx: &SelectorEvalContext,
    desc_ops: &[OwnedRule],
    direct_ops: &[OwnedRule],
) -> iss_core::IssStyle {
    resolve_cascaded_style_inner(base_style, ctx, desc_ops, direct_ops, true)
}

/// Computes a fast deterministic 64-bit fingerprint of all ambient selector, media, dark/dir,
/// `@theme`, `@container`, ancestor, peer, and inherited-op inputs for env-keyed resolve caching.
///
/// Costs zero TLS borrows and zero heap allocations when no enclosing selector/media/theme/container
/// scope is active.
#[allow(clippy::too_many_arguments)]
pub(crate) fn compute_resolve_env_key(
    diff_epoch: u64,
    self_states: NodeStateFlags,
    self_attrs: &[NodeAttr],
    desc_states: NodeStateFlags,
    desc_attrs: &[NodeAttr],
    is_empty: bool,
    theme_scope_raw: u8,
    child_scope_rtl: Option<bool>,
    child_hint: Option<IssNativeStyleHint>,
) -> u64 {
    use std::hash::Hash as _;

    struct Fnv(u64);
    impl Fnv {
        #[inline]
        fn u64(&mut self, v: u64) {
            self.0 ^= v;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
        #[inline]
        fn bytes(&mut self, bs: &[u8]) {
            for &b in bs {
                self.0 ^= u64::from(b);
                self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        #[inline]
        fn attrs(&mut self, attrs: &[NodeAttr]) {
            self.u64(attrs.len() as u64);
            for a in attrs {
                self.u64((a.kind as u64) | (u64::from(a.has_value) << 8));
                self.bytes(a.key.as_bytes());
                self.u64(0xFF);
                self.bytes(a.value.as_bytes());
            }
        }
        #[inline]
        fn markers(&mut self, m: &OwnedMarkers) {
            self.u64(u64::from(m.is_group) | (u64::from(m.is_peer) << 1));
            for n in m.group_names.iter() {
                self.bytes(n.as_ref().as_bytes());
                self.u64(0xFE);
            }
            for n in m.peer_names.iter() {
                self.bytes(n.as_ref().as_bytes());
                self.u64(0xFD);
            }
        }
    }
    impl std::hash::Hasher for Fnv {
        #[inline]
        fn finish(&self) -> u64 {
            self.0
        }
        #[inline]
        fn write(&mut self, bytes: &[u8]) {
            self.bytes(bytes);
        }
    }

    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    h.u64(diff_epoch);
    h.u64(u64::from(self_states.0) | (u64::from(desc_states.0) << 32));
    h.u64(
        u64::from(is_empty)
            | (u64::from(theme_scope_raw) << 1)
            | (match child_scope_rtl {
                None => 0u64,
                Some(false) => 1u64,
                Some(true) => 2u64,
            } << 3)
            | (u64::from(is_current_direction_rtl()) << 5)
            | (match crate::theme_scope::current_theme_scope() {
                None => 0u64,
                Some(false) => 1u64,
                Some(true) => 2u64,
            } << 6),
    );
    if !self_attrs.is_empty() {
        h.attrs(self_attrs);
    }
    if !desc_attrs.is_empty() {
        h.u64(0xDA7A);
        h.attrs(desc_attrs);
    }
    if let Some(hint) = child_hint {
        h.u64(0x4147);
        h.u64(u64::from(hint.flags) | (u64::from(hint.bw_q4) << 16));
        h.u64(u64::from(u32::from_le_bytes(hint.radius_q2)));
        h.u64(
            u64::from(hint.bg.r)
                | (u64::from(hint.bg.g) << 8)
                | (u64::from(hint.bg.b) << 16)
                | (u64::from(hint.bg.a) << 24)
                | (u64::from(hint.border_color.r) << 32)
                | (u64::from(hint.border_color.g) << 40)
                | (u64::from(hint.border_color.b) << 48)
                | (u64::from(hint.border_color.a) << 56),
        );
        h.u64(
            u64::from(hint.text_color.r)
                | (u64::from(hint.text_color.g) << 8)
                | (u64::from(hint.text_color.b) << 16)
                | (u64::from(hint.text_color.a) << 24),
        );
    }
    let theme_h = crate::theme_scope::current_theme_stack_hash();
    if theme_h != 0 {
        h.u64(theme_h);
    }

    if !has_active_selector_context()
        && !crate::frame_context::FrameContext::with(|fc| fc.has_media_override.get())
    {
        return h.0;
    }

    if crate::container_query::has_active_container_query() {
        let cq = crate::container_query::ContainerQueryStack::current();
        h.u64(0xC047);
        h.u64(cq.len() as u64);
        for f in cq.frames() {
            h.u64(u64::from(f.width.to_bits()));
            if let Some(name) = f.name_str() {
                h.bytes(name.as_bytes());
                h.u64(0xFC);
            }
        }
    }

    crate::frame_context::FrameContext::with(|fc| {
        let st = fc.selector_tls.borrow();
        if let Some(vp) = st.media_override {
            h.u64(0x4ED1);
            h.u64(u64::from(vp.width.to_bits()) | (u64::from(vp.height.to_bits()) << 32));
            h.u64(
                u64::from(vp.is_dark)
                    | (u64::from(vp.reduced_motion) << 1)
                    | (u64::from(vp.forced_colors) << 2)
                    | (u64::from(vp.is_print) << 3)
                    | (u64::from(vp.is_noscript) << 4)
                    | ((vp.contrast as u64) << 5)
                    | ((vp.pointer as u64) << 8)
                    | ((vp.any_pointer as u64) << 10),
            );
            vp.theme_mode.hash(&mut h);
        }
        if !st.ancestors.is_empty() {
            h.u64(0xA4CE);
            h.u64(st.ancestors.len() as u64);
            for anc in &st.ancestors {
                h.markers(&anc.markers);
                h.u64(u64::from(anc.self_states.0) | (u64::from(anc.desc_states.0) << 32));
                if !anc.self_attrs.is_empty() {
                    h.attrs(&anc.self_attrs);
                }
            }
        }
        if !st.descendant_ops_stack.is_empty() {
            h.u64(0xDE5C);
            h.u64(st.descendant_ops_stack.len() as u64);
            for layer in &st.descendant_ops_stack {
                h.u64(layer.id());
            }
        }
        if let Some(cur) = &st.current_direct {
            h.u64(0xD1EC);
            if let Some(pos) = cur.pos {
                h.u64(pos.index as u64);
                h.u64(pos.count as u64);
                h.u64(pos.type_index as u64);
                h.u64(pos.type_count as u64);
                h.u64(u64::from(pos.is_empty));
            }
            if !cur.direct_ops.is_empty() {
                h.u64(cur.direct_ops.id());
            }
            let peers = cur.peers_slice();
            if !peers.is_empty() {
                h.u64(0x9EE2);
                h.u64(peers.len() as u64);
                for peer in peers {
                    h.markers(&peer.markers);
                    h.u64(u64::from(peer.self_states.0) | (u64::from(peer.desc_states.0) << 32));
                    if !peer.self_attrs.is_empty() {
                        h.attrs(&peer.self_attrs);
                    }
                }
            }
        }
    });

    h.0
}

fn resolve_cascaded_style_inner(
    base_style: &iss_core::IssStyle,
    ctx: &SelectorEvalContext,
    desc_ops: &[OwnedRule],
    direct_ops: &[OwnedRule],
    drop_resolved_decls: bool,
) -> iss_core::IssStyle {
    let no_inherited = desc_ops.is_empty() && direct_ops.is_empty();
    let needs_themes = base_style.has_theme_tokens() || !no_inherited;
    if needs_themes {
        let vp_w = ctx.viewport_width.unwrap_or(1280.0);
        let vp_h = ctx.viewport_height.unwrap_or(720.0);
        crate::theme_scope::with_active_theme_and_tokens(vp_w, vp_h, |tokens, themes| {
            let mut eval_ctx = iss_core::EvalCtx::from_selector_ctx(ctx)
                .with_themes(themes)
                .with_inherited(desc_ops, direct_ops)
                .with_drop_resolved_decls(drop_resolved_decls);
            if let Some(t) = tokens {
                eval_ctx = eval_ctx.with_token_table(t);
            }
            if no_inherited {
                iss_core::evaluate_ref(base_style.as_style_ref(), &eval_ctx).into_owned()
            } else {
                iss_core::evaluate(&base_style.as_style_ref(), &eval_ctx)
            }
        })
    } else {
        let eval_ctx = iss_core::EvalCtx::from_selector_ctx(ctx)
            .with_inherited(desc_ops, direct_ops)
            .with_drop_resolved_decls(drop_resolved_decls);
        if no_inherited {
            iss_core::evaluate_ref(base_style.as_style_ref(), &eval_ctx).into_owned()
        } else {
            iss_core::evaluate(&base_style.as_style_ref(), &eval_ctx)
        }
    }
}

/// Resolves `classes` and explicit node `state` (`IssNodeState`) against the currently active
/// ambient ISS scopes (`dark_scope`, `light_scope`, `dir_rtl`, `dir_ltr`, `theme_provider`,
/// `group`/`group/*`, `peer`, `@container`, `with_media_prefs`, `*:*`, and `**:*`).
///
/// Designed for external or uncontrolled Iced widgets whose live state (`open`, `checked`,
/// `highlighted`, `focused`, `data-*`, `aria-*`) lives inside widget `Tree` state and is resolved
/// during `layout` / `draw`.
pub fn resolve_style_in_scope<'s>(
    classes: impl crate::IntoIss<'s>,
    state: &IssNodeState,
) -> iss_core::IssStyle {
    let owned = classes.into_iss().into_owned();
    let is_empty = state.flags().contains(NodeStateFlags::EMPTY);
    let (ctx, desc_ops, direct_ops) = snapshot_current_selector_env_with_theme(
        state.flags(),
        state.attrs(),
        NodeStateFlags::NONE,
        &[],
        is_empty,
        state.theme_scope_raw(),
    );
    resolve_cascaded_style_inner(&owned, &ctx, &desc_ops, &direct_ops, false)
}

/// Snapshot of active selector ancestor frames, `**:*` descendant ops, and media overrides
/// captured by [`crate::CapturedOverlayScope::capture`].
#[derive(Debug, Clone, Default)]
pub(crate) struct CapturedSelectorSnapshot {
    pub(crate) ancestors: Vec<AncestorFrame>,
    pub(crate) descendant_ops_stack: Vec<SharedRules>,
    pub(crate) media_override: Option<ViewportResolveCtx>,
}

impl CapturedSelectorSnapshot {
    pub(crate) fn capture() -> Self {
        let has_sel = has_active_selector_context();
        let has_media = crate::frame_context::FrameContext::with(|ctx| ctx.has_media_override.get());
        if !has_sel && !has_media {
            return Self::default();
        }
        crate::frame_context::FrameContext::with(|ctx| {
            let st = ctx.selector_tls.borrow();
            Self {
                ancestors: st.ancestors.clone(),
                descendant_ops_stack: st.descendant_ops_stack.clone(),
                media_override: st.media_override,
            }
        })
    }

    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.ancestors.is_empty()
            && self.descendant_ops_stack.is_empty()
            && self.media_override.is_none()
    }
}

/// RAII guard restoring a [`CapturedSelectorSnapshot`] across hoisted overlay boundaries.
pub(crate) struct CapturedSelectorGuard {
    active: bool,
    ancestors_pushed: usize,
    desc_ops_pushed: usize,
    prev_media_flag: bool,
    prev_media_override: Option<ViewportResolveCtx>,
    has_media: bool,
}

impl CapturedSelectorGuard {
    pub(crate) fn enter(snap: &CapturedSelectorSnapshot) -> Self {
        if snap.is_empty() {
            return Self {
                active: false,
                ancestors_pushed: 0,
                desc_ops_pushed: 0,
                prev_media_flag: false,
                prev_media_override: None,
                has_media: false,
            };
        }
        inc_selector_depth();
        let has_media = snap.media_override.is_some();
        let (prev_media_flag, ancestors_pushed, desc_ops_pushed, prev_media_override) =
            crate::frame_context::FrameContext::with(|ctx| {
                let prev_flag = if has_media {
                    ctx.has_media_override.replace(true)
                } else {
                    false
                };
                let mut st = ctx.selector_tls.borrow_mut();
                let a_n = snap.ancestors.len();
                if a_n > 0 {
                    st.ancestors.extend(snap.ancestors.iter().cloned());
                }
                let d_n = snap.descendant_ops_stack.len();
                if d_n > 0 {
                    st.descendant_ops_stack
                        .extend(snap.descendant_ops_stack.iter().cloned());
                }
                let prev_m = if let Some(vp) = snap.media_override {
                    st.media_override.replace(vp)
                } else {
                    None
                };
                (prev_flag, a_n, d_n, prev_m)
            });
        Self {
            active: true,
            ancestors_pushed,
            desc_ops_pushed,
            prev_media_flag,
            prev_media_override,
            has_media,
        }
    }
}

impl Drop for CapturedSelectorGuard {
    fn drop(&mut self) {
        if !self.active {
            return;
        }
        let _ = crate::frame_context::FrameContext::try_with(|ctx| {
            if self.has_media {
                ctx.has_media_override.set(self.prev_media_flag);
            }
            let mut st = ctx.selector_tls.borrow_mut();
            let new_a_len = st.ancestors.len().saturating_sub(self.ancestors_pushed);
            st.ancestors.truncate(new_a_len);
            let new_d_len = st
                .descendant_ops_stack
                .len()
                .saturating_sub(self.desc_ops_pushed);
            st.descendant_ops_stack.truncate(new_d_len);
            if self.has_media {
                st.media_override = self.prev_media_override;
            }
        });
        dec_selector_depth();
    }
}

struct RevGuards<T>(Vec<T>);

impl<T> Drop for RevGuards<T> {
    fn drop(&mut self) {
        while self.0.pop().is_some() {}
    }
}

/// Runs a closure with a deterministic [`IssGroupState`] active on the current thread.
pub fn with_group_state<R>(state: &IssGroupState, f: impl FnOnce() -> R) -> R {
    let _dir_g = state.direction.map(DirectionGuard::enter);
    let mut markers = OwnedMarkers::empty();
    if !state.unnamed_group.is_empty() || !state.unnamed_group_attrs.is_empty() {
        markers.is_group = true;
    }
    let _g = AncestorScopeGuard::enter(
        markers,
        state.ancestor_states.union(state.unnamed_group),
        NodeStateFlags::NONE,
        if !state.unnamed_group_attrs.is_empty() {
            state.unnamed_group_attrs.clone()
        } else {
            state.ancestor_attrs.clone()
        },
        Vec::new(),
        SharedRules::empty(),
        SharedRules::empty(),
        false,
        0,
    );
    let mut named_guards = RevGuards(Vec::with_capacity(state.named_groups.len()));
    for (name, flags) in &state.named_groups {
        let mut nm = OwnedMarkers::empty();
        nm.group_names = std::sync::Arc::from([std::sync::Arc::<str>::from(name.as_str())]);
        let nattrs = state
            .named_group_attrs
            .iter()
            .find(|(n, _)| n == name)
            .map_or_else(Vec::new, |(_, a)| a.clone());
        named_guards.0.push(AncestorScopeGuard::enter(
            nm,
            *flags,
            NodeStateFlags::NONE,
            nattrs,
            Vec::new(),
            SharedRules::empty(),
            SharedRules::empty(),
            false,
            0,
        ));
    }
    f()
}

/// Runs a closure with the given writing direction (`IssDirection::Rtl` / `IssDirection::Ltr`)
/// active on the current thread.
pub fn with_direction<R>(dir: IssDirection, f: impl FnOnce() -> R) -> R {
    let _g = DirectionGuard::enter(dir);
    f()
}

/// High-contrast system color palette active under W3C Forced Colors Mode Level 1
/// (`forced-colors: active` when `forced-color-adjust` is not `none`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ForcedColorsPalette {
    pub canvas: iced::Color,
    pub canvas_text: iced::Color,
    pub highlight: iced::Color,
}

/// Fast-path check returning `true` only when `forced-colors` media preference is active
/// (single thread-local `Cell` check when no media override is active).
#[inline]
pub fn is_current_forced_colors() -> bool {
    crate::frame_context::FrameContext::with(|ctx| {
        if !ctx.has_media_override.get() {
            return false;
        }
        ctx.selector_tls
            .borrow()
            .media_override
            .is_some_and(|vp| vp.forced_colors)
    })
}

/// Returns the active W3C Forced Colors Mode system palette (`Canvas`, `CanvasText`, `Highlight`)
/// when `forced-colors` is active on the current thread, respecting dark vs light mode.
#[inline]
pub fn current_forced_colors_palette() -> Option<ForcedColorsPalette> {
    let (forced, vp_dark) = crate::frame_context::FrameContext::with(|ctx| {
        if !ctx.has_media_override.get() {
            return (false, false);
        }
        ctx.selector_tls
            .borrow()
            .media_override
            .map_or((false, false), |vp| (vp.forced_colors, vp.is_dark))
    });
    if !forced {
        return None;
    }
    let is_dark = crate::theme_scope::current_theme_scope().unwrap_or(vp_dark);
    if is_dark {
        Some(ForcedColorsPalette {
            canvas: iced::Color::from_rgb8(0x00, 0x00, 0x00),
            canvas_text: iced::Color::from_rgb8(0xFF, 0xFF, 0xFF),
            highlight: iced::Color::from_rgb8(0x1A, 0xEB, 0xFF),
        })
    } else {
        Some(ForcedColorsPalette {
            canvas: iced::Color::from_rgb8(0xFF, 0xFF, 0xFF),
            canvas_text: iced::Color::from_rgb8(0x00, 0x00, 0x00),
            highlight: iced::Color::from_rgb8(0x00, 0x00, 0xFF),
        })
    }
}

/// Zero-`unsafe` RAII guard propagating CSS `forced-color-adjust: none | auto` inheritance
/// down widget subtrees during `draw()` (`#184`).
pub(crate) struct ForcedColorAdjustGuard {
    prev: bool,
}

impl ForcedColorAdjustGuard {
    #[inline]
    pub(crate) fn enter(local: Option<iss_core::ForcedColorAdjust>) -> Option<Self> {
        let next = match local {
            Some(iss_core::ForcedColorAdjust::None) => true,
            Some(iss_core::ForcedColorAdjust::Auto) => false,
            None => return None,
        };
        let prev = crate::frame_context::FrameContext::with(|ctx| {
            ctx.forced_color_adjust_opt_out.replace(next)
        });
        Some(Self { prev })
    }
}

impl Drop for ForcedColorAdjustGuard {
    #[inline]
    fn drop(&mut self) {
        let _ = crate::frame_context::FrameContext::try_with(|ctx| {
            ctx.forced_color_adjust_opt_out.set(self.prev);
        });
    }
}

/// Returns the active [`ForcedColorsPalette`] for an element with local `forced-color-adjust`
/// setting, honoring inherited `forced-color-adjust-none` opt-out and local `auto` opt-back-in.
#[inline]
pub fn effective_forced_colors_palette(
    local: Option<iss_core::ForcedColorAdjust>,
) -> Option<ForcedColorsPalette> {
    let opted_out = crate::frame_context::FrameContext::with(|ctx| {
        if !ctx.has_media_override.get() {
            return Some(true);
        }
        Some(match local {
            Some(iss_core::ForcedColorAdjust::None) => true,
            Some(iss_core::ForcedColorAdjust::Auto) => false,
            None => ctx.forced_color_adjust_opt_out.get(),
        })
    })?;
    if opted_out {
        return None;
    }
    current_forced_colors_palette()
}

/// Runs a closure with viewport media preferences (`motion-reduce`, `contrast-more`, `forced-colors`,
/// `portrait`/`landscape`, `print`, `noscript`) active on the current thread.
pub fn with_media_prefs<R>(vp: &crate::IssViewport, f: impl FnOnce() -> R) -> R {
    let (prev_flag, prev_vp) = crate::frame_context::FrameContext::with(|ctx| {
        let pf = ctx.has_media_override.replace(true);
        let pv = ctx
            .selector_tls
            .borrow_mut()
            .media_override
            .replace(vp.to_resolve_ctx());
        (pf, pv)
    });
    let _dir_g = DirectionGuard::enter(vp.direction);
    struct Reset(bool, Option<ViewportResolveCtx>);
    impl Drop for Reset {
        fn drop(&mut self) {
            let _ = crate::frame_context::FrameContext::try_with(|ctx| {
                ctx.has_media_override.set(self.0);
                ctx.selector_tls.borrow_mut().media_override = self.1;
            });
        }
    }
    let _reset = Reset(prev_flag, prev_vp);
    f()
}
