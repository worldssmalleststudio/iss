//! Real `iced_tiny_skia` previews for Sections 10-15
//! (Tables, Transitions & Animation, Transforms, Interactivity, SVG, Accessibility: 45 utilities).
//!
//! Styled with the singular Royal Orchid Dusk studio system (`studio_theme.rs`).

use iss::{SvgLineCap, SvgLineJoin, SvgScene, SvgShape};

use crate::fixtures::ParityNode;

use super::studio_theme::{
    studio_data_table, studio_specimen_tile, studio_tile, studio_transform_ghost,
};
use super::{compare_row, PreviewSpec};

fn star_scene() -> SvgScene {
    let mut s = SvgScene::new(48.0, 48.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.shapes.push(SvgShape::Polygon(vec![
        (24.0, 5.0),
        (29.5, 17.5),
        (43.0, 18.8),
        (32.5, 27.6),
        (35.8, 41.0),
        (24.0, 33.8),
        (12.2, 41.0),
        (15.5, 27.6),
        (5.0, 18.8),
        (18.5, 17.5),
    ]));
    s
}

fn interactive_badge(title: &'static str, cls: &'static str) -> ParityNode {
    ParityNode::box_with(cls, ParityNode::text(title, "text-[11px] font-semibold text-[#f2f0f7]"))
}

fn tables_motion_specs() -> Vec<PreviewSpec> {
    vec![
        // Section 10: Tables (4)
        PreviewSpec::util("util-border-collapse", compare_row(vec![
            ("border-collapse", studio_data_table("w-44 border-collapse", None)),
            ("border-separate", studio_data_table("w-44 border-separate border-spacing-1.5", None)),
        ])),
        PreviewSpec::util("util-border-spacing", compare_row(vec![
            ("border-spacing-1", studio_data_table("w-44 border-separate border-spacing-1", None)),
            ("border-spacing-2.5", studio_data_table("w-44 border-separate border-spacing-2.5", None)),
        ])),
        PreviewSpec::util("util-table-layout", compare_row(vec![
            ("table-auto", studio_data_table("w-44 table-auto border-collapse", None)),
            ("table-fixed", studio_data_table("w-44 table-fixed border-collapse", None)),
        ])),
        PreviewSpec::util("util-caption-side", compare_row(vec![
            ("caption-top", studio_data_table("w-44 border-collapse caption-top", Some(("caption-top pb-1 text-left", "Workspace Crates")))),
            ("caption-bottom", studio_data_table("w-44 border-collapse caption-bottom", Some(("caption-bottom pt-1 text-left", "Workspace Crates")))),
        ])),
        // Section 11: Transitions & Animation (6)
        PreviewSpec::util("util-transition-property", compare_row(vec![
            ("0ms · start", ParityNode::transition_box("w-20 h-12 rounded-xl bg-violet-600 transition-colors duration-300 shadow-md", "w-20 h-12 rounded-xl bg-fuchsia-300 transition-colors duration-300 shadow-md", 0.0, None)),
            ("150ms · mid", ParityNode::transition_box("w-20 h-12 rounded-xl bg-violet-600 transition-colors duration-300 shadow-md", "w-20 h-12 rounded-xl bg-fuchsia-300 transition-colors duration-300 shadow-md", 150.0, None)),
            ("300ms · end", ParityNode::transition_box("w-20 h-12 rounded-xl bg-violet-600 transition-colors duration-300 shadow-md", "w-20 h-12 rounded-xl bg-fuchsia-300 transition-colors duration-300 shadow-md", 300.0, None)),
        ])),
        PreviewSpec::util("util-transition-behavior", compare_row(vec![
            ("transition-normal", ParityNode::transition_box("w-22 h-12 rounded-xl bg-violet-600 transition-all transition-normal duration-300 opacity-100", "w-22 h-12 rounded-xl bg-fuchsia-300 transition-all transition-normal duration-300 opacity-40", 150.0, None)),
            ("transition-discrete", ParityNode::transition_box("w-22 h-12 rounded-xl bg-violet-600 transition-all transition-discrete duration-300 opacity-100", "w-22 h-12 rounded-xl bg-fuchsia-300 transition-all transition-discrete duration-300 opacity-40", 150.0, None)),
        ])),
        PreviewSpec::util("util-transition-duration", compare_row(vec![
            ("duration-150 @100ms", ParityNode::transition_box("w-16 h-12 rounded-xl bg-violet-600 transition-all duration-150", "w-26 h-12 rounded-xl bg-fuchsia-300 transition-all duration-150", 100.0, None)),
            ("duration-500 @100ms", ParityNode::transition_box("w-16 h-12 rounded-xl bg-violet-600 transition-all duration-500", "w-26 h-12 rounded-xl bg-fuchsia-300 transition-all duration-500", 100.0, None)),
        ])),
        PreviewSpec::util("util-transition-timing-function", compare_row(vec![
            ("ease-linear", ParityNode::transition_box("w-14 h-12 rounded-xl bg-violet-600 transition-all duration-300 ease-linear", "w-24 h-12 rounded-xl bg-fuchsia-300 transition-all duration-300 ease-linear", 120.0, None)),
            ("ease-out", ParityNode::transition_box("w-14 h-12 rounded-xl bg-violet-600 transition-all duration-300 ease-out", "w-24 h-12 rounded-xl bg-fuchsia-300 transition-all duration-300 ease-out", 120.0, None)),
            ("ease-in-out", ParityNode::transition_box("w-14 h-12 rounded-xl bg-violet-600 transition-all duration-300 ease-in-out", "w-24 h-12 rounded-xl bg-fuchsia-300 transition-all duration-300 ease-in-out", 120.0, None)),
        ])),
        PreviewSpec::util("util-transition-delay", compare_row(vec![
            ("delay-0 @150ms", ParityNode::transition_box("w-16 h-12 rounded-xl bg-violet-600 transition-all duration-300 delay-0", "w-26 h-12 rounded-xl bg-fuchsia-300 transition-all duration-300 delay-0", 150.0, None)),
            ("delay-150 @150ms", ParityNode::transition_box("w-16 h-12 rounded-xl bg-violet-600 transition-all duration-300 delay-150", "w-26 h-12 rounded-xl bg-fuchsia-300 transition-all duration-300 delay-150", 150.0, None)),
        ])),
        PreviewSpec::util("util-animation", compare_row(vec![
            ("animate-spin", ParityNode::animated_box("w-12 h-12 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-200 animate-spin shadow-md", 0.18, None)),
            ("animate-pulse", ParityNode::animated_box("w-12 h-12 rounded-xl bg-violet-500 animate-pulse shadow-md", 0.75, None)),
            ("animate-bounce", ParityNode::animated_box("w-12 h-12 rounded-full bg-fuchsia-300 animate-bounce shadow-md", 0.35, None)),
        ])),
    ]
}

fn transform_specs() -> Vec<PreviewSpec> {
    vec![
        PreviewSpec::util("util-backface-visibility", compare_row(vec![
            ("backface-visible", ParityNode::box_with("w-24 h-14 rounded-xl bg-violet-600 border border-violet-400/35 shadow-md backface-visible flex items-center justify-center", ParityNode::text("Front", "font-mono text-[10px] font-bold text-white"))),
            ("backface-hidden", ParityNode::box_with("w-24 h-14 rounded-xl bg-[#221f33] border border-white/10 shadow-md backface-hidden flex items-center justify-center", ParityNode::text("Hidden", "font-mono text-[10px] font-bold text-[#c4b5fd]"))),
        ])),
        PreviewSpec::util("util-perspective", compare_row(vec![
            ("perspective-dramatic", ParityNode::box_with("perspective-dramatic", studio_specimen_tile(0, "w-20 h-14 rounded-xl overflow-hidden border border-white/15 rotate-y-30 shadow-lg"))),
            ("perspective-distant", ParityNode::box_with("perspective-distant", studio_specimen_tile(0, "w-20 h-14 rounded-xl overflow-hidden border border-white/15 rotate-y-30 shadow-lg"))),
        ])),
        PreviewSpec::util("util-perspective-origin", compare_row(vec![
            ("origin-left", ParityNode::box_with("perspective-normal perspective-origin-left", studio_specimen_tile(1, "w-20 h-14 rounded-xl overflow-hidden border border-white/15 rotate-y-25 shadow-lg"))),
            ("origin-right", ParityNode::box_with("perspective-normal perspective-origin-right", studio_specimen_tile(1, "w-20 h-14 rounded-xl overflow-hidden border border-white/15 rotate-y-25 shadow-lg"))),
        ])),
        PreviewSpec::util("util-rotate", compare_row(vec![
            ("rotate-0", studio_transform_ghost("w-20 h-16 items-center justify-center", "w-16 h-12 rounded-lg overflow-hidden border border-white/15 rotate-0 shadow-md", 0)),
            ("rotate-12", studio_transform_ghost("w-20 h-16 items-center justify-center", "w-16 h-12 rounded-lg overflow-hidden border border-white/15 rotate-12 shadow-md", 1)),
            ("rotate-45", studio_transform_ghost("w-20 h-16 items-center justify-center", "w-16 h-12 rounded-lg overflow-hidden border border-white/15 rotate-45 shadow-md", 2)),
        ])),
        PreviewSpec::util("util-scale", compare_row(vec![
            ("scale-75", studio_transform_ghost("w-20 h-16 items-center justify-center", "w-16 h-12 rounded-lg overflow-hidden border border-white/15 scale-75 shadow-md", 0)),
            ("scale-100", studio_transform_ghost("w-20 h-16 items-center justify-center", "w-16 h-12 rounded-lg overflow-hidden border border-white/15 scale-100 shadow-md", 1)),
            ("scale-125", studio_transform_ghost("w-20 h-16 items-center justify-center", "w-16 h-12 rounded-lg overflow-hidden border border-white/15 scale-125 shadow-md", 2)),
        ])),
        PreviewSpec::util("util-skew", compare_row(vec![
            ("skew-x-0", studio_transform_ghost("w-20 h-16 items-center justify-center", "w-16 h-11 rounded-lg overflow-hidden border border-white/15 skew-x-0 shadow-md", 0)),
            ("skew-x-12", studio_transform_ghost("w-20 h-16 items-center justify-center", "w-16 h-11 rounded-lg overflow-hidden border border-white/15 skew-x-12 shadow-md", 1)),
            ("-skew-y-12", studio_transform_ghost("w-20 h-16 items-center justify-center", "w-16 h-11 rounded-lg overflow-hidden border border-white/15 -skew-y-12 shadow-md", 2)),
        ])),
        PreviewSpec::util("util-transform", compare_row(vec![
            ("transform-none", studio_transform_ghost("w-24 h-16 items-center justify-center", "w-20 h-12 rounded-lg overflow-hidden border border-white/15 transform-none shadow-md", 0)),
            ("rotate-6 scale-110", studio_transform_ghost("w-24 h-16 items-center justify-center", "w-20 h-12 rounded-lg overflow-hidden border border-white/15 rotate-6 scale-110 shadow-lg", 1)),
        ])),
        PreviewSpec::util("util-transform-origin", compare_row(vec![
            ("origin-center", studio_transform_ghost("w-20 h-16 items-center justify-center", "w-15 h-11 rounded-lg overflow-hidden border border-white/15 origin-center rotate-12 shadow-md", 0)),
            ("origin-top-left", studio_transform_ghost("w-20 h-16 items-center justify-center", "w-15 h-11 rounded-lg overflow-hidden border border-white/15 origin-top-left rotate-12 shadow-md", 1)),
            ("origin-bottom-right", studio_transform_ghost("w-20 h-16 items-center justify-center", "w-15 h-11 rounded-lg overflow-hidden border border-white/15 origin-bottom-right rotate-12 shadow-md", 2)),
        ])),
        PreviewSpec::util("util-transform-style", compare_row(vec![
            ("transform-flat", ParityNode::box_with("w-24 h-14 rounded-xl bg-[#221f33] border border-white/10 transform-flat flex items-center justify-center shadow-md", ParityNode::text("flat", "font-mono text-[10px] font-semibold text-[#c4b5fd]"))),
            ("transform-3d", ParityNode::box_with("w-24 h-14 rounded-xl bg-violet-600 border border-violet-400/35 transform-3d rotate-y-12 flex items-center justify-center shadow-lg", ParityNode::text("preserve-3d", "font-mono text-[10px] font-semibold text-white"))),
        ])),
        PreviewSpec::util("util-translate", compare_row(vec![
            ("translate-x-0", studio_transform_ghost("w-20 h-16 items-center justify-center", "w-15 h-11 rounded-lg overflow-hidden border border-white/15 translate-x-0 shadow-md", 0)),
            ("translate-x-3", studio_transform_ghost("w-20 h-16 items-center justify-center", "w-15 h-11 rounded-lg overflow-hidden border border-white/15 translate-x-3 shadow-md", 1)),
            ("-translate-y-2", studio_transform_ghost("w-20 h-16 items-center justify-center", "w-15 h-11 rounded-lg overflow-hidden border border-white/15 -translate-y-2 shadow-md", 2)),
        ])),
        PreviewSpec::util("util-zoom", compare_row(vec![
            ("zoom-75", ParityNode::box_with("px-3 py-2 rounded-xl bg-[#221f33] border border-white/10 zoom-75", ParityNode::text("75%", "font-mono text-[10px] font-semibold text-[#c4b5fd]"))),
            ("zoom-100", ParityNode::box_with("px-3 py-2 rounded-xl bg-[#2b2447] border border-violet-400/30 zoom-100", ParityNode::text("100%", "font-mono text-[10px] font-semibold text-[#f2f0f7]"))),
            ("zoom-125", ParityNode::box_with("px-3 py-2 rounded-xl bg-violet-600 border border-violet-400/35 zoom-125 shadow-md", ParityNode::text("125%", "font-mono text-[10px] font-semibold text-white"))),
        ])),
    ]
}

fn interactivity_svg_a11y_specs() -> Vec<PreviewSpec> {
    vec![
        // Section 13: Interactivity (20)
        PreviewSpec::util("util-accent-color", compare_row(vec![
            ("accent-violet-500", ParityNode::native_checkbox("Sync", true, "accent-violet-500 text-xs text-[#f2f0f7]")),
            ("accent-fuchsia-300", ParityNode::native_checkbox("Glass", true, "accent-fuchsia-300 text-xs text-[#f2f0f7]")),
            ("accent-indigo-400", ParityNode::native_checkbox("Blur", true, "accent-indigo-400 text-xs text-[#f2f0f7]")),
        ])),
        PreviewSpec::util("util-appearance", compare_row(vec![
            ("appearance-auto", ParityNode::native_checkbox("Default Control", true, "appearance-auto accent-violet-500 text-xs text-[#f2f0f7]")),
            ("appearance-none", interactive_badge("Custom Surface", "px-3.5 py-2 rounded-xl bg-[#221f33] border border-violet-400/45 appearance-none shadow-md")),
        ])),
        PreviewSpec::util("util-caret-color", compare_row(vec![
            ("caret-violet-400", ParityNode::native_text_input("Search...", "violet", "w-36 px-3 py-1.5 rounded-xl bg-[#14121f] border border-white/10 text-xs text-[#f2f0f7] caret-violet-400")),
            ("caret-fuchsia-300", ParityNode::native_text_input("Search...", "orchid", "w-36 px-3 py-1.5 rounded-xl bg-[#14121f] border border-violet-400/35 text-xs text-[#f2f0f7] caret-fuchsia-300")),
        ])),
        PreviewSpec::util("util-color-scheme", compare_row(vec![
            ("scheme-dark", interactive_badge("Royal Orchid Dusk", "px-3.5 py-2 rounded-xl bg-[#14121f] border border-white/12 scheme-dark shadow-md")),
            ("scheme-light", ParityNode::box_with("px-3.5 py-2 rounded-xl bg-[#f3effb] border border-violet-300 scheme-light shadow-md", ParityNode::text("Light Surface", "text-[11px] font-semibold text-[#171422]"))),
        ])),
        PreviewSpec::util("util-cursor", compare_row(vec![
            ("cursor-pointer", interactive_badge("Pointer", "px-3.5 py-2 rounded-xl bg-violet-600 border border-violet-400/35 shadow-md cursor-pointer")),
            ("cursor-grab", interactive_badge("Grab", "px-3.5 py-2 rounded-xl bg-[#221f33] border border-white/10 cursor-grab")),
            ("cursor-not-allowed", interactive_badge("Disabled", "px-3.5 py-2 rounded-xl bg-[#1b1927] border border-white/6 opacity-60 cursor-not-allowed")),
        ])),
        PreviewSpec::util("util-field-sizing", compare_row(vec![
            ("field-sizing-fixed", ParityNode::native_text_input("Fixed", "iss", "w-36 px-3 py-1.5 rounded-xl bg-[#14121f] border border-white/10 text-xs text-[#f2f0f7] field-sizing-fixed")),
            ("field-sizing-content", ParityNode::native_text_input("Content", "auto-fit", "w-36 px-3 py-1.5 rounded-xl bg-[#14121f] border border-violet-400/40 text-xs text-[#f2f0f7] field-sizing-content")),
        ])),
        PreviewSpec::util("util-pointer-events", compare_row(vec![
            ("pointer-events-auto", interactive_badge("Interactive", "px-3.5 py-2 rounded-xl bg-violet-600 border border-violet-400/35 shadow-md pointer-events-auto")),
            ("pointer-events-none", interactive_badge("Pass-through", "px-3.5 py-2 rounded-xl bg-[#221f33]/70 border border-dashed border-violet-400/35 pointer-events-none")),
        ])),
        PreviewSpec::util("util-resize", compare_row(vec![
            ("resize-none", interactive_badge("Locked", "w-28 h-14 rounded-xl bg-[#221f33] border border-white/8 resize-none flex items-center justify-center")),
            ("resize-y", interactive_badge("Vertical", "w-28 h-14 rounded-xl bg-[#221f33] border border-violet-400/40 resize-y flex items-center justify-center")),
            ("resize", interactive_badge("Both Axes", "w-28 h-14 rounded-xl bg-violet-600/25 border border-fuchsia-300/45 resize flex items-center justify-center")),
        ])),
        PreviewSpec::util("util-scroll-behavior", compare_row(vec![
            ("scroll-auto", interactive_badge("Instant Jump", "px-3.5 py-2 rounded-xl bg-[#221f33] border border-white/10 scroll-auto")),
            ("scroll-smooth", interactive_badge("Smooth Glide", "px-3.5 py-2 rounded-xl bg-violet-600 border border-violet-400/35 shadow-md scroll-smooth")),
        ])),
        PreviewSpec::util("util-scrollbar-color", compare_row(vec![
            ("violet thumb", ParityNode::row("w-38 h-16 px-3 py-2 rounded-xl bg-[#221f33] border border-white/8 justify-between items-center scrollbar-thumb-violet-500 scrollbar-track-zinc-900", vec![
                ParityNode::col("gap-0.5", vec![
                    ParityNode::text("Changelog", "text-[10px] font-semibold text-[#f2f0f7]"),
                    ParityNode::text("Scrollable list", "text-[9px] text-[#a5a0b8]"),
                ]),
                ParityNode::empty_box("w-1.5 h-10 rounded-full bg-violet-500"),
            ])),
            ("orchid thumb", ParityNode::row("w-38 h-16 px-3 py-2 rounded-xl bg-[#221f33] border border-white/8 justify-between items-center scrollbar-thumb-fuchsia-300 scrollbar-track-zinc-900", vec![
                ParityNode::col("gap-0.5", vec![
                    ParityNode::text("Changelog", "text-[10px] font-semibold text-[#f2f0f7]"),
                    ParityNode::text("Scrollable list", "text-[9px] text-[#a5a0b8]"),
                ]),
                ParityNode::empty_box("w-1.5 h-10 rounded-full bg-fuchsia-300"),
            ])),
        ])),
        PreviewSpec::util("util-scrollbar-width", compare_row(vec![
            ("scrollbar-auto", ParityNode::row("w-28 h-14 px-2.5 py-2 rounded-xl bg-[#221f33] border border-white/8 justify-between items-center scrollbar-auto", vec![
                ParityNode::text("Auto", "text-[10px] font-medium text-[#f2f0f7]"),
                ParityNode::empty_box("w-2 h-9 rounded-full bg-violet-500"),
            ])),
            ("scrollbar-thin", ParityNode::row("w-28 h-14 px-2.5 py-2 rounded-xl bg-[#221f33] border border-white/8 justify-between items-center scrollbar-thin", vec![
                ParityNode::text("Thin", "text-[10px] font-medium text-[#f2f0f7]"),
                ParityNode::empty_box("w-1 h-9 rounded-full bg-fuchsia-300"),
            ])),
            ("scrollbar-none", ParityNode::row("w-28 h-14 px-2.5 py-2 rounded-xl bg-[#221f33] border border-white/8 justify-between items-center scrollbar-none", vec![
                ParityNode::text("Hidden", "text-[10px] font-medium text-[#a5a0b8]"),
            ])),
        ])),
        PreviewSpec::util("util-scrollbar-gutter", compare_row(vec![
            ("gutter-auto", interactive_badge("Auto Gutter", "px-3.5 py-2 rounded-xl bg-[#221f33] border border-white/10 scrollbar-gutter-auto")),
            ("gutter-stable", interactive_badge("Stable Gutter", "px-3.5 py-2 rounded-xl bg-violet-600/30 border border-violet-400/45 scrollbar-gutter-stable")),
        ])),
        PreviewSpec::util("util-scroll-margin", compare_row(vec![
            ("scroll-m-2", ParityNode::box_with("p-2 bg-violet-500/12 border border-dashed border-violet-400/45 rounded-xl", interactive_badge("Anchor", "px-3 py-1.5 rounded-lg bg-[#221f33] border border-white/10 scroll-m-2"))),
            ("scroll-m-6", ParityNode::box_with("p-4 bg-violet-500/12 border border-dashed border-violet-400/45 rounded-xl", interactive_badge("Anchor", "px-3 py-1.5 rounded-lg bg-violet-600 border border-violet-400/35 scroll-m-6"))),
        ])),
        PreviewSpec::util("util-scroll-padding", compare_row(vec![
            ("scroll-p-2", ParityNode::box_with("p-2 rounded-xl bg-violet-500/10 border border-violet-400/35 scroll-p-2", interactive_badge("Snap Pad", "px-3 py-1.5 rounded-lg bg-[#221f33] border border-white/10"))),
            ("scroll-p-6", ParityNode::box_with("p-4 rounded-xl bg-violet-500/10 border border-fuchsia-300/35 scroll-p-6", interactive_badge("Snap Pad", "px-3 py-1.5 rounded-lg bg-violet-600 border border-violet-400/35"))),
        ])),
        PreviewSpec::util("util-scroll-snap-align", compare_row(vec![
            ("snap-start", interactive_badge("Start", "px-3.5 py-2 rounded-xl bg-[#221f33] border border-white/10 snap-start")),
            ("snap-center", interactive_badge("Center", "px-3.5 py-2 rounded-xl bg-violet-600 border border-violet-400/35 shadow-md snap-center")),
            ("snap-end", interactive_badge("End", "px-3.5 py-2 rounded-xl bg-[#221f33] border border-white/10 snap-end")),
        ])),
        PreviewSpec::util("util-scroll-snap-stop", compare_row(vec![
            ("snap-normal", interactive_badge("Skip Allowed", "px-3.5 py-2 rounded-xl bg-[#221f33] border border-white/10 snap-normal")),
            ("snap-always", interactive_badge("Always Stop", "px-3.5 py-2 rounded-xl bg-violet-600 border border-violet-400/35 shadow-md snap-always")),
        ])),
        PreviewSpec::util("util-scroll-snap-type", compare_row(vec![
            ("snap-x snap-mandatory", ParityNode::row("gap-1.5 snap-x snap-mandatory", vec![
                studio_tile("01", true, "w-10 h-12 rounded-lg bg-violet-600 border border-violet-400/35 shadow-md flex items-center justify-center snap-start"),
                studio_tile("02", false, "w-10 h-12 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center snap-start"),
                studio_tile("03", false, "w-10 h-12 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center snap-start"),
            ])),
            ("snap-y snap-proximity", ParityNode::col("gap-1.5 snap-y snap-proximity", vec![
                studio_tile("01", true, "w-20 h-6 rounded-lg bg-violet-600 border border-violet-400/35 shadow-md flex items-center justify-center snap-center"),
                studio_tile("02", false, "w-20 h-6 rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center snap-center"),
            ])),
        ])),
        PreviewSpec::util("util-touch-action", compare_row(vec![
            ("touch-auto", interactive_badge("Auto", "px-3 py-2 rounded-xl bg-[#221f33] border border-white/10 touch-auto")),
            ("touch-pan-x", interactive_badge("Pan X", "px-3 py-2 rounded-xl bg-violet-600 border border-violet-400/35 shadow-md touch-pan-x")),
            ("touch-none", interactive_badge("None", "px-3 py-2 rounded-xl bg-[#221f33] border border-fuchsia-300/35 touch-none")),
        ])),
        PreviewSpec::util("util-user-select", compare_row(vec![
            ("select-none", ParityNode::box_with("px-3 py-2 rounded-xl bg-[#221f33] border border-white/8", ParityNode::text("Locked Label", "text-[11px] font-semibold text-[#a5a0b8] select-none"))),
            ("select-text", ParityNode::box_with("px-3 py-2 rounded-xl bg-[#221f33] border border-violet-400/30", ParityNode::text("Selectable", "text-[11px] font-semibold text-[#f2f0f7] select-text"))),
            ("select-all", ParityNode::box_with("px-3 py-2 rounded-xl bg-violet-600/25 border border-fuchsia-300/35", ParityNode::text("Select All", "text-[11px] font-semibold text-[#f5d0fe] select-all"))),
        ])),
        PreviewSpec::util("util-will-change", compare_row(vec![
            ("will-change-auto", interactive_badge("Auto", "px-3 py-2 rounded-xl bg-[#221f33] border border-white/10 will-change-auto")),
            ("will-change-transform", interactive_badge("Transform", "px-3 py-2 rounded-xl bg-violet-600 border border-violet-400/35 shadow-md will-change-transform")),
            ("will-change-scroll", interactive_badge("Scroll", "px-3 py-2 rounded-xl bg-[#221f33] border border-fuchsia-300/35 will-change-scroll")),
        ])),
        // Section 14: SVG (3)
        PreviewSpec::util("util-fill", compare_row(vec![
            ("fill-violet-500", ParityNode::svg(star_scene(), "w-14 h-14 fill-violet-500")),
            ("fill-fuchsia-200", ParityNode::svg(star_scene(), "w-14 h-14 fill-fuchsia-200")),
            ("fill-none stroke-violet-300", ParityNode::svg(star_scene(), "w-14 h-14 fill-none stroke-violet-300 stroke-2")),
        ])),
        PreviewSpec::util("util-stroke", compare_row(vec![
            ("stroke-violet-400", ParityNode::svg(star_scene(), "w-14 h-14 fill-violet-500/20 stroke-violet-400 stroke-2")),
            ("stroke-fuchsia-200", ParityNode::svg(star_scene(), "w-14 h-14 fill-fuchsia-300/20 stroke-fuchsia-200 stroke-2")),
            ("stroke-indigo-400", ParityNode::svg(star_scene(), "w-14 h-14 fill-indigo-400/20 stroke-indigo-400 stroke-2")),
        ])),
        PreviewSpec::util("util-stroke-width", compare_row(vec![
            ("stroke-1", ParityNode::svg(star_scene(), "w-14 h-14 fill-none stroke-violet-400 stroke-1")),
            ("stroke-2", ParityNode::svg(star_scene(), "w-14 h-14 fill-none stroke-violet-300 stroke-2")),
            ("stroke-4", ParityNode::svg(star_scene(), "w-14 h-14 fill-none stroke-fuchsia-200 stroke-4")),
        ])),
        // Section 15: Accessibility (1)
        PreviewSpec::util("util-forced-color-adjust", compare_row(vec![
            ("forced-color-adjust-auto", interactive_badge("System Colors", "px-3.5 py-2 rounded-xl bg-[#221f33] border border-white/10 forced-color-adjust-auto")),
            ("forced-color-adjust-none", interactive_badge("Brand Preserved", "px-3.5 py-2 rounded-xl bg-linear-to-r from-violet-600 to-fuchsia-300 shadow-md forced-color-adjust-none")),
        ])),
    ]
}

pub fn specs() -> Vec<PreviewSpec> {
    let mut out = Vec::with_capacity(45);
    out.extend(tables_motion_specs());
    out.extend(transform_specs());
    out.extend(interactivity_svg_a11y_specs());
    out
}
