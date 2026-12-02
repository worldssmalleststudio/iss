//! Hero Showcase live interactive Rust Iced + ISS widgets:
//! - Now Playing (hover/active transport controls, track cycling, live 30fps progress)
//! - Command Bar (hover highlighting, live Toggle Frosted Glass & Switch Theme)
//! - Audio Mixer (real click/drag interactive ISS gradient channel meters)

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::Clipboard;
use iced::advanced::Shell;
use iced::widget::{button, text, Space};
use iced::{event, mouse, Event, Length, Rectangle, Size, Theme};
use iss::{box_tw, col_tw, row_tw, stack_tw, svg_tw, tw, IssStyle, SvgLineCap, SvgLineJoin, SvgScene, SvgShape, TwExt};

use super::{Msg, UiElement};

fn twilight_stage<'a>(foreground: UiElement<'a>, light_stage: bool) -> UiElement<'a> {
    let stage_cls = if light_stage {
        tw!("w-full h-full isolate overflow-hidden bg-linear-to-br from-[#ece5fa] via-[#e2d8f7] to-[#f4e4f7]")
    } else {
        tw!("w-full h-full isolate overflow-hidden bg-linear-to-br from-[#19132b] via-[#131020] to-[#0f0d18]")
    };
    stack_tw(
        [
            box_tw(
                Space::new(0, 0),
                tw!("absolute -top-10 -left-8 w-52 h-52 rounded-full bg-violet-600/55 blur-3xl"),
            ),
            box_tw(
                Space::new(0, 0),
                tw!("absolute -bottom-12 -right-6 w-52 h-52 rounded-full bg-pink-400/40 blur-3xl"),
            ),
            box_tw(
                Space::new(0, 0),
                tw!("absolute top-4 right-10 w-36 h-36 rounded-full bg-sky-200/25 blur-3xl"),
            ),
            box_tw(
                foreground,
                tw!("absolute inset-0 flex items-center justify-center p-6"),
            ),
        ],
        stage_cls,
    )
}

/// Interactive horizontal bar wrapper that lets users click or drag anywhere along
/// an ISS-styled progress or mixer meter to emit normalized `0.0..=1.0` values.
struct ScrubBar<'a> {
    content: UiElement<'a>,
    on_change: Box<dyn Fn(f32) -> Msg + 'a>,
}

impl<'a> ScrubBar<'a> {
    fn new(content: UiElement<'a>, on_change: impl Fn(f32) -> Msg + 'a) -> Self {
        Self {
            content,
            on_change: Box::new(on_change),
        }
    }
}

#[derive(Default)]
struct ScrubState {
    dragging: bool,
}

impl<'a> Widget<Msg, Theme, iced_tiny_skia::Renderer> for ScrubBar<'a> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ScrubState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ScrubState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &iced_tiny_skia::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced_tiny_skia::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced_tiny_skia::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Msg>,
        _viewport: &Rectangle,
    ) -> event::Status {
        let state = tree.state.downcast_mut::<ScrubState>();
        let bounds = layout.bounds();
        let hit_bounds = Rectangle {
            x: bounds.x,
            y: bounds.y - 6.0,
            width: bounds.width,
            height: bounds.height + 12.0,
        };

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_in(hit_bounds) {
                    state.dragging = true;
                    let pct = (pos.x / bounds.width.max(1.0)).clamp(0.0, 1.0);
                    shell.publish((self.on_change)(pct));
                    return event::Status::Captured;
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if state.dragging => {
                let pct = ((position.x - bounds.x) / bounds.width.max(1.0)).clamp(0.0, 1.0);
                shell.publish((self.on_change)(pct));
                return event::Status::Captured;
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Mouse(mouse::Event::CursorLeft)
                if state.dragging =>
            {
                state.dragging = false;
                return event::Status::Captured;
            }
            _ => {}
        }
        event::Status::Ignored
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced_tiny_skia::Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<ScrubState>();
        let bounds = layout.bounds();
        let hit_bounds = Rectangle {
            x: bounds.x,
            y: bounds.y - 6.0,
            width: bounds.width,
            height: bounds.height + 12.0,
        };
        if state.dragging {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(hit_bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }
}

fn scrub_bar<'a>(content: UiElement<'a>, on_change: impl Fn(f32) -> Msg + 'a) -> UiElement<'a> {
    UiElement::new(ScrubBar::new(content, on_change))
}

fn icon_prev() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.shapes
        .push(SvgShape::Polygon(vec![(16.5, 4.5), (5.5, 12.0), (16.5, 19.5)]));
    s
}

fn icon_next() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.shapes
        .push(SvgShape::Polygon(vec![(7.5, 4.5), (18.5, 12.0), (7.5, 19.5)]));
    s
}

fn icon_play() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    // Slightly optically nudged right so the play triangle sits visually centered in a circle.
    s.shapes
        .push(SvgShape::Polygon(vec![(7.0, 3.5), (21.0, 12.0), (7.0, 20.5)]));
    s
}

fn icon_pause() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.shapes.push(SvgShape::Rect {
        x: 5.5,
        y: 3.5,
        w: 4.5,
        h: 17.0,
        rx: 1.4,
        ry: 1.4,
    });
    s.shapes.push(SvgShape::Rect {
        x: 14.0,
        y: 3.5,
        w: 4.5,
        h: 17.0,
        rx: 1.4,
        ry: 1.4,
    });
    s
}

const TRACKS: [(&str, &str, f32); 3] = [
    ("Midnight Drift", "Hyprland Audio - PipeWire", 216.0),
    ("Hyprland Haze", "Wayland Synth - PipeWire", 198.0),
    ("Wayland Nocturne", "Royal Orchid - PipeWire", 244.0),
];

pub struct NowPlayingState {
    pub track_idx: usize,
    pub playing: bool,
    pub progress: f32,
}

impl Default for NowPlayingState {
    fn default() -> Self {
        Self {
            track_idx: 0,
            playing: false,
            progress: 0.62,
        }
    }
}

impl NowPlayingState {
    pub fn tick(&mut self, dt_ms: f32) -> bool {
        if !self.playing {
            return false;
        }
        let duration = TRACKS[self.track_idx].2;
        self.progress += (dt_ms / 1000.0) / duration * 6.0;
        if self.progress >= 1.0 {
            self.progress = 0.0;
            self.track_idx = (self.track_idx + 1) % TRACKS.len();
        }
        true
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::TogglePlay => {
                self.playing = !self.playing;
            }
            Msg::PrevTrack => {
                self.track_idx = (self.track_idx + TRACKS.len() - 1) % TRACKS.len();
                self.progress = 0.28;
            }
            Msg::NextTrack => {
                self.track_idx = (self.track_idx + 1) % TRACKS.len();
                self.progress = 0.18;
            }
            Msg::SeekTrack(p) => {
                self.progress = p.clamp(0.02, 1.0);
            }
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let (title, artist, dur) = TRACKS[self.track_idx];
        let elapsed = (self.progress * dur).round() as u32;
        let total = dur as u32;
        let t_now = format!("{}:{:02}", elapsed / 60, elapsed % 60);
        let t_tot = format!("{}:{:02}", total / 60, total % 60);

        let art_cls = match self.track_idx {
            0 => tw!("w-[52px] h-[52px] rounded-[12px] bg-linear-to-br from-violet-600 via-purple-400 to-fuchsia-200 shadow-lg shadow-violet-600/50"),
            1 => tw!("w-[52px] h-[52px] rounded-[12px] bg-linear-to-br from-indigo-600 via-sky-400 to-fuchsia-200 shadow-lg shadow-sky-500/40"),
            _ => tw!("w-[52px] h-[52px] rounded-[12px] bg-linear-to-br from-fuchsia-600 via-pink-400 to-amber-200 shadow-lg shadow-fuchsia-500/45"),
        };

        let fill_px = (288.0 * self.progress.clamp(0.02, 1.0)).round();
        let fill_style = IssStyle::new()
            .w_px(fill_px)
            .h_px(5.0)
            .rounded_full()
            .bg_linear_to_r()
            .from_color(iss::palette::VIOLET_400)
            .to_color(iss::palette::FUCHSIA_200);

        let progress_bar = scrub_bar(
            box_tw(
                box_tw(Space::new(0, 0), fill_style),
                tw!("w-full h-[5px] rounded-full bg-white/10 overflow-hidden"),
            ),
            Msg::SeekTrack,
        );

        let play_icon = if self.playing {
            icon_pause()
        } else {
            icon_play()
        };

        let play_btn_cls = if self.playing {
            tw!("w-[36px] h-[36px] rounded-full bg-violet-500 hover:bg-violet-400 active:scale-95 flex items-center justify-center cursor-pointer")
        } else {
            tw!("w-[36px] h-[36px] rounded-full bg-fuchsia-200 hover:bg-fuchsia-100 active:scale-95 flex items-center justify-center cursor-pointer")
        };

        let play_svg_cls = if self.playing {
            tw!("w-[13px] h-[13px] fill-white")
        } else {
            tw!("w-[13px] h-[13px] fill-[#161124]")
        };

        let card = col_tw(
            [
                row_tw(
                    [
                        box_tw(Space::new(0, 0), art_cls),
                        col_tw(
                            [
                                text(title).tw(tw!("text-[15px] font-semibold text-[#f4f2fa]")),
                                text(artist).tw(tw!("text-[12px] text-violet-100/65")),
                            ],
                            tw!("flex-1 gap-0.5"),
                        ),
                    ],
                    tw!("w-full gap-3.5 items-center"),
                ),
                col_tw(
                    [
                        progress_bar,
                        row_tw(
                            [
                                text(t_now).tw(tw!("font-mono text-[10px] text-violet-100/55")),
                                text(t_tot).tw(tw!("font-mono text-[10px] text-violet-100/55")),
                            ],
                            tw!("w-full justify-between"),
                        ),
                    ],
                    tw!("w-full gap-1.5"),
                ),
                row_tw(
                    [
                        button(svg_tw(icon_prev(), tw!("w-[12px] h-[12px] fill-violet-100")))
                            .on_press(Msg::PrevTrack)
                            .tw(tw!("w-[32px] h-[32px] rounded-full bg-white/10 hover:bg-white/20 active:scale-95 flex items-center justify-center cursor-pointer")),
                        button(svg_tw(play_icon, play_svg_cls))
                            .on_press(Msg::TogglePlay)
                            .tw(play_btn_cls),
                        button(svg_tw(icon_next(), tw!("w-[12px] h-[12px] fill-violet-100")))
                            .on_press(Msg::NextTrack)
                            .tw(tw!("w-[32px] h-[32px] rounded-full bg-white/10 hover:bg-white/20 active:scale-95 flex items-center justify-center cursor-pointer")),
                    ],
                    tw!("w-full items-center justify-center gap-4 pt-0.5"),
                ),
            ],
            tw!("w-[324px] p-[18px] gap-3.5 rounded-[18px] bg-[#120f1d]/62 backdrop-blur-xl shadow-2xl border border-white/10"),
        );

        twilight_stage(card, false)
    }
}

pub struct CommandBarState {
    pub selected: usize,
    pub frosted: bool,
    pub light_theme: bool,
    pub filter_idx: usize,
}

impl Default for CommandBarState {
    fn default() -> Self {
        Self {
            selected: 0,
            frosted: true,
            light_theme: false,
            filter_idx: 0,
        }
    }
}

const CMD_FILTERS: [&str; 3] = ["backdrop-blur", "theme", "utilities"];

impl CommandBarState {
    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::SelectCommand(idx) => {
                self.selected = idx;
                match idx {
                    0 => self.frosted = !self.frosted,
                    1 => self.light_theme = !self.light_theme,
                    _ => {}
                }
            }
            Msg::CycleCommandFilter => {
                self.filter_idx = (self.filter_idx + 1) % CMD_FILTERS.len();
                self.selected = self.filter_idx;
            }
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let rows: [(&str, &str); 3] = [
            (
                if self.frosted {
                    "Toggle Frosted Glass (On)"
                } else {
                    "Toggle Frosted Glass (Off)"
                },
                "Ctrl+G",
            ),
            (
                if self.light_theme {
                    "Switch Theme (Daylight)"
                } else {
                    "Switch Theme (Dusk)"
                },
                "Ctrl+T",
            ),
            ("Open Utilities", "Ctrl+K"),
        ];

        let card_cls = match (self.frosted, self.light_theme) {
            (true, false) => tw!("w-[336px] rounded-2xl overflow-hidden bg-[#110f1b]/72 backdrop-blur-xl shadow-2xl border border-white/10"),
            (false, false) => tw!("w-[336px] rounded-2xl overflow-hidden bg-[#110f1b] shadow-2xl border border-white/15"),
            (true, true) => tw!("w-[336px] rounded-2xl overflow-hidden bg-white/75 backdrop-blur-xl shadow-2xl border border-violet-900/15"),
            (false, true) => tw!("w-[336px] rounded-2xl overflow-hidden bg-white shadow-2xl border border-violet-900/15"),
        };

        let header_cls = if self.light_theme {
            tw!("w-full px-4 py-3 bg-violet-950/5 hover:bg-violet-950/10 border-b border-violet-950/10 items-center justify-between cursor-pointer")
        } else {
            tw!("w-full px-4 py-3 bg-white/5 hover:bg-white/10 border-b border-white/10 items-center justify-between cursor-pointer")
        };

        let query_cls = if self.light_theme {
            tw!("text-[13px] font-medium text-zinc-900")
        } else {
            tw!("text-[13px] font-medium text-[#f4f2fa]")
        };

        let esc_cls = if self.light_theme {
            tw!("font-mono text-[10px] text-zinc-500")
        } else {
            tw!("font-mono text-[10px] text-violet-100/55")
        };

        let row_elems: Vec<UiElement<'_>> = rows
            .into_iter()
            .enumerate()
            .map(|(i, (label, key))| {
                let is_sel = i == self.selected;
                let btn_cls = match (is_sel, self.light_theme) {
                    (true, false) => tw!("w-full px-3 py-2 rounded-lg bg-violet-400/24 hover:bg-violet-400/32 active:scale-99 cursor-pointer"),
                    (false, false) => tw!("w-full px-3 py-2 rounded-lg bg-transparent hover:bg-violet-400/16 active:bg-violet-400/24 cursor-pointer"),
                    (true, true) => tw!("w-full px-3 py-2 rounded-lg bg-violet-600/16 hover:bg-violet-600/24 active:scale-99 cursor-pointer"),
                    (false, true) => tw!("w-full px-3 py-2 rounded-lg bg-transparent hover:bg-violet-600/10 active:bg-violet-600/16 cursor-pointer"),
                };
                let lbl_cls = match (is_sel, self.light_theme) {
                    (true, false) => tw!("text-[12px] font-medium text-white"),
                    (false, false) => tw!("text-[12px] text-violet-100/75"),
                    (true, true) => tw!("text-[12px] font-semibold text-violet-950"),
                    (false, true) => tw!("text-[12px] text-zinc-700"),
                };
                let k_cls = if self.light_theme {
                    tw!("font-mono text-[10px] text-violet-900/60")
                } else {
                    tw!("font-mono text-[10px] text-violet-100/60")
                };

                button(row_tw(
                    [text(label).tw(lbl_cls), text(key).tw(k_cls)],
                    tw!("w-full items-center justify-between"),
                ))
                .on_press(Msg::SelectCommand(i))
                .tw(btn_cls)
            })
            .collect();

        let header_btn = button(row_tw(
            [
                text(CMD_FILTERS[self.filter_idx]).tw(query_cls),
                text("CYCLE").tw(esc_cls),
            ],
            tw!("w-full items-center justify-between"),
        ))
        .on_press(Msg::CycleCommandFilter)
        .tw(header_cls);

        let palette = col_tw([header_btn, col_tw(row_elems, tw!("w-full p-2 gap-1"))], card_cls);

        twilight_stage(palette, self.light_theme)
    }
}

pub struct AudioMixerState {
    pub levels: [f32; 3],
}

impl Default for AudioMixerState {
    fn default() -> Self {
        Self {
            levels: [0.82, 0.64, 0.45],
        }
    }
}

const CHANNELS: [&str; 3] = ["Master Output", "Spotify", "Microphone"];

impl AudioMixerState {
    pub fn update(&mut self, msg: Msg) {
        if let Msg::SetChannelLevel(idx, pct) = msg {
            if let Some(slot) = self.levels.get_mut(idx) {
                *slot = pct.clamp(0.04, 1.0);
            }
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let bars: Vec<UiElement<'_>> = CHANNELS
            .into_iter()
            .enumerate()
            .map(|(idx, name)| {
                let level = self.levels[idx];
                let pct_txt = format!("{}%", (level * 100.0).round() as u32);
                let fill_px = (288.0 * level).round();
                let fill_style = IssStyle::new()
                    .w_px(fill_px)
                    .h_px(7.0)
                    .rounded_full()
                    .bg_linear_to_r()
                    .from_color(iss::palette::VIOLET_600)
                    .via_color(iss::palette::PURPLE_400)
                    .to_color(iss::palette::FUCHSIA_200);

                let meter = scrub_bar(
                    box_tw(
                        box_tw(Space::new(0, 0), fill_style),
                        tw!("w-full h-[7px] rounded-full bg-white/10 overflow-hidden"),
                    ),
                    move |p| Msg::SetChannelLevel(idx, p),
                );

                col_tw(
                    [
                        row_tw(
                            [
                                text(name).tw(tw!("text-[12px] font-medium text-[#f4f2fa]")),
                                text(pct_txt).tw(tw!("font-mono text-[11px] text-fuchsia-200")),
                            ],
                            tw!("w-full items-center justify-between"),
                        ),
                        meter,
                    ],
                    tw!("w-full gap-1.5"),
                )
            })
            .collect();

        let card = col_tw(
            bars,
            tw!("w-[324px] p-[18px] gap-3.5 rounded-[18px] bg-[#120f1d]/64 backdrop-blur-xl shadow-2xl border border-white/10"),
        );

        twilight_stage(card, false)
    }
}
