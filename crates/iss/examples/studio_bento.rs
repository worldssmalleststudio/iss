//! WSS Studio Bento: Pure-`wgpu` flagship interactive showcase for ISS v0.3.
//!
//! Run on desktop with:
//! `cargo run --release -p iss --no-default-features --features wgpu --example studio_bento`

#![forbid(unsafe_code)]

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::time::Instant;

use iced::advanced::graphics::color as gfx_color;
use iced::advanced::graphics::mesh::{self, Indexed, Mesh, SolidVertex2D};
use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::text::{self as adv_text, Renderer as _};
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::alignment;
use iced::keyboard::{self, key::Named, Key};
use iced::mouse;
use iced::widget::{button, container, Space};
use iced::{
    Color, Element, Event, Font, Length, Pixels, Point, Rectangle, Size, Theme, Transformation,
    Vector,
};

use iss::{
    backdrop_host, box_tw, col_tw, dark_scope, light_scope, row_tw, stack_tw, svg_tw, text_tw, tw,
    IssColor, IssStyle, SvgLineCap, SvgLineJoin, SvgScene, TwExt,
};

const WINDOW_W: f32 = 1280.0;
const WINDOW_H: f32 = 820.0;
const AUTOPLAY_DURATION_SECS: f32 = 4.8;
const RIPPLE_DURATION_SECS: f32 = 0.72;

// Restrained accent palette: Ice Sky, Signal Amber, Warm Vermilion (zero purple, zero green).
const ACCENT_SKY: Color = Color::from_rgb(0.220, 0.741, 0.973); // #38BDF8
const ACCENT_AMBER: Color = Color::from_rgb(0.961, 0.620, 0.043); // #F59E0B
const ACCENT_VERMILION: Color = Color::from_rgb(0.918, 0.345, 0.047); // #EA580C
const ACCENT_ZINC: Color = Color::from_rgb(0.443, 0.443, 0.478); // #71717A

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title("WSS Studio Bento")
        .window_size((WINDOW_W, WINDOW_H))
        .antialiasing(true)
        .theme(App::iced_theme)
        .run()
}

// ============================================================================
// Color & Palette Helpers (Ink default / Paper archival toggle)
// ============================================================================

#[derive(Clone, Copy)]
struct Palette {
    bg: Color,
    dot_bg: Color,
    tile_bg: Color,
    inner_bg: Color,
    inner_border: Color,
    hairline: Color,
    track_bg: Color,
    bar_idle: Color,
    bar_peak: Color,
    pill_shell: Color,
    pill_active: Color,
    pill_active_text: Color,
    text_primary: Color,
    text_secondary: Color,
    text_muted: Color,
    core_seg: Color,
}

impl Palette {
    fn for_mode(ink: bool) -> Self {
        if ink {
            Self {
                bg: hex(0x101114),
                dot_bg: Color::from_rgba(1.0, 1.0, 1.0, 0.065),
                tile_bg: hex(0x17181C),
                inner_bg: hex(0x1E2027),
                inner_border: hex(0x2D303A),
                hairline: hex(0x26282F),
                track_bg: hex(0x23252E),
                bar_idle: hex(0x2A2D38),
                bar_peak: hex(0xF4F4F5),
                pill_shell: hex(0x111216),
                pill_active: hex(0xF4F4F5),
                pill_active_text: hex(0x101114),
                text_primary: hex(0xF4F4F5),
                text_secondary: hex(0xA1A1AA),
                text_muted: hex(0x71717A),
                core_seg: hex(0xF4F4F5),
            }
        } else {
            Self {
                bg: hex(0xF6F5F1),
                dot_bg: Color::from_rgba(0.08, 0.08, 0.09, 0.085),
                tile_bg: hex(0xFFFFFF),
                inner_bg: hex(0xF3F2ED),
                inner_border: hex(0xDCD9D0),
                hairline: hex(0xE4E2DC),
                track_bg: hex(0xEAE8E1),
                bar_idle: hex(0xE4E2DA),
                bar_peak: hex(0x141416),
                pill_shell: hex(0xEFECE6),
                pill_active: hex(0x141416),
                pill_active_text: hex(0xF6F5F1),
                text_primary: hex(0x141416),
                text_secondary: hex(0x575652),
                text_muted: hex(0x87857E),
                core_seg: hex(0x141416),
            }
        }
    }

    fn lerp(paper: &Self, ink: &Self, t: f32) -> Self {
        Self {
            bg: lerp_color(paper.bg, ink.bg, t),
            dot_bg: lerp_color(paper.dot_bg, ink.dot_bg, t),
            tile_bg: lerp_color(paper.tile_bg, ink.tile_bg, t),
            inner_bg: lerp_color(paper.inner_bg, ink.inner_bg, t),
            inner_border: lerp_color(paper.inner_border, ink.inner_border, t),
            hairline: lerp_color(paper.hairline, ink.hairline, t),
            track_bg: lerp_color(paper.track_bg, ink.track_bg, t),
            bar_idle: lerp_color(paper.bar_idle, ink.bar_idle, t),
            bar_peak: lerp_color(paper.bar_peak, ink.bar_peak, t),
            pill_shell: lerp_color(paper.pill_shell, ink.pill_shell, t),
            pill_active: lerp_color(paper.pill_active, ink.pill_active, t),
            pill_active_text: lerp_color(paper.pill_active_text, ink.pill_active_text, t),
            text_primary: lerp_color(paper.text_primary, ink.text_primary, t),
            text_secondary: lerp_color(paper.text_secondary, ink.text_secondary, t),
            text_muted: lerp_color(paper.text_muted, ink.text_muted, t),
            core_seg: lerp_color(paper.core_seg, ink.core_seg, t),
        }
    }
}

#[inline]
fn hex(rgb: u32) -> Color {
    let r = ((rgb >> 16) & 0xFF) as f32 / 255.0;
    let g = ((rgb >> 8) & 0xFF) as f32 / 255.0;
    let b = (rgb & 0xFF) as f32 / 255.0;
    Color::from_rgb(r, g, b)
}

#[inline]
fn with_alpha(c: Color, alpha: f32) -> Color {
    Color {
        a: (c.a * alpha).clamp(0.0, 1.0),
        ..c
    }
}

#[inline]
fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: lerp_f32(a.r, b.r, t),
        g: lerp_f32(a.g, b.g, t),
        b: lerp_f32(a.b, b.b, t),
        a: lerp_f32(a.a, b.a, t),
    }
}

#[inline]
fn color_to_iss(c: Color) -> IssColor {
    IssColor::rgba(
        (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

#[inline]
fn font_with_weight(weight: iced::font::Weight) -> Font {
    Font {
        weight,
        ..Font::DEFAULT
    }
}

fn format_commas(n: u32) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

// ============================================================================
// Motion Primitives: Second-Order Spring & Exponential Lerp
// ============================================================================

#[derive(Debug, Clone, Copy)]
struct Spring {
    value: f32,
    velocity: f32,
    target: f32,
    stiffness: f32,
    damping: f32,
}

impl Spring {
    fn new(initial: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
            target: initial,
            stiffness,
            damping,
        }
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    fn is_settled(&self) -> bool {
        (self.value - self.target).abs() < 0.0008 && self.velocity.abs() < 0.002
    }

    fn step(&mut self, dt: f32) -> bool {
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        let clamped_dt = dt.clamp(0.0005, 0.033);
        let steps = ((clamped_dt / 0.004).ceil() as usize).max(1);
        let h = clamped_dt / (steps as f32);
        for _ in 0..steps {
            let accel = -self.stiffness * (self.value - self.target) - self.damping * self.velocity;
            self.velocity += accel * h;
            self.value += self.velocity * h;
        }
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ExpSmooth {
    value: f32,
    target: f32,
    tau_secs: f32,
    epsilon: f32,
}

impl ExpSmooth {
    fn new(initial: f32, tau_secs: f32) -> Self {
        Self {
            value: initial,
            target: initial,
            tau_secs,
            epsilon: 0.0008,
        }
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    fn snap(&mut self, val: f32) {
        self.value = val;
        self.target = val;
    }

    fn is_settled(&self) -> bool {
        (self.value - self.target).abs() < self.epsilon
    }

    fn step(&mut self, dt: f32) -> bool {
        if self.is_settled() {
            self.value = self.target;
            return false;
        }
        let clamped_dt = dt.clamp(0.0005, 0.05);
        let alpha = 1.0 - (-clamped_dt / self.tau_secs).exp();
        self.value += (self.target - self.value) * alpha;
        if self.is_settled() {
            self.value = self.target;
            false
        } else {
            true
        }
    }
}

// ============================================================================
// Domain Data (100% Original WSS Desktop & Engineering Telemetry)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FeatureId {
    ZeroReadback = 0,
    LinearLayout = 1,
    HeadlessSdk = 2,
}

impl FeatureId {
    const ALL: [FeatureId; 3] = [
        FeatureId::ZeroReadback,
        FeatureId::LinearLayout,
        FeatureId::HeadlessSdk,
    ];

    fn idx(self) -> usize {
        self as usize
    }

    fn from_idx(i: usize) -> Self {
        match i % 3 {
            0 => FeatureId::ZeroReadback,
            1 => FeatureId::LinearLayout,
            _ => FeatureId::HeadlessSdk,
        }
    }

    fn next(self) -> Self {
        Self::from_idx(self.idx() + 1)
    }

    fn prev(self) -> Self {
        Self::from_idx((self.idx() + 2) % 3)
    }

    fn title(self) -> &'static str {
        match self {
            FeatureId::ZeroReadback => "Zero-Readback GPU",
            FeatureId::LinearLayout => "Linear Layout Engine",
            FeatureId::HeadlessSdk => "Headless UI SDK",
        }
    }

    fn tag(self) -> &'static str {
        match self {
            FeatureId::ZeroReadback => "wgpu",
            FeatureId::LinearLayout => "iss-core",
            FeatureId::HeadlessSdk => "rust core",
        }
    }

    fn description(self) -> &'static str {
        match self {
            FeatureId::ZeroReadback => {
                "Pooled GPU targets, separable blur passes, and 3D warps stay in VRAM with zero CPU stalls."
            }
            FeatureId::LinearLayout => {
                "Compile-time tw! handles resolve 8-byte styles and sub-pixel flex tracks in one linear pass."
            }
            FeatureId::HeadlessSdk => {
                "Deterministic state machines, keyboard roving focus, and native frosted overlays from one crate."
            }
        }
    }

    fn accent(self) -> Color {
        match self {
            FeatureId::ZeroReadback => ACCENT_SKY,
            FeatureId::LinearLayout => ACCENT_AMBER,
            FeatureId::HeadlessSdk => ACCENT_VERMILION,
        }
    }

    fn card_tint_ink(self) -> Color {
        match self {
            FeatureId::ZeroReadback => hex(0x131820),
            FeatureId::LinearLayout => hex(0x1B1712),
            FeatureId::HeadlessSdk => hex(0x1C1412),
        }
    }

    fn card_tint_paper(self) -> Color {
        match self {
            FeatureId::ZeroReadback => hex(0xEFF5F9),
            FeatureId::LinearLayout => hex(0xFAF5EC),
            FeatureId::HeadlessSdk => hex(0xFAF1EC),
        }
    }

    fn seed(self) -> u32 {
        match self {
            FeatureId::ZeroReadback => 0x4A91_C307,
            FeatureId::LinearLayout => 0x8F23_7B51,
            FeatureId::HeadlessSdk => 0xD104_E92B,
        }
    }

    fn metric_target(self) -> f32 {
        match self {
            FeatureId::ZeroReadback => 184.0,
            FeatureId::LinearLayout => 0.25,
            FeatureId::HeadlessSdk => 195.0,
        }
    }

    fn format_metric(self, val: f32) -> (String, &'static str) {
        match self {
            FeatureId::ZeroReadback => (format!("{}/184", val.round().clamp(0.0, 184.0) as u32), "wgpu"),
            FeatureId::LinearLayout => (format!("{:.2}s", val.clamp(0.0, 0.25)), "suite"),
            FeatureId::HeadlessSdk => (format!("{}", val.round().clamp(0.0, 195.0) as u32), "tests"),
        }
    }

    fn card_subtitle(self) -> &'static str {
        match self {
            FeatureId::ZeroReadback => "WGSL Shader Parity Passes",
            FeatureId::LinearLayout => "Workspace Incremental Verify",
            FeatureId::HeadlessSdk => "Deterministic Interaction Checks",
        }
    }

    fn card_chip(self) -> &'static str {
        match self {
            FeatureId::ZeroReadback => "0.42 ms GPU",
            FeatureId::LinearLayout => "8 B TwStyle",
            FeatureId::HeadlessSdk => "0 unsafe",
        }
    }

    fn mini_bars(self) -> [f32; 3] {
        match self {
            FeatureId::ZeroReadback => [0.92, 0.78, 0.96],
            FeatureId::LinearLayout => [0.85, 0.94, 0.72],
            FeatureId::HeadlessSdk => [0.76, 0.89, 0.95],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Period {
    Weekly = 0,
    Monthly = 1,
    Yearly = 2,
}

impl Period {
    fn idx(self) -> usize {
        self as usize
    }

    fn from_idx(i: usize) -> Self {
        match i {
            0 => Period::Weekly,
            1 => Period::Monthly,
            _ => Period::Yearly,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Period::Weekly => "Weekly",
            Period::Monthly => "Monthly",
            Period::Yearly => "Yearly",
        }
    }

    fn total_runs(self) -> f32 {
        match self {
            Period::Weekly => 412.0,
            Period::Monthly => 1_840.0,
            Period::Yearly => 21_640.0,
        }
    }

    /// Category weights: [Core, WGPU, UI SDK, Tests, Docs] summing to 1.0.
    fn shares(self) -> [f32; 5] {
        match self {
            Period::Weekly => [0.28, 0.27, 0.21, 0.16, 0.08],
            Period::Monthly => [0.24, 0.32, 0.20, 0.15, 0.09],
            Period::Yearly => [0.31, 0.25, 0.18, 0.18, 0.08],
        }
    }

    fn cache_hit(self) -> f32 {
        match self {
            Period::Weekly => 97.2,
            Period::Monthly => 96.4,
            Period::Yearly => 94.8,
        }
    }

    fn cache_delta(self) -> &'static str {
        match self {
            Period::Weekly => "+2.8%",
            Period::Monthly => "+2.1%",
            Period::Yearly => "+1.4%",
        }
    }
}

const CATEGORY_NAMES: [&str; 5] = ["Core", "WGPU", "UI SDK", "Tests", "Docs"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum YearChoice {
    Y2026 = 0,
    Y2025 = 1,
}

impl YearChoice {
    fn idx(self) -> usize {
        self as usize
    }

    fn from_idx(i: usize) -> Self {
        if i == 0 {
            YearChoice::Y2026
        } else {
            YearChoice::Y2025
        }
    }

    fn label(self) -> &'static str {
        match self {
            YearChoice::Y2026 => "2026",
            YearChoice::Y2025 => "2025",
        }
    }

    fn monthly_builds(self) -> [f32; 12] {
        match self {
            YearChoice::Y2026 => [
                540.0, 610.0, 695.0, 720.0, 780.0, 845.0, 810.0, 895.0, 930.0, 1040.0, 795.0, 760.0,
            ],
            YearChoice::Y2025 => [
                410.0, 455.0, 490.0, 535.0, 590.0, 620.0, 645.0, 680.0, 710.0, 745.0, 820.0, 790.0,
            ],
        }
    }

    fn peak_idx(self) -> usize {
        match self {
            YearChoice::Y2026 => 9,  // Oct
            YearChoice::Y2025 => 10, // Nov
        }
    }

    fn yoy_label(self) -> &'static str {
        match self {
            YearChoice::Y2026 => "+24.8%",
            YearChoice::Y2025 => "+16.2%",
        }
    }

    fn peak_summary(self) -> &'static str {
        match self {
            YearChoice::Y2026 => "Oct · 1,040",
            YearChoice::Y2025 => "Nov · 820",
        }
    }
}

const MONTH_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const MONTH_INITIAL: [&str; 12] = ["J", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DialMetric {
    FrameRate = 0,
    IdleCpu = 1,
    TexturePool = 2,
}

impl DialMetric {
    fn idx(self) -> usize {
        self as usize
    }

    fn next(self) -> Self {
        match self {
            DialMetric::FrameRate => DialMetric::IdleCpu,
            DialMetric::IdleCpu => DialMetric::TexturePool,
            DialMetric::TexturePool => DialMetric::FrameRate,
        }
    }

    fn target_fraction(self) -> f32 {
        match self {
            DialMetric::FrameRate => 0.94,
            DialMetric::IdleCpu => 0.10,
            DialMetric::TexturePool => 0.56,
        }
    }

    fn target_value(self) -> f32 {
        match self {
            DialMetric::FrameRate => 120.0,
            DialMetric::IdleCpu => 0.0,
            DialMetric::TexturePool => 64.0,
        }
    }

    fn unit(self) -> &'static str {
        match self {
            DialMetric::FrameRate => "FPS",
            DialMetric::IdleCpu => "Idle",
            DialMetric::TexturePool => "MiB Pool",
        }
    }

    fn caption(self) -> &'static str {
        match self {
            DialMetric::FrameRate => "Frame Pacing · 8.3 ms",
            DialMetric::IdleCpu => "Redraw Wait Discipline",
            DialMetric::TexturePool => "Resident GPU Arena",
        }
    }

    fn accent(self) -> Color {
        match self {
            DialMetric::FrameRate => ACCENT_SKY,
            DialMetric::IdleCpu => ACCENT_AMBER,
            DialMetric::TexturePool => ACCENT_VERMILION,
        }
    }

    fn format_value(self, v: f32) -> String {
        match self {
            DialMetric::FrameRate => format!("{}", v.round().clamp(0.0, 240.0) as u32),
            DialMetric::IdleCpu => format!("{}%", v.round().clamp(0.0, 100.0) as u32),
            DialMetric::TexturePool => format!("{}", v.round().clamp(0.0, 512.0) as u32),
        }
    }
}

/// 30-day engineering frame velocity samples: (date label, avg frame ms, daily builds, p99 ms).
const SPARKLINE_DAYS: [(&str, f32, u32, f32); 30] = [
    ("Nov 07", 1.18, 258, 1.54),
    ("Nov 08", 1.14, 266, 1.49),
    ("Nov 09", 1.11, 274, 1.44),
    ("Nov 10", 1.15, 262, 1.48),
    ("Nov 11", 1.07, 281, 1.39),
    ("Nov 12", 1.04, 290, 1.36),
    ("Nov 13", 1.09, 278, 1.41),
    ("Nov 14", 1.01, 296, 1.32),
    ("Nov 15", 0.98, 304, 1.29),
    ("Nov 16", 0.95, 312, 1.26),
    ("Nov 17", 0.99, 299, 1.31),
    ("Nov 18", 0.93, 318, 1.23),
    ("Nov 19", 0.91, 322, 1.21),
    ("Nov 20", 0.89, 326, 1.19),
    ("Nov 21", 0.92, 315, 1.22),
    ("Nov 22", 0.87, 331, 1.16),
    ("Nov 23", 0.85, 338, 1.14),
    ("Nov 24", 0.82, 344, 1.11),
    ("Nov 25", 0.86, 332, 1.15),
    ("Nov 26", 0.84, 340, 1.13),
    ("Nov 27", 0.81, 349, 1.09),
    ("Nov 28", 0.79, 355, 1.07),
    ("Nov 29", 0.82, 346, 1.10),
    ("Nov 30", 0.78, 360, 1.06),
    ("Dec 01", 0.76, 366, 1.04),
    ("Dec 02", 0.80, 352, 1.08),
    ("Dec 03", 0.77, 362, 1.05),
    ("Dec 04", 0.75, 371, 1.02),
    ("Dec 05", 0.74, 376, 1.01),
    ("Dec 06", 0.72, 384, 0.98),
];

const BASELINE_AVG_MS: f32 = 0.84;
const BASELINE_TOTAL_BUILDS: f32 = 9_420.0;
const BASELINE_P99_MS: f32 = 1.12;

#[derive(Debug, Clone, Copy)]
struct Ripple {
    nx: f32,
    ny: f32,
    age: f32,
}

// ============================================================================
// Deterministic Mulberry32 PRNG for Edge-Clustered Dot Matrix
// ============================================================================

#[inline]
fn mulberry32(state: &mut u32) -> f32 {
    *state = state.wrapping_add(0x6D2B_79F5);
    let mut t = *state;
    t = (t ^ (t >> 15)).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
    let res = t ^ (t >> 14);
    (res as f32) / (u32::MAX as f32)
}

// ============================================================================
// Application State & Messages
// ============================================================================

struct App {
    ink_mode: bool,
    autoplay_enabled: bool,
    modal_open: bool,

    // Tile A: Spotlight accordion + 3D dot-matrix card
    active_feature: FeatureId,
    prev_feature: FeatureId,
    spotlight_hovered: bool,
    autoplay_elapsed: f32,
    accordion_expand: [ExpSmooth; 3],
    highlight_pos: ExpSmooth,
    card_reveal: ExpSmooth,
    card_metric: ExpSmooth,
    card_pointer: Option<(f32, f32)>,
    tilt_x: ExpSmooth,
    tilt_y: ExpSmooth,
    ripples: Vec<Ripple>,

    // Tile B: 30-day scrubbable sparkline
    scrub_day: Option<usize>,
    scrub_x_smooth: ExpSmooth,
    scrub_alpha: ExpSmooth,
    odometer_ms: ExpSmooth,
    odometer_builds: ExpSmooth,
    odometer_p99: ExpSmooth,

    // Tile C: Period-switching proportional bar
    period: Period,
    period_pill_sp: Spring,
    seg_shares: [Spring; 5],
    period_total: ExpSmooth,
    period_cache: ExpSmooth,
    hovered_seg: Option<usize>,

    // Tile D: Year-over-year 12-month bars
    year: YearChoice,
    year_pill_sp: Spring,
    bar_heights: [Spring; 12],
    hovered_bar: Option<usize>,
    year_readout: ExpSmooth,

    // Tile E: Hardware arc dial
    dial_metric: DialMetric,
    dial_arc_sp: Spring,
    dial_val_smooth: ExpSmooth,
    dial_hover: ExpSmooth,

    // Global theme transition
    theme_smooth: ExpSmooth,

    last_tick: Option<Instant>,
}

#[derive(Debug, Clone)]
enum Message {
    Tick(Instant),
    SetInkMode(bool),
    ToggleAutoplay,
    OpenModal,
    CloseModal,
    ToggleModal,
    SelectFeature(FeatureId),
    StepFeature(i32),
    SetSpotlightHover(bool),
    SetCardPointer(Option<(f32, f32)>),
    TriggerCardRipple(f32, f32),
    SetScrubDay(Option<usize>),
    SelectPeriod(Period),
    SetHoveredSegment(Option<usize>),
    SelectYear(YearChoice),
    SetHoveredBar(Option<usize>),
    CycleDialMetric,
    SetDialHover(bool),
}

impl App {
    fn new() -> Self {
        let initial_period = Period::Monthly;
        let shares = initial_period.shares();
        let initial_year = YearChoice::Y2026;
        let builds = initial_year.monthly_builds();
        let initial_dial = DialMetric::FrameRate;

        Self {
            ink_mode: true,
            autoplay_enabled: true,
            modal_open: false,

            active_feature: FeatureId::ZeroReadback,
            prev_feature: FeatureId::ZeroReadback,
            spotlight_hovered: false,
            autoplay_elapsed: 0.0,
            accordion_expand: [
                ExpSmooth::new(1.0, 0.070),
                ExpSmooth::new(0.0, 0.070),
                ExpSmooth::new(0.0, 0.070),
            ],
            highlight_pos: ExpSmooth::new(0.0, 0.070),
            card_reveal: ExpSmooth::new(1.0, 0.095),
            card_metric: ExpSmooth::new(FeatureId::ZeroReadback.metric_target(), 0.140),
            card_pointer: None,
            tilt_x: ExpSmooth::new(0.0, 0.075),
            tilt_y: ExpSmooth::new(0.0, 0.075),
            ripples: Vec::new(),

            scrub_day: None,
            scrub_x_smooth: ExpSmooth::new(29.0, 0.045),
            scrub_alpha: ExpSmooth::new(0.0, 0.060),
            odometer_ms: ExpSmooth::new(BASELINE_AVG_MS, 0.070),
            odometer_builds: ExpSmooth::new(BASELINE_TOTAL_BUILDS, 0.070),
            odometer_p99: ExpSmooth::new(BASELINE_P99_MS, 0.070),

            period: initial_period,
            period_pill_sp: Spring::new(initial_period.idx() as f32, 460.0, 34.0),
            seg_shares: [
                Spring::new(shares[0], 340.0, 28.0),
                Spring::new(shares[1], 340.0, 28.0),
                Spring::new(shares[2], 340.0, 28.0),
                Spring::new(shares[3], 340.0, 28.0),
                Spring::new(shares[4], 340.0, 28.0),
            ],
            period_total: ExpSmooth::new(initial_period.total_runs(), 0.090),
            period_cache: ExpSmooth::new(initial_period.cache_hit(), 0.090),
            hovered_seg: None,

            year: initial_year,
            year_pill_sp: Spring::new(initial_year.idx() as f32, 460.0, 34.0),
            bar_heights: [
                Spring::new(builds[0], 320.0, 26.0),
                Spring::new(builds[1], 320.0, 26.0),
                Spring::new(builds[2], 320.0, 26.0),
                Spring::new(builds[3], 320.0, 26.0),
                Spring::new(builds[4], 320.0, 26.0),
                Spring::new(builds[5], 320.0, 26.0),
                Spring::new(builds[6], 320.0, 26.0),
                Spring::new(builds[7], 320.0, 26.0),
                Spring::new(builds[8], 320.0, 26.0),
                Spring::new(builds[9], 320.0, 26.0),
                Spring::new(builds[10], 320.0, 26.0),
                Spring::new(builds[11], 320.0, 26.0),
            ],
            hovered_bar: None,
            year_readout: ExpSmooth::new(builds.iter().sum(), 0.075),

            dial_metric: initial_dial,
            dial_arc_sp: Spring::new(initial_dial.target_fraction(), 260.0, 25.0),
            dial_val_smooth: ExpSmooth::new(initial_dial.target_value(), 0.090),
            dial_hover: ExpSmooth::new(0.0, 0.070),

            theme_smooth: ExpSmooth::new(1.0, 0.085),
            last_tick: None,
        }
    }

    fn iced_theme(&self) -> Theme {
        if self.ink_mode {
            Theme::Dark
        } else {
            Theme::Light
        }
    }

    fn is_autoplay_running(&self) -> bool {
        self.autoplay_enabled && !self.spotlight_hovered && !self.modal_open
    }

    fn needs_animation(&self) -> bool {
        self.is_autoplay_running()
            || !self.ripples.is_empty()
            || self.accordion_expand.iter().any(|s| !s.is_settled())
            || !self.highlight_pos.is_settled()
            || !self.card_reveal.is_settled()
            || !self.card_metric.is_settled()
            || !self.tilt_x.is_settled()
            || !self.tilt_y.is_settled()
            || !self.scrub_x_smooth.is_settled()
            || !self.scrub_alpha.is_settled()
            || !self.odometer_ms.is_settled()
            || !self.odometer_builds.is_settled()
            || !self.odometer_p99.is_settled()
            || !self.period_pill_sp.is_settled()
            || self.seg_shares.iter().any(|s| !s.is_settled())
            || !self.period_total.is_settled()
            || !self.period_cache.is_settled()
            || !self.year_pill_sp.is_settled()
            || self.bar_heights.iter().any(|s| !s.is_settled())
            || !self.year_readout.is_settled()
            || !self.dial_arc_sp.is_settled()
            || !self.dial_val_smooth.is_settled()
            || !self.dial_hover.is_settled()
            || !self.theme_smooth.is_settled()
    }

    fn switch_feature(&mut self, next: FeatureId) {
        if self.active_feature == next {
            return;
        }
        self.prev_feature = self.active_feature;
        self.active_feature = next;
        self.autoplay_elapsed = 0.0;
        for f in FeatureId::ALL {
            self.accordion_expand[f.idx()].set_target(if f == next { 1.0 } else { 0.0 });
        }
        self.highlight_pos.set_target(next.idx() as f32);
        self.card_reveal.snap(0.0);
        self.card_reveal.set_target(1.0);
        self.card_metric.snap(0.0);
        self.card_metric.set_target(next.metric_target());
        self.last_tick = None;
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::Tick(now) => {
                let dt = self
                    .last_tick
                    .map(|prev| now.saturating_duration_since(prev).as_secs_f32())
                    .unwrap_or(1.0 / 120.0)
                    .clamp(0.0005, 0.05);
                self.last_tick = Some(now);

                if self.is_autoplay_running() {
                    self.autoplay_elapsed += dt;
                    if self.autoplay_elapsed >= AUTOPLAY_DURATION_SECS {
                        let next = self.active_feature.next();
                        self.switch_feature(next);
                        self.last_tick = Some(now);
                    }
                }

                for r in &mut self.ripples {
                    r.age += dt;
                }
                self.ripples.retain(|r| r.age < RIPPLE_DURATION_SECS);

                for s in &mut self.accordion_expand {
                    s.step(dt);
                }
                self.highlight_pos.step(dt);
                self.card_reveal.step(dt);
                self.card_metric.step(dt);
                self.tilt_x.step(dt);
                self.tilt_y.step(dt);

                self.scrub_x_smooth.step(dt);
                self.scrub_alpha.step(dt);
                self.odometer_ms.step(dt);
                self.odometer_builds.step(dt);
                self.odometer_p99.step(dt);

                self.period_pill_sp.step(dt);
                for s in &mut self.seg_shares {
                    s.step(dt);
                }
                self.period_total.step(dt);
                self.period_cache.step(dt);

                self.year_pill_sp.step(dt);
                for b in &mut self.bar_heights {
                    b.step(dt);
                }
                self.year_readout.step(dt);

                self.dial_arc_sp.step(dt);
                self.dial_val_smooth.step(dt);
                self.dial_hover.step(dt);

                self.theme_smooth.step(dt);

                if !self.needs_animation() {
                    self.last_tick = None;
                }
            }
            Message::SetInkMode(ink) => {
                if self.ink_mode != ink {
                    self.ink_mode = ink;
                    self.theme_smooth.set_target(if ink { 1.0 } else { 0.0 });
                    self.last_tick = None;
                }
            }
            Message::ToggleAutoplay => {
                self.autoplay_enabled = !self.autoplay_enabled;
                if self.autoplay_enabled {
                    self.autoplay_elapsed = 0.0;
                }
                self.last_tick = None;
            }
            Message::OpenModal => {
                self.modal_open = true;
                self.last_tick = None;
            }
            Message::CloseModal => {
                self.modal_open = false;
                self.last_tick = None;
            }
            Message::ToggleModal => {
                self.modal_open = !self.modal_open;
                self.last_tick = None;
            }
            Message::SelectFeature(f) => {
                self.switch_feature(f);
            }
            Message::StepFeature(dir) => {
                let next = if dir > 0 {
                    self.active_feature.next()
                } else {
                    self.active_feature.prev()
                };
                self.switch_feature(next);
            }
            Message::SetSpotlightHover(hovered) => {
                if self.spotlight_hovered != hovered {
                    self.spotlight_hovered = hovered;
                    self.last_tick = None;
                }
            }
            Message::SetCardPointer(ptr) => {
                self.card_pointer = ptr;
                if let Some((nx, ny)) = ptr {
                    self.tilt_y.set_target(nx * 9.0);
                    self.tilt_x.set_target(-ny * 9.0);
                } else {
                    self.tilt_x.set_target(0.0);
                    self.tilt_y.set_target(0.0);
                }
                self.last_tick = None;
            }
            Message::TriggerCardRipple(nx, ny) => {
                if self.ripples.len() >= 4 {
                    self.ripples.remove(0);
                }
                self.ripples.push(Ripple { nx, ny, age: 0.0 });
                self.last_tick = None;
            }
            Message::SetScrubDay(day) => {
                if self.scrub_day != day {
                    self.scrub_day = day;
                    if let Some(idx) = day {
                        let (_, ms, builds, p99) = SPARKLINE_DAYS[idx];
                        if self.scrub_alpha.value < 0.05 {
                            self.scrub_x_smooth.snap(idx as f32);
                        } else {
                            self.scrub_x_smooth.set_target(idx as f32);
                        }
                        self.scrub_alpha.set_target(1.0);
                        self.odometer_ms.set_target(ms);
                        self.odometer_builds.set_target(builds as f32);
                        self.odometer_p99.set_target(p99);
                    } else {
                        self.scrub_alpha.set_target(0.0);
                        self.odometer_ms.set_target(BASELINE_AVG_MS);
                        self.odometer_builds.set_target(BASELINE_TOTAL_BUILDS);
                        self.odometer_p99.set_target(BASELINE_P99_MS);
                    }
                    self.last_tick = None;
                }
            }
            Message::SelectPeriod(p) => {
                if self.period != p {
                    self.period = p;
                    self.period_pill_sp.set_target(p.idx() as f32);
                    let shares = p.shares();
                    for (i, sp) in self.seg_shares.iter_mut().enumerate() {
                        sp.set_target(shares[i]);
                    }
                    self.period_total.set_target(p.total_runs());
                    self.period_cache.set_target(p.cache_hit());
                    self.last_tick = None;
                }
            }
            Message::SetHoveredSegment(seg) => {
                if self.hovered_seg != seg {
                    self.hovered_seg = seg;
                }
            }
            Message::SelectYear(y) => {
                if self.year != y {
                    self.year = y;
                    self.year_pill_sp.set_target(y.idx() as f32);
                    let builds = y.monthly_builds();
                    for (i, sp) in self.bar_heights.iter_mut().enumerate() {
                        sp.set_target(builds[i]);
                    }
                    let target_readout = match self.hovered_bar {
                        Some(m) => builds[m],
                        None => builds.iter().sum(),
                    };
                    self.year_readout.set_target(target_readout);
                    self.last_tick = None;
                }
            }
            Message::SetHoveredBar(bar) => {
                if self.hovered_bar != bar {
                    self.hovered_bar = bar;
                    let builds = self.year.monthly_builds();
                    let target_readout = match bar {
                        Some(m) => builds[m],
                        None => builds.iter().sum(),
                    };
                    self.year_readout.set_target(target_readout);
                    self.last_tick = None;
                }
            }
            Message::CycleDialMetric => {
                self.dial_metric = self.dial_metric.next();
                self.dial_arc_sp
                    .set_target(self.dial_metric.target_fraction());
                self.dial_val_smooth
                    .set_target(self.dial_metric.target_value());
                self.last_tick = None;
            }
            Message::SetDialHover(h) => {
                let target = if h { 1.0 } else { 0.0 };
                if (self.dial_hover.target - target).abs() > 0.01 {
                    self.dial_hover.set_target(target);
                    self.last_tick = None;
                }
            }
        }
    }

    // ========================================================================
    // View Hierarchy (ISS v0.3 tw! + dark_scope + backdrop_host + ModalHost)
    // ========================================================================

    fn view(&self) -> Element<'_, Message> {
        let theme_t = self.theme_smooth.value.clamp(0.0, 1.0);
        let pal = Palette::lerp(&Palette::for_mode(false), &Palette::for_mode(true), theme_t);

        let header = self.view_header();

        let top_row = row_tw(
            [
                container(self.view_tile_spotlight(&pal, theme_t))
                    .width(Length::FillPortion(62))
                    .height(Length::Fill)
                    .into(),
                container(self.view_tile_sparkline(&pal))
                    .width(Length::FillPortion(38))
                    .height(Length::Fill)
                    .into(),
            ],
            tw!("w-full h-full gap-5"),
        );

        let bottom_row = row_tw(
            [
                container(self.view_tile_allocation(&pal))
                    .width(Length::FillPortion(36))
                    .height(Length::Fill)
                    .into(),
                container(self.view_tile_yoy_bars(&pal))
                    .width(Length::FillPortion(36))
                    .height(Length::Fill)
                    .into(),
                container(self.view_tile_dial_launcher(&pal))
                    .width(Length::FillPortion(28))
                    .height(Length::Fill)
                    .into(),
            ],
            tw!("w-full h-full gap-5"),
        );

        let grid = col_tw(
            [
                container(top_row)
                    .width(Length::Fill)
                    .height(Length::FillPortion(53))
                    .into(),
                container(bottom_row)
                    .width(Length::Fill)
                    .height(Length::FillPortion(47))
                    .into(),
            ],
            tw!("w-full h-full gap-5"),
        );

        let content = col_tw(
            [
                header,
                container(grid)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into(),
            ],
            tw!("w-full h-full px-7 py-5 gap-4"),
        );

        let shell = Element::new(BentoShellWidget {
            content,
            pal,
            needs_animation: self.needs_animation(),
            modal_open: self.modal_open,
        });

        let modal = self.modal_open.then(|| self.view_frosted_modal());
        let with_modal = backdrop_host(Element::new(ModalHost::new(
            shell,
            modal,
            Message::CloseModal,
        )));

        if self.ink_mode {
            dark_scope(with_modal)
        } else {
            light_scope(with_modal)
        }
    }

    // ------------------------------------------------------------------------
    // Header (56px ultra-quiet top bar)
    // ------------------------------------------------------------------------

    fn view_header(&self) -> Element<'_, Message> {
        let brand_svg = SvgScene::new(22.0, 22.0)
            .rect(2.5, 2.5, 17.0, 17.0)
            .circle(11.0, 11.0, 4.5)
            .line_cap(SvgLineCap::Round)
            .line_join(SvgLineJoin::Round);
        let brand_dot = SvgScene::new(8.0, 8.0).circle(4.0, 4.0, 2.2);

        let brand_mark = stack_tw(
            [
                svg_tw(
                    brand_svg,
                    tw!("w-[22px] h-[22px] fill-none stroke-[1.5] stroke-[#141416] dark:stroke-[#F4F4F5]"),
                ),
                box_tw(
                    svg_tw(
                        brand_dot,
                        IssStyle::new()
                            .merge(tw!("w-[8px] h-[8px] stroke-none"))
                            .fill(color_to_iss(ACCENT_VERMILION)),
                    ),
                    tw!("w-[22px] h-[22px] items-center justify-center"),
                ),
            ],
            tw!("w-[22px] h-[22px]"),
        );

        let left = row_tw(
            [
                brand_mark,
                text_tw(
                    "WSS Studio",
                    tw!("text-[15px] font-semibold tracking-tight text-[#141416] dark:text-[#F4F4F5]"),
                )
                .into(),
                box_tw(
                    text_tw(
                        "wgpu 0.3",
                        tw!("text-[11px] font-medium tabular-nums text-[#575652] dark:text-[#A1A1AA]"),
                    ),
                    tw!(
                        "px-2.5 py-0.5 rounded-full bg-[#EAE8E1] dark:bg-[#1C1E25] \
                         border border-[#E4E2DC] dark:border-[#26282F]"
                    ),
                ),
            ],
            tw!("items-center gap-2.5"),
        );

        // Auto-play toggle pill
        let autoplay_dot_color = if self.is_autoplay_running() {
            ACCENT_AMBER
        } else if self.autoplay_enabled {
            ACCENT_SKY
        } else {
            ACCENT_ZINC
        };
        let autoplay_state_text = if !self.autoplay_enabled {
            "Off"
        } else if self.spotlight_hovered {
            "Paused"
        } else {
            "On"
        };
        let autoplay_btn = button(row_tw(
            [
                box_tw(
                    Space::new().width(6).height(6),
                    IssStyle::new()
                        .merge(tw!("w-[6px] h-[6px] rounded-full"))
                        .bg(color_to_iss(autoplay_dot_color)),
                ),
                text_tw(
                    "Auto-play",
                    tw!("text-[12px] font-medium text-[#575652] dark:text-[#A1A1AA]"),
                )
                .into(),
                text_tw(
                    autoplay_state_text,
                    tw!("text-[12px] font-semibold text-[#141416] dark:text-[#F4F4F5]"),
                )
                .into(),
            ],
            tw!("items-center gap-1.5"),
        ))
        .on_press(Message::ToggleAutoplay)
        .tw(tw!(
            "px-3.5 py-1.5 rounded-full bg-[#FFFFFF] dark:bg-[#17181C] \
             hover:bg-[#F3F2ED] dark:hover:bg-[#1F2129] \
             border border-[#E4E2DC] dark:border-[#26282F] cursor-pointer"
        ));

        // Ink / Paper toggle pill
        let seg_btn = |label: &'static str, active: bool, target_ink: bool| -> Element<'_, Message> {
            let btn_tw = if active {
                tw!(
                    "px-3 py-1 rounded-full bg-[#141416] dark:bg-[#F4F4F5] cursor-pointer"
                )
            } else {
                tw!(
                    "px-3 py-1 rounded-full bg-transparent hover:bg-[#E4E2DC]/60 \
                     dark:hover:bg-[#26282F]/70 cursor-pointer"
                )
            };
            let txt_tw = if active {
                tw!("text-[12px] font-semibold text-[#F6F5F1] dark:text-[#101114]")
            } else {
                tw!("text-[12px] font-medium text-[#575652] dark:text-[#A1A1AA]")
            };
            button(text_tw(label, txt_tw))
                .on_press(Message::SetInkMode(target_ink))
                .tw(btn_tw)
        };

        let theme_pill = box_tw(
            row_tw(
                [
                    seg_btn("Ink", self.ink_mode, true),
                    seg_btn("Paper", !self.ink_mode, false),
                ],
                tw!("items-center gap-0.5"),
            ),
            tw!(
                "p-[3px] rounded-full bg-[#EFECE6] dark:bg-[#17181C] \
                 border border-[#E4E2DC] dark:border-[#26282F]"
            ),
        );

        // Command / Frosted Modal trigger pill
        let modal_btn = button(row_tw(
            [
                text_tw(
                    "Inspector",
                    tw!("text-[12px] font-semibold text-[#F6F5F1] dark:text-[#101114]"),
                )
                .into(),
                box_tw(
                    text_tw(
                        "Ctrl+K",
                        tw!(
                            "text-[10px] font-semibold tabular-nums \
                             text-[#D4D4D8] dark:text-[#575652]"
                        ),
                    ),
                    tw!(
                        "px-1.5 py-0.5 rounded-full bg-[#27272A] dark:bg-[#E4E2DC]"
                    ),
                ),
            ],
            tw!("items-center gap-2"),
        ))
        .on_press(Message::OpenModal)
        .tw(tw!(
            "pl-3.5 pr-2 py-1.5 rounded-full bg-[#141416] dark:bg-[#F4F4F5] \
             hover:bg-[#27272A] dark:hover:bg-[#E4E4E7] cursor-pointer"
        ));

        let right = row_tw(
            [autoplay_btn, theme_pill, modal_btn],
            tw!("items-center gap-2.5"),
        );

        box_tw(
            row_tw([left, right], tw!("w-full items-center justify-between")),
            tw!("w-full h-[46px] items-center"),
        )
    }

    // ------------------------------------------------------------------------
    // Tile A (Top Left ~62%): Spotlight Accordion + 3D Dot-Matrix Card
    // ------------------------------------------------------------------------

    fn view_tile_spotlight(&self, pal: &Palette, theme_t: f32) -> Element<'_, Message> {
        let accordion_header = row_tw(
            [
                text_tw(
                    "ENGINE SPOTLIGHT",
                    tw!("text-[10px] font-semibold tracking-widest text-[#87857E] dark:text-[#71717A]"),
                )
                .into(),
                text_tw(
                    "Up / Down",
                    tw!("text-[11px] font-medium text-[#87857E] dark:text-[#71717A]"),
                )
                .into(),
            ],
            tw!("w-full items-center justify-between"),
        );

        let progress = if self.autoplay_enabled {
            (self.autoplay_elapsed / AUTOPLAY_DURATION_SECS).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let accordion_deck = Element::new(AccordionDeckWidget {
            active: self.active_feature,
            expand: [
                self.accordion_expand[0].value.clamp(0.0, 1.0),
                self.accordion_expand[1].value.clamp(0.0, 1.0),
                self.accordion_expand[2].value.clamp(0.0, 1.0),
            ],
            highlight_pos: self.highlight_pos.value.clamp(0.0, 2.0),
            autoplay_progress: progress,
            show_progress: self.autoplay_enabled && !self.spotlight_hovered,
            pal: *pal,
        });

        let left_col = col_tw(
            [
                accordion_header,
                container(accordion_deck)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into(),
            ],
            tw!("w-full h-full gap-3"),
        );

        // Right 3D cursor-tilting dot-matrix stage
        let reveal = self.card_reveal.value.clamp(0.0, 1.0);
        let prev_bg = lerp_color(
            self.prev_feature.card_tint_paper(),
            self.prev_feature.card_tint_ink(),
            theme_t,
        );
        let next_bg = lerp_color(
            self.active_feature.card_tint_paper(),
            self.active_feature.card_tint_ink(),
            theme_t,
        );
        let card_bg = lerp_color(prev_bg, next_bg, reveal);
        let accent = self.active_feature.accent();
        let card_border = lerp_color(pal.inner_border, accent, 0.22);

        let dot_canvas = Element::new(DotMatrixWidget {
            seed: self.active_feature.seed(),
            accent,
            dot_base: if self.ink_mode {
                Color::from_rgba(0.95, 0.95, 0.96, 0.22)
            } else {
                Color::from_rgba(0.10, 0.10, 0.12, 0.20)
            },
            pointer: self.card_pointer,
            ripples: self.ripples.clone(),
            reveal,
        });

        // Floating native WSS micro-card with blur(6px)->0 + opacity + scale + tabular-nums CountUp
        let (metric_num, metric_unit) = self
            .active_feature
            .format_metric(self.card_metric.value);
        let mini_bars = self.active_feature.mini_bars();

        let micro_card_inner = col_tw(
            [
                row_tw(
                    [
                        box_tw(
                            row_tw(
                                [
                                    box_tw(
                                        Space::new().width(6).height(6),
                                        IssStyle::new()
                                            .merge(tw!("w-[6px] h-[6px] rounded-full"))
                                            .bg(color_to_iss(accent)),
                                    ),
                                    text_tw(
                                        self.active_feature.card_chip(),
                                        tw!(
                                            "text-[10px] font-semibold tabular-nums \
                                             text-[#575652] dark:text-[#D4D4D8]"
                                        ),
                                    )
                                    .into(),
                                ],
                                tw!("items-center gap-1.5"),
                            ),
                            tw!(
                                "px-2.5 py-0.5 rounded-full bg-[#F3F2ED] dark:bg-[#232630] \
                                 border border-[#E4E2DC] dark:border-[#323644]"
                            ),
                        ),
                        text_tw(
                            self.active_feature.tag(),
                            tw!("text-[10px] font-medium text-[#87857E] dark:text-[#71717A]"),
                        )
                        .into(),
                    ],
                    tw!("w-full items-center justify-between"),
                ),
                row_tw(
                    [
                        text_tw(
                            metric_num,
                            tw!(
                                "text-[26px] font-semibold tracking-tight tabular-nums \
                                 text-[#141416] dark:text-[#F4F4F5]"
                            ),
                        )
                        .into(),
                        text_tw(
                            metric_unit,
                            IssStyle::new()
                                .merge(tw!("text-[13px] font-semibold tracking-tight"))
                                .text_color(color_to_iss(accent)),
                        )
                        .into(),
                    ],
                    tw!("items-baseline gap-1.5"),
                ),
                text_tw(
                    self.active_feature.card_subtitle(),
                    tw!("text-[11px] font-medium text-[#575652] dark:text-[#A1A1AA]"),
                )
                .into(),
                row_tw(
                    [
                        box_tw(
                            Space::new().width(Length::Fill).height(4),
                            IssStyle::new()
                                .merge(tw!("h-[4px] rounded-full"))
                                .bg(color_to_iss(accent)),
                        ),
                        box_tw(
                            Space::new().width(Length::Fill).height(4),
                            IssStyle::new()
                                .merge(tw!("h-[4px] rounded-full"))
                                .bg(color_to_iss(with_alpha(accent, mini_bars[1] * 0.65))),
                        ),
                        box_tw(
                            Space::new().width(Length::Fill).height(4),
                            IssStyle::new()
                                .merge(tw!("h-[4px] rounded-full"))
                                .bg(color_to_iss(with_alpha(pal.text_muted, 0.35))),
                        ),
                    ],
                    tw!("w-full gap-1.5 pt-1"),
                ),
            ],
            tw!("w-full gap-2"),
        );

        let mut micro_style = IssStyle::new()
            .merge(tw!(
                "w-[214px] p-4 rounded-[12px] bg-[#FFFFFF]/92 dark:bg-[#17181C]/92 \
                 border border-[#E4E2DC] dark:border-[#323644] shadow-xl"
            ))
            .opacity_f32((0.15 + 0.85 * reveal).clamp(0.0, 1.0))
            .scale_factor(0.94 + 0.06 * reveal);

        let blur_px = (1.0 - reveal) * 6.0;
        if blur_px > 0.06 {
            micro_style = micro_style.blur_px(blur_px);
        }

        let floating_micro_card = box_tw(
            box_tw(micro_card_inner, &micro_style),
            tw!("w-full h-full items-center justify-center"),
        );

        let mut stage_style = IssStyle::new()
            .merge(tw!("w-full h-full rounded-[12px] overflow-hidden border"))
            .bg(color_to_iss(card_bg))
            .border_color(color_to_iss(card_border));

        let rx = self.tilt_x.value;
        let ry = self.tilt_y.value;
        if rx.abs() > 0.02 || ry.abs() > 0.02 {
            stage_style = stage_style.rotate_x(rx).rotate_y(ry);
        }

        let tilted_card = box_tw(
            stack_tw([dot_canvas, floating_micro_card], tw!("w-full h-full")),
            &stage_style,
        );

        // Parent `perspective(1100px)` establishes real 3D foreshortening via TRANSFORM_WARP_WGSL.
        let perspective_wrap = box_tw(
            tilted_card,
            IssStyle::new()
                .merge(tw!("w-full h-full p-1.5 items-center justify-center"))
                .perspective_px(1100.0),
        );

        let tracked_stage = Element::new(TiltStageWidget {
            inner: perspective_wrap,
        });

        let split = row_tw(
            [
                container(left_col)
                    .width(Length::FillPortion(51))
                    .height(Length::Fill)
                    .into(),
                container(tracked_stage)
                    .width(Length::FillPortion(49))
                    .height(Length::Fill)
                    .into(),
            ],
            tw!("w-full h-full gap-5"),
        );

        let tile = box_tw(
            split,
            tw!(
                "w-full h-full p-5 rounded-[18px] bg-[#FFFFFF] dark:bg-[#17181C] \
                 border border-[#E4E2DC] dark:border-[#26282F]"
            ),
        );

        Element::new(HoverRegionWidget {
            inner: tile,
            hovered: self.spotlight_hovered,
            on_change: Message::SetSpotlightHover,
        })
    }

    // ------------------------------------------------------------------------
    // Tile B (Top Right ~38%): Scrubbable 30-Day Frame Velocity Sparkline
    // ------------------------------------------------------------------------

    fn view_tile_sparkline(&self, pal: &Palette) -> Element<'_, Message> {
        let date_label = match self.scrub_day {
            Some(idx) => SPARKLINE_DAYS[idx].0,
            None => "30-Day Rolling",
        };

        let header = row_tw(
            [
                text_tw(
                    "FRAME VELOCITY",
                    tw!("text-[10px] font-semibold tracking-widest text-[#87857E] dark:text-[#71717A]"),
                )
                .into(),
                text_tw(
                    date_label,
                    tw!("text-[11px] font-medium tabular-nums text-[#575652] dark:text-[#A1A1AA]"),
                )
                .into(),
            ],
            tw!("w-full items-center justify-between"),
        );

        let ms_text = format!("{:.2} ms", self.odometer_ms.value.clamp(0.0, 9.99));
        let builds_count = self.odometer_builds.value.round().max(0.0) as u32;
        let builds_text = if self.scrub_day.is_some() {
            format!("{} builds / day", format_commas(builds_count))
        } else {
            format!("{} builds", format_commas(builds_count))
        };
        let p99_text = format!("{:.2} ms p99", self.odometer_p99.value.clamp(0.0, 9.99));

        let delta_pill = box_tw(
            text_tw(
                "+18.4%",
                IssStyle::new()
                    .merge(tw!("text-[11px] font-semibold tabular-nums"))
                    .text_color(color_to_iss(ACCENT_AMBER)),
            ),
            IssStyle::new()
                .merge(tw!("px-2.5 py-0.5 rounded-full border"))
                .bg(color_to_iss(with_alpha(ACCENT_AMBER, 0.14)))
                .border_color(color_to_iss(with_alpha(ACCENT_AMBER, 0.30))),
        );

        let odometer_row = row_tw(
            [
                text_tw(
                    ms_text,
                    tw!(
                        "text-[30px] font-semibold tracking-tight tabular-nums \
                         text-[#141416] dark:text-[#F4F4F5]"
                    ),
                )
                .into(),
                delta_pill,
            ],
            tw!("w-full items-center justify-between"),
        );

        let sub_stats = row_tw(
            [
                text_tw(
                    builds_text,
                    tw!("text-[12px] font-medium tabular-nums text-[#575652] dark:text-[#A1A1AA]"),
                )
                .into(),
                text_tw(
                    p99_text,
                    tw!("text-[12px] font-medium tabular-nums text-[#87857E] dark:text-[#71717A]"),
                )
                .into(),
            ],
            tw!("w-full items-center justify-between"),
        );

        let sparkline = Element::new(SparklineWidget {
            scrub_day: self.scrub_day,
            scrub_x: self.scrub_x_smooth.value.clamp(0.0, 29.0),
            scrub_alpha: self.scrub_alpha.value.clamp(0.0, 1.0),
            pal: *pal,
        });

        box_tw(
            col_tw(
                [
                    header,
                    odometer_row,
                    sub_stats,
                    container(sparkline)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into(),
                ],
                tw!("w-full h-full gap-2"),
            ),
            tw!(
                "w-full h-full p-5 rounded-[18px] bg-[#FFFFFF] dark:bg-[#17181C] \
                 border border-[#E4E2DC] dark:border-[#26282F]"
            ),
        )
    }

    // ------------------------------------------------------------------------
    // Tile C (Bottom Left ~36%): Period-Switching Proportional Breakdown
    // ------------------------------------------------------------------------

    fn view_tile_allocation(&self, pal: &Palette) -> Element<'_, Message> {
        let total_runs = self.period_total.value.round().max(0.0) as u32;

        let period_tabs = Element::new(SegmentedPillWidget {
            labels: &["Weekly", "Monthly", "Yearly"],
            active_idx: self.period.idx(),
            pill_pos: self.period_pill_sp.value.clamp(0.0, 2.0),
            pal: *pal,
            on_select: |i| Message::SelectPeriod(Period::from_idx(i)),
        });

        let header = row_tw(
            [
                col_tw(
                    [
                        text_tw(
                            "BUILD ALLOCATION",
                            tw!(
                                "text-[10px] font-semibold tracking-widest \
                                 text-[#87857E] dark:text-[#71717A]"
                            ),
                        )
                        .into(),
                        text_tw(
                            format!("{} runs", format_commas(total_runs)),
                            tw!(
                                "text-[18px] font-semibold tracking-tight tabular-nums \
                                 text-[#141416] dark:text-[#F4F4F5]"
                            ),
                        )
                        .into(),
                    ],
                    tw!("gap-0.5"),
                ),
                container(period_tabs).width(196).height(30).into(),
            ],
            tw!("w-full items-center justify-between gap-2"),
        );

        let shares = [
            self.seg_shares[0].value.max(0.02),
            self.seg_shares[1].value.max(0.02),
            self.seg_shares[2].value.max(0.02),
            self.seg_shares[3].value.max(0.02),
            self.seg_shares[4].value.max(0.02),
        ];
        let seg_colors = [
            pal.core_seg,
            ACCENT_SKY,
            ACCENT_AMBER,
            ACCENT_VERMILION,
            ACCENT_ZINC,
        ];

        let prop_bar = container(Element::new(ProportionalBarWidget {
            shares,
            colors: seg_colors,
            hovered: self.hovered_seg,
        }))
        .width(Length::Fill)
        .height(22);

        // Compact horizontal category legend
        let mut legend_items: Vec<Element<'_, Message>> = Vec::with_capacity(5);
        for i in 0..5 {
            let is_hl = self.hovered_seg == Some(i);
            let name_style = if is_hl {
                tw!("text-[11px] font-semibold text-[#141416] dark:text-[#F4F4F5]")
            } else {
                tw!("text-[11px] font-medium text-[#575652] dark:text-[#A1A1AA]")
            };
            legend_items.push(row_tw(
                [
                    box_tw(
                        Space::new().width(7).height(7),
                        IssStyle::new()
                            .merge(tw!("w-[7px] h-[7px] rounded-full"))
                            .bg(color_to_iss(seg_colors[i])),
                    ),
                    text_tw(CATEGORY_NAMES[i], name_style).into(),
                ],
                tw!("items-center gap-1.5"),
            ));
        }
        let legend = row_tw(legend_items, tw!("w-full items-center justify-between"));

        // 3 clean aligned tabular-nums summary rows
        let sum_shares: f32 = shares.iter().sum();
        let core_wgpu_pct = ((shares[0] + shares[1]) / sum_shares * 100.0).round() as u32;
        let sdk_tests_pct = ((shares[2] + shares[3]) / sum_shares * 100.0).round() as u32;
        let core_wgpu_runs = ((shares[0] + shares[1]) / sum_shares * total_runs as f32).round() as u32;
        let sdk_tests_runs = ((shares[2] + shares[3]) / sum_shares * total_runs as f32).round() as u32;

        let summary_row = |label: &'static str,
                           mid: String,
                           right: String,
                           right_accent: Option<Color>|
         -> Element<'_, Message> {
            let right_el = if let Some(col) = right_accent {
                text_tw(
                    right,
                    IssStyle::new()
                        .merge(tw!("text-[12px] font-semibold tabular-nums"))
                        .text_color(color_to_iss(col)),
                )
                .into()
            } else {
                text_tw(
                    right,
                    tw!("text-[12px] font-semibold tabular-nums text-[#141416] dark:text-[#F4F4F5]"),
                )
                .into()
            };
            box_tw(
                row_tw(
                    [
                        text_tw(
                            label,
                            tw!("text-[12px] font-medium text-[#575652] dark:text-[#A1A1AA]"),
                        )
                        .into(),
                        row_tw(
                            [
                                text_tw(
                                    mid,
                                    tw!("text-[12px] font-medium tabular-nums text-[#87857E] dark:text-[#71717A]"),
                                )
                                .into(),
                                right_el,
                            ],
                            tw!("items-center gap-3"),
                        ),
                    ],
                    tw!("w-full items-center justify-between"),
                ),
                tw!("w-full pt-2.5 border-t border-[#E4E2DC] dark:border-[#26282F]"),
            )
        };

        let rows = col_tw(
            [
                summary_row(
                    "Core + WGPU",
                    format!("{core_wgpu_pct}%"),
                    format_commas(core_wgpu_runs),
                    None,
                ),
                summary_row(
                    "UI SDK + Tests",
                    format!("{sdk_tests_pct}%"),
                    format_commas(sdk_tests_runs),
                    None,
                ),
                summary_row(
                    "Cache Hit Rate",
                    format!("{:.1}%", self.period_cache.value),
                    self.period.cache_delta().to_string(),
                    Some(ACCENT_AMBER),
                ),
            ],
            tw!("w-full gap-2.5"),
        );

        box_tw(
            col_tw(
                [header, prop_bar.into(), legend, rows],
                tw!("w-full h-full justify-between gap-3"),
            ),
            tw!(
                "w-full h-full p-5 rounded-[18px] bg-[#FFFFFF] dark:bg-[#17181C] \
                 border border-[#E4E2DC] dark:border-[#26282F]"
            ),
        )
    }

    // ------------------------------------------------------------------------
    // Tile D (Bottom Center ~36%): Animated YoY 12-Month Bars (2026 vs 2025)
    // ------------------------------------------------------------------------

    fn view_tile_yoy_bars(&self, pal: &Palette) -> Element<'_, Message> {
        let year_tabs = Element::new(SegmentedPillWidget {
            labels: &["2026", "2025"],
            active_idx: self.year.idx(),
            pill_pos: self.year_pill_sp.value.clamp(0.0, 1.0),
            pal: *pal,
            on_select: |i| Message::SelectYear(YearChoice::from_idx(i)),
        });

        let readout_val = self.year_readout.value.round().max(0.0) as u32;
        let readout_text = match self.hovered_bar {
            Some(m) => format!(
                "{} {} · {}",
                MONTH_SHORT[m],
                self.year.label(),
                format_commas(readout_val)
            ),
            None => format!("{} builds", format_commas(readout_val)),
        };

        let header = row_tw(
            [
                col_tw(
                    [
                        text_tw(
                            "SHIPPED BUILDS",
                            tw!(
                                "text-[10px] font-semibold tracking-widest \
                                 text-[#87857E] dark:text-[#71717A]"
                            ),
                        )
                        .into(),
                        text_tw(
                            readout_text,
                            tw!(
                                "text-[18px] font-semibold tracking-tight tabular-nums \
                                 text-[#141416] dark:text-[#F4F4F5]"
                            ),
                        )
                        .into(),
                    ],
                    tw!("gap-0.5"),
                ),
                container(year_tabs).width(114).height(30).into(),
            ],
            tw!("w-full items-center justify-between gap-2"),
        );

        let heights = [
            self.bar_heights[0].value,
            self.bar_heights[1].value,
            self.bar_heights[2].value,
            self.bar_heights[3].value,
            self.bar_heights[4].value,
            self.bar_heights[5].value,
            self.bar_heights[6].value,
            self.bar_heights[7].value,
            self.bar_heights[8].value,
            self.bar_heights[9].value,
            self.bar_heights[10].value,
            self.bar_heights[11].value,
        ];

        let bars = Element::new(MonthlyBarsWidget {
            heights,
            max_val: 1120.0,
            peak_idx: self.year.peak_idx(),
            hovered: self.hovered_bar,
            hover_accent: if self.year == YearChoice::Y2026 {
                ACCENT_AMBER
            } else {
                ACCENT_SKY
            },
            pal: *pal,
        });

        let footer = box_tw(
            row_tw(
                [
                    col_tw(
                        [
                            text_tw(
                                "YoY Velocity",
                                tw!("text-[11px] font-medium text-[#87857E] dark:text-[#71717A]"),
                            )
                            .into(),
                            text_tw(
                                self.year.yoy_label(),
                                IssStyle::new()
                                    .merge(tw!("text-[13px] font-semibold tabular-nums"))
                                    .text_color(color_to_iss(ACCENT_AMBER)),
                            )
                            .into(),
                        ],
                        tw!("gap-0.5"),
                    ),
                    col_tw(
                        [
                            text_tw(
                                "Peak Month",
                                tw!("text-[11px] font-medium text-[#87857E] dark:text-[#71717A]"),
                            )
                            .into(),
                            text_tw(
                                self.year.peak_summary(),
                                tw!(
                                    "text-[13px] font-semibold tabular-nums \
                                     text-[#141416] dark:text-[#F4F4F5]"
                                ),
                            )
                            .into(),
                        ],
                        tw!("items-end gap-0.5"),
                    ),
                ],
                tw!("w-full items-center justify-between"),
            ),
            tw!("w-full pt-2.5 border-t border-[#E4E2DC] dark:border-[#26282F]"),
        );

        box_tw(
            col_tw(
                [
                    header,
                    container(bars).width(Length::Fill).height(Length::Fill).into(),
                    footer,
                ],
                tw!("w-full h-full gap-2.5"),
            ),
            tw!(
                "w-full h-full p-5 rounded-[18px] bg-[#FFFFFF] dark:bg-[#17181C] \
                 border border-[#E4E2DC] dark:border-[#26282F]"
            ),
        )
    }

    // ------------------------------------------------------------------------
    // Tile E (Bottom Right ~28%): Hardware Arc Dial + Frosted Modal Launcher
    // ------------------------------------------------------------------------

    fn view_tile_dial_launcher(&self, pal: &Palette) -> Element<'_, Message> {
        let header = row_tw(
            [
                text_tw(
                    "TELEMETRY DIAL",
                    tw!("text-[10px] font-semibold tracking-widest text-[#87857E] dark:text-[#71717A]"),
                )
                .into(),
                text_tw(
                    "Click dial",
                    tw!("text-[11px] font-medium text-[#87857E] dark:text-[#71717A]"),
                )
                .into(),
            ],
            tw!("w-full items-center justify-between"),
        );

        let dial = Element::new(ArcDialWidget {
            fraction: self.dial_arc_sp.value.clamp(0.0, 1.0),
            value_text: self.dial_metric.format_value(self.dial_val_smooth.value),
            unit: self.dial_metric.unit(),
            caption: self.dial_metric.caption(),
            accent: self.dial_metric.accent(),
            active_dot: self.dial_metric.idx(),
            hover_t: self.dial_hover.value.clamp(0.0, 1.0),
            pal: *pal,
        });

        let launch_btn = button(row_tw(
            [
                text_tw(
                    "Open Frosted Inspector",
                    tw!("text-[12px] font-semibold tracking-tight text-[#F6F5F1] dark:text-[#101114]"),
                )
                .into(),
            ],
            tw!("w-full items-center justify-center"),
        ))
        .on_press(Message::OpenModal)
        .tw(tw!(
            "w-full py-2.5 px-4 rounded-full bg-[#141416] dark:bg-[#F4F4F5] \
             hover:bg-[#27272A] dark:hover:bg-[#E4E4E7] \
             border border-[#27272A] dark:border-[#FFFFFF] \
             shadow-md cursor-pointer"
        ));

        box_tw(
            col_tw(
                [
                    header,
                    container(dial).width(Length::Fill).height(Length::Fill).into(),
                    launch_btn,
                ],
                tw!("w-full h-full gap-2"),
            ),
            tw!(
                "w-full h-full p-5 rounded-[18px] bg-[#FFFFFF] dark:bg-[#17181C] \
                 border border-[#E4E2DC] dark:border-[#26282F]"
            ),
        )
    }

    // ------------------------------------------------------------------------
    // Cross-Overlay GPU `backdrop-blur-lg` Frosted Modal (`iss::backdrop_host`)
    // ------------------------------------------------------------------------

    fn view_frosted_modal(&self) -> Element<'_, Message> {
        let metric_card = |label: &'static str,
                           value: &'static str,
                           sub: &'static str,
                           dot: Color|
         -> Element<'_, Message> {
            box_tw(
                col_tw(
                    [
                        row_tw(
                            [
                                box_tw(
                                    Space::new().width(6).height(6),
                                    IssStyle::new()
                                        .merge(tw!("w-[6px] h-[6px] rounded-full"))
                                        .bg(color_to_iss(dot)),
                                ),
                                text_tw(
                                    label,
                                    tw!(
                                        "text-[10px] font-semibold tracking-wider \
                                         text-[#87857E] dark:text-[#71717A]"
                                    ),
                                )
                                .into(),
                            ],
                            tw!("items-center gap-1.5"),
                        ),
                        text_tw(
                            value,
                            tw!(
                                "text-[18px] font-semibold tracking-tight tabular-nums \
                                 text-[#141416] dark:text-[#F4F4F5]"
                            ),
                        )
                        .into(),
                        text_tw(
                            sub,
                            tw!("text-[11px] font-medium text-[#575652] dark:text-[#A1A1AA]"),
                        )
                        .into(),
                    ],
                    tw!("w-full gap-1"),
                ),
                tw!(
                    "w-full p-3.5 rounded-[12px] bg-[#F8F7F4]/85 dark:bg-[#1D1F25]/85 \
                     border border-[#E4E2DC] dark:border-[#2D303A]"
                ),
            )
        };

        let header = row_tw(
            [
                col_tw(
                    [
                        text_tw(
                            "Studio Telemetry Inspector",
                            tw!(
                                "text-[16px] font-semibold tracking-tight \
                                 text-[#141416] dark:text-[#F4F4F5]"
                            ),
                        )
                        .into(),
                        text_tw(
                            "Hardware backdrop capture across live wgpu render targets.",
                            tw!("text-[12px] text-[#575652] dark:text-[#A1A1AA]"),
                        )
                        .into(),
                    ],
                    tw!("gap-1"),
                ),
                box_tw(
                    text_tw(
                        "Esc",
                        tw!(
                            "text-[11px] font-semibold tabular-nums \
                             text-[#575652] dark:text-[#A1A1AA]"
                        ),
                    ),
                    tw!(
                        "px-2.5 py-0.5 rounded-full bg-[#EFECE6] dark:bg-[#232630] \
                         border border-[#E4E2DC] dark:border-[#323644]"
                    ),
                ),
            ],
            tw!("w-full items-start justify-between gap-3"),
        );

        let metrics = row_tw(
            [
                container(metric_card("PIPELINE", "wgpu", "Zero-Readback", ACCENT_SKY))
                    .width(Length::FillPortion(1))
                    .into(),
                container(metric_card("PACING", "120 FPS", "0.84 ms avg", ACCENT_AMBER))
                    .width(Length::FillPortion(1))
                    .into(),
                container(metric_card("IDLE CPU", "0.0%", "Wait-mode", ACCENT_VERMILION))
                    .width(Length::FillPortion(1))
                    .into(),
            ],
            tw!("w-full gap-3"),
        );

        let state_strip = box_tw(
            row_tw(
                [
                    col_tw(
                        [
                            text_tw(
                                "Active Spotlight",
                                tw!("text-[10px] font-semibold tracking-wider text-[#87857E] dark:text-[#71717A]"),
                            )
                            .into(),
                            text_tw(
                                self.active_feature.title(),
                                tw!("text-[12px] font-semibold text-[#141416] dark:text-[#F4F4F5]"),
                            )
                            .into(),
                        ],
                        tw!("gap-0.5"),
                    ),
                    col_tw(
                        [
                            text_tw(
                                "Scope",
                                tw!("text-[10px] font-semibold tracking-wider text-[#87857E] dark:text-[#71717A]"),
                            )
                            .into(),
                            text_tw(
                                format!("{} · {}", self.period.label(), self.year.label()),
                                tw!("text-[12px] font-semibold tabular-nums text-[#141416] dark:text-[#F4F4F5]"),
                            )
                            .into(),
                        ],
                        tw!("gap-0.5"),
                    ),
                    button(text_tw(
                        if self.ink_mode { "Switch to Paper" } else { "Switch to Ink" },
                        tw!("text-[11px] font-semibold text-[#141416] dark:text-[#F4F4F5]"),
                    ))
                    .on_press(Message::SetInkMode(!self.ink_mode))
                    .tw(tw!(
                        "px-3 py-1.5 rounded-full bg-[#FFFFFF] dark:bg-[#26282F] \
                         hover:bg-[#EFECE6] dark:hover:bg-[#323644] \
                         border border-[#E4E2DC] dark:border-[#3A3E4C] cursor-pointer"
                    )),
                ],
                tw!("w-full items-center justify-between gap-3"),
            ),
            tw!(
                "w-full px-4 py-3 rounded-[12px] bg-[#F8F7F4]/85 dark:bg-[#1D1F25]/85 \
                 border border-[#E4E2DC] dark:border-[#2D303A]"
            ),
        );

        let footer = row_tw(
            [
                text_tw(
                    "Click frosted scrim or press Esc to close",
                    tw!("text-[11px] font-medium text-[#87857E] dark:text-[#71717A]"),
                )
                .into(),
                button(text_tw(
                    "Close",
                    tw!("text-[12px] font-semibold text-[#F6F5F1] dark:text-[#101114]"),
                ))
                .on_press(Message::CloseModal)
                .tw(tw!(
                    "px-5 py-2 rounded-full bg-[#141416] dark:bg-[#F4F4F5] \
                     hover:bg-[#27272A] dark:hover:bg-[#E4E4E7] cursor-pointer"
                )),
            ],
            tw!("w-full items-center justify-between"),
        );

        let dialog = box_tw(
            col_tw([header, metrics, state_strip, footer], tw!("w-full gap-4")),
            tw!(
                "w-[508px] p-6 rounded-[18px] bg-[#FFFFFF]/88 dark:bg-[#17181C]/86 \
                 border border-[#E4E2DC] dark:border-[#323644] shadow-2xl"
            ),
        );

        box_tw(
            dialog,
            tw!(
                "w-full h-full items-center justify-center \
                 backdrop-blur-lg bg-[#101114]/40 dark:bg-[#090A0D]/55"
            ),
        )
    }
}

// ============================================================================
// Pure-WGPU Mesh Builder (Anti-aliased Shapes, Curves, Arcs & Gradients)
// ============================================================================

struct MeshBuilder {
    vertices: Vec<SolidVertex2D>,
    indices: Vec<u32>,
}

impl MeshBuilder {
    fn with_capacity(verts: usize, inds: usize) -> Self {
        Self {
            vertices: Vec::with_capacity(verts),
            indices: Vec::with_capacity(inds),
        }
    }

    #[inline]
    fn push_vertex(&mut self, x: f32, y: f32, color: gfx_color::Packed) -> u32 {
        let idx = self.vertices.len() as u32;
        self.vertices.push(SolidVertex2D {
            position: [x, y],
            color,
        });
        idx
    }

    #[inline]
    fn push_tri(&mut self, a: u32, b: u32, c: u32) {
        self.indices.push(a);
        self.indices.push(b);
        self.indices.push(c);
    }

    fn push_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        if color.a <= 0.0005 || w <= 0.0 || h <= 0.0 {
            return;
        }
        let c = gfx_color::pack(color);
        let v0 = self.push_vertex(x, y, c);
        let v1 = self.push_vertex(x + w, y, c);
        let v2 = self.push_vertex(x + w, y + h, c);
        let v3 = self.push_vertex(x, y + h, c);
        self.push_tri(v0, v1, v2);
        self.push_tri(v0, v2, v3);
    }

    fn fill_disc(&mut self, cx: f32, cy: f32, radius: f32, color: Color, aa_px: f32, steps: usize) {
        if color.a <= 0.0005 || radius <= 0.0 {
            return;
        }
        let steps = steps.max(8);
        let c_solid = gfx_color::pack(color);
        let c_clear = gfx_color::pack(Color { a: 0.0, ..color });

        let inner_r = (radius - aa_px * 0.5).max(0.0);
        let outer_r = radius + aa_px * 0.5;
        let center_v = self.push_vertex(cx, cy, c_solid);

        let base = self.vertices.len() as u32;
        for i in 0..steps {
            let a = (i as f32 / steps as f32) * TAU;
            let (sa, ca) = a.sin_cos();
            self.push_vertex(cx + inner_r * ca, cy + inner_r * sa, c_solid);
            self.push_vertex(cx + outer_r * ca, cy + outer_r * sa, c_clear);
        }
        for i in 0..steps {
            let next = (i + 1) % steps;
            let i0 = base + (i * 2) as u32;
            let o0 = i0 + 1;
            let i1 = base + (next * 2) as u32;
            let o1 = i1 + 1;
            self.push_tri(center_v, i0, i1);
            self.push_tri(i0, o0, o1);
            self.push_tri(i0, o1, i1);
        }
    }

    fn fill_rounded_rect(&mut self, rect: Rectangle, radius: f32, color: Color) {
        if color.a <= 0.0005 || rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        let r = radius.min(rect.width * 0.5).min(rect.height * 0.5).max(0.0);
        if r <= 0.5 {
            self.push_rect(rect.x, rect.y, rect.width, rect.height, color);
            return;
        }
        let corner_steps = 8_usize;
        let mut pts: Vec<(f32, f32)> = Vec::with_capacity((corner_steps + 1) * 4);
        let corners = [
            (rect.x + rect.width - r, rect.y + r, -FRAC_PI_2, 0.0),
            (rect.x + rect.width - r, rect.y + rect.height - r, 0.0, FRAC_PI_2),
            (rect.x + r, rect.y + rect.height - r, FRAC_PI_2, PI),
            (rect.x + r, rect.y + r, PI, PI + FRAC_PI_2),
        ];
        for (cx, cy, a0, a1) in corners {
            for s in 0..=corner_steps {
                let t = s as f32 / corner_steps as f32;
                let a = lerp_f32(a0, a1, t);
                let (sa, ca) = a.sin_cos();
                pts.push((cx + r * ca, cy + r * sa));
            }
        }
        let c_solid = gfx_color::pack(color);
        let cx = rect.x + rect.width * 0.5;
        let cy = rect.y + rect.height * 0.5;
        let center_v = self.push_vertex(cx, cy, c_solid);
        let base = self.vertices.len() as u32;
        for &(px, py) in &pts {
            self.push_vertex(px, py, c_solid);
        }
        let n = pts.len() as u32;
        for i in 0..n {
            let next = (i + 1) % n;
            self.push_tri(center_v, base + i, base + next);
        }
    }

    fn stroke_rounded_rect(&mut self, rect: Rectangle, radius: f32, stroke_w: f32, color: Color) {
        if color.a <= 0.0005 || rect.width <= 0.0 || rect.height <= 0.0 || stroke_w <= 0.0 {
            return;
        }
        let r = radius.min(rect.width * 0.5).min(rect.height * 0.5).max(0.0);
        let corner_steps = 8_usize;
        let mut pts: Vec<(f32, f32)> = Vec::with_capacity((corner_steps + 1) * 4);
        let corners = [
            (rect.x + rect.width - r, rect.y + r, -FRAC_PI_2, 0.0),
            (rect.x + rect.width - r, rect.y + rect.height - r, 0.0, FRAC_PI_2),
            (rect.x + r, rect.y + rect.height - r, FRAC_PI_2, PI),
            (rect.x + r, rect.y + r, PI, PI + FRAC_PI_2),
        ];
        for (cx, cy, a0, a1) in corners {
            for s in 0..=corner_steps {
                let t = s as f32 / corner_steps as f32;
                let a = lerp_f32(a0, a1, t);
                let (sa, ca) = a.sin_cos();
                pts.push((cx + r * ca, cy + r * sa));
            }
        }
        let n = pts.len();
        let half = stroke_w * 0.5;
        let c_solid = gfx_color::pack(color);
        let base = self.vertices.len() as u32;
        for i in 0..n {
            let prev = pts[(i + n - 1) % n];
            let curr = pts[i];
            let next = pts[(i + 1) % n];
            let dx1 = curr.0 - prev.0;
            let dy1 = curr.1 - prev.1;
            let len1 = dx1.hypot(dy1).max(1e-4);
            let dx2 = next.0 - curr.0;
            let dy2 = next.1 - curr.1;
            let len2 = dx2.hypot(dy2).max(1e-4);
            let nx = ((dy1 / len1) + (dy2 / len2)) * 0.5;
            let ny = ((-dx1 / len1) + (-dx2 / len2)) * 0.5;
            let nlen = nx.hypot(ny).max(1e-4);
            let ox = (nx / nlen) * half;
            let oy = (ny / nlen) * half;
            self.push_vertex(curr.0 - ox, curr.1 - oy, c_solid);
            self.push_vertex(curr.0 + ox, curr.1 + oy, c_solid);
        }
        for i in 0..n {
            let next = (i + 1) % n;
            let a0 = base + (i * 2) as u32;
            let b0 = a0 + 1;
            let a1 = base + (next * 2) as u32;
            let b1 = a1 + 1;
            self.push_tri(a0, b0, b1);
            self.push_tri(a0, b1, a1);
        }
    }

    fn stroke_polyline(&mut self, pts: &[(f32, f32)], width: f32, color: Color) {
        if pts.len() < 2 || color.a <= 0.0005 || width <= 0.0 {
            return;
        }
        let half = width * 0.5;
        let aa = 0.85_f32;
        let c_solid = gfx_color::pack(color);
        let c_clear = gfx_color::pack(Color { a: 0.0, ..color });

        let base = self.vertices.len() as u32;
        for i in 0..pts.len() {
            let (tx, ty) = if i == 0 {
                (pts[1].0 - pts[0].0, pts[1].1 - pts[0].1)
            } else if i == pts.len() - 1 {
                (pts[i].0 - pts[i - 1].0, pts[i].1 - pts[i - 1].1)
            } else {
                (pts[i + 1].0 - pts[i - 1].0, pts[i + 1].1 - pts[i - 1].1)
            };
            let len = tx.hypot(ty).max(1e-4);
            let nx = -ty / len;
            let ny = tx / len;
            let (px, py) = pts[i];
            self.push_vertex(px - nx * (half + aa), py - ny * (half + aa), c_clear);
            self.push_vertex(px - nx * half, py - ny * half, c_solid);
            self.push_vertex(px + nx * half, py + ny * half, c_solid);
            self.push_vertex(px + nx * (half + aa), py + ny * (half + aa), c_clear);
        }
        for i in 0..(pts.len() - 1) {
            let r0 = base + (i * 4) as u32;
            let r1 = base + ((i + 1) * 4) as u32;
            for k in 0..3 {
                self.push_tri(r0 + k, r0 + k + 1, r1 + k + 1);
                self.push_tri(r0 + k, r1 + k + 1, r1 + k);
            }
        }
    }

    fn fill_area_under_curve(
        &mut self,
        pts: &[(f32, f32)],
        baseline_y: f32,
        top_color: Color,
        bottom_color: Color,
    ) {
        if pts.len() < 2 {
            return;
        }
        let c_top = gfx_color::pack(top_color);
        let c_bot = gfx_color::pack(bottom_color);
        let base = self.vertices.len() as u32;
        for &(px, py) in pts {
            self.push_vertex(px, py, c_top);
            self.push_vertex(px, baseline_y, c_bot);
        }
        for i in 0..(pts.len() - 1) {
            let t0 = base + (i * 2) as u32;
            let b0 = t0 + 1;
            let t1 = base + ((i + 1) * 2) as u32;
            let b1 = t1 + 1;
            self.push_tri(t0, b0, b1);
            self.push_tri(t0, b1, t1);
        }
    }

    fn stroke_arc(
        &mut self,
        center: Point,
        radius: f32,
        angles: (f32, f32),
        thickness: f32,
        color: Color,
    ) {
        let (cx, cy) = (center.x, center.y);
        let (start_rad, end_rad) = angles;
        let sweep = end_rad - start_rad;
        if color.a <= 0.0005 || sweep.abs() < 0.002 {
            return;
        }
        let steps = ((sweep.abs() * radius / 4.5).ceil() as usize).clamp(16, 96);
        let half = thickness * 0.5;
        let aa = 0.9_f32;
        let c_solid = gfx_color::pack(color);
        let c_clear = gfx_color::pack(Color { a: 0.0, ..color });

        let r0 = (radius - half - aa).max(0.0);
        let r1 = (radius - half).max(0.0);
        let r2 = radius + half;
        let r3 = radius + half + aa;

        let base = self.vertices.len() as u32;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let a = lerp_f32(start_rad, end_rad, t);
            let (sa, ca) = a.sin_cos();
            self.push_vertex(cx + r0 * ca, cy + r0 * sa, c_clear);
            self.push_vertex(cx + r1 * ca, cy + r1 * sa, c_solid);
            self.push_vertex(cx + r2 * ca, cy + r2 * sa, c_solid);
            self.push_vertex(cx + r3 * ca, cy + r3 * sa, c_clear);
        }
        for i in 0..steps {
            let row0 = base + (i * 4) as u32;
            let row1 = base + ((i + 1) * 4) as u32;
            for k in 0..3 {
                self.push_tri(row0 + k, row0 + k + 1, row1 + k + 1);
                self.push_tri(row0 + k, row1 + k + 1, row1 + k);
            }
        }

        // Rounded start & end caps
        let (s0, c0) = start_rad.sin_cos();
        let (s1, c1) = end_rad.sin_cos();
        self.fill_disc(cx + radius * c0, cy + radius * s0, half, color, 1.0, 14);
        self.fill_disc(cx + radius * c1, cy + radius * s1, half, color, 1.0, 14);
    }

    fn push_line_segment(&mut self, p0: (f32, f32), p1: (f32, f32), width: f32, color: Color) {
        if color.a <= 0.0005 {
            return;
        }
        let dx = p1.0 - p0.0;
        let dy = p1.1 - p0.1;
        let len = dx.hypot(dy);
        if len < 0.01 {
            return;
        }
        let nx = (-dy / len) * (width * 0.5);
        let ny = (dx / len) * (width * 0.5);
        let c = gfx_color::pack(color);
        let v0 = self.push_vertex(p0.0 - nx, p0.1 - ny, c);
        let v1 = self.push_vertex(p0.0 + nx, p0.1 + ny, c);
        let v2 = self.push_vertex(p1.0 + nx, p1.1 + ny, c);
        let v3 = self.push_vertex(p1.0 - nx, p1.1 - ny, c);
        self.push_tri(v0, v1, v2);
        self.push_tri(v0, v2, v3);
    }

    fn finish(self, clip_bounds: Rectangle) -> Option<Mesh> {
        if self.indices.is_empty() {
            return None;
        }
        Some(Mesh::Solid {
            buffers: Indexed {
                vertices: self.vertices,
                indices: self.indices,
            },
            transformation: Transformation::IDENTITY,
            clip_bounds,
        })
    }
}

// ============================================================================
// Text Drawing Helpers (Crisp Sans & Zero-Jitter Tabular Numerals)
// ============================================================================

#[derive(Clone, Copy)]
struct TextSpec {
    size: f32,
    font: Font,
    color: Color,
    align_x: adv_text::Alignment,
    align_y: alignment::Vertical,
    wrapping: adv_text::Wrapping,
}

fn draw_text_aligned(
    renderer: &mut iced::Renderer,
    content: &str,
    pos: Point,
    max_w: f32,
    spec: TextSpec,
    clip_bounds: Rectangle,
) {
    if spec.color.a <= 0.005 || content.is_empty() {
        return;
    }
    renderer.fill_text(
        adv_text::Text {
            content: content.to_string(),
            bounds: Size::new(max_w, spec.size * 4.5),
            size: Pixels(spec.size),
            line_height: adv_text::LineHeight::Relative(1.38),
            font: spec.font,
            align_x: spec.align_x,
            align_y: spec.align_y,
            shaping: adv_text::Shaping::Basic,
            wrapping: spec.wrapping,
        },
        pos,
        spec.color,
        clip_bounds,
    );
}

fn draw_tabular_centered(
    renderer: &mut iced::Renderer,
    content: &str,
    center: Point,
    size: f32,
    font: Font,
    color: Color,
    clip_bounds: Rectangle,
) {
    if color.a <= 0.005 {
        return;
    }
    let digit_w = size * 0.61;
    let dot_w = size * 0.30;
    let pct_w = size * 0.86;
    let space_w = size * 0.34;
    let char_w = size * 0.56;

    let mut widths: Vec<(char, f32)> = Vec::with_capacity(content.len());
    let mut total_w = 0.0_f32;
    for ch in content.chars() {
        let w = if ch.is_ascii_digit() {
            digit_w
        } else if ch == '.' || ch == ',' {
            dot_w
        } else if ch == '%' {
            pct_w
        } else if ch == ' ' {
            space_w
        } else {
            char_w
        };
        widths.push((ch, w));
        total_w += w;
    }

    let spec = TextSpec {
        size,
        font,
        color,
        align_x: adv_text::Alignment::Center,
        align_y: alignment::Vertical::Center,
        wrapping: adv_text::Wrapping::None,
    };

    let mut x = center.x - total_w * 0.5;
    for (ch, w) in widths {
        if ch != ' ' {
            let mut buf = [0u8; 4];
            let s = ch.encode_utf8(&mut buf);
            draw_text_aligned(
                renderer,
                s,
                Point::new(x + w * 0.5, center.y),
                w * 2.5,
                spec,
                clip_bounds,
            );
        }
        x += w;
    }
}

// ============================================================================
// BentoShellWidget (20x14 Micro-Dot Backdrop + RedrawRequested + Keys)
// ============================================================================

struct BentoShellWidget<'a> {
    content: Element<'a, Message>,
    pal: Palette,
    needs_animation: bool,
    modal_open: bool,
}

impl Widget<Message, Theme, iced::Renderer> for BentoShellWidget<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let max = limits.max();
        let child = self.content.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            &layout::Limits::new(max, max),
        );
        layout::Node::with_children(max, vec![child])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        if let Some(child_layout) = layout.children().next() {
            self.content.as_widget_mut().operate(
                &mut tree.children[0],
                child_layout,
                renderer,
                operation,
            );
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if let Some(child_layout) = layout.children().next() {
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                child_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }

        // Strict RedrawRequested discipline: settles to RedrawRequest::Wait (0% idle CPU).
        if let Event::Window(iced::window::Event::RedrawRequested(now)) = event {
            if self.needs_animation {
                shell.publish(Message::Tick(*now));
                shell.request_redraw();
            }
            return;
        }

        if shell.is_event_captured() {
            return;
        }

        if let Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event {
            if (modifiers.control() || modifiers.command())
                && matches!(key, Key::Character(c) if c.eq_ignore_ascii_case("k"))
            {
                shell.publish(Message::ToggleModal);
                shell.capture_event();
                shell.request_redraw();
                return;
            }
            if !self.modal_open {
                match key {
                    Key::Named(Named::ArrowDown) => {
                        shell.publish(Message::StepFeature(1));
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    Key::Named(Named::ArrowUp) => {
                        shell.publish(Message::StepFeature(-1));
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    _ => {}
                }
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if let Some(child_layout) = layout.children().next() {
            return self.content.as_widget().mouse_interaction(
                &tree.children[0],
                child_layout,
                cursor,
                viewport,
                renderer,
            );
        }
        mouse::Interaction::default()
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();

        // Matte background + crisp 20x14px micro-dot field
        let cols = (bounds.width / 20.0).ceil() as usize + 1;
        let rows = (bounds.height / 14.0).ceil() as usize + 1;
        let est_dots = cols * rows;
        let mut bg_mesh = MeshBuilder::with_capacity(4 + est_dots * 4, 6 + est_dots * 6);
        bg_mesh.push_rect(bounds.x, bounds.y, bounds.width, bounds.height, self.pal.bg);

        let mut y = bounds.y + 7.0;
        while y < bounds.y + bounds.height {
            let mut x = bounds.x + 10.0;
            while x < bounds.x + bounds.width {
                bg_mesh.push_rect(x - 0.75, y - 0.75, 1.5, 1.5, self.pal.dot_bg);
                x += 20.0;
            }
            y += 14.0;
        }
        if let Some(m) = bg_mesh.finish(bounds) {
            mesh::Renderer::draw_mesh(renderer, m);
        }

        if let Some(child_layout) = layout.children().next() {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                child_layout,
                cursor,
                viewport,
            );
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, iced::Renderer>> {
        let child_layout = layout.children().next()?;
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            child_layout,
            renderer,
            viewport,
            translation,
        )
    }
}

// ============================================================================
// HoverRegionWidget (Pauses Spotlight Auto-Play on Tile A Hover)
// ============================================================================

struct HoverRegionWidget<'a, F> {
    inner: Element<'a, Message>,
    hovered: bool,
    on_change: F,
}

impl<F> Widget<Message, Theme, iced::Renderer> for HoverRegionWidget<'_, F>
where
    F: Fn(bool) -> Message,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.inner)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.inner));
    }

    fn size(&self) -> Size<Length> {
        self.inner.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.inner
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.inner
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if matches!(
            event,
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft)
        ) {
            let is_over = cursor.is_over(layout.bounds());
            if is_over != self.hovered {
                shell.publish((self.on_change)(is_over));
                shell.request_redraw();
            }
        }
        self.inner.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.inner.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.inner.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }
}

// ============================================================================
// AccordionDeckWidget (Sliding Exp-Lerp Highlight + Top Accent Progress Bar)
// ============================================================================

struct AccordionDeckWidget {
    active: FeatureId,
    expand: [f32; 3],
    highlight_pos: f32,
    autoplay_progress: f32,
    show_progress: bool,
    pal: Palette,
}

impl AccordionDeckWidget {
    fn row_rects(&self, bounds: Rectangle) -> [Rectangle; 3] {
        let gap = 8.0_f32;
        let usable_h = (bounds.height - gap * 2.0).max(120.0);
        let weights = [
            1.0 + 0.85 * self.expand[0],
            1.0 + 0.85 * self.expand[1],
            1.0 + 0.85 * self.expand[2],
        ];
        let total_w: f32 = weights.iter().sum();
        let mut rects = [Rectangle::default(); 3];
        let mut y = bounds.y;
        for i in 0..3 {
            let h = usable_h * (weights[i] / total_w);
            rects[i] = Rectangle::new(Point::new(bounds.x, y), Size::new(bounds.width, h));
            y += h + gap;
        }
        rects
    }
}

impl Widget<Message, Theme, iced::Renderer> for AccordionDeckWidget {
    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let rects = self.row_rects(bounds);

        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(pos) = cursor.position() {
                    for (i, r) in rects.iter().enumerate() {
                        if r.contains(pos) {
                            let f = FeatureId::from_idx(i);
                            if f != self.active {
                                shell.publish(Message::SelectFeature(f));
                                shell.request_redraw();
                            }
                            break;
                        }
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position() {
                    for (i, r) in rects.iter().enumerate() {
                        if r.contains(pos) {
                            shell.publish(Message::SelectFeature(FeatureId::from_idx(i)));
                            shell.capture_event();
                            shell.request_redraw();
                            break;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let rects = self.row_rects(bounds);

        // Interpolate sliding highlight rect smoothly across adjacent rows
        let p = self.highlight_pos.clamp(0.0, 2.0);
        let idx0 = (p.floor() as usize).min(2);
        let idx1 = (idx0 + 1).min(2);
        let frac = p - (idx0 as f32);
        let r0 = rects[idx0];
        let r1 = rects[idx1];
        let hl_rect = Rectangle::new(
            Point::new(bounds.x, lerp_f32(r0.y, r1.y, frac)),
            Size::new(bounds.width, lerp_f32(r0.height, r1.height, frac)),
        );

        let accent = self.active.accent();
        let mut mesh = MeshBuilder::with_capacity(512, 1024);

        // Sliding highlight panel
        mesh.fill_rounded_rect(hl_rect, 12.0, self.pal.inner_bg);
        mesh.stroke_rounded_rect(
            hl_rect,
            12.0,
            1.0,
            lerp_color(self.pal.inner_border, accent, 0.28),
        );

        // Thin top accent progress bar when auto-playing
        if self.show_progress && self.autoplay_progress > 0.002 {
            let pad_x = 14.0_f32;
            let bar_w = (hl_rect.width - pad_x * 2.0).max(0.0) * self.autoplay_progress;
            let bar_rect = Rectangle::new(
                Point::new(hl_rect.x + pad_x, hl_rect.y + 1.5),
                Size::new(bar_w, 2.2),
            );
            mesh.fill_rounded_rect(bar_rect, 1.1, accent);
        }

        // Subtle accent indicator dot on each row (smoothly glides with title)
        for f in FeatureId::ALL {
            let r = rects[f.idx()];
            let exp = self.expand[f.idx()];
            let title_y = lerp_f32(r.y + r.height * 0.5, r.y + 26.0, exp);
            let dot_col = lerp_color(self.pal.text_muted, f.accent(), exp);
            mesh.fill_disc(r.x + 18.0, title_y, 3.2 + 0.8 * exp, dot_col, 0.9, 12);
        }

        if let Some(m) = mesh.finish(bounds) {
            mesh::Renderer::draw_mesh(renderer, m);
        }

        let sans_semi = font_with_weight(iced::font::Weight::Semibold);
        let sans_med = font_with_weight(iced::font::Weight::Medium);
        let sans_reg = font_with_weight(iced::font::Weight::Normal);

        for f in FeatureId::ALL {
            let r = rects[f.idx()];
            let exp = self.expand[f.idx()];
            let title_y = lerp_f32(r.y + r.height * 0.5, r.y + 26.0, exp);
            let title_col = lerp_color(self.pal.text_secondary, self.pal.text_primary, exp);
            let tag_col = lerp_color(self.pal.text_muted, f.accent(), exp * 0.85);

            draw_text_aligned(
                renderer,
                f.title(),
                Point::new(r.x + 32.0, title_y),
                r.width - 110.0,
                TextSpec {
                    size: 14.0,
                    font: sans_semi,
                    color: title_col,
                    align_x: adv_text::Alignment::Left,
                    align_y: alignment::Vertical::Center,
                    wrapping: adv_text::Wrapping::None,
                },
                r,
            );

            draw_text_aligned(
                renderer,
                f.tag(),
                Point::new(r.x + r.width - 14.0, title_y),
                84.0,
                TextSpec {
                    size: 10.5,
                    font: sans_med,
                    color: tag_col,
                    align_x: adv_text::Alignment::Right,
                    align_y: alignment::Vertical::Center,
                    wrapping: adv_text::Wrapping::None,
                },
                r,
            );

            // Smoothly reveal description inside expanded row
            if exp > 0.14 && r.height > 64.0 {
                let desc_alpha = ((exp - 0.14) / 0.86).clamp(0.0, 1.0);
                draw_text_aligned(
                    renderer,
                    f.description(),
                    Point::new(r.x + 32.0, title_y + 18.0),
                    (r.width - 48.0).max(60.0),
                    TextSpec {
                        size: 12.0,
                        font: sans_reg,
                        color: with_alpha(self.pal.text_secondary, desc_alpha),
                        align_x: adv_text::Alignment::Left,
                        align_y: alignment::Vertical::Top,
                        wrapping: adv_text::Wrapping::Word,
                    },
                    r,
                );
            }
        }
    }
}

// ============================================================================
// TiltStageWidget (Flat Pointer Tracking -> 3D Tilt + Click Ripples)
// ============================================================================

struct TiltStageWidget<'a> {
    inner: Element<'a, Message>,
}

impl Widget<Message, Theme, iced::Renderer> for TiltStageWidget<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.inner)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.inner));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.inner
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(pos) = cursor.position() {
                    if bounds.contains(pos) {
                        let nx = (((pos.x - bounds.x) / bounds.width.max(1.0)) * 2.0 - 1.0)
                            .clamp(-1.0, 1.0);
                        let ny = (((pos.y - bounds.y) / bounds.height.max(1.0)) * 2.0 - 1.0)
                            .clamp(-1.0, 1.0);
                        shell.publish(Message::SetCardPointer(Some((nx, ny))));
                        shell.request_redraw();
                    } else {
                        shell.publish(Message::SetCardPointer(None));
                    }
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                shell.publish(Message::SetCardPointer(None));
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position() {
                    if bounds.contains(pos) {
                        let nx = (((pos.x - bounds.x) / bounds.width.max(1.0)) * 2.0 - 1.0)
                            .clamp(-1.0, 1.0);
                        let ny = (((pos.y - bounds.y) / bounds.height.max(1.0)) * 2.0 - 1.0)
                            .clamp(-1.0, 1.0);
                        shell.publish(Message::TriggerCardRipple(nx, ny));
                        shell.capture_event();
                        shell.request_redraw();
                    }
                }
            }
            _ => {}
        }

        self.inner.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.inner.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }
}

// ============================================================================
// DotMatrixWidget (Mulberry32 Edge Clusters + Clear-Zone + Repel + Ripples)
// ============================================================================

struct DotMatrixWidget {
    seed: u32,
    accent: Color,
    dot_base: Color,
    pointer: Option<(f32, f32)>,
    ripples: Vec<Ripple>,
    reveal: f32,
}

impl Widget<Message, Theme, iced::Renderer> for DotMatrixWidget {
    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.width < 10.0 || bounds.height < 10.0 {
            return;
        }

        let pitch = 13.0_f32;
        let cols = ((bounds.width - 16.0) / pitch).floor().max(1.0) as usize;
        let rows = ((bounds.height - 16.0) / pitch).floor().max(1.0) as usize;
        let start_x = bounds.x + (bounds.width - (cols.saturating_sub(1) as f32) * pitch) * 0.5;
        let start_y = bounds.y + (bounds.height - (rows.saturating_sub(1) as f32) * pitch) * 0.5;
        let cx = bounds.x + bounds.width * 0.5;
        let cy = bounds.y + bounds.height * 0.5;

        let ptr_pos = self.pointer.map(|(nx, ny)| {
            (
                cx + nx * bounds.width * 0.5,
                cy + ny * bounds.height * 0.5,
            )
        });

        let mut rng = self.seed;
        let mut mesh = MeshBuilder::with_capacity(6144, 14336);

        // Subtle radial ambient glow in top-right / bottom-left corners
        mesh.fill_disc(
            bounds.x + bounds.width * 0.85,
            bounds.y + bounds.height * 0.16,
            bounds.width * 0.42,
            with_alpha(self.accent, 0.08 * self.reveal),
            bounds.width * 0.35,
            24,
        );

        for row in 0..rows {
            for col in 0..cols {
                let r1 = mulberry32(&mut rng);
                let r2 = mulberry32(&mut rng);

                let gx = start_x + (col as f32) * pitch;
                let gy = start_y + (row as f32) * pitch;

                // Normalized signed distance from center for clear-zone mask around micro-card
                let dx_c = (gx - cx).abs();
                let dy_c = (gy - cy).abs();
                // Micro-card footprint is ~214x126; leave generous smooth breathing halo
                let clear_x = (dx_c / 118.0).min(1.5);
                let clear_y = (dy_c / 78.0).min(1.5);
                let box_d = clear_x.max(clear_y);
                let clear_mask = ((box_d - 0.88) / 0.32).clamp(0.0, 1.0);
                if clear_mask <= 0.02 {
                    continue;
                }

                // Edge-weighted deterministic cluster density
                let edge_x = (dx_c / (bounds.width * 0.5)).clamp(0.0, 1.0);
                let edge_y = (dy_c / (bounds.height * 0.5)).clamp(0.0, 1.0);
                let edge_bias = (edge_x.hypot(edge_y) * 0.82).clamp(0.15, 1.0);
                if r1 > (0.34 + 0.62 * edge_bias) {
                    continue;
                }

                let mut px = gx;
                let mut py = gy;
                let mut glow = 0.0_f32;
                let mut radius = 1.35 + r2 * 0.95;

                // Smooth cursor repulsion + localized accent illumination
                if let Some((mx, my)) = ptr_pos {
                    let rx = px - mx;
                    let ry = py - my;
                    let dist = rx.hypot(ry);
                    let repel_r = 78.0_f32;
                    if dist < repel_r && dist > 0.01 {
                        let k = 1.0 - (dist / repel_r);
                        let push = k * k * 14.0;
                        px += (rx / dist) * push;
                        py += (ry / dist) * push;
                        glow = glow.max(k * 0.95);
                        radius += k * 0.65;
                    }
                }

                // Expanding click ripples
                for rip in &self.ripples {
                    let t = (rip.age / RIPPLE_DURATION_SECS).clamp(0.0, 1.0);
                    let rx0 = cx + rip.nx * bounds.width * 0.5;
                    let ry0 = cy + rip.ny * bounds.height * 0.5;
                    let dx = px - rx0;
                    let dy = py - ry0;
                    let dist = dx.hypot(dy);
                    let wave_r = t * 260.0;
                    let band = (dist - wave_r).abs();
                    if band < 34.0 && dist > 0.01 {
                        let wave = (1.0 - band / 34.0) * (1.0 - t);
                        px += (dx / dist) * wave * 12.0;
                        py += (dy / dist) * wave * 12.0;
                        glow = glow.max(wave * 1.15);
                        radius += wave * 0.85;
                    }
                }

                let is_accent_cluster = r2 > 0.68;
                let base_col = if is_accent_cluster {
                    with_alpha(self.accent, 0.34 + 0.32 * edge_bias)
                } else {
                    with_alpha(self.dot_base, 0.65 + 0.35 * edge_bias)
                };
                let final_col = with_alpha(
                    lerp_color(base_col, with_alpha(self.accent, 0.95), glow.clamp(0.0, 1.0)),
                    clear_mask * (0.4 + 0.6 * self.reveal),
                );
                mesh.fill_disc(px, py, radius, final_col, 0.85, 8);
            }
        }

        if let Some(m) = mesh.finish(bounds) {
            mesh::Renderer::draw_mesh(renderer, m);
        }
    }
}

// ============================================================================
// SparklineWidget (30-Day Catmull-Rom Curve + Gradient Fill + Live Scrubber)
// ============================================================================

struct SparklineWidget {
    scrub_day: Option<usize>,
    scrub_x: f32,
    scrub_alpha: f32,
    pal: Palette,
}

impl SparklineWidget {
    fn chart_rect(bounds: Rectangle) -> Rectangle {
        Rectangle::new(
            Point::new(bounds.x + 4.0, bounds.y + 18.0),
            Size::new((bounds.width - 42.0).max(60.0), (bounds.height - 38.0).max(40.0)),
        )
    }

    fn sample_y(chart: Rectangle, ms: f32) -> f32 {
        let min_ms = 0.64_f32;
        let max_ms = 1.28_f32;
        let norm = ((ms - min_ms) / (max_ms - min_ms)).clamp(0.0, 1.0);
        // Faster (lower ms) rises higher visually for intuitive velocity feel
        chart.y + chart.height * (0.12 + 0.82 * norm)
    }

    fn day_point(chart: Rectangle, day_f: f32) -> (f32, f32) {
        let max_idx = (SPARKLINE_DAYS.len() - 1) as f32;
        let clamped = day_f.clamp(0.0, max_idx);
        let i0 = (clamped.floor() as usize).min(SPARKLINE_DAYS.len() - 1);
        let i1 = (i0 + 1).min(SPARKLINE_DAYS.len() - 1);
        let frac = clamped - (i0 as f32);
        let ms = lerp_f32(SPARKLINE_DAYS[i0].1, SPARKLINE_DAYS[i1].1, frac);
        let x = chart.x + (clamped / max_idx) * chart.width;
        let y = Self::sample_y(chart, ms);
        (x, y)
    }
}

impl Widget<Message, Theme, iced::Renderer> for SparklineWidget {
    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let chart = Self::chart_rect(bounds);
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(pos) = cursor.position() {
                    if bounds.contains(pos) {
                        let t = ((pos.x - chart.x) / chart.width.max(1.0)).clamp(0.0, 1.0);
                        let day = (t * ((SPARKLINE_DAYS.len() - 1) as f32)).round() as usize;
                        if self.scrub_day != Some(day) {
                            shell.publish(Message::SetScrubDay(Some(day)));
                            shell.request_redraw();
                        }
                    } else if self.scrub_day.is_some() {
                        shell.publish(Message::SetScrubDay(None));
                        shell.request_redraw();
                    }
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) if self.scrub_day.is_some() => {
                shell.publish(Message::SetScrubDay(None));
                shell.request_redraw();
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let chart = Self::chart_rect(bounds);
        let max_idx = (SPARKLINE_DAYS.len() - 1) as f32;

        // Build smooth Catmull-Rom curve points
        let raw_pts: Vec<(f32, f32)> = SPARKLINE_DAYS
            .iter()
            .enumerate()
            .map(|(i, d)| {
                (
                    chart.x + (i as f32 / max_idx) * chart.width,
                    Self::sample_y(chart, d.1),
                )
            })
            .collect();

        let sub_steps = 4_usize;
        let mut smooth_pts: Vec<(f32, f32)> = Vec::with_capacity(raw_pts.len() * sub_steps);
        for i in 0..(raw_pts.len() - 1) {
            let p0 = raw_pts[i.saturating_sub(1)];
            let p1 = raw_pts[i];
            let p2 = raw_pts[i + 1];
            let p3 = raw_pts[(i + 2).min(raw_pts.len() - 1)];
            for s in 0..sub_steps {
                let t = s as f32 / sub_steps as f32;
                let t2 = t * t;
                let t3 = t2 * t;
                let x = 0.5
                    * ((2.0 * p1.0)
                        + (-p0.0 + p2.0) * t
                        + (2.0 * p0.0 - 5.0 * p1.0 + 4.0 * p2.0 - p3.0) * t2
                        + (-p0.0 + 3.0 * p1.0 - 3.0 * p2.0 + p3.0) * t3);
                let y = 0.5
                    * ((2.0 * p1.1)
                        + (-p0.1 + p2.1) * t
                        + (2.0 * p0.1 - 5.0 * p1.1 + 4.0 * p2.1 - p3.1) * t2
                        + (-p0.1 + 3.0 * p1.1 - 3.0 * p2.1 + p3.1) * t3);
                smooth_pts.push((x, y));
            }
        }
        smooth_pts.push(*raw_pts.last().expect("non-empty sparkline"));

        let mut mesh = MeshBuilder::with_capacity(2048, 4096);

        // Reference horizontal hairlines (0.75ms, 1.00ms, 1.25ms)
        let ref_vals = [(0.75_f32, "0.75"), (1.00_f32, "1.00"), (1.25_f32, "1.25")];
        for &(val, _) in &ref_vals {
            let ry = Self::sample_y(chart, val);
            mesh.push_rect(chart.x, ry, chart.width, 1.0, with_alpha(self.pal.hairline, 0.9));
        }

        // Smooth vertical gradient fill under sparkline curve
        let baseline_y = chart.y + chart.height;
        mesh.fill_area_under_curve(
            &smooth_pts,
            baseline_y,
            with_alpha(ACCENT_SKY, 0.22),
            with_alpha(ACCENT_SKY, 0.0),
        );

        // Crisp smooth sparkline stroke
        mesh.stroke_polyline(&smooth_pts, 2.2, ACCENT_SKY);

        // Subtle resting endpoint glow when not scrubbing
        let end_pt = *raw_pts.last().expect("non-empty sparkline");
        let rest_alpha = 1.0 - self.scrub_alpha;
        if rest_alpha > 0.02 {
            mesh.fill_disc(
                end_pt.0,
                end_pt.1,
                7.5,
                with_alpha(ACCENT_SKY, 0.20 * rest_alpha),
                3.0,
                16,
            );
            mesh.fill_disc(
                end_pt.0,
                end_pt.1,
                3.2,
                with_alpha(ACCENT_SKY, rest_alpha),
                0.8,
                14,
            );
        }

        // Live scrub vertical crosshair + glowing dot + floating readout pill
        let mut pill_info: Option<(Rectangle, String)> = None;
        if self.scrub_alpha > 0.02 {
            let (sx, sy) = Self::day_point(chart, self.scrub_x);
            mesh.push_rect(
                sx - 0.5,
                chart.y,
                1.0,
                chart.height,
                with_alpha(self.pal.text_muted, 0.55 * self.scrub_alpha),
            );
            mesh.fill_disc(
                sx,
                sy,
                11.0,
                with_alpha(ACCENT_SKY, 0.24 * self.scrub_alpha),
                4.0,
                18,
            );
            mesh.fill_disc(
                sx,
                sy,
                4.2,
                with_alpha(self.pal.tile_bg, self.scrub_alpha),
                0.8,
                14,
            );
            mesh.fill_disc(
                sx,
                sy,
                3.0,
                with_alpha(ACCENT_AMBER, self.scrub_alpha),
                0.8,
                14,
            );

            let idx = (self.scrub_x.round() as usize).min(SPARKLINE_DAYS.len() - 1);
            let (date_str, ms, _, _) = SPARKLINE_DAYS[idx];
            let label = format!("{date_str} · {ms:.2} ms");
            let pill_w = 114.0_f32;
            let pill_h = 22.0_f32;
            let pill_x = (sx - pill_w * 0.5).clamp(chart.x, chart.x + chart.width - pill_w);
            let pill_y = (sy - 34.0).max(bounds.y + 1.0);
            let pill_rect = Rectangle::new(Point::new(pill_x, pill_y), Size::new(pill_w, pill_h));
            mesh.fill_rounded_rect(
                pill_rect,
                11.0,
                with_alpha(self.pal.pill_active, 0.96 * self.scrub_alpha),
            );
            pill_info = Some((pill_rect, label));
        }

        if let Some(m) = mesh.finish(bounds) {
            mesh::Renderer::draw_mesh(renderer, m);
        }

        let sans_med = font_with_weight(iced::font::Weight::Medium);
        let sans_semi = font_with_weight(iced::font::Weight::Semibold);

        // Right-aligned reference axis labels
        for &(val, label) in &ref_vals {
            let ry = Self::sample_y(chart, val);
            draw_tabular_centered(
                renderer,
                label,
                Point::new(bounds.x + bounds.width - 17.0, ry),
                10.0,
                sans_med,
                self.pal.text_muted,
                bounds,
            );
        }

        // Bottom X axis dates
        let axis_y = bounds.y + bounds.height - 9.0;
        for &(idx, align) in &[
            (0usize, adv_text::Alignment::Left),
            (14usize, adv_text::Alignment::Center),
            (29usize, adv_text::Alignment::Right),
        ] {
            let ax = chart.x + (idx as f32 / max_idx) * chart.width;
            draw_text_aligned(
                renderer,
                SPARKLINE_DAYS[idx].0,
                Point::new(ax, axis_y),
                70.0,
                TextSpec {
                    size: 10.0,
                    font: sans_med,
                    color: self.pal.text_muted,
                    align_x: align,
                    align_y: alignment::Vertical::Center,
                    wrapping: adv_text::Wrapping::None,
                },
                bounds,
            );
        }

        // Floating scrub pill text
        if let Some((pill_rect, label)) = pill_info {
            draw_text_aligned(
                renderer,
                &label,
                Point::new(
                    pill_rect.x + pill_rect.width * 0.5,
                    pill_rect.y + pill_rect.height * 0.5,
                ),
                pill_rect.width,
                TextSpec {
                    size: 10.5,
                    font: sans_semi,
                    color: with_alpha(self.pal.pill_active_text, self.scrub_alpha),
                    align_x: adv_text::Alignment::Center,
                    align_y: alignment::Vertical::Center,
                    wrapping: adv_text::Wrapping::None,
                },
                bounds,
            );
        }
    }
}

// ============================================================================
// SegmentedPillWidget (Tactile Spring-Sliding Active Pill Tabs)
// ============================================================================

struct SegmentedPillWidget<F> {
    labels: &'static [&'static str],
    active_idx: usize,
    pill_pos: f32,
    pal: Palette,
    on_select: F,
}

impl<F> Widget<Message, Theme, iced::Renderer> for SegmentedPillWidget<F>
where
    F: Fn(usize) -> Message,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        if let Event::Mouse(
            mouse::Event::CursorMoved { .. } | mouse::Event::WheelScrolled { .. },
        ) = event
        {
            shell.capture_event();
            return;
        }

        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            let bounds = layout.bounds();
            if let Some(pos) = cursor.position() {
                if bounds.contains(pos) && !self.labels.is_empty() {
                    let frac = ((pos.x - bounds.x) / bounds.width.max(1.0)).clamp(0.0, 0.9999);
                    let idx = (frac * self.labels.len() as f32) as usize;
                    if idx != self.active_idx {
                        shell.publish((self.on_select)(idx));
                    }
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let count = self.labels.len().max(1);
        let pad = 3.0_f32;
        let inner_w = (bounds.width - pad * 2.0).max(1.0);
        let seg_w = inner_w / (count as f32);
        let inner_h = (bounds.height - pad * 2.0).max(1.0);

        let mut mesh = MeshBuilder::with_capacity(256, 512);
        mesh.fill_rounded_rect(bounds, bounds.height * 0.5, self.pal.pill_shell);
        mesh.stroke_rounded_rect(bounds, bounds.height * 0.5, 1.0, self.pal.hairline);

        let pill_x = bounds.x + pad + self.pill_pos.clamp(0.0, (count - 1) as f32) * seg_w;
        let active_rect = Rectangle::new(Point::new(pill_x, bounds.y + pad), Size::new(seg_w, inner_h));
        mesh.fill_rounded_rect(active_rect, inner_h * 0.5, self.pal.pill_active);

        if let Some(m) = mesh.finish(bounds) {
            mesh::Renderer::draw_mesh(renderer, m);
        }

        let sans_semi = font_with_weight(iced::font::Weight::Semibold);
        let sans_med = font_with_weight(iced::font::Weight::Medium);
        for (i, label) in self.labels.iter().enumerate() {
            let dist = (self.pill_pos - i as f32).abs().clamp(0.0, 1.0);
            let w = (1.0 - dist * 1.4).clamp(0.0, 1.0);
            let col = lerp_color(self.pal.text_secondary, self.pal.pill_active_text, w);
            let cx = bounds.x + pad + (i as f32 + 0.5) * seg_w;
            let cy = bounds.y + bounds.height * 0.5;
            draw_text_aligned(
                renderer,
                label,
                Point::new(cx, cy),
                seg_w,
                TextSpec {
                    size: 11.0,
                    font: if w > 0.5 { sans_semi } else { sans_med },
                    color: col,
                    align_x: adv_text::Alignment::Center,
                    align_y: alignment::Vertical::Center,
                    wrapping: adv_text::Wrapping::None,
                },
                bounds,
            );
        }
    }
}

// ============================================================================
// ProportionalBarWidget (Spring-Animated 5-Segment Studio Pill Bar)
// ============================================================================

struct ProportionalBarWidget {
    shares: [f32; 5],
    colors: [Color; 5],
    hovered: Option<usize>,
}

impl ProportionalBarWidget {
    fn segment_rects(&self, bounds: Rectangle) -> [Rectangle; 5] {
        let gap = 4.0_f32;
        let total_gap = gap * 4.0;
        let usable_w = (bounds.width - total_gap).max(20.0);
        let sum: f32 = self.shares.iter().sum::<f32>().max(0.001);
        let mut rects = [Rectangle::default(); 5];
        let mut x = bounds.x;
        for (i, slot) in rects.iter_mut().enumerate() {
            let w = (usable_w * (self.shares[i] / sum)).max(6.0);
            let h = if self.hovered == Some(i) {
                bounds.height
            } else {
                (bounds.height - 4.0).max(8.0)
            };
            let y = bounds.y + (bounds.height - h) * 0.5;
            *slot = Rectangle::new(Point::new(x, y), Size::new(w, h));
            x += w + gap;
        }
        rects
    }
}

impl Widget<Message, Theme, iced::Renderer> for ProportionalBarWidget {
    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        if matches!(
            event,
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft)
        ) {
            let bounds = layout.bounds();
            let next = cursor.position().and_then(|pos| {
                if !bounds.contains(pos) {
                    return None;
                }
                let rects = self.segment_rects(bounds);
                rects
                    .iter()
                    .enumerate()
                    .find(|(_, r)| pos.x >= r.x && pos.x <= r.x + r.width)
                    .map(|(i, _)| i)
            });
            if next != self.hovered {
                shell.publish(Message::SetHoveredSegment(next));
                shell.request_redraw();
            }
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let rects = self.segment_rects(bounds);
        let mut mesh = MeshBuilder::with_capacity(512, 1024);
        for (i, r) in rects.iter().enumerate() {
            let alpha = match self.hovered {
                Some(h) if h != i => 0.42,
                _ => 1.0,
            };
            mesh.fill_rounded_rect(*r, 6.0, with_alpha(self.colors[i], alpha));
        }
        if let Some(m) = mesh.finish(bounds) {
            mesh::Renderer::draw_mesh(renderer, m);
        }
    }
}

// ============================================================================
// MonthlyBarsWidget (12 Tactile Spring-Morphing Rounded Vertical Bars)
// ============================================================================

struct MonthlyBarsWidget {
    heights: [f32; 12],
    max_val: f32,
    peak_idx: usize,
    hovered: Option<usize>,
    hover_accent: Color,
    pal: Palette,
}

impl MonthlyBarsWidget {
    fn bar_columns(&self, bounds: Rectangle) -> [(f32, f32); 12] {
        let gap = 7.0_f32;
        let col_w = ((bounds.width - gap * 11.0) / 12.0).max(6.0);
        let mut out = [(0.0, col_w); 12];
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = (bounds.x + (i as f32) * (col_w + gap), col_w);
        }
        out
    }
}

impl Widget<Message, Theme, iced::Renderer> for MonthlyBarsWidget {
    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        if matches!(
            event,
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft)
        ) {
            let bounds = layout.bounds();
            let next = cursor.position().and_then(|pos| {
                if !bounds.contains(pos) {
                    return None;
                }
                let cols = self.bar_columns(bounds);
                cols.iter()
                    .enumerate()
                    .find(|(_, &(x, w))| pos.x >= x - 3.5 && pos.x <= x + w + 3.5)
                    .map(|(i, _)| i)
            });
            if next != self.hovered {
                shell.publish(Message::SetHoveredBar(next));
                shell.request_redraw();
            }
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let top_pad = 22.0_f32;
        let label_h = 18.0_f32;
        let chart_h = (bounds.height - top_pad - label_h).max(24.0);
        let baseline_y = bounds.y + top_pad + chart_h;
        let cols = self.bar_columns(bounds);

        let mut mesh = MeshBuilder::with_capacity(1024, 2048);

        // Subtle baseline hairline
        mesh.push_rect(
            bounds.x,
            baseline_y,
            bounds.width,
            1.0,
            with_alpha(self.pal.hairline, 0.8),
        );

        let mut hovered_top: Option<(f32, f32, u32)> = None;
        for (i, &(x, w)) in cols.iter().enumerate() {
            let norm = (self.heights[i] / self.max_val).clamp(0.06, 1.0);
            let h = (chart_h * norm).max(8.0);
            let y = baseline_y - h;
            let bar_rect = Rectangle::new(Point::new(x, y), Size::new(w, h));

            let is_hov = self.hovered == Some(i);
            let is_peak = i == self.peak_idx;
            let col = if is_hov {
                self.hover_accent
            } else if is_peak {
                match self.hovered {
                    Some(_) => with_alpha(self.pal.bar_peak, 0.55),
                    None => self.pal.bar_peak,
                }
            } else {
                match self.hovered {
                    Some(_) => with_alpha(self.pal.bar_idle, 0.65),
                    None => self.pal.bar_idle,
                }
            };

            mesh.fill_rounded_rect(bar_rect, (w * 0.34).min(6.0), col);
            if is_hov {
                hovered_top = Some((x + w * 0.5, y - 10.0, self.heights[i].round() as u32));
            }
        }

        if let Some(m) = mesh.finish(bounds) {
            mesh::Renderer::draw_mesh(renderer, m);
        }

        let sans_med = font_with_weight(iced::font::Weight::Medium);
        let sans_semi = font_with_weight(iced::font::Weight::Semibold);
        let label_y = bounds.y + bounds.height - 8.0;
        for (i, &(x, w)) in cols.iter().enumerate() {
            let is_hov = self.hovered == Some(i);
            let col = if is_hov {
                self.pal.text_primary
            } else {
                self.pal.text_muted
            };
            draw_text_aligned(
                renderer,
                MONTH_INITIAL[i],
                Point::new(x + w * 0.5, label_y),
                w + 8.0,
                TextSpec {
                    size: 10.0,
                    font: if is_hov { sans_semi } else { sans_med },
                    color: col,
                    align_x: adv_text::Alignment::Center,
                    align_y: alignment::Vertical::Center,
                    wrapping: adv_text::Wrapping::None,
                },
                bounds,
            );
        }

        if let Some((cx, cy, val)) = hovered_top {
            draw_tabular_centered(
                renderer,
                &format_commas(val),
                Point::new(cx.clamp(bounds.x + 18.0, bounds.x + bounds.width - 18.0), cy),
                11.0,
                sans_semi,
                self.hover_accent,
                bounds,
            );
        }
    }
}

// ============================================================================
// ArcDialWidget (Matte Hardware Circular Arc Gauge + Click to Cycle)
// ============================================================================

struct ArcDialWidget {
    fraction: f32,
    value_text: String,
    unit: &'static str,
    caption: &'static str,
    accent: Color,
    active_dot: usize,
    hover_t: f32,
    pal: Palette,
}

impl Widget<Message, Theme, iced::Renderer> for ArcDialWidget {
    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(limits.max())
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                shell.publish(Message::SetDialHover(cursor.is_over(bounds)));
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                shell.publish(Message::SetDialHover(false));
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if cursor.is_over(bounds) =>
            {
                shell.publish(Message::CycleDialMetric);
                shell.capture_event();
                shell.request_redraw();
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let cx = bounds.x + bounds.width * 0.5;
        let cy = bounds.y + bounds.height * 0.44;
        let center = Point::new(cx, cy);
        let radius = (bounds.width.min(bounds.height) * 0.37).clamp(44.0, 68.0);

        // 250-degree open hardware sweep (145 deg -> 395 deg)
        let start_rad = 145.0_f32.to_radians();
        let sweep_rad = 250.0_f32.to_radians();
        let end_rad = start_rad + sweep_rad;
        let active_end = start_rad + sweep_rad * self.fraction.clamp(0.03, 1.0);

        let mut mesh = MeshBuilder::with_capacity(1536, 3072);

        // Subtle recessed matte hardware disc inside dial
        mesh.fill_disc(
            cx,
            cy,
            radius - 11.0,
            lerp_color(self.pal.inner_bg, self.pal.tile_bg, 0.25 - 0.12 * self.hover_t),
            1.2,
            36,
        );

        // Precision hardware tick marks around outer perimeter
        let tick_count = 25_usize;
        for i in 0..tick_count {
            let t = i as f32 / (tick_count - 1) as f32;
            let a = lerp_f32(start_rad, end_rad, t);
            let (sa, ca) = a.sin_cos();
            let major = i.is_multiple_of(6);
            let r_in = radius + 9.0;
            let r_out = radius + if major { 14.5 } else { 12.0 };
            let lit = t <= self.fraction;
            let tick_col = if lit {
                with_alpha(self.accent, if major { 0.85 } else { 0.45 })
            } else {
                with_alpha(self.pal.text_muted, if major { 0.45 } else { 0.24 })
            };
            mesh.push_line_segment(
                (cx + r_in * ca, cy + r_in * sa),
                (cx + r_out * ca, cy + r_out * sa),
                if major { 1.4 } else { 1.0 },
                tick_col,
            );
        }

        // Recessed background track arc
        mesh.stroke_arc(center, radius, (start_rad, end_rad), 8.5, self.pal.track_bg);

        // Active sweeping hardware arc
        mesh.stroke_arc(center, radius, (start_rad, active_end), 8.5, self.accent);

        // Luminous tip halo + crisp core bead
        let (ts, tc) = active_end.sin_cos();
        let tip_x = cx + radius * tc;
        let tip_y = cy + radius * ts;
        mesh.fill_disc(
            tip_x,
            tip_y,
            8.5 + 1.5 * self.hover_t,
            with_alpha(self.accent, 0.28),
            3.5,
            16,
        );
        mesh.fill_disc(tip_x, tip_y, 3.0, self.pal.tile_bg, 0.7, 12);

        // 3 cycle indicator dots underneath dial
        let dots_y = bounds.y + bounds.height - 9.0;
        for i in 0..3 {
            let dx = cx + ((i as f32) - 1.0) * 11.0;
            let active = i == self.active_dot;
            let col = if active {
                self.accent
            } else {
                with_alpha(self.pal.text_muted, 0.35)
            };
            mesh.fill_disc(dx, dots_y, if active { 3.2 } else { 2.3 }, col, 0.8, 10);
        }

        if let Some(m) = mesh.finish(bounds) {
            mesh::Renderer::draw_mesh(renderer, m);
        }

        let sans_semi = font_with_weight(iced::font::Weight::Semibold);
        let sans_med = font_with_weight(iced::font::Weight::Medium);

        // Centered rolling tabular-nums readout
        draw_tabular_centered(
            renderer,
            &self.value_text,
            Point::new(cx, cy - 6.0),
            24.0,
            sans_semi,
            self.pal.text_primary,
            bounds,
        );
        draw_text_aligned(
            renderer,
            self.unit,
            Point::new(cx, cy + 16.0),
            120.0,
            TextSpec {
                size: 11.0,
                font: sans_semi,
                color: self.accent,
                align_x: adv_text::Alignment::Center,
                align_y: alignment::Vertical::Center,
                wrapping: adv_text::Wrapping::None,
            },
            bounds,
        );
        draw_text_aligned(
            renderer,
            self.caption,
            Point::new(cx, dots_y - 16.0),
            bounds.width,
            TextSpec {
                size: 10.5,
                font: sans_med,
                color: self.pal.text_muted,
                align_x: adv_text::Alignment::Center,
                align_y: alignment::Vertical::Center,
                wrapping: adv_text::Wrapping::None,
            },
            bounds,
        );
    }
}

// ============================================================================
// ModalHost & ModalOverlay (Real Iced Overlay Inside `iss::backdrop_host`)
// ============================================================================

struct ModalHost<'a, M, Theme, Renderer> {
    base: Element<'a, M, Theme, Renderer>,
    modal: Option<Element<'a, M, Theme, Renderer>>,
    on_backdrop_click: M,
}

impl<'a, M, Theme, Renderer> ModalHost<'a, M, Theme, Renderer> {
    fn new(
        base: Element<'a, M, Theme, Renderer>,
        modal: Option<Element<'a, M, Theme, Renderer>>,
        on_backdrop_click: M,
    ) -> Self {
        Self {
            base,
            modal,
            on_backdrop_click,
        }
    }
}

impl<'a, M, Theme, Renderer> Widget<M, Theme, Renderer> for ModalHost<'a, M, Theme, Renderer>
where
    M: Clone + 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }

    fn children(&self) -> Vec<Tree> {
        let mut c = vec![Tree::new(&self.base)];
        if let Some(ref m) = self.modal {
            c.push(Tree::new(m));
        }
        c
    }

    fn diff(&self, tree: &mut Tree) {
        if let Some(ref m) = self.modal {
            tree.diff_children(&[&self.base, m]);
        } else {
            tree.diff_children(std::slice::from_ref(&self.base));
        }
    }

    fn size(&self) -> Size<Length> {
        self.base.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.base
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.base
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        self.base.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.base.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.base.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        _layout: Layout<'b>,
        _renderer: &Renderer,
        _viewport: &Rectangle,
        _translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let modal = self.modal.as_mut()?;
        let modal_tree = tree.children.get_mut(1)?;
        Some(overlay::Element::new(Box::new(ModalOverlay {
            content: modal,
            tree: modal_tree,
            on_backdrop_click: self.on_backdrop_click.clone(),
        })))
    }
}

struct ModalOverlay<'a, 'b, M, Theme, Renderer> {
    content: &'b mut Element<'a, M, Theme, Renderer>,
    tree: &'b mut Tree,
    on_backdrop_click: M,
}

impl<M, Theme, Renderer> iced::advanced::Overlay<M, Theme, Renderer>
    for ModalOverlay<'_, '_, M, Theme, Renderer>
where
    M: Clone,
    Renderer: iced::advanced::Renderer,
{
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(self.tree, renderer, &layout::Limits::new(bounds, bounds))
            .move_to(Point::ORIGIN)
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let vp = layout.bounds();
        self.content
            .as_widget()
            .draw(self.tree, renderer, theme, style, layout, cursor, &vp);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
    ) {
        if let Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(Named::Escape),
            ..
        }) = event
        {
            shell.publish(self.on_backdrop_click.clone());
            shell.capture_event();
            shell.request_redraw();
            return;
        }

        let vp = layout.bounds();
        self.content.as_widget_mut().update(
            self.tree, event, layout, cursor, renderer, clipboard, shell, &vp,
        );
        if shell.is_event_captured() {
            return;
        }

        if let Event::Mouse(
            mouse::Event::CursorMoved { .. } | mouse::Event::WheelScrolled { .. },
        ) = event
        {
            shell.capture_event();
            return;
        }

        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            if let Some(pos) = cursor.position() {
                let dialog_hit = layout
                    .children()
                    .next()
                    .and_then(|s| s.children().next())
                    .map(|d| d.bounds());
                let inside_dialog = dialog_hit.is_some_and(|b| b.contains(pos));
                if !inside_dialog {
                    shell.publish(self.on_backdrop_click.clone());
                }
            }
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let vp = layout.bounds();
        self.content
            .as_widget()
            .mouse_interaction(self.tree, layout, cursor, &vp, renderer)
    }
}
