//! Frosted glass card example using compile-time `tw!()` utilities with responsive
//! breakpoints, dark-mode overrides, and interactive button states.

use iced::{Element, Task};
use iss::{button_tw, col_tw, row_tw, text_tw, tw, IssViewport};

fn main() -> iced::Result {
    iced::application("ISS Glass Card", App::update, App::view)
        .window_size((560.0, 360.0))
        .run()
}

#[derive(Default)]
struct App {
    dark_mode: bool,
    unlocked: bool,
}

#[derive(Debug, Clone, Copy)]
enum Message {
    ToggleTheme,
    ToggleLock,
}

impl App {
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ToggleTheme => self.dark_mode = !self.dark_mode,
            Message::ToggleLock => self.unlocked = !self.unlocked,
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let vp = IssViewport::with_theme(560.0, self.dark_mode);
        let status_label = if self.unlocked { "Unlocked" } else { "Locked" };
        let theme_label = if self.dark_mode { "Light" } else { "Dark" };

        let header = row_tw(
            [
                col_tw(
                    [
                        text_tw(
                            "Vault Session",
                            vp.tw(tw!("text-base font-bold text-zinc-900 dark:text-white")),
                        )
                        .into(),
                        text_tw(
                            status_label,
                            vp.tw(tw!("text-xs font-medium text-zinc-600 dark:text-zinc-400")),
                        )
                        .into(),
                    ],
                    tw!("gap-1"),
                ),
                button_tw(
                    text_tw(
                        theme_label,
                        vp.tw(tw!("text-xs font-semibold text-zinc-800 dark:text-zinc-100")),
                    ),
                    vp.tw(tw!(
                        "px-3 py-1.5 bg-zinc-200/80 dark:bg-zinc-800/80 \
                         hover:bg-zinc-300 dark:hover:bg-zinc-700 rounded-lg"
                    )),
                )
                .on_press(Message::ToggleTheme)
                .into(),
            ],
            tw!("w-full items-center justify-between gap-3"),
        );

        let action = button_tw(
            text_tw(
                if self.unlocked { "Lock vault" } else { "Unlock vault" },
                tw!("text-sm font-semibold text-zinc-950"),
            ),
            tw!(
                "px-4 py-2 bg-amber-400 hover:bg-amber-300 active:bg-amber-500 \
                 rounded-lg shadow-sm"
            ),
        )
        .on_press(Message::ToggleLock);

        let card = col_tw(
            [
                header,
                text_tw(
                    "Compile-time Tailwind v4 classes with backdrop blur and dark-mode tokens.",
                    vp.tw(tw!("text-sm leading-relaxed text-zinc-700 dark:text-zinc-300")),
                )
                .into(),
                action.into(),
            ],
            vp.tw(tw!(
                "w-full max-w-md p-4 sm:p-6 gap-4 rounded-2xl \
                 bg-white/75 dark:bg-zinc-900/75 backdrop-blur-md \
                 border border-zinc-200 dark:border-zinc-800 shadow-lg"
            )),
        );

        col_tw(
            [card],
            vp.tw(tw!(
                "w-full h-full p-6 items-center justify-center \
                 bg-linear-to-br from-sky-100 via-zinc-100 to-amber-100 \
                 dark:from-zinc-950 dark:via-zinc-900 dark:to-slate-950"
            )),
        )
    }
}
