//! Live interactive Guide demos:
//! - Getting Started: Vault / Unlock toggle card
//! - Native .tw() Ergonomics: live native button, checkbox, and text_input

use iced::widget::{button, checkbox, container, text, text_input, Space};
use iss::{box_tw, col_tw, row_tw, tw, TwExt};

use super::{Msg, UiElement};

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
        let status_row = if self.unlocked {
            row_tw(
                [
                    box_tw(
                        Space::new(0, 0),
                        tw!("w-2 h-2 rounded-full bg-emerald-400"),
                    ),
                    text("Keyring unlocked").tw(tw!("text-xs font-medium text-emerald-300")),
                ],
                tw!("items-center gap-1.5"),
            )
        } else {
            text("Encrypted keyring locked").tw(tw!("text-xs text-zinc-400"))
        };

        let action_btn = if self.unlocked {
            button(text("Lock").tw(tw!("text-sm font-semibold text-zinc-950")))
                .on_press(Msg::ToggleVaultLock)
                .tw(tw!("px-4 py-2 bg-emerald-400 hover:bg-emerald-300 active:bg-emerald-500 rounded-lg cursor-pointer"))
        } else {
            button(text("Unlock").tw(tw!("text-sm font-semibold text-zinc-950")))
                .on_press(Msg::ToggleVaultLock)
                .tw(tw!("px-4 py-2 bg-amber-400 hover:bg-amber-300 active:bg-amber-500 rounded-lg cursor-pointer"))
        };

        let card_cls = if self.unlocked {
            tw!("w-[400px] p-5 bg-zinc-900 border border-emerald-500/40 rounded-2xl shadow-xl")
        } else {
            tw!("w-[400px] p-5 bg-zinc-900 border border-zinc-800 rounded-2xl shadow-xl")
        };

        box_tw(
            container(row_tw(
                [
                    col_tw(
                        [
                            text("Vault").tw(tw!("text-base font-bold text-white")),
                            status_row,
                        ],
                        tw!("gap-0.5"),
                    ),
                    action_btn,
                ],
                tw!("w-full items-center justify-between gap-3"),
            ))
            .tw(card_cls),
            tw!("w-full h-full p-6 bg-[#12111a] flex items-center justify-center"),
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
            input_val: String::from("violet-500"),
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
                            .tw(tw!("flex-1 px-3 py-2 bg-[#12111a] border border-white/15 focus:border-violet-400 rounded-lg text-xs text-white cursor-text")),
                        button(text(count_label).tw(tw!("text-xs font-semibold text-white")))
                            .on_press(Msg::IncrementClicks)
                            .tw(tw!("px-3.5 py-2 bg-violet-600 hover:bg-violet-500 active:bg-violet-700 rounded-lg cursor-pointer")),
                    ],
                    tw!("w-full gap-2.5 items-center"),
                ),
                row_tw(
                    [
                        checkbox("Enable frosted glass", self.checked)
                            .on_toggle(Msg::ToggleNativeCheck)
                            .tw(tw!("accent-violet-500 text-xs text-zinc-200 cursor-pointer")),
                        text(if self.checked { "active" } else { "paused" }).tw(
                            if self.checked {
                                tw!("font-mono text-[11px] text-emerald-300")
                            } else {
                                tw!("font-mono text-[11px] text-zinc-400")
                            },
                        ),
                    ],
                    tw!("w-full items-center justify-between"),
                ),
            ],
            tw!("w-[440px] p-4 gap-3.5 bg-[#1a1825] border border-white/10 rounded-2xl shadow-xl"),
        );

        box_tw(
            card,
            tw!("w-full h-full p-4 bg-[#12111a] flex items-center justify-center"),
        )
    }
}
