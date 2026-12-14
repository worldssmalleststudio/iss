//! Live interactive Guide demos styled with the Kibby & WSS Studio Surface system:
//! - Getting Started (`vault-card`): Vault / Unlock toggle card (`680x224`)
//! - Native `.tw()` Ergonomics (`guide-native-tw`): live native input, button, checkbox (`680x236`)

use iced::widget::{button, checkbox, container, text, text_input};
use iss::{box_tw, col_tw, row_tw, svg_tw, tw, SvgLineCap, SvgLineJoin, SvgScene, TwExt};

use super::{wrap_docs_look, LandingLook, Msg, UiElement};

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
    pub look: LandingLook,
}

impl VaultState {
    pub fn update(&mut self, msg: Msg) {
        if matches!(msg, Msg::ToggleVaultLock) {
            self.unlocked = !self.unlocked;
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let status_row: UiElement<'_> = if self.unlocked {
            text("Unlocked / 48 items")
                .tw(tw!("text-xs font-medium text-(--color-warm) tabular-nums"))
        } else {
            text("Locked / 48 items")
                .tw(tw!("text-xs text-(--color-ink-2) tabular-nums"))
        };

        let action_btn = if self.unlocked {
            button(text("Lock").tw(tw!("text-sm font-semibold text-(--color-ink)")))
                .on_press(Msg::ToggleVaultLock)
                .tw(tw!(
                    "px-5 py-2.5 bg-(--color-subtle) hover:bg-(--color-surface) active:scale-95 border border-(--color-warm)/40 rounded-xl cursor-pointer"
                ))
        } else {
            button(text("Unlock").tw(tw!("text-sm font-semibold text-(--color-on-accent)")))
                .on_press(Msg::ToggleVaultLock)
                .tw(tw!(
                    "px-5 py-2.5 bg-(--color-accent) hover:opacity-90 active:scale-95 rounded-xl shadow-md cursor-pointer"
                ))
        };

        let card_cls = if self.unlocked {
            tw!("w-[460px] p-5 bg-(--color-card) border border-(--color-warm)/40 rounded-2xl shadow-lg")
        } else {
            tw!("w-[460px] p-5 bg-(--color-card) border border-(--color-line)/10 rounded-2xl shadow-lg")
        };

        let emblem = if self.unlocked {
            box_tw(
                svg_tw(
                    icon_unlock(),
                    tw!("w-5 h-5 fill-none stroke-(--color-warm) stroke-[1.8]"),
                ),
                tw!("w-11 h-11 rounded-xl bg-(--color-warm)/14 border border-(--color-warm)/35 flex items-center justify-center"),
            )
        } else {
            box_tw(
                svg_tw(
                    icon_lock(),
                    tw!("w-5 h-5 fill-none stroke-(--color-accent-hi) stroke-[1.8]"),
                ),
                tw!("w-11 h-11 rounded-xl bg-(--color-accent)/12 border border-(--color-accent)/28 flex items-center justify-center"),
            )
        };

        let root = box_tw(
            container(row_tw(
                [
                    row_tw(
                        [
                            emblem,
                            col_tw(
                                [
                                    text("Vault").tw(tw!(
                                        "text-[15px] font-semibold text-(--color-ink)"
                                    )),
                                    status_row,
                                ],
                                tw!("gap-1"),
                            ),
                        ],
                        tw!("items-center gap-3.5"),
                    ),
                    action_btn,
                ],
                tw!("w-full items-center justify-between gap-4"),
            ))
            .tw(card_cls),
            tw!("w-full h-full p-6 bg-(--color-stage) flex items-center justify-center"),
        );

        wrap_docs_look(self.look, root)
    }
}

pub struct NativeTwState {
    pub clicks: u32,
    pub checked: bool,
    pub input_val: String,
    pub look: LandingLook,
}

impl Default for NativeTwState {
    fn default() -> Self {
        Self {
            clicks: 0,
            checked: true,
            input_val: String::from("sky-600"),
            look: LandingLook::default(),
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

        let check_cls = match self.look {
            LandingLook::Carbon => tw!("accent-amber-400 text-xs text-(--color-ink) cursor-pointer"),
            LandingLook::Swiss => tw!("accent-red-600 text-xs text-(--color-ink) cursor-pointer"),
            LandingLook::Paper => tw!("accent-amber-700 text-xs text-(--color-ink) cursor-pointer"),
            LandingLook::Daylight | LandingLook::Midnight => {
                tw!("accent-sky-600 text-xs text-(--color-ink) cursor-pointer")
            }
        };

        let status_pill = if self.checked {
            box_tw(
                text("active").tw(tw!("font-mono text-[11px] font-semibold text-(--color-accent-hi)")),
                tw!("px-2.5 py-1 rounded-lg bg-(--color-accent)/12 border border-(--color-accent)/28"),
            )
        } else {
            box_tw(
                text("paused").tw(tw!("font-mono text-[11px] font-medium text-(--color-mono)")),
                tw!("px-2.5 py-1 rounded-lg bg-(--color-subtle) border border-(--color-line)/10"),
            )
        };

        let card = col_tw(
            [
                row_tw(
                    [
                        text_input("Type a token...", &self.input_val)
                            .on_input(Msg::UpdateNativeInput)
                            .tw(tw!(
                                "flex-1 px-3.5 py-2.5 bg-(--color-surface) border border-(--color-line)/12 focus:border-(--color-accent-hi) rounded-xl text-xs font-mono text-(--color-ink) cursor-text"
                            )),
                        button(
                            text(count_label).tw(tw!(
                                "text-xs font-semibold text-(--color-on-accent) tabular-nums"
                            )),
                        )
                        .on_press(Msg::IncrementClicks)
                        .tw(tw!(
                            "px-4 py-2.5 bg-(--color-accent) hover:opacity-90 active:scale-95 rounded-xl shadow-md cursor-pointer"
                        )),
                    ],
                    tw!("w-full gap-3 items-center"),
                ),
                row_tw(
                    [
                        checkbox(self.checked)
                            .label("Enable frosted glass")
                            .on_toggle(Msg::ToggleNativeCheck)
                            .tw(check_cls),
                        status_pill,
                    ],
                    tw!("w-full items-center justify-between pt-1"),
                ),
            ],
            tw!("w-[520px] p-5 gap-4 bg-(--color-card) border border-(--color-line)/10 rounded-2xl shadow-lg"),
        );

        let root = box_tw(
            card,
            tw!("w-full h-full p-5 bg-(--color-stage) flex items-center justify-center"),
        );

        wrap_docs_look(self.look, root)
    }
}
