//! 19 Tailwind CSS v4 documentation parity fixtures (Pages 1-19).
//!
//! Each fixture is expressed once via [`ParityNode`] using canonical Tailwind CSS v4 utility
//! classes and renders identically into BOTH:
//! - an Iced widget tree (`iss::box_tw`, `iss::row_tw`, `iss::col_tw`, `iss::flex_tw`, `iss::grid_tw`, `iss::columns_tw`, `iss::inline_box_tw`, `iss::stack_tw`, `iss::text_tw`, `iss::button_tw`)
//! - an HTML document using `iss_core::parse_classes(classes).unwrap().resolve(width, is_dark).to_inline_css()`

use std::cell::RefCell;
use std::sync::OnceLock;

thread_local! {
    static EXTRA_KEYFRAMES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

use iced::widget::{image as iced_image, Space};
use iced::{Element, Theme};
use iss::{
    box_tw, button_tw, col_tw, columns_tw, flex_tw, flow_tw, grid_tw, image_tw, inline_box_tw,
    interpolate_styles, list_item_tw, list_tw, row_tw, stack_tw, svg_tw, table_caption_tw,
    table_cell_tw, table_header_cell_tw, table_row_tw, table_tw, table_with_caption_tw, text_tw,
    IssColor, IssContext, SvgFillRule, SvgLineCap, SvgLineJoin, SvgScene,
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
    /// CSS Float/Clear block formatting context (`flow_tw`).
    Flow {
        classes: &'static str,
        children: Vec<ParityNode>,
    },
    /// Replaced-media raster image (`image_tw`) using the shared deterministic geometric test pattern.
    TestImage {
        classes: &'static str,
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
    /// Styled HTML/ISS list (`list_tw`: `<ul>` or `<ol>`).
    List {
        classes: &'static str,
        children: Vec<ParityNode>,
    },
    /// Styled list item (`list_item_tw`: `<li>`).
    ListItem {
        content: &'static str,
        classes: &'static str,
    },
    /// Scopes `dark:` resolution for its subtree without altering layout geometry.
    ThemeScope {
        is_dark: bool,
        child: Box<ParityNode>,
    },
    /// HTML/ISS `<table>` with optional `<caption>` and rows of `<th>`/`<td>` cells.
    Table {
        classes: &'static str,
        caption: Option<(&'static str, Box<ParityNode>)>,
        rows: Vec<ParityTableRow>,
    },
    /// Deterministic mid-frame keyframe animation snapshot (`animate-spin/ping/pulse/bounce`).
    AnimatedBox {
        classes: &'static str,
        time_secs: f32,
        child: Option<Box<ParityNode>>,
    },
    /// Deterministic mid-frame CSS transition snapshot (`interpolate_styles` vs paused Chromium transition keyframes).
    TransitionBox {
        from_classes: &'static str,
        to_classes: &'static str,
        elapsed_ms: f32,
        child: Option<Box<ParityNode>>,
    },
    /// Vector `<svg>` scene (`svg_tw`) testing `fill-*`, `stroke-*`, and `stroke-<n>`.
    Svg {
        scene: SvgScene,
        classes: &'static str,
    },
    /// Scopes responsive breakpoint viewport width for its subtree without altering layout geometry.
    ViewportScope {
        width: f32,
        child: Box<ParityNode>,
    },
}

#[derive(Clone)]
pub struct ParityTableCell {
    pub classes: &'static str,
    pub is_header: bool,
    pub child: ParityNode,
}

#[derive(Clone)]
pub struct ParityTableRow {
    pub classes: &'static str,
    pub cells: Vec<ParityTableCell>,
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

    pub fn flow(classes: &'static str, children: Vec<ParityNode>) -> Self {
        Self::Flow { classes, children }
    }

    pub fn test_image(classes: &'static str) -> Self {
        Self::TestImage { classes }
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

    pub fn list(classes: &'static str, children: Vec<ParityNode>) -> Self {
        Self::List { classes, children }
    }

    pub fn list_item(content: &'static str, classes: &'static str) -> Self {
        Self::ListItem { content, classes }
    }

    pub fn theme_scope(is_dark: bool, child: ParityNode) -> Self {
        Self::ThemeScope {
            is_dark,
            child: Box::new(child),
        }
    }

    pub fn table(
        classes: &'static str,
        caption: Option<(&'static str, ParityNode)>,
        rows: Vec<ParityTableRow>,
    ) -> Self {
        Self::Table {
            classes,
            caption: caption.map(|(c, n)| (c, Box::new(n))),
            rows,
        }
    }

    pub fn table_row(classes: &'static str, cells: Vec<ParityTableCell>) -> ParityTableRow {
        ParityTableRow { classes, cells }
    }

    pub fn table_cell(classes: &'static str, child: ParityNode) -> ParityTableCell {
        ParityTableCell {
            classes,
            is_header: false,
            child,
        }
    }

    pub fn table_header(classes: &'static str, child: ParityNode) -> ParityTableCell {
        ParityTableCell {
            classes,
            is_header: true,
            child,
        }
    }

    pub fn animated_box(classes: &'static str, time_secs: f32, child: Option<ParityNode>) -> Self {
        Self::AnimatedBox {
            classes,
            time_secs,
            child: child.map(Box::new),
        }
    }

    pub fn transition_box(
        from_classes: &'static str,
        to_classes: &'static str,
        elapsed_ms: f32,
        child: Option<ParityNode>,
    ) -> Self {
        Self::TransitionBox {
            from_classes,
            to_classes,
            elapsed_ms,
            child: child.map(Box::new),
        }
    }

    pub fn svg(scene: SvgScene, classes: &'static str) -> Self {
        Self::Svg { scene, classes }
    }

    pub fn viewport_scope(width: f32, child: ParityNode) -> Self {
        Self::ViewportScope {
            width,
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
                inline_box_tw(content, style)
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
            Self::Flow { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let elems: Vec<ParityElement> = children
                    .iter()
                    .map(|c| c.to_iced_with(viewport_width, is_dark))
                    .collect();
                flow_tw(elems, style)
            }
            Self::TestImage { classes } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                image_tw(test_pattern_handle(), style)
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
            Self::List { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let elems: Vec<ParityElement> = children
                    .iter()
                    .map(|c| c.to_iced_with(viewport_width, is_dark))
                    .collect();
                list_tw(elems, style)
            }
            Self::ListItem { content, classes } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                list_item_tw(*content, style)
            }
            Self::ThemeScope { is_dark: d, child } => child.to_iced_with(viewport_width, *d),
            Self::Table {
                classes,
                caption,
                rows,
            } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let iced_rows = rows.iter().map(|r| {
                    let rstyle = iss_core::parse_classes(r.classes)
                        .expect("valid fixture classes")
                        .resolve(viewport_width, is_dark);
                    let cells = r.cells.iter().map(|c| {
                        let cstyle = iss_core::parse_classes(c.classes)
                            .expect("valid fixture classes")
                            .resolve(viewport_width, is_dark);
                        let elem = c.child.to_iced_with(viewport_width, is_dark);
                        if c.is_header {
                            table_header_cell_tw(elem, cstyle)
                        } else {
                            table_cell_tw(elem, cstyle)
                        }
                    });
                    table_row_tw(cells, rstyle)
                });
                if let Some((cap_cls, cap_node)) = caption {
                    let cap_style = iss_core::parse_classes(cap_cls)
                        .expect("valid fixture classes")
                        .resolve(viewport_width, is_dark);
                    let cap = table_caption_tw(cap_node.to_iced_with(viewport_width, is_dark), cap_style);
                    table_with_caption_tw(cap, iced_rows, style)
                } else {
                    table_tw(iced_rows, style)
                }
            }
            Self::AnimatedBox {
                classes,
                time_secs,
                child,
            } => {
                let ctx = IssContext::with_theme(viewport_width, is_dark)
                    .with_animation_time(*time_secs);
                let style = ctx.resolve(*classes);
                let inner: ParityElement = match child {
                    Some(c) => c.to_iced_with(viewport_width, is_dark),
                    None => Space::new(0, 0).into(),
                };
                box_tw(inner, style)
            }
            Self::TransitionBox {
                from_classes,
                to_classes,
                elapsed_ms,
                child,
            } => {
                let from_s = iss_core::parse_classes(from_classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let to_s = iss_core::parse_classes(to_classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let style = interpolate_styles(from_s, to_s, *elapsed_ms);
                let inner: ParityElement = match child {
                    Some(c) => c.to_iced_with(viewport_width, is_dark),
                    None => Space::new(0, 0).into(),
                };
                box_tw(inner, style)
            }
            Self::Svg { scene, classes } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                svg_tw(scene.clone(), style)
            }
            Self::ViewportScope { width, child } => child.to_iced_with(*width, is_dark),
        }
    }

    /// Emits exact HTML markup at default `480px` light context.
    pub fn to_html(&self) -> String {
        self.to_html_with(VIEWPORT_WIDTH as f32, false)
    }

    /// Emits exact HTML markup styled by `iss_core::parse_classes(classes).resolve(...).to_inline_css()`.
    pub fn to_html_with(&self, viewport_width: f32, is_dark: bool) -> String {
        self.to_html_ctx(viewport_width, is_dark, false, false)
    }

    fn to_html_ctx(
        &self,
        viewport_width: f32,
        is_dark: bool,
        parent_stretch_x: bool,
        parent_stretch_y: bool,
    ) -> String {
        match self {
            Self::Box { classes, child } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let mut css = String::from(
                    "display: flex; align-items: flex-start; justify-content: flex-start;",
                );
                let abs_stretch_x = matches!(
                    style.position(),
                    Some(iss_core::Position::Absolute | iss_core::Position::Fixed)
                ) && style
                    .pos_left()
                    .is_some_and(iss_core::IssOffset::is_definite)
                    && style
                        .pos_right()
                        .is_some_and(iss_core::IssOffset::is_definite);
                let abs_stretch_y = matches!(
                    style.position(),
                    Some(iss_core::Position::Absolute | iss_core::Position::Fixed)
                ) && style
                    .pos_top()
                    .is_some_and(iss_core::IssOffset::is_definite)
                    && style
                        .pos_bottom()
                        .is_some_and(iss_core::IssOffset::is_definite);
                let has_ratio = matches!(
                    style.get_aspect_ratio(),
                    Some(iss_core::AspectRatio::Ratio(_, _))
                );
                let is_block_fill = style.display() == Some(iss_core::Display::Block)
                    && !matches!(
                        style.as_style_ref().float(),
                        Some(
                            iss_core::Float::Left
                                | iss_core::Float::Right
                                | iss_core::Float::Start
                                | iss_core::Float::End
                        )
                    );
                let self_stretch_x = style.hot.flags.justify_self() == Some(iss_core::JustifySelf::Stretch)
                    || (parent_stretch_x
                        && matches!(style.hot.flags.justify_self(), None | Some(iss_core::JustifySelf::Auto)));
                let self_stretch_y = style.hot.flags.align_self() == Some(iss_core::AlignSelf::Stretch)
                    || (parent_stretch_y
                        && matches!(style.hot.flags.align_self(), None | Some(iss_core::AlignSelf::Auto)));
                let flex_1_like = style.is_flex_grow()
                    && style.flex_basis() == Some(iss_core::IssLength::Percent(0.0));
                let has_definite_w = style.effective_width().is_some()
                    || flex_1_like
                    || abs_stretch_x
                    || is_block_fill
                    || self_stretch_x;
                let has_definite_h =
                    style.effective_height().is_some() || abs_stretch_y || self_stretch_y;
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
                let abs_stretch_x = style.position() == Some(iss_core::Position::Absolute)
                    && style.pos_left().is_some()
                    && style.pos_right().is_some();
                let self_stretch_x = style.hot.flags.justify_self() == Some(iss_core::JustifySelf::Stretch)
                    || (parent_stretch_x
                        && matches!(style.hot.flags.justify_self(), None | Some(iss_core::JustifySelf::Auto)));
                if style.effective_width().is_none()
                    && !style.is_flex_grow()
                    && !abs_stretch_x
                    && !self_stretch_x
                {
                    css.push_str(" width: fit-content;");
                }
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let f_stretch_y = style.align_items() == Some(iss_core::AlignItems::Stretch);
                let inner = render_children_with_dividers_ctx(
                    children,
                    &style,
                    false,
                    viewport_width,
                    is_dark,
                    false,
                    f_stretch_y,
                );
                format!(r#"<div style="{css}">{inner}</div>"#)
            }
            Self::Col { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let mut css =
                    String::from("display: flex; flex-direction: column; align-items: flex-start;");
                let abs_stretch_x = style.position() == Some(iss_core::Position::Absolute)
                    && style.pos_left().is_some()
                    && style.pos_right().is_some();
                let self_stretch_x = style.hot.flags.justify_self() == Some(iss_core::JustifySelf::Stretch)
                    || (parent_stretch_x
                        && matches!(style.hot.flags.justify_self(), None | Some(iss_core::JustifySelf::Auto)));
                if style.effective_width().is_none()
                    && !style.is_flex_grow()
                    && !abs_stretch_x
                    && !self_stretch_x
                {
                    css.push_str(" width: fit-content;");
                }
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let f_stretch_x = style.align_items() == Some(iss_core::AlignItems::Stretch);
                let inner = render_children_with_dividers_ctx(
                    children,
                    &style,
                    true,
                    viewport_width,
                    is_dark,
                    f_stretch_x,
                    false,
                );
                format!(r#"<div style="{css}">{inner}</div>"#)
            }
            Self::Flex { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let is_row = matches!(
                    style.flex_direction(),
                    Some(iss_core::FlexDirection::Row | iss_core::FlexDirection::RowReverse)
                );
                let mut css = if is_row {
                    String::from("display: flex; flex-direction: row; align-items: flex-start;")
                } else {
                    String::from("display: flex; flex-direction: column; align-items: flex-start;")
                };
                let abs_stretch_x = style.position() == Some(iss_core::Position::Absolute)
                    && style.pos_left().is_some()
                    && style.pos_right().is_some();
                let self_stretch_x = style.hot.flags.justify_self() == Some(iss_core::JustifySelf::Stretch)
                    || (parent_stretch_x
                        && matches!(style.hot.flags.justify_self(), None | Some(iss_core::JustifySelf::Auto)));
                if style.effective_width().is_none()
                    && !style.is_flex_grow()
                    && !abs_stretch_x
                    && !self_stretch_x
                {
                    css.push_str(" width: fit-content;");
                }
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let stretch_cross = style.align_items() == Some(iss_core::AlignItems::Stretch);
                let inner = render_children_with_dividers_ctx(
                    children,
                    &style,
                    !is_row,
                    viewport_width,
                    is_dark,
                    !is_row && stretch_cross,
                    is_row && stretch_cross,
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
                let g_stretch_x = matches!(
                    style.hot.flags.justify_items(),
                    None | Some(iss_core::JustifyItems::Stretch | iss_core::JustifyItems::Normal)
                );
                let g_stretch_y = style.align_items() == Some(iss_core::AlignItems::Stretch);
                let inner: String = children
                    .iter()
                    .map(|c| c.to_html_ctx(viewport_width, is_dark, g_stretch_x, g_stretch_y))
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
                let font_sz = style.font_size().unwrap_or(16.0);
                let line_h = match style.resolved_line_height() {
                    Some(iss_core::LineHeight::Absolute(px)) => px,
                    Some(iss_core::LineHeight::Relative(r)) => (font_sz * r).round(),
                    None => (font_sz * 1.3).round(),
                };
                let mut wrap_css = format!(
                    "display: block; font-size: {font_sz}px; line-height: {line_h}px;"
                );
                if let Some(ta) = style.text_align() {
                    wrap_css.push_str(match ta {
                        iss_core::TextAlign::Left | iss_core::TextAlign::Start => {
                            " text-align: left;"
                        }
                        iss_core::TextAlign::Center => " text-align: center;",
                        iss_core::TextAlign::Right | iss_core::TextAlign::End => {
                            " text-align: right;"
                        }
                        iss_core::TextAlign::Justify => " text-align: justify;",
                    });
                }
                if let Some(w) = style.effective_width() {
                    match w {
                        iss_core::IssLength::Full => wrap_css.push_str(" width: 100%;"),
                        iss_core::IssLength::Px(px) => {
                            wrap_css.push_str(&format!(" width: {px}px;"));
                        }
                        _ => {}
                    }
                }
                let mut span_style = style;
                span_style.hot.width = None;
                span_style.hot.height = None;
                span_style.hot.margin = [iss_core::OptF32::NONE; 4];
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
                if style.effective_width().is_none() && !style.is_flex_grow() {
                    css.push_str(" width: fit-content;");
                }
                if style.effective_height().is_none() {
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
            Self::Flow { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let mut css = String::from("display: flow-root;");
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
            Self::TestImage { classes } => {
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
                let data_url = test_pattern_data_url();
                format!(r#"<img src="{data_url}" style="{css}" />"#)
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
                let sref = style.as_style_ref();
                let text_body: &str = match sref.content_value() {
                    Some(iss_core::ContentValue::None) => "",
                    Some(iss_core::ContentValue::Text) => {
                        sref.content_str().unwrap_or(*content)
                    }
                    None => content,
                };
                format!(r#"<span style="{css}">{text_body}</span>"#)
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
            Self::List { classes, children } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let tag = if matches!(
                    style.as_style_ref().list_style_type(),
                    Some(iss_core::ListStyleType::Decimal)
                ) {
                    "ol"
                } else {
                    "ul"
                };
                let mut css = String::from("display: flex; flex-direction: column;");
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
                format!(r#"<{tag} style="{css}">{inner}</{tag}>"#)
            }
            Self::ListItem { content, classes } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let mut css = String::from("display: list-item;");
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                format!(r#"<li style="{css}">{content}</li>"#)
            }
            Self::ThemeScope { is_dark: d, child } => child.to_html_with(viewport_width, *d),
            Self::Table {
                classes,
                caption,
                rows,
            } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let mut tcss = String::new();
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    tcss.push_str(&inline);
                    tcss.push(';');
                }
                let mut inner = String::new();
                if let Some((cap_cls, cap_node)) = caption {
                    let cstyle = iss_core::parse_classes(cap_cls)
                        .expect("valid fixture classes")
                        .resolve(viewport_width, is_dark);
                    let cinline = cstyle.to_inline_css();
                    let cap_html = cap_node.to_html_with(viewport_width, is_dark);
                    inner.push_str(&format!(r#"<caption style="{cinline};">{cap_html}</caption>"#));
                }
                inner.push_str("<tbody>");
                for r in rows {
                    let rstyle = iss_core::parse_classes(r.classes)
                        .expect("valid fixture classes")
                        .resolve(viewport_width, is_dark);
                    let rinline = rstyle.to_inline_css();
                    inner.push_str(&format!(r#"<tr style="{rinline};">"#));
                    for c in &r.cells {
                        let cstyle = iss_core::parse_classes(c.classes)
                            .expect("valid fixture classes")
                            .resolve(viewport_width, is_dark);
                        let cinline = cstyle.to_inline_css();
                        let tag = if c.is_header { "th" } else { "td" };
                        let cell_html = c.child.to_html_with(viewport_width, is_dark);
                        inner.push_str(&format!(r#"<{tag} style="{cinline};">{cell_html}</{tag}>"#));
                    }
                    inner.push_str("</tr>");
                }
                inner.push_str("</tbody>");
                format!(r#"<table style="{tcss}">{inner}</table>"#)
            }
            Self::AnimatedBox {
                classes,
                time_secs,
                child,
            } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let mut css = String::from(
                    "display: flex; align-items: flex-start; justify-content: flex-start;",
                );
                if style.effective_width().is_none() {
                    css.push_str(" width: fit-content;");
                }
                if style.effective_height().is_none() {
                    css.push_str(" height: fit-content;");
                }
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                css.push_str(&format!(
                    " animation-delay: -{time_secs}s; animation-play-state: paused;"
                ));
                let inner = child
                    .as_deref()
                    .map_or_else(String::new, |c| c.to_html_with(viewport_width, is_dark));
                format!(r#"<div style="{css}">{inner}</div>"#)
            }
            Self::TransitionBox {
                from_classes,
                to_classes,
                elapsed_ms,
                child,
            } => {
                let from_s = iss_core::parse_classes(from_classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let to_s = iss_core::parse_classes(to_classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let dur = to_s
                    .get_transition_duration_ms()
                    .or_else(|| from_s.get_transition_duration_ms())
                    .unwrap_or(150.0);
                let delay = to_s
                    .get_transition_delay_ms()
                    .or_else(|| from_s.get_transition_delay_ms())
                    .unwrap_or(0.0);
                let timing_css = match to_s
                    .get_transition_timing()
                    .or_else(|| from_s.get_transition_timing())
                {
                    Some(iss_core::TransitionTiming::Linear) => String::from("linear"),
                    Some(iss_core::TransitionTiming::In) => {
                        String::from("cubic-bezier(0.4, 0, 1, 1)")
                    }
                    Some(iss_core::TransitionTiming::Out) => {
                        String::from("cubic-bezier(0, 0, 0.2, 1)")
                    }
                    Some(iss_core::TransitionTiming::InOut) | None => {
                        String::from("cubic-bezier(0.4, 0, 0.2, 1)")
                    }
                    Some(iss_core::TransitionTiming::Initial) => String::from("ease"),
                    Some(iss_core::TransitionTiming::CubicBezier) => {
                        let [x1, y1, x2, y2] = to_s
                            .get_transition_bezier()
                            .or_else(|| from_s.get_transition_bezier())
                            .unwrap_or([0.4, 0.0, 0.2, 1.0]);
                        format!("cubic-bezier({x1}, {y1}, {x2}, {y2})")
                    }
                    Some(iss_core::TransitionTiming::Steps) => {
                        let (cnt, pos) = to_s
                            .get_transition_steps()
                            .or_else(|| from_s.get_transition_steps())
                            .unwrap_or((1, iss_core::StepPosition::JumpEnd));
                        let ps = match pos {
                            iss_core::StepPosition::JumpEnd => "jump-end",
                            iss_core::StepPosition::JumpStart => "jump-start",
                            iss_core::StepPosition::JumpNone => "jump-none",
                            iss_core::StepPosition::JumpBoth => "jump-both",
                        };
                        format!("steps({cnt}, {ps})")
                    }
                    Some(iss_core::TransitionTiming::Custom) => String::from("linear"),
                };
                let from_css = from_s.to_inline_css();
                let to_css = to_s.to_inline_css();
                let anim_name = EXTRA_KEYFRAMES.with(|kf| {
                    let mut list = kf.borrow_mut();
                    let name = format!("iss_tr_{}", list.len());
                    list.push(format!(
                        "@keyframes {name} {{ from {{ {from_css}; }} to {{ {to_css}; }} }}"
                    ));
                    name
                });
                let eff_delay = delay - elapsed_ms;
                let css = format!(
                    "display: flex; align-items: flex-start; justify-content: flex-start; {from_css}; \
                     animation: {anim_name} {dur}ms {timing_css} {eff_delay}ms 1 both paused;"
                );
                let inner = child
                    .as_deref()
                    .map_or_else(String::new, |c| c.to_html_with(viewport_width, is_dark));
                format!(r#"<div style="{css}">{inner}</div>"#)
            }
            Self::Svg { scene, classes } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let (vx, vy, vw, vh) = scene.view_box;
                let cap = match scene.line_cap {
                    SvgLineCap::Butt => "butt",
                    SvgLineCap::Round => "round",
                    SvgLineCap::Square => "square",
                };
                let join = match scene.line_join {
                    SvgLineJoin::Miter => "miter",
                    SvgLineJoin::Round => "round",
                    SvgLineJoin::Bevel => "bevel",
                };
                let rule = match scene.fill_rule {
                    SvgFillRule::NonZero => "nonzero",
                    SvgFillRule::EvenOdd => "evenodd",
                };
                let mut css = String::from("display: block;");
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let shapes = scene.shapes_html();
                format!(
                    r#"<svg viewBox="{vx} {vy} {vw} {vh}" stroke-linecap="{cap}" stroke-linejoin="{join}" fill-rule="{rule}" style="{css}">{shapes}</svg>"#
                )
            }
            Self::ViewportScope { width, child } => child.to_html_ctx(*width, is_dark, parent_stretch_x, parent_stretch_y),
        }
    }

    /// Wraps the rendered fixture HTML in a full deterministic document at `width x height`
    /// using the exact same pinned SIL OFL `Inter` and `Liberation Mono` fonts loaded into `iced_tiny_skia`.
    pub fn to_html_document_sized(&self, width: u32, height: u32, is_dark: bool) -> String {
        EXTRA_KEYFRAMES.with(|kf| kf.borrow_mut().clear());
        let body = self.to_html_with(width as f32, is_dark);
        let extra_kf = EXTRA_KEYFRAMES.with(|kf| kf.borrow().join("\n"));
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
@font-face {{
  font-family: 'Liberation Mono';
  src: url('LiberationMono-Italic.ttf') format('truetype');
  font-weight: 400;
  font-style: italic;
}}
@font-face {{
  font-family: 'Liberation Serif';
  src: url('LiberationSerif-Regular.ttf') format('truetype');
  font-weight: 400;
  font-style: normal;
}}
@font-face {{
  font-family: 'Liberation Serif';
  src: url('LiberationSerif-Bold.ttf') format('truetype');
  font-weight: 700;
  font-style: normal;
}}
@font-face {{
  font-family: 'Liberation Serif';
  src: url('LiberationSerif-Italic.ttf') format('truetype');
  font-weight: 400;
  font-style: italic;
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
@keyframes spin {{
  to {{ transform: rotate(360deg); }}
}}
@keyframes ping {{
  75%, 100% {{ transform: scale(2); opacity: 0; }}
}}
@keyframes pulse {{
  50% {{ opacity: 0.5; }}
}}
@keyframes bounce {{
  0%, 100% {{ transform: translateY(-25%); animation-timing-function: cubic-bezier(0.8, 0, 1, 1); }}
  50% {{ transform: none; animation-timing-function: cubic-bezier(0, 0, 0.2, 1); }}
}}
{extra_kf}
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

fn inject_inline_style(html: String, extra: &str) -> String {
    if let Some(idx) = html.find("style=\"") {
        let insert_at = idx + "style=\"".len();
        let mut out = String::with_capacity(html.len() + extra.len() + 2);
        out.push_str(&html[..insert_at]);
        out.push_str(extra);
        out.push(' ');
        out.push_str(&html[insert_at..]);
        out
    } else {
        html
    }
}

fn render_children_with_dividers_ctx(
    children: &[ParityNode],
    style: &iss_core::IssStyle,
    vertical_stack: bool,
    viewport_width: f32,
    is_dark: bool,
    stretch_x: bool,
    stretch_y: bool,
) -> String {
    if let Some((_, sep_css)) = style.divide_separator_css(vertical_stack) {
        if children.len() >= 2 {
            let mut out = String::new();
            let last = children.len() - 1;
            for (idx, child) in children.iter().enumerate() {
                out.push_str(&child.to_html_ctx(viewport_width, is_dark, stretch_x, stretch_y));
                if idx < last {
                    out.push_str(&format!(r#"<div style="{sep_css}"></div>"#));
                }
            }
            return out;
        }
    }
    let sref = style.as_style_ref();
    let space_px = if vertical_stack {
        sref.space_y()
    } else {
        sref.space_x()
    };
    let space_rev = if vertical_stack {
        sref.space_y_reverse()
    } else {
        sref.space_x_reverse()
    };
    let last = children.len().saturating_sub(1);
    children
        .iter()
        .enumerate()
        .map(|(idx, c)| {
            let rendered = c.to_html_ctx(viewport_width, is_dark, stretch_x, stretch_y);
            if let Some(px) = space_px {
                if !space_rev && idx > 0 {
                    let prop = if vertical_stack { "margin-top" } else { "margin-left" };
                    return inject_inline_style(rendered, &format!("{prop}: {px}px;"));
                } else if space_rev && idx < last {
                    let prop = if vertical_stack { "margin-bottom" } else { "margin-right" };
                    return inject_inline_style(rendered, &format!("{prop}: {px}px;"));
                }
            }
            rendered
        })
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

/// Returns all 54 Tailwind CSS v4 Docs parity fixture runs (Pages 1-53, with Page 13 tested at both 360px and 720px).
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
        page_20_box_display_visibility(),
        page_21_float_clear_isolation(),
        page_22_object_fit_position(),
        page_23_overflow_position_z(),
        page_24_flex_wrap_order_basis(),
        page_25_flex_grow_shrink_align(),
        page_26_grid_spans_rows_flow(),
        page_27_place_alignment(),
        page_28_sizing_spacing_logical(),
        page_29_font_style_tracking_transform(),
        page_30_text_decoration(),
        page_31_clamp_whitespace_wrap(),
        page_32_lists_indent_align(),
        page_33_bg_linear_gradients(),
        page_34_bg_radial_conic_size_pos(),
        page_35_border_styles_logical(),
        page_36_outlines(),
        page_37_shadows_inset_rings(),
        page_38_text_shadow_opacity(),
        page_39_blend_modes(),
        page_40_masks(),
        page_41_filters_color_matrix(),
        page_42_filters_blur_drop_shadow(),
        page_43_backdrop_filters_glass(),
        page_44_tables(),
        page_45_transforms_2d(),
        page_46_transforms_3d_zoom(),
        page_47_animations_transitions(),
        page_48_svg_fill_stroke(),
        page_49_accessibility_sr_only(),
        page_50_interactivity_controls(),
        page_51_interactivity_scroll_snap(),
        page_52_interactivity_cursor_pointer(),
        page_53_kitchen_sink_stress(),
    ]
}

/// Deterministic `144x96` (3:2) pixel-sharp geometric test pattern shared identically between
/// Chromium (`data:image/png;base64,...`) and `iced_tiny_skia` (`Handle::from_rgba`).
pub const TEST_PATTERN_W: u32 = 144;
pub const TEST_PATTERN_H: u32 = 96;

fn generate_test_pattern_rgba() -> Vec<u8> {
    let mut pixels = vec![0u8; (TEST_PATTERN_W * TEST_PATTERN_H * 4) as usize];
    for y in 0..TEST_PATTERN_H {
        for x in 0..TEST_PATTERN_W {
            let mut rgb = match (x < TEST_PATTERN_W / 2, y < TEST_PATTERN_H / 2) {
                (true, true) => {
                    if x < 24 && y < 24 {
                        [0x03, 0x69, 0xa1] // sky-700
                    } else {
                        [0x0e, 0xa5, 0xe9] // sky-500
                    }
                }
                (false, true) => {
                    if x >= TEST_PATTERN_W - 24 && y < 24 {
                        [0xd9, 0x77, 0x06] // amber-600
                    } else {
                        [0xf5, 0xe0, 0x27] // #F5E027
                    }
                }
                (true, false) => {
                    if x < 24 && y >= TEST_PATTERN_H - 24 {
                        [0x06, 0x5f, 0x46] // emerald-800
                    } else {
                        [0x10, 0xb9, 0x81] // emerald-500
                    }
                }
                (false, false) => {
                    if x >= TEST_PATTERN_W - 24 && y >= TEST_PATTERN_H - 24 {
                        [0x9f, 0x12, 0x39] // rose-800
                    } else {
                        [0xf4, 0x3f, 0x5e] // rose-500
                    }
                }
            };

            // Crisp 8px white center crosshair
            if (68..76).contains(&x) || (44..52).contains(&y) {
                rgb = [0xff, 0xff, 0xff];
            }
            // Crisp 24x24 zinc-950 center anchor box
            if (60..84).contains(&x) && (36..60).contains(&y) {
                rgb = [0x09, 0x09, 0x0b];
            }

            let idx = ((y * TEST_PATTERN_W + x) * 4) as usize;
            pixels[idx] = rgb[0];
            pixels[idx + 1] = rgb[1];
            pixels[idx + 2] = rgb[2];
            pixels[idx + 3] = 255;
        }
    }
    pixels
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 { u32::from(chunk[1]) } else { 0 };
        let b2 = if chunk.len() > 2 { u32::from(chunk[2]) } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Shared Iced image handle for the deterministic geometric test pattern.
pub fn test_pattern_handle() -> iced_image::Handle {
    static HANDLE: OnceLock<iced_image::Handle> = OnceLock::new();
    HANDLE
        .get_or_init(|| {
            iced_image::Handle::from_rgba(
                TEST_PATTERN_W,
                TEST_PATTERN_H,
                generate_test_pattern_rgba(),
            )
        })
        .clone()
}

/// Shared PNG `data:image/png;base64,...` URL for the exact same deterministic test pattern.
pub fn test_pattern_data_url() -> &'static str {
    static DATA_URL: OnceLock<String> = OnceLock::new();
    DATA_URL
        .get_or_init(|| {
            let rgba = generate_test_pattern_rgba();
            let mut png_bytes = Vec::new();
            {
                let mut encoder = png::Encoder::new(&mut png_bytes, TEST_PATTERN_W, TEST_PATTERN_H);
                encoder.set_color(png::ColorType::Rgba);
                encoder.set_depth(png::BitDepth::Eight);
                let mut writer = encoder.write_header().expect("encode test PNG header");
                writer.write_image_data(&rgba).expect("encode test PNG data");
            }
            format!("data:image/png;base64,{}", encode_base64(&png_bytes))
        })
        .as_str()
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

/// Page 6: Mini Vault Card combining spacing + flexbox + colors + borders +
/// radius + shadows + text (pinned Inter + Tailwind paired line-height) + buttons.
pub fn page_06_card_component() -> ParityFixture {
    ParityFixture::standard(
        "page_06_card_component",
        "Page 6: Mini Vault Card (pinned Inter + paired line-height + shadow + buttons)",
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
                                                "ISS Vault",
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
                                "ISS Responsive",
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

/// Page 20: Box Sizing (`box-border` vs `box-content`), Display (`block`, `inline-block`, `hidden`),
/// and Visibility (`visible`, `invisible`).
pub fn page_20_box_display_visibility() -> ParityFixture {
    ParityFixture::standard(
        "page_20_box_display_visibility",
        "Page 20: Box Sizing, Display & Visibility (`box-border`, `box-content`, `block`, `inline-block`, `hidden`, `invisible`)",
        99.0,
        ParityNode::col(
            "w-full h-full p-3.5 gap-3 bg-zinc-950",
            vec![
                // Top row: `box-border` vs `box-content` with identical `w-24 h-16 p-3 border-4` + `block` vs `inline-block`
                ParityNode::row(
                    "w-full gap-3 items-start",
                    vec![
                        ParityNode::col(
                            "p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("box-border", "text-xs font-semibold text-zinc-400"),
                                ParityNode::box_with(
                                    "box-border w-24 h-16 p-3 border-4 border-sky-400 bg-sky-500/25 rounded-lg",
                                    ParityNode::empty_box("w-full h-full bg-sky-400 rounded-sm"),
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("box-content", "text-xs font-semibold text-zinc-400"),
                                ParityNode::box_with(
                                    "box-content w-24 h-16 p-3 border-4 border-[#F5E027] bg-amber-500/20 rounded-lg",
                                    ParityNode::empty_box("w-full h-full bg-[#F5E027] rounded-sm"),
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "flex-1 p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("display", "text-xs font-semibold text-zinc-400"),
                                ParityNode::flow(
                                    "w-full",
                                    vec![
                                        ParityNode::empty_box(
                                            "block h-6 mb-2 bg-emerald-500 rounded-md",
                                        ),
                                        ParityNode::box_with(
                                            "inline-block px-2.5 py-1 bg-violet-500 rounded-md",
                                            ParityNode::text(
                                                "inline-block",
                                                "text-xs font-bold text-white",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Bottom row: 3-box `hidden` (middle collapses) vs 3-box `invisible` (middle keeps slot)
                ParityNode::row(
                    "w-full gap-3",
                    vec![
                        ParityNode::col(
                            "flex-1 p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("hidden (collapses)", "text-xs font-semibold text-zinc-400"),
                                ParityNode::row(
                                    "w-full gap-3",
                                    vec![
                                        ParityNode::empty_box("w-14 h-12 bg-sky-500 rounded-lg"),
                                        ParityNode::empty_box("hidden w-14 h-12 bg-rose-500 rounded-lg"),
                                        ParityNode::empty_box("w-14 h-12 bg-emerald-500 rounded-lg"),
                                    ],
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "flex-1 p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("invisible (keeps slot)", "text-xs font-semibold text-zinc-400"),
                                ParityNode::row(
                                    "w-full gap-3",
                                    vec![
                                        ParityNode::empty_box("w-14 h-12 bg-sky-500 rounded-lg"),
                                        ParityNode::empty_box("invisible w-14 h-12 bg-rose-500 rounded-lg"),
                                        ParityNode::empty_box("w-14 h-12 bg-emerald-500 rounded-lg"),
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

/// Page 21: Float, Clear & Isolation (`float-left`, `float-right`, `clear-both`, `isolate` vs `isolation-auto`).
pub fn page_21_float_clear_isolation() -> ParityFixture {
    ParityFixture::standard(
        "page_21_float_clear_isolation",
        "Page 21: Float, Clear & Isolation (`float-left`, `float-right`, `clear-both`, `isolate`, `isolation-auto`)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-3 bg-zinc-950",
            vec![
                // Top section: float-left + float-right + adjacent block + clear-both footer bar
                ParityNode::flow(
                    "w-full p-3 bg-zinc-900 border border-zinc-800 rounded-2xl",
                    vec![
                        ParityNode::box_with(
                            "float-left w-24 h-14 mr-3 mb-2 items-center justify-center bg-sky-500 rounded-xl",
                            ParityNode::text("float-left", "text-xs font-bold text-white"),
                        ),
                        ParityNode::box_with(
                            "float-right w-24 h-16 ml-3 mb-2 items-center justify-center bg-[#F5E027] rounded-xl",
                            ParityNode::text("float-right", "text-xs font-bold text-[#141416]"),
                        ),
                        ParityNode::box_with(
                            "block h-12 p-2.5 mb-2 bg-zinc-800 border border-zinc-700 rounded-xl overflow-hidden",
                            ParityNode::text("Adjacent flow block", "text-xs font-semibold text-zinc-200"),
                        ),
                        ParityNode::box_with(
                            "clear-both block w-full px-3 py-2 bg-emerald-500/20 border border-emerald-400/50 rounded-xl",
                            ParityNode::text(
                                "clear-both footer clears both floats",
                                "text-xs font-semibold text-emerald-300",
                            ),
                        ),
                    ],
                ),
                // Bottom section: `isolate` local stacking context vs `isolation-auto` escaping `z-50`
                ParityNode::row(
                    "w-full flex-1 gap-3",
                    vec![
                        ParityNode::col(
                            "flex-1 h-full p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-2xl",
                            vec![
                                ParityNode::text("isolate (traps z-50)", "text-xs font-semibold text-zinc-400"),
                                ParityNode::stack(
                                    "relative isolate w-full flex-1",
                                    vec![
                                        ParityNode::stack(
                                            "relative isolate w-28 h-20 bg-zinc-800 border border-zinc-700 rounded-xl",
                                            vec![ParityNode::box_with(
                                                "absolute top-2.5 left-5 w-24 h-12 items-center justify-center bg-sky-500 rounded-lg z-50",
                                                ParityNode::text("z-50", "text-xs font-bold text-white"),
                                            )],
                                        ),
                                        ParityNode::box_with(
                                            "absolute top-6 left-14 w-24 h-12 items-center justify-center bg-[#F5E027] border-2 border-zinc-950 rounded-lg z-10",
                                            ParityNode::text("z-10", "text-xs font-bold text-[#141416]"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "flex-1 h-full p-3 gap-2 bg-zinc-900 border border-zinc-800 rounded-2xl",
                            vec![
                                ParityNode::text("isolation-auto (escapes)", "text-xs font-semibold text-zinc-400"),
                                ParityNode::stack(
                                    "relative isolate w-full flex-1",
                                    vec![
                                        ParityNode::stack(
                                            "relative isolation-auto w-28 h-20 bg-zinc-800 border border-zinc-700 rounded-xl",
                                            vec![ParityNode::box_with(
                                                "absolute top-2.5 left-5 w-24 h-12 items-center justify-center bg-sky-500 rounded-lg z-50",
                                                ParityNode::text("z-50", "text-xs font-bold text-white"),
                                            )],
                                        ),
                                        ParityNode::box_with(
                                            "absolute top-6 left-14 w-24 h-12 items-center justify-center bg-[#F5E027] border-2 border-zinc-950 rounded-lg z-10",
                                            ParityNode::text("z-10", "text-xs font-bold text-[#141416]"),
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

/// Page 22: Object Fit & Object Position (`object-contain`, `object-cover`, `object-fill`,
/// `object-none`, `object-scale-down`, `object-top-left`, `object-center`, `object-bottom-right`).
pub fn page_22_object_fit_position() -> ParityFixture {
    ParityFixture::standard(
        "page_22_object_fit_position",
        "Page 22: Object Fit & Object Position (`object-contain/cover/fill/none/scale-down`, `object-top-left/center/bottom-right`)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-3 bg-zinc-950",
            vec![
                // Top row: 5 `object-fit` modes with exact `72x72` frames over the shared `144x96` pattern
                ParityNode::row(
                    "w-full gap-6",
                    vec![
                        ParityNode::col(
                            "w-[72px] gap-1.5 items-center",
                            vec![
                                ParityNode::test_image("w-[72px] h-[72px] bg-zinc-900 object-contain"),
                                ParityNode::text("contain", "text-xs font-semibold text-zinc-400"),
                            ],
                        ),
                        ParityNode::col(
                            "w-[72px] gap-1.5 items-center",
                            vec![
                                ParityNode::test_image("w-[72px] h-[72px] bg-zinc-900 object-cover"),
                                ParityNode::text("cover", "text-xs font-semibold text-zinc-400"),
                            ],
                        ),
                        ParityNode::col(
                            "w-[72px] gap-1.5 items-center",
                            vec![
                                ParityNode::test_image("w-[72px] h-[72px] bg-zinc-900 object-fill"),
                                ParityNode::text("fill", "text-xs font-semibold text-zinc-400"),
                            ],
                        ),
                        ParityNode::col(
                            "w-[72px] gap-1.5 items-center",
                            vec![
                                ParityNode::test_image("w-[72px] h-[72px] bg-zinc-900 object-none"),
                                ParityNode::text("none", "text-xs font-semibold text-zinc-400"),
                            ],
                        ),
                        ParityNode::col(
                            "w-[72px] gap-1.5 items-center",
                            vec![
                                ParityNode::test_image("w-[72px] h-[72px] bg-zinc-900 object-scale-down"),
                                ParityNode::text("scale-down", "text-xs font-semibold text-zinc-400"),
                            ],
                        ),
                    ],
                ),
                ParityNode::empty_box("w-full h-[2px] bg-zinc-800"),
                // Bottom row: 3 `object-position` cropped `object-cover` tiles (`144x72` -> exact 1:1 vertical crop)
                ParityNode::row(
                    "w-full gap-3",
                    vec![
                        ParityNode::col(
                            "w-[144px] gap-1.5 items-center",
                            vec![
                                ParityNode::test_image(
                                    "w-[144px] h-[72px] bg-zinc-900 object-cover object-top-left",
                                ),
                                ParityNode::text("object-top-left", "text-xs font-semibold text-zinc-400"),
                            ],
                        ),
                        ParityNode::col(
                            "w-[144px] gap-1.5 items-center",
                            vec![
                                ParityNode::test_image(
                                    "w-[144px] h-[72px] bg-zinc-900 object-cover object-center",
                                ),
                                ParityNode::text("object-center", "text-xs font-semibold text-zinc-400"),
                            ],
                        ),
                        ParityNode::col(
                            "w-[144px] gap-1.5 items-center",
                            vec![
                                ParityNode::test_image(
                                    "w-[144px] h-[72px] bg-zinc-900 object-cover object-bottom-right",
                                ),
                                ParityNode::text("object-bottom-right", "text-xs font-semibold text-zinc-400"),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 23: Complete Overflow (`overflow-visible`, `overflow-clip`, `overflow-x-hidden`),
/// Fractional Position & Inset (`top-1/2 left-1/2`, `inset-x-4 bottom-3`), and Negative `z-index` (`-z-10`).
pub fn page_23_overflow_position_z() -> ParityFixture {
    ParityFixture::standard(
        "page_23_overflow_position_z",
        "Page 23: Overflow, Fractional Position & Negative Z (`overflow-visible/clip/x-hidden`, `top-1/2 left-1/2`, `-z-10`)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-3 bg-zinc-950",
            vec![
                // Top row: `overflow-visible` vs `overflow-clip` vs `overflow-x-hidden`
                ParityNode::row(
                    "w-full gap-4 items-start",
                    vec![
                        ParityNode::col(
                            "w-28 gap-1.5 mr-8",
                            vec![
                                ParityNode::text("overflow-visible", "text-xs font-semibold text-zinc-400"),
                                ParityNode::box_with(
                                    "overflow-visible w-28 h-16 p-2 bg-zinc-900 border border-zinc-700 rounded-xl",
                                    ParityNode::box_with(
                                        "w-36 shrink-0 h-10 px-2 items-center bg-sky-500 rounded-lg",
                                        ParityNode::text("overflows", "text-xs font-bold text-white"),
                                    ),
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "w-28 gap-1.5",
                            vec![
                                ParityNode::text("overflow-clip", "text-xs font-semibold text-zinc-400"),
                                ParityNode::box_with(
                                    "overflow-clip w-28 h-16 p-2 bg-zinc-900 border border-zinc-700 rounded-xl",
                                    ParityNode::empty_box("w-36 shrink-0 h-24 bg-[#F5E027] rounded-lg"),
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "w-28 gap-1.5",
                            vec![
                                ParityNode::text("overflow-x-hidden", "text-xs font-semibold text-zinc-400"),
                                ParityNode::box_with(
                                    "overflow-x-hidden w-28 h-16 p-2 bg-zinc-900 border border-zinc-700 rounded-xl",
                                    ParityNode::empty_box("w-36 shrink-0 h-10 bg-emerald-500 rounded-lg"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Bottom row: fractional `top-1/2 left-1/2` + `inset-x-4 bottom-3` AND negative `-z-10` behind `z-0`/`z-10`
                ParityNode::row(
                    "w-full flex-1 gap-3",
                    vec![
                        ParityNode::stack(
                            "relative isolate flex-1 h-full bg-zinc-900 border border-zinc-800 rounded-2xl",
                            vec![
                                ParityNode::box_with(
                                    "absolute top-3 left-3 px-2 py-0.5 bg-zinc-800 rounded-md",
                                    ParityNode::text("top-1/2 left-1/2", "text-xs font-semibold text-zinc-300"),
                                ),
                                ParityNode::box_with(
                                    "absolute top-1/2 left-1/2 w-20 h-7 items-center justify-center bg-sky-500 rounded-lg z-10",
                                    ParityNode::text("50%, 50%", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "absolute inset-x-4 bottom-3 h-7 items-center justify-center bg-[#F5E027] rounded-lg z-20",
                                    ParityNode::text("inset-x-4 bottom-3", "text-xs font-bold text-[#141416]"),
                                ),
                            ],
                        ),
                        ParityNode::stack(
                            "relative isolate flex-1 h-full bg-zinc-900 border border-zinc-800 rounded-2xl",
                            vec![
                                ParityNode::box_with(
                                    "absolute top-4 left-4 w-24 h-14 p-2 bg-rose-500 rounded-xl -z-10",
                                    ParityNode::text("-z-10", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "absolute top-10 left-12 w-24 h-14 p-2 bg-zinc-700 border border-zinc-500 rounded-xl z-0",
                                    ParityNode::text("z-0", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "absolute top-16 left-20 w-24 h-14 p-2 bg-[#F5E027] rounded-xl z-10",
                                    ParityNode::text("z-10", "text-xs font-bold text-[#141416]"),
                                ),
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

/// Page 24: Flex Wrap, Reverse Axes, Basis & Order (`flex-wrap`, `flex-wrap-reverse`,
/// `flex-row-reverse`, `flex-col-reverse`, `basis-*`, `order-*`).
pub fn page_24_flex_wrap_order_basis() -> ParityFixture {
    ParityFixture::standard(
        "page_24_flex_wrap_order_basis",
        "Page 24: Flex Wrap, Reverse Axes, Basis & Order (`flex-wrap/wrap-reverse`, `flex-row/col-reverse`, `basis-*`, `order-*`)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-2.5 bg-zinc-950",
            vec![
                // Top row: `flex-wrap` with `basis-*` + `flex-wrap-reverse`
                ParityNode::row(
                    "w-full gap-2.5 items-stretch",
                    vec![
                        ParityNode::col(
                            "flex-1 p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("wrap + basis", "text-xs font-medium text-zinc-400"),
                                ParityNode::row(
                                    "w-full flex-wrap gap-1.5",
                                    vec![
                                        ParityNode::box_with(
                                            "basis-1/4 h-7 bg-sky-500 rounded-md items-center justify-center",
                                            ParityNode::text("1/4", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "basis-20 h-7 bg-emerald-500 rounded-md items-center justify-center",
                                            ParityNode::text("20", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "basis-[64px] h-7 bg-violet-500 rounded-md items-center justify-center",
                                            ParityNode::text("64", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "basis-1/3 h-7 bg-[#F5E027] rounded-md items-center justify-center",
                                            ParityNode::text("1/3", "text-xs font-semibold text-[#141416]"),
                                        ),
                                        ParityNode::box_with(
                                            "basis-24 h-7 bg-rose-500 rounded-md items-center justify-center",
                                            ParityNode::text("24", "text-xs font-semibold text-white"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "flex-1 p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("wrap-reverse", "text-xs font-medium text-zinc-400"),
                                ParityNode::row(
                                    "w-full flex-wrap-reverse gap-1.5",
                                    vec![
                                        ParityNode::box_with(
                                            "basis-20 h-7 bg-sky-500 rounded-md items-center justify-center",
                                            ParityNode::text("1", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "basis-20 h-7 bg-emerald-500 rounded-md items-center justify-center",
                                            ParityNode::text("2", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "basis-20 h-7 bg-[#F5E027] rounded-md items-center justify-center",
                                            ParityNode::text("3", "text-xs font-semibold text-[#141416]"),
                                        ),
                                        ParityNode::box_with(
                                            "basis-20 h-7 bg-rose-500 rounded-md items-center justify-center",
                                            ParityNode::text("4", "text-xs font-semibold text-white"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Bottom row: `flex-row-reverse` + `order-*` and `flex-col-reverse`
                ParityNode::row(
                    "w-full flex-1 gap-2.5 items-stretch",
                    vec![
                        ParityNode::col(
                            "flex-1 h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("row-reverse + order", "text-xs font-medium text-zinc-400"),
                                ParityNode::row(
                                    "w-full flex-row-reverse gap-1.5",
                                    vec![
                                        ParityNode::box_with(
                                            "w-12 h-8 bg-sky-500 rounded-md items-center justify-center",
                                            ParityNode::text("A", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "w-12 h-8 bg-emerald-500 rounded-md items-center justify-center order-last",
                                            ParityNode::text("B", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "w-12 h-8 bg-[#F5E027] rounded-md items-center justify-center order-first",
                                            ParityNode::text("C", "text-xs font-semibold text-[#141416]"),
                                        ),
                                        ParityNode::box_with(
                                            "w-12 h-8 bg-rose-500 rounded-md items-center justify-center -order-1",
                                            ParityNode::text("D", "text-xs font-semibold text-white"),
                                        ),
                                    ],
                                ),
                                ParityNode::row(
                                    "w-full gap-1.5",
                                    vec![
                                        ParityNode::box_with(
                                            "w-12 h-8 bg-indigo-500 rounded-md items-center justify-center order-3",
                                            ParityNode::text("3", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "w-12 h-8 bg-violet-500 rounded-md items-center justify-center -order-1",
                                            ParityNode::text("-1", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "w-12 h-8 bg-amber-400 rounded-md items-center justify-center order-first",
                                            ParityNode::text("1st", "text-xs font-semibold text-[#141416]"),
                                        ),
                                        ParityNode::box_with(
                                            "w-12 h-8 bg-teal-500 rounded-md items-center justify-center order-last",
                                            ParityNode::text("end", "text-xs font-semibold text-white"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "w-36 h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("col-reverse", "text-xs font-medium text-zinc-400"),
                                ParityNode::col(
                                    "w-full flex-1 flex-col-reverse gap-1.5",
                                    vec![
                                        ParityNode::box_with(
                                            "w-full h-7 bg-sky-500 rounded-md items-center justify-center",
                                            ParityNode::text("1", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "w-full h-7 bg-emerald-500 rounded-md items-center justify-center",
                                            ParityNode::text("2", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "w-full h-7 bg-[#F5E027] rounded-md items-center justify-center",
                                            ParityNode::text("3", "text-xs font-semibold text-[#141416]"),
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

/// Page 25: Flex Grow, Shrink, Shorthands & Multi-Line Alignment (`flex-auto/initial/none`,
/// `grow/grow-0/grow-2`, `shrink/shrink-0`, `justify-around/evenly`, `content-between`, `self-*`).
pub fn page_25_flex_grow_shrink_align() -> ParityFixture {
    ParityFixture::standard(
        "page_25_flex_grow_shrink_align",
        "Page 25: Flex Grow, Shrink & Alignment (`flex-auto/initial/none`, `grow-*`, `shrink-*`, `justify-around/evenly`, `content-*`, `self-*`)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-2 bg-zinc-950",
            vec![
                // Row 1: `flex-none` vs `flex-initial` vs `flex-auto`
                ParityNode::row(
                    "w-full p-1.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::box_with(
                            "flex-none px-3 h-6 bg-zinc-700 rounded-md items-center justify-center",
                            ParityNode::text("none", "text-xs font-semibold text-zinc-200"),
                        ),
                        ParityNode::box_with(
                            "flex-initial px-3 h-6 bg-sky-500 rounded-md items-center justify-center",
                            ParityNode::text("initial", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "flex-auto px-3 h-6 bg-[#F5E027] rounded-md items-center justify-center",
                            ParityNode::text("flex-auto", "text-xs font-semibold text-[#141416]"),
                        ),
                    ],
                ),
                // Row 2: `grow-0` vs `grow` vs `grow-2`
                ParityNode::row(
                    "w-full p-1.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::box_with(
                            "w-16 grow-0 h-6 bg-zinc-700 rounded-md items-center justify-center",
                            ParityNode::text("g-0", "text-xs font-semibold text-zinc-200"),
                        ),
                        ParityNode::box_with(
                            "w-16 grow h-6 bg-emerald-500 rounded-md items-center justify-center",
                            ParityNode::text("grow", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "w-16 grow-2 h-6 bg-violet-500 rounded-md items-center justify-center",
                            ParityNode::text("grow-2", "text-xs font-semibold text-white"),
                        ),
                    ],
                ),
                // Row 3: `shrink-0` vs `shrink` vs `shrink-2` (total base 550px > 442px inner)
                ParityNode::row(
                    "w-full p-1.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::box_with(
                            "w-[150px] shrink-0 h-6 bg-rose-500 rounded-md items-center justify-center",
                            ParityNode::text("shrink-0", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "w-[200px] shrink h-6 bg-sky-500 rounded-md items-center justify-center",
                            ParityNode::text("shrink", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "w-[200px] shrink-2 h-6 bg-amber-400 rounded-md items-center justify-center",
                            ParityNode::text("shrink-2", "text-xs font-semibold text-[#141416]"),
                        ),
                    ],
                ),
                // Row 4: `justify-around`, `justify-evenly`, `self-*`, and `content-between`
                ParityNode::row(
                    "w-full flex-1 gap-2 items-stretch",
                    vec![
                        ParityNode::col(
                            "flex-1 h-full gap-2",
                            vec![
                                ParityNode::row(
                                    "w-full p-1.5 bg-zinc-900 border border-zinc-800 rounded-xl justify-around",
                                    vec![
                                        ParityNode::empty_box("w-12 h-6 bg-sky-500 rounded-md"),
                                        ParityNode::empty_box("w-12 h-6 bg-emerald-500 rounded-md"),
                                        ParityNode::empty_box("w-12 h-6 bg-[#F5E027] rounded-md"),
                                    ],
                                ),
                                ParityNode::row(
                                    "w-full p-1.5 bg-zinc-900 border border-zinc-800 rounded-xl justify-evenly",
                                    vec![
                                        ParityNode::empty_box("w-12 h-6 bg-indigo-500 rounded-md"),
                                        ParityNode::empty_box("w-12 h-6 bg-violet-500 rounded-md"),
                                        ParityNode::empty_box("w-12 h-6 bg-rose-500 rounded-md"),
                                    ],
                                ),
                                ParityNode::row(
                                    "w-full flex-1 p-2 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl items-start",
                                    vec![
                                        ParityNode::empty_box("flex-1 h-6 bg-sky-500 rounded-md self-start"),
                                        ParityNode::empty_box("flex-1 h-6 bg-emerald-500 rounded-md self-center"),
                                        ParityNode::empty_box("flex-1 h-6 bg-[#F5E027] rounded-md self-end"),
                                        ParityNode::empty_box("flex-1 bg-violet-500 rounded-md self-stretch"),
                                    ],
                                ),
                            ],
                        ),
                        ParityNode::row(
                            "w-44 h-full p-2 bg-zinc-900 border border-zinc-800 rounded-xl flex-wrap gap-x-1.5 content-between",
                            vec![
                                ParityNode::empty_box("w-12 h-7 bg-sky-500 rounded-md"),
                                ParityNode::empty_box("w-12 h-7 bg-emerald-500 rounded-md"),
                                ParityNode::empty_box("w-12 h-7 bg-[#F5E027] rounded-md"),
                                ParityNode::empty_box("w-12 h-7 bg-violet-500 rounded-md"),
                                ParityNode::empty_box("w-12 h-7 bg-rose-500 rounded-md"),
                                ParityNode::empty_box("w-12 h-7 bg-amber-400 rounded-md"),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 26: 2D CSS Grid Spans, Explicit Rows & Dense Auto-Flow (`grid-cols-4 grid-rows-3`,
/// `col-span-2`, `col-span-full`, `col-start-2 col-end-4`, `row-span-2`, `grid-flow-dense`, `auto-rows-[48px]`).
pub fn page_26_grid_spans_rows_flow() -> ParityFixture {
    ParityFixture::standard(
        "page_26_grid_spans_rows_flow",
        "Page 26: 2D Grid Spans, Rows & Dense Flow (`grid-cols-4 grid-rows-3`, `col-span-*`, `col-start/end`, `row-span-2`, `grid-flow-dense`, `auto-rows-[48px]`)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-2.5 bg-zinc-950",
            vec![
                // Top panel: 4x3 explicit grid with `col-span-full`, `row-span-2`, `col-start-2 col-end-4`, `col-span-2`
                ParityNode::grid(
                    "w-full h-[146px] grid-cols-4 grid-rows-3 gap-2 p-2.5 bg-zinc-900 border border-zinc-800 rounded-2xl items-stretch",
                    vec![
                        ParityNode::box_with(
                            "col-span-full bg-[#F5E027] rounded-lg items-center justify-center",
                            ParityNode::text("full", "text-xs font-semibold text-[#141416]"),
                        ),
                        ParityNode::box_with(
                            "row-span-2 bg-sky-500 rounded-lg items-center justify-center",
                            ParityNode::text("r2", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "col-start-2 col-end-4 bg-emerald-500 rounded-lg items-center justify-center",
                            ParityNode::text("2..4", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "bg-violet-500 rounded-lg items-center justify-center",
                            ParityNode::text("4", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "col-span-2 bg-rose-500 rounded-lg items-center justify-center",
                            ParityNode::text("c2", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "bg-indigo-500 rounded-lg items-center justify-center",
                            ParityNode::text("6", "text-xs font-semibold text-white"),
                        ),
                    ],
                ),
                // Bottom panel: `grid-cols-4 grid-flow-dense auto-rows-[48px]` demonstrating dense backtracking
                ParityNode::grid(
                    "w-full grid-cols-4 grid-flow-dense auto-rows-[48px] gap-2 p-2.5 bg-zinc-900 border border-zinc-800 rounded-2xl items-stretch",
                    vec![
                        ParityNode::box_with(
                            "col-span-2 bg-sky-500 rounded-lg items-center justify-center",
                            ParityNode::text("1", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "col-span-3 bg-emerald-500 rounded-lg items-center justify-center",
                            ParityNode::text("2", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "bg-[#F5E027] rounded-lg items-center justify-center",
                            ParityNode::text("3", "text-xs font-semibold text-[#141416]"),
                        ),
                        ParityNode::box_with(
                            "bg-violet-500 rounded-lg items-center justify-center",
                            ParityNode::text("4", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::box_with(
                            "bg-rose-500 rounded-lg items-center justify-center",
                            ParityNode::text("5", "text-xs font-semibold text-white"),
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 27: 2D Grid Alignment & Place Shorthands (`justify-items-*`, `justify-self-*`,
/// `place-content-*`, `place-items-*`, `place-self-*`).
pub fn page_27_place_alignment() -> ParityFixture {
    ParityFixture::standard(
        "page_27_place_alignment",
        "Page 27: 2D Alignment & Place Shorthands (`justify-items-*`, `justify-self-*`, `place-content-*`, `place-items-*`, `place-self-*`)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Top-left: `justify-items-center items-center` + `justify-self-start/end/stretch`
                ParityNode::grid(
                    "w-full h-full grid-cols-2 grid-rows-2 gap-2 p-2.5 bg-zinc-900 border border-zinc-800 rounded-xl justify-items-center items-center",
                    vec![
                        ParityNode::box_with(
                            "w-16 h-8 bg-sky-500 rounded-md items-center justify-center",
                            ParityNode::text("center", "text-xs font-bold text-white"),
                        ),
                        ParityNode::box_with(
                            "w-16 h-8 bg-emerald-500 rounded-md items-center justify-center justify-self-start",
                            ParityNode::text("j-start", "text-xs font-bold text-white"),
                        ),
                        ParityNode::box_with(
                            "w-16 h-8 bg-violet-500 rounded-md items-center justify-center justify-self-end",
                            ParityNode::text("j-end", "text-xs font-bold text-white"),
                        ),
                        ParityNode::box_with(
                            "h-8 bg-[#F5E027] rounded-md items-center justify-center justify-self-stretch",
                            ParityNode::text("j-stretch", "text-xs font-bold text-[#141416]"),
                        ),
                    ],
                ),
                // Top-right: `place-items-end` + `place-self-start/center/stretch`
                ParityNode::grid(
                    "w-full h-full grid-cols-2 grid-rows-2 gap-2 p-2.5 bg-zinc-900 border border-zinc-800 rounded-xl place-items-end",
                    vec![
                        ParityNode::box_with(
                            "w-14 h-8 bg-sky-500 rounded-md items-center justify-center",
                            ParityNode::text("p-end", "text-xs font-bold text-white"),
                        ),
                        ParityNode::box_with(
                            "w-14 h-8 bg-emerald-500 rounded-md items-center justify-center place-self-start",
                            ParityNode::text("s-start", "text-xs font-bold text-white"),
                        ),
                        ParityNode::box_with(
                            "w-14 h-8 bg-rose-500 rounded-md items-center justify-center place-self-center",
                            ParityNode::text("s-ctr", "text-xs font-bold text-white"),
                        ),
                        ParityNode::box_with(
                            "bg-violet-500 rounded-md items-center justify-center place-self-stretch",
                            ParityNode::text("s-str", "text-xs font-bold text-white"),
                        ),
                    ],
                ),
                // Bottom-left: `place-content-center` with fixed 2x2 track block
                ParityNode::grid(
                    "w-full h-full grid-cols-[64px_64px] grid-rows-[36px_36px] gap-2 p-2.5 bg-zinc-900 border border-zinc-800 rounded-xl place-content-center items-stretch",
                    vec![
                        ParityNode::empty_box("bg-sky-500 rounded-md"),
                        ParityNode::empty_box("bg-emerald-500 rounded-md"),
                        ParityNode::empty_box("bg-[#F5E027] rounded-md"),
                        ParityNode::empty_box("bg-violet-500 rounded-md"),
                    ],
                ),
                // Bottom-right: `place-content-between` with fixed 2x2 track block
                ParityNode::grid(
                    "w-full h-full grid-cols-[64px_64px] grid-rows-[36px_36px] p-2.5 bg-zinc-900 border border-zinc-800 rounded-xl place-content-between items-stretch",
                    vec![
                        ParityNode::empty_box("bg-indigo-500 rounded-md"),
                        ParityNode::empty_box("bg-rose-500 rounded-md"),
                        ParityNode::empty_box("bg-amber-400 rounded-md"),
                        ParityNode::empty_box("bg-teal-500 rounded-md"),
                    ],
                ),
            ],
        ),
    )
}

/// Page 28: Logical Sizing (`inline-*`, `min-inline-*`, `max-inline-*`, `block-*`,
/// `min-block-*`, `max-block-*`), Container Width Stops (`w-3xs`, `max-w-xs`, `size-*`),
/// Logical Spacing (`ps-*`, `pe-*`, `ms-*`, `me-*`), `space-x-*`, and Negative Margins.
pub fn page_28_sizing_spacing_logical() -> ParityFixture {
    ParityFixture::standard(
        "page_28_sizing_spacing_logical",
        "Page 28: Logical Sizing, Container Stops, Logical Spacing & Negative Margins",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-2.5 bg-zinc-950",
            vec![
                // Top row: logical inline/block sizing + container width stops (`w-3xs`, `max-w-xs`)
                ParityNode::row(
                    "w-full gap-2.5 items-stretch",
                    vec![
                        ParityNode::col(
                            "flex-1 p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text(
                                    "inline / block",
                                    "text-xs font-semibold text-zinc-400",
                                ),
                                ParityNode::row(
                                    "gap-1.5 items-end",
                                    vec![
                                        ParityNode::box_with(
                                            "inline-14 block-10 bg-sky-500 rounded-md items-center justify-center",
                                            ParityNode::text("i-14", "text-xs font-bold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "min-inline-12 max-inline-14 inline-32 min-block-8 max-block-10 block-16 bg-emerald-500 rounded-md items-center justify-center",
                                            ParityNode::text("clamp", "text-xs font-bold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "size-10 bg-[#F5E027] rounded-md items-center justify-center",
                                            ParityNode::text("sz", "text-xs font-bold text-[#141416]"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "w-3xs p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text(
                                    "w-3xs / max-w-xs",
                                    "text-xs font-semibold text-zinc-400",
                                ),
                                ParityNode::box_with(
                                    "w-full max-w-xs block-5 bg-violet-500 rounded-md items-center justify-center",
                                    ParityNode::text("max-w-xs", "text-xs font-bold text-white"),
                                ),
                                ParityNode::empty_box("w-2/3 h-4 bg-indigo-500 rounded-md mx-auto"),
                            ],
                        ),
                    ],
                ),
                // Bottom row: logical padding/margin + space-x + negative margins
                ParityNode::row(
                    "w-full flex-1 gap-2.5 items-stretch",
                    vec![
                        ParityNode::col(
                            "flex-1 p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text(
                                    "ps/pe/ms/me",
                                    "text-xs font-semibold text-zinc-400",
                                ),
                                ParityNode::box_with(
                                    "w-full ps-5 pe-2 py-1.5 bg-zinc-800 rounded-lg",
                                    ParityNode::box_with(
                                        "w-full h-5 bg-sky-500 rounded-sm items-center justify-center",
                                        ParityNode::text("ps-5 pe-2", "text-xs font-bold text-white"),
                                    ),
                                ),
                                ParityNode::row(
                                    "w-full space-x-2",
                                    vec![
                                        ParityNode::empty_box("flex-1 h-6 bg-emerald-500 rounded-md"),
                                        ParityNode::empty_box("flex-1 h-6 bg-teal-500 rounded-md"),
                                        ParityNode::empty_box("flex-1 h-6 bg-cyan-500 rounded-md"),
                                    ],
                                ),
                                ParityNode::row(
                                    "w-full bg-zinc-800 rounded-lg py-1.5",
                                    vec![
                                        ParityNode::empty_box("w-16 h-5 ms-3 me-2 bg-amber-400 rounded-sm"),
                                        ParityNode::empty_box("w-16 h-5 bg-rose-500 rounded-sm"),
                                    ],
                                ),
                            ],
                        ),
                        ParityNode::col(
                            "w-48 p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text(
                                    "negative margins",
                                    "text-xs font-semibold text-zinc-400",
                                ),
                                ParityNode::col(
                                    "w-full px-3 pt-2 pb-1.5 bg-zinc-800 rounded-lg",
                                    vec![
                                        ParityNode::empty_box("w-full h-6 bg-sky-500 rounded-md"),
                                        ParityNode::box_with(
                                            "w-full h-6 -mt-2 -mx-2 bg-rose-500 rounded-md items-center justify-center",
                                            ParityNode::text("-mt-2 -mx-2", "text-xs font-bold text-white"),
                                        ),
                                    ],
                                ),
                                ParityNode::row(
                                    "w-full px-3 py-1.5 bg-zinc-800 rounded-lg items-center",
                                    vec![
                                        ParityNode::empty_box("size-7 bg-violet-500 rounded-full border-2 border-zinc-900"),
                                        ParityNode::empty_box("size-7 -ml-2 bg-emerald-500 rounded-full border-2 border-zinc-900"),
                                        ParityNode::empty_box("size-7 -ml-2 bg-[#F5E027] rounded-full border-2 border-zinc-900"),
                                        ParityNode::empty_box("size-7 -ml-2 bg-sky-500 rounded-full border-2 border-zinc-900"),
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

/// Page 29: Font Families, Style, Weights, Stretch, Letter Spacing, Text Transform & `tabular-nums`.
pub fn page_29_font_style_tracking_transform() -> ParityFixture {
    ParityFixture::standard(
        "page_29_font_style_tracking_transform",
        "Page 29: Font Family, Style, Weight, Stretch, Tracking, Transform & Tabular Nums",
        97.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: font-sans, font-serif, font-mono, italic, not-italic
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Family & Style", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text("Sans", "text-xs font-sans text-zinc-100"),
                        ParityNode::text("Serif", "text-xs font-serif text-sky-300"),
                        ParityNode::text("Serif Italic", "text-xs font-serif italic text-amber-300"),
                        ParityNode::text("Not Italic", "text-xs font-serif not-italic text-zinc-300"),
                        ParityNode::text("Mono Italic", "text-xs font-mono italic text-emerald-300"),
                    ],
                ),
                // Q2: weights + font-stretch + smoothing
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Weight & Stretch", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text("Light", "text-xs font-light antialiased text-zinc-300"),
                        ParityNode::text("Normal", "text-xs font-normal text-zinc-200"),
                        ParityNode::text("Medium", "text-xs font-medium text-zinc-100"),
                        ParityNode::text("Semibold", "text-xs font-semibold text-white"),
                        ParityNode::text("Bold", "text-xs font-bold font-stretch-normal text-[#F5E027]"),
                    ],
                ),
                // Q3: tracking-tighter .. tracking-widest
                ParityNode::col(
                    "w-full h-full p-2 gap-0.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Tracking", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text("tighter", "text-xs tracking-tighter text-zinc-200"),
                        ParityNode::text("tight", "text-xs tracking-tight text-zinc-200"),
                        ParityNode::text("normal", "text-xs tracking-normal text-zinc-200"),
                        ParityNode::text("wide", "text-xs tracking-wide text-sky-300"),
                        ParityNode::text("wider", "text-xs tracking-wider text-emerald-300"),
                        ParityNode::text("widest", "text-xs tracking-widest text-amber-300"),
                    ],
                ),
                // Q4: uppercase, lowercase, capitalize, normal-case, tabular-nums
                ParityNode::col(
                    "w-full h-full p-2 gap-0.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Transform & Nums", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text("upper", "text-xs uppercase font-semibold text-sky-400"),
                        ParityNode::text("LOWER", "text-xs lowercase text-emerald-400"),
                        ParityNode::text("title case", "text-xs capitalize text-violet-300"),
                        ParityNode::text("Normal", "text-xs normal-case text-zinc-300"),
                        ParityNode::text("1,111.11", "text-xs font-semibold tabular-nums text-[#F5E027]"),
                        ParityNode::text("8,888.88", "text-xs font-semibold tabular-nums text-[#F5E027]"),
                    ],
                ),
            ],
        ),
    )
}

/// Page 30: Text Decoration Lines, Colors, Styles (`solid/double/dotted/dashed/wavy`),
/// Thickness (`decoration-1/2/4`), and Underline Offsets (`underline-offset-2/4/8`).
pub fn page_30_text_decoration() -> ParityFixture {
    ParityFixture::standard(
        "page_30_text_decoration",
        "Page 30: Text Decoration Line, Color, Style, Thickness & Underline Offset",
        97.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: decoration lines
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Lines", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text("Underline", "text-sm underline text-zinc-100"),
                        ParityNode::text("Overline", "text-sm overline text-sky-300"),
                        ParityNode::text("Strike", "text-sm line-through text-rose-400"),
                        ParityNode::text("None", "text-sm no-underline text-zinc-300"),
                    ],
                ),
                // Q2: decoration colors
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Colors", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text("Sky line", "text-sm underline decoration-sky-400 decoration-2 text-zinc-100"),
                        ParityNode::text("Emerald", "text-sm underline decoration-emerald-400 decoration-2 text-zinc-100"),
                        ParityNode::text("Rose cut", "text-sm line-through decoration-rose-500 decoration-2 text-zinc-100"),
                        ParityNode::text("Yellow", "text-sm overline decoration-[#F5E027] decoration-2 text-zinc-100"),
                    ],
                ),
                // Q3: decoration styles
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Styles", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text("Solid", "text-xs underline decoration-solid decoration-sky-400 decoration-2 text-zinc-100"),
                        ParityNode::text("Double", "text-xs underline decoration-double decoration-emerald-400 text-zinc-100"),
                        ParityNode::text("Dotted", "text-xs underline decoration-dotted decoration-amber-400 decoration-2 text-zinc-100"),
                        ParityNode::text("Dashed", "text-xs underline decoration-dashed decoration-violet-400 decoration-2 text-zinc-100"),
                        ParityNode::text("Wavy", "text-xs underline decoration-wavy decoration-rose-400 text-zinc-100"),
                    ],
                ),
                // Q4: thickness & underline offset
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Thickness & Offset", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text("1px off-2", "text-xs underline decoration-1 underline-offset-2 decoration-sky-400 text-zinc-100"),
                        ParityNode::text("2px off-4", "text-xs underline decoration-2 underline-offset-4 decoration-emerald-400 text-zinc-100"),
                        ParityNode::text("4px off-4", "text-xs underline decoration-4 underline-offset-4 decoration-[#F5E027] text-zinc-100"),
                        ParityNode::text("2px off-8", "text-xs underline decoration-2 underline-offset-8 decoration-rose-400 text-zinc-100"),
                    ],
                ),
            ],
        ),
    )
}

/// Page 31: `line-clamp-*`, `truncate`, `text-ellipsis`, `text-clip`, `whitespace-*`,
/// `break-all`, `wrap-break-word`, `text-nowrap`, and `tab-size`.
pub fn page_31_clamp_whitespace_wrap() -> ParityFixture {
    ParityFixture::standard(
        "page_31_clamp_whitespace_wrap",
        "Page 31: Line Clamp, Truncate, Overflow, Whitespace, Word Break & Tab Size",
        97.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: line-clamp-2 and line-clamp-3
                ParityNode::col(
                    "w-full h-full p-2 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Line Clamp", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text(
                            "Clamp two lines of text cleanly with ellipsis overflow here.",
                            "w-40 text-xs leading-4 line-clamp-2 text-zinc-100",
                        ),
                        ParityNode::text(
                            "Clamp three lines of concise copy before adding an ellipsis mark cleanly at end.",
                            "w-40 text-xs leading-4 line-clamp-3 text-sky-300",
                        ),
                    ],
                ),
                // Q2: truncate, text-ellipsis, text-clip, text-nowrap
                ParityNode::col(
                    "w-full h-full p-2 gap-1 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Overflow", "text-xs font-semibold text-zinc-400"),
                        ParityNode::box_with(
                            "w-32 bg-zinc-800 px-2 py-1 rounded-md",
                            ParityNode::text(
                                "Truncate clips long single line",
                                "w-full text-xs truncate text-zinc-100",
                            ),
                        ),
                        ParityNode::box_with(
                            "w-32 bg-zinc-800 px-2 py-1 rounded-md",
                            ParityNode::text(
                                "Ellipsis clips at the box edge",
                                "w-full text-xs overflow-hidden whitespace-nowrap text-ellipsis text-emerald-300",
                            ),
                        ),
                        ParityNode::box_with(
                            "w-32 bg-zinc-800 px-2 py-1 rounded-md",
                            ParityNode::text(
                                "Text clip cuts characters cleanly",
                                "w-full text-xs overflow-hidden whitespace-nowrap text-clip text-amber-300",
                            ),
                        ),
                        ParityNode::text(
                            "text-nowrap",
                            "text-xs text-nowrap text-violet-300",
                        ),
                    ],
                ),
                // Q3: whitespace-pre + tab-4, whitespace-pre-line, whitespace-pre-wrap
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Whitespace", "text-xs font-semibold text-zinc-400"),
                        ParityNode::box_with(
                            "w-36 bg-zinc-800 px-2 py-0.5 rounded-md",
                            ParityNode::text(
                                "A\tB\n  pre",
                                "w-full text-xs font-mono leading-4 whitespace-pre tab-4 text-sky-300",
                            ),
                        ),
                        ParityNode::text(
                            "pre   line\nnext",
                            "w-full text-xs leading-4 whitespace-pre-line text-emerald-300",
                        ),
                        ParityNode::text(
                            "pre   wrap text",
                            "w-full text-xs leading-4 whitespace-pre-wrap text-zinc-200",
                        ),
                    ],
                ),
                // Q4: break-all & wrap-break-word
                ParityNode::col(
                    "w-full h-full p-2 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Word Break", "text-xs font-semibold text-zinc-400"),
                        ParityNode::box_with(
                            "w-32 bg-zinc-800 px-2 py-1 rounded-md",
                            ParityNode::text(
                                "breakalltoken1234567890",
                                "w-full text-xs leading-4 break-all text-amber-300",
                            ),
                        ),
                        ParityNode::box_with(
                            "w-32 bg-zinc-800 px-2 py-1 rounded-md",
                            ParityNode::text(
                                "Go superlongtokenname",
                                "w-full text-xs leading-4 wrap-break-word text-rose-300",
                            ),
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 32: Lists (`list-disc`, `list-decimal`, `list-none`, `list-inside`, `list-outside`),
/// `indent-*`, `vertical-align`, `content-[...]`, and `hyphens-manual`.
pub fn page_32_lists_indent_align() -> ParityFixture {
    ParityFixture::standard(
        "page_32_lists_indent_align",
        "Page 32: Lists, Text Indent, Vertical Align, Content & Hyphens",
        97.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: list-disc + list-decimal (list-outside)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Lists Outside", "text-xs font-semibold text-zinc-400"),
                        ParityNode::list(
                            "list-disc list-outside pl-5 gap-1 text-xs text-zinc-100",
                            vec![
                                ParityNode::list_item("Alpha", "text-xs text-zinc-100"),
                                ParityNode::list_item("Beta", "text-xs text-zinc-100"),
                            ],
                        ),
                        ParityNode::list(
                            "list-decimal list-outside pl-5 gap-1 text-xs text-sky-300",
                            vec![
                                ParityNode::list_item("First", "text-xs text-sky-300"),
                                ParityNode::list_item("Second", "text-xs text-sky-300"),
                            ],
                        ),
                    ],
                ),
                // Q2: list-inside + list-none
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Inside & None", "text-xs font-semibold text-zinc-400"),
                        ParityNode::list(
                            "list-disc list-inside gap-1 text-xs text-emerald-300",
                            vec![
                                ParityNode::list_item("Inside A", "text-xs text-emerald-300"),
                                ParityNode::list_item("Inside B", "text-xs text-emerald-300"),
                            ],
                        ),
                        ParityNode::list(
                            "list-none gap-1 text-xs text-zinc-300",
                            vec![
                                ParityNode::list_item("None A", "text-xs text-zinc-300"),
                                ParityNode::list_item("None B", "text-xs text-zinc-300"),
                            ],
                        ),
                    ],
                ),
                // Q3: indent-6, hyphens-manual, content-['...']
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Indent & Hyphens", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text(
                            "Indented first line wraps here.",
                            "w-36 text-xs leading-4 indent-6 text-zinc-100",
                        ),
                        ParityNode::box_with(
                            "w-24 bg-zinc-800 px-1.5 py-0.5 rounded-sm",
                            ParityNode::text(
                                "super\u{00AD}califragilistic",
                                "w-full text-xs leading-4 hyphens-manual text-amber-300",
                            ),
                        ),
                        ParityNode::text(
                            "ignored",
                            "text-xs font-semibold content-['ISS_v8'] text-[#F5E027]",
                        ),
                    ],
                ),
                // Q4: vertical-align (`align-top/middle/bottom/baseline/sub/super`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Vertical Align", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full h-16 px-2 bg-zinc-800 rounded-lg block",
                            vec![
                                ParityNode::empty_box("w-1 h-14 inline-flex bg-zinc-700 align-baseline mr-1"),
                                ParityNode::box_with(
                                    "w-6 h-5 inline-flex bg-sky-500 rounded-sm align-top mr-1 items-center justify-center",
                                    ParityNode::text("T", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-6 h-5 inline-flex bg-emerald-500 rounded-sm align-middle mr-1 items-center justify-center",
                                    ParityNode::text("M", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-6 h-5 inline-flex bg-violet-500 rounded-sm align-bottom mr-1 items-center justify-center",
                                    ParityNode::text("B", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-6 h-5 inline-flex text-xs bg-[#F5E027] rounded-sm align-baseline mr-1 items-center justify-center",
                                    ParityNode::text("L", "text-xs font-bold text-[#141416]"),
                                ),
                                ParityNode::box_with(
                                    "w-6 h-5 inline-flex text-xs bg-rose-500 rounded-sm align-sub mr-1 items-center justify-center",
                                    ParityNode::text("s", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-6 h-5 inline-flex text-xs bg-amber-400 rounded-sm align-super items-center justify-center",
                                    ParityNode::text("S", "text-xs font-bold text-[#141416]"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 33: Linear Gradients, Color Stops & Background Clip (`bg-linear-to-*`, `bg-linear-<angle>`,
/// `/srgb`, `/oklab`, `/oklch`, `from-*`/`via-*`/`to-*` stop positions, `bg-clip-border/padding/content`).
pub fn page_33_bg_linear_gradients() -> ParityFixture {
    ParityFixture::standard(
        "page_33_bg_linear_gradients",
        "Page 33: Linear Gradients, Color Stops & Background Clip",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Cardinal & Diagonal directions
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Linear Directions", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-r from-indigo-500 to-emerald-500 rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-b from-sky-500 to-violet-600 rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-br from-rose-500 to-amber-400 rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-tr from-cyan-400 to-fuchsia-500 rounded-lg",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: Angles & Color-Space Interpolation
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Angles & Interp", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-45 from-sky-500 to-rose-500 rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-135/srgb from-indigo-500 to-emerald-400 rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-r/oklab from-blue-500 to-amber-400 rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-r/oklch from-rose-500 to-cyan-400 rounded-lg",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Color Stops (`from-*`, `via-*`, `to-*` + stop percentages)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Color Stops", "text-xs font-semibold text-zinc-400"),
                        ParityNode::empty_box(
                            "w-full flex-1 bg-linear-to-r from-indigo-500 via-sky-500 to-emerald-500 rounded-lg",
                        ),
                        ParityNode::empty_box(
                            "w-full flex-1 bg-linear-to-r from-rose-500 from-20% via-amber-400 via-55% to-teal-400 to-90% rounded-lg",
                        ),
                        ParityNode::empty_box(
                            "w-full flex-1 bg-linear-to-br from-[#F5E027] via-orange-500 to-rose-600 rounded-2xl",
                        ),
                    ],
                ),
                // Q4: Background Clip (`bg-clip-border`, `bg-clip-padding`, `bg-clip-content`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Background Clip", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-stretch",
                            vec![
                                ParityNode::box_with(
                                    "flex-1 h-full p-2 border-4 border-dashed border-white/60 bg-sky-500 bg-clip-border rounded-lg items-center justify-center",
                                    ParityNode::text("B", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "flex-1 h-full p-2 border-4 border-dashed border-white/60 bg-emerald-500 bg-clip-padding rounded-lg items-center justify-center",
                                    ParityNode::text("P", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "flex-1 h-full p-2 border-4 border-dashed border-white/60 bg-violet-500 bg-clip-content rounded-lg items-center justify-center",
                                    ParityNode::text("C", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 34: Radial & Conic Gradients, `bg-size`, `bg-position`, `bg-repeat`, and `bg-origin`.
pub fn page_34_bg_radial_conic_size_pos() -> ParityFixture {
    ParityFixture::standard(
        "page_34_bg_radial_conic_size_pos",
        "Page 34: Radial & Conic Gradients, Size, Position, Repeat & Origin",
        98.0,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Radial gradients (`bg-radial`, `bg-radial-[at_25%_25%]`, `circle at 75% 50%`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Radial Gradients", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-radial from-sky-400 via-indigo-600 to-zinc-900 rounded-xl",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-radial-[at_25%_25%] from-amber-300 via-rose-500 to-zinc-900 rounded-xl",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-radial-[circle_at_75%_50%] from-emerald-400 to-zinc-900 rounded-xl",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: Conic gradients (`bg-conic`, `bg-conic-180`, `bg-conic-[from_90deg_at_50%_50%]`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Conic Gradients", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-conic from-sky-500 via-violet-500 to-sky-500 rounded-xl",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-conic-180 from-amber-400 via-rose-500 to-amber-400 rounded-xl",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-conic-[from_90deg_at_50%_50%] from-emerald-400 via-cyan-400 to-emerald-400 rounded-full",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Size & Position (`bg-size-[28px_28px]`, `bg-no-repeat`, `bg-top-left/center/bottom-right`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Size & Position", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-zinc-800 bg-radial from-[#F5E027] to-rose-500 bg-size-[28px_28px] bg-no-repeat bg-top-left rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-zinc-800 bg-radial from-sky-400 to-indigo-600 bg-size-[28px_28px] bg-no-repeat bg-center rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-zinc-800 bg-radial from-emerald-400 to-teal-700 bg-size-[28px_28px] bg-no-repeat bg-bottom-right rounded-lg",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Repeat & Origin (`bg-repeat`, `bg-repeat-x`, `bg-repeat-y`, `bg-origin-content`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Repeat & Origin", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 bg-linear-to-br from-sky-500 to-indigo-600 bg-size-[20px_20px] bg-repeat rounded-md",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 bg-linear-to-r from-amber-400 to-rose-500 bg-size-[24px_20px] bg-repeat-x bg-top rounded-md",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 bg-linear-to-b from-emerald-400 to-cyan-500 bg-size-[24px_16px] bg-repeat-y bg-left rounded-md",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full border-4 border-white/30 p-2 bg-linear-to-r from-violet-500 to-fuchsia-500 bg-origin-content bg-clip-content rounded-md",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 35: Border Styles, Per-Side Border Colors, Logical Radii/Widths & Styled Dividers.
pub fn page_35_border_styles_logical() -> ParityFixture {
    ParityFixture::standard(
        "page_35_border_styles_logical",
        "Page 35: Border Styles, Per-Side Colors, Logical Borders & Styled Dividers",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Border Styles (`solid`, `dashed`, `dotted`, `double`, `none`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Border Styles", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "w-full h-full border-2 border-solid border-sky-400 bg-zinc-800 rounded-md",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full border-2 border-dashed border-emerald-400 bg-zinc-800 rounded-md",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full border-2 border-dotted border-amber-400 bg-zinc-800 rounded-md",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full border-4 border-double border-rose-400 bg-zinc-800 rounded-md",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: Per-Side Border Colors (`border-t/r/b/l-*`, `border-x/y-*`, `border-none`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Per-Side Colors", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full border-4 border-t-rose-500 border-r-sky-500 border-b-emerald-500 border-l-amber-400 bg-zinc-800",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border-4 border-t-violet-400 border-r-cyan-400 border-b-[#F5E027] border-l-rose-400 bg-zinc-800 rounded-xl",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border-4 border-x-sky-400 border-y-emerald-400 bg-zinc-800 rounded-lg",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Logical Radius & Border Width (`rounded-s/e/ss/ee`, `rounded-4xl`, `border-s/e`, `border-none`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Logical & 4xl", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full border-s-4 border-e-2 border-sky-400 bg-zinc-800 rounded-s-xl rounded-e-sm",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border-2 border-emerald-400 bg-zinc-800 rounded-ss-2xl rounded-ee-2xl",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border-4 border-none bg-violet-600 rounded-4xl",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Divide Styles (`divide-dashed`, `divide-dotted`, `divide-double`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Divide Styles", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::col(
                                    "flex-1 h-full bg-zinc-800 rounded-lg divide-y-2 divide-dashed divide-sky-400",
                                    vec![
                                        ParityNode::empty_box("w-full flex-1"),
                                        ParityNode::empty_box("w-full flex-1"),
                                        ParityNode::empty_box("w-full flex-1"),
                                    ],
                                ),
                                ParityNode::col(
                                    "flex-1 h-full bg-zinc-800 rounded-lg divide-y-2 divide-dotted divide-amber-400",
                                    vec![
                                        ParityNode::empty_box("w-full flex-1"),
                                        ParityNode::empty_box("w-full flex-1"),
                                        ParityNode::empty_box("w-full flex-1"),
                                    ],
                                ),
                                ParityNode::col(
                                    "flex-1 h-full bg-zinc-800 rounded-lg divide-y-4 divide-double divide-rose-400",
                                    vec![
                                        ParityNode::empty_box("w-full flex-1"),
                                        ParityNode::empty_box("w-full flex-1"),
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

/// Page 36: Outlines (`outline`, `outline-1/2/4`, `outline-<color>`, `outline-solid/dashed/dotted/double/none`,
/// `outline-offset-0/2/4/-2`, rounded expansion & zero layout shift).
pub fn page_36_outlines() -> ParityFixture {
    ParityFixture::standard(
        "page_36_outlines",
        "Page 36: Outlines (Widths, Styles, Colors, Offsets & Zero Layout Shift)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Outline Widths (`outline`, `outline-2`, `outline-4`, `outline-none`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Outline Widths", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-3 p-1 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-md outline outline-sky-400",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-md outline-2 outline-emerald-400",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-md outline-4 outline-[#F5E027]",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-md outline-4 outline-none outline-rose-400",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: Outline Styles (`solid`, `dashed`, `dotted`, `double`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Outline Styles", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-3 p-1 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-md outline-2 outline-solid outline-sky-400",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-md outline-2 outline-dashed outline-emerald-400",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-md outline-2 outline-dotted outline-amber-400",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-md outline-4 outline-double outline-rose-400",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Outline Offsets (`0`, `2`, `4`, `-2`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Outline Offsets", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-3.5 p-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-lg outline-2 outline-sky-400 outline-offset-0",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-lg outline-2 outline-emerald-400 outline-offset-2",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-lg outline-2 outline-amber-400 outline-offset-4",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-zinc-800 rounded-lg outline-2 outline-rose-400 -outline-offset-2",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Zero Layout Shift + Rounded Expansion
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Zero Layout Shift", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 p-2 items-center justify-center",
                            vec![
                                ParityNode::empty_box("w-10 h-10 bg-sky-500 rounded-lg"),
                                ParityNode::empty_box(
                                    "w-10 h-10 bg-emerald-500 rounded-xl outline-4 outline-[#F5E027] outline-offset-2",
                                ),
                                ParityNode::empty_box(
                                    "w-10 h-10 bg-violet-500 rounded-full outline-2 outline-cyan-400 outline-offset-2",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 37: Box Shadows, Colored Shadows, Inset Shadows & Inset Rings (`#106`).
pub fn page_37_shadows_inset_rings() -> ParityFixture {
    ParityFixture::standard(
        "page_37_shadows_inset_rings",
        "Page 37: Box Shadows, Colored Shadows, Inset Shadows & Inset Rings",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Outer drop shadow scale on light surface
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-100 border border-zinc-300 rounded-xl",
                    vec![
                        ParityNode::text("Shadow Scale", "text-xs font-semibold text-zinc-700"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 px-1 items-center justify-around",
                            vec![
                                ParityNode::empty_box("w-7 h-10 bg-white rounded-md shadow-2xs"),
                                ParityNode::empty_box("w-7 h-10 bg-white rounded-md shadow-sm"),
                                ParityNode::empty_box("w-7 h-10 bg-white rounded-md shadow-md"),
                                ParityNode::empty_box("w-7 h-10 bg-white rounded-md shadow-lg"),
                                ParityNode::empty_box("w-7 h-10 bg-white rounded-md shadow-xl"),
                            ],
                        ),
                    ],
                ),
                // Q2: Colored shadows (`shadow-<color>/<alpha>`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Colored Shadows", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-1 items-center justify-around",
                            vec![
                                ParityNode::empty_box(
                                    "w-11 h-11 bg-sky-500 rounded-xl shadow-lg shadow-sky-500/50",
                                ),
                                ParityNode::empty_box(
                                    "w-11 h-11 bg-rose-500 rounded-xl shadow-lg shadow-rose-500/50",
                                ),
                                ParityNode::empty_box(
                                    "w-11 h-11 bg-amber-400 rounded-xl shadow-md shadow-amber-400/50",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Inset shadows (`inset-shadow-sm`, colored `inset-shadow-indigo-500/40`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-100 border border-zinc-300 rounded-xl",
                    vec![
                        ParityNode::text("Inset Shadows", "text-xs font-semibold text-zinc-700"),
                        ParityNode::row(
                            "w-full flex-1 gap-2.5 px-1 items-center justify-around",
                            vec![
                                ParityNode::empty_box(
                                    "w-12 h-11 bg-white rounded-xl inset-shadow-sm",
                                ),
                                ParityNode::empty_box(
                                    "w-12 h-11 bg-indigo-50 rounded-xl inset-shadow-sm inset-shadow-indigo-500/40",
                                ),
                                ParityNode::empty_box(
                                    "w-12 h-11 bg-amber-50 rounded-xl inset-shadow-sm inset-shadow-amber-500/50",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Inset rings & combined outer + inset shadow + ring cards
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Inset Rings & Stacked", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2.5 px-1 items-center justify-around",
                            vec![
                                ParityNode::empty_box(
                                    "w-12 h-11 bg-zinc-800 rounded-xl inset-ring-2 inset-ring-amber-400",
                                ),
                                ParityNode::empty_box(
                                    "w-12 h-11 bg-zinc-800 rounded-xl shadow-lg shadow-sky-500/40 inset-shadow-sm inset-shadow-white/25 inset-ring-2 inset-ring-sky-400",
                                ),
                                ParityNode::empty_box(
                                    "w-12 h-11 bg-zinc-800 rounded-xl shadow-md shadow-violet-500/40 ring-2 ring-violet-400 inset-shadow-sm",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 38: Text Shadows & Real Subtree Opacity (`#107`, `#108`).
pub fn page_38_text_shadow_opacity() -> ParityFixture {
    ParityFixture::standard(
        "page_38_text_shadow_opacity",
        "Page 38: Text Shadows & Subtree Opacity Compositing",
        97.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Text shadow scale on light card
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1 bg-zinc-100 border border-zinc-300 rounded-xl",
                    vec![
                        ParityNode::text("Text Shadow Scale", "text-xs font-semibold text-zinc-600"),
                        ParityNode::text("2xs shadow", "text-sm font-bold text-zinc-900 text-shadow-2xs"),
                        ParityNode::text("sm shadow", "text-sm font-bold text-zinc-900 text-shadow-sm"),
                        ParityNode::text("md shadow", "text-sm font-bold text-zinc-900 text-shadow-md"),
                        ParityNode::text("lg shadow", "text-sm font-bold text-zinc-900 text-shadow-lg"),
                    ],
                ),
                // Q2: Colored text shadows + text-shadow-none
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Colored Text Shadow", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text(
                            "Sky Glow",
                            "text-base font-bold text-white text-shadow-md text-shadow-sky-500/50",
                        ),
                        ParityNode::text(
                            "Rose Glow",
                            "text-base font-bold text-white text-shadow-lg text-shadow-rose-500/60",
                        ),
                        ParityNode::text(
                            "No Shadow",
                            "text-sm font-semibold text-amber-300 text-shadow-lg text-shadow-none",
                        ),
                    ],
                ),
                // Q3: Subtree opacity 100 / 75 / 50 on composite cards
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Opacity 100 / 75 / 50", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::col(
                                    "flex-1 h-full p-1.5 gap-1 bg-sky-500 border-2 border-white rounded-lg opacity-100 items-center justify-center",
                                    vec![
                                        ParityNode::empty_box("w-6 h-3 bg-amber-300 rounded-sm"),
                                        ParityNode::text("100", "text-xs font-bold text-white"),
                                    ],
                                ),
                                ParityNode::col(
                                    "flex-1 h-full p-1.5 gap-1 bg-sky-500 border-2 border-white rounded-lg opacity-75 items-center justify-center",
                                    vec![
                                        ParityNode::empty_box("w-6 h-3 bg-amber-300 rounded-sm"),
                                        ParityNode::text("75", "text-xs font-bold text-white"),
                                    ],
                                ),
                                ParityNode::col(
                                    "flex-1 h-full p-1.5 gap-1 bg-sky-500 border-2 border-white rounded-lg opacity-50 items-center justify-center",
                                    vec![
                                        ParityNode::empty_box("w-6 h-3 bg-amber-300 rounded-sm"),
                                        ParityNode::text("50", "text-xs font-bold text-white"),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Subtree opacity 25 / 10 / 0 on composite cards
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Opacity 25 / 10 / 0", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::col(
                                    "flex-1 h-full p-1.5 gap-1 bg-emerald-500 border-2 border-white rounded-lg opacity-25 items-center justify-center",
                                    vec![
                                        ParityNode::empty_box("w-6 h-3 bg-rose-400 rounded-sm"),
                                        ParityNode::text("25", "text-xs font-bold text-white"),
                                    ],
                                ),
                                ParityNode::col(
                                    "flex-1 h-full p-1.5 gap-1 bg-emerald-500 border-2 border-white rounded-lg opacity-10 items-center justify-center",
                                    vec![
                                        ParityNode::empty_box("w-6 h-3 bg-rose-400 rounded-sm"),
                                        ParityNode::text("10", "text-xs font-bold text-white"),
                                    ],
                                ),
                                ParityNode::col(
                                    "flex-1 h-full p-1.5 gap-1 bg-emerald-500 border-2 border-white rounded-lg opacity-0 items-center justify-center",
                                    vec![
                                        ParityNode::empty_box("w-6 h-3 bg-rose-400 rounded-sm"),
                                        ParityNode::text("0", "text-xs font-bold text-white"),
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

/// Page 39: Background Blend Modes & Mix Blend Modes with Isolation (`#109`, `#110`).
pub fn page_39_blend_modes() -> ParityFixture {
    ParityFixture::standard(
        "page_39_blend_modes",
        "Page 39: Background Blend Modes & Mix Blend Modes (Isolate)",
        98.0,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: bg-blend-multiply / screen / overlay
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("BG Blend A", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-rose-500 bg-linear-to-br from-sky-400 to-amber-300 bg-blend-multiply rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-indigo-600 bg-linear-to-br from-emerald-400 to-rose-400 bg-blend-screen rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-amber-500 bg-linear-to-br from-sky-500 to-violet-600 bg-blend-overlay rounded-lg",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: bg-blend-darken / lighten / difference
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("BG Blend B", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-amber-400 bg-linear-to-r from-sky-500 to-rose-500 bg-blend-darken rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-violet-700 bg-linear-to-r from-emerald-400 to-amber-300 bg-blend-lighten rounded-lg",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-sky-500 bg-linear-to-br from-amber-300 to-rose-500 bg-blend-difference rounded-lg",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: mix-blend-multiply / screen / overlay inside isolate cards
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Mix Blend A", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::stack(
                                    "flex-1 h-full isolate bg-zinc-200 rounded-lg",
                                    vec![
                                        ParityNode::empty_box("absolute top-2 left-2 w-8 h-8 bg-sky-500 rounded-full"),
                                        ParityNode::empty_box(
                                            "absolute top-4 left-5 w-8 h-8 bg-rose-500 rounded-full mix-blend-multiply",
                                        ),
                                    ],
                                ),
                                ParityNode::stack(
                                    "flex-1 h-full isolate bg-zinc-950 rounded-lg",
                                    vec![
                                        ParityNode::empty_box("absolute top-2 left-2 w-8 h-8 bg-sky-500 rounded-full"),
                                        ParityNode::empty_box(
                                            "absolute top-4 left-5 w-8 h-8 bg-rose-500 rounded-full mix-blend-screen",
                                        ),
                                    ],
                                ),
                                ParityNode::stack(
                                    "flex-1 h-full isolate bg-zinc-500 rounded-lg",
                                    vec![
                                        ParityNode::empty_box("absolute top-2 left-2 w-8 h-8 bg-amber-400 rounded-full"),
                                        ParityNode::empty_box(
                                            "absolute top-4 left-5 w-8 h-8 bg-indigo-500 rounded-full mix-blend-overlay",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: mix-blend-difference / exclusion inside isolate cards
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Mix Blend B", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-stretch",
                            vec![
                                ParityNode::stack(
                                    "flex-1 h-full isolate bg-zinc-800 rounded-lg",
                                    vec![
                                        ParityNode::empty_box("absolute top-2 left-3 w-11 h-10 bg-amber-300 rounded-md"),
                                        ParityNode::empty_box(
                                            "absolute top-4 left-8 w-11 h-10 bg-sky-500 rounded-md mix-blend-difference",
                                        ),
                                    ],
                                ),
                                ParityNode::stack(
                                    "flex-1 h-full isolate bg-zinc-800 rounded-lg",
                                    vec![
                                        ParityNode::empty_box("absolute top-2 left-3 w-11 h-10 bg-emerald-400 rounded-md"),
                                        ParityNode::empty_box(
                                            "absolute top-4 left-8 w-11 h-10 bg-rose-500 rounded-md mix-blend-exclusion",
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

/// Page 40: CSS Masking Complete (`#111..#119`: edge/linear/radial/conic fades, luminance, clip, size, position, repeat).
pub fn page_40_masks() -> ParityFixture {
    ParityFixture::standard(
        "page_40_masks",
        "Page 40: CSS Masking (Edge/Linear/Radial/Conic, Luminance, Clip, Size & Repeat)",
        98.0,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Edge fade masks (`mask-b-from-50%`, `mask-r-from-40%`, `mask-x-from-70%`, `mask-y-from-60%`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Edge Fades", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-br from-sky-400 to-indigo-600 rounded-lg mask-b-from-50%",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-br from-emerald-400 to-teal-600 rounded-lg mask-r-from-40%",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-r from-amber-400 to-rose-500 rounded-lg mask-x-from-70%",
                                ),
                                ParityNode::empty_box(
                                    "w-full h-full bg-linear-to-b from-violet-400 to-fuchsia-600 rounded-lg mask-y-from-60%",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: Angled linear, radial, and conic masks
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Linear / Radial / Conic", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-r from-sky-400 to-amber-300 rounded-lg mask-linear-45 mask-linear-from-40% mask-linear-to-90%",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-rose-500 to-violet-500 rounded-lg mask-radial-from-50%",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-emerald-400 to-sky-500 rounded-lg mask-conic-from-50%",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Luminance mask + mask-clip-padding
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Luminance & Clip", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-r from-amber-400 to-rose-500 rounded-lg mask-luminance mask-b-from-white mask-b-from-30% mask-b-to-black",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full p-2 border-4 border-amber-400 bg-sky-500 rounded-lg mask-clip-padding mask-r-from-50%",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: mask-no-repeat + mask-size-[...] + mask-center + mask-repeat
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Size, Pos & Repeat", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-emerald-400 to-cyan-500 rounded-lg mask-radial-from-60% mask-size-[48px_48px] mask-no-repeat mask-center",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-violet-400 to-amber-300 rounded-lg mask-radial-from-55% mask-size-[28px_28px] mask-repeat mask-top-left",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 41: Section 9 Element Color Filters (`#122`, `#123`, `#125`, `#126`, `#127`, `#128`, `#129`).
pub fn page_41_filters_color_matrix() -> ParityFixture {
    ParityFixture::standard(
        "page_41_filters_color_matrix",
        "Page 41: Element Color Filters (Brightness, Contrast, Grayscale, Hue-Rotate, Invert, Saturate & Sepia)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: brightness-50 / brightness-150 / contrast-50 / contrast-150
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Brightness & Contrast", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-sky-500 to-rose-500 rounded-lg brightness-50",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-sky-500 to-rose-500 rounded-lg brightness-150",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-sky-500 to-rose-500 rounded-lg contrast-50",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-sky-500 to-rose-500 rounded-lg contrast-150",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: grayscale / grayscale-50 / sepia
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Grayscale & Sepia", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-r from-emerald-500 via-sky-500 to-rose-500 rounded-lg grayscale",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-r from-emerald-500 via-sky-500 to-rose-500 rounded-lg grayscale-50",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-r from-emerald-500 via-sky-500 to-rose-500 rounded-lg sepia",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: hue-rotate-90 / -hue-rotate-60 / invert
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Hue Rotate & Invert", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-amber-400 via-rose-500 to-indigo-600 rounded-lg hue-rotate-90",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-amber-400 via-rose-500 to-indigo-600 rounded-lg -hue-rotate-60",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-amber-400 via-rose-500 to-indigo-600 rounded-lg invert",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: saturate-0 / saturate-200 / chained brightness-110 contrast-125 saturate-150
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Saturate & Chained", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-teal-400 via-sky-500 to-rose-500 rounded-lg saturate-0",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-teal-400 via-sky-500 to-rose-500 rounded-lg saturate-200",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-linear-to-br from-teal-400 via-sky-500 to-rose-500 rounded-lg brightness-110 contrast-125 saturate-150",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 42: Section 9 Blur & Shape-Following Drop Shadow (`#120`, `#121`, `#124`).
pub fn page_42_filters_blur_drop_shadow() -> ParityFixture {
    ParityFixture::standard(
        "page_42_filters_blur_drop_shadow",
        "Page 42: Gaussian Blur & Shape-Following Drop Shadows (Colored + Silhouette)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: blur-none / blur-xs / blur-sm / blur-md
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Blur Scale", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-1 items-center justify-around",
                            vec![
                                ParityNode::empty_box("w-8 h-12 bg-sky-500 rounded-md blur-none"),
                                ParityNode::empty_box("w-8 h-12 bg-emerald-500 rounded-md blur-xs"),
                                ParityNode::empty_box("w-8 h-12 bg-amber-400 rounded-md blur-sm"),
                                ParityNode::empty_box("w-8 h-12 bg-rose-500 rounded-md blur-md"),
                            ],
                        ),
                    ],
                ),
                // Q2: drop-shadow-sm / drop-shadow-md / drop-shadow-lg on light surface
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-100 border border-zinc-300 rounded-xl",
                    vec![
                        ParityNode::text("Drop Shadow Scale", "text-xs font-semibold text-zinc-700"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-1 items-center justify-around",
                            vec![
                                ParityNode::empty_box("w-10 h-11 bg-white rounded-lg drop-shadow-sm"),
                                ParityNode::empty_box("w-10 h-11 bg-white rounded-lg drop-shadow-md"),
                                ParityNode::empty_box("w-10 h-11 bg-white rounded-lg drop-shadow-lg"),
                            ],
                        ),
                    ],
                ),
                // Q3: Colored drop shadows (`drop-shadow-sky-500/60`, `drop-shadow-rose-500/70`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Colored Drop Shadow", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-4 px-2 items-center justify-around",
                            vec![
                                ParityNode::empty_box(
                                    "w-12 h-11 bg-sky-500 rounded-full drop-shadow-md drop-shadow-sky-500/60",
                                ),
                                ParityNode::empty_box(
                                    "w-14 h-11 bg-rose-500 rounded-xl drop-shadow-lg drop-shadow-rose-500/70",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Shape-following silhouette drop shadow on transparent wrapper + rounded badge & text
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-100 border border-zinc-300 rounded-xl",
                    vec![
                        ParityNode::text("Alpha Silhouette", "text-xs font-semibold text-zinc-700"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-2 items-center justify-around",
                            vec![
                                ParityNode::box_with(
                                    "p-1 drop-shadow-lg drop-shadow-indigo-600/70",
                                    ParityNode::empty_box("w-11 h-11 bg-indigo-500 rounded-full"),
                                ),
                                ParityNode::box_with(
                                    "p-1 drop-shadow-md drop-shadow-sky-500/60",
                                    ParityNode::text("ISS", "text-lg font-bold text-zinc-900"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 43: Section 9 Backdrop Filters & Frosted Glass (`#130..#139`).
pub fn page_43_backdrop_filters_glass() -> ParityFixture {
    ParityFixture::standard(
        "page_43_backdrop_filters_glass",
        "Page 43: Backdrop Filters & Frosted Glass (Blur, Matrix, Opacity & Saturated Glass)",
        98.0,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: backdrop-blur-xs / sm / md over striped vibrant backdrop
                ParityNode::stack(
                    "w-full h-full isolate rounded-xl overflow-hidden bg-linear-to-r from-rose-500 via-amber-400 to-sky-500",
                    vec![
                        ParityNode::empty_box("absolute top-3 left-4 w-10 h-24 bg-indigo-700 rounded-md"),
                        ParityNode::empty_box("absolute top-4 right-5 w-12 h-22 bg-emerald-500 rounded-full"),
                        ParityNode::row(
                            "absolute inset-0 p-2.5 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-white/20 border border-white/30 rounded-lg backdrop-blur-xs",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-white/20 border border-white/30 rounded-lg backdrop-blur-sm",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full bg-white/20 border border-white/30 rounded-lg backdrop-blur-md",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: backdrop-brightness-75 / 125 / backdrop-contrast-125
                ParityNode::stack(
                    "w-full h-full isolate rounded-xl overflow-hidden bg-linear-to-br from-emerald-500 via-sky-500 to-violet-600",
                    vec![
                        ParityNode::empty_box("absolute top-3 left-6 w-28 h-8 bg-amber-300 rounded-md"),
                        ParityNode::empty_box("absolute bottom-3 right-4 w-24 h-8 bg-rose-500 rounded-md"),
                        ParityNode::row(
                            "absolute inset-0 p-2.5 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full border border-white/30 rounded-lg backdrop-brightness-75",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border border-white/30 rounded-lg backdrop-brightness-125",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border border-white/30 rounded-lg backdrop-contrast-125",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: backdrop-grayscale / backdrop-hue-rotate-90 / backdrop-invert / backdrop-invert backdrop-opacity-50
                ParityNode::stack(
                    "w-full h-full isolate rounded-xl overflow-hidden bg-linear-to-r from-amber-400 via-rose-500 to-indigo-600",
                    vec![
                        ParityNode::empty_box("absolute top-4 left-3 w-44 h-6 bg-emerald-400 rounded-full"),
                        ParityNode::row(
                            "absolute inset-0 p-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::empty_box(
                                    "flex-1 h-full border border-white/30 rounded-md backdrop-grayscale",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border border-white/30 rounded-md backdrop-hue-rotate-90",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border border-white/30 rounded-md backdrop-invert",
                                ),
                                ParityNode::empty_box(
                                    "flex-1 h-full border border-white/30 rounded-md backdrop-invert backdrop-opacity-50",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Combined frosted-glass card (`bg-white/20 backdrop-blur-md backdrop-saturate-150 border border-white/30 rounded-xl`) + backdrop-sepia
                ParityNode::stack(
                    "w-full h-full isolate rounded-xl overflow-hidden bg-linear-to-br from-sky-500 via-fuchsia-500 to-amber-400",
                    vec![
                        ParityNode::empty_box("absolute top-2 left-3 w-16 h-16 bg-emerald-400 rounded-full"),
                        ParityNode::empty_box("absolute bottom-2 right-3 w-16 h-16 bg-indigo-700 rounded-lg"),
                        ParityNode::row(
                            "absolute inset-0 p-2.5 gap-2 items-stretch",
                            vec![
                                ParityNode::col(
                                    "flex-1 h-full p-2 gap-1 bg-white/20 backdrop-blur-md backdrop-saturate-150 border border-white/30 rounded-xl justify-center",
                                    vec![
                                        ParityNode::text("Glass", "text-sm font-bold text-white"),
                                        ParityNode::text("Blur + Sat", "text-xs text-white/90"),
                                    ],
                                ),
                                ParityNode::empty_box(
                                    "w-14 h-full bg-white/10 backdrop-sepia border border-white/30 rounded-xl",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 44: Section 10 Tables (`#140..#143`: `border-collapse`, `border-separate`,
/// `border-spacing-*`, `table-fixed`, `table-auto`, `caption-top`, `caption-bottom`).
pub fn page_44_tables() -> ParityFixture {
    ParityFixture::standard(
        "page_44_tables",
        "Page 44: Tables (Fixed/Auto Layout, Collapse/Separate Borders, Border Spacing & Captions)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: table-fixed + border-collapse + caption-top
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::table(
                            "w-full table-fixed border-collapse caption-top",
                            Some((
                                "caption-top pb-1.5 text-left",
                                ParityNode::text("Fixed Top", "text-xs font-semibold text-sky-400"),
                            )),
                            vec![
                                ParityNode::table_row(
                                    "bg-zinc-800",
                                    vec![
                                        ParityNode::table_header("border border-zinc-600 p-1.5 text-left", ParityNode::empty_box("w-8 h-2.5 bg-sky-400 rounded-sm")),
                                        ParityNode::table_header("border border-zinc-600 p-1.5 text-left", ParityNode::empty_box("w-8 h-2.5 bg-indigo-400 rounded-sm")),
                                        ParityNode::table_header("border border-zinc-600 p-1.5 text-left", ParityNode::empty_box("w-8 h-2.5 bg-violet-400 rounded-sm")),
                                    ],
                                ),
                                ParityNode::table_row(
                                    "bg-zinc-900",
                                    vec![
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("A1", "text-xs text-zinc-200")),
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("B1", "text-xs text-zinc-200")),
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("C1", "text-xs text-zinc-200")),
                                    ],
                                ),
                                ParityNode::table_row(
                                    "bg-zinc-950",
                                    vec![
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("A2", "text-xs text-zinc-300")),
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("B2", "text-xs text-zinc-300")),
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("C2", "text-xs text-zinc-300")),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: table-auto + border-collapse + caption-bottom
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::table(
                            "w-full table-auto border-collapse caption-bottom",
                            Some((
                                "caption-bottom pt-1.5 text-left",
                                ParityNode::text("Auto Bottom", "text-xs font-semibold text-emerald-400"),
                            )),
                            vec![
                                ParityNode::table_row(
                                    "bg-zinc-800",
                                    vec![
                                        ParityNode::table_header("border border-zinc-600 p-1.5 text-left", ParityNode::empty_box("w-4 h-2.5 bg-emerald-400 rounded-sm")),
                                        ParityNode::table_header("border border-zinc-600 p-1.5 text-left", ParityNode::empty_box("w-20 h-2.5 bg-teal-400 rounded-sm")),
                                        ParityNode::table_header("border border-zinc-600 p-1.5 text-left", ParityNode::empty_box("w-5 h-2.5 bg-cyan-400 rounded-sm")),
                                    ],
                                ),
                                ParityNode::table_row(
                                    "bg-zinc-900",
                                    vec![
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("1", "text-xs text-zinc-200")),
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("Auto Wide", "text-xs text-zinc-200")),
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("Y", "text-xs text-emerald-300")),
                                    ],
                                ),
                                ParityNode::table_row(
                                    "bg-zinc-950",
                                    vec![
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("2", "text-xs text-zinc-300")),
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("Measured", "text-xs text-zinc-300")),
                                        ParityNode::table_cell("border border-zinc-600 p-1 text-left", ParityNode::text("Y", "text-xs text-emerald-300")),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: border-separate + border-spacing-2 (8px uniform)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Spacing-2", "text-xs font-semibold text-amber-400"),
                        ParityNode::table(
                            "w-full table-fixed border-separate border-spacing-2 bg-zinc-950 border border-zinc-700",
                            None,
                            vec![
                                ParityNode::table_row(
                                    "",
                                    vec![
                                        ParityNode::table_cell("bg-sky-600 border border-sky-400 p-1.5", ParityNode::empty_box("w-full h-3 bg-sky-300/40 rounded-sm")),
                                        ParityNode::table_cell("bg-indigo-600 border border-indigo-400 p-1.5", ParityNode::empty_box("w-full h-3 bg-indigo-300/40 rounded-sm")),
                                    ],
                                ),
                                ParityNode::table_row(
                                    "",
                                    vec![
                                        ParityNode::table_cell("bg-emerald-600 border border-emerald-400 p-1.5", ParityNode::empty_box("w-full h-3 bg-emerald-300/40 rounded-sm")),
                                        ParityNode::table_cell("bg-violet-600 border border-violet-400 p-1.5", ParityNode::empty_box("w-full h-3 bg-violet-300/40 rounded-sm")),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: border-separate + border-spacing-x-3 border-spacing-y-1 (12px x 4px)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Spacing X-3 Y-1", "text-xs font-semibold text-rose-400"),
                        ParityNode::table(
                            "w-full table-fixed border-separate border-spacing-x-3 border-spacing-y-1 bg-zinc-950 border border-zinc-700",
                            None,
                            vec![
                                ParityNode::table_row(
                                    "",
                                    vec![
                                        ParityNode::table_cell("bg-rose-600 border border-rose-400 p-1.5", ParityNode::empty_box("w-full h-3 bg-rose-300/40 rounded-sm")),
                                        ParityNode::table_cell("bg-amber-600 border border-amber-400 p-1.5", ParityNode::empty_box("w-full h-3 bg-amber-300/40 rounded-sm")),
                                    ],
                                ),
                                ParityNode::table_row(
                                    "",
                                    vec![
                                        ParityNode::table_cell("bg-teal-600 border border-teal-400 p-1.5", ParityNode::empty_box("w-full h-3 bg-teal-300/40 rounded-sm")),
                                        ParityNode::table_cell("bg-cyan-600 border border-cyan-400 p-1.5", ParityNode::empty_box("w-full h-3 bg-cyan-300/40 rounded-sm")),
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

/// Page 45: Section 12 2D Transforms (`#153..#157`, `#159`: `translate`, `rotate`, `scale`,
/// `skew`, `transform-origin`, and CSS Transforms Level 2 composition).
pub fn page_45_transforms_2d() -> ParityFixture {
    ParityFixture::standard(
        "page_45_transforms_2d",
        "Page 45: 2D Transforms (Translate, Rotate, Scale, Skew, Origins & Composition)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: translate-x-4, -translate-y-2, translate-1/2
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Translate", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-4 px-2 items-center justify-around",
                            vec![
                                ParityNode::box_with(
                                    "w-10 h-10 bg-zinc-800 rounded-md",
                                    ParityNode::empty_box("w-10 h-10 bg-sky-500 rounded-md translate-x-4"),
                                ),
                                ParityNode::box_with(
                                    "w-10 h-10 bg-zinc-800 rounded-md",
                                    ParityNode::empty_box("w-10 h-10 bg-emerald-500 rounded-md -translate-y-2"),
                                ),
                                ParityNode::box_with(
                                    "w-10 h-10 bg-zinc-800 rounded-md",
                                    ParityNode::empty_box("w-10 h-10 bg-amber-400 rounded-md translate-1/2"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: rotate-12, -rotate-45, origin-top-left, origin-bottom-right, origin-center
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Rotate & Origin", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-2 items-center justify-around",
                            vec![
                                ParityNode::empty_box("w-9 h-9 bg-sky-500 rounded-md rotate-12 origin-center"),
                                ParityNode::empty_box("w-9 h-9 bg-rose-500 rounded-md -rotate-45 origin-center"),
                                ParityNode::empty_box("w-9 h-9 bg-emerald-500 rounded-md rotate-12 origin-top-left"),
                                ParityNode::empty_box("w-9 h-9 bg-violet-500 rounded-md -rotate-12 origin-bottom-right"),
                            ],
                        ),
                    ],
                ),
                // Q3: scale-75, scale-110, scale-x-125
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Scale", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-4 px-2 items-center justify-around",
                            vec![
                                ParityNode::empty_box("w-10 h-10 bg-sky-500 rounded-lg scale-75"),
                                ParityNode::empty_box("w-10 h-10 bg-emerald-500 rounded-lg scale-110"),
                                ParityNode::empty_box("w-10 h-10 bg-amber-400 rounded-lg scale-x-125"),
                            ],
                        ),
                    ],
                ),
                // Q4: skew-x-12, -skew-y-6, combined translate-x-2 rotate-6 scale-95
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Skew & Combined", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-4 px-2 items-center justify-around",
                            vec![
                                ParityNode::empty_box("w-10 h-10 bg-fuchsia-500 rounded-md skew-x-12"),
                                ParityNode::empty_box("w-10 h-10 bg-cyan-500 rounded-md -skew-y-6"),
                                ParityNode::empty_box(
                                    "w-10 h-10 bg-indigo-500 rounded-md translate-x-2 rotate-6 scale-95",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 46: Section 12 3D Transforms & CSS Zoom (`#150..#152`, `#153`, `#158`, `#160`:
/// `perspective-*`, `perspective-origin-*`, `rotate-x/y-*`, `transform-3d`,
/// `backface-visible/hidden`, and CSS `zoom`).
pub fn page_46_transforms_3d_zoom() -> ParityFixture {
    ParityFixture::standard(
        "page_46_transforms_3d_zoom",
        "Page 46: 3D Perspective, Rotate-X/Y, Backface Culling & CSS Zoom",
        98.0,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: perspective-near + perspective-origin-center + rotate-x-30 / rotate-y-35 + transform-3d
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("3D Perspective Center", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-4 px-2 items-center justify-around perspective-near perspective-origin-center",
                            vec![
                                ParityNode::box_with(
                                    "w-14 h-12 bg-sky-500 border-2 border-sky-300 rounded-lg items-center justify-center transform-3d rotate-x-30",
                                    ParityNode::text("RX", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-14 h-12 bg-emerald-500 border-2 border-emerald-300 rounded-lg items-center justify-center transform-3d rotate-y-35",
                                    ParityNode::text("RY", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: perspective-normal + perspective-origin-top-left + rotate-y-35 / -rotate-x-30
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Perspective Top-Left", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-4 px-2 items-center justify-around perspective-normal perspective-origin-top-left",
                            vec![
                                ParityNode::box_with(
                                    "w-14 h-12 bg-violet-500 border-2 border-violet-300 rounded-lg items-center justify-center transform-3d rotate-y-35",
                                    ParityNode::text("TL", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-14 h-12 bg-amber-500 border-2 border-amber-300 rounded-lg items-center justify-center transform-3d -rotate-x-30",
                                    ParityNode::text("-X", "text-xs font-bold text-zinc-950"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: backface-visible vs backface-hidden (`rotate-y-180 backface-hidden` culled!)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Backface Visibility", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-4 px-2 items-center justify-around perspective-normal",
                            vec![
                                ParityNode::box_with(
                                    "w-16 h-12 bg-zinc-800 border border-zinc-700 rounded-lg items-center justify-center",
                                    ParityNode::box_with(
                                        "w-14 h-10 bg-rose-500 rounded-md items-center justify-center rotate-y-180 backface-visible",
                                        ParityNode::text("VIS", "text-xs font-bold text-white"),
                                    ),
                                ),
                                ParityNode::box_with(
                                    "w-16 h-12 bg-zinc-800 border border-zinc-700 rounded-lg items-center justify-center",
                                    ParityNode::box_with(
                                        "w-14 h-10 bg-sky-500 rounded-md items-center justify-center rotate-y-180 backface-hidden",
                                        ParityNode::text("HID", "text-xs font-bold text-white"),
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: CSS `zoom` cards (zoom-75, zoom-normal, zoom-125)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("CSS Zoom", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 px-1 items-center justify-around",
                            vec![
                                ParityNode::box_with(
                                    "w-12 h-10 bg-sky-500 rounded-md items-center justify-center zoom-75",
                                    ParityNode::text("75", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-12 h-10 bg-emerald-500 rounded-md items-center justify-center zoom-normal",
                                    ParityNode::text("100", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-12 h-10 bg-amber-500 rounded-md items-center justify-center zoom-125",
                                    ParityNode::text("125", "text-xs font-bold text-zinc-950"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 47: Section 11 Transitions & Animation (`#144..#149`: `animate-spin`, `animate-pulse`,
/// `animate-ping`, `animate-bounce`, plus cubic-bezier interpolated `transition-all duration-400 ease-in-out`).
pub fn page_47_animations_transitions() -> ParityFixture {
    ParityFixture::standard(
        "page_47_animations_transitions",
        "Page 47: Keyframe Animations (Spin/Pulse/Ping/Bounce) & Cubic-Bezier Transitions",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: animate-spin mid-frame snapshots at t=0.125s (45deg) & t=0.25s (90deg)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("animate-spin (0.125s / 0.25s)", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-6 px-2 items-center justify-around",
                            vec![
                                ParityNode::animated_box(
                                    "w-12 h-12 bg-sky-500 border-t-4 border-white rounded-lg items-center justify-center animate-spin",
                                    0.125,
                                    Some(ParityNode::text("45", "text-xs font-bold text-white")),
                                ),
                                ParityNode::animated_box(
                                    "w-12 h-12 bg-violet-500 border-t-4 border-amber-300 rounded-lg items-center justify-center animate-spin",
                                    0.25,
                                    Some(ParityNode::text("90", "text-xs font-bold text-white")),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: animate-pulse (t=1.0s) & animate-ping (t=0.5s)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("animate-pulse & animate-ping", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-4 px-2 items-center justify-around",
                            vec![
                                ParityNode::animated_box(
                                    "w-16 h-12 bg-emerald-500 rounded-lg items-center justify-center animate-pulse",
                                    1.0,
                                    Some(ParityNode::text("50%", "text-xs font-bold text-white")),
                                ),
                                ParityNode::animated_box(
                                    "w-10 h-10 bg-sky-400 rounded-full animate-ping",
                                    0.5,
                                    None,
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: animate-bounce (t=0.25s) alongside static reference
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("animate-bounce (0.25s)", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-5 px-2 items-center justify-around",
                            vec![
                                ParityNode::box_with(
                                    "w-12 h-12 bg-zinc-800 border border-zinc-700 rounded-lg items-center justify-center animate-none",
                                    ParityNode::text("REF", "text-xs font-bold text-zinc-400"),
                                ),
                                ParityNode::animated_box(
                                    "w-12 h-12 bg-amber-500 rounded-lg items-center justify-center animate-bounce",
                                    0.25,
                                    Some(ParityNode::text("BNC", "text-xs font-bold text-zinc-950")),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: cubic-bezier interpolated transition cards (`transition-all duration-400 ease-in-out` at t=200ms)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("transition-all (200ms / 400ms)", "text-xs font-semibold text-zinc-400"),
                        ParityNode::col(
                            "w-full flex-1 gap-2 justify-center",
                            vec![
                                ParityNode::transition_box(
                                    "w-16 h-8 bg-sky-500 rounded-sm opacity-100 transition-all duration-400 ease-in-out",
                                    "w-44 h-8 bg-emerald-500 rounded-xl opacity-75 transition-all duration-400 ease-in-out",
                                    200.0,
                                    None,
                                ),
                                ParityNode::transition_box(
                                    "w-20 h-8 bg-rose-500 rounded-md transition-all duration-400 ease-out",
                                    "w-44 h-8 bg-amber-400 rounded-2xl transition-all duration-400 ease-out",
                                    200.0,
                                    None,
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 48: Section 14 SVG (`#181..#183`: `fill-*`, `stroke-*`, `stroke-<n>` / `stroke-[3px]`).
pub fn page_48_svg_fill_stroke() -> ParityFixture {
    let circle_scene = SvgScene::new(24.0, 24.0).circle(12.0, 12.0, 9.0);
    let rrect_scene = SvgScene::new(24.0, 24.0).rounded_rect(3.0, 4.0, 18.0, 16.0, 3.0, 3.0);
    let star_scene = SvgScene::new(24.0, 24.0).polygon(vec![
        (12.0, 2.0),
        (15.0, 9.0),
        (22.0, 9.0),
        (16.5, 13.5),
        (18.5, 21.0),
        (12.0, 16.5),
        (5.5, 21.0),
        (7.5, 13.5),
        (2.0, 9.0),
        (9.0, 9.0),
    ]);
    let check_path = SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .line_join(SvgLineJoin::Round)
        .path("M4 12 L10 18 L20 6");
    let wave_path = SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .path("M3 16 C7 4, 11 4, 12 12 Q16 20, 21 8");
    let diamond_scene = SvgScene::new(24.0, 24.0)
        .line_join(SvgLineJoin::Miter)
        .polygon(vec![(12.0, 3.0), (21.0, 12.0), (12.0, 21.0), (3.0, 12.0)]);
    let shield_path = SvgScene::new(24.0, 24.0)
        .line_join(SvgLineJoin::Round)
        .path("M12 3 L20 6 V12 C20 16.8 16.4 20.2 12 21.5 C7.6 20.2 4 16.8 4 12 V6 Z");
    let tri_scene = SvgScene::new(24.0, 24.0)
        .line_join(SvgLineJoin::Round)
        .polygon(vec![(12.0, 3.0), (21.0, 19.0), (3.0, 19.0)]);
    let spark_scene = SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .line_join(SvgLineJoin::Round)
        .polyline(vec![
            (2.0, 18.0),
            (7.0, 11.0),
            (12.0, 15.0),
            (17.0, 6.0),
            (22.0, 9.0),
        ]);
    let ring_path = SvgScene::new(24.0, 24.0)
        .fill_rule(SvgFillRule::EvenOdd)
        .circle(12.0, 12.0, 9.0)
        .line(7.0, 12.0, 17.0, 12.0);
    // Real W3C SVG 2 elliptical arc path with compact flag grammar (`11`, `00`)
    let moon_arc_path = SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .line_join(SvgLineJoin::Round)
        .path("M21 12.79A9 9 0 1111.21 3 7 7 0 0021 12.79z");

    ParityFixture::standard(
        "page_48_svg_fill_stroke",
        "Page 48: SVG Fill, Stroke Color & Stroke Width",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Fill utilities (`fill-sky-500`, `fill-amber-400/70`, `fill-current`, `stroke-none`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("SVG Fill & Alpha", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-1 items-center justify-around",
                            vec![
                                ParityNode::svg(circle_scene.clone(), "w-12 h-12 fill-sky-500 stroke-none"),
                                ParityNode::svg(rrect_scene.clone(), "w-12 h-12 fill-amber-400/70 stroke-slate-900 stroke-2"),
                                ParityNode::svg(star_scene.clone(), "w-12 h-12 text-rose-400 fill-current stroke-none"),
                            ],
                        ),
                    ],
                ),
                // Q2: Stroke-only icons (`fill-none`, `stroke-emerald-500`, `stroke-1`, `stroke-2`, `stroke-[3px]`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Stroke Widths (1 / 2 / 3px)", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-1 items-center justify-around",
                            vec![
                                ParityNode::svg(check_path, "w-12 h-12 fill-none stroke-emerald-500 stroke-1"),
                                ParityNode::svg(wave_path, "w-12 h-12 fill-none stroke-sky-400 stroke-2"),
                                ParityNode::svg(diamond_scene, "w-12 h-12 fill-none stroke-amber-400 stroke-[3px]"),
                            ],
                        ),
                    ],
                ),
                // Q3: Simultaneous fill + stroke + polyline
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Combined Fill + Stroke", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-1 items-center justify-around",
                            vec![
                                ParityNode::svg(shield_path, "w-12 h-12 fill-violet-500 stroke-white stroke-2"),
                                ParityNode::svg(tri_scene, "w-12 h-12 fill-emerald-500/80 stroke-slate-900 stroke-[3px]"),
                                ParityNode::svg(spark_scene, "w-12 h-12 fill-none stroke-rose-400 stroke-2"),
                            ],
                        ),
                    ],
                ),
                // Q4: Inherited `fill-current`, `fill-transparent`, arbitrary hex fill/stroke
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Current, Transparent & Hex", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-3 px-1 items-center justify-around text-cyan-400",
                            vec![
                                ParityNode::svg(ring_path, "w-12 h-12 fill-current stroke-slate-900 stroke-1"),
                                ParityNode::svg(moon_arc_path, "w-12 h-12 fill-transparent stroke-indigo-400 stroke-2"),
                                ParityNode::svg(rrect_scene, "w-12 h-12 fill-[#f59e0b] stroke-[#0f172a] stroke-2"),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 49: Section 15 Accessibility (`#184` `forced-color-adjust-*` + `sr-only` / `not-sr-only`
/// + responsive `sr-only sm:not-sr-only`).
pub fn page_49_accessibility_sr_only() -> ParityFixture {
    ParityFixture::standard(
        "page_49_accessibility_sr_only",
        "Page 49: Accessibility (sr-only, not-sr-only, sm:not-sr-only & forced-color-adjust)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: `sr-only` leaves zero visible pixels and zero layout shift between A & B
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("sr-only Zero Footprint", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-center",
                            vec![
                                ParityNode::box_with(
                                    "px-3 py-1.5 bg-sky-500 rounded-md",
                                    ParityNode::text("Left", "text-xs font-bold text-white"),
                                ),
                                ParityNode::text("Hidden screen reader label", "sr-only"),
                                ParityNode::box_with(
                                    "w-20 h-10 bg-rose-500 sr-only",
                                    ParityNode::text("Secret", "text-xs text-white"),
                                ),
                                ParityNode::box_with(
                                    "px-3 py-1.5 bg-emerald-500 rounded-md",
                                    ParityNode::text("Right", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: `not-sr-only` restores visibility cleanly
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("not-sr-only Restored", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-center",
                            vec![
                                ParityNode::box_with(
                                    "sr-only not-sr-only px-3 py-1.5 bg-violet-500 rounded-md",
                                    ParityNode::text("Shown", "text-xs font-bold text-white"),
                                ),
                                ParityNode::text(
                                    "Visible Text",
                                    "sr-only not-sr-only text-xs font-semibold text-sky-300",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Responsive `sr-only sm:not-sr-only` (480px hidden vs 720px visible)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("sr-only sm:not-sr-only", "text-xs font-semibold text-zinc-400"),
                        ParityNode::col(
                            "w-full flex-1 gap-2 justify-center",
                            vec![
                                ParityNode::viewport_scope(
                                    480.0,
                                    ParityNode::row(
                                        "w-full gap-2 items-center",
                                        vec![
                                            ParityNode::box_with(
                                                "px-2 py-1 bg-zinc-800 border border-zinc-700 rounded-md",
                                                ParityNode::text("Base", "text-xs font-semibold text-zinc-300"),
                                            ),
                                            ParityNode::text(
                                                "Settings",
                                                "sr-only sm:not-sr-only text-xs font-semibold text-amber-300",
                                            ),
                                            ParityNode::box_with(
                                                "w-3 h-3 bg-sky-400 rounded-full",
                                                ParityNode::text("", "text-xs"),
                                            ),
                                        ],
                                    ),
                                ),
                                ParityNode::viewport_scope(
                                    720.0,
                                    ParityNode::row(
                                        "w-full gap-2 items-center",
                                        vec![
                                            ParityNode::box_with(
                                                "px-2 py-1 bg-zinc-800 border border-zinc-700 rounded-md",
                                                ParityNode::text("SM+", "text-xs font-semibold text-zinc-300"),
                                            ),
                                            ParityNode::text(
                                                "Settings",
                                                "sr-only sm:not-sr-only text-xs font-semibold text-emerald-400",
                                            ),
                                            ParityNode::box_with(
                                                "w-3 h-3 bg-emerald-400 rounded-full",
                                                ParityNode::text("", "text-xs"),
                                            ),
                                        ],
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: `forced-color-adjust-none` & `forced-color-adjust-auto`
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("forced-color-adjust", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2.5 items-center justify-around",
                            vec![
                                ParityNode::box_with(
                                    "px-3 py-2 bg-amber-500 border-2 border-amber-300 rounded-lg forced-color-adjust-none",
                                    ParityNode::text("None", "text-xs font-bold text-zinc-950"),
                                ),
                                ParityNode::box_with(
                                    "px-3 py-2 bg-indigo-500 border-2 border-indigo-300 rounded-lg forced-color-adjust-auto",
                                    ParityNode::text("Auto", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 50: Section 13 Interactivity Controls (`#161 accent-color`, `#162 appearance`,
/// `#163 caret-color`, `#164 color-scheme`, `#166 field-sizing`, `#168 resize`, `#179 user-select`).
pub fn page_50_interactivity_controls() -> ParityFixture {
    let check_icon = SvgScene::new(16.0, 16.0).path("M3.5 8.5L6.5 11.5L12.5 4.5");
    ParityFixture::standard(
        "page_50_interactivity_controls",
        "Page 50: Interactivity Controls (accent, appearance, caret, scheme, field-sizing, resize & select)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2 bg-zinc-950 items-stretch",
            vec![
                // Q1: `accent-sky-500`, `accent-emerald-500`, `appearance-none` custom checkboxes & radios
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Accent", "text-xs font-semibold text-zinc-400"),
                        ParityNode::col(
                            "w-full flex-1 gap-2.5 justify-center",
                            vec![
                                ParityNode::row(
                                    "w-full gap-2.5 items-center",
                                    vec![
                                        ParityNode::box_with(
                                            "w-5 h-5 bg-sky-500 rounded-sm items-center justify-center accent-sky-500 appearance-none",
                                            ParityNode::svg(check_icon.clone(), "w-3.5 h-3.5 fill-none stroke-white stroke-2"),
                                        ),
                                        ParityNode::text("Sky", "text-xs font-medium text-zinc-200 select-none"),
                                    ],
                                ),
                                ParityNode::row(
                                    "w-full gap-2.5 items-center",
                                    vec![
                                        ParityNode::box_with(
                                            "w-5 h-5 bg-emerald-500 rounded-full items-center justify-center accent-emerald-500 appearance-none",
                                            ParityNode::empty_box("w-2 h-2 bg-white rounded-full"),
                                        ),
                                        ParityNode::text("Emerald", "text-xs font-medium text-zinc-200 select-none"),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: `caret-rose-500`, `field-sizing-content`, `field-sizing-fixed`, `appearance-none`
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Caret & Field", "text-xs font-semibold text-zinc-400"),
                        ParityNode::col(
                            "w-full flex-1 gap-2 justify-center",
                            vec![
                                ParityNode::row(
                                    "w-full px-2.5 py-1.5 bg-zinc-950 border border-rose-500/70 rounded-md items-center gap-1 caret-rose-500 field-sizing-fixed appearance-none",
                                    vec![
                                        ParityNode::text("Rose", "text-xs font-mono text-zinc-100 select-text"),
                                        ParityNode::empty_box("w-0.5 h-3.5 bg-rose-500"),
                                    ],
                                ),
                                ParityNode::row(
                                    "px-2.5 py-1.5 bg-zinc-800 border border-zinc-700 rounded-md items-center caret-amber-400 field-sizing-content",
                                    vec![
                                        ParityNode::text("Content", "text-xs font-medium text-amber-300 select-all"),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: `scheme-dark`, `scheme-light`
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Color Scheme", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-center",
                            vec![
                                ParityNode::col(
                                    "flex-1 p-2.5 gap-1.5 bg-zinc-950 border border-zinc-700 rounded-lg scheme-dark",
                                    vec![
                                        ParityNode::text("Dark", "text-xs font-bold text-white"),
                                        ParityNode::empty_box("w-full h-2 bg-sky-500 rounded-sm"),
                                    ],
                                ),
                                ParityNode::col(
                                    "flex-1 p-2.5 gap-1.5 bg-zinc-100 border border-zinc-300 rounded-lg scheme-light",
                                    vec![
                                        ParityNode::text("Light", "text-xs font-bold text-zinc-900"),
                                        ParityNode::empty_box("w-full h-2 bg-emerald-500 rounded-sm"),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: `resize-none`, `resize`, `resize-x`, `resize-y`, `select-none/text/all/auto`
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Resize & Select", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-zinc-800 border border-zinc-700 rounded-md items-center justify-center resize-none select-none",
                                    ParityNode::text("None", "text-xs font-medium text-zinc-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-zinc-800 border border-sky-500/40 rounded-md items-center justify-center resize-y select-text",
                                    ParityNode::text("Text", "text-xs font-medium text-sky-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-zinc-800 border border-emerald-500/40 rounded-md items-center justify-center resize-x select-all",
                                    ParityNode::text("All", "text-xs font-medium text-emerald-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-zinc-800 border border-violet-500/40 rounded-md items-center justify-center resize select-auto",
                                    ParityNode::text("Both", "text-xs font-medium text-violet-300"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 51: Section 13 Interactivity Scroll & Snap (`#169 scroll-behavior`, `#170 scrollbar-color`,
/// `#171 scrollbar-width`, `#172 scrollbar-gutter`, `#173 scroll-margin`, `#174 scroll-padding`,
/// `#175 scroll-snap-align`, `#176 scroll-snap-stop`, `#177 scroll-snap-type`).
pub fn page_51_interactivity_scroll_snap() -> ParityFixture {
    ParityFixture::standard(
        "page_51_interactivity_scroll_snap",
        "Page 51: Interactivity Scroll & Snap (scroll-smooth, scrollbar-*, scroll-m/p-* & snap-*)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2 bg-zinc-950 items-stretch",
            vec![
                // Q1: Horizontal snap carousel (`snap-x snap-mandatory scroll-smooth scrollbar-none scroll-px-2`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Snap-X", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 p-1.5 bg-zinc-950 border border-zinc-800 rounded-lg overflow-x-auto scroll-smooth scrollbar-none snap-x snap-mandatory scroll-px-2 items-center",
                            vec![
                                ParityNode::box_with(
                                    "w-20 h-14 bg-sky-500 rounded-md shrink-0 items-center justify-center snap-start snap-always scroll-m-1",
                                    ParityNode::text("A", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-20 h-14 bg-indigo-500 rounded-md shrink-0 items-center justify-center snap-center snap-normal scroll-m-1",
                                    ParityNode::text("B", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-20 h-14 bg-violet-500 rounded-md shrink-0 items-center justify-center snap-end scroll-m-1",
                                    ParityNode::text("C", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: Styled scrollbar (`scrollbar-thin scrollbar-thumb-sky-500 scrollbar-track-zinc-800 scroll-p-2`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Scrollbar", "text-xs font-semibold text-zinc-400"),
                        ParityNode::col(
                            "w-full flex-1 gap-1.5 p-1.5 bg-zinc-950 border border-zinc-800 rounded-lg overflow-y-auto scrollbar-thin scrollbar-thumb-sky-500 scrollbar-track-zinc-800 scroll-p-2",
                            vec![
                                ParityNode::box_with(
                                    "w-full h-6 shrink-0 px-2 bg-zinc-800 rounded-md items-center snap-start scroll-mt-2",
                                    ParityNode::text("Thumb", "text-xs text-sky-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-6 shrink-0 px-2 bg-zinc-800 rounded-md items-center snap-start scroll-mt-2",
                                    ParityNode::text("Track", "text-xs text-zinc-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-6 shrink-0 px-2 bg-zinc-800 rounded-md items-center snap-start scroll-mt-2",
                                    ParityNode::text("Thin", "text-xs text-zinc-400"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Scrollbar Gutter (`scrollbar-gutter-stable`, `scrollbar-gutter-both`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Gutter", "text-xs font-semibold text-zinc-400"),
                        ParityNode::col(
                            "w-full flex-1 gap-2 justify-center",
                            vec![
                                ParityNode::box_with(
                                    "w-full px-2.5 py-2 bg-zinc-800 border border-emerald-500/40 rounded-md overflow-hidden scrollbar-gutter-stable scrollbar-none",
                                    ParityNode::text("Stable", "text-xs font-medium text-emerald-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full px-2.5 py-2 bg-zinc-800 border border-amber-500/40 rounded-md overflow-hidden scrollbar-gutter-both scrollbar-none",
                                    ParityNode::text("Both", "text-xs font-medium text-amber-300"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Snap-Y Proximity + Scroll Padding/Margin (`snap-y snap-proximity scroll-auto scroll-py-2 -scroll-m-1`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Snap-Y", "text-xs font-semibold text-zinc-400"),
                        ParityNode::col(
                            "w-full flex-1 gap-2 p-1.5 bg-zinc-950 border border-zinc-800 rounded-lg overflow-hidden snap-y snap-proximity scroll-auto scroll-py-2 scroll-ps-2 scroll-pe-2",
                            vec![
                                ParityNode::box_with(
                                    "w-full px-2.5 py-1.5 bg-emerald-600 rounded-md snap-center snap-always -scroll-m-1",
                                    ParityNode::text("Center", "text-xs font-semibold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-full px-2.5 py-1.5 bg-zinc-800 rounded-md snap-align-none scroll-ms-2 scroll-me-2",
                                    ParityNode::text("None", "text-xs text-zinc-300"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 52: Section 13 Interactivity Cursor, Pointer Events, Touch Action & Will Change
/// (`#165 cursor`, `#167 pointer-events`, `#178 touch-action`, `#180 will-change`).
pub fn page_52_interactivity_cursor_pointer() -> ParityFixture {
    ParityFixture::standard(
        "page_52_interactivity_cursor_pointer",
        "Page 52: Interactivity Cursor, Pointer Events, Touch Action & Will Change",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2 bg-zinc-950 items-stretch",
            vec![
                // Q1: Cursor palette (`cursor-pointer`, `cursor-not-allowed`, `cursor-grab`, `cursor-zoom-in`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Cursors", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-sky-600 rounded-md items-center justify-center cursor-pointer",
                                    ParityNode::text("Pointer", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-rose-600 rounded-md items-center justify-center cursor-not-allowed",
                                    ParityNode::text("Deny", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-amber-500 rounded-md items-center justify-center cursor-grab",
                                    ParityNode::text("Grab", "text-xs font-bold text-zinc-950"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-emerald-600 rounded-md items-center justify-center cursor-zoom-in",
                                    ParityNode::text("Zoom", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: Layered `pointer-events-none` overlay + nested `pointer-events-auto` action pill
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Pointer", "text-xs font-semibold text-zinc-400"),
                        ParityNode::stack(
                            "relative w-full flex-1 bg-zinc-950 border border-zinc-800 rounded-lg overflow-hidden",
                            vec![
                                ParityNode::box_with(
                                    "w-full h-full p-2 items-start justify-start",
                                    ParityNode::empty_box("w-8 h-3 bg-zinc-800 rounded-sm"),
                                ),
                                ParityNode::box_with(
                                    "absolute inset-0 bg-indigo-500/25 pointer-events-none items-center justify-center",
                                    ParityNode::box_with(
                                        "px-3 py-1.5 bg-indigo-500 border border-indigo-300 rounded-lg pointer-events-auto cursor-pointer",
                                        ParityNode::text("Auto", "text-xs font-bold text-white"),
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Touch Action (`touch-none`, `touch-pan-x`, `touch-pan-y`, `touch-manipulation`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Touch", "text-xs font-semibold text-zinc-400"),
                        ParityNode::grid(
                            "w-full flex-1 grid-cols-2 grid-rows-2 gap-1.5 items-stretch",
                            vec![
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-zinc-800 border border-zinc-700 rounded-md items-center justify-center touch-none cursor-crosshair",
                                    ParityNode::text("None", "text-xs font-medium text-rose-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-zinc-800 border border-zinc-700 rounded-md items-center justify-center touch-pan-x cursor-ew-resize",
                                    ParityNode::text("X", "text-xs font-medium text-sky-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-zinc-800 border border-zinc-700 rounded-md items-center justify-center touch-pan-y cursor-ns-resize",
                                    ParityNode::text("Y", "text-xs font-medium text-emerald-300"),
                                ),
                                ParityNode::box_with(
                                    "w-full h-full px-2 py-1 bg-zinc-800 border border-zinc-700 rounded-md items-center justify-center touch-manipulation",
                                    ParityNode::text("Tap", "text-xs font-medium text-amber-300"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Will-Change (`will-change-transform`, `will-change-scroll`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Will Change", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full flex-1 gap-2 items-center justify-around",
                            vec![
                                ParityNode::box_with(
                                    "px-3 py-2 bg-violet-600 rounded-lg will-change-transform cursor-move",
                                    ParityNode::text("GPU", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "px-3 py-2 bg-cyan-600 rounded-lg will-change-scroll cursor-all-scroll",
                                    ParityNode::text("Scroll", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 53: Milestone 15 Cross-Section Kitchen-Sink Stress Scene combining all 15 Tailwind CSS v4
/// sections on one realistic dashboard card (Grid + Flex + Logical Sizing + Extended Typography +
/// Linear Gradient + Dashed Border + Outline + Outer & Inset Shadow + Opacity + Frosted-Glass
/// `backdrop-blur` + 2D Transform + Vector SVG Icon with `A/a` elliptical arc + `sr-only` +
/// Scrollbar/Cursor styling + Tailwind v4 `!` important & `/alpha` opacity modifiers).
pub fn page_53_kitchen_sink_stress() -> ParityFixture {
    let moon_arc_icon = SvgScene::new(24.0, 24.0)
        .line_cap(SvgLineCap::Round)
        .line_join(SvgLineJoin::Round)
        .path("M21 12.79A9 9 0 1111.21 3 7 7 0 0021 12.79z");

    ParityFixture::standard(
        "page_53_kitchen_sink_stress",
        "Page 53: Cross-Section Kitchen-Sink Stress (All 15 Sections Combined)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 bg-zinc-950",
            vec![ParityNode::col(
                "w-full h-full p-3 gap-2.5 bg-zinc-900! border border-zinc-800 rounded-2xl shadow-lg",
                vec![
                    // Header bar: Flex + Logical padding + Linear Gradient + Inset Shadow + Arc SVG + Tracking/Underline + sr-only + Outline + Cursor
                    ParityNode::row(
                        "w-full ps-3 pe-3 py-2 gap-2.5 items-center justify-between bg-linear-to-r from-indigo-600 via-sky-600 to-emerald-500 rounded-xl inset-shadow-sm cursor-pointer",
                        vec![
                            ParityNode::row(
                                "gap-2 items-center",
                                vec![
                                    ParityNode::svg(
                                        moon_arc_icon,
                                        "w-5 h-5 fill-amber-300 stroke-white stroke-1",
                                    ),
                                    ParityNode::text(
                                        "ISS Dashboard",
                                        "text-sm font-bold tracking-wide underline decoration-sky-200 text-white",
                                    ),
                                    ParityNode::text("Screen reader summary", "sr-only"),
                                ],
                            ),
                            ParityNode::box_with(
                                "px-2.5 py-0.5 bg-zinc-950/60 rounded-full outline-2 outline-offset-2 outline-white/70 cursor-pointer",
                                ParityNode::text("LIVE", "text-xs font-bold text-emerald-300"),
                            ),
                        ],
                    ),
                    // Main 2-column Grid combining Glass + 2D Transform + Line-Clamp (Left) and Dashed Border + Logical Sizing + Shadows + Opacity + Scrollbar (Right)
                    ParityNode::grid(
                        "w-full flex-1 grid-cols-2 gap-2.5 items-stretch",
                        vec![
                            // Left panel: Frosted-glass backdrop-blur over vibrant gradient + shapes + 2D transform + opacity + line-clamp-2
                            ParityNode::stack(
                                "w-full h-full isolate rounded-xl overflow-hidden bg-linear-to-br from-rose-500 via-amber-400 to-sky-500",
                                vec![
                                    ParityNode::empty_box(
                                        "absolute top-3 left-3 w-12 h-20 bg-indigo-700 rounded-lg",
                                    ),
                                    ParityNode::empty_box(
                                        "absolute bottom-3 right-4 w-16 h-16 bg-emerald-500 rounded-full",
                                    ),
                                    ParityNode::col(
                                        "absolute inset-0 p-2.5 gap-2 items-start justify-between bg-zinc-950/35 backdrop-blur-sm",
                                        vec![
                                            ParityNode::row(
                                                "w-full justify-between items-center",
                                                vec![
                                                    ParityNode::text(
                                                        "Glass",
                                                        "text-xs font-semibold text-zinc-200",
                                                    ),
                                                    ParityNode::box_with(
                                                        "w-7 h-7 bg-sky-500 rounded-md rotate-6 scale-105 opacity-90 items-center justify-center",
                                                        ParityNode::empty_box(
                                                            "w-3 h-3 bg-white/80 rounded-xs",
                                                        ),
                                                    ),
                                                ],
                                            ),
                                            ParityNode::text(
                                                "Frosted glass with arc SVG and logical sizing clamped cleanly here.",
                                                "w-28 text-xs leading-4 line-clamp-2 text-zinc-300",
                                            ),
                                        ],
                                    ),
                                ],
                            ),
                            // Right panel: Logical sizing + Dashed border + Scrollbar/Cursor styling + Outer/Inset Shadow + Opacity + Linear gradient pill
                            ParityNode::col(
                                "inline-full block-full p-2.5 gap-2 bg-zinc-950 border border-zinc-800 rounded-xl overflow-y-auto scrollbar-thin scrollbar-thumb-sky-500 scrollbar-track-zinc-800 cursor-pointer",
                                vec![
                                    ParityNode::text(
                                        "Matrix",
                                        "text-xs font-semibold tracking-wider text-sky-300",
                                    ),
                                    ParityNode::row(
                                        "w-full gap-1.5 items-stretch",
                                        vec![
                                            ParityNode::box_with(
                                                "flex-1 block-10 bg-emerald-600/80 rounded-lg inset-shadow-sm items-center justify-center",
                                                ParityNode::empty_box(
                                                    "w-4 h-4 bg-emerald-200/75 rounded-sm",
                                                ),
                                            ),
                                            ParityNode::box_with(
                                                "flex-1 block-10 bg-violet-600/80 rounded-lg shadow-md opacity-80 items-center justify-center",
                                                ParityNode::empty_box(
                                                    "w-4 h-4 bg-violet-200/75 rounded-full",
                                                ),
                                            ),
                                            ParityNode::box_with(
                                                "flex-1 block-10 bg-amber-500/85 rounded-lg items-center justify-center",
                                                ParityNode::empty_box(
                                                    "w-4 h-4 bg-zinc-950/70 rounded-sm",
                                                ),
                                            ),
                                        ],
                                    ),
                                    ParityNode::row(
                                        "w-full ps-2 pe-2 py-2 bg-zinc-900 border-2 border-dashed border-sky-500/70 rounded-lg justify-between items-center",
                                        vec![
                                            ParityNode::text(
                                                "184 / 184",
                                                "text-xs font-medium text-zinc-300",
                                            ),
                                            ParityNode::empty_box(
                                                "inline-12 block-4 bg-linear-to-r from-emerald-500 to-sky-500 rounded-full",
                                            ),
                                        ],
                                    ),
                                ],
                            ),
                        ],
                    ),
                ],
            )],
        ),
    )
}
