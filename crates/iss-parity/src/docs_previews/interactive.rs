//! Multi-frame interactive real `iced_tiny_skia` preview sets for key utilities.
//!
//! Each frame is a distinct real Iced render so clicking segmented pills in the
//! docs swaps cleanly between genuine ISS-rendered frames.

use crate::fixtures::ParityNode;

use super::PreviewSpec;

fn frame_shell(badge: &'static str, body: ParityNode) -> ParityNode {
    ParityNode::col(
        "w-full h-full p-3.5 gap-2.5 bg-[#12111a] items-center justify-between",
        vec![
            ParityNode::box_with(
                "w-full flex-1 bg-[#191724] border border-white/10 rounded-xl flex items-center justify-center overflow-hidden p-3",
                body,
            ),
            ParityNode::text(badge, "font-mono text-[11px] font-medium text-violet-300"),
        ],
    )
}

fn chip(label: &'static str, extra: &'static str) -> ParityNode {
    ParityNode::box_with(extra, ParityNode::text(label, "text-xs font-semibold text-white"))
}

fn padding_frame(name: &'static str, outer_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        outer_cls,
        ParityNode::box_with(
            "px-5 py-2.5 bg-violet-600 rounded-lg shadow-md",
            ParityNode::text("Content", "text-xs font-semibold text-white"),
        ),
    );
    PreviewSpec::frame(name, frame_shell(badge, body))
}

fn margin_frame(name: &'static str, inner_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        "bg-fuchsia-400/15 border border-dashed border-fuchsia-300/45 rounded-xl",
        ParityNode::box_with(
            inner_cls,
            ParityNode::text("Box", "text-xs font-semibold text-white"),
        ),
    );
    PreviewSpec::frame(name, frame_shell(badge, body))
}

fn flex_dir_frame(name: &'static str, flex_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::flex(
        flex_cls,
        vec![
            chip("01", "w-14 h-9 rounded-lg bg-violet-600 flex items-center justify-center"),
            chip("02", "w-14 h-9 rounded-lg bg-purple-500 flex items-center justify-center"),
            chip("03", "w-14 h-9 rounded-lg bg-fuchsia-400 flex items-center justify-center"),
        ],
    );
    PreviewSpec::frame(name, frame_shell(badge, body))
}

fn justify_frame(name: &'static str, row_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::row(
        row_cls,
        vec![
            chip("01", "w-14 h-10 rounded-lg bg-violet-600 flex items-center justify-center"),
            chip("02", "w-14 h-10 rounded-lg bg-purple-500 flex items-center justify-center"),
            chip("03", "w-14 h-10 rounded-lg bg-fuchsia-400 flex items-center justify-center"),
        ],
    );
    PreviewSpec::frame(name, frame_shell(badge, body))
}

fn items_frame(name: &'static str, row_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::row(
        row_cls,
        vec![
            chip("01", "w-14 h-9 rounded-lg bg-violet-600 flex items-center justify-center"),
            chip("02", "w-14 h-16 rounded-lg bg-purple-500 flex items-center justify-center"),
            chip("03", "w-14 h-11 rounded-lg bg-fuchsia-400 flex items-center justify-center"),
        ],
    );
    PreviewSpec::frame(name, frame_shell(badge, body))
}

fn gap_frame(name: &'static str, row_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::row(
        row_cls,
        vec![
            chip("01", "w-16 h-11 rounded-lg bg-violet-600 flex items-center justify-center"),
            chip("02", "w-16 h-11 rounded-lg bg-purple-500 flex items-center justify-center"),
            chip("03", "w-16 h-11 rounded-lg bg-fuchsia-400 flex items-center justify-center"),
        ],
    );
    PreviewSpec::frame(name, frame_shell(badge, body))
}

fn radius_frame(name: &'static str, box_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        box_cls,
        ParityNode::text("Card", "text-xs font-semibold text-white"),
    );
    PreviewSpec::frame(name, frame_shell(badge, body))
}

fn shadow_frame(name: &'static str, card_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        "w-full h-full bg-[#e9e4f5] rounded-lg flex items-center justify-center",
        ParityNode::box_with(
            card_cls,
            ParityNode::text("Surface", "text-xs font-semibold text-zinc-900"),
        ),
    );
    PreviewSpec::frame(name, frame_shell(badge, body))
}

fn backdrop_blur_frame(name: &'static str, glass_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::stack(
        "w-full h-full isolate rounded-lg overflow-hidden bg-linear-to-br from-violet-600 via-fuchsia-500 to-sky-400",
        vec![
            ParityNode::empty_box("absolute top-3 left-8 w-20 h-20 rounded-full bg-amber-300"),
            ParityNode::empty_box("absolute bottom-2 right-12 w-24 h-14 rounded-xl bg-emerald-400"),
            ParityNode::empty_box("absolute top-4 right-28 w-16 h-16 rounded-lg bg-indigo-900"),
            ParityNode::box_with(
                "absolute inset-0 flex items-center justify-center",
                ParityNode::box_with(
                    glass_cls,
                    ParityNode::text("Frosted Glass", "text-xs font-semibold text-white"),
                ),
            ),
        ],
    );
    PreviewSpec::frame(name, frame_shell(badge, body))
}

fn opacity_frame(name: &'static str, box_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::row(
        "gap-4 items-center",
        vec![
            ParityNode::box_with(
                box_cls,
                ParityNode::text("ISS", "text-sm font-bold text-white"),
            ),
            ParityNode::box_with(
                "w-24 h-16 rounded-xl bg-white/10 border border-white/15 flex items-center justify-center",
                ParityNode::text("Ref 100%", "font-mono text-[11px] text-zinc-300"),
            ),
        ],
    );
    PreviewSpec::frame(name, frame_shell(badge, body))
}

fn transform_frame(name: &'static str, box_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::stack(
        "w-36 h-24 items-center justify-center",
        vec![
            ParityNode::empty_box(
                "absolute inset-0 rounded-xl border border-dashed border-white/20 bg-white/5",
            ),
            ParityNode::box_with(
                "absolute inset-0 flex items-center justify-center",
                ParityNode::box_with(
                    box_cls,
                    ParityNode::text("ISS", "text-xs font-bold text-white"),
                ),
            ),
        ],
    );
    PreviewSpec::frame(name, frame_shell(badge, body))
}

fn font_size_frame(name: &'static str, text_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::text("The quick brown fox jumps over the lazy dog.", text_cls);
    PreviewSpec::frame(name, frame_shell(badge, body))
}

fn font_weight_frame(name: &'static str, text_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::text("Tailwind utilities for Rust Iced.", text_cls);
    PreviewSpec::frame(name, frame_shell(badge, body))
}

fn bg_image_frame(name: &'static str, grad_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::empty_box(grad_cls);
    PreviewSpec::frame(name, frame_shell(badge, body))
}

fn border_style_frame(name: &'static str, box_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        box_cls,
        ParityNode::text("Border Stroke", "text-xs font-semibold text-violet-100"),
    );
    PreviewSpec::frame(name, frame_shell(badge, body))
}

fn filter_blur_frame(name: &'static str, blur_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        blur_cls,
        ParityNode::col(
            "items-center gap-1",
            vec![
                ParityNode::text("Gaussian Blur", "text-sm font-bold text-white"),
                ParityNode::text("Rendered in Iced", "text-[11px] text-fuchsia-100"),
            ],
        ),
    );
    PreviewSpec::frame(name, frame_shell(badge, body))
}

pub fn specs() -> Vec<PreviewSpec> {
    vec![
        // 1. padding (5 frames)
        padding_frame("padding-p2", "p-2 bg-violet-500/25 border border-dashed border-violet-400/60 rounded-xl", "p-2 (8px)"),
        padding_frame("padding-p4", "p-4 bg-violet-500/25 border border-dashed border-violet-400/60 rounded-xl", "p-4 (16px)"),
        padding_frame("padding-p6", "p-6 bg-violet-500/25 border border-dashed border-violet-400/60 rounded-xl", "p-6 (24px)"),
        padding_frame("padding-p8", "p-8 bg-violet-500/25 border border-dashed border-violet-400/60 rounded-xl", "p-8 (32px)"),
        padding_frame("padding-sides", "px-8 py-3 bg-violet-500/25 border border-dashed border-violet-400/60 rounded-xl", "px-8 py-3"),
        // 2. margin (4 frames)
        margin_frame("margin-m2", "m-2 px-5 py-2.5 bg-violet-600 rounded-lg", "m-2 (8px)"),
        margin_frame("margin-m4", "m-4 px-5 py-2.5 bg-violet-600 rounded-lg", "m-4 (16px)"),
        margin_frame("margin-m6", "m-6 px-5 py-2.5 bg-violet-600 rounded-lg", "m-6 (24px)"),
        margin_frame("margin-m8", "m-8 px-5 py-2.5 bg-violet-600 rounded-lg", "m-8 (32px)"),
        // 3. flex-direction (3 frames)
        flex_dir_frame("flex-row", "flex-row gap-2.5 items-center", "flex-row"),
        flex_dir_frame("flex-row-reverse", "flex-row-reverse gap-2.5 items-center", "flex-row-reverse"),
        flex_dir_frame("flex-col", "flex-col gap-1.5 items-center", "flex-col"),
        // 4. justify-content (4 frames)
        justify_frame("justify-start", "w-full px-3 gap-2.5 justify-start items-center", "justify-start"),
        justify_frame("justify-center", "w-full px-3 gap-2.5 justify-center items-center", "justify-center"),
        justify_frame("justify-between", "w-full px-3 gap-2.5 justify-between items-center", "justify-between"),
        justify_frame("justify-end", "w-full px-3 gap-2.5 justify-end items-center", "justify-end"),
        // 5. align-items (3 frames)
        items_frame("items-start", "w-full h-full px-4 gap-3 justify-center items-start", "items-start"),
        items_frame("items-center", "w-full h-full px-4 gap-3 justify-center items-center", "items-center"),
        items_frame("items-end", "w-full h-full px-4 gap-3 justify-center items-end", "items-end"),
        // 6. gap (3 frames)
        gap_frame("gap-2", "gap-2 items-center", "gap-2 (8px)"),
        gap_frame("gap-4", "gap-4 items-center", "gap-4 (16px)"),
        gap_frame("gap-8", "gap-8 items-center", "gap-8 (32px)"),
        // 7. border-radius (4 frames)
        radius_frame("rounded-none", "w-36 h-20 rounded-none bg-linear-to-br from-violet-600 to-fuchsia-400 flex items-center justify-center", "rounded-none"),
        radius_frame("rounded-md", "w-36 h-20 rounded-md bg-linear-to-br from-violet-600 to-fuchsia-400 flex items-center justify-center", "rounded-md"),
        radius_frame("rounded-xl", "w-36 h-20 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-400 flex items-center justify-center", "rounded-xl"),
        radius_frame("rounded-full", "w-36 h-20 rounded-full bg-linear-to-br from-violet-600 to-fuchsia-400 flex items-center justify-center", "rounded-full"),
        // 8. box-shadow (4 frames)
        shadow_frame("shadow-sm", "w-36 h-16 bg-white rounded-xl shadow-sm flex items-center justify-center", "shadow-sm"),
        shadow_frame("shadow-lg", "w-36 h-16 bg-white rounded-xl shadow-lg flex items-center justify-center", "shadow-lg"),
        shadow_frame("shadow-2xl", "w-36 h-16 bg-white rounded-xl shadow-2xl flex items-center justify-center", "shadow-2xl"),
        shadow_frame("shadow-violet", "w-36 h-16 bg-white rounded-xl shadow-xl shadow-violet-600/50 flex items-center justify-center", "shadow-xl shadow-violet-600/50"),
        // 9. backdrop-filter-blur (4 frames)
        backdrop_blur_frame("backdrop-blur-none", "w-56 h-20 rounded-xl bg-[#120f1d]/55 border border-white/20 backdrop-blur-none flex items-center justify-center", "backdrop-blur-none"),
        backdrop_blur_frame("backdrop-blur-sm", "w-56 h-20 rounded-xl bg-[#120f1d]/55 border border-white/20 backdrop-blur-sm flex items-center justify-center", "backdrop-blur-sm"),
        backdrop_blur_frame("backdrop-blur-md", "w-56 h-20 rounded-xl bg-[#120f1d]/55 border border-white/20 backdrop-blur-md flex items-center justify-center", "backdrop-blur-md"),
        backdrop_blur_frame("backdrop-blur-xl", "w-56 h-20 rounded-xl bg-[#120f1d]/55 border border-white/20 backdrop-blur-xl flex items-center justify-center", "backdrop-blur-xl"),
        // 10. opacity (4 frames)
        opacity_frame("opacity-25", "w-24 h-16 rounded-xl bg-violet-500 border-2 border-fuchsia-200 opacity-25 flex items-center justify-center", "opacity-25"),
        opacity_frame("opacity-50", "w-24 h-16 rounded-xl bg-violet-500 border-2 border-fuchsia-200 opacity-50 flex items-center justify-center", "opacity-50"),
        opacity_frame("opacity-75", "w-24 h-16 rounded-xl bg-violet-500 border-2 border-fuchsia-200 opacity-75 flex items-center justify-center", "opacity-75"),
        opacity_frame("opacity-100", "w-24 h-16 rounded-xl bg-violet-500 border-2 border-fuchsia-200 opacity-100 flex items-center justify-center", "opacity-100"),
        // 11. scale (4 frames)
        transform_frame("scale-75", "w-20 h-14 rounded-xl bg-violet-600 scale-75 flex items-center justify-center shadow-md", "scale-75"),
        transform_frame("scale-100", "w-20 h-14 rounded-xl bg-violet-600 scale-100 flex items-center justify-center shadow-md", "scale-100"),
        transform_frame("scale-110", "w-20 h-14 rounded-xl bg-violet-600 scale-110 flex items-center justify-center shadow-md", "scale-110"),
        transform_frame("scale-125", "w-20 h-14 rounded-xl bg-violet-600 scale-125 flex items-center justify-center shadow-md", "scale-125"),
        // 12. rotate (4 frames)
        transform_frame("rotate-0", "w-20 h-14 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-400 rotate-0 flex items-center justify-center shadow-md", "rotate-0"),
        transform_frame("rotate-6", "w-20 h-14 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-400 rotate-6 flex items-center justify-center shadow-md", "rotate-6"),
        transform_frame("rotate-12", "w-20 h-14 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-400 rotate-12 flex items-center justify-center shadow-md", "rotate-12"),
        transform_frame("rotate-45", "w-20 h-14 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-400 rotate-45 flex items-center justify-center shadow-md", "rotate-45"),
        // 13. font-size (4 frames)
        font_size_frame("text-xs", "text-xs font-medium text-zinc-100", "text-xs (12px)"),
        font_size_frame("text-sm", "text-sm font-medium text-zinc-100", "text-sm (14px)"),
        font_size_frame("text-lg", "text-lg font-medium text-zinc-100", "text-lg (18px)"),
        font_size_frame("text-2xl", "text-2xl font-semibold text-zinc-100", "text-2xl (24px)"),
        // 14. font-weight (4 frames)
        font_weight_frame("font-normal", "text-lg font-normal text-zinc-100", "font-normal (400)"),
        font_weight_frame("font-medium", "text-lg font-medium text-zinc-100", "font-medium (500)"),
        font_weight_frame("font-semibold", "text-lg font-semibold text-zinc-100", "font-semibold (600)"),
        font_weight_frame("font-bold", "text-lg font-bold text-zinc-100", "font-bold (700)"),
        // 15. background-image (4 frames)
        bg_image_frame("bg-grad-r", "w-72 h-24 rounded-xl bg-linear-to-r from-violet-600 via-purple-400 to-fuchsia-200", "bg-linear-to-r from-violet-600 to-fuchsia-200"),
        bg_image_frame("bg-grad-br", "w-72 h-24 rounded-xl bg-linear-to-br from-indigo-600 via-violet-500 to-pink-300", "bg-linear-to-br from-indigo-600 to-pink-300"),
        bg_image_frame("bg-grad-radial", "w-72 h-24 rounded-xl bg-radial from-fuchsia-300 via-violet-600 to-[#161124]", "bg-radial from-fuchsia-300 to-[#161124]"),
        bg_image_frame("bg-grad-conic", "w-72 h-24 rounded-xl bg-conic from-violet-600 via-fuchsia-300 to-violet-600", "bg-conic from-violet-600 via-fuchsia-300"),
        // 16. border-style (4 frames)
        border_style_frame("border-solid", "w-48 h-20 rounded-xl bg-violet-500/15 border-2 border-solid border-violet-400 flex items-center justify-center", "border-solid"),
        border_style_frame("border-dashed", "w-48 h-20 rounded-xl bg-violet-500/15 border-2 border-dashed border-violet-400 flex items-center justify-center", "border-dashed"),
        border_style_frame("border-dotted", "w-48 h-20 rounded-xl bg-violet-500/15 border-2 border-dotted border-violet-400 flex items-center justify-center", "border-dotted"),
        border_style_frame("border-double", "w-48 h-20 rounded-xl bg-violet-500/15 border-4 border-double border-violet-400 flex items-center justify-center", "border-double"),
        // 17. filter-blur (4 frames)
        filter_blur_frame("blur-none", "w-48 h-20 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-400 blur-none flex items-center justify-center", "blur-none"),
        filter_blur_frame("blur-xs", "w-48 h-20 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-400 blur-xs flex items-center justify-center", "blur-xs"),
        filter_blur_frame("blur-sm", "w-48 h-20 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-400 blur-sm flex items-center justify-center", "blur-sm"),
        filter_blur_frame("blur-md", "w-48 h-20 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-400 blur-md flex items-center justify-center", "blur-md"),
    ]
}
