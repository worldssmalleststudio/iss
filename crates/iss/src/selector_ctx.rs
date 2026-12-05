//! Zero-`unsafe` scoped runtime propagation for Tailwind CSS v4 Core Concepts states:
//! - `group` / `group/<name>` ancestor state & ARIA/data attribute propagation
//! - `peer` / `peer/<name>` preceding sibling state & ARIA/data attribute propagation
//! - Structural child positions (`first`, `last`, `only`, `odd`, `even`, `nth-*`, `nth-last-*`, `empty`)
//! - Direct-child (`*:*`) and all-descendant (`**:*`) cascade inheritance
//! - Relational `has-*`, negation `not-*`, and implicit ancestor `in-*` evaluation
//! - Scoped directionality (`dir_rtl`, `dir_ltr`, `with_direction`) and media preferences (`with_media_prefs`)
//! - Deterministic [`IssNodeState`] & [`IssGroupState`] hooks for both live interactive apps and static renders.

use std::cell::{Cell, RefCell};

use iced::advanced::widget::tree::{self, Tree};

use iss_core::{
    AttrKind, ChildPosition, ExtendedVariantEntry, InlineStr, IssDirection, IssThemeMode,
    NodeAttr, NodeStateFlags, SelectorEvalContext, SelectorMarkers, ViewportResolveCtx,
};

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
    pub named_groups: Vec<(InlineStr<24>, NodeStateFlags)>,
    pub named_group_attrs: Vec<(InlineStr<24>, Vec<NodeAttr>)>,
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
        let key = InlineStr::<24>::from_str(name);
        if let Some(entry) = self.named_groups.iter_mut().find(|(n, _)| *n == key) {
            entry.1 = entry.1.union(state.flags());
        } else {
            self.named_groups.push((key, state.flags()));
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
    pub(crate) markers: SelectorMarkers,
    pub(crate) forced_states: NodeStateFlags,
    pub(crate) forced_attrs: Option<Box<[NodeAttr]>>,
    pub(crate) is_empty: bool,
    pub(crate) may_be_hidden: bool,
    pub(crate) last_hidden: bool,
}

impl IssSelectorTreeState {
    pub(crate) fn new(
        markers: SelectorMarkers,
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
        }
    }

    #[inline]
    pub(crate) fn attrs_slice(&self) -> &[NodeAttr] {
        self.forced_attrs.as_deref().unwrap_or(&[])
    }
}

#[derive(Debug, Clone)]
pub(crate) struct AncestorFrame {
    pub(crate) markers: SelectorMarkers,
    pub(crate) self_states: NodeStateFlags,
    pub(crate) desc_states: NodeStateFlags,
    pub(crate) self_attrs: Vec<NodeAttr>,
}

#[derive(Debug, Clone)]
pub(crate) struct PeerSnapshot {
    pub(crate) markers: SelectorMarkers,
    pub(crate) self_states: NodeStateFlags,
    pub(crate) desc_states: NodeStateFlags,
    pub(crate) self_attrs: Vec<NodeAttr>,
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
    media_override: Option<ViewportResolveCtx>,
}

thread_local! {
    static SELECTOR_ACTIVE_DEPTH: Cell<u32> = const { Cell::new(0) };
    static CURRENT_DIR_RTL: Cell<bool> = const { Cell::new(false) };
    static HAS_MEDIA_OVERRIDE: Cell<bool> = const { Cell::new(false) };
    static SELECTOR_TLS: RefCell<SelectorTls> = RefCell::new(SelectorTls::default());
    static SUPPRESS_NATIVE_CHILD_SURFACE: Cell<bool> = const { Cell::new(false) };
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
}

const _: () = assert!(core::mem::size_of::<IssNativeStyleHint>() <= 24);

impl IssNativeStyleHint {
    const HAS_BG: u16 = 1 << 0;
    const HAS_BC: u16 = 1 << 1;
    const HAS_BW: u16 = 1 << 2;
    const HAS_RAD: u16 = 1 << 3;
    const HAS_TC: u16 = 1 << 4;

    #[inline]
    pub(crate) fn from_parts(
        bg: Option<iss_core::IssColor>,
        border_color: Option<iss_core::IssColor>,
        border_width: Option<f32>,
        border_radius: Option<[f32; 4]>,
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
            Some([tl, tr, br, bl]) => {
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
        }
    }

    pub(crate) fn apply_onto(&self, target: &mut iss_core::IssStyle) {
        if (self.flags & Self::HAS_BG) != 0 {
            target.apply_op(iss_core::StyleOp::Bg(self.bg));
        }
        if (self.flags & Self::HAS_BC) != 0 {
            target.apply_op(iss_core::StyleOp::BorderColor(self.border_color));
        }
        if (self.flags & Self::HAS_BW) != 0 {
            target.apply_op(iss_core::StyleOp::BorderWidth {
                mask: 0b1111,
                px: f32::from(self.bw_q4) / 16.0,
            });
        }
        if (self.flags & Self::HAS_RAD) != 0 {
            target.hot.border_radius = [
                iss_core::OptF32::some(f32::from(self.radius_q2[0]) / 2.0),
                iss_core::OptF32::some(f32::from(self.radius_q2[1]) / 2.0),
                iss_core::OptF32::some(f32::from(self.radius_q2[2]) / 2.0),
                iss_core::OptF32::some(f32::from(self.radius_q2[3]) / 2.0),
            ];
        }
        if (self.flags & Self::HAS_TC) != 0 {
            target.apply_op(iss_core::StyleOp::TextColor(self.text_color));
        }
        let pad_mask = ((self.flags >> 8) & 0x0f) as u8;
        if (pad_mask & 1) != 0 { target.hot.pad[0] = iss_core::OptF32::NONE; }
        if (pad_mask & 2) != 0 { target.hot.pad[1] = iss_core::OptF32::NONE; }
        if (pad_mask & 4) != 0 { target.hot.pad[2] = iss_core::OptF32::NONE; }
        if (pad_mask & 8) != 0 { target.hot.pad[3] = iss_core::OptF32::NONE; }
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

#[inline]
pub(crate) fn inc_selector_depth() {
    SELECTOR_ACTIVE_DEPTH.with(|d| d.set(d.get() + 1));
}

#[inline]
pub(crate) fn dec_selector_depth() {
    SELECTOR_ACTIVE_DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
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
}

#[inline]
pub(crate) fn is_selector_tree_hidden(tree: &Tree) -> bool {
    let inner = crate::iss_box::unwrap_transparent_scopes(tree);
    crate::iss_box::downcast_box_tree_state(inner)
        .and_then(|st| st.selector.as_deref())
        .is_some_and(|sel| sel.last_hidden)
}

/// Fast O(1) check returning `true` when an enclosing `dir_rtl` / `with_direction(Rtl)` scope is active.
#[inline]
pub fn is_current_direction_rtl() -> bool {
    CURRENT_DIR_RTL.with(Cell::get)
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
        let prev = CURRENT_DIR_RTL.with(|c| {
            let p = c.get();
            c.set(dir.is_rtl());
            p
        });
        SELECTOR_ACTIVE_DEPTH.with(|d| d.set(d.get() + 1));
        Self(prev)
    }
}

impl Drop for DirectionGuard {
    #[inline]
    fn drop(&mut self) {
        CURRENT_DIR_RTL.with(|c| c.set(self.0));
        SELECTOR_ACTIVE_DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
    }
}

/// Walks a child widget [`Tree`] to collect the union of descendant [`NodeStateFlags`] (for `has-*` / `group-has-*`).
pub(crate) fn subtree_node_states(tree: &Tree) -> NodeStateFlags {
    let mut flags = NodeStateFlags::NONE;
    if let Some(st) = crate::iss_box::downcast_box_tree_state(tree) {
        flags = flags.union(st.effective_self_states());
    }
    for child in &tree.children {
        flags = flags.union(subtree_node_states(child));
    }
    flags
}

/// Walks a child widget [`Tree`] to collect descendant ARIA/data attributes (for `has-aria-*` / `has-data-*`).
pub(crate) fn subtree_node_attrs(tree: &Tree) -> Vec<NodeAttr> {
    fn collect(tree: &Tree, out: &mut Vec<NodeAttr>) {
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

/// Returns `true` if a child tree (unwrapping transparent theme/dir scopes) is a dynamic [`crate::IssBox`].
#[inline]
pub(crate) fn is_selector_tree(tree: &Tree) -> bool {
    crate::iss_box::unwrap_transparent_scopes(tree).tag
        == tree::Tag::of::<crate::iss_box::IssDynamicBoxTag>()
}

/// Takes any pending `*:*` direct-child entries handed off by an enclosing container box.
pub(crate) fn take_pending_direct_ops() -> Vec<ExtendedVariantEntry> {
    if !has_active_selector_context() {
        return Vec::new();
    }
    SELECTOR_TLS.with(|tls| core::mem::take(&mut tls.borrow_mut().pending_direct_ops))
}

/// RAII guard pushing ancestor group/state/attr info and optional `**:*` / pending `*:*` ops.
pub(crate) struct AncestorScopeGuard {
    pushed_ancestor: bool,
    pushed_desc_ops: bool,
    prev_dir_rtl: Option<bool>,
    _theme_guard: crate::theme_scope::ThemeScopeGuard,
    prev_pending_direct: Vec<ExtendedVariantEntry>,
    prev_current_direct: Option<DirectChildFrame>,
}

impl AncestorScopeGuard {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn enter(
        markers: SelectorMarkers,
        self_states: NodeStateFlags,
        desc_states: NodeStateFlags,
        self_attrs: Vec<NodeAttr>,
        desc_attrs: Vec<NodeAttr>,
        descendant_ops: Vec<ExtendedVariantEntry>,
        direct_ops: Vec<ExtendedVariantEntry>,
        content_is_layout_delegate: bool,
        theme_scope_raw: u8,
    ) -> Self {
        SELECTOR_ACTIVE_DEPTH.with(|d| d.set(d.get() + 1));
        let prev_dir_rtl = if self_states.contains(NodeStateFlags::RTL) {
            Some(CURRENT_DIR_RTL.with(|c| {
                let p = c.get();
                c.set(true);
                p
            }))
        } else if self_states.contains(NodeStateFlags::LTR) {
            Some(CURRENT_DIR_RTL.with(|c| {
                let p = c.get();
                c.set(false);
                p
            }))
        } else {
            None
        };
        let active_mode = SELECTOR_TLS.with(|tls| {
            tls.borrow()
                .media_override
                .map_or(IssThemeMode::System, |v| v.theme_mode)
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
        SELECTOR_TLS.with(|tls| {
            let mut st = tls.borrow_mut();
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
                    peers: Vec::new(),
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
        if let Some(prev) = self.prev_dir_rtl {
            CURRENT_DIR_RTL.with(|c| c.set(prev));
        }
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
#[cfg(test)]
pub(crate) fn snapshot_current_selector_env(
    self_states: NodeStateFlags,
    self_attrs: &[NodeAttr],
    descendant_states: NodeStateFlags,
    descendant_attrs: &[NodeAttr],
    is_empty: bool,
) -> (
    SelectorEvalContext,
    Vec<ExtendedVariantEntry>,
    Vec<ExtendedVariantEntry>,
) {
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
) -> (
    SelectorEvalContext,
    Vec<ExtendedVariantEntry>,
    Vec<ExtendedVariantEntry>,
) {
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

    if !has_active_selector_context() && !HAS_MEDIA_OVERRIDE.with(Cell::get) {
        ctx.is_dark = Some(self_theme.unwrap_or(false));
        return (ctx, Vec::new(), Vec::new());
    }

    crate::container_query::snapshot_containers_into(&mut ctx);

    SELECTOR_TLS.with(|tls| {
        let st = tls.borrow();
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
                ctx.group_states = ctx.group_states.union(anc.self_states);
                ctx.group_descendant_states = ctx.group_descendant_states.union(anc.desc_states);
                if !anc.self_attrs.is_empty() {
                    ctx.group_attrs.extend_from_slice(&anc.self_attrs);
                }
            }
            for name in anc.markers.group_names_slice() {
                ctx.push_named_group(name.as_str(), anc.self_states, anc.desc_states);
                ctx.push_named_group_attrs(name.as_str(), &anc.self_attrs);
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
                    if !peer.self_attrs.is_empty() {
                        ctx.peer_attrs.extend_from_slice(&peer.self_attrs);
                    }
                }
                for name in peer.markers.peer_names_slice() {
                    ctx.push_named_peer(name.as_str(), peer.self_states, peer.desc_states);
                    ctx.push_named_peer_attrs(name.as_str(), &peer.self_attrs);
                }
            }
        }
        (ctx, desc_ops, direct_ops)
    })
}

/// Evaluates inherited `**:*` + `*:*` + node's own style against `ctx` in CSS cascade order
/// (respecting `!important` precedence and RTL logical flipping).
pub(crate) fn resolve_cascaded_style(
    base_style: &iss_core::IssStyle,
    ctx: &SelectorEvalContext,
    desc_ops: &[ExtendedVariantEntry],
    direct_ops: &[ExtendedVariantEntry],
) -> iss_core::IssStyle {
    let mut acc = iss_core::IssStyle::EMPTY;
    let states_key = ctx.self_states.to_variant_key();
    let mut has_important_inherited = false;

    // 1. Non-important all-descendant `**:*` defaults (lowest cascade priority).
    for entry in desc_ops {
        if entry.chain.contains_pseudo() {
            continue;
        }
        if entry.key.has_important() {
            has_important_inherited = true;
            continue;
        }
        if entry.key.matches_states(states_key) && ctx.matches_chain(&entry.chain) {
            acc.apply_op(entry.op);
        }
    }
    // 2. Non-important direct-child `*:*` defaults.
    for entry in direct_ops {
        if entry.chain.contains_pseudo() {
            continue;
        }
        if entry.key.has_important() {
            has_important_inherited = true;
            continue;
        }
        if entry.key.matches_states(states_key) && ctx.matches_chain(&entry.chain) {
            acc.apply_op(entry.op);
        }
    }
    // 3. Element's own base + conditional + extended styles beat non-important inherited defaults.
    let themed_base;
    let eff_base = if base_style.has_theme_tokens() {
        themed_base = crate::theme_scope::resolve_with_active_theme(base_style);
        &themed_base
    } else {
        base_style
    };
    let own = eff_base.resolve_with_selector_ctx(ctx);
    let mut merged = if acc.hot == iss_core::HotStyle::EMPTY
        && matches!(acc.cold, iss_core::ColdStorage::None)
        && matches!(acc.typo, iss_core::ColdTypoStorage::None)
    {
        own
    } else {
        if ctx.direction.is_rtl() {
            acc.flip_logical_for_rtl();
        }
        acc.recompute_features();
        acc.mix(own)
    };
    // 4. `!important` inherited `**:*` / `*:*` entries beat non-important child styles.
    if has_important_inherited {
        for entry in desc_ops.iter().chain(direct_ops.iter()) {
            if !entry.chain.contains_pseudo()
                && entry.key.has_important()
                && entry.key.matches_states(states_key)
                && ctx.matches_chain(&entry.chain)
            {
                merged.apply_op(entry.op);
            }
        }
        for entry in base_style.as_style_ref().extended_variants() {
            if !entry.chain.contains_pseudo()
                && entry.key.has_important()
                && entry.key.matches_states(states_key)
                && ctx.matches_chain(&entry.chain)
            {
                merged.apply_op(entry.op);
            }
        }
        if ctx.direction.is_rtl() {
            merged.flip_logical_for_rtl();
        }
        merged.recompute_features();
    }
    merged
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
    resolve_cascaded_style(&owned, &ctx, &desc_ops, &direct_ops)
}

/// Snapshot of active selector ancestor frames, `**:*` descendant ops, and media overrides
/// captured by [`crate::CapturedOverlayScope::capture`].
#[derive(Debug, Clone, Default)]
pub(crate) struct CapturedSelectorSnapshot {
    pub(crate) ancestors: Vec<AncestorFrame>,
    pub(crate) descendant_ops_stack: Vec<Vec<ExtendedVariantEntry>>,
    pub(crate) media_override: Option<ViewportResolveCtx>,
}

impl CapturedSelectorSnapshot {
    pub(crate) fn capture() -> Self {
        let has_sel = has_active_selector_context();
        let has_media = HAS_MEDIA_OVERRIDE.with(Cell::get);
        if !has_sel && !has_media {
            return Self::default();
        }
        SELECTOR_TLS.with(|tls| {
            let st = tls.borrow();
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
        let prev_media_flag = if has_media {
            HAS_MEDIA_OVERRIDE.with(|c| {
                let p = c.get();
                c.set(true);
                p
            })
        } else {
            false
        };
        let (ancestors_pushed, desc_ops_pushed, prev_media_override) = SELECTOR_TLS.with(|tls| {
            let mut st = tls.borrow_mut();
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
            (a_n, d_n, prev_m)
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
        if self.has_media {
            HAS_MEDIA_OVERRIDE.with(|c| c.set(self.prev_media_flag));
        }
        SELECTOR_TLS.with(|tls| {
            let mut st = tls.borrow_mut();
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

/// Runs a closure with a deterministic [`IssGroupState`] active on the current thread.
pub fn with_group_state<R>(state: &IssGroupState, f: impl FnOnce() -> R) -> R {
    let _dir_g = state.direction.map(DirectionGuard::enter);
    let mut markers = SelectorMarkers::EMPTY;
    if !state.unnamed_group.is_empty() || !state.unnamed_group_attrs.is_empty() {
        markers.add_group();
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
        Vec::new(),
        Vec::new(),
        false,
        0,
    );
    let mut named_guards = Vec::with_capacity(state.named_groups.len());
    for (name, flags) in &state.named_groups {
        let mut nm = SelectorMarkers::EMPTY;
        nm.add_group_name(name.as_str());
        let nattrs = state
            .named_group_attrs
            .iter()
            .find(|(n, _)| n == name)
            .map_or_else(Vec::new, |(_, a)| a.clone());
        named_guards.push(AncestorScopeGuard::enter(
            nm,
            *flags,
            NodeStateFlags::NONE,
            nattrs,
            Vec::new(),
            Vec::new(),
            Vec::new(),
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
    if !HAS_MEDIA_OVERRIDE.with(Cell::get) {
        return false;
    }
    SELECTOR_TLS.with(|tls| {
        tls.borrow()
            .media_override
            .is_some_and(|vp| vp.forced_colors)
    })
}

/// Returns the active W3C Forced Colors Mode system palette (`Canvas`, `CanvasText`, `Highlight`)
/// when `forced-colors` is active on the current thread, respecting dark vs light mode.
#[inline]
pub fn current_forced_colors_palette() -> Option<ForcedColorsPalette> {
    if !HAS_MEDIA_OVERRIDE.with(Cell::get) {
        return None;
    }
    let (forced, vp_dark) = SELECTOR_TLS.with(|tls| {
        tls.borrow()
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

thread_local! {
    static FORCED_COLOR_ADJUST_OPT_OUT: Cell<bool> = const { Cell::new(false) };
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
        let prev = FORCED_COLOR_ADJUST_OPT_OUT.with(|c| c.replace(next));
        Some(Self { prev })
    }
}

impl Drop for ForcedColorAdjustGuard {
    #[inline]
    fn drop(&mut self) {
        FORCED_COLOR_ADJUST_OPT_OUT.with(|c| c.set(self.prev));
    }
}

/// Returns the active [`ForcedColorsPalette`] for an element with local `forced-color-adjust`
/// setting, honoring inherited `forced-color-adjust-none` opt-out and local `auto` opt-back-in.
#[inline]
pub fn effective_forced_colors_palette(
    local: Option<iss_core::ForcedColorAdjust>,
) -> Option<ForcedColorsPalette> {
    if !HAS_MEDIA_OVERRIDE.with(Cell::get) {
        return None;
    }
    let opted_out = match local {
        Some(iss_core::ForcedColorAdjust::None) => true,
        Some(iss_core::ForcedColorAdjust::Auto) => false,
        None => FORCED_COLOR_ADJUST_OPT_OUT.with(Cell::get),
    };
    if opted_out {
        return None;
    }
    current_forced_colors_palette()
}

/// Runs a closure with viewport media preferences (`motion-reduce`, `contrast-more`, `forced-colors`,
/// `portrait`/`landscape`, `print`, `noscript`) active on the current thread.
pub fn with_media_prefs<R>(vp: &crate::IssViewport, f: impl FnOnce() -> R) -> R {
    let prev_flag = HAS_MEDIA_OVERRIDE.with(|c| {
        let p = c.get();
        c.set(true);
        p
    });
    let prev_vp = SELECTOR_TLS.with(|tls| tls.borrow_mut().media_override.replace(vp.to_resolve_ctx()));
    let _dir_g = DirectionGuard::enter(vp.direction);
    struct Reset(bool, Option<ViewportResolveCtx>);
    impl Drop for Reset {
        fn drop(&mut self) {
            HAS_MEDIA_OVERRIDE.with(|c| c.set(self.0));
            SELECTOR_TLS.with(|tls| tls.borrow_mut().media_override = self.1);
        }
    }
    let _reset = Reset(prev_flag, prev_vp);
    f()
}
