//! Live interactive utility page demos styled with the Kibby & WSS Studio Surface system:
//! `util-cursor`, `util-opacity`, `util-backdrop-blur`, `util-box-shadow`, `util-scale`,
//! `util-rotate`, and `util-background-color`.

use iced::widget::{button, text, Space};
use iss::{box_tw, col_tw, row_tw, stack_tw, svg_tw, tw, SvgLineCap, SvgLineJoin, SvgScene, TwExt};

use super::{wrap_docs_look, LandingLook, Msg, UiElement};

fn lucide_scene() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s
}

fn icon_layers() -> SvgScene {
    lucide_scene()
        .path("M12 3 L2 8 L12 13 L22 8 Z")
        .path("M2 13 L12 18 L22 13")
        .path("M2 17.5 L12 22 L22 17.5")
}

fn icon_pointer() -> SvgScene {
    lucide_scene()
        .path("M6 3 L19 12 L12.5 13.5 L9.5 20 Z")
}

fn icon_grab() -> SvgScene {
    lucide_scene()
        .path("M8 11 V6 a1.5 1.5 0 0 1 3 0 v4")
        .path("M11 9 V5 a1.5 1.5 0 0 1 3 0 v5")
        .path("M14 10 V7 a1.5 1.5 0 0 1 3 0 v6 a5 5 0 0 1 -5 5 h-1 a5 5 0 0 1 -5 -5 v-3 a1.5 1.5 0 0 1 2 0")
}

fn icon_text_cursor() -> SvgScene {
    lucide_scene()
        .path("M9 4 h6")
        .path("M9 20 h6")
        .path("M12 4 v16")
}

fn icon_ban() -> SvgScene {
    lucide_scene()
        .path("M12 3 a9 9 0 1 0 0 18 a9 9 0 1 0 0 -18 Z")
        .path("M6 6 L18 18")
}

fn preset_pills<'a>(labels: &[&'static str], active: usize) -> UiElement<'a> {
    let items: Vec<UiElement<'a>> = labels
        .iter()
        .enumerate()
        .map(|(i, lbl)| {
            let (cls, txt_cls) = if i == active {
                (
                    tw!("px-3.5 py-1.5 rounded-lg bg-(--color-accent) shadow-sm cursor-pointer"),
                    tw!("font-mono text-[11px] font-semibold text-(--color-on-accent)"),
                )
            } else {
                (
                    tw!("px-3.5 py-1.5 rounded-lg bg-(--color-card) hover:bg-(--color-subtle) border border-(--color-line)/10 cursor-pointer"),
                    tw!("font-mono text-[11px] font-medium text-(--color-ink-2)"),
                )
            };
            button(text(*lbl).tw(txt_cls))
                .on_press(Msg::SelectUtilPreset(i))
                .tw(cls)
        })
        .collect();
    row_tw(items, tw!("gap-2 items-center justify-center"))
}

fn util_shell<'a>(look: LandingLook, stage: UiElement<'a>, footer: UiElement<'a>) -> UiElement<'a> {
    let root = col_tw(
        [
            box_tw(
                stage,
                tw!("w-full flex-1 bg-(--color-card) border border-(--color-line)/10 rounded-2xl flex items-center justify-center overflow-hidden p-4 shadow-sm"),
            ),
            footer,
        ],
        tw!("w-full h-full p-4 gap-3 bg-(--color-stage) items-center justify-between"),
    );
    wrap_docs_look(look, root)
}

pub fn view_cursor<'a>(look: LandingLook) -> UiElement<'a> {
    let tile = |icon: SvgScene, label: &'static str, outer_cls: iss::TwStyle, icon_cls: iss::TwStyle, text_cls: iss::TwStyle| {
        col_tw(
            [
                box_tw(
                    svg_tw(icon, icon_cls),
                    tw!("w-9 h-9 rounded-lg bg-(--color-accent)/10 border border-(--color-accent)/22 flex items-center justify-center"),
                ),
                text(label).tw(text_cls),
            ],
            outer_cls,
        )
    };

    let tiles = row_tw(
        [
            tile(
                icon_pointer(),
                "cursor-pointer",
                tw!("flex-1 h-24 p-3 gap-2 rounded-xl bg-(--color-surface) hover:border-(--color-accent) border border-(--color-line)/10 items-center justify-center cursor-pointer"),
                tw!("w-4 h-4 fill-none stroke-(--color-accent-hi) stroke-[1.8]"),
                tw!("font-mono text-xs font-semibold text-(--color-ink)"),
            ),
            tile(
                icon_grab(),
                "cursor-grab",
                tw!("flex-1 h-24 p-3 gap-2 rounded-xl bg-(--color-surface) hover:border-(--color-accent) border border-(--color-line)/10 items-center justify-center cursor-grab"),
                tw!("w-4 h-4 fill-none stroke-(--color-accent-hi) stroke-[1.8]"),
                tw!("font-mono text-xs font-semibold text-(--color-ink)"),
            ),
            tile(
                icon_text_cursor(),
                "cursor-text",
                tw!("flex-1 h-24 p-3 gap-2 rounded-xl bg-(--color-surface) hover:border-(--color-accent) border border-(--color-line)/10 items-center justify-center cursor-text"),
                tw!("w-4 h-4 fill-none stroke-(--color-warm) stroke-[1.8]"),
                tw!("font-mono text-xs font-semibold text-(--color-ink)"),
            ),
            tile(
                icon_ban(),
                "not-allowed",
                tw!("flex-1 h-24 p-3 gap-2 rounded-xl bg-(--color-subtle) border border-(--color-line)/8 opacity-75 items-center justify-center cursor-not-allowed"),
                tw!("w-4 h-4 fill-none stroke-(--color-mono) stroke-[1.8]"),
                tw!("font-mono text-xs font-medium text-(--color-mono)"),
            ),
        ],
        tw!("w-full gap-3 items-center"),
    );

    util_shell(
        look,
        tiles,
        text("Hover each tile to inspect native mouse::Interaction cursors")
            .tw(tw!("font-mono text-[11px] font-medium text-(--color-mono)")),
    )
}

pub fn view_opacity<'a>(idx: usize, look: LandingLook) -> UiElement<'a> {
    let (cls, pct) = match idx {
        0 => (
            tw!("w-36 h-20 rounded-xl overflow-hidden bg-linear-to-br from-[#1E78B8] to-[#0F4C81] border border-white/20 opacity-25 shadow-md flex items-center justify-center"),
            "25%",
        ),
        1 => (
            tw!("w-36 h-20 rounded-xl overflow-hidden bg-linear-to-br from-[#1E78B8] to-[#0F4C81] border border-white/20 opacity-50 shadow-md flex items-center justify-center"),
            "50%",
        ),
        2 => (
            tw!("w-36 h-20 rounded-xl overflow-hidden bg-linear-to-br from-[#1E78B8] to-[#0F4C81] border border-white/20 opacity-75 shadow-md flex items-center justify-center"),
            "75%",
        ),
        _ => (
            tw!("w-36 h-20 rounded-xl overflow-hidden bg-linear-to-br from-[#1E78B8] to-[#0F4C81] border border-white/20 opacity-100 shadow-md flex items-center justify-center"),
            "100%",
        ),
    };

    // Subtle neutral checkerboard/hairline backdrop makes translucency immediately legible.
    let grid_bg = stack_tw(
        [
            box_tw(Space::new(), tw!("absolute inset-0 bg-(--color-surface)")),
            row_tw(
                [
                    box_tw(Space::new(), tw!("flex-1 h-full border-r border-(--color-line)/8")),
                    box_tw(Space::new(), tw!("flex-1 h-full border-r border-(--color-line)/8 bg-(--color-line)/4")),
                    box_tw(Space::new(), tw!("flex-1 h-full border-r border-(--color-line)/8")),
                    box_tw(Space::new(), tw!("flex-1 h-full border-r border-(--color-line)/8 bg-(--color-line)/4")),
                    box_tw(Space::new(), tw!("flex-1 h-full")),
                ],
                tw!("absolute inset-0"),
            ),
            col_tw(
                [
                    box_tw(Space::new(), tw!("w-full flex-1 border-b border-(--color-line)/8")),
                    box_tw(Space::new(), tw!("w-full flex-1 border-b border-(--color-line)/8 bg-(--color-line)/4")),
                    box_tw(Space::new(), tw!("w-full flex-1")),
                ],
                tw!("absolute inset-0"),
            ),
            box_tw(
                box_tw(
                    text(pct).tw(tw!("font-mono text-sm font-bold text-white tabular-nums")),
                    cls,
                ),
                tw!("absolute inset-0 flex items-center justify-center"),
            ),
        ],
        tw!("w-52 h-28 rounded-xl overflow-hidden border border-(--color-line)/10"),
    );

    let ref_card = col_tw(
        [
            text("Reference").tw(tw!("text-xs font-semibold text-(--color-ink)")),
            text("100% solid").tw(tw!("font-mono text-[11px] text-(--color-mono) tabular-nums")),
        ],
        tw!("w-36 h-20 px-4 rounded-xl bg-(--color-surface) border border-(--color-line)/10 justify-center gap-1"),
    );

    let stage = row_tw([grid_bg, ref_card], tw!("gap-5 items-center"));
    util_shell(
        look,
        stage,
        preset_pills(&["opacity-25", "opacity-50", "opacity-75", "opacity-100"], idx),
    )
}

pub fn view_backdrop_blur<'a>(idx: usize, look: LandingLook) -> UiElement<'a> {
    let (glass, label) = match idx {
        0 => (
            tw!("w-64 h-24 rounded-xl bg-white/62 dark:bg-[#121622]/58 border border-white/50 dark:border-white/20 backdrop-blur-none shadow-lg flex flex-col items-center justify-center gap-0.5"),
            "backdrop-blur-none",
        ),
        1 => (
            tw!("w-64 h-24 rounded-xl bg-white/62 dark:bg-[#121622]/58 border border-white/50 dark:border-white/20 backdrop-blur-sm shadow-lg flex flex-col items-center justify-center gap-0.5"),
            "backdrop-blur-sm",
        ),
        2 => (
            tw!("w-64 h-24 rounded-xl bg-white/62 dark:bg-[#121622]/58 border border-white/50 dark:border-white/20 backdrop-blur-md shadow-lg flex flex-col items-center justify-center gap-0.5"),
            "backdrop-blur-md",
        ),
        _ => (
            tw!("w-64 h-24 rounded-xl bg-white/62 dark:bg-[#121622]/58 border border-white/50 dark:border-white/20 backdrop-blur-xl shadow-lg flex flex-col items-center justify-center gap-0.5"),
            "backdrop-blur-xl",
        ),
    };

    // Crisp architectural multi-shape editorial backdrop (deep navy, cerulean, warm amber, white lines).
    let stage = stack_tw(
        [
            box_tw(
                Space::new(),
                tw!("absolute inset-0 bg-linear-to-br from-[#0F172A] via-[#1E4E79] to-[#1E78B8]"),
            ),
            // Geometric hairline grid over the editorial backdrop
            row_tw(
                [
                    box_tw(Space::new(), tw!("flex-1 h-full border-r border-white/18")),
                    box_tw(Space::new(), tw!("flex-1 h-full border-r border-white/18")),
                    box_tw(Space::new(), tw!("flex-1 h-full border-r border-white/18")),
                    box_tw(Space::new(), tw!("flex-1 h-full border-r border-white/18")),
                    box_tw(Space::new(), tw!("flex-1 h-full border-r border-white/18")),
                    box_tw(Space::new(), tw!("flex-1 h-full")),
                ],
                tw!("absolute inset-0"),
            ),
            box_tw(
                Space::new(),
                tw!("absolute top-3 left-14 w-24 h-24 rounded-full bg-[#E5A85C]"),
            ),
            box_tw(
                Space::new(),
                tw!("absolute bottom-3 right-14 w-32 h-16 rounded-xl bg-[#0B1220] border border-white/30"),
            ),
            box_tw(
                Space::new(),
                tw!("absolute top-4 right-32 w-14 h-14 rounded-lg bg-[#F8FAFC]"),
            ),
            box_tw(
                col_tw(
                    [
                        text("Frosted Glass").tw(tw!("text-sm font-semibold text-[#111622] dark:text-[#F0F3F9]")),
                        text(label).tw(tw!("font-mono text-[11px] font-medium text-[#475166] dark:text-[#9AA5BA]")),
                    ],
                    glass,
                ),
                tw!("absolute inset-0 flex items-center justify-center"),
            ),
        ],
        tw!("w-full h-full isolate rounded-xl overflow-hidden"),
    );

    util_shell(look, stage, preset_pills(&["none", "sm", "md", "xl"], idx))
}

pub fn view_box_shadow<'a>(idx: usize, look: LandingLook) -> UiElement<'a> {
    let (cls, subtitle) = match idx {
        0 => (
            tw!("px-5 py-3.5 gap-3.5 bg-white dark:bg-[#232A3A] border border-[#111622]/8 dark:border-white/10 rounded-xl shadow-sm items-center"),
            "shadow-sm",
        ),
        1 => (
            tw!("px-5 py-3.5 gap-3.5 bg-white dark:bg-[#232A3A] border border-[#111622]/8 dark:border-white/10 rounded-xl shadow-md items-center"),
            "shadow-md",
        ),
        2 => (
            tw!("px-5 py-3.5 gap-3.5 bg-white dark:bg-[#232A3A] border border-[#111622]/8 dark:border-white/10 rounded-xl shadow-xl items-center"),
            "shadow-xl",
        ),
        _ => (
            tw!("px-5 py-3.5 gap-3.5 bg-white dark:bg-[#232A3A] border border-sky-500/35 rounded-xl shadow-lg shadow-sky-500/35 items-center"),
            "shadow-lg shadow-sky-500/35",
        ),
    };

    let stage = box_tw(
        row_tw(
            [
                box_tw(
                    svg_tw(
                        icon_layers(),
                        tw!("w-4 h-4 fill-none stroke-(--color-accent-hi) stroke-[1.8]"),
                    ),
                    tw!("w-9 h-9 rounded-lg bg-(--color-accent)/12 border border-(--color-accent)/28 flex items-center justify-center"),
                ),
                col_tw(
                    [
                        text("Elevated Card").tw(tw!("text-[13px] font-semibold text-(--color-ink)")),
                        text(subtitle).tw(tw!("font-mono text-[11px] font-medium text-(--color-mono)")),
                    ],
                    tw!("gap-0.5"),
                ),
            ],
            cls,
        ),
        tw!("w-full h-full bg-[#F6F8FB] dark:bg-[#1B202C] rounded-xl flex items-center justify-center"),
    );

    util_shell(
        look,
        stage,
        preset_pills(&["shadow-sm", "shadow-md", "shadow-xl", "shadow-sky"], idx),
    )
}

pub fn view_scale<'a>(idx: usize, look: LandingLook) -> UiElement<'a> {
    let (cls, pct) = match idx {
        0 => (
            tw!("w-32 h-20 rounded-xl overflow-hidden bg-linear-to-br from-[#1E78B8] to-[#0F4C81] border border-white/20 scale-75 shadow-lg flex items-center justify-center"),
            "75%",
        ),
        1 => (
            tw!("w-32 h-20 rounded-xl overflow-hidden bg-linear-to-br from-[#1E78B8] to-[#0F4C81] border border-white/20 scale-100 shadow-lg flex items-center justify-center"),
            "100%",
        ),
        2 => (
            tw!("w-32 h-20 rounded-xl overflow-hidden bg-linear-to-br from-[#1E78B8] to-[#0F4C81] border border-white/20 scale-110 shadow-lg flex items-center justify-center"),
            "110%",
        ),
        _ => (
            tw!("w-32 h-20 rounded-xl overflow-hidden bg-linear-to-br from-[#1E78B8] to-[#0F4C81] border border-white/20 scale-125 shadow-lg flex items-center justify-center"),
            "125%",
        ),
    };

    let stage = stack_tw(
        [
            box_tw(
                box_tw(
                    Space::new(),
                    tw!("w-32 h-20 rounded-xl bg-sky-500/8 border border-dashed border-sky-600/45 dark:border-sky-400/45"),
                ),
                tw!("absolute inset-0 flex items-center justify-center"),
            ),
            box_tw(
                box_tw(
                    text(pct).tw(tw!("font-mono text-sm font-bold text-white tabular-nums")),
                    cls,
                ),
                tw!("absolute inset-0 flex items-center justify-center"),
            ),
        ],
        tw!("w-52 h-28 items-center justify-center"),
    );

    util_shell(
        look,
        stage,
        preset_pills(&["scale-75", "scale-100", "scale-110", "scale-125"], idx),
    )
}

pub fn view_rotate<'a>(idx: usize, look: LandingLook) -> UiElement<'a> {
    let (cls, deg) = match idx {
        0 => (
            tw!("w-32 h-20 rounded-xl overflow-hidden bg-linear-to-br from-[#1E78B8] to-[#0F4C81] border border-white/20 rotate-0 shadow-lg relative flex items-center justify-center"),
            "0°",
        ),
        1 => (
            tw!("w-32 h-20 rounded-xl overflow-hidden bg-linear-to-br from-[#1E78B8] to-[#0F4C81] border border-white/20 rotate-6 shadow-lg relative flex items-center justify-center"),
            "6°",
        ),
        2 => (
            tw!("w-32 h-20 rounded-xl overflow-hidden bg-linear-to-br from-[#1E78B8] to-[#0F4C81] border border-white/20 rotate-12 shadow-lg relative flex items-center justify-center"),
            "12°",
        ),
        _ => (
            tw!("w-32 h-20 rounded-xl overflow-hidden bg-linear-to-br from-[#1E78B8] to-[#0F4C81] border border-white/20 rotate-45 shadow-lg relative flex items-center justify-center"),
            "45°",
        ),
    };

    let card = stack_tw(
        [
            box_tw(
                Space::new(),
                tw!("absolute top-2 right-2 w-2.5 h-2.5 rounded-full bg-[#E5A85C]"),
            ),
            box_tw(
                text(deg).tw(tw!("font-mono text-sm font-bold text-white tabular-nums")),
                tw!("absolute inset-0 flex items-center justify-center"),
            ),
        ],
        cls,
    );

    let stage = stack_tw(
        [
            box_tw(
                box_tw(
                    Space::new(),
                    tw!("w-32 h-20 rounded-xl bg-sky-500/8 border border-dashed border-sky-600/45 dark:border-sky-400/45"),
                ),
                tw!("absolute inset-0 flex items-center justify-center"),
            ),
            box_tw(card, tw!("absolute inset-0 flex items-center justify-center")),
        ],
        tw!("w-52 h-28 items-center justify-center"),
    );

    util_shell(
        look,
        stage,
        preset_pills(&["rotate-0", "rotate-6", "rotate-12", "rotate-45"], idx),
    )
}

pub fn view_bg_color<'a>(idx: usize, look: LandingLook) -> UiElement<'a> {
    let (cls, txt_cls, label) = match idx {
        0 => (
            tw!("w-72 h-24 rounded-xl bg-sky-600 flex items-center justify-center shadow-lg"),
            tw!("font-mono text-[13px] font-semibold text-white"),
            "bg-sky-600 / #0284c7",
        ),
        1 => (
            tw!("w-72 h-24 rounded-xl bg-amber-500 flex items-center justify-center shadow-lg"),
            tw!("font-mono text-[13px] font-semibold text-[#111622]"),
            "bg-amber-500 / #f59e0b",
        ),
        2 => (
            tw!("w-72 h-24 rounded-xl bg-slate-800 border border-white/12 flex items-center justify-center shadow-lg"),
            tw!("font-mono text-[13px] font-semibold text-[#F0F3F9]"),
            "bg-slate-800 / #1e293b",
        ),
        _ => (
            tw!("w-72 h-24 rounded-xl bg-sky-500/20 border border-sky-500/40 flex items-center justify-center"),
            tw!("font-mono text-[13px] font-semibold text-(--color-ink)"),
            "bg-sky-500/20 / glass wash",
        ),
    };

    let stage = box_tw(text(label).tw(txt_cls), cls);
    util_shell(
        look,
        stage,
        preset_pills(
            &["bg-sky-600", "bg-amber-500", "bg-slate-800", "bg-sky-500/20"],
            idx,
        ),
    )
}
