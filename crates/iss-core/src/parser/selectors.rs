//! Strict Tailwind CSS v4 parser for `group`/`peer` markers and extended selector variant prefixes
//! (`group-*`, `peer-*`, structural `first`/`last`/`only`/`odd`/`even`/`nth-*`/`empty`, `*`, `**`,
//! `has-*`, `not-*`, and `in-*`).

use crate::style::{AnPlusB, InlineStr, SelectorAtom, SelectorMarkers, SimpleState};

fn is_valid_ident(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 24
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Parses marker-only utility tokens (`group`, `group/<name>`, `peer`, `peer/<name>`).
pub(super) fn try_apply_selector_marker(markers: &mut SelectorMarkers, token: &str) -> bool {
    if token == "group" {
        markers.add_group();
        return true;
    }
    if token == "peer" {
        markers.add_peer();
        return true;
    }
    if let Some(name) = token.strip_prefix("group/") {
        if is_valid_ident(name) {
            markers.add_group_name(name);
            return true;
        }
    }
    if let Some(name) = token.strip_prefix("peer/") {
        if is_valid_ident(name) {
            markers.add_peer_name(name);
            return true;
        }
    }
    false
}

fn split_named_suffix(rest: &str) -> Option<(&str, InlineStr<24>)> {
    // Only split on `/` outside `[...]` brackets.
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
        Some((head, InlineStr::<24>::from_str(name)))
    } else {
        Some((rest, InlineStr::EMPTY))
    }
}

fn parse_arbitrary_bracket(s: &str) -> Option<InlineStr<24>> {
    let inner = s.strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.is_empty() || inner.len() > 24 {
        return None;
    }
    // Tailwind uses `_` for spaces inside arbitrary selectors.
    let decoded = inner.replace('_', " ");
    Some(InlineStr::<24>::from_str(&decoded))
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

/// Parses any Tailwind CSS v4 extended selector variant prefix (without trailing `:`).
pub(super) fn parse_extended_variant_prefix(prefix: &str) -> Option<SelectorAtom> {
    match prefix {
        "*" => return Some(SelectorAtom::DirectChild),
        "**" => return Some(SelectorAtom::AllDescendants),
        "first" => return Some(SelectorAtom::Structural(SimpleState::First)),
        "last" => return Some(SelectorAtom::Structural(SimpleState::Last)),
        "only" => return Some(SelectorAtom::Structural(SimpleState::Only)),
        "odd" => return Some(SelectorAtom::Structural(SimpleState::Odd)),
        "even" => return Some(SelectorAtom::Structural(SimpleState::Even)),
        "first-of-type" => return Some(SelectorAtom::Structural(SimpleState::FirstOfType)),
        "last-of-type" => return Some(SelectorAtom::Structural(SimpleState::LastOfType)),
        "only-of-type" => return Some(SelectorAtom::Structural(SimpleState::OnlyOfType)),
        "empty" => return Some(SelectorAtom::Structural(SimpleState::Empty)),
        _ => {}
    }

    if let Some(rest) = prefix.strip_prefix("nth-last-of-type-") {
        return parse_nth_arg(rest).map(SelectorAtom::NthLastOfType);
    }
    if let Some(rest) = prefix.strip_prefix("nth-of-type-") {
        return parse_nth_arg(rest).map(SelectorAtom::NthOfType);
    }
    if let Some(rest) = prefix.strip_prefix("nth-last-") {
        return parse_nth_arg(rest).map(SelectorAtom::NthLastChild);
    }
    if let Some(rest) = prefix.strip_prefix("nth-") {
        return parse_nth_arg(rest).map(SelectorAtom::NthChild);
    }

    if let Some(rest) = prefix.strip_prefix("group-") {
        let (cond, name) = split_named_suffix(rest)?;
        if let Some(has_rest) = cond.strip_prefix("has-") {
            if let Some(raw) = parse_arbitrary_bracket(has_rest) {
                if raw.as_str().len() <= 16 && name.as_str().len() <= 16 {
                    return Some(SelectorAtom::GroupHasArbitrary {
                        raw: InlineStr::<16>::from_str(raw.as_str()),
                        name: InlineStr::<16>::from_str(name.as_str()),
                    });
                }
                return None;
            }
            if let Some(st) = SimpleState::from_name(has_rest) {
                return Some(SelectorAtom::GroupHas { state: st, name });
            }
            return None;
        }
        if let Some(not_rest) = cond.strip_prefix("not-") {
            if let Some(st) = SimpleState::from_name(not_rest) {
                return Some(SelectorAtom::GroupNot { state: st, name });
            }
            return None;
        }
        if let Some(st) = SimpleState::from_name(cond) {
            return Some(SelectorAtom::Group { state: st, name });
        }
        return None;
    }

    if let Some(rest) = prefix.strip_prefix("peer-") {
        let (cond, name) = split_named_suffix(rest)?;
        if let Some(has_rest) = cond.strip_prefix("has-") {
            if let Some(raw) = parse_arbitrary_bracket(has_rest) {
                if raw.as_str().len() <= 16 && name.as_str().len() <= 16 {
                    return Some(SelectorAtom::PeerHasArbitrary {
                        raw: InlineStr::<16>::from_str(raw.as_str()),
                        name: InlineStr::<16>::from_str(name.as_str()),
                    });
                }
                return None;
            }
            if let Some(st) = SimpleState::from_name(has_rest) {
                return Some(SelectorAtom::PeerHas { state: st, name });
            }
            return None;
        }
        if let Some(not_rest) = cond.strip_prefix("not-") {
            if let Some(st) = SimpleState::from_name(not_rest) {
                return Some(SelectorAtom::PeerNot { state: st, name });
            }
            return None;
        }
        if let Some(st) = SimpleState::from_name(cond) {
            return Some(SelectorAtom::Peer { state: st, name });
        }
        return None;
    }

    if let Some(rest) = prefix.strip_prefix("not-") {
        if let Some(grp_rest) = rest.strip_prefix("group-") {
            let (cond, name) = split_named_suffix(grp_rest)?;
            if let Some(st) = SimpleState::from_name(cond) {
                return Some(SelectorAtom::NotGroup { state: st, name });
            }
            return None;
        }
        if let Some(peer_rest) = rest.strip_prefix("peer-") {
            let (cond, name) = split_named_suffix(peer_rest)?;
            if let Some(st) = SimpleState::from_name(cond) {
                return Some(SelectorAtom::NotPeer { state: st, name });
            }
            return None;
        }
        if let Some(in_rest) = rest.strip_prefix("in-") {
            if let Some(st) = SimpleState::from_name(in_rest) {
                return Some(SelectorAtom::NotIn(st));
            }
            return None;
        }
        if let Some(nth_last_ot) = rest.strip_prefix("nth-last-of-type-") {
            return parse_nth_arg(nth_last_ot).map(SelectorAtom::NotNthLastOfType);
        }
        if let Some(nth_ot) = rest.strip_prefix("nth-of-type-") {
            return parse_nth_arg(nth_ot).map(SelectorAtom::NotNthOfType);
        }
        if let Some(nth_last) = rest.strip_prefix("nth-last-") {
            return parse_nth_arg(nth_last).map(SelectorAtom::NotNthLastChild);
        }
        if let Some(nth) = rest.strip_prefix("nth-") {
            return parse_nth_arg(nth).map(SelectorAtom::NotNthChild);
        }
        if let Some(has_rest) = rest.strip_prefix("has-") {
            if let Some(st) = SimpleState::from_name(has_rest) {
                return Some(SelectorAtom::NotHas(st));
            }
            return None;
        }
        if let Some(sup_rest) = rest.strip_prefix("supports-") {
            return parse_arbitrary_bracket(sup_rest).map(SelectorAtom::NotArbitrary);
        }
        if let Some(raw) = parse_arbitrary_bracket(rest) {
            return Some(SelectorAtom::NotArbitrary(raw));
        }
        if let Some(st) = SimpleState::from_name(rest) {
            return Some(SelectorAtom::NotState(st));
        }
        return None;
    }

    if let Some(rest) = prefix.strip_prefix("has-") {
        if let Some(raw) = parse_arbitrary_bracket(rest) {
            return Some(SelectorAtom::HasArbitrary(raw));
        }
        if let Some(st) = SimpleState::from_name(rest) {
            return Some(SelectorAtom::HasState(st));
        }
        return None;
    }

    if let Some(rest) = prefix.strip_prefix("in-") {
        if let Some(raw) = parse_arbitrary_bracket(rest) {
            return Some(SelectorAtom::InArbitrary(raw));
        }
        if let Some(st) = SimpleState::from_name(rest) {
            return Some(SelectorAtom::InState(st));
        }
        return None;
    }

    None
}
