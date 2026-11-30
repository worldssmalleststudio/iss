//! Parity fixtures Pages 37-43: shadows, inset rings, text shadows, opacity, blend modes,
//! CSS masks, color filters, blur/drop-shadow, and frosted-glass backdrop filters.

use super::{ParityFixture, ParityNode};

/// Page 37: Box Shadows, Colored Shadows, Inset Shadows & Inset Rings (`#106`).
pub fn page_37_shadows_inset_rings() -> ParityFixture {
    ParityFixture::standard(
        "page_37_shadows_inset_rings",
        "Page 37: Box Shadows, Colored Shadows, Inset Shadows & Inset Rings",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Outer drop shadow scale on light surface
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-100 border border-zinc-300 rounded-xl",
                    vec![
                        ParityNode::text("Shadow Scale", "text-xs font-semibold text-zinc-700"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 px-1 items-center justify-around",
                            vec![
                                ParityNode::empty_box("w-7 h-10 bg-white rounded-md shadow-2xs"),
                                ParityNode::empty_box("w-7 h-10 bg-white rounded-md shadow-sm"),
                                ParityNode::empty_box("w-7 h-10 bg-white rounded-md shadow-md"),
                                ParityNode::empty_box("w-7 h-10 bg-white rounded-md shadow-lg"),
                                ParityNode::empty_box("w-7 h-10 bg-white rounded-md shadow-xl"),
                            ],
                        ),
                    ],
                ),
                // Q2: Colored shadows (`shadow-<color>/<alpha>`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Colored Shadows", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-1 items-center justify-around",
                            vec![
                                ParityNode::empty_box(
                                    "w-11 h-11 bg-sky-500 rounded-xl shadow-lg shadow-sky-500/50",
                                ),
                                ParityNode::empty_box(
                                    "w-11 h-11 bg-rose-500 rounded-xl shadow-lg shadow-rose-500/50",
                                ),
                                ParityNode::empty_box(
                                    "w-11 h-11 bg-amber-400 rounded-xl shadow-md shadow-amber-400/50",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Inset shadows (`inset-shadow-sm`, colored `inset-shadow-indigo-500/40`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-100 border border-zinc-300 rounded-xl",
                    vec![
                        ParityNode::text("Inset Shadows", "text-xs font-semibold text-zinc-700"),
                        ParityNode::row(
                            "w-full flex-1 gap-2.5 px-1 items-center justify-around",
                            vec![
                                ParityNode::empty_box(
                                    "w-12 h-11 bg-white rounded-xl inset-shadow-sm",
                                ),
                                ParityNode::empty_box(
                                    "w-12 h-11 bg-indigo-50 rounded-xl inset-shadow-sm inset-shadow-indigo-500/40",
                                ),
                                ParityNode::empty_box(
                                    "w-12 h-11 bg-amber-50 rounded-xl inset-shadow-sm inset-shadow-amber-500/50",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Inset rings & combined outer + inset shadow + ring cards
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Inset Rings & Stacked", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2.5 px-1 items-center justify-around",
                            vec![
                                ParityNode::empty_box(
                                    "w-12 h-11 bg-zinc-800 rounded-xl inset-ring-2 inset-ring-amber-400",
                                ),
                                ParityNode::empty_box(
                                    "w-12 h-11 bg-zinc-800 rounded-xl shadow-lg shadow-sky-500/40 inset-shadow-sm inset-shadow-white/25 inset-ring-2 inset-ring-sky-400",
                                ),
                                ParityNode::empty_box(
                                    "w-12 h-11 bg-zinc-800 rounded-xl shadow-md shadow-violet-500/40 ring-2 ring-violet-400 inset-shadow-sm",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 38: Text Shadows & Real Subtree Opacity (`#107`, `#108`).
pub fn page_38_text_shadow_opacity() -> ParityFixture {
    ParityFixture::standard(
        "page_38_text_shadow_opacity",
        "Page 38: Text Shadows & Subtree Opacity Compositing",
        97.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Text shadow scale on light card
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1 bg-zinc-100 border border-zinc-300 rounded-xl",
                    vec![
                        ParityNode::text("Text Shadow Scale", "text-xs font-semibold text-zinc-600"),
                        ParityNode::text("2xs shadow", "text-sm font-bold text-zinc-900 text-shadow-2xs"),
                        ParityNode::text("sm shadow", "text-sm font-bold text-zinc-900 text-shadow-sm"),
                        ParityNode::text("md shadow", "text-sm font-bold text-zinc-900 text-shadow-md"),
                        ParityNode::text("lg shadow", "text-sm font-bold text-zinc-900 text-shadow-lg"),
                    ],
                ),
                // Q2: Colored text shadows + text-shadow-none
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Colored Text Shadow", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text(
                            "Sky Glow",
                            "text-base font-bold text-white text-shadow-md text-shadow-sky-500/50",
                        ),
                        ParityNode::text(
                            "Rose Glow",
                            "text-base font-bold text-white text-shadow-lg text-shadow-rose-500/60",
                        ),
                        ParityNode::text(
                            "No Shadow",
                            "text-sm font-semibold text-amber-300 text-shadow-lg text-shadow-none",
                        ),
                    ],
                ),
                // Q3: Subtree opacity 100 / 75 / 50 on composite cards
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Opacity 100 / 75 / 50", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::col(
                                    "flex-1 h-full p-1.5 gap-1 bg-sky-500 border-2 border-white rounded-lg opacity-100 items-center justify-center",
                                    vec![
                                        ParityNode::empty_box("w-6 h-3 bg-amber-300 rounded-sm"),
                                        ParityNode::text("100", "text-xs font-bold text-white"),
                                    ],
                                ),
                                ParityNode::col(
                                    "flex-1 h-full p-1.5 gap-1 bg-sky-500 border-2 border-white rounded-lg opacity-75 items-center justify-center",
                                    vec![
                                        ParityNode::empty_box("w-6 h-3 bg-amber-300 rounded-sm"),
                                        ParityNode::text("75", "text-xs font-bold text-white"),
                                    ],
                                ),
                                ParityNode::col(
                                    "flex-1 h-full p-1.5 gap-1 bg-sky-500 border-2 border-white rounded-lg opacity-50 items-center justify-center",
                                    vec![
                                        ParityNode::empty_box("w-6 h-3 bg-amber-300 rounded-sm"),
                                        ParityNode::text("50", "text-xs font-bold text-white"),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Subtree opacity 25 / 10 / 0 on composite cards
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Opacity 25 / 10 / 0", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::col(
                                    "flex-1 h-full p-1.5 gap-1 bg-emerald-500 border-2 border-white rounded-lg opacity-25 items-center justify-center",
                                    vec![
                                        ParityNode::empty_box("w-6 h-3 bg-rose-400 rounded-sm"),
                                        ParityNode::text("25", "text-xs font-bold text-white"),
                                    ],
                                ),
                                ParityNode::col(
                                    "flex-1 h-full p-1.5 gap-1 bg-emerald-500 border-2 border-white rounded-lg opacity-10 items-center justify-center",
                                    vec![
                                        ParityNode::empty_box("w-6 h-3 bg-rose-400 rounded-sm"),
                                        ParityNode::text("10", "text-xs font-bold text-white"),
                                    ],
                                ),
                                ParityNode::col(
                                    "flex-1 h-full p-1.5 gap-1 bg-emerald-500 border-2 border-white rounded-lg opacity-0 items-center justify-center",
                                    vec![
                                        ParityNode::empty_box("w-6 h-3 bg-rose-400 rounded-sm"),
                                        ParityNode::text("0", "text-xs font-bold text-white"),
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

/// Page 39: Background Blend Modes & Mix Blend Modes with Isolation (`#109`, `#110`).
pub fn page_39_blend_modes() -> ParityFixture {
    ParityFixture::standard(
        "page_39_blend_modes",
        "Page 39: Background Blend Modes & Mix Blend Modes (Isolate)",
        98.0,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: bg-blend-multiply / screen / overlay
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("BG Blend A", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-rose-500 bg-linear-to-br from-sky-400 to-amber-300 bg-blend-multiply rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-indigo-600 bg-linear-to-br from-emerald-400 to-rose-400 bg-blend-screen rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-amber-500 bg-linear-to-br from-sky-500 to-violet-600 bg-blend-overlay rounded-lg",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: bg-blend-darken / lighten / difference
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("BG Blend B", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-amber-400 bg-linear-to-r from-sky-500 to-rose-500 bg-blend-darken rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-violet-700 bg-linear-to-r from-emerald-400 to-amber-300 bg-blend-lighten rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-sky-500 bg-linear-to-br from-amber-300 to-rose-500 bg-blend-difference rounded-lg",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: mix-blend-multiply / screen / overlay inside isolate cards
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Mix Blend A", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::stack(
                                    "flex-1 h-full isolate bg-zinc-200 rounded-lg",
                                    vec![
                                        ParityNode::empty_box("absolute top-2 left-2 w-8 h-8 bg-sky-500 rounded-full"),
                                        ParityNode::empty_box(
                                            "absolute top-4 left-5 w-8 h-8 bg-rose-500 rounded-full mix-blend-multiply",
                                        ),
                                    ],
                                ),
                                ParityNode::stack(
                                    "flex-1 h-full isolate bg-zinc-950 rounded-lg",
                                    vec![
                                        ParityNode::empty_box("absolute top-2 left-2 w-8 h-8 bg-sky-500 rounded-full"),
                                        ParityNode::empty_box(
                                            "absolute top-4 left-5 w-8 h-8 bg-rose-500 rounded-full mix-blend-screen",
                                        ),
                                    ],
                                ),
                                ParityNode::stack(
                                    "flex-1 h-full isolate bg-zinc-500 rounded-lg",
                                    vec![
                                        ParityNode::empty_box("absolute top-2 left-2 w-8 h-8 bg-amber-400 rounded-full"),
                                        ParityNode::empty_box(
                                            "absolute top-4 left-5 w-8 h-8 bg-indigo-500 rounded-full mix-blend-overlay",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: mix-blend-difference / exclusion inside isolate cards
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Mix Blend B", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-stretch",
                            vec![
                                ParityNode::stack(
                                    "flex-1 h-full isolate bg-zinc-800 rounded-lg",
                                    vec![
                                        ParityNode::empty_box("absolute top-2 left-3 w-11 h-10 bg-amber-300 rounded-md"),
                                        ParityNode::empty_box(
                                            "absolute top-4 left-8 w-11 h-10 bg-sky-500 rounded-md mix-blend-difference",
                                        ),
                                    ],
                                ),
                                ParityNode::stack(
                                    "flex-1 h-full isolate bg-zinc-800 rounded-lg",
                                    vec![
                                        ParityNode::empty_box("absolute top-2 left-3 w-11 h-10 bg-emerald-400 rounded-md"),
                                        ParityNode::empty_box(
                                            "absolute top-4 left-8 w-11 h-10 bg-rose-500 rounded-md mix-blend-exclusion",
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

/// Page 40: CSS Masking Complete (`#111..#119`: edge/linear/radial/conic fades, luminance, clip, size, position, repeat).
pub fn page_40_masks() -> ParityFixture {
    ParityFixture::standard(
        "page_40_masks",
        "Page 40: CSS Masking (Edge/Linear/Radial/Conic, Luminance, Clip, Size & Repeat)",
        98.0,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Edge fade masks (`mask-b-from-50%`, `mask-r-from-40%`, `mask-x-from-70%`, `mask-y-from-60%`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Edge Fades", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-br from-sky-400 to-indigo-600 rounded-lg mask-b-from-50%",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-br from-emerald-400 to-teal-600 rounded-lg mask-r-from-40%",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-r from-amber-400 to-rose-500 rounded-lg mask-x-from-70%",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-b from-violet-400 to-fuchsia-600 rounded-lg mask-y-from-60%",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: Angled linear, radial, and conic masks
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Linear / Radial / Conic", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-r from-sky-400 to-amber-300 rounded-lg mask-linear-45 mask-linear-from-40% mask-linear-to-90%",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-rose-500 to-violet-500 rounded-lg mask-radial-from-50%",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-emerald-400 to-sky-500 rounded-lg mask-conic-from-50%",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Luminance mask + mask-clip-padding
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Luminance & Clip", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-r from-amber-400 to-rose-500 rounded-lg mask-luminance mask-b-from-white mask-b-from-30% mask-b-to-black",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full p-2 border-4 border-amber-400 bg-sky-500 rounded-lg mask-clip-padding mask-r-from-50%",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: mask-no-repeat + mask-size-[...] + mask-center + mask-repeat
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Size, Pos & Repeat", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-emerald-400 to-cyan-500 rounded-lg mask-radial-from-60% mask-size-[48px_48px] mask-no-repeat mask-center",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-violet-400 to-amber-300 rounded-lg mask-radial-from-55% mask-size-[28px_28px] mask-repeat mask-top-left",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 41: Section 9 Element Color Filters (`#122`, `#123`, `#125`, `#126`, `#127`, `#128`, `#129`).
pub fn page_41_filters_color_matrix() -> ParityFixture {
    ParityFixture::standard(
        "page_41_filters_color_matrix",
        "Page 41: Element Color Filters (Brightness, Contrast, Grayscale, Hue-Rotate, Invert, Saturate & Sepia)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: brightness-50 / brightness-150 / contrast-50 / contrast-150
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Brightness & Contrast", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-sky-500 to-rose-500 rounded-lg brightness-50",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-sky-500 to-rose-500 rounded-lg brightness-150",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-sky-500 to-rose-500 rounded-lg contrast-50",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-sky-500 to-rose-500 rounded-lg contrast-150",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: grayscale / grayscale-50 / sepia
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Grayscale & Sepia", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-r from-emerald-500 via-sky-500 to-rose-500 rounded-lg grayscale",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-r from-emerald-500 via-sky-500 to-rose-500 rounded-lg grayscale-50",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-r from-emerald-500 via-sky-500 to-rose-500 rounded-lg sepia",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: hue-rotate-90 / -hue-rotate-60 / invert
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Hue Rotate & Invert", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-amber-400 via-rose-500 to-indigo-600 rounded-lg hue-rotate-90",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-amber-400 via-rose-500 to-indigo-600 rounded-lg -hue-rotate-60",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-amber-400 via-rose-500 to-indigo-600 rounded-lg invert",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: saturate-0 / saturate-200 / chained brightness-110 contrast-125 saturate-150
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Saturate & Chained", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-teal-400 via-sky-500 to-rose-500 rounded-lg saturate-0",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-teal-400 via-sky-500 to-rose-500 rounded-lg saturate-200",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-teal-400 via-sky-500 to-rose-500 rounded-lg brightness-110 contrast-125 saturate-150",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 42: Section 9 Blur & Shape-Following Drop Shadow (`#120`, `#121`, `#124`).
pub fn page_42_filters_blur_drop_shadow() -> ParityFixture {
    ParityFixture::standard(
        "page_42_filters_blur_drop_shadow",
        "Page 42: Gaussian Blur & Shape-Following Drop Shadows (Colored + Silhouette)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: blur-none / blur-xs / blur-sm / blur-md
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Blur Scale", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-1 items-center justify-around",
                            vec![
                                ParityNode::empty_box("w-8 h-12 bg-sky-500 rounded-md blur-none"),
                                ParityNode::empty_box("w-8 h-12 bg-emerald-500 rounded-md blur-xs"),
                                ParityNode::empty_box("w-8 h-12 bg-amber-400 rounded-md blur-sm"),
                                ParityNode::empty_box("w-8 h-12 bg-rose-500 rounded-md blur-md"),
                            ],
                        ),
                    ],
                ),
                // Q2: drop-shadow-sm / drop-shadow-md / drop-shadow-lg on light surface
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-100 border border-zinc-300 rounded-xl",
                    vec![
                        ParityNode::text("Drop Shadow Scale", "text-xs font-semibold text-zinc-700"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-1 items-center justify-around",
                            vec![
                                ParityNode::empty_box("w-10 h-11 bg-white rounded-lg drop-shadow-sm"),
                                ParityNode::empty_box("w-10 h-11 bg-white rounded-lg drop-shadow-md"),
                                ParityNode::empty_box("w-10 h-11 bg-white rounded-lg drop-shadow-lg"),
                            ],
                        ),
                    ],
                ),
                // Q3: Colored drop shadows (`drop-shadow-sky-500/60`, `drop-shadow-rose-500/70`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Colored Drop Shadow", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-4 px-2 items-center justify-around",
                            vec![
                                ParityNode::empty_box(
                                    "w-12 h-11 bg-sky-500 rounded-full drop-shadow-md drop-shadow-sky-500/60",
                                ),
                                ParityNode::empty_box(
                                    "w-14 h-11 bg-rose-500 rounded-xl drop-shadow-lg drop-shadow-rose-500/70",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Shape-following silhouette drop shadow on transparent wrapper + rounded badge & text
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-100 border border-zinc-300 rounded-xl",
                    vec![
                        ParityNode::text("Alpha Silhouette", "text-xs font-semibold text-zinc-700"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-2 items-center justify-around",
                            vec![
                                ParityNode::box_with(
                                    "p-1 drop-shadow-lg drop-shadow-indigo-600/70",
                                    ParityNode::empty_box("w-11 h-11 bg-indigo-500 rounded-full"),
                                ),
                                ParityNode::box_with(
                                    "p-1 drop-shadow-md drop-shadow-sky-500/60",
                                    ParityNode::text("ISS", "text-lg font-bold text-zinc-900"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 43: Section 9 Backdrop Filters & Frosted Glass (`#130..#139`).
pub fn page_43_backdrop_filters_glass() -> ParityFixture {
    ParityFixture::standard(
        "page_43_backdrop_filters_glass",
        "Page 43: Backdrop Filters & Frosted Glass (Blur, Matrix, Opacity & Saturated Glass)",
        98.0,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: backdrop-blur-xs / sm / md over striped vibrant backdrop
                ParityNode::stack(
                    "w-full h-full isolate rounded-xl overflow-hidden bg-linear-to-r from-rose-500 via-amber-400 to-sky-500",
                    vec![
                        ParityNode::empty_box("absolute top-3 left-4 w-10 h-24 bg-indigo-700 rounded-md"),
                        ParityNode::empty_box("absolute top-4 right-5 w-12 h-22 bg-emerald-500 rounded-full"),
                        ParityNode::row(
                            "absolute inset-0 p-2.5 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-white/20 border border-white/30 rounded-lg backdrop-blur-xs",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-white/20 border border-white/30 rounded-lg backdrop-blur-sm",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-white/20 border border-white/30 rounded-lg backdrop-blur-md",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: backdrop-brightness-75 / 125 / backdrop-contrast-125
                ParityNode::stack(
                    "w-full h-full isolate rounded-xl overflow-hidden bg-linear-to-br from-emerald-500 via-sky-500 to-violet-600",
                    vec![
                        ParityNode::empty_box("absolute top-3 left-6 w-28 h-8 bg-amber-300 rounded-md"),
                        ParityNode::empty_box("absolute bottom-3 right-4 w-24 h-8 bg-rose-500 rounded-md"),
                        ParityNode::row(
                            "absolute inset-0 p-2.5 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full border border-white/30 rounded-lg backdrop-brightness-75",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border border-white/30 rounded-lg backdrop-brightness-125",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border border-white/30 rounded-lg backdrop-contrast-125",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: backdrop-grayscale / backdrop-hue-rotate-90 / backdrop-invert / backdrop-invert backdrop-opacity-50
                ParityNode::stack(
                    "w-full h-full isolate rounded-xl overflow-hidden bg-linear-to-r from-amber-400 via-rose-500 to-indigo-600",
                    vec![
                        ParityNode::empty_box("absolute top-4 left-3 w-44 h-6 bg-emerald-400 rounded-full"),
                        ParityNode::row(
                            "absolute inset-0 p-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full border border-white/30 rounded-md backdrop-grayscale",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border border-white/30 rounded-md backdrop-hue-rotate-90",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border border-white/30 rounded-md backdrop-invert",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border border-white/30 rounded-md backdrop-invert backdrop-opacity-50",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Combined frosted-glass card (`bg-white/20 backdrop-blur-md backdrop-saturate-150 border border-white/30 rounded-xl`) + backdrop-sepia
                ParityNode::stack(
                    "w-full h-full isolate rounded-xl overflow-hidden bg-linear-to-br from-sky-500 via-fuchsia-500 to-amber-400",
                    vec![
                        ParityNode::empty_box("absolute top-2 left-3 w-16 h-16 bg-emerald-400 rounded-full"),
                        ParityNode::empty_box("absolute bottom-2 right-3 w-16 h-16 bg-indigo-700 rounded-lg"),
                        ParityNode::row(
                            "absolute inset-0 p-2.5 gap-2 items-stretch",
                            vec![
                                ParityNode::col(
                                    "flex-1 h-full p-2 gap-1 bg-white/20 backdrop-blur-md backdrop-saturate-150 border border-white/30 rounded-xl justify-center",
                                    vec![
                                        ParityNode::text("Glass", "text-sm font-bold text-white"),
                                        ParityNode::text("Blur + Sat", "text-xs text-white/90"),
                                    ],
                                ),
                                ParityNode::empty_box(
                                    "w-14 h-full bg-white/10 backdrop-sepia border border-white/30 rounded-xl",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}
