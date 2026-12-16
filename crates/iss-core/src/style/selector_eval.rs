//! Structural child position metadata and deterministic evaluation context ([`SelectorEvalContext`])
//! for extended selector predicates (`group-*`, `peer-*`, structural, `has-*`, `not-*`, `in-*`,
//! form states, `aria-*`/`data-*` attributes, `rtl`/`ltr`, and media preferences).

use crate::storage::Storage;
use crate::style::spec::{MediaFlags, Predicate, SelectorAtom};
use super::{
    AttrKind, AttrTarget, IssContrast, IssDirection, IssPointerKind, MediaPref, NodeAttr,
    NodeStateFlags, PseudoElement, SimpleState,
};

/// Structural child index metadata pushed automatically by multi-child containers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChildPosition {
    /// 0-based index among all visible siblings in the parent container.
    pub index: usize,
    /// Total count of visible siblings in the parent container.
    pub count: usize,
    /// 0-based index among same-type siblings (defaults to `index`).
    pub type_index: usize,
    /// Total count of same-type siblings (defaults to `count`).
    pub type_count: usize,
    /// `true` when the element itself has 0 children or empty text content.
    pub is_empty: bool,
}

impl ChildPosition {
    #[inline]
    pub const fn new(index: usize, count: usize) -> Self {
        Self {
            index,
            count,
            type_index: index,
            type_count: count,
            is_empty: false,
        }
    }

    #[inline]
    pub const fn with_empty(mut self, is_empty: bool) -> Self {
        self.is_empty = is_empty;
        self
    }

    #[inline]
    pub const fn with_type_pos(mut self, type_index: usize, type_count: usize) -> Self {
        self.type_index = type_index;
        self.type_count = type_count;
        self
    }

    #[inline]
    pub const fn is_first(self) -> bool {
        self.count > 0 && self.index == 0
    }

    #[inline]
    pub const fn is_last(self) -> bool {
        self.count > 0 && self.index + 1 == self.count
    }

    #[inline]
    pub const fn is_only(self) -> bool {
        self.count == 1 && self.index == 0
    }

    /// 1-based odd (`index == 0, 2, 4, ...`, matching CSS `:nth-child(odd)`).
    #[inline]
    pub const fn is_odd(self) -> bool {
        self.count > 0 && self.index.is_multiple_of(2)
    }

    /// 1-based even (`index == 1, 3, 5, ...`, matching CSS `:nth-child(even)`).
    #[inline]
    pub const fn is_even(self) -> bool {
        self.count > 0 && (self.index % 2) == 1
    }

    #[inline]
    pub const fn is_first_of_type(self) -> bool {
        self.type_count > 0 && self.type_index == 0
    }

    #[inline]
    pub const fn is_last_of_type(self) -> bool {
        self.type_count > 0 && self.type_index + 1 == self.type_count
    }

    #[inline]
    pub const fn is_only_of_type(self) -> bool {
        self.type_count == 1 && self.type_index == 0
    }

    #[inline]
    pub const fn pos_1based(self) -> usize {
        if self.count == 0 {
            0
        } else {
            self.index + 1
        }
    }

    #[inline]
    pub const fn last_pos_1based(self) -> usize {
        if self.count == 0 || self.index >= self.count {
            0
        } else {
            self.count - self.index
        }
    }

    #[inline]
    pub const fn type_pos_1based(self) -> usize {
        if self.type_count == 0 {
            0
        } else {
            self.type_index + 1
        }
    }

    #[inline]
    pub const fn type_last_pos_1based(self) -> usize {
        if self.type_count == 0 || self.type_index >= self.type_count {
            0
        } else {
            self.type_count - self.type_index
        }
    }

    /// Computes structural state flags (`FIRST`, `LAST`, `ONLY`, `ODD`, `EVEN`, `EMPTY`).
    #[inline]
    pub const fn to_state_flags(self) -> NodeStateFlags {
        let mut f = NodeStateFlags::NONE;
        if self.is_first() {
            f = f.union(NodeStateFlags::FIRST);
        }
        if self.is_last() {
            f = f.union(NodeStateFlags::LAST);
        }
        if self.is_only() {
            f = f.union(NodeStateFlags::ONLY);
        }
        if self.is_odd() {
            f = f.union(NodeStateFlags::ODD);
        }
        if self.is_even() {
            f = f.union(NodeStateFlags::EVEN);
        }
        if self.is_empty {
            f = f.union(NodeStateFlags::EMPTY);
        }
        f
    }
}

/// Complete deterministic evaluation context for extended selector predicates.
#[derive(Debug, Clone, Default)]
pub struct SelectorEvalContext {
    pub viewport_width: Option<f32>,
    pub viewport_height: Option<f32>,
    pub is_dark: Option<bool>,
    pub direction: IssDirection,
    pub reduced_motion: bool,
    pub contrast: IssContrast,
    pub forced_colors: bool,
    pub is_print: bool,
    pub is_noscript: bool,
    pub pointer: IssPointerKind,
    pub any_pointer: IssPointerKind,
    pub self_states: NodeStateFlags,
    pub self_attrs: Vec<NodeAttr>,
    /// Arbitrary tags/classes present on the node itself (for `not-[...]`).
    pub self_tokens: Vec<String>,
    pub child_pos: Option<ChildPosition>,
    /// Union of live/simulated states across all descendants (for `has-*`).
    pub descendant_states: NodeStateFlags,
    /// Union of ARIA/data attributes across all descendants (for `has-aria-*` / `has-data-*`).
    pub descendant_attrs: Vec<NodeAttr>,
    /// Arbitrary tags/selectors present in descendants (for `has-[...]`).
    pub descendant_tokens: Vec<String>,
    /// Union of live/simulated states across ALL ancestors without requiring `group` (for `in-*`).
    pub ancestor_states: NodeStateFlags,
    /// Union of ARIA/data attributes across ALL ancestors (for `in-aria-*` / `in-data-*`).
    pub ancestor_attrs: Vec<NodeAttr>,
    /// Arbitrary tags/classes present on ancestors (for `in-[...]`).
    pub ancestor_tokens: Vec<String>,
    /// Whether any unnamed `.group` ancestor exists.
    pub has_group: bool,
    /// Union of states across ancestor `.group` elements.
    pub group_states: NodeStateFlags,
    /// Union of descendant states across ancestor `.group` elements (for `group-has-*`).
    pub group_descendant_states: NodeStateFlags,
    /// Arbitrary tags/selectors present in ancestor `.group` descendants (for `group-has-[...]`).
    pub group_descendant_tokens: Vec<String>,
    /// Union of ARIA/data attributes across ancestor `.group` elements.
    pub group_attrs: Vec<NodeAttr>,
    /// Active named ancestor groups `(name, group_self_states, group_descendant_states)`.
    pub named_groups: Vec<(String, NodeStateFlags, NodeStateFlags)>,
    /// Named ancestor group ARIA/data attributes `(group_name, attr)`.
    pub named_group_attrs: Vec<(String, NodeAttr)>,
    /// Whether any unnamed preceding `.peer` sibling exists.
    pub has_peer: bool,
    /// Union of states across preceding `.peer` siblings.
    pub peer_states: NodeStateFlags,
    /// Union of descendant states across preceding `.peer` siblings (for `peer-has-*`).
    pub peer_descendant_states: NodeStateFlags,
    /// Arbitrary tags/selectors present in preceding `.peer` descendants (for `peer-has-[...]`).
    pub peer_descendant_tokens: Vec<String>,
    /// Union of ARIA/data attributes across preceding `.peer` siblings.
    pub peer_attrs: Vec<NodeAttr>,
    /// Active named preceding peers `(name, peer_self_states, peer_descendant_states)`.
    pub named_peers: Vec<(String, NodeStateFlags, NodeStateFlags)>,
    /// Named preceding peer ARIA/data attributes `(peer_name, attr)`.
    pub named_peer_attrs: Vec<(String, NodeAttr)>,
    /// Nearest ancestor `@container` inline content width in px (for unnamed `@3xs:`..`@7xl:`, `@min-[...]:`, `@max-[...]:`).
    pub container_width: Option<f32>,
    /// Block height of the nearest `container-type: size` ancestor in px (for `cqh`/`cqb`);
    /// `None` falls back to the viewport height per CSS Containment Level 3 section 4.
    pub container_height: Option<f32>,
    /// `true` when the nearest query container's inline axis is vertical (`writing-mode: vertical-*`).
    pub container_vertical: bool,
    /// Nearest named ancestor `@container/<name>` inline content widths `(name, width_px)`.
    pub named_containers: Vec<(String, f32)>,
}

impl SelectorEvalContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_child_pos(mut self, pos: ChildPosition) -> Self {
        self.child_pos = Some(pos);
        self
    }

    pub fn with_self_states(mut self, states: NodeStateFlags) -> Self {
        self.self_states = self.self_states.union(states);
        if states.contains(NodeStateFlags::RTL) {
            self.direction = IssDirection::Rtl;
        } else if states.contains(NodeStateFlags::LTR) {
            self.direction = IssDirection::Ltr;
        }
        self
    }

    pub fn with_self_attr(mut self, attr: NodeAttr) -> Self {
        self.self_attrs.push(attr);
        self
    }

    pub fn with_aria(mut self, name: &str, value: &str) -> Self {
        self.self_attrs.push(NodeAttr::aria(name, value));
        self
    }

    pub fn with_data(mut self, name: &str, value: &str) -> Self {
        self.self_attrs.push(NodeAttr::data(name, value));
        self
    }

    pub fn with_data_flag(mut self, name: &str) -> Self {
        self.self_attrs.push(NodeAttr::data_flag(name));
        self
    }

    pub fn with_direction(mut self, dir: IssDirection) -> Self {
        self.direction = dir;
        self
    }

    pub fn with_reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self
    }

    pub fn with_contrast(mut self, contrast: IssContrast) -> Self {
        self.contrast = contrast;
        self
    }

    pub fn with_forced_colors(mut self, forced: bool) -> Self {
        self.forced_colors = forced;
        self
    }

    pub fn with_viewport(mut self, width: f32, height: f32) -> Self {
        self.viewport_width = Some(width);
        self.viewport_height = Some(height);
        self
    }

    #[inline]
    pub fn with_viewport_width(mut self, width: f32) -> Self {
        self.viewport_width = Some(width);
        self
    }

    #[inline]
    pub fn with_dark(mut self, is_dark: bool) -> Self {
        self.is_dark = Some(is_dark);
        self
    }

    pub fn with_group_states(mut self, states: NodeStateFlags) -> Self {
        self.has_group = true;
        self.group_states = self.group_states.union(states);
        self
    }

    pub fn with_group_attr(mut self, attr: NodeAttr) -> Self {
        self.has_group = true;
        self.group_attrs.push(attr);
        self
    }

    pub fn with_named_group(mut self, name: &str, states: NodeStateFlags) -> Self {
        self.push_named_group(name, states, NodeStateFlags::NONE);
        self
    }

    pub fn push_named_group(
        &mut self,
        name: &str,
        states: NodeStateFlags,
        desc_states: NodeStateFlags,
    ) {
        if let Some(entry) = self.named_groups.iter_mut().find(|(n, _, _)| n == name) {
            entry.1 = entry.1.union(states);
            entry.2 = entry.2.union(desc_states);
        } else {
            self.named_groups.push((name.to_owned(), states, desc_states));
        }
    }

    pub fn push_named_group_attrs(&mut self, name: &str, attrs: &[NodeAttr]) {
        if attrs.is_empty() {
            return;
        }
        for a in attrs {
            self.named_group_attrs.push((name.to_owned(), a.clone()));
        }
    }

    pub fn with_peer_states(mut self, states: NodeStateFlags) -> Self {
        self.has_peer = true;
        self.peer_states = self.peer_states.union(states);
        self
    }

    pub fn with_peer_attr(mut self, attr: NodeAttr) -> Self {
        self.has_peer = true;
        self.peer_attrs.push(attr);
        self
    }

    pub fn with_named_peer(mut self, name: &str, states: NodeStateFlags) -> Self {
        self.push_named_peer(name, states, NodeStateFlags::NONE);
        self
    }

    pub fn push_named_peer(
        &mut self,
        name: &str,
        states: NodeStateFlags,
        desc_states: NodeStateFlags,
    ) {
        if let Some(entry) = self.named_peers.iter_mut().find(|(n, _, _)| n == name) {
            entry.1 = entry.1.union(states);
            entry.2 = entry.2.union(desc_states);
        } else {
            self.named_peers.push((name.to_owned(), states, desc_states));
        }
    }

    pub fn push_named_peer_attrs(&mut self, name: &str, attrs: &[NodeAttr]) {
        if attrs.is_empty() {
            return;
        }
        for a in attrs {
            self.named_peer_attrs.push((name.to_owned(), a.clone()));
        }
    }

    pub fn with_descendant_states(mut self, states: NodeStateFlags) -> Self {
        self.descendant_states = self.descendant_states.union(states);
        self
    }

    pub fn with_descendant_attr(mut self, attr: NodeAttr) -> Self {
        self.descendant_attrs.push(attr);
        self
    }

    pub fn with_ancestor_states(mut self, states: NodeStateFlags) -> Self {
        self.ancestor_states = self.ancestor_states.union(states);
        self
    }

    pub fn with_ancestor_attr(mut self, attr: NodeAttr) -> Self {
        self.ancestor_attrs.push(attr);
        self
    }

    pub fn with_container_width(mut self, width: f32) -> Self {
        self.container_width = Some(width);
        self
    }

    pub fn with_named_container(mut self, name: &str, width: f32) -> Self {
        self.push_named_container(name, width);
        self
    }

    pub fn push_named_container(&mut self, name: &str, width: f32) {
        if let Some(entry) = self.named_containers.iter_mut().find(|(n, _)| n == name) {
            entry.1 = width;
        } else {
            self.named_containers.push((name.to_owned(), width));
        }
    }

    #[inline]
    pub fn container_width_for(&self, name: &str) -> Option<f32> {
        if name.is_empty() {
            self.container_width
        } else {
            self.named_containers
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, w)| *w)
        }
    }

    #[inline]
    fn matches_self_simple_state(&self, st: SimpleState) -> bool {
        match st {
            SimpleState::First => self.child_pos.is_some_and(ChildPosition::is_first),
            SimpleState::Last => self.child_pos.is_some_and(ChildPosition::is_last),
            SimpleState::Only => self.child_pos.is_some_and(ChildPosition::is_only),
            SimpleState::Odd => self.child_pos.is_some_and(ChildPosition::is_odd),
            SimpleState::Even => self.child_pos.is_some_and(ChildPosition::is_even),
            SimpleState::FirstOfType => self.child_pos.is_some_and(ChildPosition::is_first_of_type),
            SimpleState::LastOfType => self.child_pos.is_some_and(ChildPosition::is_last_of_type),
            SimpleState::OnlyOfType => self.child_pos.is_some_and(ChildPosition::is_only_of_type),
            SimpleState::Empty => {
                self.self_states.contains(NodeStateFlags::EMPTY)
                    || self.child_pos.is_some_and(|p| p.is_empty)
            }
            SimpleState::Dark => {
                self.is_dark.unwrap_or(false) || self.self_states.contains(NodeStateFlags::DARK)
            }
            SimpleState::FocusWithin => {
                self.self_states.contains(NodeStateFlags::FOCUS_WITHIN)
                    || self.self_states.contains(NodeStateFlags::FOCUS)
                    || self.descendant_states.contains(NodeStateFlags::FOCUS)
            }
            SimpleState::Inert => {
                self.self_states.contains(NodeStateFlags::INERT)
                    || self.ancestor_states.contains(NodeStateFlags::INERT)
            }
            SimpleState::Enabled => {
                self.self_states.contains(NodeStateFlags::ENABLED)
                    && !self.self_states.contains(NodeStateFlags::DISABLED)
            }
            other => self.self_states.contains(other.to_flag()),
        }
    }

    #[inline]
    fn has_group_for_str(&self, name: &str) -> bool {
        if name.is_empty() {
            self.has_group
                || !self.group_states.is_empty()
                || !self.group_descendant_states.is_empty()
                || !self.group_attrs.is_empty()
                || !self.group_descendant_tokens.is_empty()
        } else {
            self.named_groups.iter().any(|(n, _, _)| n == name)
                || self.named_group_attrs.iter().any(|(n, _)| n == name)
        }
    }

    fn group_states_for_str(&self, name: &str) -> (NodeStateFlags, NodeStateFlags) {
        if name.is_empty() {
            (self.group_states, self.group_descendant_states)
        } else {
            self.named_groups
                .iter()
                .find(|(n, _, _)| n == name)
                .map_or((NodeStateFlags::NONE, NodeStateFlags::NONE), |(_, s, d)| {
                    (*s, *d)
                })
        }
    }

    #[inline]
    fn has_peer_for_str(&self, name: &str) -> bool {
        if name.is_empty() {
            self.has_peer
                || !self.peer_states.is_empty()
                || !self.peer_descendant_states.is_empty()
                || !self.peer_attrs.is_empty()
                || !self.peer_descendant_tokens.is_empty()
        } else {
            self.named_peers.iter().any(|(n, _, _)| n == name)
                || self.named_peer_attrs.iter().any(|(n, _)| n == name)
        }
    }

    fn peer_states_for_str(&self, name: &str) -> (NodeStateFlags, NodeStateFlags) {
        if name.is_empty() {
            (self.peer_states, self.peer_descendant_states)
        } else {
            self.named_peers
                .iter()
                .find(|(n, _, _)| n == name)
                .map_or((NodeStateFlags::NONE, NodeStateFlags::NONE), |(_, s, d)| {
                    (*s, *d)
                })
        }
    }

    fn matches_in_state(&self, st: SimpleState) -> bool {
        match st {
            SimpleState::Dark => {
                self.is_dark.unwrap_or(false)
                    || self.ancestor_states.contains(NodeStateFlags::DARK)
            }
            SimpleState::FocusWithin => {
                self.ancestor_states.contains(NodeStateFlags::FOCUS_WITHIN)
                    || self.ancestor_states.contains(NodeStateFlags::FOCUS)
            }
            other => self.ancestor_states.contains(other.to_flag()),
        }
    }

    #[inline]
    fn state_matches_flags(st: SimpleState, self_f: NodeStateFlags, desc_f: NodeStateFlags) -> bool {
        match st {
            SimpleState::FocusWithin => {
                self_f.contains(NodeStateFlags::FOCUS_WITHIN)
                    || self_f.contains(NodeStateFlags::FOCUS)
                    || desc_f.contains(NodeStateFlags::FOCUS)
            }
            SimpleState::Enabled => {
                self_f.contains(NodeStateFlags::ENABLED) && !self_f.contains(NodeStateFlags::DISABLED)
            }
            other => self_f.contains(other.to_flag()),
        }
    }

    fn arbitrary_matches_states(
        raw: &str,
        states: NodeStateFlags,
        tokens: &[String],
        attrs: &[NodeAttr],
    ) -> bool {
        let trimmed = raw.trim();
        let cleaned = trimmed.trim_start_matches(':');
        if let Some(st) = SimpleState::from_name(cleaned) {
            if st == SimpleState::Enabled {
                if states.contains(NodeStateFlags::ENABLED)
                    && !states.contains(NodeStateFlags::DISABLED)
                {
                    return true;
                }
            } else if states.contains(st.to_flag()) {
                return true;
            }
        }
        if let Some(attr_inner) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            if let Some(rest) = attr_inner.strip_prefix("data-") {
                let (k, v) = Self::split_attr_kv_unquoted(rest);
                return Self::matches_attr_slice_kv(AttrKind::Data, k, v, attrs);
            }
            if let Some(rest) = attr_inner.strip_prefix("aria-") {
                let (k, v) = Self::split_attr_kv_unquoted(rest);
                return Self::matches_attr_slice_kv(AttrKind::Aria, k, v, attrs);
            }
        }
        tokens
            .iter()
            .any(|t| t.as_str() == raw || t.as_str() == cleaned)
    }

    #[inline]
    fn split_attr_kv_unquoted(raw: &str) -> (&str, Option<&str>) {
        let trimmed = raw.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            let k = k.trim();
            let v = v.trim();
            let unq = v
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .or_else(|| v.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
                .unwrap_or(v);
            (k, Some(unq))
        } else {
            (trimmed, None)
        }
    }

    #[inline]
    fn matches_attr_slice_kv(
        kind: AttrKind,
        key: &str,
        value: Option<&str>,
        attrs: &[NodeAttr],
    ) -> bool {
        attrs.iter().any(|a| a.matches_kv(kind, key, value))
    }

    #[inline]
    fn matches_named_attr_slice_kv(
        kind: AttrKind,
        key: &str,
        value: Option<&str>,
        name: &str,
        attrs: &[(String, NodeAttr)],
    ) -> bool {
        attrs
            .iter()
            .any(|(n, a)| n == name && a.matches_kv(kind, key, value))
    }

    #[inline]
    fn matches_attr_target_kv(
        &self,
        kind: AttrKind,
        target: AttrTarget,
        key: &str,
        value: Option<&str>,
        name: &str,
    ) -> bool {
        match target {
            AttrTarget::SelfNode => Self::matches_attr_slice_kv(kind, key, value, &self.self_attrs),
            AttrTarget::NotSelf => !Self::matches_attr_slice_kv(kind, key, value, &self.self_attrs),
            AttrTarget::HasDescendant => {
                Self::matches_attr_slice_kv(kind, key, value, &self.descendant_attrs)
            }
            AttrTarget::NotHasDescendant => {
                !Self::matches_attr_slice_kv(kind, key, value, &self.descendant_attrs)
            }
            AttrTarget::InAncestor => {
                Self::matches_attr_slice_kv(kind, key, value, &self.ancestor_attrs)
            }
            AttrTarget::NotInAncestor => {
                !Self::matches_attr_slice_kv(kind, key, value, &self.ancestor_attrs)
            }
            AttrTarget::Group => {
                if name.is_empty() {
                    Self::matches_attr_slice_kv(kind, key, value, &self.group_attrs)
                } else {
                    Self::matches_named_attr_slice_kv(kind, key, value, name, &self.named_group_attrs)
                }
            }
            AttrTarget::NotGroup => {
                if !self.has_group_for_str(name) {
                    false
                } else if name.is_empty() {
                    !Self::matches_attr_slice_kv(kind, key, value, &self.group_attrs)
                } else {
                    !Self::matches_named_attr_slice_kv(
                        kind,
                        key,
                        value,
                        name,
                        &self.named_group_attrs,
                    )
                }
            }
            AttrTarget::Peer => {
                if name.is_empty() {
                    Self::matches_attr_slice_kv(kind, key, value, &self.peer_attrs)
                } else {
                    Self::matches_named_attr_slice_kv(kind, key, value, name, &self.named_peer_attrs)
                }
            }
            AttrTarget::NotPeer => {
                if !self.has_peer_for_str(name) {
                    false
                } else if name.is_empty() {
                    !Self::matches_attr_slice_kv(kind, key, value, &self.peer_attrs)
                } else {
                    !Self::matches_named_attr_slice_kv(kind, key, value, name, &self.named_peer_attrs)
                }
            }
        }
    }

    #[inline]
    pub fn matches_media(&self, pref: MediaPref) -> bool {
        match pref {
            MediaPref::Rtl => self.direction.is_rtl(),
            MediaPref::Ltr => self.direction.is_ltr(),
            MediaPref::MotionSafe => !self.reduced_motion,
            MediaPref::MotionReduce => self.reduced_motion,
            MediaPref::ContrastMore => self.contrast == IssContrast::More,
            MediaPref::ContrastLess => self.contrast == IssContrast::Less,
            MediaPref::ForcedColors => self.forced_colors,
            MediaPref::Portrait => match (self.viewport_width, self.viewport_height) {
                (Some(w), Some(h)) if w > 0.0 && h > 0.0 => h >= w,
                _ => false,
            },
            MediaPref::Landscape => match (self.viewport_width, self.viewport_height) {
                (Some(w), Some(h)) if w > 0.0 && h > 0.0 => w > h,
                _ => false,
            },
            MediaPref::Print => self.is_print,
            MediaPref::Noscript => self.is_noscript,
            MediaPref::Starting => self.self_states.contains(NodeStateFlags::STARTING),
            MediaPref::PointerFine => self.pointer == IssPointerKind::Fine,
            MediaPref::PointerCoarse => self.pointer == IssPointerKind::Coarse,
            MediaPref::PointerNone => self.pointer == IssPointerKind::None,
            MediaPref::AnyPointerFine => self.any_pointer == IssPointerKind::Fine,
            MediaPref::AnyPointerCoarse => self.any_pointer == IssPointerKind::Coarse,
            MediaPref::AnyPointerNone => self.any_pointer == IssPointerKind::None,
        }
    }

    /// Evaluates one storage-parameterized [`SelectorAtom<S>`] against this context.
    pub fn matches_atom_ref<S: Storage>(&self, atom: &SelectorAtom<S>) -> bool {
        match atom {
            SelectorAtom::Structural(st) => self.matches_self_simple_state(*st),
            SelectorAtom::NthChild(ab) => self
                .child_pos
                .is_some_and(|p| ab.matches_1based(p.pos_1based())),
            SelectorAtom::NthLastChild(ab) => self
                .child_pos
                .is_some_and(|p| ab.matches_1based(p.last_pos_1based())),
            SelectorAtom::NthOfType(ab) => self
                .child_pos
                .is_some_and(|p| ab.matches_1based(p.type_pos_1based())),
            SelectorAtom::NthLastOfType(ab) => self
                .child_pos
                .is_some_and(|p| ab.matches_1based(p.type_last_pos_1based())),
            SelectorAtom::Group { state, name } => {
                let n = name.as_ref().map_or("", AsRef::as_ref);
                let (gs, gd) = self.group_states_for_str(n);
                Self::state_matches_flags(*state, gs, gd)
            }
            SelectorAtom::GroupHas { state, name } => {
                let n = name.as_ref().map_or("", AsRef::as_ref);
                let (_, gd) = self.group_states_for_str(n);
                gd.contains(state.to_flag())
            }
            SelectorAtom::GroupHasArbitrary { raw, name } => {
                let n = name.as_ref().map_or("", AsRef::as_ref);
                let (_, gd) = self.group_states_for_str(n);
                Self::arbitrary_matches_states(
                    raw.as_ref(),
                    gd,
                    &self.group_descendant_tokens,
                    &self.group_attrs,
                )
            }
            SelectorAtom::GroupNot { state, name } => {
                let n = name.as_ref().map_or("", AsRef::as_ref);
                if !self.has_group_for_str(n) {
                    false
                } else {
                    let (gs, gd) = self.group_states_for_str(n);
                    !Self::state_matches_flags(*state, gs, gd)
                }
            }
            SelectorAtom::Peer { state, name } => {
                let n = name.as_ref().map_or("", AsRef::as_ref);
                let (ps, pd) = self.peer_states_for_str(n);
                Self::state_matches_flags(*state, ps, pd)
            }
            SelectorAtom::PeerHas { state, name } => {
                let n = name.as_ref().map_or("", AsRef::as_ref);
                let (_, pd) = self.peer_states_for_str(n);
                pd.contains(state.to_flag())
            }
            SelectorAtom::PeerHasArbitrary { raw, name } => {
                let n = name.as_ref().map_or("", AsRef::as_ref);
                let (_, pd) = self.peer_states_for_str(n);
                Self::arbitrary_matches_states(
                    raw.as_ref(),
                    pd,
                    &self.peer_descendant_tokens,
                    &self.peer_attrs,
                )
            }
            SelectorAtom::PeerNot { state, name } => {
                let n = name.as_ref().map_or("", AsRef::as_ref);
                if !self.has_peer_for_str(n) {
                    false
                } else {
                    let (ps, pd) = self.peer_states_for_str(n);
                    !Self::state_matches_flags(*state, ps, pd)
                }
            }
            SelectorAtom::DirectChild
            | SelectorAtom::AllDescendants
            | SelectorAtom::Pseudo(_) => false,
            SelectorAtom::SelfState(st) => self.matches_self_simple_state(*st),
            SelectorAtom::NotState(st) => !self.matches_self_simple_state(*st),
            SelectorAtom::NotGroup { state, name } => {
                let n = name.as_ref().map_or("", AsRef::as_ref);
                let (gs, gd) = self.group_states_for_str(n);
                !Self::state_matches_flags(*state, gs, gd)
            }
            SelectorAtom::NotPeer { state, name } => {
                let n = name.as_ref().map_or("", AsRef::as_ref);
                let (ps, pd) = self.peer_states_for_str(n);
                !Self::state_matches_flags(*state, ps, pd)
            }
            SelectorAtom::NotIn(st) => !self.matches_in_state(*st),
            SelectorAtom::NotNthChild(ab) => self
                .child_pos
                .is_none_or(|p| !ab.matches_1based(p.pos_1based())),
            SelectorAtom::NotNthLastChild(ab) => self
                .child_pos
                .is_none_or(|p| !ab.matches_1based(p.last_pos_1based())),
            SelectorAtom::NotNthOfType(ab) => self
                .child_pos
                .is_none_or(|p| !ab.matches_1based(p.type_pos_1based())),
            SelectorAtom::NotNthLastOfType(ab) => self
                .child_pos
                .is_none_or(|p| !ab.matches_1based(p.type_last_pos_1based())),
            SelectorAtom::NotHas(st) => !self.descendant_states.contains(st.to_flag()),
            SelectorAtom::NotArbitrary(raw) => !Self::arbitrary_matches_states(
                raw.as_ref(),
                self.self_states,
                &self.self_tokens,
                &self.self_attrs,
            ),
            SelectorAtom::HasState(st) => self.descendant_states.contains(st.to_flag()),
            SelectorAtom::HasArbitrary(raw) => Self::arbitrary_matches_states(
                raw.as_ref(),
                self.descendant_states,
                &self.descendant_tokens,
                &self.descendant_attrs,
            ),
            SelectorAtom::InState(st) => self.matches_in_state(*st),
            SelectorAtom::InArbitrary(raw) => Self::arbitrary_matches_states(
                raw.as_ref(),
                self.ancestor_states,
                &self.ancestor_tokens,
                &self.ancestor_attrs,
            ),
            SelectorAtom::Attr {
                kind,
                target,
                key,
                value,
                scope_name,
            } => {
                let scope = scope_name.as_ref().map_or("", AsRef::as_ref);
                let k = key.as_ref();
                let v = value.as_ref().map(AsRef::as_ref);
                self.matches_attr_target_kv(*kind, *target, k, v, scope)
            }
            SelectorAtom::Media(pref) => self.matches_media(*pref),
            SelectorAtom::ContainerMin { px_q, name } => {
                let n = name.as_ref().map_or("", AsRef::as_ref);
                let min_px = f32::from(*px_q) * 0.5;
                self.container_width_for(n).is_some_and(|w| w >= min_px)
            }
            SelectorAtom::ContainerMax { px_q, name } => {
                let n = name.as_ref().map_or("", AsRef::as_ref);
                let max_px = f32::from(u16::MAX.saturating_sub(*px_q)) * 0.5;
                self.container_width_for(n).is_some_and(|w| w < max_px)
            }
            SelectorAtom::Arbitrary(raw) => self.matches_arbitrary_variant(raw.as_ref()),
        }
    }

    fn matches_arbitrary_variant(&self, raw: &str) -> bool {
        let s = raw.trim();
        if s.contains("::")
            || s.starts_with("&>")
            || s.starts_with("& ")
            || s.starts_with("&~")
            || s.starts_with("&+")
        {
            return false;
        }
        if let Some(attr_rest) = s.strip_prefix("&[").and_then(|r| r.strip_suffix(']')) {
            if let Some(key_expr) = attr_rest.strip_prefix("data-") {
                let (k, v) = Self::split_attr_kv_unquoted(key_expr);
                return Self::matches_attr_slice_kv(AttrKind::Data, k, v, &self.self_attrs);
            }
            if let Some(key_expr) = attr_rest.strip_prefix("aria-") {
                let (k, v) = Self::split_attr_kv_unquoted(key_expr);
                return Self::matches_attr_slice_kv(AttrKind::Aria, k, v, &self.self_attrs);
            }
            return self.self_tokens.iter().any(|t| t == attr_rest);
        }
        if let Some(pseudo) = s.strip_prefix("&:") {
            if let Some(st) = SimpleState::from_name(pseudo) {
                return self.matches_self_simple_state(st);
            }
            return self.self_tokens.iter().any(|t| t == pseudo);
        }
        self.self_tokens.iter().any(|t| t == s)
    }

    /// Evaluates a full [`Predicate<S>`] against this [`SelectorEvalContext`] for the host element
    /// (rejecting pseudo-element and child/descendant combinator predicates).
    pub fn matches_predicate<S: Storage>(&self, pred: &Predicate<S>) -> bool {
        self.matches_predicate_with_pseudo(pred, None)
    }

    /// Evaluates a full [`Predicate<S>`] against this [`SelectorEvalContext`], optionally targeting
    /// a specific [`PseudoElement`] (`Some(PseudoElement::Before)` matches rules whose chain
    /// targets that pseudo-element; `None` matches only host-element rules).
    pub fn matches_predicate_with_pseudo<S: Storage>(
        &self,
        pred: &Predicate<S>,
        target_pseudo: Option<PseudoElement>,
    ) -> bool {
        if pred.vp_min_q != 0 {
            let min_px = f32::from(pred.vp_min_q) * 0.5;
            if self.viewport_width.is_none_or(|w| w < min_px) {
                return false;
            }
        }
        if pred.vp_max_q != 0 {
            let max_px = f32::from(u16::MAX.saturating_sub(pred.vp_max_q)) * 0.5;
            if self.viewport_width.is_none_or(|w| w >= max_px) {
                return false;
            }
        }
        if pred.cq_min_q != 0 {
            let min_px = f32::from(pred.cq_min_q) * 0.5;
            if self.container_width.is_none_or(|w| w < min_px) {
                return false;
            }
        }
        if pred.cq_max_q != 0 {
            let max_px = f32::from(u16::MAX.saturating_sub(pred.cq_max_q)) * 0.5;
            if self.container_width.is_none_or(|w| w >= max_px) {
                return false;
            }
        }
        if pred.media_flags != MediaFlags::NONE {
            let is_dark =
                self.is_dark.unwrap_or(false) || self.self_states.contains(NodeStateFlags::DARK);
            if (pred.media_flags & MediaFlags::DARK) != 0 && !is_dark {
                return false;
            }
            if (pred.media_flags & MediaFlags::MOTION_REDUCE) != 0 && !self.reduced_motion {
                return false;
            }
            if (pred.media_flags & MediaFlags::MOTION_SAFE) != 0 && self.reduced_motion {
                return false;
            }
            if (pred.media_flags & MediaFlags::CONTRAST_MORE) != 0
                && self.contrast != IssContrast::More
            {
                return false;
            }
            if (pred.media_flags & MediaFlags::CONTRAST_LESS) != 0
                && self.contrast != IssContrast::Less
            {
                return false;
            }
            if (pred.media_flags & MediaFlags::FORCED_COLORS) != 0 && !self.forced_colors {
                return false;
            }
        }
        if !pred.state_mask.is_empty() {
            let mut effective = self.self_states;
            if let Some(cp) = self.child_pos {
                effective = effective.union(cp.to_state_flags());
            }
            if self.is_dark.unwrap_or(false) {
                effective = effective.union(NodeStateFlags::DARK);
            }
            if self.self_states.contains(NodeStateFlags::FOCUS)
                || self.descendant_states.contains(NodeStateFlags::FOCUS)
            {
                effective = effective.union(NodeStateFlags::FOCUS_WITHIN);
            }
            if self.ancestor_states.contains(NodeStateFlags::INERT) {
                effective = effective.union(NodeStateFlags::INERT);
            }
            if effective.contains(NodeStateFlags::DISABLED) {
                effective = effective.without(NodeStateFlags::ENABLED);
            }
            if !effective.contains(pred.state_mask) {
                return false;
            }
        }

        let chain = pred.chain.as_ref();
        let mut saw_target_pseudo = false;
        for atom in chain {
            match atom {
                SelectorAtom::Pseudo(p) => {
                    if target_pseudo == Some(*p) {
                        saw_target_pseudo = true;
                    } else {
                        return false;
                    }
                }
                SelectorAtom::DirectChild | SelectorAtom::AllDescendants => return false,
                other => {
                    if !self.matches_atom_ref(other) {
                        return false;
                    }
                }
            }
        }
        if target_pseudo.is_some() && !saw_target_pseudo {
            return false;
        }
        true
    }
}
