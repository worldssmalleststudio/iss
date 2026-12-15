//! Strict Tailwind CSS v4 parser for `group`/`peer` markers and extended selector variant prefixes
//! (`group-*`, `peer-*`, structural `first`/`last`/`only`/`odd`/`even`/`nth-*`/`empty`, `*`, `**`,
//! `has-*`, `not-*`, `in-*`, pseudo-elements, standalone form states, `aria-*`/`data-*`, `rtl`/`ltr`,
//! and media preferences) emitting lossless [`crate::style::spec::SelectorAtom<OwnedStorage>`].

use std::sync::Arc;

use crate::storage::OwnedStorage;
use crate::style::spec::{SelectorAtom, SelectorMarkers};
use crate::style::{
    AnPlusB, AttrKind, AttrTarget, Breakpoint, ContainerBreakpoint, MediaPref, PseudoElement,
    SimpleState,
};

fn is_valid_ident(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Parses marker-only utility tokens (`group`, `group/<name>`, `peer`, `peer/<name>`).
pub(super) fn try_apply_selector_marker(
    markers: &mut SelectorMarkers<OwnedStorage>,
    token: &str,
) -> bool {
    if token == "group" {
        markers.is_group = true;
        return true;
    }
    if token == "peer" {
        markers.is_peer = true;
        return true;
    }
    if let Some(name) = token.strip_prefix("group/")
        && is_valid_ident(name) {
            markers.is_group = true;
            let mut g: Vec<Arc<str>> = markers.group_names.iter().cloned().collect();
            if !g.iter().any(|x| x.as_ref() == name) {
                g.push(Arc::from(name));
                g.sort_unstable_by(|a, b| a.as_ref().cmp(b.as_ref()));
                markers.group_names = Arc::from(g);
            }
            return true;
        }
    if let Some(name) = token.strip_prefix("peer/")
        && is_valid_ident(name) {
            markers.is_peer = true;
            let mut p: Vec<Arc<str>> = markers.peer_names.iter().cloned().collect();
            if !p.iter().any(|x| x.as_ref() == name) {
                p.push(Arc::from(name));
                p.sort_unstable_by(|a, b| a.as_ref().cmp(b.as_ref()));
                markers.peer_names = Arc::from(p);
            }
            return true;
        }
    false
}

/// Parses a bracketed CSS length (`[320px]`, `[30rem]`, `[40em]`) for viewport/container queries.
fn parse_query_length_px(raw: &str) -> Option<f32> {
    let inner = raw.strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.is_empty() {
        return None;
    }
    if let Some(num) = inner.strip_suffix("px") {
        let v: f32 = num.trim().parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(v);
    }
    if let Some(num) = inner.strip_suffix("rem") {
        let v: f32 = num.trim().parse().ok()?;
        let px = v * 16.0;
        return (px.is_finite() && px >= 0.0).then_some(px);
    }
    if let Some(num) = inner.strip_suffix("em") {
        let v: f32 = num.trim().parse().ok()?;
        let px = v * 16.0;
        return (px.is_finite() && px >= 0.0).then_some(px);
    }
    None
}

fn split_named_suffix(rest: &str) -> Option<(&str, Option<Arc<str>>)> {
    let bytes = rest.as_bytes();
    let mut depth = 0usize;
    let mut slash_idx = None;
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'[' => depth += 1,
            b']' => depth = depth.saturating_sub(1),
            b'/' if depth == 0 => {
                slash_idx = Some(i);
                break;
            }
            _ => {}
        }
    }
    if let Some(idx) = slash_idx {
        let head = &rest[..idx];
        let name = &rest[idx + 1..];
        if !is_valid_ident(name) {
            return None;
        }
        Some((head, Some(Arc::from(name))))
    } else {
        Some((rest, None))
    }
}

fn parse_arbitrary_bracket(s: &str) -> Option<Arc<str>> {
    let inner = s.strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.is_empty() {
        return None;
    }
    Some(Arc::from(inner.replace('_', " ")))
}

fn canonicalize_attr_key_val(raw: &str) -> Option<(String, Option<String>)> {
    let inner = raw.trim();
    if inner.is_empty() {
        return None;
    }
    if let Some((k, v)) = inner.split_once('=') {
        let key = k.trim();
        let mut val = v.trim();
        if val.len() >= 2
            && ((val.starts_with('"') && val.ends_with('"'))
                || (val.starts_with('\'') && val.ends_with('\'')))
        {
            val = &val[1..val.len() - 1];
        }
        let val_decoded = val.replace('_', " ");
        if key.is_empty() {
            return None;
        }
        Some((key.to_owned(), Some(val_decoded)))
    } else {
        if !inner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return None;
        }
        Some((inner.to_owned(), None))
    }
}

/// Parses `aria-*` / `aria-[...]` or `data-*` / `data-[...]` suffix into `(AttrKind, key, Option<val>)`.
fn parse_attr_predicate(cond: &str) -> Option<(AttrKind, String, Option<String>)> {
    if let Some(rest) = cond.strip_prefix("aria-") {
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let (k, v) = canonicalize_attr_key_val(inner)?;
            return Some((AttrKind::Aria, k, v));
        }
        let key = match rest {
            "busy" | "checked" | "disabled" | "expanded" | "hidden" | "invalid" | "pressed"
            | "readonly" | "required" | "selected" => rest,
            _ => return None,
        };
        return Some((AttrKind::Aria, String::from(key), Some(String::from("true"))));
    }
    if let Some(rest) = cond.strip_prefix("data-") {
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let (k, v) = canonicalize_attr_key_val(inner)?;
            return Some((AttrKind::Data, k, v));
        }
        if !rest.is_empty()
            && rest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Some((AttrKind::Data, rest.to_owned(), None));
        }
        return None;
    }
    None
}

fn make_attr_atom(
    kind: AttrKind,
    target: AttrTarget,
    key: String,
    value: Option<String>,
    scope_name: Option<Arc<str>>,
) -> SelectorAtom<OwnedStorage> {
    SelectorAtom::Attr {
        kind,
        target,
        key: Arc::from(key),
        value: value.map(Arc::from),
        scope_name,
    }
}

fn parse_nth_arg(rest: &str) -> Option<AnPlusB> {
    if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        AnPlusB::parse(inner)
    } else if let Ok(n) = rest.parse::<i16>() {
        (n >= 1).then_some(AnPlusB::exact(n))
    } else {
        None
    }
}

/// Parsed variant prefix effect applied onto a `Predicate<OwnedStorage>` and `DirMask`.
pub(super) enum ParsedExtendedVariant {
    VpMin(f32),
    VpMax(f32),
    CqMin { px: f32, name: Option<Arc<str>> },
    CqMax { px: f32, name: Option<Arc<str>> },
    Media(MediaPref),
    Atom(SelectorAtom<OwnedStorage>),
}

/// Parses any Tailwind CSS v4 extended selector variant prefix (without trailing `:`).
pub(super) fn parse_extended_variant_prefix(prefix: &str) -> Option<ParsedExtendedVariant> {
    if let Some(p) = PseudoElement::from_name(prefix) {
        return Some(ParsedExtendedVariant::Atom(SelectorAtom::Pseudo(p)));
    }
    if let Some(m) = MediaPref::from_name(prefix) {
        return Some(ParsedExtendedVariant::Media(m));
    }

    match prefix {
        "max-sm" => return Some(ParsedExtendedVariant::VpMax(Breakpoint::SM_PX)),
        "max-md" => return Some(ParsedExtendedVariant::VpMax(Breakpoint::MD_PX)),
        "max-lg" => return Some(ParsedExtendedVariant::VpMax(Breakpoint::LG_PX)),
        "max-xl" => return Some(ParsedExtendedVariant::VpMax(Breakpoint::XL_PX)),
        "max-2xl" => return Some(ParsedExtendedVariant::VpMax(Breakpoint::XXL_PX)),
        "*" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::DirectChild)),
        "**" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::AllDescendants)),
        "first" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::Structural(SimpleState::First))),
        "last" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::Structural(SimpleState::Last))),
        "only" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::Structural(SimpleState::Only))),
        "odd" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::Structural(SimpleState::Odd))),
        "even" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::Structural(SimpleState::Even))),
        "first-of-type" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::Structural(SimpleState::FirstOfType))),
        "last-of-type" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::Structural(SimpleState::LastOfType))),
        "only-of-type" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::Structural(SimpleState::OnlyOfType))),
        "empty" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::Structural(SimpleState::Empty))),
        "focus-within" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::SelfState(SimpleState::FocusWithin))),
        "checked" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::SelfState(SimpleState::Checked))),
        "indeterminate" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::SelfState(SimpleState::Indeterminate))),
        "default" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::SelfState(SimpleState::Default))),
        "required" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::SelfState(SimpleState::Required))),
        "valid" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::SelfState(SimpleState::Valid))),
        "invalid" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::SelfState(SimpleState::Invalid))),
        "in-range" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::SelfState(SimpleState::InRange))),
        "out-of-range" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::SelfState(SimpleState::OutOfRange))),
        "placeholder-shown" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::SelfState(SimpleState::PlaceholderShown))),
        "autofill" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::SelfState(SimpleState::Autofill))),
        "read-only" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::SelfState(SimpleState::ReadOnly))),
        "open" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::SelfState(SimpleState::Open))),
        "inert" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::SelfState(SimpleState::Inert))),
        "visited" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::SelfState(SimpleState::Visited))),
        "target" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::SelfState(SimpleState::Target))),
        "enabled" => return Some(ParsedExtendedVariant::Atom(SelectorAtom::SelfState(SimpleState::Enabled))),
        _ => {}
    }

    if let Some(rest) = prefix.strip_prefix("min-")
        && let Some(px) = parse_query_length_px(rest) {
            return Some(ParsedExtendedVariant::VpMin(px));
        }
    if let Some(rest) = prefix.strip_prefix("max-")
        && let Some(px) = parse_query_length_px(rest) {
            return Some(ParsedExtendedVariant::VpMax(px));
        }

    if let Some(rest) = prefix.strip_prefix('@') {
        let (cond, name) = split_named_suffix(rest)?;
        if let Some(inner) = cond.strip_prefix("min-") {
            return parse_query_length_px(inner).map(|px| ParsedExtendedVariant::CqMin { px, name });
        }
        if let Some(inner) = cond.strip_prefix("max-") {
            if let Some(px) = parse_query_length_px(inner) {
                return Some(ParsedExtendedVariant::CqMax { px, name });
            }
            if let Some(cb) = ContainerBreakpoint::from_name(inner) {
                return Some(ParsedExtendedVariant::CqMax { px: cb.px(), name });
            }
            return None;
        }
        if let Some(cb) = ContainerBreakpoint::from_name(cond) {
            return Some(ParsedExtendedVariant::CqMin { px: cb.px(), name });
        }
        if let Some(px) = parse_query_length_px(cond) {
            return Some(ParsedExtendedVariant::CqMin { px, name });
        }
        return None;
    }

    if let Some((kind, k, v)) = parse_attr_predicate(prefix) {
        return Some(ParsedExtendedVariant::Atom(make_attr_atom(
            kind,
            AttrTarget::SelfNode,
            k,
            v,
            None,
        )));
    }

    if let Some(rest) = prefix.strip_prefix("nth-last-of-type-") {
        return parse_nth_arg(rest).map(|ab| ParsedExtendedVariant::Atom(SelectorAtom::NthLastOfType(ab)));
    }
    if let Some(rest) = prefix.strip_prefix("nth-of-type-") {
        return parse_nth_arg(rest).map(|ab| ParsedExtendedVariant::Atom(SelectorAtom::NthOfType(ab)));
    }
    if let Some(rest) = prefix.strip_prefix("nth-last-") {
        return parse_nth_arg(rest).map(|ab| ParsedExtendedVariant::Atom(SelectorAtom::NthLastChild(ab)));
    }
    if let Some(rest) = prefix.strip_prefix("nth-") {
        return parse_nth_arg(rest).map(|ab| ParsedExtendedVariant::Atom(SelectorAtom::NthChild(ab)));
    }

    if let Some(rest) = prefix.strip_prefix("group-") {
        let (cond, name) = split_named_suffix(rest)?;
        if let Some((kind, k, v)) = parse_attr_predicate(cond) {
            return Some(ParsedExtendedVariant::Atom(make_attr_atom(
                kind,
                AttrTarget::Group,
                k,
                v,
                name,
            )));
        }
        if let Some(has_rest) = cond.strip_prefix("has-") {
            if let Some(raw) = parse_arbitrary_bracket(has_rest) {
                return Some(ParsedExtendedVariant::Atom(SelectorAtom::GroupHasArbitrary {
                    raw,
                    name,
                }));
            }
            return SimpleState::from_name(has_rest)
                .map(|state| ParsedExtendedVariant::Atom(SelectorAtom::GroupHas { state, name }));
        }
        if let Some(not_rest) = cond.strip_prefix("not-") {
            if let Some((kind, k, v)) = parse_attr_predicate(not_rest) {
                return Some(ParsedExtendedVariant::Atom(make_attr_atom(
                    kind,
                    AttrTarget::NotGroup,
                    k,
                    v,
                    name,
                )));
            }
            return SimpleState::from_name(not_rest)
                .map(|state| ParsedExtendedVariant::Atom(SelectorAtom::GroupNot { state, name }));
        }
        return SimpleState::from_name(cond)
            .map(|state| ParsedExtendedVariant::Atom(SelectorAtom::Group { state, name }));
    }

    if let Some(rest) = prefix.strip_prefix("peer-") {
        let (cond, name) = split_named_suffix(rest)?;
        if let Some((kind, k, v)) = parse_attr_predicate(cond) {
            return Some(ParsedExtendedVariant::Atom(make_attr_atom(
                kind,
                AttrTarget::Peer,
                k,
                v,
                name,
            )));
        }
        if let Some(has_rest) = cond.strip_prefix("has-") {
            if let Some(raw) = parse_arbitrary_bracket(has_rest) {
                return Some(ParsedExtendedVariant::Atom(SelectorAtom::PeerHasArbitrary {
                    raw,
                    name,
                }));
            }
            return SimpleState::from_name(has_rest)
                .map(|state| ParsedExtendedVariant::Atom(SelectorAtom::PeerHas { state, name }));
        }
        if let Some(not_rest) = cond.strip_prefix("not-") {
            if let Some((kind, k, v)) = parse_attr_predicate(not_rest) {
                return Some(ParsedExtendedVariant::Atom(make_attr_atom(
                    kind,
                    AttrTarget::NotPeer,
                    k,
                    v,
                    name,
                )));
            }
            return SimpleState::from_name(not_rest)
                .map(|state| ParsedExtendedVariant::Atom(SelectorAtom::PeerNot { state, name }));
        }
        return SimpleState::from_name(cond)
            .map(|state| ParsedExtendedVariant::Atom(SelectorAtom::Peer { state, name }));
    }

    if let Some(rest) = prefix.strip_prefix("not-") {
        if let Some((kind, k, v)) = parse_attr_predicate(rest) {
            return Some(ParsedExtendedVariant::Atom(make_attr_atom(
                kind,
                AttrTarget::NotSelf,
                k,
                v,
                None,
            )));
        }
        if let Some(grp_rest) = rest.strip_prefix("group-") {
            let (cond, name) = split_named_suffix(grp_rest)?;
            if let Some((kind, k, v)) = parse_attr_predicate(cond) {
                return Some(ParsedExtendedVariant::Atom(make_attr_atom(
                    kind,
                    AttrTarget::NotGroup,
                    k,
                    v,
                    name,
                )));
            }
            return SimpleState::from_name(cond)
                .map(|state| ParsedExtendedVariant::Atom(SelectorAtom::NotGroup { state, name }));
        }
        if let Some(peer_rest) = rest.strip_prefix("peer-") {
            let (cond, name) = split_named_suffix(peer_rest)?;
            if let Some((kind, k, v)) = parse_attr_predicate(cond) {
                return Some(ParsedExtendedVariant::Atom(make_attr_atom(
                    kind,
                    AttrTarget::NotPeer,
                    k,
                    v,
                    name,
                )));
            }
            return SimpleState::from_name(cond)
                .map(|state| ParsedExtendedVariant::Atom(SelectorAtom::NotPeer { state, name }));
        }
        if let Some(in_rest) = rest.strip_prefix("in-") {
            if let Some((kind, k, v)) = parse_attr_predicate(in_rest) {
                return Some(ParsedExtendedVariant::Atom(make_attr_atom(
                    kind,
                    AttrTarget::NotInAncestor,
                    k,
                    v,
                    None,
                )));
            }
            return SimpleState::from_name(in_rest)
                .map(|st| ParsedExtendedVariant::Atom(SelectorAtom::NotIn(st)));
        }
        if let Some(nth_last_ot) = rest.strip_prefix("nth-last-of-type-") {
            return parse_nth_arg(nth_last_ot)
                .map(|ab| ParsedExtendedVariant::Atom(SelectorAtom::NotNthLastOfType(ab)));
        }
        if let Some(nth_ot) = rest.strip_prefix("nth-of-type-") {
            return parse_nth_arg(nth_ot)
                .map(|ab| ParsedExtendedVariant::Atom(SelectorAtom::NotNthOfType(ab)));
        }
        if let Some(nth_last) = rest.strip_prefix("nth-last-") {
            return parse_nth_arg(nth_last)
                .map(|ab| ParsedExtendedVariant::Atom(SelectorAtom::NotNthLastChild(ab)));
        }
        if let Some(nth) = rest.strip_prefix("nth-") {
            return parse_nth_arg(nth)
                .map(|ab| ParsedExtendedVariant::Atom(SelectorAtom::NotNthChild(ab)));
        }
        if let Some(has_rest) = rest.strip_prefix("has-") {
            if let Some((kind, k, v)) = parse_attr_predicate(has_rest) {
                return Some(ParsedExtendedVariant::Atom(make_attr_atom(
                    kind,
                    AttrTarget::NotHasDescendant,
                    k,
                    v,
                    None,
                )));
            }
            return SimpleState::from_name(has_rest)
                .map(|st| ParsedExtendedVariant::Atom(SelectorAtom::NotHas(st)));
        }
        if let Some(sup_rest) = rest.strip_prefix("supports-") {
            return parse_arbitrary_bracket(sup_rest)
                .map(|s| ParsedExtendedVariant::Atom(SelectorAtom::NotArbitrary(s)));
        }
        if let Some(raw) = parse_arbitrary_bracket(rest) {
            return Some(ParsedExtendedVariant::Atom(SelectorAtom::NotArbitrary(raw)));
        }
        return SimpleState::from_name(rest)
            .map(|st| ParsedExtendedVariant::Atom(SelectorAtom::NotState(st)));
    }

    if let Some(rest) = prefix.strip_prefix("has-") {
        if let Some((kind, k, v)) = parse_attr_predicate(rest) {
            return Some(ParsedExtendedVariant::Atom(make_attr_atom(
                kind,
                AttrTarget::HasDescendant,
                k,
                v,
                None,
            )));
        }
        if let Some(raw) = parse_arbitrary_bracket(rest) {
            return Some(ParsedExtendedVariant::Atom(SelectorAtom::HasArbitrary(raw)));
        }
        return SimpleState::from_name(rest)
            .map(|st| ParsedExtendedVariant::Atom(SelectorAtom::HasState(st)));
    }

    if let Some(rest) = prefix.strip_prefix("in-") {
        if let Some((kind, k, v)) = parse_attr_predicate(rest) {
            return Some(ParsedExtendedVariant::Atom(make_attr_atom(
                kind,
                AttrTarget::InAncestor,
                k,
                v,
                None,
            )));
        }
        if let Some(raw) = parse_arbitrary_bracket(rest) {
            return Some(ParsedExtendedVariant::Atom(SelectorAtom::InArbitrary(raw)));
        }
        return SimpleState::from_name(rest)
            .map(|st| ParsedExtendedVariant::Atom(SelectorAtom::InState(st)));
    }

    if let Some(inner) = prefix.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let trimmed = inner.trim();
        if !trimmed.is_empty() && trimmed.contains('&') {
            let decoded = trimmed.replace('_', " ");
            let atom = match decoded.as_str() {
                "&>*" | "& > *" => SelectorAtom::DirectChild,
                "& *" => SelectorAtom::AllDescendants,
                "&:hover" => SelectorAtom::SelfState(SimpleState::Hover),
                "&:focus" => SelectorAtom::SelfState(SimpleState::Focus),
                "&:focus-visible" => SelectorAtom::SelfState(SimpleState::FocusVisible),
                "&:focus-within" => SelectorAtom::SelfState(SimpleState::FocusWithin),
                "&:active" => SelectorAtom::SelfState(SimpleState::Active),
                "&:disabled" => SelectorAtom::SelfState(SimpleState::Disabled),
                "&:checked" => SelectorAtom::SelfState(SimpleState::Checked),
                _ => SelectorAtom::Arbitrary(Arc::from(decoded)),
            };
            return Some(ParsedExtendedVariant::Atom(atom));
        }
    }

    None
}
