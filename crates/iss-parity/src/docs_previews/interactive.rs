//! Multi-frame interactive real `iced_tiny_skia` preview sets for the 12 multi-frame utilities
//! (`46` static frames at `680x256` logical, rendered in both Daylight and Obsidian themes).
//!
//! Utilities promoted to live `<IssLiveCanvas>` (`box-shadow`, `backdrop-filter-blur`, `opacity`,
//! `scale`, `rotate`) are rendered directly from `iss-web-preview` instead of static frames here,
//! eliminating all 15 orphan legacy frame files.

use crate::fixtures::ParityNode;

use super::studio_theme::{
    studio_color_art, studio_frame_shell, studio_mini_deploy_card, studio_specimen_tile,
    studio_tile,
};
use super::PreviewSpec;

fn padding_frame(name: &'static str, outer_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        outer_cls,
        studio_mini_deploy_card(
            "w-[280px] px-4 py-3 gap-4 bg-white dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 rounded-xl shadow-md items-center justify-between",
        ),
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn margin_frame(name: &'static str, inner_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        "bg-amber-500/12 dark:bg-amber-400/12 border border-dashed border-amber-600/45 dark:border-amber-400/45 rounded-xl",
        studio_mini_deploy_card(inner_cls),
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

const TILE_ACTIVE: &str =
    "rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] border border-[#1E78B8]/40 dark:border-sky-400/35 shadow-sm flex items-center justify-center";
const TILE_SUBTLE: &str =
    "rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center";

fn flex_dir_frame(name: &'static str, flex_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        "p-3 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35",
        ParityNode::flex(
            flex_cls,
            vec![
                studio_tile(
                    "01",
                    true,
                    "w-16 h-10 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] border border-[#1E78B8]/40 dark:border-sky-400/35 shadow-sm flex items-center justify-center",
                ),
                studio_tile(
                    "02",
                    false,
                    "w-16 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center",
                ),
                studio_tile(
                    "03",
                    false,
                    "w-16 h-10 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center",
                ),
            ],
        ),
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn justify_frame(name: &'static str, row_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        "w-full p-3 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35",
        ParityNode::row(
            row_cls,
            vec![
                studio_tile(
                    "01",
                    true,
                    "w-16 h-11 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] border border-[#1E78B8]/40 dark:border-sky-400/35 shadow-sm flex items-center justify-center",
                ),
                studio_tile(
                    "02",
                    false,
                    "w-16 h-11 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center",
                ),
                studio_tile(
                    "03",
                    false,
                    "w-16 h-11 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center",
                ),
            ],
        ),
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn items_frame(name: &'static str, row_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        "w-full h-full p-3 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35",
        ParityNode::row(
            row_cls,
            vec![
                studio_tile(
                    "01",
                    true,
                    "w-16 h-10 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] border border-[#1E78B8]/40 dark:border-sky-400/35 shadow-sm flex items-center justify-center",
                ),
                studio_tile(
                    "02",
                    false,
                    "w-16 h-20 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center",
                ),
                studio_tile(
                    "03",
                    false,
                    "w-16 h-14 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center",
                ),
            ],
        ),
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn gap_frame(name: &'static str, row_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let _ = (TILE_ACTIVE, TILE_SUBTLE);
    let body = ParityNode::box_with(
        "p-3 rounded-xl bg-sky-500/8 dark:bg-sky-400/8 border border-dashed border-sky-600/35 dark:border-sky-400/35",
        ParityNode::row(
            row_cls,
            vec![
                studio_tile(
                    "01",
                    true,
                    "w-20 h-12 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] border border-[#1E78B8]/40 dark:border-sky-400/35 shadow-sm flex items-center justify-center",
                ),
                studio_tile(
                    "02",
                    false,
                    "w-20 h-12 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center",
                ),
                studio_tile(
                    "03",
                    false,
                    "w-20 h-12 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center",
                ),
            ],
        ),
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn radius_frame(name: &'static str, box_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = studio_specimen_tile(0, box_cls);
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn font_size_frame(name: &'static str, text_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::col(
        "w-full px-6 gap-1.5",
        vec![
            ParityNode::text("The quick brown fox jumps over the lazy dog.", text_cls),
            ParityNode::text(
                "Compile-time validated Tailwind typography",
                "text-xs text-[#5B667D] dark:text-[#8893A8]",
            ),
        ],
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn font_weight_frame(
    name: &'static str,
    text_cls: &'static str,
    badge: &'static str,
) -> PreviewSpec {
    let body = ParityNode::col(
        "w-full px-6 gap-1.5",
        vec![
            ParityNode::text("Tailwind utilities for Rust Iced.", text_cls),
            ParityNode::text(
                "Inter static font weight specimen",
                "text-xs text-[#5B667D] dark:text-[#8893A8]",
            ),
        ],
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn bg_image_frame(name: &'static str, grad_cls: &'static str, badge: &'static str) -> PreviewSpec {
    let body = ParityNode::box_with(
        grad_cls,
        ParityNode::box_with(
            "w-full h-full flex items-end p-3",
            ParityNode::box_with(
                "px-2.5 py-1 rounded-md bg-[#0F172A]/72 border border-white/15",
                ParityNode::text(badge, "font-mono text-[11px] font-medium text-[#F8FAFC]"),
            ),
        ),
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn border_style_frame(
    name: &'static str,
    box_cls: &'static str,
    badge: &'static str,
) -> PreviewSpec {
    let body = ParityNode::col(
        box_cls,
        vec![
            ParityNode::text(
                "Border Stroke",
                "text-sm font-semibold text-[#111622] dark:text-[#F0F3F9]",
            ),
            ParityNode::text(
                badge,
                "font-mono text-[11px] font-medium text-[#1E78B8] dark:text-[#6CB8EB]",
            ),
        ],
    );
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

fn filter_blur_frame(
    name: &'static str,
    blur_cls: &'static str,
    badge: &'static str,
) -> PreviewSpec {
    let body = studio_color_art(0, blur_cls);
    PreviewSpec::frame(name, studio_frame_shell(badge, body))
}

pub fn specs() -> Vec<PreviewSpec> {
    vec![
        // 1. padding (5 frames) - sky padding zone
        padding_frame(
            "padding-p2",
            "p-2 bg-sky-500/12 dark:bg-sky-400/14 border border-dashed border-sky-600/45 dark:border-sky-400/45 rounded-xl",
            "p-2 / 8px",
        ),
        padding_frame(
            "padding-p4",
            "p-4 bg-sky-500/12 dark:bg-sky-400/14 border border-dashed border-sky-600/45 dark:border-sky-400/45 rounded-xl",
            "p-4 / 16px",
        ),
        padding_frame(
            "padding-p6",
            "p-6 bg-sky-500/12 dark:bg-sky-400/14 border border-dashed border-sky-600/45 dark:border-sky-400/45 rounded-xl",
            "p-6 / 24px",
        ),
        padding_frame(
            "padding-p8",
            "p-8 bg-sky-500/12 dark:bg-sky-400/14 border border-dashed border-sky-600/45 dark:border-sky-400/45 rounded-xl",
            "p-8 / 32px",
        ),
        padding_frame(
            "padding-sides",
            "px-8 py-3 bg-sky-500/12 dark:bg-sky-400/14 border border-dashed border-sky-600/45 dark:border-sky-400/45 rounded-xl",
            "px-8 py-3 / 32px 12px",
        ),
        // 2. margin (4 frames) - warm amber margin zone
        margin_frame(
            "margin-m2",
            "m-2 w-[280px] px-4 py-3 gap-4 bg-white dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 rounded-xl shadow-md items-center justify-between",
            "m-2 / 8px",
        ),
        margin_frame(
            "margin-m4",
            "m-4 w-[280px] px-4 py-3 gap-4 bg-white dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 rounded-xl shadow-md items-center justify-between",
            "m-4 / 16px",
        ),
        margin_frame(
            "margin-m6",
            "m-6 w-[280px] px-4 py-3 gap-4 bg-white dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 rounded-xl shadow-md items-center justify-between",
            "m-6 / 24px",
        ),
        margin_frame(
            "margin-m8",
            "m-8 w-[280px] px-4 py-3 gap-4 bg-white dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 rounded-xl shadow-md items-center justify-between",
            "m-8 / 32px",
        ),
        // 3. flex-direction (3 frames)
        flex_dir_frame("flex-row", "flex-row gap-3 items-center", "flex-row"),
        flex_dir_frame(
            "flex-row-reverse",
            "flex-row-reverse gap-3 items-center",
            "flex-row-reverse",
        ),
        flex_dir_frame("flex-col", "flex-col gap-2 items-center", "flex-col"),
        // 4. justify-content (4 frames)
        justify_frame(
            "justify-start",
            "w-full gap-3 justify-start items-center",
            "justify-start",
        ),
        justify_frame(
            "justify-center",
            "w-full gap-3 justify-center items-center",
            "justify-center",
        ),
        justify_frame(
            "justify-between",
            "w-full gap-3 justify-between items-center",
            "justify-between",
        ),
        justify_frame(
            "justify-end",
            "w-full gap-3 justify-end items-center",
            "justify-end",
        ),
        // 5. align-items (3 frames)
        items_frame(
            "items-start",
            "w-full h-full gap-4 justify-center items-start",
            "items-start",
        ),
        items_frame(
            "items-center",
            "w-full h-full gap-4 justify-center items-center",
            "items-center",
        ),
        items_frame(
            "items-end",
            "w-full h-full gap-4 justify-center items-end",
            "items-end",
        ),
        // 6. gap (3 frames)
        gap_frame("gap-2", "gap-2 items-center", "gap-2 / 8px"),
        gap_frame("gap-4", "gap-4 items-center", "gap-4 / 16px"),
        gap_frame("gap-8", "gap-8 items-center", "gap-8 / 32px"),
        // 7. border-radius (4 frames)
        radius_frame(
            "rounded-none",
            "w-56 h-24 rounded-none overflow-hidden border border-[#111622]/12 dark:border-white/15 shadow-lg",
            "rounded-none",
        ),
        radius_frame(
            "rounded-md",
            "w-56 h-24 rounded-md overflow-hidden border border-[#111622]/12 dark:border-white/15 shadow-lg",
            "rounded-md",
        ),
        radius_frame(
            "rounded-xl",
            "w-56 h-24 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/15 shadow-lg",
            "rounded-xl",
        ),
        radius_frame(
            "rounded-full",
            "w-56 h-24 rounded-full overflow-hidden border border-[#111622]/12 dark:border-white/15 shadow-lg",
            "rounded-full",
        ),
        // 8. font-size (4 frames)
        font_size_frame(
            "text-xs",
            "text-xs font-medium text-[#111622] dark:text-[#F0F3F9]",
            "text-xs / 12px",
        ),
        font_size_frame(
            "text-sm",
            "text-sm font-medium text-[#111622] dark:text-[#F0F3F9]",
            "text-sm / 14px",
        ),
        font_size_frame(
            "text-lg",
            "text-lg font-medium text-[#111622] dark:text-[#F0F3F9]",
            "text-lg / 18px",
        ),
        font_size_frame(
            "text-2xl",
            "text-2xl font-semibold text-[#111622] dark:text-[#F0F3F9]",
            "text-2xl / 24px",
        ),
        // 9. font-weight (4 frames)
        font_weight_frame(
            "font-normal",
            "text-lg font-normal text-[#111622] dark:text-[#F0F3F9]",
            "font-normal / 400",
        ),
        font_weight_frame(
            "font-medium",
            "text-lg font-medium text-[#111622] dark:text-[#F0F3F9]",
            "font-medium / 500",
        ),
        font_weight_frame(
            "font-semibold",
            "text-lg font-semibold text-[#111622] dark:text-[#F0F3F9]",
            "font-semibold / 600",
        ),
        font_weight_frame(
            "font-bold",
            "text-lg font-bold text-[#111622] dark:text-[#F0F3F9]",
            "font-bold / 700",
        ),
        // 10. background-image (4 frames)
        bg_image_frame(
            "bg-grad-r",
            "w-96 h-28 rounded-xl overflow-hidden border border-[#111622]/10 dark:border-white/12 bg-linear-to-r from-[#0F172A] via-[#1E78B8] to-[#E5A85C] bg-origin-border shadow-lg",
            "bg-linear-to-r",
        ),
        bg_image_frame(
            "bg-grad-br",
            "w-96 h-28 rounded-xl overflow-hidden border border-[#111622]/10 dark:border-white/12 bg-linear-to-br from-[#0F172A] via-[#1E4E79] to-[#6CB8EB] bg-origin-border shadow-lg",
            "bg-linear-to-br",
        ),
        bg_image_frame(
            "bg-grad-radial",
            "w-96 h-28 rounded-xl overflow-hidden border border-[#111622]/10 dark:border-white/12 bg-radial from-[#E5A85C] via-[#1E78B8] to-[#0F172A] bg-origin-border shadow-lg",
            "bg-radial",
        ),
        bg_image_frame(
            "bg-grad-conic",
            "w-96 h-28 rounded-xl overflow-hidden border border-[#111622]/10 dark:border-white/12 bg-conic from-[#0F172A] via-[#3898D8] to-[#0F172A] bg-origin-border shadow-lg",
            "bg-conic",
        ),
        // 11. border-style (4 frames)
        border_style_frame(
            "border-solid",
            "w-64 h-24 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border-2 border-solid border-[#1E78B8] dark:border-[#6CB8EB] items-center justify-center gap-1",
            "border-solid",
        ),
        border_style_frame(
            "border-dashed",
            "w-64 h-24 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border-2 border-dashed border-[#1E78B8] dark:border-[#6CB8EB] items-center justify-center gap-1",
            "border-dashed",
        ),
        border_style_frame(
            "border-dotted",
            "w-64 h-24 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border-2 border-dotted border-[#B4620E] dark:border-[#E5A85C] items-center justify-center gap-1",
            "border-dotted",
        ),
        border_style_frame(
            "border-double",
            "w-64 h-24 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border-4 border-double border-[#B4620E] dark:border-[#E5A85C] items-center justify-center gap-1",
            "border-double",
        ),
        // 12. filter-blur (4 frames)
        filter_blur_frame(
            "blur-none",
            "w-64 h-24 rounded-xl overflow-hidden border border-[#111622]/10 dark:border-white/12 blur-none shadow-lg",
            "blur-none",
        ),
        filter_blur_frame(
            "blur-xs",
            "w-64 h-24 rounded-xl overflow-hidden border border-[#111622]/10 dark:border-white/12 blur-xs shadow-lg",
            "blur-xs",
        ),
        filter_blur_frame(
            "blur-sm",
            "w-64 h-24 rounded-xl overflow-hidden border border-[#111622]/10 dark:border-white/12 blur-sm shadow-lg",
            "blur-sm",
        ),
        filter_blur_frame(
            "blur-md",
            "w-64 h-24 rounded-xl overflow-hidden border border-[#111622]/10 dark:border-white/12 blur-md shadow-lg",
            "blur-md",
        ),
    ]
}
