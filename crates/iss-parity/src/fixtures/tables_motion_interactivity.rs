//! Parity fixtures Pages 44-53: tables, 2D/3D transforms, zoom, animations/transitions,
//! SVG, accessibility (`sr-only`), interactivity, scroll/snap, cursor/pointer-events, and kitchen-sink stress.

use iss::{SvgFillRule, SvgLineCap, SvgLineJoin, SvgScene};
use super::{ParityFixture, ParityNode};

/// Page 44: Section 10 Tables (`#140..#143`: `border-collapse`, `border-separate`,
/// `border-spacing-*`, `table-fixed`, `table-auto`, `caption-top`, `caption-bottom`).
pub fn page_44_tables() -> ParityFixture {
    ParityFixture::standard(
        "page_44_tables",
        "Page 44: Tables (Fixed/Auto Layout, Collapse/Separate Borders, Border Spacing & Captions)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: table-fixed + border-collapse + caption-top
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::table(
                            "w-full table-fixed border-collapse caption-top",
                            Some((
                                "caption-top pb-1.5 text-left",
                                ParityNode::text("Fixed Top", "text-xs font-semibold text-sky-400"),
                            )),
                            vec![
                                ParityNode::table_row(
                                    "bg-zinc-800",
                                    vec![
                                        ParityNode::table_header("border border-zinc-600 p-1.5 text-left", ParityNode::empty_box("w-8 h-2.5 bg-sky-400 rounded-sm")),
                                        ParityNode::table_header("border border-zinc-600 p-1.5 text-left", ParityNode::empty_box("w-8 h-2.5 bg-indigo-400 rounded-sm")),
                                        ParityNode::table_header("border border-zinc-600 p-1.5 text-left", ParityNode::empty_box("w-8 h-2.5 bg-violet-400 rounded-sm")),
                                    ],
                                ),
                                ParityNode::table_row(
                                    "bg-zinc-900",
                                    vec![
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("A1", "text-xs text-zinc-200")),
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("B1", "text-xs text-zinc-200")),
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("C1", "text-xs text-zinc-200")),
                                    ],
                                ),
                                ParityNode::table_row(
                                    "bg-zinc-950",
                                    vec![
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("A2", "text-xs text-zinc-300")),
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("B2", "text-xs text-zinc-300")),
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("C2", "text-xs text-zinc-300")),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: table-auto + border-collapse + caption-bottom
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::table(
                            "w-full table-auto border-collapse caption-bottom",
                            Some((
                                "caption-bottom pt-1.5 text-left",
                                ParityNode::text("Auto Bottom", "text-xs font-semibold text-emerald-400"),
                            )),
                            vec![
                                ParityNode::table_row(
                                    "bg-zinc-800",
                                    vec![
                                        ParityNode::table_header("border border-zinc-600 p-1.5 text-left", ParityNode::empty_box("w-4 h-2.5 bg-emerald-400 rounded-sm")),
                                        ParityNode::table_header("border border-zinc-600 p-1.5 text-left", ParityNode::empty_box("w-20 h-2.5 bg-teal-400 rounded-sm")),
                                        ParityNode::table_header("border border-zinc-600 p-1.5 text-left", ParityNode::empty_box("w-5 h-2.5 bg-cyan-400 rounded-sm")),
                                    ],
                                ),
                                ParityNode::table_row(
                                    "bg-zinc-900",
                                    vec![
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("1", "text-xs text-zinc-200")),
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("Auto Wide", "text-xs text-zinc-200")),
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("Y", "text-xs text-emerald-300")),
                                    ],
                                ),
                                ParityNode::table_row(
                                    "bg-zinc-950",
                                    vec![
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("2", "text-xs text-zinc-300")),
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("Measured", "text-xs text-zinc-300")),
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("Y", "text-xs text-emerald-300")),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: border-separate + border-spacing-2 (8px uniform)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Spacing-2", "text-xs font-semibold text-amber-400"),
                        ParityNode::table(
                            "w-full table-fixed border-separate border-spacing-2 bg-zinc-950 border border-zinc-700",
                            None,
                            vec![
                                ParityNode::table_row(
                                    "",
                                    vec![
                                        ParityNode::table_cell("bg-sky-600 border border-sky-400 p-1.5", ParityNode::empty_box("w-full h-3 bg-sky-300/40 rounded-sm")),
                                        ParityNode::table_cell("bg-indigo-600 border border-indigo-400 p-1.5", ParityNode::empty_box("w-full h-3 bg-indigo-300/40 rounded-sm")),
                                    ],
                                ),
                                ParityNode::table_row(
                                    "",
                                    vec![
                                        ParityNode::table_cell("bg-emerald-600 border border-emerald-400 p-1.5", ParityNode::empty_box("w-full h-3 bg-emerald-300/40 rounded-sm")),
                                        ParityNode::table_cell("bg-violet-600 border border-violet-400 p-1.5", ParityNode::empty_box("w-full h-3 bg-violet-300/40 rounded-sm")),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: border-separate + border-spacing-x-3 border-spacing-y-1 (12px x 4px)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Spacing X-3 Y-1", "text-xs font-semibold text-rose-400"),
                        ParityNode::table(
                            "w-full table-fixed border-separate border-spacing-x-3 border-spacing-y-1 bg-zinc-950 border border-zinc-700",
                            None,
                            vec![
                                ParityNode::table_row(
                                    "",
                                    vec![
                                        ParityNode::table_cell("bg-rose-600 border border-rose-400 p-1.5", ParityNode::empty_box("w-full h-3 bg-rose-300/40 rounded-sm")),
                                        ParityNode::table_cell("bg-amber-600 border border-amber-400 p-1.5", ParityNode::empty_box("w-full h-3 bg-amber-300/40 rounded-sm")),
                                    ],
                                ),
                                ParityNode::table_row(
                                    "",
                                    vec![
                                        ParityNode::table_cell("bg-teal-600 border border-teal-400 p-1.5", ParityNode::empty_box("w-full h-3 bg-teal-300/40 rounded-sm")),
                                        ParityNode::table_cell("bg-cyan-600 border border-cyan-400 p-1.5", ParityNode::empty_box("w-full h-3 bg-cyan-300/40 rounded-sm")),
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

/// Page 45: Section 12 2D Transforms (`#153..#157`, `#159`: `translate`, `rotate`, `scale`,
/// `skew`, `transform-origin`, and CSS Transforms Level 2 composition).
pub fn page_45_transforms_2d() -> ParityFixture {
    ParityFixture::standard(
        "page_45_transforms_2d",
        "Page 45: 2D Transforms (Translate, Rotate, Scale, Skew, Origins & Composition)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: translate-x-4, -translate-y-2, translate-1/2
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Translate", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-4 px-2 items-center justify-around",
                            vec![
                                ParityNode::box_with(
                                    "w-10 h-10 bg-zinc-800 rounded-md",
                                    ParityNode::empty_box("w-10 h-10 bg-sky-500 rounded-md translate-x-4"),
                                ),
                                ParityNode::box_with(
                                    "w-10 h-10 bg-zinc-800 rounded-md",
                                    ParityNode::empty_box("w-10 h-10 bg-emerald-500 rounded-md -translate-y-2"),
                                ),
                                ParityNode::box_with(
                                    "w-10 h-10 bg-zinc-800 rounded-md",
                                    ParityNode::empty_box("w-10 h-10 bg-amber-400 rounded-md translate-1/2"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: rotate-12, -rotate-45, origin-top-left, origin-bottom-right, origin-center
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Rotate & Origin", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-2 items-center justify-around",
                            vec![
                                ParityNode::empty_box("w-9 h-9 bg-sky-500 rounded-md rotate-12 origin-center"),
                                ParityNode::empty_box("w-9 h-9 bg-rose-500 rounded-md -rotate-45 origin-center"),
                                ParityNode::empty_box("w-9 h-9 bg-emerald-500 rounded-md rotate-12 origin-top-left"),
                                ParityNode::empty_box("w-9 h-9 bg-violet-500 rounded-md -rotate-12 origin-bottom-right"),
                            ],
                        ),
                    ],
                ),
                // Q3: scale-75, scale-110, scale-x-125
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Scale", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-4 px-2 items-center justify-around",
                            vec![
                                ParityNode::empty_box("w-10 h-10 bg-sky-500 rounded-lg scale-75"),
                                ParityNode::empty_box("w-10 h-10 bg-emerald-500 rounded-lg scale-110"),
                                ParityNode::empty_box("w-10 h-10 bg-amber-400 rounded-lg scale-x-125"),
                            ],
                        ),
                    ],
                ),
                // Q4: skew-x-12, -skew-y-6, combined translate-x-2 rotate-6 scale-95
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Skew & Combined", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-4 px-2 items-center justify-around",
                            vec![
                                ParityNode::empty_box("w-10 h-10 bg-fuchsia-500 rounded-md skew-x-12"),
                                ParityNode::empty_box("w-10 h-10 bg-cyan-500 rounded-md -skew-y-6"),
                                ParityNode::empty_box(
                                    "w-10 h-10 bg-indigo-500 rounded-md translate-x-2 rotate-6 scale-95",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 46: Section 12 3D Transforms & CSS Zoom (`#150..#152`, `#153`, `#158`, `#160`:
/// `perspective-*`, `perspective-origin-*`, `rotate-x/y-*`, `transform-3d`,
/// `backface-visible/hidden`, and CSS `zoom`).
pub fn page_46_transforms_3d_zoom() -> ParityFixture {
    ParityFixture::standard(
        "page_46_transforms_3d_zoom",
        "Page 46: 3D Perspective, Rotate-X/Y, Backface Culling & CSS Zoom",
        98.0,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: perspective-near + perspective-origin-center + rotate-x-30 / rotate-y-35 + transform-3d
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("3D Perspective Center", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-4 px-2 items-center justify-around perspective-near perspective-origin-center",
                            vec![
                                ParityNode::box_with(
                                    "w-14 h-12 bg-sky-500 border-2 border-sky-300 rounded-lg items-center justify-center transform-3d rotate-x-30",
                                    ParityNode::text("RX", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-14 h-12 bg-emerald-500 border-2 border-emerald-300 rounded-lg items-center justify-center transform-3d rotate-y-35",
                                    ParityNode::text("RY", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: perspective-normal + perspective-origin-top-left + rotate-y-35 / -rotate-x-30
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Perspective Top-Left", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-4 px-2 items-center justify-around perspective-normal perspective-origin-top-left",
                            vec![
                                ParityNode::box_with(
                                    "w-14 h-12 bg-violet-500 border-2 border-violet-300 rounded-lg items-center justify-center transform-3d rotate-y-35",
                                    ParityNode::text("TL", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-14 h-12 bg-amber-500 border-2 border-amber-300 rounded-lg items-center justify-center transform-3d -rotate-x-30",
                                    ParityNode::text("-X", "text-xs font-bold text-zinc-950"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: backface-visible vs backface-hidden (`rotate-y-180 backface-hidden` culled!)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Backface Visibility", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-4 px-2 items-center justify-around perspective-normal",
                            vec![
                                ParityNode::box_with(
                                    "w-16 h-12 bg-zinc-800 border border-zinc-700 rounded-lg items-center justify-center",
                                    ParityNode::box_with(
                                        "w-14 h-10 bg-rose-500 rounded-md items-center justify-center rotate-y-180 backface-visible",
                                        ParityNode::text("VIS", "text-xs font-bold text-white"),
                                    ),
                                ),
                                ParityNode::box_with(
                                    "w-16 h-12 bg-zinc-800 border border-zinc-700 rounded-lg items-center justify-center",
                                    ParityNode::box_with(
                                        "w-14 h-10 bg-sky-500 rounded-md items-center justify-center rotate-y-180 backface-hidden",
                                        ParityNode::text("HID", "text-xs font-bold text-white"),
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: CSS `zoom` cards (zoom-75, zoom-normal, zoom-125)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("CSS Zoom", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 px-1 items-center justify-around",
                            vec![
                                ParityNode::box_with(
                                    "w-12 h-10 bg-sky-500 rounded-md items-center justify-center zoom-75",
                                    ParityNode::text("75", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-12 h-10 bg-emerald-500 rounded-md items-center justify-center zoom-normal",
                                    ParityNode::text("100", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-12 h-10 bg-amber-500 rounded-md items-center justify-center zoom-125",
                                    ParityNode::text("125", "text-xs font-bold text-zinc-950"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 47: Section 11 Transitions & Animation (`#144..#149`: `animate-spin`, `animate-pulse`,
/// `animate-ping`, `animate-bounce`, plus cubic-bezier interpolated `transition-all duration-400 ease-in-out`).
pub fn page_47_animations_transitions() -> ParityFixture {
    ParityFixture::standard(
        "page_47_animations_transitions",
        "Page 47: Keyframe Animations (Spin/Pulse/Ping/Bounce) & Cubic-Bezier Transitions",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: animate-spin mid-frame snapshots at t=0.125s (45deg) & t=0.25s (90deg)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("animate-spin (0.125s / 0.25s)", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-6 px-2 items-center justify-around",
                            vec![
                                ParityNode::animated_box(
                                    "w-12 h-12 bg-sky-500 border-t-4 border-white rounded-lg items-center justify-center animate-spin",
                                    0.125,
                                    Some(ParityNode::text("45", "text-xs font-bold text-white")),
                                ),
                                ParityNode::animated_box(
                                    "w-12 h-12 bg-violet-500 border-t-4 border-amber-300 rounded-lg items-center justify-center animate-spin",
                                    0.25,
                                    Some(ParityNode::text("90", "text-xs font-bold text-white")),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: animate-pulse (t=1.0s) & animate-ping (t=0.5s)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("animate-pulse & animate-ping", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-4 px-2 items-center justify-around",
                            vec![
                                ParityNode::animated_box(
                                    "w-16 h-12 bg-emerald-500 rounded-lg items-center justify-center animate-pulse",
                                    1.0,
                                    Some(ParityNode::text("50%", "text-xs font-bold text-white")),
                                ),
                                ParityNode::animated_box(
                                    "w-10 h-10 bg-sky-400 rounded-full animate-ping",
                                    0.5,
                                    None,
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: animate-bounce (t=0.25s) alongside static reference
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("animate-bounce (0.25s)", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-5 px-2 items-center justify-around",
                            vec![
                                ParityNode::box_with(
                                    "w-12 h-12 bg-zinc-800 border border-zinc-700 rounded-lg items-center justify-center animate-none",
                                    ParityNode::text("REF", "text-xs font-bold text-zinc-400"),
                                ),
                                ParityNode::animated_box(
                                    "w-12 h-12 bg-amber-500 rounded-lg items-center justify-center animate-bounce",
                                    0.25,
                                    Some(ParityNode::text("BNC", "text-xs font-bold text-zinc-950")),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: cubic-bezier interpolated transition cards (`transition-all duration-400 ease-in-out` at t=200ms)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("transition-all (200ms / 400ms)", "text-xs font-semibold text-zinc-400"),
                        ParityNode::col(
                            "w-full flex-1 gap-2 justify-center",
                            vec![
                                ParityNode::transition_box(
                                    "w-16 h-8 bg-sky-500 rounded-sm opacity-100 transition-all duration-400 ease-in-out",
                                    "w-44 h-8 bg-emerald-500 rounded-xl opacity-75 transition-all duration-400 ease-in-out",
                                    200.0,
                                    None,
                                ),
                                ParityNode::transition_box(
                                    "w-20 h-8 bg-rose-500 rounded-md transition-all duration-400 ease-out",
                                    "w-44 h-8 bg-amber-400 rounded-2xl transition-all duration-400 ease-out",
                                    200.0,
                                    None,
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 48: Section 14 SVG (`#181..#183`: `fill-*`, `stroke-*`, `stroke-<n>` / `stroke-[3px]`).
pub fn page_48_svg_fill_stroke() -> ParityFixture {
    let circle_scene = SvgScene::new(24.0, 24.0).circle(12.0, 12.0, 9.0);
    let rrect_scene = SvgScene::new(24.0, 24.0).rounded_rect(3.0, 4.0, 18.0, 16.0, 3.0, 3.0);
    let star_scene = SvgScene::new(24.0, 24.0).polygon(vec![
        (12.0, 2.0),
        (15.0, 9.0),
        (22.0, 9.0),
        (16.5, 13.5),
        (18.5, 21.0),
        (12.0, 16.5),
        (5.5, 21.0),
        (7.5, 13.5),
        (2.0, 9.0),
        (9.0, 9.0),
    ]);
    let check_path = SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .line_join(SvgLineJoin::Round)
        .path("M4 12 L10 18 L20 6");
    let wave_path = SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .path("M3 16 C7 4, 11 4, 12 12 Q16 20, 21 8");
    let diamond_scene = SvgScene::new(24.0, 24.0)
        .line_join(SvgLineJoin::Miter)
        .polygon(vec![(12.0, 3.0), (21.0, 12.0), (12.0, 21.0), (3.0, 12.0)]);
    let shield_path = SvgScene::new(24.0, 24.0)
        .line_join(SvgLineJoin::Round)
        .path("M12 3 L20 6 V12 C20 16.8 16.4 20.2 12 21.5 C7.6 20.2 4 16.8 4 12 V6 Z");
    let tri_scene = SvgScene::new(24.0, 24.0)
        .line_join(SvgLineJoin::Round)
        .polygon(vec![(12.0, 3.0), (21.0, 19.0), (3.0, 19.0)]);
    let spark_scene = SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .line_join(SvgLineJoin::Round)
        .polyline(vec![
            (2.0, 18.0),
            (7.0, 11.0),
            (12.0, 15.0),
            (17.0, 6.0),
            (22.0, 9.0),
        ]);
    let ring_path = SvgScene::new(24.0, 24.0)
        .fill_rule(SvgFillRule::EvenOdd)
        .circle(12.0, 12.0, 9.0)
        .line(7.0, 12.0, 17.0, 12.0);
    // Real W3C SVG 2 elliptical arc path with compact flag grammar (`11`, `00`)
    let moon_arc_path = SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .line_join(SvgLineJoin::Round)
        .path("M21 12.79A9 9 0 1111.21 3 7 7 0 0021 12.79z");

    ParityFixture::standard(
        "page_48_svg_fill_stroke",
        "Page 48: SVG Fill, Stroke Color & Stroke Width",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Fill utilities (`fill-sky-500`, `fill-amber-400/70`, `fill-current`, `stroke-none`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("SVG Fill & Alpha", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-1 items-center justify-around",
                            vec![
                                ParityNode::svg(circle_scene.clone(), "w-12 h-12 fill-sky-500 stroke-none"),
                                ParityNode::svg(rrect_scene.clone(), "w-12 h-12 fill-amber-400/70 stroke-slate-900 stroke-2"),
                                ParityNode::svg(star_scene.clone(), "w-12 h-12 text-rose-400 fill-current stroke-none"),
                            ],
                        ),
                    ],
                ),
                // Q2: Stroke-only icons (`fill-none`, `stroke-emerald-500`, `stroke-1`, `stroke-2`, `stroke-[3px]`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Stroke Widths (1 / 2 / 3px)", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-1 items-center justify-around",
                            vec![
                                ParityNode::svg(check_path, "w-12 h-12 fill-none stroke-emerald-500 stroke-1"),
                                ParityNode::svg(wave_path, "w-12 h-12 fill-none stroke-sky-400 stroke-2"),
                                ParityNode::svg(diamond_scene, "w-12 h-12 fill-none stroke-amber-400 stroke-[3px]"),
                            ],
                        ),
                    ],
                ),
                // Q3: Simultaneous fill + stroke + polyline
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Combined Fill + Stroke", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-1 items-center justify-around",
                            vec![
                                ParityNode::svg(shield_path, "w-12 h-12 fill-violet-500 stroke-white stroke-2"),
                                ParityNode::svg(tri_scene, "w-12 h-12 fill-emerald-500/80 stroke-slate-900 stroke-[3px]"),
                                ParityNode::svg(spark_scene, "w-12 h-12 fill-none stroke-rose-400 stroke-2"),
                            ],
                        ),
                    ],
                ),
                // Q4: Inherited `fill-current`, `fill-transparent`, arbitrary hex fill/stroke
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Current, Transparent & Hex", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-1 items-center justify-around text-cyan-400",
                            vec![
                                ParityNode::svg(ring_path, "w-12 h-12 fill-current stroke-slate-900 stroke-1"),
                                ParityNode::svg(moon_arc_path, "w-12 h-12 fill-transparent stroke-indigo-400 stroke-2"),
                                ParityNode::svg(rrect_scene, "w-12 h-12 fill-[#f59e0b] stroke-[#0f172a] stroke-2"),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 49: Section 15 Accessibility (`#184` `forced-color-adjust-*` + `sr-only` / `not-sr-only`
/// + responsive `sr-only sm:not-sr-only`).
pub fn page_49_accessibility_sr_only() -> ParityFixture {
    ParityFixture::standard(
        "page_49_accessibility_sr_only",
        "Page 49: Accessibility (sr-only, not-sr-only, sm:not-sr-only & forced-color-adjust)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: `sr-only` leaves zero visible pixels and zero layout shift between A & B
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("sr-only Zero Footprint", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-center",
                            vec![
                                ParityNode::box_with(
                                    "px-3 py-1.5 bg-sky-500 rounded-md",
                                    ParityNode::text("Left", "text-xs font-bold text-white"),
                                ),
                                ParityNode::text("Hidden screen reader label", "sr-only"),
                                ParityNode::box_with(
                                    "w-20 h-10 bg-rose-500 sr-only",
                                    ParityNode::text("Secret", "text-xs text-white"),
                                ),
                                ParityNode::box_with(
                                    "px-3 py-1.5 bg-emerald-500 rounded-md",
                                    ParityNode::text("Right", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: `not-sr-only` restores visibility cleanly
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("not-sr-only Restored", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-center",
                            vec![
                                ParityNode::box_with(
                                    "sr-only not-sr-only px-3 py-1.5 bg-violet-500 rounded-md",
                                    ParityNode::text("Shown", "text-xs font-bold text-white"),
                                ),
                                ParityNode::text(
                                    "Visible Text",
                                    "sr-only not-sr-only text-xs font-semibold text-sky-300",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Responsive `sr-only sm:not-sr-only` (480px hidden vs 720px visible)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("sr-only sm:not-sr-only", "text-xs font-semibold text-zinc-400"),
                        ParityNode::col(
                            "w-full flex-1 gap-2 justify-center",
                            vec![
                                ParityNode::viewport_scope(
                                    480.0,
                                    ParityNode::row(
                                        "w-full gap-2 items-center",
                                        vec![
                                            ParityNode::box_with(
                                                "px-2 py-1 bg-zinc-800 border border-zinc-700 rounded-md",
                                                ParityNode::text("Base", "text-xs font-semibold text-zinc-300"),
                                            ),
                                            ParityNode::text(
                                                "Settings",
                                                "sr-only sm:not-sr-only text-xs font-semibold text-amber-300",
                                            ),
                                            ParityNode::box_with(
                                                "w-3 h-3 bg-sky-400 rounded-full",
                                                ParityNode::text("", "text-xs"),
                                            ),
                                        ],
                                    ),
                                ),
                                ParityNode::viewport_scope(
                                    720.0,
                                    ParityNode::row(
                                        "w-full gap-2 items-center",
                                        vec![
                                            ParityNode::box_with(
                                                "px-2 py-1 bg-zinc-800 border border-zinc-700 rounded-md",
                                                ParityNode::text("SM+", "text-xs font-semibold text-zinc-300"),
                                            ),
                                            ParityNode::text(
                                                "Settings",
                                                "sr-only sm:not-sr-only text-xs font-semibold text-emerald-400",
                                            ),
                                            ParityNode::box_with(
                                                "w-3 h-3 bg-emerald-400 rounded-full",
                                                ParityNode::text("", "text-xs"),
                                            ),
                                        ],
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: `forced-color-adjust-none` & `forced-color-adjust-auto`
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("forced-color-adjust", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2.5 items-center justify-around",
                            vec![
                                ParityNode::box_with(
                                    "px-3 py-2 bg-amber-500 border-2 border-amber-300 rounded-lg forced-color-adjust-none",
                                    ParityNode::text("None", "text-xs font-bold text-zinc-950"),
                                ),
                                ParityNode::box_with(
                                    "px-3 py-2 bg-indigo-500 border-2 border-indigo-300 rounded-lg forced-color-adjust-auto",
                                    ParityNode::text("Auto", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 50: Section 13 Interactivity Controls (`#161 accent-color`, `#162 appearance`,
/// `#163 caret-color`, `#164 color-scheme`, `#166 field-sizing`, `#168 resize`, `#179 user-select`).
pub fn page_50_interactivity_controls() -> ParityFixture {
    let check_icon = SvgScene::new(16.0, 16.0).path("M3.5 8.5L6.5 11.5L12.5 4.5");
    ParityFixture::standard(
        "page_50_interactivity_controls",
        "Page 50: Interactivity Controls (accent, appearance, caret, scheme, field-sizing, resize & select)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2 bg-zinc-950 items-stretch",
            vec![
                // Q1: `accent-sky-500`, `accent-emerald-500`, `appearance-none` custom checkboxes & radios
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Accent", "text-xs font-semibold text-zinc-400"),
                        ParityNode::col(
                            "w-full flex-1 gap-2.5 justify-center",
                            vec![
                                ParityNode::row(
                                    "w-full gap-2.5 items-center",
                                    vec![
                                        ParityNode::box_with(
                                            "w-5 h-5 bg-sky-500 rounded-sm items-center justify-center accent-sky-500 appearance-none",
                                            ParityNode::svg(check_icon.clone(), "w-3.5 h-3.5 fill-none stroke-white stroke-2"),
                                        ),
                                        ParityNode::text("Sky", "text-xs font-medium text-zinc-200 select-none"),
                                    ],
                                ),
                                ParityNode::row(
                                    "w-full gap-2.5 items-center",
                                    vec![
                                        ParityNode::box_with(
                                            "w-5 h-5 bg-emerald-500 rounded-full items-center justify-center accent-emerald-500 appearance-none",
                                            ParityNode::empty_box("w-2 h-2 bg-white rounded-full"),
                                        ),
                                        ParityNode::text("Emerald", "text-xs font-medium text-zinc-200 select-none"),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: `caret-rose-500`, `field-sizing-content`, `field-sizing-fixed`, `appearance-none`
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Caret & Field", "text-xs font-semibold text-zinc-400"),
                        ParityNode::col(
                            "w-full flex-1 gap-2 justify-center",
                            vec![
                                ParityNode::row(
                                    "w-full px-2.5 py-1.5 bg-zinc-950 border border-rose-500/70 rounded-md items-center gap-1 caret-rose-500 field-sizing-fixed appearance-none",
                                    vec![
                                        ParityNode::text("Rose", "text-xs font-mono text-zinc-100 select-text"),
                                        ParityNode::empty_box("w-0.5 h-3.5 bg-rose-500"),
                                    ],
                                ),
                                ParityNode::row(
                                    "px-2.5 py-1.5 bg-zinc-800 border border-zinc-700 rounded-md items-center caret-amber-400 field-sizing-content",
                                    vec![
                                        ParityNode::text("Content", "text-xs font-medium text-amber-300 select-all"),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: `scheme-dark`, `scheme-light`
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Color Scheme", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-center",
                            vec![
                                ParityNode::col(
                                    "flex-1 p-2.5 gap-1.5 bg-zinc-950 border border-zinc-700 rounded-lg scheme-dark",
                                    vec![
                                        ParityNode::text("Dark", "text-xs font-bold text-white"),
                                        ParityNode::empty_box("w-full h-2 bg-sky-500 rounded-sm"),
                                    ],
                                ),
                                ParityNode::col(
                                    "flex-1 p-2.5 gap-1.5 bg-zinc-100 border border-zinc-300 rounded-lg scheme-light",
                                    vec![
                                        ParityNode::text("Light", "text-xs font-bold text-zinc-900"),
                                        ParityNode::empty_box("w-full h-2 bg-emerald-500 rounded-sm"),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: `resize-none`, `resize`, `resize-x`, `resize-y`, `select-none/text/all/auto`
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Resize & Select", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-zinc-800 border border-zinc-700 rounded-md items-center justify-center resize-none select-none",
                                    ParityNode::text("None", "text-xs font-medium text-zinc-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-zinc-800 border border-sky-500/40 rounded-md items-center justify-center resize-y select-text",
                                    ParityNode::text("Text", "text-xs font-medium text-sky-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-zinc-800 border border-emerald-500/40 rounded-md items-center justify-center resize-x select-all",
                                    ParityNode::text("All", "text-xs font-medium text-emerald-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-zinc-800 border border-violet-500/40 rounded-md items-center justify-center resize select-auto",
                                    ParityNode::text("Both", "text-xs font-medium text-violet-300"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 51: Section 13 Interactivity Scroll & Snap (`#169 scroll-behavior`, `#170 scrollbar-color`,
/// `#171 scrollbar-width`, `#172 scrollbar-gutter`, `#173 scroll-margin`, `#174 scroll-padding`,
/// `#175 scroll-snap-align`, `#176 scroll-snap-stop`, `#177 scroll-snap-type`).
pub fn page_51_interactivity_scroll_snap() -> ParityFixture {
    ParityFixture::standard(
        "page_51_interactivity_scroll_snap",
        "Page 51: Interactivity Scroll & Snap (scroll-smooth, scrollbar-*, scroll-m/p-* & snap-*)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2 bg-zinc-950 items-stretch",
            vec![
                // Q1: Horizontal snap carousel (`snap-x snap-mandatory scroll-smooth scrollbar-none scroll-px-2`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Snap-X", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 p-1.5 bg-zinc-950 border border-zinc-800 rounded-lg overflow-x-auto scroll-smooth scrollbar-none snap-x snap-mandatory scroll-px-2 items-center",
                            vec![
                                ParityNode::box_with(
                                    "w-20 h-14 bg-sky-500 rounded-md shrink-0 items-center justify-center snap-start snap-always scroll-m-1",
                                    ParityNode::text("A", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-20 h-14 bg-indigo-500 rounded-md shrink-0 items-center justify-center snap-center snap-normal scroll-m-1",
                                    ParityNode::text("B", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-20 h-14 bg-violet-500 rounded-md shrink-0 items-center justify-center snap-end scroll-m-1",
                                    ParityNode::text("C", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: Styled scrollbar (`scrollbar-thin scrollbar-thumb-sky-500 scrollbar-track-zinc-800 scroll-p-2`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Scrollbar", "text-xs font-semibold text-zinc-400"),
                        ParityNode::col(
                            "w-full flex-1 gap-1.5 p-1.5 bg-zinc-950 border border-zinc-800 rounded-lg overflow-y-auto scrollbar-thin scrollbar-thumb-sky-500 scrollbar-track-zinc-800 scroll-p-2",
                            vec![
                                ParityNode::box_with(
                                    "w-full h-6 shrink-0 px-2 bg-zinc-800 rounded-md items-center snap-start scroll-mt-2",
                                    ParityNode::text("Thumb", "text-xs text-sky-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-6 shrink-0 px-2 bg-zinc-800 rounded-md items-center snap-start scroll-mt-2",
                                    ParityNode::text("Track", "text-xs text-zinc-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-6 shrink-0 px-2 bg-zinc-800 rounded-md items-center snap-start scroll-mt-2",
                                    ParityNode::text("Thin", "text-xs text-zinc-400"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Scrollbar Gutter (`scrollbar-gutter-stable`, `scrollbar-gutter-both`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Gutter", "text-xs font-semibold text-zinc-400"),
                        ParityNode::col(
                            "w-full flex-1 gap-2 justify-center",
                            vec![
                                ParityNode::box_with(
                                    "w-full px-2.5 py-2 bg-zinc-800 border border-emerald-500/40 rounded-md overflow-hidden scrollbar-gutter-stable scrollbar-none",
                                    ParityNode::text("Stable", "text-xs font-medium text-emerald-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full px-2.5 py-2 bg-zinc-800 border border-amber-500/40 rounded-md overflow-hidden scrollbar-gutter-both scrollbar-none",
                                    ParityNode::text("Both", "text-xs font-medium text-amber-300"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Snap-Y Proximity + Scroll Padding/Margin (`snap-y snap-proximity scroll-auto scroll-py-2 -scroll-m-1`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Snap-Y", "text-xs font-semibold text-zinc-400"),
                        ParityNode::col(
                            "w-full flex-1 gap-2 p-1.5 bg-zinc-950 border border-zinc-800 rounded-lg overflow-hidden snap-y snap-proximity scroll-auto scroll-py-2 scroll-ps-2 scroll-pe-2",
                            vec![
                                ParityNode::box_with(
                                    "w-full px-2.5 py-1.5 bg-emerald-600 rounded-md snap-center snap-always -scroll-m-1",
                                    ParityNode::text("Center", "text-xs font-semibold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-full px-2.5 py-1.5 bg-zinc-800 rounded-md snap-align-none scroll-ms-2 scroll-me-2",
                                    ParityNode::text("None", "text-xs text-zinc-300"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 52: Section 13 Interactivity Cursor, Pointer Events, Touch Action & Will Change
/// (`#165 cursor`, `#167 pointer-events`, `#178 touch-action`, `#180 will-change`).
pub fn page_52_interactivity_cursor_pointer() -> ParityFixture {
    ParityFixture::standard(
        "page_52_interactivity_cursor_pointer",
        "Page 52: Interactivity Cursor, Pointer Events, Touch Action & Will Change",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2 bg-zinc-950 items-stretch",
            vec![
                // Q1: Cursor palette (`cursor-pointer`, `cursor-not-allowed`, `cursor-grab`, `cursor-zoom-in`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Cursors", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-sky-600 rounded-md items-center justify-center cursor-pointer",
                                    ParityNode::text("Pointer", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-rose-600 rounded-md items-center justify-center cursor-not-allowed",
                                    ParityNode::text("Deny", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-amber-500 rounded-md items-center justify-center cursor-grab",
                                    ParityNode::text("Grab", "text-xs font-bold text-zinc-950"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-emerald-600 rounded-md items-center justify-center cursor-zoom-in",
                                    ParityNode::text("Zoom", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: Layered `pointer-events-none` overlay + nested `pointer-events-auto` action pill
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Pointer", "text-xs font-semibold text-zinc-400"),
                        ParityNode::stack(
                            "relative w-full flex-1 bg-zinc-950 border border-zinc-800 rounded-lg overflow-hidden",
                            vec![
                                ParityNode::box_with(
                                    "w-full h-full p-2 items-start justify-start",
                                    ParityNode::empty_box("w-8 h-3 bg-zinc-800 rounded-sm"),
                                ),
                                ParityNode::box_with(
                                    "absolute inset-0 bg-indigo-500/25 pointer-events-none items-center justify-center",
                                    ParityNode::box_with(
                                        "px-3 py-1.5 bg-indigo-500 border border-indigo-300 rounded-lg pointer-events-auto cursor-pointer",
                                        ParityNode::text("Auto", "text-xs font-bold text-white"),
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Touch Action (`touch-none`, `touch-pan-x`, `touch-pan-y`, `touch-manipulation`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Touch", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-zinc-800 border border-zinc-700 rounded-md items-center justify-center touch-none cursor-crosshair",
                                    ParityNode::text("None", "text-xs font-medium text-rose-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-zinc-800 border border-zinc-700 rounded-md items-center justify-center touch-pan-x cursor-ew-resize",
                                    ParityNode::text("X", "text-xs font-medium text-sky-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-zinc-800 border border-zinc-700 rounded-md items-center justify-center touch-pan-y cursor-ns-resize",
                                    ParityNode::text("Y", "text-xs font-medium text-emerald-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-zinc-800 border border-zinc-700 rounded-md items-center justify-center touch-manipulation",
                                    ParityNode::text("Tap", "text-xs font-medium text-amber-300"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Will-Change (`will-change-transform`, `will-change-scroll`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Will Change", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-center justify-around",
                            vec![
                                ParityNode::box_with(
                                    "px-3 py-2 bg-violet-600 rounded-lg will-change-transform cursor-move",
                                    ParityNode::text("GPU", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "px-3 py-2 bg-cyan-600 rounded-lg will-change-scroll cursor-all-scroll",
                                    ParityNode::text("Scroll", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 53: Milestone 15 Cross-Section Kitchen-Sink Stress Scene combining all 15 Tailwind CSS v4
/// sections on one realistic dashboard card (Grid + Flex + Logical Sizing + Extended Typography +
/// Linear Gradient + Dashed Border + Outline + Outer & Inset Shadow + Opacity + Frosted-Glass
/// `backdrop-blur` + 2D Transform + Vector SVG Icon with `A/a` elliptical arc + `sr-only` +
/// Scrollbar/Cursor styling + Tailwind v4 `!` important & `/alpha` opacity modifiers).
pub fn page_53_kitchen_sink_stress() -> ParityFixture {
    let moon_arc_icon = SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .line_join(SvgLineJoin::Round)
        .path("M21 12.79A9 9 0 1111.21 3 7 7 0 0021 12.79z");

    ParityFixture::standard(
        "page_53_kitchen_sink_stress",
        "Page 53: Cross-Section Kitchen-Sink Stress (All 15 Sections Combined)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 bg-zinc-950",
            vec![ParityNode::col(
                "w-full h-full p-3 gap-2.5 bg-zinc-900! border border-zinc-800 rounded-2xl shadow-lg",
                vec![
                    // Header bar: Flex + Logical padding + Linear Gradient + Inset Shadow + Arc SVG + Tracking/Underline + sr-only + Outline + Cursor
                    ParityNode::row(
                        "w-full ps-3 pe-3 py-2 gap-2.5 items-center justify-between bg-linear-to-r from-indigo-600 via-sky-600 to-emerald-500 rounded-xl inset-shadow-sm cursor-pointer",
                        vec![
                            ParityNode::row(
                                "gap-2 items-center",
                                vec![
                                    ParityNode::svg(
                                        moon_arc_icon,
                                        "w-5 h-5 fill-amber-300 stroke-white stroke-1",
                                    ),
                                    ParityNode::text(
                                        "ISS Dashboard",
                                        "text-sm font-bold tracking-wide underline decoration-sky-200 text-white",
                                    ),
                                    ParityNode::text("Screen reader summary", "sr-only"),
                                ],
                            ),
                            ParityNode::box_with(
                                "px-2.5 py-0.5 bg-zinc-950/60 rounded-full outline-2 outline-offset-2 outline-white/70 cursor-pointer",
                                ParityNode::text("LIVE", "text-xs font-bold text-emerald-300"),
                            ),
                        ],
                    ),
                    // Main 2-column Grid combining Glass + 2D Transform + Line-Clamp (Left) and Dashed Border + Logical Sizing + Shadows + Opacity + Scrollbar (Right)
                    ParityNode::grid(
                        "w-full flex-1 grid-cols-2 gap-2.5 items-stretch",
                        vec![
                            // Left panel: Frosted-glass backdrop-blur over vibrant gradient + shapes + 2D transform + opacity + line-clamp-2
                            ParityNode::stack(
                                "w-full h-full isolate rounded-xl overflow-hidden bg-linear-to-br from-rose-500 via-amber-400 to-sky-500",
                                vec![
                                    ParityNode::empty_box(
                                        "absolute top-3 left-3 w-12 h-20 bg-indigo-700 rounded-lg",
                                    ),
                                    ParityNode::empty_box(
                                        "absolute bottom-3 right-4 w-16 h-16 bg-emerald-500 rounded-full",
                                    ),
                                    ParityNode::col(
                                        "absolute inset-0 p-2.5 gap-2 items-start justify-between bg-zinc-950/35 backdrop-blur-sm",
                                        vec![
                                            ParityNode::row(
                                                "w-full justify-between items-center",
                                                vec![
                                                    ParityNode::text(
                                                        "Glass",
                                                        "text-xs font-semibold text-zinc-200",
                                                    ),
                                                    ParityNode::box_with(
                                                        "w-7 h-7 bg-sky-500 rounded-md rotate-6 scale-105 opacity-90 items-center justify-center",
                                                        ParityNode::empty_box(
                                                            "w-3 h-3 bg-white/80 rounded-xs",
                                                        ),
                                                    ),
                                                ],
                                            ),
                                            ParityNode::text(
                                                "Frosted glass with arc SVG and logical sizing clamped cleanly here.",
                                                "w-28 text-xs leading-4 line-clamp-2 text-zinc-300",
                                            ),
                                        ],
                                    ),
                                ],
                            ),
                            // Right panel: Logical sizing + Dashed border + Scrollbar/Cursor styling + Outer/Inset Shadow + Opacity + Linear gradient pill
                            ParityNode::col(
                                "inline-full block-full p-2.5 gap-2 bg-zinc-950 border border-zinc-800 rounded-xl overflow-y-auto scrollbar-thin scrollbar-thumb-sky-500 scrollbar-track-zinc-800 cursor-pointer",
                                vec![
                                    ParityNode::text(
                                        "Matrix",
                                        "text-xs font-semibold tracking-wider text-sky-300",
                                    ),
                                    ParityNode::row(
                                        "w-full gap-1.5 items-stretch",
                                        vec![
                                            ParityNode::box_with(
                                                "flex-1 block-10 bg-emerald-600/80 rounded-lg inset-shadow-sm items-center justify-center",
                                                ParityNode::empty_box(
                                                    "w-4 h-4 bg-emerald-200/75 rounded-sm",
                                                ),
                                            ),
                                            ParityNode::box_with(
                                                "flex-1 block-10 bg-violet-600/80 rounded-lg shadow-md opacity-80 items-center justify-center",
                                                ParityNode::empty_box(
                                                    "w-4 h-4 bg-violet-200/75 rounded-full",
                                                ),
                                            ),
                                            ParityNode::box_with(
                                                "flex-1 block-10 bg-amber-500/85 rounded-lg items-center justify-center",
                                                ParityNode::empty_box(
                                                    "w-4 h-4 bg-zinc-950/70 rounded-sm",
                                                ),
                                            ),
                                        ],
                                    ),
                                    ParityNode::row(
                                        "w-full ps-2 pe-2 py-2 bg-zinc-900 border-2 border-dashed border-sky-500/70 rounded-lg justify-between items-center",
                                        vec![
                                            ParityNode::text(
                                                "184 / 184",
                                                "text-xs font-medium text-zinc-300",
                                            ),
                                            ParityNode::empty_box(
                                                "inline-12 block-4 bg-linear-to-r from-emerald-500 to-sky-500 rounded-full",
                                            ),
                                        ],
                                    ),
                                ],
                            ),
                        ],
                    ),
                ],
            )],
        ),
    )
}
