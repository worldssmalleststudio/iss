//! Parity fixtures Pages 16-27: complete Tailwind v4 Layout and Flexbox & Grid sections.

use super::{ParityFixture, ParityNode};

/// Page 16: Aspect Ratio (`aspect-square`, `aspect-video`, `aspect-4/3`, `aspect-[3/2]`, `aspect-auto`, `aspect-21/9`).
pub fn page_16_aspect_ratio() -> ParityFixture {
    ParityFixture::standard(
        "page_16_aspect_ratio",
        "Page 16: Aspect Ratio (`aspect-square`, `aspect-video`, `aspect-4/3`, `aspect-[3/2]`, `aspect-auto`)",
        99.0,
        ParityNode::col(
            "w-full h-full p-4 gap-3 bg-zinc-950",
            vec![
                // Row 1: width-driven aspect ratios (96x96, 160x90, 128x96)
                ParityNode::row(
                    "w-full gap-3 items-start",
                    vec![
                        ParityNode::empty_box(
                            "w-24 aspect-square bg-sky-500 border-2 border-sky-300 rounded-xl overflow-hidden",
                        ),
                        ParityNode::empty_box(
                            "w-40 aspect-video bg-[#F5E027] border-2 border-amber-200 rounded-xl",
                        ),
                        ParityNode::empty_box(
                            "w-32 aspect-4/3 bg-emerald-500 border-2 border-emerald-300 rounded-xl",
                        ),
                    ],
                ),
                // Row 2: height-driven `h-20 aspect-[3/2]` (120x80), `w-28 aspect-auto`, and `w-[168px] aspect-21/9` (168x72)
                ParityNode::row(
                    "w-full gap-3 items-start",
                    vec![
                        ParityNode::empty_box(
                            "h-20 aspect-[3/2] bg-violet-500 border-2 border-violet-300 rounded-xl",
                        ),
                        ParityNode::box_with(
                            "w-28 aspect-auto p-3 bg-zinc-800 border border-zinc-700 rounded-xl",
                            ParityNode::text("aspect-auto", "text-xs font-mono text-zinc-200"),
                        ),
                        ParityNode::empty_box(
                            "w-[168px] aspect-21/9 bg-rose-500 border-2 border-rose-300 rounded-xl",
                        ),
                    ],
                ),
                // Row 3: fluid `w-full aspect-video` cards inside 3-col grid (each 144x81)
                ParityNode::grid(
                    "w-full grid-cols-3 gap-2",
                    vec![
                        ParityNode::empty_box(
                            "w-full aspect-video bg-indigo-500 border border-indigo-300 rounded-xl overflow-hidden",
                        ),
                        ParityNode::empty_box(
                            "w-full aspect-video bg-teal-500 border border-teal-300 rounded-xl overflow-hidden",
                        ),
                        ParityNode::empty_box(
                            "w-full aspect-video bg-amber-500 border border-amber-300 rounded-xl overflow-hidden",
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 17: Columns (`columns-3 gap-3` masonry with variable-height & aspect-ratio cards + `columns-[140px] gap-2`).
pub fn page_17_columns() -> ParityFixture {
    ParityFixture::standard(
        "page_17_columns",
        "Page 17: Columns (`columns-3 gap-3` masonry + `columns-[140px] gap-2` responsive auto-count)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-3 bg-zinc-950",
            vec![
                // Top: `columns-3 gap-3` masonry with variable-height colored + aspect-ratio cards
                ParityNode::columns(
                    "w-full columns-3 gap-3",
                    vec![
                        ParityNode::empty_box(
                            "w-full aspect-video mb-2.5 bg-sky-500 border border-sky-300 rounded-xl break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-16 mb-2.5 bg-zinc-800 border border-zinc-700 rounded-xl break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-14 mb-2.5 bg-[#F5E027] rounded-xl break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full aspect-[16/10] mb-2.5 bg-emerald-500 border border-emerald-300 rounded-xl break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-24 mb-2.5 bg-violet-500 border border-violet-300 rounded-xl break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-12 mb-2.5 bg-rose-500 border border-rose-300 rounded-xl break-inside-avoid",
                        ),
                    ],
                ),
                // Divider rule
                ParityNode::empty_box("w-full h-[1px] bg-zinc-800"),
                // Bottom: `columns-[140px] gap-2` responsive auto-count check (floor((456+8)/(140+8)) = 3 cols)
                ParityNode::columns(
                    "w-full columns-[140px] gap-2",
                    vec![
                        ParityNode::empty_box(
                            "w-full h-10 mb-2 bg-indigo-500 rounded-lg break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-12 mb-2 bg-cyan-500 rounded-lg break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-12 mb-2 bg-amber-400 rounded-lg break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-10 mb-2 bg-teal-500 rounded-lg break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-10 mb-2 bg-fuchsia-500 rounded-lg break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-12 mb-2 bg-lime-500 rounded-lg break-inside-avoid",
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 18: Column Breaks (`break-after-column`, `break-before-column`, `break-inside-avoid-column`).
pub fn page_18_column_breaks() -> ParityFixture {
    ParityFixture::standard(
        "page_18_column_breaks",
        "Page 18: Column Breaks (`break-after-column`, `break-before-column`, `break-inside-avoid-column`)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-2.5 bg-zinc-950",
            vec![
                ParityNode::columns(
                    "w-full columns-3 gap-3",
                    vec![
                        // Col 1: short card forcing immediate column break after itself
                        ParityNode::col(
                            "w-full p-2.5 mb-2.5 gap-1 bg-sky-500/20 border border-sky-400/50 rounded-xl break-inside-avoid-column break-after-column",
                            vec![
                                ParityNode::text("Col 1 Stop", "text-xs font-bold text-sky-300"),
                                ParityNode::text("break-after", "text-xs font-mono text-zinc-300"),
                                ParityNode::empty_box("w-full h-8 bg-sky-500 rounded-lg"),
                            ],
                        ),
                        // Col 2: two intact multi-row cards protected by `break-inside-avoid-column`
                        ParityNode::col(
                            "w-full p-2.5 mb-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl break-inside-avoid-column",
                            vec![
                                ParityNode::text("Auth Keys", "text-xs font-bold text-white"),
                                ParityNode::empty_box("w-full h-6 bg-zinc-800 rounded-md"),
                                ParityNode::empty_box("w-full h-6 bg-zinc-800 rounded-md"),
                            ],
                        ),
                        ParityNode::col(
                            "w-full p-2.5 mb-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl break-inside-avoid-column",
                            vec![
                                ParityNode::text("Audit Log", "text-xs font-bold text-white"),
                                ParityNode::empty_box("w-full h-6 bg-emerald-500/40 rounded-md"),
                                ParityNode::empty_box("w-full h-6 bg-zinc-800 rounded-md"),
                            ],
                        ),
                        // Col 3: header card explicitly starting a fresh column via `break-before-column`
                        ParityNode::col(
                            "w-full p-2.5 mb-2.5 gap-0.5 bg-[#F5E027] rounded-xl break-before-column break-inside-avoid-column",
                            vec![
                                ParityNode::text("Col 3 Start", "text-xs font-bold text-[#141416]"),
                                ParityNode::text("break-before", "text-xs font-mono text-[#141416]"),
                            ],
                        ),
                        ParityNode::col(
                            "w-full p-2.5 mb-2.5 gap-1.5 bg-zinc-900 border border-emerald-500/40 rounded-xl break-inside-avoid-column",
                            vec![
                                ParityNode::text("Intact Block", "text-xs font-semibold text-emerald-300"),
                                ParityNode::empty_box("w-full h-10 bg-emerald-500/30 rounded-lg"),
                                ParityNode::empty_box("w-full h-10 bg-violet-500/40 rounded-lg"),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 20: Box Sizing (`box-border` vs `box-content`), Display (`block`, `inline-block`, `hidden`),
/// and Visibility (`visible`, `invisible`).
pub fn page_20_box_display_visibility() -> ParityFixture {
    ParityFixture::standard(
        "page_20_box_display_visibility",
        "Page 20: Box Sizing, Display & Visibility (`box-border`, `box-content`, `block`, `inline-block`, `hidden`, `invisible`)",
        99.0,
        ParityNode::col(
            "w-full h-full p-3.5 gap-3 bg-zinc-950",
            vec![
                // Top row: `box-border` vs `box-content` with identical `w-24 h-16 p-3 border-4` + `block` vs `inline-block`
                ParityNode::row(
                    "w-full gap-3 items-start",
                    vec![
                        ParityNode::col(
                            "p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("box-border", "text-xs font-semibold text-zinc-400"),
                                ParityNode::box_with(
                                    "box-border w-24 h-16 p-3 border-4 border-sky-400 bg-sky-500/25 rounded-lg",
                                    ParityNode::empty_box("w-full h-full bg-sky-400 rounded-sm"),
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("box-content", "text-xs font-semibold text-zinc-400"),
                                ParityNode::box_with(
                                    "box-content w-24 h-16 p-3 border-4 border-[#F5E027] bg-amber-500/20 rounded-lg",
                                    ParityNode::empty_box("w-full h-full bg-[#F5E027] rounded-sm"),
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "flex-1 p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("display", "text-xs font-semibold text-zinc-400"),
                                ParityNode::flow(
                                    "w-full",
                                    vec![
                                        ParityNode::empty_box(
                                            "block h-6 mb-2 bg-emerald-500 rounded-md",
                                        ),
                                        ParityNode::box_with(
                                            "inline-block px-2.5 py-1 bg-violet-500 rounded-md",
                                            ParityNode::text(
                                                "inline-block",
                                                "text-xs font-bold text-white",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Bottom row: 3-box `hidden` (middle collapses) vs 3-box `invisible` (middle keeps slot)
                ParityNode::row(
                    "w-full gap-3",
                    vec![
                        ParityNode::col(
                            "flex-1 p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("hidden (collapses)", "text-xs font-semibold text-zinc-400"),
                                ParityNode::row(
                                    "w-full gap-3",
                                    vec![
                                        ParityNode::empty_box("w-14 h-12 bg-sky-500 rounded-lg"),
                                        ParityNode::empty_box("hidden w-14 h-12 bg-rose-500 rounded-lg"),
                                        ParityNode::empty_box("w-14 h-12 bg-emerald-500 rounded-lg"),
                                    ],
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "flex-1 p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("invisible (keeps slot)", "text-xs font-semibold text-zinc-400"),
                                ParityNode::row(
                                    "w-full gap-3",
                                    vec![
                                        ParityNode::empty_box("w-14 h-12 bg-sky-500 rounded-lg"),
                                        ParityNode::empty_box("invisible w-14 h-12 bg-rose-500 rounded-lg"),
                                        ParityNode::empty_box("w-14 h-12 bg-emerald-500 rounded-lg"),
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

/// Page 21: Float, Clear & Isolation (`float-left`, `float-right`, `clear-both`, `isolate` vs `isolation-auto`).
pub fn page_21_float_clear_isolation() -> ParityFixture {
    ParityFixture::standard(
        "page_21_float_clear_isolation",
        "Page 21: Float, Clear & Isolation (`float-left`, `float-right`, `clear-both`, `isolate`, `isolation-auto`)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-3 bg-zinc-950",
            vec![
                // Top section: float-left + float-right + adjacent block + clear-both footer bar
                ParityNode::flow(
                    "w-full p-3 bg-zinc-900 border border-zinc-800 rounded-2xl",
                    vec![
                        ParityNode::box_with(
                            "float-left w-24 h-14 mr-3 mb-2 items-center justify-center bg-sky-500 rounded-xl",
                            ParityNode::text("float-left", "text-xs font-bold text-white"),
                        ),
                        ParityNode::box_with(
                            "float-right w-24 h-16 ml-3 mb-2 items-center justify-center bg-[#F5E027] rounded-xl",
                            ParityNode::text("float-right", "text-xs font-bold text-[#141416]"),
                        ),
                        ParityNode::box_with(
                            "block h-12 p-2.5 mb-2 bg-zinc-800 border border-zinc-700 rounded-xl overflow-hidden",
                            ParityNode::text("Adjacent flow block", "text-xs font-semibold text-zinc-200"),
                        ),
                        ParityNode::box_with(
                            "clear-both block w-full px-3 py-2 bg-emerald-500/20 border border-emerald-400/50 rounded-xl",
                            ParityNode::text(
                                "clear-both footer clears both floats",
                                "text-xs font-semibold text-emerald-300",
                            ),
                        ),
                    ],
                ),
                // Bottom section: `isolate` local stacking context vs `isolation-auto` escaping `z-50`
                ParityNode::row(
                    "w-full flex-1 gap-3",
                    vec![
                        ParityNode::col(
                            "flex-1 h-full p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-2xl",
                            vec![
                                ParityNode::text("isolate (traps z-50)", "text-xs font-semibold text-zinc-400"),
                                ParityNode::stack(
                                    "relative isolate w-full flex-1",
                                    vec![
                                        ParityNode::stack(
                                            "relative isolate w-28 h-20 bg-zinc-800 border border-zinc-700 rounded-xl",
                                            vec![ParityNode::box_with(
                                                "absolute top-2.5 left-5 w-24 h-12 items-center justify-center bg-sky-500 rounded-lg z-50",
                                                ParityNode::text("z-50", "text-xs font-bold text-white"),
                                            )],
                                        ),
                                        ParityNode::box_with(
                                            "absolute top-6 left-14 w-24 h-12 items-center justify-center bg-[#F5E027] border-2 border-zinc-950 rounded-lg z-10",
                                            ParityNode::text("z-10", "text-xs font-bold text-[#141416]"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "flex-1 h-full p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-2xl",
                            vec![
                                ParityNode::text("isolation-auto (escapes)", "text-xs font-semibold text-zinc-400"),
                                ParityNode::stack(
                                    "relative isolate w-full flex-1",
                                    vec![
                                        ParityNode::stack(
                                            "relative isolation-auto w-28 h-20 bg-zinc-800 border border-zinc-700 rounded-xl",
                                            vec![ParityNode::box_with(
                                                "absolute top-2.5 left-5 w-24 h-12 items-center justify-center bg-sky-500 rounded-lg z-50",
                                                ParityNode::text("z-50", "text-xs font-bold text-white"),
                                            )],
                                        ),
                                        ParityNode::box_with(
                                            "absolute top-6 left-14 w-24 h-12 items-center justify-center bg-[#F5E027] border-2 border-zinc-950 rounded-lg z-10",
                                            ParityNode::text("z-10", "text-xs font-bold text-[#141416]"),
                                        ),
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

/// Page 22: Object Fit & Object Position (`object-contain`, `object-cover`, `object-fill`,
/// `object-none`, `object-scale-down`, `object-top-left`, `object-center`, `object-bottom-right`).
pub fn page_22_object_fit_position() -> ParityFixture {
    ParityFixture::standard(
        "page_22_object_fit_position",
        "Page 22: Object Fit & Object Position (`object-contain/cover/fill/none/scale-down`, `object-top-left/center/bottom-right`)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-3 bg-zinc-950",
            vec![
                // Top row: 5 `object-fit` modes with exact `72x72` frames over the shared `144x96` pattern
                ParityNode::row(
                    "w-full gap-6",
                    vec![
                        ParityNode::col(
                            "w-[72px] gap-1.5 items-center",
                            vec![
                                ParityNode::test_image("w-[72px] h-[72px] bg-zinc-900 object-contain"),
                                ParityNode::text("contain", "text-xs font-semibold text-zinc-400"),
                            ],
                        ),
                        ParityNode::col(
                            "w-[72px] gap-1.5 items-center",
                            vec![
                                ParityNode::test_image("w-[72px] h-[72px] bg-zinc-900 object-cover"),
                                ParityNode::text("cover", "text-xs font-semibold text-zinc-400"),
                            ],
                        ),
                        ParityNode::col(
                            "w-[72px] gap-1.5 items-center",
                            vec![
                                ParityNode::test_image("w-[72px] h-[72px] bg-zinc-900 object-fill"),
                                ParityNode::text("fill", "text-xs font-semibold text-zinc-400"),
                            ],
                        ),
                        ParityNode::col(
                            "w-[72px] gap-1.5 items-center",
                            vec![
                                ParityNode::test_image("w-[72px] h-[72px] bg-zinc-900 object-none"),
                                ParityNode::text("none", "text-xs font-semibold text-zinc-400"),
                            ],
                        ),
                        ParityNode::col(
                            "w-[72px] gap-1.5 items-center",
                            vec![
                                ParityNode::test_image("w-[72px] h-[72px] bg-zinc-900 object-scale-down"),
                                ParityNode::text("scale-down", "text-xs font-semibold text-zinc-400"),
                            ],
                        ),
                    ],
                ),
                ParityNode::empty_box("w-full h-[2px] bg-zinc-800"),
                // Bottom row: 3 `object-position` cropped `object-cover` tiles (`144x72` -> exact 1:1 vertical crop)
                ParityNode::row(
                    "w-full gap-3",
                    vec![
                        ParityNode::col(
                            "w-[144px] gap-1.5 items-center",
                            vec![
                                ParityNode::test_image(
                                    "w-[144px] h-[72px] bg-zinc-900 object-cover object-top-left",
                                ),
                                ParityNode::text("object-top-left", "text-xs font-semibold text-zinc-400"),
                            ],
                        ),
                        ParityNode::col(
                            "w-[144px] gap-1.5 items-center",
                            vec![
                                ParityNode::test_image(
                                    "w-[144px] h-[72px] bg-zinc-900 object-cover object-center",
                                ),
                                ParityNode::text("object-center", "text-xs font-semibold text-zinc-400"),
                            ],
                        ),
                        ParityNode::col(
                            "w-[144px] gap-1.5 items-center",
                            vec![
                                ParityNode::test_image(
                                    "w-[144px] h-[72px] bg-zinc-900 object-cover object-bottom-right",
                                ),
                                ParityNode::text("object-bottom-right", "text-xs font-semibold text-zinc-400"),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 23: Complete Overflow (`overflow-visible`, `overflow-clip`, `overflow-x-hidden`),
/// Fractional Position & Inset (`top-1/2 left-1/2`, `inset-x-4 bottom-3`), and Negative `z-index` (`-z-10`).
pub fn page_23_overflow_position_z() -> ParityFixture {
    ParityFixture::standard(
        "page_23_overflow_position_z",
        "Page 23: Overflow, Fractional Position & Negative Z (`overflow-visible/clip/x-hidden`, `top-1/2 left-1/2`, `-z-10`)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-3 bg-zinc-950",
            vec![
                // Top row: `overflow-visible` vs `overflow-clip` vs `overflow-x-hidden`
                ParityNode::row(
                    "w-full gap-4 items-start",
                    vec![
                        ParityNode::col(
                            "w-28 gap-1.5 mr-8",
                            vec![
                                ParityNode::text("overflow-visible", "text-xs font-semibold text-zinc-400"),
                                ParityNode::box_with(
                                    "overflow-visible w-28 h-16 p-2 bg-zinc-900 border border-zinc-700 rounded-xl",
                                    ParityNode::box_with(
                                        "w-36 shrink-0 h-10 px-2 items-center bg-sky-500 rounded-lg",
                                        ParityNode::text("overflows", "text-xs font-bold text-white"),
                                    ),
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "w-28 gap-1.5",
                            vec![
                                ParityNode::text("overflow-clip", "text-xs font-semibold text-zinc-400"),
                                ParityNode::box_with(
                                    "overflow-clip w-28 h-16 p-2 bg-zinc-900 border border-zinc-700 rounded-xl",
                                    ParityNode::empty_box("w-36 shrink-0 h-24 bg-[#F5E027] rounded-lg"),
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "w-28 gap-1.5",
                            vec![
                                ParityNode::text("overflow-x-hidden", "text-xs font-semibold text-zinc-400"),
                                ParityNode::box_with(
                                    "overflow-x-hidden w-28 h-16 p-2 bg-zinc-900 border border-zinc-700 rounded-xl",
                                    ParityNode::empty_box("w-36 shrink-0 h-10 bg-emerald-500 rounded-lg"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Bottom row: fractional `top-1/2 left-1/2` + `inset-x-4 bottom-3` AND negative `-z-10` behind `z-0`/`z-10`
                ParityNode::row(
                    "w-full flex-1 gap-3",
                    vec![
                        ParityNode::stack(
                            "relative isolate flex-1 h-full bg-zinc-900 border border-zinc-800 rounded-2xl",
                            vec![
                                ParityNode::box_with(
                                    "absolute top-3 left-3 px-2 py-0.5 bg-zinc-800 rounded-md",
                                    ParityNode::text("top-1/2 left-1/2", "text-xs font-semibold text-zinc-300"),
                                ),
                                ParityNode::box_with(
                                    "absolute top-1/2 left-1/2 w-20 h-7 items-center justify-center bg-sky-500 rounded-lg z-10",
                                    ParityNode::text("50%, 50%", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "absolute inset-x-4 bottom-3 h-7 items-center justify-center bg-[#F5E027] rounded-lg z-20",
                                    ParityNode::text("inset-x-4 bottom-3", "text-xs font-bold text-[#141416]"),
                                ),
                            ],
                        ),
                        ParityNode::stack(
                            "relative isolate flex-1 h-full bg-zinc-900 border border-zinc-800 rounded-2xl",
                            vec![
                                ParityNode::box_with(
                                    "absolute top-4 left-4 w-24 h-14 p-2 bg-rose-500 rounded-xl -z-10",
                                    ParityNode::text("-z-10", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "absolute top-10 left-12 w-24 h-14 p-2 bg-zinc-700 border border-zinc-500 rounded-xl z-0",
                                    ParityNode::text("z-0", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "absolute top-16 left-20 w-24 h-14 p-2 bg-[#F5E027] rounded-xl z-10",
                                    ParityNode::text("z-10", "text-xs font-bold text-[#141416]"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 19: Box Decoration Break (`box-decoration-clone` vs `box-decoration-slice`).
pub fn page_19_box_decoration() -> ParityFixture {
    ParityFixture::standard(
        "page_19_box_decoration",
        "Page 19: Box Decoration Break (`box-decoration-clone` vs `box-decoration-slice`)",
        97.5,
        ParityNode::col(
            "w-full h-full p-3 gap-2.5 bg-zinc-950",
            vec![
                // Top row: side-by-side 2-line highlight badges (`clone` vs `slice`)
                ParityNode::row(
                    "w-full gap-3",
                    vec![
                        ParityNode::col(
                            "flex-1 p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-2xl",
                            vec![
                                ParityNode::text(
                                    "box-decoration-clone",
                                    "text-xs font-mono font-bold text-zinc-400",
                                ),
                                ParityNode::inline_box(
                                    "Hello\nWorld",
                                    "box-decoration-clone px-2 py-0.5 bg-[#F5E027] text-[#141416] text-xl leading-9 font-bold rounded-md",
                                ),
                                ParityNode::inline_box(
                                    "Cloned\nBorder",
                                    "box-decoration-clone px-2.5 py-0.5 bg-sky-500/20 border border-sky-400 text-sky-200 text-sm leading-7 font-semibold rounded-lg",
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "flex-1 p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-2xl",
                            vec![
                                ParityNode::text(
                                    "box-decoration-slice",
                                    "text-xs font-mono font-bold text-zinc-400",
                                ),
                                ParityNode::inline_box(
                                    "Hello\nWorld",
                                    "box-decoration-slice px-2 py-0.5 bg-[#F5E027] text-[#141416] text-xl leading-9 font-bold rounded-md",
                                ),
                                ParityNode::inline_box(
                                    "Sliced\nBorder",
                                    "box-decoration-slice px-2.5 py-0.5 bg-sky-500/20 border border-sky-400 text-sky-200 text-sm leading-7 font-semibold rounded-lg",
                                ),
                            ],
                        ),
                    ],
                ),
                // Bottom row: 3-line comparison showing middle fragment behavior
                ParityNode::row(
                    "w-full p-3 gap-4 bg-zinc-900 border border-zinc-800 rounded-2xl",
                    vec![
                        ParityNode::col(
                            "flex-1 gap-1",
                            vec![ParityNode::inline_box(
                                "First line\nMiddle row\nFinal line",
                                "box-decoration-clone px-2 py-0.5 bg-emerald-500/25 border border-emerald-400 text-emerald-200 text-xs leading-6 font-semibold rounded-md",
                            )],
                        ),
                        ParityNode::col(
                            "flex-1 gap-1",
                            vec![ParityNode::inline_box(
                                "First line\nMiddle row\nFinal line",
                                "box-decoration-slice px-2 py-0.5 bg-emerald-500/25 border border-emerald-400 text-emerald-200 text-xs leading-6 font-semibold rounded-md",
                            )],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 24: Flex Wrap, Reverse Axes, Basis & Order (`flex-wrap`, `flex-wrap-reverse`,
/// `flex-row-reverse`, `flex-col-reverse`, `basis-*`, `order-*`).
pub fn page_24_flex_wrap_order_basis() -> ParityFixture {
    ParityFixture::standard(
        "page_24_flex_wrap_order_basis",
        "Page 24: Flex Wrap, Reverse Axes, Basis & Order (`flex-wrap/wrap-reverse`, `flex-row/col-reverse`, `basis-*`, `order-*`)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-2.5 bg-zinc-950",
            vec![
                // Top row: `flex-wrap` with `basis-*` + `flex-wrap-reverse`
                ParityNode::row(
                    "w-full gap-2.5 items-stretch",
                    vec![
                        ParityNode::col(
                            "flex-1 p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("wrap + basis", "text-xs font-medium text-zinc-400"),
                                ParityNode::row(
                                    "w-full flex-wrap gap-1.5",
                                    vec![
                                        ParityNode::box_with(
                                            "basis-1/4 h-7 bg-sky-500 rounded-md items-center justify-center",
                                            ParityNode::text("1/4", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "basis-20 h-7 bg-emerald-500 rounded-md items-center justify-center",
                                            ParityNode::text("20", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "basis-[64px] h-7 bg-violet-500 rounded-md items-center justify-center",
                                            ParityNode::text("64", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "basis-1/3 h-7 bg-[#F5E027] rounded-md items-center justify-center",
                                            ParityNode::text("1/3", "text-xs font-semibold text-[#141416]"),
                                        ),
                                        ParityNode::box_with(
                                            "basis-24 h-7 bg-rose-500 rounded-md items-center justify-center",
                                            ParityNode::text("24", "text-xs font-semibold text-white"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "flex-1 p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("wrap-reverse", "text-xs font-medium text-zinc-400"),
                                ParityNode::row(
                                    "w-full flex-wrap-reverse gap-1.5",
                                    vec![
                                        ParityNode::box_with(
                                            "basis-20 h-7 bg-sky-500 rounded-md items-center justify-center",
                                            ParityNode::text("1", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "basis-20 h-7 bg-emerald-500 rounded-md items-center justify-center",
                                            ParityNode::text("2", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "basis-20 h-7 bg-[#F5E027] rounded-md items-center justify-center",
                                            ParityNode::text("3", "text-xs font-semibold text-[#141416]"),
                                        ),
                                        ParityNode::box_with(
                                            "basis-20 h-7 bg-rose-500 rounded-md items-center justify-center",
                                            ParityNode::text("4", "text-xs font-semibold text-white"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Bottom row: `flex-row-reverse` + `order-*` and `flex-col-reverse`
                ParityNode::row(
                    "w-full flex-1 gap-2.5 items-stretch",
                    vec![
                        ParityNode::col(
                            "flex-1 h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("row-reverse + order", "text-xs font-medium text-zinc-400"),
                                ParityNode::row(
                                    "w-full flex-row-reverse gap-1.5",
                                    vec![
                                        ParityNode::box_with(
                                            "w-12 h-8 bg-sky-500 rounded-md items-center justify-center",
                                            ParityNode::text("A", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "w-12 h-8 bg-emerald-500 rounded-md items-center justify-center order-last",
                                            ParityNode::text("B", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "w-12 h-8 bg-[#F5E027] rounded-md items-center justify-center order-first",
                                            ParityNode::text("C", "text-xs font-semibold text-[#141416]"),
                                        ),
                                        ParityNode::box_with(
                                            "w-12 h-8 bg-rose-500 rounded-md items-center justify-center -order-1",
                                            ParityNode::text("D", "text-xs font-semibold text-white"),
                                        ),
                                    ],
                                ),
                                ParityNode::row(
                                    "w-full gap-1.5",
                                    vec![
                                        ParityNode::box_with(
                                            "w-12 h-8 bg-indigo-500 rounded-md items-center justify-center order-3",
                                            ParityNode::text("3", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "w-12 h-8 bg-violet-500 rounded-md items-center justify-center -order-1",
                                            ParityNode::text("-1", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "w-12 h-8 bg-amber-400 rounded-md items-center justify-center order-first",
                                            ParityNode::text("1st", "text-xs font-semibold text-[#141416]"),
                                        ),
                                        ParityNode::box_with(
                                            "w-12 h-8 bg-teal-500 rounded-md items-center justify-center order-last",
                                            ParityNode::text("end", "text-xs font-semibold text-white"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "w-36 h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("col-reverse", "text-xs font-medium text-zinc-400"),
                                ParityNode::col(
                                    "w-full flex-1 flex-col-reverse gap-1.5",
                                    vec![
                                        ParityNode::box_with(
                                            "w-full h-7 bg-sky-500 rounded-md items-center justify-center",
                                            ParityNode::text("1", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "w-full h-7 bg-emerald-500 rounded-md items-center justify-center",
                                            ParityNode::text("2", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "w-full h-7 bg-[#F5E027] rounded-md items-center justify-center",
                                            ParityNode::text("3", "text-xs font-semibold text-[#141416]"),
                                        ),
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

/// Page 25: Flex Grow, Shrink, Shorthands & Multi-Line Alignment (`flex-auto/initial/none`,
/// `grow/grow-0/grow-2`, `shrink/shrink-0`, `justify-around/evenly`, `content-between`, `self-*`).
pub fn page_25_flex_grow_shrink_align() -> ParityFixture {
    ParityFixture::standard(
        "page_25_flex_grow_shrink_align",
        "Page 25: Flex Grow, Shrink & Alignment (`flex-auto/initial/none`, `grow-*`, `shrink-*`, `justify-around/evenly`, `content-*`, `self-*`)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-2 bg-zinc-950",
            vec![
                // Row 1: `flex-none` vs `flex-initial` vs `flex-auto`
                ParityNode::row(
                    "w-full p-1.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::box_with(
                            "flex-none px-3 h-6 bg-zinc-700 rounded-md items-center justify-center",
                            ParityNode::text("none", "text-xs font-semibold text-zinc-200"),
                        ),
                        ParityNode::box_with(
                            "flex-initial px-3 h-6 bg-sky-500 rounded-md items-center justify-center",
                            ParityNode::text("initial", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "flex-auto px-3 h-6 bg-[#F5E027] rounded-md items-center justify-center",
                            ParityNode::text("flex-auto", "text-xs font-semibold text-[#141416]"),
                        ),
                    ],
                ),
                // Row 2: `grow-0` vs `grow` vs `grow-2`
                ParityNode::row(
                    "w-full p-1.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::box_with(
                            "w-16 grow-0 h-6 bg-zinc-700 rounded-md items-center justify-center",
                            ParityNode::text("g-0", "text-xs font-semibold text-zinc-200"),
                        ),
                        ParityNode::box_with(
                            "w-16 grow h-6 bg-emerald-500 rounded-md items-center justify-center",
                            ParityNode::text("grow", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "w-16 grow-2 h-6 bg-violet-500 rounded-md items-center justify-center",
                            ParityNode::text("grow-2", "text-xs font-semibold text-white"),
                        ),
                    ],
                ),
                // Row 3: `shrink-0` vs `shrink` vs `shrink-2` (total base 550px > 442px inner)
                ParityNode::row(
                    "w-full p-1.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::box_with(
                            "w-[150px] shrink-0 h-6 bg-rose-500 rounded-md items-center justify-center",
                            ParityNode::text("shrink-0", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "w-[200px] shrink h-6 bg-sky-500 rounded-md items-center justify-center",
                            ParityNode::text("shrink", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "w-[200px] shrink-2 h-6 bg-amber-400 rounded-md items-center justify-center",
                            ParityNode::text("shrink-2", "text-xs font-semibold text-[#141416]"),
                        ),
                    ],
                ),
                // Row 4: `justify-around`, `justify-evenly`, `self-*`, and `content-between`
                ParityNode::row(
                    "w-full flex-1 gap-2 items-stretch",
                    vec![
                        ParityNode::col(
                            "flex-1 h-full gap-2",
                            vec![
                                ParityNode::row(
                                    "w-full p-1.5 bg-zinc-900 border border-zinc-800 rounded-xl justify-around",
                                    vec![
                                        ParityNode::empty_box("w-12 h-6 bg-sky-500 rounded-md"),
                                        ParityNode::empty_box("w-12 h-6 bg-emerald-500 rounded-md"),
                                        ParityNode::empty_box("w-12 h-6 bg-[#F5E027] rounded-md"),
                                    ],
                                ),
                                ParityNode::row(
                                    "w-full p-1.5 bg-zinc-900 border border-zinc-800 rounded-xl justify-evenly",
                                    vec![
                                        ParityNode::empty_box("w-12 h-6 bg-indigo-500 rounded-md"),
                                        ParityNode::empty_box("w-12 h-6 bg-violet-500 rounded-md"),
                                        ParityNode::empty_box("w-12 h-6 bg-rose-500 rounded-md"),
                                    ],
                                ),
                                ParityNode::row(
                                    "w-full flex-1 p-2 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl items-start",
                                    vec![
                                        ParityNode::empty_box("flex-1 h-6 bg-sky-500 rounded-md self-start"),
                                        ParityNode::empty_box("flex-1 h-6 bg-emerald-500 rounded-md self-center"),
                                        ParityNode::empty_box("flex-1 h-6 bg-[#F5E027] rounded-md self-end"),
                                        ParityNode::empty_box("flex-1 bg-violet-500 rounded-md self-stretch"),
                                    ],
                                ),
                            ],
                        ),
                        ParityNode::row(
                            "w-44 h-full p-2 bg-zinc-900 border border-zinc-800 rounded-xl flex-wrap gap-x-1.5 content-between",
                            vec![
                                ParityNode::empty_box("w-12 h-7 bg-sky-500 rounded-md"),
                                ParityNode::empty_box("w-12 h-7 bg-emerald-500 rounded-md"),
                                ParityNode::empty_box("w-12 h-7 bg-[#F5E027] rounded-md"),
                                ParityNode::empty_box("w-12 h-7 bg-violet-500 rounded-md"),
                                ParityNode::empty_box("w-12 h-7 bg-rose-500 rounded-md"),
                                ParityNode::empty_box("w-12 h-7 bg-amber-400 rounded-md"),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 26: 2D CSS Grid Spans, Explicit Rows & Dense Auto-Flow (`grid-cols-4 grid-rows-3`,
/// `col-span-2`, `col-span-full`, `col-start-2 col-end-4`, `row-span-2`, `grid-flow-dense`, `auto-rows-[48px]`).
pub fn page_26_grid_spans_rows_flow() -> ParityFixture {
    ParityFixture::standard(
        "page_26_grid_spans_rows_flow",
        "Page 26: 2D Grid Spans, Rows & Dense Flow (`grid-cols-4 grid-rows-3`, `col-span-*`, `col-start/end`, `row-span-2`, `grid-flow-dense`, `auto-rows-[48px]`)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-2.5 bg-zinc-950",
            vec![
                // Top panel: 4x3 explicit grid with `col-span-full`, `row-span-2`, `col-start-2 col-end-4`, `col-span-2`
                ParityNode::grid(
                    "w-full h-[146px] grid-cols-4 grid-rows-3 gap-2 p-2.5 bg-zinc-900 border border-zinc-800 rounded-2xl items-stretch",
                    vec![
                        ParityNode::box_with(
                            "col-span-full bg-[#F5E027] rounded-lg items-center justify-center",
                            ParityNode::text("full", "text-xs font-semibold text-[#141416]"),
                        ),
                        ParityNode::box_with(
                            "row-span-2 bg-sky-500 rounded-lg items-center justify-center",
                            ParityNode::text("r2", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "col-start-2 col-end-4 bg-emerald-500 rounded-lg items-center justify-center",
                            ParityNode::text("2..4", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "bg-violet-500 rounded-lg items-center justify-center",
                            ParityNode::text("4", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "col-span-2 bg-rose-500 rounded-lg items-center justify-center",
                            ParityNode::text("c2", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "bg-indigo-500 rounded-lg items-center justify-center",
                            ParityNode::text("6", "text-xs font-semibold text-white"),
                        ),
                    ],
                ),
                // Bottom panel: `grid-cols-4 grid-flow-dense auto-rows-[48px]` demonstrating dense backtracking
                ParityNode::grid(
                    "w-full grid-cols-4 grid-flow-dense auto-rows-[48px] gap-2 p-2.5 bg-zinc-900 border border-zinc-800 rounded-2xl items-stretch",
                    vec![
                        ParityNode::box_with(
                            "col-span-2 bg-sky-500 rounded-lg items-center justify-center",
                            ParityNode::text("1", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "col-span-3 bg-emerald-500 rounded-lg items-center justify-center",
                            ParityNode::text("2", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "bg-[#F5E027] rounded-lg items-center justify-center",
                            ParityNode::text("3", "text-xs font-semibold text-[#141416]"),
                        ),
                        ParityNode::box_with(
                            "bg-violet-500 rounded-lg items-center justify-center",
                            ParityNode::text("4", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "bg-rose-500 rounded-lg items-center justify-center",
                            ParityNode::text("5", "text-xs font-semibold text-white"),
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 27: 2D Grid Alignment & Place Shorthands (`justify-items-*`, `justify-self-*`,
/// `place-content-*`, `place-items-*`, `place-self-*`).
pub fn page_27_place_alignment() -> ParityFixture {
    ParityFixture::standard(
        "page_27_place_alignment",
        "Page 27: 2D Alignment & Place Shorthands (`justify-items-*`, `justify-self-*`, `place-content-*`, `place-items-*`, `place-self-*`)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Top-left: `justify-items-center items-center` + `justify-self-start/end/stretch`
                ParityNode::grid(
                    "w-full h-full grid-cols-2 grid-rows-2 gap-2 p-2.5 bg-zinc-900 border border-zinc-800 rounded-xl justify-items-center items-center",
                    vec![
                        ParityNode::box_with(
                            "w-16 h-8 bg-sky-500 rounded-md items-center justify-center",
                            ParityNode::text("center", "text-xs font-bold text-white"),
                        ),
                        ParityNode::box_with(
                            "w-16 h-8 bg-emerald-500 rounded-md items-center justify-center justify-self-start",
                            ParityNode::text("j-start", "text-xs font-bold text-white"),
                        ),
                        ParityNode::box_with(
                            "w-16 h-8 bg-violet-500 rounded-md items-center justify-center justify-self-end",
                            ParityNode::text("j-end", "text-xs font-bold text-white"),
                        ),
                        ParityNode::box_with(
                            "h-8 bg-[#F5E027] rounded-md items-center justify-center justify-self-stretch",
                            ParityNode::text("j-stretch", "text-xs font-bold text-[#141416]"),
                        ),
                    ],
                ),
                // Top-right: `place-items-end` + `place-self-start/center/stretch`
                ParityNode::grid(
                    "w-full h-full grid-cols-2 grid-rows-2 gap-2 p-2.5 bg-zinc-900 border border-zinc-800 rounded-xl place-items-end",
                    vec![
                        ParityNode::box_with(
                            "w-14 h-8 bg-sky-500 rounded-md items-center justify-center",
                            ParityNode::text("p-end", "text-xs font-bold text-white"),
                        ),
                        ParityNode::box_with(
                            "w-14 h-8 bg-emerald-500 rounded-md items-center justify-center place-self-start",
                            ParityNode::text("s-start", "text-xs font-bold text-white"),
                        ),
                        ParityNode::box_with(
                            "w-14 h-8 bg-rose-500 rounded-md items-center justify-center place-self-center",
                            ParityNode::text("s-ctr", "text-xs font-bold text-white"),
                        ),
                        ParityNode::box_with(
                            "bg-violet-500 rounded-md items-center justify-center place-self-stretch",
                            ParityNode::text("s-str", "text-xs font-bold text-white"),
                        ),
                    ],
                ),
                // Bottom-left: `place-content-center` with fixed 2x2 track block
                ParityNode::grid(
                    "w-full h-full grid-cols-[64px_64px] grid-rows-[36px_36px] gap-2 p-2.5 bg-zinc-900 border border-zinc-800 rounded-xl place-content-center items-stretch",
                    vec![
                        ParityNode::empty_box("bg-sky-500 rounded-md"),
                        ParityNode::empty_box("bg-emerald-500 rounded-md"),
                        ParityNode::empty_box("bg-[#F5E027] rounded-md"),
                        ParityNode::empty_box("bg-violet-500 rounded-md"),
                    ],
                ),
                // Bottom-right: `place-content-between` with fixed 2x2 track block
                ParityNode::grid(
                    "w-full h-full grid-cols-[64px_64px] grid-rows-[36px_36px] p-2.5 bg-zinc-900 border border-zinc-800 rounded-xl place-content-between items-stretch",
                    vec![
                        ParityNode::empty_box("bg-indigo-500 rounded-md"),
                        ParityNode::empty_box("bg-rose-500 rounded-md"),
                        ParityNode::empty_box("bg-amber-400 rounded-md"),
                        ParityNode::empty_box("bg-teal-500 rounded-md"),
                    ],
                ),
            ],
        ),
    )
}
