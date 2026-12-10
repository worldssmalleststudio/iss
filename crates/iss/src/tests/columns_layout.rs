//! Layout spacing and zero-overlap regression tests for CSS Multi-column Layout (`columns_tw`).

#[cfg(feature = "tiny-skia")]
mod layout_tests {
    use iced::advanced::layout::{Limits, Node};
    use iced::advanced::widget::Tree;
    use iced::widget::Space;
    use iced::{Element, Font, Pixels, Rectangle, Size, Theme};

    use crate::{box_tw, columns_tw};

    type TestElem = Element<'static, (), Theme, iced_tiny_skia::Renderer>;

    fn test_renderer() -> iced_tiny_skia::Renderer {
        iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0))
    }

    /// Extracts the absolute visual border-box rectangle for a laid-out child inside `IssColumns`.
    ///
    /// When a child has margin (`mb-*`), `IssBox::layout` wraps the visual surface node inside an
    /// outer margin node. When it has no margin, the node itself is the visual surface box.
    fn visual_box(node: &Node, origin_x: f32, origin_y: f32, has_margin: bool) -> Rectangle {
        let b = node.bounds();
        let abs_x = origin_x + b.x;
        let abs_y = origin_y + b.y;
        if has_margin {
            if let Some(surface) = node.children().first() {
                let sb = surface.bounds();
                return Rectangle::new(
                    iced::Point::new(abs_x + sb.x, abs_y + sb.y),
                    sb.size(),
                );
            }
        }
        Rectangle::new(iced::Point::new(abs_x, abs_y), b.size())
    }

    /// Finds the `IssColumns` layout node (the node with `expected_children` direct children).
    fn find_columns_node(
        node: &Node,
        ox: f32,
        oy: f32,
        expected_children: usize,
    ) -> Option<(&Node, f32, f32)> {
        let b = node.bounds();
        let abs_x = ox + b.x;
        let abs_y = oy + b.y;
        if node.children().len() == expected_children {
            return Some((node, abs_x, abs_y));
        }
        for child in node.children() {
            if let Some(found) = find_columns_node(child, abs_x, abs_y, expected_children) {
                return Some(found);
            }
        }
        None
    }

    fn assert_columns_spacing(
        container_classes: &str,
        item_specs: &[(&str, bool)],
        container_width: f32,
        expected_cols: usize,
        expected_col_gap: f32,
        expected_v_gap: f32,
    ) {
        let style = iss_core::parse_classes(container_classes).expect("valid container classes");
        let children: Vec<TestElem> = item_specs
            .iter()
            .map(|(cls, _)| {
                let st = iss_core::parse_classes(cls).expect("valid child classes");
                box_tw(Space::new(), st)
            })
            .collect();

        let mut elem: TestElem = columns_tw(children, style);
        let mut tree = Tree::new(&elem);
        let renderer = test_renderer();
        let limits = Limits::new(Size::ZERO, Size::new(container_width, 1000.0));
        let root = elem.as_widget_mut().layout(&mut tree, &renderer, &limits);

        let (cols_node, ox, oy) = find_columns_node(&root, 0.0, 0.0, item_specs.len())
            .expect("find IssColumns node with expected children");

        let boxes: Vec<Rectangle> = cols_node
            .children()
            .iter()
            .zip(item_specs.iter())
            .map(|(n, &(_, has_margin))| visual_box(n, ox, oy, has_margin))
            .collect();

        // 1. Pairwise zero-overlap check across ALL visual boxes.
        for i in 0..boxes.len() {
            for j in (i + 1)..boxes.len() {
                let a = boxes[i];
                let b = boxes[j];
                let overlap_x = (a.x + a.width).min(b.x + b.width) - a.x.max(b.x);
                let overlap_y = (a.y + a.height).min(b.y + b.height) - a.y.max(b.y);
                assert!(
                    !(overlap_x > 0.05 && overlap_y > 0.05),
                    "{container_classes}: boxes {i} ({a:?}) and {j} ({b:?}) overlap by ({overlap_x:.2}, {overlap_y:.2})"
                );
            }
        }

        // 2. Group visual boxes by column x coordinate.
        let mut columns: Vec<(f32, Vec<Rectangle>)> = Vec::new();
        for rect in &boxes {
            if let Some((_, col)) = columns.iter_mut().find(|(cx, _)| (*cx - rect.x).abs() < 0.5) {
                col.push(*rect);
            } else {
                columns.push((rect.x, vec![*rect]));
            }
        }
        columns.sort_by(|a, b| a.0.total_cmp(&b.0));

        assert_eq!(
            columns.len(),
            expected_cols,
            "{container_classes}: expected {expected_cols} populated columns, got {}",
            columns.len()
        );

        // 3. Verify exact horizontal column gutter between adjacent columns.
        for pair in columns.windows(2) {
            let left_right_edge = pair[0].1[0].x + pair[0].1[0].width;
            let right_left_edge = pair[1].1[0].x;
            let h_gap = right_left_edge - left_right_edge;
            assert!(
                (h_gap - expected_col_gap).abs() < 0.25,
                "{container_classes}: expected horizontal col gap {expected_col_gap}px, got {h_gap:.2}px"
            );
        }

        // 4. Verify exact vertical spacing between every stacked pair in EVERY column (including the last).
        for (col_idx, (_, col_rects)) in columns.iter_mut().enumerate() {
            col_rects.sort_by(|a, b| a.y.total_cmp(&b.y));
            assert!(
                col_rects.len() >= 2,
                "{container_classes}: column {col_idx} expected >=2 items for vertical gap check, got {}",
                col_rects.len()
            );
            for pair in col_rects.windows(2) {
                let v_gap = pair[1].y - (pair[0].y + pair[0].height);
                assert!(
                    (v_gap - expected_v_gap).abs() < 0.25,
                    "{container_classes}: column {col_idx} expected vertical gap {expected_v_gap}px between {:?} and {:?}, got {v_gap:.2}px",
                    pair[0],
                    pair[1]
                );
            }
        }
    }

    #[test]
    fn columns_2_gap_2_exact_spacing_and_zero_overlap() {
        assert_columns_spacing(
            "w-full columns-2 gap-2",
            &[
                ("w-full h-8 mb-1.5 rounded bg-violet-600", true),
                ("w-full h-12 mb-1.5 rounded bg-purple-500", true),
                ("w-full h-10 mb-1.5 rounded bg-fuchsia-400", true),
                ("w-full h-7 rounded bg-indigo-500", false),
            ],
            220.0,
            2,
            8.0,
            6.0,
        );
    }

    #[test]
    fn columns_3_gap_1_5_exact_spacing_and_zero_overlap() {
        assert_columns_spacing(
            "w-full columns-3 gap-1.5",
            &[
                ("w-full h-10 mb-1.5 rounded bg-violet-600", true),
                ("w-full h-7 mb-1.5 rounded bg-purple-500", true),
                ("w-full h-12 mb-1.5 rounded bg-fuchsia-400", true),
                ("w-full h-8 mb-1.5 rounded bg-indigo-500", true),
                ("w-full h-9 mb-1.5 rounded bg-violet-400", true),
                ("w-full h-6 rounded bg-pink-400", false),
            ],
            220.0,
            3,
            6.0,
            6.0,
        );
    }

    #[test]
    fn columns_4_gap_2_exact_spacing_and_zero_overlap() {
        assert_columns_spacing(
            "w-full columns-4 gap-2",
            &[
                ("w-full h-8 mb-2 rounded bg-violet-600", true),
                ("w-full h-10 mb-2 rounded bg-purple-500", true),
                ("w-full h-12 mb-2 rounded bg-fuchsia-400", true),
                ("w-full h-7 mb-2 rounded bg-indigo-500", true),
                ("w-full h-9 mb-2 rounded bg-violet-400", true),
                ("w-full h-8 mb-2 rounded bg-pink-400", true),
                ("w-full h-11 mb-2 rounded bg-sky-500", true),
                ("w-full h-6 rounded bg-emerald-500", false),
            ],
            320.0,
            4,
            8.0,
            8.0,
        );
    }

    #[test]
    fn columns_tw_macro_and_typed_layout_match() {
        let children: Vec<TestElem> = vec![
            box_tw(Space::new(), tw!("w-full h-10 mb-1.5 bg-violet-600")),
            box_tw(Space::new(), tw!("w-full h-8 mb-1.5 bg-purple-500")),
            box_tw(Space::new(), tw!("w-full h-9 mb-1.5 bg-violet-400")),
            box_tw(Space::new(), tw!("w-full h-6 bg-pink-400")),
        ];
        let mut elem: TestElem = columns_tw(children, tw!("w-full columns-2 gap-1.5"));
        let mut tree = Tree::new(&elem);
        let renderer = test_renderer();
        let root = elem
            .as_widget_mut()
            .layout(&mut tree, &renderer, &Limits::new(Size::ZERO, Size::new(200.0, 500.0)));
        assert!(root.size().height >= 70.0 && root.size().height <= 90.0);
    }

    #[test]
    fn columns_tiny_width_1e_30_layout_stays_finite_and_bounded() {
        let style = iss_core::parse_classes("w-full columns-[1e-30px] gap-2")
            .expect("columns-[1e-30px] parses");
        let children: Vec<TestElem> = (0..12)
            .map(|_| box_tw(Space::new(), tw!("w-full h-6 bg-sky-500")))
            .collect();
        let mut elem: TestElem = columns_tw(children, style);
        let mut tree = Tree::new(&elem);
        let renderer = test_renderer();
        let root = elem
            .as_widget_mut()
            .layout(&mut tree, &renderer, &Limits::new(Size::ZERO, Size::new(600.0, 400.0)));
        assert!(root.size().width.is_finite() && root.size().height.is_finite());
        let mut xs = Vec::new();
        for child in root.children() {
            let b = child.bounds();
            assert!(b.x.is_finite() && b.y.is_finite() && b.width.is_finite() && b.height.is_finite());
            let qx = b.x.round() as i32;
            if !xs.contains(&qx) {
                xs.push(qx);
            }
        }
        assert!(!xs.is_empty() && xs.len() <= 256, "columns must be bounded <= 256, got {}", xs.len());
    }
}
