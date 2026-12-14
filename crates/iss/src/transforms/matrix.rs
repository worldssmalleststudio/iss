//! 4x4/3x3 transform matrices, perspective context stack, and CSS transform string parsing.


use iced::Rectangle;

use iss_core::values::TransformOp;
use iss_core::{BackfaceVisibility, ComputedEffects, TransformStyle};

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
    pub fn skew(kx_deg: f32, ky_deg: f32) -> Self {
        let tx = if kx_deg != 0.0 {
            kx_deg.to_radians().tan()
        } else {
            0.0
        };
        let ty = if ky_deg != 0.0 {
            ky_deg.to_radians().tan()
        } else {
            0.0
        };
        Self([
            1.0, tx, 0.0, 0.0, //
            ty, 1.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    #[inline]
    pub fn transform_point_z(self, x: f32, y: f32) -> f32 {
        let m = self.0;
        let z = m[8] * x + m[9] * y + m[11];
        let w = m[12] * x + m[13] * y + m[15];
        if w.abs() > 1e-6 {
            z / w
        } else {
            z
        }
    }

    #[inline]
    pub fn rotate_3d(x: f32, y: f32, z: f32, deg: f32) -> Self {
        if deg == 0.0 {
            return Self::IDENTITY;
        }
        let len = (x * x + y * y + z * z).sqrt();
        if len < 1e-6 {
            return Self::IDENTITY;
        }
        let ux = x / len;
        let uy = y / len;
        let uz = z / len;
        if (ux - 1.0).abs() < 1e-5 && uy.abs() < 1e-5 && uz.abs() < 1e-5 {
            return Self::rotate_x(deg);
        }
        if ux.abs() < 1e-5 && (uy - 1.0).abs() < 1e-5 && uz.abs() < 1e-5 {
            return Self::rotate_y(deg);
        }
        if ux.abs() < 1e-5 && uy.abs() < 1e-5 && (uz - 1.0).abs() < 1e-5 {
            return Self::rotate_z(deg);
        }
        let r = deg.to_radians();
        let (s, c) = r.sin_cos();
        let omc = 1.0 - c;
        Self([
            c + ux * ux * omc,
            ux * uy * omc - uz * s,
            ux * uz * omc + uy * s,
            0.0,
            uy * ux * omc + uz * s,
            c + uy * uy * omc,
            uy * uz * omc - ux * s,
            0.0,
            uz * ux * omc - uy * s,
            uz * uy * omc + ux * s,
            c + uz * uz * omc,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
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
    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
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

/// RAII guard pushing or clearing the active ancestor `perspective` context for child elements.
pub(crate) struct PerspectiveGuard;

impl PerspectiveGuard {
    pub(crate) fn push(ctx: Option<PerspectiveCtx>) -> Self {
        crate::frame_context::FrameContext::with(|fc| fc.perspective_stack.borrow_mut().push(ctx));
        Self
    }
}

impl Drop for PerspectiveGuard {
    fn drop(&mut self) {
        crate::frame_context::FrameContext::with(|fc| {
            let _ = fc.perspective_stack.borrow_mut().pop();
        });
    }
}

#[inline]
pub(crate) fn current_perspective() -> Option<PerspectiveCtx> {
    crate::frame_context::FrameContext::with(|fc| {
        fc.perspective_stack.borrow().last().copied().flatten()
    })
}

/// Resolves the child perspective context established by a container's own `perspective-*`
/// and `perspective-origin-*` properties.
pub(crate) fn perspective_ctx_for_container(
    eff: &ComputedEffects,
    bounds: Rectangle,
) -> Option<PerspectiveCtx> {
    let d = eff.perspective_px.filter(|&p| p > 0.0)?;
    let ox = bounds.x + eff.perspective_origin[0].resolve_px(bounds.width);
    let oy = bounds.y + eff.perspective_origin[1].resolve_px(bounds.height);
    Some(PerspectiveCtx { ox, oy, d })
}

/// Builds the 4x4 screen-space perspective matrix `T(ox, oy, 0) * Persp(d) * T(-ox, -oy, 0)`.
#[inline]
pub(crate) fn perspective_matrix(p: PerspectiveCtx) -> Mat4 {
    Mat4::translate(p.ox, p.oy, 0.0)
        .mul(Mat4::perspective(p.d))
        .mul(Mat4::translate(-p.ox, -p.oy, 0.0))
}

/// Composes the local 4x4 matrix `T(origin) * ops * T(-origin)` for an element in screen coordinates,
/// without applying ancestor `perspective`.
pub(crate) fn compose_local_matrix(eff: &ComputedEffects, bounds: Rectangle) -> Mat4 {
    let ox = bounds.x + eff.transform_origin[0].resolve_px(bounds.width);
    let oy = bounds.y + eff.transform_origin[1].resolve_px(bounds.height);
    let oz = eff.transform_origin[2].resolve_px(0.0);

    let mut m = Mat4::translate(ox, oy, oz);
    for op in eff.transforms.as_slice() {
        let step = match *op {
            TransformOp::Translate3d(tx, ty, tz) => {
                if tx == 0.0 && ty == 0.0 && tz == 0.0 {
                    continue;
                }
                Mat4::translate(tx, ty, tz)
            }
            TransformOp::TranslatePct(px, py) => {
                let tx = bounds.width * (px * 0.01);
                let ty = bounds.height * (py * 0.01);
                if tx == 0.0 && ty == 0.0 {
                    continue;
                }
                Mat4::translate(tx, ty, 0.0)
            }
            TransformOp::Scale3d(sx, sy, sz) => {
                if (sx - 1.0).abs() <= 1e-5
                    && (sy - 1.0).abs() <= 1e-5
                    && (sz - 1.0).abs() <= 1e-5
                {
                    continue;
                }
                Mat4::scale(sx, sy, sz)
            }
            TransformOp::Rotate3d(x, y, z, deg) => {
                if deg == 0.0 {
                    continue;
                }
                Mat4::rotate_3d(x, y, z, deg)
            }
            TransformOp::Skew(kx, ky) => {
                if kx == 0.0 && ky == 0.0 {
                    continue;
                }
                Mat4::skew(kx, ky)
            }
            TransformOp::Perspective(d) => Mat4::perspective(d),
            TransformOp::Matrix3d(v) => Mat4([
                v[0], v[4], v[8], v[12], //
                v[1], v[5], v[9], v[13], //
                v[2], v[6], v[10], v[14], //
                v[3], v[7], v[11], v[15],
            ]),
        };
        m = m.mul(step);
    }

    m.mul(Mat4::translate(-ox, -oy, -oz))
}

/// Composes the exact CSS Transforms Level 2 screen-space 4x4 matrix for an element:
/// `M_parent_perspective * T(origin) * ops * T(-origin)`,
/// returning `(full_matrix, pre_perspective_linear_det3)`.
pub(crate) fn compose_screen_matrix(
    eff: &ComputedEffects,
    bounds: Rectangle,
    parent_persp: Option<PerspectiveCtx>,
) -> (Mat4, f32) {
    let m = compose_local_matrix(eff, bounds);
    let local_det3 = m.linear_det3();

    // Apply parent `perspective` around parent's `perspective-origin`
    let full = if let Some(p) = parent_persp {
        perspective_matrix(p).mul(m)
    } else {
        m
    };
    (full, local_det3)
}

/// Returns `Some(Vector::new(dx, dy))` when `eff` resolves
/// to a non-zero pure 2D translation (no rotation, scale, skew, or perspective).
#[inline]
pub(crate) fn pure_2d_translation(
    eff: &ComputedEffects,
    bounds: Rectangle,
) -> Option<iced::Vector> {
    if eff.transforms.is_empty() {
        return None;
    }
    let parent_persp = current_perspective();
    let (m, _) = compose_screen_matrix(eff, bounds, parent_persp);
    let (dx, dy) = m.planar_homography().pure_translation()?;
    if dx.abs() < 1e-4 && dy.abs() < 1e-4 {
        None
    } else {
        Some(iced::Vector::new(dx, dy))
    }
}

/// Computes the child perspective context to push on `PERSPECTIVE_STACK` for a box with
/// optional `eff` at `eff_bounds`.
#[inline]
pub(crate) fn child_perspective_update(
    eff: Option<&ComputedEffects>,
    eff_bounds: Rectangle,
) -> Option<Option<PerspectiveCtx>> {
    let eff = eff?;
    if let Some(own) = perspective_ctx_for_container(eff, eff_bounds) {
        return Some(Some(own));
    }
    if !eff.transforms.is_empty() {
        if eff.transform_style == TransformStyle::Preserve3d {
            return Some(current_perspective());
        }
        return Some(None);
    }
    None
}

/// Computes the screen-space axis-aligned bounding box of `bounds` after applying `eff`'s active
/// 2D/3D transform (unioned with `bounds` as a safe minimum).
pub(crate) fn transformed_screen_aabb(eff: &ComputedEffects, bounds: Rectangle) -> Rectangle {
    if eff.transforms.is_empty() {
        return bounds;
    }
    let parent_persp = current_perspective();
    let (m, _) = compose_screen_matrix(eff, bounds, parent_persp);
    let h = m.planar_homography();
    let corners = [
        (bounds.x, bounds.y),
        (bounds.x + bounds.width, bounds.y),
        (bounds.x + bounds.width, bounds.y + bounds.height),
        (bounds.x, bounds.y + bounds.height),
    ];
    let mut min_x = bounds.x;
    let mut min_y = bounds.y;
    let mut max_x = bounds.x + bounds.width;
    let mut max_y = bounds.y + bounds.height;
    for (cx, cy) in corners {
        if let Some((px, py, _)) = h.project(cx, cy) {
            if px.is_finite() && py.is_finite() {
                min_x = min_x.min(px);
                min_y = min_y.min(py);
                max_x = max_x.max(px);
                max_y = max_y.max(py);
            }
        }
    }
    Rectangle {
        x: min_x,
        y: min_y,
        width: (max_x - min_x).max(0.0),
        height: (max_y - min_y).max(0.0),
    }
}

/// Inverse-maps `(cursor, viewport)` through this box's active 2D/3D transform (including
/// ancestor perspective and `backface-hidden` culling) and CSS `zoom` into child unzoomed
/// layout space.
pub(crate) fn inverse_map_cursor_and_viewport(
    cursor: iced::mouse::Cursor,
    viewport: &Rectangle,
    eff: Option<&ComputedEffects>,
    zoom: Option<f32>,
    unzoomed_bounds: Rectangle,
) -> (iced::mouse::Cursor, Rectangle) {
    let active_zoom = zoom.filter(|&z| (z - 1.0).abs() > 1e-4);
    let has_tx = eff.is_some_and(|e| !e.transforms.is_empty());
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
        let eff_ref = eff.expect("checked");
        let parent_persp = current_perspective();
        let (m, local_det3) = compose_screen_matrix(eff_ref, eff_bounds, parent_persp);
        let h = m.planar_homography();

        if eff_ref.backface_visibility == BackfaceVisibility::Hidden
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
