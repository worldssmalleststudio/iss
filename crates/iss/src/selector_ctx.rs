//! Zero-`unsafe` scoped runtime propagation for Tailwind CSS v4 Core Concepts states:
//! - `group` / `group/<name>` ancestor state propagation (`group-hover:*`, `group-hover/<name>:*`, etc.)
//! - `peer` / `peer/<name>` preceding sibling state propagation (`peer-checked:*`, `peer-invalid:*`, etc.)
//! - Structural child positions (`first`, `last`, `only`, `odd`, `even`, `nth-*`, `nth-last-*`, `empty`)
//! - Direct-child (`*:*`) and all-descendant (`**:*`) cascade inheritance
//! - Relational `has-*`, negation `not-*`, and implicit ancestor `in-*` evaluation
//! - Deterministic [`IssNodeState`] & [`IssGroupState`] hooks for both live interactive apps and static renders.

use std::cell::{Cell, RefCell};

use iced::advanced::widget::tree::{self, Tree};
use iss_core::{
    ChildPosition, ExtendedVariantEntry, InlineStr, NodeStateFlags, SelectorEvalContext,
    SelectorMarkers,
};

/// Live or deterministic state flags attached to a widget node (e.g. `hovered`, `focused`, `checked`, `invalid`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct IssNodeState(pub NodeStateFlags);

impl IssNodeState {
    pub const NONE: Self = Self(NodeStateFlags::NONE);

    #[inline]
    pub const fn new() -> Self {
        Self(NodeStateFlags::NONE)
    }

    #[inline]
    pub const fn from_flags(flags: NodeStateFlags) -> Self {
        Self(flags)
    }

    #[inline]
    pub const fn flags(self) -> NodeStateFlags {
        self.0
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0.is_empty()
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0.union(other.0))
    }

    #[inline] pub const fn hovered(self) -> Self { Self(self.0.union(NodeStateFlags::HOVER)) }
    #[inline] pub const fn focused(self) -> Self { Self(self.0.union(NodeStateFlags::FOCUS)) }
    #[inline] pub const fn focus_within(self) -> Self { Self(self.0.union(NodeStateFlags::FOCUS_WITHIN)) }
    #[inline] pub const fn focus_visible(self) -> Self { Self(self.0.union(NodeStateFlags::FOCUS_VISIBLE)) }
    #[inline] pub const fn active(self) -> Self { Self(self.0.union(NodeStateFlags::ACTIVE)) }
    #[inline] pub const fn disabled(self) -> Self { Self(self.0.union(NodeStateFlags::DISABLED)) }
    #[inline] pub const fn checked(self) -> Self { Self(self.0.union(NodeStateFlags::CHECKED)) }
    #[inline] pub const fn invalid(self) -> Self { Self(self.0.union(NodeStateFlags::INVALID)) }
    #[inline] pub const fn valid(self) -> Self { Self(self.0.union(NodeStateFlags::VALID)) }
    #[inline] pub const fn required(self) -> Self { Self(self.0.union(NodeStateFlags::REQUIRED)) }
    #[inline] pub const fn placeholder_shown(self) -> Self { Self(self.0.union(NodeStateFlags::PLACEHOLDER_SHOWN)) }
    #[inline] pub const fn open(self) -> Self { Self(self.0.union(NodeStateFlags::OPEN)) }
    #[inline] pub const fn empty(self) -> Self { Self(self.0.union(NodeStateFlags::EMPTY)) }
    #[inline] pub const fn dark(self) -> Self { Self(self.0.union(NodeStateFlags::DARK)) }
}

/// Deterministic group/ancestor state snapshot usable with [`crate::IssContext`] or scoped tests.
#[derive(Debug, Clone, Default)]
pub struct IssGroupState {
    pub unnamed_group: NodeStateFlags,
    pub named_groups: Vec<(InlineStr<24>, NodeStateFlags)>,
    pub ancestor_states: NodeStateFlags,
}

impl IssGroupState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_group(mut self, state: IssNodeState) -> Self {
        self.unnamed_group = self.unnamed_group.union(state.0);
        self.ancestor_states = self.ancestor_states.union(state.0);
        self
    }

    pub fn with_named_group(mut self, name: &str, state: IssNodeState) -> Self {
        let key = InlineStr::<24>::from_str(name);
        if let Some(entry) = self.named_groups.iter_mut().find(|(n, _)| *n == key) {
            entry.1 = entry.1.union(state.0);
        } else {
            self.named_groups.push((key, state.0));
        }
        self.ancestor_states = self.ancestor_states.union(state.0);
        self
    }

    pub fn with_ancestor(mut self, state: IssNodeState) -> Self {
        self.ancestor_states = self.ancestor_states.union(state.0);
        self
    }
}

/// Tree-stored live selector metadata on [`crate::selector_box::IssSelectorBox`] and state-tagged nodes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct IssSelectorTreeState {
    pub(crate) markers: SelectorMarkers,
    pub(crate) forced_states: NodeStateFlags,
    pub(crate) live_hover: bool,
    pub(crate) live_pressed: bool,
    pub(crate) is_empty: bool,
}

impl IssSelectorTreeState {
    pub(crate) fn new(
        markers: SelectorMarkers,
        forced_states: NodeStateFlags,
        is_empty: bool,
    ) -> Self {
        Self {
            markers,
            forced_states,
            live_hover: false,
            live_pressed: false,
            is_empty,
        }
    }

    #[inline]
    pub(crate) fn effective_self_states(&self) -> NodeStateFlags {
        let mut s = self.forced_states;
        if self.live_hover {
            s = s.union(NodeStateFlags::HOVER);
        }
        if self.live_pressed {
            s = s.union(NodeStateFlags::ACTIVE);
        }
        if self.is_empty {
            s = s.union(NodeStateFlags::EMPTY);
        }
        s
    }
}

#[derive(Debug, Clone)]
pub(crate) struct AncestorFrame {
    pub(crate) markers: SelectorMarkers,
    pub(crate) self_states: NodeStateFlags,
    pub(crate) desc_states: NodeStateFlags,
}

#[derive(Debug, Clone)]
pub(crate) struct PeerSnapshot {
    pub(crate) markers: SelectorMarkers,
    pub(crate) self_states: NodeStateFlags,
    pub(crate) desc_states: NodeStateFlags,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct DirectChildFrame {
    pub(crate) pos: Option<ChildPosition>,
    pub(crate) direct_ops: Vec<ExtendedVariantEntry>,
    pub(crate) peers: Vec<PeerSnapshot>,
}

#[derive(Default)]
struct SelectorTls {
    ancestors: Vec<AncestorFrame>,
    descendant_ops_stack: Vec<Vec<ExtendedVariantEntry>>,
    pending_direct_ops: Vec<ExtendedVariantEntry>,
    current_direct: Option<DirectChildFrame>,
}

thread_local! {
    static SELECTOR_ACTIVE_DEPTH: Cell<u32> = const { Cell::new(0) };
    static SELECTOR_TLS: RefCell<SelectorTls> = RefCell::new(SelectorTls::default());
    static SUPPRESS_NATIVE_CHILD_SURFACE: Cell<bool> = const { Cell::new(false) };
}

/// Compact `Copy` surface hint stored in `Tree::state` on fast-path native containers so
/// an enclosing `*:*` direct-child host can merge child overrides (e.g. `bg-sky-600`) on top
/// of parent `*:bg-zinc-800` defaults with zero extra allocations.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IssNativeStyleHint {
    pub(crate) bg: Option<iss_core::IssColor>,
    pub(crate) border_color: Option<iss_core::IssColor>,
    pub(crate) border_width: Option<f32>,
    pub(crate) border_radius: Option<[f32; 4]>,
    pub(crate) text_color: Option<iss_core::IssColor>,
    pub(crate) pad_mask: u8,
}

impl IssNativeStyleHint {
    #[inline]
    pub(crate) fn from_style(style: &iss_core::StyleRef<'_>) -> Self {
        let mut pad_mask = 0u8;
        if style.pad_top().is_some() { pad_mask |= 1; }
        if style.pad_right().is_some() { pad_mask |= 2; }
        if style.pad_bottom().is_some() { pad_mask |= 4; }
        if style.pad_left().is_some() { pad_mask |= 8; }
        Self {
            bg: style.resolved_bg(None),
            border_color: style.resolved_border_color(None),
            border_width: style.uniform_border_width(),
            border_radius: style.has_border_radius().then(|| style.resolved_border_radius()),
            text_color: style.resolved_text_color(None),
            pad_mask,
        }
    }

    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.bg.is_none()
            && self.border_color.is_none()
            && self.border_width.is_none()
            && self.border_radius.is_none()
            && self.text_color.is_none()
            && self.pad_mask == 0
    }

    pub(crate) fn apply_onto(&self, target: &mut iss_core::IssStyle) {
        if let Some(bg) = self.bg {
            target.apply_op(iss_core::StyleOp::Bg(bg));
        }
        if let Some(bc) = self.border_color {
            target.apply_op(iss_core::StyleOp::BorderColor(bc));
        }
        if let Some(bw) = self.border_width {
            target.apply_op(iss_core::StyleOp::BorderWidth { mask: 0b1111, px: bw });
        }
        if let Some([tl, tr, br, bl]) = self.border_radius {
            target.hot.border_radius = [
                iss_core::OptF32::some(tl),
                iss_core::OptF32::some(tr),
                iss_core::OptF32::some(br),
                iss_core::OptF32::some(bl),
            ];
        }
        if let Some(tc) = self.text_color {
            target.apply_op(iss_core::StyleOp::TextColor(tc));
        }
        // Clear parent `*:*` padding on any side the child container already pads natively.
        if (self.pad_mask & 1) != 0 { target.hot.pad[0] = iss_core::OptF32::NONE; }
        if (self.pad_mask & 2) != 0 { target.hot.pad[1] = iss_core::OptF32::NONE; }
        if (self.pad_mask & 4) != 0 { target.hot.pad[2] = iss_core::OptF32::NONE; }
        if (self.pad_mask & 8) != 0 { target.hot.pad[3] = iss_core::OptF32::NONE; }
        target.recompute_features();
    }
}

/// RAII guard suppressing a direct child's inner native `Container` background/border paint
/// while an enclosing `*:*` host renders the merged surface on the outer bounds.
pub(crate) struct SuppressNativeChildSurfaceGuard(bool);

impl SuppressNativeChildSurfaceGuard {
    #[inline]
    pub(crate) fn enter(suppress: bool) -> Self {
        let prev = SUPPRESS_NATIVE_CHILD_SURFACE.with(|c| {
            let p = c.get();
            c.set(suppress);
            p
        });
        Self(prev)
    }
}

impl Drop for SuppressNativeChildSurfaceGuard {
    #[inline]
    fn drop(&mut self) {
        SUPPRESS_NATIVE_CHILD_SURFACE.with(|c| c.set(self.0));
    }
}

#[inline]
pub(crate) fn is_suppressing_native_child_surface() -> bool {
    SUPPRESS_NATIVE_CHILD_SURFACE.with(Cell::get)
}

/// Fast O(1) check returning `true` only when a selector scope is active on the current thread.
#[inline]
pub(crate) fn has_active_selector_context() -> bool {
    SELECTOR_ACTIVE_DEPTH.with(Cell::get) > 0
}

/// Walks a child widget [`Tree`] to collect the union of descendant [`NodeStateFlags`] (for `has-*` / `group-has-*`).
pub(crate) fn subtree_node_states(tree: &Tree) -> NodeStateFlags {
    let mut flags = NodeStateFlags::NONE;
    if tree.tag == tree::Tag::of::<IssSelectorTreeState>() {
        let st = tree.state.downcast_ref::<IssSelectorTreeState>();
        flags = flags.union(st.effective_self_states());
    }
    for child in &tree.children {
        flags = flags.union(subtree_node_states(child));
    }
    flags
}

/// Extracts peer metadata from a direct sibling's [`Tree`] if it carries `peer` or `peer/<name>`.
pub(crate) fn sibling_peer_snapshot(tree: &Tree) -> Option<PeerSnapshot> {
    if tree.tag == tree::Tag::of::<IssSelectorTreeState>() {
        let st = tree.state.downcast_ref::<IssSelectorTreeState>();
        if st.markers.has_any_peer() {
            let desc_states = tree
                .children
                .iter()
                .fold(NodeStateFlags::NONE, |acc, c| acc.union(subtree_node_states(c)));
            return Some(PeerSnapshot {
                markers: st.markers,
                self_states: st.effective_self_states(),
                desc_states,
            });
        }
    }
    None
}

/// Precomputes preceding peer snapshots for each child index `0..n`.
/// Returns `None` with zero allocations when no sibling is marked as a `peer`.
pub(crate) fn collect_preceding_peers(child_trees: &[Tree]) -> Option<Vec<Vec<PeerSnapshot>>> {
    let mut any_peer = false;
    let mut snapshots: Vec<Option<PeerSnapshot>> = Vec::new();
    for (i, t) in child_trees.iter().enumerate() {
        if let Some(p) = sibling_peer_snapshot(t) {
            if !any_peer {
                any_peer = true;
                snapshots.resize(i, None);
            }
            snapshots.push(Some(p));
        } else if any_peer {
            snapshots.push(None);
        }
    }
    if !any_peer {
        return None;
    }
    let mut result = Vec::with_capacity(child_trees.len());
    let mut running: Vec<PeerSnapshot> = Vec::new();
    for snap in snapshots {
        result.push(running.clone());
        if let Some(p) = snap {
            running.push(p);
        }
    }
    Some(result)
}

/// Returns `true` if a child tree (or its immediate wrapper) uses [`IssSelectorTreeState`].
#[inline]
pub(crate) fn is_selector_tree(tree: &Tree) -> bool {
    tree.tag == tree::Tag::of::<IssSelectorTreeState>()
}

/// Takes any pending `*:*` direct-child entries handed off by an enclosing container box.
pub(crate) fn take_pending_direct_ops() -> Vec<ExtendedVariantEntry> {
    if !has_active_selector_context() {
        return Vec::new();
    }
    SELECTOR_TLS.with(|tls| core::mem::take(&mut tls.borrow_mut().pending_direct_ops))
}

/// RAII guard pushing ancestor group/state info and optional `**:*` / pending `*:*` ops.
pub(crate) struct AncestorScopeGuard {
    pushed_ancestor: bool,
    pushed_desc_ops: bool,
    prev_pending_direct: Vec<ExtendedVariantEntry>,
    prev_current_direct: Option<DirectChildFrame>,
}

impl AncestorScopeGuard {
    pub(crate) fn enter(
        markers: SelectorMarkers,
        self_states: NodeStateFlags,
        desc_states: NodeStateFlags,
        descendant_ops: Vec<ExtendedVariantEntry>,
        direct_ops: Vec<ExtendedVariantEntry>,
        content_is_layout_delegate: bool,
    ) -> Self {
        SELECTOR_ACTIVE_DEPTH.with(|d| d.set(d.get() + 1));
        SELECTOR_TLS.with(|tls| {
            let mut st = tls.borrow_mut();
            let pushed_ancestor = !markers.is_empty() || !self_states.is_empty() || !desc_states.is_empty();
            if pushed_ancestor {
                st.ancestors.push(AncestorFrame {
                    markers,
                    self_states,
                    desc_states,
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
                    peers: Vec::new(),
                });
            }
            Self {
                pushed_ancestor,
                pushed_desc_ops,
                prev_pending_direct,
                prev_current_direct,
            }
        })
    }
}

impl Drop for AncestorScopeGuard {
    fn drop(&mut self) {
        SELECTOR_TLS.with(|tls| {
            let mut st = tls.borrow_mut();
            if self.pushed_ancestor {
                st.ancestors.pop();
            }
            if self.pushed_desc_ops {
                st.descendant_ops_stack.pop();
            }
            st.pending_direct_ops = core::mem::take(&mut self.prev_pending_direct);
            st.current_direct = self.prev_current_direct.take();
        });
        SELECTOR_ACTIVE_DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
    }
}

/// RAII guard pushing a direct child's structural position, parent `*:*` ops, and preceding peers.
pub(crate) struct ChildSelectorGuard {
    prev_direct: Option<DirectChildFrame>,
    prev_pending: Vec<ExtendedVariantEntry>,
}

impl ChildSelectorGuard {
    pub(crate) fn enter(
        pos: ChildPosition,
        direct_ops: &[ExtendedVariantEntry],
        peers: &[PeerSnapshot],
    ) -> Self {
        SELECTOR_ACTIVE_DEPTH.with(|d| d.set(d.get() + 1));
        SELECTOR_TLS.with(|tls| {
            let mut st = tls.borrow_mut();
            let prev_direct = st.current_direct.take();
            let prev_pending = core::mem::take(&mut st.pending_direct_ops);
            st.current_direct = Some(DirectChildFrame {
                pos: Some(pos),
                direct_ops: direct_ops.to_vec(),
                peers: peers.to_vec(),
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
        SELECTOR_TLS.with(|tls| {
            let mut st = tls.borrow_mut();
            st.current_direct = self.prev_direct.take();
            st.pending_direct_ops = core::mem::take(&mut self.prev_pending);
        });
        SELECTOR_ACTIVE_DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
    }
}

/// Reads the current thread-local selector stack into a [`SelectorEvalContext`] plus inherited
/// `(descendant_ops, direct_child_ops)` for the current widget node.
pub(crate) fn snapshot_current_selector_env(
    self_states: NodeStateFlags,
    descendant_states: NodeStateFlags,
    is_empty: bool,
) -> (
    SelectorEvalContext,
    Vec<ExtendedVariantEntry>,
    Vec<ExtendedVariantEntry>,
) {
    let mut ctx = SelectorEvalContext::new()
        .with_self_states(if is_empty {
            self_states.union(NodeStateFlags::EMPTY)
        } else {
            self_states
        })
        .with_descendant_states(descendant_states);

    if !has_active_selector_context() {
        return (ctx, Vec::new(), Vec::new());
    }

    SELECTOR_TLS.with(|tls| {
        let st = tls.borrow();
        for anc in &st.ancestors {
            ctx.ancestor_states = ctx.ancestor_states.union(anc.self_states);
            if anc.markers.is_group {
                ctx.group_states = ctx.group_states.union(anc.self_states);
                ctx.group_descendant_states = ctx.group_descendant_states.union(anc.desc_states);
            }
            for name in anc.markers.group_names_slice() {
                ctx.push_named_group(name.as_str(), anc.self_states, anc.desc_states);
            }
        }
        let mut desc_ops = Vec::new();
        for layer in &st.descendant_ops_stack {
            desc_ops.extend_from_slice(layer);
        }
        let mut direct_ops = Vec::new();
        if let Some(cur) = &st.current_direct {
            if let Some(mut pos) = cur.pos {
                pos.is_empty = pos.is_empty || is_empty;
                ctx.child_pos = Some(pos);
            }
            direct_ops.extend_from_slice(&cur.direct_ops);
            for peer in &cur.peers {
                if peer.markers.is_peer {
                    ctx.peer_states = ctx.peer_states.union(peer.self_states);
                    ctx.peer_descendant_states = ctx.peer_descendant_states.union(peer.desc_states);
                }
                for name in peer.markers.peer_names_slice() {
                    ctx.push_named_peer(name.as_str(), peer.self_states, peer.desc_states);
                }
            }
        }
        (ctx, desc_ops, direct_ops)
    })
}

/// Evaluates inherited `**:*` + `*:*` + node's own style against `ctx` in CSS cascade order.
pub(crate) fn resolve_cascaded_style(
    base_style: &iss_core::IssStyle,
    ctx: &SelectorEvalContext,
    desc_ops: &[ExtendedVariantEntry],
    direct_ops: &[ExtendedVariantEntry],
) -> iss_core::IssStyle {
    let mut acc = iss_core::IssStyle::EMPTY;
    let states_key = ctx.self_states.to_variant_key();

    // 1. All-descendant `**:*` defaults (lowest cascade priority).
    for entry in desc_ops {
        if entry.key.matches_states(states_key) && ctx.matches_chain(&entry.chain) {
            acc.apply_op(entry.op);
        }
    }
    // 2. Direct-child `*:*` defaults.
    for entry in direct_ops {
        if entry.key.matches_states(states_key) && ctx.matches_chain(&entry.chain) {
            acc.apply_op(entry.op);
        }
    }
    // 3. Element's own base + conditional + extended styles beat inherited defaults.
    let own = base_style.resolve_with_selector_ctx(ctx);
    if acc.hot == iss_core::HotStyle::EMPTY
        && matches!(acc.cold, iss_core::ColdStorage::None)
        && matches!(acc.typo, iss_core::ColdTypoStorage::None)
    {
        own
    } else {
        acc.recompute_features();
        acc.mix(own)
    }
}

/// Runs a closure with a deterministic [`IssGroupState`] active on the current thread.
pub fn with_group_state<R>(state: &IssGroupState, f: impl FnOnce() -> R) -> R {
    let mut markers = SelectorMarkers::EMPTY;
    if !state.unnamed_group.is_empty() {
        markers.add_group();
    }
    let _g = AncestorScopeGuard::enter(
        markers,
        state.ancestor_states.union(state.unnamed_group),
        NodeStateFlags::NONE,
        Vec::new(),
        Vec::new(),
        false,
    );
    let mut named_guards = Vec::with_capacity(state.named_groups.len());
    for (name, flags) in &state.named_groups {
        let mut nm = SelectorMarkers::EMPTY;
        nm.add_group_name(name.as_str());
        named_guards.push(AncestorScopeGuard::enter(
            nm,
            *flags,
            NodeStateFlags::NONE,
            Vec::new(),
            Vec::new(),
            false,
        ));
    }
    f()
}
