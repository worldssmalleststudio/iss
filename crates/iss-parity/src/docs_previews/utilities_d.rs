//! Real `iced_tiny_skia` previews for Sections 10-15
//! (Tables, Transitions & Animation, Transforms, Interactivity, SVG, Accessibility: 45 utilities).

use iss::{SvgLineCap, SvgLineJoin, SvgScene, SvgShape};

use crate::fixtures::ParityNode;

use super::{compare_row, PreviewSpec};

fn sample_table(table_cls: &'static str, caption: Option<(&'static str, &'static str)>) -> ParityNode {
    let cap = caption.map(|(cls, label)| (cls, ParityNode::text(label, "text-[10px] font-semibold text-fuchsia-300")));
    ParityNode::table(
        table_cls,
        cap,
        vec![
            ParityNode::table_row(
                "bg-violet-600/30",
                vec![
                    ParityNode::table_header("border border-white/20 px-2 py-1 text-left", ParityNode::text("Key", "text-[10px] font-bold text-white")),
                    ParityNode::table_header("border border-white/20 px-2 py-1 text-left", ParityNode::text("Value", "text-[10px] font-bold text-white")),
                ],
            ),
            ParityNode::table_row(
                "bg-white/5",
                vec![
                    ParityNode::table_cell("border border-white/15 px-2 py-1 text-left", ParityNode::text("ISS", "text-[10px] text-zinc-200")),
                    ParityNode::table_cell("border border-white/15 px-2 py-1 text-left", ParityNode::text("0.13", "font-mono text-[10px] text-violet-200")),
                ],
            ),
        ],
    )
}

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
    ParityNode::box_with(cls, ParityNode::text(title, "text-xs font-semibold text-white"))
}

fn tables_motion_specs() -> Vec<PreviewSpec> {
    vec![
        // Section 10: Tables (4)
        PreviewSpec::util("util-border-collapse", compare_row(vec![
            ("border-collapse", sample_table("w-40 border-collapse", None)),
            ("border-separate", sample_table("w-40 border-separate border-spacing-1.5", None)),
        ])),
        PreviewSpec::util("util-border-spacing", compare_row(vec![
            ("border-spacing-1", sample_table("w-40 border-separate border-spacing-1", None)),
            ("border-spacing-2.5", sample_table("w-40 border-separate border-spacing-2.5", None)),
        ])),
        PreviewSpec::util("util-table-layout", compare_row(vec![
            ("table-auto", sample_table("w-40 table-auto border-collapse", None)),
            ("table-fixed", sample_table("w-40 table-fixed border-collapse", None)),
        ])),
        PreviewSpec::util("util-caption-side", compare_row(vec![
            ("caption-top", sample_table("w-40 border-collapse caption-top", Some(("caption-top pb-1 text-left", "Top Caption")))),
            ("caption-bottom", sample_table("w-40 border-collapse caption-bottom", Some(("caption-bottom pt-1 text-left", "Bottom Caption")))),
        ])),
        // Section 11: Transitions & Animation (6)
        PreviewSpec::util("util-transition-property", compare_row(vec![
            ("0ms (start)", ParityNode::transition_box("w-20 h-12 rounded-lg bg-violet-600 transition-colors duration-300", "w-20 h-12 rounded-xl bg-fuchsia-400 transition-colors duration-300", 0.0, None)),
            ("150ms (mid)", ParityNode::transition_box("w-20 h-12 rounded-lg bg-violet-600 transition-colors duration-300", "w-20 h-12 rounded-xl bg-fuchsia-400 transition-colors duration-300", 150.0, None)),
            ("300ms (end)", ParityNode::transition_box("w-20 h-12 rounded-lg bg-violet-600 transition-colors duration-300", "w-20 h-12 rounded-xl bg-fuchsia-400 transition-colors duration-300", 300.0, None)),
        ])),
        PreviewSpec::util("util-transition-behavior", compare_row(vec![
            ("transition-normal", ParityNode::transition_box("w-20 h-12 rounded-lg bg-violet-600 transition-all transition-normal duration-300 opacity-100", "w-20 h-12 rounded-lg bg-fuchsia-400 transition-all transition-normal duration-300 opacity-40", 150.0, None)),
            ("transition-discrete", ParityNode::transition_box("w-20 h-12 rounded-lg bg-violet-600 transition-all transition-discrete duration-300 opacity-100", "w-20 h-12 rounded-lg bg-fuchsia-400 transition-all transition-discrete duration-300 opacity-40", 150.0, None)),
        ])),
        PreviewSpec::util("util-transition-duration", compare_row(vec![
            ("duration-150 @100ms", ParityNode::transition_box("w-16 h-12 rounded-lg bg-violet-600 transition-all duration-150", "w-24 h-12 rounded-xl bg-fuchsia-400 transition-all duration-150", 100.0, None)),
            ("duration-500 @100ms", ParityNode::transition_box("w-16 h-12 rounded-lg bg-violet-600 transition-all duration-500", "w-24 h-12 rounded-xl bg-fuchsia-400 transition-all duration-500", 100.0, None)),
        ])),
        PreviewSpec::util("util-transition-timing-function", compare_row(vec![
            ("ease-linear", ParityNode::transition_box("w-14 h-12 rounded-lg bg-violet-600 transition-all duration-300 ease-linear", "w-24 h-12 rounded-xl bg-fuchsia-400 transition-all duration-300 ease-linear", 120.0, None)),
            ("ease-out", ParityNode::transition_box("w-14 h-12 rounded-lg bg-violet-600 transition-all duration-300 ease-out", "w-24 h-12 rounded-xl bg-fuchsia-400 transition-all duration-300 ease-out", 120.0, None)),
            ("ease-in-out", ParityNode::transition_box("w-14 h-12 rounded-lg bg-violet-600 transition-all duration-300 ease-in-out", "w-24 h-12 rounded-xl bg-fuchsia-400 transition-all duration-300 ease-in-out", 120.0, None)),
        ])),
        PreviewSpec::util("util-transition-delay", compare_row(vec![
            ("delay-0 @150ms", ParityNode::transition_box("w-16 h-12 rounded-lg bg-violet-600 transition-all duration-300 delay-0", "w-24 h-12 rounded-xl bg-fuchsia-400 transition-all duration-300 delay-0", 150.0, None)),
            ("delay-150 @150ms", ParityNode::transition_box("w-16 h-12 rounded-lg bg-violet-600 transition-all duration-300 delay-150", "w-24 h-12 rounded-xl bg-fuchsia-400 transition-all duration-300 delay-150", 150.0, None)),
        ])),
        PreviewSpec::util("util-animation", compare_row(vec![
            ("animate-spin", ParityNode::animated_box("w-12 h-12 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-300 animate-spin", 0.18, None)),
            ("animate-pulse", ParityNode::animated_box("w-12 h-12 rounded-xl bg-violet-500 animate-pulse", 0.75, None)),
            ("animate-bounce", ParityNode::animated_box("w-12 h-12 rounded-full bg-fuchsia-400 animate-bounce", 0.35, None)),
        ])),
    ]
}

fn transform_specs() -> Vec<PreviewSpec> {
    vec![
        PreviewSpec::util("util-backface-visibility", compare_row(vec![
            ("backface-visible", ParityNode::box_with("w-24 h-14 rounded-xl bg-violet-600 backface-visible flex items-center justify-center", ParityNode::text("Front", "text-xs font-bold text-white"))),
            ("backface-hidden", ParityNode::box_with("w-24 h-14 rounded-xl bg-fuchsia-500 backface-hidden flex items-center justify-center", ParityNode::text("Hidden", "text-xs font-bold text-white"))),
        ])),
        PreviewSpec::util("util-perspective", compare_row(vec![
            ("perspective-dramatic", ParityNode::box_with("perspective-dramatic", ParityNode::empty_box("w-16 h-14 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-300 rotate-y-30"))),
            ("perspective-distant", ParityNode::box_with("perspective-distant", ParityNode::empty_box("w-16 h-14 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-300 rotate-y-30"))),
        ])),
        PreviewSpec::util("util-perspective-origin", compare_row(vec![
            ("perspective-origin-left", ParityNode::box_with("perspective-normal perspective-origin-left", ParityNode::empty_box("w-16 h-14 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-300 rotate-y-25"))),
            ("perspective-origin-right", ParityNode::box_with("perspective-normal perspective-origin-right", ParityNode::empty_box("w-16 h-14 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-300 rotate-y-25"))),
        ])),
        PreviewSpec::util("util-rotate", compare_row(vec![
            ("rotate-0", ParityNode::empty_box("w-14 h-14 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-300 rotate-0")),
            ("rotate-12", ParityNode::empty_box("w-14 h-14 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-300 rotate-12")),
            ("rotate-45", ParityNode::empty_box("w-14 h-14 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-300 rotate-45")),
        ])),
        PreviewSpec::util("util-scale", compare_row(vec![
            ("scale-75", ParityNode::empty_box("w-14 h-14 rounded-xl bg-violet-600 scale-75")),
            ("scale-100", ParityNode::empty_box("w-14 h-14 rounded-xl bg-purple-500 scale-100")),
            ("scale-125", ParityNode::empty_box("w-14 h-14 rounded-xl bg-fuchsia-400 scale-125")),
        ])),
        PreviewSpec::util("util-skew", compare_row(vec![
            ("skew-x-0", ParityNode::empty_box("w-16 h-12 rounded-lg bg-violet-600 skew-x-0")),
            ("skew-x-12", ParityNode::empty_box("w-16 h-12 rounded-lg bg-purple-500 skew-x-12")),
            ("-skew-y-12", ParityNode::empty_box("w-16 h-12 rounded-lg bg-fuchsia-400 -skew-y-12")),
        ])),
        PreviewSpec::util("util-transform", compare_row(vec![
            ("transform-none", ParityNode::empty_box("w-16 h-12 rounded-lg bg-violet-600 transform-none")),
            ("rotate-6 scale-110", ParityNode::empty_box("w-16 h-12 rounded-lg bg-linear-to-br from-violet-600 to-fuchsia-300 rotate-6 scale-110")),
        ])),
        PreviewSpec::util("util-transform-origin", compare_row(vec![
            ("origin-center", ParityNode::empty_box("w-14 h-12 rounded-lg bg-violet-600 origin-center rotate-12")),
            ("origin-top-left", ParityNode::empty_box("w-14 h-12 rounded-lg bg-purple-500 origin-top-left rotate-12")),
            ("origin-bottom-right", ParityNode::empty_box("w-14 h-12 rounded-lg bg-fuchsia-400 origin-bottom-right rotate-12")),
        ])),
        PreviewSpec::util("util-transform-style", compare_row(vec![
            ("transform-flat", ParityNode::box_with("w-20 h-14 rounded-xl bg-violet-600 transform-flat flex items-center justify-center", ParityNode::text("flat", "text-xs font-bold text-white"))),
            ("transform-3d", ParityNode::box_with("w-20 h-14 rounded-xl bg-fuchsia-500 transform-3d rotate-y-12 flex items-center justify-center", ParityNode::text("3d", "text-xs font-bold text-white"))),
        ])),
        PreviewSpec::util("util-translate", compare_row(vec![
            ("translate-x-0", ParityNode::empty_box("w-14 h-12 rounded-lg bg-violet-600 translate-x-0")),
            ("translate-x-3", ParityNode::empty_box("w-14 h-12 rounded-lg bg-purple-500 translate-x-3")),
            ("-translate-y-2", ParityNode::empty_box("w-14 h-12 rounded-lg bg-fuchsia-400 -translate-y-2")),
        ])),
        PreviewSpec::util("util-zoom", compare_row(vec![
            ("zoom-75", ParityNode::box_with("px-3 py-2 rounded-lg bg-violet-600 zoom-75", ParityNode::text("75%", "text-xs font-bold text-white"))),
            ("zoom-100", ParityNode::box_with("px-3 py-2 rounded-lg bg-purple-500 zoom-100", ParityNode::text("100%", "text-xs font-bold text-white"))),
            ("zoom-125", ParityNode::box_with("px-3 py-2 rounded-lg bg-fuchsia-500 zoom-125", ParityNode::text("125%", "text-xs font-bold text-white"))),
        ])),
    ]
}

fn interactivity_svg_a11y_specs() -> Vec<PreviewSpec> {
    vec![
        // Section 13: Interactivity (20)
        PreviewSpec::util("util-accent-color", compare_row(vec![
            ("accent-violet-500", ParityNode::native_checkbox("Sync", true, "accent-violet-500 text-xs text-white")),
            ("accent-fuchsia-400", ParityNode::native_checkbox("Glass", true, "accent-fuchsia-400 text-xs text-white")),
            ("accent-sky-400", ParityNode::native_checkbox("Blur", true, "accent-sky-400 text-xs text-white")),
        ])),
        PreviewSpec::util("util-appearance", compare_row(vec![
            ("appearance-auto", ParityNode::native_checkbox("Default", true, "appearance-auto accent-violet-500 text-xs text-white")),
            ("appearance-none", interactive_badge("Custom", "px-3.5 py-2 rounded-lg bg-violet-600/30 border border-violet-400 appearance-none")),
        ])),
        PreviewSpec::util("util-caret-color", compare_row(vec![
            ("caret-violet-400", ParityNode::native_text_input("Search...", "violet", "w-32 px-2.5 py-1.5 rounded-lg bg-white/10 border border-white/15 text-xs text-white caret-violet-400")),
            ("caret-fuchsia-300", ParityNode::native_text_input("Search...", "orchid", "w-32 px-2.5 py-1.5 rounded-lg bg-white/10 border border-white/15 text-xs text-white caret-fuchsia-300")),
        ])),
        PreviewSpec::util("util-color-scheme", compare_row(vec![
            ("scheme-dark", interactive_badge("Dark Chrome", "px-3.5 py-2 rounded-lg bg-[#120f1d] border border-white/15 scheme-dark")),
            ("scheme-light", ParityNode::box_with("px-3.5 py-2 rounded-lg bg-[#f3effb] border border-violet-300 scheme-light", ParityNode::text("Light Chrome", "text-xs font-semibold text-zinc-900"))),
        ])),
        PreviewSpec::util("util-cursor", compare_row(vec![
            ("cursor-pointer", interactive_badge("Pointer", "px-3 py-2 rounded-lg bg-violet-600 cursor-pointer")),
            ("cursor-grab", interactive_badge("Grab", "px-3 py-2 rounded-lg bg-purple-600 cursor-grab")),
            ("cursor-not-allowed", interactive_badge("Disabled", "px-3 py-2 rounded-lg bg-zinc-700 opacity-70 cursor-not-allowed")),
        ])),
        PreviewSpec::util("util-field-sizing", compare_row(vec![
            ("field-sizing-fixed", ParityNode::native_text_input("Fixed", "iss", "w-32 px-2.5 py-1.5 rounded-lg bg-white/10 border border-white/15 text-xs text-white field-sizing-fixed")),
            ("field-sizing-content", ParityNode::native_text_input("Content", "auto-fit", "w-32 px-2.5 py-1.5 rounded-lg bg-white/10 border border-violet-400/50 text-xs text-white field-sizing-content")),
        ])),
        PreviewSpec::util("util-pointer-events", compare_row(vec![
            ("pointer-events-auto", interactive_badge("Interactive", "px-3.5 py-2 rounded-lg bg-violet-600 pointer-events-auto")),
            ("pointer-events-none", interactive_badge("Pass-through", "px-3.5 py-2 rounded-lg bg-zinc-700/70 border border-dashed border-white/25 pointer-events-none")),
        ])),
        PreviewSpec::util("util-resize", compare_row(vec![
            ("resize-none", interactive_badge("Locked", "w-28 h-14 rounded-lg bg-white/10 border border-white/15 resize-none flex items-center justify-center")),
            ("resize-y", interactive_badge("Vertical", "w-28 h-14 rounded-lg bg-violet-600/30 border border-violet-400/50 resize-y flex items-center justify-center")),
            ("resize", interactive_badge("Both Axes", "w-28 h-14 rounded-lg bg-fuchsia-500/25 border border-fuchsia-300/50 resize flex items-center justify-center")),
        ])),
        PreviewSpec::util("util-scroll-behavior", compare_row(vec![
            ("scroll-auto", interactive_badge("Instant Jump", "px-3.5 py-2 rounded-lg bg-white/10 border border-white/15 scroll-auto")),
            ("scroll-smooth", interactive_badge("Smooth Glide", "px-3.5 py-2 rounded-lg bg-violet-600 scroll-smooth")),
        ])),
        PreviewSpec::util("util-scrollbar-color", compare_row(vec![
            ("violet thumb", ParityNode::row("w-36 h-16 p-2 rounded-lg bg-white/5 border border-white/10 justify-between items-center scrollbar-thumb-violet-500 scrollbar-track-zinc-900", vec![
                ParityNode::text("Scroll", "text-xs text-zinc-300"),
                ParityNode::empty_box("w-2 h-10 rounded-full bg-violet-500"),
            ])),
            ("fuchsia thumb", ParityNode::row("w-36 h-16 p-2 rounded-lg bg-white/5 border border-white/10 justify-between items-center scrollbar-thumb-fuchsia-400 scrollbar-track-zinc-900", vec![
                ParityNode::text("Scroll", "text-xs text-zinc-300"),
                ParityNode::empty_box("w-2 h-10 rounded-full bg-fuchsia-400"),
            ])),
        ])),
        PreviewSpec::util("util-scrollbar-width", compare_row(vec![
            ("scrollbar-auto", ParityNode::row("w-28 h-14 p-2 rounded-lg bg-white/5 border border-white/10 justify-between items-center scrollbar-auto", vec![
                ParityNode::text("Auto", "text-xs text-zinc-300"),
                ParityNode::empty_box("w-2.5 h-9 rounded-full bg-violet-500"),
            ])),
            ("scrollbar-thin", ParityNode::row("w-28 h-14 p-2 rounded-lg bg-white/5 border border-white/10 justify-between items-center scrollbar-thin", vec![
                ParityNode::text("Thin", "text-xs text-zinc-300"),
                ParityNode::empty_box("w-1 h-9 rounded-full bg-fuchsia-400"),
            ])),
            ("scrollbar-none", ParityNode::row("w-28 h-14 p-2 rounded-lg bg-white/5 border border-white/10 justify-between items-center scrollbar-none", vec![
                ParityNode::text("Hidden", "text-xs text-zinc-300"),
            ])),
        ])),
        PreviewSpec::util("util-scrollbar-gutter", compare_row(vec![
            ("scrollbar-gutter-auto", interactive_badge("Auto Gutter", "px-3 py-2 rounded-lg bg-white/10 border border-white/15 scrollbar-gutter-auto")),
            ("scrollbar-gutter-stable", interactive_badge("Stable Gutter", "px-3 py-2 rounded-lg bg-violet-600/40 border border-violet-400/50 scrollbar-gutter-stable")),
        ])),
        PreviewSpec::util("util-scroll-margin", compare_row(vec![
            ("scroll-m-2", ParityNode::box_with("p-2 bg-violet-500/20 border border-dashed border-violet-400/50 rounded-lg", interactive_badge("Anchor", "px-3 py-1.5 rounded bg-violet-600 scroll-m-2"))),
            ("scroll-m-6", ParityNode::box_with("p-4 bg-fuchsia-500/20 border border-dashed border-fuchsia-300/50 rounded-lg", interactive_badge("Anchor", "px-3 py-1.5 rounded bg-fuchsia-500 scroll-m-6"))),
        ])),
        PreviewSpec::util("util-scroll-padding", compare_row(vec![
            ("scroll-p-2", ParityNode::box_with("p-2 rounded-lg bg-white/5 border border-violet-400/40 scroll-p-2", interactive_badge("Snap Pad", "px-3 py-1.5 rounded bg-violet-600"))),
            ("scroll-p-6", ParityNode::box_with("p-4 rounded-lg bg-white/5 border border-fuchsia-300/40 scroll-p-6", interactive_badge("Snap Pad", "px-3 py-1.5 rounded bg-fuchsia-500"))),
        ])),
        PreviewSpec::util("util-scroll-snap-align", compare_row(vec![
            ("snap-start", interactive_badge("Start", "px-3 py-2 rounded-lg bg-violet-600 snap-start")),
            ("snap-center", interactive_badge("Center", "px-3 py-2 rounded-lg bg-purple-500 snap-center")),
            ("snap-end", interactive_badge("End", "px-3 py-2 rounded-lg bg-fuchsia-500 snap-end")),
        ])),
        PreviewSpec::util("util-scroll-snap-stop", compare_row(vec![
            ("snap-normal", interactive_badge("Skip Allowed", "px-3.5 py-2 rounded-lg bg-violet-600 snap-normal")),
            ("snap-always", interactive_badge("Always Stop", "px-3.5 py-2 rounded-lg bg-fuchsia-500 snap-always")),
        ])),
        PreviewSpec::util("util-scroll-snap-type", compare_row(vec![
            ("snap-x snap-mandatory", ParityNode::row("gap-1.5 snap-x snap-mandatory", vec![
                ParityNode::empty_box("w-8 h-10 rounded bg-violet-600 snap-start"),
                ParityNode::empty_box("w-8 h-10 rounded bg-purple-500 snap-start"),
                ParityNode::empty_box("w-8 h-10 rounded bg-fuchsia-400 snap-start"),
            ])),
            ("snap-y snap-proximity", ParityNode::col("gap-1 snap-y snap-proximity", vec![
                ParityNode::empty_box("w-16 h-4 rounded bg-violet-600 snap-center"),
                ParityNode::empty_box("w-16 h-4 rounded bg-fuchsia-400 snap-center"),
            ])),
        ])),
        PreviewSpec::util("util-touch-action", compare_row(vec![
            ("touch-auto", interactive_badge("Auto", "px-3 py-2 rounded-lg bg-violet-600 touch-auto")),
            ("touch-pan-x", interactive_badge("Pan X", "px-3 py-2 rounded-lg bg-purple-500 touch-pan-x")),
            ("touch-none", interactive_badge("None", "px-3 py-2 rounded-lg bg-fuchsia-500 touch-none")),
        ])),
        PreviewSpec::util("util-user-select", compare_row(vec![
            ("select-none", ParityNode::text("Locked Label", "text-xs font-semibold text-zinc-300 select-none")),
            ("select-text", ParityNode::text("Selectable", "text-xs font-semibold text-violet-200 select-text")),
            ("select-all", ParityNode::text("Select All", "text-xs font-semibold text-fuchsia-200 select-all")),
        ])),
        PreviewSpec::util("util-will-change", compare_row(vec![
            ("will-change-auto", interactive_badge("Auto", "px-3 py-2 rounded-lg bg-white/10 border border-white/15 will-change-auto")),
            ("will-change-transform", interactive_badge("Transform", "px-3 py-2 rounded-lg bg-violet-600 will-change-transform")),
            ("will-change-scroll", interactive_badge("Scroll", "px-3 py-2 rounded-lg bg-fuchsia-500 will-change-scroll")),
        ])),
        // Section 14: SVG (3)
        PreviewSpec::util("util-fill", compare_row(vec![
            ("fill-violet-500", ParityNode::svg(star_scene(), "w-14 h-14 fill-violet-500")),
            ("fill-fuchsia-300", ParityNode::svg(star_scene(), "w-14 h-14 fill-fuchsia-300")),
            ("fill-none stroke-sky-400", ParityNode::svg(star_scene(), "w-14 h-14 fill-none stroke-sky-400 stroke-2")),
        ])),
        PreviewSpec::util("util-stroke", compare_row(vec![
            ("stroke-violet-400", ParityNode::svg(star_scene(), "w-14 h-14 fill-violet-500/20 stroke-violet-400 stroke-2")),
            ("stroke-fuchsia-300", ParityNode::svg(star_scene(), "w-14 h-14 fill-fuchsia-400/20 stroke-fuchsia-300 stroke-2")),
            ("stroke-sky-400", ParityNode::svg(star_scene(), "w-14 h-14 fill-sky-400/20 stroke-sky-400 stroke-2")),
        ])),
        PreviewSpec::util("util-stroke-width", compare_row(vec![
            ("stroke-1", ParityNode::svg(star_scene(), "w-14 h-14 fill-none stroke-violet-400 stroke-1")),
            ("stroke-2", ParityNode::svg(star_scene(), "w-14 h-14 fill-none stroke-fuchsia-300 stroke-2")),
            ("stroke-4", ParityNode::svg(star_scene(), "w-14 h-14 fill-none stroke-sky-300 stroke-4")),
        ])),
        // Section 15: Accessibility (1)
        PreviewSpec::util("util-forced-color-adjust", compare_row(vec![
            ("forced-color-adjust-auto", interactive_badge("System Colors", "px-3.5 py-2 rounded-lg bg-violet-600 forced-color-adjust-auto")),
            ("forced-color-adjust-none", interactive_badge("Brand Preserved", "px-3.5 py-2 rounded-lg bg-linear-to-r from-violet-600 to-fuchsia-400 forced-color-adjust-none")),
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
