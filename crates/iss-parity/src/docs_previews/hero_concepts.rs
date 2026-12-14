//! Static Core Concepts documentation preview (`concepts-responsive`).
//!
//! All other Getting Started & Core Concept previews (`getting-started-vault-card`,
//! `guide-native-tw`, `concepts-hover-focus`, `concepts-dark-mode`, `concepts-theme-vars`)
//! are rendered directly from frame 0 of their live `iss-web-preview` WASM demos so poster
//! and WASM match 1:1 with zero hydration flash.

use crate::fixtures::ParityNode;

use super::studio_theme::{studio_backdrop, studio_icon_layout, studio_icon_tile};
use super::PreviewSpec;

fn concepts_responsive() -> PreviewSpec {
    let responsive_card = ParityNode::flex(
        "w-full p-3.5 gap-3 flex-col md:flex-row bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 rounded-xl shadow-sm items-center",
        vec![
            studio_icon_tile(
                studio_icon_layout(),
                "w-full md:w-14 h-11 md:h-14 rounded-lg bg-sky-600/12 dark:bg-sky-400/14 border border-sky-600/28 dark:border-sky-400/30 flex items-center justify-center",
                "w-5 h-5 fill-none stroke-[#1E78B8] dark:stroke-[#6CB8EB] stroke-[1.8]",
            ),
            ParityNode::col(
                "flex-1 gap-1",
                vec![
                    ParityNode::text(
                        "Adaptive Card",
                        "text-sm font-semibold text-[#111622] dark:text-[#F0F3F9]",
                    ),
                    ParityNode::text(
                        "flex-col md:flex-row",
                        "font-mono text-[11px] font-medium text-[#1E78B8] dark:text-[#6CB8EB]",
                    ),
                ],
            ),
        ],
    );

    let root = studio_backdrop(ParityNode::row(
        "w-full h-full p-4 gap-3.5 items-stretch",
        vec![
            ParityNode::col(
                "w-[228px] h-full p-3.5 gap-2.5 bg-white dark:bg-[#171B24] border border-[#111622]/10 dark:border-white/8 rounded-2xl shadow-sm justify-between",
                vec![
                    ParityNode::viewport_scope(360.0, responsive_card.clone()),
                    ParityNode::text(
                        "viewport 360px",
                        "font-mono text-[11px] font-medium text-[#5B667D] dark:text-[#8893A8] tabular-nums",
                    ),
                ],
            ),
            ParityNode::col(
                "flex-1 h-full p-3.5 gap-2.5 bg-white dark:bg-[#171B24] border border-[#111622]/10 dark:border-white/8 rounded-2xl shadow-sm justify-between",
                vec![
                    ParityNode::box_with(
                        "w-full flex-1 flex items-center",
                        ParityNode::viewport_scope(840.0, responsive_card),
                    ),
                    ParityNode::text(
                        "viewport 840px (md:)",
                        "font-mono text-[11px] font-semibold text-[#1E78B8] dark:text-[#6CB8EB] tabular-nums",
                    ),
                ],
            ),
        ],
    ));
    PreviewSpec::util("concepts-responsive", root)
}

pub fn specs() -> Vec<PreviewSpec> {
    vec![concepts_responsive()]
}
