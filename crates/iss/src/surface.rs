//! Renderer-agnostic ISS layout & surface primitives requiring ONLY
//! `Renderer: iced::advanced::Renderer` and arbitrary `Theme` (including `Theme = ()`).
//!
//! Designed for applications and UI libraries that share a single `view()` function between
//! native desktop renderers (`iced::Renderer` / `iced_wgpu::Renderer` / `iced_tiny_skia::Renderer`)
//! and minimal headless test renderers implementing only `iced_core::Renderer`.
//!
//! All primitives store unified `IssBoxTreeState` metadata so `flex-1`,
//! `order-*`, `col-span-*`, `self-*`, `dark_scope`, `dir_rtl`, `theme_provider`, `group-*`,
//! `peer-*`, `focus:*`, `focus-within:*`, `@container`, `data-[...]`, and `aria-*` work
//! seamlessly across both `iss::surface::*` and full `iss::box_tw`/`row_tw`/`col_tw`.

use std::rc::Rc;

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
    GridTrack, IssLength, IssOffset, IssStyle, JustifyContent, JustifyItems, NodeAttr,
    NodeStateFlags, PointerEvents, Position, ResolvedCorners, StyleRef, Visibility,
};

use crate::container_query::{
    compute_container_content_size, ContainerQueryGuard, DynamicLayoutOverride,
    PendingLayoutOverrideGuard,
};
use crate::decorators::{corners_to_radius, current_z_pass, subtree_has_escaping_z, ZPassGuard};
use crate::flex_grid::{IssFlex, IssFlexDivider, IssGrid};
use crate::interactivity::{
    cursor_with_custom_to_iced_interaction, is_pointer_events_suppressed,
    subtree_has_pointer_events_auto, PointerEventsGuard,
};
use crate::iss_box::{
    inverse_translate_cursor, is_focus_relevant_event, operate_box_content, shift_viewport,
    style_has_conditional_single_pass_hazard, sync_box_focus_state, CachedResolvedBox,
    FocusReportGuard, IssBoxConfig, IssBoxTreeState, IssDynamicBoxTag, IssItemMeta, PosMode,
    SubtreeFlags,
};
use crate::layout_m5::{is_hidden_element, IssHidden};
use crate::selector_box::{build_selector_box_cfg, selector_widget_size, style_may_be_hidden};
use crate::selector_ctx::{
    compute_resolve_env_key, resolve_cascaded_style, snapshot_current_selector_env_with_theme,
    style_has_focus_within, style_has_hover_or_active_dependency, subtree_node_attrs,
    subtree_node_states, AncestorScopeGuard, DescendantHoverObserverGuard, IssNodeState,
    IssSelectorTreeState, StaticForwardGuard,
};
use crate::theme_scope::{AncestorOverlayScope, OverlayScope, ScopedOverlay};
use crate::widgets::{
    build_iss_box_config_and_inner, resolve_box_alignment, resolve_box_lengths_pub,
};
use crate::IntoIss;

/// Signals to an enclosing [`crate::IssBox`] or [`IssSurface`] during `Widget::mouse_interaction`
/// that the returned non-`None` [`mouse::Interaction`] is an explicitly authored cursor that must
/// take precedence over an ancestor container's `cursor-*` utility.
#[inline]
pub fn report_cursor_explicit() {
    crate::frame_context::FrameContext::with(|ctx| ctx.child_cursor_explicit.set(true));
}

#[inline]
pub(crate) fn replace_child_cursor_explicit(val: bool) -> bool {
    crate::frame_context::FrameContext::with(|ctx| ctx.child_cursor_explicit.replace(val))
}

#[inline]
fn scale_alpha(mut c: Color, opacity: f32) -> Color {
    if opacity < 0.999 {
        c.a = (c.a * opacity).clamp(0.0, 1.0);
    }
    c
}

#[inline]
fn static_hover_states(hover: bool, pressed: bool) -> NodeStateFlags {
    let mut f = NodeStateFlags::NONE;
    if hover {
        f = f.union(NodeStateFlags::HOVER);
    }
    if pressed {
        f = f.union(NodeStateFlags::ACTIVE);
    }
    f
}

struct SurfaceQuadParams {
    opacity: f32,
    background: Option<Color>,
    bg_is_current: bool,
    bg_deferred: Option<crate::deferred_color::DeferredColor>,
    border_deferred: [Option<crate::deferred_color::DeferredColor>; 4],
    own_scheme: Option<iss_core::ColorScheme>,
    border_radius: iss_core::AuthoredCorners,
    border_widths: [f32; 4],
    border_colors: [Option<Color>; 4],
    shadow: Shadow,
    ring_width: f32,
    ring_inset: bool,
    ring_color: Option<Color>,
    inset_ring_width: f32,
    inset_ring_color: Option<Color>,
    outline: Option<(f32, iss_core::OutlineStyle, Option<Color>, f32)>,
}

fn paint_surface_quads<R: iced::advanced::Renderer>(
    params: &SurfaceQuadParams,
    bounds: Rectangle,
    resolved_text_color: Color,
    renderer: &mut R,
) {
    let op = params.opacity.clamp(0.0, 1.0);
    if op <= 0.001 {
        return;
    }
    let resolved_radius = params.border_radius.resolve(bounds.width, bounds.height);
    let radius = corners_to_radius(resolved_radius);
    let [bt, br, bb, bl] = params.border_widths;
    let bcols: [Color; 4] = std::array::from_fn(|i| {
        params.border_colors[i].unwrap_or_else(|| {
            crate::deferred_color::resolve_or(
                params.border_deferred[i],
                resolved_text_color,
                resolved_text_color,
                params.own_scheme,
            )
        })
    });
    let uniform_w = (bt - br).abs() < 1e-3 && (bt - bb).abs() < 1e-3 && (bt - bl).abs() < 1e-3;
    let uniform_c = bcols[0] == bcols[1] && bcols[0] == bcols[2] && bcols[0] == bcols[3];
    let has_border = bt > 0.0 || br > 0.0 || bb > 0.0 || bl > 0.0;
    let has_shadow = params.shadow.color.a > 0.001;

    let mut shadow = params.shadow;
    shadow.color = scale_alpha(shadow.color, op);
    let eff_bg = params
        .background
        .or_else(|| {
            params.bg_is_current.then(|| {
                crate::deferred_color::resolve_or(
                    params.bg_deferred,
                    resolved_text_color,
                    resolved_text_color,
                    params.own_scheme,
                )
            })
        });

    if let Some(bg) = eff_bg {
        let bg_c = scale_alpha(bg, op);
        let border = if has_border && uniform_w && uniform_c {
            Border {
                color: scale_alpha(bcols[0], op),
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
                    color: scale_alpha(bcols[0], op),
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
                    bounds: Rectangle {
                        x: bounds.x,
                        y: bounds.y,
                        width: bounds.width,
                        height: bt,
                    },
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(scale_alpha(bcols[0], op)),
            );
        }
        if br > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: bounds.x + bounds.width - br,
                        y: bounds.y,
                        width: br,
                        height: bounds.height,
                    },
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(scale_alpha(bcols[1], op)),
            );
        }
        if bb > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: bounds.x,
                        y: bounds.y + bounds.height - bb,
                        width: bounds.width,
                        height: bb,
                    },
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(scale_alpha(bcols[2], op)),
            );
        }
        if bl > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: bounds.x,
                        y: bounds.y,
                        width: bl,
                        height: bounds.height,
                    },
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: true,
                },
                Background::Color(scale_alpha(bcols[3], op)),
            );
        }
    }

    // Outer ring (`ring-*`)
    let eff_ring_col = params.ring_color.unwrap_or(resolved_text_color);
    if params.ring_width > 0.0 && eff_ring_col.a > 0.001 {
        let rw = params.ring_width;
        let r_bounds = if params.ring_inset {
            bounds
        } else {
            Rectangle {
                x: bounds.x - rw,
                y: bounds.y - rw,
                width: bounds.width + rw * 2.0,
                height: bounds.height + rw * 2.0,
            }
        };
        let r_radii = if params.ring_inset {
            resolved_radius
        } else {
            resolved_radius.outset(rw)
        };
        renderer.fill_quad(
            renderer::Quad {
                bounds: r_bounds,
                border: Border {
                    color: scale_alpha(eff_ring_col, op),
                    width: rw,
                    radius: corners_to_radius(r_radii),
                },
                shadow: Shadow::default(),
                snap: true,
            },
            Background::Color(Color::TRANSPARENT),
        );
    }

    // Inset ring (`inset-ring-*` / `inset-ring-<color>`)
    let eff_inset_ring_col = params.inset_ring_color.unwrap_or(resolved_text_color);
    if params.inset_ring_width > 0.0 && eff_inset_ring_col.a > 0.001 {
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: Border {
                    color: scale_alpha(eff_inset_ring_col, op),
                    width: params.inset_ring_width,
                    radius: corners_to_radius(resolved_radius),
                },
                shadow: Shadow::default(),
                snap: true,
            },
            Background::Color(Color::TRANSPARENT),
        );
    }

    // Outline (`outline-*` / `outline-offset-*`, preserving `OutlineStyle` and CSS UI §4.5
    // negative-offset outer radius clamping).
    if let Some((ow, ostyle, opt_ocolor, ooffset)) = params.outline {
        let ocolor = opt_ocolor.unwrap_or(resolved_text_color);
        if ow > 0.0
            && ocolor.a > 0.001
            && !matches!(
                ostyle,
                iss_core::OutlineStyle::None | iss_core::OutlineStyle::Hidden
            )
        {
            let expand = ow + ooffset;
            let o_bounds = Rectangle {
                x: bounds.x - expand,
                y: bounds.y - expand,
                width: (bounds.width + expand * 2.0).max(0.0),
                height: (bounds.height + expand * 2.0).max(0.0),
            };
            if o_bounds.width > 0.0 && o_bounds.height > 0.0 {
                let clamped_box = resolved_radius.clamp_for_size(bounds.width, bounds.height);
                let o_radii = ResolvedCorners::from_px(
                    clamped_box
                        .to_array()
                        .map(|r| if r > 0.0 { (r + expand).max(0.0) } else { 0.0 }),
                )
                .clamp_for_size(o_bounds.width, o_bounds.height);
                let eff_col = scale_alpha(ocolor, op);
                match ostyle {
                    iss_core::OutlineStyle::Solid => {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: o_bounds,
                                border: Border {
                                    color: eff_col,
                                    width: ow,
                                    radius: corners_to_radius(o_radii),
                                },
                                shadow: Shadow::default(),
                                snap: true,
                            },
                            Background::Color(Color::TRANSPARENT),
                        );
                    }
                    iss_core::OutlineStyle::Double => {
                        let stripe = if ow >= 3.0 {
                            ((ow + 1.0) / 3.0).floor().max(1.0)
                        } else {
                            ow
                        };
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: o_bounds,
                                border: Border {
                                    color: eff_col,
                                    width: stripe,
                                    radius: corners_to_radius(o_radii),
                                },
                                shadow: Shadow::default(),
                                snap: true,
                            },
                            Background::Color(Color::TRANSPARENT),
                        );
                        if ow >= 3.0 {
                            let inset = ow - stripe;
                            let in_b = Rectangle {
                                x: o_bounds.x + inset,
                                y: o_bounds.y + inset,
                                width: (o_bounds.width - inset * 2.0).max(0.0),
                                height: (o_bounds.height - inset * 2.0).max(0.0),
                            };
                            if in_b.width > 0.0 && in_b.height > 0.0 {
                                renderer.fill_quad(
                                    renderer::Quad {
                                        bounds: in_b,
                                        border: Border {
                                            color: eff_col,
                                            width: stripe,
                                            radius: corners_to_radius(o_radii.inset(inset)),
                                        },
                                        shadow: Shadow::default(),
                                        snap: true,
                                    },
                                    Background::Color(Color::TRANSPARENT),
                                );
                            }
                        }
                    }
                    iss_core::OutlineStyle::Dashed | iss_core::OutlineStyle::Dotted => {
                        let is_dotted = matches!(ostyle, iss_core::OutlineStyle::Dotted);
                        crate::borders::patterned::draw_h_dash_run(
                            renderer,
                            o_bounds.x,
                            o_bounds.x + o_bounds.width,
                            o_bounds.y,
                            ow,
                            eff_col,
                            is_dotted,
                        );
                        crate::borders::patterned::draw_h_dash_run(
                            renderer,
                            o_bounds.x,
                            o_bounds.x + o_bounds.width,
                            o_bounds.y + o_bounds.height - ow,
                            ow,
                            eff_col,
                            is_dotted,
                        );
                        crate::borders::patterned::draw_v_dash_run(
                            renderer,
                            o_bounds.x,
                            o_bounds.y + ow,
                            o_bounds.y + o_bounds.height - ow,
                            ow,
                            eff_col,
                            is_dotted,
                        );
                        crate::borders::patterned::draw_v_dash_run(
                            renderer,
                            o_bounds.x + o_bounds.width - ow,
                            o_bounds.y + ow,
                            o_bounds.y + o_bounds.height - ow,
                            ow,
                            eff_col,
                            is_dotted,
                        );
                    }
                    iss_core::OutlineStyle::None | iss_core::OutlineStyle::Hidden => {}
                }
            }
        }
    }
}

/// Computes the total inner [`Padding`] (user padding plus active border widths) of a styled
/// surface, matching [`IssSurface`]'s content inset.
#[inline]
pub fn surface_padding(style: &StyleRef<'_>) -> Padding {
    let [t, r, b, l] = style.resolved_padding();
    let [bt, br, bb, bl] = style.effective_border_widths();
    Padding {
        top: t + bt,
        right: r + br,
        bottom: b + bb,
        left: l + bl,
    }
}

/// Renderer-agnostic surface painter for custom [`Widget`] implementations.
///
/// Paints background, uniform or per-side borders, percentage/pixel border radii
/// (`resolve_border_radius(bounds.width, bounds.height)`), drop shadow, outer `ring-*`,
/// `inset-ring-*`, and `outline-*` using the exact same quad pipeline as [`IssSurface`], and
/// returns the resolved child [`renderer::Style`] (with text color and opacity applied).
pub fn paint_surface<R: iced::advanced::Renderer>(
    renderer: &mut R,
    style: &StyleRef<'_>,
    bounds: Rectangle,
    fallback: &renderer::Style,
) -> renderer::Style {
    let opacity = style.opacity().unwrap_or(1.0).clamp(0.0, 1.0);
    let own_scheme = style.color_scheme();
    let resolved_text_color =
        crate::deferred_color::DeferredColor::from_style(style, iss_core::schema::PropId::Color)
            .map(|d| d.resolve(fallback.text_color, own_scheme))
            .or_else(|| style.text_color().map(crate::to_iced_color))
            .unwrap_or(fallback.text_color);
    let child_style = renderer::Style {
        text_color: scale_alpha(resolved_text_color, opacity),
    };
    if style.is_hidden()
        || style.display() == Some(Display::Contents)
        || style.visibility().is_some_and(|v| v != Visibility::Visible)
        || opacity <= 0.001
    {
        return child_style;
    }

    let bg_deferred = crate::deferred_color::DeferredColor::from_style(
        style,
        iss_core::schema::PropId::BackgroundColor,
    );
    let background = if bg_deferred.is_some() {
        None
    } else {
        style.bg().map(crate::to_iced_color)
    };
    let bg_is_current =
        background.is_none() && (style.bg_color_keyword().is_some() || bg_deferred.is_some());
    let border_deferred: [Option<crate::deferred_color::DeferredColor>; 4] = [
        iss_core::schema::PropId::BorderTopColor,
        iss_core::schema::PropId::BorderRightColor,
        iss_core::schema::PropId::BorderBottomColor,
        iss_core::schema::PropId::BorderLeftColor,
    ]
    .map(|p| crate::deferred_color::DeferredColor::from_style(style, p));
    let border_widths = style.effective_border_widths();
    let border_style = style.border_style().unwrap_or(iss_core::BorderStyle::Solid);
    let border_colors = if border_widths.iter().any(|&w| w > 0.0)
        && !matches!(
            border_style,
            iss_core::BorderStyle::None | iss_core::BorderStyle::Hidden
        ) {
        let fallback_bc = if style.border_color_keyword().is_some() {
            None
        } else {
            style.border_color().map(crate::to_iced_color)
        };
        let sides = style.border_side_colors();
        let side_kws = style.border_side_color_keywords();
        let resolve_side = |idx: usize| {
            if border_deferred[idx].is_some() {
                None
            } else if let Some(c) = sides[idx] {
                Some(crate::to_iced_color(c))
            } else if side_kws[idx].is_some() {
                None
            } else {
                fallback_bc
            }
        };
        [
            resolve_side(0),
            resolve_side(1),
            resolve_side(2),
            resolve_side(3),
        ]
    } else {
        [Some(Color::TRANSPARENT); 4]
    };

    let shadow = style
        .shadow()
        .map(|sh| crate::to_iced_shadow(sh, None))
        .unwrap_or_default();

    let ring_width = style.ring_width().filter(|&w| w > 0.0).unwrap_or(0.0);
    let ring_inset = style.ring_inset();
    let ring_color = if ring_width > 0.0 {
        if style.ring_color_keyword().is_some() {
            None
        } else {
            style.ring_color().map(crate::to_iced_color)
        }
    } else {
        Some(Color::TRANSPARENT)
    };

    let inset_ring_width = style.inset_ring_width().filter(|&w| w > 0.0).unwrap_or(0.0);
    let inset_ring_color = if inset_ring_width > 0.0 {
        match style.inset_ring_color() {
            Some(iss_core::ShadowColor::Color(c)) => Some(crate::to_iced_color(c)),
            Some(
                iss_core::ShadowColor::Current
                | iss_core::ShadowColor::Inherit
                | iss_core::ShadowColor::Initial,
            )
            | None => None,
        }
    } else {
        Some(Color::TRANSPARENT)
    };

    let outline = style.resolved_outline().map(|o| {
        let opt_col = match style.outline_color() {
            Some(iss_core::OutlineColor::Color(c)) => Some(crate::to_iced_color(c)),
            Some(iss_core::OutlineColor::Current | iss_core::OutlineColor::Inherit) | None => None,
        };
        (o.width_px, o.style, opt_col, o.offset_px)
    });

    let params = SurfaceQuadParams {
        opacity,
        background,
        bg_is_current,
        bg_deferred,
        border_deferred,
        own_scheme,
        border_radius: style.authored_border_radius(),
        border_widths,
        border_colors,
        shadow,
        ring_width,
        ring_inset,
        ring_color,
        inset_ring_width,
        inset_ring_color,
        outline,
    };
    paint_surface_quads(&params, bounds, resolved_text_color, renderer);
    child_style
}

struct DynamicSurfaceState {
    base_style: Box<IssStyle>,
    align_x_override: Option<alignment::Horizontal>,
    align_y_override: Option<alignment::Vertical>,
    forced_state: IssNodeState,
    content_is_layout_delegate: bool,
    content_is_block_auto_width: bool,
    resolve_alignment_from_effective: bool,
    is_empty: bool,
    needs_desc_states: bool,
    needs_desc_attrs: bool,
    has_has_selector: bool,
    has_hover_effect: bool,
    has_single_pass_hazard: bool,
}

impl DynamicSurfaceState {
    fn initial_meta(&self) -> IssItemMeta {
        IssItemMeta::from_style(
            &self.base_style.as_style_ref(),
            self.content_is_block_auto_width,
        )
    }
}

#[allow(clippy::large_enum_variant)]
enum SurfaceMode {
    Static(IssBoxConfig),
    StaticLogical(Box<(IssBoxConfig, IssBoxConfig)>),
    Dynamic(Box<DynamicSurfaceState>),
}

impl SurfaceMode {
    #[inline]
    fn static_cfg(&self) -> Option<&IssBoxConfig> {
        match self {
            Self::Static(c) => Some(c),
            Self::StaticLogical(pair) => {
                Some(if crate::selector_ctx::is_current_direction_rtl() {
                    &pair.1
                } else {
                    &pair.0
                })
            }
            Self::Dynamic(_) => None,
        }
    }
}

enum ResolvedSurface<'c> {
    Static(&'c IssBoxConfig),
    Cached(Rc<CachedResolvedBox>),
}

impl<'c> ResolvedSurface<'c> {
    #[inline]
    fn cfg(&self) -> &IssBoxConfig {
        match self {
            Self::Static(c) => c,
            Self::Cached(c) => &c.cfg,
        }
    }

    #[inline]
    fn is_hidden(&self) -> bool {
        match self {
            Self::Static(_) => false,
            Self::Cached(c) => c.is_hidden,
        }
    }

    #[inline]
    fn is_query_container(&self) -> bool {
        match self {
            Self::Static(_) => false,
            Self::Cached(c) => c.is_query_container,
        }
    }

    #[inline]
    fn container_name(&self) -> Option<&str> {
        match self {
            Self::Static(_) => None,
            Self::Cached(c) => c.container_name.as_deref(),
        }
    }

    #[inline]
    fn self_states(&self) -> NodeStateFlags {
        match self {
            Self::Static(_) => NodeStateFlags::NONE,
            Self::Cached(c) => c.self_states,
        }
    }

    #[inline]
    fn desc_states(&self) -> NodeStateFlags {
        match self {
            Self::Static(_) => NodeStateFlags::NONE,
            Self::Cached(c) => c.desc_states,
        }
    }

    #[inline]
    fn desc_attrs(&self) -> &[NodeAttr] {
        match self {
            Self::Static(_) => &[],
            Self::Cached(c) => &c.desc_attrs,
        }
    }

    #[inline]
    fn desc_entries(&self) -> crate::selector_ctx::SharedRules {
        match self {
            Self::Static(_) => crate::selector_ctx::SharedRules::empty(),
            Self::Cached(c) => c.desc_entries.clone(),
        }
    }

    #[inline]
    fn direct_entries(&self) -> crate::selector_ctx::SharedRules {
        match self {
            Self::Static(_) => crate::selector_ctx::SharedRules::empty(),
            Self::Cached(c) => c.direct_entries.clone(),
        }
    }

    #[inline]
    fn cached_visual_hash(&self) -> Option<u64> {
        match self {
            Self::Static(_) => None,
            Self::Cached(c) => Some(c.visual_hash),
        }
    }

    #[inline]
    fn into_cached(self) -> Option<Rc<CachedResolvedBox>> {
        match self {
            Self::Static(_) => None,
            Self::Cached(c) => Some(c),
        }
    }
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

impl<'a, Message, Theme, Renderer> IssSurface<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn new_static(content: Element<'a, Message, Theme, Renderer>, mut cfg: IssBoxConfig) -> Self {
        if cfg.content_is_layout_delegate
            && crate::flex_grid::is_block_flex_tag(content.as_widget().tag())
        {
            cfg.meta.block_auto_width = true;
        }
        Self {
            content,
            mode: SurfaceMode::Static(cfg),
        }
    }

    fn new_static_logical(
        content: Element<'a, Message, Theme, Renderer>,
        mut ltr_cfg: IssBoxConfig,
        mut rtl_cfg: IssBoxConfig,
    ) -> Self {
        if ltr_cfg.content_is_layout_delegate
            && crate::flex_grid::is_block_flex_tag(content.as_widget().tag())
        {
            ltr_cfg.meta.block_auto_width = true;
            rtl_cfg.meta.block_auto_width = true;
        }
        Self {
            content,
            mode: SurfaceMode::StaticLogical(Box::new((ltr_cfg, rtl_cfg))),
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
        let content_is_block_auto_width = content_is_layout_delegate
            && crate::flex_grid::is_block_flex_tag(content.as_widget().tag());
        let resolve_alignment_from_effective = !content_is_layout_delegate
            && (align_x_override, align_y_override)
                == resolve_box_alignment(&base_style.as_style_ref(), false);
        let markers = base_style.selector_markers();
        let has_has_selector = base_style.has_has_selector();
        let needs_desc_states =
            has_has_selector || style_has_focus_within(&base_style) || markers.has_any_group();
        let needs_desc_attrs = base_style.has_has_attr_selector();
        let has_hover_effect = style_has_hover_or_active_dependency(&base_style);
        let has_single_pass_hazard = style_has_conditional_single_pass_hazard(&base_style);
        Self {
            content,
            mode: SurfaceMode::Dynamic(Box::new(DynamicSurfaceState {
                base_style: Box::new(base_style),
                align_x_override,
                align_y_override,
                forced_state,
                content_is_layout_delegate,
                content_is_block_auto_width,
                resolve_alignment_from_effective,
                is_empty,
                needs_desc_states,
                needs_desc_attrs,
                has_has_selector,
                has_hover_effect,
                has_single_pass_hazard,
            })),
        }
    }

    #[inline]
    fn is_dynamic(&self) -> bool {
        matches!(self.mode, SurfaceMode::Dynamic(_))
    }

    #[inline]
    fn has_hover_effect(&self) -> bool {
        matches!(self.mode, SurfaceMode::Dynamic(ref d) if d.has_hover_effect)
    }

    fn make_initial_tree_state(&self) -> IssBoxTreeState {
        match &self.mode {
            SurfaceMode::Static(cfg) => {
                let mut st = IssBoxTreeState::new_static(cfg.meta);
                st.visual_hash = cfg.visual_hash(true, true, true);
                st.last_diff_style = Some(cfg.source_spec.clone());
                st.last_diff_opts_hash = crate::iss_box::compute_static_diff_opts_hash(cfg, false);
                st
            }
            SurfaceMode::StaticLogical(pair) => {
                let rtl = crate::selector_ctx::is_current_direction_rtl();
                let cfg = if rtl { &pair.1 } else { &pair.0 };
                let mut st = IssBoxTreeState::new_static(cfg.meta);
                st.visual_hash = cfg.visual_hash(true, true, true);
                st.last_rtl = rtl;
                st.last_diff_style = Some(cfg.source_spec.clone());
                st.last_diff_opts_hash = crate::iss_box::compute_static_diff_opts_hash(cfg, false);
                st
            }
            SurfaceMode::Dynamic(dyn_state) => {
                let attrs = if dyn_state.forced_state.attrs().is_empty() {
                    None
                } else {
                    Some(dyn_state.forced_state.attrs().into())
                };
                let sel = IssSelectorTreeState::new(
                    dyn_state.base_style.selector_markers(),
                    dyn_state.forced_state.flags(),
                    attrs,
                    dyn_state.is_empty,
                    style_may_be_hidden(&dyn_state.base_style),
                )
                .with_hints(dyn_state.has_hover_effect, dyn_state.has_single_pass_hazard);
                let mut st = IssBoxTreeState::new_dynamic(
                    dyn_state.initial_meta(),
                    sel,
                    crate::iss_box::compute_style_cond_flags(&dyn_state.base_style),
                );
                st.last_diff_style = Some((*dyn_state.base_style).clone());
                st.last_diff_opts_hash = crate::iss_box::compute_dynamic_diff_opts_hash(
                    &dyn_state.forced_state,
                    dyn_state.align_x_override,
                    dyn_state.align_y_override,
                    false,
                    dyn_state.is_empty,
                    false,
                    dyn_state.content_is_layout_delegate,
                    false,
                    false,
                );
                st
            }
        }
    }

    fn resolve(&self, tree: &Tree, cursor_hover_override: Option<bool>) -> ResolvedSurface<'_> {
        match &self.mode {
            SurfaceMode::Static(_) | SurfaceMode::StaticLogical(_) => {
                ResolvedSurface::Static(self.mode.static_cfg().expect("static cfg"))
            }
            SurfaceMode::Dynamic(dyn_state) => {
                let child_tree = &tree.children[0];
                let inherited_active = crate::selector_ctx::has_active_inherited_ops();
                let desc_states = if dyn_state.needs_desc_states || inherited_active {
                    subtree_node_states(child_tree)
                } else {
                    NodeStateFlags::NONE
                };
                let desc_attrs = if dyn_state.needs_desc_attrs
                    || crate::selector_ctx::has_active_inherited_has_attr_ops()
                {
                    subtree_node_attrs(child_tree)
                } else {
                    Vec::new()
                };
                let box_st = tree.state.downcast_ref::<IssBoxTreeState>();
                let self_states = match cursor_hover_override {
                    Some(over) => box_st.effective_self_states_for_draw(over),
                    None => box_st.effective_self_states(),
                };
                let env_key = compute_resolve_env_key(
                    box_st.diff_epoch,
                    self_states,
                    dyn_state.forced_state.attrs(),
                    desc_states,
                    &desc_attrs,
                    dyn_state.is_empty,
                    dyn_state.forced_state.theme_scope_raw(),
                    None,
                    None,
                );
                if let Some(cached) = box_st.resolve_cache.borrow().as_ref()
                    && cached.env_key == env_key && cached.theme_guard.is_valid() {
                        return ResolvedSurface::Cached(Rc::clone(cached));
                    }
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
                let is_hidden = effective.is_hidden();
                let rtl = ctx.direction.is_rtl();
                let (eff_ax, eff_ay) = if dyn_state.resolve_alignment_from_effective {
                    resolve_box_alignment(&effective.as_style_ref(), false)
                } else {
                    (dyn_state.align_x_override, dyn_state.align_y_override)
                };
                let mut cfg = build_selector_box_cfg(
                    &effective,
                    eff_ax,
                    eff_ay,
                    false,
                    rtl,
                    dyn_state.content_is_layout_delegate,
                );
                if dyn_state.content_is_block_auto_width {
                    let eff_ref = effective.as_style_ref();
                    cfg.meta.block_auto_width =
                        matches!(eff_ref.effective_width(), None | Some(IssLength::Auto))
                            && eff_ref.display() != Some(Display::InlineFlex);
                }
                let is_query_container = effective.is_query_container();
                let is_size_container = effective.is_size_container();
                let is_vertical_container = effective
                    .writing_mode()
                    .is_some_and(iss_core::WritingMode::is_vertical);
                let container_name = effective
                    .container_name()
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let layout_override = if dyn_state.content_is_layout_delegate {
                    Some(DynamicLayoutOverride::from_style(&effective, Some(&ctx)))
                } else {
                    None
                };
                let base_sref = dyn_state.base_style.as_style_ref();
                let mut desc_entries = if dyn_state.base_style.has_descendant_combinator() {
                    base_sref.descendant_entries_for_ctx(&ctx)
                } else {
                    Vec::new()
                };
                let mut direct_entries = if dyn_state.base_style.has_direct_child_combinator() {
                    base_sref.direct_child_entries_for_ctx(&ctx)
                } else {
                    Vec::new()
                };
                if !desc_ops.is_empty() {
                    let s = IssStyle::from_rules(desc_ops);
                    desc_entries.extend(s.descendant_rules_for_ctx(&ctx));
                    direct_entries.extend(s.direct_child_rules_for_ctx(&ctx));
                }
                if !direct_ops.is_empty() {
                    let s = IssStyle::from_rules(direct_ops);
                    desc_entries.extend(s.descendant_rules_for_ctx(&ctx));
                    direct_entries.extend(s.direct_child_rules_for_ctx(&ctx));
                }
                let visual_hash = cfg.visual_hash(true, true, true);
                let cached = Rc::new(CachedResolvedBox {
                    env_key,
                    theme_guard: crate::theme_scope::ThemeCacheGuard::capture(),
                    has_pseudos_computed: true,
                    cfg,
                    visual_hash,
                    is_hidden,
                    is_query_container,
                    is_size_container,
                    is_vertical_container,
                    container_name,
                    layout_override,
                    inflow_pseudos: None,
                    abs_pseudos: None,
                    self_states,
                    desc_states,
                    desc_attrs,
                    desc_entries: crate::selector_ctx::SharedRules::from_vec(desc_entries),
                    direct_entries: crate::selector_ctx::SharedRules::from_vec(direct_entries),
                    suppress_native_child: false,
                    active_animation: None,
                });
                *box_st.resolve_cache.borrow_mut() = Some(Rc::clone(&cached));
                ResolvedSurface::Cached(cached)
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
            IssLength::CalcLinear(p, x) if parent_max.is_finite() => {
                Some(IssLength::eval_calc_linear(p, x, parent_max) + extra)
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
        let mut hi_w = inner_max.width;
        let mut lo_h = inner_min.height;
        let mut hi_h = inner_max.height;

        if cfg.max_width.is_finite() {
            hi_w = hi_w.min(cfg.max_width.max(0.0));
            lo_w = lo_w.min(hi_w);
        }
        if let Some(max_w) =
            Self::resolve_axis(cfg.max_width_len, inner_max.width, cfg.content_extra.width)
        {
            hi_w = hi_w.min(max_w.max(0.0));
            lo_w = lo_w.min(hi_w);
        }
        if let Some(min_w) =
            Self::resolve_axis(cfg.min_width, inner_max.width, cfg.content_extra.width)
        {
            // CSS Sizing Level 3: `min-width` wins over `max-width` within parent bounds.
            lo_w = lo_w.max(min_w.max(0.0)).min(inner_max.width);
            hi_w = hi_w.max(lo_w);
        }
        if cfg.max_height.is_finite() {
            hi_h = hi_h.min(cfg.max_height.max(0.0));
            lo_h = lo_h.min(hi_h);
        }
        if let Some(max_h) =
            Self::resolve_axis(cfg.max_height_len, inner_max.height, cfg.content_extra.height)
        {
            hi_h = hi_h.min(max_h.max(0.0));
            lo_h = lo_h.min(hi_h);
        }
        if let Some(min_h) =
            Self::resolve_axis(cfg.min_height, inner_max.height, cfg.content_extra.height)
        {
            // CSS Sizing Level 3: `min-height` wins over `max-height` within parent bounds.
            lo_h = lo_h.max(min_h.max(0.0)).min(inner_max.height);
            hi_h = hi_h.max(lo_h);
        }
        if let Some(w) =
            Self::resolve_axis(cfg.style_width, inner_max.width, cfg.content_extra.width)
        {
            let clamped = w.clamp(lo_w, hi_w);
            lo_w = clamped;
            hi_w = clamped;
        }
        if let Some(h) =
            Self::resolve_axis(cfg.style_height, inner_max.height, cfg.content_extra.height)
        {
            let clamped = h.clamp(lo_h, hi_h);
            lo_h = clamped;
            hi_h = clamped;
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
        let child_is_block_auto_w = !cfg.content_is_layout_delegate
            && cfg.align_x.is_none()
            && !cfg.is_explicit_row_flex
            && crate::iss_box::is_block_auto_width_child(child_tree);
        let tight_surface_w = hi_w.is_finite() && (hi_w - lo_w).abs() < 1e-3 && hi_w > 0.0;
        let definite_surface_w =
            hi_w.is_finite() && (!matches!(cfg.width, Length::Shrink) || tight_surface_w);
        let content_min_w = if cfg.content_is_layout_delegate {
            (lo_w - pad_h).max(0.0).min(content_max.width)
        } else if child_is_block_auto_w && definite_surface_w && !cfg.allow_overflow_x && content_max.width.is_finite() {
            content_max.width
        } else {
            0.0
        };
        let content_min_h = if cfg.content_is_layout_delegate {
            (lo_h - pad_v).max(0.0).min(content_max.height)
        } else {
            0.0
        };
        let content_limits =
            layout::Limits::new(Size::new(content_min_w, content_min_h), content_max);
        let content_node = content
            .as_widget_mut()
            .layout(child_tree, renderer, &content_limits);
        let content_size = content_node.size();

        let intrinsic = Size::new(content_size.width + pad_h, content_size.height + pad_v);
        let mut surface_size = surface_limits.resolve(cfg.width, cfg.height, intrinsic);
        if let Some(ar) = cfg.aspect_ratio
            && ar > 0.0 && ar.is_finite() {
                if cfg.style_width.is_some() && cfg.style_height.is_none() {
                    surface_size.height = (surface_size.width / ar).clamp(lo_h, hi_h);
                } else if cfg.style_height.is_some() && cfg.style_width.is_none() {
                    surface_size.width = (surface_size.height * ar).clamp(lo_w, hi_w);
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

    fn draw_surface_quads(
        cfg: &IssBoxConfig,
        bounds: Rectangle,
        resolved_text_color: Color,
        renderer: &mut Renderer,
    ) where
        Renderer: iced::advanced::Renderer,
    {
        let params = SurfaceQuadParams {
            opacity: cfg.opacity,
            background: cfg.background,
            bg_is_current: cfg.bg_is_current,
            bg_deferred: cfg.bg_deferred,
            border_deferred: cfg.border_deferred,
            own_scheme: cfg.own_color_scheme,
            border_radius: cfg.border_radius,
            border_widths: cfg.border_widths,
            border_colors: cfg.border_colors,
            shadow: cfg.shadow,
            ring_width: cfg.ring_width,
            ring_inset: cfg.ring_inset,
            ring_color: cfg.ring_color,
            inset_ring_width: cfg.inset_ring_width,
            inset_ring_color: cfg.inset_ring_color,
            outline: cfg.outline,
        };
        paint_surface_quads(&params, bounds, resolved_text_color, renderer);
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
            SurfaceMode::Static(_) | SurfaceMode::StaticLogical(_) => {
                let rtl = crate::selector_ctx::is_current_direction_rtl();
                let cfg = self.mode.static_cfg().expect("static cfg");
                let opts_hash = crate::iss_box::compute_static_diff_opts_hash(cfg, false);
                let unchanged = st.selector.is_none()
                    && st.last_rtl == rtl
                    && st.last_diff_opts_hash == opts_hash
                    && st.last_diff_style.as_ref() == Some(&cfg.source_spec);
                if !unchanged {
                    st.diff_epoch = st.diff_epoch.wrapping_add(1);
                    st.meta = cfg.meta;
                    st.cond_flags = 0;
                    st.visual_hash = cfg.visual_hash(true, true, true);
                    st.last_rtl = rtl;
                    st.last_diff_style = Some(cfg.source_spec.clone());
                    st.last_diff_opts_hash = opts_hash;
                    st.selector = None;
                    *st.resolve_cache.borrow_mut() = None;
                }
            }
            SurfaceMode::Dynamic(dyn_state) => {
                let opts_hash = crate::iss_box::compute_dynamic_diff_opts_hash(
                    &dyn_state.forced_state,
                    dyn_state.align_x_override,
                    dyn_state.align_y_override,
                    false,
                    dyn_state.is_empty,
                    false,
                    dyn_state.content_is_layout_delegate,
                    false,
                    false,
                );
                let unchanged = st.selector.is_some()
                    && st.last_diff_opts_hash == opts_hash
                    && st.last_diff_style.as_ref() == Some(dyn_state.base_style.as_ref());
                if !unchanged {
                    st.diff_epoch = st.diff_epoch.wrapping_add(1);
                    st.meta = dyn_state.initial_meta();
                    st.cond_flags =
                        crate::iss_box::compute_style_cond_flags(&dyn_state.base_style);
                    st.last_diff_style = Some((*dyn_state.base_style).clone());
                    st.last_diff_opts_hash = opts_hash;
                    let attrs = if dyn_state.forced_state.attrs().is_empty() {
                        None
                    } else {
                        Some(dyn_state.forced_state.attrs().into())
                    };
                    if let Some(sel) = st.selector.as_deref_mut() {
                        sel.markers = dyn_state.base_style.selector_markers();
                        sel.forced_states = dyn_state.forced_state.flags();
                        sel.forced_attrs = attrs;
                        sel.is_empty = dyn_state.is_empty;
                        sel.may_be_hidden = style_may_be_hidden(&dyn_state.base_style);
                        sel.hover_sensitive = dyn_state.has_hover_effect;
                        sel.has_single_pass_hazard = dyn_state.has_single_pass_hazard;
                    } else {
                        st.selector = Some(Box::new(
                            IssSelectorTreeState::new(
                                dyn_state.base_style.selector_markers(),
                                dyn_state.forced_state.flags(),
                                attrs,
                                dyn_state.is_empty,
                                style_may_be_hidden(&dyn_state.base_style),
                            )
                            .with_hints(
                                dyn_state.has_hover_effect,
                                dyn_state.has_single_pass_hazard,
                            ),
                        ));
                    }
                }
            }
        }
        tree.diff_children(std::slice::from_ref(&self.content));
        let flags = tree
            .state
            .downcast_ref::<IssBoxTreeState>()
            .compute_subtree_flags(&tree.children);
        tree.state.downcast_mut::<IssBoxTreeState>().subtree_flags = flags;
    }

    fn size(&self) -> Size<Length> {
        match &self.mode {
            SurfaceMode::Static(_) | SurfaceMode::StaticLogical(_) => {
                let cfg = self.mode.static_cfg().expect("static cfg");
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
        let cached_rc = {
            let resolved = self.resolve(tree, None);
            let meta = resolved.cfg().meta;
            let is_hidden = resolved.is_hidden();
            let is_collapse = resolved.cfg().visibility == Visibility::Collapse;
            let cached_vhash = resolved.cached_visual_hash();
            let cached = resolved.into_cached();
            let st = tree.state.downcast_mut::<IssBoxTreeState>();
            st.meta = meta;
            if let Some(vhash) = cached_vhash {
                st.visual_hash = vhash;
            } else if matches!(self.mode, SurfaceMode::StaticLogical(_)) {
                let rtl = crate::selector_ctx::is_current_direction_rtl();
                if st.visual_hash == 0 || st.last_rtl != rtl {
                    st.visual_hash = self
                        .mode
                        .static_cfg()
                        .expect("static cfg")
                        .visual_hash(true, true, true);
                    st.last_rtl = rtl;
                }
            } else if st.visual_hash == 0 {
                st.visual_hash = self
                    .mode
                    .static_cfg()
                    .expect("static cfg")
                    .visual_hash(true, true, true);
            }
            if let Some(sel) = st.selector.as_deref_mut() {
                sel.last_hidden = is_hidden;
            }
            if is_hidden || is_collapse {
                let desc = st.subtree_desc_states(&tree.children);
                st.subtree_flags = SubtreeFlags::populated_with_desc(desc);
                return layout::Node::new(Size::ZERO);
            }
            cached
        };

        let (_anc_guard, _fwd_guard, _cq_guard, _layout_ov_guard) = match &self.mode {
            SurfaceMode::Static(_) | SurfaceMode::StaticLogical(_) => {
                let child_has_in_hover = tree
                    .children
                    .first()
                    .is_some_and(|c| crate::iss_box::read_subtree_flags(c).has_in_hover_desc());
                let st_ref = tree.state.downcast_ref::<IssBoxTreeState>();
                let h_states = if child_has_in_hover {
                    static_hover_states(st_ref.live_hover, st_ref.live_pressed)
                } else {
                    NodeStateFlags::NONE
                };
                (
                    None,
                    StaticForwardGuard::enter_if_needed_with_states(false, h_states),
                    ContainerQueryGuard::none(),
                    PendingLayoutOverrideGuard::none(),
                )
            }
            SurfaceMode::Dynamic(dyn_state) => {
                let cached = cached_rc.as_deref().expect("dynamic surface has cached box");
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    sref.selector_markers(),
                    cached.self_states,
                    cached.desc_states,
                    dyn_state.forced_state.attrs().to_vec(),
                    cached.desc_attrs.clone(),
                    cached.desc_entries.clone(),
                    cached.direct_entries.clone(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let cq = if cached.is_query_container {
                    let (cq_w, cq_h) = compute_container_content_size(&cached.cfg, limits);
                    ContainerQueryGuard::enter_with_size(
                        cq_w,
                        cached.is_size_container.then_some(cq_h),
                        cached.container_name.as_deref(),
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                let lov = match &cached.layout_override {
                    Some(ov) => PendingLayoutOverrideGuard::enter(ov.clone()),
                    None => PendingLayoutOverrideGuard::none(),
                };
                (Some(anc), StaticForwardGuard::none(), cq, lov)
            }
        };

        let Self { content, mode } = self;
        let cfg_ref: &IssBoxConfig = match (&*mode, &cached_rc) {
            (SurfaceMode::Static(_) | SurfaceMode::StaticLogical(_), None) => {
                mode.static_cfg().expect("static cfg")
            }
            (_, Some(c)) => &c.cfg,
            _ => unreachable!(),
        };

        let result_node = if cfg_ref.sr_only {
            let sr_limits = layout::Limits::new(Size::ZERO, Size::new(1.0, 1.0));
            let (snode, _) = Self::layout_surface_with_margin(
                content,
                cfg_ref,
                &mut tree.children[0],
                renderer,
                &sr_limits,
            );
            let outer_size = limits.resolve(
                Length::Fixed(1.0),
                Length::Fixed(1.0),
                Size::new(1.0, 1.0),
            );
            layout::Node::with_children(outer_size, vec![snode])
        } else if cfg_ref.is_contents {
            let content_node = content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, limits);
            let sz = content_node.size();
            let snode = layout::Node::with_children(sz, vec![content_node]);
            layout::Node::with_children(sz, vec![snode])
        } else {
            let (snode, outer_size) = match cfg_ref.pos_mode {
                PosMode::None | PosMode::Sticky => Self::layout_surface_with_margin(
                    content,
                    cfg_ref,
                    &mut tree.children[0],
                    renderer,
                    limits,
                ),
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
                    let raw_max = limits.max();
                    let cb_fallback = crate::frame_context::FrameContext::with(|fc| {
                        fc.layout_cb_stack
                            .borrow()
                            .last()
                            .copied()
                            .unwrap_or(Size::ZERO)
                    });
                    let stack_size = Size::new(
                        if raw_max.width.is_finite() {
                            raw_max.width.max(0.0)
                        } else {
                            cb_fallback.width.max(0.0)
                        },
                        if raw_max.height.is_finite() {
                            raw_max.height.max(0.0)
                        } else {
                            cb_fallback.height.max(0.0)
                        },
                    );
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
        };

        let flags = tree
            .state
            .downcast_ref::<IssBoxTreeState>()
            .compute_subtree_flags(&tree.children);
        tree.state.downcast_mut::<IssBoxTreeState>().subtree_flags = flags;
        result_node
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

        let (visible, _anc_guard, _fwd_guard, _cq_guard) = match &self.mode {
            SurfaceMode::Static(_) | SurfaceMode::StaticLogical(_) => (
                self.mode.static_cfg().expect("static cfg").visibility == Visibility::Visible,
                None,
                StaticForwardGuard::enter_if_needed(false),
                ContainerQueryGuard::none(),
            ),
            SurfaceMode::Dynamic(dyn_state) => {
                let resolved = self.resolve(tree, None);
                let cfg = resolved.cfg();
                if resolved.is_hidden() || cfg.visibility != Visibility::Visible {
                    return;
                }
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    sref.selector_markers(),
                    resolved.self_states(),
                    resolved.desc_states(),
                    dyn_state.forced_state.attrs().to_vec(),
                    resolved.desc_attrs().to_vec(),
                    resolved.desc_entries(),
                    resolved.direct_entries(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let cq = if resolved.is_query_container() {
                    let insets = cfg.border_pad.left
                        + cfg.border_pad.right
                        + cfg.user_pad.left
                        + cfg.user_pad.right;
                    ContainerQueryGuard::enter(
                        (surface_bounds.width - insets).max(0.0),
                        resolved.container_name(),
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                (true, Some(anc), StaticForwardGuard::none(), cq)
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
        let flags = tree
            .state
            .downcast_ref::<IssBoxTreeState>()
            .compute_subtree_flags(&tree.children);
        tree.state.downcast_mut::<IssBoxTreeState>().subtree_flags = flags;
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
        let scale_changed =
            crate::frame_context::FrameContext::with(|fc| fc.record_input_modality(event));
        if scale_changed {
            shell.request_redraw();
        }
        if let Event::Window(iced::window::Event::RedrawRequested(now)) = event {
            crate::frame_context::FrameContext::with(|fc| {
                fc.maybe_rotate_text_frame_on_redraw(*now);
            });
        }

        let (prev_hover, prev_pressed) = {
            let st = tree.state.downcast_ref::<IssBoxTreeState>();
            (st.live_hover, st.live_pressed)
        };

        let static_pe_none = self
            .mode
            .static_cfg()
            .is_some_and(|cfg| cfg.pointer_events == Some(PointerEvents::None));
        let pre_suppressed = static_pe_none || is_pointer_events_suppressed();
        let pre_hit = surface_bounds
            .intersection(viewport)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
        let pre_is_over = !is_cursor_left && !pre_suppressed && cursor.is_over(pre_hit);
        let pre_pressed_after = {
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
            st.live_pressed
        };

        let mut cached_rc = self.resolve(tree, None).into_cached();
        let mut is_hidden = cached_rc.as_deref().is_some_and(|c| c.is_hidden);
        let cfg_ref: &IssBoxConfig = match (&self.mode, &cached_rc) {
            (SurfaceMode::Static(_) | SurfaceMode::StaticLogical(_), None) => {
                self.mode.static_cfg().expect("static cfg")
            }
            (_, Some(c)) => &c.cfg,
            _ => unreachable!(),
        };

        let (_pe_guard, suppressed, pe_cursor) =
            if cfg_ref.pointer_events != Some(PointerEvents::None) && !is_pointer_events_suppressed()
            {
                (None, false, cursor)
            } else if cfg_ref.pointer_events.is_some() {
                let (g, s, c) = PointerEventsGuard::enter(cfg_ref.pointer_events, cursor);
                (Some(g), s, c)
            } else {
                (None, true, mouse::Cursor::Unavailable)
            };

        let tx_shift = cfg_ref.pure_2d_translation(surface_bounds);
        let eff_cursor = tx_shift.map_or(pe_cursor, |s| inverse_translate_cursor(pe_cursor, s));
        let tx_viewport = tx_shift.map_or(*viewport, |s| shift_viewport(viewport, s));
        let hit_bounds = surface_bounds
            .intersection(&tx_viewport)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));

        let is_suppressed_or_hidden =
            is_hidden || cfg_ref.visibility != Visibility::Visible || suppressed;
        let final_is_over =
            !is_cursor_left && !is_suppressed_or_hidden && eff_cursor.is_over(hit_bounds);
        let child_flags = crate::iss_box::read_subtree_flags(&tree.children[0]);
        let (post_live_hover, post_live_pressed) = {
            let st = tree.state.downcast_mut::<IssBoxTreeState>();
            st.live_hover = final_is_over;
            if matches!(
                event,
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            ) {
                if is_suppressed_or_hidden || !final_is_over {
                    st.live_pressed = prev_pressed;
                } else {
                    st.live_pressed = true;
                }
            }
            let hover_effect = self.has_hover_effect()
                || crate::selector_ctx::has_active_inherited_hover_ops()
                || child_flags.has_in_hover_desc();
            if (st.live_hover != prev_hover && hover_effect)
                || (st.live_pressed != prev_pressed && hover_effect)
            {
                shell.request_redraw();
            }
            (st.live_hover, st.live_pressed)
        };

        if (final_is_over != pre_is_over || post_live_pressed != pre_pressed_after)
            && matches!(self.mode, SurfaceMode::Dynamic(_))
        {
            cached_rc = self.resolve(tree, None).into_cached();
            is_hidden = cached_rc.as_deref().is_some_and(|c| c.is_hidden);
        }
        let cfg_ref: &IssBoxConfig = match (&self.mode, &cached_rc) {
            (SurfaceMode::Static(_) | SurfaceMode::StaticLogical(_), None) => {
                self.mode.static_cfg().expect("static cfg")
            }
            (_, Some(c)) => &c.cfg,
            _ => unreachable!(),
        };

        if is_hidden || cfg_ref.visibility != Visibility::Visible {
            let flags = tree
                .state
                .downcast_ref::<IssBoxTreeState>()
                .compute_subtree_flags(&tree.children);
            tree.state.downcast_mut::<IssBoxTreeState>().subtree_flags = flags;
            return;
        }
        if suppressed
            && matches!(event, Event::Mouse(_) | Event::Touch(_))
            && !subtree_has_pointer_events_auto(&tree.children[0])
        {
            let flags = tree
                .state
                .downcast_ref::<IssBoxTreeState>()
                .compute_subtree_flags(&tree.children);
            tree.state.downcast_mut::<IssBoxTreeState>().subtree_flags = flags;
            return;
        }

        let (_anc_guard, _obs_guard, _fwd_guard, _cq_guard) = match &self.mode {
            SurfaceMode::Static(_) | SurfaceMode::StaticLogical(_) => {
                let h_states = if child_flags.has_in_hover_desc() {
                    static_hover_states(post_live_hover, post_live_pressed)
                } else {
                    NodeStateFlags::NONE
                };
                (
                    None,
                    DescendantHoverObserverGuard::enter(false),
                    StaticForwardGuard::enter_if_needed_with_states(false, h_states),
                    ContainerQueryGuard::none(),
                )
            }
            SurfaceMode::Dynamic(dyn_state) => {
                let cached = cached_rc.as_deref().expect("dynamic surface has cached box");
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    sref.selector_markers(),
                    cached.self_states,
                    cached.desc_states,
                    dyn_state.forced_state.attrs().to_vec(),
                    cached.desc_attrs.clone(),
                    cached.desc_entries.clone(),
                    cached.direct_entries.clone(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let obs = DescendantHoverObserverGuard::enter(dyn_state.has_has_selector);
                let cq = if cached.is_query_container {
                    let insets = cfg_ref.border_pad.left
                        + cfg_ref.border_pad.right
                        + cfg_ref.user_pad.left
                        + cfg_ref.user_pad.right;
                    ContainerQueryGuard::enter(
                        (surface_bounds.width - insets).max(0.0),
                        cached.container_name.as_deref(),
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                (Some(anc), obs, StaticForwardGuard::none(), cq)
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
        let flags = tree
            .state
            .downcast_ref::<IssBoxTreeState>()
            .compute_subtree_flags(&tree.children);
        tree.state.downcast_mut::<IssBoxTreeState>().subtree_flags = flags;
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

        let mut resolved = self.resolve(tree, Some(cursor_over));
        if resolved.is_hidden() {
            return;
        }
        let (_pe_guard, pe_suppressed, pe_cursor) = {
            let pe = resolved.cfg().pointer_events;
            if pe != Some(PointerEvents::None) && !is_pointer_events_suppressed() {
                (None, false, cursor)
            } else if pe.is_some() {
                let (g, s, c) = PointerEventsGuard::enter(pe, cursor);
                (Some(g), s, c)
            } else {
                (None, true, mouse::Cursor::Unavailable)
            }
        };
        let tx_shift = resolved.cfg().pure_2d_translation(surface_bounds);
        let eff_cursor = tx_shift.map_or(pe_cursor, |s| inverse_translate_cursor(pe_cursor, s));
        let eff_vp = tx_shift.map_or(*viewport, |s| shift_viewport(viewport, s));
        let eff_cursor_over = !pe_suppressed
            && surface_bounds
                .intersection(&eff_vp)
                .is_some_and(|hb| eff_cursor.is_over(hb));
        if eff_cursor_over != cursor_over && matches!(self.mode, SurfaceMode::Dynamic(_)) {
            resolved = self.resolve(tree, Some(eff_cursor_over));
        }
        let cfg = resolved.cfg();
        if resolved.is_hidden() || cfg.sr_only || cfg.visibility != Visibility::Visible {
            return;
        }
        // Propagate `color-scheme` / `accent-color` to descendants exactly like `IssBox::draw`.
        let _control_guard = crate::frame_context::ControlCtxGuard::push(cfg.inherited_control);

        let (_anc_guard, _fwd_guard, _cq_guard) = match &self.mode {
            SurfaceMode::Static(_) | SurfaceMode::StaticLogical(_) => {
                let child_has_in_hover = tree
                    .children
                    .first()
                    .is_some_and(|c| crate::iss_box::read_subtree_flags(c).has_in_hover_desc());
                let live_pressed = tree.state.downcast_ref::<IssBoxTreeState>().live_pressed;
                let h_states = if child_has_in_hover {
                    static_hover_states(eff_cursor_over, live_pressed)
                } else {
                    NodeStateFlags::NONE
                };
                (
                    None,
                    StaticForwardGuard::enter_if_needed_with_states(false, h_states),
                    ContainerQueryGuard::none(),
                )
            }
            SurfaceMode::Dynamic(dyn_state) => {
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    sref.selector_markers(),
                    resolved.self_states(),
                    resolved.desc_states(),
                    dyn_state.forced_state.attrs().to_vec(),
                    resolved.desc_attrs().to_vec(),
                    resolved.desc_entries(),
                    resolved.direct_entries(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let cq = if resolved.is_query_container() {
                    let insets = cfg.border_pad.left
                        + cfg.border_pad.right
                        + cfg.user_pad.left
                        + cfg.user_pad.right;
                    ContainerQueryGuard::enter(
                        (surface_bounds.width - insets).max(0.0),
                        resolved.container_name(),
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                (Some(anc), StaticForwardGuard::none(), cq)
            }
        };

        let resolved_text_color = cfg
            .text_deferred
            .map(|d| d.resolve(style.text_color, cfg.own_color_scheme))
            .or(cfg.text_color)
            .unwrap_or(style.text_color);
        let child_style = renderer::Style {
            text_color: scale_alpha(resolved_text_color, cfg.opacity),
        };

        let draw_child_only = |renderer: &mut Renderer| {
            if !cfg.is_contents && (cfg.clip_x || cfg.clip_y) {
                if let Some(clip) = Self::axis_clip_bounds(cfg, surface_bounds, &eff_vp) {
                    #[cfg(feature = "wgpu")]
                    let _bclip = crate::gpu::GpuBackdropClipGuard::push(clip);
                    #[cfg(feature = "tiny-skia")]
                    let _sbclip = crate::effects::SkiaBackdropClipGuard::push(clip);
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

        let draw_inner = |renderer: &mut Renderer| {
            if !cfg.is_contents {
                Self::draw_surface_quads(cfg, surface_bounds, resolved_text_color, renderer);
            }
            draw_child_only(renderer);
        };

        if let Some(target_z) = current_z_pass() {
            if cfg.meta.has_position && cfg.meta.z_explicit {
                if cfg.meta.z_index != target_z {
                    return;
                }
                let _z_guard = ZPassGuard::set(None);
                if let Some(shift) = tx_shift {
                    crate::effects::with_backdrop_tracked_translation(renderer, shift, |r| {
                        draw_inner(r)
                    });
                } else {
                    draw_inner(renderer);
                }
                return;
            }
            if cfg.meta.isolated {
                if target_z != 0 {
                    return;
                }
                let _z_guard = ZPassGuard::set(None);
                if let Some(shift) = tx_shift {
                    crate::effects::with_backdrop_tracked_translation(renderer, shift, |r| {
                        draw_inner(r)
                    });
                } else {
                    draw_inner(renderer);
                }
                return;
            }
            if target_z != 0 {
                if subtree_has_escaping_z(&tree.children[0], target_z) {
                    if let Some(shift) = tx_shift {
                        crate::effects::with_backdrop_tracked_translation(renderer, shift, |r| {
                            draw_child_only(r)
                        });
                    } else {
                        draw_child_only(renderer);
                    }
                }
                return;
            }
        }

        let _iso_guard = cfg.meta.isolated.then(|| ZPassGuard::set(None));
        if let Some(shift) = tx_shift {
            crate::effects::with_backdrop_tracked_translation(renderer, shift, |r| draw_inner(r));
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

        let mut resolved = self.resolve(tree, Some(cursor_over));
        if resolved.is_hidden() {
            return mouse::Interaction::None;
        }
        let (_pe_guard, suppressed, pe_cursor) = {
            let pe = resolved.cfg().pointer_events;
            if pe != Some(PointerEvents::None) && !is_pointer_events_suppressed() {
                (None, false, cursor)
            } else if pe.is_some() {
                let (g, s, c) = PointerEventsGuard::enter(pe, cursor);
                (Some(g), s, c)
            } else {
                (None, true, mouse::Cursor::Unavailable)
            }
        };
        let tx_shift = resolved.cfg().pure_2d_translation(surface_bounds);
        let eff_cursor = tx_shift.map_or(pe_cursor, |s| inverse_translate_cursor(pe_cursor, s));
        let tx_vp = tx_shift.map_or(*viewport, |s| shift_viewport(viewport, s));
        let eff_cursor_over = !suppressed
            && surface_bounds
                .intersection(&tx_vp)
                .is_some_and(|hb| eff_cursor.is_over(hb));
        if eff_cursor_over != cursor_over && matches!(self.mode, SurfaceMode::Dynamic(_)) {
            resolved = self.resolve(tree, Some(eff_cursor_over));
        }
        let cfg = resolved.cfg();
        if resolved.is_hidden() || cfg.sr_only || cfg.visibility != Visibility::Visible {
            return mouse::Interaction::None;
        }
        if suppressed && !subtree_has_pointer_events_auto(&tree.children[0]) {
            return mouse::Interaction::None;
        }

        let (_anc_guard, _fwd_guard, _cq_guard) = match &self.mode {
            SurfaceMode::Static(_) | SurfaceMode::StaticLogical(_) => {
                let child_has_in_hover = tree
                    .children
                    .first()
                    .is_some_and(|c| crate::iss_box::read_subtree_flags(c).has_in_hover_desc());
                let live_pressed = tree.state.downcast_ref::<IssBoxTreeState>().live_pressed;
                let h_states = if child_has_in_hover {
                    static_hover_states(eff_cursor_over, live_pressed)
                } else {
                    NodeStateFlags::NONE
                };
                (
                    None,
                    StaticForwardGuard::enter_if_needed_with_states(false, h_states),
                    ContainerQueryGuard::none(),
                )
            }
            SurfaceMode::Dynamic(dyn_state) => {
                let sref = dyn_state.base_style.as_style_ref();
                let anc = AncestorScopeGuard::enter(
                    sref.selector_markers(),
                    resolved.self_states(),
                    resolved.desc_states(),
                    dyn_state.forced_state.attrs().to_vec(),
                    resolved.desc_attrs().to_vec(),
                    resolved.desc_entries(),
                    resolved.direct_entries(),
                    dyn_state.content_is_layout_delegate,
                    dyn_state.forced_state.theme_scope_raw(),
                );
                let cq = if resolved.is_query_container() {
                    let insets = cfg.border_pad.left
                        + cfg.border_pad.right
                        + cfg.user_pad.left
                        + cfg.user_pad.right;
                    ContainerQueryGuard::enter(
                        (surface_bounds.width - insets).max(0.0),
                        resolved.container_name(),
                    )
                } else {
                    ContainerQueryGuard::none()
                };
                (Some(anc), StaticForwardGuard::none(), cq)
            }
        };

        let child_vp = if cfg.clip_x || cfg.clip_y {
            Self::axis_clip_bounds(cfg, surface_bounds, &tx_vp)
                .unwrap_or_else(|| Rectangle::with_size(Size::ZERO))
        } else {
            tx_vp
        };
        let prev_explicit = replace_child_cursor_explicit(false);
        let mut child_interaction = self.content.as_widget().mouse_interaction(
            &tree.children[0],
            content_layout,
            eff_cursor,
            &child_vp,
            renderer,
        );
        let child_explicit = replace_child_cursor_explicit(prev_explicit);
        if cfg.user_select == Some(iss_core::UserSelect::None)
            && child_interaction == mouse::Interaction::Text
        {
            child_interaction = mouse::Interaction::None;
        }
        if child_interaction != mouse::Interaction::None && child_explicit {
            report_cursor_explicit();
            return child_interaction;
        }
        if !suppressed {
            let hit_bounds = surface_bounds
                .intersection(&tx_vp)
                .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
            if eff_cursor.is_over(hit_bounds)
                && let Some(cur) = cfg.cursor {
                    if cur != iss_core::Cursor::Auto {
                        report_cursor_explicit();
                        return cursor_with_custom_to_iced_interaction(cur, cfg.cursor_custom());
                    }
                    if child_interaction != mouse::Interaction::None {
                        report_cursor_explicit();
                        return child_interaction;
                    }
                }
        }
        if child_interaction != mouse::Interaction::None {
            return child_interaction;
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
            SurfaceMode::Static(_) | SurfaceMode::StaticLogical(_) => {
                let cfg = self.mode.static_cfg().expect("static cfg");
                (
                    cfg.visibility == Visibility::Visible,
                    cfg.pure_2d_translation(surface_bounds),
                    None,
                )
            }
            SurfaceMode::Dynamic(dyn_state) => {
                let resolved = self.resolve(tree, None);
                let cfg = resolved.cfg();
                if resolved.is_hidden() || cfg.visibility != Visibility::Visible {
                    return None;
                }
                let tx = cfg.pure_2d_translation(surface_bounds);
                let sref = dyn_state.base_style.as_style_ref();
                let markers = sref.selector_markers();
                let self_states = resolved.self_states();
                let desc_states = resolved.desc_states();
                let desc_attrs = resolved.desc_attrs().to_vec();
                let desc_ops = resolved.desc_entries();
                let direct_ops = resolved.direct_entries();
                let self_attrs = dyn_state.forced_state.attrs().to_vec();
                let theme_scope_raw = dyn_state.forced_state.theme_scope_raw();
                let cq = if resolved.is_query_container() {
                    let insets = cfg.border_pad.left
                        + cfg.border_pad.right
                        + cfg.user_pad.left
                        + cfg.user_pad.right;
                    Some((
                        (surface_bounds.width - insets).max(0.0),
                        resolved.container_name().map(str::to_string),
                    ))
                } else {
                    None
                };
                let needs_scope = !markers.is_empty()
                    || !self_states.is_empty()
                    || !desc_states.is_empty()
                    || !self_attrs.is_empty()
                    || !desc_attrs.is_empty()
                    || !desc_ops.is_empty()
                    || !direct_ops.is_empty()
                    || theme_scope_raw != 0
                    || cq.is_some();
                let scope = needs_scope.then(|| {
                    OverlayScope::Ancestor(Box::new(AncestorOverlayScope {
                        markers,
                        self_states,
                        desc_states,
                        self_attrs,
                        desc_attrs,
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
                            anc.markers.clone(),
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
                            Some((w, name)) => ContainerQueryGuard::enter(*w, name.as_deref()),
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
        || style.has_conditional_decls()
        || style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || style.has_live_unit_deps()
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
    if style.is_hidden() {
        return IssHidden::new().into();
    }
    let cfg = build_iss_box_config_and_inner(
        style,
        align_x,
        align_y,
        false,
        content_is_layout_delegate,
    );
    if style.features().contains(FeatureFlags::HAS_LOGICAL_PROPS) && !style.rtl_flipped() {
        let rtl_ctx = iss_core::EvalCtx {
            direction: iss_core::IssDirection::Rtl,
            ..iss_core::EvalCtx::default()
        };
        let rtl_style = iss_core::evaluate(style, &rtl_ctx);
        let rtl_sref = rtl_style.as_style_ref();
        let rtl_align_x = if matches!(
            style.text_align(),
            Some(iss_core::TextAlign::Start | iss_core::TextAlign::End)
        ) && resolve_box_alignment(style, false).0.is_none()
        {
            match rtl_sref.text_align() {
                Some(iss_core::TextAlign::Right) => Some(alignment::Horizontal::Right),
                Some(iss_core::TextAlign::Left) => Some(alignment::Horizontal::Left),
                _ => align_x,
            }
        } else {
            align_x
        };
        let rtl_cfg = build_iss_box_config_and_inner(
            &rtl_sref,
            rtl_align_x,
            align_y,
            false,
            content_is_layout_delegate,
        );
        return IssSurface::new_static_logical(content, cfg, rtl_cfg).into();
    }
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
    if !surface_needs_dynamic(style, &state) && style.is_hidden() {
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

    let gap_x = style.gap_x().unwrap_or(0.0);
    let gap_y = style.gap_y().unwrap_or(0.0);
    let (space_main, space_rev) = if is_row {
        (style.space_x().unwrap_or(0.0), style.space_x_reverse())
    } else {
        (style.space_y().unwrap_or(0.0), style.space_y_reverse())
    };
    let divide_style = style.divide_style().unwrap_or(iss_core::BorderStyle::Solid);
    let divider = if matches!(
        divide_style,
        iss_core::BorderStyle::None | iss_core::BorderStyle::Hidden
    ) {
        None
    } else {
        let (div_w, div_rev) = if is_row {
            (style.divide_x(), style.divide_x_reverse())
        } else {
            (style.divide_y(), style.divide_y_reverse())
        };
        div_w.filter(|&w| w > 0.0).map(|w| IssFlexDivider {
            width: w,
            color: style.divide_color().map(crate::to_iced_color),
            style: divide_style,
            reverse: div_rev,
        })
    };
    let justify = style.justify_content().unwrap_or(JustifyContent::Start);
    let wrap = style.flex_wrap().unwrap_or(FlexWrap::Nowrap);
    let align_content = style.align_content().unwrap_or(AlignContent::Normal);
    let align_items = style.align_items().unwrap_or(AlignItems::Stretch);

    let is_block_auto_width = !is_row
        && matches!(style.effective_width(), None | Some(IssLength::Auto))
        && !matches!(
            style.display(),
            Some(
                Display::InlineFlex
                    | Display::Inline
                    | Display::InlineBlock
                    | Display::InlineGrid
            )
        )
        && !matches!(
            style.float(),
            Some(
                iss_core::Float::Left
                    | iss_core::Float::Right
                    | iss_core::Float::Start
                    | iss_core::Float::End
            )
        )
        && !is_out_of_flow(pos);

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
    .with_rtl_flipped(style.rtl_flipped() && style.flex_direction().is_some())
    .with_space_main(space_main, space_rev)
    .with_divider(divider)
    .with_block_auto_width(is_block_auto_width);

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
    if !surface_needs_dynamic(&style, &state) && style.is_hidden() {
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

    let computed = crate::frame_context::compute_style_live(&style, None);
    let grid = IssGrid::new(
        children_vec,
        match computed.layout.grid_template_columns {
            iss_core::values::ResolvedGridTemplate::None => None,
            other => Some(other),
        },
        match computed.layout.grid_template_rows {
            iss_core::values::ResolvedGridTemplate::None => None,
            other => Some(other),
        },
        style.grid_auto_flow().unwrap_or(GridAutoFlow::Row),
        style.grid_auto_columns().unwrap_or(GridTrack::Auto),
        style.grid_auto_rows().unwrap_or(GridTrack::Auto),
        style.gap_x().unwrap_or(0.0),
        style.gap_y().unwrap_or(0.0),
        style.justify_content().unwrap_or(JustifyContent::Normal),
        style.align_content().unwrap_or(AlignContent::Normal),
        style.justify_items().unwrap_or(JustifyItems::Stretch),
        style.align_items().unwrap_or(AlignItems::Stretch),
        inner_w,
        inner_h,
    )
    .with_explicit_gaps(style.gap_x().is_some(), style.gap_y().is_some());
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
