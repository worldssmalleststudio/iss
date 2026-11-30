//! Tailwind CSS v4 extended selector IR: `group`/`peer` (unnamed & named), structural pseudo-classes
//! (`first`, `last`, `only`, `odd`, `even`, `*-of-type`, `nth-*`, `nth-last-*`, `empty`),
//! direct-child (`*:*`), all-descendant (`**:*`), and relational (`has-*`, `not-*`, `in-*`) variants.
//!
//! Stored strictly out-of-line behind [`super::VariantStorage`] (`StaticExt` / `OwnedExt`) so
//! `HotStyle` (`<= 128 B`), `IssStyle` (`<= 192 B`), `StyleFlags` (`12 B`), and `TwStyle` (`8 B`)
//! pay zero extra bytes on simple styles.

use super::{InlineStr, StyleOp, VariantEntry, VariantKey};

/// W3C Selectors Level 4 `An+B` microsyntax value (`a * n + b`, `n >= 0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AnPlusB {
    pub a: i16,
    pub b: i16,
}

impl AnPlusB {
    pub const ODD: Self = Self { a: 2, b: 1 };
    pub const EVEN: Self = Self { a: 2, b: 0 };

    #[inline]
    pub const fn exact(n: i16) -> Self {
        Self { a: 0, b: n }
    }

    /// Parses W3C CSS `An+B` expressions (`odd`, `even`, `3`, `2n`, `2n+1`, `3n-1`, `-n+3`, `n+2`, etc.).
    ///
    /// Also strips Tailwind v4 `_of_<selector>` suffixes (e.g. `2n+1_of_.item`) cleanly before parsing.
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        let expr_part = if let Some((left, _)) = trimmed.split_once("_of_") {
            left
        } else if let Some((left, _)) = trimmed.split_once(" of ") {
            left
        } else {
            trimmed
        };
        let compact: String = expr_part
            .chars()
            .filter(|c| !c.is_ascii_whitespace() && *c != '_')
            .map(|c| c.to_ascii_lowercase())
            .collect();
        if compact.is_empty() {
            return None;
        }
        if compact == "odd" {
            return Some(Self::ODD);
        }
        if compact == "even" {
            return Some(Self::EVEN);
        }
        if let Some(n_pos) = compact.find('n') {
            let a_str = &compact[..n_pos];
            let b_str = &compact[n_pos + 1..];
            let a: i16 = match a_str {
                "" | "+" => 1,
                "-" => -1,
                other => other.parse().ok()?,
            };
            let b: i16 = if b_str.is_empty() {
                0
            } else {
                if !b_str.starts_with('+') && !b_str.starts_with('-') {
                    return None;
                }
                b_str.parse().ok()?
            };
            Some(Self { a, b })
        } else {
            let b: i16 = compact.parse().ok()?;
            Some(Self { a: 0, b })
        }
    }

    /// Returns `true` if a 1-based child position (`pos >= 1`) matches `An+B` for some integer `n >= 0`.
    #[inline]
    pub const fn matches_1based(self, pos: usize) -> bool {
        if pos == 0 {
            return false;
        }
        let p = pos as i32;
        let a = self.a as i32;
        let b = self.b as i32;
        if a == 0 {
            return p == b;
        }
        let diff = p - b;
        if a > 0 {
            diff >= 0 && (diff % a) == 0
        } else {
            diff <= 0 && (diff % a) == 0
        }
    }

    /// Formats canonical CSS `An+B` syntax for stylesheet rules.
    pub fn to_css(self) -> String {
        if self.a == 0 {
            return format!("{}", self.b);
        }
        if self.a == 2 && self.b == 1 {
            return String::from("odd");
        }
        if self.a == 2 && self.b == 0 {
            return String::from("even");
        }
        let a_part = match self.a {
            1 => String::from("n"),
            -1 => String::from("-n"),
            v => format!("{v}n"),
        };
        if self.b == 0 {
            a_part
        } else if self.b > 0 {
            format!("{a_part}+{}", self.b)
        } else {
            format!("{a_part}{}", self.b)
        }
    }
}

/// Compact 32-bit bitmask of live or simulated interactive/form/structural states on a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct NodeStateFlags(pub u32);

impl NodeStateFlags {
    pub const NONE: Self = Self(0);
    pub const HOVER: Self = Self(1 << 0);
    pub const FOCUS: Self = Self(1 << 1);
    pub const FOCUS_WITHIN: Self = Self(1 << 2);
    pub const FOCUS_VISIBLE: Self = Self(1 << 3);
    pub const ACTIVE: Self = Self(1 << 4);
    pub const DISABLED: Self = Self(1 << 5);
    pub const CHECKED: Self = Self(1 << 6);
    pub const INVALID: Self = Self(1 << 7);
    pub const VALID: Self = Self(1 << 8);
    pub const REQUIRED: Self = Self(1 << 9);
    pub const PLACEHOLDER_SHOWN: Self = Self(1 << 10);
    pub const OPEN: Self = Self(1 << 11);
    pub const EMPTY: Self = Self(1 << 12);
    pub const FIRST: Self = Self(1 << 13);
    pub const LAST: Self = Self(1 << 14);
    pub const ONLY: Self = Self(1 << 15);
    pub const ODD: Self = Self(1 << 16);
    pub const EVEN: Self = Self(1 << 17);
    pub const DARK: Self = Self(1 << 18);

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// Converts basic interactive bits into [`VariantKey`] state bits.
    #[inline]
    pub const fn to_variant_key(self) -> VariantKey {
        let mut bits = 0u16;
        if self.contains(Self::HOVER) {
            bits |= VariantKey::HOVER.0;
        }
        if self.contains(Self::ACTIVE) {
            bits |= VariantKey::ACTIVE.0;
        }
        if self.contains(Self::FOCUS) {
            bits |= VariantKey::FOCUS.0;
        }
        if self.contains(Self::FOCUS_VISIBLE) {
            bits |= VariantKey::FOCUS_VISIBLE.0;
        }
        if self.contains(Self::DISABLED) {
            bits |= VariantKey::DISABLED.0;
        }
        VariantKey(bits)
    }
}

/// Named pseudo-class state used by `group-*`, `peer-*`, structural, `has-*`, `not-*`, and `in-*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum SimpleState {
    Hover = 1,
    Focus = 2,
    FocusWithin = 3,
    FocusVisible = 4,
    Active = 5,
    Disabled = 6,
    Checked = 7,
    Invalid = 8,
    Valid = 9,
    Required = 10,
    PlaceholderShown = 11,
    Open = 12,
    Empty = 13,
    First = 14,
    Last = 15,
    Only = 16,
    Odd = 17,
    Even = 18,
    FirstOfType = 19,
    LastOfType = 20,
    OnlyOfType = 21,
    Dark = 22,
}

impl SimpleState {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "hover" => Some(Self::Hover),
            "focus" => Some(Self::Focus),
            "focus-within" => Some(Self::FocusWithin),
            "focus-visible" => Some(Self::FocusVisible),
            "active" => Some(Self::Active),
            "disabled" => Some(Self::Disabled),
            "checked" => Some(Self::Checked),
            "invalid" => Some(Self::Invalid),
            "valid" => Some(Self::Valid),
            "required" => Some(Self::Required),
            "placeholder-shown" => Some(Self::PlaceholderShown),
            "open" => Some(Self::Open),
            "empty" => Some(Self::Empty),
            "first" => Some(Self::First),
            "last" => Some(Self::Last),
            "only" => Some(Self::Only),
            "odd" => Some(Self::Odd),
            "even" => Some(Self::Even),
            "first-of-type" => Some(Self::FirstOfType),
            "last-of-type" => Some(Self::LastOfType),
            "only-of-type" => Some(Self::OnlyOfType),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }

    #[inline]
    pub const fn to_flag(self) -> NodeStateFlags {
        match self {
            Self::Hover => NodeStateFlags::HOVER,
            Self::Focus => NodeStateFlags::FOCUS,
            Self::FocusWithin => NodeStateFlags::FOCUS_WITHIN,
            Self::FocusVisible => NodeStateFlags::FOCUS_VISIBLE,
            Self::Active => NodeStateFlags::ACTIVE,
            Self::Disabled => NodeStateFlags::DISABLED,
            Self::Checked => NodeStateFlags::CHECKED,
            Self::Invalid => NodeStateFlags::INVALID,
            Self::Valid => NodeStateFlags::VALID,
            Self::Required => NodeStateFlags::REQUIRED,
            Self::PlaceholderShown => NodeStateFlags::PLACEHOLDER_SHOWN,
            Self::Open => NodeStateFlags::OPEN,
            Self::Empty => NodeStateFlags::EMPTY,
            Self::First | Self::FirstOfType => NodeStateFlags::FIRST,
            Self::Last | Self::LastOfType => NodeStateFlags::LAST,
            Self::Only | Self::OnlyOfType => NodeStateFlags::ONLY,
            Self::Odd => NodeStateFlags::ODD,
            Self::Even => NodeStateFlags::EVEN,
            Self::Dark => NodeStateFlags::DARK,
        }
    }

    /// Standard CSS pseudo-class spelling.
    pub const fn to_css_pseudo(self) -> &'static str {
        match self {
            Self::Hover => ":hover",
            Self::Focus => ":focus",
            Self::FocusWithin => ":focus-within",
            Self::FocusVisible => ":focus-visible",
            Self::Active => ":active",
            Self::Disabled => ":disabled",
            Self::Checked => ":checked",
            Self::Invalid => ":invalid",
            Self::Valid => ":valid",
            Self::Required => ":required",
            Self::PlaceholderShown => ":placeholder-shown",
            Self::Open => ":is([open], :popover-open, :open)",
            Self::Empty => ":empty",
            Self::First => ":first-child",
            Self::Last => ":last-child",
            Self::Only => ":only-child",
            Self::Odd => ":nth-child(odd)",
            Self::Even => ":nth-child(even)",
            Self::FirstOfType => ":first-of-type",
            Self::LastOfType => ":last-of-type",
            Self::OnlyOfType => ":only-of-type",
            Self::Dark => ".dark",
        }
    }

    /// Deterministic simulation class matched alongside native CSS pseudo-classes in headless parity.
    pub const fn to_sim_class(self) -> Option<&'static str> {
        match self {
            Self::Hover => Some(".iss-hover"),
            Self::Focus => Some(".iss-focus"),
            Self::FocusWithin => Some(".iss-focus-within"),
            Self::FocusVisible => Some(".iss-focus-visible"),
            Self::Active => Some(".iss-active"),
            Self::Disabled => Some(".iss-disabled"),
            Self::Checked => Some(".iss-checked"),
            Self::Invalid => Some(".iss-invalid"),
            Self::Valid => Some(".iss-valid"),
            Self::Required => Some(".iss-required"),
            Self::PlaceholderShown => Some(".iss-placeholder-shown"),
            Self::Open => Some(".iss-open"),
            Self::Dark => Some(".iss-dark"),
            Self::Empty
            | Self::First
            | Self::Last
            | Self::Only
            | Self::Odd
            | Self::Even
            | Self::FirstOfType
            | Self::LastOfType
            | Self::OnlyOfType => None,
        }
    }

    /// Combined CSS selector matching either the native pseudo-class OR its deterministic parity class.
    pub fn to_css_matcher(self) -> String {
        match self.to_sim_class() {
            Some(sim) => format!(":is({}, {sim})", self.to_css_pseudo()),
            None => String::from(self.to_css_pseudo()),
        }
    }
}

/// One atomic extended selector predicate (`Copy`, `const`-constructible for `.rodata`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectorAtom {
    /// `first`, `last`, `only`, `odd`, `even`, `first-of-type`, `last-of-type`, `only-of-type`, `empty`.
    Structural(SimpleState),
    /// `nth-<n>` / `nth-[An+B]`.
    NthChild(AnPlusB),
    /// `nth-last-<n>` / `nth-last-[An+B]`.
    NthLastChild(AnPlusB),
    /// `nth-of-type-<n>` / `nth-of-type-[An+B]`.
    NthOfType(AnPlusB),
    /// `nth-last-of-type-<n>` / `nth-last-of-type-[An+B]`.
    NthLastOfType(AnPlusB),
    /// `group-<state>` (empty `name`) or `group-<state>/<name>`.
    Group {
        state: SimpleState,
        name: InlineStr<24>,
    },
    /// `group-has-<state>` / `group-has-<state>/<name>`.
    GroupHas {
        state: SimpleState,
        name: InlineStr<24>,
    },
    /// `group-has-[<raw>]` / `group-has-[<raw>]/<name>`.
    GroupHasArbitrary {
        raw: InlineStr<16>,
        name: InlineStr<16>,
    },
    /// `group-not-<state>` / `group-not-<state>/<name>`.
    GroupNot {
        state: SimpleState,
        name: InlineStr<24>,
    },
    /// `peer-<state>` (empty `name`) or `peer-<state>/<name>`.
    Peer {
        state: SimpleState,
        name: InlineStr<24>,
    },
    /// `peer-has-<state>` / `peer-has-<state>/<name>`.
    PeerHas {
        state: SimpleState,
        name: InlineStr<24>,
    },
    /// `peer-has-[<raw>]` / `peer-has-[<raw>]/<name>`.
    PeerHasArbitrary {
        raw: InlineStr<16>,
        name: InlineStr<16>,
    },
    /// `peer-not-<state>` / `peer-not-<state>/<name>`.
    PeerNot {
        state: SimpleState,
        name: InlineStr<24>,
    },
    /// Tailwind v4 direct-child variant (`*:*`).
    DirectChild,
    /// Tailwind v4 all-descendant variant (`**:*`).
    AllDescendants,
    /// Post-combinator self-state predicate (e.g. `*:hover:*`, `**:focus:*`).
    SelfState(SimpleState),
    /// `not-<state>` (`not-hover`, `not-first`, `not-last`, `not-checked`, etc.).
    NotState(SimpleState),
    /// `not-group-<state>` / `not-group-<state>/<name>` (`:not(:where(.group):hover *)`).
    NotGroup {
        state: SimpleState,
        name: InlineStr<24>,
    },
    /// `not-peer-<state>` / `not-peer-<state>/<name>` (`:not(:where(.peer):checked ~ *)`).
    NotPeer {
        state: SimpleState,
        name: InlineStr<24>,
    },
    /// `not-in-<state>` (`:not(:where(:focus) *)`).
    NotIn(SimpleState),
    /// `not-nth-<n>` / `not-nth-[An+B]`.
    NotNthChild(AnPlusB),
    /// `not-nth-last-<n>` / `not-nth-last-[An+B]`.
    NotNthLastChild(AnPlusB),
    /// `not-nth-of-type-<n>` / `not-nth-of-type-[An+B]`.
    NotNthOfType(AnPlusB),
    /// `not-nth-last-of-type-<n>` / `not-nth-last-of-type-[An+B]`.
    NotNthLastOfType(AnPlusB),
    /// `not-has-<state>`.
    NotHas(SimpleState),
    /// `not-[...]` or `not-supports-[...]`.
    NotArbitrary(InlineStr<24>),
    /// `has-<state>` (`has-checked`, `has-focus`, `has-hover`, etc.).
    HasState(SimpleState),
    /// `has-[...]`.
    HasArbitrary(InlineStr<24>),
    /// `in-<state>` (any ancestor holds state without requiring `group`).
    InState(SimpleState),
    /// `in-[...]`.
    InArbitrary(InlineStr<24>),
}

/// Up to 4 stacked extended selector atoms on a single utility token (e.g. `group-hover/card:*:not-last:bg-sky-500`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SelectorChain {
    pub atoms: [Option<SelectorAtom>; 4],
    pub len: u8,
}

impl Default for SelectorChain {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl SelectorChain {
    pub const EMPTY: Self = Self {
        atoms: [None; 4],
        len: 0,
    };

    #[inline]
    pub const fn single(atom: SelectorAtom) -> Self {
        Self {
            atoms: [Some(atom), None, None, None],
            len: 1,
        }
    }

    #[inline]
    pub const fn is_empty(self) -> bool {
        self.len == 0
    }

    #[inline]
    pub const fn push(mut self, atom: SelectorAtom) -> Option<Self> {
        let idx = self.len as usize;
        if idx >= 4 {
            return None;
        }
        self.atoms[idx] = Some(atom);
        self.len += 1;
        Some(self)
    }

    #[inline]
    pub const fn concat(mut self, other: Self) -> Option<Self> {
        let mut i = 0usize;
        while i < other.len as usize {
            if let Some(a) = other.atoms[i] {
                match self.push(a) {
                    Some(next) => self = next,
                    None => return None,
                }
            }
            i += 1;
        }
        Some(self)
    }

    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = SelectorAtom> + '_ {
        self.atoms[..self.len as usize].iter().filter_map(|a| *a)
    }

    #[inline]
    pub fn contains_direct_child(&self) -> bool {
        self.iter().any(|a| matches!(a, SelectorAtom::DirectChild))
    }

    #[inline]
    pub fn contains_all_descendants(&self) -> bool {
        self.iter()
            .any(|a| matches!(a, SelectorAtom::AllDescendants))
    }

    /// Removes the first occurrence of `DirectChild` or `AllDescendants`, returning the remaining chain
    /// to be evaluated on the target child/descendant element.
    pub fn without_child_combinator(&self, direct_only: bool) -> Option<Self> {
        let mut out = Self::EMPTY;
        let mut stripped = false;
        for atom in self.iter() {
            let is_target = if direct_only {
                matches!(atom, SelectorAtom::DirectChild)
            } else {
                matches!(atom, SelectorAtom::AllDescendants)
            };
            if is_target && !stripped {
                stripped = true;
                continue;
            }
            out = out.push(atom)?;
        }
        stripped.then_some(out)
    }
}

/// Group & peer marker classes (`group`, `group/<name>`, `peer`, `peer/<name>`) attached to an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct SelectorMarkers {
    pub is_group: bool,
    pub is_peer: bool,
    pub group_names: [InlineStr<24>; 2],
    pub group_name_len: u8,
    pub peer_names: [InlineStr<24>; 2],
    pub peer_name_len: u8,
}

impl SelectorMarkers {
    pub const EMPTY: Self = Self {
        is_group: false,
        is_peer: false,
        group_names: [InlineStr::EMPTY; 2],
        group_name_len: 0,
        peer_names: [InlineStr::EMPTY; 2],
        peer_name_len: 0,
    };

    #[inline]
    pub const fn is_empty(&self) -> bool {
        !self.is_group
            && !self.is_peer
            && self.group_name_len == 0
            && self.peer_name_len == 0
    }

    #[inline]
    pub fn add_group(&mut self) {
        self.is_group = true;
    }

    #[inline]
    pub fn add_peer(&mut self) {
        self.is_peer = true;
    }

    pub fn add_group_name(&mut self, name: &str) {
        let s = InlineStr::<24>::from_str(name);
        if s.is_empty() {
            return;
        }
        for i in 0..self.group_name_len as usize {
            if self.group_names[i] == s {
                return;
            }
        }
        if (self.group_name_len as usize) < 2 {
            self.group_names[self.group_name_len as usize] = s;
            self.group_name_len += 1;
        }
    }

    pub fn add_peer_name(&mut self, name: &str) {
        let s = InlineStr::<24>::from_str(name);
        if s.is_empty() {
            return;
        }
        for i in 0..self.peer_name_len as usize {
            if self.peer_names[i] == s {
                return;
            }
        }
        if (self.peer_name_len as usize) < 2 {
            self.peer_names[self.peer_name_len as usize] = s;
            self.peer_name_len += 1;
        }
    }

    #[inline]
    pub fn group_names_slice(&self) -> &[InlineStr<24>] {
        &self.group_names[..self.group_name_len as usize]
    }

    #[inline]
    pub fn peer_names_slice(&self) -> &[InlineStr<24>] {
        &self.peer_names[..self.peer_name_len as usize]
    }

    #[inline]
    pub fn has_any_group(&self) -> bool {
        self.is_group || self.group_name_len > 0
    }

    #[inline]
    pub fn has_any_peer(&self) -> bool {
        self.is_peer || self.peer_name_len > 0
    }

    pub fn merge(&mut self, other: &Self) {
        if other.is_group {
            self.is_group = true;
        }
        if other.is_peer {
            self.is_peer = true;
        }
        for n in other.group_names_slice() {
            self.add_group_name(n.as_str());
        }
        for n in other.peer_names_slice() {
            self.add_peer_name(n.as_str());
        }
    }
}

/// One sparse extended selector override entry (`VariantKey` + [`SelectorChain`] + [`StyleOp`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtendedVariantEntry {
    pub key: VariantKey,
    pub chain: SelectorChain,
    pub op: StyleOp,
}

/// Static `.rodata` bundle storing standard variants, extended selector variants, and group/peer markers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaticExtendedVariants {
    pub variants: &'static [VariantEntry],
    pub extended: &'static [ExtendedVariantEntry],
    pub markers: SelectorMarkers,
}

/// Owned runtime bundle storing standard variants, extended selector variants, and group/peer markers.
#[derive(Debug, Clone, Default)]
pub struct OwnedExtendedVariants {
    pub variants: Vec<VariantEntry>,
    pub extended: Vec<ExtendedVariantEntry>,
    pub markers: SelectorMarkers,
}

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
    pub is_dark: Option<bool>,
    pub self_states: NodeStateFlags,
    pub child_pos: Option<ChildPosition>,
    /// Union of live/simulated states across all descendants (for `has-*`).
    pub descendant_states: NodeStateFlags,
    /// Arbitrary tags/selectors present in descendants (for `has-[...]`).
    pub descendant_tokens: Vec<InlineStr<24>>,
    /// Union of live/simulated states across ALL ancestors without requiring `group` (for `in-*`).
    pub ancestor_states: NodeStateFlags,
    /// Arbitrary tags/classes present on ancestors (for `in-[...]`).
    pub ancestor_tokens: Vec<InlineStr<24>>,
    /// Union of states across ancestor `.group` elements.
    pub group_states: NodeStateFlags,
    /// Union of descendant states across ancestor `.group` elements (for `group-has-*`).
    pub group_descendant_states: NodeStateFlags,
    /// Active named ancestor groups `(name, group_self_states, group_descendant_states)`.
    pub named_groups: Vec<(InlineStr<24>, NodeStateFlags, NodeStateFlags)>,
    /// Union of states across preceding `.peer` siblings.
    pub peer_states: NodeStateFlags,
    /// Union of descendant states across preceding `.peer` siblings (for `peer-has-*`).
    pub peer_descendant_states: NodeStateFlags,
    /// Active named preceding peers `(name, peer_self_states, peer_descendant_states)`.
    pub named_peers: Vec<(InlineStr<24>, NodeStateFlags, NodeStateFlags)>,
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
        self
    }

    pub fn with_group_states(mut self, states: NodeStateFlags) -> Self {
        self.group_states = self.group_states.union(states);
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
        let key = InlineStr::<24>::from_str(name);
        if let Some(entry) = self.named_groups.iter_mut().find(|(n, _, _)| *n == key) {
            entry.1 = entry.1.union(states);
            entry.2 = entry.2.union(desc_states);
        } else {
            self.named_groups.push((key, states, desc_states));
        }
    }

    pub fn with_peer_states(mut self, states: NodeStateFlags) -> Self {
        self.peer_states = self.peer_states.union(states);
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
        let key = InlineStr::<24>::from_str(name);
        if let Some(entry) = self.named_peers.iter_mut().find(|(n, _, _)| *n == key) {
            entry.1 = entry.1.union(states);
            entry.2 = entry.2.union(desc_states);
        } else {
            self.named_peers.push((key, states, desc_states));
        }
    }

    pub fn with_descendant_states(mut self, states: NodeStateFlags) -> Self {
        self.descendant_states = self.descendant_states.union(states);
        self
    }

    pub fn with_ancestor_states(mut self, states: NodeStateFlags) -> Self {
        self.ancestor_states = self.ancestor_states.union(states);
        self
    }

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
            other => self.self_states.contains(other.to_flag()),
        }
    }

    fn group_states_for_str(&self, name: &str) -> (NodeStateFlags, NodeStateFlags) {
        if name.is_empty() {
            (self.group_states, self.group_descendant_states)
        } else {
            self.named_groups
                .iter()
                .find(|(n, _, _)| n.as_str() == name)
                .map_or((NodeStateFlags::NONE, NodeStateFlags::NONE), |(_, s, d)| {
                    (*s, *d)
                })
        }
    }

    fn peer_states_for_str(&self, name: &str) -> (NodeStateFlags, NodeStateFlags) {
        if name.is_empty() {
            (self.peer_states, self.peer_descendant_states)
        } else {
            self.named_peers
                .iter()
                .find(|(n, _, _)| n.as_str() == name)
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

    fn state_matches_flags(st: SimpleState, self_f: NodeStateFlags, desc_f: NodeStateFlags) -> bool {
        match st {
            SimpleState::FocusWithin => {
                self_f.contains(NodeStateFlags::FOCUS_WITHIN)
                    || self_f.contains(NodeStateFlags::FOCUS)
                    || desc_f.contains(NodeStateFlags::FOCUS)
            }
            other => self_f.contains(other.to_flag()),
        }
    }

    fn arbitrary_matches_states(raw: &str, states: NodeStateFlags, tokens: &[InlineStr<24>]) -> bool {
        let cleaned = raw.trim().trim_start_matches(':');
        if let Some(st) = SimpleState::from_name(cleaned) {
            if states.contains(st.to_flag()) {
                return true;
            }
        }
        tokens.iter().any(|t| t.as_str() == raw || t.as_str() == cleaned)
    }

    /// Evaluates one [`SelectorAtom`] against this context.
    pub fn matches_atom(&self, atom: SelectorAtom) -> bool {
        match atom {
            SelectorAtom::Structural(st) => self.matches_self_simple_state(st),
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
                let (gs, gd) = self.group_states_for_str(name.as_str());
                Self::state_matches_flags(state, gs, gd)
            }
            SelectorAtom::GroupHas { state, name } => {
                let (_, gd) = self.group_states_for_str(name.as_str());
                gd.contains(state.to_flag())
            }
            SelectorAtom::GroupHasArbitrary { raw, name } => {
                let (_, gd) = self.group_states_for_str(name.as_str());
                Self::arbitrary_matches_states(raw.as_str(), gd, &self.descendant_tokens)
            }
            SelectorAtom::GroupNot { state, name } => {
                let (gs, gd) = self.group_states_for_str(name.as_str());
                !Self::state_matches_flags(state, gs, gd)
            }
            SelectorAtom::Peer { state, name } => {
                let (ps, pd) = self.peer_states_for_str(name.as_str());
                Self::state_matches_flags(state, ps, pd)
            }
            SelectorAtom::PeerHas { state, name } => {
                let (_, pd) = self.peer_states_for_str(name.as_str());
                pd.contains(state.to_flag())
            }
            SelectorAtom::PeerHasArbitrary { raw, name } => {
                let (_, pd) = self.peer_states_for_str(name.as_str());
                Self::arbitrary_matches_states(raw.as_str(), pd, &self.descendant_tokens)
            }
            SelectorAtom::PeerNot { state, name } => {
                let (ps, pd) = self.peer_states_for_str(name.as_str());
                !Self::state_matches_flags(state, ps, pd)
            }
            // Combinators apply on children/descendants, never directly on the declaring container.
            SelectorAtom::DirectChild | SelectorAtom::AllDescendants => false,
            SelectorAtom::SelfState(st) => self.matches_self_simple_state(st),
            SelectorAtom::NotState(st) => !self.matches_self_simple_state(st),
            SelectorAtom::NotGroup { state, name } => {
                let (gs, gd) = self.group_states_for_str(name.as_str());
                !Self::state_matches_flags(state, gs, gd)
            }
            SelectorAtom::NotPeer { state, name } => {
                let (ps, pd) = self.peer_states_for_str(name.as_str());
                !Self::state_matches_flags(state, ps, pd)
            }
            SelectorAtom::NotIn(st) => !self.matches_in_state(st),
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
            SelectorAtom::NotArbitrary(raw) => {
                !Self::arbitrary_matches_states(raw.as_str(), self.self_states, &self.ancestor_tokens)
            }
            SelectorAtom::HasState(st) => self.descendant_states.contains(st.to_flag()),
            SelectorAtom::HasArbitrary(raw) => Self::arbitrary_matches_states(
                raw.as_str(),
                self.descendant_states,
                &self.descendant_tokens,
            ),
            SelectorAtom::InState(st) => self.matches_in_state(st),
            SelectorAtom::InArbitrary(raw) => Self::arbitrary_matches_states(
                raw.as_str(),
                self.ancestor_states,
                &self.ancestor_tokens,
            ),
        }
    }

    /// Evaluates every atom in a [`SelectorChain`] (logical AND across stacked variants).
    pub fn matches_chain(&self, chain: &SelectorChain) -> bool {
        if chain.is_empty() {
            return true;
        }
        chain.iter().all(|a| self.matches_atom(a))
    }
}

// CSS selector formatting lives in `crate::css::selectors` (re-exported via `crate::style`).
