//! Type-level separation between authored CSS border radii ([`AuthoredCorners`])
//! and guaranteed finite, non-negative pixel corner radii ([`ResolvedCorners`]).
//!
//! Percentage border radii (such as `rounded-[50%]`) are authored as negative values
//! internally so `HotStyle` remains within its 128-byte memory budget. Because
//! rendering, clipping, SDF shaders, backdrop blurs, masks, and native Iced quads
//! must never receive unresolved negative percentage values, every rendering API
//! accepts [`ResolvedCorners`] rather than raw `[f32; 4]` or [`AuthoredCorners`].

use super::OptF32;

#[inline]
const fn sanitize_nonneg(v: f32) -> f32 {
    if v.is_finite() && v > 0.0 {
        v
    } else {
        0.0
    }
}

#[inline]
const fn sanitize_authored(v: f32) -> f32 {
    if v.is_finite() && v != 0.0 {
        v
    } else {
        0.0
    }
}

/// Authored CSS corner radii (`[top_left, top_right, bottom_right, bottom_left]`).
///
/// Each corner stores either a non-negative pixel value (`>= 0.0`) or a
/// negative-encoded percentage (`< 0.0`, where `-50.0` encodes `50%`).
/// Resolve against concrete box dimensions via [`AuthoredCorners::resolve`]
/// (or [`AuthoredCorners::resolve_px_only`] for inherently unsized native controls)
/// to obtain [`ResolvedCorners`] before rendering or clipping.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AuthoredCorners([f32; 4]);

impl AuthoredCorners {
    /// All four corners set to `0px`.
    pub const ZERO: Self = Self([0.0; 4]);

    /// Constructs authored pixel corners, clamping negative or non-finite values to `0.0`.
    #[inline]
    pub const fn from_px(px: [f32; 4]) -> Self {
        Self([
            sanitize_nonneg(px[0]),
            sanitize_nonneg(px[1]),
            sanitize_nonneg(px[2]),
            sanitize_nonneg(px[3]),
        ])
    }

    /// Constructs authored corners from raw parser/cascade values (`>= 0.0` px, `< 0.0` percentage).
    /// Non-finite values are sanitized to `0.0`.
    #[inline]
    pub const fn from_raw_authored(raw: [f32; 4]) -> Self {
        Self([
            sanitize_authored(raw[0]),
            sanitize_authored(raw[1]),
            sanitize_authored(raw[2]),
            sanitize_authored(raw[3]),
        ])
    }

    /// Constructs authored corners from an `[OptF32; 4]` array.
    #[inline]
    pub const fn from_opt_array(raw: [OptF32; 4]) -> Self {
        Self::from_raw_authored([
            raw[0].unwrap_or(0.0),
            raw[1].unwrap_or(0.0),
            raw[2].unwrap_or(0.0),
            raw[3].unwrap_or(0.0),
        ])
    }

    /// Resolves all four corners against a concrete drawn box `(width, height)`.
    ///
    /// Percentage corners resolve as `min(width, height) * pct / 100.0`, clamped
    /// to finite non-negative pixel values.
    #[inline]
    pub fn resolve(self, width: f32, height: f32) -> ResolvedCorners {
        let ref_dim = if width.is_finite() && height.is_finite() {
            width.min(height).max(0.0)
        } else {
            0.0
        };
        let mut out = [0.0f32; 4];
        let mut i = 0;
        while i < 4 {
            let v = self.0[i];
            out[i] = if !v.is_finite() {
                0.0
            } else if v < 0.0 {
                let px = ((ref_dim as f64) * ((-v) as f64) / 100.0) as f32;
                if px.is_finite() && px > 0.0 { px } else { 0.0 }
            } else {
                v
            };
            i += 1;
        }
        ResolvedCorners::from_px(out)
    }

    /// Resolves pixel-only corners for inherently unsized native widgets where
    /// percentage radii cannot resolve against a known box. Any percentage corner
    /// (`< 0.0`) or non-finite value is clamped to `0.0`.
    #[inline]
    pub const fn resolve_px_only(self) -> ResolvedCorners {
        ResolvedCorners::from_px(self.0)
    }

    /// Interpolates between two authored corner specs at progress `t`.
    ///
    /// Preserves negative percentage encodings when interpolating percentage corners
    /// (including `0` <-> `%`), and clamps pixel interpolation to `>= 0.0`.
    #[inline]
    pub fn interpolate(self, other: Self, t: f32) -> Self {
        let t = if t.is_finite() { t } else { 0.0 };
        let mut out = [0.0f32; 4];
        let mut i = 0;
        while i < 4 {
            let a = self.0[i];
            let b = other.0[i];
            out[i] = if (a < 0.0 && b <= 0.0) || (a <= 0.0 && b < 0.0) {
                let v = a + (b - a) * t;
                if v.is_finite() { v.min(0.0) } else { 0.0 }
            } else if (a < 0.0) != (b < 0.0) {
                if t < 0.5 { a } else { b }
            } else {
                let v = a + (b - a) * t;
                if v.is_finite() { v.max(0.0) } else { 0.0 }
            };
            i += 1;
        }
        Self::from_raw_authored(out)
    }

    /// Returns `true` if all four corners are zero.
    #[inline]
    pub const fn is_zero(self) -> bool {
        self.0[0] == 0.0 && self.0[1] == 0.0 && self.0[2] == 0.0 && self.0[3] == 0.0
    }

    /// Returns `true` if any corner uses a percentage encoding (`< 0.0`).
    #[inline]
    pub const fn has_percent(self) -> bool {
        self.0[0] < 0.0 || self.0[1] < 0.0 || self.0[2] < 0.0 || self.0[3] < 0.0
    }

    /// Raw authored representation (`>= 0.0` px, `< 0.0` percentage) for serialization,
    /// cascade bookkeeping, hashing, and unit tests. Never pass to rendering directly.
    #[inline]
    pub const fn as_authored_raw(self) -> [f32; 4] {
        self.0
    }
}

/// Guaranteed finite, non-negative pixel corner radii (`[top_left, top_right, bottom_right, bottom_left]`).
///
/// Constructible only via [`ResolvedCorners::ZERO`], [`ResolvedCorners::from_px`],
/// [`ResolvedCorners::uniform`], [`AuthoredCorners::resolve`], or
/// [`AuthoredCorners::resolve_px_only`]. Negative or non-finite values are impossible
/// by construction.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ResolvedCorners([f32; 4]);

impl ResolvedCorners {
    /// All four corners set to `0px`.
    pub const ZERO: Self = Self([0.0; 4]);

    /// Constructs resolved pixel corners, clamping any `< 0.0` or non-finite value to `0.0`.
    #[inline]
    pub const fn from_px(px: [f32; 4]) -> Self {
        Self([
            sanitize_nonneg(px[0]),
            sanitize_nonneg(px[1]),
            sanitize_nonneg(px[2]),
            sanitize_nonneg(px[3]),
        ])
    }

    /// Constructs uniform resolved pixel corners, clamping `< 0.0` or non-finite to `0.0`.
    #[inline]
    pub const fn uniform(px: f32) -> Self {
        let v = sanitize_nonneg(px);
        Self([v, v, v, v])
    }

    #[inline]
    pub const fn top_left(self) -> f32 {
        self.0[0]
    }

    #[inline]
    pub const fn top_right(self) -> f32 {
        self.0[1]
    }

    #[inline]
    pub const fn bottom_right(self) -> f32 {
        self.0[2]
    }

    #[inline]
    pub const fn bottom_left(self) -> f32 {
        self.0[3]
    }

    #[inline]
    pub const fn to_array(self) -> [f32; 4] {
        self.0
    }

    #[inline]
    pub const fn is_zero(self) -> bool {
        self.0[0] == 0.0 && self.0[1] == 0.0 && self.0[2] == 0.0 && self.0[3] == 0.0
    }

    #[inline]
    pub const fn max_radius(self) -> f32 {
        let a = if self.0[0] > self.0[1] { self.0[0] } else { self.0[1] };
        let b = if self.0[2] > self.0[3] { self.0[2] } else { self.0[3] };
        if a > b { a } else { b }
    }

    /// Multiplies all four radii by `factor`, clamping non-finite or negative results to `0.0`.
    #[inline]
    pub fn scale(self, factor: f32) -> Self {
        if !factor.is_finite() || factor <= 0.0 {
            return Self::ZERO;
        }
        Self::from_px([
            self.0[0] * factor,
            self.0[1] * factor,
            self.0[2] * factor,
            self.0[3] * factor,
        ])
    }

    /// Shrinks all four radii uniformly by `amount`, clamping at `0.0`.
    #[inline]
    pub fn inset(self, amount: f32) -> Self {
        let delta = if amount.is_finite() { amount } else { 0.0 };
        Self::from_px([
            self.0[0] - delta,
            self.0[1] - delta,
            self.0[2] - delta,
            self.0[3] - delta,
        ])
    }

    /// Shrinks each corner by the larger of its two adjacent edge thicknesses
    /// (`top`, `right`, `bottom`, `left`), clamping at `0.0`.
    #[inline]
    pub fn inset_edges(self, top: f32, right: f32, bottom: f32, left: f32) -> Self {
        let t = sanitize_nonneg(top);
        let r = sanitize_nonneg(right);
        let b = sanitize_nonneg(bottom);
        let l = sanitize_nonneg(left);
        Self::from_px([
            self.0[0] - t.max(l),
            self.0[1] - t.max(r),
            self.0[2] - b.max(r),
            self.0[3] - b.max(l),
        ])
    }

    /// Expands non-zero corner radii uniformly by `amount` (for rings/outlines),
    /// keeping sharp (`0.0`) corners sharp.
    #[inline]
    pub fn outset(self, amount: f32) -> Self {
        let delta = sanitize_nonneg(amount);
        Self::from_px([
            if self.0[0] > 0.0 { self.0[0] + delta } else { 0.0 },
            if self.0[1] > 0.0 { self.0[1] + delta } else { 0.0 },
            if self.0[2] > 0.0 { self.0[2] + delta } else { 0.0 },
            if self.0[3] > 0.0 { self.0[3] + delta } else { 0.0 },
        ])
    }

    /// Corner-wise maximum of two [`ResolvedCorners`].
    #[inline]
    pub fn max_with(self, other: Self) -> Self {
        Self::from_px([
            self.0[0].max(other.0[0]),
            self.0[1].max(other.0[1]),
            self.0[2].max(other.0[2]),
            self.0[3].max(other.0[3]),
        ])
    }

    /// W3C CSS Backgrounds & Borders Level 3 §5.5 proportional overlap clamping:
    /// scales all four radii uniformly by `f = min(1, w/(tl+tr), w/(bl+br), h/(tl+bl), h/(tr+br))`
    /// whenever adjacent corner radii sum to more than the box edge length.
    #[inline]
    pub fn clamp_for_size(self, width: f32, height: f32) -> Self {
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return Self::ZERO;
        }
        let [tl, tr, br, bl] = self.0;
        let mut f = 1.0f32;
        if tl + tr > 0.0 {
            f = f.min(width / (tl + tr));
        }
        if bl + br > 0.0 {
            f = f.min(width / (bl + br));
        }
        if tl + bl > 0.0 {
            f = f.min(height / (tl + bl));
        }
        if tr + br > 0.0 {
            f = f.min(height / (tr + br));
        }
        if f < 1.0 {
            self.scale(f.max(0.0))
        } else {
            self
        }
    }
}

/// Guaranteed finite, non-negative elliptical corner radii (`rx[4]` horizontal, `ry[4]` vertical
/// in `[top_left, top_right, bottom_right, bottom_left]` order) obeying W3C CSS Backgrounds &
/// Borders Level 3 §5.1 `(width, height)` percentage resolution and §5.5 proportional overlap
/// clamping.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ResolvedEllipticalCorners {
    pub rx: [f32; 4],
    pub ry: [f32; 4],
}

impl ResolvedEllipticalCorners {
    pub const ZERO: Self = Self {
        rx: [0.0; 4],
        ry: [0.0; 4],
    };

    #[inline]
    pub const fn from_xy(rx: [f32; 4], ry: [f32; 4]) -> Self {
        Self {
            rx: [
                sanitize_nonneg(rx[0]),
                sanitize_nonneg(rx[1]),
                sanitize_nonneg(rx[2]),
                sanitize_nonneg(rx[3]),
            ],
            ry: [
                sanitize_nonneg(ry[0]),
                sanitize_nonneg(ry[1]),
                sanitize_nonneg(ry[2]),
                sanitize_nonneg(ry[3]),
            ],
        }
    }

    #[inline]
    pub const fn from_circular(c: ResolvedCorners) -> Self {
        let a = c.to_array();
        Self { rx: a, ry: a }
    }

    /// Resolves computed corner radii against concrete box `(width, height)` per W3C §5.1
    /// (`rx` against `width`, `ry` against `height`) and applies W3C §5.5 proportional overlap
    /// clamping across all four edges.
    #[inline]
    pub fn from_computed(
        corners: &crate::Corners<crate::values::ResolvedCornerRadius>,
        width: f32,
        height: f32,
    ) -> Self {
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return Self::ZERO;
        }
        let (rx0, ry0) = corners.top_left.resolve_xy(width, height);
        let (rx1, ry1) = corners.top_right.resolve_xy(width, height);
        let (rx2, ry2) = corners.bottom_right.resolve_xy(width, height);
        let (rx3, ry3) = corners.bottom_left.resolve_xy(width, height);
        Self::from_xy([rx0, rx1, rx2, rx3], [ry0, ry1, ry2, ry3]).clamp_for_size(width, height)
    }

    /// Applies W3C CSS Backgrounds & Borders Level 3 §5.5 proportional overlap clamping:
    /// `f = min(1, w/(tl_x+tr_x), w/(bl_x+br_x), h/(tl_y+bl_y), h/(tr_y+br_y))`.
    #[inline]
    pub fn clamp_for_size(self, width: f32, height: f32) -> Self {
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return Self::ZERO;
        }
        let mut f = 1.0f32;
        let top_sum = self.rx[0] + self.rx[1];
        if top_sum > 0.0 {
            f = f.min(width / top_sum);
        }
        let bot_sum = self.rx[3] + self.rx[2];
        if bot_sum > 0.0 {
            f = f.min(width / bot_sum);
        }
        let left_sum = self.ry[0] + self.ry[3];
        if left_sum > 0.0 {
            f = f.min(height / left_sum);
        }
        let right_sum = self.ry[1] + self.ry[2];
        if right_sum > 0.0 {
            f = f.min(height / right_sum);
        }
        if f < 1.0 {
            self.scale(f.max(0.0))
        } else {
            self
        }
    }

    #[inline]
    pub const fn is_zero(self) -> bool {
        self.rx[0] == 0.0
            && self.rx[1] == 0.0
            && self.rx[2] == 0.0
            && self.rx[3] == 0.0
            && self.ry[0] == 0.0
            && self.ry[1] == 0.0
            && self.ry[2] == 0.0
            && self.ry[3] == 0.0
    }

    #[inline]
    pub fn is_circular(self) -> bool {
        (self.rx[0] - self.ry[0]).abs() <= 1e-3
            && (self.rx[1] - self.ry[1]).abs() <= 1e-3
            && (self.rx[2] - self.ry[2]).abs() <= 1e-3
            && (self.rx[3] - self.ry[3]).abs() <= 1e-3
    }

    /// Returns `true` when every corner is circular (`rx == ry`) AND does not exceed
    /// `min(width, height) * 0.5` (the hard per-corner clamp baked into native Iced quads).
    #[inline]
    pub fn fits_native_quad(self, width: f32, height: f32) -> bool {
        if !self.is_circular() {
            return false;
        }
        let half_min = width.min(height) * 0.5 + 1e-3;
        self.rx[0] <= half_min
            && self.rx[1] <= half_min
            && self.rx[2] <= half_min
            && self.rx[3] <= half_min
    }

    #[inline]
    pub fn scale(self, factor: f32) -> Self {
        if !factor.is_finite() || factor <= 0.0 {
            return Self::ZERO;
        }
        Self::from_xy(
            [
                self.rx[0] * factor,
                self.rx[1] * factor,
                self.rx[2] * factor,
                self.rx[3] * factor,
            ],
            [
                self.ry[0] * factor,
                self.ry[1] * factor,
                self.ry[2] * factor,
                self.ry[3] * factor,
            ],
        )
    }

    /// Insets each corner's `(rx, ry)` by its adjacent horizontal (`left`/`right`) and vertical
    /// (`top`/`bottom`) border thicknesses per W3C Backgrounds & Borders Level 3 §5.3.
    #[inline]
    pub fn inset_edges(self, top: f32, right: f32, bottom: f32, left: f32) -> Self {
        let t = sanitize_nonneg(top);
        let r = sanitize_nonneg(right);
        let b = sanitize_nonneg(bottom);
        let l = sanitize_nonneg(left);
        Self::from_xy(
            [
                self.rx[0] - l,
                self.rx[1] - r,
                self.rx[2] - r,
                self.rx[3] - l,
            ],
            [
                self.ry[0] - t,
                self.ry[1] - t,
                self.ry[2] - b,
                self.ry[3] - b,
            ],
        )
    }

    /// Circular projection (`min(rx, ry)` per corner) for APIs requiring circular `ResolvedCorners`.
    #[inline]
    pub fn to_circular(self) -> ResolvedCorners {
        ResolvedCorners::from_px([
            self.rx[0].min(self.ry[0]),
            self.rx[1].min(self.ry[1]),
            self.rx[2].min(self.ry[2]),
            self.rx[3].min(self.ry[3]),
        ])
    }

    /// Exact C1-continuous signed distance field for an arbitrary W3C §5.5-clamped elliptical
    /// rounded rectangle `[0, width] x [0, height]` (including corners exceeding `min(w, h) / 2`).
    #[inline]
    pub fn sdf(self, px: f32, py: f32, width: f32, height: f32) -> f32 {
        let corner = if px < self.rx[0] && py < self.ry[0] && self.rx[0] > 0.0 && self.ry[0] > 0.0 {
            Some((self.rx[0] - px, self.ry[0] - py, self.rx[0], self.ry[0]))
        } else if px > width - self.rx[1]
            && py < self.ry[1]
            && self.rx[1] > 0.0
            && self.ry[1] > 0.0
        {
            Some((
                px - (width - self.rx[1]),
                self.ry[1] - py,
                self.rx[1],
                self.ry[1],
            ))
        } else if px > width - self.rx[2]
            && py > height - self.ry[2]
            && self.rx[2] > 0.0
            && self.ry[2] > 0.0
        {
            Some((
                px - (width - self.rx[2]),
                py - (height - self.ry[2]),
                self.rx[2],
                self.ry[2],
            ))
        } else if px < self.rx[3]
            && py > height - self.ry[3]
            && self.rx[3] > 0.0
            && self.ry[3] > 0.0
        {
            Some((
                self.rx[3] - px,
                py - (height - self.ry[3]),
                self.rx[3],
                self.ry[3],
            ))
        } else {
            None
        };
        if let Some((dx, dy, a, b)) = corner {
            if (a - b).abs() <= 1e-4 {
                return (dx * dx + dy * dy).sqrt() - a;
            }
            let nx = dx / a;
            let ny = dy / b;
            let k0 = (nx * nx + ny * ny).sqrt();
            if k0 <= 1e-6 {
                return -a.min(b);
            }
            let k1 = ((nx / a) * (nx / a) + (ny / b) * (ny / b)).sqrt();
            return k0 * (k0 - 1.0) / k1;
        }
        let dx = (-px).max(px - width);
        let dy = (-py).max(py - height);
        if dx > 0.0 && dy > 0.0 {
            (dx * dx + dy * dy).sqrt()
        } else {
            dx.max(dy)
        }
    }
}

/// Resolves authored corner radii (`>= 0.0` in px, `< 0.0` as negative percentage `-pct`)
/// against a drawn box's `(width, height)` (`min(w, h) * pct / 100.0`).
#[inline]
pub fn resolve_border_radius_for_size(
    radii: AuthoredCorners,
    width: f32,
    height: f32,
) -> ResolvedCorners {
    radii.resolve(width, height)
}
