//! Paragraph text-shadow resolution and offscreen rasterization.

#[cfg(feature = "tiny-skia")]
use iced::advanced::image as adv_image;
use iced::advanced::text as adv_text;
#[cfg(feature = "tiny-skia")]
use iced::widget::image as widget_image;

use iced::{Color, Point, Rectangle};

use iss_core::values::BoxShadowList;

use crate::to_iced_color;
#[cfg(feature = "tiny-skia")]
use super::compositor::downcast_skia_mut;
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use super::shadows::{f32_q, fnv1a_u64};
#[cfg(feature = "tiny-skia")]
use super::shadows::{
    gaussian_blur_alpha, CachedTextShadowEntry, EffectsScratch, TextShadowCacheKey,
    MAX_EFFECTS_CACHE_ENTRIES,
};

// ============================================================================
// 3. Multi-Layer Text Shadow Helper (`#107`)
// ============================================================================

/// Resolves `text-shadow-*` layers for `ExtendedText::draw` from `ComputedTextReset::text_shadows`.
pub(crate) fn resolve_text_shadow_layers(
    shadows: &BoxShadowList,
    opacity: f32,
) -> Vec<(f32, f32, f32, Color)> {
    let mut out = Vec::with_capacity(shadows.len());
    for s in shadows.as_slice() {
        let mut col = to_iced_color(s.color);
        col.a = (col.a * opacity).clamp(0.0, 1.0);
        if col.a > 0.0 {
            out.push((s.offset_x, s.offset_y, s.blur, col));
        }
    }
    out
}

#[cfg(feature = "tiny-skia")]
fn hash_text_shadow_layers(layers: &[(f32, f32, f32, Color)], scale: f32) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_u64(&mut h, &f32_q(scale).to_le_bytes());
    for &(dx, dy, blur, color) in layers {
        fnv1a_u64(&mut h, &f32_q(dx).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(dy).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(blur).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(color.r).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(color.g).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(color.b).to_le_bytes());
        fnv1a_u64(&mut h, &f32_q(color.a).to_le_bytes());
    }
    h
}

/// Draws text-shadow layers behind a shaped `Paragraph`.
/// - On `wgpu`, captures the glyph alpha silhouette ONCE into an LRU-cached `CapturedSubtree`
///   and runs real 2-pass separable GPU Gaussian blur (`GAUSSIAN_BLUR_WGSL`) tinted per layer.
/// - On `tiny-skia`, renders into a reused scratch pixmap and runs exact separable 2D Gaussian
///   blur (`sigma = blur * 0.5`) with a 64-entry LRU cache.
/// - On minimal non-`wgpu`/non-`tiny-skia` renderers, degrades gracefully to a 5x5 tap grid.
pub(crate) fn draw_paragraph_text_shadow<Renderer>(
    renderer: &mut Renderer,
    para: &Renderer::Paragraph,
    pos: Point,
    clip: Rectangle,
    text_hash: u64,
    layers: &[(f32, f32, f32, Color)],
) where
    Renderer: adv_text::Renderer + 'static,
    Renderer::Paragraph: 'static,
{
    if layers.is_empty() {
        return;
    }

    #[cfg(feature = "wgpu")]
    {
        use iced::advanced::text::Paragraph as _;

        let any_blurred = layers.iter().any(|&(_, _, blur, c)| c.a > 1e-4 && blur > 0.35);
        if any_blurred && crate::gpu::is_wgpu_renderer(renderer) {
            let min_b = para.min_bounds();
            if min_b.width > 0.0 && min_b.height > 0.0 {
                let max_blur = layers
                    .iter()
                    .filter(|l| l.3.a > 1e-4)
                    .map(|l| l.2)
                    .fold(0.0f32, f32::max);
                let bp = (max_blur * 1.5 + 2.0).ceil().clamp(2.0, 64.0);
                let ox = (pos.x - bp).floor();
                let oy = (pos.y - bp).floor();
                let cw = (min_b.width + 2.0 * bp + 2.0).ceil().clamp(1.0, 2048.0);
                let ch = (min_b.height + 2.0 * bp + 2.0).ceil().clamp(1.0, 1024.0);
                let scale = crate::gpu::GpuSubtreeCapture::effective_scale();

                let mut gpu_key: u64 = 0xcbf2_9ce4_8422_2325;
                fnv1a_u64(&mut gpu_key, &text_hash.to_le_bytes());
                fnv1a_u64(&mut gpu_key, &f32_q(min_b.width).to_le_bytes());
                fnv1a_u64(&mut gpu_key, &f32_q(min_b.height).to_le_bytes());
                fnv1a_u64(&mut gpu_key, &f32_q(pos.x - pos.x.floor()).to_le_bytes());
                fnv1a_u64(&mut gpu_key, &f32_q(pos.y - pos.y.floor()).to_le_bytes());
                fnv1a_u64(&mut gpu_key, &f32_q(bp).to_le_bytes());
                fnv1a_u64(&mut gpu_key, &f32_q(scale).to_le_bytes());

                let cap_opt = match crate::gpu::get_cached_text_shadow(gpu_key) {
                    Some(c) => Some(c),
                    None => {
                        let cap_vp = Rectangle {
                            x: ox,
                            y: oy,
                            width: cw,
                            height: ch,
                        };
                        let captured = crate::gpu::GpuSubtreeCapture::capture_with_scale(
                            renderer,
                            ox,
                            oy,
                            cw,
                            ch,
                            scale,
                            cap_vp,
                            |r, vp| {
                                r.fill_paragraph(para, pos, Color::WHITE, *vp);
                            },
                        );
                        if let Some(ref c) = captured {
                            crate::gpu::insert_cached_text_shadow(gpu_key, c.clone());
                        }
                        captured
                    }
                };

                if let Some(cap) = cap_opt {
                    let emit_shadow_layer =
                        |r: &mut Renderer, draw_rect: Rectangle, sigma_phys: f32, color: Color| {
                            let needs_clip = draw_rect.x < clip.x - 0.25
                                || draw_rect.y < clip.y - 0.25
                                || draw_rect.x + draw_rect.width > clip.x + clip.width + 0.25
                                || draw_rect.y + draw_rect.height > clip.y + clip.height + 0.25;
                            let tint = Some([color.r, color.g, color.b, color.a]);
                            if needs_clip {
                                iced::advanced::Renderer::with_layer(r, clip, |r| {
                                    crate::gpu::draw_gpu_gaussian_blur(
                                        r,
                                        draw_rect,
                                        cap.pixels.clone(),
                                        cap.phys_w,
                                        cap.phys_h,
                                        cap.is_srgb,
                                        sigma_phys,
                                        tint,
                                        false,
                                    );
                                });
                            } else {
                                crate::gpu::draw_gpu_gaussian_blur(
                                    r,
                                    draw_rect,
                                    cap.pixels.clone(),
                                    cap.phys_w,
                                    cap.phys_h,
                                    cap.is_srgb,
                                    sigma_phys,
                                    tint,
                                    false,
                                );
                            }
                        };
                    for &(dx, dy, blur, color) in layers.iter().rev() {
                        if color.a <= 1e-4 {
                            continue;
                        }
                        let draw_rect = Rectangle {
                            x: ox + dx,
                            y: oy + dy,
                            width: cw,
                            height: ch,
                        };
                        if draw_rect.intersection(&clip).is_none() {
                            continue;
                        }
                        // Route BOTH blurred and sharp layers through the GPU primitive queue so
                        // mixed sharp+blurred multi-layer shadows preserve exact CSS reverse order
                        // (instead of Iced batching all text draws on top of all custom primitives).
                        let sigma_phys = if blur <= 0.35 {
                            0.0
                        } else {
                            (blur * 0.5) * cap.scale
                        };
                        emit_shadow_layer(renderer, draw_rect, sigma_phys, color);
                    }
                    return;
                }
            }
        }
    }

    #[cfg(feature = "tiny-skia")]
    {
        use iced::advanced::text::Paragraph as _;
        use iced::advanced::text::Renderer as TextRenderer;

        let any_blurred = layers.iter().any(|&(_, _, blur, c)| c.a > 1e-4 && blur > 0.35);
        if any_blurred {
            if let (Some(skia), Some(skia_para)) = (
                downcast_skia_mut(renderer),
                crate::backend::downcast_graphics_paragraph(para),
            ) {
                let min_b = skia_para.min_bounds();
                if min_b.width > 0.0 && min_b.height > 0.0 {
                    // In Iced 0.14 `fill_paragraph` takes the top-left anchor directly.
                    let tl_x = pos.x;
                    let tl_y = pos.y;

                    let mut pad_l = 2.0f32;
                    let mut pad_r = 2.0f32;
                    let mut pad_t = 2.0f32;
                    let mut pad_b = 2.0f32;
                    for &(dx, dy, blur, c) in layers {
                        if c.a <= 1e-4 {
                            continue;
                        }
                        let bp = (blur * 1.5).ceil() + 2.0;
                        pad_l = pad_l.max(bp - dx);
                        pad_r = pad_r.max(bp + dx);
                        pad_t = pad_t.max(bp - dy);
                        pad_b = pad_b.max(bp + dy);
                    }
                    let pl = pad_l.ceil().clamp(2.0, 64.0);
                    let pr = pad_r.ceil().clamp(2.0, 64.0);
                    let pt = pad_t.ceil().clamp(2.0, 64.0);
                    let pb = pad_b.ceil().clamp(2.0, 64.0);

                    let ox = (tl_x - pl).floor();
                    let oy = (tl_y - pt).floor();
                    let rel_x = pos.x - ox;
                    let rel_y = pos.y - oy;
                    let frac_x = tl_x - tl_x.floor();
                    let frac_y = tl_y - tl_y.floor();

                    let log_cw = (min_b.width + pl + pr + 2.0).ceil().clamp(1.0, 2048.0);
                    let log_ch = (min_b.height + pt + pb + 2.0).ceil().clamp(1.0, 1024.0);
                    let scale = super::compositor::OffscreenBuffer::effective_scale()
                        .min(2048.0 / log_cw)
                        .min(1024.0 / log_ch)
                        .clamp(0.5, 3.0);

                    let scale_q = (scale * 64.0).round() as u32;
                    let key = TextShadowCacheKey {
                        text_hash,
                        w_q: f32_q(min_b.width),
                        h_q: f32_q(min_b.height),
                        scale_q,
                        frac_x_q: f32_q(frac_x),
                        frac_y_q: f32_q(frac_y),
                        spec_hash: hash_text_shadow_layers(layers, scale),
                    };

                    let default_font = skia.default_font();
                    let default_size = skia.default_size();

                    let cached = crate::frame_context::FrameContext::with(|ctx| {
                        let mut cache = ctx.backend.skia.text_shadow_cache.borrow_mut();
                        if let Some(pos_idx) = cache.iter().position(|e| e.key == key) {
                            let last = cache.len() - 1;
                            if pos_idx != last {
                                cache[pos_idx..].rotate_left(1);
                            }
                            let e = &cache[last];
                            return Some((e.handle.clone(), e.pad_left, e.pad_top, e.out_w, e.out_h));
                        }

                        let cw = (log_cw * scale).ceil().clamp(1.0, 2048.0) as usize;
                        let ch = (log_ch * scale).ceil().clamp(1.0, 1024.0) as usize;
                        let n = cw * ch;

                        // Render the shaped paragraph ONCE in solid white into reused scratch pixmap.
                        let mut tmp_renderer =
                            super::shadows::PooledRenderer::acquire(default_font, default_size);
                        let local_clip = Rectangle {
                            x: 0.0,
                            y: 0.0,
                            width: (cw as f32) / scale,
                            height: (ch as f32) / scale,
                        };
                        tmp_renderer.fill_paragraph(
                            skia_para,
                            Point::new(rel_x, rel_y),
                            Color::WHITE,
                            local_clip,
                        );

                        let rgba = crate::frame_context::FrameContext::with(|ctx| {
                            let mut sc = ctx.effects_scratch.borrow_mut();
                            let mut clip_mask = sc.take_clip_mask(cw as u32, ch as u32)?;
                            let Some(pm_slice) = sc.borrow_pixmap_bytes(cw as u32, ch as u32) else {
                                sc.recycle_clip_mask(clip_mask);
                                return None;
                            };
                            let Some(mut pm) =
                                tiny_skia::PixmapMut::from_bytes(pm_slice, cw as u32, ch as u32)
                            else {
                                sc.recycle_clip_mask(clip_mask);
                                return None;
                            };
                            let vp = iced_graphics::Viewport::with_physical_size(
                                iced::Size::new(cw as u32, ch as u32),
                                scale,
                            );
                            tmp_renderer.draw(
                                &mut pm,
                                &mut clip_mask,
                                &vp,
                                &[local_clip],
                                Color::TRANSPARENT,
                            );
                            sc.recycle_clip_mask(clip_mask);

                            sc.glyph_alpha.clear();
                            sc.glyph_alpha.resize(n, 0.0);
                            for i in 0..n {
                                sc.glyph_alpha[i] = f32::from(sc.pm_bytes[i * 4 + 3]) / 255.0;
                            }
                            sc.accum.clear();
                            sc.accum.resize(n, [0.0f32; 4]);
                            sc.blur_buf.clear();
                            sc.blur_buf.resize(n, 0.0);

                            let EffectsScratch {
                                ref glyph_alpha,
                                ref mut blur_buf,
                                ref mut blur_tmp,
                                ref mut kernel,
                                ref mut accum,
                                ..
                            } = *sc;

                            for &(dx, dy, blur, color) in layers.iter().rev() {
                                if color.a <= 1e-4 {
                                    continue;
                                }
                                let idx_dx = (dx * scale).round() as isize;
                                let idx_dy = (dy * scale).round() as isize;
                                blur_buf[..n].fill(0.0);
                                for y in 0..ch {
                                    let sy = (y as isize) - idx_dy;
                                    if sy < 0 || sy >= (ch as isize) {
                                        continue;
                                    }
                                    let srow = (sy as usize) * cw;
                                    let drow = y * cw;
                                    for x in 0..cw {
                                        let sx = (x as isize) - idx_dx;
                                        if sx >= 0 && sx < (cw as isize) {
                                            blur_buf[drow + x] = glyph_alpha[srow + sx as usize];
                                        }
                                    }
                                }
                                if blur > 0.35 {
                                    gaussian_blur_alpha(
                                        &mut blur_buf[..n],
                                        blur_tmp,
                                        kernel,
                                        cw,
                                        ch,
                                        blur * 0.5 * scale,
                                        0.0,
                                    );
                                }
                                for i in 0..n {
                                    let sa = (blur_buf[i] * color.a).clamp(0.0, 1.0);
                                    if sa <= 1e-6 {
                                        continue;
                                    }
                                    let dst = accum[i];
                                    let inv = 1.0 - sa;
                                    accum[i] = [
                                        color.r * sa + dst[0] * inv,
                                        color.g * sa + dst[1] * inv,
                                        color.b * sa + dst[2] * inv,
                                        sa + dst[3] * inv,
                                    ];
                                }
                            }

                            let mut rgba = vec![0u8; n * 4];
                            for (i, &p) in accum.iter().enumerate().take(n) {
                                if p[3] <= 1e-5 {
                                    continue;
                                }
                                let idx = i * 4;
                                rgba[idx] = ((p[0] / p[3]) * 255.0).round().clamp(0.0, 255.0) as u8;
                                rgba[idx + 1] = ((p[1] / p[3]) * 255.0).round().clamp(0.0, 255.0) as u8;
                                rgba[idx + 2] = ((p[2] / p[3]) * 255.0).round().clamp(0.0, 255.0) as u8;
                                rgba[idx + 3] = (p[3] * 255.0).round().clamp(0.0, 255.0) as u8;
                            }
                            Some(rgba)
                        })?;

                        let handle = widget_image::Handle::from_rgba(cw as u32, ch as u32, rgba);
                        let out_w = (cw as f32) / scale;
                        let out_h = (ch as f32) / scale;
                        if cache.len() >= MAX_EFFECTS_CACHE_ENTRIES {
                            cache.remove(0);
                        }
                        cache.push(CachedTextShadowEntry {
                            key,
                            handle: handle.clone(),
                            pad_left: pl,
                            pad_top: pt,
                            out_w,
                            out_h,
                        });
                        Some((handle, pl, pt, out_w, out_h))
                    });

                    if let Some((handle, pad_left, pad_top, out_w, out_h)) = cached {
                        let draw_x = (tl_x - pad_left).floor();
                        let draw_y = (tl_y - pad_top).floor();
                        let draw_rect = Rectangle {
                            x: draw_x,
                            y: draw_y,
                            width: out_w,
                            height: out_h,
                        };
                        let needs_clip = draw_rect.x < clip.x - 0.25
                            || draw_rect.y < clip.y - 0.25
                            || draw_rect.x + draw_rect.width > clip.x + clip.width + 0.25
                            || draw_rect.y + draw_rect.height > clip.y + clip.height + 0.25;
                        let img = adv_image::Image::new(handle)
                            .filter_method(adv_image::FilterMethod::Linear)
                            .snap(scale <= 1.05);
                        if needs_clip {
                            iced::advanced::Renderer::with_layer(skia, clip, |r| {
                                adv_image::Renderer::draw_image(r, img, draw_rect, clip);
                            });
                        } else {
                            adv_image::Renderer::draw_image(skia, img, draw_rect, clip);
                        }
                        return;
                    }
                }
            }
        }
    }

    let _ = text_hash;
    // Direct draw for sharp (`blur <= 0.35`) layers or non-`tiny-skia` (`wgpu`) 5x5 Gaussian tap fallback.
    for &(dx, dy, blur, color) in layers.iter().rev() {
        if color.a <= 1e-4 {
            continue;
        }
        if blur <= 0.35 {
            renderer.fill_paragraph(para, Point::new(pos.x + dx, pos.y + dy), color, clip);
            continue;
        }

        // 5x5 separable Gaussian tap grid scaled by `sigma = blur * 0.5`.
        // Per-tap alpha `1 - (1 - a)^w` guarantees overlapping interior taps sum to exact `color.a`!
        let sigma = (blur * 0.5).clamp(0.4, 10.0);
        let step = (sigma * 0.72).max(0.5);
        const W1D: [f32; 5] = [0.061_36, 0.244_77, 0.387_74, 0.244_77, 0.061_36];
        let one_minus_a = (1.0 - color.a).clamp(1e-4, 1.0);
        for (iy, &wy) in W1D.iter().enumerate() {
            let oy = ((iy as f32) - 2.0) * step;
            for (ix, &wx) in W1D.iter().enumerate() {
                let ox = ((ix as f32) - 2.0) * step;
                let w = wx * wy;
                let tap_a = (1.0 - one_minus_a.powf(w)).clamp(0.0, 1.0);
                if tap_a <= 1e-4 {
                    continue;
                }
                renderer.fill_paragraph(
                    para,
                    Point::new(pos.x + dx + ox, pos.y + dy + oy),
                    Color { a: tap_a, ..color },
                    clip,
                );
            }
        }
    }
}

/// Draws multi-layer text shadows behind a shaped `cosmic_text::Buffer` (`RawTextBuffer`),
/// preserving exact HarfBuzz GPOS kerning, `letter-spacing`, and OpenType font features on BOTH
/// `wgpu` and `tiny-skia`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_raw_text_shadow<Renderer>(
    renderer: &mut Renderer,
    buffer: &std::sync::Arc<iced_graphics::text::cosmic_text::Buffer>,
    min_bounds: iced::Size,
    pos: Point,
    clip: Rectangle,
    text_hash: u64,
    layers: &[(f32, f32, f32, Color)],
) where
    Renderer: adv_text::Renderer + 'static,
{
    if layers.is_empty() || min_bounds.width <= 0.0 || min_bounds.height <= 0.0 {
        return;
    }
    #[cfg(not(any(feature = "wgpu", feature = "tiny-skia")))]
    let _ = text_hash;

    #[cfg(feature = "wgpu")]
    {
        let any_blurred = layers.iter().any(|&(_, _, blur, c)| c.a > 1e-4 && blur > 0.35);
        if any_blurred && crate::gpu::is_wgpu_renderer(renderer) {
            let max_blur = layers
                .iter()
                .filter(|l| l.3.a > 1e-4)
                .map(|l| l.2)
                .fold(0.0f32, f32::max);
            let bp = (max_blur * 1.5 + 2.0).ceil().clamp(2.0, 64.0);
            let ox = (pos.x - bp).floor();
            let oy = (pos.y - bp).floor();
            let cw = (min_bounds.width + 2.0 * bp + 2.0).ceil().clamp(1.0, 2048.0);
            let ch = (min_bounds.height + 2.0 * bp + 2.0).ceil().clamp(1.0, 1024.0);
            let scale = crate::gpu::GpuSubtreeCapture::effective_scale();

            let mut gpu_key: u64 = 0x7368_6477_5241_5701;
            fnv1a_u64(&mut gpu_key, &text_hash.to_le_bytes());
            fnv1a_u64(&mut gpu_key, &f32_q(min_bounds.width).to_le_bytes());
            fnv1a_u64(&mut gpu_key, &f32_q(min_bounds.height).to_le_bytes());
            fnv1a_u64(&mut gpu_key, &f32_q(pos.x - pos.x.floor()).to_le_bytes());
            fnv1a_u64(&mut gpu_key, &f32_q(pos.y - pos.y.floor()).to_le_bytes());
            fnv1a_u64(&mut gpu_key, &f32_q(bp).to_le_bytes());
            fnv1a_u64(&mut gpu_key, &f32_q(scale).to_le_bytes());

            let cap_opt = match crate::gpu::get_cached_text_shadow(gpu_key) {
                Some(c) => Some(c),
                None => {
                    let cap_vp = Rectangle {
                        x: ox,
                        y: oy,
                        width: cw,
                        height: ch,
                    };
                    let captured = crate::gpu::GpuSubtreeCapture::capture_with_scale(
                        renderer,
                        ox,
                        oy,
                        cw,
                        ch,
                        scale,
                        cap_vp,
                        |r, vp| {
                            crate::frame_context::FrameContext::with(|fc| {
                                let _ = crate::backend::draw_raw_text(
                                    r,
                                    buffer,
                                    pos,
                                    Color::WHITE,
                                    *vp,
                                    fc,
                                );
                            });
                        },
                    );
                    if let Some(ref c) = captured {
                        crate::gpu::insert_cached_text_shadow(gpu_key, c.clone());
                    }
                    captured
                }
            };

            if let Some(cap) = cap_opt {
                let emit_shadow_layer =
                    |r: &mut Renderer, draw_rect: Rectangle, sigma_phys: f32, color: Color| {
                        let needs_clip = draw_rect.x < clip.x - 0.25
                            || draw_rect.y < clip.y - 0.25
                            || draw_rect.x + draw_rect.width > clip.x + clip.width + 0.25
                            || draw_rect.y + draw_rect.height > clip.y + clip.height + 0.25;
                        let tint = Some([color.r, color.g, color.b, color.a]);
                        if needs_clip {
                            iced::advanced::Renderer::with_layer(r, clip, |r| {
                                crate::gpu::draw_gpu_gaussian_blur(
                                    r,
                                    draw_rect,
                                    cap.pixels.clone(),
                                    cap.phys_w,
                                    cap.phys_h,
                                    cap.is_srgb,
                                    sigma_phys,
                                    tint,
                                    false,
                                );
                            });
                        } else {
                            crate::gpu::draw_gpu_gaussian_blur(
                                r,
                                draw_rect,
                                cap.pixels.clone(),
                                cap.phys_w,
                                cap.phys_h,
                                cap.is_srgb,
                                sigma_phys,
                                tint,
                                false,
                            );
                        }
                    };
                for &(dx, dy, blur, color) in layers.iter().rev() {
                    if color.a <= 1e-4 {
                        continue;
                    }
                    let draw_rect = Rectangle {
                        x: ox + dx,
                        y: oy + dy,
                        width: cw,
                        height: ch,
                    };
                    if draw_rect.intersection(&clip).is_none() {
                        continue;
                    }
                    // Route BOTH blurred and sharp layers through the GPU primitive queue so
                    // mixed sharp+blurred multi-layer shadows preserve exact CSS reverse order.
                    let sigma_phys = if blur <= 0.35 {
                        0.0
                    } else {
                        (blur * 0.5) * cap.scale
                    };
                    emit_shadow_layer(renderer, draw_rect, sigma_phys, color);
                }
                return;
            }
        }
    }

    #[cfg(feature = "tiny-skia")]
    {
        use iced::advanced::text::Renderer as TextRenderer;

        let any_blurred = layers.iter().any(|&(_, _, blur, c)| c.a > 1e-4 && blur > 0.35);
        if any_blurred {
            if let Some(skia) = downcast_skia_mut(renderer) {
                let tl_x = pos.x;
                let tl_y = pos.y;
                let mut pad_l = 2.0f32;
                let mut pad_r = 2.0f32;
                let mut pad_t = 2.0f32;
                let mut pad_b = 2.0f32;
                for &(dx, dy, blur, c) in layers {
                    if c.a <= 1e-4 {
                        continue;
                    }
                    let bp = (blur * 1.5).ceil() + 2.0;
                    pad_l = pad_l.max(bp - dx);
                    pad_r = pad_r.max(bp + dx);
                    pad_t = pad_t.max(bp - dy);
                    pad_b = pad_b.max(bp + dy);
                }
                let pl = pad_l.ceil().clamp(2.0, 64.0);
                let pr = pad_r.ceil().clamp(2.0, 64.0);
                let pt = pad_t.ceil().clamp(2.0, 64.0);
                let pb = pad_b.ceil().clamp(2.0, 64.0);

                let ox = (tl_x - pl).floor();
                let oy = (tl_y - pt).floor();
                let rel_x = pos.x - ox;
                let rel_y = pos.y - oy;
                let frac_x = tl_x - tl_x.floor();
                let frac_y = tl_y - tl_y.floor();

                let log_cw = (min_bounds.width + pl + pr + 2.0).ceil().clamp(1.0, 2048.0);
                let log_ch = (min_bounds.height + pt + pb + 2.0).ceil().clamp(1.0, 1024.0);
                let scale = super::compositor::OffscreenBuffer::effective_scale()
                    .min(2048.0 / log_cw)
                    .min(1024.0 / log_ch)
                    .clamp(0.5, 3.0);

                let scale_q = (scale * 64.0).round() as u32;
                let key = TextShadowCacheKey {
                    text_hash: text_hash ^ 0x5241_5753_4844_5701,
                    w_q: f32_q(min_bounds.width),
                    h_q: f32_q(min_bounds.height),
                    scale_q,
                    frac_x_q: f32_q(frac_x),
                    frac_y_q: f32_q(frac_y),
                    spec_hash: hash_text_shadow_layers(layers, scale),
                };

                let default_font = skia.default_font();
                let default_size = skia.default_size();

                let cached = crate::frame_context::FrameContext::with(|ctx| {
                    let mut cache = ctx.backend.skia.text_shadow_cache.borrow_mut();
                    if let Some(pos_idx) = cache.iter().position(|e| e.key == key) {
                        let last = cache.len() - 1;
                        if pos_idx != last {
                            cache[pos_idx..].rotate_left(1);
                        }
                        let e = &cache[last];
                        return Some((e.handle.clone(), e.pad_left, e.pad_top, e.out_w, e.out_h));
                    }

                    let cw = (log_cw * scale).ceil().clamp(1.0, 2048.0) as usize;
                    let ch = (log_ch * scale).ceil().clamp(1.0, 1024.0) as usize;
                    let n = cw * ch;

                    let mut tmp_renderer =
                        super::shadows::PooledRenderer::acquire(default_font, default_size);
                    let local_clip = Rectangle {
                        x: 0.0,
                        y: 0.0,
                        width: (cw as f32) / scale,
                        height: (ch as f32) / scale,
                    };
                    iced_graphics::text::Renderer::fill_raw(
                        &mut *tmp_renderer,
                        iced_graphics::text::Raw {
                            buffer: std::sync::Arc::downgrade(buffer),
                            position: Point::new(rel_x, rel_y),
                            color: Color::WHITE,
                            clip_bounds: local_clip,
                        },
                    );

                    let rgba = crate::frame_context::FrameContext::with(|ctx| {
                        let mut sc = ctx.effects_scratch.borrow_mut();
                        let mut clip_mask = sc.take_clip_mask(cw as u32, ch as u32)?;
                        let Some(pm_slice) = sc.borrow_pixmap_bytes(cw as u32, ch as u32) else {
                            sc.recycle_clip_mask(clip_mask);
                            return None;
                        };
                        let Some(mut pm) =
                            tiny_skia::PixmapMut::from_bytes(pm_slice, cw as u32, ch as u32)
                        else {
                            sc.recycle_clip_mask(clip_mask);
                            return None;
                        };
                        let vp = iced_graphics::Viewport::with_physical_size(
                            iced::Size::new(cw as u32, ch as u32),
                            scale,
                        );
                        tmp_renderer.draw(
                            &mut pm,
                            &mut clip_mask,
                            &vp,
                            &[local_clip],
                            Color::TRANSPARENT,
                        );
                        sc.recycle_clip_mask(clip_mask);

                        sc.glyph_alpha.clear();
                        sc.glyph_alpha.resize(n, 0.0);
                        for i in 0..n {
                            sc.glyph_alpha[i] = f32::from(sc.pm_bytes[i * 4 + 3]) / 255.0;
                        }
                        sc.accum.clear();
                        sc.accum.resize(n, [0.0f32; 4]);
                        sc.blur_buf.clear();
                        sc.blur_buf.resize(n, 0.0);

                        let EffectsScratch {
                            ref glyph_alpha,
                            ref mut blur_buf,
                            ref mut blur_tmp,
                            ref mut kernel,
                            ref mut accum,
                            ..
                        } = *sc;

                        for &(dx, dy, blur, color) in layers.iter().rev() {
                            if color.a <= 1e-4 {
                                continue;
                            }
                            let idx_dx = (dx * scale).round() as isize;
                            let idx_dy = (dy * scale).round() as isize;
                            blur_buf[..n].fill(0.0);
                            for y in 0..ch {
                                let sy = (y as isize) - idx_dy;
                                if sy < 0 || sy >= (ch as isize) {
                                    continue;
                                }
                                let srow = (sy as usize) * cw;
                                let drow = y * cw;
                                for x in 0..cw {
                                    let sx = (x as isize) - idx_dx;
                                    if sx >= 0 && sx < (cw as isize) {
                                        blur_buf[drow + x] = glyph_alpha[srow + sx as usize];
                                    }
                                }
                            }
                            if blur > 0.35 {
                                gaussian_blur_alpha(
                                    &mut blur_buf[..n],
                                    blur_tmp,
                                    kernel,
                                    cw,
                                    ch,
                                    blur * 0.5 * scale,
                                    0.0,
                                );
                            }
                            for i in 0..n {
                                let sa = (blur_buf[i] * color.a).clamp(0.0, 1.0);
                                if sa <= 1e-6 {
                                    continue;
                                }
                                let dst = accum[i];
                                let inv = 1.0 - sa;
                                accum[i] = [
                                    color.r * sa + dst[0] * inv,
                                    color.g * sa + dst[1] * inv,
                                    color.b * sa + dst[2] * inv,
                                    sa + dst[3] * inv,
                                ];
                            }
                        }

                        let mut rgba = vec![0u8; n * 4];
                        for (i, &p) in accum.iter().enumerate().take(n) {
                            if p[3] <= 1e-5 {
                                continue;
                            }
                            let idx = i * 4;
                            rgba[idx] = ((p[0] / p[3]) * 255.0).round().clamp(0.0, 255.0) as u8;
                            rgba[idx + 1] = ((p[1] / p[3]) * 255.0).round().clamp(0.0, 255.0) as u8;
                            rgba[idx + 2] = ((p[2] / p[3]) * 255.0).round().clamp(0.0, 255.0) as u8;
                            rgba[idx + 3] = (p[3] * 255.0).round().clamp(0.0, 255.0) as u8;
                        }
                        Some(rgba)
                    })?;

                    let handle = widget_image::Handle::from_rgba(cw as u32, ch as u32, rgba);
                    let out_w = (cw as f32) / scale;
                    let out_h = (ch as f32) / scale;
                    if cache.len() >= MAX_EFFECTS_CACHE_ENTRIES {
                        cache.remove(0);
                    }
                    cache.push(CachedTextShadowEntry {
                        key,
                        handle: handle.clone(),
                        pad_left: pl,
                        pad_top: pt,
                        out_w,
                        out_h,
                    });
                    Some((handle, pl, pt, out_w, out_h))
                });

                if let Some((handle, pad_left, pad_top, out_w, out_h)) = cached {
                    let draw_x = (tl_x - pad_left).floor();
                    let draw_y = (tl_y - pad_top).floor();
                    let draw_rect = Rectangle {
                        x: draw_x,
                        y: draw_y,
                        width: out_w,
                        height: out_h,
                    };
                    let needs_clip = draw_rect.x < clip.x - 0.25
                        || draw_rect.y < clip.y - 0.25
                        || draw_rect.x + draw_rect.width > clip.x + clip.width + 0.25
                        || draw_rect.y + draw_rect.height > clip.y + clip.height + 0.25;
                    let img = adv_image::Image::new(handle)
                        .filter_method(adv_image::FilterMethod::Linear)
                        .snap(scale <= 1.05);
                    if needs_clip {
                        iced::advanced::Renderer::with_layer(skia, clip, |r| {
                            adv_image::Renderer::draw_image(r, img, draw_rect, clip);
                        });
                    } else {
                        adv_image::Renderer::draw_image(skia, img, draw_rect, clip);
                    }
                    return;
                }
            }
        }
    }

    // Direct draw for sharp (`blur <= 0.35`) layers on either backend.
    for &(dx, dy, _blur, color) in layers.iter().rev() {
        if color.a <= 1e-4 {
            continue;
        }
        crate::frame_context::FrameContext::with(|fc| {
            let _ = crate::backend::draw_raw_text(
                renderer,
                buffer,
                Point::new(pos.x + dx, pos.y + dy),
                color,
                clip,
                fc,
            );
        });
    }
}
