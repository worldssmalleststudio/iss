//! Lossless style composition (`IssStyle::mix` / `IssStyle::merge` / `IssStyle::merge_css_cascade`)
//! backed by the unified [`DeclStorage`] stream and [`evaluate_base_from_decls`](super::resolve::evaluate_base_from_decls).

use super::*;

/// Overlays ALL materialized snapshot fields (`HotStyle`, `StyleFlags`, all 9 cold slabs,
/// `ColdTypography`, and `ColdTextStrings`) from `src` onto `dst` without dropping any slab
/// or leaving stale coupled fields behind.
fn overlay_snapshot_fields(dst: &mut IssStyle, src: &StyleRef<'_>) {
    let sh = src.hot();
    let sf = sh.flags;
    let src_auto = sf.margin_auto_mask();
    let mut dst_auto = dst.hot.flags.margin_auto_mask();
    for i in 0..4 {
        if sh.pad[i].is_some() { dst.hot.pad[i] = sh.pad[i]; }
        let bit = 1u8 << i;
        if (src_auto & bit) != 0 {
            dst.hot.margin[i] = OptF32::NONE;
            dst_auto |= bit;
        } else if sh.margin[i].is_some() {
            dst.hot.margin[i] = sh.margin[i];
            dst_auto &= !bit;
        }
        if sh.border_width[i].is_some() { dst.hot.border_width[i] = sh.border_width[i]; }
        if sh.border_radius[i].is_some() { dst.hot.border_radius[i] = sh.border_radius[i]; }
    }
    dst.hot.flags.set_margin_auto_mask(dst_auto);
    for i in 0..2 {
        if sh.gap[i].is_some() { dst.hot.gap[i] = sh.gap[i]; }
    }
    if sh.width.is_some() { dst.hot.width = sh.width; }
    if sh.height.is_some() { dst.hot.height = sh.height; }
    if let Some(c) = sh.bg_opt() {
        dst.hot.bg = c;
        dst.hot.flags.set_has_bg(true);
        if dst.cold.bg_ref().is_some_and(|b| b.color_keyword.is_some()) {
            dst.cold.make_mut_bg().color_keyword = None;
        }
    } else if src.cold_bg().is_some_and(|b| b.color_keyword.is_some()) {
        dst.hot.flags.set_has_bg(false);
    }
    if let Some(c) = sh.border_color_opt() {
        dst.hot.border_color = c;
        dst.hot.flags.set_has_border_color(true);
        if dst
            .cold
            .border_ref()
            .is_some_and(|b| b.border_color_keyword.is_some() || b.has_per_side_colors())
        {
            let b = dst.cold.make_mut_border();
            b.border_color_keyword = None;
            b.clear_side_colors();
        }
    } else if src.cold_border().is_some_and(|b| b.border_color_keyword.is_some()) {
        dst.hot.flags.set_has_border_color(false);
        if dst.cold.border_ref().is_some_and(|b| b.has_per_side_colors()) {
            dst.cold.make_mut_border().clear_side_colors();
        }
    }
    if let Some(c) = sh.text_color_opt() {
        dst.hot.text_color = c;
        dst.hot.flags.set_has_text_color(true);
        if dst.typo.as_ref().is_some_and(|t| t.text_color_keyword.is_some()) {
            dst.typo.make_mut().text_color_keyword = None;
        }
    } else if src.typo().is_some_and(|t| t.text_color_keyword.is_some()) {
        dst.hot.flags.set_has_text_color(false);
    }
    if sh.font_size.is_some() { dst.hot.font_size = sh.font_size; }
    if sh.line_height.is_some() {
        dst.hot.line_height = sh.line_height;
        dst.hot.flags.set_line_height_is_relative(sf.line_height_is_relative());
        dst.hot.flags.set_paired_line_height_idx(sf.paired_line_height_idx());
    } else if sf.paired_line_height_idx() != 0 {
        dst.hot.line_height = OptF32::NONE;
        dst.hot.flags.set_line_height_is_relative(false);
        dst.hot.flags.set_paired_line_height_idx(sf.paired_line_height_idx());
    }
    if sh.opacity.is_some() { dst.hot.opacity = sh.opacity; }

    // Overlay all hot StyleFlags enums/booleans (clearing coupled fields when overwritten)
    if let Some(v) = sf.display() {
        dst.hot.flags.set_display(Some(v));
        dst.hot.flags.set_display_flex(matches!(v, Display::Flex | Display::InlineFlex));
        dst.hot.flags.set_display_grid(matches!(v, Display::Grid | Display::InlineGrid));
    } else {
        if sf.display_flex() {
            dst.hot.flags.set_display_flex(true);
            dst.hot.flags.set_display_grid(false);
        }
        if sf.display_grid() {
            dst.hot.flags.set_display_grid(true);
            dst.hot.flags.set_display_flex(false);
        }
    }
    if let Some(v) = sf.flex_direction() { dst.hot.flags.set_flex_direction(Some(v)); }
    if let Some(v) = sf.flex_wrap() { dst.hot.flags.set_flex_wrap(Some(v)); }
    if let Some(v) = sf.justify_content() { dst.hot.flags.set_justify_content(Some(v)); }
    if let Some(v) = sf.align_items() { dst.hot.flags.set_align_items(Some(v)); }
    if let Some(v) = sf.align_self() { dst.hot.flags.set_align_self(Some(v)); }
    if let Some(v) = sf.align_content() { dst.hot.flags.set_align_content(Some(v)); }
    if let Some(v) = sf.justify_items() { dst.hot.flags.set_justify_items(Some(v)); }
    if let Some(v) = sf.justify_self() { dst.hot.flags.set_justify_self(Some(v)); }
    if let Some(v) = sf.overflow_x() { dst.hot.flags.set_overflow_x(Some(v)); }
    if let Some(v) = sf.overflow_y() { dst.hot.flags.set_overflow_y(Some(v)); }
    if let Some(v) = sf.position() { dst.hot.flags.set_position(Some(v)); }
    let fw_code = sf.font_weight_code();
    if fw_code != 0 {
        dst.hot.flags.set_font_weight_code(fw_code);
        if fw_code != 10 && dst.typo.as_ref().is_some_and(|t| t.font_weight_custom.is_some()) {
            dst.typo.make_mut().font_weight_custom = None;
        }
    }
    if let Some(v) = sf.font_family() {
        dst.hot.flags.set_font_family(Some(v));
        dst.clear_text_str_slot(TextStrSlot::FontFamilyCustom);
    }
    if let Some(v) = sf.font_style() { dst.hot.flags.set_font_style(Some(v)); }
    if let Some(v) = sf.text_align() { dst.hot.flags.set_text_align(Some(v)); }
    if let Some(v) = sf.white_space() { dst.hot.flags.set_white_space(Some(v)); }
    if let Some(v) = sf.shadow() { dst.hot.flags.set_shadow(Some(v)); }
    if let Some(v) = sf.content_value() {
        dst.hot.flags.set_content_value(Some(v));
        if v != ContentValue::Text {
            dst.clear_text_str_slot(TextStrSlot::Content);
        }
    }
    if sf.truncate() { dst.hot.flags.set_truncate(true); }

    // Overlay all 9 cold slabs when present on `src`
    if let Some(c) = src.cold() {
        if c.ring_color().is_some()
            && dst.cold.effects_ref().is_some_and(|e| e.ring_color_keyword().is_some())
        {
            dst.cold.make_mut_effects().set_ring_color_keyword(None);
        }
        if c.divide_color().is_some()
            && dst.cold.border_ref().is_some_and(|b| b.divide_color_keyword.is_some())
        {
            dst.cold.make_mut_border().divide_color_keyword = None;
        }
        let d = dst.cold.make_mut();
        if *d == ColdLayout::EMPTY {
            *d = *c;
        } else {
            if c.min_width.is_some() { d.min_width = c.min_width; }
            if c.max_width.is_some() { d.max_width = c.max_width; }
            if c.min_height.is_some() { d.min_height = c.min_height; }
            if c.max_height.is_some() { d.max_height = c.max_height; }
            if c.pos_top.is_some() { d.pos_top = c.pos_top; }
            if c.pos_right.is_some() { d.pos_right = c.pos_right; }
            if c.pos_bottom.is_some() { d.pos_bottom = c.pos_bottom; }
            if c.pos_left.is_some() { d.pos_left = c.pos_left; }
            if c.space_x.is_some() { d.space_x = c.space_x; }
            if c.space_y.is_some() { d.space_y = c.space_y; }
            if c.flex_basis.is_some() { d.flex_basis = c.flex_basis; }
            if c.flex_grow.is_some() { d.flex_grow = c.flex_grow; }
            if c.flex_shrink.is_some() { d.flex_shrink = c.flex_shrink; }
            if c.ring_width.is_some() { d.ring_width = c.ring_width; }
            if c.divide_x.is_some() { d.divide_x = c.divide_x; }
            if c.divide_y.is_some() { d.divide_y = c.divide_y; }
            if c.aspect_ratio.is_some() { d.aspect_ratio = c.aspect_ratio; }
            if c.columns.is_some() { d.columns = c.columns; }
            if c.z_index.is_some() { d.z_index = c.z_index; }
            if let Some(v) = c.ring_color() { d.set_ring_color(Some(v)); }
            if let Some(v) = c.divide_color() { d.set_divide_color(Some(v)); }
            if let Some(v) = c.order() { d.set_order(Some(v)); }
            if let Some(v) = c.box_sizing() { d.set_box_sizing(Some(v)); }
            if let Some(v) = c.visibility() { d.set_visibility(Some(v)); }
            if let Some(v) = c.float() { d.set_float(Some(v)); }
            if let Some(v) = c.clear() { d.set_clear(Some(v)); }
            if let Some(v) = c.isolation() { d.set_isolation(Some(v)); }
            if let Some(v) = c.object_fit() { d.set_object_fit(Some(v)); }
            if let Some(v) = c.object_position() { d.set_object_position(Some(v)); }
            if let Some(v) = c.overscroll_x() { d.set_overscroll_x(Some(v)); }
            if let Some(v) = c.overscroll_y() { d.set_overscroll_y(Some(v)); }
            if let Some(v) = c.break_before() { d.set_break_before(Some(v)); }
            if let Some(v) = c.break_after() { d.set_break_after(Some(v)); }
            if let Some(v) = c.break_inside() { d.set_break_inside(Some(v)); }
            if let Some(v) = c.box_decoration_break() { d.set_box_decoration_break(Some(v)); }
            if c.space_x_reverse() { d.set_space_x_reverse(true); }
            if c.space_y_reverse() { d.set_space_y_reverse(true); }
            if c.container_type_override() != ContainerType::None {
                d.set_container_type_override(c.container_type_override());
            }
        }
    }
    if let Some(g) = src.cold_grid() {
        dst.cold.make_mut_grid().overlay_from(g);
    }
    if let Some(b) = src.cold_bg() {
        if b.image_kind.is_some_and(|k| k != BgImageKind::Arbitrary) {
            dst.clear_text_str_slot(TextStrSlot::BgImageCustom);
        }
        dst.cold.make_mut_bg().overlay_from(b);
    }
    if let Some(bo) = src.cold_border() {
        if bo.divide_color_keyword.is_some() && src.cold().and_then(|c| c.divide_color()).is_none()
            && dst.cold.as_ref().is_some_and(|c| c.divide_color().is_some())
        {
            dst.cold.make_mut().set_divide_color(None);
        }
        dst.cold.make_mut_border().overlay_from(bo);
    }
    if let Some(ef) = src.cold_effects() {
        if ef.ring_color_keyword().is_some() && src.cold().and_then(|c| c.ring_color()).is_none()
            && dst.cold.as_ref().is_some_and(|c| c.ring_color().is_some())
        {
            dst.cold.make_mut().set_ring_color(None);
        }
        if ef.mask_flags != 0 && (ef.mask_flags & ColdEffects::MASK_ARBITRARY) == 0 {
            dst.clear_text_str_slot(TextStrSlot::MaskImageCustom);
        }
        dst.cold.make_mut_effects().overlay_from(ef);
    }
    if let Some(fi) = src.cold_filters() {
        if fi.filter_flags != 0 && (fi.filter_flags & ColdFilters::HAS_ARBITRARY_FILTER) == 0 {
            dst.clear_text_str_slot(TextStrSlot::FilterCustom);
        }
        if fi.backdrop_flags != 0 && (fi.backdrop_flags & ColdFilters::HAS_ARBITRARY_BACKDROP) == 0 {
            dst.clear_text_str_slot(TextStrSlot::BackdropFilterCustom);
        }
        dst.cold.make_mut_filters().overlay_from(fi);
    }
    if let Some(tr) = src.cold_transforms() {
        let sets_non_arb_transform = (tr.flags
            & (ColdTransforms::TRANSFORM_NONE
                | ColdTransforms::HAS_ROTATE_X
                | ColdTransforms::HAS_ROTATE_Y
                | ColdTransforms::HAS_ROTATE_Z
                | ColdTransforms::HAS_SKEW_X
                | ColdTransforms::HAS_SKEW_Y
                | ColdTransforms::TRANSFORM_GPU))
            != 0
            || (tr.flags2 & ColdTransforms::TRANSFORM_CPU) != 0;
        if sets_non_arb_transform && (tr.flags2 & ColdTransforms::HAS_ARBITRARY_TRANSFORM) == 0 {
            dst.clear_text_str_slot(TextStrSlot::TransformCustom);
            if let Some(dtr) = dst.cold.transforms_ref() {
                if (dtr.flags2 & ColdTransforms::HAS_ARBITRARY_TRANSFORM) != 0 {
                    dst.cold.make_mut_transforms().flags2 &= !ColdTransforms::HAS_ARBITRARY_TRANSFORM;
                }
            }
        }
        dst.cold.make_mut_transforms().overlay_from(tr);
    }
    if let Some(mo) = src.cold_motion() {
        if mo.transition_property().is_some_and(|v| v != TransitionProperty::Custom) {
            dst.clear_text_str_slot(TextStrSlot::TransitionPropertyCustom);
        }
        if (mo.duration_ms().is_some() || mo.duration_initial()) && !mo.duration_is_custom() {
            dst.clear_text_str_slot(TextStrSlot::DurationCustom);
        }
        if mo.timing().is_some_and(|v| v != TransitionTiming::Custom) {
            dst.clear_text_str_slot(TextStrSlot::EaseCustom);
        }
        if mo.delay_ms().is_some() && !mo.delay_is_custom() {
            dst.clear_text_str_slot(TextStrSlot::DelayCustom);
        }
        if mo.animation().is_some_and(|v| v != AnimationPreset::Custom) {
            dst.clear_text_str_slot(TextStrSlot::AnimationCustom);
        }
        dst.cold.make_mut_motion().overlay_from(mo);
    }
    if let Some(ia) = src.cold_interactivity() {
        if ia.accent_color().is_some_and(|v| v != AccentColor::Custom) {
            dst.clear_text_str_slot(TextStrSlot::AccentColorCustom);
        }
        if ia.caret_color().is_some_and(|v| v != CaretColor::Custom) {
            dst.clear_text_str_slot(TextStrSlot::CaretColorCustom);
        }
        if ia.cursor().is_some_and(|v| v != Cursor::Custom) {
            dst.clear_text_str_slot(TextStrSlot::CursorCustom);
        }
        if ia.scrollbar_thumb().is_some_and(|v| v != ScrollbarColorPart::Custom) {
            dst.clear_text_str_slot(TextStrSlot::ScrollbarColorCustom);
        }
        if ia.will_change().is_some_and(|v| v != WillChange::Custom) {
            dst.clear_text_str_slot(TextStrSlot::WillChangeCustom);
        }
        dst.cold.make_mut_interactivity().overlay_from(ia);
    }
    if let Some(tp) = src.typo() {
        if tp.list_style_type.is_some_and(|v| v != ListStyleType::Custom) {
            dst.clear_text_str_slot(TextStrSlot::ListStyleTypeCustom);
        }
        if tp.list_style_image.is_some_and(|v| v != ListStyleImage::Custom) {
            dst.clear_text_str_slot(TextStrSlot::ListStyleImage);
        }
        dst.typo.make_mut().overlay_from(tp);
    }
    if let Some(ts) = src.text_strings() {
        let (_, dts) = dst.typo.make_mut_with_strings();
        for slot in TextStrSlot::ALL {
            if let Some(v) = ts.get(slot) {
                if slot == TextStrSlot::FontFamilyCustom {
                    dst.hot.flags.set_font_family(None);
                }
                dts.set(slot, v);
            }
        }
    }
}

#[inline]
fn hot_has_props(h: &HotStyle) -> bool {
    HotStyle {
        features: FeatureFlags::NONE,
        ..*h
    } != HotStyle::EMPTY
}

#[inline]
fn borrow_style_ref<'b>(sr: &'b StyleRef<'_>) -> StyleRef<'b> {
    match sr {
        StyleRef::Static(c) => StyleRef::Static(c),
        StyleRef::Borrowed(s) => StyleRef::Borrowed(s),
        StyleRef::Owned(s) => StyleRef::Borrowed(s),
    }
}

#[inline]
fn style_ref_max_layer(sr: &StyleRef<'_>) -> u16 {
    match sr {
        StyleRef::Static(_) => 0,
        StyleRef::Borrowed(s) => s.decls.max_layer(),
        StyleRef::Owned(s) => s.decls.max_layer(),
    }
}

#[inline]
fn style_ref_next_source_order(sr: &StyleRef<'_>) -> u16 {
    match sr {
        StyleRef::Borrowed(s) => match &s.decls {
            DeclStorage::Owned(set) => set.next_source_order,
            _ => sr
                .decls()
                .iter()
                .map(|d| d.cascade.source_order.saturating_add(1))
                .max()
                .unwrap_or(0),
        },
        StyleRef::Owned(s) => match &s.decls {
            DeclStorage::Owned(set) => set.next_source_order,
            _ => sr
                .decls()
                .iter()
                .map(|d| d.cascade.source_order.saturating_add(1))
                .max()
                .unwrap_or(0),
        },
        StyleRef::Static(_) => sr
            .decls()
            .iter()
            .map(|d| d.cascade.source_order.saturating_add(1))
            .max()
            .unwrap_or(0),
    }
}

impl IssStyle {
    /// Overlays another style (`TwStyle`, `&IssStyle`, `IssStyle`, or `StyleRef`) on top of `self`.
    #[inline]
    pub fn mix<'a>(mut self, other: impl Into<StyleRef<'a>>) -> Self {
        self.mix_in_place(other);
        self
    }

    /// Overlays an optional style (`TwStyle`, `&TwStyle`, `IssStyle`, `&IssStyle`, `StyleRef`,
    /// `Option<...>`) on top of `self` with zero runtime class string parsing.
    #[inline]
    pub fn mix_opt<'a>(mut self, other: impl IntoOptionalStyle<'a>) -> Self {
        if let Some(sr) = other.into_optional_style() {
            self.mix_in_place(sr);
        }
        self
    }

    /// Overlays another style on top of `self` in place via lossless [`Decl`] stream merging.
    ///
    /// Incoming declarations receive `merge_layer = self.max_layer + 1` (strictly associative:
    /// `(a.merge(b)).merge(c) == a.merge(b.merge(c))`), preserving `tailwind-merge` caller-override
    /// semantics while keeping `!important`, variant bands, specificity, logical properties, and
    /// theme variables completely intact.
    pub fn mix_in_place<'a>(&mut self, other: impl Into<StyleRef<'a>>) {
        self.merge_in_place_inner(other.into(), true);
    }

    /// Merges `other` into `self` using pure CSS cascade order (`merge_layer = 0`), so
    /// `tw!("px-4").merge_css_cascade(tw!("p-6"))` behaves identically to `tw!("px-4 p-6")`.
    #[inline]
    pub fn merge_css_cascade<'a>(mut self, other: impl Into<StyleRef<'a>>) -> Self {
        self.merge_in_place_inner(other.into(), false);
        self
    }

    fn merge_in_place_inner(&mut self, other: StyleRef<'_>, bump_layer: bool) {
        let self_has_snapshot = hot_has_props(&self.hot)
            || !matches!(self.cold, ColdStorage::None)
            || !matches!(self.typo, ColdTypoStorage::None);
        let self_is_snapshot_only = self.decls.has_unbacked_snapshot()
            || (self.decls.non_pseudo_decls().is_empty() && self_has_snapshot);

        let other_has_snapshot =
            hot_has_props(other.hot()) || other.has_any_cold() || other.has_any_typo();
        let other_decls_empty = other.decls().is_empty() && other.selector_markers().is_empty();
        let other_is_snapshot_only = other.has_unbacked_snapshot()
            || (other.non_pseudo_decls().is_empty() && other_has_snapshot);

        let keep_rtl = self.decls.resolved_rtl() || other.rtl_flipped();
        let eff_dir = if keep_rtl {
            IssDirection::Rtl
        } else {
            IssDirection::Ltr
        };

        if other_decls_empty && !other_is_snapshot_only {
            if keep_rtl && !self.decls.resolved_rtl() {
                self.decls.set_resolved_rtl(true);
                if !self_is_snapshot_only {
                    super::resolve::evaluate_base_from_decls(self, IssDirection::Rtl);
                }
                self.recompute_features();
            }
            return;
        }
        if self.decls.is_empty() && !self_has_snapshot {
            *self = other.into_owned();
            if keep_rtl {
                self.decls.set_resolved_rtl(true);
            }
            return;
        }

        // Borrow `other`'s declaration storage directly without deep-cloning `OwnedDeclSet`.
        let static_storage = match &other {
            StyleRef::Static(c) if !(c.decls.is_empty() && c.ext.is_none()) => {
                DeclStorage::Static(c)
            }
            _ => DeclStorage::None,
        };
        let other_decls: &DeclStorage = match &other {
            StyleRef::Static(_) => &static_storage,
            StyleRef::Borrowed(s) => &s.decls,
            StyleRef::Owned(s) => &s.decls,
        };

        let self_was_rtl = self.decls.resolved_rtl();
        if self_is_snapshot_only || other_is_snapshot_only {
            if keep_rtl && !self_was_rtl && !self_is_snapshot_only {
                super::resolve::evaluate_base_from_decls(self, IssDirection::Rtl);
            }
            // Preserve any base `!important` declarations already on `self` so a non-important
            // snapshot overlay or incoming non-important base decl cannot clobber `p-4!` / `bg-red-500!`.
            let self_imp_ops: Vec<StyleOp> = self
                .decls
                .non_pseudo_decls()
                .iter()
                .filter(|d| d.is_base() && d.is_important() && !d.is_theme_var())
                .map(|d| d.op)
                .collect();

            self.decls.merge_from(other_decls, bump_layer);
            self.decls.set_has_unbacked_snapshot(true);

            if other_is_snapshot_only {
                overlay_snapshot_fields(self, &other);
                for op in self_imp_ops {
                    self.apply_op_dir(op, eff_dir);
                }
            } else {
                for d in other_decls.non_pseudo_decls() {
                    if d.is_base() && !d.is_important() && !d.is_theme_var() {
                        if !bump_layer {
                            apply_op_css_cascade_onto_snapshot(
                                self,
                                d.op,
                                d.cascade.prop_order,
                                eff_dir,
                            );
                        } else {
                            self.apply_op_dir(d.op, eff_dir);
                        }
                    }
                }
                for op in self_imp_ops {
                    self.apply_op_dir(op, eff_dir);
                }
                for d in other_decls.non_pseudo_decls() {
                    if d.is_base() && d.is_important() && !d.is_theme_var() {
                        if !bump_layer {
                            apply_op_css_cascade_onto_snapshot(
                                self,
                                d.op,
                                d.cascade.prop_order,
                                eff_dir,
                            );
                        } else {
                            self.apply_op_dir(d.op, eff_dir);
                        }
                    }
                }
            }
        } else {
            self.decls.merge_from(other_decls, bump_layer);
            super::resolve::evaluate_base_from_decls(self, eff_dir);
        }

        if keep_rtl {
            self.decls.set_resolved_rtl(true);
        }
        self.recompute_features();
    }

    /// Batch-merges a slice of styles in left-to-right caller-override order (`tailwind-merge`
    /// semantics identical to folding [`Self::mix_in_place`]), appending all declarations first
    /// and running canonical sort, O(D) compaction, base evaluation, and feature recomputation
    /// **once** instead of `styles.len()` times.
    pub fn merge_all(styles: &[StyleRef<'_>]) -> Self {
        if styles.is_empty() {
            return Self::EMPTY;
        }
        let mut keep_rtl = false;
        let mut any_snapshot_only = false;
        let mut non_empty_count: usize = 0;
        let mut first_non_empty: usize = 0;
        let mut total_decls: usize = 0;

        for (i, sr) in styles.iter().enumerate() {
            if sr.rtl_flipped() {
                keep_rtl = true;
            }
            let has_snapshot = hot_has_props(sr.hot()) || sr.has_any_cold() || sr.has_any_typo();
            let decls_empty = sr.decls().is_empty() && sr.selector_markers().is_empty();
            let is_snapshot_only = sr.has_unbacked_snapshot()
                || (sr.non_pseudo_decls().is_empty() && has_snapshot);
            if is_snapshot_only {
                any_snapshot_only = true;
                break;
            }
            if !decls_empty {
                if non_empty_count == 0 {
                    first_non_empty = i;
                }
                non_empty_count += 1;
                total_decls += sr.decls().len();
            }
        }

        if any_snapshot_only {
            let mut out = Self::EMPTY;
            for sr in styles {
                out.merge_in_place_inner(borrow_style_ref(sr), true);
            }
            return out;
        }

        if non_empty_count == 0 {
            let mut out = Self::EMPTY;
            if keep_rtl {
                out.decls.set_resolved_rtl(true);
            }
            return out;
        }

        if non_empty_count == 1 {
            let mut out = styles[first_non_empty].clone().into_owned();
            if keep_rtl && !out.decls.resolved_rtl() {
                out.decls.set_resolved_rtl(true);
                super::resolve::evaluate_base_from_decls(&mut out, IssDirection::Rtl);
                out.recompute_features();
            }
            return out;
        }

        let first = &styles[first_non_empty];
        let mut set = OwnedDeclSet {
            decls: Vec::with_capacity(total_decls),
            chains: first.chains().to_vec(),
            theme_vars: first.theme_vars().to_vec(),
            markers: *first.selector_markers(),
            max_layer: style_ref_max_layer(first),
            next_source_order: style_ref_next_source_order(first),
            first_pseudo: 0,
            variant_key_union: 0,
            decl_flags: 0,
            resolved_rtl: keep_rtl,
            has_unbacked_snapshot: false,
        };
        set.decls.extend_from_slice(first.decls());

        for sr in &styles[(first_non_empty + 1)..] {
            let decls = sr.decls();
            let markers = sr.selector_markers();
            if decls.is_empty() && markers.is_empty() {
                continue;
            }
            set.append_from_raw(
                decls,
                sr.chains(),
                sr.theme_vars(),
                markers,
                style_ref_max_layer(sr),
                true,
            );
        }

        set.sort_canonical();
        set.compact_exact_single_slots();

        let eff_dir = if keep_rtl {
            IssDirection::Rtl
        } else {
            IssDirection::Ltr
        };
        let mut out = Self::EMPTY;
        out.decls = DeclStorage::Owned(Box::new(set));
        super::resolve::evaluate_base_from_decls(&mut out, eff_dir);
        out.recompute_features();
        out
    }

    /// Alias for [`Self::mix`].
    #[inline]
    pub fn merge<'a>(self, other: impl Into<StyleRef<'a>>) -> Self {
        self.mix(other)
    }
}

/// Applies an incoming base op onto an unbacked snapshot style under CSS cascade (`bump_layer == false`),
/// ensuring lower-precedence shorthands (e.g. `p-6`, `px-4`, `size-4`, `gap-4`, `overflow-hidden`)
/// fill unset sides/axes without clobbering more specific longhands already materialized on `dst`.
fn apply_op_css_cascade_onto_snapshot(
    dst: &mut IssStyle,
    op: StyleOp,
    prop_order: PropertyOrder,
    eff_dir: IssDirection,
) {
    #[inline]
    fn narrow_mask(req_mask: u8, existing_set_mask: u8) -> u8 {
        let overlap = existing_set_mask & req_mask;
        // If only a strict subset of `req_mask` is set on `dst`, those sides came from a more
        // specific axis/side longhand (e.g. `px-4` or `pl-2`), so the shorthand only fills the rest.
        if overlap != 0 && overlap != req_mask {
            req_mask & !overlap
        } else {
            req_mask
        }
    }

    #[inline]
    fn opt_f32_mask(arr: [OptF32; 4]) -> u8 {
        let mut m = 0u8;
        if arr[0].is_some() { m |= 1; }
        if arr[1].is_some() { m |= 2; }
        if arr[2].is_some() { m |= 4; }
        if arr[3].is_some() { m |= 8; }
        m
    }

    match op {
        StyleOp::Pad { mask, px } => {
            let eff = narrow_mask(mask, opt_f32_mask(dst.hot.pad));
            if eff != 0 {
                dst.apply_op_dir(StyleOp::Pad { mask: eff, px }, eff_dir);
            }
        }
        StyleOp::PadLogical { mask, px } => {
            let phys = logical_side_mask_to_phys(mask, eff_dir);
            let eff = narrow_mask(phys, opt_f32_mask(dst.hot.pad));
            if eff != 0 {
                dst.apply_op_dir(StyleOp::Pad { mask: eff, px }, eff_dir);
            }
        }
        StyleOp::Margin { mask, px } => {
            let existing = opt_f32_mask(dst.hot.margin) | dst.hot.flags.margin_auto_mask();
            let eff = narrow_mask(mask, existing);
            if eff != 0 {
                dst.apply_op_dir(StyleOp::Margin { mask: eff, px }, eff_dir);
            }
        }
        StyleOp::MarginAuto(mask) => {
            let existing = opt_f32_mask(dst.hot.margin) | dst.hot.flags.margin_auto_mask();
            let eff = narrow_mask(mask, existing);
            if eff != 0 {
                dst.apply_op_dir(StyleOp::MarginAuto(eff), eff_dir);
            }
        }
        StyleOp::MarginLogical { mask, px } => {
            let phys = logical_side_mask_to_phys(mask, eff_dir);
            let existing = opt_f32_mask(dst.hot.margin) | dst.hot.flags.margin_auto_mask();
            let eff = narrow_mask(phys, existing);
            if eff != 0 {
                dst.apply_op_dir(StyleOp::Margin { mask: eff, px }, eff_dir);
            }
        }
        StyleOp::MarginAutoLogical(mask) => {
            let phys = logical_side_mask_to_phys(mask, eff_dir);
            let existing = opt_f32_mask(dst.hot.margin) | dst.hot.flags.margin_auto_mask();
            let eff = narrow_mask(phys, existing);
            if eff != 0 {
                dst.apply_op_dir(StyleOp::MarginAuto(eff), eff_dir);
            }
        }
        StyleOp::BorderWidth { mask, px } => {
            let eff = narrow_mask(mask, opt_f32_mask(dst.hot.border_width));
            if eff != 0 {
                dst.apply_op_dir(StyleOp::BorderWidth { mask: eff, px }, eff_dir);
            }
        }
        StyleOp::BorderWidthLogical { mask, px } => {
            let phys = logical_side_mask_to_phys(mask, eff_dir);
            let eff = narrow_mask(phys, opt_f32_mask(dst.hot.border_width));
            if eff != 0 {
                dst.apply_op_dir(StyleOp::BorderWidth { mask: eff, px }, eff_dir);
            }
        }
        StyleOp::BorderRadius { mask, px } => {
            let eff = narrow_mask(mask, opt_f32_mask(dst.hot.border_radius));
            if eff != 0 {
                dst.apply_op_dir(StyleOp::BorderRadius { mask: eff, px }, eff_dir);
            }
        }
        StyleOp::Gap { mask, px } => {
            let mut existing = 0u8;
            if dst.hot.gap[0].is_some() { existing |= 1; }
            if dst.hot.gap[1].is_some() { existing |= 2; }
            let eff = narrow_mask(mask, existing);
            if eff != 0 {
                dst.apply_op_dir(StyleOp::Gap { mask: eff, px }, eff_dir);
            }
        }
        StyleOp::OverflowX(_) if prop_order == PropertyOrder::OVERFLOW_ALL => {
            if dst.hot.flags.overflow_x().is_none() || dst.hot.flags.overflow_y().is_some() {
                dst.apply_op_dir(op, eff_dir);
            }
        }
        StyleOp::OverflowY(_) if prop_order == PropertyOrder::OVERFLOW_ALL => {
            if dst.hot.flags.overflow_y().is_none() || dst.hot.flags.overflow_x().is_some() {
                dst.apply_op_dir(op, eff_dir);
            }
        }
        StyleOp::Width(_) if prop_order == PropertyOrder::SIZE_SHORTHAND => {
            if dst.hot.width.is_none() || dst.hot.height.is_some() {
                dst.apply_op_dir(op, eff_dir);
            }
        }
        StyleOp::Height(_) if prop_order == PropertyOrder::SIZE_SHORTHAND => {
            if dst.hot.height.is_none() || dst.hot.width.is_some() {
                dst.apply_op_dir(op, eff_dir);
            }
        }
        _ => dst.apply_op_dir(op, eff_dir),
    }
}

#[inline]
fn logical_side_mask_to_phys(mask: u8, dir: IssDirection) -> u8 {
    let mut phys = 0u8;
    // bit 0 = inline-start, bit 1 = inline-end
    if (mask & 0b01) != 0 {
        phys |= if dir.is_rtl() { 0b0010 } else { 0b1000 };
    }
    if (mask & 0b10) != 0 {
        phys |= if dir.is_rtl() { 0b1000 } else { 0b0010 };
    }
    phys
}
