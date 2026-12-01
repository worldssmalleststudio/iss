//! Core Concepts live interactive Rust Iced + ISS demos styled with Royal Orchid Dusk:
//! - Hover, Focus & States (`hover:`, `active:`, `focus:`, `group-hover:`, `disabled:`)
//! - Dark Mode (`Toggle dark_scope` switching scoped `dark:` tokens live)
//! - Theme Variables (live `Orchid` / `Rose` / `Indigo` swatches mutating `IssTheme`)

use std::sync::Arc;

use iced::widget::{button, text, Space};
use iss::{box_tw, col_tw, dark_scope, light_scope, row_tw, theme_provider, tw, IssColor, IssNodeState, IssTheme, TwExt};

use super::{Msg, UiElement};

#[derive(Default)]
pub struct StatesDemo {
    pub clicks: u32,
    pub focused: bool,
}

impl StatesDemo {
    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::StatePrimaryClick => self.clicks += 1,
            Msg::ToggleFocusDemo => self.focused = !self.focused,
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let deploy_lbl = if self.clicks == 0 {
            String::from("Deploy")
        } else {
            format!("Deployed ({})", self.clicks)
        };

        let hover_btn = button(text(deploy_lbl).tw(tw!("w-full text-center text-xs font-semibold text-white")))
            .on_press(Msg::StatePrimaryClick)
            .tw(tw!("w-32 py-2 rounded-xl bg-violet-600 hover:bg-violet-500 active:scale-95 active:bg-violet-700 border border-violet-400/35 shadow-md flex items-center justify-center cursor-pointer"));

        let focus_state = if self.focused {
            IssNodeState::new().focused()
        } else {
            IssNodeState::new()
        };
        let focus_btn = button(
            text(if self.focused { "Focused" } else { "Focus Me" })
                .tw(tw!("w-full text-center text-xs font-semibold text-[#f2f0f7]")),
        )
        .on_press(Msg::ToggleFocusDemo)
        .tw_state(
            tw!("w-32 py-2 rounded-xl bg-[#221f33] hover:bg-[#2c2742] border border-white/10 focus:outline-2 focus:outline-fuchsia-300 focus:outline-offset-2 flex items-center justify-center cursor-pointer"),
            focus_state,
        );

        let disabled_btn = button(text("Disabled").tw(tw!("w-full text-center text-xs font-medium text-[#7e7894]")))
            .tw(tw!("w-32 py-2 rounded-xl bg-[#181622] border border-white/6 opacity-60 flex items-center justify-center cursor-not-allowed"));

        let group_card = col_tw(
            [
                text("Group Card").tw(tw!("text-xs font-semibold text-[#f2f0f7] group-hover:text-[#f5d0fe]")),
                text("Hover anywhere here").tw(tw!("text-[11px] text-[#a5a0b8] group-hover:text-[#f2f0f7]")),
            ],
            tw!("group px-3.5 py-2 rounded-xl bg-[#221f33] hover:bg-violet-600/25 border border-white/8 hover:border-violet-400/40 gap-0.5 cursor-pointer"),
        );

        let card = col_tw(
            [
                row_tw([hover_btn, focus_btn, disabled_btn], tw!("gap-2.5 items-center")),
                row_tw(
                    [
                        group_card,
                        text("hover: · active: · focus: · group-hover:")
                            .tw(tw!("font-mono text-[10px] text-[#c4b5fd]")),
                    ],
                    tw!("w-full items-center justify-between gap-2"),
                ),
            ],
            tw!("w-[468px] p-4 gap-3 bg-[#1a1826] border border-white/8 rounded-2xl shadow-2xl"),
        );

        box_tw(
            card,
            tw!("w-full h-full p-3 bg-radial-[at_18%_10%] from-[#23163d] via-[#14111e] to-[#111018] flex items-center justify-center"),
        )
    }
}

pub struct DarkModeDemo {
    pub is_dark: bool,
}

impl Default for DarkModeDemo {
    fn default() -> Self {
        Self { is_dark: true }
    }
}

impl DarkModeDemo {
    pub fn update(&mut self, msg: Msg) {
        if matches!(msg, Msg::ToggleDarkScope) {
            self.is_dark = !self.is_dark;
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let scoped_card = col_tw(
            [
                row_tw(
                    [
                        col_tw(
                            [
                                text("Scoped Theme Island").tw(tw!("text-sm font-semibold text-zinc-900 dark:text-[#f2f0f7]")),
                                text(if self.is_dark { "dark_scope active" } else { "light_scope active" })
                                    .tw(tw!("font-mono text-[11px] text-violet-700 dark:text-[#c4b5fd]")),
                            ],
                            tw!("gap-0.5"),
                        ),
                        button(
                            text(if self.is_dark { "Switch to Light" } else { "Switch to Dark" })
                                .tw(tw!("text-xs font-semibold text-white")),
                        )
                        .on_press(Msg::ToggleDarkScope)
                        .tw(tw!("px-3.5 py-2 rounded-xl bg-violet-600 hover:bg-violet-500 active:scale-95 cursor-pointer")),
                    ],
                    tw!("w-full items-center justify-between gap-3"),
                ),
                text("Same classes: bg-white dark:bg-[#1a1826] text-zinc-900 dark:text-[#f2f0f7]")
                    .tw(tw!("font-mono text-[10px] text-zinc-600 dark:text-[#a5a0b8]")),
            ],
            tw!("w-[444px] p-4 gap-2.5 rounded-2xl bg-white dark:bg-[#1a1826] border border-zinc-200 dark:border-white/10 shadow-2xl"),
        );

        let wrapped = if self.is_dark {
            dark_scope(scoped_card)
        } else {
            light_scope(scoped_card)
        };

        box_tw(
            wrapped,
            tw!("w-full h-full p-4 bg-radial-[at_18%_10%] from-[#23163d] via-[#14111e] to-[#111018] flex items-center justify-center"),
        )
    }
}

#[derive(Default)]
pub struct ThemeVarsDemo {
    pub swatch: usize,
}

impl ThemeVarsDemo {
    pub fn update(&mut self, msg: Msg) {
        if let Msg::SetThemeSwatch(idx) = msg {
            self.swatch = idx % 3;
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let (brand, orchid, surface, name) = match self.swatch {
            1 => (0xc026d3, 0xf5d0fe, 0x221629, "Fuchsia"),
            2 => (0x6366f1, 0xc7d2fe, 0x17182c, "Indigo"),
            _ => (0x7c3aed, 0xf5d0fe, 0x1a1826, "Orchid"),
        };

        let active_theme = Arc::new(
            IssTheme::new()
                .color("brand", IssColor::from_hex_u32(brand))
                .color("orchid", IssColor::from_hex_u32(orchid))
                .color("surface", IssColor::from_hex_u32(surface))
                .radius("card", 16.0),
        );

        let swatch_btn = |idx: usize, label: &'static str, active: bool| {
            let cls = if active {
                tw!("px-3 py-1.5 rounded-lg bg-(--color-brand) text-white border border-white/25 cursor-pointer")
            } else {
                tw!("px-3 py-1.5 rounded-lg bg-white/8 hover:bg-white/15 text-[#c4b5fd] border border-white/8 cursor-pointer")
            };
            button(text(label).tw(tw!("text-xs font-semibold text-white")))
                .on_press(Msg::SetThemeSwatch(idx))
                .tw(cls)
        };

        let inner = row_tw(
            [
                row_tw(
                    [
                        box_tw(
                            Space::new(0, 0),
                            tw!("w-10 h-10 rounded-(--radius-card) bg-(--color-brand) shadow-md border border-white/15"),
                        ),
                        col_tw(
                            [
                                text(format!("@theme: {name}")).tw(tw!("text-sm font-semibold text-[#f2f0f7]")),
                                text("--color-brand · --color-orchid")
                                    .tw(tw!("font-mono text-[10px] text-(--color-orchid)")),
                            ],
                            tw!("gap-0.5"),
                        ),
                    ],
                    tw!("gap-3 items-center"),
                ),
                row_tw(
                    [
                        swatch_btn(0, "Orchid", self.swatch == 0),
                        swatch_btn(1, "Fuchsia", self.swatch == 1),
                        swatch_btn(2, "Indigo", self.swatch == 2),
                    ],
                    tw!("gap-1.5 items-center"),
                ),
            ],
            tw!("w-[476px] p-4 gap-3 bg-(--color-surface) border border-white/10 rounded-(--radius-card) shadow-2xl items-center justify-between"),
        );

        box_tw(
            theme_provider(active_theme, inner),
            tw!("w-full h-full p-3 bg-radial-[at_18%_10%] from-[#23163d] via-[#14111e] to-[#111018] flex items-center justify-center"),
        )
    }
}
