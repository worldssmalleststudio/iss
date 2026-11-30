//! Shared [`ParityNode`] AST, [`ParityFixture`] wrapper, Iced rendering, and deterministic test pattern.

//! 19 Tailwind CSS v4 documentation parity fixtures (Pages 1-19).
//!
//! Each fixture is expressed once via [`ParityNode`] using canonical Tailwind CSS v4 utility
//! classes and renders identically into BOTH:
//! - an Iced widget tree (`iss::box_tw`, `iss::row_tw`, `iss::col_tw`, `iss::flex_tw`, `iss::grid_tw`, `iss::columns_tw`, `iss::inline_box_tw`, `iss::stack_tw`, `iss::text_tw`, `iss::button_tw`)
//! - an HTML document using `iss_core::parse_classes(classes).unwrap().resolve(width, is_dark).to_inline_css()`

use std::cell::{Cell, RefCell};
use std::sync::OnceLock;

thread_local! {
    pub(super) static EXTRA_KEYFRAMES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    pub(super) static EXTRA_CSS_RULES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    pub(super) static NODE_CLASS_SEQ: Cell<usize> = const { Cell::new(0) };
}

use iced::widget::{button, checkbox, container, image as iced_image, text, text_input, Space};
use iced::{Element, Theme};
use iss::{
    box_tw, box_tw_state, button_tw, col_tw, col_tw_state, columns_tw, flex_tw, flow_tw, grid_tw,
    grid_tw_state, image_tw, inline_box_tw, interpolate_styles, list_item_tw, list_tw, row_tw,
    row_tw_state, stack_tw, svg_tw, table_caption_tw, table_cell_tw, table_header_cell_tw,
    table_row_tw, table_tw, table_with_caption_tw, text_tw, IssColor, IssContext, IssNodeState,
    SvgScene, TwExt,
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
    /// Box with deterministic simulated interactive/group/peer state (`box_tw_state`).
    StatefulBox {
        classes: &'static str,
        state: IssNodeState,
        child: Option<Box<ParityNode>>,
    },
    /// Horizontal flex row with deterministic state (`row_tw_state`).
    StatefulRow {
        classes: &'static str,
        state: IssNodeState,
        children: Vec<ParityNode>,
    },
    /// Vertical flex column with deterministic state (`col_tw_state`).
    StatefulCol {
        classes: &'static str,
        state: IssNodeState,
        children: Vec<ParityNode>,
    },
    /// 2D Grid with deterministic state (`grid_tw_state`).
    StatefulGrid {
        classes: &'static str,
        state: IssNodeState,
        children: Vec<ParityNode>,
    },
    /// Native `iced::widget::button(...).on_press(()).tw(...)` ergonomics node.
    NativeButton {
        classes: &'static str,
        child: Box<ParityNode>,
    },
    /// Native `iced::widget::text(...).tw(...)` ergonomics node.
    NativeText {
        content: &'static str,
        classes: &'static str,
    },
    /// Native `iced::widget::container(...).tw(...)` ergonomics node.
    NativeContainer {
        classes: &'static str,
        child: Box<ParityNode>,
    },
    /// Native `iced::widget::checkbox(...).on_toggle(...).tw(...)` ergonomics node.
    NativeCheckbox {
        label: &'static str,
        checked: bool,
        classes: &'static str,
    },
    /// Native `iced::widget::text_input(...).on_input(...).tw(...)` ergonomics node.
    NativeTextInput {
        placeholder: &'static str,
        value: &'static str,
        classes: &'static str,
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

    pub fn stateful_empty_box(classes: &'static str, state: IssNodeState) -> Self {
        Self::StatefulBox {
            classes,
            state,
            child: None,
        }
    }

    pub fn stateful_box(classes: &'static str, state: IssNodeState, child: ParityNode) -> Self {
        Self::StatefulBox {
            classes,
            state,
            child: Some(Box::new(child)),
        }
    }

    pub fn stateful_row(
        classes: &'static str,
        state: IssNodeState,
        children: Vec<ParityNode>,
    ) -> Self {
        Self::StatefulRow {
            classes,
            state,
            children,
        }
    }

    pub fn stateful_col(
        classes: &'static str,
        state: IssNodeState,
        children: Vec<ParityNode>,
    ) -> Self {
        Self::StatefulCol {
            classes,
            state,
            children,
        }
    }

    pub fn stateful_grid(
        classes: &'static str,
        state: IssNodeState,
        children: Vec<ParityNode>,
    ) -> Self {
        Self::StatefulGrid {
            classes,
            state,
            children,
        }
    }

    pub fn native_button(classes: &'static str, child: ParityNode) -> Self {
        Self::NativeButton {
            classes,
            child: Box::new(child),
        }
    }

    pub fn native_text(content: &'static str, classes: &'static str) -> Self {
        Self::NativeText { content, classes }
    }

    pub fn native_container(classes: &'static str, child: ParityNode) -> Self {
        Self::NativeContainer {
            classes,
            child: Box::new(child),
        }
    }

    pub fn native_checkbox(label: &'static str, checked: bool, classes: &'static str) -> Self {
        Self::NativeCheckbox {
            label,
            checked,
            classes,
        }
    }

    pub fn native_text_input(
        placeholder: &'static str,
        value: &'static str,
        classes: &'static str,
    ) -> Self {
        Self::NativeTextInput {
            placeholder,
            value,
            classes,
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
                let is_empty = child.is_none();
                let inner: ParityElement = match child {
                    Some(c) => c.to_iced_with(viewport_width, is_dark),
                    None => Space::new(0, 0).into(),
                };
                if is_empty && style.has_selector_features() {
                    box_tw_state(inner, style, IssNodeState::new().empty())
                } else {
                    box_tw(inner, style)
                }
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
            Self::StatefulBox {
                classes,
                state,
                child,
            } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let eff_state = if child.is_none() {
                    state.empty()
                } else {
                    *state
                };
                let inner: ParityElement = match child {
                    Some(c) => c.to_iced_with(viewport_width, is_dark),
                    None => Space::new(0, 0).into(),
                };
                box_tw_state(inner, style, eff_state)
            }
            Self::StatefulRow {
                classes,
                state,
                children,
            } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let elems: Vec<ParityElement> = children
                    .iter()
                    .map(|c| c.to_iced_with(viewport_width, is_dark))
                    .collect();
                row_tw_state(elems, style, *state)
            }
            Self::StatefulCol {
                classes,
                state,
                children,
            } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let elems: Vec<ParityElement> = children
                    .iter()
                    .map(|c| c.to_iced_with(viewport_width, is_dark))
                    .collect();
                col_tw_state(elems, style, *state)
            }
            Self::StatefulGrid {
                classes,
                state,
                children,
            } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                let elems: Vec<ParityElement> = children
                    .iter()
                    .map(|c| c.to_iced_with(viewport_width, is_dark))
                    .collect();
                grid_tw_state(elems, style, *state)
            }
            Self::NativeButton { classes, child } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                button(child.to_iced_with(viewport_width, is_dark))
                    .on_press(())
                    .tw(style)
            }
            Self::NativeText { content, classes } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                text(*content).tw(style)
            }
            Self::NativeContainer { classes, child } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                container(child.to_iced_with(viewport_width, is_dark)).tw(style)
            }
            Self::NativeCheckbox {
                label,
                checked,
                classes,
            } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                checkbox(*label, *checked).on_toggle(|_| ()).tw(style)
            }
            Self::NativeTextInput {
                placeholder,
                value,
                classes,
            } => {
                let style = iss_core::parse_classes(classes)
                    .expect("valid fixture classes")
                    .resolve(viewport_width, is_dark);
                text_input(placeholder, value).on_input(|_| ()).tw(style)
            }
        }
    }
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
