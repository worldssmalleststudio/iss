//! Real `iced_tiny_skia` previews for Sections 5-7 (Typography, Backgrounds, Borders: 42 static utilities).
//!
//! Styled with the dual-theme Kibby & WSS Studio Surface system (`studio_theme.rs`, `680x240` logical).
//! Utilities served by multi-frame `interactive.rs` or WASM (`font-size`, `font-weight`,
//! `background-color`, `background-image`, `border-radius`, `border-style`) are omitted here.

use crate::fixtures::ParityNode;

use super::{compare_row, PreviewSpec};

fn specimen_card(inner: ParityNode) -> ParityNode {
    ParityNode::box_with(
        "w-full px-3.5 py-3 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8",
        inner,
    )
}

fn typography_specs() -> Vec<PreviewSpec> {
    vec![
        PreviewSpec::util("util-font-family", compare_row(vec![
            ("font-sans", specimen_card(ParityNode::col("gap-1", vec![
                ParityNode::text("Aa Bb Gg", "font-sans text-2xl font-bold text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::text("Inter Sans", "text-xs text-[#5B667D] dark:text-[#8893A8]"),
            ]))),
            ("font-serif", specimen_card(ParityNode::col("gap-1", vec![
                ParityNode::text("Aa Bb Gg", "font-serif text-2xl font-bold text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::text("Editorial Serif", "text-xs text-[#5B667D] dark:text-[#8893A8]"),
            ]))),
            ("font-mono", specimen_card(ParityNode::col("gap-1", vec![
                ParityNode::text("Aa Bb 01", "font-mono text-2xl font-bold text-[#1E78B8] dark:text-[#6CB8EB]"),
                ParityNode::text("Liberation Mono", "text-xs text-[#5B667D] dark:text-[#8893A8]"),
            ]))),
        ])),
        // Flagged fix: honest identical-ink specimens + magnified coverage schematic
        PreviewSpec::util("util-font-smoothing", compare_row(vec![
            ("antialiased", specimen_card(ParityNode::row("w-full items-center justify-between gap-3", vec![
                ParityNode::col("gap-1", vec![
                    ParityNode::text("Crisp Glyphs", "text-base font-semibold text-[#111622] dark:text-[#F0F3F9] antialiased"),
                    ParityNode::text("Grayscale alpha", "text-[11px] text-[#5B667D] dark:text-[#8893A8]"),
                ]),
                ParityNode::row("gap-0.5 p-1.5 rounded-lg bg-[#E8EEF5] dark:bg-[#141821] border border-[#111622]/10 dark:border-white/10", vec![
                    ParityNode::empty_box("w-2.5 h-8 rounded-sm bg-[#111622]/25 dark:bg-white/25"),
                    ParityNode::empty_box("w-2.5 h-8 rounded-sm bg-[#111622]/90 dark:bg-white/90"),
                    ParityNode::empty_box("w-2.5 h-8 rounded-sm bg-[#111622]/30 dark:bg-white/30"),
                ]),
            ]))),
            ("subpixel-antialiased", specimen_card(ParityNode::row("w-full items-center justify-between gap-3", vec![
                ParityNode::col("gap-1", vec![
                    ParityNode::text("Crisp Glyphs", "text-base font-semibold text-[#111622] dark:text-[#F0F3F9] subpixel-antialiased"),
                    ParityNode::text("Subpixel hint", "text-[11px] text-[#5B667D] dark:text-[#8893A8]"),
                ]),
                ParityNode::row("gap-0.5 p-1.5 rounded-lg bg-[#E8EEF5] dark:bg-[#141821] border border-[#111622]/10 dark:border-white/10", vec![
                    ParityNode::empty_box("w-2.5 h-8 rounded-sm bg-[#B4620E]"),
                    ParityNode::empty_box("w-2.5 h-8 rounded-sm bg-[#111622] dark:bg-white"),
                    ParityNode::empty_box("w-2.5 h-8 rounded-sm bg-[#1E78B8]"),
                ]),
            ]))),
        ])),
        PreviewSpec::util("util-font-style", compare_row(vec![
            ("not-italic", specimen_card(ParityNode::col("gap-1", vec![
                ParityNode::text("Regular Copy", "text-2xl font-semibold text-[#111622] dark:text-[#F0F3F9] not-italic"),
                ParityNode::text("Upright roman posture", "text-xs text-[#5B667D] dark:text-[#8893A8] not-italic"),
            ]))),
            ("italic", specimen_card(ParityNode::col("gap-1", vec![
                ParityNode::text("Italic Accent", "font-serif text-2xl font-semibold text-[#1E78B8] dark:text-[#6CB8EB] italic"),
                ParityNode::text("Slanted cursive posture", "font-serif text-xs text-[#475166] dark:text-[#9AA5BA] italic"),
            ]))),
        ])),
        // Flagged fix: real Open Sans condensed vs normal font faces (loaded in ensure_docs_preview_fonts)
        PreviewSpec::util("util-font-stretch", compare_row(vec![
            ("font-stretch-condensed", specimen_card(ParityNode::col("gap-1", vec![
                ParityNode::text("Architecture 01", "font-['Open_Sans'] text-lg font-semibold text-[#1E78B8] dark:text-[#6CB8EB] font-stretch-condensed"),
                ParityNode::text("75% condensed width", "font-mono text-[11px] text-[#5B667D] dark:text-[#8893A8] tabular-nums"),
            ]))),
            ("font-stretch-normal", specimen_card(ParityNode::col("gap-1", vec![
                ParityNode::text("Architecture 01", "font-['Open_Sans'] text-lg font-semibold text-[#111622] dark:text-[#F0F3F9] font-stretch-normal"),
                ParityNode::text("100% normal width", "font-mono text-[11px] text-[#5B667D] dark:text-[#8893A8] tabular-nums"),
            ]))),
        ])),
        // Flagged fix: proportional Inter font-sans comparing normal-nums vs tabular-nums alignment
        PreviewSpec::util("util-font-variant-numeric", compare_row(vec![
            ("normal-nums", specimen_card(ParityNode::col("gap-1 items-end pr-2 border-r-2 border-amber-600/45 dark:border-amber-400/45", vec![
                ParityNode::text("111,111.00", "font-sans text-base font-semibold text-[#111622] dark:text-[#F0F3F9] normal-nums"),
                ParityNode::text("888,888.00", "font-sans text-base font-semibold text-[#B4620E] dark:text-[#E5A85C] normal-nums"),
            ]))),
            ("tabular-nums", specimen_card(ParityNode::col("gap-1 items-end pr-2 border-r-2 border-sky-600/55 dark:border-sky-400/55", vec![
                ParityNode::text("111,111.00", "font-sans text-base font-semibold text-[#111622] dark:text-[#F0F3F9] tabular-nums"),
                ParityNode::text("888,888.00", "font-sans text-base font-semibold text-[#1E78B8] dark:text-[#6CB8EB] tabular-nums"),
            ]))),
        ])),
        // Flagged fix: identical string comparing default features vs OpenType tnum+zero+cv11
        PreviewSpec::util("util-font-feature-settings", compare_row(vec![
            ("default", specimen_card(ParityNode::col("gap-1 items-end", vec![
                ParityNode::text("111,011.00", "font-sans text-base font-semibold text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::text("888,088.00", "font-sans text-base font-semibold text-[#475166] dark:text-[#9AA5BA]"),
            ]))),
            ("font-features-['tnum','zero','cv11']", specimen_card(ParityNode::col("gap-1 items-end", vec![
                ParityNode::text("111,011.00", "font-sans text-base font-semibold text-[#1E78B8] dark:text-[#6CB8EB] font-features-['tnum','zero','cv11']"),
                ParityNode::text("888,088.00", "font-sans text-base font-semibold text-[#111622] dark:text-[#F0F3F9] font-features-['tnum','zero','cv11']"),
            ]))),
        ])),
        PreviewSpec::util("util-letter-spacing", compare_row(vec![
            ("tracking-tighter", specimen_card(ParityNode::text("SIGNAL", "text-2xl font-bold text-[#111622] dark:text-[#F0F3F9] tracking-tighter"))),
            ("tracking-normal", specimen_card(ParityNode::text("SIGNAL", "text-2xl font-bold text-[#111622] dark:text-[#F0F3F9] tracking-normal"))),
            ("tracking-widest", specimen_card(ParityNode::text("SIGNAL", "text-2xl font-bold text-[#1E78B8] dark:text-[#6CB8EB] tracking-widest"))),
        ])),
        PreviewSpec::util("util-line-clamp", compare_row(vec![
            ("line-clamp-1", ParityNode::box_with("w-60 p-3.5 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8", ParityNode::text("Compile-time validated Tailwind CSS v4 styling for native Rust Iced desktop apps.", "text-xs text-[#111622] dark:text-[#F0F3F9] line-clamp-1"))),
            ("line-clamp-2", ParityNode::box_with("w-60 p-3.5 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8", ParityNode::text("Compile-time validated Tailwind CSS v4 styling for native Rust Iced desktop apps.", "text-xs text-[#475166] dark:text-[#9AA5BA] line-clamp-2"))),
        ])),
        PreviewSpec::util("util-line-height", compare_row(vec![
            ("leading-tight", ParityNode::box_with("w-40 p-3 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8", ParityNode::text("Tight vertical rhythm across lines.", "text-xs text-[#111622] dark:text-[#F0F3F9] leading-tight"))),
            ("leading-relaxed", ParityNode::box_with("w-40 p-3 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8", ParityNode::text("Relaxed vertical rhythm across lines.", "text-xs text-[#111622] dark:text-[#F0F3F9] leading-relaxed"))),
            ("leading-loose", ParityNode::box_with("w-40 p-3 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-sky-600/35 dark:border-sky-400/35", ParityNode::text("Loose vertical rhythm across lines.", "text-xs text-[#1E78B8] dark:text-[#6CB8EB] leading-loose"))),
        ])),
        PreviewSpec::util("util-list-style-image", compare_row(vec![
            ("list-image-none", ParityNode::list("w-52 p-3 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 list-disc list-inside list-image-none gap-1.5", vec![
                ParityNode::list_item("Standard bullet", "text-xs text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::list_item("Clean spacing", "text-xs text-[#475166] dark:text-[#9AA5BA]"),
            ])),
            ("list-['->']", ParityNode::list("w-52 p-3 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-sky-600/35 dark:border-sky-400/35 list-['->'] list-inside gap-1.5", vec![
                ParityNode::list_item("Custom marker", "text-xs font-medium text-[#1E78B8] dark:text-[#6CB8EB]"),
                ParityNode::list_item("Native Iced list", "text-xs text-[#111622] dark:text-[#F0F3F9]"),
            ])),
        ])),
        PreviewSpec::util("util-list-style-position", compare_row(vec![
            ("list-inside", ParityNode::list("w-52 p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 rounded-xl list-disc list-inside gap-1.5", vec![
                ParityNode::list_item("Inside marker", "text-xs text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::list_item("Aligned item", "text-xs text-[#475166] dark:text-[#9AA5BA]"),
            ])),
            ("list-outside", ParityNode::list("w-52 p-3 pl-7 bg-[#F6F8FB] dark:bg-[#1F2430] border border-sky-600/35 dark:border-sky-400/35 rounded-xl list-disc list-outside gap-1.5", vec![
                ParityNode::list_item("Outside marker", "text-xs text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::list_item("Hanging indent", "text-xs text-[#1E78B8] dark:text-[#6CB8EB]"),
            ])),
        ])),
        PreviewSpec::util("util-list-style-type", compare_row(vec![
            ("list-disc", ParityNode::list("w-44 p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 rounded-xl list-disc list-inside gap-1.5", vec![
                ParityNode::list_item("First item", "text-sm font-medium text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::list_item("Second item", "text-sm text-[#475166] dark:text-[#9AA5BA]"),
                ParityNode::list_item("Third item", "text-sm text-[#475166] dark:text-[#9AA5BA]"),
            ])),
            ("list-decimal", ParityNode::list("w-44 p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-sky-600/35 dark:border-sky-400/35 rounded-xl list-decimal list-inside gap-1.5", vec![
                ParityNode::list_item("Step one", "text-sm font-medium text-[#1E78B8] dark:text-[#6CB8EB]"),
                ParityNode::list_item("Step two", "text-sm text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::list_item("Step three", "text-sm text-[#475166] dark:text-[#9AA5BA]"),
            ])),
            ("list-none", ParityNode::list("w-44 p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 rounded-xl list-none gap-1.5", vec![
                ParityNode::list_item("Plain row", "text-sm font-medium text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::list_item("No marker", "text-sm text-[#475166] dark:text-[#9AA5BA]"),
                ParityNode::list_item("Clean list", "text-sm text-[#475166] dark:text-[#9AA5BA]"),
            ])),
        ])),
        PreviewSpec::util("util-text-align", compare_row(vec![
            ("text-left", specimen_card(ParityNode::col("w-full gap-1", vec![
                ParityNode::text("Heading", "w-full text-base font-bold text-[#111622] dark:text-[#F0F3F9] text-left"),
                ParityNode::text("Left aligned copy", "w-full text-xs text-[#475166] dark:text-[#9AA5BA] text-left"),
            ]))),
            ("text-center", specimen_card(ParityNode::col("w-full gap-1", vec![
                ParityNode::text("Heading", "w-full text-base font-bold text-[#111622] dark:text-[#F0F3F9] text-center"),
                ParityNode::text("Centered copy", "w-full text-xs text-[#475166] dark:text-[#9AA5BA] text-center"),
            ]))),
            ("text-right", specimen_card(ParityNode::col("w-full gap-1", vec![
                ParityNode::text("Heading", "w-full text-base font-bold text-[#1E78B8] dark:text-[#6CB8EB] text-right"),
                ParityNode::text("Right aligned copy", "w-full text-xs text-[#475166] dark:text-[#9AA5BA] text-right"),
            ]))),
        ])),
        PreviewSpec::util("util-color", compare_row(vec![
            ("text-slate-900", specimen_card(ParityNode::col("gap-1", vec![
                ParityNode::text("Primary Ink", "text-xl font-bold text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::text("#111622 / #F0F3F9", "font-mono text-[11px] text-[#5B667D] dark:text-[#8893A8]"),
            ]))),
            ("text-sky-600", specimen_card(ParityNode::col("gap-1", vec![
                ParityNode::text("Cerulean", "text-xl font-bold text-[#1E78B8] dark:text-[#6CB8EB]"),
                ParityNode::text("#1E78B8 / #6CB8EB", "font-mono text-[11px] text-[#1E78B8] dark:text-[#6CB8EB]"),
            ]))),
            ("text-amber-600", specimen_card(ParityNode::col("gap-1", vec![
                ParityNode::text("Warm Amber", "text-xl font-bold text-[#B4620E] dark:text-[#E5A85C]"),
                ParityNode::text("#B4620E / #E5A85C", "font-mono text-[11px] text-[#B4620E] dark:text-[#E5A85C]"),
            ]))),
        ])),
        PreviewSpec::util("util-text-decoration-line", compare_row(vec![
            ("underline", specimen_card(ParityNode::text("Underline", "text-xl font-bold text-[#111622] dark:text-[#F0F3F9] underline decoration-4 decoration-sky-600 dark:decoration-sky-400"))),
            ("overline", specimen_card(ParityNode::text("Overline", "text-xl font-bold text-[#111622] dark:text-[#F0F3F9] overline decoration-4 decoration-amber-600 dark:decoration-amber-400"))),
            ("line-through", specimen_card(ParityNode::text("Removed", "text-xl font-bold text-[#5B667D] dark:text-[#8893A8] line-through decoration-4 decoration-rose-500"))),
        ])),
        PreviewSpec::util("util-text-decoration-color", compare_row(vec![
            ("decoration-sky-600", specimen_card(ParityNode::text("Cerulean", "text-xl font-bold text-[#111622] dark:text-[#F0F3F9] underline decoration-4 decoration-sky-600 dark:decoration-sky-400"))),
            ("decoration-amber-600", specimen_card(ParityNode::text("Warm Amber", "text-xl font-bold text-[#111622] dark:text-[#F0F3F9] underline decoration-4 decoration-amber-600 dark:decoration-amber-400"))),
            ("decoration-orange-600", specimen_card(ParityNode::text("Terracotta", "text-xl font-bold text-[#111622] dark:text-[#F0F3F9] underline decoration-4 decoration-orange-600"))),
        ])),
        PreviewSpec::util("util-text-decoration-style", compare_row(vec![
            ("decoration-solid", specimen_card(ParityNode::text("Solid Line", "text-xl font-bold text-[#111622] dark:text-[#F0F3F9] underline decoration-4 decoration-solid decoration-sky-600 dark:decoration-sky-400"))),
            ("decoration-dashed", specimen_card(ParityNode::text("Dashed", "text-xl font-bold text-[#111622] dark:text-[#F0F3F9] underline decoration-4 decoration-dashed decoration-amber-600 dark:decoration-amber-400"))),
            ("decoration-wavy", specimen_card(ParityNode::text("Wavy Line", "text-xl font-bold text-[#111622] dark:text-[#F0F3F9] underline decoration-4 decoration-wavy decoration-rose-500"))),
        ])),
        PreviewSpec::util("util-text-decoration-thickness", compare_row(vec![
            ("decoration-1", specimen_card(ParityNode::text("1px Stroke", "text-xl font-bold text-[#111622] dark:text-[#F0F3F9] underline decoration-1 decoration-sky-600 dark:decoration-sky-400"))),
            ("decoration-4", specimen_card(ParityNode::text("4px Stroke", "text-xl font-bold text-[#111622] dark:text-[#F0F3F9] underline decoration-4 decoration-sky-600 dark:decoration-sky-400"))),
            ("decoration-8", specimen_card(ParityNode::text("8px Stroke", "text-xl font-bold text-[#111622] dark:text-[#F0F3F9] underline decoration-8 decoration-amber-600 dark:decoration-amber-400"))),
        ])),
        PreviewSpec::util("util-text-underline-offset", compare_row(vec![
            ("underline-offset-1", specimen_card(ParityNode::text("Offset 1px", "text-xl font-bold text-[#111622] dark:text-[#F0F3F9] underline decoration-4 decoration-sky-600 dark:decoration-sky-400 underline-offset-1"))),
            ("underline-offset-4", specimen_card(ParityNode::text("Offset 4px", "text-xl font-bold text-[#111622] dark:text-[#F0F3F9] underline decoration-4 decoration-sky-600 dark:decoration-sky-400 underline-offset-4"))),
            ("underline-offset-8", specimen_card(ParityNode::text("Offset 8px", "text-xl font-bold text-[#111622] dark:text-[#F0F3F9] underline decoration-4 decoration-amber-600 dark:decoration-amber-400 underline-offset-8"))),
        ])),
        PreviewSpec::util("util-text-transform", compare_row(vec![
            ("uppercase", specimen_card(ParityNode::text("iss studio", "text-xl font-bold text-[#111622] dark:text-[#F0F3F9] uppercase"))),
            ("capitalize", specimen_card(ParityNode::text("iss studio", "text-xl font-bold text-[#1E78B8] dark:text-[#6CB8EB] capitalize"))),
            ("lowercase", specimen_card(ParityNode::text("ISS STUDIO", "text-xl font-bold text-[#B4620E] dark:text-[#E5A85C] lowercase"))),
        ])),
        PreviewSpec::util("util-text-overflow", compare_row(vec![
            ("truncate", ParityNode::box_with("w-52 bg-[#F6F8FB] dark:bg-[#1F2430] border border-sky-600/35 dark:border-sky-400/35 px-3.5 py-3 rounded-xl", ParityNode::text("Compile-time native desktop stylesheet engine", "w-full text-sm font-semibold text-[#111622] dark:text-[#F0F3F9] truncate"))),
            ("text-clip", ParityNode::box_with("w-52 bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 px-3.5 py-3 rounded-xl overflow-hidden", ParityNode::text("Compile-time native desktop stylesheet engine", "w-full text-sm font-semibold text-[#B4620E] dark:text-[#E5A85C] whitespace-nowrap text-clip"))),
        ])),
        PreviewSpec::util("util-text-wrap", compare_row(vec![
            ("text-wrap", ParityNode::box_with("w-44 p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 rounded-xl", ParityNode::text("Wraps naturally across lines in containers", "text-xs text-[#111622] dark:text-[#F0F3F9] text-wrap"))),
            ("text-balance", ParityNode::box_with("w-44 p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-sky-600/35 dark:border-sky-400/35 rounded-xl", ParityNode::text("Balanced multi line heading typography", "text-xs font-medium text-[#1E78B8] dark:text-[#6CB8EB] text-balance"))),
        ])),
        PreviewSpec::util("util-text-indent", compare_row(vec![
            ("indent-0", ParityNode::box_with("w-52 p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 rounded-xl", ParityNode::text("First line starts flush at the left edge.", "text-xs text-[#111622] dark:text-[#F0F3F9] indent-0"))),
            ("indent-8", ParityNode::box_with("w-52 p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-sky-600/35 dark:border-sky-400/35 rounded-xl", ParityNode::text("First line indented by 32px cleanly.", "text-xs text-[#1E78B8] dark:text-[#6CB8EB] indent-8"))),
        ])),
        // Flagged fix: multi-line Rust snippet with tab ruler ticks
        PreviewSpec::util("util-tab-size", compare_row(vec![
            ("tab-2", ParityNode::col("w-60 p-3 gap-1.5 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8", vec![
                ParityNode::text("12345678", "font-mono text-[11px] text-[#5B667D] dark:text-[#8893A8] tabular-nums"),
                ParityNode::text("fn main() {\n\tlet x = 2;\n\tlet y = x;\n}", "font-mono text-xs text-[#111622] dark:text-[#F0F3F9] whitespace-pre tab-2"),
            ])),
            ("tab-8", ParityNode::col("w-60 p-3 gap-1.5 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-sky-600/35 dark:border-sky-400/35", vec![
                ParityNode::text("12345678", "font-mono text-[11px] text-[#1E78B8] dark:text-[#6CB8EB] tabular-nums"),
                ParityNode::text("fn main() {\n\tlet x = 8;\n\tlet y = x;\n}", "font-mono text-xs text-[#1E78B8] dark:text-[#6CB8EB] whitespace-pre tab-8"),
            ])),
        ])),
        // Flagged fix: baseline alignment with horizontal reference guide rule
        PreviewSpec::util("util-vertical-align", compare_row(vec![
            ("align-top", ParityNode::stack("w-40 h-16 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10", vec![
                ParityNode::empty_box("absolute inset-x-2 top-3 h-[1px] bg-sky-600/45 dark:bg-sky-400/45"),
                ParityNode::row("absolute inset-0 px-3 py-2.5 items-start gap-2", vec![
                    ParityNode::text("Aa", "text-2xl font-bold text-[#111622] dark:text-[#F0F3F9] leading-none"),
                    ParityNode::text("top", "font-mono text-xs font-semibold text-[#1E78B8] dark:text-[#6CB8EB] align-top"),
                ]),
            ])),
            ("align-middle", ParityNode::stack("w-40 h-16 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10", vec![
                ParityNode::empty_box("absolute inset-x-2 top-8 h-[1px] bg-sky-600/45 dark:bg-sky-400/45"),
                ParityNode::row("absolute inset-0 px-3 py-2.5 items-center gap-2", vec![
                    ParityNode::text("Aa", "text-2xl font-bold text-[#111622] dark:text-[#F0F3F9] leading-none"),
                    ParityNode::text("mid", "font-mono text-xs font-semibold text-[#1E78B8] dark:text-[#6CB8EB] align-middle"),
                ]),
            ])),
            ("align-bottom", ParityNode::stack("w-40 h-16 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10", vec![
                ParityNode::empty_box("absolute inset-x-2 bottom-3 h-[1px] bg-amber-600/55 dark:bg-amber-400/55"),
                ParityNode::row("absolute inset-0 px-3 py-2.5 items-end gap-2", vec![
                    ParityNode::text("Aa", "text-2xl font-bold text-[#111622] dark:text-[#F0F3F9] leading-none"),
                    ParityNode::text("bot", "font-mono text-xs font-semibold text-[#B4620E] dark:text-[#E5A85C] align-bottom"),
                ]),
            ])),
        ])),
        PreviewSpec::util("util-white-space", compare_row(vec![
            ("whitespace-normal", ParityNode::box_with("w-48 p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 rounded-xl", ParityNode::text("Collapses   extra   spaces", "text-xs text-[#111622] dark:text-[#F0F3F9] whitespace-normal"))),
            ("whitespace-pre", ParityNode::box_with("w-48 p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-sky-600/35 dark:border-sky-400/35 rounded-xl", ParityNode::text("Line 1\n    Indented", "font-mono text-xs text-[#1E78B8] dark:text-[#6CB8EB] whitespace-pre"))),
        ])),
        PreviewSpec::util("util-word-break", compare_row(vec![
            ("break-normal", ParityNode::box_with("w-44 p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 rounded-xl", ParityNode::text("Rust Iced style engine", "text-xs text-[#111622] dark:text-[#F0F3F9] break-normal"))),
            ("break-all", ParityNode::box_with("w-36 p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-sky-600/35 dark:border-sky-400/35 rounded-xl", ParityNode::text("supercalifragilistic", "font-mono text-xs text-[#1E78B8] dark:text-[#6CB8EB] break-all"))),
        ])),
        PreviewSpec::util("util-overflow-wrap", compare_row(vec![
            ("wrap-normal", ParityNode::box_with("w-44 p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 rounded-xl", ParityNode::text("Standard word wrapping", "text-xs text-[#111622] dark:text-[#F0F3F9] wrap-normal"))),
            ("wrap-break-word", ParityNode::box_with("w-36 p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-sky-600/35 dark:border-sky-400/35 rounded-xl", ParityNode::text("unbreakabletokenvalue", "font-mono text-xs text-[#1E78B8] dark:text-[#6CB8EB] wrap-break-word"))),
        ])),
        // Flagged fix: long hyphenating word with soft hyphens in tight container
        PreviewSpec::util("util-hyphens", compare_row(vec![
            ("hyphens-none", ParityNode::box_with("w-36 p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 rounded-xl overflow-hidden", ParityNode::text("inter\u{00AD}national\u{00AD}ization layout", "text-xs text-[#111622] dark:text-[#F0F3F9] hyphens-none"))),
            ("hyphens-manual", ParityNode::box_with("w-36 p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-amber-600/35 dark:border-amber-400/35 rounded-xl", ParityNode::text("inter\u{00AD}national\u{00AD}ization layout", "text-xs text-[#B4620E] dark:text-[#E5A85C] hyphens-manual"))),
            ("hyphens-auto", ParityNode::box_with("w-36 p-3 bg-[#F6F8FB] dark:bg-[#1F2430] border border-sky-600/35 dark:border-sky-400/35 rounded-xl", ParityNode::text("extraordinary implementation", "text-xs text-[#1E78B8] dark:text-[#6CB8EB] hyphens-auto"))),
        ])),
        PreviewSpec::util("util-content", compare_row(vec![
            ("before:content-['*']", ParityNode::box_with("px-4 py-3 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border-2 border-amber-600/45 dark:border-amber-400/45 before:content-['*_'] before:text-amber-600 dark:before:text-amber-400", ParityNode::text("Required Field", "text-base font-bold text-[#111622] dark:text-[#F0F3F9]"))),
            ("after:content-['_NEW']", ParityNode::box_with("px-4 py-3 rounded-xl bg-[#1E78B8] dark:bg-[#2580C2] after:content-['_NEW'] after:text-[#F5E027]", ParityNode::text("ISS Release", "text-base font-bold text-white"))),
        ])),
    ]
}

// Inline geometric SVG data URL (80x80) for genuine `bg-cover` / `bg-contain` / `bg-auto` rendering
// (zero green, zero purple: deep navy, cerulean, warm amber, crisp cream).
const GEO_BG_SVG: &str = "bg-[url('data:image/svg+xml,<svg%20xmlns=%27http://www.w3.org/2000/svg%27%20width=%2780%27%20height=%2780%27%20viewBox=%270%200%2080%2080%27><rect%20width=%2780%27%20height=%2780%27%20fill=%27%230F172A%27/><rect%20x=%276%27%20y=%276%27%20width=%2768%27%20height=%2768%27%20rx=%2710%27%20fill=%27none%27%20stroke=%27%236CB8EB%27%20stroke-width=%273%27/><circle%20cx=%2740%27%20cy=%2740%27%20r=%2722%27%20fill=%27%231E78B8%27/><rect%20x=%2732%27%20y=%2732%27%20width=%2716%27%20height=%2716%27%20rx=%273%27%20fill=%27%23E5A85C%27/></svg>')]";

fn backgrounds_borders_specs() -> Vec<PreviewSpec> {
    let _ = GEO_BG_SVG;
    vec![
        // Section 6: Backgrounds (6 static; color=WASM, image=interactive)
        // Flagged fix: mini scrolled frame schematic showing viewport-locked vs local vs scroll bands
        PreviewSpec::util("util-background-attachment", compare_row(vec![
            ("bg-fixed", ParityNode::row("w-40 h-24 p-2 gap-2 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 bg-linear-to-b from-[#1E78B8] via-[#0F4C81] to-[#0F172A] bg-fixed bg-origin-border items-stretch shadow-sm", vec![
                ParityNode::col("flex-1 justify-between", vec![
                    ParityNode::box_with("px-2 py-1 rounded bg-white/85 dark:bg-[#171B24]/85", ParityNode::text("Pinned", "font-mono text-[11px] font-semibold text-[#111622] dark:text-[#F0F3F9]")),
                    ParityNode::box_with("px-2 py-1 rounded bg-white/70 dark:bg-[#171B24]/70", ParityNode::text("Viewport", "font-mono text-[11px] text-[#475166] dark:text-[#9AA5BA]")),
                ]),
                ParityNode::box_with("w-1.5 h-full rounded-full bg-white/25 flex items-start", ParityNode::empty_box("w-full h-8 rounded-full bg-white")),
            ])),
            ("bg-local", ParityNode::row("w-40 h-24 p-2 gap-2 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 bg-linear-to-b from-[#E5A85C] via-[#B4620E] to-[#1E293B] bg-local bg-origin-border items-stretch shadow-sm", vec![
                ParityNode::col("flex-1 justify-center", vec![
                    ParityNode::box_with("px-2 py-1.5 rounded bg-white/88 dark:bg-[#171B24]/88", ParityNode::text("Moves w/ text", "font-mono text-[11px] font-semibold text-[#111622] dark:text-[#F0F3F9]")),
                ]),
                ParityNode::box_with("w-1.5 h-full rounded-full bg-white/25 flex items-center", ParityNode::empty_box("w-full h-8 rounded-full bg-white")),
            ])),
            ("bg-scroll", ParityNode::row("w-40 h-24 p-2 gap-2 rounded-xl overflow-hidden border border-[#111622]/12 dark:border-white/12 bg-linear-to-b from-[#1E293B] via-[#334155] to-[#1E78B8] bg-scroll bg-origin-border items-stretch shadow-sm", vec![
                ParityNode::col("flex-1 justify-end", vec![
                    ParityNode::box_with("px-2 py-1.5 rounded bg-white/88 dark:bg-[#171B24]/88", ParityNode::text("Box locked", "font-mono text-[11px] font-semibold text-[#111622] dark:text-[#F0F3F9]")),
                ]),
                ParityNode::box_with("w-1.5 h-full rounded-full bg-white/25 flex items-end", ParityNode::empty_box("w-full h-8 rounded-full bg-white")),
            ])),
        ])),
        PreviewSpec::util("util-background-clip", compare_row(vec![
            ("bg-clip-border", ParityNode::empty_box("w-36 h-24 p-3 border-8 border-dashed border-[#B4620E] dark:border-[#E5A85C] bg-[#1E78B8] rounded-xl bg-clip-border")),
            ("bg-clip-padding", ParityNode::empty_box("w-36 h-24 p-3 border-8 border-dashed border-[#B4620E] dark:border-[#E5A85C] bg-[#1E78B8] rounded-xl bg-clip-padding")),
            ("bg-clip-content", ParityNode::empty_box("w-36 h-24 p-3 border-8 border-dashed border-[#B4620E] dark:border-[#E5A85C] bg-[#1E78B8] rounded-xl bg-clip-content")),
        ])),
        PreviewSpec::util("util-background-origin", compare_row(vec![
            ("bg-origin-border", ParityNode::empty_box("w-36 h-22 p-2.5 border-4 border-dashed border-[#111622]/30 dark:border-white/35 bg-linear-to-br from-[#0F4C81] to-[#E5A85C] rounded-xl bg-origin-border")),
            ("bg-origin-padding", ParityNode::empty_box("w-36 h-22 p-2.5 border-4 border-dashed border-[#111622]/30 dark:border-white/35 bg-linear-to-br from-[#0F4C81] to-[#E5A85C] rounded-xl bg-origin-padding")),
            ("bg-origin-content", ParityNode::empty_box("w-36 h-22 p-2.5 border-4 border-dashed border-[#111622]/30 dark:border-white/35 bg-linear-to-br from-[#0F4C81] to-[#E5A85C] rounded-xl bg-origin-content")),
        ])),
        PreviewSpec::util("util-background-position", compare_row(vec![
            ("bg-left-top", ParityNode::empty_box("w-40 h-24 rounded-xl border border-[#111622]/12 dark:border-white/12 bg-radial-[at_15%_15%] from-[#E5A85C] via-[#1E78B8] to-[#0F172A] bg-left-top bg-origin-border")),
            ("bg-center", ParityNode::empty_box("w-40 h-24 rounded-xl border border-[#111622]/12 dark:border-white/12 bg-radial from-[#E5A85C] via-[#1E78B8] to-[#0F172A] bg-center bg-origin-border")),
            ("bg-right-bottom", ParityNode::empty_box("w-40 h-24 rounded-xl border border-[#111622]/12 dark:border-white/12 bg-radial-[at_85%_85%] from-[#E5A85C] via-[#1E78B8] to-[#0F172A] bg-right-bottom bg-origin-border")),
        ])),
        PreviewSpec::util("util-background-repeat", compare_row(vec![
            ("bg-repeat", ParityNode::empty_box("w-40 h-24 rounded-xl border border-[#111622]/12 dark:border-white/12 bg-linear-to-r from-[#0F4C81] to-[#6CB8EB] bg-[length:36px_24px] bg-repeat bg-origin-border")),
            ("bg-no-repeat", ParityNode::empty_box("w-40 h-24 rounded-xl border border-[#111622]/12 dark:border-white/12 bg-[#0F172A] bg-linear-to-r from-[#0F4C81] to-[#6CB8EB] bg-[length:72px_48px] bg-no-repeat bg-origin-border")),
            ("bg-repeat-x", ParityNode::empty_box("w-40 h-24 rounded-xl border border-[#111622]/12 dark:border-white/12 bg-[#0F172A] bg-linear-to-r from-[#0F4C81] to-[#6CB8EB] bg-[length:36px_32px] bg-repeat-x bg-origin-border")),
        ])),
        // Flagged fix: genuine bg-cover / bg-contain / bg-auto on an inline geometric SVG (no fake bg-[length:...])
        PreviewSpec::util("util-background-size", compare_row(vec![
            ("bg-cover", ParityNode::empty_box("w-40 h-24 rounded-xl border border-[#111622]/12 dark:border-white/12 bg-[#0F172A] bg-[url('data:image/svg+xml,<svg%20xmlns=%27http://www.w3.org/2000/svg%27%20width=%2780%27%20height=%2780%27%20viewBox=%270%200%2080%2080%27><rect%20width=%2780%27%20height=%2780%27%20fill=%27%230F172A%27/><rect%20x=%276%27%20y=%276%27%20width=%2768%27%20height=%2768%27%20rx=%2710%27%20fill=%27none%27%20stroke=%27%236CB8EB%27%20stroke-width=%273%27/><circle%20cx=%2740%27%20cy=%2740%27%20r=%2722%27%20fill=%27%231E78B8%27/><rect%20x=%2732%27%20y=%2732%27%20width=%2716%27%20height=%2716%27%20rx=%273%27%20fill=%27%23E5A85C%27/></svg>')] bg-no-repeat bg-center bg-cover")),
            ("bg-contain", ParityNode::empty_box("w-40 h-24 rounded-xl border border-[#111622]/12 dark:border-white/12 bg-[#0F172A] bg-[url('data:image/svg+xml,<svg%20xmlns=%27http://www.w3.org/2000/svg%27%20width=%2780%27%20height=%2780%27%20viewBox=%270%200%2080%2080%27><rect%20width=%2780%27%20height=%2780%27%20fill=%27%230F172A%27/><rect%20x=%276%27%20y=%276%27%20width=%2768%27%20height=%2768%27%20rx=%2710%27%20fill=%27none%27%20stroke=%27%236CB8EB%27%20stroke-width=%273%27/><circle%20cx=%2740%27%20cy=%2740%27%20r=%2722%27%20fill=%27%231E78B8%27/><rect%20x=%2732%27%20y=%2732%27%20width=%2716%27%20height=%2716%27%20rx=%273%27%20fill=%27%23E5A85C%27/></svg>')] bg-no-repeat bg-center bg-contain")),
            ("bg-auto", ParityNode::empty_box("w-40 h-24 rounded-xl border border-[#111622]/12 dark:border-white/12 bg-[#0F172A] bg-[url('data:image/svg+xml,<svg%20xmlns=%27http://www.w3.org/2000/svg%27%20width=%2748%27%20height=%2748%27%20viewBox=%270%200%2080%2080%27><rect%20width=%2780%27%20height=%2780%27%20fill=%27%230F172A%27/><rect%20x=%276%27%20y=%276%27%20width=%2768%27%20height=%2768%27%20rx=%2710%27%20fill=%27none%27%20stroke=%27%236CB8EB%27%20stroke-width=%273%27/><circle%20cx=%2740%27%20cy=%2740%27%20r=%2722%27%20fill=%27%231E78B8%27/><rect%20x=%2732%27%20y=%2732%27%20width=%2716%27%20height=%2716%27%20rx=%273%27%20fill=%27%23E5A85C%27/></svg>')] bg-no-repeat bg-center bg-auto")),
        ])),
        // Section 7: Borders (6 static; border-radius & border-style are multi-frame in interactive.rs)
        PreviewSpec::util("util-border-width", compare_row(vec![
            ("border / 1px", ParityNode::box_with("w-36 h-22 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#1E78B8] dark:border-[#6CB8EB] flex items-center justify-center", ParityNode::text("1px", "font-mono text-sm font-bold text-[#111622] dark:text-[#F0F3F9] tabular-nums"))),
            ("border-4 / 4px", ParityNode::box_with("w-36 h-22 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border-4 border-[#1E78B8] dark:border-[#6CB8EB] flex items-center justify-center", ParityNode::text("4px", "font-mono text-sm font-bold text-[#1E78B8] dark:text-[#6CB8EB] tabular-nums"))),
            ("border-8 / 8px", ParityNode::box_with("w-36 h-22 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border-8 border-[#B4620E] dark:border-[#E5A85C] flex items-center justify-center", ParityNode::text("8px", "font-mono text-sm font-bold text-[#B4620E] dark:text-[#E5A85C] tabular-nums"))),
        ])),
        PreviewSpec::util("util-border-color", compare_row(vec![
            ("border-sky-600", ParityNode::box_with("w-32 h-20 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border-2 border-sky-600 dark:border-sky-400 flex items-center justify-center", ParityNode::text("Cerulean", "text-xs font-semibold text-[#1E78B8] dark:text-[#6CB8EB]"))),
            ("border-amber-600", ParityNode::box_with("w-32 h-20 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border-2 border-amber-600 dark:border-amber-400 flex items-center justify-center", ParityNode::text("Amber", "text-xs font-semibold text-[#B4620E] dark:text-[#E5A85C]"))),
            ("border-slate-400", ParityNode::box_with("w-32 h-20 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border-2 border-slate-400 dark:border-slate-500 flex items-center justify-center", ParityNode::text("Neutral", "text-xs font-semibold text-[#475166] dark:text-[#9AA5BA]"))),
        ])),
        PreviewSpec::util("util-outline-width", compare_row(vec![
            ("outline-1", ParityNode::box_with("w-32 h-20 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] outline-1 outline-sky-600 dark:outline-sky-400 flex items-center justify-center", ParityNode::text("1px", "font-mono text-sm font-bold text-[#111622] dark:text-[#F0F3F9] tabular-nums"))),
            ("outline-4", ParityNode::box_with("w-32 h-20 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] outline-4 outline-sky-600 dark:outline-sky-400 flex items-center justify-center", ParityNode::text("4px", "font-mono text-sm font-bold text-[#1E78B8] dark:text-[#6CB8EB] tabular-nums"))),
            ("outline-8", ParityNode::box_with("w-32 h-20 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] outline-8 outline-amber-600 dark:outline-amber-400 flex items-center justify-center", ParityNode::text("8px", "font-mono text-sm font-bold text-[#B4620E] dark:text-[#E5A85C] tabular-nums"))),
        ])),
        PreviewSpec::util("util-outline-color", compare_row(vec![
            ("outline-sky-600", ParityNode::box_with("w-32 h-18 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] outline-2 outline-sky-600 dark:outline-sky-400 flex items-center justify-center", ParityNode::text("Cerulean", "text-xs font-semibold text-[#1E78B8] dark:text-[#6CB8EB]"))),
            ("outline-amber-600", ParityNode::box_with("w-32 h-18 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] outline-2 outline-amber-600 dark:outline-amber-400 flex items-center justify-center", ParityNode::text("Amber", "text-xs font-semibold text-[#B4620E] dark:text-[#E5A85C]"))),
            ("outline-rose-500", ParityNode::box_with("w-32 h-18 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] outline-2 outline-rose-500 flex items-center justify-center", ParityNode::text("Coral", "text-xs font-semibold text-[#B8475B] dark:text-[#E88294]"))),
        ])),
        PreviewSpec::util("util-outline-style", compare_row(vec![
            ("outline-solid", ParityNode::box_with("w-32 h-18 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] outline-2 outline-solid outline-sky-600 dark:outline-sky-400 flex items-center justify-center", ParityNode::text("solid", "font-mono text-xs text-[#111622] dark:text-[#F0F3F9]"))),
            ("outline-dashed", ParityNode::box_with("w-32 h-18 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] outline-2 outline-dashed outline-amber-600 dark:outline-amber-400 flex items-center justify-center", ParityNode::text("dashed", "font-mono text-xs text-[#B4620E] dark:text-[#E5A85C]"))),
            ("outline-dotted", ParityNode::box_with("w-32 h-18 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] outline-2 outline-dotted outline-sky-600 dark:outline-sky-400 flex items-center justify-center", ParityNode::text("dotted", "font-mono text-xs text-[#1E78B8] dark:text-[#6CB8EB]"))),
        ])),
        PreviewSpec::util("util-outline-offset", compare_row(vec![
            ("outline-offset-0", ParityNode::box_with("w-28 h-16 rounded-xl bg-[#1E78B8] dark:bg-[#2580C2] outline-2 outline-amber-500 outline-offset-0 flex items-center justify-center", ParityNode::text("0px", "font-mono text-xs font-semibold text-white tabular-nums"))),
            ("outline-offset-2", ParityNode::box_with("w-28 h-16 rounded-xl bg-[#1E78B8] dark:bg-[#2580C2] outline-2 outline-amber-500 outline-offset-2 flex items-center justify-center", ParityNode::text("2px", "font-mono text-xs font-semibold text-white tabular-nums"))),
            ("outline-offset-4", ParityNode::box_with("w-28 h-16 rounded-xl bg-[#1E78B8] dark:bg-[#2580C2] outline-2 outline-amber-500 outline-offset-4 flex items-center justify-center", ParityNode::text("4px", "font-mono text-xs font-semibold text-white tabular-nums"))),
        ])),
    ]
}

pub fn specs() -> Vec<PreviewSpec> {
    let mut out = Vec::with_capacity(42);
    out.extend(typography_specs());
    out.extend(backgrounds_borders_specs());
    out
}
