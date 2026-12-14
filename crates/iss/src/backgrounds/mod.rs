//! Section 6 Backgrounds & Gradients (`#90..#97`): linear, radial, and conic gradients,
//! background clip/origin/size/position/repeat, and native fast-path linear gradients.

mod color_interp;
mod raster;
mod url_image;

#[cfg(feature = "wgpu")]
pub(crate) use color_interp::{gpu_interp_code, prepare_gpu_stop_color};
pub(crate) use color_interp::{
    eval_concrete_gradient_at, lerp_color_css4, sample_bg_gradient_color,
};
pub(crate) use url_image::{load_resolved_image_cached, load_url_image_cached, CachedUrlImage};
pub use url_image::_bg_url_decode_count;

use std::cell::RefCell;

use iced::advanced::image as adv_image;
use iced::advanced::renderer;
use iced::border::Border;
use iced::gradient::Linear;
use iced::widget::image as widget_image;
use iced::{Background, Color, Gradient, Padding, Radians, Rectangle, Shadow};

use iss_core::values::{
    parse_css_paint_image_list, resolve_cold_bg_gradient_to_concrete, resolve_gradient_to_concrete,
    resolve_image_source, ConcreteGradient, PaintImage, PaintImageSpec,
};
use iss_core::{
    BgAttachment, BgBlendMode, BgClip, BgCoord, BgImageKind, BgOrigin, BgRepeat, BgSize, BgSizeDim,
    ColdBackground, GradientDirection, GradientInterp, IssColor, ResolvedCorners,
};

use crate::decorators::corners_to_radius;
use crate::effects::{f32_q, fnv1a_u64};
use color_interp::{build_stop_list, has_wide_gamut_stop};
use raster::{rasterize_concrete_gradient_rgba, resolve_tile_layout};

const MAX_BG_CACHE_ENTRIES: usize = 64;
const MAX_BG_CACHE_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
struct BgCacheKey {
    w: u32,
    h: u32,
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

struct BgRasterCache {
    entries: Vec<CachedBgEntry>,
    total_bytes: usize,
}

impl BgRasterCache {
    const fn new() -> Self {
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

thread_local! {
    static BG_RASTER_CACHE: RefCell<BgRasterCache> = const { RefCell::new(BgRasterCache::new()) };
}

pub(crate) fn hash_cold_bg(b: &ColdBackground) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let push_u8 = |h: &mut u64, v: u8| fnv1a_u64(h, &[v]);
    let push_f32 = |h: &mut u64, v: f32| fnv1a_u64(h, &v.to_bits().to_le_bytes());
    let push_color = |h: &mut u64, c: Option<IssColor>| match c {
        Some(col) => fnv1a_u64(h, &[1, col.r, col.g, col.b, col.a]),
        None => push_u8(h, 0),
    };
    let push_coord = |h: &mut u64, c: Option<BgCoord>| match c {
        None => push_u8(h, 0),
        Some(BgCoord::Percent(p)) => {
            push_u8(h, 1);
            push_f32(h, p);
        }
        Some(BgCoord::Px(px)) => {
            push_u8(h, 2);
            push_f32(h, px);
        }
    };
    let push_dim = |h: &mut u64, d: BgSizeDim| match d {
        BgSizeDim::Auto => push_u8(h, 0),
        BgSizeDim::Percent(p) => {
            push_u8(h, 1);
            push_f32(h, p);
        }
        BgSizeDim::Px(px) => {
            push_u8(h, 2);
            push_f32(h, px);
        }
    };

    push_u8(&mut h, b.clip.map_or(0, |v| v as u8));
    push_u8(&mut h, b.origin.map_or(0, |v| v as u8));
    push_coord(&mut h, b.position_x());
    push_coord(&mut h, b.position_y());
    push_u8(&mut h, b.repeat.map_or(0, |v| v as u8));
    match b.size() {
        None => push_u8(&mut h, 0),
        Some(BgSize::Auto) => push_u8(&mut h, 1),
        Some(BgSize::Cover) => push_u8(&mut h, 2),
        Some(BgSize::Contain) => push_u8(&mut h, 3),
        Some(BgSize::Custom(dx, dy)) => {
            push_u8(&mut h, 4);
            push_dim(&mut h, dx);
            push_dim(&mut h, dy);
        }
    }
    push_u8(&mut h, b.image_kind.map_or(0, |v| v as u8));
    push_u8(&mut h, b.linear_dir.map_or(0, |v| v as u8));
    push_f32(&mut h, b.angle_deg.unwrap_or(f32::NAN));
    push_u8(&mut h, b.radial_shape.map_or(0, |v| v as u8));
    push_u8(&mut h, b.radial_extent.map_or(0, |v| v as u8));
    push_coord(&mut h, b.grad_at_x());
    push_coord(&mut h, b.grad_at_y());
    push_u8(&mut h, b.interp.map_or(0, |v| v as u8));
    push_color(&mut h, b.from_color());
    push_f32(&mut h, b.from_pos.unwrap_or(-1.0));
    push_color(&mut h, b.via_color());
    push_f32(&mut h, b.via_pos.unwrap_or(-1.0));
    push_color(&mut h, b.to_color());
    push_f32(&mut h, b.to_pos.unwrap_or(-1.0));
    push_u8(&mut h, b.stop_keywords);
    push_u8(&mut h, b.color_keyword.map_or(0, |v| v as u8 + 1));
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

/// Draws box shadow, solid background color (honoring `bg-clip-*`), and any CSS gradient
/// (`bg-linear-*`, `bg-radial*`, `bg-conic*`, `bg-size`, `bg-position`, `bg-repeat`, `bg-origin`,
/// and `bg-blend-*`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_background<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    viewport: Rectangle,
    own_scroll: Option<crate::snap_scroll::ScrollContext>,
    border_widths: [f32; 4],
    user_pad: Padding,
    eff_radius: ResolvedCorners,
    bg_color: Option<Color>,
    current_color: Color,
    shadow: Shadow,
    cold_bg: Option<&ColdBackground>,
    bg_arbitrary_image: Option<&str>,
    bg_blend: Option<BgBlendMode>,
    opacity: f32,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    let has_shadow = shadow.color.a > 0.0;
    let clip_mode = cold_bg.and_then(|b| b.clip).unwrap_or(BgClip::Border);
    let blend_mode = bg_blend.filter(|&m| m != BgBlendMode::Normal);
    let parsed_arbitrary_layers = bg_arbitrary_image.and_then(parse_css_paint_image_list);
    let has_parsed_layers = parsed_arbitrary_layers
        .as_ref()
        .is_some_and(|v| !v.is_empty());
    let has_grad = cold_bg.is_some_and(ColdBackground::has_gradient);
    let has_url_img = bg_arbitrary_image.is_some();
    let url_img_ready = bg_arbitrary_image
        .is_some_and(|raw| url_image::load_url_image_cached(raw).is_some());
    let blend_solid_with_grad = blend_mode.is_some()
        && bg_color.is_some()
        && (has_grad
            || parsed_arbitrary_layers
                .as_ref()
                .is_some_and(|v| v.iter().any(|l| matches!(l, PaintImageSpec::Gradient(_)))));
    let blend_solid_with_url = blend_mode.is_some() && bg_color.is_some() && url_img_ready;

    // Shadow is always cast from the border box regardless of background-clip.
    if has_shadow {
        let paint_solid_together =
            clip_mode == BgClip::Border && bg_color.is_some() && !has_grad && !has_url_img;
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

    let (clip_rect, clip_radii) = box_for_area(
        bounds,
        eff_radius,
        border_widths,
        user_pad,
        clip_mode == BgClip::Padding,
        clip_mode == BgClip::Content,
    );

    if clip_rect.width <= 0.0 || clip_rect.height <= 0.0 {
        return;
    }

    // Solid background-color layer (underneath background-image per CSS spec).
    // When `bg-blend-*` blends a gradient or URL image over `bg_color`, both layers are composited together below.
    if !blend_solid_with_grad && !blend_solid_with_url {
        if let Some(color) = bg_color {
            if color.a > 0.0 {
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
        }
    }

    let origin_mode = cold_bg.and_then(|b| b.origin).unwrap_or(BgOrigin::Padding);
    let (mut origin_rect, _) = box_for_area(
        bounds,
        eff_radius,
        border_widths,
        user_pad,
        origin_mode == BgOrigin::Padding,
        origin_mode == BgOrigin::Content,
    );

    // W3C CSS Backgrounds 3 `background-attachment` (`#90`):
    // - `bg-scroll` (default): anchored to the element's own origin box.
    // - `bg-local`: scrolls with the element's own inner scrolled contents (`-scroll_offset`).
    // - `bg-fixed`: anchored to the active viewport rectangle (compensating for any ancestor
    //   scroll translation so the background stays pinned to the viewport as the user scrolls).
    let attachment = cold_bg
        .and_then(|b| b.attachment)
        .unwrap_or(BgAttachment::Scroll);
    match attachment {
        BgAttachment::Scroll => {}
        BgAttachment::Local => {
            if let Some(sc) = own_scroll {
                origin_rect.x -= sc.scroll_offset.x;
                origin_rect.y -= sc.scroll_offset.y;
                // W3C CSS Backgrounds 3 `background-attachment: local`: span the element's
                // scrollable overflow area (`content_bounds`) so gradients scroll smoothly
                // with the inner contents without abrupt modulo wrap seams.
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

    let cur_iss = IssColor::rgba(
        (current_color.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (current_color.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (current_color.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (current_color.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    );

    let origin_off_x = origin_rect.x - clip_rect.x;
    let origin_off_y = origin_rect.y - clip_rect.y;
    let (tw, th, anchor_x, anchor_y, stride_x, stride_y, repeat) = resolve_tile_layout(
        cold_bg,
        origin_off_x,
        origin_off_y,
        origin_rect.width.max(1.0),
        origin_rect.height.max(1.0),
    );

    // Multi-layer typed BackgroundStack (`bg-[radial-gradient(...),linear-gradient(...)]`,
    // `bg-[repeating-linear-gradient(...)]`, `bg-[url(...)]` PNG/JPEG/WebP/SVG).
    if has_parsed_layers {
        if let Some(specs) = parsed_arbitrary_layers {
            let layers: Vec<PaintImage> = specs
                .iter()
                .map(|spec| match spec {
                    PaintImageSpec::Gradient(gs) => {
                        PaintImage::Gradient(resolve_gradient_to_concrete(gs, tw, th, cur_iss))
                    }
                    PaintImageSpec::Image(src) => PaintImage::Image(resolve_image_source(src)),
                })
                .collect();

            // Paint back-to-front per CSS Backgrounds Level 3 (index 0 = topmost).
            let bottom_idx = layers.len().saturating_sub(1);
            for (idx, layer) in layers.iter().enumerate().rev() {
                let layer_blend = if idx == bottom_idx {
                    bg_color.zip(blend_mode)
                } else {
                    None
                };
                match layer {
                    PaintImage::Image(src) => {
                        if let Some(img) = url_image::load_resolved_image_cached(src) {
                            url_image::draw_cached_image_layer(
                                renderer,
                                &img,
                                cold_bg,
                                clip_rect,
                                clip_radii,
                                origin_rect,
                                layer_blend,
                                opacity,
                            );
                        }
                    }
                    PaintImage::Gradient(grad) => {
                        draw_concrete_gradient_layer(
                            renderer,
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
                            layer_blend,
                            opacity,
                        );
                    }
                }
            }
            return;
        }
    }

    if let Some(raw_img) = bg_arbitrary_image {
        let url_blend_base = bg_color.zip(blend_mode);
        if url_image::draw_url_background(
            renderer,
            raw_img,
            cold_bg,
            clip_rect,
            clip_radii,
            origin_rect,
            url_blend_base,
            opacity,
        ) {
            return;
        }
    }

    let Some(cb) = cold_bg else {
        return;
    };
    if !cb.has_gradient() {
        return;
    }

    let blend_base = if blend_solid_with_grad {
        Some((bg_color.unwrap(), blend_mode.unwrap()))
    } else {
        None
    };

    // Fast path for cardinal sRGB linear gradient on software/tiny-skia renderer.
    #[cfg(feature = "wgpu")]
    let is_wgpu = crate::gpu::is_wgpu_renderer(renderer);
    #[cfg(not(feature = "wgpu"))]
    let is_wgpu = false;

    if !is_wgpu && !blend_solid_with_grad {
        if let Some(linear) =
            try_native_cardinal_linear(cb, clip_rect, origin_rect, current_color, opacity)
        {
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
                Background::Gradient(Gradient::Linear(linear)),
            );
            return;
        }
    }

    if let Some(grad) = resolve_cold_bg_gradient_to_concrete(cb, tw, th, cur_iss) {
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
            blend_base,
            opacity,
        );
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
    ) else {
        return;
    };
    let snapped_x = clip_rect.x.round();
    let snapped_y = clip_rect.y.round();
    let snapped_w = (clip_rect.x + clip_rect.width).round() - snapped_x;
    let snapped_h = (clip_rect.y + clip_rect.height).round() - snapped_y;
    let draw_rect = Rectangle {
        x: snapped_x,
        y: snapped_y,
        width: snapped_w.max(1.0),
        height: snapped_h.max(1.0),
    };
    renderer.draw_image(
        adv_image::Image::new(handle)
            .filter_method(adv_image::FilterMethod::Nearest)
            .snap(true),
        draw_rect,
        draw_rect,
    );
}

#[inline]
fn rects_match(a: Rectangle, b: Rectangle) -> bool {
    (a.x - b.x).abs() < 0.25
        && (a.y - b.y).abs() < 0.25
        && (a.width - b.width).abs() < 0.25
        && (a.height - b.height).abs() < 0.25
}

fn try_native_cardinal_linear(
    cb: &ColdBackground,
    clip_rect: Rectangle,
    origin_rect: Rectangle,
    current_color: Color,
    opacity: f32,
) -> Option<Linear> {
    if !rects_match(clip_rect, origin_rect) {
        return None;
    }
    if matches!(cb.size(), Some(BgSize::Custom(_, _))) {
        return None;
    }
    if cb.position_x().is_some() || cb.position_y().is_some() {
        return None;
    }
    if matches!(cb.repeat, Some(BgRepeat::Space | BgRepeat::Round)) {
        return None;
    }

    // `iced_tiny_skia` interpolates native linear gradients strictly in sRGB.
    // Route OKLab / OKLCH / HSL through the cached 256-entry exact CSS Color 4 LUT
    // so curved polar/perceptual trajectories have 0 piecewise-sRGB chord error.
    let interp = cb.interp.unwrap_or(GradientInterp::Oklab);
    if interp != GradientInterp::Srgb {
        return None;
    }

    let deg: f32 = match cb.image_kind? {
        BgImageKind::LinearDir => match cb.linear_dir? {
            GradientDirection::ToT => 0.0,
            GradientDirection::ToR => 90.0,
            GradientDirection::ToB => 180.0,
            GradientDirection::ToL => 270.0,
            _ => return None,
        },
        BgImageKind::LinearAngle => {
            let d = cb.angle_deg.unwrap_or(180.0).rem_euclid(360.0);
            if (d - 0.0).abs() < 1e-3 || (d - 360.0).abs() < 1e-3 {
                0.0
            } else if (d - 90.0).abs() < 1e-3 {
                90.0
            } else if (d - 180.0).abs() < 1e-3 {
                180.0
            } else if (d - 270.0).abs() < 1e-3 {
                270.0
            } else {
                return None;
            }
        }
        _ => return None,
    };

    let (stops, stop_len) = build_stop_list(cb, current_color);
    if has_wide_gamut_stop(&stops[..stop_len]) {
        return None;
    }
    let mut linear = Linear::new(Radians(deg.to_radians()));
    for &(pos, rgba) in &stops[..stop_len] {
        let a = (rgba[3] * opacity).clamp(0.0, 1.0);
        linear = linear.add_stop(pos.clamp(0.0, 1.0), Color::from_rgba(rgba[0], rgba[1], rgba[2], a));
    }
    Some(linear)
}

const MAX_RASTER_DIM: u32 = 4096;

fn hash_concrete_gradient(grad: &ConcreteGradient) -> u64 {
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
) -> Option<widget_image::Handle> {
    if !clip_rect.width.is_finite()
        || !clip_rect.height.is_finite()
        || clip_rect.width <= 0.0
        || clip_rect.height <= 0.0
    {
        return None;
    }
    let w = clip_rect.width.round().clamp(1.0, MAX_RASTER_DIM as f32) as u32;
    let h = clip_rect.height.round().clamp(1.0, MAX_RASTER_DIM as f32) as u32;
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

    let clip_radii_arr = clip_radii.to_array();
    let key = BgCacheKey {
        w,
        h,
        clip_radii_bits: [
            f32_q(clip_radii_arr[0]),
            f32_q(clip_radii_arr[1]),
            f32_q(clip_radii_arr[2]),
            f32_q(clip_radii_arr[3]),
        ],
        origin_off_x_bits: f32_q(anchor_x),
        origin_off_y_bits: f32_q(anchor_y),
        origin_w_bits: f32_q(tw),
        origin_h_bits: f32_q(th),
        opacity_bits: f32_q(opacity),
        spec_hash,
    };

    BG_RASTER_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(handle) = cache.get(key) {
            return Some(handle);
        }
        let pixels = rasterize_concrete_gradient_rgba(
            grad,
            w,
            h,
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
