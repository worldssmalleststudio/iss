//! CSS mask image evaluation over typed [`iss_core::values::MaskStack`] (`linear`, `radial`,
//! `conic`, edge gradients, images, clip/origin/size/repeat/composite/mode).

#[cfg(feature = "wgpu")]
use std::sync::Arc;

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use iced::{Padding, Rectangle};

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use super::shadows::rounded_rect_sdf;
#[cfg(feature = "wgpu")]
use super::shadows::{f32_q, fnv1a_u64, MAX_EFFECTS_CACHE_ENTRIES};

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use iss_core::values::{ConcreteGradient, MaskStack, PaintImage};
#[cfg(feature = "wgpu")]
use iss_core::values::{ResolvedCalcOp, ResolvedGradientKind, ResolvedLength};
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use iss_core::{
    BgSize, BgSizeDim, MaskClip, MaskComposite, MaskMode, MaskOrigin, ResolvedCorners,
};

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
fn composite_mask(op: MaskComposite, top: f32, bottom: f32) -> f32 {
    match op {
        MaskComposite::Add => (top + bottom * (1.0 - top)).clamp(0.0, 1.0),
        MaskComposite::Subtract => (top * (1.0 - bottom)).clamp(0.0, 1.0),
        MaskComposite::Intersect => (top * bottom).clamp(0.0, 1.0),
        MaskComposite::Exclude => (top * (1.0 - bottom) + bottom * (1.0 - top)).clamp(0.0, 1.0),
    }
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
fn box_inset_rect(
    bounds: Rectangle,
    border_widths: [f32; 4],
    user_pad: Padding,
    kind: u8, // 0=border, 1=padding, 2=content
) -> Rectangle {
    match kind {
        2 => {
            let l = border_widths[3] + user_pad.left;
            let r = border_widths[1] + user_pad.right;
            let t = border_widths[0] + user_pad.top;
            let b = border_widths[2] + user_pad.bottom;
            Rectangle {
                x: bounds.x + l,
                y: bounds.y + t,
                width: (bounds.width - l - r).max(0.0),
                height: (bounds.height - t - b).max(0.0),
            }
        }
        1 => {
            let l = border_widths[3];
            let r = border_widths[1];
            let t = border_widths[0];
            let b = border_widths[2];
            Rectangle {
                x: bounds.x + l,
                y: bounds.y + t,
                width: (bounds.width - l - r).max(0.0),
                height: (bounds.height - t - b).max(0.0),
            }
        }
        _ => bounds,
    }
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
pub(crate) fn scale_unit_gradient_to_tile(
    grad: &ConcreteGradient,
    tw: f32,
    th: f32,
) -> ConcreteGradient {
    grad.resolve_for_tile(tw, th)
}

/// Evaluates the CSS Masking Level 1 scalar mask field `[0.0, 1.0]` from a typed [`MaskStack`]
/// into reusable `field` for every pixel of `out_w x out_h` at `(origin_x, origin_y)`.
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn eval_mask_field(
    mask: &MaskStack,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: ResolvedCorners,
    user_pad: Padding,
    origin_x: f32,
    origin_y: f32,
    out_w: usize,
    out_h: usize,
    scale: f32,
    field: &mut Vec<f32>,
) {
    let n = out_w * out_h;
    field.clear();
    field.resize(n, 1.0);
    if mask.is_empty() {
        return;
    }

    let snap_rect = |r: Rectangle| -> Rectangle {
        let sx = r.x.round();
        let sy = r.y.round();
        Rectangle {
            x: sx,
            y: sy,
            width: ((r.x + r.width).round() - sx).max(1.0),
            height: ((r.y + r.height).round() - sy).max(1.0),
        }
    };

    let [bt, br, bb, bl] = border_widths;
    let pad_radii = border_radius.inset_edges(bt, br, bb, bl);
    let content_radii = border_radius.inset_edges(
        bt + user_pad.top,
        br + user_pad.right,
        bb + user_pad.bottom,
        bl + user_pad.left,
    );

    enum ResolvedMaskSource {
        Gradient(ConcreteGradient),
        Image(crate::backgrounds::CachedUrlImage),
    }

    struct ResolvedMaskLayer {
        source: ResolvedMaskSource,
        mode: MaskMode,
        composite: MaskComposite,
        clip_box: Option<(Rectangle, ResolvedCorners)>,
        grid: super::tiling::TileGridLayout,
    }

    let border_box_snapped = snap_rect(bounds);
    let pad_box_snapped = snap_rect(box_inset_rect(bounds, border_widths, user_pad, 1));
    let content_box_snapped = snap_rect(box_inset_rect(bounds, border_widths, user_pad, 2));

    let mut resolved_layers: Vec<ResolvedMaskLayer> = Vec::with_capacity(mask.len());
    for layer in mask.iter() {
        let clip_box: Option<(Rectangle, ResolvedCorners)> = match layer.clip {
            MaskClip::Padding => Some((pad_box_snapped, pad_radii)),
            MaskClip::Content => Some((content_box_snapped, content_radii)),
            MaskClip::NoClip => None,
            _ => Some((border_box_snapped, border_radius)),
        };
        let origin_rect = match layer.origin {
            MaskOrigin::Padding => pad_box_snapped,
            MaskOrigin::Content => content_box_snapped,
            _ => border_box_snapped,
        };
        let ow = origin_rect.width.max(1.0);
        let oh = origin_rect.height.max(1.0);
        let loaded_img = match &layer.source {
            PaintImage::Image(src) => crate::backgrounds::load_resolved_image_cached(src),
            PaintImage::Gradient(_) => None,
        };
        let (raw_tw, raw_th) = if let Some(ref img) = loaded_img {
            crate::backgrounds::resolve_bg_image_tile_size(
                Some(layer.size),
                img.width as f32,
                img.height as f32,
                ow,
                oh,
            )
        } else {
            match layer.size {
                BgSize::Auto | BgSize::Cover | BgSize::Contain => (ow, oh),
                BgSize::Custom(dx, dy) => {
                    let tw = match dx {
                        BgSizeDim::Auto => ow,
                        BgSizeDim::Px(px) => px,
                        BgSizeDim::Percent(p) => ow * (p / 100.0),
                    };
                    let th = match dy {
                        BgSizeDim::Auto => oh,
                        BgSizeDim::Px(px) => px,
                        BgSizeDim::Percent(p) => oh * (p / 100.0),
                    };
                    (tw.max(1.0), th.max(1.0))
                }
            }
        };
        let (rep_x, rep_y) = super::tiling::mask_repeat_axes(layer.repeat);
        let grid = super::tiling::compute_tile_grid(
            origin_rect.x,
            origin_rect.y,
            ow,
            oh,
            raw_tw,
            raw_th,
            rep_x,
            rep_y,
            &layer.position,
        );
        let source = match (&layer.source, loaded_img) {
            (PaintImage::Gradient(g), _) => {
                ResolvedMaskSource::Gradient(scale_unit_gradient_to_tile(g, grid.tw, grid.th))
            }
            (PaintImage::Image(_), Some(img)) => ResolvedMaskSource::Image(img),
            (PaintImage::Image(_), None) => continue,
        };
        resolved_layers.push(ResolvedMaskLayer {
            source,
            mode: layer.mode,
            composite: layer.composite,
            clip_box,
            grid,
        });
    }
    if resolved_layers.is_empty() {
        return;
    }

    let inv_scale = 1.0 / scale.max(1e-4);
    let mut row_ty: Vec<Option<f32>> = vec![None; resolved_layers.len()];
    for py in 0..out_h {
        let page_y = origin_y + (py as f32 + 0.5) * inv_scale;
        let row = py * out_w;
        for (li, rl) in resolved_layers.iter().enumerate() {
            row_ty[li] = super::tiling::sample_tile_axis(
                page_y - rl.grid.anchor_y,
                rl.grid.th,
                rl.grid.stride_y,
                rl.grid.repeat_y,
            );
        }
        for px in 0..out_w {
            let page_x = origin_x + (px as f32 + 0.5) * inv_scale;
            let mut acc = 0.0f32;
            for rev_i in (0..resolved_layers.len()).rev() {
                let rl = &resolved_layers[rev_i];
                let clip_cov = if let Some((cr, cr_radii)) = rl.clip_box {
                    if page_x < cr.x
                        || page_x > cr.x + cr.width
                        || page_y < cr.y
                        || page_y > cr.y + cr.height
                    {
                        0.0
                    } else if !cr_radii.is_zero() {
                        let d = rounded_rect_sdf(
                            page_x - cr.x,
                            page_y - cr.y,
                            cr.width,
                            cr.height,
                            cr_radii,
                        );
                        (0.5 - d * scale).clamp(0.0, 1.0)
                    } else {
                        1.0
                    }
                } else {
                    1.0
                };
                let val = if clip_cov <= 1e-5 {
                    0.0
                } else if let Some(ty) = row_ty[rev_i]
                    && let Some(tx) = super::tiling::sample_tile_axis(
                        page_x - rl.grid.anchor_x,
                        rl.grid.tw,
                        rl.grid.stride_x,
                        rl.grid.repeat_x,
                    )
                {
                    let rgba = match &rl.source {
                        ResolvedMaskSource::Gradient(grad) => {
                            crate::backgrounds::eval_concrete_gradient_at(grad, tx, ty)
                        }
                        ResolvedMaskSource::Image(img) => {
                            let ix = ((tx / rl.grid.tw) * img.width as f32)
                                .floor()
                                .clamp(0.0, (img.width.saturating_sub(1)) as f32)
                                as usize;
                            let iy = ((ty / rl.grid.th) * img.height as f32)
                                .floor()
                                .clamp(0.0, (img.height.saturating_sub(1)) as f32)
                                as usize;
                            let off = (iy * img.width as usize + ix) * 4;
                            let r = f32::from(img.rgba[off]) / 255.0;
                            let g = f32::from(img.rgba[off + 1]) / 255.0;
                            let b = f32::from(img.rgba[off + 2]) / 255.0;
                            let a = f32::from(img.rgba[off + 3]) / 255.0;
                            [r, g, b, a]
                        }
                    };
                    let raw = if rl.mode == MaskMode::Luminance {
                        ((0.2126 * rgba[0] + 0.7152 * rgba[1] + 0.0722 * rgba[2]) * rgba[3])
                            .clamp(0.0, 1.0)
                    } else {
                        rgba[3].clamp(0.0, 1.0)
                    };
                    (raw * clip_cov).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if rev_i + 1 == resolved_layers.len() {
                    acc = val;
                } else {
                    acc = composite_mask(rl.composite, val, acc);
                }
            }
            field[row + px] = acc;
        }
    }
}

#[cfg(feature = "wgpu")]
pub(crate) struct CachedGpuMaskEntry {
    key: u64,
    w: u32,
    h: u32,
    r8: Arc<[u8]>,
}

#[cfg(feature = "wgpu")]
#[allow(clippy::too_many_arguments)]
fn hash_gpu_mask_key(
    mask: &MaskStack,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: ResolvedCorners,
    user_pad: Padding,
    origin_x: f32,
    origin_y: f32,
    out_w: u32,
    out_h: u32,
    scale: f32,
) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_u64(&mut h, &(mask.len() as u64).to_le_bytes());
    for layer in mask.iter() {
        fnv1a_u64(
            &mut h,
            &[
                layer.mode as u8,
                layer.composite as u8,
                layer.repeat as u8,
                layer.origin as u8,
                layer.clip as u8,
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
                        BgSizeDim::Px(v) => {
                            fnv1a_u64(&mut h, &[1]);
                            fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
                        }
                        BgSizeDim::Percent(v) => {
                            fnv1a_u64(&mut h, &[2]);
                            fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
                        }
                    }
                }
            }
        }
        for pos_dim in [&layer.position.0, &layer.position.1] {
            match pos_dim {
                ResolvedLength::Px(v) => {
                    fnv1a_u64(&mut h, &[1]);
                    fnv1a_u64(&mut h, &f32_q(*v).to_le_bytes());
                }
                ResolvedLength::Percent(v) => {
                    fnv1a_u64(&mut h, &[2]);
                    fnv1a_u64(&mut h, &f32_q(*v).to_le_bytes());
                }
                ResolvedLength::Linear { pct, px } => {
                    fnv1a_u64(&mut h, &[3]);
                    fnv1a_u64(&mut h, &f32_q(*pct).to_le_bytes());
                    fnv1a_u64(&mut h, &f32_q(*px).to_le_bytes());
                }
                ResolvedLength::Calc(ops) => {
                    fnv1a_u64(&mut h, &[4]);
                    fnv1a_u64(&mut h, &(ops.len() as u32).to_le_bytes());
                    for op in ops.as_slice() {
                        match *op {
                            ResolvedCalcOp::Px(v) => {
                                fnv1a_u64(&mut h, &[1]);
                                fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
                            }
                            ResolvedCalcOp::Percent(v) => {
                                fnv1a_u64(&mut h, &[2]);
                                fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
                            }
                            ResolvedCalcOp::Add => fnv1a_u64(&mut h, &[3]),
                            ResolvedCalcOp::Sub => fnv1a_u64(&mut h, &[4]),
                            ResolvedCalcOp::Mul(v) => {
                                fnv1a_u64(&mut h, &[5]);
                                fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
                            }
                            ResolvedCalcOp::Div(v) => {
                                fnv1a_u64(&mut h, &[6]);
                                fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
                            }
                            ResolvedCalcOp::MulBinary => fnv1a_u64(&mut h, &[7]),
                            ResolvedCalcOp::DivBinary => fnv1a_u64(&mut h, &[8]),
                            ResolvedCalcOp::Min => fnv1a_u64(&mut h, &[9]),
                            ResolvedCalcOp::Max => fnv1a_u64(&mut h, &[10]),
                            ResolvedCalcOp::Clamp => fnv1a_u64(&mut h, &[11]),
                            ResolvedCalcOp::Round(strat) => {
                                fnv1a_u64(&mut h, &[12, strat as u8]);
                            }
                            ResolvedCalcOp::Abs => fnv1a_u64(&mut h, &[13]),
                            ResolvedCalcOp::Sign => fnv1a_u64(&mut h, &[14]),
                            ResolvedCalcOp::Mod => fnv1a_u64(&mut h, &[15]),
                            ResolvedCalcOp::RemOp => fnv1a_u64(&mut h, &[16]),
                        }
                    }
                }
            }
        }
        match &layer.source {
            PaintImage::Gradient(cg) => {
                fnv1a_u64(&mut h, &[1, u8::from(cg.repeating), cg.interp as u8]);
                match cg.kind {
                    ResolvedGradientKind::Linear { p0, p1 } => {
                        fnv1a_u64(&mut h, &[1]);
                        for v in [p0[0], p0[1], p1[0], p1[1]] {
                            fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
                        }
                    }
                    ResolvedGradientKind::Radial { center, rx, ry } => {
                        fnv1a_u64(&mut h, &[2]);
                        for v in [center[0], center[1], rx, ry] {
                            fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
                        }
                    }
                    ResolvedGradientKind::Conic {
                        center,
                        from_angle_rad,
                    } => {
                        fnv1a_u64(&mut h, &[3]);
                        for v in [center[0], center[1], from_angle_rad] {
                            fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
                        }
                    }
                }
                for st in cg.stops.as_slice() {
                    fnv1a_u64(&mut h, &[st.color.r, st.color.g, st.color.b, st.color.a]);
                    fnv1a_u64(&mut h, &f32_q(st.t).to_le_bytes());
                    fnv1a_u64(&mut h, &f32_q(st.hint_ratio).to_le_bytes());
                }
                if let Some(ref spec) = cg.tile_spec {
                    match &spec.kind {
                        iss_core::values::GradientKind::Linear { .. } => fnv1a_u64(&mut h, &[10]),
                        iss_core::values::GradientKind::Radial { shape, size, .. } => {
                            let ext_tag = match size {
                                iss_core::values::RadialSizeSpec::Extent(e) => *e as u8,
                                iss_core::values::RadialSizeSpec::ExplicitCircle(_) => 10,
                                iss_core::values::RadialSizeSpec::ExplicitEllipse(_, _) => 11,
                            };
                            fnv1a_u64(&mut h, &[11, *shape as u8, ext_tag]);
                        }
                        iss_core::values::GradientKind::Conic { .. } => fnv1a_u64(&mut h, &[12]),
                    }
                }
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
    fnv1a_u64(&mut h, &f32_q(bounds.x - origin_x).to_le_bytes());
    fnv1a_u64(&mut h, &f32_q(bounds.y - origin_y).to_le_bytes());
    fnv1a_u64(&mut h, &f32_q(bounds.width).to_le_bytes());
    fnv1a_u64(&mut h, &f32_q(bounds.height).to_le_bytes());
    for v in border_widths {
        fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
    }
    for v in border_radius.to_array() {
        fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
    }
    for v in [user_pad.top, user_pad.right, user_pad.bottom, user_pad.left] {
        fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
    }
    fnv1a_u64(&mut h, &out_w.to_le_bytes());
    fnv1a_u64(&mut h, &out_h.to_le_bytes());
    fnv1a_u64(&mut h, &f32_q(scale).to_le_bytes());
    h
}

/// Evaluates and LRU-caches the CSS Masking Level 1 scalar mask field as compact `R8Unorm` bytes
/// (`out_w * out_h` bytes, 4x smaller than RGBA8) for single-pass GPU `MASK_COMPOSITE_WGSL`.
#[cfg(feature = "wgpu")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn cached_gpu_mask_r8(
    mask: &MaskStack,
    bounds: Rectangle,
    border_widths: [f32; 4],
    border_radius: ResolvedCorners,
    user_pad: Padding,
    origin_x: f32,
    origin_y: f32,
    out_w: u32,
    out_h: u32,
    scale: f32,
) -> Arc<[u8]> {
    let key = hash_gpu_mask_key(
        mask,
        bounds,
        border_widths,
        border_radius,
        user_pad,
        origin_x,
        origin_y,
        out_w,
        out_h,
        scale,
    );
    crate::frame_context::FrameContext::with(|ctx| {
        let mut cache = ctx.backend.wgpu.mask_cache.borrow_mut();
        if let Some(pos) = cache
            .iter()
            .position(|e| e.key == key && e.w == out_w && e.h == out_h)
        {
            let last = cache.len() - 1;
            if pos != last {
                cache[pos..].rotate_left(1);
            }
            return cache[last].r8.clone();
        }
        let w_us = out_w as usize;
        let h_us = out_h as usize;
        let r8_vec = crate::frame_context::FrameContext::with(|ctx| {
            let mut sc = ctx.effects_scratch.borrow_mut();
            eval_mask_field(
                mask,
                bounds,
                border_widths,
                border_radius,
                user_pad,
                origin_x,
                origin_y,
                w_us,
                h_us,
                scale,
                &mut sc.mask_field,
            );
            sc.mask_field
                .iter()
                .take(w_us * h_us)
                .map(|&v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
                .collect::<Vec<u8>>()
        });
        let r8: Arc<[u8]> = Arc::from(r8_vec);
        if cache.len() >= MAX_EFFECTS_CACHE_ENTRIES {
            cache.remove(0);
        }
        cache.push(CachedGpuMaskEntry {
            key,
            w: out_w,
            h: out_h,
            r8: r8.clone(),
        });
        r8
    })
}

#[cfg(all(test, any(feature = "tiny-skia", feature = "wgpu")))]
mod tests {
    use super::*;

    #[test]
    fn four_stop_scroll_fade_mask_preserves_middle_stops() {
        let style = iss_core::parse_classes(
            "mask-[linear-gradient(transparent,black_10%,black_90%,transparent)]",
        )
        .expect("parse mask");
        let computed = style.compute_default();
        let mask = &computed.effects.as_ref().expect("effects").mask;
        assert!(!mask.is_empty());
        let bounds = Rectangle {
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 100.0,
        };
        let mut field = Vec::new();
        eval_mask_field(
            mask,
            bounds,
            [0.0; 4],
            ResolvedCorners::ZERO,
            Padding::ZERO,
            0.0,
            0.0,
            20,
            100,
            1.0,
            &mut field,
        );
        assert!(field[10] < 0.1, "top edge should fade out, got {}", field[10]);
        assert!(
            (field[25 * 20 + 10] - 1.0).abs() < 1e-3,
            "25% must be opaque, got {}",
            field[25 * 20 + 10]
        );
        assert!(
            (field[50 * 20 + 10] - 1.0).abs() < 1e-3,
            "50% must be opaque, got {}",
            field[50 * 20 + 10]
        );
        assert!(
            (field[75 * 20 + 10] - 1.0).abs() < 1e-3,
            "75% must be opaque, got {}",
            field[75 * 20 + 10]
        );
        assert!(
            field[99 * 20 + 10] < 0.1,
            "bottom edge should fade out, got {}",
            field[99 * 20 + 10]
        );
    }

    #[test]
    fn mask_size_cover_vs_contain_on_svg_image_mask_diverge() {
        let svg = "data:image/svg+xml,<svg%20xmlns='http://www.w3.org/2000/svg'%20width='60'%20height='60'%20viewBox='0%200%2060%2060'><circle%20cx='30'%20cy='30'%20r='26'%20fill='white'/></svg>";
        let cover = iss_core::parse_classes(&format!(
            "mask-[url('{svg}')] mask-no-repeat mask-center mask-cover"
        ))
        .expect("parse mask-cover");
        let contain = iss_core::parse_classes(&format!(
            "mask-[url('{svg}')] mask-no-repeat mask-center mask-contain"
        ))
        .expect("parse mask-contain");
        let bounds = Rectangle {
            x: 0.0,
            y: 0.0,
            width: 140.0,
            height: 70.0,
        };
        let mut f_cover = Vec::new();
        let mut f_contain = Vec::new();
        eval_mask_field(
            &cover.compute_default().effects.as_ref().expect("effects").mask,
            bounds,
            [0.0; 4],
            ResolvedCorners::ZERO,
            Padding::ZERO,
            0.0,
            0.0,
            140,
            70,
            1.0,
            &mut f_cover,
        );
        eval_mask_field(
            &contain.compute_default().effects.as_ref().expect("effects").mask,
            bounds,
            [0.0; 4],
            ResolvedCorners::ZERO,
            Padding::ZERO,
            0.0,
            0.0,
            140,
            70,
            1.0,
            &mut f_contain,
        );
        // Near horizontal edges (x=15, y=35): cover expands the circle to 140x140 (visible),
        // while contain fits the circle to 70x70 centered (x=35..105, transparent at x=15).
        let idx = 35 * 140 + 15;
        assert!(
            f_cover[idx] > 0.8 && f_contain[idx] < 0.1,
            "mask-cover ({:.2}) and mask-contain ({:.2}) must diverge on non-square box",
            f_cover[idx],
            f_contain[idx]
        );
    }
}
