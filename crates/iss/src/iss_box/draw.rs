//! Layered surface, shadow, border, outline, blend, mask, filter, and transform drawing for [`IssBox`].

use iced::advanced::image as adv_image;
use iced::advanced::layout::Layout;
use iced::advanced::renderer;
use iced::advanced::widget::tree::Tree;
use iced::border::Border;
use iced::widget::image as widget_image;
use iced::{mouse, Background, Color, Rectangle, Shadow};

use iss_core::{
    BorderStyle, ColdEffects, ColdFilters, ColdTransforms, MixBlendMode, OutlineColor,
    OutlineStyle, DEFAULT_BORDER_COLOR, DEFAULT_RING_COLOR,
};

use crate::decorators::{
    clamp_radii_to_clip_stack, corners_to_radius, has_active_rounded_clip, ChildClampRadiusGuard,
    RoundedClipGuard, RoundedClipRect,
};
use super::{scale_color_alpha, subtree_needs_backdrop, subtree_needs_mix_blend, IssBox};

impl<'a, Message, Theme, Renderer> IssBox<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::image::Renderer<Handle = widget_image::Handle> + 'static,
{
    #[inline]
    fn has_uniform_solid_border_eff(
        &self,
        border_widths: [f32; 4],
        border_colors: [Color; 4],
    ) -> Option<(f32, Color)> {
        if self.cfg.border_style != BorderStyle::Solid {
            return None;
        }
        let bw = border_widths[0];
        if (bw - border_widths[1]).abs() >= 1e-4
            || (bw - border_widths[2]).abs() >= 1e-4
            || (bw - border_widths[3]).abs() >= 1e-4
        {
            return None;
        }
        let c = border_colors;
        let same_col = (c[0].r - c[1].r).abs() < 1e-4
            && (c[0].g - c[1].g).abs() < 1e-4
            && (c[0].b - c[1].b).abs() < 1e-4
            && (c[0].a - c[1].a).abs() < 1e-4
            && (c[1].r - c[2].r).abs() < 1e-4
            && (c[1].g - c[2].g).abs() < 1e-4
            && (c[1].b - c[2].b).abs() < 1e-4
            && (c[1].a - c[2].a).abs() < 1e-4
            && (c[2].r - c[3].r).abs() < 1e-4
            && (c[2].g - c[3].g).abs() < 1e-4
            && (c[2].b - c[3].b).abs() < 1e-4
            && (c[2].a - c[3].a).abs() < 1e-4;
        if same_col {
            Some((bw, c[0]))
        } else {
            None
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_surface_and_ring(
        &self,
        child_tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        surface_layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        let raw_bounds = surface_layout.bounds();
        let hovered_state = self
            .cfg
            .hover_state()
            .filter(|_| cursor.is_over(raw_bounds));
        let eff_opacity = hovered_state
            .and_then(|hs| hs.opacity)
            .map_or(self.cfg.opacity, |op| op.clamp(0.0, 1.0));
        if eff_opacity <= 0.001 {
            return;
        }
        let snap_for_outline_or_styled_border = self.cfg.outline.is_some()
            || hovered_state.is_some_and(|hs| {
                hs.outline_width.is_some() || hs.outline_style.is_some()
            })
            || matches!(
                self.cfg.border_style,
                BorderStyle::Dashed | BorderStyle::Dotted | BorderStyle::Double
            );
        let bounds = if snap_for_outline_or_styled_border {
            let x0 = raw_bounds.x.round();
            let y0 = raw_bounds.y.round();
            let x1 = (raw_bounds.x + raw_bounds.width).round();
            let y1 = (raw_bounds.y + raw_bounds.height).round();
            Rectangle {
                x: x0,
                y: y0,
                width: (x1 - x0).max(0.0),
                height: (y1 - y0).max(0.0),
            }
        } else {
            raw_bounds
        };
        if !bounds.width.is_finite()
            || !bounds.height.is_finite()
            || bounds.width <= 0.0
            || bounds.height <= 0.0
        {
            return;
        }

        let tr_opt = self.cfg.cold_transforms.as_ref();
        let zoom_opt = self.active_zoom();
        let has_transform = tr_opt.is_some_and(ColdTransforms::has_active_transform);
        let eff_bounds = match zoom_opt {
            Some(z) => Rectangle {
                x: bounds.x,
                y: bounds.y,
                width: (bounds.width * z).round(),
                height: (bounds.height * z).round(),
            },
            None => bounds,
        };

        let draw_with_zoom_and_effects = |r: &mut Renderer, vp: &Rectangle| {
            let _persp_guard = tr_opt
                .and_then(|tr| crate::transforms::perspective_ctx_for_container(tr, eff_bounds))
                .map(|ctx| crate::transforms::PerspectiveGuard::push(Some(ctx)));

            if let Some(z) = zoom_opt {
                if crate::transforms::draw_subtree_with_zoom(r, bounds, z, |zr, zvp| {
                    self.draw_surface_with_blend(
                        child_tree,
                        zr,
                        theme,
                        style,
                        surface_layout,
                        bounds,
                        cursor,
                        zvp,
                    );
                }) {
                    return;
                }
            }

            self.draw_surface_with_blend(
                child_tree,
                r,
                theme,
                style,
                surface_layout,
                bounds,
                cursor,
                vp,
            );
        };

        if has_transform {
            let tr = tr_opt.expect("checked");
            if crate::transforms::draw_subtree_with_transform(
                renderer,
                eff_bounds,
                tr,
                self.cfg.transform_arbitrary(),
                viewport,
                draw_with_zoom_and_effects,
            ) {
                return;
            }
        }

        draw_with_zoom_and_effects(renderer, viewport);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_with_blend(
        &self,
        child_tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        surface_layout: Layout<'_>,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        let mix_blend = self
            .cfg
            .cold_effects
            .as_ref()
            .and_then(ColdEffects::mix_blend_mode)
            .filter(|&m| m != MixBlendMode::Normal);

        if let Some(mode) = mix_blend {
            if crate::effects::draw_with_mix_blend(renderer, bounds, mode, viewport, |r, vp| {
                self.draw_surface_layered(
                    child_tree,
                    r,
                    theme,
                    style,
                    surface_layout,
                    bounds,
                    cursor,
                    vp,
                );
            }) {
                return;
            }
        }

        self.draw_surface_layered(
            child_tree,
            renderer,
            theme,
            style,
            surface_layout,
            bounds,
            cursor,
            viewport,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_layered(
        &self,
        child_tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        surface_layout: Layout<'_>,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        let hovered_state = self
            .cfg
            .hover_state()
            .filter(|_| cursor.is_over(bounds));
        let eff_opacity = hovered_state
            .and_then(|hs| hs.opacity)
            .map_or(self.cfg.opacity, |op| op.clamp(0.0, 1.0));
        // CSS `opacity: 0` hides the entire subtree on ALL backends (both `tiny-skia` and `wgpu`)
        // without allocating an offscreen surface.
        if eff_opacity <= 1e-4 {
            return;
        }
        let eff_border_radius = hovered_state
            .map_or(self.cfg.border_radius, |hs| hs.resolve_border_radius(self.cfg.border_radius));
        let eff_border_widths = hovered_state
            .map_or(self.cfg.border_widths, |hs| hs.resolve_border_widths(self.cfg.border_widths));
        let has_mask = self
            .cfg
            .cold_effects
            .as_ref()
            .is_some_and(ColdEffects::has_active_mask);
        let has_element_filter = self
            .cfg
            .cold_filters
            .as_ref()
            .is_some_and(ColdFilters::has_active_element_filter);
        let needs_subtree_layer = eff_opacity < 0.999 || has_mask || has_element_filter;

        // If this element has BOTH a backdrop-filter AND an offscreen subtree layer (opacity/mask/filter),
        // flush the active backdrop BEFORE swapping to the offscreen subtree renderer.
        #[cfg(feature = "tiny-skia")]
        let flushed_backdrop = {
            let has_backdrop_filter = self
                .cfg
                .cold_filters
                .as_ref()
                .is_some_and(ColdFilters::has_active_backdrop_filter);
            if has_backdrop_filter && needs_subtree_layer && crate::effects::has_active_backdrop() {
                crate::effects::flush_active_backdrop(renderer)
            } else {
                false
            }
        };
        #[cfg(not(feature = "tiny-skia"))]
        let flushed_backdrop = false;

        if has_element_filter {
            let filters = self.cfg.cold_filters.as_ref().expect("checked");
            let current_color = hovered_state
                .and_then(|hs| hs.text_color)
                .map(crate::to_iced_color)
                .or(self.cfg.text_color)
                .unwrap_or(style.text_color);
            if crate::filters::draw_subtree_with_filters(
                renderer,
                bounds,
                eff_border_widths,
                eff_border_radius,
                self.cfg.user_pad,
                current_color,
                eff_opacity,
                self.cfg.cold_effects.as_ref(),
                filters,
                viewport,
                |r, vp| {
                    self.draw_surface_maybe_backdrop(
                        child_tree,
                        r,
                        theme,
                        style,
                        surface_layout,
                        bounds,
                        cursor,
                        vp,
                        1.0,
                        flushed_backdrop,
                    );
                },
            ) {
                return;
            }
        } else if needs_subtree_layer
            && crate::effects::draw_subtree_with_opacity_and_mask(
                renderer,
                bounds,
                eff_border_widths,
                eff_border_radius,
                self.cfg.user_pad,
                eff_opacity,
                self.cfg.cold_effects.as_ref(),
                viewport,
                |r, vp| {
                    self.draw_surface_maybe_backdrop(
                        child_tree,
                        r,
                        theme,
                        style,
                        surface_layout,
                        bounds,
                        cursor,
                        vp,
                        1.0,
                        flushed_backdrop,
                    );
                },
            )
        {
            return;
        }

        let fallback_opacity = if needs_subtree_layer {
            eff_opacity
        } else {
            1.0
        };
        self.draw_surface_maybe_backdrop(
            child_tree,
            renderer,
            theme,
            style,
            surface_layout,
            bounds,
            cursor,
            viewport,
            fallback_opacity,
            flushed_backdrop,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_maybe_backdrop(
        &self,
        child_tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        surface_layout: Layout<'_>,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        fallback_opacity: f32,
        flushed_backdrop: bool,
    ) where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        let starts_backdrop =
            (!crate::effects::has_active_backdrop() && subtree_needs_backdrop(child_tree))
                || (self.cfg.meta.isolated && subtree_needs_mix_blend(child_tree));

        if starts_backdrop {
            let clip_radii = if self.cfg.clip_rounded {
                Some(clamp_radii_to_clip_stack(bounds, self.cfg.border_radius))
            } else {
                None
            };
            if crate::effects::run_backdrop_group_clipped(
                renderer,
                bounds,
                clip_radii,
                viewport,
                |r, vp| {
                    self.draw_surface_raw(
                        child_tree,
                        r,
                        theme,
                        style,
                        surface_layout,
                        bounds,
                        cursor,
                        vp,
                        fallback_opacity,
                        flushed_backdrop,
                    );
                },
            ) {
                return;
            }
        }

        self.draw_surface_raw(
            child_tree,
            renderer,
            theme,
            style,
            surface_layout,
            bounds,
            cursor,
            viewport,
            fallback_opacity,
            flushed_backdrop,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_raw(
        &self,
        child_tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        surface_layout: Layout<'_>,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        fallback_opacity: f32,
        flushed_backdrop: bool,
    ) where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        let hovered_state = self
            .cfg
            .hover_state()
            .filter(|_| cursor.is_over(bounds));
        let resolved_text_color = hovered_state
            .and_then(|hs| hs.text_color)
            .map(crate::to_iced_color)
            .or(self.cfg.text_color)
            .unwrap_or(style.text_color);
        let child_style = renderer::Style {
            text_color: scale_color_alpha(resolved_text_color, fallback_opacity),
        };
        let content_layout = surface_layout.children().next().unwrap();
        let has_active_backdrop = self
            .cfg
            .cold_filters
            .as_ref()
            .is_some_and(ColdFilters::has_active_backdrop_filter);
        // Snap backdrop-filter surfaces to Blink integer pixel bounds (`ToPixelSnappedRect`)
        // so the filtered backdrop image, translucent surface quad, and 1px borders align 1:1.
        let bounds = if has_active_backdrop {
            let sx = bounds.x.round();
            let sy = bounds.y.round();
            let sw = ((bounds.x + bounds.width).round() - sx).max(0.0);
            let sh = ((bounds.y + bounds.height).round() - sy).max(0.0);
            Rectangle {
                x: sx,
                y: sy,
                width: sw,
                height: sh,
            }
        } else {
            bounds
        };
        let raw_radius = hovered_state
            .map_or(self.cfg.border_radius, |hs| hs.resolve_border_radius(self.cfg.border_radius));
        let eff_radius = clamp_radii_to_clip_stack(bounds, raw_radius);

        // Real frosted-glass `backdrop-filter` painted BEFORE the element's own surface & children.
        // Emit the backdrop-filter image in the current layer and push a dedicated foreground layer
        // for the element's own translucent background quad, shadows, borders, and children so:
        // 1. Quads never paint under the backdrop image within the same tiny-skia layer.
        // 2. The static backdrop pixmap stays immutable (100% STATIC_BACKDROP_CACHE hit + tight
        //    per-card damage rects on interactive toggles!).
        if has_active_backdrop {
            let filters = self.cfg.cold_filters.as_ref().expect("checked");
            crate::filters::draw_backdrop_filter(
                renderer,
                bounds,
                eff_radius,
                filters,
                !flushed_backdrop,
            );
            renderer.with_layer(*viewport, |renderer| {
                self.draw_surface_raw_body(
                    child_tree,
                    renderer,
                    theme,
                    &child_style,
                    resolved_text_color,
                    hovered_state,
                    content_layout,
                    bounds,
                    raw_radius,
                    eff_radius,
                    cursor,
                    viewport,
                    fallback_opacity,
                );
            });
        } else {
            self.draw_surface_raw_body(
                child_tree,
                renderer,
                theme,
                &child_style,
                resolved_text_color,
                hovered_state,
                content_layout,
                bounds,
                raw_radius,
                eff_radius,
                cursor,
                viewport,
                fallback_opacity,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_raw_body(
        &self,
        child_tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        child_style: &renderer::Style,
        resolved_text_color: Color,
        hovered_state: Option<&iss_core::StateStyle>,
        content_layout: Layout<'_>,
        bounds: Rectangle,
        raw_radius: [f32; 4],
        eff_radius: [f32; 4],
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        fallback_opacity: f32,
    ) where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        let child_style = *child_style;
        let eff_border_widths = hovered_state
            .map_or(self.cfg.border_widths, |hs| hs.resolve_border_widths(self.cfg.border_widths));
        let [bt, br, bb, bl] = eff_border_widths;
        let inner_bounds = Rectangle {
            x: bounds.x + bl,
            y: bounds.y + bt,
            width: (bounds.width - bl - br).max(0.0),
            height: (bounds.height - bt - bb).max(0.0),
        };
        let inner_radius = [
            (eff_radius[0] - bt.max(bl)).max(0.0),
            (eff_radius[1] - bt.max(br)).max(0.0),
            (eff_radius[2] - bb.max(br)).max(0.0),
            (eff_radius[3] - bb.max(bl)).max(0.0),
        ];

        // Custom / colored / multi-layer outer box shadows via `effects.rs`.
        let eff_shadow_preset = hovered_state
            .and_then(|hs| hs.shadow)
            .or(self.cfg.shadow_preset);
        let custom_outer = crate::effects::needs_custom_outer_shadow(
            eff_shadow_preset,
            self.cfg.cold_effects.as_ref(),
        );
        if custom_outer {
            if let Some(preset) = eff_shadow_preset {
                let layers = crate::effects::resolve_outer_shadow_layers(
                    preset,
                    self.cfg.cold_effects.as_ref(),
                    resolved_text_color,
                    fallback_opacity,
                );
                crate::effects::draw_outer_shadows(renderer, bounds, eff_radius, &layers);
            }
        }
        let quad_shadow = if custom_outer {
            Shadow::default()
        } else if let Some(hs_sh) = hovered_state.and_then(|hs| hs.shadow) {
            crate::to_iced_shadow(hs_sh, Some(fallback_opacity))
        } else {
            Shadow {
                color: scale_color_alpha(self.cfg.shadow.color, fallback_opacity),
                ..self.cfg.shadow
            }
        };
        let has_shadow = quad_shadow.color.a > 0.0;
        let bg_color = hovered_state
            .and_then(|hs| hs.bg)
            .map(crate::to_iced_color)
            .or(self.cfg.background)
            .map(|c| scale_color_alpha(c, fallback_opacity));
        let border_colors = match hovered_state.and_then(|hs| hs.border_color) {
            Some(hc) => [scale_color_alpha(crate::to_iced_color(hc), fallback_opacity); 4],
            None => {
                if self.cfg.border_widths.iter().any(|&w| w > 0.0) {
                    self.cfg
                        .border_colors
                        .map(|c| scale_color_alpha(c, fallback_opacity))
                } else if eff_border_widths.iter().any(|&w| w > 0.0) {
                    [scale_color_alpha(crate::to_iced_color(DEFAULT_BORDER_COLOR), fallback_opacity); 4]
                } else {
                    [Color::TRANSPARENT; 4]
                }
            }
        };
        let bg_blend = self
            .cfg
            .cold_effects
            .as_ref()
            .and_then(ColdEffects::bg_blend_mode);

        let eff_ring_width = hovered_state
            .and_then(|hs| hs.ring_width)
            .unwrap_or(self.cfg.ring_width);
        let eff_ring_color = hovered_state
            .and_then(|hs| hs.ring_color)
            .map(crate::to_iced_color)
            .unwrap_or_else(|| {
                if self.cfg.ring_width > 0.0 {
                    self.cfg.ring_color
                } else {
                    crate::to_iced_color(DEFAULT_RING_COLOR)
                }
            });

        let inset_layers = self
            .cfg
            .cold_effects
            .as_ref()
            .map(|ef| {
                crate::effects::resolve_inset_shadow_layers(ef, resolved_text_color, fallback_opacity)
            })
            .unwrap_or_default();
        let effective_inset_ring_color = self
            .cfg
            .inset_ring_color
            .unwrap_or(resolved_text_color);
        let has_inset_ring_or_shadow = !inset_layers.is_empty()
            || (self.cfg.inset_ring_width > 0.0 && effective_inset_ring_color.a > 0.0)
            || (self.cfg.ring_inset && eff_ring_width > 0.0 && eff_ring_color.a > 0.0);

        let draw_inset_effects = |renderer: &mut Renderer| {
            if !inset_layers.is_empty() {
                crate::effects::draw_inset_shadows(renderer, inner_bounds, inner_radius, &inset_layers);
            }
            if self.cfg.inset_ring_width > 0.0 && effective_inset_ring_color.a > 0.0 {
                let col = scale_color_alpha(effective_inset_ring_color, fallback_opacity);
                crate::effects::draw_inset_ring(
                    renderer,
                    inner_bounds,
                    inner_radius,
                    self.cfg.inset_ring_width,
                    col,
                );
            }
            if self.cfg.ring_inset && eff_ring_width > 0.0 {
                let col = scale_color_alpha(eff_ring_color, fallback_opacity);
                crate::effects::draw_inset_ring(
                    renderer,
                    inner_bounds,
                    inner_radius,
                    eff_ring_width,
                    col,
                );
            }
        };

        let draw_content = |renderer: &mut Renderer, vp: &Rectangle| {
            let _child_r = if has_active_rounded_clip() {
                Some(ChildClampRadiusGuard::set_for_bounds(content_layout.bounds()))
            } else {
                None
            };
            self.content.as_widget().draw(
                child_tree,
                renderer,
                theme,
                &child_style,
                content_layout,
                cursor,
                vp,
            );
        };

        let has_custom_bg = self.cfg.cold_bg.is_some();

        if !self.cfg.clip_rounded && !(self.cfg.clip_x || self.cfg.clip_y) {
            if !has_custom_bg && !has_inset_ring_or_shadow {
                if let Some((bw, _)) =
                    self.has_uniform_solid_border_eff(eff_border_widths, border_colors)
                {
                    let bcol = border_colors[0];
                    if bg_color.is_some() || (bw > 0.0 && bcol.a > 0.0) || has_shadow {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds,
                                border: Border {
                                    color: bcol,
                                    width: bw,
                                    radius: corners_to_radius(eff_radius),
                                },
                                shadow: quad_shadow,
                                snap: false,
                            },
                            bg_color
                                .map(Background::Color)
                                .unwrap_or(Background::Color(Color::TRANSPARENT)),
                        );
                    }
                    draw_content(renderer, viewport);
                } else {
                    if bg_color.is_some() || has_shadow {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds,
                                border: Border {
                                    color: Color::TRANSPARENT,
                                    width: 0.0,
                                    radius: corners_to_radius(eff_radius),
                                },
                                shadow: quad_shadow,
                                snap: false,
                            },
                            bg_color
                                .map(Background::Color)
                                .unwrap_or(Background::Color(Color::TRANSPARENT)),
                        );
                    }
                    draw_content(renderer, viewport);
                    crate::borders::draw_borders(
                        renderer,
                        bounds,
                        eff_border_widths,
                        border_colors,
                        eff_radius,
                        self.cfg.border_style,
                        viewport,
                    );
                }
            } else {
                if has_custom_bg {
                    crate::backgrounds::draw_background(
                        renderer,
                        bounds,
                        eff_border_widths,
                        self.cfg.user_pad,
                        eff_radius,
                        bg_color,
                        quad_shadow,
                        self.cfg.cold_bg.as_ref(),
                        bg_blend,
                        fallback_opacity,
                    );
                } else if bg_color.is_some() || has_shadow {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds,
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: corners_to_radius(eff_radius),
                            },
                            shadow: quad_shadow,
                            snap: false,
                        },
                        bg_color
                            .map(Background::Color)
                            .unwrap_or(Background::Color(Color::TRANSPARENT)),
                    );
                }
                draw_inset_effects(renderer);
                let skip_layer_for_backdrop =
                    crate::effects::has_active_backdrop() && subtree_needs_backdrop(child_tree);
                #[cfg(feature = "tiny-skia")]
                if has_custom_bg && skip_layer_for_backdrop {
                    crate::effects::flush_active_backdrop(renderer);
                }
                // `iced_tiny_skia` paints all quads in a layer before images. Because custom
                // backgrounds (gradients/images) and inset shadows/rings emit raster images,
                // children must render in a new layer so child quads (backgrounds, outlines,
                // text underlines) paint above the parent's background/inset-shadow image.
                if (has_custom_bg || has_inset_ring_or_shadow) && !skip_layer_for_backdrop {
                    renderer.with_layer(*viewport, |renderer| {
                        draw_content(renderer, viewport);
                    });
                } else {
                    draw_content(renderer, viewport);
                }
                crate::borders::draw_borders(
                    renderer,
                    bounds,
                    eff_border_widths,
                    border_colors,
                    eff_radius,
                    self.cfg.border_style,
                    viewport,
                );
            }
        } else {
            // Clipped / rounded-clipped / scrollable path:
            if has_custom_bg {
                crate::backgrounds::draw_background(
                    renderer,
                    bounds,
                    eff_border_widths,
                    self.cfg.user_pad,
                    eff_radius,
                    bg_color,
                    quad_shadow,
                    self.cfg.cold_bg.as_ref(),
                    bg_blend,
                    fallback_opacity,
                );
            } else if bg_color.is_some() || has_shadow {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: corners_to_radius(eff_radius),
                        },
                        shadow: quad_shadow,
                        snap: false,
                    },
                    bg_color
                        .map(Background::Color)
                        .unwrap_or(Background::Color(Color::TRANSPARENT)),
                );
            }

            draw_inset_effects(renderer);

            let skip_layer_for_backdrop =
                crate::effects::has_active_backdrop() && subtree_needs_backdrop(child_tree);
            // Flush custom background images onto the active backdrop before drawing child quads so
            // `iced_tiny_skia` does not paint child quads underneath the background image.
            #[cfg(feature = "tiny-skia")]
            if has_custom_bg && skip_layer_for_backdrop {
                crate::effects::flush_active_backdrop(renderer);
            }
            if self.cfg.clip_rounded {
                if let Some(clip_bounds) = inner_bounds.intersection(viewport) {
                    let _guard = RoundedClipGuard::push(RoundedClipRect {
                        bounds: inner_bounds,
                        radius: inner_radius,
                    });
                    if skip_layer_for_backdrop {
                        draw_content(renderer, &clip_bounds);
                    } else if !crate::effects::draw_subtree_rounded_clip(
                        renderer,
                        inner_bounds,
                        inner_radius,
                        clip_bounds,
                        |r, vp| draw_content(r, vp),
                    ) {
                        renderer.with_layer(clip_bounds, |renderer| {
                            draw_content(renderer, &clip_bounds);
                        });
                    }
                }
            } else if self.cfg.clip_x || self.cfg.clip_y {
                if let Some(clip_bounds) = self.axis_clip_bounds(inner_bounds, viewport) {
                    if skip_layer_for_backdrop {
                        draw_content(renderer, &clip_bounds);
                    } else {
                        renderer.with_layer(clip_bounds, |renderer| {
                            draw_content(renderer, &clip_bounds);
                        });
                    }
                }
            } else if (has_custom_bg || has_inset_ring_or_shadow) && !skip_layer_for_backdrop {
                renderer.with_layer(*viewport, |renderer| {
                    draw_content(renderer, viewport);
                });
            } else {
                draw_content(renderer, viewport);
            }

            crate::borders::draw_borders(
                renderer,
                bounds,
                eff_border_widths,
                border_colors,
                eff_radius,
                self.cfg.border_style,
                viewport,
            );
        }

        // CSS outline (`outline-*` + `outline-offset-*`) drawn outside border box with zero layout shift
        let eff_outline = {
            let resolve_ocol = |oc: OutlineColor| match oc {
                OutlineColor::Color(c) => crate::to_iced_color(c),
                OutlineColor::Current | OutlineColor::Inherit => {
                    resolved_text_color
                }
            };
            match (self.cfg.outline, hovered_state) {
                (Some((bw, bs, bc, bo)), Some(hs)) => {
                    let ow = hs.outline_width.unwrap_or(bw);
                    let os = hs.outline_style.unwrap_or(bs);
                    let oc = hs.outline_color.map_or(bc, resolve_ocol);
                    let oo = hs.outline_offset.unwrap_or(bo);
                    (ow > 0.0 && os != OutlineStyle::None).then_some((ow, os, oc, oo))
                }
                (Some(base), None) => Some(base),
                (None, Some(hs)) => {
                    let os = hs.outline_style.unwrap_or(OutlineStyle::Solid);
                    let ow = hs
                        .outline_width
                        .unwrap_or(if hs.outline_style.is_some() { 1.0 } else { 0.0 });
                    if ow > 0.0 && os != OutlineStyle::None {
                        let oc = hs.outline_color.map_or(resolved_text_color, resolve_ocol);
                        let oo = hs.outline_offset.unwrap_or(0.0);
                        Some((ow, os, oc, oo))
                    } else {
                        None
                    }
                }
                (None, None) => None,
            }
        };
        if let Some((ow, ostyle, ocol, ooffset)) = eff_outline {
            crate::borders::draw_outline(
                renderer,
                bounds,
                raw_radius,
                ow,
                ostyle,
                scale_color_alpha(ocol, fallback_opacity),
                ooffset,
                viewport,
            );
        }

        // Outer ring (`ring-*` when not `ring-inset`) drawn outside border box with zero layout shift
        if !self.cfg.ring_inset && eff_ring_width > 0.0 && eff_ring_color.a > 0.0 {
            let expanded = bounds.expand(eff_ring_width);
            let max_r = (bounds.width.min(bounds.height) * 0.5).max(0.0);
            let outer_r = raw_radius.map(|r| {
                let eff = r.min(max_r);
                if eff > 0.0 {
                    eff + eff_ring_width
                } else {
                    0.0
                }
            });
            renderer.fill_quad(
                renderer::Quad {
                    bounds: expanded,
                    border: Border {
                        color: scale_color_alpha(eff_ring_color, fallback_opacity),
                        width: eff_ring_width,
                        radius: corners_to_radius(outer_r),
                    },
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Color(Color::TRANSPARENT),
            );
        }
    }
}
