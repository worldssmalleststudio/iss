//! Live Tailwind CSS v4 theme-variable resolution (`resolve_theme`, `resolve_theme_stack`,
//! fused single-pass `resolve_theme_and_viewport`) routed through the single unified
//! [`evaluate`](super::resolve::evaluate) engine.

use crate::theme::IssTheme;
use super::*;

impl<'a> StyleRef<'a> {
    /// Compatibility accessor returning all out-of-line theme-variable bindings attached to this
    /// style reconstructed from the unified `Decl` stream. Prefer `decls()` + `theme_vars()` on hot paths.
    pub fn theme_bindings(&self) -> Vec<ThemeVarBinding> {
        let chains = self.chains();
        let themes = self.theme_vars();
        self.decls()
            .iter()
            .filter(|d| d.theme_idx != 0)
            .filter_map(|d| {
                let payload = themes.get((d.theme_idx - 1) as usize)?;
                let chain = if d.chain_idx == 0 {
                    SelectorChain::EMPTY
                } else {
                    chains
                        .get((d.chain_idx - 1) as usize)
                        .copied()
                        .unwrap_or(SelectorChain::EMPTY)
                };
                Some(payload.to_binding(d.key, chain))
            })
            .collect()
    }

    /// Fast O(1) check returning `true` only when this style carries unresolved theme-variable tokens.
    #[inline]
    pub fn has_theme_tokens(&self) -> bool {
        self.features().contains(FeatureFlags::HAS_THEME_TOKENS)
    }

    /// Resolves all theme-variable bindings (`(--var)`, `(--var)/alpha`, `[var(--var, fallback)]`)
    /// against `theme` in exact canonical [`CascadeKey`] order.
    #[inline]
    pub fn resolve_theme(&self, theme: &IssTheme) -> IssStyle {
        self.resolve_theme_stack(&[theme])
    }

    /// Resolves all theme-variable bindings against an ordered inheritance stack of themes
    /// (outermost first, innermost last) plus CSS `var(--x, fallback)` literals.
    #[inline]
    pub fn resolve_theme_stack(&self, themes: &[&IssTheme]) -> IssStyle {
        if !self.has_theme_tokens() {
            return self.clone().into_owned();
        }
        let ctx = EvalCtx::from_themes(themes);
        super::resolve::evaluate(self, &ctx)
    }

    /// Fused single-pass theme-token + viewport/dark/RTL resolution routed through the single
    /// unified [`evaluate`](super::resolve::evaluate) engine.
    #[inline]
    pub fn resolve_theme_and_viewport(
        &self,
        themes: &[&IssTheme],
        vp: &ViewportResolveCtx,
    ) -> IssStyle {
        let ctx = EvalCtx::from_viewport(vp).with_themes(themes);
        super::resolve::evaluate_ref(self.clone(), &ctx).into_owned()
    }
}

impl TwStyle {
    /// Returns `true` when this compile-time style carries unresolved theme-variable tokens.
    #[inline]
    pub const fn has_theme_tokens(self) -> bool {
        self.0.features.contains(FeatureFlags::HAS_THEME_TOKENS)
    }

    /// Resolves theme-variable bindings against `theme`.
    #[inline]
    pub fn resolve_theme(self, theme: &IssTheme) -> IssStyle {
        StyleRef::Static(self.0).resolve_theme(theme)
    }
}

impl IssStyle {
    /// Compatibility accessor returning all out-of-line theme-variable bindings attached to this style.
    #[inline]
    pub fn theme_bindings(&self) -> Vec<ThemeVarBinding> {
        self.as_style_ref().theme_bindings()
    }

    /// Fast O(1) check returning `true` only when this style carries unresolved theme-variable tokens.
    #[inline]
    pub fn has_theme_tokens(&self) -> bool {
        self.hot.features.contains(FeatureFlags::HAS_THEME_TOKENS)
    }

    /// Resolves all theme-variable bindings against `theme`.
    #[inline]
    pub fn resolve_theme(&self, theme: &IssTheme) -> IssStyle {
        self.as_style_ref().resolve_theme(theme)
    }

    /// Resolves all theme-variable bindings against an inheritance stack of themes.
    #[inline]
    pub fn resolve_theme_stack(&self, themes: &[&IssTheme]) -> IssStyle {
        self.as_style_ref().resolve_theme_stack(themes)
    }
}
