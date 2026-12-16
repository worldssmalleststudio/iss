//! Real `iced_tiny_skia` previews for Sections 8-9 (Effects, Filters: 30 static utilities).
//!
//! Styled with the dual-theme Kibby & WSS Studio Surface system (`studio_theme.rs`, `680x240` logical).
//! Utilities promoted to live WASM or multi-frame (`box-shadow`, `opacity`, `filter-blur`,
//! `backdrop-filter-blur`) are intentionally omitted here so zero orphan files exist.

use crate::fixtures::ParityNode;

use super::studio_theme::{studio_backdrop_art, studio_color_art, studio_icon_shield};
use super::{compare_row, PreviewSpec};

fn backdrop_tile(glass_cls: &'static str) -> ParityNode {
    studio_backdrop_art(
        "w-40 h-24 isolate rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 shadow-sm",
        glass_cls,
        None,
    )
}

fn filter_card(cls: &'static str) -> ParityNode {
    studio_color_art(0, cls)
}

fn mask_stage(inner: ParityNode) -> ParityNode {
    ParityNode::stack(
        "w-40 h-22 rounded-xl overflow-hidden bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10",
        vec![
            ParityNode::row(
                "absolute inset-0",
                vec![
                    ParityNode::empty_box("flex-1 h-full border-r border-[#111622]/8 dark:border-white/6"),
                    ParityNode::empty_box("flex-1 h-full border-r border-[#111622]/8 dark:border-white/6 bg-[#111622]/4 dark:bg-white/4"),
                    ParityNode::empty_box("flex-1 h-full border-r border-[#111622]/8 dark:border-white/6"),
                    ParityNode::empty_box("flex-1 h-full border-r border-[#111622]/8 dark:border-white/6 bg-[#111622]/4 dark:bg-white/4"),
                    ParityNode::empty_box("flex-1 h-full"),
                ],
            ),
            ParityNode::box_with("absolute inset-0 flex items-center justify-center", inner),
        ],
    )
}

fn effects_specs() -> Vec<PreviewSpec> {
    vec![
        PreviewSpec::util("util-text-shadow", compare_row(vec![
            ("text-shadow-sm", ParityNode::box_with("px-4 py-3 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10", ParityNode::text("Shadow sm", "text-base font-bold text-[#111622] dark:text-[#F0F3F9] text-shadow-sm"))),
            ("text-shadow-md", ParityNode::box_with("px-4 py-3 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10", ParityNode::text("Shadow md", "text-base font-bold text-[#111622] dark:text-[#F0F3F9] text-shadow-md text-shadow-sky-600/45"))),
            ("text-shadow-lg", ParityNode::box_with("px-4 py-3 rounded-xl bg-[#0F172A] border border-white/12", ParityNode::text("Sky Glow", "text-base font-bold text-white text-shadow-lg text-shadow-sky-400/80"))),
        ])),
        PreviewSpec::util("util-mix-blend-mode", compare_row(vec![
            ("mix-blend-multiply", ParityNode::stack("w-36 h-24 isolate bg-[#F8FAFC] rounded-xl overflow-hidden border border-[#111622]/10", vec![
                ParityNode::empty_box("absolute top-4 left-7 w-14 h-14 rounded-full bg-[#B4620E]"),
                ParityNode::empty_box("absolute top-6 left-15 w-14 h-14 rounded-full bg-[#64748B] mix-blend-multiply"),
            ])),
            ("mix-blend-screen", ParityNode::stack("w-36 h-24 isolate bg-[#0F172A] rounded-xl overflow-hidden border border-white/10", vec![
                ParityNode::empty_box("absolute top-4 left-7 w-14 h-14 rounded-full bg-[#1E78B8]"),
                ParityNode::empty_box("absolute top-6 left-15 w-14 h-14 rounded-full bg-[#6CB8EB] mix-blend-screen"),
            ])),
            ("mix-blend-difference", ParityNode::stack("w-36 h-24 isolate bg-[#1E293B] rounded-xl overflow-hidden border border-white/10", vec![
                ParityNode::empty_box("absolute top-4 left-7 w-14 h-14 rounded-full bg-[#F8FAFC]"),
                ParityNode::empty_box("absolute top-6 left-15 w-14 h-14 rounded-full bg-[#1E78B8] mix-blend-difference"),
            ])),
        ])),
        PreviewSpec::util("util-background-blend-mode", compare_row(vec![
            ("bg-blend-multiply", ParityNode::empty_box("w-36 h-24 rounded-xl border border-[#111622]/10 dark:border-white/10 bg-[#0284C7] bg-linear-to-br from-[#F8FAFC] to-[#E5A85C] bg-blend-multiply bg-origin-border")),
            ("bg-blend-screen", ParityNode::empty_box("w-36 h-24 rounded-xl border border-[#111622]/10 dark:border-white/10 bg-[#0F355C] bg-linear-to-br from-[#38BDF8] to-[#E5A85C] bg-blend-screen bg-origin-border")),
            ("bg-blend-overlay", ParityNode::empty_box("w-36 h-24 rounded-xl border border-[#111622]/10 dark:border-white/10 bg-[#B4620E] bg-linear-to-br from-[#1E78B8] to-[#0F172A] bg-blend-overlay bg-origin-border")),
        ])),
        PreviewSpec::util("util-mask-clip", compare_row(vec![
            ("mask-clip-border", mask_stage(studio_color_art(0, "w-36 h-20 p-2.5 border-4 border-[#E5A85C] rounded-xl overflow-hidden mask-r-from-45% mask-clip-border"))),
            ("mask-clip-content", mask_stage(studio_color_art(0, "w-36 h-20 p-2.5 border-4 border-[#E5A85C] rounded-xl overflow-hidden mask-r-from-45% mask-clip-content"))),
        ])),
        PreviewSpec::util("util-mask-composite", compare_row(vec![
            ("mask-add", mask_stage(studio_color_art(1, "w-36 h-20 rounded-xl overflow-hidden mask-b-from-40% mask-add"))),
            ("mask-intersect", mask_stage(studio_color_art(1, "w-36 h-20 rounded-xl overflow-hidden mask-b-from-40% mask-r-from-40% mask-intersect"))),
        ])),
        PreviewSpec::util("util-mask-image", compare_row(vec![
            ("mask-b-from-45%", mask_stage(studio_color_art(2, "w-36 h-20 rounded-xl overflow-hidden mask-b-from-45%"))),
            ("mask-r-from-45%", mask_stage(studio_color_art(2, "w-36 h-20 rounded-xl overflow-hidden mask-r-from-45%"))),
            ("mask-radial", mask_stage(studio_color_art(2, "w-36 h-20 rounded-xl overflow-hidden mask-radial-from-50%"))),
        ])),
        // Flagged fix: opaque white-to-black gradient separates alpha (fully visible) vs luminance (fades)
        PreviewSpec::util("util-mask-mode", compare_row(vec![
            ("mask-alpha", mask_stage(studio_color_art(0, "w-36 h-20 rounded-xl overflow-hidden mask-r-from-white mask-r-to-black mask-alpha"))),
            ("mask-luminance", mask_stage(studio_color_art(0, "w-36 h-20 rounded-xl overflow-hidden mask-r-from-white mask-r-to-black mask-luminance"))),
        ])),
        PreviewSpec::util("util-mask-origin", compare_row(vec![
            ("mask-origin-border", mask_stage(studio_color_art(1, "w-36 h-20 p-2.5 border-4 border-[#111622]/25 dark:border-white/30 rounded-xl overflow-hidden mask-b-from-45% mask-origin-border"))),
            ("mask-origin-content", mask_stage(studio_color_art(1, "w-36 h-20 p-2.5 border-4 border-[#111622]/25 dark:border-white/30 rounded-xl overflow-hidden mask-b-from-45% mask-origin-content"))),
        ])),
        // Flagged fix: compact 56x56 spotlight visibly shifts left / center / right (>= 2.5% diff)
        PreviewSpec::util("util-mask-position", compare_row(vec![
            ("mask-left", mask_stage(studio_color_art(0, "w-36 h-20 rounded-xl overflow-hidden mask-radial-from-55% mask-radial-to-70% mask-size-[56px_56px] mask-no-repeat mask-left"))),
            ("mask-center", mask_stage(studio_color_art(0, "w-36 h-20 rounded-xl overflow-hidden mask-radial-from-55% mask-radial-to-70% mask-size-[56px_56px] mask-no-repeat mask-center"))),
            ("mask-right", mask_stage(studio_color_art(0, "w-36 h-20 rounded-xl overflow-hidden mask-radial-from-55% mask-radial-to-70% mask-size-[56px_56px] mask-no-repeat mask-right"))),
        ])),
        PreviewSpec::util("util-mask-repeat", compare_row(vec![
            ("mask-no-repeat", mask_stage(studio_color_art(0, "w-36 h-20 rounded-xl overflow-hidden mask-radial-from-55% mask-size-[48px_48px] mask-no-repeat mask-center"))),
            ("mask-repeat", mask_stage(studio_color_art(0, "w-36 h-20 rounded-xl overflow-hidden mask-radial-from-55% mask-size-[32px_32px] mask-repeat"))),
        ])),
        // Flagged fix: real SVG circle mask (60x60) on wide 144x80 card so cover/contain/custom diverge >= 2.5%
        PreviewSpec::util("util-mask-size", compare_row(vec![
            ("mask-cover", mask_stage(studio_color_art(0, "w-36 h-20 rounded-xl overflow-hidden mask-[url('data:image/svg+xml,<svg%20xmlns=%27http://www.w3.org/2000/svg%27%20width=%2760%27%20height=%2760%27%20viewBox=%270%200%2060%2060%27><circle%20cx=%2730%27%20cy=%2730%27%20r=%2728%27%20fill=%27white%27/></svg>')] mask-no-repeat mask-center mask-cover"))),
            ("mask-contain", mask_stage(studio_color_art(0, "w-36 h-20 rounded-xl overflow-hidden mask-[url('data:image/svg+xml,<svg%20xmlns=%27http://www.w3.org/2000/svg%27%20width=%2760%27%20height=%2760%27%20viewBox=%270%200%2060%2060%27><circle%20cx=%2730%27%20cy=%2730%27%20r=%2728%27%20fill=%27white%27/></svg>')] mask-no-repeat mask-center mask-contain"))),
            ("mask-size-[44px_44px]", mask_stage(studio_color_art(0, "w-36 h-20 rounded-xl overflow-hidden mask-[url('data:image/svg+xml,<svg%20xmlns=%27http://www.w3.org/2000/svg%27%20width=%2760%27%20height=%2760%27%20viewBox=%270%200%2060%2060%27><circle%20cx=%2730%27%20cy=%2730%27%20r=%2728%27%20fill=%27white%27/></svg>')] mask-no-repeat mask-center mask-size-[44px_44px]"))),
        ])),
        // Flagged fix: opaque white-to-black mask so mask-type-alpha vs mask-type-luminance diverge >= 2.5%
        PreviewSpec::util("util-mask-type", compare_row(vec![
            ("mask-type-alpha", mask_stage(studio_color_art(2, "w-36 h-20 rounded-xl overflow-hidden mask-r-from-white mask-r-to-black mask-type-alpha"))),
            ("mask-type-luminance", mask_stage(studio_color_art(2, "w-36 h-20 rounded-xl overflow-hidden mask-r-from-white mask-r-to-black mask-type-luminance"))),
        ])),
    ]
}

fn filter_specs() -> Vec<PreviewSpec> {
    vec![
        PreviewSpec::util("util-filter", compare_row(vec![
            ("filter-none", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 filter-none")),
            ("blur-xs contrast-125", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 blur-xs contrast-125")),
            ("sepia saturate-150", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 sepia saturate-150")),
        ])),
        PreviewSpec::util("util-filter-brightness", compare_row(vec![
            ("brightness-50", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 brightness-50")),
            ("brightness-100", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 brightness-100")),
            ("brightness-150", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 brightness-150")),
        ])),
        PreviewSpec::util("util-filter-contrast", compare_row(vec![
            ("contrast-50", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 contrast-50")),
            ("contrast-100", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 contrast-100")),
            ("contrast-200", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 contrast-200")),
        ])),
        // Flagged fix: non-rectangular SVG shield showing shape-following drop-shadow on crisp ground
        PreviewSpec::util("util-filter-drop-shadow", compare_row(vec![
            ("drop-shadow-none", ParityNode::box_with("w-40 h-26 rounded-xl bg-[#F8FAFC] dark:bg-[#2A3244] flex items-center justify-center", ParityNode::svg(studio_icon_shield(), "w-18 h-18 fill-[#1E78B8] stroke-white stroke-[1.5] drop-shadow-none"))),
            ("drop-shadow-sky", ParityNode::box_with("w-40 h-26 rounded-xl bg-[#F8FAFC] dark:bg-[#2A3244] flex items-center justify-center", ParityNode::svg(studio_icon_shield(), "w-18 h-18 fill-[#1E78B8] stroke-white stroke-[1.5] drop-shadow-xl drop-shadow-sky-500/85"))),
            ("drop-shadow-amber", ParityNode::box_with("w-40 h-26 rounded-xl bg-[#F8FAFC] dark:bg-[#2A3244] flex items-center justify-center", ParityNode::svg(studio_icon_shield(), "w-18 h-18 fill-[#B4620E] stroke-white stroke-[1.5] drop-shadow-xl drop-shadow-amber-500/85"))),
        ])),
        PreviewSpec::util("util-filter-grayscale", compare_row(vec![
            ("grayscale-0", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 grayscale-0")),
            ("grayscale-50", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 grayscale-50")),
            ("grayscale", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 grayscale")),
        ])),
        PreviewSpec::util("util-filter-hue-rotate", compare_row(vec![
            ("hue-rotate-0", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 hue-rotate-0")),
            ("hue-rotate-90", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 hue-rotate-90")),
            ("hue-rotate-180", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 hue-rotate-180")),
        ])),
        PreviewSpec::util("util-filter-invert", compare_row(vec![
            ("invert-0", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 invert-0")),
            ("invert-50", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 invert-50")),
            ("invert", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 invert")),
        ])),
        PreviewSpec::util("util-filter-saturate", compare_row(vec![
            ("saturate-0", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 saturate-0")),
            ("saturate-100", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 saturate-100")),
            ("saturate-200", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 saturate-200")),
        ])),
        PreviewSpec::util("util-filter-sepia", compare_row(vec![
            ("sepia-0", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 sepia-0")),
            ("sepia-50", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 sepia-50")),
            ("sepia", filter_card("w-36 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 sepia")),
        ])),
        PreviewSpec::util("util-backdrop-filter", compare_row(vec![
            ("backdrop-filter-none", backdrop_tile("w-28 h-16 rounded-lg bg-white/35 dark:bg-[#10131A]/42 border border-white/40 backdrop-filter-none")),
            ("blur + saturate", backdrop_tile("w-28 h-16 rounded-lg bg-white/35 dark:bg-[#10131A]/42 border border-white/40 backdrop-blur-md backdrop-saturate-150")),
        ])),
        PreviewSpec::util("util-backdrop-filter-brightness", compare_row(vec![
            ("backdrop-brightness-50", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-brightness-50")),
            ("backdrop-brightness-100", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-brightness-100")),
            ("backdrop-brightness-150", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-brightness-150")),
        ])),
        PreviewSpec::util("util-backdrop-filter-contrast", compare_row(vec![
            ("backdrop-contrast-50", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-contrast-50")),
            ("backdrop-contrast-100", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-contrast-100")),
            ("backdrop-contrast-200", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-contrast-200")),
        ])),
        PreviewSpec::util("util-backdrop-filter-grayscale", compare_row(vec![
            ("backdrop-grayscale-0", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-grayscale-0")),
            ("backdrop-grayscale-50", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-grayscale-50")),
            ("backdrop-grayscale", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-grayscale")),
        ])),
        PreviewSpec::util("util-backdrop-filter-hue-rotate", compare_row(vec![
            ("backdrop-hue-rotate-0", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-hue-rotate-0")),
            ("backdrop-hue-rotate-90", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-hue-rotate-90")),
            ("backdrop-hue-rotate-180", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-hue-rotate-180")),
        ])),
        PreviewSpec::util("util-backdrop-filter-invert", compare_row(vec![
            ("backdrop-invert-0", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-invert-0")),
            ("backdrop-invert-50", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-invert-50")),
            ("backdrop-invert", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-invert")),
        ])),
        // Flagged fix: brightness-50 + blur-md opacity progression (zero neon green)
        PreviewSpec::util("util-backdrop-filter-opacity", compare_row(vec![
            ("backdrop-opacity-25", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-brightness-50 backdrop-blur-md backdrop-opacity-25")),
            ("backdrop-opacity-60", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-brightness-50 backdrop-blur-md backdrop-opacity-60")),
            ("backdrop-opacity-100", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-brightness-50 backdrop-blur-md backdrop-opacity-100")),
        ])),
        PreviewSpec::util("util-backdrop-filter-saturate", compare_row(vec![
            ("backdrop-saturate-0", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-saturate-0")),
            ("backdrop-saturate-100", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-saturate-100")),
            ("backdrop-saturate-200", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-saturate-200")),
        ])),
        PreviewSpec::util("util-backdrop-filter-sepia", compare_row(vec![
            ("backdrop-sepia-0", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-sepia-0")),
            ("backdrop-sepia-50", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-sepia-50")),
            ("backdrop-sepia", backdrop_tile("w-28 h-16 rounded-lg border border-white/35 backdrop-sepia")),
        ])),
    ]
}

pub fn specs() -> Vec<PreviewSpec> {
    let mut out = Vec::with_capacity(30);
    out.extend(effects_specs());
    out.extend(filter_specs());
    out
}
