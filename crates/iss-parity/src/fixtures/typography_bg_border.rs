//! Parity fixtures Pages 28-36: logical sizing/spacing, extended typography, gradients,
//! per-side border styles, dividers, and outlines.

use super::{ParityFixture, ParityNode};

/// Page 28: Logical Sizing (`inline-*`, `min-inline-*`, `max-inline-*`, `block-*`,
/// `min-block-*`, `max-block-*`), Container Width Stops (`w-3xs`, `max-w-xs`, `size-*`),
/// Logical Spacing (`ps-*`, `pe-*`, `ms-*`, `me-*`), `space-x-*`, and Negative Margins.
pub fn page_28_sizing_spacing_logical() -> ParityFixture {
    ParityFixture::standard(
        "page_28_sizing_spacing_logical",
        "Page 28: Logical Sizing, Container Stops, Logical Spacing & Negative Margins",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-2.5 bg-zinc-950",
            vec![
                // Top row: logical inline/block sizing + container width stops (`w-3xs`, `max-w-xs`)
                ParityNode::row(
                    "w-full gap-2.5 items-stretch",
                    vec![
                        ParityNode::col(
                            "flex-1 p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text(
                                    "inline / block",
                                    "text-xs font-semibold text-zinc-400",
                                ),
                                ParityNode::row(
                                    "gap-1.5 items-end",
                                    vec![
                                        ParityNode::box_with(
                                            "inline-14 block-10 bg-sky-500 rounded-md items-center justify-center",
                                            ParityNode::text("i-14", "text-xs font-bold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "min-inline-12 max-inline-14 inline-32 min-block-8 max-block-10 block-16 bg-emerald-500 rounded-md items-center justify-center",
                                            ParityNode::text("clamp", "text-xs font-bold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "size-10 bg-[#F5E027] rounded-md items-center justify-center",
                                            ParityNode::text("sz", "text-xs font-bold text-[#141416]"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "w-3xs p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text(
                                    "w-3xs / max-w-xs",
                                    "text-xs font-semibold text-zinc-400",
                                ),
                                ParityNode::box_with(
                                    "w-full max-w-xs block-5 bg-violet-500 rounded-md items-center justify-center",
                                    ParityNode::text("max-w-xs", "text-xs font-bold text-white"),
                                ),
                                ParityNode::empty_box("w-2/3 h-4 bg-indigo-500 rounded-md mx-auto"),
                            ],
                        ),
                    ],
                ),
                // Bottom row: logical padding/margin + space-x + negative margins
                ParityNode::row(
                    "w-full flex-1 gap-2.5 items-stretch",
                    vec![
                        ParityNode::col(
                            "flex-1 p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text(
                                    "ps/pe/ms/me",
                                    "text-xs font-semibold text-zinc-400",
                                ),
                                ParityNode::box_with(
                                    "w-full ps-5 pe-2 py-1.5 bg-zinc-800 rounded-lg",
                                    ParityNode::box_with(
                                        "w-full h-5 bg-sky-500 rounded-sm items-center justify-center",
                                        ParityNode::text("ps-5 pe-2", "text-xs font-bold text-white"),
                                    ),
                                ),
                                ParityNode::row(
                                    "w-full space-x-2",
                                    vec![
                                        ParityNode::empty_box("flex-1 h-6 bg-emerald-500 rounded-md"),
                                        ParityNode::empty_box("flex-1 h-6 bg-teal-500 rounded-md"),
                                        ParityNode::empty_box("flex-1 h-6 bg-cyan-500 rounded-md"),
                                    ],
                                ),
                                ParityNode::row(
                                    "w-full bg-zinc-800 rounded-lg py-1.5",
                                    vec![
                                        ParityNode::empty_box("w-16 h-5 ms-3 me-2 bg-amber-400 rounded-sm"),
                                        ParityNode::empty_box("w-16 h-5 bg-rose-500 rounded-sm"),
                                    ],
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "w-48 p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text(
                                    "negative margins",
                                    "text-xs font-semibold text-zinc-400",
                                ),
                                ParityNode::col(
                                    "w-full px-3 pt-2 pb-1.5 bg-zinc-800 rounded-lg",
                                    vec![
                                        ParityNode::empty_box("w-full h-6 bg-sky-500 rounded-md"),
                                        ParityNode::box_with(
                                            "w-full h-6 -mt-2 -mx-2 bg-rose-500 rounded-md items-center justify-center",
                                            ParityNode::text("-mt-2 -mx-2", "text-xs font-bold text-white"),
                                        ),
                                    ],
                                ),
                                ParityNode::row(
                                    "w-full px-3 py-1.5 bg-zinc-800 rounded-lg items-center",
                                    vec![
                                        ParityNode::empty_box("size-7 bg-violet-500 rounded-full border-2 border-zinc-900"),
                                        ParityNode::empty_box("size-7 -ml-2 bg-emerald-500 rounded-full border-2 border-zinc-900"),
                                        ParityNode::empty_box("size-7 -ml-2 bg-[#F5E027] rounded-full border-2 border-zinc-900"),
                                        ParityNode::empty_box("size-7 -ml-2 bg-sky-500 rounded-full border-2 border-zinc-900"),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 29: Font Families, Style, Weights, Stretch, Letter Spacing, Text Transform & `tabular-nums`.
pub fn page_29_font_style_tracking_transform() -> ParityFixture {
    ParityFixture::standard(
        "page_29_font_style_tracking_transform",
        "Page 29: Font Family, Style, Weight, Stretch, Tracking, Transform & Tabular Nums",
        97.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: font-sans, font-serif, font-mono, italic, not-italic
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Family & Style", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text("Sans", "text-xs font-sans text-zinc-100"),
                        ParityNode::text("Serif", "text-xs font-serif text-sky-300"),
                        ParityNode::text("Serif Italic", "text-xs font-serif italic text-amber-300"),
                        ParityNode::text("Not Italic", "text-xs font-serif not-italic text-zinc-300"),
                        ParityNode::text("Mono Italic", "text-xs font-mono italic text-emerald-300"),
                    ],
                ),
                // Q2: weights + font-stretch + smoothing
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Weight & Stretch", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text("Light", "text-xs font-light antialiased text-zinc-300"),
                        ParityNode::text("Normal", "text-xs font-normal text-zinc-200"),
                        ParityNode::text("Medium", "text-xs font-medium text-zinc-100"),
                        ParityNode::text("Semibold", "text-xs font-semibold text-white"),
                        ParityNode::text("Bold", "text-xs font-bold font-stretch-normal text-[#F5E027]"),
                    ],
                ),
                // Q3: tracking-tighter .. tracking-widest
                ParityNode::col(
                    "w-full h-full p-2 gap-0.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Tracking", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text("tighter", "text-xs tracking-tighter text-zinc-200"),
                        ParityNode::text("tight", "text-xs tracking-tight text-zinc-200"),
                        ParityNode::text("normal", "text-xs tracking-normal text-zinc-200"),
                        ParityNode::text("wide", "text-xs tracking-wide text-sky-300"),
                        ParityNode::text("wider", "text-xs tracking-wider text-emerald-300"),
                        ParityNode::text("widest", "text-xs tracking-widest text-amber-300"),
                    ],
                ),
                // Q4: uppercase, lowercase, capitalize, normal-case, tabular-nums
                ParityNode::col(
                    "w-full h-full p-2 gap-0.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Transform & Nums", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text("upper", "text-xs uppercase font-semibold text-sky-400"),
                        ParityNode::text("LOWER", "text-xs lowercase text-emerald-400"),
                        ParityNode::text("title case", "text-xs capitalize text-violet-300"),
                        ParityNode::text("Normal", "text-xs normal-case text-zinc-300"),
                        ParityNode::text("1,111.11", "text-xs font-semibold tabular-nums text-[#F5E027]"),
                        ParityNode::text("8,888.88", "text-xs font-semibold tabular-nums text-[#F5E027]"),
                    ],
                ),
            ],
        ),
    )
}

/// Page 30: Text Decoration Lines, Colors, Styles (`solid/double/dotted/dashed/wavy`),
/// Thickness (`decoration-1/2/4`), and Underline Offsets (`underline-offset-2/4/8`).
pub fn page_30_text_decoration() -> ParityFixture {
    ParityFixture::standard(
        "page_30_text_decoration",
        "Page 30: Text Decoration Line, Color, Style, Thickness & Underline Offset",
        97.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: decoration lines
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Lines", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text("Underline", "text-sm underline text-zinc-100"),
                        ParityNode::text("Overline", "text-sm overline text-sky-300"),
                        ParityNode::text("Strike", "text-sm line-through text-rose-400"),
                        ParityNode::text("None", "text-sm no-underline text-zinc-300"),
                    ],
                ),
                // Q2: decoration colors
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Colors", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text("Sky line", "text-sm underline decoration-sky-400 decoration-2 text-zinc-100"),
                        ParityNode::text("Emerald", "text-sm underline decoration-emerald-400 decoration-2 text-zinc-100"),
                        ParityNode::text("Rose cut", "text-sm line-through decoration-rose-500 decoration-2 text-zinc-100"),
                        ParityNode::text("Yellow", "text-sm overline decoration-[#F5E027] decoration-2 text-zinc-100"),
                    ],
                ),
                // Q3: decoration styles
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Styles", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text("Solid", "text-xs underline decoration-solid decoration-sky-400 decoration-2 text-zinc-100"),
                        ParityNode::text("Double", "text-xs underline decoration-double decoration-emerald-400 text-zinc-100"),
                        ParityNode::text("Dotted", "text-xs underline decoration-dotted decoration-amber-400 decoration-2 text-zinc-100"),
                        ParityNode::text("Dashed", "text-xs underline decoration-dashed decoration-violet-400 decoration-2 text-zinc-100"),
                        ParityNode::text("Wavy", "text-xs underline decoration-wavy decoration-rose-400 text-zinc-100"),
                    ],
                ),
                // Q4: thickness & underline offset
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Thickness & Offset", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text("1px off-2", "text-xs underline decoration-1 underline-offset-2 decoration-sky-400 text-zinc-100"),
                        ParityNode::text("2px off-4", "text-xs underline decoration-2 underline-offset-4 decoration-emerald-400 text-zinc-100"),
                        ParityNode::text("4px off-4", "text-xs underline decoration-4 underline-offset-4 decoration-[#F5E027] text-zinc-100"),
                        ParityNode::text("2px off-8", "text-xs underline decoration-2 underline-offset-8 decoration-rose-400 text-zinc-100"),
                    ],
                ),
            ],
        ),
    )
}

/// Page 31: `line-clamp-*`, `truncate`, `text-ellipsis`, `text-clip`, `whitespace-*`,
/// `break-all`, `wrap-break-word`, `text-nowrap`, and `tab-size`.
pub fn page_31_clamp_whitespace_wrap() -> ParityFixture {
    ParityFixture::standard(
        "page_31_clamp_whitespace_wrap",
        "Page 31: Line Clamp, Truncate, Overflow, Whitespace, Word Break & Tab Size",
        97.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: line-clamp-2 and line-clamp-3
                ParityNode::col(
                    "w-full h-full p-2 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Line Clamp", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text(
                            "Clamp two lines of text cleanly with ellipsis overflow here.",
                            "w-40 text-xs leading-4 line-clamp-2 text-zinc-100",
                        ),
                        ParityNode::text(
                            "Clamp three lines of concise copy before adding an ellipsis mark cleanly at end.",
                            "w-40 text-xs leading-4 line-clamp-3 text-sky-300",
                        ),
                    ],
                ),
                // Q2: truncate, text-ellipsis, text-clip, text-nowrap
                ParityNode::col(
                    "w-full h-full p-2 gap-1 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Overflow", "text-xs font-semibold text-zinc-400"),
                        ParityNode::box_with(
                            "w-32 bg-zinc-800 px-2 py-1 rounded-md",
                            ParityNode::text(
                                "Truncate clips long single line",
                                "w-full text-xs truncate text-zinc-100",
                            ),
                        ),
                        ParityNode::box_with(
                            "w-32 bg-zinc-800 px-2 py-1 rounded-md",
                            ParityNode::text(
                                "Ellipsis clips at the box edge",
                                "w-full text-xs overflow-hidden whitespace-nowrap text-ellipsis text-emerald-300",
                            ),
                        ),
                        ParityNode::box_with(
                            "w-32 bg-zinc-800 px-2 py-1 rounded-md",
                            ParityNode::text(
                                "Text clip cuts characters cleanly",
                                "w-full text-xs overflow-hidden whitespace-nowrap text-clip text-amber-300",
                            ),
                        ),
                        ParityNode::text(
                            "text-nowrap",
                            "text-xs text-nowrap text-violet-300",
                        ),
                    ],
                ),
                // Q3: whitespace-pre + tab-4, whitespace-pre-line, whitespace-pre-wrap
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Whitespace", "text-xs font-semibold text-zinc-400"),
                        ParityNode::box_with(
                            "w-36 bg-zinc-800 px-2 py-0.5 rounded-md",
                            ParityNode::text(
                                "A\tB\n  pre",
                                "w-full text-xs font-mono leading-4 whitespace-pre tab-4 text-sky-300",
                            ),
                        ),
                        ParityNode::text(
                            "pre   line\nnext",
                            "w-full text-xs leading-4 whitespace-pre-line text-emerald-300",
                        ),
                        ParityNode::text(
                            "pre   wrap text",
                            "w-full text-xs leading-4 whitespace-pre-wrap text-zinc-200",
                        ),
                    ],
                ),
                // Q4: break-all & wrap-break-word
                ParityNode::col(
                    "w-full h-full p-2 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Word Break", "text-xs font-semibold text-zinc-400"),
                        ParityNode::box_with(
                            "w-32 bg-zinc-800 px-2 py-1 rounded-md",
                            ParityNode::text(
                                "breakalltoken1234567890",
                                "w-full text-xs leading-4 break-all text-amber-300",
                            ),
                        ),
                        ParityNode::box_with(
                            "w-32 bg-zinc-800 px-2 py-1 rounded-md",
                            ParityNode::text(
                                "Go superlongtokenname",
                                "w-full text-xs leading-4 wrap-break-word text-rose-300",
                            ),
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 32: Lists (`list-disc`, `list-decimal`, `list-none`, `list-inside`, `list-outside`),
/// `indent-*`, `vertical-align`, `content-[...]`, and `hyphens-manual`.
pub fn page_32_lists_indent_align() -> ParityFixture {
    ParityFixture::standard(
        "page_32_lists_indent_align",
        "Page 32: Lists, Text Indent, Vertical Align, Content & Hyphens",
        97.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: list-disc + list-decimal (list-outside)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Lists Outside", "text-xs font-semibold text-zinc-400"),
                        ParityNode::list(
                            "list-disc list-outside pl-5 gap-1 text-xs text-zinc-100",
                            vec![
                                ParityNode::list_item("Alpha", "text-xs text-zinc-100"),
                                ParityNode::list_item("Beta", "text-xs text-zinc-100"),
                            ],
                        ),
                        ParityNode::list(
                            "list-decimal list-outside pl-5 gap-1 text-xs text-sky-300",
                            vec![
                                ParityNode::list_item("First", "text-xs text-sky-300"),
                                ParityNode::list_item("Second", "text-xs text-sky-300"),
                            ],
                        ),
                    ],
                ),
                // Q2: list-inside + list-none
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Inside & None", "text-xs font-semibold text-zinc-400"),
                        ParityNode::list(
                            "list-disc list-inside gap-1 text-xs text-emerald-300",
                            vec![
                                ParityNode::list_item("Inside A", "text-xs text-emerald-300"),
                                ParityNode::list_item("Inside B", "text-xs text-emerald-300"),
                            ],
                        ),
                        ParityNode::list(
                            "list-none gap-1 text-xs text-zinc-300",
                            vec![
                                ParityNode::list_item("None A", "text-xs text-zinc-300"),
                                ParityNode::list_item("None B", "text-xs text-zinc-300"),
                            ],
                        ),
                    ],
                ),
                // Q3: indent-6, hyphens-manual, content-['...']
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Indent & Hyphens", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text(
                            "Indented first line wraps here.",
                            "w-36 text-xs leading-4 indent-6 text-zinc-100",
                        ),
                        ParityNode::box_with(
                            "w-24 bg-zinc-800 px-1.5 py-0.5 rounded-sm",
                            ParityNode::text(
                                "super\u{00AD}califragilistic",
                                "w-full text-xs leading-4 hyphens-manual text-amber-300",
                            ),
                        ),
                        ParityNode::text(
                            "ignored",
                            "text-xs font-semibold content-['ISS_v8'] text-[#F5E027]",
                        ),
                    ],
                ),
                // Q4: vertical-align (`align-top/middle/bottom/baseline/sub/super`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Vertical Align", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full h-16 px-2 bg-zinc-800 rounded-lg block",
                            vec![
                                ParityNode::empty_box("w-1 h-14 inline-flex bg-zinc-700 align-baseline mr-1"),
                                ParityNode::box_with(
                                    "w-6 h-5 inline-flex bg-sky-500 rounded-sm align-top mr-1 items-center justify-center",
                                    ParityNode::text("T", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-6 h-5 inline-flex bg-emerald-500 rounded-sm align-middle mr-1 items-center justify-center",
                                    ParityNode::text("M", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-6 h-5 inline-flex bg-violet-500 rounded-sm align-bottom mr-1 items-center justify-center",
                                    ParityNode::text("B", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-6 h-5 inline-flex text-xs bg-[#F5E027] rounded-sm align-baseline mr-1 items-center justify-center",
                                    ParityNode::text("L", "text-xs font-bold text-[#141416]"),
                                ),
                                ParityNode::box_with(
                                    "w-6 h-5 inline-flex text-xs bg-rose-500 rounded-sm align-sub mr-1 items-center justify-center",
                                    ParityNode::text("s", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-6 h-5 inline-flex text-xs bg-amber-400 rounded-sm align-super items-center justify-center",
                                    ParityNode::text("S", "text-xs font-bold text-[#141416]"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 33: Linear Gradients, Color Stops & Background Clip (`bg-linear-to-*`, `bg-linear-<angle>`,
/// `/srgb`, `/oklab`, `/oklch`, `from-*`/`via-*`/`to-*` stop positions, `bg-clip-border/padding/content`).
pub fn page_33_bg_linear_gradients() -> ParityFixture {
    ParityFixture::standard(
        "page_33_bg_linear_gradients",
        "Page 33: Linear Gradients, Color Stops & Background Clip",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Cardinal & Diagonal directions
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Linear Directions", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-r from-indigo-500 to-emerald-500 rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-b from-sky-500 to-violet-600 rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-br from-rose-500 to-amber-400 rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-tr from-cyan-400 to-fuchsia-500 rounded-lg",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: Angles & Color-Space Interpolation
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Angles & Interp", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-45 from-sky-500 to-rose-500 rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-135/srgb from-indigo-500 to-emerald-400 rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-r/oklab from-blue-500 to-amber-400 rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-r/oklch from-rose-500 to-cyan-400 rounded-lg",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Color Stops (`from-*`, `via-*`, `to-*` + stop percentages)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Color Stops", "text-xs font-semibold text-zinc-400"),
                        ParityNode::empty_box(
                            "w-full flex-1 bg-linear-to-r from-indigo-500 via-sky-500 to-emerald-500 rounded-lg",
                        ),
                        ParityNode::empty_box(
                            "w-full flex-1 bg-linear-to-r from-rose-500 from-20% via-amber-400 via-55% to-teal-400 to-90% rounded-lg",
                        ),
                        ParityNode::empty_box(
                            "w-full flex-1 bg-linear-to-br from-[#F5E027] via-orange-500 to-rose-600 rounded-2xl",
                        ),
                    ],
                ),
                // Q4: Background Clip (`bg-clip-border`, `bg-clip-padding`, `bg-clip-content`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Background Clip", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-stretch",
                            vec![
                                ParityNode::box_with(
                                    "flex-1 h-full p-2 border-4 border-dashed border-white/60 bg-sky-500 bg-clip-border rounded-lg items-center justify-center",
                                    ParityNode::text("B", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "flex-1 h-full p-2 border-4 border-dashed border-white/60 bg-emerald-500 bg-clip-padding rounded-lg items-center justify-center",
                                    ParityNode::text("P", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "flex-1 h-full p-2 border-4 border-dashed border-white/60 bg-violet-500 bg-clip-content rounded-lg items-center justify-center",
                                    ParityNode::text("C", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 34: Radial & Conic Gradients, `bg-size`, `bg-position`, `bg-repeat`, and `bg-origin`.
pub fn page_34_bg_radial_conic_size_pos() -> ParityFixture {
    ParityFixture::standard(
        "page_34_bg_radial_conic_size_pos",
        "Page 34: Radial & Conic Gradients, Size, Position, Repeat & Origin",
        98.0,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Radial gradients (`bg-radial`, `bg-radial-[at_25%_25%]`, `circle at 75% 50%`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Radial Gradients", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-radial from-sky-400 via-indigo-600 to-zinc-900 rounded-xl",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-radial-[at_25%_25%] from-amber-300 via-rose-500 to-zinc-900 rounded-xl",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-radial-[circle_at_75%_50%] from-emerald-400 to-zinc-900 rounded-xl",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: Conic gradients (`bg-conic`, `bg-conic-180`, `bg-conic-[from_90deg_at_50%_50%]`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Conic Gradients", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-conic from-sky-500 via-violet-500 to-sky-500 rounded-xl",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-conic-180 from-amber-400 via-rose-500 to-amber-400 rounded-xl",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-conic-[from_90deg_at_50%_50%] from-emerald-400 via-cyan-400 to-emerald-400 rounded-full",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Size & Position (`bg-size-[28px_28px]`, `bg-no-repeat`, `bg-top-left/center/bottom-right`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Size & Position", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-zinc-800 bg-radial from-[#F5E027] to-rose-500 bg-size-[28px_28px] bg-no-repeat bg-top-left rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-zinc-800 bg-radial from-sky-400 to-indigo-600 bg-size-[28px_28px] bg-no-repeat bg-center rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-zinc-800 bg-radial from-emerald-400 to-teal-700 bg-size-[28px_28px] bg-no-repeat bg-bottom-right rounded-lg",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Repeat & Origin (`bg-repeat`, `bg-repeat-x`, `bg-repeat-y`, `bg-origin-content`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Repeat & Origin", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 bg-linear-to-br from-sky-500 to-indigo-600 bg-size-[20px_20px] bg-repeat rounded-md",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 bg-linear-to-r from-amber-400 to-rose-500 bg-size-[24px_20px] bg-repeat-x bg-top rounded-md",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 bg-linear-to-b from-emerald-400 to-cyan-500 bg-size-[24px_16px] bg-repeat-y bg-left rounded-md",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full border-4 border-white/30 p-2 bg-linear-to-r from-violet-500 to-fuchsia-500 bg-origin-content bg-clip-content rounded-md",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 35: Border Styles, Per-Side Border Colors, Logical Radii/Widths & Styled Dividers.
pub fn page_35_border_styles_logical() -> ParityFixture {
    ParityFixture::standard(
        "page_35_border_styles_logical",
        "Page 35: Border Styles, Per-Side Colors, Logical Borders & Styled Dividers",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Border Styles (`solid`, `dashed`, `dotted`, `double`, `none`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Border Styles", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "w-full h-full border-2 border-solid border-sky-400 bg-zinc-800 rounded-md",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full border-2 border-dashed border-emerald-400 bg-zinc-800 rounded-md",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full border-2 border-dotted border-amber-400 bg-zinc-800 rounded-md",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full border-4 border-double border-rose-400 bg-zinc-800 rounded-md",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: Per-Side Border Colors (`border-t/r/b/l-*`, `border-x/y-*`, `border-none`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Per-Side Colors", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full border-4 border-t-rose-500 border-r-sky-500 border-b-emerald-500 border-l-amber-400 bg-zinc-800",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border-4 border-t-violet-400 border-r-cyan-400 border-b-[#F5E027] border-l-rose-400 bg-zinc-800 rounded-xl",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border-4 border-x-sky-400 border-y-emerald-400 bg-zinc-800 rounded-lg",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Logical Radius & Border Width (`rounded-s/e/ss/ee`, `rounded-4xl`, `border-s/e`, `border-none`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Logical & 4xl", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full border-s-4 border-e-2 border-sky-400 bg-zinc-800 rounded-s-xl rounded-e-sm",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border-2 border-emerald-400 bg-zinc-800 rounded-ss-2xl rounded-ee-2xl",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border-4 border-none bg-violet-600 rounded-4xl",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Divide Styles (`divide-dashed`, `divide-dotted`, `divide-double`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Divide Styles", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::col(
                                    "flex-1 h-full bg-zinc-800 rounded-lg divide-y-2 divide-dashed divide-sky-400",
                                    vec![
                                        ParityNode::empty_box("w-full flex-1"),
                                        ParityNode::empty_box("w-full flex-1"),
                                        ParityNode::empty_box("w-full flex-1"),
                                    ],
                                ),
                                ParityNode::col(
                                    "flex-1 h-full bg-zinc-800 rounded-lg divide-y-2 divide-dotted divide-amber-400",
                                    vec![
                                        ParityNode::empty_box("w-full flex-1"),
                                        ParityNode::empty_box("w-full flex-1"),
                                        ParityNode::empty_box("w-full flex-1"),
                                    ],
                                ),
                                ParityNode::col(
                                    "flex-1 h-full bg-zinc-800 rounded-lg divide-y-4 divide-double divide-rose-400",
                                    vec![
                                        ParityNode::empty_box("w-full flex-1"),
                                        ParityNode::empty_box("w-full flex-1"),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 36: Outlines (`outline`, `outline-1/2/4`, `outline-<color>`, `outline-solid/dashed/dotted/double/none`,
/// `outline-offset-0/2/4/-2`, rounded expansion & zero layout shift).
pub fn page_36_outlines() -> ParityFixture {
    ParityFixture::standard(
        "page_36_outlines",
        "Page 36: Outlines (Widths, Styles, Colors, Offsets & Zero Layout Shift)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Outline Widths (`outline`, `outline-2`, `outline-4`, `outline-none`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Outline Widths", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-3 p-1 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-md outline outline-sky-400",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-md outline-2 outline-emerald-400",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-md outline-4 outline-[#F5E027]",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-md outline-4 outline-none outline-rose-400",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: Outline Styles (`solid`, `dashed`, `dotted`, `double`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Outline Styles", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-3 p-1 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-md outline-2 outline-solid outline-sky-400",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-md outline-2 outline-dashed outline-emerald-400",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-md outline-2 outline-dotted outline-amber-400",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-md outline-4 outline-double outline-rose-400",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Outline Offsets (`0`, `2`, `4`, `-2`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Outline Offsets", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-3.5 p-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-lg outline-2 outline-sky-400 outline-offset-0",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-lg outline-2 outline-emerald-400 outline-offset-2",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-lg outline-2 outline-amber-400 outline-offset-4",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-lg outline-2 outline-rose-400 -outline-offset-2",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Zero Layout Shift + Rounded Expansion
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Zero Layout Shift", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 p-2 items-center justify-center",
                            vec![
                                ParityNode::empty_box("w-10 h-10 bg-sky-500 rounded-lg"),
                                ParityNode::empty_box(
                                    "w-10 h-10 bg-emerald-500 rounded-xl outline-4 outline-[#F5E027] outline-offset-2",
                                ),
                                ParityNode::empty_box(
                                    "w-10 h-10 bg-violet-500 rounded-full outline-2 outline-cyan-400 outline-offset-2",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}
