//! Programmatic bounding-box & sibling-overlap sanity audit across layout documentation previews.

use iced::advanced::layout::{Limits, Node};
use iced::advanced::widget::Tree;
use iced::{Font, Pixels, Point, Rectangle, Size};

use crate::docs_previews::{interactive, render_node_hidpi, utilities_a, PreviewSpec};
use crate::harness::ensure_pinned_fonts_loaded;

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
    ensure_pinned_fonts_loaded();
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

    assert!(checked >= 70, "expected >=70 layout previews audited, got {checked}");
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

    // Find both `IssColumns` containers (4 children for columns-2, 6 children for columns-3).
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

    /// Resolves the inner visual border-box for an `empty_box` child (stripping outer margin node if present).
    fn visual_rect(node: &Node, ox: f32, oy: f32) -> Rectangle {
        let b = node.bounds();
        let ax = ox + b.x;
        let ay = oy + b.y;
        // For `empty_box` with `mb-*`, `IssBox` has a surface child whose height is smaller than
        // the outer margin wrapper (`b.height > sb.height`).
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
    let img = render_node_hidpi(&spec.root, spec.width, spec.height, 1, spec.bg, spec.is_dark);

    // Compare the graphic area (y=24..140) of the left tile (isolation-auto) against the
    // mirrored x coordinate in the right tile (isolate).
    let half_w = img.width / 2;
    let tile_offset = half_w + 5; // exact gap-2.5 (10px) split between the 2 equal tiles
    let mut strongly_different_px = 0usize;
    for y in 24..140 {
        for x in 20..(half_w.saturating_sub(20)) {
            let rx = x + tile_offset;
            if rx >= img.width {
                continue;
            }
            let l = img.pixel(x, y);
            let r = img.pixel(rx, y);
            let diff = (i32::from(l[0]) - i32::from(r[0])).abs()
                + (i32::from(l[1]) - i32::from(r[1])).abs()
                + (i32::from(l[2]) - i32::from(r[2])).abs();
            if diff > 180 {
                strongly_different_px += 1;
            }
        }
    }
    assert!(
        strongly_different_px >= 400,
        "util-isolation left (isolation-auto) and right (isolate) tiles must look unmistakably different, got only {strongly_different_px} strongly differing pixels"
    );
}

#[test]
fn homepage_tw_snippets_and_landing_posters_are_valid() {
    let homepage_snippets = [
        // Hero Showcase snippets
        "w-[324px] p-[18px] rounded-[18px] bg-[#120f1d]/62 backdrop-blur-xl shadow-2xl",
        "h-[5px] w-[62%] rounded-full bg-linear-to-r from-violet-400 to-fuchsia-200",
        "w-[336px] rounded-2xl overflow-hidden bg-[#110f1b]/78 backdrop-blur-xl shadow-2xl",
        "px-3 py-2 rounded-lg bg-violet-400/22 text-white",
        "w-[324px] p-[18px] rounded-[18px] bg-[#120f1d]/64 backdrop-blur-xl",
        "h-[7px] w-[82%] rounded-full bg-linear-to-r from-violet-600 to-fuchsia-200",
        // Band 1 Variant Tracer snippets
        "group p-4 rounded-xl group-hover:translate-x-1 focus-visible:ring-2",
        "px-4 py-2 rounded-lg bg-violet-600 hover:bg-violet-500 active:scale-95",
        // Band 2 Glass utility pills
        "backdrop-blur-xl backdrop-saturate-150 rounded-2xl shadow-2xl bg-violet-600/20",
    ];
    for snippet in homepage_snippets {
        iss_core::parse_classes(snippet)
            .unwrap_or_else(|err| panic!("homepage snippet {snippet:?} failed parse_classes: {err}"));
    }

    for spec in crate::docs_previews::landing::specs() {
        let img = render_node_hidpi(&spec.root, spec.width, spec.height, 1, spec.bg, spec.is_dark);
        let var = crate::docs_previews::rgb_variance(&img);
        assert!(
            var > 2.0,
            "landing poster '{}' rendered blank/flat (rgb variance = {:.2})",
            spec.name,
            var
        );
    }
}
