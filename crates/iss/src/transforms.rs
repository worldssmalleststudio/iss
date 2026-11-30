//! Modular Section 12 2D/3D Transforms & CSS Zoom engine for ISS (`#150..#160`):
//! - Exact CSS Transforms Level 2 4x4 matrix composition order around `transform-origin`:
//!   `T(origin) * translate * rotate * scale * transform(left-to-right) * T(-origin)`
//! - Ancestor `perspective` + `perspective-origin` propagation via thread-local RAII stack
//!   (`PerspectiveGuard`), plus `transform-3d` / `transform-flat` 3D context preservation.
//! - `backface-hidden` surface culling (`det <= 0` in screen space) on all backends (`tiny-skia` and `wgpu`).
//! - High-quality bilinear-filtered inverse projective mapping with 2x supersampling for rotated/3D
//!   subtrees and exact 1x pixel-snapped fast path for pure translations.
//! - Real CSS `zoom` rendering via `iced_graphics::Viewport` scale factor for razor-sharp zoomed
//!   vector borders, rounded corners, and text glyphs.
//! - 100% safe (zero-`unsafe`), reusing thread-local scratch buffers, with graceful `wgpu` fallback.

use std::cell::RefCell;

use iced::advanced::image as adv_image;
use iced::widget::image as widget_image;
use iced::Rectangle;

use iss_core::{BackfaceVisibility, BgCoord, ColdTransforms};
#[cfg(feature = "tiny-skia")]
use iss_core::TransformStyle;

/// Row-major 4x4 homogeneous transformation matrix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Mat4(pub [f32; 16]);

impl Mat4 {
    pub const IDENTITY: Self = Self([
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]);

    #[inline]
    pub fn translate(tx: f32, ty: f32, tz: f32) -> Self {
        Self([
            1.0, 0.0, 0.0, tx, //
            0.0, 1.0, 0.0, ty, //
            0.0, 0.0, 1.0, tz, //
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    #[inline]
    pub fn scale(sx: f32, sy: f32, sz: f32) -> Self {
        Self([
            sx, 0.0, 0.0, 0.0, //
            0.0, sy, 0.0, 0.0, //
            0.0, 0.0, sz, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    #[inline]
    pub fn rotate_x(deg: f32) -> Self {
        let r = deg.to_radians();
        let (s, c) = r.sin_cos();
        Self([
            1.0, 0.0, 0.0, 0.0, //
            0.0, c, -s, 0.0, //
            0.0, s, c, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    #[inline]
    pub fn rotate_y(deg: f32) -> Self {
        let r = deg.to_radians();
        let (s, c) = r.sin_cos();
        Self([
            c, 0.0, s, 0.0, //
            0.0, 1.0, 0.0, 0.0, //
            -s, 0.0, c, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    #[inline]
    pub fn rotate_z(deg: f32) -> Self {
        let r = deg.to_radians();
        let (s, c) = r.sin_cos();
        Self([
            c, -s, 0.0, 0.0, //
            s, c, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    #[inline]
    pub fn skew_x(deg: f32) -> Self {
        let t = deg.to_radians().tan();
        Self([
            1.0, t, 0.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    #[inline]
    pub fn skew_y(deg: f32) -> Self {
        let t = deg.to_radians().tan();
        Self([
            1.0, 0.0, 0.0, 0.0, //
            t, 1.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    #[inline]
    pub fn perspective(d: f32) -> Self {
        if d <= 1e-3 {
            return Self::IDENTITY;
        }
        Self([
            1.0,
            0.0,
            0.0,
            0.0, //
            0.0,
            1.0,
            0.0,
            0.0, //
            0.0,
            0.0,
            1.0,
            0.0, //
            0.0,
            0.0,
            -1.0 / d,
            1.0,
        ])
    }

    #[inline]
    pub fn mul(self, rhs: Self) -> Self {
        let a = self.0;
        let b = rhs.0;
        let mut out = [0.0f32; 16];
        for r in 0..4 {
            let r4 = r * 4;
            for c in 0..4 {
                out[r4 + c] = a[r4] * b[c]
                    + a[r4 + 1] * b[4 + c]
                    + a[r4 + 2] * b[8 + c]
                    + a[r4 + 3] * b[12 + c];
            }
        }
        Self(out)
    }

    /// Extracts the 2D planar homography `H` mapping `z = 0` plane points `(x, y, 1)` to `(x', y', w')`.
    #[inline]
    pub fn planar_homography(self) -> Mat3 {
        let m = self.0;
        Mat3([
            m[0], m[1], m[3], //
            m[4], m[5], m[7], //
            m[12], m[13], m[15],
        ])
    }
}

/// Row-major 3x3 2D projective homography matrix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Mat3(pub [f32; 9]);

impl Mat3 {
    #[inline]
    pub fn project(self, x: f32, y: f32) -> Option<(f32, f32, f32)> {
        let m = self.0;
        let w = m[6] * x + m[7] * y + m[8];
        if w.abs() < 1e-6 {
            return None;
        }
        let inv_w = 1.0 / w;
        Some(((m[0] * x + m[1] * y + m[2]) * inv_w, (m[3] * x + m[4] * y + m[5]) * inv_w, w))
    }

    #[cfg(feature = "tiny-skia")]
    #[inline]
    pub fn inverse(self) -> Option<Self> {
        let m = self.0;
        let c00 = m[4] * m[8] - m[5] * m[7];
        let c01 = m[5] * m[6] - m[3] * m[8];
        let c02 = m[3] * m[7] - m[4] * m[6];
        let det = m[0] * c00 + m[1] * c01 + m[2] * c02;
        if det.abs() < 1e-10 {
            return None;
        }
        let inv = 1.0 / det;
        Some(Self([
            c00 * inv,
            (m[2] * m[7] - m[1] * m[8]) * inv,
            (m[1] * m[5] - m[2] * m[4]) * inv,
            c01 * inv,
            (m[0] * m[8] - m[2] * m[6]) * inv,
            (m[2] * m[3] - m[0] * m[5]) * inv,
            c02 * inv,
            (m[1] * m[6] - m[0] * m[7]) * inv,
            (m[0] * m[4] - m[1] * m[3]) * inv,
        ]))
    }

    /// Returns `true` if the transformed quad at center `(cx, cy)` faces away from the viewer
    /// (negative signed screen-space area / backface).
    #[inline]
    pub fn is_backface_at(self, cx: f32, cy: f32) -> bool {
        let Some((x0, y0, w0)) = self.project(cx, cy) else {
            return true;
        };
        let Some((xx, xy, _)) = self.project(cx + 1.0, cy) else {
            return true;
        };
        let Some((yx, yy, _)) = self.project(cx, cy + 1.0) else {
            return true;
        };
        if w0 <= 1e-4 {
            return true;
        }
        let cross = (xx - x0) * (yy - y0) - (xy - y0) * (yx - x0);
        cross <= 1e-6
    }

    /// Returns `Some((dx, dy))` when this homography is a pure 2D translation (no rotation/scale/skew/perspective).
    #[cfg(feature = "tiny-skia")]
    #[inline]
    pub fn pure_translation(self) -> Option<(f32, f32)> {
        let m = self.0;
        let eps = 1e-4;
        if (m[0] - 1.0).abs() < eps
            && m[1].abs() < eps
            && m[3].abs() < eps
            && (m[4] - 1.0).abs() < eps
            && m[6].abs() < eps
            && m[7].abs() < eps
            && (m[8] - 1.0).abs() < eps
        {
            Some((m[2], m[5]))
        } else {
            None
        }
    }
}

/// Active ancestor perspective context propagated from a parent with `perspective-*` + `perspective-origin-*`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PerspectiveCtx {
    pub(crate) ox: f32,
    pub(crate) oy: f32,
    pub(crate) d: f32,
}

thread_local! {
    static PERSPECTIVE_STACK: RefCell<Vec<Option<PerspectiveCtx>>> = const { RefCell::new(Vec::new()) };
}

/// RAII guard pushing or clearing the active ancestor `perspective` context for child elements.
pub(crate) struct PerspectiveGuard;

impl PerspectiveGuard {
    pub(crate) fn push(ctx: Option<PerspectiveCtx>) -> Self {
        PERSPECTIVE_STACK.with(|s| s.borrow_mut().push(ctx));
        Self
    }
}

impl Drop for PerspectiveGuard {
    fn drop(&mut self) {
        PERSPECTIVE_STACK.with(|s| {
            let _ = s.borrow_mut().pop();
        });
    }
}

#[inline]
pub(crate) fn current_perspective() -> Option<PerspectiveCtx> {
    PERSPECTIVE_STACK.with(|s| s.borrow().last().copied().flatten())
}

#[inline]
pub(crate) fn resolve_bg_coord(coord: BgCoord, size: f32) -> f32 {
    match coord {
        BgCoord::Px(px) => px,
        BgCoord::Percent(pct) => size * (pct / 100.0),
    }
}

/// Resolves the child perspective context established by a container's own `perspective-*`
/// and `perspective-origin-*` properties.
pub(crate) fn perspective_ctx_for_container(
    tr: &ColdTransforms,
    bounds: Rectangle,
) -> Option<PerspectiveCtx> {
    let d = tr.perspective().filter(|&p| p > 0.0)?;
    let ox = bounds.x
        + resolve_bg_coord(
            tr.perspective_origin_x().unwrap_or(BgCoord::Percent(50.0)),
            bounds.width,
        );
    let oy = bounds.y
        + resolve_bg_coord(
            tr.perspective_origin_y().unwrap_or(BgCoord::Percent(50.0)),
            bounds.height,
        );
    Some(PerspectiveCtx { ox, oy, d })
}

fn parse_css_angle(s: &str) -> Option<f32> {
    let t = s.trim();
    if let Some(v) = t.strip_suffix("deg") {
        v.trim().parse::<f32>().ok()
    } else if let Some(v) = t.strip_suffix("turn") {
        v.trim().parse::<f32>().ok().map(|x| x * 360.0)
    } else if let Some(v) = t.strip_suffix("rad") {
        v.trim().parse::<f32>().ok().map(f32::to_degrees)
    } else if let Some(v) = t.strip_suffix("grad") {
        v.trim().parse::<f32>().ok().map(|x| x * 0.9)
    } else if t == "0" {
        Some(0.0)
    } else {
        None
    }
}

fn parse_css_len(s: &str, ref_size: f32) -> Option<f32> {
    let t = s.trim();
    if t == "0" {
        return Some(0.0);
    }
    if let Some(v) = t.strip_suffix("px") {
        return v.trim().parse::<f32>().ok();
    }
    if let Some(v) = t.strip_suffix("rem") {
        return v.trim().parse::<f32>().ok().map(|x| x * 16.0);
    }
    if let Some(v) = t.strip_suffix('%') {
        return v.trim().parse::<f32>().ok().map(|p| ref_size * (p / 100.0));
    }
    t.parse::<f32>().ok()
}

/// Evaluates an arbitrary CSS `transform` function list left-to-right into a 4x4 matrix.
fn parse_arbitrary_transform_matrix(raw: &str, bounds: Rectangle) -> Mat4 {
    let mut mat = Mat4::IDENTITY;
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let name_start = i;
        while i < bytes.len() && bytes[i] != b'(' {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let name = raw[name_start..i].trim();
        i += 1; // skip '('
        let arg_start = i;
        let mut depth = 1i32;
        while i < bytes.len() && depth > 0 {
            if bytes[i] == b'(' {
                depth += 1;
            } else if bytes[i] == b')' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            i += 1;
        }
        let args_str = &raw[arg_start..i];
        if i < bytes.len() && bytes[i] == b')' {
            i += 1;
        }
        let args: Vec<&str> = args_str.split(',').map(str::trim).collect();
        let step = match name {
            "translate" => {
                let tx = args.first().and_then(|a| parse_css_len(a, bounds.width)).unwrap_or(0.0);
                let ty = args.get(1).and_then(|a| parse_css_len(a, bounds.height)).unwrap_or(0.0);
                Mat4::translate(tx, ty, 0.0)
            }
            "translateX" => {
                let tx = args.first().and_then(|a| parse_css_len(a, bounds.width)).unwrap_or(0.0);
                Mat4::translate(tx, 0.0, 0.0)
            }
            "translateY" => {
                let ty = args.first().and_then(|a| parse_css_len(a, bounds.height)).unwrap_or(0.0);
                Mat4::translate(0.0, ty, 0.0)
            }
            "translateZ" => {
                let tz = args.first().and_then(|a| parse_css_len(a, 0.0)).unwrap_or(0.0);
                Mat4::translate(0.0, 0.0, tz)
            }
            "translate3d" => {
                let tx = args.first().and_then(|a| parse_css_len(a, bounds.width)).unwrap_or(0.0);
                let ty = args.get(1).and_then(|a| parse_css_len(a, bounds.height)).unwrap_or(0.0);
                let tz = args.get(2).and_then(|a| parse_css_len(a, 0.0)).unwrap_or(0.0);
                Mat4::translate(tx, ty, tz)
            }
            "rotate" | "rotateZ" => {
                let deg = args.first().and_then(|a| parse_css_angle(a)).unwrap_or(0.0);
                Mat4::rotate_z(deg)
            }
            "rotateX" => {
                let deg = args.first().and_then(|a| parse_css_angle(a)).unwrap_or(0.0);
                Mat4::rotate_x(deg)
            }
            "rotateY" => {
                let deg = args.first().and_then(|a| parse_css_angle(a)).unwrap_or(0.0);
                Mat4::rotate_y(deg)
            }
            "scale" => {
                let sx = args.first().and_then(|a| a.parse::<f32>().ok()).unwrap_or(1.0);
                let sy = args.get(1).and_then(|a| a.parse::<f32>().ok()).unwrap_or(sx);
                Mat4::scale(sx, sy, 1.0)
            }
            "scaleX" => {
                let sx = args.first().and_then(|a| a.parse::<f32>().ok()).unwrap_or(1.0);
                Mat4::scale(sx, 1.0, 1.0)
            }
            "scaleY" => {
                let sy = args.first().and_then(|a| a.parse::<f32>().ok()).unwrap_or(1.0);
                Mat4::scale(1.0, sy, 1.0)
            }
            "scaleZ" => {
                let sz = args.first().and_then(|a| a.parse::<f32>().ok()).unwrap_or(1.0);
                Mat4::scale(1.0, 1.0, sz)
            }
            "scale3d" => {
                let sx = args.first().and_then(|a| a.parse::<f32>().ok()).unwrap_or(1.0);
                let sy = args.get(1).and_then(|a| a.parse::<f32>().ok()).unwrap_or(1.0);
                let sz = args.get(2).and_then(|a| a.parse::<f32>().ok()).unwrap_or(1.0);
                Mat4::scale(sx, sy, sz)
            }
            "skew" => {
                let ax = args.first().and_then(|a| parse_css_angle(a)).unwrap_or(0.0);
                let ay = args.get(1).and_then(|a| parse_css_angle(a)).unwrap_or(0.0);
                Mat4::skew_x(ax).mul(Mat4::skew_y(ay))
            }
            "skewX" => {
                let ax = args.first().and_then(|a| parse_css_angle(a)).unwrap_or(0.0);
                Mat4::skew_x(ax)
            }
            "skewY" => {
                let ay = args.first().and_then(|a| parse_css_angle(a)).unwrap_or(0.0);
                Mat4::skew_y(ay)
            }
            "perspective" => {
                let d = args.first().and_then(|a| parse_css_len(a, 0.0)).unwrap_or(0.0);
                Mat4::perspective(d)
            }
            "matrix" if args.len() == 6 => {
                let v: Vec<f32> = args.iter().filter_map(|a| a.parse::<f32>().ok()).collect();
                if v.len() == 6 {
                    Mat4([
                        v[0], v[2], 0.0, v[4], //
                        v[1], v[3], 0.0, v[5], //
                        0.0, 0.0, 1.0, 0.0, //
                        0.0, 0.0, 0.0, 1.0,
                    ])
                } else {
                    Mat4::IDENTITY
                }
            }
            "matrix3d" if args.len() == 16 => {
                let v: Vec<f32> = args.iter().filter_map(|a| a.parse::<f32>().ok()).collect();
                if v.len() == 16 {
                    // CSS matrix3d is column-major -> transpose to row-major
                    Mat4([
                        v[0], v[4], v[8], v[12], //
                        v[1], v[5], v[9], v[13], //
                        v[2], v[6], v[10], v[14], //
                        v[3], v[7], v[11], v[15],
                    ])
                } else {
                    Mat4::IDENTITY
                }
            }
            _ => Mat4::IDENTITY,
        };
        mat = mat.mul(step);
    }
    mat
}

/// Composes the exact CSS Transforms Level 2 screen-space 4x4 matrix for an element:
/// `M_parent_perspective * T(origin) * translate * rotate * scale * transform * T(-origin)`.
pub(crate) fn compose_screen_matrix(
    tr: &ColdTransforms,
    arbitrary_raw: Option<&str>,
    bounds: Rectangle,
    parent_persp: Option<PerspectiveCtx>,
) -> Mat4 {
    let ox = bounds.x
        + resolve_bg_coord(tr.origin_x().unwrap_or(BgCoord::Percent(50.0)), bounds.width);
    let oy = bounds.y
        + resolve_bg_coord(tr.origin_y().unwrap_or(BgCoord::Percent(50.0)), bounds.height);
    let oz = tr.origin_z().unwrap_or(0.0);

    let mut m = Mat4::translate(ox, oy, oz);

    // 1. Independent `translate`
    let tx = tr
        .translate_x()
        .map_or(0.0, |c| resolve_bg_coord(c, bounds.width));
    let ty = tr
        .translate_y()
        .map_or(0.0, |c| resolve_bg_coord(c, bounds.height));
    let tz = tr.translate_z().unwrap_or(0.0);
    if tx != 0.0 || ty != 0.0 || tz != 0.0 {
        m = m.mul(Mat4::translate(tx, ty, tz));
    }

    // 2. Independent `rotate`
    if let Some(deg) = tr.rotate() {
        if deg != 0.0 {
            m = m.mul(Mat4::rotate_z(deg));
        }
    }

    // 3. Independent `scale`
    let sx = tr.scale_x().unwrap_or(1.0);
    let sy = tr.scale_y().unwrap_or(1.0);
    let sz = tr.scale_z().unwrap_or(1.0);
    if (sx - 1.0).abs() > 1e-5 || (sy - 1.0).abs() > 1e-5 || (sz - 1.0).abs() > 1e-5 {
        m = m.mul(Mat4::scale(sx, sy, sz));
    }

    // 4. `transform` property (left-to-right: rotateX -> rotateY -> rotateZ -> skewX -> skewY, or arbitrary)
    if !tr.transform_none() {
        if let Some(raw) = arbitrary_raw {
            m = m.mul(parse_arbitrary_transform_matrix(raw, bounds));
        } else {
            if let Some(rx) = tr.rotate_x() {
                if rx != 0.0 {
                    m = m.mul(Mat4::rotate_x(rx));
                }
            }
            if let Some(ry) = tr.rotate_y() {
                if ry != 0.0 {
                    m = m.mul(Mat4::rotate_y(ry));
                }
            }
            if let Some(rz) = tr.rotate_z() {
                if rz != 0.0 {
                    m = m.mul(Mat4::rotate_z(rz));
                }
            }
            if let Some(kx) = tr.skew_x() {
                if kx != 0.0 {
                    m = m.mul(Mat4::skew_x(kx));
                }
            }
            if let Some(ky) = tr.skew_y() {
                if ky != 0.0 {
                    m = m.mul(Mat4::skew_y(ky));
                }
            }
        }
    }

    // 5. Reverse origin shift
    m = m.mul(Mat4::translate(-ox, -oy, -oz));

    // 6. Apply parent `perspective` around parent's `perspective-origin`
    if let Some(p) = parent_persp {
        let p_mat = Mat4::translate(p.ox, p.oy, 0.0)
            .mul(Mat4::perspective(p.d))
            .mul(Mat4::translate(-p.ox, -p.oy, 0.0));
        p_mat.mul(m)
    } else {
        m
    }
}

#[cfg(feature = "tiny-skia")]
#[derive(Default)]
struct TransformsScratch {
    pm_bytes: Vec<u8>,
    clip_mask_cache: Vec<tiny_skia::Mask>,
}

#[cfg(feature = "tiny-skia")]
impl TransformsScratch {
    fn borrow_pixmap_bytes(&mut self, w: u32, h: u32) -> Option<&mut [u8]> {
        let len = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        if self.pm_bytes.len() < len {
            self.pm_bytes.resize(len, 0);
        }
        let slice = &mut self.pm_bytes[..len];
        slice.fill(0);
        Some(slice)
    }

    fn take_clip_mask(&mut self, w: u32, h: u32) -> Option<tiny_skia::Mask> {
        if let Some(pos) = self
            .clip_mask_cache
            .iter()
            .position(|m| m.width() == w && m.height() == h)
        {
            let mut m = self.clip_mask_cache.remove(pos);
            m.clear();
            return Some(m);
        }
        tiny_skia::Mask::new(w, h)
    }

    fn recycle_clip_mask(&mut self, mask: tiny_skia::Mask) {
        if self.clip_mask_cache.len() >= 4 {
            self.clip_mask_cache.remove(0);
        }
        self.clip_mask_cache.push(mask);
    }
}

#[cfg(feature = "tiny-skia")]
thread_local! {
    static TRANSFORMS_SCRATCH: RefCell<TransformsScratch> = RefCell::new(TransformsScratch::default());
}

/// Samples premultiplied BGRA8 source pixmap `(w, h)` at continuous pixel coordinate `(fx, fy)`
/// with bilinear interpolation and zero-alpha outside boundary (for crisp anti-aliased rotated edges).
#[cfg(feature = "tiny-skia")]
#[inline]
fn sample_bilinear_bgra_premul(src: &[u8], w: isize, h: isize, fx: f32, fy: f32) -> [f32; 4] {
    let gx = fx - 0.5;
    let gy = fy - 0.5;
    let x0 = gx.floor() as isize;
    let y0 = gy.floor() as isize;
    let tx = gx - (x0 as f32);
    let ty = gy - (y0 as f32);
    let x1 = x0 + 1;
    let y1 = y0 + 1;

    let fetch = |x: isize, y: isize| -> [f32; 4] {
        if x < 0 || y < 0 || x >= w || y >= h {
            return [0.0; 4];
        }
        let base = ((y * w + x) as usize) * 4;
        [
            f32::from(src[base + 2]) * (1.0 / 255.0), // R
            f32::from(src[base + 1]) * (1.0 / 255.0), // G
            f32::from(src[base]) * (1.0 / 255.0),     // B
            f32::from(src[base + 3]) * (1.0 / 255.0), // A
        ]
    };

    let c00 = fetch(x0, y0);
    let c10 = fetch(x1, y0);
    let c01 = fetch(x0, y1);
    let c11 = fetch(x1, y1);

    let w00 = (1.0 - tx) * (1.0 - ty);
    let w10 = tx * (1.0 - ty);
    let w01 = (1.0 - tx) * ty;
    let w11 = tx * ty;

    [
        c00[0] * w00 + c10[0] * w10 + c01[0] * w01 + c11[0] * w11,
        c00[1] * w00 + c10[1] * w10 + c01[1] * w01 + c11[1] * w11,
        c00[2] * w00 + c10[2] * w10 + c01[2] * w01 + c11[2] * w11,
        c00[3] * w00 + c10[3] * w10 + c01[3] * w01 + c11[3] * w11,
    ]
}

/// Captures an element subtree and renders it through its composed 2D/3D projective transform
/// matrix (with `backface-hidden` culling, bilinear inverse projective warp, and 2x supersampling
/// for rotated/scaled/3D elements).
///
/// Returns `true` when handled (either culled or rendered); returns `false` on non-`tiny-skia`
/// (`wgpu`) backends when the caller should fall back to normal drawing.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_subtree_with_transform<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    tr: &ColdTransforms,
    arbitrary_raw: Option<&str>,
    viewport: &Rectangle,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    let parent_persp = current_perspective();
    let m = compose_screen_matrix(tr, arbitrary_raw, bounds, parent_persp);
    let h = m.planar_homography();

    // `backface-hidden` culling works on ALL backends (tiny-skia AND wgpu)!
    if tr.backface_visibility() == Some(BackfaceVisibility::Hidden)
        && h.is_backface_at(bounds.x + bounds.width * 0.5, bounds.y + bounds.height * 0.5)
    {
        return true;
    }

    #[cfg(feature = "tiny-skia")]
    {
        // Pure 2D translation fast path: render directly via `with_translation` with zero bitmap overhead!
        if let Some((dx, dy)) = h.pure_translation() {
            if dx.abs() < 1e-4 && dy.abs() < 1e-4 {
                return false;
            }
            let shift = iced::Vector::new(dx, dy);
            let shifted_vp = Rectangle {
                x: viewport.x - dx,
                y: viewport.y - dy,
                width: viewport.width,
                height: viewport.height,
            };
            renderer.with_translation(shift, |r| {
                draw_fn(r, &shifted_vp);
            });
            return true;
        }

        if crate::effects::downcast_skia_mut(renderer).is_none() {
            return false;
        }

        let Some(h_inv) = h.inverse() else {
            return true;
        };

        // Source capture rect (include modest margin for shadows/outlines/overflowing strokes).
        let pad = 4.0f32;
        let src_x0 = (bounds.x - pad).floor();
        let src_y0 = (bounds.y - pad).floor();
        let src_x1 = (bounds.x + bounds.width + pad).ceil();
        let src_y1 = (bounds.y + bounds.height + pad).ceil();
        let src_w = (src_x1 - src_x0).clamp(0.0, 1024.0) as u32;
        let src_h = (src_y1 - src_y0).clamp(0.0, 1024.0) as u32;
        if src_w == 0 || src_h == 0 {
            return true;
        }

        // Compute destination bounding box from projected corners of `src_rect`.
        let corners = [
            (src_x0, src_y0),
            (src_x1, src_y0),
            (src_x1, src_y1),
            (src_x0, src_y1),
        ];
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for (cx, cy) in corners {
            if let Some((px, py, pw)) = h.project(cx, cy) {
                if pw > 1e-3 {
                    min_x = min_x.min(px);
                    min_y = min_y.min(py);
                    max_x = max_x.max(px);
                    max_y = max_y.max(py);
                }
            }
        }
        if !min_x.is_finite() || !max_x.is_finite() {
            return true;
        }

        let vp_x0 = viewport.x.floor();
        let vp_y0 = viewport.y.floor();
        let vp_x1 = (viewport.x + viewport.width).ceil();
        let vp_y1 = (viewport.y + viewport.height).ceil();

        let dst_x0 = (min_x.floor() - 1.0).max(vp_x0);
        let dst_y0 = (min_y.floor() - 1.0).max(vp_y0);
        let dst_x1 = (max_x.ceil() + 1.0).min(vp_x1);
        let dst_y1 = (max_y.ceil() + 1.0).min(vp_y1);
        let dst_w = (dst_x1 - dst_x0).clamp(0.0, 2048.0) as u32;
        let dst_h = (dst_y1 - dst_y0).clamp(0.0, 2048.0) as u32;
        if dst_w == 0 || dst_h == 0 {
            return true;
        }

        // 2x supersampling for crisp anti-aliased edges and sharp rotated/3D text.
        let ss: u32 = if src_w <= 512 && src_h <= 512 { 2 } else { 1 };
        let cap_w = src_w * ss;
        let cap_h = src_h * ss;

        let mut offscreen =
            iced_tiny_skia::Renderer::new(iced::Font::with_name("Inter"), iced::Pixels(16.0));
        let local_vp = Rectangle {
            x: 0.0,
            y: 0.0,
            width: src_w as f32,
            height: src_h as f32,
        };
        let child_vp = Rectangle {
            x: src_x0,
            y: src_y0,
            width: src_w as f32,
            height: src_h as f32,
        };

        // Propagate own perspective if this element ALSO sets `perspective-*` for its children;
        // otherwise flatten perspective unless `transform-3d`.
        let child_persp = perspective_ctx_for_container(tr, bounds).or_else(|| {
            if tr.transform_style() == Some(TransformStyle::Preserve3d) {
                parent_persp
            } else {
                None
            }
        });
        let _p_guard = PerspectiveGuard::push(child_persp);

        {
            let skia = crate::effects::downcast_skia_mut(renderer).expect("checked");
            std::mem::swap(skia, &mut offscreen);
        }
        renderer.with_translation(iced::Vector::new(-src_x0, -src_y0), |r| {
            draw_fn(r, &child_vp);
        });
        {
            let skia = crate::effects::downcast_skia_mut(renderer).expect("checked");
            std::mem::swap(skia, &mut offscreen);
        }

        let rgba = TRANSFORMS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
            let mut clip_mask = sc.take_clip_mask(cap_w, cap_h)?;
            let byte_len = (cap_w as usize).checked_mul(cap_h as usize)?.checked_mul(4)?;
            let pm_slice = sc.borrow_pixmap_bytes(cap_w, cap_h)?;
            let mut pixmap = tiny_skia::PixmapMut::from_bytes(pm_slice, cap_w, cap_h)?;
            let vp = iced_graphics::Viewport::with_physical_size(
                iced::Size::new(cap_w, cap_h),
                f64::from(ss),
            );
            offscreen.draw(
                &mut pixmap,
                &mut clip_mask,
                &vp,
                &[local_vp],
                iced::Color::TRANSPARENT,
                &[] as &[&str],
            );
            sc.recycle_clip_mask(clip_mask);

            let src = &sc.pm_bytes[..byte_len];
            let cw_i = cap_w as isize;
            let ch_i = cap_h as isize;
            let ss_f = ss as f32;
            let dw = dst_w as usize;
            let dh = dst_h as usize;
            let mut out = vec![0u8; dw * dh * 4];

            // 2x2 subpixel supersampling inside each destination pixel when `ss == 2` for smooth
            // anti-aliased edges matching Chromium's vector/quad rasterizer.
            let hm = h_inv.0;
            for py in 0..dh {
                let sy_base = dst_y0 + py as f32;
                let row_off = py * dw;
                for px in 0..dw {
                    let sx_base = dst_x0 + px as f32;
                    let mut acc = [0.0f32; 4];
                    if ss == 2 {
                        const OFFSETS: [(f32, f32); 4] = [
                            (0.25, 0.25),
                            (0.75, 0.25),
                            (0.25, 0.75),
                            (0.75, 0.75),
                        ];
                        for (ox, oy) in OFFSETS {
                            let sx = sx_base + ox;
                            let sy = sy_base + oy;
                            let w = hm[6] * sx + hm[7] * sy + hm[8];
                            if w.abs() < 1e-6 {
                                continue;
                            }
                            let inv_w = 1.0 / w;
                            let ux = (hm[0] * sx + hm[1] * sy + hm[2]) * inv_w;
                            let uy = (hm[3] * sx + hm[4] * sy + hm[5]) * inv_w;
                            let fx = (ux - src_x0) * ss_f;
                            let fy = (uy - src_y0) * ss_f;
                            if fx < -1.0 || fy < -1.0 || fx > (cw_i as f32) + 1.0 || fy > (ch_i as f32) + 1.0 {
                                continue;
                            }
                            let c = sample_bilinear_bgra_premul(src, cw_i, ch_i, fx, fy);
                            acc[0] += c[0] * 0.25;
                            acc[1] += c[1] * 0.25;
                            acc[2] += c[2] * 0.25;
                            acc[3] += c[3] * 0.25;
                        }
                    } else {
                        let sx = sx_base + 0.5;
                        let sy = sy_base + 0.5;
                        let w = hm[6] * sx + hm[7] * sy + hm[8];
                        if w.abs() >= 1e-6 {
                            let inv_w = 1.0 / w;
                            let ux = (hm[0] * sx + hm[1] * sy + hm[2]) * inv_w;
                            let uy = (hm[3] * sx + hm[4] * sy + hm[5]) * inv_w;
                            let fx = ux - src_x0;
                            let fy = uy - src_y0;
                            if fx >= -1.0 && fy >= -1.0 && fx <= (cw_i as f32) + 1.0 && fy <= (ch_i as f32) + 1.0 {
                                acc = sample_bilinear_bgra_premul(src, cw_i, ch_i, fx, fy);
                            }
                        }
                    }
                    let a = acc[3].clamp(0.0, 1.0);
                    let out_a = (a * 255.0).round() as u8;
                    if out_a == 0 {
                        continue;
                    }
                    let inv_a = 1.0 / a;
                    let base = (row_off + px) * 4;
                    out[base] = (acc[0] * inv_a * 255.0).round().clamp(0.0, 255.0) as u8;
                    out[base + 1] = (acc[1] * inv_a * 255.0).round().clamp(0.0, 255.0) as u8;
                    out[base + 2] = (acc[2] * inv_a * 255.0).round().clamp(0.0, 255.0) as u8;
                    out[base + 3] = out_a;
                }
            }
            Some(out)
        });

        if let Some(rgba) = rgba {
            let handle = widget_image::Handle::from_rgba(dst_w, dst_h, rgba);
            renderer.draw_image(
                adv_image::Image::new(handle)
                    .filter_method(adv_image::FilterMethod::Nearest)
                    .snap(true),
                Rectangle {
                    x: dst_x0,
                    y: dst_y0,
                    width: dst_w as f32,
                    height: dst_h as f32,
                },
            );
        }
        true
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        let _ = (renderer, viewport, draw_fn);
        false
    }
}

/// Renders an element subtree scaled by CSS `zoom` (`zoom_factor != 1.0`) using crisp vector
/// scale-factor rendering into an offscreen `tiny-skia` pixmap and blitting 1:1 into the zoomed
/// layout rectangle `(dst_x, dst_y, unzoomed_w * zoom, unzoomed_h * zoom)`.
pub(crate) fn draw_subtree_with_zoom<Renderer>(
    renderer: &mut Renderer,
    unzoomed_bounds: Rectangle,
    zoom: f32,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    if zoom <= 1e-4 {
        return true;
    }
    #[cfg(feature = "tiny-skia")]
    {
        if crate::effects::downcast_skia_mut(renderer).is_none() {
            return false;
        }
        let phys_w = (unzoomed_bounds.width * zoom).round().clamp(0.0, 2048.0) as u32;
        let phys_h = (unzoomed_bounds.height * zoom).round().clamp(0.0, 2048.0) as u32;
        if phys_w == 0 || phys_h == 0 {
            return true;
        }

        let mut offscreen =
            iced_tiny_skia::Renderer::new(iced::Font::with_name("Inter"), iced::Pixels(16.0));
        let local_vp = Rectangle {
            x: 0.0,
            y: 0.0,
            width: unzoomed_bounds.width.ceil().max(1.0),
            height: unzoomed_bounds.height.ceil().max(1.0),
        };
        let child_vp = Rectangle {
            x: unzoomed_bounds.x,
            y: unzoomed_bounds.y,
            width: local_vp.width,
            height: local_vp.height,
        };

        {
            let skia = crate::effects::downcast_skia_mut(renderer).expect("checked");
            std::mem::swap(skia, &mut offscreen);
        }
        renderer.with_translation(
            iced::Vector::new(-unzoomed_bounds.x, -unzoomed_bounds.y),
            |r| {
                draw_fn(r, &child_vp);
            },
        );
        {
            let skia = crate::effects::downcast_skia_mut(renderer).expect("checked");
            std::mem::swap(skia, &mut offscreen);
        }

        let rgba = TRANSFORMS_SCRATCH.with(|sc_cell| {
            let mut sc = sc_cell.borrow_mut();
            let mut clip_mask = sc.take_clip_mask(phys_w, phys_h)?;
            let byte_len = (phys_w as usize).checked_mul(phys_h as usize)?.checked_mul(4)?;
            let pm_slice = sc.borrow_pixmap_bytes(phys_w, phys_h)?;
            let mut pixmap = tiny_skia::PixmapMut::from_bytes(pm_slice, phys_w, phys_h)?;
            let vp = iced_graphics::Viewport::with_physical_size(
                iced::Size::new(phys_w, phys_h),
                f64::from(zoom),
            );
            offscreen.draw(
                &mut pixmap,
                &mut clip_mask,
                &vp,
                &[local_vp],
                iced::Color::TRANSPARENT,
                &[] as &[&str],
            );
            sc.recycle_clip_mask(clip_mask);

            let src = &sc.pm_bytes[..byte_len];
            let mut out = vec![0u8; byte_len];
            for i in (0..byte_len).step_by(4) {
                let a = src[i + 3];
                if a == 0 {
                    continue;
                }
                if a == 255 {
                    out[i] = src[i + 2];
                    out[i + 1] = src[i + 1];
                    out[i + 2] = src[i];
                    out[i + 3] = 255;
                } else {
                    let inv_a = 255.0 / f32::from(a);
                    out[i] = (f32::from(src[i + 2]) * inv_a).round().min(255.0) as u8;
                    out[i + 1] = (f32::from(src[i + 1]) * inv_a).round().min(255.0) as u8;
                    out[i + 2] = (f32::from(src[i]) * inv_a).round().min(255.0) as u8;
                    out[i + 3] = a;
                }
            }
            Some(out)
        });

        if let Some(rgba) = rgba {
            let handle = widget_image::Handle::from_rgba(phys_w, phys_h, rgba);
            renderer.draw_image(
                adv_image::Image::new(handle)
                    .filter_method(adv_image::FilterMethod::Nearest)
                    .snap(true),
                Rectangle {
                    x: unzoomed_bounds.x.round(),
                    y: unzoomed_bounds.y.round(),
                    width: phys_w as f32,
                    height: phys_h as f32,
                },
            );
        }
        true
    }
    #[cfg(not(feature = "tiny-skia"))]
    {
        let _ = (renderer, unzoomed_bounds, zoom, draw_fn);
        false
    }
}
