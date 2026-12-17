//! `tiny-skia` implementation of the sealed [`CompositorBackend`] trait (native CPU + `wasm32`).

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
    paint_divider_quad, paint_outer_ring_quad, sealed, CompositorBackend, SkiaTarget, SubtreeDrawer,
};
use crate::decorators::corners_to_radius;
use crate::effects::SkiaBackdropClipGuard;
use crate::frame_context::FrameContext;
use crate::paint_plan::{
    BackgroundPaintOp, BorderPaintOp, BoxShadowPaintOp, ChildSlot, LayerClipSpec, LayerRole,
    SvgPaintOp, TextPaintOp,
};

struct SkiaClipEntry {
    _bclip: SkiaBackdropClipGuard,
    _aclips: Option<ActiveClipGuard>,
}

struct SkiaLayerEntry {
    _bclip: Option<SkiaBackdropClipGuard>,
    _aclips: Option<ActiveClipGuard>,
    pushed_layer: bool,
    flush_backdrop_on_pop: bool,
}

/// Concrete `tiny-skia` DisplayList player executing [`crate::paint_plan::PaintPlan`].
pub(crate) struct SkiaBackend<'a> {
    target: SkiaTarget<'a>,
    clip_stack: Vec<SkiaClipEntry>,
    layer_stack: Vec<SkiaLayerEntry>,
    last_backdrop_emitted: bool,
}

impl<'a> SkiaBackend<'a> {
    #[inline]
    pub(crate) fn new(target: SkiaTarget<'a>) -> Self {
        Self {
            target,
            clip_stack: Vec::new(),
            layer_stack: Vec::new(),
            last_backdrop_emitted: false,
        }
    }
}

impl sealed::Sealed for SkiaBackend<'_> {}

impl CompositorBackend for SkiaBackend<'_> {
    fn push_clip(&mut self, bounds: Rectangle, shape: &ResolvedClipGeometry, _ctx: &FrameContext) {
        let bclip = SkiaBackdropClipGuard::push(bounds);
        let aclips = (!shape.is_none()).then(|| ActiveClipGuard::push(bounds, shape.clone()));
        self.target.as_skia_mut().start_layer(bounds);
        self.clip_stack.push(SkiaClipEntry {
            _bclip: bclip,
            _aclips: aclips,
        });
    }

    fn pop_clip(&mut self, _ctx: &FrameContext) {
        if self.clip_stack.pop().is_some() {
            self.target.as_skia_mut().end_layer();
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
        let (bclip, pushed_layer, flush_backdrop_on_pop) = match role {
            LayerRole::Standard => {
                let bclip = SkiaBackdropClipGuard::push(ink_bounds);
                self.target.as_skia_mut().start_layer(ink_bounds);
                (Some(bclip), true, false)
            }
            LayerRole::BackdropForeground { flush_on_pop } => {
                if core::mem::take(&mut self.last_backdrop_emitted) {
                    let bclip = SkiaBackdropClipGuard::push(ink_bounds);
                    self.target.as_skia_mut().start_layer(ink_bounds);
                    (Some(bclip), true, flush_on_pop)
                } else {
                    (None, false, false)
                }
            }
            LayerRole::AboveCustomBg {
                skip_for_backdrop,
                flush_backdrop_first,
            } => {
                if skip_for_backdrop {
                    if flush_backdrop_first {
                        crate::effects::flush_active_backdrop(self.target.as_skia_mut());
                    }
                    (None, false, false)
                } else {
                    let bclip = SkiaBackdropClipGuard::push(ink_bounds);
                    self.target.as_skia_mut().start_layer(ink_bounds);
                    (Some(bclip), true, false)
                }
            }
        };
        let aclips = if pushed_layer {
            clip_path
                .filter(|cp| !cp.shape.is_none())
                .map(|cp| ActiveClipGuard::push(cp.ref_box, cp.shape.clone()))
        } else {
            None
        };
        self.layer_stack.push(SkiaLayerEntry {
            _bclip: bclip,
            _aclips: aclips,
            pushed_layer,
            flush_backdrop_on_pop,
        });
    }

    fn pop_layer(&mut self, _ctx: &FrameContext) {
        if let Some(SkiaLayerEntry {
            _bclip,
            _aclips,
            pushed_layer,
            flush_backdrop_on_pop,
        }) = self.layer_stack.pop()
        {
            if pushed_layer {
                self.target.as_skia_mut().end_layer();
            }
            // Drop clip guards BEFORE flushing the backdrop so `active_clips` matches
            // `skia`'s actual open clip stack depth.
            drop(_bclip);
            drop(_aclips);
            if flush_backdrop_on_pop && crate::effects::has_active_backdrop() {
                crate::effects::barrier_active_backdrop(self.target.as_skia_mut());
            }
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
            self.target.as_skia_mut(),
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
                self.target.as_skia_mut().fill_quad(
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
                    self.target.as_skia_mut(),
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
                    self.target.as_skia_mut(),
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
                self.target.as_skia_mut().fill_quad(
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
                paint_divider_quad(self.target.as_skia_mut(), *from, *to, *width, *color, *style);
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
                    self.target.as_skia_mut(),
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

    fn draw_svg(&mut self, op: &SvgPaintOp, ctx: &FrameContext) {
        let (handle, bounds, clip_bounds, opacity, linear_filter) = match op {
            SvgPaintOp::RasterImage {
                handle,
                bounds,
                clip_bounds,
                opacity,
                linear_filter,
            } => (handle.clone(), *bounds, *clip_bounds, *opacity, *linear_filter),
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
                let handle = if *cache_key != 0 {
                    let mut cache = ctx.backend.skia.svg_rgba_handle_cache.borrow_mut();
                    if let Some(pos) = cache.iter().position(|(k, _)| *k == *cache_key) {
                        let last = cache.len() - 1;
                        if pos != last {
                            cache[pos..].rotate_left(1);
                        }
                        cache[last].1.clone()
                    } else {
                        let h = iced::widget::image::Handle::from_rgba(
                            *width_px,
                            *height_px,
                            rgba.to_vec(),
                        );
                        if cache.len() >= 64 {
                            cache.remove(0);
                        }
                        cache.push((*cache_key, h.clone()));
                        h
                    }
                } else {
                    iced::widget::image::Handle::from_rgba(*width_px, *height_px, rgba.to_vec())
                };
                (handle, *bounds, *clip_bounds, *opacity, *linear_filter)
            }
        };
        let img = adv_image::Image {
            handle,
            filter_method: if linear_filter {
                adv_image::FilterMethod::Linear
            } else {
                adv_image::FilterMethod::Nearest
            },
            rotation: iced::Radians(0.0),
            opacity,
            snap: true,
            border_radius: iced::border::Radius::default(),
        };
        // `iced_tiny_skia` ignores `Image::Raster.clip_bounds`, so enforce clipping via
        // an explicit layer whenever `clip_bounds` is tighter than `bounds`.
        let needs_clip = clip_bounds.x > bounds.x + 0.25
            || clip_bounds.y > bounds.y + 0.25
            || clip_bounds.x + clip_bounds.width < bounds.x + bounds.width - 0.25
            || clip_bounds.y + clip_bounds.height < bounds.y + bounds.height - 0.25;
        if needs_clip {
            let skia = self.target.as_skia_mut();
            let _bclip = SkiaBackdropClipGuard::push(clip_bounds);
            skia.with_layer(clip_bounds, |r| {
                r.draw_image(img, bounds, clip_bounds);
            });
        } else {
            self.target
                .as_skia_mut()
                .draw_image(img, bounds, clip_bounds);
        }
    }

    fn draw_child(&mut self, slot: ChildSlot, drawer: &mut dyn SubtreeDrawer, _ctx: &FrameContext) {
        self.target.invoke_slot(slot, drawer);
    }
}
