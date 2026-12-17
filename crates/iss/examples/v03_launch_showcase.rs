//! ISS 0.3 launch showcase: one tactile studio instrument, drawn natively with ISS.
//!
//! Four layer cards rest in a matte sleeve. The front card pulls out, flips into a frosted
//! optics dial whose live backdrop blur you scrub, the canvas wipes from paper to carbon, the
//! layers collapse into a release capsule you press and hold, and the scene settles on the ISS
//! cat mark. Every pixel is ISS styling on Iced: `tw!` classes for the look, the typed builder
//! for spring values, real backdrop blur, real 3D perspective and concentric shadows.
//!
//! Interactive window (hover, drag, scrub, press and hold, `t` toggles theme, `r` restarts):
//!     cargo run --release -p iss --example v03_launch_showcase
//!
//! Deterministic 1920x1080 film at 60 fps, rendered offscreen and piped into ffmpeg:
//!     cargo run --release -p iss --example v03_launch_showcase -- --record-mp4 demo.mp4
//!
//! PNG stills sampled from the same timeline:
//!     cargo run --release -p iss --example v03_launch_showcase -- --stills 0.6,2.2 --out-dir /tmp/s

#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self as adv_renderer, Headless};
use iced::advanced::widget::tree::Tree;
use iced::advanced::{Shell, clipboard};
use iced::keyboard::{self, Key};
use iced::widget::{Space, svg};
use iced::{
    Color, Element, Event, Font, Pixels, Point, Rectangle, Size, Subscription, Task, Theme, event,
    mouse, window,
};

use iss::typed::*;

// ============================================================================
// Film and stage
// ============================================================================

const FILM_W: u32 = 1920;
const FILM_H: u32 = 1080;
const FILM_FPS: u32 = 60;
const FILM_SECONDS: f32 = 14.0;

const INTER_400: &[u8] = include_bytes!("../../iss-parity/assets/fonts/Inter-Regular.otf");
const INTER_500: &[u8] = include_bytes!("../../iss-parity/assets/fonts/Inter-Medium.otf");
const INTER_600: &[u8] = include_bytes!("../../iss-parity/assets/fonts/Inter-SemiBold.otf");
const INTER_700: &[u8] = include_bytes!("../../iss-parity/assets/fonts/Inter-Bold.otf");

/// The ISS cat mark from the brand kit, ink outline for light grounds.
const CAT_MARK_LIGHT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="512" height="512"><path d="M9.5 25.5L18 6L29 22.8L35 22.8L46 6L54.5 25.5A24 24 0 1 1 9.5 25.5Z" fill="#FFF6EE" stroke="#181A22" stroke-width="4.2" stroke-linejoin="round"/><path d="M16.2 20.6L18.2 14.9Q18.6 13.8 19.2 14.8L22.6 20.4Q23.1 21.2 22.1 21.3L17.1 21.6Q15.8 21.6 16.2 20.6Z" fill="#F5A3AE"/><path d="M47.8 20.6L45.8 14.9Q45.4 13.8 44.8 14.8L41.4 20.4Q40.9 21.2 41.9 21.3L46.9 21.6Q48.2 21.6 47.8 20.6Z" fill="#F5A3AE"/><ellipse cx="18.6" cy="46.2" rx="3.7" ry="2.25" fill="#F5A3AE"/><ellipse cx="45.4" cy="46.2" rx="3.7" ry="2.25" fill="#F5A3AE"/><path d="M18.6 40Q22.2 34.8 25.8 40" fill="none" stroke="#181A22" stroke-width="3.6" stroke-linecap="round"/><path d="M38.2 40Q41.8 34.8 45.4 40" fill="none" stroke="#181A22" stroke-width="3.6" stroke-linecap="round"/><path d="M27.2 46.8Q29.6 50.2 32 46.8Q34.4 50.2 36.8 46.8" fill="none" stroke="#181A22" stroke-width="2.9" stroke-linecap="round" stroke-linejoin="round"/></svg>"##;

/// The ISS cat mark from the brand kit, face-colored outline for dark grounds.
const CAT_MARK_DARK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="512" height="512"><path d="M9.5 25.5L18 6L29 22.8L35 22.8L46 6L54.5 25.5A24 24 0 1 1 9.5 25.5Z" fill="#FFF6EE" stroke="#FFF6EE" stroke-width="4.2" stroke-linejoin="round"/><path d="M16.2 20.6L18.2 14.9Q18.6 13.8 19.2 14.8L22.6 20.4Q23.1 21.2 22.1 21.3L17.1 21.6Q15.8 21.6 16.2 20.6Z" fill="#F5A3AE"/><path d="M47.8 20.6L45.8 14.9Q45.4 13.8 44.8 14.8L41.4 20.4Q40.9 21.2 41.9 21.3L46.9 21.6Q48.2 21.6 47.8 20.6Z" fill="#F5A3AE"/><ellipse cx="18.6" cy="46.2" rx="3.7" ry="2.25" fill="#F5A3AE"/><ellipse cx="45.4" cy="46.2" rx="3.7" ry="2.25" fill="#F5A3AE"/><path d="M18.6 40Q22.2 34.8 25.8 40" fill="none" stroke="#181A22" stroke-width="3.6" stroke-linecap="round"/><path d="M38.2 40Q41.8 34.8 45.4 40" fill="none" stroke="#181A22" stroke-width="3.6" stroke-linecap="round"/><path d="M27.2 46.8Q29.6 50.2 32 46.8Q34.4 50.2 36.8 46.8" fill="none" stroke="#181A22" stroke-width="2.9" stroke-linecap="round" stroke-linejoin="round"/></svg>"##;

// ============================================================================
// Palette (paper and carbon grounds, a 10% accent budget, no green, no purple)
// ============================================================================

const PAPER: IssColor = IssColor::hex(0xF4F3EF);
const PAPER_CARD: IssColor = IssColor::hex(0xFAF9F6);
const PAPER_INK: IssColor = IssColor::hex(0x141619);
const PAPER_MUTED: IssColor = IssColor::hex(0x5A606A);
const SLEEVE_TOP: IssColor = IssColor::hex(0x2A2D33);
const SLEEVE_BOTTOM: IssColor = IssColor::hex(0x1B1D22);
const SLEEVE_INK: IssColor = IssColor::hex(0x5B606B);

const CARBON: IssColor = IssColor::hex(0x111215);
const CARBON_RAISED: IssColor = IssColor::hex(0x20232A);
const CARBON_HAIRLINE: IssColor = IssColor::hex(0x2A2E37);
const CARBON_INK: IssColor = IssColor::hex(0xF3F4F6);
const CARBON_MUTED: IssColor = IssColor::hex(0x949BA6);

const ICE: IssColor = IssColor::hex(0x38BDF8);
const AMBER: IssColor = IssColor::hex(0xF59E0B);
const VERMILION: IssColor = IssColor::hex(0xEA580C);
const SIGNAL: IssColor = IssColor::hex(0xF5E027);

const ICE_INK: IssColor = IssColor::hex(0x062C40);
const AMBER_INK: IssColor = IssColor::hex(0x3A2104);
const VERMILION_INK: IssColor = IssColor::hex(0xFFF4EC);
const FILL_INK: IssColor = IssColor::hex(0x1C1206);

// ============================================================================
// Geometry (stage space: origin at the viewport center, y grows downward)
// ============================================================================

const MOUTH_Y: f32 = -18.0;
const SLEEVE_W: f32 = 584.0;
const SLEEVE_H: f32 = 264.0;
const CARD_W: [f32; 4] = [462.0, 476.0, 489.0, 500.0];
/// Shorter than the sleeve, so a fully pocketed card never shows below it.
const CARD_H: f32 = 240.0;
/// Peek while a card is still inside the pocket, during the entrance and the exit.
const PEEK_POCKETED: f32 = -12.0;
const CARD_R: f32 = 30.0;
const PEEK_REST: [f32; 4] = [146.0, 110.0, 74.0, 38.0];
const PEEK_FAN: [f32; 4] = [246.0, 182.0, 118.0, 54.0];
const DECK_PIVOT_Y: f32 = MOUTH_Y + 40.0;

const LENS_Y: f32 = -46.0;
const DISC_D: f32 = 452.0;
const TICK_R_IN: f32 = 248.0;
const TICK_MINOR: f32 = 10.0;
const TICK_MAJOR: f32 = 19.0;
const KNOB_R: f32 = 257.0;
const BLUR_START: f32 = 15.0;

const TOGGLE_Y: f32 = 306.0;
const TOGGLE_W: f32 = 172.0;
const TOGGLE_H: f32 = 58.0;

const CHIP_W: f32 = 148.0;
const CHIP_H: f32 = 52.0;
const CHIP_X: [f32; 4] = [-243.0, -81.0, 81.0, 243.0];
const PILL_W: f32 = 520.0;
const PILL_H: f32 = 104.0;
const PILL_CAT: f32 = 42.0;
const PILL_PAD_L: f32 = 32.0 + PILL_CAT + 18.0;
const PILL_PAD_R: f32 = 36.0;
const HOLD_SECONDS: f32 = 1.0;

const CLOSER_CAT_Y: f32 = -96.0;
const CLOSER_CAT: f32 = 152.0;

const WIPE_SECONDS: f32 = 1.0;
/// The wipe front is an ordered dither: 8 px cells across an 84 px band, accent on the edge.
const WIPE_CELL: f32 = 8.0;
const WIPE_BAND: f32 = 84.0;
const WIPE_FRONT: f32 = 0.08;

/// Spring presets as `(stiffness, damping ratio)` with unit mass.
mod motion {
    /// Weighted hero arcs, about 700 ms with a whisper of overshoot.
    pub const HERO: (f32, f32) = (74.0, 0.70);
    /// Settled moves between states, about 500 ms.
    pub const WEIGHTED: (f32, f32) = (128.0, 0.76);
    /// Tactile press compression, about 180 ms.
    pub const PRESS: (f32, f32) = (560.0, 0.84);
    /// Pointer following for drags and tilt.
    pub const FOLLOW: (f32, f32) = (300.0, 0.84);
    /// The 180 degree card flip.
    pub const FLIP: (f32, f32) = (62.0, 0.78);
    /// Critically damped reveals that never overshoot.
    pub const REVEAL: (f32, f32) = (46.0, 1.0);
}

// ============================================================================
// Springs and easing
// ============================================================================

#[derive(Debug, Clone, Copy)]
struct Spring {
    x: f32,
    v: f32,
    target: f32,
    k: f32,
    c: f32,
    eps: f32,
}

impl Spring {
    fn new(x: f32, (k, zeta): (f32, f32), eps: f32) -> Self {
        Self {
            x,
            v: 0.0,
            target: x,
            k,
            c: 2.0 * zeta * k.sqrt(),
            eps,
        }
    }

    fn to(&mut self, target: f32) {
        self.target = target;
    }

    fn snap(&mut self, x: f32) {
        self.x = x;
        self.v = 0.0;
        self.target = x;
    }

    fn kick(&mut self, velocity: f32) {
        self.v += velocity;
    }

    /// Semi-implicit Euler with fixed 1/480 s substeps so film and window agree.
    fn step(&mut self, dt: f32) {
        if self.settled() {
            self.x = self.target;
            self.v = 0.0;
            return;
        }
        let n = (dt * 480.0).ceil().max(1.0) as usize;
        let h = dt / n as f32;
        for _ in 0..n {
            let a = -self.k * (self.x - self.target) - self.c * self.v;
            self.v += a * h;
            self.x += self.v * h;
        }
    }

    fn settled(&self) -> bool {
        (self.x - self.target).abs() < self.eps && self.v.abs() < self.eps * 6.0
    }
}

fn unit(preset: (f32, f32)) -> Spring {
    Spring::new(0.0, preset, 0.0008)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn clamp01(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp01((x - e0) / (e1 - e0));
    t * t * (3.0 - 2.0 * t)
}

/// Minimum-jerk profile: how a hand actually reaches for a target.
fn minimum_jerk(u: f32) -> f32 {
    let u = clamp01(u);
    u * u * u * (10.0 - 15.0 * u + 6.0 * u * u)
}

/// 8x8 Bayer threshold in (0, 1), from the recursive `[[4M, 4M+2], [4M+3, 4M+1]]` construction.
fn bayer8(x: u32, y: u32) -> f32 {
    let mut v = 0;
    for bit in 0..3 {
        let quadrant = match ((x >> bit) & 1, (y >> bit) & 1) {
            (0, 0) => 0,
            (1, 0) => 2,
            (0, 1) => 3,
            _ => 1,
        };
        v += quadrant << (2 * (2 - bit));
    }
    (v as f32 + 0.5) / 64.0
}

fn ease_out_cubic(u: f32) -> f32 {
    let u = 1.0 - clamp01(u);
    1.0 - u * u * u
}

fn mix(a: IssColor, b: IssColor, t: f32) -> IssColor {
    let t = clamp01(t);
    let ch = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    IssColor::rgba(ch(a.r, b.r), ch(a.g, b.g), ch(a.b, b.b), ch(a.a, b.a))
}

fn alpha(c: IssColor, a: f32) -> IssColor {
    IssColor::rgba(c.r, c.g, c.b, (f32::from(c.a) * clamp01(a)).round() as u8)
}

fn rgba_css(c: IssColor, a: f32) -> String {
    format!("rgba({},{},{},{:.3})", c.r, c.g, c.b, clamp01(a))
}

/// Runtime Tailwind classes for values that only exist at runtime (layered shadows).
fn runtime_tw(classes: &str) -> IssStyle {
    static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    parse_classes(classes).unwrap_or_else(|e| {
        if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
            eprintln!("runtime classes rejected: {classes}: {}", e.diagnostic());
        }
        style()
    })
}

// ============================================================================
// Application state
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Deck,
    Lens,
    Capsule,
    Closer,
}

#[derive(Debug, Clone, Copy)]
struct Wipe {
    origin: Point,
    started: f32,
    to_dark: bool,
}

#[derive(Debug, Clone, Copy)]
struct CardDrag {
    grab_dx: f32,
    grab_dy: f32,
}

#[derive(Debug, Clone)]
enum Message {
    Frame(Instant),
    PointerMoved(Point),
    PointerPressed,
    PointerReleased,
    PointerLeft,
    Resized(Size),
    Restart,
    ToggleTheme,
}

#[derive(Clone)]
struct Studio {
    size: Size,
    filming: bool,
    clock: f32,
    last_frame: Option<Instant>,

    pointer: Option<Point>,
    pressed: bool,
    cursor_press: Spring,
    cursor_alpha: f32,

    phase: Phase,
    phase_started: f32,

    dark: bool,
    wipe: Option<Wipe>,

    // Beat 1: the pocketed deck.
    sleeve_in: Spring,
    card_rise: [Spring; 4],
    fan: Spring,
    lift: [Spring; 4],
    tilt_x: Spring,
    tilt_y: Spring,
    deck_exit: Spring,
    front_free: bool,
    front_x: Spring,
    front_y: Spring,
    front_press: Spring,
    drag: Option<CardDrag>,

    // Beat 2: the glass lens.
    flip: Spring,
    morph: Spring,
    ticks: Spring,
    knob_in: Spring,
    blur: Spring,
    /// The readout chases the dial value, so digits roll smoothly while the knob tracks the hand.
    readout: Spring,
    knob_drag: bool,
    strata: [Spring; 4],
    toggle_in: Spring,
    toggle_press: Spring,

    // Beat 3: the release capsule.
    lens_exit: Spring,
    /// The wipe waits until the lens has condensed: no live backdrop sits above a wipe.
    capsule_wiped: bool,
    chips: [Spring; 3],
    merge: Spring,
    hold: f32,
    holding: bool,
    hold_ui: Spring,
    pill_press: Spring,
    pill_pop: Spring,
    shipped_at: Option<f32>,
    ship_label: Spring,
    sweep: Spring,

    // Beat 4: the closer.
    capsule_exit: Spring,
    cat_x: Spring,
    cat_y: Spring,
    cat_size: Spring,
    cat_tilt: Spring,
    closer_text: [Spring; 2],

    cat_light: svg::Handle,
    cat_dark: svg::Handle,
}

impl Studio {
    fn interactive() -> (Self, Task<Message>) {
        (Self::new(Size::new(1600.0, 940.0), false), Task::none())
    }

    /// Resets every spring for a fresh run, wiping back to paper if the canvas is carbon.
    fn restart_scene(&mut self, at: f32) {
        let mut fresh = Self::new(self.size, self.filming);
        fresh.clock = self.clock;
        fresh.pointer = self.pointer;
        fresh.dark = self.target_dark();
        fresh.phase_started = at;
        fresh.cat_light = self.cat_light.clone();
        fresh.cat_dark = self.cat_dark.clone();
        *self = fresh;
        if self.dark {
            let origin = self.pointer.unwrap_or(Point::ORIGIN);
            self.start_wipe(origin, false);
        }
    }

    fn new(size: Size, filming: bool) -> Self {
        let handles = (
            svg::Handle::from_memory(CAT_MARK_LIGHT.as_bytes()),
            svg::Handle::from_memory(CAT_MARK_DARK.as_bytes()),
        );
        Self {
            size,
            filming,
            clock: 0.0,
            last_frame: None,
            pointer: None,
            pressed: false,
            cursor_press: unit(motion::PRESS),
            cursor_alpha: 0.0,
            phase: Phase::Deck,
            phase_started: 0.0,
            dark: false,
            wipe: None,
            sleeve_in: unit(motion::HERO),
            card_rise: [unit(motion::HERO); 4],
            fan: unit(motion::WEIGHTED),
            lift: [Spring::new(0.0, motion::WEIGHTED, 0.02); 4],
            tilt_x: Spring::new(0.0, motion::FOLLOW, 0.005),
            tilt_y: Spring::new(0.0, motion::FOLLOW, 0.005),
            deck_exit: unit(motion::HERO),
            front_free: false,
            front_x: Spring::new(0.0, motion::FOLLOW, 0.02),
            front_y: Spring::new(0.0, motion::FOLLOW, 0.02),
            front_press: unit(motion::PRESS),
            drag: None,
            flip: Spring::new(0.0, motion::FLIP, 0.02),
            morph: unit(motion::HERO),
            ticks: unit(motion::REVEAL),
            knob_in: unit(motion::WEIGHTED),
            blur: Spring::new(BLUR_START, motion::FOLLOW, 0.005),
            readout: Spring::new(BLUR_START, (700.0, 1.0), 0.004),
            knob_drag: false,
            strata: [unit(motion::HERO); 4],
            toggle_in: unit(motion::HERO),
            toggle_press: unit(motion::PRESS),
            lens_exit: unit(motion::WEIGHTED),
            capsule_wiped: false,
            chips: [unit(motion::HERO); 3],
            merge: unit(motion::WEIGHTED),
            hold: 0.0,
            holding: false,
            hold_ui: unit(motion::PRESS),
            pill_press: unit(motion::PRESS),
            pill_pop: Spring::new(0.0, (260.0, 0.42), 0.0008),
            shipped_at: None,
            ship_label: unit(motion::WEIGHTED),
            sweep: unit((150.0, 1.0)),
            capsule_exit: unit(motion::HERO),
            cat_x: Spring::new(0.0, motion::HERO, 0.02),
            cat_y: Spring::new(0.0, motion::HERO, 0.02),
            cat_size: Spring::new(PILL_CAT, motion::HERO, 0.02),
            cat_tilt: Spring::new(0.0, (150.0, 0.45), 0.01),
            closer_text: [unit(motion::HERO); 2],
            cat_light: handles.0,
            cat_dark: handles.1,
        }
    }

    // ------------------------------------------------------------------------
    // Interactive plumbing
    // ------------------------------------------------------------------------

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Frame(now) => {
                let dt = match self.last_frame {
                    Some(prev) => now.saturating_duration_since(prev).as_secs_f32(),
                    None => 1.0 / 120.0,
                };
                let dt = if dt > 0.1 {
                    1.0 / 120.0
                } else {
                    dt.min(1.0 / 30.0)
                };
                self.last_frame = Some(now);
                self.step(dt);
            }
            Message::PointerMoved(p) => {
                let stage = Point::new(p.x - self.size.width * 0.5, p.y - self.size.height * 0.5);
                self.pointer_moved(stage);
            }
            Message::PointerPressed => self.pointer_pressed(),
            Message::PointerReleased => self.pointer_released(),
            Message::PointerLeft => {
                self.pointer = None;
                if self.pressed {
                    self.pointer_released();
                }
            }
            Message::Resized(size) => self.size = size,
            Message::Restart => self.restart_scene(self.clock),
            Message::ToggleTheme => {
                if self.phase == Phase::Lens {
                    // The dial's own Carbon toggle: the lens condenses before the canvas wipes.
                    self.enter_capsule();
                } else {
                    let origin = self.pointer.unwrap_or(Point::ORIGIN);
                    let to_dark = !self.target_dark();
                    self.start_wipe(origin, to_dark);
                }
            }
        }
        if !self.is_animating() {
            self.last_frame = None;
        }
        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        let input = event::listen_with(|event, _status, _window| match event {
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                Some(Message::PointerMoved(position))
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                Some(Message::PointerPressed)
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                Some(Message::PointerReleased)
            }
            Event::Mouse(mouse::Event::CursorLeft) => Some(Message::PointerLeft),
            Event::Window(window::Event::Resized(size)) => Some(Message::Resized(size)),
            Event::Window(window::Event::Opened { size, .. }) => Some(Message::Resized(size)),
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => match key.as_ref() {
                Key::Character("r") => Some(Message::Restart),
                Key::Character("t") => Some(Message::ToggleTheme),
                _ => None,
            },
            _ => None,
        });
        if self.is_animating() {
            Subscription::batch([input, window::frames().map(Message::Frame)])
        } else {
            input
        }
    }

    fn iced_theme(&self) -> Theme {
        if self.target_dark() {
            Theme::Dark
        } else {
            Theme::Light
        }
    }

    // ------------------------------------------------------------------------
    // Theme and wipe
    // ------------------------------------------------------------------------

    fn target_dark(&self) -> bool {
        self.wipe.map_or(self.dark, |w| w.to_dark)
    }

    fn start_wipe(&mut self, origin: Point, to_dark: bool) {
        if let Some(w) = self.wipe {
            self.dark = w.to_dark;
        }
        if self.dark == to_dark {
            self.wipe = None;
            return;
        }
        self.wipe = Some(Wipe {
            origin,
            started: self.clock,
            to_dark,
        });
    }

    /// Radius of the middle of the dithered wipe band, from the press point outward.
    fn wipe_radius(&self, w: &Wipe) -> f32 {
        let hw = self.size.width * 0.5;
        let hh = self.size.height * 0.5;
        let far = [(-hw, -hh), (hw, -hh), (-hw, hh), (hw, hh)]
            .iter()
            .map(|&(x, y)| ((x - w.origin.x).powi(2) + (y - w.origin.y).powi(2)).sqrt())
            .fold(0.0_f32, f32::max);
        let u = (self.clock - w.started) / WIPE_SECONDS;
        (far + WIPE_BAND) * ease_out_cubic(u)
    }

    /// How dark the canvas is at `p`: 0 on paper, 1 on carbon, feathered across the wipe edge.
    fn darkness_at(&self, p: Point) -> f32 {
        match self.wipe {
            None => {
                if self.dark {
                    1.0
                } else {
                    0.0
                }
            }
            Some(w) => {
                let r = self.wipe_radius(&w);
                let d = ((p.x - w.origin.x).powi(2) + (p.y - w.origin.y).powi(2)).sqrt();
                let inside = 1.0 - smoothstep(r - WIPE_BAND * 0.5, r + WIPE_BAND * 0.5, d);
                if w.to_dark { inside } else { 1.0 - inside }
            }
        }
    }

    // ------------------------------------------------------------------------
    // Pointer input (shared by the window and the scripted film cursor)
    // ------------------------------------------------------------------------

    fn pointer_moved(&mut self, p: Point) {
        self.pointer = Some(p);
        if let Some(drag) = self.drag {
            let rest_y = self.front_rest_center().1;
            let raw_y = p.y + drag.grab_dy;
            let y = if raw_y > rest_y {
                rest_y + (raw_y - rest_y) * 0.25
            } else {
                raw_y
            };
            let x = (p.x + drag.grab_dx) * 0.55;
            self.front_x.to(x);
            self.front_y.to(y);
        }
        if self.knob_drag {
            self.blur.snap(self.value_from_pointer(p));
        }
    }

    fn pointer_pressed(&mut self) {
        let Some(p) = self.pointer else {
            return;
        };
        self.pressed = true;
        self.cursor_press.to(1.0);
        match self.phase {
            Phase::Deck => {
                if self.sleeve_in.x > 0.9 && self.front_hit(p) {
                    let (cx, cy) = self.front_layout_center();
                    self.front_free = true;
                    self.front_x.snap(cx);
                    self.front_y.snap(cy);
                    self.drag = Some(CardDrag {
                        grab_dx: cx - p.x,
                        grab_dy: cy - p.y,
                    });
                    self.front_press.to(1.0);
                }
            }
            Phase::Lens => {
                if self.knob_in.x > 0.6 && self.dial_ring_hit(p) {
                    self.knob_drag = true;
                    self.blur.to(self.value_from_pointer(p));
                } else if self.toggle_in.x > 0.8 && self.toggle_hit(p) {
                    self.toggle_press.to(1.0);
                    self.enter_capsule();
                }
            }
            Phase::Capsule => {
                if self.shipped_at.is_none() && self.merge.x > 0.8 && self.pill_hit(p) {
                    self.holding = true;
                    self.pill_press.to(1.0);
                    self.hold_ui.to(1.0);
                }
            }
            Phase::Closer => {
                if self.clock - self.phase_started > 1.4 {
                    self.restart_scene(self.clock);
                }
            }
        }
    }

    fn pointer_released(&mut self) {
        self.pressed = false;
        self.cursor_press.to(0.0);
        self.toggle_press.to(0.0);
        if self.drag.take().is_some() {
            self.front_press.to(0.0);
            let lifted = self.front_rest_center().1 - self.front_y.x;
            if lifted > 150.0 {
                self.enter_lens();
            } else {
                let (rx, ry) = self.front_rest_center();
                self.front_x.to(rx);
                self.front_y.to(ry);
            }
        }
        if self.knob_drag {
            // Detent: the dial settles on a whole pixel value.
            self.blur.to(self.blur.x.round());
        }
        self.knob_drag = false;
        if self.holding {
            self.holding = false;
            self.pill_press.to(0.0);
            if self.shipped_at.is_none() {
                self.hold_ui.to(0.0);
            }
        }
    }

    fn enter_lens(&mut self) {
        self.phase = Phase::Lens;
        self.phase_started = self.clock;
        self.front_x.to(0.0);
        self.front_y.to(LENS_Y);
        self.front_x = Spring {
            k: motion::WEIGHTED.0,
            c: 2.0 * motion::WEIGHTED.1 * motion::WEIGHTED.0.sqrt(),
            ..self.front_x
        };
        self.front_y = Spring {
            k: motion::WEIGHTED.0,
            c: 2.0 * motion::WEIGHTED.1 * motion::WEIGHTED.0.sqrt(),
            ..self.front_y
        };
        self.fan.to(0.0);
        self.tilt_x.to(0.0);
        self.tilt_y.to(0.0);
        self.deck_exit.to(1.0);
        self.flip.to(180.0);
    }

    fn enter_capsule(&mut self) {
        self.phase = Phase::Capsule;
        self.phase_started = self.clock;
        self.knob_drag = false;
        self.capsule_wiped = false;
    }

    fn enter_closer(&mut self) {
        self.phase = Phase::Closer;
        self.phase_started = self.clock;
        let (cx, cy) = self.pill_cat_center();
        self.cat_x.snap(cx);
        self.cat_y.snap(cy);
        self.cat_size.snap(PILL_CAT);
        self.cat_x.to(0.0);
        self.cat_y.to(CLOSER_CAT_Y);
        self.cat_size.to(CLOSER_CAT);
        self.cat_tilt.kick(-70.0);
        self.capsule_exit.to(1.0);
    }

    // ------------------------------------------------------------------------
    // Physics and choreography
    // ------------------------------------------------------------------------

    fn step(&mut self, dt: f32) {
        self.clock += dt;
        let since = self.clock - self.phase_started;

        if let Some(w) = self.wipe
            && self.clock - w.started >= WIPE_SECONDS
        {
            self.dark = w.to_dark;
            self.wipe = None;
        }

        match self.phase {
            Phase::Deck => {
                if since >= 0.06 {
                    self.sleeve_in.to(1.0);
                }
                for i in 0..4 {
                    if since >= 0.26 + 0.075 * i as f32 {
                        self.card_rise[i].to(1.0);
                    }
                }
                self.update_deck_hover();
            }
            Phase::Lens => {
                for i in 0..4 {
                    if since >= 0.02 + 0.07 * i as f32 {
                        self.strata[i].to(1.0);
                    }
                }
                if self.flip.x > 150.0 {
                    self.morph.to(1.0);
                }
                if self.morph.x > 0.45 {
                    self.ticks.to(1.0);
                }
                if self.ticks.x > 0.75 {
                    self.knob_in.to(1.0);
                }
                if self.ticks.x > 0.85 {
                    self.toggle_in.to(1.0);
                }
            }
            Phase::Capsule => {
                if since >= 0.02 {
                    self.lens_exit.to(1.0);
                    self.toggle_in.to(0.0);
                }
                if since >= 0.14 && !self.capsule_wiped {
                    self.capsule_wiped = true;
                    self.start_wipe(Point::new(0.0, TOGGLE_Y), true);
                }
                for i in 0..3 {
                    if since >= 0.30 + 0.06 * i as f32 {
                        self.chips[i].to(1.0);
                    }
                }
                if since >= 0.92 {
                    self.merge.to(1.0);
                }
                self.step_hold(dt);
            }
            Phase::Closer => {
                if since >= 0.22 {
                    self.closer_text[0].to(1.0);
                }
                if since >= 0.34 {
                    self.closer_text[1].to(1.0);
                }
            }
        }

        self.readout.to(self.blur.x);
        for s in self.springs_mut() {
            s.step(dt);
        }

        if self.front_free && self.phase == Phase::Deck && self.drag.is_none() {
            let (rx, ry) = self.front_rest_center();
            if (self.front_x.x - rx).abs() < 0.5 && (self.front_y.x - ry).abs() < 0.5 {
                self.front_free = false;
            }
        }
    }

    fn step_hold(&mut self, dt: f32) {
        if self.shipped_at.is_some() {
            let since_ship = self.clock - self.shipped_at.unwrap_or(self.clock);
            if since_ship >= 0.12 {
                self.ship_label.to(1.0);
            }
            if since_ship >= 0.22 {
                self.sweep.to(1.0);
            }
            if since_ship >= 1.10 {
                self.enter_closer();
            }
            return;
        }
        if self.holding {
            self.hold = (self.hold + dt / HOLD_SECONDS).min(1.0);
            if self.hold >= 1.0 {
                self.shipped_at = Some(self.clock);
                self.pill_press.to(0.0);
                self.pill_pop.kick(5.5);
            }
        } else if self.hold > 0.0 {
            self.hold = (self.hold - dt / 0.28).max(0.0);
        }
    }

    fn update_deck_hover(&mut self) {
        if self.drag.is_some() {
            for l in &mut self.lift {
                l.to(0.0);
            }
            self.tilt_x.to(0.0);
            self.tilt_y.to(0.0);
            return;
        }
        let hover = self.pointer.filter(|p| self.deck_hit(*p));
        match hover {
            Some(p) => {
                self.fan.to(1.0);
                let nx = (p.x / 300.0).clamp(-1.0, 1.0);
                let ny = ((p.y - DECK_PIVOT_Y) / 280.0).clamp(-1.0, 1.0);
                self.tilt_y.to(nx * 7.0);
                self.tilt_x.to(-ny * 5.5);
                let hovered = self.hovered_card(p);
                for (i, l) in self.lift.iter_mut().enumerate() {
                    l.to(if Some(i) == hovered { 16.0 } else { 0.0 });
                }
            }
            None => {
                self.fan.to(0.0);
                self.tilt_x.to(0.0);
                self.tilt_y.to(0.0);
                for l in &mut self.lift {
                    l.to(0.0);
                }
            }
        }
    }

    fn is_animating(&self) -> bool {
        if self.wipe.is_some() || self.holding || self.hold > 0.0 && self.shipped_at.is_none() {
            return true;
        }
        if self.shipped_at.is_some() && self.phase == Phase::Capsule {
            return true;
        }
        let pending_cues = match self.phase {
            Phase::Deck => self.card_rise[3].target < 1.0,
            Phase::Lens => self.toggle_in.target < 1.0,
            Phase::Capsule => self.merge.target < 1.0,
            Phase::Closer => self.closer_text[1].target < 1.0,
        };
        if pending_cues {
            return true;
        }
        let mut probe = self.clone();
        probe.springs_mut().iter().any(|s| !s.settled())
    }

    /// Every spring in the scene, so stepping and idle detection never miss one.
    fn springs_mut(&mut self) -> Vec<&mut Spring> {
        let mut all: Vec<&mut Spring> = vec![
            &mut self.cursor_press,
            &mut self.sleeve_in,
            &mut self.fan,
            &mut self.tilt_x,
            &mut self.tilt_y,
            &mut self.deck_exit,
            &mut self.front_x,
            &mut self.front_y,
            &mut self.front_press,
            &mut self.flip,
            &mut self.morph,
            &mut self.ticks,
            &mut self.knob_in,
            &mut self.blur,
            &mut self.readout,
            &mut self.toggle_in,
            &mut self.toggle_press,
            &mut self.lens_exit,
            &mut self.merge,
            &mut self.hold_ui,
            &mut self.pill_press,
            &mut self.pill_pop,
            &mut self.ship_label,
            &mut self.sweep,
            &mut self.capsule_exit,
            &mut self.cat_x,
            &mut self.cat_y,
            &mut self.cat_size,
            &mut self.cat_tilt,
        ];
        all.extend(self.card_rise.iter_mut());
        all.extend(self.lift.iter_mut());
        all.extend(self.strata.iter_mut());
        all.extend(self.chips.iter_mut());
        all.extend(self.closer_text.iter_mut());
        all
    }

    // ------------------------------------------------------------------------
    // Layout queries and hit tests (stage space)
    // ------------------------------------------------------------------------

    fn sleeve_offset(&self) -> f32 {
        (1.0 - self.sleeve_in.x) * 72.0 + self.deck_exit.x * 120.0
    }

    fn card_peek(&self, i: usize) -> f32 {
        let peek = lerp(PEEK_REST[i], PEEK_FAN[i], self.fan.x) + self.lift[i].x;
        let risen = lerp(PEEK_POCKETED, peek, self.card_rise[i].x);
        lerp(risen, PEEK_POCKETED, self.deck_exit.x)
    }

    fn card_top(&self, i: usize) -> f32 {
        MOUTH_Y + self.sleeve_offset() - self.card_peek(i)
    }

    fn front_layout_center(&self) -> (f32, f32) {
        (0.0, self.card_top(3) + CARD_H * 0.5)
    }

    fn front_rest_center(&self) -> (f32, f32) {
        let peek = lerp(PEEK_REST[3], PEEK_FAN[3], self.fan.target);
        (0.0, MOUTH_Y - peek + CARD_H * 0.5)
    }

    fn front_center(&self) -> (f32, f32) {
        if self.front_free {
            (self.front_x.x, self.front_y.x)
        } else {
            self.front_layout_center()
        }
    }

    fn deck_hit(&self, p: Point) -> bool {
        p.x.abs() < SLEEVE_W * 0.5 + 10.0
            && p.y > MOUTH_Y - PEEK_FAN[0] - 20.0
            && p.y < MOUTH_Y + SLEEVE_H + 10.0
    }

    fn hovered_card(&self, p: Point) -> Option<usize> {
        if p.y > MOUTH_Y + 8.0 {
            return None;
        }
        (0..4)
            .rev()
            .find(|&i| p.y >= self.card_top(i) && p.x.abs() < CARD_W[i] * 0.5)
    }

    fn front_hit(&self, p: Point) -> bool {
        let top = self.card_top(3);
        p.x.abs() < CARD_W[3] * 0.5 && p.y >= top - 6.0 && p.y <= MOUTH_Y + 24.0
    }

    fn dial_ring_hit(&self, p: Point) -> bool {
        let r = ((p.x).powi(2) + (p.y - LENS_Y).powi(2)).sqrt();
        r > DISC_D * 0.5 - 30.0 && r < KNOB_R + 46.0
    }

    fn toggle_hit(&self, p: Point) -> bool {
        p.x.abs() < TOGGLE_W * 0.5 + 6.0 && (p.y - TOGGLE_Y).abs() < TOGGLE_H * 0.5 + 6.0
    }

    fn pill_hit(&self, p: Point) -> bool {
        p.x.abs() < PILL_W * 0.5 && p.y.abs() < PILL_H * 0.5 + 4.0
    }

    /// Dial value (blur in px, one tick per px) from the pointer angle, 0 at twelve o'clock.
    fn value_from_pointer(&self, p: Point) -> f32 {
        let a = (p.y - LENS_Y).atan2(p.x).to_degrees();
        let from_top = (a + 90.0).rem_euclid(360.0);
        (from_top / 6.0).clamp(2.0, 58.0)
    }

    fn pill_cat_center(&self) -> (f32, f32) {
        (-PILL_W * 0.5 + 32.0 + PILL_CAT * 0.5, 0.0)
    }

    // ------------------------------------------------------------------------
    // View
    // ------------------------------------------------------------------------

    fn view(&self) -> Element<'_, Message> {
        let mut layers: Vec<Element<'_, Message>> = Vec::with_capacity(64);
        layers.push(self.ground());
        self.push_wipe(&mut layers);
        self.push_strata(&mut layers);
        self.push_deck(&mut layers);
        self.push_lens(&mut layers);
        self.push_toggle(&mut layers);
        self.push_capsule(&mut layers);
        self.push_sparks(&mut layers);
        self.push_closer(&mut layers);
        if self.filming {
            self.push_cursor(&mut layers);
        }
        stack_tw(
            layers,
            style()
                .relative()
                .w_full()
                .h_full()
                .overflow_hidden()
                .perspective_px(1700.0)
                .perspective_origin(BgCoord::Percent(50.0), BgCoord::Percent(50.0)),
        )
    }

    /// Absolute box centered at stage point `(cx, cy)`.
    fn at(&self, cx: f32, cy: f32, w: f32, h: f32) -> IssStyle {
        style()
            .absolute()
            .left_px(self.size.width * 0.5 + cx - w * 0.5)
            .top_px(self.size.height * 0.5 + cy - h * 0.5)
            .w_px(w)
            .h_px(h)
    }

    fn ground(&self) -> Element<'_, Message> {
        let base = if self.wipe.map_or(self.dark, |w| !w.to_dark) {
            CARBON
        } else {
            PAPER
        };
        box_tw(Space::new(), style().absolute().inset_0().bg(base))
    }

    /// The incoming ground grows from the press point: a crisp masked circle for the body and
    /// an ordered-dither band for the front, with accent cells riding the threshold edge.
    fn push_wipe<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        use std::fmt::Write as _;
        let Some(w) = self.wipe else {
            return;
        };
        let r = self.wipe_radius(&w);
        let half = WIPE_BAND * 0.5;
        let color = if w.to_dark { CARBON } else { PAPER };
        let ox = self.size.width * 0.5 + w.origin.x;
        let oy = self.size.height * 0.5 + w.origin.y;

        // The body ends where the band starts; the band's first row of cells overlaps it, so
        // the boundary is owned by the dither and no smooth arc or paper sliver shows.
        let body_r = r - half;
        if body_r > 0.0 {
            layers.push(box_tw(
                Space::new(),
                style()
                    .absolute()
                    .inset_0()
                    .bg(color)
                    .mask_radial()
                    .mask_circle()
                    .mask_radial_at(BgCoord::Px(ox), BgCoord::Px(oy))
                    .mask_radial_from_px((body_r - 0.75).max(0.0))
                    .mask_radial_to_px(body_r + 0.75),
            ));
        }

        // Cells are batched into 240 x 216 tiles (30 x 27 cells): one small path per tile and
        // color keeps each raster cheap, where one full-frame scene would not draw at all.
        const TILE_COLS: u32 = 30;
        const TILE_ROWS: u32 = 27;
        let cols = (self.size.width / WIPE_CELL).ceil() as u32;
        let rows = (self.size.height / WIPE_CELL).ceil() as u32;
        let tiles_x = cols.div_ceil(TILE_COLS);
        let tiles_y = rows.div_ceil(TILE_ROWS);
        let mut tiles: Vec<(String, String)> =
            vec![(String::new(), String::new()); (tiles_x * tiles_y) as usize];
        let inner = r - half;
        let outer = r + half;
        for cy in 0..rows {
            for cx in 0..cols {
                let x = cx as f32 * WIPE_CELL;
                let y = cy as f32 * WIPE_CELL;
                let d = (x + WIPE_CELL * 0.5 - ox).hypot(y + WIPE_CELL * 0.5 - oy);
                if d < inner - WIPE_CELL || d > outer {
                    continue;
                }
                let f = (outer - d) / WIPE_BAND;
                let threshold = bayer8(cx, cy);
                // The last few percent of the band are solid, so no stray hole sits on the body edge.
                let f = if f > 0.96 { 1.0 } else { f };
                if f < 1.0 && threshold >= f {
                    continue;
                }
                let tile = &mut tiles[((cy / TILE_ROWS) * tiles_x + cx / TILE_COLS) as usize];
                let lx = (cx % TILE_COLS) as f32 * WIPE_CELL;
                let ly = (cy % TILE_ROWS) as f32 * WIPE_CELL;
                if f < 1.0 && f - threshold < WIPE_FRONT {
                    let inset = WIPE_CELL - 2.0;
                    let _ = write!(
                        tile.1,
                        "M{} {}h{inset}v{inset}h-{inset}Z",
                        lx + 1.0,
                        ly + 1.0
                    );
                } else {
                    let c = WIPE_CELL;
                    let _ = write!(tile.0, "M{lx} {ly}h{c}v{c}h-{c}Z");
                }
            }
        }
        let tw = TILE_COLS as f32 * WIPE_CELL;
        let th = TILE_ROWS as f32 * WIPE_CELL;
        for (i, (solid, edge)) in tiles.into_iter().enumerate() {
            let left = (i as u32 % tiles_x) as f32 * tw;
            let top = (i as u32 / tiles_x) as f32 * th;
            for (path, fill) in [(solid, color), (edge, AMBER)] {
                if !path.is_empty() {
                    layers.push(svg_tw(
                        SvgScene::new(tw, th).path(path),
                        style()
                            .absolute()
                            .left_px(left)
                            .top_px(top)
                            .w_px(tw)
                            .h_px(th)
                            .fill(fill),
                    ));
                }
            }
        }
    }

    // --- Beat 1: deck -------------------------------------------------------

    fn deck_opacity(&self) -> f32 {
        clamp01(self.sleeve_in.x * 1.4) * (1.0 - smoothstep(0.2, 0.6, self.deck_exit.x))
    }

    /// Pocketed cards show only behind an opaque sleeve, and leave before it fades,
    /// so nothing ever ghosts through a translucent pocket.
    fn pocket_opacity(&self) -> f32 {
        smoothstep(0.55, 0.95, clamp01(self.sleeve_in.x * 1.4))
            * (1.0 - smoothstep(0.0, 0.3, self.deck_exit.x))
    }

    /// Tilt every deck element around one shared pivot so the deck reads as one 3D object.
    fn deck_tilt(&self, left: f32, top: f32) -> IssStyle {
        let pivot_x = self.size.width * 0.5;
        let pivot_y = self.size.height * 0.5 + DECK_PIVOT_Y + self.sleeve_offset();
        let mut s = style();
        if self.tilt_x.x.abs() > 0.01 || self.tilt_y.x.abs() > 0.01 {
            s = s
                .rotate_x(self.tilt_x.x)
                .rotate_y(self.tilt_y.x)
                .origin(BgCoord::Px(pivot_x - left), BgCoord::Px(pivot_y - top));
        }
        s
    }

    fn push_deck<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        let opacity = self.deck_opacity();
        if opacity <= 0.002 {
            if self.phase != Phase::Deck {
                self.push_front_card(layers);
            }
            return;
        }
        let pocket = self.pocket_opacity();
        if pocket > 0.002 {
            for i in 0..3 {
                layers.push(self.deck_card(i, pocket));
            }
        }
        let front_above_sleeve = self.front_free && {
            let (_, cy) = self.front_center();
            cy + CARD_H * 0.5 < MOUTH_Y + self.sleeve_offset() + 4.0
        };
        if !front_above_sleeve && self.phase == Phase::Deck {
            self.push_front_card(layers);
        }
        layers.push(self.sleeve(opacity));
        if front_above_sleeve || self.phase != Phase::Deck {
            self.push_front_card(layers);
        }
    }

    fn deck_card(&self, i: usize, opacity: f32) -> Element<'_, Message> {
        let (label, readout, bg, ink) = match i {
            0 => ("Motion", "0.62 s".to_owned(), ICE, ICE_INK),
            1 => ("Color", "#F59E0B".to_owned(), AMBER, AMBER_INK),
            _ => (
                "Depth",
                format!("{:.1}°", self.tilt_x.x.hypot(self.tilt_y.x)),
                VERMILION,
                VERMILION_INK,
            ),
        };
        let w = CARD_W[i];
        let top = self.card_top(i);
        let cy = top + CARD_H * 0.5;
        let left = self.size.width * 0.5 - w * 0.5;
        let abs_top = self.size.height * 0.5 + top;
        let strip = row_tw(
            [
                text_tw(
                    label,
                    tw!("text-[17px] font-semibold tracking-tight whitespace-nowrap")
                        .merge(style().text_color(ink)),
                )
                .into(),
                text_tw(
                    readout,
                    tw!("text-[15px] font-medium tabular-nums whitespace-nowrap")
                        .merge(style().text_color(alpha(ink, 0.72))),
                )
                .into(),
            ],
            tw!("w-full items-center justify-between px-6 pt-[15px]"),
        );
        box_tw(
            strip,
            tw!("rounded-[30px] \
                 shadow-[0_-1px_0_rgba(20,22,25,0.05),0_-10px_24px_-12px_rgba(20,22,25,0.28)] \
                 inset-shadow-[0_1px_0_rgba(255,255,255,0.32)]")
            .merge(
                self.at(0.0, cy, w, CARD_H)
                    .bg(bg)
                    .opacity_f32(opacity)
                    .merge(self.deck_tilt(left, abs_top)),
            ),
        )
    }

    fn sleeve(&self, opacity: f32) -> Element<'_, Message> {
        let off = self.sleeve_offset();
        let cy = MOUTH_Y + off + SLEEVE_H * 0.5;
        let left = self.size.width * 0.5 - SLEEVE_W * 0.5;
        let top = self.size.height * 0.5 + MOUTH_Y + off;
        // Leaving, the sleeve drops back in depth: it shrinks and defocuses as it fades.
        let scale = lerp(0.95, 1.0, self.sleeve_in.x) * lerp(1.0, 0.9, self.deck_exit.x);
        let brand = row_tw(
            [
                text_tw(
                    "iss",
                    tw!("text-[20px] font-semibold tracking-tight")
                        .merge(style().text_color(SLEEVE_INK)),
                )
                .into(),
                text_tw(
                    "studio deck",
                    tw!("text-[15px] font-medium").merge(style().text_color(SLEEVE_INK)),
                )
                .into(),
            ],
            tw!("items-baseline gap-2"),
        );
        let face = col_tw(
            [
                box_tw(Space::new(), tw!("flex-1")),
                row_tw(
                    [
                        brand,
                        text_tw(
                            "0.3.0",
                            tw!("text-[15px] font-medium tabular-nums")
                                .merge(style().text_color(SLEEVE_INK)),
                        )
                        .into(),
                    ],
                    tw!("w-full items-center justify-between"),
                ),
            ],
            tw!("w-full h-full px-8 pb-7"),
        );
        // Graphite pocket: a lit lip, a shadowed mouth, and three concentric drop shadows.
        let mut s = tw!(
            "rounded-[44px] bg-linear-to-b bg-origin-border \
             shadow-[0_1px_2px_rgba(20,22,25,0.16),0_16px_30px_-12px_rgba(20,22,25,0.34),0_48px_90px_-34px_rgba(20,22,25,0.42)] \
             inset-shadow-[0_1px_0_rgba(255,255,255,0.13),0_18px_20px_-18px_rgba(0,0,0,0.70)]"
        )
        .merge(
            self.at(0.0, cy, SLEEVE_W, SLEEVE_H)
                .from_color(SLEEVE_TOP)
                .to_color(SLEEVE_BOTTOM)
                .opacity_f32(opacity),
        )
        .merge(self.deck_tilt(left, top));
        if (scale - 1.0).abs() > 0.0005 {
            s = s.merge(style().scale_factor(scale));
        }
        if self.deck_exit.x > 0.02 {
            s = s.merge(style().blur_px(self.deck_exit.x * 16.0));
        }
        box_tw(face, s)
    }

    fn push_front_card<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        let (cx, cy) = self.front_center();
        if self.phase == Phase::Capsule && self.merge.x > 0.999 {
            return;
        }
        if self.phase == Phase::Closer {
            return;
        }
        // Two faces share one card: porcelain until 90 degrees, frosted glass after.
        let angle = self.flip.x;
        if angle < 90.0 {
            layers.push(self.front_face(cx, cy, angle));
        } else {
            layers.push(self.glass_face(cx, cy, angle - 180.0));
        }
    }

    fn front_face(&self, cx: f32, cy: f32, angle: f32) -> Element<'_, Message> {
        let w = CARD_W[3];
        let opacity = if self.phase == Phase::Deck && !self.front_free {
            self.pocket_opacity()
        } else {
            1.0
        };
        let press = 1.0 - 0.02 * self.front_press.x;
        let lifted_from_deck = self.phase == Phase::Deck && !self.front_free;
        let left = self.size.width * 0.5 + cx - w * 0.5;
        let top = self.size.height * 0.5 + cy - CARD_H * 0.5;
        let content = col_tw(
            [
                row_tw(
                    [
                        text_tw(
                            "Glass",
                            tw!("text-[17px] font-semibold tracking-tight whitespace-nowrap text-[#141619]"),
                        )
                        .into(),
                        text_tw(
                            format!("{:.0} px", self.blur.x),
                            tw!("text-[15px] font-medium tabular-nums whitespace-nowrap text-[#5A606A]"),
                        )
                        .into(),
                    ],
                    tw!("w-full items-center justify-between"),
                ),
                box_tw(Space::new(), tw!("flex-1")),
                row_tw(
                    [
                        box_tw(
                            Space::new(),
                            tw!("w-[10px] h-[10px] rounded-full bg-[#38BDF8]"),
                        ),
                        text_tw(
                            "Pull to look through",
                            tw!("text-[15px] font-medium whitespace-nowrap text-[#5A606A]"),
                        )
                        .into(),
                    ],
                    tw!("items-center gap-2.5"),
                ),
            ],
            tw!("w-full h-full px-6 pt-[15px] pb-6"),
        );
        let mut s = tw!(
            "rounded-[30px] bg-[#FAF9F6] \
             shadow-[0_-1px_0_rgba(20,22,25,0.05),0_-10px_24px_-12px_rgba(20,22,25,0.24),0_24px_48px_-18px_rgba(20,22,25,0.22)] \
             inset-shadow-[0_1px_0_rgba(255,255,255,0.9)]"
        )
        .merge(self.at(cx, cy, w, CARD_H).opacity_f32(opacity));
        if lifted_from_deck {
            s = s.merge(self.deck_tilt(left, top));
        } else if angle.abs() > 0.05 || (press - 1.0).abs() > 0.0005 {
            s = s.merge(style().rotate_y(angle).scale_factor(press));
        }
        box_tw(content, s)
    }

    fn glass_face(&self, cx: f32, cy: f32, angle: f32) -> Element<'_, Message> {
        let m = self.morph.x;
        let exit = self.lens_exit.x;
        let merge = self.merge.x;

        // Card to disc, then disc to the "Glass" chip, then chip into the release pill.
        let mut w = lerp(CARD_W[3], DISC_D, m);
        let mut h = lerp(CARD_H, DISC_D, m);
        let mut radius = lerp(CARD_R, DISC_D * 0.5, m);
        let mut x = cx;
        let mut y = cy;
        if exit > 0.0 {
            w = lerp(w, CHIP_W, exit);
            h = lerp(h, CHIP_H, exit);
            radius = lerp(radius, CHIP_H * 0.5, exit);
            x = lerp(x, CHIP_X[3], exit);
            y = lerp(y, 0.0, exit);
        }
        if merge > 0.0 {
            w = lerp(w, PILL_W, merge);
            h = lerp(h, PILL_H, merge);
            radius = lerp(radius, PILL_H * 0.5, merge);
            x = lerp(x, 0.0, merge);
        }

        let dark = self.darkness_at(Point::new(x, y));
        // Leaving the dial, the glass condenses into a solid chip instead of smearing the bands.
        let condense = smoothstep(0.12, 0.45, exit);
        let blur = self.blur.x.max(0.0) * (1.0 - condense);
        // The glass smokes to the carbon tint first, so condensing never flashes white.
        let dark = dark.max(smoothstep(0.0, 0.16, exit));
        let readout_alpha = clamp01(1.0 - exit * 3.0);
        let chip_alpha = smoothstep(0.55, 0.95, exit) * (1.0 - smoothstep(0.1, 0.5, merge));

        let top_tint = mix(
            IssColor::rgba(255, 255, 255, 92),
            IssColor::rgba(36, 39, 47, 150),
            dark,
        );
        let bottom_tint = mix(
            IssColor::rgba(255, 255, 255, 30),
            IssColor::rgba(25, 27, 32, 130),
            dark,
        );
        let solid = condense.max(smoothstep(0.2, 0.9, merge));
        let top_tint = mix(top_tint, CARBON_RAISED, solid);
        let bottom_tint = mix(bottom_tint, CARBON_RAISED, solid);
        let rim = mix(
            IssColor::rgba(255, 255, 255, 170),
            alpha(CARBON_HAIRLINE, 0.9),
            dark,
        );
        let ink = mix(PAPER_INK, CARBON_INK, dark);
        let muted = mix(PAPER_MUTED, CARBON_MUTED, dark);

        let readout = col_tw(
            [
                text_tw(
                    "Backdrop blur",
                    tw!("text-[16px] font-medium whitespace-nowrap")
                        .merge(style().text_color(muted)),
                )
                .into(),
                row_tw(
                    [
                        rolling_number(self.readout.x.max(0.0), 2, 92.0, ink),
                        box_tw(
                            text_tw(
                                "px",
                                tw!("text-[28px] font-medium").merge(style().text_color(muted)),
                            ),
                            tw!("pb-[18px]"),
                        ),
                    ],
                    tw!("items-end gap-1.5"),
                ),
            ],
            tw!("items-center gap-1"),
        );
        let chip = row_tw(
            [
                box_tw(
                    Space::new(),
                    tw!(
                        "w-[12px] h-[12px] rounded-full bg-[#E9F7FE] shadow-[0_0_0_3px_rgba(56,189,248,0.35)]"
                    ),
                ),
                text_tw(
                    "Glass",
                    tw!("text-[17px] font-semibold tracking-tight whitespace-nowrap")
                        .merge(style().text_color(CARBON_INK)),
                )
                .into(),
            ],
            tw!("items-center gap-2.5"),
        );
        let content = stack_tw(
            [
                box_tw(
                    readout,
                    style()
                        .absolute()
                        .inset_0()
                        .items_center()
                        .justify_center()
                        .opacity_f32(readout_alpha),
                ),
                box_tw(
                    chip,
                    style()
                        .absolute()
                        .inset_0()
                        .items_center()
                        .justify_center()
                        .opacity_f32(chip_alpha),
                ),
            ],
            tw!("relative w-full h-full"),
        );

        let lift_shadow = runtime_tw(&format!(
            "shadow-[0_1px_2px_{},0_18px_36px_-12px_{},0_48px_90px_-36px_{}]",
            rgba_css(PAPER_INK, 0.08 * (1.0 - dark)),
            rgba_css(PAPER_INK, 0.20 * (1.0 - dark) + 0.45 * dark),
            rgba_css(PAPER_INK, 0.26 * (1.0 - dark) + 0.55 * dark),
        ));
        let mut s = style()
            .merge(lift_shadow)
            .merge(tw!("bg-linear-to-b bg-origin-border border-[1px]"))
            .merge(
                self.at(x, y, w, h)
                    .rounded_px(radius)
                    .from_color(top_tint)
                    .to_color(bottom_tint)
                    .border_color(rim),
            );
        if blur > 0.25 {
            s = s.merge(
                style()
                    .backdrop_blur_px(blur)
                    .backdrop_saturate_factor(1.45),
            );
        }
        if angle.abs() > 0.05 {
            s = s.merge(style().rotate_y(angle));
        }
        box_tw(content, s)
    }

    // --- Beat 2: strata, dial, toggle --------------------------------------

    fn strata_rect(&self, i: usize) -> (f32, f32, f32, f32, IssColor) {
        // Crisp geometric bands behind the lens: (cx, cy, w, h, color).
        match i {
            0 => (-74.0, LENS_Y - 132.0, 760.0, 96.0, ICE),
            1 => (118.0, LENS_Y - 18.0, 620.0, 96.0, AMBER),
            2 => (-46.0, LENS_Y + 96.0, 700.0, 96.0, VERMILION),
            _ => (164.0, LENS_Y + 210.0, 380.0, 96.0, PAPER_INK),
        }
    }

    fn push_strata<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        for (i, band) in self.strata.iter().enumerate() {
            let s = band.x;
            if s <= 0.002 {
                continue;
            }
            let (bx, by, bw, bh, color) = self.strata_rect(i);
            let dir = if i % 2 == 0 { -1.0 } else { 1.0 };
            let mut x = bx + dir * (1.0 - s) * 280.0;
            let mut y = by;
            let mut w = bw;
            let mut h = bh;
            let mut opacity = clamp01(s * 6.0);
            let mut fill = color;
            let mut label_alpha = 0.0;
            if i == 3 {
                opacity *= 1.0 - smoothstep(0.0, 0.6, self.lens_exit.x);
            } else {
                let c = self.chips[i].x;
                let merge = self.merge.x;
                if c > 0.0 {
                    x = lerp(x, CHIP_X[i], c);
                    y = lerp(y, 0.0, c);
                    w = lerp(w, CHIP_W, c);
                    h = lerp(h, CHIP_H, c);
                    fill = mix(color, CARBON_RAISED, smoothstep(0.74, 0.97, c));
                    label_alpha = smoothstep(0.82, 1.0, c) * (1.0 - smoothstep(0.05, 0.45, merge));
                }
                if merge > 0.0 {
                    x = lerp(x, 0.0, merge);
                    w = lerp(w, PILL_W, merge);
                    h = lerp(h, PILL_H, merge);
                }
                if merge > 0.999 {
                    continue;
                }
            }
            if opacity <= 0.002 {
                continue;
            }
            let label = match i {
                0 => "Motion",
                1 => "Color",
                _ => "Depth",
            };
            let chip = row_tw(
                [
                    box_tw(
                        Space::new(),
                        style().w_px(12.0).h_px(12.0).rounded_full().bg(color),
                    ),
                    text_tw(
                        label,
                        tw!("text-[17px] font-semibold tracking-tight whitespace-nowrap")
                            .merge(style().text_color(CARBON_INK)),
                    )
                    .into(),
                ],
                tw!("items-center gap-2.5"),
            );
            let content = box_tw(
                chip,
                style()
                    .w_full()
                    .h_full()
                    .items_center()
                    .justify_center()
                    .opacity_f32(label_alpha),
            );
            layers.push(box_tw(
                content,
                self.at(x, y, w, h)
                    .rounded_px(h * 0.5)
                    .bg(fill)
                    .opacity_f32(opacity),
            ));
        }
    }

    fn push_lens<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        let reveal = self.ticks.x;
        let fade = 1.0 - smoothstep(0.0, 0.35, self.lens_exit.x);
        if reveal <= 0.002 || fade <= 0.002 {
            return;
        }
        let dark = self.darkness_at(Point::new(0.0, LENS_Y));
        let active_color = mix(IssColor::hex(0x0EA5E9), ICE, dark);
        let idle_color = mix(
            IssColor::rgba(20, 22, 25, 64),
            IssColor::rgba(243, 244, 246, 46),
            dark,
        );
        let value = self.blur.x;
        let shown = (reveal * 60.0).round() as usize;
        let size = (TICK_R_IN + TICK_MAJOR + 8.0) * 2.0;
        let c = size * 0.5;
        let mut idle = SvgScene::new(size, size).line_cap(SvgLineCap::Round);
        let mut active = SvgScene::new(size, size).line_cap(SvgLineCap::Round);
        for k in 0..shown.min(60) {
            let a = (k as f32 * 6.0 - 90.0).to_radians();
            let len = if k % 5 == 0 { TICK_MAJOR } else { TICK_MINOR };
            let (sa, ca) = a.sin_cos();
            let x1 = c + ca * TICK_R_IN;
            let y1 = c + sa * TICK_R_IN;
            let x2 = c + ca * (TICK_R_IN + len);
            let y2 = c + sa * (TICK_R_IN + len);
            if (k as f32) <= value + 0.001 {
                active = active.line(x1, y1, x2, y2);
            } else {
                idle = idle.line(x1, y1, x2, y2);
            }
        }
        layers.push(svg_tw(
            idle,
            self.at(0.0, LENS_Y, size, size)
                .stroke(idle_color)
                .stroke_width_px(2.0)
                .opacity_f32(fade),
        ));
        layers.push(svg_tw(
            active,
            self.at(0.0, LENS_Y, size, size)
                .stroke(active_color)
                .stroke_width_px(2.5)
                .opacity_f32(fade),
        ));

        let knob = self.knob_in.x;
        if knob > 0.002 {
            let a = (value * 6.0 - 90.0).to_radians();
            let kx = a.cos() * KNOB_R;
            let ky = LENS_Y + a.sin() * KNOB_R;
            let grip = if self.knob_drag { 1.0 } else { 0.0 };
            let d = 30.0 + 4.0 * grip;
            let knob_fill = mix(IssColor::hex(0xFFFFFF), CARBON_INK, dark);
            layers.push(box_tw(
                Space::new(),
                tw!("rounded-full shadow-[0_1px_2px_rgba(20,22,25,0.18),0_6px_14px_-4px_rgba(20,22,25,0.30)]")
                    .merge(
                        self.at(kx, ky, d, d)
                            .bg(knob_fill)
                            .border_w(3.0)
                            .border_color(active_color)
                            .opacity_f32(clamp01(knob * 1.2) * fade)
                            .scale_factor(lerp(0.6, 1.0, knob)),
                    ),
            ));
        }
    }

    fn push_toggle<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        let t = self.toggle_in.x;
        if t <= 0.002 {
            return;
        }
        let dark = self.darkness_at(Point::new(0.0, TOGGLE_Y));
        let bg = mix(PAPER_CARD, CARBON_RAISED, dark);
        let ink = mix(PAPER_INK, CARBON_INK, dark);
        let moon = stack_tw(
            [
                box_tw(
                    Space::new(),
                    style()
                        .absolute()
                        .left_px(0.0)
                        .top_px(0.0)
                        .w_px(18.0)
                        .h_px(18.0)
                        .rounded_full()
                        .bg(ink),
                ),
                box_tw(
                    Space::new(),
                    style()
                        .absolute()
                        .left_px(6.5)
                        .top_px(-3.5)
                        .w_px(15.0)
                        .h_px(15.0)
                        .rounded_full()
                        .bg(bg),
                ),
            ],
            style().relative().w_px(18.0).h_px(18.0),
        );
        let content = row_tw(
            [
                moon,
                text_tw(
                    "Carbon",
                    tw!("text-[18px] font-semibold tracking-tight whitespace-nowrap")
                        .merge(style().text_color(ink)),
                )
                .into(),
            ],
            tw!("w-full h-full items-center justify-center gap-3"),
        );
        let scale = (1.0 - 0.04 * self.toggle_press.x) * lerp(0.92, 1.0, t);
        let lift = (1.0 - t) * 18.0;
        let depth = runtime_tw(&format!(
            "shadow-[0_1px_2px_{},0_10px_22px_-10px_{}] inset-shadow-[0_1px_0_{}]",
            rgba_css(PAPER_INK, lerp(0.08, 0.40, dark)),
            rgba_css(PAPER_INK, lerp(0.28, 0.60, dark)),
            rgba_css(IssColor::WHITE, lerp(0.8, 0.06, dark)),
        ));
        layers.push(box_tw(
            content,
            tw!("rounded-full").merge(depth).merge(
                self.at(0.0, TOGGLE_Y + lift, TOGGLE_W, TOGGLE_H)
                    .bg(bg)
                    .opacity_f32(clamp01(t * 1.3))
                    .scale_factor(scale),
            ),
        ));
    }

    // --- Beat 3: capsule ----------------------------------------------------

    /// The capsule's three label states (idle, shipping, shipped), stacked in one pill frame.
    fn capsule_labels(
        &self,
        ink: IssColor,
        muted: IssColor,
        accent: IssColor,
    ) -> Element<'static, Message> {
        let ui = self.hold_ui.x;
        let shipped = self.ship_label.x;
        let word = |text: &'static str, color: IssColor| -> Element<'static, Message> {
            text_tw(
                text,
                tw!("text-[22px] font-semibold tracking-tight whitespace-nowrap")
                    .merge(style().text_color(color)),
            )
            .into()
        };
        let layer = |content: Element<'static, Message>,
                     opacity: f32,
                     dy: f32|
         -> Element<'static, Message> {
            box_tw(
                content,
                style()
                    .absolute()
                    .inset_0()
                    .items_center()
                    .pl_px(PILL_PAD_L)
                    .pr_px(PILL_PAD_R)
                    .opacity_f32(clamp01(opacity))
                    .translate_y_px(dy),
            )
        };
        let idle = layer(
            word("Hold to ship 0.3.0", ink),
            (1.0 - smoothstep(0.0, 0.45, ui)) * (1.0 - shipped),
            -9.0 * ui,
        );
        let percent = text_tw(
            format!("{:.0}%", (self.hold * 100.0).floor()),
            tw!("text-[22px] font-semibold tabular-nums whitespace-nowrap")
                .merge(style().text_color(ink)),
        );
        let shipping = layer(
            row_tw(
                [
                    word("Shipping", ink),
                    box_tw(Space::new(), tw!("flex-1")),
                    percent.into(),
                ],
                tw!("w-full items-center"),
            ),
            smoothstep(0.45, 1.0, ui) * (1.0 - smoothstep(0.0, 0.45, shipped)),
            9.0 * (1.0 - ui) - 9.0 * shipped,
        );
        let version = text_tw(
            "0.3.0",
            tw!("text-[22px] font-semibold tabular-nums whitespace-nowrap")
                .merge(style().text_color(accent)),
        );
        let done = layer(
            row_tw(
                [word("Shipped", ink), word("·", muted), version.into()],
                tw!("items-center gap-2"),
            ),
            smoothstep(0.45, 1.0, shipped),
            9.0 * (1.0 - shipped),
        );
        stack_tw([idle, shipping, done], tw!("relative w-full h-full"))
    }

    fn push_capsule<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        let merge = self.merge.x;
        if self.phase != Phase::Capsule && self.phase != Phase::Closer || merge < 0.6 {
            return;
        }
        let exit = self.capsule_exit.x;
        let appear = smoothstep(0.6, 1.0, merge);
        let opacity = appear * (1.0 - smoothstep(0.0, 0.7, exit));
        if opacity <= 0.002 {
            return;
        }
        let press = 1.0 - 0.03 * self.pill_press.x;
        let pop = 1.0 + 0.035 * self.pill_pop.x;
        let scale = press * pop * lerp(1.0, 0.94, exit);

        // The amber fill spans [tail, head] of the pill: the head follows the hold, and once
        // shipped the tail sweeps after it. Edge masks clip a full-size overlay, so its dark
        // label copy lines up with the light label underneath to the pixel.
        let head = clamp01(self.hold) * 100.0;
        let tail = clamp01(self.sweep.x) * 100.0;
        let mut children =
            vec![self.capsule_labels(CARBON_INK, CARBON_MUTED, IssColor::hex(0xF4A93C))];
        if head - tail > 1.0 {
            let mut fill = tw!("absolute inset-0 bg-linear-to-r from-[#F59E0B] to-[#EA580C]")
                .merge(style().mask_r_from_pct(head).mask_r_to_pct(head + 0.6));
            if tail > 0.0 {
                fill = fill.merge(
                    style()
                        .mask_l_from_pct(100.0 - tail)
                        .mask_l_to_pct(100.0 - tail + 0.6),
                );
            }
            children.push(box_tw(
                self.capsule_labels(FILL_INK, alpha(FILL_INK, 0.55), FILL_INK),
                fill,
            ));
        }

        let shell = stack_tw(
            children,
            tw!(
                "relative rounded-full overflow-hidden bg-[#20232A] \
                 shadow-[0_1px_0_rgba(0,0,0,0.4),0_10px_20px_-8px_rgba(0,0,0,0.55),0_30px_60px_-20px_rgba(0,0,0,0.70)] \
                 inset-shadow-[0_1px_0_rgba(255,255,255,0.07)]"
            )
            .merge(
                self.at(0.0, 0.0, PILL_W, PILL_H)
                    .opacity_f32(opacity)
                    .scale_factor(scale)
                    .blur_px(exit * 10.0),
            ),
        );
        layers.push(shell);

        if self.phase == Phase::Capsule {
            let (cx, cy) = self.pill_cat_center();
            layers.push(self.cat(cx * scale, cy, PILL_CAT * scale, 1.0, opacity, 0.0));
        }
    }

    fn push_sparks<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        let Some(at) = self.shipped_at else {
            return;
        };
        let u = (self.clock - at) / 0.62;
        if !(0.0..1.0).contains(&u) {
            return;
        }
        let e = ease_out_cubic(u);
        let fade = (1.0 - u).powf(1.4);
        let bw = PILL_W + 320.0;
        let bh = PILL_H + 240.0;
        let (cx, cy) = (bw * 0.5, bh * 0.5);
        let mut warm = SvgScene::new(bw, bh).line_cap(SvgLineCap::Round);
        let mut bright = SvgScene::new(bw, bh).line_cap(SvgLineCap::Round);
        for k in 0..14 {
            let th = (k as f32 * (360.0 / 14.0) + 9.0).to_radians();
            let (s, c) = th.sin_cos();
            let ax = PILL_W * 0.5 + 14.0;
            let ay = PILL_H * 0.5 + 14.0;
            let r0 = 1.0 + 0.10 * e;
            let r1 = 1.0 + 0.10 * e + 0.22 * (1.0 - e * 0.7);
            let reach = |r: f32| {
                (
                    cx + c * ax * r.powf(0.85) + c * 40.0 * (r - 1.0),
                    cy + s * ay * r + s * 60.0 * (r - 1.0),
                )
            };
            let (x1, y1) = reach(r0);
            let (x2, y2) = reach(r1);
            if k % 2 == 0 {
                bright = bright.line(x1, y1, x2, y2);
            } else {
                warm = warm.line(x1, y1, x2, y2);
            }
        }
        for (scene, color) in [(bright, SIGNAL), (warm, AMBER)] {
            layers.push(svg_tw(
                scene,
                self.at(0.0, 0.0, bw, bh)
                    .stroke(color)
                    .stroke_width_px(3.5)
                    .opacity_f32(fade),
            ));
        }
    }

    // --- Beat 4: closer -----------------------------------------------------

    fn cat(
        &self,
        x: f32,
        y: f32,
        size: f32,
        dark: f32,
        opacity: f32,
        tilt: f32,
    ) -> Element<'_, Message> {
        let mut layers = Vec::with_capacity(2);
        if dark < 0.999 {
            layers.push(svg_handle_tw(
                self.cat_light.clone(),
                style().absolute().inset_0().opacity_f32(1.0 - dark),
            ));
        }
        if dark > 0.001 {
            layers.push(svg_handle_tw(
                self.cat_dark.clone(),
                style().absolute().inset_0().opacity_f32(dark),
            ));
        }
        let mut s = self.at(x, y, size, size).relative().opacity_f32(opacity);
        if tilt.abs() > 0.05 {
            s = s.rotate(tilt);
        }
        stack_tw(layers, s)
    }

    fn push_closer<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        if self.phase != Phase::Closer {
            return;
        }
        let dark = self.darkness_at(Point::new(0.0, CLOSER_CAT_Y));
        layers.push(self.cat(
            self.cat_x.x,
            self.cat_y.x,
            self.cat_size.x,
            dark,
            1.0,
            self.cat_tilt.x,
        ));
        let ink = mix(PAPER_INK, CARBON_INK, dark);
        let muted = mix(PAPER_MUTED, CARBON_MUTED, dark);
        let a = self.closer_text[0].x;
        let b = self.closer_text[1].x;
        if a > 0.002 {
            layers.push(box_tw(
                text_tw(
                    "iss",
                    tw!("text-[120px] font-semibold tracking-[-0.04em] leading-none whitespace-nowrap")
                        .merge(style().text_color(ink)),
                ),
                self.at(0.0, 58.0 + (1.0 - a) * 20.0, 520.0, 132.0)
                    .items_center()
                    .justify_center()
                    .opacity_f32(clamp01(a * 1.2))
                    .blur_px((1.0 - clamp01(a)) * 8.0),
            ));
        }
        if b > 0.002 {
            layers.push(box_tw(
                text_tw(
                    "Tailwind for native Rust",
                    tw!("text-[30px] font-normal tracking-tight whitespace-nowrap")
                        .merge(style().text_color(muted)),
                ),
                self.at(0.0, 152.0 + (1.0 - b) * 14.0, 760.0, 46.0)
                    .items_center()
                    .justify_center()
                    .opacity_f32(clamp01(b * 1.2))
                    .blur_px((1.0 - clamp01(b)) * 6.0),
            ));
        }
    }

    // --- Film cursor --------------------------------------------------------

    fn push_cursor<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        let Some(p) = self.pointer else {
            return;
        };
        if self.cursor_alpha <= 0.002 {
            return;
        }
        let k = 1.55;
        let arrow = SvgScene::new(24.0, 28.0)
            .line_join(SvgLineJoin::Round)
            .polygon(vec![
                (3.0, 2.0),
                (3.0, 21.6),
                (8.0, 16.9),
                (11.4, 24.6),
                (14.6, 23.2),
                (11.3, 15.6),
                (18.2, 15.6),
            ]);
        let w = 24.0 * k;
        let h = 28.0 * k;
        let left = self.size.width * 0.5 + p.x - 3.0 * k;
        let top = self.size.height * 0.5 + p.y - 2.0 * k;
        let press = 1.0 - 0.14 * self.cursor_press.x;
        layers.push(svg_tw(
            arrow,
            style()
                .absolute()
                .left_px(left)
                .top_px(top)
                .w_px(w)
                .h_px(h)
                .fill(PAPER_INK)
                .stroke(IssColor::WHITE)
                .stroke_width_px(1.6)
                .drop_shadow_custom(0.0, 2.0, 3.0, IssColor::rgba(0, 0, 0, 70))
                .opacity_f32(self.cursor_alpha)
                .scale_factor(press)
                .origin(BgCoord::Px(3.0 * k), BgCoord::Px(2.0 * k)),
        ));
    }
}

// ============================================================================
// Rolling tabular digits
// ============================================================================

/// An odometer readout: each digit column rolls through 0 to 9 and carries into the next.
///
/// Each unit step eases through the middle of its interval, so digits rest crisply between
/// steps, and a soft edge mask fades a rolling digit in and out instead of clipping it.
fn rolling_number<'a>(
    value: f32,
    columns: usize,
    size: f32,
    color: IssColor,
) -> Element<'a, Message> {
    let cell_w = (size * 0.62).round();
    let line_h = (size * 1.4).round();
    let whole = value.floor();
    let eased = whole + smoothstep(0.4, 0.6, value - whole);
    let mut positions = vec![0.0_f32; columns];
    let units = eased.rem_euclid(10.0);
    positions[0] = units;
    let mut carry = clamp01(units - 9.0);
    for (p, pos) in positions.iter_mut().enumerate().skip(1) {
        let digit = (whole / 10f32.powi(p as i32)).floor().rem_euclid(10.0);
        *pos = digit + carry;
        if digit < 9.0 {
            carry = 0.0;
        }
    }
    let mut cols: Vec<Element<'a, Message>> = Vec::with_capacity(columns);
    for p in (0..columns).rev() {
        let leading = p > 0 && value < 10f32.powi(p as i32);
        let entries: Vec<Element<'a, Message>> = (0..=10)
            .map(|d| {
                let glyph = if d == 0 && leading {
                    String::new()
                } else {
                    format!("{}", d % 10)
                };
                text_tw(
                    glyph,
                    tw!("font-semibold tabular-nums tracking-tight text-center whitespace-nowrap")
                        .merge(
                            style()
                                .text_px(size)
                                .leading_px(line_h)
                                .w_px(cell_w)
                                .h_px(line_h)
                                .text_color(color),
                        ),
                )
                .into()
            })
            .collect();
        let strip = col_tw(
            entries,
            style()
                .absolute()
                .left_px(0.0)
                .top_px(-positions[p] * line_h)
                .w_px(cell_w),
        );
        cols.push(stack_tw(
            [strip],
            style()
                .relative()
                .overflow_hidden()
                .w_px(cell_w)
                .h_px(line_h)
                .mask_y_from_pct(78.0)
                .mask_y_to_pct(100.0),
        ));
    }
    row_tw(cols, style().items_center())
}

// ============================================================================
// Film script: a virtual hand drives the same pointer API as the window
// ============================================================================

#[derive(Debug, Clone, Copy)]
enum Move {
    /// Minimum-jerk glide along a gently bent cubic between two points.
    Glide {
        from: (f32, f32),
        to: (f32, f32),
        bend: f32,
    },
    /// Minimum-jerk sweep around the dial, angles in degrees from three o'clock.
    Arc { from_deg: f32, to_deg: f32 },
}

#[derive(Debug, Clone, Copy)]
struct Segment {
    start: f32,
    end: f32,
    motion: Move,
}

struct Script {
    segments: Vec<Segment>,
    presses: Vec<(f32, bool)>,
    rest: (f32, f32),
}

impl Script {
    fn launch() -> Self {
        let knob_deg = BLUR_START * 6.0 - 90.0;
        let ring = |deg: f32| {
            let a = deg.to_radians();
            (a.cos() * KNOB_R, LENS_Y + a.sin() * KNOB_R)
        };
        let knob = ring(knob_deg);
        let scrub_look = 29.0 * 6.0 - 90.0;
        let scrub_end = 40.0 * 6.0 - 90.0;
        let scrub_over = scrub_end + 7.0;
        let after_scrub = ring(scrub_end);
        let toggle = (-18.0, TOGGLE_Y + 2.0);
        let pill = (64.0, 6.0);
        let grab = (40.0, MOUTH_Y - 30.0);
        let segments = vec![
            Segment {
                start: 0.45,
                end: 1.55,
                motion: Move::Glide {
                    from: (760.0, 520.0),
                    to: (214.0, -108.0),
                    bend: 0.16,
                },
            },
            Segment {
                start: 1.66,
                end: 2.52,
                motion: Move::Glide {
                    from: (214.0, -108.0),
                    to: (-186.0, -226.0),
                    bend: -0.12,
                },
            },
            Segment {
                start: 2.62,
                end: 3.12,
                motion: Move::Glide {
                    from: (-186.0, -226.0),
                    to: grab,
                    bend: 0.10,
                },
            },
            Segment {
                start: 3.36,
                end: 3.86,
                motion: Move::Glide {
                    from: grab,
                    to: (58.0, -300.0),
                    bend: -0.05,
                },
            },
            Segment {
                start: 4.02,
                end: 5.18,
                motion: Move::Glide {
                    from: (58.0, -300.0),
                    to: knob,
                    bend: 0.22,
                },
            },
            Segment {
                start: 5.42,
                end: 5.70,
                motion: Move::Arc {
                    from_deg: knob_deg,
                    to_deg: scrub_look,
                },
            },
            Segment {
                start: 5.90,
                end: 6.42,
                motion: Move::Arc {
                    from_deg: scrub_look,
                    to_deg: scrub_over,
                },
            },
            Segment {
                start: 6.42,
                end: 6.62,
                motion: Move::Arc {
                    from_deg: scrub_over,
                    to_deg: scrub_end,
                },
            },
            Segment {
                start: 6.80,
                end: 7.20,
                motion: Move::Glide {
                    from: after_scrub,
                    to: toggle,
                    bend: -0.16,
                },
            },
            Segment {
                start: 7.58,
                end: 8.48,
                motion: Move::Glide {
                    from: toggle,
                    to: pill,
                    bend: 0.14,
                },
            },
            Segment {
                start: 10.15,
                end: 11.05,
                motion: Move::Glide {
                    from: pill,
                    to: (840.0, 610.0),
                    bend: -0.10,
                },
            },
        ];
        let presses = vec![
            (3.26, true),
            (3.90, false),
            (5.34, true),
            (6.70, false),
            (7.32, true),
            (7.44, false),
            (8.70, true),
            (9.90, false),
        ];
        Self {
            segments,
            presses,
            rest: (760.0, 520.0),
        }
    }

    fn position(&self, t: f32) -> (f32, f32) {
        let mut pos = self.rest;
        for seg in &self.segments {
            if t < seg.start {
                break;
            }
            let u = minimum_jerk((t - seg.start) / (seg.end - seg.start));
            pos = match seg.motion {
                Move::Glide { from, to, bend } => {
                    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                    let (nx, ny) = (-dy * bend, dx * bend);
                    let p1 = (from.0 + dx * 0.3 + nx, from.1 + dy * 0.3 + ny);
                    let p2 = (from.0 + dx * 0.7 + nx, from.1 + dy * 0.7 + ny);
                    cubic(from, p1, p2, to, u)
                }
                Move::Arc { from_deg, to_deg } => {
                    let a = lerp(from_deg, to_deg, u).to_radians();
                    (a.cos() * KNOB_R, LENS_Y + a.sin() * KNOB_R)
                }
            };
        }
        pos
    }

    fn pressed(&self, t: f32) -> bool {
        self.presses
            .iter()
            .take_while(|(at, _)| *at <= t)
            .last()
            .is_some_and(|(_, down)| *down)
    }

    fn alpha(t: f32) -> f32 {
        smoothstep(0.42, 0.75, t) * (1.0 - smoothstep(10.75, 11.05, t))
    }
}

fn cubic(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), u: f32) -> (f32, f32) {
    let v = 1.0 - u;
    let a = v * v * v;
    let b = 3.0 * v * v * u;
    let c = 3.0 * v * u * u;
    let d = u * u * u;
    (
        a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
        a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
    )
}

// ============================================================================
// Offscreen film renderer (real iced_wgpu frames, no window, no screen capture)
// ============================================================================

struct Film {
    renderer: iced::Renderer,
    tree: Option<Tree>,
    size: Size,
}

impl Film {
    fn new() -> Result<Self, String> {
        let renderer = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
            Font::with_name("Inter"),
            Pixels(16.0),
            Some("wgpu"),
        ))
        .ok_or_else(|| "no wgpu adapter available for offscreen rendering".to_owned())?;
        Ok(Self {
            renderer,
            tree: None,
            size: Size::new(FILM_W as f32, FILM_H as f32),
        })
    }

    fn frame(&mut self, studio: &Studio) -> Vec<u8> {
        use iced::advanced::Renderer as _;

        let mut element = studio.view();
        let tree = match self.tree.as_mut() {
            Some(tree) => {
                tree.diff(&element);
                tree
            }
            None => self.tree.insert(Tree::new(&element)),
        };
        let viewport = Rectangle::with_size(self.size);
        let node = element.as_widget_mut().layout(
            tree,
            &self.renderer,
            &layout::Limits::new(Size::ZERO, self.size),
        );
        let mut messages: Vec<Message> = Vec::new();
        let mut shell = Shell::new(&mut messages);
        let mut clip = clipboard::Null;
        element.as_widget_mut().update(
            tree,
            &Event::Window(window::Event::RedrawRequested(Instant::now())),
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &self.renderer,
            &mut clip,
            &mut shell,
            &viewport,
        );
        self.renderer.reset(viewport);
        element.as_widget().draw(
            tree,
            &mut self.renderer,
            &studio.iced_theme(),
            &adv_renderer::Style {
                text_color: Color::BLACK,
            },
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &viewport,
        );
        let ground = if studio.dark && studio.wipe.is_none() {
            iss::to_iced_color(CARBON)
        } else {
            iss::to_iced_color(PAPER)
        };
        let rgba = self
            .renderer
            .screenshot(Size::new(FILM_W, FILM_H), 1.0, ground);
        iss::end_text_frame();
        rgba
    }
}

/// Advances a scripted studio to `frame`, feeding the virtual hand through the pointer API.
fn drive(studio: &mut Studio, script: &Script, frame: u32) {
    let t = frame as f32 / FILM_FPS as f32;
    if frame > 0 {
        let (x, y) = script.position(t);
        studio.pointer_moved(Point::new(x, y));
        let down = script.pressed(t);
        if down && !studio.pressed {
            studio.pointer_pressed();
        } else if !down && studio.pressed {
            studio.pointer_released();
        }
        studio.step(1.0 / FILM_FPS as f32);
    } else {
        let (x, y) = script.position(0.0);
        studio.pointer = Some(Point::new(x, y));
    }
    studio.cursor_alpha = Script::alpha(t);
}

fn record_mp4(out: &Path) -> Result<(), String> {
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    let mut film = Film::new()?;
    let mut studio = Studio::new(film.size, true);
    let script = Script::launch();
    let mut ffmpeg = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &format!("{FILM_W}x{FILM_H}"),
            "-r",
            &FILM_FPS.to_string(),
            "-i",
            "-",
            "-vf",
            "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,\
             setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv",
            "-c:v",
            "libx264",
            "-preset",
            "slow",
            "-crf",
            "15",
            "-pix_fmt",
            "yuv420p",
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
            "-movflags",
            "+faststart",
        ])
        .arg(out)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawn ffmpeg: {e}"))?;
    let total = (FILM_SECONDS * FILM_FPS as f32).round() as u32;
    let started = Instant::now();
    {
        let stdin = ffmpeg.stdin.as_mut().ok_or("ffmpeg stdin unavailable")?;
        for frame in 0..total {
            drive(&mut studio, &script, frame);
            let rgba = film.frame(&studio);
            stdin
                .write_all(&rgba)
                .map_err(|e| format!("write frame {frame}: {e}"))?;
            if frame % 60 == 0 {
                eprintln!(
                    "frame {frame:>4}/{total}  {:.1}s elapsed",
                    started.elapsed().as_secs_f32()
                );
            }
        }
    }
    drop(ffmpeg.stdin.take());
    let status = ffmpeg.wait().map_err(|e| format!("wait ffmpeg: {e}"))?;
    if !status.success() {
        return Err(format!("ffmpeg exited with {status}"));
    }
    eprintln!(
        "wrote {} ({total} frames in {:.1}s)",
        out.display(),
        started.elapsed().as_secs_f32()
    );
    Ok(())
}

fn record_stills(times: &[f32], dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let mut film = Film::new()?;
    let mut studio = Studio::new(film.size, true);
    let script = Script::launch();
    let mut wanted: Vec<u32> = times
        .iter()
        .map(|t| (t * FILM_FPS as f32).round() as u32)
        .collect();
    wanted.sort_unstable();
    let last = wanted.last().copied().unwrap_or(0);
    for frame in 0..=last {
        drive(&mut studio, &script, frame);
        if wanted.contains(&frame) {
            let rgba = film.frame(&studio);
            let path = dir.join(format!(
                "still-{:05.2}s.png",
                frame as f32 / FILM_FPS as f32
            ));
            write_png(&path, &rgba)?;
            eprintln!("wrote {}", path.display());
        }
    }
    Ok(())
}

fn write_png(path: &Path, rgba: &[u8]) -> Result<(), String> {
    let file = File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), FILM_W, FILM_H);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(rgba).map_err(|e| e.to_string())
}

// ============================================================================
// Entry point
// ============================================================================

fn load_fonts() {
    if let Ok(mut fonts) = iced_graphics::text::font_system().write() {
        for bytes in [INTER_400, INTER_500, INTER_600, INTER_700] {
            fonts.load_font(Cow::Borrowed(bytes));
        }
        fonts.raw().db_mut().set_sans_serif_family("Inter");
    }
}

fn main() -> Result<(), String> {
    load_fonts();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value_of = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    if let Some(out) = value_of("--record-mp4") {
        return record_mp4(&PathBuf::from(out));
    }
    if let Some(times) = value_of("--stills") {
        let dir = value_of("--out-dir").unwrap_or_else(|| "showcase-stills".to_owned());
        let times: Vec<f32> = times
            .split(',')
            .filter_map(|t| t.trim().parse().ok())
            .collect();
        return record_stills(&times, &PathBuf::from(dir));
    }
    iced::application(Studio::interactive, Studio::update, Studio::view)
        .title("ISS 0.3 studio")
        .subscription(Studio::subscription)
        .theme(Studio::iced_theme)
        .default_font(Font::with_name("Inter"))
        .window_size((1600.0, 940.0))
        .run()
        .map_err(|e| e.to_string())
}
