//! Singular Royal Orchid Dusk studio design system for all 258 ISS documentation previews.
//!
//! Every utility, guide, concept, and interactive preview shares the exact same deep-dusk
//! canvas (`#111018`), smoked-dusk elevated surfaces (`#1a1826` / `#221f33`), Royal Orchid
//! primary accent (`#7c3aed` -> `#a78bfa`), soft Orchid Pink secondary highlight (`#f5d0fe`),
//! and precision dashed orchid guides (`bg-violet-500/10 border-violet-400/35`).

use iss::IssColor;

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

/// Clean, restrained matte UI surface block rendered natively in ISS.
///
/// Uses calm tonal matte elevation (`#222030` / `#242233`), a quiet `#16151f` base bar, and a
/// single surgical Royal Orchid (`#7c3aed` / `#a78bfa`) accent strip (zero background gradients).
pub fn studio_art_panel(seed: u8, size_cls: &'static str) -> ParityNode {
    let (accent_cls, body_cls, bar_cls) = match seed % 4 {
        0 => (
            "w-full h-[3px] bg-[#7c3aed]",
            "w-full flex-1 bg-[#222030]",
            "w-[58%] h-1 rounded-full bg-white/22",
        ),
        1 => (
            "w-full h-[3px] bg-[#a78bfa]/75",
            "w-full flex-1 bg-[#242233]",
            "w-[48%] h-1 rounded-full bg-white/20",
        ),
        2 => (
            "w-full h-[3px] bg-[#7c3aed]/80",
            "w-full flex-1 bg-[#1f1d2c]",
            "w-[64%] h-1 rounded-full bg-white/22",
        ),
        _ => (
            "w-full h-[3px] bg-[#a78bfa]/65",
            "w-full flex-1 bg-[#232131]",
            "w-[52%] h-1 rounded-full bg-white/20",
        ),
    };

    ParityNode::box_with(
        size_cls,
        ParityNode::col(
            "w-full h-full overflow-hidden",
            vec![
                ParityNode::empty_box(accent_cls),
                ParityNode::empty_box(body_cls),
                ParityNode::box_with(
                    "w-full h-[28%] px-2 bg-[#16151f] border-t border-white/8 flex items-center",
                    ParityNode::empty_box(bar_cls),
                ),
            ],
        ),
    )
}

/// Rich color motif reserved strictly for utilities that demonstrate visual filters, masks, or
/// blur effects where high-contrast color gradients make the effect clearly legible.
pub fn studio_color_art(seed: u8, size_cls: &'static str) -> ParityNode {
    let (top_cls, bar_cls) = match seed % 6 {
        0 => (
            "w-full flex-1 bg-radial-[at_28%_28%] from-[#f5d0fe] via-[#7c3aed] to-[#1a1333]",
            "w-[58%] h-1 rounded-full bg-fuchsia-200/70",
        ),
        1 => (
            "w-full flex-1 bg-radial-[at_76%_24%] from-[#f0abfc] via-[#6d28d9] to-[#161229]",
            "w-[48%] h-1 rounded-full bg-violet-300/75",
        ),
        2 => (
            "w-full flex-1 bg-linear-to-br from-[#311b63] via-[#8b5cf6] to-[#f5d0fe]",
            "w-[64%] h-1 rounded-full bg-white/60",
        ),
        3 => (
            "w-full flex-1 bg-radial-[at_32%_72%] from-[#c4b5fd] via-[#5b21b6] to-[#141124]",
            "w-[52%] h-1 rounded-full bg-fuchsia-300/70",
        ),
        4 => (
            "w-full flex-1 bg-conic from-[#4c1d95] via-[#f5d0fe] to-[#4c1d95]",
            "w-[60%] h-1 rounded-full bg-violet-200/75",
        ),
        _ => (
            "w-full flex-1 bg-linear-to-tr from-[#1e1b4b] via-[#7c3aed] to-[#f5d0fe]",
            "w-[50%] h-1 rounded-full bg-fuchsia-200/75",
        ),
    };

    ParityNode::box_with(
        size_cls,
        ParityNode::col(
            "w-full h-full overflow-hidden",
            vec![
                ParityNode::empty_box(top_cls),
                ParityNode::box_with(
                    "w-full h-[26%] px-2 bg-[#111018]/78 border-t border-white/10 flex items-center",
                    ParityNode::empty_box(bar_cls),
                ),
            ],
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
                studio_art_panel(seed, transformed_cls),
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
