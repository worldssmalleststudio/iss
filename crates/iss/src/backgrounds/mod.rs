//! Section 6 Backgrounds & Gradients (`#90..#97`): linear, radial, and conic gradients,
//! background clip/origin/size/position/repeat, and native fast-path linear gradients.

mod color_interp;
mod raster;
mod url_image;

#[cfg(feature = "wgpu")]
pub(crate) use color_interp::{gpu_interp_code, prepare_gpu_stop_color};
pub(crate) use color_interp::{
    eval_concrete_gradient_at, lerp_color_css4, sample_bg_gradient_color, scale_unit_gradient,
};
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
pub(crate) use url_image::resolve_bg_image_tile_size;
pub(crate) use url_image::{load_resolved_image_cached, CachedUrlImage};
pub use url_image::_bg_url_decode_count;


use iced::advanced::image as adv_image;
use iced::advanced::renderer;
use iced::border::Border;
use iced::widget::image as widget_image;
use iced::{Background, Color, Padding, Rectangle, Shadow};

use iss_core::values::{BackgroundStack, ConcreteGradient, PaintImage};
use iss_core::{
    BgAttachment, BgBlendMode, BgClip, BgOrigin, BgRepeat, BgSize, BgSizeDim, ResolvedCorners,
    ResolvedEllipticalCorners,
};

use crate::decorators::corners_to_radius;
use crate::effects::{f32_q, fnv1a_u64};
use raster::{
    eval_prepared_bg_stack_at, rasterize_composited_bg_stack_rgba,
    rasterize_concrete_gradient_rgba, resolve_tile_layout, PreparedBgLayer, PreparedBgSource,
};

/// Scoped background surface inherited by descendant `text-transparent` nodes inside a
/// container with `bg-clip-text` (`background-clip: text`).
#[derive(Clone)]
pub(crate) struct BgClipTextCtx {
    pub(crate) bounds: Rectangle,
    pub(crate) border_widths: [f32; 4],
    pub(crate) user_pad: Padding,
    pub(crate) eff_radius: ResolvedCorners,
    pub(crate) bg_color: Option<Color>,
    pub(crate) layers: BackgroundStack,
    pub(crate) opacity: f32,
}

const MAX_BG_CACHE_ENTRIES: usize = 64;
const MAX_BG_CACHE_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
struct BgCacheKey {
    w: u32,
    h: u32,
    scale_q: u32,
    clip_radii_bits: [u32; 4],
    origin_off_x_bits: u32,
    origin_off_y_bits: u32,
    origin_w_bits: u32,
    origin_h_bits: u32,
    opacity_bits: u32,
    spec_hash: u64,
}

struct CachedBgEntry {
    key: BgCacheKey,
    handle: widget_image::Handle,
    byte_size: usize,
}

pub(crate) struct BgRasterCache {
    entries: Vec<CachedBgEntry>,
    total_bytes: usize,
}

impl BgRasterCache {
    pub(crate) const fn new() -> Self {
        Self {
            entries: Vec::new(),
            total_bytes: 0,
        }
    }

    fn get(&mut self, key: BgCacheKey) -> Option<widget_image::Handle> {
        let pos = self.entries.iter().position(|e| e.key == key)?;
        let last = self.entries.len() - 1;
        if pos != last {
            self.entries[pos..].rotate_left(1);
        }
        Some(self.entries[last].handle.clone())
    }

    fn insert(&mut self, entry: CachedBgEntry) {
        if entry.byte_size > MAX_BG_CACHE_BYTES {
            return;
        }
        while !self.entries.is_empty()
            && (self.entries.len() >= MAX_BG_CACHE_ENTRIES
                || self.total_bytes.saturating_add(entry.byte_size) > MAX_BG_CACHE_BYTES)
        {
            let evicted = self.entries.remove(0);
            self.total_bytes = self.total_bytes.saturating_sub(evicted.byte_size);
        }
        self.total_bytes = self.total_bytes.saturating_add(entry.byte_size);
        self.entries.push(entry);
    }
}

pub(crate) fn hash_bg_stack(layers: &BackgroundStack) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_u64(&mut h, &(layers.len() as u64).to_le_bytes());
    for layer in layers.iter() {
        fnv1a_u64(
            &mut h,
            &[
                layer.clip as u8,
                layer.origin as u8,
                layer.repeat as u8,
                layer.attachment as u8,
                layer.blend as u8,
            ],
        );
        match layer.size {
            BgSize::Auto => fnv1a_u64(&mut h, &[1]),
            BgSize::Cover => fnv1a_u64(&mut h, &[2]),
            BgSize::Contain => fnv1a_u64(&mut h, &[3]),
            BgSize::Custom(dx, dy) => {
                fnv1a_u64(&mut h, &[4]);
                for d in [dx, dy] {
                    match d {
                        BgSizeDim::Auto => fnv1a_u64(&mut h, &[0]),
                        BgSizeDim::Percent(p) => {
                            fnv1a_u64(&mut h, &[1]);
                            fnv1a_u64(&mut h, &f32_q(p).to_le_bytes());
                        }
                        BgSizeDim::Px(px) => {
                            fnv1a_u64(&mut h, &[2]);
                            fnv1a_u64(&mut h, &f32_q(px).to_le_bytes());
                        }
                    }
                }
            }
        }
        fnv1a_u64(
            &mut h,
            &f32_q(layer.position.0.resolve_px(100.0)).to_le_bytes(),
        );
        fnv1a_u64(
            &mut h,
            &f32_q(layer.position.1.resolve_px(100.0)).to_le_bytes(),
        );
        match &layer.source {
            PaintImage::Gradient(g) => {
                fnv1a_u64(&mut h, &[1]);
                fnv1a_u64(&mut h, &hash_concrete_gradient(g).to_le_bytes());
            }
            PaintImage::Image(src) => {
                fnv1a_u64(&mut h, &[2]);
                match src {
                    iss_core::values::ResolvedImageSource::LocalFile { path, format } => {
                        fnv1a_u64(&mut h, &[1, *format as u8]);
                        fnv1a_u64(&mut h, path.as_str().as_bytes());
                    }
                    iss_core::values::ResolvedImageSource::InlineBytes { bytes, format } => {
                        fnv1a_u64(&mut h, &[2, *format as u8]);
                        fnv1a_u64(&mut h, bytes);
                    }
                    iss_core::values::ResolvedImageSource::InlineSvg { data } => {
                        fnv1a_u64(&mut h, &[3]);
                        fnv1a_u64(&mut h, data.as_str().as_bytes());
                    }
                }
            }
        }
    }
    h
}

/// Computes the inset rectangle and concentric corner radii for a given box inset `[t, r, b, l]`.
#[inline]
fn inset_rect_and_radii(
    bounds: Rectangle,
    radii: ResolvedCorners,
    inset: [f32; 4],
) -> (Rectangle, ResolvedCorners) {
    let [t, r, b, l] = inset;
    let rect = Rectangle {
        x: bounds.x + l,
        y: bounds.y + t,
        width: (bounds.width - l - r).max(0.0),
        height: (bounds.height - t - b).max(0.0),
    };
    let out_r = radii.inset_edges(t, r, b, l);
    (rect, out_r)
}

#[inline]
fn box_for_area(
    bounds: Rectangle,
    radii: ResolvedCorners,
    border_widths: [f32; 4],
    user_pad: Padding,
    is_padding: bool,
    is_content: bool,
) -> (Rectangle, ResolvedCorners) {
    if is_content {
        let inset = [
            border_widths[0] + user_pad.top,
            border_widths[1] + user_pad.right,
            border_widths[2] + user_pad.bottom,
            border_widths[3] + user_pad.left,
        ];
        inset_rect_and_radii(bounds, radii, inset)
    } else if is_padding {
        inset_rect_and_radii(bounds, radii, border_widths)
    } else {
        (bounds, radii)
    }
}

/// Draws box shadow, solid background color (honoring `bg-clip-*`), and all CSS background
/// layers in `layers` (`linear`, `radial`, `conic`, repeating gradients, images, `bg-size`,
/// `bg-position`, `bg-repeat`, `bg-origin`, `bg-attachment`, and `bg-blend-*`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_background<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    viewport: Rectangle,
    own_scroll: Option<crate::snap_scroll::ScrollContext>,
    border_widths: [f32; 4],
    user_pad: Padding,
    ellip_radius: ResolvedEllipticalCorners,
    bg_color: Option<Color>,
    bg_clip: BgClip,
    shadow: Shadow,
    layers: &BackgroundStack,
    opacity: f32,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    draw_background_with_origin(
        renderer,
        bounds,
        viewport,
        own_scroll,
        border_widths,
        user_pad,
        ellip_radius,
        bg_color,
        bg_clip,
        shadow,
        layers,
        opacity,
        None,
    );
}

/// Like [`draw_background`], with an optional `origin_override` rectangle (used by
/// `box-decoration-break: slice` so gradients evaluate across the virtual unbroken inline strip
/// while clipping cleanly to each line fragment's bounds and corner radii).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_background_with_origin<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    viewport: Rectangle,
    own_scroll: Option<crate::snap_scroll::ScrollContext>,
    border_widths: [f32; 4],
    user_pad: Padding,
    ellip_radius: ResolvedEllipticalCorners,
    bg_color: Option<Color>,
    bg_clip: BgClip,
    shadow: Shadow,
    layers: &BackgroundStack,
    opacity: f32,
    origin_override: Option<Rectangle>,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    let eff_radius = ellip_radius.to_circular();
    let has_shadow = shadow.color.a > 0.0;
    let first = layers.get(0);
    let clip_mode = first.map_or(bg_clip, |l| l.clip);
    let blend_mode = first
        .map(|l| l.blend)
        .filter(|&m| m != BgBlendMode::Normal);
    let has_layers = !layers.is_empty();
    let has_multi_blend =
        layers.len() >= 2 && layers.iter().any(|l| l.blend != BgBlendMode::Normal);
    let has_image_layer = layers.iter().any(|l| matches!(l.source, PaintImage::Image(_)));

    let (clip_rect, clip_radii) = box_for_area(
        bounds,
        eff_radius,
        border_widths,
        user_pad,
        clip_mode == BgClip::Padding,
        clip_mode == BgClip::Content,
    );
    let ellip_clip_radii = if clip_mode == BgClip::Content {
        ellip_radius.inset_edges(
            border_widths[0] + user_pad.top,
            border_widths[1] + user_pad.right,
            border_widths[2] + user_pad.bottom,
            border_widths[3] + user_pad.left,
        )
    } else if clip_mode == BgClip::Padding {
        ellip_radius.inset_edges(
            border_widths[0],
            border_widths[1],
            border_widths[2],
            border_widths[3],
        )
    } else {
        ellip_radius
    }
    .clamp_for_size(clip_rect.width, clip_rect.height);

    let needs_ellip = !ellip_clip_radii.fits_native_quad(clip_rect.width, clip_rect.height);
    let use_unified_stack = has_multi_blend || has_image_layer || needs_ellip;
    let blend_solid_with_layer =
        use_unified_stack || (blend_mode.is_some() && bg_color.is_some() && has_layers);

    if has_shadow {
        let paint_solid_together =
            !needs_ellip && clip_mode == BgClip::Border && bg_color.is_some() && !has_layers;
        if paint_solid_together {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: corners_to_radius(eff_radius),
                    },
                    shadow,
                    snap: false,
                },
                Background::Color(bg_color.unwrap_or(Color::TRANSPARENT)),
            );
            return;
        }
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: corners_to_radius(eff_radius),
                },
                shadow,
                snap: false,
            },
            Background::Color(Color::TRANSPARENT),
        );
    }

    if clip_mode == BgClip::Text {
        return;
    }

    if clip_rect.width <= 0.0 || clip_rect.height <= 0.0 {
        return;
    }

    if use_unified_stack {
        if has_layers || bg_color.is_some_and(|c| c.a > 0.0) {
            draw_composited_background_stack(
                renderer,
                bounds,
                viewport,
                own_scroll,
                border_widths,
                user_pad,
                eff_radius,
                clip_rect,
                ellip_clip_radii,
                bg_color,
                layers,
                opacity,
            );
        }
        return;
    }

    if !blend_solid_with_layer
        && let Some(color) = bg_color
            && color.a > 0.0 {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: clip_rect,
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: corners_to_radius(clip_radii),
                        },
                        shadow: Shadow::default(),
                        snap: false,
                    },
                    Background::Color(color),
                );
            }

    if layers.is_empty() {
        return;
    }

    // Paint back-to-front per CSS Backgrounds Level 3 (index 0 = topmost).
    let bottom_idx = layers.len().saturating_sub(1);
    for (idx, layer) in layers.iter().enumerate().rev() {
        let origin_base = origin_override.unwrap_or(bounds);
        let (mut origin_rect, _) = box_for_area(
            origin_base,
            eff_radius,
            border_widths,
            user_pad,
            layer.origin == BgOrigin::Padding,
            layer.origin == BgOrigin::Content,
        );
        match layer.attachment {
            BgAttachment::Scroll => {}
            BgAttachment::Local => {
                if let Some(sc) = own_scroll {
                    origin_rect.x -= sc.scroll_offset.x;
                    origin_rect.y -= sc.scroll_offset.y;
                    if sc.content_bounds.width > origin_rect.width {
                        origin_rect.width = sc.content_bounds.width;
                    }
                    if sc.content_bounds.height > origin_rect.height {
                        origin_rect.height = sc.content_bounds.height;
                    }
                }
            }
            BgAttachment::Fixed => {
                if let Some(ambient) = crate::snap_scroll::current_scroll_context() {
                    let vp = if ambient.viewport.width > 0.0 && ambient.viewport.height > 0.0 {
                        ambient.viewport
                    } else {
                        viewport
                    };
                    origin_rect = Rectangle {
                        x: vp.x + ambient.scroll_offset.x,
                        y: vp.y + ambient.scroll_offset.y,
                        width: vp.width.max(1.0),
                        height: vp.height.max(1.0),
                    };
                } else if viewport.width > 0.0 && viewport.height > 0.0 {
                    origin_rect = viewport;
                }
            }
        }

        let origin_off_x = origin_rect.x - clip_rect.x;
        let origin_off_y = origin_rect.y - clip_rect.y;
        let (tw, th, anchor_x, anchor_y, stride_x, stride_y, repeat) = resolve_tile_layout(
            layer,
            origin_off_x,
            origin_off_y,
            origin_rect.width.max(1.0),
            origin_rect.height.max(1.0),
        );

        let layer_blend = if idx == bottom_idx {
            let bm = (layer.blend != BgBlendMode::Normal)
                .then_some(layer.blend)
                .or(blend_mode);
            bg_color.zip(bm)
        } else {
            None
        };

        match &layer.source {
            PaintImage::Image(src) => {
                if let Some(img) = url_image::load_resolved_image_cached(src) {
                    url_image::draw_cached_image_layer(
                        renderer,
                        &img,
                        layer,
                        clip_rect,
                        clip_radii,
                        origin_rect,
                        layer_blend,
                        opacity,
                    );
                }
            }
            PaintImage::Gradient(unit_grad) => {
                let grad = scale_unit_gradient(unit_grad, tw, th);
                draw_concrete_gradient_layer(
                    renderer,
                    &grad,
                    clip_rect,
                    clip_radii,
                    tw,
                    th,
                    anchor_x,
                    anchor_y,
                    stride_x,
                    stride_y,
                    repeat,
                    layer_blend,
                    opacity,
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_concrete_gradient_layer<Renderer>(
    renderer: &mut Renderer,
    grad: &ConcreteGradient,
    clip_rect: Rectangle,
    clip_radii: ResolvedCorners,
    tw: f32,
    th: f32,
    anchor_x: f32,
    anchor_y: f32,
    stride_x: f32,
    stride_y: f32,
    repeat: BgRepeat,
    blend_base: Option<(Color, BgBlendMode)>,
    opacity: f32,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    #[cfg(feature = "wgpu")]
    if blend_base.is_none() {
        let rep_code = match repeat {
            BgRepeat::Repeat | BgRepeat::Round => 0u32,
            BgRepeat::NoRepeat => 1,
            BgRepeat::RepeatX => 2,
            BgRepeat::RepeatY => 3,
            BgRepeat::Space => 4,
        };
        if crate::gpu::draw_gpu_gradient(
            renderer,
            clip_rect,
            grad.clone(),
            clip_radii,
            opacity,
            [anchor_x, anchor_y],
            [tw, th],
            [stride_x, stride_y],
            rep_code,
            None,
        ) {
            return;
        }
    }

    let s = crate::effects::current_render_scale().clamp(1.0, 3.0);
    let Some(handle) = get_or_rasterize_concrete_bg(
        grad,
        clip_rect,
        clip_radii,
        tw,
        th,
        anchor_x,
        anchor_y,
        stride_x,
        stride_y,
        repeat,
        blend_base,
        opacity,
        s,
    ) else {
        return;
    };
    let (draw_rect, filter, snap) = if s > 1.05 {
        let inv_s = 1.0 / s;
        let sx = (clip_rect.x * s).round() * inv_s;
        let sy = (clip_rect.y * s).round() * inv_s;
        let sw = ((clip_rect.x + clip_rect.width) * s).round() * inv_s - sx;
        let sh = ((clip_rect.y + clip_rect.height) * s).round() * inv_s - sy;
        (
            Rectangle {
                x: sx,
                y: sy,
                width: sw.max(inv_s),
                height: sh.max(inv_s),
            },
            adv_image::FilterMethod::Linear,
            false,
        )
    } else {
        let snapped_x = clip_rect.x.round();
        let snapped_y = clip_rect.y.round();
        let snapped_w = (clip_rect.x + clip_rect.width).round() - snapped_x;
        let snapped_h = (clip_rect.y + clip_rect.height).round() - snapped_y;
        (
            Rectangle {
                x: snapped_x,
                y: snapped_y,
                width: snapped_w.max(1.0),
                height: snapped_h.max(1.0),
            },
            adv_image::FilterMethod::Nearest,
            true,
        )
    };
    renderer.draw_image(
        adv_image::Image::new(handle)
            .filter_method(filter)
            .snap(snap),
        draw_rect,
        draw_rect,
    );
}

const MAX_RASTER_DIM: u32 = 4096;

pub(crate) fn scale_concrete_gradient(grad: &ConcreteGradient, s: f32) -> ConcreteGradient {
    if (s - 1.0).abs() < 1e-4 {
        return grad.clone();
    }
    let mut out = grad.clone();
    out.kind = match grad.kind {
        iss_core::values::ResolvedGradientKind::Linear { p0, p1 } => {
            iss_core::values::ResolvedGradientKind::Linear {
                p0: [p0[0] * s, p0[1] * s],
                p1: [p1[0] * s, p1[1] * s],
            }
        }
        iss_core::values::ResolvedGradientKind::Radial { center, rx, ry } => {
            iss_core::values::ResolvedGradientKind::Radial {
                center: [center[0] * s, center[1] * s],
                rx: rx * s,
                ry: ry * s,
            }
        }
        iss_core::values::ResolvedGradientKind::Conic {
            center,
            from_angle_rad,
        } => iss_core::values::ResolvedGradientKind::Conic {
            center: [center[0] * s, center[1] * s],
            from_angle_rad,
        },
    };
    out
}

pub(crate) fn hash_concrete_gradient(grad: &ConcreteGradient) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    match grad.kind {
        iss_core::values::ResolvedGradientKind::Linear { p0, p1 } => {
            fnv1a_u64(&mut h, &[1]);
            for v in [p0[0], p0[1], p1[0], p1[1]] {
                fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
            }
        }
        iss_core::values::ResolvedGradientKind::Radial { center, rx, ry } => {
            fnv1a_u64(&mut h, &[2]);
            for v in [center[0], center[1], rx, ry] {
                fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
            }
        }
        iss_core::values::ResolvedGradientKind::Conic {
            center,
            from_angle_rad,
        } => {
            fnv1a_u64(&mut h, &[3]);
            for v in [center[0], center[1], from_angle_rad] {
                fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
            }
        }
    }
    fnv1a_u64(&mut h, &[u8::from(grad.repeating), grad.interp as u8]);
    fnv1a_u64(&mut h, &f32_q(grad.repeat_start).to_le_bytes());
    fnv1a_u64(&mut h, &f32_q(grad.repeat_span).to_le_bytes());
    for st in grad.stops.as_slice() {
        fnv1a_u64(&mut h, &[st.color.r, st.color.g, st.color.b, st.color.a]);
        fnv1a_u64(&mut h, &f32_q(st.t).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(st.hint_ratio).to_le_bytes());
    }
    h
}

#[allow(clippy::too_many_arguments)]
fn get_or_rasterize_concrete_bg(
    grad: &ConcreteGradient,
    clip_rect: Rectangle,
    clip_radii: ResolvedCorners,
    tw: f32,
    th: f32,
    anchor_x: f32,
    anchor_y: f32,
    stride_x: f32,
    stride_y: f32,
    repeat: BgRepeat,
    blend_base: Option<(Color, BgBlendMode)>,
    opacity: f32,
    scale: f32,
) -> Option<widget_image::Handle> {
    if !clip_rect.width.is_finite()
        || !clip_rect.height.is_finite()
        || clip_rect.width <= 0.0
        || clip_rect.height <= 0.0
    {
        return None;
    }
    let s = scale.clamp(1.0, 3.0);
    let scale_q = (s * 64.0).round() as u32;
    let w = (clip_rect.width * s)
        .round()
        .clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    let h = (clip_rect.height * s)
        .round()
        .clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    let _ = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;

    let mut spec_hash = hash_concrete_gradient(grad);
    fnv1a_u64(&mut spec_hash, &[repeat as u8]);
    fnv1a_u64(&mut spec_hash, &f32_q(stride_x).to_le_bytes());
    fnv1a_u64(&mut spec_hash, &f32_q(stride_y).to_le_bytes());
    if let Some((bc, bm)) = blend_base {
        fnv1a_u64(&mut spec_hash, &[1, bm as u8]);
        fnv1a_u64(&mut spec_hash, &f32_q(bc.r).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(bc.g).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(bc.b).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(bc.a).to_le_bytes());
    }

    let clip_radii_phys = clip_radii.scale(s);
    let clip_radii_arr = clip_radii_phys.to_array();
    let key = BgCacheKey {
        w,
        h,
        scale_q,
        clip_radii_bits: [
            f32_q(clip_radii_arr[0]),
            f32_q(clip_radii_arr[1]),
            f32_q(clip_radii_arr[2]),
            f32_q(clip_radii_arr[3]),
        ],
        origin_off_x_bits: f32_q(anchor_x * s),
        origin_off_y_bits: f32_q(anchor_y * s),
        origin_w_bits: f32_q(tw * s),
        origin_h_bits: f32_q(th * s),
        opacity_bits: f32_q(opacity),
        spec_hash,
    };

    crate::frame_context::FrameContext::with(|ctx| {
        let mut cache = ctx.bg_raster_cache.borrow_mut();
        if let Some(handle) = cache.get(key) {
            return Some(handle);
        }
        let grad_phys = scale_concrete_gradient(grad, s);
        let pixels = rasterize_concrete_gradient_rgba(
            &grad_phys,
            w,
            h,
            clip_radii_phys,
            tw * s,
            th * s,
            anchor_x * s,
            anchor_y * s,
            stride_x * s,
            stride_y * s,
            repeat,
            blend_base,
            opacity,
        );
        let byte_size = pixels.len();
        let handle = widget_image::Handle::from_rgba(w, h, pixels);
        cache.insert(CachedBgEntry {
            key,
            handle: handle.clone(),
            byte_size,
        });
        Some(handle)
    })
}

struct BgPrepareGeometry {
    bounds: Rectangle,
    viewport: Rectangle,
    own_scroll: Option<crate::snap_scroll::ScrollContext>,
    border_widths: [f32; 4],
    user_pad: Padding,
    eff_radius: ResolvedCorners,
    clip_rect: Rectangle,
}

fn prepare_bg_layers_back_to_front(
    geom: &BgPrepareGeometry,
    layers: &BackgroundStack,
    scale: f32,
) -> Vec<PreparedBgLayer> {
    let bounds = geom.bounds;
    let viewport = geom.viewport;
    let own_scroll = geom.own_scroll;
    let border_widths = geom.border_widths;
    let user_pad = geom.user_pad;
    let eff_radius = geom.eff_radius;
    let clip_rect = geom.clip_rect;
    let mut prepared = Vec::with_capacity(layers.len());
    for layer in layers.iter().rev() {
        let (mut origin_rect, _) = box_for_area(
            bounds,
            eff_radius,
            border_widths,
            user_pad,
            layer.origin == BgOrigin::Padding,
            layer.origin == BgOrigin::Content,
        );
        match layer.attachment {
            BgAttachment::Scroll => {}
            BgAttachment::Local => {
                if let Some(sc) = own_scroll {
                    origin_rect.x -= sc.scroll_offset.x;
                    origin_rect.y -= sc.scroll_offset.y;
                    if sc.content_bounds.width > origin_rect.width {
                        origin_rect.width = sc.content_bounds.width;
                    }
                    if sc.content_bounds.height > origin_rect.height {
                        origin_rect.height = sc.content_bounds.height;
                    }
                }
            }
            BgAttachment::Fixed => {
                if let Some(ambient) = crate::snap_scroll::current_scroll_context() {
                    let vp = if ambient.viewport.width > 0.0 && ambient.viewport.height > 0.0 {
                        ambient.viewport
                    } else {
                        viewport
                    };
                    origin_rect = Rectangle {
                        x: vp.x + ambient.scroll_offset.x,
                        y: vp.y + ambient.scroll_offset.y,
                        width: vp.width.max(1.0),
                        height: vp.height.max(1.0),
                    };
                } else if viewport.width > 0.0 && viewport.height > 0.0 {
                    origin_rect = viewport;
                }
            }
        }
        let origin_off_x = origin_rect.x - clip_rect.x;
        let origin_off_y = origin_rect.y - clip_rect.y;
        let ow = origin_rect.width.max(1.0);
        let oh = origin_rect.height.max(1.0);

        match &layer.source {
            PaintImage::Gradient(unit_grad) => {
                let (tw, th, anchor_x, anchor_y, stride_x, stride_y, repeat) =
                    resolve_tile_layout(layer, origin_off_x, origin_off_y, ow, oh);
                let grad = scale_concrete_gradient(&scale_unit_gradient(unit_grad, tw, th), scale);
                prepared.push(PreparedBgLayer {
                    source: PreparedBgSource::Gradient {
                        grad,
                        tw: tw * scale,
                        th: th * scale,
                        anchor_x: anchor_x * scale,
                        anchor_y: anchor_y * scale,
                        stride_x: stride_x * scale,
                        stride_y: stride_y * scale,
                        repeat,
                    },
                    blend: layer.blend,
                });
            }
            PaintImage::Image(src) => {
                if let Some(img) = url_image::load_resolved_image_cached(src) {
                    let (tw, th, anchor_x, anchor_y, stride_x, stride_y, repeat_x, repeat_y) =
                        url_image::resolve_image_tile_layout(
                            &img,
                            layer,
                            origin_off_x,
                            origin_off_y,
                            ow,
                            oh,
                        );
                    prepared.push(PreparedBgLayer {
                        source: PreparedBgSource::Image {
                            img,
                            tw: tw * scale,
                            th: th * scale,
                            anchor_x: anchor_x * scale,
                            anchor_y: anchor_y * scale,
                            stride_x: stride_x * scale,
                            stride_y: stride_y * scale,
                            repeat_x,
                            repeat_y,
                        },
                        blend: layer.blend,
                    });
                }
            }
        }
    }
    prepared
}

#[allow(clippy::too_many_arguments)]
fn draw_composited_background_stack<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    viewport: Rectangle,
    own_scroll: Option<crate::snap_scroll::ScrollContext>,
    border_widths: [f32; 4],
    user_pad: Padding,
    eff_radius: ResolvedCorners,
    clip_rect: Rectangle,
    clip_radii: ResolvedEllipticalCorners,
    bg_color: Option<Color>,
    layers: &BackgroundStack,
    opacity: f32,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    if !clip_rect.width.is_finite()
        || !clip_rect.height.is_finite()
        || clip_rect.width <= 0.0
        || clip_rect.height <= 0.0
    {
        return;
    }
    let s = crate::effects::current_render_scale().clamp(1.0, 3.0);
    let scale_q = (s * 64.0).round() as u32;
    let w = (clip_rect.width * s)
        .round()
        .clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    let h = (clip_rect.height * s)
        .round()
        .clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    if (w as usize)
        .checked_mul(h as usize)
        .and_then(|n| n.checked_mul(4))
        .is_none()
    {
        return;
    }

    let mut spec_hash = hash_bg_stack(layers);
    fnv1a_u64(&mut spec_hash, b"MULTI_STACK_V2");
    if let Some(bc) = bg_color {
        fnv1a_u64(&mut spec_hash, &[1]);
        fnv1a_u64(&mut spec_hash, &f32_q(bc.r).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(bc.g).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(bc.b).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(bc.a).to_le_bytes());
    } else {
        fnv1a_u64(&mut spec_hash, &[0]);
    }
    for bw in border_widths {
        fnv1a_u64(&mut spec_hash, &f32_q(bw).to_le_bytes());
    }
    for p in [user_pad.top, user_pad.right, user_pad.bottom, user_pad.left] {
        fnv1a_u64(&mut spec_hash, &f32_q(p).to_le_bytes());
    }
    if let Some(sc) = own_scroll {
        fnv1a_u64(&mut spec_hash, &f32_q(sc.scroll_offset.x).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(sc.scroll_offset.y).to_le_bytes());
    }

    let clip_radii_phys = clip_radii.scale(s).clamp_for_size(w as f32, h as f32);
    for ry in clip_radii_phys.ry {
        fnv1a_u64(&mut spec_hash, &f32_q(ry).to_le_bytes());
    }
    let key = BgCacheKey {
        w,
        h,
        scale_q,
        clip_radii_bits: [
            f32_q(clip_radii_phys.rx[0]),
            f32_q(clip_radii_phys.rx[1]),
            f32_q(clip_radii_phys.rx[2]),
            f32_q(clip_radii_phys.rx[3]),
        ],
        origin_off_x_bits: f32_q((bounds.x - clip_rect.x) * s),
        origin_off_y_bits: f32_q((bounds.y - clip_rect.y) * s),
        origin_w_bits: f32_q(bounds.width * s),
        origin_h_bits: f32_q(bounds.height * s),
        opacity_bits: f32_q(opacity),
        spec_hash,
    };

    let handle_opt = crate::frame_context::FrameContext::with(|ctx| {
        {
            let mut cache = ctx.bg_raster_cache.borrow_mut();
            if let Some(handle) = cache.get(key) {
                return Some(handle);
            }
        }
        let prepared = prepare_bg_layers_back_to_front(
            &BgPrepareGeometry {
                bounds,
                viewport,
                own_scroll,
                border_widths,
                user_pad,
                eff_radius,
                clip_rect,
            },
            layers,
            s,
        );
        let pixels = rasterize_composited_bg_stack_rgba(
            w,
            h,
            clip_radii_phys,
            bg_color,
            &prepared,
            opacity,
        );
        let byte_size = pixels.len();
        let handle = widget_image::Handle::from_rgba(w, h, pixels);
        let mut cache = ctx.bg_raster_cache.borrow_mut();
        cache.insert(CachedBgEntry {
            key,
            handle: handle.clone(),
            byte_size,
        });
        Some(handle)
    });
    let Some(handle) = handle_opt else {
        return;
    };
    let (draw_rect, filter, snap) = if s > 1.05 {
        let inv_s = 1.0 / s;
        let sx = (clip_rect.x * s).round() * inv_s;
        let sy = (clip_rect.y * s).round() * inv_s;
        let sw = ((clip_rect.x + clip_rect.width) * s).round() * inv_s - sx;
        let sh = ((clip_rect.y + clip_rect.height) * s).round() * inv_s - sy;
        (
            Rectangle {
                x: sx,
                y: sy,
                width: sw.max(inv_s),
                height: sh.max(inv_s),
            },
            adv_image::FilterMethod::Linear,
            false,
        )
    } else {
        let snapped_x = clip_rect.x.round();
        let snapped_y = clip_rect.y.round();
        let snapped_w = (clip_rect.x + clip_rect.width).round() - snapped_x;
        let snapped_h = (clip_rect.y + clip_rect.height).round() - snapped_y;
        (
            Rectangle {
                x: snapped_x,
                y: snapped_y,
                width: snapped_w.max(1.0),
                height: snapped_h.max(1.0),
            },
            adv_image::FilterMethod::Nearest,
            true,
        )
    };
    renderer.with_layer(draw_rect, |r| {
        r.draw_image(
            adv_image::Image::new(handle)
                .filter_method(filter)
                .snap(snap),
            draw_rect,
            draw_rect,
        );
    });
}

/// Rasterizes a shaped `cosmic-text 0.15` text buffer masked against a full 2D `bg-clip-text`
/// background stack (supporting vertical/diagonal/radial/conic/repeating gradients, URL images,
/// multi-layer `bg-blend-*`, and container-inherited `bg-clip-text`) with native HarfBuzz kerning.
#[allow(clippy::too_many_arguments)]
pub(crate) fn rasterize_bg_clip_text_handle(
    buffer: &iced_graphics::text::cosmic_text::Buffer,
    text_origin: iced::Point,
    text_bounds: Rectangle,
    text_hash: u64,
    base_color: Color,
    bg_ctx: &BgClipTextCtx,
    viewport: Rectangle,
) -> Option<(widget_image::Handle, Rectangle)> {
    use iced_graphics::text::cosmic_text as ct;

    if !text_bounds.width.is_finite()
        || !text_bounds.height.is_finite()
        || text_bounds.width <= 0.0
        || text_bounds.height <= 0.0
    {
        return None;
    }

    let s = crate::effects::current_render_scale().clamp(1.0, 3.0);
    let pad_px = 4.0_f32;
    let x0 = (text_bounds.x - pad_px).floor();
    let y0 = (text_bounds.y - pad_px).floor();
    let x1 = (text_bounds.x + text_bounds.width + pad_px).ceil();
    let y1 = (text_bounds.y + text_bounds.height + pad_px).ceil();
    let log_w = (x1 - x0).max(1.0);
    let log_h = (y1 - y0).max(1.0);
    let phys_w = (log_w * s).round().clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    let phys_h = (log_h * s).round().clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    let _ = (phys_w as usize).checked_mul(phys_h as usize)?.checked_mul(4)?;

    let scale_q = (s * 64.0).round() as u32;
    let mut spec_hash = hash_bg_stack(&bg_ctx.layers);
    fnv1a_u64(&mut spec_hash, b"BG_CLIP_TEXT_V1");
    fnv1a_u64(&mut spec_hash, &text_hash.to_le_bytes());
    fnv1a_u64(&mut spec_hash, &f32_q(text_origin.x - x0).to_le_bytes());
    fnv1a_u64(&mut spec_hash, &f32_q(text_origin.y - y0).to_le_bytes());
    fnv1a_u64(&mut spec_hash, &f32_q(bg_ctx.bounds.x - x0).to_le_bytes());
    fnv1a_u64(&mut spec_hash, &f32_q(bg_ctx.bounds.y - y0).to_le_bytes());
    fnv1a_u64(&mut spec_hash, &f32_q(base_color.r).to_le_bytes());
    fnv1a_u64(&mut spec_hash, &f32_q(base_color.g).to_le_bytes());
    fnv1a_u64(&mut spec_hash, &f32_q(base_color.b).to_le_bytes());
    fnv1a_u64(&mut spec_hash, &f32_q(base_color.a).to_le_bytes());
    if let Some(bc) = bg_ctx.bg_color {
        fnv1a_u64(&mut spec_hash, &[1]);
        fnv1a_u64(&mut spec_hash, &f32_q(bc.r).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(bc.g).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(bc.b).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(bc.a).to_le_bytes());
    }

    let key = BgCacheKey {
        w: phys_w,
        h: phys_h,
        scale_q,
        clip_radii_bits: [0; 4],
        origin_off_x_bits: f32_q(bg_ctx.bounds.x - x0),
        origin_off_y_bits: f32_q(bg_ctx.bounds.y - y0),
        origin_w_bits: f32_q(bg_ctx.bounds.width),
        origin_h_bits: f32_q(bg_ctx.bounds.height),
        opacity_bits: f32_q(bg_ctx.opacity),
        spec_hash,
    };

    let dst_rect = Rectangle {
        x: x0,
        y: y0,
        width: log_w,
        height: log_h,
    };

    let handle = crate::frame_context::FrameContext::with(|ctx| {
        {
            let mut cache = ctx.bg_raster_cache.borrow_mut();
            if let Some(h) = cache.get(key) {
                return Some(h);
            }
        }
        // Rasterize exact glyph alpha mask via cosmic-text + swash at physical scale.
        let mut alpha_mask = vec![0u8; (phys_w * phys_h) as usize];
        let mut any_cov = false;
        let ox_rel = text_origin.x - x0;
        let oy_rel = text_origin.y - y0;
        {
            let mut fs_guard = iced_graphics::text::font_system().write().ok()?;
            let fs = fs_guard.raw();
            let mut swash_cache = ct::SwashCache::new();
            for run in buffer.layout_runs() {
                for glyph in run.glyphs {
                    let phys_glyph = glyph.physical((ox_rel, oy_rel + run.line_y), s);
                    let Some(image) = swash_cache.get_image(fs, phys_glyph.cache_key) else {
                        continue;
                    };
                    let gw = image.placement.width as i32;
                    let gh = image.placement.height as i32;
                    if gw <= 0 || gh <= 0 {
                        continue;
                    }
                    let gx0 = phys_glyph.x + image.placement.left;
                    let gy0 = phys_glyph.y - image.placement.top;
                    match image.content {
                        ct::SwashContent::Mask => {
                            for sy in 0..gh {
                                let dy = gy0 + sy;
                                if dy < 0 || dy >= phys_h as i32 {
                                    continue;
                                }
                                let src_row = (sy * gw) as usize;
                                let dst_row = (dy as u32 * phys_w) as usize;
                                for sx in 0..gw {
                                    let dx = gx0 + sx;
                                    if dx < 0 || dx >= phys_w as i32 {
                                        continue;
                                    }
                                    let a = image.data[src_row + sx as usize];
                                    if a > 0 {
                                        let slot = &mut alpha_mask[dst_row + dx as usize];
                                        // Screen-like alpha union for overlapping glyph bounds
                                        let cur = *slot as u32;
                                        let add = a as u32;
                                        *slot = (cur + add - (cur * add + 127) / 255).min(255) as u8;
                                        any_cov = true;
                                    }
                                }
                            }
                        }
                        ct::SwashContent::SubpixelMask => {
                            for sy in 0..gh {
                                let dy = gy0 + sy;
                                if dy < 0 || dy >= phys_h as i32 {
                                    continue;
                                }
                                let src_row = (sy * gw * 4) as usize;
                                let dst_row = (dy as u32 * phys_w) as usize;
                                for sx in 0..gw {
                                    let dx = gx0 + sx;
                                    if dx < 0 || dx >= phys_w as i32 {
                                        continue;
                                    }
                                    let base = src_row + (sx as usize) * 4;
                                    let a = ((u32::from(image.data[base])
                                        + u32::from(image.data[base + 1])
                                        + u32::from(image.data[base + 2]))
                                        / 3) as u8;
                                    if a > 0 {
                                        let slot = &mut alpha_mask[dst_row + dx as usize];
                                        let cur = *slot as u32;
                                        let add = a as u32;
                                        *slot = (cur + add - (cur * add + 127) / 255).min(255) as u8;
                                        any_cov = true;
                                    }
                                }
                            }
                        }
                        ct::SwashContent::Color => {
                            for sy in 0..gh {
                                let dy = gy0 + sy;
                                if dy < 0 || dy >= phys_h as i32 {
                                    continue;
                                }
                                let src_row = (sy * gw * 4) as usize;
                                let dst_row = (dy as u32 * phys_w) as usize;
                                for sx in 0..gw {
                                    let dx = gx0 + sx;
                                    if dx < 0 || dx >= phys_w as i32 {
                                        continue;
                                    }
                                    let a = image.data[src_row + (sx as usize) * 4 + 3];
                                    if a > 0 {
                                        let slot = &mut alpha_mask[dst_row + dx as usize];
                                        let cur = *slot as u32;
                                        let add = a as u32;
                                        *slot = (cur + add - (cur * add + 127) / 255).min(255) as u8;
                                        any_cov = true;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if !any_cov {
            return None;
        }

        let prepared = prepare_bg_layers_back_to_front(
            &BgPrepareGeometry {
                bounds: bg_ctx.bounds,
                viewport,
                own_scroll: None,
                border_widths: bg_ctx.border_widths,
                user_pad: bg_ctx.user_pad,
                eff_radius: bg_ctx.eff_radius,
                clip_rect: bg_ctx.bounds,
            },
            &bg_ctx.layers,
            1.0,
        );
        let mut pixels = vec![0u8; (phys_w * phys_h * 4) as usize];
        let inv_s = 1.0 / s;
        for py in 0..phys_h {
            let row = (py * phys_w) as usize;
            let sy_local = (y0 + (py as f32 + 0.5) * inv_s) - bg_ctx.bounds.y;
            for px in 0..phys_w {
                let cov_u8 = alpha_mask[row + px as usize];
                if cov_u8 == 0 {
                    continue;
                }
                let cov = f32::from(cov_u8) / 255.0;
                let sx_local = (x0 + (px as f32 + 0.5) * inv_s) - bg_ctx.bounds.x;
                let mut bg = eval_prepared_bg_stack_at(bg_ctx.bg_color, &prepared, sx_local, sy_local);
                bg[3] = (bg[3] * bg_ctx.opacity).clamp(0.0, 1.0);
                // Composite any semi-transparent text color over the clipped background per CSS.
                let final_col = if base_color.a <= 0.001 {
                    bg
                } else {
                    let inv = 1.0 - base_color.a;
                    let out_a = (base_color.a + bg[3] * inv).clamp(0.0, 1.0);
                    if out_a <= 1e-6 {
                        [0.0; 4]
                    } else {
                        [
                            (base_color.r * base_color.a + bg[0] * bg[3] * inv) / out_a,
                            (base_color.g * base_color.a + bg[1] * bg[3] * inv) / out_a,
                            (base_color.b * base_color.a + bg[2] * bg[3] * inv) / out_a,
                            out_a,
                        ]
                    }
                };
                let out_a = (final_col[3] * cov).clamp(0.0, 1.0);
                if out_a <= 1e-6 {
                    continue;
                }
                let off = (row + px as usize) * 4;
                pixels[off] = (final_col[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                pixels[off + 1] = (final_col[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                pixels[off + 2] = (final_col[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                pixels[off + 3] = (out_a * 255.0).round() as u8;
            }
        }
        let byte_size = pixels.len();
        let handle = widget_image::Handle::from_rgba(phys_w, phys_h, pixels);
        let mut cache = ctx.bg_raster_cache.borrow_mut();
        cache.insert(CachedBgEntry {
            key,
            handle: handle.clone(),
            byte_size,
        });
        Some(handle)
    })?;
    Some((handle, dst_rect))
}
