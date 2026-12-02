//! Real `iced_tiny_skia` `@2x` WebP poster renders for the below-the-hero landing bands:
//! - `landing-states`: Band 1 Live Variant Tracer stage
//! - `landing-glass`: Band 2 Interactive Frosted Glass, Blur & Rounded Clipping stage
//! - `landing-theme-dark`: Band 3 `dark_scope(view)` card
//! - `landing-theme-light`: Band 3 `light_scope(view)` card

use std::sync::Arc;

use iss::{IssColor, IssTheme, IssThemeMode, SvgLineCap, SvgLineJoin, SvgScene, SvgShape};

use crate::fixtures::ParityNode;

use super::PreviewSpec;

const STATES_BG: IssColor = IssColor::from_hex_u32(0x15141e);
const GLASS_BG: IssColor = IssColor::from_hex_u32(0x100f18);
const THEME_DARK_BG: IssColor = IssColor::from_hex_u32(0x15141e);
const THEME_LIGHT_BG: IssColor = IssColor::from_hex_u32(0xf5f4f9);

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

fn glass_wave_horizon() -> SvgScene {
    let mut s = SvgScene::new(1024.0, 124.0);
    s.shapes.push(SvgShape::Path(
        "M0 60 Q256 10 512 52 T1024 22 L1024 124 L0 124 Z".to_owned(),
    ));
    s
}

const WAVE_HEIGHTS: [u8; 28] = [
    26, 44, 32, 68, 84, 52, 38, 92, 76, 48, 62, 88, 70, 40, 30, 56, 78, 64, 46, 82, 58, 36, 48, 66,
    42, 30, 50, 34,
];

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

fn landing_states() -> PreviewSpec {
    let icon_badge = ParityNode::box_with(
        "w-[36px] h-[36px] rounded-[9px] bg-violet-600/16 flex items-center justify-center",
        ParityNode::svg(
            icon_layers(),
            "w-[15px] h-[15px] fill-none stroke-[#a78bfa] stroke-[1.7]",
        ),
    );

    let group_row = ParityNode::row(
        "w-full px-[18px] py-[16px] rounded-[12px] bg-[#1c1a28] items-center justify-between gap-3.5",
        vec![
            ParityNode::row(
                "items-center gap-3",
                vec![
                    icon_badge,
                    ParityNode::col(
                        "gap-0.5",
                        vec![
                            ParityNode::text(
                                "Shader Pipeline",
                                "text-[13.5px] font-medium text-[#f3f2f8]",
                            ),
                            ParityNode::text(
                                "Hover or Tab-focus this row to trace group-hover",
                                "text-[11.5px] text-[#6f6b84]",
                            ),
                        ],
                    ),
                ],
            ),
            ParityNode::svg(
                icon_chevron_right(),
                "w-[15px] h-[15px] fill-none stroke-[#6f6b84] stroke-[1.7]",
            ),
        ],
    );

    let primary_btn = ParityNode::box_with(
        "px-[18px] py-2.5 rounded-[9px] bg-violet-600 flex items-center justify-center",
        ParityNode::row(
            "items-center gap-2",
            vec![
                ParityNode::svg(
                    icon_play_outline(),
                    "w-[13px] h-[13px] fill-none stroke-white stroke-[1.7]",
                ),
                ParityNode::text(
                    "Hover, click, or focus",
                    "text-[13px] font-medium text-white",
                ),
            ],
        ),
    );

    let root = ParityNode::col(
        "w-full h-full px-6 py-5 bg-[#15141e] justify-center gap-3.5",
        vec![group_row, primary_btn],
    );

    PreviewSpec::custom("landing-states", 460, 236, STATES_BG, root)
}

fn landing_glass() -> PreviewSpec {
    let cover = ParityNode::box_with(
        "w-[52px] h-[52px] rounded-[12px] bg-linear-to-br from-[#7c3aed] via-[#c084fc] to-[#f5d0fe] flex items-center justify-center",
        ParityNode::svg(
            icon_music(),
            "w-[22px] h-[22px] fill-none stroke-[#161124] stroke-[1.8]",
        ),
    );

    let top_row = ParityNode::row(
        "w-full items-center justify-between",
        vec![
            ParityNode::row(
                "items-center gap-3.5",
                vec![
                    cover,
                    ParityNode::col(
                        "gap-0.5",
                        vec![
                            ParityNode::text(
                                "Nocturne in Violet",
                                "text-[15.5px] font-semibold text-[#f3f2f8]",
                            ),
                            ParityNode::text(
                                "Ambient Session · 24-bit FLAC",
                                "text-[12.5px] text-[#f3f2f8]/68",
                            ),
                        ],
                    ),
                ],
            ),
            ParityNode::box_with(
                "px-2.5 py-1 rounded-full bg-white/9",
                ParityNode::text("wgpu blur", "font-mono text-[11px] text-[#f3f2f8]/85"),
            ),
        ],
    );

    let wave_row = ParityNode::stack(
        "w-full h-[34px]",
        vec![
            ParityNode::box_with(
                "absolute inset-0",
                ParityNode::svg(build_waveform_svg(12, false), "w-full h-full fill-white/16"),
            ),
            ParityNode::box_with(
                "absolute inset-0",
                ParityNode::svg(build_waveform_svg(12, true), "w-full h-full fill-[#c4b5fd]"),
            ),
        ],
    );

    let foot_row = ParityNode::row(
        "w-full items-center justify-between",
        vec![
            ParityNode::text("01:48 / 04:12", "font-mono text-[11.5px] text-[#f3f2f8]/65"),
            ParityNode::row(
                "items-center gap-2",
                vec![
                    ParityNode::box_with(
                        "p-[10px] rounded-[9px] bg-white/8 flex items-center justify-center",
                        ParityNode::svg(
                            icon_skip_back(),
                            "w-[14px] h-[14px] fill-none stroke-white stroke-[1.7]",
                        ),
                    ),
                    ParityNode::box_with(
                        "p-[12px] rounded-[9px] bg-white flex items-center justify-center",
                        ParityNode::svg(
                            icon_play_outline(),
                            "w-[14px] h-[14px] fill-none stroke-[#12101a] stroke-[1.8]",
                        ),
                    ),
                    ParityNode::box_with(
                        "p-[10px] rounded-[9px] bg-white/8 flex items-center justify-center",
                        ParityNode::svg(
                            icon_skip_forward(),
                            "w-[14px] h-[14px] fill-none stroke-white stroke-[1.7]",
                        ),
                    ),
                ],
            ),
        ],
    );

    let deck = ParityNode::col(
        "w-[560px] px-[24px] py-[20px] gap-[16px] bg-[#14131e]/56 backdrop-blur-xl backdrop-saturate-150 rounded-2xl shadow-2xl",
        vec![top_row, wave_row, foot_row],
    );

    let root = ParityNode::stack(
        "w-full h-full isolate overflow-hidden bg-[#0d0c15]",
        vec![
            ParityNode::empty_box(
                "absolute inset-0 bg-radial-[at_22%_32%] from-[#7c3aed]/72 to-transparent to-68%",
            ),
            ParityNode::empty_box(
                "absolute inset-0 bg-radial-[at_76%_68%] from-[#ec4899]/52 to-transparent to-65%",
            ),
            ParityNode::empty_box(
                "absolute inset-0 bg-radial-[at_54%_18%] from-[#38bdf8]/44 to-transparent to-62%",
            ),
            ParityNode::empty_box(
                "absolute top-[30px] left-[168px] w-[140px] h-[140px] rounded-full bg-[#a78bfa]/24",
            ),
            ParityNode::empty_box(
                "absolute bottom-[20px] right-[176px] w-[156px] h-[156px] rounded-full bg-[#f5d0fe]/18",
            ),
            ParityNode::box_with(
                "absolute bottom-0 left-0 right-0 h-[124px]",
                ParityNode::svg(glass_wave_horizon(), "w-full h-full fill-[#171429]/60"),
            ),
            ParityNode::box_with(
                "absolute inset-0 flex items-center justify-center p-4",
                deck,
            ),
        ],
    );

    PreviewSpec::custom("landing-glass", 1024, 320, GLASS_BG, root)
}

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

fn landing_theme_card(name: &'static str, is_dark: bool) -> PreviewSpec {
    let accent = IssColor::from_hex_u32(0x7c3aed);
    let theme = Arc::new(
        IssTheme::new()
            .color("accent", accent)
            .color("accent-hover", IssColor::from_hex_u32(0x8b5cf6))
            .color("accent-soft-light", accent.alpha(12))
            .color("accent-soft-dark", accent.alpha(20))
            .color("accent-ink-light", IssColor::from_hex_u32(0x6d28d9))
            .color("accent-ink-dark", IssColor::from_hex_u32(0xc4b5fd)),
    );

    let (mode_icon, mode_label) = if is_dark {
        (icon_moon(), "Dark")
    } else {
        (icon_sun(), "Light")
    };

    let shared_view = ParityNode::col(
        "w-full h-full px-6 py-5 gap-3.5 bg-[#f5f4f9] dark:bg-[#15141e] justify-center",
        vec![
            ParityNode::row(
                "w-full items-center justify-between",
                vec![
                    ParityNode::row(
                        "items-center gap-1.5 text-[#161422]/58 dark:text-[#f3f2f8]/58",
                        vec![
                            ParityNode::svg(
                                mode_icon,
                                "w-[13px] h-[13px] fill-none stroke-current stroke-[1.8]",
                            ),
                            ParityNode::text(mode_label, "text-[12px] font-medium"),
                        ],
                    ),
                    ParityNode::box_with(
                        "px-2.5 py-[3px] rounded-full bg-(--color-accent-soft-light) dark:bg-(--color-accent-soft-dark)",
                        ParityNode::text(
                            "wgpu · 60 fps",
                            "font-mono text-[10.5px] font-medium text-(--color-accent-ink-light) dark:text-(--color-accent-ink-dark)",
                        ),
                    ),
                ],
            ),
            ParityNode::col(
                "w-full px-4 py-3.5 rounded-[12px] bg-white dark:bg-[#1e1c2b] shadow-sm dark:shadow-none gap-3",
                vec![
                    ParityNode::row(
                        "w-full items-center justify-between gap-3",
                        vec![
                            ParityNode::box_with(
                                "w-[38px] h-[38px] rounded-[10px] bg-(--color-accent-soft-light) dark:bg-(--color-accent-soft-dark) text-(--color-accent-ink-light) dark:text-(--color-accent-ink-dark) flex items-center justify-center",
                                ParityNode::svg(
                                    icon_cpu(),
                                    "w-[16px] h-[16px] fill-none stroke-current stroke-[1.7]",
                                ),
                            ),
                            ParityNode::col(
                                "flex-1 gap-0.5",
                                vec![
                                    ParityNode::text(
                                        "Hardware acceleration",
                                        "text-[13.5px] font-semibold text-[#161422] dark:text-[#f3f2f8]",
                                    ),
                                    ParityNode::text(
                                        "Vulkan · Metal · DX12",
                                        "text-[12px] text-[#161422]/60 dark:text-[#f3f2f8]/60",
                                    ),
                                ],
                            ),
                            ParityNode::box_with(
                                "px-3.5 py-2 rounded-[8px] bg-(--color-accent) flex items-center justify-center",
                                ParityNode::text("Enabled", "text-[12.5px] font-medium text-white"),
                            ),
                        ],
                    ),
                    ParityNode::box_with(
                        "w-full h-[5px] rounded-full bg-[#ebe8f4] dark:bg-white/8 overflow-hidden",
                        ParityNode::empty_box("w-[72%] h-full rounded-full bg-(--color-accent)"),
                    ),
                ],
            ),
        ],
    );

    let root = ParityNode::ThemeTokens {
        theme,
        child: Box::new(ParityNode::ScopedTheme {
            mode: IssThemeMode::Class,
            is_dark: Some(is_dark),
            child: Box::new(shared_view),
        }),
    };

    let bg = if is_dark {
        THEME_DARK_BG
    } else {
        THEME_LIGHT_BG
    };

    PreviewSpec::custom(name, 504, 196, bg, root)
}

pub fn specs() -> Vec<PreviewSpec> {
    vec![
        landing_states(),
        landing_glass(),
        landing_theme_card("landing-theme-dark", true),
        landing_theme_card("landing-theme-light", false),
    ]
}
