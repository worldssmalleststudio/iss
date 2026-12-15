//! Checked non-empty integer pixel rectangle primitive ([`PixelRect`]).
//!
//! Enforces the strict invariant `0 <= x0 < x1 <= canvas_w` and `0 <= y0 < y1 <= canvas_h`
//! by construction, eliminating `isize::clamp(min, max)` panics (`min > max`), signed/unsigned
//! overflow, NaN/infinity casts, and off-canvas slice indexing panics across the compositor,
//! filters, masks, raster transforms, and GPU capture helpers.

use std::ops::Range;

#[cfg(any(test, feature = "wgpu"))]
use iced::Rectangle;

/// A guaranteed non-empty, canvas-bounded pixel rectangle (`x0 < x1 && y0 < y1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct PixelRect {
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
}

#[inline]
fn clamp_f64_to_u32(v: f64, limit: u32) -> u32 {
    if !v.is_finite() {
        return if v.is_sign_positive() { limit } else { 0 };
    }
    let lim = f64::from(limit);
    if v <= 0.0 {
        0
    } else if v >= lim {
        limit
    } else {
        v as u32
    }
}

impl PixelRect {
    /// Clamps floating-point rectangle `(x, y, w, h)` conservatively (`floor` start, `ceil` end)
    /// into `[0, canvas_w] x [0, canvas_h]`.
    ///
    /// Returns `None` if any input is `NaN`, if `w <= 0.0` or `h <= 0.0`, if `canvas_w == 0`
    /// or `canvas_h == 0`, or if the clamped rectangle is empty/offscreen.
    #[inline]
    pub(crate) fn from_f32_clamped(
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        canvas_w: u32,
        canvas_h: u32,
    ) -> Option<Self> {
        if canvas_w == 0 || canvas_h == 0 {
            return None;
        }
        if x.is_nan() || y.is_nan() || w.is_nan() || h.is_nan() || w <= 0.0 || h <= 0.0 {
            return None;
        }
        let x0_f = f64::from(x);
        let y0_f = f64::from(y);
        let x1_f = x0_f + f64::from(w);
        let y1_f = y0_f + f64::from(h);
        if x1_f.is_nan() || y1_f.is_nan() || x1_f <= x0_f || y1_f <= y0_f {
            return None;
        }
        let x0 = clamp_f64_to_u32(x0_f.floor(), canvas_w);
        let y0 = clamp_f64_to_u32(y0_f.floor(), canvas_h);
        let x1 = clamp_f64_to_u32(x1_f.ceil(), canvas_w);
        let y1 = clamp_f64_to_u32(y1_f.ceil(), canvas_h);
        if x0 < x1 && y0 < y1 {
            Some(Self { x0, y0, x1, y1 })
        } else {
            None
        }
    }

    /// Clamps floating-point rectangle `(x, y, w, h)` using Blink-compatible pixel rounding
    /// (`round` on both edges) into `[0, canvas_w] x [0, canvas_h]`.
    #[inline]
    pub(crate) fn from_f32_rounded_clamped(
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        canvas_w: u32,
        canvas_h: u32,
    ) -> Option<Self> {
        if canvas_w == 0 || canvas_h == 0 {
            return None;
        }
        if x.is_nan() || y.is_nan() || w.is_nan() || h.is_nan() || w <= 0.0 || h <= 0.0 {
            return None;
        }
        let x0_f = f64::from(x);
        let y0_f = f64::from(y);
        let x1_f = x0_f + f64::from(w);
        let y1_f = y0_f + f64::from(h);
        if x1_f.is_nan() || y1_f.is_nan() || x1_f <= x0_f || y1_f <= y0_f {
            return None;
        }
        let x0 = clamp_f64_to_u32(x0_f.round(), canvas_w);
        let y0 = clamp_f64_to_u32(y0_f.round(), canvas_h);
        let x1 = clamp_f64_to_u32(x1_f.round(), canvas_w);
        let y1 = clamp_f64_to_u32(y1_f.round(), canvas_h);
        if x0 < x1 && y0 < y1 {
            Some(Self { x0, y0, x1, y1 })
        } else {
            None
        }
    }

    /// Clamps floating-point extents `(x0, y0, x1, y1)` conservatively (`floor`/`ceil`) into
    /// `[0, canvas_w] x [0, canvas_h]`.
    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
    #[inline]
    pub(crate) fn from_extents_clamped(
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        canvas_w: u32,
        canvas_h: u32,
    ) -> Option<Self> {
        if canvas_w == 0 || canvas_h == 0 {
            return None;
        }
        if x0.is_nan() || y0.is_nan() || x1.is_nan() || y1.is_nan() || x1 <= x0 || y1 <= y0 {
            return None;
        }
        let cx0 = clamp_f64_to_u32(f64::from(x0).floor(), canvas_w);
        let cy0 = clamp_f64_to_u32(f64::from(y0).floor(), canvas_h);
        let cx1 = clamp_f64_to_u32(f64::from(x1).ceil(), canvas_w);
        let cy1 = clamp_f64_to_u32(f64::from(y1).ceil(), canvas_h);
        if cx0 < cx1 && cy0 < cy1 {
            Some(Self {
                x0: cx0,
                y0: cy0,
                x1: cx1,
                y1: cy1,
            })
        } else {
            None
        }
    }

    /// Clamps signed integer bounds `[x0, x1) x [y0, y1)` into `[0, canvas_w] x [0, canvas_h]`
    /// using widening `i128` arithmetic so signed/unsigned overflow or inverted clamps cannot panic.
    #[cfg(any(test, feature = "tiny-skia"))]
    #[inline]
    pub(crate) fn from_signed_clamped(
        x0: isize,
        y0: isize,
        x1: isize,
        y1: isize,
        canvas_w: u32,
        canvas_h: u32,
    ) -> Option<Self> {
        if canvas_w == 0 || canvas_h == 0 || x1 <= x0 || y1 <= y0 {
            return None;
        }
        let cw = i128::from(canvas_w);
        let ch = i128::from(canvas_h);
        let cx0 = (x0 as i128).clamp(0, cw);
        let cy0 = (y0 as i128).clamp(0, ch);
        let cx1 = (x1 as i128).clamp(0, cw);
        let cy1 = (y1 as i128).clamp(0, ch);
        if cx0 < cx1 && cy0 < cy1 {
            Some(Self {
                x0: cx0 as u32,
                y0: cy0 as u32,
                x1: cx1 as u32,
                y1: cy1 as u32,
            })
        } else {
            None
        }
    }

    /// Clamps a logical `bounds` scaled by `scale` into `[0, canvas_w] x [0, canvas_h]`.
    #[cfg(test)]
    #[inline]
    pub(crate) fn from_bounds_scaled(
        bounds: Rectangle,
        scale: f32,
        canvas_w: u32,
        canvas_h: u32,
    ) -> Option<Self> {
        if !scale.is_finite() || scale <= 0.0 {
            return None;
        }
        Self::from_f32_rounded_clamped(
            bounds.x * scale,
            bounds.y * scale,
            bounds.width * scale,
            bounds.height * scale,
            canvas_w,
            canvas_h,
        )
    }

    /// Clamps a logical `bounds` offset by `(origin_x, origin_y)` and scaled by `scale` into
    /// `[0, canvas_w] x [0, canvas_h]` using Blink pixel rounding.
    #[cfg(feature = "wgpu")]
    #[inline]
    pub(crate) fn from_bounds_offset_scaled(
        bounds: Rectangle,
        origin_x: f32,
        origin_y: f32,
        scale: f32,
        canvas_w: u32,
        canvas_h: u32,
    ) -> Option<Self> {
        if !scale.is_finite() || scale <= 0.0 || !origin_x.is_finite() || !origin_y.is_finite() {
            return None;
        }
        Self::from_f32_rounded_clamped(
            (bounds.x - origin_x) * scale,
            (bounds.y - origin_y) * scale,
            bounds.width * scale,
            bounds.height * scale,
            canvas_w,
            canvas_h,
        )
    }

    /// Returns the non-empty intersection of two [`PixelRect`]s, or `None` if disjoint.
    #[cfg(any(test, feature = "tiny-skia"))]
    #[inline]
    pub(crate) fn intersect(self, other: Self) -> Option<Self> {
        let x0 = self.x0.max(other.x0);
        let y0 = self.y0.max(other.y0);
        let x1 = self.x1.min(other.x1);
        let y1 = self.y1.min(other.y1);
        if x0 < x1 && y0 < y1 {
            Some(Self { x0, y0, x1, y1 })
        } else {
            None
        }
    }

    #[inline]
    pub(crate) const fn x0(self) -> u32 {
        self.x0
    }

    #[inline]
    pub(crate) const fn y0(self) -> u32 {
        self.y0
    }

    #[inline]
    pub(crate) const fn x1(self) -> u32 {
        self.x1
    }

    #[inline]
    pub(crate) const fn y1(self) -> u32 {
        self.y1
    }

    #[inline]
    pub(crate) const fn width(self) -> u32 {
        self.x1 - self.x0
    }

    #[inline]
    pub(crate) const fn height(self) -> u32 {
        self.y1 - self.y0
    }

    #[cfg(test)]
    #[inline]
    pub(crate) const fn x_range(self) -> Range<usize> {
        (self.x0 as usize)..(self.x1 as usize)
    }

    #[inline]
    pub(crate) const fn y_range(self) -> Range<usize> {
        (self.y0 as usize)..(self.y1 as usize)
    }

    #[cfg(test)]
    #[inline]
    pub(crate) const fn area(self) -> usize {
        (self.width() as usize).saturating_mul(self.height() as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::PixelRect;
    use iced::{Point, Rectangle, Size};

    #[test]
    fn pixel_rect_handles_nan_inf_f32_max_negative_offscreen_and_1px_boundaries() {
        // Zero canvas always returns None
        assert_eq!(PixelRect::from_f32_clamped(0.0, 0.0, 10.0, 10.0, 0, 100), None);
        assert_eq!(PixelRect::from_f32_clamped(0.0, 0.0, 10.0, 10.0, 100, 0), None);
        assert_eq!(PixelRect::from_signed_clamped(0, 0, 10, 10, 0, 100), None);

        // Zero or negative sizes always return None
        assert_eq!(PixelRect::from_f32_clamped(10.0, 10.0, 0.0, 10.0, 100, 100), None);
        assert_eq!(PixelRect::from_f32_clamped(10.0, 10.0, 10.0, -5.0, 100, 100), None);
        assert_eq!(PixelRect::from_signed_clamped(10, 10, 10, 20, 100, 100), None);
        assert_eq!(PixelRect::from_signed_clamped(20, 10, 10, 20, 100, 100), None);

        // NaN inputs always return None
        assert_eq!(PixelRect::from_f32_clamped(f32::NAN, 0.0, 10.0, 10.0, 100, 100), None);
        assert_eq!(PixelRect::from_f32_clamped(0.0, f32::NAN, 10.0, 10.0, 100, 100), None);
        assert_eq!(PixelRect::from_f32_clamped(0.0, 0.0, f32::NAN, 10.0, 100, 100), None);
        assert_eq!(PixelRect::from_f32_clamped(0.0, 0.0, 10.0, f32::NAN, 100, 100), None);
        assert_eq!(
            PixelRect::from_f32_clamped(f32::NEG_INFINITY, 0.0, f32::INFINITY, 10.0, 100, 100),
            None
        );

        // +-Infinity and f32::MAX clamp safely to canvas bounds without panicking
        assert_eq!(
            PixelRect::from_f32_clamped(f32::INFINITY, 0.0, 10.0, 10.0, 100, 100),
            None
        );
        assert_eq!(
            PixelRect::from_f32_clamped(f32::NEG_INFINITY, 0.0, 10.0, 10.0, 100, 100),
            None
        );
        let full = PixelRect::from_f32_clamped(0.0, 0.0, f32::INFINITY, f32::MAX, 100, 80)
            .expect("clamps to full canvas");
        assert_eq!((full.x0(), full.y0(), full.x1(), full.y1()), (0, 0, 100, 80));
        assert_eq!(full.width(), 100);
        assert_eq!(full.height(), 80);
        assert_eq!(full.area(), 8000);
        assert_eq!(full.x_range(), 0..100);
        assert_eq!(full.y_range(), 0..80);

        // Completely offscreen left, right, top, bottom return None
        assert_eq!(PixelRect::from_f32_clamped(-50.0, 10.0, 50.0, 20.0, 100, 100), None);
        assert_eq!(PixelRect::from_f32_clamped(100.0, 10.0, 50.0, 20.0, 100, 100), None);
        assert_eq!(PixelRect::from_f32_clamped(10.0, -50.0, 20.0, 50.0, 100, 100), None);
        assert_eq!(PixelRect::from_f32_clamped(10.0, 100.0, 20.0, 50.0, 100, 100), None);
        assert_eq!(PixelRect::from_signed_clamped(900, 0, 1100, 100, 800, 600), None);
        assert_eq!(PixelRect::from_signed_clamped(isize::MIN, isize::MIN, -1, -1, 800, 600), None);
        let wide = PixelRect::from_signed_clamped(isize::MIN, isize::MIN, isize::MAX, isize::MAX, 32, 16)
            .expect("clamps full signed span");
        assert_eq!((wide.x0(), wide.y0(), wide.x1(), wide.y1()), (0, 0, 32, 16));

        // Exact 1px boundary at each edge
        let top_left_1px = PixelRect::from_f32_clamped(-9.0, -9.0, 10.0, 10.0, 100, 100)
            .expect("1px overlap at (0,0)");
        assert_eq!((top_left_1px.x0(), top_left_1px.y0(), top_left_1px.x1(), top_left_1px.y1()), (0, 0, 1, 1));
        assert_eq!(top_left_1px.area(), 1);

        let bot_right_1px = PixelRect::from_f32_clamped(99.0, 99.0, 10.0, 10.0, 100, 100)
            .expect("1px overlap at (99,99)");
        assert_eq!((bot_right_1px.x0(), bot_right_1px.y0(), bot_right_1px.x1(), bot_right_1px.y1()), (99, 99, 100, 100));

        // Intersection (overlapping and disjoint)
        let a = PixelRect::from_signed_clamped(10, 10, 50, 50, 100, 100).unwrap();
        let b = PixelRect::from_signed_clamped(30, 20, 80, 40, 100, 100).unwrap();
        let c = PixelRect::from_signed_clamped(50, 50, 80, 80, 100, 100).unwrap();
        let inter = a.intersect(b).expect("overlap");
        assert_eq!((inter.x0(), inter.y0(), inter.x1(), inter.y1()), (30, 20, 50, 40));
        assert_eq!(a.intersect(c), None);

        // Scaled bounds
        let scaled = PixelRect::from_bounds_scaled(
            Rectangle::new(Point::new(10.0, 20.0), Size::new(15.0, 25.0)),
            2.0,
            100,
            100,
        )
        .expect("scaled rect");
        assert_eq!((scaled.x0(), scaled.y0(), scaled.x1(), scaled.y1()), (20, 40, 50, 90));
        assert_eq!(
            PixelRect::from_bounds_scaled(
                Rectangle::new(Point::new(10.0, 20.0), Size::new(15.0, 25.0)),
                f32::NAN,
                100,
                100,
            ),
            None
        );
    }
}
