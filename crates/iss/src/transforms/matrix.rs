//! 4x4/3x3 transform matrices, perspective context stack, and CSS transform string parsing.

use std::cell::RefCell;

use iced::Rectangle;

use iss_core::{BackfaceVisibility, BgCoord, ColdTransforms, TransformStyle};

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
    #[cfg(any(feature = "wgpu", feature = "tiny-skia", test))]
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

/// Returns `Some(Vector::new(dx, dy))` when `tr` (+ optional arbitrary transform string) resolves
/// to a non-zero pure 2D translation (no rotation, scale, skew, or perspective).
#[inline]
pub(crate) fn pure_2d_translation(
    tr: &ColdTransforms,
    arbitrary_raw: Option<&str>,
    bounds: Rectangle,
) -> Option<iced::Vector> {
    if !tr.has_active_transform() {
        return None;
    }
    let parent_persp = current_perspective();
    let (m, _) = compose_screen_matrix(tr, arbitrary_raw, bounds, parent_persp);
    let (dx, dy) = m.planar_homography().pure_translation()?;
    if dx.abs() < 1e-4 && dy.abs() < 1e-4 {
        None
    } else {
        Some(iced::Vector::new(dx, dy))
    }
}

/// Computes the child perspective context to push on `PERSPECTIVE_STACK` for a box with
/// optional `tr` at `eff_bounds`:
/// - `Some(Some(ctx))` when the box establishes its own `perspective-*` or preserves parent
///   perspective via `transform-3d` across an active transform.
/// - `Some(None)` when the box has an active transform without `transform-3d` (CSS `transform-flat`
///   flattens ancestor perspective for descendants).
/// - `None` when the stack does not need to change.
#[inline]
pub(crate) fn child_perspective_update(
    tr: Option<&ColdTransforms>,
    eff_bounds: Rectangle,
) -> Option<Option<PerspectiveCtx>> {
    let tr = tr?;
    if let Some(own) = perspective_ctx_for_container(tr, eff_bounds) {
        return Some(Some(own));
    }
    if tr.has_active_transform() {
        if tr.transform_style() == Some(TransformStyle::Preserve3d) {
            return Some(current_perspective());
        }
        return Some(None);
    }
    None
}

/// Inverse-maps `(cursor, viewport)` through this box's active 2D/3D transform (including
/// ancestor perspective and `backface-hidden` culling) and CSS `zoom` into child unzoomed
/// layout space.
///
/// Fast paths:
/// - No active transform and no active zoom: returns `(cursor, *viewport)` in O(1).
/// - Pure 2D translation without zoom: shifts cursor and viewport by `-(dx, dy)`.
/// - General 2D/3D transform (`rotate`, `scale`, `skew`, `perspective`) and/or `zoom`:
///   rejects screen clicks outside `*viewport`, inverse-projects through `H_inv` and `1 / zoom`,
///   and computes the corresponding inverse-mapped viewport AABB for child hit-testing.
pub(crate) fn inverse_map_cursor_and_viewport(
    cursor: iced::mouse::Cursor,
    viewport: &Rectangle,
    tr: Option<&ColdTransforms>,
    arbitrary_raw: Option<&str>,
    zoom: Option<f32>,
    unzoomed_bounds: Rectangle,
) -> (iced::mouse::Cursor, Rectangle) {
    let active_zoom = zoom.filter(|&z| (z - 1.0).abs() > 1e-4);
    let has_tx = tr.is_some_and(ColdTransforms::has_active_transform);
    if !has_tx && active_zoom.is_none() {
        return (cursor, *viewport);
    }

    if let Some(z) = active_zoom {
        if z <= 1e-4 {
            return (
                iced::mouse::Cursor::Unavailable,
                Rectangle::with_size(iced::Size::ZERO),
            );
        }
    }

    let eff_bounds = match active_zoom {
        Some(z) => Rectangle {
            x: unzoomed_bounds.x,
            y: unzoomed_bounds.y,
            width: (unzoomed_bounds.width * z).round(),
            height: (unzoomed_bounds.height * z).round(),
        },
        None => unzoomed_bounds,
    };

    let h_inv_opt = if has_tx {
        let tr_ref = tr.expect("checked");
        let parent_persp = current_perspective();
        let (m, local_det3) = compose_screen_matrix(tr_ref, arbitrary_raw, eff_bounds, parent_persp);
        let h = m.planar_homography();

        if tr_ref.backface_visibility() == Some(BackfaceVisibility::Hidden)
            && h.is_backface_at(
                eff_bounds.x + eff_bounds.width * 0.5,
                eff_bounds.y + eff_bounds.height * 0.5,
                local_det3,
            )
        {
            return (
                iced::mouse::Cursor::Unavailable,
                Rectangle::with_size(iced::Size::ZERO),
            );
        }

        if active_zoom.is_none() {
            if let Some((dx, dy)) = h.pure_translation() {
                if dx.abs() < 1e-4 && dy.abs() < 1e-4 {
                    return (cursor, *viewport);
                }
                let shift = iced::Vector::new(dx, dy);
                let shifted_cursor = match cursor {
                    iced::mouse::Cursor::Available(p) => iced::mouse::Cursor::Available(p - shift),
                    iced::mouse::Cursor::Levitating(p) => {
                        iced::mouse::Cursor::Levitating(p - shift)
                    }
                    iced::mouse::Cursor::Unavailable => iced::mouse::Cursor::Unavailable,
                };
                let shifted_vp = Rectangle {
                    x: viewport.x - dx,
                    y: viewport.y - dy,
                    width: viewport.width,
                    height: viewport.height,
                };
                return (shifted_cursor, shifted_vp);
            }
        }

        let Some(h_inv) = h.inverse() else {
            return (
                iced::mouse::Cursor::Unavailable,
                Rectangle::with_size(iced::Size::ZERO),
            );
        };
        Some(h_inv)
    } else {
        None
    };

    let map_point = |mut px: f32, mut py: f32| -> Option<iced::Point> {
        if let Some(h_inv) = h_inv_opt {
            let (ux, uy, uw) = h_inv.project(px, py)?;
            if uw <= 1e-4 {
                return None;
            }
            px = ux;
            py = uy;
        }
        if let Some(z) = active_zoom {
            let inv_z = 1.0 / z;
            px = unzoomed_bounds.x + (px - unzoomed_bounds.x) * inv_z;
            py = unzoomed_bounds.y + (py - unzoomed_bounds.y) * inv_z;
        }
        if !px.is_finite() || !py.is_finite() {
            return None;
        }
        Some(iced::Point::new(px, py))
    };

    let mapped_cursor = match cursor {
        iced::mouse::Cursor::Available(p) => {
            if viewport.contains(p) {
                map_point(p.x, p.y).map_or(
                    iced::mouse::Cursor::Unavailable,
                    iced::mouse::Cursor::Available,
                )
            } else {
                iced::mouse::Cursor::Unavailable
            }
        }
        iced::mouse::Cursor::Levitating(p) => {
            if viewport.contains(p) {
                map_point(p.x, p.y).map_or(
                    iced::mouse::Cursor::Unavailable,
                    iced::mouse::Cursor::Levitating,
                )
            } else {
                iced::mouse::Cursor::Unavailable
            }
        }
        iced::mouse::Cursor::Unavailable => iced::mouse::Cursor::Unavailable,
    };

    let corners = [
        (viewport.x, viewport.y),
        (viewport.x + viewport.width, viewport.y),
        (viewport.x + viewport.width, viewport.y + viewport.height),
        (viewport.x, viewport.y + viewport.height),
    ];
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut all_valid = true;
    for (cx, cy) in corners {
        if let Some(p) = map_point(cx, cy) {
            min_x = min_x.min(p.x);
            min_y = min_y.min(p.y);
            max_x = max_x.max(p.x);
            max_y = max_y.max(p.y);
        } else {
            all_valid = false;
            break;
        }
    }

    let mapped_vp = if all_valid
        && min_x.is_finite()
        && max_x.is_finite()
        && min_y.is_finite()
        && max_y.is_finite()
    {
        Rectangle {
            x: min_x,
            y: min_y,
            width: (max_x - min_x).max(0.0),
            height: (max_y - min_y).max(0.0),
        }
    } else {
        // Perspective horizon crossed a viewport corner; `mapped_cursor` is already gated by
        // `viewport.contains(p)`, so use `unzoomed_bounds` for child intersection.
        unzoomed_bounds
    };

    (mapped_cursor, mapped_vp)
}
