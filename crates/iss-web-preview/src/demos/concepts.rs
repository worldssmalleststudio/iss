//! Core Concepts live interactive Rust Iced + ISS demos styled with Matte Carbon + Vermilion:
//! - Hover, Focus & States (`hover:`, `active:`, `focus:`, `group-hover:`, `disabled:`)
//! - Dark Mode (`Toggle dark_scope` switching scoped `dark:` tokens live)
//! - Theme Variables (live `Vermilion` / `Sky` / `Amber` swatches mutating `IssTheme`)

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
            .tw(tw!("w-32 py-2 rounded-xl bg-orange-600 hover:bg-orange-500 active:scale-95 active:bg-orange-700 border border-orange-400/35 shadow-md flex items-center justify-center cursor-pointer"));

        let focus_state = if self.focused {
            IssNodeState::new().focused()
        } else {
            IssNodeState::new()
        };
        let focus_btn = button(
            text(if self.focused { "Focused" } else { "Focus Me" })
                .tw(tw!("w-full text-center text-xs font-semibold text-[#f4f4f5]")),
        )
        .on_press(Msg::ToggleFocusDemo)
        .tw_state(
            tw!("w-32 py-2 rounded-xl bg-[#1c1c1f] hover:bg-[#252529] border border-white/10 focus:outline-2 focus:outline-orange-400 focus:outline-offset-2 flex items-center justify-center cursor-pointer"),
            focus_state,
        );

        let disabled_btn = button(text("Disabled").tw(tw!("w-full text-center text-xs font-medium text-[#71717a]")))
            .tw(tw!("w-32 py-2 rounded-xl bg-[#141416] border border-white/6 opacity-60 flex items-center justify-center cursor-not-allowed"));

        let group_card = col_tw(
            [
                text("Group Card").tw(tw!("text-xs font-semibold text-[#f4f4f5] group-hover:text-orange-300")),
                text("Hover anywhere here").tw(tw!("text-[11px] text-[#a1a1aa] group-hover:text-[#f4f4f5]")),
            ],
            tw!("group px-3.5 py-2 rounded-xl bg-[#1c1c1f] hover:bg-orange-600/20 border border-white/8 hover:border-orange-400/40 gap-0.5 cursor-pointer"),
        );

        let card = col_tw(
            [
                row_tw([hover_btn, focus_btn, disabled_btn], tw!("gap-2.5 items-center")),
                row_tw(
                    [
                        group_card,
                        text("hover: · active: · focus: · group-hover:")
                            .tw(tw!("text-[10.5px] font-medium text-orange-300")),
                    ],
                    tw!("w-full items-center justify-between gap-2"),
                ),
            ],
            tw!("w-[468px] p-4 gap-3 bg-[#151517] border border-white/8 rounded-2xl shadow-md"),
        );

        box_tw(
            card,
            tw!("w-full h-full p-3 bg-[#111113] flex items-center justify-center"),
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
                                text("Scoped Theme Island").tw(tw!("text-sm font-semibold text-[#171614] dark:text-[#f4f4f5]")),
                                text(if self.is_dark { "dark_scope active" } else { "light_scope active" })
                                    .tw(tw!("text-[11px] font-medium text-orange-700 dark:text-orange-300")),
                            ],
                            tw!("gap-0.5"),
                        ),
                        button(
                            text(if self.is_dark { "Switch to Light" } else { "Switch to Dark" })
                                .tw(tw!("text-xs font-semibold text-white")),
                        )
                        .on_press(Msg::ToggleDarkScope)
                        .tw(tw!("px-3.5 py-2 rounded-xl bg-orange-600 hover:bg-orange-500 active:scale-95 cursor-pointer")),
                    ],
                    tw!("w-full items-center justify-between gap-3"),
                ),
                text("Same classes: bg-white dark:bg-[#151517] text-[#171614] dark:text-[#f4f4f5]")
                    .tw(tw!("font-mono text-[10px] text-[#6e6a63] dark:text-[#a1a1aa]")),
            ],
            tw!("w-[444px] p-4 gap-2.5 rounded-2xl bg-white dark:bg-[#151517] border border-zinc-200 dark:border-white/10 shadow-md"),
        );

        let wrapped = if self.is_dark {
            dark_scope(scoped_card)
        } else {
            light_scope(scoped_card)
        };

        box_tw(
            wrapped,
            tw!("w-full h-full p-4 bg-[#111113] flex items-center justify-center"),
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
        let (brand, highlight, surface, name) = match self.swatch {
            1 => (0x0284c7, 0x7dd3fc, 0x13181e, "Sky"),
            2 => (0xd97706, 0xfde68a, 0x1b1712, "Amber"),
            _ => (0xea580c, 0xfdba74, 0x151517, "Vermilion"),
        };

        let active_theme = Arc::new(
            IssTheme::new()
                .color("brand", IssColor::from_hex_u32(brand))
                .color("highlight", IssColor::from_hex_u32(highlight))
                .color("surface", IssColor::from_hex_u32(surface))
                .radius("card", 16.0),
        );

        let swatch_btn = |idx: usize, label: &'static str, active: bool| {
            let cls = if active {
                tw!("px-3 py-1.5 rounded-lg bg-(--color-brand) text-white border border-white/25 cursor-pointer")
            } else {
                tw!("px-3 py-1.5 rounded-lg bg-white/8 hover:bg-white/15 text-[#a1a1aa] border border-white/8 cursor-pointer")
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
                            Space::new(),
                            tw!("w-10 h-10 rounded-(--radius-card) bg-(--color-brand) shadow-md border border-white/15"),
                        ),
                        col_tw(
                            [
                                text(format!("@theme: {name}")).tw(tw!("text-sm font-semibold text-[#f4f4f5]")),
                                text("--color-brand · --color-highlight")
                                    .tw(tw!("font-mono text-[10px] text-(--color-highlight)")),
                            ],
                            tw!("gap-0.5"),
                        ),
                    ],
                    tw!("gap-3 items-center"),
                ),
                row_tw(
                    [
                        swatch_btn(0, "Vermilion", self.swatch == 0),
                        swatch_btn(1, "Sky", self.swatch == 1),
                        swatch_btn(2, "Amber", self.swatch == 2),
                    ],
                    tw!("gap-1.5 items-center"),
                ),
            ],
            tw!("w-[476px] p-4 gap-3 bg-(--color-surface) border border-white/10 rounded-(--radius-card) shadow-md items-center justify-between"),
        );

        box_tw(
            theme_provider(active_theme, inner),
            tw!("w-full h-full p-3 bg-[#111113] flex items-center justify-center"),
        )
    }
}
