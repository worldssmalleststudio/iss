//! Regression tests for `Button::tw` alignment/padding consistency, `IssSvg` sizing inside
//! fixed-size buttons/boxes, `Container::tw` hover padding consistency, `button_tw` shrink-height
//! alignment, and `col_tw` + `Button::tw` vertical height calculation (zero bottom clipping).

#[cfg(feature = "tiny-skia")]
mod layout_and_pixel_tests {
    use std::sync::Arc;

    use iced::advanced::layout::{self, Layout};
    use iced::advanced::renderer;
    use iced::advanced::widget::tree::Tree;
    use iced::widget::{button, container, text, text_input, Space};
    use iced::{mouse, Color, Element, Length, Pixels, Point, Rectangle, Size};
    use iced_tiny_skia::Renderer as SkiaRenderer;

    use crate::*;

    #[derive(Clone)]
    enum Msg {
        Click,
    }

    fn layout_tree<M: 'static>(
        elem: &mut Element<'_, M, iced::Theme, SkiaRenderer>,
        viewport: Size,
    ) -> layout::Node {
        let renderer = SkiaRenderer::new(iced::Font::DEFAULT, Pixels(16.0));
        let mut tree = Tree::new(&*elem);
        let limits = layout::Limits::new(Size::ZERO, viewport);
        elem.as_widget_mut().layout(&mut tree, &renderer, &limits)
    }

    /// Recursively collects leaf layout bounds (nodes with no children) in absolute coordinates.
    fn collect_leaf_bounds(layout: Layout<'_>, out: &mut Vec<Rectangle>) {
        let mut children = layout.children().peekable();
        if children.peek().is_none() {
            out.push(layout.bounds());
        } else {
            for child in children {
                collect_leaf_bounds(child, out);
            }
        }
    }

    /// Walks down single-child wrapper chains (`IssSelectorBox` -> `IssBox` -> surface -> button)
    /// to return `(outer_bounds, leaf_bounds)`.
    fn outer_and_leaf_bounds(node: &layout::Node) -> (Rectangle, Rectangle) {
        let root = Layout::new(node);
        let mut leaves = Vec::new();
        collect_leaf_bounds(root, &mut leaves);
        assert_eq!(
            leaves.len(),
            1,
            "expected a single leaf content node, found {:?}",
            leaves
        );
        (root.bounds(), leaves[0])
    }

    #[test]
    fn button_tw_centers_content_and_has_identical_padding_with_or_without_hover_and_theme() {
        let viewport = Size::new(400.0, 200.0);

        // 1. Fixed-width button WITH `hover:` vs WITHOUT `hover:` vs WITH `@theme` + `cursor-pointer`
        let mut btn_plain: Element<'_, Msg, iced::Theme, SkiaRenderer> =
            button(text("A").tw(tw!("text-[12px]")))
                .on_press(Msg::Click)
                .tw(tw!(
                    "w-[120px] py-2 flex items-center justify-center bg-white/7"
                ));

        let mut btn_hover: Element<'_, Msg, iced::Theme, SkiaRenderer> =
            button(text("A").tw(tw!("text-[12px]")))
                .on_press(Msg::Click)
                .tw(tw!(
                    "w-[120px] py-2 flex items-center justify-center bg-white/7 hover:bg-white/12"
                ));

        let theme = Arc::new(IssTheme::new().color("accent", palette::VIOLET_600));
        let mut btn_themed: Element<'_, Msg, iced::Theme, SkiaRenderer> = theme_provider(
            theme,
            button(text("A").tw(tw!("text-[12px]")))
                .on_press(Msg::Click)
                .tw(tw!(
                    "w-[120px] py-2 rounded-[10px] bg-(--color-accent) flex items-center justify-center cursor-pointer"
                )),
        );

        let n_plain = layout_tree(&mut btn_plain, viewport);
        let n_hover = layout_tree(&mut btn_hover, viewport);
        let n_themed = layout_tree(&mut btn_themed, viewport);

        let (b_plain, c_plain) = outer_and_leaf_bounds(&n_plain);
        let (b_hover, c_hover) = outer_and_leaf_bounds(&n_hover);
        let (b_themed, c_themed) = outer_and_leaf_bounds(&n_themed);

        // All three buttons MUST have identical outer bounds and child layout rects.
        assert_eq!(b_plain, b_hover, "hover: must not change button bounds");
        assert_eq!(c_plain, c_hover, "hover: must not change child rect/padding");
        assert_eq!(
            b_plain, b_themed,
            "@theme + cursor-pointer must not change button bounds"
        );
        assert_eq!(
            c_plain, c_themed,
            "@theme + cursor-pointer must not change child rect/padding"
        );

        // Width is 120px, height is child_h + 16px (`py-2` = 8 top + 8 bottom).
        assert!((b_plain.width - 120.0).abs() < 0.5, "got {:?}", b_plain);
        assert!(
            (b_plain.height - (c_plain.height + 16.0)).abs() < 0.5,
            "expected height = child_h + 16 (py-2), got btn={:?} child={:?}",
            b_plain,
            c_plain
        );

        // Child MUST be centered horizontally inside 120px and vertically at y = 8px!
        let expected_x = ((120.0 - c_plain.width) * 0.5).round();
        assert!(
            (c_plain.x - expected_x).abs() <= 1.0,
            "expected child centered at x≈{expected_x}, got {:?}",
            c_plain
        );
        assert!(
            c_plain.x > 20.0,
            "child must NOT be left-aligned against x=0, got {:?}",
            c_plain
        );
        assert!(
            (c_plain.y - 8.0).abs() < 0.5,
            "expected child top padding y=8.0, got {:?}",
            c_plain
        );

        // 2. Flex-row swatch pills (exact native-demo `Lavender` vs `Terracotta` vs `Emerald` repro)
        let theme2 = Arc::new(IssTheme::new().color("accent", palette::VIOLET_600));
        let mut swatch_row: Element<'_, Msg, iced::Theme, SkiaRenderer> = theme_provider(
            theme2,
            row_tw(
                [
                    button(text("Lavender").tw(tw!("text-[12px] font-semibold text-white")))
                        .on_press(Msg::Click)
                        .tw(tw!(
                            "flex-1 py-2 rounded-[10px] bg-(--color-accent) flex items-center justify-center cursor-pointer"
                        )),
                    button(text("Terracotta").tw(tw!("text-[12px] font-medium text-white/70")))
                        .on_press(Msg::Click)
                        .tw(tw!(
                            "flex-1 py-2 rounded-[10px] bg-white/7 hover:bg-white/12 flex items-center justify-center cursor-pointer"
                        )),
                    button(text("Emerald").tw(tw!("text-[12px] font-medium text-white/70")))
                        .on_press(Msg::Click)
                        .tw(tw!(
                            "flex-1 py-2 rounded-[10px] bg-white/7 hover:bg-white/12 flex items-center justify-center cursor-pointer"
                        )),
                ],
                tw!("w-[380px] gap-2"),
            ),
        );
        let n_row = layout_tree(&mut swatch_row, Size::new(400.0, 200.0));
        let row_layout = Layout::new(&n_row);
        // `row_tw` -> container -> `IssFlex` -> 3 buttons
        let flex_layout = row_layout.children().next().unwrap();
        let btn_layouts: Vec<Layout<'_>> = flex_layout.children().collect();
        assert_eq!(btn_layouts.len(), 3);

        for (idx, bl) in btn_layouts.iter().enumerate() {
            let bb = bl.bounds();
            let mut leaves = Vec::new();
            collect_leaf_bounds(*bl, &mut leaves);
            assert_eq!(leaves.len(), 1);
            let cb = leaves[0];
            let rel_x = cb.x - bb.x;
            let rel_y = cb.y - bb.y;
            let expected_rel_x = ((bb.width - cb.width) * 0.5).round();
            assert!(
                (rel_x - expected_rel_x).abs() <= 1.0,
                "swatch[{idx}] text not centered horizontally: rel_x={rel_x} expected={expected_rel_x} btn={bb:?} child={cb:?}"
            );
            assert!(
                (rel_y - 8.0).abs() <= 0.5,
                "swatch[{idx}] text top padding mismatch: rel_y={rel_y} btn={bb:?} child={cb:?}"
            );
        }

        // 3. `justify-end` / `items-end` / `text-center` / `flex-col` alignment variants
        let mut btn_end: Element<'_, Msg, iced::Theme, SkiaRenderer> = button(Space::new().width(20).height(10))
            .on_press(Msg::Click)
            .tw(tw!("w-[100px] h-[50px] p-2 flex items-end justify-end"));
        let n_end = layout_tree(&mut btn_end, viewport);
        let (b_end, c_end) = outer_and_leaf_bounds(&n_end);
        assert_eq!(b_end.size(), Size::new(100.0, 50.0));
        assert_eq!(c_end, Rectangle::new(Point::new(72.0, 32.0), Size::new(20.0, 10.0)));

        let mut btn_text_center: Element<'_, Msg, iced::Theme, SkiaRenderer> =
            button(Space::new().width(20).height(10))
                .on_press(Msg::Click)
                .tw(tw!("w-[100px] h-[40px] text-center"));
        let n_tc = layout_tree(&mut btn_text_center, viewport);
        let (_, c_tc) = outer_and_leaf_bounds(&n_tc);
        assert_eq!(c_tc, Rectangle::new(Point::new(40.0, 0.0), Size::new(20.0, 10.0)));

        let mut btn_col: Element<'_, Msg, iced::Theme, SkiaRenderer> = button(Space::new().width(20).height(10))
            .on_press(Msg::Click)
            .tw(tw!("w-[100px] h-[50px] flex flex-col items-center justify-end"));
        let n_col = layout_tree(&mut btn_col, viewport);
        let (_, c_col) = outer_and_leaf_bounds(&n_col);
        assert_eq!(c_col, Rectangle::new(Point::new(40.0, 40.0), Size::new(20.0, 10.0)));
    }

    #[test]
    fn svg_tw_inside_fixed_button_stays_exact_size_and_centered_without_overflow() {
        let skip_icon = || {
            SvgScene::new(24.0, 24.0)
                .line_cap(SvgLineCap::Round)
                .line_join(SvgLineJoin::Round)
                .path("M19 20L9 12l10-8v16z")
                .line(5.0, 19.0, 5.0, 5.0)
        };
        let play_icon = || SvgScene::new(24.0, 24.0).path("M8 5.14v14l11-7-11-7z");

        // 1. Exact native-demo skip button: 16x16 SVG inside 40x40 (`w-10 h-10`) circular button
        let mut skip_btn: Element<'_, Msg, iced::Theme, SkiaRenderer> = button(svg_tw(
            skip_icon(),
            tw!("w-[16px] h-[16px] fill-none stroke-white/80 stroke-[1.8]"),
        ))
        .on_press(Msg::Click)
        .tw(tw!(
            "w-10 h-10 rounded-full bg-white/8 hover:bg-white/16 active:scale-95 flex items-center justify-center cursor-pointer"
        ));

        let n_skip = layout_tree(&mut skip_btn, Size::new(200.0, 200.0));
        let (b_skip, svg_skip) = outer_and_leaf_bounds(&n_skip);
        assert_eq!(b_skip, Rectangle::new(Point::ORIGIN, Size::new(40.0, 40.0)));
        assert_eq!(
            svg_skip,
            Rectangle::new(Point::new(12.0, 12.0), Size::new(16.0, 16.0)),
            "16x16 SVG must be strictly 16x16 centered at (12, 12) inside 40x40 button"
        );

        // 2. Exact native-demo play button: 18x18 SVG inside 48x48 (`w-12 h-12`) circular button
        let theme = Arc::new(
            IssTheme::new()
                .color("accent", palette::VIOLET_600)
                .color("accent-hover", palette::VIOLET_500),
        );
        let mut play_btn: Element<'_, Msg, iced::Theme, SkiaRenderer> = theme_provider(
            theme,
            button(svg_tw(play_icon(), tw!("w-[18px] h-[18px] fill-white")))
                .on_press(Msg::Click)
                .tw(tw!(
                    "w-12 h-12 rounded-full bg-(--color-accent) hover:bg-(--color-accent-hover) active:scale-95 flex items-center justify-center shadow-lg cursor-pointer"
                )),
        );
        let n_play = layout_tree(&mut play_btn, Size::new(200.0, 200.0));
        let (b_play, svg_play) = outer_and_leaf_bounds(&n_play);
        assert_eq!(b_play, Rectangle::new(Point::ORIGIN, Size::new(48.0, 48.0)));
        assert_eq!(
            svg_play,
            Rectangle::new(Point::new(15.0, 15.0), Size::new(18.0, 18.0)),
            "18x18 SVG must be strictly 18x18 centered at (15, 15) inside 48x48 button"
        );

        // 3. Even WITHOUT `flex items-center justify-center`, explicit `w-[16px] h-[16px]`
        //    SVG inside `w-10 h-10` button or `box_tw` must NOT stretch to 40x40!
        let mut plain_btn: Element<'_, Msg, iced::Theme, SkiaRenderer> =
            button(svg_tw(skip_icon(), tw!("w-[16px] h-[16px] fill-white")))
                .on_press(Msg::Click)
                .tw(tw!("w-10 h-10 bg-zinc-800"));
        let (_, svg_plain) = outer_and_leaf_bounds(&layout_tree(&mut plain_btn, Size::new(200.0, 200.0)));
        assert_eq!(svg_plain.size(), Size::new(16.0, 16.0));

        let mut plain_box: Element<'_, Msg, iced::Theme, SkiaRenderer> = box_tw(
            svg_tw(skip_icon(), tw!("w-[16px] h-[16px] fill-white")),
            tw!("w-10 h-10 bg-zinc-800 shadow-lg"),
        );
        let (_, svg_box) = outer_and_leaf_bounds(&layout_tree(&mut plain_box, Size::new(200.0, 200.0)));
        assert_eq!(svg_box.size(), Size::new(16.0, 16.0));

        // 4. `w-full h-full` SVG still fills its parent container cleanly (waveform case)
        let mut full_svg: Element<'_, Msg, iced::Theme, SkiaRenderer> = box_tw(
            svg_tw(play_icon(), tw!("w-full h-full fill-white")),
            tw!("w-[200px] h-[40px]"),
        );
        let (_, svg_full) = outer_and_leaf_bounds(&layout_tree(&mut full_svg, Size::new(300.0, 200.0)));
        assert_eq!(svg_full.size(), Size::new(200.0, 40.0));

        // 5. Pixel check: render solid white 16x16 square SVG inside 40x40 violet circle button.
        //    Center (20, 20) MUST be white, while (6, 20) inside circle ring (outside 12..28)
        //    MUST be pure violet with ZERO white SVG overflow!
        let sq_icon = SvgScene::new(24.0, 24.0).rect(0.0, 0.0, 24.0, 24.0);
        let mut pix_btn: Element<'_, Msg, iced::Theme, SkiaRenderer> =
            button(svg_tw(sq_icon, tw!("w-[16px] h-[16px] fill-white")))
                .on_press(Msg::Click)
                .tw(tw!(
                    "w-10 h-10 rounded-full bg-violet-600 flex items-center justify-center cursor-pointer"
                ));

        let mut renderer = SkiaRenderer::new(iced::Font::DEFAULT, Pixels(16.0));
        let mut tree = Tree::new(&pix_btn);
        let viewport = Rectangle::with_size(Size::new(40.0, 40.0));
        let node = pix_btn.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(Size::ZERO, viewport.size()),
        );
        let mut clipboard = iced::advanced::clipboard::Null;
        let mut messages = Vec::new();
        let mut shell = iced::advanced::Shell::new(&mut messages);
        pix_btn.as_widget_mut().update(
            &mut tree,
            &iced::Event::Window(iced::window::Event::RedrawRequested(
                iced::time::Instant::now(),
            )),
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &renderer,
            &mut clipboard,
            &mut shell,
            &viewport,
        );
        pix_btn.as_widget().draw(
            &tree,
            &mut renderer,
            &iced::Theme::Dark,
            &renderer::Style {
                text_color: Color::WHITE,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &viewport,
        );
        let mut pixels = vec![0u8; 40 * 40 * 4];
        let mut pixmap =
            tiny_skia::PixmapMut::from_bytes(&mut pixels, 40, 40).expect("pixmap");
        let mut clip_mask = tiny_skia::Mask::new(40, 40).expect("mask");
        renderer.draw(
            &mut pixmap,
            &mut clip_mask,
            &iced_graphics::Viewport::with_physical_size(Size::new(40, 40), 1.0),
            &[viewport],
            Color::BLACK,
        );
        // `iced_tiny_skia::Renderer::draw` writes BGRA premultiplied bytes.
        let px_rgba = |x: usize, y: usize| -> [u8; 4] {
            let i = (y * 40 + x) * 4;
            [pixels[i + 2], pixels[i + 1], pixels[i], pixels[i + 3]]
        };
        let center = px_rgba(20, 20);
        assert!(
            center[0] > 245 && center[1] > 245 && center[2] > 245,
            "center of 16x16 white SVG must be white, got {center:?}"
        );
        let ring = px_rgba(6, 20);
        let v600 = to_iced_color(palette::VIOLET_600);
        let exp = [
            (v600.r * 255.0).round() as u8,
            (v600.g * 255.0).round() as u8,
            (v600.b * 255.0).round() as u8,
        ];
        assert!(
            (ring[0] as i32 - exp[0] as i32).abs() <= 4
                && (ring[1] as i32 - exp[1] as i32).abs() <= 4
                && (ring[2] as i32 - exp[2] as i32).abs() <= 4,
            "ring pixel (6,20) outside centered 16x16 SVG must be violet-600 {exp:?}, got {ring:?}"
        );
        // Outer corner (1, 1) outside rounded-full circle MUST stay canvas black (zero SVG overflow!).
        let corner = px_rgba(1, 1);
        assert!(
            corner[0] <= 4 && corner[1] <= 4 && corner[2] <= 4,
            "corner pixel (1,1) outside rounded-full button must be canvas black, got {corner:?}"
        );
    }

    #[test]
    fn col_tw_with_multiple_button_rows_reports_exact_intrinsic_height_zero_clipping() {
        let theme = Arc::new(
            IssTheme::new()
                .color("accent", palette::VIOLET_600)
                .color("accent-hi", palette::VIOLET_300)
                .color("accent-soft", palette::VIOLET_600.with_opacity(0.22))
                .color("accent-soft-hi", palette::VIOLET_600.with_opacity(0.34)),
        );

        let sliders: Vec<Element<'_, Msg, iced::Theme, SkiaRenderer>> =
            ["Master Output", "Spotify", "Studio Mic"]
                .into_iter()
                .map(|name| {
                    col_tw(
                        [
                            row_tw(
                                [
                                    text(name).tw(tw!("text-[13.5px] font-medium text-white")),
                                    text("80%").tw(tw!("font-mono text-[12px] text-white/70")),
                                ],
                                tw!("w-full items-center justify-between"),
                            ),
                            box_tw(Space::new(), tw!("w-full h-[10px] rounded-full bg-white/10")),
                        ],
                        tw!("w-full gap-2"),
                    )
                })
                .collect();

        let swatch_row = row_tw(
            [
                button(text("Lavender").tw(tw!("text-[12px] font-semibold text-white")))
                    .on_press(Msg::Click)
                    .tw(tw!(
                        "flex-1 py-2 rounded-[10px] bg-(--color-accent) flex items-center justify-center cursor-pointer"
                    )),
                button(text("Terracotta").tw(tw!("text-[12px] font-medium text-white/70")))
                    .on_press(Msg::Click)
                    .tw(tw!(
                        "flex-1 py-2 rounded-[10px] bg-white/7 hover:bg-white/12 flex items-center justify-center cursor-pointer"
                    )),
                button(text("Emerald").tw(tw!("text-[12px] font-medium text-white/70")))
                    .on_press(Msg::Click)
                    .tw(tw!(
                        "flex-1 py-2 rounded-[10px] bg-white/7 hover:bg-white/12 flex items-center justify-center cursor-pointer"
                    )),
            ],
            tw!("w-full gap-2"),
        );

        let toggles_row = row_tw(
            [
                button(
                    text("Frosted Glass · On")
                        .tw(tw!("text-[11.5px] font-medium text-(--color-accent-hi)")),
                )
                .on_press(Msg::Click)
                .tw(tw!(
                    "flex-1 py-2 px-3 rounded-[10px] bg-(--color-accent-soft) hover:bg-(--color-accent-soft-hi) active:scale-95 flex items-center justify-center cursor-pointer"
                )),
                button(text("Renderer · wgpu").tw(tw!("text-[11.5px] font-medium text-white/80")))
                    .on_press(Msg::Click)
                    .tw(tw!(
                        "flex-1 py-2 px-3 rounded-[10px] bg-white/7 hover:bg-white/12 active:scale-95 flex items-center justify-center cursor-pointer"
                    )),
            ],
            tw!("w-full gap-2.5"),
        );

        let mut mixer_card: Element<'_, Msg, iced::Theme, SkiaRenderer> = theme_provider(
            theme,
            col_tw(
                [
                    row_tw(
                        [
                            text("AUDIO MIXER").tw(tw!("font-mono text-[10.5px] text-white/45")),
                            text("Drag any channel").tw(tw!("font-mono text-[10.5px] text-white/40")),
                        ],
                        tw!("w-full items-center justify-between"),
                    ),
                    col_tw(sliders, tw!("w-full gap-4")),
                    col_tw([swatch_row, toggles_row], tw!("w-full gap-2.5 pt-1")),
                ],
                tw!("w-[460px] p-6 gap-5 rounded-[18px] bg-white/6 justify-between"),
            ),
        );

        let node = layout_tree(&mut mixer_card, Size::new(500.0, 600.0));
        let root = Layout::new(&node);
        let card_bounds = root.bounds();
        assert_eq!(card_bounds.width, 460.0);

        let mut leaves = Vec::new();
        collect_leaf_bounds(root, &mut leaves);
        assert!(leaves.len() >= 10, "expected all card text/bar leaves");

        // Every leaf MUST sit strictly within the `p-6` (24px) inner content area — zero clipping!
        let max_bottom = leaves
            .iter()
            .map(|r| r.y + r.height)
            .fold(0.0_f32, f32::max);
        assert!(
            max_bottom <= card_bounds.y + card_bounds.height - 24.0 + 0.5,
            "bottom child clipped or invaded p-6 bottom padding! max_bottom={max_bottom}, card={card_bounds:?}"
        );
        // Bottom-most toggle button itself has 8px (`py-2`) bottom padding inside the 24px card padding!
        let expected_bottom_margin = 24.0 + 8.0;
        assert!(
            max_bottom <= card_bounds.y + card_bounds.height - expected_bottom_margin + 0.5,
            "bottom toggle text must preserve both py-2 (8px) and card p-6 (24px) bottom padding: max_bottom={max_bottom}, card={card_bounds:?}"
        );
    }

    #[test]
    fn container_tw_hover_padding_consistency_and_button_tw_shrink_height() {
        let viewport = Size::new(400.0, 600.0);

        // `Container::tw` with pre-existing `.padding(10)` must behave identically with & without `hover:`.
        let mut c_plain: Element<'_, Msg, iced::Theme, SkiaRenderer> = container(Space::new().width(40).height(20))
            .padding(10)
            .tw(tw!("w-[120px] py-2 bg-white/7 flex items-center justify-center"));
        let mut c_hover: Element<'_, Msg, iced::Theme, SkiaRenderer> = container(Space::new().width(40).height(20))
            .padding(10)
            .tw(tw!(
                "w-[120px] py-2 bg-white/7 hover:bg-white/12 flex items-center justify-center"
            ));
        let (bc_p, lc_p) = outer_and_leaf_bounds(&layout_tree(&mut c_plain, viewport));
        let (bc_h, lc_h) = outer_and_leaf_bounds(&layout_tree(&mut c_hover, viewport));
        assert_eq!(bc_p, bc_h, "Container::tw bounds must match with/without hover:");
        assert_eq!(lc_p, lc_h, "Container::tw child rect must match with/without hover:");
        assert_eq!(bc_p.size(), Size::new(120.0, 36.0));
        assert_eq!(lc_p, Rectangle::new(Point::new(40.0, 8.0), Size::new(40.0, 20.0)));

        // `button_tw` with `py-2 items-center justify-center` (shrink height) must NOT expand to 600px!
        let mut btw: Element<'_, Msg, iced::Theme, SkiaRenderer> = button_tw(
            Space::new().width(40).height(16),
            tw!("w-[120px] py-2 flex items-center justify-center bg-sky-500"),
        )
        .on_press(Msg::Click)
        .into();
        let (bb, lb) = outer_and_leaf_bounds(&layout_tree(&mut btw, viewport));
        assert_eq!(bb.size(), Size::new(120.0, 32.0));
        assert_eq!(lb, Rectangle::new(Point::new(40.0, 8.0), Size::new(40.0, 16.0)));
    }

    #[test]
    fn systemic_tw_ext_and_iss_box_fast_vs_hover_consistency() {
        let viewport = Size::new(400.0, 300.0);

        // 1. `box_tw` native fast path vs `hover:` `IssBox` slow path MUST both pass loose limits
        //    so a `w-4 h-4` (16x16) child inside a `w-10 h-10` (40x40) box never stretches to 40x40!
        let mut box_plain: Element<'_, Msg, iced::Theme, SkiaRenderer> = box_tw(
            box_tw(Space::new().width(16).height(16), tw!("w-4 h-4 bg-white")),
            tw!("w-10 h-10 bg-violet-600"),
        );
        let mut box_hover: Element<'_, Msg, iced::Theme, SkiaRenderer> = box_tw(
            box_tw(Space::new().width(16).height(16), tw!("w-4 h-4 bg-white")),
            tw!("w-10 h-10 bg-violet-600 hover:bg-violet-500"),
        );
        let n_plain = layout_tree(&mut box_plain, viewport);
        let n_hover = layout_tree(&mut box_hover, viewport);
        let (bp, lp) = outer_and_leaf_bounds(&n_plain);
        let (bh, lh) = outer_and_leaf_bounds(&n_hover);
        let inner_box_plain = Layout::new(&n_plain).children().next().unwrap().bounds();
        // `IssBox` has surface node -> child (`w-4 h-4`)
        let inner_box_hover = Layout::new(&n_hover)
            .children()
            .next()
            .unwrap()
            .children()
            .next()
            .unwrap()
            .bounds();
        assert_eq!(bp, bh, "hover: must not change outer box bounds");
        assert_eq!(
            inner_box_plain, inner_box_hover,
            "hover: IssBox must match native Container loose child limits (16x16, not 40x40!)"
        );
        assert_eq!(inner_box_hover.size(), Size::new(16.0, 16.0));
        assert_eq!(lp, lh);
        assert_eq!(lh.size(), Size::new(16.0, 16.0));

        // 2. `Text::tw` MUST preserve alignment when boxed (`bg-*` / `py-2` / `flex items-center justify-center`).
        let mut txt_box_flex: Element<'_, Msg, iced::Theme, SkiaRenderer> = text("Hi").tw(tw!(
            "w-[200px] h-[48px] bg-white/10 flex items-center justify-center"
        ));
        let (btf, ltf) = outer_and_leaf_bounds(&layout_tree(&mut txt_box_flex, viewport));
        assert_eq!(btf.size(), Size::new(200.0, 48.0));
        assert!(
            ltf.x > 60.0 && ltf.y > 10.0,
            "boxed Text::tw with items-center justify-center must center child, got {ltf:?}"
        );

        let mut txt_box_center: Element<'_, Msg, iced::Theme, SkiaRenderer> =
            text("Hi").tw(tw!("w-[200px] py-2 bg-white/10 text-center"));
        let (btc, ltc) = outer_and_leaf_bounds(&layout_tree(&mut txt_box_center, viewport));
        assert_eq!(btc.width, 200.0);
        assert!(
            (ltc.width - 200.0).abs() < 0.5 || ltc.x > 60.0,
            "boxed Text::tw with text-center must center inside 200px, got {ltc:?}"
        );

        // 3. `TextInput::tw` with outer wrapper (`cursor-text`) preserves `w-full` (`Length::Fill`)
        //    on its outer `IssBox::size()` just like `Button::tw`.
        let ti: Element<'_, Msg, iced::Theme, SkiaRenderer> = text_input("Search", "")
            .tw(tw!("w-full px-4 py-2 bg-zinc-900 cursor-text"));
        assert_eq!(
            ti.as_widget().size().width,
            Length::Fill,
            "TextInput::tw with w-full + cursor-text must report Length::Fill to parent flex"
        );
    }
}
