//! Real `iced_tiny_skia` previews for Sections 8-9 (Effects, Filters: 34 utilities).
//!
//! Styled with the singular Royal Carbon Dusk studio system (`studio_theme.rs`).

use crate::fixtures::ParityNode;

use super::studio_theme::{studio_backdrop_art, studio_color_art, studio_specimen_tile};
use super::{compare_row, PreviewSpec};

fn backdrop_tile(glass_cls: &'static str) -> ParityNode {
    studio_backdrop_art(
        "w-32 h-20 isolate rounded-xl overflow-hidden border border-white/10 shadow-md",
        glass_cls,
        None,
    )
}

fn filter_card(cls: &'static str) -> ParityNode {
    studio_color_art(1, cls)
}

fn effects_specs() -> Vec<PreviewSpec> {
    vec![
        PreviewSpec::util("util-box-shadow", compare_row(vec![
            ("shadow-sm", ParityNode::box_with("w-30 h-20 rounded-xl bg-[#111113] flex items-center justify-center", ParityNode::box_with("w-20 h-11 rounded-lg bg-[#252236] border border-white/8 shadow-sm flex items-center justify-center", ParityNode::text("sm", "font-mono text-[10px] text-[#a1a1aa]")))),
            ("shadow-2xl", ParityNode::box_with("w-30 h-20 rounded-xl bg-[#111113] flex items-center justify-center", ParityNode::box_with("w-20 h-11 rounded-lg bg-[#252236] border border-white/10 shadow-2xl flex items-center justify-center", ParityNode::text("2xl", "font-mono text-[10px] text-[#f4f4f5]")))),
            ("shadow-orange-500/50", ParityNode::box_with("w-30 h-20 rounded-xl bg-[#111113] flex items-center justify-center", ParityNode::box_with("w-20 h-11 rounded-lg bg-orange-600 border border-orange-400/35 shadow-xl shadow-orange-500/55 flex items-center justify-center", ParityNode::text("glow", "font-mono text-[10px] font-semibold text-white")))),
        ])),
        PreviewSpec::util("util-text-shadow", compare_row(vec![
            ("text-shadow-sm", ParityNode::box_with("px-3 py-2 rounded-xl bg-[#1c1c1f] border border-white/8", ParityNode::text("Dusk", "text-base font-bold text-[#f4f4f5] text-shadow-sm"))),
            ("text-shadow-md", ParityNode::box_with("px-3 py-2 rounded-xl bg-[#1c1c1f] border border-white/8", ParityNode::text("Carbon", "text-base font-bold text-white text-shadow-md text-shadow-orange-500/80"))),
            ("text-shadow-lg", ParityNode::box_with("px-3 py-2 rounded-xl bg-[#1c1c1f] border border-white/8", ParityNode::text("Luminous", "text-base font-bold text-white text-shadow-lg text-shadow-amber-400/75"))),
        ])),
        PreviewSpec::util("util-opacity", compare_row(vec![
            ("opacity-25", studio_specimen_tile(0, "w-24 h-16 rounded-xl overflow-hidden border border-white/15 opacity-25 shadow-md")),
            ("opacity-60", studio_specimen_tile(0, "w-24 h-16 rounded-xl overflow-hidden border border-white/15 opacity-60 shadow-md")),
            ("opacity-100", studio_specimen_tile(0, "w-24 h-16 rounded-xl overflow-hidden border border-white/15 opacity-100 shadow-md")),
        ])),
        PreviewSpec::util("util-mix-blend-mode", compare_row(vec![
            ("mix-blend-multiply", ParityNode::stack("w-28 h-20 isolate bg-[#e6dff5] rounded-xl overflow-hidden", vec![
                ParityNode::empty_box("absolute top-3 left-5 w-11 h-11 rounded-full bg-orange-600"),
                ParityNode::empty_box("absolute top-5 left-11 w-11 h-11 rounded-full bg-amber-400 mix-blend-multiply"),
            ])),
            ("mix-blend-screen", ParityNode::stack("w-28 h-20 isolate bg-[#111113] rounded-xl overflow-hidden border border-white/8", vec![
                ParityNode::empty_box("absolute top-3 left-5 w-11 h-11 rounded-full bg-orange-600"),
                ParityNode::empty_box("absolute top-5 left-11 w-11 h-11 rounded-full bg-amber-300 mix-blend-screen"),
            ])),
            ("mix-blend-difference", ParityNode::stack("w-28 h-20 isolate bg-[#1c1c1f] rounded-xl overflow-hidden border border-white/8", vec![
                ParityNode::empty_box("absolute top-3 left-5 w-11 h-11 rounded-full bg-amber-200"),
                ParityNode::empty_box("absolute top-5 left-11 w-11 h-11 rounded-full bg-orange-500 mix-blend-difference"),
            ])),
        ])),
        PreviewSpec::util("util-background-blend-mode", compare_row(vec![
            ("bg-blend-multiply", ParityNode::empty_box("w-28 h-20 rounded-xl border border-white/10 bg-orange-500 bg-linear-to-br from-amber-200 to-sky-600 bg-blend-multiply")),
            ("bg-blend-screen", ParityNode::empty_box("w-28 h-20 rounded-xl border border-white/10 bg-orange-800 bg-linear-to-br from-amber-300 to-sky-400 bg-blend-screen")),
            ("bg-blend-overlay", ParityNode::empty_box("w-28 h-20 rounded-xl border border-white/10 bg-amber-400 bg-linear-to-br from-orange-700 to-sky-900 bg-blend-overlay")),
        ])),
        PreviewSpec::util("util-mask-clip", compare_row(vec![
            ("mask-clip-border", studio_color_art(0, "w-26 h-16 p-2 border-4 border-amber-300/60 rounded-xl overflow-hidden mask-r-from-45% mask-clip-border")),
            ("mask-clip-content", studio_color_art(0, "w-26 h-16 p-2 border-4 border-amber-300/60 rounded-xl overflow-hidden mask-r-from-45% mask-clip-content")),
        ])),
        PreviewSpec::util("util-mask-composite", compare_row(vec![
            ("mask-add", studio_color_art(1, "w-28 h-20 rounded-xl overflow-hidden mask-b-from-40% mask-add")),
            ("mask-intersect", studio_color_art(1, "w-28 h-20 rounded-xl overflow-hidden mask-b-from-40% mask-r-from-40% mask-intersect")),
        ])),
        PreviewSpec::util("util-mask-image", compare_row(vec![
            ("mask-b-from-45%", studio_color_art(2, "w-28 h-20 rounded-xl overflow-hidden mask-b-from-45%")),
            ("mask-r-from-45%", studio_color_art(2, "w-28 h-20 rounded-xl overflow-hidden mask-r-from-45%")),
            ("mask-radial", studio_color_art(2, "w-28 h-20 rounded-xl overflow-hidden mask-radial-from-50%")),
        ])),
        PreviewSpec::util("util-mask-mode", compare_row(vec![
            ("mask-alpha", studio_color_art(3, "w-28 h-20 rounded-xl overflow-hidden mask-r-from-40% mask-alpha")),
            ("mask-luminance", studio_color_art(3, "w-28 h-20 rounded-xl overflow-hidden mask-r-from-40% mask-luminance")),
        ])),
        PreviewSpec::util("util-mask-origin", compare_row(vec![
            ("mask-origin-border", studio_color_art(4, "w-26 h-16 p-2 border-4 border-white/30 rounded-xl overflow-hidden mask-b-from-45% mask-origin-border")),
            ("mask-origin-content", studio_color_art(4, "w-26 h-16 p-2 border-4 border-white/30 rounded-xl overflow-hidden mask-b-from-45% mask-origin-content")),
        ])),
        PreviewSpec::util("util-mask-position", compare_row(vec![
            ("mask-left", studio_color_art(5, "w-28 h-20 rounded-xl overflow-hidden mask-radial-from-45% mask-left")),
            ("mask-center", studio_color_art(5, "w-28 h-20 rounded-xl overflow-hidden mask-radial-from-45% mask-center")),
            ("mask-right", studio_color_art(5, "w-28 h-20 rounded-xl overflow-hidden mask-radial-from-45% mask-right")),
        ])),
        PreviewSpec::util("util-mask-repeat", compare_row(vec![
            ("mask-no-repeat", studio_color_art(0, "w-28 h-20 rounded-xl overflow-hidden mask-radial-from-50% mask-size-[48px_48px] mask-no-repeat")),
            ("mask-repeat", studio_color_art(0, "w-28 h-20 rounded-xl overflow-hidden mask-radial-from-50% mask-size-[32px_32px] mask-repeat")),
        ])),
        PreviewSpec::util("util-mask-size", compare_row(vec![
            ("mask-cover", studio_color_art(1, "w-28 h-20 rounded-xl overflow-hidden mask-radial-from-50% mask-cover")),
            ("mask-contain", studio_color_art(1, "w-28 h-20 rounded-xl overflow-hidden mask-radial-from-50% mask-contain")),
        ])),
        PreviewSpec::util("util-mask-type", compare_row(vec![
            ("mask-type-alpha", studio_color_art(2, "w-28 h-20 rounded-xl overflow-hidden mask-b-from-40% mask-type-alpha")),
            ("mask-type-luminance", studio_color_art(2, "w-28 h-20 rounded-xl overflow-hidden mask-b-from-40% mask-type-luminance")),
        ])),
    ]
}

fn filter_specs() -> Vec<PreviewSpec> {
    vec![
        PreviewSpec::util("util-filter", compare_row(vec![
            ("filter-none", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 filter-none")),
            ("blur-xs contrast-125", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 blur-xs contrast-125")),
            ("sepia saturate-150", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 sepia saturate-150")),
        ])),
        PreviewSpec::util("util-filter-blur", compare_row(vec![
            ("blur-none", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 blur-none")),
            ("blur-xs", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 blur-xs")),
            ("blur-sm", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 blur-sm")),
        ])),
        PreviewSpec::util("util-filter-brightness", compare_row(vec![
            ("brightness-50", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 brightness-50")),
            ("brightness-100", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 brightness-100")),
            ("brightness-150", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 brightness-150")),
        ])),
        PreviewSpec::util("util-filter-contrast", compare_row(vec![
            ("contrast-50", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 contrast-50")),
            ("contrast-100", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 contrast-100")),
            ("contrast-200", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 contrast-200")),
        ])),
        PreviewSpec::util("util-filter-drop-shadow", compare_row(vec![
            ("drop-shadow-sm", ParityNode::box_with("w-24 h-14 rounded-xl bg-[#1c1c1f] border border-white/10 drop-shadow-sm flex items-center justify-center", ParityNode::text("sm", "font-mono text-[10px] font-semibold text-[#fdba74]"))),
            ("drop-shadow-lg", ParityNode::box_with("w-24 h-14 rounded-xl bg-orange-600 border border-orange-400/35 drop-shadow-lg drop-shadow-amber-400/60 flex items-center justify-center", ParityNode::text("lg", "font-mono text-[10px] font-semibold text-white"))),
            ("drop-shadow-xl", ParityNode::box_with("w-24 h-14 rounded-xl bg-orange-600 border border-amber-300/40 drop-shadow-xl drop-shadow-orange-400/75 flex items-center justify-center", ParityNode::text("xl", "font-mono text-[10px] font-semibold text-white"))),
        ])),
        PreviewSpec::util("util-filter-grayscale", compare_row(vec![
            ("grayscale-0", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 grayscale-0")),
            ("grayscale-50", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 grayscale-50")),
            ("grayscale", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 grayscale")),
        ])),
        PreviewSpec::util("util-filter-hue-rotate", compare_row(vec![
            ("hue-rotate-0", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 hue-rotate-0")),
            ("hue-rotate-90", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 hue-rotate-90")),
            ("hue-rotate-180", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 hue-rotate-180")),
        ])),
        PreviewSpec::util("util-filter-invert", compare_row(vec![
            ("invert-0", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 invert-0")),
            ("invert-50", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 invert-50")),
            ("invert", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 invert")),
        ])),
        PreviewSpec::util("util-filter-saturate", compare_row(vec![
            ("saturate-0", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 saturate-0")),
            ("saturate-100", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 saturate-100")),
            ("saturate-200", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 saturate-200")),
        ])),
        PreviewSpec::util("util-filter-sepia", compare_row(vec![
            ("sepia-0", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 sepia-0")),
            ("sepia-50", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 sepia-50")),
            ("sepia", filter_card("w-28 h-20 rounded-xl overflow-hidden border border-white/10 sepia")),
        ])),
        PreviewSpec::util("util-backdrop-filter", compare_row(vec![
            ("backdrop-filter-none", backdrop_tile("w-full h-full rounded-lg bg-[#111113]/42 border border-white/20 backdrop-filter-none")),
            ("blur + saturate", backdrop_tile("w-full h-full rounded-lg bg-[#111113]/42 border border-white/20 backdrop-blur-md backdrop-saturate-150")),
        ])),
        PreviewSpec::util("util-backdrop-filter-blur", compare_row(vec![
            ("backdrop-blur-none", backdrop_tile("w-full h-full rounded-lg bg-[#111113]/45 border border-white/20 backdrop-blur-none")),
            ("backdrop-blur-sm", backdrop_tile("w-full h-full rounded-lg bg-[#111113]/45 border border-white/20 backdrop-blur-sm")),
            ("backdrop-blur-xl", backdrop_tile("w-full h-full rounded-lg bg-[#111113]/45 border border-white/20 backdrop-blur-xl")),
        ])),
        PreviewSpec::util("util-backdrop-filter-brightness", compare_row(vec![
            ("backdrop-brightness-50", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-brightness-50")),
            ("backdrop-brightness-100", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-brightness-100")),
            ("backdrop-brightness-150", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-brightness-150")),
        ])),
        PreviewSpec::util("util-backdrop-filter-contrast", compare_row(vec![
            ("backdrop-contrast-50", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-contrast-50")),
            ("backdrop-contrast-100", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-contrast-100")),
            ("backdrop-contrast-200", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-contrast-200")),
        ])),
        PreviewSpec::util("util-backdrop-filter-grayscale", compare_row(vec![
            ("backdrop-grayscale-0", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-grayscale-0")),
            ("backdrop-grayscale-50", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-grayscale-50")),
            ("backdrop-grayscale", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-grayscale")),
        ])),
        PreviewSpec::util("util-backdrop-filter-hue-rotate", compare_row(vec![
            ("backdrop-hue-rotate-0", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-hue-rotate-0")),
            ("backdrop-hue-rotate-90", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-hue-rotate-90")),
            ("backdrop-hue-rotate-180", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-hue-rotate-180")),
        ])),
        PreviewSpec::util("util-backdrop-filter-invert", compare_row(vec![
            ("backdrop-invert-0", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-invert-0")),
            ("backdrop-invert-50", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-invert-50")),
            ("backdrop-invert", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-invert")),
        ])),
        PreviewSpec::util("util-backdrop-filter-opacity", compare_row(vec![
            ("backdrop-opacity-25", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-invert backdrop-opacity-25")),
            ("backdrop-opacity-60", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-invert backdrop-opacity-60")),
            ("backdrop-opacity-100", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-invert backdrop-opacity-100")),
        ])),
        PreviewSpec::util("util-backdrop-filter-saturate", compare_row(vec![
            ("backdrop-saturate-0", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-saturate-0")),
            ("backdrop-saturate-100", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-saturate-100")),
            ("backdrop-saturate-200", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-saturate-200")),
        ])),
        PreviewSpec::util("util-backdrop-filter-sepia", compare_row(vec![
            ("backdrop-sepia-0", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-sepia-0")),
            ("backdrop-sepia-50", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-sepia-50")),
            ("backdrop-sepia", backdrop_tile("w-full h-full rounded-lg border border-white/20 backdrop-sepia")),
        ])),
    ]
}

pub fn specs() -> Vec<PreviewSpec> {
    let mut out = Vec::with_capacity(34);
    out.extend(effects_specs());
    out.extend(filter_specs());
    out
}
