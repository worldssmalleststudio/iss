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
pub type QueryCascadeKey = (u8, u8, u8, i32, i32);

/// Zero-allocation small-buffer sorter for cascade-ordered `(QueryCascadeKey, StyleOp)` entries.
/// Avoids heap allocation completely for `<= N` matching ops and skips sorting when already ordered.
struct SmallCascadeBuf<const N: usize> {
    stack: [(QueryCascadeKey, StyleOp); N],
    len: usize,
    overflow: Vec<(QueryCascadeKey, StyleOp)>,
    needs_sort: bool,
    last_key: Option<QueryCascadeKey>,
}

impl<const N: usize> SmallCascadeBuf<N> {
    #[inline]
    fn new() -> Self {
        Self {
            stack: [((0, 0, 0, 0, 0), StyleOp::FlexGrow(0.0)); N],
            len: 0,
            overflow: Vec::new(),
            needs_sort: false,
            last_key: None,
        }
    }

    #[inline]
    fn is_empty(&self) -> bool {
        self.len == 0 && self.overflow.is_empty()
    }

    #[inline]
    fn push(&mut self, key: QueryCascadeKey, op: StyleOp) {
        if let Some(prev) = self.last_key {
            if key < prev {
                self.needs_sort = true;
            }
        }
        self.last_key = Some(key);
        if self.overflow.is_empty() && self.len < N {
            self.stack[self.len] = (key, op);
            self.len += 1;
        } else {
            if self.overflow.is_empty() {
                self.overflow.reserve(self.len + 8);
                self.overflow.extend_from_slice(&self.stack[..self.len]);
            }
            self.overflow.push((key, op));
        }
    }

    #[inline]
    fn sort_and_as_slice(&mut self) -> &[(QueryCascadeKey, StyleOp)] {
        if !self.overflow.is_empty() {
            if self.needs_sort {
                self.overflow.sort_by_key(|(k, _)| *k);
                self.needs_sort = false;
            }
            self.overflow.as_slice()
        } else {
            if self.needs_sort {
                let s = &mut self.stack[..self.len];
                for i in 1..s.len() {
                    let cur = s[i];
                    let mut j = i;
                    while j > 0 && s[j - 1].0 > cur.0 {
                        s[j] = s[j - 1];
                        j -= 1;
                    }
                    s[j] = cur;
                }
                self.needs_sort = false;
            }
            &self.stack[..self.len]
        }
    }
}

pub fn query_cascade_key(key: VariantKey, chain: &SelectorChain) -> QueryCascadeKey {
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
    theme_bindings: &[ThemeVarBinding],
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
    for b in theme_bindings {
        if (b.key.0 & mask) != 0 {
            return true;
        }
        if check_bp && b.chain.contains_viewport_query() {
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
    theme_bindings: &[ThemeVarBinding],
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
        let mut matched = SmallCascadeBuf::<32>::new();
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
                matched.push(query_cascade_key(entry.key, &SelectorChain::EMPTY), entry.op);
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
                matched.push(query_cascade_key(entry.key, &entry.chain), entry.op);
            }
        }
        for &(_, op) in matched.sort_and_as_slice() {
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

    if !theme_bindings.is_empty() {
        let mut kept: Vec<(QueryCascadeKey, ThemeVarBinding)> = Vec::with_capacity(theme_bindings.len());
        for &b in theme_bindings {
            let mut rk = b.key;
            let mut rc = b.chain;
            if let Some(w) = viewport_width {
                if !b.key.matches_width(w) || !b.chain.matches_viewport_width(w) {
                    continue;
                }
                rk = VariantKey(rk.0 & !VariantKey::BREAKPOINT_MASK);
                if rc.contains_viewport_query() {
                    rc = rc.without_viewport_queries();
                }
            }
            if let Some(dark) = is_dark {
                if b.key.has_dark() && !dark {
                    continue;
                }
                rk = rk.without(VariantKey::DARK);
            }
            if resolve_states {
                if !b.key.matches_states(states) {
                    continue;
                }
                rk = VariantKey(rk.0 & !VariantKey::STATE_MASK);
            }
            if rk == VariantKey::IMPORTANT && rc.is_empty() && (resolve_states || !any_state_entries) {
                rk = VariantKey::BASE;
            }
            let ckey = query_cascade_key(b.key, &b.chain);
            kept.push((ckey, ThemeVarBinding { key: rk, chain: rc, ..b }));
        }
        kept.sort_by_key(|(k, _)| *k);
        for (_, b) in kept {
            out.variants.push_theme_binding(b);
        }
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
        let tb = self.theme_bindings();
        if (variants.is_empty() && extended.is_empty() && tb.is_empty())
            || !has_context_variants(
                variants,
                extended,
                tb,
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
                    StyleRef::Static(c).theme_bindings(),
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
                s.variants.theme_bindings_slice(),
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
                s.variants.theme_bindings_slice(),
                viewport_width,
                is_dark,
                active_states,
            ),
        };
        StyleRef::Owned(owned)
    }

    /// Evaluates responsive, dark, interactive, and all extended selector variants
    /// (`group-*`, `peer-*`, structural, `has-*`, `not-*`, `in-*`, `max-*`, arbitrary breakpoints,
    /// and `@container` queries) against `ctx`.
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

        let mut out = IssStyle {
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

        // Fast zero-alloc collection of matching standard variants (`sm:`..`2xl:`, `dark:`, `hover:`).
        // Avoids initializing a 512 B stack buffer in the 99% case where `vars.len() <= 1`.
        let mut single_var: [(QueryCascadeKey, StyleOp); 1] =
            [((0, 0, 0, 0, 0), StyleOp::FlexGrow(0.0))];
        let mut single_var_len: usize = 0;
        let mut multi_var_buf: Option<SmallCascadeBuf<16>> = None;
        let mut has_remaining_vars = false;
        let is_dark_active = ctx.is_dark.unwrap_or(false);
        if vars.len() == 1 {
            let entry = &vars[0];
            let bp_ok = match ctx.viewport_width {
                Some(w) => entry.key.matches_width(w),
                None => !entry.key.has_breakpoints(),
            };
            let dark_ok = match ctx.is_dark {
                Some(dark) => !entry.key.has_dark() || dark,
                None => !entry.key.has_dark(),
            };
            if bp_ok && dark_ok && entry.key.matches_states(states_key) {
                single_var[0] = (query_cascade_key(entry.key, &SelectorChain::EMPTY), entry.op);
                single_var_len = 1;
            }
            if (ctx.viewport_width.is_none() && entry.key.has_breakpoints())
                || (ctx.is_dark.is_none() && entry.key.has_dark())
            {
                has_remaining_vars = true;
            }
        } else if vars.len() > 1 {
            let mut buf = SmallCascadeBuf::<16>::new();
            for entry in vars {
                let bp_ok = match ctx.viewport_width {
                    Some(w) => entry.key.matches_width(w),
                    None => !entry.key.has_breakpoints(),
                };
                let dark_ok = match ctx.is_dark {
                    Some(dark) => !entry.key.has_dark() || dark,
                    None => !entry.key.has_dark(),
                };
                if bp_ok && dark_ok && entry.key.matches_states(states_key) {
                    buf.push(query_cascade_key(entry.key, &SelectorChain::EMPTY), entry.op);
                }
                if (ctx.viewport_width.is_none() && entry.key.has_breakpoints())
                    || (ctx.is_dark.is_none() && entry.key.has_dark())
                {
                    has_remaining_vars = true;
                }
            }
            multi_var_buf = Some(buf);
        }
        let var_slice: &[(QueryCascadeKey, StyleOp)] = match multi_var_buf.as_mut() {
            Some(buf) => buf.sort_and_as_slice(),
            None => &single_var[..single_var_len],
        };

        let ext = self.extended_variants();
        let mut applied_any = false;
        let mut pseudo_count: usize = 0;

        if ext.is_empty() || is_pseudo_only_src {
            for &(_, op) in var_slice {
                out.apply_op_raw(op);
                applied_any = true;
            }
            if is_pseudo_only_src {
                pseudo_count = 1;
            }
        } else if let Some(se) = static_ext_source {
            // Fast path for compile-time `.rodata` styles: `se.extended[..se.last_non_pseudo]`
            // is ALREADY pre-sorted in exact `query_cascade_key` order (including `!important`
            // last), so we run ONE single linear pass with zero sorting and zero heap allocations.
            let scan_ext = &ext[..(se.last_non_pseudo as usize).min(ext.len())];
            pseudo_count = usize::from(se.pseudo_mask != 0);
            let mut vi: usize = 0;
            let vlen = var_slice.len();
            for entry in scan_ext {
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
                    if entry.key.has_dark() && !is_dark_active {
                        continue;
                    }
                }
                if !ctx.matches_chain(&entry.chain) {
                    continue;
                }
                while vi < vlen {
                    let vk = var_slice[vi].0;
                    let e_imp = u8::from(entry.key.has_important());
                    let e_st = u8::from(entry.key.has_states());
                    let e_dk = u8::from(entry.key.has_dark());
                    let e_bucket = (e_imp, e_st, e_dk);
                    let v_bucket = (vk.0, vk.1, vk.2);
                    let should_flush = if v_bucket < e_bucket {
                        true
                    } else if v_bucket > e_bucket {
                        false
                    } else if vk.3 == 0 && vk.4 == 0 {
                        // Base var (e.g. `dark:`) has min=0, max=0: always <= any ext entry in same bucket.
                        true
                    } else {
                        vk <= query_cascade_key(entry.key, &entry.chain)
                    };
                    if should_flush {
                        out.apply_op_raw(var_slice[vi].1);
                        vi += 1;
                    } else {
                        break;
                    }
                }
                out.apply_op_raw(entry.op);
                applied_any = true;
            }
            while vi < vlen {
                out.apply_op_raw(var_slice[vi].1);
                applied_any = true;
                vi += 1;
            }
        } else {
            // Runtime-parsed / typed-builder `OwnedExt` path: zero-allocation stack cascade buffer
            // (for <= 32 matches) merging standard `vars` and extended selector ops in exact order.
            let mut matched = SmallCascadeBuf::<32>::new();
            for &(k, op) in var_slice {
                matched.push(k, op);
            }
            for entry in ext {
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
                    if entry.key.has_dark() && !is_dark_active {
                        continue;
                    }
                }
                if ctx.matches_chain(&entry.chain) {
                    matched.push(query_cascade_key(entry.key, &entry.chain), entry.op);
                }
            }
            if !matched.is_empty() {
                for &(_, op) in matched.sort_and_as_slice() {
                    out.apply_op_raw(op);
                }
                applied_any = true;
            }
        }

        // Attach retained variants / pseudo-element entries / markers with ZERO heap allocations
        // whenever backed by a static `.rodata` bundle and no unresolved `vars` remain.
        if !has_remaining_vars {
            if let Some(se) = static_ext_source {
                if pseudo_count > 0 {
                    out.variants = VariantStorage::StaticPseudoOnly(se);
                } else if !se.markers.is_empty() {
                    out.variants = VariantStorage::StaticMarkersOnly(se);
                }
            } else {
                let markers = *self.selector_markers();
                if pseudo_count > 0 {
                    let mut kept = Vec::with_capacity(pseudo_count);
                    for entry in ext {
                        if entry.chain.contains_pseudo() {
                            kept.push(*entry);
                        }
                    }
                    out.variants = VariantStorage::from_pseudo_entries(Vec::new(), kept, markers);
                } else if !markers.is_empty() {
                    out.variants.merge_markers(&markers);
                }
            }
        } else {
            let mut rem_vars: Vec<VariantEntry> = Vec::new();
            for entry in vars {
                let mut rk = entry.key;
                if let Some(w) = ctx.viewport_width {
                    if !entry.key.matches_width(w) {
                        continue;
                    }
                    rk = VariantKey(rk.0 & !VariantKey::BREAKPOINT_MASK);
                }
                if let Some(dark) = ctx.is_dark {
                    if entry.key.has_dark() && !dark {
                        continue;
                    }
                    rk = rk.without(VariantKey::DARK);
                }
                if !entry.key.matches_states(states_key) {
                    continue;
                }
                rk = VariantKey(rk.0 & !VariantKey::STATE_MASK);
                if rk == VariantKey::IMPORTANT {
                    rk = VariantKey::BASE;
                }
                if rk != VariantKey::BASE {
                    rem_vars.push(VariantEntry { key: rk, op: entry.op });
                }
            }
            let markers = *self.selector_markers();
            let mut kept_pseudo = Vec::new();
            if pseudo_count > 0 {
                let slice = match static_ext_source {
                    Some(se) => &ext[(se.first_pseudo as usize).min(ext.len())..],
                    None => ext,
                };
                for entry in slice {
                    if entry.chain.contains_pseudo() {
                        kept_pseudo.push(*entry);
                    }
                }
            }
            out.variants = VariantStorage::from_pseudo_entries(rem_vars, kept_pseudo, markers);
        }

        let flipped = ctx.direction.is_rtl() && out.flip_logical_for_rtl_raw();
        if applied_any || flipped || has_remaining_vars {
            out.recompute_features();
        } else {
            let mut f = out.hot.features;
            f = FeatureFlags(
                f.0 & !(FeatureFlags::HAS_SELECTOR_STATE.0
                    | FeatureFlags::HAS_PSEUDO_ELEMENT.0
                    | FeatureFlags::HAS_DARK_VARIANT.0),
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
    /// Resolves responsive breakpoints (`base -> sm -> md -> lg -> xl -> 2xl`).
    pub fn resolve_for_width(&self, viewport_width: f32) -> ResolvedStyle {
        if !has_context_variants(
            self.variants.as_slice(),
            self.variants.extended_slice(),
            self.variants.theme_bindings_slice(),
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
            self.variants.theme_bindings_slice(),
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
            self.variants.theme_bindings_slice(),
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
            self.variants.theme_bindings_slice(),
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
            self.variants.theme_bindings_slice(),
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
            self.variants.theme_bindings_slice(),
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
            self.variants.theme_bindings_slice(),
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
            self.variants.theme_bindings_slice(),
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
