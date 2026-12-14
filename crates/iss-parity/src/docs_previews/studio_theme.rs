//! Kibby & WSS Studio Surface dual-theme design system for all ISS documentation previews.
//!
//! Supports both **Daylight (`light`)** (`#F1F5F9` canvas, `#FFFFFF` cards, `#1E78B8` cerulean,
//! `#B4620E` warm amber, `#111622` primary ink) and **Obsidian (`dark`)** (`#10131A` canvas,
//! `#171B24` / `#1F2430` cards, `#2580C2` / `#6CB8EB` cerulean, `#E5A85C` warm amber,
//! `#F0F3F9` primary ink) from a single Tailwind `dark:` widget tree.
//!
//! Zero purple/violet/fuchsia, zero green, zero macOS traffic lights, and zero `8px`/`9px`/`10px`
//! micro-text (minimum `11px` mono captions, `12px`-`16px` UI copy).

use iss::{IssColor, SvgLineCap, SvgLineJoin, SvgScene};

use crate::fixtures::ParityNode;

/// Daylight stage canvas (`#F1F5F9`).
pub const STUDIO_BG_LIGHT: IssColor = IssColor::from_hex_u32(0xF1F5F9);
/// Obsidian stage canvas (`#10131A`).
pub const STUDIO_BG_DARK: IssColor = IssColor::from_hex_u32(0x10131A);

/// Wraps any preview layout on the seamless dual-theme stage canvas so every WebP edge
/// blends 1:1 with `--iss-stage-bg` in both light and dark looks.
pub fn studio_backdrop(child: ParityNode) -> ParityNode {
    ParityNode::box_with(
        "w-full h-full overflow-hidden bg-[#F1F5F9] dark:bg-[#10131A]",
        child,
    )
}

/// Elevated dual-theme comparison tile with crisp `11px` monospace caption.
pub fn studio_labeled_tile(label: &'static str, body: ParityNode) -> ParityNode {
    ParityNode::col(
        "flex-1 h-full p-3.5 gap-2.5 bg-white dark:bg-[#171B24] border border-[#111622]/10 dark:border-white/8 rounded-2xl shadow-sm items-center justify-between",
        vec![
            ParityNode::box_with(
                "w-full flex-1 flex items-center justify-center overflow-hidden",
                body,
            ),
            ParityNode::text(
                label,
                "font-mono text-[11px] font-medium text-[#5B667D] dark:text-[#8893A8]",
            ),
        ],
    )
}

/// Horizontal row of framed elevated comparison tiles (`680x240` logical stage).
pub fn studio_compare_row(tiles: Vec<(&'static str, ParityNode)>) -> ParityNode {
    studio_backdrop(ParityNode::row(
        "w-full h-full p-4 gap-3 items-stretch",
        tiles
            .into_iter()
            .map(|(lbl, body)| studio_labeled_tile(lbl, body))
            .collect(),
    ))
}

/// Single-frame interactive preview shell (`680x256` logical stage, used by multi-frame pill sets).
pub fn studio_frame_shell(badge: &'static str, body: ParityNode) -> ParityNode {
    studio_backdrop(ParityNode::col(
        "w-full h-full p-4 gap-3 items-center justify-between",
        vec![
            ParityNode::box_with(
                "w-full flex-1 bg-white dark:bg-[#171B24] border border-[#111622]/10 dark:border-white/8 rounded-2xl shadow-sm flex items-center justify-center overflow-hidden p-4",
                body,
            ),
            ParityNode::text(
                badge,
                "font-mono text-[11px] font-semibold text-[#1E78B8] dark:text-[#6CB8EB]",
            ),
        ],
    ))
}

fn lucide_scene() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s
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

/// Crisp geometric diamond-and-axis specimen mark (`24x24` viewBox).
pub fn studio_icon_specimen() -> SvgScene {
    lucide_scene()
        .path("M12 3.5 L20.5 12 L12 20.5 L3.5 12 Z")
        .path("M12 8.2 L15.8 12 L12 15.8 L8.2 12 Z")
}

/// Crisp architectural shield emblem (`24x24` viewBox) for non-rectangular `drop-shadow` previews.
pub fn studio_icon_shield() -> SvgScene {
    lucide_scene()
        .path("M12 3 L20 6.5 V12.5 C20 17 16.5 20.2 12 21.5 C7.5 20.2 4 17 4 12.5 V6.5 Z")
}

/// Crisp geometric hexagon mark (`48x48` viewBox) for SVG `fill`/`stroke`/`stroke-width` previews.
pub fn studio_icon_hex() -> SvgScene {
    let mut s = SvgScene::new(48.0, 48.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.path("M24 5 L41 14.5 V33.5 L24 43 L7 33.5 V14.5 Z")
        .path("M24 14 L33 19 V29 L24 34 L15 29 V19 Z")
}

/// Tinted rounded-square icon tile rendering a crisp SVG icon natively in ISS.
pub fn studio_icon_tile(
    scene: SvgScene,
    outer_cls: &'static str,
    svg_cls: &'static str,
) -> ParityNode {
    ParityNode::box_with(outer_cls, ParityNode::svg(scene, svg_cls))
}

/// Clean geometric aspect-ratio frame displaying an inset cerulean dashed proportion guide
/// and crisp `12px` mono ratio label (`1:1`, `16:9`, `4:3`).
pub fn studio_aspect_frame(ratio: &'static str, outer_cls: &'static str) -> ParityNode {
    ParityNode::box_with(
        outer_cls,
        ParityNode::box_with(
            "w-full h-full rounded-lg bg-sky-500/8 dark:bg-sky-400/10 border border-dashed border-sky-600/45 dark:border-sky-400/45 flex items-center justify-center",
            ParityNode::text(
                ratio,
                "font-mono text-xs font-semibold text-[#1E78B8] dark:text-[#6CB8EB] tabular-nums",
            ),
        ),
    )
}

/// Clean media thumbnail tile with a crisp landscape SVG icon (used by float/clear previews).
pub fn studio_media_tile(outer_cls: &'static str) -> ParityNode {
    ParityNode::box_with(
        outer_cls,
        ParityNode::box_with(
            "w-full h-full bg-[#E8EEF5] dark:bg-[#1F2430] flex items-center justify-center",
            ParityNode::svg(
                studio_icon_image(),
                "w-5 h-5 fill-none stroke-[#1E78B8] dark:stroke-[#6CB8EB] stroke-[1.8]",
            ),
        ),
    )
}

/// High-contrast geometric cerulean/slate specimen tile for transform, opacity, perspective,
/// and border-radius previews.
pub fn studio_specimen_tile(seed: u8, size_cls: &'static str) -> ParityNode {
    let fill_cls = match seed % 3 {
        0 => "w-full h-full bg-linear-to-br from-[#1E78B8] via-[#175F94] to-[#0F355C] flex items-center justify-center",
        1 => "w-full h-full bg-linear-to-br from-[#0F4C81] via-[#1E78B8] to-[#3B9AE1] flex items-center justify-center",
        _ => "w-full h-full bg-linear-to-br from-[#1E293B] via-[#1E78B8] to-[#B4620E] flex items-center justify-center",
    };
    ParityNode::box_with(
        size_cls,
        ParityNode::box_with(
            fill_cls,
            ParityNode::svg(
                studio_icon_specimen(),
                "w-6 h-6 fill-none stroke-white/90 stroke-[1.8]",
            ),
        ),
    )
}

/// Rich multi-tone editorial specimen (deep navy `#0F172A`, cerulean `#1E78B8`, warm ochre
/// `#D97706`, crisp cream `#F8FAFC`, terracotta `#C2410C`; zero purple/green base) for visual
/// filter, mask, and blur utilities where high tonal range makes effects unmistakable.
pub fn studio_color_art(seed: u8, size_cls: &'static str) -> ParityNode {
    let bg_cls = match seed % 4 {
        0 => "absolute inset-0 bg-linear-to-br from-[#0F172A] via-[#1E78B8] to-[#F8FAFC]",
        1 => "absolute inset-0 bg-linear-to-tr from-[#0F172A] via-[#1E4E79] to-[#E5A85C]",
        2 => "absolute inset-0 bg-linear-to-br from-[#1E4E79] via-[#D97706] to-[#F8FAFC]",
        _ => "absolute inset-0 bg-linear-to-r from-[#0F172A] via-[#1E78B8] to-[#C2410C]",
    };

    ParityNode::box_with(
        size_cls,
        ParityNode::stack(
            "w-full h-full relative overflow-hidden",
            vec![
                ParityNode::empty_box(bg_cls),
                ParityNode::empty_box(
                    "absolute top-2 left-2.5 w-9 h-9 rounded-full bg-[#E5A85C]",
                ),
                ParityNode::empty_box(
                    "absolute bottom-2 right-2.5 w-11 h-7 rounded-md bg-[#C2410C]",
                ),
                ParityNode::empty_box(
                    "absolute top-2.5 right-3 w-5 h-5 rounded-sm bg-[#F8FAFC]",
                ),
                ParityNode::box_with(
                    "absolute inset-0 flex items-center justify-center",
                    ParityNode::svg(
                        studio_icon_specimen(),
                        "w-7 h-7 fill-none stroke-white stroke-[1.8]",
                    ),
                ),
            ],
        ),
    )
}

/// Crisp numbered tile for Flexbox & Grid previews (`01` active cerulean, `02`..`06` elevated
/// neutral siblings, `12px` mono bold).
pub fn studio_tile(label: &'static str, active: bool, size_cls: &'static str) -> ParityNode {
    let text_cls = if active {
        "font-mono text-xs font-bold text-white tabular-nums"
    } else {
        "font-mono text-xs font-semibold text-[#111622] dark:text-[#F0F3F9] tabular-nums"
    };
    ParityNode::box_with(size_cls, ParityNode::text(label, text_cls))
}

/// Warm-amber numbered tile for multi-accent grids (`grid-auto-flow`, stepped bars, etc.).
pub fn studio_amber_tile(label: &'static str, size_cls: &'static str) -> ParityNode {
    ParityNode::box_with(
        size_cls,
        ParityNode::text(label, "font-mono text-xs font-bold text-white tabular-nums"),
    )
}

/// Realistic miniature desktop UI card (`Deploy Release` + `main / 2m ago` + `Ship` button)
/// used inside `padding` & `margin` multi-frame spacing previews (`13px`/`11px` fonts).
pub fn studio_mini_deploy_card(extra_cls: &'static str) -> ParityNode {
    ParityNode::row(
        extra_cls,
        vec![
            ParityNode::col(
                "gap-0.5",
                vec![
                    ParityNode::text(
                        "Deploy Release",
                        "text-[13px] font-semibold text-[#111622] dark:text-[#F0F3F9]",
                    ),
                    ParityNode::text(
                        "main / 2m ago",
                        "font-mono text-[11px] text-[#5B667D] dark:text-[#8893A8] tabular-nums",
                    ),
                ],
            ),
            ParityNode::box_with(
                "px-3 py-1.5 rounded-lg bg-[#1E78B8] dark:bg-[#2580C2] shadow-sm",
                ParityNode::text("Ship", "text-xs font-semibold text-white"),
            ),
        ],
    )
}

/// Crisp dual-theme mini data table (`Crate` / `Status`) with `11px` mono headers/cells and
/// cerulean/amber status pills (zero `8px`/`9px`/`10px` text).
pub fn studio_data_table(
    table_cls: &'static str,
    caption: Option<(&'static str, &'static str)>,
) -> ParityNode {
    let cap = caption.map(|(cls, label)| {
        (
            cls,
            ParityNode::text(
                label,
                "font-mono text-[11px] font-semibold text-[#1E78B8] dark:text-[#6CB8EB]",
            ),
        )
    });
    ParityNode::table(
        table_cls,
        cap,
        vec![
            ParityNode::table_row(
                "bg-[#EEF2F7] dark:bg-[#1F2430]",
                vec![
                    ParityNode::table_header(
                        "border border-[#111622]/12 dark:border-white/10 px-2.5 py-1.5 text-left",
                        ParityNode::text(
                            "Crate",
                            "font-mono text-[11px] font-semibold text-[#475166] dark:text-[#9AA5BA]",
                        ),
                    ),
                    ParityNode::table_header(
                        "border border-[#111622]/12 dark:border-white/10 px-2.5 py-1.5 text-left",
                        ParityNode::text(
                            "Status",
                            "font-mono text-[11px] font-semibold text-[#475166] dark:text-[#9AA5BA]",
                        ),
                    ),
                ],
            ),
            ParityNode::table_row(
                "bg-white dark:bg-[#171B24]",
                vec![
                    ParityNode::table_cell(
                        "border border-[#111622]/10 dark:border-white/8 px-2.5 py-1.5 text-left",
                        ParityNode::text(
                            "iss",
                            "font-mono text-[11px] font-medium text-[#111622] dark:text-[#F0F3F9]",
                        ),
                    ),
                    ParityNode::table_cell(
                        "border border-[#111622]/10 dark:border-white/8 px-2.5 py-1.5 text-left",
                        ParityNode::box_with(
                            "px-2 py-0.5 rounded bg-sky-600/12 dark:bg-sky-400/16 border border-sky-600/25 dark:border-sky-400/30",
                            ParityNode::text(
                                "Ready",
                                "font-mono text-[11px] font-semibold text-[#1E78B8] dark:text-[#6CB8EB]",
                            ),
                        ),
                    ),
                ],
            ),
            ParityNode::table_row(
                "bg-[#F8FAFC] dark:bg-[#1B202C]",
                vec![
                    ParityNode::table_cell(
                        "border border-[#111622]/10 dark:border-white/8 px-2.5 py-1.5 text-left",
                        ParityNode::text(
                            "iss-core",
                            "font-mono text-[11px] font-medium text-[#111622] dark:text-[#F0F3F9]",
                        ),
                    ),
                    ParityNode::table_cell(
                        "border border-[#111622]/10 dark:border-white/8 px-2.5 py-1.5 text-left",
                        ParityNode::box_with(
                            "px-2 py-0.5 rounded bg-amber-600/12 dark:bg-amber-400/16 border border-amber-600/25 dark:border-amber-400/30",
                            ParityNode::text(
                                "no_std",
                                "font-mono text-[11px] font-semibold text-[#B4620E] dark:text-[#E5A85C]",
                            ),
                        ),
                    ),
                ],
            ),
        ],
    )
}

/// Proportional horizontal ruler bar inside a dual-theme neutral track (for Sizing utilities).
pub fn studio_ruler_row(bar_cls: &'static str, label: &'static str) -> ParityNode {
    ParityNode::box_with(
        "w-full p-1 rounded-lg bg-[#EEF2F7] dark:bg-[#1F2430] border border-[#111622]/8 dark:border-white/8",
        ParityNode::box_with(
            bar_cls,
            ParityNode::text(label, "font-mono text-xs font-semibold text-white tabular-nums"),
        ),
    )
}

/// Transform preview card sitting inside a precision dashed cerulean ghost footprint showing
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
                "absolute inset-0 rounded-xl bg-sky-500/8 border border-dashed border-sky-600/40 dark:border-sky-400/40",
            ),
            ParityNode::box_with(
                "absolute inset-0 flex items-center justify-center",
                studio_specimen_tile(seed, transformed_cls),
            ),
        ],
    )
}

/// Crisp frosted glass window over a layered architectural navy/cerulean/amber/cream editorial
/// backdrop (for Backdrop Filter utilities, zero purple/green).
pub fn studio_backdrop_art(
    size_cls: &'static str,
    glass_cls: &'static str,
    label: Option<&'static str>,
) -> ParityNode {
    let glass_node = match label {
        Some(txt) => ParityNode::box_with(
            glass_cls,
            ParityNode::text(
                txt,
                "text-xs font-semibold text-[#111622] dark:text-[#F0F3F9]",
            ),
        ),
        None => ParityNode::empty_box(glass_cls),
    };
    ParityNode::stack(
        size_cls,
        vec![
            ParityNode::empty_box(
                "absolute inset-0 bg-linear-to-br from-[#0F172A] via-[#1E4E79] to-[#1E78B8]",
            ),
            ParityNode::empty_box(
                "absolute top-2 left-2.5 w-11 h-11 rounded-full bg-[#E5A85C]",
            ),
            ParityNode::empty_box(
                "absolute bottom-2 right-2.5 w-14 h-8 rounded-lg bg-[#0B1220] border border-white/25",
            ),
            ParityNode::empty_box(
                "absolute top-2.5 right-6 w-7 h-7 rounded-md bg-[#F8FAFC]",
            ),
            ParityNode::box_with(
                "absolute inset-0 flex items-center justify-center p-2.5",
                glass_node,
            ),
        ],
    )
}
