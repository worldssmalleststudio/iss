//! Real `iced_tiny_skia` previews for Sections 10-15
//! (Tables, Transitions & Animation, Transforms, Interactivity, SVG, Accessibility: 42 static utilities).
//!
//! Styled with the dual-theme Kibby & WSS Studio Surface system (`studio_theme.rs`, `680x240` logical).
//! Utilities promoted to live `<IssLiveCanvas>` (`scale`, `rotate`, `cursor`) are omitted here so
//! zero orphan files exist.

use iss::IssThemeMode;

use crate::fixtures::ParityNode;

use super::studio_theme::{
    studio_data_table, studio_icon_hex, studio_specimen_tile, studio_tile, studio_transform_ghost,
};
use super::{compare_row, PreviewSpec};

/// Dedicated asymmetric data table (`id` vs `iss-core-parser-v0.4`) so `table-auto` and
/// `table-fixed` produce dramatically different column proportions (`>= 2.5%` pixel diff).
fn layout_diff_table(table_cls: &'static str) -> ParityNode {
    ParityNode::table(
        table_cls,
        None,
        vec![
            ParityNode::table_row(
                "bg-[#EEF2F7] dark:bg-[#1F2430]",
                vec![
                    ParityNode::table_header(
                        "border border-[#111622]/12 dark:border-white/10 px-2 py-1.5 text-left",
                        ParityNode::text("id", "font-mono text-[11px] font-semibold text-[#475166] dark:text-[#9AA5BA]"),
                    ),
                    ParityNode::table_header(
                        "border border-[#111622]/12 dark:border-white/10 px-2 py-1.5 text-left",
                        ParityNode::text("Package Identifier", "font-mono text-[11px] font-semibold text-[#475166] dark:text-[#9AA5BA]"),
                    ),
                ],
            ),
            ParityNode::table_row(
                "bg-white dark:bg-[#171B24]",
                vec![
                    ParityNode::table_cell(
                        "border border-[#111622]/10 dark:border-white/8 px-2 py-1.5 text-left",
                        ParityNode::text("01", "font-mono text-[11px] font-bold text-[#1E78B8] dark:text-[#6CB8EB] tabular-nums"),
                    ),
                    ParityNode::table_cell(
                        "border border-[#111622]/10 dark:border-white/8 px-2 py-1.5 text-left",
                        ParityNode::text("iss-core-parser-v0.4", "font-mono text-[11px] text-[#111622] dark:text-[#F0F3F9]"),
                    ),
                ],
            ),
            ParityNode::table_row(
                "bg-[#F8FAFC] dark:bg-[#1B202C]",
                vec![
                    ParityNode::table_cell(
                        "border border-[#111622]/10 dark:border-white/8 px-2 py-1.5 text-left",
                        ParityNode::text("02", "font-mono text-[11px] font-bold text-[#B4620E] dark:text-[#E5A85C] tabular-nums"),
                    ),
                    ParityNode::table_cell(
                        "border border-[#111622]/10 dark:border-white/8 px-2 py-1.5 text-left",
                        ParityNode::text("iss-macros-emit", "font-mono text-[11px] text-[#111622] dark:text-[#F0F3F9]"),
                    ),
                ],
            ),
        ],
    )
}

fn timeline_step(time: &'static str, box_node: ParityNode) -> ParityNode {
    ParityNode::col(
        "flex-1 gap-1.5 items-center",
        vec![
            box_node,
            ParityNode::text(
                time,
                "font-mono text-[11px] text-[#5B667D] dark:text-[#8893A8] tabular-nums",
            ),
        ],
    )
}

fn tables_motion_specs() -> Vec<PreviewSpec> {
    vec![
        // Section 10: Tables (4)
        PreviewSpec::util("util-border-collapse", compare_row(vec![
            ("border-collapse", studio_data_table("w-60 border-collapse", None)),
            ("border-separate", studio_data_table("w-60 border-separate border-spacing-1.5", None)),
        ])),
        PreviewSpec::util("util-border-spacing", compare_row(vec![
            ("border-spacing-1", studio_data_table("w-60 border-separate border-spacing-1", None)),
            ("border-spacing-3", studio_data_table("w-60 border-separate border-spacing-3", None)),
        ])),
        // Flagged fix: asymmetric id + long package token diverges >= 2.5%
        PreviewSpec::util("util-table-layout", compare_row(vec![
            ("table-auto", layout_diff_table("w-64 table-auto border-collapse")),
            ("table-fixed", layout_diff_table("w-64 table-fixed border-collapse")),
        ])),
        PreviewSpec::util("util-caption-side", compare_row(vec![
            ("caption-top", studio_data_table("w-60 border-collapse caption-top", Some(("caption-top pb-1.5 text-left", "Workspace Crates")))),
            ("caption-bottom", studio_data_table("w-60 border-collapse caption-bottom", Some(("caption-bottom pt-1.5 text-left", "Workspace Crates")))),
        ])),
        // Section 11: Transitions & Animation (6)
        PreviewSpec::util("util-transition-property", compare_row(vec![
            ("0ms / start", ParityNode::transition_box("w-28 h-14 rounded-xl bg-[#1E78B8] transition-colors duration-300 shadow-md", "w-28 h-14 rounded-xl bg-[#E5A85C] transition-colors duration-300 shadow-md", 0.0, None)),
            ("150ms / mid", ParityNode::transition_box("w-28 h-14 rounded-xl bg-[#1E78B8] transition-colors duration-300 shadow-md", "w-28 h-14 rounded-xl bg-[#E5A85C] transition-colors duration-300 shadow-md", 150.0, None)),
            ("300ms / end", ParityNode::transition_box("w-28 h-14 rounded-xl bg-[#1E78B8] transition-colors duration-300 shadow-md", "w-28 h-14 rounded-xl bg-[#E5A85C] transition-colors duration-300 shadow-md", 300.0, None)),
        ])),
        // Flagged fix: 3-step 0ms/150ms/300ms timeline showing transition-normal snap vs transition-discrete delayed flip
        PreviewSpec::util("util-transition-behavior", compare_row(vec![
            ("transition-normal", ParityNode::row("w-full gap-2 items-center transition-normal", vec![
                timeline_step("0ms", ParityNode::box_with("w-16 h-12 rounded-lg bg-[#1E78B8] flex items-center justify-center", ParityNode::text("show", "font-mono text-[11px] font-bold text-white"))),
                timeline_step("150ms", ParityNode::box_with("w-16 h-12 rounded-lg border border-dashed border-[#111622]/25 dark:border-white/20 flex items-center justify-center", ParityNode::text("none", "font-mono text-[11px] text-[#5B667D] dark:text-[#8893A8]"))),
                timeline_step("300ms", ParityNode::box_with("w-16 h-12 rounded-lg border border-dashed border-[#111622]/25 dark:border-white/20 flex items-center justify-center", ParityNode::text("none", "font-mono text-[11px] text-[#5B667D] dark:text-[#8893A8]"))),
            ])),
            ("transition-discrete", ParityNode::row("w-full gap-2 items-center transition-discrete", vec![
                timeline_step("0ms", ParityNode::box_with("w-16 h-12 rounded-lg bg-[#1E78B8] flex items-center justify-center", ParityNode::text("show", "font-mono text-[11px] font-bold text-white"))),
                timeline_step("150ms", ParityNode::box_with("w-16 h-12 rounded-lg bg-[#1E78B8]/50 border border-[#1E78B8] flex items-center justify-center", ParityNode::text("fade", "font-mono text-[11px] font-bold text-white"))),
                timeline_step("300ms", ParityNode::box_with("w-16 h-12 rounded-lg border border-dashed border-amber-600/45 dark:border-amber-400/45 flex items-center justify-center", ParityNode::text("flip", "font-mono text-[11px] font-semibold text-[#B4620E] dark:text-[#E5A85C]"))),
            ])),
        ])),
        PreviewSpec::util("util-transition-duration", compare_row(vec![
            ("duration-150 @100ms", ParityNode::box_with("w-44 p-1.5 rounded-xl bg-sky-500/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::transition_box("w-16 h-12 rounded-lg bg-[#1E78B8] transition-all duration-150", "w-40 h-12 rounded-lg bg-[#E5A85C] transition-all duration-150", 100.0, None))),
            ("duration-500 @100ms", ParityNode::box_with("w-44 p-1.5 rounded-xl bg-sky-500/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::transition_box("w-16 h-12 rounded-lg bg-[#1E78B8] transition-all duration-500", "w-40 h-12 rounded-lg bg-[#E5A85C] transition-all duration-500", 100.0, None))),
        ])),
        PreviewSpec::util("util-transition-timing-function", compare_row(vec![
            ("ease-linear", ParityNode::box_with("w-36 p-1.5 rounded-xl bg-sky-500/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::transition_box("w-12 h-12 rounded-lg bg-[#1E78B8] transition-all duration-300 ease-linear", "w-32 h-12 rounded-lg bg-[#E5A85C] transition-all duration-300 ease-linear", 120.0, None))),
            ("ease-out", ParityNode::box_with("w-36 p-1.5 rounded-xl bg-sky-500/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::transition_box("w-12 h-12 rounded-lg bg-[#1E78B8] transition-all duration-300 ease-out", "w-32 h-12 rounded-lg bg-[#E5A85C] transition-all duration-300 ease-out", 120.0, None))),
            ("ease-in-out", ParityNode::box_with("w-36 p-1.5 rounded-xl bg-sky-500/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::transition_box("w-12 h-12 rounded-lg bg-[#1E78B8] transition-all duration-300 ease-in-out", "w-32 h-12 rounded-lg bg-[#E5A85C] transition-all duration-300 ease-in-out", 120.0, None))),
        ])),
        PreviewSpec::util("util-transition-delay", compare_row(vec![
            ("delay-0 @150ms", ParityNode::box_with("w-44 p-1.5 rounded-xl bg-sky-500/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::transition_box("w-16 h-12 rounded-lg bg-[#1E78B8] transition-all duration-300 delay-0", "w-40 h-12 rounded-lg bg-[#E5A85C] transition-all duration-300 delay-0", 150.0, None))),
            ("delay-150 @150ms", ParityNode::box_with("w-44 p-1.5 rounded-xl bg-sky-500/8 border border-dashed border-sky-600/35 dark:border-sky-400/35", ParityNode::transition_box("w-16 h-12 rounded-lg bg-[#1E78B8] transition-all duration-300 delay-150", "w-40 h-12 rounded-lg bg-[#E5A85C] transition-all duration-300 delay-150", 150.0, None))),
        ])),
        PreviewSpec::util("util-animation", compare_row(vec![
            ("animate-spin", ParityNode::animated_box("w-14 h-14 rounded-xl bg-linear-to-br from-[#0F4C81] to-[#3898D8] animate-spin shadow-md", 0.18, None)),
            ("animate-pulse", ParityNode::animated_box("w-14 h-14 rounded-xl bg-[#1E78B8] animate-pulse shadow-md", 0.75, None)),
            ("animate-bounce", ParityNode::animated_box("w-14 h-14 rounded-full bg-[#E5A85C] animate-bounce shadow-md", 0.35, None)),
        ])),
    ]
}

fn origin_tile(
    origin_cls: &'static str,
    dot_cls: &'static str,
    seed: u8,
) -> ParityNode {
    ParityNode::stack(
        "w-28 h-22 items-center justify-center",
        vec![
            ParityNode::empty_box(
                "absolute inset-0 rounded-xl bg-sky-500/8 border border-dashed border-sky-600/40 dark:border-sky-400/40",
            ),
            ParityNode::box_with(
                "absolute inset-0 flex items-center justify-center",
                studio_specimen_tile(seed, origin_cls),
            ),
            ParityNode::empty_box(dot_cls),
        ],
    )
}

fn transform_specs() -> Vec<PreviewSpec> {
    vec![
        // Section 12: Transforms (9 static; rotate & scale are WASM demos)
        // Flagged fix: genuine perspective-normal rotate-y-180 showing visible mirrored back vs culled outline
        PreviewSpec::util("util-backface-visibility", compare_row(vec![
            ("backface-visible", ParityNode::stack("w-40 h-24 items-center justify-center perspective-normal", vec![
                ParityNode::empty_box("absolute inset-0 rounded-xl bg-sky-500/8 border border-dashed border-sky-600/40 dark:border-sky-400/40"),
                ParityNode::box_with("absolute inset-0 flex items-center justify-center perspective-normal", ParityNode::box_with("w-28 h-16 rounded-xl bg-[#1E78B8] border border-white/25 shadow-md rotate-y-180 backface-visible flex items-center justify-center", ParityNode::text("BACK", "font-mono text-xs font-bold text-white"))),
            ])),
            ("backface-hidden", ParityNode::stack("w-40 h-24 items-center justify-center perspective-normal", vec![
                ParityNode::empty_box("absolute inset-0 rounded-xl bg-sky-500/8 border border-dashed border-sky-600/40 dark:border-sky-400/40"),
                ParityNode::box_with("absolute inset-0 flex items-center justify-center perspective-normal", ParityNode::box_with("w-28 h-16 rounded-xl bg-[#1E78B8] border border-white/25 shadow-md rotate-y-180 backface-hidden flex items-center justify-center", ParityNode::text("BACK", "font-mono text-xs font-bold text-white"))),
            ])),
        ])),
        PreviewSpec::util("util-perspective", compare_row(vec![
            ("perspective-dramatic", ParityNode::box_with("perspective-dramatic", studio_specimen_tile(0, "w-28 h-20 rounded-xl overflow-hidden border border-white/20 rotate-y-30 shadow-lg"))),
            ("perspective-distant", ParityNode::box_with("perspective-distant", studio_specimen_tile(0, "w-28 h-20 rounded-xl overflow-hidden border border-white/20 rotate-y-30 shadow-lg"))),
        ])),
        PreviewSpec::util("util-perspective-origin", compare_row(vec![
            ("origin-left", ParityNode::box_with("perspective-normal perspective-origin-left", studio_specimen_tile(1, "w-36 h-24 rounded-xl overflow-hidden border border-white/20 rotate-y-45 shadow-lg"))),
            ("origin-right", ParityNode::box_with("perspective-normal perspective-origin-right", studio_specimen_tile(1, "w-36 h-24 rounded-xl overflow-hidden border border-white/20 rotate-y-45 shadow-lg"))),
        ])),
        PreviewSpec::util("util-skew", compare_row(vec![
            ("skew-x-0", studio_transform_ghost("w-28 h-20 items-center justify-center", "w-20 h-14 rounded-lg overflow-hidden border border-white/20 skew-x-0 shadow-md", 0)),
            ("skew-x-12", studio_transform_ghost("w-28 h-20 items-center justify-center", "w-20 h-14 rounded-lg overflow-hidden border border-white/20 skew-x-12 shadow-md", 1)),
            ("-skew-y-12", studio_transform_ghost("w-28 h-20 items-center justify-center", "w-20 h-14 rounded-lg overflow-hidden border border-white/20 -skew-y-12 shadow-md", 2)),
        ])),
        PreviewSpec::util("util-transform", compare_row(vec![
            ("transform-none", studio_transform_ghost("w-36 h-22 items-center justify-center", "w-24 h-14 rounded-lg overflow-hidden border border-white/20 transform-none shadow-md", 0)),
            ("rotate-6 scale-110", studio_transform_ghost("w-36 h-22 items-center justify-center", "w-24 h-14 rounded-lg overflow-hidden border border-white/20 rotate-6 scale-110 shadow-lg", 1)),
        ])),
        // Flagged fix: explicit amber origin crosshair dot at center / top-left / bottom-right
        PreviewSpec::util("util-transform-origin", compare_row(vec![
            ("origin-center", origin_tile(
                "w-18 h-12 rounded-lg overflow-hidden border border-white/20 origin-center rotate-12 shadow-md",
                "absolute top-10 left-13 w-2.5 h-2.5 rounded-full bg-[#E5A85C] border border-white",
                0,
            )),
            ("origin-top-left", origin_tile(
                "w-18 h-12 rounded-lg overflow-hidden border border-white/20 origin-top-left rotate-12 shadow-md",
                "absolute top-4 left-4 w-2.5 h-2.5 rounded-full bg-[#E5A85C] border border-white",
                1,
            )),
            ("origin-bottom-right", origin_tile(
                "w-18 h-12 rounded-lg overflow-hidden border border-white/20 origin-bottom-right rotate-12 shadow-md",
                "absolute bottom-4 right-4 w-2.5 h-2.5 rounded-full bg-[#E5A85C] border border-white",
                2,
            )),
        ])),
        // Flagged fix: nested child card inside 3D parent showing transform-flat vs transform-3d depth
        PreviewSpec::util("util-transform-style", compare_row(vec![
            ("transform-flat", ParityNode::box_with("perspective-normal", ParityNode::box_with("w-36 h-22 p-2.5 rounded-xl bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/12 dark:border-white/12 transform-flat flex items-center justify-center shadow-sm", ParityNode::box_with("w-24 h-12 rounded-lg bg-[#475569] flex items-center justify-center", ParityNode::text("flattened", "font-mono text-[11px] font-semibold text-white"))))),
            ("transform-3d", ParityNode::box_with("perspective-normal", ParityNode::box_with("w-36 h-22 p-2.5 rounded-xl bg-[#1E78B8] border border-white/25 transform-3d rotate-y-25 flex items-center justify-center shadow-lg", ParityNode::box_with("w-24 h-12 rounded-lg bg-[#E5A85C] shadow-md translate-x-2 -translate-y-1 flex items-center justify-center", ParityNode::text("preserve-3d", "font-mono text-[11px] font-bold text-[#111622]"))))),
        ])),
        PreviewSpec::util("util-translate", compare_row(vec![
            ("translate-x-0", studio_transform_ghost("w-28 h-20 items-center justify-center", "w-18 h-12 rounded-lg overflow-hidden border border-white/20 translate-x-0 shadow-md", 0)),
            ("translate-x-4", studio_transform_ghost("w-28 h-20 items-center justify-center", "w-18 h-12 rounded-lg overflow-hidden border border-white/20 translate-x-4 shadow-md", 1)),
            ("-translate-y-3", studio_transform_ghost("w-28 h-20 items-center justify-center", "w-18 h-12 rounded-lg overflow-hidden border border-white/20 -translate-y-3 shadow-md", 2)),
        ])),
        PreviewSpec::util("util-zoom", compare_row(vec![
            ("zoom-75", ParityNode::box_with("px-4 py-2.5 rounded-xl bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/12 dark:border-white/10 zoom-75", ParityNode::text("75%", "font-mono text-xs font-semibold text-[#111622] dark:text-[#F0F3F9] tabular-nums"))),
            ("zoom-100", ParityNode::box_with("px-4 py-2.5 rounded-xl bg-[#B4620E] dark:bg-[#D97706] zoom-100 shadow-sm", ParityNode::text("100%", "font-mono text-xs font-bold text-white tabular-nums"))),
            ("zoom-125", ParityNode::box_with("px-4 py-2.5 rounded-xl bg-[#1E78B8] dark:bg-[#2580C2] zoom-125 shadow-md", ParityNode::text("125%", "font-mono text-xs font-bold text-white tabular-nums"))),
        ])),
    ]
}

fn mini_scheme_panel(title: &'static str, dark_panel: bool) -> ParityNode {
    let inner = ParityNode::col(
        "w-52 p-3 gap-2 rounded-xl bg-white dark:bg-[#171B24] border border-[#111622]/12 dark:border-white/12 shadow-sm",
        vec![
            ParityNode::text(title, "text-xs font-semibold text-[#111622] dark:text-[#F0F3F9]"),
            ParityNode::box_with(
                "w-full px-2.5 py-1.5 rounded-lg bg-[#F6F8FB] dark:bg-[#10131A] border border-[#111622]/12 dark:border-white/10",
                ParityNode::text("search tokens...", "font-mono text-[11px] text-[#5B667D] dark:text-[#8893A8]"),
            ),
            ParityNode::row(
                "w-full items-center justify-between",
                vec![
                    ParityNode::native_checkbox("Sync", true, "accent-sky-600 text-xs text-[#111622] dark:text-[#F0F3F9]"),
                    ParityNode::box_with(
                        "px-2.5 py-1 rounded-md bg-[#1E78B8] dark:bg-[#2580C2]",
                        ParityNode::text("Apply", "text-[11px] font-semibold text-white"),
                    ),
                ],
            ),
        ],
    );
    ParityNode::ScopedTheme {
        mode: IssThemeMode::Class,
        is_dark: Some(dark_panel),
        child: Box::new(ParityNode::box_with(
            if dark_panel {
                "p-2 rounded-2xl bg-[#10131A] scheme-dark"
            } else {
                "p-2 rounded-2xl bg-[#E8EEF5] scheme-light"
            },
            inner,
        )),
    }
}

fn snap_filmstrip(line_cls: &'static str, active_idx: usize, stop_gate: bool) -> ParityNode {
    let card = |i: usize, lbl: &'static str| {
        if i == active_idx {
            studio_tile(
                lbl,
                true,
                "w-11 h-14 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm flex items-center justify-center",
            )
        } else {
            studio_tile(
                lbl,
                false,
                "w-11 h-14 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 flex items-center justify-center",
            )
        }
    };
    let mut layers = vec![
        ParityNode::row(
            "absolute inset-0 px-2.5 gap-2 items-center justify-center",
            vec![card(0, "01"), card(1, "02"), card(2, "03")],
        ),
        ParityNode::empty_box(line_cls),
    ];
    if stop_gate {
        layers.push(ParityNode::empty_box(
            "absolute top-2 bottom-2 left-2 w-1 rounded-full bg-[#B4620E] dark:bg-[#E5A85C]",
        ));
    }
    ParityNode::stack(
        "w-40 h-22 rounded-xl bg-[#F6F8FB] dark:bg-[#141821] border border-[#111622]/10 dark:border-white/10 overflow-hidden",
        layers,
    )
}

fn interactivity_svg_a11y_specs() -> Vec<PreviewSpec> {
    vec![
        // Section 13: Interactivity (19 static; cursor is live WASM)
        PreviewSpec::util("util-accent-color", compare_row(vec![
            ("accent-sky-600", ParityNode::col("p-3.5 gap-2.5 rounded-xl bg-sky-500/10 border border-sky-600/35 dark:border-sky-400/35", vec![
                ParityNode::native_checkbox("Sync", true, "accent-sky-600 text-sm font-semibold text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::native_checkbox("Cache", true, "accent-sky-600 text-sm font-medium text-[#475166] dark:text-[#9AA5BA]"),
            ])),
            ("accent-amber-600", ParityNode::col("p-3.5 gap-2.5 rounded-xl bg-amber-500/10 border border-amber-600/35 dark:border-amber-400/35", vec![
                ParityNode::native_checkbox("Glass", true, "accent-amber-600 text-sm font-semibold text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::native_checkbox("Shadow", true, "accent-amber-600 text-sm font-medium text-[#475166] dark:text-[#9AA5BA]"),
            ])),
            ("accent-orange-600", ParityNode::col("p-3.5 gap-2.5 rounded-xl bg-orange-500/12 border border-orange-600/35 dark:border-orange-400/35", vec![
                ParityNode::native_checkbox("Blur", true, "accent-orange-600 text-sm font-semibold text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::native_checkbox("Tint", true, "accent-orange-600 text-sm font-medium text-[#475166] dark:text-[#9AA5BA]"),
            ])),
        ])),
        // Flagged fix: schematic UI comparing native checkbox vs custom appearance-none toggle pill
        PreviewSpec::util("util-appearance", compare_row(vec![
            ("appearance-auto", ParityNode::row("px-4 py-3 gap-3 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 items-center", vec![
                ParityNode::native_checkbox("Native checkbox", true, "appearance-auto accent-sky-600 text-xs font-medium text-[#111622] dark:text-[#F0F3F9]"),
            ])),
            ("appearance-none", ParityNode::row("px-4 py-3 gap-3 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-sky-600/40 dark:border-sky-400/40 items-center appearance-none", vec![
                ParityNode::box_with("w-9 h-5 p-0.5 rounded-full bg-[#1E78B8] flex items-center justify-end", ParityNode::empty_box("w-4 h-4 rounded-full bg-white shadow-sm")),
                ParityNode::text("Custom toggle", "text-xs font-semibold text-[#111622] dark:text-[#F0F3F9]"),
            ])),
        ])),
        // Flagged fix: visible crisp 2px insertion caret in cerulean vs amber
        PreviewSpec::util("util-caret-color", compare_row(vec![
            ("caret-sky-600", ParityNode::row("w-52 px-3.5 py-2.5 rounded-xl bg-[#F6F8FB] dark:bg-[#10131A] border-2 border-[#1E78B8] dark:border-[#6CB8EB] items-center gap-0.5 caret-sky-600", vec![
                ParityNode::text("cerulean", "font-mono text-xs font-medium text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::empty_box("w-[2px] h-4 bg-[#1E78B8] dark:bg-[#6CB8EB]"),
            ])),
            ("caret-amber-600", ParityNode::row("w-52 px-3.5 py-2.5 rounded-xl bg-[#F6F8FB] dark:bg-[#10131A] border-2 border-[#B4620E] dark:border-[#E5A85C] items-center gap-0.5 caret-amber-600", vec![
                ParityNode::text("warm amber", "font-mono text-xs font-medium text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::empty_box("w-[2px] h-4 bg-[#B4620E] dark:bg-[#E5A85C]"),
            ])),
        ])),
        // Flagged fix: real mini native form panels under light_scope vs dark_scope
        PreviewSpec::util("util-color-scheme", compare_row(vec![
            ("scheme-light", mini_scheme_panel("Light Form Panel", false)),
            ("scheme-dark", mini_scheme_panel("Dark Form Panel", true)),
        ])),
        // Flagged fix: unconstrained field-sizing-content fits tightly vs w-56 fixed input
        PreviewSpec::util("util-field-sizing", compare_row(vec![
            ("field-sizing-fixed", ParityNode::native_text_input("Fixed", "iss", "w-56 px-3.5 py-2.5 rounded-xl bg-[#EEF2F7] dark:bg-[#10131A] border border-[#111622]/15 dark:border-white/15 text-sm font-mono text-[#111622] dark:text-[#F0F3F9] field-sizing-fixed")),
            ("field-sizing-content", ParityNode::native_text_input("Content", "fit", "px-3.5 py-2.5 rounded-xl bg-sky-500/10 border-2 border-[#1E78B8] dark:border-[#6CB8EB] text-sm font-mono text-[#111622] dark:text-[#F0F3F9] field-sizing-content")),
        ])),
        // Flagged fix: schematic UI showing blocked vs pass-through translucent overlay
        PreviewSpec::util("util-pointer-events", compare_row(vec![
            ("pointer-events-auto", ParityNode::stack("w-56 h-28 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 overflow-hidden", vec![
                ParityNode::box_with("absolute inset-0 flex items-center justify-center", ParityNode::box_with("px-4 py-2 rounded-lg bg-[#1E78B8] shadow-sm", ParityNode::text("Target Button", "text-xs font-semibold text-white"))),
                ParityNode::box_with("absolute inset-2 rounded-lg bg-[#0F172A]/78 border border-white/20 flex items-center justify-center pointer-events-auto", ParityNode::text("Overlay captures clicks", "font-mono text-[11px] font-semibold text-white")),
            ])),
            ("pointer-events-none", ParityNode::stack("w-56 h-28 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 overflow-hidden", vec![
                ParityNode::box_with("absolute inset-0 pb-5 flex items-center justify-center", ParityNode::box_with("px-4 py-2 rounded-lg bg-[#1E78B8] outline-2 outline-amber-500 outline-offset-2 shadow-md", ParityNode::text("Target Clickable", "text-xs font-semibold text-white"))),
                ParityNode::box_with("absolute inset-2 rounded-lg bg-sky-500/10 border border-dashed border-sky-600/45 dark:border-sky-400/45 flex items-end justify-end px-2 pb-1 pointer-events-none", ParityNode::text("pass-through", "font-mono text-[11px] font-semibold text-[#1E78B8] dark:text-[#6CB8EB]")),
            ])),
        ])),
        // Flagged fix: explicit drag-handle schematics on bottom / corner edges
        PreviewSpec::util("util-resize", compare_row(vec![
            ("resize-none", ParityNode::box_with("w-36 h-20 p-3 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/12 dark:border-white/12 resize-none flex items-center justify-center", ParityNode::text("Fixed box", "text-xs font-medium text-[#5B667D] dark:text-[#8893A8]"))),
            ("resize-y", ParityNode::col("w-36 h-20 p-2.5 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-sky-600/40 dark:border-sky-400/40 resize-y items-center justify-between", vec![
                ParityNode::text("Vertical", "text-xs font-semibold text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::empty_box("w-10 h-1.5 rounded-full bg-[#1E78B8] dark:bg-[#6CB8EB]"),
            ])),
            ("resize", ParityNode::stack("w-36 h-20 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-amber-600/45 dark:border-amber-400/45 resize", vec![
                ParityNode::box_with("absolute inset-0 flex items-center justify-center", ParityNode::text("Both axes", "text-xs font-semibold text-[#111622] dark:text-[#F0F3F9]")),
                ParityNode::empty_box("absolute bottom-1.5 right-1.5 w-3.5 h-3.5 rounded-br-md border-r-2 border-b-2 border-[#B4620E] dark:border-[#E5A85C]"),
            ])),
        ])),
        // Flagged fix: stepped jump vs smooth interpolated glide track
        PreviewSpec::util("util-scroll-behavior", compare_row(vec![
            ("scroll-auto", ParityNode::col("w-52 p-3 gap-2 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 scroll-auto", vec![
                ParityNode::text("Instant jump to anchor", "text-xs font-semibold text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::row("w-full items-center justify-between", vec![
                    ParityNode::empty_box("w-5 h-5 rounded bg-[#94A3B8]"),
                    ParityNode::empty_box("flex-1 h-0.5 mx-2 border-t border-dashed border-[#5B667D]"),
                    ParityNode::empty_box("w-5 h-5 rounded bg-[#1E78B8]"),
                ]),
            ])),
            ("scroll-smooth", ParityNode::col("w-52 p-3 gap-2 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-sky-600/40 dark:border-sky-400/40 scroll-smooth", vec![
                ParityNode::text("Interpolated glide", "text-xs font-semibold text-[#1E78B8] dark:text-[#6CB8EB]"),
                ParityNode::row("w-full items-center justify-between gap-1.5", vec![
                    ParityNode::empty_box("w-5 h-5 rounded-full bg-[#1E78B8]/25"),
                    ParityNode::empty_box("w-5 h-5 rounded-full bg-[#1E78B8]/50"),
                    ParityNode::empty_box("w-5 h-5 rounded-full bg-[#1E78B8]/75"),
                    ParityNode::empty_box("w-5 h-5 rounded-full bg-[#1E78B8] shadow-sm"),
                ]),
            ])),
        ])),
        // Flagged fix: crisp 12px list rows with themed cerulean vs amber scrollbar thumbs
        PreviewSpec::util("util-scrollbar-color", compare_row(vec![
            ("sky thumb", ParityNode::row("w-60 h-26 px-3.5 py-3 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border-2 border-[#1E78B8]/40 dark:border-sky-400/40 justify-between items-stretch scrollbar-thumb-sky-600 scrollbar-track-slate-200", vec![
                ParityNode::col("justify-center gap-1.5", vec![
                    ParityNode::text("Release Notes", "text-sm font-semibold text-[#1E78B8] dark:text-[#6CB8EB]"),
                    ParityNode::text("v0.4.0 / sky thumb", "font-mono text-[11px] text-[#5B667D] dark:text-[#8893A8] tabular-nums"),
                ]),
                ParityNode::box_with("w-4 h-full p-0.5 rounded-full bg-sky-500/18 flex items-start", ParityNode::empty_box("w-full h-12 rounded-full bg-[#1E78B8] dark:bg-[#6CB8EB]")),
            ])),
            ("amber thumb", ParityNode::row("w-60 h-26 px-3.5 py-3 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border-2 border-[#B4620E]/40 dark:border-amber-400/40 justify-between items-stretch scrollbar-thumb-amber-600 scrollbar-track-slate-200", vec![
                ParityNode::col("justify-center gap-1.5", vec![
                    ParityNode::text("Release Notes", "text-sm font-semibold text-[#B4620E] dark:text-[#E5A85C]"),
                    ParityNode::text("v0.4.0 / amber thumb", "font-mono text-[11px] text-[#5B667D] dark:text-[#8893A8] tabular-nums"),
                ]),
                ParityNode::box_with("w-4 h-full p-0.5 rounded-full bg-amber-500/18 flex items-start", ParityNode::empty_box("w-full h-12 rounded-full bg-[#B4620E] dark:bg-[#E5A85C]")),
            ])),
        ])),
        PreviewSpec::util("util-scrollbar-width", compare_row(vec![
            ("scrollbar-auto", ParityNode::row("w-40 h-24 px-3 py-2.5 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 justify-between items-stretch scrollbar-auto", vec![
                ParityNode::text("Auto 12px", "text-xs font-semibold text-[#111622] dark:text-[#F0F3F9] self-center"),
                ParityNode::empty_box("w-3.5 h-full rounded-full bg-[#1E78B8] dark:bg-[#6CB8EB]"),
            ])),
            ("scrollbar-thin", ParityNode::row("w-40 h-24 px-3 py-2.5 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 justify-between items-stretch scrollbar-thin", vec![
                ParityNode::text("Thin 6px", "text-xs font-semibold text-[#111622] dark:text-[#F0F3F9] self-center"),
                ParityNode::empty_box("w-1.5 h-full rounded-full bg-[#B4620E] dark:bg-[#E5A85C]"),
            ])),
            ("scrollbar-none", ParityNode::row("w-40 h-24 px-3 py-2.5 rounded-xl bg-[#EEF2F7] dark:bg-[#141821] border border-dashed border-[#111622]/15 dark:border-white/15 justify-center items-center scrollbar-none", vec![
                ParityNode::text("Hidden 0px", "text-xs font-semibold text-[#5B667D] dark:text-[#8893A8]"),
            ])),
        ])),
        // Flagged fix: reserved right-edge gutter preventing content layout shift
        PreviewSpec::util("util-scrollbar-gutter", compare_row(vec![
            ("gutter-auto", ParityNode::row("w-52 h-20 p-2.5 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 scrollbar-gutter-auto items-stretch", vec![
                ParityNode::box_with("flex-1 rounded-lg bg-[#EEF2F7] dark:bg-[#171B24] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center", ParityNode::text("Full width shifts", "text-xs font-medium text-[#475166] dark:text-[#9AA5BA]")),
            ])),
            ("gutter-stable", ParityNode::row("w-52 h-20 p-2.5 gap-2 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-sky-600/40 dark:border-sky-400/40 scrollbar-gutter-stable items-stretch", vec![
                ParityNode::box_with("flex-1 rounded-lg bg-[#EEF2F7] dark:bg-[#171B24] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center", ParityNode::text("Stable width", "text-xs font-semibold text-[#111622] dark:text-[#F0F3F9]")),
                ParityNode::empty_box("w-3.5 h-full rounded bg-sky-500/18 border border-dashed border-sky-600/50 dark:border-sky-400/50"),
            ])),
        ])),
        // Flagged fix: viewport frame with top snap-line guide + anchor card offset
        PreviewSpec::util("util-scroll-margin", compare_row(vec![
            ("scroll-m-2", ParityNode::col("w-52 h-24 rounded-xl bg-[#F6F8FB] dark:bg-[#141821] border border-[#111622]/10 dark:border-white/10 overflow-hidden", vec![
                ParityNode::empty_box("w-full h-1 bg-[#1E78B8] dark:bg-[#6CB8EB]"),
                ParityNode::box_with("w-full flex-1 p-2", ParityNode::box_with("w-full h-12 rounded-lg bg-white dark:bg-[#1F2430] border border-[#111622]/12 dark:border-white/12 flex items-center justify-center scroll-m-2", ParityNode::text("8px offset", "font-mono text-xs font-semibold text-[#111622] dark:text-[#F0F3F9] tabular-nums"))),
            ])),
            ("scroll-m-6", ParityNode::col("w-52 h-24 rounded-xl bg-[#F6F8FB] dark:bg-[#141821] border border-[#111622]/10 dark:border-white/10 overflow-hidden", vec![
                ParityNode::empty_box("w-full h-1 bg-[#1E78B8] dark:bg-[#6CB8EB]"),
                ParityNode::box_with("w-full flex-1 pt-6 px-2 pb-2 bg-amber-500/12", ParityNode::box_with("w-full h-12 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm flex items-center justify-center scroll-m-6", ParityNode::text("24px offset", "font-mono text-xs font-bold text-white tabular-nums"))),
            ])),
        ])),
        PreviewSpec::util("util-scroll-padding", compare_row(vec![
            ("scroll-p-2", ParityNode::box_with("w-52 h-24 p-2 rounded-xl bg-sky-500/10 border border-dashed border-sky-600/45 dark:border-sky-400/45 scroll-p-2", ParityNode::box_with("w-full h-full rounded-lg bg-white dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 flex items-center justify-center", ParityNode::text("8px snap inset", "font-mono text-xs font-semibold text-[#111622] dark:text-[#F0F3F9] tabular-nums")))),
            ("scroll-p-6", ParityNode::box_with("w-52 h-24 p-5 rounded-xl bg-sky-500/14 border border-dashed border-sky-600/55 dark:border-sky-400/55 scroll-p-6", ParityNode::box_with("w-full h-full rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm flex items-center justify-center", ParityNode::text("24px snap inset", "font-mono text-xs font-bold text-white tabular-nums")))),
        ])),
        // Flagged fix: 3-card filmstrip + cerulean snap-axis line
        PreviewSpec::util("util-scroll-snap-align", compare_row(vec![
            ("snap-start", snap_filmstrip("absolute top-1.5 bottom-1.5 left-4 w-0.5 bg-[#1E78B8] dark:bg-[#6CB8EB]", 0, false)),
            ("snap-center", snap_filmstrip("absolute top-1.5 bottom-1.5 left-20 w-0.5 bg-[#1E78B8] dark:bg-[#6CB8EB]", 1, false)),
            ("snap-end", snap_filmstrip("absolute top-1.5 bottom-1.5 right-4 w-0.5 bg-[#1E78B8] dark:bg-[#6CB8EB]", 2, false)),
        ])),
        PreviewSpec::util("util-scroll-snap-stop", compare_row(vec![
            ("snap-normal", snap_filmstrip("absolute top-1.5 bottom-1.5 right-4 w-0.5 bg-[#94A3B8]", 2, false)),
            ("snap-always", snap_filmstrip("absolute top-1.5 bottom-1.5 left-20 w-0.5 bg-[#1E78B8] dark:bg-[#6CB8EB]", 1, true)),
        ])),
        PreviewSpec::util("util-scroll-snap-type", compare_row(vec![
            ("snap-x snap-mandatory", ParityNode::row("p-2 rounded-xl bg-sky-500/8 border border-dashed border-sky-600/35 dark:border-sky-400/35 gap-2 snap-x snap-mandatory", vec![
                studio_tile("01", true, "w-12 h-14 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm flex items-center justify-center snap-start"),
                studio_tile("02", false, "w-12 h-14 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center snap-start"),
                studio_tile("03", false, "w-12 h-14 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center snap-start"),
            ])),
            ("snap-y snap-proximity", ParityNode::col("p-2 rounded-xl bg-amber-500/8 border border-dashed border-amber-600/40 dark:border-amber-400/40 gap-2 snap-y snap-proximity", vec![
                studio_tile("01", true, "w-28 h-8 rounded-lg bg-[#B4620E] dark:bg-[#D97706] shadow-sm flex items-center justify-center snap-center"),
                studio_tile("02", false, "w-28 h-8 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/8 flex items-center justify-center snap-center"),
            ])),
        ])),
        // Flagged fix: directional pan axis schematic
        PreviewSpec::util("util-touch-action", compare_row(vec![
            ("touch-auto", ParityNode::col("w-36 h-20 p-2.5 gap-1.5 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 items-center justify-center touch-auto", vec![
                ParityNode::text("X + Y + Pinch", "font-mono text-xs font-semibold text-[#111622] dark:text-[#F0F3F9]"),
                ParityNode::text("browser default", "text-[11px] text-[#5B667D] dark:text-[#8893A8]"),
            ])),
            ("touch-pan-x", ParityNode::col("w-36 h-20 p-2.5 gap-1.5 rounded-xl bg-sky-500/10 border border-sky-600/45 dark:border-sky-400/45 items-center justify-center touch-pan-x", vec![
                ParityNode::text("<-- Pan X -->", "font-mono text-xs font-bold text-[#1E78B8] dark:text-[#6CB8EB]"),
                ParityNode::text("horizontal only", "text-[11px] text-[#475166] dark:text-[#9AA5BA]"),
            ])),
            ("touch-none", ParityNode::col("w-36 h-20 p-2.5 gap-1.5 rounded-xl bg-amber-500/10 border border-amber-600/45 dark:border-amber-400/45 items-center justify-center touch-none", vec![
                ParityNode::text("App gestures", "font-mono text-xs font-bold text-[#B4620E] dark:text-[#E5A85C]"),
                ParityNode::text("panning locked", "text-[11px] text-[#475166] dark:text-[#9AA5BA]"),
            ])),
        ])),
        // Flagged fix: clear highlighted selection band on select-text & select-all
        PreviewSpec::util("util-user-select", compare_row(vec![
            ("select-none", ParityNode::box_with("w-36 p-3 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 flex items-center justify-center", ParityNode::text("Locked UI", "text-xs font-medium text-[#5B667D] dark:text-[#8893A8] select-none"))),
            ("select-text", ParityNode::row("w-36 p-3 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/10 dark:border-white/10 items-center justify-center gap-1", vec![
                ParityNode::text("Copy", "text-xs text-[#111622] dark:text-[#F0F3F9] select-text"),
                ParityNode::box_with("px-1.5 py-0.5 rounded bg-sky-500/25", ParityNode::text("word", "text-xs font-semibold text-[#1E78B8] dark:text-[#6CB8EB] select-text")),
            ])),
            ("select-all", ParityNode::box_with("w-36 p-3 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-sky-600/40 dark:border-sky-400/40 flex items-center justify-center", ParityNode::box_with("px-2 py-0.5 rounded bg-[#1E78B8]", ParityNode::text("Select All", "text-xs font-semibold text-white select-all")))),
        ])),
        // Flagged fix: GPU compositor layer promotion stack diagram
        PreviewSpec::util("util-will-change", compare_row(vec![
            ("will-change-auto", ParityNode::box_with("w-36 h-20 rounded-xl bg-[#F6F8FB] dark:bg-[#1F2430] border border-[#111622]/12 dark:border-white/12 flex items-center justify-center will-change-auto", ParityNode::text("Base layer", "text-xs font-medium text-[#475166] dark:text-[#9AA5BA]"))),
            ("will-change-transform", ParityNode::stack("w-36 h-20 will-change-transform", vec![
                ParityNode::empty_box("absolute top-3 left-3 w-28 h-14 rounded-xl bg-sky-500/15 border border-dashed border-sky-600/45 dark:border-sky-400/45"),
                ParityNode::box_with("absolute top-1 left-5 w-28 h-14 rounded-xl bg-[#1E78B8] shadow-lg flex items-center justify-center", ParityNode::text("GPU Layer", "font-mono text-xs font-bold text-white")),
            ])),
            ("will-change-scroll", ParityNode::stack("w-36 h-20 will-change-scroll", vec![
                ParityNode::empty_box("absolute top-3 left-3 w-28 h-14 rounded-xl bg-amber-500/15 border border-dashed border-amber-600/45 dark:border-amber-400/45"),
                ParityNode::box_with("absolute top-1 left-5 w-28 h-14 rounded-xl bg-[#B4620E] dark:bg-[#D97706] shadow-lg flex items-center justify-center", ParityNode::text("Scroll Layer", "font-mono text-xs font-bold text-white")),
            ])),
        ])),
        // Section 14: SVG (3) - crisp geometric hexagon mark in cerulean / amber / slate
        PreviewSpec::util("util-fill", compare_row(vec![
            ("fill-sky-600", ParityNode::svg(studio_icon_hex(), "w-16 h-16 fill-sky-600 dark:fill-sky-400")),
            ("fill-amber-500", ParityNode::svg(studio_icon_hex(), "w-16 h-16 fill-amber-500")),
            ("fill-none stroke-slate", ParityNode::svg(studio_icon_hex(), "w-16 h-16 fill-none stroke-[#111622] dark:stroke-[#F0F3F9] stroke-2")),
        ])),
        PreviewSpec::util("util-stroke", compare_row(vec![
            ("stroke-sky-600", ParityNode::svg(studio_icon_hex(), "w-16 h-16 fill-sky-500/15 stroke-sky-600 dark:stroke-sky-400 stroke-2")),
            ("stroke-amber-600", ParityNode::svg(studio_icon_hex(), "w-16 h-16 fill-amber-500/15 stroke-amber-600 dark:stroke-amber-400 stroke-2")),
            ("stroke-slate-700", ParityNode::svg(studio_icon_hex(), "w-16 h-16 fill-slate-500/10 stroke-slate-700 dark:stroke-slate-300 stroke-2")),
        ])),
        PreviewSpec::util("util-stroke-width", compare_row(vec![
            ("stroke-1", ParityNode::svg(studio_icon_hex(), "w-24 h-24 fill-none stroke-[#1E78B8] dark:stroke-[#6CB8EB] stroke-1")),
            ("stroke-2", ParityNode::svg(studio_icon_hex(), "w-24 h-24 fill-none stroke-[#1E78B8] dark:stroke-[#6CB8EB] stroke-2")),
            ("stroke-4", ParityNode::svg(studio_icon_hex(), "w-24 h-24 fill-none stroke-[#B4620E] dark:stroke-[#E5A85C] stroke-4")),
        ])),
        // Section 15: Accessibility (1) - high-contrast system palette vs preserved brand swatch
        PreviewSpec::util("util-forced-color-adjust", compare_row(vec![
            ("forced-color-adjust-auto", ParityNode::row("w-52 p-3 gap-2.5 rounded-xl bg-[#0B0E14] border-2 border-[#F5E027] items-center forced-color-adjust-auto", vec![
                ParityNode::empty_box("w-6 h-6 rounded bg-[#F5E027]"),
                ParityNode::col("gap-0.5", vec![
                    ParityNode::text("System Contrast", "text-xs font-bold text-white"),
                    ParityNode::text("OS palette active", "font-mono text-[11px] text-[#F5E027]"),
                ]),
            ])),
            ("forced-color-adjust-none", ParityNode::row("w-52 p-3 gap-2.5 rounded-xl bg-linear-to-r from-[#0F4C81] to-[#1E78B8] shadow-md items-center forced-color-adjust-none", vec![
                ParityNode::empty_box("w-6 h-6 rounded bg-[#E5A85C]"),
                ParityNode::col("gap-0.5", vec![
                    ParityNode::text("Brand Preserved", "text-xs font-bold text-white"),
                    ParityNode::text("#1E78B8 swatch", "font-mono text-[11px] text-white/85"),
                ]),
            ])),
        ])),
    ]
}

pub fn specs() -> Vec<PreviewSpec> {
    let mut out = Vec::with_capacity(42);
    out.extend(tables_motion_specs());
    out.extend(transform_specs());
    out.extend(interactivity_svg_a11y_specs());
    out
}
