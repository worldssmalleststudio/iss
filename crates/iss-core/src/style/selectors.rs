//! Tailwind CSS v4 selector primitives: `AnPlusB`, `NodeStateFlags`, `SimpleState`,
//! `PseudoElement`, `MediaPref`, `AttrKind`, `AttrTarget`, and `NodeAttr`.

use super::VariantKey;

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


/// Runtime ARIA or `data-*` attribute attached to a widget node.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NodeAttr {
    pub kind: AttrKind,
    pub key: String,
    pub value: String,
    pub has_value: bool,
}

impl NodeAttr {
    /// Creates an `aria-<key>="<value>"` attribute (strips any leading `aria-` prefix).
    pub fn aria(key: &str, value: &str) -> Self {
        let k = key.strip_prefix("aria-").unwrap_or(key);
        Self {
            kind: AttrKind::Aria,
            key: k.to_owned(),
            value: value.to_owned(),
            has_value: true,
        }
    }

    /// Creates a `data-<key>="<value>"` attribute (strips any leading `data-` prefix).
    pub fn data(key: &str, value: &str) -> Self {
        let k = key.strip_prefix("data-").unwrap_or(key);
        Self {
            kind: AttrKind::Data,
            key: k.to_owned(),
            value: value.to_owned(),
            has_value: true,
        }
    }

    /// Creates a boolean presence `data-<key>` attribute.
    pub fn data_flag(key: &str) -> Self {
        let k = key.strip_prefix("data-").unwrap_or(key);
        Self {
            kind: AttrKind::Data,
            key: k.to_owned(),
            value: String::new(),
            has_value: false,
        }
    }

    /// Evaluates whether this attribute satisfies canonical predicate `expr` (e.g. `"expanded=true"`,
    /// `"sort=ascending"`, `"state=open"`, or boolean presence `"active"`).
    #[inline]
    pub fn matches(&self, kind: AttrKind, expr: &str) -> bool {
        if let Some((k, v)) = expr.split_once('=') {
            self.matches_kv(kind, k, Some(v))
        } else {
            self.matches_kv(kind, expr, None)
        }
    }

    /// Zero-allocation attribute matcher comparing `kind`, `key`, and optional `value` directly.
    #[inline]
    pub fn matches_kv(&self, kind: AttrKind, key: &str, value: Option<&str>) -> bool {
        if self.kind != kind || self.key != key {
            return false;
        }
        match value {
            Some(v) => self.has_value && self.value == v,
            None => true,
        }
    }

    /// Formats HTML attribute text (e.g. `aria-expanded="true"`, `data-state="open"`, `data-active`).
    pub fn to_html_attr(&self) -> String {
        let pfx = self.kind.prefix();
        if self.has_value {
            let escaped = self.value.replace('"', "&quot;");
            format!(r#"{pfx}{}="{escaped}""#, self.key)
        } else {
            format!("{pfx}{}", self.key)
        }
    }
}
