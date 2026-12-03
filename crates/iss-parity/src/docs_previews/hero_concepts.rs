//! Hero Showcase widgets (Now Playing, Command Bar, Audio Mixer) and
//! Getting Started / Core Concepts real `iced_tiny_skia` renders.

use std::sync::Arc;

use iss::{IssColor, IssNodeState, IssTheme, IssThemeMode, SvgLineCap, SvgLineJoin, SvgScene, SvgShape};

use crate::fixtures::ParityNode;

use super::studio_theme::{
    studio_backdrop, studio_icon_layers, studio_icon_layout, studio_icon_lock, studio_icon_tile,
};
use super::{PreviewSpec, STAGE_BG};

const HERO_BG: IssColor = IssColor::from_hex_u32(0x111113);

fn studio_stage(foreground: ParityNode) -> ParityNode {
    ParityNode::stack(
        "w-full h-full isolate overflow-hidden bg-linear-to-br from-[#1b1714] via-[#141416] to-[#111113]",
        vec![
            // Warm vermilion / amber / sky ambient backdrop orbs rendered inside Iced
            ParityNode::empty_box(
                "absolute -top-10 -left-8 w-52 h-52 rounded-full bg-orange-600/45 blur-3xl",
            ),
            ParityNode::empty_box(
                "absolute -bottom-12 -right-6 w-52 h-52 rounded-full bg-amber-400/28 blur-3xl",
            ),
            ParityNode::empty_box(
                "absolute top-4 right-10 w-36 h-36 rounded-full bg-sky-300/18 blur-3xl",
            ),
            ParityNode::box_with(
                "absolute inset-0 flex items-center justify-center p-6",
                foreground,
            ),
        ],
    )
}

fn icon_prev() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.shapes.push(SvgShape::Polygon(vec![
        (16.5, 4.5),
        (5.5, 12.0),
        (16.5, 19.5),
    ]));
    s
}

fn icon_next() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.shapes.push(SvgShape::Polygon(vec![
        (7.5, 4.5),
        (18.5, 12.0),
        (7.5, 19.5),
    ]));
    s
}

fn icon_play() -> SvgScene {
    let mut s = SvgScene::new(24.0, 24.0);
    s.line_cap = SvgLineCap::Round;
    s.line_join = SvgLineJoin::Round;
    s.shapes.push(SvgShape::Polygon(vec![
        (7.0, 3.5),
        (21.0, 12.0),
        (7.0, 20.5),
    ]));
    s
}

fn hero_now_playing() -> PreviewSpec {
    let card = ParityNode::col(
        "w-[324px] p-[18px] gap-3.5 rounded-[18px] bg-[#141416]/72 backdrop-blur-xl shadow-2xl border border-white/10",
        vec![
            ParityNode::row(
                "w-full gap-3.5 items-center",
                vec![
                    ParityNode::empty_box(
                        "w-[52px] h-[52px] rounded-[12px] bg-linear-to-br from-orange-600 via-orange-400 to-amber-200 shadow-lg shadow-orange-600/40",
                    ),
                    ParityNode::col(
                        "flex-1 gap-0.5",
                        vec![
                            ParityNode::text("Midnight Drift", "text-[15px] font-semibold text-[#f4f4f5]"),
                            ParityNode::text(
                                "Hyprland Audio - PipeWire",
                                "text-[12px] text-[#a1a1aa]",
                            ),
                        ],
                    ),
                ],
            ),
            ParityNode::col(
                "w-full gap-1.5",
                vec![
                    ParityNode::box_with(
                        "w-full h-[5px] rounded-full bg-white/10 overflow-hidden",
                        ParityNode::empty_box(
                            "w-[62%] h-full rounded-full bg-linear-to-r from-orange-500 to-amber-300",
                        ),
                    ),
                    ParityNode::row(
                        "w-full justify-between",
                        vec![
                            ParityNode::text("2:14", "text-[10.5px] font-medium text-[#a1a1aa]"),
                            ParityNode::text("3:36", "text-[10.5px] font-medium text-[#a1a1aa]"),
                        ],
                    ),
                ],
            ),
            ParityNode::row(
                "w-full items-center justify-center gap-4 pt-0.5",
                vec![
                    ParityNode::box_with(
                        "w-[32px] h-[32px] rounded-full bg-white/10 flex items-center justify-center",
                        ParityNode::svg(icon_prev(), "w-[12px] h-[12px] fill-zinc-200"),
                    ),
                    ParityNode::box_with(
                        "w-[36px] h-[36px] rounded-full bg-white flex items-center justify-center shadow-md",
                        ParityNode::svg(icon_play(), "w-[13px] h-[13px] fill-[#141416]"),
                    ),
                    ParityNode::box_with(
                        "w-[32px] h-[32px] rounded-full bg-white/10 flex items-center justify-center",
                        ParityNode::svg(icon_next(), "w-[12px] h-[12px] fill-zinc-200"),
                    ),
                ],
            ),
        ],
    );

    PreviewSpec::custom("hero-now-playing", 460, 296, HERO_BG, studio_stage(card))
}

fn hero_command_bar() -> PreviewSpec {
    let palette = ParityNode::col(
        "w-[336px] rounded-2xl overflow-hidden bg-[#141416]/80 backdrop-blur-xl shadow-2xl border border-white/10",
        vec![
            ParityNode::row(
                "w-full px-4 py-3 bg-white/5 border-b border-white/10 items-center justify-between",
                vec![
                    ParityNode::text("backdrop-blur", "text-[13px] font-medium text-[#f4f4f5]"),
                    ParityNode::text("CYCLE", "text-[10.5px] font-medium text-[#a1a1aa]"),
                ],
            ),
            ParityNode::col(
                "w-full p-2 gap-1",
                vec![
                    ParityNode::row(
                        "w-full px-3 py-2 rounded-lg bg-orange-500/20 items-center justify-between",
                        vec![
                            ParityNode::text(
                                "Toggle Frosted Glass (On)",
                                "text-[12px] font-medium text-white",
                            ),
                            ParityNode::text("Ctrl+G", "text-[10.5px] font-medium text-[#a1a1aa]"),
                        ],
                    ),
                    ParityNode::row(
                        "w-full px-3 py-2 rounded-lg items-center justify-between",
                        vec![
                            ParityNode::text("Switch Theme (Matte Carbon)", "text-[12px] text-[#d4d4d8]"),
                            ParityNode::text("Ctrl+T", "text-[10.5px] font-medium text-[#a1a1aa]"),
                        ],
                    ),
                    ParityNode::row(
                        "w-full px-3 py-2 rounded-lg items-center justify-between",
                        vec![
                            ParityNode::text("Open Utilities", "text-[12px] text-[#d4d4d8]"),
                            ParityNode::text("Ctrl+K", "text-[10.5px] font-medium text-[#a1a1aa]"),
                        ],
                    ),
                ],
            ),
        ],
    );

    PreviewSpec::custom("hero-command-bar", 460, 296, HERO_BG, studio_stage(palette))
}

fn mixer_channel(name: &'static str, pct: &'static str, fill_cls: &'static str) -> ParityNode {
    ParityNode::col(
        "w-full gap-1.5",
        vec![
            ParityNode::row(
                "w-full items-center justify-between",
                vec![
                    ParityNode::text(name, "text-[12px] font-medium text-[#f4f4f5]"),
                    ParityNode::text(pct, "text-[11px] font-medium text-orange-300"),
                ],
            ),
            ParityNode::box_with(
                "w-full h-[7px] rounded-full bg-white/10 overflow-hidden",
                ParityNode::empty_box(fill_cls),
            ),
        ],
    )
}

fn hero_audio_mixer() -> PreviewSpec {
    let card = ParityNode::col(
        "w-[324px] p-[18px] gap-3.5 rounded-[18px] bg-[#141416]/74 backdrop-blur-xl shadow-2xl border border-white/10",
        vec![
            mixer_channel(
                "Master Output",
                "82%",
                "h-full w-[82%] rounded-full bg-linear-to-r from-orange-600 via-orange-400 to-amber-300",
            ),
            mixer_channel(
                "Spotify",
                "64%",
                "h-full w-[64%] rounded-full bg-linear-to-r from-orange-600 via-orange-400 to-amber-300",
            ),
            mixer_channel(
                "Microphone",
                "45%",
                "h-full w-[45%] rounded-full bg-linear-to-r from-orange-600 via-orange-400 to-amber-300",
            ),
        ],
    );

    PreviewSpec::custom("hero-audio-mixer", 460, 296, HERO_BG, studio_stage(card))
}

fn getting_started_vault_card() -> PreviewSpec {
    let vault = studio_backdrop(ParityNode::box_with(
        "w-full h-full p-6 flex items-center justify-center",
        ParityNode::native_container(
            "w-[412px] p-5 bg-[#151517] border border-white/10 rounded-2xl shadow-md",
            ParityNode::row(
                "w-full items-center justify-between gap-3.5",
                vec![
                    ParityNode::row(
                        "items-center gap-3",
                        vec![
                            studio_icon_tile(
                                studio_icon_lock(),
                                "w-10 h-10 rounded-xl bg-orange-500/14 border border-orange-400/25 flex items-center justify-center shadow-sm",
                                "w-[18px] h-[18px] fill-none stroke-[#fb923c] stroke-[1.8]",
                            ),
                            ParityNode::col(
                                "gap-0.5",
                                vec![
                                    ParityNode::native_text("Vault", "text-base font-bold text-[#f4f4f5]"),
                                    ParityNode::native_text(
                                        "Locked · 48 items",
                                        "text-xs text-[#a1a1aa]",
                                    ),
                                ],
                            ),
                        ],
                    ),
                    ParityNode::native_button(
                        "px-4 py-2 bg-orange-600 rounded-xl shadow-lg shadow-orange-600/30",
                        ParityNode::native_text("Unlock", "text-sm font-semibold text-white"),
                    ),
                ],
            ),
        ),
    ));
    PreviewSpec::custom("getting-started-vault-card", 520, 176, STAGE_BG, vault)
}

fn concepts_hover_focus() -> PreviewSpec {
    let btn_cls = "px-4 py-2 rounded-xl bg-orange-600 text-white border border-orange-400/30 hover:bg-orange-500 hover:shadow-lg hover:shadow-orange-500/40 focus:outline-2 focus:outline-orange-300 focus:outline-offset-2 active:scale-95 active:bg-orange-700";

    let tile = |label: &'static str, state: IssNodeState| {
        ParityNode::col(
            "flex-1 h-full p-3 gap-2.5 bg-[#151517] border border-white/8 rounded-2xl items-center justify-between",
            vec![
                ParityNode::box_with(
                    "flex-1 w-full flex items-center justify-center",
                    ParityNode::stateful_box(
                        btn_cls,
                        state,
                        ParityNode::text("Deploy", "text-xs font-semibold text-white"),
                    ),
                ),
                ParityNode::text(label, "font-mono text-[10px] font-medium text-[#fb923c]"),
            ],
        )
    };

    let root = studio_backdrop(ParityNode::row(
        "w-full h-full p-3 gap-2.5 items-stretch",
        vec![
            tile("default", IssNodeState::new()),
            tile("hover:", IssNodeState::new().hovered()),
            tile("focus:", IssNodeState::new().focused()),
            tile("active:", IssNodeState::new().active()),
        ],
    ));
    PreviewSpec::custom("concepts-hover-focus", 520, 184, STAGE_BG, root)
}

fn concepts_responsive() -> PreviewSpec {
    let responsive_card = ParityNode::flex(
        "w-full p-3 gap-2.5 flex-col md:flex-row bg-[#1c1c1f] border border-white/8 rounded-xl shadow-md items-center",
        vec![
            studio_icon_tile(
                studio_icon_layout(),
                "w-full md:w-14 h-10 md:h-14 rounded-lg bg-orange-500/15 border border-orange-400/25 flex items-center justify-center shadow-sm",
                "w-5 h-5 fill-none stroke-[#fb923c] stroke-[1.8]",
            ),
            ParityNode::col(
                "flex-1 gap-1",
                vec![
                    ParityNode::text("Adaptive Card", "text-xs font-semibold text-[#f4f4f5]"),
                    ParityNode::text("flex-col md:flex-row", "font-mono text-[10px] text-[#fb923c]"),
                ],
            ),
        ],
    );

    let root = studio_backdrop(ParityNode::row(
        "w-full h-full p-3.5 gap-3 items-stretch",
        vec![
            ParityNode::col(
                "w-[178px] h-full p-2.5 gap-2 bg-[#151517] border border-white/8 rounded-2xl justify-between",
                vec![
                    ParityNode::viewport_scope(360.0, responsive_card.clone()),
                    ParityNode::text("viewport 360px", "text-[10px] text-[#a1a1aa]"),
                ],
            ),
            ParityNode::col(
                "flex-1 h-full p-2.5 gap-2 bg-[#151517] border border-white/8 rounded-2xl justify-between",
                vec![
                    ParityNode::box_with(
                        "w-full flex-1 flex items-center",
                        ParityNode::viewport_scope(840.0, responsive_card),
                    ),
                    ParityNode::text("viewport 840px (md:)", "text-[10px] text-[#fb923c]"),
                ],
            ),
        ],
    ));
    PreviewSpec::custom("concepts-responsive", 520, 196, STAGE_BG, root)
}

fn concepts_dark_mode() -> PreviewSpec {
    let themed_card = ParityNode::col(
        "w-full p-3.5 gap-2 rounded-xl bg-white dark:bg-[#1c1c1f] border border-zinc-200 dark:border-white/8 shadow-md",
        vec![
            ParityNode::text(
                "Surface Token",
                "text-sm font-semibold text-[#171614] dark:text-[#f4f4f5]",
            ),
            ParityNode::text(
                "One style resolves both modes.",
                "text-xs text-[#6e6a63] dark:text-[#a1a1aa]",
            ),
            ParityNode::box_with(
                "px-3 py-1.5 rounded-lg bg-orange-600 dark:bg-orange-500",
                ParityNode::text("Action", "text-xs font-semibold text-white"),
            ),
        ],
    );

    let root = studio_backdrop(ParityNode::row(
        "w-full h-full p-3.5 gap-3 items-stretch",
        vec![
            ParityNode::col(
                "flex-1 h-full p-2.5 gap-2 bg-[#f7f6f3] rounded-2xl justify-between",
                vec![
                    ParityNode::ScopedTheme {
                        mode: IssThemeMode::Class,
                        is_dark: Some(false),
                        child: Box::new(themed_card.clone()),
                    },
                    ParityNode::text("light_scope", "font-mono text-[10px] font-medium text-[#171614]"),
                ],
            ),
            ParityNode::col(
                "flex-1 h-full p-2.5 gap-2 bg-[#151517] border border-white/8 rounded-2xl justify-between",
                vec![
                    ParityNode::ScopedTheme {
                        mode: IssThemeMode::Class,
                        is_dark: Some(true),
                        child: Box::new(themed_card),
                    },
                    ParityNode::text("dark_scope", "font-mono text-[10px] font-medium text-[#fb923c]"),
                ],
            ),
        ],
    ));
    PreviewSpec::custom("concepts-dark-mode", 520, 200, STAGE_BG, root)
}

fn concepts_theme_vars() -> PreviewSpec {
    let custom_theme = Arc::new(IssTheme::from_css_vars(
        "@theme { --color-brand: #ea580c; --color-highlight: #fdba74; --color-surface: #151517; --radius-card: 16px; }",
    ));

    let root = ParityNode::ThemeTokens {
        theme: custom_theme,
        child: Box::new(studio_backdrop(ParityNode::box_with(
            "w-full h-full p-4 flex items-center justify-center",
            ParityNode::row(
                "w-[464px] p-4 gap-4 bg-(--color-surface) border border-white/10 rounded-(--radius-card) shadow-md items-center justify-between",
                vec![
                    ParityNode::row(
                        "gap-3 items-center",
                        vec![
                            studio_icon_tile(
                                studio_icon_layers(),
                                "w-11 h-11 rounded-(--radius-card) bg-(--color-brand)/20 border border-(--color-brand)/45 flex items-center justify-center shadow-md",
                                "w-5 h-5 fill-none stroke-(--color-highlight) stroke-[1.8]",
                            ),
                            ParityNode::col(
                                "gap-0.5",
                                vec![
                                    ParityNode::text(
                                        "@theme Design Tokens",
                                        "text-sm font-semibold text-[#f4f4f5]",
                                    ),
                                    ParityNode::text(
                                        "--color-brand / --radius-card",
                                        "font-mono text-[11px] text-(--color-highlight)",
                                    ),
                                ],
                            ),
                        ],
                    ),
                    ParityNode::box_with(
                        "px-3.5 py-2 rounded-xl bg-(--color-brand) shadow-md",
                        ParityNode::text("Themed", "text-xs font-semibold text-white"),
                    ),
                ],
            ),
        ))),
    };
    PreviewSpec::custom("concepts-theme-vars", 520, 168, STAGE_BG, root)
}

pub fn specs() -> Vec<PreviewSpec> {
    vec![
        hero_now_playing(),
        hero_command_bar(),
        hero_audio_mixer(),
        getting_started_vault_card(),
        concepts_hover_focus(),
        concepts_responsive(),
        concepts_dark_mode(),
        concepts_theme_vars(),
    ]
}
