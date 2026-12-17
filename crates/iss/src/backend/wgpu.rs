//! `wgpu` implementation of the sealed [`CompositorBackend`] trait.

#![deny(
    clippy::wildcard_enum_match_arm,
    unreachable_patterns,
    unused_variables,
    dead_code
)]

use std::sync::Arc;

use iced::advanced::image::{self as adv_image, Renderer as _};
use iced::advanced::renderer;
use iced::advanced::Renderer as CoreRenderer;
use iced::border::Border;
use iced::{Background, Color, Rectangle, Shadow};
use iced_graphics::text::{Raw as RawText, Renderer as GTextRenderer};
use iss_core::values::{CompositorHint, FilterChain, ResolvedClipGeometry};
use iss_core::{MixBlendMode, ResolvedCorners};

use crate::backend::clip_mask::ActiveClipGuard;
use crate::backend::{
    paint_divider_quad, paint_outer_ring_quad, sealed, CompositorBackend, SubtreeDrawer, WgpuTarget,
};
use crate::decorators::corners_to_radius;
use crate::frame_context::FrameContext;
use crate::gpu::GpuBackdropClipGuard;
use crate::paint_plan::{
    BackgroundPaintOp, BorderPaintOp, BoxShadowPaintOp, ChildSlot, LayerClipSpec, LayerRole,
    SvgPaintOp, TextPaintOp,
};

struct WgpuClipEntry {
    _bclip: GpuBackdropClipGuard,
    _aclips: Option<ActiveClipGuard>,
}

struct WgpuLayerEntry {
    _bclip: Option<GpuBackdropClipGuard>,
    _aclips: Option<ActiveClipGuard>,
    pushed_layer: bool,
}

/// Concrete `wgpu` DisplayList player executing [`crate::paint_plan::PaintPlan`].
pub(crate) struct WgpuBackend<'a> {
    target: WgpuTarget<'a>,
    clip_stack: Vec<WgpuClipEntry>,
    layer_stack: Vec<WgpuLayerEntry>,
    last_backdrop_emitted: bool,
}

impl<'a> WgpuBackend<'a> {
    #[inline]
    pub(crate) fn new(target: WgpuTarget<'a>) -> Self {
        Self {
            target,
            clip_stack: Vec::new(),
            layer_stack: Vec::new(),
            last_backdrop_emitted: false,
        }
    }
}

impl sealed::Sealed for WgpuBackend<'_> {}

impl CompositorBackend for WgpuBackend<'_> {
    fn push_clip(&mut self, bounds: Rectangle, shape: &ResolvedClipGeometry, _ctx: &FrameContext) {
        let bclip = GpuBackdropClipGuard::push(bounds);
        let aclips = (!shape.is_none()).then(|| ActiveClipGuard::push(bounds, shape.clone()));
        self.target.as_wgpu_mut().start_layer(bounds);
        self.clip_stack.push(WgpuClipEntry {
            _bclip: bclip,
            _aclips: aclips,
        });
    }

    fn pop_clip(&mut self, _ctx: &FrameContext) {
        if self.clip_stack.pop().is_some() {
            self.target.as_wgpu_mut().end_layer();
        }
    }

    fn push_layer(
        &mut self,
        _border_box: Rectangle,
        ink_bounds: Rectangle,
        _opacity: f32,
        _blend: MixBlendMode,
        _filters: &FilterChain,
        clip_path: Option<&LayerClipSpec>,
        _isolate: bool,
        _hint: CompositorHint,
        _cache_key: Option<u64>,
        role: LayerRole,
        _ctx: &FrameContext,
    ) {
        let should_push = match role {
            LayerRole::Standard => true,
            LayerRole::BackdropForeground { flush_on_pop: _ } => {
                core::mem::take(&mut self.last_backdrop_emitted)
            }
            LayerRole::AboveCustomBg {
                skip_for_backdrop: _,
                flush_backdrop_first: _,
            } => true,
        };
        if should_push {
            let bclip = GpuBackdropClipGuard::push(ink_bounds);
            let aclips = clip_path
                .filter(|cp| !cp.shape.is_none())
                .map(|cp| ActiveClipGuard::push(cp.ref_box, cp.shape.clone()));
            self.target.as_wgpu_mut().start_layer(ink_bounds);
            self.layer_stack.push(WgpuLayerEntry {
                _bclip: Some(bclip),
                _aclips: aclips,
                pushed_layer: true,
            });
        } else {
            self.layer_stack.push(WgpuLayerEntry {
                _bclip: None,
                _aclips: None,
                pushed_layer: false,
            });
        }
    }

    fn pop_layer(&mut self, _ctx: &FrameContext) {
        if let Some(entry) = self.layer_stack.pop()
            && entry.pushed_layer {
                self.target.as_wgpu_mut().end_layer();
            }
    }

    fn draw_backdrop(
        &mut self,
        bounds: Rectangle,
        eff_radius: ResolvedCorners,
        filters: &FilterChain,
        opacity: f32,
        flush_before_read: bool,
        parent_rounded_clip: Option<(Rectangle, ResolvedCorners)>,
        _ctx: &FrameContext,
    ) {
        self.last_backdrop_emitted = crate::filters::draw_backdrop_filter_with_parent_clip(
            self.target.as_wgpu_mut(),
            bounds,
            eff_radius,
            filters,
            opacity,
            flush_before_read,
            parent_rounded_clip,
        );
    }

    fn draw_background(
        &mut self,
        op: &BackgroundPaintOp,
        drawer: &mut dyn SubtreeDrawer,
        _ctx: &FrameContext,
    ) {
        match op {
            BackgroundPaintOp::Solid {
                bounds,
                color,
                radius,
                shadow,
                snap,
            } => {
                self.target.as_wgpu_mut().fill_quad(
                    renderer::Quad {
                        bounds: *bounds,
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: corners_to_radius(*radius),
                        },
                        shadow: *shadow,
                        snap: *snap,
                    },
                    Background::Color(*color),
                );
            }
            BackgroundPaintOp::OuterRing {
                bounds,
                width,
                color,
                outer_radius,
                opaque_solid_fill,
                uniform_solid_border,
            } => {
                paint_outer_ring_quad(
                    self.target.as_wgpu_mut(),
                    *bounds,
                    *width,
                    *color,
                    *outer_radius,
                    *opaque_solid_fill,
                    *uniform_solid_border,
                );
            }
            BackgroundPaintOp::InsetRing {
                bounds,
                width,
                color,
                radius,
            } => {
                crate::effects::draw_inset_ring(
                    self.target.as_wgpu_mut(),
                    *bounds,
                    *radius,
                    *width,
                    *color,
                );
            }
            BackgroundPaintOp::CustomSlot(slot) => {
                self.target.invoke_slot(*slot, drawer);
            }
        }
    }

    fn draw_box_shadow(
        &mut self,
        op: &BoxShadowPaintOp,
        drawer: &mut dyn SubtreeDrawer,
        _ctx: &FrameContext,
    ) {
        match op {
            BoxShadowPaintOp::OuterSlot(slot) | BoxShadowPaintOp::InsetSlot(slot) => {
                self.target.invoke_slot(*slot, drawer);
            }
        }
    }

    fn draw_border(
        &mut self,
        op: &BorderPaintOp,
        drawer: &mut dyn SubtreeDrawer,
        _ctx: &FrameContext,
    ) {
        match op {
            BorderPaintOp::UniformSolid {
                bounds,
                width,
                color,
                radius,
            } => {
                self.target.as_wgpu_mut().fill_quad(
                    renderer::Quad {
                        bounds: *bounds,
                        border: Border {
                            color: *color,
                            width: *width,
                            radius: corners_to_radius(*radius),
                        },
                        shadow: Shadow::default(),
                        snap: true,
                    },
                    Background::Color(Color::TRANSPARENT),
                );
            }
            BorderPaintOp::StyledSlot(slot) => {
                self.target.invoke_slot(*slot, drawer);
            }
            BorderPaintOp::Divider {
                from,
                to,
                width,
                color,
                style,
            } => {
                paint_divider_quad(self.target.as_wgpu_mut(), *from, *to, *width, *color, *style);
            }
        }
    }

    fn draw_text(&mut self, op: &TextPaintOp, ctx: &FrameContext) {
        match op {
            TextPaintOp::RawBuffer {
                buffer,
                position,
                color,
                clip_bounds,
            } => {
                ctx.pin_text_buffer(buffer);
                GTextRenderer::fill_raw(
                    self.target.as_wgpu_mut(),
                    RawText {
                        buffer: Arc::downgrade(buffer),
                        position: *position,
                        color: *color,
                        clip_bounds: *clip_bounds,
                    },
                );
            }
        }
    }

    fn draw_svg(&mut self, op: &SvgPaintOp, _ctx: &FrameContext) {
        match op {
            SvgPaintOp::RasterImage {
                handle,
                bounds,
                clip_bounds,
                opacity,
                linear_filter,
            } => {
                self.target.as_wgpu_mut().draw_image(
                    adv_image::Image {
                        handle: handle.clone(),
                        filter_method: if *linear_filter {
                            adv_image::FilterMethod::Linear
                        } else {
                            adv_image::FilterMethod::Nearest
                        },
                        rotation: iced::Radians(0.0),
                        opacity: *opacity,
                        snap: true,
                        border_radius: iced::border::Radius::default(),
                    },
                    *bounds,
                    *clip_bounds,
                );
            }
            SvgPaintOp::RasterRgba {
                cache_key,
                rgba,
                width_px,
                height_px,
                bounds,
                clip_bounds,
                opacity,
                linear_filter,
            } => {
                if *opacity <= 0.0
                    || *width_px == 0
                    || *height_px == 0
                    || !bounds.width.is_finite()
                    || !bounds.height.is_finite()
                    || bounds.width <= 0.0
                    || bounds.height <= 0.0
                {
                    return;
                }
                let Some(draw_bounds) = bounds.intersection(clip_bounds) else {
                    return;
                };
                if draw_bounds.width <= 0.0 || draw_bounds.height <= 0.0 {
                    return;
                }
                let needs_crop = draw_bounds.x > bounds.x + 0.1
                    || draw_bounds.y > bounds.y + 0.1
                    || draw_bounds.x + draw_bounds.width < bounds.x + bounds.width - 0.1
                    || draw_bounds.y + draw_bounds.height < bounds.y + bounds.height - 0.1;
                let uv_crop = if needs_crop {
                    let u0 = ((draw_bounds.x - bounds.x) / bounds.width).clamp(0.0, 1.0);
                    let v0 = ((draw_bounds.y - bounds.y) / bounds.height).clamp(0.0, 1.0);
                    let u1 = (((draw_bounds.x + draw_bounds.width) - bounds.x) / bounds.width)
                        .clamp(u0, 1.0);
                    let v1 = (((draw_bounds.y + draw_bounds.height) - bounds.y) / bounds.height)
                        .clamp(v0, 1.0);
                    if u1 <= u0 || v1 <= v0 {
                        return;
                    }
                    Some([u0, v0, u1, v1])
                } else {
                    None
                };
                let pixel_source = if *cache_key != 0 {
                    crate::gpu::get_or_upload_gpu_svg_texture(
                        *cache_key,
                        *width_px,
                        *height_px,
                        rgba,
                    )
                    .map(crate::gpu::GpuPixelSource::GpuTexture)
                    .unwrap_or_else(|| crate::gpu::GpuPixelSource::cpu_rgba(Arc::clone(rgba)))
                } else {
                    crate::gpu::GpuPixelSource::cpu_rgba(Arc::clone(rgba))
                };
                let prim = crate::gpu::IssGpuPrimitive::blit_rgba(
                    pixel_source,
                    *width_px,
                    *height_px,
                    ResolvedCorners::ZERO,
                    *opacity,
                    false,
                    !*linear_filter,
                )
                .with_uv_crop(uv_crop);
                crate::gpu::draw_gpu_primitive(self.target.as_wgpu_mut(), draw_bounds, prim);
            }
        }
    }

    fn draw_child(&mut self, slot: ChildSlot, drawer: &mut dyn SubtreeDrawer, _ctx: &FrameContext) {
        self.target.invoke_slot(slot, drawer);
    }
}
