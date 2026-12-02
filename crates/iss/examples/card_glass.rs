//! Frosted glass card example demonstrating native Iced `.tw(tw!("..."))`,
//! `group-hover:`, `@container` queries, scoped `dark_scope`, and live `IssTheme`
//! `@theme` tokens via `theme_provider`.

use std::sync::Arc;

use iced::widget::{button, container, text};
use iced::{Element, Task};
use iss::{
    col_tw, flex_tw, row_tw, theme, theme_provider, tw, IssColor, IssTheme, IssViewport, TwExt,
};

fn main() -> iced::Result {
    iced::application(App::default, App::update, App::view)
        .title("ISS Glass Card")
        .window_size((600.0, 380.0))
        .run()
}

#[derive(Default)]
struct App {
    dark_mode: bool,
    amber_theme: bool,
    unlocked: bool,
}

#[derive(Debug, Clone, Copy)]
enum Message {
    SwitchThemeMode,
    CyclePalette,
    ToggleLock,
}

impl App {
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SwitchThemeMode => self.dark_mode = !self.dark_mode,
            Message::CyclePalette => self.amber_theme = !self.amber_theme,
            Message::ToggleLock => self.unlocked = !self.unlocked,
        }
        Task::none()
    }

    fn active_theme(&self) -> Arc<IssTheme> {
        if self.amber_theme {
            Arc::new(theme!(
                r#"@theme {
                    --color-surface: #1c1917;
                    --color-primary: #f59e0b;
                    --color-fg: #fef3c7;
                    --color-border: #78350f;
                    --spacing-card: 20px;
                    --radius-card: 16px;
                }"#
            ))
        } else {
            Arc::new(theme! {
                color "surface" => IssColor::hex(0x0F172A),
                color "primary" => IssColor::hex(0x38BDF8),
                color "fg" => IssColor::hex(0xF8FAFC),
                color "border" => IssColor::hex(0x1E3A5F),
                spacing "card" => 20.0,
                radius "card" => 16.0,
            })
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let vp = IssViewport::with_theme(600.0, self.dark_mode);
        let status_label = if self.unlocked { "Unlocked" } else { "Locked" };
        let dark_label = if self.dark_mode { "Light" } else { "Dark" };
        let palette_label = if self.amber_theme { "Cobalt" } else { "Amber" };

        let header = row_tw(
            [
                col_tw(
                    [
                        text("Vault Session").tw(tw!(
                            "text-base font-bold text-(--color-fg) group-hover:text-(--color-primary)"
                        )),
                        text(status_label).tw(tw!("text-xs font-medium text-zinc-400")),
                    ],
                    tw!("gap-1"),
                ),
                row_tw(
                    [
                        button(text(palette_label).tw(tw!("text-xs font-semibold text-(--color-fg)")))
                            .on_press(Message::CyclePalette)
                            .tw(tw!(
                                "px-3 py-1.5 bg-(--color-primary)/20 hover:bg-(--color-primary)/35 \
                                 border border-(--color-border) rounded-lg"
                            )),
                        button(
                            text(dark_label).tw(vp.tw(tw!(
                                "text-xs font-semibold text-zinc-800 dark:text-zinc-100"
                            ))),
                        )
                        .on_press(Message::SwitchThemeMode)
                        .tw(vp.tw(tw!(
                            "px-3 py-1.5 bg-zinc-200/80 dark:bg-zinc-800/80 \
                             hover:bg-zinc-300 dark:hover:bg-zinc-700 rounded-lg"
                        ))),
                    ],
                    tw!("gap-2 items-center"),
                ),
            ],
            tw!("w-full items-center justify-between gap-3"),
        );

        let body = flex_tw(
            [
                container(
                    text("Live @theme tokens swap instantly via theme_provider without re-parsing classes.")
                        .tw(tw!("text-sm leading-relaxed text-(--color-fg)")),
                )
                .tw(tw!(
                    "flex-1 p-3 rounded-xl bg-(--color-primary)/15 border border-(--color-border)"
                )),
                button(
                    text(if self.unlocked { "Lock vault" } else { "Unlock vault" })
                        .tw(tw!("text-sm font-semibold text-zinc-950")),
                )
                .on_press(Message::ToggleLock)
                .tw(tw!(
                    "px-4 py-2 bg-(--color-primary) hover:bg-(--color-primary)/85 \
                     rounded-lg shadow-sm"
                )),
            ],
            tw!("w-full flex-col @sm:flex-row items-start @sm:items-center gap-3"),
        );

        let card = col_tw(
            [header, body],
            tw!(
                "@container group w-full max-w-lg p-(--spacing-card) gap-4 \
                 rounded-(--radius-card) bg-(--color-surface) backdrop-blur-md \
                 border border-(--color-border) shadow-lg"
            ),
        );

        theme_provider(
            self.active_theme(),
            col_tw(
                [card],
                vp.tw(tw!(
                    "w-full h-full p-6 items-center justify-center \
                     bg-linear-to-br from-sky-100 via-zinc-100 to-amber-100 \
                     dark:from-zinc-950 dark:via-zinc-900 dark:to-slate-950"
                )),
            ),
        )
    }
}
