//! ISS 0.3 launch showcase: one tactile studio instrument, drawn natively with ISS.
//!
//! Four layer cards rest in a matte sleeve. The front card pulls out, flips into a frosted
//! optics dial whose live backdrop blur you scrub, the canvas wipes from paper to carbon, the
//! layers collapse into a release capsule you press and hold, and the shipped capsule dissolves
//! as daylight dithers in over the carbon. The end frame is the landing page's hero in its
//! Daylight Glass look: sky and cream washes, orbit rings, the corner pixel field, the cat lockup,
//! the headline and the install command. Then paper dithers back in from the cat, so the film
//! loops onto its own first frame. Every pixel is ISS styling on Iced: `tw!` classes for the look,
//! the typed builder for spring values, real backdrop blur, real 3D perspective and concentric
//! shadows. Dithered pixels, dial ticks and sparks are plain ISS boxes on the GPU; nothing is
//! rasterized per frame.
//!
//! Interactive window (hover, drag, scrub, press and hold, `t` toggles theme, `r` restarts):
//!     cargo run --release -p iss --example v03_launch_showcase
//!
//! Deterministic 1920x1080 film at 60 fps, rendered offscreen and piped into ffmpeg:
//!     cargo run --release -p iss --example v03_launch_showcase -- --record-mp4 demo.mp4
//!
//! The square 1080x1080 cut for phone feeds: a 720x720 stage at 1.5x, bigger small type, every
//! beat filling about four fifths of the frame, and an 18 s timeline with longer looks. `--square`
//! also applies to `--stills` and `--bench-wipe`:
//!     cargo run --release -p iss --example v03_launch_showcase -- --square --record-mp4 sq.mp4
//!
//! PNG stills sampled from the same timeline:
//!     cargo run --release -p iss --example v03_launch_showcase -- --stills 0.6,2.2 --out-dir /tmp/s
//!
//! Wall-clock frame timings (view, layout, draw, GPU render and readback) for the dial, the
//! dither wipe, the ship sparks, the closer and the closing wipe, with the quad count of every
//! dithered frame:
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

const FILM_FPS: u32 = 60;

/// One cut of the film: its frame, how many device pixels each stage pixel covers, its length,
/// and every placement that changes between cuts. The 16:9 cut lays a 1920x1080 stage out 1:1.
/// The square cut renders a 720x720 stage at 1.5x into 1080x1080, with larger small type, a
/// tighter dial, a wider capsule, a stacked end frame and a slower hand, so every beat fills
/// about four fifths of a phone-width frame and every word reads at 360 px.
#[derive(Debug, Clone, Copy)]
struct Geo {
    film_w: u32,
    film_h: u32,
    /// Device pixels per stage pixel. A multiple of 1/16, so the 16 px dither cells land on
    /// whole device pixels and adjacent rows never leave a seam.
    scale: f32,
    film_seconds: f32,
    /// Small UI type (labels, readouts, chips) is set this much larger.
    type_scale: f32,

    // Beat 1: the deck.
    mouth_y: f32,
    peek_rest: [f32; 4],
    peek_fan: [f32; 4],

    // Beat 2: the lens.
    lens_y: f32,
    disc_d: f32,
    tick_r_in: f32,
    tick_minor: f32,
    tick_major: f32,
    knob_r: f32,
    /// Readout digits and their unit, in px.
    readout_px: (f32, f32),
    /// Bands behind the lens as (cx, dy from the lens center, w, h).
    strata: [(f32, f32, f32, f32); 4],
    toggle_y: f32,
    toggle_w: f32,
    toggle_h: f32,

    // Beat 3: the capsule.
    chip_w: f32,
    chip_h: f32,
    chip_x: [f32; 4],
    pill_w: f32,
    pill_h: f32,
    pill_cat: f32,
    /// The cat's inset from the pill's left end, and its gap to the label.
    pill_inset: f32,
    pill_gap: f32,
    pill_pad_r: f32,
    /// Sideways reach of the ship sparks, as a share of the 16:9 reach, so none leaves the frame.
    spark_spread: f32,
    /// Seconds from the ship to the closer.
    ship_to_closer: f32,

    // Beat 4: the closer. Rows are stage y of each block's center.
    mark_y: f32,
    mark_cat: f32,
    mark_gap: f32,
    /// Rendered width of the "ISS" word, its gap and the version pill (measured from frames),
    /// plus the cat art's own side margin, so the visible lockup centers on the frame.
    mark_text_w: f32,
    mark_word_px: f32,
    /// Version pill text size and height.
    mark_pill: (f32, f32),
    headline: &'static [&'static str],
    headline_px: f32,
    headline_y: f32,
    lede: &'static [&'static str],
    lede_px: f32,
    lede_y: f32,
    /// The two actions sit side by side, or stack so neither shrinks.
    stacked: bool,
    /// Action text size and pill height.
    action: (f32, f32),
    actions_y: f32,
    /// The orbit rings share a center near the headline, as on the site.
    orbit_y: f32,
    orbit_r: [f32; 2],
    field_cell: f32,
    /// The pixel field's corner wedges as (u0, v0, base, peak, from the bottom edge).
    wedges: [(f32, f32, f32, f32, bool); 3],
    /// Seconds since the shipped capsule began to dissolve when paper starts to dither back in.
    outro_at: f32,

    hand: Hand,
    /// Extra seconds the hand rests at moments of the 16:9 script, as (script time, extra).
    /// Every pause sits where the hand is still, so no gesture changes speed.
    dwell: [(f32, f32); 5],
}

/// Where the scripted hand goes, in stage space.
#[derive(Debug, Clone, Copy)]
struct Hand {
    /// Off stage, where it enters and leaves.
    rest: (f32, f32),
    exit: (f32, f32),
    /// Over the deck, then over the back card.
    hover_a: (f32, f32),
    hover_b: (f32, f32),
    /// Where it grabs the front card, and where it lets go.
    grab: (f32, f32),
    lift: (f32, f32),
    /// Its clicks on the Carbon toggle and the release capsule, clear of their labels.
    toggle: (f32, f32),
    pill: (f32, f32),
}

impl Geo {
    fn deck_pivot_y(&self) -> f32 {
        self.mouth_y + 40.0
    }

    fn pill_pad_l(&self) -> f32 {
        self.pill_inset + self.pill_cat + self.pill_gap
    }

    /// Film time of the moment the 16:9 script places at `t`: later by every pause before it.
    fn time(&self, t: f32) -> f32 {
        t + self
            .dwell
            .iter()
            .filter(|(at, _)| t > *at)
            .map(|(_, extra)| extra)
            .sum::<f32>()
    }

    /// When the closer begins: the hold, the ship, then the shipped capsule's short bow.
    fn closer_at(&self) -> f32 {
        self.time(8.70) + HOLD_SECONDS + self.ship_to_closer
    }
}

const WIDE: Geo = Geo {
    film_w: 1920,
    film_h: 1080,
    scale: 1.0,
    film_seconds: 15.0,
    type_scale: 1.0,
    mouth_y: -18.0,
    peek_rest: [146.0, 110.0, 74.0, 38.0],
    peek_fan: [246.0, 182.0, 118.0, 54.0],
    lens_y: -46.0,
    disc_d: 452.0,
    tick_r_in: 248.0,
    tick_minor: 10.0,
    tick_major: 19.0,
    knob_r: 257.0,
    readout_px: (92.0, 28.0),
    strata: [
        (-74.0, -132.0, 760.0, 96.0),
        (118.0, -18.0, 620.0, 96.0),
        (-46.0, 96.0, 700.0, 96.0),
        (164.0, 210.0, 380.0, 96.0),
    ],
    toggle_y: 306.0,
    toggle_w: 172.0,
    toggle_h: 58.0,
    chip_w: 148.0,
    chip_h: 52.0,
    chip_x: [-243.0, -81.0, 81.0, 243.0],
    pill_w: 520.0,
    pill_h: 104.0,
    pill_cat: 42.0,
    pill_inset: 32.0,
    pill_gap: 18.0,
    pill_pad_r: 36.0,
    spark_spread: 1.0,
    ship_to_closer: 1.10,
    mark_y: -190.0,
    mark_cat: 96.0,
    mark_gap: 16.0,
    mark_text_w: 202.0,
    mark_word_px: 68.0,
    mark_pill: (19.0, 34.0),
    headline: &["Tailwind for native Rust."],
    headline_px: 100.0,
    headline_y: -66.0,
    lede: &[
        "Style native Iced apps with the Tailwind classes you already know,",
        "checked before your app compiles.",
    ],
    lede_px: 28.0,
    lede_y: 50.0,
    stacked: false,
    action: (23.0, 70.0),
    actions_y: 160.0,
    orbit_y: 10.0,
    orbit_r: [304.0, 512.0],
    field_cell: 24.0,
    wedges: [
        (0.50, 0.62, 0.08, 0.46, false),
        (0.64, 0.40, 0.08, 0.46, false),
        (0.72, 0.42, 0.08, 0.40, true),
    ],
    outro_at: 3.42,
    hand: Hand {
        rest: (760.0, 520.0),
        exit: (840.0, 610.0),
        hover_a: (214.0, -108.0),
        hover_b: (-186.0, -226.0),
        grab: (40.0, -48.0),
        lift: (58.0, -300.0),
        toggle: (61.0, 321.0),
        pill: (64.0, 6.0),
    },
    dwell: [(0.0, 0.0); 5],
};

const SQUARE: Geo = Geo {
    film_w: 1080,
    film_h: 1080,
    scale: 1.5,
    film_seconds: 18.0,
    type_scale: 1.41,
    mouth_y: 10.0,
    peek_rest: [176.0, 134.0, 92.0, 50.0],
    peek_fan: [276.0, 202.0, 128.0, 62.0],
    lens_y: -46.0,
    disc_d: 432.0,
    tick_r_in: 236.0,
    tick_minor: 10.0,
    tick_major: 18.0,
    knob_r: 245.0,
    readout_px: (100.0, 32.0),
    strata: [
        (-40.0, -124.0, 520.0, 88.0),
        (56.0, -12.0, 490.0, 88.0),
        (-30.0, 100.0, 540.0, 88.0),
        (110.0, 200.0, 340.0, 88.0),
    ],
    toggle_y: 264.0,
    toggle_w: 212.0,
    toggle_h: 64.0,
    chip_w: 136.0,
    chip_h: 60.0,
    chip_x: [-219.0, -73.0, 73.0, 219.0],
    pill_w: 576.0,
    pill_h: 116.0,
    pill_cat: 50.0,
    pill_inset: 34.0,
    pill_gap: 20.0,
    pill_pad_r: 40.0,
    spark_spread: 0.55,
    ship_to_closer: 1.40,
    mark_y: -255.0,
    mark_cat: 80.0,
    mark_gap: 14.0,
    mark_text_w: 192.0,
    mark_word_px: 60.0,
    mark_pill: (20.0, 36.0),
    headline: &["Tailwind for", "native Rust."],
    headline_px: 110.0,
    headline_y: -81.0,
    lede: &[
        "Style native Iced apps with Tailwind classes,",
        "checked before your app compiles.",
    ],
    lede_px: 27.0,
    lede_y: 86.0,
    stacked: true,
    action: (27.0, 66.0),
    actions_y: 222.0,
    orbit_y: -40.0,
    orbit_r: [220.0, 330.0],
    field_cell: 16.0,
    wedges: [
        (0.62, 0.25, 0.08, 0.46, false),
        (0.78, 0.15, 0.08, 0.46, false),
        (0.76, 0.30, 0.08, 0.40, true),
    ],
    outro_at: 4.25,
    hand: Hand {
        rest: (420.0, 400.0),
        exit: (440.0, 430.0),
        hover_a: (190.0, -100.0),
        hover_b: (-170.0, -230.0),
        grab: (40.0, -20.0),
        lift: (58.0, -250.0),
        toggle: (72.0, 280.0),
        pill: (150.0, 8.0),
    },
    // Longer looks at the fanned cards, at 29 px of blur and at the capsule before the hold.
    dwell: [
        (1.60, 0.5),
        (2.57, 0.2),
        (5.80, 0.6),
        (6.71, 0.2),
        (8.59, 0.3),
    ],
};

/// The cut this process renders, chosen once in `main`; the interactive window is always wide.
static GEO: std::sync::OnceLock<Geo> = std::sync::OnceLock::new();

fn g() -> &'static Geo {
    GEO.get().unwrap_or(&WIDE)
}

/// A small UI type size, scaled up for the cut.
fn ts(px: f32) -> f32 {
    (px * g().type_scale).round()
}

/// Text size for small UI type, scaled for the cut.
fn type_px(px: f32) -> IssStyle {
    style().text_px(ts(px))
}

const INTER_400: &[u8] = include_bytes!("../../iss-parity/assets/fonts/Inter-Regular.otf");
const INTER_500: &[u8] = include_bytes!("../../iss-parity/assets/fonts/Inter-Medium.otf");
const INTER_600: &[u8] = include_bytes!("../../iss-parity/assets/fonts/Inter-SemiBold.otf");
const INTER_700: &[u8] = include_bytes!("../../iss-parity/assets/fonts/Inter-Bold.otf");
/// The one monospace face, used only for the install command in the closer.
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

// Daylight Glass, the landing page's default look.
const DAYLIGHT: IssColor = IssColor::hex(0xF4F8FC);
const DAY_INK: IssColor = IssColor::hex(0x111622);
const DAY_INK_2: IssColor = IssColor::hex(0x445066);
const DAY_ACCENT: IssColor = IssColor::hex(0x1E78B8);
const DAY_ACCENT_DEEP: IssColor = IssColor::hex(0x134F7B);
const DAY_BUTTON: IssColor = IssColor::hex(0x141A28);
const DAY_BUTTON_INK: IssColor = IssColor::hex(0xF8FAFD);
const DAY_SKY: IssColor = IssColor::hex(0x84C6F8);
const DAY_CREAM: IssColor = IssColor::hex(0xFCDCA4);
const SHADOW_INK: IssColor = IssColor::hex(0x0F172A);

const ICE_INK: IssColor = IssColor::hex(0x062C40);
const AMBER_INK: IssColor = IssColor::hex(0x3A2104);
const VERMILION_INK: IssColor = IssColor::hex(0xFFF4EC);
const FILL_INK: IssColor = IssColor::hex(0x1C1206);

// ============================================================================
// Geometry (stage space: origin at the viewport center, y grows downward)
// ============================================================================

const SLEEVE_W: f32 = 584.0;
const SLEEVE_H: f32 = 264.0;
const CARD_W: [f32; 4] = [462.0, 476.0, 489.0, 500.0];
/// Shorter than the sleeve, so a fully pocketed card never shows below it.
const CARD_H: f32 = 240.0;
/// Peek while a card is still inside the pocket, during the entrance and the exit.
const PEEK_POCKETED: f32 = -12.0;
const CARD_R: f32 = 30.0;

const BLUR_START: f32 = 15.0;
const HOLD_SECONDS: f32 = 1.0;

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
    /// Daylight washes coming up behind the closer, about 1.3 s and no overshoot.
    pub const DAWN: (f32, f32) = (13.0, 1.0);
}

/// Stage x of the closer lockup's left edge: cat, gap, then the word and its pill, centered.
fn lockup_left() -> f32 {
    -(g().mark_cat + g().mark_gap + g().mark_text_w) * 0.5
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

fn srgb_to_linear(channel: u8) -> f32 {
    let c = f32::from(channel) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// `color` with the alpha that lands, once the GPU blends it in linear light over `ground`, where
/// an sRGB mix of `t` toward it would. Translucent color blends in linear light, so the same alpha
/// reads differently on every ground; washes, tints and shadows are specified this way. The match
/// is exact on the channel where color and ground differ most.
fn glaze_on(color: IssColor, t: f32, ground: IssColor) -> IssColor {
    let channels = [
        (color.r, ground.r),
        (color.g, ground.g),
        (color.b, ground.b),
    ];
    let (lit, base) = channels
        .into_iter()
        .max_by_key(|&(c, g)| c.abs_diff(g))
        .unwrap_or((color.r, ground.r));
    let target = f32::from(base) + (f32::from(lit) - f32::from(base)) * clamp01(t);
    let target = srgb_to_linear(target.round() as u8);
    let (lo, hi) = (srgb_to_linear(base), srgb_to_linear(lit));
    let a = if (hi - lo).abs() > 1e-6 {
        clamp01((target - lo) / (hi - lo))
    } else {
        clamp01(t)
    };
    IssColor::rgba(color.r, color.g, color.b, (a * 255.0).round() as u8)
}

fn alpha(c: IssColor, a: f32) -> IssColor {
    IssColor::rgba(c.r, c.g, c.b, (f32::from(c.a) * clamp01(a)).round() as u8)
}

/// The landing page's `shadow-sm`, scaled to the film and re-glazed for linear-light blending.
fn soft_shadow() -> String {
    let a = |t: f32| f32::from(glaze_on(SHADOW_INK, t, DAYLIGHT).a) / 255.0;
    format!(
        "shadow-[0_2px_3px_rgba(15,23,42,{:.3}),0_10px_28px_rgba(15,23,42,{:.3})] \
         inset-shadow-[0_1px_0_rgba(255,255,255,0.92)]",
        a(0.04),
        a(0.045)
    )
}

/// The landing page's primary button shadow, scaled the same way.
fn button_shadow() -> String {
    let a = f32::from(glaze_on(SHADOW_INK, 0.14, DAYLIGHT).a) / 255.0;
    format!("shadow-[0_2px_3px_rgba(15,23,42,{a:.3}),0_12px_30px_rgba(15,23,42,{a:.3})]")
}

/// One of the site's dither wedges at signed depth `t`: none outside, rising from `base` on its
/// edge to `peak` in its corner.
fn wedge(t: f32, base: f32, peak: f32) -> Option<f32> {
    (t > 0.0).then(|| base + (peak - base) * t.powf(0.85))
}

/// Pixel field density at frame point `(u, v)` in 0..1, the landing page's rule: two nested
/// wedges in the top-right corner and one in the bottom-right, where overlaps add up and gain a
/// little extra, capped below solid. Each cut places its wedge edges clear of its copy.
fn field_density(u: f32, v: f32) -> f32 {
    let wedges = g().wedges.map(|(u0, v0, base, peak, from_bottom)| {
        let depth = if from_bottom { 1.0 - v } else { v };
        wedge((u - u0) / (1.0 - u0) - depth / v0, base, peak)
    });
    let (sum, hits) = wedges
        .iter()
        .flatten()
        .fold((0.0, 0u32), |(sum, hits), d| (sum + d, hits + 1));
    if hits == 0 {
        0.0
    } else {
        (sum + 0.16 * (hits - 1) as f32).min(0.94)
    }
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
    /// The ground the wipe grows in, cell by cell.
    incoming: IssColor,
    /// The ground it replaces, drawn underneath until the wipe lands.
    outgoing: IssColor,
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
    cat_x: Spring,
    cat_y: Spring,
    cat_size: Spring,
    cat_tilt: Spring,
    /// Lockup, headline, lede and actions, rising in that order.
    closer_text: [Spring; 4],
    /// The daylight washes and orbit rings coming up behind the hero.
    dawn: Spring,
    /// Set once the closing wipe back to paper has started.
    outro: bool,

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
            cat_x: Spring::new(0.0, motion::HERO, 0.02),
            cat_y: Spring::new(0.0, motion::HERO, 0.02),
            cat_size: Spring::new(g().pill_cat, motion::HERO, 0.02),
            cat_tilt: Spring::new(0.0, (150.0, 0.45), 0.01),
            closer_text: [unit(motion::HERO); 4],
            dawn: unit(motion::DAWN),
            outro: false,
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
                // Once daylight has settled, the end frame wipes back to paper and starts over.
                Phase::Closer => {
                    if self.closer_since() > 1.0 {
                        let origin = self.pointer.unwrap_or_else(|| self.cat_point());
                        self.start_outro(origin);
                    }
                }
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

    /// The light ground of the current beat: daylight in the closer, paper everywhere else.
    fn light_ground(&self) -> IssColor {
        if self.phase == Phase::Closer && !self.outro {
            DAYLIGHT
        } else {
            PAPER
        }
    }

    fn settled_ground(&self) -> IssColor {
        if self.dark {
            CARBON
        } else {
            self.light_ground()
        }
    }

    fn start_wipe(&mut self, origin: Point, to_dark: bool) {
        if let Some(w) = self.wipe {
            self.dark = w.to_dark;
        }
        if self.dark == to_dark {
            self.wipe = None;
            return;
        }
        let outgoing = self.settled_ground();
        let incoming = if to_dark { CARBON } else { self.light_ground() };
        self.wipe = Some(Wipe {
            origin,
            started: self.clock,
            to_dark,
            incoming,
            outgoing,
        });
    }

    /// A wipe that always runs and lands on a light ground, also from one light ground to another.
    fn start_light_wipe(&mut self, origin: Point, outgoing: IssColor, incoming: IssColor) {
        self.dark = false;
        self.wipe = Some(Wipe {
            origin,
            started: self.clock,
            to_dark: false,
            incoming,
            outgoing,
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
                let dark = |c: IssColor| if c == CARBON { 1.0 } else { 0.0 };
                lerp(dark(w.outgoing), dark(w.incoming), inside)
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
                    self.start_outro(p);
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
        self.front_y.to(g().lens_y);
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

    /// Daylight dithers out from behind the shipped capsule while the cat flies up to the lockup.
    fn enter_closer(&mut self) {
        let outgoing = if self.target_dark() { CARBON } else { PAPER };
        self.phase = Phase::Closer;
        self.phase_started = self.clock;
        self.start_light_wipe(Point::ORIGIN, outgoing, DAYLIGHT);
        let (cx, cy) = self.pill_cat_center();
        self.cat_x.snap(cx);
        self.cat_y.snap(cy);
        self.cat_size.snap(g().pill_cat);
        self.cat_x.to(lockup_left() + g().mark_cat * 0.5);
        self.cat_y.to(g().mark_y);
        self.cat_size.to(g().mark_cat);
        self.cat_tilt.kick(-60.0);
    }

    /// Stage point of the cat's resting place in the lockup, where the closing wipe begins.
    fn cat_point(&self) -> Point {
        Point::new(self.cat_x.target, self.cat_y.target)
    }

    /// Paper dithers back in over the end frame, drawn above it, so the film ends where it
    /// began. The scene restarts once the wipe completes.
    fn start_outro(&mut self, origin: Point) {
        if self.outro {
            return;
        }
        self.outro = true;
        self.start_light_wipe(origin, DAYLIGHT, PAPER);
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
                    self.start_wipe(Point::new(0.0, g().toggle_y), true);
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
                // The washes come up as daylight clears the last carbon corners, so no tint ever
                // lands on carbon.
                if since >= 0.46 {
                    self.dawn.to(1.0);
                }
                for (i, at) in [0.30, 0.42, 0.56, 0.70].into_iter().enumerate() {
                    if since >= at {
                        self.closer_text[i].to(1.0);
                    }
                }
                if since >= g().outro_at {
                    self.start_outro(self.cat_point());
                }
                // The closing wipe has landed on paper: start over, exactly like frame 0.
                if self.outro && self.wipe.is_none() {
                    self.restart_scene(self.clock);
                    return;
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
            if since_ship >= g().ship_to_closer {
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
                let ny = ((p.y - g().deck_pivot_y()) / 280.0).clamp(-1.0, 1.0);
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
            // The closer's sky keeps drifting until the scene wipes back to paper and restarts.
            Phase::Closer => true,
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
            &mut self.dawn,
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
        let peek = lerp(g().peek_rest[i], g().peek_fan[i], self.fan.x) + self.lift[i].x;
        let risen = lerp(PEEK_POCKETED, peek, self.card_rise[i].x);
        lerp(risen, PEEK_POCKETED, self.deck_exit.x)
    }

    fn card_top(&self, i: usize) -> f32 {
        g().mouth_y + self.sleeve_offset() - self.card_peek(i)
    }

    fn front_layout_center(&self) -> (f32, f32) {
        (0.0, self.card_top(3) + CARD_H * 0.5)
    }

    fn front_rest_center(&self) -> (f32, f32) {
        let peek = lerp(g().peek_rest[3], g().peek_fan[3], self.fan.target);
        (0.0, g().mouth_y - peek + CARD_H * 0.5)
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
            && p.y > g().mouth_y - g().peek_fan[0] - 20.0
            && p.y < g().mouth_y + SLEEVE_H + 10.0
    }

    fn hovered_card(&self, p: Point) -> Option<usize> {
        if p.y > g().mouth_y + 8.0 {
            return None;
        }
        (0..4)
            .rev()
            .find(|&i| p.y >= self.card_top(i) && p.x.abs() < CARD_W[i] * 0.5)
    }

    fn front_hit(&self, p: Point) -> bool {
        let top = self.card_top(3);
        p.x.abs() < CARD_W[3] * 0.5 && p.y >= top - 6.0 && p.y <= g().mouth_y + 24.0
    }

    fn dial_ring_hit(&self, p: Point) -> bool {
        let r = ((p.x).powi(2) + (p.y - g().lens_y).powi(2)).sqrt();
        r > g().disc_d * 0.5 - 30.0 && r < g().knob_r + 46.0
    }

    fn toggle_hit(&self, p: Point) -> bool {
        p.x.abs() < g().toggle_w * 0.5 + 6.0
            && (p.y - g().toggle_y).abs() < g().toggle_h * 0.5 + 6.0
    }

    fn pill_hit(&self, p: Point) -> bool {
        p.x.abs() < g().pill_w * 0.5 && p.y.abs() < g().pill_h * 0.5 + 4.0
    }

    /// Dial value (blur in px, one tick per px) from the pointer angle, 0 at twelve o'clock.
    fn value_from_pointer(&self, p: Point) -> f32 {
        let a = (p.y - g().lens_y).atan2(p.x).to_degrees();
        let from_top = (a + 90.0).rem_euclid(360.0);
        (from_top / 6.0).clamp(2.0, 58.0)
    }

    fn pill_cat_center(&self) -> (f32, f32) {
        (-g().pill_w * 0.5 + g().pill_inset + g().pill_cat * 0.5, 0.0)
    }

    // ------------------------------------------------------------------------
    // View
    // ------------------------------------------------------------------------

    fn view(&self) -> Element<'_, Message> {
        let mut layers: Vec<Element<'_, Message>> = Vec::with_capacity(64);
        layers.push(self.ground());
        // The shipped capsule sinks under the daylight that dithers out of its center.
        let sinking = self.phase == Phase::Closer;
        if sinking {
            self.push_capsule(&mut layers);
        }
        // Wipes grow under the scene, which recolors itself across the front. The closing wipe
        // instead covers the end frame, so paper is all that is left when the film loops.
        if !self.outro {
            self.push_wipe(&mut layers);
        }
        self.push_strata(&mut layers);
        self.push_deck(&mut layers);
        self.push_lens(&mut layers);
        self.push_toggle(&mut layers);
        if !sinking {
            self.push_capsule(&mut layers);
        }
        self.push_sparks(&mut layers);
        self.push_closer(&mut layers);
        if self.outro {
            self.push_wipe(&mut layers);
        }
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
        let base = self
            .wipe
            .map_or_else(|| self.settled_ground(), |w| w.outgoing);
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
        let ground = w.incoming;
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

    /// GPU quads spent on dithered pixels this frame (wipe cells and the closer's pixel field).
    fn dither_quads(&self) -> usize {
        let wipe = self.wipe.map_or(0, |w| self.wipe_pixels(&w).quads());
        let field = if self.phase == Phase::Closer {
            self.field_pixels(self.field_reveal()).quads()
        } else {
            0
        };
        wipe + field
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
        let pivot_y = self.size.height * 0.5 + g().deck_pivot_y() + self.sleeve_offset();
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
            cy + CARD_H * 0.5 < g().mouth_y + self.sleeve_offset() + 4.0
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
                    tw!("font-semibold tracking-tight whitespace-nowrap")
                        .merge(type_px(17.0))
                        .merge(style().text_color(ink)),
                )
                .into(),
                text_tw(
                    readout,
                    tw!("font-medium tabular-nums whitespace-nowrap")
                        .merge(type_px(15.0))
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
        let cy = g().mouth_y + off + SLEEVE_H * 0.5;
        let left = self.size.width * 0.5 - SLEEVE_W * 0.5;
        let top = self.size.height * 0.5 + g().mouth_y + off;
        // Leaving, the sleeve drops back in depth: it shrinks and defocuses as it fades.
        let scale = lerp(0.95, 1.0, self.sleeve_in.x) * lerp(1.0, 0.9, self.deck_exit.x);
        let brand = row_tw(
            [
                text_tw(
                    "iss",
                    tw!("font-semibold tracking-tight")
                        .merge(type_px(20.0))
                        .merge(style().text_color(SLEEVE_INK)),
                )
                .into(),
                text_tw(
                    "studio deck",
                    tw!("font-medium")
                        .merge(type_px(15.0))
                        .merge(style().text_color(SLEEVE_INK)),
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
                            tw!("font-medium tabular-nums")
                                .merge(type_px(15.0))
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
                            tw!("font-semibold tracking-tight whitespace-nowrap text-[#141619]")
                                .merge(type_px(17.0)),
                        )
                        .into(),
                        text_tw(
                            format!("{:.0} px", self.blur.x),
                            tw!("font-medium tabular-nums whitespace-nowrap text-[#5A606A]")
                                .merge(type_px(15.0)),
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
                            tw!("rounded-full bg-[#38BDF8]")
                                .merge(style().w_px(ts(10.0)).h_px(ts(10.0))),
                        ),
                        text_tw(
                            "Pull to look through",
                            tw!("font-medium whitespace-nowrap text-[#5A606A]")
                                .merge(type_px(15.0)),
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
        let mut w = lerp(CARD_W[3], g().disc_d, m);
        let mut h = lerp(CARD_H, g().disc_d, m);
        let mut radius = lerp(CARD_R, g().disc_d * 0.5, m);
        let mut x = cx;
        let mut y = cy;
        if exit > 0.0 {
            w = lerp(w, g().chip_w, exit);
            h = lerp(h, g().chip_h, exit);
            radius = lerp(radius, g().chip_h * 0.5, exit);
            x = lerp(x, g().chip_x[3], exit);
            y = lerp(y, 0.0, exit);
        }
        if merge > 0.0 {
            w = lerp(w, g().pill_w, merge);
            h = lerp(h, g().pill_h, merge);
            radius = lerp(radius, g().pill_h * 0.5, merge);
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
                    tw!("font-medium whitespace-nowrap")
                        .merge(type_px(16.0))
                        .merge(style().text_color(muted)),
                )
                .into(),
                row_tw(
                    [
                        rolling_number(self.readout.x.max(0.0), 2, g().readout_px.0, ink),
                        box_tw(
                            text_tw(
                                "px",
                                tw!("font-medium")
                                    .merge(style().text_px(g().readout_px.1).text_color(muted)),
                            ),
                            style().pb_px(g().readout_px.0 * 0.195),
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
                    tw!("rounded-full bg-[#E9F7FE] shadow-[0_0_0_3px_rgba(56,189,248,0.35)]")
                        .merge(style().w_px(ts(12.0)).h_px(ts(12.0))),
                ),
                text_tw(
                    "Glass",
                    tw!("font-semibold tracking-tight whitespace-nowrap")
                        .merge(type_px(17.0))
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
        let (cx, dy, w, h) = g().strata[i];
        let color = [ICE, AMBER, VERMILION, PAPER_INK][i];
        (cx, g().lens_y + dy, w, h, color)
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
                    x = lerp(x, g().chip_x[i], c);
                    y = lerp(y, 0.0, c);
                    w = lerp(w, g().chip_w, c);
                    h = lerp(h, g().chip_h, c);
                    fill = mix(color, CARBON_RAISED, smoothstep(0.74, 0.97, c));
                    label_alpha = smoothstep(0.82, 1.0, c) * (1.0 - smoothstep(0.05, 0.45, merge));
                }
                if merge > 0.0 {
                    x = lerp(x, 0.0, merge);
                    w = lerp(w, g().pill_w, merge);
                    h = lerp(h, g().pill_h, merge);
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
                        style()
                            .w_px(ts(12.0))
                            .h_px(ts(12.0))
                            .rounded_full()
                            .bg(color),
                    ),
                    text_tw(
                        label,
                        tw!("font-semibold tracking-tight whitespace-nowrap")
                            .merge(type_px(17.0))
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
        let dark = self.darkness_at(Point::new(0.0, g().lens_y));
        let active_color = mix(IssColor::hex(0x0EA5E9), ICE, dark);
        let idle_color = mix(
            IssColor::rgba(20, 22, 25, 64),
            IssColor::rgba(243, 244, 246, 46),
            dark,
        );
        let value = self.blur.x;
        let shown = (reveal * 60.0).round() as usize;
        // Each tick is a round-capped ISS box turned to its angle. Ticks of one length and color
        // share one cached GPU capture, so a frame costs 60 warped quads and no rasterization.
        let ticks: Vec<Element<'a, Message>> = (0..shown.min(60))
            .map(|k| {
                let deg = k as f32 * 6.0;
                let a = (deg - 90.0).to_radians();
                let len = if k % 5 == 0 {
                    g().tick_major
                } else {
                    g().tick_minor
                };
                let (width, color) = if (k as f32) <= value + 0.001 {
                    (2.5, active_color)
                } else {
                    (2.0, idle_color)
                };
                let mid = g().tick_r_in + len * 0.5;
                let (cx, cy) = (a.cos() * mid, g().lens_y + a.sin() * mid);
                // The box runs along the radius; round caps add half the stroke at each end.
                let (w, h) = (width, len + width);
                let s = match k % 15 {
                    0 if k % 30 == 0 => self.at(cx, cy, w, h),
                    0 => self.at(cx, cy, h, w),
                    _ => self.at(cx, cy, w, h).rotate(deg),
                };
                box_tw(Space::new(), s.rounded_full().bg(color).opacity_f32(fade))
            })
            .collect();
        layers.push(stack_tw(ticks, style().absolute().inset_0()));

        let knob = self.knob_in.x;
        if knob > 0.002 {
            let a = (value * 6.0 - 90.0).to_radians();
            let kx = a.cos() * g().knob_r;
            let ky = g().lens_y + a.sin() * g().knob_r;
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
        let dark = self.darkness_at(Point::new(0.0, g().toggle_y));
        let bg = mix(PAPER_CARD, CARBON_RAISED, dark);
        let ink = mix(PAPER_INK, CARBON_INK, dark);
        // A crescent: a disc of ink with a disc of the pill's own fill biting into it.
        let k = ts(18.0) / 18.0;
        let moon = stack_tw(
            [
                box_tw(
                    Space::new(),
                    style()
                        .absolute()
                        .left_px(0.0)
                        .top_px(0.0)
                        .w_px(18.0 * k)
                        .h_px(18.0 * k)
                        .rounded_full()
                        .bg(ink),
                ),
                box_tw(
                    Space::new(),
                    style()
                        .absolute()
                        .left_px(6.5 * k)
                        .top_px(-3.5 * k)
                        .w_px(15.0 * k)
                        .h_px(15.0 * k)
                        .rounded_full()
                        .bg(bg),
                ),
            ],
            style().relative().w_px(18.0 * k).h_px(18.0 * k),
        );
        let content = row_tw(
            [
                moon,
                text_tw(
                    "Carbon",
                    tw!("font-semibold tracking-tight whitespace-nowrap")
                        .merge(type_px(18.0))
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
                self.at(0.0, g().toggle_y + lift, g().toggle_w, g().toggle_h)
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
                tw!("font-semibold tracking-tight whitespace-nowrap")
                    .merge(type_px(22.0))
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
                    .pl_px(g().pill_pad_l())
                    .pr_px(g().pill_pad_r)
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
            tw!("font-semibold tabular-nums whitespace-nowrap")
                .merge(type_px(22.0))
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
            tw!("font-semibold tabular-nums whitespace-nowrap")
                .merge(type_px(22.0))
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
        // In the closer the shipped capsule lies under the daylight wipe, which eats it cell by
        // cell from its center within a few frames; its cat has already taken off for the lockup.
        let opacity = match self.phase {
            Phase::Capsule if merge >= 0.6 => smoothstep(0.6, 1.0, merge),
            Phase::Closer if self.wipe.is_some() && self.closer_since() < 0.4 => 1.0,
            _ => return,
        };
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
                self.at(0.0, 0.0, g().pill_w, g().pill_h)
                    .opacity_f32(opacity)
                    .scale_factor(scale),
            ),
        );
        layers.push(shell);

        if self.phase == Phase::Capsule {
            let (cx, cy) = self.pill_cat_center();
            layers.push(self.cat(cx * scale, cy, g().pill_cat * scale, 1.0, opacity, 0.0));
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
        let ax = g().pill_w * 0.5 + 14.0;
        let ay = g().pill_h * 0.5 + 14.0;
        let r0 = 1.0 + 0.10 * e;
        let r1 = 1.0 + 0.10 * e + 0.22 * (1.0 - e * 0.7);
        let stroke = 3.5;
        // Each spark is a round-capped ISS box laid along its streak, warped on the GPU.
        let sparks: Vec<Element<'a, Message>> = (0..14)
            .map(|k| {
                let th = (k as f32 * (360.0 / 14.0) + 9.0).to_radians();
                let (s, c) = th.sin_cos();
                let reach = |r: f32| {
                    (
                        c * ax * r.powf(0.85 * g().spark_spread)
                            + c * 40.0 * g().spark_spread * (r - 1.0),
                        s * ay * r + s * 60.0 * (r - 1.0),
                    )
                };
                let (x1, y1) = reach(r0);
                let (x2, y2) = reach(r1);
                let (dx, dy) = (x2 - x1, y2 - y1);
                let color = if k % 2 == 0 { SIGNAL } else { AMBER };
                box_tw(
                    Space::new(),
                    self.at(
                        (x1 + x2) * 0.5,
                        (y1 + y2) * 0.5,
                        stroke,
                        dx.hypot(dy) + stroke,
                    )
                    .rotate(dy.atan2(dx).to_degrees() - 90.0)
                    .rounded_full()
                    .bg(color)
                    .opacity_f32(fade),
                )
            })
            .collect();
        layers.push(stack_tw(sparks, style().absolute().inset_0()));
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

    /// The end frame, composed like the landing page's hero: daylight washes and orbit rings
    /// come up, the corner pixel field dithers in, the cat lands in the lockup, and the
    /// headline, lede and actions rise in after it.
    fn push_closer<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        if self.phase != Phase::Closer {
            return;
        }
        self.push_daylight(layers);
        let (x, y) = (self.cat_x.x, self.cat_y.x);
        layers.push(self.cat(
            x,
            y,
            self.cat_size.x,
            self.darkness_at(Point::new(x, y)),
            1.0,
            self.cat_tilt.x,
        ));
        self.push_hero(layers);
    }

    /// Seconds since the shipped capsule began to dissolve.
    fn closer_since(&self) -> f32 {
        self.clock - self.phase_started
    }

    /// How much of the pixel field has dithered in, 0 to 1.
    fn field_reveal(&self) -> f32 {
        smoothstep(0.50, 1.35, self.closer_since())
    }

    /// A soft elliptical wash: a radial gradient on a box clipped to the stage, since layout
    /// caps an absolute box at its parent's size, with the ellipse placed in it explicitly.
    /// Whole pixels and no repeat, so no fractional edge row picks up a repeat of the gradient.
    /// `stops` are (radius fraction, sRGB mix toward `color` over `ground`).
    fn glow<'a>(
        &self,
        center: (f32, f32),
        radii: (f32, f32),
        color: IssColor,
        ground: IssColor,
        stops: &[(f32, f32)],
    ) -> Option<Element<'a, Message>> {
        let ((cx, cy), (rx, ry)) = (center, radii);
        let left = (cx - rx).max(0.0).floor();
        let top = (cy - ry).max(0.0).floor();
        let right = (cx + rx).min(self.size.width).ceil();
        let bottom = (cy + ry).min(self.size.height).ceil();
        if right <= left || bottom <= top {
            return None;
        }
        let mut gradient = format!(
            "radial-gradient(ellipse {rx:.1}px {ry:.1}px at {:.1}px {:.1}px",
            cx - left,
            cy - top
        );
        for &(at, t) in stops {
            let c = glaze_on(color, t, ground);
            gradient.push_str(&format!(
                ",rgba({},{},{},{:.4}) {:.1}%",
                c.r,
                c.g,
                c.b,
                f32::from(c.a) / 255.0,
                at * 100.0
            ));
        }
        gradient.push(')');
        Some(box_tw(
            Space::new(),
            style()
                .absolute()
                .left_px(left)
                .top_px(top)
                .w_px(right - left)
                .h_px(bottom - top)
                .bg_image_raw(&gradient)
                .bg_no_repeat(),
        ))
    }

    /// The landing page's Daylight Glass backdrop: a sky wash over the top, warm cream from the
    /// lower left, a little sky in the lower right, a white halo behind the copy, two faint orbit
    /// rings and the corner pixel field. Through the hold only the smooth layers move: the sky
    /// brightens and drifts, and two small moons travel their ring.
    fn push_daylight<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        let dawn = self.dawn.x;
        let since = self.closer_since();
        let (w, h) = (self.size.width, self.size.height);
        if dawn > 0.002 {
            let swell = smoothstep(1.2, g().outro_at, since);
            let falloff = |peak: f32| {
                [0.0_f32, 0.18, 0.36, 0.54, 0.70, 0.85, 1.0]
                    .map(|s| (s, peak * dawn * (1.0 - smoothstep(0.0, 1.0, s))))
            };
            let veil = mix(DAYLIGHT, DAY_SKY, 0.3);
            let washes = [
                self.glow(
                    (w * (0.47 + 0.04 * swell), -0.06 * h),
                    (0.62 * w, 0.80 * h),
                    DAY_SKY,
                    DAYLIGHT,
                    &falloff(0.60 * (1.0 + 0.10 * swell)),
                ),
                self.glow(
                    (0.08 * w, 1.08 * h),
                    (0.55 * w, 0.55 * h),
                    DAY_CREAM,
                    DAYLIGHT,
                    &falloff(0.46),
                ),
                self.glow(
                    (1.02 * w, 1.04 * h),
                    (0.36 * w, 0.50 * h),
                    DAY_SKY,
                    DAYLIGHT,
                    &falloff(0.22),
                ),
                self.glow(
                    (0.5 * w, 0.5 * h - 16.0),
                    (0.40 * w, 0.46 * h),
                    IssColor::WHITE,
                    veil,
                    &[
                        (0.0, 0.66 * dawn),
                        (0.48, 0.34 * dawn),
                        (0.76, 0.0),
                        (1.0, 0.0),
                    ],
                ),
            ];
            layers.extend(washes.into_iter().flatten());
            self.push_orbits(layers, dawn, since);
        }
        if self.dither {
            let field = self.field_pixels(self.field_reveal());
            if field.quads() > 0 {
                layers.push(field.element());
            }
        }
    }

    /// Two faint concentric rings around the copy, as on the site, each with a small moon.
    fn push_orbits<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>, dawn: f32, since: f32) {
        let ink = glaze_on(DAY_INK, 0.075 * dawn, DAYLIGHT);
        let ring = |cx: f32, cy: f32, d: f32| -> Element<'a, Message> {
            box_tw(
                Space::new(),
                tw!("rounded-full border-[2px]").merge(self.at(cx, cy, d, d).border_color(ink)),
            )
        };
        for r in g().orbit_r {
            layers.push(ring(0.0, g().orbit_y, 2.0 * r));
        }
        for (r, start, d) in [
            (g().orbit_r[1], -24.0_f32, 18.0),
            (g().orbit_r[0], 153.0, 24.0),
        ] {
            let a = (start + 4.0 * since).to_radians();
            layers.push(ring(a.cos() * r, g().orbit_y + a.sin() * r, d));
        }
    }

    /// The site's corner pixel field: ordered-dither cells whose density climbs toward the
    /// top-right and bottom-right corners and stays clear of the copy. Cells come in by their
    /// Bayer rank, densest first, and then hold still, so no cell ever pops on its own.
    fn field_pixels(&self, reveal: f32) -> PixelRows {
        let c = g().field_cell;
        let (w, h) = (self.size.width, self.size.height);
        let cols = (w / c).ceil() as u32;
        let rows = (h / c).ceil() as u32;
        let color = glaze_on(DAY_ACCENT, 0.18, DAYLIGHT);
        let mut px = PixelRows::new(c, (0.0, 0.0), cols);
        if reveal <= 0.0 {
            return px;
        }
        for row in 0..rows {
            let v = (row as f32 + 0.5) * c / h;
            for col in 0..cols {
                let density = field_density((col as f32 + 0.5) * c / w, v);
                if density > 0.0 && bayer(2, col, row) < density * reveal {
                    px.light(row, col, color, 0.0);
                }
            }
        }
        px
    }

    fn push_hero<'a>(&'a self, layers: &mut Vec<Element<'a, Message>>) {
        let [mark, headline, lede, actions] = self.closer_text.map(|s| s.x);
        let geo = g();
        let w = self.size.width;
        // Every block rises into place out of a soft blur.
        let arrive = |s: IssStyle, k: f32| {
            let s = s.opacity_f32(clamp01(k * 1.3));
            let blur = (1.0 - clamp01(k)) * 8.0;
            if blur > 0.05 { s.blur_px(blur) } else { s }
        };
        let line = glaze_on(DAY_INK, 0.085, DAYLIGHT);
        if mark > 0.002 {
            let (pill_px, pill_h) = geo.mark_pill;
            let pill = box_tw(
                text_tw(
                    "v0.3",
                    tw!("font-semibold tabular-nums leading-none whitespace-nowrap")
                        .merge(style().text_px(pill_px).text_color(DAY_ACCENT_DEEP)),
                ),
                runtime_tw(&format!(
                    "rounded-full items-center justify-center border-[1px] {}",
                    soft_shadow()
                ))
                .merge(
                    style()
                        .h_px(pill_h)
                        .px_px((pill_h * 0.47).round())
                        .bg(glaze_on(DAY_ACCENT, 0.10, DAYLIGHT))
                        .border_color(line),
                ),
            );
            let word = text_tw(
                "ISS",
                tw!("font-bold tracking-[-0.045em] leading-none whitespace-nowrap")
                    .merge(style().text_px(geo.mark_word_px).text_color(DAY_INK)),
            );
            let lockup = row_tw(
                [word.into(), pill],
                tw!("items-center").merge(style().gap_px((geo.mark_word_px * 0.265).round())),
            );
            let left = lockup_left() + geo.mark_cat + geo.mark_gap;
            let span = geo.mark_text_w + 60.0;
            layers.push(box_tw(
                lockup,
                arrive(
                    self.at(
                        left + span * 0.5,
                        geo.mark_y + (1.0 - mark) * 18.0,
                        span,
                        geo.mark_cat + 20.0,
                    )
                    .items_center()
                    .justify_start(),
                    mark,
                ),
            ));
        }
        let lines = |texts: &'static [&'static str], classes: IssStyle, gap: f32| {
            let rows: Vec<Element<'a, Message>> = texts
                .iter()
                .map(|&text| text_tw(text, classes.clone()).into())
                .collect();
            col_tw(rows, tw!("items-center").merge(style().gap_px(gap.round())))
        };
        if headline > 0.002 {
            let px = geo.headline_px;
            let n = geo.headline.len() as f32;
            layers.push(box_tw(
                lines(
                    geo.headline,
                    tw!("font-bold tracking-[-0.04em] leading-none whitespace-nowrap")
                        .merge(style().text_px(px).text_color(DAY_INK)),
                    px * 0.04,
                ),
                arrive(
                    self.at(
                        0.0,
                        geo.headline_y + (1.0 - headline) * 22.0,
                        w,
                        (n * px * 1.1 + 30.0).round(),
                    )
                    .items_center()
                    .justify_center(),
                    headline,
                ),
            ));
        }
        if lede > 0.002 {
            let px = geo.lede_px;
            let n = geo.lede.len() as f32;
            layers.push(box_tw(
                lines(
                    geo.lede,
                    tw!("leading-none whitespace-nowrap")
                        .merge(style().text_px(px).text_color(DAY_INK_2)),
                    px * 0.54,
                ),
                arrive(
                    self.at(
                        0.0,
                        geo.lede_y + (1.0 - lede) * 18.0,
                        w,
                        (n * px * 1.6 + 30.0).round(),
                    )
                    .items_center()
                    .justify_center(),
                    lede,
                ),
            ));
        }
        if actions > 0.002 {
            let (px, h) = geo.action;
            let label = |text: &'static str| -> Element<'a, Message> {
                text_tw(
                    text,
                    tw!("font-semibold leading-none whitespace-nowrap")
                        .merge(style().text_px(px).text_color(DAY_BUTTON_INK)),
                )
                .into()
            };
            let primary = box_tw(
                row_tw(
                    [label("iss.worldssmalleststudio.com"), label("\u{2192}")],
                    tw!("items-center").merge(style().gap_px((px * 0.52).round())),
                ),
                runtime_tw(&format!(
                    "rounded-full items-center justify-center {}",
                    button_shadow()
                ))
                .merge(style().h_px(h).px_px((h * 0.49).round()).bg(DAY_BUTTON)),
            );
            // The install command is the one line of code in the frame, so it alone is mono. The
            // bundled face is named outright: the generic monospace family would resolve
            // through the system fonts on first use, a visible stall in the live window.
            let code = |text: &'static str, color: IssColor| -> Element<'a, Message> {
                text_tw(
                    text,
                    tw!("leading-none whitespace-nowrap").merge(
                        style()
                            .text_px(px)
                            .font_family_custom("Liberation Mono")
                            .text_color(color),
                    ),
                )
                .into()
            };
            let command = box_tw(
                row_tw(
                    [
                        code("$", DAY_ACCENT),
                        code("\u{a0}cargo add iced iss", DAY_INK),
                    ],
                    tw!("items-center"),
                ),
                runtime_tw(&format!(
                    "rounded-full items-center justify-center border-[1px] {}",
                    soft_shadow()
                ))
                .merge(
                    style()
                        .h_px(h)
                        .px_px((h * 0.43).round())
                        .bg(glaze_on(IssColor::WHITE, 0.80, DAYLIGHT))
                        .border_color(line),
                ),
            );
            // Side by side on a wide frame; stacked on a square one, so neither pill shrinks.
            let (pair, block_h) = if geo.stacked {
                (
                    col_tw(
                        [primary, command],
                        tw!("items-center").merge(style().gap_px((h * 0.22).round())),
                    ),
                    (h * 2.22 + 40.0).round(),
                )
            } else {
                (
                    row_tw([primary, command], tw!("items-center gap-[20px]")),
                    h + 40.0,
                )
            };
            layers.push(box_tw(
                pair,
                arrive(
                    self.at(0.0, geo.actions_y + (1.0 - actions) * 16.0, w, block_h)
                        .items_center()
                        .justify_center(),
                    actions,
                ),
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
    /// The film's hand. Times are the 16:9 script's; the square cut stretches them through
    /// `Geo::time`, which only lengthens the pauses between gestures.
    fn launch() -> Self {
        let geo = g();
        let hand = geo.hand;
        let at = |t: f32| geo.time(t);
        let knob_deg = BLUR_START * 6.0 - 90.0;
        let ring = |deg: f32| {
            let a = deg.to_radians();
            (a.cos() * geo.knob_r, geo.lens_y + a.sin() * geo.knob_r)
        };
        let knob = ring(knob_deg);
        let scrub_look = 29.0 * 6.0 - 90.0;
        let scrub_end = 40.0 * 6.0 - 90.0;
        let scrub_over = scrub_end + 7.0;
        let after_scrub = ring(scrub_end);
        // Clicks land on a pill's lower-right shoulder, so the arrow, which hangs down and right
        // of its tip, never covers a label.
        let glide = |start: f32, end: f32, from, to, bend| Segment {
            start: at(start),
            end: at(end),
            motion: Move::Glide { from, to, bend },
        };
        let arc = |start: f32, end: f32, from_deg, to_deg| Segment {
            start: at(start),
            end: at(end),
            motion: Move::Arc { from_deg, to_deg },
        };
        let segments = vec![
            glide(0.45, 1.55, hand.rest, hand.hover_a, 0.16),
            glide(1.66, 2.52, hand.hover_a, hand.hover_b, -0.12),
            glide(2.62, 3.12, hand.hover_b, hand.grab, 0.10),
            glide(3.36, 3.86, hand.grab, hand.lift, -0.05),
            glide(4.02, 5.18, hand.lift, knob, 0.22),
            arc(5.42, 5.70, knob_deg, scrub_look),
            arc(5.90, 6.42, scrub_look, scrub_over),
            arc(6.42, 6.62, scrub_over, scrub_end),
            glide(6.80, 7.20, after_scrub, hand.toggle, -0.16),
            glide(7.58, 8.48, hand.toggle, hand.pill, 0.14),
            glide(10.15, 11.05, hand.pill, hand.exit, -0.10),
        ];
        let presses = [
            (3.26, true),
            (3.90, false),
            (5.34, true),
            (6.70, false),
            (7.32, true),
            (7.44, false),
            (8.70, true),
            (9.90, false),
        ]
        .map(|(t, down)| (at(t), down))
        .to_vec();
        Self {
            segments,
            presses,
            rest: hand.rest,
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
                    (a.cos() * g().knob_r, g().lens_y + a.sin() * g().knob_r)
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
        let gone = g().time(10.75);
        smoothstep(0.42, 0.75, t) * (1.0 - smoothstep(gone, gone + 0.30, t))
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
            size: Size::new(g().film_w as f32 / g().scale, g().film_h as f32 / g().scale),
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
            .screenshot(Size::new(g().film_w, g().film_h), g().scale, ground);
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
    let geo = g();
    let mut film = Film::new()?;
    let script = Script::launch();
    let total = (g().film_seconds * FILM_FPS as f32).round() as u32;
    let windows = || {
        [
            FrameStats::new("lens dial", geo.time(4.20), geo.time(7.30)),
            FrameStats::new("dither wipe", geo.time(7.30), geo.time(8.50)),
            FrameStats::new("ship sparks", geo.time(9.68), geo.time(10.36)),
            FrameStats::new("closer", geo.closer_at(), geo.film_seconds),
            FrameStats::new(
                "closing wipe",
                geo.closer_at() + geo.outro_at,
                geo.film_seconds,
            ),
            FrameStats::new("whole film", 0.0, geo.film_seconds),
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
            &format!("{}x{}", g().film_w, g().film_h),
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
    let total = (g().film_seconds * FILM_FPS as f32).round() as u32;
    let started = Instant::now();
    let mut wipe_stats = FrameStats::new("dither wipe", g().time(7.30), g().time(8.50));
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
    let mut encoder = png::Encoder::new(BufWriter::new(file), g().film_w, g().film_h);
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
    if args.iter().any(|a| a == "--square") {
        let _ = GEO.set(SQUARE);
    }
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
