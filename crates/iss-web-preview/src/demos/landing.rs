//! Landing page below-the-hero live interactive Rust Iced + ISS demos:
//! - `landing-states`: Band 1 Live Variant Tracer (group-hover, hover, active, focus-visible)
//! - `landing-glass`: Band 2 Interactive Frosted Glass, Blur & Rounded Clipping Stage
//! - `landing-theme-dark` / `landing-theme-light`: Band 3 Simultaneous dark_scope + light_scope @theme sync

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{Clipboard, Shell};
use iced::widget::{button, text, Space};
use iced::{event, mouse, Event, Length, Rectangle, Size, Theme};
use iss::{
    box_tw, col_tw, dark_scope, light_scope, row_tw, row_tw_state, stack_tw, svg_tw,
    theme_provider, tw, IssColor, IssNodeState, IssStyle, IssTheme, SvgLineCap, SvgLineJoin,
    SvgScene, SvgShape, TwExt,
};

use super::{Msg, UiElement};

pub const LANDING_STATES_BG: IssColor = IssColor::from_hex_u32(0x15141e);
pub const LANDING_GLASS_BG: IssColor = IssColor::from_hex_u32(0x100f18);
pub const LANDING_THEME_DARK_BG: IssColor = IssColor::from_hex_u32(0x15141e);
pub const LANDING_THEME_LIGHT_BG: IssColor = IssColor::from_hex_u32(0xf5f4f9);

/// Bitmask flags reported by `PreviewApp::state_mask()` for Band 1 Live Variant Tracer.
pub const STATE_BIT_HOVER: u32 = 1 << 0;
pub const STATE_BIT_ACTIVE: u32 = 1 << 1;
pub const STATE_BIT_FOCUS: u32 = 1 << 2;
pub const STATE_BIT_GROUP: u32 = 1 << 3;

/// Bitmask flags accepted by `LandingGlassDemo::set_flags()` via `PreviewApp::set_params()`.
pub const FX_BLUR: u32 = 1 << 0;
pub const FX_SAT: u32 = 1 << 1;
pub const FX_RAD: u32 = 1 << 2;
pub const FX_SHAD: u32 = 1 << 3;
pub const FX_TINT: u32 = 1 << 4;
pub const FX_DEFAULT: u32 = FX_BLUR | FX_SAT | FX_RAD | FX_SHAD;

// ============================================================================
// Crisp 1.7px stroke Lucide-style SVG icons
// ============================================================================

fn icon_layers() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.shapes
        .push(SvgShape::Path("M12 2 L2 7 L12 12 L22 7 Z".to_owned()));
    s.shapes
        .push(SvgShape::Polyline(vec![(2.0, 17.0), (12.0, 22.0), (22.0, 17.0)]));
    s.shapes
        .push(SvgShape::Polyline(vec![(2.0, 12.0), (12.0, 17.0), (22.0, 12.0)]));
    s
}

fn icon_chevron_right() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.shapes
        .push(SvgShape::Polyline(vec![(9.0, 18.0), (15.0, 12.0), (9.0, 6.0)]));
    s
}

fn icon_play_outline() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.shapes
        .push(SvgShape::Polygon(vec![(6.0, 4.0), (20.0, 12.0), (6.0, 20.0)]));
    s
}

fn icon_music() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.shapes
        .push(SvgShape::Path("M9 18 V5 L21 3 V16".to_owned()));
    s.shapes.push(SvgShape::Circle {
        cx: 6.0,
        cy: 18.0,
        r: 3.0,
    });
    s.shapes.push(SvgShape::Circle {
        cx: 18.0,
        cy: 16.0,
        r: 3.0,
    });
    s
}

fn icon_skip_back() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.shapes
        .push(SvgShape::Polygon(vec![(19.0, 20.0), (9.0, 12.0), (19.0, 4.0)]));
    s.shapes.push(SvgShape::Line {
        x1: 5.0,
        y1: 19.0,
        x2: 5.0,
        y2: 5.0,
    });
    s
}

fn icon_skip_forward() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.shapes
        .push(SvgShape::Polygon(vec![(5.0, 4.0), (15.0, 12.0), (5.0, 20.0)]));
    s.shapes.push(SvgShape::Line {
        x1: 19.0,
        y1: 5.0,
        x2: 19.0,
        y2: 19.0,
    });
    s
}

fn icon_pause_bars() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.shapes.push(SvgShape::Rect {
        x: 6.0,
        y: 4.0,
        w: 4.0,
        h: 16.0,
        rx: 1.0,
        ry: 1.0,
    });
    s.shapes.push(SvgShape::Rect {
        x: 14.0,
        y: 4.0,
        w: 4.0,
        h: 16.0,
        rx: 1.0,
        ry: 1.0,
    });
    s
}

fn glass_wave_horizon() -> SvgScene {
    let mut s = SvgScene::new(1024.0, 124.0);
    s.shapes.push(SvgShape::Path(
        "M0 60 Q256 10 512 52 T1024 22 L1024 124 L0 124 Z".to_owned(),
    ));
    s
}

fn build_waveform_svg(past_bars: usize, is_past: bool) -> SvgScene {
    let mut s = SvgScene::new(512.0, 34.0);
    let count = WAVE_HEIGHTS.len();
    let gap = 4.0_f32;
    let bar_w = (512.0 - gap * ((count - 1) as f32)) / (count as f32);
    for (i, &pct) in WAVE_HEIGHTS.iter().enumerate() {
        let matches = if is_past { i < past_bars } else { i >= past_bars };
        if !matches {
            continue;
        }
        let h = ((f32::from(pct) * 34.0) / 100.0).round().max(4.0);
        let x = (i as f32) * (bar_w + gap);
        let y = 34.0 - h;
        let r = (bar_w * 0.5).min(h * 0.5);
        s.shapes.push(SvgShape::Rect {
            x,
            y,
            w: bar_w,
            h,
            rx: r,
            ry: r,
        });
    }
    s
}

// ============================================================================
// Band 1: Live Variant Tracer ("landing-states")
// ============================================================================

#[derive(Clone, Copy)]
enum ProbeKind {
    Group,
    Button,
}

/// Zero-overhead layout probe that forwards all events/rendering to its child while updating
/// the shared `STATE_BIT_*` flags from real Iced layout bounds and pointer state.
struct StateProbe<'a> {
    content: UiElement<'a>,
    bits: Rc<Cell<u32>>,
    kind: ProbeKind,
}

impl<'a> StateProbe<'a> {
    fn new(content: UiElement<'a>, bits: Rc<Cell<u32>>, kind: ProbeKind) -> Self {
        Self {
            content,
            bits,
            kind,
        }
    }
}

impl<'a> Widget<Msg, Theme, iced_tiny_skia::Renderer> for StateProbe<'a> {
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
        renderer: &iced_tiny_skia::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Msg>,
        viewport: &Rectangle,
    ) -> event::Status {
        let bounds = layout.bounds();
        let over = cursor.is_over(bounds);
        let mut cur = self.bits.get();

        match (self.kind, &event) {
            (ProbeKind::Group, Event::Mouse(mouse::Event::CursorMoved { .. })) => {
                if over {
                    cur |= STATE_BIT_GROUP;
                } else {
                    cur &= !STATE_BIT_GROUP;
                }
            }
            (ProbeKind::Group, Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))) => {
                if over {
                    cur |= STATE_BIT_GROUP;
                    shell.publish(Msg::LandingStatesFocus(1));
                }
            }
            (ProbeKind::Group, Event::Mouse(mouse::Event::CursorLeft)) => {
                cur &= !STATE_BIT_GROUP;
            }
            (ProbeKind::Button, Event::Mouse(mouse::Event::CursorMoved { .. })) => {
                if over {
                    cur |= STATE_BIT_HOVER;
                } else {
                    cur &= !(STATE_BIT_HOVER | STATE_BIT_ACTIVE);
                }
            }
            (ProbeKind::Button, Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))) => {
                if over {
                    cur |= STATE_BIT_HOVER | STATE_BIT_ACTIVE;
                }
            }
            (
                ProbeKind::Button,
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            ) => {
                cur &= !STATE_BIT_ACTIVE;
                if over {
                    cur |= STATE_BIT_HOVER;
                } else {
                    cur &= !STATE_BIT_HOVER;
                }
            }
            (ProbeKind::Button, Event::Mouse(mouse::Event::CursorLeft)) => {
                cur &= !(STATE_BIT_HOVER | STATE_BIT_ACTIVE);
            }
            _ => {}
        }
        self.bits.set(cur);

        self.content.as_widget_mut().on_event(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        )
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced_tiny_skia::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }
}

pub struct LandingStatesDemo {
    live_bits: Rc<Cell<u32>>,
    /// 0 = none, 1 = group row focus-visible, 2 = primary button focus-visible.
    pub focus_target: u8,
    pub clicks: u32,
}

impl Default for LandingStatesDemo {
    fn default() -> Self {
        Self {
            live_bits: Rc::new(Cell::new(0)),
            focus_target: 0,
            clicks: 0,
        }
    }
}

impl LandingStatesDemo {
    pub fn state_mask(&self) -> u32 {
        let mut mask = self.live_bits.get();
        if self.focus_target != 0 {
            mask |= STATE_BIT_FOCUS;
        }
        mask
    }

    pub fn set_focus_target(&mut self, target: u8) {
        self.focus_target = target.min(2);
    }

    pub fn cycle_focus(&mut self, reverse: bool) {
        self.focus_target = match (self.focus_target, reverse) {
            (0, false) => 1,
            (1, false) => 2,
            (2, false) => 0,
            (0, true) => 2,
            (2, true) => 1,
            _ => 0,
        };
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::LandingStatesButtonClick => {
                self.clicks = self.clicks.wrapping_add(1);
                self.focus_target = 0;
            }
            Msg::LandingStatesFocus(target) => {
                self.focus_target = if self.focus_target == target {
                    0
                } else {
                    target.min(2)
                };
            }
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let group_hovered = (self.live_bits.get() & STATE_BIT_GROUP) != 0;

        let mut row_state = if self.focus_target == 1 {
            IssNodeState::new().focus_visible()
        } else {
            IssNodeState::new()
        };
        if group_hovered {
            row_state = row_state.hovered();
        }

        let btn_state = if self.focus_target == 2 {
            IssNodeState::new().focus_visible()
        } else {
            IssNodeState::new()
        };

        let layers_svg_cls = if group_hovered {
            tw!("w-[15px] h-[15px] fill-none stroke-white stroke-[1.7]")
        } else {
            tw!("w-[15px] h-[15px] fill-none stroke-[#a78bfa] stroke-[1.7]")
        };

        let icon_badge = box_tw(
            svg_tw(icon_layers(), layers_svg_cls),
            tw!("w-[36px] h-[36px] rounded-[9px] bg-violet-600/16 group-hover:bg-violet-600 flex items-center justify-center"),
        );

        let chevron_svg_cls = if group_hovered {
            tw!("w-[15px] h-[15px] fill-none stroke-[#f3f2f8] stroke-[1.7]")
        } else {
            tw!("w-[15px] h-[15px] fill-none stroke-[#6f6b84] stroke-[1.7]")
        };

        let chevron = box_tw(
            svg_tw(icon_chevron_right(), chevron_svg_cls),
            tw!("group-hover:translate-x-1 flex items-center justify-center"),
        );

        let group_row = row_tw_state(
            [
                row_tw(
                    [
                        icon_badge,
                        col_tw(
                            [
                                text("Shader Pipeline")
                                    .tw(tw!("text-[13.5px] font-medium text-[#f3f2f8]")),
                                text("Hover or Tab-focus this row to trace group-hover")
                                    .tw(tw!("text-[11.5px] text-[#6f6b84]")),
                            ],
                            tw!("gap-0.5"),
                        ),
                    ],
                    tw!("items-center gap-3"),
                ),
                chevron,
            ],
            tw!("group w-full px-[18px] py-[16px] rounded-[12px] bg-[#1c1a28] hover:bg-[#232033] focus-visible:ring-2 focus-visible:ring-[#a78bfa] items-center justify-between gap-3.5 cursor-pointer"),
            row_state,
        );

        let primary_btn = button(row_tw(
            [
                svg_tw(
                    icon_play_outline(),
                    tw!("w-[13px] h-[13px] fill-none stroke-white stroke-[1.7]"),
                ),
                text("Hover, click, or focus").tw(tw!("text-[13px] font-medium text-white")),
            ],
            tw!("items-center gap-2"),
        ))
        .on_press(Msg::LandingStatesButtonClick)
        .tw_state(
            tw!("px-[18px] py-2.5 rounded-[9px] bg-violet-600 hover:bg-violet-500 active:scale-95 focus-visible:ring-2 focus-visible:ring-[#a78bfa] flex items-center justify-center cursor-pointer"),
            btn_state,
        );

        let probed_row = UiElement::new(StateProbe::new(
            group_row,
            Rc::clone(&self.live_bits),
            ProbeKind::Group,
        ));
        let probed_btn = UiElement::new(StateProbe::new(
            primary_btn,
            Rc::clone(&self.live_bits),
            ProbeKind::Button,
        ));

        col_tw(
            [probed_row, probed_btn],
            tw!("w-full h-full px-6 py-5 bg-[#15141e] justify-center gap-3.5"),
        )
    }
}

// ============================================================================
// Band 2: Interactive Frosted Glass, Blur & Rounded Clipping ("landing-glass")
// ============================================================================

const GLASS_TRACKS: [(&str, &str, u32); 3] = [
    ("Nocturne in Violet", "Ambient Session · 24-bit FLAC", 252),
    ("Velvet Horizon", "Modular Drift · 24-bit FLAC", 224),
    ("Orchid Echoes", "Studio Tape · 24-bit FLAC", 268),
];

const WAVE_HEIGHTS: [u8; 28] = [
    26, 44, 32, 68, 84, 52, 38, 92, 76, 48, 62, 88, 70, 40, 30, 56, 78, 64, 46, 82, 58, 36, 48, 66,
    42, 30, 50, 34,
];

pub struct LandingGlassDemo {
    pub flags: u32,
    pub track_idx: usize,
    pub playing: bool,
    pub progress: f32,
}

impl Default for LandingGlassDemo {
    fn default() -> Self {
        Self {
            flags: FX_DEFAULT,
            track_idx: 0,
            playing: false,
            progress: 108.0 / 252.0,
        }
    }
}

impl LandingGlassDemo {
    pub fn set_flags(&mut self, flags: u32) {
        self.flags = flags & 0x1f;
    }

    pub fn tick(&mut self, dt_ms: f32) -> bool {
        if !self.playing {
            return false;
        }
        let dur = GLASS_TRACKS[self.track_idx].2 as f32;
        self.progress += (dt_ms / 1000.0) / dur * 8.0;
        if self.progress >= 1.0 {
            self.progress = 0.0;
            self.track_idx = (self.track_idx + 1) % GLASS_TRACKS.len();
        }
        true
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::LandingGlassTogglePlay => {
                self.playing = !self.playing;
            }
            Msg::LandingGlassPrev => {
                self.track_idx = (self.track_idx + GLASS_TRACKS.len() - 1) % GLASS_TRACKS.len();
                self.progress = 0.34;
            }
            Msg::LandingGlassNext => {
                self.track_idx = (self.track_idx + 1) % GLASS_TRACKS.len();
                self.progress = 0.22;
            }
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let (title, subtitle, total_sec) = GLASS_TRACKS[self.track_idx];
        let elapsed_sec = (self.progress * (total_sec as f32)).round() as u32;
        let time_str = format!(
            "{:02}:{:02} / {:02}:{:02}",
            elapsed_sec / 60,
            elapsed_sec % 60,
            total_sec / 60,
            total_sec % 60
        );

        let past_bars = ((self.progress * (WAVE_HEIGHTS.len() as f32)).round() as usize)
            .clamp(1, WAVE_HEIGHTS.len());

        let cover_cls = match self.track_idx {
            0 => tw!("w-[52px] h-[52px] rounded-[12px] bg-linear-to-br from-[#7c3aed] via-[#c084fc] to-[#f5d0fe] flex items-center justify-center"),
            1 => tw!("w-[52px] h-[52px] rounded-[12px] bg-linear-to-br from-[#0284c7] via-[#7c3aed] to-[#f5d0fe] flex items-center justify-center"),
            _ => tw!("w-[52px] h-[52px] rounded-[12px] bg-linear-to-br from-[#e11d48] via-[#a855f7] to-[#fde68a] flex items-center justify-center"),
        };

        let cover = box_tw(
            svg_tw(
                icon_music(),
                tw!("w-[22px] h-[22px] fill-none stroke-[#161124] stroke-[1.8]"),
            ),
            cover_cls,
        );

        let top_row = row_tw(
            [
                row_tw(
                    [
                        cover,
                        col_tw(
                            [
                                text(title).tw(tw!("text-[15.5px] font-semibold text-[#f3f2f8]")),
                                text(subtitle).tw(tw!("text-[12.5px] text-[#f3f2f8]/68")),
                            ],
                            tw!("gap-0.5"),
                        ),
                    ],
                    tw!("items-center gap-3.5"),
                ),
                box_tw(
                    text("wgpu blur").tw(tw!("font-mono text-[11px] text-[#f3f2f8]/85")),
                    tw!("px-2.5 py-1 rounded-full bg-white/9"),
                ),
            ],
            tw!("w-full items-center justify-between"),
        );

        let wave_row = stack_tw(
            [
                box_tw(
                    svg_tw(
                        build_waveform_svg(past_bars, false),
                        tw!("w-full h-full fill-white/16"),
                    ),
                    tw!("absolute inset-0"),
                ),
                box_tw(
                    svg_tw(
                        build_waveform_svg(past_bars, true),
                        tw!("w-full h-full fill-[#c4b5fd]"),
                    ),
                    tw!("absolute inset-0"),
                ),
            ],
            tw!("w-full h-[34px]"),
        );

        let play_svg = if self.playing {
            svg_tw(
                icon_pause_bars(),
                tw!("w-[14px] h-[14px] fill-none stroke-[#12101a] stroke-[1.8]"),
            )
        } else {
            svg_tw(
                icon_play_outline(),
                tw!("w-[14px] h-[14px] fill-none stroke-[#12101a] stroke-[1.8]"),
            )
        };

        let foot_row = row_tw(
            [
                text(time_str).tw(tw!("font-mono text-[11.5px] text-[#f3f2f8]/65")),
                row_tw(
                    [
                        button(svg_tw(
                            icon_skip_back(),
                            tw!("w-[14px] h-[14px] fill-none stroke-white stroke-[1.7]"),
                        ))
                        .on_press(Msg::LandingGlassPrev)
                        .tw(tw!("p-[10px] rounded-[9px] bg-white/8 hover:bg-white/16 active:scale-95 flex items-center justify-center cursor-pointer")),
                        button(play_svg)
                            .on_press(Msg::LandingGlassTogglePlay)
                            .tw(tw!("p-[12px] rounded-[9px] bg-white hover:bg-[#ede9fe] active:scale-95 flex items-center justify-center cursor-pointer")),
                        button(svg_tw(
                            icon_skip_forward(),
                            tw!("w-[14px] h-[14px] fill-none stroke-white stroke-[1.7]"),
                        ))
                        .on_press(Msg::LandingGlassNext)
                        .tw(tw!("p-[10px] rounded-[9px] bg-white/8 hover:bg-white/16 active:scale-95 flex items-center justify-center cursor-pointer")),
                    ],
                    tw!("items-center gap-2"),
                ),
            ],
            tw!("w-full items-center justify-between"),
        );

        let mut deck_style = IssStyle::new()
            .w_px(560.0)
            .px_px(24.0)
            .py_px(20.0)
            .gap_px(16.0);

        if self.flags & FX_TINT != 0 {
            deck_style = deck_style.bg(iss::palette::VIOLET_600.alpha(20));
        } else {
            deck_style = deck_style.bg(IssColor::from_hex_u32(0x14131e).alpha(56));
        }

        if self.flags & FX_BLUR != 0 {
            deck_style = deck_style.backdrop_blur_xl();
        }
        if self.flags & FX_SAT != 0 {
            deck_style = deck_style.backdrop_saturate(150);
        }
        if self.flags & FX_RAD != 0 {
            deck_style = deck_style.rounded_2xl();
        } else {
            deck_style = deck_style.rounded_px(4.0);
        }
        if self.flags & FX_SHAD != 0 {
            deck_style = deck_style.shadow_2xl();
        }

        let deck = col_tw([top_row, wave_row, foot_row], deck_style);

        stack_tw(
            [
                // Seamless analytical radial light orbs drawn natively in Iced (zero box seams, cached in FLUSH_CACHE)
                box_tw(
                    Space::new(0, 0),
                    tw!("absolute inset-0 bg-radial-[at_22%_32%] from-[#7c3aed]/72 to-transparent to-68%"),
                ),
                box_tw(
                    Space::new(0, 0),
                    tw!("absolute inset-0 bg-radial-[at_76%_68%] from-[#ec4899]/52 to-transparent to-65%"),
                ),
                box_tw(
                    Space::new(0, 0),
                    tw!("absolute inset-0 bg-radial-[at_54%_18%] from-[#38bdf8]/44 to-transparent to-62%"),
                ),
                box_tw(
                    Space::new(0, 0),
                    tw!("absolute top-[30px] left-[168px] w-[140px] h-[140px] rounded-full bg-[#a78bfa]/24"),
                ),
                box_tw(
                    Space::new(0, 0),
                    tw!("absolute bottom-[20px] right-[176px] w-[156px] h-[156px] rounded-full bg-[#f5d0fe]/18"),
                ),
                box_tw(
                    svg_tw(glass_wave_horizon(), tw!("w-full h-full fill-[#171429]/60")),
                    tw!("absolute bottom-0 left-0 right-0 h-[124px]"),
                ),
                box_tw(
                    deck,
                    tw!("absolute inset-0 flex items-center justify-center p-4"),
                ),
            ],
            tw!("w-full h-full isolate overflow-hidden bg-[#0d0c15]"),
        )
    }
}

// ============================================================================
// Band 3: Simultaneous Dark & Light Live Palette Sync
// ============================================================================

struct ThemePalette {
    accent: u32,
    hover: u32,
    ink_light: u32,
    ink_dark: u32,
}

const THEME_PALETTES: [ThemePalette; 4] = [
    ThemePalette {
        accent: 0x7c3aed,
        hover: 0x8b5cf6,
        ink_light: 0x6d28d9,
        ink_dark: 0xc4b5fd,
    }, // Violet
    ThemePalette {
        accent: 0xe11d48,
        hover: 0xf43f5e,
        ink_light: 0xbe123c,
        ink_dark: 0xfda4af,
    }, // Rose
    ThemePalette {
        accent: 0x0284c7,
        hover: 0x0ea5e9,
        ink_light: 0x0369a1,
        ink_dark: 0x7dd3fc,
    }, // Sky
    ThemePalette {
        accent: 0x059669,
        hover: 0x10b981,
        ink_light: 0x047857,
        ink_dark: 0x6ee7b7,
    }, // Emerald
];

fn icon_moon() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.shapes.push(SvgShape::Path(
        "M12 3 a6 6 0 0 0 9 9 a9 9 0 1 1 -9 -9 Z".to_owned(),
    ));
    s
}

fn icon_sun() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.shapes.push(SvgShape::Circle {
        cx: 12.0,
        cy: 12.0,
        r: 4.0,
    });
    for (x1, y1, x2, y2) in [
        (12.0, 2.0, 12.0, 4.0),
        (12.0, 20.0, 12.0, 22.0),
        (4.93, 4.93, 6.34, 6.34),
        (17.66, 17.66, 19.07, 19.07),
        (2.0, 12.0, 4.0, 12.0),
        (20.0, 12.0, 22.0, 12.0),
        (6.34, 17.66, 4.93, 19.07),
        (19.07, 4.93, 17.66, 6.34),
    ] {
        s.shapes.push(SvgShape::Line { x1, y1, x2, y2 });
    }
    s
}

fn icon_cpu() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.shapes.push(SvgShape::Rect {
        x: 4.0,
        y: 4.0,
        w: 16.0,
        h: 16.0,
        rx: 2.0,
        ry: 2.0,
    });
    s.shapes.push(SvgShape::Rect {
        x: 9.0,
        y: 9.0,
        w: 6.0,
        h: 6.0,
        rx: 1.0,
        ry: 1.0,
    });
    for (x1, y1, x2, y2) in [
        (9.0, 2.0, 9.0, 4.0),
        (15.0, 2.0, 15.0, 4.0),
        (9.0, 20.0, 9.0, 22.0),
        (15.0, 20.0, 15.0, 22.0),
        (2.0, 9.0, 4.0, 9.0),
        (2.0, 15.0, 4.0, 15.0),
        (20.0, 9.0, 22.0, 9.0),
        (20.0, 15.0, 22.0, 15.0),
    ] {
        s.shapes.push(SvgShape::Line { x1, y1, x2, y2 });
    }
    s
}

pub struct LandingThemeDemo {
    pub is_dark: bool,
    pub palette_idx: usize,
    pub enabled: bool,
}

impl LandingThemeDemo {
    pub fn new(is_dark: bool) -> Self {
        Self {
            is_dark,
            palette_idx: 0,
            enabled: true,
        }
    }

    pub fn set_palette(&mut self, idx: usize) {
        self.palette_idx = idx % THEME_PALETTES.len();
    }

    pub fn update(&mut self, msg: Msg) {
        if matches!(msg, Msg::LandingThemeToggleEnabled) {
            self.enabled = !self.enabled;
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let pal = &THEME_PALETTES[self.palette_idx % THEME_PALETTES.len()];
        let accent = IssColor::from_hex_u32(pal.accent);
        let theme = Arc::new(
            IssTheme::new()
                .color("accent", accent)
                .color("accent-hover", IssColor::from_hex_u32(pal.hover))
                .color("accent-soft-light", accent.alpha(12))
                .color("accent-soft-dark", accent.alpha(20))
                .color("accent-ink-light", IssColor::from_hex_u32(pal.ink_light))
                .color("accent-ink-dark", IssColor::from_hex_u32(pal.ink_dark)),
        );

        let (mode_icon, mode_label) = if self.is_dark {
            (icon_moon(), "Dark")
        } else {
            (icon_sun(), "Light")
        };

        // Single shared style tree using `dark:` utilities + runtime palette tokens.
        let toggle_btn = if self.enabled {
            button(text("Enabled").tw(tw!("text-[12.5px] font-medium text-white")))
                .on_press(Msg::LandingThemeToggleEnabled)
                .tw(tw!("px-3.5 py-2 rounded-[8px] bg-(--color-accent) hover:bg-(--color-accent-hover) active:scale-95 flex items-center justify-center cursor-pointer"))
        } else {
            button(
                text("Disabled")
                    .tw(tw!("text-[12.5px] font-medium text-[#161422]/75 dark:text-[#f3f2f8]/75")),
            )
            .on_press(Msg::LandingThemeToggleEnabled)
            .tw(tw!("px-3.5 py-2 rounded-[8px] bg-[#e5e2ef] dark:bg-[#2a273b] hover:bg-[#dad6e8] dark:hover:bg-[#34304a] active:scale-95 flex items-center justify-center cursor-pointer"))
        };

        let status_pill_text = if self.enabled {
            "wgpu · 60 fps"
        } else {
            "CPU fallback"
        };

        let status_pill = if self.enabled {
            box_tw(
                text(status_pill_text).tw(tw!(
                    "font-mono text-[10.5px] font-medium text-(--color-accent-ink-light) dark:text-(--color-accent-ink-dark)"
                )),
                tw!("px-2.5 py-[3px] rounded-full bg-(--color-accent-soft-light) dark:bg-(--color-accent-soft-dark)"),
            )
        } else {
            box_tw(
                text(status_pill_text).tw(tw!(
                    "font-mono text-[10.5px] font-medium text-[#161422]/55 dark:text-[#f3f2f8]/55"
                )),
                tw!("px-2.5 py-[3px] rounded-full bg-[#e6e3f0] dark:bg-white/8"),
            )
        };

        let icon_tile = box_tw(
            svg_tw(
                icon_cpu(),
                tw!("w-[16px] h-[16px] fill-none stroke-current stroke-[1.7]"),
            ),
            tw!("w-[38px] h-[38px] rounded-[10px] bg-(--color-accent-soft-light) dark:bg-(--color-accent-soft-dark) text-(--color-accent-ink-light) dark:text-(--color-accent-ink-dark) flex items-center justify-center"),
        );

        let meter_fill = if self.enabled {
            box_tw(
                Space::new(0, 0),
                tw!("w-[72%] h-full rounded-full bg-(--color-accent)"),
            )
        } else {
            box_tw(
                Space::new(0, 0),
                tw!("w-[18%] h-full rounded-full bg-[#c5c0d6] dark:bg-white/20"),
            )
        };

        let meter_track = box_tw(
            meter_fill,
            tw!("w-full h-[5px] rounded-full bg-[#ebe8f4] dark:bg-white/8 overflow-hidden"),
        );

        let shared_view = col_tw(
            [
                row_tw(
                    [
                        row_tw(
                            [
                                svg_tw(
                                    mode_icon,
                                    tw!("w-[13px] h-[13px] fill-none stroke-current stroke-[1.8]"),
                                ),
                                text(mode_label).tw(tw!("text-[12px] font-medium")),
                            ],
                            tw!("items-center gap-1.5 text-[#161422]/58 dark:text-[#f3f2f8]/58"),
                        ),
                        status_pill,
                    ],
                    tw!("w-full items-center justify-between"),
                ),
                col_tw(
                    [
                        row_tw(
                            [
                                icon_tile,
                                col_tw(
                                    [
                                        text("Hardware acceleration").tw(tw!(
                                            "text-[13.5px] font-semibold text-[#161422] dark:text-[#f3f2f8]"
                                        )),
                                        text("Vulkan · Metal · DX12").tw(tw!(
                                            "text-[12px] text-[#161422]/60 dark:text-[#f3f2f8]/60"
                                        )),
                                    ],
                                    tw!("flex-1 gap-0.5"),
                                ),
                                toggle_btn,
                            ],
                            tw!("w-full items-center justify-between gap-3"),
                        ),
                        meter_track,
                    ],
                    tw!("w-full px-4 py-3.5 rounded-[12px] bg-white dark:bg-[#1e1c2b] shadow-sm dark:shadow-none gap-3"),
                ),
            ],
            tw!("w-full h-full px-6 py-5 gap-3.5 bg-[#f5f4f9] dark:bg-[#15141e] justify-center"),
        );

        let scoped = if self.is_dark {
            dark_scope(shared_view)
        } else {
            light_scope(shared_view)
        };

        theme_provider(theme, scoped)
    }
}
