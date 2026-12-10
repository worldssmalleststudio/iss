//! Canonical [`CascadeKey`], unified [`EvalCtx`], single [`evaluate`] cascade engine,
//! and responsive/dark/interactive/selector resolution entry points.

use crate::theme::IssTheme;
use super::*;

/// Canonical Tailwind CSS v4 cascade sort key (exact 16 bytes, zero padding).
///
/// Strictly ordered by:
/// 1. `head` (`u16` bit-packed MSB-first):
///    - bit 15 (`1` bit): `important` (`false < true` across ALL variants)
///    - bits 10..15 (`5` bits): true CSS `specificity` (pseudo-classes/attributes NOT in `:where(...)`)
/// 2. `vp_rank` (`u32`): lossless viewport threshold rank + container presence/top bits:
///    - bit 31 (`1` bit): `has_vp`
///    - bits 17..31 (`14` bits): `vp_min_q` (0.5px exact precision up to 8,191.5px)
///    - bits 3..17 (`14` bits): `vp_max_q` (0.5px desc precision up to 8,191.5px)
///    - bit 2 (`1` bit): `has_cq`
///    - bits 0..2 (`2` bits): top 2 bits of 13-bit `cq_min_q`
/// 3. `cq_rank` (`u32`): lossless container bounds + `@layer utilities` media/dark/dir/selector/state order:
///    - bits 21..32 (`11` bits): low 11 bits of 13-bit `cq_min_q` (0.5px exact up to 4,095.5px)
///    - bits 9..21 (`12` bits): `cq_max_q` (1px desc precision up to 4,095px)
///    - bits 7..9 (`2` bits): `media_pref_count` (`0..3`: `motion-reduce:`, `forced-colors:`, etc.)
///    - bit 6 (`1` bit): `has_dark`
///    - bit 5 (`1` bit): `has_dir` (`rtl:` / `ltr:`)
///    - bits 3..5 (`2` bits): `sel_band` (`0=Base, 1=Pseudo/Comb, 2=Selector, 3=State`)
///    - bits 0..3 (`3` bits): LVFHA `state_subrank` (`focus-within < hover < focus < focus-visible < active < disabled`)
/// 4. `merge_layer`: lossless `.merge()` / `cn![]` layer (`0` inside any single `tw!()` / `parse_classes()`)
/// 5. `prop_order`: canonical Tailwind CSS v4 [`PropertyOrder`] (shorthand < axis < longhand)
/// 6. `source_order`: original declaration index for deterministic last-wins tie-breaking
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct CascadeKey {
    pub head: u16,
    pub vp_rank: u32,
    pub cq_rank: u32,
    pub merge_layer: u16,
    pub prop_order: PropertyOrder,
    pub source_order: u16,
}

impl CascadeKey {
    pub const SEL_BAND_BASE: u8 = 0;
    pub const SEL_BAND_PSEUDO: u8 = 1;
    pub const SEL_BAND_SELECTOR: u8 = 2;
    pub const SEL_BAND_STATE: u8 = 3;

    pub const STATE_NONE: u8 = 0;
    pub const STATE_OTHER: u8 = 1;
    pub const STATE_FOCUS_WITHIN: u8 = 2;
    pub const STATE_HOVER: u8 = 3;
    pub const STATE_FOCUS: u8 = 4;
    pub const STATE_FOCUS_VISIBLE: u8 = 5;
    pub const STATE_ACTIVE: u8 = 6;
    pub const STATE_DISABLED: u8 = 7;

    pub const HEAD_IMPORTANT_BIT: u16 = 1u16 << 15;

    pub const ZERO: Self = Self {
        head: 0,
        vp_rank: 0,
        cq_rank: 0,
        merge_layer: 0,
        prop_order: PropertyOrder(0),
        source_order: 0,
    };

    /// Concise `const` constructor for a `merge_layer = 0` key (used by `tw!()` `.rodata` codegen).
    #[inline]
    pub const fn raw(
        head: u16,
        vp_rank: u32,
        cq_rank: u32,
        prop_order: u16,
        source_order: u16,
    ) -> Self {
        Self {
            head,
            vp_rank,
            cq_rank,
            merge_layer: 0,
            prop_order: PropertyOrder(prop_order),
            source_order,
        }
    }

    #[inline]
    pub const fn pack_head(important: bool, specificity: u8) -> u16 {
        let imp = if important { Self::HEAD_IMPORTANT_BIT } else { 0 };
        let spec = (if specificity > 31 { 31 } else { specificity } as u16) << 10;
        imp | spec
    }

    #[inline]
    pub const fn is_important(self) -> bool {
        (self.head & Self::HEAD_IMPORTANT_BIT) != 0
    }

    #[inline]
    pub const fn specificity(self) -> u8 {
        ((self.head >> 10) & 0x1F) as u8
    }

    #[inline]
    pub const fn state_subrank(self) -> u8 {
        (self.cq_rank & 0x07) as u8
    }

    #[inline]
    pub const fn media_pref_count(self) -> u8 {
        ((self.cq_rank >> 7) & 0x03) as u8
    }

    #[inline]
    pub const fn with_important(mut self, important: bool) -> Self {
        if important {
            self.head |= Self::HEAD_IMPORTANT_BIT;
        } else {
            self.head &= !Self::HEAD_IMPORTANT_BIT;
        }
        self
    }

    #[inline]
    pub const fn same_cascade_bucket(self, other: Self) -> bool {
        self.head == other.head && self.vp_rank == other.vp_rank && self.cq_rank == other.cq_rank
    }

    #[inline]
    const fn simple_state_subrank(st: SimpleState) -> u8 {
        match st {
            SimpleState::FocusWithin => Self::STATE_FOCUS_WITHIN,
            SimpleState::Hover => Self::STATE_HOVER,
            SimpleState::Focus => Self::STATE_FOCUS,
            SimpleState::FocusVisible => Self::STATE_FOCUS_VISIBLE,
            SimpleState::Active => Self::STATE_ACTIVE,
            SimpleState::Disabled => Self::STATE_DISABLED,
            _ => Self::STATE_OTHER,
        }
    }

    /// Computes the canonical Tailwind CSS v4 [`CascadeKey`] for a declaration.
    pub fn from_variant(
        key: VariantKey,
        chain: &SelectorChain,
        prop_order: PropertyOrder,
        source_order: u16,
    ) -> Self {
        let important = key.has_important();
        let mut has_dark = key.has_dark();
        let mut has_dir = false;
        let mut has_vp = key.has_breakpoints();
        let mut vp_min_px: f32 = key.min_width_px().unwrap_or(0.0);
        let mut vp_max_px: Option<f32> = None;
        let mut has_cq = false;
        let mut cq_min_px: f32 = 0.0;
        let mut cq_max_px: Option<f32> = None;
        let mut media_pref_count: u8 = 0;

        let mut sel_band: u8 = Self::SEL_BAND_BASE;
        let mut self_subrank: u8 = Self::STATE_NONE;
        let mut rel_subrank: u8 = Self::STATE_NONE;
        let mut specificity: u8 = 0;

        if key.has_states() {
            sel_band = Self::SEL_BAND_STATE;
            if key.contains(VariantKey::HOVER) {
                specificity = specificity.saturating_add(1);
                if self_subrank < Self::STATE_HOVER {
                    self_subrank = Self::STATE_HOVER;
                }
            }
            if key.contains(VariantKey::FOCUS) {
                specificity = specificity.saturating_add(1);
                if self_subrank < Self::STATE_FOCUS {
                    self_subrank = Self::STATE_FOCUS;
                }
            }
            if key.contains(VariantKey::FOCUS_VISIBLE) {
                specificity = specificity.saturating_add(1);
                if self_subrank < Self::STATE_FOCUS_VISIBLE {
                    self_subrank = Self::STATE_FOCUS_VISIBLE;
                }
            }
            if key.contains(VariantKey::ACTIVE) {
                specificity = specificity.saturating_add(1);
                if self_subrank < Self::STATE_ACTIVE {
                    self_subrank = Self::STATE_ACTIVE;
                }
            }
            if key.contains(VariantKey::DISABLED) {
                specificity = specificity.saturating_add(1);
                if self_subrank < Self::STATE_DISABLED {
                    self_subrank = Self::STATE_DISABLED;
                }
            }
        }

        for atom in chain.iter() {
            match atom {
                SelectorAtom::Pseudo(_)
                | SelectorAtom::DirectChild
                | SelectorAtom::AllDescendants => {
                    if sel_band < Self::SEL_BAND_PSEUDO {
                        sel_band = Self::SEL_BAND_PSEUDO;
                    }
                }
                SelectorAtom::ViewportMin(px_le) => {
                    has_vp = true;
                    let p = px_from_le_bytes(px_le);
                    if p > vp_min_px {
                        vp_min_px = p;
                    }
                }
                SelectorAtom::ViewportMax(px_le) => {
                    has_vp = true;
                    let p = px_from_le_bytes(px_le);
                    vp_max_px = Some(match vp_max_px {
                        Some(prev) => prev.min(p),
                        None => p,
                    });
                }
                SelectorAtom::ContainerMin { px_le, .. } => {
                    has_cq = true;
                    let p = px_from_le_bytes(px_le);
                    if p > cq_min_px {
                        cq_min_px = p;
                    }
                }
                SelectorAtom::ContainerMax { px_le, .. } => {
                    has_cq = true;
                    let p = px_from_le_bytes(px_le);
                    cq_max_px = Some(match cq_max_px {
                        Some(prev) => prev.min(p),
                        None => p,
                    });
                }
                SelectorAtom::Media(MediaPref::Rtl | MediaPref::Ltr) => {
                    // Tailwind CSS v4 emits `:where(:dir(rtl), [dir="rtl"], [dir="rtl"] *)`
                    // (0 extra CSS specificity) before `dark:`, media prefs, `@container`, and `sm..2xl`.
                    has_dir = true;
                }
                SelectorAtom::Media(_) => {
                    media_pref_count = media_pref_count.saturating_add(1);
                }
                SelectorAtom::SelfState(SimpleState::Dark) => {
                    // Post-combinator `*:dark:` / `**:dark:` shares `dark:` specificity (0).
                    has_dark = true;
                }
                SelectorAtom::SelfState(st) => {
                    specificity = specificity.saturating_add(1);
                    sel_band = Self::SEL_BAND_STATE;
                    let sr = Self::simple_state_subrank(st);
                    if self_subrank < sr {
                        self_subrank = sr;
                    }
                }
                SelectorAtom::InState(state) | SelectorAtom::NotIn(state) => {
                    // Emitted via `:where(...)` -> 0 extra CSS specificity; sorts below
                    // `rtl:`, `dark:`, media prefs, `@container`, and `sm..2xl`.
                    if sel_band < Self::SEL_BAND_SELECTOR {
                        sel_band = Self::SEL_BAND_SELECTOR;
                    }
                    let sr = Self::simple_state_subrank(state);
                    if rel_subrank < sr {
                        rel_subrank = sr;
                    }
                }
                SelectorAtom::InArbitrary(_) => {
                    if sel_band < Self::SEL_BAND_SELECTOR {
                        sel_band = Self::SEL_BAND_SELECTOR;
                    }
                }
                SelectorAtom::Group { state, .. }
                | SelectorAtom::GroupHas { state, .. }
                | SelectorAtom::GroupNot { state, .. }
                | SelectorAtom::Peer { state, .. }
                | SelectorAtom::PeerHas { state, .. }
                | SelectorAtom::PeerNot { state, .. }
                | SelectorAtom::NotState(state)
                | SelectorAtom::NotGroup { state, .. }
                | SelectorAtom::NotPeer { state, .. }
                | SelectorAtom::NotHas(state)
                | SelectorAtom::HasState(state) => {
                    specificity = specificity.saturating_add(1);
                    if sel_band < Self::SEL_BAND_SELECTOR {
                        sel_band = Self::SEL_BAND_SELECTOR;
                    }
                    let sr = Self::simple_state_subrank(state);
                    if rel_subrank < sr {
                        rel_subrank = sr;
                    }
                }
                SelectorAtom::Attr { target, .. } => {
                    if !matches!(target, AttrTarget::InAncestor | AttrTarget::NotInAncestor) {
                        specificity = specificity.saturating_add(1);
                    }
                    if sel_band < Self::SEL_BAND_SELECTOR {
                        sel_band = Self::SEL_BAND_SELECTOR;
                    }
                }
                SelectorAtom::NamedAttr { meta, .. } => {
                    let (_, target, _, _) = SelectorAtom::named_attr_parts(meta, &[0u8; 33]);
                    if !matches!(target, AttrTarget::InAncestor | AttrTarget::NotInAncestor) {
                        specificity = specificity.saturating_add(1);
                    }
                    if sel_band < Self::SEL_BAND_SELECTOR {
                        sel_band = Self::SEL_BAND_SELECTOR;
                    }
                }
                SelectorAtom::Structural(_)
                | SelectorAtom::NthChild(_)
                | SelectorAtom::NthLastChild(_)
                | SelectorAtom::NthOfType(_)
                | SelectorAtom::NthLastOfType(_)
                | SelectorAtom::GroupHasArbitrary { .. }
                | SelectorAtom::PeerHasArbitrary { .. }
                | SelectorAtom::NotNthChild(_)
                | SelectorAtom::NotNthLastChild(_)
                | SelectorAtom::NotNthOfType(_)
                | SelectorAtom::NotNthLastOfType(_)
                | SelectorAtom::NotArbitrary(_)
                | SelectorAtom::HasArbitrary(_)
                | SelectorAtom::Arbitrary(_) => {
                    specificity = specificity.saturating_add(1);
                    if sel_band < Self::SEL_BAND_SELECTOR {
                        sel_band = Self::SEL_BAND_SELECTOR;
                    }
                }
            }
        }

        let state_subrank = if sel_band == Self::SEL_BAND_STATE {
            self_subrank
        } else {
            rel_subrank
        };

        let head = Self::pack_head(important, specificity);

        // Lossless viewport threshold (0.5px up to 8,191.5px) + container presence/top-2-bits.
        let vp_min_q: u32 = if has_vp && vp_min_px > 0.0 {
            ((vp_min_px * 2.0).round() as u32).clamp(1, 0x3FFF)
        } else {
            0
        };
        let vp_max_q: u32 = if has_vp {
            match vp_max_px {
                Some(m) => {
                    let q = ((m * 2.0).round() as u32).min(0x3FFE);
                    0x3FFF - q
                }
                None => 0,
            }
        } else {
            0
        };
        let cq_min_q: u32 = if has_cq && cq_min_px > 0.0 {
            ((cq_min_px * 2.0).round() as u32).clamp(1, 0x1FFF)
        } else {
            0
        };
        let cq_max_q: u32 = if has_cq {
            match cq_max_px {
                Some(m) => {
                    let q = (m.round() as u32).min(0x0FFE);
                    0x0FFF - q
                }
                None => 0,
            }
        } else {
            0
        };

        let vp_rank: u32 = (u32::from(has_vp) << 31)
            | (vp_min_q << 17)
            | (vp_max_q << 3)
            | (u32::from(has_cq) << 2)
            | ((cq_min_q >> 11) & 0x03);

        let mp_clamped = u32::from(media_pref_count.min(3));
        let cq_rank: u32 = ((cq_min_q & 0x07FF) << 21)
            | (cq_max_q << 9)
            | (mp_clamped << 7)
            | (u32::from(has_dark) << 6)
            | (u32::from(has_dir) << 5)
            | (u32::from(sel_band & 0x03) << 3)
            | u32::from(state_subrank & 0x07);

        Self {
            head,
            vp_rank,
            cq_rank,
            merge_layer: 0,
            prop_order,
            source_order,
        }
    }

    /// Computes a [`CascadeKey`] without property/source tie-breakers (used for grouping CSS rules).
    #[inline]
    pub fn for_selector_group(key: VariantKey, chain: &SelectorChain) -> Self {
        Self::from_variant(key, chain, PropertyOrder(0), 0)
    }

    /// Returns a copy with `source_order = 0` for cross-stream comparisons.
    #[inline]
    pub const fn without_source_order(self) -> Self {
        Self {
            source_order: 0,
            ..self
        }
    }

    #[inline]
    pub const fn with_merge_layer(self, merge_layer: u16) -> Self {
        Self {
            merge_layer,
            ..self
        }
    }
}

/// Unified evaluation context for the single [`evaluate`] cascade engine.
#[derive(Debug, Clone, Copy, Default)]
pub struct EvalCtx<'a> {
    pub viewport_width: Option<f32>,
    pub is_dark: Option<bool>,
    pub active_states: Option<VariantKey>,
    pub selector_ctx: Option<&'a SelectorEvalContext>,
    pub media_vp: Option<&'a ViewportResolveCtx>,
    /// Explicit writing direction; `None` preserves the input style's `rtl_flipped` state.
    pub direction: Option<IssDirection>,
    pub themes: Option<&'a [&'a IssTheme]>,
    pub pseudo: Option<PseudoElement>,
    /// Inherited all-descendant (`**:*`) declarations from ancestor scopes (origin 0).
    pub desc_decls: &'a [InheritedDecl],
    /// Inherited direct-child (`*:*`) declarations from parent scope (origin 1).
    pub direct_decls: &'a [InheritedDecl],
    /// When `true`, drops resolved non-pseudo declarations and reuses zero-alloc
    /// `StaticPseudoOrMarkers` / `ResolvedRtl` storage (used by hot per-frame widget renderers).
    pub drop_resolved_decls: bool,
}

impl<'a> EvalCtx<'a> {
    #[inline]
    pub fn from_viewport(vp: &'a ViewportResolveCtx) -> Self {
        Self {
            viewport_width: Some(vp.width),
            is_dark: (vp.theme_mode == IssThemeMode::System).then_some(vp.is_dark),
            active_states: None,
            selector_ctx: None,
            media_vp: Some(vp),
            direction: Some(vp.direction),
            themes: None,
            pseudo: None,
            desc_decls: &[],
            direct_decls: &[],
            drop_resolved_decls: false,
        }
    }

    #[inline]
    pub fn from_selector_ctx(ctx: &'a SelectorEvalContext) -> Self {
        Self {
            viewport_width: ctx.viewport_width,
            is_dark: ctx.is_dark,
            active_states: Some(ctx.self_states.to_variant_key()),
            selector_ctx: Some(ctx),
            media_vp: None,
            direction: Some(ctx.direction),
            themes: None,
            pseudo: None,
            desc_decls: &[],
            direct_decls: &[],
            drop_resolved_decls: false,
        }
    }

    #[inline]
    pub fn from_themes(themes: &'a [&'a IssTheme]) -> Self {
        Self {
            themes: Some(themes),
            ..Self::default()
        }
    }

    #[inline]
    pub const fn with_themes(mut self, themes: &'a [&'a IssTheme]) -> Self {
        self.themes = Some(themes);
        self
    }

    #[inline]
    pub const fn with_pseudo(mut self, pseudo: PseudoElement) -> Self {
        self.pseudo = Some(pseudo);
        self
    }

    #[inline]
    pub const fn with_inherited(
        mut self,
        desc_decls: &'a [InheritedDecl],
        direct_decls: &'a [InheritedDecl],
    ) -> Self {
        self.desc_decls = desc_decls;
        self.direct_decls = direct_decls;
        self
    }

    #[inline]
    pub const fn with_drop_resolved_decls(mut self, drop: bool) -> Self {
        self.drop_resolved_decls = drop;
        self
    }
}

#[inline]
fn vp_matches_media(vp: &ViewportResolveCtx, pref: MediaPref) -> bool {
    match pref {
        MediaPref::Rtl => vp.direction.is_rtl(),
        MediaPref::Ltr => vp.direction.is_ltr(),
        MediaPref::MotionSafe => !vp.reduced_motion,
        MediaPref::MotionReduce => vp.reduced_motion,
        MediaPref::ContrastMore => vp.contrast == IssContrast::More,
        MediaPref::ContrastLess => vp.contrast == IssContrast::Less,
        MediaPref::ForcedColors => vp.forced_colors,
        MediaPref::Portrait => vp.width > 0.0 && vp.height > 0.0 && vp.height >= vp.width,
        MediaPref::Landscape => vp.width > 0.0 && vp.height > 0.0 && vp.width > vp.height,
        MediaPref::Print => vp.is_print,
        MediaPref::Noscript => vp.is_noscript,
        MediaPref::Starting => false,
        MediaPref::PointerFine => vp.pointer == IssPointerKind::Fine,
        MediaPref::PointerCoarse => vp.pointer == IssPointerKind::Coarse,
        MediaPref::PointerNone => vp.pointer == IssPointerKind::None,
        MediaPref::AnyPointerFine => vp.any_pointer == IssPointerKind::Fine,
        MediaPref::AnyPointerCoarse => vp.any_pointer == IssPointerKind::Coarse,
        MediaPref::AnyPointerNone => vp.any_pointer == IssPointerKind::None,
    }
}

/// Evaluates whether a style needs any work under `ctx` or can take the **0-ns / 0-alloc** fast path.
fn needs_evaluation(style: &StyleRef<'_>, ctx: &EvalCtx<'_>) -> bool {
    if !ctx.desc_decls.is_empty() || !ctx.direct_decls.is_empty() {
        return true;
    }
    if style.has_theme_tokens()
        && (ctx.themes.is_some()
            || style
                .theme_vars()
                .iter()
                .any(|p| p.target == ThemeVarTarget::CustomProperty))
    {
        return true;
    }
    if let Some(dir) = ctx.direction {
        if dir.is_rtl() != style.rtl_flipped()
            && (style.features().contains(FeatureFlags::HAS_LOGICAL_PROPS)
                || matches!(
                    style.flex_direction(),
                    Some(FlexDirection::Row | FlexDirection::RowReverse)
                )
                || matches!(style.text_align(), Some(TextAlign::Start | TextAlign::End)))
        {
            return true;
        }
    }
    let non_pseudo = style.non_pseudo_decls();
    let pseudo = style.pseudo_decls();
    if non_pseudo.is_empty() && pseudo.is_empty() {
        return false;
    }
    let mut key_mask: u16 = 0;
    if ctx.viewport_width.is_some() {
        key_mask |= VariantKey::BREAKPOINT_MASK;
    }
    if ctx.is_dark.is_some() {
        key_mask |= VariantKey::DARK.0;
    }
    if ctx.active_states.is_some() {
        key_mask |= VariantKey::STATE_MASK;
    }
    // O(1) short-circuit via precomputed variant key union and selector-chain summary bit.
    if (style.variant_key_union() & key_mask) != 0 {
        return true;
    }
    if !style.has_selector_chains() {
        return false;
    }
    if ctx.selector_ctx.is_some() {
        return true;
    }
    let check_vp = ctx.viewport_width.is_some();
    let check_dark = ctx.is_dark.is_some();
    let check_media = ctx.media_vp.is_some();
    if !check_vp && !check_dark && !check_media {
        return false;
    }
    let chains = style.chains();
    for d in non_pseudo.iter().chain(pseudo.iter()) {
        if d.chain_idx == 0 {
            continue;
        }
        let Some(ch) = chains.get((d.chain_idx - 1) as usize) else {
            continue;
        };
        if (check_vp && ch.contains_viewport_query())
            || (check_dark && ch.contains_self_dark())
            || (check_media && ch.contains_media_pref())
        {
            return true;
        }
    }
    false
}

/// Materializes the unconditional base snapshot (`hot`, `cold`, `typo`) of `style` in `dir`
/// directly from `style.decls`.
pub(crate) fn evaluate_base_from_decls(style: &mut IssStyle, dir: IssDirection) {
    let mut rebuilt = IssStyle::EMPTY;
    for d in style.decls.non_pseudo_decls() {
        if d.is_base() && !d.is_theme_var() {
            rebuilt.apply_op_dir(d.op, dir);
        }
    }
    style.hot = rebuilt.hot;
    style.cold = rebuilt.cold;
    style.typo = rebuilt.typo;
}

/// Single unified cascade evaluation engine with zero-copy fast path.
#[inline]
pub fn evaluate_ref<'a>(style: StyleRef<'a>, ctx: &EvalCtx<'_>) -> StyleRef<'a> {
    if !needs_evaluation(&style, ctx) {
        return style;
    }
    StyleRef::Owned(evaluate(&style, ctx))
}

/// Recomputes a retained declaration's [`CascadeKey`] after stripping resolved dimensions
/// (`rk != orig_key || rc != orig_chain`), or when a declaration had previously been elevated
/// above an earlier deferred variant in an earlier partial evaluation pass.
///
/// Guarantees strict partial-evaluation associativity: stripping a satisfied higher-precedence
/// dimension (e.g. `md:` at `800px`) never demotes the declaration below an earlier surviving
/// deferred lower-precedence variant (e.g. `dark:`, `@md:`, `in-hover:`), while once those
/// deferred variants are resolved in a later stage, the key drops cleanly to its true
/// post-strip bucket so subsequent `.merge()` calls override it as expected.
fn recompute_retained_cascade(
    set: &mut OwnedDeclSet,
    orig: CascadeKey,
    rk: VariantKey,
    rc: &SelectorChain,
    changed: bool,
) -> CascadeKey {
    let src = set.next_source_order;
    set.next_source_order = src.saturating_add(1);
    let mut base_ck = CascadeKey::from_variant(rk, rc, orig.prop_order, src)
        .with_important(orig.is_important());
    base_ck.merge_layer = orig.merge_layer;

    let needs_recompute = changed || !orig.same_cascade_bucket(base_ck);
    let mut ck = if needs_recompute {
        base_ck
    } else {
        CascadeKey {
            source_order: src,
            ..orig
        }
    };
    if needs_recompute {
        let target_pseudo = rc.pseudo_element();
        for prev in &set.decls {
            let prev_pseudo = if prev.chain_idx == 0 {
                None
            } else {
                set.chains
                    .get((prev.chain_idx - 1) as usize)
                    .and_then(SelectorChain::pseudo_element)
            };
            if prev_pseudo != target_pseudo {
                continue;
            }
            let p = prev.cascade;
            let p_bucket = (p.head, p.vp_rank, p.cq_rank);
            let ck_bucket = (ck.head, ck.vp_rank, ck.cq_rank);
            if p_bucket > ck_bucket {
                // `prev` preceded `orig` in the canonical cascade, so stripping resolved
                // dimensions from `orig` must never demote `ck` below `prev`.
                ck.head = p.head;
                ck.vp_rank = p.vp_rank;
                ck.cq_rank = p.cq_rank;
                if p.merge_layer > ck.merge_layer {
                    ck.merge_layer = p.merge_layer;
                }
                if p.merge_layer == ck.merge_layer && p.prop_order > ck.prop_order {
                    ck.merge_layer = p.merge_layer.saturating_add(1);
                }
            } else if p_bucket == ck_bucket {
                if p.merge_layer > ck.merge_layer {
                    ck.merge_layer = p.merge_layer;
                }
                if p.merge_layer == ck.merge_layer && p.prop_order > ck.prop_order {
                    ck.merge_layer = p.merge_layer.saturating_add(1);
                }
            }
        }
    }
    if ck.merge_layer > set.max_layer {
        set.max_layer = ck.merge_layer;
    }
    ck
}

/// Evaluates `style` (plus optional inherited `**:*` and `*:*` declarations in `ctx`) against `ctx`
/// in ONE unified cascade pass with direction-aware [`apply_op_dir`](IssStyle::apply_op_dir),
/// inline theme-variable resolution, post-strip [`CascadeKey`] recomputation, and an opt-in
/// zero-alloc `StaticPseudoOrMarkers` fast path (`ctx.drop_resolved_decls == true`).
pub fn evaluate(style: &StyleRef<'_>, ctx: &EvalCtx<'_>) -> IssStyle {
    let non_pseudo = style.non_pseudo_decls();
    let pseudo_slice = style.pseudo_decls();
    let chains = style.chains();
    let theme_vars = style.theme_vars();
    let markers = *style.selector_markers();
    let static_compiled = match style {
        StyleRef::Static(c) => Some(*c),
        StyleRef::Borrowed(s) => s.decls.static_compiled(),
        StyleRef::Owned(s) => s.decls.static_compiled(),
    };
    let is_static_pseudo_src = match style {
        StyleRef::Borrowed(s) => s.decls.is_static_pseudo_or_markers(),
        StyleRef::Owned(s) => s.decls.is_static_pseudo_or_markers(),
        StyleRef::Static(_) => false,
    };

    let eff_dir = ctx.direction.unwrap_or(if style.rtl_flipped() {
        IssDirection::Rtl
    } else {
        IssDirection::Ltr
    });
    let rtl_dir = eff_dir.is_rtl();

    // Start from `IssStyle::EMPTY` whenever `non_pseudo` holds the style's base decls so
    // direction-aware RTL and theme resolution replay cleanly from scratch with zero stale fields.
    // Fall back to cloning the existing snapshot only when `non_pseudo` has no base decls
    // (e.g. a previously drop-resolved `StaticPseudoOrMarkers` or synthetic style).
    let replay_from_scratch = !is_static_pseudo_src
        && !style.has_unbacked_snapshot()
        && non_pseudo.iter().any(|d| d.is_base());

    let mut out = if replay_from_scratch {
        IssStyle::EMPTY
    } else {
        IssStyle {
            hot: *style.hot(),
            cold: match style {
                StyleRef::Static(c) => TwStyle(c).to_style().cold,
                StyleRef::Borrowed(s) => s.cold.clone(),
                StyleRef::Owned(s) => s.cold.clone(),
            },
            typo: match style {
                StyleRef::Static(c) => TwStyle(c).to_style().typo,
                StyleRef::Borrowed(s) => s.typo.clone(),
                StyleRef::Owned(s) => s.typo.clone(),
            },
            decls: DeclStorage::None,
        }
    };

    let has_inherited = !ctx.desc_decls.is_empty() || !ctx.direct_decls.is_empty();
    let init_cap = non_pseudo.len()
        + pseudo_slice.len()
        + ctx.desc_decls.len()
        + ctx.direct_decls.len();
    let src_max_layer = match style {
        StyleRef::Static(_) => 0,
        StyleRef::Borrowed(s) => s.decls.max_layer(),
        StyleRef::Owned(s) => s.decls.max_layer(),
    };
    let preserve_all_decls = !ctx.drop_resolved_decls;
    let src_unbacked = style.has_unbacked_snapshot();
    let make_owned_set = || OwnedDeclSet {
        decls: Vec::with_capacity(init_cap),
        chains: Vec::new(),
        theme_vars: Vec::new(),
        markers,
        max_layer: src_max_layer,
        next_source_order: 0,
        first_pseudo: 0,
        variant_key_union: 0,
        decl_flags: 0,
        resolved_rtl: rtl_dir,
        has_unbacked_snapshot: src_unbacked,
    };
    let mut retained: Option<OwnedDeclSet> = if preserve_all_decls {
        Some(make_owned_set())
    } else {
        None
    };

    let vp_w = ctx
        .viewport_width
        .or_else(|| ctx.selector_ctx.and_then(|s| s.viewport_width))
        .or_else(|| ctx.media_vp.map(|v| v.width).filter(|&w| w > 0.0));
    let vp_h = ctx
        .selector_ctx
        .and_then(|s| s.viewport_height)
        .or_else(|| ctx.media_vp.map(|v| v.height).filter(|&h| h > 0.0));

    // Pre-pass for scoped CSS custom property declarations (`[--side-w:216px]`, `dark:[--pass:...]`)
    // so both same-node bindings (regardless of declaration order) and descendant widgets via
    // `TextStrSlot::CustomVars` observe the cascade-resolved values.
    let mut local_theme: Option<IssTheme> = None;
    if theme_vars
        .iter()
        .any(|p| p.target == ThemeVarTarget::CustomProperty)
    {
        for &d in non_pseudo {
            if d.theme_idx == 0 {
                continue;
            }
            let Some(payload) = theme_vars.get((d.theme_idx - 1) as usize) else {
                continue;
            };
            if payload.target != ThemeVarTarget::CustomProperty {
                continue;
            }
            let orig_chain = if d.chain_idx == 0 {
                SelectorChain::EMPTY
            } else {
                chains
                    .get((d.chain_idx - 1) as usize)
                    .copied()
                    .unwrap_or(SelectorChain::EMPTY)
            };
            let mut deferred = false;
            if let Some(w) = ctx.viewport_width {
                if !d.key.matches_width(w) || !orig_chain.matches_viewport_width(w) {
                    continue;
                }
            } else if d.key.has_breakpoints() || orig_chain.contains_viewport_query() {
                deferred = true;
            }
            if let Some(dark) = ctx.is_dark {
                if (d.key.has_dark()
                    || (ctx.selector_ctx.is_none() && orig_chain.contains_self_dark()))
                    && !dark
                {
                    continue;
                }
            } else if d.key.has_dark() || orig_chain.contains_self_dark() {
                deferred = true;
            }
            if let Some(states) = ctx.active_states {
                if !d.key.matches_states(states) {
                    continue;
                }
            } else if d.key.has_states() {
                deferred = true;
            }
            if !orig_chain.is_empty() {
                if let Some(sctx) = ctx.selector_ctx {
                    if !sctx.matches_chain(&orig_chain) {
                        continue;
                    }
                } else if let Some(vp) = ctx.media_vp {
                    let mut rejected = false;
                    let mut any_left = false;
                    for atom in orig_chain.iter() {
                        if let SelectorAtom::Media(pref) = atom {
                            if pref != MediaPref::Starting {
                                if !vp_matches_media(vp, pref) {
                                    rejected = true;
                                    break;
                                }
                                continue;
                            }
                        }
                        any_left = true;
                    }
                    if rejected {
                        continue;
                    }
                    if any_left {
                        deferred = true;
                    }
                } else {
                    deferred = true;
                }
            }
            if !deferred {
                let lt = local_theme.get_or_insert_with(IssTheme::new);
                let decl_css = format!("{}: {};", payload.var_name_str(), payload.fallback.as_str());
                *lt = core::mem::take(lt).with_css_vars(&decl_css);
            }
        }
        if let Some(ref lt) = local_theme {
            let serialized = lt.to_css_vars();
            if !serialized.is_empty() {
                out.apply_op_dir(StyleOp::TextStrReset(TextStrSlot::CustomVars), eff_dir);
                for chunk in serialized.as_bytes().chunks(10) {
                    let mut bytes = [0u8; 10];
                    bytes[..chunk.len()].copy_from_slice(chunk);
                    out.apply_op_dir(
                        StyleOp::TextStrChunk {
                            slot: TextStrSlot::CustomVars,
                            len: chunk.len() as u8,
                            bytes,
                        },
                        eff_dir,
                    );
                }
            }
        }
    }
    let combined_themes: Option<Vec<&IssTheme>> = match (ctx.themes, local_theme.as_ref()) {
        (Some(outer), Some(lt)) => {
            let mut v = Vec::with_capacity(outer.len() + 1);
            v.extend_from_slice(outer);
            v.push(lt);
            Some(v)
        }
        (None, Some(lt)) => Some(vec![lt]),
        _ => None,
    };
    let eff_themes: Option<&[&IssTheme]> = combined_themes
        .as_deref()
        .or(ctx.themes);

    let mut applied_any = false;
    let mut has_deferred = false;

    let mut eval_one = |orig_key: VariantKey,
                        orig_chain: SelectorChain,
                        orig_cascade: CascadeKey,
                        op: StyleOp,
                        theme_payload: Option<ThemeVarPayload>| {
        // 1. Viewport width dimension
        let mut rk = orig_key;
        let mut rc = orig_chain;
        let mut decl_deferred = false;

        if let Some(w) = ctx.viewport_width {
            if !orig_key.matches_width(w) || !rc.matches_viewport_width(w) {
                return;
            }
            rk = VariantKey(rk.0 & !VariantKey::BREAKPOINT_MASK);
            if rc.contains_viewport_query() {
                rc = rc.without_viewport_queries();
            }
        } else if orig_key.has_breakpoints() || rc.contains_viewport_query() {
            decl_deferred = true;
        }

        // 2. Dark mode dimension
        if let Some(dark) = ctx.is_dark {
            if (orig_key.has_dark() || (ctx.selector_ctx.is_none() && rc.contains_self_dark()))
                && !dark
            {
                return;
            }
            rk = rk.without(VariantKey::DARK);
            if ctx.selector_ctx.is_none() && rc.contains_self_dark() {
                rc = rc.without_self_dark();
            }
        } else if orig_key.has_dark() || rc.contains_self_dark() {
            decl_deferred = true;
        }

        // 3. Interactive states dimension
        if let Some(states) = ctx.active_states {
            if !orig_key.matches_states(states) {
                return;
            }
            rk = VariantKey(rk.0 & !VariantKey::STATE_MASK);
        } else if orig_key.has_states() {
            decl_deferred = true;
        }

        // 4. Extended selector / media chain dimension
        if !rc.is_empty() {
            if let Some(sctx) = ctx.selector_ctx {
                if !sctx.matches_chain(&rc) {
                    return;
                }
                rc = SelectorChain::EMPTY;
            } else if let Some(vp) = ctx.media_vp {
                let mut next_chain = SelectorChain::EMPTY;
                let mut rejected = false;
                for atom in rc.iter() {
                    if let SelectorAtom::Media(pref) = atom {
                        if pref != MediaPref::Starting {
                            if !vp_matches_media(vp, pref) {
                                rejected = true;
                                break;
                            }
                            continue;
                        }
                    }
                    if let Some(pushed) = next_chain.push(atom) {
                        next_chain = pushed;
                    }
                }
                if rejected {
                    return;
                }
                rc = next_chain;
                if !rc.is_empty() {
                    decl_deferred = true;
                }
            } else {
                decl_deferred = true;
            }
        }

        let changed = rk != orig_key || rc != orig_chain;

        // 5. Theme-variable resolution or concrete op application
        if let Some(payload) = theme_payload {
            if payload.target == ThemeVarTarget::CustomProperty {
                if decl_deferred {
                    has_deferred = true;
                    let set = retained.get_or_insert_with(make_owned_set);
                    let ck = recompute_retained_cascade(set, orig_cascade, rk, &rc, changed);
                    let cidx = set.intern_chain(rc);
                    let tidx = set.intern_theme_var(payload);
                    set.decls.push(Decl::theme_var(rk, cidx, tidx, ck));
                } else {
                    applied_any = true;
                    if let Some(set) = retained.as_mut() {
                        let ck = recompute_retained_cascade(set, orig_cascade, rk, &rc, changed);
                        let cidx = set.intern_chain(rc);
                        let tidx = set.intern_theme_var(payload);
                        set.decls.push(Decl::theme_var(rk, cidx, tidx, ck));
                    }
                }
            } else if let Some(themes) = eff_themes {
                if !decl_deferred {
                    resolve_payload_ops_vp(themes, &payload, vp_w, vp_h, |resolved_op| {
                        out.apply_op_dir(resolved_op, eff_dir);
                        applied_any = true;
                        if let Some(set) = retained.as_mut() {
                            let ck =
                                recompute_retained_cascade(set, orig_cascade, rk, &rc, changed);
                            let cidx = set.intern_chain(rc);
                            set.decls.push(Decl::concrete(rk, cidx, ck, resolved_op));
                        }
                    });
                } else {
                    has_deferred = true;
                    let set = retained.get_or_insert_with(make_owned_set);
                    let cidx = set.intern_chain(rc);
                    resolve_payload_ops_vp(themes, &payload, vp_w, vp_h, |resolved_op| {
                        let ck = recompute_retained_cascade(set, orig_cascade, rk, &rc, changed);
                        set.decls.push(Decl::concrete(rk, cidx, ck, resolved_op));
                    });
                }
            } else {
                has_deferred = true;
                let set = retained.get_or_insert_with(make_owned_set);
                let ck = recompute_retained_cascade(set, orig_cascade, rk, &rc, changed);
                let cidx = set.intern_chain(rc);
                let tidx = set.intern_theme_var(payload);
                set.decls.push(Decl::theme_var(rk, cidx, tidx, ck));
            }
        } else if !decl_deferred {
            out.apply_op_dir(op, eff_dir);
            applied_any = true;
            if let Some(set) = retained.as_mut() {
                let ck = recompute_retained_cascade(set, orig_cascade, rk, &rc, changed);
                let cidx = set.intern_chain(rc);
                set.decls.push(Decl::concrete(rk, cidx, ck, op));
            }
        } else {
            has_deferred = true;
            let set = retained.get_or_insert_with(make_owned_set);
            let ck = recompute_retained_cascade(set, orig_cascade, rk, &rc, changed);
            let cidx = set.intern_chain(rc);
            set.decls.push(Decl::concrete(rk, cidx, ck, op));
        }
    };

    if !has_inherited {
        // Fast path: zero sort, zero extra buffer; `non_pseudo` is already in canonical CascadeKey order.
        for &d in non_pseudo {
            let orig_chain = if d.chain_idx == 0 {
                SelectorChain::EMPTY
            } else {
                chains
                    .get((d.chain_idx - 1) as usize)
                    .copied()
                    .unwrap_or(SelectorChain::EMPTY)
            };
            let theme_payload = if d.theme_idx != 0 {
                let Some(p) = theme_vars.get((d.theme_idx - 1) as usize).copied() else {
                    continue;
                };
                Some(p)
            } else {
                None
            };
            eval_one(d.key, orig_chain, d.cascade, d.op, theme_payload);
        }
    } else {
        // Unified own (`origin = 0`) + `*:*` (`origin = 1`) + `**:*` (`origin = 2 + depth`)
        // cascade merge matching real Tailwind CSS v4 `@layer utilities` where `:is(& > *)`
        // and `:is(& *)` carry identical `(0,1,0)` class specificity and appear after unprefixed
        // utilities in source order (`own < *: < outer **: < inner **:`).
        let mut combined: Vec<(u16, VariantKey, SelectorChain, CascadeKey, StyleOp, Option<ThemeVarPayload>)> =
            Vec::with_capacity(ctx.desc_decls.len() + ctx.direct_decls.len() + non_pseudo.len());
        for &inh in ctx.desc_decls {
            if inh.chain.contains_pseudo() {
                continue;
            }
            let origin = inh.ancestor_depth.saturating_add(2);
            combined.push((origin, inh.key, inh.chain, inh.cascade, inh.op, inh.theme_var));
        }
        for &inh in ctx.direct_decls {
            if inh.chain.contains_pseudo() {
                continue;
            }
            combined.push((1, inh.key, inh.chain, inh.cascade, inh.op, inh.theme_var));
        }
        for &d in non_pseudo {
            let orig_chain = if d.chain_idx == 0 {
                SelectorChain::EMPTY
            } else {
                chains
                    .get((d.chain_idx - 1) as usize)
                    .copied()
                    .unwrap_or(SelectorChain::EMPTY)
            };
            let theme_payload = if d.theme_idx != 0 {
                let Some(p) = theme_vars.get((d.theme_idx - 1) as usize).copied() else {
                    continue;
                };
                Some(p)
            } else {
                None
            };
            combined.push((0, d.key, orig_chain, d.cascade, d.op, theme_payload));
        }
        combined.sort_by_key(|&(origin, _, _, ck, _, _)| {
            // Both own `.child` and Tailwind v4 `:is(.parent > *)` / `:is(.parent *)` carry
            // equal `(0,1,0)` base class specificity, with any pseudo-class/attribute variants
            // already reflected in `ck.head`. At equal `(head, vp_rank, cq_rank)`, Tailwind v4
            // emits unprefixed utilities (`origin = 0`) before `*:` (`origin = 1`) before `**:`
            // (`origin >= 2`).
            (
                ck.head,
                ck.vp_rank,
                ck.cq_rank,
                origin,
                ck.merge_layer,
                ck.prop_order,
                ck.source_order,
            )
        });
        for (_, key, ch, ck, op, theme_payload) in combined {
            eval_one(key, ch, ck, op, theme_payload);
        }
    }

    // Attach retained decls / pseudo-element decls / markers.
    let has_inherited_pseudo = has_inherited
        && (ctx.desc_decls.iter().any(|d| d.chain.contains_pseudo())
            || ctx.direct_decls.iter().any(|d| d.chain.contains_pseudo()));
    if let Some(mut set) = retained {
        // Retain surviving pseudo decls (filtering/stripping resolved viewport/dark/media/theme
        // and recomputing their CascadeKey when stripped), including inherited `*:before:` / `**:after:`.
        retain_pseudo_decls_into_set(&mut set, pseudo_slice, chains, theme_vars, ctx);
        if set.decls.is_empty() && set.markers.is_empty() {
            out.decls = if rtl_dir {
                DeclStorage::ResolvedRtl
            } else {
                DeclStorage::None
            };
        } else {
            set.sort_canonical();
            out.decls = DeclStorage::Owned(Box::new(set));
        }
    } else if !has_deferred {
        // Zero-allocation final-frame selector path (when `ctx.drop_resolved_decls == true`)!
        // Disable raw `StaticPseudoOrMarkers` reuse whenever any pseudo declaration carries a
        // condition evaluated by `ctx` (viewport/breakpoint, dark, media, or active `@theme`),
        // or when inherited `*:before:` / `**:after:` pseudo declarations are present,
        // ensuring `Static` (`tw!()`) and `Owned` (`parse_classes()`) resolve identically.
        let static_pseudo_needs_eval = has_inherited_pseudo
            || (!pseudo_slice.is_empty()
                && pseudo_slice.iter().any(|d| {
                    let chain = if d.chain_idx == 0 {
                        SelectorChain::EMPTY
                    } else {
                        chains
                            .get((d.chain_idx - 1) as usize)
                            .copied()
                            .unwrap_or(SelectorChain::EMPTY)
                    };
                    (ctx.themes.is_some() && d.theme_idx != 0)
                        || (ctx.viewport_width.is_some()
                            && (d.key.has_breakpoints() || chain.contains_viewport_query()))
                        || (ctx.is_dark.is_some()
                            && (d.key.has_dark()
                                || (ctx.selector_ctx.is_none() && chain.contains_self_dark())))
                        || (ctx.media_vp.is_some() && chain.contains_media_pref())
                }));
        if let Some(c) = static_compiled.filter(|_| !static_pseudo_needs_eval) {
            if c.ext.is_some_and(|e| e.pseudo_mask != 0 || !e.markers.is_empty()) {
                out.decls = DeclStorage::StaticPseudoOrMarkers {
                    style: c,
                    resolved_rtl: rtl_dir,
                };
            } else if rtl_dir {
                out.decls = DeclStorage::ResolvedRtl;
            }
        } else if !pseudo_slice.is_empty() || !markers.is_empty() || has_inherited_pseudo {
            let mut set = OwnedDeclSet {
                decls: Vec::with_capacity(pseudo_slice.len()),
                chains: Vec::new(),
                theme_vars: Vec::new(),
                markers,
                max_layer: 0,
                next_source_order: 0,
                first_pseudo: 0,
                variant_key_union: 0,
                decl_flags: 0,
                resolved_rtl: rtl_dir,
                has_unbacked_snapshot: src_unbacked,
            };
            retain_pseudo_decls_into_set(&mut set, pseudo_slice, chains, theme_vars, ctx);
            if set.decls.is_empty() && set.markers.is_empty() {
                out.decls = if rtl_dir {
                    DeclStorage::ResolvedRtl
                } else {
                    DeclStorage::None
                };
            } else {
                set.sort_canonical();
                out.decls = DeclStorage::Owned(Box::new(set));
            }
        } else if rtl_dir {
            out.decls = DeclStorage::ResolvedRtl;
        }
    }

    if applied_any
        || replay_from_scratch
        || has_deferred
        || rtl_dir
        || preserve_all_decls
        || has_inherited_pseudo
    {
        out.recompute_features();
    } else {
        let mut f = out.hot.features;
        f = FeatureFlags(
            f.0 & !(FeatureFlags::HAS_SELECTOR_STATE.0
                | FeatureFlags::HAS_PSEUDO_ELEMENT.0
                | FeatureFlags::HAS_DARK_VARIANT.0),
        );
        if !out.decls.pseudo_decls().is_empty() {
            f = f.union(FeatureFlags::HAS_PSEUDO_ELEMENT);
        }
        if !out.decls.markers().is_empty() {
            f = f.union(FeatureFlags::HAS_SELECTOR_STATE);
        }
        out.hot.features = f;
    }
    out
}

/// Retains surviving pseudo-element declarations into `set`, filtering/stripping already
/// evaluated viewport/dark/media dimensions and resolving `@theme` bindings when `ctx.themes` is
/// active (shared by both partial retention and `drop_resolved_decls == true` evaluation).
fn retain_pseudo_decls_into_set(
    set: &mut OwnedDeclSet,
    pseudo_slice: &[Decl],
    chains: &[SelectorChain],
    theme_vars: &[ThemeVarPayload],
    ctx: &EvalCtx<'_>,
) {
    let mut push_one = |orig_key: VariantKey,
                        orig_chain: SelectorChain,
                        orig_cascade: CascadeKey,
                        op: StyleOp,
                        theme_payload: Option<ThemeVarPayload>,
                        force_monotonic: bool| {
        let mut rk = orig_key;
        let mut rc = orig_chain;
        if let Some(w) = ctx.viewport_width {
            if !orig_key.matches_width(w) || !rc.matches_viewport_width(w) {
                return;
            }
            rk = VariantKey(rk.0 & !VariantKey::BREAKPOINT_MASK);
            if rc.contains_viewport_query() {
                rc = rc.without_viewport_queries();
            }
        }
        if let Some(dark) = ctx.is_dark {
            if (orig_key.has_dark() || (ctx.selector_ctx.is_none() && rc.contains_self_dark()))
                && !dark
            {
                return;
            }
            rk = rk.without(VariantKey::DARK);
            if ctx.selector_ctx.is_none() && rc.contains_self_dark() {
                rc = rc.without_self_dark();
            }
        }
        if let Some(vp) = ctx.media_vp {
            if rc.contains_media_pref() {
                let mut next_chain = SelectorChain::EMPTY;
                let mut rejected = false;
                for atom in rc.iter() {
                    if let SelectorAtom::Media(pref) = atom {
                        if pref != MediaPref::Starting {
                            if !vp_matches_media(vp, pref) {
                                rejected = true;
                                break;
                            }
                            continue;
                        }
                    }
                    if let Some(pushed) = next_chain.push(atom) {
                        next_chain = pushed;
                    }
                }
                if rejected {
                    return;
                }
                rc = next_chain;
            }
        }
        let changed = force_monotonic || rk != orig_key || rc != orig_chain;
        if let Some(payload) = theme_payload {
            if let Some(themes) = ctx.themes {
                let cidx = set.intern_chain(rc);
                resolve_payload_ops(themes, &payload, |resolved_op| {
                    let ck = recompute_retained_cascade(set, orig_cascade, rk, &rc, changed);
                    set.decls.push(Decl::concrete(rk, cidx, ck, resolved_op));
                });
            } else {
                let ck = recompute_retained_cascade(set, orig_cascade, rk, &rc, changed);
                let cidx = set.intern_chain(rc);
                let tidx = set.intern_theme_var(payload);
                set.decls.push(Decl::theme_var(rk, cidx, tidx, ck));
            }
        } else {
            let ck = recompute_retained_cascade(set, orig_cascade, rk, &rc, changed);
            let cidx = set.intern_chain(rc);
            set.decls.push(Decl::concrete(rk, cidx, ck, op));
        }
    };

    let has_inherited_pseudo = ctx.desc_decls.iter().any(|d| d.chain.contains_pseudo())
        || ctx.direct_decls.iter().any(|d| d.chain.contains_pseudo());

    if !has_inherited_pseudo {
        for &d in pseudo_slice {
            let orig_chain = if d.chain_idx == 0 {
                SelectorChain::EMPTY
            } else {
                chains
                    .get((d.chain_idx - 1) as usize)
                    .copied()
                    .unwrap_or(SelectorChain::EMPTY)
            };
            let theme_payload = if d.theme_idx != 0 {
                let Some(p) = theme_vars.get((d.theme_idx - 1) as usize).copied() else {
                    continue;
                };
                Some(p)
            } else {
                None
            };
            push_one(d.key, orig_chain, d.cascade, d.op, theme_payload, false);
        }
        return;
    }

    struct PseudoEntry {
        origin: u16,
        key: VariantKey,
        chain: SelectorChain,
        cascade: CascadeKey,
        op: StyleOp,
        theme_var: Option<ThemeVarPayload>,
    }

    let mut combined: Vec<PseudoEntry> =
        Vec::with_capacity(pseudo_slice.len() + ctx.desc_decls.len() + ctx.direct_decls.len());
    for &inh in ctx.desc_decls {
        if !inh.chain.contains_pseudo() {
            continue;
        }
        let origin = inh.ancestor_depth.saturating_add(2);
        combined.push(PseudoEntry {
            origin,
            key: inh.key,
            chain: inh.chain,
            cascade: inh.cascade,
            op: inh.op,
            theme_var: inh.theme_var,
        });
    }
    for &inh in ctx.direct_decls {
        if !inh.chain.contains_pseudo() {
            continue;
        }
        combined.push(PseudoEntry {
            origin: 1,
            key: inh.key,
            chain: inh.chain,
            cascade: inh.cascade,
            op: inh.op,
            theme_var: inh.theme_var,
        });
    }
    for &d in pseudo_slice {
        let orig_chain = if d.chain_idx == 0 {
            SelectorChain::EMPTY
        } else {
            chains
                .get((d.chain_idx - 1) as usize)
                .copied()
                .unwrap_or(SelectorChain::EMPTY)
        };
        let theme_payload = if d.theme_idx != 0 {
            let Some(p) = theme_vars.get((d.theme_idx - 1) as usize).copied() else {
                continue;
            };
            Some(p)
        } else {
            None
        };
        combined.push(PseudoEntry {
            origin: 0,
            key: d.key,
            chain: orig_chain,
            cascade: d.cascade,
            op: d.op,
            theme_var: theme_payload,
        });
    }
    combined.sort_by_key(|e| {
        (
            e.cascade.head,
            e.cascade.vp_rank,
            e.cascade.cq_rank,
            e.origin,
            e.cascade.merge_layer,
            e.cascade.prop_order,
            e.cascade.source_order,
        )
    });
    for e in combined {
        push_one(e.key, e.chain, e.cascade, e.op, e.theme_var, e.origin > 0);
    }
}

/// Evaluates all matching declarations targeting `ctx.pseudo` in ONE zero-sort linear pass.
pub fn evaluate_pseudo(style: &StyleRef<'_>, ctx: &EvalCtx<'_>) -> Option<IssStyle> {
    let target_pseudo = ctx.pseudo?;
    if !style.has_pseudo_element(target_pseudo) {
        return None;
    }
    let eff_dir = ctx.direction.unwrap_or(if style.rtl_flipped() {
        IssDirection::Rtl
    } else {
        IssDirection::Ltr
    });
    let pseudo_decls = style.pseudo_decls();
    let chains = style.chains();
    let theme_vars = style.theme_vars();
    let states_key = ctx.active_states.unwrap_or(VariantKey::BASE);
    let is_dark_active = ctx.is_dark.unwrap_or(false);

    let mut out = IssStyle::EMPTY;
    let mut matched_any = false;

    for &d in pseudo_decls {
        if d.chain_idx == 0 {
            continue;
        }
        let Some(chain) = chains.get((d.chain_idx - 1) as usize) else {
            continue;
        };
        if chain.pseudo != Some(target_pseudo) {
            continue;
        }
        if d.key.0 != 0 {
            if !d.key.matches_states(states_key) {
                continue;
            }
            if let Some(w) = ctx.viewport_width {
                if !d.key.matches_width(w) {
                    continue;
                }
            } else if d.key.has_breakpoints() {
                continue;
            }
            if d.key.has_dark() && !is_dark_active {
                continue;
            }
        }
        let chain_ok = chain.len == 1
            || chain.iter().all(|a| match a {
                SelectorAtom::Pseudo(_) => true,
                SelectorAtom::Media(pref) if pref != MediaPref::Starting => {
                    if let Some(vp) = ctx.media_vp {
                        vp_matches_media(vp, pref)
                    } else if let Some(sctx) = ctx.selector_ctx {
                        sctx.matches_atom_ref(&a)
                    } else {
                        match pref {
                            MediaPref::Rtl => eff_dir.is_rtl(),
                            MediaPref::Ltr => !eff_dir.is_rtl(),
                            _ => false,
                        }
                    }
                }
                SelectorAtom::ViewportMin(le) => {
                    if let Some(w) = ctx.viewport_width {
                        w >= px_from_le_bytes(le)
                    } else {
                        ctx.selector_ctx.is_some_and(|sctx| sctx.matches_atom_ref(&a))
                    }
                }
                SelectorAtom::ViewportMax(le) => {
                    if let Some(w) = ctx.viewport_width {
                        w < px_from_le_bytes(le)
                    } else {
                        ctx.selector_ctx.is_some_and(|sctx| sctx.matches_atom_ref(&a))
                    }
                }
                SelectorAtom::SelfState(SimpleState::Dark) => {
                    if let Some(d) = ctx.is_dark {
                        d
                    } else {
                        ctx.selector_ctx.is_some_and(|sctx| sctx.matches_atom_ref(&a))
                    }
                }
                _ => ctx.selector_ctx.is_some_and(|sctx| sctx.matches_atom_ref(&a)),
            });
        if !chain_ok {
            continue;
        }
        if d.theme_idx != 0 {
            if let Some(themes) = ctx.themes {
                if let Some(payload) = theme_vars.get((d.theme_idx - 1) as usize) {
                    resolve_payload_ops(themes, payload, |op| {
                        out.apply_op_dir(op, eff_dir);
                        matched_any = true;
                    });
                }
            }
        } else {
            out.apply_op_dir(d.op, eff_dir);
            matched_any = true;
        }
    }

    if !matched_any {
        return None;
    }
    if eff_dir.is_rtl() {
        out.decls.set_resolved_rtl(true);
    }
    out.recompute_features();
    Some(out)
}

/// Forwards nested multi-combinator inherited declarations (such as `**:*:bg-red-500`,
/// `*:*:bg-red-500`, or `**:hover:*:bg-red-500`) from `incoming` onto `out` when an intermediate
/// node matches the prefix before the inner combinator.
pub fn forward_nested_inherited(
    incoming: &[InheritedDecl],
    parent_ctx: &SelectorEvalContext,
    direct_only: bool,
    out: &mut Vec<InheritedDecl>,
) {
    for &inh in incoming {
        let Some((parent_chain, child_chain)) = inh.chain.split_at_child_combinator(direct_only)
        else {
            continue;
        };
        if !inh.key.matches_states(parent_ctx.self_states.to_variant_key()) {
            continue;
        }
        if let Some(is_dark) = parent_ctx.is_dark {
            if inh.key.has_dark() && !is_dark {
                continue;
            }
        }
        if let Some(w) = parent_ctx.viewport_width {
            if !inh.key.matches_width(w) {
                continue;
            }
        }
        if !parent_chain.is_empty() && !parent_ctx.matches_chain(&parent_chain) {
            continue;
        }
        let mut rk = VariantKey(inh.key.0 & !VariantKey::STATE_MASK);
        if parent_ctx.is_dark.is_some() {
            rk = rk.without(VariantKey::DARK);
        }
        if parent_ctx.viewport_width.is_some() {
            rk = VariantKey(rk.0 & !VariantKey::BREAKPOINT_MASK);
        }
        out.push(InheritedDecl {
            key: rk,
            chain: child_chain,
            cascade: inh.cascade,
            op: inh.op,
            theme_var: inh.theme_var,
            ancestor_depth: inh.ancestor_depth,
        });
    }
}

impl<'a> StyleRef<'a> {
    /// Evaluates responsive, dark, interactive, and all extended selector variants
    /// (`group-*`, `peer-*`, structural, `has-*`, `not-*`, `in-*`, `max-*`, arbitrary breakpoints,
    /// and `@container` queries) against `ctx`.
    #[inline]
    pub fn resolve_with_selector_ctx(&self, ctx: &SelectorEvalContext) -> IssStyle {
        let eval_ctx = EvalCtx::from_selector_ctx(ctx);
        evaluate(self, &eval_ctx)
    }

    /// Fast O(1) check returning `true` only when this style carries `*:*` direct-child entries.
    #[inline]
    pub fn has_direct_child_entries(&self) -> bool {
        self.has_direct_child_combinator()
    }

    fn extract_inherited_entries(
        &self,
        direct_only: bool,
        parent_ctx: Option<&SelectorEvalContext>,
    ) -> Vec<InheritedDecl> {
        let has_comb = if direct_only {
            self.has_direct_child_combinator()
        } else {
            self.has_descendant_combinator()
        };
        if !has_comb {
            return Vec::new();
        }
        let chains = self.chains();
        if chains.is_empty() {
            return Vec::new();
        }
        let theme_vars = self.theme_vars();
        let mut out = Vec::new();
        for d in self.decls() {
            if d.chain_idx == 0 {
                continue;
            }
            let Some(ch) = chains.get((d.chain_idx - 1) as usize) else {
                continue;
            };
            let Some((parent_chain, child_chain)) = ch.split_at_child_combinator(direct_only)
            else {
                continue;
            };
            let (out_key, out_chain) = if let Some(pctx) = parent_ctx {
                // Evaluate parent-scoped conditions (`hover:*:`, `focus:*:`, `disabled:*:`,
                // `dark:*:`, `md:*:`, `first:*:`, `group-hover:*:`, `data-[open]:*:`, `@md:*:`)
                // against the parent/ancestor context and strip them before forwarding to children.
                if !d.key.matches_states(pctx.self_states.to_variant_key()) {
                    continue;
                }
                if let Some(is_dark) = pctx.is_dark {
                    if d.key.has_dark() && !is_dark {
                        continue;
                    }
                }
                if let Some(w) = pctx.viewport_width {
                    if !d.key.matches_width(w) {
                        continue;
                    }
                }
                if !parent_chain.is_empty() && !pctx.matches_chain(&parent_chain) {
                    continue;
                }
                let mut rk = VariantKey(d.key.0 & !VariantKey::STATE_MASK);
                if pctx.is_dark.is_some() {
                    rk = rk.without(VariantKey::DARK);
                }
                if pctx.viewport_width.is_some() {
                    rk = VariantKey(rk.0 & !VariantKey::BREAKPOINT_MASK);
                }
                (rk, child_chain)
            } else {
                let Some(rest) = ch.without_child_combinator(direct_only) else {
                    continue;
                };
                (d.key, rest)
            };
            let theme_var = if d.theme_idx != 0 {
                let Some(p) = theme_vars.get((d.theme_idx - 1) as usize).copied() else {
                    continue;
                };
                Some(p)
            } else {
                None
            };
            // Preserve the full non-combinator variant specificity/band (e.g. `hover:*:` keeps
            // STATE band specificity 1 while `*:bg-*` keeps BASE band specificity 0) so cascade
            // ordering matches Tailwind CSS v4.
            let cascade_chain = ch
                .without_child_combinator(direct_only)
                .unwrap_or(child_chain);
            let mut cascade = CascadeKey::from_variant(
                d.key,
                &cascade_chain,
                d.cascade.prop_order,
                d.cascade.source_order,
            )
            .with_important(d.cascade.is_important());
            cascade.merge_layer = d.cascade.merge_layer;
            out.push(InheritedDecl {
                key: out_key,
                chain: out_chain,
                cascade,
                op: d.op,
                theme_var,
                ancestor_depth: 0,
            });
        }
        out
    }

    /// Extracts lossless direct-child (`*:*`) declarations evaluated against the parent's
    /// [`SelectorEvalContext`]. Parent-scoped prefixes before `*:` are evaluated and stripped;
    /// child-scoped prefixes after `*:` are retained for the child to evaluate.
    pub fn direct_child_entries_for_ctx(
        &self,
        parent_ctx: &SelectorEvalContext,
    ) -> Vec<InheritedDecl> {
        self.extract_inherited_entries(true, Some(parent_ctx))
    }

    /// Extracts lossless all-descendant (`**:*`) declarations evaluated against the ancestor's
    /// [`SelectorEvalContext`]. Ancestor-scoped prefixes before `**:` are evaluated and stripped;
    /// descendant-scoped prefixes after `**:` are retained for descendants to evaluate.
    pub fn descendant_entries_for_ctx(
        &self,
        parent_ctx: &SelectorEvalContext,
    ) -> Vec<InheritedDecl> {
        self.extract_inherited_entries(false, Some(parent_ctx))
    }

    /// Extracts lossless direct-child (`*:*`) declarations with the leading `DirectChild`
    /// combinator stripped, preserving `CascadeKey` and live theme-variable payloads.
    pub fn direct_child_entries(&self) -> Vec<InheritedDecl> {
        self.extract_inherited_entries(true, None)
    }

    /// Extracts lossless all-descendant (`**:*`) declarations with the leading `AllDescendants`
    /// combinator stripped, preserving `CascadeKey` and live theme-variable payloads.
    pub fn descendant_entries(&self) -> Vec<InheritedDecl> {
        self.extract_inherited_entries(false, None)
    }

    /// Zero-copy fast path: returns `self` unchanged in **0 ns** when no responsive/dark variants exist.
    #[inline]
    pub fn resolve(self, viewport_width: f32, is_dark: bool) -> StyleRef<'a> {
        let ctx = EvalCtx {
            viewport_width: Some(viewport_width),
            is_dark: Some(is_dark),
            ..EvalCtx::default()
        };
        evaluate_ref(self, &ctx)
    }

    /// Resolves responsive breakpoints, `dark:` mode, and active interactive states
    /// (`hover`, `focus`, `focus-visible`, `active`, `disabled`) across all 15 Tailwind sections.
    #[inline]
    pub fn resolve_with_states(
        self,
        viewport_width: f32,
        is_dark: bool,
        active_states: VariantKey,
    ) -> StyleRef<'a> {
        let ctx = EvalCtx {
            viewport_width: Some(viewport_width),
            is_dark: Some(is_dark),
            active_states: Some(active_states),
            ..EvalCtx::default()
        };
        evaluate_ref(self, &ctx)
    }

    /// Resolves responsive breakpoints (`sm:`..`2xl:`) in **0 ns** when no breakpoint variants exist.
    #[inline]
    pub fn resolve_for_width(self, viewport_width: f32) -> StyleRef<'a> {
        let ctx = EvalCtx {
            viewport_width: Some(viewport_width),
            ..EvalCtx::default()
        };
        evaluate_ref(self, &ctx)
    }

    /// Resolves `dark:` overrides in **0 ns** when no dark variants exist.
    #[inline]
    pub fn resolve_dark(self, is_dark: bool) -> StyleRef<'a> {
        let ctx = EvalCtx {
            is_dark: Some(is_dark),
            ..EvalCtx::default()
        };
        evaluate_ref(self, &ctx)
    }

    #[inline]
    pub fn mix<'b>(self, other: impl Into<StyleRef<'b>>) -> IssStyle {
        self.into_owned().mix(other)
    }

    #[inline]
    pub fn merge<'b>(self, other: impl Into<StyleRef<'b>>) -> IssStyle {
        self.mix(other)
    }
}

impl IssStyle {
    /// Resolves responsive breakpoints (`base -> sm -> md -> lg -> xl -> 2xl`).
    #[inline]
    pub fn resolve_for_width(&self, viewport_width: f32) -> ResolvedStyle {
        self.as_style_ref().resolve_for_width(viewport_width).into_owned()
    }

    /// Resolves `dark:` overrides according to `is_dark`.
    #[inline]
    pub fn resolve_dark(&self, is_dark: bool) -> ResolvedStyle {
        self.as_style_ref().resolve_dark(is_dark).into_owned()
    }

    /// Resolves both responsive breakpoints and `dark:` overrides in one pass.
    #[inline]
    pub fn resolve(&self, viewport_width: f32, is_dark: bool) -> ResolvedStyle {
        self.as_style_ref()
            .resolve(viewport_width, is_dark)
            .into_owned()
    }

    /// Resolves responsive breakpoints, `dark:` mode, and active interactive states
    /// (`hover`, `focus`, `focus-visible`, `active`, `disabled`) across all 15 Tailwind sections.
    #[inline]
    pub fn resolve_with_states(
        &self,
        viewport_width: f32,
        is_dark: bool,
        active_states: VariantKey,
    ) -> ResolvedStyle {
        self.as_style_ref()
            .resolve_with_states(viewport_width, is_dark, active_states)
            .into_owned()
    }

    /// Evaluates all standard and extended selector variants against `ctx`.
    #[inline]
    pub fn resolve_with_selector_ctx(&self, ctx: &SelectorEvalContext) -> ResolvedStyle {
        self.as_style_ref().resolve_with_selector_ctx(ctx)
    }
}
