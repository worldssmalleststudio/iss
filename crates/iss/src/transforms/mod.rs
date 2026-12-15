//! Section 12 2D/3D CSS Transforms, perspective context, and CSS `zoom` compositing.

pub(crate) mod matrix;
mod raster;

pub(crate) use matrix::{
    child_perspective_update, compose_local_matrix, inverse_map_cursor_and_viewport,
    perspective_ctx_for_container, perspective_matrix, pure_2d_translation, transformed_screen_aabb,
    Mat4, PerspectiveGuard,
};
pub(crate) use raster::{
    active_scene_3d_matrices, blit_scene_3d_planes, capture_and_push_plane_3d,
    draw_subtree_with_transform, draw_subtree_with_zoom, has_active_scene_3d, Scene3DFrame,
    Scene3DModelGuard, Scene3DRootGuard,
};
#[cfg(feature = "tiny-skia")]
pub(crate) use raster::CachedSkiaWarpEntry;

#[cfg(test)]
mod tests {
    use iced::Rectangle;
    use iss_core::style::ComputedEffects;
    use iss_core::values::TransformOp;
    use super::matrix::{compose_screen_matrix, PerspectiveCtx};

    fn effects_with(ops: &[TransformOp]) -> ComputedEffects {
        ComputedEffects {
            transforms: iss_core::storage::SmallCopyCow::from_vec(ops.to_vec()),
            ..ComputedEffects::default()
        }
    }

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
        let tr_id = ComputedEffects::default();
        let (m, d) = compose_screen_matrix(&tr_id, bounds, persp);
        assert!(!m.planar_homography().is_backface_at(cx, cy, d));

        // 2. 2D negative scale mirror flip (`-scale-x-100`) -> visible (matches Chromium!)
        let tr_flip_x = effects_with(&[TransformOp::Scale3d(-1.0, 1.0, 1.0)]);
        let (m, d) = compose_screen_matrix(&tr_flip_x, bounds, persp);
        assert!(d < 0.0);
        assert!(
            !m.planar_homography().is_backface_at(cx, cy, d),
            "-scale-x-100 must stay visible under backface-hidden"
        );

        // 3. Double negative scale (`-scale-100`) -> visible
        let tr_flip_xy = effects_with(&[TransformOp::Scale3d(-1.0, -1.0, 1.0)]);
        let (m, d) = compose_screen_matrix(&tr_flip_xy, bounds, persp);
        assert!(d > 0.0);
        assert!(!m.planar_homography().is_backface_at(cx, cy, d));

        // 4. 3D `rotate-y-180` -> backface (culled)
        let tr_ry = effects_with(&[TransformOp::Rotate3d(0.0, 1.0, 0.0, 180.0)]);
        let (m, d) = compose_screen_matrix(&tr_ry, bounds, persp);
        assert!(
            m.planar_homography().is_backface_at(cx, cy, d),
            "rotate-y-180 must be culled under backface-hidden"
        );

        // 5. Combined `-scale-x-100 rotate-y-180` -> backface (culled, matches Chromium!)
        let tr_both = effects_with(&[
            TransformOp::Scale3d(-1.0, 1.0, 1.0),
            TransformOp::Rotate3d(0.0, 1.0, 0.0, 180.0),
        ]);
        let (m, d) = compose_screen_matrix(&tr_both, bounds, persp);
        assert!(
            m.planar_homography().is_backface_at(cx, cy, d),
            "-scale-x-100 + rotate-y-180 must be culled under backface-hidden"
        );
    }

    #[cfg(feature = "tiny-skia")]
    #[test]
    fn offscreen_buffer_reuses_shared_scratch_zero_alloc_after_warmup() {
        let mut renderer = iced_tiny_skia::Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.0));
        let vp = Rectangle {
            x: 0.0,
            y: 0.0,
            width: 64.0,
            height: 64.0,
        };
        // Warmup
        let mut buf = crate::effects::OffscreenBuffer::capture_with_scale(
            &mut renderer,
            0.0,
            0.0,
            64.0,
            64.0,
            1.0,
            vp,
            |_, _| {},
        )
        .expect("offscreen buffer");
        let warm_ptr = buf
            .rasterize_bgra(|src| {
                assert_eq!(src.len(), 64 * 64 * 4);
                src.as_ptr() as usize
            })
            .expect("rasterize");

        // Repeated frames reuse the exact same thread-local scratch buffer (0 reallocations).
        for _ in 0..8 {
            let mut b = crate::effects::OffscreenBuffer::capture_with_scale(
                &mut renderer,
                0.0,
                0.0,
                64.0,
                64.0,
                1.0,
                vp,
                |_, _| {},
            )
            .expect("offscreen buffer");
            let ptr = b
                .rasterize_bgra(|src| {
                    assert_eq!(src.len(), 64 * 64 * 4);
                    src.as_ptr() as usize
                })
                .expect("rasterize");
            assert_eq!(ptr, warm_ptr);
        }
    }
}
