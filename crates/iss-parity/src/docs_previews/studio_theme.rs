//! Matte Carbon + Vermilion studio design system for all ISS documentation previews.
//!
//! Every utility, guide, concept, and interactive preview shares the exact same matte carbon
//! stage canvas (`#111113`), elevated surfaces (`#151517` / `#1c1c1f`), Vermilion
//! primary accent (`#ea580c` -> `#f97316`), warm amber highlight (`#fdba74`),
//! and precision dashed guides (`bg-orange-500/10 border-orange-400/35`).

use iss::{IssColor, SvgLineCap, SvgLineJoin, SvgScene};

use crate::fixtures::ParityNode;

/// Matte Carbon stage canvas (`#111113`).
pub const STUDIO_BG: IssColor = IssColor::from_hex_u32(0x111113);

/// Wraps any preview layout on the exact `#111113` Matte Carbon canvas so every WebP edge
/// matches `.iss-preview-stage` with zero visible rectangular image seam.
pub fn studio_backdrop(child: ParityNode) -> ParityNode {
    ParityNode::box_with("w-full h-full overflow-hidden bg-[#111113]", child)
}

/// Framed matte comparison tile on the flat `#111113` stage with quiet caption.
pub fn studio_labeled_tile(label: &'static str, body: ParityNode) -> ParityNode {
    ParityNode::col(
        "flex-1 h-full p-2.5 gap-2 bg-[#151517] border border-white/8 rounded-2xl items-center justify-between",
        vec![
            ParityNode::box_with(
                "w-full flex-1 flex items-center justify-center overflow-hidden",
                body,
            ),
            ParityNode::text(label, "font-mono text-[10px] font-medium text-[#a1a1aa]"),
        ],
    )
}

/// Horizontal row of framed matte comparison tiles over the seamless `#111113` backdrop.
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
                "w-full flex-1 bg-[#151517] border border-white/8 rounded-2xl flex items-center justify-center overflow-hidden p-3",
                body,
            ),
            ParityNode::text(badge, "font-mono text-[11px] font-medium text-[#fb923c]"),
        ],
    ))
}

/// Realistic matte-carbon miniature desktop UI card with title, muted subtitle, and optional badge.
pub fn studio_card(
    width_cls: &'static str,
    title: &'static str,
    subtitle: &'static str,
    badge: Option<&'static str>,
) -> ParityNode {
    let mut header_children = vec![ParityNode::col(
        "flex-1 gap-0.5",
        vec![
            ParityNode::text(title, "text-[11px] font-semibold text-[#f4f4f5]"),
            ParityNode::text(subtitle, "text-[9px] text-[#a1a1aa]"),
        ],
    )];
    if let Some(pill) = badge {
        header_children.push(ParityNode::box_with(
            "px-2 py-0.5 rounded-full bg-orange-500/18 border border-orange-400/35",
            ParityNode::text(pill, "text-[9px] font-semibold text-[#fdba74]"),
        ));
    }
    ParityNode::row(width_cls, header_children)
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
            "w-full h-full rounded-lg bg-orange-500/10 border border-dashed border-orange-400/35 flex items-center justify-center",
            ParityNode::text(ratio, "text-[11px] font-semibold text-[#fdba74]"),
        ),
    )
}

/// Clean media thumbnail tile with a crisp landscape SVG icon (used by float/clear previews).
pub fn studio_media_tile(outer_cls: &'static str) -> ParityNode {
    ParityNode::box_with(
        outer_cls,
        ParityNode::box_with(
            "w-full h-full bg-[#1c1c1f] flex items-center justify-center",
            ParityNode::svg(
                studio_icon_image(),
                "w-5 h-5 fill-none stroke-[#fb923c] stroke-[1.7]",
            ),
        ),
    )
}

/// High-contrast geometric specimen tile rendered natively in ISS for transform, opacity,
/// perspective, and border-radius previews.
pub fn studio_specimen_tile(seed: u8, size_cls: &'static str) -> ParityNode {
    let fill_cls = match seed % 3 {
        0 => "w-full h-full bg-linear-to-br from-[#ea580c] via-[#c2410c] to-[#7c2d12] flex items-center justify-center",
        1 => "w-full h-full bg-linear-to-br from-[#f97316] via-[#ea580c] to-[#9a3412] flex items-center justify-center",
        _ => "w-full h-full bg-linear-to-br from-[#d97706] via-[#ea580c] to-[#7c2d12] flex items-center justify-center",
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
        0 => "w-full h-full bg-radial-[at_28%_28%] from-[#fde68a] via-[#ea580c] to-[#1c1917] flex items-center justify-center",
        1 => "w-full h-full bg-radial-[at_76%_24%] from-[#fdba74] via-[#c2410c] to-[#171614] flex items-center justify-center",
        2 => "w-full h-full bg-linear-to-br from-[#431407] via-[#f97316] to-[#fde68a] flex items-center justify-center",
        3 => "w-full h-full bg-radial-[at_32%_72%] from-[#7dd3fc] via-[#0284c7] to-[#14161a] flex items-center justify-center",
        4 => "w-full h-full bg-conic from-[#9a3412] via-[#fde68a] to-[#9a3412] flex items-center justify-center",
        _ => "w-full h-full bg-linear-to-tr from-[#0c4a6e] via-[#ea580c] to-[#fde68a] flex items-center justify-center",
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

/// Sleek tactile numbered tile for Flexbox & Grid previews (`01` active Vermilion,
/// `02`..`06` matte-carbon elevated siblings).
pub fn studio_tile(label: &'static str, active: bool, size_cls: &'static str) -> ParityNode {
    let text_cls = if active {
        "text-[10px] font-bold text-white"
    } else {
        "text-[10px] font-semibold text-[#a1a1aa]"
    };
    ParityNode::box_with(size_cls, ParityNode::text(label, text_cls))
}

/// Returns the standardized Vermilion / Matte Carbon surface classes for a numbered tile.
pub const fn studio_tile_surface(active: bool) -> &'static str {
    if active {
        "rounded-lg bg-orange-600 border border-orange-400/35 shadow-md flex items-center justify-center"
    } else {
        "rounded-lg bg-[#1c1c1f] border border-white/8 flex items-center justify-center"
    }
}

/// Precision dashed track container wrapping flex/grid tiles.
pub fn studio_track(cls: &'static str, children: Vec<ParityNode>) -> ParityNode {
    ParityNode::box_with(
        "w-full p-2 rounded-xl bg-orange-500/8 border border-dashed border-orange-400/30",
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
                    ParityNode::text("Deploy Release", "text-[11px] font-semibold text-[#f4f4f5]"),
                    ParityNode::text("main · 2m ago", "text-[9px] text-[#a1a1aa]"),
                ],
            ),
            ParityNode::box_with(
                "px-2.5 py-1 rounded-md bg-orange-600 shadow-sm",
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
            ParityNode::empty_box("w-2 h-2 rounded-full bg-orange-400"),
            ParityNode::text(title, "text-[10px] font-semibold text-[#f4f4f5]"),
        ],
    )
}

/// Crisp matte-carbon mini data table (`Crate` / `Status`) with vermilion status pills.
pub fn studio_data_table(
    table_cls: &'static str,
    caption: Option<(&'static str, &'static str)>,
) -> ParityNode {
    let cap = caption.map(|(cls, label)| {
        (
            cls,
            ParityNode::text(label, "text-[9px] font-semibold text-[#fdba74]"),
        )
    });
    ParityNode::table(
        table_cls,
        cap,
        vec![
            ParityNode::table_row(
                "bg-[#1c1c1f]",
                vec![
                    ParityNode::table_header(
                        "border border-white/10 px-2 py-1 text-left",
                        ParityNode::text("Crate", "text-[9px] font-semibold text-[#fb923c]"),
                    ),
                    ParityNode::table_header(
                        "border border-white/10 px-2 py-1 text-left",
                        ParityNode::text("Status", "text-[9px] font-semibold text-[#fb923c]"),
                    ),
                ],
            ),
            ParityNode::table_row(
                "bg-[#141416]",
                vec![
                    ParityNode::table_cell(
                        "border border-white/8 px-2 py-1 text-left",
                        ParityNode::text("iss", "font-mono text-[9px] font-medium text-[#f4f4f5]"),
                    ),
                    ParityNode::table_cell(
                        "border border-white/8 px-2 py-1 text-left",
                        ParityNode::box_with(
                            "px-1.5 py-0.5 rounded bg-orange-600/25 border border-orange-400/35",
                            ParityNode::text("Ready", "text-[8px] font-semibold text-[#fdba74]"),
                        ),
                    ),
                ],
            ),
            ParityNode::table_row(
                "bg-[#18181b]",
                vec![
                    ParityNode::table_cell(
                        "border border-white/8 px-2 py-1 text-left",
                        ParityNode::text("iss-core", "font-mono text-[9px] font-medium text-[#f4f4f5]"),
                    ),
                    ParityNode::table_cell(
                        "border border-white/8 px-2 py-1 text-left",
                        ParityNode::box_with(
                            "px-1.5 py-0.5 rounded bg-white/8 border border-white/12",
                            ParityNode::text("no_std", "text-[8px] font-semibold text-[#d4d4d8]"),
                        ),
                    ),
                ],
            ),
        ],
    )
}

/// Proportional ruler bar inside a matte-carbon track (for Sizing utilities).
pub fn studio_ruler_row(bar_cls: &'static str, label: &'static str) -> ParityNode {
    ParityNode::box_with(
        "w-full p-1 rounded-lg bg-[#141416] border border-white/6",
        ParityNode::box_with(
            bar_cls,
            ParityNode::text(label, "font-mono text-[9px] font-semibold text-white"),
        ),
    )
}

/// Transform preview card sitting inside a precision dashed ghost footprint showing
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
                "absolute inset-0 rounded-xl bg-orange-500/10 border border-dashed border-orange-400/40",
            ),
            ParityNode::box_with(
                "absolute inset-0 flex items-center justify-center",
                studio_specimen_tile(seed, transformed_cls),
            ),
        ],
    )
}

/// Sleek frosted glass panel over a warm Vermilion + Amber + Sky art backdrop
/// (for Backdrop Filter utilities).
pub fn studio_backdrop_art(size_cls: &'static str, glass_cls: &'static str, label: Option<&'static str>) -> ParityNode {
    let glass_node = match label {
        Some(txt) => ParityNode::box_with(
            glass_cls,
            ParityNode::text(txt, "text-[10px] font-semibold text-[#f4f4f5]"),
        ),
        None => ParityNode::empty_box(glass_cls),
    };
    ParityNode::stack(
        size_cls,
        vec![
            ParityNode::empty_box(
                "absolute inset-0 bg-linear-to-br from-[#431407] via-[#ea580c] to-[#fdba74]",
            ),
            ParityNode::empty_box(
                "absolute top-1.5 left-2 w-10 h-10 rounded-full bg-amber-200/85",
            ),
            ParityNode::empty_box(
                "absolute bottom-1.5 right-2 w-12 h-8 rounded-lg bg-sky-700/85",
            ),
            ParityNode::empty_box(
                "absolute top-2.5 right-6 w-7 h-7 rounded-full bg-orange-400/80",
            ),
            ParityNode::box_with(
                "absolute inset-0 flex items-center justify-center p-2",
                glass_node,
            ),
        ],
    )
}
