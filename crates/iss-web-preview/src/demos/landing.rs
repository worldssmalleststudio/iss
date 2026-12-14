//! Real ISS v0.4 interactive landing-page showcase demos for `iss-web-preview` (WASM + native).
//!
//! Powers all 5 real landing components across all 5 looks (`cream`, `roki`, `carbon`, `swiss`,
//! `paper`) using `define_tokens!`, `theme!()`, `tw!()`, `cn![]`, and live `iss::parse_classes`:
//! - `landing-soft-static`: Soft Static frosted glass music player with live `tw!()` toggles
//! - `landing-notif-deck`: 3-layer Z-depth frosted glass notification deck with click shuffle & expand
//! - `landing-glass-pass`: Optical backdrop-blur frosted glass pass card with live blur-radius control
//! - `landing-releases-panel`: Releases frosted glass panel with crate rows and Cancel/Publish
//! - `landing-kibby-review`: Kibby live-theme review card with live `tw!()` editor & look swap

use std::sync::Arc;

use iced::widget::{button, text, Space};
use iss::{
    box_tw, cn, col_tw, dark_scope, define_tokens, light_scope, parse_classes, row_tw, stack_tw,
    svg_tw, theme, theme_provider, tw, IssColor, IssStyle, IssTheme, SvgLineCap, SvgLineJoin,
    SvgScene, TwExt,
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
        pub BTN_INK: IssColor = "--color-btn-ink" => IssColor::hex(0xF8FAFD);
        pub STAGE_TOP: IssColor = "--color-stage-top" => IssColor::hex(0x88C4EE);
        pub STAGE_MID: IssColor = "--color-stage-mid" => IssColor::hex(0xD4E8F8);
        pub STAGE_BOT: IssColor = "--color-stage-bot" => IssColor::hex(0xF2D8B8);
        pub ORB_A: IssColor = "--color-orb-a" => IssColor::hex(0x3B9AE1);
        pub ORB_B: IssColor = "--color-orb-b" => IssColor::hex(0xE8A04C);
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
            Self::Midnight => IssColor::from_hex_u32(0x0D1320),
            Self::Carbon => IssColor::from_hex_u32(0x111113),
            Self::Swiss => IssColor::from_hex_u32(0xF2F2F0),
            Self::Paper => IssColor::from_hex_u32(0xE8DCC6),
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
                    --color-btn-ink: #f8fafd;
                    --color-stage-top: #88c4ee;
                    --color-stage-mid: #d4e8f8;
                    --color-stage-bot: #f2d8b8;
                    --color-orb-a: #3b9ae1;
                    --color-orb-b: #e8a04c;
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
                    --color-btn-ink: #0d0e12;
                    --color-stage-top: #0d1320;
                    --color-stage-mid: #162033;
                    --color-stage-bot: #222938;
                    --color-orb-a: #4f8fcc;
                    --color-orb-b: #d69c5c;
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
                    --color-btn-ink: #111113;
                    --color-stage-top: #111113;
                    --color-stage-mid: #1d1d22;
                    --color-stage-bot: #2a271c;
                    --color-orb-a: #f5e027;
                    --color-orb-b: #94a3b8;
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
                    --color-btn-ink: #ffffff;
                    --color-stage-top: #f2f2f0;
                    --color-stage-mid: #e6e4e1;
                    --color-stage-bot: #f5dcd6;
                    --color-orb-a: #d63a24;
                    --color-orb-b: #333333;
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
                    --color-btn-ink: #faf6ec;
                    --color-stage-top: #e8dcc6;
                    --color-stage-mid: #f2e9d8;
                    --color-stage-bot: #dec49e;
                    --color-orb-a: #c27829;
                    --color-orb-b: #5c4632;
                    --color-icon-sky: #166096;
                    --color-icon-warm: #8c4f0a;
                }"#
            ),
        };
        Arc::new(t)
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

fn stage_backdrop<'a>() -> Vec<UiElement<'a>> {
    vec![
        empty_box(tw!(
            "absolute inset-0 bg-linear-to-br from-(--color-stage-top) via-(--color-stage-mid) to-(--color-stage-bot)"
        )),
        empty_box(tw!(
            "absolute -top-10 -left-10 w-[230px] h-[230px] rounded-full bg-(--color-orb-a)/55"
        )),
        empty_box(tw!(
            "absolute -bottom-12 -right-8 w-[240px] h-[240px] rounded-full bg-(--color-orb-b)/55"
        )),
        empty_box(tw!("absolute top-[42%] left-0 right-0 h-[1px] bg-(--color-ink)/15")),
        empty_box(tw!("absolute top-[64%] left-0 right-0 h-[28px] bg-(--color-brand)/20")),
    ]
}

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
    pub custom_style: Option<IssStyle>,
    pub diagnostic: String,
}

impl Default for SoftStaticDemo {
    fn default() -> Self {
        Self {
            look: LandingLook::Daylight,
            toggle_mask: HERO_TOK_ALL,
            playing: true,
            liked: true,
            elapsed_secs: 108.0, // 1:48 of 2:54 (174s)
            custom_style: None,
            diagnostic: String::new(),
        }
    }
}

impl SoftStaticDemo {
    const DURATION_SECS: f32 = 174.0;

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

    pub fn tick(&mut self, dt_ms: f32) -> bool {
        if !self.playing {
            return false;
        }
        let prev_sec = self.elapsed_secs as u32;
        self.elapsed_secs = (self.elapsed_secs + dt_ms / 1000.0) % Self::DURATION_SECS;
        (self.elapsed_secs as u32) != prev_sec
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::SoftStaticTogglePlay => self.playing = !self.playing,
            Msg::SoftStaticToggleLike => self.liked = !self.liked,
            Msg::SoftStaticStep(delta) => {
                self.elapsed_secs = (self.elapsed_secs + delta).clamp(0.0, Self::DURATION_SECS);
            }
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let m = self.toggle_mask;
        let card_style: IssStyle = if let Some(ref custom) = self.custom_style {
            custom.clone()
        } else {
            cn![
                tw!("w-full border border-(--color-ink)/15 text-(--color-ink)"),
                ((m & HERO_TOK_PAD) != 0).then(|| tw!("p-5")),
                ((m & HERO_TOK_RADIUS) != 0).then(|| tw!("rounded-3xl")),
                ((m & HERO_TOK_BG) != 0).then(|| tw!("bg-(--color-card)/75")),
                ((m & HERO_TOK_BLUR) != 0).then(|| tw!("backdrop-blur-xl")),
                ((m & HERO_TOK_SHADOW) != 0).then(|| tw!("shadow-xl")),
                ((m & HERO_TOK_SCALE) != 0).then(|| tw!("scale-105")),
            ]
            .into()
        };

        let cur_s = self.elapsed_secs.round() as u32;
        let cur_label = format!("{}:{:02}", cur_s / 60, cur_s % 60);
        let pct = ((self.elapsed_secs / Self::DURATION_SECS) * 100.0).clamp(2.0, 100.0);
        let fill_cls = format!("w-[{pct:.0}%] h-full rounded-full bg-(--color-ink)");
        let fill_style = parse_classes(&fill_cls).unwrap_or_else(|_| tw!("w-[62%] h-full rounded-full bg-(--color-ink)").into());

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

        let card = col_tw(
            vec![
                row_tw(
                    vec![
                        stack_tw(
                            vec![
                                empty_box(tw!(
                                    "absolute top-[6px] left-[6px] w-[22px] h-[22px] rounded-full bg-[#fffdf8]/85"
                                )),
                                svg_tw(
                                    album_wave_far(),
                                    tw!("absolute inset-0 w-[46px] h-[46px] fill-[#1e4d78]/25 stroke-none"),
                                )
                                .into(),
                                svg_tw(
                                    album_wave_near(),
                                    tw!("absolute inset-0 w-[46px] h-[46px] fill-[#142b47]/35 stroke-none"),
                                )
                                .into(),
                            ],
                            tw!("w-[46px] h-[46px] rounded-xl overflow-hidden shrink-0 border border-(--color-ink)/15 bg-linear-to-br from-[#86c6f4] via-[#cbe4fa] to-[#f7dfc2]"),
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
                        button(star_icon)
                            .on_press(Msg::SoftStaticToggleLike)
                            .tw(tw!(
                                "w-[30px] h-[30px] rounded-full bg-(--color-subtle) flex items-center justify-center shrink-0 cursor-pointer active:scale-95"
                            )),
                    ],
                    tw!("w-full items-center gap-3"),
                ),
                box_tw(
                    empty_box(fill_style),
                    tw!("mt-4 w-full h-1 rounded-full bg-(--color-ink)/15 overflow-hidden"),
                ),
                row_tw(
                    vec![
                        text(cur_label)
                            .tw(tw!("text-[11px] font-medium tabular-nums text-(--color-ink)/55")),
                        text("2:54")
                            .tw(tw!("text-[11px] font-medium tabular-nums text-(--color-ink)/55")),
                    ],
                    tw!("mt-1.5 w-full items-center justify-between"),
                ),
                row_tw(
                    vec![
                        button(svg_tw(
                            ico_prev(),
                            tw!("w-4 h-4 fill-(--color-ink)/70 stroke-none"),
                        ))
                        .on_press(Msg::SoftStaticStep(-15.0))
                        .tw(tw!(
                            "w-8 h-8 rounded-full flex items-center justify-center hover:bg-(--color-subtle) active:scale-95 cursor-pointer"
                        )),
                        button(play_icon)
                            .on_press(Msg::SoftStaticTogglePlay)
                            .tw(tw!(
                                "w-10 h-10 rounded-full bg-(--color-btn) shadow-md flex items-center justify-center active:scale-95 cursor-pointer"
                            )),
                        button(svg_tw(
                            ico_next(),
                            tw!("w-4 h-4 fill-(--color-ink)/70 stroke-none"),
                        ))
                        .on_press(Msg::SoftStaticStep(15.0))
                        .tw(tw!(
                            "w-8 h-8 rounded-full flex items-center justify-center hover:bg-(--color-subtle) active:scale-95 cursor-pointer"
                        )),
                    ],
                    tw!("mt-3 w-full items-center justify-center gap-3"),
                ),
            ],
            card_style,
        );

        let mut layers = stage_backdrop();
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

#[derive(Default)]
pub struct NotifDeckDemo {
    pub look: LandingLook,
    pub front_idx: usize,
    pub expanded: bool,
}

impl NotifDeckDemo {
    pub fn state_mask(&self) -> u32 {
        (self.front_idx as u32) | if self.expanded { 1 << 4 } else { 0 }
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::NotifDeckShuffle => self.front_idx = (self.front_idx + 1) % 3,
            Msg::NotifDeckToggleExpand => self.expanded = !self.expanded,
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let count_label = format!("{} of 3", self.front_idx + 1);
        let toggle_label = if self.expanded {
            "Collapse deck"
        } else {
            "Expand deck"
        };

        let render_card = |item: NotifItem, pos: usize| -> UiElement<'_> {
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
                                    text(item.app).tw(tw!("text-xs font-semibold text-(--color-ink)")),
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

            let card_tw = if self.expanded {
                match pos {
                    0 => tw!(
                        "absolute left-0 right-0 top-[2px] z-30 p-3 rounded-2xl bg-(--color-card)/85 backdrop-blur-xl border border-(--color-ink)/15 shadow-lg cursor-pointer"
                    ),
                    1 => tw!(
                        "absolute left-0 right-0 top-[76px] z-20 p-3 rounded-2xl bg-(--color-card)/85 backdrop-blur-xl border border-(--color-ink)/15 shadow-lg cursor-pointer"
                    ),
                    _ => tw!(
                        "absolute left-0 right-0 top-[150px] z-10 p-3 rounded-2xl bg-(--color-card)/85 backdrop-blur-xl border border-(--color-ink)/15 shadow-lg cursor-pointer"
                    ),
                }
            } else {
                match pos {
                    0 => tw!(
                        "absolute left-0 right-0 top-[30px] z-30 p-3.5 rounded-2xl bg-(--color-card)/80 backdrop-blur-xl border border-(--color-ink)/15 shadow-xl cursor-pointer"
                    ),
                    1 => tw!(
                        "absolute left-0 right-0 top-[62px] z-20 scale-[0.945] opacity-85 p-3.5 rounded-2xl bg-(--color-card)/80 backdrop-blur-xl border border-(--color-ink)/15 shadow-xl cursor-pointer"
                    ),
                    _ => tw!(
                        "absolute left-0 right-0 top-[92px] z-10 scale-[0.89] opacity-70 p-3.5 rounded-2xl bg-(--color-card)/80 backdrop-blur-xl border border-(--color-ink)/15 shadow-xl cursor-pointer"
                    ),
                }
            };

            button(body).on_press(Msg::NotifDeckShuffle).tw(card_tw)
        };

        // Paint back-to-front (pos 2, pos 1, pos 0)
        let deck_cards = vec![
            render_card(NOTIF_ITEMS[(self.front_idx + 2) % 3], 2),
            render_card(NOTIF_ITEMS[(self.front_idx + 1) % 3], 1),
            render_card(NOTIF_ITEMS[self.front_idx % 3], 0),
        ];

        let mut layers = stage_backdrop();
        layers.push(col_tw(
            vec![
                row_tw(
                    vec![
                        box_tw(
                            text(count_label).tw(tw!(
                                "text-[11px] font-semibold text-(--color-ink) tabular-nums"
                            )),
                            tw!("px-2.5 py-1 rounded-full bg-(--color-card)/75 backdrop-blur-md border border-(--color-ink)/15"),
                        ),
                        button(text(toggle_label).tw(tw!("text-[11px] font-semibold text-(--color-ink)")))
                            .on_press(Msg::NotifDeckToggleExpand)
                            .tw(tw!(
                                "px-2.5 py-1 rounded-full bg-(--color-card)/80 backdrop-blur-md border border-(--color-ink)/15 cursor-pointer active:scale-95"
                            )),
                    ],
                    tw!("w-full items-center justify-between z-30"),
                ),
                stack_tw(deck_cards, tw!("w-full h-[222px]")),
                row_tw(
                    vec![
                        text("Notification deck")
                            .tw(tw!("text-xs font-semibold text-(--color-ink)")),
                        text(if self.expanded { "Expanded" } else { "3 layers" })
                            .tw(tw!("text-[11px] font-medium text-(--color-ink)/60")),
                    ],
                    tw!("w-full items-center justify-between px-1"),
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
}

impl Default for GlassPassDemo {
    fn default() -> Self {
        Self {
            look: LandingLook::Daylight,
            blur_px: 24,
        }
    }
}

impl GlassPassDemo {
    pub fn blur_token_label(&self) -> String {
        match self.blur_px {
            0 => String::from("backdrop-blur-none"),
            1..=4 => String::from("backdrop-blur-xs"),
            5..=8 => String::from("backdrop-blur-sm"),
            9..=12 => String::from("backdrop-blur-md"),
            13..=16 => String::from("backdrop-blur-lg"),
            17..=24 => String::from("backdrop-blur-xl"),
            _ => format!("backdrop-blur-[{}px]", self.blur_px),
        }
    }

    pub fn update(&mut self, msg: Msg) {
        if let Msg::GlassPassSetBlur(px) = msg {
            self.blur_px = px.min(32);
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let blur_cls = if self.blur_px == 0 {
            String::from("backdrop-blur-none")
        } else {
            format!("backdrop-blur-[{}px]", self.blur_px)
        };
        let blur_style = parse_classes(&blur_cls)
            .unwrap_or_else(|_| tw!("backdrop-blur-xl").into());
        let card_style: IssStyle = cn![
            tw!("w-[340px] p-5 rounded-3xl bg-(--color-card)/70 border border-(--color-ink)/15 shadow-2xl flex flex-col gap-3.5"),
            blur_style,
        ]
        .into();

        let pct = ((self.blur_px as f32 / 32.0) * 100.0).clamp(0.0, 100.0);
        let fill_style = parse_classes(&format!("w-[{pct:.0}%] h-full rounded-full bg-(--color-brand)"))
            .unwrap_or_else(|_| tw!("w-[75%] h-full rounded-full bg-(--color-brand)").into());
        let thumb_left = (pct - 2.0).clamp(0.0, 95.0);
        let thumb_style = parse_classes(&format!(
            "absolute left-[{thumb_left:.0}%] top-0 w-4 h-4 rounded-full bg-(--color-card) border-2 border-(--color-brand) shadow-sm"
        ))
        .unwrap_or_else(|_| {
            tw!("absolute left-[73%] top-0 w-4 h-4 rounded-full bg-(--color-card) border-2 border-(--color-brand) shadow-sm").into()
        });

        let mut stage_layers = stage_backdrop();
        stage_layers.push(box_tw(
            text("ISS 0.4").tw(tw!("text-[48px] font-bold tracking-tight text-(--color-ink)/20")),
            tw!("absolute inset-0 flex items-center justify-center"),
        ));
        stage_layers.push(box_tw(
            col_tw(
                vec![
                    row_tw(
                        vec![
                            row_tw(
                                vec![
                                    svg_tw(
                                        ico_layers(),
                                        tw!("w-[13px] h-[13px] fill-none stroke-(--color-ink) stroke-[1.75]"),
                                    )
                                    .into(),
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
                card_style,
            ),
            tw!("absolute inset-0 flex items-center justify-center p-4"),
        ));

        let stop_buttons: Vec<UiElement<'_>> = [0u32, 8, 16, 24, 32]
            .into_iter()
            .map(|px| {
                button(Space::new())
                    .on_press(Msg::GlassPassSetBlur(px))
                    .tw(tw!("flex-1 h-4 cursor-pointer"))
            })
            .collect();

        let root = col_tw(
            vec![
                stack_tw(
                    stage_layers,
                    tw!("w-full flex-1 rounded-2xl overflow-hidden border border-(--color-ink)/10"),
                ),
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
                        stack_tw(
                            vec![
                                box_tw(
                                    empty_box(fill_style),
                                    tw!("absolute inset-x-0 top-[2px] h-3 rounded-full bg-(--color-subtle) border border-(--color-ink)/10 overflow-hidden"),
                                ),
                                empty_box(thumb_style),
                                row_tw(stop_buttons, tw!("absolute inset-0 items-center")),
                            ],
                            tw!("w-full h-4"),
                        ),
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
// 4. Releases Frosted Glass Panel (`landing-releases-panel`)
// ============================================================================

#[derive(Default)]
pub struct ReleasesPanelDemo {
    pub look: LandingLook,
    pub published: bool,
}

impl ReleasesPanelDemo {
    pub fn state_mask(&self) -> u32 {
        u32::from(self.published)
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::ReleasesPublish => self.published = true,
            Msg::ReleasesCancel => self.published = false,
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let crate_row = |name: &'static str, ver: &'static str, bordered: bool| {
            let row_style = if bordered {
                tw!("w-full flex items-center justify-between py-3 border-b border-(--color-ink)/10")
            } else {
                tw!("w-full flex items-center justify-between py-3")
            };
            row_tw(
                vec![
                    text(name).tw(tw!("text-sm font-medium text-(--color-ink)")),
                    text(ver).tw(tw!("text-sm text-(--color-ink)/60 tabular-nums")),
                ],
                row_style,
            )
        };

        let badge_label = if self.published { "Published" } else { "3 ready" };
        let publish_label = if self.published { "Done" } else { "Publish" };

        let mut layers = stage_backdrop();
        layers.push(box_tw(
            col_tw(
                vec![
                    row_tw(
                        vec![
                            text("Releases")
                                .tw(tw!("text-xl font-semibold text-(--color-ink)")),
                            box_tw(
                                text(badge_label)
                                    .tw(tw!("text-sm font-semibold text-(--color-on-brand)")),
                                tw!("px-3 py-1 rounded-full bg-(--color-brand)"),
                            ),
                        ],
                        tw!("w-full flex items-center justify-between px-4 pt-3 pb-4"),
                    ),
                    col_tw(
                        vec![
                            crate_row("iss", "0.4.0", true),
                            crate_row("iss-core", "0.4.0", true),
                            crate_row("iss-macros", "0.4.0", false),
                            row_tw(
                                vec![
                                    button(
                                        text("Cancel")
                                            .tw(tw!("text-sm font-semibold text-(--color-ink)/70")),
                                    )
                                    .on_press(Msg::ReleasesCancel)
                                    .tw(tw!(
                                        "px-4 py-2 rounded-xl hover:bg-(--color-ink)/10 cursor-pointer active:scale-95"
                                    )),
                                    button(
                                        text(publish_label)
                                            .tw(tw!("text-sm font-semibold text-(--color-on-brand)")),
                                    )
                                    .on_press(Msg::ReleasesPublish)
                                    .tw(tw!(
                                        "px-5 py-2 rounded-xl bg-(--color-brand) shadow-md cursor-pointer active:scale-95"
                                    )),
                                ],
                                tw!("w-full flex justify-end gap-2 pt-5"),
                            ),
                        ],
                        tw!("w-full p-5 rounded-2xl bg-(--color-card) shadow-sm"),
                    ),
                ],
                tw!("w-[424px] p-2 rounded-3xl bg-(--color-card)/70 backdrop-blur-xl border border-(--color-ink)/15 shadow-2xl"),
            ),
            tw!("absolute inset-0 flex items-center justify-center p-4"),
        ));

        wrap_look(self.look, stack_tw(layers, tw!("w-full h-full overflow-hidden")))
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
}

impl Default for KibbyReviewDemo {
    fn default() -> Self {
        let card_style = parse_classes(KIBBY_SANDBOX_START)
            .unwrap_or_else(|_| {
                tw!("w-[340px] p-6 rounded-3xl bg-(--color-card)/80 backdrop-blur-xl text-(--color-ink) shadow-xl").into()
            });
        Self {
            look: LandingLook::Daylight,
            card_style,
            diagnostic: String::new(),
            reviewed: false,
        }
    }
}

impl KibbyReviewDemo {
    pub fn state_mask(&self) -> u32 {
        (self.look as u32) | if self.reviewed { 1 << 4 } else { 0 }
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
            Msg::KibbyReviewAccept => self.reviewed = true,
            Msg::KibbyReviewLater => self.reviewed = false,
            _ => {}
        }
    }

    pub fn view(&self) -> UiElement<'_> {
        let card_style: IssStyle = cn![
            tw!("border border-(--color-ink)/10"),
            self.card_style.clone(),
        ]
        .into();

        let status_msg = if self.reviewed {
            "Review opened. All three widgets pass compile-time tw!() checks."
        } else {
            "Three widgets changed in settings.rs. Want a second look before you ship?"
        };

        let mut layers = stage_backdrop();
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
                                text("Later")
                                    .tw(tw!("text-sm font-medium text-(--color-ink)/75")),
                            )
                            .on_press(Msg::KibbyReviewLater)
                            .tw(tw!(
                                "px-3 py-1.5 rounded-xl hover:bg-(--color-ink)/10 cursor-pointer active:scale-95"
                            )),
                            button(
                                text(if self.reviewed { "Reviewed" } else { "Review" })
                                    .tw(tw!("text-sm font-semibold text-(--color-on-brand)")),
                            )
                            .on_press(Msg::KibbyReviewAccept)
                            .tw(tw!(
                                "px-4 py-2 rounded-xl bg-(--color-brand) cursor-pointer active:scale-95"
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
