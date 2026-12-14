//! Tailwind CSS v4 extended selector IR: `group`/`peer` (unnamed & named), structural pseudo-classes,
//! direct-child (`*:*`), all-descendant (`**:*`), relational (`has-*`, `not-*`, `in-*`),
//! pseudo-elements (`before`, `after`, `placeholder`, `marker`, `selection`, `first-line`,
//! `first-letter`, `file`, `backdrop`), ARIA/data attribute variants, and direction/media queries.
//!
//! Stored strictly out-of-line behind [`super::DeclStorage`] (`Static` / `Owned`) so
//! `HotStyle` (`<= 128 B`), `IssStyle` (`<= 192 B`), `StyleFlags` (`12 B`), and `TwStyle` (`8 B`)
//! pay zero extra bytes on simple styles.

use super::{ContainerType, InlineStr, StyleOp, VariantKey};

/// Encodes a finite `f32` pixel threshold into canonical 1-byte-aligned little-endian bytes
/// (normalizing `-0.0` to `+0.0` so `SelectorAtom` stays `Eq + Hash` and `<= 36 B`).
#[inline]
pub const fn px_to_le_bytes(px: f32) -> [u8; 4] {
    let bits = px.to_bits();
    let norm = if bits == 0x8000_0000 { 0u32 } else { bits };
    norm.to_le_bytes()
}

/// Decodes a canonical 4-byte pixel threshold back into `f32`.
#[inline]
pub const fn px_from_le_bytes(bytes: [u8; 4]) -> f32 {
    f32::from_bits(u32::from_le_bytes(bytes))
}

/// W3C Selectors Level 4 `An+B` microsyntax value (`a * n + b`, `n >= 0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
        if pos == 0 || pos > (i64::MAX as usize) {
            return false;
        }
        let p = pos as i64;
        let a = self.a as i64;
        let b = self.b as i64;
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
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
    pub const INDETERMINATE: Self = Self(1 << 19);
    pub const DEFAULT: Self = Self(1 << 20);
    pub const IN_RANGE: Self = Self(1 << 21);
    pub const OUT_OF_RANGE: Self = Self(1 << 22);
    pub const AUTOFILL: Self = Self(1 << 23);
    pub const READ_ONLY: Self = Self(1 << 24);
    pub const INERT: Self = Self(1 << 25);
    pub const VISITED: Self = Self(1 << 26);
    pub const TARGET: Self = Self(1 << 27);
    pub const RTL: Self = Self(1 << 28);
    pub const LTR: Self = Self(1 << 29);
    pub const STARTING: Self = Self(1 << 30);
    pub const ENABLED: Self = Self(1 << 31);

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

/// Named pseudo-class state used by standalone form states, `group-*`, `peer-*`, structural,
/// `has-*`, `not-*`, and `in-*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
    Indeterminate = 23,
    Default = 24,
    InRange = 25,
    OutOfRange = 26,
    Autofill = 27,
    ReadOnly = 28,
    Inert = 29,
    Visited = 30,
    Target = 31,
    Enabled = 32,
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
            "indeterminate" => Some(Self::Indeterminate),
            "default" => Some(Self::Default),
            "in-range" => Some(Self::InRange),
            "out-of-range" => Some(Self::OutOfRange),
            "autofill" => Some(Self::Autofill),
            "read-only" => Some(Self::ReadOnly),
            "inert" => Some(Self::Inert),
            "visited" => Some(Self::Visited),
            "target" => Some(Self::Target),
            "enabled" => Some(Self::Enabled),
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
            Self::Indeterminate => NodeStateFlags::INDETERMINATE,
            Self::Default => NodeStateFlags::DEFAULT,
            Self::InRange => NodeStateFlags::IN_RANGE,
            Self::OutOfRange => NodeStateFlags::OUT_OF_RANGE,
            Self::Autofill => NodeStateFlags::AUTOFILL,
            Self::ReadOnly => NodeStateFlags::READ_ONLY,
            Self::Inert => NodeStateFlags::INERT,
            Self::Visited => NodeStateFlags::VISITED,
            Self::Target => NodeStateFlags::TARGET,
            Self::Enabled => NodeStateFlags::ENABLED,
        }
    }

    /// Standard Tailwind CSS v4 pseudo-class selector spelling.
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
            Self::Indeterminate => ":indeterminate",
            Self::Default => ":default",
            Self::InRange => ":in-range",
            Self::OutOfRange => ":out-of-range",
            Self::Autofill => ":autofill",
            Self::ReadOnly => ":read-only",
            Self::Inert => ":is([inert], [inert] *)",
            Self::Visited => ":visited",
            Self::Target => ":target",
            Self::Enabled => ":enabled",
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
            Self::Indeterminate => Some(".iss-indeterminate"),
            Self::Default => Some(".iss-default"),
            Self::InRange => Some(".iss-in-range"),
            Self::OutOfRange => Some(".iss-out-of-range"),
            Self::Autofill => Some(".iss-autofill"),
            Self::ReadOnly => Some(".iss-read-only"),
            Self::Inert => Some(".iss-inert"),
            Self::Visited => Some(".iss-visited"),
            Self::Target => Some(".iss-target"),
            Self::Enabled => Some(".iss-enabled"),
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

/// W3C CSS Pseudo-Elements Level 4 targets supported by Tailwind CSS v4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum PseudoElement {
    Before = 1,
    After = 2,
    Placeholder = 3,
    Marker = 4,
    Selection = 5,
    FirstLine = 6,
    FirstLetter = 7,
    File = 8,
    Backdrop = 9,
}

impl PseudoElement {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "before" => Some(Self::Before),
            "after" => Some(Self::After),
            "placeholder" => Some(Self::Placeholder),
            "marker" => Some(Self::Marker),
            "selection" => Some(Self::Selection),
            "first-line" => Some(Self::FirstLine),
            "first-letter" => Some(Self::FirstLetter),
            "file" => Some(Self::File),
            "backdrop" => Some(Self::Backdrop),
            _ => None,
        }
    }

    pub const fn to_css_pseudo(self) -> &'static str {
        match self {
            Self::Before => "::before",
            Self::After => "::after",
            Self::Placeholder => "::placeholder",
            Self::Marker => "::marker",
            Self::Selection => "::selection",
            Self::FirstLine => "::first-line",
            Self::FirstLetter => "::first-letter",
            Self::File => "::file-selector-button",
            Self::Backdrop => "::backdrop",
        }
    }
}

/// Tailwind CSS v4 directionality and media/feature query variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum MediaPref {
    Rtl = 1,
    Ltr = 2,
    MotionSafe = 3,
    MotionReduce = 4,
    ContrastMore = 5,
    ContrastLess = 6,
    ForcedColors = 7,
    Portrait = 8,
    Landscape = 9,
    Print = 10,
    Noscript = 11,
    Starting = 12,
    PointerFine = 13,
    PointerCoarse = 14,
    PointerNone = 15,
    AnyPointerFine = 16,
    AnyPointerCoarse = 17,
    AnyPointerNone = 18,
}

impl MediaPref {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "rtl" => Some(Self::Rtl),
            "ltr" => Some(Self::Ltr),
            "motion-safe" => Some(Self::MotionSafe),
            "motion-reduce" => Some(Self::MotionReduce),
            "contrast-more" => Some(Self::ContrastMore),
            "contrast-less" => Some(Self::ContrastLess),
            "forced-colors" => Some(Self::ForcedColors),
            "portrait" => Some(Self::Portrait),
            "landscape" => Some(Self::Landscape),
            "print" => Some(Self::Print),
            "noscript" => Some(Self::Noscript),
            "starting" => Some(Self::Starting),
            "pointer-fine" => Some(Self::PointerFine),
            "pointer-coarse" => Some(Self::PointerCoarse),
            "pointer-none" => Some(Self::PointerNone),
            "any-pointer-fine" => Some(Self::AnyPointerFine),
            "any-pointer-coarse" => Some(Self::AnyPointerCoarse),
            "any-pointer-none" => Some(Self::AnyPointerNone),
            _ => None,
        }
    }

    /// Returns the CSS `@media` / `@starting-style` at-rule header for media/feature variants,
    /// or `None` for selector-level directionality (`rtl`/`ltr`).
    pub const fn to_at_rule(self) -> Option<&'static str> {
        match self {
            Self::MotionSafe => Some("@media (prefers-reduced-motion: no-preference)"),
            Self::MotionReduce => Some("@media (prefers-reduced-motion: reduce)"),
            Self::ContrastMore => Some("@media (prefers-contrast: more)"),
            Self::ContrastLess => Some("@media (prefers-contrast: less)"),
            Self::ForcedColors => Some("@media (forced-colors: active)"),
            Self::Portrait => Some("@media (orientation: portrait)"),
            Self::Landscape => Some("@media (orientation: landscape)"),
            Self::Print => Some("@media print"),
            Self::Noscript => Some("@media (scripting: none)"),
            Self::Starting => Some("@starting-style"),
            Self::PointerFine => Some("@media (pointer: fine)"),
            Self::PointerCoarse => Some("@media (pointer: coarse)"),
            Self::PointerNone => Some("@media (pointer: none)"),
            Self::AnyPointerFine => Some("@media (any-pointer: fine)"),
            Self::AnyPointerCoarse => Some("@media (any-pointer: coarse)"),
            Self::AnyPointerNone => Some("@media (any-pointer: none)"),
            Self::Rtl | Self::Ltr => None,
        }
    }
}

/// Attribute namespace for `aria-*` and `data-*` selector predicates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum AttrKind {
    Aria = 1,
    Data = 2,
}

impl AttrKind {
    #[inline]
    pub const fn prefix(self) -> &'static str {
        match self {
            Self::Aria => "aria-",
            Self::Data => "data-",
        }
    }
}

/// Relational scope of an `aria-*` / `data-*` attribute predicate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum AttrTarget {
    SelfNode = 1,
    NotSelf = 2,
    HasDescendant = 3,
    InAncestor = 4,
    Group = 5,
    Peer = 6,
    NotHasDescendant = 7,
    NotGroup = 8,
    NotPeer = 9,
    NotInAncestor = 10,
}

impl AttrTarget {
    #[inline]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::SelfNode,
            2 => Self::NotSelf,
            3 => Self::HasDescendant,
            4 => Self::InAncestor,
            5 => Self::Group,
            6 => Self::Peer,
            7 => Self::NotHasDescendant,
            8 => Self::NotGroup,
            9 => Self::NotPeer,
            10 => Self::NotInAncestor,
            _ => Self::SelfNode,
        }
    }
}

const fn clamp_utf8_len(bytes: &[u8], max_len: usize) -> usize {
    let mut len = if bytes.len() > max_len {
        max_len
    } else {
        bytes.len()
    };
    while len > 0 && len < bytes.len() && (bytes[len] & 0xC0) == 0x80 {
        len -= 1;
    }
    len
}

/// Runtime ARIA or `data-*` attribute attached to a widget node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeAttr {
    pub kind: AttrKind,
    pub key: InlineStr<24>,
    pub value: InlineStr<24>,
    pub has_value: bool,
}

impl NodeAttr {
    /// Creates an `aria-<key>="<value>"` attribute (strips any leading `aria-` prefix).
    pub fn aria(key: &str, value: &str) -> Self {
        let k = key.strip_prefix("aria-").unwrap_or(key);
        Self {
            kind: AttrKind::Aria,
            key: InlineStr::from_str(k),
            value: InlineStr::from_str(value),
            has_value: true,
        }
    }

    /// Creates a `data-<key>="<value>"` attribute (strips any leading `data-` prefix).
    pub fn data(key: &str, value: &str) -> Self {
        let k = key.strip_prefix("data-").unwrap_or(key);
        Self {
            kind: AttrKind::Data,
            key: InlineStr::from_str(k),
            value: InlineStr::from_str(value),
            has_value: true,
        }
    }

    /// Creates a boolean presence `data-<key>` attribute.
    pub fn data_flag(key: &str) -> Self {
        let k = key.strip_prefix("data-").unwrap_or(key);
        Self {
            kind: AttrKind::Data,
            key: InlineStr::from_str(k),
            value: InlineStr::EMPTY,
            has_value: false,
        }
    }

    /// Evaluates whether this attribute satisfies canonical predicate `expr` (e.g. `"expanded=true"`,
    /// `"sort=ascending"`, `"state=open"`, or boolean presence `"active"`).
    #[inline]
    pub fn matches(&self, kind: AttrKind, expr: &str) -> bool {
        if self.kind != kind {
            return false;
        }
        let eb = expr.as_bytes();
        let kb = self.key.as_str().as_bytes();
        let mut eq_idx = None;
        let mut i = 0usize;
        while i < eb.len() {
            if eb[i] == b'=' {
                eq_idx = Some(i);
                break;
            }
            i += 1;
        }
        if let Some(eq) = eq_idx {
            self.has_value && kb == &eb[..eq] && self.value.as_str().as_bytes() == &eb[eq + 1..]
        } else {
            kb == eb
        }
    }

    /// Formats HTML attribute text (e.g. `aria-expanded="true"`, `data-state="open"`, `data-active`).
    pub fn to_html_attr(&self) -> String {
        let pfx = self.kind.prefix();
        if self.has_value {
            let escaped = self.value.as_str().replace('"', "&quot;");
            format!(r#"{pfx}{}="{escaped}""#, self.key.as_str())
        } else {
            format!("{pfx}{}", self.key.as_str())
        }
    }
}

/// One atomic extended selector predicate (`Copy`, `const`-constructible for `.rodata`, `<= 36 B`).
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
    /// Standalone form/interactive state (`checked:`, `focus-within:`, `invalid:`, `read-only:`, etc.)
    /// or post-combinator self-state predicate (`*:hover:*`, `**:focus:*`).
    SelfState(SimpleState),
    /// `not-<state>` (`not-hover`, `not-first`, `not-last`, `not-checked`, etc.).
    NotState(SimpleState),
    /// `not-group-<state>` / `not-group-<state>/<name>`.
    NotGroup {
        state: SimpleState,
        name: InlineStr<24>,
    },
    /// `not-peer-<state>` / `not-peer-<state>/<name>`.
    NotPeer {
        state: SimpleState,
        name: InlineStr<24>,
    },
    /// `not-in-<state>`.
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
    /// Pseudo-element (`before:`, `after:`, `placeholder:`, `marker:`, `selection:`,
    /// `first-line:`, `first-letter:`, `file:`, `backdrop:`).
    Pseudo(PseudoElement),
    /// Unnamed ARIA/data predicate (`aria-*`, `aria-[...]`, `data-[...]`, `group-aria-*`,
    /// `peer-aria-*`, `not-aria-*`, `has-aria-*`, `group-data-*`, `peer-data-*`, `in-data-*`,
    /// `has-data-*`, `not-data-*`).
    Attr {
        kind: AttrKind,
        target: AttrTarget,
        expr: InlineStr<28>,
    },
    /// Named group/peer ARIA/data predicate (`group-data-[orientation=horizontal]/tabs`,
    /// `peer-data-[state=indeterminate]/row`, `peer-aria-expanded/nav`).
    ///
    /// Packs `kind`, `target`, `expr` (up to 28 B), and `name` (up to 24 B) contiguously into
    /// a 33-byte shared buffer (`expr.len() + name.len() <= 33`) so `size_of::<SelectorAtom>()`
    /// remains `<= 36 B`.
    NamedAttr {
        meta: [u8; 2],
        buf: [u8; 33],
    },
    /// Directionality (`rtl:`, `ltr:`) or media/feature preference (`motion-safe:`, `motion-reduce:`,
    /// `contrast-more:`, `contrast-less:`, `forced-colors:`, `portrait:`, `landscape:`, `print:`,
    /// `noscript:`, `starting:`).
    Media(MediaPref),
    /// Arbitrary or explicit viewport min-width breakpoint (`min-[320px]:*`, `min-[40rem]:*`: `width >= px`).
    ViewportMin([u8; 4]),
    /// Max-width viewport breakpoint (`max-sm:`..`max-2xl:`, `max-[600px]:*`: strictly `width < px`).
    ViewportMax([u8; 4]),
    /// Container min-width query (`@3xs:`..`@7xl:`, `@min-[200px]:*`, named `@md/sidebar:*`: `width >= px`).
    ContainerMin {
        px_le: [u8; 4],
        name: InlineStr<24>,
    },
    /// Container max-width query (`@max-3xs:`..`@max-7xl:`, `@max-[400px]:*`, named `@max-md/sidebar:*`: strictly `width < px`).
    ContainerMax {
        px_le: [u8; 4],
        name: InlineStr<24>,
    },
    /// Arbitrary Tailwind CSS v4 selector variant (`[&>p]:`, `[&_svg]:`, `[&::-webkit-search-cancel-button]:`).
    Arbitrary(InlineStr<32>),
}

impl SelectorAtom {
    /// Maximum combined UTF-8 byte length of `expr` + `name` in [`SelectorAtom::NamedAttr`].
    pub const NAMED_ATTR_BUF_CAP: usize = 33;
    /// Maximum UTF-8 byte length of `expr` in [`SelectorAtom::NamedAttr`] (matches unnamed `Attr`).
    pub const NAMED_ATTR_MAX_EXPR: usize = 28;
    /// Maximum UTF-8 byte length of `name` in [`SelectorAtom::NamedAttr`].
    pub const NAMED_ATTR_MAX_NAME: usize = 24;

    /// Constructs a compact [`SelectorAtom::NamedAttr`] in `const` context.
    pub const fn named_attr(
        kind: AttrKind,
        target: AttrTarget,
        expr: &str,
        name: &str,
    ) -> Self {
        let expr_bytes = expr.as_bytes();
        let name_bytes = name.as_bytes();
        let expr_cap = if Self::NAMED_ATTR_MAX_EXPR < Self::NAMED_ATTR_BUF_CAP {
            Self::NAMED_ATTR_MAX_EXPR
        } else {
            Self::NAMED_ATTR_BUF_CAP
        };
        let expr_len = clamp_utf8_len(expr_bytes, expr_cap);
        let rem = Self::NAMED_ATTR_BUF_CAP - expr_len;
        let name_cap = if Self::NAMED_ATTR_MAX_NAME < rem {
            Self::NAMED_ATTR_MAX_NAME
        } else {
            rem
        };
        let name_len = clamp_utf8_len(name_bytes, name_cap);

        let mut buf = [0u8; 33];
        let mut i = 0;
        while i < expr_len {
            buf[i] = expr_bytes[i];
            i += 1;
        }
        let mut j = 0;
        while j < name_len {
            buf[expr_len + j] = name_bytes[j];
            j += 1;
        }

        let kind_bit: u16 = match kind {
            AttrKind::Aria => 0,
            AttrKind::Data => 1,
        };
        let target_bits: u16 = (target as u8 as u16) & 0x0f;
        let bits: u16 = kind_bit
            | (target_bits << 1)
            | ((expr_len as u16 & 0x3f) << 5)
            | ((name_len as u16 & 0x1f) << 11);

        Self::NamedAttr {
            meta: bits.to_le_bytes(),
            buf,
        }
    }

    /// Unpacks `(kind, target, expr, name)` from a [`SelectorAtom::NamedAttr`] payload.
    #[inline]
    pub fn named_attr_parts(meta: [u8; 2], buf: &[u8; 33]) -> (AttrKind, AttrTarget, &str, &str) {
        let bits = u16::from_le_bytes(meta);
        let kind = if (bits & 1) == 0 {
            AttrKind::Aria
        } else {
            AttrKind::Data
        };
        let target = AttrTarget::from_u8(((bits >> 1) & 0x0f) as u8);
        let expr_len = (((bits >> 5) & 0x3f) as usize).min(Self::NAMED_ATTR_BUF_CAP);
        let name_len = (((bits >> 11) & 0x1f) as usize).min(Self::NAMED_ATTR_BUF_CAP - expr_len);
        let expr = core::str::from_utf8(&buf[..expr_len]).unwrap_or("");
        let name = core::str::from_utf8(&buf[expr_len..expr_len + name_len]).unwrap_or("");
        (kind, target, expr, name)
    }
}

/// Up to 4 stacked extended selector atoms on a single utility token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SelectorChain {
    pub atoms: [Option<SelectorAtom>; 4],
    pub len: u8,
    /// Cached pseudo-element atom (packed into the 1-byte trailing alignment gap: zero extra bytes).
    pub pseudo: Option<PseudoElement>,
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
        pseudo: None,
    };

    #[inline]
    pub const fn single(atom: SelectorAtom) -> Self {
        let pseudo = match atom {
            SelectorAtom::Pseudo(p) => Some(p),
            _ => None,
        };
        Self {
            atoms: [Some(atom), None, None, None],
            len: 1,
            pseudo,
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
        if let SelectorAtom::Pseudo(p) = atom {
            self.pseudo = Some(p);
        }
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

    #[inline]
    pub const fn contains_pseudo(&self) -> bool {
        self.pseudo.is_some()
    }

    #[inline]
    pub const fn pseudo_element(&self) -> Option<PseudoElement> {
        self.pseudo
    }

    #[inline]
    pub fn contains_media_pref(&self) -> bool {
        self.iter().any(|a| matches!(a, SelectorAtom::Media(_)))
    }

    #[inline]
    pub fn contains_viewport_query(&self) -> bool {
        self.iter()
            .any(|a| matches!(a, SelectorAtom::ViewportMin(_) | SelectorAtom::ViewportMax(_)))
    }

    #[inline]
    pub fn contains_container_query(&self) -> bool {
        self.iter().any(|a| {
            matches!(
                a,
                SelectorAtom::ContainerMin { .. } | SelectorAtom::ContainerMax { .. }
            )
        })
    }

    /// Returns `true` when every atom in this chain is a viewport min/max width query.
    #[inline]
    pub fn is_pure_viewport_chain(&self) -> bool {
        !self.is_empty()
            && self
                .iter()
                .all(|a| matches!(a, SelectorAtom::ViewportMin(_) | SelectorAtom::ViewportMax(_)))
    }

    /// Returns whether all `ViewportMin` / `ViewportMax` atoms in this chain match `viewport_width`.
    #[inline]
    pub fn matches_viewport_width(&self, viewport_width: f32) -> bool {
        self.iter().all(|a| match a {
            SelectorAtom::ViewportMin(le) => viewport_width >= px_from_le_bytes(le),
            SelectorAtom::ViewportMax(le) => viewport_width < px_from_le_bytes(le),
            _ => true,
        })
    }

    /// Returns `true` when this chain carries a post-combinator `SelfState(SimpleState::Dark)` atom
    /// (e.g. `*:dark:bg-slate-900` or `**:dark:text-zinc-200`).
    #[inline]
    pub fn contains_self_dark(&self) -> bool {
        self.iter()
            .any(|a| matches!(a, SelectorAtom::SelfState(SimpleState::Dark)))
    }

    /// Returns a copy of this chain with all `SelfState(SimpleState::Dark)` atoms removed.
    pub fn without_self_dark(&self) -> Self {
        let mut out = Self::EMPTY;
        for atom in self.iter() {
            if matches!(atom, SelectorAtom::SelfState(SimpleState::Dark)) {
                continue;
            }
            if let Some(next) = out.push(atom) {
                out = next;
            }
        }
        out
    }

    /// Returns a copy of this chain with all `ViewportMin` / `ViewportMax` atoms removed.
    pub fn without_viewport_queries(&self) -> Self {
        let mut out = Self::EMPTY;
        for atom in self.iter() {
            if matches!(
                atom,
                SelectorAtom::ViewportMin(_) | SelectorAtom::ViewportMax(_)
            ) {
                continue;
            }
            if let Some(next) = out.push(atom) {
                out = next;
            }
        }
        out
    }

    /// Returns `true` when every atom in this chain is a viewport/direction media preference
    /// (excluding `starting:`, which is a node lifecycle state).
    #[inline]
    pub fn is_pure_media_chain(&self) -> bool {
        !self.is_empty()
            && self
                .iter()
                .all(|a| matches!(a, SelectorAtom::Media(p) if p != MediaPref::Starting))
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

    /// Splits a chain at the first `DirectChild` (`direct_only = true`) or `AllDescendants`
    /// (`direct_only = false`) combinator into `(parent_chain, child_chain)`.
    ///
    /// Atoms appearing *before* the combinator (`first:*:`, `group-hover:*:`, `data-[open]:*:`)
    /// belong to the parent/ancestor; atoms appearing *after* (`*:hover:`, `*:first:`,
    /// `*:data-[active]:`) belong to the target child/descendant.
    pub fn split_at_child_combinator(&self, direct_only: bool) -> Option<(Self, Self)> {
        let mut parent = Self::EMPTY;
        let mut child = Self::EMPTY;
        let mut found = false;
        for atom in self.iter() {
            let is_target = if direct_only {
                matches!(atom, SelectorAtom::DirectChild)
            } else {
                matches!(atom, SelectorAtom::AllDescendants)
            };
            if is_target && !found {
                found = true;
                continue;
            }
            if !found {
                parent = parent.push(atom)?;
            } else {
                child = child.push(atom)?;
            }
        }
        found.then_some((parent, child))
    }
}

/// Group, peer, and container-query marker classes (`group`, `group/<name>`, `peer`, `peer/<name>`,
/// `@container`, `@container/<name>`, `@container-normal`) attached to an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct SelectorMarkers {
    pub is_group: bool,
    pub is_peer: bool,
    pub group_names: [InlineStr<24>; 2],
    pub group_name_len: u8,
    pub peer_names: [InlineStr<24>; 2],
    pub peer_name_len: u8,
    pub container_type: ContainerType,
    pub container_name: InlineStr<24>,
}

impl SelectorMarkers {
    pub const EMPTY: Self = Self {
        is_group: false,
        is_peer: false,
        group_names: [InlineStr::EMPTY; 2],
        group_name_len: 0,
        peer_names: [InlineStr::EMPTY; 2],
        peer_name_len: 0,
        container_type: ContainerType::None,
        container_name: InlineStr::EMPTY,
    };

    #[inline]
    pub const fn is_empty(&self) -> bool {
        !self.is_group
            && !self.is_peer
            && self.group_name_len == 0
            && self.peer_name_len == 0
            && matches!(self.container_type, ContainerType::None)
            && self.container_name.len == 0
    }

    #[inline]
    pub fn set_container(&mut self, ct: ContainerType) {
        self.container_type = ct;
    }

    #[inline]
    pub fn set_container_named(&mut self, name: &str) {
        self.container_type = ContainerType::InlineSize;
        self.container_name = InlineStr::<24>::from_str(name);
    }

    #[inline]
    pub const fn is_query_container(&self) -> bool {
        matches!(self.container_type, ContainerType::InlineSize)
    }

    #[inline]
    pub fn container_name_opt(&self) -> Option<&str> {
        if self.container_name.is_empty() {
            None
        } else {
            Some(self.container_name.as_str())
        }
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
        if !matches!(other.container_type, ContainerType::None) {
            self.container_type = other.container_type;
            self.container_name = other.container_name;
        } else if !other.container_name.is_empty() {
            self.container_name = other.container_name;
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

/// Lossless inherited declaration (`*:*` direct-child or `**:*` all-descendant) preserving
/// its stripped [`VariantKey`], remaining [`SelectorChain`], canonical [`CascadeKey`],
/// concrete [`StyleOp`], optional live [`ThemeVarPayload`], and monotonic `ancestor_depth`
/// (inner `**:*` ancestors carry strictly greater `ancestor_depth` than outer ancestors).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InheritedDecl {
    pub key: VariantKey,
    pub chain: SelectorChain,
    pub cascade: super::CascadeKey,
    pub op: StyleOp,
    pub theme_var: Option<super::ThemeVarPayload>,
    pub ancestor_depth: u16,
}
