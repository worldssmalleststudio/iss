//! Renderer-agnostic ISS layout & surface primitives requiring ONLY
//! `Renderer: iced::advanced::Renderer` and arbitrary `Theme` (including `Theme = ()`).
//!
//! Designed for applications and UI libraries that share a single `view()` function between
//! native desktop renderers (`iced::Renderer` / `iced_wgpu::Renderer` / `iced_tiny_skia::Renderer`)
//! and minimal headless test renderers implementing only `iced_core::Renderer`.
//!
//! All primitives store unified [`crate::iss_box::IssBoxTreeState`] metadata so `flex-1`,
//! `order-*`, `col-span-*`, `self-*`, `dark_scope`, `dir_rtl`, `theme_provider`, `group-*`,
//! `peer-*`, `focus:*`, `focus-within:*`, `@container`, `data-[...]`, and `aria-*` work
//! seamlessly across both `iss::surface::*` and full `iss::box_tw`/`row_tw`/`col_tw`.

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::alignment;
use iced::{mouse, Background, Border, Color, Element, Event, Length, Padding, Point, Rectangle, Shadow, Size, Vector};

use iss_core::{
    AlignContent, AlignItems, Display, FeatureFlags, FlexDirection, FlexWrap, GridAutoFlow,
    GridTrack, InlineStr, IssLength, IssOffset, IssStyle, JustifyContent, JustifyItems, NodeAttr,
    NodeStateFlags, PointerEvents, Position, StyleRef, Visibility,
};

use crate::container_query::{
    compute_container_content_width, ContainerQueryGuard, DynamicLayoutOverride,
    PendingLayoutOverrideGuard,
};
use crate::decorators::corners_to_radius;
use crate::flex_grid::{IssFlex, IssGrid};
use crate::interactivity::{
    cursor_with_custom_to_iced_interaction, is_pointer_events_suppressed,
    subtree_has_pointer_events_auto, PointerEventsGuard,
};
use crate::iss_box::{
    inverse_translate_cursor, is_focus_relevant_event, operate_box_content, shift_viewport,
    sync_box_focus_state, FocusReportGuard, IssBoxConfig, IssBoxTreeState, IssDynamicBoxTag,
    IssItemMeta, PosMode,
};
use crate::layout_m5::{is_hidden_element, IssHidden};
use crate::selector_box::{build_selector_box_cfg, selector_widget_size, style_may_be_hidden};
use crate::selector_ctx::{
    resolve_cascaded_style, snapshot_current_selector_env_with_theme, subtree_node_attrs,
    subtree_node_states, AncestorScopeGuard, IssNodeState, IssSelectorTreeState,
};
use crate::theme_scope::{AncestorOverlayScope, OverlayScope, ScopedOverlay};
use crate::widgets::{
    build_iss_box_config_and_inner, resolve_box_alignment, resolve_box_lengths_pub,
};
use crate::IntoIss;

struct DynamicSurfaceState {
    base_style: Box<IssStyle>,
    align_x_override: Option<alignment::Horizontal>,
    align_y_override: Option<alignment::Vertical>,
    forced_state: IssNodeState,
    content_is_layout_delegate: bool,
    is_empty: bool,
}

impl DynamicSurfaceState {
    fn initial_meta(&self) -> IssItemMeta {
        build_selector_box_cfg(
            &self.base_style,
            self.align_x_override,
            self.align_y_override,
            false,
            false,
            self.content_is_layout_delegate,
        )
        .meta
    }
}

#[allow(clippy::large_enum_variant)]
enum SurfaceMode {
    Static(IssBoxConfig),
    Dynamic(Box<DynamicSurfaceState>),
}

enum ResolvedSurfaceCfg<'c> {
    Borrowed(&'c IssBoxConfig),
    Owned(Box<IssBoxConfig>),
}

impl<'c> ResolvedSurfaceCfg<'c> {
    #[inline]
    fn as_ref(&self) -> &IssBoxConfig {
        match self {
            Self::Borrowed(c) => c,
            Self::Owned(c) => c,
        }
    }
}

struct ResolvedSurface<'c> {
    cfg: ResolvedSurfaceCfg<'c>,
    is_hidden: bool,
    is_query_container: bool,
    container_name: Option<InlineStr<24>>,
    layout_override: Option<DynamicLayoutOverride>,
    self_states: NodeStateFlags,
    desc_states: NodeStateFlags,
    desc_attrs: Vec<NodeAttr>,
}

/// Lightweight, renderer-agnostic ISS styled container requiring ONLY
/// `Renderer: iced::advanced::Renderer` and arbitrary `Theme`.
///
/// Renders solid backgrounds, borders (uniform or per-side), border radii, shadows, rings,
/// outlines, clipping, margins, padding, alignment, flex/grid item metadata, and live
/// dynamic selectors (`dark:*`, `rtl:*`, `@theme`, `@container`, `group-*`, `peer-*`,
/// `hover:*`, `active:*`, `focus:*`, `focus-visible:*`, `focus-within:*`, `data-[...]`, `aria-*`).
pub struct IssSurface<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    mode: SurfaceMode,
}

impl<'a, Message, Theme, Renderer> IssSurface<'a, Message, Theme, Renderer> {
    fn new_static(content: Element<'a, Message, Theme, Renderer>, cfg: IssBoxConfig) -> Self {
        Self {
            content,
            mode: SurfaceMode::Static(cfg),
        }
    }

    fn new_dynamic(
        content: Element<'a, Message, Theme, Renderer>,
        base_style: IssStyle,
        align_x_override: Option<alignment::Horizontal>,
        align_y_override: Option<alignment::Vertical>,
        forced_state: IssNodeState,
        content_is_layout_delegate: bool,
        is_empty: bool,
    ) -> Self {
        Self {
            content,
            mode: SurfaceMode::Dynamic(Box::new(DynamicSurfaceState {
                base_style: Box::new(base_style),
                align_x_override,
                align_y_override,
                forced_state,
                content_is_layout_delegate,
                is_empty,
            })),
        }
    }

    #[inline]
    fn is_dynamic(&self) -> bool {
        matches!(self.mode, SurfaceMode::Dynamic(_))
    }

    fn make_initial_tree_state(&self) -> IssBoxTreeState {
        match &self.mode {
            SurfaceMode::Static(cfg) => IssBoxTreeState::new_static(cfg.meta),
            SurfaceMode::Dynamic(dyn_state) => {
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

    fn resolve(
        &self,
        tree: &Tree,
        cursor_hover_override: Option<bool>,
        want_layout_override: bool,
    ) -> ResolvedSurface<'_> {
        match &self.mode {
            SurfaceMode::Static(cfg) => ResolvedSurface {
                cfg: ResolvedSurfaceCfg::Borrowed(cfg),
                is_hidden: false,
                is_query_container: false,
                container_name: None,
                layout_override: None,
                self_states: NodeStateFlags::NONE,
                desc_states: NodeStateFlags::NONE,
                desc_attrs: Vec::new(),
            },
            SurfaceMode::Dynamic(dyn_state) => {
                let child_tree = &tree.children[0];
                let desc_states = subtree_node_states(child_tree);
                let desc_attrs = subtree_node_attrs(child_tree);
                let box_st = tree.state.downcast_ref::<IssBoxTreeState>();
                let self_states = match cursor_hover_override {
                    Some(over) => box_st.effective_self_states_for_draw(over),
                    None => box_st.effective_self_states(),
                };
                let (ctx, desc_ops, direct_ops) = snapshot_current_selector_env_with_theme(
                    self_states,
                    dyn_state.forced_state.attrs(),
                    desc_states,
                    &desc_attrs,
                    dyn_state.is_empty,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let effective = resolve_cascaded_style(
                    dyn_state.base_style.as_ref(),
                    &ctx,
                    &desc_ops,
                    &direct_ops,
                );
                let is_hidden = effective.is_hidden() || effective.is_sr_only();
                let rtl = ctx.direction.is_rtl();
                let cfg = build_selector_box_cfg(
                    &effective,
                    dyn_state.align_x_override,
                    dyn_state.align_y_override,
                    false,
                    rtl,
                    dyn_state.content_is_layout_delegate,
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
                ResolvedSurface {
                    cfg: ResolvedSurfaceCfg::Owned(Box::new(cfg)),
                    is_hidden,
                    is_query_container,
                    container_name,
                    layout_override,
                    self_states,
                    desc_states,
                    desc_attrs,
                }
            }
        }
    }

    fn resolve_axis(len: Option<IssLength>, parent_max: f32, extra: f32) -> Option<f32> {
        match len? {
            IssLength::Px(px) => Some(px + extra),
            IssLength::Full
            | IssLength::Screen
            | IssLength::Svw
            | IssLength::Lvw
            | IssLength::Dvw
            | IssLength::Svh
            | IssLength::Lvh
            | IssLength::Dvh
                if parent_max.is_finite() =>
            {
                Some(parent_max + extra)
            }
            IssLength::Fraction(n, d) if parent_max.is_finite() && d > 0 => {
                Some(parent_max * (f32::from(n) / f32::from(d)) + extra)
            }
            IssLength::Percent(p) if parent_max.is_finite() => {
                Some(parent_max * (p / 100.0) + extra)
            }
            IssLength::Ch(c) => Some(c * 8.0 + extra),
            _ => None,
        }
    }

    fn surface_size_hint(cfg: &IssBoxConfig) -> Size<Length> {
        let mut s = Size::new(cfg.width, cfg.height);
        if cfg.aspect_ratio.is_some() || cfg.needs_sized {
            if matches!(cfg.style_width, Some(IssLength::Fraction(_, _))) && !cfg.flex_grow {
                s.width = Length::Shrink;
            }
            if matches!(cfg.style_height, Some(IssLength::Fraction(_, _))) && !cfg.flex_grow {
                s.height = Length::Shrink;
            }
        }
        s
    }

    fn box_size_hint(cfg: &IssBoxConfig) -> Size<Length> {
        let inner = Self::surface_size_hint(cfg);
        let auto_h = (cfg.margin_auto_mask & 0b1010) != 0;
        let auto_v = (cfg.margin_auto_mask & 0b0101) != 0;
        if auto_h || auto_v {
            Size::new(
                if auto_h || inner.width.is_fill() {
                    Length::Fill
                } else {
                    Length::Shrink
                },
                if auto_v || inner.height.is_fill() {
                    Length::Fill
                } else {
                    Length::Shrink
                },
            )
        } else if cfg.has_margin {
            Size::new(
                if inner.width.is_fill() || cfg.is_flex_1 {
                    Length::Fill
                } else {
                    Length::Shrink
                },
                if inner.height.is_fill() {
                    Length::Fill
                } else {
                    Length::Shrink
                },
            )
        } else {
            inner
        }
    }

    fn layout_surface_with_margin(
        content: &mut Element<'a, Message, Theme, Renderer>,
        cfg: &IssBoxConfig,
        child_tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> (layout::Node, Size)
    where
        Renderer: iced::advanced::Renderer,
    {
        let [mt, mr, mb, ml] = cfg.margin;
        let margin_h = ml + mr;
        let margin_v = mt + mb;
        let max_avail = limits.max();
        let inner_max = Size::new(
            if max_avail.width.is_finite() {
                (max_avail.width - margin_h).max(0.0)
            } else {
                f32::INFINITY
            },
            if max_avail.height.is_finite() {
                (max_avail.height - margin_v).max(0.0)
            } else {
                f32::INFINITY
            },
        );
        let min_avail = limits.min();
        let inner_min = Size::new(
            (min_avail.width - margin_h).max(0.0).min(inner_max.width),
            (min_avail.height - margin_v).max(0.0).min(inner_max.height),
        );

        let mut lo_w = inner_min.width;
        let mut hi_w = inner_max.width.min(cfg.max_width);
        let mut lo_h = inner_min.height;
        let mut hi_h = inner_max.height.min(cfg.max_height);

        if let Some(w) = Self::resolve_axis(cfg.style_width, inner_max.width, cfg.content_extra.width) {
            let clamped = w.clamp(0.0, hi_w);
            lo_w = clamped;
            hi_w = clamped;
        }
        if let Some(h) = Self::resolve_axis(cfg.style_height, inner_max.height, cfg.content_extra.height) {
            let clamped = h.clamp(0.0, hi_h);
            lo_h = clamped;
            hi_h = clamped;
        }
        if let Some(min_w) = Self::resolve_axis(cfg.min_width, inner_max.width, cfg.content_extra.width) {
            lo_w = lo_w.max(min_w.min(hi_w));
        }
        if let Some(max_w) = Self::resolve_axis(cfg.max_width_len, inner_max.width, cfg.content_extra.width) {
            hi_w = hi_w.min(max_w);
            lo_w = lo_w.min(hi_w);
        }
        if let Some(min_h) = Self::resolve_axis(cfg.min_height, inner_max.height, cfg.content_extra.height) {
            lo_h = lo_h.max(min_h.min(hi_h));
        }
        if let Some(max_h) = Self::resolve_axis(cfg.max_height_len, inner_max.height, cfg.content_extra.height) {
            hi_h = hi_h.min(max_h);
            lo_h = lo_h.min(hi_h);
        }

        let total_pad = Padding {
            top: cfg.border_pad.top + cfg.user_pad.top,
            right: cfg.border_pad.right + cfg.user_pad.right,
            bottom: cfg.border_pad.bottom + cfg.user_pad.bottom,
            left: cfg.border_pad.left + cfg.user_pad.left,
        };
        let pad_h = total_pad.left + total_pad.right;
        let pad_v = total_pad.top + total_pad.bottom;

        let surface_limits = layout::Limits::new(Size::new(lo_w, lo_h), Size::new(hi_w, hi_h));
        let content_max = Size::new(
            if cfg.allow_overflow_x {
                f32::INFINITY
            } else if hi_w.is_finite() {
                (hi_w - pad_h).max(0.0)
            } else {
                f32::INFINITY
            },
            if cfg.allow_overflow_y {
                f32::INFINITY
            } else if hi_h.is_finite() {
                (hi_h - pad_v).max(0.0)
            } else {
                f32::INFINITY
            },
        );
        let content_limits = layout::Limits::new(Size::ZERO, content_max);
        let content_node = content
            .as_widget_mut()
            .layout(child_tree, renderer, &content_limits);
        let content_size = content_node.size();

        let intrinsic = Size::new(content_size.width + pad_h, content_size.height + pad_v);
        let mut surface_size = surface_limits.resolve(cfg.width, cfg.height, intrinsic);
        if let Some(ar) = cfg.aspect_ratio {
            if ar > 0.0 && ar.is_finite() {
                if cfg.style_width.is_some() && cfg.style_height.is_none() {
                    surface_size.height = (surface_size.width / ar).clamp(lo_h, hi_h);
                } else if cfg.style_height.is_some() && cfg.style_width.is_none() {
                    surface_size.width = (surface_size.height * ar).clamp(lo_w, hi_w);
                }
            }
        }

        let inner_w = (surface_size.width - pad_h).max(0.0);
        let inner_h = (surface_size.height - pad_v).max(0.0);
        let cx = total_pad.left
            + match cfg.align_x {
                Some(alignment::Horizontal::Center) => ((inner_w - content_size.width) * 0.5).max(0.0),
                Some(alignment::Horizontal::Right) => (inner_w - content_size.width).max(0.0),
                _ => 0.0,
            };
        let cy = total_pad.top
            + match cfg.align_y {
                Some(alignment::Vertical::Center) => ((inner_h - content_size.height) * 0.5).max(0.0),
                Some(alignment::Vertical::Bottom) => (inner_h - content_size.height).max(0.0),
                _ => 0.0,
            };
        let positioned_content = content_node.move_to(Point::new(cx, cy));

        let auto_l = (cfg.margin_auto_mask & 0b1000) != 0;
        let auto_r = (cfg.margin_auto_mask & 0b0010) != 0;
        let auto_t = (cfg.margin_auto_mask & 0b0001) != 0;
        let auto_b = (cfg.margin_auto_mask & 0b0100) != 0;

        let outer_w = if (auto_l || auto_r) && max_avail.width.is_finite() {
            max_avail.width.max(surface_size.width + margin_h)
        } else {
            surface_size.width + margin_h
        };
        let outer_h = if (auto_t || auto_b) && max_avail.height.is_finite() {
            max_avail.height.max(surface_size.height + margin_v)
        } else {
            surface_size.height + margin_v
        };
        let outer_size = limits.resolve(Length::Fixed(outer_w), Length::Fixed(outer_h), Size::new(outer_w, outer_h));

        let sx = match (auto_l, auto_r) {
            (true, true) => ((outer_size.width - surface_size.width) * 0.5).max(0.0),
            (true, false) => (outer_size.width - surface_size.width - mr).max(0.0),
            _ => ml,
        };
        let sy = match (auto_t, auto_b) {
            (true, true) => ((outer_size.height - surface_size.height) * 0.5).max(0.0),
            (true, false) => (outer_size.height - surface_size.height - mb).max(0.0),
            _ => mt,
        };

        let surface_node = layout::Node::with_children(surface_size, vec![positioned_content])
            .move_to(Point::new(sx, sy));
        (surface_node, outer_size)
    }

    fn axis_clip_bounds(cfg: &IssBoxConfig, surface_bounds: Rectangle, viewport: &Rectangle) -> Option<Rectangle> {
        let clip_rect = Rectangle {
            x: if cfg.clip_x { surface_bounds.x } else { viewport.x },
            y: if cfg.clip_y { surface_bounds.y } else { viewport.y },
            width: if cfg.clip_x { surface_bounds.width } else { viewport.width },
            height: if cfg.clip_y { surface_bounds.height } else { viewport.height },
        };
        clip_rect.intersection(viewport)
    }

    fn scale_alpha(mut c: Color, opacity: f32) -> Color {
        if opacity < 0.999 {
            c.a = (c.a * opacity).clamp(0.0, 1.0);
        }
        c
    }

    fn draw_surface_quads(cfg: &IssBoxConfig, bounds: Rectangle, renderer: &mut Renderer)
    where
        Renderer: iced::advanced::Renderer,
    {
        let op = cfg.opacity.clamp(0.0, 1.0);
        if op <= 0.001 {
            return;
        }
        let radius = corners_to_radius(cfg.border_radius);
        let [bt, br, bb, bl] = cfg.border_widths;
        let uniform_w = (bt - br).abs() < 1e-3 && (bt - bb).abs() < 1e-3 && (bt - bl).abs() < 1e-3;
        let uniform_c = cfg.border_colors[0] == cfg.border_colors[1]
            && cfg.border_colors[0] == cfg.border_colors[2]
            && cfg.border_colors[0] == cfg.border_colors[3];
        let has_border = bt > 0.0 || br > 0.0 || bb > 0.0 || bl > 0.0;
        let has_shadow = cfg.shadow.color.a > 0.001;

        let mut shadow = cfg.shadow;
        shadow.color = Self::scale_alpha(shadow.color, op);

        if let Some(bg) = cfg.background {
            let bg_c = Self::scale_alpha(bg, op);
            let border = if has_border && uniform_w && uniform_c {
                Border {
                    color: Self::scale_alpha(cfg.border_colors[0], op),
                    width: bt,
                    radius,
                }
            } else {
                Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius,
                }
            };
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border,
                    shadow,
                    snap: true,
                },
                Background::Color(bg_c),
            );
        } else if has_border && uniform_w && uniform_c {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border {
                        color: Self::scale_alpha(cfg.border_colors[0], op),
                        width: bt,
                        radius,
                    },
                    shadow,
                    snap: true,
                },
                Background::Color(Color::TRANSPARENT),
            );
        } else if has_shadow {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius,
                    },
                    shadow,
                    snap: true,
                },
                Background::Color(Color::TRANSPARENT),
            );
        }

        // Per-side borders when widths or colors differ across sides
        if has_border && !(uniform_w && uniform_c) {
            if bt > 0.0 {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle { x: bounds.x, y: bounds.y, width: bounds.width, height: bt },
                        border: Border::default(),
                        shadow: Shadow::default(),
                        snap: true,
                    },
                    Background::Color(Self::scale_alpha(cfg.border_colors[0], op)),
                );
            }
            if br > 0.0 {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle { x: bounds.x + bounds.width - br, y: bounds.y, width: br, height: bounds.height },
                        border: Border::default(),
                        shadow: Shadow::default(),
                        snap: true,
                    },
                    Background::Color(Self::scale_alpha(cfg.border_colors[1], op)),
                );
            }
            if bb > 0.0 {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle { x: bounds.x, y: bounds.y + bounds.height - bb, width: bounds.width, height: bb },
                        border: Border::default(),
                        shadow: Shadow::default(),
                        snap: true,
                    },
                    Background::Color(Self::scale_alpha(cfg.border_colors[2], op)),
                );
            }
            if bl > 0.0 {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle { x: bounds.x, y: bounds.y, width: bl, height: bounds.height },
                        border: Border::default(),
                        shadow: Shadow::default(),
                        snap: true,
                    },
                    Background::Color(Self::scale_alpha(cfg.border_colors[3], op)),
                );
            }
        }

        // Outer ring (`ring-*`)
        if cfg.ring_width > 0.0 && cfg.ring_color.a > 0.001 {
            let rw = cfg.ring_width;
            let r_bounds = if cfg.ring_inset {
                bounds
            } else {
                Rectangle {
                    x: bounds.x - rw,
                    y: bounds.y - rw,
                    width: bounds.width + rw * 2.0,
                    height: bounds.height + rw * 2.0,
                }
            };
            let r_radii = if cfg.ring_inset {
                cfg.border_radius
            } else {
                cfg.border_radius.map(|r| if r > 0.0 { r + rw } else { 0.0 })
            };
            renderer.fill_quad(
                renderer::Quad {
                    bounds: r_bounds,
                    border: Border {
                        color: Self::scale_alpha(cfg.ring_color, op),
                        width: rw,
                        radius: corners_to_radius(r_radii),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(Color::TRANSPARENT),
            );
        }

        // Outline (`outline-*` / `outline-offset-*`)
        if let Some((ow, _ostyle, ocolor, ooffset)) = cfg.outline {
            if ow > 0.0 && ocolor.a > 0.001 {
                let expand = ow + ooffset;
                let o_bounds = Rectangle {
                    x: bounds.x - expand,
                    y: bounds.y - expand,
                    width: (bounds.width + expand * 2.0).max(0.0),
                    height: (bounds.height + expand * 2.0).max(0.0),
                };
                let o_radii = cfg.border_radius.map(|r| if r > 0.0 { (r + expand).max(0.0) } else { 0.0 });
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: o_bounds,
                        border: Border {
                            color: Self::scale_alpha(ocolor, op),
                            width: ow,
                            radius: corners_to_radius(o_radii),
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    },
                    Background::Color(Color::TRANSPARENT),
                );
            }
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssSurface<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn tag(&self) -> tree::Tag {
        if self.is_dynamic() {
            tree::Tag::of::<IssDynamicBoxTag>()
        } else {
            tree::Tag::of::<IssBoxTreeState>()
        }
    }

    fn state(&self) -> tree::State {
        tree::State::new(self.make_initial_tree_state())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        let st = tree.state.downcast_mut::<IssBoxTreeState>();
        match &self.mode {
            SurfaceMode::Static(cfg) => {
                st.meta = cfg.meta;
                st.selector = None;
            }
            SurfaceMode::Dynamic(dyn_state) => {
                st.meta = dyn_state.initial_meta();
                let attrs = if dyn_state.forced_state.attrs().is_empty() {
                    None
                } else {
                    Some(dyn_state.forced_state.attrs().into())
                };
                if let Some(sel) = st.selector.as_deref_mut() {
                    sel.markers = *dyn_state.base_style.selector_markers();
                    sel.forced_states = dyn_state.forced_state.flags();
                    sel.forced_attrs = attrs;
                    sel.is_empty = dyn_state.is_empty;
                    sel.may_be_hidden = style_may_be_hidden(&dyn_state.base_style);
                } else {
                    st.selector = Some(Box::new(IssSelectorTreeState::new(
                        *dyn_state.base_style.selector_markers(),
                        dyn_state.forced_state.flags(),
                        attrs,
                        dyn_state.is_empty,
                        style_may_be_hidden(&dyn_state.base_style),
                    )));
                }
            }
        }
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        match &self.mode {
            SurfaceMode::Static(cfg) => {
                if cfg.visibility == Visibility::Collapse {
                    return Size::new(Length::Fixed(0.0), Length::Fixed(0.0));
                }
                if matches!(cfg.pos_mode, PosMode::Absolute | PosMode::Fixed) {
                    return Size::new(Length::Fill, Length::Fill);
                }
                Self::box_size_hint(cfg)
            }
            SurfaceMode::Dynamic(dyn_state) => {
                let hint = Some(self.content.as_widget().size_hint());
                selector_widget_size(&dyn_state.base_style, hint)
            }
        }
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let (
            owned_cfg,
            is_query_container,
            container_name,
            layout_override,
            self_states,
            desc_states,
            desc_attrs,
        ) = {
            let resolved = self.resolve(tree, None, true);
            let meta = resolved.cfg.as_ref().meta;
            let st = tree.state.downcast_mut::<IssBoxTreeState>();
            st.meta = meta;
            if let Some(sel) = st.selector.as_deref_mut() {
                sel.last_hidden = resolved.is_hidden;
            }
            if resolved.is_hidden || resolved.cfg.as_ref().visibility == Visibility::Collapse {
                return layout::Node::new(Size::ZERO);
            }
            let owned = match resolved.cfg {
                ResolvedSurfaceCfg::Borrowed(_) => None,
                ResolvedSurfaceCfg::Owned(c) => Some(c),
            };
            (
                owned,
                resolved.is_query_container,
                resolved.container_name,
                resolved.layout_override,
                resolved.self_states,
                resolved.desc_states,
                resolved.desc_attrs,
            )
        };

        let (_anc_guard, _cq_guard, _layout_ov_guard) = match &self.mode {
            SurfaceMode::Static(_) => (
                None,
                ContainerQueryGuard::none(),
                PendingLayoutOverrideGuard::none(),
            ),
            SurfaceMode::Dynamic(dyn_state) => {
                let cfg_ref = owned_cfg.as_deref().expect("dynamic surface owns cfg");
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    *sref.selector_markers(),
                    self_states,
                    desc_states,
                    dyn_state.forced_state.attrs().to_vec(),
                    desc_attrs,
                    sref.descendant_entries(),
                    sref.direct_child_entries(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let cq = if is_query_container {
                    let cq_w = compute_container_content_width(cfg_ref, limits);
                    ContainerQueryGuard::enter(
                        cq_w,
                        container_name.as_ref().map(InlineStr::as_str),
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                let lov = match layout_override {
                    Some(ov) => PendingLayoutOverrideGuard::enter(ov),
                    None => PendingLayoutOverrideGuard::none(),
                };
                (Some(anc), cq, lov)
            }
        };

        let Self { content, mode } = self;
        let cfg_ref: &IssBoxConfig = match (&*mode, &owned_cfg) {
            (SurfaceMode::Static(c), None) => c,
            (_, Some(c)) => c,
            _ => unreachable!(),
        };

        let (snode, outer_size) = match cfg_ref.pos_mode {
            PosMode::None | PosMode::Sticky => {
                Self::layout_surface_with_margin(content, cfg_ref, &mut tree.children[0], renderer, limits)
            }
            PosMode::Relative => {
                let ref_size = limits.max();
                let (snode, outer_size) = Self::layout_surface_with_margin(
                    content,
                    cfg_ref,
                    &mut tree.children[0],
                    renderer,
                    limits,
                );
                let dx = match (
                    cfg_ref.pos_left.and_then(|o| o.resolve(ref_size.width)),
                    cfg_ref.pos_right.and_then(|o| o.resolve(ref_size.width)),
                ) {
                    (Some(l), _) => l,
                    (None, Some(r)) => -r,
                    (None, None) => 0.0,
                };
                let dy = match (
                    cfg_ref.pos_top.and_then(|o| o.resolve(ref_size.height)),
                    cfg_ref.pos_bottom.and_then(|o| o.resolve(ref_size.height)),
                ) {
                    (Some(t), _) => t,
                    (None, Some(b)) => -b,
                    (None, None) => 0.0,
                };
                let pos = snode.bounds().position();
                (snode.move_to(Point::new(pos.x + dx, pos.y + dy)), outer_size)
            }
            PosMode::Absolute | PosMode::Fixed => {
                let stack_size = limits.max();
                let child_hint = Self::box_size_hint(cfg_ref);
                let left_px = cfg_ref.pos_left.and_then(|o| o.resolve(stack_size.width));
                let right_px = cfg_ref.pos_right.and_then(|o| o.resolve(stack_size.width));
                let top_px = cfg_ref.pos_top.and_then(|o| o.resolve(stack_size.height));
                let bottom_px = cfg_ref.pos_bottom.and_then(|o| o.resolve(stack_size.height));

                let (min_w, max_w) = match (left_px, right_px) {
                    (Some(l), Some(r)) => {
                        let avail = (stack_size.width - l - r).max(0.0);
                        if matches!(child_hint.width, Length::Fixed(_)) {
                            (0.0, avail)
                        } else {
                            (avail, avail)
                        }
                    }
                    _ => (0.0, stack_size.width.max(0.0)),
                };
                let (min_h, max_h) = match (top_px, bottom_px) {
                    (Some(t), Some(b)) => {
                        let avail = (stack_size.height - t - b).max(0.0);
                        if matches!(child_hint.height, Length::Fixed(_)) {
                            (0.0, avail)
                        } else {
                            (avail, avail)
                        }
                    }
                    _ => (0.0, stack_size.height.max(0.0)),
                };
                let child_limits =
                    layout::Limits::new(Size::new(min_w, min_h), Size::new(max_w, max_h));
                let (snode, box_size) = Self::layout_surface_with_margin(
                    content,
                    cfg_ref,
                    &mut tree.children[0],
                    renderer,
                    &child_limits,
                );
                let x = match (left_px, right_px) {
                    (Some(l), _) => l,
                    (None, Some(r)) => stack_size.width - r - box_size.width,
                    (None, None) => 0.0,
                };
                let y = match (top_px, bottom_px) {
                    (Some(t), _) => t,
                    (None, Some(b)) => stack_size.height - b - box_size.height,
                    (None, None) => 0.0,
                };
                let pos = snode.bounds().position();
                (snode.move_to(Point::new(pos.x + x, pos.y + y)), stack_size)
            }
        };

        layout::Node::with_children(outer_size, vec![snode])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let Some(surface_layout) = layout.children().next() else {
            return;
        };
        let Some(content_layout) = surface_layout.children().next() else {
            return;
        };
        let surface_bounds = surface_layout.bounds();

        let (visible, _anc_guard, _cq_guard) = match &self.mode {
            SurfaceMode::Static(cfg) => (
                cfg.visibility == Visibility::Visible,
                None,
                ContainerQueryGuard::none(),
            ),
            SurfaceMode::Dynamic(dyn_state) => {
                let resolved = self.resolve(tree, None, false);
                let cfg = resolved.cfg.as_ref();
                if resolved.is_hidden || cfg.visibility != Visibility::Visible {
                    return;
                }
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    *sref.selector_markers(),
                    resolved.self_states,
                    resolved.desc_states,
                    dyn_state.forced_state.attrs().to_vec(),
                    resolved.desc_attrs,
                    sref.descendant_entries(),
                    sref.direct_child_entries(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let cq = if resolved.is_query_container {
                    let insets = cfg.border_pad.left
                        + cfg.border_pad.right
                        + cfg.user_pad.left
                        + cfg.user_pad.right;
                    ContainerQueryGuard::enter(
                        (surface_bounds.width - insets).max(0.0),
                        resolved.container_name.as_ref().map(InlineStr::as_str),
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                (true, Some(anc), cq)
            }
        };
        if !visible {
            return;
        }
        let is_dynamic = self.is_dynamic();
        let is_layout_delegate = matches!(
            &self.mode,
            SurfaceMode::Dynamic(d) if d.content_is_layout_delegate
        );
        operate_box_content(
            tree,
            &mut self.content,
            surface_bounds,
            content_layout,
            renderer,
            operation,
            is_dynamic,
            is_layout_delegate,
        );
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let Some(surface_layout) = layout.children().next() else {
            return;
        };
        let Some(content_layout) = surface_layout.children().next() else {
            return;
        };
        let surface_bounds = surface_layout.bounds();
        let is_cursor_left = matches!(event, Event::Mouse(mouse::Event::CursorLeft));

        let (prev_hover, prev_pressed) = {
            let st = tree.state.downcast_ref::<IssBoxTreeState>();
            (st.live_hover, st.live_pressed)
        };

        let static_pe_none = matches!(
            &self.mode,
            SurfaceMode::Static(cfg) if cfg.pointer_events == Some(PointerEvents::None)
        );
        let pre_suppressed = static_pe_none || is_pointer_events_suppressed();
        let pre_hit = surface_bounds
            .intersection(viewport)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
        let pre_is_over = !is_cursor_left && !pre_suppressed && cursor.is_over(pre_hit);
        {
            let st = tree.state.downcast_mut::<IssBoxTreeState>();
            st.live_hover = pre_is_over;
            match event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if pre_is_over => {
                    st.live_pressed = true;
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    st.live_pressed = false;
                }
                _ => {}
            }
        }

        let (owned_cfg, is_hidden, is_query_container, container_name, self_states, desc_states, desc_attrs) = {
            let resolved = self.resolve(tree, None, false);
            let owned = match resolved.cfg {
                ResolvedSurfaceCfg::Borrowed(_) => None,
                ResolvedSurfaceCfg::Owned(c) => Some(c),
            };
            (
                owned,
                resolved.is_hidden,
                resolved.is_query_container,
                resolved.container_name,
                resolved.self_states,
                resolved.desc_states,
                resolved.desc_attrs,
            )
        };

        let cfg_ref: &IssBoxConfig = match (&self.mode, &owned_cfg) {
            (SurfaceMode::Static(c), None) => c,
            (_, Some(c)) => c,
            _ => unreachable!(),
        };

        let tx_shift = cfg_ref.pure_2d_translation(surface_bounds);
        let tx_cursor = tx_shift.map_or(cursor, |s| inverse_translate_cursor(cursor, s));
        let tx_viewport = tx_shift.map_or(*viewport, |s| shift_viewport(viewport, s));
        let hit_bounds = surface_bounds
            .intersection(&tx_viewport)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));

        let (_pe_guard, suppressed, eff_cursor) =
            if cfg_ref.pointer_events != Some(PointerEvents::None) && !is_pointer_events_suppressed()
            {
                (None, false, tx_cursor)
            } else if cfg_ref.pointer_events.is_some() {
                let (g, s, c) = PointerEventsGuard::enter(cfg_ref.pointer_events, tx_cursor);
                (Some(g), s, c)
            } else {
                (None, true, mouse::Cursor::Unavailable)
            };

        let final_is_over = !is_cursor_left
            && !is_hidden
            && cfg_ref.visibility == Visibility::Visible
            && !suppressed
            && eff_cursor.is_over(hit_bounds);
        {
            let st = tree.state.downcast_mut::<IssBoxTreeState>();
            st.live_hover = final_is_over;
            if (is_hidden || cfg_ref.visibility != Visibility::Visible || suppressed)
                && matches!(event, Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)))
            {
                st.live_pressed = prev_pressed;
            }
            if st.live_hover != prev_hover || st.live_pressed != prev_pressed {
                shell.request_redraw();
            }
        }

        if is_hidden || cfg_ref.visibility != Visibility::Visible {
            return;
        }
        if suppressed
            && matches!(event, Event::Mouse(_) | Event::Touch(_))
            && !subtree_has_pointer_events_auto(&tree.children[0])
        {
            return;
        }

        let (_anc_guard, _cq_guard) = match &self.mode {
            SurfaceMode::Static(_) => (None, ContainerQueryGuard::none()),
            SurfaceMode::Dynamic(dyn_state) => {
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    *sref.selector_markers(),
                    self_states,
                    desc_states,
                    dyn_state.forced_state.attrs().to_vec(),
                    desc_attrs,
                    sref.descendant_entries(),
                    sref.direct_child_entries(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let cq = if is_query_container {
                    let insets = cfg_ref.border_pad.left
                        + cfg_ref.border_pad.right
                        + cfg_ref.user_pad.left
                        + cfg_ref.user_pad.right;
                    ContainerQueryGuard::enter(
                        (surface_bounds.width - insets).max(0.0),
                        container_name.as_ref().map(InlineStr::as_str),
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                (Some(anc), cq)
            }
        };

        let child_viewport = if cfg_ref.clip_x || cfg_ref.clip_y {
            Self::axis_clip_bounds(cfg_ref, surface_bounds, &tx_viewport)
                .unwrap_or_else(|| Rectangle::with_size(Size::ZERO))
        } else {
            tx_viewport
        };

        let focus_guard = FocusReportGuard::enter();
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            content_layout,
            eff_cursor,
            renderer,
            clipboard,
            shell,
            &child_viewport,
        );
        let focus_report = focus_guard.finish();
        if self.is_dynamic() {
            let is_layout_delegate = matches!(
                &self.mode,
                SurfaceMode::Dynamic(d) if d.content_is_layout_delegate
            );
            if sync_box_focus_state(
                tree,
                &mut self.content,
                content_layout,
                renderer,
                focus_report,
                is_focus_relevant_event(event),
                is_layout_delegate,
            ) {
                shell.request_redraw();
            }
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let Some(surface_layout) = layout.children().next() else {
            return;
        };
        let Some(content_layout) = surface_layout.children().next() else {
            return;
        };
        let surface_bounds = surface_layout.bounds();
        let pre_hit = surface_bounds
            .intersection(viewport)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
        let cursor_over = !is_pointer_events_suppressed() && cursor.is_over(pre_hit);

        let resolved = self.resolve(tree, Some(cursor_over), false);
        let cfg = resolved.cfg.as_ref();
        if resolved.is_hidden || cfg.visibility != Visibility::Visible {
            return;
        }

        let (_anc_guard, _cq_guard) = match &self.mode {
            SurfaceMode::Static(_) => (None, ContainerQueryGuard::none()),
            SurfaceMode::Dynamic(dyn_state) => {
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    *sref.selector_markers(),
                    resolved.self_states,
                    resolved.desc_states,
                    dyn_state.forced_state.attrs().to_vec(),
                    resolved.desc_attrs,
                    sref.descendant_entries(),
                    sref.direct_child_entries(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let cq = if resolved.is_query_container {
                    let insets = cfg.border_pad.left
                        + cfg.border_pad.right
                        + cfg.user_pad.left
                        + cfg.user_pad.right;
                    ContainerQueryGuard::enter(
                        (surface_bounds.width - insets).max(0.0),
                        resolved.container_name.as_ref().map(InlineStr::as_str),
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                (Some(anc), cq)
            }
        };

        let tx_shift = cfg.pure_2d_translation(surface_bounds);
        let eff_cursor = tx_shift.map_or(cursor, |s| inverse_translate_cursor(cursor, s));
        let eff_vp = tx_shift.map_or(*viewport, |s| shift_viewport(viewport, s));
        let child_style = renderer::Style {
            text_color: Self::scale_alpha(cfg.text_color.unwrap_or(style.text_color), cfg.opacity),
        };

        let draw_inner = |renderer: &mut Renderer| {
            Self::draw_surface_quads(cfg, surface_bounds, renderer);
            if cfg.clip_x || cfg.clip_y {
                if let Some(clip) = Self::axis_clip_bounds(cfg, surface_bounds, &eff_vp) {
                    renderer.with_layer(clip, |renderer| {
                        self.content.as_widget().draw(
                            &tree.children[0],
                            renderer,
                            theme,
                            &child_style,
                            content_layout,
                            eff_cursor,
                            &clip,
                        );
                    });
                }
            } else {
                self.content.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    &child_style,
                    content_layout,
                    eff_cursor,
                    &eff_vp,
                );
            }
        };

        if let Some(shift) = tx_shift {
            renderer.with_translation(shift, draw_inner);
        } else {
            draw_inner(renderer);
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let Some(surface_layout) = layout.children().next() else {
            return mouse::Interaction::None;
        };
        let Some(content_layout) = surface_layout.children().next() else {
            return mouse::Interaction::None;
        };
        let surface_bounds = surface_layout.bounds();
        let pre_hit = surface_bounds
            .intersection(viewport)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
        let cursor_over = !is_pointer_events_suppressed() && cursor.is_over(pre_hit);

        let resolved = self.resolve(tree, Some(cursor_over), false);
        let cfg = resolved.cfg.as_ref();
        if resolved.is_hidden || cfg.visibility != Visibility::Visible {
            return mouse::Interaction::None;
        }

        let tx_shift = cfg.pure_2d_translation(surface_bounds);
        let tx_cursor = tx_shift.map_or(cursor, |s| inverse_translate_cursor(cursor, s));
        let tx_vp = tx_shift.map_or(*viewport, |s| shift_viewport(viewport, s));

        let (_pe_guard, suppressed, eff_cursor) =
            if cfg.pointer_events != Some(PointerEvents::None) && !is_pointer_events_suppressed() {
                (None, false, tx_cursor)
            } else if cfg.pointer_events.is_some() {
                let (g, s, c) = PointerEventsGuard::enter(cfg.pointer_events, tx_cursor);
                (Some(g), s, c)
            } else {
                (None, true, mouse::Cursor::Unavailable)
            };
        if suppressed && !subtree_has_pointer_events_auto(&tree.children[0]) {
            return mouse::Interaction::None;
        }

        let child_vp = if cfg.clip_x || cfg.clip_y {
            Self::axis_clip_bounds(cfg, surface_bounds, &tx_vp)
                .unwrap_or_else(|| Rectangle::with_size(Size::ZERO))
        } else {
            tx_vp
        };
        let child_interaction = self.content.as_widget().mouse_interaction(
            &tree.children[0],
            content_layout,
            eff_cursor,
            &child_vp,
            renderer,
        );
        if child_interaction != mouse::Interaction::None {
            return child_interaction;
        }
        if !suppressed {
            let hit_bounds = surface_bounds
                .intersection(&tx_vp)
                .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
            if eff_cursor.is_over(hit_bounds) {
                if let Some(hc) = cfg.hover_cursor() {
                    return cursor_with_custom_to_iced_interaction(hc, None);
                }
                if let Some(cur) = cfg.cursor {
                    return cursor_with_custom_to_iced_interaction(cur, cfg.cursor_custom());
                }
            }
        }
        mouse::Interaction::None
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let surface_layout = layout.children().next()?;
        let content_layout = surface_layout.children().next()?;
        let surface_bounds = surface_layout.bounds();

        let (visible, tx_shift, overlay_scope) = match &self.mode {
            SurfaceMode::Static(cfg) => (
                cfg.visibility == Visibility::Visible,
                cfg.pure_2d_translation(surface_bounds),
                None,
            ),
            SurfaceMode::Dynamic(dyn_state) => {
                let resolved = self.resolve(tree, None, false);
                let cfg = resolved.cfg.as_ref();
                if resolved.is_hidden || cfg.visibility != Visibility::Visible {
                    return None;
                }
                let tx = cfg.pure_2d_translation(surface_bounds);
                let sref = dyn_state.base_style.as_style_ref();
                let markers = *sref.selector_markers();
                let desc_ops = sref.descendant_entries();
                let direct_ops = sref.direct_child_entries();
                let self_attrs = dyn_state.forced_state.attrs().to_vec();
                let theme_scope_raw = dyn_state.forced_state.theme_scope_raw();
                let cq = if resolved.is_query_container {
                    let insets = cfg.border_pad.left
                        + cfg.border_pad.right
                        + cfg.user_pad.left
                        + cfg.user_pad.right;
                    Some(((surface_bounds.width - insets).max(0.0), resolved.container_name))
                } else {
                    None
                };
                let needs_scope = !markers.is_empty()
                    || !resolved.self_states.is_empty()
                    || !resolved.desc_states.is_empty()
                    || !self_attrs.is_empty()
                    || !resolved.desc_attrs.is_empty()
                    || !desc_ops.is_empty()
                    || !direct_ops.is_empty()
                    || theme_scope_raw != 0
                    || cq.is_some();
                let scope = needs_scope.then(|| {
                    OverlayScope::Ancestor(Box::new(AncestorOverlayScope {
                        markers,
                        self_states: resolved.self_states,
                        desc_states: resolved.desc_states,
                        self_attrs,
                        desc_attrs: resolved.desc_attrs,
                        descendant_ops: desc_ops,
                        direct_ops,
                        content_is_layout_delegate: dyn_state.content_is_layout_delegate,
                        theme_scope_raw,
                        container_query: cq,
                    }))
                });
                (true, tx, scope)
            }
        };
        if !visible {
            return None;
        }
        let next_translation = translation + tx_shift.unwrap_or(Vector::ZERO);
        match overlay_scope {
            Some(scope) => {
                let _g = match &scope {
                    OverlayScope::Ancestor(anc) => {
                        let ag = AncestorScopeGuard::enter(
                            anc.markers,
                            anc.self_states,
                            anc.desc_states,
                            anc.self_attrs.clone(),
                            anc.desc_attrs.clone(),
                            anc.descendant_ops.clone(),
                            anc.direct_ops.clone(),
                            anc.content_is_layout_delegate,
                            anc.theme_scope_raw,
                        );
                        let cq = match &anc.container_query {
                            Some((w, name)) => ContainerQueryGuard::enter(
                                *w,
                                name.as_ref().map(InlineStr::as_str),
                            ),
                            None => ContainerQueryGuard::none(),
                        };
                        (ag, cq)
                    }
                    _ => unreachable!(),
                };
                self.content
                    .as_widget_mut()
                    .overlay(
                        &mut tree.children[0],
                        content_layout,
                        renderer,
                        viewport,
                        next_translation,
                    )
                    .map(|inner| ScopedOverlay::wrap(inner, scope))
            }
            None => self.content.as_widget_mut().overlay(
                &mut tree.children[0],
                content_layout,
                renderer,
                viewport,
                next_translation,
            ),
        }
    }
}

impl<'a, Message, Theme, Renderer> From<IssSurface<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(s: IssSurface<'a, Message, Theme, Renderer>) -> Self {
        Element::new(s)
    }
}

#[inline]
fn surface_needs_dynamic(style: &StyleRef<'_>, state: &IssNodeState) -> bool {
    !state.is_empty()
        || !style.variants().is_empty()
        || style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || (style.features().contains(FeatureFlags::HAS_LOGICAL_PROPS) && !style.rtl_flipped())
}

fn wrap_in_surface<'a, Message, Theme, Renderer>(
    content: Element<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    align_x: Option<alignment::Horizontal>,
    align_y: Option<alignment::Vertical>,
    state: IssNodeState,
    content_is_layout_delegate: bool,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    if surface_needs_dynamic(style, &state) {
        let is_empty = state.flags().contains(NodeStateFlags::EMPTY);
        return IssSurface::new_dynamic(
            content,
            style.clone().into_owned(),
            align_x,
            align_y,
            state,
            content_is_layout_delegate,
            is_empty,
        )
        .into();
    }
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let cfg = build_iss_box_config_and_inner(
        style,
        align_x,
        align_y,
        false,
        None,
        content_is_layout_delegate,
    );
    IssSurface::new_static(content, cfg).into()
}

/// Renderer-agnostic Tailwind-styled container requiring ONLY `Renderer: iced::advanced::Renderer`
/// and arbitrary `Theme`.
#[inline]
pub fn surface_tw<'a, 's, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    surface_tw_state(content, classes, IssNodeState::NONE)
}

/// Like [`surface_tw`], with an explicit [`IssNodeState`] (`hovered`, `focused`, `data-*`, `aria-*`).
pub fn surface_tw_state<'a, 's, Message, Theme, Renderer>(
    content: impl Into<Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
    state: IssNodeState,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    let style = classes.into_iss();
    let (align_x, align_y) = resolve_box_alignment(&style, false);
    wrap_in_surface(content.into(), &style, align_x, align_y, state, false)
}

#[inline]
fn is_out_of_flow(pos: Option<Position>) -> bool {
    matches!(pos, Some(Position::Absolute | Position::Fixed))
}

fn flex_surface_impl<'a, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    style: &StyleRef<'_>,
    state: IssNodeState,
    default_dir: FlexDirection,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    if !surface_needs_dynamic(style, &state) && (style.is_hidden() || style.is_sr_only()) {
        return IssHidden::new().into();
    }
    let children_vec: Vec<Element<'a, Message, Theme, Renderer>> = children
        .into_iter()
        .filter(|c| !is_hidden_element(c))
        .collect();
    let (box_w, box_h, _) = resolve_box_lengths_pub(style);
    let pos = style.position();
    let outer_has_width = !matches!(box_w, Length::Shrink)
        || (is_out_of_flow(pos)
            && style.pos_left().is_some_and(IssOffset::is_definite)
            && style.pos_right().is_some_and(IssOffset::is_definite));
    let outer_has_height = !matches!(box_h, Length::Shrink)
        || (is_out_of_flow(pos)
            && style.pos_top().is_some_and(IssOffset::is_definite)
            && style.pos_bottom().is_some_and(IssOffset::is_definite));

    let is_row = matches!(default_dir, FlexDirection::Row | FlexDirection::RowReverse);
    let has_fill_w = children_vec
        .iter()
        .any(|c| c.as_widget().size_hint().width.is_fill());
    let has_fill_h = children_vec
        .iter()
        .any(|c| c.as_widget().size_hint().height.is_fill());

    let inner_width = if outer_has_width || (is_row && has_fill_w) {
        Length::Fill
    } else {
        Length::Shrink
    };
    let inner_height = if outer_has_height || (!is_row && has_fill_h) {
        Length::Fill
    } else {
        Length::Shrink
    };

    let dir = match default_dir {
        FlexDirection::Row | FlexDirection::RowReverse => match style.flex_direction() {
            Some(FlexDirection::RowReverse) => FlexDirection::RowReverse,
            _ => FlexDirection::Row,
        },
        FlexDirection::Col | FlexDirection::ColReverse => match style.flex_direction() {
            Some(FlexDirection::ColReverse) => FlexDirection::ColReverse,
            _ => FlexDirection::Col,
        },
    };

    let gap_x = style.gap_x().unwrap_or(0.0) + style.space_x().unwrap_or(0.0);
    let gap_y = style.gap_y().unwrap_or(0.0) + style.space_y().unwrap_or(0.0);
    let justify = style.justify_content().unwrap_or(JustifyContent::Start);
    let wrap = style.flex_wrap().unwrap_or(FlexWrap::Nowrap);
    let align_content = style.align_content().unwrap_or(AlignContent::Normal);
    let align_items = style.align_items().unwrap_or(AlignItems::Start);

    let flex = IssFlex::new(
        children_vec,
        dir,
        wrap,
        gap_x,
        gap_y,
        justify,
        align_content,
        align_items,
        inner_width,
        inner_height,
    )
    .with_rtl_flipped(style.rtl_flipped());

    wrap_in_surface(flex.into(), style, None, None, state, true)
}

/// Renderer-agnostic horizontal flex container (`flex-row` / `flex-row-reverse`) requiring ONLY
/// `Renderer: iced::advanced::Renderer` and arbitrary `Theme`.
#[inline]
pub fn flex_row_tw<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    flex_row_tw_state(children, classes, IssNodeState::NONE)
}

/// Like [`flex_row_tw`], with an explicit [`IssNodeState`].
pub fn flex_row_tw_state<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
    state: IssNodeState,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    flex_surface_impl(children, &classes.into_iss(), state, FlexDirection::Row)
}

/// Renderer-agnostic vertical flex container (`flex-col` / `flex-col-reverse`) requiring ONLY
/// `Renderer: iced::advanced::Renderer` and arbitrary `Theme`.
#[inline]
pub fn flex_col_tw<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    flex_col_tw_state(children, classes, IssNodeState::NONE)
}

/// Like [`flex_col_tw`], with an explicit [`IssNodeState`].
pub fn flex_col_tw_state<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
    state: IssNodeState,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    flex_surface_impl(children, &classes.into_iss(), state, FlexDirection::Col)
}

/// Renderer-agnostic 2D CSS Grid container requiring ONLY `Renderer: iced::advanced::Renderer`
/// and arbitrary `Theme`.
#[inline]
pub fn flex_grid_tw<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    flex_grid_tw_state(children, classes, IssNodeState::NONE)
}

/// Like [`flex_grid_tw`], with an explicit [`IssNodeState`].
pub fn flex_grid_tw_state<'a, 's, Message, Theme, Renderer>(
    children: impl IntoIterator<Item = Element<'a, Message, Theme, Renderer>>,
    classes: impl IntoIss<'s>,
    state: IssNodeState,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    let style = classes.into_iss();
    if !surface_needs_dynamic(&style, &state) && (style.is_hidden() || style.is_sr_only()) {
        return IssHidden::new().into();
    }
    let children_vec: Vec<Element<'a, Message, Theme, Renderer>> = children
        .into_iter()
        .filter(|c| !is_hidden_element(c))
        .collect();
    let (box_w, box_h, _) = resolve_box_lengths_pub(&style);
    let pos = style.position();
    let has_flex_grow = style.flex_grow().is_some_and(|g| g > 0.0);
    let outer_has_width = !matches!(box_w, Length::Shrink)
        || has_flex_grow
        || (is_out_of_flow(pos)
            && style.pos_left().is_some_and(IssOffset::is_definite)
            && style.pos_right().is_some_and(IssOffset::is_definite));
    let outer_has_height = !matches!(box_h, Length::Shrink)
        || has_flex_grow
        || (is_out_of_flow(pos)
            && style.pos_top().is_some_and(IssOffset::is_definite)
            && style.pos_bottom().is_some_and(IssOffset::is_definite));

    let inner_w = if style.display() == Some(Display::InlineGrid) && !outer_has_width {
        Length::Shrink
    } else {
        Length::Fill
    };
    let inner_h = if outer_has_height {
        Length::Fill
    } else {
        Length::Shrink
    };

    let grid = IssGrid::new(
        children_vec,
        style.grid_template_columns(),
        style.grid_template_rows(),
        style.grid_auto_flow().unwrap_or(GridAutoFlow::Row),
        style.grid_auto_columns().unwrap_or(GridTrack::Auto),
        style.grid_auto_rows().unwrap_or(GridTrack::Auto),
        style.gap_x().unwrap_or(0.0),
        style.gap_y().unwrap_or(0.0),
        style.justify_content().unwrap_or(JustifyContent::Normal),
        style.align_content().unwrap_or(AlignContent::Normal),
        style.justify_items().unwrap_or(JustifyItems::Stretch),
        style.align_items().unwrap_or(AlignItems::Start),
        inner_w,
        inner_h,
    );
    wrap_in_surface(grid.into(), &style, None, None, state, true)
}

// Drop-in module aliases (`use iss::surface::{box_tw, row_tw, col_tw, grid_tw};`)
pub use flex_col_tw as col_tw;
pub use flex_col_tw_state as col_tw_state;
pub use flex_grid_tw as grid_tw;
pub use flex_grid_tw_state as grid_tw_state;
pub use flex_row_tw as row_tw;
pub use flex_row_tw_state as row_tw_state;
pub use surface_tw as box_tw;
pub use surface_tw_state as box_tw_state;
