//! Typed Rust builder methods for `group`/`peer` markers and extended selector variants
//! (`group-*`, `peer-*`, structural, `*:*`, `**:*`, `has-*`, `not-*`, `in-*`).

use crate::parser::StyleSink;
use crate::style::{
    px_to_le_bytes, AnPlusB, AttrKind, AttrTarget, Breakpoint, ContainerBreakpoint, ContainerType,
    InlineStr, IssStyle, MediaPref, PseudoElement, SelectorAtom, SelectorChain, SimpleState,
    StyleOp,
};
use super::VariantBuilder;

fn normalize_attr_expr<const N: usize>(raw: &str) -> InlineStr<N> {
    let trimmed = raw.trim();
    if let Some((k, v)) = trimmed.split_once('=') {
        let k = k.trim();
        let v = v.trim();
        let unq = v
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| v.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
            .unwrap_or(v);
        let mut s = String::with_capacity(k.len() + 1 + unq.len());
        s.push_str(k);
        s.push('=');
        s.push_str(unq);
        InlineStr::from_str(&s)
    } else {
        InlineStr::from_str(trimmed)
    }
}

macro_rules! impl_selector_variant_methods {
    ($target:ident) => {
        impl $target {
            // --- Group variants (unnamed) ---
            #[inline] pub fn group_state(self, state: SimpleState, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Group { state, name: InlineStr::EMPTY }, f)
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
                self.selector(SelectorAtom::GroupHas { state, name: InlineStr::EMPTY }, f)
            }
            #[inline] pub fn group_has_arbitrary(self, raw: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::GroupHasArbitrary { raw: InlineStr::<16>::from_str(raw), name: InlineStr::<16>::EMPTY }, f)
            }
            #[inline] pub fn group_not(self, state: SimpleState, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::GroupNot { state, name: InlineStr::EMPTY }, f)
            }

            // --- Group variants (named: `group-<state>/<name>:*`) ---
            #[inline] pub fn group_state_named(self, state: SimpleState, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Group { state, name: InlineStr::from_str(name) }, f)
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
                self.selector(SelectorAtom::GroupHas { state, name: InlineStr::from_str(name) }, f)
            }

            // --- Peer variants (unnamed & named) ---
            #[inline] pub fn peer_state(self, state: SimpleState, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Peer { state, name: InlineStr::EMPTY }, f)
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
                self.selector(SelectorAtom::Peer { state, name: InlineStr::from_str(name) }, f)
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
            #[inline] pub fn nth_expr(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                let ab = AnPlusB::parse(expr).expect("valid CSS An+B expression");
                self.selector(SelectorAtom::NthChild(ab), f)
            }
            #[inline] pub fn nth_last(self, n: i16, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::NthLastChild(AnPlusB::exact(n)), f)
            }
            #[inline] pub fn nth_last_expr(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                let ab = AnPlusB::parse(expr).expect("valid CSS An+B expression");
                self.selector(SelectorAtom::NthLastChild(ab), f)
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
                self.selector(SelectorAtom::NotArbitrary(InlineStr::from_str(raw)), f)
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
                self.selector(SelectorAtom::HasArbitrary(InlineStr::from_str(raw)), f)
            }

            // --- Implicit ancestor `in-*` & negated relational ---
            #[inline] pub fn not_group_state(self, state: SimpleState, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::NotGroup { state, name: InlineStr::EMPTY }, f)
            }
            #[inline] pub fn not_group_hover(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.not_group_state(SimpleState::Hover, f)
            }
            #[inline] pub fn not_group_hover_named(self, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::NotGroup { state: SimpleState::Hover, name: InlineStr::from_str(name) }, f)
            }
            #[inline] pub fn not_peer_state(self, state: SimpleState, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::NotPeer { state, name: InlineStr::EMPTY }, f)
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
                self.selector(SelectorAtom::InArbitrary(InlineStr::from_str(raw)), f)
            }

            // --- Pseudo-elements (W3C CSS Pseudo-Elements Level 4 / Tailwind CSS v4) ---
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

            // --- ARIA variants (`aria-*`, `aria-[...]`, `group/peer/not/has-aria-*`) ---
            #[inline] pub fn aria(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Attr { kind: AttrKind::Aria, target: AttrTarget::SelfNode, expr: normalize_attr_expr(expr) }, f)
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
                self.selector(SelectorAtom::Attr { kind: AttrKind::Aria, target: AttrTarget::Group, expr: normalize_attr_expr(expr) }, f)
            }
            #[inline] pub fn group_aria_named(self, expr: &str, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                let norm = normalize_attr_expr::<28>(expr);
                self.selector(SelectorAtom::named_attr(AttrKind::Aria, AttrTarget::Group, norm.as_str(), name), f)
            }
            #[inline] pub fn peer_aria(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Attr { kind: AttrKind::Aria, target: AttrTarget::Peer, expr: normalize_attr_expr(expr) }, f)
            }
            #[inline] pub fn peer_aria_named(self, expr: &str, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                let norm = normalize_attr_expr::<28>(expr);
                self.selector(SelectorAtom::named_attr(AttrKind::Aria, AttrTarget::Peer, norm.as_str(), name), f)
            }
            #[inline] pub fn not_aria(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Attr { kind: AttrKind::Aria, target: AttrTarget::NotSelf, expr: normalize_attr_expr(expr) }, f)
            }
            #[inline] pub fn has_aria(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Attr { kind: AttrKind::Aria, target: AttrTarget::HasDescendant, expr: normalize_attr_expr(expr) }, f)
            }
            #[inline] pub fn in_aria(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Attr { kind: AttrKind::Aria, target: AttrTarget::InAncestor, expr: normalize_attr_expr(expr) }, f)
            }
            #[inline] pub fn not_in_aria(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Attr { kind: AttrKind::Aria, target: AttrTarget::NotInAncestor, expr: normalize_attr_expr(expr) }, f)
            }

            // --- Data attribute variants (`data-[...]`, `group/peer/in/has/not-data-*`) ---
            #[inline] pub fn data(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Attr { kind: AttrKind::Data, target: AttrTarget::SelfNode, expr: normalize_attr_expr(expr) }, f)
            }
            #[inline] pub fn group_data(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Attr { kind: AttrKind::Data, target: AttrTarget::Group, expr: normalize_attr_expr(expr) }, f)
            }
            #[inline] pub fn group_data_named(self, expr: &str, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                let norm = normalize_attr_expr::<28>(expr);
                self.selector(SelectorAtom::named_attr(AttrKind::Data, AttrTarget::Group, norm.as_str(), name), f)
            }
            #[inline] pub fn peer_data(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Attr { kind: AttrKind::Data, target: AttrTarget::Peer, expr: normalize_attr_expr(expr) }, f)
            }
            #[inline] pub fn peer_data_named(self, expr: &str, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                let norm = normalize_attr_expr::<28>(expr);
                self.selector(SelectorAtom::named_attr(AttrKind::Data, AttrTarget::Peer, norm.as_str(), name), f)
            }
            #[inline] pub fn in_data(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Attr { kind: AttrKind::Data, target: AttrTarget::InAncestor, expr: normalize_attr_expr(expr) }, f)
            }
            #[inline] pub fn not_in_data(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Attr { kind: AttrKind::Data, target: AttrTarget::NotInAncestor, expr: normalize_attr_expr(expr) }, f)
            }
            #[inline] pub fn has_data(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Attr { kind: AttrKind::Data, target: AttrTarget::HasDescendant, expr: normalize_attr_expr(expr) }, f)
            }
            #[inline] pub fn not_data(self, expr: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Attr { kind: AttrKind::Data, target: AttrTarget::NotSelf, expr: normalize_attr_expr(expr) }, f)
            }

            // --- Directionality & media preferences (`rtl`, `ltr`, `motion-*`, `contrast-*`, `forced-colors`, `portrait`, `landscape`, `print`, `noscript`, `starting`) ---
            #[inline] pub fn media(self, m: MediaPref, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::Media(m), f)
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

            // --- Max-width & arbitrary viewport breakpoints (`max-sm:`..`max-2xl:`, `min-[...]:`, `max-[...]:`) ---
            #[inline] pub fn max_sm(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::ViewportMax(px_to_le_bytes(Breakpoint::SM_PX)), f)
            }
            #[inline] pub fn max_md(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::ViewportMax(px_to_le_bytes(Breakpoint::MD_PX)), f)
            }
            #[inline] pub fn max_lg(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::ViewportMax(px_to_le_bytes(Breakpoint::LG_PX)), f)
            }
            #[inline] pub fn max_xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::ViewportMax(px_to_le_bytes(Breakpoint::XL_PX)), f)
            }
            #[inline] pub fn max_2xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::ViewportMax(px_to_le_bytes(Breakpoint::XXL_PX)), f)
            }
            #[inline] pub fn max_xxl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.max_2xl(f)
            }
            #[inline] pub fn min_w_bp(self, px: f32, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::ViewportMin(px_to_le_bytes(px)), f)
            }
            #[inline] pub fn max_w_bp(self, px: f32, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::ViewportMax(px_to_le_bytes(px)), f)
            }

            // --- Container queries (`@3xs:`..`@7xl:`, `@max-3xs:`..`@max-7xl:`, `@min-[...]:`, `@max-[...]:`, named `/<name>`) ---
            #[inline] pub fn cq(self, bp: ContainerBreakpoint, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::ContainerMin { px_le: px_to_le_bytes(bp.px()), name: InlineStr::EMPTY }, f)
            }
            #[inline] pub fn cq_max(self, bp: ContainerBreakpoint, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::ContainerMax { px_le: px_to_le_bytes(bp.px()), name: InlineStr::EMPTY }, f)
            }
            #[inline] pub fn cq_min_px(self, px: f32, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::ContainerMin { px_le: px_to_le_bytes(px), name: InlineStr::EMPTY }, f)
            }
            #[inline] pub fn cq_max_px(self, px: f32, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::ContainerMax { px_le: px_to_le_bytes(px), name: InlineStr::EMPTY }, f)
            }
            #[inline] pub fn cq_named(self, bp: ContainerBreakpoint, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::ContainerMin { px_le: px_to_le_bytes(bp.px()), name: InlineStr::from_str(name) }, f)
            }
            #[inline] pub fn cq_max_named(self, bp: ContainerBreakpoint, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::ContainerMax { px_le: px_to_le_bytes(bp.px()), name: InlineStr::from_str(name) }, f)
            }
            #[inline] pub fn cq_min_px_named(self, px: f32, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::ContainerMin { px_le: px_to_le_bytes(px), name: InlineStr::from_str(name) }, f)
            }
            #[inline] pub fn cq_max_px_named(self, px: f32, name: &str, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
                self.selector(SelectorAtom::ContainerMax { px_le: px_to_le_bytes(px), name: InlineStr::from_str(name) }, f)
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
    /// Marks this element as an unnamed Tailwind `group` container.
    #[inline]
    pub fn group(mut self) -> Self {
        self.variants.markers_mut().add_group();
        self.recompute_features();
        self
    }

    /// Marks this element as a named Tailwind `group/<name>` container (e.g. `.group_named("card")`).
    #[inline]
    pub fn group_named(mut self, name: &str) -> Self {
        self.variants.markers_mut().add_group_name(name);
        self.recompute_features();
        self
    }

    /// Marks this element as an unnamed Tailwind `peer` sibling.
    #[inline]
    pub fn peer(mut self) -> Self {
        self.variants.markers_mut().add_peer();
        self.recompute_features();
        self
    }

    /// Marks this element as a named Tailwind `peer/<name>` sibling (e.g. `.peer_named("toggle")`).
    #[inline]
    pub fn peer_named(mut self, name: &str) -> Self {
        self.variants.markers_mut().add_peer_name(name);
        self.recompute_features();
        self
    }

    /// Marks this element as an unnamed Tailwind v4 `@container` (`container-type: inline-size`).
    #[inline]
    pub fn container_query(mut self) -> Self {
        if self
            .cold
            .as_ref()
            .is_some_and(|c| c.container_type_override() != ContainerType::None)
        {
            self.cold
                .make_mut()
                .set_container_type_override(ContainerType::None);
        }
        self.variants.markers_mut().set_container(ContainerType::InlineSize);
        self.recompute_features();
        self
    }

    /// Marks this element as a named Tailwind v4 `@container/<name>` (`container-type: inline-size; container-name: <name>`).
    #[inline]
    pub fn container_named(mut self, name: &str) -> Self {
        if self
            .cold
            .as_ref()
            .is_some_and(|c| c.container_type_override() != ContainerType::None)
        {
            self.cold
                .make_mut()
                .set_container_type_override(ContainerType::None);
        }
        self.variants.markers_mut().set_container_named(name);
        self.recompute_features();
        self
    }

    /// Marks this element as `@container-normal` (`container-type: normal`).
    #[inline]
    pub fn container_normal(mut self) -> Self {
        if self
            .cold
            .as_ref()
            .is_some_and(|c| c.container_type_override() != ContainerType::None)
        {
            self.cold
                .make_mut()
                .set_container_type_override(ContainerType::None);
        }
        self.variants.markers_mut().set_container(ContainerType::Normal);
        self.recompute_features();
        self
    }

    /// Applies overrides under an explicit [`SelectorAtom`] (or nested chain via closure).
    #[inline]
    pub fn selector(
        mut self,
        atom: SelectorAtom,
        f: impl FnOnce(VariantBuilder) -> VariantBuilder,
    ) -> Self {
        let built = f(VariantBuilder::with_chain(
            crate::style::VariantKey::BASE,
            SelectorChain::single(atom),
        ));
        let (entries, extended, bindings) = built.into_parts();
        self.variants.extend_from_slice(&entries);
        self.variants.extend_extended(&extended);
        self.variants.extend_theme_bindings(&bindings);
        self.recompute_features();
        self
    }
}

impl VariantBuilder {
    /// Conditionally enables `container-type: inline-size` (e.g. `.md(|s| s.container_query())`).
    #[inline]
    pub fn container_query(mut self) -> Self {
        self.push_op(StyleOp::ContainerType(ContainerType::InlineSize));
        self
    }

    /// Conditionally resets to `container-type: normal` (e.g. `.md(|s| s.container_normal())`).
    #[inline]
    pub fn container_normal(mut self) -> Self {
        self.push_op(StyleOp::ContainerType(ContainerType::Normal));
        self
    }
}
