//! Offscreen opacity, CSS mask, backdrop-group, and `mix-blend-mode` compositing.

#[cfg(feature = "tiny-skia")]
use std::any::Any;
#[cfg(feature = "tiny-skia")]
use std::cell::RefCell;

use iced::advanced::image as adv_image;
use iced::widget::image as widget_image;
#[cfg(feature = "tiny-skia")]
use iced::Color;
use iced::{Padding, Rectangle};

use iss_core::{ColdEffects, MixBlendMode};

#[cfg(feature = "tiny-skia")]
use super::blend::blend_rgba;
#[cfg(feature = "tiny-skia")]
use super::masks::eval_mask_field;
#[cfg(feature = "tiny-skia")]
use super::shadows::{rounded_rect_sdf, EffectsScratch, EFFECTS_SCRATCH};

// ============================================================================
// 5. Safe Offscreen Subtree Compositor (Opacity, Mask, Mix-Blend-Mode)
// ============================================================================

#[cfg(feature = "tiny-skia")]
struct BackdropFrame {
    pixmap: tiny_skia::Pixmap,
    origin_x: i32,
    origin_y: i32,
    width: u32,
    height: u32,
    default_font: iced::Font,
    default_size: iced::Pixels,
}

#[cfg(feature = "tiny-skia")]
thread_local! {
    static BACKDROP_STACK: RefCell<Vec<BackdropFrame>> = const { RefCell::new(Vec::new()) };
}

/// Returns `true` if a `mix-blend-mode` backdrop capture group is currently active on this thread.
#[inline]
pub(crate) fn has_active_backdrop() -> bool {
    #[cfg(feature = "tiny-skia")]
    {
        BACKDROP_STACK.with(|s| !s.borrow().is_empty())
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        false
    }
}

/// Downcasts a generic Iced `&mut Renderer` to `&mut iced_tiny_skia::Renderer` using 100% safe `Any`.
#[cfg(feature = "tiny-skia")]
pub(crate) fn downcast_skia_mut<Renderer: 'static>(
    renderer: &mut Renderer,
) -> Option<&mut iced_tiny_skia::Renderer> {
    if std::any::TypeId::of::<Renderer>() == std::any::TypeId::of::<iced_tiny_skia::Renderer>() {
        return (renderer as &mut dyn Any).downcast_mut::<iced_tiny_skia::Renderer>();
    }
    #[cfg(feature = "wgpu")]
    if std::any::TypeId::of::<Renderer>() == std::any::TypeId::of::<iced::Renderer>() {
        if let Some(iced::Renderer::Secondary(skia)) =
            (renderer as &mut dyn Any).downcast_mut::<iced::Renderer>()
        {
            return Some(skia);
        }
    }
    None
}

/// Converts premultiplied BGRA bytes from `tiny_skia::Pixmap` to straight RGBA bytes.
#[cfg(feature = "tiny-skia")]
fn bgra_premul_to_rgba_straight(
    src: &[u8],
    mask: Option<&[f32]>,
    opacity: f32,
) -> Vec<u8> {
    let px_count = src.len() / 4;
    let mut out = vec![0u8; src.len()];
    for i in 0..px_count {
        let base = i * 4;
        let a = src[base + 3];
        if a == 0 {
            continue;
        }
        let m = mask.map_or(1.0, |f| f[i]) * opacity;
        if m <= 1e-5 {
            continue;
        }
        let (r, g, b) = if a == 255 {
            (src[base + 2], src[base + 1], src[base])
        } else {
            let af = f32::from(a) / 255.0;
            (
                (f32::from(src[base + 2]) / af).round().clamp(0.0, 255.0) as u8,
                (f32::from(src[base + 1]) / af).round().clamp(0.0, 255.0) as u8,
                (f32::from(src[base]) / af).round().clamp(0.0, 255.0) as u8,
            )
        };
        let out_a = ((f32::from(a) * m).round().clamp(0.0, 255.0)) as u8;
        if out_a == 0 {
            continue;
        }
        out[base] = r;
        out[base + 1] = g;
        out[base + 2] = b;
        out[base + 3] = out_a;
    }
    out
}

/// Composites `src_data` premul-BGRA bytes onto `dst` premul-BGRA pixmap using `mode` over `[x0..x1, y0..y1]`.
#[cfg(feature = "tiny-skia")]
#[allow(clippy::too_many_arguments)]
fn blend_pixmap_region(
    dst: &mut tiny_skia::Pixmap,
    src_data: &[u8],
    mode: MixBlendMode,
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
) {
    let w = dst.width() as usize;
    let dst_data = dst.data_mut();
    for y in y0..y1 {
        let row = y * w;
        for x in x0..x1 {
            let i = (row + x) * 4;
            let sa_u8 = src_data[i + 3];
            if sa_u8 == 0 {
                continue;
            }
            let sa = f32::from(sa_u8) / 255.0;
            let (sr, sg, sb) = if sa_u8 == 255 {
                (
                    f32::from(src_data[i + 2]) / 255.0,
                    f32::from(src_data[i + 1]) / 255.0,
                    f32::from(src_data[i]) / 255.0,
                )
            } else {
                let inv = 1.0 / f32::from(sa_u8);
                (
                    (f32::from(src_data[i + 2]) * inv).clamp(0.0, 1.0),
                    (f32::from(src_data[i + 1]) * inv).clamp(0.0, 1.0),
                    (f32::from(src_data[i]) * inv).clamp(0.0, 1.0),
                )
            };

            let da_u8 = dst_data[i + 3];
            let (dr, dg, db, da) = if da_u8 == 0 {
                (0.0, 0.0, 0.0, 0.0)
            } else if da_u8 == 255 {
                (
                    f32::from(dst_data[i + 2]) / 255.0,
                    f32::from(dst_data[i + 1]) / 255.0,
                    f32::from(dst_data[i]) / 255.0,
                    1.0,
                )
            } else {
                let inv = 1.0 / f32::from(da_u8);
                (
                    (f32::from(dst_data[i + 2]) * inv).clamp(0.0, 1.0),
                    (f32::from(dst_data[i + 1]) * inv).clamp(0.0, 1.0),
                    (f32::from(dst_data[i]) * inv).clamp(0.0, 1.0),
                    f32::from(da_u8) / 255.0,
                )
            };

            let out = blend_rgba(mode, [dr, dg, db, da], [sr, sg, sb, sa]);
            let oa = out[3];
            dst_data[i] = (out[2] * oa * 255.0).round().clamp(0.0, 255.0) as u8;
            dst_data[i + 1] = (out[1] * oa * 255.0).round().clamp(0.0, 255.0) as u8;
            dst_data[i + 2] = (out[0] * oa * 255.0).round().clamp(0.0, 255.0) as u8;
            dst_data[i + 3] = (oa * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Renders an entire widget subtree into an offscreen surface, applies group `opacity` and/or CSS `mask-*`,
/// and draws the composited RGBA layer back onto `renderer` in ONE `draw_image` call.
///
/// Returns `true` if compositing succeeded via software offscreen rendering; `false` if the renderer
/// is not `tiny-skia` (caller falls back gracefully).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_subtree_with_opacity_and_mask<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: [f32; 4],
    user_pad: Padding,
    opacity: f32,
    effects: Option<&ColdEffects>,
    viewport: &Rectangle,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    #[cfg(feature = "tiny-skia")]
    {
        use iced::advanced::text::Renderer as TextRenderer;

        let (default_font, default_size) = {
            let Some(skia) = downcast_skia_mut(renderer) else {
                return false;
            };
            (skia.default_font(), skia.default_size())
        };

        // Expand capture rect slightly if outer shadows or outlines/rings exist around `bounds`,
        // clamped to the active viewport.
        let pad = 64.0f32;
        let x0 = (bounds.x - pad).floor().max(viewport.x.floor());
        let y0 = (bounds.y - pad).floor().max(viewport.y.floor());
        let x1 = (bounds.x + bounds.width + pad)
            .ceil()
            .min((viewport.x + viewport.width).ceil());
        let y1 = (bounds.y + bounds.height + pad)
            .ceil()
            .min((viewport.y + viewport.height).ceil());
        let cap_w = (x1 - x0).max(0.0) as u32;
        let cap_h = (y1 - y0).max(0.0) as u32;
        if cap_w == 0 || cap_h == 0 {
            return true;
        }

        // Swap in a fresh offscreen `iced_tiny_skia::Renderer` (100% safe, zero `unsafe`).
        let mut offscreen = iced_tiny_skia::Renderer::new(default_font, default_size);
        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut offscreen);
        }

        let local_vp = Rectangle {
            x: 0.0,
            y: 0.0,
            width: cap_w as f32,
            height: cap_h as f32,
        };
        let capture_vp = Rectangle {
            x: x0,
            y: y0,
            width: cap_w as f32,
            height: cap_h as f32,
        };
        renderer.with_transformation(iced::Transformation::translate(-x0, -y0), |r| {
            draw_fn(r, &capture_vp);
        });

        // Swap parent renderer back before rasterizing `offscreen` using reused thread-local scratch.
        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut offscreen);
        }

        let rgba = EFFECTS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
            let mut clip_mask = sc.take_clip_mask(cap_w, cap_h)?;
            let byte_len = (cap_w as usize).checked_mul(cap_h as usize)?.checked_mul(4)?;
            let pm_slice = sc.borrow_pixmap_bytes(cap_w, cap_h)?;
            let mut pixmap = tiny_skia::PixmapMut::from_bytes(pm_slice, cap_w, cap_h)?;
            let vp = iced_graphics::Viewport::with_physical_size(
                iced::Size::new(cap_w, cap_h),
                1.0,
            );
            offscreen.draw(
                &mut pixmap,
                &mut clip_mask,
                &vp,
                &[local_vp],
                Color::TRANSPARENT,
                &[] as &[&str],
            );
            sc.recycle_clip_mask(clip_mask);

            let has_mask = effects.is_some_and(ColdEffects::has_active_mask);
            let EffectsScratch {
                ref pm_bytes,
                ref mut mask_field,
                ..
            } = *sc;
            let mask_slice = if has_mask {
                eval_mask_field(
                    effects.expect("checked"),
                    bounds,
                    border_widths,
                    border_radius,
                    user_pad,
                    x0,
                    y0,
                    cap_w as usize,
                    cap_h as usize,
                    mask_field,
                );
                Some(&mask_field[..(cap_w as usize) * (cap_h as usize)])
            } else {
                None
            };
            Some(bgra_premul_to_rgba_straight(
                &pm_bytes[..byte_len],
                mask_slice,
                opacity,
            ))
        });

        if let Some(rgba) = rgba {
            let handle = widget_image::Handle::from_rgba(cap_w, cap_h, rgba);
            renderer.draw_image(
                adv_image::Image::new(handle)
                    .filter_method(adv_image::FilterMethod::Nearest)
                    .snap(true),
                Rectangle {
                    x: x0,
                    y: y0,
                    width: cap_w as f32,
                    height: cap_h as f32,
                },
            );
        }
        true
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        let _ = (
            renderer,
            bounds,
            border_widths,
            border_radius,
            user_pad,
            opacity,
            effects,
            viewport,
            draw_fn,
        );
        false
    }
}

/// Evaluates the combined mask field into `field` (shared with `filters.rs` when `filter` + `mask` combine).
#[cfg(feature = "tiny-skia")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn eval_mask_field_into(
    effects: &ColdEffects,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: [f32; 4],
    user_pad: Padding,
    origin_x: f32,
    origin_y: f32,
    out_w: usize,
    out_h: usize,
    field: &mut Vec<f32>,
) {
    eval_mask_field(
        effects,
        bounds,
        border_widths,
        border_radius,
        user_pad,
        origin_x,
        origin_y,
        out_w,
        out_h,
        field,
    );
}

/// Flushes pending primitives in the active backdrop group renderer onto the top backdrop pixmap
/// (reusing thread-local scratch buffers), swaps in a fresh empty group renderer for subsequent
/// primitives, and returns `true` if a backdrop was flushed.
#[cfg(feature = "tiny-skia")]
pub(crate) fn flush_active_backdrop<Renderer: 'static>(renderer: &mut Renderer) -> bool {
    if !has_active_backdrop() || downcast_skia_mut(renderer).is_none() {
        return false;
    }
    let (full_w, full_h, default_font, default_size) = BACKDROP_STACK.with(|s| {
        let stack = s.borrow();
        let top = stack.last().expect("active backdrop");
        (
            top.pixmap.width(),
            top.pixmap.height(),
            top.default_font,
            top.default_size,
        )
    });

    let mut prior_skia = iced_tiny_skia::Renderer::new(default_font, default_size);
    {
        let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
        std::mem::swap(skia, &mut prior_skia);
    }

    EFFECTS_SCRATCH.with(|sc_cell| {
        let mut sc = sc_cell.borrow_mut();
        if let Some(mut clip_mask) = sc.take_clip_mask(full_w, full_h) {
            if let Some(byte_len) = (full_w as usize)
                .checked_mul(full_h as usize)
                .and_then(|n| n.checked_mul(4))
            {
                if let Some(pm_slice) = sc.borrow_pixmap_bytes(full_w, full_h) {
                    if let Some(mut prior_pm) =
                        tiny_skia::PixmapMut::from_bytes(pm_slice, full_w, full_h)
                    {
                        let vp = iced_graphics::Viewport::with_physical_size(
                            iced::Size::new(full_w, full_h),
                            1.0,
                        );
                        let damage = Rectangle {
                            x: 0.0,
                            y: 0.0,
                            width: full_w as f32,
                            height: full_h as f32,
                        };
                        prior_skia.draw(
                            &mut prior_pm,
                            &mut clip_mask,
                            &vp,
                            &[damage],
                            Color::TRANSPARENT,
                            &[] as &[&str],
                        );
                        BACKDROP_STACK.with(|s| {
                            let mut stack = s.borrow_mut();
                            let top = stack.last_mut().expect("active backdrop");
                            let x0 = top.origin_x.max(0) as usize;
                            let y0 = top.origin_y.max(0) as usize;
                            let x1 = (x0 + top.width as usize).min(full_w as usize);
                            let y1 = (y0 + top.height as usize).min(full_h as usize);
                            blend_pixmap_region(
                                &mut top.pixmap,
                                &sc.pm_bytes[..byte_len],
                                MixBlendMode::Normal,
                                x0,
                                y0,
                                x1,
                                y1,
                            );
                        });
                    }
                }
            }
            sc.recycle_clip_mask(clip_mask);
        }
    });
    true
}

/// Provides read-only access to the active backdrop pixmap and its root bounds `(origin_x, origin_y, width, height)`.
#[cfg(feature = "tiny-skia")]
pub(crate) fn with_active_backdrop<R>(
    f: impl FnOnce(&tiny_skia::Pixmap, i32, i32, u32, u32) -> R,
) -> Option<R> {
    BACKDROP_STACK.with(|s| {
        let stack = s.borrow();
        let top = stack.last()?;
        Some(f(
            &top.pixmap,
            top.origin_x,
            top.origin_y,
            top.width,
            top.height,
        ))
    })
}

/// Runs a `mix-blend-mode` / `backdrop-filter` capture group over `bounds` with optional rounded-rect clip.
pub(crate) fn run_backdrop_group_clipped<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    clip_radii: Option<[f32; 4]>,
    viewport: &Rectangle,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    #[cfg(feature = "tiny-skia")]
    {
        use iced::advanced::text::Renderer as TextRenderer;

        let (default_font, default_size) = {
            let Some(skia) = downcast_skia_mut(renderer) else {
                return false;
            };
            (skia.default_font(), skia.default_size())
        };

        let full_w = (bounds.x + bounds.width + 64.0)
            .ceil()
            .min((viewport.x + viewport.width).ceil())
            .max(1.0) as u32;
        let full_h = (bounds.y + bounds.height + 64.0)
            .ceil()
            .min((viewport.y + viewport.height).ceil())
            .max(1.0) as u32;

        let Some(backdrop) =
            EFFECTS_SCRATCH.with(|sc| sc.borrow_mut().acquire_backdrop_pixmap(full_w, full_h))
        else {
            return false;
        };

        let ox = bounds.x.round().max(0.0) as i32;
        let oy = bounds.y.round().max(0.0) as i32;
        let cw = ((bounds.x + bounds.width).round().min(full_w as f32) - (ox as f32)).max(1.0) as u32;
        let ch = ((bounds.y + bounds.height).round().min(full_h as f32) - (oy as f32)).max(1.0) as u32;

        BACKDROP_STACK.with(|s| {
            s.borrow_mut().push(BackdropFrame {
                pixmap: backdrop,
                origin_x: ox,
                origin_y: oy,
                width: cw,
                height: ch,
                default_font,
                default_size,
            });
        });

        let mut group_skia = iced_tiny_skia::Renderer::new(default_font, default_size);
        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut group_skia);
        }

        draw_fn(renderer, viewport);

        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut group_skia);
        }

        let mut frame = BACKDROP_STACK.with(|s| s.borrow_mut().pop().expect("balanced backdrop"));

        let x0 = frame.origin_x.max(0) as usize;
        let y0 = frame.origin_y.max(0) as usize;
        let x1 = (x0 + frame.width as usize).min(full_w as usize);
        let y1 = (y0 + frame.height as usize).min(full_h as usize);
        let out_w = x1.saturating_sub(x0);
        let out_h = y1.saturating_sub(y0);

        let rgba_opt = EFFECTS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();

            if let Some(mut clip_mask) = sc.take_clip_mask(full_w, full_h) {
                if let Some(byte_len) = (full_w as usize)
                    .checked_mul(full_h as usize)
                    .and_then(|n| n.checked_mul(4))
                {
                    if let Some(pm_slice) = sc.borrow_pixmap_bytes(full_w, full_h) {
                        if let Some(mut tail_pm) =
                            tiny_skia::PixmapMut::from_bytes(pm_slice, full_w, full_h)
                        {
                            let vp = iced_graphics::Viewport::with_physical_size(
                                iced::Size::new(full_w, full_h),
                                1.0,
                            );
                            let damage = Rectangle {
                                x: 0.0,
                                y: 0.0,
                                width: full_w as f32,
                                height: full_h as f32,
                            };
                            group_skia.draw(
                                &mut tail_pm,
                                &mut clip_mask,
                                &vp,
                                &[damage],
                                Color::TRANSPARENT,
                                &[] as &[&str],
                            );
                            blend_pixmap_region(
                                &mut frame.pixmap,
                                &sc.pm_bytes[..byte_len],
                                MixBlendMode::Normal,
                                x0,
                                y0,
                                x1,
                                y1,
                            );
                        }
                    }
                }
                sc.recycle_clip_mask(clip_mask);
            }

            let rgba = if out_w > 0 && out_h > 0 {
                let src = frame.pixmap.data();
                let stride = full_w as usize;
                let crop_len = out_w * out_h * 4;
                if sc.crop_bgra.len() < crop_len {
                    sc.crop_bgra.resize(crop_len, 0);
                }
                for row_i in 0..out_h {
                    let s_off = ((y0 + row_i) * stride + x0) * 4;
                    let d_off = row_i * out_w * 4;
                    sc.crop_bgra[d_off..d_off + out_w * 4]
                        .copy_from_slice(&src[s_off..s_off + out_w * 4]);
                }
                let mut out = bgra_premul_to_rgba_straight(&sc.crop_bgra[..crop_len], None, 1.0);
                if let Some(radii) = clip_radii {
                    if radii.iter().any(|&r| r > 0.0) {
                        for py in 0..out_h {
                            let ly = (y0 as f32 + py as f32 + 0.5) - bounds.y;
                            for px in 0..out_w {
                                let lx = (x0 as f32 + px as f32 + 0.5) - bounds.x;
                                let d = rounded_rect_sdf(lx, ly, bounds.width, bounds.height, radii);
                                let cov = (0.5 - d).clamp(0.0, 1.0);
                                if cov < 0.999 {
                                    let idx = (py * out_w + px) * 4 + 3;
                                    let max_a = (cov * 255.0).round().clamp(0.0, 255.0) as u8;
                                    out[idx] = out[idx].min(max_a);
                                }
                            }
                        }
                    }
                }
                Some(out)
            } else {
                None
            };

            sc.recycle_backdrop_pixmap(frame.pixmap);
            rgba
        });

        if let Some(rgba) = rgba_opt {
            let handle = widget_image::Handle::from_rgba(out_w as u32, out_h as u32, rgba);
            renderer.draw_image(
                adv_image::Image::new(handle)
                    .filter_method(adv_image::FilterMethod::Nearest)
                    .snap(true),
                Rectangle {
                    x: x0 as f32,
                    y: y0 as f32,
                    width: out_w as f32,
                    height: out_h as f32,
                },
            );
        }
        true
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        let _ = (renderer, bounds, clip_radii, viewport, draw_fn);
        false
    }
}

/// Flushes pending primitives into the active backdrop, renders the blended element into an
/// isolated offscreen pixmap, and blends it onto the active backdrop with exact CSS `mix-blend-mode`.
pub(crate) fn draw_with_mix_blend<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    mode: MixBlendMode,
    viewport: &Rectangle,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    #[cfg(feature = "tiny-skia")]
    {
        if !has_active_backdrop() || downcast_skia_mut(renderer).is_none() {
            return false;
        }

        let (full_w, full_h, default_font, default_size) = BACKDROP_STACK.with(|s| {
            let stack = s.borrow();
            let top = stack.last().expect("active backdrop");
            (
                top.pixmap.width(),
                top.pixmap.height(),
                top.default_font,
                top.default_size,
            )
        });

        // 1. Swap out current group renderer (holds siblings behind us) and swap in a fresh one for us.
        let mut prior_skia = iced_tiny_skia::Renderer::new(default_font, default_size);
        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut prior_skia);
        }

        // Flush `prior_skia` onto the backdrop pixmap using `SourceOver` via reused scratch.
        EFFECTS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
            if let Some(mut clip_mask) = sc.take_clip_mask(full_w, full_h) {
                if let Some(byte_len) = (full_w as usize)
                    .checked_mul(full_h as usize)
                    .and_then(|n| n.checked_mul(4))
                {
                    if let Some(pm_slice) = sc.borrow_pixmap_bytes(full_w, full_h) {
                        if let Some(mut prior_pm) =
                            tiny_skia::PixmapMut::from_bytes(pm_slice, full_w, full_h)
                        {
                            let vp = iced_graphics::Viewport::with_physical_size(
                                iced::Size::new(full_w, full_h),
                                1.0,
                            );
                            let damage = Rectangle {
                                x: 0.0,
                                y: 0.0,
                                width: full_w as f32,
                                height: full_h as f32,
                            };
                            prior_skia.draw(
                                &mut prior_pm,
                                &mut clip_mask,
                                &vp,
                                &[damage],
                                Color::TRANSPARENT,
                                &[] as &[&str],
                            );
                            BACKDROP_STACK.with(|s| {
                                let mut stack = s.borrow_mut();
                                let top = stack.last_mut().expect("active backdrop");
                                let x0 = top.origin_x.max(0) as usize;
                                let y0 = top.origin_y.max(0) as usize;
                                let x1 = (x0 + top.width as usize).min(full_w as usize);
                                let y1 = (y0 + top.height as usize).min(full_h as usize);
                                blend_pixmap_region(
                                    &mut top.pixmap,
                                    &sc.pm_bytes[..byte_len],
                                    MixBlendMode::Normal,
                                    x0,
                                    y0,
                                    x1,
                                    y1,
                                );
                            });
                        }
                    }
                }
                sc.recycle_clip_mask(clip_mask);
            }
        });

        // 2. Render THIS blended element into the fresh `renderer` (which is now empty!).
        draw_fn(renderer, viewport);

        // 3. Swap out THIS element's renderer and swap in a fresh empty one for subsequent siblings.
        let mut elem_skia = iced_tiny_skia::Renderer::new(default_font, default_size);
        {
            let skia = downcast_skia_mut(renderer).expect("checked tiny-skia");
            std::mem::swap(skia, &mut elem_skia);
        }

        // 4. Rasterize `elem_skia` and blend over `backdrop` using exact `mode` via reused scratch!
        EFFECTS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
            if let Some(mut clip_mask) = sc.take_clip_mask(full_w, full_h) {
                if let Some(byte_len) = (full_w as usize)
                    .checked_mul(full_h as usize)
                    .and_then(|n| n.checked_mul(4))
                {
                    if let Some(pm_slice) = sc.borrow_pixmap_bytes(full_w, full_h) {
                        if let Some(mut elem_pm) =
                            tiny_skia::PixmapMut::from_bytes(pm_slice, full_w, full_h)
                        {
                            let vp = iced_graphics::Viewport::with_physical_size(
                                iced::Size::new(full_w, full_h),
                                1.0,
                            );
                            let damage = Rectangle {
                                x: 0.0,
                                y: 0.0,
                                width: full_w as f32,
                                height: full_h as f32,
                            };
                            elem_skia.draw(
                                &mut elem_pm,
                                &mut clip_mask,
                                &vp,
                                &[damage],
                                Color::TRANSPARENT,
                                &[] as &[&str],
                            );
                            let bx0 = (bounds.x - 64.0).floor().max(0.0) as usize;
                            let by0 = (bounds.y - 64.0).floor().max(0.0) as usize;
                            let bx1 = (bounds.x + bounds.width + 64.0)
                                .ceil()
                                .min(full_w as f32)
                                .max(0.0) as usize;
                            let by1 = (bounds.y + bounds.height + 64.0)
                                .ceil()
                                .min(full_h as f32)
                                .max(0.0) as usize;
                            BACKDROP_STACK.with(|s| {
                                let mut stack = s.borrow_mut();
                                let top = stack.last_mut().expect("active backdrop");
                                blend_pixmap_region(
                                    &mut top.pixmap,
                                    &sc.pm_bytes[..byte_len],
                                    mode,
                                    bx0,
                                    by0,
                                    bx1,
                                    by1,
                                );
                            });
                        }
                    }
                }
                sc.recycle_clip_mask(clip_mask);
            }
        });
        true
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        let _ = (renderer, bounds, mode, viewport, draw_fn);
        false
    }
}
