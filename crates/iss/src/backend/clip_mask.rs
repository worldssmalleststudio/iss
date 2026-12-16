//! Dual-backend anti-aliased `ClipShape` rasterization (`R8Unorm` + `tiny_skia::Mask` + analytical
//! SDF dispatch) and ancestor geometric clip hit-test stack.

#[cfg(feature = "wgpu")]
use std::sync::Arc;

use iced::{Padding, Point, Rectangle};
use iss_core::values::{
    flatten_path_to_subpaths, rounded_rect_sdf_local, ClipBoxRef, ClipFillRule, ClipShape,
    ResolvedClipGeometry,
};

#[cfg(feature = "wgpu")]
use crate::effects::{f32_q, fnv1a_u64};

// ============================================================================
// 1. Ancestor Geometric Clip Hit-Test Stack (RAII)
// ============================================================================

pub(crate) struct ActiveClipEntry {
    ref_origin: [f32; 2],
    geom: ResolvedClipGeometry,
}

pub(crate) struct ActiveClipGuard {
    prev_len: usize,
}

impl ActiveClipGuard {
    pub(crate) fn push(ref_box: Rectangle, geom: ResolvedClipGeometry) -> Self {
        let prev_len = crate::frame_context::FrameContext::with(|ctx| {
            let mut s = ctx.active_clip_stack.borrow_mut();
            let len = s.len();
            s.push(ActiveClipEntry {
                ref_origin: [ref_box.x, ref_box.y],
                geom,
            });
            len
        });
        Self { prev_len }
    }
}

impl Drop for ActiveClipGuard {
    fn drop(&mut self) {
        let _ = crate::frame_context::FrameContext::try_with(|ctx| {
            ctx.active_clip_stack.borrow_mut().truncate(self.prev_len);
        });
    }
}

/// Returns `true` iff `pt` lies inside every active ancestor `clip-path` geometry on the stack.
#[inline]
pub(crate) fn point_inside_ancestor_clips(pt: Point) -> bool {
    crate::frame_context::FrameContext::with(|ctx| {
        let s = ctx.active_clip_stack.borrow();
        for entry in s.iter() {
            if !entry
                .geom
                .contains_point([pt.x - entry.ref_origin[0], pt.y - entry.ref_origin[1]])
            {
                return false;
            }
        }
        true
    })
}

/// Computes the CSS geometry reference box for a [`ClipShape`].
#[inline]
pub(crate) fn clip_reference_box(
    shape: &ClipShape,
    bounds: Rectangle,
    border_widths: [f32; 4],
    user_pad: Padding,
    margin: [f32; 4],
) -> Rectangle {
    let ref_box = match shape {
        ClipShape::None => ClipBoxRef::BorderBox,
        ClipShape::Inset { ref_box, .. }
        | ClipShape::Circle { ref_box, .. }
        | ClipShape::Ellipse { ref_box, .. }
        | ClipShape::Polygon { ref_box, .. }
        | ClipShape::Path { ref_box, .. } => *ref_box,
    };
    match ref_box {
        ClipBoxRef::BorderBox => bounds,
        ClipBoxRef::PaddingBox => {
            let [t, r, b, l] = border_widths;
            Rectangle {
                x: bounds.x + l,
                y: bounds.y + t,
                width: (bounds.width - l - r).max(0.0),
                height: (bounds.height - t - b).max(0.0),
            }
        }
        ClipBoxRef::ContentBox => {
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
        ClipBoxRef::MarginBox => {
            let [mt, mr, mb, ml] = margin;
            Rectangle {
                x: bounds.x - ml,
                y: bounds.y - mt,
                width: (bounds.width + ml + mr).max(0.0),
                height: (bounds.height + mt + mb).max(0.0),
            }
        }
    }
}

/// Returns `(sdf_kind, [p0, p1, p2, p3])` in logical coordinates relative to `(origin_x, origin_y)`
/// when `geom` can be evaluated analytically by `COLOR_FILTER_WGSL` with zero R8 mask allocation.
#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn analytical_wgpu_clip_sdf(
    geom: &ResolvedClipGeometry,
    ref_box: Rectangle,
    origin_x: f32,
    origin_y: f32,
) -> Option<(u8, [f32; 4])> {
    match *geom {
        ResolvedClipGeometry::Circle { cx, cy, r } => Some((
            1,
            [ref_box.x - origin_x + cx, ref_box.y - origin_y + cy, r, 0.0],
        )),
        ResolvedClipGeometry::Ellipse { cx, cy, rx, ry } => Some((
            2,
            [ref_box.x - origin_x + cx, ref_box.y - origin_y + cy, rx, ry],
        )),
        ResolvedClipGeometry::None
        | ResolvedClipGeometry::Inset { .. }
        | ResolvedClipGeometry::Polygon { .. }
        | ResolvedClipGeometry::Path { .. } => None,
    }
}

// ============================================================================
// 2. Pure-Safe-Rust 4x4 SSAA Scanline & Analytical Clip Mask Rasterizer
// ============================================================================

/// Rasterizes any [`ResolvedClipGeometry`] into `out` (`out_w * out_h` coverage values in `[0, 1]`)
/// using analytical SDFs for `Inset`/`Circle`/`Ellipse` and 4x4 SSAA scanline rasterization for
/// `Polygon`/`Path` (zero external dependencies; works identically on `wgpu`-only & `wasm32`).
#[cfg_attr(not(feature = "tiny-skia"), allow(dead_code))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn rasterize_clip_mask_f32(
    geom: &ResolvedClipGeometry,
    ref_box: Rectangle,
    origin_x: f32,
    origin_y: f32,
    out_w: usize,
    out_h: usize,
    scale: f32,
    out: &mut Vec<f32>,
) {
    let n = out_w.saturating_mul(out_h);
    out.clear();
    if geom.is_none() || n == 0 {
        out.resize(n, 1.0);
        return;
    }

    #[cfg(feature = "tiny-skia")]
    if rasterize_clip_mask_tiny_skia_f32(geom, ref_box, origin_x, origin_y, out_w, out_h, scale, out)
    {
        return;
    }

    rasterize_clip_mask_pure_f32(geom, ref_box, origin_x, origin_y, out_w, out_h, scale, out);
}

/// Pure-safe-Rust fallback/wgpu rasterizer (zero `tiny-skia` dependency).
#[allow(clippy::too_many_arguments)]
pub(crate) fn rasterize_clip_mask_pure_f32(
    geom: &ResolvedClipGeometry,
    ref_box: Rectangle,
    origin_x: f32,
    origin_y: f32,
    out_w: usize,
    out_h: usize,
    scale: f32,
    out: &mut Vec<f32>,
) {
    let n = out_w.saturating_mul(out_h);
    out.clear();
    out.resize(n, 0.0);
    let inv_scale = 1.0 / scale.max(1e-4);

    match geom {
        ResolvedClipGeometry::None => {
            out.fill(1.0);
        }
        ResolvedClipGeometry::Inset {
            rect: [rx, ry, rw, rh],
            radius,
        } => {
            if *rw <= 0.0 || *rh <= 0.0 {
                return;
            }
            for py in 0..out_h {
                let page_y = origin_y + (py as f32 + 0.5) * inv_scale;
                let ly = page_y - (ref_box.y + *ry);
                let row = py * out_w;
                for px in 0..out_w {
                    let page_x = origin_x + (px as f32 + 0.5) * inv_scale;
                    let lx = page_x - (ref_box.x + *rx);
                    let dist = rounded_rect_sdf_local(lx, ly, *rw, *rh, *radius);
                    out[row + px] = (0.5 - dist * scale).clamp(0.0, 1.0);
                }
            }
        }
        ResolvedClipGeometry::Circle { cx, cy, r } => {
            if *r <= 0.0 {
                return;
            }
            let ccx = ref_box.x + *cx;
            let ccy = ref_box.y + *cy;
            for py in 0..out_h {
                let dy = origin_y + (py as f32 + 0.5) * inv_scale - ccy;
                let row = py * out_w;
                for px in 0..out_w {
                    let dx = origin_x + (px as f32 + 0.5) * inv_scale - ccx;
                    let dist = dx.hypot(dy) - *r;
                    out[row + px] = (0.5 - dist * scale).clamp(0.0, 1.0);
                }
            }
        }
        ResolvedClipGeometry::Ellipse { cx, cy, rx, ry } => {
            if *rx <= 0.0 || *ry <= 0.0 {
                return;
            }
            let ccx = ref_box.x + *cx;
            let ccy = ref_box.y + *cy;
            let rx_c = rx.max(1e-4);
            let ry_c = ry.max(1e-4);
            for py in 0..out_h {
                let dy = origin_y + (py as f32 + 0.5) * inv_scale - ccy;
                let row = py * out_w;
                for px in 0..out_w {
                    let dx = origin_x + (px as f32 + 0.5) * inv_scale - ccx;
                    let qx = dx / rx_c;
                    let qy = dy / ry_c;
                    let k0 = qx.hypot(qy);
                    let dist = if k0 > 1e-6 {
                        let k1 = (qx / rx_c).hypot(qy / ry_c).max(1e-6);
                        k0 * (k0 - 1.0) / k1
                    } else {
                        -rx_c.min(ry_c)
                    };
                    out[row + px] = (0.5 - dist * scale).clamp(0.0, 1.0);
                }
            }
        }
        ResolvedClipGeometry::Polygon { fill_rule, points } => {
            let pts = points.as_slice();
            if pts.len() < 3 {
                return;
            }
            let mapped: Vec<[f32; 2]> = pts
                .iter()
                .map(|&[x, y]| {
                    [
                        (ref_box.x + x - origin_x) * scale,
                        (ref_box.y + y - origin_y) * scale,
                    ]
                })
                .collect();
            scanline_fill_subpaths(&[mapped], *fill_rule, out_w, out_h, out);
        }
        ResolvedClipGeometry::Path { fill_rule, verbs } => {
            let subpaths_local = flatten_path_to_subpaths(verbs.as_slice(), 0.2 / scale.max(1.0));
            if subpaths_local.is_empty() {
                return;
            }
            let mapped: Vec<Vec<[f32; 2]>> = subpaths_local
                .into_iter()
                .map(|sp| {
                    sp.into_iter()
                        .map(|[x, y]| {
                            [
                                (ref_box.x + x - origin_x) * scale,
                                (ref_box.y + y - origin_y) * scale,
                            ]
                        })
                        .collect()
                })
                .collect();
            scanline_fill_subpaths(&mapped, *fill_rule, out_w, out_h, out);
        }
    }
}

fn scanline_fill_subpaths(
    subpaths: &[Vec<[f32; 2]>],
    fill_rule: ClipFillRule,
    out_w: usize,
    out_h: usize,
    out: &mut [f32],
) {
    const SUB: [f32; 4] = [0.125, 0.375, 0.625, 0.875];
    let mut edges: Vec<(f32, f32, f32, f32, i32)> = Vec::new();
    let mut y_min_f = f32::INFINITY;
    let mut y_max_f = f32::NEG_INFINITY;

    for pts in subpaths {
        if pts.len() < 3 {
            continue;
        }
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            if !a[0].is_finite() || !a[1].is_finite() || !b[0].is_finite() || !b[1].is_finite() {
                continue;
            }
            let dy = b[1] - a[1];
            if dy.abs() <= 1e-6 {
                continue;
            }
            y_min_f = y_min_f.min(a[1].min(b[1]));
            y_max_f = y_max_f.max(a[1].max(b[1]));
            let dir = if dy > 0.0 { 1 } else { -1 };
            edges.push((a[0], a[1], b[0], b[1], dir));
        }
    }
    if edges.is_empty() || !y_min_f.is_finite() || !y_max_f.is_finite() {
        return;
    }

    let py0 = (y_min_f.floor().max(0.0) as usize).min(out_h);
    let py1 = (y_max_f.ceil().max(0.0) as usize).min(out_h);
    if py0 >= py1 {
        return;
    }

    let mut row_cov = vec![0u8; out_w];
    let mut xings: Vec<(f32, i32)> = Vec::with_capacity(32);

    for py in py0..py1 {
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
            xings.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let mut winding = 0i32;
            for i in 0..(xings.len() - 1) {
                winding += xings[i].1;
                let inside = match fill_rule {
                    ClipFillRule::NonZero => winding != 0,
                    ClipFillRule::EvenOdd => (winding & 1) != 0,
                };
                if !inside {
                    continue;
                }
                let xa = xings[i].0;
                let xb = xings[i + 1].0;
                if !xa.is_finite() || !xb.is_finite() || xb <= xa {
                    continue;
                }
                let px0 = (xa.floor().max(0.0) as usize).min(out_w);
                let px1 = (xb.ceil().max(0.0) as usize).min(out_w);
                if px0 >= px1 {
                    continue;
                }
                for (dx, slot) in row_cov[px0..px1].iter_mut().enumerate() {
                    let base_x = (px0 + dx) as f32;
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
        let row = py * out_w;
        for px in 0..out_w {
            if row_cov[px] > 0 {
                out[row + px] = f32::from(row_cov[px]) * (1.0 / 16.0);
            }
        }
    }
}

#[cfg(feature = "tiny-skia")]
#[allow(clippy::too_many_arguments)]
fn rasterize_clip_mask_tiny_skia_f32(
    geom: &ResolvedClipGeometry,
    ref_box: Rectangle,
    origin_x: f32,
    origin_y: f32,
    out_w: usize,
    out_h: usize,
    scale: f32,
    out: &mut Vec<f32>,
) -> bool {
    let Ok(w_u32) = u32::try_from(out_w) else {
        return false;
    };
    let Ok(h_u32) = u32::try_from(out_h) else {
        return false;
    };
    let Some(mut mask) = tiny_skia::Mask::new(w_u32, h_u32) else {
        return false;
    };
    let tx = |x: f32| (ref_box.x + x - origin_x) * scale;
    let ty = |y: f32| (ref_box.y + y - origin_y) * scale;

    let (path_opt, fill_rule) = match geom {
        ResolvedClipGeometry::None => {
            out.clear();
            out.resize(out_w * out_h, 1.0);
            return true;
        }
        ResolvedClipGeometry::Inset { .. } => {
            // Use analytical SDF for per-corner rounded inset.
            return false;
        }
        ResolvedClipGeometry::Circle { cx, cy, r } => {
            if *r <= 0.0 {
                out.clear();
                out.resize(out_w * out_h, 0.0);
                return true;
            }
            (
                tiny_skia::PathBuilder::from_circle(tx(*cx), ty(*cy), (*r) * scale),
                tiny_skia::FillRule::Winding,
            )
        }
        ResolvedClipGeometry::Ellipse { cx, cy, rx, ry } => {
            if *rx <= 0.0 || *ry <= 0.0 {
                out.clear();
                out.resize(out_w * out_h, 0.0);
                return true;
            }
            let rect = tiny_skia::Rect::from_xywh(
                tx(*cx - *rx),
                ty(*cy - *ry),
                (*rx * 2.0) * scale,
                (*ry * 2.0) * scale,
            );
            (
                rect.and_then(tiny_skia::PathBuilder::from_oval),
                tiny_skia::FillRule::Winding,
            )
        }
        ResolvedClipGeometry::Polygon { fill_rule, points } => {
            let pts = points.as_slice();
            if pts.len() < 3 {
                out.clear();
                out.resize(out_w * out_h, 0.0);
                return true;
            }
            let mut pb = tiny_skia::PathBuilder::new();
            pb.move_to(tx(pts[0][0]), ty(pts[0][1]));
            for &[x, y] in &pts[1..] {
                pb.line_to(tx(x), ty(y));
            }
            pb.close();
            let fr = match fill_rule {
                ClipFillRule::NonZero => tiny_skia::FillRule::Winding,
                ClipFillRule::EvenOdd => tiny_skia::FillRule::EvenOdd,
            };
            (pb.finish(), fr)
        }
        ResolvedClipGeometry::Path { fill_rule, verbs } => {
            let mut pb = tiny_skia::PathBuilder::new();
            for &v in verbs.as_slice() {
                match v {
                    iss_core::values::PathVerb::MoveTo(x, y) => pb.move_to(tx(x), ty(y)),
                    iss_core::values::PathVerb::LineTo(x, y) => pb.line_to(tx(x), ty(y)),
                    iss_core::values::PathVerb::QuadTo(cx, cy, x, y) => {
                        pb.quad_to(tx(cx), ty(cy), tx(x), ty(y))
                    }
                    iss_core::values::PathVerb::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                        pb.cubic_to(tx(c1x), ty(c1y), tx(c2x), ty(c2y), tx(x), ty(y))
                    }
                    iss_core::values::PathVerb::Close => pb.close(),
                }
            }
            let fr = match fill_rule {
                ClipFillRule::NonZero => tiny_skia::FillRule::Winding,
                ClipFillRule::EvenOdd => tiny_skia::FillRule::EvenOdd,
            };
            (pb.finish(), fr)
        }
    };

    if let Some(path) = path_opt {
        mask.fill_path(&path, fill_rule, true, tiny_skia::Transform::identity());
    }
    out.clear();
    out.extend(mask.data().iter().map(|&b| f32::from(b) * (1.0 / 255.0)));
    true
}

// ============================================================================
// 3. Cached `R8Unorm` Clip Mask for `wgpu`
// ============================================================================

#[cfg(feature = "wgpu")]
pub(crate) struct CachedClipMaskEntry {
    key: u64,
    w: u32,
    h: u32,
    r8: Arc<[u8]>,
}

#[cfg(feature = "wgpu")]
fn hash_clip_geom_key(
    geom: &ResolvedClipGeometry,
    ref_box: Rectangle,
    origin_x: f32,
    origin_y: f32,
    out_w: u32,
    out_h: u32,
    scale: f32,
) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_u64(&mut h, &f32_q(ref_box.x - origin_x).to_le_bytes());
    fnv1a_u64(&mut h, &f32_q(ref_box.y - origin_y).to_le_bytes());
    fnv1a_u64(&mut h, &out_w.to_le_bytes());
    fnv1a_u64(&mut h, &out_h.to_le_bytes());
    fnv1a_u64(&mut h, &f32_q(scale).to_le_bytes());
    match geom {
        ResolvedClipGeometry::None => fnv1a_u64(&mut h, &[0]),
        ResolvedClipGeometry::Inset { rect, radius } => {
            fnv1a_u64(&mut h, &[1]);
            for v in rect {
                fnv1a_u64(&mut h, &f32_q(*v).to_le_bytes());
            }
            for v in radius.to_array() {
                fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
            }
        }
        ResolvedClipGeometry::Circle { cx, cy, r } => {
            fnv1a_u64(&mut h, &[2]);
            for v in [*cx, *cy, *r] {
                fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
            }
        }
        ResolvedClipGeometry::Ellipse { cx, cy, rx, ry } => {
            fnv1a_u64(&mut h, &[3]);
            for v in [*cx, *cy, *rx, *ry] {
                fnv1a_u64(&mut h, &f32_q(v).to_le_bytes());
            }
        }
        ResolvedClipGeometry::Polygon { fill_rule, points } => {
            fnv1a_u64(&mut h, &[4, *fill_rule as u8]);
            for &[x, y] in points.as_slice() {
                fnv1a_u64(&mut h, &f32_q(x).to_le_bytes());
                fnv1a_u64(&mut h, &f32_q(y).to_le_bytes());
            }
        }
        ResolvedClipGeometry::Path { fill_rule, verbs } => {
            fnv1a_u64(&mut h, &[5, *fill_rule as u8]);
            for &v in verbs.as_slice() {
                match v {
                    iss_core::values::PathVerb::MoveTo(x, y) => {
                        fnv1a_u64(&mut h, &[1]);
                        fnv1a_u64(&mut h, &f32_q(x).to_le_bytes());
                        fnv1a_u64(&mut h, &f32_q(y).to_le_bytes());
                    }
                    iss_core::values::PathVerb::LineTo(x, y) => {
                        fnv1a_u64(&mut h, &[2]);
                        fnv1a_u64(&mut h, &f32_q(x).to_le_bytes());
                        fnv1a_u64(&mut h, &f32_q(y).to_le_bytes());
                    }
                    iss_core::values::PathVerb::QuadTo(a, b, c, d) => {
                        fnv1a_u64(&mut h, &[3]);
                        for f in [a, b, c, d] {
                            fnv1a_u64(&mut h, &f32_q(f).to_le_bytes());
                        }
                    }
                    iss_core::values::PathVerb::CubicTo(a, b, c, d, e, f) => {
                        fnv1a_u64(&mut h, &[4]);
                        for val in [a, b, c, d, e, f] {
                            fnv1a_u64(&mut h, &f32_q(val).to_le_bytes());
                        }
                    }
                    iss_core::values::PathVerb::Close => fnv1a_u64(&mut h, &[5]),
                }
            }
        }
    }
    h
}

/// Evaluates and caches an anti-aliased `R8Unorm` clip-path mask on `wgpu` using pure-Rust 4x4 SSAA
/// scanline / analytical SDF rasterization (works in `wgpu`-only builds with zero `tiny-skia` dep).
#[cfg(feature = "wgpu")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn cached_gpu_clip_mask_r8(
    geom: &ResolvedClipGeometry,
    ref_box: Rectangle,
    origin_x: f32,
    origin_y: f32,
    out_w: u32,
    out_h: u32,
    scale: f32,
) -> Arc<[u8]> {
    const MAX_ENTRIES: usize = 64;
    let key = hash_clip_geom_key(geom, ref_box, origin_x, origin_y, out_w, out_h, scale);
    crate::frame_context::FrameContext::with(|ctx| {
        let mut cache = ctx.backend.wgpu.clip_mask_cache.borrow_mut();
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
        let mut field = Vec::new();
        rasterize_clip_mask_pure_f32(
            geom,
            ref_box,
            origin_x,
            origin_y,
            out_w as usize,
            out_h as usize,
            scale,
            &mut field,
        );
        let r8: Arc<[u8]> = Arc::from(
            field
                .into_iter()
                .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
                .collect::<Vec<u8>>(),
        );
        if cache.len() >= MAX_ENTRIES {
            cache.remove(0);
        }
        cache.push(CachedClipMaskEntry {
            key,
            w: out_w,
            h: out_h,
            r8: r8.clone(),
        });
        r8
    })
}

/// Multiplies two optional `R8Unorm` masks (e.g. CSS `mask-*` intersected with `clip-path`).
#[cfg(feature = "wgpu")]
pub(crate) fn intersect_r8_masks(a: Option<Arc<[u8]>>, b: Option<Arc<[u8]>>) -> Option<Arc<[u8]>> {
    match (a, b) {
        (None, None) => None,
        (Some(m), None) | (None, Some(m)) => Some(m),
        (Some(ma), Some(mb)) => {
            let len = ma.len().min(mb.len());
            let mut out = Vec::with_capacity(len);
            for i in 0..len {
                let prod = (u32::from(ma[i]) * u32::from(mb[i]) + 127) / 255;
                out.push(prod as u8);
            }
            Some(Arc::from(out))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iss_core::values::parse_css_clip_path;

    #[test]
    fn pure_scanline_polygon_clip_mask_produces_crisp_diagonal_aa() {
        let shape = parse_css_clip_path("polygon(0 0, 68% 0, 46% 100%, 0 100%)").unwrap();
        let geom = shape.resolve(100.0, 100.0);
        let bounds = Rectangle {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        };
        let mut field = Vec::new();
        rasterize_clip_mask_pure_f32(&geom, bounds, 0.0, 0.0, 100, 100, 1.0, &mut field);
        // Inside (30, 50): 1.0
        assert!((field[50 * 100 + 30] - 1.0).abs() < 1e-4);
        // Outside (90, 10): 0.0
        assert!(field[10 * 100 + 90] < 1e-4);
        // Diagonal edge at y=50 is x = 68 - 0.5*22 = 57: x=55 inside, x=59 outside.
        assert!(field[50 * 100 + 55] > 0.9);
        assert!(field[50 * 100 + 59] < 0.1);
    }

    #[test]
    fn circle_clip_mask_matches_center_and_corners() {
        let shape = parse_css_clip_path("circle(50% at 50% 50%)").unwrap();
        let geom = shape.resolve(100.0, 100.0);
        let bounds = Rectangle {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        };
        let mut field = Vec::new();
        rasterize_clip_mask_f32(&geom, bounds, 0.0, 0.0, 100, 100, 1.0, &mut field);
        assert!((field[50 * 100 + 50] - 1.0).abs() < 1e-4);
        assert!(field[2 * 100 + 2] < 1e-4);
    }
}
