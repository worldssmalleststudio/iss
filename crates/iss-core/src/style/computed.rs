//! Structurally shared, flat, un-mergeable [`ComputedStyle`] and domain structs
//! modeled on Ladybird's `ComputedValues.h`.
//!
//! [`ComputedStyle`] is strictly distinct from [`crate::style::spec::StyleSpec`]: it does not
//! implement `.with()` and cannot be converted back into an authored specification.

use std::sync::Arc;

use crate::ShapeOutside;
use crate::color::IssColor;
use crate::storage::{CowStr, SmallCopyCow};
use crate::style::{
    AlignContent, AlignItems, AlignSelf, Appearance, AspectRatio, BackfaceVisibility, BgClip,
    BorderCollapse, BorderStyle, BorderStyles, BoxDecorationBreak, BoxSizing, BreakEdge, BreakInside,
    CaptionSide, Clear, ColorScheme, ColumnFill, ColumnSpan, Columns, ContainerType, Corners,
    Display, FieldSizing,
    FlexDirection, FlexWrap, Float, ForcedColorAdjust, GridAutoFlow, GridLine, Isolation,
    JustifyContent, JustifyItems, JustifySelf, LineClamp, MixBlendMode, NodeStateFlags, ObjectFit,
    ObjectPosition, Overflow, OverflowWrap, OverscrollBehavior, PointerEvents,
    Position, Resize, ScrollBehavior, ScrollSnapAlign, ScrollSnapStop, ScrollSnapStrictness,
    ScrollSnapType, ScrollbarGutter, ScrollbarWidth, Sides, SvgPaint, TableLayout,
    TextDecorationLine, TextDecorationSkipInk, TextDecorationStyle, TextDecorationThickness,
    TextOverflow,
    TextUnderlineOffset, TouchAction, TransformStyle, TransitionBehavior, UserSelect,
    VerticalAlign, Visibility, ZIndex,
};
use crate::token::TokenTable;
pub use crate::values::{InheritedInteraction, ResolvedLineHeight, TextEnv};
use crate::values::{
    BackgroundStack, BoxShadowList, ClipShape, CompositorHint, EasingSpec, FilterChain, MaskStack,
    ResolvedAnimationSpec, ResolvedBorderImage, ResolvedColumnRule, ResolvedContent,
    ResolvedCornerRadius,
    ResolvedCursor, ResolvedGridTemplate, ResolvedGridTrack, ResolvedLength, ResolvedOffset,
    ResolvedOutline, ResolvedRing, ResolvedScrollbarColors, ResolvedSize, ResolvedTransitionTarget,
    TransformList,
};

/// Evaluation environment for [`crate::style::spec::StyleSpec::compute`].
#[derive(Debug, Clone, PartialEq)]
pub struct EvalEnv {
    pub viewport_w_px: f32,
    pub viewport_h_px: f32,
    pub container_w_px: f32,
    pub container_h_px: f32,
    /// `true` when the nearest query container's inline axis is vertical (`writing-mode: vertical-*`).
    pub container_vertical: bool,
    pub root_font_size_px: f32,
    pub dark: bool,
    pub reduced_motion: bool,
    pub contrast_more: bool,
    pub contrast_less: bool,
    pub forced_colors: bool,
    pub states: NodeStateFlags,
}

impl Default for EvalEnv {
    #[inline]
    fn default() -> Self {
        Self {
            viewport_w_px: 1280.0,
            viewport_h_px: 720.0,
            container_w_px: 1280.0,
            container_h_px: 720.0,
            container_vertical: false,
            root_font_size_px: 16.0,
            dark: false,
            reduced_motion: false,
            contrast_more: false,
            contrast_less: false,
            forced_colors: false,
            states: NodeStateFlags::NONE,
        }
    }
}

impl EvalEnv {
    #[inline]
    pub fn with_viewport(mut self, w: f32, h: f32) -> Self {
        self.viewport_w_px = w;
        self.viewport_h_px = h;
        self
    }

    #[inline]
    pub fn with_container(mut self, w: f32, h: f32) -> Self {
        self.container_w_px = w;
        self.container_h_px = h;
        self
    }

    #[inline]
    pub fn with_states(mut self, states: NodeStateFlags) -> Self {
        self.states = states;
        self
    }

    #[inline]
    pub fn with_dark(mut self, dark: bool) -> Self {
        self.dark = dark;
        self
    }
}

/// Inherited environment propagated down `FrameContext`.
///
/// Splitting `Copy` [`InheritedInteraction`] out of `Arc<TextEnv>` ensures toggling
/// `cursor-pointer` or `pointer-events-none` on a parent NEVER reallocates `Arc<TextEnv>`
/// and preserves O(1) `Arc::ptr_eq` text shaping cache hits.
#[derive(Debug, Clone, PartialEq)]
pub struct InheritedEnv {
    pub text: Arc<TextEnv>,
    pub interaction: InheritedInteraction,
    pub user_select: UserSelect,
    pub color_scheme: ColorScheme,
    pub accent_color: Option<IssColor>,
    pub caret_color: Option<IssColor>,
    pub forced_color_adjust: ForcedColorAdjust,
    pub tokens: Arc<TokenTable>,
}

impl InheritedEnv {
    /// Tailwind CSS v4 Preflight root (`font-size: 16px`, `line-height: 1.5`, `color: black`, `dir: ltr`).
    pub fn root(tokens: Arc<TokenTable>) -> Self {
        Self {
            text: Arc::new(TextEnv::TAILWIND_PREFLIGHT),
            interaction: InheritedInteraction::ROOT,
            user_select: UserSelect::Auto,
            color_scheme: ColorScheme::Normal,
            accent_color: None,
            caret_color: None,
            forced_color_adjust: ForcedColorAdjust::Auto,
            tokens,
        }
    }
}

impl Default for InheritedEnv {
    #[inline]
    fn default() -> Self {
        Self::root(TokenTable::empty())
    }
}

/// Unified Layout domain struct (all 71 Layout properties).
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedLayout {
    pub display: Display,
    pub box_sizing: BoxSizing,
    pub position: Position,
    pub inset: Sides<ResolvedOffset>,
    pub z_index: ZIndex,
    pub padding: Sides<ResolvedLength>,
    pub margin: Sides<ResolvedOffset>,
    pub space_x: ResolvedLength,
    pub space_y: ResolvedLength,
    pub space_x_reverse: bool,
    pub space_y_reverse: bool,
    pub width: ResolvedSize,
    pub height: ResolvedSize,
    pub min_width: ResolvedSize,
    pub max_width: ResolvedSize,
    pub min_height: ResolvedSize,
    pub max_height: ResolvedSize,
    pub aspect_ratio: AspectRatio,
    pub gap_x: ResolvedLength,
    pub gap_y: ResolvedLength,
    pub flex_direction: FlexDirection,
    pub flex_wrap: FlexWrap,
    pub flex_basis: ResolvedSize,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub order: i32,
    pub grid_template_columns: ResolvedGridTemplate,
    pub grid_template_rows: ResolvedGridTemplate,
    pub grid_column_start: GridLine,
    pub grid_column_end: GridLine,
    pub grid_row_start: GridLine,
    pub grid_row_end: GridLine,
    pub grid_auto_flow: GridAutoFlow,
    pub grid_auto_columns: ResolvedGridTrack,
    pub grid_auto_rows: ResolvedGridTrack,
    pub justify_content: JustifyContent,
    pub justify_items: JustifyItems,
    pub justify_self: JustifySelf,
    pub align_content: AlignContent,
    pub align_items: AlignItems,
    pub align_self: AlignSelf,
    pub overflow_x: Overflow,
    pub overflow_y: Overflow,
    pub overflow_clip_margin: ResolvedLength,
    pub overscroll_x: OverscrollBehavior,
    pub overscroll_y: OverscrollBehavior,
    pub float: Float,
    pub clear: Clear,
    pub shape_outside: ShapeOutside,
    pub object_fit: ObjectFit,
    pub object_position: ObjectPosition,
    pub columns: Columns,
    pub column_fill: ColumnFill,
    pub column_span: ColumnSpan,
    pub break_before: BreakEdge,
    pub break_after: BreakEdge,
    pub break_inside: BreakInside,
    pub box_decoration_break: BoxDecorationBreak,
    pub border_collapse: BorderCollapse,
    pub border_spacing_x: ResolvedLength,
    pub border_spacing_y: ResolvedLength,
    pub table_layout: TableLayout,
    pub caption_side: CaptionSide,
    pub container_type: ContainerType,
    pub container_name: Option<CowStr>,
    pub zoom: f32,
}

impl Default for ComputedLayout {
    fn default() -> Self {
        Self {
            display: Display::Block,
            box_sizing: BoxSizing::Border,
            position: Position::Static,
            inset: Sides::new(
                ResolvedOffset::Auto,
                ResolvedOffset::Auto,
                ResolvedOffset::Auto,
                ResolvedOffset::Auto,
            ),
            z_index: ZIndex::Auto,
            padding: Sides::new(
                ResolvedLength::ZERO,
                ResolvedLength::ZERO,
                ResolvedLength::ZERO,
                ResolvedLength::ZERO,
            ),
            margin: Sides::new(
                ResolvedOffset::Length(ResolvedLength::ZERO),
                ResolvedOffset::Length(ResolvedLength::ZERO),
                ResolvedOffset::Length(ResolvedLength::ZERO),
                ResolvedOffset::Length(ResolvedLength::ZERO),
            ),
            space_x: ResolvedLength::ZERO,
            space_y: ResolvedLength::ZERO,
            space_x_reverse: false,
            space_y_reverse: false,
            width: ResolvedSize::Auto,
            height: ResolvedSize::Auto,
            min_width: ResolvedSize::Auto,
            max_width: ResolvedSize::None,
            min_height: ResolvedSize::Auto,
            max_height: ResolvedSize::None,
            aspect_ratio: AspectRatio::Auto,
            gap_x: ResolvedLength::ZERO,
            gap_y: ResolvedLength::ZERO,
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Nowrap,
            flex_basis: ResolvedSize::Auto,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            order: 0,
            grid_template_columns: ResolvedGridTemplate::None,
            grid_template_rows: ResolvedGridTemplate::None,
            grid_column_start: GridLine::Auto,
            grid_column_end: GridLine::Auto,
            grid_row_start: GridLine::Auto,
            grid_row_end: GridLine::Auto,
            grid_auto_flow: GridAutoFlow::Row,
            grid_auto_columns: ResolvedGridTrack::Auto,
            grid_auto_rows: ResolvedGridTrack::Auto,
            justify_content: JustifyContent::Normal,
            justify_items: JustifyItems::Normal,
            justify_self: JustifySelf::Auto,
            align_content: AlignContent::Normal,
            align_items: AlignItems::Stretch,
            align_self: AlignSelf::Auto,
            overflow_x: Overflow::Visible,
            overflow_y: Overflow::Visible,
            overflow_clip_margin: ResolvedLength::ZERO,
            overscroll_x: OverscrollBehavior::Auto,
            overscroll_y: OverscrollBehavior::Auto,
            float: Float::None,
            clear: Clear::None,
            shape_outside: ShapeOutside::None,
            object_fit: ObjectFit::Fill,
            object_position: ObjectPosition::CENTER,
            columns: Columns::Auto,
            column_fill: ColumnFill::Balance,
            column_span: ColumnSpan::None,
            break_before: BreakEdge::Auto,
            break_after: BreakEdge::Auto,
            break_inside: BreakInside::Auto,
            box_decoration_break: BoxDecorationBreak::Slice,
            border_collapse: BorderCollapse::Separate,
            border_spacing_x: ResolvedLength::ZERO,
            border_spacing_y: ResolvedLength::ZERO,
            table_layout: TableLayout::Auto,
            caption_side: CaptionSide::Top,
            container_type: ContainerType::None,
            container_name: None,
            zoom: 1.0,
        }
    }
}

/// Unified Surface domain struct (all 30 non-effect Paint properties).
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedSurface {
    pub background_color: Option<IssColor>,
    pub background_clip: BgClip,
    pub background_layers: BackgroundStack,
    pub border_widths: Sides<f32>,
    pub border_colors: Sides<IssColor>,
    pub border_style: BorderStyle,
    pub border_styles: BorderStyles,
    pub border_radius: Corners<ResolvedCornerRadius>,
    pub border_image: Option<Arc<ResolvedBorderImage>>,
    pub box_shadows: BoxShadowList,
    pub outline: Option<ResolvedOutline>,
    pub column_rule: Option<ResolvedColumnRule>,
    pub ring: Option<ResolvedRing>,
    pub divide_x: Option<f32>,
    pub divide_y: Option<f32>,
    pub divide_color: IssColor,
    pub divide_style: BorderStyle,
    pub divide_x_reverse: bool,
    pub divide_y_reverse: bool,
    pub svg_fill: Option<SvgPaint>,
    pub svg_stroke: Option<SvgPaint>,
    pub svg_stroke_width: Option<f32>,
}

impl ComputedSurface {
    pub fn initial(current_color: IssColor) -> Self {
        Self {
            background_color: None,
            background_clip: BgClip::Border,
            background_layers: BackgroundStack::EMPTY,
            border_widths: Sides::splat(0.0),
            border_colors: Sides::splat(current_color),
            border_style: BorderStyle::Solid,
            border_styles: BorderStyles::SOLID,
            border_radius: Corners::new(
                ResolvedCornerRadius::ZERO,
                ResolvedCornerRadius::ZERO,
                ResolvedCornerRadius::ZERO,
                ResolvedCornerRadius::ZERO,
            ),
            border_image: None,
            box_shadows: BoxShadowList::EMPTY,
            outline: None,
            column_rule: None,
            ring: None,
            divide_x: None,
            divide_y: None,
            divide_color: current_color,
            divide_style: BorderStyle::Solid,
            divide_x_reverse: false,
            divide_y_reverse: false,
            svg_fill: None,
            svg_stroke: None,
            svg_stroke_width: None,
        }
    }
}

/// Unified Effects domain struct (`Option<Arc<ComputedEffects>>` is `None` on ~95% of UI boxes).
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedEffects {
    pub opacity: f32,
    pub mix_blend_mode: MixBlendMode,
    pub isolation: Isolation,
    pub filters: FilterChain,
    pub backdrop_filters: FilterChain,
    pub clip_path: ClipShape,
    pub mask: MaskStack,
    pub transforms: TransformList,
    pub transform_origin: [ResolvedLength; 3],
    pub perspective_px: Option<f32>,
    pub perspective_origin: [ResolvedLength; 2],
    pub transform_style: TransformStyle,
    pub backface_visibility: BackfaceVisibility,
    pub compositor_hint: CompositorHint,
}

impl Default for ComputedEffects {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            mix_blend_mode: MixBlendMode::Normal,
            isolation: Isolation::Auto,
            filters: FilterChain::EMPTY,
            backdrop_filters: FilterChain::EMPTY,
            clip_path: ClipShape::None,
            mask: MaskStack::EMPTY,
            transforms: TransformList::EMPTY,
            transform_origin: [
                ResolvedLength::Percent(50.0),
                ResolvedLength::Percent(50.0),
                ResolvedLength::ZERO,
            ],
            perspective_px: None,
            perspective_origin: [
                ResolvedLength::Percent(50.0),
                ResolvedLength::Percent(50.0),
            ],
            transform_style: TransformStyle::Flat,
            backface_visibility: BackfaceVisibility::Visible,
            compositor_hint: CompositorHint::AUTO,
        }
    }
}

/// Non-inherited text properties (mirroring Ladybird's `TextResetValues`).
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedTextReset {
    pub decoration_line: TextDecorationLine,
    pub decoration_style: TextDecorationStyle,
    pub decoration_color: IssColor,
    pub decoration_thickness: TextDecorationThickness,
    pub underline_offset: TextUnderlineOffset,
    pub decoration_skip_ink: TextDecorationSkipInk,
    pub text_overflow: TextOverflow,
    pub line_clamp: LineClamp,
    pub text_shadows: BoxShadowList,
    pub vertical_align: VerticalAlign,
    pub content: ResolvedContent,
}

impl ComputedTextReset {
    pub fn initial(current_color: IssColor) -> Self {
        Self {
            decoration_line: TextDecorationLine::NONE,
            decoration_style: TextDecorationStyle::Solid,
            decoration_color: current_color,
            decoration_thickness: TextDecorationThickness::Auto,
            underline_offset: TextUnderlineOffset::Auto,
            decoration_skip_ink: TextDecorationSkipInk::Auto,
            text_overflow: TextOverflow::Clip,
            line_clamp: LineClamp::None,
            text_shadows: SmallCopyCow::EMPTY,
            vertical_align: VerticalAlign::Baseline,
            content: ResolvedContent::Normal,
        }
    }
}

/// Unified Text domain struct in [`ComputedStyle`].
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedText {
    pub env: Arc<TextEnv>,
    /// `None` on ~90% of boxes -> 0 heap allocations, 1-branch skip.
    pub reset: Option<Arc<ComputedTextReset>>,
}

/// Unified Interaction domain struct (8 inherited + 21 reset properties).
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedInteraction {
    pub inherited: InheritedInteraction,
    pub cursor: ResolvedCursor,
    pub user_select: UserSelect,
    pub color_scheme: ColorScheme,
    pub accent_color: Option<IssColor>,
    pub caret_color: Option<IssColor>,
    pub forced_color_adjust: ForcedColorAdjust,
    pub appearance: Appearance,
    pub field_sizing: FieldSizing,
    pub resize: Resize,
    pub scroll_behavior: ScrollBehavior,
    pub scrollbar_color: ResolvedScrollbarColors,
    pub scrollbar_width: ScrollbarWidth,
    pub scrollbar_gutter: ScrollbarGutter,
    pub scroll_margin: Sides<ResolvedLength>,
    pub scroll_padding: Sides<ResolvedLength>,
    pub scroll_snap_align: ScrollSnapAlign,
    pub scroll_snap_stop: ScrollSnapStop,
    pub scroll_snap_type: ScrollSnapType,
    pub scroll_snap_strictness: ScrollSnapStrictness,
    pub touch_action: TouchAction,
    pub sr_only: bool,
}

impl ComputedInteraction {
    pub fn from_inherited(parent: &InheritedEnv) -> Self {
        Self {
            inherited: parent.interaction,
            cursor: ResolvedCursor::Keyword(parent.interaction.cursor),
            user_select: parent.user_select,
            color_scheme: parent.color_scheme,
            accent_color: parent.accent_color,
            caret_color: parent.caret_color,
            forced_color_adjust: parent.forced_color_adjust,
            appearance: Appearance::Auto,
            field_sizing: FieldSizing::Fixed,
            resize: Resize::None,
            scroll_behavior: ScrollBehavior::Auto,
            scrollbar_color: ResolvedScrollbarColors::Auto,
            scrollbar_width: ScrollbarWidth::Auto,
            scrollbar_gutter: ScrollbarGutter::Auto,
            scroll_margin: Sides::new(
                ResolvedLength::ZERO,
                ResolvedLength::ZERO,
                ResolvedLength::ZERO,
                ResolvedLength::ZERO,
            ),
            scroll_padding: Sides::new(
                ResolvedLength::ZERO,
                ResolvedLength::ZERO,
                ResolvedLength::ZERO,
                ResolvedLength::ZERO,
            ),
            scroll_snap_align: ScrollSnapAlign::None,
            scroll_snap_stop: ScrollSnapStop::Normal,
            scroll_snap_type: ScrollSnapType::None,
            scroll_snap_strictness: ScrollSnapStrictness::Proximity,
            touch_action: TouchAction::AUTO,
            sr_only: false,
        }
    }
}

/// Unified Animation domain struct (`Option<Arc<ComputedAnimation>>` is `None` when unanimated).
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedAnimation {
    pub transition_property: ResolvedTransitionTarget,
    pub transition_behavior: TransitionBehavior,
    pub transition_duration_ms: f32,
    pub transition_delay_ms: f32,
    pub transition_timing: EasingSpec,
    pub animation: ResolvedAnimationSpec,
}

impl Default for ComputedAnimation {
    fn default() -> Self {
        Self {
            transition_property: ResolvedTransitionTarget::None,
            transition_behavior: TransitionBehavior::Normal,
            transition_duration_ms: 0.0,
            transition_delay_ms: 0.0,
            transition_timing: EasingSpec::Initial,
            animation: ResolvedAnimationSpec::None,
        }
    }
}

/// Fully resolved, flat, direction-resolved, token-resolved style for layout and painting.
///
/// Structurally un-mergeable: cannot enter `.with()` or convert back into `StyleSpec`.
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedStyle {
    pub layout: ComputedLayout,
    pub surface: ComputedSurface,
    pub effects: Option<Arc<ComputedEffects>>,
    pub text: ComputedText,
    pub interaction: ComputedInteraction,
    pub animation: Option<Arc<ComputedAnimation>>,
    pub tokens: Arc<TokenTable>,
}

impl ComputedStyle {
    /// Returns `true` when this element establishes an independent CSS stacking context
    /// per CSS 2.2 Appendix E, CSS Compositing Level 1, Transforms, and Filter Effects.
    #[inline]
    pub fn creates_stacking_context(&self) -> bool {
        if matches!(self.layout.z_index, ZIndex::Value(_))
            && self.layout.position != Position::Static
        {
            return true;
        }
        if let Some(eff) = self.effects.as_deref()
            && (eff.isolation == Isolation::Isolate
                || eff.opacity < 1.0
                || !eff.transforms.is_empty()
                || eff.perspective_px.is_some()
                || !eff.filters.is_empty()
                || !eff.backdrop_filters.is_empty()
                || eff.mix_blend_mode != MixBlendMode::Normal
                || !matches!(eff.clip_path, ClipShape::None)
                || !eff.mask.is_empty())
            {
                return true;
            }
        false
    }

    /// Returns `true` when this element establishes a Backdrop Root per Chromium/Blink
    /// Filter Effects Level 2 Section 3.1 (`isolation: isolate`, `opacity < 1`, `filter`,
    /// `backdrop-filter`, `mix-blend-mode != normal`, `clip-path`, or `mask`), independent
    /// of unrelated sibling `mix-blend-*` elements.
    #[inline]
    pub fn creates_backdrop_root(&self) -> bool {
        self.effects.as_deref().is_some_and(|eff| {
            eff.isolation == Isolation::Isolate
                || eff.opacity < 1.0
                || !eff.filters.is_empty()
                || !eff.backdrop_filters.is_empty()
                || eff.mix_blend_mode != MixBlendMode::Normal
                || !matches!(eff.clip_path, ClipShape::None)
                || !eff.mask.is_empty()
        })
    }

    /// Constructs the child [`InheritedEnv`] in O(1) (at most 2 `Arc::clone`s, 0 allocations).
    #[inline]
    pub fn child_inherited_env(&self) -> InheritedEnv {
        InheritedEnv {
            text: Arc::clone(&self.text.env),
            interaction: self.interaction.inherited,
            user_select: self.interaction.user_select,
            color_scheme: self.interaction.color_scheme,
            accent_color: self.interaction.accent_color,
            caret_color: self.interaction.caret_color,
            forced_color_adjust: self.interaction.forced_color_adjust,
            tokens: Arc::clone(&self.tokens),
        }
    }

    /// Returns `true` when layout-affecting inputs are identical (Ladybird layout-vs-paint split).
    pub fn layout_inputs_equal(&self, other: &Self) -> bool {
        self.layout == other.layout
            && self.surface.border_widths == other.surface.border_widths
            && self.interaction.field_sizing == other.interaction.field_sizing
            && self.interaction.scrollbar_gutter == other.interaction.scrollbar_gutter
            && self.interaction.sr_only == other.interaction.sr_only
            && (Arc::ptr_eq(&self.text.env, &other.text.env)
                || (self.text.env.font_size_px == other.text.env.font_size_px
                    && self.text.env.line_height == other.text.env.line_height
                    && self.text.env.letter_spacing_px == other.text.env.letter_spacing_px
                    && self.text.env.word_spacing_px == other.text.env.word_spacing_px
                    && self.text.env.font_family == other.text.env.font_family
                    && self.text.env.font_weight == other.text.env.font_weight
                    && self.text.env.font_style == other.text.env.font_style
                    && self.text.env.font_stretch == other.text.env.font_stretch
                    && self.text.env.text_align == other.text.env.text_align
                    && self.text.env.text_transform == other.text.env.text_transform
                    && self.text.env.text_wrap == other.text.env.text_wrap
                    && self.text.env.white_space == other.text.env.white_space
                    && self.text.env.word_break == other.text.env.word_break
                    && self.text.env.overflow_wrap == other.text.env.overflow_wrap
                    && self.text.env.hyphens == other.text.env.hyphens
                    && self.text.env.text_indent_px == other.text.env.text_indent_px
                    && self.text.env.tab_size == other.text.env.tab_size
                    && self.text.env.direction == other.text.env.direction))
    }
}

// Keep unused-import lint clean for types exported for downstream consumers.
const _: fn() -> (OverflowWrap, PointerEvents, Visibility) =
    || (OverflowWrap::Normal, PointerEvents::Auto, Visibility::Visible);
