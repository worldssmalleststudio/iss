//! Equivalent card built with the typed Rust builder prelude (`iss::typed::*`),
//! native Iced `.tw(...)`, `group-hover:`, `@container`, and `IssTheme` tokens
//! for full rust-analyzer autocomplete without class strings.

use std::sync::Arc;

use iced::widget::{button, container, text};
use iced::{Element, Task};
use iss::typed::*;

fn main() -> iced::Result {
    iced::application(App::default, App::update, App::view)
        .title("ISS Typed Builders")
        .window_size((600.0, 380.0))
        .run()
}

#[derive(Default)]
struct App {
    dark_mode: bool,
    count: u32,
}

#[derive(Debug, Clone, Copy)]
enum Message {
    ToggleTheme,
    Increment,
}

impl App {
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ToggleTheme => self.dark_mode = !self.dark_mode,
            Message::Increment => self.count += 1,
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let tokens = Arc::new(
            IssTheme::new()
                .color(
                    "surface",
                    if self.dark_mode {
                        palette::ZINC_900
                    } else {
                        palette::WHITE
                    },
                )
                .color(
                    "border",
                    if self.dark_mode {
                        palette::ZINC_800
                    } else {
                        palette::ZINC_200
                    },
                )
                .color(
                    "fg",
                    if self.dark_mode {
                        palette::ZINC_100
                    } else {
                        palette::ZINC_900
                    },
                )
                .color("primary", palette::SKY_500)
                .spacing("card", 20.0)
                .radius("card", 16.0),
        );

        let vp = IssViewport::with_theme(600.0, self.dark_mode);

        let title_style = style()
            .text_base()
            .font_bold()
            .text_color_var("--color-fg")
            .group_hover(|s| s.text_color_var("--color-primary"));

        let subtitle_style = style()
            .text_sm()
            .text_color(palette::ZINC_600)
            .dark(|s| s.text_color(palette::ZINC_400));

        let toggle_style = style()
            .px(3)
            .py(1.5)
            .bg(palette::ZINC_200)
            .dark(|s| s.bg(palette::ZINC_800))
            .hover(|s| s.bg(palette::ZINC_300))
            .dark_hover(|s| s.bg(palette::ZINC_700))
            .rounded_lg();

        let primary_btn = style()
            .px(4)
            .py(2)
            .bg_var("--color-primary")
            .hover(|s| s.bg_var_alpha("--color-primary", 0.85))
            .rounded_lg()
            .shadow_sm();

        let card_style = style()
            .container_query()
            .group()
            .w_full()
            .max_w_md()
            .p_var("--spacing-card")
            .gap(4)
            .bg_var("--color-surface")
            .border()
            .border_color_var("--color-border")
            .rounded_var("--radius-card")
            .shadow_lg();

        let canvas_style = style()
            .w_full()
            .h_full()
            .p(6)
            .items_center()
            .justify_center()
            .bg(palette::ZINC_100)
            .dark(|s| s.bg(palette::ZINC_950));

        let header = row_tw(
            [
                text("Typed Builders").tw(title_style),
                button(
                    text(if self.dark_mode { "Light" } else { "Dark" })
                        .tw(vp.resolve(&subtitle_style)),
                )
                .on_press(Message::ToggleTheme)
                .tw(vp.resolve(&toggle_style)),
            ],
            style().w_full().items_center().justify_between(),
        );

        let counter_label = format!("Clicks: {}", self.count);
        let body = flex_tw(
            [
                container(text(counter_label).tw(vp.resolve(&subtitle_style))).tw(style()
                    .flex_1()
                    .p(3)
                    .rounded_xl()
                    .bg_var_alpha("--color-primary", 0.12)
                    .border()
                    .border_color_var("--color-border")),
                button(
                    text("Increment").tw(style()
                        .text_sm()
                        .font_semibold()
                        .text_color(palette::WHITE)),
                )
                .on_press(Message::Increment)
                .tw(primary_btn),
            ],
            style()
                .w_full()
                .flex_col()
                .cq_sm(|s| s.flex_row())
                .gap(3)
                .items_start()
                .cq_sm(|s| s.items_center()),
        );

        let card = col_tw([header, body], card_style);

        theme_provider(tokens, col_tw([card], vp.resolve(&canvas_style)))
    }
}
