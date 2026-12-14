//! Core Concepts live interactive Rust Iced + ISS demos styled with the Kibby & WSS system:
//! - Hover, Focus & States (`concepts-states`, `680x248`)
//! - Dark Mode (`concepts-dark-mode`, `680x248`)
//! - Theme Variables (`concepts-theme-vars`, `680x224`)

use std::sync::Arc;

use iced::widget::{button, text, Space};
use iss::{
    box_tw, col_tw, dark_scope, light_scope, row_tw, svg_tw, theme_provider, tw, IssColor,
    IssNodeState, IssTheme, SvgLineCap, SvgLineJoin, SvgScene, TwExt,
};

use super::{wrap_docs_look, LandingLook, Msg, UiElement};

fn icon_chevron_right() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.path("M9 6 l6 6 l-6 6")
}

#[derive(Default)]
pub struct StatesDemo {
    pub clicks: u32,
    pub focused: bool,
    pub look: LandingLook,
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

        let hover_btn = button(
            text(deploy_lbl).tw(tw!(
                "w-full text-center text-xs font-semibold text-(--color-on-accent) tabular-nums"
            )),
        )
        .on_press(Msg::StatePrimaryClick)
        .tw(tw!(
            "flex-1 py-2.5 rounded-xl bg-(--color-accent) hover:opacity-90 active:scale-95 shadow-md flex items-center justify-center cursor-pointer"
        ));

        let focus_state = if self.focused {
            IssNodeState::new().focused()
        } else {
            IssNodeState::new()
        };
        let focus_btn = button(
            text(if self.focused { "Focused" } else { "Focus target" })
                .tw(tw!("w-full text-center text-xs font-semibold text-(--color-ink)")),
        )
        .on_press(Msg::ToggleFocusDemo)
        .tw_state(
            tw!(
                "flex-1 py-2.5 rounded-xl bg-(--color-surface) hover:bg-(--color-subtle) border border-(--color-line)/12 focus:outline-2 focus:outline-sky-500 focus:outline-offset-2 flex items-center justify-center cursor-pointer"
            ),
            focus_state,
        );

        let disabled_btn = button(
            text("Disabled").tw(tw!(
                "w-full text-center text-xs font-medium text-(--color-mono)"
            )),
        )
        .tw(tw!(
            "flex-1 py-2.5 rounded-xl bg-(--color-subtle) border border-(--color-line)/8 opacity-55 flex items-center justify-center cursor-not-allowed"
        ));

        let group_card = row_tw(
            [
                col_tw(
                    [
                        text("Release pipeline").tw(tw!(
                            "text-sm font-semibold text-(--color-ink) group-hover:text-(--color-accent-hi)"
                        )),
                        text("Hover this row to trigger group-hover styling on child text and icon")
                            .tw(tw!("text-xs text-(--color-ink-2)")),
                    ],
                    tw!("flex-1 gap-0.5"),
                ),
                svg_tw(
                    icon_chevron_right(),
                    tw!("w-4 h-4 fill-none stroke-(--color-mono) group-hover:stroke-(--color-warm) stroke-[2]"),
                ),
            ],
            tw!(
                "group w-full px-4 py-3 rounded-xl bg-(--color-surface) hover:bg-(--color-accent)/10 border border-(--color-line)/10 hover:border-(--color-accent)/35 items-center justify-between gap-3 cursor-pointer"
            ),
        );

        let card = col_tw(
            [
                row_tw([hover_btn, focus_btn, disabled_btn], tw!("w-full gap-3 items-center")),
                group_card,
            ],
            tw!("w-[560px] p-5 gap-4 bg-(--color-card) border border-(--color-line)/10 rounded-2xl shadow-lg"),
        );

        let root = box_tw(
            card,
            tw!("w-full h-full p-5 bg-(--color-stage) flex items-center justify-center"),
        );

        wrap_docs_look(self.look, root)
    }
}

#[derive(Default)]
pub struct DarkModeDemo {
    pub swapped: bool,
    pub look: LandingLook,
}

impl DarkModeDemo {
    pub fn update(&mut self, msg: Msg) {
        if matches!(msg, Msg::ToggleDarkScope) {
            self.swapped = !self.swapped;
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let make_island = |is_dark_island: bool| -> UiElement<'_> {
            let scope_tag = if is_dark_island {
                "dark_scope"
            } else {
                "light_scope"
            };
            let btn_label = if is_dark_island {
                "Switch to Light"
            } else {
                "Switch to Dark"
            };

            let card = col_tw(
                [
                    row_tw(
                        [
                            col_tw(
                                [
                                    text("Surface Token").tw(tw!(
                                        "text-sm font-semibold text-[#111622] dark:text-[#F0F3F9]"
                                    )),
                                    text(scope_tag).tw(tw!(
                                        "font-mono text-[11px] font-medium text-[#1E78B8] dark:text-[#6CB8EB]"
                                    )),
                                ],
                                tw!("gap-0.5"),
                            ),
                            box_tw(
                                text(if is_dark_island { "Dark" } else { "Light" }).tw(tw!(
                                    "font-mono text-[11px] font-semibold text-[#1E78B8] dark:text-[#6CB8EB]"
                                )),
                                tw!("px-2 py-0.5 rounded-md bg-sky-600/10 dark:bg-sky-400/14 border border-sky-600/25 dark:border-sky-400/30"),
                            ),
                        ],
                        tw!("w-full items-start justify-between gap-2"),
                    ),
                    text("One utility string resolves both themes.").tw(tw!(
                        "text-xs text-[#475166] dark:text-[#9AA5BA]"
                    )),
                    button(
                        text(btn_label).tw(tw!("text-xs font-semibold text-white")),
                    )
                    .on_press(Msg::ToggleDarkScope)
                    .tw(tw!(
                        "px-3.5 py-2 rounded-xl bg-[#1E78B8] dark:bg-[#2580C2] hover:opacity-90 active:scale-95 cursor-pointer"
                    )),
                ],
                tw!(
                    "w-full p-4 gap-3 rounded-xl bg-white dark:bg-[#171B24] border border-[#111622]/10 dark:border-white/10 shadow-md"
                ),
            );

            let framed = box_tw(
                card,
                if is_dark_island {
                    tw!("flex-1 h-full p-3.5 rounded-2xl bg-[#10131A] border border-white/10 flex items-center justify-center")
                } else {
                    tw!("flex-1 h-full p-3.5 rounded-2xl bg-[#E8EEF5] border border-[#111622]/10 flex items-center justify-center")
                },
            );

            if is_dark_island {
                dark_scope(framed)
            } else {
                light_scope(framed)
            }
        };

        let left = make_island(self.swapped);
        let right = make_island(!self.swapped);

        let root = box_tw(
            row_tw([left, right], tw!("w-[600px] h-[196px] gap-4 items-stretch")),
            tw!("w-full h-full p-5 bg-(--color-stage) flex items-center justify-center"),
        );

        wrap_docs_look(self.look, root)
    }
}

#[derive(Default)]
pub struct ThemeVarsDemo {
    pub swatch: usize,
    pub look: LandingLook,
}

impl ThemeVarsDemo {
    pub fn update(&mut self, msg: Msg) {
        if let Msg::SetThemeSwatch(idx) = msg {
            self.swatch = idx % 3;
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let dark = self.look.is_dark();
        let (brand, accent_txt, on_brand, name, hex_str) = match self.swatch {
            1 => {
                if dark {
                    (0xD97706, 0xE5A85C, 0x111622, "Amber", "#E5A85C")
                } else {
                    (0xB4620E, 0xB4620E, 0xFFFFFF, "Amber", "#B4620E")
                }
            }
            2 => {
                if dark {
                    (0xF5E027, 0xF5E027, 0x111113, "Signal", "#F5E027")
                } else {
                    (0xD63A24, 0xD63A24, 0xFFFFFF, "Signal", "#D63A24")
                }
            }
            _ => {
                if dark {
                    (0x2580C2, 0x6CB8EB, 0xFFFFFF, "Cerulean", "#6CB8EB")
                } else {
                    (0x1E78B8, 0x1E78B8, 0xFFFFFF, "Cerulean", "#1E78B8")
                }
            }
        };

        let custom_theme = Arc::new(
            IssTheme::new()
                .color("brand", IssColor::from_hex_u32(brand))
                .color("brand-ink", IssColor::from_hex_u32(accent_txt))
                .color("on-brand", IssColor::from_hex_u32(on_brand))
                .radius("card", 16.0),
        );

        let swatch_btn = |idx: usize, label: &'static str, active: bool| {
            let (cls, txt_cls) = if active {
                (
                    tw!("px-3.5 py-2 rounded-xl bg-(--color-brand) shadow-sm cursor-pointer"),
                    tw!("text-xs font-semibold text-(--color-on-brand)"),
                )
            } else {
                (
                    tw!("px-3.5 py-2 rounded-xl bg-(--color-surface) hover:bg-(--color-subtle) border border-(--color-line)/10 cursor-pointer"),
                    tw!("text-xs font-semibold text-(--color-ink-2)"),
                )
            };
            button(text(label).tw(txt_cls))
                .on_press(Msg::SetThemeSwatch(idx))
                .tw(cls)
        };

        let inner = row_tw(
            [
                row_tw(
                    [
                        box_tw(
                            Space::new(),
                            tw!("w-11 h-11 rounded-(--radius-card) bg-(--color-brand) shadow-md"),
                        ),
                        col_tw(
                            [
                                text(format!("@theme: {name}"))
                                    .tw(tw!("text-[15px] font-semibold text-(--color-ink)")),
                                text(format!("--color-brand: {hex_str}"))
                                    .tw(tw!("font-mono text-[11px] font-medium text-(--color-brand-ink)")),
                            ],
                            tw!("gap-0.5"),
                        ),
                    ],
                    tw!("gap-3.5 items-center"),
                ),
                row_tw(
                    [
                        swatch_btn(0, "Cerulean", self.swatch == 0),
                        swatch_btn(1, "Amber", self.swatch == 1),
                        swatch_btn(2, "Signal", self.swatch == 2),
                    ],
                    tw!("gap-2 items-center"),
                ),
            ],
            tw!("w-[560px] p-5 gap-4 bg-(--color-card) border border-(--color-line)/10 rounded-(--radius-card) shadow-lg items-center justify-between"),
        );

        let root = box_tw(
            theme_provider(custom_theme, inner),
            tw!("w-full h-full p-5 bg-(--color-stage) flex items-center justify-center"),
        );

        wrap_docs_look(self.look, root)
    }
}
