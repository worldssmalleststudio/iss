//! Real pixel regression tests for CSS `isolation: isolate` vs `isolation: auto` compositing.

#[cfg(feature = "tiny-skia")]
mod pixel_tests {
    use iced::advanced::layout::{Layout, Limits};
    use iced::advanced::renderer;
    use iced::advanced::widget::Tree;
    use iced::widget::Space;
    use iced::{mouse, Color, Element, Font, Pixels, Point, Rectangle, Size, Theme};
    use iced_graphics::Viewport;

    use crate::{box_tw, stack_tw};

    type TestElem = Element<'static, (), Theme, iced_tiny_skia::Renderer>;

    fn render_rgba(mut elem: TestElem, w: u32, h: u32) -> Vec<u8> {
        let viewport = Viewport::with_physical_size(Size::new(w, h), 1.0);
        let mut renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
        let mut tree = Tree::new(&elem);
        let limits = Limits::new(Size::ZERO, Size::new(w as f32, h as f32));
        let node = elem.as_widget_mut().layout(&mut tree, &renderer, &limits);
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
                    Space::new(),
                    tw!("absolute top-[16px] left-[12px] w-[48px] h-[48px] rounded-full bg-[#7c3aed]"),
                ),
                box_tw(
                    Space::new(),
                    tw!("absolute top-[16px] left-[44px] w-[48px] h-[48px] rounded-full bg-white mix-blend-difference"),
                ),
            ],
            inner_cls,
        )];

        if add_outer_blend_sibling {
            // Forces an outer active backdrop group even when inner wrapper is `isolate`,
            // testing nested isolation group compositing.
            outer_children.push(box_tw(
                Space::new(),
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

    #[test]
    fn pixel_regression_rotate_plus_mix_blend_difference_blends_without_panic() {
        // Former hard-panic combo (`005`): `-rotate-6` + `mix-blend-difference` on the same node
        // over a bright warm paper backdrop must blend to royal blue without panicking.
        let elem = stack_tw(
            [
                box_tw(Space::new(), tw!("absolute inset-0 bg-amber-100")),
                box_tw(
                    Space::new(),
                    tw!("absolute left-6 top-6 w-[100px] h-[44px] rounded-xl bg-amber-400 -rotate-6 mix-blend-difference"),
                ),
            ],
            tw!("relative w-[160px] h-[100px] overflow-hidden"),
        );
        let img = render_rgba(elem, 160, 100);
        let center = px(&img, 160, 74, 48);
        assert!(
            center[2] > 160 && center[0] < 60,
            "rotated amber-400 mix-blend-difference over amber-100 must blend to blue, got {center:?}"
        );
    }

    #[test]
    fn pixel_regression_z10_and_opacity_create_stacking_contexts() {
        // `absolute z-10` isolates inner `mix-blend-difference` from outer dark slate backdrop.
        let z10_elem = stack_tw(
            [
                box_tw(Space::new(), tw!("absolute inset-0 bg-slate-900")),
                box_tw(
                    box_tw(
                        Space::new(),
                        tw!("w-[80px] h-[40px] bg-amber-400 mix-blend-difference"),
                    ),
                    tw!("absolute left-5 top-5 w-[100px] h-[60px] p-2.5 bg-sky-500/20 z-10"),
                ),
            ],
            tw!("relative w-[140px] h-[100px]"),
        );
        let z10_img = render_rgba(z10_elem, 140, 100);
        let sample = px(&z10_img, 140, 60, 50);
        assert!(
            sample[0] > 230 && sample[1] > 140 && sample[2] < 80,
            "z-10 must isolate amber-400 mix-blend-difference to warm orange, got {sample:?}"
        );

        // `opacity-95` traps inner `z-50` sky box underneath sibling `z-10` rose box (`023` Card 5).
        let trap_elem = stack_tw(
            [
                box_tw(
                    box_tw(Space::new(), tw!("relative z-50 w-[80px] h-[40px] bg-sky-500")),
                    tw!("w-[90px] h-[60px] bg-amber-500 opacity-95 p-1"),
                ),
                box_tw(
                    Space::new(),
                    tw!("absolute left-6 top-3 z-10 w-[70px] h-[40px] bg-rose-600"),
                ),
            ],
            tw!("relative w-[120px] h-[80px] bg-zinc-950"),
        );
        let trap_img = render_rgba(trap_elem, 120, 80);
        let overlap = px(&trap_img, 120, 45, 25);
        assert!(
            overlap[0] > 180 && overlap[2] < 120,
            "sibling z-10 rose box must paint OVER z-50 trapped inside opacity-95, got {overlap:?}"
        );
    }

    #[test]
    fn pixel_regression_static_overflow_hidden_abs_escape_and_rounded_clip_corners() {
        // Former hard `tiny-skia` panic (`022` Panel 4): `absolute right-2 bottom-2` nested inside
        // a `position: static` `overflow-hidden` box must NOT panic and must anchor unclipped to
        // the outer `relative` card.
        let elem = stack_tw(
            [crate::col_tw(
                [box_tw(
                    crate::col_tw(
                        [box_tw(
                            Space::new(),
                            tw!("absolute right-2 bottom-2 w-[36px] h-[20px] rounded bg-sky-500"),
                        )],
                        tw!("w-full gap-1"),
                    ),
                    tw!("w-[80px] h-[50px] overflow-hidden bg-zinc-950 border border-amber-400"),
                )],
                tw!("w-full h-full"),
            )],
            tw!("relative w-[140px] h-[100px] bg-zinc-900 p-2"),
        );
        let img = render_rgba(elem, 140, 100);
        // Bottom-right corner of outer relative card: x=140-8-18=114, y=100-8-10=82 (outside 80x50 static box).
        let badge = px(&img, 140, 114, 82);
        assert!(
            badge[2] > 200 && badge[0] < 50,
            "escaped absolute badge must paint unclipped at bottom-right of relative card, got {badge:?}"
        );

        // `022` Panel 1: negatively-margined grandchild must be clipped cleanly to rounded-3xl corners.
        let rounded = box_tw(
            box_tw(
                box_tw(Space::new(), tw!("w-[120px] h-[90px] -ml-5 -mt-5 bg-sky-500")),
                tw!("w-full h-full bg-zinc-800"),
            ),
            tw!("w-[100px] h-[80px] rounded-3xl overflow-hidden bg-zinc-950 p-4"),
        );
        let r_img = render_rgba(rounded, 100, 80);
        let corner = px(&r_img, 100, 2, 2);
        assert!(
            corner[2] < 30,
            "rounded-3xl overflow-hidden must clip negatively-margined grandchild at (2,2), got {corner:?}"
        );
    }

    #[test]
    fn pixel_regression_opacity_preserves_overflowing_badge_and_url_tile_zero_bleed() {
        // `023` Card 2: overflowing badge on `opacity-65` must NOT be guillotined at parent border box.
        let op_elem = stack_tw(
            [stack_tw(
                [box_tw(
                    Space::new(),
                    tw!("absolute -top-3 -right-3 w-[28px] h-[18px] rounded bg-rose-600"),
                )],
                tw!("relative left-8 top-8 w-[64px] h-[44px] bg-amber-500 opacity-65"),
            )],
            tw!("relative w-[140px] h-[100px] bg-zinc-950"),
        );
        let op_img = render_rgba(op_elem, 140, 100);
        // Sample inside the protruding top-right badge outside the parent border box (x=100, y=26).
        let badge = px(&op_img, 140, 100, 26);
        assert!(
            badge[0] > 90 && badge[0] < 210 && badge[2] < 90,
            "overflowing badge on opacity-65 must paint at ~65% alpha outside border box, got {badge:?}"
        );

        // `017` URL tile: `bg-[url(...)] bg-repeat rounded-2xl` must NOT bleed outside card bounds on tiny-skia.
        let tile_svg = "w-[80px] h-[80px] rounded-2xl border-2 border-zinc-700 bg-amber-400 bg-repeat bg-size-[20px_20px] bg-blend-multiply bg-[url(data:image/svg+xml,%3Csvg%20xmlns=%27http://www.w3.org/2000/svg%27%20width=%2720%27%20height=%2720%27%3E%3Crect%20width=%2720%27%20height=%2720%27%20fill=%27%23ef4444%27/%3E%3C/svg%3E)]";
        let tile_style = iss_core::parse_classes(tile_svg).expect("valid tile classes");
        let tile_elem = box_tw(
            box_tw(Space::new(), tile_style),
            tw!("w-[120px] h-[120px] p-5 bg-zinc-950"),
        );
        let tile_img = render_rgba(tile_elem, 120, 120);
        // Outside the 80x80 card (at x=10, y=60) MUST remain pure zinc-950 (zero tile bleed!).
        let outside = px(&tile_img, 120, 10, 60);
        assert!(
            outside[0] < 25 && outside[1] < 25 && outside[2] < 25,
            "tiny-skia URL tile must NOT bleed outside card bounds at (10,60), got {outside:?}"
        );
        // Outside rounded-2xl corner of card (at x=21, y=21) MUST remain dark (rounded corners clipped!).
        let corner = px(&tile_img, 120, 21, 21);
        assert!(
            corner[0] < 40,
            "rounded-2xl URL tile must clip square corners at (21,21), got {corner:?}"
        );
    }
}
