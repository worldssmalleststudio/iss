//! Unified single-box styled widget ([`IssBox`], aliased as [`IssNode`]).
//!
//! Collapses static styled boxes, dynamic selector/theme/container-query boxes, and `before:`/
//! `after:` pseudo-element hosts into **one** widget with **one** `resolve(env, state)` stage:
//! - Static styles take a zero-allocation `Borrowed(&IssBoxConfig)` fast path.
//! - Dynamic styles (`dark:`, `hover:`, `active:`, `focus:`, `disabled:`, `group-*`, `peer-*`,
//!   `@theme`, `@container`, `rtl:`, `before:`/`after:`, `*:*`, `**:*`) resolve live into the
//!   exact same [`IssBoxConfig`].
//! - `Scrollable` + `user_pad` wrapping is explicitly tracked via `has_wrapped_scrollable` so
//!   combining `overflow-y-auto` + `p-*` with `dark:`/`hover:`/`before:`/`group` never drops
//!   scrolling or padding.
//! - `IssItemMeta` (`absolute`, `relative`, `flex-1`, `z-*`, `order-*`, `float-*`, `break-*`)
//!   lives directly on [`IssBoxTreeState`] so parent containers (`IssStack`, `IssFlex`, `IssGrid`,
//!   `IssColumns`, `IssFloatFlow`) always read child metadata through one shared helper.

mod draw;
mod layout;
mod widget;

use iced::advanced::image as adv_image;
use iced::advanced::text as adv_text;
use iced::advanced::widget::tree::{self, Tree};
use iced::alignment;
use iced::font::Font;
use iced::widget::image as widget_image;
use iced::{mouse, Color, Element, Length, Padding, Rectangle, Shadow, Size, Vector};

use iss_core::{
    AlignItems, BorderStyle, BreakEdge, BreakInside, Clear, ColdBackground, ColdEffects,
    ColdFilters, ColdTransforms, Cursor, Float, InlineStr, IssLength, IssOffset, IssStyle,
    NodeAttr, NodeStateFlags, OutlineStyle, OverscrollBehavior, PointerEvents, PseudoElement,
    SelectorMarkers, ShadowPreset, StateStyle, StyleOp, Visibility,
};

use crate::container_query::DynamicLayoutOverride;
use crate::flex_grid::FlexGridItemMeta;
use crate::pseudo::{is_pseudo_absolute, is_pseudo_block, resolve_generated_pseudo_style};
use crate::selector_box::{build_selector_box_cfg, style_may_be_hidden};
use crate::selector_ctx::{
    resolve_cascaded_style, snapshot_current_selector_env_with_theme, subtree_node_attrs,
    subtree_node_states, IssNativeStyleHint, IssNodeState, IssSelectorTreeState,
};

/// Unified layout & paint metadata exposed to parent containers (`IssStack`, `IssFlex`, `IssGrid`,
/// `IssColumns`, `IssFloatFlow`, z-index passes, backdrop detection, and pointer-events).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IssItemMeta {
    pub(crate) has_position: bool,
    pub(crate) is_relative: bool,
    pub(crate) z_index: i16,
    pub(crate) z_explicit: bool,
    pub(crate) isolated: bool,
    pub(crate) has_mix_blend: bool,
    pub(crate) has_backdrop_filter: bool,
    pub(crate) has_pointer_events_auto: bool,
    pub(crate) float: Option<Float>,
    pub(crate) clear: Option<Clear>,
    pub(crate) break_before: Option<BreakEdge>,
    pub(crate) break_after: Option<BreakEdge>,
    pub(crate) break_inside: Option<BreakInside>,
    pub(crate) margin_bottom: f32,
    pub(crate) has_flex_grid: bool,
    pub(crate) flex_grid: FlexGridItemMeta,
}

/// Marker `Tree` tag for dynamic [`IssBox`] nodes (storing [`IssBoxTreeState`]) so `*:*` parent
/// containers can distinguish dynamic boxes from static boxes at view-build time in O(1).
pub(crate) struct IssDynamicBoxTag;

/// Active in-flight CSS transition (`transition-*`, `duration-*`, `ease-*`, `delay-*`).
#[derive(Debug, Clone)]
pub(crate) struct ActiveTransition {
    pub(crate) from_style: IssStyle,
    /// Clock anchor set on the first `Event::Window(window::Event::RedrawRequested(now))`
    /// after the transition starts so idle periods before an interaction never snap elapsed time.
    pub(crate) started_at: Option<std::time::Instant>,
    pub(crate) total_ms: f32,
}

/// Out-of-line CSS transition tracking state stored ONLY on [`IssBox`] nodes whose style
/// configures `transition-*` / `duration-*` (zero allocation and zero overhead otherwise).
#[derive(Debug, Clone)]
pub(crate) struct TransitionState {
    pub(crate) target_style: IssStyle,
    pub(crate) active: Option<ActiveTransition>,
    pub(crate) last_now: Option<std::time::Instant>,
}

/// Unified `Tree::state` stored by every [`IssBox`] (both static and dynamic).
#[derive(Debug, Clone)]
pub(crate) struct IssBoxTreeState {
    pub(crate) meta: IssItemMeta,
    pub(crate) live_hover: bool,
    pub(crate) live_pressed: bool,
    pub(crate) live_focused: bool,
    pub(crate) selector: Option<Box<IssSelectorTreeState>>,
    pub(crate) transition: Option<Box<TransitionState>>,
}

impl IssBoxTreeState {
    #[inline]
    pub(crate) fn new_static(meta: IssItemMeta) -> Self {
        Self {
            meta,
            live_hover: false,
            live_pressed: false,
            live_focused: false,
            selector: None,
            transition: None,
        }
    }

    #[inline]
    pub(crate) fn new_dynamic(meta: IssItemMeta, selector: IssSelectorTreeState) -> Self {
        Self {
            meta,
            live_hover: false,
            live_pressed: false,
            live_focused: false,
            selector: Some(Box::new(selector)),
            transition: None,
        }
    }

    /// Reconciles live CSS transition state against the newly resolved target `IssStyle` and
    /// optional `RedrawRequested(now)` timestamp.
    ///
    /// Returns `true` when another frame must be requested (`RedrawRequest::NextFrame`);
    /// returns `false` once settled so idle widgets consume `0%` CPU.
    pub(crate) fn reconcile_transition(
        &mut self,
        next_target: IssStyle,
        redraw_now: Option<std::time::Instant>,
    ) -> bool {
        let tr = match self.transition.as_deref_mut() {
            Some(tr) => tr,
            None => {
                self.transition = Some(Box::new(TransitionState {
                    target_style: next_target,
                    active: None,
                    last_now: redraw_now,
                }));
                return false;
            }
        };

        let mut need_redraw = false;

        if tr.target_style != next_target {
            let from_style = if let Some(ref act) = tr.active {
                let cur_elapsed = match (act.started_at, redraw_now.or(tr.last_now)) {
                    (Some(s), Some(n)) => n.saturating_duration_since(s).as_secs_f32() * 1000.0,
                    _ => 0.0,
                };
                crate::animations::interpolate_styles(&act.from_style, &tr.target_style, cur_elapsed)
            } else {
                tr.target_style.clone()
            };
            let total_ms = crate::animations::transition_total_ms(
                &from_style.as_style_ref(),
                &next_target.as_style_ref(),
            );
            tr.target_style = next_target;
            if total_ms > 0.0 {
                tr.active = Some(ActiveTransition {
                    from_style,
                    started_at: redraw_now,
                    total_ms,
                });
                need_redraw = true;
            } else {
                tr.active = None;
            }
        }

        if let Some(now) = redraw_now {
            tr.last_now = Some(now);
            if let Some(ref mut act) = tr.active {
                let started = *act.started_at.get_or_insert(now);
                let elapsed_ms = now.saturating_duration_since(started).as_secs_f32() * 1000.0;
                if elapsed_ms < act.total_ms {
                    need_redraw = true;
                } else {
                    tr.active = None;
                }
            }
        }

        need_redraw
    }

    /// Effective self states for passes without a live cursor (`layout`, `operate`, `overlay`,
    /// peer/ancestor snapshots).
    #[inline]
    pub(crate) fn effective_self_states(&self) -> NodeStateFlags {
        let mut s = match &self.selector {
            Some(sel) => {
                let mut base = sel.forced_states;
                if sel.is_empty {
                    base = base.union(NodeStateFlags::EMPTY);
                }
                base
            }
            None => NodeStateFlags::NONE,
        };
        if self.live_hover {
            s = s.union(NodeStateFlags::HOVER);
        }
        if self.live_pressed {
            s = s.union(NodeStateFlags::ACTIVE);
        }
        if self.live_focused {
            s = s.union(NodeStateFlags::FOCUS);
        }
        s
    }

    /// Effective self states for live cursor passes (`draw`, `mouse_interaction`).
    ///
    /// Uses `cursor_over` directly instead of OR'ing stale `self.live_hover` so hover visuals
    /// never stick after mouse-out or window exit.
    #[inline]
    pub(crate) fn effective_self_states_for_draw(&self, cursor_over: bool) -> NodeStateFlags {
        let mut s = match &self.selector {
            Some(sel) => {
                let mut base = sel.forced_states;
                if sel.is_empty {
                    base = base.union(NodeStateFlags::EMPTY);
                }
                base
            }
            None => NodeStateFlags::NONE,
        };
        if cursor_over {
            s = s.union(NodeStateFlags::HOVER);
        }
        if self.live_pressed {
            s = s.union(NodeStateFlags::ACTIVE);
        }
        if self.live_focused {
            s = s.union(NodeStateFlags::FOCUS);
        }
        s
    }

    #[inline]
    pub(crate) fn attrs_slice(&self) -> &[NodeAttr] {
        self.selector
            .as_deref()
            .map_or(&[], IssSelectorTreeState::attrs_slice)
    }

    #[inline]
    pub(crate) fn markers(&self) -> SelectorMarkers {
        self.selector
            .as_deref()
            .map_or(SelectorMarkers::EMPTY, |s| s.markers)
    }
}

/// Unwraps transparent zero-visual scope wrappers (`IssThemeScope`, `IssDirScope`,
/// `IssThemeProvider`) to reach the underlying child tree node.
#[inline]
pub(crate) fn unwrap_transparent_scopes(mut tree: &Tree) -> &Tree {
    let scope_tag = tree::Tag::of::<crate::theme_scope::IssTransparentScopeTag>();
    while tree.tag == scope_tag {
        if let Some(inner) = tree.children.first() {
            tree = inner;
        } else {
            break;
        }
    }
    tree
}

/// Returns the [`IssBoxTreeState`] of an [`IssBox`] node (static or dynamic), if applicable.
#[inline]
pub(crate) fn downcast_box_tree_state(tree: &Tree) -> Option<&IssBoxTreeState> {
    if tree.tag == tree::Tag::of::<IssBoxTreeState>()
        || tree.tag == tree::Tag::of::<IssDynamicBoxTag>()
    {
        Some(tree.state.downcast_ref::<IssBoxTreeState>())
    } else {
        None
    }
}

/// Shared helper reading [`IssItemMeta`] from any child tree while transparently unwrapping
/// scope wrappers (`dark_scope`, `light_scope`, `theme_provider`, `dir_rtl`, `dir_ltr`).
#[inline]
pub(crate) fn read_iss_item_meta(tree: &Tree) -> Option<IssItemMeta> {
    let inner = unwrap_transparent_scopes(tree);
    downcast_box_tree_state(inner).map(|st| st.meta)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PosMode {
    None,
    Relative,
    Absolute,
}

/// Out-of-line storage for rare string/hover fields on [`IssBoxConfig`].
///
/// Bundling these into a single `Option<Box<IssBoxExtras>>` keeps `IssBoxConfig`
/// 48+ bytes smaller and reduces `Drop` glue to a single null check on the common path.
pub(crate) struct IssBoxExtras {
    pub(crate) transform_arbitrary: Option<String>,
    pub(crate) cursor_custom: Option<String>,
    pub(crate) hover_cursor: Option<Cursor>,
    pub(crate) hover_state: Option<StateStyle>,
}

impl IssBoxExtras {
    #[inline]
    pub(crate) fn pack(
        transform_arbitrary: Option<String>,
        cursor_custom: Option<String>,
        hover_cursor: Option<Cursor>,
        hover_state: Option<StateStyle>,
    ) -> Option<Box<Self>> {
        if transform_arbitrary.is_none()
            && cursor_custom.is_none()
            && hover_cursor.is_none()
            && hover_state.is_none()
        {
            None
        } else {
            Some(Box::new(Self {
                transform_arbitrary,
                cursor_custom,
                hover_cursor,
                hover_state,
            }))
        }
    }
}

/// Complete configuration for one unified [`IssBox`] widget.
pub(crate) struct IssBoxConfig {
    // Surface box
    pub(crate) width: Length,
    pub(crate) height: Length,
    pub(crate) max_width: f32,
    pub(crate) max_height: f32,
    pub(crate) border_pad: Padding,
    pub(crate) user_pad: Padding,
    pub(crate) align_x: Option<alignment::Horizontal>,
    pub(crate) align_y: Option<alignment::Vertical>,
    pub(crate) content_is_layout_delegate: bool,
    pub(crate) background: Option<Color>,
    pub(crate) cold_bg: Option<ColdBackground>,
    pub(crate) cold_effects: Option<ColdEffects>,
    pub(crate) cold_filters: Option<ColdFilters>,
    pub(crate) cold_transforms: Option<ColdTransforms>,
    pub(crate) shadow_preset: Option<ShadowPreset>,
    pub(crate) opacity: f32,
    pub(crate) border_widths: [f32; 4],
    pub(crate) border_colors: [Color; 4],
    pub(crate) border_style: BorderStyle,
    pub(crate) border_radius: [f32; 4],
    pub(crate) shadow: Shadow,
    pub(crate) text_color: Option<Color>,

    // Outline (`outline-*` / `outline-offset-*`)
    pub(crate) outline: Option<(f32, OutlineStyle, Color, f32)>,

    // Clipping / Overflow / Scroll
    pub(crate) is_scrollable: bool,
    pub(crate) is_clipped: bool,
    pub(crate) clip_x: bool,
    pub(crate) clip_y: bool,
    pub(crate) clip_rounded: bool,
    pub(crate) allow_overflow_x: bool,
    pub(crate) allow_overflow_y: bool,
    pub(crate) overscroll_x: Option<OverscrollBehavior>,
    pub(crate) overscroll_y: Option<OverscrollBehavior>,

    // Sizing / Aspect ratio constraints
    pub(crate) aspect_ratio: Option<f32>,
    pub(crate) needs_sized: bool,
    pub(crate) style_width: Option<IssLength>,
    pub(crate) style_height: Option<IssLength>,
    pub(crate) min_width: Option<IssLength>,
    pub(crate) max_width_len: Option<IssLength>,
    pub(crate) min_height: Option<IssLength>,
    pub(crate) max_height_len: Option<IssLength>,
    pub(crate) content_extra: Size,
    pub(crate) flex_grow: bool,
    pub(crate) is_flex_1: bool,
    pub(crate) abs_stretch_x: bool,
    pub(crate) abs_stretch_y: bool,

    // Ring, Inset Ring & Visibility
    pub(crate) ring_width: f32,
    pub(crate) ring_color: Color,
    pub(crate) ring_inset: bool,
    pub(crate) inset_ring_width: f32,
    pub(crate) inset_ring_color: Option<Color>,
    pub(crate) visibility: Visibility,

    // Outer Margin
    pub(crate) margin: [f32; 4],
    pub(crate) has_margin: bool,
    pub(crate) margin_auto_mask: u8,

    // Positioning
    pub(crate) pos_mode: PosMode,
    pub(crate) pos_top: Option<IssOffset>,
    pub(crate) pos_right: Option<IssOffset>,
    pub(crate) pos_bottom: Option<IssOffset>,
    pub(crate) pos_left: Option<IssOffset>,

    // Section 13: Interactivity (#165 cursor, #167 pointer-events) & boxed rare extras
    pub(crate) cursor: Option<Cursor>,
    pub(crate) pointer_events: Option<PointerEvents>,
    pub(crate) extras: Option<Box<IssBoxExtras>>,

    // Unified child metadata for parent containers
    pub(crate) meta: IssItemMeta,
}

impl IssBoxConfig {
    #[inline]
    pub(super) fn transform_arbitrary(&self) -> Option<&str> {
        self.extras
            .as_deref()
            .and_then(|e| e.transform_arbitrary.as_deref())
    }

    #[inline]
    pub(super) fn cursor_custom(&self) -> Option<&str> {
        self.extras
            .as_deref()
            .and_then(|e| e.cursor_custom.as_deref())
    }

    #[inline]
    pub(super) fn hover_cursor(&self) -> Option<Cursor> {
        self.extras.as_deref().and_then(|e| e.hover_cursor)
    }

    #[inline]
    pub(super) fn hover_state(&self) -> Option<&StateStyle> {
        self.extras.as_deref().and_then(|e| e.hover_state.as_ref())
    }

    #[inline]
    pub(super) fn active_zoom(&self) -> Option<f32> {
        let z = self
            .cold_transforms
            .as_ref()
            .and_then(ColdTransforms::zoom)?;
        if (z - 1.0).abs() > 1e-4 {
            Some(z)
        } else {
            None
        }
    }

    /// Returns `Some(Vector::new(dx, dy))` when this box has an active pure 2D translation.
    #[inline]
    pub(super) fn pure_2d_translation(&self, bounds: Rectangle) -> Option<Vector> {
        let tr = self.cold_transforms.as_ref()?;
        let eff_bounds = match self.active_zoom() {
            Some(z) => Rectangle {
                x: bounds.x,
                y: bounds.y,
                width: (bounds.width * z).round(),
                height: (bounds.height * z).round(),
            },
            None => bounds,
        };
        crate::transforms::pure_2d_translation(tr, self.transform_arbitrary(), eff_bounds)
    }
}

/// Dynamic resolution parameters stored out-of-line for selector/theme/pseudo [`IssBox`] nodes.
pub(crate) struct DynamicBoxState {
    pub(crate) base_style: Box<IssStyle>,
    pub(crate) align_x_override: Option<alignment::Horizontal>,
    pub(crate) align_y_override: Option<alignment::Vertical>,
    pub(crate) skip_user_padding: bool,
    pub(crate) forced_state: IssNodeState,
    pub(crate) content_is_layout_delegate: bool,
    pub(crate) is_empty: bool,
    pub(crate) is_direct_child_host: bool,
    pub(crate) has_pseudo: bool,
    pub(crate) has_transition: bool,
}

impl DynamicBoxState {
    #[inline]
    pub(super) fn base_pure_2d_translation(&self, bounds: Rectangle) -> Option<Vector> {
        let sref = self.base_style.as_style_ref();
        let tr = sref.cold_transforms()?;
        let eff_bounds = match tr.zoom().filter(|&z| (z - 1.0).abs() > 1e-4) {
            Some(z) => Rectangle {
                x: bounds.x,
                y: bounds.y,
                width: (bounds.width * z).round(),
                height: (bounds.height * z).round(),
            },
            None => bounds,
        };
        crate::transforms::pure_2d_translation(tr, sref.transform_arbitrary(), eff_bounds)
    }

    #[inline]
    pub(super) fn direct_child_hint(&self, child_tree: &Tree) -> Option<IssNativeStyleHint> {
        if self.is_direct_child_host && child_tree.tag == tree::Tag::of::<IssNativeStyleHint>() {
            Some(*child_tree.state.downcast_ref::<IssNativeStyleHint>())
        } else {
            None
        }
    }

    pub(super) fn initial_meta(&self) -> IssItemMeta {
        build_selector_box_cfg(
            &self.base_style,
            self.align_x_override,
            self.align_y_override,
            self.skip_user_padding,
            false,
            self.content_is_layout_delegate && !self.has_pseudo,
        )
        .meta
    }
}

/// Zero-cost borrowed vs dynamically resolved [`IssBoxConfig`].
pub(super) enum ResolvedCfg<'c> {
    Borrowed(&'c IssBoxConfig),
    Owned(Box<IssBoxConfig>),
}

impl<'c> ResolvedCfg<'c> {
    #[inline]
    pub(super) fn as_ref(&self) -> &IssBoxConfig {
        match self {
            Self::Borrowed(c) => c,
            Self::Owned(c) => c,
        }
    }
}

/// Optional in-flow `::before` / `::after` layout parameters extracted in the unified resolve pass.
pub(super) struct InflowPseudos {
    pub(super) before: Option<IssStyle>,
    pub(super) after: Option<IssStyle>,
    pub(super) vertical: bool,
    pub(super) rtl: bool,
    pub(super) gap: f32,
    pub(super) align_items: AlignItems,
}

impl InflowPseudos {
    #[inline]
    pub(super) fn is_empty(&self) -> bool {
        self.before.is_none() && self.after.is_none()
    }
}

/// Optional absolute `::before` / `::after` styles extracted in the unified resolve pass.
pub(super) struct AbsPseudos {
    pub(super) before: Option<IssStyle>,
    pub(super) after: Option<IssStyle>,
    pub(super) rtl: bool,
}

impl AbsPseudos {
    #[inline]
    pub(super) fn is_empty(&self) -> bool {
        self.before.is_none() && self.after.is_none()
    }
}

/// Single resolved pass snapshot produced by [`IssBox::resolve`].
pub(super) struct ResolvedBox<'c> {
    pub(super) cfg: ResolvedCfg<'c>,
    pub(super) is_hidden: bool,
    pub(super) is_query_container: bool,
    pub(super) container_name: Option<InlineStr<24>>,
    pub(super) layout_override: Option<DynamicLayoutOverride>,
    pub(super) inflow_pseudos: Option<InflowPseudos>,
    pub(super) abs_pseudos: Option<AbsPseudos>,
    pub(super) self_states: NodeStateFlags,
    pub(super) desc_states: NodeStateFlags,
    pub(super) desc_attrs: Vec<NodeAttr>,
    pub(super) suppress_native_child: bool,
    /// Un-interpolated resolved target `IssStyle` (populated ONLY when `has_transition == true`).
    pub(super) transition_target: Option<Box<IssStyle>>,
}

#[inline]
pub(super) fn inverse_translate_cursor(cursor: mouse::Cursor, shift: Vector) -> mouse::Cursor {
    match cursor {
        mouse::Cursor::Available(p) => mouse::Cursor::Available(p - shift),
        mouse::Cursor::Levitating(p) => mouse::Cursor::Levitating(p - shift),
        mouse::Cursor::Unavailable => mouse::Cursor::Unavailable,
    }
}

#[inline]
pub(super) fn shift_viewport(viewport: &Rectangle, shift: Vector) -> Rectangle {
    Rectangle {
        x: viewport.x - shift.x,
        y: viewport.y - shift.y,
        width: viewport.width,
        height: viewport.height,
    }
}

#[inline]
fn scale_color_alpha(mut c: Color, opacity: f32) -> Color {
    if opacity < 0.999 {
        c.a = (c.a * opacity).clamp(0.0, 1.0);
    }
    c
}

/// Returns `true` if any descendant within the current isolation boundary uses `mix-blend-mode != normal`
/// or an active `backdrop-filter`.
pub(crate) fn subtree_needs_backdrop(tree: &Tree) -> bool {
    if let Some(st) = downcast_box_tree_state(tree) {
        let meta = st.meta;
        if meta.has_backdrop_filter {
            return true;
        }
        if meta.has_mix_blend {
            return true;
        }
        // Per CSS Filter Effects 2 & Compositing 1, `isolation: isolate` isolates `mix-blend-mode`
        // descendants, NOT `backdrop-filter` descendants (which still sample the enclosing backdrop).
        if meta.isolated {
            return subtree_needs_backdrop_filter(tree);
        }
    }
    for child in &tree.children {
        if subtree_needs_backdrop(child) {
            return true;
        }
    }
    false
}

pub(crate) fn subtree_needs_backdrop_filter(tree: &Tree) -> bool {
    for child in &tree.children {
        if downcast_box_tree_state(child).is_some_and(|st| st.meta.has_backdrop_filter) {
            return true;
        }
        if subtree_needs_backdrop_filter(child) {
            return true;
        }
    }
    false
}

pub(crate) fn subtree_needs_mix_blend(tree: &Tree) -> bool {
    if let Some(st) = downcast_box_tree_state(tree) {
        let meta = st.meta;
        if meta.has_mix_blend {
            return true;
        }
        if meta.isolated {
            return false;
        }
    }
    for child in &tree.children {
        if subtree_needs_mix_blend(child) {
            return true;
        }
    }
    false
}

/// Static vs dynamic mode for [`IssBox`].
///
/// `Static(IssBoxConfig)` is kept unboxed intentionally so static boxes stay single-allocation
/// inside `iced::Element::new(...)`.
#[allow(clippy::large_enum_variant)]
pub(crate) enum IssBoxMode {
    Static(IssBoxConfig),
    Dynamic(Box<DynamicBoxState>),
}

/// Unified ISS styled box widget (combining static boxes, selector/theme/container-query boxes,
/// scrollable containers, and `before:`/`after:` pseudo-element hosts into one widget).
pub struct IssBox<'a, Message, Theme, Renderer> {
    pub(super) content: Element<'a, Message, Theme, Renderer>,
    pub(super) mode: IssBoxMode,
    /// Explicitly records whether `self.content` was wrapped in `Scrollable(Container(inner).padding(u_pad))`.
    pub(super) has_wrapped_scrollable: bool,
}

/// Semantic alias for the unified [`IssBox`] node.
pub type IssNode<'a, Message, Theme, Renderer> = IssBox<'a, Message, Theme, Renderer>;

impl<'a, Message, Theme, Renderer> IssBox<'a, Message, Theme, Renderer> {
    /// Constructs a static [`IssBox`] (zero-overhead fast path).
    pub(crate) fn new(content: Element<'a, Message, Theme, Renderer>, cfg: IssBoxConfig) -> Self {
        Self {
            content,
            mode: IssBoxMode::Static(cfg),
            has_wrapped_scrollable: false,
        }
    }

    /// Constructs a static [`IssBox`] with explicit `has_wrapped_scrollable` tracking.
    pub(crate) fn new_static(
        content: Element<'a, Message, Theme, Renderer>,
        cfg: IssBoxConfig,
        has_wrapped_scrollable: bool,
    ) -> Self {
        Self {
            content,
            mode: IssBoxMode::Static(cfg),
            has_wrapped_scrollable,
        }
    }

    /// Constructs a dynamic [`IssBox`] evaluating selectors, themes, container queries,
    /// interactive states, and optional `before:`/`after:` pseudo-elements in one unified pass.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new_dynamic(
        content: Element<'a, Message, Theme, Renderer>,
        base_style: IssStyle,
        align_x_override: Option<alignment::Horizontal>,
        align_y_override: Option<alignment::Vertical>,
        skip_user_padding: bool,
        forced_state: IssNodeState,
        content_is_layout_delegate: bool,
        is_empty: bool,
        has_pseudo: bool,
        has_wrapped_scrollable: bool,
    ) -> Self {
        let has_transition = crate::widgets::style_has_transition(&base_style.as_style_ref());
        Self {
            content,
            mode: IssBoxMode::Dynamic(Box::new(DynamicBoxState {
                base_style: Box::new(base_style),
                align_x_override,
                align_y_override,
                skip_user_padding,
                forced_state,
                content_is_layout_delegate,
                is_empty,
                is_direct_child_host: false,
                has_pseudo,
                has_transition,
            })),
            has_wrapped_scrollable,
        }
    }

    /// Wraps a plain direct child inside a `*:*` parent so it receives inherited direct-child ops.
    pub(crate) fn direct_child_host(content: Element<'a, Message, Theme, Renderer>) -> Self {
        Self {
            content,
            mode: IssBoxMode::Dynamic(Box::new(DynamicBoxState {
                base_style: Box::new(IssStyle::EMPTY),
                align_x_override: None,
                align_y_override: None,
                skip_user_padding: false,
                forced_state: IssNodeState::NONE,
                content_is_layout_delegate: false,
                is_empty: false,
                is_direct_child_host: true,
                has_pseudo: false,
                has_transition: false,
            })),
            has_wrapped_scrollable: false,
        }
    }

    #[inline]
    pub(super) fn is_dynamic(&self) -> bool {
        matches!(self.mode, IssBoxMode::Dynamic(_))
    }

    #[inline]
    pub(super) fn has_pseudo(&self) -> bool {
        matches!(self.mode, IssBoxMode::Dynamic(ref d) if d.has_pseudo)
    }

    #[inline]
    pub(super) fn has_transition(&self) -> bool {
        matches!(self.mode, IssBoxMode::Dynamic(ref d) if d.has_transition)
    }

    /// Single unified resolution pass for static and dynamic boxes.
    ///
    /// - When `cursor_hover_override` is `Some(is_over)` (during `draw` / `mouse_interaction`),
    ///   uses live `is_over` directly without OR'ing stale `tree.live_hover`.
    /// - When `cursor_hover_override` is `None` (during `layout` / `operate` / `update` / `overlay`),
    ///   reads `st.effective_self_states()`.
    pub(super) fn resolve(
        &self,
        tree: &Tree,
        cursor_hover_override: Option<bool>,
        want_layout_override: bool,
        want_pseudos: bool,
    ) -> ResolvedBox<'_>
    where
        Renderer: iced::advanced::text::Renderer<Font = iced::font::Font> + 'static,
    {
        match &self.mode {
            IssBoxMode::Static(cfg) => ResolvedBox {
                cfg: ResolvedCfg::Borrowed(cfg),
                is_hidden: false,
                is_query_container: false,
                container_name: None,
                layout_override: None,
                inflow_pseudos: None,
                abs_pseudos: None,
                self_states: NodeStateFlags::NONE,
                desc_states: NodeStateFlags::NONE,
                desc_attrs: Vec::new(),
                suppress_native_child: false,
                transition_target: None,
            },
            IssBoxMode::Dynamic(dyn_state) => {
                let child_tree = &tree.children[0];
                let desc_states = subtree_node_states(child_tree);
                let desc_attrs = subtree_node_attrs(child_tree);
                let child_hint = dyn_state.direct_child_hint(child_tree);
                let box_st = tree.state.downcast_ref::<IssBoxTreeState>();
                let mut self_states = match cursor_hover_override {
                    Some(over) => box_st.effective_self_states_for_draw(over),
                    None => box_st.effective_self_states(),
                };
                // Propagate live native `TextInput` focus state into the wrapping `IssBox` so
                // `focus:ring-*`, `focus:outline-*`, and `dark:focus:ring-*` render around the
                // input bounds without mutating its inner border width.
                if child_tree.tag
                    == tree::Tag::of::<iced::widget::text_input::State<Renderer::Paragraph>>()
                    && child_tree
                        .state
                        .downcast_ref::<iced::widget::text_input::State<Renderer::Paragraph>>()
                        .is_focused()
                {
                    self_states = self_states
                        .union(NodeStateFlags::FOCUS)
                        .union(NodeStateFlags::FOCUS_VISIBLE);
                }
                let (ctx, desc_ops, direct_ops) = snapshot_current_selector_env_with_theme(
                    self_states,
                    dyn_state.forced_state.attrs(),
                    desc_states,
                    &desc_attrs,
                    dyn_state.is_empty,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let themed_base;
                let pseudo_src = if dyn_state.has_pseudo && dyn_state.base_style.has_theme_tokens()
                {
                    themed_base = crate::theme_scope::resolve_with_active_theme(&dyn_state.base_style);
                    &themed_base
                } else {
                    dyn_state.base_style.as_ref()
                };
                let mut effective =
                    resolve_cascaded_style(pseudo_src, &ctx, &desc_ops, &direct_ops);
                if let Some(hint) = child_hint {
                    hint.apply_onto(&mut effective);
                }
                // Propagate `**:text-<color>` down to native Iced `Text` children via `renderer::Style`.
                if effective.hot.text_color_opt().is_none() {
                    for e in dyn_state.base_style.as_style_ref().descendant_entries() {
                        if e.chain.is_empty() && e.key == iss_core::VariantKey::BASE {
                            if let StyleOp::TextColor(c) = e.op {
                                effective.apply_op(StyleOp::TextColor(c));
                            }
                        }
                    }
                }
                // Live CSS `transition-*` interpolation (zero overhead when `has_transition == false`).
                let transition_target = if dyn_state.has_transition {
                    let target_snapshot = effective.clone();
                    if let Some(tr) = box_st.transition.as_deref() {
                        if let Some(ref act) = tr.active {
                            let elapsed_ms = match (act.started_at, tr.last_now) {
                                (Some(start), Some(now)) => {
                                    now.saturating_duration_since(start).as_secs_f32() * 1000.0
                                }
                                _ => 0.0,
                            };
                            if elapsed_ms < act.total_ms {
                                effective = crate::animations::interpolate_styles(
                                    &act.from_style,
                                    &effective,
                                    elapsed_ms,
                                );
                            }
                        }
                    }
                    Some(Box::new(target_snapshot))
                } else {
                    None
                };

                let is_hidden = effective.is_hidden() || effective.is_sr_only();
                let rtl = ctx.direction.is_rtl();

                let (inflow_pseudos, abs_pseudos) = if dyn_state.has_pseudo && want_pseudos && !is_hidden {
                    let sref = pseudo_src.as_style_ref();
                    let before_opt = resolve_generated_pseudo_style(
                        &sref,
                        &effective,
                        PseudoElement::Before,
                        &ctx,
                    );
                    let after_opt = resolve_generated_pseudo_style(
                        &sref,
                        &effective,
                        PseudoElement::After,
                        &ctx,
                    );
                    let (before_inflow, before_abs) = match before_opt {
                        Some(ps) if is_pseudo_absolute(&ps) => (None, Some(ps)),
                        Some(ps) => (Some(ps), None),
                        None => (None, None),
                    };
                    let (after_inflow, after_abs) = match after_opt {
                        Some(ps) if is_pseudo_absolute(&ps) => (None, Some(ps)),
                        Some(ps) => (Some(ps), None),
                        None => (None, None),
                    };
                    let inflow = if before_inflow.is_some() || after_inflow.is_some() {
                        let vertical = before_inflow.as_ref().is_some_and(is_pseudo_block)
                            || after_inflow.as_ref().is_some_and(is_pseudo_block);
                        let eff_ref = effective.as_style_ref();
                        let gap = if vertical {
                            eff_ref.gap_y().unwrap_or(0.0)
                        } else {
                            eff_ref.gap_x().unwrap_or(0.0)
                        };
                        let align_items = eff_ref.align_items().unwrap_or(AlignItems::Center);
                        Some(InflowPseudos {
                            before: before_inflow,
                            after: after_inflow,
                            vertical,
                            rtl,
                            gap,
                            align_items,
                        })
                    } else {
                        None
                    };
                    let abs = if before_abs.is_some() || after_abs.is_some() {
                        Some(AbsPseudos {
                            before: before_abs,
                            after: after_abs,
                            rtl,
                        })
                    } else {
                        None
                    };
                    (inflow, abs)
                } else {
                    (None, None)
                };

                let has_inflow_pseudos = inflow_pseudos.as_ref().is_some_and(|p| !p.is_empty());
                let cfg = build_selector_box_cfg(
                    &effective,
                    dyn_state.align_x_override,
                    dyn_state.align_y_override,
                    dyn_state.skip_user_padding,
                    rtl,
                    dyn_state.content_is_layout_delegate && !has_inflow_pseudos,
                );
                let is_query_container = effective.is_query_container();
                let container_name = effective
                    .container_name()
                    .filter(|s| !s.is_empty())
                    .map(InlineStr::<24>::from_str);
                let layout_override = if want_layout_override && dyn_state.content_is_layout_delegate
                {
                    Some(DynamicLayoutOverride::from_style(&effective))
                } else {
                    None
                };

                ResolvedBox {
                    cfg: ResolvedCfg::Owned(Box::new(cfg)),
                    is_hidden,
                    is_query_container,
                    container_name,
                    layout_override,
                    inflow_pseudos,
                    abs_pseudos,
                    self_states,
                    desc_states,
                    desc_attrs,
                    suppress_native_child: child_hint.is_some(),
                    transition_target,
                }
            }
        }
    }

    pub(super) fn make_initial_tree_state(&self) -> IssBoxTreeState {
        match &self.mode {
            IssBoxMode::Static(cfg) => IssBoxTreeState::new_static(cfg.meta),
            IssBoxMode::Dynamic(dyn_state) => {
                let attrs = if dyn_state.forced_state.attrs().is_empty() {
                    None
                } else {
                    Some(dyn_state.forced_state.attrs().into())
                };
                let sel = IssSelectorTreeState::new(
                    *dyn_state.base_style.selector_markers(),
                    dyn_state.forced_state.flags(),
                    attrs,
                    dyn_state.is_empty,
                    style_may_be_hidden(&dyn_state.base_style),
                );
                IssBoxTreeState::new_dynamic(dyn_state.initial_meta(), sel)
            }
        }
    }
}

impl<'a, Message, Theme, Renderer> From<IssBox<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: adv_text::Renderer<Font = Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    fn from(b: IssBox<'a, Message, Theme, Renderer>) -> Self {
        Element::new(b)
    }
}
