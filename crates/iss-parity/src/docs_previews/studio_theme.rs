//! Singular Royal Orchid Dusk studio design system for all 258 ISS documentation previews.
//!
//! Every utility, guide, concept, and interactive preview shares the exact same deep-dusk
//! canvas (`#111018`), smoked-dusk elevated surfaces (`#1a1826` / `#221f33`), Royal Orchid
//! primary accent (`#7c3aed` -> `#a78bfa`), soft Orchid Pink secondary highlight (`#f5d0fe`),
//! and precision dashed orchid guides (`bg-violet-500/10 border-violet-400/35`).

use iss::{IssColor, SvgLineCap, SvgLineJoin, SvgScene};

use crate::fixtures::ParityNode;

/// Singular Deep Dusk stage canvas (`#111018`).
pub const STUDIO_BG: IssColor = IssColor::from_hex_u32(0x111018);

/// Wraps any preview layout on the exact `#111018` Deep Dusk canvas so every WebP edge
/// matches `.iss-preview-stage` with zero visible rectangular image seam.
pub fn studio_backdrop(child: ParityNode) -> ParityNode {
    ParityNode::box_with("w-full h-full overflow-hidden bg-[#111018]", child)
}

/// Framed matte comparison tile on the flat `#111018` stage with quiet monospace caption.
pub fn studio_labeled_tile(label: &'static str, body: ParityNode) -> ParityNode {
    ParityNode::col(
        "flex-1 h-full p-2.5 gap-2 bg-[#1a1924] border border-white/8 rounded-2xl items-center justify-between",
        vec![
            ParityNode::box_with(
                "w-full flex-1 flex items-center justify-center overflow-hidden",
                body,
            ),
            ParityNode::text(label, "font-mono text-[10px] font-medium text-[#a5a0b8]"),
        ],
    )
}

/// Horizontal row of framed matte comparison tiles over the seamless `#111018` backdrop.
pub fn studio_compare_row(tiles: Vec<(&'static str, ParityNode)>) -> ParityNode {
    studio_backdrop(ParityNode::row(
        "w-full h-full p-3.5 gap-2.5 items-stretch",
        tiles
            .into_iter()
            .map(|(lbl, body)| studio_labeled_tile(lbl, body))
            .collect(),
    ))
}

/// Single-frame interactive preview shell (used by multi-frame segmented pill sets).
pub fn studio_frame_shell(badge: &'static str, body: ParityNode) -> ParityNode {
    studio_backdrop(ParityNode::col(
        "w-full h-full p-3.5 gap-2.5 items-center justify-between",
        vec![
            ParityNode::box_with(
                "w-full flex-1 bg-[#1a1924] border border-white/8 rounded-2xl flex items-center justify-center overflow-hidden p-3",
                body,
            ),
            ParityNode::text(badge, "font-mono text-[11px] font-medium text-[#c4b5fd]"),
        ],
    ))
}

/// Realistic smoked-dusk miniature desktop UI card with title, muted subtitle, and optional badge.
pub fn studio_card(
    width_cls: &'static str,
    title: &'static str,
    subtitle: &'static str,
    badge: Option<&'static str>,
) -> ParityNode {
    let mut header_children = vec![ParityNode::col(
        "flex-1 gap-0.5",
        vec![
            ParityNode::text(title, "text-[11px] font-semibold text-[#f2f0f7]"),
            ParityNode::text(subtitle, "text-[9px] text-[#a5a0b8]"),
        ],
    )];
    if let Some(pill) = badge {
        header_children.push(ParityNode::box_with(
            "px-2 py-0.5 rounded-full bg-violet-500/20 border border-violet-400/35",
            ParityNode::text(pill, "font-mono text-[9px] font-semibold text-[#c4b5fd]"),
        ));
    }
    ParityNode::row(
        width_cls,
        header_children,
    )
}

fn lucide_scene() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s
}

/// Crisp Lucide-style padlock icon (`24x24` viewBox) for Vault and security cards.
pub fn studio_icon_lock() -> SvgScene {
    lucide_scene()
        .path("M5 11 h14 a2 2 0 0 1 2 2 v7 a2 2 0 0 1 -2 2 H5 a2 2 0 0 1 -2 -2 v-7 a2 2 0 0 1 2 -2 Z")
        .path("M7 11 V7 a5 5 0 0 1 10 0 v4")
        .path("M12 15.5 v2")
}

/// Crisp Lucide-style stacked layers icon (`24x24` viewBox) for surface/token cards.
pub fn studio_icon_layers() -> SvgScene {
    lucide_scene()
        .path("M12 3 L2 8 L12 13 L22 8 Z")
        .path("M2 13 L12 18 L22 13")
        .path("M2 17.5 L12 22 L22 17.5")
}

/// Crisp Lucide-style responsive panel icon (`24x24` viewBox) for adaptive layout cards.
pub fn studio_icon_layout() -> SvgScene {
    lucide_scene()
        .path("M4 4 h16 a1.5 1.5 0 0 1 1.5 1.5 v13 a1.5 1.5 0 0 1 -1.5 1.5 H4 a1.5 1.5 0 0 1 -1.5 -1.5 v-13 A1.5 1.5 0 0 1 4 4 Z")
        .path("M9.5 4 v16")
        .path("M9.5 11.5 h12")
}

/// Crisp Lucide-style framed landscape icon (`24x24` viewBox) for floated media tiles.
pub fn studio_icon_image() -> SvgScene {
    lucide_scene()
        .path("M4.5 4.5 h15 a1.5 1.5 0 0 1 1.5 1.5 v12 a1.5 1.5 0 0 1 -1.5 1.5 h-15 A1.5 1.5 0 0 1 3 18 V6 a1.5 1.5 0 0 1 1.5 -1.5 Z")
        .path("M9 9.5 m-1.4 0 a1.4 1.4 0 1 0 2.8 0 a1.4 1.4 0 1 0 -2.8 0")
        .path("M21 15.5 l-4.5 -4.5 l-4.5 4.5 l-2.5 -2.5 L3.5 19")
}

/// Crisp geometric diamond-and-axis specimen mark (`24x24` viewBox) for transform,
/// border-radius, and opacity previews.
pub fn studio_icon_specimen() -> SvgScene {
    lucide_scene()
        .path("M12 3.5 L20.5 12 L12 20.5 L3.5 12 Z")
        .path("M12 8.2 L15.8 12 L12 15.8 L8.2 12 Z")
}

/// Tinted rounded-square icon tile rendering a crisp SVG icon natively in ISS.
pub fn studio_icon_tile(scene: SvgScene, outer_cls: &'static str, svg_cls: &'static str) -> ParityNode {
    ParityNode::box_with(outer_cls, ParityNode::svg(scene, svg_cls))
}

/// Clean geometric aspect-ratio frame displaying an inset dashed proportion guide and centered
/// ratio label (`1:1`, `16:9`, `4:3`).
pub fn studio_aspect_frame(ratio: &'static str, outer_cls: &'static str) -> ParityNode {
    ParityNode::box_with(
        outer_cls,
        ParityNode::box_with(
            "w-full h-full rounded-lg bg-violet-500/10 border border-dashed border-violet-400/35 flex items-center justify-center",
            ParityNode::text(ratio, "font-mono text-[11px] font-semibold text-[#e9d5ff]"),
        ),
    )
}

/// Clean media thumbnail tile with a crisp landscape SVG icon (used by float/clear previews).
pub fn studio_media_tile(outer_cls: &'static str) -> ParityNode {
    ParityNode::box_with(
        outer_cls,
        ParityNode::box_with(
            "w-full h-full bg-[#242038] flex items-center justify-center",
            ParityNode::svg(
                studio_icon_image(),
                "w-5 h-5 fill-none stroke-[#c4b5fd] stroke-[1.7]",
            ),
        ),
    )
}

/// High-contrast geometric specimen tile rendered natively in ISS for transform, opacity,
/// perspective, and border-radius previews.
pub fn studio_specimen_tile(seed: u8, size_cls: &'static str) -> ParityNode {
    let fill_cls = match seed % 3 {
        0 => "w-full h-full bg-linear-to-br from-[#7c3aed] via-[#6d28d9] to-[#4c1d95] flex items-center justify-center",
        1 => "w-full h-full bg-linear-to-br from-[#6d28d9] via-[#5b21b6] to-[#3b1578] flex items-center justify-center",
        _ => "w-full h-full bg-linear-to-br from-[#8b5cf6] via-[#6d28d9] to-[#4c1d95] flex items-center justify-center",
    };
    ParityNode::box_with(
        size_cls,
        ParityNode::box_with(
            fill_cls,
            ParityNode::svg(
                studio_icon_specimen(),
                "w-6 h-6 fill-none stroke-white/90 stroke-[1.7]",
            ),
        ),
    )
}

/// Rich color motif reserved strictly for utilities that demonstrate visual filters, masks, or
/// blur effects where high-contrast color gradients make the effect clearly legible.
pub fn studio_color_art(seed: u8, size_cls: &'static str) -> ParityNode {
    let top_cls = match seed % 6 {
        0 => "w-full h-full bg-radial-[at_28%_28%] from-[#f5d0fe] via-[#7c3aed] to-[#1a1333] flex items-center justify-center",
        1 => "w-full h-full bg-radial-[at_76%_24%] from-[#f0abfc] via-[#6d28d9] to-[#161229] flex items-center justify-center",
        2 => "w-full h-full bg-linear-to-br from-[#311b63] via-[#8b5cf6] to-[#f5d0fe] flex items-center justify-center",
        3 => "w-full h-full bg-radial-[at_32%_72%] from-[#c4b5fd] via-[#5b21b6] to-[#141124] flex items-center justify-center",
        4 => "w-full h-full bg-conic from-[#4c1d95] via-[#f5d0fe] to-[#4c1d95] flex items-center justify-center",
        _ => "w-full h-full bg-linear-to-tr from-[#1e1b4b] via-[#7c3aed] to-[#f5d0fe] flex items-center justify-center",
    };

    ParityNode::box_with(
        size_cls,
        ParityNode::box_with(
            top_cls,
            ParityNode::svg(
                studio_icon_specimen(),
                "w-7 h-7 fill-none stroke-white/85 stroke-[1.6]",
            ),
        ),
    )
}

/// Sleek tactile numbered tile for Flexbox & Grid previews (`01` active Royal Orchid,
/// `02`..`06` smoked-dusk elevated siblings).
pub fn studio_tile(label: &'static str, active: bool, size_cls: &'static str) -> ParityNode {
    let text_cls = if active {
        "font-mono text-[10px] font-bold text-white"
    } else {
        "font-mono text-[10px] font-semibold text-[#c4b5fd]"
    };
    ParityNode::box_with(size_cls, ParityNode::text(label, text_cls))
}

/// Returns the standardized Royal Orchid / Smoked Dusk surface classes for a numbered tile.
pub const fn studio_tile_surface(active: bool) -> &'static str {
    if active {
        "rounded-lg bg-violet-600 border border-violet-400/35 shadow-md flex items-center justify-center"
    } else {
        "rounded-lg bg-[#232034] border border-white/8 flex items-center justify-center"
    }
}

/// Precision dashed orchid track container wrapping flex/grid tiles.
pub fn studio_track(cls: &'static str, children: Vec<ParityNode>) -> ParityNode {
    ParityNode::box_with(
        "w-full p-2 rounded-xl bg-violet-500/8 border border-dashed border-violet-400/30",
        ParityNode::row(cls, children),
    )
}

/// Realistic miniature desktop UI card (`Deploy Release` + `main · 2m ago` + `Ship` button)
/// used inside padding & margin spacing previews instead of flat `"Content"` boxes.
pub fn studio_mini_deploy_card(extra_cls: &'static str) -> ParityNode {
    ParityNode::row(
        extra_cls,
        vec![
            ParityNode::col(
                "gap-0.5",
                vec![
                    ParityNode::text("Deploy Release", "text-[11px] font-semibold text-[#f2f0f7]"),
                    ParityNode::text("main · 2m ago", "font-mono text-[9px] text-[#a5a0b8]"),
                ],
            ),
            ParityNode::box_with(
                "px-2.5 py-1 rounded-md bg-violet-600 shadow-sm",
                ParityNode::text("Ship", "text-[10px] font-semibold text-white"),
            ),
        ],
    )
}

/// Compact version of the miniature desktop card for 3-column comparison tiles (`util-padding`/`util-margin`).
pub fn studio_compact_card(title: &'static str, extra_cls: &'static str) -> ParityNode {
    ParityNode::row(
        extra_cls,
        vec![
            ParityNode::empty_box("w-2 h-2 rounded-full bg-violet-400"),
            ParityNode::text(title, "text-[10px] font-semibold text-[#f2f0f7]"),
        ],
    )
}

/// Crisp smoked-dusk mini data table (`Crate` / `Target` / `Status`) with orchid status pills.
pub fn studio_data_table(
    table_cls: &'static str,
    caption: Option<(&'static str, &'static str)>,
) -> ParityNode {
    let cap = caption.map(|(cls, label)| {
        (
            cls,
            ParityNode::text(label, "font-mono text-[9px] font-semibold text-[#f5d0fe]"),
        )
    });
    ParityNode::table(
        table_cls,
        cap,
        vec![
            ParityNode::table_row(
                "bg-[#221f33]",
                vec![
                    ParityNode::table_header(
                        "border border-white/10 px-2 py-1 text-left",
                        ParityNode::text("Crate", "font-mono text-[9px] font-semibold text-[#c4b5fd]"),
                    ),
                    ParityNode::table_header(
                        "border border-white/10 px-2 py-1 text-left",
                        ParityNode::text("Status", "font-mono text-[9px] font-semibold text-[#c4b5fd]"),
                    ),
                ],
            ),
            ParityNode::table_row(
                "bg-[#171522]",
                vec![
                    ParityNode::table_cell(
                        "border border-white/8 px-2 py-1 text-left",
                        ParityNode::text("iss", "font-mono text-[9px] font-medium text-[#f2f0f7]"),
                    ),
                    ParityNode::table_cell(
                        "border border-white/8 px-2 py-1 text-left",
                        ParityNode::box_with(
                            "px-1.5 py-0.5 rounded bg-violet-600/30 border border-violet-400/35",
                            ParityNode::text("Ready", "font-mono text-[8px] font-semibold text-[#f5d0fe]"),
                        ),
                    ),
                ],
            ),
            ParityNode::table_row(
                "bg-[#1d1a2b]",
                vec![
                    ParityNode::table_cell(
                        "border border-white/8 px-2 py-1 text-left",
                        ParityNode::text("iss-core", "font-mono text-[9px] font-medium text-[#f2f0f7]"),
                    ),
                    ParityNode::table_cell(
                        "border border-white/8 px-2 py-1 text-left",
                        ParityNode::box_with(
                            "px-1.5 py-0.5 rounded bg-violet-600/20 border border-violet-400/25",
                            ParityNode::text("no_std", "font-mono text-[8px] font-semibold text-[#c4b5fd]"),
                        ),
                    ),
                ],
            ),
        ],
    )
}

/// Proportional ruler bar inside a smoked-dusk track (for Sizing utilities).
pub fn studio_ruler_row(bar_cls: &'static str, label: &'static str) -> ParityNode {
    ParityNode::box_with(
        "w-full p-1 rounded-lg bg-[#14121f] border border-white/6",
        ParityNode::box_with(
            bar_cls,
            ParityNode::text(label, "font-mono text-[9px] font-semibold text-white"),
        ),
    )
}

/// Transform preview card sitting inside a precision dashed orchid ghost footprint showing
/// the original un-transformed bounds.
pub fn studio_transform_ghost(
    ghost_cls: &'static str,
    transformed_cls: &'static str,
    seed: u8,
) -> ParityNode {
    ParityNode::stack(
        ghost_cls,
        vec![
            ParityNode::empty_box(
                "absolute inset-0 rounded-xl bg-violet-500/10 border border-dashed border-violet-400/40",
            ),
            ParityNode::box_with(
                "absolute inset-0 flex items-center justify-center",
                studio_specimen_tile(seed, transformed_cls),
            ),
        ],
    )
}

/// Sleek frosted glass panel over a rich layered Royal Orchid Dusk art backdrop
/// (for Backdrop Filter utilities).
pub fn studio_backdrop_art(size_cls: &'static str, glass_cls: &'static str, label: Option<&'static str>) -> ParityNode {
    let glass_node = match label {
        Some(txt) => ParityNode::box_with(
            glass_cls,
            ParityNode::text(txt, "text-[10px] font-semibold text-[#f2f0f7]"),
        ),
        None => ParityNode::empty_box(glass_cls),
    };
    ParityNode::stack(
        size_cls,
        vec![
            ParityNode::empty_box(
                "absolute inset-0 bg-linear-to-br from-[#2e1065] via-[#7c3aed] to-[#f0abfc]",
            ),
            ParityNode::empty_box(
                "absolute top-1.5 left-2 w-10 h-10 rounded-full bg-[#f5d0fe]/85",
            ),
            ParityNode::empty_box(
                "absolute bottom-1.5 right-2 w-12 h-8 rounded-lg bg-[#312e81]/90",
            ),
            ParityNode::empty_box(
                "absolute top-2.5 right-6 w-7 h-7 rounded-full bg-violet-300/80",
            ),
            ParityNode::box_with(
                "absolute inset-0 flex items-center justify-center p-2",
                glass_node,
            ),
        ],
    )
}
