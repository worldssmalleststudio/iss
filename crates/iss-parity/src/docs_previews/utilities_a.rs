//! Real `iced_tiny_skia` previews for Sections 1-4 (Layout, Flexbox & Grid, Sizing: 51 static utilities).
//!
//! Styled with the dual-theme Kibby & WSS Studio Surface system (`studio_theme.rs`, `680x240` logical).
//! Utilities served by multi-frame `interactive.rs` (`padding`, `margin`, `flex-direction`,
//! `justify-content`, `align-items`, `gap`) are intentionally omitted here so zero orphan files exist.

use crate::fixtures::ParityNode;

use super::studio_theme::{
    studio_amber_tile, studio_aspect_frame, studio_icon_image, studio_media_tile, studio_ruler_row,
    studio_tile,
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
                "p-2 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] border border-[#1E78B8]/40 dark:border-sky-400/35 shadow-sm flex items-center justify-center"
            } else {
                "p-2 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"
            };
            studio_tile(labels[i % labels.len()], active, tile_cls)
        })
        .collect();
    ParityNode::box_with(
        "w-full p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35",
        ParityNode::grid(cls, children),
    )
}

fn col_block(outer_cls: &'static str, label: &'static str, accent: bool) -> ParityNode {
    let (inner_cls, txt_cls) = if accent {
        (
            "w-full h-full px-2.5 bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center",
            "font-mono text-[11px] font-bold text-white tabular-nums",
        )
    } else {
        (
            "w-full h-full px-2.5 bg-[#EEF2F7] dark:bg-[#1F2430] flex items-center justify-center",
            "font-mono text-[11px] font-semibold text-[#111622] dark:text-[#F0F3F9] tabular-nums",
        )
    };
    ParityNode::box_with(
        outer_cls,
        ParityNode::box_with(inner_cls, ParityNode::text(label, txt_cls)),
    )
}

fn layout_specs() -> Vec<PreviewSpec> {
    vec![
        // Flagged fix: zero horizontal clipping at 680x240 (182px tile inner width)
        PreviewSpec::util("util-aspect-ratio", compare_row(vec![
            ("aspect-square / 1:1", studio_aspect_frame("1:1", "h-24 aspect-square p-2 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 shadow-sm")),
            ("aspect-video / 16:9", studio_aspect_frame("16:9", "w-36 aspect-video p-2 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 shadow-sm")),
            ("aspect-4/3 / 4:3", studio_aspect_frame("4:3", "w-32 aspect-4/3 p-2 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 shadow-sm")),
        ])),
        // Flagged fix: clean geometric blocks with 11px+ mono labels, preserving gap invariants
        PreviewSpec::util("util-columns", compare_row(vec![
            ("columns-2 gap-2", ParityNode::columns("w-full columns-2 gap-2", vec![
                col_block("w-full h-10 mb-1.5 rounded-lg overflow-hidden", "01", true),
                col_block("w-full h-12 mb-1.5 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "02", false),
                col_block("w-full h-12 mb-1.5 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "03", false),
                col_block("w-full h-10 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "04", false),
            ])),
            ("columns-3 gap-1.5", ParityNode::columns("w-full columns-3 gap-1.5", vec![
                col_block("w-full h-11 mb-1.5 rounded-lg overflow-hidden", "01", true),
                col_block("w-full h-10 mb-1.5 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "02", false),
                col_block("w-full h-12 mb-1.5 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "03", false),
                col_block("w-full h-10 mb-1.5 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "04", false),
                col_block("w-full h-11 mb-1.5 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "05", false),
                col_block("w-full h-10 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "06", false),
            ])),
        ])),
        PreviewSpec::util("util-break-after", compare_row(vec![
            ("break-after-auto", ParityNode::columns("w-full columns-2 gap-2.5", vec![
                col_block("w-full h-10 mb-2 rounded-lg overflow-hidden break-after-auto", "01 auto", true),
                col_block("w-full h-10 mb-2 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "02 col-1", false),
                col_block("w-full h-10 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "03 col-2", false),
            ])),
            ("break-after-column", ParityNode::columns("w-full columns-2 gap-2.5", vec![
                col_block("w-full h-10 mb-2 rounded-lg overflow-hidden break-after-column", "01 break", true),
                col_block("w-full h-10 mb-2 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "02 col-2", false),
                col_block("w-full h-10 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "03 col-2", false),
            ])),
        ])),
        PreviewSpec::util("util-break-before", compare_row(vec![
            ("break-before-auto", ParityNode::columns("w-full columns-2 gap-2.5", vec![
                col_block("w-full h-10 mb-2 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "01 lead", false),
                col_block("w-full h-10 mb-2 rounded-lg overflow-hidden break-before-auto", "02 auto", true),
                col_block("w-full h-10 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "03 tail", false),
            ])),
            ("break-before-column", ParityNode::columns("w-full columns-2 gap-2.5", vec![
                col_block("w-full h-10 mb-2 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "01 lead", false),
                col_block("w-full h-10 mb-2 rounded-lg overflow-hidden break-before-column", "02 jump", true),
                col_block("w-full h-10 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "03 tail", false),
            ])),
        ])),
        PreviewSpec::util("util-break-inside", compare_row(vec![
            ("break-inside-auto", ParityNode::columns("w-full columns-2 gap-2.5", vec![
                col_block("w-full h-10 mb-2 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "01", false),
                col_block("w-full h-10 mb-2 rounded-t-lg overflow-hidden break-inside-auto", "02 part A", true),
                col_block("w-full h-10 mb-2 rounded-b-lg overflow-hidden break-inside-auto", "02 part B", true),
                col_block("w-full h-10 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "03", false),
            ])),
            ("break-inside-avoid", ParityNode::columns("w-full columns-2 gap-2.5", vec![
                col_block("w-full h-10 mb-2 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "01", false),
                col_block("w-full h-22 mb-2 rounded-lg overflow-hidden break-inside-avoid break-before-column", "02 kept intact", true),
                col_block("w-full h-10 rounded-lg overflow-hidden border border-[#111622]/10 dark:border-white/8", "03", false),
            ])),
        ])),
        PreviewSpec::util("util-box-decoration-break", compare_row(vec![
            ("box-decoration-slice", ParityNode::inline_box("Multi-line\nInline Box\nHighlight", "px-4 py-1.5 text-sm font-semibold text-white bg-[#1E78B8] border-2 border-[#E5A85C] rounded-lg box-decoration-slice")),
            ("box-decoration-clone", ParityNode::inline_box("Multi-line\nInline Box\nHighlight", "px-4 py-1.5 text-sm font-semibold text-white bg-[#1E78B8] border-2 border-[#E5A85C] rounded-lg box-decoration-clone")),
        ])),
        PreviewSpec::util("util-box-sizing", compare_row(vec![
            ("box-border", ParityNode::box_with("w-36 h-20 p-3 border-4 border-[#1E78B8] dark:border-[#6CB8EB] bg-[#F6F8FB] dark:bg-[#1F2430] rounded-xl box-border flex items-center justify-center shadow-sm", ParityNode::text("144x80 total", "font-mono text-[11px] font-semibold text-[#111622] dark:text-[#F0F3F9] tabular-nums"))),
            ("box-content", ParityNode::box_with("w-28 h-14 p-3 border-4 border-[#B4620E] dark:border-[#E5A85C] bg-[#F6F8FB] dark:bg-[#1F2430] rounded-xl box-content flex items-center justify-center shadow-sm", ParityNode::text("112x56 inner", "font-mono text-[11px] font-semibold text-[#B4620E] dark:text-[#E5A85C] tabular-nums"))),
        ])),
        PreviewSpec::util("util-display", compare_row(vec![
            ("flex gap-2", ParityNode::box_with("w-full p-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35 flex items-center justify-center", ParityNode::row("flex gap-2", vec![
                pill("01", true, "w-10 h-10 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                pill("02", false, "w-10 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("03", false, "w-10 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
            ("grid grid-cols-2", mini_grid("w-full grid-cols-2 gap-2", 4)),
            ("hidden", ParityNode::box_with("w-full p-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35 flex items-center justify-center", ParityNode::row("gap-2 items-center", vec![
                pill("01", true, "w-10 h-10 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                ParityNode::empty_box("hidden w-10 h-10 bg-amber-500"),
                pill("03", false, "w-10 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-float", compare_row(vec![
            ("float-left", ParityNode::flow("w-full p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 rounded-xl", vec![
                studio_media_tile("float-left w-14 h-12 mr-3 rounded-lg overflow-hidden border border-sky-600/30 dark:border-sky-400/30"),
                ParityNode::text("Floated left media wraps body text cleanly across multiple lines.", "text-xs text-[#475166] dark:text-[#9AA5BA]"),
            ])),
            ("float-right", ParityNode::flow("w-full p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 rounded-xl", vec![
                studio_media_tile("float-right w-14 h-12 ml-3 rounded-lg overflow-hidden border border-sky-600/30 dark:border-sky-400/30"),
                ParityNode::text("Floated right media wraps body text cleanly across multiple lines.", "text-xs text-[#475166] dark:text-[#9AA5BA]"),
            ])),
        ])),
        PreviewSpec::util("util-clear", compare_row(vec![
            ("clear-none", ParityNode::flow("w-full p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 rounded-xl", vec![
                studio_media_tile("float-left w-12 h-12 mr-2.5 rounded-lg overflow-hidden border border-sky-600/30 dark:border-sky-400/30"),
                ParityNode::box_with("w-24 h-8 px-2.5 rounded-lg bg-sky-600/14 dark:bg-sky-400/16 border border-sky-600/35 dark:border-sky-400/35 clear-none flex items-center", ParityNode::text("beside", "font-mono text-[11px] font-semibold text-[#1E78B8] dark:text-[#6CB8EB]")),
            ])),
            ("clear-left", ParityNode::flow("w-full p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 rounded-xl", vec![
                studio_media_tile("float-left w-12 h-10 mr-2.5 mb-2 rounded-lg overflow-hidden border border-sky-600/30 dark:border-sky-400/30"),
                ParityNode::box_with("w-full h-7 px-2.5 rounded-lg bg-amber-600/14 dark:bg-amber-400/16 border border-amber-600/35 dark:border-amber-400/35 clear-left flex items-center", ParityNode::text("cleared below", "font-mono text-[11px] font-semibold text-[#B4620E] dark:text-[#E5A85C]")),
            ])),
        ])),
        // Flagged fix: sky + warm amber difference blend (zero green, zero purple)
        PreviewSpec::util("util-isolation", compare_row(vec![
            ("isolation-auto", ParityNode::stack("w-48 h-24 rounded-xl overflow-hidden border border-[#111622]/10 dark:border-white/10 bg-linear-to-r from-[#1E78B8] via-[#E5A85C] to-[#F8FAFC] bg-origin-border shadow-sm", vec![
                ParityNode::stack("absolute inset-0 isolation-auto", vec![
                    ParityNode::empty_box("absolute top-5 left-10 w-14 h-14 rounded-full bg-[#0F172A]"),
                    ParityNode::empty_box("absolute top-5 left-20 w-14 h-14 rounded-full bg-white mix-blend-difference"),
                ]),
            ])),
            ("isolate", ParityNode::stack("w-48 h-24 rounded-xl overflow-hidden border border-[#111622]/10 dark:border-white/10 bg-linear-to-r from-[#1E78B8] via-[#E5A85C] to-[#F8FAFC] bg-origin-border shadow-sm", vec![
                ParityNode::stack("absolute inset-0 isolate", vec![
                    ParityNode::empty_box("absolute top-5 left-10 w-14 h-14 rounded-full bg-[#0F172A]"),
                    ParityNode::empty_box("absolute top-5 left-20 w-14 h-14 rounded-full bg-white mix-blend-difference"),
                ]),
            ])),
        ])),
        // Flagged fix: HiDPI 320x200 architectural geometric specimen in square 1:1 frames so cover/contain/fill diverge unmistakably
        PreviewSpec::util("util-object-fit", compare_row(vec![
            ("object-cover", ParityNode::box_with("w-24 h-24 rounded-xl overflow-hidden bg-[#0F172A] border border-[#111622]/12 dark:border-white/12 shadow-sm", ParityNode::studio_image("w-full h-full object-cover"))),
            ("object-contain", ParityNode::box_with("w-24 h-24 rounded-xl overflow-hidden bg-[#0F172A] border border-[#111622]/12 dark:border-white/12 shadow-sm", ParityNode::studio_image("w-full h-full object-contain"))),
            ("object-fill", ParityNode::box_with("w-24 h-24 rounded-xl overflow-hidden bg-[#0F172A] border border-[#111622]/12 dark:border-white/12 shadow-sm", ParityNode::studio_image("w-full h-full object-fill"))),
        ])),
        PreviewSpec::util("util-object-position", compare_row(vec![
            ("object-left-top", ParityNode::box_with("w-36 h-24 rounded-xl overflow-hidden bg-[#0F172A] border border-[#111622]/12 dark:border-white/12 shadow-sm", ParityNode::studio_image("w-full h-full object-none object-left-top"))),
            ("object-center", ParityNode::box_with("w-36 h-24 rounded-xl overflow-hidden bg-[#0F172A] border border-[#111622]/12 dark:border-white/12 shadow-sm", ParityNode::studio_image("w-full h-full object-none object-center"))),
            ("object-right-bottom", ParityNode::box_with("w-36 h-24 rounded-xl overflow-hidden bg-[#0F172A] border border-[#111622]/12 dark:border-white/12 shadow-sm", ParityNode::studio_image("w-full h-full object-none object-right-bottom"))),
        ])),
        // Flagged fix: distinct visible vs hidden vs scroll overflow behavior
        PreviewSpec::util("util-overflow", compare_row(vec![
            ("overflow-visible", ParityNode::box_with("w-28 h-20 p-2 rounded-xl bg-[#EEF2F7] dark:bg-[#1F2430] border border-dashed border-sky-600/50 dark:border-sky-400/50 overflow-visible", ParityNode::row("w-40 h-14 px-3 gap-2 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-md items-center", vec![
                ParityNode::svg(studio_icon_image(), "w-4 h-4 fill-none stroke-white stroke-[1.8]"),
                ParityNode::text("Overflowing", "text-xs font-semibold text-white"),
            ]))),
            ("overflow-hidden", ParityNode::box_with("w-28 h-20 p-2 rounded-xl bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#1E78B8]/50 dark:border-sky-400/50 overflow-hidden", ParityNode::row("w-40 h-14 px-3 gap-2 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm items-center", vec![
                ParityNode::svg(studio_icon_image(), "w-4 h-4 fill-none stroke-white stroke-[1.8]"),
                ParityNode::text("Clipped box", "text-xs font-semibold text-white"),
            ]))),
            ("overflow-scroll", ParityNode::row("w-32 h-20 p-2 gap-1.5 rounded-xl bg-[#EEF2F7] dark:bg-[#1F2430] border border-amber-600/45 dark:border-amber-400/45 overflow-scroll items-stretch", vec![
                ParityNode::col("flex-1 gap-1.5 overflow-hidden", vec![
                    ParityNode::box_with("w-full h-7 px-2 rounded bg-white dark:bg-[#171B24] border border-[#111622]/10 dark:border-white/10 flex items-center", ParityNode::text("Item 01", "font-mono text-[11px] text-[#111622] dark:text-[#F0F3F9]")),
                    ParityNode::box_with("w-full h-7 px-2 rounded bg-white dark:bg-[#171B24] border border-[#111622]/10 dark:border-white/10 flex items-center", ParityNode::text("Item 02", "font-mono text-[11px] text-[#475166] dark:text-[#9AA5BA]")),
                ]),
                ParityNode::box_with("w-1.5 h-full rounded-full bg-[#111622]/10 dark:bg-white/10 p-0.5 flex items-start", ParityNode::empty_box("w-full h-7 rounded-full bg-[#B4620E] dark:bg-[#E5A85C]")),
            ])),
        ])),
        // Flagged fix: annotated scroll-chaining vs boundary-stop schematic (11px+ text)
        PreviewSpec::util("util-overscroll-behavior", compare_row(vec![
            ("overscroll-auto", ParityNode::col("w-52 p-2.5 gap-2 rounded-xl bg-amber-500/10 border border-dashed border-amber-600/45 dark:border-amber-400/45 overscroll-auto", vec![
                ParityNode::text("Outer viewport chains", "font-mono text-[11px] font-semibold text-[#B4620E] dark:text-[#E5A85C]"),
                ParityNode::col("w-full p-2 gap-1 rounded-lg bg-white dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10", vec![
                    ParityNode::text("Inner list end", "text-xs font-medium text-[#111622] dark:text-[#F0F3F9]"),
                    ParityNode::text("Scroll passes to parent", "font-mono text-[11px] text-[#5B667D] dark:text-[#8893A8]"),
                ]),
            ])),
            ("overscroll-contain", ParityNode::col("w-52 p-2.5 gap-2 rounded-xl bg-sky-500/8 border border-sky-600/40 dark:border-sky-400/40 overscroll-contain", vec![
                ParityNode::text("Parent stays locked", "font-mono text-[11px] font-semibold text-[#1E78B8] dark:text-[#6CB8EB]"),
                ParityNode::col("w-full p-2 gap-1 rounded-lg bg-white dark:bg-[#1F2430] border-b-4 border-[#1E78B8] dark:border-[#6CB8EB]", vec![
                    ParityNode::text("Boundary stop bar", "text-xs font-medium text-[#111622] dark:text-[#F0F3F9]"),
                    ParityNode::text("Chaining prevented", "font-mono text-[11px] text-[#5B667D] dark:text-[#8893A8]"),
                ]),
            ])),
        ])),
        PreviewSpec::util("util-position", compare_row(vec![
            ("relative", ParityNode::stack("w-44 h-24 p-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/40 dark:border-sky-400/40 relative", vec![
                ParityNode::box_with("w-24 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/12 dark:border-white/10 shadow-sm flex items-center justify-center", ParityNode::text("Flow", "font-mono text-[11px] font-semibold text-[#111622] dark:text-[#F0F3F9]")),
            ])),
            ("absolute bottom-2 right-2", ParityNode::stack("w-44 h-24 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/40 dark:border-sky-400/40 relative", vec![
                ParityNode::box_with("absolute bottom-2.5 right-2.5 px-3 py-2 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-md", ParityNode::text("Pinned", "font-mono text-[11px] font-semibold text-white")),
            ])),
        ])),
        PreviewSpec::util("util-top-right-bottom-left", compare_row(vec![
            ("top-2 left-2", ParityNode::stack("w-36 h-24 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/40 dark:border-sky-400/40 relative", vec![
                studio_tile("01", true, "absolute top-2 left-2 w-10 h-10 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm flex items-center justify-center"),
            ])),
            ("inset-x-3 bottom-2", ParityNode::stack("w-36 h-24 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/40 dark:border-sky-400/40 relative", vec![
                studio_tile("bar", true, "absolute inset-x-3 bottom-2 h-8 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm flex items-center justify-center"),
            ])),
            ("inset-2.5", ParityNode::stack("w-36 h-24 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/40 dark:border-sky-400/40 relative", vec![
                studio_tile("inset", true, "absolute inset-2.5 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-visibility", compare_row(vec![
            ("visible", ParityNode::box_with("p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::row("gap-2", vec![
                pill("01", false, "w-10 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("02", true, "w-10 h-10 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] visible flex items-center justify-center"),
                pill("03", false, "w-10 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
            ("invisible", ParityNode::box_with("p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::row("gap-2", vec![
                pill("01", false, "w-10 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("02", true, "w-10 h-10 rounded-lg bg-[#1E78B8] invisible flex items-center justify-center"),
                pill("03", false, "w-10 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
            ("collapse", ParityNode::box_with("p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::row("gap-2", vec![
                pill("01", false, "w-10 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("02", true, "w-10 h-10 rounded-lg bg-[#1E78B8] collapse flex items-center justify-center"),
                pill("03", false, "w-10 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-z-index", compare_row(vec![
            ("z-10 / z-20 / z-30", ParityNode::stack("w-72 h-24 relative", vec![
                ParityNode::box_with("absolute top-2 left-8 w-20 h-16 rounded-xl bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/14 dark:border-white/12 shadow-md z-10 flex items-center justify-center", ParityNode::text("z-10", "font-mono text-xs font-semibold text-[#475166] dark:text-[#9AA5BA] tabular-nums")),
                ParityNode::box_with("absolute top-4 left-24 w-20 h-16 rounded-xl bg-[#B4620E] dark:bg-[#D97706] shadow-lg z-20 flex items-center justify-center", ParityNode::text("z-20", "font-mono text-xs font-bold text-white tabular-nums")),
                ParityNode::box_with("absolute top-6 left-40 w-20 h-16 rounded-xl bg-[#1E78B8] dark:bg-[#2580C2] shadow-xl z-30 flex items-center justify-center", ParityNode::text("z-30", "font-mono text-xs font-bold text-white tabular-nums")),
            ])),
        ])),
    ]
}

fn flex_grid_specs() -> Vec<PreviewSpec> {
    vec![
        PreviewSpec::util("util-flex-basis", compare_row(vec![
            ("basis-1/4 / 1/4 / 1/2", ParityNode::box_with("w-full p-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::row("w-full gap-2", vec![
                pill("1/4", false, "basis-1/4 h-12 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("1/4", false, "basis-1/4 h-12 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("1/2", true, "basis-1/2 h-12 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-flex-wrap", compare_row(vec![
            ("flex-nowrap", ParityNode::box_with("p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::flex("w-44 flex-row flex-nowrap gap-2 overflow-hidden", vec![
                pill("01", true, "w-14 h-10 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shrink-0 flex items-center justify-center"),
                pill("02", false, "w-14 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 shrink-0 flex items-center justify-center"),
                pill("03", false, "w-14 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 shrink-0 flex items-center justify-center"),
                pill("04", false, "w-14 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 shrink-0 flex items-center justify-center"),
            ]))),
            ("flex-wrap", ParityNode::box_with("p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::flex("w-44 flex-row flex-wrap gap-2", vec![
                pill("01", true, "w-14 h-10 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                pill("02", false, "w-14 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("03", false, "w-14 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("04", false, "w-14 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-flex", compare_row(vec![
            ("flex-none / flex-1 / flex-1", ParityNode::box_with("w-full p-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::row("w-full gap-2.5", vec![
                pill("none", false, "w-16 flex-none h-12 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("flex-1", true, "flex-1 h-12 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm flex items-center justify-center"),
                studio_amber_tile("flex-1", "flex-1 h-12 rounded-lg bg-[#B4620E] dark:bg-[#D97706] shadow-sm flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-flex-grow", compare_row(vec![
            ("grow-0 / grow / grow-0", ParityNode::box_with("w-full p-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::row("w-full gap-2.5", vec![
                pill("0", false, "w-16 grow-0 h-12 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("grow", true, "grow h-12 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm flex items-center justify-center"),
                pill("0", false, "w-16 grow-0 h-12 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-flex-shrink", compare_row(vec![
            ("shrink / shrink-0 / shrink", ParityNode::box_with("p-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::row("w-72 gap-2.5", vec![
                pill("shrink", false, "w-32 shrink h-12 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("shrink-0", true, "w-32 shrink-0 h-12 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm flex items-center justify-center"),
                pill("shrink", false, "w-32 shrink h-12 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-order", compare_row(vec![
            ("order-first / default / order-last", ParityNode::box_with("p-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::row("gap-2.5", vec![
                pill("01 (last)", false, "order-last px-4 h-11 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("02", false, "px-4 h-11 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("03 (first)", true, "order-first px-4 h-11 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-grid-template-columns", compare_row(vec![
            ("grid-cols-2", mini_grid("w-full grid-cols-2 gap-2", 4)),
            ("grid-cols-3", mini_grid("w-full grid-cols-3 gap-2", 6)),
        ])),
        PreviewSpec::util("util-grid-column", compare_row(vec![
            ("col-span-2 / col-span-full", ParityNode::box_with("w-full p-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full grid-cols-3 gap-2", vec![
                pill("col-span-2", true, "col-span-2 h-11 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm flex items-center justify-center"),
                pill("02", false, "h-11 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                studio_amber_tile("col-span-full", "col-span-full h-11 rounded-lg bg-[#B4620E] dark:bg-[#D97706] shadow-sm flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-grid-template-rows", compare_row(vec![
            ("grid-rows-2 grid-flow-col", mini_grid("w-full h-28 grid-rows-2 grid-flow-col gap-2", 6)),
            ("grid-rows-3 grid-flow-col", mini_grid("w-full h-28 grid-rows-3 grid-flow-col gap-2", 6)),
        ])),
        PreviewSpec::util("util-grid-row", compare_row(vec![
            ("row-span-2", ParityNode::box_with("w-full p-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full h-28 grid-cols-3 grid-rows-2 gap-2", vec![
                pill("row-span-2", true, "row-span-2 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm flex items-center justify-center"),
                pill("02", false, "rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("03", false, "rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("04", false, "rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("05", false, "rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        // Flagged fix: color-ramped + spanned items so row vs col vs dense packing visibly diverge >= 2.5%
        PreviewSpec::util("util-grid-auto-flow", compare_row(vec![
            ("grid-flow-row", ParityNode::box_with("w-full p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full grid-cols-3 grid-flow-row gap-1.5", vec![
                pill("01", true, "col-span-2 h-10 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                studio_amber_tile("02", "h-10 rounded-lg bg-[#B4620E] dark:bg-[#D97706] flex items-center justify-center"),
                pill("03", false, "h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("04", false, "col-span-2 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
            ("grid-flow-col", ParityNode::box_with("w-full p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full h-[86px] grid-rows-2 grid-flow-col gap-1.5", vec![
                pill("01", true, "row-span-2 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                studio_amber_tile("02", "rounded-lg bg-[#B4620E] dark:bg-[#D97706] flex items-center justify-center"),
                pill("03", false, "rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("04", false, "row-span-2 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
            ("grid-flow-row-dense", ParityNode::box_with("w-full p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full grid-cols-3 grid-flow-row-dense gap-1.5", vec![
                pill("01", false, "h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("02", true, "col-span-2 h-10 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                studio_amber_tile("03", "col-span-2 h-10 rounded-lg bg-[#B4620E] dark:bg-[#D97706] flex items-center justify-center"),
                pill("04", false, "h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-grid-auto-columns", compare_row(vec![
            ("auto-cols-fr", mini_grid("w-full grid-flow-col auto-cols-fr gap-2", 4)),
            ("auto-cols-max", mini_grid("w-full grid-flow-col auto-cols-max gap-2", 4)),
        ])),
        PreviewSpec::util("util-grid-auto-rows", compare_row(vec![
            ("auto-rows-fr", mini_grid("w-full h-28 grid-cols-2 auto-rows-fr gap-2", 4)),
            ("auto-rows-min", mini_grid("w-full h-28 grid-cols-2 auto-rows-min gap-2", 4)),
        ])),
        PreviewSpec::util("util-justify-items", compare_row(vec![
            ("justify-items-start", ParityNode::box_with("w-full p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full grid-cols-2 gap-2 justify-items-start", vec![
                pill("01", true, "w-10 h-10 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                pill("02", false, "w-10 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
            ("justify-items-center", ParityNode::box_with("w-full p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full grid-cols-2 gap-2 justify-items-center", vec![
                pill("01", true, "w-10 h-10 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                pill("02", false, "w-10 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
            ("justify-items-end", ParityNode::box_with("w-full p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full grid-cols-2 gap-2 justify-items-end", vec![
                pill("01", true, "w-10 h-10 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                pill("02", false, "w-10 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-justify-self", compare_row(vec![
            ("justify-self-start / center / end", ParityNode::box_with("w-full p-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full grid-cols-3 gap-2.5", vec![
                pill("start", false, "w-20 h-12 justify-self-start rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("center", true, "w-20 h-12 justify-self-center rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm flex items-center justify-center"),
                pill("end", false, "w-20 h-12 justify-self-end rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-align-content", compare_row(vec![
            ("content-start", ParityNode::box_with("w-full h-28 p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full h-full grid-cols-2 gap-2 content-start", vec![
                pill("01", true, "h-8 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                pill("02", false, "h-8 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("03", false, "h-8 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("04", false, "h-8 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
            ("content-center", ParityNode::box_with("w-full h-28 p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full h-full grid-cols-2 gap-2 content-center", vec![
                pill("01", true, "h-8 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                pill("02", false, "h-8 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("03", false, "h-8 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("04", false, "h-8 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
            ("content-between", ParityNode::box_with("w-full h-28 p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full h-full grid-cols-2 gap-2 content-between", vec![
                pill("01", true, "h-8 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                pill("02", false, "h-8 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("03", false, "h-8 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("04", false, "h-8 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-align-self", compare_row(vec![
            ("self-start / self-center / self-end", ParityNode::box_with("w-full h-28 p-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::row("w-full h-full gap-4 justify-center", vec![
                pill("start", false, "w-20 h-10 self-start rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("center", true, "w-20 h-10 self-center rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm flex items-center justify-center"),
                pill("end", false, "w-20 h-10 self-end rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-place-content", compare_row(vec![
            ("place-content-start", ParityNode::box_with("w-full h-28 p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full h-full grid-cols-2 gap-2 place-content-start", vec![
                pill("01", true, "w-12 h-8 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                pill("02", false, "w-12 h-8 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
            ("place-content-center", ParityNode::box_with("w-full h-28 p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full h-full grid-cols-2 gap-2 place-content-center", vec![
                pill("01", true, "w-12 h-8 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                pill("02", false, "w-12 h-8 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
            ("place-content-end", ParityNode::box_with("w-full h-28 p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full h-full grid-cols-2 gap-2 place-content-end", vec![
                pill("01", true, "w-12 h-8 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                pill("02", false, "w-12 h-8 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-place-items", compare_row(vec![
            ("place-items-start", ParityNode::box_with("w-full h-28 p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full h-full grid-cols-2 gap-2 place-items-start", vec![
                pill("01", true, "w-10 h-10 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                pill("02", false, "w-10 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
            ("place-items-center", ParityNode::box_with("w-full h-28 p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full h-full grid-cols-2 gap-2 place-items-center", vec![
                pill("01", true, "w-10 h-10 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                pill("02", false, "w-10 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
            ("place-items-end", ParityNode::box_with("w-full h-28 p-2 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full h-full grid-cols-2 gap-2 place-items-end", vec![
                pill("01", true, "w-10 h-10 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] flex items-center justify-center"),
                pill("02", false, "w-10 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-place-self", compare_row(vec![
            ("place-self-start / center / end", ParityNode::box_with("w-full h-28 p-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::grid("w-full h-full grid-cols-3 gap-2.5", vec![
                pill("start", false, "w-20 h-10 place-self-start rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
                pill("center", true, "w-20 h-10 place-self-center rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm flex items-center justify-center"),
                pill("end", false, "w-20 h-10 place-self-end rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center"),
            ]))),
        ])),
    ]
}

fn sizing_specs() -> Vec<PreviewSpec> {
    vec![
        // Section 4: Sizing (12)
        PreviewSpec::util("util-width", compare_row(vec![
            ("w-24 / w-48 / w-full", ParityNode::col("w-full gap-2", vec![
                studio_ruler_row("w-24 h-8 rounded-md bg-[#1E78B8]/75 flex items-center justify-center", "96px"),
                studio_ruler_row("w-48 h-8 rounded-md bg-[#1E78B8] flex items-center justify-center", "192px"),
                studio_ruler_row("w-full h-8 rounded-md bg-linear-to-r from-[#0F4C81] to-[#3898D8] flex items-center justify-center", "100%"),
            ])),
        ])),
        PreviewSpec::util("util-min-width", compare_row(vec![
            ("min-w-24 / min-w-44 / min-w-72", ParityNode::col("w-full gap-2 items-start", vec![
                studio_ruler_row("min-w-24 h-8 px-3 rounded-md bg-[#1E78B8]/75 flex items-center justify-center", "min-w-24"),
                studio_ruler_row("min-w-44 h-8 px-3 rounded-md bg-[#1E78B8] flex items-center justify-center", "min-w-44"),
                studio_ruler_row("min-w-72 h-8 px-3 rounded-md bg-linear-to-r from-[#0F4C81] to-[#3898D8] flex items-center justify-center", "min-w-72"),
            ])),
        ])),
        PreviewSpec::util("util-max-width", compare_row(vec![
            ("max-w-32 / max-w-56 / max-w-full", ParityNode::col("w-full gap-2 items-start", vec![
                studio_ruler_row("w-full max-w-32 h-8 rounded-md bg-[#1E78B8]/75 flex items-center justify-center", "128px"),
                studio_ruler_row("w-full max-w-56 h-8 rounded-md bg-[#1E78B8] flex items-center justify-center", "224px"),
                studio_ruler_row("w-full max-w-full h-8 rounded-md bg-linear-to-r from-[#0F4C81] to-[#3898D8] flex items-center justify-center", "full"),
            ])),
        ])),
        PreviewSpec::util("util-height", compare_row(vec![
            ("h-10 / h-20 / h-32", ParityNode::box_with("px-6 py-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::row("gap-4 items-end", vec![
                pill("40px", false, "w-16 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/12 dark:border-white/10 flex items-center justify-center"),
                studio_amber_tile("80px", "w-16 h-20 rounded-lg bg-[#B4620E] dark:bg-[#D97706] flex items-center justify-center"),
                pill("128px", true, "w-16 h-32 rounded-lg bg-linear-to-t from-[#0F4C81] to-[#3898D8] flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-min-height", compare_row(vec![
            ("min-h-10 / min-h-20 / min-h-32", ParityNode::box_with("px-6 py-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::row("gap-4 items-end", vec![
                pill("10", false, "w-16 min-h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/12 dark:border-white/10 flex items-center justify-center"),
                studio_amber_tile("20", "w-16 min-h-20 rounded-lg bg-[#B4620E] dark:bg-[#D97706] flex items-center justify-center"),
                pill("32", true, "w-16 min-h-32 rounded-lg bg-linear-to-t from-[#0F4C81] to-[#3898D8] flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-max-height", compare_row(vec![
            ("max-h-12 / max-h-20 / max-h-32", ParityNode::box_with("px-6 py-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::row("gap-4 items-end", vec![
                pill("12", false, "w-16 h-32 max-h-12 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/12 dark:border-white/10 flex items-center justify-center"),
                studio_amber_tile("20", "w-16 h-32 max-h-20 rounded-lg bg-[#B4620E] dark:bg-[#D97706] flex items-center justify-center"),
                pill("32", true, "w-16 h-32 max-h-32 rounded-lg bg-linear-to-t from-[#0F4C81] to-[#3898D8] flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-inline-size", compare_row(vec![
            ("inline-24 / inline-48 / inline-full", ParityNode::col("w-full gap-2 items-start", vec![
                studio_ruler_row("inline-24 h-8 rounded-md bg-[#1E78B8]/75 flex items-center justify-center", "inline-24"),
                studio_ruler_row("inline-48 h-8 rounded-md bg-[#1E78B8] flex items-center justify-center", "inline-48"),
                studio_ruler_row("inline-full h-8 rounded-md bg-linear-to-r from-[#0F4C81] to-[#3898D8] flex items-center justify-center", "inline-full"),
            ])),
        ])),
        PreviewSpec::util("util-min-inline-size", compare_row(vec![
            ("min-inline-24 / 44 / 72", ParityNode::col("w-full gap-2 items-start", vec![
                studio_ruler_row("min-inline-24 h-8 px-3 rounded-md bg-[#1E78B8]/75 flex items-center justify-center", "24"),
                studio_ruler_row("min-inline-44 h-8 px-3 rounded-md bg-[#1E78B8] flex items-center justify-center", "44"),
                studio_ruler_row("min-inline-72 h-8 px-3 rounded-md bg-linear-to-r from-[#0F4C81] to-[#3898D8] flex items-center justify-center", "72"),
            ])),
        ])),
        PreviewSpec::util("util-max-inline-size", compare_row(vec![
            ("max-inline-32 / 56 / full", ParityNode::col("w-full gap-2 items-start", vec![
                studio_ruler_row("inline-full max-inline-32 h-8 rounded-md bg-[#1E78B8]/75 flex items-center justify-center", "32"),
                studio_ruler_row("inline-full max-inline-56 h-8 rounded-md bg-[#1E78B8] flex items-center justify-center", "56"),
                studio_ruler_row("inline-full max-inline-full h-8 rounded-md bg-linear-to-r from-[#0F4C81] to-[#3898D8] flex items-center justify-center", "full"),
            ])),
        ])),
        PreviewSpec::util("util-block-size", compare_row(vec![
            ("block-10 / block-20 / block-32", ParityNode::box_with("px-6 py-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::row("gap-4 items-end", vec![
                pill("10", false, "w-16 block-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/12 dark:border-white/10 flex items-center justify-center"),
                studio_amber_tile("20", "w-16 block-20 rounded-lg bg-[#B4620E] dark:bg-[#D97706] flex items-center justify-center"),
                pill("32", true, "w-16 block-32 rounded-lg bg-linear-to-t from-[#0F4C81] to-[#3898D8] flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-min-block-size", compare_row(vec![
            ("min-block-10 / 20 / 32", ParityNode::box_with("px-6 py-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::row("gap-4 items-end", vec![
                pill("10", false, "w-16 min-block-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/12 dark:border-white/10 flex items-center justify-center"),
                studio_amber_tile("20", "w-16 min-block-20 rounded-lg bg-[#B4620E] dark:bg-[#D97706] flex items-center justify-center"),
                pill("32", true, "w-16 min-block-32 rounded-lg bg-linear-to-t from-[#0F4C81] to-[#3898D8] flex items-center justify-center"),
            ]))),
        ])),
        PreviewSpec::util("util-max-block-size", compare_row(vec![
            ("max-block-12 / 20 / 32", ParityNode::box_with("px-6 py-2.5 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::row("gap-4 items-end", vec![
                pill("12", false, "w-16 block-32 max-block-12 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/12 dark:border-white/10 flex items-center justify-center"),
                studio_amber_tile("20", "w-16 block-32 max-block-20 rounded-lg bg-[#B4620E] dark:bg-[#D97706] flex items-center justify-center"),
                pill("32", true, "w-16 block-32 max-block-32 rounded-lg bg-linear-to-t from-[#0F4C81] to-[#3898D8] flex items-center justify-center"),
            ]))),
        ])),
    ]
}

pub fn specs() -> Vec<PreviewSpec> {
    let mut out = Vec::with_capacity(51);
    out.extend(layout_specs());
    out.extend(flex_grid_specs());
    out.extend(sizing_specs());
    out
}
