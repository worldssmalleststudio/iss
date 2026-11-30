//! Equivalent card built with the typed Rust builder prelude (`iss::typed::*`)
//! for full rust-analyzer autocomplete without class strings.

use iced::{Element, Task};
use iss::typed::*;

fn main() -> iced::Result {
    iced::application("ISS Typed Builders", App::update, App::view)
        .window_size((560.0, 360.0))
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
        let vp = IssViewport::with_theme(560.0, self.dark_mode);

        let title_style = IssStyle::new()
            .text_base()
            .font_bold()
            .text_color(palette::ZINC_900)
            .dark(|s| s.text_color(palette::WHITE));

        let subtitle_style = IssStyle::new()
            .text_sm()
            .text_color(palette::ZINC_600)
            .dark(|s| s.text_color(palette::ZINC_400));

        let toggle_style = IssStyle::new()
            .px(3)
            .py(1.5)
            .bg(palette::ZINC_200)
            .dark(|s| s.bg(palette::ZINC_800))
            .hover(|s| s.bg(palette::ZINC_300))
            .dark_hover(|s| s.bg(palette::ZINC_700))
            .rounded_lg();

        let primary_btn = IssStyle::new()
            .px(4)
            .py(2)
            .bg(palette::SKY_500)
            .hover(|s| s.bg(palette::SKY_400))
            .active(|s| s.bg(palette::SKY_600))
            .rounded_lg()
            .shadow_sm();

        let card_style = IssStyle::new()
            .w_full()
            .max_w_md()
            .p(4)
            .sm(|s| s.p(6))
            .gap(4)
            .bg(palette::WHITE)
            .dark(|s| s.bg(palette::ZINC_900))
            .border()
            .border_color(palette::ZINC_200)
            .dark(|s| s.border_color(palette::ZINC_800))
            .rounded_2xl()
            .shadow_lg();

        let canvas_style = IssStyle::new()
            .w_full()
            .h_full()
            .p(6)
            .items_center()
            .justify_center()
            .bg(palette::ZINC_100)
            .dark(|s| s.bg(palette::ZINC_950));

        let header = row_tw(
            [
                text_tw("Typed Builders", vp.resolve(&title_style)).into(),
                button_tw(
                    text_tw(
                        if self.dark_mode { "Light" } else { "Dark" },
                        vp.resolve(&subtitle_style),
                    ),
                    vp.resolve(&toggle_style),
                )
                .on_press(Message::ToggleTheme)
                .into(),
            ],
            IssStyle::new().w_full().items_center().justify_between(),
        );

        let counter_label = format!("Clicks: {}", self.count);
        let card = col_tw(
            [
                header,
                text_tw(counter_label, vp.resolve(&subtitle_style)).into(),
                button_tw(
                    text_tw(
                        "Increment",
                        IssStyle::new()
                            .text_sm()
                            .font_semibold()
                            .text_color(palette::WHITE),
                    ),
                    primary_btn,
                )
                .on_press(Message::Increment)
                .into(),
            ],
            vp.resolve(&card_style),
        );

        col_tw([card], vp.resolve(&canvas_style))
    }
}
