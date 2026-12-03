//! Live interactive Guide demos styled with the Matte Carbon + Vermilion studio system:
//! - Getting Started: Vault / Unlock toggle card
//! - Native .tw() Ergonomics: live native button, checkbox, and text_input

use iced::widget::{button, checkbox, container, text, text_input};
use iss::{box_tw, col_tw, row_tw, svg_tw, tw, SvgLineCap, SvgLineJoin, SvgScene, TwExt};

use super::{Msg, UiElement};

fn lucide_scene() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s
}

fn icon_lock() -> SvgScene {
    lucide_scene()
        .path("M5 11 h14 a2 2 0 0 1 2 2 v7 a2 2 0 0 1 -2 2 H5 a2 2 0 0 1 -2 -2 v-7 a2 2 0 0 1 2 -2 Z")
        .path("M7 11 V7 a5 5 0 0 1 10 0 v4")
        .path("M12 15.5 v2")
}

fn icon_unlock() -> SvgScene {
    lucide_scene()
        .path("M5 11 h14 a2 2 0 0 1 2 2 v7 a2 2 0 0 1 -2 2 H5 a2 2 0 0 1 -2 -2 v-7 a2 2 0 0 1 2 -2 Z")
        .path("M7 11 V7 a5 5 0 0 1 9.9 -1")
        .path("M12 15.5 v2")
}

#[derive(Default)]
pub struct VaultState {
    pub unlocked: bool,
}

impl VaultState {
    pub fn update(&mut self, msg: Msg) {
        if matches!(msg, Msg::ToggleVaultLock) {
            self.unlocked = !self.unlocked;
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let status_row: UiElement<'_> = if self.unlocked {
            text("Unlocked · 48 items").tw(tw!("text-xs font-medium text-orange-300"))
        } else {
            text("Locked · 48 items").tw(tw!("text-xs text-[#a1a1aa]"))
        };

        let action_btn = if self.unlocked {
            button(text("Lock").tw(tw!("text-sm font-semibold text-[#f4f4f5]")))
                .on_press(Msg::ToggleVaultLock)
                .tw(tw!("px-4 py-2 bg-[#232327] hover:bg-[#2c2c31] active:bg-[#1b1b1f] border border-orange-400/35 rounded-xl cursor-pointer"))
        } else {
            button(text("Unlock").tw(tw!("text-sm font-semibold text-white")))
                .on_press(Msg::ToggleVaultLock)
                .tw(tw!("px-4 py-2 bg-orange-600 hover:bg-orange-500 active:bg-orange-700 rounded-xl shadow-lg shadow-orange-600/30 cursor-pointer"))
        };

        let card_cls = if self.unlocked {
            tw!("w-[412px] p-5 bg-[#151517] border border-orange-500/40 rounded-2xl shadow-md")
        } else {
            tw!("w-[412px] p-5 bg-[#151517] border border-white/10 rounded-2xl shadow-md")
        };

        let emblem = if self.unlocked {
            box_tw(
                svg_tw(
                    icon_unlock(),
                    tw!("w-[18px] h-[18px] fill-none stroke-[#fdba74] stroke-[1.8]"),
                ),
                tw!("w-10 h-10 rounded-xl bg-orange-500/22 border border-orange-400/40 flex items-center justify-center shadow-sm"),
            )
        } else {
            box_tw(
                svg_tw(
                    icon_lock(),
                    tw!("w-[18px] h-[18px] fill-none stroke-[#fb923c] stroke-[1.8]"),
                ),
                tw!("w-10 h-10 rounded-xl bg-orange-500/14 border border-orange-400/25 flex items-center justify-center shadow-sm"),
            )
        };

        box_tw(
            container(row_tw(
                [
                    row_tw(
                        [
                            emblem,
                            col_tw(
                                [
                                    text("Vault").tw(tw!("text-base font-bold text-[#f4f4f5]")),
                                    status_row,
                                ],
                                tw!("gap-0.5"),
                            ),
                        ],
                        tw!("items-center gap-3"),
                    ),
                    action_btn,
                ],
                tw!("w-full items-center justify-between gap-3.5"),
            ))
            .tw(card_cls),
            tw!("w-full h-full p-6 bg-[#111113] flex items-center justify-center"),
        )
    }
}

pub struct NativeTwState {
    pub clicks: u32,
    pub checked: bool,
    pub input_val: String,
}

impl Default for NativeTwState {
    fn default() -> Self {
        Self {
            clicks: 0,
            checked: true,
            input_val: String::from("orange-500"),
        }
    }
}

impl NativeTwState {
    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::IncrementClicks => self.clicks += 1,
            Msg::ToggleNativeCheck(v) => self.checked = v,
            Msg::UpdateNativeInput(s) => self.input_val = s,
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let count_label = format!("Save ({})", self.clicks);

        let card = col_tw(
            [
                row_tw(
                    [
                        text_input("Type a class...", &self.input_val)
                            .on_input(Msg::UpdateNativeInput)
                            .tw(tw!("flex-1 px-3 py-2 bg-[#111113] border border-white/12 focus:border-orange-400 rounded-xl text-xs text-[#f4f4f5] cursor-text")),
                        button(text(count_label).tw(tw!("text-xs font-semibold text-white")))
                            .on_press(Msg::IncrementClicks)
                            .tw(tw!("px-3.5 py-2 bg-orange-600 hover:bg-orange-500 active:bg-orange-700 rounded-xl shadow-md cursor-pointer")),
                    ],
                    tw!("w-full gap-2.5 items-center"),
                ),
                row_tw(
                    [
                        checkbox(self.checked)
                            .label("Enable frosted glass")
                            .on_toggle(Msg::ToggleNativeCheck)
                            .tw(tw!("accent-orange-500 text-xs text-[#f4f4f5] cursor-pointer")),
                        text(if self.checked { "active" } else { "paused" }).tw(
                            if self.checked {
                                tw!("text-[11px] font-medium text-orange-300")
                            } else {
                                tw!("text-[11px] font-medium text-[#71717a]")
                            },
                        ),
                    ],
                    tw!("w-full items-center justify-between"),
                ),
            ],
            tw!("w-[444px] p-4 gap-3.5 bg-[#151517] border border-white/8 rounded-2xl shadow-md"),
        );

        box_tw(
            card,
            tw!("w-full h-full p-4 bg-[#111113] flex items-center justify-center"),
        )
    }
}
