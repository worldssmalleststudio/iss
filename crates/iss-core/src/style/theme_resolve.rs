//! Live Tailwind CSS v4 theme-variable resolution (`resolve_theme`, `resolve_theme_stack`,
//! fused single-pass `resolve_theme_and_viewport`) and cascade-shadowing helpers.

use crate::theme::IssTheme;
use super::*;

/// Strips any earlier unconditional base [`ThemeVarBinding`] shadowed by a concrete base [`StyleOp`].
#[inline]
pub(crate) fn clear_shadowed_base_binding_for_op(variants: &mut VariantStorage, op: StyleOp) {
    if !variants.has_theme_bindings() {
        return;
    }
    match op {
        StyleOp::Bg(_) | StyleOp::BgColorKeyword(_) => {
            variants.remove_base_theme_bindings(|b| b.target == ThemeVarTarget::Bg);
        }
        StyleOp::TextColor(_) | StyleOp::TextColorKeyword(_) => {
            variants.remove_base_theme_bindings(|b| b.target == ThemeVarTarget::TextColor);
        }
        StyleOp::BorderColor(_) | StyleOp::BorderColorKeyword(_) => {
            variants.remove_base_theme_bindings(|b| {
                matches!(
                    b.target,
                    ThemeVarTarget::BorderColor
                        | ThemeVarTarget::BorderSideColor
                        | ThemeVarTarget::BorderSideColorLogical
                )
            });
        }
        StyleOp::BorderSideColor { mask, .. } | StyleOp::BorderSideColorKeyword { mask, .. } => {
            variants.remove_base_theme_bindings(|b| {
                b.target == ThemeVarTarget::BorderSideColor && (b.mask & mask) == b.mask
            });
        }
        StyleOp::BgFromColor(_) | StyleOp::BgFromColorKeyword(_) => {
            variants.remove_base_theme_bindings(|b| b.target == ThemeVarTarget::BgFromColor);
        }
        StyleOp::BgViaNone | StyleOp::BgViaColor(_) | StyleOp::BgViaColorKeyword(_) => {
            variants.remove_base_theme_bindings(|b| b.target == ThemeVarTarget::BgViaColor);
        }
        StyleOp::BgToColor(_) | StyleOp::BgToColorKeyword(_) => {
            variants.remove_base_theme_bindings(|b| b.target == ThemeVarTarget::BgToColor);
        }
        StyleOp::Pad { mask, .. } => {
            variants.remove_base_theme_bindings(|b| {
                b.target == ThemeVarTarget::Pad && (b.mask & mask) == b.mask
            });
        }
        StyleOp::Margin { mask, .. } => {
            let sides = mask & 0b1111;
            variants.remove_base_theme_bindings(|b| {
                b.target == ThemeVarTarget::Margin && ((b.mask & 0b1111) & sides) == (b.mask & 0b1111)
            });
        }
        StyleOp::Gap { mask, .. } => {
            variants.remove_base_theme_bindings(|b| {
                b.target == ThemeVarTarget::Gap && (b.mask & mask) == b.mask
            });
        }
        StyleOp::Width(_) => {
            variants.remove_base_theme_bindings(|b| b.target == ThemeVarTarget::Width);
        }
        StyleOp::Height(_) => {
            variants.remove_base_theme_bindings(|b| b.target == ThemeVarTarget::Height);
        }
        StyleOp::BorderRadius { mask, .. } => {
            variants.remove_base_theme_bindings(|b| {
                b.target == ThemeVarTarget::BorderRadius && (b.mask & mask) == b.mask
            });
        }
        StyleOp::BorderWidth { mask, .. } => {
            variants.remove_base_theme_bindings(|b| {
                b.target == ThemeVarTarget::BorderWidth && (b.mask & mask) == b.mask
            });
        }
        StyleOp::FontFamily(_) => {
            variants.remove_base_theme_bindings(|b| b.target == ThemeVarTarget::FontFamily);
        }
        StyleOp::FontSize { .. } => {
            variants.remove_base_theme_bindings(|b| b.target == ThemeVarTarget::FontSize);
        }
        StyleOp::LineHeight(_) => {
            variants.remove_base_theme_bindings(|b| b.target == ThemeVarTarget::LineHeight);
        }
        StyleOp::LetterSpacing(_) => {
            variants.remove_base_theme_bindings(|b| b.target == ThemeVarTarget::LetterSpacing);
        }
        StyleOp::Shadow(_) | StyleOp::ShadowCustom(_) => {
            variants.remove_base_theme_bindings(|b| b.target == ThemeVarTarget::BoxShadow);
        }
        StyleOp::TransitionTiming(_) => {
            variants.remove_base_theme_bindings(|b| b.target == ThemeVarTarget::TransitionTiming);
        }
        _ => {}
    }
}

/// Strips base [`ThemeVarBinding`] entries in `dst` that are concretely overridden by `other` in
/// [`IssStyle::mix`], preserving exact Tailwind CSS v4 cascade semantics.
pub(crate) fn clear_shadowed_base_bindings_for_mix(
    dst: &mut VariantStorage,
    other: &StyleRef<'_>,
) {
    if !dst.has_theme_bindings() {
        return;
    }
    let oh = other.hot();
    let pad_mask = (u8::from(oh.pad[0].is_some()))
        | (u8::from(oh.pad[1].is_some()) << 1)
        | (u8::from(oh.pad[2].is_some()) << 2)
        | (u8::from(oh.pad[3].is_some()) << 3);
    let margin_mask = (u8::from(oh.margin[0].is_some()))
        | (u8::from(oh.margin[1].is_some()) << 1)
        | (u8::from(oh.margin[2].is_some()) << 2)
        | (u8::from(oh.margin[3].is_some()) << 3)
        | oh.flags.margin_auto_mask();
    let bw_mask = (u8::from(oh.border_width[0].is_some()))
        | (u8::from(oh.border_width[1].is_some()) << 1)
        | (u8::from(oh.border_width[2].is_some()) << 2)
        | (u8::from(oh.border_width[3].is_some()) << 3);
    let rad_mask = (u8::from(oh.border_radius[0].is_some()))
        | (u8::from(oh.border_radius[1].is_some()) << 1)
        | (u8::from(oh.border_radius[2].is_some()) << 2)
        | (u8::from(oh.border_radius[3].is_some()) << 3);
    let gap_mask = u8::from(oh.gap[0].is_some()) | (u8::from(oh.gap[1].is_some()) << 1);
    let ob = other.cold_bg();
    let obo = other.cold_border();
    let ot = other.typo();

    dst.remove_base_theme_bindings(|b| match b.target {
        ThemeVarTarget::Bg => {
            oh.flags.has_bg() || ob.is_some_and(|x| x.color_keyword.is_some())
        }
        ThemeVarTarget::TextColor => {
            oh.flags.has_text_color() || ot.is_some_and(|x| x.text_color_keyword.is_some())
        }
        ThemeVarTarget::BorderColor => {
            oh.flags.has_border_color()
                || obo.is_some_and(|x| x.border_color_keyword.is_some())
        }
        ThemeVarTarget::BorderSideColor => {
            oh.flags.has_border_color()
                || obo.is_some_and(|x| {
                    let mut m = 0u8;
                    for i in 0..4 {
                        if x.side_color(i).is_some() || x.side_color_keyword(i).is_some() {
                            m |= 1u8 << i;
                        }
                    }
                    (m & b.mask) == b.mask
                })
        }
        ThemeVarTarget::BgFromColor => {
            ob.is_some_and(|x| x.from_color().is_some() || x.from_color_keyword().is_some())
        }
        ThemeVarTarget::BgViaColor => ob.is_some_and(|x| {
            x.via_cleared() || x.via_color().is_some() || x.via_color_keyword().is_some()
        }),
        ThemeVarTarget::BgToColor => {
            ob.is_some_and(|x| x.to_color().is_some() || x.to_color_keyword().is_some())
        }
        ThemeVarTarget::Pad => (pad_mask & b.mask) == b.mask,
        ThemeVarTarget::Margin => {
            let sides = b.mask & 0b1111;
            (margin_mask & sides) == sides
        }
        ThemeVarTarget::Gap => (gap_mask & b.mask) == b.mask,
        ThemeVarTarget::Width => oh.width.is_some(),
        ThemeVarTarget::Height => oh.height.is_some(),
        ThemeVarTarget::BorderRadius => (rad_mask & b.mask) == b.mask,
        ThemeVarTarget::BorderWidth => (bw_mask & b.mask) == b.mask,
        ThemeVarTarget::FontFamily => {
            oh.flags.font_family().is_some()
                || other
                    .text_strings()
                    .is_some_and(|s| s.has(TextStrSlot::FontFamilyCustom))
        }
        ThemeVarTarget::FontSize => oh.font_size.is_some(),
        ThemeVarTarget::LineHeight => oh.line_height_opt().is_some(),
        ThemeVarTarget::LetterSpacing => ot.is_some_and(|x| x.letter_spacing.is_some()),
        ThemeVarTarget::BoxShadow => oh.flags.shadow().is_some(),
        _ => false,
    });
}

#[inline]
fn apply_theme_bindings_slice(
    out: &mut IssStyle,
    bindings: &[ThemeVarBinding],
    themes: &[&IssTheme],
) {
    for b in bindings {
        if b.key == VariantKey::BASE && b.chain.is_empty() {
            resolve_binding_ops(themes, b, |op| out.apply_op_raw(op));
        } else if b.chain.is_empty() {
            resolve_binding_ops(themes, b, |op| {
                out.variants.push(VariantEntry { key: b.key, op });
            });
        } else {
            resolve_binding_ops(themes, b, |op| {
                out.variants.push_extended(ExtendedVariantEntry {
                    key: b.key,
                    chain: b.chain,
                    op,
                });
            });
        }
    }
}

impl<'a> StyleRef<'a> {
    /// Returns all out-of-line theme-variable bindings attached to this style (empty for non-themed styles).
    #[inline]
    pub fn theme_bindings(&self) -> &[ThemeVarBinding] {
        match self {
            Self::Static(c) => match c.ext_variants {
                Some(ext) => ext.theme_bindings,
                None => &[],
            },
            Self::Borrowed(s) => s.variants.theme_bindings_slice(),
            Self::Owned(s) => s.variants.theme_bindings_slice(),
        }
    }

    /// Fast O(1) check returning `true` only when this style carries unresolved theme-variable tokens.
    #[inline]
    pub fn has_theme_tokens(&self) -> bool {
        self.features().contains(FeatureFlags::HAS_THEME_TOKENS)
    }

    /// Resolves all theme-variable bindings (`(--var)`, `(--var)/alpha`, `[var(--var, fallback)]`)
    /// against `theme`, converting base bindings into concrete fields and conditional bindings
    /// into concrete `VariantEntry` / `ExtendedVariantEntry` entries.
    #[inline]
    pub fn resolve_theme(&self, theme: &IssTheme) -> IssStyle {
        self.resolve_theme_stack(&[theme])
    }

    /// Resolves all theme-variable bindings against an ordered inheritance stack of themes
    /// (outermost first, innermost last) plus CSS `var(--x, fallback)` literals.
    pub fn resolve_theme_stack(&self, themes: &[&IssTheme]) -> IssStyle {
        if !self.has_theme_tokens() {
            return self.clone().into_owned();
        }
        match self {
            Self::Static(c) => {
                let bindings = match c.ext_variants {
                    Some(ext) => ext.theme_bindings,
                    None => &[],
                };
                let mut out = TwStyle(c).to_style();
                if bindings.is_empty() {
                    out.hot.features = out.hot.features.without(FeatureFlags::HAS_THEME_TOKENS);
                    return out;
                }
                out.variants.clear_theme_bindings();
                apply_theme_bindings_slice(&mut out, bindings, themes);
                out.recompute_features();
                out
            }
            Self::Borrowed(s) => {
                let bindings = s.variants.theme_bindings_slice();
                let mut out = (*s).clone();
                if bindings.is_empty() {
                    out.hot.features = out.hot.features.without(FeatureFlags::HAS_THEME_TOKENS);
                    return out;
                }
                out.variants.clear_theme_bindings();
                apply_theme_bindings_slice(&mut out, bindings, themes);
                out.recompute_features();
                out
            }
            Self::Owned(s) => {
                let bindings = s.variants.theme_bindings_slice();
                let mut out = s.clone();
                if bindings.is_empty() {
                    out.hot.features = out.hot.features.without(FeatureFlags::HAS_THEME_TOKENS);
                    return out;
                }
                out.variants.clear_theme_bindings();
                apply_theme_bindings_slice(&mut out, bindings, themes);
                out.recompute_features();
                out
            }
        }
    }

    /// Fused single-pass theme-token + viewport/dark resolution with zero intermediate
    /// `IssStyle` clones, zero `Vec<ThemeVarBinding>` copies, and ONE `recompute_features()` call.
    pub fn resolve_theme_and_viewport(
        &self,
        themes: &[&IssTheme],
        vp: &ViewportResolveCtx,
    ) -> IssStyle {
        if !self.has_theme_tokens() {
            return self.clone().resolve_viewport(vp).into_owned();
        }
        let bindings = self.theme_bindings();
        let variants = self.variants();
        let extended = self.extended_variants();
        let markers = self.selector_markers();
        let has_sel_state = self.features().contains(FeatureFlags::HAS_SELECTOR_STATE);

        // Fallback to exact two-step path when RTL flipping or media-pref extended selectors exist.
        let has_media_ext = has_sel_state
            && (extended
                .iter()
                .any(|e| e.chain.contains_media_pref() && !e.chain.contains_pseudo())
                || bindings
                    .iter()
                    .any(|b| !b.chain.is_empty() && b.chain.contains_media_pref() && !b.chain.contains_pseudo()));
        if vp.direction.is_rtl() || has_media_ext {
            let themed = self.resolve_theme_stack(themes);
            return themed.resolve_viewport(vp);
        }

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

        let resolve_dark_opt = (vp.theme_mode == IssThemeMode::System).then_some(vp.is_dark);
        let vw = vp.width;

        // Ultra-fast single-pass path when no non-theme variants/extended selectors exist
        // (avoids 864 B stack init and scans `bindings` exactly ONCE).
        if variants.is_empty() && extended.is_empty() && !has_sel_state {
            let mut single_cond: Option<(QueryCascadeKey, StyleOp)> = None;
            let mut extra_cond: Vec<(QueryCascadeKey, StyleOp)> = Vec::new();
            let mut needs_sort = false;
            let mut last_key: Option<QueryCascadeKey> = None;
            let mut deferred_states: Option<Vec<VariantEntry>> = None;

            for b in bindings {
                if b.key == VariantKey::BASE {
                    resolve_binding_ops(themes, b, |op| out.apply_op_raw(op));
                    continue;
                }
                if !b.key.matches_width(vw) {
                    continue;
                }
                if let Some(d) = resolve_dark_opt {
                    if b.key.has_dark() && !d {
                        continue;
                    }
                }
                let dark_ok = match resolve_dark_opt {
                    Some(d) => !b.key.has_dark() || d,
                    None => !b.key.has_dark(),
                };
                let mut rk = VariantKey(b.key.0 & !VariantKey::BREAKPOINT_MASK);
                if resolve_dark_opt.is_some() {
                    rk = rk.without(VariantKey::DARK);
                }
                let apply_now = dark_ok && !b.key.has_states();
                if apply_now {
                    let ckey = query_cascade_key(b.key, &SelectorChain::EMPTY);
                    resolve_binding_ops(themes, b, |op| {
                        if let Some(prev) = last_key {
                            if ckey < prev {
                                needs_sort = true;
                            }
                        }
                        last_key = Some(ckey);
                        if single_cond.is_none() && extra_cond.is_empty() {
                            single_cond = Some((ckey, op));
                        } else {
                            if let Some(first) = single_cond.take() {
                                extra_cond.push(first);
                            }
                            extra_cond.push((ckey, op));
                        }
                        if rk == VariantKey::IMPORTANT {
                            deferred_states
                                .get_or_insert_with(Vec::new)
                                .push(VariantEntry { key: rk, op });
                        }
                    });
                } else if rk != VariantKey::BASE {
                    resolve_binding_ops(themes, b, |op| {
                        deferred_states
                            .get_or_insert_with(Vec::new)
                            .push(VariantEntry { key: rk, op });
                    });
                }
            }

            if let Some((_, op)) = single_cond {
                out.apply_op_raw(op);
            } else if !extra_cond.is_empty() {
                if needs_sort {
                    extra_cond.sort_by_key(|(k, _)| *k);
                }
                for &(_, op) in &extra_cond {
                    out.apply_op_raw(op);
                }
            }
            if let Some(mut v) = deferred_states {
                let any_st = v.iter().any(|e| e.key.has_states());
                if !any_st {
                    v.retain(|e| e.key != VariantKey::IMPORTANT);
                }
                if !v.is_empty() {
                    out.variants = VariantStorage::Owned(v);
                }
            }
            if !markers.is_empty() {
                out.variants.merge_markers(markers);
            }
            out.recompute_features();
            return out;
        }

        // 1. General path: apply unconditional base theme bindings directly into `out`.
        let mut any_state_entries = false;
        let mut has_cond_matches = false;
        for b in bindings {
            if b.key == VariantKey::BASE && b.chain.is_empty() {
                resolve_binding_ops(themes, b, |op| out.apply_op_raw(op));
            } else {
                if b.key.has_states() {
                    any_state_entries = true;
                }
                has_cond_matches = true;
            }
        }
        if !variants.is_empty() || !extended.is_empty() {
            has_cond_matches = true;
            for e in variants {
                if e.key.has_states() {
                    any_state_entries = true;
                    break;
                }
            }
            if !any_state_entries {
                for e in extended {
                    if e.key.has_states() {
                        any_state_entries = true;
                        break;
                    }
                }
            }
        }

        // 2. Single-pass cascade for conditional variants, extended variants, and conditional theme bindings.
        if has_cond_matches {
            const STACK_CAP: usize = 24;
            let mut stack_buf: [(QueryCascadeKey, StyleOp); STACK_CAP] =
                [((0, 0, 0, 0, 0), StyleOp::FlexGrow(0.0)); STACK_CAP];
            let mut stack_len: usize = 0;
            let mut overflow: Vec<(QueryCascadeKey, StyleOp)> = Vec::new();
            let mut needs_sort = false;
            let mut last_key: Option<QueryCascadeKey> = None;

            let mut push_matched = |k: QueryCascadeKey, op: StyleOp| {
                if let Some(prev) = last_key {
                    if k < prev {
                        needs_sort = true;
                    }
                }
                last_key = Some(k);
                if overflow.is_empty() && stack_len < STACK_CAP {
                    stack_buf[stack_len] = (k, op);
                    stack_len += 1;
                } else {
                    if overflow.is_empty() {
                        overflow.reserve(stack_len + 8);
                        overflow.extend_from_slice(&stack_buf[..stack_len]);
                    }
                    overflow.push((k, op));
                }
            };

            // Standard non-theme variants
            for entry in variants {
                if !entry.key.matches_width(vw) {
                    continue;
                }
                let dark_ok = match resolve_dark_opt {
                    Some(d) => !entry.key.has_dark() || d,
                    None => !entry.key.has_dark(),
                };
                if dark_ok && !entry.key.has_states() {
                    push_matched(query_cascade_key(entry.key, &SelectorChain::EMPTY), entry.op);
                }
                let mut rk = VariantKey(entry.key.0 & !VariantKey::BREAKPOINT_MASK);
                if let Some(d) = resolve_dark_opt {
                    if entry.key.has_dark() && !d {
                        continue;
                    }
                    rk = rk.without(VariantKey::DARK);
                }
                if rk == VariantKey::IMPORTANT && !any_state_entries {
                    rk = VariantKey::BASE;
                }
                if rk != VariantKey::BASE {
                    out.variants.push(VariantEntry {
                        key: rk,
                        op: entry.op,
                    });
                }
            }

            // Non-theme extended variants
            for entry in extended {
                if !entry.key.matches_width(vw) || !entry.chain.matches_viewport_width(vw) {
                    continue;
                }
                if let Some(d) = resolve_dark_opt {
                    if entry.key.has_dark() && !d {
                        continue;
                    }
                }
                let dark_ok = match resolve_dark_opt {
                    Some(d) => !entry.key.has_dark() || d,
                    None => !entry.key.has_dark(),
                };
                if entry.chain.is_pure_viewport_chain() && dark_ok && !entry.key.has_states() {
                    push_matched(query_cascade_key(entry.key, &entry.chain), entry.op);
                }
                let mut rk = VariantKey(entry.key.0 & !VariantKey::BREAKPOINT_MASK);
                let mut rc = entry.chain;
                if rc.contains_viewport_query() {
                    rc = rc.without_viewport_queries();
                }
                if resolve_dark_opt.is_some() {
                    rk = rk.without(VariantKey::DARK);
                }
                if rc.is_empty() {
                    if rk == VariantKey::IMPORTANT && !any_state_entries {
                        rk = VariantKey::BASE;
                    }
                    if rk != VariantKey::BASE {
                        out.variants.push(VariantEntry {
                            key: rk,
                            op: entry.op,
                        });
                    }
                } else {
                    out.variants.push_extended(ExtendedVariantEntry {
                        key: rk,
                        chain: rc,
                        op: entry.op,
                    });
                }
            }

            // Conditional theme bindings (skip non-matching viewport/dark branches completely!)
            for b in bindings {
                if b.key == VariantKey::BASE && b.chain.is_empty() {
                    continue;
                }
                if !b.key.matches_width(vw) || !b.chain.matches_viewport_width(vw) {
                    continue;
                }
                if let Some(d) = resolve_dark_opt {
                    if b.key.has_dark() && !d {
                        continue;
                    }
                }
                let dark_ok = match resolve_dark_opt {
                    Some(d) => !b.key.has_dark() || d,
                    None => !b.key.has_dark(),
                };
                let mut rk = VariantKey(b.key.0 & !VariantKey::BREAKPOINT_MASK);
                let mut rc = b.chain;
                if rc.contains_viewport_query() {
                    rc = rc.without_viewport_queries();
                }
                if resolve_dark_opt.is_some() {
                    rk = rk.without(VariantKey::DARK);
                }
                if rc.is_empty() && rk == VariantKey::IMPORTANT && !any_state_entries {
                    rk = VariantKey::BASE;
                }
                let apply_now =
                    (b.chain.is_empty() || b.chain.is_pure_viewport_chain()) && dark_ok && !b.key.has_states();
                let ckey = if apply_now {
                    query_cascade_key(b.key, &b.chain)
                } else {
                    (0, 0, 0, 0, 0)
                };
                resolve_binding_ops(themes, b, |op| {
                    if apply_now {
                        push_matched(ckey, op);
                    }
                    if rc.is_empty() {
                        if rk != VariantKey::BASE {
                            out.variants.push(VariantEntry { key: rk, op });
                        }
                    } else {
                        out.variants.push_extended(ExtendedVariantEntry {
                            key: rk,
                            chain: rc,
                            op,
                        });
                    }
                });
            }

            // Replay matched conditional ops in exact Tailwind v4 cascade order.
            if !overflow.is_empty() {
                if needs_sort {
                    overflow.sort_by_key(|(k, _)| *k);
                }
                for &(_, op) in &overflow {
                    out.apply_op_raw(op);
                }
            } else if stack_len > 0 {
                let s = &mut stack_buf[..stack_len];
                if needs_sort {
                    for i in 1..s.len() {
                        let cur = s[i];
                        let mut j = i;
                        while j > 0 && s[j - 1].0 > cur.0 {
                            s[j] = s[j - 1];
                            j -= 1;
                        }
                        s[j] = cur;
                    }
                }
                for &(_, op) in s.iter() {
                    out.apply_op_raw(op);
                }
            }
        }

        if !markers.is_empty() {
            out.variants.merge_markers(markers);
        }
        out.recompute_features();
        out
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
    /// Returns all out-of-line theme-variable bindings attached to this style.
    #[inline]
    pub fn theme_bindings(&self) -> &[ThemeVarBinding] {
        self.variants.theme_bindings_slice()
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
