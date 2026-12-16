//! Live interactive utility page demos styled with the ISS Studio Surface system:
//! `util-cursor`, `util-opacity`, `util-backdrop-blur`, `util-box-shadow`,
//! `util-border-radius`, `util-scale`, `util-rotate`, and `util-background-color`.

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
    lucide_scene().path("M6 3 L19 12 L12.5 13.5 L9.5 20 Z")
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

fn icon_rotate_cw() -> SvgScene {
    lucide_scene()
        .path("M20 12 a8 8 0 1 1 -2.35 -5.65")
        .path("M20 4 v5 h-5")
}

fn icon_rounded_frame() -> SvgScene {
    lucide_scene()
        .path("M7 4 h10 a3 3 0 0 1 3 3 v10 a3 3 0 0 1 -3 3 H7 a3 3 0 0 1 -3 -3 V7 a3 3 0 0 1 3 -3 Z")
        .path("M9 9 h6 v6 H9 Z")
}

fn icon_maximize() -> SvgScene {
    lucide_scene()
        .path("M15 4 h5 v5")
        .path("M9 20 H4 v-5")
        .path("M20 4 L14 10")
        .path("M4 20 L10 14")
}

fn icon_swatch() -> SvgScene {
    lucide_scene().path("M12 3 L18.5 11.5 a6.5 6.5 0 1 1 -13 0 Z")
}

pub(super) fn preset_pills<'a>(labels: &[&'static str], active: usize) -> UiElement<'a> {
    let items: Vec<UiElement<'a>> = labels
        .iter()
        .enumerate()
        .map(|(i, lbl)| {
            let (cls, txt_cls) = if i == active {
                (
                    tw!("px-3.5 py-1.5 rounded-full bg-(--color-accent) shadow-sm cursor-pointer"),
                    tw!("text-[12px] font-semibold text-(--color-on-accent) tabular-nums"),
                )
            } else {
                (
                    tw!("px-3.5 py-1.5 rounded-full bg-(--color-card) hover:bg-(--color-subtle) border border-(--color-line)/12 cursor-pointer"),
                    tw!("text-[12px] font-medium text-(--color-ink-2) tabular-nums"),
                )
            };
            button(text(*lbl).tw(txt_cls))
                .on_press(Msg::SelectUtilPreset(i))
                .tw(cls)
        })
        .collect();
    row_tw(items, tw!("gap-2 items-center justify-center"))
}

pub(super) fn preset_pills_compact<'a>(labels: &[&'static str], active: usize) -> UiElement<'a> {
    let items: Vec<UiElement<'a>> = labels
        .iter()
        .enumerate()
        .map(|(i, lbl)| {
            let (cls, txt_cls) = if i == active {
                (
                    tw!("px-2.5 py-1.5 rounded-full bg-(--color-accent) shadow-sm cursor-pointer"),
                    tw!("text-[11.5px] font-semibold text-(--color-on-accent) tabular-nums"),
                )
            } else {
                (
                    tw!("px-2.5 py-1.5 rounded-full bg-(--color-card) hover:bg-(--color-subtle) border border-(--color-line)/12 cursor-pointer"),
                    tw!("text-[11.5px] font-medium text-(--color-ink-2) tabular-nums"),
                )
            };
            button(text(*lbl).tw(txt_cls))
                .on_press(Msg::SelectUtilPreset(i))
                .tw(cls)
        })
        .collect();
    row_tw(items, tw!("gap-1.5 items-center justify-center"))
}

pub(super) fn util_shell<'a>(
    look: LandingLook,
    stage: UiElement<'a>,
    footer: UiElement<'a>,
) -> UiElement<'a> {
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
    let tile = |icon: SvgScene,
                label: &'static str,
                outer_cls: iss::TwStyle,
                icon_cls: iss::TwStyle,
                text_cls: iss::TwStyle| {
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
                tw!("text-xs font-semibold text-(--color-ink)"),
            ),
            tile(
                icon_grab(),
                "cursor-grab",
                tw!("flex-1 h-24 p-3 gap-2 rounded-xl bg-(--color-surface) hover:border-(--color-accent) border border-(--color-line)/10 items-center justify-center cursor-grab"),
                tw!("w-4 h-4 fill-none stroke-(--color-accent-hi) stroke-[1.8]"),
                tw!("text-xs font-semibold text-(--color-ink)"),
            ),
            tile(
                icon_text_cursor(),
                "cursor-text",
                tw!("flex-1 h-24 p-3 gap-2 rounded-xl bg-(--color-surface) hover:border-(--color-accent) border border-(--color-line)/10 items-center justify-center cursor-text"),
                tw!("w-4 h-4 fill-none stroke-(--color-warm) stroke-[1.8]"),
                tw!("text-xs font-semibold text-(--color-ink)"),
            ),
            tile(
                icon_ban(),
                "not-allowed",
                tw!("flex-1 h-24 p-3 gap-2 rounded-xl bg-(--color-subtle) border border-(--color-line)/8 opacity-75 items-center justify-center cursor-not-allowed"),
                tw!("w-4 h-4 fill-none stroke-(--color-mono) stroke-[1.8]"),
                tw!("text-xs font-medium text-(--color-mono)"),
            ),
        ],
        tw!("w-full gap-3 items-center"),
    );

    util_shell(
        look,
        tiles,
        text("Hover each tile to inspect native mouse::Interaction cursors")
            .tw(tw!("text-[11px] font-medium text-(--color-mono)")),
    )
}

pub fn view_opacity<'a>(idx: usize, look: LandingLook) -> UiElement<'a> {
    let (card_cls, pct) = match idx {
        0 => (
            tw!("w-[224px] px-3.5 py-3 gap-3 rounded-xl bg-(--color-card) border border-(--color-line)/14 shadow-md opacity-25 items-center"),
            "25% alpha",
        ),
        1 => (
            tw!("w-[224px] px-3.5 py-3 gap-3 rounded-xl bg-(--color-card) border border-(--color-line)/14 shadow-md opacity-50 items-center"),
            "50% alpha",
        ),
        2 => (
            tw!("w-[224px] px-3.5 py-3 gap-3 rounded-xl bg-(--color-card) border border-(--color-line)/14 shadow-md opacity-75 items-center"),
            "75% alpha",
        ),
        _ => (
            tw!("w-[224px] px-3.5 py-3 gap-3 rounded-xl bg-(--color-card) border border-(--color-line)/14 shadow-md opacity-100 items-center"),
            "100% alpha",
        ),
    };

    let demo_card = row_tw(
        [
            box_tw(
                svg_tw(
                    icon_layers(),
                    tw!("w-4 h-4 fill-none stroke-(--color-on-accent) stroke-[1.8]"),
                ),
                tw!("w-9 h-9 rounded-lg bg-(--color-accent) shadow-xs flex items-center justify-center"),
            ),
            col_tw(
                [
                    text("Subtree Layer").tw(tw!("text-[13px] font-semibold text-(--color-ink)")),
                    text(pct).tw(tw!("text-[11px] font-medium text-(--color-accent-hi) tabular-nums")),
                ],
                tw!("gap-0.5"),
            ),
        ],
        card_cls,
    );

    // Subtle architectural grid + warm accent stripe behind the translucent card so alpha compositing reads immediately.
    let grid_bg = stack_tw(
        [
            box_tw(Space::new(), tw!("absolute inset-0 bg-(--color-surface)")),
            row_tw(
                [
                    box_tw(Space::new(), tw!("flex-1 h-full border-r border-(--color-line)/8")),
                    box_tw(Space::new(), tw!("flex-1 h-full border-r border-(--color-line)/8 bg-(--color-line)/5")),
                    box_tw(Space::new(), tw!("flex-1 h-full border-r border-(--color-line)/8")),
                    box_tw(Space::new(), tw!("flex-1 h-full border-r border-(--color-line)/8 bg-(--color-line)/5")),
                    box_tw(Space::new(), tw!("flex-1 h-full border-r border-(--color-line)/8")),
                    box_tw(Space::new(), tw!("flex-1 h-full bg-(--color-line)/5")),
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
                Space::new(),
                tw!("absolute top-3 left-5 w-16 h-16 rounded-full bg-(--color-accent)/28"),
            ),
            box_tw(
                Space::new(),
                tw!("absolute bottom-2.5 right-6 w-20 h-9 rounded-lg bg-(--color-warm)/28"),
            ),
            box_tw(
                demo_card,
                tw!("absolute inset-0 flex items-center justify-center"),
            ),
        ],
        tw!("w-[288px] h-[116px] rounded-xl overflow-hidden border border-(--color-line)/10"),
    );

    let ref_card = row_tw(
        [
            box_tw(
                Space::new(),
                tw!("w-2.5 h-2.5 rounded-full bg-(--color-accent)"),
            ),
            col_tw(
                [
                    text("Reference").tw(tw!("text-[12.5px] font-semibold text-(--color-ink)")),
                    text("100% solid").tw(tw!("text-[11px] font-medium text-(--color-mono) tabular-nums")),
                ],
                tw!("gap-0.5"),
            ),
        ],
        tw!("w-[144px] h-[64px] px-3.5 gap-2.5 rounded-xl bg-(--color-card) border border-(--color-line)/10 shadow-xs items-center"),
    );

    let stage = box_tw(
        row_tw([grid_bg, ref_card], tw!("gap-4 items-center justify-center")),
        tw!("w-full h-full bg-(--color-surface) rounded-xl flex items-center justify-center"),
    );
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

    let stage = stack_tw(
        [
            box_tw(
                Space::new(),
                tw!("absolute inset-0 bg-linear-to-br from-[#0F172A] via-[#1E4E79] to-[#1E78B8]"),
            ),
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
                        text(label).tw(tw!("text-[11px] font-medium text-[#475166] dark:text-[#9AA5BA]")),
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
            tw!("px-5 py-3.5 gap-3.5 bg-(--color-card) border border-(--color-line)/10 rounded-xl shadow-sm items-center"),
            "shadow-sm",
        ),
        1 => (
            tw!("px-5 py-3.5 gap-3.5 bg-(--color-card) border border-(--color-line)/10 rounded-xl shadow-md items-center"),
            "shadow-md",
        ),
        2 => (
            tw!("px-5 py-3.5 gap-3.5 bg-(--color-card) border border-(--color-line)/10 rounded-xl shadow-xl items-center"),
            "shadow-xl",
        ),
        _ => (
            tw!("px-5 py-3.5 gap-3.5 bg-(--color-card) border border-sky-500/35 rounded-xl shadow-lg shadow-sky-500/35 items-center"),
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
                        text(subtitle).tw(tw!("text-[11px] font-medium text-(--color-mono)")),
                    ],
                    tw!("gap-0.5"),
                ),
            ],
            cls,
        ),
        tw!("w-full h-full bg-(--color-surface) rounded-xl flex items-center justify-center"),
    );

    util_shell(
        look,
        stage,
        preset_pills(&["shadow-sm", "shadow-md", "shadow-xl", "shadow-sky"], idx),
    )
}

pub fn view_border_radius<'a>(idx: usize, look: LandingLook) -> UiElement<'a> {
    // Concentric UI tile geometry: outer height = 64px (p-3 = 12px around 40px inner controls),
    // so rounded-full gives exact concentricity (outer R = 32px, inner R = 20px, 32 - 12 = 20px).
    let (card_cls, badge_cls, btn_cls, radius_note, chip_label) = match idx {
        0 => (
            tw!("w-[392px] h-[64px] p-3 gap-3.5 rounded-none bg-(--color-card) border border-(--color-line)/14 shadow-md items-center justify-between"),
            tw!("w-10 h-10 rounded-none bg-(--color-accent)/12 border border-(--color-accent)/28 flex items-center justify-center"),
            tw!("h-10 px-4 rounded-none bg-(--color-accent) shadow-xs flex items-center justify-center"),
            "0px sharp corners",
            "0px",
        ),
        1 => (
            tw!("w-[392px] h-[64px] p-3 gap-3.5 rounded-md bg-(--color-card) border border-(--color-line)/14 shadow-md items-center justify-between"),
            tw!("w-10 h-10 rounded-xs bg-(--color-accent)/12 border border-(--color-accent)/28 flex items-center justify-center"),
            tw!("h-10 px-4 rounded-xs bg-(--color-accent) shadow-xs flex items-center justify-center"),
            "6px tailored radius",
            "6px",
        ),
        2 => (
            tw!("w-[392px] h-[64px] p-3 gap-3.5 rounded-xl bg-(--color-card) border border-(--color-line)/14 shadow-md items-center justify-between"),
            tw!("w-10 h-10 rounded-lg bg-(--color-accent)/12 border border-(--color-accent)/28 flex items-center justify-center"),
            tw!("h-10 px-4 rounded-lg bg-(--color-accent) shadow-xs flex items-center justify-center"),
            "12px studio card",
            "12px",
        ),
        _ => (
            tw!("w-[392px] h-[64px] p-3 gap-3.5 rounded-full bg-(--color-card) border border-(--color-line)/14 shadow-md items-center justify-between"),
            tw!("w-10 h-10 rounded-full bg-(--color-accent)/12 border border-(--color-accent)/28 flex items-center justify-center"),
            tw!("h-10 px-4 rounded-full bg-(--color-accent) shadow-xs flex items-center justify-center"),
            "9999px full capsule",
            "Full",
        ),
    };

    let tile = row_tw(
        [
            row_tw(
                [
                    box_tw(
                        svg_tw(
                            icon_rounded_frame(),
                            tw!("w-4 h-4 fill-none stroke-(--color-accent-hi) stroke-[1.8]"),
                        ),
                        badge_cls,
                    ),
                    col_tw(
                        [
                            text("Surface Radius")
                                .tw(tw!("text-[13px] font-semibold text-(--color-ink)")),
                            text(radius_note)
                                .tw(tw!("text-[11px] font-medium text-(--color-mono) tabular-nums")),
                        ],
                        tw!("gap-0.5"),
                    ),
                ],
                tw!("gap-3 items-center"),
            ),
            box_tw(
                text(chip_label)
                    .tw(tw!("text-[12px] font-semibold text-(--color-on-accent) tabular-nums")),
                btn_cls,
            ),
        ],
        card_cls,
    );

    let stage = box_tw(
        tile,
        tw!("w-full h-full bg-(--color-surface) rounded-xl flex items-center justify-center"),
    );

    util_shell(
        look,
        stage,
        preset_pills(
            &["rounded-none", "rounded-md", "rounded-xl", "rounded-full"],
            idx,
        ),
    )
}

pub fn view_scale<'a>(idx: usize, look: LandingLook) -> UiElement<'a> {
    let (card_cls, pct) = match idx {
        0 => (
            tw!("w-[188px] h-[68px] px-3.5 py-2.5 gap-3 rounded-xl bg-(--color-card) border border-(--color-line)/14 shadow-lg scale-75 items-center"),
            "75% scale",
        ),
        1 => (
            tw!("w-[188px] h-[68px] px-3.5 py-2.5 gap-3 rounded-xl bg-(--color-card) border border-(--color-line)/14 shadow-lg scale-100 items-center"),
            "100% baseline",
        ),
        2 => (
            tw!("w-[188px] h-[68px] px-3.5 py-2.5 gap-3 rounded-xl bg-(--color-card) border border-(--color-line)/14 shadow-lg scale-110 items-center"),
            "110% scale",
        ),
        _ => (
            tw!("w-[188px] h-[68px] px-3.5 py-2.5 gap-3 rounded-xl bg-(--color-card) border border-(--color-line)/14 shadow-lg scale-125 items-center"),
            "125% scale",
        ),
    };

    let card = row_tw(
        [
            box_tw(
                svg_tw(
                    icon_maximize(),
                    tw!("w-4 h-4 fill-none stroke-(--color-accent-hi) stroke-[1.8]"),
                ),
                tw!("w-9 h-9 rounded-lg bg-(--color-accent)/12 border border-(--color-accent)/28 flex items-center justify-center"),
            ),
            col_tw(
                [
                    text("Scale Card").tw(tw!("text-[13px] font-semibold text-(--color-ink)")),
                    text(pct).tw(tw!("text-[11px] font-medium text-(--color-accent-hi) tabular-nums")),
                ],
                tw!("gap-0.5"),
            ),
        ],
        card_cls,
    );

    let stage = stack_tw(
        [
            box_tw(Space::new(), tw!("absolute inset-0 bg-(--color-surface) rounded-xl")),
            // Subtle 125% outer envelope guide so scaling up reads clearly against the frame.
            box_tw(
                box_tw(
                    Space::new(),
                    tw!("w-[235px] h-[85px] rounded-2xl border border-dashed border-(--color-line)/12"),
                ),
                tw!("absolute inset-0 flex items-center justify-center"),
            ),
            // 100% ghost origin outline so scale-75 immediately reveals the unscaled footprint.
            box_tw(
                box_tw(
                    Space::new(),
                    tw!("w-[188px] h-[68px] rounded-xl bg-(--color-accent)/6 border border-dashed border-(--color-accent)/40"),
                ),
                tw!("absolute inset-0 flex items-center justify-center"),
            ),
            box_tw(card, tw!("absolute inset-0 flex items-center justify-center")),
        ],
        tw!("w-full h-full items-center justify-center"),
    );

    util_shell(
        look,
        stage,
        preset_pills(&["scale-75", "scale-100", "scale-110", "scale-125"], idx),
    )
}

pub fn view_rotate<'a>(idx: usize, look: LandingLook) -> UiElement<'a> {
    // Dimensions 166x66 keep (W + H) * sin(45deg) ~= 164px inside the 180px stage clip rect
    // so even rotate-45 has clean vertical breathing room with zero clipping.
    let (card_cls, deg_badge, subtitle) = match idx {
        0 => (
            tw!("w-[166px] h-[66px] px-3 py-2.5 gap-2.5 rounded-xl bg-(--color-card) border border-(--color-line)/14 shadow-lg -rotate-6 items-center"),
            "-6°",
            "Tilt left",
        ),
        1 => (
            tw!("w-[166px] h-[66px] px-3 py-2.5 gap-2.5 rounded-xl bg-(--color-card) border border-(--color-line)/14 shadow-lg rotate-0 items-center"),
            "0°",
            "Level origin",
        ),
        2 => (
            tw!("w-[166px] h-[66px] px-3 py-2.5 gap-2.5 rounded-xl bg-(--color-card) border border-(--color-line)/14 shadow-lg rotate-6 items-center"),
            "6°",
            "Studio pass",
        ),
        3 => (
            tw!("w-[166px] h-[66px] px-3 py-2.5 gap-2.5 rounded-xl bg-(--color-card) border border-(--color-line)/14 shadow-lg rotate-12 items-center"),
            "12°",
            "Tilted card",
        ),
        _ => (
            tw!("w-[166px] h-[66px] px-3 py-2.5 gap-2.5 rounded-xl bg-(--color-card) border border-(--color-line)/14 shadow-lg rotate-45 items-center"),
            "45°",
            "Diagonal",
        ),
    };

    let card = row_tw(
        [
            box_tw(
                svg_tw(
                    icon_rotate_cw(),
                    tw!("w-4 h-4 fill-none stroke-(--color-accent-hi) stroke-[1.8]"),
                ),
                tw!("w-9 h-9 rounded-lg bg-(--color-accent)/12 border border-(--color-accent)/28 flex items-center justify-center"),
            ),
            col_tw(
                [
                    row_tw(
                        [
                            text("Release").tw(tw!("text-[12.5px] font-semibold text-(--color-ink)")),
                            box_tw(
                                text(deg_badge).tw(tw!(
                                    "text-[10.5px] font-semibold text-(--color-on-accent) tabular-nums"
                                )),
                                tw!("px-1.5 py-0.5 rounded-full bg-(--color-accent)"),
                            ),
                        ],
                        tw!("gap-1.5 items-center"),
                    ),
                    text(subtitle).tw(tw!("text-[11px] font-medium text-(--color-mono)")),
                ],
                tw!("gap-0.5"),
            ),
        ],
        card_cls,
    );

    let stage = stack_tw(
        [
            box_tw(Space::new(), tw!("absolute inset-0 bg-(--color-surface) rounded-xl")),
            // Subtle horizontal/vertical origin crosshair lines
            box_tw(
                box_tw(Space::new(), tw!("w-[220px] h-px bg-(--color-line)/8")),
                tw!("absolute inset-0 flex items-center justify-center"),
            ),
            // Dashed ghost origin outline matching the unrotated card footprint
            box_tw(
                box_tw(
                    Space::new(),
                    tw!("w-[166px] h-[66px] rounded-xl bg-(--color-accent)/6 border border-dashed border-(--color-accent)/42"),
                ),
                tw!("absolute inset-0 flex items-center justify-center"),
            ),
            box_tw(card, tw!("absolute inset-0 flex items-center justify-center")),
        ],
        tw!("w-full h-full items-center justify-center"),
    );

    util_shell(
        look,
        stage,
        preset_pills(
            &["-rotate-6", "rotate-0", "rotate-6", "rotate-12", "rotate-45"],
            idx,
        ),
    )
}

pub fn view_bg_color<'a>(idx: usize, look: LandingLook) -> UiElement<'a> {
    let (card_cls, badge_cls, icon_cls, title_cls, sub_cls, pill_cls, pill_txt_cls, title, hex_note, token) = match idx {
        0 => (
            tw!("w-[368px] px-4 py-3.5 rounded-xl bg-sky-600 border border-white/18 shadow-lg items-center justify-between gap-3"),
            tw!("w-9 h-9 rounded-lg bg-white/18 border border-white/25 flex items-center justify-center"),
            tw!("w-4 h-4 fill-none stroke-white stroke-[1.8]"),
            tw!("text-[13px] font-semibold text-white"),
            tw!("text-[11px] font-medium text-white/80 tabular-nums"),
            tw!("px-2.5 py-1 rounded-full bg-white/18 border border-white/22"),
            tw!("text-[11px] font-semibold text-white"),
            "Cerulean Surface",
            "#0284C7",
            "bg-sky-600",
        ),
        1 => (
            tw!("w-[368px] px-4 py-3.5 rounded-xl bg-amber-500 border border-[#111622]/12 shadow-lg items-center justify-between gap-3"),
            tw!("w-9 h-9 rounded-lg bg-[#111622]/12 border border-[#111622]/16 flex items-center justify-center"),
            tw!("w-4 h-4 fill-none stroke-[#111622] stroke-[1.8]"),
            tw!("text-[13px] font-semibold text-[#111622]"),
            tw!("text-[11px] font-medium text-[#111622]/75 tabular-nums"),
            tw!("px-2.5 py-1 rounded-full bg-[#111622]/12 border border-[#111622]/15"),
            tw!("text-[11px] font-semibold text-[#111622]"),
            "Amber Accent",
            "#F59E0B",
            "bg-amber-500",
        ),
        2 => (
            tw!("w-[368px] px-4 py-3.5 rounded-xl bg-slate-800 border border-white/14 shadow-lg items-center justify-between gap-3"),
            tw!("w-9 h-9 rounded-lg bg-white/10 border border-white/16 flex items-center justify-center"),
            tw!("w-4 h-4 fill-none stroke-[#6CB8EB] stroke-[1.8]"),
            tw!("text-[13px] font-semibold text-[#F0F3F9]"),
            tw!("text-[11px] font-medium text-[#9AA5BA] tabular-nums"),
            tw!("px-2.5 py-1 rounded-full bg-white/10 border border-white/14"),
            tw!("text-[11px] font-semibold text-[#F0F3F9]"),
            "Obsidian Slate",
            "#1E293B",
            "bg-slate-800",
        ),
        _ => (
            tw!("w-[368px] px-4 py-3.5 rounded-xl bg-sky-500/20 border border-sky-500/40 shadow-sm items-center justify-between gap-3"),
            tw!("w-9 h-9 rounded-lg bg-sky-500/18 border border-sky-500/35 flex items-center justify-center"),
            tw!("w-4 h-4 fill-none stroke-(--color-accent-hi) stroke-[1.8]"),
            tw!("text-[13px] font-semibold text-(--color-ink)"),
            tw!("text-[11px] font-medium text-(--color-ink-2) tabular-nums"),
            tw!("px-2.5 py-1 rounded-full bg-(--color-card)/75 border border-sky-500/30"),
            tw!("text-[11px] font-semibold text-(--color-ink)"),
            "Translucent Wash",
            "20% alpha tint",
            "bg-sky-500/20",
        ),
    };

    let card = row_tw(
        [
            row_tw(
                [
                    box_tw(svg_tw(icon_swatch(), icon_cls), badge_cls),
                    col_tw(
                        [text(title).tw(title_cls), text(hex_note).tw(sub_cls)],
                        tw!("gap-0.5"),
                    ),
                ],
                tw!("gap-3 items-center"),
            ),
            box_tw(text(token).tw(pill_txt_cls), pill_cls),
        ],
        card_cls,
    );

    let stage = box_tw(
        card,
        tw!("w-full h-full bg-(--color-surface) rounded-xl flex items-center justify-center"),
    );
    util_shell(
        look,
        stage,
        preset_pills(
            &["bg-sky-600", "bg-amber-500", "bg-slate-800", "bg-sky-500/20"],
            idx,
        ),
    )
}
