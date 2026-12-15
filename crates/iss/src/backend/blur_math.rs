//! Unified Gaussian blur schedule shared identically by `wgpu` and `tiny-skia`.
//!
//! Computes:
//! 1. `3 * sigma` expanded backdrop capture clamped strictly to the backdrop-root surface
//!    (never pre-cropped at the element border box).
//! 2. Identical power-of-two downscale thresholds (`1`, `2`, `4`, `8`).
//! 3. Exact 1D box-filter variance compensation `var_box = (ds^2 - 1) / 12` so downscaled
//!    blurs preserve the exact Gaussian variance of full-resolution blurs with `stride = 1.0`.

/// Identical blur schedule executed by both `wgpu` and `tiny-skia`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlurSchedule {
    /// Expanded capture rectangle in physical pixels inside the backdrop-root surface `[ex0, ey0, ew, eh]`.
    pub capture_rect: [u32; 4],
    /// Crop UV `[u0, v0, u1, v1]` inside the blurred expanded region corresponding to `border_box_phys`.
    pub crop_uv: [f32; 4],
    /// Downscale factor (`1`, `2`, `4`, or `8`), identical across `wgpu` and `tiny-skia`.
    pub downscale: u32,
    /// Downscaled width in pixels.
    pub ds_width: u32,
    /// Downscaled height in pixels.
    pub ds_height: u32,
    /// Box-variance-compensated residual Gaussian sigma in downscaled pixel space.
    pub sigma_ds: f32,
    /// Exact integer tap radius `ceil(3.0 * sigma_ds)` (always `stride = 1.0`, zero tap-skipping).
    pub radius_ds: u32,
}

impl BlurSchedule {
    /// Computes an expanded backdrop blur schedule from `border_box_phys = [bx0, by0, bw, bh]`
    /// inside `surface_phys = [surf_w, surf_h]` for Gaussian standard deviation `sigma_phys`.
    #[cfg(any(test, feature = "wgpu", feature = "tiny-skia"))]
    pub fn compute(
        border_box_phys: [u32; 4],
        surface_phys: [u32; 2],
        sigma_phys: f32,
    ) -> Self {
        let [bx0, by0, bw, bh] = border_box_phys;
        let [sw, sh] = surface_phys;
        let sigma = if sigma_phys.is_finite() {
            sigma_phys.max(0.0)
        } else {
            0.0
        };

        // 1. Expand capture by 3 * sigma on all 4 sides, clamped ONLY to backdrop-root bounds.
        let pad = (3.0 * sigma).ceil() as u32;
        let ex0 = bx0.saturating_sub(pad);
        let ey0 = by0.saturating_sub(pad);
        let ex1 = bx0.saturating_add(bw).saturating_add(pad).min(sw);
        let ey1 = by0.saturating_add(bh).saturating_add(pad).min(sh);
        let ew = ex1.saturating_sub(ex0).max(1);
        let eh = ey1.saturating_sub(ey0).max(1);

        let crop_uv = [
            (bx0.saturating_sub(ex0)) as f32 / ew as f32,
            (by0.saturating_sub(ey0)) as f32 / eh as f32,
            (bx0.saturating_sub(ex0).saturating_add(bw).min(ew)) as f32 / ew as f32,
            (by0.saturating_sub(ey0).saturating_add(bh).min(eh)) as f32 / eh as f32,
        ];

        Self::from_region([ex0, ey0, ew, eh], crop_uv, sigma)
    }

    /// Computes a blur schedule for an already-sized element/region `(rw, rh)` without backdrop expansion.
    pub fn compute_region(rw: u32, rh: u32, sigma_phys: f32) -> Self {
        let sigma = if sigma_phys.is_finite() {
            sigma_phys.max(0.0)
        } else {
            0.0
        };
        Self::from_region([0, 0, rw.max(1), rh.max(1)], [0.0, 0.0, 1.0, 1.0], sigma)
    }

    fn from_region(capture_rect: [u32; 4], crop_uv: [f32; 4], sigma_phys: f32) -> Self {
        let ew = capture_rect[2].max(1);
        let eh = capture_rect[3].max(1);

        // 2. Unified downscale factor across both backends (zero stride-skipping aliasing).
        let ds: u32 = if sigma_phys >= 32.0 && ew >= 32 && eh >= 32 {
            8
        } else if sigma_phys >= 12.0 && ew >= 16 && eh >= 16 {
            4
        } else if sigma_phys >= 4.0 && ew >= 8 && eh >= 8 {
            2
        } else {
            1
        };

        // 3. Exact box-filter variance compensation:
        //    1D ds-tap box filter variance = (ds^2 - 1) / 12.0.
        let ds_f = ds as f32;
        let var_box = (ds_f * ds_f - 1.0) / 12.0;
        let var_res = (sigma_phys * sigma_phys - var_box).max(0.0);
        let sigma_ds = (var_res.sqrt() / ds_f).max(0.15);
        let radius_ds = (sigma_ds * 3.0).ceil().clamp(1.0, 64.0) as u32;

        Self {
            capture_rect,
            crop_uv,
            downscale: ds,
            ds_width: ew.div_ceil(ds).max(1),
            ds_height: eh.div_ceil(ds).max(1),
            sigma_ds,
            radius_ds,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_schedule_expands_by_3_sigma_and_clamps_only_to_root() {
        // 100x80 box at (50, 40) inside 400x300 surface with sigma = 6px -> pad = 18px
        let s = BlurSchedule::compute([50, 40, 100, 80], [400, 300], 6.0);
        assert_eq!(s.capture_rect, [32, 22, 136, 116]);
        assert_eq!(s.downscale, 2);
        assert_eq!(s.ds_width, 68);
        assert_eq!(s.ds_height, 58);
        assert!((s.crop_uv[0] - 18.0 / 136.0).abs() < 1e-5);
        assert!((s.crop_uv[1] - 18.0 / 116.0).abs() < 1e-5);
        assert!((s.crop_uv[2] - 118.0 / 136.0).abs() < 1e-5);
        assert!((s.crop_uv[3] - 98.0 / 116.0).abs() < 1e-5);
        // Box variance compensation for ds=2: var_box = 0.25, var_res = 35.75 -> sigma_ds ~ 2.98956
        let expected_sigma_ds = (36.0_f32 - 0.25).sqrt() / 2.0;
        assert!((s.sigma_ds - expected_sigma_ds).abs() < 1e-4);
        assert_eq!(s.radius_ds, (expected_sigma_ds * 3.0).ceil() as u32);
    }

    #[test]
    fn blur_schedule_clamps_to_surface_edges_and_scales_downscale_cleanly() {
        // Near top-left corner (4, 4), sigma = 12px -> pad = 36px -> clamped to 0
        let s = BlurSchedule::compute([4, 4, 80, 60], [200, 150], 12.0);
        assert_eq!(s.capture_rect, [0, 0, 120, 100]);
        assert_eq!(s.downscale, 4);
        assert_eq!(s.ds_width, 30);
        assert_eq!(s.ds_height, 25);

        // Large sigma = 36px -> ds = 8
        let big = BlurSchedule::compute([100, 100, 120, 120], [500, 500], 36.0);
        assert_eq!(big.downscale, 8);
        assert!(big.radius_ds <= 64);

        // Tiny sigma = 2px -> ds = 1, zero box variance subtraction
        let small = BlurSchedule::compute([20, 20, 40, 40], [100, 100], 2.0);
        assert_eq!(small.downscale, 1);
        assert!((small.sigma_ds - 2.0).abs() < 1e-5);
        assert_eq!(small.radius_ds, 6);
    }
}
