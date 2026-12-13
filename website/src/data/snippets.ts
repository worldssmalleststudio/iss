// Rust shown behind each "Peek Rust" toggle on the landing page.
// Every class string passed to tw! in this file is checked against iss_core::parse_classes
// by website/scripts/verify-landing-snippets.mjs, so the page never shows a class ISS rejects.

export const snippets = {
  mail: `use iced::widget::{button, container, text};
use iss::{col_tw, row_tw, stack_tw, tw, TwExt};

// Wallpaper and window share one isolated stack,
// so backdrop-blur has something to blur.
let desk = stack_tw([wallpaper(), inbox(&state)], tw!("isolate w-full h-full"));

let row = button(row_tw(
    [
        avatar(&mail.from),
        col_tw(
            [
                text(&mail.from).tw(tw!("text-[13px] font-semibold text-slate-900 dark:text-slate-100")),
                text(&mail.subject).tw(tw!("text-[13px] text-slate-600 dark:text-slate-300 truncate")),
            ],
            tw!("gap-0.5 min-w-0 flex-1"),
        ),
        text(&mail.time).tw(tw!("text-xs tabular-nums text-slate-500")),
    ],
    tw!("items-center gap-3"),
))
.on_press(Message::Open(mail.id))
.tw(tw!("w-full px-3 py-2.5 rounded-xl hover:bg-slate-900/5 dark:hover:bg-white/5 cursor-pointer"));

let window = container(row_tw([list, reader], tw!("h-full")))
    .tw(tw!("rounded-[18px] overflow-hidden bg-white/62 dark:bg-[#0f121c]/56 backdrop-blur-xl shadow-xl"));`,

  player: `use iced::widget::{button, container, text};
use iss::{col_tw, row_tw, tw, TwExt};

let cover = container(art)
    .tw(tw!("size-14 rounded-xl bg-linear-to-br from-sky-300 to-blue-600 shadow-md"));

let play = button(play_icon(state.playing))
    .on_press(Message::TogglePlay)
    .tw(tw!("size-10 rounded-full bg-slate-900 dark:bg-white hover:scale-105 active:scale-95 cursor-pointer"));

// The fill width follows the track position from your model.
let track = container(fill)
    .tw(tw!("h-1.5 w-full rounded-full bg-slate-900/10 dark:bg-white/10 overflow-hidden"));

let player = container(col_tw([row_tw([cover, title], tw!("items-center gap-3")), track, play], tw!("gap-3")))
    .tw(tw!("p-4 rounded-[18px] bg-white/62 dark:bg-[#0f121c]/56 backdrop-blur-xl"));`,

  settings: `use iced::widget::{button, text};
use iss::{grid_tw, row_tw, tw, IssNodeState, TwExt};

let tile = |label, icon, on: bool, msg| {
    button(row_tw([icon, text(label).tw(tw!("text-sm font-medium"))], tw!("items-center gap-2.5")))
        .on_press(msg)
        .tw_state(
            tw!("w-full px-3.5 py-3 rounded-2xl bg-slate-900/5 dark:bg-white/5 checked:bg-sky-600 checked:text-white cursor-pointer"),
            if on { IssNodeState::NONE.checked() } else { IssNodeState::NONE },
        )
};

let grid = grid_tw(
    [tile("Wi-Fi", wifi(), s.wifi, Msg::Wifi), tile("Bluetooth", bt(), s.bt, Msg::Bt)],
    tw!("grid-cols-2 gap-2"),
);`,

  palette: `use iced::widget::{button, container, text, text_input};
use iss::{col_tw, row_tw, tw, IssNodeState, TwExt};

let search = text_input("Type a command", &state.query)
    .on_input(Message::Query)
    .tw(tw!("w-full px-4 py-3.5 bg-transparent text-[15px] placeholder:text-slate-400 caret-sky-500"));

let item = |cmd: &Command, active: bool| {
    button(row_tw([cmd.icon(), text(cmd.label), keys(cmd.keys)], tw!("items-center gap-3")))
        .on_press(Message::Run(cmd.id))
        .tw_state(
            tw!("w-full px-3 py-2 rounded-lg text-sm hover:bg-slate-900/5 aria-selected:bg-sky-500/15 cursor-pointer"),
            if active { IssNodeState::NONE.aria_selected() } else { IssNodeState::NONE },
        )
};

let palette = container(col_tw([search, list], tw!("gap-1")))
    .tw(tw!("w-[560px] p-2 rounded-2xl bg-white/72 dark:bg-[#11141d]/70 backdrop-blur-2xl shadow-2xl"));`,

  vault: `use iced::widget::{button, container, text};
use iss::{col_tw, row_tw, tw, TwExt};

let action = button(text(if open { "Lock" } else { "Unlock" }).tw(tw!("text-sm font-semibold")))
    .on_press(Message::ToggleLock)
    .tw(if open {
        tw!("px-4 py-2 rounded-xl bg-slate-900/5 dark:bg-white/10 hover:bg-slate-900/10 cursor-pointer")
    } else {
        tw!("px-4 py-2 rounded-xl bg-slate-900 text-white dark:bg-white dark:text-slate-900 hover:scale-[1.02] active:scale-[0.98] cursor-pointer")
    });

let card = container(row_tw([col_tw([title, status], tw!("gap-0.5")), action], tw!("items-center justify-between gap-4")))
    .tw(tw!("w-full p-5 rounded-2xl bg-white/62 dark:bg-[#0f121c]/56 backdrop-blur-xl shadow-lg"));`,

  slide: `use iced::widget::{button, container};
use iss::{stack_tw, tw, TwExt};

// drag_x comes from your update() as the pointer moves.
let thumb = button(arrow())
    .on_press(Message::Confirm)
    .tw(tw!("size-11 rounded-full bg-white dark:bg-slate-100 shadow-md active:scale-95 cursor-grab"));

let track = container(stack_tw([label, thumb], tw!("items-center")))
    .tw(tw!("h-14 w-full p-1.5 rounded-full bg-slate-900/5 dark:bg-white/5"));`,

  ring: `use iced::widget::{container, text};
use iss::{tw, TwExt};

// A conic gradient with hard stops draws the ring.
let ring = container(container(text("72%").tw(tw!("text-xl font-semibold tabular-nums")))
    .tw(tw!("size-24 rounded-full bg-white dark:bg-slate-900 items-center justify-center")))
    .tw(tw!("size-28 p-2 rounded-full bg-conic from-sky-500 from-72% to-slate-900/10 to-72%"));`,

  stack: `use iced::widget::container;
use iss::{stack_tw, tw, TwExt};

let card = |depth: u8| match depth {
    0 => tw!("absolute inset-x-0 top-0 p-4 rounded-2xl bg-white/80 dark:bg-slate-800/80 backdrop-blur-lg shadow-lg"),
    1 => tw!("absolute inset-x-0 top-0 p-4 rounded-2xl bg-white/60 translate-y-[12px] scale-[0.96] opacity-80"),
    _ => tw!("absolute inset-x-0 top-0 p-4 rounded-2xl bg-white/40 translate-y-[22px] scale-[0.92] opacity-60"),
};

let stack = stack_tw(notes.iter().rev().map(|n| container(n.view()).tw(card(n.depth))), tw!("relative h-40"));`,

  toolbar: `use iced::widget::button;
use iss::{row_tw, tw, TwExt};

let tool = |icon, msg| button(icon)
    .on_press(msg)
    .tw(tw!("size-8 rounded-lg text-white/80 hover:bg-white/15 hover:text-white cursor-pointer"));

let toolbar = row_tw(
    [tool(bold(), Msg::Bold), tool(italic(), Msg::Italic), tool(link(), Msg::Link)],
    tw!("gap-1 p-1 rounded-xl bg-slate-900/90 backdrop-blur-md shadow-xl"),
);`,

  ruler: `use iced::widget::{container, text};
use iss::{row_tw, tw, TwExt};

let tick = |major: bool| container(text(""))
    .tw(if major { tw!("w-px h-5 bg-slate-900 dark:bg-white") } else { tw!("w-px h-3 bg-slate-400") });

let ruler = row_tw((0..=48).map(|i| tick(i % 4 == 0)), tw!("items-end justify-between h-8"));

// The preview card picks up the radius you landed on.
let card = container(body).tw(tw!("p-5 rounded-[18px] bg-white/70 backdrop-blur-xl"));`,

  depth: `use iced::widget::{container, text};
use iss::{stack_tw, tw, TwExt};

let surface = container(text("")).tw(tw!("w-full h-full rounded-2xl bg-white dark:bg-slate-950 border border-slate-200 dark:border-slate-800"));

let glass = container(orb).tw(tw!("w-full h-full rounded-2xl bg-white/5 backdrop-blur-md border border-white/10"));

let content = container(copy).tw(tw!("w-full h-full p-6 text-slate-950 dark:text-slate-50 font-semibold"));

stack_tw([surface, glass, content], tw!("isolate w-[420px] h-64"))`,

  looks: `use iced::widget::container;
use iss::{dark_scope, light_scope, tw, TwExt};

// One class list. The scope decides which half applies.
let card = container(body).tw(tw!(
    "p-5 rounded-2xl bg-white/70 dark:bg-[#111318]/60 text-slate-900 dark:text-slate-100 backdrop-blur-xl shadow-lg"
));

let card = if prefers_dark { dark_scope(card) } else { light_scope(card) };`,
} as const;

export type SnippetId = keyof typeof snippets;
