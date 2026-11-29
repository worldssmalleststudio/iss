//! 6 Tailwind CSS v4 documentation parity fixtures (Pages 1–6).
//!
//! Each fixture is expressed once via [`ParityNode`] using canonical Tailwind CSS v4 utility
//! classes and renders identically into BOTH:
//! - an Iced widget tree (`iss::box_tw`, `iss::row_tw`, `iss::col_tw`, `iss::text_tw`, `iss::button_tw`)
//! - an HTML document using `iss_core::parse_classes(classes).unwrap().to_inline_css()`

use iced::widget::Space;
use iced::{Element, Theme};
use iss::{box_tw, button_tw, col_tw, row_tw, text_tw, IssColor};

pub type ParityElement = Element<'static, (), Theme, iced_tiny_skia::Renderer>;

/// Viewport dimensions shared by headless Chromium and `iced_tiny_skia`.
pub const VIEWPORT_WIDTH: u32 = 480;
pub const VIEWPORT_HEIGHT: u32 = 320;

/// Root canvas background (`zinc-950`: `#09090b`).
pub const CANVAS_BG: IssColor = IssColor::from_hex_u32(0x09090b);

/// Declarative UI tree rendered to both Iced and HTML from identical Tailwind v4 classes.
pub enum ParityNode {
    /// Empty or single-child box (`box_tw`).
    Box {
        classes: &'static str,
        child: Option<Box<ParityNode>>,
    },
    /// Horizontal flex row (`row_tw`).
    Row {
        classes: &'static str,
        children: Vec<ParityNode>,
    },
    /// Vertical flex column (`col_tw`).
    Col {
        classes: &'static str,
        children: Vec<ParityNode>,
    },
    /// Styled text (`text_tw`).
    Text {
        content: &'static str,
        classes: &'static str,
    },
    /// Styled button (`button_tw`).
    Button {
        classes: &'static str,
        child: Box<ParityNode>,
    },
}

impl ParityNode {
    pub fn empty_box(classes: &'static str) -> Self {
        Self::Box {
            classes,
            child: None,
        }
    }

    pub fn box_with(classes: &'static str, child: ParityNode) -> Self {
        Self::Box {
            classes,
            child: Some(Box::new(child)),
        }
    }

    pub fn row(classes: &'static str, children: Vec<ParityNode>) -> Self {
        Self::Row { classes, children }
    }

    pub fn col(classes: &'static str, children: Vec<ParityNode>) -> Self {
        Self::Col { classes, children }
    }

    pub fn text(content: &'static str, classes: &'static str) -> Self {
        Self::Text { content, classes }
    }

    pub fn button(classes: &'static str, child: ParityNode) -> Self {
        Self::Button {
            classes,
            child: Box::new(child),
        }
    }

    /// Converts this fixture node into an Iced widget tree via `iss`.
    pub fn to_iced(&self) -> ParityElement {
        match self {
            Self::Box { classes, child } => {
                let inner: ParityElement = match child {
                    Some(c) => c.to_iced(),
                    None => Space::new(0, 0).into(),
                };
                box_tw(inner, *classes)
            }
            Self::Row { classes, children } => {
                let elems: Vec<ParityElement> = children.iter().map(Self::to_iced).collect();
                row_tw(elems, *classes)
            }
            Self::Col { classes, children } => {
                let elems: Vec<ParityElement> = children.iter().map(Self::to_iced).collect();
                col_tw(elems, *classes)
            }
            Self::Text { content, classes } => text_tw(*content, *classes).into(),
            Self::Button { classes, child } => button_tw(child.to_iced(), *classes).on_press(()).into(),
        }
    }

    /// Emits exact HTML markup styled by `iss_core::parse_classes(classes).to_inline_css()`.
    pub fn to_html(&self) -> String {
        match self {
            Self::Box { classes, child } => {
                let style = iss_core::parse_classes(classes).expect("valid fixture classes");
                let mut css = String::from("display: flex; align-items: flex-start; justify-content: flex-start;");
                if style.width.is_none() && !style.flex_grow {
                    css.push_str(" width: fit-content;");
                }
                if style.height.is_none() {
                    css.push_str(" height: fit-content;");
                }
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let inner = child.as_deref().map_or_else(String::new, Self::to_html);
                format!(r#"<div style="{css}">{inner}</div>"#)
            }
            Self::Row { classes, children } => {
                let style = iss_core::parse_classes(classes).expect("valid fixture classes");
                let mut css = String::from("display: flex; flex-direction: row; align-items: flex-start;");
                if style.width.is_none() && !style.flex_grow {
                    css.push_str(" width: fit-content;");
                }
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let inner: String = children.iter().map(Self::to_html).collect();
                format!(r#"<div style="{css}">{inner}</div>"#)
            }
            Self::Col { classes, children } => {
                let style = iss_core::parse_classes(classes).expect("valid fixture classes");
                let mut css = String::from("display: flex; flex-direction: column; align-items: flex-start;");
                if style.width.is_none() && !style.flex_grow {
                    css.push_str(" width: fit-content;");
                }
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let inner: String = children.iter().map(Self::to_html).collect();
                format!(r#"<div style="{css}">{inner}</div>"#)
            }
            Self::Text { content, classes } => {
                let style = iss_core::parse_classes(classes).expect("valid fixture classes");
                let mut css = String::from("display: block; white-space: pre;");
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                format!(r#"<span style="{css}">{content}</span>"#)
            }
            Self::Button { classes, child } => {
                let style = iss_core::parse_classes(classes).expect("valid fixture classes");
                let mut css = String::from(
                    "appearance: none; border: 0; padding: 0; background: transparent; \
                     font: inherit; color: inherit; display: inline-flex; align-items: flex-start;",
                );
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let inner = child.to_html();
                format!(r#"<button type="button" style="{css}">{inner}</button>"#)
            }
        }
    }

    /// Wraps the rendered fixture HTML in a full deterministic `480×320` document.
    pub fn to_html_document(&self) -> String {
        let body = self.to_html();
        let bg = CANVAS_BG.to_css();
        format!(
            r#"<!doctype html>
<html>
<head>
<meta charset="utf-8">
<style>
*, *::before, *::after {{
  box-sizing: border-box;
  margin: 0;
  padding: 0;
}}
html, body {{
  width: {VIEWPORT_WIDTH}px;
  height: {VIEWPORT_HEIGHT}px;
  overflow: hidden;
  background-color: {bg};
  color: #ffffff;
  font-family: sans-serif;
  font-size: 16px;
  line-height: 1.3;
  -webkit-font-smoothing: antialiased;
}}
</style>
</head>
<body>{body}</body>
</html>
"#
        )
    }
}

/// Definition of a parity page fixture with its minimum required match threshold.
pub struct ParityFixture {
    pub id: &'static str,
    pub title: &'static str,
    pub min_match_pct: f64,
    pub root: ParityNode,
}

/// Returns all 6 Tailwind CSS v4 Docs parity fixtures.
pub fn all_fixtures() -> Vec<ParityFixture> {
    vec![
        page_01_spacing(),
        page_02_sizing(),
        page_03_flexbox(),
        page_04_backgrounds_colors(),
        page_05_borders_radius(),
        page_06_card_component(),
    ]
}

/// Page 1 — Spacing: nested boxes with `p-4`, `px-6 py-3`, `pt-2 pb-4 pl-6 pr-2`, `gap-4`.
pub fn page_01_spacing() -> ParityFixture {
    ParityFixture {
        id: "page_01_spacing",
        title: "Page 1 — Spacing (`p-*`, `px-*`, `py-*`, `pt/pr/pb/pl-*`, `gap-*`)",
        min_match_pct: 98.5,
        root: ParityNode::col(
            "w-full h-full p-4 gap-4 bg-zinc-950",
            vec![
                ParityNode::box_with(
                    "p-4 bg-zinc-800",
                    ParityNode::empty_box("w-48 h-10 bg-sky-500"),
                ),
                ParityNode::row(
                    "gap-4",
                    vec![
                        ParityNode::box_with(
                            "px-6 py-3 bg-zinc-800",
                            ParityNode::empty_box("w-24 h-12 bg-emerald-500"),
                        ),
                        ParityNode::box_with(
                            "pt-2 pb-4 pl-6 pr-2 bg-zinc-800",
                            ParityNode::empty_box("w-28 h-12 bg-amber-400"),
                        ),
                    ],
                ),
                ParityNode::row(
                    "p-3 gap-4 bg-zinc-900",
                    vec![
                        ParityNode::empty_box("w-20 h-14 bg-indigo-500"),
                        ParityNode::empty_box("w-20 h-14 bg-rose-500"),
                        ParityNode::empty_box("w-20 h-14 bg-teal-400"),
                    ],
                ),
            ],
        ),
    }
}

/// Page 2 — Sizing: `w-32 h-16`, `size-20`, `w-1/2`, `w-full`, `w-[180px] h-[44px]`.
pub fn page_02_sizing() -> ParityFixture {
    ParityFixture {
        id: "page_02_sizing",
        title: "Page 2 — Sizing (`w-*`, `h-*`, `size-*`, `w-1/2`, `w-full`, arbitrary px)",
        min_match_pct: 98.5,
        root: ParityNode::col(
            "w-full h-full p-4 gap-3 bg-zinc-950",
            vec![
                ParityNode::row(
                    "gap-3 items-start",
                    vec![
                        ParityNode::empty_box("w-32 h-16 bg-blue-500"),
                        ParityNode::empty_box("size-20 bg-emerald-500"),
                        ParityNode::empty_box("w-[180px] h-[44px] bg-[#F5E027]"),
                    ],
                ),
                ParityNode::empty_box("w-1/2 h-12 bg-violet-500"),
                ParityNode::empty_box("w-3/4 h-10 bg-rose-500"),
                ParityNode::empty_box("w-full h-12 bg-zinc-800"),
            ],
        ),
    }
}

/// Page 3 — Flexbox & Alignment: `flex-row items-center justify-between gap-3`, `flex-col items-end gap-2`, `flex-1`.
pub fn page_03_flexbox() -> ParityFixture {
    ParityFixture {
        id: "page_03_flexbox",
        title: "Page 3 — Flexbox (`flex-row`, `flex-col`, `items-*`, `justify-*`, `flex-1`)",
        min_match_pct: 98.5,
        root: ParityNode::col(
            "w-full h-full p-4 gap-3 bg-zinc-950",
            vec![
                ParityNode::row(
                    "w-full h-16 px-3 gap-3 items-center justify-between bg-zinc-900",
                    vec![
                        ParityNode::empty_box("w-16 h-8 bg-sky-500"),
                        ParityNode::empty_box("w-20 h-12 bg-amber-400"),
                        ParityNode::empty_box("w-16 h-6 bg-emerald-500"),
                    ],
                ),
                ParityNode::row(
                    "w-full h-14 px-3 gap-3 items-center bg-zinc-900",
                    vec![
                        ParityNode::empty_box("w-16 h-8 bg-rose-500"),
                        ParityNode::empty_box("flex-1 h-8 bg-[#F5E027]"),
                        ParityNode::empty_box("w-20 h-8 bg-indigo-500"),
                    ],
                ),
                ParityNode::col(
                    "w-full p-3 gap-2 items-end bg-zinc-900",
                    vec![
                        ParityNode::empty_box("w-40 h-6 bg-cyan-500"),
                        ParityNode::empty_box("w-28 h-6 bg-fuchsia-500"),
                        ParityNode::empty_box("w-56 h-6 bg-lime-400"),
                    ],
                ),
            ],
        ),
    }
}

/// Page 4 — Backgrounds & Colors: full color grid including `/opacity` and arbitrary hex.
pub fn page_04_backgrounds_colors() -> ParityFixture {
    ParityFixture {
        id: "page_04_backgrounds_colors",
        title: "Page 4 — Backgrounds & Colors (palette, `/opacity`, arbitrary hex)",
        min_match_pct: 98.5,
        root: ParityNode::col(
            "w-full h-full p-4 gap-3 bg-zinc-950",
            vec![
                ParityNode::row(
                    "gap-3",
                    vec![
                        ParityNode::empty_box("w-20 h-14 bg-zinc-900"),
                        ParityNode::empty_box("w-20 h-14 bg-sky-500"),
                        ParityNode::empty_box("w-20 h-14 bg-emerald-500/50"),
                        ParityNode::empty_box("w-20 h-14 bg-[#F5E027]"),
                        ParityNode::empty_box("w-20 h-14 bg-rose-600"),
                    ],
                ),
                ParityNode::row(
                    "gap-3",
                    vec![
                        ParityNode::empty_box("w-20 h-14 bg-slate-700"),
                        ParityNode::empty_box("w-20 h-14 bg-indigo-500"),
                        ParityNode::empty_box("w-20 h-14 bg-amber-400"),
                        ParityNode::empty_box("w-20 h-14 bg-purple-600"),
                        ParityNode::empty_box("w-20 h-14 bg-teal-500"),
                    ],
                ),
                ParityNode::row(
                    "gap-3",
                    vec![
                        ParityNode::empty_box("w-20 h-14 bg-white/10"),
                        ParityNode::empty_box("w-20 h-14 bg-orange-500/75"),
                        ParityNode::empty_box("w-20 h-14 bg-cyan-400/40"),
                        ParityNode::empty_box("w-20 h-14 bg-pink-500"),
                        ParityNode::empty_box("w-20 h-14 bg-lime-500 opacity-50"),
                    ],
                ),
                ParityNode::row(
                    "gap-3",
                    vec![
                        ParityNode::empty_box("w-20 h-14 bg-neutral-800"),
                        ParityNode::empty_box("w-20 h-14 bg-red-500"),
                        ParityNode::empty_box("w-20 h-14 bg-yellow-300"),
                        ParityNode::empty_box("w-20 h-14 bg-violet-500"),
                        ParityNode::empty_box("w-20 h-14 bg-white"),
                    ],
                ),
            ],
        ),
    }
}

/// Page 5 — Borders & Border Radius: `border`, `border-2 border-zinc-700`, `rounded-md`,
/// `rounded-xl`, `rounded-2xl`, `rounded-full`, `rounded-[10px]`.
pub fn page_05_borders_radius() -> ParityFixture {
    ParityFixture {
        id: "page_05_borders_radius",
        title: "Page 5 — Borders & Radius (`border-*`, `rounded-*`, `rounded-full`, arbitrary)",
        min_match_pct: 98.5,
        root: ParityNode::col(
            "w-full h-full p-4 gap-4 bg-zinc-950",
            vec![
                ParityNode::row(
                    "gap-4 items-center",
                    vec![
                        ParityNode::empty_box("w-24 h-16 bg-zinc-900 border border-zinc-600 rounded-none"),
                        ParityNode::empty_box("w-24 h-16 bg-zinc-900 border-2 border-zinc-700 rounded-md"),
                        ParityNode::empty_box("w-24 h-16 bg-zinc-900 border-2 border-sky-500 rounded-xl"),
                        ParityNode::empty_box("w-24 h-16 bg-zinc-900 border-4 border-emerald-500 rounded-2xl"),
                    ],
                ),
                ParityNode::row(
                    "gap-4 items-center",
                    vec![
                        ParityNode::empty_box("size-16 bg-[#F5E027] border-2 border-zinc-900 rounded-full"),
                        ParityNode::empty_box("w-32 h-16 bg-indigo-600 border border-indigo-300 rounded-full"),
                        ParityNode::empty_box("w-28 h-16 bg-zinc-800 border-2 border-[#F5E027] rounded-[10px]"),
                        ParityNode::empty_box("w-24 h-16 bg-rose-950 border border-rose-500 rounded-sm"),
                    ],
                ),
                ParityNode::box_with(
                    "w-full p-3 bg-zinc-900 border-2 border-zinc-700 rounded-2xl",
                    ParityNode::empty_box("w-full h-12 bg-zinc-800 border border-zinc-600 rounded-lg"),
                ),
            ],
        ),
    }
}

/// Page 6 — Realistic WSS-style mini card combining spacing + flexbox + colors + borders +
/// radius + shadows + text + buttons.
pub fn page_06_card_component() -> ParityFixture {
    ParityFixture {
        id: "page_06_card_component",
        title: "Page 6 — WSS Mini Card (spacing + flex + colors + borders + shadow + text + buttons)",
        min_match_pct: 95.0,
        root: ParityNode::col(
            "w-full h-full p-6 items-center justify-center bg-zinc-950",
            vec![ParityNode::col(
                "w-full p-5 gap-4 bg-[#141416] border border-[#27272A] rounded-2xl shadow-lg",
                vec![
                    ParityNode::row(
                        "w-full items-center justify-between gap-3",
                        vec![
                            ParityNode::row(
                                "items-center gap-3",
                                vec![
                                    ParityNode::empty_box("size-10 bg-[#F5E027] rounded-xl"),
                                    ParityNode::col(
                                        "gap-1",
                                        vec![
                                            ParityNode::text(
                                                "WSS Vault",
                                                "text-base font-bold text-white",
                                            ),
                                            ParityNode::text(
                                                "Zero-knowledge sync ready",
                                                "text-xs font-normal text-zinc-400",
                                            ),
                                        ],
                                    ),
                                ],
                            ),
                            ParityNode::box_with(
                                "px-2.5 py-1 bg-emerald-500/20 border border-emerald-500/40 rounded-full",
                                ParityNode::text("LOCKED", "text-xs font-semibold text-emerald-400"),
                            ),
                        ],
                    ),
                    ParityNode::empty_box("w-full h-[1px] bg-[#27272A]"),
                    ParityNode::row(
                        "w-full gap-3",
                        vec![
                            ParityNode::col(
                                "flex-1 p-3 gap-1 bg-zinc-900 border border-zinc-800 rounded-xl",
                                vec![
                                    ParityNode::text("Items", "text-xs text-zinc-400"),
                                    ParityNode::text("128", "text-xl font-bold text-white"),
                                ],
                            ),
                            ParityNode::col(
                                "flex-1 p-3 gap-1 bg-zinc-900 border border-zinc-800 rounded-xl",
                                vec![
                                    ParityNode::text("2FA Codes", "text-xs text-zinc-400"),
                                    ParityNode::text("14", "text-xl font-bold text-[#F5E027]"),
                                ],
                            ),
                        ],
                    ),
                    ParityNode::row(
                        "w-full gap-3 justify-end items-center",
                        vec![
                            ParityNode::button(
                                "px-4 py-2 bg-zinc-800 hover:bg-zinc-700 border border-zinc-700 rounded-lg",
                                ParityNode::text("Settings", "text-sm font-medium text-zinc-200"),
                            ),
                            ParityNode::button(
                                "px-4 py-2 bg-[#F5E027] hover:bg-yellow-300 rounded-lg",
                                ParityNode::text("Unlock", "text-sm font-bold text-[#141416]"),
                            ),
                        ],
                    ),
                ],
            )],
        ),
    }
}
