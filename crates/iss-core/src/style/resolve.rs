//! Responsive, dark-mode, and interactive variant resolution plus [`IssStyle::mix`].

use super::*;

/// Unified Tailwind CSS v4 cascade sort key for viewport/container/dark/state/important variants.
///
/// Ordering:
/// 1. Non-important (`0`) before `!important` (`1`)
/// 2. Non-state (`0`) before interactive states (`1`)
/// 3. Non-dark (`0`) before `dark:` (`1`)
/// 4. Ascending min-width threshold (`sm` < `md` < `lg`, `@3xs` < `@sm`, `min-[320px]` < `sm`)
/// 5. Descending max-width threshold (`max-lg` < `max-sm`, `@max-md` < `@max-xs`), and range
///    queries (`sm:max-lg`) after bare min queries (`sm`).
pub(crate) type QueryCascadeKey = (u8, u8, u8, i32, i32);

pub(crate) fn query_cascade_key(key: VariantKey, chain: &SelectorChain) -> QueryCascadeKey {
    let imp = u8::from(key.has_important());
    let states = u8::from(key.has_states());
    let dark = u8::from(key.has_dark());
    let mut min_px: f32 = key.min_width_px().unwrap_or(0.0);
    let mut max_px: Option<f32> = None;
    for atom in chain.iter() {
        match atom {
            SelectorAtom::ViewportMin(px_le) | SelectorAtom::ContainerMin { px_le, .. } => {
                let p = px_from_le_bytes(px_le);
                if p > min_px {
                    min_px = p;
                }
            }
            SelectorAtom::ViewportMax(px_le) | SelectorAtom::ContainerMax { px_le, .. } => {
                let p = px_from_le_bytes(px_le);
                max_px = Some(match max_px {
                    Some(prev) => prev.min(p),
                    None => p,
                });
            }
            _ => {}
        }
    }
    let min_q = (min_px * 10.0).round() as i32;
    let max_key = match max_px {
        Some(m) => 1_000_000i32.saturating_sub((m * 10.0).round() as i32),
        None => 0,
    };
    (imp, states, dark, min_q, max_key)
}

fn has_context_variants(
    variants: &[VariantEntry],
    extended: &[ExtendedVariantEntry],
    check_bp: bool,
    check_dark: bool,
    check_states: bool,
) -> bool {
    let mut mask: u16 = 0;
    if check_bp {
        mask |= VariantKey::BREAKPOINT_MASK;
    }
    if check_dark {
        mask |= VariantKey::DARK.0;
    }
    if check_states {
        mask |= VariantKey::STATE_MASK;
    }
    for e in variants {
        if (e.key.0 & mask) != 0 {
            return true;
        }
    }
    for e in extended {
        if (e.key.0 & mask) != 0 {
            return true;
        }
        if check_bp && e.chain.contains_viewport_query() {
            return true;
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn resolve_into_owned_storage(
    hot: HotStyle,
    cold: ColdStorage,
    typo: ColdTypoStorage,
    variants: &[VariantEntry],
    extended: &[ExtendedVariantEntry],
    markers: &SelectorMarkers,
    viewport_width: Option<f32>,
    is_dark: Option<bool>,
    active_states: Option<VariantKey>,
) -> IssStyle {
    let mut out = IssStyle {
        hot,
        cold,
        typo,
        variants: VariantStorage::None,
    };

    let resolve_states = active_states.is_some();
    let states = active_states.unwrap_or(VariantKey::BASE);
    let has_ext_viewport =
        viewport_width.is_some() && extended.iter().any(|e| e.chain.contains_viewport_query());

    let mut has_remaining = false;
    let mut any_state_entries = false;

    if has_ext_viewport {
        // Unified cascade replay when extended viewport queries (`max-*`, `min-[...]`, `max-[...]`,
        // or ranges like `sm:max-lg:`) coexist with standard `sm:`..`2xl:` variants.
        let mut matched: Vec<(QueryCascadeKey, StyleOp)> = Vec::new();
        for entry in variants {
            let entry_has_states = entry.key.has_states();
            if entry_has_states {
                any_state_entries = true;
            }
            let bp_ok = match viewport_width {
                Some(w) => entry.key.matches_width(w),
                None => !entry.key.has_breakpoints(),
            };
            let dark_ok = match is_dark {
                Some(dark) => !entry.key.has_dark() || dark,
                None => !entry.key.has_dark(),
            };
            let state_ok = if resolve_states {
                entry.key.matches_states(states)
            } else {
                !entry_has_states
            };
            if bp_ok && dark_ok && state_ok {
                matched.push((query_cascade_key(entry.key, &SelectorChain::EMPTY), entry.op));
            }
            if entry_has_states || viewport_width.is_none() || is_dark.is_none() {
                has_remaining = true;
            }
        }
        let vw = viewport_width.unwrap_or(0.0);
        for entry in extended {
            if !entry.chain.is_pure_viewport_chain() {
                continue;
            }
            let entry_has_states = entry.key.has_states();
            if entry_has_states {
                any_state_entries = true;
            }
            let bp_ok = entry.key.matches_width(vw) && entry.chain.matches_viewport_width(vw);
            let dark_ok = match is_dark {
                Some(dark) => !entry.key.has_dark() || dark,
                None => !entry.key.has_dark(),
            };
            let state_ok = if resolve_states {
                entry.key.matches_states(states)
            } else {
                !entry_has_states
            };
            if bp_ok && dark_ok && state_ok {
                matched.push((query_cascade_key(entry.key, &entry.chain), entry.op));
            }
        }
        matched.sort_by_key(|(k, _)| *k);
        for (_, op) in matched {
            out.apply_op_raw(op);
        }
    } else {
        let mut rank_mask: u64 = 0;

        for entry in variants {
            let entry_has_states = entry.key.has_states();
            if entry_has_states {
                any_state_entries = true;
            }
            let bp_ok = match viewport_width {
                Some(w) => entry.key.matches_width(w),
                None => !entry.key.has_breakpoints(),
            };
            let dark_ok = match is_dark {
                Some(dark) => !entry.key.has_dark() || dark,
                None => !entry.key.has_dark(),
            };
            let state_ok = if resolve_states {
                entry.key.matches_states(states)
            } else {
                !entry_has_states
            };
            if bp_ok && dark_ok && state_ok {
                let ctx = entry.key.cascade_rank();
                let rank = if entry.key.has_important() {
                    let base = ctx - 12;
                    if entry_has_states { 36 + base } else { 24 + base }
                } else if entry_has_states {
                    12 + ctx
                } else {
                    ctx
                };
                rank_mask |= 1u64 << rank;
            }
            if entry_has_states || viewport_width.is_none() || is_dark.is_none() {
                has_remaining = true;
            }
        }

        let mut pending = rank_mask;
        while pending != 0 {
            let rank = pending.trailing_zeros() as u8;
            pending &= pending - 1;
            for entry in variants {
                let entry_has_states = entry.key.has_states();
                if !resolve_states && entry_has_states {
                    continue;
                }
                let ctx = entry.key.cascade_rank();
                let entry_rank = if entry.key.has_important() {
                    let base = ctx - 12;
                    if entry_has_states { 36 + base } else { 24 + base }
                } else if entry_has_states {
                    12 + ctx
                } else {
                    ctx
                };
                if entry_rank != rank {
                    continue;
                }
                let bp_ok = match viewport_width {
                    Some(w) => entry.key.matches_width(w),
                    None => !entry.key.has_breakpoints(),
                };
                let dark_ok = match is_dark {
                    Some(dark) => !entry.key.has_dark() || dark,
                    None => !entry.key.has_dark(),
                };
                let state_ok = if resolve_states {
                    entry.key.matches_states(states)
                } else {
                    !entry_has_states
                };
                if bp_ok && dark_ok && state_ok {
                    out.apply_op_raw(entry.op);
                }
            }
        }
    }

    if has_remaining {
        for entry in variants {
            let mut remaining_key = entry.key;
            if let Some(w) = viewport_width {
                if !entry.key.matches_width(w) {
                    continue;
                }
                remaining_key = VariantKey(remaining_key.0 & !VariantKey::BREAKPOINT_MASK);
            }
            if let Some(dark) = is_dark {
                if entry.key.has_dark() && !dark {
                    continue;
                }
                remaining_key = remaining_key.without(VariantKey::DARK);
            }
            if resolve_states {
                if !entry.key.matches_states(states) {
                    continue;
                }
                remaining_key = VariantKey(remaining_key.0 & !VariantKey::STATE_MASK);
            }
            if remaining_key == VariantKey::IMPORTANT && (resolve_states || !any_state_entries) {
                remaining_key = VariantKey::BASE;
            }
            if remaining_key != VariantKey::BASE {
                out.variants.push(VariantEntry {
                    key: remaining_key,
                    op: entry.op,
                });
            }
        }
    }

    // Preserve markers and extended selector entries (filtering/stripping resolved bp/dark/state/viewport keys).
    if !markers.is_empty() {
        out.variants.merge_markers(markers);
    }
    for entry in extended {
        let mut remaining_key = entry.key;
        let mut remaining_chain = entry.chain;
        if let Some(w) = viewport_width {
            if !entry.key.matches_width(w) || !entry.chain.matches_viewport_width(w) {
                continue;
            }
            remaining_key = VariantKey(remaining_key.0 & !VariantKey::BREAKPOINT_MASK);
            if remaining_chain.contains_viewport_query() {
                remaining_chain = remaining_chain.without_viewport_queries();
            }
        }
        if let Some(dark) = is_dark {
            if entry.key.has_dark() && !dark {
                continue;
            }
            remaining_key = remaining_key.without(VariantKey::DARK);
        }
        if resolve_states {
            if !entry.key.matches_states(states) {
                continue;
            }
            remaining_key = VariantKey(remaining_key.0 & !VariantKey::STATE_MASK);
        }
        if remaining_chain.is_empty() {
            if remaining_key == VariantKey::IMPORTANT && (resolve_states || !any_state_entries) {
                remaining_key = VariantKey::BASE;
            }
            if remaining_key != VariantKey::BASE {
                out.variants.push(VariantEntry {
                    key: remaining_key,
                    op: entry.op,
                });
            }
            continue;
        }
        out.variants.push_extended(ExtendedVariantEntry {
            key: remaining_key,
            chain: remaining_chain,
            op: entry.op,
        });
    }

    out.recompute_features();
    out
}

impl<'a> StyleRef<'a> {
    fn resolve_internal(
        self,
        viewport_width: Option<f32>,
        is_dark: Option<bool>,
        active_states: Option<VariantKey>,
    ) -> StyleRef<'a> {
        let variants = self.variants();
        let extended = self.extended_variants();
        if (variants.is_empty() && extended.is_empty())
            || !has_context_variants(
                variants,
                extended,
                viewport_width.is_some(),
                is_dark.is_some(),
                active_states.is_some(),
            )
        {
            return self;
        }
        let owned = match self {
            Self::Static(c) => {
                let s = TwStyle(c).to_style();
                let markers = TwStyle(c).selector_markers();
                resolve_into_owned_storage(
                    s.hot,
                    s.cold,
                    s.typo,
                    TwStyle(c).variants(),
                    TwStyle(c).extended_variants(),
                    markers,
                    viewport_width,
                    is_dark,
                    active_states,
                )
            }
            Self::Borrowed(s) => resolve_into_owned_storage(
                s.hot,
                s.cold.clone(),
                s.typo.clone(),
                s.variants.as_slice(),
                s.variants.extended_slice(),
                s.variants.markers(),
                viewport_width,
                is_dark,
                active_states,
            ),
            Self::Owned(s) => resolve_into_owned_storage(
                s.hot,
                s.cold,
                s.typo,
                s.variants.as_slice(),
                s.variants.extended_slice(),
                s.variants.markers(),
                viewport_width,
                is_dark,
                active_states,
            ),
        };
        StyleRef::Owned(owned)
    }

    /// Evaluates responsive, dark, interactive, and all extended selector variants
    /// (`group-*`, `peer-*`, structural, `has-*`, `not-*`, `in-*`) against `ctx`.
    pub fn resolve_with_selector_ctx(&self, ctx: &SelectorEvalContext) -> IssStyle {
        let states_key = ctx.self_states.to_variant_key();
        let vars = self.variants();
        let static_ext_source = match self {
            Self::Static(c) => c.ext_variants,
            Self::Borrowed(s) => s.variants.static_ext_ref(),
            Self::Owned(s) => s.variants.static_ext_ref(),
        };
        let is_pseudo_only_src = match self {
            Self::Borrowed(s) => s.variants.is_static_pseudo_only(),
            Self::Owned(s) => s.variants.is_static_pseudo_only(),
            Self::Static(_) => false,
        };
        let mut out = if vars.is_empty() {
            let mut o = IssStyle {
                hot: *self.hot(),
                cold: match self {
                    Self::Static(c) => TwStyle(c).to_style().cold,
                    Self::Borrowed(s) => s.cold.clone(),
                    Self::Owned(s) => s.cold.clone(),
                },
                typo: match self {
                    Self::Static(c) => TwStyle(c).to_style().typo,
                    Self::Borrowed(s) => s.typo.clone(),
                    Self::Owned(s) => s.typo.clone(),
                },
                variants: VariantStorage::None,
            };
            let markers = self.selector_markers();
            if !markers.is_empty() {
                o.variants.merge_markers(markers);
            }
            o
        } else {
            resolve_into_owned_storage(
                *self.hot(),
                match self {
                    Self::Static(c) => TwStyle(c).to_style().cold,
                    Self::Borrowed(s) => s.cold.clone(),
                    Self::Owned(s) => s.cold.clone(),
                },
                match self {
                    Self::Static(c) => TwStyle(c).to_style().typo,
                    Self::Borrowed(s) => s.typo.clone(),
                    Self::Owned(s) => s.typo.clone(),
                },
                vars,
                &[],
                self.selector_markers(),
                ctx.viewport_width,
                ctx.is_dark,
                Some(states_key),
            )
        };

        let ext = self.extended_variants();
        if ext.is_empty() || is_pseudo_only_src {
            if is_pseudo_only_src {
                if let Some(se) = static_ext_source {
                    out.variants = VariantStorage::StaticPseudoOnly(se);
                }
            }
            if ctx.direction.is_rtl() && out.flip_logical_for_rtl_raw() {
                out.recompute_features();
            }
            return out;
        }

        // Pass 1: apply non-important matching non-pseudo entries in source order,
        // while counting pseudo-element entries and checking for `!important` in 1 branch.
        // For static `.rodata` extended bundles, `last_non_pseudo` and `pseudo_mask` let us
        // skip trailing pseudo-element cache lines completely.
        let (scan_ext, mut pseudo_count) = match static_ext_source {
            Some(se) => (
                &ext[..(se.last_non_pseudo as usize).min(ext.len())],
                usize::from(se.pseudo_mask != 0),
            ),
            None => (ext, 0usize),
        };
        let has_query_ext = scan_ext
            .iter()
            .any(|e| e.chain.contains_container_query() || e.chain.contains_viewport_query());
        let mut applied_any = false;
        if has_query_ext {
            let mut matched: Vec<(QueryCascadeKey, StyleOp)> = Vec::new();
            for entry in scan_ext {
                if entry.chain.contains_pseudo() {
                    pseudo_count += 1;
                    continue;
                }
                if entry.key.0 != 0 {
                    if !entry.key.matches_states(states_key) {
                        continue;
                    }
                    if let Some(w) = ctx.viewport_width {
                        if !entry.key.matches_width(w) {
                            continue;
                        }
                    } else if entry.key.has_breakpoints() {
                        continue;
                    }
                    if entry.key.has_dark() && !ctx.is_dark.unwrap_or(false) {
                        continue;
                    }
                }
                if ctx.matches_chain(&entry.chain) {
                    matched.push((query_cascade_key(entry.key, &entry.chain), entry.op));
                }
            }
            if !matched.is_empty() {
                matched.sort_by_key(|(k, _)| *k);
                for (_, op) in matched {
                    out.apply_op_raw(op);
                }
                applied_any = true;
            }
        } else {
            let mut any_important = false;
            for entry in scan_ext {
                if entry.chain.contains_pseudo() {
                    pseudo_count += 1;
                    continue;
                }
                if entry.key.0 != 0 {
                    if entry.key.has_important() {
                        any_important = true;
                        continue;
                    }
                    if !entry.key.matches_states(states_key) {
                        continue;
                    }
                    if let Some(w) = ctx.viewport_width {
                        if !entry.key.matches_width(w) {
                            continue;
                        }
                    }
                    if entry.key.has_dark() && !ctx.is_dark.unwrap_or(false) {
                        continue;
                    }
                }
                if ctx.matches_chain(&entry.chain) {
                    out.apply_op_raw(entry.op);
                    applied_any = true;
                }
            }

            // Pass 2: `!important` matching non-pseudo entries (skipped completely when none exist).
            if any_important {
                for entry in scan_ext {
                    if !entry.key.has_important() || entry.chain.contains_pseudo() {
                        continue;
                    }
                    if !entry.key.matches_states(states_key) {
                        continue;
                    }
                    if let Some(w) = ctx.viewport_width {
                        if !entry.key.matches_width(w) {
                            continue;
                        }
                    }
                    if entry.key.has_dark() && !ctx.is_dark.unwrap_or(false) {
                        continue;
                    }
                    if ctx.matches_chain(&entry.chain) {
                        out.apply_op_raw(entry.op);
                        applied_any = true;
                    }
                }
            }
        }

        // Preserve pseudo-element entries so downstream widgets (`IssBox`, `IssText`, `IssList`)
        // can resolve `before:`, `after:`, `marker:`, `placeholder:`, `first-line:`, `first-letter:`.
        if pseudo_count > 0 {
            if let Some(se) = static_ext_source {
                if out.variants.as_slice().is_empty() {
                    out.variants = VariantStorage::StaticPseudoOnly(se);
                } else {
                    let mut kept = Vec::with_capacity(pseudo_count);
                    for entry in &ext[(se.first_pseudo as usize).min(ext.len())..] {
                        if entry.chain.contains_pseudo() {
                            kept.push(*entry);
                        }
                    }
                    let existing_vars = out.variants.as_slice().to_vec();
                    let markers = *out.variants.markers();
                    out.variants = VariantStorage::from_pseudo_entries(existing_vars, kept, markers);
                }
            } else {
                let mut kept = Vec::with_capacity(pseudo_count);
                for entry in ext {
                    if entry.chain.contains_pseudo() {
                        kept.push(*entry);
                    }
                }
                let existing_vars = out.variants.as_slice().to_vec();
                let markers = *out.variants.markers();
                out.variants = VariantStorage::from_pseudo_entries(existing_vars, kept, markers);
            }
        }

        let flipped = ctx.direction.is_rtl() && out.flip_logical_for_rtl_raw();
        if applied_any || flipped {
            out.recompute_features();
        } else if vars.is_empty() {
            // Only selector/pseudo feature bits changed when no ops or RTL flips ran.
            let mut f = out.hot.features;
            f = FeatureFlags(
                f.0 & !(FeatureFlags::HAS_SELECTOR_STATE.0 | FeatureFlags::HAS_PSEUDO_ELEMENT.0),
            );
            if pseudo_count > 0 {
                f = f.union(FeatureFlags::HAS_PSEUDO_ELEMENT);
            }
            if !out.variants.markers().is_empty() {
                f = f.union(FeatureFlags::HAS_SELECTOR_STATE);
            }
            out.hot.features = f;
        }
        out
    }

    /// Fast O(1) check returning `true` only when this style carries `*:*` direct-child entries.
    #[inline]
    pub fn has_direct_child_entries(&self) -> bool {
        if !self.features().contains(FeatureFlags::HAS_SELECTOR_STATE) {
            return false;
        }
        self.extended_variants()
            .iter()
            .any(|e| e.chain.contains_direct_child())
    }

    /// Extracts direct-child (`*:*`) style entries with the leading `DirectChild` combinator stripped.
    pub fn direct_child_entries(&self) -> Vec<ExtendedVariantEntry> {
        if !self.features().contains(FeatureFlags::HAS_SELECTOR_STATE) {
            return Vec::new();
        }
        let ext = self.extended_variants();
        if ext.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for e in ext {
            if let Some(rest) = e.chain.without_child_combinator(true) {
                out.push(ExtendedVariantEntry {
                    key: e.key,
                    chain: rest,
                    op: e.op,
                });
            }
        }
        out
    }

    /// Extracts all-descendant (`**:*`) style entries with the leading `AllDescendants` combinator stripped.
    pub fn descendant_entries(&self) -> Vec<ExtendedVariantEntry> {
        let ext = self.extended_variants();
        if ext.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for e in ext {
            if let Some(rest) = e.chain.without_child_combinator(false) {
                out.push(ExtendedVariantEntry {
                    key: e.key,
                    chain: rest,
                    op: e.op,
                });
            }
        }
        out
    }

    /// Zero-copy fast path: returns `self` unchanged in **0 ns** when no responsive/dark variants exist.
    #[inline]
    pub fn resolve(self, viewport_width: f32, is_dark: bool) -> StyleRef<'a> {
        self.resolve_internal(Some(viewport_width), Some(is_dark), None)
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
        self.resolve_internal(Some(viewport_width), Some(is_dark), Some(active_states))
    }

    /// Resolves responsive breakpoints (`sm:`..`2xl:`) in **0 ns** when no breakpoint variants exist.
    #[inline]
    pub fn resolve_for_width(self, viewport_width: f32) -> StyleRef<'a> {
        self.resolve_internal(Some(viewport_width), None, None)
    }

    /// Resolves `dark:` overrides in **0 ns** when no dark variants exist.
    #[inline]
    pub fn resolve_dark(self, is_dark: bool) -> StyleRef<'a> {
        self.resolve_internal(None, Some(is_dark), None)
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
    /// Overlays another style (`TwStyle`, `&IssStyle`, `IssStyle`, or `StyleRef`) on top of `self`.
    pub fn mix<'a>(mut self, other: impl Into<StyleRef<'a>>) -> Self {
        let other = other.into();
        let oh = other.hot();

        for i in 0..4 {
            if oh.pad[i].is_some() { self.hot.pad[i] = oh.pad[i]; }
            if oh.margin[i].is_some() { self.hot.margin[i] = oh.margin[i]; }
            if oh.border_width[i].is_some() { self.hot.border_width[i] = oh.border_width[i]; }
        }
        if oh.flags.margin_auto_mask() != 0 {
            let am = oh.flags.margin_auto_mask();
            self.hot.flags.set_margin_auto_mask(self.hot.flags.margin_auto_mask() | am);
            if (am & 1) != 0 { self.hot.margin[0] = OptF32::NONE; }
            if (am & 2) != 0 { self.hot.margin[1] = OptF32::NONE; }
            if (am & 4) != 0 { self.hot.margin[2] = OptF32::NONE; }
            if (am & 8) != 0 { self.hot.margin[3] = OptF32::NONE; }
        }
        if oh.gap[0].is_some() { self.hot.gap[0] = oh.gap[0]; }
        if oh.gap[1].is_some() { self.hot.gap[1] = oh.gap[1]; }
        if oh.width.is_some() { self.hot.width = oh.width; }
        if oh.height.is_some() { self.hot.height = oh.height; }
        if oh.has_any_border_radius_set() {
            if !self.hot.has_any_border_radius_set() {
                self.hot.border_radius = [OptF32::some(0.0); 4];
            }
            for i in 0..4 {
                if oh.border_radius[i].is_some() {
                    self.hot.border_radius[i] = oh.border_radius[i];
                }
            }
        }
        if oh.flags.has_bg() {
            self.hot.bg = oh.bg;
            self.hot.flags.set_has_bg(true);
            if self.cold.bg_ref().is_some_and(|b| b.color_keyword.is_some()) {
                self.cold.make_mut_bg().color_keyword = None;
            }
        }
        if oh.flags.has_border_color() {
            self.hot.border_color = oh.border_color;
            self.hot.flags.set_has_border_color(true);
            if self.cold.border_ref().is_some_and(|b| b.has_per_side_colors() || b.border_color_keyword.is_some()) {
                let bo = self.cold.make_mut_border();
                bo.clear_side_colors();
                bo.border_color_keyword = None;
            }
        }
        if oh.flags.has_text_color() {
            self.hot.text_color = oh.text_color;
            self.hot.flags.set_has_text_color(true);
            if self.typo.as_ref().is_some_and(|t| t.text_color_keyword.is_some()) {
                self.typo.make_mut().text_color_keyword = None;
            }
        }
        if oh.font_size.is_some() {
            self.hot.font_size = oh.font_size;
            self.hot.flags.set_paired_line_height_idx(oh.flags.paired_line_height_idx());
        }
        if let Some(lh) = oh.line_height_opt() {
            self.apply_op_raw(StyleOp::LineHeight(lh));
        }
        if oh.opacity.is_some() { self.hot.opacity = oh.opacity; }

        if let Some(v) = oh.flags.display() { self.apply_op_raw(StyleOp::Display(v)); }
        if let Some(v) = oh.flags.flex_direction() { self.apply_op_raw(StyleOp::FlexDirection(v)); }
        if let Some(v) = oh.flags.flex_wrap() { self.apply_op_raw(StyleOp::FlexWrap(v)); }
        if let Some(v) = oh.flags.align_items() { self.hot.flags.set_align_items(Some(v)); }
        if let Some(v) = oh.flags.align_self() { self.hot.flags.set_align_self(Some(v)); }
        if let Some(v) = oh.flags.align_content() { self.hot.flags.set_align_content(Some(v)); }
        if let Some(v) = oh.flags.justify_content() { self.hot.flags.set_justify_content(Some(v)); }
        if let Some(v) = oh.flags.justify_items() { self.hot.flags.set_justify_items(Some(v)); }
        if let Some(v) = oh.flags.justify_self() { self.hot.flags.set_justify_self(Some(v)); }
        if let Some(v) = oh.flags.overflow_x() { self.hot.flags.set_overflow_x(Some(v)); }
        if let Some(v) = oh.flags.overflow_y() { self.hot.flags.set_overflow_y(Some(v)); }
        if let Some(v) = oh.flags.position() { self.hot.flags.set_position(Some(v)); }
        if let Some(v) = oh.flags.font_family() {
            self.hot.flags.set_font_family(Some(v));
            self.clear_text_str_slot(TextStrSlot::FontFamilyCustom);
        }
        if let Some(v) = other.font_weight() { self.apply_op_raw(StyleOp::FontWeight(v)); }
        if let Some(v) = oh.flags.font_style() { self.hot.flags.set_font_style(Some(v)); }
        if let Some(v) = oh.flags.text_align() { self.hot.flags.set_text_align(Some(v)); }
        if let Some(v) = oh.flags.shadow() { self.hot.flags.set_shadow(Some(v)); }
        if let Some(v) = oh.flags.content_value() {
            self.hot.flags.set_content_value(Some(v));
            if v != ContentValue::Text {
                self.clear_text_str_slot(TextStrSlot::Content);
            }
        }
        if let Some(v) = oh.flags.white_space() {
            self.hot.flags.set_white_space(Some(v));
            if v != WhiteSpace::Nowrap {
                self.hot.flags.set_truncate(false);
            }
        }
        if oh.flags.truncate() { self.hot.flags.set_truncate(true); }
        if oh.flags.display_flex() { self.hot.flags.set_display_flex(true); }
        if oh.flags.display_grid() { self.hot.flags.set_display_grid(true); }

        if let Some(oc) = other.cold() {
            if !oc.is_empty() {
                let c = self.cold.make_mut();
                if oc.min_width.is_some() { c.min_width = oc.min_width; }
                if oc.max_width.is_some() { c.max_width = oc.max_width; }
                if oc.min_height.is_some() { c.min_height = oc.min_height; }
                if oc.max_height.is_some() { c.max_height = oc.max_height; }
                if oc.inline_size.is_some() { c.inline_size = oc.inline_size; }
                if oc.min_inline_size.is_some() { c.min_inline_size = oc.min_inline_size; }
                if oc.max_inline_size.is_some() { c.max_inline_size = oc.max_inline_size; }
                if oc.block_size.is_some() { c.block_size = oc.block_size; }
                if oc.min_block_size.is_some() { c.min_block_size = oc.min_block_size; }
                if oc.max_block_size.is_some() { c.max_block_size = oc.max_block_size; }
                if oc.space_x.is_some() { c.space_x = oc.space_x; }
                if oc.space_y.is_some() { c.space_y = oc.space_y; }
                if oc.space_x_reverse() { c.set_space_x_reverse(true); }
                if oc.space_y_reverse() { c.set_space_y_reverse(true); }
                if oc.aspect_ratio.is_some() { c.aspect_ratio = oc.aspect_ratio; }
                if oc.columns.is_some() { c.columns = oc.columns; }
                if let Some(v) = oc.break_before() { c.set_break_before(Some(v)); }
                if let Some(v) = oc.break_after() { c.set_break_after(Some(v)); }
                if let Some(v) = oc.break_inside() { c.set_break_inside(Some(v)); }
                if let Some(v) = oc.box_decoration_break() { c.set_box_decoration_break(Some(v)); }
                if let Some(v) = oc.box_sizing() { c.set_box_sizing(Some(v)); }
                if let Some(v) = oc.visibility() { c.set_visibility(Some(v)); }
                if let Some(v) = oc.isolation() { c.set_isolation(Some(v)); }
                if let Some(v) = oc.overscroll_x() { c.set_overscroll_x(Some(v)); }
                if let Some(v) = oc.overscroll_y() { c.set_overscroll_y(Some(v)); }
                if let Some(v) = oc.float() { c.set_float(Some(v)); }
                if let Some(v) = oc.clear() { c.set_clear(Some(v)); }
                if let Some(v) = oc.object_fit() { c.set_object_fit(Some(v)); }
                if let Some(v) = oc.object_position() { c.set_object_position(Some(v)); }
                if oc.flex_basis.is_some() { c.flex_basis = oc.flex_basis; }
                if oc.flex_grow.is_some() { c.flex_grow = oc.flex_grow; }
                if oc.flex_shrink.is_some() { c.flex_shrink = oc.flex_shrink; }
                if let Some(v) = oc.order() { c.set_order(Some(v)); }
                if oc.pos_top.is_some() { c.pos_top = oc.pos_top; }
                if oc.pos_right.is_some() { c.pos_right = oc.pos_right; }
                if oc.pos_bottom.is_some() { c.pos_bottom = oc.pos_bottom; }
                if oc.pos_left.is_some() { c.pos_left = oc.pos_left; }
                if oc.z_index.is_some() { c.z_index = oc.z_index; }
                if oc.ring_width.is_some() { c.ring_width = oc.ring_width; }
                if let Some(v) = oc.ring_color() { c.set_ring_color(Some(v)); }
                if oc.divide_x.is_some() { c.divide_x = oc.divide_x; }
                if oc.divide_y.is_some() { c.divide_y = oc.divide_y; }
                if let Some(v) = oc.divide_color() { c.set_divide_color(Some(v)); }
                if oc.has_logical_bits() {
                    c.set_logical_bits(oc.logical_bits());
                }
                if oc.rtl_flipped() {
                    c.set_rtl_flipped(true);
                }
                let ct_ov = oc.container_type_override();
                if ct_ov != ContainerType::None {
                    c.set_container_type_override(ct_ov);
                }
            }
        }

        if let Some(og) = other.cold_grid() {
            if !og.is_empty() {
                let g = self.cold.make_mut_grid();
                if og.grid_template_columns.is_some() { g.grid_template_columns = og.grid_template_columns; }
                if og.grid_template_rows.is_some() { g.grid_template_rows = og.grid_template_rows; }
                if og.grid_col_start.is_some() { g.grid_col_start = og.grid_col_start; }
                if og.grid_col_end.is_some() { g.grid_col_end = og.grid_col_end; }
                if og.grid_row_start.is_some() { g.grid_row_start = og.grid_row_start; }
                if og.grid_row_end.is_some() { g.grid_row_end = og.grid_row_end; }
                if og.grid_auto_flow.is_some() { g.grid_auto_flow = og.grid_auto_flow; }
                if (og.flags & ColdGrid::HAS_AUTO_COLS) != 0 {
                    g.set_grid_auto_columns(Some(og.grid_auto_columns_raw));
                }
                if (og.flags & ColdGrid::HAS_AUTO_ROWS) != 0 {
                    g.set_grid_auto_rows(Some(og.grid_auto_rows_raw));
                }
            }
        }

        if let Some(ob) = other.cold_bg() {
            if !ob.is_empty() {
                let b = self.cold.make_mut_bg();
                if ob.attachment.is_some() { b.attachment = ob.attachment; }
                if ob.clip.is_some() { b.clip = ob.clip; }
                if ob.origin.is_some() { b.origin = ob.origin; }
                if ob.color_keyword.is_some() {
                    b.color_keyword = ob.color_keyword;
                    self.hot.flags.set_has_bg(false);
                }
                if let Some(px) = ob.position_x() { b.set_position_x(Some(px)); }
                if let Some(py) = ob.position_y() { b.set_position_y(Some(py)); }
                if ob.repeat.is_some() { b.repeat = ob.repeat; }
                if let Some(sz) = ob.size() { b.set_size(Some(sz)); }
                if ob.image_kind.is_some() {
                    b.image_kind = ob.image_kind;
                    b.linear_dir = ob.linear_dir;
                    b.angle_deg = ob.angle_deg;
                    b.radial_shape = ob.radial_shape;
                    b.radial_extent = ob.radial_extent;
                    b.set_grad_at_x(ob.grad_at_x());
                    b.set_grad_at_y(ob.grad_at_y());
                    if ob.image_kind == Some(BgImageKind::None) {
                        b.interp = None;
                    }
                    if ob.image_kind != Some(BgImageKind::Arbitrary)
                        && self.typo.strings_ref().is_some_and(|s| s.has(TextStrSlot::BgImageCustom))
                    {
                        self.typo.make_mut_with_strings().1.clear_slot(TextStrSlot::BgImageCustom);
                    }
                }
                if ob.interp.is_some() { b.interp = ob.interp; }
                if let Some(fc) = ob.from_color() { b.set_from_color(Some(fc)); }
                else if let Some(kw) = ob.from_color_keyword() { b.set_from_color_keyword(Some(kw)); }
                if ob.from_pos.is_some() { b.from_pos = ob.from_pos; }
                if ob.via_cleared() {
                    b.clear_via();
                } else if let Some(vc) = ob.via_color() {
                    b.set_via_color(Some(vc));
                } else if let Some(kw) = ob.via_color_keyword() {
                    b.set_via_color_keyword(Some(kw));
                }
                if ob.via_pos.is_some() { b.via_pos = ob.via_pos; }
                if let Some(tc) = ob.to_color() { b.set_to_color(Some(tc)); }
                else if let Some(kw) = ob.to_color_keyword() { b.set_to_color_keyword(Some(kw)); }
                if ob.to_pos.is_some() { b.to_pos = ob.to_pos; }
            }
        }

        if let Some(obo) = other.cold_border() {
            if !obo.is_empty() {
                let bo = self.cold.make_mut_border();
                for i in 0..4 {
                    if let Some(sc) = obo.side_color(i) {
                        bo.set_side_color(1u8 << i, sc);
                    } else if let Some(kw) = obo.side_color_keyword(i) {
                        bo.set_side_color_keyword(1u8 << i, kw);
                    }
                }
                if obo.border_color_keyword.is_some() {
                    bo.border_color_keyword = obo.border_color_keyword;
                    self.hot.flags.set_has_border_color(false);
                }
                if obo.border_style.is_some() { bo.border_style = obo.border_style; }
                if obo.divide_style.is_some() { bo.divide_style = obo.divide_style; }
                if obo.divide_color_keyword.is_some() { bo.divide_color_keyword = obo.divide_color_keyword; }
                if obo.divide_x_reverse { bo.divide_x_reverse = true; }
                if obo.divide_y_reverse { bo.divide_y_reverse = true; }
                if obo.outline_width.is_some() { bo.outline_width = obo.outline_width; }
                if obo.outline_color.is_some() { bo.outline_color = obo.outline_color; }
                if obo.outline_style.is_some() { bo.outline_style = obo.outline_style; }
                if obo.outline_offset.is_some() { bo.outline_offset = obo.outline_offset; }
            }
        }

        if let Some(oe) = other.cold_effects() {
            if !oe.is_empty() {
                let e = self.cold.make_mut_effects();
                if let Some(c) = oe.shadow_color() { e.set_shadow_color(Some(c)); }
                if oe.shadow_alpha_q != ColdEffects::ALPHA_UNSET { e.shadow_alpha_q = oe.shadow_alpha_q; }
                if other.shadow() == Some(ShadowPreset::Custom) { e.outer_shadow_custom = oe.outer_shadow_custom; }
                if let Some(p) = oe.inset_shadow() {
                    e.set_inset_shadow(Some(p));
                    if p == InsetShadowPreset::Custom { e.inset_shadow_custom = oe.inset_shadow_custom; }
                    if p == InsetShadowPreset::None { e.inset_shadow_alpha_q = ColdEffects::ALPHA_UNSET; }
                }
                if let Some(c) = oe.inset_shadow_color() { e.set_inset_shadow_color(Some(c)); }
                if oe.inset_shadow_alpha_q != ColdEffects::ALPHA_UNSET { e.inset_shadow_alpha_q = oe.inset_shadow_alpha_q; }
                if oe.ring_inset() { e.set_ring_inset(true); }
                if let Some(kw) = oe.ring_color_keyword() { e.set_ring_color_keyword(Some(kw)); }
                if oe.inset_ring_width_q != ColdEffects::WIDTH_UNSET { e.inset_ring_width_q = oe.inset_ring_width_q; }
                if let Some(c) = oe.inset_ring_color() { e.set_inset_ring_color(Some(c)); }
                if let Some(p) = oe.text_shadow() {
                    e.set_text_shadow(Some(p));
                    if p == TextShadowPreset::Custom { e.text_shadow_custom = oe.text_shadow_custom; }
                    if p == TextShadowPreset::None { e.text_shadow_alpha_q = ColdEffects::ALPHA_UNSET; }
                }
                if let Some(c) = oe.text_shadow_color() { e.set_text_shadow_color(Some(c)); }
                if oe.text_shadow_alpha_q != ColdEffects::ALPHA_UNSET { e.text_shadow_alpha_q = oe.text_shadow_alpha_q; }
                if let Some(m) = oe.mix_blend_mode() { e.set_mix_blend_mode(Some(m)); }
                if let Some(m) = oe.bg_blend_mode() { e.set_bg_blend_mode(Some(m)); }
                if let Some(c) = oe.mask_clip() { e.set_mask_clip(Some(c)); }
                if let Some(c) = oe.mask_composite() { e.set_mask_composite(Some(c)); }
                if let Some(m) = oe.mask_mode() { e.set_mask_mode(Some(m)); }
                if let Some(o) = oe.mask_origin() { e.set_mask_origin(Some(o)); }
                if let Some(r) = oe.mask_repeat() { e.set_mask_repeat(Some(r)); }
                if let Some(t) = oe.mask_type() { e.set_mask_type(Some(t)); }
                if let Some(sz) = oe.mask_size() { e.set_mask_size(Some(sz)); }
                if let Some(px) = oe.mask_position_x() { e.set_mask_position_x(Some(px)); }
                if let Some(py) = oe.mask_position_y() { e.set_mask_position_y(Some(py)); }
                if let Some(sh) = oe.mask_radial_shape() { e.set_mask_radial_shape(Some(sh)); }
                if let Some(ex) = oe.mask_radial_extent() { e.set_mask_radial_extent(Some(ex)); }
                if let Some(rx) = oe.mask_radial_at_x() { e.set_mask_radial_at_x(Some(rx)); }
                if let Some(ry) = oe.mask_radial_at_y() { e.set_mask_radial_at_y(Some(ry)); }
                if oe.mask_linear_angle_q != ColdEffects::ANGLE_UNSET { e.mask_linear_angle_q = oe.mask_linear_angle_q; }
                if oe.mask_conic_angle_q != ColdEffects::ANGLE_UNSET { e.mask_conic_angle_q = oe.mask_conic_angle_q; }
                let mut clear_custom_mask = false;
                if (oe.mask_flags & ColdEffects::MASK_NONE) != 0 {
                    e.mask_flags = ColdEffects::MASK_NONE;
                    clear_custom_mask = true;
                } else if (oe.mask_flags & ColdEffects::MASK_ARBITRARY) != 0 {
                    e.mask_flags = ColdEffects::MASK_ARBITRARY;
                } else if (oe.mask_flags & ColdEffects::MASK_GRADIENT_BITS) != 0 {
                    e.mask_flags = (e.mask_flags & !(ColdEffects::MASK_NONE | ColdEffects::MASK_ARBITRARY))
                        | (oe.mask_flags & ColdEffects::MASK_GRADIENT_BITS);
                    clear_custom_mask = true;
                    for layer in 0..7usize {
                        if (oe.mask_flags & (1u16 << layer)) != 0 {
                            let fbit = 1u16 << (layer * 2);
                            let tbit = 1u16 << (layer * 2 + 1);
                            if (oe.mask_stop_color_set & fbit) != 0 {
                                e.mask_from_color = oe.mask_from_color;
                                e.mask_stop_color_set |= fbit;
                            }
                            if (oe.mask_stop_color_set & tbit) != 0 {
                                e.mask_to_color = oe.mask_to_color;
                                e.mask_stop_color_set |= tbit;
                            }
                            if oe.mask_stop_pos[layer][0] != MaskStops::UNSET_POS {
                                e.mask_stop_pos[layer][0] = oe.mask_stop_pos[layer][0];
                                if (oe.mask_stop_units & fbit) != 0 { e.mask_stop_units |= fbit; } else { e.mask_stop_units &= !fbit; }
                            }
                            if oe.mask_stop_pos[layer][1] != MaskStops::UNSET_POS {
                                e.mask_stop_pos[layer][1] = oe.mask_stop_pos[layer][1];
                                if (oe.mask_stop_units & tbit) != 0 { e.mask_stop_units |= tbit; } else { e.mask_stop_units &= !tbit; }
                            }
                        }
                    }
                }
                if clear_custom_mask {
                    self.clear_text_str_slot(TextStrSlot::MaskImageCustom);
                }
            }
        }

        if let Some(ofi) = other.cold_filters() {
            if !ofi.is_empty() {
                let fi = self.cold.make_mut_filters();
                let mut clear_custom_filter = false;
                if ofi.filter_none() {
                    fi.set_filter_none();
                    clear_custom_filter = true;
                } else if (ofi.filter_flags & ColdFilters::HAS_ARBITRARY_FILTER) != 0 {
                    fi.set_filter_none();
                    fi.filter_flags = ColdFilters::HAS_ARBITRARY_FILTER;
                } else {
                    if let Some(b) = ofi.blur() { fi.set_blur(b); clear_custom_filter = true; }
                    else if ofi.blur_none() { fi.set_blur_none(); clear_custom_filter = true; }
                    if let Some(v) = ofi.brightness() { fi.set_brightness(v); clear_custom_filter = true; }
                    if let Some(v) = ofi.contrast() { fi.set_contrast(v); clear_custom_filter = true; }
                    if let Some(v) = ofi.grayscale() { fi.set_grayscale(v); clear_custom_filter = true; }
                    if let Some(v) = ofi.hue_rotate() { fi.set_hue_rotate(v); clear_custom_filter = true; }
                    if let Some(v) = ofi.invert() { fi.set_invert(v); clear_custom_filter = true; }
                    if let Some(v) = ofi.saturate() { fi.set_saturate(v); clear_custom_filter = true; }
                    if let Some(v) = ofi.sepia() { fi.set_sepia(v); clear_custom_filter = true; }
                    if let Some(p) = ofi.drop_shadow() {
                        fi.set_drop_shadow(Some(p));
                        if p == DropShadowPreset::Custom { fi.drop_shadow_custom = ofi.drop_shadow_custom; }
                        clear_custom_filter = true;
                    }
                    if let Some(c) = ofi.drop_shadow_color() { fi.set_drop_shadow_color(Some(c)); }
                    if ofi.drop_shadow_alpha_q != ColdFilters::ALPHA_UNSET {
                        fi.drop_shadow_alpha_q = ofi.drop_shadow_alpha_q;
                    }
                }
                if clear_custom_filter
                    && self.typo.strings_ref().is_some_and(|s| s.has(TextStrSlot::FilterCustom))
                {
                    self.typo.make_mut_with_strings().1.clear_slot(TextStrSlot::FilterCustom);
                }

                let mut clear_custom_backdrop = false;
                if ofi.backdrop_filter_none() {
                    fi.set_backdrop_filter_none();
                    clear_custom_backdrop = true;
                } else if (ofi.backdrop_flags & ColdFilters::HAS_ARBITRARY_BACKDROP) != 0 {
                    fi.set_backdrop_filter_none();
                    fi.backdrop_flags = ColdFilters::HAS_ARBITRARY_BACKDROP;
                } else {
                    if let Some(b) = ofi.backdrop_blur() { fi.set_backdrop_blur(b); clear_custom_backdrop = true; }
                    else if ofi.backdrop_blur_none() { fi.set_backdrop_blur_none(); clear_custom_backdrop = true; }
                    if let Some(v) = ofi.backdrop_brightness() { fi.set_backdrop_brightness(v); clear_custom_backdrop = true; }
                    if let Some(v) = ofi.backdrop_contrast() { fi.set_backdrop_contrast(v); clear_custom_backdrop = true; }
                    if let Some(v) = ofi.backdrop_grayscale() { fi.set_backdrop_grayscale(v); clear_custom_backdrop = true; }
                    if let Some(v) = ofi.backdrop_hue_rotate() { fi.set_backdrop_hue_rotate(v); clear_custom_backdrop = true; }
                    if let Some(v) = ofi.backdrop_invert() { fi.set_backdrop_invert(v); clear_custom_backdrop = true; }
                    if let Some(v) = ofi.backdrop_opacity() { fi.set_backdrop_opacity(v); clear_custom_backdrop = true; }
                    if let Some(v) = ofi.backdrop_saturate() { fi.set_backdrop_saturate(v); clear_custom_backdrop = true; }
                    if let Some(v) = ofi.backdrop_sepia() { fi.set_backdrop_sepia(v); clear_custom_backdrop = true; }
                }
                if clear_custom_backdrop {
                    self.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
                }
            }
        }

        if let Some(otr) = other.cold_transforms() {
            if !otr.is_empty() {
                let tr = self.cold.make_mut_transforms();
                // Section 10: Tables
                if let Some(bc) = otr.border_collapse() { tr.set_border_collapse(Some(bc)); }
                if let Some(tl) = otr.table_layout() { tr.set_table_layout(Some(tl)); }
                if let Some(cs) = otr.caption_side() { tr.set_caption_side(Some(cs)); }
                if let Some(sx) = otr.border_spacing_x() { tr.set_border_spacing_x(sx); }
                if let Some(sy) = otr.border_spacing_y() { tr.set_border_spacing_y(sy); }
                // Section 12: Transforms & Zoom
                if let Some(bv) = otr.backface_visibility() { tr.set_backface_visibility(Some(bv)); }
                if let Some(ts) = otr.transform_style() { tr.set_transform_style(Some(ts)); }
                if otr.perspective_none() { tr.set_perspective_none(); }
                else if let Some(p) = otr.perspective() { tr.set_perspective(p); }
                if let Some(px) = otr.perspective_origin_x() { tr.set_perspective_origin_x(px); }
                if let Some(py) = otr.perspective_origin_y() { tr.set_perspective_origin_y(py); }
                if otr.rotate_none() { tr.set_rotate_none(); }
                else if let Some(r) = otr.rotate() { tr.set_rotate(r); }
                if otr.scale_none() {
                    tr.set_scale_none();
                } else {
                    if let Some(sx) = otr.scale_x() { tr.set_scale_x(sx); }
                    if let Some(sy) = otr.scale_y() { tr.set_scale_y(sy); }
                    if let Some(sz) = otr.scale_z() { tr.set_scale_z(sz); }
                    if otr.scale_3d() { tr.set_scale_3d(); }
                }
                if otr.translate_none() {
                    tr.set_translate_none();
                } else {
                    if let Some(tx) = otr.translate_x() { tr.set_translate_x(tx); }
                    if let Some(ty) = otr.translate_y() { tr.set_translate_y(ty); }
                    if let Some(tz) = otr.translate_z() { tr.set_translate_z(tz); }
                    if otr.translate_3d() { tr.set_translate_3d(); }
                }
                let other_sets_origin_xy = otr.origin_x().is_some() || otr.origin_y().is_some();
                if let Some(ox) = otr.origin_x() { tr.set_origin_x(ox); }
                if let Some(oy) = otr.origin_y() { tr.set_origin_y(oy); }
                if let Some(oz) = otr.origin_z() {
                    tr.set_origin_z(oz);
                } else if other_sets_origin_xy {
                    tr.clear_origin_z();
                }
                if otr.zoom_normal() { tr.set_zoom_normal(); }
                else if let Some(z) = otr.zoom() { tr.set_zoom(z); }

                let mut clear_custom_transform = false;
                if otr.transform_none() {
                    tr.set_transform_none();
                    clear_custom_transform = true;
                } else if (otr.flags2 & ColdTransforms::HAS_ARBITRARY_TRANSFORM) != 0 {
                    tr.set_transform_none();
                    tr.flags &= !ColdTransforms::TRANSFORM_NONE;
                    tr.flags2 |= ColdTransforms::HAS_ARBITRARY_TRANSFORM;
                } else {
                    if let Some(rx) = otr.rotate_x() { tr.set_rotate_x(rx); clear_custom_transform = true; }
                    if let Some(ry) = otr.rotate_y() { tr.set_rotate_y(ry); clear_custom_transform = true; }
                    if let Some(rz) = otr.rotate_z() { tr.set_rotate_z(rz); clear_custom_transform = true; }
                    if let Some(kx) = otr.skew_x() { tr.set_skew_x(kx); clear_custom_transform = true; }
                    if let Some(ky) = otr.skew_y() { tr.set_skew_y(ky); clear_custom_transform = true; }
                    if otr.transform_gpu() { tr.set_transform_gpu(); clear_custom_transform = true; }
                    else if otr.transform_cpu() { tr.set_transform_cpu(); clear_custom_transform = true; }
                }
                if clear_custom_transform {
                    self.clear_text_str_slot(TextStrSlot::TransformCustom);
                }
            }
        }

        if let Some(om) = other.cold_motion() {
            if !om.is_empty() {
                let m = self.cold.make_mut_motion();
                if let Some(tp) = om.transition_property() {
                    m.set_transition_property(Some(tp));
                    if tp != TransitionProperty::Custom {
                        self.clear_text_str_slot(TextStrSlot::TransitionPropertyCustom);
                    }
                }
                if let Some(tb) = om.transition_behavior() {
                    self.cold.make_mut_motion().set_transition_behavior(Some(tb));
                }
                if let Some(ms) = om.duration_ms() {
                    self.cold.make_mut_motion().set_duration_ms(ms);
                    self.clear_text_str_slot(TextStrSlot::DurationCustom);
                } else if om.duration_initial() {
                    self.cold.make_mut_motion().set_duration_initial();
                    self.clear_text_str_slot(TextStrSlot::DurationCustom);
                } else if om.duration_is_custom() {
                    self.cold.make_mut_motion().set_duration_custom();
                }
                if let Some(ms) = om.delay_ms() {
                    self.cold.make_mut_motion().set_delay_ms(ms);
                    self.clear_text_str_slot(TextStrSlot::DelayCustom);
                } else if om.delay_is_custom() {
                    self.cold.make_mut_motion().set_delay_custom();
                }
                if let Some(tt) = om.timing() {
                    match tt {
                        TransitionTiming::CubicBezier => {
                            let m = self.cold.make_mut_motion();
                            m.set_timing_bezier_p1(om.bezier[0], om.bezier[1]);
                            m.set_timing_bezier_p2(om.bezier[2], om.bezier[3]);
                            self.clear_text_str_slot(TextStrSlot::EaseCustom);
                        }
                        TransitionTiming::Steps => {
                            if let Some((cnt, pos)) = om.timing_steps() {
                                self.cold.make_mut_motion().set_timing_steps(cnt, pos);
                            }
                            self.clear_text_str_slot(TextStrSlot::EaseCustom);
                        }
                        other_tt => {
                            self.cold.make_mut_motion().set_timing(Some(other_tt));
                            if other_tt != TransitionTiming::Custom {
                                self.clear_text_str_slot(TextStrSlot::EaseCustom);
                            }
                        }
                    }
                }
                if let Some(anim) = om.animation() {
                    self.cold.make_mut_motion().set_animation(Some(anim));
                    if anim != AnimationPreset::Custom {
                        self.clear_text_str_slot(TextStrSlot::AnimationCustom);
                    }
                }
                if let Some(fill) = om.fill() {
                    self.cold.make_mut_motion().set_fill(Some(fill));
                }
                if let Some(stroke) = om.stroke() {
                    self.cold.make_mut_motion().set_stroke(Some(stroke));
                }
                if let Some(sw) = om.stroke_width() {
                    self.cold
                        .make_mut_motion()
                        .set_stroke_width(sw, om.stroke_width_is_px());
                }
                if let Some(fca) = om.forced_color_adjust() {
                    self.cold
                        .make_mut_motion()
                        .set_forced_color_adjust(Some(fca));
                }
                if let Some(sr) = om.sr_only_opt() {
                    self.cold.make_mut_motion().set_sr_only(Some(sr));
                }
            }
        }

        if let Some(oia) = other.cold_interactivity() {
            if !oia.is_empty() {
                if let Some(ac) = oia.accent_color() {
                    self.cold.make_mut_interactivity().set_accent_color(Some(ac));
                    if ac != AccentColor::Custom {
                        self.clear_text_str_slot(TextStrSlot::AccentColorCustom);
                    }
                }
                if let Some(ap) = oia.appearance() {
                    self.cold.make_mut_interactivity().set_appearance(Some(ap));
                }
                if let Some(cc) = oia.caret_color() {
                    self.cold.make_mut_interactivity().set_caret_color(Some(cc));
                    if cc != CaretColor::Custom {
                        self.clear_text_str_slot(TextStrSlot::CaretColorCustom);
                    }
                }
                if let Some(cs) = oia.color_scheme() {
                    self.cold.make_mut_interactivity().set_color_scheme(Some(cs));
                }
                if let Some(cur) = oia.cursor() {
                    self.cold.make_mut_interactivity().set_cursor(Some(cur));
                    if cur != Cursor::Custom {
                        self.clear_text_str_slot(TextStrSlot::CursorCustom);
                    }
                }
                if let Some(fs) = oia.field_sizing() {
                    self.cold.make_mut_interactivity().set_field_sizing(Some(fs));
                }
                if let Some(pe) = oia.pointer_events() {
                    self.cold.make_mut_interactivity().set_pointer_events(Some(pe));
                }
                if let Some(r) = oia.resize() {
                    self.cold.make_mut_interactivity().set_resize(Some(r));
                }
                if let Some(sb) = oia.scroll_behavior() {
                    self.cold.make_mut_interactivity().set_scroll_behavior(Some(sb));
                }
                if let Some(thumb) = oia.scrollbar_thumb() {
                    if thumb == ScrollbarColorPart::Auto && oia.scrollbar_track().is_none() {
                        self.cold.make_mut_interactivity().set_scrollbar_color_auto();
                        self.clear_text_str_slot(TextStrSlot::ScrollbarColorCustom);
                    } else if thumb == ScrollbarColorPart::Custom {
                        let ia = self.cold.make_mut_interactivity();
                        ia.set_scrollbar_thumb(Some(ScrollbarColorPart::Custom));
                        ia.set_scrollbar_track(None);
                    } else {
                        self.cold.make_mut_interactivity().set_scrollbar_thumb(Some(thumb));
                        self.clear_text_str_slot(TextStrSlot::ScrollbarColorCustom);
                    }
                }
                if let Some(track) = oia.scrollbar_track() {
                    let ia = self.cold.make_mut_interactivity();
                    if ia.scrollbar_thumb() == Some(ScrollbarColorPart::Custom)
                        || ia.scrollbar_thumb() == Some(ScrollbarColorPart::Auto)
                    {
                        ia.set_scrollbar_thumb(None);
                    }
                    ia.set_scrollbar_track(Some(track));
                    self.clear_text_str_slot(TextStrSlot::ScrollbarColorCustom);
                }
                if let Some(sw) = oia.scrollbar_width() {
                    self.cold.make_mut_interactivity().set_scrollbar_width(Some(sw));
                }
                if let Some(sg) = oia.scrollbar_gutter() {
                    self.cold.make_mut_interactivity().set_scrollbar_gutter(Some(sg));
                }
                for (idx, px) in oia.scroll_margin_px().into_iter().enumerate() {
                    if let Some(px) = px {
                        self.cold.make_mut_interactivity().set_scroll_margin(1u8 << idx, px);
                    }
                }
                for (idx, px) in oia.scroll_padding_px().into_iter().enumerate() {
                    if let Some(px) = px {
                        self.cold.make_mut_interactivity().set_scroll_padding(1u8 << idx, px);
                    }
                }
                if let Some(a) = oia.scroll_snap_align() {
                    self.cold.make_mut_interactivity().set_scroll_snap_align(Some(a));
                }
                if let Some(s) = oia.scroll_snap_stop() {
                    self.cold.make_mut_interactivity().set_scroll_snap_stop(Some(s));
                }
                if let Some(t) = oia.scroll_snap_type() {
                    self.cold.make_mut_interactivity().set_scroll_snap_type(Some(t));
                }
                if let Some(st) = oia.scroll_snap_strictness() {
                    self.cold.make_mut_interactivity().set_scroll_snap_strictness(Some(st));
                }
                let ta = oia.touch_action();
                if !ta.is_empty() {
                    self.cold.make_mut_interactivity().apply_touch_action(ta);
                }
                if let Some(us) = oia.user_select() {
                    self.cold.make_mut_interactivity().set_user_select(Some(us));
                }
                if let Some(wc) = oia.will_change() {
                    self.cold.make_mut_interactivity().set_will_change(Some(wc));
                    if wc != WillChange::Custom {
                        self.clear_text_str_slot(TextStrSlot::WillChangeCustom);
                    }
                }
            }
        }

        if let Some(ot) = other.typo() {
            let t = self.typo.make_mut();
            if ot.font_weight_custom.is_some() { t.font_weight_custom = ot.font_weight_custom; }
            if ot.font_smoothing.is_some() { t.font_smoothing = ot.font_smoothing; }
            if ot.font_stretch.is_some() { t.font_stretch = ot.font_stretch; }
            if !ot.font_variant_numeric.is_empty() {
                t.font_variant_numeric = t.font_variant_numeric.merge(ot.font_variant_numeric);
            }
            if ot.letter_spacing.is_some() { t.letter_spacing = ot.letter_spacing; }
            if ot.line_clamp.is_some() { t.line_clamp = ot.line_clamp; }
            if ot.list_style_type.is_some() { t.list_style_type = ot.list_style_type; }
            if ot.list_style_position.is_some() { t.list_style_position = ot.list_style_position; }
            if ot.list_style_image.is_some() { t.list_style_image = ot.list_style_image; }
            if ot.text_color_keyword.is_some() {
                t.text_color_keyword = ot.text_color_keyword;
                self.hot.flags.set_has_text_color(false);
            }
            if !ot.decoration_line.is_empty() {
                t.decoration_line = t.decoration_line.apply(ot.decoration_line);
            }
            if ot.decoration_color.is_some() { t.decoration_color = ot.decoration_color; }
            if ot.decoration_style.is_some() { t.decoration_style = ot.decoration_style; }
            if ot.decoration_thickness.is_some() { t.decoration_thickness = ot.decoration_thickness; }
            if ot.underline_offset.is_some() { t.underline_offset = ot.underline_offset; }
            if ot.text_transform.is_some() { t.text_transform = ot.text_transform; }
            if let Some(to) = ot.text_overflow {
                t.text_overflow = Some(to);
                if to == TextOverflow::Clip {
                    self.hot.flags.set_truncate(false);
                }
            }
            if ot.text_wrap.is_some() { t.text_wrap = ot.text_wrap; }
            if ot.text_indent.is_some() { t.text_indent = ot.text_indent; }
            if ot.tab_size.is_some() { t.tab_size = ot.tab_size; }
            if ot.vertical_align.is_some() { t.vertical_align = ot.vertical_align; }
            if ot.word_break.is_some() { t.word_break = ot.word_break; }
            if ot.overflow_wrap.is_some() { t.overflow_wrap = ot.overflow_wrap; }
            if ot.hyphens.is_some() { t.hyphens = ot.hyphens; }
            if ot.content.is_some() { t.content = ot.content; }
        }

        if let Some(os) = other.text_strings() {
            if !os.is_empty() {
                let (_, s) = self.typo.make_mut_with_strings();
                for slot in TextStrSlot::ALL {
                    if let Some(val) = os.get(slot) {
                        s.set(slot, val);
                        if slot == TextStrSlot::FontFamilyCustom {
                            self.hot.flags.set_font_family(None);
                        }
                    }
                }
            }
        }

        self.variants.extend_from_slice(other.variants());
        self.variants.extend_extended(other.extended_variants());
        self.variants.merge_markers(other.selector_markers());
        self.recompute_features();
        self
    }

    /// Alias for [`Self::mix`].
    #[inline]
    pub fn merge<'a>(self, other: impl Into<StyleRef<'a>>) -> Self {
        self.mix(other)
    }

    /// Resolves responsive breakpoints (`base -> sm -> md -> lg -> xl -> 2xl`).
    pub fn resolve_for_width(&self, viewport_width: f32) -> ResolvedStyle {
        if !has_context_variants(
            self.variants.as_slice(),
            self.variants.extended_slice(),
            true,
            false,
            false,
        ) {
            return self.clone();
        }
        resolve_into_owned_storage(
            self.hot,
            self.cold.clone(),
            self.typo.clone(),
            self.variants.as_slice(),
            self.variants.extended_slice(),
            self.variants.markers(),
            Some(viewport_width),
            None,
            None,
        )
    }

    /// Resolves `dark:` overrides according to `is_dark`.
    pub fn resolve_dark(&self, is_dark: bool) -> ResolvedStyle {
        if !has_context_variants(
            self.variants.as_slice(),
            self.variants.extended_slice(),
            false,
            true,
            false,
        ) {
            return self.clone();
        }
        resolve_into_owned_storage(
            self.hot,
            self.cold.clone(),
            self.typo.clone(),
            self.variants.as_slice(),
            self.variants.extended_slice(),
            self.variants.markers(),
            None,
            Some(is_dark),
            None,
        )
    }

    /// Resolves both responsive breakpoints and `dark:` overrides in one pass.
    pub fn resolve(&self, viewport_width: f32, is_dark: bool) -> ResolvedStyle {
        if !has_context_variants(
            self.variants.as_slice(),
            self.variants.extended_slice(),
            true,
            true,
            false,
        ) {
            return self.clone();
        }
        resolve_into_owned_storage(
            self.hot,
            self.cold.clone(),
            self.typo.clone(),
            self.variants.as_slice(),
            self.variants.extended_slice(),
            self.variants.markers(),
            Some(viewport_width),
            Some(is_dark),
            None,
        )
    }

    /// Resolves responsive breakpoints, `dark:` mode, and active interactive states
    /// (`hover`, `focus`, `focus-visible`, `active`, `disabled`) across all 15 Tailwind sections.
    pub fn resolve_with_states(
        &self,
        viewport_width: f32,
        is_dark: bool,
        active_states: VariantKey,
    ) -> ResolvedStyle {
        if !has_context_variants(
            self.variants.as_slice(),
            self.variants.extended_slice(),
            true,
            true,
            true,
        ) {
            return self.clone();
        }
        resolve_into_owned_storage(
            self.hot,
            self.cold.clone(),
            self.typo.clone(),
            self.variants.as_slice(),
            self.variants.extended_slice(),
            self.variants.markers(),
            Some(viewport_width),
            Some(is_dark),
            Some(active_states),
        )
    }

    /// Evaluates all standard and extended selector variants against `ctx`.
    #[inline]
    pub fn resolve_with_selector_ctx(&self, ctx: &SelectorEvalContext) -> ResolvedStyle {
        self.as_style_ref().resolve_with_selector_ctx(ctx)
    }
}
