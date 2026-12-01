//! Live interactive utility page demos (real cursor hover, opacity, backdrop blur,
//! box-shadow, scale, rotate, and background-color).

use iced::widget::{button, text, Space};
use iss::{box_tw, col_tw, row_tw, stack_tw, tw, TwExt};

use super::{Msg, UiElement};

fn preset_pills<'a>(labels: &[&'static str], active: usize) -> UiElement<'a> {
    let items: Vec<UiElement<'a>> = labels
        .iter()
        .enumerate()
        .map(|(i, lbl)| {
            let cls = if i == active {
                tw!("px-2.5 py-1 rounded-md bg-violet-600 text-white cursor-pointer")
            } else {
                tw!("px-2.5 py-1 rounded-md bg-white/8 hover:bg-white/15 text-zinc-300 cursor-pointer")
            };
            button(text(*lbl).tw(tw!("font-mono text-[11px] font-medium text-white")))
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
                tw!("w-full flex-1 bg-[#191724] border border-white/10 rounded-xl flex items-center justify-center overflow-hidden p-3"),
            ),
            footer,
        ],
        tw!("w-full h-full p-3 gap-2.5 bg-[#12111a] items-center justify-between"),
    )
}

pub fn view_cursor<'a>() -> UiElement<'a> {
    let tiles = row_tw(
        [
            box_tw(
                text("cursor-pointer").tw(tw!("font-mono text-[11px] font-semibold text-white")),
                tw!("flex-1 h-16 rounded-xl bg-violet-600 hover:bg-violet-500 flex items-center justify-center cursor-pointer"),
            ),
            box_tw(
                text("cursor-grab").tw(tw!("font-mono text-[11px] font-semibold text-white")),
                tw!("flex-1 h-16 rounded-xl bg-purple-600 hover:bg-purple-500 flex items-center justify-center cursor-grab"),
            ),
            box_tw(
                text("cursor-text").tw(tw!("font-mono text-[11px] font-semibold text-white")),
                tw!("flex-1 h-16 rounded-xl bg-indigo-600 hover:bg-indigo-500 flex items-center justify-center cursor-text"),
            ),
            box_tw(
                text("not-allowed").tw(tw!("font-mono text-[11px] font-semibold text-zinc-300")),
                tw!("flex-1 h-16 rounded-xl bg-zinc-700 opacity-75 flex items-center justify-center cursor-not-allowed"),
            ),
        ],
        tw!("w-full gap-2 items-center"),
    );

    util_shell(
        tiles,
        text("Hover each tile to inspect live Iced mouse::Interaction cursors")
            .tw(tw!("font-mono text-[11px] text-violet-300")),
    )
}

pub fn view_opacity<'a>(idx: usize) -> UiElement<'a> {
    let cls = match idx {
        0 => tw!("w-28 h-16 rounded-xl bg-violet-500 border-2 border-fuchsia-200 opacity-25 flex items-center justify-center"),
        1 => tw!("w-28 h-16 rounded-xl bg-violet-500 border-2 border-fuchsia-200 opacity-50 flex items-center justify-center"),
        2 => tw!("w-28 h-16 rounded-xl bg-violet-500 border-2 border-fuchsia-200 opacity-75 flex items-center justify-center"),
        _ => tw!("w-28 h-16 rounded-xl bg-violet-500 border-2 border-fuchsia-200 opacity-100 flex items-center justify-center"),
    };
    let stage = row_tw(
        [
            box_tw(text("ISS").tw(tw!("text-sm font-bold text-white")), cls),
            box_tw(
                text("Ref 100%").tw(tw!("font-mono text-[11px] text-zinc-300")),
                tw!("w-24 h-16 rounded-xl bg-white/10 border border-white/15 flex items-center justify-center"),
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
        0 => tw!("w-56 h-20 rounded-xl bg-[#120f1d]/55 border border-white/20 backdrop-blur-none flex items-center justify-center"),
        1 => tw!("w-56 h-20 rounded-xl bg-[#120f1d]/55 border border-white/20 backdrop-blur-sm flex items-center justify-center"),
        2 => tw!("w-56 h-20 rounded-xl bg-[#120f1d]/55 border border-white/20 backdrop-blur-md flex items-center justify-center"),
        _ => tw!("w-56 h-20 rounded-xl bg-[#120f1d]/55 border border-white/20 backdrop-blur-xl flex items-center justify-center"),
    };
    let stage = stack_tw(
        [
            box_tw(Space::new(0, 0), tw!("absolute top-2 left-8 w-20 h-20 rounded-full bg-amber-300")),
            box_tw(Space::new(0, 0), tw!("absolute bottom-2 right-10 w-24 h-14 rounded-xl bg-emerald-400")),
            box_tw(Space::new(0, 0), tw!("absolute top-3 right-28 w-16 h-16 rounded-lg bg-indigo-900")),
            box_tw(
                box_tw(text("Frosted Glass").tw(tw!("text-xs font-semibold text-white")), glass),
                tw!("absolute inset-0 flex items-center justify-center"),
            ),
        ],
        tw!("w-full h-full isolate rounded-lg overflow-hidden bg-linear-to-br from-violet-600 via-fuchsia-500 to-sky-400"),
    );
    util_shell(stage, preset_pills(&["none", "sm", "md", "xl"], idx))
}

pub fn view_box_shadow<'a>(idx: usize) -> UiElement<'a> {
    let cls = match idx {
        0 => tw!("w-36 h-16 bg-white rounded-xl shadow-sm flex items-center justify-center"),
        1 => tw!("w-36 h-16 bg-white rounded-xl shadow-lg flex items-center justify-center"),
        2 => tw!("w-36 h-16 bg-white rounded-xl shadow-2xl flex items-center justify-center"),
        _ => tw!("w-36 h-16 bg-white rounded-xl shadow-xl shadow-violet-600/50 flex items-center justify-center"),
    };
    let stage = box_tw(
        box_tw(text("Surface").tw(tw!("text-xs font-semibold text-zinc-900")), cls),
        tw!("w-full h-full bg-[#e9e4f5] rounded-lg flex items-center justify-center"),
    );
    util_shell(
        stage,
        preset_pills(&["shadow-sm", "shadow-lg", "shadow-2xl", "shadow-violet"], idx),
    )
}

pub fn view_scale<'a>(idx: usize) -> UiElement<'a> {
    let cls = match idx {
        0 => tw!("w-20 h-14 rounded-xl bg-violet-600 scale-75 flex items-center justify-center shadow-md"),
        1 => tw!("w-20 h-14 rounded-xl bg-violet-600 scale-100 flex items-center justify-center shadow-md"),
        2 => tw!("w-20 h-14 rounded-xl bg-violet-600 scale-110 flex items-center justify-center shadow-md"),
        _ => tw!("w-20 h-14 rounded-xl bg-violet-600 scale-125 flex items-center justify-center shadow-md"),
    };
    let stage = stack_tw(
        [
            box_tw(
                Space::new(0, 0),
                tw!("absolute inset-0 rounded-xl border border-dashed border-white/20 bg-white/5"),
            ),
            box_tw(
                box_tw(text("ISS").tw(tw!("text-xs font-bold text-white")), cls),
                tw!("absolute inset-0 flex items-center justify-center"),
            ),
        ],
        tw!("w-36 h-24 items-center justify-center"),
    );
    util_shell(
        stage,
        preset_pills(&["scale-75", "scale-100", "scale-110", "scale-125"], idx),
    )
}

pub fn view_rotate<'a>(idx: usize) -> UiElement<'a> {
    let cls = match idx {
        0 => tw!("w-20 h-14 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-400 rotate-0 flex items-center justify-center shadow-md"),
        1 => tw!("w-20 h-14 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-400 rotate-6 flex items-center justify-center shadow-md"),
        2 => tw!("w-20 h-14 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-400 rotate-12 flex items-center justify-center shadow-md"),
        _ => tw!("w-20 h-14 rounded-xl bg-linear-to-br from-violet-600 to-fuchsia-400 rotate-45 flex items-center justify-center shadow-md"),
    };
    let stage = stack_tw(
        [
            box_tw(
                Space::new(0, 0),
                tw!("absolute inset-0 rounded-xl border border-dashed border-white/20 bg-white/5"),
            ),
            box_tw(
                box_tw(text("ISS").tw(tw!("text-xs font-bold text-white")), cls),
                tw!("absolute inset-0 flex items-center justify-center"),
            ),
        ],
        tw!("w-36 h-24 items-center justify-center"),
    );
    util_shell(
        stage,
        preset_pills(&["rotate-0", "rotate-6", "rotate-12", "rotate-45"], idx),
    )
}

pub fn view_bg_color<'a>(idx: usize) -> UiElement<'a> {
    let cls = match idx {
        0 => tw!("w-48 h-16 rounded-xl bg-violet-600 flex items-center justify-center shadow-lg"),
        1 => tw!("w-48 h-16 rounded-xl bg-fuchsia-400 flex items-center justify-center shadow-lg"),
        2 => tw!("w-48 h-16 rounded-xl bg-sky-500 flex items-center justify-center shadow-lg"),
        _ => tw!("w-48 h-16 rounded-xl bg-violet-500/35 border border-violet-300/45 flex items-center justify-center"),
    };
    let txt_cls = if idx == 1 {
        tw!("text-xs font-bold text-zinc-950")
    } else {
        tw!("text-xs font-bold text-white")
    };
    let stage = box_tw(text("Background Swatch").tw(txt_cls), cls);
    util_shell(
        stage,
        preset_pills(
            &["bg-violet-600", "bg-fuchsia-400", "bg-sky-500", "bg-violet-500/35"],
            idx,
        ),
    )
}
