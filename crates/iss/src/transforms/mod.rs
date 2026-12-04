//! Section 12 2D/3D CSS Transforms, perspective context, and CSS `zoom` compositing.

mod matrix;
mod raster;

pub(crate) use matrix::{perspective_ctx_for_container, pure_2d_translation, PerspectiveGuard};
pub(crate) use raster::{draw_subtree_with_transform, draw_subtree_with_zoom};

#[cfg(test)]
mod tests {
    use iced::Rectangle;
    use iss_core::ColdTransforms;
    use super::matrix::{compose_screen_matrix, PerspectiveCtx};
    #[cfg(feature = "tiny-skia")]
    use super::raster::TransformsScratch;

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
