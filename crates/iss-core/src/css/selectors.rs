//! CSS selector formatting for Tailwind CSS v4 extended selector variants (`group-*`, `peer-*`,
//! structural `first`/`last`/`only`/`odd`/`even`/`nth-*`/`empty`, `*:*`, `**:*`, `has-*`, `not-*`, `in-*`).

use crate::style::{SelectorAtom, SelectorChain, SimpleState, VariantKey};

/// Escapes non-ident characters (such as `/`) for CSS class selectors (e.g. `.group\/card`).
pub fn escape_css_class_ident(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else {
            out.push('\\');
            out.push(ch);
        }
    }
    out
}

/// Emits a valid CSS selector for a `(VariantKey, SelectorChain)` applied to `scope_selector` (e.g. `.n5`).
pub fn format_selector_css(scope_selector: &str, key: VariantKey, chain: &SelectorChain) -> String {
    let mut ancestor_prefixes: Vec<String> = Vec::new();
    let mut self_suffixes: Vec<String> = Vec::new();
    let mut child_combinator: Option<&'static str> = None;
    let mut child_suffixes: Vec<String> = Vec::new();

    if key.contains(VariantKey::HOVER) {
        self_suffixes.push(SimpleState::Hover.to_css_matcher());
    }
    if key.contains(VariantKey::ACTIVE) {
        self_suffixes.push(SimpleState::Active.to_css_matcher());
    }
    if key.contains(VariantKey::FOCUS) {
        self_suffixes.push(SimpleState::Focus.to_css_matcher());
    }
    if key.contains(VariantKey::FOCUS_VISIBLE) {
        self_suffixes.push(SimpleState::FocusVisible.to_css_matcher());
    }
    if key.contains(VariantKey::DISABLED) {
        self_suffixes.push(SimpleState::Disabled.to_css_matcher());
    }

    for atom in chain.iter() {
        let target_suffixes = if child_combinator.is_some() {
            &mut child_suffixes
        } else {
            &mut self_suffixes
        };
        match atom {
            SelectorAtom::Structural(st) => {
                target_suffixes.push(st.to_css_matcher());
            }
            SelectorAtom::NthChild(ab) => {
                target_suffixes.push(format!(":nth-child({})", ab.to_css()));
            }
            SelectorAtom::NthLastChild(ab) => {
                target_suffixes.push(format!(":nth-last-child({})", ab.to_css()));
            }
            SelectorAtom::NthOfType(ab) => {
                target_suffixes.push(format!(":nth-of-type({})", ab.to_css()));
            }
            SelectorAtom::NthLastOfType(ab) => {
                target_suffixes.push(format!(":nth-last-of-type({})", ab.to_css()));
            }
            SelectorAtom::Group { state, name } => {
                let g = if name.is_empty() {
                    String::from(".group")
                } else {
                    format!(".group\\/{}", escape_css_class_ident(name.as_str()))
                };
                ancestor_prefixes.push(format!("{g}{} ", state.to_css_matcher()));
            }
            SelectorAtom::GroupHas { state, name } => {
                let g = if name.is_empty() {
                    String::from(".group")
                } else {
                    format!(".group\\/{}", escape_css_class_ident(name.as_str()))
                };
                ancestor_prefixes.push(format!("{g}:has({}) ", state.to_css_matcher()));
            }
            SelectorAtom::GroupHasArbitrary { raw, name } => {
                let g = if name.is_empty() {
                    String::from(".group")
                } else {
                    format!(".group\\/{}", escape_css_class_ident(name.as_str()))
                };
                ancestor_prefixes.push(format!("{g}:has({}) ", raw.as_str()));
            }
            SelectorAtom::GroupNot { state, name } => {
                let g = if name.is_empty() {
                    String::from(".group")
                } else {
                    format!(".group\\/{}", escape_css_class_ident(name.as_str()))
                };
                ancestor_prefixes.push(format!("{g}:not({}) ", state.to_css_matcher()));
            }
            SelectorAtom::Peer { state, name } => {
                let p = if name.is_empty() {
                    String::from(".peer")
                } else {
                    format!(".peer\\/{}", escape_css_class_ident(name.as_str()))
                };
                ancestor_prefixes.push(format!("{p}{} ~ ", state.to_css_matcher()));
            }
            SelectorAtom::PeerHas { state, name } => {
                let p = if name.is_empty() {
                    String::from(".peer")
                } else {
                    format!(".peer\\/{}", escape_css_class_ident(name.as_str()))
                };
                ancestor_prefixes.push(format!("{p}:has({}) ~ ", state.to_css_matcher()));
            }
            SelectorAtom::PeerHasArbitrary { raw, name } => {
                let p = if name.is_empty() {
                    String::from(".peer")
                } else {
                    format!(".peer\\/{}", escape_css_class_ident(name.as_str()))
                };
                ancestor_prefixes.push(format!("{p}:has({}) ~ ", raw.as_str()));
            }
            SelectorAtom::PeerNot { state, name } => {
                let p = if name.is_empty() {
                    String::from(".peer")
                } else {
                    format!(".peer\\/{}", escape_css_class_ident(name.as_str()))
                };
                ancestor_prefixes.push(format!("{p}:not({}) ~ ", state.to_css_matcher()));
            }
            SelectorAtom::DirectChild => {
                child_combinator = Some(" > *");
            }
            SelectorAtom::AllDescendants => {
                child_combinator = Some(" *");
            }
            SelectorAtom::SelfState(st) => {
                target_suffixes.push(st.to_css_matcher());
            }
            SelectorAtom::NotState(st) => {
                target_suffixes.push(format!(":not({})", st.to_css_matcher()));
            }
            SelectorAtom::NotGroup { state, name } => {
                let g = if name.is_empty() {
                    String::from(".group")
                } else {
                    format!(".group\\/{}", escape_css_class_ident(name.as_str()))
                };
                target_suffixes.push(format!(":not(:where({g}){} *)", state.to_css_matcher()));
            }
            SelectorAtom::NotPeer { state, name } => {
                let p = if name.is_empty() {
                    String::from(".peer")
                } else {
                    format!(".peer\\/{}", escape_css_class_ident(name.as_str()))
                };
                target_suffixes.push(format!(":not(:where({p}){} ~ *)", state.to_css_matcher()));
            }
            SelectorAtom::NotIn(st) => {
                target_suffixes.push(format!(":not(:where({}) *)", st.to_css_matcher()));
            }
            SelectorAtom::NotNthChild(ab) => {
                target_suffixes.push(format!(":not(:nth-child({}))", ab.to_css()));
            }
            SelectorAtom::NotNthLastChild(ab) => {
                target_suffixes.push(format!(":not(:nth-last-child({}))", ab.to_css()));
            }
            SelectorAtom::NotNthOfType(ab) => {
                target_suffixes.push(format!(":not(:nth-of-type({}))", ab.to_css()));
            }
            SelectorAtom::NotNthLastOfType(ab) => {
                target_suffixes.push(format!(":not(:nth-last-of-type({}))", ab.to_css()));
            }
            SelectorAtom::NotHas(st) => {
                target_suffixes.push(format!(":not(:has({}))", st.to_css_matcher()));
            }
            SelectorAtom::NotArbitrary(raw) => {
                target_suffixes.push(format!(":not({})", raw.as_str()));
            }
            SelectorAtom::HasState(st) => {
                target_suffixes.push(format!(":has({})", st.to_css_matcher()));
            }
            SelectorAtom::HasArbitrary(raw) => {
                target_suffixes.push(format!(":has({})", raw.as_str()));
            }
            SelectorAtom::InState(st) => {
                ancestor_prefixes.push(format!(":where({}) ", st.to_css_matcher()));
            }
            SelectorAtom::InArbitrary(raw) => {
                ancestor_prefixes.push(format!(":where({}) ", raw.as_str()));
            }
        }
    }

    let mut out = String::new();
    for p in &ancestor_prefixes {
        out.push_str(p);
    }
    if let Some(comb) = child_combinator {
        // Use `:where(...)` around the parent combinator so child utilities beat parent `*:`/`**:`
        // defaults in standard CSS cascade order matching Tailwind CSS v4.
        out.push_str(":where(");
        out.push_str(scope_selector);
        for s in &self_suffixes {
            out.push_str(s);
        }
        out.push(')');
        out.push_str(comb);
        for cs in &child_suffixes {
            out.push_str(cs);
        }
    } else {
        out.push_str(scope_selector);
        for s in &self_suffixes {
            out.push_str(s);
        }
    }
    out
}
