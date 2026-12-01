//! Real `iced_tiny_skia` previews for Sections 8-9 (Effects, Filters: 34 utilities).

use crate::fixtures::ParityNode;

use super::{compare_row, PreviewSpec};

fn backdrop_tile(glass_cls: &'static str) -> ParityNode {
    ParityNode::stack(
        "w-32 h-20 isolate rounded-lg overflow-hidden bg-linear-to-br from-violet-600 via-fuchsia-500 to-sky-400",
        vec![
            ParityNode::empty_box("absolute top-1.5 left-2 w-10 h-10 rounded-full bg-amber-300"),
            ParityNode::empty_box("absolute bottom-1.5 right-2 w-12 h-7 rounded-md bg-emerald-400"),
            ParityNode::box_with(
                "absolute inset-0 flex items-center justify-center p-2",
                ParityNode::empty_box(glass_cls),
            ),
        ],
    )
}

fn filter_card(cls: &'static str) -> ParityNode {
    ParityNode::box_with(
        cls,
        ParityNode::test_image("w-full h-full object-cover"),
    )
}

fn effects_specs() -> Vec<PreviewSpec> {
    vec![
        PreviewSpec::util("util-box-shadow", compare_row(vec![
            ("shadow-sm", ParityNode::box_with("w-28 h-20 rounded-lg bg-[#e9e4f5] flex items-center justify-center", ParityNode::empty_box("w-16 h-10 rounded-lg bg-white shadow-sm"))),
            ("shadow-xl", ParityNode::box_with("w-28 h-20 rounded-lg bg-[#e9e4f5] flex items-center justify-center", ParityNode::empty_box("w-16 h-10 rounded-lg bg-white shadow-xl"))),
            ("shadow-violet-500/50", ParityNode::box_with("w-28 h-20 rounded-lg bg-[#161422] flex items-center justify-center", ParityNode::empty_box("w-16 h-10 rounded-lg bg-violet-600 shadow-lg shadow-violet-500/50"))),
        ])),
        PreviewSpec::util("util-text-shadow", compare_row(vec![
            ("text-shadow-sm", ParityNode::box_with("px-3 py-2 rounded-lg bg-[#ece8f6]", ParityNode::text("Glow", "text-base font-bold text-zinc-900 text-shadow-sm"))),
            ("text-shadow-md", ParityNode::text("Violet", "text-base font-bold text-white text-shadow-md text-shadow-violet-500/70")),
            ("text-shadow-lg", ParityNode::text("Orchid", "text-base font-bold text-white text-shadow-lg text-shadow-fuchsia-400/70")),
        ])),
        PreviewSpec::util("util-opacity", compare_row(vec![
            ("opacity-25", ParityNode::box_with("w-20 h-14 rounded-xl bg-violet-500 border-2 border-fuchsia-200 opacity-25 flex items-center justify-center", ParityNode::text("25%", "text-xs font-bold text-white"))),
            ("opacity-60", ParityNode::box_with("w-20 h-14 rounded-xl bg-violet-500 border-2 border-fuchsia-200 opacity-60 flex items-center justify-center", ParityNode::text("60%", "text-xs font-bold text-white"))),
            ("opacity-100", ParityNode::box_with("w-20 h-14 rounded-xl bg-violet-500 border-2 border-fuchsia-200 opacity-100 flex items-center justify-center", ParityNode::text("100%", "text-xs font-bold text-white"))),
        ])),
        PreviewSpec::util("util-mix-blend-mode", compare_row(vec![
            ("mix-blend-multiply", ParityNode::stack("w-28 h-20 isolate bg-zinc-200 rounded-lg", vec![
                ParityNode::empty_box("absolute top-3 left-5 w-11 h-11 rounded-full bg-violet-600"),
                ParityNode::empty_box("absolute top-5 left-11 w-11 h-11 rounded-full bg-fuchsia-400 mix-blend-multiply"),
            ])),
            ("mix-blend-screen", ParityNode::stack("w-28 h-20 isolate bg-zinc-950 rounded-lg", vec![
                ParityNode::empty_box("absolute top-3 left-5 w-11 h-11 rounded-full bg-violet-600"),
                ParityNode::empty_box("absolute top-5 left-11 w-11 h-11 rounded-full bg-fuchsia-400 mix-blend-screen"),
            ])),
            ("mix-blend-difference", ParityNode::stack("w-28 h-20 isolate bg-zinc-800 rounded-lg", vec![
                ParityNode::empty_box("absolute top-3 left-5 w-11 h-11 rounded-full bg-amber-300"),
                ParityNode::empty_box("absolute top-5 left-11 w-11 h-11 rounded-full bg-violet-500 mix-blend-difference"),
            ])),
        ])),
        PreviewSpec::util("util-background-blend-mode", compare_row(vec![
            ("bg-blend-multiply", ParityNode::empty_box("w-28 h-20 rounded-lg bg-rose-500 bg-linear-to-br from-sky-400 to-amber-300 bg-blend-multiply")),
            ("bg-blend-screen", ParityNode::empty_box("w-28 h-20 rounded-lg bg-violet-700 bg-linear-to-br from-emerald-400 to-fuchsia-300 bg-blend-screen")),
            ("bg-blend-overlay", ParityNode::empty_box("w-28 h-20 rounded-lg bg-amber-500 bg-linear-to-br from-violet-600 to-sky-400 bg-blend-overlay")),
        ])),
        PreviewSpec::util("util-mask-clip", compare_row(vec![
            ("mask-clip-border", ParityNode::empty_box("w-24 h-16 p-2 border-4 border-fuchsia-300/60 rounded-lg bg-linear-to-r from-violet-600 to-fuchsia-300 mask-r-from-45% mask-clip-border")),
            ("mask-clip-content", ParityNode::empty_box("w-24 h-16 p-2 border-4 border-fuchsia-300/60 rounded-lg bg-linear-to-r from-violet-600 to-fuchsia-300 mask-r-from-45% mask-clip-content")),
        ])),
        PreviewSpec::util("util-mask-composite", compare_row(vec![
            ("mask-add", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-br from-violet-600 to-fuchsia-300 mask-b-from-40% mask-add")),
            ("mask-intersect", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-br from-violet-600 to-fuchsia-300 mask-b-from-40% mask-r-from-40% mask-intersect")),
        ])),
        PreviewSpec::util("util-mask-image", compare_row(vec![
            ("mask-b-from-45%", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-br from-violet-600 to-fuchsia-300 mask-b-from-45%")),
            ("mask-r-from-45%", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-br from-violet-600 to-fuchsia-300 mask-r-from-45%")),
            ("mask-radial", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-br from-violet-600 to-fuchsia-300 mask-radial-from-50%")),
        ])),
        PreviewSpec::util("util-mask-mode", compare_row(vec![
            ("mask-alpha", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-r from-violet-600 to-fuchsia-300 mask-r-from-40% mask-alpha")),
            ("mask-luminance", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-r from-violet-600 to-fuchsia-300 mask-r-from-40% mask-luminance")),
        ])),
        PreviewSpec::util("util-mask-origin", compare_row(vec![
            ("mask-origin-border", ParityNode::empty_box("w-24 h-16 p-2 border-4 border-white/35 rounded-lg bg-linear-to-br from-violet-600 to-fuchsia-300 mask-b-from-45% mask-origin-border")),
            ("mask-origin-content", ParityNode::empty_box("w-24 h-16 p-2 border-4 border-white/35 rounded-lg bg-linear-to-br from-violet-600 to-fuchsia-300 mask-b-from-45% mask-origin-content")),
        ])),
        PreviewSpec::util("util-mask-position", compare_row(vec![
            ("mask-left", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-r from-violet-600 to-fuchsia-300 mask-radial-from-45% mask-left")),
            ("mask-center", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-r from-violet-600 to-fuchsia-300 mask-radial-from-45% mask-center")),
            ("mask-right", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-r from-violet-600 to-fuchsia-300 mask-radial-from-45% mask-right")),
        ])),
        PreviewSpec::util("util-mask-repeat", compare_row(vec![
            ("mask-no-repeat", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-r from-violet-600 to-fuchsia-300 mask-radial-from-50% mask-size-[48px_48px] mask-no-repeat")),
            ("mask-repeat", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-r from-violet-600 to-fuchsia-300 mask-radial-from-50% mask-size-[32px_32px] mask-repeat")),
        ])),
        PreviewSpec::util("util-mask-size", compare_row(vec![
            ("mask-cover", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-br from-violet-600 to-fuchsia-300 mask-radial-from-50% mask-cover")),
            ("mask-contain", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-br from-violet-600 to-fuchsia-300 mask-radial-from-50% mask-contain")),
        ])),
        PreviewSpec::util("util-mask-type", compare_row(vec![
            ("mask-type-alpha", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-br from-violet-600 to-fuchsia-300 mask-b-from-40% mask-type-alpha")),
            ("mask-type-luminance", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-br from-violet-600 to-fuchsia-300 mask-b-from-40% mask-type-luminance")),
        ])),
    ]
}

fn filter_specs() -> Vec<PreviewSpec> {
    vec![
        PreviewSpec::util("util-filter", compare_row(vec![
            ("filter-none", filter_card("w-28 h-20 rounded-lg overflow-hidden filter-none")),
            ("blur-xs contrast-125", filter_card("w-28 h-20 rounded-lg overflow-hidden blur-xs contrast-125")),
            ("grayscale saturate-150", filter_card("w-28 h-20 rounded-lg overflow-hidden sepia saturate-150")),
        ])),
        PreviewSpec::util("util-filter-blur", compare_row(vec![
            ("blur-none", filter_card("w-28 h-20 rounded-lg overflow-hidden blur-none")),
            ("blur-xs", filter_card("w-28 h-20 rounded-lg overflow-hidden blur-xs")),
            ("blur-sm", filter_card("w-28 h-20 rounded-lg overflow-hidden blur-sm")),
        ])),
        PreviewSpec::util("util-filter-brightness", compare_row(vec![
            ("brightness-50", filter_card("w-28 h-20 rounded-lg overflow-hidden brightness-50")),
            ("brightness-100", filter_card("w-28 h-20 rounded-lg overflow-hidden brightness-100")),
            ("brightness-150", filter_card("w-28 h-20 rounded-lg overflow-hidden brightness-150")),
        ])),
        PreviewSpec::util("util-filter-contrast", compare_row(vec![
            ("contrast-50", filter_card("w-28 h-20 rounded-lg overflow-hidden contrast-50")),
            ("contrast-100", filter_card("w-28 h-20 rounded-lg overflow-hidden contrast-100")),
            ("contrast-200", filter_card("w-28 h-20 rounded-lg overflow-hidden contrast-200")),
        ])),
        PreviewSpec::util("util-filter-drop-shadow", compare_row(vec![
            ("drop-shadow-sm", ParityNode::box_with("w-24 h-16 rounded-xl bg-violet-600 drop-shadow-sm flex items-center justify-center", ParityNode::text("sm", "text-xs font-bold text-white"))),
            ("drop-shadow-lg", ParityNode::box_with("w-24 h-16 rounded-xl bg-violet-600 drop-shadow-lg drop-shadow-fuchsia-400/60 flex items-center justify-center", ParityNode::text("lg", "text-xs font-bold text-white"))),
            ("drop-shadow-xl", ParityNode::box_with("w-24 h-16 rounded-xl bg-violet-600 drop-shadow-xl drop-shadow-violet-400/70 flex items-center justify-center", ParityNode::text("xl", "text-xs font-bold text-white"))),
        ])),
        PreviewSpec::util("util-filter-grayscale", compare_row(vec![
            ("grayscale-0", filter_card("w-28 h-20 rounded-lg overflow-hidden grayscale-0")),
            ("grayscale-50", filter_card("w-28 h-20 rounded-lg overflow-hidden grayscale-50")),
            ("grayscale", filter_card("w-28 h-20 rounded-lg overflow-hidden grayscale")),
        ])),
        PreviewSpec::util("util-filter-hue-rotate", compare_row(vec![
            ("hue-rotate-0", filter_card("w-28 h-20 rounded-lg overflow-hidden hue-rotate-0")),
            ("hue-rotate-90", filter_card("w-28 h-20 rounded-lg overflow-hidden hue-rotate-90")),
            ("hue-rotate-180", filter_card("w-28 h-20 rounded-lg overflow-hidden hue-rotate-180")),
        ])),
        PreviewSpec::util("util-filter-invert", compare_row(vec![
            ("invert-0", filter_card("w-28 h-20 rounded-lg overflow-hidden invert-0")),
            ("invert-50", filter_card("w-28 h-20 rounded-lg overflow-hidden invert-50")),
            ("invert", filter_card("w-28 h-20 rounded-lg overflow-hidden invert")),
        ])),
        PreviewSpec::util("util-filter-saturate", compare_row(vec![
            ("saturate-0", filter_card("w-28 h-20 rounded-lg overflow-hidden saturate-0")),
            ("saturate-100", filter_card("w-28 h-20 rounded-lg overflow-hidden saturate-100")),
            ("saturate-200", filter_card("w-28 h-20 rounded-lg overflow-hidden saturate-200")),
        ])),
        PreviewSpec::util("util-filter-sepia", compare_row(vec![
            ("sepia-0", filter_card("w-28 h-20 rounded-lg overflow-hidden sepia-0")),
            ("sepia-50", filter_card("w-28 h-20 rounded-lg overflow-hidden sepia-50")),
            ("sepia", filter_card("w-28 h-20 rounded-lg overflow-hidden sepia")),
        ])),
        PreviewSpec::util("util-backdrop-filter", compare_row(vec![
            ("backdrop-filter-none", backdrop_tile("w-full h-full rounded-md bg-white/15 border border-white/25 backdrop-filter-none")),
            ("blur + saturate", backdrop_tile("w-full h-full rounded-md bg-white/15 border border-white/25 backdrop-blur-md backdrop-saturate-150")),
        ])),
        PreviewSpec::util("util-backdrop-filter-blur", compare_row(vec![
            ("backdrop-blur-none", backdrop_tile("w-full h-full rounded-md bg-[#120f1d]/45 border border-white/25 backdrop-blur-none")),
            ("backdrop-blur-sm", backdrop_tile("w-full h-full rounded-md bg-[#120f1d]/45 border border-white/25 backdrop-blur-sm")),
            ("backdrop-blur-xl", backdrop_tile("w-full h-full rounded-md bg-[#120f1d]/45 border border-white/25 backdrop-blur-xl")),
        ])),
        PreviewSpec::util("util-backdrop-filter-brightness", compare_row(vec![
            ("backdrop-brightness-50", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-brightness-50")),
            ("backdrop-brightness-100", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-brightness-100")),
            ("backdrop-brightness-150", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-brightness-150")),
        ])),
        PreviewSpec::util("util-backdrop-filter-contrast", compare_row(vec![
            ("backdrop-contrast-50", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-contrast-50")),
            ("backdrop-contrast-100", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-contrast-100")),
            ("backdrop-contrast-200", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-contrast-200")),
        ])),
        PreviewSpec::util("util-backdrop-filter-grayscale", compare_row(vec![
            ("backdrop-grayscale-0", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-grayscale-0")),
            ("backdrop-grayscale-50", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-grayscale-50")),
            ("backdrop-grayscale", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-grayscale")),
        ])),
        PreviewSpec::util("util-backdrop-filter-hue-rotate", compare_row(vec![
            ("backdrop-hue-rotate-0", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-hue-rotate-0")),
            ("backdrop-hue-rotate-90", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-hue-rotate-90")),
            ("backdrop-hue-rotate-180", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-hue-rotate-180")),
        ])),
        PreviewSpec::util("util-backdrop-filter-invert", compare_row(vec![
            ("backdrop-invert-0", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-invert-0")),
            ("backdrop-invert-50", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-invert-50")),
            ("backdrop-invert", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-invert")),
        ])),
        PreviewSpec::util("util-backdrop-filter-opacity", compare_row(vec![
            ("backdrop-opacity-25", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-invert backdrop-opacity-25")),
            ("backdrop-opacity-60", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-invert backdrop-opacity-60")),
            ("backdrop-opacity-100", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-invert backdrop-opacity-100")),
        ])),
        PreviewSpec::util("util-backdrop-filter-saturate", compare_row(vec![
            ("backdrop-saturate-0", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-saturate-0")),
            ("backdrop-saturate-100", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-saturate-100")),
            ("backdrop-saturate-200", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-saturate-200")),
        ])),
        PreviewSpec::util("util-backdrop-filter-sepia", compare_row(vec![
            ("backdrop-sepia-0", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-sepia-0")),
            ("backdrop-sepia-50", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-sepia-50")),
            ("backdrop-sepia", backdrop_tile("w-full h-full rounded-md border border-white/25 backdrop-sepia")),
        ])),
    ]
}

pub fn specs() -> Vec<PreviewSpec> {
    let mut out = Vec::with_capacity(34);
    out.extend(effects_specs());
    out.extend(filter_specs());
    out
}
