//! Multi-frame interactive real `iced_tiny_skia` preview sets for key utilities.
//!
//! All 63 frames share the singular Royal Orchid Dusk studio design system (`studio_theme.rs`).

use crate::fixtures::ParityNode;

use super::studio_theme::{
    studio_backdrop_art, studio_color_art, studio_frame_shell, studio_icon_layers,
    studio_icon_tile, studio_mini_deploy_card, studio_specimen_tile, studio_tile,
    studio_transform_ghost,
};
use super::PreviewSpec;

fn padding_frame(name: &'static str, outer_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        outer_cls,
        studio_mini_deploy_card(
            "w-[224px] px-3.5 py-2.5 gap-3 bg-[#1e1b2d] border border-white/10 rounded-xl shadow-lg items-center justify-between",
        ),
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn margin_frame(name: &'static str, inner_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        "bg-violet-500/12 border border-dashed border-violet-400/45 rounded-xl",
        studio_mini_deploy_card(inner_cls),
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn flex_dir_frame(name: &'static str, flex_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        "p-2.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/35",
        ParityNode::flex(
            flex_cls,
            vec![
                studio_tile("01", true, "w-14 h-9 rounded-lg bg-violet-600 border border-violet-400/35 shadow-md flex items-center justify-center"),
                studio_tile("02", false, "w-14 h-9 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                studio_tile("03", false, "w-14 h-9 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ],
        ),
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn justify_frame(name: &'static str, row_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        "w-full p-2.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/35",
        ParityNode::row(
            row_cls,
            vec![
                studio_tile("01", true, "w-14 h-10 rounded-lg bg-violet-600 border border-violet-400/35 shadow-md flex items-center justify-center"),
                studio_tile("02", false, "w-14 h-10 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                studio_tile("03", false, "w-14 h-10 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ],
        ),
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn items_frame(name: &'static str, row_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        "w-full h-full p-2.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/35",
        ParityNode::row(
            row_cls,
            vec![
                studio_tile("01", true, "w-14 h-9 rounded-lg bg-violet-600 border border-violet-400/35 shadow-md flex items-center justify-center"),
                studio_tile("02", false, "w-14 h-16 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                studio_tile("03", false, "w-14 h-11 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ],
        ),
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn gap_frame(name: &'static str, row_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        "p-2.5 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/35",
        ParityNode::row(
            row_cls,
            vec![
                studio_tile("01", true, "w-16 h-11 rounded-lg bg-violet-600 border border-violet-400/35 shadow-md flex items-center justify-center"),
                studio_tile("02", false, "w-16 h-11 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
                studio_tile("03", false, "w-16 h-11 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"),
            ],
        ),
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn radius_frame(name: &'static str, box_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = studio_specimen_tile(0, box_cls);
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn shadow_frame(name: &'static str, card_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        "w-full h-full bg-[#151320] rounded-xl flex items-center justify-center",
        ParityNode::row(
            card_cls,
            vec![
                studio_icon_tile(
                    studio_icon_layers(),
                    "w-8 h-8 rounded-lg bg-violet-500/20 border border-violet-400/35 flex items-center justify-center",
                    "w-4 h-4 fill-none stroke-[#c4b5fd] stroke-[1.8]",
                ),
                ParityNode::col(
                    "gap-0.5",
                    vec![
                        ParityNode::text("Elevated Surface", "text-[11px] font-semibold text-[#f2f0f7]"),
                        ParityNode::text("Royal Orchid Dusk", "font-mono text-[9px] text-[#a5a0b8]"),
                    ],
                ),
            ],
        ),
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn backdrop_blur_frame(name: &'static str, glass_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = studio_backdrop_art(
        "w-full h-full isolate rounded-xl overflow-hidden",
        glass_cls,
        Some("Frosted Glass"),
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn opacity_frame(name: &'static str, box_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::row(
        "gap-4 items-center",
        vec![
            studio_specimen_tile(0, box_cls),
            ParityNode::col(
                "w-28 h-16 px-3 rounded-xl bg-[#221f33] border border-white/8 justify-center gap-0.5",
                vec![
                    ParityNode::text("Reference", "text-[10px] font-semibold text-[#f2f0f7]"),
                    ParityNode::text("100% solid", "font-mono text-[9px] text-[#a5a0b8]"),
                ],
            ),
        ],
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn transform_frame(name: &'static str, box_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = studio_transform_ghost("w-40 h-24 items-center justify-center", box_cls, 1);
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn font_size_frame(name: &'static str, text_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::col(
        "w-full px-4 gap-1",
        vec![
            ParityNode::text("The quick brown fox jumps over the lazy dog.", text_cls),
            ParityNode::text("Compile-time validated Tailwind typography", "text-[10px] text-[#7e7894]"),
        ],
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn font_weight_frame(name: &'static str, text_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::col(
        "w-full px-4 gap-1",
        vec![
            ParityNode::text("Tailwind utilities for Rust Iced.", text_cls),
            ParityNode::text("Inter static font weight specimen", "text-[10px] text-[#7e7894]"),
        ],
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn bg_image_frame(name: &'static str, grad_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        grad_cls,
        ParityNode::box_with(
            "w-full h-full flex items-end p-2.5",
            ParityNode::box_with(
                "px-2 py-0.5 rounded-md bg-[#111018]/60 border border-white/10",
                ParityNode::text(badge, "font-mono text-[9px] text-[#f2f0f7]"),
            ),
        ),
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn border_style_frame(name: &'static str, box_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::col(
        box_cls,
        vec![
            ParityNode::text("Border Stroke", "text-xs font-semibold text-[#f2f0f7]"),
            ParityNode::text(badge, "font-mono text-[10px] text-[#c4b5fd]"),
        ],
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn filter_blur_frame(name: &'static str, blur_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = studio_color_art(4, blur_cls);
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

pub fn specs() -> Vec<PreviewSpec> {
    vec![
        // 1. padding (5 frames)
        padding_frame("padding-p2", "p-2 bg-violet-500/14 border border-dashed border-violet-400/45 rounded-xl", "p-2 · 8px"),
        padding_frame("padding-p4", "p-4 bg-violet-500/14 border border-dashed border-violet-400/45 rounded-xl", "p-4 · 16px"),
        padding_frame("padding-p6", "p-6 bg-violet-500/14 border border-dashed border-violet-400/45 rounded-xl", "p-6 · 24px"),
        padding_frame("padding-p8", "p-8 bg-violet-500/14 border border-dashed border-violet-400/45 rounded-xl", "p-8 · 32px"),
        padding_frame("padding-sides", "px-8 py-3 bg-violet-500/14 border border-dashed border-violet-400/45 rounded-xl", "px-8 py-3 · 32px / 12px"),
        // 2. margin (4 frames)
        margin_frame("margin-m2", "m-2 w-[224px] px-3.5 py-2.5 gap-3 bg-[#1e1b2d] border border-white/10 rounded-xl shadow-lg items-center justify-between", "m-2 · 8px"),
        margin_frame("margin-m4", "m-4 w-[224px] px-3.5 py-2.5 gap-3 bg-[#1e1b2d] border border-white/10 rounded-xl shadow-lg items-center justify-between", "m-4 · 16px"),
        margin_frame("margin-m6", "m-6 w-[224px] px-3.5 py-2.5 gap-3 bg-[#1e1b2d] border border-white/10 rounded-xl shadow-lg items-center justify-between", "m-6 · 24px"),
        margin_frame("margin-m8", "m-8 w-[224px] px-3.5 py-2.5 gap-3 bg-[#1e1b2d] border border-white/10 rounded-xl shadow-lg items-center justify-between", "m-8 · 32px"),
        // 3. flex-direction (3 frames)
        flex_dir_frame("flex-row", "flex-row gap-2.5 items-center", "flex-row"),
        flex_dir_frame("flex-row-reverse", "flex-row-reverse gap-2.5 items-center", "flex-row-reverse"),
        flex_dir_frame("flex-col", "flex-col gap-1.5 items-center", "flex-col"),
        // 4. justify-content (4 frames)
        justify_frame("justify-start", "w-full gap-2.5 justify-start items-center", "justify-start"),
        justify_frame("justify-center", "w-full gap-2.5 justify-center items-center", "justify-center"),
        justify_frame("justify-between", "w-full gap-2.5 justify-between items-center", "justify-between"),
        justify_frame("justify-end", "w-full gap-2.5 justify-end items-center", "justify-end"),
        // 5. align-items (3 frames)
        items_frame("items-start", "w-full h-full gap-3 justify-center items-start", "items-start"),
        items_frame("items-center", "w-full h-full gap-3 justify-center items-center", "items-center"),
        items_frame("items-end", "w-full h-full gap-3 justify-center items-end", "items-end"),
        // 6. gap (3 frames)
        gap_frame("gap-2", "gap-2 items-center", "gap-2 · 8px"),
        gap_frame("gap-4", "gap-4 items-center", "gap-4 · 16px"),
        gap_frame("gap-8", "gap-8 items-center", "gap-8 · 32px"),
        // 7. border-radius (4 frames)
        radius_frame("rounded-none", "w-44 h-20 rounded-none overflow-hidden border border-white/12 shadow-lg", "rounded-none"),
        radius_frame("rounded-md", "w-44 h-20 rounded-md overflow-hidden border border-white/12 shadow-lg", "rounded-md"),
        radius_frame("rounded-xl", "w-44 h-20 rounded-xl overflow-hidden border border-white/12 shadow-lg", "rounded-xl"),
        radius_frame("rounded-full", "w-44 h-20 rounded-full overflow-hidden border border-white/12 shadow-lg", "rounded-full"),
        // 8. box-shadow (4 frames)
        shadow_frame("shadow-sm", "px-4 py-3 gap-3 bg-[#221f33] border border-white/8 rounded-xl shadow-sm items-center", "shadow-sm"),
        shadow_frame("shadow-lg", "px-4 py-3 gap-3 bg-[#221f33] border border-white/8 rounded-xl shadow-lg items-center", "shadow-lg"),
        shadow_frame("shadow-2xl", "px-4 py-3 gap-3 bg-[#221f33] border border-white/8 rounded-xl shadow-2xl items-center", "shadow-2xl"),
        shadow_frame("shadow-violet", "px-4 py-3 gap-3 bg-[#221f33] border border-violet-400/35 rounded-xl shadow-xl shadow-violet-600/55 items-center", "shadow-xl shadow-violet-600/55"),
        // 9. backdrop-filter-blur (4 frames)
        backdrop_blur_frame("backdrop-blur-none", "w-56 h-20 rounded-xl bg-[#111018]/52 border border-white/18 backdrop-blur-none flex items-center justify-center", "backdrop-blur-none"),
        backdrop_blur_frame("backdrop-blur-sm", "w-56 h-20 rounded-xl bg-[#111018]/52 border border-white/18 backdrop-blur-sm flex items-center justify-center", "backdrop-blur-sm"),
        backdrop_blur_frame("backdrop-blur-md", "w-56 h-20 rounded-xl bg-[#111018]/52 border border-white/18 backdrop-blur-md flex items-center justify-center", "backdrop-blur-md"),
        backdrop_blur_frame("backdrop-blur-xl", "w-56 h-20 rounded-xl bg-[#111018]/52 border border-white/18 backdrop-blur-xl flex items-center justify-center", "backdrop-blur-xl"),
        // 10. opacity (4 frames)
        opacity_frame("opacity-25", "w-28 h-16 rounded-xl overflow-hidden border border-white/12 opacity-25 shadow-md", "opacity-25"),
        opacity_frame("opacity-50", "w-28 h-16 rounded-xl overflow-hidden border border-white/12 opacity-50 shadow-md", "opacity-50"),
        opacity_frame("opacity-75", "w-28 h-16 rounded-xl overflow-hidden border border-white/12 opacity-75 shadow-md", "opacity-75"),
        opacity_frame("opacity-100", "w-28 h-16 rounded-xl overflow-hidden border border-white/12 opacity-100 shadow-md", "opacity-100"),
        // 11. scale (4 frames)
        transform_frame("scale-75", "w-24 h-16 rounded-xl overflow-hidden border border-white/15 scale-75 shadow-lg", "scale-75"),
        transform_frame("scale-100", "w-24 h-16 rounded-xl overflow-hidden border border-white/15 scale-100 shadow-lg", "scale-100"),
        transform_frame("scale-110", "w-24 h-16 rounded-xl overflow-hidden border border-white/15 scale-110 shadow-lg", "scale-110"),
        transform_frame("scale-125", "w-24 h-16 rounded-xl overflow-hidden border border-white/15 scale-125 shadow-lg", "scale-125"),
        // 12. rotate (4 frames)
        transform_frame("rotate-0", "w-24 h-16 rounded-xl overflow-hidden border border-white/15 rotate-0 shadow-lg", "rotate-0"),
        transform_frame("rotate-6", "w-24 h-16 rounded-xl overflow-hidden border border-white/15 rotate-6 shadow-lg", "rotate-6"),
        transform_frame("rotate-12", "w-24 h-16 rounded-xl overflow-hidden border border-white/15 rotate-12 shadow-lg", "rotate-12"),
        transform_frame("rotate-45", "w-24 h-16 rounded-xl overflow-hidden border border-white/15 rotate-45 shadow-lg", "rotate-45"),
        // 13. font-size (4 frames)
        font_size_frame("text-xs", "text-xs font-medium text-[#f2f0f7]", "text-xs · 12px"),
        font_size_frame("text-sm", "text-sm font-medium text-[#f2f0f7]", "text-sm · 14px"),
        font_size_frame("text-lg", "text-lg font-medium text-[#f2f0f7]", "text-lg · 18px"),
        font_size_frame("text-2xl", "text-2xl font-semibold text-[#f2f0f7]", "text-2xl · 24px"),
        // 14. font-weight (4 frames)
        font_weight_frame("font-normal", "text-lg font-normal text-[#f2f0f7]", "font-normal · 400"),
        font_weight_frame("font-medium", "text-lg font-medium text-[#f2f0f7]", "font-medium · 500"),
        font_weight_frame("font-semibold", "text-lg font-semibold text-[#f2f0f7]", "font-semibold · 600"),
        font_weight_frame("font-bold", "text-lg font-bold text-[#f2f0f7]", "font-bold · 700"),
        // 15. background-image (4 frames)
        bg_image_frame("bg-grad-r", "w-80 h-24 rounded-xl overflow-hidden border border-white/10 bg-linear-to-r from-[#311b63] via-violet-500 to-fuchsia-200 shadow-lg", "bg-linear-to-r"),
        bg_image_frame("bg-grad-br", "w-80 h-24 rounded-xl overflow-hidden border border-white/10 bg-linear-to-br from-indigo-950 via-violet-600 to-fuchsia-200 shadow-lg", "bg-linear-to-br"),
        bg_image_frame("bg-grad-radial", "w-80 h-24 rounded-xl overflow-hidden border border-white/10 bg-radial from-fuchsia-200 via-violet-600 to-[#141122] shadow-lg", "bg-radial"),
        bg_image_frame("bg-grad-conic", "w-80 h-24 rounded-xl overflow-hidden border border-white/10 bg-conic from-violet-700 via-fuchsia-200 to-violet-700 shadow-lg", "bg-conic"),
        // 16. border-style (4 frames)
        border_style_frame("border-solid", "w-52 h-20 rounded-xl bg-[#221f33] border-2 border-solid border-violet-400 items-center justify-center gap-0.5", "border-solid"),
        border_style_frame("border-dashed", "w-52 h-20 rounded-xl bg-[#221f33] border-2 border-dashed border-violet-400 items-center justify-center gap-0.5", "border-dashed"),
        border_style_frame("border-dotted", "w-52 h-20 rounded-xl bg-[#221f33] border-2 border-dotted border-fuchsia-300 items-center justify-center gap-0.5", "border-dotted"),
        border_style_frame("border-double", "w-52 h-20 rounded-xl bg-[#221f33] border-4 border-double border-fuchsia-300 items-center justify-center gap-0.5", "border-double"),
        // 17. filter-blur (4 frames)
        filter_blur_frame("blur-none", "w-56 h-20 rounded-xl overflow-hidden border border-white/12 blur-none shadow-lg", "blur-none"),
        filter_blur_frame("blur-xs", "w-56 h-20 rounded-xl overflow-hidden border border-white/12 blur-xs shadow-lg", "blur-xs"),
        filter_blur_frame("blur-sm", "w-56 h-20 rounded-xl overflow-hidden border border-white/12 blur-sm shadow-lg", "blur-sm"),
        filter_blur_frame("blur-md", "w-56 h-20 rounded-xl overflow-hidden border border-white/12 blur-md shadow-lg", "blur-md"),
    ]
}
