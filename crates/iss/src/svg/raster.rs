//! Software `tiny-skia` and zero-dependency pure-Rust `wgpu` rasterization + LRU caching for [`SvgScene`].

use iced::widget::image as widget_image;
use iced::Color;

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use crate::effects::PixelRect;
#[cfg(feature = "tiny-skia")]
use super::path::build_shape_path;
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use super::path::{shape_to_verbs, PathVerb};
#[cfg(feature = "tiny-skia")]
use super::{color_to_rgba8, CachedSvgEntry, SvgCacheKey, MAX_SVG_CACHE_ENTRIES};
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
use super::{SvgFillRule, SvgLineCap, SvgLineJoin, SvgScene, SvgShape, MAX_RASTER_DIM};


#[cfg(feature = "tiny-skia")]
pub(super) fn rasterize_svg_handle_skia_cached(
    parsed: &ParsedSvgXml,
    handle_id: u64,
    width_px: u32,
    height_px: u32,
    tint: Option<Color>,
) -> Option<(u64, std::sync::Arc<[u8]>)> {
    if width_px == 0 || height_px == 0 {
        return None;
    }
    let width_px = width_px.min(MAX_RASTER_DIM);
    let height_px = height_px.min(MAX_RASTER_DIM);
    let tint_rgba = tint.map(color_to_rgba8);
    let mut cache_key: u64 = 0xcbf2_9ce4_8422_2325;
    for v in [
        handle_id ^ 0x5A17_A9B3_12C4_8D3E,
        (u64::from(width_px) << 32) | u64::from(height_px),
        u64::from(tint_rgba.map_or(0u32, u32::from_le_bytes)) | if tint_rgba.is_some() { 1u64 << 32 } else { 0 },
    ] {
        cache_key ^= v;
        cache_key = cache_key.wrapping_mul(0x0000_0100_0000_01b3);
    }
    if cache_key == 0 {
        cache_key = 1;
    }
    // Check if Skia backend already cached a Handle for this `cache_key`; if so, pass empty Arc
    // only on hit? Keep a tiny placeholder check so miss rasterizes once.
    let already_cached = crate::frame_context::FrameContext::with(|ctx| {
        ctx.backend
            .skia
            .svg_rgba_handle_cache
            .borrow()
            .iter()
            .any(|(k, _)| *k == cache_key)
    });
    if already_cached {
        return Some((cache_key, std::sync::Arc::from([])));
    }
    let rgba = rasterize_parsed_svg_xml_rgba(parsed, width_px, height_px, tint)?;
    Some((cache_key, std::sync::Arc::from(rgba)))
}

#[cfg(feature = "tiny-skia")]
pub(super) fn rasterize_svg_scene_cached(
    scene: &SvgScene,
    scene_hash: u64,
    width_px: u32,
    height_px: u32,
    fill: Option<Color>,
    stroke: Option<Color>,
    stroke_width: f32,
) -> Option<widget_image::Handle> {
    if width_px == 0 || height_px == 0 {
        return None;
    }
    let width_px = width_px.min(MAX_RASTER_DIM);
    let height_px = height_px.min(MAX_RASTER_DIM);
    let eff_sw = if stroke.is_some() && stroke_width > 0.0 {
        stroke_width
    } else {
        0.0
    };
    let key = SvgCacheKey {
        w_px: width_px,
        h_px: height_px,
        fill_rgba: fill.map(color_to_rgba8),
        stroke_rgba: stroke.filter(|_| eff_sw > 0.0).map(color_to_rgba8),
        stroke_width_bits: if eff_sw == 0.0 { 0 } else { eff_sw.to_bits() },
        scene_hash,
    };

    crate::frame_context::FrameContext::with(|ctx| {
        let mut cache = ctx.backend.skia.svg_raster_cache.borrow_mut();
        if let Some(pos) = cache.iter().position(|e| e.key == key) {
            let last = cache.len() - 1;
            if pos != last {
                cache[pos..].rotate_left(1);
            }
            return Some(cache[last].handle.clone());
        }

        let handle = rasterize_svg_scene(scene, width_px, height_px, fill, stroke, stroke_width)?;
        if cache.len() >= MAX_SVG_CACHE_ENTRIES {
            cache.remove(0);
        }
        cache.push(CachedSvgEntry {
            key,
            handle: handle.clone(),
        });
        Some(handle)
    })
}

#[cfg(feature = "tiny-skia")]
pub(super) fn rasterize_svg_scene(
    scene: &SvgScene,
    width_px: u32,
    height_px: u32,
    fill: Option<Color>,
    stroke: Option<Color>,
    stroke_width: f32,
) -> Option<widget_image::Handle> {
    if width_px == 0 || height_px == 0 {
        return None;
    }
    let width_px = width_px.min(MAX_RASTER_DIM);
    let height_px = height_px.min(MAX_RASTER_DIM);
    let (vx, vy, vw, vh) = scene.view_box;
    if !vx.is_finite()
        || !vy.is_finite()
        || !vw.is_finite()
        || !vh.is_finite()
        || vw <= 1e-6
        || vh <= 1e-6
    {
        return None;
    }
    let _ = (width_px as usize)
        .checked_mul(height_px as usize)?
        .checked_mul(4)?;
    let mut pixmap = tiny_skia::Pixmap::new(width_px, height_px)?;

    // Standard SVG preserveAspectRatio="xMidYMid meet" transform.
    let sx = (width_px as f32) / vw;
    let sy = (height_px as f32) / vh;
    let scale = sx.min(sy);
    let tx = ((width_px as f32) - vw * scale) * 0.5 - vx * scale;
    let ty = ((height_px as f32) - vh * scale) * 0.5 - vy * scale;
    let ts = tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, tx, ty);

    let fill_rule = match scene.fill_rule {
        SvgFillRule::NonZero => tiny_skia::FillRule::Winding,
        SvgFillRule::EvenOdd => tiny_skia::FillRule::EvenOdd,
    };
    let line_cap = match scene.line_cap {
        SvgLineCap::Butt => tiny_skia::LineCap::Butt,
        SvgLineCap::Round => tiny_skia::LineCap::Round,
        SvgLineCap::Square => tiny_skia::LineCap::Square,
    };
    let line_join = match scene.line_join {
        SvgLineJoin::Miter => tiny_skia::LineJoin::Miter,
        SvgLineJoin::Round => tiny_skia::LineJoin::Round,
        SvgLineJoin::Bevel => tiny_skia::LineJoin::Bevel,
    };

    let fill_paint = fill.map(|c| {
        let mut p = tiny_skia::Paint {
            anti_alias: true,
            ..Default::default()
        };
        p.set_color_rgba8(
            (c.r * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.g * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.b * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.a * 255.0).round().clamp(0.0, 255.0) as u8,
        );
        p
    });

    let stroke_paint = stroke.filter(|_| stroke_width > 0.0).map(|c| {
        let mut p = tiny_skia::Paint {
            anti_alias: true,
            ..Default::default()
        };
        p.set_color_rgba8(
            (c.r * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.g * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.b * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.a * 255.0).round().clamp(0.0, 255.0) as u8,
        );
        p
    });

    let ts_stroke = tiny_skia::Stroke {
        width: stroke_width,
        line_cap,
        line_join,
        miter_limit: 4.0,
        dash: None,
    };

    for shape in &scene.shapes {
        let Some(path) = build_shape_path(shape) else {
            continue;
        };
        if let Some(fp) = &fill_paint
            && !matches!(shape, SvgShape::Line { .. }) {
                pixmap.fill_path(&path, fp, fill_rule, ts, None);
            }
        if let Some(sp) = &stroke_paint {
            pixmap.stroke_path(&path, sp, &ts_stroke, ts, None);
        }
    }

    // Un-premultiply tiny-skia RGBA to straight RGBA8 for `widget_image::Handle::from_rgba`.
    let mut rgba = Vec::with_capacity((width_px * height_px * 4) as usize);
    for px in pixmap.data().chunks_exact(4) {
        let [r, g, b, a] = [px[0], px[1], px[2], px[3]];
        if a == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            rgba.extend_from_slice(&[r, g, b, 255]);
        } else {
            let af = f32::from(a) / 255.0;
            rgba.push((f32::from(r) / af).round().min(255.0) as u8);
            rgba.push((f32::from(g) / af).round().min(255.0) as u8);
            rgba.push((f32::from(b) / af).round().min(255.0) as u8);
            rgba.push(a);
        }
    }

    Some(widget_image::Handle::from_rgba(width_px, height_px, rgba))
}

// ============================================================================
// Zero-Dependency Pure-Rust Vector Rasterizer (`wgpu` fast path - zero `usvg` / `fontdb` scan!)
// ============================================================================

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn flatten_quad(
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    tol_sq: f32,
    depth: u8,
    out: &mut Vec<(f32, f32)>,
) {
    let mx = 0.5 * (p0.0 + p2.0);
    let my = 0.5 * (p0.1 + p2.1);
    let dx = p1.0 - mx;
    let dy = p1.1 - my;
    if depth >= 7 || dx * dx + dy * dy <= tol_sq {
        out.push(p2);
        return;
    }
    let q0 = (0.5 * (p0.0 + p1.0), 0.5 * (p0.1 + p1.1));
    let q1 = (0.5 * (p1.0 + p2.0), 0.5 * (p1.1 + p2.1));
    let m = (0.5 * (q0.0 + q1.0), 0.5 * (q0.1 + q1.1));
    flatten_quad(p0, q0, m, tol_sq, depth + 1, out);
    flatten_quad(m, q1, p2, tol_sq, depth + 1, out);
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn flatten_cubic(
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
    tol_sq: f32,
    depth: u8,
    out: &mut Vec<(f32, f32)>,
) {
    let ux = 3.0 * p1.0 - 2.0 * p0.0 - p3.0;
    let uy = 3.0 * p1.1 - 2.0 * p0.1 - p3.1;
    let vx = 3.0 * p2.0 - 2.0 * p3.0 - p0.0;
    let vy = 3.0 * p2.1 - 2.0 * p3.1 - p0.1;
    let err_sq = (ux * ux).max(vx * vx) + (uy * uy).max(vy * vy);
    if depth >= 7 || err_sq <= 16.0 * tol_sq {
        out.push(p3);
        return;
    }
    let p01 = (0.5 * (p0.0 + p1.0), 0.5 * (p0.1 + p1.1));
    let p12 = (0.5 * (p1.0 + p2.0), 0.5 * (p1.1 + p2.1));
    let p23 = (0.5 * (p2.0 + p3.0), 0.5 * (p2.1 + p3.1));
    let p012 = (0.5 * (p01.0 + p12.0), 0.5 * (p01.1 + p12.1));
    let p123 = (0.5 * (p12.0 + p23.0), 0.5 * (p12.1 + p23.1));
    let m = (0.5 * (p012.0 + p123.0), 0.5 * (p012.1 + p123.1));
    flatten_cubic(p0, p01, p012, m, tol_sq, depth + 1, out);
    flatten_cubic(m, p123, p23, p3, tol_sq, depth + 1, out);
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn verbs_to_subpaths(
    verbs: &[PathVerb],
    scale: f32,
    tx: f32,
    ty: f32,
) -> Vec<(Vec<(f32, f32)>, bool)> {
    let map = |x: f32, y: f32| (x * scale + tx, y * scale + ty);
    let tol_sq = 0.18_f32 * 0.18_f32;
    let mut subpaths: Vec<(Vec<(f32, f32)>, bool)> = Vec::new();
    let mut cur_pts: Vec<(f32, f32)> = Vec::new();
    let mut cur = (0.0_f32, 0.0_f32);

    for &v in verbs {
        match v {
            PathVerb::MoveTo(x, y) => {
                if cur_pts.len() >= 2 {
                    subpaths.push((std::mem::take(&mut cur_pts), false));
                } else {
                    cur_pts.clear();
                }
                cur = map(x, y);
                cur_pts.push(cur);
            }
            PathVerb::LineTo(x, y) => {
                let p = map(x, y);
                if cur_pts.is_empty() {
                    cur_pts.push(cur);
                }
                cur_pts.push(p);
                cur = p;
            }
            PathVerb::QuadTo(x1, y1, x2, y2) => {
                let p1 = map(x1, y1);
                let p2 = map(x2, y2);
                if cur_pts.is_empty() {
                    cur_pts.push(cur);
                }
                flatten_quad(cur, p1, p2, tol_sq, 0, &mut cur_pts);
                cur = p2;
            }
            PathVerb::CubicTo(x1, y1, x2, y2, x3, y3) => {
                let p1 = map(x1, y1);
                let p2 = map(x2, y2);
                let p3 = map(x3, y3);
                if cur_pts.is_empty() {
                    cur_pts.push(cur);
                }
                flatten_cubic(cur, p1, p2, p3, tol_sq, 0, &mut cur_pts);
                cur = p3;
            }
            PathVerb::Close => {
                if cur_pts.len() >= 2 {
                    let first = cur_pts[0];
                    if (cur.0 - first.0).hypot(cur.1 - first.1) > 1e-4 {
                        cur_pts.push(first);
                    }
                    subpaths.push((std::mem::take(&mut cur_pts), true));
                    cur = first;
                } else {
                    cur_pts.clear();
                }
            }
        }
    }
    if cur_pts.len() >= 2 {
        subpaths.push((cur_pts, false));
    }
    subpaths
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
fn blend_premul_over(dst: &mut [f32; 4], src_rgba: [f32; 4], cov: f32) {
    let sa = (src_rgba[3] * cov).clamp(0.0, 1.0);
    if sa <= 1e-6 {
        return;
    }
    let inv = 1.0 - sa;
    dst[0] = src_rgba[0] * sa + dst[0] * inv;
    dst[1] = src_rgba[1] * sa + dst[1] * inv;
    dst[2] = src_rgba[2] * sa + dst[2] * inv;
    dst[3] = sa + dst[3] * inv;
}

/// Exact signed distance to a line segment `(a, b)` with configurable start/end caps.
/// Negative values are inside the stroke of half-width `half_w`.
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
fn segment_stroke_sdf(
    px: f32,
    py: f32,
    a: (f32, f32),
    b: (f32, f32),
    half_w: f32,
    start_cap: SvgLineCap,
    end_cap: SvgLineCap,
) -> f32 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len = dx.hypot(dy);
    if len <= 1e-5 {
        return match start_cap {
            SvgLineCap::Round => (px - a.0).hypot(py - a.1) - half_w,
            SvgLineCap::Square => (px - a.0).abs().max((py - a.1).abs()) - half_w,
            SvgLineCap::Butt => f32::INFINITY,
        };
    }
    let inv_len = 1.0 / len;
    let ux = dx * inv_len;
    let uy = dy * inv_len;
    let rx = px - a.0;
    let ry = py - a.1;
    let along = rx * ux + ry * uy;
    let perp = (rx * -uy + ry * ux).abs();

    if along < 0.0 {
        match start_cap {
            SvgLineCap::Round => along.hypot(perp) - half_w,
            SvgLineCap::Butt => {
                let ox = -along;
                let oy = (perp - half_w).max(0.0);
                ox.hypot(oy)
            }
            SvgLineCap::Square => {
                let ox = (-along - half_w).max(0.0);
                let oy = (perp - half_w).max(0.0);
                let out_d = ox.hypot(oy);
                let in_d = (-along - half_w).max(perp - half_w).min(0.0);
                out_d + in_d
            }
        }
    } else if along > len {
        let over = along - len;
        match end_cap {
            SvgLineCap::Round => over.hypot(perp) - half_w,
            SvgLineCap::Butt => {
                let oy = (perp - half_w).max(0.0);
                over.hypot(oy)
            }
            SvgLineCap::Square => {
                let ox = (over - half_w).max(0.0);
                let oy = (perp - half_w).max(0.0);
                let out_d = ox.hypot(oy);
                let in_d = (over - half_w).max(perp - half_w).min(0.0);
                out_d + in_d
            }
        }
    } else {
        perp - half_w
    }
}

/// Exact signed distance from `(px, py)` to a small convex polygon (`verts` in perimeter order).
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[inline]
fn convex_poly_sdf(px: f32, py: f32, verts: &[(f32, f32)]) -> f32 {
    let n = verts.len();
    let mut min_d2 = f32::INFINITY;
    let mut all_pos = true;
    let mut all_neg = true;
    for i in 0..n {
        let a = verts[i];
        let b = verts[(i + 1) % n];
        let ex = b.0 - a.0;
        let ey = b.1 - a.1;
        let rx = px - a.0;
        let ry = py - a.1;
        let cross = ex * ry - ey * rx;
        if cross < 0.0 {
            all_pos = false;
        } else if cross > 0.0 {
            all_neg = false;
        }
        let len2 = ex * ex + ey * ey;
        let d2 = if len2 <= 1e-10 {
            rx * rx + ry * ry
        } else {
            let t = ((rx * ex + ry * ey) / len2).clamp(0.0, 1.0);
            let dx = rx - t * ex;
            let dy = ry - t * ey;
            dx * dx + dy * dy
        };
        if d2 < min_d2 {
            min_d2 = d2;
        }
    }
    let dist = min_d2.sqrt();
    if all_pos || all_neg {
        -dist
    } else {
        dist
    }
}

/// Stamps an analytical `Miter` (with standard SVG `miter_limit = 4.0` bevel fallback) or `Bevel`
/// line join into `stroke_cov` at vertex `curr` between incoming `prev -> curr` and outgoing
/// `curr -> next`.
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[allow(clippy::too_many_arguments)]
fn stamp_line_join(
    prev: (f32, f32),
    curr: (f32, f32),
    next: (f32, f32),
    half_w: f32,
    join: SvgLineJoin,
    w: usize,
    h: usize,
    stroke_cov: &mut [f32],
    dirty_y0: &mut usize,
    dirty_y1: &mut usize,
) {
    let d1x = curr.0 - prev.0;
    let d1y = curr.1 - prev.1;
    let len1 = d1x.hypot(d1y);
    let d2x = next.0 - curr.0;
    let d2y = next.1 - curr.1;
    let len2 = d2x.hypot(d2y);
    if len1 <= 1e-5 || len2 <= 1e-5 {
        return;
    }
    let u1x = d1x / len1;
    let u1y = d1y / len1;
    let u2x = d2x / len2;
    let u2y = d2y / len2;
    let cross = u1x * u2y - u1y * u2x;
    if cross.abs() <= 1e-4 {
        return;
    }
    // Outer normals point away from the inside of the turn.
    let (n1, n2) = if cross > 0.0 {
        ((u1y, -u1x), (u2y, -u2x))
    } else {
        ((-u1y, u1x), (-u2y, u2x))
    };
    let c1 = (curr.0 + half_w * n1.0, curr.1 + half_w * n1.1);
    let c2 = (curr.0 + half_w * n2.0, curr.1 + half_w * n2.1);

    let mut verts_buf = [(0.0f32, 0.0f32); 4];
    let v_count: usize;
    match join {
        SvgLineJoin::Round => return,
        SvgLineJoin::Bevel => {
            verts_buf[0] = curr;
            verts_buf[1] = c1;
            verts_buf[2] = c2;
            v_count = 3;
        }
        SvgLineJoin::Miter => {
            let denom = 1.0 + (n1.0 * n2.0 + n1.1 * n2.1);
            // Standard SVG / tiny-skia `miter_limit = 4.0`: `|m - curr| / half_w = sqrt(2 / denom)`.
            if denom > 1e-4 && (2.0 / denom) <= 16.0 {
                let scale_m = half_w / denom;
                let m = (
                    curr.0 + scale_m * (n1.0 + n2.0),
                    curr.1 + scale_m * (n1.1 + n2.1),
                );
                verts_buf[0] = curr;
                verts_buf[1] = c1;
                verts_buf[2] = m;
                verts_buf[3] = c2;
                v_count = 4;
            } else {
                verts_buf[0] = curr;
                verts_buf[1] = c1;
                verts_buf[2] = c2;
                v_count = 3;
            }
        }
    }
    let verts = &verts_buf[..v_count];
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &(vx, vy) in verts {
        min_x = min_x.min(vx);
        max_x = max_x.max(vx);
        min_y = min_y.min(vy);
        max_y = max_y.max(vy);
    }
    let Some(rect) = PixelRect::from_extents_clamped(
        min_x - 1.5,
        min_y - 1.5,
        max_x + 1.5,
        max_y + 1.5,
        w as u32,
        h as u32,
    ) else {
        return;
    };
    let x0 = rect.x0() as usize;
    let x1 = rect.x1() as usize;
    let y0 = rect.y0() as usize;
    let y1 = rect.y1() as usize;
    *dirty_y0 = (*dirty_y0).min(y0);
    *dirty_y1 = (*dirty_y1).max(y1);
    for py in y0..y1 {
        let cy = (py as f32) + 0.5;
        let row_off = py * w;
        for px in x0..x1 {
            let cx = (px as f32) + 0.5;
            let sdf = convex_poly_sdf(cx, cy, verts);
            let cov = (0.5 - sdf).clamp(0.0, 1.0);
            if cov > stroke_cov[row_off + px] {
                stroke_cov[row_off + px] = cov;
            }
        }
    }
}

/// Pure-safe-Rust 4x4 SSAA scanline + analytical stroke rasterizer for [`SvgScene`].
/// Runs in `< 0.15ms` per icon with ZERO `usvg`, ZERO `resvg`, and ZERO `fontdb` disk scan!
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
pub(super) fn rasterize_svg_scene_pure_rgba(
    scene: &SvgScene,
    width_px: u32,
    height_px: u32,
    fill: Option<Color>,
    stroke: Option<Color>,
    stroke_width: f32,
) -> Option<Vec<u8>> {
    if width_px == 0 || height_px == 0 {
        return None;
    }
    let width_px = width_px.min(MAX_RASTER_DIM);
    let height_px = height_px.min(MAX_RASTER_DIM);
    let w = width_px as usize;
    let h = height_px as usize;
    let pixel_count = w.checked_mul(h)?;
    let rgba_len = pixel_count.checked_mul(4)?;
    let mut canvas = vec![[0.0_f32; 4]; pixel_count];
    if !rasterize_svg_scene_into_canvas(
        &mut canvas,
        width_px,
        height_px,
        scene,
        fill,
        stroke,
        stroke_width,
    ) {
        return None;
    }
    Some(unpremultiply_canvas_to_rgba(&canvas, rgba_len, None))
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn unpremultiply_canvas_to_rgba(
    canvas: &[[f32; 4]],
    rgba_len: usize,
    tint: Option<Color>,
) -> Vec<u8> {
    let tint_rgba = tint.map(|c| {
        [
            (c.r * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.g * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.b * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.a * 255.0).round().clamp(0.0, 255.0) as u8,
        ]
    });
    let mut rgba = vec![0u8; rgba_len];
    for (i, &[pr, pg, pb, pa]) in canvas.iter().enumerate() {
        let a = pa.clamp(0.0, 1.0);
        if a <= 1e-5 {
            continue;
        }
        let base = i * 4;
        let alpha_u8 = (a * 255.0).round().clamp(0.0, 255.0) as u8;
        if alpha_u8 == 0 {
            continue;
        }
        if let Some([tr, tg, tb, ta]) = tint_rgba {
            let eff_a = if ta == 255 {
                alpha_u8
            } else {
                ((u16::from(alpha_u8) * u16::from(ta) + 127) / 255) as u8
            };
            if eff_a == 0 {
                continue;
            }
            rgba[base] = tr;
            rgba[base + 1] = tg;
            rgba[base + 2] = tb;
            rgba[base + 3] = eff_a;
        } else {
            let inv_a = 1.0 / a;
            rgba[base] = (pr * inv_a * 255.0).round().clamp(0.0, 255.0) as u8;
            rgba[base + 1] = (pg * inv_a * 255.0).round().clamp(0.0, 255.0) as u8;
            rgba[base + 2] = (pb * inv_a * 255.0).round().clamp(0.0, 255.0) as u8;
            rgba[base + 3] = alpha_u8;
        }
    }
    rgba
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn rasterize_svg_scene_into_canvas(
    canvas: &mut [[f32; 4]],
    width_px: u32,
    height_px: u32,
    scene: &SvgScene,
    fill: Option<Color>,
    stroke: Option<Color>,
    stroke_width: f32,
) -> bool {
    let (vx, vy, vw, vh) = scene.view_box;
    if !vx.is_finite()
        || !vy.is_finite()
        || !vw.is_finite()
        || !vh.is_finite()
        || vw <= 1e-6
        || vh <= 1e-6
    {
        return false;
    }

    let w = width_px as usize;
    let h = height_px as usize;
    let Some(pixel_count) = w.checked_mul(h) else {
        return false;
    };
    if canvas.len() < pixel_count {
        return false;
    }
    let sx = (width_px as f32) / vw;
    let sy = (height_px as f32) / vh;
    let scale = sx.min(sy);
    let tx = ((width_px as f32) - vw * scale) * 0.5 - vx * scale;
    let ty = ((height_px as f32) - vh * scale) * 0.5 - vy * scale;

    let fill_rgba = fill.map(|c| [c.r, c.g, c.b, c.a]);
    let stroke_rgba = stroke.filter(|_| stroke_width > 0.0).map(|c| [c.r, c.g, c.b, c.a]);
    let half_w = (stroke_width * scale) * 0.5;

    let mut row_cov = vec![0u8; w];
    let mut xings: Vec<(f32, i32)> = Vec::with_capacity(32);
    let mut stroke_cov: Vec<f32> = Vec::new();
    const SUB: [f32; 4] = [0.125, 0.375, 0.625, 0.875];

    for shape in &scene.shapes {
        let verbs = shape_to_verbs(shape);
        if verbs.is_empty() {
            continue;
        }
        let subpaths = verbs_to_subpaths(&verbs, scale, tx, ty);
        if subpaths.is_empty() {
            continue;
        }

        // 1. Fill pass (4x4 SSAA scanline with NonZero / EvenOdd rule).
        if let Some(fc) = fill_rgba
            && !matches!(shape, SvgShape::Line { .. }) {
                let mut edges: Vec<(f32, f32, f32, f32, i32)> = Vec::new();
                let mut y_min_f = f32::INFINITY;
                let mut y_max_f = f32::NEG_INFINITY;
                for (pts, closed) in &subpaths {
                    if pts.len() < 2 {
                        continue;
                    }
                    let push_edge = |a: (f32, f32),
                                     b: (f32, f32),
                                     edges: &mut Vec<(f32, f32, f32, f32, i32)>,
                                     ymin: &mut f32,
                                     ymax: &mut f32| {
                        if !a.0.is_finite()
                            || !a.1.is_finite()
                            || !b.0.is_finite()
                            || !b.1.is_finite()
                        {
                            return;
                        }
                        let dy = b.1 - a.1;
                        if dy.abs() <= 1e-6 {
                            return;
                        }
                        *ymin = ymin.min(a.1.min(b.1));
                        *ymax = ymax.max(a.1.max(b.1));
                        let dir = if dy > 0.0 { 1 } else { -1 };
                        edges.push((a.0, a.1, b.0, b.1, dir));
                    };
                    for pair in pts.windows(2) {
                        push_edge(pair[0], pair[1], &mut edges, &mut y_min_f, &mut y_max_f);
                    }
                    if !closed && pts.len() >= 3 {
                        push_edge(
                            *pts.last().unwrap(),
                            pts[0],
                            &mut edges,
                            &mut y_min_f,
                            &mut y_max_f,
                        );
                    }
                }
                let y_rect = if !edges.is_empty() && y_min_f.is_finite() && y_max_f.is_finite() {
                    PixelRect::from_extents_clamped(
                        0.0,
                        y_min_f,
                        width_px as f32,
                        y_max_f,
                        width_px,
                        height_px,
                    )
                } else {
                    None
                };
                if let Some(y_rect) = y_rect {
                    for py in y_rect.y_range() {
                        row_cov.fill(0);
                        for &sy_off in &SUB {
                            let scan_y = (py as f32) + sy_off;
                            xings.clear();
                            for &(ax, ay, bx, by, dir) in &edges {
                                if (ay <= scan_y && by > scan_y) || (by <= scan_y && ay > scan_y) {
                                    let t = (scan_y - ay) / (by - ay);
                                    let x = ax + t * (bx - ax);
                                    if x.is_finite() {
                                        xings.push((x, dir));
                                    }
                                }
                            }
                            if xings.len() < 2 {
                                continue;
                            }
                            xings.sort_by(|a, b| {
                                a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)
                            });
                            let mut winding = 0i32;
                            for i in 0..(xings.len() - 1) {
                                winding += xings[i].1;
                                let inside = match scene.fill_rule {
                                    SvgFillRule::NonZero => winding != 0,
                                    SvgFillRule::EvenOdd => (winding & 1) != 0,
                                };
                                if !inside {
                                    continue;
                                }
                                let xa = xings[i].0;
                                let xb = xings[i + 1].0;
                                if !xa.is_finite() || !xb.is_finite() || xb <= xa {
                                    continue;
                                }
                                let Some(x_rect) = PixelRect::from_extents_clamped(
                                    xa, 0.0, xb, 1.0, width_px, 1,
                                ) else {
                                    continue;
                                };
                                let px0 = x_rect.x0() as usize;
                                let px1 = x_rect.x1() as usize;
                                if px0 >= px1 {
                                    continue;
                                }
                                for (px, slot) in row_cov[px0..px1].iter_mut().enumerate() {
                                    let base_x = (px0 + px) as f32;
                                    let mut c = 0u8;
                                    for &sx_off in &SUB {
                                        let sample_x = base_x + sx_off;
                                        if sample_x >= xa && sample_x < xb {
                                            c += 1;
                                        }
                                    }
                                    *slot = slot.saturating_add(c);
                                }
                            }
                        }
                        let row_off = py * w;
                        for (px, &cnt) in row_cov.iter().enumerate() {
                            if cnt > 0 {
                                blend_premul_over(
                                    &mut canvas[row_off + px],
                                    fc,
                                    f32::from(cnt) * (1.0 / 16.0),
                                );
                            }
                        }
                    }
                }
            }

        // 2. Stroke pass (exact analytical capsule / cap SDF, unioned per shape with max coverage).
        if let Some(sc) = stroke_rgba {
            if stroke_cov.len() != pixel_count {
                stroke_cov.resize(pixel_count, 0.0);
            } else {
                stroke_cov.fill(0.0);
            }
            let pad = half_w + 1.5;
            let mut dirty_y0 = h;
            let mut dirty_y1 = 0usize;
            for (pts, closed) in &subpaths {
                let seg_count = pts.len().saturating_sub(1);
                if seg_count == 0 {
                    continue;
                }
                let interior_cap = if scene.line_join == SvgLineJoin::Round {
                    SvgLineCap::Round
                } else {
                    SvgLineCap::Butt
                };
                for (seg_idx, pair) in pts.windows(2).enumerate() {
                    let a = pair[0];
                    let b = pair[1];
                    let start_cap = if !closed && seg_idx == 0 {
                        scene.line_cap
                    } else {
                        interior_cap
                    };
                    let end_cap = if !closed && seg_idx + 1 == seg_count {
                        scene.line_cap
                    } else {
                        interior_cap
                    };
                    let Some(rect) = PixelRect::from_extents_clamped(
                        a.0.min(b.0) - pad,
                        a.1.min(b.1) - pad,
                        a.0.max(b.0) + pad,
                        a.1.max(b.1) + pad,
                        width_px,
                        height_px,
                    ) else {
                        continue;
                    };
                    let x0 = rect.x0() as usize;
                    let x1 = rect.x1() as usize;
                    let y0 = rect.y0() as usize;
                    let y1 = rect.y1() as usize;
                    dirty_y0 = dirty_y0.min(y0);
                    dirty_y1 = dirty_y1.max(y1);
                    for py in y0..y1 {
                        let cy = (py as f32) + 0.5;
                        let row_off = py * w;
                        for px in x0..x1 {
                            let cx = (px as f32) + 0.5;
                            let sdf = segment_stroke_sdf(cx, cy, a, b, half_w, start_cap, end_cap);
                            let cov = (0.5 - sdf).clamp(0.0, 1.0);
                            if cov > stroke_cov[row_off + px] {
                                stroke_cov[row_off + px] = cov;
                            }
                        }
                    }
                }
                if scene.line_join != SvgLineJoin::Round && seg_count >= 2 {
                    for i in 1..seg_count {
                        stamp_line_join(
                            pts[i - 1],
                            pts[i],
                            pts[i + 1],
                            half_w,
                            scene.line_join,
                            w,
                            h,
                            &mut stroke_cov,
                            &mut dirty_y0,
                            &mut dirty_y1,
                        );
                    }
                    if *closed {
                        stamp_line_join(
                            pts[seg_count - 1],
                            pts[0],
                            pts[1],
                            half_w,
                            scene.line_join,
                            w,
                            h,
                            &mut stroke_cov,
                            &mut dirty_y0,
                            &mut dirty_y1,
                        );
                    }
                }
            }
            if dirty_y0 < dirty_y1 {
                for py in dirty_y0..dirty_y1 {
                    let row_off = py * w;
                    for px in 0..w {
                        let cov = stroke_cov[row_off + px];
                        if cov > 1e-4 {
                            blend_premul_over(&mut canvas[row_off + px], sc, cov);
                        }
                    }
                }
            }
        }
    }

    true
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn parse_xml_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let bytes = tag.as_bytes();
    let name_b = name.as_bytes();
    let mut i = 0usize;
    while i + name_b.len() + 2 <= bytes.len() {
        let prev_ok = i == 0 || bytes[i - 1].is_ascii_whitespace();
        if prev_ok && bytes[i..].starts_with(name_b) {
            let mut j = i + name_b.len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'=' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < bytes.len() && (bytes[j] == b'"' || bytes[j] == b'\'') {
                    let q = bytes[j];
                    let start = j + 1;
                    let mut end = start;
                    while end < bytes.len() && bytes[end] != q {
                        end += 1;
                    }
                    if end <= bytes.len() {
                        return Some(&tag[start..end]);
                    }
                }
            }
        }
        i += 1;
    }
    None
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn parse_svg_num_attr(tag: &str, name: &str) -> Option<f32> {
    let raw = parse_xml_attr(tag, name)?.trim();
    let stripped = raw.strip_suffix("px").unwrap_or(raw).trim();
    stripped.parse::<f32>().ok().filter(|v| v.is_finite())
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn parse_svg_color_attr(raw: &str) -> Option<Color> {
    let t = raw.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("none") {
        return None;
    }
    let c = iss_core::parse_arbitrary_color(t)
        .or_else(|| iss_core::color::parse_color_token(t))
        .or_else(|| match t.to_ascii_lowercase().as_str() {
            "red" => Some(iss_core::IssColor::rgba(255, 0, 0, 255)),
            "green" => Some(iss_core::IssColor::rgba(0, 128, 0, 255)),
            "blue" => Some(iss_core::IssColor::rgba(0, 0, 255, 255)),
            "yellow" => Some(iss_core::IssColor::rgba(255, 255, 0, 255)),
            "cyan" => Some(iss_core::IssColor::rgba(0, 255, 255, 255)),
            "magenta" => Some(iss_core::IssColor::rgba(255, 0, 255, 255)),
            "orange" => Some(iss_core::IssColor::rgba(255, 165, 0, 255)),
            "purple" => Some(iss_core::IssColor::rgba(128, 0, 128, 255)),
            "gray" | "grey" => Some(iss_core::IssColor::rgba(128, 128, 128, 255)),
            "currentcolor" => Some(iss_core::IssColor::BLACK),
            _ => None,
        })?;
    Some(Color::from_rgba8(c.r, c.g, c.b, f32::from(c.a) / 255.0))
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn parse_svg_points(raw: &str) -> Vec<(f32, f32)> {
    let nums: Vec<f32> = raw
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok().filter(|v| v.is_finite()))
        .collect();
    nums.chunks_exact(2).map(|c| (c[0], c[1])).collect()
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
pub(crate) struct ParsedSvgXmlLayer {
    scene: SvgScene,
    fill: Option<Color>,
    stroke: Option<Color>,
    stroke_width: f32,
}

/// Pre-parsed pure-Rust geometric SVG representation used by `IssSvgHandle` to bypass
/// `iced_wgpu::image::vector::Cache::load()` and its synchronous `usvg::fontdb` disk scan
/// whenever an SVG contains no `<text>` or unsupported advanced SVG features.
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
pub(crate) struct ParsedSvgXml {
    pub(crate) intrinsic_w: u32,
    pub(crate) intrinsic_h: u32,
    layers: Vec<ParsedSvgXmlLayer>,
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[derive(Clone, Copy)]
struct XmlPaintState {
    fill: Option<Color>,
    stroke: Option<Color>,
    stroke_width: f32,
    opacity: f32,
    fill_opacity: f32,
    stroke_opacity: f32,
    fill_rule: SvgFillRule,
    line_cap: SvgLineCap,
    line_join: SvgLineJoin,
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
impl XmlPaintState {
    fn inherit_from(&self, tag: &str) -> Self {
        let fill = match parse_xml_attr(tag, "fill") {
            Some(v) => parse_svg_color_attr(v),
            None => self.fill,
        };
        let stroke = match parse_xml_attr(tag, "stroke") {
            Some(v) => parse_svg_color_attr(v),
            None => self.stroke,
        };
        let stroke_width = parse_svg_num_attr(tag, "stroke-width").unwrap_or(self.stroke_width);
        let opacity = self.opacity * parse_svg_num_attr(tag, "opacity").unwrap_or(1.0).clamp(0.0, 1.0);
        let fill_opacity =
            self.fill_opacity * parse_svg_num_attr(tag, "fill-opacity").unwrap_or(1.0).clamp(0.0, 1.0);
        let stroke_opacity = self.stroke_opacity
            * parse_svg_num_attr(tag, "stroke-opacity")
                .unwrap_or(1.0)
                .clamp(0.0, 1.0);
        let fill_rule = match parse_xml_attr(tag, "fill-rule").map(str::trim) {
            Some(r) if r.eq_ignore_ascii_case("evenodd") => SvgFillRule::EvenOdd,
            Some(r) if r.eq_ignore_ascii_case("nonzero") => SvgFillRule::NonZero,
            _ => self.fill_rule,
        };
        let line_cap = match parse_xml_attr(tag, "stroke-linecap").map(str::trim) {
            Some(c) if c.eq_ignore_ascii_case("round") => SvgLineCap::Round,
            Some(c) if c.eq_ignore_ascii_case("square") => SvgLineCap::Square,
            Some(c) if c.eq_ignore_ascii_case("butt") => SvgLineCap::Butt,
            _ => self.line_cap,
        };
        let line_join = match parse_xml_attr(tag, "stroke-linejoin").map(str::trim) {
            Some(j) if j.eq_ignore_ascii_case("round") => SvgLineJoin::Round,
            Some(j) if j.eq_ignore_ascii_case("bevel") => SvgLineJoin::Bevel,
            Some(j) if j.eq_ignore_ascii_case("miter") => SvgLineJoin::Miter,
            _ => self.line_join,
        };
        Self {
            fill,
            stroke,
            stroke_width,
            opacity,
            fill_opacity,
            stroke_opacity,
            fill_rule,
            line_cap,
            line_join,
        }
    }
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
fn contains_ascii_ci(haystack: &str, needle: &str) -> bool {
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    if nb.is_empty() || nb.len() > hb.len() {
        return false;
    }
    hb.windows(nb.len())
        .any(|w| w.eq_ignore_ascii_case(nb))
}

/// Parses a pure geometric SVG document into [`ParsedSvgXml`] with zero `usvg` / `fontdb` usage.
///
/// Returns `None` if the SVG contains `<text>` elements, gradients, filters, masks, transforms,
/// inline `style=` rules, or unknown elements so the caller falls back cleanly to `renderer.draw_svg`.
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
pub(crate) fn parse_svg_xml_pure(xml: &str) -> Option<ParsedSvgXml> {
    const UNSUPPORTED_TOKENS: &[&str] = &[
        "<text",
        "<tspan",
        "<image",
        "<use",
        "<filter",
        "<mask",
        "<clippath",
        "<lineargradient",
        "<radialgradient",
        "<pattern",
        "<style",
        "<foreignobject",
        "<symbol",
        "<switch",
        "<defs",
        "transform=",
        "style=",
        "url(",
        "stroke-dasharray=",
        "clip-path=",
        "filter=",
        "mask=",
        "preserveaspectratio=",
    ];
    for tok in UNSUPPORTED_TOKENS {
        if contains_ascii_ci(xml, tok) {
            return None;
        }
    }

    let svg_start = xml.find("<svg").or_else(|| xml.find("<SVG"))?;
    let svg_tag_end = svg_start + xml[svg_start..].find('>')?;
    let svg_tag = &xml[svg_start..=svg_tag_end];

    let view_box = parse_xml_attr(svg_tag, "viewBox").and_then(|vb| {
        let nums: Vec<f32> = vb
            .split(|c: char| c.is_ascii_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<f32>().ok().filter(|v| v.is_finite()))
            .collect();
        (nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0)
            .then_some((nums[0], nums[1], nums[2], nums[3]))
    });
    let w_attr = parse_svg_num_attr(svg_tag, "width").filter(|&v| v > 0.0);
    let h_attr = parse_svg_num_attr(svg_tag, "height").filter(|&v| v > 0.0);
    let intrinsic_w_f = w_attr.or_else(|| view_box.map(|v| v.2))?;
    let intrinsic_h_f = h_attr.or_else(|| view_box.map(|v| v.3))?;
    let (vx, vy, vw, vh) = view_box.unwrap_or((0.0, 0.0, intrinsic_w_f, intrinsic_h_f));
    let intrinsic_w = (intrinsic_w_f.round() as u32).clamp(1, MAX_RASTER_DIM);
    let intrinsic_h = (intrinsic_h_f.round() as u32).clamp(1, MAX_RASTER_DIM);

    let root_base = XmlPaintState {
        fill: Some(Color::BLACK),
        stroke: None,
        stroke_width: 1.0,
        opacity: 1.0,
        fill_opacity: 1.0,
        stroke_opacity: 1.0,
        fill_rule: SvgFillRule::NonZero,
        line_cap: SvgLineCap::Butt,
        line_join: SvgLineJoin::Miter,
    };
    let mut state_stack = vec![root_base.inherit_from(svg_tag)];
    let mut layers: Vec<ParsedSvgXmlLayer> = Vec::new();
    let mut skip_depth: usize = 0;

    let mut cursor = svg_tag_end + 1;
    while let Some(rel_lt) = xml[cursor..].find('<') {
        let tag_start = cursor + rel_lt;
        let Some(rel_gt) = xml[tag_start..].find('>') else {
            break;
        };
        let tag_end = tag_start + rel_gt;
        let tag = &xml[tag_start..=tag_end];
        cursor = tag_end + 1;

        let inner = tag.trim_start_matches('<').trim_end_matches('>').trim();
        if inner.starts_with('!') || inner.starts_with('?') {
            continue;
        }
        let self_closing = inner.ends_with('/');
        if let Some(closing) = inner.strip_prefix('/') {
            let name = closing
                .split(|c: char| c.is_ascii_whitespace())
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if skip_depth > 0 {
                if matches!(name.as_str(), "title" | "desc" | "metadata") {
                    skip_depth = skip_depth.saturating_sub(1);
                }
                continue;
            }
            if name == "g" && state_stack.len() > 1 {
                state_stack.pop();
            } else if name == "svg" {
                break;
            }
            continue;
        }
        let name = inner
            .split(|c: char| c.is_ascii_whitespace() || c == '/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if skip_depth > 0 {
            if !self_closing && matches!(name.as_str(), "title" | "desc" | "metadata") {
                skip_depth += 1;
            }
            continue;
        }
        if matches!(name.as_str(), "title" | "desc" | "metadata") {
            if !self_closing {
                skip_depth = 1;
            }
            continue;
        }
        if name == "g" {
            if !self_closing {
                let next_state = state_stack.last().copied().unwrap_or(root_base).inherit_from(tag);
                state_stack.push(next_state);
            }
            continue;
        }

        let paint = state_stack.last().copied().unwrap_or(root_base).inherit_from(tag);
        let mut scene = SvgScene::with_view_box(vx, vy, vw, vh)
            .fill_rule(paint.fill_rule)
            .line_cap(paint.line_cap)
            .line_join(paint.line_join);
        let added = match name.as_str() {
            "rect" => {
                let x = parse_svg_num_attr(tag, "x").unwrap_or(0.0);
                let y = parse_svg_num_attr(tag, "y").unwrap_or(0.0);
                let w = parse_svg_num_attr(tag, "width").unwrap_or(0.0);
                let h = parse_svg_num_attr(tag, "height").unwrap_or(0.0);
                if w > 0.0 && h > 0.0 {
                    let rx = parse_svg_num_attr(tag, "rx").unwrap_or(0.0);
                    let ry = parse_svg_num_attr(tag, "ry").unwrap_or(rx);
                    scene = scene.rounded_rect(x, y, w, h, rx, ry);
                    true
                } else {
                    false
                }
            }
            "circle" => {
                let cx = parse_svg_num_attr(tag, "cx").unwrap_or(0.0);
                let cy = parse_svg_num_attr(tag, "cy").unwrap_or(0.0);
                let r = parse_svg_num_attr(tag, "r").unwrap_or(0.0);
                if r > 0.0 {
                    scene = scene.circle(cx, cy, r);
                    true
                } else {
                    false
                }
            }
            "ellipse" => {
                let cx = parse_svg_num_attr(tag, "cx").unwrap_or(0.0);
                let cy = parse_svg_num_attr(tag, "cy").unwrap_or(0.0);
                let rx = parse_svg_num_attr(tag, "rx").unwrap_or(0.0);
                let ry = parse_svg_num_attr(tag, "ry").unwrap_or(0.0);
                if rx > 0.0 && ry > 0.0 {
                    scene = scene.ellipse(cx, cy, rx, ry);
                    true
                } else {
                    false
                }
            }
            "line" => {
                let x1 = parse_svg_num_attr(tag, "x1").unwrap_or(0.0);
                let y1 = parse_svg_num_attr(tag, "y1").unwrap_or(0.0);
                let x2 = parse_svg_num_attr(tag, "x2").unwrap_or(0.0);
                let y2 = parse_svg_num_attr(tag, "y2").unwrap_or(0.0);
                scene = scene.line(x1, y1, x2, y2);
                true
            }
            "polygon" => {
                let pts = parse_xml_attr(tag, "points")
                    .map(parse_svg_points)
                    .unwrap_or_default();
                if pts.len() >= 3 {
                    scene = scene.polygon(pts);
                    true
                } else {
                    false
                }
            }
            "polyline" => {
                let pts = parse_xml_attr(tag, "points")
                    .map(parse_svg_points)
                    .unwrap_or_default();
                if pts.len() >= 2 {
                    scene = scene.polyline(pts);
                    true
                } else {
                    false
                }
            }
            "path" => {
                if let Some(d) = parse_xml_attr(tag, "d") {
                    scene = scene.path(d);
                    true
                } else {
                    false
                }
            }
            _ => return None,
        };
        if !added {
            continue;
        }
        let fill = paint.fill.map(|c| Color {
            a: (c.a * paint.fill_opacity * paint.opacity).clamp(0.0, 1.0),
            ..c
        });
        let stroke = paint.stroke.map(|c| Color {
            a: (c.a * paint.stroke_opacity * paint.opacity).clamp(0.0, 1.0),
            ..c
        });
        layers.push(ParsedSvgXmlLayer {
            scene,
            fill,
            stroke,
            stroke_width: paint.stroke_width,
        });
    }

    if layers.is_empty() {
        return None;
    }

    Some(ParsedSvgXml {
        intrinsic_w,
        intrinsic_h,
        layers,
    })
}

/// Rasterizes a [`ParsedSvgXml`] into straight RGBA8 at `(width_px, height_px)` with optional
/// uniform color tint (matching `iced_wgpu::Svg::color` semantics).
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
pub(crate) fn rasterize_parsed_svg_xml_rgba(
    parsed: &ParsedSvgXml,
    width_px: u32,
    height_px: u32,
    tint: Option<Color>,
) -> Option<Vec<u8>> {
    if width_px == 0 || height_px == 0 {
        return None;
    }
    let width_px = width_px.min(MAX_RASTER_DIM);
    let height_px = height_px.min(MAX_RASTER_DIM);
    let pixel_count = (width_px as usize).checked_mul(height_px as usize)?;
    let rgba_len = pixel_count.checked_mul(4)?;
    let mut canvas = vec![[0.0_f32; 4]; pixel_count];
    for layer in &parsed.layers {
        let _ = rasterize_svg_scene_into_canvas(
            &mut canvas,
            width_px,
            height_px,
            &layer.scene,
            layer.fill,
            layer.stroke,
            layer.stroke_width,
        );
    }
    Some(unpremultiply_canvas_to_rgba(&canvas, rgba_len, tint))
}

/// Pure-safe-Rust SVG XML rasterizer for inline `data:image/svg+xml,...` and local `.svg`
/// background/mask assets (works identically on `wgpu`-only, `tiny-skia`-only, and `wasm32`).
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
pub(crate) fn rasterize_svg_xml_rgba(xml: &str) -> Option<(u32, u32, Vec<u8>)> {
    if let Some(parsed) = parse_svg_xml_pure(xml) {
        let rgba = rasterize_parsed_svg_xml_rgba(&parsed, parsed.intrinsic_w, parsed.intrinsic_h, None)?;
        return Some((parsed.intrinsic_w, parsed.intrinsic_h, rgba));
    }
    let svg_start = xml.find("<svg").or_else(|| xml.find("<SVG"))?;
    let svg_tag_end = svg_start + xml[svg_start..].find('>')?;
    let svg_tag = &xml[svg_start..=svg_tag_end];

    let view_box = parse_xml_attr(svg_tag, "viewBox").and_then(|vb| {
        let nums: Vec<f32> = vb
            .split(|c: char| c.is_ascii_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<f32>().ok().filter(|v| v.is_finite()))
            .collect();
        (nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0)
            .then_some((nums[0], nums[1], nums[2], nums[3]))
    });
    let w_attr = parse_svg_num_attr(svg_tag, "width");
    let h_attr = parse_svg_num_attr(svg_tag, "height");
    let (vx, vy, vw, vh) = match (view_box, w_attr, h_attr) {
        (Some(vb), _, _) => vb,
        (None, Some(w), Some(h)) if w > 0.0 && h > 0.0 => (0.0, 0.0, w, h),
        (None, Some(w), None) if w > 0.0 => (0.0, 0.0, w, w),
        (None, None, Some(h)) if h > 0.0 => (0.0, 0.0, h, h),
        _ => (0.0, 0.0, 64.0, 64.0),
    };
    let out_w = (w_attr.unwrap_or(vw).round() as u32).clamp(1, MAX_RASTER_DIM);
    let out_h = (h_attr.unwrap_or(vh).round() as u32).clamp(1, MAX_RASTER_DIM);
    let root_fill = parse_xml_attr(svg_tag, "fill")
        .map(parse_svg_color_attr)
        .unwrap_or(Some(Color::BLACK));
    let root_stroke = parse_xml_attr(svg_tag, "stroke").and_then(parse_svg_color_attr);
    let root_sw = parse_svg_num_attr(svg_tag, "stroke-width").unwrap_or(1.0);

    let pixel_count = (out_w as usize).checked_mul(out_h as usize)?;
    let mut accum = vec![[0.0f32; 4]; pixel_count];

    let mut cursor = svg_tag_end + 1;
    while let Some(rel_lt) = xml[cursor..].find('<') {
        let tag_start = cursor + rel_lt;
        let Some(rel_gt) = xml[tag_start..].find('>') else {
            break;
        };
        let tag_end = tag_start + rel_gt;
        let tag = &xml[tag_start..=tag_end];
        cursor = tag_end + 1;

        let inner = tag.trim_start_matches('<').trim_end_matches('>').trim();
        if inner.starts_with('/') || inner.starts_with('!') || inner.starts_with('?') {
            continue;
        }
        let name = inner
            .split(|c: char| c.is_ascii_whitespace() || c == '/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();

        let mut scene = SvgScene::with_view_box(vx, vy, vw, vh);
        let added = match name.as_str() {
            "rect" => {
                let x = parse_svg_num_attr(tag, "x").unwrap_or(0.0);
                let y = parse_svg_num_attr(tag, "y").unwrap_or(0.0);
                let w = parse_svg_num_attr(tag, "width").unwrap_or(vw);
                let h = parse_svg_num_attr(tag, "height").unwrap_or(vh);
                let rx = parse_svg_num_attr(tag, "rx").unwrap_or(0.0);
                let ry = parse_svg_num_attr(tag, "ry").unwrap_or(rx);
                scene = scene.rounded_rect(x, y, w, h, rx, ry);
                true
            }
            "circle" => {
                let cx = parse_svg_num_attr(tag, "cx").unwrap_or(0.0);
                let cy = parse_svg_num_attr(tag, "cy").unwrap_or(0.0);
                let r = parse_svg_num_attr(tag, "r").unwrap_or(0.0);
                scene = scene.circle(cx, cy, r);
                r > 0.0
            }
            "ellipse" => {
                let cx = parse_svg_num_attr(tag, "cx").unwrap_or(0.0);
                let cy = parse_svg_num_attr(tag, "cy").unwrap_or(0.0);
                let rx = parse_svg_num_attr(tag, "rx").unwrap_or(0.0);
                let ry = parse_svg_num_attr(tag, "ry").unwrap_or(0.0);
                scene = scene.ellipse(cx, cy, rx, ry);
                rx > 0.0 && ry > 0.0
            }
            "line" => {
                let x1 = parse_svg_num_attr(tag, "x1").unwrap_or(0.0);
                let y1 = parse_svg_num_attr(tag, "y1").unwrap_or(0.0);
                let x2 = parse_svg_num_attr(tag, "x2").unwrap_or(0.0);
                let y2 = parse_svg_num_attr(tag, "y2").unwrap_or(0.0);
                scene = scene.line(x1, y1, x2, y2);
                true
            }
            "polygon" => {
                let pts = parse_xml_attr(tag, "points")
                    .map(parse_svg_points)
                    .unwrap_or_default();
                let ok = pts.len() >= 3;
                scene = scene.polygon(pts);
                ok
            }
            "polyline" => {
                let pts = parse_xml_attr(tag, "points")
                    .map(parse_svg_points)
                    .unwrap_or_default();
                let ok = pts.len() >= 2;
                scene = scene.polyline(pts);
                ok
            }
            "path" => {
                if let Some(d) = parse_xml_attr(tag, "d") {
                    scene = scene.path(d);
                    true
                } else {
                    false
                }
            }
            _ => false,
        };
        if !added {
            continue;
        }
        if parse_xml_attr(tag, "fill-rule")
            .is_some_and(|r| r.trim().eq_ignore_ascii_case("evenodd"))
        {
            scene = scene.fill_rule(SvgFillRule::EvenOdd);
        }
        let op = parse_svg_num_attr(tag, "opacity").unwrap_or(1.0).clamp(0.0, 1.0);
        let fill_op = parse_svg_num_attr(tag, "fill-opacity")
            .unwrap_or(1.0)
            .clamp(0.0, 1.0);
        let stroke_op = parse_svg_num_attr(tag, "stroke-opacity")
            .unwrap_or(1.0)
            .clamp(0.0, 1.0);
        let fill = parse_xml_attr(tag, "fill")
            .map(parse_svg_color_attr)
            .unwrap_or(root_fill)
            .map(|c| Color {
                a: c.a * fill_op * op,
                ..c
            });
        let stroke = parse_xml_attr(tag, "stroke")
            .map(parse_svg_color_attr)
            .unwrap_or(root_stroke)
            .map(|c| Color {
                a: c.a * stroke_op * op,
                ..c
            });
        let sw = parse_svg_num_attr(tag, "stroke-width").unwrap_or(root_sw);

        if let Some(layer_rgba) = rasterize_svg_scene_pure_rgba(&scene, out_w, out_h, fill, stroke, sw) {
            for (dst, px) in accum.iter_mut().zip(layer_rgba.chunks_exact(4)) {
                let sa = f32::from(px[3]) / 255.0;
                if sa <= 1e-6 {
                    continue;
                }
                let src = [
                    f32::from(px[0]) / 255.0,
                    f32::from(px[1]) / 255.0,
                    f32::from(px[2]) / 255.0,
                    sa,
                ];
                blend_premul_over(dst, src, 1.0);
            }
        }
    }

    let mut out = vec![0u8; pixel_count * 4];
    for (i, &[pr, pg, pb, pa]) in accum.iter().enumerate() {
        let a = pa.clamp(0.0, 1.0);
        if a <= 1e-5 {
            continue;
        }
        let inv_a = 1.0 / a;
        let base = i * 4;
        out[base] = (pr * inv_a * 255.0).round().clamp(0.0, 255.0) as u8;
        out[base + 1] = (pg * inv_a * 255.0).round().clamp(0.0, 255.0) as u8;
        out[base + 2] = (pb * inv_a * 255.0).round().clamp(0.0, 255.0) as u8;
        out[base + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    Some((out_w, out_h, out))
}
