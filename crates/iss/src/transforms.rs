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

    /// Determinant of the upper-left 3x3 linear submatrix (positive for proper 3D rotations/scales,
    /// negative for mirror reflections such as `scaleX(-1)` / `-scale-x-100`).
    #[inline]
    pub fn linear_det3(self) -> f32 {
        let m = self.0;
        m[0] * (m[5] * m[10] - m[6] * m[9])
            - m[1] * (m[4] * m[10] - m[6] * m[8])
            + m[2] * (m[4] * m[9] - m[5] * m[8])
    }
}

/// Row-major 3x3 2D projective homography matrix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Mat3(pub [f32; 9]);

impl Mat3 {
    #[cfg(feature = "tiny-skia")]
    #[inline]
    pub fn mul(self, rhs: Self) -> Self {
        let a = self.0;
        let b = rhs.0;
        Self([
            a[0] * b[0] + a[1] * b[3] + a[2] * b[6],
            a[0] * b[1] + a[1] * b[4] + a[2] * b[7],
            a[0] * b[2] + a[1] * b[5] + a[2] * b[8],
            a[3] * b[0] + a[4] * b[3] + a[5] * b[6],
            a[3] * b[1] + a[4] * b[4] + a[5] * b[7],
            a[3] * b[2] + a[4] * b[5] + a[5] * b[8],
            a[6] * b[0] + a[7] * b[3] + a[8] * b[6],
            a[6] * b[1] + a[7] * b[4] + a[8] * b[7],
            a[6] * b[2] + a[7] * b[5] + a[8] * b[8],
        ])
    }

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
    /// per W3C CSS Transforms Level 2 & Blink `IsBackFaceVisible`:
    /// accounts for both 3D perspective foreshortening and 2D mirror reflections (`scaleX(-1)`
    /// flips screen chirality without turning the backface toward the viewer, whereas
    /// `rotateY(180deg)` or `scaleX(-1) rotateY(180deg)` does).
    #[inline]
    pub fn is_backface_at(self, cx: f32, cy: f32, local_det3: f32) -> bool {
        if local_det3.abs() < 1e-8 {
            return true;
        }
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
        // Divide out chirality sign of the pre-perspective 3x3 linear transform so 2D mirror
        // reflections (`-scale-x-100`) remain visible while true 3D backfaces (`rotate-y-180`)
        // are culled, matching Chromium/Blink 1:1.
        let oriented = if local_det3 < 0.0 { -cross } else { cross };
        oriented <= 1e-6
    }

    /// Returns `Some([a00, a01, a02, a10, a11, a12])` when this homography is purely 2D affine
    /// (`m[6] == 0`, `m[7] == 0`), normalized by `m[8]` so warp inner loops are division-free.
    #[cfg(feature = "tiny-skia")]
    #[inline]
    pub fn as_affine_2d(self) -> Option<[f32; 6]> {
        let m = self.0;
        if m[6].abs() < 1e-6 && m[7].abs() < 1e-6 && m[8].abs() >= 1e-6 {
            let inv_w = 1.0 / m[8];
            Some([
                m[0] * inv_w,
                m[1] * inv_w,
                m[2] * inv_w,
                m[3] * inv_w,
                m[4] * inv_w,
                m[5] * inv_w,
            ])
        } else {
            None
        }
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
        let mut args_buf = [""; 16];
        let mut arg_len = 0usize;
        for part in args_str.split(',') {
            if arg_len < args_buf.len() {
                args_buf[arg_len] = part.trim();
                arg_len += 1;
            }
        }
        let args = &args_buf[..arg_len];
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
                let mut v = [0.0f32; 6];
                let mut ok = true;
                for (slot, a) in v.iter_mut().zip(args.iter()) {
                    if let Ok(x) = a.parse::<f32>() {
                        *slot = x;
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok {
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
                let mut v = [0.0f32; 16];
                let mut ok = true;
                for (slot, a) in v.iter_mut().zip(args.iter()) {
                    if let Ok(x) = a.parse::<f32>() {
                        *slot = x;
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok {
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
/// `M_parent_perspective * T(origin) * translate * rotate * scale * transform * T(-origin)`,
/// returning `(full_matrix, pre_perspective_linear_det3)`.
pub(crate) fn compose_screen_matrix(
    tr: &ColdTransforms,
    arbitrary_raw: Option<&str>,
    bounds: Rectangle,
    parent_persp: Option<PerspectiveCtx>,
) -> (Mat4, f32) {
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

    // 5. Reverse origin shift (pre-perspective local 4x4 matrix)
    m = m.mul(Mat4::translate(-ox, -oy, -oz));
    let local_det3 = m.linear_det3();

    // 6. Apply parent `perspective` around parent's `perspective-origin`
    let full = if let Some(p) = parent_persp {
        let p_mat = Mat4::translate(p.ox, p.oy, 0.0)
            .mul(Mat4::perspective(p.d))
            .mul(Mat4::translate(-p.ox, -p.oy, 0.0));
        p_mat.mul(m)
    } else {
        m
    };
    (full, local_det3)
}

#[cfg(feature = "tiny-skia")]
#[derive(Default)]
struct TransformsScratch {
    pm_bytes: Vec<u8>,
    clip_mask_cache: Vec<tiny_skia::Mask>,
    renderer_pool: Vec<iced_tiny_skia::Renderer>,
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

    fn take_renderer(
        &mut self,
        default_font: iced::Font,
        default_size: iced::Pixels,
    ) -> iced_tiny_skia::Renderer {
        use iced::advanced::Renderer as _;
        if let Some(mut r) = self.renderer_pool.pop() {
            r.clear();
            r
        } else {
            iced_tiny_skia::Renderer::new(default_font, default_size)
        }
    }

    fn recycle_renderer(&mut self, mut r: iced_tiny_skia::Renderer) {
        use iced::advanced::Renderer as _;
        r.clear();
        if self.renderer_pool.len() < 4 {
            self.renderer_pool.push(r);
        }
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
    let inv_tx = 1.0 - tx;
    let inv_ty = 1.0 - ty;
    let w00 = inv_tx * inv_ty;
    let w10 = tx * inv_ty;
    let w01 = inv_tx * ty;
    let w11 = tx * ty;

    const INV255: f32 = 1.0 / 255.0;

    // Fast interior path: all 4 neighbors strictly in-bounds (1 branch instead of 4).
    if x0 >= 0 && y0 >= 0 && x0 + 1 < w && y0 + 1 < h {
        let wu = w as usize;
        let row0 = (y0 as usize * wu + x0 as usize) * 4;
        let row1 = row0 + wu * 4;
        let r = f32::from(src[row0 + 2]) * w00
            + f32::from(src[row0 + 6]) * w10
            + f32::from(src[row1 + 2]) * w01
            + f32::from(src[row1 + 6]) * w11;
        let g = f32::from(src[row0 + 1]) * w00
            + f32::from(src[row0 + 5]) * w10
            + f32::from(src[row1 + 1]) * w01
            + f32::from(src[row1 + 5]) * w11;
        let b = f32::from(src[row0]) * w00
            + f32::from(src[row0 + 4]) * w10
            + f32::from(src[row1]) * w01
            + f32::from(src[row1 + 4]) * w11;
        let a = f32::from(src[row0 + 3]) * w00
            + f32::from(src[row0 + 7]) * w10
            + f32::from(src[row1 + 3]) * w01
            + f32::from(src[row1 + 7]) * w11;
        return [r * INV255, g * INV255, b * INV255, a * INV255];
    }

    let x1 = x0 + 1;
    let y1 = y0 + 1;
    let fetch = |x: isize, y: isize| -> [f32; 4] {
        if x < 0 || y < 0 || x >= w || y >= h {
            return [0.0; 4];
        }
        let base = ((y * w + x) as usize) * 4;
        [
            f32::from(src[base + 2]) * INV255,
            f32::from(src[base + 1]) * INV255,
            f32::from(src[base]) * INV255,
            f32::from(src[base + 3]) * INV255,
        ]
    };

    let c00 = fetch(x0, y0);
    let c10 = fetch(x1, y0);
    let c01 = fetch(x0, y1);
    let c11 = fetch(x1, y1);

    [
        c00[0] * w00 + c10[0] * w10 + c01[0] * w01 + c11[0] * w11,
        c00[1] * w00 + c10[1] * w10 + c01[1] * w01 + c11[1] * w11,
        c00[2] * w00 + c10[2] * w10 + c01[2] * w01 + c11[2] * w11,
        c00[3] * w00 + c10[3] * w10 + c01[3] * w01 + c11[3] * w11,
    ]
}

/// Unpremultiplies and writes one RGBA8 destination pixel.
#[cfg(feature = "tiny-skia")]
#[inline]
fn write_unpremul_pixel(out: &mut [u8], base: usize, acc: [f32; 4]) {
    let a = acc[3].clamp(0.0, 1.0);
    let out_a = (a * 255.0).round() as u8;
    if out_a == 0 {
        return;
    }
    let scale = 255.0 / a;
    out[base] = (acc[0] * scale).round().clamp(0.0, 255.0) as u8;
    out[base + 1] = (acc[1] * scale).round().clamp(0.0, 255.0) as u8;
    out[base + 2] = (acc[2] * scale).round().clamp(0.0, 255.0) as u8;
    out[base + 3] = out_a;
}

/// Warps premultiplied BGRA8 source pixmap `(cap_w, cap_h)` into RGBA8 destination `(dst_w, dst_h)`
/// using pre-folded `h_pix = S(ss) * T(-src_x0, -src_y0) * H_inv`:
/// - Uses a **division-free 2D affine fast path** with hoisted incremental stepping when `w == const`
/// - Uses **hoisted incremental homogeneous stepping** (`u += du_dx, v += dv_dx, w += dw_dx`) for 3D perspective.
#[cfg(feature = "tiny-skia")]
#[allow(clippy::too_many_arguments)]
fn warp_pixmap_into_rgba(
    src: &[u8],
    cap_w: u32,
    cap_h: u32,
    dst_x0: f32,
    dst_y0: f32,
    dst_w: u32,
    dst_h: u32,
    ss: u32,
    h_pix: Mat3,
) -> Vec<u8> {
    let cw_i = cap_w as isize;
    let ch_i = cap_h as isize;
    let max_fx = (cw_i as f32) + 1.0;
    let max_fy = (ch_i as f32) + 1.0;
    let dw = dst_w as usize;
    let dh = dst_h as usize;
    let mut out = vec![0u8; dw * dh * 4];

    if let Some([a00, a01, a02, a10, a11, a12]) = h_pix.as_affine_2d() {
        // 2D Affine division-free fast path: zero divisions & zero matrix multiplies inside the scanline loop.
        if ss == 2 {
            let hx_fx = a00 * 0.5;
            let hx_fy = a10 * 0.5;
            let hy_fx = a01 * 0.5;
            let hy_fy = a11 * 0.5;
            let sx0 = dst_x0 + 0.25;
            for py in 0..dh {
                let sy = dst_y0 + (py as f32) + 0.25;
                let mut fx = a00 * sx0 + a01 * sy + a02;
                let mut fy = a10 * sx0 + a11 * sy + a12;
                let row_off = py * dw;
                for px in 0..dw {
                    let mut acc = [0.0f32; 4];
                    let pts = [
                        (fx, fy),
                        (fx + hx_fx, fy + hx_fy),
                        (fx + hy_fx, fy + hy_fy),
                        (fx + hx_fx + hy_fx, fy + hx_fy + hy_fy),
                    ];
                    for (px_f, py_f) in pts {
                        if px_f >= -1.0 && py_f >= -1.0 && px_f <= max_fx && py_f <= max_fy {
                            let c = sample_bilinear_bgra_premul(src, cw_i, ch_i, px_f, py_f);
                            acc[0] += c[0] * 0.25;
                            acc[1] += c[1] * 0.25;
                            acc[2] += c[2] * 0.25;
                            acc[3] += c[3] * 0.25;
                        }
                    }
                    write_unpremul_pixel(&mut out, (row_off + px) * 4, acc);
                    fx += a00;
                    fy += a10;
                }
            }
        } else {
            let sx0 = dst_x0 + 0.5;
            for py in 0..dh {
                let sy = dst_y0 + (py as f32) + 0.5;
                let mut fx = a00 * sx0 + a01 * sy + a02;
                let mut fy = a10 * sx0 + a11 * sy + a12;
                let row_off = py * dw;
                for px in 0..dw {
                    if fx >= -1.0 && fy >= -1.0 && fx <= max_fx && fy <= max_fy {
                        let c = sample_bilinear_bgra_premul(src, cw_i, ch_i, fx, fy);
                        write_unpremul_pixel(&mut out, (row_off + px) * 4, c);
                    }
                    fx += a00;
                    fy += a10;
                }
            }
        }
        return out;
    }

    // 3D Projective path: hoisted incremental homogeneous scanline stepping (`u += du_dx, v += dv_dx, w += dw_dx`).
    let hm = h_pix.0;
    let (du_dx, du_dy, u_c) = (hm[0], hm[1], hm[2]);
    let (dv_dx, dv_dy, v_c) = (hm[3], hm[4], hm[5]);
    let (dw_dx, dw_dy, w_c) = (hm[6], hm[7], hm[8]);

    if ss == 2 {
        let (hx_u, hx_v, hx_w) = (du_dx * 0.5, dv_dx * 0.5, dw_dx * 0.5);
        let (hy_u, hy_v, hy_w) = (du_dy * 0.5, dv_dy * 0.5, dw_dy * 0.5);
        let sx0 = dst_x0 + 0.25;
        for py in 0..dh {
            let sy = dst_y0 + (py as f32) + 0.25;
            let mut u = du_dx * sx0 + du_dy * sy + u_c;
            let mut v = dv_dx * sx0 + dv_dy * sy + v_c;
            let mut w = dw_dx * sx0 + dw_dy * sy + w_c;
            let row_off = py * dw;
            for px in 0..dw {
                let mut acc = [0.0f32; 4];
                let samples = [
                    (u, v, w),
                    (u + hx_u, v + hx_v, w + hx_w),
                    (u + hy_u, v + hy_v, w + hy_w),
                    (u + hx_u + hy_u, v + hx_v + hy_v, w + hx_w + hy_w),
                ];
                for (su, sv, sw) in samples {
                    if sw.abs() < 1e-6 {
                        continue;
                    }
                    let inv_w = 1.0 / sw;
                    let fx = su * inv_w;
                    let fy = sv * inv_w;
                    if fx >= -1.0 && fy >= -1.0 && fx <= max_fx && fy <= max_fy {
                        let c = sample_bilinear_bgra_premul(src, cw_i, ch_i, fx, fy);
                        acc[0] += c[0] * 0.25;
                        acc[1] += c[1] * 0.25;
                        acc[2] += c[2] * 0.25;
                        acc[3] += c[3] * 0.25;
                    }
                }
                write_unpremul_pixel(&mut out, (row_off + px) * 4, acc);
                u += du_dx;
                v += dv_dx;
                w += dw_dx;
            }
        }
    } else {
        let sx0 = dst_x0 + 0.5;
        for py in 0..dh {
            let sy = dst_y0 + (py as f32) + 0.5;
            let mut u = du_dx * sx0 + du_dy * sy + u_c;
            let mut v = dv_dx * sx0 + dv_dy * sy + v_c;
            let mut w = dw_dx * sx0 + dw_dy * sy + w_c;
            let row_off = py * dw;
            for px in 0..dw {
                if w.abs() >= 1e-6 {
                    let inv_w = 1.0 / w;
                    let fx = u * inv_w;
                    let fy = v * inv_w;
                    if fx >= -1.0 && fy >= -1.0 && fx <= max_fx && fy <= max_fy {
                        let c = sample_bilinear_bgra_premul(src, cw_i, ch_i, fx, fy);
                        write_unpremul_pixel(&mut out, (row_off + px) * 4, c);
                    }
                }
                u += du_dx;
                v += dv_dx;
                w += dw_dx;
            }
        }
    }
    out
}

/// Captures an element subtree and renders it through its composed 2D/3D projective transform
/// matrix (with `backface-hidden` culling, division-free affine fast path + incremental projective
/// warp, and 2x supersampling for rotated/scaled/3D elements).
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
    let (m, local_det3) = compose_screen_matrix(tr, arbitrary_raw, bounds, parent_persp);
    let h = m.planar_homography();

    // `backface-hidden` culling works on ALL backends (tiny-skia AND wgpu), matching Chromium
    // for both 3D flips (`rotate-y-180` -> hidden) and 2D mirror scales (`-scale-x-100` -> visible).
    if tr.backface_visibility() == Some(BackfaceVisibility::Hidden)
        && h.is_backface_at(
            bounds.x + bounds.width * 0.5,
            bounds.y + bounds.height * 0.5,
            local_det3,
        )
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

        let (default_font, default_size) = {
            use iced::advanced::text::Renderer as _;
            let Some(skia) = crate::effects::downcast_skia_mut(renderer) else {
                return false;
            };
            (skia.default_font(), skia.default_size())
        };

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

        let mut offscreen = TRANSFORMS_SCRATCH
            .with(|sc_cell| sc_cell.borrow_mut().take_renderer(default_font, default_size));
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

        // Pre-fold `S(ss) * T(-src_x0, -src_y0)` directly into `h_inv` once before scanlines.
        let ss_f = ss as f32;
        let src_to_pix = Mat3([
            ss_f, 0.0, -src_x0 * ss_f, //
            0.0, ss_f, -src_y0 * ss_f, //
            0.0, 0.0, 1.0,
        ]);
        let h_pix = src_to_pix.mul(h_inv);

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
            sc.recycle_renderer(offscreen);

            let src = &sc.pm_bytes[..byte_len];
            Some(warp_pixmap_into_rgba(
                src, cap_w, cap_h, dst_x0, dst_y0, dst_w, dst_h, ss, h_pix,
            ))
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
        let (default_font, default_size) = {
            use iced::advanced::text::Renderer as _;
            let Some(skia) = crate::effects::downcast_skia_mut(renderer) else {
                return false;
            };
            (skia.default_font(), skia.default_size())
        };
        let phys_w = (unzoomed_bounds.width * zoom).round().clamp(0.0, 2048.0) as u32;
        let phys_h = (unzoomed_bounds.height * zoom).round().clamp(0.0, 2048.0) as u32;
        if phys_w == 0 || phys_h == 0 {
            return true;
        }

        let mut offscreen = TRANSFORMS_SCRATCH
            .with(|sc_cell| sc_cell.borrow_mut().take_renderer(default_font, default_size));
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
            sc.recycle_renderer(offscreen);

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backface_visibility_handles_negative_scales_and_3d_flips() {
        let bounds = Rectangle {
            x: 10.0,
            y: 20.0,
            width: 80.0,
            height: 60.0,
        };
        let cx = bounds.x + bounds.width * 0.5;
        let cy = bounds.y + bounds.height * 0.5;
        let persp = Some(PerspectiveCtx {
            ox: cx,
            oy: cy,
            d: 500.0,
        });

        // 1. Identity -> front-facing (visible)
        let tr_id = ColdTransforms::EMPTY;
        let (m, d) = compose_screen_matrix(&tr_id, None, bounds, persp);
        assert!(!m.planar_homography().is_backface_at(cx, cy, d));

        // 2. 2D negative scale mirror flip (`-scale-x-100`) -> visible (matches Chromium!)
        let mut tr_flip_x = ColdTransforms::EMPTY;
        tr_flip_x.set_scale_x(-1.0);
        let (m, d) = compose_screen_matrix(&tr_flip_x, None, bounds, persp);
        assert!(d < 0.0);
        assert!(
            !m.planar_homography().is_backface_at(cx, cy, d),
            "-scale-x-100 must stay visible under backface-hidden"
        );

        // 3. Double negative scale (`-scale-100`) -> visible
        let mut tr_flip_xy = ColdTransforms::EMPTY;
        tr_flip_xy.set_scale(-1.0);
        let (m, d) = compose_screen_matrix(&tr_flip_xy, None, bounds, persp);
        assert!(d > 0.0);
        assert!(!m.planar_homography().is_backface_at(cx, cy, d));

        // 4. 3D `rotate-y-180` -> backface (culled)
        let mut tr_ry = ColdTransforms::EMPTY;
        tr_ry.set_rotate_y(180.0);
        let (m, d) = compose_screen_matrix(&tr_ry, None, bounds, persp);
        assert!(
            m.planar_homography().is_backface_at(cx, cy, d),
            "rotate-y-180 must be culled under backface-hidden"
        );

        // 5. Combined `-scale-x-100 rotate-y-180` -> backface (culled, matches Chromium!)
        let mut tr_both = ColdTransforms::EMPTY;
        tr_both.set_scale_x(-1.0);
        tr_both.set_rotate_y(180.0);
        let (m, d) = compose_screen_matrix(&tr_both, None, bounds, persp);
        assert!(
            m.planar_homography().is_backface_at(cx, cy, d),
            "-scale-x-100 + rotate-y-180 must be culled under backface-hidden"
        );
    }

    #[cfg(feature = "tiny-skia")]
    #[test]
    fn transforms_scratch_reuses_buffers_zero_alloc_after_warmup() {
        let mut sc = TransformsScratch::default();
        // Warmup
        {
            let m = sc.take_clip_mask(64, 64).unwrap();
            let _ = sc.borrow_pixmap_bytes(64, 64).unwrap();
            let r = sc.take_renderer(iced::Font::DEFAULT, iced::Pixels(16.0));
            sc.recycle_clip_mask(m);
            sc.recycle_renderer(r);
        }
        let pm_cap = sc.pm_bytes.capacity();
        let pm_ptr = sc.pm_bytes.as_ptr();
        let mask_cap = sc.clip_mask_cache.capacity();
        let rend_cap = sc.renderer_pool.capacity();

        // Repeated frames perform 0 reallocations
        for _ in 0..8 {
            let m = sc.take_clip_mask(64, 64).unwrap();
            let slice = sc.borrow_pixmap_bytes(64, 64).unwrap();
            assert_eq!(slice.len(), 64 * 64 * 4);
            let r = sc.take_renderer(iced::Font::DEFAULT, iced::Pixels(16.0));
            sc.recycle_clip_mask(m);
            sc.recycle_renderer(r);
        }
        assert_eq!(sc.pm_bytes.capacity(), pm_cap);
        assert_eq!(sc.pm_bytes.as_ptr(), pm_ptr);
        assert_eq!(sc.clip_mask_cache.capacity(), mask_cap);
        assert_eq!(sc.renderer_pool.capacity(), rend_cap);
    }
}
