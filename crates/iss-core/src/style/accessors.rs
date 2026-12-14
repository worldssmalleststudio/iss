//! Read-only property accessors and state resolution helpers on [`StyleRef`] and [`IssStyle`].

use crate::color::IssColor;
use super::*;

impl<'a> StyleRef<'a> {
    // --- Shared read-only accessors ---

    #[inline]
    pub fn pad_top(&self) -> Option<f32> { self.hot().pad[0].get() }
    #[inline]
    pub fn pad_right(&self) -> Option<f32> { self.hot().pad[1].get() }
    #[inline]
    pub fn pad_bottom(&self) -> Option<f32> { self.hot().pad[2].get() }
    #[inline]
    pub fn pad_left(&self) -> Option<f32> { self.hot().pad[3].get() }
    #[inline]
    pub fn margin_top(&self) -> Option<f32> { self.hot().margin[0].get() }
    #[inline]
    pub fn margin_right(&self) -> Option<f32> { self.hot().margin[1].get() }
    #[inline]
    pub fn margin_bottom(&self) -> Option<f32> { self.hot().margin[2].get() }
    #[inline]
    pub fn margin_left(&self) -> Option<f32> { self.hot().margin[3].get() }
    #[inline]
    pub fn margin_auto_mask(&self) -> u8 { self.hot().flags.margin_auto_mask() }
    #[inline]
    pub fn margin_x_auto(&self) -> bool { self.hot().flags.margin_x_auto() }
    #[inline]
    pub fn margin_y_auto(&self) -> bool { (self.hot().flags.margin_auto_mask() & 0b0101) == 0b0101 }
    #[inline]
    pub fn space_x(&self) -> Option<f32> { self.cold().and_then(|c| c.space_x.get()) }
    #[inline]
    pub fn space_y(&self) -> Option<f32> { self.cold().and_then(|c| c.space_y.get()) }
    #[inline]
    pub fn space_x_reverse(&self) -> bool { self.cold().is_some_and(ColdLayout::space_x_reverse) }
    #[inline]
    pub fn space_y_reverse(&self) -> bool { self.cold().is_some_and(ColdLayout::space_y_reverse) }
    #[inline]
    pub fn gap_x(&self) -> Option<f32> { self.hot().gap[0].get() }
    #[inline]
    pub fn gap_y(&self) -> Option<f32> { self.hot().gap[1].get() }
    #[inline]
    pub fn width(&self) -> Option<IssLength> { self.hot().width }
    #[inline]
    pub fn height(&self) -> Option<IssLength> { self.hot().height }
    #[inline]
    pub fn min_width(&self) -> Option<IssLength> { self.cold().and_then(|c| c.min_width) }
    #[inline]
    pub fn max_width(&self) -> Option<IssLength> { self.cold().and_then(|c| c.max_width) }
    #[inline]
    pub fn min_height(&self) -> Option<IssLength> { self.cold().and_then(|c| c.min_height) }
    #[inline]
    pub fn max_height(&self) -> Option<IssLength> { self.cold().and_then(|c| c.max_height) }
    /// Returns `Some(len)` when the winning horizontal sizing declaration is logical `inline-*`.
    pub fn inline_size(&self) -> Option<IssLength> {
        for d in self.non_pseudo_decls().iter().rev() {
            if !d.is_base() || d.is_theme_var() {
                continue;
            }
            match d.op {
                StyleOp::InlineSize(l) => return Some(l),
                StyleOp::Width(_) => return None,
                _ => {}
            }
        }
        None
    }
    /// Returns `Some(len)` when the winning min-horizontal sizing declaration is `min-inline-*`.
    pub fn min_inline_size(&self) -> Option<IssLength> {
        for d in self.non_pseudo_decls().iter().rev() {
            if !d.is_base() || d.is_theme_var() {
                continue;
            }
            match d.op {
                StyleOp::MinInlineSize(l) => return Some(l),
                StyleOp::MinWidth(_) => return None,
                _ => {}
            }
        }
        None
    }
    /// Returns `Some(len)` when the winning max-horizontal sizing declaration is `max-inline-*`.
    pub fn max_inline_size(&self) -> Option<IssLength> {
        for d in self.non_pseudo_decls().iter().rev() {
            if !d.is_base() || d.is_theme_var() {
                continue;
            }
            match d.op {
                StyleOp::MaxInlineSize(l) => return Some(l),
                StyleOp::MaxWidth(_) => return None,
                _ => {}
            }
        }
        None
    }
    /// Returns `Some(len)` when the winning vertical sizing declaration is logical `block-*`.
    pub fn block_size(&self) -> Option<IssLength> {
        for d in self.non_pseudo_decls().iter().rev() {
            if !d.is_base() || d.is_theme_var() {
                continue;
            }
            match d.op {
                StyleOp::BlockSize(l) => return Some(l),
                StyleOp::Height(_) => return None,
                _ => {}
            }
        }
        None
    }
    /// Returns `Some(len)` when the winning min-vertical sizing declaration is `min-block-*`.
    pub fn min_block_size(&self) -> Option<IssLength> {
        for d in self.non_pseudo_decls().iter().rev() {
            if !d.is_base() || d.is_theme_var() {
                continue;
            }
            match d.op {
                StyleOp::MinBlockSize(l) => return Some(l),
                StyleOp::MinHeight(_) => return None,
                _ => {}
            }
        }
        None
    }
    /// Returns `Some(len)` when the winning max-vertical sizing declaration is `max-block-*`.
    pub fn max_block_size(&self) -> Option<IssLength> {
        for d in self.non_pseudo_decls().iter().rev() {
            if !d.is_base() || d.is_theme_var() {
                continue;
            }
            match d.op {
                StyleOp::MaxBlockSize(l) => return Some(l),
                StyleOp::MaxHeight(_) => return None,
                _ => {}
            }
        }
        None
    }
    /// Effective horizontal size (`width` and `inline-size` unify in exact cascade order into `hot.width`).
    #[inline]
    pub fn effective_width(&self) -> Option<IssLength> { self.width() }
    /// Effective minimum horizontal size (`min-width` and `min-inline-size` unify into `cold.min_width`).
    #[inline]
    pub fn effective_min_width(&self) -> Option<IssLength> { self.min_width() }
    /// Effective maximum horizontal size (`max-width` and `max-inline-size` unify into `cold.max_width`).
    #[inline]
    pub fn effective_max_width(&self) -> Option<IssLength> { self.max_width() }
    /// Effective vertical size (`height` and `block-size` unify in exact cascade order into `hot.height`).
    #[inline]
    pub fn effective_height(&self) -> Option<IssLength> { self.height() }
    /// Effective minimum vertical size (`min-height` and `min-block-size` unify into `cold.min_height`).
    #[inline]
    pub fn effective_min_height(&self) -> Option<IssLength> { self.min_height() }
    /// Effective maximum vertical size (`max-height` and `max-block-size` unify into `cold.max_height`).
    #[inline]
    pub fn effective_max_height(&self) -> Option<IssLength> { self.max_height() }
    #[inline]
    pub fn aspect_ratio(&self) -> Option<AspectRatio> { self.cold().and_then(|c| c.aspect_ratio) }
    #[inline]
    pub fn columns(&self) -> Option<Columns> { self.cold().and_then(|c| c.columns) }
    #[inline]
    pub fn break_before(&self) -> Option<BreakEdge> { self.cold().and_then(ColdLayout::break_before) }
    #[inline]
    pub fn break_after(&self) -> Option<BreakEdge> { self.cold().and_then(ColdLayout::break_after) }
    #[inline]
    pub fn break_inside(&self) -> Option<BreakInside> { self.cold().and_then(ColdLayout::break_inside) }
    #[inline]
    pub fn box_decoration_break(&self) -> Option<BoxDecorationBreak> { self.cold().and_then(ColdLayout::box_decoration_break) }
    #[inline]
    pub fn box_sizing(&self) -> Option<BoxSizing> { self.cold().and_then(ColdLayout::box_sizing) }
    #[inline]
    pub fn display(&self) -> Option<Display> { self.hot().flags.display() }
    #[inline]
    pub fn visibility(&self) -> Option<Visibility> { self.cold().and_then(ColdLayout::visibility) }
    #[inline]
    pub fn float(&self) -> Option<Float> { self.cold().and_then(ColdLayout::float) }
    #[inline]
    pub fn clear(&self) -> Option<Clear> { self.cold().and_then(ColdLayout::clear) }
    #[inline]
    pub fn isolation(&self) -> Option<Isolation> { self.cold().and_then(ColdLayout::isolation) }
    /// Effective CSS `container-type` (`@container` / `@container-normal`).
    #[inline]
    pub fn container_type(&self) -> ContainerType {
        if let Some(c) = self.cold() {
            let ov = c.container_type_override();
            if ov != ContainerType::None {
                return ov;
            }
        }
        self.selector_markers().container_type
    }
    /// Optional container query name from `@container/<name>` (returns `None` when
    /// `@container-normal` or non-inline-size overrides disable the query container).
    #[inline]
    pub fn container_name(&self) -> Option<&str> {
        if self.container_type() != ContainerType::InlineSize {
            return None;
        }
        if let Some(name) = self
            .text_strings()
            .and_then(|s| s.get(TextStrSlot::ContainerName))
        {
            return Some(name);
        }
        if self
            .cold()
            .is_some_and(|c| c.container_type_override() != ContainerType::None)
        {
            return None;
        }
        self.selector_markers().container_name_opt()
    }
    /// Returns `true` when this element establishes an `inline-size` container query context.
    #[inline]
    pub fn is_query_container(&self) -> bool {
        self.container_type() == ContainerType::InlineSize
    }
    #[inline]
    pub fn object_fit(&self) -> Option<ObjectFit> { self.cold().and_then(ColdLayout::object_fit) }
    #[inline]
    pub fn object_position(&self) -> Option<ObjectPosition> { self.cold().and_then(ColdLayout::object_position) }
    #[inline]
    pub fn display_flex(&self) -> bool { self.hot().flags.display_flex() }
    #[inline]
    pub fn flex_direction(&self) -> Option<FlexDirection> { self.hot().flags.flex_direction() }
    #[inline]
    pub fn flex_wrap(&self) -> Option<FlexWrap> { self.hot().flags.flex_wrap() }
    #[inline]
    pub fn flex_basis(&self) -> Option<IssLength> { self.cold().and_then(|c| c.flex_basis) }
    #[inline]
    pub fn flex_grow(&self) -> Option<f32> { self.cold().and_then(|c| c.flex_grow.get()) }
    #[inline]
    pub fn flex_shrink(&self) -> Option<f32> { self.cold().and_then(|c| c.flex_shrink.get()) }
    #[inline]
    pub fn order(&self) -> Option<i32> { self.cold().and_then(ColdLayout::order) }
    #[inline]
    pub fn display_grid(&self) -> bool { self.hot().flags.display_grid() }
    #[inline]
    pub fn grid_template_columns(&self) -> Option<GridTemplate> { self.cold_grid().and_then(|g| g.grid_template_columns) }
    #[inline]
    pub fn grid_template_rows(&self) -> Option<GridTemplate> { self.cold_grid().and_then(|g| g.grid_template_rows) }
    #[inline]
    pub fn grid_col_start(&self) -> Option<GridLine> { self.cold_grid().and_then(|g| g.grid_col_start) }
    #[inline]
    pub fn grid_col_end(&self) -> Option<GridLine> { self.cold_grid().and_then(|g| g.grid_col_end) }
    #[inline]
    pub fn grid_row_start(&self) -> Option<GridLine> { self.cold_grid().and_then(|g| g.grid_row_start) }
    #[inline]
    pub fn grid_row_end(&self) -> Option<GridLine> { self.cold_grid().and_then(|g| g.grid_row_end) }
    #[inline]
    pub fn grid_auto_flow(&self) -> Option<GridAutoFlow> { self.cold_grid().and_then(|g| g.grid_auto_flow) }
    #[inline]
    pub fn grid_auto_columns(&self) -> Option<GridTrack> { self.cold_grid().and_then(ColdGrid::grid_auto_columns) }
    #[inline]
    pub fn grid_auto_rows(&self) -> Option<GridTrack> { self.cold_grid().and_then(ColdGrid::grid_auto_rows) }
    #[inline]
    pub fn justify_content(&self) -> Option<JustifyContent> { self.hot().flags.justify_content() }
    #[inline]
    pub fn justify_items(&self) -> Option<JustifyItems> { self.hot().flags.justify_items() }
    #[inline]
    pub fn justify_self(&self) -> Option<JustifySelf> { self.hot().flags.justify_self() }
    #[inline]
    pub fn align_content(&self) -> Option<AlignContent> { self.hot().flags.align_content() }
    #[inline]
    pub fn align_items(&self) -> Option<AlignItems> { self.hot().flags.align_items() }
    #[inline]
    pub fn align_self(&self) -> Option<AlignSelf> { self.hot().flags.align_self() }
    #[inline]
    pub fn overflow_x(&self) -> Option<Overflow> { self.hot().flags.overflow_x() }
    #[inline]
    pub fn overflow_y(&self) -> Option<Overflow> { self.hot().flags.overflow_y() }
    #[inline]
    pub fn overscroll_x(&self) -> Option<OverscrollBehavior> { self.cold().and_then(ColdLayout::overscroll_x) }
    #[inline]
    pub fn overscroll_y(&self) -> Option<OverscrollBehavior> { self.cold().and_then(ColdLayout::overscroll_y) }
    #[inline]
    pub fn position(&self) -> Option<Position> { self.hot().flags.position() }
    #[inline]
    pub fn pos_top(&self) -> Option<IssOffset> { self.cold().and_then(|c| c.pos_top) }
    #[inline]
    pub fn pos_right(&self) -> Option<IssOffset> { self.cold().and_then(|c| c.pos_right) }
    #[inline]
    pub fn pos_bottom(&self) -> Option<IssOffset> { self.cold().and_then(|c| c.pos_bottom) }
    #[inline]
    pub fn pos_left(&self) -> Option<IssOffset> { self.cold().and_then(|c| c.pos_left) }
    #[inline]
    pub fn z_index(&self) -> Option<ZIndex> { self.cold().and_then(|c| c.z_index) }
    #[inline]
    pub fn bg(&self) -> Option<IssColor> { self.hot().bg_opt() }
    #[inline]
    pub fn bg_color_keyword(&self) -> Option<BgColorKeyword> { self.cold_bg().and_then(|b| b.color_keyword) }
    #[inline]
    pub fn bg_attachment(&self) -> Option<BgAttachment> { self.cold_bg().and_then(|b| b.attachment) }
    #[inline]
    pub fn bg_clip(&self) -> Option<BgClip> { self.cold_bg().and_then(|b| b.clip) }
    #[inline]
    pub fn bg_origin(&self) -> Option<BgOrigin> { self.cold_bg().and_then(|b| b.origin) }
    #[inline]
    pub fn bg_position(&self) -> Option<(BgCoord, BgCoord)> {
        let b = self.cold_bg()?;
        let px = b.position_x();
        let py = b.position_y();
        if px.is_none() && py.is_none() {
            return None;
        }
        Some((
            px.unwrap_or(BgCoord::Percent(50.0)),
            py.unwrap_or(BgCoord::Percent(50.0)),
        ))
    }
    #[inline]
    pub fn bg_repeat(&self) -> Option<BgRepeat> { self.cold_bg().and_then(|b| b.repeat) }
    #[inline]
    pub fn bg_size(&self) -> Option<BgSize> { self.cold_bg().and_then(|b| b.size()) }
    #[inline]
    pub fn bg_image_kind(&self) -> Option<BgImageKind> { self.cold_bg().and_then(|b| b.image_kind) }
    #[inline]
    pub fn bg_arbitrary_image(&self) -> Option<&str> {
        self.text_strings().and_then(|s| s.get(TextStrSlot::BgImageCustom))
    }
    #[inline]
    pub fn opacity(&self) -> Option<f32> { self.hot().opacity.get() }
    #[inline]
    pub fn border_color(&self) -> Option<IssColor> { self.hot().border_color_opt() }
    #[inline]
    pub fn border_side_colors(&self) -> [Option<IssColor>; 4] {
        self.cold_border().map_or([None; 4], ColdBorderOutline::side_colors)
    }
    #[inline]
    pub fn border_side_color_keywords(&self) -> [Option<BorderColorKeyword>; 4] {
        self.cold_border().map_or([None; 4], ColdBorderOutline::side_color_keywords)
    }
    #[inline]
    pub fn border_color_keyword(&self) -> Option<BorderColorKeyword> {
        self.cold_border().and_then(|b| b.border_color_keyword)
    }
    #[inline]
    pub fn border_style(&self) -> Option<BorderStyle> {
        self.cold_border().and_then(|b| b.border_style)
    }
    #[inline]
    pub fn border_radius(&self) -> Option<AuthoredCorners> { self.hot().border_radius_opt() }
    #[inline]
    pub fn ring_width(&self) -> Option<f32> { self.cold().and_then(|c| c.ring_width.get()) }
    #[inline]
    pub fn ring_color(&self) -> Option<IssColor> { self.cold().and_then(ColdLayout::ring_color) }
    #[inline]
    pub fn divide_x(&self) -> Option<f32> { self.cold().and_then(|c| c.divide_x.get()) }
    #[inline]
    pub fn divide_y(&self) -> Option<f32> { self.cold().and_then(|c| c.divide_y.get()) }
    #[inline]
    pub fn divide_color(&self) -> Option<IssColor> { self.cold().and_then(ColdLayout::divide_color) }
    #[inline]
    pub fn divide_color_keyword(&self) -> Option<BorderColorKeyword> {
        self.cold_border().and_then(|b| b.divide_color_keyword)
    }
    #[inline]
    pub fn divide_style(&self) -> Option<BorderStyle> {
        self.cold_border().and_then(|b| b.divide_style)
    }
    #[inline]
    pub fn divide_x_reverse(&self) -> bool {
        self.cold_border().is_some_and(|b| b.divide_x_reverse)
    }
    #[inline]
    pub fn divide_y_reverse(&self) -> bool {
        self.cold_border().is_some_and(|b| b.divide_y_reverse)
    }
    #[inline]
    pub fn outline_width(&self) -> Option<f32> {
        self.cold_border().and_then(|b| b.outline_width.get())
    }
    #[inline]
    pub fn outline_color(&self) -> Option<OutlineColor> {
        self.cold_border().and_then(|b| b.outline_color)
    }
    #[inline]
    pub fn outline_style(&self) -> Option<OutlineStyle> {
        self.cold_border().and_then(|b| b.outline_style)
    }
    #[inline]
    pub fn outline_offset(&self) -> Option<f32> {
        self.cold_border().and_then(|b| b.outline_offset.get())
    }
    #[inline]
    pub fn font_size(&self) -> Option<f32> { self.hot().font_size.get() }
    #[inline]
    pub fn line_height(&self) -> Option<LineHeight> { self.hot().line_height_opt() }
    #[inline]
    pub fn resolved_line_height(&self) -> Option<LineHeight> { self.hot().resolved_line_height() }
    #[inline]
    pub fn font_weight(&self) -> Option<FontWeight> {
        if self.hot().flags.font_weight_code() == 10 {
            self.typo().and_then(|t| t.font_weight_custom).map(FontWeight::Custom)
        } else {
            self.hot().flags.font_weight()
        }
    }
    #[inline]
    pub fn font_family(&self) -> Option<FontFamily> { self.hot().flags.font_family() }
    #[inline]
    pub fn font_family_custom(&self) -> Option<&str> {
        self.text_strings().and_then(|s| s.get(TextStrSlot::FontFamilyCustom))
    }
    #[inline]
    pub fn font_style(&self) -> Option<FontStyle> { self.hot().flags.font_style() }
    #[inline]
    pub fn font_smoothing(&self) -> Option<FontSmoothing> { self.typo().and_then(|t| t.font_smoothing) }
    #[inline]
    pub fn font_stretch(&self) -> Option<FontStretch> { self.typo().and_then(|t| t.font_stretch) }
    #[inline]
    pub fn font_variant_numeric(&self) -> FontVariantNumeric {
        self.typo().map_or(FontVariantNumeric::EMPTY, |t| t.font_variant_numeric)
    }
    #[inline]
    pub fn font_feature_settings(&self) -> Option<&str> {
        self.text_strings().and_then(|s| s.get(TextStrSlot::FontFeatureSettings))
    }
    #[inline]
    pub fn letter_spacing(&self) -> Option<LetterSpacing> { self.typo().and_then(|t| t.letter_spacing) }
    #[inline]
    pub fn line_clamp(&self) -> Option<LineClamp> { self.typo().and_then(|t| t.line_clamp) }
    #[inline]
    pub fn list_style_type(&self) -> Option<ListStyleType> { self.typo().and_then(|t| t.list_style_type) }
    #[inline]
    pub fn list_style_type_custom(&self) -> Option<&str> {
        self.text_strings().and_then(|s| s.get(TextStrSlot::ListStyleTypeCustom))
    }
    #[inline]
    pub fn list_style_position(&self) -> Option<ListStylePosition> { self.typo().and_then(|t| t.list_style_position) }
    #[inline]
    pub fn list_style_image(&self) -> Option<ListStyleImage> { self.typo().and_then(|t| t.list_style_image) }
    #[inline]
    pub fn list_style_image_custom(&self) -> Option<&str> {
        self.text_strings().and_then(|s| s.get(TextStrSlot::ListStyleImage))
    }
    #[inline]
    pub fn text_color(&self) -> Option<IssColor> { self.hot().text_color_opt() }
    #[inline]
    pub fn text_color_keyword(&self) -> Option<TextColorKeyword> { self.typo().and_then(|t| t.text_color_keyword) }
    #[inline]
    pub fn text_align(&self) -> Option<TextAlign> { self.hot().flags.text_align() }
    #[inline]
    pub fn decoration_line(&self) -> TextDecorationLine {
        self.typo().map_or(TextDecorationLine::EMPTY, |t| t.decoration_line)
    }
    #[inline]
    pub fn decoration_color(&self) -> Option<DecorationColor> { self.typo().and_then(|t| t.decoration_color) }
    #[inline]
    pub fn decoration_style(&self) -> Option<TextDecorationStyle> { self.typo().and_then(|t| t.decoration_style) }
    #[inline]
    pub fn decoration_thickness(&self) -> Option<TextDecorationThickness> { self.typo().and_then(|t| t.decoration_thickness) }
    #[inline]
    pub fn underline_offset(&self) -> Option<TextUnderlineOffset> { self.typo().and_then(|t| t.underline_offset) }
    #[inline]
    pub fn text_transform(&self) -> Option<TextTransform> { self.typo().and_then(|t| t.text_transform) }
    #[inline]
    pub fn text_overflow(&self) -> Option<TextOverflow> { self.typo().and_then(|t| t.text_overflow) }
    #[inline]
    pub fn text_wrap(&self) -> Option<TextWrap> { self.typo().and_then(|t| t.text_wrap) }
    #[inline]
    pub fn text_indent(&self) -> Option<f32> { self.typo().and_then(|t| t.text_indent.get()) }
    #[inline]
    pub fn tab_size(&self) -> Option<u8> { self.typo().and_then(|t| t.tab_size) }
    #[inline]
    pub fn vertical_align(&self) -> Option<VerticalAlign> { self.typo().and_then(|t| t.vertical_align) }
    #[inline]
    pub fn white_space(&self) -> Option<WhiteSpace> { self.hot().flags.white_space() }
    #[inline]
    pub fn whitespace_nowrap(&self) -> bool { self.hot().flags.whitespace_nowrap() }
    #[inline]
    pub fn truncate(&self) -> bool { self.hot().flags.truncate() }
    #[inline]
    pub fn word_break(&self) -> Option<WordBreak> { self.typo().and_then(|t| t.word_break) }
    #[inline]
    pub fn overflow_wrap(&self) -> Option<OverflowWrap> { self.typo().and_then(|t| t.overflow_wrap) }
    #[inline]
    pub fn hyphens(&self) -> Option<Hyphens> { self.typo().and_then(|t| t.hyphens) }
    #[inline]
    pub fn content_value(&self) -> Option<ContentValue> {
        self.hot().flags.content_value().or_else(|| self.typo().and_then(|t| t.content))
    }
    #[inline]
    pub fn content_str(&self) -> Option<&str> {
        if matches!(self.content_value(), Some(ContentValue::Text)) {
            Some(
                self.text_strings()
                    .and_then(|s| s.get(TextStrSlot::Content))
                    .unwrap_or(""),
            )
        } else {
            None
        }
    }
    #[inline]
    pub fn shadow(&self) -> Option<ShadowPreset> { self.hot().flags.shadow() }
    #[inline]
    pub fn shadow_color(&self) -> Option<ShadowColor> { self.cold_effects().and_then(ColdEffects::shadow_color) }
    #[inline]
    pub fn shadow_alpha(&self) -> Option<f32> { self.cold_effects().and_then(ColdEffects::shadow_alpha) }
    #[inline]
    pub fn shadow_custom(&self) -> Option<CompactShadow> {
        if self.shadow() == Some(ShadowPreset::Custom) {
            self.cold_effects().map(|e| e.outer_shadow_custom)
        } else {
            None
        }
    }
    #[inline]
    pub fn inset_shadow(&self) -> Option<InsetShadowPreset> { self.cold_effects().and_then(ColdEffects::inset_shadow) }
    #[inline]
    pub fn inset_shadow_color(&self) -> Option<ShadowColor> { self.cold_effects().and_then(ColdEffects::inset_shadow_color) }
    #[inline]
    pub fn inset_shadow_alpha(&self) -> Option<f32> { self.cold_effects().and_then(ColdEffects::inset_shadow_alpha) }
    #[inline]
    pub fn inset_shadow_custom(&self) -> Option<CompactShadow> {
        if self.inset_shadow() == Some(InsetShadowPreset::Custom) {
            self.cold_effects().map(|e| e.inset_shadow_custom)
        } else {
            None
        }
    }
    #[inline]
    pub fn ring_inset(&self) -> bool { self.cold_effects().is_some_and(ColdEffects::ring_inset) }
    #[inline]
    pub fn ring_color_keyword(&self) -> Option<BorderColorKeyword> {
        self.cold_effects().and_then(ColdEffects::ring_color_keyword)
    }
    #[inline]
    pub fn inset_ring_width(&self) -> Option<f32> { self.cold_effects().and_then(ColdEffects::inset_ring_width) }
    #[inline]
    pub fn inset_ring_color(&self) -> Option<ShadowColor> { self.cold_effects().and_then(ColdEffects::inset_ring_color) }
    #[inline]
    pub fn text_shadow(&self) -> Option<TextShadowPreset> { self.cold_effects().and_then(ColdEffects::text_shadow) }
    #[inline]
    pub fn text_shadow_color(&self) -> Option<ShadowColor> { self.cold_effects().and_then(ColdEffects::text_shadow_color) }
    #[inline]
    pub fn text_shadow_alpha(&self) -> Option<f32> { self.cold_effects().and_then(ColdEffects::text_shadow_alpha) }
    #[inline]
    pub fn text_shadow_custom(&self) -> Option<CompactShadow> {
        if self.text_shadow() == Some(TextShadowPreset::Custom) {
            self.cold_effects().map(|e| e.text_shadow_custom)
        } else {
            None
        }
    }
    #[inline]
    pub fn mix_blend_mode(&self) -> Option<MixBlendMode> { self.cold_effects().and_then(ColdEffects::mix_blend_mode) }
    #[inline]
    pub fn bg_blend_mode(&self) -> Option<BgBlendMode> { self.cold_effects().and_then(ColdEffects::bg_blend_mode) }
    #[inline]
    pub fn mask_clip(&self) -> Option<MaskClip> { self.cold_effects().and_then(ColdEffects::mask_clip) }
    #[inline]
    pub fn mask_composite(&self) -> Option<MaskComposite> { self.cold_effects().and_then(ColdEffects::mask_composite) }
    #[inline]
    pub fn mask_mode(&self) -> Option<MaskMode> { self.cold_effects().and_then(ColdEffects::mask_mode) }
    #[inline]
    pub fn mask_origin(&self) -> Option<MaskOrigin> { self.cold_effects().and_then(ColdEffects::mask_origin) }
    #[inline]
    pub fn mask_repeat(&self) -> Option<MaskRepeat> { self.cold_effects().and_then(ColdEffects::mask_repeat) }
    #[inline]
    pub fn mask_type(&self) -> Option<MaskType> { self.cold_effects().and_then(ColdEffects::mask_type) }
    #[inline]
    pub fn mask_size(&self) -> Option<BgSize> { self.cold_effects().and_then(ColdEffects::mask_size) }
    #[inline]
    pub fn mask_position(&self) -> Option<(BgCoord, BgCoord)> {
        let e = self.cold_effects()?;
        let px = e.mask_position_x();
        let py = e.mask_position_y();
        if px.is_none() && py.is_none() {
            return None;
        }
        Some((
            px.unwrap_or(BgCoord::Percent(50.0)),
            py.unwrap_or(BgCoord::Percent(50.0)),
        ))
    }
    /// Arbitrary `mask-[url(...)]` / custom gradient mask string.
    ///
    /// Preserved for CSS emission (`to_inline_css`). Built-in edge, linear, radial, and conic
    /// masks rasterize on both `wgpu` and `tiny-skia`; arbitrary custom mask strings are not
    /// executed at runtime.
    #[inline]
    pub fn mask_arbitrary_image(&self) -> Option<&str> {
        self.text_strings().and_then(|s| s.get(TextStrSlot::MaskImageCustom))
    }

    /// Raw CSS `clip-path` declaration string (for verified CSS emission).
    #[inline]
    pub fn clip_path_raw(&self) -> Option<&str> {
        self.text_strings().and_then(|s| s.get(TextStrSlot::ClipPath))
    }

    /// Parsed typed [`crate::values::ClipShape`] for geometric hit-testing and AA compositing.
    #[inline]
    pub fn clip_path(&self) -> Option<crate::values::ClipShape> {
        self.clip_path_raw()
            .and_then(crate::values::parse_css_clip_path)
    }

    #[inline]
    pub fn resolved_padding(&self) -> [f32; 4] { self.hot().resolved_padding() }
    #[inline]
    pub fn has_padding(&self) -> bool { self.hot().has_padding() }
    #[inline]
    pub fn resolved_margin(&self) -> [f32; 4] { self.hot().resolved_margin() }
    #[inline]
    pub fn has_margin(&self) -> bool { self.hot().has_margin() }
    #[inline]
    pub fn resolved_border_widths(&self) -> [f32; 4] { self.hot().resolved_border_widths() }
    #[inline]
    pub fn has_any_border_width_set(&self) -> bool { self.hot().has_any_border_width_set() }
    #[inline]
    pub fn has_border(&self) -> bool { self.hot().has_border() }
    #[inline]
    pub fn uniform_border_width(&self) -> Option<f32> { self.hot().uniform_border_width() }
    #[inline]
    pub fn authored_border_radius(&self) -> AuthoredCorners { self.hot().authored_border_radius() }
    #[inline]
    pub fn resolve_border_radius(&self, width: f32, height: f32) -> ResolvedCorners {
        self.hot().resolve_border_radius(width, height)
    }
    #[inline]
    pub fn has_border_radius(&self) -> bool { self.hot().has_border_radius() }
    #[inline]
    pub fn has_percent_border_radius(&self) -> bool { self.hot().has_percent_border_radius() }
    #[inline]
    pub fn is_scrollable(&self) -> bool { self.hot().is_scrollable() }
    #[inline]
    pub fn is_clipped(&self) -> bool { self.hot().is_clipped() }
    #[inline]
    pub fn is_hidden(&self) -> bool { self.hot().is_hidden() }
    #[inline]
    pub fn is_flex_grow(&self) -> bool { self.flex_grow().is_some_and(|g| g > 0.0) }
    #[inline]
    pub fn has_flex_grid_item_meta(&self) -> bool {
        self.features().contains(FeatureFlags::HAS_FLEX_GRID_META)
    }

    /// Compatibility shim extracting a [`StateStyle`] matching `key` (e.g. `VariantKey::HOVER`),
    /// backed directly by [`IssStyle::apply_op_dir`] in exact `CascadeKey` order (zero duplicate
    /// `StateStyle::apply_op` table).
    pub fn state_style(&self, key: VariantKey) -> StateStyle {
        let decls = self.non_pseudo_decls();
        let imp_key = key.union(VariantKey::IMPORTANT);
        if !decls
            .iter()
            .any(|d| d.chain_idx == 0 && d.theme_idx == 0 && (d.key == key || d.key == imp_key))
        {
            return StateStyle::EMPTY;
        }
        let dir = if self.rtl_flipped() {
            IssDirection::Rtl
        } else {
            IssDirection::Ltr
        };
        let mut tmp = IssStyle::EMPTY;
        for d in decls {
            if d.chain_idx == 0
                && d.theme_idx == 0
                && (d.key == key || d.key == VariantKey::IMPORTANT || d.key == imp_key)
            {
                tmp.apply_op_dir(d.op, dir);
            }
        }
        StateStyle::from_style(&tmp.as_style_ref())
    }

    #[inline]
    pub fn hover_state(&self) -> StateStyle { self.state_style(VariantKey::HOVER) }
    #[inline]
    pub fn active_state(&self) -> StateStyle { self.state_style(VariantKey::ACTIVE) }
    #[inline]
    pub fn focus_state(&self) -> StateStyle { self.state_style(VariantKey::FOCUS) }
    #[inline]
    pub fn focus_visible_state(&self) -> StateStyle { self.state_style(VariantKey::FOCUS_VISIBLE) }
    #[inline]
    pub fn disabled_state(&self) -> StateStyle { self.state_style(VariantKey::DISABLED) }

    pub fn resolved_bg(&self, state: Option<&StateStyle>) -> Option<IssColor> {
        let eff_text = || state.and_then(|s| s.text_color).or_else(|| self.text_color());
        let base = if let Some(c) = state.and_then(|s| s.bg) {
            c
        } else if state.and_then(|s| s.bg_color_keyword).is_some() {
            eff_text()?
        } else if let Some(c) = self.bg() {
            c
        } else if self.bg_color_keyword().is_some() {
            eff_text()?
        } else {
            return None;
        };
        let op = state.and_then(|s| s.opacity).or_else(|| self.opacity());
        Some(match op {
            Some(o) => base.with_opacity(o),
            None => base,
        })
    }

    pub fn resolved_text_color(&self, state: Option<&StateStyle>) -> Option<IssColor> {
        let base = state.and_then(|s| s.text_color).or_else(|| self.text_color())?;
        let op = state.and_then(|s| s.opacity).or_else(|| self.opacity());
        Some(match op {
            Some(o) => base.with_opacity(o),
            None => base,
        })
    }

    pub fn resolved_border_color(&self, state: Option<&StateStyle>) -> Option<IssColor> {
        let eff_text = || state.and_then(|s| s.text_color).or_else(|| self.text_color());
        let base = if let Some(c) = state.and_then(|s| s.border_color) {
            c
        } else if state.and_then(|s| s.border_color_keyword).is_some() {
            eff_text()?
        } else if let Some(c) = self.border_color() {
            c
        } else if self.border_color_keyword().is_some() {
            eff_text()?
        } else {
            return None;
        };
        let op = state.and_then(|s| s.opacity).or_else(|| self.opacity());
        Some(match op {
            Some(o) => base.with_opacity(o),
            None => base,
        })
    }

    pub fn resolved_ring_color(&self, state: Option<&StateStyle>) -> IssColor {
        let eff_text = || state.and_then(|s| s.text_color).or_else(|| self.text_color());
        let base = if let Some(c) = state.and_then(|s| s.ring_color) {
            c
        } else if state.and_then(|s| s.ring_color_keyword).is_some() {
            eff_text().unwrap_or(DEFAULT_RING_COLOR)
        } else if let Some(c) = self.ring_color() {
            c
        } else {
            // Tailwind CSS v4 default: bare `ring` and `ring-current` use `currentColor`.
            eff_text().unwrap_or(DEFAULT_RING_COLOR)
        };
        let op = state.and_then(|s| s.opacity).or_else(|| self.opacity());
        match op {
            Some(o) => base.with_opacity(o),
            None => base,
        }
    }

    pub fn resolved_divide_color(&self) -> IssColor {
        // Tailwind CSS v4 default: bare `divide-*` and `divide-current` use `currentColor`.
        let base = self
            .divide_color()
            .or_else(|| self.text_color())
            .unwrap_or(DEFAULT_BORDER_COLOR);
        match self.opacity() {
            Some(o) => base.with_opacity(o),
            None => base,
        }
    }

    /// Effective border widths `[top, right, bottom, left]` taking `border-none` / `border-hidden` into account.
    #[inline]
    pub fn effective_border_widths(&self) -> [f32; 4] {
        if matches!(self.border_style(), Some(BorderStyle::None | BorderStyle::Hidden)) {
            [0.0; 4]
        } else {
            self.resolved_border_widths()
        }
    }

    /// Resolves per-side border colors `[top, right, bottom, left]` applying uniform fallback + opacity.
    pub fn resolved_border_side_colors(&self) -> [IssColor; 4] {
        let current = self.text_color().unwrap_or(DEFAULT_BORDER_COLOR);
        let fallback = self.border_color().unwrap_or(current);
        let sides = self.border_side_colors();
        let side_kws = self.border_side_color_keywords();
        let op = self.opacity();
        let apply_op = |c: IssColor| match op {
            Some(o) => c.with_opacity(o),
            None => c,
        };
        let resolve_side = |idx: usize| {
            let c = if let Some(sc) = sides[idx] {
                sc
            } else if side_kws[idx].is_some() {
                current
            } else {
                fallback
            };
            apply_op(c)
        };
        [
            resolve_side(0),
            resolve_side(1),
            resolve_side(2),
            resolve_side(3),
        ]
    }

    /// Resolves outline `(width, style, color, offset)` if a visible outline is active.
    pub fn resolved_outline(&self) -> Option<(f32, OutlineStyle, IssColor, f32)> {
        let bo = self.cold_border()?;
        let style = match bo.outline_style {
            Some(OutlineStyle::None | OutlineStyle::Hidden) => return None,
            Some(s) => s,
            None => {
                if bo.outline_width.is_some() {
                    OutlineStyle::Solid
                } else {
                    return None;
                }
            }
        };
        let width = bo.outline_width.unwrap_or(3.0);
        if width <= 0.0 {
            return None;
        }
        let base_color = match bo.outline_color {
            Some(OutlineColor::Color(c)) => c,
            Some(OutlineColor::Current | OutlineColor::Inherit) | None => {
                self.text_color().unwrap_or(IssColor::WHITE)
            }
        };
        let color = match self.opacity() {
            Some(o) => base_color.with_opacity(o),
            None => base_color,
        };
        let offset = bo.outline_offset.unwrap_or(0.0);
        Some((width, style, color, offset))
    }

    // --- Section 9 Filters & Backdrop Filters accessors ---
    #[inline] pub fn filter_none(&self) -> bool { self.cold_filters().is_some_and(ColdFilters::filter_none) }
    #[inline] pub fn filter_blur(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::blur) }
    #[inline] pub fn filter_brightness(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::brightness) }
    #[inline] pub fn filter_contrast(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::contrast) }
    #[inline] pub fn filter_drop_shadow(&self) -> Option<DropShadowPreset> { self.cold_filters().and_then(ColdFilters::drop_shadow) }
    #[inline] pub fn filter_drop_shadow_color(&self) -> Option<ShadowColor> { self.cold_filters().and_then(ColdFilters::drop_shadow_color) }
    #[inline] pub fn filter_drop_shadow_alpha(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::drop_shadow_alpha) }
    #[inline] pub fn filter_drop_shadow_custom(&self) -> Option<CompactShadow> {
        let fi = self.cold_filters()?;
        (fi.drop_shadow() == Some(DropShadowPreset::Custom)).then_some(fi.drop_shadow_custom)
    }
    #[inline] pub fn filter_grayscale(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::grayscale) }
    #[inline] pub fn filter_hue_rotate(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::hue_rotate) }
    #[inline] pub fn filter_invert(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::invert) }
    #[inline] pub fn filter_saturate(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::saturate) }
    #[inline] pub fn filter_sepia(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::sepia) }
    /// Unrecognized arbitrary `filter-[...]` string (e.g. `url(#svg-filter)`).
    ///
    /// Structured filter functions (`blur`, `brightness`, `contrast`, `drop-shadow`, `grayscale`,
    /// `hue-rotate`, `invert`, `saturate`, `sepia`) execute on both `wgpu` and `tiny-skia`;
    /// arbitrary SVG/CSS filter URL strings are CSS-only metadata.
    #[inline] pub fn filter_arbitrary(&self) -> Option<&str> {
        let fi = self.cold_filters()?;
        if (fi.filter_flags & ColdFilters::HAS_ARBITRARY_FILTER) != 0 {
            self.text_strings().and_then(|s| s.get(TextStrSlot::FilterCustom))
        } else {
            None
        }
    }
    #[inline] pub fn backdrop_filter_none(&self) -> bool { self.cold_filters().is_some_and(ColdFilters::backdrop_filter_none) }
    #[inline] pub fn backdrop_blur(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_blur) }
    #[inline] pub fn backdrop_brightness(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_brightness) }
    #[inline] pub fn backdrop_contrast(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_contrast) }
    #[inline] pub fn backdrop_grayscale(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_grayscale) }
    #[inline] pub fn backdrop_hue_rotate(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_hue_rotate) }
    #[inline] pub fn backdrop_invert(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_invert) }
    #[inline] pub fn backdrop_opacity(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_opacity) }
    #[inline] pub fn backdrop_saturate(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_saturate) }
    #[inline] pub fn backdrop_sepia(&self) -> Option<f32> { self.cold_filters().and_then(ColdFilters::backdrop_sepia) }
    /// Unrecognized arbitrary `backdrop-filter-[...]` string (CSS-only metadata; structured
    /// backdrop filter functions execute on both `wgpu` and `tiny-skia`).
    #[inline] pub fn backdrop_filter_arbitrary(&self) -> Option<&str> {
        let fi = self.cold_filters()?;
        if (fi.backdrop_flags & ColdFilters::HAS_ARBITRARY_BACKDROP) != 0 {
            self.text_strings().and_then(|s| s.get(TextStrSlot::BackdropFilterCustom))
        } else {
            None
        }
    }

    // --- Section 10 Tables (#140..#143) accessors ---
    #[inline] pub fn border_collapse(&self) -> Option<BorderCollapse> { self.cold_transforms().and_then(ColdTransforms::border_collapse) }
    #[inline] pub fn border_spacing_x(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::border_spacing_x) }
    #[inline] pub fn border_spacing_y(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::border_spacing_y) }
    #[inline] pub fn table_layout(&self) -> Option<TableLayout> { self.cold_transforms().and_then(ColdTransforms::table_layout) }
    #[inline] pub fn caption_side(&self) -> Option<CaptionSide> { self.cold_transforms().and_then(ColdTransforms::caption_side) }

    // --- Section 12 Transforms & Zoom (#150..#160) accessors ---
    #[inline] pub fn backface_visibility(&self) -> Option<BackfaceVisibility> { self.cold_transforms().and_then(ColdTransforms::backface_visibility) }
    #[inline] pub fn perspective(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::perspective) }
    #[inline] pub fn perspective_none(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::perspective_none) }
    #[inline] pub fn perspective_origin_x(&self) -> Option<BgCoord> { self.cold_transforms().and_then(ColdTransforms::perspective_origin_x) }
    #[inline] pub fn perspective_origin_y(&self) -> Option<BgCoord> { self.cold_transforms().and_then(ColdTransforms::perspective_origin_y) }
    #[inline] pub fn rotate(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::rotate) }
    #[inline] pub fn rotate_none(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::rotate_none) }
    #[inline] pub fn rotate_x(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::rotate_x) }
    #[inline] pub fn rotate_y(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::rotate_y) }
    #[inline] pub fn rotate_z(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::rotate_z) }
    #[inline] pub fn scale_x(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::scale_x) }
    #[inline] pub fn scale_y(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::scale_y) }
    #[inline] pub fn scale_z(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::scale_z) }
    #[inline] pub fn scale_3d(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::scale_3d) }
    #[inline] pub fn scale_none(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::scale_none) }
    #[inline] pub fn skew_x(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::skew_x) }
    #[inline] pub fn skew_y(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::skew_y) }
    #[inline] pub fn transform_none(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::transform_none) }
    /// CSS compositing layer hint (`transform-gpu`). Preserved for CSS emission; on `wgpu` all
    /// ISS transforms already execute on the GPU shader pipeline.
    #[inline] pub fn transform_gpu(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::transform_gpu) }
    /// CSS compositing layer hint (`transform-cpu`). Preserved for CSS emission; runtime backend
    /// selection is controlled by the active Iced renderer (`wgpu` vs `tiny-skia`).
    #[inline] pub fn transform_cpu(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::transform_cpu) }
    #[inline] pub fn transform_arbitrary(&self) -> Option<&str> {
        let tr = self.cold_transforms()?;
        if (tr.flags2 & ColdTransforms::HAS_ARBITRARY_TRANSFORM) != 0 {
            self.text_strings().and_then(|s| s.get(TextStrSlot::TransformCustom))
        } else {
            None
        }
    }
    #[inline] pub fn origin_x(&self) -> Option<BgCoord> { self.cold_transforms().and_then(ColdTransforms::origin_x) }
    #[inline] pub fn origin_y(&self) -> Option<BgCoord> { self.cold_transforms().and_then(ColdTransforms::origin_y) }
    #[inline] pub fn origin_z(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::origin_z) }
    #[inline] pub fn transform_style(&self) -> Option<TransformStyle> { self.cold_transforms().and_then(ColdTransforms::transform_style) }
    #[inline] pub fn translate_x(&self) -> Option<BgCoord> { self.cold_transforms().and_then(ColdTransforms::translate_x) }
    #[inline] pub fn translate_y(&self) -> Option<BgCoord> { self.cold_transforms().and_then(ColdTransforms::translate_y) }
    #[inline] pub fn translate_z(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::translate_z) }
    #[inline] pub fn translate_3d(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::translate_3d) }
    #[inline] pub fn translate_none(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::translate_none) }
    #[inline] pub fn zoom(&self) -> Option<f32> { self.cold_transforms().and_then(ColdTransforms::zoom) }
    #[inline] pub fn zoom_normal(&self) -> bool { self.cold_transforms().is_some_and(ColdTransforms::zoom_normal) }

    // Section 11: Transitions & Animation (#144..#149)
    #[inline] pub fn transition_property(&self) -> Option<TransitionProperty> { self.cold_motion().and_then(ColdMotionSvg::transition_property) }
    #[inline] pub fn transition_property_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::TransitionPropertyCustom)) }
    #[inline] pub fn transition_behavior(&self) -> Option<TransitionBehavior> { self.cold_motion().and_then(ColdMotionSvg::transition_behavior) }
    #[inline] pub fn transition_duration_ms(&self) -> Option<f32> { self.cold_motion().and_then(ColdMotionSvg::duration_ms) }
    #[inline] pub fn transition_duration_initial(&self) -> bool { self.cold_motion().is_some_and(ColdMotionSvg::duration_initial) }
    /// Arbitrary non-numeric `duration-[...]` string (CSS-only metadata; numeric ms/s durations
    /// execute in `IssBox` live transitions).
    #[inline] pub fn transition_duration_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::DurationCustom)) }
    #[inline] pub fn transition_delay_ms(&self) -> Option<f32> { self.cold_motion().and_then(ColdMotionSvg::delay_ms) }
    /// Arbitrary non-numeric `delay-[...]` string (CSS-only metadata; numeric ms/s delays
    /// execute in `IssBox` live transitions).
    #[inline] pub fn transition_delay_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::DelayCustom)) }
    #[inline] pub fn transition_timing(&self) -> Option<TransitionTiming> { self.cold_motion().and_then(ColdMotionSvg::timing) }
    #[inline] pub fn transition_bezier(&self) -> Option<[f32; 4]> { self.cold_motion().and_then(ColdMotionSvg::timing_bezier) }
    #[inline] pub fn transition_steps(&self) -> Option<(u16, StepPosition)> { self.cold_motion().and_then(ColdMotionSvg::timing_steps) }
    #[inline] pub fn transition_timing_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::EaseCustom)) }
    #[inline] pub fn animation(&self) -> Option<AnimationPreset> { self.cold_motion().and_then(ColdMotionSvg::animation) }
    /// Arbitrary `animate-[...]` custom keyframe string (CSS-only metadata; built-in
    /// `animate-spin`, `animate-ping`, `animate-pulse`, and `animate-bounce` execute live).
    #[inline] pub fn animation_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::AnimationCustom)) }

    // Section 14: SVG (#181..#183)
    #[inline] pub fn svg_fill(&self) -> Option<SvgPaint> { self.cold_motion().and_then(ColdMotionSvg::fill) }
    #[inline] pub fn svg_stroke(&self) -> Option<SvgPaint> { self.cold_motion().and_then(ColdMotionSvg::stroke) }
    #[inline] pub fn svg_stroke_width(&self) -> Option<f32> { self.cold_motion().and_then(ColdMotionSvg::stroke_width) }
    #[inline] pub fn svg_stroke_width_is_px(&self) -> bool { self.cold_motion().is_some_and(ColdMotionSvg::stroke_width_is_px) }

    // Section 15: Accessibility (#184 + sr-only / not-sr-only)
    #[inline] pub fn forced_color_adjust(&self) -> Option<ForcedColorAdjust> { self.cold_motion().and_then(ColdMotionSvg::forced_color_adjust) }
    #[inline] pub fn sr_only_opt(&self) -> Option<bool> { self.cold_motion().and_then(ColdMotionSvg::sr_only_opt) }
    #[inline] pub fn is_sr_only(&self) -> bool { self.cold_motion().is_some_and(ColdMotionSvg::is_sr_only) }
    #[inline] pub fn is_not_sr_only(&self) -> bool { self.cold_motion().is_some_and(ColdMotionSvg::is_not_sr_only) }

    // Section 13: Interactivity (#161..#180)
    #[inline] pub fn accent_color(&self) -> Option<AccentColor> { self.cold_interactivity().and_then(ColdInteractivity::accent_color) }
    /// Fallback arbitrary `accent-[...]` CSS string (CSS-only metadata; parsed colors and
    /// `accent-current` execute on controls).
    #[inline] pub fn accent_color_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::AccentColorCustom)) }
    #[inline] pub fn appearance(&self) -> Option<Appearance> { self.cold_interactivity().and_then(ColdInteractivity::appearance) }
    #[inline] pub fn caret_color(&self) -> Option<CaretColor> { self.cold_interactivity().and_then(ColdInteractivity::caret_color) }
    /// Fallback arbitrary `caret-[...]` CSS string (CSS-only metadata; parsed colors execute on
    /// `TextInput`).
    #[inline] pub fn caret_color_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::CaretColorCustom)) }
    #[inline] pub fn color_scheme(&self) -> Option<ColorScheme> { self.cold_interactivity().and_then(ColdInteractivity::color_scheme) }
    #[inline] pub fn cursor(&self) -> Option<Cursor> { self.cold_interactivity().and_then(ColdInteractivity::cursor) }
    #[inline] pub fn cursor_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::CursorCustom)) }
    #[inline] pub fn field_sizing(&self) -> Option<FieldSizing> { self.cold_interactivity().and_then(ColdInteractivity::field_sizing) }
    #[inline] pub fn pointer_events(&self) -> Option<PointerEvents> { self.cold_interactivity().and_then(ColdInteractivity::pointer_events) }
    #[inline] pub fn resize(&self) -> Option<Resize> { self.cold_interactivity().and_then(ColdInteractivity::resize) }
    #[inline] pub fn scroll_behavior(&self) -> Option<ScrollBehavior> { self.cold_interactivity().and_then(ColdInteractivity::scroll_behavior) }
    #[inline] pub fn scrollbar_thumb(&self) -> Option<ScrollbarColorPart> { self.cold_interactivity().and_then(ColdInteractivity::scrollbar_thumb) }
    #[inline] pub fn scrollbar_track(&self) -> Option<ScrollbarColorPart> { self.cold_interactivity().and_then(ColdInteractivity::scrollbar_track) }
    /// Fallback arbitrary `scrollbar-[...]` CSS string (CSS-only metadata; parsed thumb/track
    /// colors execute on `Scrollable`).
    #[inline] pub fn scrollbar_color_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::ScrollbarColorCustom)) }
    #[inline] pub fn scrollbar_width(&self) -> Option<ScrollbarWidth> { self.cold_interactivity().and_then(ColdInteractivity::scrollbar_width) }
    #[inline] pub fn scrollbar_gutter(&self) -> Option<ScrollbarGutter> { self.cold_interactivity().and_then(ColdInteractivity::scrollbar_gutter) }
    #[inline] pub fn scroll_margin(&self) -> [Option<f32>; 4] {
        self.cold_interactivity().map_or([None; 4], ColdInteractivity::scroll_margin_px)
    }
    #[inline] pub fn scroll_padding(&self) -> [Option<f32>; 4] {
        self.cold_interactivity().map_or([None; 4], ColdInteractivity::scroll_padding_px)
    }
    #[inline] pub fn scroll_snap_align(&self) -> Option<ScrollSnapAlign> { self.cold_interactivity().and_then(ColdInteractivity::scroll_snap_align) }
    #[inline] pub fn scroll_snap_stop(&self) -> Option<ScrollSnapStop> { self.cold_interactivity().and_then(ColdInteractivity::scroll_snap_stop) }
    #[inline] pub fn scroll_snap_type(&self) -> Option<ScrollSnapType> { self.cold_interactivity().and_then(ColdInteractivity::scroll_snap_type) }
    #[inline] pub fn scroll_snap_strictness(&self) -> Option<ScrollSnapStrictness> { self.cold_interactivity().and_then(ColdInteractivity::scroll_snap_strictness) }
    #[inline] pub fn touch_action(&self) -> TouchAction { self.cold_interactivity().map_or(TouchAction::EMPTY, ColdInteractivity::touch_action) }
    #[inline] pub fn user_select(&self) -> Option<UserSelect> { self.cold_interactivity().and_then(ColdInteractivity::user_select) }
    #[inline] pub fn will_change(&self) -> Option<WillChange> { self.cold_interactivity().and_then(ColdInteractivity::will_change) }
    /// Fallback arbitrary `will-change-[...]` CSS string (CSS-only metadata; built-in
    /// `will-change-transform` / `will-change-contents` / `will-change-scroll` pin GPU textures).
    #[inline] pub fn will_change_custom(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::WillChangeCustom)) }
    /// Scoped CSS custom property declarations (`[--side-w:216px]`, `dark:[--pass:...]`) emitted
    /// on this node for same-node evaluation and descendant `IssTheme` inheritance.
    #[inline] pub fn custom_vars(&self) -> Option<&str> { self.text_strings().and_then(|s| s.get(TextStrSlot::CustomVars)) }
}

impl IssStyle {
    #[inline]
    pub fn has_variants(&self) -> bool {
        self.decls.has_conditional_decls()
            || self.decls.has_base_important_decls()
            || self.decls.has_theme_bindings()
            || !self.decls.markers().is_empty()
    }

    // Convenience forwarding accessors delegating to `StyleRef` (using `get_*` where a fluent builder shares the name)
    #[inline] pub fn pad_top(&self) -> Option<f32> { self.as_style_ref().pad_top() }
    #[inline] pub fn pad_right(&self) -> Option<f32> { self.as_style_ref().pad_right() }
    #[inline] pub fn pad_bottom(&self) -> Option<f32> { self.as_style_ref().pad_bottom() }
    #[inline] pub fn pad_left(&self) -> Option<f32> { self.as_style_ref().pad_left() }
    #[inline] pub fn margin_top(&self) -> Option<f32> { self.as_style_ref().margin_top() }
    #[inline] pub fn margin_right(&self) -> Option<f32> { self.as_style_ref().margin_right() }
    #[inline] pub fn margin_bottom(&self) -> Option<f32> { self.as_style_ref().margin_bottom() }
    #[inline] pub fn margin_left(&self) -> Option<f32> { self.as_style_ref().margin_left() }
    #[inline] pub fn margin_auto_mask(&self) -> u8 { self.as_style_ref().margin_auto_mask() }
    #[inline] pub fn margin_x_auto(&self) -> bool { self.as_style_ref().margin_x_auto() }
    #[inline] pub fn margin_y_auto(&self) -> bool { self.as_style_ref().margin_y_auto() }
    #[inline] pub fn get_space_x(&self) -> Option<f32> { self.as_style_ref().space_x() }
    #[inline] pub fn get_space_y(&self) -> Option<f32> { self.as_style_ref().space_y() }
    #[inline] pub fn get_gap_x(&self) -> Option<f32> { self.as_style_ref().gap_x() }
    #[inline] pub fn get_gap_y(&self) -> Option<f32> { self.as_style_ref().gap_y() }
    #[inline] pub fn width(&self) -> Option<IssLength> { self.as_style_ref().width() }
    #[inline] pub fn height(&self) -> Option<IssLength> { self.as_style_ref().height() }
    #[inline] pub fn min_width(&self) -> Option<IssLength> { self.as_style_ref().min_width() }
    #[inline] pub fn max_width(&self) -> Option<IssLength> { self.as_style_ref().max_width() }
    #[inline] pub fn min_height(&self) -> Option<IssLength> { self.as_style_ref().min_height() }
    #[inline] pub fn max_height(&self) -> Option<IssLength> { self.as_style_ref().max_height() }
    #[inline] pub fn get_inline_size(&self) -> Option<IssLength> { self.as_style_ref().inline_size() }
    #[inline] pub fn get_min_inline_size(&self) -> Option<IssLength> { self.as_style_ref().min_inline_size() }
    #[inline] pub fn get_max_inline_size(&self) -> Option<IssLength> { self.as_style_ref().max_inline_size() }
    #[inline] pub fn get_block_size(&self) -> Option<IssLength> { self.as_style_ref().block_size() }
    #[inline] pub fn get_min_block_size(&self) -> Option<IssLength> { self.as_style_ref().min_block_size() }
    #[inline] pub fn get_max_block_size(&self) -> Option<IssLength> { self.as_style_ref().max_block_size() }
    #[inline] pub fn effective_width(&self) -> Option<IssLength> { self.as_style_ref().effective_width() }
    #[inline] pub fn effective_height(&self) -> Option<IssLength> { self.as_style_ref().effective_height() }
    #[inline] pub fn get_aspect_ratio(&self) -> Option<AspectRatio> { self.as_style_ref().aspect_ratio() }
    #[inline] pub fn get_columns(&self) -> Option<Columns> { self.as_style_ref().columns() }
    #[inline] pub fn box_sizing(&self) -> Option<BoxSizing> { self.as_style_ref().box_sizing() }
    #[inline] pub fn display(&self) -> Option<Display> { self.as_style_ref().display() }
    #[inline] pub fn visibility(&self) -> Option<Visibility> { self.as_style_ref().visibility() }
    #[inline] pub fn isolation(&self) -> Option<Isolation> { self.as_style_ref().isolation() }
    #[inline] pub fn container_type(&self) -> ContainerType { self.as_style_ref().container_type() }
    #[inline]
    pub fn container_name(&self) -> Option<&str> {
        if self.container_type() != ContainerType::InlineSize {
            return None;
        }
        if let Some(name) = self
            .typo
            .strings_ref()
            .and_then(|s| s.get(TextStrSlot::ContainerName))
        {
            return Some(name);
        }
        if self
            .cold
            .as_ref()
            .is_some_and(|c| c.container_type_override() != ContainerType::None)
        {
            return None;
        }
        self.decls.markers().container_name_opt()
    }
    #[inline] pub fn is_query_container(&self) -> bool { self.as_style_ref().is_query_container() }
    #[inline] pub fn has_unresolved_dark(&self) -> bool { self.as_style_ref().has_unresolved_dark() }
    #[inline] pub fn has_container_query_variants(&self) -> bool { self.as_style_ref().has_container_query_variants() }
    #[inline] pub fn display_flex(&self) -> bool { self.as_style_ref().display_flex() }
    #[inline] pub fn flex_direction(&self) -> Option<FlexDirection> { self.as_style_ref().flex_direction() }
    #[inline] pub fn flex_basis(&self) -> Option<IssLength> { self.as_style_ref().flex_basis() }
    #[inline] pub fn flex_grow(&self) -> Option<f32> { self.as_style_ref().flex_grow() }
    #[inline] pub fn flex_shrink(&self) -> Option<f32> { self.as_style_ref().flex_shrink() }
    #[inline] pub fn display_grid(&self) -> bool { self.as_style_ref().display_grid() }
    #[inline] pub fn grid_template_columns(&self) -> Option<GridTemplate> { self.as_style_ref().grid_template_columns() }
    #[inline] pub fn align_items(&self) -> Option<AlignItems> { self.as_style_ref().align_items() }
    #[inline] pub fn justify_content(&self) -> Option<JustifyContent> { self.as_style_ref().justify_content() }
    #[inline] pub fn overflow_x(&self) -> Option<Overflow> { self.as_style_ref().overflow_x() }
    #[inline] pub fn overflow_y(&self) -> Option<Overflow> { self.as_style_ref().overflow_y() }
    #[inline] pub fn position(&self) -> Option<Position> { self.as_style_ref().position() }
    #[inline] pub fn pos_top(&self) -> Option<IssOffset> { self.as_style_ref().pos_top() }
    #[inline] pub fn pos_right(&self) -> Option<IssOffset> { self.as_style_ref().pos_right() }
    #[inline] pub fn pos_bottom(&self) -> Option<IssOffset> { self.as_style_ref().pos_bottom() }
    #[inline] pub fn pos_left(&self) -> Option<IssOffset> { self.as_style_ref().pos_left() }
    #[inline] pub fn z_index(&self) -> Option<ZIndex> { self.as_style_ref().z_index() }
    #[inline] pub fn get_bg(&self) -> Option<IssColor> { self.as_style_ref().bg() }
    #[inline] pub fn get_opacity(&self) -> Option<f32> { self.as_style_ref().opacity() }
    #[inline] pub fn get_border_color(&self) -> Option<IssColor> { self.as_style_ref().border_color() }
    #[inline] pub fn border_radius(&self) -> Option<AuthoredCorners> { self.as_style_ref().border_radius() }
    #[inline] pub fn ring_width(&self) -> Option<f32> { self.as_style_ref().ring_width() }
    #[inline] pub fn get_ring_color(&self) -> Option<IssColor> { self.as_style_ref().ring_color() }
    #[inline] pub fn get_divide_x(&self) -> Option<f32> { self.as_style_ref().divide_x() }
    #[inline] pub fn get_divide_y(&self) -> Option<f32> { self.as_style_ref().divide_y() }
    #[inline] pub fn get_divide_color(&self) -> Option<IssColor> { self.as_style_ref().divide_color() }
    #[inline] pub fn font_size(&self) -> Option<f32> { self.as_style_ref().font_size() }
    #[inline] pub fn resolved_line_height(&self) -> Option<LineHeight> { self.as_style_ref().resolved_line_height() }
    #[inline] pub fn font_weight(&self) -> Option<FontWeight> { self.as_style_ref().font_weight() }
    #[inline] pub fn font_family(&self) -> Option<FontFamily> { self.as_style_ref().font_family() }
    #[inline] pub fn get_font_family_custom(&self) -> Option<&str> { self.typo.strings_ref().and_then(|s| s.get(TextStrSlot::FontFamilyCustom)) }
    #[inline] pub fn get_font_feature_settings(&self) -> Option<&str> { self.typo.strings_ref().and_then(|s| s.get(TextStrSlot::FontFeatureSettings)) }
    #[inline] pub fn get_list_style_type_custom(&self) -> Option<&str> { self.typo.strings_ref().and_then(|s| s.get(TextStrSlot::ListStyleTypeCustom)) }
    #[inline] pub fn get_list_style_image_custom(&self) -> Option<&str> { self.typo.strings_ref().and_then(|s| s.get(TextStrSlot::ListStyleImage)) }
    #[inline] pub fn get_content_str(&self) -> Option<&str> {
        if matches!(self.as_style_ref().content_value(), Some(ContentValue::Text)) {
            Some(self.typo.strings_ref().and_then(|s| s.get(TextStrSlot::Content)).unwrap_or(""))
        } else {
            None
        }
    }
    #[inline] pub fn get_font_style(&self) -> Option<FontStyle> { self.as_style_ref().font_style() }
    #[inline] pub fn get_font_smoothing(&self) -> Option<FontSmoothing> { self.as_style_ref().font_smoothing() }
    #[inline] pub fn get_font_stretch(&self) -> Option<FontStretch> { self.as_style_ref().font_stretch() }
    #[inline] pub fn get_font_variant_numeric(&self) -> FontVariantNumeric { self.as_style_ref().font_variant_numeric() }
    #[inline] pub fn get_letter_spacing(&self) -> Option<LetterSpacing> { self.as_style_ref().letter_spacing() }
    #[inline] pub fn get_line_clamp(&self) -> Option<LineClamp> { self.as_style_ref().line_clamp() }
    #[inline] pub fn get_list_style_type(&self) -> Option<ListStyleType> { self.as_style_ref().list_style_type() }
    #[inline] pub fn get_list_style_position(&self) -> Option<ListStylePosition> { self.as_style_ref().list_style_position() }
    #[inline] pub fn get_list_style_image(&self) -> Option<ListStyleImage> { self.as_style_ref().list_style_image() }
    #[inline] pub fn get_text_color(&self) -> Option<IssColor> { self.as_style_ref().text_color() }
    #[inline] pub fn text_align(&self) -> Option<TextAlign> { self.as_style_ref().text_align() }
    #[inline] pub fn get_decoration_line(&self) -> TextDecorationLine { self.as_style_ref().decoration_line() }
    #[inline] pub fn get_decoration_color(&self) -> Option<DecorationColor> { self.as_style_ref().decoration_color() }
    #[inline] pub fn get_decoration_style(&self) -> Option<TextDecorationStyle> { self.as_style_ref().decoration_style() }
    #[inline] pub fn get_decoration_thickness(&self) -> Option<TextDecorationThickness> { self.as_style_ref().decoration_thickness() }
    #[inline] pub fn get_underline_offset(&self) -> Option<TextUnderlineOffset> { self.as_style_ref().underline_offset() }
    #[inline] pub fn get_text_transform(&self) -> Option<TextTransform> { self.as_style_ref().text_transform() }
    #[inline] pub fn get_text_overflow(&self) -> Option<TextOverflow> { self.as_style_ref().text_overflow() }
    #[inline] pub fn get_text_wrap(&self) -> Option<TextWrap> { self.as_style_ref().text_wrap() }
    #[inline] pub fn get_text_indent(&self) -> Option<f32> { self.as_style_ref().text_indent() }
    #[inline] pub fn get_tab_size(&self) -> Option<u8> { self.as_style_ref().tab_size() }
    #[inline] pub fn get_vertical_align(&self) -> Option<VerticalAlign> { self.as_style_ref().vertical_align() }
    #[inline] pub fn get_white_space(&self) -> Option<WhiteSpace> { self.as_style_ref().white_space() }
    #[inline] pub fn is_whitespace_nowrap(&self) -> bool { self.as_style_ref().whitespace_nowrap() }
    #[inline] pub fn is_truncate(&self) -> bool { self.as_style_ref().truncate() }
    #[inline] pub fn get_word_break(&self) -> Option<WordBreak> { self.as_style_ref().word_break() }
    #[inline] pub fn get_overflow_wrap(&self) -> Option<OverflowWrap> { self.as_style_ref().overflow_wrap() }
    #[inline] pub fn get_hyphens(&self) -> Option<Hyphens> { self.as_style_ref().hyphens() }
    #[inline] pub fn get_content_value(&self) -> Option<ContentValue> { self.as_style_ref().content_value() }
    #[inline] pub fn shadow(&self) -> Option<ShadowPreset> { self.as_style_ref().shadow() }
    #[inline] pub fn resolved_padding(&self) -> [f32; 4] { self.hot.resolved_padding() }
    #[inline] pub fn has_padding(&self) -> bool { self.hot.has_padding() }
    #[inline] pub fn resolved_margin(&self) -> [f32; 4] { self.hot.resolved_margin() }
    #[inline] pub fn has_margin(&self) -> bool { self.hot.has_margin() }
    #[inline] pub fn resolved_border_widths(&self) -> [f32; 4] { self.hot.resolved_border_widths() }
    #[inline] pub fn has_any_border_width_set(&self) -> bool { self.hot.has_any_border_width_set() }
    #[inline] pub fn has_border(&self) -> bool { self.hot.has_border() }
    #[inline] pub fn uniform_border_width(&self) -> Option<f32> { self.hot.uniform_border_width() }
    #[inline] pub fn authored_border_radius(&self) -> AuthoredCorners { self.hot.authored_border_radius() }
    #[inline] pub fn resolve_border_radius(&self, width: f32, height: f32) -> ResolvedCorners {
        self.hot.resolve_border_radius(width, height)
    }
    #[inline] pub fn has_border_radius(&self) -> bool { self.hot.has_border_radius() }
    #[inline] pub fn is_scrollable(&self) -> bool { self.hot.is_scrollable() }
    #[inline] pub fn is_clipped(&self) -> bool { self.hot.is_clipped() }
    #[inline] pub fn is_hidden(&self) -> bool { self.hot.is_hidden() }
    #[inline] pub fn is_flex_grow(&self) -> bool { self.as_style_ref().is_flex_grow() }
    #[inline] pub fn has_flex_grid_item_meta(&self) -> bool { self.as_style_ref().has_flex_grid_item_meta() }
    #[inline] pub fn state_style(&self, key: VariantKey) -> StateStyle { self.as_style_ref().state_style(key) }
    #[inline] pub fn hover_state(&self) -> StateStyle { self.as_style_ref().hover_state() }
    #[inline] pub fn active_state(&self) -> StateStyle { self.as_style_ref().active_state() }
    #[inline] pub fn focus_state(&self) -> StateStyle { self.as_style_ref().focus_state() }
    #[inline] pub fn focus_visible_state(&self) -> StateStyle { self.as_style_ref().focus_visible_state() }
    #[inline] pub fn disabled_state(&self) -> StateStyle { self.as_style_ref().disabled_state() }
    #[inline] pub fn resolved_bg(&self, state: Option<&StateStyle>) -> Option<IssColor> { self.as_style_ref().resolved_bg(state) }
    #[inline] pub fn resolved_text_color(&self, state: Option<&StateStyle>) -> Option<IssColor> { self.as_style_ref().resolved_text_color(state) }
    #[inline] pub fn resolved_border_color(&self, state: Option<&StateStyle>) -> Option<IssColor> { self.as_style_ref().resolved_border_color(state) }
    #[inline] pub fn resolved_ring_color(&self, state: Option<&StateStyle>) -> IssColor { self.as_style_ref().resolved_ring_color(state) }
    #[inline] pub fn resolved_divide_color(&self) -> IssColor { self.as_style_ref().resolved_divide_color() }
    #[inline] pub fn get_border_collapse(&self) -> Option<BorderCollapse> { self.as_style_ref().border_collapse() }
    #[inline] pub fn get_border_spacing_x(&self) -> Option<f32> { self.as_style_ref().border_spacing_x() }
    #[inline] pub fn get_border_spacing_y(&self) -> Option<f32> { self.as_style_ref().border_spacing_y() }
    #[inline] pub fn get_table_layout(&self) -> Option<TableLayout> { self.as_style_ref().table_layout() }
    #[inline] pub fn get_caption_side(&self) -> Option<CaptionSide> { self.as_style_ref().caption_side() }
    #[inline] pub fn get_backface_visibility(&self) -> Option<BackfaceVisibility> { self.as_style_ref().backface_visibility() }
    #[inline] pub fn get_perspective(&self) -> Option<f32> { self.as_style_ref().perspective() }
    #[inline] pub fn get_rotate(&self) -> Option<f32> { self.as_style_ref().rotate() }
    #[inline] pub fn get_rotate_x(&self) -> Option<f32> { self.as_style_ref().rotate_x() }
    #[inline] pub fn get_rotate_y(&self) -> Option<f32> { self.as_style_ref().rotate_y() }
    #[inline] pub fn get_rotate_z(&self) -> Option<f32> { self.as_style_ref().rotate_z() }
    #[inline] pub fn get_scale_x(&self) -> Option<f32> { self.as_style_ref().scale_x() }
    #[inline] pub fn get_scale_y(&self) -> Option<f32> { self.as_style_ref().scale_y() }
    #[inline] pub fn get_scale_z(&self) -> Option<f32> { self.as_style_ref().scale_z() }
    #[inline] pub fn get_skew_x(&self) -> Option<f32> { self.as_style_ref().skew_x() }
    #[inline] pub fn get_skew_y(&self) -> Option<f32> { self.as_style_ref().skew_y() }
    #[inline] pub fn get_transform_style(&self) -> Option<TransformStyle> { self.as_style_ref().transform_style() }
    #[inline] pub fn get_translate_x(&self) -> Option<BgCoord> { self.as_style_ref().translate_x() }
    #[inline] pub fn get_translate_y(&self) -> Option<BgCoord> { self.as_style_ref().translate_y() }
    #[inline] pub fn get_translate_z(&self) -> Option<f32> { self.as_style_ref().translate_z() }
    #[inline] pub fn get_zoom(&self) -> Option<f32> { self.as_style_ref().zoom() }
    #[inline] pub fn get_transition_property(&self) -> Option<TransitionProperty> { self.as_style_ref().transition_property() }
    #[inline] pub fn get_transition_behavior(&self) -> Option<TransitionBehavior> { self.as_style_ref().transition_behavior() }
    #[inline] pub fn get_transition_duration_ms(&self) -> Option<f32> { self.as_style_ref().transition_duration_ms() }
    #[inline] pub fn get_transition_delay_ms(&self) -> Option<f32> { self.as_style_ref().transition_delay_ms() }
    #[inline] pub fn get_transition_timing(&self) -> Option<TransitionTiming> { self.as_style_ref().transition_timing() }
    #[inline] pub fn get_transition_bezier(&self) -> Option<[f32; 4]> { self.as_style_ref().transition_bezier() }
    #[inline] pub fn get_transition_steps(&self) -> Option<(u16, StepPosition)> { self.as_style_ref().transition_steps() }
    #[inline] pub fn get_animation(&self) -> Option<AnimationPreset> { self.as_style_ref().animation() }
    #[inline] pub fn get_svg_fill(&self) -> Option<SvgPaint> { self.as_style_ref().svg_fill() }
    #[inline] pub fn get_svg_stroke(&self) -> Option<SvgPaint> { self.as_style_ref().svg_stroke() }
    #[inline] pub fn get_svg_stroke_width(&self) -> Option<f32> { self.as_style_ref().svg_stroke_width() }
    #[inline] pub fn get_forced_color_adjust(&self) -> Option<ForcedColorAdjust> { self.as_style_ref().forced_color_adjust() }
    #[inline] pub fn is_sr_only(&self) -> bool { self.as_style_ref().is_sr_only() }
    #[inline] pub fn is_not_sr_only(&self) -> bool { self.as_style_ref().is_not_sr_only() }
    #[inline] pub fn get_accent_color(&self) -> Option<AccentColor> { self.as_style_ref().accent_color() }
    #[inline] pub fn get_appearance(&self) -> Option<Appearance> { self.as_style_ref().appearance() }
    #[inline] pub fn get_caret_color(&self) -> Option<CaretColor> { self.as_style_ref().caret_color() }
    #[inline] pub fn get_color_scheme(&self) -> Option<ColorScheme> { self.as_style_ref().color_scheme() }
    #[inline] pub fn get_cursor(&self) -> Option<Cursor> { self.as_style_ref().cursor() }
    #[inline] pub fn get_field_sizing(&self) -> Option<FieldSizing> { self.as_style_ref().field_sizing() }
    #[inline] pub fn get_pointer_events(&self) -> Option<PointerEvents> { self.as_style_ref().pointer_events() }
    #[inline] pub fn get_resize(&self) -> Option<Resize> { self.as_style_ref().resize() }
    #[inline] pub fn get_scroll_behavior(&self) -> Option<ScrollBehavior> { self.as_style_ref().scroll_behavior() }
    #[inline] pub fn get_scrollbar_thumb(&self) -> Option<ScrollbarColorPart> { self.as_style_ref().scrollbar_thumb() }
    #[inline] pub fn get_scrollbar_track(&self) -> Option<ScrollbarColorPart> { self.as_style_ref().scrollbar_track() }
    #[inline] pub fn get_scrollbar_width(&self) -> Option<ScrollbarWidth> { self.as_style_ref().scrollbar_width() }
    #[inline] pub fn get_scrollbar_gutter(&self) -> Option<ScrollbarGutter> { self.as_style_ref().scrollbar_gutter() }
    #[inline] pub fn get_scroll_margin(&self) -> [Option<f32>; 4] { self.as_style_ref().scroll_margin() }
    #[inline] pub fn get_scroll_padding(&self) -> [Option<f32>; 4] { self.as_style_ref().scroll_padding() }
    #[inline] pub fn get_scroll_snap_align(&self) -> Option<ScrollSnapAlign> { self.as_style_ref().scroll_snap_align() }
    #[inline] pub fn get_scroll_snap_stop(&self) -> Option<ScrollSnapStop> { self.as_style_ref().scroll_snap_stop() }
    #[inline] pub fn get_scroll_snap_type(&self) -> Option<ScrollSnapType> { self.as_style_ref().scroll_snap_type() }
    #[inline] pub fn get_scroll_snap_strictness(&self) -> Option<ScrollSnapStrictness> { self.as_style_ref().scroll_snap_strictness() }
    #[inline] pub fn get_touch_action(&self) -> TouchAction { self.as_style_ref().touch_action() }
    #[inline] pub fn get_user_select(&self) -> Option<UserSelect> { self.as_style_ref().user_select() }
    #[inline] pub fn get_will_change(&self) -> Option<WillChange> { self.as_style_ref().will_change() }
}
