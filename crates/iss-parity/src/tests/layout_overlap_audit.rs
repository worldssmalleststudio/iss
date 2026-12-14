//! Programmatic bounding-box, sibling-overlap, isolation, and WASM poster parity audits
//! across ISS documentation previews.

use iced::advanced::layout::{Limits, Node};
use iced::advanced::widget::Tree;
use iced::{Font, Pixels, Point, Rectangle, Size};

use crate::docs_previews::{
    docs_wasm_poster_specs, ensure_docs_preview_fonts, interactive, render_node_hidpi,
    render_wasm_poster, rgb_variance, utilities_a, PreviewSpec, STAGE_BG_DARK, STAGE_BG_LIGHT,
};

/// Recursively checks every multi-child container in a laid-out Iced `Node` tree for accidental
/// pairwise sibling overlap.
fn collect_sibling_overlaps(
    node: &Node,
    ox: f32,
    oy: f32,
    spec_name: &str,
    overlaps: &mut Vec<String>,
) {
    let b = node.bounds();
    let abs_x = ox + b.x;
    let abs_y = oy + b.y;
    let children = node.children();

    if children.len() > 1 {
        let rects: Vec<Rectangle> = children
            .iter()
            .map(|c| {
                let cb = c.bounds();
                Rectangle::new(Point::new(abs_x + cb.x, abs_y + cb.y), cb.size())
            })
            .collect();

        for i in 0..rects.len() {
            if rects[i].width < 0.5 || rects[i].height < 0.5 {
                continue;
            }
            for j in (i + 1)..rects.len() {
                if rects[j].width < 0.5 || rects[j].height < 0.5 {
                    continue;
                }
                let a = rects[i];
                let c = rects[j];
                let ox_len = (a.x + a.width).min(c.x + c.width) - a.x.max(c.x);
                let oy_len = (a.y + a.height).min(c.y + c.height) - a.y.max(c.y);
                if ox_len > 0.5 && oy_len > 0.5 {
                    overlaps.push(format!(
                        "{spec_name}: siblings {i} ({:.1},{:.1} {:.1}x{:.1}) & {j} ({:.1},{:.1} {:.1}x{:.1}) overlap by {:.1}x{:.1}px",
                        a.x, a.y, a.width, a.height, c.x, c.y, c.width, c.height, ox_len, oy_len
                    ));
                }
            }
        }
    }

    for child in children {
        collect_sibling_overlaps(child, abs_x, abs_y, spec_name, overlaps);
    }
}

fn layout_spec(spec: &PreviewSpec) -> Node {
    ensure_docs_preview_fonts();
    let renderer = iced_tiny_skia::Renderer::new(Font::with_name("Inter"), Pixels(16.0));
    let mut elem = spec.root.to_iced_with(spec.width as f32, spec.is_dark);
    let mut tree = Tree::new(&elem);
    let limits = Limits::new(
        Size::ZERO,
        Size::new(spec.width as f32, spec.height as f32),
    );
    elem.as_widget_mut().layout(&mut tree, &renderer, &limits)
}

#[test]
fn layout_docs_previews_have_zero_accidental_sibling_overlap() {
    // Demos that intentionally stack/overlap elements (blend circles, z-index cards, absolute
    // positioning, float text wrapping, intentional overflow/clip).
    const INTENTIONAL_OVERLAP: &[&str] = &[
        "util-isolation",
        "util-z-index",
        "util-position",
        "util-top-right-bottom-left",
        "util-overflow",
        "util-float",
        "util-clear",
    ];

    let mut all_overlaps: Vec<String> = Vec::new();
    let mut checked = 0usize;

    for spec in utilities_a::specs() {
        if INTENTIONAL_OVERLAP.contains(&spec.name) {
            continue;
        }
        let root = layout_spec(&spec);
        collect_sibling_overlaps(&root, 0.0, 0.0, spec.name, &mut all_overlaps);
        checked += 1;
    }

    for spec in interactive::specs() {
        let is_layout = spec.name.starts_with("padding-")
            || spec.name.starts_with("margin-")
            || spec.name.starts_with("flex-")
            || spec.name.starts_with("justify-")
            || spec.name.starts_with("items-")
            || spec.name.starts_with("gap-");
        if !is_layout {
            continue;
        }
        let root = layout_spec(&spec);
        collect_sibling_overlaps(&root, 0.0, 0.0, spec.name, &mut all_overlaps);
        checked += 1;
    }

    assert!(checked >= 60, "expected >=60 layout previews audited, got {checked}");
    assert!(
        all_overlaps.is_empty(),
        "Detected {} accidental sibling overlap(s) across {checked} layout previews:\n{}",
        all_overlaps.len(),
        all_overlaps.join("\n")
    );
}

#[test]
fn util_columns_preview_has_consistent_vertical_and_horizontal_gaps() {
    let spec = utilities_a::specs()
        .into_iter()
        .find(|s| s.name == "util-columns")
        .expect("find util-columns spec");
    let root = layout_spec(&spec);

    fn find_nodes_with_child_count<'a>(
        node: &'a Node,
        ox: f32,
        oy: f32,
        count: usize,
        out: &mut Vec<(&'a Node, f32, f32)>,
    ) {
        let b = node.bounds();
        let abs_x = ox + b.x;
        let abs_y = oy + b.y;
        if node.children().len() == count {
            out.push((node, abs_x, abs_y));
        }
        for c in node.children() {
            find_nodes_with_child_count(c, abs_x, abs_y, count, out);
        }
    }

    fn visual_rect(node: &Node, ox: f32, oy: f32) -> Rectangle {
        let b = node.bounds();
        let ax = ox + b.x;
        let ay = oy + b.y;
        if let Some(inner) = node.children().first() {
            let ib = inner.bounds();
            if ib.width > 0.5 && ib.height > 0.5 && ib.height < b.height - 0.5 {
                return Rectangle::new(Point::new(ax + ib.x, ay + ib.y), ib.size());
            }
        }
        Rectangle::new(Point::new(ax, ay), b.size())
    }

    for (label, child_count, expected_cols, expected_col_gap, expected_v_gap) in [
        ("columns-2 gap-2", 4usize, 2usize, 8.0_f32, 6.0_f32),
        ("columns-3 gap-1.5", 6usize, 3usize, 6.0_f32, 6.0_f32),
    ] {
        let mut found = Vec::new();
        find_nodes_with_child_count(&root, 0.0, 0.0, child_count, &mut found);
        assert_eq!(found.len(), 1, "expected 1 container for {label}");
        let (cols_node, ox, oy) = found[0];

        let rects: Vec<Rectangle> = cols_node
            .children()
            .iter()
            .map(|c| visual_rect(c, ox, oy))
            .collect();

        let mut cols: Vec<(f32, Vec<Rectangle>)> = Vec::new();
        for r in &rects {
            if let Some((_, col)) = cols.iter_mut().find(|(cx, _)| (*cx - r.x).abs() < 0.5) {
                col.push(*r);
            } else {
                cols.push((r.x, vec![*r]));
            }
        }
        cols.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(cols.len(), expected_cols, "{label}: column count mismatch");

        for pair in cols.windows(2) {
            let h_gap = pair[1].1[0].x - (pair[0].1[0].x + pair[0].1[0].width);
            assert!(
                (h_gap - expected_col_gap).abs() < 0.3,
                "{label}: expected h_gap={expected_col_gap}, got {h_gap:.2}"
            );
        }

        for (c_idx, (_, col_rects)) in cols.iter_mut().enumerate() {
            col_rects.sort_by(|a, b| a.y.total_cmp(&b.y));
            assert!(col_rects.len() >= 2, "{label} col {c_idx}: expected >=2 boxes");
            for pair in col_rects.windows(2) {
                let v_gap = pair[1].y - (pair[0].y + pair[0].height);
                assert!(
                    (v_gap - expected_v_gap).abs() < 0.3,
                    "{label} col {c_idx}: expected v_gap={expected_v_gap}px between {:?} and {:?}, got {v_gap:.2}px",
                    pair[0],
                    pair[1]
                );
            }
        }
    }
}

#[test]
fn util_isolation_preview_shows_distinct_isolate_vs_auto_pixels() {
    let spec = utilities_a::specs()
        .into_iter()
        .find(|s| s.name == "util-isolation")
        .expect("find util-isolation spec");
    for (mode, bg, is_dark) in [
        ("light", STAGE_BG_LIGHT, false),
        ("dark", STAGE_BG_DARK, true),
    ] {
        let img = render_node_hidpi(&spec.root, spec.width, spec.height, 1, bg, is_dark);

        let half_w = img.width / 2;
        let tile_offset = half_w + 6; // exact gap-3 (12px) split between the 2 equal tiles
        let mut strongly_different_px = 0usize;
        for y in 28..180 {
            for x in 24..(half_w.saturating_sub(24)) {
                let rx = x + tile_offset;
                if rx >= img.width {
                    continue;
                }
                let l = img.pixel(x, y);
                let r = img.pixel(rx, y);
                let diff = (i32::from(l[0]) - i32::from(r[0])).abs()
                    + (i32::from(l[1]) - i32::from(r[1])).abs()
                    + (i32::from(l[2]) - i32::from(r[2])).abs();
                if diff > 150 {
                    strongly_different_px += 1;
                }
            }
        }
        assert!(
            strongly_different_px >= 400,
            "util-isolation ({mode}) left (isolation-auto) and right (isolate) tiles must look unmistakably different, got only {strongly_different_px} strongly differing pixels"
        );
    }
}

#[test]
fn docs_wasm_posters_render_identically_in_light_and_dark() {
    let specs = docs_wasm_poster_specs();
    assert_eq!(specs.len(), 12, "expected exactly 12 active docs WASM demos");

    for spec in specs {
        let light_a = render_wasm_poster(spec, 1, 0);
        let light_b = render_wasm_poster(spec, 1, 0);
        assert_eq!(
            light_a.data, light_b.data,
            "light poster '{}' must be deterministic frame-0 match",
            spec.poster_name
        );
        assert!(
            rgb_variance(&light_a) > 2.0,
            "light poster '{}' rendered blank/flat",
            spec.poster_name
        );

        let dark_a = render_wasm_poster(spec, 1, 1);
        let dark_b = render_wasm_poster(spec, 1, 1);
        assert_eq!(
            dark_a.data, dark_b.data,
            "dark poster '{}' must be deterministic frame-0 match",
            spec.poster_name
        );
        assert!(
            rgb_variance(&dark_a) > 2.0,
            "dark poster '{}' rendered blank/flat",
            spec.poster_name
        );
        assert_ne!(
            light_a.data, dark_a.data,
            "poster '{}' must render distinct Daylight vs Obsidian themes",
            spec.poster_name
        );
    }
}
