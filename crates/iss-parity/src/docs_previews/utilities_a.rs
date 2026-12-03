//! Real `iced_tiny_skia` previews for Sections 1-4 (Layout, Flexbox & Grid, Spacing, Sizing: 57 utilities).
//!
//! Styled with the singular Royal Orchid Dusk studio system (`studio_theme.rs`).

use crate::fixtures::ParityNode;

use super::studio_theme::{
    studio_aspect_frame, studio_compact_card, studio_icon_image, studio_media_tile,
    studio_ruler_row, studio_tile,
};
use super::{compare_row, PreviewSpec};

fn pill(txt: &'static str, active: bool, size_cls: &'static str) -> ParityNode {
    studio_tile(txt, active, size_cls)
}

fn mini_grid(cls: &'static str, count: usize) -> ParityNode {
    let labels = ["01", "02", "03", "04", "05", "06"];
    let children = (0..count)
        .map(|i| {
            let active = i == 0;
            let tile_cls = if active {
                "p-1.5 rounded-lg bg-violet-600 border border-violet-400/35 shadow-sm flex items-center justify-center"
            } else {
                "p-1.5 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"
            };
            studio_tile(labels[i % labels.len()], active, tile_cls)
        })
        .collect();
    ParityNode::box_with(
        "w-full p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30",
        ParityNode::grid(cls, children),
    )
}

fn masonry_note(outer_cls: &'static str, title: &'static str, meta: &'static str) -> ParityNode {
    ParityNode::box_with(
        outer_cls,
        ParityNode::col(
            "w-full h-full px-2 py-1 bg-[#221f33] justify-center gap-0.5",
            vec![
                ParityNode::text(title, "text-[9px] font-semibold text-[#f2f0f7] leading-tight"),
                ParityNode::text(meta, "font-mono text-[8px] text-[#a5a0b8] leading-tight"),
            ],
        ),
    )
}

fn layout_specs() -> Vec<PreviewSpec> {
    vec![
        PreviewSpec::util("util-aspect-ratio", compare_row(vec![
            ("aspect-square · 1:1", studio_aspect_frame("1:1", "h-20 aspect-square p-1.5 rounded-xl bg-[#221f33] border border-violet-400/40 shadow-md")),
            ("aspect-video · 16:9", studio_aspect_frame("16:9", "w-36 aspect-video p-1.5 rounded-xl bg-[#221f33] border border-violet-400/40 shadow-md")),
            ("aspect-4/3 · 4:3", studio_aspect_frame("4:3", "w-28 aspect-4/3 p-1.5 rounded-xl bg-[#221f33] border border-violet-400/40 shadow-md")),
        ])),
        PreviewSpec::util("util-columns", compare_row(vec![
            ("columns-2 gap-2", ParityNode::columns("w-full columns-2 gap-2", vec![
                masonry_note("w-full h-9 mb-1.5 rounded-lg overflow-hidden border border-violet-400/30", "01 Overview", "col 1"),
                masonry_note("w-full h-11 mb-1.5 rounded-lg overflow-hidden border border-white/8", "02 Releases", "v0.1.0 · Dusk"),
                masonry_note("w-full h-10 mb-1.5 rounded-lg overflow-hidden border border-white/8", "03 Shaders", "wgpu · 60fps"),
                masonry_note("w-full h-10 rounded-lg overflow-hidden border border-white/8", "04 Glass", "16ms · SIMD"),
            ])),
            ("columns-3 gap-1.5", ParityNode::columns("w-full columns-3 gap-1.5", vec![
                masonry_note("w-full h-10 mb-1.5 rounded-lg overflow-hidden border border-violet-400/30", "01 Core", "IR · Zero"),
                masonry_note("w-full h-9 mb-1.5 rounded-lg overflow-hidden border border-white/8", "02 Tokens", "Dusk UI"),
                masonry_note("w-full h-12 mb-1.5 rounded-lg overflow-hidden border border-white/8", "03 States", "Hover"),
                masonry_note("w-full h-9 mb-1.5 rounded-lg overflow-hidden border border-white/8", "04 Layout", "Flex/Grid"),
                masonry_note("w-full h-9 mb-1.5 rounded-lg overflow-hidden border border-white/8", "05 Themes", "Dark"),
                masonry_note("w-full h-9 rounded-lg overflow-hidden border border-white/8", "06 Glass", "Blur XL"),
            ])),
        ])),
        PreviewSpec::util("util-break-after", compare_row(vec![
            ("break-after-auto", ParityNode::columns("w-full columns-2 gap-2", vec![
                masonry_note("w-full h-9 mb-1.5 rounded-lg overflow-hidden border border-violet-400/35 break-after-auto", "01 Intro", "auto"),
                masonry_note("w-full h-9 mb-1.5 rounded-lg overflow-hidden border border-white/8", "02 Body", "col 1"),
                masonry_note("w-full h-9 rounded-lg overflow-hidden border border-white/8", "03 Tail", "col 2"),
            ])),
            ("break-after-column", ParityNode::columns("w-full columns-2 gap-2", vec![
                masonry_note("w-full h-9 mb-1.5 rounded-lg overflow-hidden border border-violet-400/45 break-after-column", "01 Stop", "break-after"),
                masonry_note("w-full h-9 mb-1.5 rounded-lg overflow-hidden border border-white/8", "02 Next", "col 2"),
                masonry_note("w-full h-9 rounded-lg overflow-hidden border border-white/8", "03 Tail", "col 2"),
            ])),
        ])),
        PreviewSpec::util("util-break-before", compare_row(vec![
            ("break-before-auto", ParityNode::columns("w-full columns-2 gap-2", vec![
                masonry_note("w-full h-9 mb-1.5 rounded-lg overflow-hidden border border-white/8", "01 Lead", "col 1"),
                masonry_note("w-full h-9 mb-1.5 rounded-lg overflow-hidden border border-violet-400/35 break-before-auto", "02 Auto", "col 1"),
                masonry_note("w-full h-9 rounded-lg overflow-hidden border border-white/8", "03 Tail", "col 2"),
            ])),
            ("break-before-column", ParityNode::columns("w-full columns-2 gap-2", vec![
                masonry_note("w-full h-9 mb-1.5 rounded-lg overflow-hidden border border-white/8", "01 Lead", "col 1"),
                masonry_note("w-full h-9 mb-1.5 rounded-lg overflow-hidden border border-violet-400/45 break-before-column", "02 New Col", "break-before"),
                masonry_note("w-full h-9 rounded-lg overflow-hidden border border-white/8", "03 Tail", "col 2"),
            ])),
        ])),
        PreviewSpec::util("util-break-inside", compare_row(vec![
            ("break-inside-auto", ParityNode::columns("w-full columns-2 gap-2", vec![
                masonry_note("w-full h-9 mb-1.5 rounded-lg overflow-hidden border border-white/8", "01 Card", "col 1"),
                masonry_note("w-full h-11 mb-1.5 rounded-lg overflow-hidden border border-violet-400/35 break-inside-auto", "02 Block", "auto"),
                masonry_note("w-full h-9 rounded-lg overflow-hidden border border-white/8", "03 Card", "col 2"),
            ])),
            ("break-inside-avoid", ParityNode::columns("w-full columns-2 gap-2", vec![
                masonry_note("w-full h-9 mb-1.5 rounded-lg overflow-hidden border border-white/8", "01 Card", "col 1"),
                masonry_note("w-full h-11 mb-1.5 rounded-lg overflow-hidden border border-violet-400/45 break-inside-avoid", "02 Keep", "avoid"),
                masonry_note("w-full h-9 rounded-lg overflow-hidden border border-white/8", "03 Card", "intact"),
            ])),
        ])),
        PreviewSpec::util("util-box-decoration-break", compare_row(vec![
            ("box-decoration-slice", ParityNode::inline_box("Royal Orchid\nDusk Glass", "px-2.5 py-1 text-xs font-semibold text-white bg-linear-to-r from-violet-600 to-fuchsia-300 rounded-md box-decoration-slice")),
            ("box-decoration-clone", ParityNode::inline_box("Royal Orchid\nDusk Glass", "px-2.5 py-1 text-xs font-semibold text-white bg-linear-to-r from-violet-600 to-fuchsia-300 rounded-md box-decoration-clone")),
        ])),
        PreviewSpec::util("util-box-sizing", compare_row(vec![
            ("box-border", ParityNode::box_with("w-28 h-16 p-3 border-4 border-violet-400/80 bg-[#221f33] rounded-xl box-border flex items-center justify-center shadow-md", ParityNode::text("112 × 64", "font-mono text-[10px] font-semibold text-[#f2f0f7]"))),
            ("box-content", ParityNode::box_with("w-24 h-12 p-2.5 border-4 border-fuchsia-300/80 bg-[#221f33] rounded-xl box-content flex items-center justify-center shadow-md", ParityNode::text("content", "font-mono text-[10px] font-semibold text-[#f5d0fe]"))),
        ])),
        PreviewSpec::util("util-display", compare_row(vec![
            ("flex gap-1.5", ParityNode::box_with("w-full p-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30 flex items-center justify-center", ParityNode::row("flex gap-1.5", vec![
                pill("01", true, "w-8 h-8 rounded-lg bg-violet-600 border border-violet-400/35 flex items-center justify-center"),
                pill("02", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("03", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("grid grid-cols-2", mini_grid("w-full grid-cols-2 gap-1.5", 4)),
            ("hidden", ParityNode::box_with("w-full p-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30 flex items-center justify-center", ParityNode::row("gap-1.5 items-center", vec![
                pill("01", true, "w-8 h-8 rounded-lg bg-violet-600 border border-violet-400/35 flex items-center justify-center"),
                ParityNode::empty_box("hidden w-8 h-8 bg-violet-500"),
                pill("03", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-float", compare_row(vec![
            ("float-left", ParityNode::flow("w-full p-2.5 bg-[#221f33] border border-white/8 rounded-xl", vec![
                studio_media_tile("float-left w-12 h-10 mr-2.5 rounded-lg overflow-hidden border border-violet-400/30"),
                ParityNode::text("Floated left media wraps body text cleanly.", "text-[10px] text-[#a5a0b8]"),
            ])),
            ("float-right", ParityNode::flow("w-full p-2.5 bg-[#221f33] border border-white/8 rounded-xl", vec![
                studio_media_tile("float-right w-12 h-10 ml-2.5 rounded-lg overflow-hidden border border-violet-400/30"),
                ParityNode::text("Floated right media wraps body text cleanly.", "text-[10px] text-[#a5a0b8]"),
            ])),
        ])),
        PreviewSpec::util("util-clear", compare_row(vec![
            ("clear-none", ParityNode::flow("w-full p-2.5 bg-[#221f33] border border-white/8 rounded-xl", vec![
                studio_media_tile("float-left w-10 h-10 mr-2 rounded-lg overflow-hidden border border-violet-400/30"),
                ParityNode::box_with("w-20 h-6 px-2 rounded-md bg-violet-600/35 border border-violet-400/40 clear-none flex items-center", ParityNode::text("inline", "font-mono text-[9px] text-[#f2f0f7]")),
            ])),
            ("clear-left", ParityNode::flow("w-full p-2.5 bg-[#221f33] border border-white/8 rounded-xl", vec![
                studio_media_tile("float-left w-10 h-8 mr-2 mb-1.5 rounded-lg overflow-hidden border border-violet-400/30"),
                ParityNode::box_with("w-full h-5 px-2 rounded-md bg-violet-600/35 border border-violet-400/40 clear-left flex items-center", ParityNode::text("cleared below", "font-mono text-[9px] text-[#f5d0fe]")),
            ])),
        ])),
        PreviewSpec::util("util-isolation", compare_row(vec![
            ("isolation-auto", ParityNode::stack("w-36 h-20 rounded-xl overflow-hidden border border-white/10 bg-linear-to-r from-amber-300 via-fuchsia-400 to-cyan-300 shadow-md", vec![
                ParityNode::stack("absolute inset-0 isolation-auto", vec![
                    ParityNode::empty_box("absolute top-4 left-7 w-12 h-12 rounded-full bg-violet-600"),
                    ParityNode::empty_box("absolute top-4 left-16 w-12 h-12 rounded-full bg-white mix-blend-difference"),
                ]),
            ])),
            ("isolate", ParityNode::stack("w-36 h-20 rounded-xl overflow-hidden border border-white/10 bg-linear-to-r from-amber-300 via-fuchsia-400 to-cyan-300 shadow-md", vec![
                ParityNode::stack("absolute inset-0 isolate", vec![
                    ParityNode::empty_box("absolute top-4 left-7 w-12 h-12 rounded-full bg-violet-600"),
                    ParityNode::empty_box("absolute top-4 left-16 w-12 h-12 rounded-full bg-white mix-blend-difference"),
                ]),
            ])),
        ])),
        PreviewSpec::util("util-object-fit", compare_row(vec![
            ("object-cover", ParityNode::box_with("w-28 h-20 rounded-xl overflow-hidden bg-[#14121f] border border-white/10 shadow-md", ParityNode::test_image("w-full h-full object-cover"))),
            ("object-contain", ParityNode::box_with("w-28 h-20 rounded-xl overflow-hidden bg-[#14121f] border border-white/10 shadow-md", ParityNode::test_image("w-full h-full object-contain"))),
            ("object-fill", ParityNode::box_with("w-28 h-20 rounded-xl overflow-hidden bg-[#14121f] border border-white/10 shadow-md", ParityNode::test_image("w-full h-full object-fill"))),
        ])),
        PreviewSpec::util("util-object-position", compare_row(vec![
            ("object-left-top", ParityNode::box_with("w-28 h-20 rounded-xl overflow-hidden bg-[#14121f] border border-white/10 shadow-md", ParityNode::test_image("w-full h-full object-none object-left-top"))),
            ("object-center", ParityNode::box_with("w-28 h-20 rounded-xl overflow-hidden bg-[#14121f] border border-white/10 shadow-md", ParityNode::test_image("w-full h-full object-none object-center"))),
            ("object-right-bottom", ParityNode::box_with("w-28 h-20 rounded-xl overflow-hidden bg-[#14121f] border border-white/10 shadow-md", ParityNode::test_image("w-full h-full object-none object-right-bottom"))),
        ])),
        PreviewSpec::util("util-overflow", compare_row(vec![
            ("overflow-hidden", ParityNode::box_with("w-32 h-16 p-2 rounded-xl bg-[#221f33] border border-violet-400/40 overflow-hidden shadow-md", ParityNode::row("w-44 h-20 px-3 gap-2 rounded-lg bg-violet-600/25 border border-violet-400/45 items-center", vec![
                ParityNode::svg(studio_icon_image(), "w-5 h-5 fill-none stroke-[#c4b5fd] stroke-[1.7]"),
                ParityNode::text("176×80 clipped card", "font-mono text-[9px] font-semibold text-[#f2f0f7]"),
            ]))),
            ("overflow-clip", ParityNode::box_with("w-32 h-16 p-2 rounded-xl bg-[#221f33] border border-fuchsia-300/40 overflow-clip shadow-md", ParityNode::row("w-44 h-20 px-3 gap-2 rounded-lg bg-fuchsia-500/20 border border-fuchsia-300/45 items-center", vec![
                ParityNode::svg(studio_icon_image(), "w-5 h-5 fill-none stroke-[#f5d0fe] stroke-[1.7]"),
                ParityNode::text("176×80 clipped card", "font-mono text-[9px] font-semibold text-[#f2f0f7]"),
            ]))),
        ])),
        PreviewSpec::util("util-overscroll-behavior", compare_row(vec![
            ("overscroll-auto", ParityNode::col("w-32 h-20 p-2 gap-1 rounded-xl bg-[#221f33] border border-white/8 overscroll-auto", vec![
                ParityNode::box_with("w-full h-4 px-1.5 rounded bg-violet-600/35 flex items-center", ParityNode::text("Row 01", "font-mono text-[8px] text-[#f2f0f7]")),
                ParityNode::box_with("w-full h-4 px-1.5 rounded bg-white/5 flex items-center", ParityNode::text("Row 02", "font-mono text-[8px] text-[#a5a0b8]")),
                ParityNode::box_with("w-full h-4 px-1.5 rounded bg-white/5 flex items-center", ParityNode::text("Row 03", "font-mono text-[8px] text-[#a5a0b8]")),
            ])),
            ("overscroll-contain", ParityNode::col("w-32 h-20 p-2 gap-1 rounded-xl bg-[#221f33] border border-violet-400/40 overscroll-contain", vec![
                ParityNode::box_with("w-full h-4 px-1.5 rounded bg-violet-600/45 flex items-center", ParityNode::text("Row 01", "font-mono text-[8px] text-[#f2f0f7]")),
                ParityNode::box_with("w-full h-4 px-1.5 rounded bg-white/5 flex items-center", ParityNode::text("Row 02", "font-mono text-[8px] text-[#a5a0b8]")),
                ParityNode::box_with("w-full h-4 px-1.5 rounded bg-white/5 flex items-center", ParityNode::text("Row 03", "font-mono text-[8px] text-[#a5a0b8]")),
            ])),
            ("overscroll-none", ParityNode::col("w-32 h-20 p-2 gap-1 rounded-xl bg-[#221f33] border border-fuchsia-300/40 overscroll-none", vec![
                ParityNode::box_with("w-full h-4 px-1.5 rounded bg-violet-600/55 flex items-center", ParityNode::text("Row 01", "font-mono text-[8px] text-[#f2f0f7]")),
                ParityNode::box_with("w-full h-4 px-1.5 rounded bg-white/5 flex items-center", ParityNode::text("Row 02", "font-mono text-[8px] text-[#a5a0b8]")),
                ParityNode::box_with("w-full h-4 px-1.5 rounded bg-white/5 flex items-center", ParityNode::text("Row 03", "font-mono text-[8px] text-[#a5a0b8]")),
            ])),
        ])),
        PreviewSpec::util("util-position", compare_row(vec![
            ("relative", ParityNode::stack("w-36 h-20 p-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/35 relative", vec![
                ParityNode::box_with("w-20 h-9 rounded-lg bg-[#232034] border border-white/10 shadow-md flex items-center justify-center", ParityNode::text("Static Flow", "font-mono text-[9px] font-semibold text-[#c4b5fd]")),
            ])),
            ("absolute bottom-2 right-2", ParityNode::stack("w-36 h-20 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/35 relative", vec![
                ParityNode::box_with("absolute bottom-2 right-2 px-2.5 py-1.5 rounded-lg bg-violet-600 shadow-lg border border-violet-400/35", ParityNode::text("Pinned", "font-mono text-[9px] font-semibold text-white")),
            ])),
        ])),
        PreviewSpec::util("util-top-right-bottom-left", compare_row(vec![
            ("top-2 left-2", ParityNode::stack("w-28 h-20 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/35 relative", vec![
                studio_tile("01", true, "absolute top-2 left-2 w-9 h-9 rounded-lg bg-violet-600 border border-violet-400/35 shadow-md flex items-center justify-center"),
            ])),
            ("inset-x-3 bottom-2", ParityNode::stack("w-28 h-20 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/35 relative", vec![
                studio_tile("bar", true, "absolute inset-x-3 bottom-2 h-6 rounded-lg bg-violet-600 border border-violet-400/35 shadow-md flex items-center justify-center"),
            ])),
            ("inset-2", ParityNode::stack("w-28 h-20 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/35 relative", vec![
                studio_tile("inset-2", true, "absolute inset-2 rounded-lg bg-violet-600 border border-violet-400/35 shadow-md flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-visibility", compare_row(vec![
            ("visible", ParityNode::box_with("p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("gap-1.5", vec![
                pill("01", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("02", true, "w-8 h-8 rounded-lg bg-violet-600 border border-violet-400/35 visible flex items-center justify-center"),
                pill("03", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("invisible", ParityNode::box_with("p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("gap-1.5", vec![
                pill("01", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("02", true, "w-8 h-8 rounded-lg bg-violet-600 invisible flex items-center justify-center"),
                pill("03", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("collapse", ParityNode::box_with("p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("gap-1.5", vec![
                pill("01", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("02", true, "w-8 h-8 rounded-lg bg-violet-600 collapse flex items-center justify-center"),
                pill("03", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-z-index", compare_row(vec![
            ("z-10 / z-20 / z-30", ParityNode::stack("w-56 h-20 relative", vec![
                ParityNode::box_with("absolute top-2 left-6 w-16 h-14 rounded-xl bg-[#232034] border border-white/12 shadow-lg z-10 flex items-center justify-center", ParityNode::text("z-10", "font-mono text-[10px] font-semibold text-[#a5a0b8]")),
                ParityNode::box_with("absolute top-3 left-18 w-16 h-14 rounded-xl bg-[#322456] border border-violet-400/35 shadow-xl z-20 flex items-center justify-center", ParityNode::text("z-20", "font-mono text-[10px] font-semibold text-[#c4b5fd]")),
                ParityNode::box_with("absolute top-4 left-30 w-16 h-14 rounded-xl bg-violet-600 border border-fuchsia-200/40 shadow-2xl z-30 flex items-center justify-center", ParityNode::text("z-30", "font-mono text-[10px] font-bold text-white")),
            ])),
        ])),
    ]
}

fn flex_grid_specs() -> Vec<PreviewSpec> {
    vec![
        PreviewSpec::util("util-flex-basis", compare_row(vec![
            ("basis-1/4 · 1/4 · 1/2", ParityNode::box_with("w-full p-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("w-full gap-1.5", vec![
                pill("1/4", false, "basis-1/4 h-11 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("1/4", false, "basis-1/4 h-11 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("1/2", true, "basis-1/2 h-11 rounded-lg bg-violet-600 border border-violet-400/35 shadow-md flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-flex-direction", compare_row(vec![
            ("flex-row", ParityNode::box_with("p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::flex("flex-row gap-1.5", vec![
                pill("01", true, "w-8 h-8 rounded-lg bg-violet-600 border border-violet-400/35 flex items-center justify-center"),
                pill("02", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("03", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("flex-row-reverse", ParityNode::box_with("p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::flex("flex-row-reverse gap-1.5", vec![
                pill("01", true, "w-8 h-8 rounded-lg bg-violet-600 border border-violet-400/35 flex items-center justify-center"),
                pill("02", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("03", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("flex-col", ParityNode::box_with("p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::flex("flex-col gap-1", vec![
                pill("01", true, "w-14 h-6 rounded-lg bg-violet-600 border border-violet-400/35 flex items-center justify-center"),
                pill("02", false, "w-14 h-6 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("03", false, "w-14 h-6 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-flex-wrap", compare_row(vec![
            ("flex-nowrap", ParityNode::box_with("p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::flex("w-36 flex-row flex-nowrap gap-1.5 overflow-hidden", vec![
                pill("01", true, "w-11 h-8 rounded-lg bg-violet-600 shrink-0 flex items-center justify-center"),
                pill("02", false, "w-11 h-8 rounded-lg bg-[#232034] border border-white/8 shrink-0 flex items-center justify-center"),
                pill("03", false, "w-11 h-8 rounded-lg bg-[#232034] border border-white/8 shrink-0 flex items-center justify-center"),
                pill("04", false, "w-11 h-8 rounded-lg bg-[#232034] border border-white/8 shrink-0 flex items-center justify-center"),
            ]))),
            ("flex-wrap", ParityNode::box_with("p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::flex("w-36 flex-row flex-wrap gap-1.5", vec![
                pill("01", true, "w-11 h-8 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-11 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("03", false, "w-11 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("04", false, "w-11 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-flex", compare_row(vec![
            ("flex-none · flex-1 · flex-1", ParityNode::box_with("w-full p-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("w-full gap-2", vec![
                pill("none", false, "w-14 flex-none h-11 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("flex-1", true, "flex-1 h-11 rounded-lg bg-violet-600 border border-violet-400/35 shadow-md flex items-center justify-center"),
                pill("flex-1", false, "flex-1 h-11 rounded-lg bg-[#2b2542] border border-violet-400/25 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-flex-grow", compare_row(vec![
            ("grow-0 · grow · grow-0", ParityNode::box_with("w-full p-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("w-full gap-2", vec![
                pill("0", false, "w-14 grow-0 h-11 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("grow", true, "grow h-11 rounded-lg bg-violet-600 border border-violet-400/35 shadow-md flex items-center justify-center"),
                pill("0", false, "w-14 grow-0 h-11 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-flex-shrink", compare_row(vec![
            ("shrink · shrink-0 · shrink", ParityNode::box_with("p-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("w-56 gap-2", vec![
                pill("shrink", false, "w-28 shrink h-11 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("shrink-0", true, "w-28 shrink-0 h-11 rounded-lg bg-violet-600 border border-violet-400/35 shadow-md flex items-center justify-center"),
                pill("shrink", false, "w-28 shrink h-11 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-order", compare_row(vec![
            ("order-first · default · order-last", ParityNode::box_with("p-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("gap-2", vec![
                pill("01 (last)", false, "order-last px-3 h-10 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("02", false, "px-3 h-10 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("03 (first)", true, "order-first px-3 h-10 rounded-lg bg-violet-600 border border-violet-400/35 shadow-md flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-grid-template-columns", compare_row(vec![
            ("grid-cols-2", mini_grid("w-full grid-cols-2 gap-1.5", 4)),
            ("grid-cols-3", mini_grid("w-full grid-cols-3 gap-1.5", 6)),
        ])),
        PreviewSpec::util("util-grid-column", compare_row(vec![
            ("col-span-2 · col-span-full", ParityNode::box_with("w-full p-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::grid("w-full grid-cols-3 gap-1.5", vec![
                pill("col-span-2", true, "col-span-2 h-9 rounded-lg bg-violet-600 border border-violet-400/35 shadow-sm flex items-center justify-center"),
                pill("02", false, "h-9 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("col-span-full", false, "col-span-full h-9 rounded-lg bg-[#2e244d] border border-violet-400/30 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-grid-template-rows", compare_row(vec![
            ("grid-rows-2 grid-flow-col", mini_grid("w-full h-24 grid-rows-2 grid-flow-col gap-1.5", 6)),
            ("grid-rows-3 grid-flow-col", mini_grid("w-full h-24 grid-rows-3 grid-flow-col gap-1.5", 6)),
        ])),
        PreviewSpec::util("util-grid-row", compare_row(vec![
            ("row-span-2", ParityNode::box_with("w-full p-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::grid("w-full h-24 grid-cols-3 grid-rows-2 gap-1.5", vec![
                pill("row-span-2", true, "row-span-2 rounded-lg bg-violet-600 border border-violet-400/35 shadow-sm flex items-center justify-center"),
                pill("02", false, "rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("03", false, "rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("04", false, "rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("05", false, "rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-grid-auto-flow", compare_row(vec![
            ("grid-flow-row", mini_grid("w-full grid-cols-3 grid-flow-row gap-1.5", 6)),
            ("grid-flow-col", mini_grid("w-full grid-rows-2 grid-flow-col gap-1.5", 6)),
        ])),
        PreviewSpec::util("util-grid-auto-columns", compare_row(vec![
            ("auto-cols-fr", mini_grid("w-full grid-flow-col auto-cols-fr gap-1.5", 4)),
            ("auto-cols-max", mini_grid("w-full grid-flow-col auto-cols-max gap-1.5", 4)),
        ])),
        PreviewSpec::util("util-grid-auto-rows", compare_row(vec![
            ("auto-rows-fr", mini_grid("w-full h-24 grid-cols-2 auto-rows-fr gap-1.5", 4)),
            ("auto-rows-min", mini_grid("w-full h-24 grid-cols-2 auto-rows-min gap-1.5", 4)),
        ])),
        PreviewSpec::util("util-gap", compare_row(vec![
            ("gap-1 · 4px", ParityNode::box_with("p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("gap-1", vec![
                pill("01", true, "w-7 h-9 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-7 h-9 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("03", false, "w-7 h-9 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("gap-3 · 12px", ParityNode::box_with("p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("gap-3", vec![
                pill("01", true, "w-7 h-9 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-7 h-9 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("03", false, "w-7 h-9 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("gap-6 · 24px", ParityNode::box_with("p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("gap-6", vec![
                pill("01", true, "w-7 h-9 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-7 h-9 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("03", false, "w-7 h-9 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-justify-content", compare_row(vec![
            ("justify-start", ParityNode::box_with("w-full p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("w-full gap-1.5 justify-start", vec![
                pill("01", true, "w-7 h-8 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-7 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("justify-center", ParityNode::box_with("w-full p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("w-full gap-1.5 justify-center", vec![
                pill("01", true, "w-7 h-8 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-7 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("justify-between", ParityNode::box_with("w-full p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("w-full gap-1.5 justify-between", vec![
                pill("01", true, "w-7 h-8 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-7 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-justify-items", compare_row(vec![
            ("justify-items-start", ParityNode::box_with("w-full p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::grid("w-full grid-cols-2 gap-1.5 justify-items-start", vec![
                pill("01", true, "w-8 h-8 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("justify-items-center", ParityNode::box_with("w-full p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::grid("w-full grid-cols-2 gap-1.5 justify-items-center", vec![
                pill("01", true, "w-8 h-8 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("justify-items-end", ParityNode::box_with("w-full p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::grid("w-full grid-cols-2 gap-1.5 justify-items-end", vec![
                pill("01", true, "w-8 h-8 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-justify-self", compare_row(vec![
            ("justify-self-start · center · end", ParityNode::box_with("w-full p-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::grid("w-full grid-cols-3 gap-2", vec![
                pill("start", false, "w-16 h-10 justify-self-start rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("center", true, "w-16 h-10 justify-self-center rounded-lg bg-violet-600 border border-violet-400/35 shadow-sm flex items-center justify-center"),
                pill("end", false, "w-16 h-10 justify-self-end rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-align-content", compare_row(vec![
            ("content-start", ParityNode::box_with("w-full h-24 p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::grid("w-full h-full grid-cols-2 gap-1.5 content-start", vec![
                pill("01", true, "h-6 rounded-md bg-violet-600 flex items-center justify-center"),
                pill("02", false, "h-6 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("03", false, "h-6 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("04", false, "h-6 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("content-center", ParityNode::box_with("w-full h-24 p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::grid("w-full h-full grid-cols-2 gap-1.5 content-center", vec![
                pill("01", true, "h-6 rounded-md bg-violet-600 flex items-center justify-center"),
                pill("02", false, "h-6 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("03", false, "h-6 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("04", false, "h-6 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("content-between", ParityNode::box_with("w-full h-24 p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::grid("w-full h-full grid-cols-2 gap-1.5 content-between", vec![
                pill("01", true, "h-6 rounded-md bg-violet-600 flex items-center justify-center"),
                pill("02", false, "h-6 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("03", false, "h-6 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("04", false, "h-6 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-align-items", compare_row(vec![
            ("items-start", ParityNode::box_with("w-full h-20 p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("w-full h-full gap-1.5 justify-center items-start", vec![
                pill("01", true, "w-7 h-7 rounded-md bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-7 h-12 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("03", false, "w-7 h-9 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("items-center", ParityNode::box_with("w-full h-20 p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("w-full h-full gap-1.5 justify-center items-center", vec![
                pill("01", true, "w-7 h-7 rounded-md bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-7 h-12 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("03", false, "w-7 h-9 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("items-end", ParityNode::box_with("w-full h-20 p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("w-full h-full gap-1.5 justify-center items-end", vec![
                pill("01", true, "w-7 h-7 rounded-md bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-7 h-12 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("03", false, "w-7 h-9 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-align-self", compare_row(vec![
            ("self-start · self-center · self-end", ParityNode::box_with("w-full h-24 p-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("w-full h-full gap-3 justify-center", vec![
                pill("start", false, "w-16 h-9 self-start rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("center", true, "w-16 h-9 self-center rounded-lg bg-violet-600 border border-violet-400/35 shadow-sm flex items-center justify-center"),
                pill("end", false, "w-16 h-9 self-end rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-place-content", compare_row(vec![
            ("place-content-start", ParityNode::box_with("w-full h-24 p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::grid("w-full h-full grid-cols-2 gap-1.5 place-content-start", vec![
                pill("01", true, "w-10 h-6 rounded-md bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-10 h-6 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("place-content-center", ParityNode::box_with("w-full h-24 p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::grid("w-full h-full grid-cols-2 gap-1.5 place-content-center", vec![
                pill("01", true, "w-10 h-6 rounded-md bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-10 h-6 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("place-content-end", ParityNode::box_with("w-full h-24 p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::grid("w-full h-full grid-cols-2 gap-1.5 place-content-end", vec![
                pill("01", true, "w-10 h-6 rounded-md bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-10 h-6 rounded-md bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-place-items", compare_row(vec![
            ("place-items-start", ParityNode::box_with("w-full h-24 p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::grid("w-full h-full grid-cols-2 gap-1.5 place-items-start", vec![
                pill("01", true, "w-8 h-8 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("place-items-center", ParityNode::box_with("w-full h-24 p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::grid("w-full h-full grid-cols-2 gap-1.5 place-items-center", vec![
                pill("01", true, "w-8 h-8 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
            ("place-items-end", ParityNode::box_with("w-full h-24 p-1.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::grid("w-full h-full grid-cols-2 gap-1.5 place-items-end", vec![
                pill("01", true, "w-8 h-8 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("02", false, "w-8 h-8 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-place-self", compare_row(vec![
            ("place-self-start · center · end", ParityNode::box_with("w-full h-24 p-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::grid("w-full h-full grid-cols-3 gap-2", vec![
                pill("start", false, "w-14 h-9 place-self-start rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                pill("center", true, "w-14 h-9 place-self-center rounded-lg bg-violet-600 border border-violet-400/35 shadow-sm flex items-center justify-center"),
                pill("end", false, "w-14 h-9 place-self-end rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ]))),
        ])),
    ]
}

fn spacing_sizing_specs() -> Vec<PreviewSpec> {
    vec![
        // Section 3: Spacing (2)
        PreviewSpec::util("util-padding", compare_row(vec![
            ("p-2 · 8px", ParityNode::box_with("p-2 bg-violet-500/14 border border-dashed border-violet-400/45 rounded-xl", studio_compact_card("Deploy", "px-2.5 py-1.5 gap-1.5 bg-[#221f33] border border-white/10 rounded-lg shadow-md items-center"))),
            ("p-4 · 16px", ParityNode::box_with("p-4 bg-violet-500/14 border border-dashed border-violet-400/45 rounded-xl", studio_compact_card("Deploy", "px-2.5 py-1.5 gap-1.5 bg-[#221f33] border border-white/10 rounded-lg shadow-md items-center"))),
            ("p-6 · 24px", ParityNode::box_with("p-6 bg-violet-500/14 border border-dashed border-violet-400/45 rounded-xl", studio_compact_card("Deploy", "px-2.5 py-1.5 gap-1.5 bg-[#221f33] border border-white/10 rounded-lg shadow-md items-center"))),
        ])),
        PreviewSpec::util("util-margin", compare_row(vec![
            ("m-2 · 8px", ParityNode::box_with("bg-violet-500/12 border border-dashed border-violet-400/45 rounded-xl", studio_compact_card("Card", "m-2 px-2.5 py-1.5 gap-1.5 bg-[#221f33] border border-white/10 rounded-lg shadow-md items-center"))),
            ("m-4 · 16px", ParityNode::box_with("bg-violet-500/12 border border-dashed border-violet-400/45 rounded-xl", studio_compact_card("Card", "m-4 px-2.5 py-1.5 gap-1.5 bg-[#221f33] border border-white/10 rounded-lg shadow-md items-center"))),
            ("m-6 · 24px", ParityNode::box_with("bg-violet-500/12 border border-dashed border-violet-400/45 rounded-xl", studio_compact_card("Card", "m-6 px-2.5 py-1.5 gap-1.5 bg-[#221f33] border border-white/10 rounded-lg shadow-md items-center"))),
        ])),
        // Section 4: Sizing (12)
        PreviewSpec::util("util-width", compare_row(vec![
            ("w-16 · w-28 · w-full", ParityNode::col("w-full gap-1.5", vec![
                studio_ruler_row("w-16 h-6 rounded-md bg-violet-600/75 flex items-center justify-center", "64px"),
                studio_ruler_row("w-28 h-6 rounded-md bg-violet-600 flex items-center justify-center", "112px"),
                studio_ruler_row("w-full h-6 rounded-md bg-linear-to-r from-violet-600 to-fuchsia-300 flex items-center justify-center", "100%"),
            ])),
        ])),
        PreviewSpec::util("util-min-width", compare_row(vec![
            ("min-w-16 · min-w-28 · min-w-44", ParityNode::col("w-full gap-1.5 items-start", vec![
                studio_ruler_row("min-w-16 h-6 px-2 rounded-md bg-violet-600/75 flex items-center justify-center", "min-w-16"),
                studio_ruler_row("min-w-28 h-6 px-2 rounded-md bg-violet-600 flex items-center justify-center", "min-w-28"),
                studio_ruler_row("min-w-44 h-6 px-2 rounded-md bg-linear-to-r from-violet-600 to-fuchsia-300 flex items-center justify-center", "min-w-44"),
            ])),
        ])),
        PreviewSpec::util("util-max-width", compare_row(vec![
            ("max-w-24 · max-w-40 · max-w-full", ParityNode::col("w-full gap-1.5 items-start", vec![
                studio_ruler_row("w-full max-w-24 h-6 rounded-md bg-violet-600/75 flex items-center justify-center", "96px"),
                studio_ruler_row("w-full max-w-40 h-6 rounded-md bg-violet-600 flex items-center justify-center", "160px"),
                studio_ruler_row("w-full max-w-full h-6 rounded-md bg-linear-to-r from-violet-600 to-fuchsia-300 flex items-center justify-center", "full"),
            ])),
        ])),
        PreviewSpec::util("util-height", compare_row(vec![
            ("h-8 · h-14 · h-24", ParityNode::box_with("px-4 py-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("gap-3 items-end", vec![
                pill("32px", false, "w-14 h-8 rounded-lg bg-[#232034] border border-white/10 flex items-center justify-center"),
                pill("56px", false, "w-14 h-14 rounded-lg bg-[#2f2550] border border-violet-400/30 flex items-center justify-center"),
                pill("96px", true, "w-14 h-24 rounded-lg bg-linear-to-t from-violet-600 to-fuchsia-300 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-min-height", compare_row(vec![
            ("min-h-8 · min-h-14 · min-h-24", ParityNode::box_with("px-4 py-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("gap-3 items-end", vec![
                pill("8", false, "w-14 min-h-8 rounded-lg bg-[#232034] border border-white/10 flex items-center justify-center"),
                pill("14", false, "w-14 min-h-14 rounded-lg bg-[#2f2550] border border-violet-400/30 flex items-center justify-center"),
                pill("24", true, "w-14 min-h-24 rounded-lg bg-linear-to-t from-violet-600 to-fuchsia-300 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-max-height", compare_row(vec![
            ("max-h-10 · max-h-16 · max-h-24", ParityNode::box_with("px-4 py-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("gap-3 items-end", vec![
                pill("10", false, "w-14 h-24 max-h-10 rounded-lg bg-[#232034] border border-white/10 flex items-center justify-center"),
                pill("16", false, "w-14 h-24 max-h-16 rounded-lg bg-[#2f2550] border border-violet-400/30 flex items-center justify-center"),
                pill("24", true, "w-14 h-24 max-h-24 rounded-lg bg-linear-to-t from-violet-600 to-fuchsia-300 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-inline-size", compare_row(vec![
            ("inline-16 · inline-32 · inline-full", ParityNode::col("w-full gap-1.5 items-start", vec![
                studio_ruler_row("inline-16 h-6 rounded-md bg-violet-600/75 flex items-center justify-center", "inline-16"),
                studio_ruler_row("inline-32 h-6 rounded-md bg-violet-600 flex items-center justify-center", "inline-32"),
                studio_ruler_row("inline-full h-6 rounded-md bg-linear-to-r from-violet-600 to-fuchsia-300 flex items-center justify-center", "inline-full"),
            ])),
        ])),
        PreviewSpec::util("util-min-inline-size", compare_row(vec![
            ("min-inline-16 · 32 · 48", ParityNode::col("w-full gap-1.5 items-start", vec![
                studio_ruler_row("min-inline-16 h-6 px-2 rounded-md bg-violet-600/75 flex items-center justify-center", "16"),
                studio_ruler_row("min-inline-32 h-6 px-2 rounded-md bg-violet-600 flex items-center justify-center", "32"),
                studio_ruler_row("min-inline-48 h-6 px-2 rounded-md bg-linear-to-r from-violet-600 to-fuchsia-300 flex items-center justify-center", "48"),
            ])),
        ])),
        PreviewSpec::util("util-max-inline-size", compare_row(vec![
            ("max-inline-24 · 40 · full", ParityNode::col("w-full gap-1.5 items-start", vec![
                studio_ruler_row("inline-full max-inline-24 h-6 rounded-md bg-violet-600/75 flex items-center justify-center", "24"),
                studio_ruler_row("inline-full max-inline-40 h-6 rounded-md bg-violet-600 flex items-center justify-center", "40"),
                studio_ruler_row("inline-full max-inline-full h-6 rounded-md bg-linear-to-r from-violet-600 to-fuchsia-300 flex items-center justify-center", "full"),
            ])),
        ])),
        PreviewSpec::util("util-block-size", compare_row(vec![
            ("block-8 · block-14 · block-24", ParityNode::box_with("px-4 py-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("gap-3 items-end", vec![
                pill("8", false, "w-14 block-8 rounded-lg bg-[#232034] border border-white/10 flex items-center justify-center"),
                pill("14", false, "w-14 block-14 rounded-lg bg-[#2f2550] border border-violet-400/30 flex items-center justify-center"),
                pill("24", true, "w-14 block-24 rounded-lg bg-linear-to-t from-violet-600 to-fuchsia-300 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-min-block-size", compare_row(vec![
            ("min-block-8 · 14 · 24", ParityNode::box_with("px-4 py-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("gap-3 items-end", vec![
                pill("8", false, "w-14 min-block-8 rounded-lg bg-[#232034] border border-white/10 flex items-center justify-center"),
                pill("14", false, "w-14 min-block-14 rounded-lg bg-[#2f2550] border border-violet-400/30 flex items-center justify-center"),
                pill("24", true, "w-14 min-block-24 rounded-lg bg-linear-to-t from-violet-600 to-fuchsia-300 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-max-block-size", compare_row(vec![
            ("max-block-10 · 16 · 24", ParityNode::box_with("px-4 py-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30", ParityNode::row("gap-3 items-end", vec![
                pill("10", false, "w-14 block-24 max-block-10 rounded-lg bg-[#232034] border border-white/10 flex items-center justify-center"),
                pill("16", false, "w-14 block-24 max-block-16 rounded-lg bg-[#2f2550] border border-violet-400/30 flex items-center justify-center"),
                pill("24", true, "w-14 block-24 max-block-24 rounded-lg bg-linear-to-t from-violet-600 to-fuchsia-300 flex items-center justify-center"),
            ]))),
        ])),
    ]
}

pub fn specs() -> Vec<PreviewSpec> {
    let mut out = Vec::with_capacity(57);
    out.extend(layout_specs());
    out.extend(flex_grid_specs());
    out.extend(spacing_sizing_specs());
    out
}
