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

use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_BOX_NODE_ID: AtomicU64 = AtomicU64::new(1);

use iced::advanced::image as adv_image;
use iced::advanced::layout::Layout;
use iced::advanced::text as adv_text;
use iced::advanced::widget::operation::{Focusable, Outcome, Scrollable, TextInput};
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::{Id, Operation};
use iced::alignment;
use iced::font::Font;
use iced::widget::image as widget_image;
use iced::{mouse, window, Color, Element, Event, Length, Padding, Rectangle, Shadow, Size, Vector};

use iss_core::{
    AlignItems, BorderStyle, BreakEdge, BreakInside, Clear, ColdBackground, ColdEffects,
    ColdFilters, ColdTransforms, Cursor, Float, ForcedColorAdjust, InlineStr, IssLength,
    IssOffset, IssStyle, NodeAttr, NodeStateFlags, OutlineStyle, OverscrollBehavior,
    PointerEvents, PseudoElement, Resize, ScrollSnapAlign, ScrollSnapStop, SelectorMarkers,
    ShadowPreset, StateStyle, StyleOp, TouchAction, UserSelect, Visibility, WillChange,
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
    pub(crate) opaque_surface: bool,
    pub(crate) is_clipped: bool,
    pub(crate) has_pointer_events_auto: bool,
    pub(crate) float: Option<Float>,
    pub(crate) clear: Option<Clear>,
    pub(crate) break_before: Option<BreakEdge>,
    pub(crate) break_after: Option<BreakEdge>,
    pub(crate) break_inside: Option<BreakInside>,
    pub(crate) margin_bottom: f32,
    pub(crate) has_flex_grid: bool,
    pub(crate) flex_grid: FlexGridItemMeta,
    pub(crate) scroll_snap_align: Option<ScrollSnapAlign>,
    pub(crate) scroll_snap_stop: Option<ScrollSnapStop>,
    pub(crate) scroll_margin: [f32; 4],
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

/// Out-of-line automatic keyframe animation clock stored ONLY on [`IssBox`] nodes whose style
/// configures a live Tailwind keyframe animation (`animate-spin`, `animate-ping`, `animate-pulse`,
/// or `animate-bounce`). Zero allocation and zero overhead for non-animated boxes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AnimationClock {
    pub(crate) preset: iss_core::AnimationPreset,
    /// Anchor timestamp captured on the first `Event::Window(window::Event::RedrawRequested(now))`.
    pub(crate) started_at: Option<std::time::Instant>,
    /// Most recent `RedrawRequested(now)` timestamp observed by `Widget::update`.
    pub(crate) last_now: Option<std::time::Instant>,
}

impl AnimationClock {
    #[inline]
    pub(crate) fn elapsed_secs(&self) -> f32 {
        match (self.started_at, self.last_now) {
            (Some(start), Some(now)) => now.saturating_duration_since(start).as_secs_f32(),
            _ => 0.0,
        }
    }
}

/// Out-of-line interactive `resize` drag state stored ONLY on [`IssBox`] nodes whose style
/// configures `resize`, `resize-x`, or `resize-y` (zero allocation otherwise).
#[derive(Debug, Clone, Copy)]
pub(crate) struct ResizeDragState {
    pub(crate) size: Option<Size>,
    pub(crate) dragging: bool,
    pub(crate) grab_origin: iced::Point,
    pub(crate) start_size: Size,
}

/// Unified `Tree::state` stored by every [`IssBox`] (both static and dynamic).
#[derive(Debug, Clone)]
pub(crate) struct IssBoxTreeState {
    pub(crate) meta: IssItemMeta,
    #[cfg_attr(not(feature = "wgpu"), allow(dead_code))]
    pub(crate) node_id: u64,
    #[cfg_attr(not(feature = "wgpu"), allow(dead_code))]
    pub(crate) diff_epoch: u64,
    #[cfg_attr(not(feature = "wgpu"), allow(dead_code))]
    pub(crate) visual_hash: u64,
    pub(crate) live_hover: bool,
    pub(crate) live_pressed: bool,
    pub(crate) live_focused: bool,
    pub(crate) live_focus_visible: bool,
    pub(crate) live_focus_within: bool,
    pub(crate) selector: Option<Box<IssSelectorTreeState>>,
    pub(crate) transition: Option<Box<TransitionState>>,
    pub(crate) animation: Option<Box<AnimationClock>>,
    pub(crate) resize_state: Option<Box<ResizeDragState>>,
    pub(crate) touch_state: Option<Box<crate::interactivity::TouchTrackState>>,
}

impl IssBoxTreeState {
    #[inline]
    pub(crate) fn new_static(meta: IssItemMeta) -> Self {
        Self {
            meta,
            node_id: NEXT_BOX_NODE_ID.fetch_add(1, Ordering::Relaxed),
            diff_epoch: 0,
            visual_hash: 0,
            live_hover: false,
            live_pressed: false,
            live_focused: false,
            live_focus_visible: false,
            live_focus_within: false,
            selector: None,
            transition: None,
            animation: None,
            resize_state: None,
            touch_state: None,
        }
    }

    #[inline]
    pub(crate) fn new_dynamic(meta: IssItemMeta, selector: IssSelectorTreeState) -> Self {
        Self {
            meta,
            node_id: NEXT_BOX_NODE_ID.fetch_add(1, Ordering::Relaxed),
            diff_epoch: 0,
            visual_hash: 0,
            live_hover: false,
            live_pressed: false,
            live_focused: false,
            live_focus_visible: false,
            live_focus_within: false,
            selector: Some(Box::new(selector)),
            transition: None,
            animation: None,
            resize_state: None,
            touch_state: None,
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

    /// Reconciles live Tailwind keyframe animation playback (`animate-spin`, `animate-ping`,
    /// `animate-pulse`, `animate-bounce`) against the newly resolved `active_preset` and optional
    /// `RedrawRequested(now)` timestamp.
    ///
    /// Returns `true` when another frame must be requested (`RedrawRequest::NextFrame`);
    /// returns `false` when `active_preset` is `None` (e.g. `animate-none`,
    /// `motion-reduce:animate-none`, or inactive hover variant) so idle widgets consume `0%` CPU.
    pub(crate) fn reconcile_animation(
        &mut self,
        active_preset: Option<iss_core::AnimationPreset>,
        redraw_now: Option<std::time::Instant>,
    ) -> bool {
        let Some(preset) = active_preset else {
            self.animation = None;
            return false;
        };

        match self.animation.as_deref_mut() {
            Some(clock) if clock.preset == preset => {
                if let Some(now) = redraw_now {
                    clock.started_at.get_or_insert(now);
                    clock.last_now = Some(now);
                }
            }
            _ => {
                self.animation = Some(Box::new(AnimationClock {
                    preset,
                    started_at: redraw_now,
                    last_now: redraw_now,
                }));
            }
        }
        true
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
        if self.live_focus_visible {
            s = s.union(NodeStateFlags::FOCUS_VISIBLE);
        }
        if self.live_focus_within {
            s = s.union(NodeStateFlags::FOCUS_WITHIN);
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
        if self.live_focus_visible {
            s = s.union(NodeStateFlags::FOCUS_VISIBLE);
        }
        if self.live_focus_within {
            s = s.union(NodeStateFlags::FOCUS_WITHIN);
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
    Sticky,
    Fixed,
}

/// Out-of-line storage for rare string/hover fields on [`IssBoxConfig`].
///
/// Bundling these into a single `Option<Box<IssBoxExtras>>` keeps `IssBoxConfig`
/// 48+ bytes smaller and reduces `Drop` glue to a single null check on the common path.
pub(crate) struct IssBoxExtras {
    pub(crate) transform_arbitrary: Option<String>,
    pub(crate) bg_arbitrary_image: Option<String>,
    pub(crate) cursor_custom: Option<String>,
    pub(crate) hover_cursor: Option<Cursor>,
    pub(crate) hover_state: Option<StateStyle>,
}

impl IssBoxExtras {
    #[inline]
    pub(crate) fn pack(
        transform_arbitrary: Option<String>,
        bg_arbitrary_image: Option<String>,
        cursor_custom: Option<String>,
        hover_cursor: Option<Cursor>,
        hover_state: Option<StateStyle>,
    ) -> Option<Box<Self>> {
        if transform_arbitrary.is_none()
            && bg_arbitrary_image.is_none()
            && cursor_custom.is_none()
            && hover_cursor.is_none()
            && hover_state.is_none()
        {
            None
        } else {
            Some(Box::new(Self {
                transform_arbitrary,
                bg_arbitrary_image,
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

    // Section 13 & 14: Interactivity (#165 cursor, #167 pointer-events, #168 resize,
    // #178 touch-action, #179 user-select, #180 will-change, #184 forced-color-adjust)
    pub(crate) cursor: Option<Cursor>,
    pub(crate) pointer_events: Option<PointerEvents>,
    pub(crate) resize: Option<Resize>,
    pub(crate) touch_action: TouchAction,
    pub(crate) user_select: Option<UserSelect>,
    pub(crate) will_change: Option<WillChange>,
    pub(crate) forced_color_adjust: Option<ForcedColorAdjust>,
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
    pub(super) fn bg_arbitrary_image(&self) -> Option<&str> {
        self.extras
            .as_deref()
            .and_then(|e| e.bg_arbitrary_image.as_deref())
    }

    /// Computes a zero-allocation deterministic FNV-1a visual fingerprint of this box's
    /// rendered appearance for GPU offscreen subtree caching.
    pub(crate) fn visual_hash(
        &self,
        include_transform: bool,
        include_opacity: bool,
        include_filters: bool,
    ) -> u64 {
        use std::fmt::Write as _;

        struct Fnv(u64);
        impl Fnv {
            #[inline]
            fn u64(&mut self, v: u64) {
                self.0 ^= v;
                self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
            }
            #[inline]
            fn f32(&mut self, v: f32) {
                self.u64(u64::from(v.to_bits()));
            }
            #[inline]
            fn color(&mut self, c: Color) {
                self.f32(c.r);
                self.f32(c.g);
                self.f32(c.b);
                self.f32(c.a);
            }
        }
        impl std::fmt::Write for Fnv {
            fn write_str(&mut self, s: &str) -> std::fmt::Result {
                for &b in s.as_bytes() {
                    self.0 ^= u64::from(b);
                    self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
                }
                Ok(())
            }
        }

        let mut h = Fnv(0xcbf2_9ce4_8422_2325);
        if let Some(bg) = self.background {
            h.u64(1);
            h.color(bg);
        } else {
            h.u64(0);
        }
        if include_opacity {
            h.f32(self.opacity);
        }
        for w in self.border_widths {
            h.f32(w);
        }
        for c in self.border_colors {
            h.color(c);
        }
        h.u64(self.border_style as u64);
        for r in self.border_radius {
            h.f32(r);
        }
        h.color(self.shadow.color);
        h.f32(self.shadow.offset.x);
        h.f32(self.shadow.offset.y);
        h.f32(self.shadow.blur_radius);
        if let Some(sp) = self.shadow_preset {
            h.u64(sp as u64 + 1);
        }
        if let Some(tc) = self.text_color {
            h.u64(1);
            h.color(tc);
        }
        if let Some((ow, os, oc, oo)) = self.outline {
            h.u64(1);
            h.f32(ow);
            h.u64(os as u64);
            h.color(oc);
            h.f32(oo);
        }
        h.f32(self.ring_width);
        h.color(self.ring_color);
        h.u64(u64::from(self.ring_inset));
        h.f32(self.inset_ring_width);
        if let Some(irc) = self.inset_ring_color {
            h.color(irc);
        }
        h.u64(self.visibility as u64);
        h.u64(
            u64::from(self.is_clipped)
                | (u64::from(self.clip_x) << 1)
                | (u64::from(self.clip_y) << 2)
                | (u64::from(self.clip_rounded) << 3)
                | (u64::from(self.meta.isolated) << 4),
        );
        if let Some(fca) = self.forced_color_adjust {
            h.u64(fca as u64 + 1);
        }
        if let Some(ref bg) = self.cold_bg {
            h.u64(crate::backgrounds::hash_cold_bg(bg));
        }
        let mix_shadow = |h: &mut Fnv, s: &iss_core::CompactShadow| {
            h.u64(
                u64::from(s.dx_q as u16)
                    | (u64::from(s.dy_q as u16) << 16)
                    | (u64::from(s.blur_q as u16) << 32)
                    | (u64::from(s.spread_q as u16) << 48),
            );
            h.u64(
                u64::from(s.color.r)
                    | (u64::from(s.color.g) << 8)
                    | (u64::from(s.color.b) << 16)
                    | (u64::from(s.color.a) << 24),
            );
        };
        let mix_iss_color = |h: &mut Fnv, c: iss_core::IssColor| {
            h.u64(
                u64::from(c.r)
                    | (u64::from(c.g) << 8)
                    | (u64::from(c.b) << 16)
                    | (u64::from(c.a) << 24),
            );
        };
        if let Some(ref eff) = self.cold_effects {
            h.u64(u64::from(eff.packed_meta[0]) | (u64::from(eff.packed_meta[1]) << 32));
            mix_shadow(&mut h, &eff.outer_shadow_custom);
            mix_shadow(&mut h, &eff.inset_shadow_custom);
            mix_shadow(&mut h, &eff.text_shadow_custom);
            for &[a, b] in &eff.mask_stop_pos {
                h.u64(u64::from(a as u16) | (u64::from(b as u16) << 16));
            }
            h.u64(
                u64::from(eff.inset_ring_width_q)
                    | (u64::from(eff.shadow_flags) << 16)
                    | (u64::from(eff.shadow_alpha_q) << 32)
                    | (u64::from(eff.inset_shadow_alpha_q) << 48),
            );
            h.u64(
                u64::from(eff.text_shadow_alpha_q)
                    | (u64::from(eff.mask_flags) << 16)
                    | (u64::from(eff.mask_stop_units) << 32)
                    | (u64::from(eff.mask_stop_color_set) << 48),
            );
            h.u64(
                u64::from(eff.mask_linear_angle_q as u16)
                    | (u64::from(eff.mask_conic_angle_q as u16) << 16)
                    | (u64::from(eff.mask_pos_x_q as u16) << 32)
                    | (u64::from(eff.mask_pos_y_q as u16) << 48),
            );
            h.u64(
                u64::from(eff.mask_size_x_q as u16)
                    | (u64::from(eff.mask_size_y_q as u16) << 16)
                    | (u64::from(eff.mask_radial_at_x_q as u16) << 32)
                    | (u64::from(eff.mask_radial_at_y_q as u16) << 48),
            );
            mix_iss_color(&mut h, eff.shadow_color_raw);
            mix_iss_color(&mut h, eff.inset_shadow_color_raw);
            mix_iss_color(&mut h, eff.inset_ring_color_raw);
            mix_iss_color(&mut h, eff.text_shadow_color_raw);
            mix_iss_color(&mut h, eff.mask_from_color);
            mix_iss_color(&mut h, eff.mask_to_color);
        }
        if include_filters {
            if let Some(ref flt) = self.cold_filters {
                h.u64(u64::from(flt.filter_flags) | (u64::from(flt.backdrop_flags) << 32));
                mix_shadow(&mut h, &flt.drop_shadow_custom);
                mix_iss_color(&mut h, flt.drop_shadow_color_raw);
                h.u64(
                    u64::from(flt.drop_shadow_alpha_q)
                        | (u64::from(flt.blur_q) << 16)
                        | (u64::from(flt.brightness_q) << 32)
                        | (u64::from(flt.contrast_q) << 48),
                );
                h.u64(
                    u64::from(flt.grayscale_q)
                        | (u64::from(flt.hue_rotate_q as u16) << 16)
                        | (u64::from(flt.invert_q) << 32)
                        | (u64::from(flt.saturate_q) << 48),
                );
                h.u64(
                    u64::from(flt.sepia_q)
                        | (u64::from(flt.backdrop_blur_q) << 16)
                        | (u64::from(flt.backdrop_brightness_q) << 32)
                        | (u64::from(flt.backdrop_contrast_q) << 48),
                );
                h.u64(
                    u64::from(flt.backdrop_grayscale_q)
                        | (u64::from(flt.backdrop_hue_rotate_q as u16) << 16)
                        | (u64::from(flt.backdrop_invert_q) << 32)
                        | (u64::from(flt.backdrop_opacity_q) << 48),
                );
                h.u64(u64::from(flt.backdrop_saturate_q) | (u64::from(flt.backdrop_sepia_q) << 16));
            }
        } else if let Some(ref flt) = self.cold_filters {
            // Even when outer element filters are excluded, preserve backdrop-filter hash!
            h.u64(u64::from(flt.backdrop_flags));
        }
        if include_transform {
            if let Some(ref tr) = self.cold_transforms {
                h.u64(u64::from(tr.flags) | (u64::from(tr.flags2) << 32));
                h.f32(tr.translate_x);
                h.f32(tr.translate_y);
                h.f32(tr.translate_z);
                h.f32(tr.origin_x);
                h.f32(tr.origin_y);
                h.f32(tr.persp_origin_x);
                h.f32(tr.persp_origin_y);
                h.u64(
                    u64::from(tr.rotate_q as u16)
                        | (u64::from(tr.rotate_x_q as u16) << 16)
                        | (u64::from(tr.rotate_y_q as u16) << 32)
                        | (u64::from(tr.rotate_z_q as u16) << 48),
                );
                h.u64(
                    u64::from(tr.scale_x_q as u16)
                        | (u64::from(tr.scale_y_q as u16) << 16)
                        | (u64::from(tr.scale_z_q as u16) << 32)
                        | (u64::from(tr.skew_x_q as u16) << 48),
                );
                h.u64(
                    u64::from(tr.skew_y_q as u16)
                        | (u64::from(tr.origin_z_q as u16) << 16)
                        | (u64::from(tr.perspective_q) << 32)
                        | (u64::from(tr.zoom_q) << 48),
                );
            }
            if let Some(raw) = self.transform_arbitrary() {
                let _ = h.write_str(raw);
            }
        }
        if let Some(img) = self.bg_arbitrary_image() {
            let _ = h.write_str(img);
        }
        h.0
    }

    /// Returns the interactive drag grip rect for `resize`, `resize-x`, or `resize-y`,
    /// or `None` when `resize` is unset or `resize-none`.
    #[inline]
    pub(crate) fn resize_grip_rect(bounds: Rectangle, mode: Resize) -> Option<Rectangle> {
        let grip = 12.0_f32;
        match mode {
            Resize::None => None,
            Resize::Both => {
                let w = grip.min(bounds.width);
                let h = grip.min(bounds.height);
                Some(Rectangle {
                    x: bounds.x + bounds.width - w,
                    y: bounds.y + bounds.height - h,
                    width: w,
                    height: h,
                })
            }
            Resize::Horizontal => {
                let w = grip.min(bounds.width);
                Some(Rectangle {
                    x: bounds.x + bounds.width - w,
                    y: bounds.y,
                    width: w,
                    height: bounds.height,
                })
            }
            Resize::Vertical => {
                let h = grip.min(bounds.height);
                Some(Rectangle {
                    x: bounds.x,
                    y: bounds.y + bounds.height - h,
                    width: bounds.width,
                    height: h,
                })
            }
        }
    }

    /// Returns the mouse interaction cursor for an active `resize` mode.
    #[inline]
    pub(crate) fn resize_interaction(mode: Resize) -> mouse::Interaction {
        match mode {
            Resize::Both => mouse::Interaction::ResizingDiagonallyDown,
            Resize::Horizontal => mouse::Interaction::ResizingHorizontally,
            Resize::Vertical => mouse::Interaction::ResizingVertically,
            Resize::None => mouse::Interaction::None,
        }
    }

    /// Computes live visual/hit-test translation for `position: sticky` (clamped inside the
    /// active scroll container bounds) and `position: fixed` (anchored to the viewport across
    /// scroll offsets). Returns `None` when zero shift is active.
    #[inline]
    pub(crate) fn active_sticky_or_fixed_shift(&self, surface_bounds: Rectangle) -> Option<Vector> {
        match self.pos_mode {
            PosMode::Sticky => {
                let sc = crate::snap_scroll::current_scroll_context()?;
                let mut dx = 0.0_f32;
                let mut dy = 0.0_f32;
                if let Some(top_px) = self.pos_top.and_then(|o| o.resolve(sc.viewport.height)) {
                    let min_y = sc.viewport.y + sc.scroll_offset.y + top_px;
                    let max_y = (sc.content_bounds.y + sc.content_bounds.height
                        - surface_bounds.height)
                        .max(surface_bounds.y);
                    let clamped_y = surface_bounds.y.max(min_y).min(max_y);
                    dy = clamped_y - surface_bounds.y;
                } else if let Some(bot_px) =
                    self.pos_bottom.and_then(|o| o.resolve(sc.viewport.height))
                {
                    let max_y = sc.viewport.y + sc.viewport.height + sc.scroll_offset.y
                        - bot_px
                        - surface_bounds.height;
                    let min_y = sc.content_bounds.y.min(surface_bounds.y);
                    let clamped_y = surface_bounds.y.min(max_y).max(min_y);
                    dy = clamped_y - surface_bounds.y;
                }
                if let Some(left_px) = self.pos_left.and_then(|o| o.resolve(sc.viewport.width)) {
                    let min_x = sc.viewport.x + sc.scroll_offset.x + left_px;
                    let max_x = (sc.content_bounds.x + sc.content_bounds.width
                        - surface_bounds.width)
                        .max(surface_bounds.x);
                    let clamped_x = surface_bounds.x.max(min_x).min(max_x);
                    dx = clamped_x - surface_bounds.x;
                } else if let Some(right_px) =
                    self.pos_right.and_then(|o| o.resolve(sc.viewport.width))
                {
                    let max_x = sc.viewport.x + sc.viewport.width + sc.scroll_offset.x
                        - right_px
                        - surface_bounds.width;
                    let min_x = sc.content_bounds.x.min(surface_bounds.x);
                    let clamped_x = surface_bounds.x.min(max_x).max(min_x);
                    dx = clamped_x - surface_bounds.x;
                }
                if dx.abs() > 0.01 || dy.abs() > 0.01 {
                    Some(Vector::new(dx, dy))
                } else {
                    None
                }
            }
            PosMode::Fixed => {
                let sc = crate::snap_scroll::current_scroll_context()?;
                if sc.scroll_offset.x.abs() > 0.01 || sc.scroll_offset.y.abs() > 0.01 {
                    Some(sc.scroll_offset)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    #[inline]
    pub(crate) fn cursor_custom(&self) -> Option<&str> {
        self.extras
            .as_deref()
            .and_then(|e| e.cursor_custom.as_deref())
    }

    #[inline]
    pub(crate) fn hover_cursor(&self) -> Option<Cursor> {
        self.extras.as_deref().and_then(|e| e.hover_cursor)
    }

    #[inline]
    pub(crate) fn hover_state(&self) -> Option<&StateStyle> {
        self.extras.as_deref().and_then(|e| e.hover_state.as_ref())
    }

    #[inline]
    pub(crate) fn active_zoom(&self) -> Option<f32> {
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
    pub(crate) fn pure_2d_translation(&self, bounds: Rectangle) -> Option<Vector> {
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

    /// Inverse-maps `(cursor, viewport)` through this box's active 2D/3D transform
    /// (`translate`, `rotate`, `scale`, `skew`, `perspective`, `backface-hidden`) and CSS `zoom`.
    #[inline]
    pub(crate) fn inverse_map_cursor_and_viewport(
        &self,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        bounds: Rectangle,
    ) -> (mouse::Cursor, Rectangle) {
        crate::transforms::inverse_map_cursor_and_viewport(
            cursor,
            viewport,
            self.cold_transforms.as_ref(),
            self.transform_arbitrary(),
            self.active_zoom(),
            bounds,
        )
    }

    /// Pushes this box's child perspective context (if any) for nested 3D hit-testing.
    #[inline]
    pub(crate) fn push_child_perspective(
        &self,
        bounds: Rectangle,
    ) -> Option<crate::transforms::PerspectiveGuard> {
        let eff_bounds = match self.active_zoom() {
            Some(z) => Rectangle {
                x: bounds.x,
                y: bounds.y,
                width: (bounds.width * z).round(),
                height: (bounds.height * z).round(),
            },
            None => bounds,
        };
        crate::transforms::child_perspective_update(self.cold_transforms.as_ref(), eff_bounds)
            .map(crate::transforms::PerspectiveGuard::push)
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
    pub(crate) has_animation: bool,
    pub(crate) needs_descendant_scan: bool,
    pub(crate) has_hover_effect: bool,
    pub(crate) has_focus_variant: bool,
}

impl DynamicBoxState {
    #[inline]
    pub(super) fn base_inverse_map_cursor_and_viewport(
        &self,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        bounds: Rectangle,
    ) -> (mouse::Cursor, Rectangle) {
        let sref = self.base_style.as_style_ref();
        let tr = sref.cold_transforms();
        let zoom = tr.and_then(ColdTransforms::zoom);
        crate::transforms::inverse_map_cursor_and_viewport(
            cursor,
            viewport,
            tr,
            sref.transform_arbitrary(),
            zoom,
            bounds,
        )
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
    /// Active live keyframe animation preset (`Spin | Ping | Pulse | Bounce`), or `None` when
    /// `animate-none` / `motion-reduce:animate-none` / inactive.
    pub(super) active_animation: Option<iss_core::AnimationPreset>,
}

#[inline]
pub(crate) fn inverse_translate_cursor(cursor: mouse::Cursor, shift: Vector) -> mouse::Cursor {
    match cursor {
        mouse::Cursor::Available(p) => mouse::Cursor::Available(p - shift),
        mouse::Cursor::Levitating(p) => mouse::Cursor::Levitating(p - shift),
        mouse::Cursor::Unavailable => mouse::Cursor::Unavailable,
    }
}

#[inline]
pub(crate) fn shift_viewport(viewport: &Rectangle, shift: Vector) -> Rectangle {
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

/// Returns `true` if any descendant within `tree` uses `backdrop-filter` or `mix-blend-mode`
/// WITHOUT being enclosed inside an `overflow-hidden` (`is_clipped`) container.
fn subtree_has_unclipped_backdrop(tree: &Tree) -> bool {
    for child in &tree.children {
        if let Some(st) = downcast_box_tree_state(child) {
            let meta = st.meta;
            if meta.has_backdrop_filter || meta.has_mix_blend {
                return true;
            }
            if meta.is_clipped {
                continue;
            }
        }
        if subtree_has_unclipped_backdrop(child) {
            return true;
        }
    }
    false
}

/// Returns `true` if an `IssBox` has a 100% opaque surface (solid or all-opaque gradient,
/// full opacity, normal blend, no backdrop-filter, non-text background clip).
#[inline]
pub(crate) fn is_opaque_box_surface(
    raw_bg: Option<Color>,
    cold_bg: Option<&ColdBackground>,
    opacity: f32,
    has_mix_blend: bool,
    has_backdrop_filter: bool,
) -> bool {
    if opacity < 0.999 || has_mix_blend || has_backdrop_filter {
        return false;
    }
    if cold_bg.is_some_and(|b| b.clip == Some(iss_core::BgClip::Text)) {
        return false;
    }
    if raw_bg.is_some_and(|c| c.a >= 0.999) {
        return true;
    }
    if let Some(bg) = cold_bg {
        if matches!(
            bg.image_kind,
            Some(
                iss_core::BgImageKind::LinearDir
                    | iss_core::BgImageKind::LinearAngle
                    | iss_core::BgImageKind::Radial
                    | iss_core::BgImageKind::Conic
            )
        ) {
            let has_from = (bg.color_mask & 1) != 0;
            let has_via = (bg.color_mask & 2) != 0 && (bg.color_mask & 8) == 0;
            let has_to = (bg.color_mask & 4) != 0;
            if has_from && has_to {
                let from_ok = bg.from_color_raw.a == 255;
                let via_ok = !has_via || bg.via_color_raw.a == 255;
                let to_ok = bg.to_color_raw.a == 255;
                if from_ok && via_ok && to_ok {
                    return true;
                }
            }
        }
    }
    false
}

/// Returns `true` if any descendant within the current isolation / opaque backdrop boundary
/// uses `mix-blend-mode != normal` or an active `backdrop-filter`.
pub(crate) fn subtree_needs_backdrop(tree: &Tree) -> bool {
    if let Some(st) = downcast_box_tree_state(tree) {
        let meta = st.meta;
        if meta.has_backdrop_filter {
            return true;
        }
        if meta.has_mix_blend {
            return true;
        }
        // An opaque box that either clips its own children (`overflow-hidden`) or only contains
        // backdrop/blend descendants inside clipped subtrees completely occludes everything behind
        // it, so it owns its own tight backdrop group instead of forcing an ancestor (e.g. a
        // full-window root container) to rasterize the entire window offscreen.
        if meta.opaque_surface && (meta.is_clipped || !subtree_has_unclipped_backdrop(tree)) {
            return false;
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
        if let Some(st) = downcast_box_tree_state(child) {
            if st.meta.has_backdrop_filter {
                return true;
            }
            if st.meta.opaque_surface
                && (st.meta.is_clipped || !subtree_has_unclipped_backdrop(child))
            {
                continue;
            }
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
        if meta.opaque_surface && (meta.is_clipped || !subtree_has_unclipped_backdrop(tree)) {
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
        let sref = base_style.as_style_ref();
        let has_transition = crate::widgets::style_has_transition(&sref);
        let has_animation = crate::widgets::style_has_active_animation(&sref);
        let markers = sref.selector_markers();
        let has_sel = sref.has_selector_features();
        let is_group_or_peer = markers.has_any_group() || markers.has_any_peer();
        let needs_descendant_scan = has_sel || markers.has_any_group();
        let has_hover_effect = has_sel
            || is_group_or_peer
            || has_transition
            || sref.variants().iter().any(|v| {
                v.key.contains(iss_core::VariantKey::HOVER)
                    || v.key.contains(iss_core::VariantKey::ACTIVE)
            });
        let has_focus_variant = has_sel
            || is_group_or_peer
            || sref.variants().iter().any(|v| {
                v.key.contains(iss_core::VariantKey::FOCUS)
                    || v.key.contains(iss_core::VariantKey::FOCUS_VISIBLE)
            });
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
                has_animation,
                needs_descendant_scan,
                has_hover_effect,
                has_focus_variant,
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
                has_animation: false,
                needs_descendant_scan: false,
                has_hover_effect: true,
                has_focus_variant: true,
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

    #[inline]
    pub(super) fn has_animation(&self) -> bool {
        matches!(self.mode, IssBoxMode::Dynamic(ref d) if d.has_animation)
    }

    #[inline]
    pub(super) fn has_hover_effect(&self) -> bool {
        match &self.mode {
            IssBoxMode::Static(cfg) => cfg.hover_state().is_some(),
            IssBoxMode::Dynamic(d) => d.has_hover_effect,
        }
    }

    #[inline]
    pub(super) fn has_focus_variant(&self) -> bool {
        matches!(self.mode, IssBoxMode::Dynamic(ref d) if d.has_focus_variant)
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
                active_animation: None,
            },
            IssBoxMode::Dynamic(dyn_state) => {
                let child_tree = &tree.children[0];
                let (desc_states, desc_attrs) = if dyn_state.needs_descendant_scan {
                    (
                        subtree_node_states(child_tree),
                        subtree_node_attrs(child_tree),
                    )
                } else {
                    (NodeStateFlags::NONE, Vec::new())
                };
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

                // Live Tailwind keyframe animations (`animate-spin`, `animate-ping`,
                // `animate-pulse`, `animate-bounce`) advancing on `RedrawRequested(now)` while
                // honoring `motion-reduce:animate-none` and `animate-none` with zero idle CPU.
                let active_animation = if dyn_state.has_animation {
                    let preset = effective
                        .get_animation()
                        .filter(|&p| crate::widgets::is_live_animation_preset(p));
                    if let Some(p) = preset {
                        let elapsed_secs = box_st
                            .animation
                            .as_deref()
                            .filter(|c| c.preset == p)
                            .map_or(0.0, AnimationClock::elapsed_secs);
                        crate::animations::apply_animation_time_in_place(
                            &mut effective,
                            elapsed_secs,
                        );
                    }
                    preset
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
                    active_animation,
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

// ============================================================================
// Zero-`unsafe` Generic Focus Reporting & Iced `Operation::focusable` Probing
// ============================================================================

const FOCUS_BIT_HAS_DIRECT: u8 = 1 << 0;
const FOCUS_BIT_DIRECT_FOCUSED: u8 = 1 << 1;
const FOCUS_BIT_DIRECT_VISIBLE: u8 = 1 << 2;
const FOCUS_BIT_DESCENDANT_FOCUSED: u8 = 1 << 3;
const FOCUS_BIT_HAS_DESCENDANT_REPORT: u8 = 1 << 4;

thread_local! {
    static FOCUS_REPORT_SLOT: Cell<u8> = const { Cell::new(0) };
    static IN_FOCUS_PROBE: Cell<bool> = const { Cell::new(false) };
}

/// Reports live focus state from a custom focusable widget during `Widget::update` or
/// `Widget::operate` so an enclosing [`IssBox`] or [`crate::IssSurface`] activates `focus:*`,
/// `focus-visible:*`, and ancestor `focus-within:*` automatically.
///
/// Widgets that implement standard Iced [`Operation::focusable`] are also detected automatically
/// without needing to call this hook; calling `report_focused` overrides or supplements probing
/// with zero heap allocation.
#[inline]
pub fn report_focused(focused: bool) {
    report_focus_visible(focused, focused);
}

/// Like [`report_focused`], allowing custom widgets to distinguish pointer focus
/// (`focused = true, focus_visible = false`) from keyboard/focus-visible focus
/// (`focused = true, focus_visible = true`).
#[inline]
pub fn report_focus_visible(focused: bool, focus_visible: bool) {
    FOCUS_REPORT_SLOT.with(|slot| {
        let mut bits =
            slot.get() & (FOCUS_BIT_DESCENDANT_FOCUSED | FOCUS_BIT_HAS_DESCENDANT_REPORT);
        bits |= FOCUS_BIT_HAS_DIRECT;
        if focused {
            bits |= FOCUS_BIT_DIRECT_FOCUSED;
            if focus_visible {
                bits |= FOCUS_BIT_DIRECT_VISIBLE;
            }
        }
        slot.set(bits);
    });
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct FocusReport {
    pub(crate) has_direct: bool,
    pub(crate) direct_focused: bool,
    pub(crate) direct_focus_visible: bool,
    pub(crate) has_descendant_report: bool,
    pub(crate) descendant_focused: bool,
}

/// Zero-allocation RAII focus report collector pushed around child `update` / `operate` calls.
pub(crate) struct FocusReportGuard {
    prev: u8,
    finished: bool,
}

impl FocusReportGuard {
    #[inline]
    pub(crate) fn enter() -> Self {
        let prev = FOCUS_REPORT_SLOT.with(|s| {
            let p = s.get();
            s.set(0);
            p
        });
        Self {
            prev,
            finished: false,
        }
    }

    #[inline]
    pub(crate) fn finish(mut self) -> FocusReport {
        self.finished = true;
        let cur = FOCUS_REPORT_SLOT.with(|s| {
            let c = s.get();
            let mut next_parent = self.prev;
            if (c & (FOCUS_BIT_HAS_DIRECT | FOCUS_BIT_HAS_DESCENDANT_REPORT)) != 0 {
                next_parent |= FOCUS_BIT_HAS_DESCENDANT_REPORT;
            }
            if (c & (FOCUS_BIT_DIRECT_FOCUSED | FOCUS_BIT_DESCENDANT_FOCUSED)) != 0 {
                next_parent |= FOCUS_BIT_DESCENDANT_FOCUSED;
            }
            s.set(next_parent);
            c
        });
        FocusReport {
            has_direct: (cur & FOCUS_BIT_HAS_DIRECT) != 0,
            direct_focused: (cur & FOCUS_BIT_DIRECT_FOCUSED) != 0,
            direct_focus_visible: (cur & FOCUS_BIT_DIRECT_VISIBLE) != 0,
            has_descendant_report: (cur & FOCUS_BIT_HAS_DESCENDANT_REPORT) != 0,
            descendant_focused: (cur & FOCUS_BIT_DESCENDANT_FOCUSED) != 0,
        }
    }

    /// Marks the currently active parent focus-report slot as having a focused descendant.
    #[inline]
    pub(crate) fn propagate_descendant_focused() {
        FOCUS_REPORT_SLOT.with(|s| {
            s.set(s.get() | FOCUS_BIT_DESCENDANT_FOCUSED | FOCUS_BIT_HAS_DESCENDANT_REPORT);
        });
    }
}

impl Drop for FocusReportGuard {
    #[inline]
    fn drop(&mut self) {
        if !self.finished {
            FOCUS_REPORT_SLOT.with(|s| s.set(self.prev));
        }
    }
}

#[inline]
pub(crate) fn in_focus_probe() -> bool {
    IN_FOCUS_PROBE.with(Cell::get)
}

#[inline]
pub(crate) fn is_focus_relevant_event(event: &Event) -> bool {
    matches!(
        event,
        Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::ButtonReleased(_))
            | Event::Keyboard(_)
            | Event::Touch(_)
            | Event::Window(window::Event::Focused | window::Event::Unfocused)
    )
}

struct FocusProbe {
    depth: u32,
    saw_focusable: bool,
    direct_focused: bool,
    descendant_focused: bool,
}

impl Operation for FocusProbe {
    fn container(&mut self, _id: Option<&Id>, _bounds: Rectangle) {}

    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        self.depth += 1;
        operate(self);
        self.depth -= 1;
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        self.saw_focusable = true;
        if state.is_focused() {
            if self.depth == 0 {
                self.direct_focused = true;
            } else {
                self.descendant_focused = true;
            }
        }
    }
}

/// Probes a child widget subtree using standard Iced [`Operation::focusable`] without recursion.
///
/// Returns `Some((direct_focused, descendant_focused))` when at least one `Focusable` widget
/// exists in the subtree, or `None` when none exist.
pub(crate) fn probe_child_focus<Message, Theme, Renderer>(
    content: &mut Element<'_, Message, Theme, Renderer>,
    child_tree: &mut Tree,
    content_layout: Layout<'_>,
    renderer: &Renderer,
) -> Option<(bool, bool)>
where
    Renderer: iced::advanced::Renderer,
{
    if in_focus_probe() {
        return None;
    }
    struct ProbeGuard(bool);
    impl Drop for ProbeGuard {
        #[inline]
        fn drop(&mut self) {
            IN_FOCUS_PROBE.with(|c| c.set(self.0));
        }
    }
    let prev = IN_FOCUS_PROBE.with(|c| {
        let p = c.get();
        c.set(true);
        p
    });
    let _g = ProbeGuard(prev);
    let mut probe = FocusProbe {
        depth: 0,
        saw_focusable: false,
        direct_focused: false,
        descendant_focused: false,
    };
    content
        .as_widget_mut()
        .operate(child_tree, content_layout, renderer, &mut probe);
    probe
        .saw_focusable
        .then_some((probe.direct_focused, probe.descendant_focused))
}

/// Single-pass `Operation` proxy that forwards every `Operation` method 1-to-1 to `inner`
/// (preserving early-stopping, `operation::scope`, `scroll_to`, `text_input`, `custom`, etc.)
/// while sniffing `Focusable::is_focused()` AFTER `inner.focusable(...)` runs, eliminating any
/// second traversal pass during `Widget::operate`.
struct FocusSniffOperation<'a> {
    inner: &'a mut dyn Operation,
    depth: u32,
    saw_focusable: bool,
    direct_focused: bool,
    descendant_focused: bool,
}

impl Operation for FocusSniffOperation<'_> {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        let next_depth = self.depth + 1;
        let saw_focusable = &mut self.saw_focusable;
        let direct_focused = &mut self.direct_focused;
        let descendant_focused = &mut self.descendant_focused;
        self.inner.traverse(&mut |next_inner| {
            let mut nested = FocusSniffOperation {
                inner: next_inner,
                depth: next_depth,
                saw_focusable: false,
                direct_focused: false,
                descendant_focused: false,
            };
            operate(&mut nested);
            *saw_focusable |= nested.saw_focusable;
            *direct_focused |= nested.direct_focused;
            *descendant_focused |= nested.descendant_focused;
        });
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        self.inner.container(id, bounds);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        self.inner
            .scrollable(id, bounds, content_bounds, translation, state);
    }

    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        self.inner.focusable(id, bounds, state);
        self.saw_focusable = true;
        if state.is_focused() {
            if self.depth == 0 {
                self.direct_focused = true;
            } else {
                self.descendant_focused = true;
            }
        }
    }

    fn text_input(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn TextInput) {
        self.inner.text_input(id, bounds, state);
    }

    fn text(&mut self, id: Option<&Id>, bounds: Rectangle, text: &str) {
        self.inner.text(id, bounds, text);
    }

    fn custom(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn std::any::Any) {
        self.inner.custom(id, bounds, state);
    }

    fn finish(&self) -> Outcome<()> {
        self.inner.finish()
    }
}

/// Runs `operation.container(None, surface_bounds)` + `operation.traverse(...)` on `content` in
/// a SINGLE pass while updating `IssBoxTreeState` focus flags for dynamic boxes.
#[allow(clippy::too_many_arguments)]
pub(crate) fn operate_box_content<Message, Theme, Renderer>(
    tree: &mut Tree,
    content: &mut Element<'_, Message, Theme, Renderer>,
    surface_bounds: Rectangle,
    content_layout: Layout<'_>,
    renderer: &Renderer,
    operation: &mut dyn Operation,
    is_dynamic: bool,
    is_layout_delegate: bool,
) where
    Renderer: iced::advanced::Renderer,
{
    operation.container(None, surface_bounds);
    if !is_dynamic || in_focus_probe() {
        operation.traverse(&mut |op| {
            content
                .as_widget_mut()
                .operate(&mut tree.children[0], content_layout, renderer, op);
        });
        return;
    }

    let mut saw_focusable = false;
    let mut direct_focused = false;
    let mut descendant_focused = false;
    let focus_guard = FocusReportGuard::enter();
    operation.traverse(&mut |op| {
        let mut sniff = FocusSniffOperation {
            inner: op,
            depth: 0,
            saw_focusable: false,
            direct_focused: false,
            descendant_focused: false,
        };
        content
            .as_widget_mut()
            .operate(&mut tree.children[0], content_layout, renderer, &mut sniff);
        saw_focusable |= sniff.saw_focusable;
        direct_focused |= sniff.direct_focused;
        descendant_focused |= sniff.descendant_focused;
    });
    let report = focus_guard.finish();

    if report.has_direct {
        let st = tree.state.downcast_mut::<IssBoxTreeState>();
        st.live_focused = report.direct_focused && !is_layout_delegate;
        st.live_focus_visible = report.direct_focus_visible && !is_layout_delegate;
        st.live_focus_within =
            report.descendant_focused || (report.direct_focused && is_layout_delegate);
    } else if saw_focusable {
        let st = tree.state.downcast_mut::<IssBoxTreeState>();
        st.live_focused = direct_focused && !is_layout_delegate;
        st.live_focus_visible = st.live_focused;
        st.live_focus_within =
            descendant_focused || (direct_focused && is_layout_delegate) || report.descendant_focused;
    } else if report.has_descendant_report {
        let st = tree.state.downcast_mut::<IssBoxTreeState>();
        st.live_focus_within = report.descendant_focused;
    }

    let st = tree.state.downcast_ref::<IssBoxTreeState>();
    if st.live_focused || st.live_focus_within {
        FocusReportGuard::propagate_descendant_focused();
    }
}

/// Synchronizes `live_focused`, `live_focus_visible`, and `live_focus_within` on `IssBoxTreeState`
/// from an explicit [`FocusReport`] and/or a [`probe_child_focus`] pass.
///
/// Returns `true` if any focus flag changed.
pub(crate) fn sync_box_focus_state<Message, Theme, Renderer>(
    tree: &mut Tree,
    content: &mut Element<'_, Message, Theme, Renderer>,
    content_layout: Layout<'_>,
    renderer: &Renderer,
    report: FocusReport,
    allow_probe: bool,
    is_layout_delegate: bool,
) -> bool
where
    Renderer: iced::advanced::Renderer,
{
    let (prev_f, prev_fv, prev_fw) = {
        let st = tree.state.downcast_ref::<IssBoxTreeState>();
        (st.live_focused, st.live_focus_visible, st.live_focus_within)
    };

    if report.has_direct {
        let st = tree.state.downcast_mut::<IssBoxTreeState>();
        st.live_focused = report.direct_focused && !is_layout_delegate;
        st.live_focus_visible = report.direct_focus_visible && !is_layout_delegate;
        st.live_focus_within =
            report.descendant_focused || (report.direct_focused && is_layout_delegate);
    } else if allow_probe {
        if let Some((direct, desc)) =
            probe_child_focus(content, &mut tree.children[0], content_layout, renderer)
        {
            let st = tree.state.downcast_mut::<IssBoxTreeState>();
            st.live_focused = direct && !is_layout_delegate;
            st.live_focus_visible = st.live_focused;
            st.live_focus_within =
                desc || (direct && is_layout_delegate) || report.descendant_focused;
        } else if report.has_descendant_report {
            let st = tree.state.downcast_mut::<IssBoxTreeState>();
            st.live_focus_within = report.descendant_focused;
        }
    } else if report.has_descendant_report {
        let st = tree.state.downcast_mut::<IssBoxTreeState>();
        st.live_focus_within = report.descendant_focused;
    }

    let st = tree.state.downcast_ref::<IssBoxTreeState>();
    if st.live_focused || st.live_focus_within {
        FocusReportGuard::propagate_descendant_focused();
    }
    st.live_focused != prev_f
        || st.live_focus_visible != prev_fv
        || st.live_focus_within != prev_fw
}
