//! ISS 0.3 launch showcase: one tactile studio instrument, drawn natively with ISS.
//!
//! Four layer cards rest in a matte sleeve. The front card pulls out, flips into a frosted
//! optics dial whose live backdrop blur you scrub, the canvas wipes from paper to carbon, the
//! layers collapse into a release capsule you press and hold, and the shipped capsule unfolds
//! into a frosted end card over a dithered horizon of light. Every pixel is ISS styling on Iced:
//! `tw!` classes for the look, the typed builder for spring values, real backdrop blur, real 3D
//! perspective and concentric shadows. Dithered pixels are plain ISS boxes, batched by the GPU.
//!
//! Interactive window (hover, drag, scrub, press and hold, `t` toggles theme, `r` restarts):
//!     cargo run --release -p iss --example v03_launch_showcase
//!
//! Deterministic 1920x1080 film at 60 fps, rendered offscreen and piped into ffmpeg:
//!     cargo run --release -p iss --example v03_launch_showcase -- --record-mp4 demo.mp4
//!
//! PNG stills sampled from the same timeline:
//!     cargo run --release -p iss --example v03_launch_showcase -- --stills 0.6,2.2 --out-dir /tmp/s
//!
//! Wall-clock frame timings (view, layout, draw, GPU render and readback) for the dither wipe
//! and the closer, with the quad count of every dithered frame:
//!     cargo run --release -p iss --example v03_launch_showcase -- --bench-wipe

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
/// The one monospace face, used only inside the closer's code pill.
const MONO_400: &[u8] = include_bytes!("../../iss-parity/assets/fonts/LiberationMono-Regular.ttf");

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

/// The end card the shipped capsule unfolds into. Its radius is the capsule's own, so the
/// corners stay concentric through the whole unfold.
const END_W: f32 = 1120.0;
const END_H: f32 = 452.0;
const END_R: f32 = PILL_H * 0.5;
const END_Y: f32 = -44.0;
/// The inner glass plate sits this far inside the card, on a radius of `END_R - END_INSET`.
const END_INSET: f32 = 12.0;
const LOCKUP_Y: f32 = END_Y - 104.0;
const LOCKUP_CAT: f32 = 112.0;
const LOCKUP_GAP: f32 = 24.0;
/// Rendered width of the "iss" wordmark, its gap and the version badge (measured from frames).
const LOCKUP_TEXT_W: f32 = 296.0;
const MOTTO_Y: f32 = END_Y + 52.0;
/// The code pill docks on the card's bottom edge, half on the glass and half off it.
const CODE_Y: f32 = END_Y + END_H * 0.5;
const CODE_H: f32 = 64.0;
const FOOTER_Y: f32 = 402.0;

/// The closer's light: two sources just past the lower corners, amber left and sky right,
/// quantized at their falloff into 32 px Bayer pixels, twice the wipe's cells. The fields never
/// meet, so the two hues never mix.
const BLOOM_CELL: f32 = 32.0;
const BLOOM_RX: f32 = 1000.0;
const BLOOM_RY: f32 = 840.0;
const BLOOM_OUT: f32 = 60.0;

const WIPE_SECONDS: f32 = 1.0;
/// The wipe front is an ordered dither on a 16 px grid: an 80 px band, five cells deep,
/// thresholded by a 4x4 Bayer matrix, with accent cells riding the threshold edge.
const WIPE_CELL: f32 = 16.0;
const WIPE_BAND: f32 = 80.0;
const WIPE_FRONT: f32 = 0.10;
/// Accent cells sit inside their grid square, so they read as lit pixels.
const WIPE_ACCENT_INSET: f32 = 2.0;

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
    /// The capsule unfolding into the end card: heavy, with one soft overshoot.
    pub const UNFOLD: (f32, f32) = (58.0, 0.74);
    /// The code pill docking onto the card: weighted, with a visible settle.
    pub const DOCK: (f32, f32) = (120.0, 0.52);
    /// The closer's light coming up, about 1.3 s and no overshoot.
    pub const DAWN: (f32, f32) = (13.0, 1.0);
}

/// Stage x of the closer lockup's left edge: cat, gap, then wordmark and badge, centered.
fn lockup_left() -> f32 {
    -(LOCKUP_CAT + LOCKUP_GAP + LOCKUP_TEXT_W) * 0.5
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

/// Bayer threshold in (0, 1) for a `2^order` square matrix, from the recursive
/// `[[4M, 4M+2], [4M+3, 4M+1]]` construction. Order 2 is the 4x4 matrix, order 3 the 8x8.
fn bayer(order: u32, x: u32, y: u32) -> f32 {
    let mut v = 0;
    for bit in 0..order {
        let quadrant = match ((x >> bit) & 1, (y >> bit) & 1) {
            (0, 0) => 0,
            (1, 0) => 2,
            (0, 1) => 3,
            _ => 1,
        };
        v += quadrant << (2 * (order - 1 - bit));
    }
    (v as f32 + 0.5) / (1u32 << (2 * order)) as f32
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

/// Mixes in premultiplied space, so an opaque fill fading into a faint translucent tint never
/// passes through a brighter half-transparent grey.
fn mix_premul(a: IssColor, b: IssColor, t: f32) -> IssColor {
    let t = clamp01(t);
    let (aa, ba) = (f32::from(a.a) / 255.0, f32::from(b.a) / 255.0);
    let out_a = aa + (ba - aa) * t;
    if out_a <= 0.0 {
        return IssColor::rgba(0, 0, 0, 0);
    }
    let ch = |x: u8, y: u8| {
        let pre = f32::from(x) * aa + (f32::from(y) * ba - f32::from(x) * aa) * t;
        (pre / out_a).round().clamp(0.0, 255.0) as u8
    };
    IssColor::rgba(
        ch(a.r, b.r),
        ch(a.g, b.g),
        ch(a.b, b.b),
        (out_a * 255.0).round() as u8,
    )
}

fn srgb_to_linear(channel: u8) -> f32 {
    let c = f32::from(channel) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// `color` with the alpha that lands, once the GPU blends it in linear light over carbon, where
/// an sRGB mix of `t` toward it would. Translucent light on the dark ground blends about three
/// times brighter than the same alpha reads in CSS, so faint glows are specified this way.
fn glaze(color: IssColor, t: f32) -> IssColor {
    let pick = |c: IssColor| {
        if color.r >= color.g && color.r >= color.b {
            c.r
        } else if color.g >= color.b {
            c.g
        } else {
            c.b
        }
    };
    let (lit, ground) = (pick(color), pick(CARBON));
    let target = f32::from(ground) + (f32::from(lit) - f32::from(ground)) * clamp01(t);
    let target = srgb_to_linear(target.round() as u8);
    let (lo, hi) = (srgb_to_linear(ground), srgb_to_linear(lit));
    let a = if hi > lo {
        clamp01((target - lo) / (hi - lo))
    } else {
        0.0
    };
    IssColor::rgba(color.r, color.g, color.b, (a * 255.0).round() as u8)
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
// Pixel grids: dithered cells drawn as plain ISS boxes
// ============================================================================

/// A horizontal run of lit cells, columns `[start, end)` of one grid row.
#[derive(Debug, Clone, Copy)]
struct Run {
    start: u32,
    end: u32,
    color: IssColor,
    /// Pixels trimmed from each side of the cell. Inset cells never merge with neighbours.
    inset: f32,
}

/// The lit cells of one frame on a square grid, kept row by row.
///
/// Neighbouring full cells of one color merge into a single run, so the frame costs one quad
/// per run. Rows are static flex children of one positioned column, so the whole grid paints
/// in a single layer and the quads batch together; nothing is rasterized on the CPU.
#[derive(Debug)]
struct PixelRows {
    cell: f32,
    /// Viewport position of the top-left corner of grid cell `(0, 0)`.
    origin: (f32, f32),
    cols: u32,
    rows: Vec<(u32, Vec<Run>)>,
}

impl PixelRows {
    fn new(cell: f32, origin: (f32, f32), cols: u32) -> Self {
        Self {
            cell,
            origin,
            cols,
            rows: Vec::new(),
        }
    }

    /// Lights cell `(row, col)`. Cells must arrive in row-major order.
    fn light(&mut self, row: u32, col: u32, color: IssColor, inset: f32) {
        if self.rows.last().is_none_or(|(r, _)| *r != row) {
            self.rows.push((row, Vec::new()));
        }
        let Some((_, runs)) = self.rows.last_mut() else {
            return;
        };
        if inset == 0.0
            && let Some(last) = runs.last_mut()
            && last.inset == 0.0
            && last.end == col
            && last.color == color
        {
            last.end += 1;
            return;
        }
        runs.push(Run {
            start: col,
            end: col + 1,
            color,
            inset,
        });
    }

    fn quads(&self) -> usize {
        self.rows.iter().map(|(_, runs)| runs.len()).sum()
    }

    /// One absolutely placed column of static rows; every run is a margin-placed box.
    fn element<'a>(&self) -> Element<'a, Message> {
        let c = self.cell;
        let mut rows: Vec<Element<'a, Message>> = Vec::with_capacity(self.rows.len());
        let mut y = 0.0;
        for (row, runs) in &self.rows {
            let top = *row as f32 * c;
            let mut x = 0.0;
            let mut cells: Vec<Element<'a, Message>> = Vec::with_capacity(runs.len());
            for run in runs {
                let left = run.start as f32 * c + run.inset;
                let w = (run.end - run.start) as f32 * c - 2.0 * run.inset;
                let mut s = style().w_px(w).h_px(c - 2.0 * run.inset).bg(run.color);
                if left > x {
                    s = s.ml_px(left - x);
                }
                if run.inset > 0.0 {
                    s = s.mt_px(run.inset);
                }
                cells.push(box_tw(Space::new(), s));
                x = left + w;
            }
            let mut s = style().h_px(c).items_start();
            if top > y {
                s = s.mt_px(top - y);
            }
            rows.push(row_tw(cells, s));
            y = top + c;
        }
        col_tw(
            rows,
            style()
                .absolute()
                .left_px(self.origin.0)
                .top_px(self.origin.1)
                .w_px(self.cols as f32 * c)
                .h_px(y),
        )
    }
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
    /// The shipped capsule opening into the frosted end card.
    unfold: Spring,
    cat_x: Spring,
    cat_y: Spring,
    cat_size: Spring,
    cat_tilt: Spring,
    /// Wordmark with badge, motto, footer.
    closer_text: [Spring; 3],
    code_pill: Spring,
    /// The horizon light coming up behind the card.
    bloom: Spring,

    cat_light: svg::Handle,
    cat_dark: svg::Handle,
    /// Off only in the benchmark's control pass, to price the dithered layers on their own.
    dither: bool,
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
            unfold: unit(motion::UNFOLD),
            cat_x: Spring::new(0.0, motion::HERO, 0.02),
            cat_y: Spring::new(0.0, motion::HERO, 0.02),
            cat_size: Spring::new(PILL_CAT, motion::HERO, 0.02),
            cat_tilt: Spring::new(0.0, (150.0, 0.45), 0.01),
            closer_text: [unit(motion::HERO); 3],
            code_pill: unit(motion::DOCK),
            bloom: unit(motion::DAWN),
            cat_light: handles.0,
            cat_dark: handles.1,
            dither: true,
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
            Message::ToggleTheme => match self.phase {
                // The dial's own Carbon toggle: the lens condenses before the canvas wipes.
                Phase::Lens => self.enter_capsule(),
                // The end card is a carbon composition; `r` starts over on paper.
                Phase::Closer => {}
                Phase::Deck | Phase::Capsule => {
                    let origin = self.pointer.unwrap_or(Point::ORIGIN);
                    let to_dark = !self.target_dark();
                    self.start_wipe(origin, to_dark);
                }
            },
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
        self.cat_x.to(lockup_left() + LOCKUP_CAT * 0.5);
        self.cat_y.to(LOCKUP_Y);
        self.cat_size.to(LOCKUP_CAT);
        self.cat_tilt.kick(-60.0);
        self.unfold.to(1.0);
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
                if since >= 0.10 {
                    self.bloom.to(1.0);
                }
                if since >= 0.30 {
                    self.closer_text[0].to(1.0);
                }
                if since >= 0.42 {
                    self.closer_text[1].to(1.0);
                }
                // The code pill docks right as the glass finishes frosting over.
                if since >= 0.56 {
                    self.code_pill.to(1.0);
                }
                if since >= 0.86 {
                    self.closer_text[2].to(1.0);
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
            Phase::Closer => self.closer_text[2].target < 1.0,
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
            &mut self.unfold,
            &mut self.code_pill,
            &mut self.bloom,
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

    /// The incoming ground grows from the press point as whole grid cells: solid inside, an
    /// ordered dither across the band, and inset accent cells where a cell has just switched on.
    fn push_wipe<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        if let Some(w) = self.wipe
            && self.dither
        {
            layers.push(self.wipe_pixels(&w).element());
        }
    }

    /// This frame's wipe cells. The interior is the same grid as the band, one solid run per
    /// row, so the disc and its dither share every edge and no seam or smooth arc can show.
    fn wipe_pixels(&self, w: &Wipe) -> PixelRows {
        let c = WIPE_CELL;
        let r = self.wipe_radius(w);
        let outer = r + WIPE_BAND * 0.5;
        // Every cell the band's inner edge passes through stays solid.
        let solid = r - WIPE_BAND * 0.5 + c * 0.75;
        let ground = if w.to_dark { CARBON } else { PAPER };
        let ox = self.size.width * 0.5 + w.origin.x;
        let oy = self.size.height * 0.5 + w.origin.y;
        let cols = (self.size.width / c).ceil() as u32;
        let rows = (self.size.height / c).ceil() as u32;
        let mut px = PixelRows::new(c, (0.0, 0.0), cols);
        for row in 0..rows {
            let cy = (row as f32 + 0.5) * c;
            let dy = (cy - oy).abs();
            if dy > outer {
                continue;
            }
            let chord = (outer * outer - dy * dy).sqrt();
            let first = ((ox - chord) / c).floor().clamp(0.0, cols as f32) as u32;
            let last = ((ox + chord) / c).ceil().clamp(0.0, cols as f32) as u32;
            for col in first..last {
                let d = ((col as f32 + 0.5) * c - ox).hypot(cy - oy);
                if d > outer {
                    continue;
                }
                if d < solid {
                    px.light(row, col, ground, 0.0);
                    continue;
                }
                let f = (outer - d) / WIPE_BAND;
                let threshold = bayer(2, col, row);
                if threshold >= f {
                    continue;
                }
                if f - threshold < WIPE_FRONT {
                    px.light(row, col, AMBER, WIPE_ACCENT_INSET);
                } else {
                    px.light(row, col, ground, 0.0);
                }
            }
        }
        px
    }

    /// GPU quads spent on dithered pixels this frame (wipe cells, bloom cells and glows).
    fn dither_quads(&self) -> usize {
        let wipe = self.wipe.map_or(0, |w| self.wipe_pixels(&w).quads());
        let bloom = if self.phase == Phase::Closer && self.bloom.x > 0.002 {
            self.bloom_pixels(self.bloom.x).quads() + 2
        } else {
            0
        };
        wipe + bloom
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
        // In the closer the capsule's shell becomes the end card, drawn by `end_card`.
        if self.phase != Phase::Capsule || merge < 0.6 {
            return;
        }
        let opacity = smoothstep(0.6, 1.0, merge);
        if opacity <= 0.002 {
            return;
        }
        let press = 1.0 - 0.03 * self.pill_press.x;
        let pop = 1.0 + 0.035 * self.pill_pop.x;
        let scale = press * pop;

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
                    .scale_factor(scale),
            ),
        );
        layers.push(shell);

        let (cx, cy) = self.pill_cat_center();
        layers.push(self.cat(cx * scale, cy, PILL_CAT * scale, 1.0, opacity, 0.0));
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

    /// The end frame: the shipped capsule opens into a frosted card over a dithered horizon,
    /// the cat lands in the lockup, the motto arrives, and a code pill docks on the glass
    /// wearing exactly the classes it shows.
    fn push_closer<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        if self.phase != Phase::Closer {
            return;
        }
        self.push_bloom(layers);
        layers.push(self.end_card());
        self.push_shipped_echo(layers);
        layers.push(self.cat(
            self.cat_x.x,
            self.cat_y.x,
            self.cat_size.x,
            1.0,
            1.0,
            self.cat_tilt.x,
        ));
        self.push_lockup(layers);
        self.push_code_pill(layers);
    }

    /// Light at viewport point `(x, y)` from the amber and sky sources, each 0 outside its
    /// ellipse. `reach` scales both ellipses while the light comes up.
    fn bloom_field(&self, x: f32, y: f32, reach: f32) -> (f32, f32) {
        let sy = self.size.height + BLOOM_OUT;
        let falloff = |sx: f32| {
            let d = ((x - sx) / (BLOOM_RX * reach)).hypot((y - sy) / (BLOOM_RY * reach));
            1.0 - smoothstep(0.0, 1.0, d)
        };
        (falloff(-BLOOM_OUT), falloff(self.size.width + BLOOM_OUT))
    }

    /// The bloom's pixels: none in the smooth core, a Bayer ring where the light falls off,
    /// three quiet alpha steps so neighbouring cells still merge into runs.
    fn bloom_pixels(&self, dawn: f32) -> PixelRows {
        let c = BLOOM_CELL;
        let rows = (self.size.height / c).ceil() as u32;
        let cols = (self.size.width / c).ceil() as u32;
        // The grid hangs from the bottom edge, so the bottom row of pixels is always whole.
        let origin = (0.0, self.size.height - rows as f32 * c);
        let reach = lerp(0.42, 1.0, dawn);
        let fade = smoothstep(0.0, 0.55, dawn);
        let top = self.size.height + BLOOM_OUT - BLOOM_RY * reach;
        let mut px = PixelRows::new(c, origin, cols);
        for row in 0..rows {
            let cy = origin.1 + (row as f32 + 0.5) * c;
            if cy < top {
                continue;
            }
            for col in 0..cols {
                let (amber, sky) = self.bloom_field((col as f32 + 0.5) * c, cy, reach);
                let f = amber.max(sky);
                let density = smoothstep(0.03, 0.38, f) * (1.0 - smoothstep(0.55, 0.85, f)) * 0.5;
                // Mirrored thresholds keep the two corners symmetric.
                let bx = if amber >= sky { col } else { cols - 1 - col };
                if bayer(3, bx, rows - 1 - row) >= density {
                    continue;
                }
                let step = ((smoothstep(0.05, 0.7, f) * 3.0) as usize).min(2);
                // Rim pixels fade with the light, so the field dissolves instead of ending.
                let level = [0.05, 0.085, 0.13][step] * smoothstep(0.02, 0.22, f);
                let hue = if amber >= sky { AMBER } else { ICE };
                px.light(row, col, glaze(hue, level * fade), 0.0);
            }
        }
        px
    }

    fn push_bloom<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        let dawn = self.bloom.x;
        if dawn <= 0.002 {
            return;
        }
        let reach = lerp(0.42, 1.0, dawn);
        let fade = smoothstep(0.0, 0.55, dawn);
        let (rx, ry) = (BLOOM_RX * reach, BLOOM_RY * reach);
        let sy = self.size.height + BLOOM_OUT;
        for (sx, hue, peak) in [
            (-BLOOM_OUT, AMBER, 0.23),
            (self.size.width + BLOOM_OUT, ICE, 0.20),
        ] {
            // Seven stops trace the same smoothstep falloff as the pixel field, each glazed,
            // so the light fades evenly to the eye and ends at zero inside its own box.
            let mut gradient = String::from("radial-gradient(closest-side");
            for stop in [0.0_f32, 0.18, 0.36, 0.54, 0.70, 0.85, 1.0] {
                let c = glaze(hue, peak * fade * (1.0 - smoothstep(0.0, 1.0, stop)));
                gradient.push_str(&format!(
                    ",rgba({},{},{},{:.4}) {:.0}%",
                    c.r,
                    c.g,
                    c.b,
                    f32::from(c.a) / 255.0,
                    stop * 100.0
                ));
            }
            gradient.push(')');
            layers.push(box_tw(
                Space::new(),
                style()
                    .absolute()
                    .left_px(sx - rx)
                    .top_px(sy - ry)
                    .w_px(rx * 2.0)
                    .h_px(ry * 2.0)
                    .bg_image_raw(&gradient),
            ));
        }
        let pixels = self.bloom_pixels(dawn);
        if pixels.quads() > 0 && self.dither {
            layers.push(pixels.element());
        }
    }

    /// The capsule's shell grows into the card on one constant corner radius, and its solid
    /// fill frosts into glass over the horizon light.
    fn end_card(&self) -> Element<'_, Message> {
        let u = self.unfold.x;
        let w = lerp(PILL_W, END_W, u);
        let h = lerp(PILL_H, END_H, u);
        let y = lerp(0.0, END_Y, u);
        let frost = smoothstep(0.2, 0.9, u);
        // Smoked glass: a raised-carbon tint, a little over a third opaque, so the light
        // behind shows through blurred. White tints would blend far too bright on carbon.
        let top = mix_premul(CARBON_RAISED, IssColor::rgba(44, 48, 58, 97), frost);
        let bottom = mix_premul(CARBON_RAISED, IssColor::rgba(34, 37, 45, 74), frost);
        let plate = box_tw(
            Space::new(),
            tw!("w-full h-full bg-linear-to-b border-[1px]").merge(
                style()
                    .rounded_px(END_R - END_INSET)
                    .from_color(IssColor::rgba(48, 52, 62, (64.0 * frost).round() as u8))
                    .to_color(IssColor::rgba(48, 52, 62, 0))
                    .border_color(alpha(CARBON_HAIRLINE, 0.7 * frost)),
            ),
        );
        let mut s = tw!(
            "bg-linear-to-b bg-origin-border border-[1px] \
             shadow-[0_2px_4px_rgba(0,0,0,0.30),0_24px_48px_-16px_rgba(0,0,0,0.55),0_72px_140px_-48px_rgba(0,0,0,0.70)] \
             inset-shadow-[0_1px_0_rgba(255,255,255,0.022)]"
        )
        .merge(
            self.at(0.0, y, w, h)
                .rounded_px(END_R)
                .p_px(END_INSET)
                .from_color(top)
                .to_color(bottom)
                .border_color(alpha(CARBON_HAIRLINE, frost)),
        );
        let blur = 34.0 * frost;
        if blur > 0.25 {
            s = s.merge(style().backdrop_blur_px(blur).backdrop_saturate_factor(1.4));
        }
        box_tw(plate, s)
    }

    /// "Shipped · 0.3.0" lingers where the capsule was and dissolves as the shell opens.
    fn push_shipped_echo<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        let fade = 1.0 - smoothstep(0.0, 0.26, self.unfold.x);
        if fade <= 0.002 {
            return;
        }
        layers.push(box_tw(
            self.capsule_labels(CARBON_INK, CARBON_MUTED, IssColor::hex(0xF4A93C)),
            self.at(0.0, -8.0 * (1.0 - fade), PILL_W, PILL_H)
                .opacity_f32(fade)
                .blur_px((1.0 - fade) * 6.0),
        ));
    }

    fn push_lockup<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        let [mark, motto, footer] = self.closer_text.map(|s| s.x);
        if mark > 0.002 {
            let badge = box_tw(
                text_tw(
                    "v0.3",
                    tw!(
                        "text-[26px] font-semibold tabular-nums tracking-tight leading-none whitespace-nowrap text-[#F4A93C]"
                    ),
                ),
                tw!("h-[42px] px-[15px] rounded-full items-center justify-center border-[1px]")
                    .merge(
                        style()
                            .bg(glaze(AMBER, 0.10))
                            .border_color(glaze(AMBER, 0.30))
                            .translate_y_px(10.0),
                    ),
            );
            let wordmark = row_tw(
                [
                    text_tw(
                        "iss",
                        tw!("text-[132px] font-bold tracking-[-0.035em] leading-none whitespace-nowrap text-[#F3F4F6]"),
                    )
                    .into(),
                    badge,
                ],
                tw!("items-center gap-[20px]"),
            );
            let left = lockup_left() + LOCKUP_CAT + LOCKUP_GAP;
            let w = LOCKUP_TEXT_W + 120.0;
            layers.push(box_tw(
                wordmark,
                self.at(left + w * 0.5, LOCKUP_Y + (1.0 - mark) * 18.0, w, 150.0)
                    .items_center()
                    .justify_start()
                    .opacity_f32(clamp01(mark * 1.3))
                    .blur_px((1.0 - clamp01(mark)) * 8.0),
            ));
        }
        if motto > 0.002 {
            layers.push(box_tw(
                text_tw(
                    "Tailwind for native Rust.",
                    tw!("text-[76px] font-semibold tracking-[-0.03em] leading-none whitespace-nowrap text-[#F3F4F6]"),
                ),
                self.at(0.0, MOTTO_Y + (1.0 - motto) * 22.0, END_W, 100.0)
                    .items_center()
                    .justify_center()
                    .opacity_f32(clamp01(motto * 1.25))
                    .blur_px((1.0 - clamp01(motto)) * 8.0),
            ));
        }
        if footer > 0.002 {
            layers.push(box_tw(
                text_tw(
                    "iss.worldssmalleststudio.com",
                    tw!("text-[21px] font-medium tracking-[0.01em] whitespace-nowrap")
                        .merge(style().text_color(CARBON_MUTED)),
                ),
                self.at(0.0, FOOTER_Y + (1.0 - footer) * 10.0, 720.0, 40.0)
                    .items_center()
                    .justify_center()
                    .opacity_f32(clamp01(footer)),
            ));
        }
    }

    /// The one line of code in the film, styled by the very classes it spells out.
    fn push_code_pill<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        let k = self.code_pill.x;
        if k <= 0.002 {
            return;
        }
        let spans: [(&'static str, IssColor); 4] = [
            ("tw!", ICE),
            ("(\"", CARBON_MUTED),
            ("rounded-3xl backdrop-blur-xl shadow-2xl", CARBON_INK),
            ("\")", CARBON_MUTED),
        ];
        let code = row_tw(
            spans.map(|(text, color)| {
                text_tw(
                    text,
                    tw!("font-mono text-[23px] leading-none whitespace-nowrap")
                        .merge(style().text_color(color)),
                )
                .into()
            }),
            tw!("items-center"),
        );
        let pill = box_tw(
            code,
            tw!(
                "rounded-3xl backdrop-blur-xl shadow-2xl h-[64px] px-7 items-center justify-center \
                 border-[1px] inset-shadow-[0_1px_0_rgba(255,255,255,0.025)]"
            )
            .merge(
                style()
                    .bg(IssColor::rgba(25, 27, 32, 184))
                    .border_color(CARBON_HAIRLINE)
                    .opacity_f32(clamp01(k * 1.8))
                    .scale_factor(lerp(0.86, 1.0, k)),
            ),
        );
        layers.push(box_tw(
            pill,
            self.at(0.0, CODE_Y + (1.0 - k) * 30.0, END_W, CODE_H + 40.0)
                .items_center()
                .justify_center(),
        ));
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
        // The click lands on the pill's lower-right shoulder, so the arrow, which hangs down
        // and right of its tip, never covers the "Carbon" label.
        let toggle = (61.0, TOGGLE_Y + 15.0);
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
        self.frame_timed(studio).0
    }

    /// Renders one frame and reports where the wall-clock time went.
    fn frame_timed(&mut self, studio: &Studio) -> (Vec<u8>, FrameTime) {
        use iced::advanced::Renderer as _;

        let started = Instant::now();
        let mut element = studio.view();
        let viewed = Instant::now();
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
        let laid_out = Instant::now();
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
        let drawn = Instant::now();
        let rgba = self
            .renderer
            .screenshot(Size::new(FILM_W, FILM_H), 1.0, ground);
        iss::end_text_frame();
        let done = Instant::now();
        let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
        let time = FrameTime {
            view: ms(viewed - started),
            layout: ms(laid_out - viewed),
            draw: ms(drawn - laid_out),
            gpu: ms(done - drawn),
        };
        (rgba, time)
    }
}

/// Wall-clock milliseconds of one offscreen frame, stage by stage.
#[derive(Debug, Clone, Copy, Default)]
struct FrameTime {
    /// Building the element tree.
    view: f64,
    /// Diffing widget state and laying out.
    layout: f64,
    /// Widget update and draw into the renderer's layers.
    draw: f64,
    /// GPU render of the frame and readback of the 1920x1080 RGBA image.
    gpu: f64,
}

impl FrameTime {
    fn cpu(&self) -> f64 {
        self.view + self.layout + self.draw
    }
}

/// Per-frame samples for one window of the film timeline.
struct FrameStats {
    name: &'static str,
    from: f32,
    to: f32,
    times: Vec<FrameTime>,
    quads: Vec<usize>,
}

impl FrameStats {
    fn new(name: &'static str, from: f32, to: f32) -> Self {
        Self {
            name,
            from,
            to,
            times: Vec::new(),
            quads: Vec::new(),
        }
    }

    fn record(&mut self, t: f32, time: FrameTime, quads: usize) {
        if t >= self.from - 1e-4 && t <= self.to + 1e-4 {
            self.times.push(time);
            self.quads.push(quads);
        }
    }

    fn avg(&self, f: impl Fn(&FrameTime) -> f64) -> f64 {
        self.times.iter().map(f).sum::<f64>() / self.times.len().max(1) as f64
    }

    fn report(&self) -> String {
        fn summary(samples: Vec<f64>) -> String {
            if samples.is_empty() {
                return "no frames".to_owned();
            }
            let mut sorted = samples;
            sorted.sort_by(f64::total_cmp);
            let avg = sorted.iter().sum::<f64>() / sorted.len() as f64;
            let p95 = sorted[((sorted.len() as f64 * 0.95).ceil() as usize).max(1) - 1];
            let max = sorted[sorted.len() - 1];
            format!("avg {avg:6.2}  p95 {p95:6.2}  max {max:6.2} ms")
        }
        let col = |f: fn(&FrameTime) -> f64| summary(self.times.iter().map(f).collect());
        let quad_avg = self.quads.iter().sum::<usize>() as f64 / self.quads.len().max(1) as f64;
        let quad_max = self.quads.iter().copied().max().unwrap_or(0);
        format!(
            "{} ({:.2}s..{:.2}s, {} frames)\n  \
             view                {}\n  \
             diff+layout         {}\n  \
             update+draw         {}\n  \
             cpu subtotal        {}\n  \
             gpu render+readback {}\n  \
             total               {}\n  \
             dither quads        avg {quad_avg:.0}  max {quad_max}",
            self.name,
            self.from,
            self.to,
            self.times.len(),
            col(|t| t.view),
            col(|t| t.layout),
            col(|t| t.draw),
            col(FrameTime::cpu),
            col(|t| t.gpu),
            col(|t| t.cpu() + t.gpu),
        )
    }
}

/// Times every frame of the scripted film twice: once as filmed, once with the dithered
/// layers left out, so the report can price the dither on its own.
fn bench_wipe(csv: Option<PathBuf>) -> Result<(), String> {
    let mut film = Film::new()?;
    let script = Script::launch();
    let total = (FILM_SECONDS * FILM_FPS as f32).round() as u32;
    let windows = || {
        [
            FrameStats::new("dither wipe", 7.30, 8.50),
            FrameStats::new("closer", 10.80, FILM_SECONDS),
            FrameStats::new("whole film", 0.0, FILM_SECONDS),
        ]
    };
    let mut passes = [windows(), windows()];
    let mut rows = String::from("t,quads,view,layout,draw,gpu,control_cpu,control_gpu\n");
    let mut per_frame: Vec<(f32, usize, FrameTime)> = Vec::new();
    for (pass, stats) in passes.iter_mut().enumerate() {
        let mut studio = Studio::new(film.size, true);
        studio.dither = pass == 0;
        for frame in 0..total {
            drive(&mut studio, &script, frame);
            let (rgba, time) = film.frame_timed(&studio);
            std::hint::black_box(&rgba);
            let t = frame as f32 / FILM_FPS as f32;
            let quads = if studio.dither {
                studio.dither_quads()
            } else {
                0
            };
            for w in stats.iter_mut() {
                w.record(t, time, quads);
            }
            if pass == 0 {
                per_frame.push((t, quads, time));
            } else if let Some((t, quads, lit)) = per_frame.get(frame as usize) {
                rows.push_str(&format!(
                    "{t:.4},{quads},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}\n",
                    lit.view,
                    lit.layout,
                    lit.draw,
                    lit.gpu,
                    time.cpu(),
                    time.gpu
                ));
            }
        }
    }
    let [lit, control] = passes;
    for (w, c) in lit.iter().zip(&control) {
        println!("{}", w.report());
        println!(
            "  dither cost         cpu {:+.2} ms  gpu {:+.2} ms per frame (avg, vs a pass without dither)\n",
            w.avg(FrameTime::cpu) - c.avg(FrameTime::cpu),
            w.avg(|t| t.gpu) - c.avg(|t| t.gpu),
        );
    }
    if let Some(path) = csv {
        std::fs::write(&path, rows).map_err(|e| format!("write {}: {e}", path.display()))?;
        println!("per-frame timings: {}", path.display());
    }
    Ok(())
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
    let mut wipe_stats = FrameStats::new("dither wipe", 7.30, 8.50);
    {
        let stdin = ffmpeg.stdin.as_mut().ok_or("ffmpeg stdin unavailable")?;
        for frame in 0..total {
            drive(&mut studio, &script, frame);
            let (rgba, time) = film.frame_timed(&studio);
            wipe_stats.record(frame as f32 / FILM_FPS as f32, time, studio.dither_quads());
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
        "wrote {} ({total} frames in {:.1}s)\n{}",
        out.display(),
        started.elapsed().as_secs_f32(),
        wipe_stats.report()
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
        for bytes in [INTER_400, INTER_500, INTER_600, INTER_700, MONO_400] {
            fonts.load_font(Cow::Borrowed(bytes));
        }
        let db = fonts.raw().db_mut();
        db.set_sans_serif_family("Inter");
        db.set_monospace_family("Liberation Mono");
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
    if args.iter().any(|a| a == "--bench-wipe") {
        return bench_wipe(value_of("--csv").map(PathBuf::from));
    }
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
