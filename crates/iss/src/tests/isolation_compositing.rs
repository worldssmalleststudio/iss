//! Real pixel regression tests for CSS `isolation: isolate` vs `isolation: auto` compositing.

#[cfg(feature = "tiny-skia")]
mod pixel_tests {
    use iced::advanced::layout::{Layout, Limits};
    use iced::advanced::renderer;
    use iced::advanced::widget::Tree;
    use iced::widget::Space;
    use iced::{mouse, Color, Element, Font, Pixels, Point, Rectangle, Size, Theme};
    use iced_graphics::Viewport;

    use crate::{box_tw, stack_tw, tw};

    type TestElem = Element<'static, (), Theme, iced_tiny_skia::Renderer>;

    fn render_rgba(elem: TestElem, w: u32, h: u32) -> Vec<u8> {
        let viewport = Viewport::with_physical_size(Size::new(w, h), 1.0);
        let mut renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
        let mut tree = Tree::new(&elem);
        let limits = Limits::new(Size::ZERO, Size::new(w as f32, h as f32));
        let node = elem.as_widget().layout(&mut tree, &renderer, &limits);
        let vp_rect = Rectangle::new(Point::ORIGIN, Size::new(w as f32, h as f32));
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &Theme::Dark,
            &renderer::Style::default(),
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &vp_rect,
        );
        let mut pixmap = tiny_skia::Pixmap::new(w, h).expect("pixmap");
        let mut clip_mask = tiny_skia::Mask::new(w, h).expect("clip mask");
        renderer.draw(
            &mut pixmap.as_mut(),
            &mut clip_mask,
            &viewport,
            &[Rectangle::with_size(viewport.logical_size())],
            Color::BLACK,
            &[] as &[&str],
        );
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for px in pixmap.data().chunks_exact(4) {
            let [b, g, r, a] = [px[0], px[1], px[2], px[3]];
            if a == 0 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            } else if a == 255 {
                rgba.extend_from_slice(&[r, g, b, 255]);
            } else {
                let af = f32::from(a) / 255.0;
                rgba.extend_from_slice(&[
                    (f32::from(r) / af).round().min(255.0) as u8,
                    (f32::from(g) / af).round().min(255.0) as u8,
                    (f32::from(b) / af).round().min(255.0) as u8,
                    a,
                ]);
            }
        }
        rgba
    }

    fn px(rgba: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    }

    fn build_isolation_scene(isolated: bool, add_outer_blend_sibling: bool) -> TestElem {
        // Bright cyan backdrop (#22d3ee -> RGB ~34, 211, 238).
        // Inside is a wrapper (`isolate` vs `isolation-auto`) holding:
        // - Left circle: solid violet (#7c3aed) at x=12..60, y=16..64
        // - Right circle: solid white (#ffffff) with `mix-blend-difference` at x=44..92, y=16..64
        // Overlap between the two circles is around x=52, y=40.
        // Right-only region (white circle over outer cyan backdrop) is around x=76, y=40.
        let inner_cls = if isolated {
            tw!("absolute inset-0 isolate")
        } else {
            tw!("absolute inset-0 isolation-auto")
        };

        let mut outer_children: Vec<TestElem> = vec![stack_tw(
            [
                box_tw(
                    Space::new(0.0, 0.0),
                    tw!("absolute top-[16px] left-[12px] w-[48px] h-[48px] rounded-full bg-[#7c3aed]"),
                ),
                box_tw(
                    Space::new(0.0, 0.0),
                    tw!("absolute top-[16px] left-[44px] w-[48px] h-[48px] rounded-full bg-white mix-blend-difference"),
                ),
            ],
            inner_cls,
        )];

        if add_outer_blend_sibling {
            // Forces an outer active backdrop group even when inner wrapper is `isolate`,
            // testing nested isolation group compositing.
            outer_children.push(box_tw(
                Space::new(0.0, 0.0),
                tw!("absolute top-[2px] left-[2px] w-[6px] h-[6px] bg-white mix-blend-screen"),
            ));
        }

        stack_tw(
            outer_children,
            tw!("w-[120px] h-[80px] bg-[#22d3ee]"),
        )
    }

    #[test]
    fn pixel_regression_isolate_vs_isolation_auto_mix_blend_boundary() {
        let auto_img = render_rgba(build_isolation_scene(false, false), 120, 80);
        let iso_img = render_rgba(build_isolation_scene(true, false), 120, 80);

        // At (76, 40): inside the white `mix-blend-difference` circle, OUTSIDE the violet circle,
        // directly over the bright cyan (#22d3ee = 34, 211, 238) outer backdrop.
        let auto_over_backdrop = px(&auto_img, 120, 76, 40);
        let iso_over_backdrop = px(&iso_img, 120, 76, 40);

        // Under `isolation-auto`, white (#fff) difference-blends with cyan (34, 211, 238) ->
        // (~221, ~44, ~17) = vivid red-orange!
        assert!(
            auto_over_backdrop[0] > 190 && auto_over_backdrop[1] < 80 && auto_over_backdrop[2] < 60,
            "isolation-auto should blend white mix-blend-difference against outer cyan backdrop (expected red-orange, got {auto_over_backdrop:?})"
        );

        // Under `isolate`, the white circle is isolated from the outer cyan backdrop so it stays
        // pure white (~255, ~255, ~255)!
        assert!(
            iso_over_backdrop[0] > 245 && iso_over_backdrop[1] > 245 && iso_over_backdrop[2] > 245,
            "isolate should prevent white mix-blend-difference from blending with outer backdrop (expected pure white, got {iso_over_backdrop:?})"
        );

        // At (52, 40): inside BOTH the violet (#7c3aed = 124, 58, 237) and white circles.
        // Both `isolation-auto` and `isolate` must blend the two siblings -> (~131, ~197, ~18) lime!
        let auto_overlap = px(&auto_img, 120, 52, 40);
        let iso_overlap = px(&iso_img, 120, 52, 40);
        for (label, c) in [("isolation-auto", auto_overlap), ("isolate", iso_overlap)] {
            assert!(
                c[1] > 170 && c[2] < 50,
                "{label} sibling overlap should blend white over violet to lime-green, got {c:?}"
            );
        }
    }

    #[test]
    fn pixel_regression_nested_isolate_inside_active_outer_backdrop() {
        let auto_img = render_rgba(build_isolation_scene(false, true), 120, 80);
        let iso_img = render_rgba(build_isolation_scene(true, true), 120, 80);

        let auto_over_backdrop = px(&auto_img, 120, 76, 40);
        let iso_over_backdrop = px(&iso_img, 120, 76, 40);

        assert!(
            auto_over_backdrop[0] > 190 && auto_over_backdrop[1] < 80 && auto_over_backdrop[2] < 60,
            "nested isolation-auto expected red-orange over cyan backdrop, got {auto_over_backdrop:?}"
        );
        assert!(
            iso_over_backdrop[0] > 245 && iso_over_backdrop[1] > 245 && iso_over_backdrop[2] > 245,
            "nested isolate inside active outer backdrop must still isolate to pure white, got {iso_over_backdrop:?}"
        );
    }
}
