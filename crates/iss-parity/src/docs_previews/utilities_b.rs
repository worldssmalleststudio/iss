//! Real `iced_tiny_skia` previews for Sections 5-7 (Typography, Backgrounds, Borders: 48 utilities).
//!
//! Styled with the singular Royal Orchid Dusk studio system (`studio_theme.rs`).

use crate::fixtures::ParityNode;

use super::studio_theme::studio_specimen_tile;
use super::{compare_row, PreviewSpec};

fn specimen_card(inner: ParityNode) -> ParityNode {
    ParityNode::box_with(
        "w-full px-2.5 py-2 rounded-xl bg-[#221f33] border border-white/8",
        inner,
    )
}

fn typography_specs() -> Vec<PreviewSpec> {
    vec![
        PreviewSpec::util("util-font-family", compare_row(vec![
            ("font-sans", specimen_card(ParityNode::col("gap-0.5", vec![
                ParityNode::text("Aa Bb Cc", "font-sans text-lg font-semibold text-[#f2f0f7]"),
                ParityNode::text("Inter UI", "text-[9px] text-[#a5a0b8]"),
            ]))),
            ("font-serif", specimen_card(ParityNode::col("gap-0.5", vec![
                ParityNode::text("Aa Bb Cc", "font-serif text-lg font-semibold text-[#f2f0f7]"),
                ParityNode::text("Editorial", "text-[9px] text-[#a5a0b8]"),
            ]))),
            ("font-mono", specimen_card(ParityNode::col("gap-0.5", vec![
                ParityNode::text("Aa Bb Cc", "font-mono text-lg font-semibold text-[#f5d0fe]"),
                ParityNode::text("Code 01", "text-[9px] text-[#a5a0b8]"),
            ]))),
        ])),
        PreviewSpec::util("util-font-size", compare_row(vec![
            ("text-xs · 12px", specimen_card(ParityNode::text("Quick brown fox", "text-xs font-medium text-[#f2f0f7]"))),
            ("text-base · 16px", specimen_card(ParityNode::text("Quick fox", "text-base font-medium text-[#f2f0f7]"))),
            ("text-2xl · 24px", specimen_card(ParityNode::text("Heading", "text-2xl font-semibold text-[#f5d0fe]"))),
        ])),
        PreviewSpec::util("util-font-smoothing", compare_row(vec![
            ("antialiased", specimen_card(ParityNode::col("gap-0.5", vec![
                ParityNode::text("Crisp Glyphs", "text-base font-semibold text-[#f2f0f7] antialiased"),
                ParityNode::text("Subtle edge blend", "text-[10px] text-[#a5a0b8]"),
            ]))),
            ("subpixel-antialiased", specimen_card(ParityNode::col("gap-0.5", vec![
                ParityNode::text("Crisp Glyphs", "text-base font-semibold text-[#f5d0fe] subpixel-antialiased"),
                ParityNode::text("Full subpixel weight", "text-[10px] text-[#a5a0b8]"),
            ]))),
        ])),
        PreviewSpec::util("util-font-style", compare_row(vec![
            ("not-italic", specimen_card(ParityNode::text("Regular Copy", "text-base font-medium text-[#f2f0f7] not-italic"))),
            ("italic", specimen_card(ParityNode::text("Italic Accent", "text-base font-medium text-[#f5d0fe] italic"))),
        ])),
        PreviewSpec::util("util-font-weight", compare_row(vec![
            ("font-normal · 400", specimen_card(ParityNode::text("Body 400", "text-base font-normal text-[#f2f0f7]"))),
            ("font-semibold · 600", specimen_card(ParityNode::text("Title 600", "text-base font-semibold text-[#f2f0f7]"))),
            ("font-bold · 700", specimen_card(ParityNode::text("Hero 700", "text-base font-bold text-[#f5d0fe]"))),
        ])),
        PreviewSpec::util("util-font-stretch", compare_row(vec![
            ("condensed", specimen_card(ParityNode::text("Condensed", "text-sm font-semibold text-[#f2f0f7] font-stretch-condensed"))),
            ("normal", specimen_card(ParityNode::text("Normal", "text-sm font-semibold text-[#f2f0f7] font-stretch-normal"))),
            ("expanded", specimen_card(ParityNode::text("Expanded", "text-sm font-semibold text-[#f5d0fe] font-stretch-expanded"))),
        ])),
        PreviewSpec::util("util-font-variant-numeric", compare_row(vec![
            ("tabular-nums", specimen_card(ParityNode::col("gap-1 items-end", vec![
                ParityNode::text("1,234.50", "font-mono text-sm font-semibold text-[#f2f0f7] tabular-nums"),
                ParityNode::text("8,901.25", "font-mono text-sm font-semibold text-[#f5d0fe] tabular-nums"),
            ]))),
            ("slashed-zero", specimen_card(ParityNode::col("gap-0.5", vec![
                ParityNode::text("0123456789", "font-mono text-sm font-semibold text-[#f2f0f7] slashed-zero"),
                ParityNode::text("Aligned metrics", "text-[9px] text-[#a5a0b8]"),
            ]))),
        ])),
        PreviewSpec::util("util-font-feature-settings", compare_row(vec![
            ("font-features-['tnum']", specimen_card(ParityNode::text("00:42:18", "font-mono text-base font-semibold text-[#f2f0f7] font-features-['tnum']"))),
            ("font-features-['ss01']", specimen_card(ParityNode::text("Rust Iced", "text-base font-semibold text-[#f5d0fe] font-features-['ss01']"))),
        ])),
        PreviewSpec::util("util-letter-spacing", compare_row(vec![
            ("tracking-tight", specimen_card(ParityNode::text("ISS ENGINE", "text-xs font-semibold text-[#f2f0f7] tracking-tight"))),
            ("tracking-normal", specimen_card(ParityNode::text("ISS ENGINE", "text-xs font-semibold text-[#f2f0f7] tracking-normal"))),
            ("tracking-widest", specimen_card(ParityNode::text("ISS ENGINE", "text-xs font-semibold text-[#f5d0fe] tracking-widest"))),
        ])),
        PreviewSpec::util("util-line-clamp", compare_row(vec![
            ("line-clamp-1", ParityNode::box_with("w-44 p-2.5 rounded-xl bg-[#221f33] border border-white/8", ParityNode::text("Compile-time validated Tailwind CSS v4 styling for native Rust Iced desktop apps.", "text-[11px] text-[#f2f0f7] line-clamp-1"))),
            ("line-clamp-2", ParityNode::box_with("w-44 p-2.5 rounded-xl bg-[#221f33] border border-white/8", ParityNode::text("Compile-time validated Tailwind CSS v4 styling for native Rust Iced desktop apps.", "text-[11px] text-[#a5a0b8] line-clamp-2"))),
        ])),
        PreviewSpec::util("util-line-height", compare_row(vec![
            ("leading-tight", ParityNode::box_with("w-32 p-2 rounded-xl bg-[#221f33] border border-white/8", ParityNode::text("Tight vertical rhythm across lines.", "text-[11px] text-[#f2f0f7] leading-tight"))),
            ("leading-relaxed", ParityNode::box_with("w-32 p-2 rounded-xl bg-[#221f33] border border-white/8", ParityNode::text("Relaxed vertical rhythm across lines.", "text-[11px] text-[#f2f0f7] leading-relaxed"))),
            ("leading-loose", ParityNode::box_with("w-32 p-2 rounded-xl bg-[#221f33] border border-white/8", ParityNode::text("Loose vertical rhythm across lines.", "text-[11px] text-[#f5d0fe] leading-loose"))),
        ])),
        PreviewSpec::util("util-list-style-image", compare_row(vec![
            ("list-image-none", ParityNode::list("w-40 p-2.5 rounded-xl bg-[#221f33] border border-white/8 list-disc list-inside list-image-none gap-1", vec![
                ParityNode::list_item("Standard bullet", "text-[11px] text-[#f2f0f7]"),
                ParityNode::list_item("Clean spacing", "text-[11px] text-[#a5a0b8]"),
            ])),
            ("list-['->']", ParityNode::list("w-40 p-2.5 rounded-xl bg-[#221f33] border border-violet-400/30 list-['->'] list-inside gap-1", vec![
                ParityNode::list_item("Custom marker", "text-[11px] text-[#f5d0fe]"),
                ParityNode::list_item("Native Iced list", "text-[11px] text-[#c4b5fd]"),
            ])),
        ])),
        PreviewSpec::util("util-list-style-position", compare_row(vec![
            ("list-inside", ParityNode::list("w-40 p-2.5 bg-[#221f33] border border-white/8 rounded-xl list-disc list-inside gap-1", vec![
                ParityNode::list_item("Inside marker", "text-[11px] text-[#f2f0f7]"),
                ParityNode::list_item("Aligned item", "text-[11px] text-[#a5a0b8]"),
            ])),
            ("list-outside", ParityNode::list("w-40 p-2.5 pl-6 bg-[#221f33] border border-violet-400/30 rounded-xl list-disc list-outside gap-1", vec![
                ParityNode::list_item("Outside marker", "text-[11px] text-[#f2f0f7]"),
                ParityNode::list_item("Hanging indent", "text-[11px] text-[#c4b5fd]"),
            ])),
        ])),
        PreviewSpec::util("util-list-style-type", compare_row(vec![
            ("list-disc", ParityNode::list("w-32 p-2 bg-[#221f33] border border-white/8 rounded-xl list-disc list-inside gap-1", vec![
                ParityNode::list_item("First item", "text-[11px] text-[#f2f0f7]"),
                ParityNode::list_item("Second item", "text-[11px] text-[#a5a0b8]"),
            ])),
            ("list-decimal", ParityNode::list("w-32 p-2 bg-[#221f33] border border-white/8 rounded-xl list-decimal list-inside gap-1", vec![
                ParityNode::list_item("Step one", "text-[11px] text-[#f2f0f7]"),
                ParityNode::list_item("Step two", "text-[11px] text-[#a5a0b8]"),
            ])),
            ("list-none", ParityNode::list("w-32 p-2 bg-[#221f33] border border-white/8 rounded-xl list-none gap-1", vec![
                ParityNode::list_item("Plain row", "text-[11px] text-[#f2f0f7]"),
                ParityNode::list_item("No marker", "text-[11px] text-[#a5a0b8]"),
            ])),
        ])),
        PreviewSpec::util("util-text-align", compare_row(vec![
            ("text-left", specimen_card(ParityNode::text("Left aligned", "w-full text-xs text-[#f2f0f7] text-left"))),
            ("text-center", specimen_card(ParityNode::text("Centered", "w-full text-xs text-[#f2f0f7] text-center"))),
            ("text-right", specimen_card(ParityNode::text("Right aligned", "w-full text-xs text-[#f5d0fe] text-right"))),
        ])),
        PreviewSpec::util("util-color", compare_row(vec![
            ("text-[#f2f0f7]", specimen_card(ParityNode::text("Primary Ink", "text-sm font-bold text-[#f2f0f7]"))),
            ("text-violet-400", specimen_card(ParityNode::text("Royal Orchid", "text-sm font-bold text-violet-400"))),
            ("text-fuchsia-200", specimen_card(ParityNode::text("Orchid Pink", "text-sm font-bold text-fuchsia-200"))),
        ])),
        PreviewSpec::util("util-text-decoration-line", compare_row(vec![
            ("underline", specimen_card(ParityNode::text("Underline", "text-sm font-medium text-[#f2f0f7] underline decoration-violet-400"))),
            ("overline", specimen_card(ParityNode::text("Overline", "text-sm font-medium text-[#f2f0f7] overline decoration-fuchsia-300"))),
            ("line-through", specimen_card(ParityNode::text("Deprecated", "text-sm font-medium text-[#a5a0b8] line-through"))),
        ])),
        PreviewSpec::util("util-text-decoration-color", compare_row(vec![
            ("decoration-violet-400", specimen_card(ParityNode::text("Orchid", "text-sm font-semibold text-[#f2f0f7] underline decoration-2 decoration-violet-400"))),
            ("decoration-fuchsia-300", specimen_card(ParityNode::text("Blush", "text-sm font-semibold text-[#f2f0f7] underline decoration-2 decoration-fuchsia-300"))),
            ("decoration-indigo-400", specimen_card(ParityNode::text("Indigo", "text-sm font-semibold text-[#f2f0f7] underline decoration-2 decoration-indigo-400"))),
        ])),
        PreviewSpec::util("util-text-decoration-style", compare_row(vec![
            ("decoration-solid", specimen_card(ParityNode::text("Solid", "text-sm font-semibold text-[#f2f0f7] underline decoration-2 decoration-solid decoration-violet-400"))),
            ("decoration-dashed", specimen_card(ParityNode::text("Dashed", "text-sm font-semibold text-[#f2f0f7] underline decoration-2 decoration-dashed decoration-fuchsia-300"))),
            ("decoration-wavy", specimen_card(ParityNode::text("Wavy", "text-sm font-semibold text-[#f2f0f7] underline decoration-2 decoration-wavy decoration-violet-300"))),
        ])),
        PreviewSpec::util("util-text-decoration-thickness", compare_row(vec![
            ("decoration-1", specimen_card(ParityNode::text("1px Stroke", "text-sm font-semibold text-[#f2f0f7] underline decoration-1 decoration-violet-400"))),
            ("decoration-2", specimen_card(ParityNode::text("2px Stroke", "text-sm font-semibold text-[#f2f0f7] underline decoration-2 decoration-violet-400"))),
            ("decoration-4", specimen_card(ParityNode::text("4px Stroke", "text-sm font-semibold text-[#f2f0f7] underline decoration-4 decoration-fuchsia-300"))),
        ])),
        PreviewSpec::util("util-text-underline-offset", compare_row(vec![
            ("underline-offset-1", specimen_card(ParityNode::text("Offset 1px", "text-sm font-semibold text-[#f2f0f7] underline decoration-violet-400 underline-offset-1"))),
            ("underline-offset-4", specimen_card(ParityNode::text("Offset 4px", "text-sm font-semibold text-[#f2f0f7] underline decoration-violet-400 underline-offset-4"))),
            ("underline-offset-8", specimen_card(ParityNode::text("Offset 8px", "text-sm font-semibold text-[#f2f0f7] underline decoration-fuchsia-300 underline-offset-8"))),
        ])),
        PreviewSpec::util("util-text-transform", compare_row(vec![
            ("uppercase", specimen_card(ParityNode::text("iss engine", "text-xs font-semibold text-[#f2f0f7] uppercase"))),
            ("capitalize", specimen_card(ParityNode::text("iss engine", "text-xs font-semibold text-[#f2f0f7] capitalize"))),
            ("lowercase", specimen_card(ParityNode::text("ISS ENGINE", "text-xs font-semibold text-[#f5d0fe] lowercase"))),
        ])),
        PreviewSpec::util("util-text-overflow", compare_row(vec![
            ("truncate", ParityNode::box_with("w-36 bg-[#221f33] border border-white/8 px-2.5 py-2 rounded-xl", ParityNode::text("Compile-time desktop stylesheet", "w-full text-xs text-[#f2f0f7] truncate"))),
            ("text-clip", ParityNode::box_with("w-36 bg-[#221f33] border border-white/8 px-2.5 py-2 rounded-xl overflow-hidden", ParityNode::text("Compile-time desktop stylesheet", "w-full text-xs text-[#a5a0b8] whitespace-nowrap text-clip"))),
        ])),
        PreviewSpec::util("util-text-wrap", compare_row(vec![
            ("text-wrap", ParityNode::box_with("w-32 p-2.5 bg-[#221f33] border border-white/8 rounded-xl", ParityNode::text("Wraps naturally across lines", "text-[11px] text-[#f2f0f7] text-wrap"))),
            ("text-balance", ParityNode::box_with("w-36 p-2.5 bg-[#221f33] border border-violet-400/30 rounded-xl", ParityNode::text("Balanced multi line heading", "text-[11px] text-[#f5d0fe] text-balance"))),
        ])),
        PreviewSpec::util("util-text-indent", compare_row(vec![
            ("indent-0", ParityNode::box_with("w-40 p-2.5 bg-[#221f33] border border-white/8 rounded-xl", ParityNode::text("First line starts at the left edge.", "text-[11px] text-[#f2f0f7] indent-0"))),
            ("indent-6", ParityNode::box_with("w-40 p-2.5 bg-[#221f33] border border-violet-400/30 rounded-xl", ParityNode::text("First line indented by 24px.", "text-[11px] text-[#f5d0fe] indent-6"))),
        ])),
        PreviewSpec::util("util-tab-size", compare_row(vec![
            ("tab-2", specimen_card(ParityNode::text("\tlet x = 2;", "font-mono text-xs text-[#f2f0f7] whitespace-pre tab-2"))),
            ("tab-8", specimen_card(ParityNode::text("\tlet x = 8;", "font-mono text-xs text-[#f5d0fe] whitespace-pre tab-8"))),
        ])),
        PreviewSpec::util("util-vertical-align", compare_row(vec![
            ("align-top", ParityNode::row("h-12 px-2.5 rounded-xl bg-[#221f33] border border-white/8 items-start gap-1", vec![
                ParityNode::text("Aa", "text-xl font-bold text-[#f2f0f7]"),
                ParityNode::text("top", "font-mono text-[10px] text-[#f5d0fe] align-top"),
            ])),
            ("align-middle", ParityNode::row("h-12 px-2.5 rounded-xl bg-[#221f33] border border-white/8 items-center gap-1", vec![
                ParityNode::text("Aa", "text-xl font-bold text-[#f2f0f7]"),
                ParityNode::text("mid", "font-mono text-[10px] text-[#f5d0fe] align-middle"),
            ])),
            ("align-bottom", ParityNode::row("h-12 px-2.5 rounded-xl bg-[#221f33] border border-white/8 items-end gap-1", vec![
                ParityNode::text("Aa", "text-xl font-bold text-[#f2f0f7]"),
                ParityNode::text("bot", "font-mono text-[10px] text-[#f5d0fe] align-bottom"),
            ])),
        ])),
        PreviewSpec::util("util-white-space", compare_row(vec![
            ("whitespace-normal", ParityNode::box_with("w-36 p-2.5 bg-[#221f33] border border-white/8 rounded-xl", ParityNode::text("Collapses   extra   spaces", "text-[11px] text-[#f2f0f7] whitespace-normal"))),
            ("whitespace-pre", ParityNode::box_with("w-40 p-2.5 bg-[#221f33] border border-violet-400/30 rounded-xl", ParityNode::text("Line 1\n  Indented", "font-mono text-[11px] text-[#f5d0fe] whitespace-pre"))),
        ])),
        PreviewSpec::util("util-word-break", compare_row(vec![
            ("break-normal", ParityNode::box_with("w-32 p-2.5 bg-[#221f33] border border-white/8 rounded-xl", ParityNode::text("Rust Iced style engine", "text-[11px] text-[#f2f0f7] break-normal"))),
            ("break-all", ParityNode::box_with("w-28 p-2.5 bg-[#221f33] border border-violet-400/30 rounded-xl", ParityNode::text("supercalifragilistic", "font-mono text-[10px] text-[#f5d0fe] break-all"))),
        ])),
        PreviewSpec::util("util-overflow-wrap", compare_row(vec![
            ("wrap-normal", ParityNode::box_with("w-32 p-2.5 bg-[#221f33] border border-white/8 rounded-xl", ParityNode::text("Standard word wrapping", "text-[11px] text-[#f2f0f7] wrap-normal"))),
            ("wrap-break-word", ParityNode::box_with("w-28 p-2.5 bg-[#221f33] border border-violet-400/30 rounded-xl", ParityNode::text("unbreakabletokenvalue", "font-mono text-[10px] text-[#f5d0fe] wrap-break-word"))),
        ])),
        PreviewSpec::util("util-hyphens", compare_row(vec![
            ("hyphens-none", ParityNode::box_with("w-32 p-2.5 bg-[#221f33] border border-white/8 rounded-xl", ParityNode::text("Documentation utilities", "text-[11px] text-[#f2f0f7] hyphens-none"))),
            ("hyphens-auto", ParityNode::box_with("w-32 p-2.5 bg-[#221f33] border border-violet-400/30 rounded-xl", ParityNode::text("Documentation utilities", "text-[11px] text-[#f5d0fe] hyphens-auto"))),
        ])),
        PreviewSpec::util("util-content", compare_row(vec![
            ("before:content-['*']", ParityNode::box_with("px-3.5 py-2 rounded-xl bg-[#221f33] border border-violet-400/35 before:content-['*_'] before:text-fuchsia-300", ParityNode::text("Required Field", "text-xs font-semibold text-[#f2f0f7]"))),
            ("after:content-['_NEW']", ParityNode::box_with("px-3.5 py-2 rounded-xl bg-[#221f33] border border-violet-400/35 after:content-['_NEW'] after:text-fuchsia-300", ParityNode::text("Orchid Theme", "text-xs font-semibold text-[#f2f0f7]"))),
        ])),
    ]
}

fn backgrounds_borders_specs() -> Vec<PreviewSpec> {
    vec![
        // Section 6: Backgrounds (8)
        PreviewSpec::util("util-background-attachment", compare_row(vec![
            ("bg-fixed", ParityNode::box_with("w-28 h-20 rounded-xl overflow-hidden border border-white/10 bg-radial-[at_25%_25%] from-violet-500/55 via-[#241d3c] to-[#14121f] bg-fixed flex items-center justify-center shadow-md", ParityNode::text("fixed", "font-mono text-[10px] font-semibold text-[#e9d5ff]"))),
            ("bg-local", ParityNode::box_with("w-28 h-20 rounded-xl overflow-hidden border border-white/10 bg-radial-[at_50%_50%] from-violet-500/55 via-[#241d3c] to-[#14121f] bg-local flex items-center justify-center shadow-md", ParityNode::text("local", "font-mono text-[10px] font-semibold text-[#e9d5ff]"))),
            ("bg-scroll", ParityNode::box_with("w-28 h-20 rounded-xl overflow-hidden border border-white/10 bg-radial-[at_75%_75%] from-violet-500/55 via-[#241d3c] to-[#14121f] bg-scroll flex items-center justify-center shadow-md", ParityNode::text("scroll", "font-mono text-[10px] font-semibold text-[#e9d5ff]"))),
        ])),
        PreviewSpec::util("util-background-clip", compare_row(vec![
            ("bg-clip-border", ParityNode::empty_box("w-24 h-16 p-2 border-4 border-dashed border-fuchsia-300/70 bg-violet-600 rounded-xl bg-clip-border")),
            ("bg-clip-padding", ParityNode::empty_box("w-24 h-16 p-2 border-4 border-dashed border-fuchsia-300/70 bg-violet-600 rounded-xl bg-clip-padding")),
            ("bg-clip-content", ParityNode::empty_box("w-24 h-16 p-2 border-4 border-dashed border-fuchsia-300/70 bg-violet-600 rounded-xl bg-clip-content")),
        ])),
        PreviewSpec::util("util-background-color", compare_row(vec![
            ("bg-violet-600", ParityNode::col("w-24 h-16 p-2 rounded-xl bg-violet-600 shadow-lg justify-end", vec![
                ParityNode::text("#7c3aed", "font-mono text-[9px] font-semibold text-white"),
            ])),
            ("bg-fuchsia-200", ParityNode::col("w-24 h-16 p-2 rounded-xl bg-fuchsia-200 shadow-lg justify-end", vec![
                ParityNode::text("#f5d0fe", "font-mono text-[9px] font-semibold text-[#171226]"),
            ])),
            ("bg-violet-500/25", ParityNode::col("w-24 h-16 p-2 rounded-xl bg-violet-500/25 border border-violet-400/40 justify-end", vec![
                ParityNode::text("25% glass", "font-mono text-[9px] font-semibold text-[#c4b5fd]"),
            ])),
        ])),
        PreviewSpec::util("util-background-image", compare_row(vec![
            ("bg-linear-to-r", ParityNode::empty_box("w-28 h-20 rounded-xl border border-white/10 bg-linear-to-r from-[#311b63] via-violet-500 to-fuchsia-200 shadow-md")),
            ("bg-radial", ParityNode::empty_box("w-28 h-20 rounded-xl border border-white/10 bg-radial from-fuchsia-200 via-violet-600 to-[#141122] shadow-md")),
            ("bg-conic", ParityNode::empty_box("w-28 h-20 rounded-xl border border-white/10 bg-conic from-violet-700 via-fuchsia-200 to-violet-700 shadow-md")),
        ])),
        PreviewSpec::util("util-background-origin", compare_row(vec![
            ("bg-origin-border", ParityNode::empty_box("w-24 h-16 p-2 border-4 border-dashed border-white/35 bg-linear-to-br from-violet-600 to-fuchsia-200 rounded-xl bg-origin-border")),
            ("bg-origin-padding", ParityNode::empty_box("w-24 h-16 p-2 border-4 border-dashed border-white/35 bg-linear-to-br from-violet-600 to-fuchsia-200 rounded-xl bg-origin-padding")),
            ("bg-origin-content", ParityNode::empty_box("w-24 h-16 p-2 border-4 border-dashed border-white/35 bg-linear-to-br from-violet-600 to-fuchsia-200 rounded-xl bg-origin-content")),
        ])),
        PreviewSpec::util("util-background-position", compare_row(vec![
            ("bg-left-top", ParityNode::empty_box("w-28 h-20 rounded-xl border border-white/10 bg-radial-[at_15%_15%] from-fuchsia-200 via-violet-600 to-[#141122] bg-left-top")),
            ("bg-center", ParityNode::empty_box("w-28 h-20 rounded-xl border border-white/10 bg-radial from-fuchsia-200 via-violet-600 to-[#141122] bg-center")),
            ("bg-right-bottom", ParityNode::empty_box("w-28 h-20 rounded-xl border border-white/10 bg-radial-[at_85%_85%] from-fuchsia-200 via-violet-600 to-[#141122] bg-right-bottom")),
        ])),
        PreviewSpec::util("util-background-repeat", compare_row(vec![
            ("bg-repeat", ParityNode::empty_box("w-28 h-20 rounded-xl border border-white/10 bg-linear-to-r from-violet-600 to-fuchsia-200 bg-[length:28px_20px] bg-repeat")),
            ("bg-no-repeat", ParityNode::empty_box("w-28 h-20 rounded-xl border border-white/10 bg-[#14121f] bg-linear-to-r from-violet-600 to-fuchsia-200 bg-[length:56px_40px] bg-no-repeat")),
            ("bg-repeat-x", ParityNode::empty_box("w-28 h-20 rounded-xl border border-white/10 bg-[#14121f] bg-linear-to-r from-violet-600 to-fuchsia-200 bg-[length:28px_28px] bg-repeat-x")),
        ])),
        PreviewSpec::util("util-background-size", compare_row(vec![
            ("bg-cover", ParityNode::empty_box("w-28 h-20 rounded-xl border border-white/10 bg-linear-to-br from-violet-600 via-purple-400 to-fuchsia-200 bg-cover")),
            ("bg-contain", ParityNode::empty_box("w-28 h-20 rounded-xl border border-white/10 bg-[#14121f] bg-linear-to-br from-violet-600 to-fuchsia-200 bg-[length:60px_40px] bg-no-repeat bg-center")),
            ("bg-auto", ParityNode::empty_box("w-28 h-20 rounded-xl border border-white/10 bg-linear-to-br from-indigo-900 via-violet-600 to-fuchsia-200 bg-auto")),
        ])),
        // Section 7: Borders (8)
        PreviewSpec::util("util-border-radius", compare_row(vec![
            ("rounded-none", studio_specimen_tile(0, "w-24 h-16 rounded-none overflow-hidden border border-white/15 shadow-md")),
            ("rounded-xl", studio_specimen_tile(1, "w-24 h-16 rounded-xl overflow-hidden border border-white/15 shadow-md")),
            ("rounded-full", studio_specimen_tile(2, "w-24 h-16 rounded-full overflow-hidden border border-white/15 shadow-md")),
        ])),
        PreviewSpec::util("util-border-width", compare_row(vec![
            ("border · 1px", ParityNode::box_with("w-24 h-16 rounded-xl bg-[#221f33] border border-violet-400 flex items-center justify-center", ParityNode::text("1px", "font-mono text-[10px] font-semibold text-[#c4b5fd]"))),
            ("border-2 · 2px", ParityNode::box_with("w-24 h-16 rounded-xl bg-[#221f33] border-2 border-violet-400 flex items-center justify-center", ParityNode::text("2px", "font-mono text-[10px] font-semibold text-[#c4b5fd]"))),
            ("border-4 · 4px", ParityNode::box_with("w-24 h-16 rounded-xl bg-[#221f33] border-4 border-fuchsia-300 flex items-center justify-center", ParityNode::text("4px", "font-mono text-[10px] font-semibold text-[#f5d0fe]"))),
        ])),
        PreviewSpec::util("util-border-color", compare_row(vec![
            ("border-violet-500", ParityNode::box_with("w-24 h-16 rounded-xl bg-[#221f33] border-2 border-violet-500 flex items-center justify-center", ParityNode::text("Orchid", "text-[10px] font-semibold text-[#c4b5fd]"))),
            ("border-fuchsia-300", ParityNode::box_with("w-24 h-16 rounded-xl bg-[#221f33] border-2 border-fuchsia-300 flex items-center justify-center", ParityNode::text("Blush", "text-[10px] font-semibold text-[#f5d0fe]"))),
            ("border-white/20", ParityNode::box_with("w-24 h-16 rounded-xl bg-[#221f33] border-2 border-white/20 flex items-center justify-center", ParityNode::text("Subtle", "text-[10px] font-semibold text-[#a5a0b8]"))),
        ])),
        PreviewSpec::util("util-border-style", compare_row(vec![
            ("border-solid", ParityNode::box_with("w-24 h-16 rounded-xl bg-[#221f33] border-2 border-solid border-violet-400 flex items-center justify-center", ParityNode::text("solid", "font-mono text-[10px] text-[#f2f0f7]"))),
            ("border-dashed", ParityNode::box_with("w-24 h-16 rounded-xl bg-[#221f33] border-2 border-dashed border-fuchsia-300 flex items-center justify-center", ParityNode::text("dashed", "font-mono text-[10px] text-[#f5d0fe]"))),
            ("border-dotted", ParityNode::box_with("w-24 h-16 rounded-xl bg-[#221f33] border-2 border-dotted border-violet-300 flex items-center justify-center", ParityNode::text("dotted", "font-mono text-[10px] text-[#c4b5fd]"))),
        ])),
        PreviewSpec::util("util-outline-width", compare_row(vec![
            ("outline-1", ParityNode::box_with("w-22 h-14 rounded-xl bg-[#221f33] outline-1 outline-violet-400 flex items-center justify-center", ParityNode::text("1px", "font-mono text-[10px] text-[#f2f0f7]"))),
            ("outline-2", ParityNode::box_with("w-22 h-14 rounded-xl bg-[#221f33] outline-2 outline-violet-400 flex items-center justify-center", ParityNode::text("2px", "font-mono text-[10px] text-[#f2f0f7]"))),
            ("outline-4", ParityNode::box_with("w-22 h-14 rounded-xl bg-[#221f33] outline-4 outline-fuchsia-300 flex items-center justify-center", ParityNode::text("4px", "font-mono text-[10px] text-[#f5d0fe]"))),
        ])),
        PreviewSpec::util("util-outline-color", compare_row(vec![
            ("outline-violet-400", ParityNode::box_with("w-22 h-14 rounded-xl bg-[#221f33] outline-2 outline-violet-400 flex items-center justify-center", ParityNode::text("Orchid", "text-[10px] font-semibold text-[#c4b5fd]"))),
            ("outline-fuchsia-300", ParityNode::box_with("w-22 h-14 rounded-xl bg-[#221f33] outline-2 outline-fuchsia-300 flex items-center justify-center", ParityNode::text("Pink", "text-[10px] font-semibold text-[#f5d0fe]"))),
            ("outline-indigo-400", ParityNode::box_with("w-22 h-14 rounded-xl bg-[#221f33] outline-2 outline-indigo-400 flex items-center justify-center", ParityNode::text("Indigo", "text-[10px] font-semibold text-[#a5a0b8]"))),
        ])),
        PreviewSpec::util("util-outline-style", compare_row(vec![
            ("outline-solid", ParityNode::box_with("w-22 h-14 rounded-xl bg-[#221f33] outline-2 outline-solid outline-violet-400 flex items-center justify-center", ParityNode::text("solid", "font-mono text-[10px] text-[#f2f0f7]"))),
            ("outline-dashed", ParityNode::box_with("w-22 h-14 rounded-xl bg-[#221f33] outline-2 outline-dashed outline-fuchsia-300 flex items-center justify-center", ParityNode::text("dashed", "font-mono text-[10px] text-[#f5d0fe]"))),
            ("outline-dotted", ParityNode::box_with("w-22 h-14 rounded-xl bg-[#221f33] outline-2 outline-dotted outline-violet-300 flex items-center justify-center", ParityNode::text("dotted", "font-mono text-[10px] text-[#c4b5fd]"))),
        ])),
        PreviewSpec::util("util-outline-offset", compare_row(vec![
            ("outline-offset-0", ParityNode::box_with("w-20 h-12 rounded-xl bg-violet-600 outline-2 outline-fuchsia-300 outline-offset-0 flex items-center justify-center", ParityNode::text("0px", "font-mono text-[10px] font-semibold text-white"))),
            ("outline-offset-2", ParityNode::box_with("w-20 h-12 rounded-xl bg-violet-600 outline-2 outline-fuchsia-300 outline-offset-2 flex items-center justify-center", ParityNode::text("2px", "font-mono text-[10px] font-semibold text-white"))),
            ("outline-offset-4", ParityNode::box_with("w-20 h-12 rounded-xl bg-violet-600 outline-2 outline-fuchsia-300 outline-offset-4 flex items-center justify-center", ParityNode::text("4px", "font-mono text-[10px] font-semibold text-white"))),
        ])),
    ]
}

pub fn specs() -> Vec<PreviewSpec> {
    let mut out = Vec::with_capacity(48);
    out.extend(typography_specs());
    out.extend(backgrounds_borders_specs());
    out
}
