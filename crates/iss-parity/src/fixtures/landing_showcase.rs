//! Real ISS v0.4 landing-page showcase parity fixtures (all 5 hero & section components
//! across all 5 looks: Daylight Glass, Midnight, WSS Carbon, Swiss Vermilion, Archival Paper).
//!
//! Every component uses real `tw!()` + `define_tokens!` + `theme!()` class strings matching
//! the ISS website (`data/landing.ts`, `BentoPlayer`, `BentoCardStack`, `BentoDepthGlass`,
//! `Curtain`, `Looks`) with zero purple, zero green, zero em-dashes, and zero macOS chrome.

use std::sync::Arc;

use iss::{
    define_tokens, theme, tw, IssTheme, IssThemeMode, SvgLineCap, SvgLineJoin, SvgScene, TwStyle,
};

use super::{ParityFixture, ParityNode};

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

/// The 5 live landing-page themes (`data/landing.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LandingLook {
    Daylight = 0,
    Midnight = 1,
    Carbon = 2,
    Swiss = 3,
    Paper = 4,
}

impl LandingLook {
    pub const ALL: [Self; 5] = [
        Self::Daylight,
        Self::Midnight,
        Self::Carbon,
        Self::Swiss,
        Self::Paper,
    ];

    pub fn from_index(idx: usize) -> Self {
        match idx % 5 {
            0 => Self::Daylight,
            1 => Self::Midnight,
            2 => Self::Carbon,
            3 => Self::Swiss,
            _ => Self::Paper,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Daylight => "cream",
            Self::Midnight => "roki",
            Self::Carbon => "carbon",
            Self::Swiss => "swiss",
            Self::Paper => "paper",
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Midnight | Self::Carbon)
    }

    /// Builds the live `@theme` registry for this look via `theme!()`.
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

// Compile-time tw!() validation for every showcase class string (exact match with data/landing.ts).
const _VERIFY_HERO_CARD: TwStyle = tw!(
    "w-full p-5 rounded-3xl bg-(--color-card)/75 backdrop-blur-xl border border-(--color-ink)/15 shadow-xl scale-105 text-(--color-ink)"
);
const _VERIFY_DECK_CARD: TwStyle = tw!(
    "absolute left-0 right-0 p-3.5 rounded-2xl bg-(--color-card)/80 backdrop-blur-xl border border-(--color-ink)/15 shadow-xl flex items-start gap-3"
);
const _VERIFY_DEPTH_CARD: TwStyle = tw!(
    "w-[340px] p-5 rounded-3xl bg-(--color-card)/70 backdrop-blur-xl border border-(--color-ink)/15 shadow-2xl flex flex-col gap-3.5"
);
const _VERIFY_RELEASES_WIN: TwStyle = tw!(
    "w-[424px] p-2 rounded-3xl bg-(--color-card)/70 backdrop-blur-xl border border-(--color-ink)/15 shadow-2xl flex flex-col"
);
const _VERIFY_RELEASES_HEAD: TwStyle = tw!("flex items-center justify-between px-4 pt-3 pb-4");
const _VERIFY_RELEASES_PILL: TwStyle = tw!(
    "px-3 py-1 rounded-full bg-(--color-brand) text-sm font-semibold text-(--color-on-brand)"
);
const _VERIFY_RELEASES_CARD: TwStyle = tw!("p-5 rounded-2xl bg-(--color-card) shadow-sm flex flex-col");
const _VERIFY_RELEASES_ROW: TwStyle = tw!(
    "flex items-center justify-between py-3 border-b border-(--color-ink)/10"
);
const _VERIFY_RELEASES_CANCEL: TwStyle = tw!(
    "px-4 py-2 rounded-xl text-sm font-semibold text-(--color-ink)/70 hover:bg-(--color-ink)/10"
);
const _VERIFY_RELEASES_PUBLISH: TwStyle = tw!(
    "px-5 py-2 rounded-xl bg-(--color-brand) text-(--color-on-brand) text-sm font-semibold shadow-md active:scale-95"
);
const _VERIFY_KIBBY_CARD: TwStyle = tw!(
    "w-[340px] p-6 rounded-3xl bg-(--color-card)/80 backdrop-blur-xl border border-(--color-ink)/10 text-(--color-ink) shadow-xl flex flex-col"
);
const _VERIFY_KIBBY_ACCEPT: TwStyle = tw!(
    "px-4 py-2 rounded-xl bg-(--color-brand) text-(--color-on-brand) text-sm font-semibold"
);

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

/// Self-contained architectural frosted backdrop shared across all 5 looks (zero external image
/// dependencies, rich high-contrast color bands so `backdrop-blur-xl` refraction is unmistakable).
fn stage_backdrop() -> Vec<ParityNode> {
    vec![
        ParityNode::empty_box(
            "absolute inset-0 bg-linear-to-br from-(--color-stage-top) via-(--color-stage-mid) to-(--color-stage-bot)",
        ),
        ParityNode::empty_box(
            "absolute -top-10 -left-10 w-[230px] h-[230px] rounded-full bg-(--color-orb-a)/55",
        ),
        ParityNode::empty_box(
            "absolute -bottom-12 -right-8 w-[240px] h-[240px] rounded-full bg-(--color-orb-b)/55",
        ),
        ParityNode::empty_box(
            "absolute top-[42%] left-0 right-0 h-[1px] bg-(--color-ink)/15",
        ),
        ParityNode::empty_box(
            "absolute top-[64%] left-0 right-0 h-[28px] bg-(--color-brand)/20",
        ),
    ]
}

fn wrap_look(look: LandingLook, content: ParityNode) -> ParityNode {
    ParityNode::ScopedTheme {
        mode: IssThemeMode::DATA_THEME_DARK,
        is_dark: Some(look.is_dark()),
        child: Box::new(ParityNode::ThemeTokens {
            theme: look.theme(),
            child: Box::new(content),
        }),
    }
}

/// Component 1: Soft Static frosted glass music player (`BentoPlayer.astro` + `heroOrder`).
pub fn landing_soft_static() -> ParityFixture {
    landing_soft_static_with_look(LandingLook::Daylight)
}

pub fn landing_soft_static_with_look(look: LandingLook) -> ParityFixture {
    let mut layers = stage_backdrop();
    layers.push(ParityNode::box_with(
        "absolute inset-0 flex items-center justify-center p-6",
        ParityNode::box_with(
            "w-[320px]",
            ParityNode::col(
                "w-full p-5 rounded-3xl bg-(--color-card)/75 backdrop-blur-xl border border-(--color-ink)/15 shadow-xl scale-105 text-(--color-ink)",
                vec![
                    // Top row: album art + track metadata + star toggle
                    ParityNode::row(
                        "w-full items-center gap-3",
                        vec![
                            ParityNode::stack(
                                "w-[46px] h-[46px] rounded-xl overflow-hidden shrink-0 border border-(--color-ink)/15 bg-linear-to-br from-[#86c6f4] via-[#cbe4fa] to-[#f7dfc2] bg-origin-border",
                                vec![
                                    ParityNode::empty_box(
                                        "absolute top-[6px] left-[6px] w-[22px] h-[22px] rounded-full bg-[#fffdf8]/85",
                                    ),
                                    ParityNode::svg(
                                        album_wave_far(),
                                        "absolute inset-0 w-[46px] h-[46px] fill-[#1e4d78]/25 stroke-none",
                                    ),
                                    ParityNode::svg(
                                        album_wave_near(),
                                        "absolute inset-0 w-[46px] h-[46px] fill-[#142b47]/35 stroke-none",
                                    ),
                                ],
                            ),
                            ParityNode::col(
                                "flex-1 min-w-0 gap-0.5",
                                vec![
                                    ParityNode::text(
                                        "Soft Static",
                                        "text-[15px] font-semibold leading-tight text-(--color-ink)",
                                    ),
                                    ParityNode::text(
                                        "Kibby and the Iced Loops",
                                        "text-xs leading-snug text-(--color-ink)/65 truncate",
                                    ),
                                ],
                            ),
                            ParityNode::box_with(
                                "w-[30px] h-[30px] rounded-full bg-(--color-subtle) flex items-center justify-center shrink-0",
                                ParityNode::svg(
                                    ico_star(),
                                    "w-[15px] h-[15px] fill-(--color-brand) stroke-(--color-brand) stroke-[1.5]",
                                ),
                            ),
                        ],
                    ),
                    // Seek bar
                    ParityNode::box_with(
                        "mt-4 w-full h-1 rounded-full bg-(--color-ink)/15 overflow-hidden",
                        ParityNode::empty_box("w-[62%] h-full rounded-full bg-(--color-ink)"),
                    ),
                    // Timestamps
                    ParityNode::row(
                        "mt-1.5 w-full items-center justify-between",
                        vec![
                            ParityNode::text(
                                "1:48",
                                "text-[11px] font-medium tabular-nums text-(--color-ink)/55",
                            ),
                            ParityNode::text(
                                "2:54",
                                "text-[11px] font-medium tabular-nums text-(--color-ink)/55",
                            ),
                        ],
                    ),
                    // Transport controls
                    ParityNode::row(
                        "mt-3 w-full items-center justify-center gap-3",
                        vec![
                            ParityNode::box_with(
                                "w-8 h-8 rounded-full flex items-center justify-center",
                                ParityNode::svg(
                                    ico_prev(),
                                    "w-4 h-4 fill-(--color-ink)/70 stroke-none",
                                ),
                            ),
                            ParityNode::box_with(
                                "w-10 h-10 rounded-full bg-(--color-btn) shadow-md flex items-center justify-center",
                                ParityNode::svg(
                                    ico_pause(),
                                    "w-[18px] h-[18px] fill-(--color-btn-ink) stroke-none",
                                ),
                            ),
                            ParityNode::box_with(
                                "w-8 h-8 rounded-full flex items-center justify-center",
                                ParityNode::svg(
                                    ico_next(),
                                    "w-4 h-4 fill-(--color-ink)/70 stroke-none",
                                ),
                            ),
                        ],
                    ),
                ],
            ),
        ),
    ));

    ParityFixture {
        id: "landing_soft_static",
        title: "Landing (1/5): Soft Static Frosted Glass Music Player",
        width: 480,
        height: 320,
        is_dark: look.is_dark(),
        min_match_pct: 95.0,
        root: wrap_look(look, ParityNode::stack("w-full h-full overflow-hidden", layers)),
    }
}

/// Component 2: Notification deck 3-layer frosted glass card stack (`BentoCardStack.astro`).
pub fn landing_notif_deck() -> ParityFixture {
    landing_notif_deck_with_look(LandingLook::Daylight)
}

pub fn landing_notif_deck_with_look(look: LandingLook) -> ParityFixture {
    let mut layers = stage_backdrop();
    layers.push(ParityNode::col(
        "absolute inset-0 p-4 justify-between",
        vec![
            // Top bar: count badge + Expand deck pill
            ParityNode::row(
                "w-full items-center justify-between z-30",
                vec![
                    ParityNode::box_with(
                        "px-2.5 py-1 rounded-full bg-(--color-card)/75 backdrop-blur-md border border-(--color-ink)/15",
                        ParityNode::text(
                            "1 of 3",
                            "text-[11px] font-semibold text-(--color-ink) tabular-nums",
                        ),
                    ),
                    ParityNode::box_with(
                        "px-2.5 py-1 rounded-full bg-(--color-card)/80 backdrop-blur-md border border-(--color-ink)/15",
                        ParityNode::text(
                            "Expand deck",
                            "text-[11px] font-semibold text-(--color-ink)",
                        ),
                    ),
                ],
            ),
            // 3 stacked frosted notification cards in Z-depth
            ParityNode::stack(
                "w-full h-[212px]",
                vec![
                    // Card 2 (back, z-10)
                    ParityNode::row(
                        "absolute left-0 right-0 top-[92px] z-10 scale-[0.89] opacity-70 p-3.5 rounded-2xl bg-(--color-card)/80 backdrop-blur-xl border border-(--color-ink)/15 shadow-xl items-start gap-3",
                        vec![
                            ParityNode::box_with(
                                "w-8 h-8 rounded-[10px] bg-(--color-ink)/10 flex items-center justify-center shrink-0",
                                ParityNode::svg(
                                    ico_terminal(),
                                    "w-[15px] h-[15px] fill-none stroke-(--color-ink) stroke-[1.75]",
                                ),
                            ),
                            ParityNode::col(
                                "flex-1 min-w-0 gap-0.5",
                                vec![
                                    ParityNode::row(
                                        "w-full items-center justify-between gap-2",
                                        vec![
                                            ParityNode::text(
                                                "Cargo Check",
                                                "text-xs font-semibold text-(--color-ink)",
                                            ),
                                            ParityNode::text(
                                                "38m",
                                                "text-[11px] text-(--color-ink)/55 tabular-nums",
                                            ),
                                        ],
                                    ),
                                    ParityNode::text(
                                        "iss-core verified in 0.42s",
                                        "text-xs font-semibold text-(--color-ink) truncate",
                                    ),
                                    ParityNode::text(
                                        "184 utility pages parsed with 0 warnings.",
                                        "text-[11px] text-(--color-ink)/65 truncate",
                                    ),
                                ],
                            ),
                        ],
                    ),
                    // Card 1 (middle, z-20)
                    ParityNode::row(
                        "absolute left-0 right-0 top-[62px] z-20 scale-[0.945] opacity-85 p-3.5 rounded-2xl bg-(--color-card)/80 backdrop-blur-xl border border-(--color-ink)/15 shadow-xl items-start gap-3",
                        vec![
                            ParityNode::box_with(
                                "w-8 h-8 rounded-[10px] bg-[#e0983a]/15 flex items-center justify-center shrink-0",
                                ParityNode::svg(
                                    ico_lock(),
                                    "w-[15px] h-[15px] fill-none stroke-(--color-icon-warm) stroke-[1.75]",
                                ),
                            ),
                            ParityNode::col(
                                "flex-1 min-w-0 gap-0.5",
                                vec![
                                    ParityNode::row(
                                        "w-full items-center justify-between gap-2",
                                        vec![
                                            ParityNode::text(
                                                "WSS Vault",
                                                "text-xs font-semibold text-(--color-ink)",
                                            ),
                                            ParityNode::text(
                                                "14m",
                                                "text-[11px] text-(--color-ink)/55 tabular-nums",
                                            ),
                                        ],
                                    ),
                                    ParityNode::text(
                                        "Zero-knowledge backup synced",
                                        "text-xs font-semibold text-(--color-ink) truncate",
                                    ),
                                    ParityNode::text(
                                        "2 devices up to date with local keyfile.",
                                        "text-[11px] text-(--color-ink)/65 truncate",
                                    ),
                                ],
                            ),
                        ],
                    ),
                    // Card 0 (front, z-30)
                    ParityNode::row(
                        "absolute left-0 right-0 top-[30px] z-30 p-3.5 rounded-2xl bg-(--color-card)/80 backdrop-blur-xl border border-(--color-ink)/15 shadow-xl items-start gap-3",
                        vec![
                            ParityNode::box_with(
                                "w-8 h-8 rounded-[10px] bg-[#1e78b8]/15 flex items-center justify-center shrink-0",
                                ParityNode::svg(
                                    ico_inbox(),
                                    "w-[15px] h-[15px] fill-none stroke-(--color-icon-sky) stroke-[1.75]",
                                ),
                            ),
                            ParityNode::col(
                                "flex-1 min-w-0 gap-0.5",
                                vec![
                                    ParityNode::row(
                                        "w-full items-center justify-between gap-2",
                                        vec![
                                            ParityNode::text(
                                                "Junco Mail",
                                                "text-xs font-semibold text-(--color-ink)",
                                            ),
                                            ParityNode::text(
                                                "2m",
                                                "text-[11px] text-(--color-ink)/55 tabular-nums",
                                            ),
                                        ],
                                    ),
                                    ParityNode::text(
                                        "Phase 1 Chromium diffs attached",
                                        "text-xs font-semibold text-(--color-ink) truncate",
                                    ),
                                    ParityNode::text(
                                        "All four wgpu and tiny-skia suites are ready.",
                                        "text-[11px] text-(--color-ink)/65 truncate",
                                    ),
                                ],
                            ),
                        ],
                    ),
                ],
            ),
            // Footer
            ParityNode::row(
                "w-full items-center justify-between px-1",
                vec![
                    ParityNode::text(
                        "Notification deck",
                        "text-xs font-semibold text-(--color-ink)",
                    ),
                    ParityNode::text(
                        "3 layers",
                        "text-[11px] font-medium text-(--color-ink)/60",
                    ),
                ],
            ),
        ],
    ));

    ParityFixture {
        id: "landing_notif_deck",
        title: "Landing (2/5): Notification Deck 3-Layer Frosted Stack",
        width: 480,
        height: 340,
        is_dark: look.is_dark(),
        min_match_pct: 94.0,
        root: wrap_look(look, ParityNode::stack("w-full h-full overflow-hidden", layers)),
    }
}

/// Component 3: Backdrop blur frosted glass pass card (`BentoDepthGlass.astro`).
pub fn landing_glass_pass() -> ParityFixture {
    landing_glass_pass_with_look(LandingLook::Daylight)
}

pub fn landing_glass_pass_with_look(look: LandingLook) -> ParityFixture {
    let mut stage_layers = stage_backdrop();
    stage_layers.push(ParityNode::box_with(
        "absolute inset-0 flex items-center justify-center",
        ParityNode::text(
            "ISS 0.4",
            "text-[48px] font-bold tracking-tight text-(--color-ink)/20",
        ),
    ));
    stage_layers.push(ParityNode::box_with(
        "absolute inset-0 flex items-center justify-center p-4",
        ParityNode::col(
            "w-[340px] p-5 rounded-3xl bg-(--color-card)/70 backdrop-blur-xl border border-(--color-ink)/15 shadow-2xl gap-3.5",
            vec![
                ParityNode::row(
                    "w-full items-center justify-between",
                    vec![
                        ParityNode::row(
                            "px-2.5 py-1 rounded-full bg-(--color-subtle) border border-(--color-ink)/10 items-center gap-1.5",
                            vec![
                                ParityNode::svg(
                                    ico_layers(),
                                    "w-[13px] h-[13px] fill-none stroke-(--color-ink) stroke-[1.75]",
                                ),
                                ParityNode::text(
                                    "Backdrop blur",
                                    "text-[11px] font-semibold text-(--color-ink)",
                                ),
                            ],
                        ),
                        ParityNode::box_with(
                            "w-6 h-6 rounded-full bg-(--color-btn) flex items-center justify-center",
                            ParityNode::svg(
                                ico_check(),
                                "w-3 h-3 fill-none stroke-(--color-btn-ink) stroke-[2]",
                            ),
                        ),
                    ],
                ),
                ParityNode::col(
                    "w-full gap-0.5",
                    vec![
                        ParityNode::text(
                            "184 / 184",
                            "text-2xl font-bold leading-tight tracking-tight text-(--color-ink) tabular-nums",
                        ),
                        ParityNode::text(
                            "Tailwind v4 utilities verified",
                            "text-xs text-(--color-ink)/65",
                        ),
                    ],
                ),
                ParityNode::row(
                    "w-full pt-2.5 border-t border-(--color-ink)/10 items-center justify-between",
                    vec![
                        ParityNode::text(
                            "Compile-time",
                            "text-[11px] font-semibold text-(--color-ink)/55",
                        ),
                        ParityNode::text(
                            "tw!() checked",
                            "text-[11px] font-semibold text-(--color-ink)/55",
                        ),
                    ],
                ),
            ],
        ),
    ));

    let root = ParityNode::col(
        "w-full h-full p-3 gap-3 bg-(--color-card) items-stretch",
        vec![
            ParityNode::stack(
                "w-full flex-1 rounded-2xl overflow-hidden border border-(--color-ink)/10",
                stage_layers,
            ),
            // Optical blur scrubber readout
            ParityNode::col(
                "w-full px-2 pb-1 gap-2",
                vec![
                    ParityNode::row(
                        "w-full items-center gap-2",
                        vec![
                            ParityNode::text(
                                "Optical blur",
                                "text-xs font-semibold text-(--color-ink)",
                            ),
                            ParityNode::NativeText {
                                content: "backdrop-blur-xl",
                                classes: "flex-1 font-mono text-[11px] text-(--color-brand)",
                            },
                            ParityNode::text(
                                "24px",
                                "text-xs font-semibold text-(--color-ink) tabular-nums",
                            ),
                        ],
                    ),
                    ParityNode::stack(
                        "w-full h-4",
                        vec![
                            ParityNode::box_with(
                                "absolute inset-x-0 top-[2px] h-3 rounded-full bg-(--color-subtle) border border-(--color-ink)/10 overflow-hidden",
                                ParityNode::empty_box(
                                    "w-[75%] h-full rounded-full bg-(--color-brand)",
                                ),
                            ),
                            ParityNode::empty_box(
                                "absolute left-[73%] top-0 w-4 h-4 rounded-full bg-(--color-card) border-2 border-(--color-brand) shadow-sm",
                            ),
                        ],
                    ),
                ],
            ),
        ],
    );

    ParityFixture {
        id: "landing_glass_pass",
        title: "Landing (3/5): Backdrop Blur Frosted Glass Pass Card",
        width: 480,
        height: 320,
        is_dark: look.is_dark(),
        min_match_pct: 95.0,
        root: wrap_look(look, root),
    }
}

/// Component 4: Releases frosted glass panel (`Curtain.astro` + `xray`).
pub fn landing_releases_panel() -> ParityFixture {
    landing_releases_panel_with_look(LandingLook::Daylight)
}

pub fn landing_releases_panel_with_look(look: LandingLook) -> ParityFixture {
    let crate_row = |name: &'static str, ver: &'static str, bordered: bool| {
        let cls = if bordered {
            "w-full flex items-center justify-between py-3 border-b border-(--color-ink)/10"
        } else {
            "w-full flex items-center justify-between py-3"
        };
        ParityNode::row(
            cls,
            vec![
                ParityNode::text(name, "text-sm font-medium text-(--color-ink)"),
                ParityNode::text(ver, "text-sm text-(--color-ink)/60 tabular-nums"),
            ],
        )
    };

    let mut layers = stage_backdrop();
    layers.push(ParityNode::box_with(
        "absolute inset-0 flex items-center justify-center p-4",
        ParityNode::col(
            "w-[424px] p-2 rounded-3xl bg-(--color-card)/70 backdrop-blur-xl border border-(--color-ink)/15 shadow-2xl",
            vec![
                ParityNode::row(
                    "w-full flex items-center justify-between px-4 pt-3 pb-4",
                    vec![
                        ParityNode::text("Releases", "text-xl font-semibold text-(--color-ink)"),
                        ParityNode::box_with(
                            "px-3 py-1 rounded-full bg-(--color-brand)",
                            ParityNode::text(
                                "3 ready",
                                "text-sm font-semibold text-(--color-on-brand)",
                            ),
                        ),
                    ],
                ),
                ParityNode::col(
                    "w-full p-5 rounded-2xl bg-(--color-card) shadow-sm",
                    vec![
                        crate_row("iss", "0.4.0", true),
                        crate_row("iss-core", "0.4.0", true),
                        crate_row("iss-macros", "0.4.0", false),
                        ParityNode::row(
                            "w-full flex justify-end gap-2 pt-5",
                            vec![
                                ParityNode::box_with(
                                    "px-4 py-2 rounded-xl",
                                    ParityNode::text(
                                        "Cancel",
                                        "text-sm font-semibold text-(--color-ink)/70",
                                    ),
                                ),
                                ParityNode::box_with(
                                    "px-5 py-2 rounded-xl bg-(--color-brand) shadow-md",
                                    ParityNode::text(
                                        "Publish",
                                        "text-sm font-semibold text-(--color-on-brand)",
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    ));

    ParityFixture {
        id: "landing_releases_panel",
        title: "Landing (4/5): Releases Frosted Glass Panel",
        width: 480,
        height: 360,
        is_dark: look.is_dark(),
        min_match_pct: 95.0,
        root: wrap_look(look, ParityNode::stack("w-full h-full overflow-hidden", layers)),
    }
}

/// Component 5: Kibby live-theme review card over backdrop (`Looks.astro` + `sandboxStart`).
pub fn landing_kibby_review() -> ParityFixture {
    landing_kibby_review_with_look(LandingLook::Daylight)
}

pub fn landing_kibby_review_with_look(look: LandingLook) -> ParityFixture {
    let mut layers = stage_backdrop();
    layers.push(ParityNode::box_with(
        "absolute inset-0 flex items-center justify-center p-6",
        ParityNode::col(
            "w-[340px] p-6 rounded-3xl bg-(--color-card)/80 backdrop-blur-xl border border-(--color-ink)/10 text-(--color-ink) shadow-xl",
            vec![
                ParityNode::row(
                    "w-full items-center gap-3",
                    vec![
                        ParityNode::box_with(
                            "w-9 h-9 rounded-full bg-(--color-brand) flex items-center justify-center shrink-0",
                            ParityNode::text(
                                "K",
                                "text-sm font-bold text-(--color-on-brand)",
                            ),
                        ),
                        ParityNode::col(
                            "flex-1 min-w-0",
                            vec![
                                ParityNode::text(
                                    "Kibby",
                                    "text-[15px] font-semibold leading-snug text-(--color-ink)",
                                ),
                                ParityNode::text(
                                    "wants to review your tw! strings",
                                    "text-xs leading-snug text-(--color-ink)/70",
                                ),
                            ],
                        ),
                    ],
                ),
                ParityNode::NativeText {
                    content: "Three widgets changed in settings.rs. Want a second look before you ship?",
                    classes: "mt-3.5 text-sm leading-relaxed text-(--color-ink)/85",
                },
                ParityNode::row(
                    "mt-4 w-full items-center justify-end gap-2.5",
                    vec![
                        ParityNode::box_with(
                            "px-3 py-1.5 rounded-xl",
                            ParityNode::text(
                                "Later",
                                "text-sm font-medium text-(--color-ink)/75",
                            ),
                        ),
                        ParityNode::box_with(
                            "px-4 py-2 rounded-xl bg-(--color-brand)",
                            ParityNode::text(
                                "Review",
                                "text-sm font-semibold text-(--color-on-brand)",
                            ),
                        ),
                    ],
                ),
            ],
        ),
    ));

    ParityFixture {
        id: "landing_kibby_review",
        title: "Landing (5/5): Kibby Live-Theme Review Card",
        width: 480,
        height: 320,
        is_dark: look.is_dark(),
        min_match_pct: 95.0,
        root: wrap_look(look, ParityNode::stack("w-full h-full overflow-hidden", layers)),
    }
}

/// Returns all 5 real landing-page showcase parity fixtures in presentation order.
pub fn landing_showcase_fixtures() -> [ParityFixture; 5] {
    [
        landing_soft_static(),
        landing_notif_deck(),
        landing_glass_pass(),
        landing_releases_panel(),
        landing_kibby_review(),
    ]
}
