//! Real `iced_tiny_skia` previews for Sections 5-7 (Typography, Backgrounds, Borders: 48 utilities).

use crate::fixtures::ParityNode;

use super::{compare_row, PreviewSpec};

fn typography_specs() -> Vec<PreviewSpec> {
    vec![
        PreviewSpec::util("util-font-family", compare_row(vec![
            ("font-sans", ParityNode::text("Aa Bb Cc", "font-sans text-lg font-medium text-white")),
            ("font-serif", ParityNode::text("Aa Bb Cc", "font-serif text-lg font-medium text-white")),
            ("font-mono", ParityNode::text("Aa Bb Cc", "font-mono text-lg font-medium text-white")),
        ])),
        PreviewSpec::util("util-font-size", compare_row(vec![
            ("text-xs", ParityNode::text("Sample", "text-xs font-medium text-white")),
            ("text-base", ParityNode::text("Sample", "text-base font-medium text-white")),
            ("text-2xl", ParityNode::text("Sample", "text-2xl font-semibold text-white")),
        ])),
        PreviewSpec::util("util-font-smoothing", compare_row(vec![
            ("antialiased", ParityNode::text("Crisp Glyphs", "text-base font-medium text-white antialiased")),
            ("subpixel-antialiased", ParityNode::text("Crisp Glyphs", "text-base font-medium text-white subpixel-antialiased")),
        ])),
        PreviewSpec::util("util-font-style", compare_row(vec![
            ("not-italic", ParityNode::text("Regular Style", "text-base text-white not-italic")),
            ("italic", ParityNode::text("Italic Style", "text-base text-fuchsia-200 italic")),
        ])),
        PreviewSpec::util("util-font-weight", compare_row(vec![
            ("font-normal", ParityNode::text("Weight 400", "text-base font-normal text-white")),
            ("font-semibold", ParityNode::text("Weight 600", "text-base font-semibold text-white")),
            ("font-bold", ParityNode::text("Weight 700", "text-base font-bold text-white")),
        ])),
        PreviewSpec::util("util-font-stretch", compare_row(vec![
            ("font-stretch-condensed", ParityNode::text("Condensed", "text-base font-semibold text-white font-stretch-condensed")),
            ("font-stretch-normal", ParityNode::text("Normal", "text-base font-semibold text-white font-stretch-normal")),
            ("font-stretch-expanded", ParityNode::text("Expanded", "text-base font-semibold text-white font-stretch-expanded")),
        ])),
        PreviewSpec::util("util-font-variant-numeric", compare_row(vec![
            ("tabular-nums", ParityNode::col("gap-1 items-end", vec![
                ParityNode::text("1,234.50", "text-sm font-semibold text-white tabular-nums"),
                ParityNode::text("8,901.25", "text-sm font-semibold text-fuchsia-200 tabular-nums"),
            ])),
            ("slashed-zero", ParityNode::text("0123456789", "text-sm font-semibold text-white slashed-zero")),
        ])),
        PreviewSpec::util("util-font-feature-settings", compare_row(vec![
            ("font-features-['tnum']", ParityNode::text("00:42:18", "text-base font-semibold text-white font-features-['tnum']")),
            ("font-features-['ss01']", ParityNode::text("Rust Iced", "text-base font-semibold text-fuchsia-200 font-features-['ss01']")),
        ])),
        PreviewSpec::util("util-letter-spacing", compare_row(vec![
            ("tracking-tight", ParityNode::text("ISS ENGINE", "text-sm font-semibold text-white tracking-tight")),
            ("tracking-normal", ParityNode::text("ISS ENGINE", "text-sm font-semibold text-white tracking-normal")),
            ("tracking-widest", ParityNode::text("ISS ENGINE", "text-sm font-semibold text-white tracking-widest")),
        ])),
        PreviewSpec::util("util-line-clamp", compare_row(vec![
            ("line-clamp-1", ParityNode::box_with("w-36", ParityNode::text("Compile-time validated Tailwind CSS v4 styling for native Rust Iced desktop apps.", "text-xs text-zinc-200 line-clamp-1"))),
            ("line-clamp-2", ParityNode::box_with("w-36", ParityNode::text("Compile-time validated Tailwind CSS v4 styling for native Rust Iced desktop apps.", "text-xs text-zinc-200 line-clamp-2"))),
        ])),
        PreviewSpec::util("util-line-height", compare_row(vec![
            ("leading-tight", ParityNode::box_with("w-32", ParityNode::text("Tight line spacing across two lines.", "text-xs text-zinc-200 leading-tight"))),
            ("leading-relaxed", ParityNode::box_with("w-32", ParityNode::text("Relaxed line spacing across two lines.", "text-xs text-zinc-200 leading-relaxed"))),
            ("leading-loose", ParityNode::box_with("w-32", ParityNode::text("Loose line spacing across two lines.", "text-xs text-zinc-200 leading-loose"))),
        ])),
        PreviewSpec::util("util-list-style-image", compare_row(vec![
            ("list-image-none", ParityNode::list("list-disc list-inside list-image-none gap-1", vec![
                ParityNode::list_item("Standard bullet", "text-xs text-zinc-200"),
                ParityNode::list_item("Clean spacing", "text-xs text-zinc-200"),
            ])),
            ("list-['->']", ParityNode::list("list-['->'] list-inside gap-1", vec![
                ParityNode::list_item("Custom marker", "text-xs text-fuchsia-200"),
                ParityNode::list_item("Native Iced list", "text-xs text-fuchsia-200"),
            ])),
        ])),
        PreviewSpec::util("util-list-style-position", compare_row(vec![
            ("list-inside", ParityNode::list("w-36 p-2 bg-white/5 rounded list-disc list-inside gap-1", vec![
                ParityNode::list_item("Inside marker", "text-xs text-zinc-200"),
                ParityNode::list_item("Aligned item", "text-xs text-zinc-200"),
            ])),
            ("list-outside", ParityNode::list("w-36 p-2 pl-5 bg-white/5 rounded list-disc list-outside gap-1", vec![
                ParityNode::list_item("Outside marker", "text-xs text-zinc-200"),
                ParityNode::list_item("Hanging indent", "text-xs text-zinc-200"),
            ])),
        ])),
        PreviewSpec::util("util-list-style-type", compare_row(vec![
            ("list-disc", ParityNode::list("list-disc list-inside gap-1", vec![
                ParityNode::list_item("First item", "text-xs text-zinc-200"),
                ParityNode::list_item("Second item", "text-xs text-zinc-200"),
            ])),
            ("list-decimal", ParityNode::list("list-decimal list-inside gap-1", vec![
                ParityNode::list_item("Step one", "text-xs text-zinc-200"),
                ParityNode::list_item("Step two", "text-xs text-zinc-200"),
            ])),
            ("list-none", ParityNode::list("list-none gap-1", vec![
                ParityNode::list_item("Plain row", "text-xs text-zinc-200"),
                ParityNode::list_item("No marker", "text-xs text-zinc-200"),
            ])),
        ])),
        PreviewSpec::util("util-text-align", compare_row(vec![
            ("text-left", ParityNode::box_with("w-full px-2", ParityNode::text("Left aligned text", "w-full text-xs text-white text-left"))),
            ("text-center", ParityNode::box_with("w-full px-2", ParityNode::text("Center aligned", "w-full text-xs text-white text-center"))),
            ("text-right", ParityNode::box_with("w-full px-2", ParityNode::text("Right aligned", "w-full text-xs text-white text-right"))),
        ])),
        PreviewSpec::util("util-color", compare_row(vec![
            ("text-violet-400", ParityNode::text("Violet", "text-base font-bold text-violet-400")),
            ("text-fuchsia-200", ParityNode::text("Orchid", "text-base font-bold text-fuchsia-200")),
            ("text-sky-400", ParityNode::text("Sky", "text-base font-bold text-sky-400")),
        ])),
        PreviewSpec::util("util-text-decoration-line", compare_row(vec![
            ("underline", ParityNode::text("Underline", "text-sm font-medium text-white underline")),
            ("overline", ParityNode::text("Overline", "text-sm font-medium text-white overline")),
            ("line-through", ParityNode::text("Strike", "text-sm font-medium text-zinc-300 line-through")),
        ])),
        PreviewSpec::util("util-text-decoration-color", compare_row(vec![
            ("decoration-violet-400", ParityNode::text("Violet", "text-sm font-semibold text-white underline decoration-2 decoration-violet-400")),
            ("decoration-fuchsia-300", ParityNode::text("Orchid", "text-sm font-semibold text-white underline decoration-2 decoration-fuchsia-300")),
            ("decoration-sky-400", ParityNode::text("Sky", "text-sm font-semibold text-white underline decoration-2 decoration-sky-400")),
        ])),
        PreviewSpec::util("util-text-decoration-style", compare_row(vec![
            ("decoration-solid", ParityNode::text("Solid", "text-sm font-semibold text-white underline decoration-2 decoration-solid decoration-violet-400")),
            ("decoration-dashed", ParityNode::text("Dashed", "text-sm font-semibold text-white underline decoration-2 decoration-dashed decoration-fuchsia-300")),
            ("decoration-wavy", ParityNode::text("Wavy", "text-sm font-semibold text-white underline decoration-2 decoration-wavy decoration-sky-400")),
        ])),
        PreviewSpec::util("util-text-decoration-thickness", compare_row(vec![
            ("decoration-1", ParityNode::text("1px Line", "text-sm font-semibold text-white underline decoration-1 decoration-violet-400")),
            ("decoration-2", ParityNode::text("2px Line", "text-sm font-semibold text-white underline decoration-2 decoration-fuchsia-300")),
            ("decoration-4", ParityNode::text("4px Line", "text-sm font-semibold text-white underline decoration-4 decoration-sky-400")),
        ])),
        PreviewSpec::util("util-text-underline-offset", compare_row(vec![
            ("underline-offset-1", ParityNode::text("Offset 1", "text-sm font-semibold text-white underline decoration-violet-400 underline-offset-1")),
            ("underline-offset-4", ParityNode::text("Offset 4", "text-sm font-semibold text-white underline decoration-fuchsia-300 underline-offset-4")),
            ("underline-offset-8", ParityNode::text("Offset 8", "text-sm font-semibold text-white underline decoration-sky-400 underline-offset-8")),
        ])),
        PreviewSpec::util("util-text-transform", compare_row(vec![
            ("uppercase", ParityNode::text("iss engine", "text-xs font-semibold text-white uppercase")),
            ("capitalize", ParityNode::text("iss engine", "text-xs font-semibold text-white capitalize")),
            ("lowercase", ParityNode::text("ISS ENGINE", "text-xs font-semibold text-white lowercase")),
        ])),
        PreviewSpec::util("util-text-overflow", compare_row(vec![
            ("truncate", ParityNode::box_with("w-28 bg-white/5 px-2 py-1 rounded", ParityNode::text("Long desktop status message", "w-full text-xs text-white truncate"))),
            ("text-clip", ParityNode::box_with("w-28 bg-white/5 px-2 py-1 rounded overflow-hidden", ParityNode::text("Long desktop status message", "w-full text-xs text-white whitespace-nowrap text-clip"))),
        ])),
        PreviewSpec::util("util-text-wrap", compare_row(vec![
            ("text-wrap", ParityNode::box_with("w-28 p-2 bg-white/5 rounded", ParityNode::text("Wraps naturally across lines", "text-xs text-zinc-200 text-wrap"))),
            ("text-balance", ParityNode::box_with("w-32 p-2 bg-white/5 rounded", ParityNode::text("Balanced multi line heading", "text-xs text-fuchsia-200 text-balance"))),
        ])),
        PreviewSpec::util("util-text-indent", compare_row(vec![
            ("indent-0", ParityNode::box_with("w-36 p-2 bg-white/5 rounded", ParityNode::text("First line starts at the left edge.", "text-xs text-zinc-200 indent-0"))),
            ("indent-6", ParityNode::box_with("w-36 p-2 bg-white/5 rounded", ParityNode::text("First line indented by 24px.", "text-xs text-fuchsia-200 indent-6"))),
        ])),
        PreviewSpec::util("util-tab-size", compare_row(vec![
            ("tab-2", ParityNode::text("\tlet x = 2;", "font-mono text-xs text-zinc-200 whitespace-pre tab-2")),
            ("tab-8", ParityNode::text("\tlet x = 8;", "font-mono text-xs text-fuchsia-200 whitespace-pre tab-8")),
        ])),
        PreviewSpec::util("util-vertical-align", compare_row(vec![
            ("align-top", ParityNode::row("h-12 items-start gap-1", vec![
                ParityNode::text("BIG", "text-xl font-bold text-white"),
                ParityNode::text("top", "text-xs text-fuchsia-300 align-top"),
            ])),
            ("align-middle", ParityNode::row("h-12 items-center gap-1", vec![
                ParityNode::text("BIG", "text-xl font-bold text-white"),
                ParityNode::text("mid", "text-xs text-fuchsia-300 align-middle"),
            ])),
            ("align-bottom", ParityNode::row("h-12 items-end gap-1", vec![
                ParityNode::text("BIG", "text-xl font-bold text-white"),
                ParityNode::text("bot", "text-xs text-fuchsia-300 align-bottom"),
            ])),
        ])),
        PreviewSpec::util("util-white-space", compare_row(vec![
            ("whitespace-normal", ParityNode::box_with("w-28 p-2 bg-white/5 rounded", ParityNode::text("Collapses   extra   spaces", "text-xs text-zinc-200 whitespace-normal"))),
            ("whitespace-pre", ParityNode::box_with("w-36 p-2 bg-white/5 rounded", ParityNode::text("Line 1\n  Line 2", "font-mono text-xs text-fuchsia-200 whitespace-pre"))),
        ])),
        PreviewSpec::util("util-word-break", compare_row(vec![
            ("break-normal", ParityNode::box_with("w-28 p-2 bg-white/5 rounded", ParityNode::text("Rust Iced style engine", "text-xs text-zinc-200 break-normal"))),
            ("break-all", ParityNode::box_with("w-24 p-2 bg-white/5 rounded", ParityNode::text("supercalifragilistic", "text-xs text-fuchsia-200 break-all"))),
        ])),
        PreviewSpec::util("util-overflow-wrap", compare_row(vec![
            ("wrap-normal", ParityNode::box_with("w-28 p-2 bg-white/5 rounded", ParityNode::text("Standard word wrapping", "text-xs text-zinc-200 wrap-normal"))),
            ("wrap-break-word", ParityNode::box_with("w-24 p-2 bg-white/5 rounded", ParityNode::text("unbreakabletokenvalue", "text-xs text-fuchsia-200 wrap-break-word"))),
        ])),
        PreviewSpec::util("util-hyphens", compare_row(vec![
            ("hyphens-none", ParityNode::box_with("w-28 p-2 bg-white/5 rounded", ParityNode::text("Documentation utilities", "text-xs text-zinc-200 hyphens-none"))),
            ("hyphens-auto", ParityNode::box_with("w-28 p-2 bg-white/5 rounded", ParityNode::text("Documentation utilities", "text-xs text-fuchsia-200 hyphens-auto"))),
        ])),
        PreviewSpec::util("util-content", compare_row(vec![
            ("before:content-['*']", ParityNode::box_with("px-3 py-1.5 rounded-lg bg-violet-600/25 border border-violet-400/40 before:content-['*_'] before:text-fuchsia-300", ParityNode::text("Required", "text-xs font-semibold text-white"))),
            ("after:content-['_NEW']", ParityNode::box_with("px-3 py-1.5 rounded-lg bg-violet-600/25 border border-violet-400/40 after:content-['_NEW'] after:text-fuchsia-300", ParityNode::text("Feature", "text-xs font-semibold text-white"))),
        ])),
    ]
}

fn backgrounds_borders_specs() -> Vec<PreviewSpec> {
    vec![
        // Section 6: Backgrounds (8)
        PreviewSpec::util("util-background-attachment", compare_row(vec![
            ("bg-fixed", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-br from-violet-600 to-fuchsia-300 bg-fixed")),
            ("bg-local", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-br from-indigo-600 to-violet-400 bg-local")),
            ("bg-scroll", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-br from-purple-600 to-pink-300 bg-scroll")),
        ])),
        PreviewSpec::util("util-background-clip", compare_row(vec![
            ("bg-clip-border", ParityNode::empty_box("w-24 h-16 p-2 border-4 border-dashed border-fuchsia-300/70 bg-violet-600 rounded-lg bg-clip-border")),
            ("bg-clip-padding", ParityNode::empty_box("w-24 h-16 p-2 border-4 border-dashed border-fuchsia-300/70 bg-violet-600 rounded-lg bg-clip-padding")),
            ("bg-clip-content", ParityNode::empty_box("w-24 h-16 p-2 border-4 border-dashed border-fuchsia-300/70 bg-violet-600 rounded-lg bg-clip-content")),
        ])),
        PreviewSpec::util("util-background-color", compare_row(vec![
            ("bg-violet-600", ParityNode::empty_box("w-20 h-16 rounded-xl bg-violet-600")),
            ("bg-fuchsia-300", ParityNode::empty_box("w-20 h-16 rounded-xl bg-fuchsia-300")),
            ("bg-violet-500/35", ParityNode::empty_box("w-20 h-16 rounded-xl bg-violet-500/35 border border-violet-300/40")),
        ])),
        PreviewSpec::util("util-background-image", compare_row(vec![
            ("bg-linear-to-r", ParityNode::empty_box("w-28 h-20 rounded-xl bg-linear-to-r from-violet-600 to-fuchsia-200")),
            ("bg-radial", ParityNode::empty_box("w-28 h-20 rounded-xl bg-radial from-fuchsia-200 via-violet-600 to-[#161124]")),
            ("bg-conic", ParityNode::empty_box("w-28 h-20 rounded-xl bg-conic from-violet-600 via-fuchsia-300 to-violet-600")),
        ])),
        PreviewSpec::util("util-background-origin", compare_row(vec![
            ("bg-origin-border", ParityNode::empty_box("w-24 h-16 p-2 border-4 border-dashed border-white/40 bg-linear-to-br from-violet-600 to-fuchsia-300 rounded-lg bg-origin-border")),
            ("bg-origin-padding", ParityNode::empty_box("w-24 h-16 p-2 border-4 border-dashed border-white/40 bg-linear-to-br from-violet-600 to-fuchsia-300 rounded-lg bg-origin-padding")),
            ("bg-origin-content", ParityNode::empty_box("w-24 h-16 p-2 border-4 border-dashed border-white/40 bg-linear-to-br from-violet-600 to-fuchsia-300 rounded-lg bg-origin-content")),
        ])),
        PreviewSpec::util("util-background-position", compare_row(vec![
            ("bg-left-top", ParityNode::empty_box("w-28 h-20 rounded-lg bg-radial-[at_15%_15%] from-fuchsia-200 via-violet-600 to-[#161124] bg-left-top")),
            ("bg-center", ParityNode::empty_box("w-28 h-20 rounded-lg bg-radial from-fuchsia-200 via-violet-600 to-[#161124] bg-center")),
            ("bg-right-bottom", ParityNode::empty_box("w-28 h-20 rounded-lg bg-radial-[at_85%_85%] from-fuchsia-200 via-violet-600 to-[#161124] bg-right-bottom")),
        ])),
        PreviewSpec::util("util-background-repeat", compare_row(vec![
            ("bg-repeat", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-r from-violet-600 to-fuchsia-300 bg-[length:28px_20px] bg-repeat")),
            ("bg-no-repeat", ParityNode::empty_box("w-28 h-20 rounded-lg bg-zinc-900 bg-linear-to-r from-violet-600 to-fuchsia-300 bg-[length:56px_40px] bg-no-repeat")),
            ("bg-repeat-x", ParityNode::empty_box("w-28 h-20 rounded-lg bg-zinc-900 bg-linear-to-r from-violet-600 to-fuchsia-300 bg-[length:28px_28px] bg-repeat-x")),
        ])),
        PreviewSpec::util("util-background-size", compare_row(vec![
            ("bg-cover", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-br from-violet-600 via-purple-400 to-fuchsia-200 bg-cover")),
            ("bg-contain", ParityNode::empty_box("w-28 h-20 rounded-lg bg-zinc-900 bg-linear-to-br from-violet-600 to-fuchsia-300 bg-[length:60px_40px] bg-no-repeat bg-center")),
            ("bg-auto", ParityNode::empty_box("w-28 h-20 rounded-lg bg-linear-to-br from-indigo-600 to-fuchsia-300 bg-auto")),
        ])),
        // Section 7: Borders (8)
        PreviewSpec::util("util-border-radius", compare_row(vec![
            ("rounded-none", ParityNode::empty_box("w-20 h-16 rounded-none bg-linear-to-br from-violet-600 to-fuchsia-400")),
            ("rounded-lg", ParityNode::empty_box("w-20 h-16 rounded-lg bg-linear-to-br from-violet-600 to-fuchsia-400")),
            ("rounded-full", ParityNode::empty_box("w-20 h-16 rounded-full bg-linear-to-br from-violet-600 to-fuchsia-400")),
        ])),
        PreviewSpec::util("util-border-width", compare_row(vec![
            ("border", ParityNode::empty_box("w-20 h-16 rounded-lg bg-violet-600/15 border border-violet-400")),
            ("border-2", ParityNode::empty_box("w-20 h-16 rounded-lg bg-violet-600/15 border-2 border-violet-400")),
            ("border-4", ParityNode::empty_box("w-20 h-16 rounded-lg bg-violet-600/15 border-4 border-fuchsia-300")),
        ])),
        PreviewSpec::util("util-border-color", compare_row(vec![
            ("border-violet-500", ParityNode::empty_box("w-20 h-16 rounded-lg bg-[#161422] border-2 border-violet-500")),
            ("border-fuchsia-300", ParityNode::empty_box("w-20 h-16 rounded-lg bg-[#161422] border-2 border-fuchsia-300")),
            ("border-sky-400", ParityNode::empty_box("w-20 h-16 rounded-lg bg-[#161422] border-2 border-sky-400")),
        ])),
        PreviewSpec::util("util-border-style", compare_row(vec![
            ("border-solid", ParityNode::empty_box("w-20 h-16 rounded-lg bg-violet-600/10 border-2 border-solid border-violet-400")),
            ("border-dashed", ParityNode::empty_box("w-20 h-16 rounded-lg bg-violet-600/10 border-2 border-dashed border-fuchsia-300")),
            ("border-dotted", ParityNode::empty_box("w-20 h-16 rounded-lg bg-violet-600/10 border-2 border-dotted border-sky-300")),
        ])),
        PreviewSpec::util("util-outline-width", compare_row(vec![
            ("outline-1", ParityNode::empty_box("w-20 h-14 rounded-lg bg-violet-600/20 outline-1 outline-violet-400")),
            ("outline-2", ParityNode::empty_box("w-20 h-14 rounded-lg bg-violet-600/20 outline-2 outline-fuchsia-300")),
            ("outline-4", ParityNode::empty_box("w-20 h-14 rounded-lg bg-violet-600/20 outline-4 outline-sky-300")),
        ])),
        PreviewSpec::util("util-outline-color", compare_row(vec![
            ("outline-violet-400", ParityNode::empty_box("w-20 h-14 rounded-lg bg-[#161422] outline-2 outline-violet-400")),
            ("outline-fuchsia-300", ParityNode::empty_box("w-20 h-14 rounded-lg bg-[#161422] outline-2 outline-fuchsia-300")),
            ("outline-emerald-400", ParityNode::empty_box("w-20 h-14 rounded-lg bg-[#161422] outline-2 outline-emerald-400")),
        ])),
        PreviewSpec::util("util-outline-style", compare_row(vec![
            ("outline-solid", ParityNode::empty_box("w-20 h-14 rounded-lg bg-violet-600/15 outline-2 outline-solid outline-violet-400")),
            ("outline-dashed", ParityNode::empty_box("w-20 h-14 rounded-lg bg-violet-600/15 outline-2 outline-dashed outline-fuchsia-300")),
            ("outline-dotted", ParityNode::empty_box("w-20 h-14 rounded-lg bg-violet-600/15 outline-2 outline-dotted outline-sky-300")),
        ])),
        PreviewSpec::util("util-outline-offset", compare_row(vec![
            ("outline-offset-0", ParityNode::empty_box("w-16 h-12 rounded-lg bg-violet-600 outline-2 outline-fuchsia-300 outline-offset-0")),
            ("outline-offset-2", ParityNode::empty_box("w-16 h-12 rounded-lg bg-violet-600 outline-2 outline-fuchsia-300 outline-offset-2")),
            ("outline-offset-4", ParityNode::empty_box("w-16 h-12 rounded-lg bg-violet-600 outline-2 outline-fuchsia-300 outline-offset-4")),
        ])),
    ]
}

pub fn specs() -> Vec<PreviewSpec> {
    let mut out = Vec::with_capacity(48);
    out.extend(typography_specs());
    out.extend(backgrounds_borders_specs());
    out
}
