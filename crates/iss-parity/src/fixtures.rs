//! 19 Tailwind CSS v4 documentation parity fixtures (Pages 1-19).
//!
//! Each fixture is expressed once via [`ParityNode`] using canonical Tailwind CSS v4 utility
//! classes and renders identically into BOTH:
//! - an Iced widget tree (`iss::box_tw`, `iss::row_tw`, `iss::col_tw`, `iss::flex_tw`, `iss::grid_tw`, `iss::columns_tw`, `iss::inline_box_tw`, `iss::stack_tw`, `iss::text_tw`, `iss::button_tw`)
//! - an HTML document using `iss_core::parse_classes(classes).unwrap().resolve(width, is_dark).to_inline_css()`

use iced::widget::Space;
use iced::{Element, Theme};
use iss::{
    box_tw, button_tw, col_tw, columns_tw, flex_tw, grid_tw, inline_box_tw, row_tw, stack_tw,
    text_tw, IssColor,
};

pub type ParityElement = Element<'static, (), Theme, iced_tiny_skia::Renderer>;

/// Default viewport dimensions shared by headless Chromium and `iced_tiny_skia`.
pub const VIEWPORT_WIDTH: u32 = 480;
pub const VIEWPORT_HEIGHT: u32 = 320;

/// Root canvas background (`zinc-950`: `#09090b`).
pub const CANVAS_BG: IssColor = IssColor::from_hex_u32(0x09090b);

/// Declarative UI tree rendered to both Iced and HTML from identical Tailwind v4 classes.
#[derive(Clone)]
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
    /// Responsive flex container dispatching to `row_tw` or `col_tw` (`flex_tw`).
    Flex {
        classes: &'static str,
        children: Vec<ParityNode>,
    },
    /// Equal-column CSS Grid (`grid_tw`).
    Grid {
        classes: &'static str,
        children: Vec<ParityNode>,
    },
    /// CSS Multi-column Layout container (`columns_tw`).
    Columns {
        classes: &'static str,
        children: Vec<ParityNode>,
    },
    /// Multi-line styled inline text box (`inline_box_tw`).
    InlineBox {
        content: &'static str,
        classes: &'static str,
    },
    /// Relative/Absolute overlay stack (`stack_tw`).
    Stack {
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
    /// Scopes `dark:` resolution for its subtree without altering layout geometry.
    ThemeScope {
        is_dark: bool,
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

    pub fn flex(classes: &'static str, children: Vec<ParityNode>) -> Self {
        Self::Flex { classes, children }
    }

    pub fn grid(classes: &'static str, children: Vec<ParityNode>) -> Self {
        Self::Grid { classes, children }
    }

    pub fn columns(classes: &'static str, children: Vec<ParityNode>) -> Self {
        Self::Columns { classes, children }
    }

    pub fn inline_box(content: &'static str, classes: &'static str) -> Self {
        Self::InlineBox { content, classes }
    }

    pub fn stack(classes: &'static str, children: Vec<ParityNode>) -> Self {
        Self::Stack { classes, children }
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

    pub fn theme_scope(is_dark: bool, child: ParityNode) -> Self {
        Self::ThemeScope {
            is_dark,
            child: Box::new(child),
        }
    }

    /// Converts this fixture node into an Iced widget tree at default `480px` light context.
    pub fn to_iced(&self) -> ParityElement {
        self.to_iced_with(VIEWPORT_WIDTH as f32, false)
    }

    /// Converts this fixture node into an Iced widget tree resolving breakpoints & `dark:`.
    pub fn to_iced_with(&self, viewport_width: f32, is_dark: bool) -> ParityElement {
        match self {
            Self::Box { classes, child } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let inner: ParityElement = match child {
                    Some(c) => c.to_iced_with(viewport_width, is_dark),
                    None => Space::new(0, 0).into(),
                };
                box_tw(inner, style)
            }
            Self::Row { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let elems: Vec<ParityElement> = children
                    .iter()
                    .map(|c| c.to_iced_with(viewport_width, is_dark))
                    .collect();
                row_tw(elems, style)
            }
            Self::Col { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let elems: Vec<ParityElement> = children
                    .iter()
                    .map(|c| c.to_iced_with(viewport_width, is_dark))
                    .collect();
                col_tw(elems, style)
            }
            Self::Flex { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let elems: Vec<ParityElement> = children
                    .iter()
                    .map(|c| c.to_iced_with(viewport_width, is_dark))
                    .collect();
                flex_tw(elems, style)
            }
            Self::Grid { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let elems: Vec<ParityElement> = children
                    .iter()
                    .map(|c| c.to_iced_with(viewport_width, is_dark))
                    .collect();
                grid_tw(elems, style)
            }
            Self::Columns { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let elems: Vec<ParityElement> = children
                    .iter()
                    .map(|c| c.to_iced_with(viewport_width, is_dark))
                    .collect();
                columns_tw(elems, style)
            }
            Self::InlineBox { content, classes } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                inline_box_tw(*content, style)
            }
            Self::Stack { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let elems: Vec<ParityElement> = children
                    .iter()
                    .map(|c| c.to_iced_with(viewport_width, is_dark))
                    .collect();
                stack_tw(elems, style)
            }
            Self::Text { content, classes } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                text_tw(*content, style).into()
            }
            Self::Button { classes, child } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                button_tw(child.to_iced_with(viewport_width, is_dark), style)
                    .on_press(())
                    .into()
            }
            Self::ThemeScope { is_dark: d, child } => child.to_iced_with(viewport_width, *d),
        }
    }

    /// Emits exact HTML markup at default `480px` light context.
    pub fn to_html(&self) -> String {
        self.to_html_with(VIEWPORT_WIDTH as f32, false)
    }

    /// Emits exact HTML markup styled by `iss_core::parse_classes(classes).resolve(...).to_inline_css()`.
    pub fn to_html_with(&self, viewport_width: f32, is_dark: bool) -> String {
        match self {
            Self::Box { classes, child } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let mut css = String::from(
                    "display: flex; align-items: flex-start; justify-content: flex-start;",
                );
                let abs_stretch_x = style.position == Some(iss_core::Position::Absolute)
                    && style.pos_left.is_some()
                    && style.pos_right.is_some();
                let abs_stretch_y = style.position == Some(iss_core::Position::Absolute)
                    && style.pos_top.is_some()
                    && style.pos_bottom.is_some();
                let has_ratio = matches!(
                    style.aspect_ratio,
                    Some(iss_core::AspectRatio::Ratio(_, _))
                );
                let has_definite_w = style.width.is_some() || style.flex_grow || abs_stretch_x;
                let has_definite_h = style.height.is_some() || abs_stretch_y;
                if !has_definite_w && !(has_ratio && has_definite_h) {
                    css.push_str(" width: fit-content;");
                }
                if !has_definite_h && !(has_ratio && has_definite_w) {
                    css.push_str(" height: fit-content;");
                }
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let inner = child
                    .as_deref()
                    .map_or_else(String::new, |c| c.to_html_with(viewport_width, is_dark));
                format!(r#"<div style="{css}">{inner}</div>"#)
            }
            Self::Row { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let mut css =
                    String::from("display: flex; flex-direction: row; align-items: flex-start;");
                let abs_stretch_x = style.position == Some(iss_core::Position::Absolute)
                    && style.pos_left.is_some()
                    && style.pos_right.is_some();
                if style.width.is_none() && !style.flex_grow && !abs_stretch_x {
                    css.push_str(" width: fit-content;");
                }
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let inner =
                    render_children_with_dividers(children, &style, false, viewport_width, is_dark);
                format!(r#"<div style="{css}">{inner}</div>"#)
            }
            Self::Col { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let mut css =
                    String::from("display: flex; flex-direction: column; align-items: flex-start;");
                let abs_stretch_x = style.position == Some(iss_core::Position::Absolute)
                    && style.pos_left.is_some()
                    && style.pos_right.is_some();
                if style.width.is_none() && !style.flex_grow && !abs_stretch_x {
                    css.push_str(" width: fit-content;");
                }
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let inner =
                    render_children_with_dividers(children, &style, true, viewport_width, is_dark);
                format!(r#"<div style="{css}">{inner}</div>"#)
            }
            Self::Flex { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let is_row = style.flex_direction == Some(iss_core::FlexDirection::Row);
                let mut css = if is_row {
                    String::from("display: flex; flex-direction: row; align-items: flex-start;")
                } else {
                    String::from("display: flex; flex-direction: column; align-items: flex-start;")
                };
                let abs_stretch_x = style.position == Some(iss_core::Position::Absolute)
                    && style.pos_left.is_some()
                    && style.pos_right.is_some();
                if style.width.is_none() && !style.flex_grow && !abs_stretch_x {
                    css.push_str(" width: fit-content;");
                }
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let inner = render_children_with_dividers(
                    children,
                    &style,
                    !is_row,
                    viewport_width,
                    is_dark,
                );
                format!(r#"<div style="{css}">{inner}</div>"#)
            }
            Self::Grid { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let mut css = String::from("display: grid; align-items: start;");
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let inner: String = children
                    .iter()
                    .map(|c| c.to_html_with(viewport_width, is_dark))
                    .collect();
                format!(r#"<div style="{css}">{inner}</div>"#)
            }
            Self::Columns { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let mut css = String::from("display: block;");
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let inner: String = children
                    .iter()
                    .map(|c| c.to_html_with(viewport_width, is_dark))
                    .collect();
                format!(r#"<div style="{css}">{inner}</div>"#)
            }
            Self::InlineBox { content, classes } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let font_sz = style.font_size.unwrap_or(16.0);
                let line_h = match style.resolved_line_height() {
                    Some(iss_core::LineHeight::Absolute(px)) => px,
                    Some(iss_core::LineHeight::Relative(r)) => (font_sz * r).round(),
                    None => (font_sz * 1.3).round(),
                };
                let mut wrap_css = format!(
                    "display: block; font-size: {font_sz}px; line-height: {line_h}px;"
                );
                if let Some(ta) = style.text_align {
                    wrap_css.push_str(match ta {
                        iss_core::TextAlign::Left => " text-align: left;",
                        iss_core::TextAlign::Center => " text-align: center;",
                        iss_core::TextAlign::Right => " text-align: right;",
                    });
                }
                if let Some(w) = style.width {
                    match w {
                        iss_core::IssLength::Full => wrap_css.push_str(" width: 100%;"),
                        iss_core::IssLength::Px(px) => {
                            wrap_css.push_str(&format!(" width: {px}px;"));
                        }
                        _ => {}
                    }
                }
                let mut span_style = style;
                span_style.width = None;
                span_style.height = None;
                span_style.margin_top = None;
                span_style.margin_right = None;
                span_style.margin_bottom = None;
                span_style.margin_left = None;
                let span_inline = span_style.to_inline_css();
                let span_css = format!("display: inline; white-space: nowrap; {span_inline};");
                let html_lines = content.replace('\n', "<br>");
                format!(r#"<div style="{wrap_css}"><span style="{span_css}">{html_lines}</span></div>"#)
            }
            Self::Stack { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let mut css = String::from("position: relative;");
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
                let inner: String = children
                    .iter()
                    .map(|c| c.to_html_with(viewport_width, is_dark))
                    .collect();
                format!(r#"<div style="{css}">{inner}</div>"#)
            }
            Self::Text { content, classes } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let mut css = String::from("display: block;");
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                format!(r#"<span style="{css}">{content}</span>"#)
            }
            Self::Button { classes, child } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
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
                let inner = child.to_html_with(viewport_width, is_dark);
                format!(r#"<button type="button" style="{css}">{inner}</button>"#)
            }
            Self::ThemeScope { is_dark: d, child } => child.to_html_with(viewport_width, *d),
        }
    }

    /// Wraps the rendered fixture HTML in a full deterministic document at `width x height`
    /// using the exact same pinned SIL OFL `Inter` and `Liberation Mono` fonts loaded into `iced_tiny_skia`.
    pub fn to_html_document_sized(&self, width: u32, height: u32, is_dark: bool) -> String {
        let body = self.to_html_with(width as f32, is_dark);
        let bg = CANVAS_BG.to_css();
        format!(
            r#"<!doctype html>
<html>
<head>
<meta charset="utf-8">
<style>
@font-face {{
  font-family: 'Inter';
  src: url('Inter-Regular.otf') format('opentype');
  font-weight: 400;
  font-style: normal;
}}
@font-face {{
  font-family: 'Inter';
  src: url('Inter-Medium.otf') format('opentype');
  font-weight: 500;
  font-style: normal;
}}
@font-face {{
  font-family: 'Inter';
  src: url('Inter-SemiBold.otf') format('opentype');
  font-weight: 600;
  font-style: normal;
}}
@font-face {{
  font-family: 'Inter';
  src: url('Inter-Bold.otf') format('opentype');
  font-weight: 700;
  font-style: normal;
}}
@font-face {{
  font-family: 'Liberation Mono';
  src: url('LiberationMono-Regular.ttf') format('truetype');
  font-weight: 400;
  font-style: normal;
}}
@font-face {{
  font-family: 'Liberation Mono';
  src: url('LiberationMono-Bold.ttf') format('truetype');
  font-weight: 700;
  font-style: normal;
}}
*, *::before, *::after {{
  box-sizing: border-box;
  margin: 0;
  padding: 0;
}}
html, body {{
  width: {width}px;
  height: {height}px;
  overflow: hidden;
  background-color: {bg};
  color: #ffffff;
  font-family: 'Inter', sans-serif;
  font-size: 16px;
  line-height: 1.3;
  text-rendering: geometricPrecision;
  -webkit-font-smoothing: antialiased;
}}
</style>
</head>
<body>{body}</body>
</html>
"#
        )
    }

    pub fn to_html_document(&self) -> String {
        self.to_html_document_sized(VIEWPORT_WIDTH, VIEWPORT_HEIGHT, false)
    }
}

fn render_children_with_dividers(
    children: &[ParityNode],
    style: &iss_core::IssStyle,
    vertical_stack: bool,
    viewport_width: f32,
    is_dark: bool,
) -> String {
    if let Some((_, sep_css)) = style.divide_separator_css(vertical_stack) {
        if children.len() >= 2 {
            let mut out = String::new();
            let last = children.len() - 1;
            for (idx, child) in children.iter().enumerate() {
                out.push_str(&child.to_html_with(viewport_width, is_dark));
                if idx < last {
                    out.push_str(&format!(r#"<div style="{sep_css}"></div>"#));
                }
            }
            return out;
        }
    }
    children
        .iter()
        .map(|c| c.to_html_with(viewport_width, is_dark))
        .collect()
}

/// Definition of a parity page fixture with its viewport size and minimum required match threshold.
pub struct ParityFixture {
    pub id: &'static str,
    pub title: &'static str,
    pub width: u32,
    pub height: u32,
    pub is_dark: bool,
    pub min_match_pct: f64,
    pub root: ParityNode,
}

impl ParityFixture {
    pub fn standard(
        id: &'static str,
        title: &'static str,
        min_match_pct: f64,
        root: ParityNode,
    ) -> Self {
        Self {
            id,
            title,
            width: VIEWPORT_WIDTH,
            height: VIEWPORT_HEIGHT,
            is_dark: false,
            min_match_pct,
            root,
        }
    }
}

/// Returns all 19 Tailwind CSS v4 Docs parity fixtures (Pages 1-19, with Page 13 tested at both 360px and 720px).
pub fn all_fixtures() -> Vec<ParityFixture> {
    vec![
        page_01_spacing(),
        page_02_sizing(),
        page_03_flexbox(),
        page_04_backgrounds_colors(),
        page_05_borders_radius(),
        page_06_card_component(),
        page_07_margins(),
        page_08_typography(),
        page_09_overflow(),
        page_10_grid_dividers(),
        page_11_app_shell(),
        page_12_corners_sides(),
        page_13_responsive_narrow(),
        page_13_responsive_wide(),
        page_14_dark_mode(),
        page_15_overlays(),
        page_16_aspect_ratio(),
        page_17_columns(),
        page_18_column_breaks(),
        page_19_box_decoration(),
    ]
}

/// Page 1: Spacing: nested boxes with `p-4`, `px-6 py-3`, `pt-2 pb-4 pl-6 pr-2`, `gap-4`.
pub fn page_01_spacing() -> ParityFixture {
    ParityFixture::standard(
        "page_01_spacing",
        "Page 1: Spacing (`p-*`, `px-*`, `py-*`, `pt/pr/pb/pl-*`, `gap-*`)",
        98.5,
        ParityNode::col(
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
    )
}

/// Page 2: Sizing: `w-32 h-16`, `size-20`, `w-1/2`, `w-full`, `w-[180px] h-[44px]`.
pub fn page_02_sizing() -> ParityFixture {
    ParityFixture::standard(
        "page_02_sizing",
        "Page 2: Sizing (`w-*`, `h-*`, `size-*`, `w-1/2`, `w-full`, arbitrary px)",
        98.5,
        ParityNode::col(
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
    )
}

/// Page 3: Flexbox & Alignment: `flex-row items-center justify-between gap-3`, `flex-col items-end gap-2`, `flex-1`.
pub fn page_03_flexbox() -> ParityFixture {
    ParityFixture::standard(
        "page_03_flexbox",
        "Page 3: Flexbox (`flex-row`, `flex-col`, `items-*`, `justify-*`, `flex-1`)",
        98.5,
        ParityNode::col(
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
    )
}

/// Page 4: Backgrounds & Colors: full color grid including `/opacity` and arbitrary hex.
pub fn page_04_backgrounds_colors() -> ParityFixture {
    ParityFixture::standard(
        "page_04_backgrounds_colors",
        "Page 4: Backgrounds & Colors (palette, `/opacity`, arbitrary hex)",
        98.5,
        ParityNode::col(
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
    )
}

/// Page 5: Borders & Border Radius: `border`, `border-2 border-zinc-700`, `rounded-md`,
/// `rounded-xl`, `rounded-2xl`, `rounded-full`, `rounded-[10px]`.
pub fn page_05_borders_radius() -> ParityFixture {
    ParityFixture::standard(
        "page_05_borders_radius",
        "Page 5: Borders & Radius (`border-*`, `rounded-*`, `rounded-full`, arbitrary)",
        98.5,
        ParityNode::col(
            "w-full h-full p-4 gap-4 bg-zinc-950",
            vec![
                ParityNode::row(
                    "gap-4 items-center",
                    vec![
                        ParityNode::empty_box(
                            "w-24 h-16 bg-zinc-900 border border-zinc-600 rounded-none",
                        ),
                        ParityNode::empty_box(
                            "w-24 h-16 bg-zinc-900 border-2 border-zinc-700 rounded-md",
                        ),
                        ParityNode::empty_box(
                            "w-24 h-16 bg-zinc-900 border-2 border-sky-500 rounded-xl",
                        ),
                        ParityNode::empty_box(
                            "w-24 h-16 bg-zinc-900 border-4 border-emerald-500 rounded-2xl",
                        ),
                    ],
                ),
                ParityNode::row(
                    "gap-4 items-center",
                    vec![
                        ParityNode::empty_box(
                            "size-16 bg-[#F5E027] border-2 border-zinc-900 rounded-full",
                        ),
                        ParityNode::empty_box(
                            "w-32 h-16 bg-indigo-600 border border-indigo-300 rounded-full",
                        ),
                        ParityNode::empty_box(
                            "w-28 h-16 bg-zinc-800 border-2 border-[#F5E027] rounded-[10px]",
                        ),
                        ParityNode::empty_box(
                            "w-24 h-16 bg-rose-950 border border-rose-500 rounded-sm",
                        ),
                    ],
                ),
                ParityNode::box_with(
                    "w-full p-3 bg-zinc-900 border-2 border-zinc-700 rounded-2xl",
                    ParityNode::empty_box(
                        "w-full h-12 bg-zinc-800 border border-zinc-600 rounded-lg",
                    ),
                ),
            ],
        ),
    )
}

/// Page 6: Realistic WSS-style mini card combining spacing + flexbox + colors + borders +
/// radius + shadows + text (pinned Inter + Tailwind paired line-height) + buttons.
pub fn page_06_card_component() -> ParityFixture {
    ParityFixture::standard(
        "page_06_card_component",
        "Page 6: WSS Mini Card (pinned Inter + paired line-height + shadow + buttons)",
        98.0,
        ParityNode::col(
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
    )
}

/// Page 7: Margins: outer box-model margins (`m-*`, `mx-*`, `my-*`, `mt/mr/mb/ml-*`, `mx-auto`, `m-[12px]`).
pub fn page_07_margins() -> ParityFixture {
    ParityFixture::standard(
        "page_07_margins",
        "Page 7: Margins (`m-*`, `mx-*`, `my-*`, `mt/mr/mb/ml-*`, `mx-auto`, `m-[12px]`)",
        99.0,
        ParityNode::col(
            "w-full h-full p-3 gap-2.5 bg-zinc-950",
            vec![
                ParityNode::row(
                    "w-full bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::empty_box(
                            "m-3 w-24 h-10 bg-sky-500 border-2 border-sky-300 rounded-lg",
                        ),
                        ParityNode::empty_box(
                            "my-2 mx-6 w-24 h-10 bg-emerald-500 border-2 border-emerald-300 rounded-lg",
                        ),
                        ParityNode::empty_box(
                            "m-[12px] w-20 h-10 bg-amber-400 border-2 border-amber-200 rounded-lg",
                        ),
                    ],
                ),
                ParityNode::col(
                    "w-full bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::empty_box("mt-3 ml-8 mb-2 w-40 h-7 bg-violet-500 rounded-md"),
                        ParityNode::empty_box("ml-4 mb-3 w-56 h-7 bg-rose-500 rounded-md"),
                    ],
                ),
                ParityNode::col(
                    "w-full bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::empty_box("mx-auto my-2.5 w-48 h-8 bg-[#F5E027] rounded-lg"),
                        ParityNode::empty_box("mx-auto mb-2.5 w-1/2 h-7 bg-teal-400 rounded-md"),
                    ],
                ),
            ],
        ),
    )
}

/// Page 8: Typography & Text Utilities (`leading-*`, weights, `font-mono`, alignment, `truncate`).
pub fn page_08_typography() -> ParityFixture {
    ParityFixture::standard(
        "page_08_typography",
        "Page 8: Typography (`leading-*`, weights, `font-mono`, align, `truncate`)",
        97.5,
        ParityNode::col(
            "w-full h-full p-4 gap-2.5 bg-zinc-950",
            vec![
                ParityNode::text("Design System Heading", "text-xl font-bold text-white"),
                ParityNode::text(
                    "Subheading with tight leading",
                    "text-base font-semibold leading-tight text-zinc-200",
                ),
                ParityNode::text(
                    "Pinned Inter weights and Tailwind v4 line-height metrics across HTML and Iced.",
                    "w-full text-xs font-normal leading-normal text-zinc-400",
                ),
                ParityNode::box_with(
                    "w-full px-3 py-1.5 bg-zinc-900 border border-zinc-800 rounded-lg",
                    ParityNode::text(
                        "let s = tw!(\"p-4 text-sm font-mono\");",
                        "text-xs font-mono leading-5 text-amber-300",
                    ),
                ),
                ParityNode::col(
                    "w-full p-2.5 gap-1 bg-zinc-900 border border-zinc-800 rounded-lg",
                    vec![
                        ParityNode::text(
                            "Left aligned label",
                            "w-full text-xs font-medium text-left text-zinc-300",
                        ),
                        ParityNode::text(
                            "Center aligned label",
                            "w-full text-xs font-medium text-center text-sky-400",
                        ),
                        ParityNode::text(
                            "Right aligned label",
                            "w-full text-xs font-medium text-right text-emerald-400",
                        ),
                    ],
                ),
                ParityNode::box_with(
                    "w-56 px-2.5 py-1.5 bg-zinc-900 border border-zinc-800 rounded-lg overflow-hidden",
                    ParityNode::text(
                        "Truncated single-line label that intentionally overflows container bounds",
                        "w-full text-xs font-normal truncate text-zinc-300",
                    ),
                ),
            ],
        ),
    )
}

/// Page 9: Overflow & Clipping (`overflow-hidden`, `overflow-y-auto`, `overflow-x-auto`, `overflow-auto`).
pub fn page_09_overflow() -> ParityFixture {
    ParityFixture::standard(
        "page_09_overflow",
        "Page 9: Overflow & Clipping (`overflow-hidden`, `overflow-y-auto`, `overflow-x-auto`)",
        98.5,
        ParityNode::col(
            "w-full h-full p-4 gap-4 bg-zinc-950",
            vec![
                ParityNode::row(
                    "w-full gap-4",
                    vec![
                        ParityNode::box_with(
                            "w-48 h-28 p-3 bg-zinc-900 border-2 border-sky-500 rounded-xl overflow-hidden",
                            ParityNode::empty_box(
                                "w-72 h-24 shrink-0 bg-rose-500 border-2 border-rose-300 rounded-lg",
                            ),
                        ),
                        ParityNode::col(
                            "flex-1 h-28 p-3 gap-2 bg-zinc-900 border-2 border-emerald-500 rounded-xl overflow-hidden",
                            vec![
                                ParityNode::empty_box("w-full h-8 shrink-0 bg-emerald-600 rounded-md"),
                                ParityNode::empty_box("w-full h-8 shrink-0 bg-teal-500 rounded-md"),
                                ParityNode::empty_box("w-full h-8 shrink-0 bg-cyan-500 rounded-md"),
                                ParityNode::empty_box("w-full h-8 shrink-0 bg-sky-500 rounded-md"),
                            ],
                        ),
                    ],
                ),
                ParityNode::row(
                    "w-full gap-4",
                    vec![
                        ParityNode::col(
                            "flex-1 h-36 p-3 gap-2 bg-zinc-900 border border-zinc-700 rounded-xl overflow-y-auto",
                            vec![
                                ParityNode::empty_box(
                                    "w-full h-10 shrink-0 bg-zinc-800 border border-zinc-700 rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-10 shrink-0 bg-zinc-800 border border-zinc-700 rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-10 shrink-0 bg-zinc-800 border border-zinc-700 rounded-lg",
                                ),
                                ParityNode::empty_box("w-full h-10 shrink-0 bg-[#F5E027] rounded-lg"),
                                ParityNode::empty_box("w-full h-10 shrink-0 bg-indigo-500 rounded-lg"),
                            ],
                        ),
                        ParityNode::row(
                            "w-48 h-36 p-3 gap-2 bg-zinc-900 border border-zinc-700 rounded-xl overflow-x-auto",
                            vec![
                                ParityNode::empty_box("w-20 h-full shrink-0 bg-amber-400 rounded-lg"),
                                ParityNode::empty_box("w-20 h-full shrink-0 bg-violet-500 rounded-lg"),
                                ParityNode::empty_box("w-20 h-full shrink-0 bg-pink-500 rounded-lg"),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 10: Grid & Rings / Dividers (`grid-cols-2`, `grid-cols-3`, `divide-y`, `ring-1`, `ring-2`).
pub fn page_10_grid_dividers() -> ParityFixture {
    ParityFixture::standard(
        "page_10_grid_dividers",
        "Page 10: Grid, Rings & Dividers (`grid-cols-*`, `divide-y`, `ring-*`)",
        98.5,
        ParityNode::col(
            "w-full h-full p-4 gap-3 bg-zinc-950",
            vec![
                ParityNode::grid(
                    "w-full grid-cols-2 gap-3",
                    vec![
                        ParityNode::empty_box("w-full h-10 bg-sky-500 rounded-lg"),
                        ParityNode::empty_box("w-full h-10 bg-emerald-500 rounded-lg"),
                    ],
                ),
                ParityNode::grid(
                    "w-full grid-cols-3 gap-2",
                    vec![
                        ParityNode::empty_box("w-full h-10 bg-indigo-500 rounded-lg"),
                        ParityNode::empty_box("w-full h-10 bg-violet-500 rounded-lg"),
                        ParityNode::empty_box("w-full h-10 bg-fuchsia-500 rounded-lg"),
                    ],
                ),
                ParityNode::col(
                    "w-full bg-zinc-900 border border-zinc-800 rounded-xl divide-y divide-zinc-800",
                    vec![
                        ParityNode::row(
                            "w-full px-3 py-2 justify-between items-center",
                            vec![
                                ParityNode::text("Production Key", "text-xs font-medium text-zinc-200"),
                                ParityNode::text("Active", "text-xs font-semibold text-emerald-400"),
                            ],
                        ),
                        ParityNode::row(
                            "w-full px-3 py-2 justify-between items-center",
                            vec![
                                ParityNode::text("Staging Token", "text-xs font-medium text-zinc-200"),
                                ParityNode::text("Rotated", "text-xs font-semibold text-amber-400"),
                            ],
                        ),
                        ParityNode::row(
                            "w-full px-3 py-2 justify-between items-center",
                            vec![
                                ParityNode::text("Backup Recovery", "text-xs font-medium text-zinc-200"),
                                ParityNode::text("Verified", "text-xs font-semibold text-sky-400"),
                            ],
                        ),
                    ],
                ),
                ParityNode::row(
                    "w-full pt-1 gap-4 items-center",
                    vec![
                        ParityNode::box_with(
                            "px-3 py-1.5 bg-zinc-900 rounded-full ring ring-sky-400",
                            ParityNode::text("ring-1", "text-xs font-semibold text-sky-300"),
                        ),
                        ParityNode::box_with(
                            "px-3 py-1.5 bg-zinc-900 rounded-full ring-2 ring-amber-400",
                            ParityNode::text("ring-2", "text-xs font-semibold text-amber-300"),
                        ),
                        ParityNode::box_with(
                            "px-3 py-1.5 bg-zinc-800 border border-zinc-700 rounded-lg ring-2 ring-[#F5E027]",
                            ParityNode::text("Focus Ring", "text-xs font-bold text-[#F5E027]"),
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 11: Realistic Multi-Pane Desktop App Shell (smoked sidebar + rounded-clipped list pane
/// + detail card + pill buttons + `grid-cols-2` stats + `divide-y` rows).
pub fn page_11_app_shell() -> ParityFixture {
    ParityFixture::standard(
        "page_11_app_shell",
        "Page 11: Desktop Multi-Pane App Shell (true rounded clip + sidebar + list + grid)",
        97.5,
        ParityNode::row(
            "w-full h-full p-3 gap-2.5 bg-[#09090B]",
            vec![
                // Smoked sidebar rail
                ParityNode::col(
                    "w-24 h-full p-2.5 gap-2 bg-[#101014] border border-[#1F1F24] rounded-2xl",
                    vec![
                        ParityNode::row(
                            "w-full items-center gap-2 pb-1",
                            vec![
                                ParityNode::empty_box("size-6 bg-[#F5E027] rounded-md"),
                                ParityNode::text("Vault", "text-sm font-bold text-white"),
                            ],
                        ),
                        ParityNode::box_with(
                            "w-full px-2 py-1.5 bg-zinc-800 rounded-lg",
                            ParityNode::text("All Items", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "w-full px-2 py-1.5 rounded-lg",
                            ParityNode::text("Favorites", "text-xs font-medium text-zinc-400"),
                        ),
                        ParityNode::box_with(
                            "w-full px-2 py-1.5 rounded-lg",
                            ParityNode::text("2FA Codes", "text-xs font-medium text-zinc-400"),
                        ),
                        ParityNode::box_with(
                            "w-full px-2 py-1.5 rounded-lg",
                            ParityNode::text("Notes", "text-xs font-medium text-zinc-400"),
                        ),
                    ],
                ),
                // Item list pane with rounded-2xl overflow-hidden + divide-y
                ParityNode::col(
                    "w-28 h-full bg-[#141416] border border-[#232329] rounded-2xl overflow-hidden divide-y divide-zinc-800",
                    vec![
                        ParityNode::col(
                            "w-full p-2.5 gap-0.5 bg-zinc-800/80",
                            vec![
                                ParityNode::text("GitHub", "text-xs font-semibold text-white"),
                                ParityNode::text("dev@wss.io", "text-xs text-zinc-400"),
                            ],
                        ),
                        ParityNode::col(
                            "w-full p-2.5 gap-0.5",
                            vec![
                                ParityNode::text("Linear", "text-xs font-medium text-zinc-200"),
                                ParityNode::text("ops@wss.io", "text-xs text-zinc-500"),
                            ],
                        ),
                        ParityNode::col(
                            "w-full p-2.5 gap-0.5",
                            vec![
                                ParityNode::text("Cloudflare", "text-xs font-medium text-zinc-200"),
                                ParityNode::text("dns@wss.io", "text-xs text-zinc-500"),
                            ],
                        ),
                    ],
                ),
                // Detail pane card
                ParityNode::col(
                    "flex-1 h-full p-3 gap-2.5 bg-[#141416] border border-[#232329] rounded-2xl",
                    vec![
                        ParityNode::row(
                            "w-full items-center justify-between gap-2",
                            vec![
                                ParityNode::col(
                                    "gap-0.5",
                                    vec![
                                        ParityNode::text("GitHub", "text-base font-bold text-white"),
                                        ParityNode::text("github.com", "text-xs text-zinc-400"),
                                    ],
                                ),
                                ParityNode::row(
                                    "gap-1.5 items-center",
                                    vec![
                                        ParityNode::button(
                                            "px-2.5 py-1 bg-zinc-800 hover:bg-zinc-700 rounded-full",
                                            ParityNode::text(
                                                "Edit",
                                                "text-xs font-medium whitespace-nowrap text-zinc-200",
                                            ),
                                        ),
                                        ParityNode::button(
                                            "px-2.5 py-1 bg-[#F5E027] hover:bg-yellow-300 rounded-full",
                                            ParityNode::text(
                                                "Copy",
                                                "text-xs font-bold whitespace-nowrap text-[#141416]",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        ParityNode::grid(
                            "w-full grid-cols-2 gap-2",
                            vec![
                                ParityNode::col(
                                    "w-full p-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                                    vec![
                                        ParityNode::text("Strength", "text-xs text-zinc-400"),
                                        ParityNode::text(
                                            "Strong",
                                            "text-sm font-bold text-emerald-400",
                                        ),
                                    ],
                                ),
                                ParityNode::col(
                                    "w-full p-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                                    vec![
                                        ParityNode::text("TOTP", "text-xs text-zinc-400"),
                                        ParityNode::text(
                                            "482 910",
                                            "text-sm font-mono font-bold text-[#F5E027]",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "w-full bg-zinc-900 border border-zinc-800 rounded-xl divide-y divide-zinc-800",
                            vec![
                                ParityNode::row(
                                    "w-full px-2.5 py-2 justify-between items-center",
                                    vec![
                                        ParityNode::text("User", "text-xs text-zinc-400"),
                                        ParityNode::text(
                                            "dev@wss.io",
                                            "text-xs font-medium text-zinc-200",
                                        ),
                                    ],
                                ),
                                ParityNode::row(
                                    "w-full px-2.5 py-2 justify-between items-center",
                                    vec![
                                        ParityNode::text("Sync", "text-xs text-zinc-400"),
                                        ParityNode::text(
                                            "Encrypted",
                                            "text-xs font-semibold text-emerald-400",
                                        ),
                                    ],
                                ),
                                ParityNode::row(
                                    "w-full px-2.5 py-2 justify-between items-center",
                                    vec![
                                        ParityNode::text("Key", "text-xs text-zinc-400"),
                                        ParityNode::text(
                                            "Ed25519",
                                            "text-xs font-mono text-zinc-200",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 12: Per-Corner Radii & Per-Side Borders (`rounded-t-2xl`, `rounded-b-2xl`,
/// `rounded-l-full` / `rounded-r-full` segmented pills, `border-b`, `border-l-2`).
pub fn page_12_corners_sides() -> ParityFixture {
    ParityFixture::standard(
        "page_12_corners_sides",
        "Page 12: Per-Corner Radii & Per-Side Borders (`rounded-t/b/l/r-*`, `border-b`, `border-l-2`)",
        98.5,
        ParityNode::col(
            "w-full h-full p-4 gap-3 bg-zinc-950",
            vec![
                // Card with rounded-t-2xl header (border-b) + body + rounded-b-2xl footer (border-t)
                ParityNode::col(
                    "w-full",
                    vec![
                        ParityNode::row(
                            "w-full px-4 py-2.5 items-center justify-between bg-zinc-800 rounded-t-2xl border-b border-zinc-700",
                            vec![
                                ParityNode::text("Vault Sync", "text-sm font-semibold text-white"),
                                ParityNode::text("v4.0", "text-xs font-mono text-[#F5E027]"),
                            ],
                        ),
                        ParityNode::row(
                            "w-full px-4 py-3 gap-3 bg-zinc-900",
                            vec![
                                ParityNode::col(
                                    "flex-1 px-3 py-2 bg-zinc-800/60 border-l-2 border-[#F5E027] rounded-r-lg",
                                    vec![
                                        ParityNode::text("Primary Node", "text-xs font-semibold text-white"),
                                        ParityNode::text("12ms latency", "text-xs text-zinc-400"),
                                    ],
                                ),
                                ParityNode::col(
                                    "flex-1 px-3 py-2 bg-zinc-800/60 border-l-2 border-emerald-400 rounded-r-lg",
                                    vec![
                                        ParityNode::text("Replica", "text-xs font-semibold text-white"),
                                        ParityNode::text("Healthy", "text-xs text-emerald-400"),
                                    ],
                                ),
                            ],
                        ),
                        ParityNode::row(
                            "w-full px-4 py-2 items-center justify-between bg-zinc-900 rounded-b-2xl border-t border-zinc-800",
                            vec![
                                ParityNode::text("Last synced 2m ago", "text-xs text-zinc-400"),
                                ParityNode::text("Encrypted", "text-xs font-semibold text-sky-400"),
                            ],
                        ),
                    ],
                ),
                // Segmented pill bar (`rounded-l-full` + middle + `rounded-r-full`) + per-corner boxes
                ParityNode::row(
                    "w-full items-center justify-between gap-3",
                    vec![
                        ParityNode::row(
                            "items-center",
                            vec![
                                ParityNode::box_with(
                                    "px-3.5 py-2 bg-[#F5E027] rounded-l-full",
                                    ParityNode::text("All", "text-xs font-bold text-[#141416]"),
                                ),
                                ParityNode::box_with(
                                    "px-3.5 py-2 bg-zinc-800 border-x border-zinc-700",
                                    ParityNode::text("Logins", "text-xs font-medium text-zinc-200"),
                                ),
                                ParityNode::box_with(
                                    "px-3.5 py-2 bg-zinc-800 rounded-r-full",
                                    ParityNode::text("Keys", "text-xs font-medium text-zinc-200"),
                                ),
                            ],
                        ),
                        ParityNode::row(
                            "gap-2 items-center",
                            vec![
                                ParityNode::empty_box(
                                    "size-10 bg-indigo-500 rounded-tl-2xl rounded-br-2xl",
                                ),
                                ParityNode::empty_box(
                                    "size-10 bg-rose-500 rounded-tr-2xl rounded-bl-2xl",
                                ),
                                ParityNode::empty_box(
                                    "w-16 h-10 bg-zinc-800 border-b-2 border-sky-400 rounded-t-xl",
                                ),
                            ],
                        ),
                    ],
                ),
                // Bottom accent bar showcasing border-b-4 + rounded-tl/tr/bl/br
                ParityNode::row(
                    "w-full p-3 justify-between items-center bg-zinc-900 border-b-4 border-emerald-500 rounded-t-xl",
                    vec![
                        ParityNode::text("Audit Status", "text-xs font-semibold text-white"),
                        ParityNode::text("0 issues found", "text-xs font-medium text-emerald-400"),
                    ],
                ),
            ],
        ),
    )
}

/// Shared single declarative responsive component rendered at BOTH `360px` (narrow) and `720px` (`sm:` wide).
pub fn responsive_component_tree() -> ParityNode {
    ParityNode::col(
        "w-full h-full p-3 sm:p-5 gap-3 sm:gap-4 bg-zinc-950",
        vec![
            // Header bar adapts padding and gap on `sm:`
            ParityNode::row(
                "w-full px-3 py-2 sm:px-4 sm:py-3 items-center justify-between bg-zinc-900 border border-zinc-800 rounded-xl",
                vec![
                    ParityNode::row(
                        "items-center gap-2 sm:gap-3",
                        vec![
                            ParityNode::empty_box("size-6 sm:size-8 bg-[#F5E027] rounded-lg"),
                            ParityNode::text(
                                "WSS Responsive",
                                "text-base sm:text-lg font-bold text-white",
                            ),
                        ],
                    ),
                    ParityNode::box_with(
                        "px-2 py-1 sm:px-3 sm:py-1 bg-sky-500/20 border border-sky-500/40 rounded-full",
                        ParityNode::text("AUTO", "text-xs font-semibold text-sky-300"),
                    ),
                ],
            ),
            // Main body switches from vertical column (`flex-col` at 360px) to horizontal row (`sm:flex-row` at 720px)
            ParityNode::flex(
                "w-full flex-1 flex-col sm:flex-row gap-3 sm:gap-4",
                vec![
                    // Sidebar: full width at 360px, fixed 180px rail at >=640px (`sm:w-[180px] sm:h-full`)
                    ParityNode::col(
                        "w-full sm:w-[180px] sm:h-full p-3 gap-2 bg-[#141416] border border-zinc-800 rounded-xl",
                        vec![
                            ParityNode::text("Workspace", "text-xs font-semibold text-zinc-400"),
                            ParityNode::row(
                                "w-full gap-2",
                                vec![
                                    ParityNode::empty_box("flex-1 h-7 bg-zinc-800 rounded-lg"),
                                    ParityNode::empty_box("w-16 h-7 bg-[#F5E027] rounded-lg"),
                                ],
                            ),
                        ],
                    ),
                    // Cards grid: 1 column at 360px, 2 columns at >=640px (`grid-cols-1 sm:grid-cols-2`)
                    ParityNode::grid(
                        "w-full sm:flex-1 grid-cols-1 sm:grid-cols-2 gap-2.5 sm:gap-3",
                        vec![
                            ParityNode::col(
                                "w-full p-3 sm:p-4 gap-1 bg-zinc-900 border border-zinc-800 rounded-xl",
                                vec![
                                    ParityNode::text("Devices", "text-xs text-zinc-400"),
                                    ParityNode::text("4 Online", "text-base sm:text-lg font-bold text-emerald-400"),
                                ],
                            ),
                            ParityNode::col(
                                "w-full p-3 sm:p-4 gap-1 bg-zinc-900 border border-zinc-800 rounded-xl",
                                vec![
                                    ParityNode::text("Passkeys", "text-xs text-zinc-400"),
                                    ParityNode::text("32 Active", "text-base sm:text-lg font-bold text-[#F5E027]"),
                                ],
                            ),
                        ],
                    ),
                ],
            ),
        ],
    )
}

/// Page 13 (Narrow `360x320`): Responsive breakpoints base layout (`< 640px`).
pub fn page_13_responsive_narrow() -> ParityFixture {
    ParityFixture {
        id: "page_13_responsive_narrow",
        title: "Page 13a: Responsive Breakpoints at 360px (`base` stacked)",
        width: 360,
        height: 320,
        is_dark: false,
        min_match_pct: 98.5,
        root: responsive_component_tree(),
    }
}

/// Page 13 (Wide `720x320`): Exact same component at `720px` (`sm:` horizontal split + 2-col grid).
pub fn page_13_responsive_wide() -> ParityFixture {
    ParityFixture {
        id: "page_13_responsive_wide",
        title: "Page 13b: Responsive Breakpoints at 720px (`sm:` wide)",
        width: 720,
        height: 320,
        is_dark: false,
        min_match_pct: 98.5,
        root: responsive_component_tree(),
    }
}

/// Shared single declarative dark-mode card component with `dark:` utilities,
/// rendered in both Light and Dark mode side-by-side on Page 14.
pub fn dark_mode_card_node() -> ParityNode {
    ParityNode::col(
        "flex-1 h-full p-4 justify-center bg-zinc-100 dark:bg-zinc-950",
        vec![ParityNode::col(
            "w-full p-4 gap-3 bg-white dark:bg-zinc-900 border border-zinc-200 dark:border-zinc-800 rounded-2xl shadow-md",
            vec![
                ParityNode::row(
                    "w-full items-center justify-between gap-2",
                    vec![
                        ParityNode::row(
                            "items-center gap-2",
                            vec![
                                ParityNode::empty_box(
                                    "size-7 bg-zinc-900 dark:bg-[#F5E027] rounded-lg",
                                ),
                                ParityNode::text(
                                    "Vault Key",
                                    "text-sm font-bold text-zinc-900 dark:text-zinc-100",
                                ),
                            ],
                        ),
                        ParityNode::box_with(
                            "px-2 py-0.5 bg-emerald-100 dark:bg-emerald-500/20 border border-emerald-300 dark:border-emerald-500/40 rounded-full",
                            ParityNode::text(
                                "SYNC",
                                "text-xs font-semibold text-emerald-700 dark:text-emerald-400",
                            ),
                        ),
                    ],
                ),
                ParityNode::text(
                    "One component, zero duplicate closures.",
                    "w-full text-xs text-zinc-600 dark:text-zinc-400",
                ),
                ParityNode::col(
                    "w-full p-2.5 gap-1 bg-zinc-100 dark:bg-zinc-800 border border-zinc-200 dark:border-zinc-700 rounded-xl",
                    vec![
                        ParityNode::text("Cipher", "text-xs text-zinc-500 dark:text-zinc-400"),
                        ParityNode::text(
                            "XChaCha20",
                            "text-xs font-mono font-bold text-zinc-900 dark:text-[#F5E027]",
                        ),
                    ],
                ),
                ParityNode::button(
                    "w-full px-3 py-2 justify-center bg-zinc-900 dark:bg-[#F5E027] rounded-lg",
                    ParityNode::text(
                        "Continue",
                        "text-xs font-bold text-white dark:text-[#141416]",
                    ),
                ),
            ],
        )],
    )
}

/// Page 14: Dark Mode (`dark:`) & Semantic Theme Tokens (`IssTheme`) rendered side-by-side
/// (Light left, Dark right) from the EXACT same declarative `ParityNode`.
pub fn page_14_dark_mode() -> ParityFixture {
    let card = dark_mode_card_node();
    ParityFixture::standard(
        "page_14_dark_mode",
        "Page 14: Dark Mode (`dark:`) & `IssTheme` (Light vs Dark side-by-side)",
        98.0,
        ParityNode::row(
            "w-full h-full bg-zinc-950",
            vec![
                ParityNode::theme_scope(false, card.clone()),
                ParityNode::theme_scope(true, card),
            ],
        ),
    )
}

/// Page 15: Position / Stack Overlays (`relative`, `absolute`, `inset-0`, `top-*`, `right-*`,
/// `bottom-*`, `left-*`, `z-*`): icon unread badge, selectable card with `#F5E027` check badge,
/// and bottom-center floating smoked-glass pill toast over a dark surface.
pub fn page_15_overlays() -> ParityFixture {
    ParityFixture::standard(
        "page_15_overlays",
        "Page 15: Position & Stack Overlays (`relative`, `absolute`, `inset-0`, `top/right/bottom/left`, `z-*`)",
        98.0,
        ParityNode::col(
            "w-full h-full p-4 gap-4 bg-zinc-950",
            vec![
                // Top row: icon tile with overhanging unread badge + selectable card with #F5E027 badge
                ParityNode::row(
                    "w-full gap-4 items-center",
                    vec![
                        // 1. Icon tile with top-right unread count badge
                        ParityNode::stack(
                            "relative size-16 bg-zinc-900 border border-zinc-700 rounded-2xl",
                            vec![
                                ParityNode::box_with(
                                    "w-full h-full items-center justify-center",
                                    ParityNode::empty_box("size-7 bg-sky-500 rounded-lg"),
                                ),
                                ParityNode::box_with(
                                    "absolute -top-1.5 -right-1.5 px-2 py-0.5 bg-rose-500 border-2 border-zinc-950 rounded-full z-20",
                                    ParityNode::text("9", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                        // 2. Selectable card with top-right #F5E027 check badge
                        ParityNode::stack(
                            "relative flex-1 p-3.5 bg-[#141416] border-2 border-[#F5E027] rounded-2xl",
                            vec![
                                ParityNode::col(
                                    "w-full gap-1",
                                    vec![
                                        ParityNode::text(
                                            "Hardware Passkey",
                                            "text-sm font-bold text-white",
                                        ),
                                        ParityNode::text(
                                            "YubiKey 5C NFC enrolled",
                                            "text-xs text-zinc-400",
                                        ),
                                    ],
                                ),
                                ParityNode::box_with(
                                    "absolute top-2.5 right-2.5 size-6 items-center justify-center bg-[#F5E027] rounded-full z-10",
                                    ParityNode::text("OK", "text-[10px] font-bold text-[#141416]"),
                                ),
                            ],
                        ),
                    ],
                ),
                // 3. Dark surface with bottom-center floating smoked-glass pill toast
                ParityNode::stack(
                    "relative w-full flex-1 bg-[#141416] border border-zinc-800 rounded-2xl overflow-hidden",
                    vec![
                        // Base surface content
                        ParityNode::col(
                            "w-full h-full p-3.5 gap-2.5",
                            vec![
                                ParityNode::row(
                                    "w-full p-2.5 justify-between items-center bg-zinc-900 border border-zinc-800 rounded-xl",
                                    vec![
                                        ParityNode::text("GitHub SSH Key", "text-xs font-semibold text-zinc-200"),
                                        ParityNode::text("Ed25519", "text-xs font-mono text-zinc-400"),
                                    ],
                                ),
                                ParityNode::row(
                                    "w-full p-2.5 justify-between items-center bg-zinc-900 border border-zinc-800 rounded-xl",
                                    vec![
                                        ParityNode::text("Cloudflare API", "text-xs font-semibold text-zinc-200"),
                                        ParityNode::text("Token", "text-xs font-mono text-zinc-400"),
                                    ],
                                ),
                                ParityNode::row(
                                    "w-full p-2.5 justify-between items-center bg-zinc-900 border border-zinc-800 rounded-xl",
                                    vec![
                                        ParityNode::text("Linear OAuth", "text-xs font-semibold text-zinc-200"),
                                        ParityNode::text("Active", "text-xs font-semibold text-emerald-400"),
                                    ],
                                ),
                            ],
                        ),
                        // Bottom-center floating smoked-glass pill toast (`absolute bottom-3 inset-x-0`)
                        ParityNode::row(
                            "absolute bottom-3 inset-x-0 justify-center z-30",
                            vec![ParityNode::row(
                                "px-3.5 py-2 gap-2 items-center bg-[#18181B]/95 border border-white/15 rounded-full shadow-lg",
                                vec![
                                    ParityNode::empty_box("size-2 bg-[#F5E027] rounded-full"),
                                    ParityNode::text(
                                        "Copied to clipboard",
                                        "text-xs font-semibold text-white",
                                    ),
                                ],
                            )],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 16: Aspect Ratio (`aspect-square`, `aspect-video`, `aspect-4/3`, `aspect-[3/2]`, `aspect-auto`, `aspect-21/9`).
pub fn page_16_aspect_ratio() -> ParityFixture {
    ParityFixture::standard(
        "page_16_aspect_ratio",
        "Page 16: Aspect Ratio (`aspect-square`, `aspect-video`, `aspect-4/3`, `aspect-[3/2]`, `aspect-auto`)",
        99.0,
        ParityNode::col(
            "w-full h-full p-4 gap-3 bg-zinc-950",
            vec![
                // Row 1: width-driven aspect ratios (96x96, 160x90, 128x96)
                ParityNode::row(
                    "w-full gap-3 items-start",
                    vec![
                        ParityNode::empty_box(
                            "w-24 aspect-square bg-sky-500 border-2 border-sky-300 rounded-xl overflow-hidden",
                        ),
                        ParityNode::empty_box(
                            "w-40 aspect-video bg-[#F5E027] border-2 border-amber-200 rounded-xl",
                        ),
                        ParityNode::empty_box(
                            "w-32 aspect-4/3 bg-emerald-500 border-2 border-emerald-300 rounded-xl",
                        ),
                    ],
                ),
                // Row 2: height-driven `h-20 aspect-[3/2]` (120x80), `w-28 aspect-auto`, and `w-[168px] aspect-21/9` (168x72)
                ParityNode::row(
                    "w-full gap-3 items-start",
                    vec![
                        ParityNode::empty_box(
                            "h-20 aspect-[3/2] bg-violet-500 border-2 border-violet-300 rounded-xl",
                        ),
                        ParityNode::box_with(
                            "w-28 aspect-auto p-3 bg-zinc-800 border border-zinc-700 rounded-xl",
                            ParityNode::text("aspect-auto", "text-xs font-mono text-zinc-200"),
                        ),
                        ParityNode::empty_box(
                            "w-[168px] aspect-21/9 bg-rose-500 border-2 border-rose-300 rounded-xl",
                        ),
                    ],
                ),
                // Row 3: fluid `w-full aspect-video` cards inside 3-col grid (each 144x81)
                ParityNode::grid(
                    "w-full grid-cols-3 gap-2",
                    vec![
                        ParityNode::empty_box(
                            "w-full aspect-video bg-indigo-500 border border-indigo-300 rounded-xl overflow-hidden",
                        ),
                        ParityNode::empty_box(
                            "w-full aspect-video bg-teal-500 border border-teal-300 rounded-xl overflow-hidden",
                        ),
                        ParityNode::empty_box(
                            "w-full aspect-video bg-amber-500 border border-amber-300 rounded-xl overflow-hidden",
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 17: Columns (`columns-3 gap-3` masonry with variable-height & aspect-ratio cards + `columns-[140px] gap-2`).
pub fn page_17_columns() -> ParityFixture {
    ParityFixture::standard(
        "page_17_columns",
        "Page 17: Columns (`columns-3 gap-3` masonry + `columns-[140px] gap-2` responsive auto-count)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-3 bg-zinc-950",
            vec![
                // Top: `columns-3 gap-3` masonry with variable-height colored + aspect-ratio cards
                ParityNode::columns(
                    "w-full columns-3 gap-3",
                    vec![
                        ParityNode::empty_box(
                            "w-full aspect-video mb-2.5 bg-sky-500 border border-sky-300 rounded-xl break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-16 mb-2.5 bg-zinc-800 border border-zinc-700 rounded-xl break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-14 mb-2.5 bg-[#F5E027] rounded-xl break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full aspect-[16/10] mb-2.5 bg-emerald-500 border border-emerald-300 rounded-xl break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-24 mb-2.5 bg-violet-500 border border-violet-300 rounded-xl break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-12 mb-2.5 bg-rose-500 border border-rose-300 rounded-xl break-inside-avoid",
                        ),
                    ],
                ),
                // Divider rule
                ParityNode::empty_box("w-full h-[1px] bg-zinc-800"),
                // Bottom: `columns-[140px] gap-2` responsive auto-count check (floor((456+8)/(140+8)) = 3 cols)
                ParityNode::columns(
                    "w-full columns-[140px] gap-2",
                    vec![
                        ParityNode::empty_box(
                            "w-full h-10 mb-2 bg-indigo-500 rounded-lg break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-12 mb-2 bg-cyan-500 rounded-lg break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-12 mb-2 bg-amber-400 rounded-lg break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-10 mb-2 bg-teal-500 rounded-lg break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-10 mb-2 bg-fuchsia-500 rounded-lg break-inside-avoid",
                        ),
                        ParityNode::empty_box(
                            "w-full h-12 mb-2 bg-lime-500 rounded-lg break-inside-avoid",
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 18: Column Breaks (`break-after-column`, `break-before-column`, `break-inside-avoid-column`).
pub fn page_18_column_breaks() -> ParityFixture {
    ParityFixture::standard(
        "page_18_column_breaks",
        "Page 18: Column Breaks (`break-after-column`, `break-before-column`, `break-inside-avoid-column`)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-2.5 bg-zinc-950",
            vec![
                ParityNode::columns(
                    "w-full columns-3 gap-3",
                    vec![
                        // Col 1: short card forcing immediate column break after itself
                        ParityNode::col(
                            "w-full p-2.5 mb-2.5 gap-1 bg-sky-500/20 border border-sky-400/50 rounded-xl break-inside-avoid-column break-after-column",
                            vec![
                                ParityNode::text("Col 1 Stop", "text-xs font-bold text-sky-300"),
                                ParityNode::text("break-after", "text-xs font-mono text-zinc-300"),
                                ParityNode::empty_box("w-full h-8 bg-sky-500 rounded-lg"),
                            ],
                        ),
                        // Col 2: two intact multi-row cards protected by `break-inside-avoid-column`
                        ParityNode::col(
                            "w-full p-2.5 mb-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl break-inside-avoid-column",
                            vec![
                                ParityNode::text("Auth Keys", "text-xs font-bold text-white"),
                                ParityNode::empty_box("w-full h-6 bg-zinc-800 rounded-md"),
                                ParityNode::empty_box("w-full h-6 bg-zinc-800 rounded-md"),
                            ],
                        ),
                        ParityNode::col(
                            "w-full p-2.5 mb-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl break-inside-avoid-column",
                            vec![
                                ParityNode::text("Audit Log", "text-xs font-bold text-white"),
                                ParityNode::empty_box("w-full h-6 bg-emerald-500/40 rounded-md"),
                                ParityNode::empty_box("w-full h-6 bg-zinc-800 rounded-md"),
                            ],
                        ),
                        // Col 3: header card explicitly starting a fresh column via `break-before-column`
                        ParityNode::col(
                            "w-full p-2.5 mb-2.5 gap-0.5 bg-[#F5E027] rounded-xl break-before-column break-inside-avoid-column",
                            vec![
                                ParityNode::text("Col 3 Start", "text-xs font-bold text-[#141416]"),
                                ParityNode::text("break-before", "text-xs font-mono text-[#141416]"),
                            ],
                        ),
                        ParityNode::col(
                            "w-full p-2.5 mb-2.5 gap-1.5 bg-zinc-900 border border-emerald-500/40 rounded-xl break-inside-avoid-column",
                            vec![
                                ParityNode::text("Intact Block", "text-xs font-semibold text-emerald-300"),
                                ParityNode::empty_box("w-full h-10 bg-emerald-500/30 rounded-lg"),
                                ParityNode::empty_box("w-full h-10 bg-violet-500/40 rounded-lg"),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 19: Box Decoration Break (`box-decoration-clone` vs `box-decoration-slice`).
pub fn page_19_box_decoration() -> ParityFixture {
    ParityFixture::standard(
        "page_19_box_decoration",
        "Page 19: Box Decoration Break (`box-decoration-clone` vs `box-decoration-slice`)",
        97.5,
        ParityNode::col(
            "w-full h-full p-3 gap-2.5 bg-zinc-950",
            vec![
                // Top row: side-by-side 2-line highlight badges (`clone` vs `slice`)
                ParityNode::row(
                    "w-full gap-3",
                    vec![
                        ParityNode::col(
                            "flex-1 p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-2xl",
                            vec![
                                ParityNode::text(
                                    "box-decoration-clone",
                                    "text-xs font-mono font-bold text-zinc-400",
                                ),
                                ParityNode::inline_box(
                                    "Hello\nWorld",
                                    "box-decoration-clone px-2 py-0.5 bg-[#F5E027] text-[#141416] text-xl leading-9 font-bold rounded-md",
                                ),
                                ParityNode::inline_box(
                                    "Cloned\nBorder",
                                    "box-decoration-clone px-2.5 py-0.5 bg-sky-500/20 border border-sky-400 text-sky-200 text-sm leading-7 font-semibold rounded-lg",
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "flex-1 p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-2xl",
                            vec![
                                ParityNode::text(
                                    "box-decoration-slice",
                                    "text-xs font-mono font-bold text-zinc-400",
                                ),
                                ParityNode::inline_box(
                                    "Hello\nWorld",
                                    "box-decoration-slice px-2 py-0.5 bg-[#F5E027] text-[#141416] text-xl leading-9 font-bold rounded-md",
                                ),
                                ParityNode::inline_box(
                                    "Sliced\nBorder",
                                    "box-decoration-slice px-2.5 py-0.5 bg-sky-500/20 border border-sky-400 text-sky-200 text-sm leading-7 font-semibold rounded-lg",
                                ),
                            ],
                        ),
                    ],
                ),
                // Bottom row: 3-line comparison showing middle fragment behavior
                ParityNode::row(
                    "w-full p-3 gap-4 bg-zinc-900 border border-zinc-800 rounded-2xl",
                    vec![
                        ParityNode::col(
                            "flex-1 gap-1",
                            vec![ParityNode::inline_box(
                                "First line\nMiddle row\nFinal line",
                                "box-decoration-clone px-2 py-0.5 bg-emerald-500/25 border border-emerald-400 text-emerald-200 text-xs leading-6 font-semibold rounded-md",
                            )],
                        ),
                        ParityNode::col(
                            "flex-1 gap-1",
                            vec![ParityNode::inline_box(
                                "First line\nMiddle row\nFinal line",
                                "box-decoration-slice px-2 py-0.5 bg-emerald-500/25 border border-emerald-400 text-emerald-200 text-xs leading-6 font-semibold rounded-md",
                            )],
                        ),
                    ],
                ),
            ],
        ),
    )
}
