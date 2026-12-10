//! CSS selector formatting for Tailwind CSS v4 extended selector variants (`group-*`, `peer-*`,
//! structural, `*:*`, `**:*`, `has-*`, `not-*`, `in-*`, pseudo-elements, form states,
//! `aria-*`/`data-*`, `rtl`/`ltr`, and `@media`/`@starting-style` wrappers).

use crate::style::{
    px_from_le_bytes, AttrKind, AttrTarget, IssThemeMode, MediaPref, PseudoElement, SelectorAtom,
    SelectorChain, SimpleState, VariantKey,
};
use super::fmt_px;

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

/// Formats an ARIA or `data-*` attribute matcher (`[aria-expanded="true"]`, `[data-active]`, etc.).
pub fn format_attr_selector_css(kind: AttrKind, expr: &str) -> String {
    let pfx = kind.prefix();
    if let Some((k, v)) = expr.split_once('=') {
        let escaped = v.replace('"', "\\\"");
        format!(r#"[{pfx}{k}="{escaped}"]"#)
    } else {
        format!("[{pfx}{expr}]")
    }
}

fn push_attr_atom(
    kind: AttrKind,
    target: AttrTarget,
    expr: &str,
    name: &str,
    ancestor_prefixes: &mut Vec<String>,
    target_suffixes: &mut Vec<String>,
) {
    let attr = format_attr_selector_css(kind, expr);
    match target {
        AttrTarget::SelfNode => target_suffixes.push(attr),
        AttrTarget::NotSelf => target_suffixes.push(format!(":not({attr})")),
        AttrTarget::HasDescendant => target_suffixes.push(format!(":has({attr})")),
        AttrTarget::NotHasDescendant => target_suffixes.push(format!(":not(:has({attr}))")),
        AttrTarget::InAncestor => ancestor_prefixes.push(format!(":where({attr}) ")),
        AttrTarget::NotInAncestor => target_suffixes.push(format!(":not(:where({attr}) *)")),
        AttrTarget::Group => {
            let g = if name.is_empty() {
                String::from(".group")
            } else {
                format!(".group\\/{}", escape_css_class_ident(name))
            };
            ancestor_prefixes.push(format!(":where({g}){attr} "));
        }
        AttrTarget::NotGroup => {
            let g = if name.is_empty() {
                String::from(".group")
            } else {
                format!(".group\\/{}", escape_css_class_ident(name))
            };
            target_suffixes.push(format!(":not(:where({g}){attr} *)"));
        }
        AttrTarget::Peer => {
            let p = if name.is_empty() {
                String::from(".peer")
            } else {
                format!(".peer\\/{}", escape_css_class_ident(name))
            };
            ancestor_prefixes.push(format!(":where({p}){attr} ~ "));
        }
        AttrTarget::NotPeer => {
            let p = if name.is_empty() {
                String::from(".peer")
            } else {
                format!(".peer\\/{}", escape_css_class_ident(name))
            };
            target_suffixes.push(format!(":not(:where({p}){attr} ~ *)"));
        }
    }
}

/// Emits a valid CSS selector for a `(VariantKey, SelectorChain)` applied to `scope_selector` (e.g. `.n5`),
/// using [`IssThemeMode::System`] for `dark:*` variants.
pub fn format_selector_css(scope_selector: &str, key: VariantKey, chain: &SelectorChain) -> String {
    format_selector_css_with_theme_mode(scope_selector, key, chain, IssThemeMode::System)
}

/// Emits a valid CSS selector for a `(VariantKey, SelectorChain)` applied to `scope_selector`
/// using the specified [`IssThemeMode`] for `dark:*` variants.
pub fn format_selector_css_with_theme_mode(
    scope_selector: &str,
    key: VariantKey,
    chain: &SelectorChain,
    theme_mode: IssThemeMode,
) -> String {
    let mut ancestor_prefixes: Vec<String> = Vec::new();
    let mut self_suffixes: Vec<String> = Vec::new();
    let mut self_has_specificity = false;
    let mut child_combinators = String::new();
    let mut child_suffixes: Vec<String> = Vec::new();
    let mut pseudo: Option<PseudoElement> = None;

    if key.has_dark() {
        if let Some(dark_suffix) = theme_mode.to_css_selector_suffix() {
            self_suffixes.push(dark_suffix);
        }
    }
    if key.contains(VariantKey::HOVER) {
        self_suffixes.push(SimpleState::Hover.to_css_matcher());
        self_has_specificity = true;
    }
    if key.contains(VariantKey::ACTIVE) {
        self_suffixes.push(SimpleState::Active.to_css_matcher());
        self_has_specificity = true;
    }
    if key.contains(VariantKey::FOCUS) {
        self_suffixes.push(SimpleState::Focus.to_css_matcher());
        self_has_specificity = true;
    }
    if key.contains(VariantKey::FOCUS_VISIBLE) {
        self_suffixes.push(SimpleState::FocusVisible.to_css_matcher());
        self_has_specificity = true;
    }
    if key.contains(VariantKey::DISABLED) {
        self_suffixes.push(SimpleState::Disabled.to_css_matcher());
        self_has_specificity = true;
    }

    for atom in chain.iter() {
        let on_self = child_combinators.is_empty();
        let target_suffixes = if !on_self {
            &mut child_suffixes
        } else {
            &mut self_suffixes
        };
        let prev_self_len = target_suffixes.len();
        let prev_anc_len = ancestor_prefixes.len();
        let zero_spec_self_atom = matches!(
            atom,
            SelectorAtom::SelfState(SimpleState::Dark)
                | SelectorAtom::Media(MediaPref::Rtl | MediaPref::Ltr)
                | SelectorAtom::InState(_)
                | SelectorAtom::InArbitrary(_)
                | SelectorAtom::NotIn(_)
                | SelectorAtom::Attr {
                    target: AttrTarget::InAncestor | AttrTarget::NotInAncestor,
                    ..
                }
        ) || matches!(atom, SelectorAtom::NamedAttr { meta, .. } if {
            let (_, target, _, _) = SelectorAtom::named_attr_parts(meta, &[0u8; 33]);
            matches!(target, AttrTarget::InAncestor | AttrTarget::NotInAncestor)
        });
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
                ancestor_prefixes.push(format!(":where({g}){} ", state.to_css_matcher()));
            }
            SelectorAtom::GroupHas { state, name } => {
                let g = if name.is_empty() {
                    String::from(".group")
                } else {
                    format!(".group\\/{}", escape_css_class_ident(name.as_str()))
                };
                ancestor_prefixes.push(format!(":where({g}):has({}) ", state.to_css_matcher()));
            }
            SelectorAtom::GroupHasArbitrary { raw, name } => {
                let g = if name.is_empty() {
                    String::from(".group")
                } else {
                    format!(".group\\/{}", escape_css_class_ident(name.as_str()))
                };
                ancestor_prefixes.push(format!(":where({g}):has({}) ", raw.as_str()));
            }
            SelectorAtom::GroupNot { state, name } => {
                let g = if name.is_empty() {
                    String::from(".group")
                } else {
                    format!(".group\\/{}", escape_css_class_ident(name.as_str()))
                };
                ancestor_prefixes.push(format!(":where({g}):not({}) ", state.to_css_matcher()));
            }
            SelectorAtom::Peer { state, name } => {
                let p = if name.is_empty() {
                    String::from(".peer")
                } else {
                    format!(".peer\\/{}", escape_css_class_ident(name.as_str()))
                };
                ancestor_prefixes.push(format!(":where({p}){} ~ ", state.to_css_matcher()));
            }
            SelectorAtom::PeerHas { state, name } => {
                let p = if name.is_empty() {
                    String::from(".peer")
                } else {
                    format!(".peer\\/{}", escape_css_class_ident(name.as_str()))
                };
                ancestor_prefixes.push(format!(":where({p}):has({}) ~ ", state.to_css_matcher()));
            }
            SelectorAtom::PeerHasArbitrary { raw, name } => {
                let p = if name.is_empty() {
                    String::from(".peer")
                } else {
                    format!(".peer\\/{}", escape_css_class_ident(name.as_str()))
                };
                ancestor_prefixes.push(format!(":where({p}):has({}) ~ ", raw.as_str()));
            }
            SelectorAtom::PeerNot { state, name } => {
                let p = if name.is_empty() {
                    String::from(".peer")
                } else {
                    format!(".peer\\/{}", escape_css_class_ident(name.as_str()))
                };
                ancestor_prefixes.push(format!(":where({p}):not({}) ~ ", state.to_css_matcher()));
            }
            SelectorAtom::DirectChild => {
                for cs in child_suffixes.drain(..) {
                    child_combinators.push_str(&cs);
                }
                child_combinators.push_str(" > *");
            }
            SelectorAtom::AllDescendants => {
                for cs in child_suffixes.drain(..) {
                    child_combinators.push_str(&cs);
                }
                child_combinators.push_str(" *");
            }
            SelectorAtom::SelfState(SimpleState::Dark) => {
                if let Some(dark_suffix) = theme_mode.to_css_selector_suffix() {
                    target_suffixes.push(dark_suffix);
                }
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
            SelectorAtom::Pseudo(p) => {
                pseudo = Some(p);
            }
            SelectorAtom::Attr { kind, target, expr } => {
                push_attr_atom(
                    kind,
                    target,
                    expr.as_str(),
                    "",
                    &mut ancestor_prefixes,
                    target_suffixes,
                );
            }
            SelectorAtom::NamedAttr { meta, buf } => {
                let (kind, target, expr, name) = SelectorAtom::named_attr_parts(meta, &buf);
                push_attr_atom(
                    kind,
                    target,
                    expr,
                    name,
                    &mut ancestor_prefixes,
                    target_suffixes,
                );
            }
            SelectorAtom::Media(MediaPref::Rtl) => {
                target_suffixes.push(String::from(":where(:dir(rtl), [dir=\"rtl\"], [dir=\"rtl\"] *)"));
            }
            SelectorAtom::Media(MediaPref::Ltr) => {
                target_suffixes.push(String::from(":where(:dir(ltr), [dir=\"ltr\"], [dir=\"ltr\"] *)"));
            }
            SelectorAtom::Media(_)
            | SelectorAtom::ViewportMin(_)
            | SelectorAtom::ViewportMax(_)
            | SelectorAtom::ContainerMin { .. }
            | SelectorAtom::ContainerMax { .. } => {
                // Emitted as wrapping `@media (...)` / `@container (...)` / `@starting-style` block by `to_css_rules`.
            }
            SelectorAtom::Arbitrary(raw) => {
                let s = raw.as_str().trim();
                if let Some(after) = s.strip_prefix('&') {
                    if after.starts_with('>') || after.starts_with(' ') || after.starts_with('~') || after.starts_with('+') {
                        for cs in child_suffixes.drain(..) {
                            child_combinators.push_str(&cs);
                        }
                        if after.starts_with(' ') {
                            child_combinators.push_str(after);
                        } else {
                            child_combinators.push(' ');
                            child_combinators.push_str(after);
                        }
                    } else {
                        target_suffixes.push(after.to_owned());
                    }
                } else {
                    target_suffixes.push(s.to_owned());
                }
            }
        }
        if on_self
            && !zero_spec_self_atom
            && (self_suffixes.len() > prev_self_len || ancestor_prefixes.len() > prev_anc_len)
        {
            self_has_specificity = true;
        }
    }

    let mut base = String::new();
    for p in &ancestor_prefixes {
        base.push_str(p);
    }
    if !child_combinators.is_empty() {
        let _ = self_has_specificity;
        // Tailwind CSS v4 emits `*:` as `:is(& > *)` and `**:` as `:is(& *)` (specificity
        // `(0,1,0)`, matching unprefixed utilities instead of zero-specificity `:where(...)`).
        base.push_str(":is(");
        base.push_str(scope_selector);
        for s in &self_suffixes {
            base.push_str(s);
        }
        base.push_str(&child_combinators);
        base.push(')');
        for cs in &child_suffixes {
            base.push_str(cs);
        }
    } else {
        base.push_str(scope_selector);
        for s in &self_suffixes {
            base.push_str(s);
        }
    }

    match pseudo {
        Some(PseudoElement::Marker) => format!("{base}::marker, {base} *::marker"),
        Some(PseudoElement::Selection) => format!("{base}::selection, {base} *::selection"),
        Some(p) => format!("{base}{}", p.to_css_pseudo()),
        None => base,
    }
}

/// Collects any `@media` / `@container` / `@starting-style` wrappers declared in `(key, chain, theme_mode)`.
pub fn collect_at_rules(
    key: VariantKey,
    chain: &SelectorChain,
    theme_mode: IssThemeMode,
) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(min_px) = key.min_width_px() {
        out.push(format!("@media (width >= {})", fmt_px(min_px)));
    }
    if (key.has_dark() || chain.contains_self_dark()) && matches!(theme_mode, IssThemeMode::System) {
        out.push(String::from("@media (prefers-color-scheme: dark)"));
    }
    for atom in chain.iter() {
        match atom {
            SelectorAtom::Media(m) => {
                if let Some(r) = m.to_at_rule() {
                    out.push(String::from(r));
                }
            }
            SelectorAtom::ViewportMin(px_le) => {
                out.push(format!("@media (width >= {})", fmt_px(px_from_le_bytes(px_le))));
            }
            SelectorAtom::ViewportMax(px_le) => {
                out.push(format!("@media (width < {})", fmt_px(px_from_le_bytes(px_le))));
            }
            SelectorAtom::ContainerMin { px_le, name } => {
                let w = fmt_px(px_from_le_bytes(px_le));
                if name.is_empty() {
                    out.push(format!("@container (width >= {w})"));
                } else {
                    out.push(format!("@container {} (width >= {w})", name.as_str()));
                }
            }
            SelectorAtom::ContainerMax { px_le, name } => {
                let w = fmt_px(px_from_le_bytes(px_le));
                if name.is_empty() {
                    out.push(format!("@container (width < {w})"));
                } else {
                    out.push(format!("@container {} (width < {w})", name.as_str()));
                }
            }
            _ => {}
        }
    }
    out
}
