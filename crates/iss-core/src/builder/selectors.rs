//! Typed Rust builder methods for `group`/`peer` markers and extended selector variants
//! (`group-*`, `peer-*`, structural, `*:*`, `**:*`, `has-*`, `not-*`, `in-*`).

use std::sync::Arc;

use super::VariantBuilder;
use crate::schema::PropValue;
use crate::storage::OwnedStorage;
use crate::style::{
    AnPlusB, AttrKind, AttrTarget, Breakpoint, ContainerBreakpoint, ContainerType, DirMask,
    IntraTier, IssStyle, MediaFlags, MediaPref, OwnedStyleSpec, Predicate, PseudoElement,
    SelectorAtom, SelectorMarkers, SimpleState, StyleSpec,
};
use crate::values::ContainerNameSpec;

fn parse_attr_kv(raw: &str) -> (Arc<str>, Option<Arc<str>>) {
    let trimmed = raw.trim();
    if let Some((k, v)) = trimmed.split_once('=') {
        let k = k.trim();
        let v = v.trim();
        let unq = v
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| v.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
            .unwrap_or(v);
        (Arc::from(k), Some(Arc::from(unq)))
    } else {
        (Arc::from(trimmed), None)
    }
}

fn attr_atom(
    kind: AttrKind,
    target: AttrTarget,
    expr: &str,
    scope_name: Option<&str>,
) -> SelectorAtom<OwnedStorage> {
    let (key, value) = parse_attr_kv(expr);
    SelectorAtom::Attr {
        kind,
        target,
        key,
        value,
        scope_name: scope_name.filter(|s| !s.is_empty()).map(Arc::from),
    }
}

fn opt_arc(name: &str) -> Option<Arc<str>> {
    if name.is_empty() {
        None
    } else {
        Some(Arc::from(name))
    }
}

macro_rules! impl_selector_variant_methods {
    ($target:ident) => {
        impl $target {
            // --- Group variants (unnamed) ---
            #[inline] pub fn group_state(self, state: SimpleState, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Group { state, name: None }, f)
            }
            #[inline] pub fn group_hover(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state(SimpleState::Hover, f) }
            #[inline] pub fn group_focus(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state(SimpleState::Focus, f) }
            #[inline] pub fn group_focus_within(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state(SimpleState::FocusWithin, f) }
            #[inline] pub fn group_focus_visible(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state(SimpleState::FocusVisible, f) }
            #[inline] pub fn group_active(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state(SimpleState::Active, f) }
            #[inline] pub fn group_disabled(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state(SimpleState::Disabled, f) }
            #[inline] pub fn group_checked(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state(SimpleState::Checked, f) }
            #[inline] pub fn group_open(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state(SimpleState::Open, f) }
            #[inline] pub fn group_first(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state(SimpleState::First, f) }
            #[inline] pub fn group_last(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state(SimpleState::Last, f) }
            #[inline] pub fn group_odd(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state(SimpleState::Odd, f) }
            #[inline] pub fn group_even(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state(SimpleState::Even, f) }
            #[inline] pub fn group_has(self, state: SimpleState, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::GroupHas { state, name: None }, f)
            }
            #[inline] pub fn group_has_arbitrary(self, raw: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::GroupHasArbitrary { raw: Arc::from(raw), name: None }, f)
            }
            #[inline] pub fn group_not(self, state: SimpleState, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::GroupNot { state, name: None }, f)
            }

            // --- Group variants (named: `group-<state>/<name>:*`) ---
            #[inline] pub fn group_state_named(self, state: SimpleState, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Group { state, name: opt_arc(name) }, f)
            }
            #[inline] pub fn group_hover_named(self, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state_named(SimpleState::Hover, name, f) }
            #[inline] pub fn group_focus_named(self, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state_named(SimpleState::Focus, name, f) }
            #[inline] pub fn group_focus_within_named(self, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state_named(SimpleState::FocusWithin, name, f) }
            #[inline] pub fn group_focus_visible_named(self, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state_named(SimpleState::FocusVisible, name, f) }
            #[inline] pub fn group_active_named(self, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state_named(SimpleState::Active, name, f) }
            #[inline] pub fn group_disabled_named(self, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state_named(SimpleState::Disabled, name, f) }
            #[inline] pub fn group_checked_named(self, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state_named(SimpleState::Checked, name, f) }
            #[inline] pub fn group_open_named(self, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.group_state_named(SimpleState::Open, name, f) }
            #[inline] pub fn group_has_named(self, state: SimpleState, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::GroupHas { state, name: opt_arc(name) }, f)
            }

            // --- Peer variants (unnamed & named) ---
            #[inline] pub fn peer_state(self, state: SimpleState, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Peer { state, name: None }, f)
            }
            #[inline] pub fn peer_hover(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.peer_state(SimpleState::Hover, f) }
            #[inline] pub fn peer_focus(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.peer_state(SimpleState::Focus, f) }
            #[inline] pub fn peer_focus_within(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.peer_state(SimpleState::FocusWithin, f) }
            #[inline] pub fn peer_active(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.peer_state(SimpleState::Active, f) }
            #[inline] pub fn peer_disabled(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.peer_state(SimpleState::Disabled, f) }
            #[inline] pub fn peer_checked(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.peer_state(SimpleState::Checked, f) }
            #[inline] pub fn peer_invalid(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.peer_state(SimpleState::Invalid, f) }
            #[inline] pub fn peer_valid(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.peer_state(SimpleState::Valid, f) }
            #[inline] pub fn peer_required(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.peer_state(SimpleState::Required, f) }
            #[inline] pub fn peer_placeholder_shown(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.peer_state(SimpleState::PlaceholderShown, f) }
            #[inline] pub fn peer_open(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.peer_state(SimpleState::Open, f) }

            #[inline] pub fn peer_state_named(self, state: SimpleState, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Peer { state, name: opt_arc(name) }, f)
            }
            #[inline] pub fn peer_hover_named(self, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.peer_state_named(SimpleState::Hover, name, f) }
            #[inline] pub fn peer_focus_named(self, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.peer_state_named(SimpleState::Focus, name, f) }
            #[inline] pub fn peer_active_named(self, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.peer_state_named(SimpleState::Active, name, f) }
            #[inline] pub fn peer_disabled_named(self, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.peer_state_named(SimpleState::Disabled, name, f) }
            #[inline] pub fn peer_checked_named(self, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.peer_state_named(SimpleState::Checked, name, f) }
            #[inline] pub fn peer_invalid_named(self, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.peer_state_named(SimpleState::Invalid, name, f) }

            // --- Structural pseudo-classes ---
            #[inline] pub fn first(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.selector(SelectorAtom::Structural(SimpleState::First), f) }
            #[inline] pub fn last(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.selector(SelectorAtom::Structural(SimpleState::Last), f) }
            #[inline] pub fn only(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.selector(SelectorAtom::Structural(SimpleState::Only), f) }
            #[inline] pub fn odd(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.selector(SelectorAtom::Structural(SimpleState::Odd), f) }
            #[inline] pub fn even(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.selector(SelectorAtom::Structural(SimpleState::Even), f) }
            #[inline] pub fn first_of_type(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.selector(SelectorAtom::Structural(SimpleState::FirstOfType), f) }
            #[inline] pub fn last_of_type(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.selector(SelectorAtom::Structural(SimpleState::LastOfType), f) }
            #[inline] pub fn only_of_type(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.selector(SelectorAtom::Structural(SimpleState::OnlyOfType), f) }
            #[inline] pub fn empty(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.selector(SelectorAtom::Structural(SimpleState::Empty), f) }

            #[inline] pub fn nth(self, n: i16, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::NthChild(AnPlusB::exact(n)), f)
            }
            /// Fallible `nth-child(An+B)` builder returning `Err` on invalid CSS `An+B` syntax.
            #[inline] pub fn try_nth_expr(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Result<Self, crate::ParseError> {
                let Some(ab) = AnPlusB::parse(expr) else {
                    return Err(crate::ParseError::invalid(
                        expr,
                        "invalid CSS An+B expression (expected e.g. '2n+1', '3n', 'odd', 'even', or positive integer)",
                    ));
                };
                Ok(self.selector(SelectorAtom::NthChild(ab), f))
            }
            /// Non-panicking `nth-child(An+B)` builder (returns `self` unchanged if `expr` is invalid;
            /// use [`Self::try_nth_expr`] to receive a `Result`).
            #[inline] pub fn nth_expr(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                match AnPlusB::parse(expr) {
                    Some(ab) => self.selector(SelectorAtom::NthChild(ab), f),
                    None => self,
                }
            }
            #[inline] pub fn nth_last(self, n: i16, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::NthLastChild(AnPlusB::exact(n)), f)
            }
            /// Fallible `nth-last-child(An+B)` builder returning `Err` on invalid CSS `An+B` syntax.
            #[inline] pub fn try_nth_last_expr(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Result<Self, crate::ParseError> {
                let Some(ab) = AnPlusB::parse(expr) else {
                    return Err(crate::ParseError::invalid(
                        expr,
                        "invalid CSS An+B expression (expected e.g. '2n+1', '3n', 'odd', 'even', or positive integer)",
                    ));
                };
                Ok(self.selector(SelectorAtom::NthLastChild(ab), f))
            }
            /// Non-panicking `nth-last-child(An+B)` builder (returns `self` unchanged if `expr` is invalid;
            /// use [`Self::try_nth_last_expr`] to receive a `Result`).
            #[inline] pub fn nth_last_expr(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                match AnPlusB::parse(expr) {
                    Some(ab) => self.selector(SelectorAtom::NthLastChild(ab), f),
                    None => self,
                }
            }
            #[inline] pub fn nth_of_type(self, n: i16, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::NthOfType(AnPlusB::exact(n)), f)
            }
            #[inline] pub fn nth_last_of_type(self, n: i16, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::NthLastOfType(AnPlusB::exact(n)), f)
            }

            // --- Direct-child `*:*` & all-descendant `**:*` ---
            #[inline] pub fn children(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::DirectChild, f)
            }
            #[inline] pub fn descendants(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::AllDescendants, f)
            }

            // --- Negation `not-*` ---
            #[inline] pub fn not_state(self, state: SimpleState, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::NotState(state), f)
            }
            #[inline] pub fn not_hover(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.not_state(SimpleState::Hover, f) }
            #[inline] pub fn not_focus(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.not_state(SimpleState::Focus, f) }
            #[inline] pub fn not_disabled(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.not_state(SimpleState::Disabled, f) }
            #[inline] pub fn not_checked(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.not_state(SimpleState::Checked, f) }
            #[inline] pub fn not_first(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.not_state(SimpleState::First, f) }
            #[inline] pub fn not_last(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.not_state(SimpleState::Last, f) }
            #[inline] pub fn not_only(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.not_state(SimpleState::Only, f) }
            #[inline] pub fn not_odd(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.not_state(SimpleState::Odd, f) }
            #[inline] pub fn not_even(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.not_state(SimpleState::Even, f) }
            #[inline] pub fn not_empty(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.not_state(SimpleState::Empty, f) }
            #[inline] pub fn not_arbitrary(self, raw: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::NotArbitrary(Arc::from(raw)), f)
            }

            // --- Relational `has-*` ---
            #[inline] pub fn has_state(self, state: SimpleState, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::HasState(state), f)
            }
            #[inline] pub fn has_checked(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.has_state(SimpleState::Checked, f) }
            #[inline] pub fn has_focus(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.has_state(SimpleState::Focus, f) }
            #[inline] pub fn has_hover(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.has_state(SimpleState::Hover, f) }
            #[inline] pub fn has_disabled(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.has_state(SimpleState::Disabled, f) }
            #[inline] pub fn has_invalid(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.has_state(SimpleState::Invalid, f) }
            #[inline] pub fn has_arbitrary(self, raw: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::HasArbitrary(Arc::from(raw)), f)
            }

            // --- Implicit ancestor `in-*` & negated relational ---
            #[inline] pub fn not_group_state(self, state: SimpleState, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::NotGroup { state, name: None }, f)
            }
            #[inline] pub fn not_group_hover(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.not_group_state(SimpleState::Hover, f)
            }
            #[inline] pub fn not_group_hover_named(self, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::NotGroup { state: SimpleState::Hover, name: opt_arc(name) }, f)
            }
            #[inline] pub fn not_peer_state(self, state: SimpleState, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::NotPeer { state, name: None }, f)
            }
            #[inline] pub fn not_peer_checked(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.not_peer_state(SimpleState::Checked, f)
            }
            #[inline] pub fn not_in_state(self, state: SimpleState, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::NotIn(state), f)
            }
            #[inline] pub fn not_nth_of_type(self, n: i16, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::NotNthOfType(AnPlusB::exact(n)), f)
            }
            #[inline] pub fn not_nth_last_of_type(self, n: i16, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::NotNthLastOfType(AnPlusB::exact(n)), f)
            }
            #[inline] pub fn self_state(self, state: SimpleState, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::SelfState(state), f)
            }
            #[inline] pub fn in_state(self, state: SimpleState, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::InState(state), f)
            }
            #[inline] pub fn in_hover(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.in_state(SimpleState::Hover, f) }
            #[inline] pub fn in_focus(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.in_state(SimpleState::Focus, f) }
            #[inline] pub fn in_checked(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.in_state(SimpleState::Checked, f) }
            #[inline] pub fn in_disabled(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.in_state(SimpleState::Disabled, f) }
            #[inline] pub fn in_dark(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.in_state(SimpleState::Dark, f) }
            #[inline] pub fn in_arbitrary(self, raw: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::InArbitrary(Arc::from(raw)), f)
            }

            // --- Pseudo-elements ---
            #[inline] pub fn pseudo(self, p: PseudoElement, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Pseudo(p), f)
            }
            #[inline] pub fn before(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.pseudo(PseudoElement::Before, f) }
            #[inline] pub fn after(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.pseudo(PseudoElement::After, f) }
            #[inline] pub fn placeholder(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.pseudo(PseudoElement::Placeholder, f) }
            #[inline] pub fn marker(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.pseudo(PseudoElement::Marker, f) }
            #[inline] pub fn selection(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.pseudo(PseudoElement::Selection, f) }
            #[inline] pub fn first_line(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.pseudo(PseudoElement::FirstLine, f) }
            #[inline] pub fn first_letter(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.pseudo(PseudoElement::FirstLetter, f) }
            #[inline] pub fn file(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.pseudo(PseudoElement::File, f) }
            #[inline] pub fn backdrop(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.pseudo(PseudoElement::Backdrop, f) }

            // --- Standalone form & interactive states ---
            #[inline] pub fn focus_within(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.self_state(SimpleState::FocusWithin, f) }
            #[inline] pub fn checked(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.self_state(SimpleState::Checked, f) }
            #[inline] pub fn indeterminate(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.self_state(SimpleState::Indeterminate, f) }
            #[inline] pub fn default_state(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.self_state(SimpleState::Default, f) }
            #[inline] pub fn required(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.self_state(SimpleState::Required, f) }
            #[inline] pub fn valid(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.self_state(SimpleState::Valid, f) }
            #[inline] pub fn invalid(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.self_state(SimpleState::Invalid, f) }
            #[inline] pub fn in_range(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.self_state(SimpleState::InRange, f) }
            #[inline] pub fn out_of_range(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.self_state(SimpleState::OutOfRange, f) }
            #[inline] pub fn placeholder_shown(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.self_state(SimpleState::PlaceholderShown, f) }
            #[inline] pub fn autofill(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.self_state(SimpleState::Autofill, f) }
            #[inline] pub fn read_only(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.self_state(SimpleState::ReadOnly, f) }
            #[inline] pub fn open(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.self_state(SimpleState::Open, f) }
            #[inline] pub fn inert(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.self_state(SimpleState::Inert, f) }
            #[inline] pub fn visited(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.self_state(SimpleState::Visited, f) }
            #[inline] pub fn target(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.self_state(SimpleState::Target, f) }
            #[inline] pub fn enabled(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.self_state(SimpleState::Enabled, f) }

            // --- ARIA variants ---
            #[inline] pub fn aria(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Aria, AttrTarget::SelfNode, expr, None), f)
            }
            #[inline] pub fn aria_busy(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.aria("busy=true", f) }
            #[inline] pub fn aria_checked(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.aria("checked=true", f) }
            #[inline] pub fn aria_disabled(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.aria("disabled=true", f) }
            #[inline] pub fn aria_expanded(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.aria("expanded=true", f) }
            #[inline] pub fn aria_hidden(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.aria("hidden=true", f) }
            #[inline] pub fn aria_invalid(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.aria("invalid=true", f) }
            #[inline] pub fn aria_pressed(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.aria("pressed=true", f) }
            #[inline] pub fn aria_readonly(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.aria("readonly=true", f) }
            #[inline] pub fn aria_required(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.aria("required=true", f) }
            #[inline] pub fn aria_selected(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.aria("selected=true", f) }
            #[inline] pub fn group_aria(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Aria, AttrTarget::Group, expr, None), f)
            }
            #[inline] pub fn group_aria_named(self, expr: &str, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Aria, AttrTarget::Group, expr, Some(name)), f)
            }
            #[inline] pub fn peer_aria(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Aria, AttrTarget::Peer, expr, None), f)
            }
            #[inline] pub fn peer_aria_named(self, expr: &str, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Aria, AttrTarget::Peer, expr, Some(name)), f)
            }
            #[inline] pub fn not_aria(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Aria, AttrTarget::NotSelf, expr, None), f)
            }
            #[inline] pub fn has_aria(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Aria, AttrTarget::HasDescendant, expr, None), f)
            }
            #[inline] pub fn in_aria(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Aria, AttrTarget::InAncestor, expr, None), f)
            }
            #[inline] pub fn not_in_aria(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Aria, AttrTarget::NotInAncestor, expr, None), f)
            }

            // --- Data attribute variants ---
            #[inline] pub fn data(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Data, AttrTarget::SelfNode, expr, None), f)
            }
            #[inline] pub fn group_data(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Data, AttrTarget::Group, expr, None), f)
            }
            #[inline] pub fn group_data_named(self, expr: &str, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Data, AttrTarget::Group, expr, Some(name)), f)
            }
            #[inline] pub fn peer_data(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Data, AttrTarget::Peer, expr, None), f)
            }
            #[inline] pub fn peer_data_named(self, expr: &str, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Data, AttrTarget::Peer, expr, Some(name)), f)
            }
            #[inline] pub fn in_data(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Data, AttrTarget::InAncestor, expr, None), f)
            }
            #[inline] pub fn not_in_data(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Data, AttrTarget::NotInAncestor, expr, None), f)
            }
            #[inline] pub fn has_data(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Data, AttrTarget::HasDescendant, expr, None), f)
            }
            #[inline] pub fn not_data(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(attr_atom(AttrKind::Data, AttrTarget::NotSelf, expr, None), f)
            }

            // --- Directionality & media preferences ---
            #[inline] pub fn media(self, m: MediaPref, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                match m {
                    MediaPref::Rtl => self.dir_variant(DirMask::Rtl, f),
                    MediaPref::Ltr => self.dir_variant(DirMask::Ltr, f),
                    MediaPref::MotionReduce => {
                        let mut p = Predicate::base();
                        p.media_flags |= MediaFlags::MOTION_REDUCE;
                        self.predicate(p, f)
                    }
                    MediaPref::MotionSafe => {
                        let mut p = Predicate::base();
                        p.media_flags |= MediaFlags::MOTION_SAFE;
                        self.predicate(p, f)
                    }
                    MediaPref::ContrastMore => {
                        let mut p = Predicate::base();
                        p.media_flags |= MediaFlags::CONTRAST_MORE;
                        self.predicate(p, f)
                    }
                    MediaPref::ContrastLess => {
                        let mut p = Predicate::base();
                        p.media_flags |= MediaFlags::CONTRAST_LESS;
                        self.predicate(p, f)
                    }
                    MediaPref::ForcedColors => {
                        let mut p = Predicate::base();
                        p.media_flags |= MediaFlags::FORCED_COLORS;
                        self.predicate(p, f)
                    }
                    other => self.selector(SelectorAtom::Media(other), f),
                }
            }
            #[inline] pub fn rtl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.media(MediaPref::Rtl, f) }
            #[inline] pub fn ltr(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.media(MediaPref::Ltr, f) }
            #[inline] pub fn motion_safe(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.media(MediaPref::MotionSafe, f) }
            #[inline] pub fn motion_reduce(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.media(MediaPref::MotionReduce, f) }
            #[inline] pub fn contrast_more(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.media(MediaPref::ContrastMore, f) }
            #[inline] pub fn contrast_less(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.media(MediaPref::ContrastLess, f) }
            #[inline] pub fn forced_colors(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.media(MediaPref::ForcedColors, f) }
            #[inline] pub fn portrait(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.media(MediaPref::Portrait, f) }
            #[inline] pub fn landscape(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.media(MediaPref::Landscape, f) }
            #[inline] pub fn print_media(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.media(MediaPref::Print, f) }
            #[inline] pub fn noscript(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.media(MediaPref::Noscript, f) }
            #[inline] pub fn starting(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.media(MediaPref::Starting, f) }

            // --- Max-width & arbitrary viewport breakpoints ---
            #[inline] pub fn max_sm(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.predicate(Predicate::base().with_vp_max_px(Breakpoint::SM_PX), f)
            }
            #[inline] pub fn max_md(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.predicate(Predicate::base().with_vp_max_px(Breakpoint::MD_PX), f)
            }
            #[inline] pub fn max_lg(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.predicate(Predicate::base().with_vp_max_px(Breakpoint::LG_PX), f)
            }
            #[inline] pub fn max_xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.predicate(Predicate::base().with_vp_max_px(Breakpoint::XL_PX), f)
            }
            #[inline] pub fn max_2xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.predicate(Predicate::base().with_vp_max_px(Breakpoint::XXL_PX), f)
            }
            #[inline] pub fn max_xxl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.max_2xl(f)
            }
            #[inline] pub fn min_w_bp(self, px: f32, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.predicate(Predicate::base().with_vp_min_px(px), f)
            }
            #[inline] pub fn max_w_bp(self, px: f32, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.predicate(Predicate::base().with_vp_max_px(px), f)
            }

            // --- Container queries ---
            #[inline] pub fn cq(self, bp: ContainerBreakpoint, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.predicate(Predicate::base().with_cq_min_px(bp.px()), f)
            }
            #[inline] pub fn cq_max(self, bp: ContainerBreakpoint, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.predicate(Predicate::base().with_cq_max_px(bp.px()), f)
            }
            #[inline] pub fn cq_min_px(self, px: f32, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.predicate(Predicate::base().with_cq_min_px(px), f)
            }
            #[inline] pub fn cq_max_px(self, px: f32, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.predicate(Predicate::base().with_cq_max_px(px), f)
            }
            #[inline] pub fn cq_named(self, bp: ContainerBreakpoint, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                let px_q = (bp.px().max(0.0) * 2.0).round() as u16;
                self.selector(SelectorAtom::ContainerMin { px_q, name: opt_arc(name) }, f)
            }
            #[inline] pub fn cq_max_named(self, bp: ContainerBreakpoint, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                let px_q = u16::MAX.saturating_sub((bp.px().max(0.0) * 2.0).round() as u16);
                self.selector(SelectorAtom::ContainerMax { px_q, name: opt_arc(name) }, f)
            }
            #[inline] pub fn cq_min_px_named(self, px: f32, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                let px_q = (px.max(0.0) * 2.0).round() as u16;
                self.selector(SelectorAtom::ContainerMin { px_q, name: opt_arc(name) }, f)
            }
            #[inline] pub fn cq_max_px_named(self, px: f32, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                let px_q = u16::MAX.saturating_sub((px.max(0.0) * 2.0).round() as u16);
                self.selector(SelectorAtom::ContainerMax { px_q, name: opt_arc(name) }, f)
            }
            #[inline] pub fn cq_3xs(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq(ContainerBreakpoint::ThreeXs, f) }
            #[inline] pub fn cq_2xs(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq(ContainerBreakpoint::TwoXs, f) }
            #[inline] pub fn cq_xs(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq(ContainerBreakpoint::Xs, f) }
            #[inline] pub fn cq_sm(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq(ContainerBreakpoint::Sm, f) }
            #[inline] pub fn cq_md(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq(ContainerBreakpoint::Md, f) }
            #[inline] pub fn cq_lg(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq(ContainerBreakpoint::Lg, f) }
            #[inline] pub fn cq_xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq(ContainerBreakpoint::Xl, f) }
            #[inline] pub fn cq_2xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq(ContainerBreakpoint::TwoXl, f) }
            #[inline] pub fn cq_3xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq(ContainerBreakpoint::ThreeXl, f) }
            #[inline] pub fn cq_4xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq(ContainerBreakpoint::FourXl, f) }
            #[inline] pub fn cq_5xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq(ContainerBreakpoint::FiveXl, f) }
            #[inline] pub fn cq_6xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq(ContainerBreakpoint::SixXl, f) }
            #[inline] pub fn cq_7xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq(ContainerBreakpoint::SevenXl, f) }
            #[inline] pub fn cq_max_3xs(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq_max(ContainerBreakpoint::ThreeXs, f) }
            #[inline] pub fn cq_max_2xs(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq_max(ContainerBreakpoint::TwoXs, f) }
            #[inline] pub fn cq_max_xs(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq_max(ContainerBreakpoint::Xs, f) }
            #[inline] pub fn cq_max_sm(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq_max(ContainerBreakpoint::Sm, f) }
            #[inline] pub fn cq_max_md(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq_max(ContainerBreakpoint::Md, f) }
            #[inline] pub fn cq_max_lg(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq_max(ContainerBreakpoint::Lg, f) }
            #[inline] pub fn cq_max_xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq_max(ContainerBreakpoint::Xl, f) }
            #[inline] pub fn cq_max_2xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq_max(ContainerBreakpoint::TwoXl, f) }
            #[inline] pub fn cq_max_3xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq_max(ContainerBreakpoint::ThreeXl, f) }
            #[inline] pub fn cq_max_4xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq_max(ContainerBreakpoint::FourXl, f) }
            #[inline] pub fn cq_max_5xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq_max(ContainerBreakpoint::FiveXl, f) }
            #[inline] pub fn cq_max_6xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq_max(ContainerBreakpoint::SixXl, f) }
            #[inline] pub fn cq_max_7xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.cq_max(ContainerBreakpoint::SevenXl, f) }
        }
    };
}

impl_selector_variant_methods!(IssStyle);
impl_selector_variant_methods!(VariantBuilder);

impl IssStyle {
    #[inline]
    fn with_marker(self, f: impl FnOnce(&mut SelectorMarkers<OwnedStorage>)) -> Self {
        let mut m = SelectorMarkers::empty();
        f(&mut m);
        let spec = StyleSpec::from(OwnedStyleSpec::from_canonical(Vec::new(), Vec::new(), m));
        self.with(spec)
    }

    #[inline]
    pub fn group(self) -> Self {
        self.with_marker(|m| m.is_group = true)
    }

    #[inline]
    pub fn group_named(self, name: &str) -> Self {
        self.with_marker(|m| {
            m.is_group = true;
            m.group_names = Arc::from([Arc::from(name)]);
        })
    }

    #[inline]
    pub fn peer(self) -> Self {
        self.with_marker(|m| m.is_peer = true)
    }

    #[inline]
    pub fn peer_named(self, name: &str) -> Self {
        self.with_marker(|m| {
            m.is_peer = true;
            m.peer_names = Arc::from([Arc::from(name)]);
        })
    }

    #[inline]
    pub fn container_query(self) -> Self {
        use super::SpecBuilderSink;
        let mut s = self.with_marker(|m| m.container_type = ContainerType::InlineSize);
        s.push_prop(PropValue::ContainerType(ContainerType::InlineSize));
        s
    }

    #[inline]
    pub fn container_named(self, name: &str) -> Self {
        use super::SpecBuilderSink;
        let mut s = self.with_marker(|m| {
            m.container_type = ContainerType::InlineSize;
            m.container_name = Some(Arc::from(name));
        });
        s.push_prop(PropValue::ContainerType(ContainerType::InlineSize));
        s.push_prop(PropValue::ContainerName(ContainerNameSpec(Some(Arc::from(name)))));
        s
    }

    #[inline]
    pub fn container_normal(self) -> Self {
        use super::SpecBuilderSink;
        let mut s = self.with_marker(|m| m.container_type = ContainerType::Normal);
        s.push_prop(PropValue::ContainerType(ContainerType::Normal));
        s
    }

    #[inline]
    pub fn selector(
        self,
        atom: SelectorAtom<OwnedStorage>,
        f: impl FnOnce(VariantBuilder) -> VariantBuilder,
    ) -> Self {
        let built = VariantBuilder::with_predicate(
            Predicate::base(),
            DirMask::Both,
            IntraTier::Normal,
        )
        .selector(atom, f);
        self.with(built.into_spec())
    }
}

impl VariantBuilder {
    #[inline]
    pub fn container_query(mut self) -> Self {
        use super::SpecBuilderSink;
        self.push_prop(PropValue::ContainerType(ContainerType::InlineSize));
        self
    }

    #[inline]
    pub fn container_normal(mut self) -> Self {
        use super::SpecBuilderSink;
        self.push_prop(PropValue::ContainerType(ContainerType::Normal));
        self
    }
}
