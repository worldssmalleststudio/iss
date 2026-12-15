//! Real ISS v0.3 interactive landing-page showcase demos for `iss-web-preview` (WASM + native).
//!
//! Powers all 5 real landing components across all 5 looks (`cream`, `roki`, `carbon`, `swiss`,
//! `paper`) using embedded photographic WebP backdrops, inset specular glass rims,
//! `backdrop-saturate`, smooth 60fps spring physics, `define_tokens!`, `theme!()`, `tw!()`,
//! `cn![]`, and live `iss::parse_classes`:
//! - `landing-soft-static`: Soft Static frosted glass music player with spring morphs, EQ, & seekbar
//! - `landing-notif-deck`: 3-layer frosted glass notification deck with 320ms spring shuffle & fan-out
//! - `landing-glass-pass`: Optical backdrop-blur frosted glass pass with 3D tilt, 140px glare & 0-32px drag scrubber
//! - `landing-releases-panel`: Releases frosted glass panel with 10-node DevTools X-ray hover inspector
//! - `landing-kibby-review`: Kibby live-theme review card with 1500ms Snoozed/Reviewed timers & live `tw!()` editor

use std::io::Cursor;
use std::sync::{Arc, OnceLock};

use iced::mouse::Interaction;
use iced::widget::{button, image, text, Space};
use iced::{ContentFit, Length, Rectangle, Size};
use iss::{
    box_tw, cn, col_tw, dark_scope, define_tokens, light_scope, parse_classes, row_tw, stack_tw,
    svg_tw, theme, theme_provider, tw, IssColor, IssStyle, IssTheme, SvgLineCap, SvgLineJoin,
    SvgScene, TwExt,
};

use super::widgets::{
    new_xray_collector, PointerStageWidget, ScrubberWidget, SharedXrayCollector, XrayProbe,
    XrayStage,
};
use super::{Msg, UiElement};

define_tokens! {
    /// Typed design tokens shared across all 5 landing looks and components.
    pub mod landing_tokens {
        pub CARD: IssColor = "--color-card" => IssColor::hex(0xFFFFFF);
        pub INK: IssColor = "--color-ink" => IssColor::hex(0x111622);
        pub BRAND: IssColor = "--color-brand" => IssColor::hex(0x1E78B8);
        pub ON_BRAND: IssColor = "--color-on-brand" => IssColor::hex(0xFFFFFF);
        pub SUBTLE: IssColor = "--color-subtle" => IssColor::hex(0xEDF1F6);
        pub BTN: IssColor = "--color-btn" => IssColor::hex(0x141A28);
        pub BTN_HOVER: IssColor = "--color-btn-hover" => IssColor::hex(0x242D42);
        pub BTN_INK: IssColor = "--color-btn-ink" => IssColor::hex(0xF8FAFD);
        pub STAGE_TOP: IssColor = "--color-stage-top" => IssColor::hex(0xDBE8F5);
        pub ICON_SKY: IssColor = "--color-icon-sky" => IssColor::hex(0x166096);
        pub ICON_WARM: IssColor = "--color-icon-warm" => IssColor::hex(0x8C4F0A);
    }
}

/// Bitmask flags for the 6 toggleable hero tokens on `landing-soft-static` (`data/landing.ts`).
pub const HERO_TOK_PAD: u32 = 1 << 0; // p-5
pub const HERO_TOK_RADIUS: u32 = 1 << 1; // rounded-3xl
pub const HERO_TOK_BG: u32 = 1 << 2; // bg-(--color-card)/75
pub const HERO_TOK_BLUR: u32 = 1 << 3; // backdrop-blur-xl
pub const HERO_TOK_SHADOW: u32 = 1 << 4; // shadow-xl
pub const HERO_TOK_SCALE: u32 = 1 << 5; // scale-105
pub const HERO_TOK_ALL: u32 = 0x3f;

/// Default `sandboxStart` class string for `landing-kibby-review` (`data/landing.ts`).
pub const KIBBY_SANDBOX_START: &str =
    "w-[340px] p-6 rounded-3xl bg-(--color-card)/80 backdrop-blur-xl text-(--color-ink) shadow-xl";

/// Default `heroOrder` class string for `landing-soft-static` (`data/landing.ts`).
pub const SOFT_STATIC_HERO_START: &str =
    "w-full p-5 rounded-3xl bg-(--color-card)/75 backdrop-blur-xl shadow-xl scale-105 text-(--color-ink)";

// ============================================================================
// Embedded Photographic Backdrops (5 looks, lazy OnceLock WebP decode)
// ============================================================================

const BACKDROP_WEBP_BYTES: [&[u8]; 5] = [
    include_bytes!("../../assets/backdrops/backdrop-daylight.webp"),
    include_bytes!("../../assets/backdrops/backdrop-midnight.webp"),
    include_bytes!("../../assets/backdrops/backdrop-carbon.webp"),
    include_bytes!("../../assets/backdrops/backdrop-swiss.webp"),
    include_bytes!("../../assets/backdrops/backdrop-paper.webp"),
];

static BACKDROP_HANDLES: [OnceLock<Option<image::Handle>>; 5] = [
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
];

fn decode_webp_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(bytes)).ok()?;
    let (w, h) = decoder.dimensions();
    let has_alpha = decoder.has_alpha();
    let expected = decoder.output_buffer_size()?;
    let mut raw = vec![0u8; expected];
    decoder.read_image(&mut raw).ok()?;

    let rgba = if has_alpha {
        raw
    } else {
        let px_count = (w as usize).checked_mul(h as usize)?;
        let mut out = Vec::with_capacity(px_count.checked_mul(4)?);
        for rgb in raw.chunks_exact(3) {
            out.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
        out
    };
    Some((w, h, rgba))
}

/// Lazily decodes and caches the photographic backdrop `image::Handle` for `look`.
pub fn backdrop_handle(look: LandingLook) -> Option<image::Handle> {
    let idx = (look as usize).min(4);
    BACKDROP_HANDLES[idx]
        .get_or_init(|| {
            let (w, h, rgba) = decode_webp_rgba(BACKDROP_WEBP_BYTES[idx])?;
            Some(image::Handle::from_rgba(w, h, rgba))
        })
        .clone()
}

// ============================================================================
// Lightweight 1D Spring Physics (`--ease-spring` & `--ease-out`)
// ============================================================================

#[derive(Clone, Copy, Debug)]
pub struct Spring1D {
    pub value: f32,
    pub target: f32,
    pub velocity: f32,
    pub stiffness: f32,
    pub damping: f32,
    pub rest_delta: f32,
    pub rest_speed: f32,
}

impl Spring1D {
    pub fn new(
        initial: f32,
        stiffness: f32,
        damping: f32,
        rest_delta: f32,
        rest_speed: f32,
    ) -> Self {
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
            stiffness,
            damping,
            rest_delta,
            rest_speed,
        }
    }

    /// `--ease-spring` for pixel coordinates (~320ms feel, ~10% overshoot, settles < 500ms).
    pub fn spring_px(initial: f32) -> Self {
        Self::new(initial, 380.0, 25.5, 0.1, 1.0)
    }

    /// `--ease-spring` for unit values (scale, etc.).
    pub fn spring_unit(initial: f32) -> Self {
        Self::new(initial, 380.0, 25.5, 0.0015, 0.015)
    }

    /// `--ease-out` for pixel / percent / degree coordinates (~180ms critically damped).
    pub fn ease_out_px(initial: f32) -> Self {
        Self::new(initial, 480.0, 44.0, 0.08, 0.8)
    }

    /// `--ease-out` for unit values (opacity, amplitude, etc.).
    pub fn ease_out_unit(initial: f32) -> Self {
        Self::new(initial, 480.0, 44.0, 0.002, 0.02)
    }

    pub fn snap(&mut self, v: f32) {
        self.value = v;
        self.target = v;
        self.velocity = 0.0;
    }

    pub fn set_target(&mut self, target: f32, reduced_motion: bool) {
        if reduced_motion {
            self.snap(target);
        } else {
            self.target = target;
        }
    }

    pub fn is_moving(&self) -> bool {
        (self.value - self.target).abs() > self.rest_delta
            || self.velocity.abs() > self.rest_speed
    }

    /// Semi-implicit Euler in 8ms substeps (unconditionally stable at 30-144Hz).
    pub fn step(&mut self, dt_ms: f32, reduced_motion: bool) -> bool {
        if !self.is_moving() {
            return false;
        }
        if reduced_motion {
            self.snap(self.target);
            return true;
        }
        let mut rem = (dt_ms / 1000.0).min(0.05);
        while rem > 0.0 {
            let h = rem.min(0.008);
            let accel = -self.stiffness * (self.value - self.target) - self.damping * self.velocity;
            self.velocity += accel * h;
            self.value += self.velocity * h;
            rem -= h;
        }
        if !self.is_moving() {
            self.snap(self.target);
        }
        true
    }
}

// ============================================================================
// The 5 Live Landing Looks & Optical Glass Rim Helpers
// ============================================================================

/// The 5 live landing-page themes (`data/landing.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LandingLook {
    #[default]
    Daylight = 0,
    Midnight = 1,
    Carbon = 2,
    Swiss = 3,
    Paper = 4,
}

impl LandingLook {
    pub fn from_index(idx: u32) -> Self {
        match idx % 5 {
            0 => Self::Daylight,
            1 => Self::Midnight,
            2 => Self::Carbon,
            3 => Self::Swiss,
            _ => Self::Paper,
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Midnight | Self::Carbon)
    }

    pub fn ground_color(self) -> IssColor {
        match self {
            Self::Daylight => IssColor::from_hex_u32(0xDBE8F5),
            Self::Midnight => IssColor::from_hex_u32(0x14161B),
            Self::Carbon => IssColor::from_hex_u32(0x18181B),
            Self::Swiss => IssColor::from_hex_u32(0xF5F4F3),
            Self::Paper => IssColor::from_hex_u32(0xE7DBC7),
        }
    }

    pub fn theme(self) -> Arc<IssTheme> {
        let t = match self {
            Self::Daylight => theme!(
                r#"@theme {
                    --color-card: #ffffff;
                    --color-ink: #111622;
                    --color-brand: #1e78b8;
                    --color-on-brand: #ffffff;
                    --color-subtle: #edf1f6;
                    --color-btn: #141a28;
                    --color-btn-hover: #242d42;
                    --color-btn-ink: #f8fafd;
                    --color-stage-top: #dbe8f5;
                    --color-icon-sky: #166096;
                    --color-icon-warm: #8c4f0a;
                }"#
            ),
            Self::Midnight => theme!(
                r#"@theme {
                    --color-card: #14161b;
                    --color-ink: #f3f4f6;
                    --color-brand: #f3f4f6;
                    --color-on-brand: #0d0e12;
                    --color-subtle: #1c1f26;
                    --color-btn: #f3f4f6;
                    --color-btn-hover: #ffffff;
                    --color-btn-ink: #0d0e12;
                    --color-stage-top: #14161b;
                    --color-icon-sky: #a8d9f8;
                    --color-icon-warm: #f4d39f;
                }"#
            ),
            Self::Carbon => theme!(
                r#"@theme {
                    --color-card: #18181b;
                    --color-ink: #f4f4f6;
                    --color-brand: #f5e027;
                    --color-on-brand: #111113;
                    --color-subtle: #222227;
                    --color-btn: #f5e027;
                    --color-btn-hover: #ffe94a;
                    --color-btn-ink: #111113;
                    --color-stage-top: #18181b;
                    --color-icon-sky: #a8d9f8;
                    --color-icon-warm: #f5e027;
                }"#
            ),
            Self::Swiss => theme!(
                r#"@theme {
                    --color-card: #ffffff;
                    --color-ink: #111111;
                    --color-brand: #d63a24;
                    --color-on-brand: #ffffff;
                    --color-subtle: #f5f5f5;
                    --color-btn: #d63a24;
                    --color-btn-hover: #bd311d;
                    --color-btn-ink: #ffffff;
                    --color-stage-top: #f5f4f3;
                    --color-icon-sky: #166096;
                    --color-icon-warm: #b45309;
                }"#
            ),
            Self::Paper => theme!(
                r#"@theme {
                    --color-card: #faf6ec;
                    --color-ink: #261e16;
                    --color-brand: #b45309;
                    --color-on-brand: #fff9f0;
                    --color-subtle: #e4dccb;
                    --color-btn: #261e16;
                    --color-btn-hover: #3b2f24;
                    --color-btn-ink: #faf6ec;
                    --color-stage-top: #e7dbc7;
                    --color-icon-sky: #166096;
                    --color-icon-warm: #8c4f0a;
                }"#
            ),
        };
        Arc::new(t)
    }
}

/// Returns the look-accurate frosted glass border + top-edge inset specular highlight (`--spec`).
fn glass_rim_style(look: LandingLook, depth_card: bool) -> IssStyle {
    match look {
        LandingLook::Daylight => {
            tw!("border border-white/56 inset-shadow-[0_1px_0_rgba(255,255,255,0.92)]").into()
        }
        LandingLook::Midnight | LandingLook::Carbon => {
            if depth_card {
                tw!("border border-white/12 inset-shadow-[0_1px_0_rgba(255,255,255,0.10)]").into()
            } else {
                tw!("border border-white/12 inset-shadow-[0_1px_0_rgba(255,255,255,0.08)]").into()
            }
        }
        LandingLook::Swiss => {
            tw!("border border-white/56 inset-shadow-[0_1px_0_rgba(255,255,255,0.96)]").into()
        }
        LandingLook::Paper => {
            tw!("border border-[#fffcf4]/62 inset-shadow-[0_1px_0_rgba(255,252,244,0.88)]").into()
        }
    }
}

fn empty_box<'a>(classes: impl iss::IntoIss<'a>) -> UiElement<'a> {
    box_tw(Space::new(), classes)
}

fn wrap_look<'a>(look: LandingLook, content: UiElement<'a>) -> UiElement<'a> {
    let themed = theme_provider(look.theme(), content);
    if look.is_dark() {
        dark_scope(themed)
    } else {
        light_scope(themed)
    }
}

/// Renders the embedded photographic WebP artwork (`center / cover`) over the look's fallback ground.
fn stage_backdrop<'a>(look: LandingLook) -> Vec<UiElement<'a>> {
    let mut layers = vec![empty_box(tw!("absolute inset-0 bg-(--color-stage-top)"))];
    if let Some(handle) = backdrop_handle(look) {
        layers.push(
            box_tw(
                image(handle)
                    .content_fit(ContentFit::Cover)
                    .width(Length::Fill)
                    .height(Length::Fill),
                tw!("absolute inset-0 w-full h-full overflow-hidden"),
            ),
        );
    }
    layers
}

// ============================================================================
// Vector Icons (Zero Emoji / Zero OS Chrome)
// ============================================================================

fn ico_star() -> SvgScene {
    SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .line_join(SvgLineJoin::Round)
        .path("M12 3.5l2.6 5.3 5.9.86-4.25 4.14 1 5.86L12 16.9l-5.25 2.76 1-5.86L3.5 9.66l5.9-.86z")
}

fn ico_prev() -> SvgScene {
    SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .line_join(SvgLineJoin::Round)
        .path("M18 6.6v10.8a.7.7 0 0 1-1.08.58L9 12.58a.7.7 0 0 1 0-1.16l7.92-5.4A.7.7 0 0 1 18 6.6z")
        .rounded_rect(5.5, 6.0, 2.0, 12.0, 1.0, 1.0)
}

fn ico_pause() -> SvgScene {
    SvgScene::new(24.0, 24.0)
        .rounded_rect(6.75, 5.25, 3.75, 13.5, 1.1, 1.1)
        .rounded_rect(13.5, 5.25, 3.75, 13.5, 1.1, 1.1)
}

fn ico_play() -> SvgScene {
    SvgScene::new(24.0, 24.0)
        .path("M8.5 5.8v12.4a.8.8 0 0 0 1.2.68l9.9-6.2a.8.8 0 0 0 0-1.36L9.7 5.12a.8.8 0 0 0-1.2.68z")
}

fn ico_next() -> SvgScene {
    SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .line_join(SvgLineJoin::Round)
        .path("M6 6.6v10.8a.7.7 0 0 0 1.08.58L15 12.58a.7.7 0 0 0 0-1.16L7.08 6.02A.7.7 0 0 0 6 6.6z")
        .rounded_rect(16.5, 6.0, 2.0, 12.0, 1.0, 1.0)
}

fn ico_inbox() -> SvgScene {
    SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .line_join(SvgLineJoin::Round)
        .path("M22 12h-6l-2 3h-4l-2-3H2")
        .path("M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z")
}

fn ico_lock() -> SvgScene {
    SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .line_join(SvgLineJoin::Round)
        .rounded_rect(4.5, 10.5, 15.0, 10.0, 2.75, 2.75)
        .path("M8 10.5V7.75a4 4 0 0 1 8 0v2.75")
}

fn ico_terminal() -> SvgScene {
    SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .line_join(SvgLineJoin::Round)
        .path("m5 8 4 4-4 4M12 16h7")
}

fn ico_layers() -> SvgScene {
    SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .line_join(SvgLineJoin::Round)
        .path("m12 3.5 8.5 4.25L12 12 3.5 7.75z")
        .path("m3.5 12 8.5 4.25L20.5 12")
        .path("m3.5 16.25 8.5 4.25 8.5-4.25")
}

fn ico_check() -> SvgScene {
    SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .line_join(SvgLineJoin::Round)
        .path("m5 12.5 4.5 4.5L19 7.5")
}

fn album_wave_far() -> SvgScene {
    SvgScene::new(64.0, 64.0).path("M0 46 Q20 34 38 42 T64 38 L64 64 L0 64 Z")
}

fn album_wave_near() -> SvgScene {
    SvgScene::new(64.0, 64.0).path("M0 53 Q24 44 46 50 T64 47 L64 64 L0 64 Z")
}

// ============================================================================
// 1. Soft Static Frosted Glass Music Player (`landing-soft-static`)
// ============================================================================

pub struct SoftStaticDemo {
    pub look: LandingLook,
    pub toggle_mask: u32,
    pub playing: bool,
    pub liked: bool,
    pub elapsed_secs: f32,
    pub eq_phase_secs: f32,
    pub scrubber_pct: Spring1D,
    pub eq_amp: Spring1D,
    pub reduced_motion: bool,
    pub custom_style: Option<IssStyle>,
    pub diagnostic: String,
}

impl Default for SoftStaticDemo {
    fn default() -> Self {
        let initial_secs = 108.0; // 1:48 of 2:54 (174s)
        let pct = (initial_secs / Self::DURATION_SECS) * 100.0;
        Self {
            look: LandingLook::Daylight,
            toggle_mask: HERO_TOK_ALL,
            playing: true,
            liked: true,
            elapsed_secs: initial_secs,
            eq_phase_secs: 0.0,
            scrubber_pct: Spring1D::ease_out_px(pct),
            eq_amp: Spring1D::ease_out_unit(1.0),
            reduced_motion: false,
            custom_style: None,
            diagnostic: String::new(),
        }
    }
}

impl SoftStaticDemo {
    const DURATION_SECS: f32 = 174.0;

    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
        if reduced {
            self.scrubber_pct.snap(self.scrubber_pct.target);
            self.eq_amp.snap(if self.playing { 1.0 } else { 0.0 });
        }
    }

    pub fn set_tw_classes(&mut self, classes: &str) -> bool {
        let trimmed = classes.trim();
        if trimmed.is_empty() {
            self.custom_style = None;
            self.diagnostic.clear();
            return true;
        }
        match parse_classes(trimmed) {
            Ok(style) => {
                self.custom_style = Some(style);
                self.diagnostic.clear();
                true
            }
            Err(err) => {
                self.diagnostic = err.diagnostic();
                false
            }
        }
    }

    pub fn has_active_motion(&self) -> bool {
        (self.playing && !self.reduced_motion)
            || self.scrubber_pct.is_moving()
            || self.eq_amp.is_moving()
    }

    pub fn next_slow_tick_ms(&self) -> Option<u32> {
        if self.playing && self.reduced_motion {
            Some(250)
        } else {
            None
        }
    }

    pub fn tick(&mut self, dt_ms: f32) -> bool {
        let mut changed = false;
        if self.playing {
            let prev_sec = self.elapsed_secs.round() as u32;
            let dt_s = dt_ms / 1000.0;
            self.elapsed_secs = (self.elapsed_secs + dt_s) % Self::DURATION_SECS;
            let target_pct = (self.elapsed_secs / Self::DURATION_SECS) * 100.0;
            self.scrubber_pct.set_target(target_pct, self.reduced_motion);
            if !self.reduced_motion {
                self.eq_phase_secs += dt_s.min(0.05);
                changed = true;
            } else if (self.elapsed_secs.round() as u32) != prev_sec {
                changed = true;
            }
        }
        if self.scrubber_pct.step(dt_ms, self.reduced_motion) {
            changed = true;
        }
        if self.eq_amp.step(dt_ms, self.reduced_motion) {
            changed = true;
        }
        changed
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::SoftStaticTogglePlay => {
                self.playing = !self.playing;
                self.eq_amp
                    .set_target(if self.playing { 1.0 } else { 0.0 }, self.reduced_motion);
            }
            Msg::SoftStaticToggleLike => self.liked = !self.liked,
            Msg::SoftStaticStep(delta) => {
                self.elapsed_secs = (self.elapsed_secs + delta).clamp(0.0, Self::DURATION_SECS);
                let pct = (self.elapsed_secs / Self::DURATION_SECS) * 100.0;
                self.scrubber_pct.set_target(pct, self.reduced_motion);
            }
            Msg::SoftStaticSeek(norm) => {
                let clamped = norm.clamp(0.0, 1.0);
                self.elapsed_secs = clamped * Self::DURATION_SECS;
                self.scrubber_pct
                    .set_target(clamped * 100.0, self.reduced_motion);
            }
            _ => {}
        }
    }

    fn eq_bar_height(&self, period_s: f32, delay_s: f32) -> f32 {
        if self.reduced_motion {
            return if self.playing { 9.0 } else { 4.0 };
        }
        let amp = self.eq_amp.value.clamp(0.0, 1.0);
        if amp <= 0.005 {
            return 4.0;
        }
        let phase = ((self.eq_phase_secs + delay_s) / period_s) * std::f32::consts::TAU;
        let wave = 0.5 - 0.5 * phase.cos(); // 0..1 smooth bounce
        4.0 + wave * 9.0 * amp
    }

    pub fn view(&self) -> UiElement<'_> {
        let m = self.toggle_mask;
        let rim = glass_rim_style(self.look, false);
        let depth_shadow: IssStyle = if self.look.is_dark() {
            tw!("shadow-[0_16px_38px_rgba(0,0,0,0.45)]").into()
        } else {
            tw!("shadow-[0_14px_32px_rgba(15,23,42,0.16)]").into()
        };
        let morph_base = if self.reduced_motion {
            tw!("w-full text-(--color-ink)")
        } else {
            tw!("w-full text-(--color-ink) transition-all duration-[240ms] ease-[cubic-bezier(0.22,1.12,0.36,1)]")
        };

        let card_style: IssStyle = if let Some(ref custom) = self.custom_style {
            cn![morph_base, rim, custom.clone()]
        } else {
            cn![
                morph_base,
                rim,
                ((m & HERO_TOK_PAD) != 0).then(|| tw!("p-5")),
                ((m & HERO_TOK_RADIUS) != 0).then(|| tw!("rounded-3xl")),
                ((m & HERO_TOK_BG) != 0).then(|| tw!("bg-(--color-card)/75")),
                ((m & HERO_TOK_BLUR) != 0).then(|| tw!("backdrop-blur-xl backdrop-saturate-150")),
                ((m & HERO_TOK_SHADOW) != 0).then_some(depth_shadow),
                ((m & HERO_TOK_SCALE) != 0).then(|| tw!("scale-105")),
            ]
        };

        let cur_s = self.elapsed_secs.round() as u32;
        let cur_label = format!("{}:{:02}", cur_s / 60, cur_s % 60);
        let pct = self.scrubber_pct.value.clamp(0.0, 100.0);
        let fill_cls = format!("w-[{pct:.1}%] h-full rounded-full bg-(--color-ink)");
        let fill_style = parse_classes(&fill_cls)
            .unwrap_or_else(|_| tw!("w-[62%] h-full rounded-full bg-(--color-ink)").into());

        let eq_bars = row_tw(
            [
                (0.92_f32, 0.0_f32),
                (0.76_f32, 0.18_f32),
                (1.04_f32, 0.32_f32),
            ]
            .into_iter()
            .map(|(period, delay)| {
                let h = self.eq_bar_height(period, delay);
                let cls = format!("w-[2.5px] h-[{h:.1}px] rounded-full bg-(--color-brand)");
                let st = parse_classes(&cls)
                    .unwrap_or_else(|_| tw!("w-[2.5px] h-[4px] rounded-full bg-(--color-brand)").into());
                empty_box(st)
            }),
            tw!("h-[14px] items-end gap-[2.5px] shrink-0"),
        );

        let star_icon = if self.liked {
            svg_tw(
                ico_star(),
                tw!("w-[15px] h-[15px] fill-(--color-brand) stroke-(--color-brand) stroke-[1.5]"),
            )
        } else {
            svg_tw(
                ico_star(),
                tw!("w-[15px] h-[15px] fill-none stroke-(--color-ink)/45 stroke-[1.75]"),
            )
        };

        let play_icon = if self.playing {
            svg_tw(
                ico_pause(),
                tw!("w-[18px] h-[18px] fill-(--color-btn-ink) stroke-none"),
            )
        } else {
            svg_tw(
                ico_play(),
                tw!("w-[18px] h-[18px] fill-(--color-btn-ink) stroke-none"),
            )
        };

        let scrubber: UiElement<'_> = ScrubberWidget::new(
            box_tw(
                box_tw(
                    empty_box(fill_style),
                    tw!("w-full h-1 rounded-full bg-(--color-ink)/15 overflow-hidden"),
                ),
                tw!("mt-[11px] w-full py-[5px] cursor-pointer"),
            ),
            Interaction::Pointer,
            Msg::SoftStaticSeek,
        )
        .into();

        let card = col_tw(
            vec![
                row_tw(
                    vec![
                        stack_tw(
                            vec![
                                empty_box(tw!(
                                    "absolute top-[3px] left-[3px] w-[26px] h-[26px] rounded-full bg-radial-[circle_closest-side_at_38%_35%] from-[#fffdf8]/95 to-[#f5ca7d]/25 to-80%"
                                )),
                                svg_tw(
                                    album_wave_far(),
                                    tw!("absolute inset-0 w-[46px] h-[46px] fill-[#1e4d78]/22 stroke-none"),
                                ),
                                svg_tw(
                                    album_wave_near(),
                                    tw!("absolute inset-0 w-[46px] h-[46px] fill-[#142b47]/34 stroke-none"),
                                ),
                            ],
                            tw!("relative w-[46px] h-[46px] rounded-xl overflow-hidden shrink-0 border border-(--color-ink)/15 shadow-[0_4px_12px_rgba(15,23,42,0.16)] bg-linear-to-br from-[#86c6f4] via-[#cbe4fa] to-[#f7dfc2]"),
                        ),
                        col_tw(
                            vec![
                                text("Soft Static")
                                    .tw(tw!("text-[15px] font-semibold leading-tight text-(--color-ink)")),
                                text("Kibby and the Iced Loops")
                                    .tw(tw!("text-xs leading-snug text-(--color-ink)/65 truncate")),
                            ],
                            tw!("flex-1 min-w-0 gap-0.5"),
                        ),
                        eq_bars,
                        button(star_icon)
                            .on_press(Msg::SoftStaticToggleLike)
                            .tw(tw!(
                                "w-[30px] h-[30px] rounded-full bg-(--color-subtle) hover:bg-(--color-ink)/10 flex items-center justify-center shrink-0 cursor-pointer active:scale-[0.92] transition-[transform,background-color] duration-150 ease-[cubic-bezier(0.23,1,0.32,1)]"
                            )),
                    ],
                    tw!("w-full items-center gap-3"),
                ),
                scrubber,
                row_tw(
                    vec![
                        text(cur_label)
                            .tw(tw!("text-[11px] font-medium tabular-nums text-(--color-ink)/55")),
                        text("2:54")
                            .tw(tw!("text-[11px] font-medium tabular-nums text-(--color-ink)/55")),
                    ],
                    tw!("mt-0.5 w-full items-center justify-between"),
                ),
                row_tw(
                    vec![
                        button(svg_tw(
                            ico_prev(),
                            tw!("w-4 h-4 fill-(--color-ink)/70 stroke-none"),
                        ))
                        .on_press(Msg::SoftStaticStep(-15.0))
                        .tw(tw!(
                            "w-8 h-8 rounded-full flex items-center justify-center hover:bg-(--color-subtle) active:scale-[0.92] cursor-pointer transition-[transform,background-color,color] duration-150 ease-[cubic-bezier(0.23,1,0.32,1)]"
                        )),
                        button(play_icon)
                            .on_press(Msg::SoftStaticTogglePlay)
                            .tw(tw!(
                                "w-10 h-10 rounded-full bg-(--color-btn) hover:bg-(--color-btn-hover) shadow-[0_6px_14px_rgba(0,0,0,0.22)] flex items-center justify-center active:scale-[0.92] cursor-pointer transition-[transform,background-color] duration-150 ease-[cubic-bezier(0.23,1,0.32,1)]"
                            )),
                        button(svg_tw(
                            ico_next(),
                            tw!("w-4 h-4 fill-(--color-ink)/70 stroke-none"),
                        ))
                        .on_press(Msg::SoftStaticStep(15.0))
                        .tw(tw!(
                            "w-8 h-8 rounded-full flex items-center justify-center hover:bg-(--color-subtle) active:scale-[0.92] cursor-pointer transition-[transform,background-color,color] duration-150 ease-[cubic-bezier(0.23,1,0.32,1)]"
                        )),
                    ],
                    tw!("mt-3 w-full items-center justify-center gap-3"),
                ),
            ],
            card_style,
        );

        let mut layers = stage_backdrop(self.look);
        layers.push(box_tw(
            box_tw(card, tw!("w-[320px]")),
            tw!("absolute inset-0 flex items-center justify-center p-6"),
        ));
        wrap_look(self.look, stack_tw(layers, tw!("w-full h-full overflow-hidden")))
    }
}

// ============================================================================
// 2. Notification Deck 3-Layer Frosted Glass Stack (`landing-notif-deck`)
// ============================================================================

#[derive(Clone, Copy)]
struct NotifItem {
    app: &'static str,
    age: &'static str,
    title: &'static str,
    snip: &'static str,
    kind: u8,
}

const NOTIF_ITEMS: [NotifItem; 3] = [
    NotifItem {
        app: "Junco Mail",
        age: "2m",
        title: "Phase 1 Chromium diffs attached",
        snip: "All four wgpu and tiny-skia suites are ready.",
        kind: 0,
    },
    NotifItem {
        app: "WSS Vault",
        age: "14m",
        title: "Zero-knowledge backup synced",
        snip: "2 devices up to date with local keyfile.",
        kind: 1,
    },
    NotifItem {
        app: "Cargo Check",
        age: "38m",
        title: "iss-core verified in 0.42s",
        snip: "184 utility pages parsed with 0 warnings.",
        kind: 2,
    },
];

struct CardSpring {
    y: Spring1D,
    scale: Spring1D,
    opacity: Spring1D,
}

impl CardSpring {
    fn new(y: f32, scale: f32, opacity: f32) -> Self {
        Self {
            y: Spring1D::spring_px(y),
            scale: Spring1D::spring_unit(scale),
            opacity: Spring1D::ease_out_unit(opacity),
        }
    }

    fn is_moving(&self) -> bool {
        self.y.is_moving() || self.scale.is_moving() || self.opacity.is_moving()
    }

    fn step(&mut self, dt_ms: f32, reduced_motion: bool) -> bool {
        let a = self.y.step(dt_ms, reduced_motion);
        let b = self.scale.step(dt_ms, reduced_motion);
        let c = self.opacity.step(dt_ms, reduced_motion);
        a || b || c
    }

    fn snap_to_targets(&mut self) {
        self.y.snap(self.y.target);
        self.scale.snap(self.scale.target);
        self.opacity.snap(self.opacity.target);
    }
}

pub struct NotifDeckDemo {
    pub look: LandingLook,
    pub order: [usize; 3],
    pub expanded: bool,
    pub reduced_motion: bool,
    springs: [CardSpring; 3],
}

impl Default for NotifDeckDemo {
    fn default() -> Self {
        Self {
            look: LandingLook::Daylight,
            order: [0, 1, 2],
            expanded: false,
            reduced_motion: false,
            springs: [
                CardSpring::new(58.0, 1.0, 1.0),
                CardSpring::new(74.0, 0.945, 0.86),
                CardSpring::new(90.0, 0.89, 0.68),
            ],
        }
    }
}

impl NotifDeckDemo {
    #[inline]
    fn slot_targets(expanded: bool, pos: usize) -> (f32, f32, f32) {
        if expanded {
            match pos {
                0 => (2.0, 1.0, 1.0),
                1 => (86.0, 1.0, 1.0),
                _ => (170.0, 1.0, 1.0),
            }
        } else {
            match pos {
                0 => (58.0, 1.0, 1.0),
                1 => (74.0, 0.945, 0.86),
                _ => (90.0, 0.89, 0.68),
            }
        }
    }

    fn sync_targets(&mut self) {
        for (pos, &card_id) in self.order.iter().enumerate() {
            let (ty, ts, to) = Self::slot_targets(self.expanded, pos);
            self.springs[card_id].y.set_target(ty, self.reduced_motion);
            self.springs[card_id]
                .scale
                .set_target(ts, self.reduced_motion);
            self.springs[card_id]
                .opacity
                .set_target(to, self.reduced_motion);
        }
    }

    fn promote_to_front(&mut self, card_id: usize) {
        let mut next = [card_id, 0, 0];
        let mut cursor = 1;
        for &id in &self.order {
            if id != card_id && cursor < 3 {
                next[cursor] = id;
                cursor += 1;
            }
        }
        self.order = next;
    }

    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
        if reduced {
            for s in &mut self.springs {
                s.snap_to_targets();
            }
        }
    }

    pub fn set_params(&mut self, a: u32, b: u32) -> bool {
        let next_exp = (a & 1) != 0;
        let next_front = (b as usize) % 3;
        let changed = self.expanded != next_exp || self.order[0] != next_front;
        if changed {
            self.expanded = next_exp;
            self.promote_to_front(next_front);
            self.sync_targets();
        }
        changed
    }

    pub fn state_mask(&self) -> u32 {
        (self.order[0] as u32) | if self.expanded { 1 << 4 } else { 0 }
    }

    pub fn has_active_motion(&self) -> bool {
        self.springs.iter().any(CardSpring::is_moving)
    }

    pub fn tick(&mut self, dt_ms: f32) -> bool {
        let mut changed = false;
        for s in &mut self.springs {
            if s.step(dt_ms, self.reduced_motion) {
                changed = true;
            }
        }
        changed
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::NotifDeckClickCard(card_id) => {
                if self.expanded {
                    // Rule 1: when expanded, clicking any card promotes it to front and collapses deck
                    self.promote_to_front(card_id);
                    self.expanded = false;
                } else if self.order[0] == card_id {
                    // Rule 2: when stacked, clicking front card cycles it to the back
                    self.order = [self.order[1], self.order[2], self.order[0]];
                } else {
                    // Rule 3: when stacked, clicking a peeked rear card promotes it to front
                    self.promote_to_front(card_id);
                }
                self.sync_targets();
            }
            Msg::NotifDeckToggleExpand => {
                self.expanded = !self.expanded;
                self.sync_targets();
            }
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let count_label = format!("{} of 3", self.order[0] + 1);
        let toggle_label = if self.expanded {
            "Stack deck"
        } else {
            "Expand deck"
        };
        let rim = glass_rim_style(self.look, false);
        let depth_shadow: IssStyle = if self.look.is_dark() {
            tw!("shadow-[0_14px_32px_rgba(0,0,0,0.45)]").into()
        } else {
            tw!("shadow-[0_14px_30px_rgba(0,0,0,0.16)]").into()
        };

        let render_card = |card_id: usize, pos: usize| -> UiElement<'_> {
            let item = NOTIF_ITEMS[card_id];
            let ico: UiElement<'_> = match item.kind {
                0 => box_tw(
                    svg_tw(
                        ico_inbox(),
                        tw!("w-[15px] h-[15px] fill-none stroke-(--color-icon-sky) stroke-[1.75]"),
                    ),
                    tw!("w-8 h-8 rounded-[10px] bg-[#1e78b8]/15 flex items-center justify-center shrink-0"),
                ),
                1 => box_tw(
                    svg_tw(
                        ico_lock(),
                        tw!("w-[15px] h-[15px] fill-none stroke-(--color-icon-warm) stroke-[1.75]"),
                    ),
                    tw!("w-8 h-8 rounded-[10px] bg-[#e0983a]/15 flex items-center justify-center shrink-0"),
                ),
                _ => box_tw(
                    svg_tw(
                        ico_terminal(),
                        tw!("w-[15px] h-[15px] fill-none stroke-(--color-ink) stroke-[1.75]"),
                    ),
                    tw!("w-8 h-8 rounded-[10px] bg-(--color-ink)/10 flex items-center justify-center shrink-0"),
                ),
            };

            let body = row_tw(
                vec![
                    ico,
                    col_tw(
                        vec![
                            row_tw(
                                vec![
                                    text(item.app)
                                        .tw(tw!("text-xs font-semibold text-(--color-ink)")),
                                    text(item.age)
                                        .tw(tw!("text-[11px] text-(--color-ink)/55 tabular-nums")),
                                ],
                                tw!("w-full items-center justify-between gap-2"),
                            ),
                            text(item.title)
                                .tw(tw!("text-xs font-semibold text-(--color-ink) truncate")),
                            text(item.snip)
                                .tw(tw!("text-[11px] text-(--color-ink)/65 truncate")),
                        ],
                        tw!("flex-1 min-w-0 gap-0.5"),
                    ),
                ],
                tw!("w-full items-start gap-3"),
            );

            let sp = &self.springs[card_id];
            let z_cls = match pos {
                0 => "z-30",
                1 => "z-20",
                _ => "z-10",
            };
            let y_val = sp.y.value;
            let s_val = sp.scale.value.clamp(0.5, 1.15);
            let o_val = sp.opacity.value.clamp(0.0, 1.0);

            // Omit scale-[...] when settled at 1.0 to keep crisp 1:1 text without offscreen warp.
            let dyn_cls = if (s_val - 1.0).abs() > 0.002 {
                format!(
                    "absolute left-0 right-0 top-[{y_val:.1}px] {z_cls} origin-top scale-[{s_val:.4}] opacity-[{o_val:.3}]"
                )
            } else if o_val < 0.995 {
                format!(
                    "absolute left-0 right-0 top-[{y_val:.1}px] {z_cls} opacity-[{o_val:.3}]"
                )
            } else {
                format!("absolute left-0 right-0 top-[{y_val:.1}px] {z_cls}")
            };
            let dyn_style = parse_classes(&dyn_cls)
                .unwrap_or_else(|_| tw!("absolute left-0 right-0 top-[58px] z-30").into());

            let card_style: IssStyle = cn![
                tw!("px-[13px] py-[10px] rounded-[15px] bg-(--color-card)/82 backdrop-blur-[20px] backdrop-saturate-150 cursor-pointer"),
                rim.clone(),
                depth_shadow.clone(),
                dyn_style,
            ];

            button(body)
                .on_press(Msg::NotifDeckClickCard(card_id))
                .tw(card_style)
        };

        // Paint back-to-front (pos 2, pos 1, pos 0)
        let deck_cards = vec![
            render_card(self.order[2], 2),
            render_card(self.order[1], 1),
            render_card(self.order[0], 0),
        ];

        let mut layers = stage_backdrop(self.look);
        layers.push(col_tw(
            vec![
                row_tw(
                    vec![
                        box_tw(
                            text(count_label).tw(tw!(
                                "text-[11px] font-semibold text-(--color-ink) tabular-nums"
                            )),
                            cn![
                                tw!("px-2.5 py-1 rounded-full bg-(--color-card)/75 backdrop-blur-md"),
                                rim.clone(),
                            ],
                        ),
                        button(
                            text(toggle_label)
                                .tw(tw!("text-[11px] font-semibold text-(--color-ink)")),
                        )
                        .on_press(Msg::NotifDeckToggleExpand)
                        .tw(cn![
                            tw!("px-2.5 py-1 rounded-full bg-(--color-card)/80 hover:bg-(--color-card)/95 backdrop-blur-md cursor-pointer active:scale-95 transition-[transform,background-color] duration-[140ms] ease-[cubic-bezier(0.23,1,0.32,1)]"),
                            rim.clone(),
                        ]),
                    ],
                    tw!("w-full items-center justify-between z-30"),
                ),
                stack_tw(deck_cards, tw!("w-full h-[244px]")),
                row_tw(
                    vec![
                        box_tw(
                            text("Notification deck")
                                .tw(tw!("text-[11px] font-semibold text-(--color-ink)")),
                            cn![
                                tw!("px-2.5 py-1 rounded-full bg-(--color-card)/78 backdrop-blur-md"),
                                rim.clone(),
                            ],
                        ),
                        box_tw(
                            text(if self.expanded { "Expanded" } else { "3 layers" })
                                .tw(tw!("text-[11px] font-semibold text-(--color-ink)/80 tabular-nums")),
                            cn![
                                tw!("px-2.5 py-1 rounded-full bg-(--color-card)/78 backdrop-blur-md"),
                                rim,
                            ],
                        ),
                    ],
                    tw!("w-full items-center justify-between"),
                ),
            ],
            tw!("absolute inset-0 p-4 justify-between"),
        ));

        wrap_look(self.look, stack_tw(layers, tw!("w-full h-full overflow-hidden")))
    }
}

// ============================================================================
// 3. Backdrop Blur Frosted Glass Pass Card (`landing-glass-pass`)
// ============================================================================

pub struct GlassPassDemo {
    pub look: LandingLook,
    pub blur_px: u32,
    pub rx: Spring1D,
    pub ry: Spring1D,
    pub gx: Spring1D,
    pub gy: Spring1D,
    pub reduced_motion: bool,
}

impl Default for GlassPassDemo {
    fn default() -> Self {
        Self {
            look: LandingLook::Daylight,
            blur_px: 20,
            rx: Spring1D::ease_out_px(0.0),
            ry: Spring1D::ease_out_px(0.0),
            gx: Spring1D::ease_out_px(50.0),
            gy: Spring1D::ease_out_px(30.0),
            reduced_motion: false,
        }
    }
}

impl GlassPassDemo {
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
        if reduced {
            self.rx.snap(0.0);
            self.ry.snap(0.0);
            self.gx.snap(50.0);
            self.gy.snap(30.0);
        }
    }

    pub fn blur_token_label(&self) -> &'static str {
        match self.blur_px {
            0..=1 => "backdrop-blur-none",
            2..=5 => "backdrop-blur-xs",
            6..=9 => "backdrop-blur-sm",
            10..=14 => "backdrop-blur-md",
            15..=18 => "backdrop-blur-lg",
            19..=26 => "backdrop-blur-xl",
            _ => "backdrop-blur-2xl",
        }
    }

    pub fn has_active_motion(&self) -> bool {
        self.rx.is_moving() || self.ry.is_moving() || self.gx.is_moving() || self.gy.is_moving()
    }

    pub fn tick(&mut self, dt_ms: f32) -> bool {
        let a = self.rx.step(dt_ms, self.reduced_motion);
        let b = self.ry.step(dt_ms, self.reduced_motion);
        let c = self.gx.step(dt_ms, self.reduced_motion);
        let d = self.gy.step(dt_ms, self.reduced_motion);
        a || b || c || d
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::GlassPassSetBlur(px) => self.blur_px = px.min(32),
            Msg::GlassPassSetBlurNorm(norm) => {
                self.blur_px = (norm.clamp(0.0, 1.0) * 32.0).round() as u32;
            }
            Msg::GlassPassNudgeBlur(dir) => {
                let next = (self.blur_px as i32 + dir * 2).clamp(0, 32) as u32;
                self.blur_px = next;
            }
            Msg::GlassPassPointerMove(nx, ny) => {
                if !self.reduced_motion {
                    let nx = nx.clamp(0.0, 1.0);
                    let ny = ny.clamp(0.0, 1.0);
                    self.ry.target = (nx - 0.5) * 16.0; // -8..+8 deg
                    self.rx.target = (0.5 - ny) * 14.0; // -7..+7 deg
                    self.gx.target = nx * 100.0;
                    self.gy.target = ny * 100.0;
                }
            }
            Msg::GlassPassPointerLeave => {
                self.rx.set_target(0.0, self.reduced_motion);
                self.ry.set_target(0.0, self.reduced_motion);
                self.gx.set_target(50.0, self.reduced_motion);
                self.gy.set_target(30.0, self.reduced_motion);
            }
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let blur_cls = if self.blur_px == 0 {
            String::from("backdrop-blur-none")
        } else {
            format!("backdrop-blur-[{}px]", self.blur_px)
        };
        let blur_style =
            parse_classes(&blur_cls).unwrap_or_else(|_| tw!("backdrop-blur-xl").into());
        let rim = glass_rim_style(self.look, true);
        let depth_shadow: IssStyle = if self.look.is_dark() {
            tw!("shadow-[0_20px_44px_rgba(0,0,0,0.48)]").into()
        } else {
            tw!("shadow-[0_18px_38px_rgba(0,0,0,0.16)]").into()
        };

        let tilt_style: Option<IssStyle> = if self.rx.value.abs() > 0.02 || self.ry.value.abs() > 0.02
        {
            let cls = format!(
                "transform-3d rotate-x-[{:.2}deg] rotate-y-[{:.2}deg]",
                self.rx.value, self.ry.value
            );
            parse_classes(&cls).ok()
        } else {
            None
        };

        let card_style: IssStyle = cn![
            tw!("w-[340px] rounded-3xl overflow-hidden bg-(--color-card)/72 backdrop-saturate-[160%]"),
            rim,
            depth_shadow,
            blur_style,
            tilt_style,
        ];

        // 140px radial specular glare overlay centered at pointer-tracked (gx%, gy%)
        let glare_left = (self.gx.value / 100.0) * 340.0 - 140.0;
        let glare_top = (self.gy.value / 100.0) * 176.0 - 140.0;
        let glare_pos = parse_classes(&format!(
            "absolute left-[{glare_left:.1}px] top-[{glare_top:.1}px] w-[280px] h-[280px] pointer-events-none"
        ))
        .unwrap_or_else(|_| {
            tw!("absolute left-[30px] top-[-87px] w-[280px] h-[280px] pointer-events-none").into()
        });
        let glare_grad = if self.look.is_dark() {
            tw!("bg-radial-[circle_closest-side] from-white/16 to-transparent to-70%")
        } else {
            tw!("bg-radial-[circle_closest-side] from-white/44 to-transparent to-70%")
        };
        let glare_layer = empty_box(cn![glare_grad, glare_pos]);

        let card_content = col_tw(
            vec![
                row_tw(
                    vec![
                        row_tw(
                            vec![
                                svg_tw(
                                    ico_layers(),
                                    tw!("w-[13px] h-[13px] fill-none stroke-(--color-ink) stroke-[1.75]"),
                                ),
                                text("Backdrop blur")
                                    .tw(tw!("text-[11px] font-semibold text-(--color-ink)")),
                            ],
                            tw!("px-2.5 py-1 rounded-full bg-(--color-subtle) border border-(--color-ink)/10 items-center gap-1.5"),
                        ),
                        box_tw(
                            svg_tw(
                                ico_check(),
                                tw!("w-3 h-3 fill-none stroke-(--color-btn-ink) stroke-[2]"),
                            ),
                            tw!("w-6 h-6 rounded-full bg-(--color-btn) flex items-center justify-center"),
                        ),
                    ],
                    tw!("w-full items-center justify-between"),
                ),
                col_tw(
                    vec![
                        text("184 / 184").tw(tw!(
                            "text-2xl font-bold leading-tight tracking-tight text-(--color-ink) tabular-nums"
                        )),
                        text("Tailwind v4 utilities verified")
                            .tw(tw!("text-xs text-(--color-ink)/65")),
                    ],
                    tw!("w-full gap-0.5"),
                ),
                row_tw(
                    vec![
                        text("Compile-time")
                            .tw(tw!("text-[11px] font-semibold text-(--color-ink)/55")),
                        text("tw!() checked")
                            .tw(tw!("text-[11px] font-semibold text-(--color-ink)/55")),
                    ],
                    tw!("w-full pt-2.5 border-t border-(--color-ink)/10 items-center justify-between"),
                ),
            ],
            tw!("w-full p-5 gap-3.5"),
        );

        let glass_card = stack_tw(vec![card_content, glare_layer], card_style);

        let mut stage_layers = stage_backdrop(self.look);
        stage_layers.push(box_tw(
            text("ISS · 0.3")
                .tw(tw!("text-[46px] font-extrabold tracking-[-0.05em] text-(--color-ink)/14")),
            tw!("absolute inset-0 flex items-center justify-center"),
        ));
        stage_layers.push(box_tw(
            glass_card,
            tw!("absolute inset-0 flex items-center justify-center p-4 perspective-[800px]"),
        ));

        let interactive_stage: UiElement<'_> = PointerStageWidget::new(
            stack_tw(
                stage_layers,
                tw!("w-full flex-1 rounded-xl overflow-hidden border border-(--color-ink)/10"),
            ),
            Msg::GlassPassPointerMove,
            Msg::GlassPassPointerLeave,
        )
        .into();

        // Continuous 0..=32px ew-resize optical blur scrubber with 5 tick marks & 18x18 thumb
        let pct = ((self.blur_px as f32 / 32.0) * 100.0).clamp(0.0, 100.0);
        let fill_style =
            parse_classes(&format!("w-[{pct:.1}%] h-full rounded-full bg-(--color-brand)/85"))
                .unwrap_or_else(|_| {
                    tw!("w-[62.5%] h-full rounded-full bg-(--color-brand)/85").into()
                });
        let thumb_left = (pct * 0.96).clamp(0.0, 96.0);
        let thumb_style = parse_classes(&format!(
            "absolute left-[{thumb_left:.1}%] top-0 w-[18px] h-[18px] rounded-full bg-(--color-card) border-2 border-(--color-brand) shadow-[0_2px_8px_rgba(15,23,42,0.22)]"
        ))
        .unwrap_or_else(|_| {
            tw!("absolute left-[60%] top-0 w-[18px] h-[18px] rounded-full bg-(--color-card) border-2 border-(--color-brand) shadow-[0_2px_8px_rgba(15,23,42,0.22)]").into()
        });

        let tick_marks = row_tw(
            (0..5)
                .map(|_| empty_box(tw!("w-[1px] h-1.5 bg-(--color-ink)/25 rounded-full"))),
            tw!("absolute inset-x-2 top-[6px] items-center justify-between pointer-events-none"),
        );

        let scrubber: UiElement<'_> = ScrubberWidget::new(
            stack_tw(
                vec![
                    box_tw(
                        empty_box(fill_style),
                        tw!("absolute inset-x-0 top-[3px] h-3 rounded-full bg-(--color-subtle) border border-(--color-ink)/10 overflow-hidden"),
                    ),
                    tick_marks,
                    empty_box(thumb_style),
                ],
                tw!("w-full h-[18px] cursor-ew-resize"),
            ),
            Interaction::ResizingHorizontally,
            Msg::GlassPassSetBlurNorm,
        )
        .on_nudge(Msg::GlassPassNudgeBlur)
        .into();

        let root = col_tw(
            vec![
                interactive_stage,
                col_tw(
                    vec![
                        row_tw(
                            vec![
                                text("Optical blur")
                                    .tw(tw!("text-xs font-semibold text-(--color-ink)")),
                                text(self.blur_token_label())
                                    .tw(tw!("flex-1 font-mono text-[11px] text-(--color-brand)")),
                                text(format!("{}px", self.blur_px)).tw(tw!(
                                    "text-xs font-semibold text-(--color-ink) tabular-nums"
                                )),
                            ],
                            tw!("w-full items-center gap-2"),
                        ),
                        scrubber,
                    ],
                    tw!("w-full px-2 pb-1 gap-2"),
                ),
            ],
            tw!("w-full h-full p-3 gap-3 bg-(--color-card) items-stretch"),
        );

        wrap_look(self.look, root)
    }
}

// ============================================================================
// 4. Releases Frosted Glass Panel + 10-Node DevTools X-Ray (`landing-releases-panel`)
// ============================================================================

#[derive(Clone, Copy)]
struct XrayTargetInfo {
    widget: &'static str,
    tw: &'static str,
}

const XRAY_TARGETS: [XrayTargetInfo; 10] = [
    XrayTargetInfo {
        widget: "column![..]",
        tw: "w-[424px] p-2 rounded-3xl bg-(--color-card)/70 backdrop-blur-xl border border-(--color-ink)/15 shadow-2xl",
    },
    XrayTargetInfo {
        widget: "row![..]",
        tw: "flex items-center justify-between px-4 pt-3 pb-4",
    },
    XrayTargetInfo {
        widget: "text(\"Releases\")",
        tw: "text-xl font-semibold text-(--color-ink)",
    },
    XrayTargetInfo {
        widget: "container(text(\"3 ready\"))",
        tw: "px-3 py-1 rounded-full bg-(--color-brand) text-sm font-semibold text-(--color-on-brand)",
    },
    XrayTargetInfo {
        widget: "container(crates)",
        tw: "p-5 rounded-2xl bg-(--color-card) shadow-sm",
    },
    XrayTargetInfo {
        widget: "row![name, version]",
        tw: "flex items-center justify-between py-3 border-b border-(--color-ink)/10",
    },
    XrayTargetInfo {
        widget: "text(version)",
        tw: "text-sm text-(--color-ink)/60 tabular-nums",
    },
    XrayTargetInfo {
        widget: "row![cancel, publish]",
        tw: "flex justify-end gap-2 pt-5",
    },
    XrayTargetInfo {
        widget: "button(\"Cancel\")",
        tw: "px-4 py-2 rounded-xl text-sm font-semibold text-(--color-ink)/70 hover:bg-(--color-ink)/10",
    },
    XrayTargetInfo {
        widget: "button(\"Publish\")",
        tw: "px-5 py-2 rounded-xl bg-(--color-brand) text-(--color-on-brand) text-sm font-semibold shadow-md active:scale-95",
    },
];

pub struct ReleasesPanelDemo {
    pub look: LandingLook,
    pub published: bool,
    pub reduced_motion: bool,
    collector: SharedXrayCollector,
    hovered: Option<(usize, Rectangle)>,
    last_id: usize,
    tag_x: Spring1D,
    tag_y: Spring1D,
    tag_opacity: Spring1D,
}

impl Default for ReleasesPanelDemo {
    fn default() -> Self {
        Self {
            look: LandingLook::Daylight,
            published: false,
            reduced_motion: false,
            collector: new_xray_collector(),
            hovered: None,
            last_id: 0,
            tag_x: Spring1D::ease_out_px(16.0),
            tag_y: Spring1D::ease_out_px(12.0),
            tag_opacity: Spring1D::ease_out_unit(0.0),
        }
    }
}

impl ReleasesPanelDemo {
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
        if reduced {
            self.tag_x.snap(self.tag_x.target);
            self.tag_y.snap(self.tag_y.target);
            self.tag_opacity.snap(self.tag_opacity.target);
        }
    }

    pub fn state_mask(&self) -> u32 {
        let pub_bit = u32::from(self.published);
        let xray_bits = match self.hovered {
            Some((id, _)) => ((id as u32 + 1) & 0xf) << 4,
            None => 0,
        };
        pub_bit | xray_bits
    }

    pub fn has_active_motion(&self) -> bool {
        self.tag_x.is_moving() || self.tag_y.is_moving() || self.tag_opacity.is_moving()
    }

    pub fn tick(&mut self, dt_ms: f32) -> bool {
        let a = self.tag_x.step(dt_ms, self.reduced_motion);
        let b = self.tag_y.step(dt_ms, self.reduced_motion);
        let c = self.tag_opacity.step(dt_ms, self.reduced_motion);
        a || b || c
    }

    fn compute_tag_pos(rect: Rectangle, stage: Size) -> (f32, f32) {
        let tag_w = 292.0_f32.min((stage.width - 16.0).max(160.0));
        let tag_h = 54.0_f32;
        let center_x = rect.x + rect.width * 0.5 - tag_w * 0.5;
        let clamped_x = center_x.clamp(8.0, (stage.width - tag_w - 8.0).max(8.0));
        let above_y = rect.y - tag_h - 12.0;
        let y = if above_y >= 8.0 {
            above_y
        } else {
            (rect.y + rect.height + 12.0).min((stage.height - tag_h - 8.0).max(8.0))
        };
        (clamped_x, y)
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::ReleasesPublish => self.published = true,
            Msg::ReleasesCancel => self.published = false,
            Msg::ReleasesXrayHover(next) => match next {
                Some((id, rect, stage)) => {
                    let was_hidden = self.hovered.is_none() && self.tag_opacity.value < 0.05;
                    self.hovered = Some((id, rect));
                    self.last_id = id.min(XRAY_TARGETS.len() - 1);
                    let (tx, ty) = Self::compute_tag_pos(rect, stage);
                    if was_hidden || self.reduced_motion {
                        // Instant placement on fresh appearance (`.is-fresh`)
                        self.tag_x.snap(tx);
                        self.tag_y.snap(ty);
                    } else {
                        self.tag_x.target = tx;
                        self.tag_y.target = ty;
                    }
                    self.tag_opacity.set_target(1.0, self.reduced_motion);
                }
                None => {
                    self.hovered = None;
                    self.tag_opacity.set_target(0.0, self.reduced_motion);
                }
            },
            _ => {}
        }
    }

    fn probe<'a>(&self, id: usize, depth: u8, child: UiElement<'a>) -> UiElement<'a> {
        XrayProbe::new(id, depth, self.collector.clone(), child).into()
    }

    pub fn view(&self) -> UiElement<'_> {
        let rim = glass_rim_style(self.look, false);

        let crate_row = |name: &'static str, ver: &'static str, bordered: bool| -> UiElement<'_> {
            let row_style = if bordered {
                tw!("w-full flex items-center justify-between py-3 border-b border-(--color-ink)/10")
            } else {
                tw!("w-full flex items-center justify-between py-3")
            };
            let meta_node = self.probe(
                6,
                4,
                text(ver).tw(tw!("text-sm text-(--color-ink)/60 tabular-nums")),
            );
            self.probe(
                5,
                3,
                row_tw(
                    vec![
                        text(name).tw(tw!("text-sm font-medium text-(--color-ink)")),
                        meta_node,
                    ],
                    row_style,
                ),
            )
        };

        let badge_label = if self.published { "Published" } else { "3 ready" };
        let publish_label = if self.published { "Done" } else { "Publish" };

        let title_node = self.probe(
            2,
            3,
            text("Releases").tw(tw!("text-xl font-semibold text-(--color-ink)")),
        );
        let pill_node = self.probe(
            3,
            3,
            box_tw(
                text(badge_label).tw(tw!("text-sm font-semibold text-(--color-on-brand)")),
                tw!("px-3 py-1 rounded-full bg-(--color-brand)"),
            ),
        );
        let head_node = self.probe(
            1,
            2,
            row_tw(
                vec![title_node, pill_node],
                tw!("w-full flex items-center justify-between px-4 pt-3 pb-4"),
            ),
        );

        let cancel_node = self.probe(
            8,
            4,
            button(text("Cancel").tw(tw!("text-sm font-semibold text-(--color-ink)/70")))
                .on_press(Msg::ReleasesCancel)
                .tw(tw!(
                    "px-4 py-2 rounded-xl hover:bg-(--color-ink)/10 cursor-pointer active:scale-95 transition-[background-color,transform] duration-150 ease-[cubic-bezier(0.23,1,0.32,1)]"
                )),
        );
        let publish_node = self.probe(
            9,
            4,
            button(text(publish_label).tw(tw!("text-sm font-semibold text-(--color-on-brand)")))
                .on_press(Msg::ReleasesPublish)
                .tw(tw!(
                    "px-5 py-2 rounded-xl bg-(--color-brand) shadow-md hover:brightness-[1.08] cursor-pointer active:scale-95 transition-[filter,transform,background-color] duration-150 ease-[cubic-bezier(0.23,1,0.32,1)]"
                )),
        );
        let actions_node = self.probe(
            7,
            3,
            row_tw(
                vec![cancel_node, publish_node],
                tw!("w-full flex justify-end gap-2 pt-5"),
            ),
        );

        let card_node = self.probe(
            4,
            2,
            col_tw(
                vec![
                    crate_row("iss", "0.3.0", true),
                    crate_row("iss-core", "0.3.0", true),
                    crate_row("iss-macros", "0.3.0", false),
                    actions_node,
                ],
                tw!("w-full p-5 rounded-2xl bg-(--color-card) shadow-sm"),
            ),
        );

        let window_node = self.probe(
            0,
            1,
            col_tw(
                vec![head_node, card_node],
                cn![
                    tw!("w-[424px] p-2 rounded-3xl bg-(--color-card)/70 backdrop-blur-xl backdrop-saturate-150 shadow-2xl"),
                    rim,
                ],
            ),
        );

        let mut layers = stage_backdrop(self.look);
        layers.push(box_tw(
            window_node,
            tw!("absolute inset-0 flex items-center justify-center p-4"),
        ));

        // 2px crisp accent outline on exact deepest hovered node
        if let Some((_, rect)) = self.hovered {
            let outline_cls = format!(
                "absolute left-[{:.1}px] top-[{:.1}px] w-[{:.1}px] h-[{:.1}px] rounded-xl outline-2 outline-offset-2 outline-(--color-brand) pointer-events-none z-40",
                rect.x, rect.y, rect.width, rect.height
            );
            if let Ok(st) = parse_classes(&outline_cls) {
                layers.push(empty_box(st));
            }
        }

        // Floating Monokai DevTools `.xray-tag` tooltip
        let tag_op = self.tag_opacity.value.clamp(0.0, 1.0);
        if tag_op > 0.01 {
            let info = XRAY_TARGETS[self.last_id];
            let tw_line = format!("tw!(\"{}\")", info.tw);
            let tag_pos = parse_classes(&format!(
                "absolute left-[{:.1}px] top-[{:.1}px] w-[292px] opacity-[{tag_op:.3}] pointer-events-none z-50",
                self.tag_x.value, self.tag_y.value
            ))
            .unwrap_or_else(|_| {
                tw!("absolute left-[16px] top-[12px] w-[292px] pointer-events-none z-50").into()
            });
            let tag_box = col_tw(
                vec![
                    text(info.widget)
                        .tw(tw!("font-mono text-[11px] font-semibold text-[#79c0ff] truncate")),
                    text(tw_line)
                        .tw(tw!("font-mono text-[10px] leading-snug text-[#f8f8f2]/90 truncate")),
                ],
                cn![
                    tw!("px-3 py-2 rounded-xl bg-[#161922] border border-white/15 shadow-[0_16px_38px_rgba(0,0,0,0.42)] gap-0.5"),
                    tag_pos,
                ],
            );
            layers.push(tag_box);
        }

        let stage: UiElement<'_> = XrayStage::new(
            self.collector.clone(),
            self.hovered,
            stack_tw(layers, tw!("w-full h-full overflow-hidden")),
            Msg::ReleasesXrayHover,
        )
        .into();

        wrap_look(self.look, stage)
    }
}

// ============================================================================
// 5. Kibby Live-Theme Review Card (`landing-kibby-review`)
// ============================================================================

pub struct KibbyReviewDemo {
    pub look: LandingLook,
    pub card_style: IssStyle,
    pub diagnostic: String,
    pub reviewed: bool,
    pub review_timer_ms: f32,
    pub snooze_timer_ms: f32,
    pub reduced_motion: bool,
}

impl Default for KibbyReviewDemo {
    fn default() -> Self {
        let card_style = parse_classes(KIBBY_SANDBOX_START).unwrap_or_else(|_| {
            tw!("w-[340px] p-6 rounded-3xl bg-(--color-card)/80 backdrop-blur-xl text-(--color-ink) shadow-xl").into()
        });
        Self {
            look: LandingLook::Daylight,
            card_style,
            diagnostic: String::new(),
            reviewed: false,
            review_timer_ms: 0.0,
            snooze_timer_ms: 0.0,
            reduced_motion: false,
        }
    }
}

impl KibbyReviewDemo {
    const FEEDBACK_DURATION_MS: f32 = 1500.0;

    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
    }

    pub fn state_mask(&self) -> u32 {
        (self.look as u32)
            | if self.reviewed { 1 << 4 } else { 0 }
            | if self.snooze_timer_ms > 0.0 { 1 << 5 } else { 0 }
    }

    pub fn has_active_motion(&self) -> bool {
        false
    }

    pub fn next_slow_tick_ms(&self) -> Option<u32> {
        let rem = self.review_timer_ms.max(self.snooze_timer_ms);
        if rem > 0.0 {
            Some(rem.ceil().clamp(16.0, 1500.0) as u32)
        } else {
            None
        }
    }

    pub fn tick(&mut self, dt_ms: f32) -> bool {
        let mut changed = false;
        if self.review_timer_ms > 0.0 {
            self.review_timer_ms = (self.review_timer_ms - dt_ms).max(0.0);
            if self.review_timer_ms == 0.0 {
                self.reviewed = false;
                changed = true;
            }
        }
        if self.snooze_timer_ms > 0.0 {
            self.snooze_timer_ms = (self.snooze_timer_ms - dt_ms).max(0.0);
            if self.snooze_timer_ms == 0.0 {
                changed = true;
            }
        }
        changed
    }

    pub fn set_tw_classes(&mut self, classes: &str) -> bool {
        let trimmed = classes.trim();
        let src = if trimmed.is_empty() {
            KIBBY_SANDBOX_START
        } else {
            trimmed
        };
        match parse_classes(src) {
            Ok(style) => {
                self.card_style = style;
                self.diagnostic.clear();
                true
            }
            Err(err) => {
                self.diagnostic = err.diagnostic();
                false
            }
        }
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::KibbyReviewAccept => {
                self.reviewed = true;
                self.review_timer_ms = Self::FEEDBACK_DURATION_MS;
                self.snooze_timer_ms = 0.0;
            }
            Msg::KibbyReviewLater => {
                self.reviewed = false;
                self.review_timer_ms = 0.0;
                self.snooze_timer_ms = Self::FEEDBACK_DURATION_MS;
            }
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let rim = glass_rim_style(self.look, false);
        let morph_base = if self.reduced_motion {
            tw!("backdrop-saturate-150")
        } else {
            tw!("backdrop-saturate-150 transition-all duration-[240ms] ease-[cubic-bezier(0.22,1.12,0.36,1)]")
        };
        let card_style: IssStyle = cn![morph_base, rim, self.card_style.clone()];

        let status_msg = if self.review_timer_ms > 0.0 {
            "Review opened. All three widgets pass compile-time tw!() checks."
        } else if self.snooze_timer_ms > 0.0 {
            "Reminder snoozed. Kibby will check back before your next commit."
        } else {
            "Three widgets changed in settings.rs. Want a second look before you ship?"
        };

        let later_label = if self.snooze_timer_ms > 0.0 {
            "Snoozed"
        } else {
            "Later"
        };
        let review_label = if self.review_timer_ms > 0.0 {
            "Reviewed"
        } else {
            "Review"
        };

        let mut layers = stage_backdrop(self.look);
        layers.push(box_tw(
            col_tw(
                vec![
                    row_tw(
                        vec![
                            box_tw(
                                text("K").tw(tw!("text-sm font-bold text-(--color-on-brand)")),
                                tw!("w-9 h-9 rounded-full bg-(--color-brand) flex items-center justify-center shrink-0"),
                            ),
                            col_tw(
                                vec![
                                    text("Kibby").tw(tw!(
                                        "text-[15px] font-semibold leading-snug text-(--color-ink)"
                                    )),
                                    text("wants to review your tw! strings")
                                        .tw(tw!("text-xs leading-snug text-(--color-ink)/70")),
                                ],
                                tw!("flex-1 min-w-0"),
                            ),
                        ],
                        tw!("w-full items-center gap-3"),
                    ),
                    text(status_msg)
                        .tw(tw!("mt-3.5 text-sm leading-relaxed text-(--color-ink)/85")),
                    row_tw(
                        vec![
                            button(
                                text(later_label)
                                    .tw(tw!("text-sm font-medium text-(--color-ink)")),
                            )
                            .on_press(Msg::KibbyReviewLater)
                            .tw(tw!(
                                "px-3 py-1.5 rounded-xl opacity-78 hover:opacity-100 hover:bg-(--color-ink)/8 cursor-pointer active:scale-[0.96] transition-[background-color,opacity,transform] duration-[140ms] ease-[cubic-bezier(0.23,1,0.32,1)]"
                            )),
                            button(
                                text(review_label)
                                    .tw(tw!("text-sm font-semibold text-(--color-on-brand)")),
                            )
                            .on_press(Msg::KibbyReviewAccept)
                            .tw(tw!(
                                "px-4 py-2 rounded-xl bg-(--color-brand) hover:brightness-[1.08] cursor-pointer active:scale-[0.96] transition-[filter,transform] duration-[140ms] ease-[cubic-bezier(0.23,1,0.32,1)]"
                            )),
                        ],
                        tw!("mt-4 w-full items-center justify-end gap-2.5"),
                    ),
                ],
                card_style,
            ),
            tw!("absolute inset-0 flex items-center justify-center p-6"),
        ));

        wrap_look(self.look, stack_tw(layers, tw!("w-full h-full overflow-hidden")))
    }
}
