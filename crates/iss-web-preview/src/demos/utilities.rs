//! Live interactive utility page demos styled with Matte Carbon + Vermilion
//! (real cursor hover, opacity, backdrop blur, box-shadow, scale, rotate, and background-color).

use iced::widget::{button, text, Space};
use iss::{box_tw, col_tw, row_tw, stack_tw, svg_tw, tw, SvgLineCap, SvgLineJoin, SvgScene, TwExt};

use super::{Msg, UiElement};

fn lucide_scene() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s
}

fn icon_specimen() -> SvgScene {
    lucide_scene()
        .path("M12 3.5 L20.5 12 L12 20.5 L3.5 12 Z")
        .path("M12 8.2 L15.8 12 L12 15.8 L8.2 12 Z")
}

fn icon_layers() -> SvgScene {
    lucide_scene()
        .path("M12 3 L2 8 L12 13 L22 8 Z")
        .path("M2 13 L12 18 L22 13")
        .path("M2 17.5 L12 22 L22 17.5")
}

fn preset_pills<'a>(labels: &[&'static str], active: usize) -> UiElement<'a> {
    let items: Vec<UiElement<'a>> = labels
        .iter()
        .enumerate()
        .map(|(i, lbl)| {
            let cls = if i == active {
                tw!("px-2.5 py-1 rounded-lg bg-orange-600 text-white border border-orange-400/35 cursor-pointer")
            } else {
                tw!("px-2.5 py-1 rounded-lg bg-[#1c1c1f] hover:bg-[#252529] text-[#a1a1aa] border border-white/8 cursor-pointer")
            };
            button(text(*lbl).tw(tw!("text-[11px] font-medium text-[#f4f4f5]")))
                .on_press(Msg::SelectUtilPreset(i))
                .tw(cls)
        })
        .collect();
    row_tw(items, tw!("gap-1.5 items-center justify-center"))
}

fn util_shell<'a>(stage: UiElement<'a>, footer: UiElement<'a>) -> UiElement<'a> {
    col_tw(
        [
            box_tw(
                stage,
                tw!("w-full flex-1 bg-[#151517] border border-white/8 rounded-2xl flex items-center justify-center overflow-hidden p-3"),
            ),
            footer,
        ],
        tw!("w-full h-full p-3 gap-2.5 bg-[#111113] items-center justify-between"),
    )
}

fn specimen_card<'a>(outer_cls: iss::TwStyle) -> UiElement<'a> {
    box_tw(
        box_tw(
            svg_tw(
                icon_specimen(),
                tw!("w-6 h-6 fill-none stroke-white/90 stroke-[1.7]"),
            ),
            tw!("w-full h-full bg-linear-to-br from-[#ea580c] via-[#c2410c] to-[#7c2d12] flex items-center justify-center"),
        ),
        outer_cls,
    )
}

pub fn view_cursor<'a>() -> UiElement<'a> {
    let tiles = row_tw(
        [
            box_tw(
                text("cursor-pointer").tw(tw!("font-mono text-[11px] font-semibold text-white")),
                tw!("flex-1 h-16 rounded-xl bg-orange-600 hover:bg-orange-500 border border-orange-400/35 shadow-md flex items-center justify-center cursor-pointer"),
            ),
            box_tw(
                text("cursor-grab").tw(tw!("font-mono text-[11px] font-semibold text-[#f4f4f5]")),
                tw!("flex-1 h-16 rounded-xl bg-[#1c1c1f] hover:bg-[#252529] border border-white/10 flex items-center justify-center cursor-grab"),
            ),
            box_tw(
                text("cursor-text").tw(tw!("font-mono text-[11px] font-semibold text-orange-300")),
                tw!("flex-1 h-16 rounded-xl bg-[#1c1c1f] hover:bg-[#252529] border border-orange-400/30 flex items-center justify-center cursor-text"),
            ),
            box_tw(
                text("not-allowed").tw(tw!("font-mono text-[11px] font-semibold text-[#71717a]")),
                tw!("flex-1 h-16 rounded-xl bg-[#141416] border border-white/6 opacity-65 flex items-center justify-center cursor-not-allowed"),
            ),
        ],
        tw!("w-full gap-2 items-center"),
    );

    util_shell(
        tiles,
        text("Hover each tile to inspect live Iced mouse::Interaction cursors")
            .tw(tw!("text-[11px] font-medium text-[#a1a1aa]")),
    )
}

pub fn view_opacity<'a>(idx: usize) -> UiElement<'a> {
    let cls = match idx {
        0 => tw!("w-28 h-16 rounded-xl overflow-hidden border border-white/15 opacity-25 shadow-md"),
        1 => tw!("w-28 h-16 rounded-xl overflow-hidden border border-white/15 opacity-50 shadow-md"),
        2 => tw!("w-28 h-16 rounded-xl overflow-hidden border border-white/15 opacity-75 shadow-md"),
        _ => tw!("w-28 h-16 rounded-xl overflow-hidden border border-white/15 opacity-100 shadow-md"),
    };
    let stage = row_tw(
        [
            specimen_card(cls),
            col_tw(
                [
                    text("Reference").tw(tw!("text-[10px] font-semibold text-[#f4f4f5]")),
                    text("100% solid").tw(tw!("text-[9.5px] text-[#a1a1aa]")),
                ],
                tw!("w-28 h-16 px-3 rounded-xl bg-[#1c1c1f] border border-white/8 justify-center gap-0.5"),
            ),
        ],
        tw!("gap-4 items-center"),
    );
    util_shell(
        stage,
        preset_pills(&["opacity-25", "opacity-50", "opacity-75", "opacity-100"], idx),
    )
}

pub fn view_backdrop_blur<'a>(idx: usize) -> UiElement<'a> {
    let glass = match idx {
        0 => tw!("w-56 h-20 rounded-xl bg-[#111113]/56 border border-white/18 backdrop-blur-none flex items-center justify-center"),
        1 => tw!("w-56 h-20 rounded-xl bg-[#111113]/56 border border-white/18 backdrop-blur-sm flex items-center justify-center"),
        2 => tw!("w-56 h-20 rounded-xl bg-[#111113]/56 border border-white/18 backdrop-blur-md flex items-center justify-center"),
        _ => tw!("w-56 h-20 rounded-xl bg-[#111113]/56 border border-white/18 backdrop-blur-xl flex items-center justify-center"),
    };
    let stage = stack_tw(
        [
            box_tw(Space::new(), tw!("absolute top-2 left-8 w-20 h-20 rounded-full bg-amber-200/85")),
            box_tw(Space::new(), tw!("absolute bottom-2 right-10 w-24 h-14 rounded-xl bg-sky-700/85")),
            box_tw(Space::new(), tw!("absolute top-3 right-28 w-16 h-16 rounded-full bg-orange-400/80")),
            box_tw(
                box_tw(text("Frosted Glass").tw(tw!("text-xs font-semibold text-[#f4f4f5]")), glass),
                tw!("absolute inset-0 flex items-center justify-center"),
            ),
        ],
        tw!("w-full h-full isolate rounded-xl overflow-hidden bg-linear-to-br from-[#431407] via-[#ea580c] to-[#fdba74]"),
    );
    util_shell(stage, preset_pills(&["none", "sm", "md", "xl"], idx))
}

pub fn view_box_shadow<'a>(idx: usize) -> UiElement<'a> {
    let cls = match idx {
        0 => tw!("px-4 py-3 gap-3 bg-[#1c1c1f] border border-white/8 rounded-xl shadow-sm items-center"),
        1 => tw!("px-4 py-3 gap-3 bg-[#1c1c1f] border border-white/8 rounded-xl shadow-lg items-center"),
        2 => tw!("px-4 py-3 gap-3 bg-[#1c1c1f] border border-white/10 rounded-xl shadow-2xl items-center"),
        _ => tw!("px-4 py-3 gap-3 bg-[#1c1c1f] border border-orange-400/35 rounded-xl shadow-xl shadow-orange-600/50 items-center"),
    };
    let stage = box_tw(
        row_tw(
            [
                box_tw(
                    svg_tw(
                        icon_layers(),
                        tw!("w-4 h-4 fill-none stroke-[#fb923c] stroke-[1.8]"),
                    ),
                    tw!("w-8 h-8 rounded-lg bg-orange-500/18 border border-orange-400/35 flex items-center justify-center"),
                ),
                col_tw(
                    [
                        text("Elevated Surface").tw(tw!("text-[11px] font-semibold text-[#f4f4f5]")),
                        text("Matte Carbon").tw(tw!("text-[9.5px] text-[#a1a1aa]")),
                    ],
                    tw!("gap-0.5"),
                ),
            ],
            cls,
        ),
        tw!("w-full h-full bg-[#111113] rounded-xl flex items-center justify-center"),
    );
    util_shell(
        stage,
        preset_pills(&["shadow-sm", "shadow-lg", "shadow-2xl", "shadow-orange"], idx),
    )
}

pub fn view_scale<'a>(idx: usize) -> UiElement<'a> {
    let cls = match idx {
        0 => tw!("w-24 h-16 rounded-xl overflow-hidden border border-white/15 scale-75 shadow-lg"),
        1 => tw!("w-24 h-16 rounded-xl overflow-hidden border border-white/15 scale-100 shadow-lg"),
        2 => tw!("w-24 h-16 rounded-xl overflow-hidden border border-white/15 scale-110 shadow-lg"),
        _ => tw!("w-24 h-16 rounded-xl overflow-hidden border border-white/15 scale-125 shadow-lg"),
    };
    let stage = stack_tw(
        [
            box_tw(
                Space::new(),
                tw!("absolute inset-0 rounded-xl bg-orange-500/10 border border-dashed border-orange-400/40"),
            ),
            box_tw(
                specimen_card(cls),
                tw!("absolute inset-0 flex items-center justify-center"),
            ),
        ],
        tw!("w-40 h-24 items-center justify-center"),
    );
    util_shell(
        stage,
        preset_pills(&["scale-75", "scale-100", "scale-110", "scale-125"], idx),
    )
}

pub fn view_rotate<'a>(idx: usize) -> UiElement<'a> {
    let cls = match idx {
        0 => tw!("w-24 h-16 rounded-xl overflow-hidden border border-white/15 rotate-0 shadow-lg"),
        1 => tw!("w-24 h-16 rounded-xl overflow-hidden border border-white/15 rotate-6 shadow-lg"),
        2 => tw!("w-24 h-16 rounded-xl overflow-hidden border border-white/15 rotate-12 shadow-lg"),
        _ => tw!("w-24 h-16 rounded-xl overflow-hidden border border-white/15 rotate-45 shadow-lg"),
    };
    let stage = stack_tw(
        [
            box_tw(
                Space::new(),
                tw!("absolute inset-0 rounded-xl bg-orange-500/10 border border-dashed border-orange-400/40"),
            ),
            box_tw(
                specimen_card(cls),
                tw!("absolute inset-0 flex items-center justify-center"),
            ),
        ],
        tw!("w-40 h-24 items-center justify-center"),
    );
    util_shell(
        stage,
        preset_pills(&["rotate-0", "rotate-6", "rotate-12", "rotate-45"], idx),
    )
}

pub fn view_bg_color<'a>(idx: usize) -> UiElement<'a> {
    let cls = match idx {
        0 => tw!("w-52 h-16 rounded-xl bg-orange-600 flex items-center justify-center shadow-lg"),
        1 => tw!("w-52 h-16 rounded-xl bg-amber-200 flex items-center justify-center shadow-lg"),
        2 => tw!("w-52 h-16 rounded-xl bg-[#1c1c1f] border border-white/12 flex items-center justify-center shadow-lg"),
        _ => tw!("w-52 h-16 rounded-xl bg-orange-500/25 border border-orange-400/45 flex items-center justify-center"),
    };
    let txt_cls = if idx == 1 {
        tw!("font-mono text-xs font-semibold text-[#171614]")
    } else {
        tw!("font-mono text-xs font-semibold text-[#f4f4f5]")
    };
    let label = match idx {
        0 => "bg-orange-600 · #ea580c",
        1 => "bg-amber-200 · #fde68a",
        2 => "bg-[#1c1c1f] · Carbon",
        _ => "bg-orange-500/25 · Glass",
    };
    let stage = box_tw(text(label).tw(txt_cls), cls);
    util_shell(
        stage,
        preset_pills(
            &["bg-orange-600", "bg-amber-200", "bg-[#1c1c1f]", "bg-orange-500/25"],
            idx,
        ),
    )
}
