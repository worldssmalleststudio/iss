//! Directionality (`rtl`/`ltr`), media preference contexts, logical property bit flags on
//! [`ColdLayout`], real RTL logical flipping, and pseudo-element extraction helpers.

use crate::color::IssColor;
use super::*;

/// Writing direction for `rtl:*`/`ltr:*` variants and W3C CSS Logical Properties flipping.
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
        }
    }
}

impl ColdLayout {
    // Packed into spare bits 41..=61 of `ColdLayout::flags: u64` (zero extra bytes!).
    pub const LOGICAL_PAD_START_BIT: u64 = 1u64 << 41;
    pub const LOGICAL_PAD_END_BIT: u64 = 1u64 << 42;
    pub const LOGICAL_MARGIN_START_BIT: u64 = 1u64 << 43;
    pub const LOGICAL_MARGIN_END_BIT: u64 = 1u64 << 44;
    pub const LOGICAL_INSET_START_BIT: u64 = 1u64 << 45;
    pub const LOGICAL_INSET_END_BIT: u64 = 1u64 << 46;
    pub const LOGICAL_BORDER_START_BIT: u64 = 1u64 << 47;
    pub const LOGICAL_BORDER_END_BIT: u64 = 1u64 << 48;
    pub const LOGICAL_BORDER_COLOR_START_BIT: u64 = 1u64 << 49;
    pub const LOGICAL_BORDER_COLOR_END_BIT: u64 = 1u64 << 50;
    pub const LOGICAL_RADIUS_SS_BIT: u64 = 1u64 << 51;
    pub const LOGICAL_RADIUS_SE_BIT: u64 = 1u64 << 52;
    pub const LOGICAL_RADIUS_EE_BIT: u64 = 1u64 << 53;
    pub const LOGICAL_RADIUS_ES_BIT: u64 = 1u64 << 54;
    pub const RTL_FLIPPED_BIT: u64 = 1u64 << 55;
    pub const LOGICAL_SCROLL_M_START_BIT: u64 = 1u64 << 56;
    pub const LOGICAL_SCROLL_M_END_BIT: u64 = 1u64 << 57;
    pub const LOGICAL_SCROLL_P_START_BIT: u64 = 1u64 << 58;
    pub const LOGICAL_SCROLL_P_END_BIT: u64 = 1u64 << 59;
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

    pub const LOGICAL_ANY_MASK: u64 = Self::LOGICAL_PAD_START_BIT
        | Self::LOGICAL_PAD_END_BIT
        | Self::LOGICAL_MARGIN_START_BIT
        | Self::LOGICAL_MARGIN_END_BIT
        | Self::LOGICAL_INSET_START_BIT
        | Self::LOGICAL_INSET_END_BIT
        | Self::LOGICAL_BORDER_START_BIT
        | Self::LOGICAL_BORDER_END_BIT
        | Self::LOGICAL_BORDER_COLOR_START_BIT
        | Self::LOGICAL_BORDER_COLOR_END_BIT
        | Self::LOGICAL_RADIUS_SS_BIT
        | Self::LOGICAL_RADIUS_SE_BIT
        | Self::LOGICAL_RADIUS_EE_BIT
        | Self::LOGICAL_RADIUS_ES_BIT
        | Self::LOGICAL_SCROLL_M_START_BIT
        | Self::LOGICAL_SCROLL_M_END_BIT
        | Self::LOGICAL_SCROLL_P_START_BIT
        | Self::LOGICAL_SCROLL_P_END_BIT;

    #[inline]
    pub const fn has_logical_bits(&self) -> bool {
        (self.flags & Self::LOGICAL_ANY_MASK) != 0
    }

    #[inline]
    pub const fn logical_bits(&self) -> u64 {
        self.flags & Self::LOGICAL_ANY_MASK
    }

    #[inline]
    pub const fn rtl_flipped(&self) -> bool {
        (self.flags & Self::RTL_FLIPPED_BIT) != 0
    }

    #[inline]
    pub const fn set_logical_bits(&mut self, bits: u64) {
        self.flags |= bits & Self::LOGICAL_ANY_MASK;
    }

    #[inline]
    pub const fn clear_logical_bits(&mut self, bits: u64) {
        self.flags &= !(bits & Self::LOGICAL_ANY_MASK);
    }

    #[inline]
    pub const fn set_rtl_flipped(&mut self, flipped: bool) {
        if flipped {
            self.flags |= Self::RTL_FLIPPED_BIT;
        } else {
            self.flags &= !Self::RTL_FLIPPED_BIT;
        }
    }
}

impl IssStyle {
    /// Internal RTL logical flip that skips `recompute_features()` so multi-step resolution
    /// pipelines only recompute feature flags once at the end.
    pub(crate) fn flip_logical_for_rtl_raw(&mut self) -> bool {
        let already_flipped = self.cold.as_ref().is_some_and(ColdLayout::rtl_flipped);
        if already_flipped {
            return false;
        }

        let mut flipped_any = false;

        // Logical text-align: `start` -> `right`, `end` -> `left` in RTL.
        match self.hot.flags.text_align() {
            Some(TextAlign::Start) => {
                self.hot.flags.set_text_align(Some(TextAlign::Right));
                flipped_any = true;
            }
            Some(TextAlign::End) => {
                self.hot.flags.set_text_align(Some(TextAlign::Left));
                flipped_any = true;
            }
            _ => {}
        }

        // Logical flex-row horizontal flow in RTL.
        match self.hot.flags.flex_direction() {
            Some(FlexDirection::Row) => {
                self.hot.flags.set_flex_direction(Some(FlexDirection::RowReverse));
                flipped_any = true;
            }
            Some(FlexDirection::RowReverse) => {
                self.hot.flags.set_flex_direction(Some(FlexDirection::Row));
                flipped_any = true;
            }
            _ => {}
        }

        let lbits = self.cold.as_ref().map_or(0, ColdLayout::logical_bits);

        if (lbits & (ColdLayout::LOGICAL_PAD_START_BIT | ColdLayout::LOGICAL_PAD_END_BIT)) != 0 {
            self.hot.pad.swap(3, 1);
            flipped_any = true;
        }

        if (lbits & (ColdLayout::LOGICAL_MARGIN_START_BIT | ColdLayout::LOGICAL_MARGIN_END_BIT))
            != 0
        {
            self.hot.margin.swap(3, 1);
            let am = self.hot.flags.margin_auto_mask();
            let b_right = (am >> 1) & 1;
            let b_left = (am >> 3) & 1;
            let next_am = (am & !0b1010) | (b_left << 1) | (b_right << 3);
            self.hot.flags.set_margin_auto_mask(next_am);
            flipped_any = true;
        }

        if (lbits & (ColdLayout::LOGICAL_INSET_START_BIT | ColdLayout::LOGICAL_INSET_END_BIT)) != 0
        {
            let c = self.cold.make_mut();
            core::mem::swap(&mut c.pos_left, &mut c.pos_right);
            flipped_any = true;
        }

        if (lbits & (ColdLayout::LOGICAL_BORDER_START_BIT | ColdLayout::LOGICAL_BORDER_END_BIT))
            != 0
        {
            self.hot.border_width.swap(3, 1);
            flipped_any = true;
        }

        if (lbits
            & (ColdLayout::LOGICAL_BORDER_COLOR_START_BIT
                | ColdLayout::LOGICAL_BORDER_COLOR_END_BIT))
            != 0
            && self.cold.border_ref().is_some()
        {
            let bo = self.cold.make_mut_border();
            let left_c = bo.side_color(3);
            let right_c = bo.side_color(1);
            let left_kw = bo.side_color_keyword(3);
            let right_kw = bo.side_color_keyword(1);
            bo.side_color_meta &= !((0b11u8 << 2) | (0b11u8 << 6));
            bo.side_colors_raw[1] = IssColor::TRANSPARENT;
            bo.side_colors_raw[3] = IssColor::TRANSPARENT;
            if let Some(c) = left_c {
                bo.set_side_color(0b0010, c);
            } else if let Some(kw) = left_kw {
                bo.set_side_color_keyword(0b0010, kw);
            }
            if let Some(c) = right_c {
                bo.set_side_color(0b1000, c);
            } else if let Some(kw) = right_kw {
                bo.set_side_color_keyword(0b1000, kw);
            }
            flipped_any = true;
        }

        if (lbits & (ColdLayout::LOGICAL_RADIUS_SS_BIT | ColdLayout::LOGICAL_RADIUS_SE_BIT)) != 0 {
            self.hot.border_radius.swap(0, 1);
            flipped_any = true;
        }
        if (lbits & (ColdLayout::LOGICAL_RADIUS_ES_BIT | ColdLayout::LOGICAL_RADIUS_EE_BIT)) != 0 {
            self.hot.border_radius.swap(3, 2);
            flipped_any = true;
        }

        if (lbits
            & (ColdLayout::LOGICAL_SCROLL_M_START_BIT | ColdLayout::LOGICAL_SCROLL_M_END_BIT))
            != 0
            && self.cold.interactivity_ref().is_some()
        {
            self.cold.make_mut_interactivity().scroll_margin_q.swap(3, 1);
            flipped_any = true;
        }
        if (lbits
            & (ColdLayout::LOGICAL_SCROLL_P_START_BIT | ColdLayout::LOGICAL_SCROLL_P_END_BIT))
            != 0
            && self.cold.interactivity_ref().is_some()
        {
            self.cold.make_mut_interactivity().scroll_padding_q.swap(3, 1);
            flipped_any = true;
        }

        if let Some(c) = self.cold.as_ref() {
            let fl = c.float();
            let cl = c.clear();
            if matches!(fl, Some(Float::Start | Float::End)) {
                self.cold.make_mut().set_float(match fl {
                    Some(Float::Start) => Some(Float::Right),
                    Some(Float::End) => Some(Float::Left),
                    other => other,
                });
                flipped_any = true;
            }
            if matches!(cl, Some(Clear::Start | Clear::End)) {
                self.cold.make_mut().set_clear(match cl {
                    Some(Clear::Start) => Some(Clear::Right),
                    Some(Clear::End) => Some(Clear::Left),
                    other => other,
                });
                flipped_any = true;
            }
        }

        if flipped_any {
            self.cold.make_mut().set_rtl_flipped(true);
        }
        flipped_any
    }

    /// Flips all W3C CSS Logical Properties (`ps-*`/`pe-*`, `ms-*`/`me-*`, `start-*`/`end-*`,
    /// `border-s/e-*`, `rounded-s/e/ss/se/es/ee-*`, `scroll-ms/me/ps/pe-*`, `text-start`/`text-end`,
    /// `float-start`/`end`, `clear-start`/`end`, `flex-row`/`flex-row-reverse`) for right-to-left
    /// (`dir="rtl"`) layout.
    ///
    /// Idempotent: calling twice on an already-flipped style is a no-op.
    pub fn flip_logical_for_rtl(&mut self) {
        if self.flip_logical_for_rtl_raw() {
            self.recompute_features();
        }
    }
}

impl<'a> StyleRef<'a> {
    /// Returns `true` if logical flow-relative properties were already flipped for RTL.
    #[inline]
    pub fn rtl_flipped(&self) -> bool {
        self.cold().is_some_and(ColdLayout::rtl_flipped)
    }

    /// Returns `true` if this style contains any extended entries targeting `pseudo`.
    #[inline]
    pub fn has_pseudo_element(&self, pseudo: PseudoElement) -> bool {
        if !self.features().contains(FeatureFlags::HAS_PSEUDO_ELEMENT) {
            return false;
        }
        let static_ext = match self {
            Self::Static(c) => c.ext_variants,
            Self::Borrowed(s) => s.variants.static_ext_ref(),
            Self::Owned(s) => s.variants.static_ext_ref(),
        };
        if let Some(se) = static_ext {
            return (se.pseudo_mask & (1u16 << (pseudo as u8))) != 0;
        }
        self.extended_variants()
            .iter()
            .any(|e| e.chain.pseudo == Some(pseudo))
    }

    /// Returns `true` if this style carries any `before:` or `after:` pseudo-element rules.
    #[inline]
    pub fn has_before_or_after(&self) -> bool {
        if !self.features().contains(FeatureFlags::HAS_PSEUDO_ELEMENT) {
            return false;
        }
        let static_ext = match self {
            Self::Static(c) => c.ext_variants,
            Self::Borrowed(s) => s.variants.static_ext_ref(),
            Self::Owned(s) => s.variants.static_ext_ref(),
        };
        if let Some(se) = static_ext {
            const MASK: u16 =
                (1u16 << (PseudoElement::Before as u8)) | (1u16 << (PseudoElement::After as u8));
            return (se.pseudo_mask & MASK) != 0;
        }
        self.extended_variants().iter().any(|e| {
            matches!(
                e.chain.pseudo,
                Some(PseudoElement::Before | PseudoElement::After)
            )
        })
    }

    /// Resolves all matching style operations targeting `pseudo` against `ctx`.
    ///
    /// Returns `None` if no entries target `pseudo` or none match `ctx`.
    pub fn resolve_pseudo_style(
        &self,
        pseudo: PseudoElement,
        ctx: &SelectorEvalContext,
    ) -> Option<IssStyle> {
        if !self.features().contains(FeatureFlags::HAS_PSEUDO_ELEMENT) {
            return None;
        }
        let static_ext = match self {
            Self::Static(c) => c.ext_variants,
            Self::Borrowed(s) => s.variants.static_ext_ref(),
            Self::Owned(s) => s.variants.static_ext_ref(),
        };
        let ext = if let Some(se) = static_ext {
            if (se.pseudo_mask & (1u16 << (pseudo as u8))) == 0 {
                return None;
            }
            &se.extended[(se.first_pseudo as usize).min(se.extended.len())..]
        } else {
            self.extended_variants()
        };
        let states_key = ctx.self_states.to_variant_key();
        let mut out = IssStyle::EMPTY;
        let mut matched_any = false;

        if static_ext.is_some() {
            // Compile-time `.rodata` pseudo entries are already pre-sorted by `query_cascade_key`
            // (including `!important` last), so a single zero-allocation linear pass suffices.
            for entry in ext {
                if entry.chain.pseudo != Some(pseudo) {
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
                if entry.chain.len == 1 || ctx.matches_chain_ignoring_pseudo(&entry.chain) {
                    out.apply_op_raw(entry.op);
                    matched_any = true;
                }
            }
        } else {
            // Runtime-owned styles: sort matching entries by `query_cascade_key` on the stack
            // (0 heap allocations for <= 16 matches) so `dark:before:*`, `@sm:before:*`, and
            // `!important` cascade identically regardless of class authoring order.
            let mut stack_buf: [(QueryCascadeKey, usize); 16] = [((0, 0, 0, 0, 0), 0); 16];
            let mut stack_len: usize = 0;
            let mut overflow: Vec<(QueryCascadeKey, usize)> = Vec::new();
            let mut needs_sort = false;
            let mut prev_key: Option<QueryCascadeKey> = None;

            for (idx, entry) in ext.iter().enumerate() {
                if entry.chain.pseudo != Some(pseudo) {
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
                if entry.chain.len == 1 || ctx.matches_chain_ignoring_pseudo(&entry.chain) {
                    let k = query_cascade_key(entry.key, &entry.chain);
                    if let Some(pk) = prev_key {
                        if k < pk {
                            needs_sort = true;
                        }
                    }
                    prev_key = Some(k);
                    if overflow.is_empty() && stack_len < stack_buf.len() {
                        stack_buf[stack_len] = (k, idx);
                        stack_len += 1;
                    } else {
                        if overflow.is_empty() {
                            overflow.reserve(stack_len + 8);
                            overflow.extend_from_slice(&stack_buf[..stack_len]);
                        }
                        overflow.push((k, idx));
                    }
                }
            }
            if !overflow.is_empty() {
                if needs_sort {
                    overflow.sort_by_key(|(k, _)| *k);
                }
                for (_, idx) in overflow {
                    out.apply_op_raw(ext[idx].op);
                }
                matched_any = true;
            } else if stack_len > 0 {
                if needs_sort {
                    for i in 1..stack_len {
                        let cur = stack_buf[i];
                        let mut j = i;
                        while j > 0 && stack_buf[j - 1].0 > cur.0 {
                            stack_buf[j] = stack_buf[j - 1];
                            j -= 1;
                        }
                        stack_buf[j] = cur;
                    }
                }
                for &(_, idx) in &stack_buf[..stack_len] {
                    out.apply_op_raw(ext[idx].op);
                }
                matched_any = true;
            }
        }

        if !matched_any {
            return None;
        }
        if ctx.direction.is_rtl() {
            out.flip_logical_for_rtl_raw();
        }
        out.recompute_features();
        Some(out)
    }

    /// Resolves responsive breakpoints, `dark:` mode, media preferences (`motion-safe`/`reduce`,
    /// `contrast-more`/`less`, `forced-colors`, `portrait`/`landscape`, `print`, `noscript`),
    /// `rtl:`/`ltr:` variants, AND real RTL logical property flipping in one zero-copy-fast-path call.
    pub fn resolve_viewport(self, vp: &ViewportResolveCtx) -> StyleRef<'a> {
        let has_media_ext = self
            .extended_variants()
            .iter()
            .any(|e| e.chain.contains_media_pref() && !e.chain.contains_pseudo());
        let needs_rtl_flip = vp.direction.is_rtl()
            && (self.features().contains(FeatureFlags::HAS_LOGICAL_PROPS)
                || matches!(
                    self.flex_direction(),
                    Some(FlexDirection::Row | FlexDirection::RowReverse)
                )
                || matches!(self.text_align(), Some(TextAlign::Start | TextAlign::End)));
        let resolve_dark_eagerly = vp.theme_mode == IssThemeMode::System;

        // 0 ns zero-copy fast path when LTR + no media variants + no responsive/dark variants.
        if !has_media_ext && !needs_rtl_flip {
            return if resolve_dark_eagerly {
                self.resolve(vp.width, vp.is_dark)
            } else {
                self.resolve_for_width(vp.width)
            };
        }

        let base_ref = if resolve_dark_eagerly {
            self.resolve(vp.width, vp.is_dark)
        } else {
            self.resolve_for_width(vp.width)
        };
        let mut owned = base_ref.into_owned();
        let ext = owned.variants.extended_slice().to_vec();

        if has_media_ext {
            let mut ctx = SelectorEvalContext::new();
            ctx.viewport_width = Some(vp.width);
            ctx.viewport_height = (vp.height > 0.0).then_some(vp.height);
            ctx.is_dark = resolve_dark_eagerly.then_some(vp.is_dark);
            ctx.direction = vp.direction;
            ctx.reduced_motion = vp.reduced_motion;
            ctx.contrast = vp.contrast;
            ctx.forced_colors = vp.forced_colors;
            ctx.is_print = vp.is_print;
            ctx.is_noscript = vp.is_noscript;

            let mut remaining: Vec<ExtendedVariantEntry> = Vec::new();
            // Pass 1: apply non-important pure-media entries.
            for entry in &ext {
                if !entry.chain.is_pure_media_chain()
                    || entry.key.has_states()
                    || (!resolve_dark_eagerly && entry.key.has_dark())
                {
                    remaining.push(*entry);
                    continue;
                }
                if entry.key.has_important() {
                    continue;
                }
                if ctx.matches_chain(&entry.chain) {
                    owned.apply_op_raw(entry.op);
                }
            }
            // Pass 2: apply `!important` pure-media entries.
            for entry in &ext {
                if !entry.chain.is_pure_media_chain()
                    || entry.key.has_states()
                    || (!resolve_dark_eagerly && entry.key.has_dark())
                    || !entry.key.has_important()
                {
                    continue;
                }
                if ctx.matches_chain(&entry.chain) {
                    owned.apply_op_raw(entry.op);
                }
            }
            owned.variants.replace_extended(remaining);
        }

        if vp.direction.is_rtl() {
            owned.flip_logical_for_rtl_raw();
        }
        owned.recompute_features();
        StyleRef::Owned(owned)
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

    /// Resolves breakpoints, `dark:`, media preferences, `rtl:`/`ltr:`, and logical RTL flipping.
    #[inline]
    pub fn resolve_viewport(&self, vp: &ViewportResolveCtx) -> IssStyle {
        self.as_style_ref().resolve_viewport(vp).into_owned()
    }
}
