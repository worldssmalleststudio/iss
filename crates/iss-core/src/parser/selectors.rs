//! Strict Tailwind CSS v4 parser for `group`/`peer` markers and extended selector variant prefixes
//! (`group-*`, `peer-*`, structural `first`/`last`/`only`/`odd`/`even`/`nth-*`/`empty`, `*`, `**`,
//! `has-*`, `not-*`, `in-*`, pseudo-elements, standalone form states, `aria-*`/`data-*`, `rtl`/`ltr`,
//! and media preferences).

use crate::style::{
    px_to_le_bytes, AnPlusB, AttrKind, AttrTarget, Breakpoint, ContainerBreakpoint, InlineStr,
    MediaPref, PseudoElement, SelectorAtom, SelectorMarkers, SimpleState,
};

fn is_valid_ident(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 24
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Parses marker-only utility tokens (`group`, `group/<name>`, `peer`, `peer/<name>`).
/// Container query tokens (`@container`, `@container/<name>`, `@container-normal`) are parsed
/// as regular [`StyleOp::ContainerType`] declarations so conditional and `!important` overrides
/// participate in the unified cascade.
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

fn canonicalize_attr_expr(raw: &str) -> Option<String> {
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
        Some(format!("{key}={val_decoded}"))
    } else {
        if !inner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return None;
        }
        Some(inner.to_owned())
    }
}

/// Parses `aria-*` / `aria-[...]` or `data-*` / `data-[...]` suffix into `(AttrKind, canonical_expr)`.
fn parse_attr_predicate(cond: &str) -> Option<(AttrKind, String)> {
    if let Some(rest) = cond.strip_prefix("aria-") {
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let expr = canonicalize_attr_expr(inner)?;
            return Some((AttrKind::Aria, expr));
        }
        let expr = match rest {
            "busy" => "busy=true",
            "checked" => "checked=true",
            "disabled" => "disabled=true",
            "expanded" => "expanded=true",
            "hidden" => "hidden=true",
            "invalid" => "invalid=true",
            "pressed" => "pressed=true",
            "readonly" => "readonly=true",
            "required" => "required=true",
            "selected" => "selected=true",
            _ => return None,
        };
        return Some((AttrKind::Aria, String::from(expr)));
    }
    if let Some(rest) = cond.strip_prefix("data-") {
        if let Some(inner) = rest.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let expr = canonicalize_attr_expr(inner)?;
            return Some((AttrKind::Data, expr));
        }
        if !rest.is_empty()
            && rest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Some((AttrKind::Data, rest.to_owned()));
        }
        return None;
    }
    None
}

fn make_attr_atom(
    kind: AttrKind,
    target: AttrTarget,
    expr: &str,
    name: InlineStr<24>,
) -> Option<SelectorAtom> {
    if name.is_empty() {
        if expr.len() > 28 {
            return None;
        }
        Some(SelectorAtom::Attr {
            kind,
            target,
            expr: InlineStr::<28>::from_str(expr),
        })
    } else {
        let name_str = name.as_str();
        if expr.len() > SelectorAtom::NAMED_ATTR_MAX_EXPR
            || name_str.len() > SelectorAtom::NAMED_ATTR_MAX_NAME
            || expr.len() + name_str.len() > SelectorAtom::NAMED_ATTR_BUF_CAP
        {
            return None;
        }
        Some(SelectorAtom::named_attr(kind, target, expr, name_str))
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

/// Parses any Tailwind CSS v4 extended selector variant prefix (without trailing `:`).
pub(super) fn parse_extended_variant_prefix(prefix: &str) -> Option<SelectorAtom> {
    if let Some(p) = PseudoElement::from_name(prefix) {
        return Some(SelectorAtom::Pseudo(p));
    }
    if let Some(m) = MediaPref::from_name(prefix) {
        return Some(SelectorAtom::Media(m));
    }

    match prefix {
        "max-sm" => return Some(SelectorAtom::ViewportMax(px_to_le_bytes(Breakpoint::SM_PX))),
        "max-md" => return Some(SelectorAtom::ViewportMax(px_to_le_bytes(Breakpoint::MD_PX))),
        "max-lg" => return Some(SelectorAtom::ViewportMax(px_to_le_bytes(Breakpoint::LG_PX))),
        "max-xl" => return Some(SelectorAtom::ViewportMax(px_to_le_bytes(Breakpoint::XL_PX))),
        "max-2xl" => return Some(SelectorAtom::ViewportMax(px_to_le_bytes(Breakpoint::XXL_PX))),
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
        // Standalone form & interactive pseudo-classes (Tailwind CSS v4)
        "focus-within" => return Some(SelectorAtom::SelfState(SimpleState::FocusWithin)),
        "checked" => return Some(SelectorAtom::SelfState(SimpleState::Checked)),
        "indeterminate" => return Some(SelectorAtom::SelfState(SimpleState::Indeterminate)),
        "default" => return Some(SelectorAtom::SelfState(SimpleState::Default)),
        "required" => return Some(SelectorAtom::SelfState(SimpleState::Required)),
        "valid" => return Some(SelectorAtom::SelfState(SimpleState::Valid)),
        "invalid" => return Some(SelectorAtom::SelfState(SimpleState::Invalid)),
        "in-range" => return Some(SelectorAtom::SelfState(SimpleState::InRange)),
        "out-of-range" => return Some(SelectorAtom::SelfState(SimpleState::OutOfRange)),
        "placeholder-shown" => return Some(SelectorAtom::SelfState(SimpleState::PlaceholderShown)),
        "autofill" => return Some(SelectorAtom::SelfState(SimpleState::Autofill)),
        "read-only" => return Some(SelectorAtom::SelfState(SimpleState::ReadOnly)),
        "open" => return Some(SelectorAtom::SelfState(SimpleState::Open)),
        "inert" => return Some(SelectorAtom::SelfState(SimpleState::Inert)),
        "visited" => return Some(SelectorAtom::SelfState(SimpleState::Visited)),
        "target" => return Some(SelectorAtom::SelfState(SimpleState::Target)),
        "enabled" => return Some(SelectorAtom::SelfState(SimpleState::Enabled)),
        _ => {}
    }

    // Arbitrary viewport breakpoints (`min-[320px]:`, `max-[600px]:`, `min-[30rem]:`, `max-[40em]:`)
    if let Some(rest) = prefix.strip_prefix("min-") {
        if let Some(px) = parse_query_length_px(rest) {
            return Some(SelectorAtom::ViewportMin(px_to_le_bytes(px)));
        }
    }
    if let Some(rest) = prefix.strip_prefix("max-") {
        if let Some(px) = parse_query_length_px(rest) {
            return Some(SelectorAtom::ViewportMax(px_to_le_bytes(px)));
        }
    }

    // Container query variants (`@3xs:`..`@7xl:`, `@max-3xs:`..`@max-7xl:`,
    // `@min-[...]:`, `@max-[...]:`, and named `/<name>` forms).
    if let Some(rest) = prefix.strip_prefix('@') {
        let (cond, name) = split_named_suffix(rest)?;
        if let Some(inner) = cond.strip_prefix("min-") {
            if let Some(px) = parse_query_length_px(inner) {
                return Some(SelectorAtom::ContainerMin {
                    px_le: px_to_le_bytes(px),
                    name,
                });
            }
            return None;
        }
        if let Some(inner) = cond.strip_prefix("max-") {
            if let Some(px) = parse_query_length_px(inner) {
                return Some(SelectorAtom::ContainerMax {
                    px_le: px_to_le_bytes(px),
                    name,
                });
            }
            if let Some(cb) = ContainerBreakpoint::from_name(inner) {
                return Some(SelectorAtom::ContainerMax {
                    px_le: px_to_le_bytes(cb.px()),
                    name,
                });
            }
            return None;
        }
        if let Some(cb) = ContainerBreakpoint::from_name(cond) {
            return Some(SelectorAtom::ContainerMin {
                px_le: px_to_le_bytes(cb.px()),
                name,
            });
        }
        return None;
    }

    // Standalone `aria-*` / `aria-[...]` / `data-*` / `data-[...]`
    if let Some((kind, expr)) = parse_attr_predicate(prefix) {
        return make_attr_atom(kind, AttrTarget::SelfNode, &expr, InlineStr::EMPTY);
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
        if let Some((kind, expr)) = parse_attr_predicate(cond) {
            return make_attr_atom(kind, AttrTarget::Group, &expr, name);
        }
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
            if let Some((kind, expr)) = parse_attr_predicate(not_rest) {
                return make_attr_atom(kind, AttrTarget::NotGroup, &expr, name);
            }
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
        if let Some((kind, expr)) = parse_attr_predicate(cond) {
            return make_attr_atom(kind, AttrTarget::Peer, &expr, name);
        }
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
            if let Some((kind, expr)) = parse_attr_predicate(not_rest) {
                return make_attr_atom(kind, AttrTarget::NotPeer, &expr, name);
            }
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
        if let Some((kind, expr)) = parse_attr_predicate(rest) {
            return make_attr_atom(kind, AttrTarget::NotSelf, &expr, InlineStr::EMPTY);
        }
        if let Some(grp_rest) = rest.strip_prefix("group-") {
            let (cond, name) = split_named_suffix(grp_rest)?;
            if let Some((kind, expr)) = parse_attr_predicate(cond) {
                return make_attr_atom(kind, AttrTarget::NotGroup, &expr, name);
            }
            if let Some(st) = SimpleState::from_name(cond) {
                return Some(SelectorAtom::NotGroup { state: st, name });
            }
            return None;
        }
        if let Some(peer_rest) = rest.strip_prefix("peer-") {
            let (cond, name) = split_named_suffix(peer_rest)?;
            if let Some((kind, expr)) = parse_attr_predicate(cond) {
                return make_attr_atom(kind, AttrTarget::NotPeer, &expr, name);
            }
            if let Some(st) = SimpleState::from_name(cond) {
                return Some(SelectorAtom::NotPeer { state: st, name });
            }
            return None;
        }
        if let Some(in_rest) = rest.strip_prefix("in-") {
            if let Some((kind, expr)) = parse_attr_predicate(in_rest) {
                return make_attr_atom(kind, AttrTarget::NotInAncestor, &expr, InlineStr::EMPTY);
            }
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
            if let Some((kind, expr)) = parse_attr_predicate(has_rest) {
                return make_attr_atom(kind, AttrTarget::NotHasDescendant, &expr, InlineStr::EMPTY);
            }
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
        if let Some((kind, expr)) = parse_attr_predicate(rest) {
            return make_attr_atom(kind, AttrTarget::HasDescendant, &expr, InlineStr::EMPTY);
        }
        if let Some(raw) = parse_arbitrary_bracket(rest) {
            return Some(SelectorAtom::HasArbitrary(raw));
        }
        if let Some(st) = SimpleState::from_name(rest) {
            return Some(SelectorAtom::HasState(st));
        }
        return None;
    }

    if let Some(rest) = prefix.strip_prefix("in-") {
        if let Some((kind, expr)) = parse_attr_predicate(rest) {
            return make_attr_atom(kind, AttrTarget::InAncestor, &expr, InlineStr::EMPTY);
        }
        if let Some(raw) = parse_arbitrary_bracket(rest) {
            return Some(SelectorAtom::InArbitrary(raw));
        }
        if let Some(st) = SimpleState::from_name(rest) {
            return Some(SelectorAtom::InState(st));
        }
        return None;
    }

    // Arbitrary Tailwind CSS v4 selector variants (`[&>p]:`, `[&>p_code]:`, `[&_svg]:`,
    // `[&::-webkit-search-cancel-button]:`, `[&:hover]:`, `[&[data-open]]:`, etc.)
    if let Some(inner) = prefix.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let trimmed = inner.trim();
        if !trimmed.is_empty() && trimmed.contains('&') {
            let decoded = trimmed.replace('_', " ");
            match decoded.as_str() {
                "&>*" | "& > *" => return Some(SelectorAtom::DirectChild),
                "& *" => return Some(SelectorAtom::AllDescendants),
                "&:hover" => return Some(SelectorAtom::SelfState(SimpleState::Hover)),
                "&:focus" => return Some(SelectorAtom::SelfState(SimpleState::Focus)),
                "&:focus-visible" => return Some(SelectorAtom::SelfState(SimpleState::FocusVisible)),
                "&:focus-within" => return Some(SelectorAtom::SelfState(SimpleState::FocusWithin)),
                "&:active" => return Some(SelectorAtom::SelfState(SimpleState::Active)),
                "&:disabled" => return Some(SelectorAtom::SelfState(SimpleState::Disabled)),
                "&:checked" => return Some(SelectorAtom::SelfState(SimpleState::Checked)),
                _ => {}
            }
            if decoded.len() <= 32 {
                return Some(SelectorAtom::Arbitrary(InlineStr::<32>::from_str(&decoded)));
            }
        }
    }

    None
}
