//! Modular background & CSS gradient renderer for ISS (`Section 6: Backgrounds #90..#97`).
//!
//! - Uses zero-allocation native `iced::Background::Gradient(Gradient::Linear)` for cardinal
//!   full-box sRGB linear gradients (where `iced_tiny_skia` matches CSS sRGB exactly).
//! - Uses a bounded LRU thread-local RGBA cache (`iced::widget::image::Handle::from_rgba`) with
//!   a 256-entry exact CSS Color 4 LUT for OKLab/OKLCH/HSL gradients, diagonal/arbitrary-angle
//!   linear gradients (exact CSS `|W sin θ| + |H cos θ|` line length), radial gradients, conic
//!   gradients, `bg-size`, `bg-position`, `bg-repeat`, `bg-origin`, `bg-clip-padding` /
//!   `bg-clip-content`, and analytical SDF anti-aliased rounded corners.

use std::cell::RefCell;
use std::f32::consts::TAU;

use iced::advanced::image as adv_image;
use iced::advanced::renderer;
use iced::border::Border;
use iced::gradient::Linear;
use iced::widget::image as widget_image;
use iced::{Background, Color, Gradient, Padding, Radians, Rectangle, Shadow};

use iss_core::{
    BgBlendMode, BgClip, BgCoord, BgImageKind, BgOrigin, BgRepeat, BgSize, BgSizeDim,
    ColdBackground, GradientDirection, GradientInterp, IssColor, RadialExtent, RadialShape,
};

use crate::decorators::corners_to_radius;

const MAX_BG_CACHE_ENTRIES: usize = 64;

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
}

thread_local! {
    static BG_RASTER_CACHE: RefCell<Vec<CachedBgEntry>> = const { RefCell::new(Vec::new()) };
}

#[inline]
fn f32_q(v: f32) -> u32 {
    (v * 16.0).round().to_bits()
}

fn fnv1a_u64(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
}

fn hash_cold_bg(b: &ColdBackground) -> u64 {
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
    h
}

/// Computes the inset rectangle and concentric corner radii for a given box inset `[t, r, b, l]`.
#[inline]
fn inset_rect_and_radii(
    bounds: Rectangle,
    radii: [f32; 4],
    inset: [f32; 4],
) -> (Rectangle, [f32; 4]) {
    let [t, r, b, l] = inset;
    let rect = Rectangle {
        x: bounds.x + l,
        y: bounds.y + t,
        width: (bounds.width - l - r).max(0.0),
        height: (bounds.height - t - b).max(0.0),
    };
    let out_r = [
        (radii[0] - t.max(l)).max(0.0),
        (radii[1] - t.max(r)).max(0.0),
        (radii[2] - b.max(r)).max(0.0),
        (radii[3] - b.max(l)).max(0.0),
    ];
    (rect, out_r)
}

#[inline]
fn box_for_area(
    bounds: Rectangle,
    radii: [f32; 4],
    border_widths: [f32; 4],
    user_pad: Padding,
    is_padding: bool,
    is_content: bool,
) -> (Rectangle, [f32; 4]) {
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
    border_widths: [f32; 4],
    user_pad: Padding,
    eff_radius: [f32; 4],
    bg_color: Option<Color>,
    shadow: Shadow,
    cold_bg: Option<&ColdBackground>,
    bg_blend: Option<BgBlendMode>,
    opacity: f32,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    let has_shadow = shadow.color.a > 0.0;
    let clip_mode = cold_bg.and_then(|b| b.clip).unwrap_or(BgClip::Border);
    let blend_mode = bg_blend.filter(|&m| m != BgBlendMode::Normal);
    let has_grad = cold_bg.is_some_and(ColdBackground::has_gradient);
    let blend_solid_with_grad = blend_mode.is_some() && bg_color.is_some() && has_grad;

    // Shadow is always cast from the border box regardless of background-clip.
    if has_shadow {
        let paint_solid_together = clip_mode == BgClip::Border && bg_color.is_some() && !has_grad;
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
    // When `bg-blend-*` blends a gradient over `bg_color`, both layers are composited together below.
    if !blend_solid_with_grad {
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
                    },
                    Background::Color(color),
                );
            }
        }
    }

    let Some(cb) = cold_bg else {
        return;
    };
    if !cb.has_gradient() {
        return;
    }

    let origin_mode = cb.origin.unwrap_or(BgOrigin::Padding);
    let (origin_rect, _) = box_for_area(
        bounds,
        eff_radius,
        border_widths,
        user_pad,
        origin_mode == BgOrigin::Padding,
        origin_mode == BgOrigin::Content,
    );

    // Fast path: cardinal linear gradient filling the exact clip box with no tiling/offset/blending.
    if !blend_solid_with_grad {
        if let Some(linear) = try_native_cardinal_linear(cb, clip_rect, origin_rect, opacity) {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: clip_rect,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: corners_to_radius(clip_radii),
                    },
                    shadow: Shadow::default(),
                },
                Background::Gradient(Gradient::Linear(linear)),
            );
            return;
        }
    }

    let blend_base = if blend_solid_with_grad {
        Some((bg_color.unwrap(), blend_mode.unwrap()))
    } else {
        None
    };

    // Full analytical rasterized path with bounded thread-local handle cache.
    let handle = get_or_rasterize_bg(cb, clip_rect, clip_radii, origin_rect, blend_base, opacity);
    let snapped_x = clip_rect.x.round();
    let snapped_y = clip_rect.y.round();
    let snapped_w = (clip_rect.x + clip_rect.width).round() - snapped_x;
    let snapped_h = (clip_rect.y + clip_rect.height).round() - snapped_y;
    renderer.draw_image(
        adv_image::Image::new(handle)
            .filter_method(adv_image::FilterMethod::Nearest)
            .snap(true),
        Rectangle {
            x: snapped_x,
            y: snapped_y,
            width: snapped_w.max(1.0),
            height: snapped_h.max(1.0),
        },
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

    let (stops, stop_len) = build_stop_list(cb);
    let mut linear = Linear::new(Radians(deg.to_radians()));
    for &(pos, rgba) in &stops[..stop_len] {
        let a = (rgba[3] * opacity).clamp(0.0, 1.0);
        linear = linear.add_stop(pos.clamp(0.0, 1.0), Color::from_rgba(rgba[0], rgba[1], rgba[2], a));
    }
    Some(linear)
}

fn get_or_rasterize_bg(
    cb: &ColdBackground,
    clip_rect: Rectangle,
    clip_radii: [f32; 4],
    origin_rect: Rectangle,
    blend_base: Option<(Color, BgBlendMode)>,
    opacity: f32,
) -> widget_image::Handle {
    let w = clip_rect.width.round().max(1.0) as u32;
    let h = clip_rect.height.round().max(1.0) as u32;
    let origin_off_x = origin_rect.x - clip_rect.x;
    let origin_off_y = origin_rect.y - clip_rect.y;

    let mut spec_hash = hash_cold_bg(cb);
    if let Some((bc, bm)) = blend_base {
        fnv1a_u64(&mut spec_hash, &[1, bm as u8]);
        fnv1a_u64(&mut spec_hash, &f32_q(bc.r).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(bc.g).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(bc.b).to_le_bytes());
        fnv1a_u64(&mut spec_hash, &f32_q(bc.a).to_le_bytes());
    }

    let key = BgCacheKey {
        w,
        h,
        clip_radii_bits: [
            f32_q(clip_radii[0]),
            f32_q(clip_radii[1]),
            f32_q(clip_radii[2]),
            f32_q(clip_radii[3]),
        ],
        origin_off_x_bits: f32_q(origin_off_x),
        origin_off_y_bits: f32_q(origin_off_y),
        origin_w_bits: f32_q(origin_rect.width),
        origin_h_bits: f32_q(origin_rect.height),
        opacity_bits: f32_q(opacity),
        spec_hash,
    };

    BG_RASTER_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(pos) = cache.iter().position(|e| e.key == key) {
            let last = cache.len() - 1;
            if pos != last {
                cache[pos..].rotate_left(1);
            }
            return cache[last].handle.clone();
        }
        let pixels = rasterize_gradient_rgba(
            cb,
            w,
            h,
            clip_radii,
            origin_off_x,
            origin_off_y,
            origin_rect.width.max(1.0),
            origin_rect.height.max(1.0),
            blend_base,
            opacity,
        );
        let handle = widget_image::Handle::from_rgba(w, h, pixels);
        if cache.len() >= MAX_BG_CACHE_ENTRIES {
            cache.remove(0);
        }
        cache.push(CachedBgEntry {
            key,
            handle: handle.clone(),
        });
        handle
    })
}

/// Evaluates analytical rounded-rectangle signed distance (`< 0` inside, `> 0` outside).
#[inline]
fn rounded_rect_sdf(px: f32, py: f32, w: f32, h: f32, radii: [f32; 4]) -> f32 {
    let half_w = w * 0.5;
    let half_h = h * 0.5;
    let max_r = half_w.min(half_h);
    let qx = px - half_w;
    let qy = py - half_h;

    let r = if qx < 0.0 {
        if qy < 0.0 {
            radii[0]
        } else {
            radii[3]
        }
    } else if qy < 0.0 {
        radii[1]
    } else {
        radii[2]
    }
    .min(max_r)
    .max(0.0);

    let bx = half_w - r;
    let by = half_h - r;
    let dx = qx.abs() - bx;
    let dy = qy.abs() - by;
    let out_d = (dx.max(0.0) * dx.max(0.0) + dy.max(0.0) * dy.max(0.0)).sqrt();
    let in_d = dx.max(dy).min(0.0);
    out_d + in_d - r
}

#[allow(clippy::too_many_arguments)]
fn rasterize_gradient_rgba(
    cb: &ColdBackground,
    w: u32,
    h: u32,
    clip_radii: [f32; 4],
    origin_off_x: f32,
    origin_off_y: f32,
    origin_w: f32,
    origin_h: f32,
    blend_base: Option<(Color, BgBlendMode)>,
    opacity: f32,
) -> Vec<u8> {
    let wf = w as f32;
    let hf = h as f32;
    let has_radii = clip_radii[0] > 0.0 || clip_radii[1] > 0.0 || clip_radii[2] > 0.0 || clip_radii[3] > 0.0;

    // Resolve tile size from `background-size`.
    let (raw_tw, raw_th) = match cb.size() {
        None | Some(BgSize::Auto | BgSize::Cover | BgSize::Contain) => (origin_w, origin_h),
        Some(BgSize::Custom(dx, dy)) => {
            let tw = match dx {
                BgSizeDim::Auto => origin_w,
                BgSizeDim::Px(px) => px,
                BgSizeDim::Percent(p) => origin_w * (p / 100.0),
            };
            let th = match dy {
                BgSizeDim::Auto => origin_h,
                BgSizeDim::Px(px) => px,
                BgSizeDim::Percent(p) => origin_h * (p / 100.0),
            };
            (tw.max(1.0), th.max(1.0))
        }
    };

    let repeat = cb.repeat.unwrap_or(BgRepeat::Repeat);
    let (tw, th, space_gap_x, space_gap_y) = match repeat {
        BgRepeat::Round => {
            let nx = (origin_w / raw_tw).round().max(1.0);
            let ny = (origin_h / raw_th).round().max(1.0);
            (origin_w / nx, origin_h / ny, 0.0, 0.0)
        }
        BgRepeat::Space => {
            let nx = (origin_w / raw_tw).floor();
            let ny = (origin_h / raw_th).floor();
            let gx = if nx >= 2.0 {
                (origin_w - nx * raw_tw) / (nx - 1.0)
            } else {
                0.0
            };
            let gy = if ny >= 2.0 {
                (origin_h - ny * raw_th) / (ny - 1.0)
            } else {
                0.0
            };
            (raw_tw, raw_th, gx, gy)
        }
        _ => (raw_tw, raw_th, 0.0, 0.0),
    };

    // Resolve tile position (`background-position`, CSS default `0% 0%`).
    let (pos_x, pos_y) = if repeat == BgRepeat::Space {
        let nx = (origin_w / tw).floor();
        let ny = (origin_h / th).floor();
        let px = if nx >= 2.0 {
            0.0
        } else {
            cb.position_x()
                .unwrap_or(BgCoord::Percent(0.0))
                .resolve_position(origin_w, tw)
        };
        let py = if ny >= 2.0 {
            0.0
        } else {
            cb.position_y()
                .unwrap_or(BgCoord::Percent(0.0))
                .resolve_position(origin_h, th)
        };
        (px, py)
    } else {
        let px = cb
            .position_x()
            .unwrap_or(BgCoord::Percent(0.0))
            .resolve_position(origin_w, tw);
        let py = cb
            .position_y()
            .unwrap_or(BgCoord::Percent(0.0))
            .resolve_position(origin_h, th);
        (px, py)
    };

    let anchor_x = origin_off_x + pos_x;
    let anchor_y = origin_off_y + pos_y;
    let stride_x = tw + space_gap_x;
    let stride_y = th + space_gap_y;

    let (stops_arr, stop_len) = build_stop_list(cb);
    let stops = &stops_arr[..stop_len];
    let interp = cb.interp.unwrap_or(GradientInterp::Oklab);
    let kind = cb.image_kind.unwrap_or(BgImageKind::None);

    // Precompute linear / radial / conic parameters for the tile `(tw, th)`.
    let (lin_rx, lin_ry, lin_inv_2d) = match kind {
        BgImageKind::LinearDir => {
            let (rx, ry) = match cb.linear_dir.unwrap_or(GradientDirection::ToB) {
                GradientDirection::ToT => (0.0f32, -1.0f32),
                GradientDirection::ToB => (0.0, 1.0),
                GradientDirection::ToR => (1.0, 0.0),
                GradientDirection::ToL => (-1.0, 0.0),
                GradientDirection::ToTr => {
                    let l = (tw * tw + th * th).sqrt().max(1e-4);
                    (th / l, -tw / l)
                }
                GradientDirection::ToBr => {
                    let l = (tw * tw + th * th).sqrt().max(1e-4);
                    (th / l, tw / l)
                }
                GradientDirection::ToBl => {
                    let l = (tw * tw + th * th).sqrt().max(1e-4);
                    (-th / l, tw / l)
                }
                GradientDirection::ToTl => {
                    let l = (tw * tw + th * th).sqrt().max(1e-4);
                    (-th / l, -tw / l)
                }
            };
            let d = (tw * 0.5) * rx.abs() + (th * 0.5) * ry.abs();
            (rx, ry, 1.0 / (2.0 * d).max(1e-4))
        }
        BgImageKind::LinearAngle => {
            let rad = cb.angle_deg.unwrap_or(180.0).to_radians();
            let rx = rad.sin();
            let ry = -rad.cos();
            let d = (tw * 0.5) * rx.abs() + (th * 0.5) * ry.abs();
            (rx, ry, 1.0 / (2.0 * d).max(1e-4))
        }
        _ => (0.0, 1.0, 1.0),
    };

    let grad_cx = cb
        .grad_at_x()
        .map_or(tw * 0.5, |c| c.resolve_origin(tw));
    let grad_cy = cb
        .grad_at_y()
        .map_or(th * 0.5, |c| c.resolve_origin(th));

    let (rad_inv_rx, rad_inv_ry) = if kind == BgImageKind::Radial {
        let dx_l = grad_cx.abs();
        let dx_r = (tw - grad_cx).abs();
        let dy_t = grad_cy.abs();
        let dy_b = (th - grad_cy).abs();
        let dx_min = dx_l.min(dx_r);
        let dx_max = dx_l.max(dx_r);
        let dy_min = dy_t.min(dy_b);
        let dy_max = dy_t.max(dy_b);
        let shape = cb.radial_shape.unwrap_or(RadialShape::Ellipse);
        let extent = cb.radial_extent.unwrap_or(RadialExtent::FarthestCorner);
        let (rx, ry) = match (shape, extent) {
            (RadialShape::Circle, RadialExtent::ClosestSide) => {
                let r = dx_min.min(dy_min);
                (r, r)
            }
            (RadialShape::Circle, RadialExtent::FarthestSide) => {
                let r = dx_max.max(dy_max);
                (r, r)
            }
            (RadialShape::Circle, RadialExtent::ClosestCorner) => {
                let r = (dx_min * dx_min + dy_min * dy_min).sqrt();
                (r, r)
            }
            (RadialShape::Circle, RadialExtent::FarthestCorner) => {
                let r = (dx_max * dx_max + dy_max * dy_max).sqrt();
                (r, r)
            }
            (RadialShape::Ellipse, RadialExtent::ClosestSide) => (dx_min, dy_min),
            (RadialShape::Ellipse, RadialExtent::FarthestSide) => (dx_max, dy_max),
            (RadialShape::Ellipse, RadialExtent::ClosestCorner) => {
                let s = std::f32::consts::SQRT_2;
                (dx_min * s, dy_min * s)
            }
            (RadialShape::Ellipse, RadialExtent::FarthestCorner) => {
                let s = std::f32::consts::SQRT_2;
                (dx_max * s, dy_max * s)
            }
        };
        (1.0 / rx.max(1e-4), 1.0 / ry.max(1e-4))
    } else {
        (1.0, 1.0)
    };

    let conic_from_rad = cb.angle_deg.unwrap_or(0.0).to_radians();

    // Precompute 256-entry LUT for fast, exact interpolation per pixel!
    let mut lut = [[0.0f32; 4]; 257];
    for (i, slot) in lut.iter_mut().enumerate() {
        let t = (i as f32) / 256.0;
        *slot = eval_stops(stops, t, interp);
    }

    let mut out = vec![0u8; (w * h * 4) as usize];

    for py in 0..h {
        let y = py as f32 + 0.5;
        let ry = y - anchor_y;

        let ty_opt = match repeat {
            BgRepeat::Repeat | BgRepeat::Round | BgRepeat::RepeatY => Some(ry.rem_euclid(th)),
            BgRepeat::NoRepeat | BgRepeat::RepeatX => {
                if ry >= 0.0 && ry < th {
                    Some(ry)
                } else {
                    None
                }
            }
            BgRepeat::Space => {
                if space_gap_y > 0.0 {
                    let m = ry.rem_euclid(stride_y);
                    (m < th).then_some(m)
                } else if ry >= 0.0 && ry < th {
                    Some(ry)
                } else {
                    None
                }
            }
        };

        let Some(ty) = ty_opt else {
            if let Some((bc, _)) = blend_base {
                let row_base = (py * w * 4) as usize;
                for px in 0..w {
                    let x = px as f32 + 0.5;
                    let cov = if has_radii {
                        (0.5 - rounded_rect_sdf(x, y, wf, hf, clip_radii)).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    if cov <= 0.0 {
                        continue;
                    }
                    let off = row_base + (px * 4) as usize;
                    out[off] = (bc.r.clamp(0.0, 1.0) * 255.0).round() as u8;
                    out[off + 1] = (bc.g.clamp(0.0, 1.0) * 255.0).round() as u8;
                    out[off + 2] = (bc.b.clamp(0.0, 1.0) * 255.0).round() as u8;
                    out[off + 3] = ((bc.a * cov * opacity).clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
            continue;
        };

        let row_base = (py * w * 4) as usize;
        for px in 0..w {
            let x = px as f32 + 0.5;
            let cov = if has_radii {
                let d = rounded_rect_sdf(x, y, wf, hf, clip_radii);
                (0.5 - d).clamp(0.0, 1.0)
            } else {
                1.0
            };
            if cov <= 0.0 {
                continue;
            }

            let rx = x - anchor_x;
            let tx_opt = match repeat {
                BgRepeat::Repeat | BgRepeat::Round | BgRepeat::RepeatX => Some(rx.rem_euclid(tw)),
                BgRepeat::NoRepeat | BgRepeat::RepeatY => {
                    if rx >= 0.0 && rx < tw {
                        Some(rx)
                    } else {
                        None
                    }
                }
                BgRepeat::Space => {
                    if space_gap_x > 0.0 {
                        let m = rx.rem_euclid(stride_x);
                        (m < tw).then_some(m)
                    } else if rx >= 0.0 && rx < tw {
                        Some(rx)
                    } else {
                        None
                    }
                }
            };

            let Some(tx) = tx_opt else {
                if let Some((bc, _)) = blend_base {
                    let off = row_base + (px * 4) as usize;
                    out[off] = (bc.r.clamp(0.0, 1.0) * 255.0).round() as u8;
                    out[off + 1] = (bc.g.clamp(0.0, 1.0) * 255.0).round() as u8;
                    out[off + 2] = (bc.b.clamp(0.0, 1.0) * 255.0).round() as u8;
                    out[off + 3] = ((bc.a * cov * opacity).clamp(0.0, 1.0) * 255.0).round() as u8;
                }
                continue;
            };

            let t = match kind {
                BgImageKind::LinearDir | BgImageKind::LinearAngle => {
                    let dx = tx - tw * 0.5;
                    let dy = ty - th * 0.5;
                    0.5 + (dx * lin_rx + dy * lin_ry) * lin_inv_2d
                }
                BgImageKind::Radial => {
                    let nx = (tx - grad_cx) * rad_inv_rx;
                    let ny = (ty - grad_cy) * rad_inv_ry;
                    (nx * nx + ny * ny).sqrt()
                }
                BgImageKind::Conic => {
                    let dx = tx - grad_cx;
                    let dy = ty - grad_cy;
                    // Guard exact center against IEEE-754 `0.0_f32.atan2(-0.0) == +PI`.
                    let a = if dx == 0.0 && dy == 0.0 {
                        0.0
                    } else {
                        dx.atan2(-dy)
                    };
                    (a - conic_from_rad).rem_euclid(TAU) / TAU
                }
                _ => 0.0,
            };

            let clamped = t.clamp(0.0, 1.0);
            let scaled = clamped * 256.0;
            let idx = (scaled as usize).min(255);
            let frac = scaled - idx as f32;
            let c0 = lut[idx];
            let c1 = lut[idx + 1];
            let gr = c0[0] + (c1[0] - c0[0]) * frac;
            let gg = c0[1] + (c1[1] - c0[1]) * frac;
            let gb = c0[2] + (c1[2] - c0[2]) * frac;
            let ga = c0[3] + (c1[3] - c0[3]) * frac;

            let (r, g, b, a) = if let Some((bc, bm)) = blend_base {
                let res = crate::effects::blend_rgba(
                    crate::effects::bg_to_mix_blend(bm),
                    [bc.r, bc.g, bc.b, bc.a],
                    [gr, gg, gb, ga],
                );
                (res[0], res[1], res[2], res[3] * cov * opacity)
            } else {
                (gr, gg, gb, ga * cov * opacity)
            };

            let off = row_base + (px * 4) as usize;
            out[off] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
            out[off + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
            out[off + 2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
            out[off + 3] = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }

    out
}

#[inline]
fn color_to_rgba_f32(c: IssColor) -> [f32; 4] {
    [
        f32::from(c.r) / 255.0,
        f32::from(c.g) / 255.0,
        f32::from(c.b) / 255.0,
        f32::from(c.a) / 255.0,
    ]
}

fn build_stop_list(cb: &ColdBackground) -> ([(f32, [f32; 4]); 3], usize) {
    let from_c = color_to_rgba_f32(cb.from_color().unwrap_or(IssColor::TRANSPARENT));
    let to_c = color_to_rgba_f32(cb.to_color().unwrap_or(IssColor::TRANSPARENT));
    let from_p = cb.from_pos.get().map_or(0.0, |p| (p / 100.0).clamp(0.0, 1.0));
    let to_p = cb.to_pos.get().map_or(1.0, |p| (p / 100.0).clamp(0.0, 1.0));

    let mut stops = [(0.0f32, [0.0f32; 4]); 3];
    stops[0] = (from_p, from_c);
    if let Some(vc) = cb.via_color() {
        let via_p = cb
            .via_pos
            .get()
            .map_or((from_p + to_p) * 0.5, |p| (p / 100.0).clamp(0.0, 1.0));
        stops[1] = (via_p, color_to_rgba_f32(vc));
        stops[2] = (to_p, to_c);
        (stops, 3)
    } else {
        stops[1] = (to_p, to_c);
        (stops, 2)
    }
}

/// Evaluates the exact CSS gradient color at point `(px, py)` inside `bounds` with zero heap
/// allocations. Used by `ExtendedText` to render `bg-clip-text` gradient text.
pub(crate) fn sample_bg_gradient_color(
    cb: &ColdBackground,
    bounds: Rectangle,
    px: f32,
    py: f32,
    opacity: f32,
) -> Color {
    let tw = bounds.width.max(1.0);
    let th = bounds.height.max(1.0);
    let tx = (px - bounds.x).clamp(0.0, tw);
    let ty = (py - bounds.y).clamp(0.0, th);
    let (stops_arr, stop_len) = build_stop_list(cb);
    let stops = &stops_arr[..stop_len];
    let interp = cb.interp.unwrap_or(GradientInterp::Oklab);
    let kind = cb.image_kind.unwrap_or(BgImageKind::None);

    let t = match kind {
        BgImageKind::LinearDir => {
            let (rx, ry) = match cb.linear_dir.unwrap_or(GradientDirection::ToB) {
                GradientDirection::ToT => (0.0f32, -1.0f32),
                GradientDirection::ToB => (0.0, 1.0),
                GradientDirection::ToR => (1.0, 0.0),
                GradientDirection::ToL => (-1.0, 0.0),
                GradientDirection::ToTr => {
                    let l = (tw * tw + th * th).sqrt().max(1e-4);
                    (th / l, -tw / l)
                }
                GradientDirection::ToBr => {
                    let l = (tw * tw + th * th).sqrt().max(1e-4);
                    (th / l, tw / l)
                }
                GradientDirection::ToBl => {
                    let l = (tw * tw + th * th).sqrt().max(1e-4);
                    (-th / l, tw / l)
                }
                GradientDirection::ToTl => {
                    let l = (tw * tw + th * th).sqrt().max(1e-4);
                    (-th / l, -tw / l)
                }
            };
            let d = (tw * 0.5) * rx.abs() + (th * 0.5) * ry.abs();
            let inv_2d = 1.0 / (2.0 * d).max(1e-4);
            0.5 + ((tx - tw * 0.5) * rx + (ty - th * 0.5) * ry) * inv_2d
        }
        BgImageKind::LinearAngle => {
            let rad = cb.angle_deg.unwrap_or(180.0).to_radians();
            let rx = rad.sin();
            let ry = -rad.cos();
            let d = (tw * 0.5) * rx.abs() + (th * 0.5) * ry.abs();
            let inv_2d = 1.0 / (2.0 * d).max(1e-4);
            0.5 + ((tx - tw * 0.5) * rx + (ty - th * 0.5) * ry) * inv_2d
        }
        BgImageKind::Radial => {
            let cx = cb.grad_at_x().map_or(tw * 0.5, |c| c.resolve_origin(tw));
            let cy = cb.grad_at_y().map_or(th * 0.5, |c| c.resolve_origin(th));
            let rx = cx.abs().max((tw - cx).abs()).max(1e-4) * std::f32::consts::SQRT_2;
            let ry = cy.abs().max((th - cy).abs()).max(1e-4) * std::f32::consts::SQRT_2;
            let nx = (tx - cx) / rx;
            let ny = (ty - cy) / ry;
            (nx * nx + ny * ny).sqrt()
        }
        BgImageKind::Conic => {
            let cx = cb.grad_at_x().map_or(tw * 0.5, |c| c.resolve_origin(tw));
            let cy = cb.grad_at_y().map_or(th * 0.5, |c| c.resolve_origin(th));
            let dx = tx - cx;
            let dy = ty - cy;
            let a = if dx == 0.0 && dy == 0.0 { 0.0 } else { dx.atan2(-dy) };
            let from_rad = cb.angle_deg.unwrap_or(0.0).to_radians();
            (a - from_rad).rem_euclid(TAU) / TAU
        }
        _ => 0.0,
    };

    let rgba = eval_stops(stops, t.clamp(0.0, 1.0), interp);
    Color::from_rgba(rgba[0], rgba[1], rgba[2], (rgba[3] * opacity).clamp(0.0, 1.0))
}

fn eval_stops(stops: &[(f32, [f32; 4])], t: f32, interp: GradientInterp) -> [f32; 4] {
    if stops.is_empty() {
        return [0.0; 4];
    }
    if t <= stops[0].0 {
        return stops[0].1;
    }
    let last = stops.len() - 1;
    if t >= stops[last].0 {
        return stops[last].1;
    }
    for i in 0..last {
        let (p0, c0) = stops[i];
        let (p1, c1) = stops[i + 1];
        if t <= p1 {
            let span = (p1 - p0).max(1e-6);
            let local_t = ((t - p0) / span).clamp(0.0, 1.0);
            return interpolate_color(c0, c1, local_t, interp);
        }
    }
    stops[last].1
}

// --- Exact CSS Color 4 Color Space Conversions (sRGB / OKLab / OKLCH / HSL) ---

#[inline]
fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Björn Ottosson's exact sRGB -> OKLab transform (matches Chromium/Skia `in oklab`).
#[inline]
fn srgb_to_oklab(r: f32, g: f32, b: f32) -> [f32; 3] {
    let lr = srgb_to_linear(r);
    let lg = srgb_to_linear(g);
    let lb = srgb_to_linear(b);

    let l = (0.412_221_46 * lr + 0.536_332_55 * lg + 0.051_445_995 * lb).cbrt();
    let m = (0.211_903_5 * lr + 0.680_699_5 * lg + 0.107_396_96 * lb).cbrt();
    let s = (0.088_302_46 * lr + 0.281_718_85 * lg + 0.629_978_7 * lb).cbrt();

    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

#[inline]
fn oklab_to_srgb(l_in: f32, a_in: f32, b_in: f32) -> [f32; 3] {
    let l_ = l_in + 0.396_337_78 * a_in + 0.215_803_76 * b_in;
    let m_ = l_in - 0.105_561_346 * a_in - 0.063_854_17 * b_in;
    let s_ = l_in - 0.089_484_18 * a_in - 1.291_485_5 * b_in;

    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;

    let lr = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s;
    let lg = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s;
    let lb = -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s;

    [linear_to_srgb(lr), linear_to_srgb(lg), linear_to_srgb(lb)]
}

fn srgb_to_hsl(r: f32, g: f32, b: f32) -> [f32; 3] {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    let d = max - min;
    if d < 1e-6 {
        return [0.0, 0.0, l];
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let mut h = if (max - r).abs() < 1e-6 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-6 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h *= 60.0;
    [h, s, l]
}

fn hsl_to_srgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    let h = h.rem_euclid(360.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c * 0.5;
    let (r1, g1, b1) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    [
        (r1 + m).clamp(0.0, 1.0),
        (g1 + m).clamp(0.0, 1.0),
        (b1 + m).clamp(0.0, 1.0),
    ]
}

#[derive(Clone, Copy)]
enum HueMode {
    Shorter,
    Longer,
    Increasing,
    Decreasing,
}

#[inline]
fn lerp_hue(h0: f32, h1: f32, t: f32, mode: HueMode, period: f32) -> f32 {
    let mut d = (h1 - h0).rem_euclid(period);
    match mode {
        HueMode::Shorter => {
            if d > period * 0.5 {
                d -= period;
            }
        }
        HueMode::Longer => {
            if d > 0.0 && d < period * 0.5 {
                d -= period;
            } else if d == 0.0 {
                d = period;
            }
        }
        HueMode::Increasing => {
            // `d` is already in `[0, period)` -> monotonically increasing hue.
        }
        HueMode::Decreasing => {
            if d > 0.0 {
                d -= period;
            }
        }
    }
    (h0 + d * t).rem_euclid(period)
}

fn interpolate_color(c0: [f32; 4], c1: [f32; 4], t: f32, interp: GradientInterp) -> [f32; 4] {
    let a0 = c0[3];
    let a1 = c1[3];
    let a = a0 + (a1 - a0) * t;
    if a <= 1e-6 {
        return [0.0, 0.0, 0.0, 0.0];
    }
    let inv_a = 1.0 / a;

    match interp {
        GradientInterp::Srgb => {
            let r = (c0[0] * a0 + (c1[0] * a1 - c0[0] * a0) * t) * inv_a;
            let g = (c0[1] * a0 + (c1[1] * a1 - c0[1] * a0) * t) * inv_a;
            let b = (c0[2] * a0 + (c1[2] * a1 - c0[2] * a0) * t) * inv_a;
            [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), a]
        }
        GradientInterp::Oklab => {
            let lab0 = srgb_to_oklab(c0[0], c0[1], c0[2]);
            let lab1 = srgb_to_oklab(c1[0], c1[1], c1[2]);
            let l = (lab0[0] * a0 + (lab1[0] * a1 - lab0[0] * a0) * t) * inv_a;
            let oa = (lab0[1] * a0 + (lab1[1] * a1 - lab0[1] * a0) * t) * inv_a;
            let ob = (lab0[2] * a0 + (lab1[2] * a1 - lab0[2] * a0) * t) * inv_a;
            let rgb = oklab_to_srgb(l, oa, ob);
            [rgb[0], rgb[1], rgb[2], a]
        }
        GradientInterp::Oklch
        | GradientInterp::OklchShorter
        | GradientInterp::OklchLonger
        | GradientInterp::OklchIncreasing
        | GradientInterp::OklchDecreasing => {
            let lab0 = srgb_to_oklab(c0[0], c0[1], c0[2]);
            let lab1 = srgb_to_oklab(c1[0], c1[1], c1[2]);
            let ch0 = (lab0[1] * lab0[1] + lab0[2] * lab0[2]).sqrt();
            let ch1 = (lab1[1] * lab1[1] + lab1[2] * lab1[2]).sqrt();
            let h0 = lab0[2].atan2(lab0[1]).rem_euclid(TAU);
            let h1 = lab1[2].atan2(lab1[1]).rem_euclid(TAU);
            let mode = match interp {
                GradientInterp::OklchLonger => HueMode::Longer,
                GradientInterp::OklchIncreasing => HueMode::Increasing,
                GradientInterp::OklchDecreasing => HueMode::Decreasing,
                _ => HueMode::Shorter,
            };
            let h = if ch0 < 1e-4 {
                h1
            } else if ch1 < 1e-4 {
                h0
            } else {
                lerp_hue(h0, h1, t, mode, TAU)
            };
            let l = (lab0[0] * a0 + (lab1[0] * a1 - lab0[0] * a0) * t) * inv_a;
            let ch = (ch0 * a0 + (ch1 * a1 - ch0 * a0) * t) * inv_a;
            let rgb = oklab_to_srgb(l, ch * h.cos(), ch * h.sin());
            [rgb[0], rgb[1], rgb[2], a]
        }
        GradientInterp::Hsl
        | GradientInterp::HslShorter
        | GradientInterp::HslLonger
        | GradientInterp::HslIncreasing
        | GradientInterp::HslDecreasing => {
            let hsl0 = srgb_to_hsl(c0[0], c0[1], c0[2]);
            let hsl1 = srgb_to_hsl(c1[0], c1[1], c1[2]);
            let mode = match interp {
                GradientInterp::HslLonger => HueMode::Longer,
                GradientInterp::HslIncreasing => HueMode::Increasing,
                GradientInterp::HslDecreasing => HueMode::Decreasing,
                _ => HueMode::Shorter,
            };
            let h = if hsl0[1] < 1e-4 {
                hsl1[0]
            } else if hsl1[1] < 1e-4 {
                hsl0[0]
            } else {
                lerp_hue(hsl0[0], hsl1[0], t, mode, 360.0)
            };
            let s = (hsl0[1] * a0 + (hsl1[1] * a1 - hsl0[1] * a0) * t) * inv_a;
            let l = (hsl0[2] * a0 + (hsl1[2] * a1 - hsl0[2] * a0) * t) * inv_a;
            let rgb = hsl_to_srgb(h, s, l);
            [rgb[0], rgb[1], rgb[2], a]
        }
    }
}
