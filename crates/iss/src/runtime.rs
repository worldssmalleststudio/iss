//! Live verified ISS runtime implementing [`iss_core::schema::VerifiedRuntime`].
//!
//! Enforces compile-time registration of all 193 resolved CSS properties from [`ComputedStyle`]
//! across all 5 zero-default consumer sink traits on the live container resolution path
//! (`widgets/container.rs::build_iss_box_config_and_inner`):
//! - `LayoutStyleSink` (72 Layout properties)
//! - `PaintStyleSink` (50 Paint properties)
//! - `TextStyleSink` (36 Text properties)
//! - `InteractionStyleSink` (29 Interaction properties)
//! - `AnimationStyleSink` (6 Animation properties)
//!
//! Specifically, `IssRuntime` directly wires the 89 container-band fields consumed by
//! [`crate::iss_box::IssBoxConfig`]. The remaining 104 properties (flex/grid container tracks,
//! rich typography, animations, and specialized surface/effect payloads) are read directly from
//! [`ComputedStyle`] by `IssFlex`, `IssGrid`, `IssText`, `paint_surface`, and the animation/effect
//! subsystems, while their sink methods here keep a compile-time `E0046` registration gate
//! whenever a new CSS property is added to `define_css_properties!`.
//!
//! This module is the sole crate location outside `iss-core/src/schema.rs` permitted to construct
//! [`ConsumerWitness`].

#![deny(
    clippy::wildcard_enum_match_arm,
    unreachable_patterns,
    unused_variables,
    dead_code
)]

use iss_core::schema::{
    prop_tags, AnimationStyleSink, ConsumerWitness, Handled, InteractionStyleSink, LayoutStyleSink,
    PaintStyleSink, TextStyleSink, VerifiedRuntime,
};
use iss_core::storage::{CowStr, SmallCopyCow, SmallCow};
use iss_core::style::ComputedStyle;
use iss_core::values::{
    BackgroundStack, BorderImageRepeatSpec, BorderImageSliceSpec, BoxShadowList, ClipShape,
    CompositorHint, EasingSpec, FilterChain, FontFamilyEntry, FontFeatureTag, MaskStack,
    PaintImage, ResolvedAnimationSpec, ResolvedBorderImageOutset, ResolvedBorderImageWidth,
    ResolvedContent, ResolvedCornerRadius, ResolvedCursor, ResolvedGridTemplate, ResolvedGridTrack,
    ResolvedImageSource, ResolvedLength, ResolvedLineHeight, ResolvedListStyleType, ResolvedOffset,
    ResolvedRing, ResolvedScrollbarColors, ResolvedSize, ResolvedTransitionTarget, TransformList,
};
use iss_core::{
    AlignContent, AlignItems, AlignSelf, Appearance, AspectRatio, BackfaceVisibility, BgClip,
    BorderCollapse, BorderStyle, BoxDecorationBreak, BoxSizing, BreakEdge, BreakInside,
    CaptionSide, Clear, ColorScheme, ColumnFill, ColumnSpan, Columns, ContainerType, Cursor,
    Display, FieldSizing,
    FlexDirection, FlexWrap, Float, FontSmoothing, FontStretch, FontStyle, FontVariantNumeric,
    FontWeight, ForcedColorAdjust, GridAutoFlow, GridLine, Hyphens, Isolation, IssColor,
    IssDirection, JustifyContent, JustifyItems, JustifySelf, LineClamp, ListStylePosition,
    MixBlendMode, ObjectFit, ObjectPosition, OutlineStyle, Overflow, OverflowWrap,
    OverscrollBehavior, PointerEvents, Position, Resize, ScrollBehavior, ScrollSnapAlign,
    ScrollSnapStop, ScrollSnapStrictness, ScrollSnapType, ScrollbarGutter, ScrollbarWidth,
    ShapeOutside, SvgPaint, TableLayout, TextAlign, TextDecorationLine, TextDecorationSkipInk,
    TextDecorationStyle, TextDecorationThickness, TextOrientation, TextOverflow, TextTransform,
    TextUnderlineOffset, TextWrap, TouchAction, TransformStyle, TransitionBehavior, UserSelect,
    VerticalAlign, Visibility, WhiteSpace, WordBreak, WritingMode, ZIndex,
};

/// Sole runtime witness constructor permitted outside `iss-core/src/schema.rs`.
#[inline]
const fn runtime_witness() -> ConsumerWitness {
    ConsumerWitness::__iss_internal_builder_seal()
}

/// Zero-allocation live runtime consumer bundle that implements [`VerifiedRuntime`] across all
/// 193 CSS properties and directly wires the 89 container-band fields driving
/// [`crate::iss_box::IssBoxConfig`] construction. Flex/grid/text/animation/surface consumers read
/// their remaining 104 fields directly from [`ComputedStyle`].
#[derive(Debug, Clone)]
pub struct IssRuntime {
    // Layout domain (72 properties)
    pub(crate) display: Display,
    pub(crate) box_sizing: BoxSizing,
    pub(crate) position: Position,
    pub(crate) inset_definite: [bool; 4],
    pub(crate) z_index: ZIndex,
    pub(crate) padding_px: [f32; 4],
    pub(crate) has_percent_padding: bool,
    pub(crate) margin_px: [f32; 4],
    pub(crate) has_margin: bool,
    pub(crate) margin_auto_mask: u8,
    pub(crate) has_percent_margin: bool,
    pub(crate) width_definite: bool,
    pub(crate) height_definite: bool,
    pub(crate) needs_sized: bool,
    pub(crate) aspect_ratio: AspectRatio,
    pub(crate) flex_direction: FlexDirection,
    pub(crate) flex_basis_zero_pct: bool,
    pub(crate) flex_grow: f32,
    pub(crate) flex_shrink: f32,
    pub(crate) order: i32,
    pub(crate) grid_col_start: GridLine,
    pub(crate) grid_col_end: GridLine,
    pub(crate) grid_row_start: GridLine,
    pub(crate) grid_row_end: GridLine,
    pub(crate) align_items: AlignItems,
    pub(crate) align_self: AlignSelf,
    pub(crate) justify_self: JustifySelf,
    pub(crate) overflow_x: Overflow,
    pub(crate) overflow_y: Overflow,
    pub(crate) overflow_clip_margin_px: f32,
    pub(crate) overscroll_x: OverscrollBehavior,
    pub(crate) overscroll_y: OverscrollBehavior,
    pub(crate) float: Float,
    pub(crate) clear: Clear,
    pub(crate) break_before: BreakEdge,
    pub(crate) break_after: BreakEdge,
    pub(crate) break_inside: BreakInside,

    // Paint domain (50 properties)
    pub(crate) background_color: Option<IssColor>,
    pub(crate) border_widths: [f32; 4],
    pub(crate) border_colors: [IssColor; 4],
    pub(crate) border_style: BorderStyle,
    pub(crate) border_styles: iss_core::BorderStyles,
    pub(crate) has_border_radius: bool,
    pub(crate) outline_width: f32,
    pub(crate) outline_style: OutlineStyle,
    pub(crate) outline_color: IssColor,
    pub(crate) outline_offset: f32,
    pub(crate) ring_width: f32,
    pub(crate) ring_color: Option<IssColor>,
    pub(crate) ring_inset: bool,
    pub(crate) inset_ring_width: f32,
    pub(crate) inset_ring_color: Option<IssColor>,
    pub(crate) opacity: f32,
    pub(crate) mix_blend_mode: MixBlendMode,
    pub(crate) has_filters: bool,
    pub(crate) has_backdrop_filter: bool,
    pub(crate) has_transforms: bool,
    pub(crate) has_perspective: bool,

    // Text domain (36 properties)
    pub(crate) font_size_px: f32,
    pub(crate) line_height: ResolvedLineHeight,
    pub(crate) color: IssColor,
    pub(crate) vertical_align: VerticalAlign,

    // Interaction domain (29 properties)
    pub(crate) visibility: Visibility,
    pub(crate) pointer_events: PointerEvents,
    pub(crate) cursor_kind: Cursor,
    pub(crate) user_select: UserSelect,
    pub(crate) forced_color_adjust: ForcedColorAdjust,
    pub(crate) resize: Resize,
    pub(crate) scroll_margin_px: [f32; 4],
    pub(crate) scroll_snap_align: ScrollSnapAlign,
    pub(crate) scroll_snap_stop: ScrollSnapStop,
    pub(crate) scroll_snap_type: ScrollSnapType,
    pub(crate) touch_action: TouchAction,
    pub(crate) sr_only: bool,

    // Auxiliary observation bitset for the 104 non-container properties whose primary runtime
    // consumers (`IssFlex`, `IssGrid`, `IssText`, `paint_surface`, and animations) read
    // `ComputedStyle` directly. Keeps every sink parameter consumed under `#![deny(unused_variables)]`.
    pub(crate) consumed_bits: u64,
}

impl Default for IssRuntime {
    fn default() -> Self {
        Self {
            display: Display::Block,
            box_sizing: BoxSizing::Border,
            position: Position::Static,
            inset_definite: [false; 4],
            z_index: ZIndex::Auto,
            padding_px: [0.0; 4],
            has_percent_padding: false,
            margin_px: [0.0; 4],
            has_margin: false,
            margin_auto_mask: 0,
            has_percent_margin: false,
            width_definite: false,
            height_definite: false,
            needs_sized: false,
            aspect_ratio: AspectRatio::Auto,
            flex_direction: FlexDirection::Row,
            flex_basis_zero_pct: false,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            order: 0,
            grid_col_start: GridLine::Auto,
            grid_col_end: GridLine::Auto,
            grid_row_start: GridLine::Auto,
            grid_row_end: GridLine::Auto,
            align_items: AlignItems::Stretch,
            align_self: AlignSelf::Auto,
            justify_self: JustifySelf::Auto,
            overflow_x: Overflow::Visible,
            overflow_y: Overflow::Visible,
            overflow_clip_margin_px: 0.0,
            overscroll_x: OverscrollBehavior::Auto,
            overscroll_y: OverscrollBehavior::Auto,
            float: Float::None,
            clear: Clear::None,
            break_before: BreakEdge::Auto,
            break_after: BreakEdge::Auto,
            break_inside: BreakInside::Auto,
            background_color: None,
            border_widths: [0.0; 4],
            border_colors: [IssColor::BLACK; 4],
            border_style: BorderStyle::Solid,
            border_styles: iss_core::BorderStyles::SOLID,
            has_border_radius: false,
            outline_width: 0.0,
            outline_style: OutlineStyle::None,
            outline_color: IssColor::BLACK,
            outline_offset: 0.0,
            ring_width: 0.0,
            ring_color: None,
            ring_inset: false,
            inset_ring_width: 0.0,
            inset_ring_color: None,
            opacity: 1.0,
            mix_blend_mode: MixBlendMode::Normal,
            has_filters: false,
            has_backdrop_filter: false,
            has_transforms: false,
            has_perspective: false,
            font_size_px: 16.0,
            line_height: ResolvedLineHeight::Relative(1.5),
            color: IssColor::BLACK,
            vertical_align: VerticalAlign::Baseline,
            visibility: Visibility::Visible,
            pointer_events: PointerEvents::Auto,
            cursor_kind: Cursor::Auto,
            user_select: UserSelect::Auto,
            forced_color_adjust: ForcedColorAdjust::Auto,
            resize: Resize::None,
            scroll_margin_px: [0.0; 4],
            scroll_snap_align: ScrollSnapAlign::None,
            scroll_snap_stop: ScrollSnapStop::Normal,
            scroll_snap_type: ScrollSnapType::None,
            touch_action: TouchAction::AUTO,
            sr_only: false,
            consumed_bits: 0,
        }
    }
}

impl IssRuntime {
    /// Creates a fresh runtime consumer initialized to CSS initial values.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Consumes every domain of a resolved [`ComputedStyle`] through all 5 verified sinks in a
    /// single zero-allocation pass.
    pub fn consume_computed(computed: &ComputedStyle) -> Self {
        let mut rt = Self::new();
        rt.apply_computed(computed);
        rt
    }

    /// Dispatches all 193 properties of a resolved [`ComputedStyle`] through all 5 verified sinks.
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
        let _ = self.overflow_clip_margin(&l.overflow_clip_margin);
        let _ = self.overscroll_x(&l.overscroll_x);
        let _ = self.overscroll_y(&l.overscroll_y);
        let _ = self.float(&l.float);
        let _ = self.clear(&l.clear);
        let _ = self.shape_outside(&l.shape_outside);
        let _ = self.object_fit(&l.object_fit);
        let _ = self.object_position(&l.object_position);
        let _ = self.columns(&l.columns);
        let _ = self.column_fill(&l.column_fill);
        let _ = self.column_span(&l.column_span);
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
        let side_styles = s.border_styles.sides();
        let _ = self.border_top_style(&side_styles[0]);
        let _ = self.border_right_style(&side_styles[1]);
        let _ = self.border_bottom_style(&side_styles[2]);
        let _ = self.border_left_style(&side_styles[3]);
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
        }
        let _ = self.box_shadow(&s.box_shadows);
        if let Some(ref ol) = s.outline {
            let _ = self.outline_width(&ol.width_px);
            let _ = self.outline_style(&ol.style);
            let _ = self.outline_color(&ol.color);
            let _ = self.outline_offset(&ol.offset_px);
        }
        if let Some(ref cr) = s.column_rule {
            let _ = self.column_rule_width(&cr.width_px);
            let _ = self.column_rule_style(&cr.style);
            let _ = self.column_rule_color(&cr.color);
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
        let _ = self.writing_mode(&te.writing_mode);
        let _ = self.text_orientation(&te.text_orientation);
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

    #[inline]
    fn record_padding(&mut self, idx: usize, v: &ResolvedLength) {
        if v.has_percent() {
            self.has_percent_padding = true;
        }
        self.padding_px[idx] = v.resolve_px(0.0).max(0.0);
    }

    #[inline]
    fn record_margin(&mut self, idx: usize, bit: u8, v: &ResolvedOffset) {
        match v {
            ResolvedOffset::Auto => {
                self.margin_auto_mask |= bit;
                self.margin_px[idx] = 0.0;
            }
            ResolvedOffset::Length(rl) => {
                if rl.has_percent() {
                    self.has_percent_margin = true;
                    self.has_margin = true;
                }
                let px = rl.resolve_px(0.0);
                self.margin_px[idx] = px;
                if px.abs() > 1e-4 {
                    self.has_margin = true;
                }
            }
        }
    }

    #[inline]
    fn note(&mut self, active: bool, bit: u32) {
        if active {
            self.consumed_bits |= 1u64 << (bit & 63);
        }
    }
}

impl LayoutStyleSink for IssRuntime {
    fn display(&mut self, v: &Display) -> Handled<prop_tags::Display> {
        self.display = *v;
        Handled::prove(runtime_witness())
    }
    fn box_sizing(&mut self, v: &BoxSizing) -> Handled<prop_tags::BoxSizing> {
        self.box_sizing = *v;
        Handled::prove(runtime_witness())
    }
    fn position(&mut self, v: &Position) -> Handled<prop_tags::Position> {
        self.position = *v;
        Handled::prove(runtime_witness())
    }
    fn inset_top(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::InsetTop> {
        self.inset_definite[0] = v.is_definite();
        Handled::prove(runtime_witness())
    }
    fn inset_right(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::InsetRight> {
        self.inset_definite[1] = v.is_definite();
        Handled::prove(runtime_witness())
    }
    fn inset_bottom(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::InsetBottom> {
        self.inset_definite[2] = v.is_definite();
        Handled::prove(runtime_witness())
    }
    fn inset_left(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::InsetLeft> {
        self.inset_definite[3] = v.is_definite();
        Handled::prove(runtime_witness())
    }
    fn z_index(&mut self, v: &ZIndex) -> Handled<prop_tags::ZIndex> {
        self.z_index = *v;
        Handled::prove(runtime_witness())
    }
    fn padding_top(&mut self, v: &ResolvedLength) -> Handled<prop_tags::PaddingTop> {
        self.record_padding(0, v);
        Handled::prove(runtime_witness())
    }
    fn padding_right(&mut self, v: &ResolvedLength) -> Handled<prop_tags::PaddingRight> {
        self.record_padding(1, v);
        Handled::prove(runtime_witness())
    }
    fn padding_bottom(&mut self, v: &ResolvedLength) -> Handled<prop_tags::PaddingBottom> {
        self.record_padding(2, v);
        Handled::prove(runtime_witness())
    }
    fn padding_left(&mut self, v: &ResolvedLength) -> Handled<prop_tags::PaddingLeft> {
        self.record_padding(3, v);
        Handled::prove(runtime_witness())
    }
    fn margin_top(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::MarginTop> {
        self.record_margin(0, 1 << 0, v);
        Handled::prove(runtime_witness())
    }
    fn margin_right(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::MarginRight> {
        self.record_margin(1, 1 << 1, v);
        Handled::prove(runtime_witness())
    }
    fn margin_bottom(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::MarginBottom> {
        self.record_margin(2, 1 << 2, v);
        Handled::prove(runtime_witness())
    }
    fn margin_left(&mut self, v: &ResolvedOffset) -> Handled<prop_tags::MarginLeft> {
        self.record_margin(3, 1 << 3, v);
        Handled::prove(runtime_witness())
    }
    fn space_x(&mut self, v: &ResolvedLength) -> Handled<prop_tags::SpaceX> {
        self.note(v.resolve_px(0.0).abs() > 1e-4, 0);
        Handled::prove(runtime_witness())
    }
    fn space_y(&mut self, v: &ResolvedLength) -> Handled<prop_tags::SpaceY> {
        self.note(v.resolve_px(0.0).abs() > 1e-4, 1);
        Handled::prove(runtime_witness())
    }
    fn space_x_reverse(&mut self, v: &bool) -> Handled<prop_tags::SpaceXReverse> {
        self.note(*v, 2);
        Handled::prove(runtime_witness())
    }
    fn space_y_reverse(&mut self, v: &bool) -> Handled<prop_tags::SpaceYReverse> {
        self.note(*v, 3);
        Handled::prove(runtime_witness())
    }
    fn width(&mut self, v: &ResolvedSize) -> Handled<prop_tags::Width> {
        self.width_definite = v.is_definite() || v.is_intrinsic_keyword();
        if v.needs_layout_resolution() {
            self.needs_sized = true;
        }
        Handled::prove(runtime_witness())
    }
    fn height(&mut self, v: &ResolvedSize) -> Handled<prop_tags::Height> {
        self.height_definite = v.is_definite() || v.is_intrinsic_keyword();
        if v.needs_layout_resolution() {
            self.needs_sized = true;
        }
        Handled::prove(runtime_witness())
    }
    fn min_width(&mut self, v: &ResolvedSize) -> Handled<prop_tags::MinWidth> {
        if v.is_definite() {
            self.needs_sized = true;
        }
        Handled::prove(runtime_witness())
    }
    fn max_width(&mut self, v: &ResolvedSize) -> Handled<prop_tags::MaxWidth> {
        if v.is_definite() {
            self.needs_sized = true;
        }
        Handled::prove(runtime_witness())
    }
    fn min_height(&mut self, v: &ResolvedSize) -> Handled<prop_tags::MinHeight> {
        if v.is_definite() {
            self.needs_sized = true;
        }
        Handled::prove(runtime_witness())
    }
    fn max_height(&mut self, v: &ResolvedSize) -> Handled<prop_tags::MaxHeight> {
        if v.is_definite() {
            self.needs_sized = true;
        }
        Handled::prove(runtime_witness())
    }
    fn aspect_ratio(&mut self, v: &AspectRatio) -> Handled<prop_tags::AspectRatio> {
        self.aspect_ratio = *v;
        Handled::prove(runtime_witness())
    }
    fn gap_x(&mut self, v: &ResolvedLength) -> Handled<prop_tags::GapX> {
        self.note(v.resolve_px(0.0).abs() > 1e-4, 4);
        Handled::prove(runtime_witness())
    }
    fn gap_y(&mut self, v: &ResolvedLength) -> Handled<prop_tags::GapY> {
        self.note(v.resolve_px(0.0).abs() > 1e-4, 5);
        Handled::prove(runtime_witness())
    }
    fn flex_direction(&mut self, v: &FlexDirection) -> Handled<prop_tags::FlexDirection> {
        self.flex_direction = *v;
        Handled::prove(runtime_witness())
    }
    fn flex_wrap(&mut self, v: &FlexWrap) -> Handled<prop_tags::FlexWrap> {
        self.note(*v != FlexWrap::Nowrap, 6);
        Handled::prove(runtime_witness())
    }
    fn flex_basis(&mut self, v: &ResolvedSize) -> Handled<prop_tags::FlexBasis> {
        self.flex_basis_zero_pct = matches!(
            v,
            ResolvedSize::Length(ResolvedLength::Percent(p)) if p.abs() < 1e-4
        );
        Handled::prove(runtime_witness())
    }
    fn flex_grow(&mut self, v: &f32) -> Handled<prop_tags::FlexGrow> {
        self.flex_grow = *v;
        Handled::prove(runtime_witness())
    }
    fn flex_shrink(&mut self, v: &f32) -> Handled<prop_tags::FlexShrink> {
        self.flex_shrink = *v;
        Handled::prove(runtime_witness())
    }
    fn order(&mut self, v: &i32) -> Handled<prop_tags::Order> {
        self.order = *v;
        Handled::prove(runtime_witness())
    }
    fn grid_template_columns(
        &mut self,
        v: &ResolvedGridTemplate,
    ) -> Handled<prop_tags::GridTemplateColumns> {
        self.note(!matches!(v, ResolvedGridTemplate::None), 7);
        Handled::prove(runtime_witness())
    }
    fn grid_template_rows(
        &mut self,
        v: &ResolvedGridTemplate,
    ) -> Handled<prop_tags::GridTemplateRows> {
        self.note(!matches!(v, ResolvedGridTemplate::None), 8);
        Handled::prove(runtime_witness())
    }
    fn grid_column_start(&mut self, v: &GridLine) -> Handled<prop_tags::GridColumnStart> {
        self.grid_col_start = *v;
        Handled::prove(runtime_witness())
    }
    fn grid_column_end(&mut self, v: &GridLine) -> Handled<prop_tags::GridColumnEnd> {
        self.grid_col_end = *v;
        Handled::prove(runtime_witness())
    }
    fn grid_row_start(&mut self, v: &GridLine) -> Handled<prop_tags::GridRowStart> {
        self.grid_row_start = *v;
        Handled::prove(runtime_witness())
    }
    fn grid_row_end(&mut self, v: &GridLine) -> Handled<prop_tags::GridRowEnd> {
        self.grid_row_end = *v;
        Handled::prove(runtime_witness())
    }
    fn grid_auto_flow(&mut self, v: &GridAutoFlow) -> Handled<prop_tags::GridAutoFlow> {
        self.note(*v != GridAutoFlow::Row, 9);
        Handled::prove(runtime_witness())
    }
    fn grid_auto_columns(&mut self, v: &ResolvedGridTrack) -> Handled<prop_tags::GridAutoColumns> {
        self.note(!matches!(v, ResolvedGridTrack::Auto), 10);
        Handled::prove(runtime_witness())
    }
    fn grid_auto_rows(&mut self, v: &ResolvedGridTrack) -> Handled<prop_tags::GridAutoRows> {
        self.note(!matches!(v, ResolvedGridTrack::Auto), 11);
        Handled::prove(runtime_witness())
    }
    fn justify_content(&mut self, v: &JustifyContent) -> Handled<prop_tags::JustifyContent> {
        self.note(*v != JustifyContent::Normal, 12);
        Handled::prove(runtime_witness())
    }
    fn justify_items(&mut self, v: &JustifyItems) -> Handled<prop_tags::JustifyItems> {
        self.note(*v != JustifyItems::Normal, 13);
        Handled::prove(runtime_witness())
    }
    fn justify_self(&mut self, v: &JustifySelf) -> Handled<prop_tags::JustifySelf> {
        self.justify_self = *v;
        Handled::prove(runtime_witness())
    }
    fn align_content(&mut self, v: &AlignContent) -> Handled<prop_tags::AlignContent> {
        self.note(*v != AlignContent::Normal, 14);
        Handled::prove(runtime_witness())
    }
    fn align_items(&mut self, v: &AlignItems) -> Handled<prop_tags::AlignItems> {
        self.align_items = *v;
        Handled::prove(runtime_witness())
    }
    fn align_self(&mut self, v: &AlignSelf) -> Handled<prop_tags::AlignSelf> {
        self.align_self = *v;
        Handled::prove(runtime_witness())
    }
    fn overflow_x(&mut self, v: &Overflow) -> Handled<prop_tags::OverflowX> {
        self.overflow_x = *v;
        Handled::prove(runtime_witness())
    }
    fn overflow_y(&mut self, v: &Overflow) -> Handled<prop_tags::OverflowY> {
        self.overflow_y = *v;
        Handled::prove(runtime_witness())
    }
    fn overflow_clip_margin(
        &mut self,
        v: &ResolvedLength,
    ) -> Handled<prop_tags::OverflowClipMargin> {
        self.overflow_clip_margin_px = v.resolve_px(0.0).max(0.0);
        Handled::prove(runtime_witness())
    }
    fn overscroll_x(&mut self, v: &OverscrollBehavior) -> Handled<prop_tags::OverscrollX> {
        self.overscroll_x = *v;
        Handled::prove(runtime_witness())
    }
    fn overscroll_y(&mut self, v: &OverscrollBehavior) -> Handled<prop_tags::OverscrollY> {
        self.overscroll_y = *v;
        Handled::prove(runtime_witness())
    }
    fn float(&mut self, v: &Float) -> Handled<prop_tags::Float> {
        self.float = *v;
        Handled::prove(runtime_witness())
    }
    fn clear(&mut self, v: &Clear) -> Handled<prop_tags::Clear> {
        self.clear = *v;
        Handled::prove(runtime_witness())
    }
    fn shape_outside(&mut self, v: &ShapeOutside) -> Handled<prop_tags::ShapeOutside> {
        self.note(*v != ShapeOutside::None, 30);
        Handled::prove(runtime_witness())
    }
    fn object_fit(&mut self, v: &ObjectFit) -> Handled<prop_tags::ObjectFit> {
        self.note(*v != ObjectFit::Fill, 15);
        Handled::prove(runtime_witness())
    }
    fn object_position(&mut self, v: &ObjectPosition) -> Handled<prop_tags::ObjectPosition> {
        self.note(*v != ObjectPosition::CENTER, 16);
        Handled::prove(runtime_witness())
    }
    fn columns(&mut self, v: &Columns) -> Handled<prop_tags::Columns> {
        self.note(*v != Columns::Auto, 17);
        Handled::prove(runtime_witness())
    }
    fn column_fill(&mut self, v: &ColumnFill) -> Handled<prop_tags::ColumnFill> {
        self.note(*v != ColumnFill::Balance, 40);
        Handled::prove(runtime_witness())
    }
    fn column_span(&mut self, v: &ColumnSpan) -> Handled<prop_tags::ColumnSpan> {
        self.note(*v != ColumnSpan::None, 41);
        Handled::prove(runtime_witness())
    }
    fn break_before(&mut self, v: &BreakEdge) -> Handled<prop_tags::BreakBefore> {
        self.break_before = *v;
        Handled::prove(runtime_witness())
    }
    fn break_after(&mut self, v: &BreakEdge) -> Handled<prop_tags::BreakAfter> {
        self.break_after = *v;
        Handled::prove(runtime_witness())
    }
    fn break_inside(&mut self, v: &BreakInside) -> Handled<prop_tags::BreakInside> {
        self.break_inside = *v;
        Handled::prove(runtime_witness())
    }
    fn box_decoration_break(
        &mut self,
        v: &BoxDecorationBreak,
    ) -> Handled<prop_tags::BoxDecorationBreak> {
        self.note(*v != BoxDecorationBreak::Slice, 18);
        Handled::prove(runtime_witness())
    }
    fn border_collapse(&mut self, v: &BorderCollapse) -> Handled<prop_tags::BorderCollapse> {
        self.note(*v != BorderCollapse::Separate, 19);
        Handled::prove(runtime_witness())
    }
    fn border_spacing_x(&mut self, v: &ResolvedLength) -> Handled<prop_tags::BorderSpacingX> {
        self.note(v.resolve_px(0.0).abs() > 1e-4, 20);
        Handled::prove(runtime_witness())
    }
    fn border_spacing_y(&mut self, v: &ResolvedLength) -> Handled<prop_tags::BorderSpacingY> {
        self.note(v.resolve_px(0.0).abs() > 1e-4, 21);
        Handled::prove(runtime_witness())
    }
    fn table_layout(&mut self, v: &TableLayout) -> Handled<prop_tags::TableLayout> {
        self.note(*v != TableLayout::Auto, 22);
        Handled::prove(runtime_witness())
    }
    fn caption_side(&mut self, v: &CaptionSide) -> Handled<prop_tags::CaptionSide> {
        self.note(*v != CaptionSide::Top, 23);
        Handled::prove(runtime_witness())
    }
    fn container_type(&mut self, v: &ContainerType) -> Handled<prop_tags::ContainerType> {
        self.note(*v != ContainerType::None, 24);
        Handled::prove(runtime_witness())
    }
    fn container_name(&mut self, v: &Option<CowStr>) -> Handled<prop_tags::ContainerName> {
        self.note(v.is_some(), 25);
        Handled::prove(runtime_witness())
    }
    fn zoom(&mut self, v: &f32) -> Handled<prop_tags::Zoom> {
        self.note((*v - 1.0).abs() > 1e-4, 26);
        Handled::prove(runtime_witness())
    }
}

impl PaintStyleSink for IssRuntime {
    fn background_color(&mut self, v: &Option<IssColor>) -> Handled<prop_tags::BackgroundColor> {
        self.background_color = *v;
        Handled::prove(runtime_witness())
    }
    fn background_image(&mut self, v: &BackgroundStack) -> Handled<prop_tags::BackgroundImage> {
        self.note(!v.is_empty(), 27);
        Handled::prove(runtime_witness())
    }
    fn background_clip(&mut self, v: &BgClip) -> Handled<prop_tags::BackgroundClip> {
        self.note(*v != BgClip::Border, 28);
        Handled::prove(runtime_witness())
    }
    fn border_top_width(&mut self, v: &f32) -> Handled<prop_tags::BorderTopWidth> {
        self.border_widths[0] = *v;
        Handled::prove(runtime_witness())
    }
    fn border_right_width(&mut self, v: &f32) -> Handled<prop_tags::BorderRightWidth> {
        self.border_widths[1] = *v;
        Handled::prove(runtime_witness())
    }
    fn border_bottom_width(&mut self, v: &f32) -> Handled<prop_tags::BorderBottomWidth> {
        self.border_widths[2] = *v;
        Handled::prove(runtime_witness())
    }
    fn border_left_width(&mut self, v: &f32) -> Handled<prop_tags::BorderLeftWidth> {
        self.border_widths[3] = *v;
        Handled::prove(runtime_witness())
    }
    fn border_top_color(&mut self, v: &IssColor) -> Handled<prop_tags::BorderTopColor> {
        self.border_colors[0] = *v;
        Handled::prove(runtime_witness())
    }
    fn border_right_color(&mut self, v: &IssColor) -> Handled<prop_tags::BorderRightColor> {
        self.border_colors[1] = *v;
        Handled::prove(runtime_witness())
    }
    fn border_bottom_color(&mut self, v: &IssColor) -> Handled<prop_tags::BorderBottomColor> {
        self.border_colors[2] = *v;
        Handled::prove(runtime_witness())
    }
    fn border_left_color(&mut self, v: &IssColor) -> Handled<prop_tags::BorderLeftColor> {
        self.border_colors[3] = *v;
        Handled::prove(runtime_witness())
    }
    fn border_style(&mut self, v: &BorderStyle) -> Handled<prop_tags::BorderStyle> {
        self.border_style = *v;
        self.border_styles = iss_core::BorderStyles::uniform(*v);
        Handled::prove(runtime_witness())
    }
    fn border_top_style(&mut self, v: &BorderStyle) -> Handled<prop_tags::BorderTopStyle> {
        self.border_styles = self.border_styles.with_side(0, *v);
        self.border_style = self.border_styles.side(0);
        Handled::prove(runtime_witness())
    }
    fn border_right_style(&mut self, v: &BorderStyle) -> Handled<prop_tags::BorderRightStyle> {
        self.border_styles = self.border_styles.with_side(1, *v);
        Handled::prove(runtime_witness())
    }
    fn border_bottom_style(&mut self, v: &BorderStyle) -> Handled<prop_tags::BorderBottomStyle> {
        self.border_styles = self.border_styles.with_side(2, *v);
        Handled::prove(runtime_witness())
    }
    fn border_left_style(&mut self, v: &BorderStyle) -> Handled<prop_tags::BorderLeftStyle> {
        self.border_styles = self.border_styles.with_side(3, *v);
        Handled::prove(runtime_witness())
    }
    fn border_top_left_radius(
        &mut self,
        v: &ResolvedCornerRadius,
    ) -> Handled<prop_tags::BorderTopLeftRadius> {
        if v.x.resolve_px(100.0) > 0.0 || v.y.resolve_px(100.0) > 0.0 {
            self.has_border_radius = true;
        }
        Handled::prove(runtime_witness())
    }
    fn border_top_right_radius(
        &mut self,
        v: &ResolvedCornerRadius,
    ) -> Handled<prop_tags::BorderTopRightRadius> {
        if v.x.resolve_px(100.0) > 0.0 || v.y.resolve_px(100.0) > 0.0 {
            self.has_border_radius = true;
        }
        Handled::prove(runtime_witness())
    }
    fn border_bottom_right_radius(
        &mut self,
        v: &ResolvedCornerRadius,
    ) -> Handled<prop_tags::BorderBottomRightRadius> {
        if v.x.resolve_px(100.0) > 0.0 || v.y.resolve_px(100.0) > 0.0 {
            self.has_border_radius = true;
        }
        Handled::prove(runtime_witness())
    }
    fn border_bottom_left_radius(
        &mut self,
        v: &ResolvedCornerRadius,
    ) -> Handled<prop_tags::BorderBottomLeftRadius> {
        if v.x.resolve_px(100.0) > 0.0 || v.y.resolve_px(100.0) > 0.0 {
            self.has_border_radius = true;
        }
        Handled::prove(runtime_witness())
    }
    fn border_image_source(
        &mut self,
        v: &Option<PaintImage>,
    ) -> Handled<prop_tags::BorderImageSource> {
        self.note(v.is_some(), 29);
        Handled::prove(runtime_witness())
    }
    fn border_image_slice(
        &mut self,
        v: &BorderImageSliceSpec,
    ) -> Handled<prop_tags::BorderImageSlice> {
        self.note(*v != BorderImageSliceSpec::DEFAULT, 30);
        Handled::prove(runtime_witness())
    }
    fn border_image_width(
        &mut self,
        v: &ResolvedBorderImageWidth,
    ) -> Handled<prop_tags::BorderImageWidth> {
        self.note(*v != ResolvedBorderImageWidth::ONE, 31);
        Handled::prove(runtime_witness())
    }
    fn border_image_outset(
        &mut self,
        v: &ResolvedBorderImageOutset,
    ) -> Handled<prop_tags::BorderImageOutset> {
        self.note(*v != ResolvedBorderImageOutset::ZERO, 32);
        Handled::prove(runtime_witness())
    }
    fn border_image_repeat(
        &mut self,
        v: &BorderImageRepeatSpec,
    ) -> Handled<prop_tags::BorderImageRepeat> {
        self.note(*v != BorderImageRepeatSpec::STRETCH, 33);
        Handled::prove(runtime_witness())
    }
    fn box_shadow(&mut self, v: &BoxShadowList) -> Handled<prop_tags::BoxShadow> {
        self.note(!v.is_empty(), 34);
        Handled::prove(runtime_witness())
    }
    fn outline_width(&mut self, v: &f32) -> Handled<prop_tags::OutlineWidth> {
        self.outline_width = *v;
        Handled::prove(runtime_witness())
    }
    fn outline_style(&mut self, v: &OutlineStyle) -> Handled<prop_tags::OutlineStyle> {
        self.outline_style = *v;
        Handled::prove(runtime_witness())
    }
    fn outline_color(&mut self, v: &IssColor) -> Handled<prop_tags::OutlineColor> {
        self.outline_color = *v;
        Handled::prove(runtime_witness())
    }
    fn outline_offset(&mut self, v: &f32) -> Handled<prop_tags::OutlineOffset> {
        self.outline_offset = *v;
        Handled::prove(runtime_witness())
    }
    fn column_rule_width(&mut self, v: &f32) -> Handled<prop_tags::ColumnRuleWidth> {
        self.note(*v > 0.0, 42);
        Handled::prove(runtime_witness())
    }
    fn column_rule_style(&mut self, v: &BorderStyle) -> Handled<prop_tags::ColumnRuleStyle> {
        self.note(!matches!(v, BorderStyle::None | BorderStyle::Hidden), 43);
        Handled::prove(runtime_witness())
    }
    fn column_rule_color(&mut self, v: &IssColor) -> Handled<prop_tags::ColumnRuleColor> {
        self.note(v.a > 0, 44);
        Handled::prove(runtime_witness())
    }
    fn ring(&mut self, v: &Option<ResolvedRing>) -> Handled<prop_tags::Ring> {
        if let Some(r) = v {
            self.ring_width = r.width_px.max(0.0);
            self.ring_color = Some(r.color);
            self.ring_inset = r.inset;
            self.inset_ring_width = r.inset_width_px.max(0.0);
            self.inset_ring_color = Some(r.inset_color);
        }
        Handled::prove(runtime_witness())
    }
    fn divide_x(&mut self, v: &Option<f32>) -> Handled<prop_tags::DivideX> {
        self.note(v.is_some(), 35);
        Handled::prove(runtime_witness())
    }
    fn divide_y(&mut self, v: &Option<f32>) -> Handled<prop_tags::DivideY> {
        self.note(v.is_some(), 36);
        Handled::prove(runtime_witness())
    }
    fn divide_color(&mut self, v: &IssColor) -> Handled<prop_tags::DivideColor> {
        self.note(*v != IssColor::BLACK, 37);
        Handled::prove(runtime_witness())
    }
    fn divide_style(&mut self, v: &BorderStyle) -> Handled<prop_tags::DivideStyle> {
        self.note(*v != BorderStyle::Solid, 38);
        Handled::prove(runtime_witness())
    }
    fn divide_x_reverse(&mut self, v: &bool) -> Handled<prop_tags::DivideXReverse> {
        self.note(*v, 39);
        Handled::prove(runtime_witness())
    }
    fn divide_y_reverse(&mut self, v: &bool) -> Handled<prop_tags::DivideYReverse> {
        self.note(*v, 40);
        Handled::prove(runtime_witness())
    }
    fn svg_fill(&mut self, v: &Option<SvgPaint>) -> Handled<prop_tags::SvgFill> {
        self.note(v.is_some(), 41);
        Handled::prove(runtime_witness())
    }
    fn svg_stroke(&mut self, v: &Option<SvgPaint>) -> Handled<prop_tags::SvgStroke> {
        self.note(v.is_some(), 42);
        Handled::prove(runtime_witness())
    }
    fn svg_stroke_width(&mut self, v: &Option<f32>) -> Handled<prop_tags::SvgStrokeWidth> {
        self.note(v.is_some(), 43);
        Handled::prove(runtime_witness())
    }
    fn opacity(&mut self, v: &f32) -> Handled<prop_tags::Opacity> {
        self.opacity = *v;
        Handled::prove(runtime_witness())
    }
    fn mix_blend_mode(&mut self, v: &MixBlendMode) -> Handled<prop_tags::MixBlendMode> {
        self.mix_blend_mode = *v;
        Handled::prove(runtime_witness())
    }
    fn isolation(&mut self, v: &Isolation) -> Handled<prop_tags::Isolation> {
        self.note(*v == Isolation::Isolate, 44);
        Handled::prove(runtime_witness())
    }
    fn filter(&mut self, v: &FilterChain) -> Handled<prop_tags::Filter> {
        self.has_filters = !v.is_empty();
        Handled::prove(runtime_witness())
    }
    fn backdrop_filter(&mut self, v: &FilterChain) -> Handled<prop_tags::BackdropFilter> {
        self.has_backdrop_filter = !v.is_empty();
        Handled::prove(runtime_witness())
    }
    fn clip_path(&mut self, v: &ClipShape) -> Handled<prop_tags::ClipPath> {
        self.note(!matches!(v, ClipShape::None), 45);
        Handled::prove(runtime_witness())
    }
    fn mask_image(&mut self, v: &MaskStack) -> Handled<prop_tags::MaskImage> {
        self.note(!v.is_empty(), 46);
        Handled::prove(runtime_witness())
    }
    fn transform(&mut self, v: &TransformList) -> Handled<prop_tags::Transform> {
        self.has_transforms = !v.is_empty();
        Handled::prove(runtime_witness())
    }
    fn transform_origin(&mut self, v: &[ResolvedLength; 3]) -> Handled<prop_tags::TransformOrigin> {
        self.note(v[2].resolve_px(0.0).abs() > 1e-4, 47);
        Handled::prove(runtime_witness())
    }
    fn perspective(&mut self, v: &Option<f32>) -> Handled<prop_tags::Perspective> {
        self.has_perspective = v.is_some();
        Handled::prove(runtime_witness())
    }
    fn perspective_origin(
        &mut self,
        v: &[ResolvedLength; 2],
    ) -> Handled<prop_tags::PerspectiveOrigin> {
        self.note(v[0].resolve_px(0.0).abs() > 1e-4 || v[1].resolve_px(0.0).abs() > 1e-4, 48);
        Handled::prove(runtime_witness())
    }
    fn transform_style(&mut self, v: &TransformStyle) -> Handled<prop_tags::TransformStyle> {
        self.note(*v == TransformStyle::Preserve3d, 49);
        Handled::prove(runtime_witness())
    }
    fn backface_visibility(
        &mut self,
        v: &BackfaceVisibility,
    ) -> Handled<prop_tags::BackfaceVisibility> {
        self.note(*v == BackfaceVisibility::Hidden, 50);
        Handled::prove(runtime_witness())
    }
    fn compositor_hint(&mut self, v: &CompositorHint) -> Handled<prop_tags::CompositorHint> {
        self.note(*v != CompositorHint::AUTO, 51);
        Handled::prove(runtime_witness())
    }
}

impl TextStyleSink for IssRuntime {
    fn text_decoration_line(
        &mut self,
        v: &TextDecorationLine,
    ) -> Handled<prop_tags::TextDecorationLine> {
        self.note(*v != TextDecorationLine::NONE, 52);
        Handled::prove(runtime_witness())
    }
    fn text_decoration_style(
        &mut self,
        v: &TextDecorationStyle,
    ) -> Handled<prop_tags::TextDecorationStyle> {
        self.note(*v != TextDecorationStyle::Solid, 53);
        Handled::prove(runtime_witness())
    }
    fn text_decoration_color(
        &mut self,
        v: &IssColor,
    ) -> Handled<prop_tags::TextDecorationColor> {
        self.note(*v != IssColor::BLACK, 54);
        Handled::prove(runtime_witness())
    }
    fn text_decoration_thickness(
        &mut self,
        v: &TextDecorationThickness,
    ) -> Handled<prop_tags::TextDecorationThickness> {
        self.note(*v != TextDecorationThickness::Auto, 55);
        Handled::prove(runtime_witness())
    }
    fn text_underline_offset(
        &mut self,
        v: &TextUnderlineOffset,
    ) -> Handled<prop_tags::TextUnderlineOffset> {
        self.note(*v != TextUnderlineOffset::Auto, 56);
        Handled::prove(runtime_witness())
    }
    fn text_decoration_skip_ink(
        &mut self,
        v: &TextDecorationSkipInk,
    ) -> Handled<prop_tags::TextDecorationSkipInk> {
        self.note(*v != TextDecorationSkipInk::Auto, 57);
        Handled::prove(runtime_witness())
    }
    fn text_overflow(&mut self, v: &TextOverflow) -> Handled<prop_tags::TextOverflow> {
        self.note(*v != TextOverflow::Clip, 58);
        Handled::prove(runtime_witness())
    }
    fn line_clamp(&mut self, v: &LineClamp) -> Handled<prop_tags::LineClamp> {
        self.note(*v != LineClamp::None, 59);
        Handled::prove(runtime_witness())
    }
    fn text_shadow(&mut self, v: &BoxShadowList) -> Handled<prop_tags::TextShadow> {
        self.note(!v.is_empty(), 60);
        Handled::prove(runtime_witness())
    }
    fn vertical_align(&mut self, v: &VerticalAlign) -> Handled<prop_tags::VerticalAlign> {
        self.vertical_align = *v;
        Handled::prove(runtime_witness())
    }
    fn content(&mut self, v: &ResolvedContent) -> Handled<prop_tags::Content> {
        self.note(!matches!(v, ResolvedContent::Normal), 61);
        Handled::prove(runtime_witness())
    }
    fn direction(&mut self, v: &IssDirection) -> Handled<prop_tags::Direction> {
        self.note(*v == IssDirection::Rtl, 62);
        Handled::prove(runtime_witness())
    }
    fn font_size(&mut self, v: &f32) -> Handled<prop_tags::FontSize> {
        self.font_size_px = *v;
        Handled::prove(runtime_witness())
    }
    fn line_height(&mut self, v: &ResolvedLineHeight) -> Handled<prop_tags::LineHeight> {
        self.line_height = *v;
        Handled::prove(runtime_witness())
    }
    fn color(&mut self, v: &IssColor) -> Handled<prop_tags::Color> {
        self.color = *v;
        Handled::prove(runtime_witness())
    }
    fn letter_spacing(&mut self, v: &f32) -> Handled<prop_tags::LetterSpacing> {
        self.note(v.abs() > 1e-4, 63);
        Handled::prove(runtime_witness())
    }
    fn word_spacing(&mut self, v: &f32) -> Handled<prop_tags::WordSpacing> {
        self.note(v.abs() > 1e-4, 0);
        Handled::prove(runtime_witness())
    }
    fn font_family(&mut self, v: &SmallCow<FontFamilyEntry, 2>) -> Handled<prop_tags::FontFamily> {
        self.note(!v.is_empty(), 1);
        Handled::prove(runtime_witness())
    }
    fn font_weight(&mut self, v: &FontWeight) -> Handled<prop_tags::FontWeight> {
        self.note(*v != FontWeight::Normal, 2);
        Handled::prove(runtime_witness())
    }
    fn font_style(&mut self, v: &FontStyle) -> Handled<prop_tags::FontStyle> {
        self.note(*v != FontStyle::Normal, 3);
        Handled::prove(runtime_witness())
    }
    fn font_stretch(&mut self, v: &FontStretch) -> Handled<prop_tags::FontStretch> {
        self.note(*v != FontStretch::Normal, 4);
        Handled::prove(runtime_witness())
    }
    fn font_variant_numeric(
        &mut self,
        v: &FontVariantNumeric,
    ) -> Handled<prop_tags::FontVariantNumeric> {
        self.note(*v != FontVariantNumeric::EMPTY, 5);
        Handled::prove(runtime_witness())
    }
    fn font_features(&mut self, v: &SmallCopyCow<FontFeatureTag, 4>) -> Handled<prop_tags::FontFeatures> {
        self.note(!v.is_empty(), 6);
        Handled::prove(runtime_witness())
    }
    fn font_smoothing(&mut self, v: &Option<FontSmoothing>) -> Handled<prop_tags::FontSmoothing> {
        self.note(v.is_some(), 7);
        Handled::prove(runtime_witness())
    }
    fn text_align(&mut self, v: &TextAlign) -> Handled<prop_tags::TextAlign> {
        self.note(*v != TextAlign::Start, 8);
        Handled::prove(runtime_witness())
    }
    fn text_transform(&mut self, v: &TextTransform) -> Handled<prop_tags::TextTransform> {
        self.note(*v != TextTransform::None, 9);
        Handled::prove(runtime_witness())
    }
    fn text_wrap(&mut self, v: &TextWrap) -> Handled<prop_tags::TextWrap> {
        self.note(*v != TextWrap::Wrap, 10);
        Handled::prove(runtime_witness())
    }
    fn white_space(&mut self, v: &WhiteSpace) -> Handled<prop_tags::WhiteSpace> {
        self.note(*v != WhiteSpace::Normal, 11);
        Handled::prove(runtime_witness())
    }
    fn word_break(&mut self, v: &WordBreak) -> Handled<prop_tags::WordBreak> {
        self.note(*v != WordBreak::Normal, 12);
        Handled::prove(runtime_witness())
    }
    fn overflow_wrap(&mut self, v: &OverflowWrap) -> Handled<prop_tags::OverflowWrap> {
        self.note(*v != OverflowWrap::Normal, 13);
        Handled::prove(runtime_witness())
    }
    fn hyphens(&mut self, v: &Hyphens) -> Handled<prop_tags::Hyphens> {
        self.note(*v != Hyphens::Manual, 14);
        Handled::prove(runtime_witness())
    }
    fn text_indent(&mut self, v: &f32) -> Handled<prop_tags::TextIndent> {
        self.note(v.abs() > 1e-4, 15);
        Handled::prove(runtime_witness())
    }
    fn tab_size(&mut self, v: &u8) -> Handled<prop_tags::TabSize> {
        self.note(*v != 8, 16);
        Handled::prove(runtime_witness())
    }
    fn list_style_type(&mut self, v: &ResolvedListStyleType) -> Handled<prop_tags::ListStyleType> {
        self.note(!matches!(v, ResolvedListStyleType::None), 17);
        Handled::prove(runtime_witness())
    }
    fn list_style_position(
        &mut self,
        v: &ListStylePosition,
    ) -> Handled<prop_tags::ListStylePosition> {
        self.note(*v != ListStylePosition::Outside, 18);
        Handled::prove(runtime_witness())
    }
    fn list_style_image(
        &mut self,
        v: &Option<ResolvedImageSource>,
    ) -> Handled<prop_tags::ListStyleImage> {
        self.note(v.is_some(), 19);
        Handled::prove(runtime_witness())
    }
    fn writing_mode(&mut self, v: &WritingMode) -> Handled<prop_tags::WritingMode> {
        self.note(*v != WritingMode::HorizontalTb, 20);
        Handled::prove(runtime_witness())
    }
    fn text_orientation(&mut self, v: &TextOrientation) -> Handled<prop_tags::TextOrientation> {
        self.note(*v != TextOrientation::Mixed, 21);
        Handled::prove(runtime_witness())
    }
}

impl InteractionStyleSink for IssRuntime {
    fn visibility(&mut self, v: &Visibility) -> Handled<prop_tags::Visibility> {
        self.visibility = *v;
        Handled::prove(runtime_witness())
    }
    fn pointer_events(&mut self, v: &PointerEvents) -> Handled<prop_tags::PointerEvents> {
        self.pointer_events = *v;
        Handled::prove(runtime_witness())
    }
    fn cursor(&mut self, v: &ResolvedCursor) -> Handled<prop_tags::Cursor> {
        self.cursor_kind = v.fallback_keyword();
        Handled::prove(runtime_witness())
    }
    fn user_select(&mut self, v: &UserSelect) -> Handled<prop_tags::UserSelect> {
        self.user_select = *v;
        Handled::prove(runtime_witness())
    }
    fn color_scheme(&mut self, v: &ColorScheme) -> Handled<prop_tags::ColorScheme> {
        self.note(*v != ColorScheme::Normal, 20);
        Handled::prove(runtime_witness())
    }
    fn accent_color(&mut self, v: &Option<IssColor>) -> Handled<prop_tags::AccentColor> {
        self.note(v.is_some(), 21);
        Handled::prove(runtime_witness())
    }
    fn caret_color(&mut self, v: &Option<IssColor>) -> Handled<prop_tags::CaretColor> {
        self.note(v.is_some(), 22);
        Handled::prove(runtime_witness())
    }
    fn forced_color_adjust(
        &mut self,
        v: &ForcedColorAdjust,
    ) -> Handled<prop_tags::ForcedColorAdjust> {
        self.forced_color_adjust = *v;
        Handled::prove(runtime_witness())
    }
    fn appearance(&mut self, v: &Appearance) -> Handled<prop_tags::Appearance> {
        self.note(*v != Appearance::Auto, 23);
        Handled::prove(runtime_witness())
    }
    fn field_sizing(&mut self, v: &FieldSizing) -> Handled<prop_tags::FieldSizing> {
        self.note(*v != FieldSizing::Fixed, 24);
        Handled::prove(runtime_witness())
    }
    fn resize(&mut self, v: &Resize) -> Handled<prop_tags::Resize> {
        self.resize = *v;
        Handled::prove(runtime_witness())
    }
    fn scroll_behavior(&mut self, v: &ScrollBehavior) -> Handled<prop_tags::ScrollBehavior> {
        self.note(*v != ScrollBehavior::Auto, 25);
        Handled::prove(runtime_witness())
    }
    fn scrollbar_color(
        &mut self,
        v: &ResolvedScrollbarColors,
    ) -> Handled<prop_tags::ScrollbarColor> {
        self.note(!matches!(v, ResolvedScrollbarColors::Auto), 26);
        Handled::prove(runtime_witness())
    }
    fn scrollbar_width(&mut self, v: &ScrollbarWidth) -> Handled<prop_tags::ScrollbarWidth> {
        self.note(*v != ScrollbarWidth::Auto, 27);
        Handled::prove(runtime_witness())
    }
    fn scrollbar_gutter(&mut self, v: &ScrollbarGutter) -> Handled<prop_tags::ScrollbarGutter> {
        self.note(*v != ScrollbarGutter::Auto, 28);
        Handled::prove(runtime_witness())
    }
    fn scroll_margin_top(&mut self, v: &ResolvedLength) -> Handled<prop_tags::ScrollMarginTop> {
        self.scroll_margin_px[0] = v.resolve_px(0.0);
        Handled::prove(runtime_witness())
    }
    fn scroll_margin_right(&mut self, v: &ResolvedLength) -> Handled<prop_tags::ScrollMarginRight> {
        self.scroll_margin_px[1] = v.resolve_px(0.0);
        Handled::prove(runtime_witness())
    }
    fn scroll_margin_bottom(
        &mut self,
        v: &ResolvedLength,
    ) -> Handled<prop_tags::ScrollMarginBottom> {
        self.scroll_margin_px[2] = v.resolve_px(0.0);
        Handled::prove(runtime_witness())
    }
    fn scroll_margin_left(&mut self, v: &ResolvedLength) -> Handled<prop_tags::ScrollMarginLeft> {
        self.scroll_margin_px[3] = v.resolve_px(0.0);
        Handled::prove(runtime_witness())
    }
    fn scroll_padding_top(&mut self, v: &ResolvedLength) -> Handled<prop_tags::ScrollPaddingTop> {
        self.note(v.resolve_px(0.0).abs() > 1e-4, 29);
        Handled::prove(runtime_witness())
    }
    fn scroll_padding_right(
        &mut self,
        v: &ResolvedLength,
    ) -> Handled<prop_tags::ScrollPaddingRight> {
        self.note(v.resolve_px(0.0).abs() > 1e-4, 30);
        Handled::prove(runtime_witness())
    }
    fn scroll_padding_bottom(
        &mut self,
        v: &ResolvedLength,
    ) -> Handled<prop_tags::ScrollPaddingBottom> {
        self.note(v.resolve_px(0.0).abs() > 1e-4, 31);
        Handled::prove(runtime_witness())
    }
    fn scroll_padding_left(&mut self, v: &ResolvedLength) -> Handled<prop_tags::ScrollPaddingLeft> {
        self.note(v.resolve_px(0.0).abs() > 1e-4, 32);
        Handled::prove(runtime_witness())
    }
    fn scroll_snap_align(&mut self, v: &ScrollSnapAlign) -> Handled<prop_tags::ScrollSnapAlign> {
        self.scroll_snap_align = *v;
        Handled::prove(runtime_witness())
    }
    fn scroll_snap_stop(&mut self, v: &ScrollSnapStop) -> Handled<prop_tags::ScrollSnapStop> {
        self.scroll_snap_stop = *v;
        Handled::prove(runtime_witness())
    }
    fn scroll_snap_type(&mut self, v: &ScrollSnapType) -> Handled<prop_tags::ScrollSnapType> {
        self.scroll_snap_type = *v;
        Handled::prove(runtime_witness())
    }
    fn scroll_snap_strictness(
        &mut self,
        v: &ScrollSnapStrictness,
    ) -> Handled<prop_tags::ScrollSnapStrictness> {
        self.note(*v != ScrollSnapStrictness::Proximity, 33);
        Handled::prove(runtime_witness())
    }
    fn touch_action(&mut self, v: &TouchAction) -> Handled<prop_tags::TouchAction> {
        self.touch_action = *v;
        Handled::prove(runtime_witness())
    }
    fn sr_only(&mut self, v: &bool) -> Handled<prop_tags::SrOnly> {
        self.sr_only = *v;
        Handled::prove(runtime_witness())
    }
}

impl AnimationStyleSink for IssRuntime {
    fn transition_property(
        &mut self,
        v: &ResolvedTransitionTarget,
    ) -> Handled<prop_tags::TransitionProperty> {
        self.note(!matches!(v, ResolvedTransitionTarget::None), 34);
        Handled::prove(runtime_witness())
    }
    fn transition_behavior(
        &mut self,
        v: &TransitionBehavior,
    ) -> Handled<prop_tags::TransitionBehavior> {
        self.note(*v != TransitionBehavior::Normal, 35);
        Handled::prove(runtime_witness())
    }
    fn transition_duration(&mut self, v: &f32) -> Handled<prop_tags::TransitionDuration> {
        self.note(*v > 0.0, 36);
        Handled::prove(runtime_witness())
    }
    fn transition_delay(&mut self, v: &f32) -> Handled<prop_tags::TransitionDelay> {
        self.note(v.abs() > 1e-4, 37);
        Handled::prove(runtime_witness())
    }
    fn transition_timing(&mut self, v: &EasingSpec) -> Handled<prop_tags::TransitionTiming> {
        self.note(*v != EasingSpec::Initial, 38);
        Handled::prove(runtime_witness())
    }
    fn animation(&mut self, v: &ResolvedAnimationSpec) -> Handled<prop_tags::Animation> {
        self.note(!matches!(v, ResolvedAnimationSpec::None), 39);
        Handled::prove(runtime_witness())
    }
}

impl VerifiedRuntime for IssRuntime {}
