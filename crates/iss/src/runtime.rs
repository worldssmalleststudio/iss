//! Verified ISS runtime implementing Jagrit's Law ([`iss_core::schema::VerifiedRuntime`]).
//!
//! Connects all 5 zero-default consumer sink traits from `define_css_properties!` to the 5 real
//! runtime builders:
//! - [`LayoutInputBuilder`] (`LayoutStyleSink`, 71 Layout properties)
//! - [`PaintPlanBuilder`] (`PaintStyleSink`, 44 Paint properties)
//! - [`TextEnvBuilder`] (`TextStyleSink`, 35 Text properties)
//! - [`InteractionBuilder`] (`InteractionStyleSink`, 29 Interaction properties)
//! - [`AnimationRegistry`] (`AnimationStyleSink`, 6 Animation properties)
//!
//! Adding ANY new CSS property to `define_css_properties!` without implementing its real sink
//! method here fails compilation with `E0046`. This module is the sole crate location outside
//! `iss-core/src/schema.rs` permitted to construct [`ConsumerWitness`].

#![deny(
    clippy::wildcard_enum_match_arm,
    unreachable_patterns,
    unused_variables,
    dead_code
)]

use std::sync::Arc;

use iss_core::schema::{
    prop_tags, AnimationStyleSink, ConsumerWitness, Handled, InteractionStyleSink, LayoutStyleSink,
    PaintStyleSink, TextStyleSink, VerifiedRuntime,
};
use iss_core::storage::{CowStr, SmallCopyCow, SmallCow};
use iss_core::style::{
    ComputedAnimation, ComputedEffects, ComputedInteraction, ComputedLayout, ComputedStyle,
    ComputedSurface, ComputedTextReset, InheritedEnv, TextEnv,
};
use iss_core::values::{
    BackgroundStack, BorderImageRepeatSpec, BorderImageSliceSpec, BoxShadowList, ClipShape,
    CompositorHint, EasingSpec, FilterChain, FontFamilyEntry, FontFeatureTag, MaskStack,
    PaintImage, ResolvedAnimationSpec, ResolvedBorderImage, ResolvedBorderImageOutset,
    ResolvedBorderImageWidth, ResolvedContent, ResolvedCornerRadius, ResolvedCursor,
    ResolvedGridTemplate, ResolvedGridTrack, ResolvedImageSource, ResolvedLength,
    ResolvedLineHeight, ResolvedListStyleType, ResolvedOffset, ResolvedOutline, ResolvedRing,
    ResolvedScrollbarColors, ResolvedSize, ResolvedTransitionTarget, TransformList,
};
use iss_core::{
    AlignContent, AlignItems, AlignSelf, Appearance, AspectRatio, BackfaceVisibility,
    BorderCollapse, BorderStyle, BoxDecorationBreak, BoxSizing, BreakEdge, BreakInside,
    CaptionSide, Clear, ColorScheme, Columns, ContainerType, Display, FieldSizing, FlexDirection,
    FlexWrap, Float, FontSmoothing, FontStretch, FontStyle, FontVariantNumeric, FontWeight,
    ForcedColorAdjust, GridAutoFlow, GridLine, Hyphens, Isolation, IssColor, IssDirection,
    JustifyContent, JustifyItems, JustifySelf, LineClamp, ListStylePosition, MixBlendMode,
    ObjectFit, ObjectPosition, OutlineStyle, Overflow, OverflowWrap, OverscrollBehavior,
    PointerEvents, Position, Resize, ScrollBehavior, ScrollSnapAlign, ScrollSnapStop,
    ScrollSnapStrictness, ScrollSnapType, ScrollbarGutter, ScrollbarWidth, SvgPaint, TableLayout,
    TextAlign, TextDecorationLine, TextDecorationSkipInk, TextDecorationStyle,
    TextDecorationThickness, TextOverflow, TextTransform, TextUnderlineOffset, TextWrap, TouchAction, TransformStyle, TransitionBehavior,
    UserSelect, VerticalAlign, Visibility, WhiteSpace, WordBreak, ZIndex,
};

/// Sole runtime witness constructor permitted outside `iss-core/src/schema.rs`.
#[inline]
const fn runtime_witness() -> ConsumerWitness {
    ConsumerWitness::__iss_internal_builder_seal()
}

/// Real Layout consumer builder consuming all 71 Layout CSS properties.
#[derive(Debug, Default, Clone)]
pub struct LayoutInputBuilder {
    pub layout: ComputedLayout,
}

impl LayoutStyleSink for LayoutInputBuilder {
    fn display(&mut self, v: &Display) -> Handled<prop_tags::Display> {
        self.layout.display = *v;
        Handled::prove(runtime_witness())
    }
    fn box_sizing(&mut self, v: &BoxSizing) -> Handled<prop_tags::BoxSizing> {
        self.layout.box_sizing = *v;
        Handled::prove(runtime_witness())
    }
    fn position(&mut self, v: &Position) -> Handled<prop_tags::Position> {
        self.layout.position = *v;
        Handled::prove(runtime_witness())
    }
    fn inset_top(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::InsetTop> {
        self.layout.inset.top = v.clone();
        Handled::prove(runtime_witness())
    }
    fn inset_right(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::InsetRight> {
        self.layout.inset.right = v.clone();
        Handled::prove(runtime_witness())
    }
    fn inset_bottom(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::InsetBottom> {
        self.layout.inset.bottom = v.clone();
        Handled::prove(runtime_witness())
    }
    fn inset_left(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::InsetLeft> {
        self.layout.inset.left = v.clone();
        Handled::prove(runtime_witness())
    }
    fn z_index(&mut self, v: &ZIndex) -> Handled<prop_tags::ZIndex> {
        self.layout.z_index = *v;
        Handled::prove(runtime_witness())
    }
    fn padding_top(&mut self, v: &ResolvedLength) -> Handled<prop_tags::PaddingTop> {
        self.layout.padding.top = v.clone();
        Handled::prove(runtime_witness())
    }
    fn padding_right(&mut self, v: &ResolvedLength) -> Handled<prop_tags::PaddingRight> {
        self.layout.padding.right = v.clone();
        Handled::prove(runtime_witness())
    }
    fn padding_bottom(&mut self, v: &ResolvedLength) -> Handled<prop_tags::PaddingBottom> {
        self.layout.padding.bottom = v.clone();
        Handled::prove(runtime_witness())
    }
    fn padding_left(&mut self, v: &ResolvedLength) -> Handled<prop_tags::PaddingLeft> {
        self.layout.padding.left = v.clone();
        Handled::prove(runtime_witness())
    }
    fn margin_top(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::MarginTop> {
        self.layout.margin.top = v.clone();
        Handled::prove(runtime_witness())
    }
    fn margin_right(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::MarginRight> {
        self.layout.margin.right = v.clone();
        Handled::prove(runtime_witness())
    }
    fn margin_bottom(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::MarginBottom> {
        self.layout.margin.bottom = v.clone();
        Handled::prove(runtime_witness())
    }
    fn margin_left(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::MarginLeft> {
        self.layout.margin.left = v.clone();
        Handled::prove(runtime_witness())
    }
    fn space_x(&mut self, v: &ResolvedLength) -> Handled<prop_tags::SpaceX> {
        self.layout.space_x = v.clone();
        Handled::prove(runtime_witness())
    }
    fn space_y(&mut self, v: &ResolvedLength) -> Handled<prop_tags::SpaceY> {
        self.layout.space_y = v.clone();
        Handled::prove(runtime_witness())
    }
    fn space_x_reverse(&mut self, v: &bool) -> Handled<prop_tags::SpaceXReverse> {
        self.layout.space_x_reverse = *v;
        Handled::prove(runtime_witness())
    }
    fn space_y_reverse(&mut self, v: &bool) -> Handled<prop_tags::SpaceYReverse> {
        self.layout.space_y_reverse = *v;
        Handled::prove(runtime_witness())
    }
    fn width(&mut self, v: &ResolvedSize) -> Handled<prop_tags::Width> {
        self.layout.width = v.clone();
        Handled::prove(runtime_witness())
    }
    fn height(&mut self, v: &ResolvedSize) -> Handled<prop_tags::Height> {
        self.layout.height = v.clone();
        Handled::prove(runtime_witness())
    }
    fn min_width(&mut self, v: &ResolvedSize) -> Handled<prop_tags::MinWidth> {
        self.layout.min_width = v.clone();
        Handled::prove(runtime_witness())
    }
    fn max_width(&mut self, v: &ResolvedSize) -> Handled<prop_tags::MaxWidth> {
        self.layout.max_width = v.clone();
        Handled::prove(runtime_witness())
    }
    fn min_height(&mut self, v: &ResolvedSize) -> Handled<prop_tags::MinHeight> {
        self.layout.min_height = v.clone();
        Handled::prove(runtime_witness())
    }
    fn max_height(&mut self, v: &ResolvedSize) -> Handled<prop_tags::MaxHeight> {
        self.layout.max_height = v.clone();
        Handled::prove(runtime_witness())
    }
    fn aspect_ratio(&mut self, v: &AspectRatio) -> Handled<prop_tags::AspectRatio> {
        self.layout.aspect_ratio = *v;
        Handled::prove(runtime_witness())
    }
    fn gap_x(&mut self, v: &ResolvedLength) -> Handled<prop_tags::GapX> {
        self.layout.gap_x = v.clone();
        Handled::prove(runtime_witness())
    }
    fn gap_y(&mut self, v: &ResolvedLength) -> Handled<prop_tags::GapY> {
        self.layout.gap_y = v.clone();
        Handled::prove(runtime_witness())
    }
    fn flex_direction(&mut self, v: &FlexDirection) -> Handled<prop_tags::FlexDirection> {
        self.layout.flex_direction = *v;
        Handled::prove(runtime_witness())
    }
    fn flex_wrap(&mut self, v: &FlexWrap) -> Handled<prop_tags::FlexWrap> {
        self.layout.flex_wrap = *v;
        Handled::prove(runtime_witness())
    }
    fn flex_basis(&mut self, v: &ResolvedSize) -> Handled<prop_tags::FlexBasis> {
        self.layout.flex_basis = v.clone();
        Handled::prove(runtime_witness())
    }
    fn flex_grow(&mut self, v: &f32) -> Handled<prop_tags::FlexGrow> {
        self.layout.flex_grow = *v;
        Handled::prove(runtime_witness())
    }
    fn flex_shrink(&mut self, v: &f32) -> Handled<prop_tags::FlexShrink> {
        self.layout.flex_shrink = *v;
        Handled::prove(runtime_witness())
    }
    fn order(&mut self, v: &i32) -> Handled<prop_tags::Order> {
        self.layout.order = *v;
        Handled::prove(runtime_witness())
    }
    fn grid_template_columns(
        &mut self,
        v: &ResolvedGridTemplate,
    ) -> Handled<prop_tags::GridTemplateColumns> {
        self.layout.grid_template_columns = v.clone();
        Handled::prove(runtime_witness())
    }
    fn grid_template_rows(
        &mut self,
        v: &ResolvedGridTemplate,
    ) -> Handled<prop_tags::GridTemplateRows> {
        self.layout.grid_template_rows = v.clone();
        Handled::prove(runtime_witness())
    }
    fn grid_column_start(&mut self, v: &GridLine) -> Handled<prop_tags::GridColumnStart> {
        self.layout.grid_column_start = *v;
        Handled::prove(runtime_witness())
    }
    fn grid_column_end(&mut self, v: &GridLine) -> Handled<prop_tags::GridColumnEnd> {
        self.layout.grid_column_end = *v;
        Handled::prove(runtime_witness())
    }
    fn grid_row_start(&mut self, v: &GridLine) -> Handled<prop_tags::GridRowStart> {
        self.layout.grid_row_start = *v;
        Handled::prove(runtime_witness())
    }
    fn grid_row_end(&mut self, v: &GridLine) -> Handled<prop_tags::GridRowEnd> {
        self.layout.grid_row_end = *v;
        Handled::prove(runtime_witness())
    }
    fn grid_auto_flow(&mut self, v: &GridAutoFlow) -> Handled<prop_tags::GridAutoFlow> {
        self.layout.grid_auto_flow = *v;
        Handled::prove(runtime_witness())
    }
    fn grid_auto_columns(&mut self, v: &ResolvedGridTrack) -> Handled<prop_tags::GridAutoColumns> {
        self.layout.grid_auto_columns = v.clone();
        Handled::prove(runtime_witness())
    }
    fn grid_auto_rows(&mut self, v: &ResolvedGridTrack) -> Handled<prop_tags::GridAutoRows> {
        self.layout.grid_auto_rows = v.clone();
        Handled::prove(runtime_witness())
    }
    fn justify_content(&mut self, v: &JustifyContent) -> Handled<prop_tags::JustifyContent> {
        self.layout.justify_content = *v;
        Handled::prove(runtime_witness())
    }
    fn justify_items(&mut self, v: &JustifyItems) -> Handled<prop_tags::JustifyItems> {
        self.layout.justify_items = *v;
        Handled::prove(runtime_witness())
    }
    fn justify_self(&mut self, v: &JustifySelf) -> Handled<prop_tags::JustifySelf> {
        self.layout.justify_self = *v;
        Handled::prove(runtime_witness())
    }
    fn align_content(&mut self, v: &AlignContent) -> Handled<prop_tags::AlignContent> {
        self.layout.align_content = *v;
        Handled::prove(runtime_witness())
    }
    fn align_items(&mut self, v: &AlignItems) -> Handled<prop_tags::AlignItems> {
        self.layout.align_items = *v;
        Handled::prove(runtime_witness())
    }
    fn align_self(&mut self, v: &AlignSelf) -> Handled<prop_tags::AlignSelf> {
        self.layout.align_self = *v;
        Handled::prove(runtime_witness())
    }
    fn overflow_x(&mut self, v: &Overflow) -> Handled<prop_tags::OverflowX> {
        self.layout.overflow_x = *v;
        Handled::prove(runtime_witness())
    }
    fn overflow_y(&mut self, v: &Overflow) -> Handled<prop_tags::OverflowY> {
        self.layout.overflow_y = *v;
        Handled::prove(runtime_witness())
    }
    fn overflow_clip_margin(
        &mut self,
        v: &ResolvedLength,
    ) -> Handled<prop_tags::OverflowClipMargin> {
        self.layout.overflow_clip_margin = v.clone();
        Handled::prove(runtime_witness())
    }
    fn overscroll_x(&mut self, v: &OverscrollBehavior) -> Handled<prop_tags::OverscrollX> {
        self.layout.overscroll_x = *v;
        Handled::prove(runtime_witness())
    }
    fn overscroll_y(&mut self, v: &OverscrollBehavior) -> Handled<prop_tags::OverscrollY> {
        self.layout.overscroll_y = *v;
        Handled::prove(runtime_witness())
    }
    fn float(&mut self, v: &Float) -> Handled<prop_tags::Float> {
        self.layout.float = *v;
        Handled::prove(runtime_witness())
    }
    fn clear(&mut self, v: &Clear) -> Handled<prop_tags::Clear> {
        self.layout.clear = *v;
        Handled::prove(runtime_witness())
    }
    fn object_fit(&mut self, v: &ObjectFit) -> Handled<prop_tags::ObjectFit> {
        self.layout.object_fit = *v;
        Handled::prove(runtime_witness())
    }
    fn object_position(&mut self, v: &ObjectPosition) -> Handled<prop_tags::ObjectPosition> {
        self.layout.object_position = *v;
        Handled::prove(runtime_witness())
    }
    fn columns(&mut self, v: &Columns) -> Handled<prop_tags::Columns> {
        self.layout.columns = *v;
        Handled::prove(runtime_witness())
    }
    fn break_before(&mut self, v: &BreakEdge) -> Handled<prop_tags::BreakBefore> {
        self.layout.break_before = *v;
        Handled::prove(runtime_witness())
    }
    fn break_after(&mut self, v: &BreakEdge) -> Handled<prop_tags::BreakAfter> {
        self.layout.break_after = *v;
        Handled::prove(runtime_witness())
    }
    fn break_inside(&mut self, v: &BreakInside) -> Handled<prop_tags::BreakInside> {
        self.layout.break_inside = *v;
        Handled::prove(runtime_witness())
    }
    fn box_decoration_break(
        &mut self,
        v: &BoxDecorationBreak,
    ) -> Handled<prop_tags::BoxDecorationBreak> {
        self.layout.box_decoration_break = *v;
        Handled::prove(runtime_witness())
    }
    fn border_collapse(&mut self, v: &BorderCollapse) -> Handled<prop_tags::BorderCollapse> {
        self.layout.border_collapse = *v;
        Handled::prove(runtime_witness())
    }
    fn border_spacing_x(&mut self, v: &ResolvedLength) -> Handled<prop_tags::BorderSpacingX> {
        self.layout.border_spacing_x = v.clone();
        Handled::prove(runtime_witness())
    }
    fn border_spacing_y(&mut self, v: &ResolvedLength) -> Handled<prop_tags::BorderSpacingY> {
        self.layout.border_spacing_y = v.clone();
        Handled::prove(runtime_witness())
    }
    fn table_layout(&mut self, v: &TableLayout) -> Handled<prop_tags::TableLayout> {
        self.layout.table_layout = *v;
        Handled::prove(runtime_witness())
    }
    fn caption_side(&mut self, v: &CaptionSide) -> Handled<prop_tags::CaptionSide> {
        self.layout.caption_side = *v;
        Handled::prove(runtime_witness())
    }
    fn container_type(&mut self, v: &ContainerType) -> Handled<prop_tags::ContainerType> {
        self.layout.container_type = *v;
        Handled::prove(runtime_witness())
    }
    fn container_name(&mut self, v: &Option<CowStr>) -> Handled<prop_tags::ContainerName> {
        self.layout.container_name = v.clone();
        Handled::prove(runtime_witness())
    }
    fn zoom(&mut self, v: &f32) -> Handled<prop_tags::Zoom> {
        self.layout.zoom = *v;
        Handled::prove(runtime_witness())
    }
}

/// Real Paint consumer builder consuming all 44 Paint CSS properties into Surface + Effects inputs.
#[derive(Debug, Clone)]
pub struct PaintPlanBuilder {
    pub surface: ComputedSurface,
    pub effects: ComputedEffects,
}

impl Default for PaintPlanBuilder {
    fn default() -> Self {
        Self {
            surface: ComputedSurface::initial(IssColor::BLACK),
            effects: ComputedEffects::default(),
        }
    }
}

impl PaintStyleSink for PaintPlanBuilder {
    fn background_color(&mut self, v: &Option<IssColor>) -> Handled<prop_tags::BackgroundColor> {
        self.surface.background_color = *v;
        Handled::prove(runtime_witness())
    }
    fn background_image(&mut self, v: &BackgroundStack) -> Handled<prop_tags::BackgroundImage> {
        self.surface.background_layers = v.clone();
        Handled::prove(runtime_witness())
    }
    fn background_clip(&mut self, v: &iss_core::BgClip) -> Handled<prop_tags::BackgroundClip> {
        self.surface.background_clip = *v;
        Handled::prove(runtime_witness())
    }
    fn border_top_width(&mut self, v: &f32) -> Handled<prop_tags::BorderTopWidth> {
        self.surface.border_widths.top = *v;
        Handled::prove(runtime_witness())
    }
    fn border_right_width(&mut self, v: &f32) -> Handled<prop_tags::BorderRightWidth> {
        self.surface.border_widths.right = *v;
        Handled::prove(runtime_witness())
    }
    fn border_bottom_width(&mut self, v: &f32) -> Handled<prop_tags::BorderBottomWidth> {
        self.surface.border_widths.bottom = *v;
        Handled::prove(runtime_witness())
    }
    fn border_left_width(&mut self, v: &f32) -> Handled<prop_tags::BorderLeftWidth> {
        self.surface.border_widths.left = *v;
        Handled::prove(runtime_witness())
    }
    fn border_top_color(&mut self, v: &IssColor) -> Handled<prop_tags::BorderTopColor> {
        self.surface.border_colors.top = *v;
        Handled::prove(runtime_witness())
    }
    fn border_right_color(&mut self, v: &IssColor) -> Handled<prop_tags::BorderRightColor> {
        self.surface.border_colors.right = *v;
        Handled::prove(runtime_witness())
    }
    fn border_bottom_color(&mut self, v: &IssColor) -> Handled<prop_tags::BorderBottomColor> {
        self.surface.border_colors.bottom = *v;
        Handled::prove(runtime_witness())
    }
    fn border_left_color(&mut self, v: &IssColor) -> Handled<prop_tags::BorderLeftColor> {
        self.surface.border_colors.left = *v;
        Handled::prove(runtime_witness())
    }
    fn border_style(&mut self, v: &BorderStyle) -> Handled<prop_tags::BorderStyle> {
        self.surface.border_style = *v;
        Handled::prove(runtime_witness())
    }
    fn border_top_left_radius(
        &mut self,
        v: &ResolvedCornerRadius,
    ) -> Handled<prop_tags::BorderTopLeftRadius> {
        self.surface.border_radius.top_left = v.clone();
        Handled::prove(runtime_witness())
    }
    fn border_top_right_radius(
        &mut self,
        v: &ResolvedCornerRadius,
    ) -> Handled<prop_tags::BorderTopRightRadius> {
        self.surface.border_radius.top_right = v.clone();
        Handled::prove(runtime_witness())
    }
    fn border_bottom_right_radius(
        &mut self,
        v: &ResolvedCornerRadius,
    ) -> Handled<prop_tags::BorderBottomRightRadius> {
        self.surface.border_radius.bottom_right = v.clone();
        Handled::prove(runtime_witness())
    }
    fn border_bottom_left_radius(
        &mut self,
        v: &ResolvedCornerRadius,
    ) -> Handled<prop_tags::BorderBottomLeftRadius> {
        self.surface.border_radius.bottom_left = v.clone();
        Handled::prove(runtime_witness())
    }
    fn border_image_source(
        &mut self,
        v: &Option<PaintImage>,
    ) -> Handled<prop_tags::BorderImageSource> {
        if v.is_some() || self.surface.border_image.is_some() {
            std::sync::Arc::make_mut(
                self.surface
                    .border_image
                    .get_or_insert_with(|| std::sync::Arc::new(ResolvedBorderImage::default())),
            )
            .source = v.clone();
        }
        Handled::prove(runtime_witness())
    }
    fn border_image_slice(
        &mut self,
        v: &BorderImageSliceSpec,
    ) -> Handled<prop_tags::BorderImageSlice> {
        if *v != BorderImageSliceSpec::DEFAULT || self.surface.border_image.is_some() {
            std::sync::Arc::make_mut(
                self.surface
                    .border_image
                    .get_or_insert_with(|| std::sync::Arc::new(ResolvedBorderImage::default())),
            )
            .slice = *v;
        }
        Handled::prove(runtime_witness())
    }
    fn border_image_width(
        &mut self,
        v: &ResolvedBorderImageWidth,
    ) -> Handled<prop_tags::BorderImageWidth> {
        if *v != ResolvedBorderImageWidth::ONE || self.surface.border_image.is_some() {
            std::sync::Arc::make_mut(
                self.surface
                    .border_image
                    .get_or_insert_with(|| std::sync::Arc::new(ResolvedBorderImage::default())),
            )
            .width = v.clone();
        }
        Handled::prove(runtime_witness())
    }
    fn border_image_outset(
        &mut self,
        v: &ResolvedBorderImageOutset,
    ) -> Handled<prop_tags::BorderImageOutset> {
        if *v != ResolvedBorderImageOutset::ZERO || self.surface.border_image.is_some() {
            std::sync::Arc::make_mut(
                self.surface
                    .border_image
                    .get_or_insert_with(|| std::sync::Arc::new(ResolvedBorderImage::default())),
            )
            .outset = *v;
        }
        Handled::prove(runtime_witness())
    }
    fn border_image_repeat(
        &mut self,
        v: &BorderImageRepeatSpec,
    ) -> Handled<prop_tags::BorderImageRepeat> {
        if *v != BorderImageRepeatSpec::STRETCH || self.surface.border_image.is_some() {
            std::sync::Arc::make_mut(
                self.surface
                    .border_image
                    .get_or_insert_with(|| std::sync::Arc::new(ResolvedBorderImage::default())),
            )
            .repeat = *v;
        }
        Handled::prove(runtime_witness())
    }
    fn box_shadow(&mut self, v: &BoxShadowList) -> Handled<prop_tags::BoxShadow> {
        self.surface.box_shadows = v.clone();
        Handled::prove(runtime_witness())
    }
    fn outline_width(&mut self, v: &f32) -> Handled<prop_tags::OutlineWidth> {
        self.surface
            .outline
            .get_or_insert(ResolvedOutline {
                width_px: 0.0,
                style: OutlineStyle::None,
                color: IssColor::BLACK,
                offset_px: 0.0,
            })
            .width_px = *v;
        Handled::prove(runtime_witness())
    }
    fn outline_style(&mut self, v: &OutlineStyle) -> Handled<prop_tags::OutlineStyle> {
        self.surface
            .outline
            .get_or_insert(ResolvedOutline {
                width_px: 0.0,
                style: OutlineStyle::None,
                color: IssColor::BLACK,
                offset_px: 0.0,
            })
            .style = *v;
        Handled::prove(runtime_witness())
    }
    fn outline_color(&mut self, v: &IssColor) -> Handled<prop_tags::OutlineColor> {
        self.surface
            .outline
            .get_or_insert(ResolvedOutline {
                width_px: 0.0,
                style: OutlineStyle::None,
                color: IssColor::BLACK,
                offset_px: 0.0,
            })
            .color = *v;
        Handled::prove(runtime_witness())
    }
    fn outline_offset(&mut self, v: &f32) -> Handled<prop_tags::OutlineOffset> {
        self.surface
            .outline
            .get_or_insert(ResolvedOutline {
                width_px: 0.0,
                style: OutlineStyle::None,
                color: IssColor::BLACK,
                offset_px: 0.0,
            })
            .offset_px = *v;
        Handled::prove(runtime_witness())
    }
    fn ring(&mut self, v: &Option<ResolvedRing>) -> Handled<prop_tags::Ring> {
        self.surface.ring = *v;
        Handled::prove(runtime_witness())
    }
    fn divide_x(&mut self, v: &Option<f32>) -> Handled<prop_tags::DivideX> {
        self.surface.divide_x = *v;
        Handled::prove(runtime_witness())
    }
    fn divide_y(&mut self, v: &Option<f32>) -> Handled<prop_tags::DivideY> {
        self.surface.divide_y = *v;
        Handled::prove(runtime_witness())
    }
    fn divide_color(&mut self, v: &IssColor) -> Handled<prop_tags::DivideColor> {
        self.surface.divide_color = *v;
        Handled::prove(runtime_witness())
    }
    fn divide_style(&mut self, v: &BorderStyle) -> Handled<prop_tags::DivideStyle> {
        self.surface.divide_style = *v;
        Handled::prove(runtime_witness())
    }
    fn divide_x_reverse(&mut self, v: &bool) -> Handled<prop_tags::DivideXReverse> {
        self.surface.divide_x_reverse = *v;
        Handled::prove(runtime_witness())
    }
    fn divide_y_reverse(&mut self, v: &bool) -> Handled<prop_tags::DivideYReverse> {
        self.surface.divide_y_reverse = *v;
        Handled::prove(runtime_witness())
    }
    fn svg_fill(&mut self, v: &Option<SvgPaint>) -> Handled<prop_tags::SvgFill> {
        self.surface.svg_fill = *v;
        Handled::prove(runtime_witness())
    }
    fn svg_stroke(&mut self, v: &Option<SvgPaint>) -> Handled<prop_tags::SvgStroke> {
        self.surface.svg_stroke = *v;
        Handled::prove(runtime_witness())
    }
    fn svg_stroke_width(&mut self, v: &Option<f32>) -> Handled<prop_tags::SvgStrokeWidth> {
        self.surface.svg_stroke_width = *v;
        Handled::prove(runtime_witness())
    }
    fn opacity(&mut self, v: &f32) -> Handled<prop_tags::Opacity> {
        self.effects.opacity = *v;
        Handled::prove(runtime_witness())
    }
    fn mix_blend_mode(&mut self, v: &MixBlendMode) -> Handled<prop_tags::MixBlendMode> {
        self.effects.mix_blend_mode = *v;
        Handled::prove(runtime_witness())
    }
    fn isolation(&mut self, v: &Isolation) -> Handled<prop_tags::Isolation> {
        self.effects.isolation = *v;
        Handled::prove(runtime_witness())
    }
    fn filter(&mut self, v: &FilterChain) -> Handled<prop_tags::Filter> {
        self.effects.filters = v.clone();
        Handled::prove(runtime_witness())
    }
    fn backdrop_filter(&mut self, v: &FilterChain) -> Handled<prop_tags::BackdropFilter> {
        self.effects.backdrop_filters = v.clone();
        Handled::prove(runtime_witness())
    }
    fn clip_path(&mut self, v: &ClipShape) -> Handled<prop_tags::ClipPath> {
        self.effects.clip_path = v.clone();
        Handled::prove(runtime_witness())
    }
    fn mask_image(&mut self, v: &MaskStack) -> Handled<prop_tags::MaskImage> {
        self.effects.mask = v.clone();
        Handled::prove(runtime_witness())
    }
    fn transform(&mut self, v: &TransformList) -> Handled<prop_tags::Transform> {
        self.effects.transforms = v.clone();
        Handled::prove(runtime_witness())
    }
    fn transform_origin(&mut self, v: &[ResolvedLength; 3]) -> Handled<prop_tags::TransformOrigin> {
        self.effects.transform_origin = v.clone();
        Handled::prove(runtime_witness())
    }
    fn perspective(&mut self, v: &Option<f32>) -> Handled<prop_tags::Perspective> {
        self.effects.perspective_px = *v;
        Handled::prove(runtime_witness())
    }
    fn perspective_origin(
        &mut self,
        v: &[ResolvedLength; 2],
    ) -> Handled<prop_tags::PerspectiveOrigin> {
        self.effects.perspective_origin = v.clone();
        Handled::prove(runtime_witness())
    }
    fn transform_style(&mut self, v: &TransformStyle) -> Handled<prop_tags::TransformStyle> {
        self.effects.transform_style = *v;
        Handled::prove(runtime_witness())
    }
    fn backface_visibility(
        &mut self,
        v: &BackfaceVisibility,
    ) -> Handled<prop_tags::BackfaceVisibility> {
        self.effects.backface_visibility = *v;
        Handled::prove(runtime_witness())
    }
    fn compositor_hint(&mut self, v: &CompositorHint) -> Handled<prop_tags::CompositorHint> {
        self.effects.compositor_hint = *v;
        Handled::prove(runtime_witness())
    }
}

/// Real Text consumer builder consuming all 35 Text CSS properties (25 inherited + 10 reset).
#[derive(Debug, Clone)]
pub struct TextEnvBuilder {
    pub env: TextEnv,
    pub reset: ComputedTextReset,
}

impl Default for TextEnvBuilder {
    fn default() -> Self {
        Self {
            env: TextEnv::TAILWIND_PREFLIGHT,
            reset: ComputedTextReset::initial(IssColor::BLACK),
        }
    }
}

impl TextStyleSink for TextEnvBuilder {
    fn text_decoration_line(
        &mut self,
        v: &TextDecorationLine,
    ) -> Handled<prop_tags::TextDecorationLine> {
        self.reset.decoration_line = *v;
        Handled::prove(runtime_witness())
    }
    fn text_decoration_style(
        &mut self,
        v: &TextDecorationStyle,
    ) -> Handled<prop_tags::TextDecorationStyle> {
        self.reset.decoration_style = *v;
        Handled::prove(runtime_witness())
    }
    fn text_decoration_color(
        &mut self,
        v: &IssColor,
    ) -> Handled<prop_tags::TextDecorationColor> {
        self.reset.decoration_color = *v;
        Handled::prove(runtime_witness())
    }
    fn text_decoration_thickness(
        &mut self,
        v: &TextDecorationThickness,
    ) -> Handled<prop_tags::TextDecorationThickness> {
        self.reset.decoration_thickness = *v;
        Handled::prove(runtime_witness())
    }
    fn text_underline_offset(
        &mut self,
        v: &TextUnderlineOffset,
    ) -> Handled<prop_tags::TextUnderlineOffset> {
        self.reset.underline_offset = *v;
        Handled::prove(runtime_witness())
    }
    fn text_decoration_skip_ink(
        &mut self,
        v: &TextDecorationSkipInk,
    ) -> Handled<prop_tags::TextDecorationSkipInk> {
        self.reset.decoration_skip_ink = *v;
        Handled::prove(runtime_witness())
    }
    fn text_overflow(&mut self, v: &TextOverflow) -> Handled<prop_tags::TextOverflow> {
        self.reset.text_overflow = *v;
        Handled::prove(runtime_witness())
    }
    fn line_clamp(&mut self, v: &LineClamp) -> Handled<prop_tags::LineClamp> {
        self.reset.line_clamp = *v;
        Handled::prove(runtime_witness())
    }
    fn text_shadow(&mut self, v: &BoxShadowList) -> Handled<prop_tags::TextShadow> {
        self.reset.text_shadows = v.clone();
        Handled::prove(runtime_witness())
    }
    fn vertical_align(&mut self, v: &VerticalAlign) -> Handled<prop_tags::VerticalAlign> {
        self.reset.vertical_align = *v;
        Handled::prove(runtime_witness())
    }
    fn content(&mut self, v: &ResolvedContent) -> Handled<prop_tags::Content> {
        self.reset.content = v.clone();
        Handled::prove(runtime_witness())
    }
    fn direction(&mut self, v: &IssDirection) -> Handled<prop_tags::Direction> {
        self.env.direction = *v;
        Handled::prove(runtime_witness())
    }
    fn font_size(&mut self, v: &f32) -> Handled<prop_tags::FontSize> {
        self.env.font_size_px = *v;
        Handled::prove(runtime_witness())
    }
    fn line_height(&mut self, v: &ResolvedLineHeight) -> Handled<prop_tags::LineHeight> {
        self.env.line_height = *v;
        Handled::prove(runtime_witness())
    }
    fn color(&mut self, v: &IssColor) -> Handled<prop_tags::Color> {
        self.env.color = *v;
        Handled::prove(runtime_witness())
    }
    fn letter_spacing(&mut self, v: &f32) -> Handled<prop_tags::LetterSpacing> {
        self.env.letter_spacing_px = *v;
        Handled::prove(runtime_witness())
    }
    fn word_spacing(&mut self, v: &f32) -> Handled<prop_tags::WordSpacing> {
        self.env.word_spacing_px = *v;
        Handled::prove(runtime_witness())
    }
    fn font_family(&mut self, v: &SmallCow<FontFamilyEntry, 2>) -> Handled<prop_tags::FontFamily> {
        self.env.font_family = v.clone();
        Handled::prove(runtime_witness())
    }
    fn font_weight(&mut self, v: &FontWeight) -> Handled<prop_tags::FontWeight> {
        self.env.font_weight = *v;
        Handled::prove(runtime_witness())
    }
    fn font_style(&mut self, v: &FontStyle) -> Handled<prop_tags::FontStyle> {
        self.env.font_style = *v;
        Handled::prove(runtime_witness())
    }
    fn font_stretch(&mut self, v: &FontStretch) -> Handled<prop_tags::FontStretch> {
        self.env.font_stretch = *v;
        Handled::prove(runtime_witness())
    }
    fn font_variant_numeric(
        &mut self,
        v: &FontVariantNumeric,
    ) -> Handled<prop_tags::FontVariantNumeric> {
        self.env.font_variant_numeric = *v;
        Handled::prove(runtime_witness())
    }
    fn font_features(&mut self, v: &SmallCopyCow<FontFeatureTag, 4>) -> Handled<prop_tags::FontFeatures> {
        self.env.font_features = v.clone();
        Handled::prove(runtime_witness())
    }
    fn font_smoothing(&mut self, v: &Option<FontSmoothing>) -> Handled<prop_tags::FontSmoothing> {
        self.env.font_smoothing = *v;
        Handled::prove(runtime_witness())
    }
    fn text_align(&mut self, v: &TextAlign) -> Handled<prop_tags::TextAlign> {
        self.env.text_align = *v;
        Handled::prove(runtime_witness())
    }
    fn text_transform(&mut self, v: &TextTransform) -> Handled<prop_tags::TextTransform> {
        self.env.text_transform = *v;
        Handled::prove(runtime_witness())
    }
    fn text_wrap(&mut self, v: &TextWrap) -> Handled<prop_tags::TextWrap> {
        self.env.text_wrap = *v;
        Handled::prove(runtime_witness())
    }
    fn white_space(&mut self, v: &WhiteSpace) -> Handled<prop_tags::WhiteSpace> {
        self.env.white_space = *v;
        Handled::prove(runtime_witness())
    }
    fn word_break(&mut self, v: &WordBreak) -> Handled<prop_tags::WordBreak> {
        self.env.word_break = *v;
        Handled::prove(runtime_witness())
    }
    fn overflow_wrap(&mut self, v: &OverflowWrap) -> Handled<prop_tags::OverflowWrap> {
        self.env.overflow_wrap = *v;
        Handled::prove(runtime_witness())
    }
    fn hyphens(&mut self, v: &Hyphens) -> Handled<prop_tags::Hyphens> {
        self.env.hyphens = *v;
        Handled::prove(runtime_witness())
    }
    fn text_indent(&mut self, v: &f32) -> Handled<prop_tags::TextIndent> {
        self.env.text_indent_px = *v;
        Handled::prove(runtime_witness())
    }
    fn tab_size(&mut self, v: &u8) -> Handled<prop_tags::TabSize> {
        self.env.tab_size = *v;
        Handled::prove(runtime_witness())
    }
    fn list_style_type(&mut self, v: &ResolvedListStyleType) -> Handled<prop_tags::ListStyleType> {
        self.env.list_style_type = v.clone();
        Handled::prove(runtime_witness())
    }
    fn list_style_position(
        &mut self,
        v: &ListStylePosition,
    ) -> Handled<prop_tags::ListStylePosition> {
        self.env.list_style_position = *v;
        Handled::prove(runtime_witness())
    }
    fn list_style_image(
        &mut self,
        v: &Option<ResolvedImageSource>,
    ) -> Handled<prop_tags::ListStyleImage> {
        self.env.list_style_image = v.clone();
        Handled::prove(runtime_witness())
    }
}

/// Real Interaction consumer builder consuming all 29 Interaction CSS properties.
#[derive(Debug, Clone)]
pub struct InteractionBuilder {
    pub interaction: ComputedInteraction,
}

impl Default for InteractionBuilder {
    fn default() -> Self {
        Self {
            interaction: ComputedInteraction::from_inherited(&InheritedEnv::default()),
        }
    }
}

impl InteractionStyleSink for InteractionBuilder {
    fn visibility(&mut self, v: &Visibility) -> Handled<prop_tags::Visibility> {
        self.interaction.inherited.visibility = *v;
        Handled::prove(runtime_witness())
    }
    fn pointer_events(&mut self, v: &PointerEvents) -> Handled<prop_tags::PointerEvents> {
        self.interaction.inherited.pointer_events = *v;
        Handled::prove(runtime_witness())
    }
    fn cursor(&mut self, v: &ResolvedCursor) -> Handled<prop_tags::Cursor> {
        self.interaction.inherited.cursor = v.fallback_keyword();
        self.interaction.cursor = v.clone();
        Handled::prove(runtime_witness())
    }
    fn user_select(&mut self, v: &UserSelect) -> Handled<prop_tags::UserSelect> {
        self.interaction.user_select = *v;
        Handled::prove(runtime_witness())
    }
    fn color_scheme(&mut self, v: &ColorScheme) -> Handled<prop_tags::ColorScheme> {
        self.interaction.color_scheme = *v;
        Handled::prove(runtime_witness())
    }
    fn accent_color(&mut self, v: &Option<IssColor>) -> Handled<prop_tags::AccentColor> {
        self.interaction.accent_color = *v;
        Handled::prove(runtime_witness())
    }
    fn caret_color(&mut self, v: &Option<IssColor>) -> Handled<prop_tags::CaretColor> {
        self.interaction.caret_color = *v;
        Handled::prove(runtime_witness())
    }
    fn forced_color_adjust(
        &mut self,
        v: &ForcedColorAdjust,
    ) -> Handled<prop_tags::ForcedColorAdjust> {
        self.interaction.forced_color_adjust = *v;
        Handled::prove(runtime_witness())
    }
    fn appearance(&mut self, v: &Appearance) -> Handled<prop_tags::Appearance> {
        self.interaction.appearance = *v;
        Handled::prove(runtime_witness())
    }
    fn field_sizing(&mut self, v: &FieldSizing) -> Handled<prop_tags::FieldSizing> {
        self.interaction.field_sizing = *v;
        Handled::prove(runtime_witness())
    }
    fn resize(&mut self, v: &Resize) -> Handled<prop_tags::Resize> {
        self.interaction.resize = *v;
        Handled::prove(runtime_witness())
    }
    fn scroll_behavior(&mut self, v: &ScrollBehavior) -> Handled<prop_tags::ScrollBehavior> {
        self.interaction.scroll_behavior = *v;
        Handled::prove(runtime_witness())
    }
    fn scrollbar_color(
        &mut self,
        v: &ResolvedScrollbarColors,
    ) -> Handled<prop_tags::ScrollbarColor> {
        self.interaction.scrollbar_color = *v;
        Handled::prove(runtime_witness())
    }
    fn scrollbar_width(&mut self, v: &ScrollbarWidth) -> Handled<prop_tags::ScrollbarWidth> {
        self.interaction.scrollbar_width = *v;
        Handled::prove(runtime_witness())
    }
    fn scrollbar_gutter(&mut self, v: &ScrollbarGutter) -> Handled<prop_tags::ScrollbarGutter> {
        self.interaction.scrollbar_gutter = *v;
        Handled::prove(runtime_witness())
    }
    fn scroll_margin_top(&mut self, v: &ResolvedLength) -> Handled<prop_tags::ScrollMarginTop> {
        self.interaction.scroll_margin.top = v.clone();
        Handled::prove(runtime_witness())
    }
    fn scroll_margin_right(&mut self, v: &ResolvedLength) -> Handled<prop_tags::ScrollMarginRight> {
        self.interaction.scroll_margin.right = v.clone();
        Handled::prove(runtime_witness())
    }
    fn scroll_margin_bottom(
        &mut self,
        v: &ResolvedLength,
    ) -> Handled<prop_tags::ScrollMarginBottom> {
        self.interaction.scroll_margin.bottom = v.clone();
        Handled::prove(runtime_witness())
    }
    fn scroll_margin_left(&mut self, v: &ResolvedLength) -> Handled<prop_tags::ScrollMarginLeft> {
        self.interaction.scroll_margin.left = v.clone();
        Handled::prove(runtime_witness())
    }
    fn scroll_padding_top(&mut self, v: &ResolvedLength) -> Handled<prop_tags::ScrollPaddingTop> {
        self.interaction.scroll_padding.top = v.clone();
        Handled::prove(runtime_witness())
    }
    fn scroll_padding_right(
        &mut self,
        v: &ResolvedLength,
    ) -> Handled<prop_tags::ScrollPaddingRight> {
        self.interaction.scroll_padding.right = v.clone();
        Handled::prove(runtime_witness())
    }
    fn scroll_padding_bottom(
        &mut self,
        v: &ResolvedLength,
    ) -> Handled<prop_tags::ScrollPaddingBottom> {
        self.interaction.scroll_padding.bottom = v.clone();
        Handled::prove(runtime_witness())
    }
    fn scroll_padding_left(&mut self, v: &ResolvedLength) -> Handled<prop_tags::ScrollPaddingLeft> {
        self.interaction.scroll_padding.left = v.clone();
        Handled::prove(runtime_witness())
    }
    fn scroll_snap_align(&mut self, v: &ScrollSnapAlign) -> Handled<prop_tags::ScrollSnapAlign> {
        self.interaction.scroll_snap_align = *v;
        Handled::prove(runtime_witness())
    }
    fn scroll_snap_stop(&mut self, v: &ScrollSnapStop) -> Handled<prop_tags::ScrollSnapStop> {
        self.interaction.scroll_snap_stop = *v;
        Handled::prove(runtime_witness())
    }
    fn scroll_snap_type(&mut self, v: &ScrollSnapType) -> Handled<prop_tags::ScrollSnapType> {
        self.interaction.scroll_snap_type = *v;
        Handled::prove(runtime_witness())
    }
    fn scroll_snap_strictness(
        &mut self,
        v: &ScrollSnapStrictness,
    ) -> Handled<prop_tags::ScrollSnapStrictness> {
        self.interaction.scroll_snap_strictness = *v;
        Handled::prove(runtime_witness())
    }
    fn touch_action(&mut self, v: &TouchAction) -> Handled<prop_tags::TouchAction> {
        self.interaction.touch_action = *v;
        Handled::prove(runtime_witness())
    }
    fn sr_only(&mut self, v: &bool) -> Handled<prop_tags::SrOnly> {
        self.interaction.sr_only = *v;
        Handled::prove(runtime_witness())
    }
}

/// Real Animation consumer registry consuming all 6 Animation & Transition CSS properties.
#[derive(Debug, Default, Clone)]
pub struct AnimationRegistry {
    pub animation: ComputedAnimation,
}

impl AnimationStyleSink for AnimationRegistry {
    fn transition_property(
        &mut self,
        v: &ResolvedTransitionTarget,
    ) -> Handled<prop_tags::TransitionProperty> {
        self.animation.transition_property = v.clone();
        Handled::prove(runtime_witness())
    }
    fn transition_behavior(
        &mut self,
        v: &TransitionBehavior,
    ) -> Handled<prop_tags::TransitionBehavior> {
        self.animation.transition_behavior = *v;
        Handled::prove(runtime_witness())
    }
    fn transition_duration(&mut self, v: &f32) -> Handled<prop_tags::TransitionDuration> {
        self.animation.transition_duration_ms = *v;
        Handled::prove(runtime_witness())
    }
    fn transition_delay(&mut self, v: &f32) -> Handled<prop_tags::TransitionDelay> {
        self.animation.transition_delay_ms = *v;
        Handled::prove(runtime_witness())
    }
    fn transition_timing(&mut self, v: &EasingSpec) -> Handled<prop_tags::TransitionTiming> {
        self.animation.transition_timing = *v;
        Handled::prove(runtime_witness())
    }
    fn animation(&mut self, v: &ResolvedAnimationSpec) -> Handled<prop_tags::Animation> {
        self.animation.animation = v.clone();
        Handled::prove(runtime_witness())
    }
}

/// Unified ISS v0.4 runtime proving compile-time consumption of every CSS property across
/// all 5 consumer domains ([`VerifiedRuntime`]).
#[derive(Debug, Default, Clone)]
pub struct IssRuntime {
    pub layout: LayoutInputBuilder,
    pub paint: PaintPlanBuilder,
    pub text: TextEnvBuilder,
    pub interaction: InteractionBuilder,
    pub animation: AnimationRegistry,
}

impl IssRuntime {
    /// Creates a fresh runtime builder bundle initialized to CSS initial values.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Dispatches every domain of a resolved [`ComputedStyle`] through all 5 verified sinks.
    pub fn apply_computed(&mut self, computed: &ComputedStyle) {
        let l = &computed.layout;
        let _ = self.display(&l.display);
        let _ = self.box_sizing(&l.box_sizing);
        let _ = self.position(&l.position);
        let _ = self.inset_top(&l.inset.top);
        let _ = self.inset_right(&l.inset.right);
        let _ = self.inset_bottom(&l.inset.bottom);
        let _ = self.inset_left(&l.inset.left);
        let _ = self.z_index(&l.z_index);
        let _ = self.padding_top(&l.padding.top);
        let _ = self.padding_right(&l.padding.right);
        let _ = self.padding_bottom(&l.padding.bottom);
        let _ = self.padding_left(&l.padding.left);
        let _ = self.margin_top(&l.margin.top);
        let _ = self.margin_right(&l.margin.right);
        let _ = self.margin_bottom(&l.margin.bottom);
        let _ = self.margin_left(&l.margin.left);
        let _ = self.space_x(&l.space_x);
        let _ = self.space_y(&l.space_y);
        let _ = self.space_x_reverse(&l.space_x_reverse);
        let _ = self.space_y_reverse(&l.space_y_reverse);
        let _ = self.width(&l.width);
        let _ = self.height(&l.height);
        let _ = self.min_width(&l.min_width);
        let _ = self.max_width(&l.max_width);
        let _ = self.min_height(&l.min_height);
        let _ = self.max_height(&l.max_height);
        let _ = self.aspect_ratio(&l.aspect_ratio);
        let _ = self.gap_x(&l.gap_x);
        let _ = self.gap_y(&l.gap_y);
        let _ = self.flex_direction(&l.flex_direction);
        let _ = self.flex_wrap(&l.flex_wrap);
        let _ = self.flex_basis(&l.flex_basis);
        let _ = self.flex_grow(&l.flex_grow);
        let _ = self.flex_shrink(&l.flex_shrink);
        let _ = self.order(&l.order);
        let _ = self.grid_template_columns(&l.grid_template_columns);
        let _ = self.grid_template_rows(&l.grid_template_rows);
        let _ = self.grid_column_start(&l.grid_column_start);
        let _ = self.grid_column_end(&l.grid_column_end);
        let _ = self.grid_row_start(&l.grid_row_start);
        let _ = self.grid_row_end(&l.grid_row_end);
        let _ = self.grid_auto_flow(&l.grid_auto_flow);
        let _ = self.grid_auto_columns(&l.grid_auto_columns);
        let _ = self.grid_auto_rows(&l.grid_auto_rows);
        let _ = self.justify_content(&l.justify_content);
        let _ = self.justify_items(&l.justify_items);
        let _ = self.justify_self(&l.justify_self);
        let _ = self.align_content(&l.align_content);
        let _ = self.align_items(&l.align_items);
        let _ = self.align_self(&l.align_self);
        let _ = self.overflow_x(&l.overflow_x);
        let _ = self.overflow_y(&l.overflow_y);
        let _ = self.overscroll_x(&l.overscroll_x);
        let _ = self.overscroll_y(&l.overscroll_y);
        let _ = self.float(&l.float);
        let _ = self.clear(&l.clear);
        let _ = self.object_fit(&l.object_fit);
        let _ = self.object_position(&l.object_position);
        let _ = self.columns(&l.columns);
        let _ = self.break_before(&l.break_before);
        let _ = self.break_after(&l.break_after);
        let _ = self.break_inside(&l.break_inside);
        let _ = self.box_decoration_break(&l.box_decoration_break);
        let _ = self.border_collapse(&l.border_collapse);
        let _ = self.border_spacing_x(&l.border_spacing_x);
        let _ = self.border_spacing_y(&l.border_spacing_y);
        let _ = self.table_layout(&l.table_layout);
        let _ = self.caption_side(&l.caption_side);
        let _ = self.container_type(&l.container_type);
        let _ = self.container_name(&l.container_name);
        let _ = self.zoom(&l.zoom);

        let s = &computed.surface;
        let _ = self.background_color(&s.background_color);
        let _ = self.background_image(&s.background_layers);
        let _ = self.background_clip(&s.background_clip);
        let _ = self.border_top_width(&s.border_widths.top);
        let _ = self.border_right_width(&s.border_widths.right);
        let _ = self.border_bottom_width(&s.border_widths.bottom);
        let _ = self.border_left_width(&s.border_widths.left);
        let _ = self.border_top_color(&s.border_colors.top);
        let _ = self.border_right_color(&s.border_colors.right);
        let _ = self.border_bottom_color(&s.border_colors.bottom);
        let _ = self.border_left_color(&s.border_colors.left);
        let _ = self.border_style(&s.border_style);
        let _ = self.border_top_left_radius(&s.border_radius.top_left);
        let _ = self.border_top_right_radius(&s.border_radius.top_right);
        let _ = self.border_bottom_right_radius(&s.border_radius.bottom_right);
        let _ = self.border_bottom_left_radius(&s.border_radius.bottom_left);
        if let Some(bi) = &s.border_image {
            let _ = self.border_image_source(&bi.source);
            let _ = self.border_image_slice(&bi.slice);
            let _ = self.border_image_width(&bi.width);
            let _ = self.border_image_outset(&bi.outset);
            let _ = self.border_image_repeat(&bi.repeat);
        } else {
            let _ = self.border_image_source(&None);
            let _ = self.border_image_slice(&BorderImageSliceSpec::DEFAULT);
            let _ = self.border_image_width(&ResolvedBorderImageWidth::ONE);
            let _ = self.border_image_outset(&ResolvedBorderImageOutset::ZERO);
            let _ = self.border_image_repeat(&BorderImageRepeatSpec::STRETCH);
        }
        let _ = self.box_shadow(&s.box_shadows);
        if let Some(ref ol) = s.outline {
            let _ = self.outline_width(&ol.width_px);
            let _ = self.outline_style(&ol.style);
            let _ = self.outline_color(&ol.color);
            let _ = self.outline_offset(&ol.offset_px);
        }
        let _ = self.ring(&s.ring);
        let _ = self.divide_x(&s.divide_x);
        let _ = self.divide_y(&s.divide_y);
        let _ = self.divide_color(&s.divide_color);
        let _ = self.divide_style(&s.divide_style);
        let _ = self.divide_x_reverse(&s.divide_x_reverse);
        let _ = self.divide_y_reverse(&s.divide_y_reverse);
        let _ = self.svg_fill(&s.svg_fill);
        let _ = self.svg_stroke(&s.svg_stroke);
        let _ = self.svg_stroke_width(&s.svg_stroke_width);

        if let Some(ref eff) = computed.effects {
            let _ = self.opacity(&eff.opacity);
            let _ = self.mix_blend_mode(&eff.mix_blend_mode);
            let _ = self.isolation(&eff.isolation);
            let _ = self.filter(&eff.filters);
            let _ = self.backdrop_filter(&eff.backdrop_filters);
            let _ = self.clip_path(&eff.clip_path);
            let _ = self.mask_image(&eff.mask);
            let _ = self.transform(&eff.transforms);
            let _ = self.transform_origin(&eff.transform_origin);
            let _ = self.perspective(&eff.perspective_px);
            let _ = self.perspective_origin(&eff.perspective_origin);
            let _ = self.transform_style(&eff.transform_style);
            let _ = self.backface_visibility(&eff.backface_visibility);
            let _ = self.compositor_hint(&eff.compositor_hint);
        }

        let te = &computed.text.env;
        let _ = self.direction(&te.direction);
        let _ = self.font_size(&te.font_size_px);
        let _ = self.line_height(&te.line_height);
        let _ = self.color(&te.color);
        let _ = self.letter_spacing(&te.letter_spacing_px);
        let _ = self.word_spacing(&te.word_spacing_px);
        let _ = self.font_family(&te.font_family);
        let _ = self.font_weight(&te.font_weight);
        let _ = self.font_style(&te.font_style);
        let _ = self.font_stretch(&te.font_stretch);
        let _ = self.font_variant_numeric(&te.font_variant_numeric);
        let _ = self.font_features(&te.font_features);
        let _ = self.font_smoothing(&te.font_smoothing);
        let _ = self.text_align(&te.text_align);
        let _ = self.text_transform(&te.text_transform);
        let _ = self.text_wrap(&te.text_wrap);
        let _ = self.white_space(&te.white_space);
        let _ = self.word_break(&te.word_break);
        let _ = self.overflow_wrap(&te.overflow_wrap);
        let _ = self.hyphens(&te.hyphens);
        let _ = self.text_indent(&te.text_indent_px);
        let _ = self.tab_size(&te.tab_size);
        let _ = self.list_style_type(&te.list_style_type);
        let _ = self.list_style_position(&te.list_style_position);
        let _ = self.list_style_image(&te.list_style_image);
        if let Some(ref tr) = computed.text.reset {
            let _ = self.text_decoration_line(&tr.decoration_line);
            let _ = self.text_decoration_style(&tr.decoration_style);
            let _ = self.text_decoration_color(&tr.decoration_color);
            let _ = self.text_decoration_thickness(&tr.decoration_thickness);
            let _ = self.text_underline_offset(&tr.underline_offset);
            let _ = self.text_decoration_skip_ink(&tr.decoration_skip_ink);
            let _ = self.text_overflow(&tr.text_overflow);
            let _ = self.line_clamp(&tr.line_clamp);
            let _ = self.text_shadow(&tr.text_shadows);
            let _ = self.vertical_align(&tr.vertical_align);
            let _ = self.content(&tr.content);
        }

        let ia = &computed.interaction;
        let _ = self.visibility(&ia.inherited.visibility);
        let _ = self.pointer_events(&ia.inherited.pointer_events);
        let _ = self.cursor(&ia.cursor);
        let _ = self.user_select(&ia.user_select);
        let _ = self.color_scheme(&ia.color_scheme);
        let _ = self.accent_color(&ia.accent_color);
        let _ = self.caret_color(&ia.caret_color);
        let _ = self.forced_color_adjust(&ia.forced_color_adjust);
        let _ = self.appearance(&ia.appearance);
        let _ = self.field_sizing(&ia.field_sizing);
        let _ = self.resize(&ia.resize);
        let _ = self.scroll_behavior(&ia.scroll_behavior);
        let _ = self.scrollbar_color(&ia.scrollbar_color);
        let _ = self.scrollbar_width(&ia.scrollbar_width);
        let _ = self.scrollbar_gutter(&ia.scrollbar_gutter);
        let _ = self.scroll_margin_top(&ia.scroll_margin.top);
        let _ = self.scroll_margin_right(&ia.scroll_margin.right);
        let _ = self.scroll_margin_bottom(&ia.scroll_margin.bottom);
        let _ = self.scroll_margin_left(&ia.scroll_margin.left);
        let _ = self.scroll_padding_top(&ia.scroll_padding.top);
        let _ = self.scroll_padding_right(&ia.scroll_padding.right);
        let _ = self.scroll_padding_bottom(&ia.scroll_padding.bottom);
        let _ = self.scroll_padding_left(&ia.scroll_padding.left);
        let _ = self.scroll_snap_align(&ia.scroll_snap_align);
        let _ = self.scroll_snap_stop(&ia.scroll_snap_stop);
        let _ = self.scroll_snap_type(&ia.scroll_snap_type);
        let _ = self.scroll_snap_strictness(&ia.scroll_snap_strictness);
        let _ = self.touch_action(&ia.touch_action);
        let _ = self.sr_only(&ia.sr_only);

        if let Some(ref anim) = computed.animation {
            let _ = self.transition_property(&anim.transition_property);
            let _ = self.transition_behavior(&anim.transition_behavior);
            let _ = self.transition_duration(&anim.transition_duration_ms);
            let _ = self.transition_delay(&anim.transition_delay_ms);
            let _ = self.transition_timing(&anim.transition_timing);
            let _ = self.animation(&anim.animation);
        }
    }

    /// Snapshots the consumed `TextEnv` into an `Arc<TextEnv>` for `FrameContext` propagation.
    #[inline]
    pub fn text_env_arc(&self) -> Arc<TextEnv> {
        Arc::new(self.text.env.clone())
    }
}

impl LayoutStyleSink for IssRuntime {
    fn display(&mut self, v: &Display) -> Handled<prop_tags::Display> {
        self.layout.display(v)
    }
    fn box_sizing(&mut self, v: &BoxSizing) -> Handled<prop_tags::BoxSizing> {
        self.layout.box_sizing(v)
    }
    fn position(&mut self, v: &Position) -> Handled<prop_tags::Position> {
        self.layout.position(v)
    }
    fn inset_top(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::InsetTop> {
        self.layout.inset_top(v)
    }
    fn inset_right(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::InsetRight> {
        self.layout.inset_right(v)
    }
    fn inset_bottom(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::InsetBottom> {
        self.layout.inset_bottom(v)
    }
    fn inset_left(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::InsetLeft> {
        self.layout.inset_left(v)
    }
    fn z_index(&mut self, v: &ZIndex) -> Handled<prop_tags::ZIndex> {
        self.layout.z_index(v)
    }
    fn padding_top(&mut self, v: &ResolvedLength) -> Handled<prop_tags::PaddingTop> {
        self.layout.padding_top(v)
    }
    fn padding_right(&mut self, v: &ResolvedLength) -> Handled<prop_tags::PaddingRight> {
        self.layout.padding_right(v)
    }
    fn padding_bottom(&mut self, v: &ResolvedLength) -> Handled<prop_tags::PaddingBottom> {
        self.layout.padding_bottom(v)
    }
    fn padding_left(&mut self, v: &ResolvedLength) -> Handled<prop_tags::PaddingLeft> {
        self.layout.padding_left(v)
    }
    fn margin_top(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::MarginTop> {
        self.layout.margin_top(v)
    }
    fn margin_right(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::MarginRight> {
        self.layout.margin_right(v)
    }
    fn margin_bottom(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::MarginBottom> {
        self.layout.margin_bottom(v)
    }
    fn margin_left(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::MarginLeft> {
        self.layout.margin_left(v)
    }
    fn space_x(&mut self, v: &ResolvedLength) -> Handled<prop_tags::SpaceX> {
        self.layout.space_x(v)
    }
    fn space_y(&mut self, v: &ResolvedLength) -> Handled<prop_tags::SpaceY> {
        self.layout.space_y(v)
    }
    fn space_x_reverse(&mut self, v: &bool) -> Handled<prop_tags::SpaceXReverse> {
        self.layout.space_x_reverse(v)
    }
    fn space_y_reverse(&mut self, v: &bool) -> Handled<prop_tags::SpaceYReverse> {
        self.layout.space_y_reverse(v)
    }
    fn width(&mut self, v: &ResolvedSize) -> Handled<prop_tags::Width> {
        self.layout.width(v)
    }
    fn height(&mut self, v: &ResolvedSize) -> Handled<prop_tags::Height> {
        self.layout.height(v)
    }
    fn min_width(&mut self, v: &ResolvedSize) -> Handled<prop_tags::MinWidth> {
        self.layout.min_width(v)
    }
    fn max_width(&mut self, v: &ResolvedSize) -> Handled<prop_tags::MaxWidth> {
        self.layout.max_width(v)
    }
    fn min_height(&mut self, v: &ResolvedSize) -> Handled<prop_tags::MinHeight> {
        self.layout.min_height(v)
    }
    fn max_height(&mut self, v: &ResolvedSize) -> Handled<prop_tags::MaxHeight> {
        self.layout.max_height(v)
    }
    fn aspect_ratio(&mut self, v: &AspectRatio) -> Handled<prop_tags::AspectRatio> {
        self.layout.aspect_ratio(v)
    }
    fn gap_x(&mut self, v: &ResolvedLength) -> Handled<prop_tags::GapX> {
        self.layout.gap_x(v)
    }
    fn gap_y(&mut self, v: &ResolvedLength) -> Handled<prop_tags::GapY> {
        self.layout.gap_y(v)
    }
    fn flex_direction(&mut self, v: &FlexDirection) -> Handled<prop_tags::FlexDirection> {
        self.layout.flex_direction(v)
    }
    fn flex_wrap(&mut self, v: &FlexWrap) -> Handled<prop_tags::FlexWrap> {
        self.layout.flex_wrap(v)
    }
    fn flex_basis(&mut self, v: &ResolvedSize) -> Handled<prop_tags::FlexBasis> {
        self.layout.flex_basis(v)
    }
    fn flex_grow(&mut self, v: &f32) -> Handled<prop_tags::FlexGrow> {
        self.layout.flex_grow(v)
    }
    fn flex_shrink(&mut self, v: &f32) -> Handled<prop_tags::FlexShrink> {
        self.layout.flex_shrink(v)
    }
    fn order(&mut self, v: &i32) -> Handled<prop_tags::Order> {
        self.layout.order(v)
    }
    fn grid_template_columns(
        &mut self,
        v: &ResolvedGridTemplate,
    ) -> Handled<prop_tags::GridTemplateColumns> {
        self.layout.grid_template_columns(v)
    }
    fn grid_template_rows(
        &mut self,
        v: &ResolvedGridTemplate,
    ) -> Handled<prop_tags::GridTemplateRows> {
        self.layout.grid_template_rows(v)
    }
    fn grid_column_start(&mut self, v: &GridLine) -> Handled<prop_tags::GridColumnStart> {
        self.layout.grid_column_start(v)
    }
    fn grid_column_end(&mut self, v: &GridLine) -> Handled<prop_tags::GridColumnEnd> {
        self.layout.grid_column_end(v)
    }
    fn grid_row_start(&mut self, v: &GridLine) -> Handled<prop_tags::GridRowStart> {
        self.layout.grid_row_start(v)
    }
    fn grid_row_end(&mut self, v: &GridLine) -> Handled<prop_tags::GridRowEnd> {
        self.layout.grid_row_end(v)
    }
    fn grid_auto_flow(&mut self, v: &GridAutoFlow) -> Handled<prop_tags::GridAutoFlow> {
        self.layout.grid_auto_flow(v)
    }
    fn grid_auto_columns(&mut self, v: &ResolvedGridTrack) -> Handled<prop_tags::GridAutoColumns> {
        self.layout.grid_auto_columns(v)
    }
    fn grid_auto_rows(&mut self, v: &ResolvedGridTrack) -> Handled<prop_tags::GridAutoRows> {
        self.layout.grid_auto_rows(v)
    }
    fn justify_content(&mut self, v: &JustifyContent) -> Handled<prop_tags::JustifyContent> {
        self.layout.justify_content(v)
    }
    fn justify_items(&mut self, v: &JustifyItems) -> Handled<prop_tags::JustifyItems> {
        self.layout.justify_items(v)
    }
    fn justify_self(&mut self, v: &JustifySelf) -> Handled<prop_tags::JustifySelf> {
        self.layout.justify_self(v)
    }
    fn align_content(&mut self, v: &AlignContent) -> Handled<prop_tags::AlignContent> {
        self.layout.align_content(v)
    }
    fn align_items(&mut self, v: &AlignItems) -> Handled<prop_tags::AlignItems> {
        self.layout.align_items(v)
    }
    fn align_self(&mut self, v: &AlignSelf) -> Handled<prop_tags::AlignSelf> {
        self.layout.align_self(v)
    }
    fn overflow_x(&mut self, v: &Overflow) -> Handled<prop_tags::OverflowX> {
        self.layout.overflow_x(v)
    }
    fn overflow_y(&mut self, v: &Overflow) -> Handled<prop_tags::OverflowY> {
        self.layout.overflow_y(v)
    }
    fn overflow_clip_margin(
        &mut self,
        v: &ResolvedLength,
    ) -> Handled<prop_tags::OverflowClipMargin> {
        self.layout.overflow_clip_margin(v)
    }
    fn overscroll_x(&mut self, v: &OverscrollBehavior) -> Handled<prop_tags::OverscrollX> {
        self.layout.overscroll_x(v)
    }
    fn overscroll_y(&mut self, v: &OverscrollBehavior) -> Handled<prop_tags::OverscrollY> {
        self.layout.overscroll_y(v)
    }
    fn float(&mut self, v: &Float) -> Handled<prop_tags::Float> {
        self.layout.float(v)
    }
    fn clear(&mut self, v: &Clear) -> Handled<prop_tags::Clear> {
        self.layout.clear(v)
    }
    fn object_fit(&mut self, v: &ObjectFit) -> Handled<prop_tags::ObjectFit> {
        self.layout.object_fit(v)
    }
    fn object_position(&mut self, v: &ObjectPosition) -> Handled<prop_tags::ObjectPosition> {
        self.layout.object_position(v)
    }
    fn columns(&mut self, v: &Columns) -> Handled<prop_tags::Columns> {
        self.layout.columns(v)
    }
    fn break_before(&mut self, v: &BreakEdge) -> Handled<prop_tags::BreakBefore> {
        self.layout.break_before(v)
    }
    fn break_after(&mut self, v: &BreakEdge) -> Handled<prop_tags::BreakAfter> {
        self.layout.break_after(v)
    }
    fn break_inside(&mut self, v: &BreakInside) -> Handled<prop_tags::BreakInside> {
        self.layout.break_inside(v)
    }
    fn box_decoration_break(
        &mut self,
        v: &BoxDecorationBreak,
    ) -> Handled<prop_tags::BoxDecorationBreak> {
        self.layout.box_decoration_break(v)
    }
    fn border_collapse(&mut self, v: &BorderCollapse) -> Handled<prop_tags::BorderCollapse> {
        self.layout.border_collapse(v)
    }
    fn border_spacing_x(&mut self, v: &ResolvedLength) -> Handled<prop_tags::BorderSpacingX> {
        self.layout.border_spacing_x(v)
    }
    fn border_spacing_y(&mut self, v: &ResolvedLength) -> Handled<prop_tags::BorderSpacingY> {
        self.layout.border_spacing_y(v)
    }
    fn table_layout(&mut self, v: &TableLayout) -> Handled<prop_tags::TableLayout> {
        self.layout.table_layout(v)
    }
    fn caption_side(&mut self, v: &CaptionSide) -> Handled<prop_tags::CaptionSide> {
        self.layout.caption_side(v)
    }
    fn container_type(&mut self, v: &ContainerType) -> Handled<prop_tags::ContainerType> {
        self.layout.container_type(v)
    }
    fn container_name(&mut self, v: &Option<CowStr>) -> Handled<prop_tags::ContainerName> {
        self.layout.container_name(v)
    }
    fn zoom(&mut self, v: &f32) -> Handled<prop_tags::Zoom> {
        self.layout.zoom(v)
    }
}

impl PaintStyleSink for IssRuntime {
    fn background_color(&mut self, v: &Option<IssColor>) -> Handled<prop_tags::BackgroundColor> {
        self.paint.background_color(v)
    }
    fn background_image(&mut self, v: &BackgroundStack) -> Handled<prop_tags::BackgroundImage> {
        self.paint.background_image(v)
    }
    fn background_clip(&mut self, v: &iss_core::BgClip) -> Handled<prop_tags::BackgroundClip> {
        self.paint.background_clip(v)
    }
    fn border_top_width(&mut self, v: &f32) -> Handled<prop_tags::BorderTopWidth> {
        self.paint.border_top_width(v)
    }
    fn border_right_width(&mut self, v: &f32) -> Handled<prop_tags::BorderRightWidth> {
        self.paint.border_right_width(v)
    }
    fn border_bottom_width(&mut self, v: &f32) -> Handled<prop_tags::BorderBottomWidth> {
        self.paint.border_bottom_width(v)
    }
    fn border_left_width(&mut self, v: &f32) -> Handled<prop_tags::BorderLeftWidth> {
        self.paint.border_left_width(v)
    }
    fn border_top_color(&mut self, v: &IssColor) -> Handled<prop_tags::BorderTopColor> {
        self.paint.border_top_color(v)
    }
    fn border_right_color(&mut self, v: &IssColor) -> Handled<prop_tags::BorderRightColor> {
        self.paint.border_right_color(v)
    }
    fn border_bottom_color(&mut self, v: &IssColor) -> Handled<prop_tags::BorderBottomColor> {
        self.paint.border_bottom_color(v)
    }
    fn border_left_color(&mut self, v: &IssColor) -> Handled<prop_tags::BorderLeftColor> {
        self.paint.border_left_color(v)
    }
    fn border_style(&mut self, v: &BorderStyle) -> Handled<prop_tags::BorderStyle> {
        self.paint.border_style(v)
    }
    fn border_top_left_radius(
        &mut self,
        v: &ResolvedCornerRadius,
    ) -> Handled<prop_tags::BorderTopLeftRadius> {
        self.paint.border_top_left_radius(v)
    }
    fn border_top_right_radius(
        &mut self,
        v: &ResolvedCornerRadius,
    ) -> Handled<prop_tags::BorderTopRightRadius> {
        self.paint.border_top_right_radius(v)
    }
    fn border_bottom_right_radius(
        &mut self,
        v: &ResolvedCornerRadius,
    ) -> Handled<prop_tags::BorderBottomRightRadius> {
        self.paint.border_bottom_right_radius(v)
    }
    fn border_bottom_left_radius(
        &mut self,
        v: &ResolvedCornerRadius,
    ) -> Handled<prop_tags::BorderBottomLeftRadius> {
        self.paint.border_bottom_left_radius(v)
    }
    fn border_image_source(
        &mut self,
        v: &Option<PaintImage>,
    ) -> Handled<prop_tags::BorderImageSource> {
        self.paint.border_image_source(v)
    }
    fn border_image_slice(
        &mut self,
        v: &BorderImageSliceSpec,
    ) -> Handled<prop_tags::BorderImageSlice> {
        self.paint.border_image_slice(v)
    }
    fn border_image_width(
        &mut self,
        v: &ResolvedBorderImageWidth,
    ) -> Handled<prop_tags::BorderImageWidth> {
        self.paint.border_image_width(v)
    }
    fn border_image_outset(
        &mut self,
        v: &ResolvedBorderImageOutset,
    ) -> Handled<prop_tags::BorderImageOutset> {
        self.paint.border_image_outset(v)
    }
    fn border_image_repeat(
        &mut self,
        v: &BorderImageRepeatSpec,
    ) -> Handled<prop_tags::BorderImageRepeat> {
        self.paint.border_image_repeat(v)
    }
    fn box_shadow(&mut self, v: &BoxShadowList) -> Handled<prop_tags::BoxShadow> {
        self.paint.box_shadow(v)
    }
    fn outline_width(&mut self, v: &f32) -> Handled<prop_tags::OutlineWidth> {
        self.paint.outline_width(v)
    }
    fn outline_style(&mut self, v: &OutlineStyle) -> Handled<prop_tags::OutlineStyle> {
        self.paint.outline_style(v)
    }
    fn outline_color(&mut self, v: &IssColor) -> Handled<prop_tags::OutlineColor> {
        self.paint.outline_color(v)
    }
    fn outline_offset(&mut self, v: &f32) -> Handled<prop_tags::OutlineOffset> {
        self.paint.outline_offset(v)
    }
    fn ring(&mut self, v: &Option<ResolvedRing>) -> Handled<prop_tags::Ring> {
        self.paint.ring(v)
    }
    fn divide_x(&mut self, v: &Option<f32>) -> Handled<prop_tags::DivideX> {
        self.paint.divide_x(v)
    }
    fn divide_y(&mut self, v: &Option<f32>) -> Handled<prop_tags::DivideY> {
        self.paint.divide_y(v)
    }
    fn divide_color(&mut self, v: &IssColor) -> Handled<prop_tags::DivideColor> {
        self.paint.divide_color(v)
    }
    fn divide_style(&mut self, v: &BorderStyle) -> Handled<prop_tags::DivideStyle> {
        self.paint.divide_style(v)
    }
    fn divide_x_reverse(&mut self, v: &bool) -> Handled<prop_tags::DivideXReverse> {
        self.paint.divide_x_reverse(v)
    }
    fn divide_y_reverse(&mut self, v: &bool) -> Handled<prop_tags::DivideYReverse> {
        self.paint.divide_y_reverse(v)
    }
    fn svg_fill(&mut self, v: &Option<SvgPaint>) -> Handled<prop_tags::SvgFill> {
        self.paint.svg_fill(v)
    }
    fn svg_stroke(&mut self, v: &Option<SvgPaint>) -> Handled<prop_tags::SvgStroke> {
        self.paint.svg_stroke(v)
    }
    fn svg_stroke_width(&mut self, v: &Option<f32>) -> Handled<prop_tags::SvgStrokeWidth> {
        self.paint.svg_stroke_width(v)
    }
    fn opacity(&mut self, v: &f32) -> Handled<prop_tags::Opacity> {
        self.paint.opacity(v)
    }
    fn mix_blend_mode(&mut self, v: &MixBlendMode) -> Handled<prop_tags::MixBlendMode> {
        self.paint.mix_blend_mode(v)
    }
    fn isolation(&mut self, v: &Isolation) -> Handled<prop_tags::Isolation> {
        self.paint.isolation(v)
    }
    fn filter(&mut self, v: &FilterChain) -> Handled<prop_tags::Filter> {
        self.paint.filter(v)
    }
    fn backdrop_filter(&mut self, v: &FilterChain) -> Handled<prop_tags::BackdropFilter> {
        self.paint.backdrop_filter(v)
    }
    fn clip_path(&mut self, v: &ClipShape) -> Handled<prop_tags::ClipPath> {
        self.paint.clip_path(v)
    }
    fn mask_image(&mut self, v: &MaskStack) -> Handled<prop_tags::MaskImage> {
        self.paint.mask_image(v)
    }
    fn transform(&mut self, v: &TransformList) -> Handled<prop_tags::Transform> {
        self.paint.transform(v)
    }
    fn transform_origin(&mut self, v: &[ResolvedLength; 3]) -> Handled<prop_tags::TransformOrigin> {
        self.paint.transform_origin(v)
    }
    fn perspective(&mut self, v: &Option<f32>) -> Handled<prop_tags::Perspective> {
        self.paint.perspective(v)
    }
    fn perspective_origin(
        &mut self,
        v: &[ResolvedLength; 2],
    ) -> Handled<prop_tags::PerspectiveOrigin> {
        self.paint.perspective_origin(v)
    }
    fn transform_style(&mut self, v: &TransformStyle) -> Handled<prop_tags::TransformStyle> {
        self.paint.transform_style(v)
    }
    fn backface_visibility(
        &mut self,
        v: &BackfaceVisibility,
    ) -> Handled<prop_tags::BackfaceVisibility> {
        self.paint.backface_visibility(v)
    }
    fn compositor_hint(&mut self, v: &CompositorHint) -> Handled<prop_tags::CompositorHint> {
        self.paint.compositor_hint(v)
    }
}

impl TextStyleSink for IssRuntime {
    fn text_decoration_line(
        &mut self,
        v: &TextDecorationLine,
    ) -> Handled<prop_tags::TextDecorationLine> {
        self.text.text_decoration_line(v)
    }
    fn text_decoration_style(
        &mut self,
        v: &TextDecorationStyle,
    ) -> Handled<prop_tags::TextDecorationStyle> {
        self.text.text_decoration_style(v)
    }
    fn text_decoration_color(
        &mut self,
        v: &IssColor,
    ) -> Handled<prop_tags::TextDecorationColor> {
        self.text.text_decoration_color(v)
    }
    fn text_decoration_thickness(
        &mut self,
        v: &TextDecorationThickness,
    ) -> Handled<prop_tags::TextDecorationThickness> {
        self.text.text_decoration_thickness(v)
    }
    fn text_underline_offset(
        &mut self,
        v: &TextUnderlineOffset,
    ) -> Handled<prop_tags::TextUnderlineOffset> {
        self.text.text_underline_offset(v)
    }
    fn text_decoration_skip_ink(
        &mut self,
        v: &TextDecorationSkipInk,
    ) -> Handled<prop_tags::TextDecorationSkipInk> {
        self.text.text_decoration_skip_ink(v)
    }
    fn text_overflow(&mut self, v: &TextOverflow) -> Handled<prop_tags::TextOverflow> {
        self.text.text_overflow(v)
    }
    fn line_clamp(&mut self, v: &LineClamp) -> Handled<prop_tags::LineClamp> {
        self.text.line_clamp(v)
    }
    fn text_shadow(&mut self, v: &BoxShadowList) -> Handled<prop_tags::TextShadow> {
        self.text.text_shadow(v)
    }
    fn vertical_align(&mut self, v: &VerticalAlign) -> Handled<prop_tags::VerticalAlign> {
        self.text.vertical_align(v)
    }
    fn content(&mut self, v: &ResolvedContent) -> Handled<prop_tags::Content> {
        self.text.content(v)
    }
    fn direction(&mut self, v: &IssDirection) -> Handled<prop_tags::Direction> {
        self.text.direction(v)
    }
    fn font_size(&mut self, v: &f32) -> Handled<prop_tags::FontSize> {
        self.text.font_size(v)
    }
    fn line_height(&mut self, v: &ResolvedLineHeight) -> Handled<prop_tags::LineHeight> {
        self.text.line_height(v)
    }
    fn color(&mut self, v: &IssColor) -> Handled<prop_tags::Color> {
        self.text.color(v)
    }
    fn letter_spacing(&mut self, v: &f32) -> Handled<prop_tags::LetterSpacing> {
        self.text.letter_spacing(v)
    }
    fn word_spacing(&mut self, v: &f32) -> Handled<prop_tags::WordSpacing> {
        self.text.word_spacing(v)
    }
    fn font_family(&mut self, v: &SmallCow<FontFamilyEntry, 2>) -> Handled<prop_tags::FontFamily> {
        self.text.font_family(v)
    }
    fn font_weight(&mut self, v: &FontWeight) -> Handled<prop_tags::FontWeight> {
        self.text.font_weight(v)
    }
    fn font_style(&mut self, v: &FontStyle) -> Handled<prop_tags::FontStyle> {
        self.text.font_style(v)
    }
    fn font_stretch(&mut self, v: &FontStretch) -> Handled<prop_tags::FontStretch> {
        self.text.font_stretch(v)
    }
    fn font_variant_numeric(
        &mut self,
        v: &FontVariantNumeric,
    ) -> Handled<prop_tags::FontVariantNumeric> {
        self.text.font_variant_numeric(v)
    }
    fn font_features(&mut self, v: &SmallCopyCow<FontFeatureTag, 4>) -> Handled<prop_tags::FontFeatures> {
        self.text.font_features(v)
    }
    fn font_smoothing(&mut self, v: &Option<FontSmoothing>) -> Handled<prop_tags::FontSmoothing> {
        self.text.font_smoothing(v)
    }
    fn text_align(&mut self, v: &TextAlign) -> Handled<prop_tags::TextAlign> {
        self.text.text_align(v)
    }
    fn text_transform(&mut self, v: &TextTransform) -> Handled<prop_tags::TextTransform> {
        self.text.text_transform(v)
    }
    fn text_wrap(&mut self, v: &TextWrap) -> Handled<prop_tags::TextWrap> {
        self.text.text_wrap(v)
    }
    fn white_space(&mut self, v: &WhiteSpace) -> Handled<prop_tags::WhiteSpace> {
        self.text.white_space(v)
    }
    fn word_break(&mut self, v: &WordBreak) -> Handled<prop_tags::WordBreak> {
        self.text.word_break(v)
    }
    fn overflow_wrap(&mut self, v: &OverflowWrap) -> Handled<prop_tags::OverflowWrap> {
        self.text.overflow_wrap(v)
    }
    fn hyphens(&mut self, v: &Hyphens) -> Handled<prop_tags::Hyphens> {
        self.text.hyphens(v)
    }
    fn text_indent(&mut self, v: &f32) -> Handled<prop_tags::TextIndent> {
        self.text.text_indent(v)
    }
    fn tab_size(&mut self, v: &u8) -> Handled<prop_tags::TabSize> {
        self.text.tab_size(v)
    }
    fn list_style_type(&mut self, v: &ResolvedListStyleType) -> Handled<prop_tags::ListStyleType> {
        self.text.list_style_type(v)
    }
    fn list_style_position(
        &mut self,
        v: &ListStylePosition,
    ) -> Handled<prop_tags::ListStylePosition> {
        self.text.list_style_position(v)
    }
    fn list_style_image(
        &mut self,
        v: &Option<ResolvedImageSource>,
    ) -> Handled<prop_tags::ListStyleImage> {
        self.text.list_style_image(v)
    }
}

impl InteractionStyleSink for IssRuntime {
    fn visibility(&mut self, v: &Visibility) -> Handled<prop_tags::Visibility> {
        self.interaction.visibility(v)
    }
    fn pointer_events(&mut self, v: &PointerEvents) -> Handled<prop_tags::PointerEvents> {
        self.interaction.pointer_events(v)
    }
    fn cursor(&mut self, v: &ResolvedCursor) -> Handled<prop_tags::Cursor> {
        self.interaction.cursor(v)
    }
    fn user_select(&mut self, v: &UserSelect) -> Handled<prop_tags::UserSelect> {
        self.interaction.user_select(v)
    }
    fn color_scheme(&mut self, v: &ColorScheme) -> Handled<prop_tags::ColorScheme> {
        self.interaction.color_scheme(v)
    }
    fn accent_color(&mut self, v: &Option<IssColor>) -> Handled<prop_tags::AccentColor> {
        self.interaction.accent_color(v)
    }
    fn caret_color(&mut self, v: &Option<IssColor>) -> Handled<prop_tags::CaretColor> {
        self.interaction.caret_color(v)
    }
    fn forced_color_adjust(
        &mut self,
        v: &ForcedColorAdjust,
    ) -> Handled<prop_tags::ForcedColorAdjust> {
        self.interaction.forced_color_adjust(v)
    }
    fn appearance(&mut self, v: &Appearance) -> Handled<prop_tags::Appearance> {
        self.interaction.appearance(v)
    }
    fn field_sizing(&mut self, v: &FieldSizing) -> Handled<prop_tags::FieldSizing> {
        self.interaction.field_sizing(v)
    }
    fn resize(&mut self, v: &Resize) -> Handled<prop_tags::Resize> {
        self.interaction.resize(v)
    }
    fn scroll_behavior(&mut self, v: &ScrollBehavior) -> Handled<prop_tags::ScrollBehavior> {
        self.interaction.scroll_behavior(v)
    }
    fn scrollbar_color(
        &mut self,
        v: &ResolvedScrollbarColors,
    ) -> Handled<prop_tags::ScrollbarColor> {
        self.interaction.scrollbar_color(v)
    }
    fn scrollbar_width(&mut self, v: &ScrollbarWidth) -> Handled<prop_tags::ScrollbarWidth> {
        self.interaction.scrollbar_width(v)
    }
    fn scrollbar_gutter(&mut self, v: &ScrollbarGutter) -> Handled<prop_tags::ScrollbarGutter> {
        self.interaction.scrollbar_gutter(v)
    }
    fn scroll_margin_top(&mut self, v: &ResolvedLength) -> Handled<prop_tags::ScrollMarginTop> {
        self.interaction.scroll_margin_top(v)
    }
    fn scroll_margin_right(&mut self, v: &ResolvedLength) -> Handled<prop_tags::ScrollMarginRight> {
        self.interaction.scroll_margin_right(v)
    }
    fn scroll_margin_bottom(
        &mut self,
        v: &ResolvedLength,
    ) -> Handled<prop_tags::ScrollMarginBottom> {
        self.interaction.scroll_margin_bottom(v)
    }
    fn scroll_margin_left(&mut self, v: &ResolvedLength) -> Handled<prop_tags::ScrollMarginLeft> {
        self.interaction.scroll_margin_left(v)
    }
    fn scroll_padding_top(&mut self, v: &ResolvedLength) -> Handled<prop_tags::ScrollPaddingTop> {
        self.interaction.scroll_padding_top(v)
    }
    fn scroll_padding_right(
        &mut self,
        v: &ResolvedLength,
    ) -> Handled<prop_tags::ScrollPaddingRight> {
        self.interaction.scroll_padding_right(v)
    }
    fn scroll_padding_bottom(
        &mut self,
        v: &ResolvedLength,
    ) -> Handled<prop_tags::ScrollPaddingBottom> {
        self.interaction.scroll_padding_bottom(v)
    }
    fn scroll_padding_left(&mut self, v: &ResolvedLength) -> Handled<prop_tags::ScrollPaddingLeft> {
        self.interaction.scroll_padding_left(v)
    }
    fn scroll_snap_align(&mut self, v: &ScrollSnapAlign) -> Handled<prop_tags::ScrollSnapAlign> {
        self.interaction.scroll_snap_align(v)
    }
    fn scroll_snap_stop(&mut self, v: &ScrollSnapStop) -> Handled<prop_tags::ScrollSnapStop> {
        self.interaction.scroll_snap_stop(v)
    }
    fn scroll_snap_type(&mut self, v: &ScrollSnapType) -> Handled<prop_tags::ScrollSnapType> {
        self.interaction.scroll_snap_type(v)
    }
    fn scroll_snap_strictness(
        &mut self,
        v: &ScrollSnapStrictness,
    ) -> Handled<prop_tags::ScrollSnapStrictness> {
        self.interaction.scroll_snap_strictness(v)
    }
    fn touch_action(&mut self, v: &TouchAction) -> Handled<prop_tags::TouchAction> {
        self.interaction.touch_action(v)
    }
    fn sr_only(&mut self, v: &bool) -> Handled<prop_tags::SrOnly> {
        self.interaction.sr_only(v)
    }
}

impl AnimationStyleSink for IssRuntime {
    fn transition_property(
        &mut self,
        v: &ResolvedTransitionTarget,
    ) -> Handled<prop_tags::TransitionProperty> {
        self.animation.transition_property(v)
    }
    fn transition_behavior(
        &mut self,
        v: &TransitionBehavior,
    ) -> Handled<prop_tags::TransitionBehavior> {
        self.animation.transition_behavior(v)
    }
    fn transition_duration(&mut self, v: &f32) -> Handled<prop_tags::TransitionDuration> {
        self.animation.transition_duration(v)
    }
    fn transition_delay(&mut self, v: &f32) -> Handled<prop_tags::TransitionDelay> {
        self.animation.transition_delay(v)
    }
    fn transition_timing(&mut self, v: &EasingSpec) -> Handled<prop_tags::TransitionTiming> {
        self.animation.transition_timing(v)
    }
    fn animation(&mut self, v: &ResolvedAnimationSpec) -> Handled<prop_tags::Animation> {
        self.animation.animation(v)
    }
}

impl VerifiedRuntime for IssRuntime {}
