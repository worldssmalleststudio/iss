//! Real `iced_tiny_skia` previews for Sections 1-4 (Layout, Flexbox & Grid, Spacing, Sizing: 57 utilities).

use crate::fixtures::ParityNode;

use super::{compare_row, PreviewSpec};

fn pill(txt: &'static str, cls: &'static str) -> ParityNode {
    ParityNode::box_with(cls, ParityNode::text(txt, "text-[11px] font-semibold text-white"))
}

fn mini_grid(cls: &'static str, count: usize) -> ParityNode {
    let colors = [
        "bg-violet-600",
        "bg-purple-500",
        "bg-fuchsia-500",
        "bg-indigo-500",
        "bg-violet-500",
        "bg-pink-500",
    ];
    let labels = ["1", "2", "3", "4", "5", "6"];
    let children = (0..count)
        .map(|i| {
            ParityNode::box_with(
                match i % colors.len() {
                    0 => "p-1.5 rounded-md bg-violet-600 flex items-center justify-center",
                    1 => "p-1.5 rounded-md bg-purple-500 flex items-center justify-center",
                    2 => "p-1.5 rounded-md bg-fuchsia-500 flex items-center justify-center",
                    3 => "p-1.5 rounded-md bg-indigo-500 flex items-center justify-center",
                    4 => "p-1.5 rounded-md bg-violet-500 flex items-center justify-center",
                    _ => "p-1.5 rounded-md bg-pink-500 flex items-center justify-center",
                },
                ParityNode::text(labels[i % labels.len()], "text-[10px] font-bold text-white"),
            )
        })
        .collect();
    ParityNode::grid(cls, children)
}

fn layout_specs() -> Vec<PreviewSpec> {
    vec![
        PreviewSpec::util("util-aspect-ratio", compare_row(vec![
            ("aspect-square", ParityNode::box_with("h-20 aspect-square rounded-lg bg-linear-to-br from-violet-600 to-fuchsia-400 flex items-center justify-center", ParityNode::text("1:1", "text-xs font-bold text-white"))),
            ("aspect-video", ParityNode::box_with("w-36 aspect-video rounded-lg bg-linear-to-br from-violet-600 to-fuchsia-400 flex items-center justify-center", ParityNode::text("16:9", "text-xs font-bold text-white"))),
            ("aspect-4/3", ParityNode::box_with("w-28 aspect-4/3 rounded-lg bg-linear-to-br from-indigo-500 to-violet-400 flex items-center justify-center", ParityNode::text("4:3", "text-xs font-bold text-white"))),
        ])),
        PreviewSpec::util("util-columns", compare_row(vec![
            ("columns-2 gap-2", ParityNode::columns("w-full columns-2 gap-2", vec![
                ParityNode::empty_box("w-full h-8 mb-1.5 rounded bg-violet-600"),
                ParityNode::empty_box("w-full h-12 mb-1.5 rounded bg-purple-500"),
                ParityNode::empty_box("w-full h-10 mb-1.5 rounded bg-fuchsia-400"),
                ParityNode::empty_box("w-full h-7 rounded bg-indigo-500"),
            ])),
            ("columns-3 gap-1.5", ParityNode::columns("w-full columns-3 gap-1.5", vec![
                ParityNode::empty_box("w-full h-10 mb-1.5 rounded bg-violet-600"),
                ParityNode::empty_box("w-full h-7 mb-1.5 rounded bg-purple-500"),
                ParityNode::empty_box("w-full h-12 mb-1.5 rounded bg-fuchsia-400"),
                ParityNode::empty_box("w-full h-8 mb-1.5 rounded bg-indigo-500"),
                ParityNode::empty_box("w-full h-9 mb-1.5 rounded bg-violet-400"),
                ParityNode::empty_box("w-full h-6 rounded bg-pink-400"),
            ])),
        ])),
        PreviewSpec::util("util-break-after", compare_row(vec![
            ("break-after-auto", ParityNode::columns("w-full columns-2 gap-2", vec![
                ParityNode::empty_box("w-full h-8 mb-1.5 rounded bg-violet-600 break-after-auto"),
                ParityNode::empty_box("w-full h-8 mb-1.5 rounded bg-purple-500"),
                ParityNode::empty_box("w-full h-8 rounded bg-fuchsia-400"),
            ])),
            ("break-after-column", ParityNode::columns("w-full columns-2 gap-2", vec![
                ParityNode::empty_box("w-full h-8 mb-1.5 rounded bg-violet-600 break-after-column"),
                ParityNode::empty_box("w-full h-8 mb-1.5 rounded bg-purple-500"),
                ParityNode::empty_box("w-full h-8 rounded bg-fuchsia-400"),
            ])),
        ])),
        PreviewSpec::util("util-break-before", compare_row(vec![
            ("break-before-auto", ParityNode::columns("w-full columns-2 gap-2", vec![
                ParityNode::empty_box("w-full h-8 mb-1.5 rounded bg-violet-600"),
                ParityNode::empty_box("w-full h-8 mb-1.5 rounded bg-purple-500 break-before-auto"),
                ParityNode::empty_box("w-full h-8 rounded bg-fuchsia-400"),
            ])),
            ("break-before-column", ParityNode::columns("w-full columns-2 gap-2", vec![
                ParityNode::empty_box("w-full h-8 mb-1.5 rounded bg-violet-600"),
                ParityNode::empty_box("w-full h-8 mb-1.5 rounded bg-purple-500 break-before-column"),
                ParityNode::empty_box("w-full h-8 rounded bg-fuchsia-400"),
            ])),
        ])),
        PreviewSpec::util("util-break-inside", compare_row(vec![
            ("break-inside-auto", ParityNode::columns("w-full columns-2 gap-2", vec![
                ParityNode::empty_box("w-full h-10 mb-1.5 rounded bg-violet-600"),
                ParityNode::empty_box("w-full h-12 mb-1.5 rounded bg-purple-500 break-inside-auto"),
                ParityNode::empty_box("w-full h-9 rounded bg-fuchsia-400"),
            ])),
            ("break-inside-avoid", ParityNode::columns("w-full columns-2 gap-2", vec![
                ParityNode::empty_box("w-full h-10 mb-1.5 rounded bg-violet-600"),
                ParityNode::empty_box("w-full h-12 mb-1.5 rounded bg-purple-500 break-inside-avoid"),
                ParityNode::empty_box("w-full h-9 rounded bg-fuchsia-400"),
            ])),
        ])),
        PreviewSpec::util("util-box-decoration-break", compare_row(vec![
            ("box-decoration-slice", ParityNode::inline_box("Hello\nWorld", "px-2.5 py-1 text-xs font-semibold text-white bg-linear-to-r from-violet-600 to-fuchsia-400 rounded-md box-decoration-slice")),
            ("box-decoration-clone", ParityNode::inline_box("Hello\nWorld", "px-2.5 py-1 text-xs font-semibold text-white bg-linear-to-r from-violet-600 to-fuchsia-400 rounded-md box-decoration-clone")),
        ])),
        PreviewSpec::util("util-box-sizing", compare_row(vec![
            ("box-border", ParityNode::box_with("w-28 h-16 p-3 border-4 border-fuchsia-300 bg-violet-600 rounded-lg box-border flex items-center justify-center", ParityNode::text("112x64", "font-mono text-[10px] text-white"))),
            ("box-content", ParityNode::box_with("w-24 h-12 p-2.5 border-4 border-fuchsia-300 bg-purple-600 rounded-lg box-content flex items-center justify-center", ParityNode::text("content", "font-mono text-[10px] text-white"))),
        ])),
        PreviewSpec::util("util-display", compare_row(vec![
            ("flex gap-1.5", ParityNode::row("flex gap-1.5", vec![
                pill("A", "w-8 h-8 rounded bg-violet-600 flex items-center justify-center"),
                pill("B", "w-8 h-8 rounded bg-purple-500 flex items-center justify-center"),
                pill("C", "w-8 h-8 rounded bg-fuchsia-400 flex items-center justify-center"),
            ])),
            ("grid grid-cols-2", mini_grid("w-24 grid-cols-2 gap-1.5", 4)),
            ("hidden", ParityNode::row("gap-1.5 items-center", vec![
                pill("1", "w-8 h-8 rounded bg-violet-600 flex items-center justify-center"),
                ParityNode::empty_box("hidden w-8 h-8 bg-rose-500"),
                pill("3", "w-8 h-8 rounded bg-fuchsia-400 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-float", compare_row(vec![
            ("float-left", ParityNode::flow("w-full p-2 bg-white/5 rounded-lg", vec![
                ParityNode::empty_box("float-left w-12 h-10 mr-2 rounded bg-violet-500"),
                ParityNode::text("Floated left content block wraps cleanly.", "text-[11px] text-zinc-200"),
            ])),
            ("float-right", ParityNode::flow("w-full p-2 bg-white/5 rounded-lg", vec![
                ParityNode::empty_box("float-right w-12 h-10 ml-2 rounded bg-fuchsia-400"),
                ParityNode::text("Floated right content block wraps cleanly.", "text-[11px] text-zinc-200"),
            ])),
        ])),
        PreviewSpec::util("util-clear", compare_row(vec![
            ("clear-none", ParityNode::flow("w-full p-2 bg-white/5 rounded-lg", vec![
                ParityNode::empty_box("float-left w-10 h-10 mr-2 rounded bg-violet-500"),
                ParityNode::empty_box("w-16 h-6 rounded bg-fuchsia-400 clear-none"),
            ])),
            ("clear-left", ParityNode::flow("w-full p-2 bg-white/5 rounded-lg", vec![
                ParityNode::empty_box("float-left w-10 h-8 mr-2 mb-1 rounded bg-violet-500"),
                ParityNode::empty_box("w-full h-5 rounded bg-fuchsia-400 clear-left"),
            ])),
        ])),
        PreviewSpec::util("util-isolation", compare_row(vec![
            ("isolation-auto", ParityNode::stack("w-36 h-20 rounded-lg overflow-hidden bg-linear-to-r from-amber-300 via-fuchsia-400 to-cyan-300", vec![
                ParityNode::stack("absolute inset-0 isolation-auto", vec![
                    ParityNode::empty_box("absolute top-4 left-7 w-12 h-12 rounded-full bg-violet-600"),
                    ParityNode::empty_box("absolute top-4 left-16 w-12 h-12 rounded-full bg-white mix-blend-difference"),
                ]),
            ])),
            ("isolate", ParityNode::stack("w-36 h-20 rounded-lg overflow-hidden bg-linear-to-r from-amber-300 via-fuchsia-400 to-cyan-300", vec![
                ParityNode::stack("absolute inset-0 isolate", vec![
                    ParityNode::empty_box("absolute top-4 left-7 w-12 h-12 rounded-full bg-violet-600"),
                    ParityNode::empty_box("absolute top-4 left-16 w-12 h-12 rounded-full bg-white mix-blend-difference"),
                ]),
            ])),
        ])),
        PreviewSpec::util("util-object-fit", compare_row(vec![
            ("object-cover", ParityNode::box_with("w-28 h-20 rounded-lg overflow-hidden bg-zinc-900 border border-white/10", ParityNode::test_image("w-full h-full object-cover"))),
            ("object-contain", ParityNode::box_with("w-28 h-20 rounded-lg overflow-hidden bg-zinc-900 border border-white/10", ParityNode::test_image("w-full h-full object-contain"))),
            ("object-fill", ParityNode::box_with("w-28 h-20 rounded-lg overflow-hidden bg-zinc-900 border border-white/10", ParityNode::test_image("w-full h-full object-fill"))),
        ])),
        PreviewSpec::util("util-object-position", compare_row(vec![
            ("object-left-top", ParityNode::box_with("w-28 h-20 rounded-lg overflow-hidden bg-zinc-900 border border-white/10", ParityNode::test_image("w-full h-full object-none object-left-top"))),
            ("object-center", ParityNode::box_with("w-28 h-20 rounded-lg overflow-hidden bg-zinc-900 border border-white/10", ParityNode::test_image("w-full h-full object-none object-center"))),
            ("object-right-bottom", ParityNode::box_with("w-28 h-20 rounded-lg overflow-hidden bg-zinc-900 border border-white/10", ParityNode::test_image("w-full h-full object-none object-right-bottom"))),
        ])),
        PreviewSpec::util("util-overflow", compare_row(vec![
            ("overflow-hidden", ParityNode::box_with("w-28 h-16 p-2 rounded-lg bg-zinc-800 border border-violet-400/50 overflow-hidden", ParityNode::empty_box("w-36 h-20 rounded-md bg-linear-to-r from-violet-600 to-fuchsia-400"))),
            ("overflow-clip", ParityNode::box_with("w-28 h-16 p-2 rounded-lg bg-zinc-800 border border-fuchsia-300/50 overflow-clip", ParityNode::empty_box("w-36 h-20 rounded-md bg-linear-to-r from-indigo-500 to-pink-400"))),
        ])),
        PreviewSpec::util("util-overscroll-behavior", compare_row(vec![
            ("overscroll-auto", ParityNode::col("w-32 h-20 p-2 gap-1 rounded-lg bg-white/5 border border-white/15 overscroll-auto", vec![
                ParityNode::empty_box("w-full h-4 rounded bg-violet-600/80"),
                ParityNode::empty_box("w-full h-4 rounded bg-purple-500/70"),
                ParityNode::empty_box("w-full h-4 rounded bg-fuchsia-400/60"),
            ])),
            ("overscroll-contain", ParityNode::col("w-32 h-20 p-2 gap-1 rounded-lg bg-white/5 border border-violet-400/50 overscroll-contain", vec![
                ParityNode::empty_box("w-full h-4 rounded bg-violet-600"),
                ParityNode::empty_box("w-full h-4 rounded bg-purple-500"),
                ParityNode::empty_box("w-full h-4 rounded bg-fuchsia-400"),
            ])),
            ("overscroll-none", ParityNode::col("w-32 h-20 p-2 gap-1 rounded-lg bg-white/5 border border-fuchsia-300/50 overscroll-none", vec![
                ParityNode::empty_box("w-full h-4 rounded bg-indigo-500"),
                ParityNode::empty_box("w-full h-4 rounded bg-violet-500"),
                ParityNode::empty_box("w-full h-4 rounded bg-pink-400"),
            ])),
        ])),
        PreviewSpec::util("util-position", compare_row(vec![
            ("relative", ParityNode::stack("w-32 h-20 rounded-lg bg-white/5 border border-white/10 relative", vec![
                ParityNode::box_with("w-16 h-9 rounded-md bg-violet-600 flex items-center justify-center", ParityNode::text("Flow", "text-[10px] font-bold text-white")),
            ])),
            ("absolute bottom-2 right-2", ParityNode::stack("w-32 h-20 rounded-lg bg-white/5 border border-white/10 relative", vec![
                ParityNode::box_with("absolute bottom-2 right-2 px-2.5 py-1 rounded-md bg-fuchsia-400", ParityNode::text("Pinned", "text-[10px] font-bold text-zinc-950")),
            ])),
        ])),
        PreviewSpec::util("util-top-right-bottom-left", compare_row(vec![
            ("top-2 left-2", ParityNode::stack("w-28 h-20 rounded-lg bg-white/5 border border-white/10 relative", vec![
                ParityNode::empty_box("absolute top-2 left-2 w-9 h-9 rounded-md bg-violet-600"),
            ])),
            ("inset-x-3 bottom-2", ParityNode::stack("w-28 h-20 rounded-lg bg-white/5 border border-white/10 relative", vec![
                ParityNode::empty_box("absolute inset-x-3 bottom-2 h-6 rounded-md bg-purple-500"),
            ])),
            ("inset-2", ParityNode::stack("w-28 h-20 rounded-lg bg-white/5 border border-white/10 relative", vec![
                ParityNode::empty_box("absolute inset-2 rounded-md bg-fuchsia-400/80"),
            ])),
        ])),
        PreviewSpec::util("util-visibility", compare_row(vec![
            ("visible", ParityNode::row("gap-1.5", vec![
                pill("1", "w-8 h-8 rounded bg-violet-600 flex items-center justify-center"),
                pill("2", "w-8 h-8 rounded bg-purple-500 visible flex items-center justify-center"),
                pill("3", "w-8 h-8 rounded bg-fuchsia-400 flex items-center justify-center"),
            ])),
            ("invisible", ParityNode::row("gap-1.5", vec![
                pill("1", "w-8 h-8 rounded bg-violet-600 flex items-center justify-center"),
                pill("2", "w-8 h-8 rounded bg-purple-500 invisible flex items-center justify-center"),
                pill("3", "w-8 h-8 rounded bg-fuchsia-400 flex items-center justify-center"),
            ])),
            ("collapse", ParityNode::row("gap-1.5", vec![
                pill("1", "w-8 h-8 rounded bg-violet-600 flex items-center justify-center"),
                pill("2", "w-8 h-8 rounded bg-purple-500 collapse flex items-center justify-center"),
                pill("3", "w-8 h-8 rounded bg-fuchsia-400 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-z-index", compare_row(vec![
            ("z-10 / z-20 / z-30", ParityNode::stack("w-48 h-20 relative", vec![
                ParityNode::box_with("absolute top-2 left-6 w-14 h-14 rounded-xl bg-indigo-600 border-2 border-[#1a1825] z-10 flex items-center justify-center", ParityNode::text("z-10", "font-mono text-[10px] font-bold text-white")),
                ParityNode::box_with("absolute top-3 left-16 w-14 h-14 rounded-xl bg-violet-600 border-2 border-[#1a1825] z-20 flex items-center justify-center", ParityNode::text("z-20", "font-mono text-[10px] font-bold text-white")),
                ParityNode::box_with("absolute top-4 left-26 w-14 h-14 rounded-xl bg-fuchsia-400 border-2 border-[#1a1825] z-30 flex items-center justify-center", ParityNode::text("z-30", "font-mono text-[10px] font-bold text-zinc-950")),
            ])),
        ])),
    ]
}

fn flex_grid_specs() -> Vec<PreviewSpec> {
    vec![
        PreviewSpec::util("util-flex-basis", compare_row(vec![
            ("basis-1/4 / 1/4 / 1/2", ParityNode::row("w-full gap-1.5", vec![
                pill("1/4", "basis-1/4 h-11 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("1/4", "basis-1/4 h-11 rounded-lg bg-purple-500 flex items-center justify-center"),
                pill("1/2", "basis-1/2 h-11 rounded-lg bg-fuchsia-400 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-flex-direction", compare_row(vec![
            ("flex-row", ParityNode::flex("flex-row gap-1.5", vec![
                pill("1", "w-8 h-8 rounded bg-violet-600 flex items-center justify-center"),
                pill("2", "w-8 h-8 rounded bg-purple-500 flex items-center justify-center"),
                pill("3", "w-8 h-8 rounded bg-fuchsia-400 flex items-center justify-center"),
            ])),
            ("flex-row-reverse", ParityNode::flex("flex-row-reverse gap-1.5", vec![
                pill("1", "w-8 h-8 rounded bg-violet-600 flex items-center justify-center"),
                pill("2", "w-8 h-8 rounded bg-purple-500 flex items-center justify-center"),
                pill("3", "w-8 h-8 rounded bg-fuchsia-400 flex items-center justify-center"),
            ])),
            ("flex-col", ParityNode::flex("flex-col gap-1", vec![
                pill("1", "w-14 h-6 rounded bg-violet-600 flex items-center justify-center"),
                pill("2", "w-14 h-6 rounded bg-purple-500 flex items-center justify-center"),
                pill("3", "w-14 h-6 rounded bg-fuchsia-400 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-flex-wrap", compare_row(vec![
            ("flex-nowrap", ParityNode::flex("w-36 flex-row flex-nowrap gap-1.5 overflow-hidden", vec![
                pill("1", "w-11 h-8 rounded bg-violet-600 shrink-0 flex items-center justify-center"),
                pill("2", "w-11 h-8 rounded bg-purple-500 shrink-0 flex items-center justify-center"),
                pill("3", "w-11 h-8 rounded bg-fuchsia-400 shrink-0 flex items-center justify-center"),
                pill("4", "w-11 h-8 rounded bg-indigo-500 shrink-0 flex items-center justify-center"),
            ])),
            ("flex-wrap", ParityNode::flex("w-36 flex-row flex-wrap gap-1.5", vec![
                pill("1", "w-11 h-8 rounded bg-violet-600 flex items-center justify-center"),
                pill("2", "w-11 h-8 rounded bg-purple-500 flex items-center justify-center"),
                pill("3", "w-11 h-8 rounded bg-fuchsia-400 flex items-center justify-center"),
                pill("4", "w-11 h-8 rounded bg-indigo-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-flex", compare_row(vec![
            ("flex-none / flex-1 / flex-auto", ParityNode::row("w-full gap-2", vec![
                pill("none", "w-14 flex-none h-11 rounded-lg bg-indigo-600 flex items-center justify-center"),
                pill("flex-1", "flex-1 h-11 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("flex-1", "flex-1 h-11 rounded-lg bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-flex-grow", compare_row(vec![
            ("grow-0 / grow / grow-0", ParityNode::row("w-full gap-2", vec![
                pill("0", "w-14 grow-0 h-11 rounded-lg bg-indigo-600 flex items-center justify-center"),
                pill("grow", "grow h-11 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("0", "w-14 grow-0 h-11 rounded-lg bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-flex-shrink", compare_row(vec![
            ("shrink / shrink-0", ParityNode::row("w-56 gap-2", vec![
                pill("shrink", "w-28 shrink h-11 rounded-lg bg-indigo-600 flex items-center justify-center"),
                pill("shrink-0", "w-28 shrink-0 h-11 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("shrink", "w-28 shrink h-11 rounded-lg bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-order", compare_row(vec![
            ("order-last / order-first", ParityNode::row("gap-2", vec![
                pill("1 (last)", "order-last px-3 h-10 rounded-lg bg-indigo-600 flex items-center justify-center"),
                pill("2", "px-3 h-10 rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("3 (first)", "order-first px-3 h-10 rounded-lg bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-grid-template-columns", compare_row(vec![
            ("grid-cols-2", mini_grid("w-full grid-cols-2 gap-1.5", 4)),
            ("grid-cols-3", mini_grid("w-full grid-cols-3 gap-1.5", 6)),
        ])),
        PreviewSpec::util("util-grid-column", compare_row(vec![
            ("col-span-2 / col-span-full", ParityNode::grid("w-full grid-cols-3 gap-1.5", vec![
                pill("col-span-2", "col-span-2 h-9 rounded-md bg-violet-600 flex items-center justify-center"),
                pill("1", "h-9 rounded-md bg-purple-500 flex items-center justify-center"),
                pill("col-span-full", "col-span-full h-9 rounded-md bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-grid-template-rows", compare_row(vec![
            ("grid-rows-2 grid-flow-col", mini_grid("w-full h-24 grid-rows-2 grid-flow-col gap-1.5", 6)),
            ("grid-rows-3 grid-flow-col", mini_grid("w-full h-24 grid-rows-3 grid-flow-col gap-1.5", 6)),
        ])),
        PreviewSpec::util("util-grid-row", compare_row(vec![
            ("row-span-2", ParityNode::grid("w-full h-24 grid-cols-3 grid-rows-2 gap-1.5", vec![
                pill("row-span-2", "row-span-2 rounded-md bg-violet-600 flex items-center justify-center"),
                pill("2", "rounded-md bg-purple-500 flex items-center justify-center"),
                pill("3", "rounded-md bg-fuchsia-500 flex items-center justify-center"),
                pill("4", "rounded-md bg-indigo-500 flex items-center justify-center"),
                pill("5", "rounded-md bg-violet-400 flex items-center justify-center"),
            ])),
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
            ("gap-1", ParityNode::row("gap-1", vec![
                ParityNode::empty_box("w-8 h-9 rounded bg-violet-600"),
                ParityNode::empty_box("w-8 h-9 rounded bg-purple-500"),
                ParityNode::empty_box("w-8 h-9 rounded bg-fuchsia-400"),
            ])),
            ("gap-3", ParityNode::row("gap-3", vec![
                ParityNode::empty_box("w-8 h-9 rounded bg-violet-600"),
                ParityNode::empty_box("w-8 h-9 rounded bg-purple-500"),
                ParityNode::empty_box("w-8 h-9 rounded bg-fuchsia-400"),
            ])),
            ("gap-6", ParityNode::row("gap-6", vec![
                ParityNode::empty_box("w-8 h-9 rounded bg-violet-600"),
                ParityNode::empty_box("w-8 h-9 rounded bg-purple-500"),
                ParityNode::empty_box("w-8 h-9 rounded bg-fuchsia-400"),
            ])),
        ])),
        PreviewSpec::util("util-justify-content", compare_row(vec![
            ("justify-start", ParityNode::row("w-full gap-1.5 justify-start", vec![
                ParityNode::empty_box("w-7 h-8 rounded bg-violet-600"),
                ParityNode::empty_box("w-7 h-8 rounded bg-fuchsia-400"),
            ])),
            ("justify-center", ParityNode::row("w-full gap-1.5 justify-center", vec![
                ParityNode::empty_box("w-7 h-8 rounded bg-violet-600"),
                ParityNode::empty_box("w-7 h-8 rounded bg-fuchsia-400"),
            ])),
            ("justify-between", ParityNode::row("w-full gap-1.5 justify-between", vec![
                ParityNode::empty_box("w-7 h-8 rounded bg-violet-600"),
                ParityNode::empty_box("w-7 h-8 rounded bg-fuchsia-400"),
            ])),
        ])),
        PreviewSpec::util("util-justify-items", compare_row(vec![
            ("justify-items-start", ParityNode::grid("w-full grid-cols-2 gap-1.5 justify-items-start", vec![
                ParityNode::empty_box("w-8 h-8 rounded bg-violet-600"),
                ParityNode::empty_box("w-8 h-8 rounded bg-purple-500"),
            ])),
            ("justify-items-center", ParityNode::grid("w-full grid-cols-2 gap-1.5 justify-items-center", vec![
                ParityNode::empty_box("w-8 h-8 rounded bg-violet-600"),
                ParityNode::empty_box("w-8 h-8 rounded bg-purple-500"),
            ])),
            ("justify-items-end", ParityNode::grid("w-full grid-cols-2 gap-1.5 justify-items-end", vec![
                ParityNode::empty_box("w-8 h-8 rounded bg-violet-600"),
                ParityNode::empty_box("w-8 h-8 rounded bg-purple-500"),
            ])),
        ])),
        PreviewSpec::util("util-justify-self", compare_row(vec![
            ("justify-self-start / center / end", ParityNode::grid("w-full grid-cols-3 gap-2", vec![
                pill("start", "w-16 h-10 justify-self-start rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("center", "w-16 h-10 justify-self-center rounded-lg bg-purple-500 flex items-center justify-center"),
                pill("end", "w-16 h-10 justify-self-end rounded-lg bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-align-content", compare_row(vec![
            ("content-start", ParityNode::grid("w-full h-24 grid-cols-2 gap-1.5 content-start", vec![
                ParityNode::empty_box("h-6 rounded bg-violet-600"),
                ParityNode::empty_box("h-6 rounded bg-purple-500"),
                ParityNode::empty_box("h-6 rounded bg-fuchsia-400"),
                ParityNode::empty_box("h-6 rounded bg-indigo-500"),
            ])),
            ("content-center", ParityNode::grid("w-full h-24 grid-cols-2 gap-1.5 content-center", vec![
                ParityNode::empty_box("h-6 rounded bg-violet-600"),
                ParityNode::empty_box("h-6 rounded bg-purple-500"),
                ParityNode::empty_box("h-6 rounded bg-fuchsia-400"),
                ParityNode::empty_box("h-6 rounded bg-indigo-500"),
            ])),
            ("content-between", ParityNode::grid("w-full h-24 grid-cols-2 gap-1.5 content-between", vec![
                ParityNode::empty_box("h-6 rounded bg-violet-600"),
                ParityNode::empty_box("h-6 rounded bg-purple-500"),
                ParityNode::empty_box("h-6 rounded bg-fuchsia-400"),
                ParityNode::empty_box("h-6 rounded bg-indigo-500"),
            ])),
        ])),
        PreviewSpec::util("util-align-items", compare_row(vec![
            ("items-start", ParityNode::row("w-full h-20 gap-1.5 justify-center items-start", vec![
                ParityNode::empty_box("w-7 h-7 rounded bg-violet-600"),
                ParityNode::empty_box("w-7 h-12 rounded bg-purple-500"),
                ParityNode::empty_box("w-7 h-9 rounded bg-fuchsia-400"),
            ])),
            ("items-center", ParityNode::row("w-full h-20 gap-1.5 justify-center items-center", vec![
                ParityNode::empty_box("w-7 h-7 rounded bg-violet-600"),
                ParityNode::empty_box("w-7 h-12 rounded bg-purple-500"),
                ParityNode::empty_box("w-7 h-9 rounded bg-fuchsia-400"),
            ])),
            ("items-end", ParityNode::row("w-full h-20 gap-1.5 justify-center items-end", vec![
                ParityNode::empty_box("w-7 h-7 rounded bg-violet-600"),
                ParityNode::empty_box("w-7 h-12 rounded bg-purple-500"),
                ParityNode::empty_box("w-7 h-9 rounded bg-fuchsia-400"),
            ])),
        ])),
        PreviewSpec::util("util-align-self", compare_row(vec![
            ("self-start / self-center / self-end", ParityNode::row("w-full h-24 gap-3 justify-center", vec![
                pill("start", "w-16 h-9 self-start rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("center", "w-16 h-9 self-center rounded-lg bg-purple-500 flex items-center justify-center"),
                pill("end", "w-16 h-9 self-end rounded-lg bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-place-content", compare_row(vec![
            ("place-content-start", ParityNode::grid("w-full h-24 grid-cols-2 gap-1.5 place-content-start", vec![
                ParityNode::empty_box("w-10 h-6 rounded bg-violet-600"),
                ParityNode::empty_box("w-10 h-6 rounded bg-fuchsia-400"),
            ])),
            ("place-content-center", ParityNode::grid("w-full h-24 grid-cols-2 gap-1.5 place-content-center", vec![
                ParityNode::empty_box("w-10 h-6 rounded bg-violet-600"),
                ParityNode::empty_box("w-10 h-6 rounded bg-fuchsia-400"),
            ])),
            ("place-content-end", ParityNode::grid("w-full h-24 grid-cols-2 gap-1.5 place-content-end", vec![
                ParityNode::empty_box("w-10 h-6 rounded bg-violet-600"),
                ParityNode::empty_box("w-10 h-6 rounded bg-fuchsia-400"),
            ])),
        ])),
        PreviewSpec::util("util-place-items", compare_row(vec![
            ("place-items-start", ParityNode::grid("w-full h-24 grid-cols-2 gap-1.5 place-items-start", vec![
                ParityNode::empty_box("w-8 h-8 rounded bg-violet-600"),
                ParityNode::empty_box("w-8 h-8 rounded bg-fuchsia-400"),
            ])),
            ("place-items-center", ParityNode::grid("w-full h-24 grid-cols-2 gap-1.5 place-items-center", vec![
                ParityNode::empty_box("w-8 h-8 rounded bg-violet-600"),
                ParityNode::empty_box("w-8 h-8 rounded bg-fuchsia-400"),
            ])),
            ("place-items-end", ParityNode::grid("w-full h-24 grid-cols-2 gap-1.5 place-items-end", vec![
                ParityNode::empty_box("w-8 h-8 rounded bg-violet-600"),
                ParityNode::empty_box("w-8 h-8 rounded bg-fuchsia-400"),
            ])),
        ])),
        PreviewSpec::util("util-place-self", compare_row(vec![
            ("place-self-start / center / end", ParityNode::grid("w-full h-24 grid-cols-3 gap-2", vec![
                pill("start", "w-14 h-9 place-self-start rounded-lg bg-violet-600 flex items-center justify-center"),
                pill("center", "w-14 h-9 place-self-center rounded-lg bg-purple-500 flex items-center justify-center"),
                pill("end", "w-14 h-9 place-self-end rounded-lg bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
    ]
}

fn spacing_sizing_specs() -> Vec<PreviewSpec> {
    vec![
        // Section 3: Spacing (2)
        PreviewSpec::util("util-padding", compare_row(vec![
            ("p-2", ParityNode::box_with("p-2 bg-violet-500/25 border border-dashed border-violet-400/60 rounded-lg", pill("Box", "px-3 py-1.5 rounded bg-violet-600"))),
            ("p-4", ParityNode::box_with("p-4 bg-violet-500/25 border border-dashed border-violet-400/60 rounded-lg", pill("Box", "px-3 py-1.5 rounded bg-purple-500"))),
            ("p-6", ParityNode::box_with("p-6 bg-violet-500/25 border border-dashed border-violet-400/60 rounded-lg", pill("Box", "px-3 py-1.5 rounded bg-fuchsia-500"))),
        ])),
        PreviewSpec::util("util-margin", compare_row(vec![
            ("m-2", ParityNode::box_with("bg-fuchsia-400/15 border border-dashed border-fuchsia-300/45 rounded-lg", pill("m-2", "m-2 px-3 py-1.5 rounded bg-violet-600"))),
            ("m-4", ParityNode::box_with("bg-fuchsia-400/15 border border-dashed border-fuchsia-300/45 rounded-lg", pill("m-4", "m-4 px-3 py-1.5 rounded bg-purple-500"))),
            ("m-6", ParityNode::box_with("bg-fuchsia-400/15 border border-dashed border-fuchsia-300/45 rounded-lg", pill("m-6", "m-6 px-3 py-1.5 rounded bg-fuchsia-500"))),
        ])),
        // Section 4: Sizing (12)
        PreviewSpec::util("util-width", compare_row(vec![
            ("w-16 / w-28 / w-full", ParityNode::col("w-full gap-2", vec![
                pill("w-16", "w-16 h-6 rounded bg-violet-600 flex items-center justify-center"),
                pill("w-28", "w-28 h-6 rounded bg-purple-500 flex items-center justify-center"),
                pill("w-full", "w-full h-6 rounded bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-min-width", compare_row(vec![
            ("min-w-16 / min-w-28 / min-w-44", ParityNode::col("w-full gap-2 items-start", vec![
                pill("min-w-16", "min-w-16 h-6 px-2 rounded bg-violet-600 flex items-center justify-center"),
                pill("min-w-28", "min-w-28 h-6 px-2 rounded bg-purple-500 flex items-center justify-center"),
                pill("min-w-44", "min-w-44 h-6 px-2 rounded bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-max-width", compare_row(vec![
            ("max-w-24 / max-w-40 / max-w-full", ParityNode::col("w-full gap-2 items-start", vec![
                pill("max-w-24", "w-full max-w-24 h-6 rounded bg-violet-600 flex items-center justify-center"),
                pill("max-w-40", "w-full max-w-40 h-6 rounded bg-purple-500 flex items-center justify-center"),
                pill("max-w-full", "w-full max-w-full h-6 rounded bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-height", compare_row(vec![
            ("h-8 / h-14 / h-24", ParityNode::row("gap-3 items-end", vec![
                pill("h-8", "w-14 h-8 rounded bg-violet-600 flex items-center justify-center"),
                pill("h-14", "w-14 h-14 rounded bg-purple-500 flex items-center justify-center"),
                pill("h-24", "w-14 h-24 rounded bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-min-height", compare_row(vec![
            ("min-h-8 / min-h-14 / min-h-24", ParityNode::row("gap-3 items-end", vec![
                pill("8", "w-16 min-h-8 rounded bg-violet-600 flex items-center justify-center"),
                pill("14", "w-16 min-h-14 rounded bg-purple-500 flex items-center justify-center"),
                pill("24", "w-16 min-h-24 rounded bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-max-height", compare_row(vec![
            ("max-h-10 / max-h-16 / max-h-24", ParityNode::row("gap-3 items-end", vec![
                pill("10", "w-16 h-24 max-h-10 rounded bg-violet-600 flex items-center justify-center"),
                pill("16", "w-16 h-24 max-h-16 rounded bg-purple-500 flex items-center justify-center"),
                pill("24", "w-16 h-24 max-h-24 rounded bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-inline-size", compare_row(vec![
            ("inline-16 / inline-32 / inline-full", ParityNode::col("w-full gap-2 items-start", vec![
                pill("inline-16", "inline-16 h-6 rounded bg-violet-600 flex items-center justify-center"),
                pill("inline-32", "inline-32 h-6 rounded bg-purple-500 flex items-center justify-center"),
                pill("inline-full", "inline-full h-6 rounded bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-min-inline-size", compare_row(vec![
            ("min-inline-16 / min-inline-32 / min-inline-48", ParityNode::col("w-full gap-2 items-start", vec![
                pill("16", "min-inline-16 h-6 px-2 rounded bg-violet-600 flex items-center justify-center"),
                pill("32", "min-inline-32 h-6 px-2 rounded bg-purple-500 flex items-center justify-center"),
                pill("48", "min-inline-48 h-6 px-2 rounded bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-max-inline-size", compare_row(vec![
            ("max-inline-24 / max-inline-40 / max-inline-full", ParityNode::col("w-full gap-2 items-start", vec![
                pill("24", "inline-full max-inline-24 h-6 rounded bg-violet-600 flex items-center justify-center"),
                pill("40", "inline-full max-inline-40 h-6 rounded bg-purple-500 flex items-center justify-center"),
                pill("full", "inline-full max-inline-full h-6 rounded bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-block-size", compare_row(vec![
            ("block-8 / block-14 / block-24", ParityNode::row("gap-3 items-end", vec![
                pill("8", "w-14 block-8 rounded bg-violet-600 flex items-center justify-center"),
                pill("14", "w-14 block-14 rounded bg-purple-500 flex items-center justify-center"),
                pill("24", "w-14 block-24 rounded bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-min-block-size", compare_row(vec![
            ("min-block-8 / min-block-14 / min-block-24", ParityNode::row("gap-3 items-end", vec![
                pill("8", "w-14 min-block-8 rounded bg-violet-600 flex items-center justify-center"),
                pill("14", "w-14 min-block-14 rounded bg-purple-500 flex items-center justify-center"),
                pill("24", "w-14 min-block-24 rounded bg-fuchsia-500 flex items-center justify-center"),
            ])),
        ])),
        PreviewSpec::util("util-max-block-size", compare_row(vec![
            ("max-block-10 / max-block-16 / max-block-24", ParityNode::row("gap-3 items-end", vec![
                pill("10", "w-14 block-24 max-block-10 rounded bg-violet-600 flex items-center justify-center"),
                pill("16", "w-14 block-24 max-block-16 rounded bg-purple-500 flex items-center justify-center"),
                pill("24", "w-14 block-24 max-block-24 rounded bg-fuchsia-500 flex items-center justify-center"),
            ])),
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
