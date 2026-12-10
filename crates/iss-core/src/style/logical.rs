//! Directionality (`rtl`/`ltr`), media preference contexts, container-type override on
//! [`ColdLayout`], and thin facades routing RTL flipping, pseudo-element extraction, and
//! viewport resolution through the single unified [`evaluate`](super::resolve::evaluate) engine.

use super::*;

/// Writing direction for `rtl:*`/`ltr:*` variants and W3C CSS Logical Properties resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum IssDirection {
    #[default]
    Ltr = 0,
    Rtl = 1,
}

impl IssDirection {
    #[inline]
    pub const fn is_rtl(self) -> bool {
        matches!(self, Self::Rtl)
    }

    #[inline]
    pub const fn is_ltr(self) -> bool {
        matches!(self, Self::Ltr)
    }
}

/// User contrast media preference (`prefers-contrast: no-preference | more | less`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum IssContrast {
    #[default]
    NoPreference = 0,
    More = 1,
    Less = 2,
}

/// Pointer accuracy media capability (`pointer: fine | coarse | none` and `any-pointer`).
/// Defaults to [`IssPointerKind::Fine`] for desktop pointer environments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum IssPointerKind {
    #[default]
    Fine = 0,
    Coarse = 1,
    None = 2,
}

/// Complete viewport + media preference evaluation context used by `IssViewport::resolve`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportResolveCtx {
    pub width: f32,
    pub height: f32,
    pub is_dark: bool,
    pub theme_mode: IssThemeMode,
    pub direction: IssDirection,
    pub reduced_motion: bool,
    pub contrast: IssContrast,
    pub forced_colors: bool,
    pub is_print: bool,
    pub is_noscript: bool,
    pub pointer: IssPointerKind,
    pub any_pointer: IssPointerKind,
}

impl ViewportResolveCtx {
    #[inline]
    pub const fn new(width: f32) -> Self {
        Self {
            width,
            height: 0.0,
            is_dark: false,
            theme_mode: IssThemeMode::System,
            direction: IssDirection::Ltr,
            reduced_motion: false,
            contrast: IssContrast::NoPreference,
            forced_colors: false,
            is_print: false,
            is_noscript: false,
            pointer: IssPointerKind::Fine,
            any_pointer: IssPointerKind::Fine,
        }
    }
}

impl Default for ViewportResolveCtx {
    #[inline]
    fn default() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
            is_dark: false,
            theme_mode: IssThemeMode::System,
            direction: IssDirection::Ltr,
            reduced_motion: false,
            contrast: IssContrast::NoPreference,
            forced_colors: false,
            is_print: false,
            is_noscript: false,
            pointer: IssPointerKind::Fine,
            any_pointer: IssPointerKind::Fine,
        }
    }
}

impl ColdLayout {
    /// 2-bit `ContainerType` override (`0=None, 1=InlineSize, 2=Normal`) packed at bits `60..62`.
    pub const CONTAINER_TYPE_SHIFT: u32 = 60;

    #[inline]
    pub const fn container_type_override(&self) -> ContainerType {
        match (self.flags >> Self::CONTAINER_TYPE_SHIFT) & 0x3 {
            1 => ContainerType::InlineSize,
            2 => ContainerType::Normal,
            _ => ContainerType::None,
        }
    }

    #[inline]
    pub const fn set_container_type_override(&mut self, ct: ContainerType) {
        self.flags = (self.flags & !(0x3u64 << Self::CONTAINER_TYPE_SHIFT))
            | ((ct as u64) << Self::CONTAINER_TYPE_SHIFT);
    }
}

impl IssStyle {
    /// Re-evaluates all base declarations of this style for right-to-left (`dir="rtl"`) layout
    /// using direction-aware [`apply_op_dir`](Self::apply_op_dir).
    ///
    /// Idempotent: calling twice on an already-RTL-evaluated style is a no-op.
    pub fn flip_logical_for_rtl(&mut self) {
        if self.decls.resolved_rtl() {
            return;
        }
        let has_base_decls = self
            .decls
            .decls()
            .iter()
            .any(|d| d.is_base() && !d.is_theme_var());
        if has_base_decls {
            super::resolve::evaluate_base_from_decls(self, IssDirection::Rtl);
            self.decls.set_resolved_rtl(true);
            self.recompute_features();
        }
    }
}

impl<'a> StyleRef<'a> {
    /// Returns `true` if this style contains any declarations targeting `pseudo`.
    #[inline]
    pub fn has_pseudo_element(&self, pseudo: PseudoElement) -> bool {
        if !self.features().contains(FeatureFlags::HAS_PSEUDO_ELEMENT) {
            return false;
        }
        let bit = 1u16 << (pseudo as u8);
        match self {
            Self::Static(c) => c.ext.is_some_and(|e| (e.pseudo_mask & bit) != 0),
            Self::Borrowed(s) => (s.decls.pseudo_mask() & bit) != 0,
            Self::Owned(s) => (s.decls.pseudo_mask() & bit) != 0,
        }
    }

    /// Returns `true` if this style carries any `before:` or `after:` pseudo-element rules.
    #[inline]
    pub fn has_before_or_after(&self) -> bool {
        if !self.features().contains(FeatureFlags::HAS_PSEUDO_ELEMENT) {
            return false;
        }
        const MASK: u16 =
            (1u16 << (PseudoElement::Before as u8)) | (1u16 << (PseudoElement::After as u8));
        match self {
            Self::Static(c) => c.ext.is_some_and(|e| (e.pseudo_mask & MASK) != 0),
            Self::Borrowed(s) => (s.decls.pseudo_mask() & MASK) != 0,
            Self::Owned(s) => (s.decls.pseudo_mask() & MASK) != 0,
        }
    }

    /// Resolves all matching style operations targeting `pseudo` against `ctx`.
    ///
    /// Routes through the single unified [`evaluate`](super::resolve::evaluate) engine so
    /// direction-aware RTL resolution, `dark:`, breakpoints, theme vars, and `!important`
    /// cascade identically to normal elements.
    pub fn resolve_pseudo_style(
        &self,
        pseudo: PseudoElement,
        ctx: &SelectorEvalContext,
    ) -> Option<IssStyle> {
        if !self.features().contains(FeatureFlags::HAS_PSEUDO_ELEMENT) {
            return None;
        }
        let eval_ctx = EvalCtx::from_selector_ctx(ctx).with_pseudo(pseudo);
        super::resolve::evaluate_pseudo(self, &eval_ctx)
    }

    /// Resolves responsive breakpoints, `dark:` mode, media preferences (`motion-safe`/`reduce`,
    /// `contrast-more`/`less`, `forced-colors`, `portrait`/`landscape`, `print`, `noscript`),
    /// `rtl:`/`ltr:` variants, AND direction-aware RTL logical property evaluation in one
    /// zero-copy-fast-path call.
    pub fn resolve_viewport(self, vp: &ViewportResolveCtx) -> StyleRef<'a> {
        let eval_ctx = EvalCtx::from_viewport(vp);
        super::resolve::evaluate_ref(self, &eval_ctx)
    }
}

impl IssStyle {
    /// Resolves all matching style operations targeting `pseudo` against `ctx`.
    #[inline]
    pub fn resolve_pseudo_style(
        &self,
        pseudo: PseudoElement,
        ctx: &SelectorEvalContext,
    ) -> Option<IssStyle> {
        self.as_style_ref().resolve_pseudo_style(pseudo, ctx)
    }

    /// Resolves breakpoints, `dark:`, media preferences, `rtl:`/`ltr:`, and direction-aware RTL evaluation.
    #[inline]
    pub fn resolve_viewport(&self, vp: &ViewportResolveCtx) -> IssStyle {
        self.as_style_ref().resolve_viewport(vp).into_owned()
    }
}
