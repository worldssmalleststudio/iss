//! Continuous MDN CSS -> ISS v0.4 Visual Parity Fuzzer scenes and dual-backend runner helpers.
//!
//! Each [`FuzzScene`] pairs a real MDN CSS Reference property page with a creative, non-trivial
//! mini-UI scene authored once in canonical Tailwind CSS v4 classes. The fuzzer compiles the
//! exact unmodified classes through official `tailwindcss@4.x` for headless Chromium, checks
//! `iss_core::parse_classes` token-by-token to record exact parse rejections, and renders the
//! valid ISS subset on BOTH `iced_wgpu` and `iced_tiny_skia` for honest visual diff reporting.

use std::sync::Arc;

use iced::widget::{checkbox, image as iced_image, radio, slider, text_input, Space};
use iced::{Element, Font, Theme};
use iss::{
    box_tw, col_tw, columns_tw, dir_ltr, dir_rtl, flex_tw, flow_tw, grid_tw, image_tw,
    inline_box_tw, interpolate_styles, list_item_tw, list_tw, row_tw, stack_tw, table_caption_tw,
    table_cell_tw, table_header_cell_tw, table_row_tw, table_tw, table_with_caption_tw, text_tw,
    theme_provider, IssColor, IssDirection, IssNodeState, IssTheme, IssViewport, TwExt,
};

use crate::fixtures::{
    studio_pattern_handle, test_pattern_handle, ParityElement, ParityNode, ParityTableCell,
    ParityTableRow, ParityWgpuElement,
};
use crate::harness::RgbaImage;

/// Default fuzzer viewport (`520x360` at `1x`).
pub const FUZZ_WIDTH: u32 = 520;
pub const FUZZ_HEIGHT: u32 = 360;

/// Pass threshold for visual parity (`>= 97.0%` within `+/-16` per RGB channel and `MAE <= 6.0`).
pub const PASS_MIN_TOL16_PCT: f64 = 97.0;
pub const PASS_MAX_MAE: f64 = 6.0;

/// Declarative mini-UI node tree lowered to both real Tailwind v4 HTML and ISS Iced widgets.
#[derive(Clone)]
pub enum FuzzNode {
    Box {
        classes: &'static str,
        child: Option<Box<FuzzNode>>,
    },
    Row {
        classes: &'static str,
        children: Vec<FuzzNode>,
    },
    Col {
        classes: &'static str,
        children: Vec<FuzzNode>,
    },
    Flex {
        classes: &'static str,
        children: Vec<FuzzNode>,
    },
    Grid {
        classes: &'static str,
        children: Vec<FuzzNode>,
    },
    Stack {
        classes: &'static str,
        children: Vec<FuzzNode>,
    },
    Columns {
        classes: &'static str,
        children: Vec<FuzzNode>,
    },
    Flow {
        classes: &'static str,
        children: Vec<FuzzNode>,
    },
    Table {
        classes: &'static str,
        caption: Option<(&'static str, Box<FuzzNode>)>,
        rows: Vec<FuzzTableRow>,
    },
    DirScope {
        dir: IssDirection,
        child: Box<FuzzNode>,
    },
    List {
        classes: &'static str,
        children: Vec<FuzzNode>,
    },
    ListItem {
        content: &'static str,
        classes: &'static str,
    },
    InlineBox {
        content: &'static str,
        classes: &'static str,
    },
    Text {
        content: &'static str,
        classes: &'static str,
    },
    TestImage {
        classes: &'static str,
    },
    StudioImage {
        classes: &'static str,
    },
    NativeCheckbox {
        label: &'static str,
        checked: bool,
        classes: &'static str,
    },
    NativeRadio {
        label: &'static str,
        selected: bool,
        classes: &'static str,
    },
    NativeSlider {
        value: u32,
        min: u32,
        max: u32,
        classes: &'static str,
    },
    NativeTextInput {
        placeholder: &'static str,
        value: &'static str,
        classes: &'static str,
    },
    ThemeTokens {
        theme: Arc<IssTheme>,
        child: Box<FuzzNode>,
    },
    TransitionBox {
        from_classes: &'static str,
        to_classes: &'static str,
        elapsed_ms: f32,
        child: Option<Box<FuzzNode>>,
    },
    TransitionRow {
        from_classes: &'static str,
        to_classes: &'static str,
        elapsed_ms: f32,
        children: Vec<FuzzNode>,
    },
    TransitionText {
        content: &'static str,
        from_classes: &'static str,
        to_classes: &'static str,
        elapsed_ms: f32,
    },
}

#[derive(Clone)]
pub struct FuzzTableCell {
    pub classes: &'static str,
    pub is_header: bool,
    pub child: FuzzNode,
}

#[derive(Clone)]
pub struct FuzzTableRow {
    pub classes: &'static str,
    pub cells: Vec<FuzzTableCell>,
}

impl FuzzTableCell {
    pub fn td(classes: &'static str, child: FuzzNode) -> Self {
        Self {
            classes,
            is_header: false,
            child,
        }
    }

    pub fn th(classes: &'static str, child: FuzzNode) -> Self {
        Self {
            classes,
            is_header: true,
            child,
        }
    }
}

impl FuzzTableRow {
    pub fn new(classes: &'static str, cells: Vec<FuzzTableCell>) -> Self {
        Self { classes, cells }
    }
}

impl FuzzNode {
    pub fn empty_box(classes: &'static str) -> Self {
        Self::Box {
            classes,
            child: None,
        }
    }

    pub fn box_with(classes: &'static str, child: FuzzNode) -> Self {
        Self::Box {
            classes,
            child: Some(Box::new(child)),
        }
    }

    pub fn row(classes: &'static str, children: Vec<FuzzNode>) -> Self {
        Self::Row { classes, children }
    }

    pub fn col(classes: &'static str, children: Vec<FuzzNode>) -> Self {
        Self::Col { classes, children }
    }

    pub fn flex(classes: &'static str, children: Vec<FuzzNode>) -> Self {
        Self::Flex { classes, children }
    }

    pub fn grid(classes: &'static str, children: Vec<FuzzNode>) -> Self {
        Self::Grid { classes, children }
    }

    pub fn stack(classes: &'static str, children: Vec<FuzzNode>) -> Self {
        Self::Stack { classes, children }
    }

    pub fn columns(classes: &'static str, children: Vec<FuzzNode>) -> Self {
        Self::Columns { classes, children }
    }

    pub fn flow(classes: &'static str, children: Vec<FuzzNode>) -> Self {
        Self::Flow { classes, children }
    }

    pub fn table(
        classes: &'static str,
        caption: Option<(&'static str, FuzzNode)>,
        rows: Vec<FuzzTableRow>,
    ) -> Self {
        Self::Table {
            classes,
            caption: caption.map(|(c, n)| (c, Box::new(n))),
            rows,
        }
    }

    pub fn dir_scope(dir: IssDirection, child: FuzzNode) -> Self {
        Self::DirScope {
            dir,
            child: Box::new(child),
        }
    }

    pub fn list(classes: &'static str, children: Vec<FuzzNode>) -> Self {
        Self::List { classes, children }
    }

    pub fn list_item(content: &'static str, classes: &'static str) -> Self {
        Self::ListItem { content, classes }
    }

    pub fn inline_box(content: &'static str, classes: &'static str) -> Self {
        Self::InlineBox { content, classes }
    }

    pub fn text(content: &'static str, classes: &'static str) -> Self {
        Self::Text { content, classes }
    }

    pub fn test_image(classes: &'static str) -> Self {
        Self::TestImage { classes }
    }

    pub fn studio_image(classes: &'static str) -> Self {
        Self::StudioImage { classes }
    }

    pub fn native_checkbox(label: &'static str, checked: bool, classes: &'static str) -> Self {
        Self::NativeCheckbox {
            label,
            checked,
            classes,
        }
    }

    pub fn native_radio(label: &'static str, selected: bool, classes: &'static str) -> Self {
        Self::NativeRadio {
            label,
            selected,
            classes,
        }
    }

    pub fn native_slider(value: u32, min: u32, max: u32, classes: &'static str) -> Self {
        Self::NativeSlider {
            value,
            min,
            max,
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

    pub fn theme_tokens(theme: Arc<IssTheme>, child: FuzzNode) -> Self {
        Self::ThemeTokens {
            theme,
            child: Box::new(child),
        }
    }

    pub fn transition_box(
        from_classes: &'static str,
        to_classes: &'static str,
        elapsed_ms: f32,
        child: Option<FuzzNode>,
    ) -> Self {
        Self::TransitionBox {
            from_classes,
            to_classes,
            elapsed_ms,
            child: child.map(Box::new),
        }
    }

    pub fn transition_row(
        from_classes: &'static str,
        to_classes: &'static str,
        elapsed_ms: f32,
        children: Vec<FuzzNode>,
    ) -> Self {
        Self::TransitionRow {
            from_classes,
            to_classes,
            elapsed_ms,
            children,
        }
    }

    pub fn transition_text(
        content: &'static str,
        from_classes: &'static str,
        to_classes: &'static str,
        elapsed_ms: f32,
    ) -> Self {
        Self::TransitionText {
            content,
            from_classes,
            to_classes,
            elapsed_ms,
        }
    }

    /// Lowers untouched Tailwind CSS v4 class strings into a [`ParityNode`] for Chromium HTML.
    pub fn to_parity_node(&self) -> ParityNode {
        match self {
            Self::Box { classes, child } => match child {
                Some(c) => ParityNode::box_with(classes, c.to_parity_node()),
                None => ParityNode::empty_box(classes),
            },
            Self::Row { classes, children } => ParityNode::row(
                classes,
                children.iter().map(Self::to_parity_node).collect(),
            ),
            Self::Col { classes, children } => ParityNode::col(
                classes,
                children.iter().map(Self::to_parity_node).collect(),
            ),
            Self::Flex { classes, children } => ParityNode::flex(
                classes,
                children.iter().map(Self::to_parity_node).collect(),
            ),
            Self::Grid { classes, children } => ParityNode::grid(
                classes,
                children.iter().map(Self::to_parity_node).collect(),
            ),
            Self::Stack { classes, children } => ParityNode::stack(
                classes,
                children.iter().map(Self::to_parity_node).collect(),
            ),
            Self::Columns { classes, children } => ParityNode::columns(
                classes,
                children.iter().map(Self::to_parity_node).collect(),
            ),
            Self::Flow { classes, children } => ParityNode::flow(
                classes,
                children.iter().map(Self::to_parity_node).collect(),
            ),
            Self::Table {
                classes,
                caption,
                rows,
            } => ParityNode::table(
                classes,
                caption.as_ref().map(|(c, n)| (*c, n.to_parity_node())),
                rows.iter()
                    .map(|r| ParityTableRow {
                        classes: r.classes,
                        cells: r
                            .cells
                            .iter()
                            .map(|c| ParityTableCell {
                                classes: c.classes,
                                is_header: c.is_header,
                                child: c.child.to_parity_node(),
                            })
                            .collect(),
                    })
                    .collect(),
            ),
            Self::DirScope { dir, child } => ParityNode::DirScope {
                dir: *dir,
                child: Box::new(child.to_parity_node()),
            },
            Self::List { classes, children } => ParityNode::List {
                classes,
                children: children.iter().map(Self::to_parity_node).collect(),
            },
            Self::ListItem { content, classes } => ParityNode::ListItem { content, classes },
            Self::InlineBox { content, classes } => ParityNode::inline_box(content, classes),
            Self::Text { content, classes } => ParityNode::text(content, classes),
            Self::TestImage { classes } => ParityNode::test_image(classes),
            Self::StudioImage { classes } => ParityNode::fuzz_studio_image(classes),
            Self::NativeCheckbox {
                label,
                checked,
                classes,
            } => ParityNode::native_checkbox(label, *checked, classes),
            Self::NativeRadio {
                label,
                selected,
                classes,
            } => ParityNode::native_radio(label, *selected, classes),
            Self::NativeSlider {
                value,
                min,
                max,
                classes,
            } => ParityNode::native_slider(*value, *min, *max, classes),
            Self::NativeTextInput {
                placeholder,
                value,
                classes,
            } => ParityNode::native_text_input(placeholder, value, classes),
            Self::ThemeTokens { theme, child } => ParityNode::ThemeTokens {
                theme: Arc::clone(theme),
                child: Box::new(child.to_parity_node()),
            },
            Self::TransitionBox {
                from_classes,
                to_classes,
                elapsed_ms,
                child,
            } => ParityNode::transition_box(
                from_classes,
                to_classes,
                *elapsed_ms,
                child.as_deref().map(Self::to_parity_node),
            ),
            Self::TransitionRow {
                from_classes,
                to_classes,
                elapsed_ms,
                children,
            } => ParityNode::transition_row(
                from_classes,
                to_classes,
                *elapsed_ms,
                children.iter().map(Self::to_parity_node).collect(),
            ),
            Self::TransitionText {
                content,
                from_classes,
                to_classes,
                elapsed_ms,
            } => ParityNode::transition_text(content, from_classes, to_classes, *elapsed_ms),
        }
    }

    /// Validates every token in this tree against `iss_core::parse_classes` and appends any
    /// rejected `(token, error_message)` pairs.
    pub fn collect_parse_errors(&self, out: &mut Vec<(String, String)>) {
        let check = |classes: &str, out: &mut Vec<(String, String)>| {
            let mut found_token_err = false;
            for tok in classes.split_whitespace() {
                if let Err(err) = iss_core::parse_classes(tok) {
                    found_token_err = true;
                    let msg = err.to_string();
                    if !out.iter().any(|(t, _)| t == tok) {
                        out.push((tok.to_owned(), msg));
                    }
                }
            }
            if !found_token_err
                && let Err(err) = iss_core::parse_classes(classes) {
                    let msg = err.to_string();
                    if !out.iter().any(|(t, _)| t == classes) {
                        out.push((classes.to_owned(), msg));
                    }
                }
        };
        match self {
            Self::Box { classes, child } => {
                check(classes, out);
                if let Some(c) = child {
                    c.collect_parse_errors(out);
                }
            }
            Self::Row { classes, children }
            | Self::Col { classes, children }
            | Self::Flex { classes, children }
            | Self::Grid { classes, children }
            | Self::Stack { classes, children }
            | Self::Columns { classes, children }
            | Self::Flow { classes, children }
            | Self::List { classes, children } => {
                check(classes, out);
                for c in children {
                    c.collect_parse_errors(out);
                }
            }
            Self::Table {
                classes,
                caption,
                rows,
            } => {
                check(classes, out);
                if let Some((cap_cls, cap_node)) = caption {
                    check(cap_cls, out);
                    cap_node.collect_parse_errors(out);
                }
                for r in rows {
                    check(r.classes, out);
                    for cell in &r.cells {
                        check(cell.classes, out);
                        cell.child.collect_parse_errors(out);
                    }
                }
            }
            Self::DirScope { child, .. } | Self::ThemeTokens { child, .. } => {
                child.collect_parse_errors(out);
            }
            Self::TransitionBox {
                from_classes,
                to_classes,
                child,
                ..
            } => {
                check(from_classes, out);
                check(to_classes, out);
                if let Some(c) = child {
                    c.collect_parse_errors(out);
                }
            }
            Self::TransitionRow {
                from_classes,
                to_classes,
                children,
                ..
            } => {
                check(from_classes, out);
                check(to_classes, out);
                for c in children {
                    c.collect_parse_errors(out);
                }
            }
            Self::TransitionText {
                from_classes,
                to_classes,
                ..
            } => {
                check(from_classes, out);
                check(to_classes, out);
            }
            Self::InlineBox { classes, .. }
            | Self::Text { classes, .. }
            | Self::ListItem { classes, .. }
            | Self::TestImage { classes }
            | Self::StudioImage { classes }
            | Self::NativeCheckbox { classes, .. }
            | Self::NativeRadio { classes, .. }
            | Self::NativeSlider { classes, .. }
            | Self::NativeTextInput { classes, .. } => {
                check(classes, out);
            }
        }
    }

    /// Builds a `tiny-skia` Iced widget tree, gracefully skipping only tokens that failed
    /// `iss_core::parse_classes` so visual diffs stay honest even on unsupported CSS features.
    pub fn to_iced_skia(&self, width: f32, is_dark: bool) -> ParityElement {
        self.to_iced_lenient::<iced_tiny_skia::Renderer>(
            &IssViewport::with_size(width, FUZZ_HEIGHT as f32).with_theme_flag(is_dark),
        )
    }

    /// Builds a headless `wgpu` Iced widget tree with the same lenient token filtering.
    pub fn to_iced_wgpu(&self, width: f32, is_dark: bool) -> ParityWgpuElement {
        self.to_iced_lenient::<iss::__testing::WgpuRenderer>(
            &IssViewport::with_size(width, FUZZ_HEIGHT as f32).with_theme_flag(is_dark),
        )
    }

    fn to_iced_lenient<R>(&self, vp: &IssViewport) -> Element<'static, (), Theme, R>
    where
        R: iced::advanced::text::Renderer<Font = Font>
            + iced::advanced::image::Renderer<Handle = iced_image::Handle>
            + iced::advanced::svg::Renderer
            + 'static,
    {
        let resolve_lenient = |classes: &str| {
            let valid: Vec<&str> = classes
                .split_whitespace()
                .filter(|tok| iss_core::parse_classes(tok).is_ok())
                .collect();
            let joined = valid.join(" ");
            let parsed = iss_core::parse_classes(&joined)
                .expect("filtered valid tokens must parse cleanly");
            parsed.resolve_viewport(&vp.to_resolve_ctx())
        };

        match self {
            Self::Box { classes, child } => {
                let style = resolve_lenient(classes);
                let inner: Element<'static, (), Theme, R> = match child {
                    Some(c) => c.to_iced_lenient::<R>(vp),
                    None => Space::new().into(),
                };
                box_tw(inner, style)
            }
            Self::Row { classes, children } => {
                let style = resolve_lenient(classes);
                let elems: Vec<Element<'static, (), Theme, R>> =
                    children.iter().map(|c| c.to_iced_lenient::<R>(vp)).collect();
                row_tw(elems, style)
            }
            Self::Col { classes, children } => {
                let style = resolve_lenient(classes);
                let elems: Vec<Element<'static, (), Theme, R>> =
                    children.iter().map(|c| c.to_iced_lenient::<R>(vp)).collect();
                col_tw(elems, style)
            }
            Self::Flex { classes, children } => {
                let style = resolve_lenient(classes);
                let elems: Vec<Element<'static, (), Theme, R>> =
                    children.iter().map(|c| c.to_iced_lenient::<R>(vp)).collect();
                flex_tw(elems, style)
            }
            Self::Grid { classes, children } => {
                let style = resolve_lenient(classes);
                let elems: Vec<Element<'static, (), Theme, R>> =
                    children.iter().map(|c| c.to_iced_lenient::<R>(vp)).collect();
                grid_tw(elems, style)
            }
            Self::Stack { classes, children } => {
                let style = resolve_lenient(classes);
                let elems: Vec<Element<'static, (), Theme, R>> =
                    children.iter().map(|c| c.to_iced_lenient::<R>(vp)).collect();
                stack_tw(elems, style)
            }
            Self::Columns { classes, children } => {
                let style = resolve_lenient(classes);
                let elems: Vec<Element<'static, (), Theme, R>> =
                    children.iter().map(|c| c.to_iced_lenient::<R>(vp)).collect();
                columns_tw(elems, style)
            }
            Self::Flow { classes, children } => {
                let style = resolve_lenient(classes);
                let elems: Vec<Element<'static, (), Theme, R>> =
                    children.iter().map(|c| c.to_iced_lenient::<R>(vp)).collect();
                flow_tw(elems, style)
            }
            Self::Table {
                classes,
                caption,
                rows,
            } => {
                let style = resolve_lenient(classes);
                let iced_rows = rows.iter().map(|r| {
                    let rstyle = resolve_lenient(r.classes);
                    let cells = r.cells.iter().map(|c| {
                        let cstyle = resolve_lenient(c.classes);
                        let elem = c.child.to_iced_lenient::<R>(vp);
                        if c.is_header {
                            table_header_cell_tw(elem, cstyle)
                        } else {
                            table_cell_tw(elem, cstyle)
                        }
                    });
                    table_row_tw(cells, rstyle)
                });
                if let Some((cap_cls, cap_node)) = caption {
                    let cap_style = resolve_lenient(cap_cls);
                    let cap = table_caption_tw(cap_node.to_iced_lenient::<R>(vp), cap_style);
                    table_with_caption_tw(cap, iced_rows, style)
                } else {
                    table_tw(iced_rows, style)
                }
            }
            Self::DirScope { dir, child } => {
                let inner = child.to_iced_lenient::<R>(vp);
                if dir.is_rtl() {
                    dir_rtl(inner)
                } else {
                    dir_ltr(inner)
                }
            }
            Self::List { classes, children } => {
                let style = resolve_lenient(classes);
                let elems: Vec<Element<'static, (), Theme, R>> =
                    children.iter().map(|c| c.to_iced_lenient::<R>(vp)).collect();
                list_tw(elems, style)
            }
            Self::ListItem { content, classes } => {
                let style = resolve_lenient(classes);
                list_item_tw(*content, style)
            }
            Self::InlineBox { content, classes } => {
                let style = resolve_lenient(classes);
                inline_box_tw(content, style)
            }
            Self::Text { content, classes } => {
                let style = resolve_lenient(classes);
                text_tw(*content, style).into()
            }
            Self::TestImage { classes } => {
                let style = resolve_lenient(classes);
                image_tw(test_pattern_handle(), style)
            }
            Self::StudioImage { classes } => {
                let style = resolve_lenient(classes);
                image_tw(studio_pattern_handle(), style)
            }
            Self::NativeCheckbox {
                label,
                checked,
                classes,
            } => {
                let style = resolve_lenient(classes);
                checkbox(*checked).label(*label).on_toggle(|_| ()).tw(style)
            }
            Self::NativeRadio {
                label,
                selected,
                classes,
            } => {
                let style = resolve_lenient(classes);
                radio(*label, true, selected.then_some(true), |_| ()).tw(style)
            }
            Self::NativeSlider {
                value,
                min,
                max,
                classes,
            } => {
                let style = resolve_lenient(classes);
                slider(*min..=*max, *value, |_| ()).tw(style)
            }
            Self::NativeTextInput {
                placeholder,
                value,
                classes,
            } => {
                let style = resolve_lenient(classes);
                if value.is_empty()
                    && style
                        .as_style_ref()
                        .has_pseudo_element(iss::PseudoElement::Placeholder)
                {
                    text_input(placeholder, value)
                        .on_input(|_| ())
                        .tw_state(style, IssNodeState::new().placeholder_shown())
                } else {
                    text_input(placeholder, value).on_input(|_| ()).tw(style)
                }
            }
            Self::ThemeTokens { theme, child } => {
                theme_provider(Arc::clone(theme), child.to_iced_lenient::<R>(vp))
            }
            Self::TransitionBox {
                from_classes,
                to_classes,
                elapsed_ms,
                child,
            } => {
                let from_s = resolve_lenient(from_classes);
                let to_s = resolve_lenient(to_classes);
                let style = interpolate_styles(from_s, to_s, *elapsed_ms);
                let inner: Element<'static, (), Theme, R> = match child {
                    Some(c) => c.to_iced_lenient::<R>(vp),
                    None => Space::new().into(),
                };
                box_tw(inner, style)
            }
            Self::TransitionRow {
                from_classes,
                to_classes,
                elapsed_ms,
                children,
            } => {
                let from_s = resolve_lenient(from_classes);
                let to_s = resolve_lenient(to_classes);
                let style = interpolate_styles(from_s, to_s, *elapsed_ms);
                let elems: Vec<Element<'static, (), Theme, R>> =
                    children.iter().map(|c| c.to_iced_lenient::<R>(vp)).collect();
                row_tw(elems, style)
            }
            Self::TransitionText {
                content,
                from_classes,
                to_classes,
                elapsed_ms,
            } => {
                let from_s = resolve_lenient(from_classes);
                let to_s = resolve_lenient(to_classes);
                let style = interpolate_styles(from_s, to_s, *elapsed_ms);
                text_tw(*content, style).into()
            }
        }
    }
}

/// Complete MDN CSS parity fuzz case.
#[derive(Clone)]
pub struct FuzzScene {
    pub id: &'static str,
    pub wave: u32,
    pub mdn_property: &'static str,
    pub mdn_url: &'static str,
    pub title: &'static str,
    pub tested_classes: &'static str,
    pub width: u32,
    pub height: u32,
    pub is_dark: bool,
    pub root: FuzzNode,
}

/// Pixel comparison summary for one renderer backend.
#[derive(Debug, Clone, Copy)]
pub struct DiffStats {
    pub tol16_pct: f64,
    pub tol8_pct: f64,
    pub exact_pct: f64,
    pub mae_rgb: f64,
    pub max_diff: u8,
}

/// Computes exact per-channel RGB parity metrics between Chromium and ISS RGBA8 images.
pub fn compute_diff_stats(html: &RgbaImage, iss: &RgbaImage) -> DiffStats {
    assert_eq!(html.width, iss.width, "width mismatch");
    assert_eq!(html.height, iss.height, "height mismatch");

    let total = (html.width * html.height) as usize;
    let mut exact = 0usize;
    let mut tol8 = 0usize;
    let mut tol16 = 0usize;
    let mut err_sum = 0u64;
    let mut max_diff = 0u8;

    for i in 0..total {
        let base = i * 4;
        let dr = html.data[base].abs_diff(iss.data[base]);
        let dg = html.data[base + 1].abs_diff(iss.data[base + 1]);
        let db = html.data[base + 2].abs_diff(iss.data[base + 2]);
        let da = html.data[base + 3].abs_diff(iss.data[base + 3]);
        let px_max = dr.max(dg).max(db).max(da);
        err_sum += u64::from(dr) + u64::from(dg) + u64::from(db);
        if px_max > max_diff {
            max_diff = px_max;
        }
        if px_max == 0 {
            exact += 1;
        }
        if px_max <= 8 {
            tol8 += 1;
        }
        if px_max <= 16 {
            tol16 += 1;
        }
    }

    let tf = total as f64;
    DiffStats {
        tol16_pct: (tol16 as f64 / tf) * 100.0,
        tol8_pct: (tol8 as f64 / tf) * 100.0,
        exact_pct: (exact as f64 / tf) * 100.0,
        mae_rgb: err_sum as f64 / (tf * 3.0),
        max_diff,
    }
}

/// Returns all registered MDN fuzzer scenes across waves.
pub fn all_scenes() -> Vec<FuzzScene> {
    let mut out = Vec::new();
    out.extend(wave_1_scenes());
    out.extend(wave_2_scenes());
    out.extend(wave_3_scenes());
    out.extend(wave_4_scenes());
    out.extend(wave_5_scenes());
    out.extend(wave_6_scenes());
    out.extend(wave_7_scenes());
    out.extend(wave_8_scenes());
    out.extend(wave_9_scenes());
    out.extend(wave_10_scenes());
    out.extend(wave_11_scenes());
    out.extend(wave_12_scenes());
    out.extend(wave_13_scenes());
    out.extend(wave_14_scenes());
    out.extend(wave_15_scenes());
    out.extend(wave_16_scenes());
    out
}

/// Wave 1 scenes: `clip-path`, `backdrop-filter`, and `background-image`.
pub fn wave_1_scenes() -> Vec<FuzzScene> {
    vec![
        scene_001_clip_path(),
        scene_002_backdrop_filter(),
        scene_003_background_image(),
    ]
}

/// Wave 2 scenes: `mask-image`, `mix-blend-mode`, and `transform`.
pub fn wave_2_scenes() -> Vec<FuzzScene> {
    vec![
        scene_004_mask_image(),
        scene_005_mix_blend_mode(),
        scene_006_transform(),
    ]
}

/// Wave 3 scenes: `box-shadow`, `filter`, and `border-radius`.
pub fn wave_3_scenes() -> Vec<FuzzScene> {
    vec![
        scene_007_box_shadow(),
        scene_008_filter(),
        scene_009_border_radius(),
    ]
}

/// Wave 4 scenes: `border-image`, `outline`, and `position`.
pub fn wave_4_scenes() -> Vec<FuzzScene> {
    vec![
        scene_010_border_image(),
        scene_011_outline(),
        scene_012_position(),
    ]
}

/// Wave 5 scenes: `grid-template-columns`, `flex-wrap`, and `aspect-ratio`.
pub fn wave_5_scenes() -> Vec<FuzzScene> {
    vec![
        scene_013_grid_template_columns(),
        scene_014_flex_wrap(),
        scene_015_aspect_ratio(),
    ]
}

/// Wave 6 scenes: `background-clip`, `background-blend-mode`, and `text-shadow`.
pub fn wave_6_scenes() -> Vec<FuzzScene> {
    vec![
        scene_016_background_clip(),
        scene_017_background_blend_mode(),
        scene_018_text_shadow(),
    ]
}

/// Wave 7 scenes: `text-decoration`, `line-clamp`, and `letter-spacing`.
pub fn wave_7_scenes() -> Vec<FuzzScene> {
    vec![
        scene_019_text_decoration(),
        scene_020_line_clamp(),
        scene_021_letter_spacing(),
    ]
}

/// Wave 8 scenes: `overflow`, `opacity`, and `perspective`.
pub fn wave_8_scenes() -> Vec<FuzzScene> {
    vec![
        scene_022_overflow(),
        scene_023_opacity(),
        scene_024_perspective(),
    ]
}

/// Wave 9 scenes: polished real-world light and dark UI parity scenes (`025`, `026`, `027`).
pub fn wave_9_scenes() -> Vec<FuzzScene> {
    vec![
        scene_025_archival_paper_pricing_plan(),
        scene_026_matte_obsidian_audio_mixer(),
        scene_027_editorial_activity_feed(),
    ]
}

/// Wave 10 scenes: `box-decoration-break`, `columns`, and `place-items`.
pub fn wave_10_scenes() -> Vec<FuzzScene> {
    vec![
        scene_028_box_decoration_break(),
        scene_029_columns(),
        scene_030_place_items(),
    ]
}

/// Wave 11 (MDN Wave 9 port) scenes: `content`, `box-sizing`, and `object-fit`.
pub fn wave_11_scenes() -> Vec<FuzzScene> {
    vec![
        scene_031_content(),
        scene_032_box_sizing(),
        scene_033_object_fit(),
    ]
}

/// Wave 12 (Arch Pass A port) scenes: `border-style`, `background-size`, `isolation`, and `mask-composite`.
pub fn wave_12_scenes() -> Vec<FuzzScene> {
    vec![
        scene_034_border_style(),
        scene_035_background_size(),
        scene_036_isolation(),
        scene_037_mask_composite(),
    ]
}

/// Wave 13 (Arch Pass B port) scenes: `accent-color`, `container-type`, and `calc()` / `clamp()`.
pub fn wave_13_scenes() -> Vec<FuzzScene> {
    vec![
        scene_038_accent_color(),
        scene_039_container_type(),
        scene_040_calc_clamp(),
    ]
}

/// Wave 14 (Arch Pass C port) scenes: `float`, `border-collapse`, `writing-mode`,
/// `list-style-type`, and `text-wrap`.
pub fn wave_14_scenes() -> Vec<FuzzScene> {
    vec![
        scene_041_float(),
        scene_042_border_collapse(),
        scene_043_writing_mode(),
        scene_044_list_style_type(),
        scene_045_text_wrap(),
    ]
}

/// Wave 15 scenes: `background-position`, `grid-auto-flow`, and `transition-property`.
pub fn wave_15_scenes() -> Vec<FuzzScene> {
    vec![
        scene_046_background_position(),
        scene_047_grid_auto_flow(),
        scene_048_transition_property(),
    ]
}

/// Wave 16 scenes: `color-mix()` / CSS Color 4, `vertical-align` (+ `text-indent`,
/// `::first-letter`, `::first-line`), and `scroll-snap-type` (+ `scroll-padding`, `scroll-margin`).
pub fn wave_16_scenes() -> Vec<FuzzScene> {
    vec![
        scene_049_color_mix(),
        scene_050_vertical_align(),
        scene_051_scroll_snap_type(),
    ]
}

/// Wave 1 / Scene 001: MDN `clip-path` (`polygon(...)` and `circle(...)` basic shapes).
fn scene_001_clip_path() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-5",
        FuzzNode::stack(
            "relative w-full h-full rounded-2xl bg-stone-900 border border-stone-700 overflow-hidden shadow-2xl",
            vec![
                // Right-side telemetry metrics exposed by the diagonal clip-path on the hero slab
                FuzzNode::col(
                    "absolute right-5 top-6 w-[176px] gap-4",
                    vec![
                        FuzzNode::col(
                            "border-l-2 border-amber-500 pl-3 gap-0.5",
                            vec![
                                FuzzNode::text(
                                    "ALTITUDE",
                                    "text-[10px] font-semibold tracking-widest text-stone-400",
                                ),
                                FuzzNode::text(
                                    "4,280 M",
                                    "text-lg font-bold text-stone-100",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "border-l-2 border-orange-500 pl-3 gap-0.5",
                            vec![
                                FuzzNode::text(
                                    "WIND VECTOR",
                                    "text-[10px] font-semibold tracking-widest text-stone-400",
                                ),
                                FuzzNode::text(
                                    "18 KT NW",
                                    "text-lg font-bold text-stone-100",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "border-l-2 border-sky-400 pl-3 gap-0.5",
                            vec![
                                FuzzNode::text(
                                    "ARRAY SYNC",
                                    "text-[10px] font-semibold tracking-widest text-stone-400",
                                ),
                                FuzzNode::text(
                                    "LOCKED",
                                    "text-lg font-bold text-amber-300",
                                ),
                            ],
                        ),
                    ],
                ),
                // Left/full-width hero banner clipped with a diagonal polygon edge
                FuzzNode::col(
                    "absolute inset-0 p-6 justify-between bg-linear-135 from-amber-500 via-orange-600 to-red-700 [clip-path:polygon(0_0,68%_0,46%_100%,0_100%)]",
                    vec![
                        FuzzNode::box_with(
                            "self-start rounded-full bg-zinc-950/75 border border-amber-200/35 px-3 py-1",
                            FuzzNode::text(
                                "SECTOR 04 / LIVE",
                                "text-[11px] font-semibold tracking-wider text-amber-200",
                            ),
                        ),
                        FuzzNode::col(
                            "gap-1.5 w-[240px]",
                            vec![
                                FuzzNode::text(
                                    "FIELD DISPATCH",
                                    "text-2xl font-bold tracking-tight text-white",
                                ),
                                FuzzNode::text(
                                    "Diagonal polygon clip reveals telemetry deck underneath.",
                                    "text-xs leading-5 text-amber-50/90",
                                ),
                            ],
                        ),
                        FuzzNode::text(
                            "UTC 06:55 / RIDGE STATION",
                            "text-[11px] font-medium tracking-wide text-amber-100/85",
                        ),
                    ],
                ),
                // Circular clipped seal badge in bottom-right corner
                FuzzNode::box_with(
                    "absolute right-6 bottom-5 w-16 h-16 bg-amber-400 flex items-center justify-center [clip-path:circle(50%_at_50%_50%)]",
                    FuzzNode::text("04", "text-lg font-bold text-zinc-950"),
                ),
            ],
        ),
    );

    FuzzScene {
        id: "001-clip-path-editorial-banner",
        wave: 1,
        mdn_property: "clip-path",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/clip-path",
        title: "Clipped Editorial Banner (polygon + circle)",
        tested_classes: "[clip-path:polygon(0_0,68%_0,46%_100%,0_100%)] [clip-path:circle(50%_at_50%_50%)]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 1 / Scene 002: MDN `backdrop-filter` (ordered non-commutative filter list + glass cards).
fn scene_002_backdrop_filter() -> FuzzScene {
    let root = FuzzNode::stack(
        "relative w-[520px] h-[360px] bg-zinc-950 overflow-hidden",
        vec![
            // High-contrast architectural color stripes behind the frosted glass HUD
            FuzzNode::row(
                "absolute inset-0 w-full h-full",
                vec![
                    FuzzNode::empty_box("w-[104px] h-full bg-amber-500"),
                    FuzzNode::empty_box("w-[104px] h-full bg-orange-700"),
                    FuzzNode::empty_box("w-[104px] h-full bg-sky-600"),
                    FuzzNode::empty_box("w-[104px] h-full bg-slate-900"),
                    FuzzNode::empty_box("w-[104px] h-full bg-stone-200"),
                ],
            ),
            // Geometric texture strip & giant numeral so backdrop warp/color order is unmistakable
            FuzzNode::row(
                "absolute left-6 top-6 right-6 items-center justify-between",
                vec![
                    FuzzNode::test_image("w-[140px] h-[96px] rounded-xl border border-white/30 object-cover"),
                    FuzzNode::text(
                        "09",
                        "text-[84px] font-bold leading-none tracking-tighter text-zinc-950/85",
                    ),
                ],
            ),
            // Primary frosted HUD card using non-commutative MDN filter list order:
            // invert(90%) -> sepia(85%) -> hue-rotate(150deg) -> blur(4px)
            FuzzNode::col(
                "absolute left-7 top-[88px] w-[328px] p-5 gap-3 rounded-2xl bg-white/15 border border-white/35 shadow-2xl backdrop-filter-[invert(90%)_sepia(85%)_hue-rotate(150deg)_blur(4px)]",
                vec![
                    FuzzNode::row(
                        "items-center justify-between",
                        vec![
                            FuzzNode::text(
                                "OPTICS CHANNEL B",
                                "text-[11px] font-bold tracking-widest text-white",
                            ),
                            FuzzNode::box_with(
                                "rounded-full bg-zinc-950/70 px-2.5 py-0.5 border border-white/25",
                                FuzzNode::text(
                                    "INVERT > SEPIA > HUE",
                                    "text-[10px] font-semibold text-amber-200",
                                ),
                            ),
                        ],
                    ),
                    FuzzNode::text(
                        "Ordered Backdrop Pipeline",
                        "text-xl font-bold text-white",
                    ),
                    FuzzNode::text(
                        "CSS applies filter functions strictly left-to-right.",
                        "text-xs leading-4 text-white/90",
                    ),
                ],
            ),
            // Secondary glass pill via `[backdrop-filter:...]` arbitrary property syntax
            FuzzNode::row(
                "absolute right-6 bottom-6 w-[256px] px-4 py-3 items-center justify-between rounded-xl bg-zinc-950/35 border border-amber-300/45 shadow-lg [backdrop-filter:brightness(145%)_contrast(160%)_saturate(200%)_blur(6px)]",
                vec![
                    FuzzNode::col(
                        "gap-0.5",
                        vec![
                            FuzzNode::text(
                                "TELEMETRY GAIN",
                                "text-[10px] font-semibold tracking-wider text-amber-200",
                            ),
                            FuzzNode::text(
                                "145% / 160% / 200%",
                                "text-sm font-bold text-white",
                            ),
                        ],
                    ),
                    FuzzNode::box_with(
                        "rounded-lg bg-amber-400 px-2.5 py-1",
                        FuzzNode::text("LIVE", "text-[11px] font-bold text-zinc-950"),
                    ),
                ],
            ),
        ],
    );

    FuzzScene {
        id: "002-backdrop-filter-order-glass-hud",
        wave: 1,
        mdn_property: "backdrop-filter",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/backdrop-filter",
        title: "Frosted Glass HUD (Ordered Multi-Filter Chain)",
        tested_classes: "backdrop-filter-[invert(90%)_sepia(85%)_hue-rotate(150deg)_blur(4px)] [backdrop-filter:brightness(145%)_contrast(160%)_saturate(200%)_blur(6px)]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 1 / Scene 003: MDN `background-image` (comma-separated multi-layer gradients + repeating-linear-gradient).
fn scene_003_background_image() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-6 flex items-center justify-center",
        FuzzNode::col(
            "w-[464px] h-[304px] rounded-2xl border border-stone-700 bg-stone-900 shadow-2xl overflow-hidden justify-between",
            vec![
                // Top hero band: multi-layer CSS background-image stack (radial spotlight OVER linear gradient)
                FuzzNode::col(
                    "w-full h-[182px] p-5 justify-between bg-[radial-gradient(circle_at_82%_28%,rgba(251,191,36,0.92)_0%,rgba(234,88,12,0.55)_32%,transparent_64%),linear-gradient(125deg,#1c1917_0%,#7c2d12_52%,#b45309_100%)]",
                    vec![
                        FuzzNode::row(
                            "items-center justify-between",
                            vec![
                                FuzzNode::text(
                                    "BOARDING PASS / GATE C14",
                                    "text-[11px] font-semibold tracking-widest text-amber-100/90",
                                ),
                                FuzzNode::box_with(
                                    "-rotate-3 rounded-md border-2 border-amber-200/85 bg-zinc-950/60 px-2.5 py-0.5",
                                    FuzzNode::text(
                                        "PRIORITY",
                                        "text-[11px] font-bold tracking-widest text-amber-200",
                                    ),
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "gap-1",
                            vec![
                                FuzzNode::text(
                                    "DEL -> HND",
                                    "text-3xl font-bold tracking-tight text-white",
                                ),
                                FuzzNode::text(
                                    "Multi-layer radial spotlight over diagonal linear gradient.",
                                    "text-xs text-amber-100/90",
                                ),
                            ],
                        ),
                    ],
                ),
                // Dashed ticket tear line
                FuzzNode::empty_box("w-full border-t-2 border-dashed border-stone-700"),
                // Bottom ticket stub with repeating-linear-gradient barcode strip
                FuzzNode::row(
                    "w-full flex-1 px-5 py-4 bg-stone-900 items-center justify-between",
                    vec![
                        FuzzNode::row(
                            "gap-6",
                            vec![
                                FuzzNode::col(
                                    "gap-0.5",
                                    vec![
                                        FuzzNode::text(
                                            "SEAT",
                                            "text-[10px] font-semibold tracking-wider text-stone-400",
                                        ),
                                        FuzzNode::text(
                                            "14A",
                                            "text-lg font-bold text-stone-100",
                                        ),
                                    ],
                                ),
                                FuzzNode::col(
                                    "gap-0.5",
                                    vec![
                                        FuzzNode::text(
                                            "BOARDING",
                                            "text-[10px] font-semibold tracking-wider text-stone-400",
                                        ),
                                        FuzzNode::text(
                                            "06:40",
                                            "text-lg font-bold text-amber-300",
                                        ),
                                    ],
                                ),
                                FuzzNode::col(
                                    "gap-0.5",
                                    vec![
                                        FuzzNode::text(
                                            "CABIN",
                                            "text-[10px] font-semibold tracking-wider text-stone-400",
                                        ),
                                        FuzzNode::text(
                                            "FIRST",
                                            "text-lg font-bold text-stone-100",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Barcode strip via repeating-linear-gradient
                        FuzzNode::empty_box(
                            "w-[112px] h-[44px] rounded-md border border-stone-600 bg-[repeating-linear-gradient(90deg,#f5f5f4_0px,#f5f5f4_4px,transparent_4px,transparent_8px)]",
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "003-background-image-multilayer-pass",
        wave: 1,
        mdn_property: "background-image",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/background-image",
        title: "Boarding Pass (Multi-Layer + Repeating Gradients)",
        tested_classes: "bg-[radial-gradient(...),linear-gradient(...)] bg-[repeating-linear-gradient(90deg,#f5f5f4_0px,#f5f5f4_4px,transparent_4px,transparent_8px)]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 2 / Scene 004: MDN `mask-image` (positioned 3-stop radial spotlight, 4-stop symmetric linear fade,
/// repeating diagonal louver mask, and native Tailwind v4 multi-edge directional masks).
fn scene_004_mask_image() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-5",
        FuzzNode::row(
            "w-full h-full rounded-2xl bg-stone-900 border border-stone-700 overflow-hidden p-4 gap-4 shadow-2xl",
            vec![
                // Left column: positioned 3-stop radial spotlight mask over architectural texture + duotone wash
                FuzzNode::stack(
                    "relative w-[198px] h-full rounded-xl bg-stone-950 border border-stone-800 overflow-hidden",
                    vec![
                        FuzzNode::stack(
                            "absolute inset-0 w-full h-full mask-[radial-gradient(circle_at_30%_38%,black_0%,black_44%,transparent_78%)]",
                            vec![
                                FuzzNode::test_image("w-full h-full object-cover"),
                                FuzzNode::empty_box(
                                    "absolute inset-0 bg-linear-135 from-amber-500/45 via-orange-600/30 to-sky-500/35",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "absolute left-3.5 right-3.5 bottom-3.5 gap-0.5",
                            vec![
                                FuzzNode::text(
                                    "RADIAL SPOTLIGHT",
                                    "text-[10px] font-bold tracking-widest text-amber-300",
                                ),
                                FuzzNode::text(
                                    "at 30% 38% / 3-stop",
                                    "text-xs font-medium text-stone-200",
                                ),
                            ],
                        ),
                    ],
                ),
                // Right column: 3 distinct mask-image bands
                FuzzNode::col(
                    "flex-1 h-full justify-between gap-3",
                    vec![
                        // 1. 4-stop symmetric linear edge fade (marquee/carousel reveal)
                        FuzzNode::col(
                            "rounded-xl bg-stone-950 border border-stone-800 p-3 gap-2",
                            vec![
                                FuzzNode::row(
                                    "items-center justify-between",
                                    vec![
                                        FuzzNode::text(
                                            "SYMMETRIC EDGE FADE",
                                            "text-[10px] font-bold tracking-widest text-stone-300",
                                        ),
                                        FuzzNode::text(
                                            "4 STOPS",
                                            "text-[10px] font-semibold text-amber-300",
                                        ),
                                    ],
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[50px] rounded-lg bg-linear-90 from-amber-400 via-orange-500 to-red-600 flex items-center justify-center mask-[linear-gradient(90deg,transparent_0%,black_24%,black_76%,transparent_100%)]",
                                    FuzzNode::text(
                                        "ARCHIVE ISSUE 04",
                                        "text-base font-bold tracking-wider text-zinc-950",
                                    ),
                                ),
                            ],
                        ),
                        // 2. Repeating diagonal louver mask
                        FuzzNode::col(
                            "rounded-xl bg-stone-950 border border-stone-800 p-3 gap-2",
                            vec![
                                FuzzNode::row(
                                    "items-center justify-between",
                                    vec![
                                        FuzzNode::text(
                                            "DIAGONAL LOUVER MASK",
                                            "text-[10px] font-bold tracking-widest text-stone-300",
                                        ),
                                        FuzzNode::text(
                                            "REPEATING",
                                            "text-[10px] font-semibold text-sky-300",
                                        ),
                                    ],
                                ),
                                FuzzNode::empty_box(
                                    "w-full h-[50px] rounded-lg bg-linear-90 from-sky-400 via-amber-400 to-orange-600 mask-[repeating-linear-gradient(125deg,black_0px,black_9px,transparent_9px,transparent_15px)]",
                                ),
                            ],
                        ),
                        // 3. Native Tailwind v4 multi-edge composite mask
                        FuzzNode::col(
                            "rounded-xl bg-stone-950 border border-stone-800 p-3 gap-2",
                            vec![
                                FuzzNode::row(
                                    "items-center justify-between",
                                    vec![
                                        FuzzNode::text(
                                            "TW V4 MULTI-EDGE",
                                            "text-[10px] font-bold tracking-widest text-stone-300",
                                        ),
                                        FuzzNode::text(
                                            "mask-r + mask-b",
                                            "text-[10px] font-semibold text-stone-400",
                                        ),
                                    ],
                                ),
                                FuzzNode::empty_box(
                                    "w-full h-[46px] rounded-lg bg-linear-135 from-amber-300 via-orange-500 to-red-700 mask-r-from-45% mask-r-to-95% mask-b-from-40% mask-b-to-95%",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "004-mask-image-editorial-reveal",
        wave: 2,
        mdn_property: "mask-image",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/mask-image",
        title: "Editorial Spotlight & Louver Mask Reveal",
        tested_classes: "mask-[radial-gradient(circle_at_30%_38%,black_0%,black_44%,transparent_78%)] mask-[linear-gradient(90deg,transparent_0%,black_24%,black_76%,transparent_100%)] mask-[repeating-linear-gradient(125deg,black_0px,black_9px,transparent_9px,transparent_15px)] mask-r-from-45% mask-b-from-40%",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 2 / Scene 005: MDN `mix-blend-mode` (Risograph overprint, blend + transform composition,
/// implicit `z-10` stacking-context isolation vs explicit `isolate`, and separable/non-separable modes).
fn scene_005_mix_blend_mode() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-5",
        FuzzNode::stack(
            "relative w-full h-full rounded-2xl border border-stone-700 overflow-hidden shadow-2xl",
            vec![
                // Split paper (left) and dark slate (right) proof sheet backdrop
                FuzzNode::row(
                    "absolute inset-0 w-full h-full",
                    vec![
                        FuzzNode::empty_box("w-[240px] h-full bg-amber-100"),
                        FuzzNode::empty_box("flex-1 h-full bg-slate-900"),
                    ],
                ),
                // Left header caption
                FuzzNode::text(
                    "RISO OVERPRINT / MULTIPLY + ROTATE",
                    "absolute left-4 top-3.5 text-[10px] font-bold tracking-widest text-stone-700",
                ),
                // Left overprint discs: orange base + sky multiply overlap
                FuzzNode::empty_box(
                    "absolute left-6 top-11 w-[112px] h-[112px] rounded-full bg-orange-600",
                ),
                FuzzNode::empty_box(
                    "absolute left-[94px] top-[66px] w-[112px] h-[112px] rounded-full bg-sky-500 mix-blend-multiply",
                ),
                // Left rotated mix-blend-difference stamp crossing both discs and paper ground
                FuzzNode::box_with(
                    "absolute left-7 bottom-7 w-[184px] h-[56px] rounded-xl bg-amber-400 border-2 border-zinc-950 flex items-center justify-center -rotate-6 mix-blend-difference",
                    FuzzNode::text(
                        "PROOF 05 / DIFF",
                        "text-sm font-bold tracking-widest text-zinc-950",
                    ),
                ),
                // Right top card: positioned `z-10` creates an implicit CSS stacking context
                // that MUST isolate `mix-blend-difference` from the outer slate-900 backdrop.
                FuzzNode::col(
                    "absolute right-5 top-5 w-[204px] h-[130px] rounded-xl bg-sky-500/20 border border-sky-300/40 p-3 justify-between z-10",
                    vec![
                        FuzzNode::text(
                            "Z-10 STACKING CONTEXT",
                            "text-[10px] font-bold tracking-widest text-sky-200",
                        ),
                        FuzzNode::box_with(
                            "w-full h-[64px] rounded-lg bg-amber-400 flex items-center justify-center mix-blend-difference",
                            FuzzNode::text(
                                "ISOLATED BY Z-10",
                                "text-xs font-bold tracking-wider text-zinc-950",
                            ),
                        ),
                    ],
                ),
                // Right bottom card: explicit `isolate` with `mix-blend-screen` + `mix-blend-overlay`
                FuzzNode::stack(
                    "absolute right-5 bottom-5 w-[204px] h-[136px] rounded-xl bg-stone-800 border border-stone-600 overflow-hidden isolate",
                    vec![
                        FuzzNode::text(
                            "EXPLICIT ISOLATE",
                            "absolute left-3 top-2.5 text-[10px] font-bold tracking-widest text-stone-300",
                        ),
                        FuzzNode::empty_box(
                            "absolute left-4 bottom-4 w-[84px] h-[78px] rounded-lg bg-red-600",
                        ),
                        FuzzNode::empty_box(
                            "absolute left-[64px] bottom-3 w-[84px] h-[84px] rounded-full bg-sky-400 mix-blend-screen",
                        ),
                        FuzzNode::empty_box(
                            "absolute right-4 bottom-6 w-[76px] h-[54px] rounded-lg bg-amber-300/90 mix-blend-overlay",
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "005-mix-blend-mode-risograph-proof",
        wave: 2,
        mdn_property: "mix-blend-mode",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/mix-blend-mode",
        title: "Risograph Overprint Proof (Blend + Stacking Contexts)",
        tested_classes: "mix-blend-multiply mix-blend-difference -rotate-6 z-10 isolate mix-blend-screen mix-blend-overlay",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 2 / Scene 006: MDN `transform` (W3C `skew(ax, ay)` + `scale(%)`, non-commutative `[transform:...]`,
/// `origin-top-left`, 3D `perspective-near` + `rotate-y-*` / `-rotate-x-*`, and `rotate3d(...)`).
fn scene_006_transform() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-slate-950 p-5",
        FuzzNode::stack(
            "relative w-full h-full rounded-2xl bg-slate-900 border border-slate-700 overflow-hidden shadow-2xl",
            vec![
                // Drafting header
                FuzzNode::row(
                    "absolute left-5 right-5 top-3.5 items-center justify-between",
                    vec![
                        FuzzNode::text(
                            "PLATE 06 / TRANSFORM MATRIX",
                            "text-[10px] font-bold tracking-widest text-slate-300",
                        ),
                        FuzzNode::text(
                            "2D SKEW + ORDER + 3D",
                            "text-[10px] font-semibold tracking-wider text-amber-300",
                        ),
                    ],
                ),
                // 1. Top-left: reference ghost + W3C `skew(20deg, 10deg) scale(105%)`
                FuzzNode::empty_box(
                    "absolute left-8 top-12 w-[156px] h-[90px] rounded-xl border border-dashed border-slate-600/80",
                ),
                FuzzNode::col(
                    "absolute left-8 top-12 w-[156px] h-[90px] rounded-xl bg-linear-135 from-amber-500 to-orange-700 border border-amber-200/60 p-3 justify-between shadow-lg transform-[skew(20deg,10deg)_scale(105%)]",
                    vec![
                        FuzzNode::text(
                            "SKEW(20, 10)",
                            "text-xs font-bold tracking-wider text-zinc-950",
                        ),
                        FuzzNode::text(
                            "scale(105%) matrix",
                            "text-[11px] font-semibold text-amber-100",
                        ),
                    ],
                ),
                // 2. Bottom-left: reference ghost + non-commutative `[transform:rotate(-16deg)_translateX(28px)_scale(0.92)]` with `origin-top-left`
                FuzzNode::empty_box(
                    "absolute left-8 bottom-7 w-[162px] h-[88px] rounded-xl border border-dashed border-slate-600/80",
                ),
                FuzzNode::col(
                    "absolute left-8 bottom-7 w-[162px] h-[88px] rounded-xl bg-stone-100 border-2 border-sky-500 p-3 justify-between shadow-lg origin-top-left [transform:rotate(-16deg)_translateX(28px)_scale(0.92)]",
                    vec![
                        FuzzNode::text(
                            "ORIGIN TOP-LEFT",
                            "text-[10px] font-bold tracking-widest text-sky-700",
                        ),
                        FuzzNode::text(
                            "rot(-16) > tx(28)",
                            "text-xs font-bold text-slate-900",
                        ),
                    ],
                ),
                // 3. Top-right: 3D perspective stage with native Tailwind v4 `rotate-y-30 -rotate-x-15`
                FuzzNode::box_with(
                    "absolute right-5 top-10 w-[204px] h-[112px] flex items-center justify-center perspective-near perspective-origin-center",
                    FuzzNode::col(
                        "w-[168px] h-[88px] rounded-xl bg-linear-135 from-sky-500 to-slate-800 border border-sky-200/50 p-3 justify-between shadow-xl rotate-y-30 -rotate-x-15",
                        vec![
                            FuzzNode::text(
                                "3D PERSPECTIVE",
                                "text-[10px] font-bold tracking-widest text-sky-100",
                            ),
                            FuzzNode::text(
                                "rotY 30 / rotX -15",
                                "text-xs font-bold text-white",
                            ),
                        ],
                    ),
                ),
                // 4. Bottom-right: 3D perspective stage with arbitrary `transform-[rotate3d(1,1,0,38deg)]`
                FuzzNode::box_with(
                    "absolute right-5 bottom-5 w-[204px] h-[116px] flex items-center justify-center perspective-normal perspective-origin-center",
                    FuzzNode::col(
                        "w-[168px] h-[88px] rounded-xl bg-stone-800 border-2 border-amber-400 p-3 justify-between shadow-xl transform-[rotate3d(1,1,0,38deg)]",
                        vec![
                            FuzzNode::text(
                                "ROTATE3D(1,1,0)",
                                "text-[10px] font-bold tracking-widest text-amber-300",
                            ),
                            FuzzNode::text(
                                "38deg axis tilt",
                                "text-xs font-bold text-stone-100",
                            ),
                        ],
                    ),
                ),
            ],
        ),
    );

    FuzzScene {
        id: "006-transform-isometric-drafting-board",
        wave: 2,
        mdn_property: "transform",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/transform",
        title: "Isometric Drafting Board (2D Skew/Order + 3D Perspective)",
        tested_classes: "transform-[skew(20deg,10deg)_scale(105%)] origin-top-left [transform:rotate(-16deg)_translateX(28px)_scale(0.92)] perspective-near rotate-y-30 -rotate-x-15 transform-[rotate3d(1,1,0,38deg)]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 3 / Scene 007: MDN `box-shadow` (multi-layer offset shadows, mixed inset + outer stack,
/// positive spread cubic corner radius rule, and native Tailwind v4 composed shadow/inset/ring).
fn scene_007_box_shadow() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-5",
        FuzzNode::stack(
            "relative w-full h-full rounded-2xl bg-stone-900 border border-stone-700 overflow-hidden",
            vec![
                FuzzNode::row(
                    "absolute left-5 right-5 top-3.5 items-center justify-between",
                    vec![
                        FuzzNode::text(
                            "DECK 07 / SHADOW SYNTH",
                            "text-[10px] leading-4 font-bold tracking-widest text-stone-300",
                        ),
                        FuzzNode::text(
                            "MULTI + INSET + SPREAD",
                            "text-[10px] leading-4 font-semibold tracking-wider text-amber-300",
                        ),
                    ],
                ),
                // 1. Top-left: crisp 2-layer offset shadow stack via Tailwind `shadow-[...]`
                FuzzNode::col(
                    "absolute left-6 top-11 w-[196px] h-[104px] rounded-xl bg-stone-100 border-2 border-zinc-950 p-3 justify-between shadow-[5px_5px_0px_0px_#f59e0b,10px_10px_0px_0px_#0ea5e9]",
                    vec![
                        FuzzNode::text(
                            "NEOBRUTAL STACK",
                            "text-[10px] leading-4 font-bold tracking-widest text-zinc-950",
                        ),
                        FuzzNode::col(
                            "gap-0.5",
                            vec![
                                FuzzNode::text(
                                    "2-LAYER OFFSET",
                                    "text-sm leading-5 font-bold text-zinc-950",
                                ),
                                FuzzNode::text(
                                    "5px amber + 10px sky",
                                    "text-[11px] leading-4 font-medium text-stone-600",
                                ),
                            ],
                        ),
                    ],
                ),
                // 2. Top-right: mixed 2x inset + outer shadow via `[box-shadow:...]`
                FuzzNode::col(
                    "absolute right-6 top-11 w-[204px] h-[104px] rounded-xl bg-slate-900 border border-slate-700 p-3 justify-between [box-shadow:inset_0_3px_10px_rgba(0,0,0,0.85),inset_0_-2px_0_rgba(251,191,36,0.55),0_10px_22px_-4px_rgba(14,165,233,0.45)]",
                    vec![
                        FuzzNode::text(
                            "BEVELED WELL",
                            "text-[10px] leading-4 font-bold tracking-widest text-amber-300",
                        ),
                        FuzzNode::col(
                            "gap-0.5",
                            vec![
                                FuzzNode::text(
                                    "2X INSET + OUTER",
                                    "text-sm leading-5 font-bold text-stone-100",
                                ),
                                FuzzNode::text(
                                    "top recess / amber rim",
                                    "text-[11px] leading-4 font-medium text-slate-300",
                                ),
                            ],
                        ),
                    ],
                ),
                // 3. Bottom-left: small radius (3px) with large positive spread (12px) + negative-spread drop shadow
                FuzzNode::col(
                    "absolute left-8 bottom-8 w-[184px] h-[94px] rounded-[3px] bg-zinc-900 border border-amber-300/60 p-3 justify-between shadow-[0_0_0_12px_rgba(245,158,11,0.35),0_14px_24px_-6px_rgba(234,88,12,0.7)]",
                    vec![
                        FuzzNode::text(
                            "SPREAD HALO",
                            "text-[10px] leading-4 font-bold tracking-widest text-amber-300",
                        ),
                        FuzzNode::col(
                            "gap-0.5",
                            vec![
                                FuzzNode::text(
                                    "R=3 / SPREAD=12",
                                    "text-sm leading-5 font-bold text-white",
                                ),
                                FuzzNode::text(
                                    "cubic corner + glow",
                                    "text-[11px] leading-4 font-medium text-stone-300",
                                ),
                            ],
                        ),
                    ],
                ),
                // 4. Bottom-right: native Tailwind v4 composed shadow + inset-shadow + ring
                FuzzNode::col(
                    "absolute right-6 bottom-7 w-[204px] h-[100px] rounded-xl bg-stone-800 p-3 justify-between shadow-xl shadow-sky-500/40 inset-shadow-sm inset-shadow-amber-300/60 ring-2 ring-amber-400/80",
                    vec![
                        FuzzNode::text(
                            "TW V4 COMPOSED",
                            "text-[10px] leading-4 font-bold tracking-widest text-sky-300",
                        ),
                        FuzzNode::col(
                            "gap-0.5",
                            vec![
                                FuzzNode::text(
                                    "NATIVE STACK",
                                    "text-sm leading-5 font-bold text-white",
                                ),
                                FuzzNode::text(
                                    "shadow-xl + inset + ring",
                                    "text-[11px] leading-4 font-medium text-stone-300",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "007-box-shadow-layered-hardware-deck",
        wave: 3,
        mdn_property: "box-shadow",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/box-shadow",
        title: "Studio Synth Hardware Deck (Stacked + Inset + Spread Shadows)",
        tested_classes: "shadow-[5px_5px_0px_0px_#f59e0b,10px_10px_0px_0px_#0ea5e9] [box-shadow:inset_0_3px_10px_rgba(0,0,0,0.85),inset_0_-2px_0_rgba(251,191,36,0.55),0_10px_22px_-4px_rgba(14,165,233,0.45)] shadow-[0_0_0_12px_rgba(245,158,11,0.35),0_14px_24px_-6px_rgba(234,88,12,0.7)] shadow-xl inset-shadow-sm ring-2",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 3 / Scene 008: MDN `filter` (stacked drop-shadow, non-commutative drop-shadow before
/// hue-rotate, arbitrary `[filter:opacity(...)_drop-shadow(...)]`, and contrast-before-blur order).
fn scene_008_filter() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-stone-950 p-5",
        FuzzNode::stack(
            "relative w-full h-full rounded-2xl bg-stone-900 border border-stone-700 overflow-hidden",
            vec![
                FuzzNode::row(
                    "absolute left-5 right-5 top-3.5 items-center justify-between",
                    vec![
                        FuzzNode::text(
                            "OPTICS LAB 08 / ELEMENT FILTER",
                            "text-[10px] leading-4 font-bold tracking-widest text-stone-300",
                        ),
                        FuzzNode::text(
                            "ORDER + MULTI DROP-SHADOW",
                            "text-[10px] leading-4 font-semibold tracking-wider text-amber-300",
                        ),
                    ],
                ),
                // 1. Top-left: stacked dual drop-shadow(...) via filter-[...]
                FuzzNode::col(
                    "absolute left-5 top-11 w-[212px] h-[116px] rounded-xl bg-stone-950 border border-stone-800 p-3 justify-between",
                    vec![
                        FuzzNode::text(
                            "MULTI DROP-SHADOW",
                            "text-[10px] leading-4 font-bold tracking-widest text-stone-400",
                        ),
                        FuzzNode::box_with(
                            "w-[162px] h-[54px] rounded-full bg-stone-100 flex items-center justify-center filter-[drop-shadow(5px_5px_0px_#f59e0b)_drop-shadow(10px_10px_0px_#0ea5e9)]",
                            FuzzNode::text(
                                "DUAL CUTOUT",
                                "text-xs leading-4 font-bold tracking-wider text-zinc-950",
                            ),
                        ),
                    ],
                ),
                // 2. Top-right: non-commutative drop-shadow BEFORE hue-rotate(180deg)
                FuzzNode::col(
                    "absolute right-5 top-11 w-[212px] h-[116px] rounded-xl bg-stone-950 border border-stone-800 p-3 justify-between",
                    vec![
                        FuzzNode::text(
                            "SHADOW > HUE-ROTATE",
                            "text-[10px] leading-4 font-bold tracking-widest text-stone-400",
                        ),
                        FuzzNode::box_with(
                            "w-[162px] h-[54px] rounded-xl bg-amber-500 flex items-center justify-center filter-[drop-shadow(8px_8px_0px_#f59e0b)_hue-rotate(180deg)]",
                            FuzzNode::text(
                                "HUE 180 DEG",
                                "text-xs leading-4 font-bold tracking-wider text-zinc-950",
                            ),
                        ),
                    ],
                ),
                // 3. Bottom-left: arbitrary `[filter:opacity(60%)_drop-shadow(...)]` over calibration stripes
                FuzzNode::col(
                    "absolute left-5 bottom-4 w-[212px] h-[124px] rounded-xl bg-stone-950 border border-stone-800 p-3 justify-between",
                    vec![
                        FuzzNode::text(
                            "FILTER OPACITY + SHADOW",
                            "text-[10px] leading-4 font-bold tracking-widest text-stone-400",
                        ),
                        FuzzNode::stack(
                            "relative w-full h-[76px] rounded-lg overflow-hidden bg-stone-900",
                            vec![
                                FuzzNode::row(
                                    "absolute inset-0 w-full h-full",
                                    vec![
                                        FuzzNode::empty_box("flex-1 h-full bg-stone-800"),
                                        FuzzNode::empty_box("flex-1 h-full bg-stone-200"),
                                        FuzzNode::empty_box("flex-1 h-full bg-stone-800"),
                                        FuzzNode::empty_box("flex-1 h-full bg-stone-200"),
                                    ],
                                ),
                                FuzzNode::box_with(
                                    "absolute left-3 top-2 w-[156px] h-[48px] rounded-xl bg-linear-135 from-amber-400 to-red-600 flex items-center justify-center [filter:opacity(60%)_drop-shadow(0_8px_6px_#0ea5e9)]",
                                    FuzzNode::text(
                                        "ALPHA 60%",
                                        "text-xs leading-4 font-bold tracking-wider text-white",
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
                // 4. Bottom-right: non-commutative contrast > saturate > blur order
                FuzzNode::col(
                    "absolute right-5 bottom-4 w-[212px] h-[124px] rounded-xl bg-stone-950 border border-stone-800 p-3 justify-between",
                    vec![
                        FuzzNode::text(
                            "CONTRAST > SAT > BLUR",
                            "text-[10px] leading-4 font-bold tracking-widest text-stone-400",
                        ),
                        FuzzNode::row(
                            "w-full h-[76px] rounded-lg overflow-hidden filter-[contrast(220%)_saturate(180%)_blur(3px)]",
                            vec![
                                FuzzNode::test_image("w-[96px] h-full object-cover"),
                                FuzzNode::empty_box("flex-1 h-full bg-amber-500"),
                                FuzzNode::empty_box("flex-1 h-full bg-sky-600"),
                                FuzzNode::empty_box("flex-1 h-full bg-stone-200"),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "008-filter-optics-lab",
        wave: 3,
        mdn_property: "filter",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/filter",
        title: "Optics Calibration Lab (Ordered Chains + Multi Drop-Shadow + Opacity)",
        tested_classes: "filter-[drop-shadow(5px_5px_0px_#f59e0b)_drop-shadow(10px_10px_0px_#0ea5e9)] filter-[drop-shadow(8px_8px_0px_#f59e0b)_hue-rotate(180deg)] [filter:opacity(60%)_drop-shadow(0_8px_6px_#0ea5e9)] filter-[contrast(220%)_saturate(180%)_blur(3px)]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 3 / Scene 009: MDN `border-radius` (50% true ellipse on non-square box, elliptical
/// slash syntax `rx/ry`, asymmetric 8-value `[border-radius:...]`, and CSS proportional overlap clamp).
fn scene_009_border_radius() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-slate-950 p-5",
        FuzzNode::col(
            "w-full h-full rounded-2xl bg-slate-900 border border-slate-700 overflow-hidden p-4 justify-between gap-3",
            vec![
                FuzzNode::row(
                    "items-center justify-between",
                    vec![
                        FuzzNode::text(
                            "BLUEPRINT 09 / BORDER-RADIUS",
                            "text-[10px] leading-4 font-bold tracking-widest text-slate-300",
                        ),
                        FuzzNode::text(
                            "ELLIPSE + SLASH + CLAMP",
                            "text-[10px] leading-4 font-semibold tracking-wider text-amber-300",
                        ),
                    ],
                ),
                // Top row: 50% ellipse vs elliptical slash 56px/20px
                FuzzNode::row(
                    "w-full gap-4 justify-between",
                    vec![
                        FuzzNode::box_with(
                            "w-[214px] h-[112px] rounded-[50%] bg-linear-135 from-amber-400 to-orange-600 border-2 border-amber-100/80 flex items-center justify-center",
                            FuzzNode::col(
                                "items-center gap-0.5",
                                vec![
                                    FuzzNode::text(
                                        "50% ELLIPSE",
                                        "text-xs leading-4 font-bold tracking-wider text-zinc-950",
                                    ),
                                    FuzzNode::text(
                                        "214 x 112 oval",
                                        "text-[11px] leading-4 font-semibold text-amber-950",
                                    ),
                                ],
                            ),
                        ),
                        FuzzNode::box_with(
                            "w-[214px] h-[112px] rounded-[56px/20px] bg-sky-600 border-2 border-sky-200/80 flex items-center justify-center",
                            FuzzNode::col(
                                "items-center gap-0.5",
                                vec![
                                    FuzzNode::text(
                                        "SLASH 56 / 20",
                                        "text-xs leading-4 font-bold tracking-wider text-white",
                                    ),
                                    FuzzNode::text(
                                        "rx=56px ry=20px",
                                        "text-[11px] leading-4 font-semibold text-sky-100",
                                    ),
                                ],
                            ),
                        ),
                    ],
                ),
                // Bottom row: asymmetric 8-value elliptical leaf vs proportional overlap clamp
                FuzzNode::row(
                    "w-full gap-4 justify-between",
                    vec![
                        FuzzNode::box_with(
                            "w-[214px] h-[116px] [border-radius:64px_12px_64px_12px/28px_12px_28px_12px] bg-stone-100 border-2 border-amber-500 flex items-center justify-center",
                            FuzzNode::col(
                                "items-center gap-0.5",
                                vec![
                                    FuzzNode::text(
                                        "ASYM LEAF",
                                        "text-xs leading-4 font-bold tracking-wider text-zinc-950",
                                    ),
                                    FuzzNode::text(
                                        "64 12 / 28 12",
                                        "text-[11px] leading-4 font-semibold text-stone-600",
                                    ),
                                ],
                            ),
                        ),
                        FuzzNode::box_with(
                            "w-[214px] h-[116px] rounded-tl-[180px] rounded-tr-[180px] rounded-br-[24px] rounded-bl-[24px] bg-linear-90 from-red-600 to-amber-500 border-2 border-white/75 flex items-center justify-center",
                            FuzzNode::col(
                                "items-center gap-0.5",
                                vec![
                                    FuzzNode::text(
                                        "OVERLAP CLAMP",
                                        "text-xs leading-4 font-bold tracking-wider text-white",
                                    ),
                                    FuzzNode::text(
                                        "180+180 > 214",
                                        "text-[11px] leading-4 font-semibold text-amber-100",
                                    ),
                                ],
                            ),
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "009-border-radius-arch-blueprint",
        wave: 3,
        mdn_property: "border-radius",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/border-radius",
        title: "Architectural Curve Spec Sheet (Elliptical, Percentage & Clamped Radii)",
        tested_classes: "rounded-[50%] rounded-[56px/20px] [border-radius:64px_12px_64px_12px/28px_12px_28px_12px] rounded-tl-[180px] rounded-tr-[180px] rounded-br-[24px] rounded-bl-[24px]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 4 / Scene 010: MDN `border-image` (gradient & repeating border-image shorthand/longhands + asymmetric dashed border).
fn scene_010_border_image() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-5",
        FuzzNode::col(
            "w-full h-full gap-3",
            vec![
                FuzzNode::row(
                    "w-full items-center justify-between",
                    vec![
                        FuzzNode::col(
                            "gap-0.5",
                            vec![
                                FuzzNode::text(
                                    "FRAME LAB 04",
                                    "text-xs leading-4 font-bold tracking-widest text-amber-400",
                                ),
                                FuzzNode::text(
                                    "BORDER IMAGE + STYLE SPEC",
                                    "text-[10px] leading-4 font-semibold tracking-wider text-zinc-400",
                                ),
                            ],
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-zinc-900 border border-zinc-700 px-2.5 py-1",
                            FuzzNode::text(
                                "W3C BORDERS L3",
                                "text-[10px] leading-4 font-bold tracking-wider text-stone-300",
                            ),
                        ),
                    ],
                ),
                // Top row: gradient border-image shorthand vs repeating-linear hazard slice
                FuzzNode::row(
                    "w-full gap-4 justify-between",
                    vec![
                        FuzzNode::box_with(
                            "w-[232px] h-[96px] border-[6px] [border-image:linear-gradient(135deg,#f59e0b,#0ea5e9)_1] bg-zinc-900 flex items-center justify-center",
                            FuzzNode::col(
                                "items-center gap-0.5",
                                vec![
                                    FuzzNode::text(
                                        "GRADIENT SLICE",
                                        "text-xs leading-4 font-bold tracking-wider text-white",
                                    ),
                                    FuzzNode::text(
                                        "linear-gradient 135deg / 1",
                                        "text-[10px] leading-4 font-medium text-amber-200",
                                    ),
                                ],
                            ),
                        ),
                        FuzzNode::box_with(
                            "w-[232px] h-[96px] border-[8px] [border-image:repeating-linear-gradient(45deg,#f59e0b_0_8px,#18181b_8px_16px)_1] bg-stone-900 flex items-center justify-center",
                            FuzzNode::col(
                                "items-center gap-0.5",
                                vec![
                                    FuzzNode::text(
                                        "HAZARD REPEAT",
                                        "text-xs leading-4 font-bold tracking-wider text-white",
                                    ),
                                    FuzzNode::text(
                                        "repeating-linear 45deg / 1",
                                        "text-[10px] leading-4 font-medium text-stone-300",
                                    ),
                                ],
                            ),
                        ),
                    ],
                ),
                // Middle row: longhand border-image-source/slice vs asymmetric per-side dashed rounded border
                FuzzNode::row(
                    "w-full gap-4 justify-between",
                    vec![
                        FuzzNode::box_with(
                            "w-[232px] h-[96px] border-[6px] [border-image-source:linear-gradient(90deg,#ef4444,#f59e0b,#38bdf8)] [border-image-slice:1] bg-zinc-900 flex items-center justify-center",
                            FuzzNode::col(
                                "items-center gap-0.5",
                                vec![
                                    FuzzNode::text(
                                        "LONGHAND SOURCE",
                                        "text-xs leading-4 font-bold tracking-wider text-white",
                                    ),
                                    FuzzNode::text(
                                        "source + slice: 1",
                                        "text-[10px] leading-4 font-medium text-sky-200",
                                    ),
                                ],
                            ),
                        ),
                        FuzzNode::box_with(
                            "w-[232px] h-[96px] rounded-2xl border-t-4 border-r-2 border-b-4 border-l-8 border-t-amber-500 border-r-sky-400 border-b-red-500 border-l-stone-200 border-dashed bg-zinc-900 flex items-center justify-center",
                            FuzzNode::col(
                                "items-center gap-0.5",
                                vec![
                                    FuzzNode::text(
                                        "ASYM DASHED",
                                        "text-xs leading-4 font-bold tracking-wider text-white",
                                    ),
                                    FuzzNode::text(
                                        "t4 r2 b4 l8 rounded-2xl",
                                        "text-[10px] leading-4 font-medium text-stone-300",
                                    ),
                                ],
                            ),
                        ),
                    ],
                ),
                // Bottom control strip: native Tailwind v4 double border
                FuzzNode::row(
                    "w-full h-[46px] rounded-xl border-[6px] border-double border-amber-400/90 bg-zinc-900 px-4 items-center justify-between",
                    vec![
                        FuzzNode::text(
                            "DOUBLE BORDER CONTROL",
                            "text-[11px] leading-4 font-bold tracking-wider text-amber-300",
                        ),
                        FuzzNode::text(
                            "6PX DOUBLE / ROUNDED-XL",
                            "text-[10px] leading-4 font-semibold text-stone-400",
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "010-border-image-spec-plaque",
        wave: 4,
        mdn_property: "border-image",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/border-image",
        title: "Industrial Frame & Seal Spec Plaque (Gradient Border-Image + Asym Dashed)",
        tested_classes: "[border-image:linear-gradient(135deg,#f59e0b,#0ea5e9)_1] [border-image:repeating-linear-gradient(45deg,#f59e0b_0_8px,#18181b_8px_16px)_1] [border-image-source:linear-gradient(90deg,#ef4444,#f59e0b,#38bdf8)] [border-image-slice:1] border-t-4 border-r-2 border-b-4 border-l-8 border-dashed border-double",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 4 / Scene 011: MDN `outline` (style-order preservation, arbitrary shorthand, negative inset double offset, ring + outline composition).
fn scene_011_outline() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-slate-950 p-6",
        FuzzNode::col(
            "w-full h-full gap-5",
            vec![
                FuzzNode::row(
                    "w-full items-center justify-between",
                    vec![
                        FuzzNode::text(
                            "OPTICAL RETICLE 04",
                            "text-xs leading-4 font-bold tracking-widest text-sky-400",
                        ),
                        FuzzNode::text(
                            "OUTLINE + OFFSET + RING",
                            "text-[10px] leading-4 font-semibold tracking-wider text-slate-400",
                        ),
                    ],
                ),
                // Top row: implicit medium outline-dashed + opacity offscreen bleed vs arbitrary shorthand [outline:...]
                FuzzNode::row(
                    "w-full gap-6 justify-between",
                    vec![
                        FuzzNode::box_with(
                            "w-[218px] h-[112px] rounded-2xl bg-zinc-900 border border-zinc-700 outline-dashed outline-amber-400 outline-offset-4 opacity-90 flex items-center justify-center",
                            FuzzNode::col(
                                "items-center gap-2.5",
                                vec![
                                    FuzzNode::text(
                                        "MEDIUM + OPACITY",
                                        "text-xs leading-4 font-bold tracking-wider text-white",
                                    ),
                                    FuzzNode::box_with(
                                        "rounded-full bg-zinc-800 px-3 py-1 outline-dashed outline-amber-300 outline outline-offset-2",
                                        FuzzNode::text(
                                            "dashed then outline",
                                            "text-[10px] leading-4 font-semibold text-amber-200",
                                        ),
                                    ),
                                ],
                            ),
                        ),
                        FuzzNode::box_with(
                            "w-[218px] h-[112px] rounded-xl bg-zinc-900 border border-zinc-700 [outline:3px_dotted_#38bdf8] [outline-offset:5px] flex items-center justify-center",
                            FuzzNode::col(
                                "items-center gap-0.5",
                                vec![
                                    FuzzNode::text(
                                        "ARBITRARY SHORTHAND",
                                        "text-xs leading-4 font-bold tracking-wider text-white",
                                    ),
                                    FuzzNode::text(
                                        "[outline:3px dotted] +5px",
                                        "text-[10px] leading-4 font-medium text-sky-200",
                                    ),
                                ],
                            ),
                        ),
                    ],
                ),
                // Bottom row: negative inset double outline exceeding border-radius vs ring-4 + offset dashed pill
                FuzzNode::row(
                    "w-full gap-6 justify-between",
                    vec![
                        FuzzNode::box_with(
                            "w-[218px] h-[112px] rounded-xl bg-stone-900 border-2 border-stone-600 outline-[6px] outline-double outline-amber-300 -outline-offset-[14px] flex items-center justify-center",
                            FuzzNode::col(
                                "items-center gap-0.5",
                                vec![
                                    FuzzNode::text(
                                        "INSET DOUBLE",
                                        "text-xs leading-4 font-bold tracking-wider text-white",
                                    ),
                                    FuzzNode::text(
                                        "r=12 double -offset-14",
                                        "text-[10px] leading-4 font-medium text-amber-200",
                                    ),
                                ],
                            ),
                        ),
                        FuzzNode::box_with(
                            "w-[218px] h-[112px] rounded-full bg-zinc-900 border-2 border-stone-300/80 ring-4 ring-sky-500 outline-2 outline-dashed outline-red-400 outline-offset-4 flex items-center justify-center",
                            FuzzNode::col(
                                "items-center gap-0.5",
                                vec![
                                    FuzzNode::text(
                                        "RING + OUTLINE",
                                        "text-xs leading-4 font-bold tracking-wider text-white",
                                    ),
                                    FuzzNode::text(
                                        "border + ring-4 + offset-4",
                                        "text-[10px] leading-4 font-medium text-red-200",
                                    ),
                                ],
                            ),
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "011-outline-reticle-panel",
        wave: 4,
        mdn_property: "outline",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/outline",
        title: "Focus & Reticle Control Deck (Medium+Opacity, Shorthand, Negative Offset & Ring)",
        tested_classes: "outline-dashed outline opacity-90 outline-[6px] outline-double outline-offset-4 -outline-offset-[14px] [outline:3px_dotted_#38bdf8] [outline-offset:5px] ring-4",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 4 / Scene 012: MDN `position` (auto-margin inset centering, absolute inside flex, flex z-index stack, relative-vs-static paint order, stacking-context trap).
fn scene_012_position() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-4",
        FuzzNode::col(
            "w-full h-full gap-3",
            vec![
                FuzzNode::row(
                    "w-full items-center justify-between",
                    vec![
                        FuzzNode::text(
                            "DISPATCH STACK 04",
                            "text-xs leading-4 font-bold tracking-widest text-amber-400",
                        ),
                        FuzzNode::text(
                            "POSITION + INSET + Z-INDEX",
                            "text-[10px] leading-4 font-semibold tracking-wider text-zinc-400",
                        ),
                    ],
                ),
                // Top row: inset-0 m-auto centering + negative corner tag vs absolute + z-index inside flex row
                FuzzNode::row(
                    "w-full gap-4 justify-between",
                    vec![
                        FuzzNode::stack(
                            "relative w-[236px] h-[148px] rounded-xl bg-zinc-900 border border-zinc-700",
                            vec![
                                FuzzNode::box_with(
                                    "absolute left-2.5 top-2 text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                    FuzzNode::text(
                                        "INSET-0 M-AUTO",
                                        "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "absolute inset-0 m-auto w-[132px] h-[44px] rounded-lg bg-amber-500 border border-amber-200/80 flex items-center justify-center z-20",
                                    FuzzNode::text(
                                        "CENTERED AUTO",
                                        "text-[11px] leading-4 font-bold tracking-wider text-zinc-950",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "absolute -top-2.5 -right-2.5 px-2 py-0.5 rounded bg-red-600 border border-red-300/70 z-30",
                                    FuzzNode::text(
                                        "LIVE",
                                        "text-[10px] leading-4 font-bold tracking-wider text-white",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "absolute bottom-2.5 left-2.5 right-2.5 h-[24px] rounded bg-zinc-800 border border-zinc-600 flex items-center justify-center",
                                    FuzzNode::text(
                                        "LEFT + RIGHT STRETCH",
                                        "text-[10px] leading-4 font-semibold tracking-wider text-stone-300",
                                    ),
                                ),
                            ],
                        ),
                        FuzzNode::row(
                            "relative w-[236px] h-[148px] rounded-xl bg-zinc-900 border border-zinc-700 items-center justify-center px-3",
                            vec![
                                FuzzNode::box_with(
                                    "absolute top-2 right-2 px-2 py-0.5 rounded bg-amber-500",
                                    FuzzNode::text(
                                        "FLEX ABS",
                                        "text-[10px] leading-4 font-bold tracking-wider text-zinc-950",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "relative z-30 w-[68px] h-[68px] rounded-xl bg-amber-500 border-2 border-zinc-950 flex items-center justify-center",
                                    FuzzNode::text(
                                        "Z-30",
                                        "text-xs leading-4 font-bold text-zinc-950",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "relative z-20 -ml-4 w-[68px] h-[68px] rounded-xl bg-sky-500 border-2 border-zinc-950 flex items-center justify-center",
                                    FuzzNode::text(
                                        "Z-20",
                                        "text-xs leading-4 font-bold text-zinc-950",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "relative z-10 -ml-4 w-[68px] h-[68px] rounded-xl bg-red-600 border-2 border-zinc-950 flex items-center justify-center",
                                    FuzzNode::text(
                                        "Z-10",
                                        "text-xs leading-4 font-bold text-white",
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
                // Bottom row: relative (z-auto) over static sibling vs stacking context z-10 trapping z-50 under sibling z-20
                FuzzNode::row(
                    "w-full gap-4 justify-between",
                    vec![
                        FuzzNode::col(
                            "w-[172px] h-[132px] rounded-xl bg-stone-900 border border-stone-700 p-3",
                            vec![
                                FuzzNode::text(
                                    "REL VS STATIC",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-400",
                                ),
                                FuzzNode::box_with(
                                    "relative top-3 left-1 w-[104px] h-[38px] rounded-lg bg-sky-500 border border-sky-200/80 flex items-center justify-center",
                                    FuzzNode::text(
                                        "REL AUTO",
                                        "text-[10px] leading-4 font-bold tracking-wider text-zinc-950",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "-mt-3 ml-8 w-[104px] h-[38px] rounded-lg bg-zinc-700 border border-zinc-400/60 flex items-center justify-center",
                                    FuzzNode::text(
                                        "STATIC",
                                        "text-[10px] leading-4 font-bold tracking-wider text-white",
                                    ),
                                ),
                            ],
                        ),
                        FuzzNode::stack(
                            "relative w-[300px] h-[132px] rounded-xl bg-stone-900 border border-stone-700",
                            vec![
                                FuzzNode::stack(
                                    "relative z-10 w-[136px] h-[132px]",
                                    vec![
                                        FuzzNode::box_with(
                                            "absolute left-3 top-3 w-[112px] h-[36px] rounded-lg bg-zinc-800 border border-zinc-600 flex items-center justify-center",
                                            FuzzNode::text(
                                                "PARENT Z-10",
                                                "text-[10px] leading-4 font-bold tracking-wider text-zinc-300",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "absolute left-8 top-12 z-50 w-[124px] h-[48px] rounded-lg bg-amber-500 border-2 border-zinc-950 flex items-center justify-center",
                                            FuzzNode::text(
                                                "CHILD Z-50",
                                                "text-[11px] leading-4 font-bold tracking-wider text-zinc-950",
                                            ),
                                        ),
                                    ],
                                ),
                                FuzzNode::box_with(
                                    "absolute left-28 top-6 z-20 w-[112px] h-[74px] rounded-lg bg-sky-600 border-2 border-white/80 flex items-center justify-center",
                                    FuzzNode::text(
                                        "SIBLING Z-20",
                                        "text-[11px] leading-4 font-bold tracking-wider text-white",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "absolute right-2.5 inset-y-3 w-[54px] rounded-lg bg-zinc-800 border border-amber-400/70 flex items-center justify-center",
                                    FuzzNode::text(
                                        "Y-FILL",
                                        "text-[10px] leading-4 font-bold tracking-wider text-amber-300",
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "012-position-stacking-dispatch",
        wave: 4,
        mdn_property: "position",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/position",
        title: "Layered Dispatch Map & Card Stack (Auto-Margin Inset, Flex Absolute & Z-Trapping)",
        tested_classes: "relative absolute inset-0 m-auto -top-2.5 -right-2.5 inset-y-3 z-10 z-20 z-30 z-50 -ml-4 -mt-3",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 5 / Scene 013: MDN `grid-template-columns` (`repeat(auto-fit, minmax(...))`, `min-content`, bounded `minmax(40px, 180px)`, `grid-cols-subgrid`, and 7-track arbitrary template).
fn scene_013_grid_template_columns() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-4",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                FuzzNode::row(
                    "w-full items-center justify-between",
                    vec![
                        FuzzNode::text(
                            "BROADCAST MATRIX 05",
                            "text-xs leading-4 font-bold tracking-widest text-amber-400",
                        ),
                        FuzzNode::text(
                            "GRID-TEMPLATE-COLUMNS",
                            "text-[10px] leading-4 font-semibold tracking-wider text-zinc-400",
                        ),
                    ],
                ),
                // Panel A: repeat(auto-fit, minmax(100px, 1fr)) responsive 4-column track row
                FuzzNode::col(
                    "w-full h-[72px] rounded-xl bg-zinc-900 border border-zinc-700 p-2.5 gap-1.5 overflow-hidden",
                    vec![
                        FuzzNode::text(
                            "AUTO-FIT MINMAX(100PX, 1FR)",
                            "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                        ),
                        FuzzNode::grid(
                            "w-full grid-cols-[repeat(auto-fit,minmax(100px,1fr))] gap-2",
                            vec![
                                FuzzNode::box_with(
                                    "h-[28px] rounded-lg bg-amber-500/20 border border-amber-400/70 flex items-center justify-center",
                                    FuzzNode::text(
                                        "CH-01 LIVE",
                                        "text-[10px] leading-4 font-bold tracking-wider text-amber-300",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "h-[28px] rounded-lg bg-sky-500/20 border border-sky-400/70 flex items-center justify-center",
                                    FuzzNode::text(
                                        "CH-02 FEED",
                                        "text-[10px] leading-4 font-bold tracking-wider text-sky-300",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "h-[28px] rounded-lg bg-red-600/20 border border-red-400/70 flex items-center justify-center",
                                    FuzzNode::text(
                                        "CH-03 REC",
                                        "text-[10px] leading-4 font-bold tracking-wider text-red-300",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "h-[28px] rounded-lg bg-stone-700/60 border border-stone-500 flex items-center justify-center",
                                    FuzzNode::text(
                                        "CH-04 AUX",
                                        "text-[10px] leading-4 font-bold tracking-wider text-stone-200",
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
                // Middle Row: Panel B (min-content + bounded minmax maximization) & Panel C (grid-cols-subgrid)
                FuzzNode::row(
                    "w-full gap-3 justify-between",
                    vec![
                        FuzzNode::col(
                            "w-[238px] h-[130px] rounded-xl bg-stone-900 border border-stone-700 p-2.5 gap-2 overflow-hidden",
                            vec![
                                FuzzNode::text(
                                    "MIN-CONTENT + BOUNDED MINMAX",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-400",
                                ),
                                FuzzNode::grid(
                                    "w-full grid-cols-[min-content_minmax(40px,180px)_minmax(40px,180px)] gap-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "rounded-lg bg-amber-500/20 border border-amber-400/70 p-1.5",
                                            FuzzNode::text(
                                                "SIGNAL RELAY",
                                                "text-[10px] leading-4 font-bold text-amber-300",
                                            ),
                                        ),
                                        FuzzNode::col(
                                            "rounded-lg bg-sky-500/20 border border-sky-400/70 p-1.5 gap-0.5 justify-center",
                                            vec![
                                                FuzzNode::text(
                                                    "TX-A",
                                                    "text-[10px] leading-4 font-bold text-sky-200",
                                                ),
                                                FuzzNode::text(
                                                    "48 kHz",
                                                    "text-[10px] leading-4 text-zinc-300",
                                                ),
                                            ],
                                        ),
                                        FuzzNode::col(
                                            "rounded-lg bg-red-600/20 border border-red-400/70 p-1.5 gap-0.5 justify-center",
                                            vec![
                                                FuzzNode::text(
                                                    "TX-B",
                                                    "text-[10px] leading-4 font-bold text-red-200",
                                                ),
                                                FuzzNode::text(
                                                    "96 kHz",
                                                    "text-[10px] leading-4 text-zinc-300",
                                                ),
                                            ],
                                        ),
                                    ],
                                ),
                                FuzzNode::grid(
                                    "w-full grid-cols-[1fr_2fr] gap-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "rounded bg-zinc-800 border border-zinc-600 px-1.5 py-1",
                                            FuzzNode::text(
                                                "WEST LINK NODE",
                                                "text-[10px] leading-3 font-semibold text-stone-200",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "rounded bg-amber-500/25 border border-amber-400/60 px-1.5 py-1 flex items-center justify-center",
                                            FuzzNode::text(
                                                "2FR MAIN BUS",
                                                "text-[10px] leading-3 font-bold text-amber-200",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[238px] h-[130px] rounded-xl bg-stone-900 border border-stone-700 p-2.5 gap-2 overflow-hidden",
                            vec![
                                FuzzNode::text(
                                    "SUBGRID TRACK ALIGNMENT",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-400",
                                ),
                                FuzzNode::grid(
                                    "w-full grid-cols-[44px_1fr_58px] gap-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "rounded bg-zinc-800 px-1.5 py-1",
                                            FuzzNode::text(
                                                "ID",
                                                "text-[10px] leading-3 font-bold text-zinc-400",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "rounded bg-zinc-800 px-1.5 py-1",
                                            FuzzNode::text(
                                                "ROUTE",
                                                "text-[10px] leading-3 font-bold text-zinc-400",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "rounded bg-zinc-800 px-1.5 py-1",
                                            FuzzNode::text(
                                                "RATE",
                                                "text-[10px] leading-3 font-bold text-zinc-400",
                                            ),
                                        ),
                                        FuzzNode::grid(
                                            "col-span-3 grid-cols-subgrid items-center rounded-lg bg-zinc-800/80 border border-amber-400/50 py-1",
                                            vec![
                                                FuzzNode::box_with(
                                                    "px-1.5",
                                                    FuzzNode::text(
                                                        "A-09",
                                                        "text-[10px] leading-4 font-bold text-amber-300",
                                                    ),
                                                ),
                                                FuzzNode::box_with(
                                                    "px-1.5",
                                                    FuzzNode::text(
                                                        "NORTH UPLINK",
                                                        "text-[10px] leading-4 font-semibold text-white",
                                                    ),
                                                ),
                                                FuzzNode::box_with(
                                                    "px-1.5",
                                                    FuzzNode::text(
                                                        "48 MB",
                                                        "text-[10px] leading-4 font-bold text-sky-300",
                                                    ),
                                                ),
                                            ],
                                        ),
                                        FuzzNode::grid(
                                            "col-span-3 grid-cols-subgrid items-center rounded-lg bg-zinc-800/80 border border-sky-400/50 py-1",
                                            vec![
                                                FuzzNode::box_with(
                                                    "px-1.5",
                                                    FuzzNode::text(
                                                        "B-14",
                                                        "text-[10px] leading-4 font-bold text-sky-300",
                                                    ),
                                                ),
                                                FuzzNode::box_with(
                                                    "px-1.5",
                                                    FuzzNode::text(
                                                        "COAST FEED",
                                                        "text-[10px] leading-4 font-semibold text-white",
                                                    ),
                                                ),
                                                FuzzNode::box_with(
                                                    "px-1.5",
                                                    FuzzNode::text(
                                                        "64 MB",
                                                        "text-[10px] leading-4 font-bold text-amber-300",
                                                    ),
                                                ),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Panel D: 7-track custom template exceeding MAX_GRID_TRACKS = 6
                FuzzNode::col(
                    "w-full h-[72px] rounded-xl bg-zinc-900 border border-zinc-700 p-2.5 gap-1.5 overflow-hidden",
                    vec![
                        FuzzNode::text(
                            "7-TRACK SCHEDULE (52PX + REPEAT(6, MINMAX(0, 1FR)))",
                            "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                        ),
                        FuzzNode::grid(
                            "w-full grid-cols-[52px_repeat(6,minmax(0,1fr))] gap-1.5",
                            vec![
                                FuzzNode::box_with(
                                    "h-[28px] rounded bg-zinc-800 border border-zinc-600 flex items-center justify-center",
                                    FuzzNode::text(
                                        "UTC",
                                        "text-[10px] leading-4 font-bold text-zinc-300",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "h-[28px] rounded bg-amber-500 flex items-center justify-center",
                                    FuzzNode::text(
                                        "MON",
                                        "text-[10px] leading-4 font-bold text-zinc-950",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "h-[28px] rounded bg-sky-500 flex items-center justify-center",
                                    FuzzNode::text(
                                        "TUE",
                                        "text-[10px] leading-4 font-bold text-zinc-950",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "h-[28px] rounded bg-zinc-800 border border-zinc-600 flex items-center justify-center",
                                    FuzzNode::text(
                                        "WED",
                                        "text-[10px] leading-4 font-bold text-stone-200",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "h-[28px] rounded bg-red-600 flex items-center justify-center",
                                    FuzzNode::text(
                                        "THU",
                                        "text-[10px] leading-4 font-bold text-white",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "h-[28px] rounded bg-sky-600 flex items-center justify-center",
                                    FuzzNode::text(
                                        "FRI",
                                        "text-[10px] leading-4 font-bold text-white",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "h-[28px] rounded bg-amber-400 flex items-center justify-center",
                                    FuzzNode::text(
                                        "SAT",
                                        "text-[10px] leading-4 font-bold text-zinc-950",
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "013-grid-template-columns-broadcast-console",
        wave: 5,
        mdn_property: "grid-template-columns",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/grid-template-columns",
        title: "Broadcast Schedule & Subgrid Console (Auto-Fit, MinMax, Subgrid & 7-Track)",
        tested_classes: "grid-cols-[repeat(auto-fit,minmax(100px,1fr))] grid-cols-[min-content_minmax(40px,180px)_minmax(40px,180px)] grid-cols-[1fr_2fr] grid-cols-subgrid col-span-3 grid-cols-[52px_repeat(6,minmax(0,1fr))]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 5 / Scene 014: MDN `flex-wrap` (`basis-[calc(...)]`, `order-*`, `flex-wrap-reverse`, `content-between`, `ml-auto`, `flex-col flex-wrap`, `min-width: auto`, and `[flex-wrap:wrap]`).
fn scene_014_flex_wrap() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-4",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                FuzzNode::row(
                    "w-full items-center justify-between",
                    vec![
                        FuzzNode::text(
                            "SIGNAL PATCHBAY 05",
                            "text-xs leading-4 font-bold tracking-widest text-amber-400",
                        ),
                        FuzzNode::text(
                            "FLEX-WRAP + BASIS + ORDER",
                            "text-[10px] leading-4 font-semibold tracking-wider text-zinc-400",
                        ),
                    ],
                ),
                // Top row: Calc basis + order remap vs Wrap-reverse + content-between + ml-auto
                FuzzNode::row(
                    "w-full gap-3 justify-between",
                    vec![
                        FuzzNode::col(
                            "w-[238px] h-[144px] rounded-xl bg-zinc-900 border border-zinc-700 p-2.5 gap-2 overflow-hidden",
                            vec![
                                FuzzNode::text(
                                    "CALC BASIS + ORDER REMAP",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::row(
                                    "w-full flex-wrap gap-2",
                                    vec![
                                        FuzzNode::box_with(
                                            "order-3 basis-[calc(50%-4px)] h-[44px] rounded-lg bg-red-600/25 border border-red-400/70 flex items-center justify-center",
                                            FuzzNode::text(
                                                "03 GAIN",
                                                "text-[11px] leading-4 font-bold text-red-200",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "order-1 basis-[calc(50%-4px)] h-[44px] rounded-lg bg-amber-500/25 border border-amber-400/80 flex items-center justify-center",
                                            FuzzNode::text(
                                                "01 SYNC",
                                                "text-[11px] leading-4 font-bold text-amber-200",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "order-4 basis-[calc(50%-4px)] h-[44px] rounded-lg bg-stone-700/70 border border-stone-500 flex items-center justify-center",
                                            FuzzNode::text(
                                                "04 LIMIT",
                                                "text-[11px] leading-4 font-bold text-stone-200",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "order-2 basis-[calc(50%-4px)] h-[44px] rounded-lg bg-sky-500/25 border border-sky-400/80 flex items-center justify-center",
                                            FuzzNode::text(
                                                "02 FILTER",
                                                "text-[11px] leading-4 font-bold text-sky-200",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[238px] h-[144px] rounded-xl bg-zinc-900 border border-zinc-700 p-2.5 gap-2 overflow-hidden",
                            vec![
                                FuzzNode::text(
                                    "WRAP-REVERSE + ML-AUTO",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::row(
                                    "w-full h-[98px] flex-wrap-reverse content-between items-end gap-x-2 gap-y-1.5 rounded-lg bg-zinc-950/70 p-2 border border-zinc-800",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[56px] h-[28px] rounded bg-amber-500 flex items-center justify-center",
                                            FuzzNode::text(
                                                "A1",
                                                "text-[10px] leading-4 font-bold text-zinc-950",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[62px] h-[36px] rounded bg-sky-500 flex items-center justify-center",
                                            FuzzNode::text(
                                                "B2",
                                                "text-[10px] leading-4 font-bold text-zinc-950",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[56px] h-[24px] rounded bg-red-600 flex items-center justify-center",
                                            FuzzNode::text(
                                                "C3",
                                                "text-[10px] leading-4 font-bold text-white",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[58px] h-[28px] rounded bg-stone-300 flex items-center justify-center",
                                            FuzzNode::text(
                                                "D4",
                                                "text-[10px] leading-4 font-bold text-zinc-950",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "ml-auto w-[58px] h-[28px] rounded bg-amber-300 flex items-center justify-center",
                                            FuzzNode::text(
                                                "E5 AUTO",
                                                "text-[10px] leading-4 font-bold text-zinc-950",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Bottom row: Column wrap vs Min-width:auto shrink floor + arbitrary [flex-wrap:wrap]
                FuzzNode::row(
                    "w-full gap-3 justify-between",
                    vec![
                        FuzzNode::col(
                            "w-[238px] h-[144px] rounded-xl bg-stone-900 border border-stone-700 p-2.5 gap-2 overflow-hidden",
                            vec![
                                FuzzNode::text(
                                    "FLEX-COL FLEX-WRAP",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-400",
                                ),
                                FuzzNode::col(
                                    "w-full h-[98px] flex-wrap content-start gap-2 rounded-lg bg-zinc-950/70 p-2 border border-zinc-800",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[88px] h-[20px] rounded bg-amber-500 flex items-center justify-center",
                                            FuzzNode::text(
                                                "TX-1",
                                                "text-[10px] leading-4 font-bold text-zinc-950",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[88px] h-[20px] rounded bg-sky-500 flex items-center justify-center",
                                            FuzzNode::text(
                                                "TX-2",
                                                "text-[10px] leading-4 font-bold text-zinc-950",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[88px] h-[20px] rounded bg-red-600 flex items-center justify-center",
                                            FuzzNode::text(
                                                "TX-3",
                                                "text-[10px] leading-4 font-bold text-white",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[88px] h-[20px] rounded bg-stone-300 flex items-center justify-center",
                                            FuzzNode::text(
                                                "TX-4",
                                                "text-[10px] leading-4 font-bold text-zinc-950",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[88px] h-[20px] rounded bg-amber-300 flex items-center justify-center",
                                            FuzzNode::text(
                                                "TX-5",
                                                "text-[10px] leading-4 font-bold text-zinc-950",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[238px] h-[144px] rounded-xl bg-stone-900 border border-stone-700 p-2.5 gap-2 overflow-hidden",
                            vec![
                                FuzzNode::text(
                                    "MIN-W AUTO & [FLEX-WRAP:WRAP]",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-400",
                                ),
                                FuzzNode::row(
                                    "w-full h-[30px] flex-nowrap gap-2 overflow-hidden rounded bg-zinc-950/70 p-1 border border-zinc-800",
                                    vec![
                                        FuzzNode::box_with(
                                            "px-2 rounded bg-amber-500 flex items-center",
                                            FuzzNode::text(
                                                "CALIBRATION",
                                                "text-[10px] leading-4 font-bold text-zinc-950",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[154px] shrink-0 rounded bg-zinc-800 border border-zinc-600 flex items-center justify-center",
                                            FuzzNode::text(
                                                "FIXED 154PX",
                                                "text-[10px] leading-4 font-bold text-stone-200",
                                            ),
                                        ),
                                    ],
                                ),
                                FuzzNode::row(
                                    "w-full [flex-wrap:wrap] gap-1.5 rounded bg-zinc-950/70 p-1.5 border border-zinc-800",
                                    vec![
                                        FuzzNode::box_with(
                                            "basis-[84px] grow h-[22px] rounded bg-sky-500 flex items-center justify-center",
                                            FuzzNode::text(
                                                "P1 GROW",
                                                "text-[10px] leading-4 font-bold text-zinc-950",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "basis-[84px] grow h-[22px] rounded bg-red-600 flex items-center justify-center",
                                            FuzzNode::text(
                                                "P2 GROW",
                                                "text-[10px] leading-4 font-bold text-white",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "basis-[84px] grow h-[22px] rounded bg-amber-400 flex items-center justify-center",
                                            FuzzNode::text(
                                                "P3 FULL",
                                                "text-[10px] leading-4 font-bold text-zinc-950",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "014-flex-wrap-signal-patchbay",
        wave: 5,
        mdn_property: "flex-wrap",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/flex-wrap",
        title: "Signal Patchbay & Chip Rail (Calc Basis, Wrap-Reverse, Auto-Margin & Col-Wrap)",
        tested_classes: "flex-wrap flex-wrap-reverse [flex-wrap:wrap] basis-[calc(50%-4px)] basis-[84px] grow shrink-0 order-1 order-2 order-3 order-4 content-between content-start ml-auto",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 5 / Scene 015: MDN `aspect-ratio` (arbitrary `[aspect-ratio:...]`, spaced `aspect-[4_/_3]`, transferred `max-h`/`min-h`, content-based automatic min-height, `box-content`, and replaced `<img>` intrinsic ratio + `object-cover`).
fn scene_015_aspect_ratio() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-4",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                FuzzNode::row(
                    "w-full items-center justify-between",
                    vec![
                        FuzzNode::text(
                            "VIEWFINDER SHEET 05",
                            "text-xs leading-4 font-bold tracking-widest text-amber-400",
                        ),
                        FuzzNode::text(
                            "ASPECT-RATIO + OBJECT-FIT",
                            "text-[10px] leading-4 font-semibold tracking-wider text-zinc-400",
                        ),
                    ],
                ),
                // Top row: Arbitrary [aspect-ratio:2/1] + aspect-[4_/_3] vs Transferred max-h & min-h
                FuzzNode::row(
                    "w-full gap-3 justify-between",
                    vec![
                        FuzzNode::col(
                            "w-[238px] h-[142px] rounded-xl bg-zinc-900 border border-zinc-700 p-2.5 gap-2 overflow-hidden",
                            vec![
                                FuzzNode::text(
                                    "ARBITRARY & SPACED RATIO",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::row(
                                    "w-full gap-3 items-start",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[116px] [aspect-ratio:2/1] rounded-lg bg-amber-500/20 border-2 border-amber-400 flex items-center justify-center",
                                            FuzzNode::text(
                                                "2/1 PROP",
                                                "text-[10px] leading-4 font-bold text-amber-200",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[84px] aspect-[4_/_3] rounded-lg bg-sky-500/20 border-2 border-sky-400 flex items-center justify-center",
                                            FuzzNode::text(
                                                "4 / 3",
                                                "text-[10px] leading-4 font-bold text-sky-200",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[238px] h-[142px] rounded-xl bg-zinc-900 border border-zinc-700 p-2.5 gap-2 overflow-hidden",
                            vec![
                                FuzzNode::text(
                                    "TRANSFERRED MAX-H & MIN-H",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::col(
                                    "w-full gap-2 items-start",
                                    vec![
                                        FuzzNode::studio_image(
                                            "aspect-video max-w-[200px] max-h-[48px] object-cover rounded-lg border border-amber-400/80",
                                        ),
                                        FuzzNode::box_with(
                                            "min-h-[42px] aspect-[2/1] rounded-lg bg-red-600/25 border-2 border-red-400 px-2 flex items-center justify-center",
                                            FuzzNode::text(
                                                "MIN-H 2:1",
                                                "text-[10px] leading-4 font-bold text-red-200",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Bottom row: Content min-height expansion, box-content ratio, and replaced img auto + cover rounded
                FuzzNode::row(
                    "w-full gap-3 justify-between",
                    vec![
                        FuzzNode::col(
                            "w-[152px] h-[146px] rounded-xl bg-stone-900 border border-stone-700 p-2.5 gap-2 overflow-hidden",
                            vec![
                                FuzzNode::text(
                                    "CONTENT MIN-H",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-400",
                                ),
                                FuzzNode::box_with(
                                    "w-[130px] aspect-[3/1] rounded-lg bg-amber-500/20 border-2 border-amber-400 p-1.5",
                                    FuzzNode::col(
                                        "gap-0.5",
                                        vec![
                                            FuzzNode::text(
                                                "FRAME 24FPS",
                                                "text-[10px] leading-4 font-bold text-amber-200",
                                            ),
                                            FuzzNode::text(
                                                "SHUTTER 1/48",
                                                "text-[10px] leading-4 font-semibold text-white",
                                            ),
                                            FuzzNode::text(
                                                "ISO 800 LOG",
                                                "text-[10px] leading-4 text-stone-300",
                                            ),
                                        ],
                                    ),
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[152px] h-[146px] rounded-xl bg-stone-900 border border-stone-700 p-2.5 gap-2 overflow-hidden",
                            vec![
                                FuzzNode::text(
                                    "BOX-CONTENT 2:1",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-400",
                                ),
                                FuzzNode::box_with(
                                    "box-content w-[84px] aspect-[2/1] p-3 border-4 border-sky-400 rounded-lg bg-sky-500/20 flex items-center justify-center",
                                    FuzzNode::text(
                                        "84x42 +32",
                                        "text-[10px] leading-4 font-bold text-sky-200",
                                    ),
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[160px] h-[146px] rounded-xl bg-stone-900 border border-stone-700 p-2.5 gap-2 overflow-hidden",
                            vec![
                                FuzzNode::text(
                                    "IMG AUTO & COVER",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-400",
                                ),
                                FuzzNode::row(
                                    "w-full gap-2 items-start",
                                    vec![
                                        FuzzNode::studio_image(
                                            "w-[66px] rounded-lg border border-stone-400",
                                        ),
                                        FuzzNode::studio_image(
                                            "w-[62px] aspect-square object-cover rounded-2xl border border-amber-400",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "015-aspect-ratio-viewfinder-sheet",
        wave: 5,
        mdn_property: "aspect-ratio",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/aspect-ratio",
        title: "Cinema Frame & Viewfinder Sheet (Transferred Min/Max, Box-Content & Object-Fit)",
        tested_classes: "[aspect-ratio:2/1] aspect-[4_/_3] aspect-video aspect-square aspect-[2/1] aspect-[3/1] max-h-[48px] min-h-[42px] box-content object-cover rounded-2xl",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 6 / Scene 016: MDN `background-clip` (vertical & radial `bg-clip-text`, container
/// `bg-clip-text`, `bg-clip-border` vs `bg-clip-padding` vs `bg-clip-content` + `bg-origin-border`,
/// and arbitrary `[background-clip:content-box]`).
fn scene_016_background_clip() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-4",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                // Header
                FuzzNode::row(
                    "w-full h-[20px] items-center justify-between",
                    vec![
                        FuzzNode::text(
                            "FOUNDRY 016 / BG-CLIP",
                            "text-[11px] leading-4 font-bold tracking-wider text-amber-300",
                        ),
                        FuzzNode::text(
                            "BORDER / PADDING / CONTENT / TEXT",
                            "text-[10px] leading-4 font-medium text-zinc-400",
                        ),
                    ],
                ),
                // Top row: bg-clip-text (vertical/radial direct vs container-inherited + horizontal)
                FuzzNode::row(
                    "w-full h-[144px] gap-3 justify-between",
                    vec![
                        FuzzNode::col(
                            "w-[238px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-3 justify-between overflow-hidden",
                            vec![
                                FuzzNode::text(
                                    "VERTICAL & RADIAL TEXT CLIP",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::text(
                                    "KINETIC",
                                    "text-[42px] leading-none font-bold bg-linear-to-b from-amber-200 via-orange-500 to-rose-600 bg-clip-text text-transparent",
                                ),
                                FuzzNode::text(
                                    "RADIAL SPECIMEN",
                                    "text-[18px] leading-6 font-bold bg-radial from-amber-200 via-sky-400 to-rose-600 bg-clip-text text-transparent",
                                ),
                                FuzzNode::text(
                                    "bg-linear-to-b + bg-radial",
                                    "text-[10px] leading-4 text-zinc-500",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[238px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-3 justify-between overflow-hidden",
                            vec![
                                FuzzNode::text(
                                    "CONTAINER vs DIRECT CLIP-TEXT",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                // Standard Tailwind container bg-clip-text wrapping transparent text
                                FuzzNode::box_with(
                                    "bg-linear-to-r from-sky-300 via-amber-300 to-rose-500 bg-clip-text",
                                    FuzzNode::text(
                                        "CASCADE",
                                        "text-[34px] leading-none font-bold text-transparent",
                                    ),
                                ),
                                FuzzNode::text(
                                    "HORIZONTAL",
                                    "text-[22px] leading-7 font-bold bg-linear-to-r from-sky-300 via-amber-300 to-rose-500 bg-clip-text text-transparent",
                                ),
                                FuzzNode::text(
                                    "parent bg-clip-text vs leaf",
                                    "text-[10px] leading-4 text-zinc-500",
                                ),
                            ],
                        ),
                    ],
                ),
                // Bottom row: 4 box-area clip proof tiles with thick translucent dashed borders + p-3
                FuzzNode::grid(
                    "w-full h-[144px] grid-cols-4 gap-2.5",
                    vec![
                        FuzzNode::col(
                            "h-full rounded-2xl bg-sky-600 bg-clip-border border-8 border-dashed border-amber-300/60 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "CLIP BORDER",
                                    "text-[10px] leading-4 font-bold text-white",
                                ),
                                FuzzNode::text(
                                    "Under dashes",
                                    "text-[10px] leading-4 text-sky-100",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "h-full rounded-2xl bg-sky-600 bg-clip-padding border-8 border-dashed border-amber-300/60 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "CLIP PAD",
                                    "text-[10px] leading-4 font-bold text-white",
                                ),
                                FuzzNode::text(
                                    "Stops inside",
                                    "text-[10px] leading-4 text-sky-100",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "h-full rounded-2xl bg-linear-to-br from-amber-400 to-rose-600 bg-origin-border bg-clip-content border-8 border-dashed border-sky-300/60 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "CLIP CONT",
                                    "text-[10px] leading-4 font-bold text-zinc-950",
                                ),
                                FuzzNode::text(
                                    "Origin border",
                                    "text-[10px] leading-4 font-semibold text-zinc-950",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "h-full rounded-2xl bg-rose-600 [background-clip:content-box] border-8 border-dashed border-amber-300/60 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "ARB CLIP",
                                    "text-[10px] leading-4 font-bold text-white",
                                ),
                                FuzzNode::text(
                                    "[content-box]",
                                    "text-[10px] leading-4 text-rose-100",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "016-background-clip-print-specimen",
        wave: 6,
        mdn_property: "background-clip",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/background-clip",
        title: "Type Foundry Print Specimen (Gradient Text, Container Clip & Box Areas)",
        tested_classes: "bg-clip-text bg-linear-to-b bg-radial bg-linear-to-r bg-clip-border bg-clip-padding bg-clip-content bg-origin-border [background-clip:content-box] border-8 border-dashed",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 6 / Scene 017: MDN `background-blend-mode` (atomic gradient blends, multi-layer comma
/// blend stack, data-URI PNG tile blend + `rounded-2xl`, translucent alpha blend + `bg-clip-padding`,
/// and arbitrary `[background-blend-mode:color-dodge]`).
fn scene_017_background_blend_mode() -> FuzzScene {
    let swatch_label = |title: &'static str, sub: &'static str| {
        FuzzNode::col(
            "rounded-lg bg-zinc-950/75 px-2 py-1 gap-0.5",
            vec![
                FuzzNode::text(title, "text-[10px] leading-3 font-bold text-white"),
                FuzzNode::text(sub, "text-[9px] leading-3 text-stone-300"),
            ],
        )
    };

    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-stone-950 p-4",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                // Header
                FuzzNode::row(
                    "w-full h-[20px] items-center justify-between",
                    vec![
                        FuzzNode::text(
                            "DARKROOM 017 / BG-BLEND-MODE",
                            "text-[11px] leading-4 font-bold tracking-wider text-amber-300",
                        ),
                        FuzzNode::text(
                            "8 EXPOSURE GELS & LAYERS",
                            "text-[10px] leading-4 font-medium text-stone-400",
                        ),
                    ],
                ),
                // Row 1: 4 atomic bg-blend-* gel swatches
                FuzzNode::grid(
                    "w-full h-[144px] grid-cols-4 gap-2.5",
                    vec![
                        FuzzNode::col(
                            "h-full rounded-xl bg-amber-400 bg-linear-to-br from-sky-500 to-rose-600 bg-blend-multiply border border-stone-700 p-2 justify-end",
                            vec![swatch_label("MULTIPLY", "amber + linear")],
                        ),
                        FuzzNode::col(
                            "h-full rounded-xl bg-sky-700 bg-radial from-amber-300 to-zinc-950 bg-blend-screen border border-stone-700 p-2 justify-end",
                            vec![swatch_label("SCREEN", "sky + radial")],
                        ),
                        FuzzNode::col(
                            "h-full rounded-xl bg-rose-500 bg-conic from-amber-200 via-sky-500 to-amber-200 bg-blend-overlay border border-stone-700 p-2 justify-end",
                            vec![swatch_label("OVERLAY", "rose + conic")],
                        ),
                        FuzzNode::col(
                            "h-full rounded-xl bg-sky-400 bg-linear-to-r from-amber-300 to-rose-600 bg-blend-difference border border-stone-700 p-2 justify-end",
                            vec![swatch_label("DIFFERENCE", "sky + linear")],
                        ),
                    ],
                ),
                // Row 2: Multi-layer comma blend, URL tile blend + rounded-2xl, alpha + clip-padding, arbitrary dodge
                FuzzNode::grid(
                    "w-full h-[144px] grid-cols-4 gap-2.5",
                    vec![
                        FuzzNode::col(
                            "h-full rounded-xl bg-stone-900 bg-[radial-gradient(circle_at_30%_35%,#f59e0b,transparent_68%),linear-gradient(135deg,#0284c7,#e11d48)] [background-blend-mode:screen,multiply] border border-stone-700 p-2 justify-end",
                            vec![swatch_label("MULTI-LAYER", "screen,multiply")],
                        ),
                        FuzzNode::col(
                            "h-full rounded-2xl bg-amber-400 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABgAAAAYCAYAAADgdz34AAAAN0lEQVR42mP4vV/lPymYb+lLkjDDqAWjFoxaMGoBERZ8sY/7Twr++vULSXjUglELRi0YtYAIDAB8O7ErMdKprgAAAABJRU5ErkJggg==')] bg-size-[24px_24px] bg-repeat bg-blend-multiply border border-stone-600 p-2 justify-end",
                            vec![swatch_label("URL TILE", "24px + multiply")],
                        ),
                        FuzzNode::col(
                            "h-full rounded-xl bg-amber-400/60 bg-linear-to-r from-sky-500/80 to-rose-500/80 bg-blend-hard-light bg-clip-padding border-4 border-dashed border-stone-200/50 p-2 justify-end",
                            vec![swatch_label("ALPHA CLIP", "hard-light /60")],
                        ),
                        FuzzNode::col(
                            "h-full rounded-xl bg-amber-600 bg-linear-to-tr from-zinc-900 via-sky-500 to-amber-200 [background-blend-mode:color-dodge] border border-stone-700 p-2 justify-end",
                            vec![swatch_label("ARB DODGE", "[color-dodge]")],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "017-background-blend-mode-darkroom-proof",
        wave: 6,
        mdn_property: "background-blend-mode",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/background-blend-mode",
        title: "Darkroom Exposure & Gel Proof (Gradients, Multi-Layer, URL Pattern & Alpha)",
        tested_classes: "bg-blend-multiply bg-blend-screen bg-blend-overlay bg-blend-difference bg-blend-hard-light [background-blend-mode:screen,multiply] [background-blend-mode:color-dodge] bg-[url(data:...)] bg-size-[24px_24px]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 6 / Scene 018: MDN `text-shadow` (Tailwind v4.1 preset scale + tints, stacked multi-layer
/// arbitrary shadow, inherited container shadow + `text-shadow-none`, omitted-color `currentColor`,
/// arbitrary `[text-shadow:...]`, and high-blur tracked halo).
fn scene_018_text_shadow() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-4",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                // Header
                FuzzNode::row(
                    "w-full h-[20px] items-center justify-between",
                    vec![
                        FuzzNode::text(
                            "MARQUEE 018 / TEXT-SHADOW",
                            "text-[11px] leading-4 font-bold tracking-wider text-amber-300",
                        ),
                        FuzzNode::text(
                            "PRESETS / MULTI-LAYER / INHERIT / BLUR",
                            "text-[10px] leading-4 font-medium text-zinc-400",
                        ),
                    ],
                ),
                // Row 1: Warm paper preset scale vs dark extruded multi-layer arbitrary stack
                FuzzNode::row(
                    "w-full h-[144px] gap-3 justify-between",
                    vec![
                        FuzzNode::col(
                            "w-[238px] h-full rounded-2xl bg-stone-100 border border-stone-300 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "TW v4.1 PRESETS & TINTS",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::text(
                                    "MATINEE",
                                    "text-[28px] leading-8 font-bold text-stone-900 text-shadow-lg text-shadow-amber-500/80",
                                ),
                                FuzzNode::text(
                                    "BALCONY ROW B",
                                    "text-[13px] leading-5 font-bold text-stone-800 text-shadow-md text-shadow-sky-500/75",
                                ),
                                FuzzNode::text(
                                    "ADMIT ONE / 1PX SHARP",
                                    "text-[11px] leading-4 font-semibold text-stone-700 text-shadow-2xs text-shadow-stone-950/60",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[238px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "3-LAYER STACKED ARBITRARY",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::text(
                                    "CINEMA",
                                    "text-[36px] leading-10 font-bold text-amber-100 text-shadow-[2px_2px_0px_#d97706,4px_4px_0px_#0284c7,6px_6px_8px_rgba(0,0,0,0.85)]",
                                ),
                                FuzzNode::text(
                                    "2px amber + 4px sky + 8px blur",
                                    "text-[10px] leading-4 text-zinc-400",
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Inherited container shadow, currentColor omitted color + [text-shadow:...], tracked high-blur halo
                FuzzNode::row(
                    "w-full h-[144px] gap-2.5 justify-between",
                    vec![
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-3 justify-between text-shadow-lg text-shadow-amber-400",
                            vec![
                                FuzzNode::text(
                                    "INHERITED SHADOW",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400 text-shadow-none",
                                ),
                                FuzzNode::text(
                                    "GRAND",
                                    "text-[26px] leading-7 font-bold text-white",
                                ),
                                FuzzNode::text(
                                    "ORCHESTRA",
                                    "text-[12px] leading-4 font-semibold text-amber-200",
                                ),
                                FuzzNode::text(
                                    "from parent col",
                                    "text-[10px] leading-4 text-zinc-400 text-shadow-none",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[162px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "CURRENTCOLOR + [PROP]",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::text(
                                    "EMBER",
                                    "text-[24px] leading-7 font-bold text-amber-400 text-shadow-[0px_4px_6px]",
                                ),
                                FuzzNode::text(
                                    "BEACON",
                                    "text-[20px] leading-6 font-bold text-white [text-shadow:0_0_10px_#38bdf8,0_2px_0_#0f172a]",
                                ),
                                FuzzNode::text(
                                    "omitted color vs [prop]",
                                    "text-[10px] leading-4 text-zinc-400",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[150px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "TRACKED 14PX HALO",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::text(
                                    "NOIR",
                                    "text-[28px] leading-8 font-bold tracking-wider text-rose-100 text-shadow-[0_0_14px_#f43f5e]",
                                ),
                                FuzzNode::text(
                                    "OPENING NIGHT",
                                    "text-[10px] leading-4 font-semibold text-zinc-400",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "018-text-shadow-marquee-board",
        wave: 6,
        mdn_property: "text-shadow",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/text-shadow",
        title: "Theater Marquee & Letterpress Spec (Presets, Multi-Layer, Inheritance & CurrentColor)",
        tested_classes: "text-shadow-lg text-shadow-md text-shadow-2xs text-shadow-none text-shadow-amber-500/80 text-shadow-[2px_2px_0px_#d97706,4px_4px_0px_#0284c7,6px_6px_8px_rgba(0,0,0,0.85)] text-shadow-[0px_4px_6px] [text-shadow:0_0_10px_#38bdf8,0_2px_0_#0f172a]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 7 / Scene 019: MDN `text-decoration` (wavy/double/dotted/dashed styles, `underline-offset`,
/// negative offset, `decoration-from-font`, descender skip-ink, `overline`, shorthand
/// `[text-decoration:...]`, `[text-decoration-skip-ink:none]`, Tailwind v4 `line-through underline`
/// cascade vs ISS bitflag OR, multi-line underline, and parent container decoration propagation).
fn scene_019_text_decoration() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-stone-950 p-4",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                // Header
                FuzzNode::row(
                    "w-full h-[20px] items-center justify-between",
                    vec![
                        FuzzNode::text(
                            "PROOF 019 / TEXT-DECORATION",
                            "text-[11px] leading-4 font-bold tracking-wider text-amber-300",
                        ),
                        FuzzNode::text(
                            "WAVY / DOUBLE / OFFSET / SKIP-INK / SHORTHAND",
                            "text-[10px] leading-4 font-medium text-stone-400",
                        ),
                    ],
                ),
                // Row 1: Warm archival paper proof card vs dark ink descenders/from-font/overline card
                FuzzNode::row(
                    "w-full h-[146px] gap-3 justify-between",
                    vec![
                        FuzzNode::col(
                            "w-[238px] h-full rounded-2xl bg-stone-100 border border-stone-300 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "STYLE & OFFSET MATRIX",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::text(
                                    "Spelling wavy err",
                                    "text-[17px] leading-6 font-semibold text-stone-900 underline decoration-wavy decoration-rose-600 decoration-2 underline-offset-4",
                                ),
                                FuzzNode::text(
                                    "Double archival rule",
                                    "text-[16px] leading-6 font-semibold text-stone-900 underline decoration-double decoration-sky-700 decoration-2 underline-offset-2",
                                ),
                                FuzzNode::text(
                                    "Dotted [3px] rule",
                                    "text-[15px] leading-6 font-medium text-stone-800 underline decoration-dotted decoration-amber-600 decoration-[3px] underline-offset-4",
                                ),
                                FuzzNode::text(
                                    "Revised price $48.00",
                                    "text-[13px] leading-5 font-semibold text-stone-700 line-through decoration-dashed decoration-rose-600 decoration-2",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[238px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "SKIP-INK, FROM-FONT & OVERLINE",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::text(
                                    "typography gjpqy",
                                    "text-[23px] leading-8 font-bold text-white underline decoration-amber-400 decoration-from-font underline-offset-2",
                                ),
                                FuzzNode::text(
                                    "OVERLINE HEADER",
                                    "text-[14px] leading-5 font-bold tracking-wide text-sky-300 overline decoration-sky-400 decoration-2",
                                ),
                                FuzzNode::text(
                                    "negative offset -2",
                                    "text-[15px] leading-6 font-semibold text-amber-200 underline decoration-rose-500 decoration-2 -underline-offset-2",
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Shorthand [text-decoration:...], cascade vs bitflag + multiline, propagated parent underline
                FuzzNode::row(
                    "w-full h-[142px] gap-2.5 justify-between",
                    vec![
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "SHORTHAND [PROP]",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::text(
                                    "DUAL RULE",
                                    "text-[18px] leading-6 font-bold text-white [text-decoration:underline_overline_dotted_#38bdf8_2px]",
                                ),
                                FuzzNode::text(
                                    "skip-ink:none gpy",
                                    "text-[14px] leading-5 font-semibold text-amber-300 underline decoration-rose-500 decoration-2 [text-decoration-skip-ink:none]",
                                ),
                                FuzzNode::text(
                                    "[text-decoration:...]",
                                    "text-[10px] leading-4 text-zinc-500",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[154px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "CASCADE & WRAP",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::text(
                                    "Override test",
                                    "text-[15px] leading-5 font-semibold text-white line-through underline decoration-amber-400 decoration-2",
                                ),
                                FuzzNode::text(
                                    "Wrapped two-line proof note under ink",
                                    "text-[11px] leading-4 text-zinc-200 underline decoration-sky-400 decoration-1 underline-offset-2",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-3 justify-between underline decoration-amber-400 decoration-2 underline-offset-2",
                            vec![
                                FuzzNode::text(
                                    "PARENT UNDERLINE",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::text(
                                    "Propagated ink",
                                    "text-[15px] leading-5 font-semibold text-white",
                                ),
                                FuzzNode::text(
                                    "Second descendant",
                                    "text-[12px] leading-4 text-sky-200",
                                ),
                                FuzzNode::text(
                                    "from parent col",
                                    "text-[10px] leading-4 text-zinc-400",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "019-text-decoration-proofing-desk",
        wave: 7,
        mdn_property: "text-decoration",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/text-decoration",
        title: "Editorial Proofing Desk (Wavy, Double, Dotted, Offset, Thickness, Shorthand & Skip-Ink)",
        tested_classes: "underline overline line-through decoration-wavy decoration-double decoration-dotted decoration-dashed decoration-from-font decoration-[3px] underline-offset-4 -underline-offset-2 [text-decoration:underline_overline_dotted_#38bdf8_2px] [text-decoration-skip-ink:none]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 7 / Scene 020: MDN `line-clamp` (direct `line-clamp-2` & `line-clamp-[3]`, container wrapper
/// `line-clamp-2`, `line-clamp-2 line-clamp-none` reset, centered/right-aligned clamped blocks,
/// flex-row `flex-1 truncate` vs `flex-1 min-w-0` wrapper, `text-clip`, `text-ellipsis` without
/// `overflow-hidden`, and arbitrary `[text-overflow:ellipsis]`).
fn scene_020_line_clamp() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-slate-950 p-4",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                // Header
                FuzzNode::row(
                    "w-full h-[20px] items-center justify-between",
                    vec![
                        FuzzNode::text(
                            "WIRE 020 / LINE-CLAMP & ELLIPSIS",
                            "text-[11px] leading-4 font-bold tracking-wider text-amber-300",
                        ),
                        FuzzNode::text(
                            "CLAMP-2 / WRAPPER / FLEX TRUNCATE / TEXT-CLIP",
                            "text-[10px] leading-4 font-medium text-slate-400",
                        ),
                    ],
                ),
                // Row 1: Direct clamp-2 & clamp-[3], container wrapper clamp-2 + none override, aligned/tracked clamp
                FuzzNode::row(
                    "w-full h-[146px] gap-2.5 justify-between",
                    vec![
                        FuzzNode::col(
                            "w-[162px] h-full rounded-2xl bg-slate-900 border border-slate-800 p-3 gap-2 overflow-hidden",
                            vec![
                                FuzzNode::text(
                                    "DIRECT CLAMP-2 & [3]",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-400",
                                ),
                                FuzzNode::text(
                                    "Orbital relay telemetry stabilized across four equatorial ground stations after automated solar array recalibration.",
                                    "text-[11px] leading-4 text-slate-100 line-clamp-2",
                                ),
                                FuzzNode::text(
                                    "High-altitude weather balloons transmitted continuous barometric profiles across the Pacific corridor during the winter storm front.",
                                    "text-[11px] leading-4 text-amber-200 line-clamp-[3]",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-stone-100 border border-stone-300 p-3 gap-2 overflow-hidden",
                            vec![
                                FuzzNode::text(
                                    "WRAPPER CLAMP",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                // Classic Tailwind v4 idiom: line-clamp-2 on parent box wrapping child text
                                FuzzNode::box_with(
                                    "line-clamp-2",
                                    FuzzNode::text(
                                        "Coastal observatory sensors recorded unusual tidal harmonics along three northern stations before sunrise.",
                                        "text-[11px] leading-4 text-stone-900",
                                    ),
                                ),
                                FuzzNode::text(
                                    "Clamp-none resets clamp-2 so all three lines remain fully visible here.",
                                    "text-[11px] leading-4 font-medium text-sky-900 line-clamp-2 line-clamp-none",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[148px] h-full rounded-2xl bg-slate-900 border border-slate-800 p-3 justify-between overflow-hidden",
                            vec![
                                FuzzNode::text(
                                    "ALIGNED & TRACKED",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-400",
                                ),
                                FuzzNode::text(
                                    "Maritime bulletin warns vessels near outer shoals of heavy fog and low visibility.",
                                    "w-full text-[11px] leading-4 text-center tracking-wide text-slate-100 line-clamp-2",
                                ),
                                FuzzNode::text(
                                    "Emergency backup generator online at sector nine station.",
                                    "w-full text-[11px] leading-4 text-right text-rose-200 line-clamp-1",
                                ),
                                FuzzNode::text(
                                    "center+wide / right+1",
                                    "text-[10px] leading-4 text-slate-500",
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Flex row truncate & text-clip vs overflow:visible ellipsis spec & [text-overflow:ellipsis]
                FuzzNode::row(
                    "w-full h-[142px] gap-3 justify-between",
                    vec![
                        FuzzNode::col(
                            "w-[258px] h-full rounded-2xl bg-slate-900 border border-slate-800 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "FLEX ROW TRUNCATE & TEXT-CLIP",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-400",
                                ),
                                FuzzNode::row(
                                    "w-full gap-2 items-center",
                                    vec![
                                        FuzzNode::text(
                                            "Live dispatch ticker with very long headline that must truncate cleanly",
                                            "flex-1 truncate text-[12px] leading-4 font-semibold text-white",
                                        ),
                                        FuzzNode::box_with(
                                            "shrink-0 rounded bg-rose-600 px-1.5 py-0.5",
                                            FuzzNode::text(
                                                "LIVE",
                                                "text-[10px] leading-3 font-bold text-white",
                                            ),
                                        ),
                                    ],
                                ),
                                FuzzNode::row(
                                    "w-full gap-2 items-center",
                                    vec![
                                        FuzzNode::box_with(
                                            "flex-1 min-w-0",
                                            FuzzNode::text(
                                                "Wrapped inside flex-1 min-w-0 container with single-line ellipsis",
                                                "truncate text-[12px] leading-4 text-sky-200",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "shrink-0 rounded bg-sky-700 px-1.5 py-0.5",
                                            FuzzNode::text(
                                                "OK",
                                                "text-[10px] leading-3 font-bold text-white",
                                            ),
                                        ),
                                    ],
                                ),
                                FuzzNode::text(
                                    "Hard clipped headline without ellipsis dots using text-clip utility",
                                    "w-full overflow-hidden whitespace-nowrap text-clip text-[12px] leading-4 text-amber-200",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[218px] h-full rounded-2xl bg-slate-900 border border-slate-800 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "OVERFLOW SPEC & [PROP]",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-400",
                                ),
                                // MDN text-overflow spec: overflow:visible MUST NOT ellipsize!
                                FuzzNode::box_with(
                                    "w-[144px] rounded border border-amber-400/50 bg-slate-950 px-2 py-1",
                                    FuzzNode::text(
                                        "Visible overflow must not ellipsize",
                                        "whitespace-nowrap text-ellipsis text-[11px] leading-4 text-amber-300",
                                    ),
                                ),
                                FuzzNode::text(
                                    "Arbitrary [text-overflow:ellipsis] prop on long clipped wire copy",
                                    "w-full overflow-hidden whitespace-nowrap [text-overflow:ellipsis] text-[11px] leading-4 text-sky-300",
                                ),
                                FuzzNode::text(
                                    "visible-overflow vs [prop]",
                                    "text-[10px] leading-4 text-slate-500",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "020-line-clamp-newsroom-feed",
        wave: 7,
        mdn_property: "line-clamp",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/line-clamp",
        title: "Wire Service Newsroom Feed (Line-Clamp, Wrapper Clamp, Flex Truncate & Overflow Spec)",
        tested_classes: "line-clamp-2 line-clamp-[3] line-clamp-1 line-clamp-none truncate flex-1 min-w-0 text-clip text-ellipsis whitespace-nowrap [text-overflow:ellipsis]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 7 / Scene 021: MDN `letter-spacing` (kerning pairs under `tracking-tight`, right/center
/// trailing tracking width, negative arbitrary `-tracking-[0.04em]`, `tabular-nums slashed-zero`
/// collision, `diagonal-fractions`, `ordinal` + `tracking-wider`, `[letter-spacing:...]`,
/// `[word-spacing:...]`, `capitalize` word boundaries, and inherited container tracking/uppercase).
fn scene_021_letter_spacing() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-4",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                // Header
                FuzzNode::row(
                    "w-full h-[20px] items-center justify-between",
                    vec![
                        FuzzNode::text(
                            "METRIC 021 / LETTER-SPACING",
                            "text-[11px] leading-4 font-bold tracking-wider text-amber-300",
                        ),
                        FuzzNode::text(
                            "TRACKING / WORD-SPACING / NUMERIC",
                            "text-[10px] leading-4 font-medium text-zinc-400",
                        ),
                    ],
                ),
                // Row 1: Kerning + trailing tracking alignment vs numeric OpenType variants + tracking
                FuzzNode::row(
                    "w-full h-[146px] gap-3 justify-between",
                    vec![
                        FuzzNode::col(
                            "w-[244px] h-full rounded-2xl bg-stone-100 border border-stone-300 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "KERNING & TRAILING TRACKING",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::text(
                                    "AVATAR WAVE PATH",
                                    "text-[18px] leading-6 font-bold tracking-tight text-stone-950",
                                ),
                                FuzzNode::text(
                                    "CHRONO 09",
                                    "w-full text-right text-[18px] leading-6 font-bold tracking-[0.22em] text-stone-900",
                                ),
                                FuzzNode::text(
                                    "CENTERED SPEC",
                                    "w-full text-center text-[13px] leading-5 font-bold tracking-[3px] text-amber-800",
                                ),
                                FuzzNode::text(
                                    "TIGHT -0.04EM PAIR",
                                    "text-[13px] leading-5 font-bold -tracking-[0.04em] text-rose-700",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[232px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "NUMERIC VARIANTS + TRACKING",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::text(
                                    "01:48:09 / 11:00:11",
                                    "text-[17px] leading-6 font-semibold tabular-nums slashed-zero text-amber-300",
                                ),
                                FuzzNode::text(
                                    "04:08 / 1/2 3/4",
                                    "text-[17px] leading-6 font-semibold slashed-zero diagonal-fractions text-sky-300",
                                ),
                                FuzzNode::text(
                                    "00:19 / 1st 2nd",
                                    "text-[16px] leading-6 font-semibold slashed-zero ordinal tracking-wider text-white",
                                ),
                                FuzzNode::text(
                                    "tnum+zero / frac / ordn+track",
                                    "text-[10px] leading-4 text-zinc-500",
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: [letter-spacing] & [word-spacing], text-transform capitalize/upper/lower, inherited tracking
                FuzzNode::row(
                    "w-full h-[142px] gap-2.5 justify-between",
                    vec![
                        FuzzNode::col(
                            "w-[164px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "[LETTER] & [WORD]",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::text(
                                    "ARB TRACK",
                                    "text-[14px] leading-5 font-bold text-amber-300 [letter-spacing:0.18em]",
                                ),
                                FuzzNode::text(
                                    "wide word gap",
                                    "text-[12px] leading-5 font-medium text-sky-200 [word-spacing:0.55em]",
                                ),
                                FuzzNode::text(
                                    "tight word gap",
                                    "text-[12px] leading-5 text-zinc-300 [word-spacing:-2px]",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[152px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-3 justify-between",
                            vec![
                                FuzzNode::text(
                                    "TEXT-TRANSFORM",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::text(
                                    "don't stop co-op",
                                    "text-[13px] leading-5 font-semibold capitalize text-white",
                                ),
                                FuzzNode::text(
                                    "Signal 09 Beta",
                                    "text-[11px] leading-4 font-bold uppercase tracking-widest text-amber-200",
                                ),
                                FuzzNode::text(
                                    "MIXED CASE LOG",
                                    "text-[12px] leading-4 lowercase text-zinc-300",
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-[152px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-3 justify-between tracking-widest uppercase",
                            vec![
                                FuzzNode::text(
                                    "INHERITED TRACK",
                                    "text-[10px] leading-4 font-bold text-zinc-400 tracking-normal normal-case",
                                ),
                                FuzzNode::text(
                                    "altitude",
                                    "text-[15px] leading-5 font-bold text-white",
                                ),
                                FuzzNode::text(
                                    "azimuth 04",
                                    "text-[12px] leading-5 text-sky-300",
                                ),
                                FuzzNode::text(
                                    "from parent col",
                                    "text-[10px] leading-4 text-zinc-400 tracking-normal normal-case",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "021-letter-spacing-type-metrics",
        wave: 7,
        mdn_property: "letter-spacing",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/letter-spacing",
        title: "Horology & Type Metrics Board (Tracking, Kerning, Word-Spacing, Transform & Numeric Variants)",
        tested_classes: "tracking-tight tracking-wider tracking-widest tracking-[0.22em] tracking-[3px] -tracking-[0.04em] [letter-spacing:0.18em] [word-spacing:0.55em] [word-spacing:-2px] tabular-nums slashed-zero diagonal-fractions ordinal capitalize uppercase lowercase",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 8 / Scene 022: MDN `overflow` (rounded clip padding bypass, `overflow-x-clip overflow-y-visible`,
/// `overflow-clip-margin`, static overflow vs absolute child containing block, `overflow-x-hidden`
/// Y-axis coercion, and custom-styled `overflow-y-scroll`).
fn scene_022_overflow() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-3.5",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                // Header strip
                FuzzNode::row(
                    "w-full items-center justify-between px-1",
                    vec![
                        FuzzNode::text(
                            "APERTURE & OVERFLOW SPEC",
                            "text-[11px] leading-4 font-bold tracking-widest text-amber-300",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-zinc-900 border border-zinc-700 px-2.5 py-0.5",
                            FuzzNode::text(
                                "CLIP / HIDDEN / SCROLL",
                                "text-[10px] leading-4 font-semibold tracking-wider text-sky-300",
                            ),
                        ),
                    ],
                ),
                // Row 1: Rounded clip corners_clear probe, X-clip/Y-visible asymmetry, overflow-clip-margin + [overflow:hidden]
                FuzzNode::row(
                    "w-full h-[146px] gap-2.5 justify-between",
                    vec![
                        // Panel 1: Rounded clip with padding >= 0.30*r where a grandchild bleeds into corners
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "ROUNDED CLIP + PAD",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::box_with(
                                    "w-[134px] h-[102px] rounded-3xl border-4 border-amber-400 bg-zinc-950 overflow-hidden p-4",
                                    FuzzNode::box_with(
                                        "w-full h-full bg-zinc-800",
                                        FuzzNode::col(
                                            "w-[150px] h-[112px] -ml-5 -mt-5 bg-linear-to-br from-sky-500 via-amber-500 to-rose-600 p-4 justify-center",
                                            vec![
                                                FuzzNode::text(
                                                    "INNER ARC",
                                                    "text-[12px] leading-4 font-bold text-zinc-950",
                                                ),
                                                FuzzNode::text(
                                                    "r=24 bw=4 p=16",
                                                    "text-[10px] leading-4 font-semibold text-zinc-900",
                                                ),
                                            ],
                                        ),
                                    ),
                                ),
                            ],
                        ),
                        // Panel 2: overflow-x-clip + overflow-y-visible (X must clip, Y must protrude visibly!)
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "X-CLIP / Y-VISIBLE",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::box_with(
                                    "w-full flex-1 flex items-center justify-center",
                                    FuzzNode::box_with(
                                        "w-[126px] h-[64px] rounded-xl border-2 border-sky-400 bg-zinc-950 overflow-x-clip overflow-y-visible p-2",
                                        FuzzNode::col(
                                            "w-[184px] -mt-5 gap-1.5",
                                            vec![
                                                FuzzNode::box_with(
                                                    "w-[92px] h-[22px] rounded-md bg-rose-600 px-2 flex items-center",
                                                    FuzzNode::text(
                                                        "TOP Y BLEED",
                                                        "text-[10px] leading-4 font-bold text-white",
                                                    ),
                                                ),
                                                FuzzNode::box_with(
                                                    "w-[180px] h-[24px] bg-amber-400 px-2 flex items-center",
                                                    FuzzNode::text(
                                                        "WIDE X RIBBON CLIPPED HERE",
                                                        "text-[10px] leading-4 font-bold text-zinc-950 whitespace-nowrap",
                                                    ),
                                                ),
                                                FuzzNode::box_with(
                                                    "w-[98px] h-[22px] rounded-md bg-sky-500 px-2 flex items-center",
                                                    FuzzNode::text(
                                                        "BOT Y BLEED",
                                                        "text-[10px] leading-4 font-bold text-zinc-950",
                                                    ),
                                                ),
                                            ],
                                        ),
                                    ),
                                ),
                            ],
                        ),
                        // Panel 3: overflow-clip + [overflow-clip-margin:10px] and [overflow:hidden]
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "CLIP-MARGIN + [ARB]",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::box_with(
                                    "w-[116px] h-[48px] mx-auto rounded-lg border-2 border-rose-400 bg-zinc-950 overflow-clip [overflow-clip-margin:10px] p-1",
                                    FuzzNode::box_with(
                                        "w-[138px] h-[64px] -ml-3 -mt-2.5 rounded-md bg-rose-600/85 px-2.5 py-2",
                                        FuzzNode::text(
                                            "10PX MARGIN",
                                            "text-[10px] leading-4 font-bold text-white",
                                        ),
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "w-[132px] h-[34px] mx-auto rounded-lg border border-amber-400/70 bg-zinc-950 [overflow:hidden] p-1.5",
                                    FuzzNode::box_with(
                                        "w-[180px] h-[22px] rounded bg-amber-500 px-2 flex items-center",
                                        FuzzNode::text(
                                            "[OVERFLOW:HIDDEN] WIDE BAR",
                                            "text-[10px] leading-4 font-bold text-zinc-950 whitespace-nowrap",
                                        ),
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Static overflow-hidden vs outer relative absolute child, overflow-x-hidden coercion, custom scrollbar
                FuzzNode::row(
                    "w-full h-[146px] gap-2.5 justify-between",
                    vec![
                        // Panel 4: Static overflow-hidden MUST NOT clip absolute child anchored to outer relative card!
                        FuzzNode::stack(
                            "relative w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5",
                            vec![
                                FuzzNode::col(
                                    "w-full h-full justify-between",
                                    vec![
                                        FuzzNode::text(
                                            "STATIC CLIP VS ABS",
                                            "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                        ),
                                        FuzzNode::box_with(
                                            "w-[118px] h-[82px] rounded-xl border-2 border-amber-400/80 bg-zinc-950 overflow-hidden p-2",
                                            FuzzNode::col(
                                                "w-full gap-1",
                                                vec![
                                                    FuzzNode::text(
                                                        "Static box clips flow",
                                                        "text-[10px] leading-4 text-zinc-300",
                                                    ),
                                                    FuzzNode::box_with(
                                                        "absolute right-2 bottom-2 rounded-md bg-sky-500 px-2 py-1 border border-white",
                                                        FuzzNode::text(
                                                            "ESC ABS",
                                                            "text-[10px] leading-4 font-bold text-zinc-950",
                                                        ),
                                                    ),
                                                ],
                                            ),
                                        ),
                                        FuzzNode::text(
                                            "abs skips static clip",
                                            "text-[10px] leading-4 text-zinc-500",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Panel 5: overflow-x-hidden forces overflow-y to auto (MUST clip Y too!)
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "X-HIDDEN COERCE Y",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[78px] rounded-xl border-2 border-amber-500/80 bg-zinc-950 overflow-x-hidden p-2",
                                    FuzzNode::col(
                                        "w-[170px] gap-1.5",
                                        vec![
                                            FuzzNode::box_with(
                                                "w-[164px] h-[24px] rounded bg-sky-600 px-2 flex items-center",
                                                FuzzNode::text(
                                                    "ROW 01 CLIPPED RIGHT",
                                                    "text-[10px] leading-4 font-bold text-white whitespace-nowrap",
                                                ),
                                            ),
                                            FuzzNode::box_with(
                                                "w-[120px] h-[24px] rounded bg-amber-500 px-2 flex items-center",
                                                FuzzNode::text(
                                                    "ROW 02 VISIBLE",
                                                    "text-[10px] leading-4 font-bold text-zinc-950",
                                                ),
                                            ),
                                            FuzzNode::box_with(
                                                "w-[120px] h-[28px] rounded bg-rose-600 px-2 flex items-center",
                                                FuzzNode::text(
                                                    "ROW 03 MUST CLIP Y",
                                                    "text-[10px] leading-4 font-bold text-white",
                                                ),
                                            ),
                                        ],
                                    ),
                                ),
                                FuzzNode::text(
                                    "hidden X -> auto Y",
                                    "text-[10px] leading-4 text-zinc-500",
                                ),
                            ],
                        ),
                        // Panel 6: overflow-y-scroll + custom scrollbar-width / scrollbar-color
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "SCROLL + BAR STYLE",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[96px] rounded-xl border border-sky-400/70 bg-zinc-950 overflow-y-scroll p-2 [scrollbar-width:thin] [scrollbar-color:#f59e0b_#18181b]",
                                    FuzzNode::col(
                                        "w-full gap-1.5",
                                        vec![
                                            FuzzNode::box_with(
                                                "w-full h-[22px] rounded bg-zinc-800 px-2 flex items-center",
                                                FuzzNode::text("FRAME 01 / 24FPS", "text-[10px] leading-4 font-semibold text-amber-200"),
                                            ),
                                            FuzzNode::box_with(
                                                "w-full h-[22px] rounded bg-zinc-800 px-2 flex items-center",
                                                FuzzNode::text("FRAME 02 / 24FPS", "text-[10px] leading-4 font-semibold text-zinc-200"),
                                            ),
                                            FuzzNode::box_with(
                                                "w-full h-[22px] rounded bg-zinc-800 px-2 flex items-center",
                                                FuzzNode::text("FRAME 03 / 24FPS", "text-[10px] leading-4 font-semibold text-zinc-200"),
                                            ),
                                            FuzzNode::box_with(
                                                "w-full h-[22px] rounded bg-zinc-800 px-2 flex items-center",
                                                FuzzNode::text("FRAME 04 / 24FPS", "text-[10px] leading-4 font-semibold text-sky-300"),
                                            ),
                                            FuzzNode::box_with(
                                                "w-full h-[22px] rounded bg-zinc-800 px-2 flex items-center",
                                                FuzzNode::text("FRAME 05 / 24FPS", "text-[10px] leading-4 font-semibold text-rose-300"),
                                            ),
                                        ],
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "022-overflow-aperture-proof",
        wave: 8,
        mdn_property: "overflow",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/overflow",
        title: "Print Aperture & Viewport Proof (Rounded Clip, X/Y Clip Asymmetry, Clip-Margin, Static vs Abs & Scrollbar)",
        tested_classes: "overflow-hidden overflow-clip overflow-x-clip overflow-y-visible overflow-x-hidden overflow-y-scroll [overflow-clip-margin:10px] [overflow:hidden] [scrollbar-width:thin] [scrollbar-color:#f59e0b_#18181b]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 8 / Scene 023: MDN `opacity` (atomic group opacity vs double-blended children, overflowing
/// child clipping on `opacity-*`, nested/arbitrary/clamped opacity, `opacity` + `rotate` folding,
/// `opacity < 1` stacking context trapping `z-50`, and `opacity` + `backdrop-blur-md` + `shadow-xl`).
fn scene_023_opacity() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-3.5",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                // Header strip
                FuzzNode::row(
                    "w-full items-center justify-between px-1",
                    vec![
                        FuzzNode::text(
                            "CELLULOID EXPOSURE & GROUP OPACITY",
                            "text-[11px] leading-4 font-bold tracking-widest text-amber-300",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-zinc-900 border border-zinc-700 px-2.5 py-0.5",
                            FuzzNode::text(
                                "GROUP ALPHA / Z-CONTEXT",
                                "text-[10px] leading-4 font-semibold tracking-wider text-sky-300",
                            ),
                        ),
                    ],
                ),
                // Row 1: Group opacity vs alpha, Overflowing child under opacity, Nested + Arbitrary + Clamp + Zero
                FuzzNode::row(
                    "w-full h-[146px] gap-2.5 justify-between",
                    vec![
                        // Card 1: Group opacity over high-contrast light plate (overlap must NOT show rose through sky!)
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "GROUP OPACITY 50%",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[102px] rounded-xl bg-stone-100 p-2 flex items-center justify-center",
                                    FuzzNode::col(
                                        "w-[116px] h-[82px] rounded-xl bg-zinc-900 border-4 border-amber-400 opacity-50 p-2",
                                        vec![
                                            FuzzNode::box_with(
                                                "w-[64px] h-[42px] rounded-md bg-rose-600",
                                                FuzzNode::text("A", "text-[11px] leading-4 font-bold text-white pl-1.5 pt-0.5"),
                                            ),
                                            FuzzNode::box_with(
                                                "w-[64px] h-[42px] -mt-6 ml-8 rounded-md bg-sky-500 border-2 border-white",
                                                FuzzNode::text("B", "text-[11px] leading-4 font-bold text-zinc-950 pl-1.5 pt-0.5"),
                                            ),
                                        ],
                                    ),
                                ),
                            ],
                        ),
                        // Card 2: Overflowing badge & overhanging tab inside overflow:visible opacity-65 box
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "OPACITY + OVERFLOW",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[102px] rounded-xl bg-zinc-950 border border-zinc-800 flex items-center justify-center",
                                    FuzzNode::stack(
                                        "relative w-[96px] h-[54px] rounded-xl bg-amber-500 opacity-65 p-2",
                                        vec![
                                            FuzzNode::text(
                                                "BASE 65%",
                                                "text-[11px] leading-4 font-bold text-zinc-950",
                                            ),
                                            FuzzNode::box_with(
                                                "absolute -top-4 -right-4 rounded-full bg-rose-600 border-2 border-white px-2 py-0.5",
                                                FuzzNode::text(
                                                    "OVER",
                                                    "text-[10px] leading-4 font-bold text-white",
                                                ),
                                            ),
                                            FuzzNode::box_with(
                                                "absolute -bottom-4 -left-3 rounded-md bg-sky-500 px-2 py-0.5",
                                                FuzzNode::text(
                                                    "BLEED",
                                                    "text-[10px] leading-4 font-bold text-zinc-950",
                                                ),
                                            ),
                                        ],
                                    ),
                                ),
                            ],
                        ),
                        // Card 3: Nested multiplicative opacity + arbitrary [opacity:38%] + opacity-[1.4] clamp + opacity-0 layout
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "NESTED & ARBITRARY",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::col(
                                    "w-full gap-1.5",
                                    vec![
                                        FuzzNode::row(
                                            "w-full h-[28px] rounded-lg bg-sky-500 opacity-70 p-1 items-center justify-between",
                                            vec![
                                                FuzzNode::text("70%", "text-[10px] leading-4 font-bold text-zinc-950 pl-1"),
                                                FuzzNode::box_with(
                                                    "rounded bg-amber-400 opacity-50 px-1.5 py-0.5",
                                                    FuzzNode::text("x50%=35", "text-[10px] leading-4 font-bold text-zinc-950"),
                                                ),
                                            ],
                                        ),
                                        FuzzNode::row(
                                            "w-full gap-1.5",
                                            vec![
                                                FuzzNode::box_with(
                                                    "flex-1 h-[26px] rounded-lg bg-amber-400 [opacity:38%] flex items-center justify-center",
                                                    FuzzNode::text("38%", "text-[10px] leading-4 font-bold text-zinc-950"),
                                                ),
                                                FuzzNode::box_with(
                                                    "flex-1 h-[26px] rounded-lg bg-rose-500 opacity-[1.4] flex items-center justify-center",
                                                    FuzzNode::text("CLAMP 1", "text-[10px] leading-4 font-bold text-white"),
                                                ),
                                            ],
                                        ),
                                        FuzzNode::row(
                                            "w-full h-[26px] rounded-lg bg-zinc-800 p-1 gap-1.5 items-center",
                                            vec![
                                                FuzzNode::box_with(
                                                    "w-[42px] h-full rounded bg-amber-500 opacity-0",
                                                    FuzzNode::text("X", "text-[10px] leading-4 text-black"),
                                                ),
                                                FuzzNode::box_with(
                                                    "flex-1 h-full rounded bg-sky-500 opacity-[0.82] flex items-center justify-center",
                                                    FuzzNode::text("AFTER OP-0", "text-[10px] leading-4 font-bold text-zinc-950"),
                                                ),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Opacity + Transform (wgpu fold vs tiny-skia), Opacity stacking context z-trap, Opacity + Backdrop + Shadow
                FuzzNode::row(
                    "w-full h-[146px] gap-2.5 justify-between",
                    vec![
                        // Card 4: Opacity + Rotate (tests wgpu fold_opacity_in_transform vs tiny-skia dual offscreen)
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "OPACITY + ROTATE",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[102px] rounded-xl bg-stone-200 flex items-center justify-center overflow-hidden",
                                    FuzzNode::col(
                                        "w-[104px] h-[68px] rounded-xl bg-zinc-900 border-2 border-amber-400 rotate-6 opacity-55 p-2 justify-between",
                                        vec![
                                            FuzzNode::box_with(
                                                "w-[58px] h-[26px] rounded bg-rose-500 px-1.5 flex items-center",
                                                FuzzNode::text("FILM 1", "text-[10px] leading-4 font-bold text-white"),
                                            ),
                                            FuzzNode::box_with(
                                                "w-[58px] h-[26px] -mt-3 ml-7 rounded bg-sky-500 px-1.5 flex items-center",
                                                FuzzNode::text("FILM 2", "text-[10px] leading-4 font-bold text-zinc-950"),
                                            ),
                                        ],
                                    ),
                                ),
                            ],
                        ),
                        // Card 5: opacity < 1 creates a stacking context trapping inner z-50 below sibling z-10
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "Z-CONTEXT TRAP",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::stack(
                                    "relative w-full h-[102px] rounded-xl bg-zinc-950 border border-zinc-800 p-2",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[92px] h-[62px] rounded-lg bg-amber-500 opacity-95 p-1.5",
                                            FuzzNode::box_with(
                                                "relative z-50 w-[76px] h-[36px] mt-3 ml-2 rounded-md bg-sky-500 border border-white flex items-center justify-center",
                                                FuzzNode::text(
                                                    "Z-50 IN OP95",
                                                    "text-[10px] leading-4 font-bold text-zinc-950",
                                                ),
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "absolute right-2.5 bottom-2.5 z-10 w-[86px] h-[52px] rounded-lg bg-rose-600 border-2 border-amber-200 flex items-center justify-center",
                                            FuzzNode::text(
                                                "SIB Z-10",
                                                "text-[10px] leading-4 font-bold text-white",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 6: Opacity + Backdrop-Blur + Shadow on vibrant linear gradient
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "OPACITY + GLASS",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::stack(
                                    "relative w-full h-[102px] rounded-xl bg-linear-to-r from-amber-500 via-rose-500 to-sky-500 overflow-hidden",
                                    vec![
                                        FuzzNode::row(
                                            "absolute inset-0 items-center justify-around px-2",
                                            vec![
                                                FuzzNode::empty_box("w-5 h-[84px] rounded bg-zinc-950/80"),
                                                FuzzNode::empty_box("w-5 h-[84px] rounded bg-white/85"),
                                                FuzzNode::empty_box("w-5 h-[84px] rounded bg-zinc-950/80"),
                                            ],
                                        ),
                                        FuzzNode::box_with(
                                            "absolute inset-x-2.5 top-4 bottom-4 rounded-xl backdrop-blur-md bg-zinc-950/55 border border-white/50 shadow-xl opacity-70 flex items-center justify-center",
                                            FuzzNode::text(
                                                "GLASS 70%",
                                                "text-[11px] leading-4 font-bold tracking-wider text-white",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "023-opacity-exposure-deck",
        wave: 8,
        mdn_property: "opacity",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/opacity",
        title: "Celluloid Film & Exposure Overlay Deck (Group Alpha, Overflowing Children, Clamp, Rotate Fold, Z-Trap & Glass)",
        tested_classes: "opacity-50 opacity-65 opacity-70 opacity-95 opacity-0 opacity-55 opacity-[0.82] opacity-[1.4] [opacity:38%] rotate-6 backdrop-blur-md shadow-xl",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 8 / Scene 024: MDN `perspective` (`perspective-dramatic` vs `perspective-distant`,
/// `perspective-origin-*` vanishing points, `translate-z-*` depth scaling, `transform-3d`
/// 3D flip card with `backface-hidden`, nested `transform-3d` vs `transform-flat`, and
/// arbitrary `[perspective:...]` / `[perspective-origin:...]` / `[transform-style:preserve-3d]`
/// vs `transform-[perspective(...)]`).
fn scene_024_perspective() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-3.5",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                // Header strip
                FuzzNode::row(
                    "w-full items-center justify-between px-1",
                    vec![
                        FuzzNode::text(
                            "3D OPTICAL STAGE & PERSPECTIVE DECK",
                            "text-[11px] leading-4 font-bold tracking-widest text-amber-300",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-zinc-900 border border-zinc-700 px-2.5 py-0.5",
                            FuzzNode::text(
                                "PRESERVE-3D / BACKFACE",
                                "text-[10px] leading-4 font-semibold tracking-wider text-sky-300",
                            ),
                        ),
                    ],
                ),
                // Row 1: Dramatic vs Distant, Perspective-Origin shift, Translate-Z depth stack
                FuzzNode::row(
                    "w-full h-[146px] gap-2.5 justify-between",
                    vec![
                        // Chamber 1: perspective-dramatic (100px) vs perspective-distant (1200px)
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "100PX VS 1200PX",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::row(
                                    "w-full flex-1 items-center justify-around",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[58px] h-[76px] perspective-dramatic flex items-center justify-center",
                                            FuzzNode::box_with(
                                                "w-[52px] h-[68px] rounded-lg bg-linear-to-b from-amber-400 to-rose-600 border-2 border-white rotate-y-45 flex items-center justify-center",
                                                FuzzNode::text("100", "text-[11px] leading-4 font-bold text-zinc-950"),
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[58px] h-[76px] perspective-distant flex items-center justify-center",
                                            FuzzNode::box_with(
                                                "w-[52px] h-[68px] rounded-lg bg-linear-to-b from-sky-400 to-slate-700 border-2 border-white rotate-y-45 flex items-center justify-center",
                                                FuzzNode::text("1200", "text-[10px] leading-4 font-bold text-zinc-950"),
                                            ),
                                        ),
                                    ],
                                ),
                                FuzzNode::text(
                                    "dramatic vs distant",
                                    "text-[10px] leading-4 text-zinc-500",
                                ),
                            ],
                        ),
                        // Chamber 2: perspective-origin-top-left vs perspective-origin-[85%_85%]
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "PERSP-ORIGIN SHIFT",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::row(
                                    "w-full flex-1 items-center justify-around",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[60px] h-[76px] rounded-lg border border-zinc-700 bg-zinc-950 perspective-near perspective-origin-top-left flex items-center justify-center",
                                            FuzzNode::box_with(
                                                "w-[46px] h-[54px] rounded-md bg-amber-500 border border-amber-200 rotate-x-35 -rotate-y-25 flex items-center justify-center",
                                                FuzzNode::text("TL", "text-[11px] leading-4 font-bold text-zinc-950"),
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[60px] h-[76px] rounded-lg border border-zinc-700 bg-zinc-950 perspective-[260px] perspective-origin-[85%_85%] flex items-center justify-center",
                                            FuzzNode::box_with(
                                                "w-[46px] h-[54px] rounded-md bg-sky-500 border border-sky-200 rotate-x-35 rotate-y-25 flex items-center justify-center",
                                                FuzzNode::text("85%", "text-[10px] leading-4 font-bold text-zinc-950"),
                                            ),
                                        ),
                                    ],
                                ),
                                FuzzNode::text(
                                    "0% 0% vs 85% 85%",
                                    "text-[10px] leading-4 text-zinc-500",
                                ),
                            ],
                        ),
                        // Chamber 3: translate-z depth scaling under parent perspective-near (300px)
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "TRANSLATE-Z DEPTH",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::row(
                                    "w-full flex-1 rounded-lg bg-zinc-950 border border-zinc-800 perspective-near items-center justify-around px-1",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[36px] h-[52px] rounded bg-slate-500 border border-slate-300 -translate-z-16 flex items-center justify-center",
                                            FuzzNode::text("-64", "text-[10px] leading-4 font-bold text-white"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[36px] h-[52px] rounded bg-amber-500 border border-amber-200 translate-z-0 flex items-center justify-center",
                                            FuzzNode::text("0", "text-[10px] leading-4 font-bold text-zinc-950"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[36px] h-[52px] rounded bg-rose-500 border border-rose-200 translate-z-16 flex items-center justify-center",
                                            FuzzNode::text("+64", "text-[10px] leading-4 font-bold text-white"),
                                        ),
                                    ],
                                ),
                                FuzzNode::text(
                                    "d=300: z -64 / 0 / +64",
                                    "text-[10px] leading-4 text-zinc-500",
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Preserve-3D Flip Card Backface, Nested Preserve-3D vs Flat, [perspective:...] + fn perspective()
                FuzzNode::row(
                    "w-full h-[146px] gap-2.5 justify-between",
                    vec![
                        // Chamber 4: Canonical Tailwind 3D flip card (rotate-y-[150deg] must hide FRONT and show BACK!)
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "3D FLIP BACKFACE",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::box_with(
                                    "w-full flex-1 perspective-normal flex items-center justify-center",
                                    FuzzNode::stack(
                                        "relative w-[104px] h-[72px] transform-3d rotate-y-[150deg]",
                                        vec![
                                            FuzzNode::box_with(
                                                "absolute inset-0 rounded-xl bg-amber-500 border-2 border-amber-200 backface-hidden flex items-center justify-center",
                                                FuzzNode::text(
                                                    "FRONT",
                                                    "text-[13px] leading-4 font-bold text-zinc-950",
                                                ),
                                            ),
                                            FuzzNode::box_with(
                                                "absolute inset-0 rounded-xl bg-sky-500 border-2 border-white rotate-y-180 backface-hidden flex items-center justify-center",
                                                FuzzNode::text(
                                                    "BACK",
                                                    "text-[13px] leading-4 font-bold text-zinc-950",
                                                ),
                                            ),
                                        ],
                                    ),
                                ),
                                FuzzNode::text(
                                    "rotY 150 -> BACK wins",
                                    "text-[10px] leading-4 text-zinc-500",
                                ),
                            ],
                        ),
                        // Chamber 5: Nested preserve-3d vs flat (child rotateX+translateZ inside rotated parent)
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "3D VS FLAT NEST",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::row(
                                    "w-full flex-1 items-center justify-around",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[60px] h-[76px] perspective-near flex items-center justify-center",
                                            FuzzNode::box_with(
                                                "w-[50px] h-[62px] rounded-lg bg-zinc-800 border border-amber-400 transform-3d rotate-y-45 flex items-center justify-center",
                                                FuzzNode::box_with(
                                                    "w-[38px] h-[38px] rounded bg-amber-400 rotate-x-45 translate-z-6 flex items-center justify-center",
                                                    FuzzNode::text("3D", "text-[10px] leading-4 font-bold text-zinc-950"),
                                                ),
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[60px] h-[76px] perspective-near flex items-center justify-center",
                                            FuzzNode::box_with(
                                                "w-[50px] h-[62px] rounded-lg bg-zinc-800 border border-sky-400 transform-flat rotate-y-45 flex items-center justify-center",
                                                FuzzNode::box_with(
                                                    "w-[38px] h-[38px] rounded bg-sky-400 rotate-x-45 translate-z-6 flex items-center justify-center",
                                                    FuzzNode::text("FLAT", "text-[10px] leading-4 font-bold text-zinc-950"),
                                                ),
                                            ),
                                        ),
                                    ],
                                ),
                                FuzzNode::text(
                                    "transform-3d vs flat",
                                    "text-[10px] leading-4 text-zinc-500",
                                ),
                            ],
                        ),
                        // Chamber 6: Arbitrary CSS props [perspective:...]/[perspective-origin:...] vs transform-[perspective(...)]
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "[ARB] & PERSP() FN",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::row(
                                    "w-full flex-1 items-center justify-around",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[60px] h-[76px] [perspective:220px] [perspective-origin:20%_30%] flex items-center justify-center",
                                            FuzzNode::box_with(
                                                "w-[46px] h-[56px] rounded-md bg-rose-500 border border-white [transform-style:preserve-3d] [backface-visibility:hidden] rotate-y-40 flex items-center justify-center",
                                                FuzzNode::text("ARB", "text-[10px] leading-4 font-bold text-white"),
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[60px] h-[76px] flex items-center justify-center",
                                            FuzzNode::box_with(
                                                "w-[46px] h-[56px] rounded-md bg-amber-400 border border-zinc-950 transform-[perspective(220px)_rotateX(30deg)_rotateY(-30deg)] flex items-center justify-center",
                                                FuzzNode::text("FN()", "text-[10px] leading-4 font-bold text-zinc-950"),
                                            ),
                                        ),
                                    ],
                                ),
                                FuzzNode::text(
                                    "[prop] vs fn(220px)",
                                    "text-[10px] leading-4 text-zinc-500",
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "024-perspective-optical-stage",
        wave: 8,
        mdn_property: "perspective",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/perspective",
        title: "3D Optical Stage & Card Flip Deck (Dramatic/Distant, Origin Shift, Translate-Z, Preserve-3D Flip & Arbitrary Props)",
        tested_classes: "perspective-dramatic perspective-near perspective-normal perspective-distant perspective-[260px] perspective-origin-top-left perspective-origin-[85%_85%] transform-3d transform-flat backface-hidden rotate-x-35 rotate-y-45 rotate-y-[150deg] rotate-y-180 translate-z-16 -translate-z-16 [perspective:220px] [perspective-origin:20%_30%] [transform-style:preserve-3d] [backface-visibility:hidden] transform-[perspective(220px)_rotateX(30deg)_rotateY(-30deg)]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 9 / Scene 025: Light Archival Paper Pricing / Plan Card (`#F7F6F3` warm off-white light canvas).
/// Stress-tests light-canvas frosted badge (`backdrop-blur-md`), crisp 1px hairlines, layered soft
/// shadows, `tabular-nums`, concentric `rounded-2xl`/`rounded-xl` radii, `flex`/`justify-between`,
/// negative tracking, and subtle amber/ink hierarchy.
fn scene_025_archival_paper_pricing_plan() -> FuzzScene {
    let spec_row = |label: &'static str, value: &'static str| {
        FuzzNode::row(
            "w-full items-center justify-between border-t border-stone-200/80 pt-2",
            vec![
                FuzzNode::text(label, "text-[11px] leading-4 text-stone-500"),
                FuzzNode::text(
                    value,
                    "text-[11px] leading-4 font-semibold tabular-nums text-stone-900",
                ),
            ],
        )
    };

    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-[#f7f6f3] p-4 flex items-center justify-center",
        FuzzNode::row(
            "w-full h-full gap-3.5",
            vec![
                // Left: Featured Studio Plan card on crisp white with warm frosted banner
                FuzzNode::col(
                    "w-[274px] h-full rounded-2xl bg-white border border-stone-200 shadow-lg p-3.5 justify-between",
                    vec![
                        // Warm architectural header band with light-canvas frosted pill badge
                        FuzzNode::stack(
                            "relative w-full h-[64px] rounded-xl overflow-hidden border border-stone-200/80",
                            vec![
                                FuzzNode::empty_box(
                                    "absolute inset-0 bg-linear-to-br from-amber-100 via-stone-100 to-sky-100",
                                ),
                                FuzzNode::empty_box(
                                    "absolute -right-4 -bottom-4 w-[92px] h-[52px] rounded-full bg-amber-300/45",
                                ),
                                FuzzNode::row(
                                    "absolute inset-0 px-3 py-2.5 items-start justify-between",
                                    vec![
                                        FuzzNode::col(
                                            "gap-0.5",
                                            vec![
                                                FuzzNode::text(
                                                    "STUDIO",
                                                    "text-[11px] leading-4 font-bold tracking-wider text-stone-900",
                                                ),
                                                FuzzNode::text(
                                                    "Production Desktop",
                                                    "text-[10px] leading-3.5 font-medium text-stone-600",
                                                ),
                                            ],
                                        ),
                                        FuzzNode::box_with(
                                            "px-2.5 py-0.5 rounded-full backdrop-blur-md bg-white/75 border border-white shadow-sm",
                                            FuzzNode::text(
                                                "ANNUAL -20%",
                                                "text-[9px] leading-4 font-bold tracking-wider tabular-nums text-amber-900",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Price readout with negative tracking & tabular numerals
                        FuzzNode::col(
                            "w-full gap-0.5",
                            vec![
                                FuzzNode::row(
                                    "w-full items-baseline gap-1.5",
                                    vec![
                                        FuzzNode::text(
                                            "$48",
                                            "text-[30px] leading-9 font-bold tracking-tight tabular-nums text-stone-950",
                                        ),
                                        FuzzNode::text(
                                            "/ seat / mo",
                                            "text-[11px] leading-4 font-medium text-stone-500",
                                        ),
                                    ],
                                ),
                                FuzzNode::text(
                                    "Dual wgpu + tiny-skia shipping targets",
                                    "text-[11px] leading-4 text-stone-500",
                                ),
                            ],
                        ),
                        // Crisp 1px hairline specification list
                        FuzzNode::col(
                            "w-full gap-2",
                            vec![
                                spec_row("Render backends", "wgpu + Skia"),
                                spec_row("Design tokens", "512 / workspace"),
                                spec_row("Parity threshold", "99.2% target"),
                            ],
                        ),
                        // Matte ink primary action button
                        FuzzNode::box_with(
                            "w-full h-[36px] rounded-xl bg-stone-900 shadow-sm flex items-center justify-center",
                            FuzzNode::text(
                                "Start Studio Plan",
                                "text-[12px] leading-4 font-semibold tracking-tight text-stone-50",
                            ),
                        ),
                    ],
                ),
                // Right column: Core Tier compact card + Annual Billing Summary
                FuzzNode::col(
                    "flex-1 h-full gap-3 justify-between",
                    vec![
                        FuzzNode::col(
                            "w-full flex-1 rounded-2xl bg-[#fbfaf8] border border-stone-200 shadow-sm p-3.5 justify-between",
                            vec![
                                FuzzNode::row(
                                    "w-full items-center justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "px-2 py-0.5 rounded-md bg-stone-200/80",
                                            FuzzNode::text(
                                                "CORE",
                                                "text-[10px] leading-3.5 font-bold tracking-wider text-stone-800",
                                            ),
                                        ),
                                        FuzzNode::text(
                                            "OPEN SOURCE",
                                            "text-[9px] leading-3.5 font-bold tracking-wider text-amber-800",
                                        ),
                                    ],
                                ),
                                FuzzNode::row(
                                    "w-full items-baseline gap-1",
                                    vec![
                                        FuzzNode::text(
                                            "$0",
                                            "text-[26px] leading-8 font-bold tracking-tight tabular-nums text-stone-900",
                                        ),
                                        FuzzNode::text(
                                            "/ forever",
                                            "text-[11px] leading-4 text-stone-500",
                                        ),
                                    ],
                                ),
                                FuzzNode::col(
                                    "w-full gap-1",
                                    vec![
                                        FuzzNode::text(
                                            "MIT + Apache-2.0 workspace",
                                            "text-[11px] leading-4 text-stone-600",
                                        ),
                                        FuzzNode::text(
                                            "Full Tailwind v4 utility set",
                                            "text-[11px] leading-4 text-stone-600",
                                        ),
                                    ],
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[32px] rounded-xl bg-white border border-stone-300 flex items-center justify-center",
                                    FuzzNode::text(
                                        "Use Core Crate",
                                        "text-[11px] leading-4 font-semibold text-stone-800",
                                    ),
                                ),
                            ],
                        ),
                        FuzzNode::col(
                            "w-full h-[112px] rounded-2xl bg-white border border-stone-200 shadow-sm p-3.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "BILLING SUMMARY",
                                    "text-[10px] leading-3.5 font-bold tracking-wider text-stone-400",
                                ),
                                FuzzNode::col(
                                    "w-full gap-1",
                                    vec![
                                        FuzzNode::row(
                                            "w-full items-center justify-between",
                                            vec![
                                                FuzzNode::text("5 seats x $48", "text-[11px] leading-4 text-stone-500"),
                                                FuzzNode::text("$240.00", "text-[11px] leading-4 font-medium tabular-nums text-stone-800"),
                                            ],
                                        ),
                                        FuzzNode::row(
                                            "w-full items-center justify-between",
                                            vec![
                                                FuzzNode::text("Annual credit", "text-[11px] leading-4 text-stone-500"),
                                                FuzzNode::text("-$48.00", "text-[11px] leading-4 font-semibold tabular-nums text-amber-700"),
                                            ],
                                        ),
                                    ],
                                ),
                                FuzzNode::row(
                                    "w-full items-center justify-between border-t border-stone-200 pt-1.5",
                                    vec![
                                        FuzzNode::text("Due today", "text-[11px] leading-4 font-semibold text-stone-900"),
                                        FuzzNode::text("$192.00", "text-[13px] leading-4 font-bold tracking-tight tabular-nums text-stone-950"),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "025-archival-paper-pricing-plan",
        wave: 9,
        mdn_property: "polished-light-ui",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/backdrop-filter",
        title: "Light Archival Paper Pricing & Billing Plan Card (#F7F6F3 Frosted Badge, Hairlines, Tabular-Nums & Shadows)",
        tested_classes: "bg-[#f7f6f3] rounded-2xl rounded-xl overflow-hidden backdrop-blur-md bg-white/75 border border-stone-200 shadow-lg shadow-sm tabular-nums tracking-tight justify-between bg-linear-to-br from-amber-100 via-stone-100 to-sky-100",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Wave 9 / Scene 026: Matte Obsidian Audio / System Mixer Card (`#111113` dark canvas).
/// Stress-tests `backdrop-blur`, gradient level tracks, `ring` + `shadow-lg`, `aspect-square`
/// cover/icon tiles, `grid` alignment, `opacity` active/inactive tracks, and `overflow-hidden`
/// rounded bars.
fn scene_026_matte_obsidian_audio_mixer() -> FuzzScene {
    let channel = |ch: &'static str,
                   code: &'static str,
                   name: &'static str,
                   db: &'static str,
                   status: &'static str,
                   status_cls: &'static str,
                   bar_a_w: &'static str,
                   bar_b_w: &'static str,
                   grad_cls: &'static str,
                   card_extra: &'static str| {
        FuzzNode::col(
            card_extra,
            vec![
                FuzzNode::row(
                    "w-full items-center justify-between",
                    vec![
                        FuzzNode::text(
                            ch,
                            "text-[10px] leading-3.5 font-bold tracking-wider tabular-nums text-zinc-400",
                        ),
                        FuzzNode::box_with(
                            status_cls,
                            FuzzNode::text(
                                status,
                                "text-[9px] leading-3 font-bold tracking-wider text-zinc-950",
                            ),
                        ),
                    ],
                ),
                FuzzNode::row(
                    "w-full items-center justify-between",
                    vec![
                        FuzzNode::box_with(
                            "w-[28px] aspect-square rounded-lg bg-zinc-800 border border-zinc-700 flex items-center justify-center",
                            FuzzNode::text(
                                code,
                                "text-[10px] leading-3.5 font-bold tracking-tight text-zinc-200",
                            ),
                        ),
                        FuzzNode::text(
                            db,
                            "text-[13px] leading-4 font-bold tracking-tight tabular-nums text-zinc-100",
                        ),
                    ],
                ),
                FuzzNode::col(
                    "w-full gap-1.5",
                    vec![
                        FuzzNode::box_with(
                            "w-full h-[6px] rounded-full overflow-hidden bg-zinc-800",
                            FuzzNode::empty_box(bar_a_w),
                        ),
                        FuzzNode::box_with(
                            "w-full h-[6px] rounded-full overflow-hidden bg-zinc-800",
                            FuzzNode::empty_box(bar_b_w),
                        ),
                    ],
                ),
                FuzzNode::row(
                    "w-full items-center justify-between border-t border-zinc-800 pt-2",
                    vec![
                        FuzzNode::text(
                            name,
                            "text-[10px] leading-3.5 font-semibold tracking-wider text-zinc-300",
                        ),
                        FuzzNode::empty_box(grad_cls),
                    ],
                ),
            ],
        )
    };

    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-[#111113] p-4 flex items-center justify-center",
        FuzzNode::col(
            "w-full h-full rounded-2xl bg-[#18181b] ring-1 ring-white/10 shadow-lg p-3.5 justify-between",
            vec![
                // Mastering bus header with studio cover art + frosted readout over warm-cobalt glow
                FuzzNode::stack(
                    "relative w-full h-[64px] rounded-xl overflow-hidden bg-[#111113] border border-zinc-800",
                    vec![
                        FuzzNode::empty_box(
                            "absolute inset-0 bg-linear-to-r from-amber-500/25 via-zinc-900/40 to-sky-500/30",
                        ),
                        FuzzNode::row(
                            "absolute inset-0 px-3 items-center justify-between",
                            vec![
                                FuzzNode::row(
                                    "items-center gap-3",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[42px] aspect-square rounded-lg overflow-hidden ring-1 ring-white/15",
                                            FuzzNode::studio_image("w-full h-full object-cover"),
                                        ),
                                        FuzzNode::col(
                                            "gap-0.5",
                                            vec![
                                                FuzzNode::text(
                                                    "Analog Master Bus 04",
                                                    "text-[13px] leading-4 font-semibold tracking-tight text-zinc-100",
                                                ),
                                                FuzzNode::text(
                                                    "96 kHz / 24-bit Float / Stereo",
                                                    "text-[10px] leading-3.5 tabular-nums text-zinc-400",
                                                ),
                                            ],
                                        ),
                                    ],
                                ),
                                FuzzNode::row(
                                    "px-2.5 py-1.5 rounded-lg backdrop-blur-md bg-white/10 border border-white/15 shadow-sm items-center gap-2",
                                    vec![
                                        FuzzNode::empty_box("w-2 h-2 rounded-full bg-amber-400"),
                                        FuzzNode::text(
                                            "-1.4 dBFS",
                                            "text-[11px] leading-4 font-semibold tabular-nums text-zinc-100",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // 4-column channel mixer grid (3 active + 1 muted opacity-45)
                FuzzNode::grid(
                    "w-full grid-cols-4 gap-2.5",
                    vec![
                        channel(
                            "CH 01",
                            "DR",
                            "DRUMS",
                            "-2.1",
                            "LIVE",
                            "px-1.5 py-0.5 rounded bg-amber-400",
                            "w-[82%] h-full rounded-full bg-linear-to-r from-amber-500 to-orange-400",
                            "w-[74%] h-full rounded-full bg-linear-to-r from-amber-500 to-orange-400",
                            "w-2 h-2 rounded-full bg-amber-400",
                            "h-[158px] rounded-xl bg-[#111113] ring-1 ring-white/10 shadow-md p-2.5 justify-between",
                        ),
                        channel(
                            "CH 02",
                            "KY",
                            "KEYS",
                            "-4.5",
                            "LIVE",
                            "px-1.5 py-0.5 rounded bg-sky-400",
                            "w-[64%] h-full rounded-full bg-linear-to-r from-sky-500 to-cyan-400",
                            "w-[68%] h-full rounded-full bg-linear-to-r from-sky-500 to-cyan-400",
                            "w-2 h-2 rounded-full bg-sky-400",
                            "h-[158px] rounded-xl bg-[#111113] ring-1 ring-white/10 shadow-md p-2.5 justify-between",
                        ),
                        channel(
                            "CH 03",
                            "VO",
                            "VOCAL",
                            "-1.2",
                            "PEAK",
                            "px-1.5 py-0.5 rounded bg-rose-400",
                            "w-[90%] h-full rounded-full bg-linear-to-r from-amber-400 to-rose-500",
                            "w-[86%] h-full rounded-full bg-linear-to-r from-amber-400 to-rose-500",
                            "w-2 h-2 rounded-full bg-rose-400",
                            "h-[158px] rounded-xl bg-[#111113] ring-1 ring-white/10 shadow-md p-2.5 justify-between",
                        ),
                        channel(
                            "CH 04",
                            "AX",
                            "AUX 2",
                            "-18.0",
                            "MUTE",
                            "px-1.5 py-0.5 rounded bg-zinc-500",
                            "w-[28%] h-full rounded-full bg-linear-to-r from-zinc-500 to-zinc-400",
                            "w-[24%] h-full rounded-full bg-linear-to-r from-zinc-500 to-zinc-400",
                            "w-2 h-2 rounded-full bg-zinc-600",
                            "h-[158px] rounded-xl bg-[#111113] ring-1 ring-white/10 shadow-md p-2.5 justify-between opacity-45",
                        ),
                    ],
                ),
                // Master stereo level meter bar
                FuzzNode::col(
                    "w-full h-[54px] rounded-xl bg-[#111113] border border-zinc-800 px-3.5 py-2.5 justify-between",
                    vec![
                        FuzzNode::row(
                            "w-full items-center justify-between",
                            vec![
                                FuzzNode::text(
                                    "MASTER STEREO OUT",
                                    "text-[10px] leading-3.5 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::text(
                                    "L -1.4  /  R -1.8 dB",
                                    "text-[10px] leading-3.5 font-semibold tabular-nums text-zinc-200",
                                ),
                            ],
                        ),
                        FuzzNode::box_with(
                            "w-full h-[8px] rounded-full overflow-hidden bg-zinc-800",
                            FuzzNode::empty_box(
                                "w-[84%] h-full rounded-full bg-linear-to-r from-sky-500 via-amber-400 to-rose-500",
                            ),
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "026-matte-obsidian-audio-mixer",
        wave: 9,
        mdn_property: "polished-dark-ui",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/grid-template-columns",
        title: "Matte Obsidian Audio & System Mixer Deck (#111113 Backdrop-Blur, Gradient Meters, Ring, Aspect-Square & Opacity)",
        tested_classes: "bg-[#111113] bg-[#18181b] ring-1 ring-white/10 shadow-lg backdrop-blur-md bg-white/10 aspect-square grid-cols-4 opacity-45 overflow-hidden rounded-full bg-linear-to-r from-sky-500 via-amber-400 to-rose-500 tabular-nums",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 9 / Scene 027: Archival Paper & Ink Editorial Activity Feed (`#FAFAFA` light canvas).
/// Stress-tests `grid-cols`, `line-clamp-2`, `text-decoration` (`underline` + `line-through`),
/// `clip-path`/rounded avatars, `position: absolute` status indicators, `border-radius`, and
/// mixed-weight editorial typography.
fn scene_027_editorial_activity_feed() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-[#fafafa] p-4 flex items-center justify-center",
        FuzzNode::col(
            "w-full h-full rounded-2xl bg-white border border-stone-200 shadow-sm p-4 justify-between",
            vec![
                // Editorial header bar with segmented pill controls
                FuzzNode::row(
                    "w-full items-center justify-between border-b border-stone-200 pb-2.5",
                    vec![
                        FuzzNode::col(
                            "gap-0.5",
                            vec![
                                FuzzNode::text(
                                    "Release Ledger",
                                    "text-[15px] leading-5 font-bold tracking-tight text-stone-950",
                                ),
                                FuzzNode::text(
                                    "ISS v0.3.0 / Dec 15 Verification",
                                    "text-[10px] leading-3.5 tabular-nums text-stone-500",
                                ),
                            ],
                        ),
                        FuzzNode::row(
                            "rounded-lg bg-stone-100 border border-stone-200/80 p-0.5 gap-0.5",
                            vec![
                                FuzzNode::box_with(
                                    "rounded-md bg-stone-900 px-2.5 py-1",
                                    FuzzNode::text(
                                        "All",
                                        "text-[10px] leading-3.5 font-semibold text-white",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "rounded-md px-2.5 py-1",
                                    FuzzNode::text(
                                        "Parity",
                                        "text-[10px] leading-3.5 font-medium text-stone-600",
                                    ),
                                ),
                                FuzzNode::box_with(
                                    "rounded-md px-2.5 py-1",
                                    FuzzNode::text(
                                        "Builds",
                                        "text-[10px] leading-3.5 font-medium text-stone-600",
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
                // Activity feed rows using asymmetric grid, clamped notes, decorations & clipped avatars
                FuzzNode::col(
                    "w-full flex-1 justify-between pt-2.5 gap-2",
                    vec![
                        // Row 1: Monogram avatar + amber status dot + underlined PR reference + 2-line clamp
                        FuzzNode::grid(
                            "w-full grid-cols-[40px_1fr] gap-3 items-start border-b border-stone-100 pb-2.5",
                            vec![
                                FuzzNode::stack(
                                    "relative w-[40px] h-[40px]",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[40px] h-[40px] rounded-full bg-stone-900 flex items-center justify-center",
                                            FuzzNode::text(
                                                "JG",
                                                "text-[12px] leading-4 font-bold tracking-tight text-stone-50",
                                            ),
                                        ),
                                        FuzzNode::empty_box(
                                            "absolute right-0 bottom-0 w-[11px] h-[11px] rounded-full bg-amber-500 ring-2 ring-white",
                                        ),
                                    ],
                                ),
                                FuzzNode::col(
                                    "w-full gap-1",
                                    vec![
                                        FuzzNode::row(
                                            "w-full items-center justify-between",
                                            vec![
                                                FuzzNode::row(
                                                    "items-center gap-1.5",
                                                    vec![
                                                        FuzzNode::text(
                                                            "Jagrit Gumber",
                                                            "text-[12px] leading-4 font-semibold text-stone-950",
                                                        ),
                                                        FuzzNode::text(
                                                            "verified",
                                                            "text-[11px] leading-4 text-stone-500",
                                                        ),
                                                        FuzzNode::text(
                                                            "#503 oracles",
                                                            "text-[11px] leading-4 font-semibold text-stone-900 underline decoration-amber-600 underline-offset-2",
                                                        ),
                                                    ],
                                                ),
                                                FuzzNode::text(
                                                    "09:42",
                                                    "text-[10px] leading-4 tabular-nums text-stone-400",
                                                ),
                                            ],
                                        ),
                                        FuzzNode::text(
                                            "Hardened light-canvas rounded backdrop blur alpha masking and automatic HiDPI scale propagation across both wgpu and tiny-skia pipelines without manual wrapper drift or corner halos.",
                                            "text-[11px] leading-4 text-stone-600 line-clamp-2",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Row 2: Sky monogram avatar + line-through superseded version + 2-line clamp
                        FuzzNode::grid(
                            "w-full grid-cols-[40px_1fr] gap-3 items-start border-b border-stone-100 pb-2.5",
                            vec![
                                FuzzNode::stack(
                                    "relative w-[40px] h-[40px]",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[40px] h-[40px] rounded-full bg-sky-700 flex items-center justify-center",
                                            FuzzNode::text(
                                                "AR",
                                                "text-[12px] leading-4 font-bold tracking-tight text-white",
                                            ),
                                        ),
                                        FuzzNode::empty_box(
                                            "absolute right-0 bottom-0 w-[11px] h-[11px] rounded-full bg-sky-500 ring-2 ring-white",
                                        ),
                                    ],
                                ),
                                FuzzNode::col(
                                    "w-full gap-1",
                                    vec![
                                        FuzzNode::row(
                                            "w-full items-center justify-between",
                                            vec![
                                                FuzzNode::row(
                                                    "items-center gap-1.5",
                                                    vec![
                                                        FuzzNode::text(
                                                            "Ananya Rao",
                                                            "text-[12px] leading-4 font-semibold text-stone-950",
                                                        ),
                                                        FuzzNode::text(
                                                            "tagged",
                                                            "text-[11px] leading-4 text-stone-500",
                                                        ),
                                                        FuzzNode::text(
                                                            "v0.4.0",
                                                            "text-[11px] leading-4 tabular-nums text-stone-400 line-through decoration-stone-400",
                                                        ),
                                                        FuzzNode::text(
                                                            "v0.3.0",
                                                            "text-[11px] leading-4 font-bold tabular-nums text-stone-950",
                                                        ),
                                                    ],
                                                ),
                                                FuzzNode::text(
                                                    "09:18",
                                                    "text-[10px] leading-4 tabular-nums text-stone-400",
                                                ),
                                            ],
                                        ),
                                        FuzzNode::text(
                                            "Aligned workspace crate manifests, exposed core IR value types directly from iss::ir, and validated pure wgpu, tiny-skia, and wasm32 compilation targets with zero compiler warnings.",
                                            "text-[11px] leading-4 text-stone-600 line-clamp-2",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Row 3: Clip-path circle StudioImage avatar + absolute status dot + underlined report link
                        FuzzNode::grid(
                            "w-full grid-cols-[40px_1fr] gap-3 items-start",
                            vec![
                                FuzzNode::stack(
                                    "relative w-[40px] h-[40px]",
                                    vec![
                                        FuzzNode::studio_image(
                                            "w-[40px] h-[40px] object-cover [clip-path:circle(50%_at_50%_50%)]",
                                        ),
                                        FuzzNode::empty_box(
                                            "absolute right-0 bottom-0 w-[11px] h-[11px] rounded-full bg-stone-900 ring-2 ring-white",
                                        ),
                                    ],
                                ),
                                FuzzNode::col(
                                    "w-full gap-1",
                                    vec![
                                        FuzzNode::row(
                                            "w-full items-center justify-between",
                                            vec![
                                                FuzzNode::row(
                                                    "items-center gap-1.5",
                                                    vec![
                                                        FuzzNode::text(
                                                            "Build Ledger",
                                                            "text-[12px] leading-4 font-semibold text-stone-950",
                                                        ),
                                                        FuzzNode::text(
                                                            "archived",
                                                            "text-[11px] leading-4 text-stone-500",
                                                        ),
                                                        FuzzNode::text(
                                                            "27-scene report",
                                                            "text-[11px] leading-4 font-semibold text-stone-900 underline decoration-sky-600 underline-offset-2",
                                                        ),
                                                    ],
                                                ),
                                                FuzzNode::text(
                                                    "08:55",
                                                    "text-[10px] leading-4 tabular-nums text-stone-400",
                                                ),
                                            ],
                                        ),
                                        FuzzNode::text(
                                            "Completed Chromium Tailwind v4 visual parity sweep covering clip-path, backdrop-filter, shadows, grid tracks, text decoration, and real-world archival paper and dark studio cards.",
                                            "text-[11px] leading-4 text-stone-600 line-clamp-2",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "027-editorial-activity-feed",
        wave: 9,
        mdn_property: "polished-feed-ui",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/line-clamp",
        title: "Archival Paper & Ink Editorial Activity Feed (#FAFAFA Grid, Line-Clamp-2, Text-Decoration, Clipped Avatars & Absolute Dots)",
        tested_classes: "bg-[#fafafa] grid-cols-[40px_1fr] line-clamp-2 underline decoration-amber-600 underline-offset-2 line-through decoration-stone-400 [clip-path:circle(50%_at_50%_50%)] absolute right-0 bottom-0 ring-2 ring-white rounded-full tabular-nums",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Wave 10 / Scene 028: MDN `box-decoration-break` (`box-decoration-clone` vs `box-decoration-slice`
/// on solid pills, linear gradients, asymmetric & dashed borders, centered 3-line fragments with shadow,
/// auto-wrapped inline text highlights, arbitrary `[box-decoration-break:clone]`, and tight vertical padding).
fn scene_028_box_decoration_break() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-stone-100 p-3.5",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                // Header strip (light editorial highlight folio)
                FuzzNode::row(
                    "w-full items-center justify-between px-1",
                    vec![
                        FuzzNode::text(
                            "EDITORIAL HIGHLIGHT & QUOTE FOLIO",
                            "text-[11px] leading-4 font-bold tracking-widest text-zinc-900",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-white border border-stone-300 px-2.5 py-0.5 shadow-xs",
                            FuzzNode::text(
                                "BOX-DECORATION-BREAK",
                                "text-[10px] leading-4 font-semibold tracking-wider text-amber-700",
                            ),
                        ),
                    ],
                ),
                // Row 1: Solid clone/slice baseline, Gradient clone/slice, Asymmetric & dashed borders
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Card 1: Solid box-decoration-clone vs box-decoration-slice
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "CLONE VS SLICE",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[98px] justify-between",
                                    vec![
                                        FuzzNode::inline_box(
                                            "Editorial\nClone Pill",
                                            "box-decoration-clone bg-amber-100 border-2 border-amber-500 rounded-lg px-2 py-0.5 text-xs leading-6 font-bold text-zinc-900",
                                        ),
                                        FuzzNode::inline_box(
                                            "Editorial\nSlice Strip",
                                            "box-decoration-slice bg-sky-100 border-2 border-sky-500 rounded-lg px-2 py-0.5 text-xs leading-6 font-bold text-zinc-900",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: Canonical MDN gradient box-decoration-clone vs box-decoration-slice
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "GRADIENT BREAK",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[98px] justify-between",
                                    vec![
                                        FuzzNode::inline_box(
                                            "Gradient\nClone Line",
                                            "box-decoration-clone bg-linear-to-r from-amber-500 to-rose-500 text-white rounded-md px-2 py-0.5 text-xs leading-6 font-bold",
                                        ),
                                        FuzzNode::inline_box(
                                            "Gradient\nSlice Span",
                                            "box-decoration-slice bg-linear-to-r from-sky-600 to-amber-500 text-white rounded-md px-2 py-0.5 text-xs leading-6 font-bold",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: Asymmetric border widths on slice + dashed border on clone
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "ASYM & DASHED",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[98px] justify-between",
                                    vec![
                                        FuzzNode::inline_box(
                                            "Thick End\nSlice Caps",
                                            "box-decoration-slice border-l-4 border-r-4 border-y-2 border-rose-500 bg-rose-50 rounded-xl px-2 py-0.5 text-xs leading-6 font-bold text-rose-900",
                                        ),
                                        FuzzNode::inline_box(
                                            "Dashed Box\nClone Edge",
                                            "box-decoration-clone border-2 border-dashed border-zinc-800 bg-stone-100 rounded-lg px-2 py-0.5 text-xs leading-6 font-semibold text-zinc-900",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: 3-line centered slice + shadow, Real auto-wrapped inline text, Arbitrary prop & tight leading
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Card 4: 3-line centered slice with dark surface & drop shadow
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "3-LINE CENTERED",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[98px] rounded-xl bg-stone-50 border border-stone-200 p-2 flex items-center justify-center",
                                    FuzzNode::inline_box(
                                        "Line One\nMiddle Cut\nLine Three",
                                        "w-full text-center box-decoration-slice bg-zinc-900 text-amber-300 border-2 border-amber-400 rounded-xl px-2.5 py-0.5 shadow-md text-xs leading-7 font-bold",
                                    ),
                                ),
                            ],
                        ),
                        // Card 5: Auto-wrapped inline span highlight inside narrow column
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "INLINE WRAP TEXT",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::box_with(
                                    "block w-full h-[98px] rounded-xl bg-stone-50 border border-stone-200 p-2",
                                    FuzzNode::text(
                                        "Warm copper highlights wrap cleanly",
                                        "inline box-decoration-clone bg-amber-300 border border-amber-600 rounded-md px-1.5 py-0.5 text-xs leading-7 font-bold text-zinc-950",
                                    ),
                                ),
                            ],
                        ),
                        // Card 6: Arbitrary [box-decoration-break:clone] + tight vertical padding overlap
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "[ARB] & TIGHT PY",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[98px] justify-between",
                                    vec![
                                        FuzzNode::inline_box(
                                            "Arbitrary\nProp Clone",
                                            "[box-decoration-break:clone] bg-sky-600 text-white rounded-lg px-2 py-0.5 text-xs leading-6 font-bold",
                                        ),
                                        FuzzNode::inline_box(
                                            "Tight Py\nOverlap",
                                            "box-decoration-clone bg-amber-400/90 border border-zinc-900 rounded-md px-2 py-1 text-xs leading-5 font-bold text-zinc-950",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "028-box-decoration-break-highlight-folio",
        wave: 10,
        mdn_property: "box-decoration-break",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/box-decoration-break",
        title: "Editorial Highlight & Quote Folio (Clone vs Slice, Gradients, Dashed/Asym Borders, Shadows & Arbitrary)",
        tested_classes: "box-decoration-clone box-decoration-slice [box-decoration-break:clone] bg-linear-to-r border-l-4 border-r-4 border-y-2 border-dashed rounded-xl shadow-md text-center inline leading-5 leading-6 leading-7",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Wave 10 / Scene 029: MDN `columns` (`columns-3` balanced masonry, `columns-[44px]` width-derived
/// count + `break-after-column`, fixed `h-[88px]` + `[column-fill:auto]`, multi-line paragraph text
/// fragmentation across `columns-2`, `[column-rule:...]` + `[column-span:all]`, and arbitrary
/// `[columns:2_40px]` + `[column-gap:12px]` + `break-before-column`).
fn scene_029_columns() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-3.5",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                // Header strip (dark architectural broadsheet dispatch)
                FuzzNode::row(
                    "w-full items-center justify-between px-1",
                    vec![
                        FuzzNode::text(
                            "BROADSHEET & MULTI-COLUMN DISPATCH",
                            "text-[11px] leading-4 font-bold tracking-widest text-amber-300",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-zinc-900 border border-zinc-700 px-2.5 py-0.5",
                            FuzzNode::text(
                                "COLUMNS / BREAKS",
                                "text-[10px] leading-4 font-semibold tracking-wider text-sky-300",
                            ),
                        ),
                    ],
                ),
                // Row 1: Balanced 3-col masonry, Width-derived + break-after-column, Fixed-height column-fill auto
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Card 1: columns-3 balanced masonry with break-inside-avoid
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "COLUMNS-3 BALANCE",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::columns(
                                    "w-full columns-3 gap-x-1.5 rounded-lg bg-zinc-950 border border-zinc-800 p-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[24px] mb-1.5 break-inside-avoid rounded bg-amber-500/30 border border-amber-400 flex items-center justify-center",
                                            FuzzNode::text("A1", "text-[9px] leading-3 font-bold text-amber-200"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[34px] mb-1.5 break-inside-avoid rounded bg-sky-500/30 border border-sky-400 flex items-center justify-center",
                                            FuzzNode::text("B2", "text-[9px] leading-3 font-bold text-sky-200"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[28px] mb-1.5 break-inside-avoid rounded bg-rose-500/30 border border-rose-400 flex items-center justify-center",
                                            FuzzNode::text("C3", "text-[9px] leading-3 font-bold text-rose-200"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[22px] mb-1.5 break-inside-avoid rounded bg-stone-700 border border-stone-500 flex items-center justify-center",
                                            FuzzNode::text("D4", "text-[9px] leading-3 font-bold text-stone-100"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[30px] mb-1.5 break-inside-avoid rounded bg-amber-600/40 border border-amber-300 flex items-center justify-center",
                                            FuzzNode::text("E5", "text-[9px] leading-3 font-bold text-amber-100"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: columns-[44px] width auto-fit + forced break-after-column
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "WIDTH & BREAK",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::columns(
                                    "w-full columns-[44px] gap-x-2 rounded-lg bg-zinc-950 border border-zinc-800 p-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[22px] mb-1.5 break-after-column break-inside-avoid rounded bg-amber-500/35 border border-amber-400 flex items-center justify-center",
                                            FuzzNode::text("BRK", "text-[9px] leading-3 font-bold text-amber-100"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[22px] mb-1.5 break-inside-avoid rounded bg-sky-500/30 border border-sky-400 flex items-center justify-center",
                                            FuzzNode::text("C2-A", "text-[9px] leading-3 font-bold text-sky-200"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[22px] mb-1.5 break-inside-avoid rounded bg-sky-500/30 border border-sky-400 flex items-center justify-center",
                                            FuzzNode::text("C2-B", "text-[9px] leading-3 font-bold text-sky-200"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[22px] mb-1.5 break-inside-avoid rounded bg-rose-500/30 border border-rose-400 flex items-center justify-center",
                                            FuzzNode::text("C2-C", "text-[9px] leading-3 font-bold text-rose-200"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: Fixed height h-[88px] + [column-fill:auto] sequential fill
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "FIXED H & FILL",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::columns(
                                    "w-full h-[94px] columns-2 gap-x-2 [column-fill:auto] rounded-lg bg-zinc-950 border border-zinc-800 p-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[20px] mb-1.5 break-inside-avoid rounded bg-sky-500/35 border border-sky-400 flex items-center justify-center",
                                            FuzzNode::text("01", "text-[9px] leading-3 font-bold text-sky-100"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[20px] mb-1.5 break-inside-avoid rounded bg-sky-500/35 border border-sky-400 flex items-center justify-center",
                                            FuzzNode::text("02", "text-[9px] leading-3 font-bold text-sky-100"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[20px] mb-1.5 break-inside-avoid rounded bg-sky-500/35 border border-sky-400 flex items-center justify-center",
                                            FuzzNode::text("03", "text-[9px] leading-3 font-bold text-sky-100"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[20px] mb-1.5 break-inside-avoid rounded bg-amber-500/40 border border-amber-400 flex items-center justify-center",
                                            FuzzNode::text("04", "text-[9px] leading-3 font-bold text-amber-100"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Flowing text across columns-2, Column-rule + column-span:all, Arbitrary [columns:2_40px] + [column-gap:12px]
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Card 4: Real newspaper text fragmentation across columns-2
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "TEXT COLUMN FLOW",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::columns(
                                    "w-full h-[98px] columns-2 gap-x-2.5 rounded-lg bg-zinc-950 border border-zinc-800 p-2",
                                    vec![FuzzNode::text(
                                        "Dispatch bulletins flow across paired columns with balanced ink.",
                                        "text-[10px] leading-3.5 text-zinc-200",
                                    )],
                                ),
                            ],
                        ),
                        // Card 5: [column-rule:2px_solid_#f59e0b] + [column-span:all] full-width headline
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "RULE & SPAN-ALL",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::columns(
                                    "w-full h-[98px] columns-2 gap-x-4 [column-rule:2px_solid_#f59e0b] rounded-lg bg-zinc-950 border border-zinc-800 p-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[22px] mb-1.5 break-inside-avoid rounded bg-sky-500/30 border border-sky-400 flex items-center justify-center",
                                            FuzzNode::text("T1", "text-[9px] leading-3 font-bold text-sky-200"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[22px] mb-1.5 break-inside-avoid rounded bg-sky-500/30 border border-sky-400 flex items-center justify-center",
                                            FuzzNode::text("T2", "text-[9px] leading-3 font-bold text-sky-200"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[22px] mb-1.5 [column-span:all] rounded bg-amber-500 flex items-center justify-center",
                                            FuzzNode::text("SPAN ALL", "text-[9px] leading-3 font-bold text-zinc-950"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[22px] mb-1.5 break-inside-avoid rounded bg-rose-500/30 border border-rose-400 flex items-center justify-center",
                                            FuzzNode::text("B1", "text-[9px] leading-3 font-bold text-rose-200"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[22px] mb-1.5 break-inside-avoid rounded bg-rose-500/30 border border-rose-400 flex items-center justify-center",
                                            FuzzNode::text("B2", "text-[9px] leading-3 font-bold text-rose-200"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 6: Arbitrary [columns:2_40px] + [column-gap:12px] + break-before-column
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "[ARB] SHORTHAND",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::columns(
                                    "w-full h-[98px] [columns:2_40px] [column-gap:12px] rounded-lg bg-zinc-950 border border-zinc-800 p-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[24px] mb-1.5 break-inside-avoid rounded bg-amber-500/35 border border-amber-400 flex items-center justify-center",
                                            FuzzNode::text("S1", "text-[9px] leading-3 font-bold text-amber-100"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[24px] mb-1.5 break-before-column break-inside-avoid rounded bg-rose-500/35 border border-rose-400 flex items-center justify-center",
                                            FuzzNode::text("S2", "text-[9px] leading-3 font-bold text-rose-100"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[24px] mb-1.5 break-inside-avoid rounded bg-sky-500/35 border border-sky-400 flex items-center justify-center",
                                            FuzzNode::text("S3", "text-[9px] leading-3 font-bold text-sky-100"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "029-columns-broadsheet-grid",
        wave: 10,
        mdn_property: "columns",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/columns",
        title: "Broadsheet & Multi-Column Dispatch (Count, Width Auto-Fit, Fixed Height, Breaks, Rule, Span-All & Text Flow)",
        tested_classes: "columns-2 columns-3 columns-[44px] [columns:2_40px] [column-gap:12px] [column-fill:auto] [column-rule:2px_solid_#f59e0b] [column-span:all] gap-x-1.5 gap-x-2 gap-x-4 break-inside-avoid break-after-column break-before-column",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 10 / Scene 030: MDN `place-items` (`place-items-center` + `place-self-*` / `justify-self-*`,
/// `place-content-between` on fixed tracks, `place-items-baseline` across mixed font heights,
/// unsafe `place-items-center` overflow vs Tailwind v4 `place-items-center-safe`, `ml-auto` / `m-auto`
/// overriding `place-items-start`, arbitrary 2-value `[place-items:end_center]` / `[place-self:start_end]`,
/// and CSS Flexbox ignoring `justify-items` under `flex place-items-center`).
fn scene_030_place_items() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-slate-100 p-3.5",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                // Header strip (light precision docking bench)
                FuzzNode::row(
                    "w-full items-center justify-between px-1",
                    vec![
                        FuzzNode::text(
                            "PRECISION ALIGNMENT & DOCKING BENCH",
                            "text-[11px] leading-4 font-bold tracking-widest text-slate-900",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-white border border-slate-300 px-2.5 py-0.5 shadow-xs",
                            FuzzNode::text(
                                "PLACE-ITEMS / CONTENT / SELF",
                                "text-[10px] leading-4 font-semibold tracking-wider text-sky-700",
                            ),
                        ),
                    ],
                ),
                // Row 1: Place-items & place-self overrides, Place-content-between, Place-items-baseline
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Card 1: place-items-center + place-self-start / end / stretch / justify-self-end
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "PLACE-ITEMS & SELF",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::grid(
                                    "w-full h-[98px] grid-cols-2 grid-rows-2 gap-1.5 place-items-center rounded-xl bg-slate-50 border border-slate-200 p-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "place-self-start rounded bg-slate-900 px-1.5 py-0.5",
                                            FuzzNode::text("ST", "text-[10px] leading-4 font-bold text-amber-300"),
                                        ),
                                        FuzzNode::box_with(
                                            "place-self-end rounded bg-amber-500 px-1.5 py-0.5",
                                            FuzzNode::text("END", "text-[10px] leading-4 font-bold text-slate-950"),
                                        ),
                                        FuzzNode::box_with(
                                            "place-self-stretch rounded bg-sky-600 px-1.5 py-0.5 flex items-center justify-center",
                                            FuzzNode::text("STR", "text-[10px] leading-4 font-bold text-white"),
                                        ),
                                        FuzzNode::box_with(
                                            "justify-self-end self-start rounded bg-rose-500 px-1.5 py-0.5",
                                            FuzzNode::text("J-E", "text-[10px] leading-4 font-bold text-white"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: place-content-between on fixed 2x2 grid tracks
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "PLACE-CONTENT",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::grid(
                                    "w-full h-[98px] grid-cols-[44px_44px] grid-rows-[28px_28px] place-content-between rounded-xl bg-slate-50 border border-slate-200 p-2",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-full rounded bg-slate-900 flex items-center justify-center",
                                            FuzzNode::text("01", "text-[10px] leading-4 font-bold text-amber-300"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-full rounded bg-sky-600 flex items-center justify-center",
                                            FuzzNode::text("02", "text-[10px] leading-4 font-bold text-white"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-full rounded bg-amber-500 flex items-center justify-center",
                                            FuzzNode::text("03", "text-[10px] leading-4 font-bold text-slate-950"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-full rounded bg-rose-500 flex items-center justify-center",
                                            FuzzNode::text("04", "text-[10px] leading-4 font-bold text-white"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: place-items-baseline across mixed font sizes & top padding
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "BASELINE GRID",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::grid(
                                    "w-full h-[98px] grid-cols-3 gap-1 place-items-baseline rounded-xl bg-slate-50 border border-slate-200 p-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "rounded bg-amber-100 border border-amber-400 px-1",
                                            FuzzNode::text("Aa", "text-[24px] leading-7 font-bold text-slate-900"),
                                        ),
                                        FuzzNode::box_with(
                                            "rounded bg-sky-100 border border-sky-400 px-1 py-0.5",
                                            FuzzNode::text("BASE", "text-[10px] leading-4 font-bold text-sky-900"),
                                        ),
                                        FuzzNode::box_with(
                                            "rounded bg-rose-100 border border-rose-400 pt-4 pb-0.5 px-1",
                                            FuzzNode::text("PAD", "text-[11px] leading-4 font-bold text-rose-900"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Overflow unsafe vs -safe center, Auto-margin overriding place-items, 2-val arbitrary & flex rule
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Card 4: Oversized child in place-items-center (unsafe) vs place-items-center-safe
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "OVERFLOW & -SAFE",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::row(
                                    "w-full h-[98px] items-center justify-around px-1",
                                    vec![
                                        FuzzNode::grid(
                                            "w-[48px] h-[84px] grid-cols-1 place-items-center rounded-lg border border-dashed border-slate-400 bg-slate-50 p-1",
                                            vec![FuzzNode::box_with(
                                                "w-[64px] h-[26px] rounded bg-amber-500/90 border border-slate-900 flex items-center justify-center",
                                                FuzzNode::text("UNSAFE", "text-[9px] leading-3 font-bold text-slate-950"),
                                            )],
                                        ),
                                        FuzzNode::grid(
                                            "w-[48px] h-[84px] grid-cols-1 place-items-center-safe rounded-lg border border-dashed border-slate-400 bg-slate-50 p-1",
                                            vec![FuzzNode::box_with(
                                                "w-[64px] h-[26px] rounded bg-sky-600/90 border border-slate-900 flex items-center justify-center",
                                                FuzzNode::text("SAFE", "text-[9px] leading-3 font-bold text-white"),
                                            )],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 5: ml-auto and m-auto overriding place-items-start inside grid cells
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "AUTO-MARGIN GRID",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::grid(
                                    "w-full h-[98px] grid-cols-1 grid-rows-2 gap-1.5 place-items-start rounded-xl bg-slate-50 border border-slate-200 p-2",
                                    vec![
                                        FuzzNode::box_with(
                                            "ml-auto rounded-md bg-sky-600 px-2 py-1",
                                            FuzzNode::text("ML-AUTO", "text-[10px] leading-4 font-bold text-white"),
                                        ),
                                        FuzzNode::box_with(
                                            "m-auto rounded-md bg-amber-500 px-2 py-1",
                                            FuzzNode::text("M-AUTO", "text-[10px] leading-4 font-bold text-slate-950"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 6: Arbitrary 2-value [place-items:end_center] / [place-self:start_end] + flex ignores justify-items
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "[2-VAL] & FLEX",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[98px] gap-2 justify-between",
                                    vec![
                                        FuzzNode::grid(
                                            "w-full h-[46px] grid-cols-2 gap-1.5 [place-items:end_center] rounded-lg bg-slate-50 border border-slate-200 p-1",
                                            vec![
                                                FuzzNode::box_with(
                                                    "rounded bg-rose-500 px-1.5 py-0.5",
                                                    FuzzNode::text("E/C", "text-[9px] leading-3 font-bold text-white"),
                                                ),
                                                FuzzNode::box_with(
                                                    "[place-self:start_end] rounded bg-sky-600 px-1.5 py-0.5",
                                                    FuzzNode::text("S/E", "text-[9px] leading-3 font-bold text-white"),
                                                ),
                                            ],
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[44px] flex place-items-center rounded-lg bg-slate-900 p-1.5",
                                            FuzzNode::box_with(
                                                "rounded bg-amber-400 px-2 py-0.5",
                                                FuzzNode::text("FLEX LEFT", "text-[9px] leading-3 font-bold text-slate-950"),
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "030-place-items-alignment-bench",
        wave: 10,
        mdn_property: "place-items",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/place-items",
        title: "Precision Alignment & Docking Bench (Place-Items/Content/Self, Baseline, Safe Overflow, Auto-Margin & Flex Rule)",
        tested_classes: "place-items-center place-items-start place-items-baseline place-items-center-safe [place-items:end_center] place-content-between place-self-start place-self-end place-self-stretch [place-self:start_end] justify-self-end self-start ml-auto m-auto flex",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Wave 11 / Scene 031 (MDN Wave 9 port): MDN `content` (solid & gradient clipped `::before`/`::after`
/// accent bars, inline text pseudo pills & empty dot indicator, in-flow block/flex pseudos,
/// `before:absolute` underlay vs `relative z-10` child paint order, `content-none`, CSS hex escape
/// `\2192`, arbitrary `before:[content:'SPEC']`, and `before:-z-10` halo + floating `after:` badge).
fn scene_031_content() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-stone-100 p-3.5",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                // Header strip (light gallery editorial style)
                FuzzNode::row(
                    "w-full items-center justify-between px-1",
                    vec![
                        FuzzNode::text(
                            "EDITORIAL RELEASE NOTES & PSEUDO DECK",
                            "text-[11px] leading-4 font-bold tracking-widest text-zinc-900",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-white border border-stone-300 px-2.5 py-0.5 shadow-xs",
                            FuzzNode::text(
                                "::BEFORE / ::AFTER",
                                "text-[10px] leading-4 font-semibold tracking-wider text-amber-700",
                            ),
                        ),
                    ],
                ),
                // Row 1: Clipped solid+gradient rails, Inline text pill + dot, In-flow block & flex pseudos
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Card 1: Clipped solid before bar + gradient after ribbon inside overflow-hidden rounded-xl
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "CLIPPED RAILS",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "relative w-full h-[98px] rounded-xl bg-stone-50 border border-stone-300 overflow-hidden pl-4 pr-2.5 py-2 justify-center gap-1 before:content-[''] before:absolute before:inset-y-0 before:left-0 before:w-2 before:bg-amber-500 after:content-[''] after:absolute after:top-0 after:right-0 after:w-12 after:h-2 after:bg-linear-to-r after:from-sky-500 after:to-rose-500",
                                    vec![
                                        FuzzNode::text(
                                            "Build 4.3.3",
                                            "text-[12px] leading-4 font-bold text-zinc-900",
                                        ),
                                        FuzzNode::text(
                                            "Amber left rail + sky-rose top ribbon.",
                                            "text-[10px] leading-3.5 text-stone-600",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: Inline text ::before badge + ::after glyph + empty inline-block dot indicator
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "TEXT PSEUDOS",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[98px] rounded-xl bg-stone-50 border border-stone-200 p-2 justify-between",
                                    vec![
                                        FuzzNode::text(
                                            "Release",
                                            "text-[11px] leading-4 font-semibold text-zinc-900 before:content-['NEW'] before:mr-1.5 before:rounded before:bg-amber-400 before:px-1.5 before:py-0.5 before:text-[9px] before:font-bold before:text-zinc-950 after:content-['*'] after:ml-0.5 after:text-rose-600 after:font-bold",
                                        ),
                                        FuzzNode::text(
                                            "Live Feed",
                                            "text-[11px] leading-4 font-semibold text-zinc-800 before:content-[''] before:inline-block before:w-2.5 before:h-2.5 before:rounded-full before:bg-sky-500 before:mr-1.5",
                                        ),
                                        FuzzNode::text(
                                            "Dot w-2.5 h-2.5",
                                            "text-[10px] leading-4 text-stone-500",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: In-flow block & flex container ::before / ::after
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "IN-FLOW PSEUDO",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[98px] gap-1.5 justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "block w-full rounded-lg bg-zinc-900 px-2 py-1.5 before:block before:content-['STEP_01'] before:text-[9px] before:leading-3 before:font-bold before:tracking-widest before:text-amber-300",
                                            FuzzNode::text(
                                                "Compile tokens",
                                                "text-[11px] leading-4 font-semibold text-white",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full rounded-lg bg-sky-50 border border-sky-300 px-2 py-1.5 flex items-center gap-1.5 before:content-[''] before:w-2.5 before:h-2.5 before:rounded-full before:bg-rose-500 after:content-['OK'] after:ml-auto after:text-[9px] after:font-bold after:text-sky-700",
                                            FuzzNode::text(
                                                "Sync",
                                                "text-[11px] leading-4 font-semibold text-zinc-900",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Underlay paint order vs relative z-10 child, content-none + hex escape + [content:...], -z-10 glow + floating badge
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Card 4: before:absolute underlay MUST sit behind relative z-10 text child!
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "UNDERLAY ORDER",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::box_with(
                                    "relative w-full h-[98px] rounded-xl border border-sky-400 bg-white overflow-hidden p-2.5 flex items-center justify-center before:content-[''] before:absolute before:inset-0 before:bg-sky-500/80",
                                    FuzzNode::col(
                                        "relative z-10 rounded-lg bg-zinc-950/90 px-2.5 py-1.5 items-center gap-0.5",
                                        vec![
                                            FuzzNode::text(
                                                "ABOVE TINT",
                                                "text-[11px] leading-4 font-bold text-amber-300",
                                            ),
                                            FuzzNode::text(
                                                "relative z-10 child",
                                                "text-[9px] leading-3.5 text-stone-200",
                                            ),
                                        ],
                                    ),
                                ),
                            ],
                        ),
                        // Card 5: content-none override, CSS hex escape \2192, and arbitrary before:[content:'SPEC']
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "NONE / ESC / [ARB]",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[98px] gap-1.5 justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full rounded-md bg-stone-100 border border-stone-300 px-2 py-1 before:content-['HIDE'] before:content-none",
                                            FuzzNode::text(
                                                "Suppressed",
                                                "text-[10px] leading-4 font-semibold text-zinc-800",
                                            ),
                                        ),
                                        FuzzNode::text(
                                            "Next",
                                            "text-[11px] leading-4 font-bold text-zinc-900 rounded-md bg-amber-100 border border-amber-300 px-2 py-1 after:content-['_\\2192'] after:text-amber-700",
                                        ),
                                        FuzzNode::box_with(
                                            "w-full rounded-md bg-rose-50 border border-rose-300 px-2 py-1 flex items-center gap-1 before:[content:'SPEC'] before:text-[9px] before:font-bold before:text-rose-700",
                                            FuzzNode::text(
                                                "Arbitrary",
                                                "text-[10px] leading-4 font-semibold text-zinc-900",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 6: isolate + before:-z-10 gradient halo frame + floating after badge
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "HALO & BADGE",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[98px] rounded-xl bg-stone-100 flex items-center justify-center p-2",
                                    FuzzNode::box_with(
                                        "relative isolate w-[112px] h-[64px] rounded-xl bg-white border border-stone-300 p-2 flex items-center justify-center before:content-[''] before:absolute before:-inset-1.5 before:-z-10 before:rounded-2xl before:bg-linear-to-r before:from-amber-400 before:to-rose-500 after:content-['v4.3'] after:absolute after:-top-2.5 after:right-2 after:rounded-full after:bg-zinc-900 after:px-1.5 after:py-0.5 after:text-[9px] after:leading-3 after:font-bold after:text-amber-300",
                                        FuzzNode::text(
                                            "READY",
                                            "text-[12px] leading-4 font-bold tracking-wider text-zinc-900",
                                        ),
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "031-content-editorial-deck",
        wave: 11,
        mdn_property: "content",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/content",
        title: "Editorial Release Notes & Pseudo Deck (Clipped Rails, Inline Dot, Flow Pseudos, Underlay Z, Escapes & Halo)",
        tested_classes: "before:content-[''] before:content-['NEW'] before:content-['STEP_01'] before:content-none before:[content:'SPEC'] after:content-['*'] after:content-['OK'] after:content-['_\\2192'] after:content-['v4.3'] before:inline-block before:block before:absolute before:-z-10 before:bg-linear-to-r after:bg-linear-to-r isolate",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Wave 11 / Scene 032 (MDN Wave 9 port): MDN `box-sizing` (`box-border` vs `box-content` caliper
/// on fixed sizes, percentage `w-1/2` and `w-full` overflow, `min-w`/`max-w` constraints, flex
/// `basis-[58px]`, `text_tw` fixed width, arbitrary `[box-sizing:content-box]`, and grid track overflow).
fn scene_032_box_sizing() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-3.5",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                // Header strip (dark architectural studio caliper)
                FuzzNode::row(
                    "w-full items-center justify-between px-1",
                    vec![
                        FuzzNode::text(
                            "BOX-SIZING CALIPER & SPEC BOARD",
                            "text-[11px] leading-4 font-bold tracking-widest text-amber-300",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-zinc-900 border border-zinc-700 px-2.5 py-0.5",
                            FuzzNode::text(
                                "BORDER / CONTENT",
                                "text-[10px] leading-4 font-semibold tracking-wider text-sky-300",
                            ),
                        ),
                    ],
                ),
                // Row 1: Fixed caliper, Percentage + w-full overflow, Min/Max constraints
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Card 1: Fixed w-[96px] h-[34px] p-2 border-4: border-box (96x34) vs content-box (120x58)
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "FIXED W/H CALIPER",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::col(
                                    "w-full h-[98px] gap-1.5 justify-center",
                                    vec![
                                        FuzzNode::box_with(
                                            "box-border w-[96px] h-[32px] p-1.5 border-4 border-sky-400 bg-sky-500/25 rounded-md flex items-center",
                                            FuzzNode::text(
                                                "BORDER 96",
                                                "text-[10px] leading-4 font-bold text-sky-200 whitespace-nowrap",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "box-content w-[96px] h-[28px] p-2 border-4 border-amber-400 bg-amber-500/25 rounded-md flex items-center",
                                            FuzzNode::text(
                                                "CONTENT 120",
                                                "text-[10px] leading-4 font-bold text-amber-200 whitespace-nowrap",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: Percentage w-1/2 and w-full with box-content inside 104px reference gauge
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "PERCENT + W-FULL",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::col(
                                    "w-[104px] h-[98px] rounded-lg border border-dashed border-zinc-600 bg-zinc-950 p-1 gap-2 justify-center",
                                    vec![
                                        FuzzNode::box_with(
                                            "box-content w-1/2 p-2 border-4 border-sky-400 bg-sky-500/30 rounded",
                                            FuzzNode::text(
                                                "50%+24",
                                                "text-[10px] leading-4 font-bold text-white whitespace-nowrap",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "box-content w-full p-2 border-4 border-rose-400 bg-rose-500/35 rounded",
                                            FuzzNode::text(
                                                "100%+24",
                                                "text-[10px] leading-4 font-bold text-white whitespace-nowrap",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: min-w / max-w with box-content (adds padding + border to min/max floor & cap!)
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "MIN/MAX CONTENT",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::col(
                                    "w-full h-[98px] gap-2 justify-center items-start",
                                    vec![
                                        FuzzNode::box_with(
                                            "box-content min-w-[92px] p-2 border-4 border-amber-400 bg-amber-500/25 rounded-md",
                                            FuzzNode::text(
                                                "MIN 92+24",
                                                "text-[10px] leading-4 font-bold text-amber-200",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "box-content max-w-[76px] p-2 border-4 border-sky-400 bg-sky-500/25 rounded-md",
                                            FuzzNode::text(
                                                "MAX 76 PLUS 24 WRAP",
                                                "text-[10px] leading-3.5 font-bold text-sky-200",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Flex basis content-box, Text widget box-content vs box-border, Arbitrary [box-sizing:...] & Grid
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Card 4: Flex basis-[58px] shrink-0 box-content p-2 border-4 (must be 82px outer, not 58px!)
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "FLEX BASIS CONTENT",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::col(
                                    "w-full h-[98px] gap-2 justify-center",
                                    vec![
                                        FuzzNode::row(
                                            "w-full gap-1.5 rounded-lg bg-zinc-950 border border-zinc-800 p-1.5",
                                            vec![
                                                FuzzNode::box_with(
                                                    "box-content basis-[58px] shrink-0 p-2 border-4 border-amber-400 bg-amber-500/30 rounded flex items-center justify-center",
                                                    FuzzNode::text("82", "text-[10px] leading-4 font-bold text-amber-100"),
                                                ),
                                                FuzzNode::box_with(
                                                    "flex-1 h-[36px] rounded bg-sky-600/80 flex items-center justify-center",
                                                    FuzzNode::text("FLEX", "text-[10px] leading-4 font-bold text-white"),
                                                ),
                                            ],
                                        ),
                                        FuzzNode::text(
                                            "basis 58 + p8*2 + b4*2",
                                            "text-[10px] leading-4 text-zinc-500",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 5: text_tw directly styled with box-border vs box-content + thick border & padding
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "TEXT BOX-CONTENT",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::col(
                                    "w-full h-[98px] gap-2 justify-center items-start",
                                    vec![
                                        FuzzNode::text(
                                            "B-BOX 88",
                                            "box-border w-[88px] p-2 border-4 border-sky-400 bg-zinc-950 rounded-md text-[10px] leading-4 font-bold text-sky-200 whitespace-nowrap",
                                        ),
                                        FuzzNode::text(
                                            "C-BOX 112",
                                            "box-content w-[88px] p-2 border-4 border-rose-400 bg-zinc-950 rounded-md text-[10px] leading-4 font-bold text-rose-200 whitespace-nowrap",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 6: Arbitrary [box-sizing:content-box] + Grid track overflow under box-content
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "[ARB] & GRID BOX",
                                    "text-[10px] leading-4 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::col(
                                    "w-full h-[98px] gap-2 justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "[box-sizing:content-box] w-[86px] h-[22px] p-1.5 border-4 border-rose-400 bg-rose-500/30 rounded-md flex items-center",
                                            FuzzNode::text(
                                                "[CONTENT] 106",
                                                "text-[10px] leading-4 font-bold text-white whitespace-nowrap",
                                            ),
                                        ),
                                        FuzzNode::grid(
                                            "w-full grid-cols-2 gap-1.5 rounded-lg bg-zinc-950 border border-zinc-800 p-1.5",
                                            vec![
                                                FuzzNode::box_with(
                                                    "box-border w-full h-[34px] p-1.5 border-4 border-sky-400 bg-sky-500/25 rounded flex items-center justify-center",
                                                    FuzzNode::text("G1", "text-[10px] leading-4 font-bold text-sky-200"),
                                                ),
                                                FuzzNode::box_with(
                                                    "box-content w-[42px] h-[16px] p-1.5 border-4 border-amber-400 bg-amber-500/25 rounded flex items-center justify-center",
                                                    FuzzNode::text("G2", "text-[10px] leading-4 font-bold text-amber-200"),
                                                ),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "032-box-sizing-caliper-board",
        wave: 11,
        mdn_property: "box-sizing",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/box-sizing",
        title: "Architectural Caliper & Box-Sizing Board (Fixed, Percent/Full Overflow, Min/Max, Flex Basis, Text & Arbitrary)",
        tested_classes: "box-border box-content [box-sizing:content-box] w-[96px] w-1/2 w-full min-w-[92px] max-w-[76px] basis-[58px] shrink-0 grid-cols-2 p-2 border-4",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 11 / Scene 033 (MDN Wave 9 port): MDN `object-fit` (`object-cover` + `rounded-2xl`/`rounded-full`
/// clipping without `overflow-hidden`, `object-contain` + `object-left` + padding letterbox, `object-none`
/// vs `object-scale-down object-bottom`, `object-fill` vs intrinsic auto-ratio `w-[66px]`,
/// arbitrary `object-[15%_85%]`/`object-[85%_15%]`, `[object-fit:cover]`/`[object-position:...]`,
/// and `box-content` padding on a replaced `<img>`).
fn scene_033_object_fit() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-stone-100 p-3.5",
        FuzzNode::col(
            "w-full h-full gap-2.5",
            vec![
                // Header strip (light print studio proofsheet)
                FuzzNode::row(
                    "w-full items-center justify-between px-1",
                    vec![
                        FuzzNode::text(
                            "CAMERA FRAMING & PRINT CROP STUDIO",
                            "text-[11px] leading-4 font-bold tracking-widest text-zinc-900",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-white border border-stone-300 px-2.5 py-0.5 shadow-xs",
                            FuzzNode::text(
                                "OBJECT-FIT / POSITION",
                                "text-[10px] leading-4 font-semibold tracking-wider text-sky-700",
                            ),
                        ),
                    ],
                ),
                // Row 1: Cover + rounded-2xl/full clip, Contain + padding + object-left, None vs Scale-Down
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Mount 1: object-cover + object-top-left/bottom-right + rounded-2xl / rounded-full WITHOUT overflow-hidden
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "COVER + ROUNDED",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::row(
                                    "w-full h-[98px] items-center justify-around",
                                    vec![
                                        FuzzNode::studio_image(
                                            "w-[60px] h-[88px] object-cover object-top-left rounded-2xl border-2 border-zinc-900",
                                        ),
                                        FuzzNode::studio_image(
                                            "w-[60px] h-[88px] object-cover object-bottom-right rounded-full border-2 border-amber-500",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Mount 2: object-contain + object-left + padding + dark matte background
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "CONTAIN + LEFT",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[98px] justify-between",
                                    vec![
                                        FuzzNode::studio_image(
                                            "w-[134px] h-[68px] object-contain object-left bg-zinc-900 p-2 border-2 border-stone-400 rounded-xl",
                                        ),
                                        FuzzNode::text(
                                            "p-2 matte + right gap",
                                            "text-[10px] leading-4 text-stone-500",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Mount 3: object-none object-center vs object-scale-down object-bottom
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "NONE / SCALE-DOWN",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::row(
                                    "w-full h-[98px] items-center justify-around",
                                    vec![
                                        FuzzNode::studio_image(
                                            "w-[62px] h-[88px] object-none object-center bg-zinc-900 border border-stone-400 rounded-lg",
                                        ),
                                        FuzzNode::studio_image(
                                            "w-[62px] h-[88px] object-scale-down object-bottom bg-zinc-900 border border-stone-400 rounded-lg",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Fill vs Auto-Ratio width-only, Arbitrary object-[x_y], Arbitrary [object-fit]/[object-position] + box-content
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Mount 4: object-fill stretch + width-only intrinsic auto-ratio replaced sizing
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "FILL & AUTO-RATIO",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[98px] gap-1.5 overflow-hidden",
                                    vec![
                                        FuzzNode::studio_image(
                                            "w-[134px] h-[36px] object-fill rounded-lg border border-stone-400",
                                        ),
                                        FuzzNode::row(
                                            "w-full items-center gap-2",
                                            vec![
                                                FuzzNode::studio_image(
                                                    "w-[66px] rounded-md border-2 border-sky-500",
                                                ),
                                                FuzzNode::text(
                                                    "66x44\nauto H",
                                                    "text-[10px] leading-3.5 font-semibold text-stone-600",
                                                ),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Mount 5: Arbitrary object-[15%_85%] and object-[85%_15%] positioning
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "OBJECT-[X%_Y%]",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::row(
                                    "w-full h-[98px] items-center justify-around",
                                    vec![
                                        FuzzNode::studio_image(
                                            "w-[60px] h-[88px] object-cover object-[15%_85%] rounded-xl border-2 border-sky-500",
                                        ),
                                        FuzzNode::studio_image(
                                            "w-[60px] h-[88px] object-none object-[85%_15%] rounded-xl border-2 border-amber-500",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Mount 6: Arbitrary [object-fit:cover] [object-position:100%_100%] + box-content img padding
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "[ARB] & CONTENT-IMG",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[98px] gap-2 justify-center items-start",
                                    vec![
                                        FuzzNode::studio_image(
                                            "w-[134px] h-[38px] [object-fit:cover] [object-position:100%_100%] rounded-lg border-2 border-rose-500",
                                        ),
                                        FuzzNode::studio_image(
                                            "w-[104px] h-[34px] object-contain box-content p-1.5 border-2 border-zinc-800 bg-amber-100 rounded-lg",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "033-object-fit-framing-studio",
        wave: 11,
        mdn_property: "object-fit",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/object-fit",
        title: "Camera Framing & Print Crop Studio (Cover+Rounded, Contain+Padding, None/Scale-Down, Auto-Ratio & Arbitrary Position)",
        tested_classes: "object-cover object-contain object-fill object-none object-scale-down object-top-left object-bottom-right object-left object-center object-bottom object-[15%_85%] object-[85%_15%] [object-fit:cover] [object-position:100%_100%] rounded-2xl rounded-full box-content",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Wave 12 / Scene 034 (MDN Wave 11 port): MDN `border-style` (dashed, dotted, double, none/hidden,
/// 3D groove/ridge, multi-side shorthand, multi-color rounded arcs, asymmetric double, and divide styles).
fn scene_034_border_style() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-stone-100 p-4",
        FuzzNode::col(
            "w-full h-full gap-2.5 justify-between",
            vec![
                // Header
                FuzzNode::row(
                    "w-full items-center justify-between px-1",
                    vec![
                        FuzzNode::text(
                            "DRAFTING BORDER & RULE SPECIMEN",
                            "text-[11px] leading-4 font-bold tracking-widest text-slate-900",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-white border border-stone-300 px-2.5 py-0.5 shadow-xs",
                            FuzzNode::text(
                                "BORDER-STYLE / DIVIDE",
                                "text-[10px] leading-4 font-semibold tracking-wider text-amber-700",
                            ),
                        ),
                    ],
                ),
                // Row 1: Dashed & Dotted, Double & None vs Transparent, 4-Color Rounded Dashed
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Card 1: Uniform rounded dashed & dotted 4px borders
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "DASHED & DOTTED",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[96px] gap-2 justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[44px] rounded-xl border-4 border-dashed border-slate-900 bg-amber-50 flex items-center justify-center",
                                            FuzzNode::text(
                                                "DASH 4PX",
                                                "text-[10px] leading-4 font-bold tracking-wider text-slate-900",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[44px] rounded-xl border-4 border-dotted border-sky-700 bg-sky-50 flex items-center justify-center",
                                            FuzzNode::text(
                                                "DOT 4PX",
                                                "text-[10px] leading-4 font-bold tracking-wider text-sky-900",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: Double 6px + border-none width collapse vs border-transparent
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "DOUBLE & NONE",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[96px] gap-2 justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[44px] rounded-xl border-[6px] border-double border-rose-600 bg-rose-50 flex items-center justify-center",
                                            FuzzNode::text(
                                                "DOUBLE 6PX",
                                                "text-[10px] leading-4 font-bold tracking-wider text-rose-900",
                                            ),
                                        ),
                                        FuzzNode::row(
                                            "w-full h-[44px] gap-1.5",
                                            vec![
                                                FuzzNode::box_with(
                                                    "flex-1 h-full rounded-lg border-4 border-none bg-amber-200 p-1 flex items-start",
                                                    FuzzNode::box_with(
                                                        "w-full h-full rounded bg-slate-900 flex items-center justify-center",
                                                        FuzzNode::text(
                                                            "NONE",
                                                            "text-[9px] leading-3 font-bold text-amber-300",
                                                        ),
                                                    ),
                                                ),
                                                FuzzNode::box_with(
                                                    "flex-1 h-full rounded-lg border-4 border-transparent bg-sky-200 p-1 flex items-start",
                                                    FuzzNode::box_with(
                                                        "w-full h-full rounded bg-slate-900 flex items-center justify-center",
                                                        FuzzNode::text(
                                                            "TRANS",
                                                            "text-[9px] leading-3 font-bold text-sky-300",
                                                        ),
                                                    ),
                                                ),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: 4-color rounded dashed border (exposes non-uniform SDF bypass)
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "MULTI-COLOR ARC",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[96px] rounded-2xl border-4 border-dashed border-t-amber-500 border-r-sky-600 border-b-rose-500 border-l-slate-900 bg-stone-50 flex items-center justify-center",
                                    FuzzNode::col(
                                        "items-center gap-0.5",
                                        vec![
                                            FuzzNode::text(
                                                "4-COLOR",
                                                "text-[11px] leading-4 font-bold text-slate-900",
                                            ),
                                            FuzzNode::text(
                                                "DASHED 2XL",
                                                "text-[9px] leading-3 font-semibold tracking-wider text-stone-500",
                                            ),
                                        ],
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: 3D Groove & Ridge, 4-Side Shorthand + Asymmetric Double, Divide Styles
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Card 4: Arbitrary 3D border styles (groove & ridge)
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "3D GROOVE & RIDGE",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[96px] gap-2 justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[44px] rounded-lg border-[6px] border-amber-500 [border-style:groove] bg-stone-50 flex items-center justify-center",
                                            FuzzNode::text(
                                                "GROOVE 6PX",
                                                "text-[10px] leading-4 font-bold tracking-wider text-amber-900",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[44px] rounded-lg border-[6px] border-sky-600 [border-style:ridge] bg-stone-50 flex items-center justify-center",
                                            FuzzNode::text(
                                                "RIDGE 6PX",
                                                "text-[10px] leading-4 font-bold tracking-wider text-sky-900",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 5: 4-side CSS border-style shorthand + asymmetric rounded double
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "4-SIDE & ASYM DBL",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[96px] gap-2 justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[44px] border-4 border-slate-800 [border-style:dashed_solid_dotted_double] bg-amber-50 flex items-center justify-center",
                                            FuzzNode::text(
                                                "4-SIDE MIX",
                                                "text-[10px] leading-4 font-bold tracking-wider text-slate-900",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[44px] rounded-xl border-t-8 border-r-4 border-b-8 border-l-4 border-double border-t-amber-600 border-r-sky-600 border-b-rose-600 border-l-slate-900 bg-white flex items-center justify-center",
                                            FuzzNode::text(
                                                "ASYM DOUBLE",
                                                "text-[9px] leading-3 font-bold tracking-wider text-slate-800",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 6: divide-y-2 divide-dashed + divide-x-4 divide-double
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "DIVIDE STYLES",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[96px] gap-2 justify-between",
                                    vec![
                                        FuzzNode::col(
                                            "w-full rounded-lg border border-stone-200 bg-stone-50 divide-y-2 divide-dashed divide-amber-600",
                                            vec![
                                                FuzzNode::box_with(
                                                    "w-full px-2 py-0.5",
                                                    FuzzNode::text("ROW A / DASH", "text-[9px] leading-4 font-semibold text-slate-800"),
                                                ),
                                                FuzzNode::box_with(
                                                    "w-full px-2 py-0.5",
                                                    FuzzNode::text("ROW B / DASH", "text-[9px] leading-4 font-semibold text-slate-800"),
                                                ),
                                                FuzzNode::box_with(
                                                    "w-full px-2 py-0.5",
                                                    FuzzNode::text("ROW C / DASH", "text-[9px] leading-4 font-semibold text-slate-800"),
                                                ),
                                            ],
                                        ),
                                        FuzzNode::row(
                                            "w-full h-[30px] rounded-lg border border-stone-200 bg-sky-50 divide-x-4 divide-double divide-sky-700 items-center",
                                            vec![
                                                FuzzNode::box_with(
                                                    "flex-1 h-full flex items-center justify-center",
                                                    FuzzNode::text("D1", "text-[9px] leading-3 font-bold text-sky-900"),
                                                ),
                                                FuzzNode::box_with(
                                                    "flex-1 h-full flex items-center justify-center",
                                                    FuzzNode::text("D2", "text-[9px] leading-3 font-bold text-sky-900"),
                                                ),
                                                FuzzNode::box_with(
                                                    "flex-1 h-full flex items-center justify-center",
                                                    FuzzNode::text("D3", "text-[9px] leading-3 font-bold text-sky-900"),
                                                ),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "034-border-style-drafting-folio",
        wave: 12,
        mdn_property: "border-style",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/border-style",
        title: "Drafting Border & Rule Specimen (Solid, Dashed, Dotted, Double, 3D Groove/Ridge, Multi-Side & Dividers)",
        tested_classes: "border-dashed border-dotted border-double border-none border-transparent [border-style:groove] [border-style:ridge] [border-style:dashed_solid_dotted_double] border-t-8 border-r-4 border-b-8 border-l-4 divide-y-2 divide-dashed divide-x-4 divide-double",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Wave 12 / Scene 035 (MDN Wave 11 port): MDN `background-size` (bg-cover, bg-contain, single-axis
/// auto ratio, bg-repeat-round, bg-repeat-space + bg-center, gradient bg-size, bg-origin-content, arbitrary).
fn scene_035_background_size() -> FuzzScene {
    // 32x16 (2:1 aspect ratio) calibration tile: slate frame, amber left half, sky right half, rose corner notch.
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-slate-100 p-4",
        FuzzNode::col(
            "w-full h-full gap-2.5 justify-between",
            vec![
                // Header
                FuzzNode::row(
                    "w-full items-center justify-between px-1",
                    vec![
                        FuzzNode::text(
                            "TILE & PATTERN SIZING ATELIER",
                            "text-[11px] leading-4 font-bold tracking-widest text-slate-900",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-white border border-slate-300 px-2.5 py-0.5 shadow-xs",
                            FuzzNode::text(
                                "BACKGROUND-SIZE / REPEAT",
                                "text-[10px] leading-4 font-semibold tracking-wider text-sky-700",
                            ),
                        ),
                    ],
                ),
                // Row 1: Cover + Rounded, Contain & Auto-Height, Repeat-Round
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Card 1: bg-cover bg-center inside rounded-2xl (tests clipping & corner radius)
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "COVER + ROUNDED",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::empty_box(
                                    "w-full h-[96px] rounded-2xl border-2 border-slate-900 bg-slate-200 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-cover bg-center bg-no-repeat",
                                ),
                            ],
                        ),
                        // Card 2: bg-contain + bg-size-[auto_24px] single-axis intrinsic ratio
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "CONTAIN & AUTO-H",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[96px] gap-1.5 justify-between",
                                    vec![
                                        FuzzNode::empty_box(
                                            "w-full h-[45px] rounded-lg border border-slate-400 bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-contain bg-center bg-no-repeat",
                                        ),
                                        FuzzNode::empty_box(
                                            "w-full h-[45px] rounded-lg border border-slate-400 bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[auto_24px] bg-center bg-no-repeat",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: bg-repeat-round rescaling tile to exact integer fit
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "REPEAT-ROUND",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::empty_box(
                                    "w-full h-[96px] rounded-xl border border-slate-400 bg-white bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[38px_22px] bg-repeat-round",
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Repeat-Space + bg-center, Gradient bg-size, [background-size:...] + bg-origin-content
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Card 4: bg-repeat-space with bg-center (W3C ignores position when >= 2 tiles fit)
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "SPACE + CENTER",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::empty_box(
                                    "w-full h-[96px] rounded-xl border border-slate-400 bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[34px_20px] bg-repeat-space bg-center",
                                ),
                            ],
                        ),
                        // Card 5: Gradient bg-size tiling + 50% bottom-right no-repeat
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "GRADIENT BG-SIZE",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[96px] gap-1.5 justify-between",
                                    vec![
                                        FuzzNode::empty_box(
                                            "w-full h-[45px] rounded-lg border border-slate-400 bg-slate-900 bg-linear-to-br from-amber-400 to-rose-500 bg-size-[22px_22px] bg-repeat",
                                        ),
                                        FuzzNode::empty_box(
                                            "w-full h-[45px] rounded-lg border border-slate-400 bg-slate-900 bg-radial from-sky-400 to-slate-900 bg-size-[50%_50%] bg-no-repeat bg-bottom-right",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 6: Arbitrary [background-size:36px_18px] + bg-origin-content 100% 100%
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "[ARB] & ORIGIN",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[96px] gap-1.5 justify-between",
                                    vec![
                                        FuzzNode::empty_box(
                                            "w-full h-[45px] rounded-lg border border-slate-400 bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] [background-size:36px_18px] bg-repeat-x bg-center",
                                        ),
                                        FuzzNode::empty_box(
                                            "w-full h-[45px] rounded-lg border-4 border-amber-500/40 p-2 bg-slate-900 bg-origin-content bg-clip-border bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[100%_100%] bg-no-repeat",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "035-background-size-tile-atelier",
        wave: 12,
        mdn_property: "background-size",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/background-size",
        title: "Tile & Pattern Sizing Atelier (Cover, Contain, Single-Axis Auto, Round, Space, Gradient Tile & Arbitrary)",
        tested_classes: "bg-cover bg-contain bg-size-[auto_24px] bg-size-[38px_22px] bg-size-[34px_20px] bg-size-[22px_22px] bg-size-[50%_50%] bg-size-[100%_100%] [background-size:36px_18px] bg-repeat-round bg-repeat-space bg-repeat-x bg-no-repeat bg-origin-content bg-clip-border bg-bottom-right",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Wave 12 / Scene 036 (MDN Wave 11 port): MDN `isolation` (`isolate` vs `isolation-auto`, implicit
/// stacking contexts `relative z-10` & `opacity-95`, `-z-10` trapping, `backdrop-blur-md` backdrop
/// root rule, nested `isolate`, and arbitrary `[isolation:isolate]`).
fn scene_036_isolation() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-slate-950 p-4",
        FuzzNode::col(
            "w-full h-full gap-2.5 justify-between",
            vec![
                // Header
                FuzzNode::row(
                    "w-full items-center justify-between px-1",
                    vec![
                        FuzzNode::text(
                            "OPTICAL ISOLATION & STACKING CHAMBER",
                            "text-[11px] leading-4 font-bold tracking-widest text-slate-100",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-slate-900 border border-slate-700 px-2.5 py-0.5",
                            FuzzNode::text(
                                "ISOLATE / AUTO / CONTEXTS",
                                "text-[10px] leading-4 font-semibold tracking-wider text-amber-300",
                            ),
                        ),
                    ],
                ),
                // Row 1: Auto vs Isolate, Implicit z-10 & opacity-95, -z-10 Trap Test
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Card 1: Baseline isolation-auto vs isolate with mix-blend-difference siblings
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-slate-900 border border-slate-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "AUTO VS ISOLATE",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-400",
                                ),
                                FuzzNode::row(
                                    "w-full h-[96px] gap-1.5",
                                    vec![
                                        FuzzNode::stack(
                                            "relative flex-1 h-full rounded-xl bg-sky-400 overflow-hidden",
                                            vec![FuzzNode::stack(
                                                "absolute inset-0 isolation-auto",
                                                vec![
                                                    FuzzNode::empty_box(
                                                        "absolute left-2 top-2 w-8 h-8 rounded-full bg-amber-400",
                                                    ),
                                                    FuzzNode::empty_box(
                                                        "absolute right-2 bottom-2 w-9 h-9 rounded-full bg-white mix-blend-difference",
                                                    ),
                                                ],
                                            )],
                                        ),
                                        FuzzNode::stack(
                                            "relative flex-1 h-full rounded-xl bg-sky-400 overflow-hidden",
                                            vec![FuzzNode::stack(
                                                "absolute inset-0 isolate",
                                                vec![
                                                    FuzzNode::empty_box(
                                                        "absolute left-2 top-2 w-8 h-8 rounded-full bg-amber-400",
                                                    ),
                                                    FuzzNode::empty_box(
                                                        "absolute right-2 bottom-2 w-9 h-9 rounded-full bg-white mix-blend-difference",
                                                    ),
                                                ],
                                            )],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: Implicit stacking contexts (relative z-10 & opacity-95) must isolate mix-blend
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-slate-900 border border-slate-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "IMPLICIT Z10 / OP95",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-400",
                                ),
                                FuzzNode::row(
                                    "w-full h-[96px] gap-1.5 rounded-xl bg-sky-400 p-2 items-center justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "relative z-10 flex-1 h-full rounded-lg border border-slate-900/30 flex items-center justify-center",
                                            FuzzNode::box_with(
                                                "rounded-md bg-white px-2 py-1 mix-blend-difference",
                                                FuzzNode::text(
                                                    "Z-10",
                                                    "text-[10px] leading-4 font-bold text-slate-950",
                                                ),
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "opacity-95 flex-1 h-full rounded-lg border border-slate-900/30 flex items-center justify-center",
                                            FuzzNode::box_with(
                                                "rounded-md bg-white px-2 py-1 mix-blend-difference",
                                                FuzzNode::text(
                                                    "OP95",
                                                    "text-[10px] leading-4 font-bold text-slate-950",
                                                ),
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: -z-10 trapping inside isolation-auto vs isolate
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-slate-900 border border-slate-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "-Z-10 TRAP TEST",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-400",
                                ),
                                FuzzNode::stack(
                                    "relative w-full h-[96px] rounded-xl bg-slate-800 p-2",
                                    vec![FuzzNode::row(
                                        "w-full h-full gap-2",
                                        vec![
                                            FuzzNode::stack(
                                                "relative flex-1 h-full rounded-lg bg-white p-1.5 isolation-auto",
                                                vec![
                                                    FuzzNode::empty_box(
                                                        "absolute inset-x-1 top-5 h-7 -z-10 rounded bg-amber-500",
                                                    ),
                                                    FuzzNode::box_with(
                                                        "relative w-full h-full flex items-center justify-center",
                                                        FuzzNode::text(
                                                            "AUTO",
                                                            "text-[10px] leading-4 font-bold text-slate-950",
                                                        ),
                                                    ),
                                                ],
                                            ),
                                            FuzzNode::stack(
                                                "relative flex-1 h-full rounded-lg bg-white p-1.5 isolate",
                                                vec![
                                                    FuzzNode::empty_box(
                                                        "absolute inset-x-1 top-5 h-7 -z-10 rounded bg-amber-500",
                                                    ),
                                                    FuzzNode::box_with(
                                                        "relative w-full h-full flex items-center justify-center",
                                                        FuzzNode::text(
                                                            "ISO",
                                                            "text-[10px] leading-4 font-bold text-slate-950",
                                                        ),
                                                    ),
                                                ],
                                            ),
                                        ],
                                    )],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Isolate + Backdrop-Blur, Nested Isolate, [isolation:isolate]
                FuzzNode::row(
                    "w-full h-[145px] gap-2.5 justify-between",
                    vec![
                        // Card 4: isolate + mix-blend + backdrop-blur-md
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-slate-900 border border-slate-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "ISO + BACKDROP",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-400",
                                ),
                                FuzzNode::stack(
                                    "relative w-full h-[96px] rounded-xl overflow-hidden",
                                    vec![
                                        FuzzNode::row(
                                            "w-full h-full",
                                            vec![
                                                FuzzNode::empty_box("flex-1 h-full bg-amber-400"),
                                                FuzzNode::empty_box("flex-1 h-full bg-sky-500"),
                                                FuzzNode::empty_box("flex-1 h-full bg-rose-500"),
                                            ],
                                        ),
                                        FuzzNode::col(
                                            "absolute inset-0 isolate p-2 justify-between",
                                            vec![
                                                FuzzNode::box_with(
                                                    "self-start rounded bg-white px-2 py-0.5 mix-blend-difference",
                                                    FuzzNode::text(
                                                        "ISO BLEND",
                                                        "text-[9px] leading-3 font-bold text-slate-950",
                                                    ),
                                                ),
                                                FuzzNode::box_with(
                                                    "w-full rounded-lg bg-slate-950/35 border border-white/35 backdrop-blur-md px-2 py-1.5 flex items-center justify-center",
                                                    FuzzNode::text(
                                                        "STILL BLURS",
                                                        "text-[9px] leading-3 font-bold tracking-wider text-white",
                                                    ),
                                                ),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 5: Nested isolate with translucent self fill + sibling blend
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-slate-900 border border-slate-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "NESTED ISOLATE",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-400",
                                ),
                                FuzzNode::stack(
                                    "relative w-full h-[96px] rounded-xl bg-amber-400 p-2 isolate overflow-hidden",
                                    vec![FuzzNode::stack(
                                        "relative w-full h-full rounded-lg bg-sky-600/35 border border-white/40 isolate overflow-hidden",
                                        vec![
                                            FuzzNode::empty_box(
                                                "absolute left-2 top-2 w-12 h-10 rounded bg-rose-500",
                                            ),
                                            FuzzNode::empty_box(
                                                "absolute right-2 bottom-2 w-12 h-10 rounded bg-white mix-blend-difference",
                                            ),
                                        ],
                                    )],
                                ),
                            ],
                        ),
                        // Card 6: Arbitrary [isolation:isolate] vs isolation-auto with mix-blend-multiply
                        FuzzNode::col(
                            "w-[156px] h-full rounded-2xl bg-slate-900 border border-slate-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "[ARB] MULTIPLY",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-400",
                                ),
                                FuzzNode::row(
                                    "w-full h-[96px] gap-1.5 rounded-xl bg-amber-400 p-2 items-center justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "isolation-auto flex-1 h-full rounded-lg border border-slate-900/25 flex items-center justify-center",
                                            FuzzNode::box_with(
                                                "rounded-md bg-sky-500 px-2 py-1.5 mix-blend-multiply",
                                                FuzzNode::text(
                                                    "AUTO",
                                                    "text-[10px] leading-4 font-bold text-white",
                                                ),
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "[isolation:isolate] flex-1 h-full rounded-lg border border-slate-900/25 flex items-center justify-center",
                                            FuzzNode::box_with(
                                                "rounded-md bg-sky-500 px-2 py-1.5 mix-blend-multiply",
                                                FuzzNode::text(
                                                    "[ISO]",
                                                    "text-[10px] leading-4 font-bold text-white",
                                                ),
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "036-isolation-stacking-chamber",
        wave: 12,
        mdn_property: "isolation",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/isolation",
        title: "Optical Isolation & Stacking Chamber (Auto vs Isolate, Implicit Contexts, -Z Trap, Backdrop Root & Arbitrary)",
        tested_classes: "isolate isolation-auto [isolation:isolate] mix-blend-difference mix-blend-multiply relative z-10 -z-10 opacity-95 backdrop-blur-md",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 12 / Scene 037 (MDN Wave 14 port): MDN `mask-composite` - Optical Stencil & Aperture Mask Lab.
///
/// Exercises Tailwind CSS v4 multi-layer mask compositing (`mask-add`, `mask-subtract`,
/// `mask-intersect`, `mask-exclude`), 3-layer edge + radial stacks, `mask-alpha` vs
/// `mask-luminance`, `mask-clip-content` + `mask-origin-content`, tiled
/// `mask-size-[22px_22px] mask-repeat-space mask-center`, and arbitrary multi-layer
/// `[mask-image:...]` + `[mask-composite:...]`.
fn scene_037_mask_composite() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-3",
        FuzzNode::col(
            "w-full h-full gap-2",
            vec![
                // Header
                FuzzNode::row(
                    "w-full h-[30px] items-center justify-between border-b border-zinc-800 pb-1.5",
                    vec![
                        FuzzNode::row(
                            "items-center gap-2",
                            vec![
                                FuzzNode::box_with(
                                    "rounded bg-amber-400 px-1.5 py-0.5",
                                    FuzzNode::text(
                                        "MASK 037",
                                        "text-[9px] leading-3 font-mono font-bold text-zinc-950",
                                    ),
                                ),
                                FuzzNode::text(
                                    "Optical Stencil & Aperture Mask Lab",
                                    "text-[13px] leading-4 font-bold tracking-tight text-stone-100",
                                ),
                            ],
                        ),
                        FuzzNode::text(
                            "mask-composite / mode / clip",
                            "text-[9px] leading-3 font-mono text-zinc-400",
                        ),
                    ],
                ),
                // Row 1: Intersect vs Add, Subtract vs Exclude, 3-Layer Edge + Radial
                FuzzNode::row(
                    "w-full h-[145px] gap-2",
                    vec![
                        // Card 1: mask-intersect vs mask-add (2-layer edge masks)
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2 justify-between",
                            vec![
                                FuzzNode::text(
                                    "INTERSECT VS ADD",
                                    "text-[8px] leading-3 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::col(
                                    "w-full h-[112px] gap-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[53px] rounded-xl bg-zinc-950 border border-zinc-800 p-1",
                                            FuzzNode::box_with(
                                                "w-full h-full rounded-lg bg-linear-to-br from-amber-300 via-orange-500 to-red-600 mask-r-from-45% mask-r-to-85% mask-b-from-45% mask-b-to-85% mask-intersect p-1.5",
                                                FuzzNode::text(
                                                    "INTERSECT",
                                                    "text-[8px] leading-3 font-mono font-bold text-zinc-950",
                                                ),
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[53px] rounded-xl bg-zinc-950 border border-zinc-800 p-1",
                                            FuzzNode::box_with(
                                                "w-full h-full rounded-lg bg-linear-to-br from-amber-300 via-orange-500 to-red-600 mask-r-from-45% mask-r-to-85% mask-b-from-45% mask-b-to-85% mask-add p-1.5",
                                                FuzzNode::text(
                                                    "ADD",
                                                    "text-[8px] leading-3 font-mono font-bold text-zinc-950",
                                                ),
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: mask-subtract (non-commutative) vs mask-exclude (XOR)
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2 justify-between",
                            vec![
                                FuzzNode::text(
                                    "SUBTRACT VS EXCLUDE",
                                    "text-[8px] leading-3 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::col(
                                    "w-full h-[112px] gap-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[53px] rounded-xl bg-zinc-950 border border-zinc-800 p-1",
                                            FuzzNode::box_with(
                                                "w-full h-full rounded-lg bg-linear-to-r from-sky-400 via-amber-300 to-red-500 mask-linear-90 mask-linear-from-black mask-linear-from-20% mask-linear-to-transparent mask-linear-to-85% mask-radial-from-black mask-radial-from-35% mask-radial-to-transparent mask-radial-to-70% mask-circle mask-subtract p-1.5",
                                                FuzzNode::text(
                                                    "SUBTRACT",
                                                    "text-[8px] leading-3 font-mono font-bold text-zinc-950",
                                                ),
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[53px] rounded-xl bg-zinc-950 border border-zinc-800 p-1",
                                            FuzzNode::box_with(
                                                "w-full h-full rounded-lg bg-linear-to-r from-sky-400 via-amber-300 to-red-500 mask-linear-90 mask-linear-from-black mask-linear-from-20% mask-linear-to-transparent mask-linear-to-85% mask-radial-from-black mask-radial-from-35% mask-radial-to-transparent mask-radial-to-70% mask-circle mask-exclude p-1.5",
                                                FuzzNode::text(
                                                    "EXCLUDE",
                                                    "text-[8px] leading-3 font-mono font-bold text-zinc-950",
                                                ),
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: 3+ Layer Edge + Radial Compositing + Conic
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2 justify-between",
                            vec![
                                FuzzNode::text(
                                    "MULTI-LAYER + CONIC",
                                    "text-[8px] leading-3 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::col(
                                    "w-full h-[112px] gap-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[53px] rounded-xl bg-zinc-950 border border-zinc-800 p-1",
                                            FuzzNode::box_with(
                                                "w-full h-full rounded-lg bg-linear-to-tr from-red-500 via-amber-400 to-sky-400 mask-x-from-70% mask-x-to-98% mask-y-from-65% mask-y-to-98% mask-radial-from-55% mask-radial-to-95% mask-exclude p-1.5",
                                                FuzzNode::text(
                                                    "5-LAY XOR",
                                                    "text-[8px] leading-3 font-mono font-bold text-zinc-950",
                                                ),
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[53px] rounded-xl bg-zinc-950 border border-zinc-800 p-1",
                                            FuzzNode::box_with(
                                                "w-full h-full rounded-lg bg-linear-to-r from-amber-300 to-sky-400 mask-conic-45 mask-conic-from-25% mask-conic-to-75% mask-radial-from-40% mask-radial-to-90% mask-circle mask-subtract p-1.5",
                                                FuzzNode::text(
                                                    "CONIC-RAD",
                                                    "text-[8px] leading-3 font-mono font-bold text-zinc-950",
                                                ),
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Luminance vs Alpha Mode, Clip/Origin + Repeat-Space, Arbitrary Multi-Mask
                FuzzNode::row(
                    "w-full h-[145px] gap-2",
                    vec![
                        // Card 4: mask-alpha vs mask-luminance
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2 justify-between",
                            vec![
                                FuzzNode::text(
                                    "ALPHA VS LUMINANCE",
                                    "text-[8px] leading-3 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::col(
                                    "w-full h-[112px] gap-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[53px] rounded-xl bg-zinc-950 border border-zinc-800 p-1",
                                            FuzzNode::box_with(
                                                "w-full h-full rounded-lg bg-linear-to-r from-amber-400 to-red-500 mask-linear-90 mask-linear-from-white mask-linear-from-20% mask-linear-to-black mask-linear-to-85% mask-alpha p-1.5",
                                                FuzzNode::text(
                                                    "MASK-ALPHA",
                                                    "text-[8px] leading-3 font-mono font-bold text-zinc-950",
                                                ),
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[53px] rounded-xl bg-zinc-950 border border-zinc-800 p-1",
                                            FuzzNode::box_with(
                                                "w-full h-full rounded-lg bg-linear-to-r from-amber-400 to-red-500 mask-linear-90 mask-linear-from-white mask-linear-from-20% mask-linear-to-black mask-linear-to-85% mask-luminance p-1.5",
                                                FuzzNode::text(
                                                    "LUMINANCE",
                                                    "text-[8px] leading-3 font-mono font-bold text-zinc-950",
                                                ),
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 5: mask-clip-content / mask-origin-content & tiled mask-repeat-space
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2 justify-between",
                            vec![
                                FuzzNode::text(
                                    "CLIP / ORIGIN / SPACE",
                                    "text-[8px] leading-3 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::col(
                                    "w-full h-[112px] gap-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[53px] rounded-xl bg-zinc-950 border border-zinc-800 p-1",
                                            FuzzNode::box_with(
                                                "w-full h-full rounded-lg border-4 border-amber-400 p-2 bg-sky-500 mask-origin-content mask-clip-content mask-radial-from-55% mask-radial-to-98% mask-no-repeat",
                                                FuzzNode::text(
                                                    "CONTENT",
                                                    "text-[8px] leading-3 font-mono font-bold text-zinc-950",
                                                ),
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[53px] rounded-xl bg-zinc-950 border border-zinc-800 p-1",
                                            FuzzNode::box_with(
                                                "w-full h-full rounded-lg bg-linear-to-r from-amber-400 to-red-500 mask-radial-from-45% mask-radial-to-55% mask-circle mask-size-[22px_22px] mask-repeat-space mask-center p-1.5",
                                                FuzzNode::text(
                                                    "SPACE 22",
                                                    "text-[8px] leading-3 font-mono font-bold text-zinc-950",
                                                ),
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 6: Arbitrary multi-layer [mask-image:...] + [mask-composite:...]
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2 justify-between",
                            vec![
                                FuzzNode::text(
                                    "ARBITRARY [MASK-*]",
                                    "text-[8px] leading-3 font-bold tracking-wider text-zinc-400",
                                ),
                                FuzzNode::col(
                                    "w-full h-[112px] gap-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[53px] rounded-xl bg-zinc-950 border border-zinc-800 p-1",
                                            FuzzNode::box_with(
                                                "w-full h-full rounded-lg bg-linear-to-r from-sky-400 to-amber-300 [mask-image:linear-gradient(90deg,black_55%,transparent_55%),linear-gradient(180deg,black_55%,transparent_55%)] [mask-composite:exclude] p-1.5",
                                                FuzzNode::text(
                                                    "[IMG+XOR]",
                                                    "text-[8px] leading-3 font-mono font-bold text-zinc-950",
                                                ),
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[53px] rounded-xl bg-zinc-950 border border-zinc-800 p-1",
                                            FuzzNode::box_with(
                                                "w-full h-full rounded-lg bg-linear-to-r from-red-500 to-amber-400 mask-linear-45 mask-linear-from-black mask-linear-from-45% mask-linear-to-transparent mask-linear-to-75% mask-radial-from-red-500/40 mask-radial-from-30% mask-radial-to-transparent mask-radial-to-80% [mask-composite:subtract] p-1.5",
                                                FuzzNode::text(
                                                    "[SUB]+COL",
                                                    "text-[8px] leading-3 font-mono font-bold text-zinc-950",
                                                ),
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "037-mask-composite-stencil-lab",
        wave: 12,
        mdn_property: "mask-composite",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/mask-composite",
        title: "Optical Stencil & Aperture Mask Lab (Add, Subtract, Intersect, Exclude, Luminance, Clip/Origin/Space & Arbitrary)",
        tested_classes: "mask-intersect mask-add mask-subtract mask-exclude mask-r-from-45% mask-b-from-45% mask-linear-90 mask-radial-from-black mask-circle mask-x-from-70% mask-y-from-65% mask-conic-45 mask-alpha mask-luminance mask-origin-content mask-clip-content mask-no-repeat mask-size-[22px_22px] mask-repeat-space mask-center [mask-image:linear-gradient(90deg,black_55%,transparent_55%),linear-gradient(180deg,black_55%,transparent_55%)] [mask-composite:exclude] [mask-composite:subtract] mask-radial-from-red-500/40",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}


// ============================================================================
// Wave 13: accent-color, container-type, calc() / clamp()
// ============================================================================

/// Wave 13 / Scene 038: MDN `accent-color` (`accent-*`, light checkmark contrast, parent
/// inheritance, `accent-current`, `appearance-none`, radios/sliders, `var(--brand)`, `scheme-dark`,
/// `caret-*`, and arbitrary `[accent-color:...]` / `[appearance:none]`).
fn scene_038_accent_color() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-stone-100 p-3",
        FuzzNode::col(
            "w-full h-full gap-2",
            vec![
                // Studio Mixing Console Header
                FuzzNode::row(
                    "w-full h-[38px] rounded-xl bg-zinc-950 px-3.5 items-center justify-between border border-zinc-800 shadow-sm",
                    vec![
                        FuzzNode::row(
                            "items-center gap-2",
                            vec![
                                FuzzNode::box_with(
                                    "rounded-md bg-red-600 px-2 py-0.5",
                                    FuzzNode::text("W13 / 038", "text-[9px] leading-3 font-mono font-bold text-white"),
                                ),
                                FuzzNode::text(
                                    "STUDIO MIXING CONSOLE",
                                    "text-[11px] leading-4 font-bold tracking-wider text-stone-100",
                                ),
                            ],
                        ),
                        FuzzNode::text(
                            "accent-color / caret / appearance",
                            "text-[9px] leading-3 font-mono text-amber-300",
                        ),
                    ],
                ),
                // Row 1: Swatches & Contrast, Inheritance & Current, Appearance-None
                FuzzNode::row(
                    "w-full h-[141px] gap-2",
                    vec![
                        // Card 1: Accent Swatches + Light Contrast Checkmark (WCAG dark ink vs white)
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "SWATCH + CONTRAST",
                                    "text-[9px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[104px] rounded-xl bg-stone-50 border border-stone-200 p-2 justify-between",
                                    vec![
                                        FuzzNode::native_checkbox(
                                            "Red 600",
                                            true,
                                            "accent-red-600 text-[10px] leading-4 font-semibold text-zinc-900",
                                        ),
                                        FuzzNode::native_checkbox(
                                            "Sky Hex",
                                            true,
                                            "accent-[#0284c7] text-[10px] leading-4 font-semibold text-zinc-900",
                                        ),
                                        FuzzNode::native_checkbox(
                                            "Amber 500",
                                            true,
                                            "accent-amber-500 text-[10px] leading-4 font-semibold text-zinc-900",
                                        ),
                                        FuzzNode::native_checkbox(
                                            "Light 200",
                                            true,
                                            "accent-amber-200 text-[10px] leading-4 font-semibold text-zinc-900",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: Parent accent-color Inheritance + accent-inherit + accent-current
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "INHERIT + CURRENT",
                                    "text-[9px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "accent-red-600 w-full h-[104px] rounded-xl bg-amber-50 border border-amber-200 p-2 justify-between",
                                    vec![
                                        FuzzNode::text(
                                            "PARENT: accent-red-600",
                                            "text-[8px] leading-3 font-mono font-bold text-red-700",
                                        ),
                                        FuzzNode::native_checkbox(
                                            "Inherited",
                                            true,
                                            "text-[10px] leading-4 font-semibold text-zinc-900",
                                        ),
                                        FuzzNode::native_checkbox(
                                            "Explicit Inherit",
                                            true,
                                            "accent-inherit text-[10px] leading-4 font-semibold text-zinc-900",
                                        ),
                                        FuzzNode::native_checkbox(
                                            "Current Sky",
                                            true,
                                            "accent-current text-sky-700 text-[10px] leading-4 font-semibold",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: appearance-none + checked:bg-* + [appearance:none]
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "APPEARANCE-NONE",
                                    "text-[9px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[104px] rounded-xl bg-stone-50 border border-stone-200 p-2 justify-between",
                                    vec![
                                        FuzzNode::native_checkbox(
                                            "Pill Checked",
                                            true,
                                            "appearance-none rounded-full bg-amber-500 border-2 border-zinc-950 text-[10px] leading-4 font-semibold text-zinc-900",
                                        ),
                                        FuzzNode::native_checkbox(
                                            "Checked Variant",
                                            true,
                                            "appearance-none rounded-md border-2 border-stone-400 checked:bg-red-600 checked:border-red-900 text-[10px] leading-4 font-semibold text-zinc-900",
                                        ),
                                        FuzzNode::native_checkbox(
                                            "Unchecked Raw",
                                            false,
                                            "appearance-none rounded-md border-2 border-sky-600 bg-sky-100 text-[10px] leading-4 font-semibold text-zinc-900",
                                        ),
                                        FuzzNode::native_checkbox(
                                            "[appearance:none]",
                                            true,
                                            "[appearance:none] rounded-full bg-sky-600 border-2 border-zinc-950 text-[9px] leading-4 font-mono text-zinc-900",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Radio + Slider Controls, Var + Scheme-Dark, Caret + Inputs + Arbitrary
                FuzzNode::row(
                    "w-full h-[141px] gap-2",
                    vec![
                        // Card 4: Radio & Range Slider with accent-color & appearance-none
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "RADIO + SLIDER",
                                    "text-[9px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[104px] rounded-xl bg-stone-50 border border-stone-200 p-2 justify-between",
                                    vec![
                                        FuzzNode::row(
                                            "w-full items-center justify-between",
                                            vec![
                                                FuzzNode::native_radio(
                                                    "Mono",
                                                    true,
                                                    "accent-red-600 text-[10px] leading-4 font-semibold text-zinc-900",
                                                ),
                                                FuzzNode::native_radio(
                                                    "Raw",
                                                    true,
                                                    "appearance-none rounded-sm bg-amber-500 border-2 border-zinc-950 text-[10px] leading-4 font-semibold text-zinc-900",
                                                ),
                                            ],
                                        ),
                                        FuzzNode::native_slider(
                                            72,
                                            0,
                                            100,
                                            "w-full accent-amber-500",
                                        ),
                                        FuzzNode::native_slider(
                                            38,
                                            0,
                                            100,
                                            "w-full accent-red-600",
                                        ),
                                        FuzzNode::native_slider(
                                            60,
                                            0,
                                            100,
                                            "w-full [accent-color:#0284c7]",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 5: Scoped --brand Var Accent + Dark Scheme Controls
                        FuzzNode::col(
                            "[--brand:#dc2626] w-[160px] h-full rounded-2xl bg-zinc-950 border border-zinc-800 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "VAR + SCHEME-DARK",
                                    "text-[9px] leading-3 font-bold tracking-wider text-amber-300",
                                ),
                                FuzzNode::col(
                                    "w-full h-[104px] rounded-xl bg-zinc-900 border border-zinc-800 p-2 justify-between",
                                    vec![
                                        FuzzNode::native_checkbox(
                                            "accent-(--brand)",
                                            true,
                                            "accent-(--brand) text-[10px] leading-4 font-mono text-stone-100",
                                        ),
                                        FuzzNode::native_checkbox(
                                            "[accent:var]",
                                            true,
                                            "[accent-color:var(--brand)] text-[10px] leading-4 font-mono text-stone-100",
                                        ),
                                        FuzzNode::native_checkbox(
                                            "Dark Amber",
                                            true,
                                            "scheme-dark accent-amber-400 text-[10px] leading-4 font-semibold text-stone-100",
                                        ),
                                        FuzzNode::native_checkbox(
                                            "Dark Unchecked",
                                            false,
                                            "scheme-dark text-[10px] leading-4 font-semibold text-stone-300",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 6: Caret Color, Inputs & Arbitrary [accent-color]
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "CARET + INPUTS",
                                    "text-[9px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[104px] rounded-xl bg-stone-50 border border-stone-200 p-2 justify-between",
                                    vec![
                                        FuzzNode::native_text_input(
                                            "Gain dB",
                                            "CH-01 +4dB",
                                            "w-full px-2 py-1 rounded-md bg-white border border-stone-300 text-[10px] leading-4 font-mono text-zinc-900 caret-red-600",
                                        ),
                                        FuzzNode::native_text_input(
                                            "Route",
                                            "BUS-A",
                                            "px-2 py-1 rounded-md bg-zinc-900 border border-sky-500 text-[10px] leading-4 font-mono text-amber-200 [caret-color:#38bdf8] field-sizing-content",
                                        ),
                                        FuzzNode::native_checkbox(
                                            "[accent:#d97706]",
                                            true,
                                            "[accent-color:#d97706] text-[9px] leading-4 font-mono text-zinc-900",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "038-accent-color-control-deck",
        wave: 13,
        mdn_property: "accent-color",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/accent-color",
        title: "Studio Mixing Console & Control Deck (Accent Swatches, Light Contrast, Inheritance, Appearance-None, Radio/Slider & Caret)",
        tested_classes: "accent-red-600 accent-[#0284c7] accent-amber-500 accent-amber-200 accent-inherit accent-current accent-(--brand) [accent-color:var(--brand)] [accent-color:#d97706] [accent-color:#0284c7] appearance-none [appearance:none] checked:bg-red-600 scheme-dark caret-red-600 [caret-color:#38bdf8] field-sizing-content",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Wave 13 / Scene 039: MDN `container-type` (`@container`, `@container/shell`, `@container-normal`,
/// `@3xs`/`@2xs`/`@min-[...]`/`@max-[...]`, shorthand `@[130px]/shell:`, padding/border content-box
/// inset, `cqw`/`cqh`/`cqi` container-relative units, and arbitrary `[container-type:inline-size]`).
fn scene_039_container_type() -> FuzzScene {
    let adaptive_module = |badge: &'static str| {
        FuzzNode::flex(
            "w-full flex-col @min-[150px]:flex-row gap-1.5 p-2 rounded-xl bg-amber-50 @min-[150px]:bg-sky-50 @2xs:bg-zinc-900 border-2 border-amber-500 @3xs:border-sky-600 @2xs:border-red-500",
            vec![
                FuzzNode::box_with(
                    "w-full @min-[150px]:w-[68px] h-7 rounded-lg bg-amber-500 @max-[150px]:bg-red-600 @2xs:bg-sky-500 items-center justify-center shrink-0",
                    FuzzNode::text(
                        badge,
                        "text-[9px] leading-3 font-bold text-white",
                    ),
                ),
                FuzzNode::grid(
                    "flex-1 grid-cols-1 @min-[150px]:grid-cols-2 @min-[260px]:grid-cols-3 gap-1",
                    vec![
                        FuzzNode::box_with(
                            "h-7 rounded-md bg-zinc-900 @2xs:bg-amber-400 items-center justify-center",
                            FuzzNode::text("M1", "text-[9px] leading-3 font-mono font-bold text-white @2xs:text-zinc-950"),
                        ),
                        FuzzNode::box_with(
                            "h-7 rounded-md bg-stone-700 @min-[150px]:bg-sky-700 items-center justify-center",
                            FuzzNode::text("M2", "text-[9px] leading-3 font-mono font-bold text-white"),
                        ),
                        FuzzNode::box_with(
                            "h-7 rounded-md bg-red-600 @max-[150px]:hidden items-center justify-center",
                            FuzzNode::text("M3", "text-[9px] leading-3 font-mono font-bold text-white"),
                        ),
                    ],
                ),
            ],
        )
    };

    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-stone-100 p-3",
        FuzzNode::col(
            "w-full h-full gap-2",
            vec![
                // Header
                FuzzNode::row(
                    "w-full h-[38px] rounded-xl bg-zinc-950 px-3.5 items-center justify-between border border-zinc-800 shadow-sm",
                    vec![
                        FuzzNode::row(
                            "items-center gap-2",
                            vec![
                                FuzzNode::box_with(
                                    "rounded-md bg-sky-600 px-2 py-0.5",
                                    FuzzNode::text("W13 / 039", "text-[9px] leading-3 font-mono font-bold text-white"),
                                ),
                                FuzzNode::text(
                                    "ADAPTIVE CONTAINER MATRIX",
                                    "text-[11px] leading-4 font-bold tracking-wider text-stone-100",
                                ),
                            ],
                        ),
                        FuzzNode::text(
                            "container-type / @container / cqw",
                            "text-[9px] leading-3 font-mono text-amber-300",
                        ),
                    ],
                ),
                // Row 1: Narrow 156px @container vs Wide 332px @container (same adaptive component!)
                FuzzNode::row(
                    "w-full h-[141px] gap-2",
                    vec![
                        // Panel 1: Narrow 156px @container (content width 134px < 150px)
                        FuzzNode::col(
                            "@container w-[156px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 gap-1.5 shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "NARROW @CONTAINER 156",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                adaptive_module("STACK"),
                            ],
                        ),
                        // Panel 2: Wide 332px @container (content width 310px >= @2xs 288px)
                        FuzzNode::col(
                            "@container w-[332px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::row(
                                    "w-full items-center justify-between",
                                    vec![
                                        FuzzNode::text(
                                            "WIDE @CONTAINER 332 (CONTENT 310 >= @2XS 288)",
                                            "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                        ),
                                        FuzzNode::box_with(
                                            "rounded bg-zinc-200 @3xs:bg-sky-600 @2xs:bg-amber-500 px-1.5 py-0.5",
                                            FuzzNode::text("@2xs", "text-[8px] leading-3 font-mono font-bold text-zinc-950"),
                                        ),
                                    ],
                                ),
                                adaptive_module("WIDE"),
                                // Bottom strip inside wide panel: Arbitrary [container-type:inline-size] + [container-name:deck]
                                FuzzNode::row(
                                    "[container-type:inline-size] [container-name:deck] w-full h-[38px] rounded-xl bg-stone-100 border border-stone-300 px-2 items-center justify-between gap-2",
                                    vec![
                                        FuzzNode::text(
                                            "[container-type:inline-size]",
                                            "text-[8px] leading-3 font-mono text-stone-600",
                                        ),
                                        FuzzNode::box_with(
                                            "h-6 px-2 rounded-md bg-stone-400 @min-[200px]/deck:bg-amber-500 items-center justify-center",
                                            FuzzNode::text(
                                                "DECK >= 200",
                                                "text-[8px] leading-3 font-mono font-bold text-zinc-950",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Named /shell + Shadowing, Content-Box Inset + @container-normal, cqw/cqh Units
                FuzzNode::row(
                    "w-full h-[141px] gap-2",
                    vec![
                        // Panel 3: Named @container/shell shadowing + @[130px]/shell: shorthand
                        FuzzNode::col(
                            "@container/shell w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "NAMED /SHELL + SHADOW",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "@container w-[112px] h-[102px] rounded-xl bg-stone-100 border border-stone-300 p-2 justify-between",
                                    vec![
                                        FuzzNode::text(
                                            "INNER 112px",
                                            "text-[8px] leading-3 font-mono text-stone-500",
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-7 rounded-md bg-stone-400 border-2 border-stone-500 @max-[120px]:border-red-600 @min-[130px]/shell:bg-sky-600 items-center justify-center",
                                            FuzzNode::text(
                                                "@min/shell",
                                                "text-[9px] leading-3 font-mono font-bold text-white",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-7 rounded-md bg-zinc-900 @[130px]/shell:bg-amber-500 items-center justify-center",
                                            FuzzNode::text(
                                                "@[130px]/shell",
                                                "text-[8px] leading-3 font-mono font-bold text-white @[130px]/shell:text-zinc-950",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Panel 4: Padding/Border Content-Box Inset (160 - 8 - 24 = 128px) + @container-normal skip
                        FuzzNode::col(
                            "@container w-[160px] h-full rounded-2xl bg-white border-4 border-zinc-900 p-3 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "INSET 128 + NORMAL",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::box_with(
                                    "w-full h-7 rounded-md bg-sky-600 @min-[135px]:bg-red-600 items-center justify-center",
                                    FuzzNode::text(
                                        "128 < 135 SKY",
                                        "text-[8px] leading-3 font-mono font-bold text-white",
                                    ),
                                ),
                                FuzzNode::col(
                                    "@container-normal w-[88px] h-[54px] rounded-lg bg-stone-100 border border-stone-300 p-1.5 justify-between",
                                    vec![
                                        FuzzNode::text(
                                            "NORMAL 88",
                                            "text-[7px] leading-3 font-mono text-stone-500",
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-6 rounded bg-stone-500 @min-[110px]:bg-amber-500 items-center justify-center",
                                            FuzzNode::text(
                                                "SKIP->128",
                                                "text-[8px] leading-3 font-mono font-bold text-zinc-950",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Panel 5: Container Query Units (cqw, cqi, cqh) + [container-type:size]
                        FuzzNode::col(
                            "@container w-[160px] h-full rounded-2xl bg-zinc-950 border border-zinc-800 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "CQW / CQI / SIZE UNITS",
                                    "text-[8px] leading-3 font-bold tracking-wider text-amber-300",
                                ),
                                FuzzNode::col(
                                    "[container-type:size] w-full h-[102px] rounded-xl bg-zinc-900 border border-zinc-700 p-2 justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[50cqw] h-6 rounded bg-sky-500 px-1.5 items-center",
                                            FuzzNode::text("50cqw", "text-[8px] leading-3 font-mono font-bold text-zinc-950"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[75cqw] h-6 rounded bg-amber-400 px-1.5 items-center",
                                            FuzzNode::text("75cqw", "text-[8px] leading-3 font-mono font-bold text-zinc-950"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[60cqi] h-[24cqh] rounded bg-red-600 px-1.5 items-center",
                                            FuzzNode::text("60cqi 24cqh", "text-[7px] leading-3 font-mono font-bold text-white"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "039-container-type-query-matrix",
        wave: 13,
        mdn_property: "container-type",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/container-type",
        title: "Adaptive Container & Query Matrix (@container, Named /shell, @max-*, Content-Box Inset, Normal Skip, cqw/cqh & Arbitrary)",
        tested_classes: "@container @container/shell @container-normal @3xs:border-sky-600 @2xs:bg-zinc-900 @min-[150px]:flex-row @max-[150px]:bg-red-600 @min-[260px]:grid-cols-3 @min-[130px]/shell:bg-sky-600 @[130px]/shell:bg-amber-500 @max-[120px]:border-red-600 @min-[135px]:bg-red-600 @min-[110px]:bg-amber-500 [container-type:inline-size] [container-name:deck] [container-type:size] w-[50cqw] w-[75cqw] w-[60cqi] h-[24cqh]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Wave 13 / Scene 040: MDN `calc()` / `clamp()` (`calc(...)`, `clamp(...)`, `min(...)`,
/// `max(...)`, `%` vs `vw` basis, `em` inside `calc()`, scoped `[--var:...]` + `var(--var)` math,
/// `@theme` tokens, arbitrary `[width:clamp(...)]`, >52-byte `clamp`, and CSS4 `round()`/`abs()`).
fn scene_040_calc_clamp() -> FuzzScene {
    let signal_theme = Arc::new(
        IssTheme::new()
            .color("panel", IssColor::hex(0x18181b))
            .color("signal", IssColor::hex(0xdc2626))
            .color("ink", IssColor::hex(0xfafaf9))
            .spacing("rail", 10.0)
            .radius("pill", 10.0),
    );

    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-stone-100 p-3",
        FuzzNode::col(
            "w-full h-full gap-2",
            vec![
                // Header
                FuzzNode::row(
                    "w-full h-[38px] rounded-xl bg-zinc-950 px-3.5 items-center justify-between border border-zinc-800 shadow-sm",
                    vec![
                        FuzzNode::row(
                            "items-center gap-2",
                            vec![
                                FuzzNode::box_with(
                                    "rounded-md bg-amber-500 px-2 py-0.5",
                                    FuzzNode::text("W13 / 040", "text-[9px] leading-3 font-mono font-bold text-zinc-950"),
                                ),
                                FuzzNode::text(
                                    "PARAMETRIC MATH & VAR BENCH",
                                    "text-[11px] leading-4 font-bold tracking-wider text-stone-100",
                                ),
                            ],
                        ),
                        FuzzNode::text(
                            "calc() / clamp() / min() / --vars",
                            "text-[9px] leading-3 font-mono text-amber-300",
                        ),
                    ],
                ),
                // Row 1: Linear Calc, Clamp % vs VW Basis, Fluid Text/Pad/Em Calc
                FuzzNode::row(
                    "w-full h-[141px] gap-2",
                    vec![
                        // Card 1: Mixed % + px/rem Linear calc() inside 138px track
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "CALC LINEAR (138px)",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-[138px] h-[104px] rounded-xl bg-stone-50 border border-stone-200 p-1.5 justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[calc(100%-24px)] h-5 rounded bg-zinc-900 px-1.5 items-center",
                                            FuzzNode::text("100%-24", "text-[8px] leading-3 font-mono font-bold text-amber-300"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[calc(50%+16px)] h-5 rounded bg-sky-600 px-1.5 items-center",
                                            FuzzNode::text("50%+16", "text-[8px] leading-3 font-mono font-bold text-white"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[calc((100%-16px)/2)] h-5 rounded bg-amber-500 px-1.5 items-center",
                                            FuzzNode::text("(100%-16)/2", "text-[8px] leading-3 font-mono font-bold text-zinc-950"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[calc(100%_-_2rem)] h-5 rounded bg-red-600 px-1.5 items-center",
                                            FuzzNode::text("100%-2rem", "text-[8px] leading-3 font-mono font-bold text-white"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: clamp() & min() % vs vw Basis Probe inside 138px track
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "CLAMP / MIN % VS VW",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-[138px] h-[104px] rounded-xl bg-stone-50 border border-stone-200 p-1.5 justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[clamp(40px,50%,120px)] h-6 rounded bg-red-600 px-1.5 items-center",
                                            FuzzNode::text("clamp 50%", "text-[8px] leading-3 font-mono font-bold text-white"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[min(110px,60%)] h-6 rounded bg-amber-500 px-1.5 items-center",
                                            FuzzNode::text("min 60%", "text-[8px] leading-3 font-mono font-bold text-zinc-950"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[clamp(44px,20vw,116px)] h-6 rounded bg-sky-600 px-1.5 items-center",
                                            FuzzNode::text("clamp 20vw", "text-[8px] leading-3 font-mono font-bold text-white"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: Fluid Typography, Padding, Gap & em-Unit Calc
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "FLUID TYPE + EM CALC",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[104px] rounded-xl bg-stone-50 border border-stone-200 p-[clamp(4px,2vw,14px)] gap-[max(4px,1.5vw)] justify-between",
                                    vec![
                                        FuzzNode::text(
                                            "SCALE 3.2vw",
                                            "text-[clamp(11px,3.2vw,20px)] leading-none font-bold text-zinc-950",
                                        ),
                                        FuzzNode::box_with(
                                            "text-[10px] w-[calc(4em+12px)] h-6 rounded bg-zinc-900 px-1.5 items-center",
                                            FuzzNode::text("4em+12", "text-[8px] leading-3 font-mono font-bold text-amber-300"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[max(56px,15vw)] h-5 rounded bg-sky-600 px-1.5 items-center",
                                            FuzzNode::text("max 15vw", "text-[8px] leading-3 font-mono font-bold text-white"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Scoped [--var] + Calc, @theme ThemeTokens + Calc, Arbitrary / >52B / CSS4 Math
                FuzzNode::row(
                    "w-full h-[141px] gap-2",
                    vec![
                        // Card 4: Scoped [--unit:28px] [--accent:#d97706] [--ink:#0284c7] + nested override
                        FuzzNode::col(
                            "[--unit:28px] [--accent:#d97706] [--ink:#0284c7] w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "SCOPED [--VAR] + CALC",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[104px] rounded-xl bg-stone-50 border border-stone-200 p-1.5 justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[calc(var(--unit)*3+12px)] h-5 rounded bg-(--accent) px-1.5 items-center",
                                            FuzzNode::text("u*3+12=96", "text-[8px] leading-3 font-mono font-bold text-white"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[calc(100%-var(--unit))] h-5 rounded bg-(--ink) px-1.5 items-center",
                                            FuzzNode::text("100%-u", "text-[8px] leading-3 font-mono font-bold text-white"),
                                        ),
                                        FuzzNode::box_with(
                                            "[--unit:16px] w-[calc(var(--unit)*4)] h-5 rounded bg-zinc-900 px-1.5 items-center",
                                            FuzzNode::text("u16*4=64", "text-[8px] leading-3 font-mono font-bold text-amber-300"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[calc(var(--missing,20px)*3)] h-5 rounded bg-red-600 px-1.5 items-center",
                                            FuzzNode::text("fb20*3=60", "text-[8px] leading-3 font-mono font-bold text-white"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 5: @theme ThemeTokens Provider + Math + Opacity Modifiers
                        FuzzNode::theme_tokens(
                            signal_theme,
                            FuzzNode::col(
                                "w-[160px] h-full rounded-2xl bg-(--color-panel) border border-zinc-700 p-(--spacing-rail) justify-between shadow-sm",
                                vec![
                                    FuzzNode::text(
                                        "@THEME TOKENS + MATH",
                                        "text-[8px] leading-3 font-bold tracking-wider text-amber-300",
                                    ),
                                    FuzzNode::col(
                                        "w-full h-[96px] rounded-(--radius-pill) bg-(--color-signal)/25 border border-(--color-signal) p-2 justify-between",
                                        vec![
                                            FuzzNode::box_with(
                                                "w-[calc(var(--spacing-rail)*8)] h-6 rounded bg-(--color-signal) px-1.5 items-center",
                                                FuzzNode::text("rail*8=80", "text-[8px] leading-3 font-mono font-bold text-(--color-ink)"),
                                            ),
                                            FuzzNode::box_with(
                                                "w-[calc(100%-var(--spacing-rail)*2)] h-6 rounded bg-amber-400 px-1.5 items-center",
                                                FuzzNode::text("100%-2*rail", "text-[8px] leading-3 font-mono font-bold text-zinc-950"),
                                            ),
                                            FuzzNode::text(
                                                "rail=10px rad=10px",
                                                "text-[8px] leading-3 font-mono text-(--color-ink)",
                                            ),
                                        ],
                                    ),
                                ],
                            ),
                        ),
                        // Card 6: Arbitrary [width:clamp(...)], >52B Nested Clamp, CSS4 round()/abs()
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "[PROP] / >52B / CSS4",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[104px] rounded-xl bg-stone-50 border border-stone-200 p-1.5 justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "[width:clamp(56px,60%,116px)] [padding:calc(4px+1vw)] h-5 rounded bg-sky-600 items-center",
                                            FuzzNode::text("[w:clamp]", "text-[8px] leading-3 font-mono font-bold text-white"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[clamp(calc(32px+16px),calc(40%+12px),calc(96px+16px))] h-5 rounded bg-amber-500 px-1.5 items-center",
                                            FuzzNode::text(">52B clamp", "text-[8px] leading-3 font-mono font-bold text-zinc-950"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[round(up,73px,16px)] h-5 rounded bg-zinc-900 px-1.5 items-center",
                                            FuzzNode::text("round 80", "text-[8px] leading-3 font-mono font-bold text-amber-300"),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[abs(-64px)] h-5 rounded bg-red-600 px-1.5 items-center",
                                            FuzzNode::text("abs 64", "text-[8px] leading-3 font-mono font-bold text-white"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "040-calc-clamp-parametric-bench",
        wave: 13,
        mdn_property: "calc() / clamp()",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Values/clamp",
        title: "Parametric Math & Custom-Property Bench (Calc Linear, Clamp % vs VW, Fluid Type/Em, Scoped --Vars, @theme & CSS4 Math)",
        tested_classes: "w-[calc(100%-24px)] w-[calc(50%+16px)] w-[calc((100%-16px)/2)] w-[calc(100%_-_2rem)] w-[clamp(40px,50%,120px)] w-[min(110px,60%)] w-[clamp(44px,20vw,116px)] text-[clamp(11px,3.2vw,20px)] p-[clamp(4px,2vw,14px)] gap-[max(4px,1.5vw)] w-[calc(4em+12px)] w-[max(56px,15vw)] [--unit:28px] [--accent:#d97706] w-[calc(var(--unit)*3+12px)] w-[calc(100%-var(--unit))] w-[calc(var(--missing,20px)*3)] bg-(--color-panel) p-(--spacing-rail) rounded-(--radius-pill) [width:clamp(56px,60%,116px)] [padding:calc(4px+1vw)] w-[clamp(calc(32px+16px),calc(40%+12px),calc(96px+16px))] w-[round(up,73px,16px)] w-[abs(-64px)]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

// Wave 14 (Arch Pass C port): float, border-collapse, writing-mode, list-style-type, text-wrap

/// Wave 14 / Scene 041: MDN `float` (float/clear wrapping, BFC vs non-BFC background penetration,
/// stacked floats, RTL logical `float-start`/`float-end`/`clear-start`, flex ignore rule & `shape-outside`).
fn scene_041_float() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-stone-100 p-3",
        FuzzNode::col(
            "w-full h-full gap-2",
            vec![
                // Editorial Broadsheet Masthead
                FuzzNode::row(
                    "w-full h-[24px] items-center justify-between border-b border-stone-300 pb-1",
                    vec![
                        FuzzNode::row(
                            "items-center gap-2",
                            vec![
                                FuzzNode::box_with(
                                    "rounded bg-orange-600 px-1.5 py-0.5",
                                    FuzzNode::text(
                                        "W14 / 041",
                                        "text-[9px] leading-3 font-bold tracking-wider text-white",
                                    ),
                                ),
                                FuzzNode::text(
                                    "FLOAT & CLEAR BROADSHEET",
                                    "text-[11px] leading-4 font-bold tracking-wide text-slate-950",
                                ),
                            ],
                        ),
                        FuzzNode::text(
                            "MDN: float / clear / flow-root",
                            "text-[9px] leading-3 font-mono text-stone-500",
                        ),
                    ],
                ),
                // Row 1: Text Wrap Around Float, Dual Float + Selective Clear, Stacked Multi-Row Floats
                FuzzNode::row(
                    "w-full h-[146px] gap-2.5 justify-between",
                    vec![
                        // Card 1: Editorial drop-cap/thumbnail float with multi-line text wrapping beneath
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "TEXT WRAP FLOAT",
                                    "text-[9px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::flow(
                                    "w-full h-[108px] rounded-xl bg-stone-50 border border-stone-200 p-2 overflow-hidden",
                                    vec![
                                        FuzzNode::box_with(
                                            "float-left w-11 h-10 mr-2 mb-1 rounded-lg bg-orange-600 flex items-center justify-center shadow-xs",
                                            FuzzNode::text(
                                                "01",
                                                "text-[13px] leading-4 font-bold text-white",
                                            ),
                                        ),
                                        FuzzNode::text(
                                            "Lead copy flows beside the floated plate, then expands back across the full card width once past its lower edge.",
                                            "block text-[9px] leading-3.5 text-slate-800",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: Asymmetric left/right floats + clear-right vs clear-both
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "SELECTIVE CLEAR",
                                    "text-[9px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::flow(
                                    "w-full h-[108px] rounded-xl bg-stone-50 border border-stone-200 p-2",
                                    vec![
                                        FuzzNode::box_with(
                                            "float-left w-10 h-14 mr-1.5 rounded-lg bg-sky-600 flex items-center justify-center",
                                            FuzzNode::text(
                                                "L 56",
                                                "text-[9px] leading-3 font-bold text-white",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "float-right w-10 h-7 ml-1.5 rounded-lg bg-amber-500 flex items-center justify-center",
                                            FuzzNode::text(
                                                "R 28",
                                                "text-[9px] leading-3 font-bold text-slate-950",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "clear-right rounded bg-rose-600 px-1.5 py-1 mb-1",
                                            FuzzNode::text(
                                                "CLR R",
                                                "text-[8px] leading-3 font-bold text-white",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "clear-both w-full rounded bg-slate-900 px-1.5 py-1 mt-1",
                                            FuzzNode::text(
                                                "CLEAR BOTH FOOTER",
                                                "text-[8px] leading-3 font-bold text-amber-300",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: Stacked floats wrapping into a second band + right float
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "STACKED FLOATS",
                                    "text-[9px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::flow(
                                    "w-full h-[108px] rounded-xl bg-stone-50 border border-stone-200 p-2",
                                    vec![
                                        FuzzNode::box_with(
                                            "float-left w-13 h-7 mr-1.5 mb-1.5 rounded-md bg-slate-900 flex items-center justify-center",
                                            FuzzNode::text(
                                                "F1 28",
                                                "text-[8px] leading-3 font-bold text-white",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "float-left w-13 h-10 mr-1.5 mb-1.5 rounded-md bg-sky-600 flex items-center justify-center",
                                            FuzzNode::text(
                                                "F2 40",
                                                "text-[8px] leading-3 font-bold text-white",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "float-left w-13 h-7 mr-1.5 mb-1.5 rounded-md bg-orange-600 flex items-center justify-center",
                                            FuzzNode::text(
                                                "F3 TUCK",
                                                "text-[8px] leading-3 font-bold text-white",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "float-right w-10 h-7 rounded-md bg-amber-500 flex items-center justify-center",
                                            FuzzNode::text(
                                                "R4",
                                                "text-[8px] leading-3 font-bold text-slate-950",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Non-BFC vs BFC Background Penetration, RTL Logical Float/Clear, Arbitrary + Shape + Flex Ignore
                FuzzNode::row(
                    "w-full h-[146px] gap-2.5 justify-between",
                    vec![
                        // Card 4: Non-BFC block box background spans behind float vs overflow-hidden BFC avoids float
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "BLOCK BG VS BFC",
                                    "text-[9px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::flow(
                                    "w-full h-[108px] rounded-xl bg-stone-50 border border-stone-200 p-2",
                                    vec![
                                        FuzzNode::box_with(
                                            "float-left w-10 h-14 mr-2 rounded-lg bg-rose-600/85 border-2 border-slate-950 flex items-center justify-center",
                                            FuzzNode::text(
                                                "FLT",
                                                "text-[9px] leading-3 font-bold text-white",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "block bg-sky-200 border-2 border-sky-700 rounded-md px-1.5 py-1 mb-1.5",
                                            FuzzNode::text(
                                                "BLOCK BG",
                                                "text-[8px] leading-3 font-bold text-slate-950",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "block overflow-hidden bg-amber-200 border-2 border-amber-700 rounded-md px-1.5 py-1",
                                            FuzzNode::text(
                                                "BFC BOX",
                                                "text-[8px] leading-3 font-bold text-slate-950",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 5: RTL logical float-start / float-end / clear-start + rtl: variant
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "RTL FLOAT START/END",
                                    "text-[9px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[108px]",
                                    FuzzNode::dir_scope(
                                        IssDirection::Rtl,
                                        FuzzNode::flow(
                                            "w-full h-full rounded-xl bg-stone-50 border-2 border-stone-300 rtl:border-amber-500 p-2",
                                            vec![
                                                FuzzNode::box_with(
                                                    "float-start w-10 h-8 ms-1.5 rounded-lg bg-sky-600 flex items-center justify-center",
                                                    FuzzNode::text(
                                                        "ST 32",
                                                        "text-[8px] leading-3 font-bold text-white",
                                                    ),
                                                ),
                                                FuzzNode::box_with(
                                                    "float-end w-10 h-13 me-1.5 rounded-lg bg-orange-600 flex items-center justify-center",
                                                    FuzzNode::text(
                                                        "EN 52",
                                                        "text-[8px] leading-3 font-bold text-white",
                                                    ),
                                                ),
                                                FuzzNode::box_with(
                                                    "clear-start rounded bg-slate-900 px-1.5 py-1 mt-1",
                                                    FuzzNode::text(
                                                        "CLR ST",
                                                        "text-[8px] leading-3 font-bold text-amber-300",
                                                    ),
                                                ),
                                            ],
                                        ),
                                    ),
                                ),
                            ],
                        ),
                        // Card 6: Arbitrary [float:right] + [shape-outside:circle(50%)] + [clear:both] + flex ignore rule
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "ARB / SHAPE / FLEX",
                                    "text-[9px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[108px] justify-between",
                                    vec![
                                        FuzzNode::flow(
                                            "w-full h-[74px] rounded-xl bg-stone-50 border border-stone-200 p-1.5 overflow-hidden",
                                            vec![
                                                FuzzNode::box_with(
                                                    "[float:right] w-9 h-9 ml-1.5 rounded-full bg-amber-500 [shape-outside:circle(50%)] flex items-center justify-center",
                                                    FuzzNode::text(
                                                        "O",
                                                        "text-[10px] leading-3 font-bold text-slate-950",
                                                    ),
                                                ),
                                                FuzzNode::text(
                                                    "Circle orbit text wraps curve.",
                                                    "block text-[8px] leading-3 text-slate-800",
                                                ),
                                                FuzzNode::box_with(
                                                    "[clear:both] rounded bg-rose-600 px-1 py-0.5 mt-0.5",
                                                    FuzzNode::text(
                                                        "[CLEAR]",
                                                        "text-[7px] leading-2.5 font-bold text-white",
                                                    ),
                                                ),
                                            ],
                                        ),
                                        // CSS Flexbox §3: float has zero effect on flex items
                                        FuzzNode::row(
                                            "w-full h-[28px] rounded-lg bg-slate-900 px-1.5 items-center gap-1.5",
                                            vec![
                                                FuzzNode::box_with(
                                                    "float-right rounded bg-sky-500 px-2 py-0.5",
                                                    FuzzNode::text(
                                                        "1ST",
                                                        "text-[8px] leading-3 font-bold text-white",
                                                    ),
                                                ),
                                                FuzzNode::box_with(
                                                    "float-left rounded bg-rose-500 px-2 py-0.5",
                                                    FuzzNode::text(
                                                        "2ND",
                                                        "text-[8px] leading-3 font-bold text-white",
                                                    ),
                                                ),
                                                FuzzNode::text(
                                                    "FLEX",
                                                    "text-[8px] leading-3 font-mono text-stone-400 ml-auto",
                                                ),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "041-float-broadsheet-studio",
        wave: 14,
        mdn_property: "float",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/float",
        title: "Editorial Broadsheet & Float Flow Studio (Line Wrap, Selective Clear, Stacked Bands, BFC BG, RTL Start/End & Shape-Outside)",
        tested_classes: "flow-root float-left float-right float-start float-end clear-right clear-both clear-start [float:right] [clear:both] [shape-outside:circle(50%)] rtl:border-amber-500 overflow-hidden",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Wave 14 / Scene 042: MDN `border-collapse` (per-cell collapse seams, style conflict priority,
/// `border-hidden` local suppression, `border-separate` + `border-spacing-x/y` + rounded corners,
/// `table-fixed` vs `table-auto`, `caption-top`/`caption-bottom`, RTL tables & arbitrary props).
fn scene_042_border_collapse() -> FuzzScene {
    let cell_txt = |s: &'static str, cls: &'static str| FuzzNode::text(s, cls);

    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-slate-950 p-3",
        FuzzNode::col(
            "w-full h-full gap-2",
            vec![
                // Architectural Ledger Header
                FuzzNode::row(
                    "w-full h-[24px] items-center justify-between border-b border-slate-800 pb-1",
                    vec![
                        FuzzNode::row(
                            "items-center gap-2",
                            vec![
                                FuzzNode::box_with(
                                    "rounded bg-amber-500 px-1.5 py-0.5",
                                    FuzzNode::text(
                                        "W14 / 042",
                                        "text-[9px] leading-3 font-bold tracking-wider text-slate-950",
                                    ),
                                ),
                                FuzzNode::text(
                                    "BORDER-COLLAPSE LEDGER BENCH",
                                    "text-[11px] leading-4 font-bold tracking-wide text-slate-100",
                                ),
                            ],
                        ),
                        FuzzNode::text(
                            "MDN: border-collapse / border-spacing",
                            "text-[9px] leading-3 font-mono text-slate-400",
                        ),
                    ],
                ),
                // Row 1: Per-Cell Collapse Seam, Conflict Priority + Hidden, Separate + Spacing + Caption-Bottom
                FuzzNode::row(
                    "w-full h-[146px] gap-2.5 justify-between",
                    vec![
                        // Card 1: Single highlighted cell in a 3x3 collapsed table (per-cell segment vs full-track bleed!)
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-slate-900 border border-slate-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "PER-CELL COLLAPSE",
                                    "text-[9px] leading-3 font-bold tracking-wider text-slate-400",
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[108px] rounded-xl bg-slate-50 p-2 items-center justify-center",
                                    FuzzNode::table(
                                        "w-full table-fixed border-collapse",
                                        None,
                                        vec![
                                            FuzzTableRow::new(
                                                "bg-slate-200",
                                                vec![
                                                    FuzzTableCell::th(
                                                        "border border-slate-400 py-1 text-center",
                                                        cell_txt("A", "text-[9px] leading-3 font-bold text-slate-900"),
                                                    ),
                                                    FuzzTableCell::th(
                                                        "border border-slate-400 py-1 text-center",
                                                        cell_txt("B", "text-[9px] leading-3 font-bold text-slate-900"),
                                                    ),
                                                    FuzzTableCell::th(
                                                        "border border-slate-400 py-1 text-center",
                                                        cell_txt("C", "text-[9px] leading-3 font-bold text-slate-900"),
                                                    ),
                                                ],
                                            ),
                                            FuzzTableRow::new(
                                                "bg-white",
                                                vec![
                                                    FuzzTableCell::td(
                                                        "border border-slate-400 py-1.5 text-center",
                                                        cell_txt("10", "text-[9px] leading-3 font-mono text-slate-700"),
                                                    ),
                                                    FuzzTableCell::td(
                                                        "border-4 border-amber-500 bg-amber-100 py-1.5 text-center",
                                                        cell_txt("HIT", "text-[9px] leading-3 font-bold text-slate-950"),
                                                    ),
                                                    FuzzTableCell::td(
                                                        "border border-slate-400 py-1.5 text-center",
                                                        cell_txt("30", "text-[9px] leading-3 font-mono text-slate-700"),
                                                    ),
                                                ],
                                            ),
                                            FuzzTableRow::new(
                                                "bg-white",
                                                vec![
                                                    FuzzTableCell::td(
                                                        "border border-slate-400 py-1.5 text-center",
                                                        cell_txt("40", "text-[9px] leading-3 font-mono text-slate-700"),
                                                    ),
                                                    FuzzTableCell::td(
                                                        "border border-slate-400 py-1.5 text-center",
                                                        cell_txt("50", "text-[9px] leading-3 font-mono text-slate-700"),
                                                    ),
                                                    FuzzTableCell::td(
                                                        "border border-slate-400 py-1.5 text-center",
                                                        cell_txt("60", "text-[9px] leading-3 font-mono text-slate-700"),
                                                    ),
                                                ],
                                            ),
                                        ],
                                    ),
                                ),
                            ],
                        ),
                        // Card 2: CSS 2.1 §17.6.2.1 conflict priority (double > solid > dashed, hidden local suppression)
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-slate-900 border border-slate-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "PRIORITY + HIDDEN",
                                    "text-[9px] leading-3 font-bold tracking-wider text-slate-400",
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[108px] rounded-xl bg-slate-50 p-2 items-center justify-center",
                                    FuzzNode::table(
                                        "w-full table-fixed border-collapse border-2 border-slate-800",
                                        None,
                                        vec![
                                            FuzzTableRow::new(
                                                "bg-white",
                                                vec![
                                                    FuzzTableCell::td(
                                                        "border-2 border-dashed border-sky-600 py-2 text-center",
                                                        cell_txt("DSH", "text-[8px] leading-3 font-bold text-sky-700"),
                                                    ),
                                                    FuzzTableCell::td(
                                                        "border-2 border-solid border-rose-600 py-2 text-center",
                                                        cell_txt("SLD", "text-[8px] leading-3 font-bold text-rose-700"),
                                                    ),
                                                    FuzzTableCell::td(
                                                        "border-4 border-double border-amber-600 py-2 text-center",
                                                        cell_txt("DBL", "text-[8px] leading-3 font-bold text-amber-700"),
                                                    ),
                                                ],
                                            ),
                                            FuzzTableRow::new(
                                                "bg-slate-100",
                                                vec![
                                                    FuzzTableCell::td(
                                                        "border-2 border-slate-700 py-2 text-center",
                                                        cell_txt("S1", "text-[8px] leading-3 font-bold text-slate-800"),
                                                    ),
                                                    FuzzTableCell::td(
                                                        "border-hidden bg-amber-100 py-2 text-center",
                                                        cell_txt("HID", "text-[8px] leading-3 font-bold text-slate-950"),
                                                    ),
                                                    FuzzTableCell::td(
                                                        "border-2 border-slate-700 py-2 text-center",
                                                        cell_txt("S3", "text-[8px] leading-3 font-bold text-slate-800"),
                                                    ),
                                                ],
                                            ),
                                        ],
                                    ),
                                ),
                            ],
                        ),
                        // Card 3: border-separate + asymmetric border-spacing-x/y + rounded table & cells + caption-bottom
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-slate-900 border border-slate-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "SEPARATE + SPACING",
                                    "text-[9px] leading-3 font-bold tracking-wider text-slate-400",
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[108px] rounded-xl bg-slate-50 p-1.5 items-center justify-center",
                                    FuzzNode::table(
                                        "w-full table-fixed border-separate border-spacing-x-2 border-spacing-y-1.5 border-2 border-slate-800 rounded-xl bg-slate-200 caption-bottom",
                                        Some((
                                            "pt-1 text-[8px] leading-3 font-bold text-slate-700 text-center",
                                            cell_txt("CAP BOTTOM 8x6", "text-[8px] leading-3 font-bold text-slate-700"),
                                        )),
                                        vec![
                                            FuzzTableRow::new(
                                                "",
                                                vec![
                                                    FuzzTableCell::td(
                                                        "rounded-md border-2 border-sky-600 bg-white py-1.5 text-center",
                                                        cell_txt("X8", "text-[8px] leading-3 font-bold text-sky-700"),
                                                    ),
                                                    FuzzTableCell::td(
                                                        "rounded-md border-2 border-amber-600 bg-amber-50 py-1.5 text-center",
                                                        cell_txt("Y6", "text-[8px] leading-3 font-bold text-amber-800"),
                                                    ),
                                                ],
                                            ),
                                            FuzzTableRow::new(
                                                "",
                                                vec![
                                                    FuzzTableCell::td(
                                                        "rounded-md border-2 border-rose-600 bg-rose-50 py-1.5 text-center",
                                                        cell_txt("R1", "text-[8px] leading-3 font-bold text-rose-700"),
                                                    ),
                                                    FuzzTableCell::td(
                                                        "rounded-md border-2 border-slate-700 bg-white py-1.5 text-center",
                                                        cell_txt("R2", "text-[8px] leading-3 font-bold text-slate-800"),
                                                    ),
                                                ],
                                            ),
                                        ],
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: table-fixed vs table-auto, Default Separate + Caption Top, RTL + Arbitrary Table Props
                FuzzNode::row(
                    "w-full h-[146px] gap-2.5 justify-between",
                    vec![
                        // Card 4: table-fixed locks Col 1 to w-11 even with wide word vs table-auto expands Col 1
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-slate-900 border border-slate-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "FIXED VS AUTO",
                                    "text-[9px] leading-3 font-bold tracking-wider text-slate-400",
                                ),
                                FuzzNode::col(
                                    "w-full h-[108px] rounded-xl bg-slate-50 p-1.5 justify-between",
                                    vec![
                                        FuzzNode::table(
                                            "w-full table-fixed border-collapse",
                                            None,
                                            vec![
                                                FuzzTableRow::new(
                                                    "bg-sky-100",
                                                    vec![
                                                        FuzzTableCell::th(
                                                            "w-10 border border-slate-500 px-1 py-0.5 text-left",
                                                            cell_txt("FIX", "text-[8px] leading-3 font-bold text-slate-950"),
                                                        ),
                                                        FuzzTableCell::th(
                                                            "border border-slate-500 px-1 py-0.5 text-left",
                                                            cell_txt("COL 2", "text-[8px] leading-3 font-bold text-slate-950"),
                                                        ),
                                                    ],
                                                ),
                                                FuzzTableRow::new(
                                                    "bg-white",
                                                    vec![
                                                        FuzzTableCell::td(
                                                            "border border-slate-500 px-1 py-0.5 overflow-hidden",
                                                            cell_txt("CALIBRATE", "text-[8px] leading-3 font-mono text-rose-700"),
                                                        ),
                                                        FuzzTableCell::td(
                                                            "border border-slate-500 px-1 py-0.5",
                                                            cell_txt("OK", "text-[8px] leading-3 font-mono text-slate-700"),
                                                        ),
                                                    ],
                                                ),
                                            ],
                                        ),
                                        FuzzNode::table(
                                            "w-full table-auto border-collapse",
                                            None,
                                            vec![
                                                FuzzTableRow::new(
                                                    "bg-amber-100",
                                                    vec![
                                                        FuzzTableCell::th(
                                                            "w-10 border border-slate-500 px-1 py-0.5 text-left",
                                                            cell_txt("AUT", "text-[8px] leading-3 font-bold text-slate-950"),
                                                        ),
                                                        FuzzTableCell::th(
                                                            "border border-slate-500 px-1 py-0.5 text-left",
                                                            cell_txt("COL 2", "text-[8px] leading-3 font-bold text-slate-950"),
                                                        ),
                                                    ],
                                                ),
                                                FuzzTableRow::new(
                                                    "bg-white",
                                                    vec![
                                                        FuzzTableCell::td(
                                                            "border border-slate-500 px-1 py-0.5",
                                                            cell_txt("CALIBRATE", "text-[8px] leading-3 font-mono text-sky-700"),
                                                        ),
                                                        FuzzTableCell::td(
                                                            "border border-slate-500 px-1 py-0.5",
                                                            cell_txt("OK", "text-[8px] leading-3 font-mono text-slate-700"),
                                                        ),
                                                    ],
                                                ),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 5: Default border-separate (UA 2px spacing!) + caption-top + row bg
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-slate-900 border border-slate-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "DEFAULT SEP + CAP",
                                    "text-[9px] leading-3 font-bold tracking-wider text-slate-400",
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[108px] rounded-xl bg-slate-50 p-2 items-center justify-center",
                                    FuzzNode::table(
                                        "w-full table-fixed border-separate border border-slate-700 bg-slate-200 caption-top",
                                        Some((
                                            "pb-1 text-[8px] leading-3 font-bold text-slate-900 text-left",
                                            cell_txt("FIG 05. DEFAULT GAP", "text-[8px] leading-3 font-bold text-slate-900"),
                                        )),
                                        vec![
                                            FuzzTableRow::new(
                                                "bg-amber-200",
                                                vec![
                                                    FuzzTableCell::th(
                                                        "border border-slate-600 py-1.5 text-center",
                                                        cell_txt("ID", "text-[8px] leading-3 font-bold text-slate-950"),
                                                    ),
                                                    FuzzTableCell::th(
                                                        "border border-slate-600 py-1.5 text-center",
                                                        cell_txt("VAL", "text-[8px] leading-3 font-bold text-slate-950"),
                                                    ),
                                                ],
                                            ),
                                            FuzzTableRow::new(
                                                "bg-white",
                                                vec![
                                                    FuzzTableCell::td(
                                                        "border border-slate-600 py-1.5 text-center",
                                                        cell_txt("K1", "text-[8px] leading-3 font-mono text-slate-800"),
                                                    ),
                                                    FuzzTableCell::td(
                                                        "border border-slate-600 py-1.5 text-center",
                                                        cell_txt("9.4", "text-[8px] leading-3 font-mono text-sky-700"),
                                                    ),
                                                ],
                                            ),
                                        ],
                                    ),
                                ),
                            ],
                        ),
                        // Card 6: RTL collapsed borders (physical border-l vs border-r!) + Arbitrary table CSS props
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-slate-900 border border-slate-800 p-2.5 justify-between",
                            vec![
                                FuzzNode::text(
                                    "RTL + [ARB] TABLE",
                                    "text-[9px] leading-3 font-bold tracking-wider text-slate-400",
                                ),
                                FuzzNode::col(
                                    "w-full h-[108px] rounded-xl bg-slate-50 p-1.5 justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[46px]",
                                            FuzzNode::dir_scope(
                                                IssDirection::Rtl,
                                                FuzzNode::table(
                                                    "w-full table-fixed border-collapse caption-top",
                                                    Some((
                                                        "text-[8px] leading-3 font-bold text-slate-800 text-start",
                                                        cell_txt("RTL CAP", "text-[8px] leading-3 font-bold text-slate-800"),
                                                    )),
                                                    vec![FuzzTableRow::new(
                                                        "bg-white",
                                                        vec![
                                                            FuzzTableCell::td(
                                                                "border-l-4 border-l-rose-600 border-r-2 border-r-sky-600 border-y border-slate-400 py-1 text-center",
                                                                cell_txt("C1", "text-[8px] leading-3 font-bold text-slate-900"),
                                                            ),
                                                            FuzzTableCell::td(
                                                                "border border-slate-400 py-1 text-center",
                                                                cell_txt("C2", "text-[8px] leading-3 font-bold text-slate-900"),
                                                            ),
                                                        ],
                                                    )],
                                                ),
                                            ),
                                        ),
                                        FuzzNode::table(
                                            "w-full [border-collapse:separate] [border-spacing:6px_2px] [table-layout:fixed] [caption-side:bottom] border border-slate-700 bg-amber-50",
                                            Some((
                                                "text-[7px] leading-3 font-mono text-slate-700 text-center",
                                                cell_txt("[ARB CAP]", "text-[7px] leading-3 font-mono text-slate-700"),
                                            )),
                                            vec![FuzzTableRow::new(
                                                "bg-white",
                                                vec![
                                                    FuzzTableCell::td(
                                                        "border border-sky-600 py-1 text-center",
                                                        cell_txt("A1", "text-[8px] leading-3 font-bold text-sky-700"),
                                                    ),
                                                    FuzzTableCell::td(
                                                        "border border-amber-600 py-1 text-center",
                                                        cell_txt("A2", "text-[8px] leading-3 font-bold text-amber-800"),
                                                    ),
                                                ],
                                            )],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "042-border-collapse-ledger-bench",
        wave: 14,
        mdn_property: "border-collapse",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/border-collapse",
        title: "Financial Ledger & Spec Table Bench (Per-Cell Collapse, Style Priority, Hidden Seam, Separate Spacing, Fixed/Auto, RTL & Arbitrary)",
        tested_classes: "border-collapse border-separate border-spacing-x-2 border-spacing-y-1.5 border-hidden table-fixed table-auto caption-top caption-bottom [border-collapse:separate] [border-spacing:6px_2px] [table-layout:fixed] [caption-side:bottom]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: true,
        root,
    }
}

/// Wave 14 / Scene 043: MDN `writing-mode` (vertical-rl / vertical-lr / sideways-lr,
/// text-orientation upright vs mixed, RTL logical box model ps/pe/ms/me/border-s/rounded-s/start/end,
/// RTL flex/grid mirroring, nested RTL -> LTR island restoration & arbitrary `[direction:rtl]` / logical sizing).
fn scene_043_writing_mode() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-stone-100 p-3",
        FuzzNode::col(
            "w-full h-full gap-2",
            vec![
                // Swiss / Japanese Vertical Press Header
                FuzzNode::row(
                    "w-full h-[24px] items-center justify-between border-b border-stone-300 pb-1",
                    vec![
                        FuzzNode::row(
                            "items-center gap-2",
                            vec![
                                FuzzNode::box_with(
                                    "rounded bg-red-600 px-1.5 py-0.5",
                                    FuzzNode::text(
                                        "W14 / 043",
                                        "text-[9px] leading-3 font-bold tracking-wider text-white",
                                    ),
                                ),
                                FuzzNode::text(
                                    "WRITING-MODE & LOGICAL PRESS",
                                    "text-[11px] leading-4 font-bold tracking-wide text-zinc-950",
                                ),
                            ],
                        ),
                        FuzzNode::text(
                            "MDN: writing-mode / direction / logical",
                            "text-[9px] leading-3 font-mono text-stone-500",
                        ),
                    ],
                ),
                // Row 1: Vertical-RL/LR Book Spines, Upright & Sideways Orientation, RTL Logical Box
                FuzzNode::row(
                    "w-full h-[146px] gap-2.5 justify-between",
                    vec![
                        // Card 1: vertical-rl & vertical-lr book spines flanking horizontal index plate
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "VERTICAL-RL / LR",
                                    "text-[9px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::row(
                                    "w-full h-[108px] rounded-xl bg-stone-50 border border-stone-200 p-2 justify-between items-stretch gap-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-8 h-full rounded-lg bg-zinc-950 flex items-center justify-center",
                                            FuzzNode::text(
                                                "ISSUE 12",
                                                "[writing-mode:vertical-rl] text-[10px] leading-4 font-bold tracking-wider text-amber-400",
                                            ),
                                        ),
                                        FuzzNode::col(
                                            "flex-1 h-full rounded-lg bg-white border border-stone-300 p-1.5 justify-between items-center",
                                            vec![
                                                FuzzNode::text(
                                                    "FOLIO",
                                                    "text-[9px] leading-3 font-bold text-zinc-950",
                                                ),
                                                FuzzNode::empty_box(
                                                    "w-7 h-7 rounded-full bg-red-600",
                                                ),
                                                FuzzNode::text(
                                                    "H-TB",
                                                    "text-[8px] leading-3 font-mono text-stone-500",
                                                ),
                                            ],
                                        ),
                                        FuzzNode::box_with(
                                            "w-8 h-full rounded-lg bg-sky-700 flex items-center justify-center",
                                            FuzzNode::text(
                                                "PRESS",
                                                "[writing-mode:vertical-lr] text-[10px] leading-4 font-bold tracking-wider text-white",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: text-orientation upright vs mixed + sideways-lr
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "UPRIGHT & SIDEWAYS",
                                    "text-[9px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::row(
                                    "w-full h-[108px] rounded-xl bg-stone-50 border border-stone-200 p-2 justify-between items-stretch gap-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "flex-1 h-full rounded-lg bg-amber-100 border border-amber-500 flex items-center justify-center",
                                            FuzzNode::text(
                                                "MIXED",
                                                "[writing-mode:vertical-rl] [text-orientation:mixed] text-[9px] leading-3 font-bold text-zinc-950",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "flex-1 h-full rounded-lg bg-red-600 flex items-center justify-center",
                                            FuzzNode::text(
                                                "UP04",
                                                "[writing-mode:vertical-rl] [text-orientation:upright] text-[9px] leading-3 font-bold text-white",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "flex-1 h-full rounded-lg bg-zinc-900 flex items-center justify-center",
                                            FuzzNode::text(
                                                "SIDE",
                                                "[writing-mode:sideways-lr] text-[9px] leading-3 font-bold text-sky-300",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: RTL Logical Box Model (ps/pe/ms/me/border-s/border-e/rounded-s/text-start/end)
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "RTL LOGICAL BOX",
                                    "text-[9px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[108px]",
                                    FuzzNode::dir_scope(
                                        IssDirection::Rtl,
                                        FuzzNode::col(
                                            "w-full h-full rounded-xl bg-stone-50 border border-stone-200 p-2 justify-between",
                                            vec![
                                                FuzzNode::box_with(
                                                    "w-full ps-5 pe-1.5 py-1.5 border-s-4 border-s-red-600 border-e-2 border-e-sky-600 rounded-s-xl ltr:bg-sky-100 rtl:bg-amber-100",
                                                    FuzzNode::text(
                                                        "START EDGE",
                                                        "w-full text-[9px] leading-3 font-bold text-zinc-950 text-start",
                                                    ),
                                                ),
                                                FuzzNode::box_with(
                                                    "ms-5 me-1 py-1 px-2 rounded-e-lg border-e-4 border-e-zinc-900 bg-white",
                                                    FuzzNode::text(
                                                        "END EDGE",
                                                        "w-full text-[9px] leading-3 font-bold text-sky-700 text-end",
                                                    ),
                                                ),
                                            ],
                                        ),
                                    ),
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: RTL Flex/Grid/Inset, Nested RTL -> LTR Island, [direction:rtl] + Logical Sizing
                FuzzNode::row(
                    "w-full h-[146px] gap-2.5 justify-between",
                    vec![
                        // Card 4: RTL Flex Row + Grid + Absolute start-*/end-*
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "RTL FLEX/GRID/INSET",
                                    "text-[9px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[108px]",
                                    FuzzNode::dir_scope(
                                        IssDirection::Rtl,
                                        FuzzNode::col(
                                            "w-full h-full rounded-xl bg-stone-50 border border-stone-200 p-2 justify-between",
                                            vec![
                                                // Flex row mirrors 1-2-3 right-to-left
                                                FuzzNode::row(
                                                    "w-full flex-row gap-1.5 items-center",
                                                    vec![
                                                        FuzzNode::box_with(
                                                            "w-6 h-5 rounded bg-red-600 flex items-center justify-center",
                                                            FuzzNode::text("1", "text-[9px] leading-3 font-bold text-white"),
                                                        ),
                                                        FuzzNode::box_with(
                                                            "w-6 h-5 rounded bg-amber-500 flex items-center justify-center",
                                                            FuzzNode::text("2", "text-[9px] leading-3 font-bold text-zinc-950"),
                                                        ),
                                                        FuzzNode::box_with(
                                                            "w-6 h-5 rounded bg-sky-600 flex items-center justify-center",
                                                            FuzzNode::text("3", "text-[9px] leading-3 font-bold text-white"),
                                                        ),
                                                    ],
                                                ),
                                                // Grid mirrors A-B-C right-to-left
                                                FuzzNode::grid(
                                                    "w-full grid-cols-3 gap-1",
                                                    vec![
                                                        FuzzNode::box_with(
                                                            "h-5 rounded bg-zinc-900 flex items-center justify-center",
                                                            FuzzNode::text("A", "text-[8px] leading-3 font-bold text-amber-300"),
                                                        ),
                                                        FuzzNode::box_with(
                                                            "h-5 rounded bg-zinc-700 flex items-center justify-center",
                                                            FuzzNode::text("B", "text-[8px] leading-3 font-bold text-white"),
                                                        ),
                                                        FuzzNode::box_with(
                                                            "h-5 rounded bg-zinc-500 flex items-center justify-center",
                                                            FuzzNode::text("C", "text-[8px] leading-3 font-bold text-white"),
                                                        ),
                                                    ],
                                                ),
                                                // Absolute start-1.5 (right in RTL) vs end-1.5 (left in RTL)
                                                FuzzNode::stack(
                                                    "relative w-full h-7 rounded-md bg-stone-200 border border-stone-300",
                                                    vec![
                                                        FuzzNode::box_with(
                                                            "absolute start-1.5 top-1 rounded bg-red-600 px-1.5 py-0.5",
                                                            FuzzNode::text("ST", "text-[8px] leading-3 font-bold text-white"),
                                                        ),
                                                        FuzzNode::box_with(
                                                            "absolute end-1.5 top-1 rounded bg-sky-600 px-1.5 py-0.5",
                                                            FuzzNode::text("EN", "text-[8px] leading-3 font-bold text-white"),
                                                        ),
                                                    ],
                                                ),
                                            ],
                                        ),
                                    ),
                                ),
                            ],
                        ),
                        // Card 5: Nested RTL -> LTR island restoration (logical corners + rtl:/ltr: variants)
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "NESTED RTL > LTR",
                                    "text-[9px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::box_with(
                                    "w-full h-[108px]",
                                    FuzzNode::dir_scope(
                                        IssDirection::Rtl,
                                        FuzzNode::col(
                                            "w-full h-full rounded-xl bg-amber-50 border-2 rtl:border-red-600 p-2 justify-between",
                                            vec![
                                                FuzzNode::text(
                                                    "OUTER RTL",
                                                    "w-full text-[8px] leading-3 font-bold text-red-700 text-start",
                                                ),
                                                FuzzNode::box_with(
                                                    "w-full h-[64px]",
                                                    FuzzNode::dir_scope(
                                                        IssDirection::Ltr,
                                                        FuzzNode::col(
                                                            "w-full h-full ps-4 pe-1.5 py-1.5 border-s-4 border-s-sky-600 rounded-ss-2xl rounded-ee-2xl ltr:bg-sky-100 rtl:bg-amber-300 justify-between",
                                                            vec![
                                                                FuzzNode::text(
                                                                    "INNER LTR",
                                                                    "w-full text-[9px] leading-3 font-bold text-sky-900 text-start",
                                                                ),
                                                                FuzzNode::row(
                                                                    "w-full flex-row gap-1",
                                                                    vec![
                                                                        FuzzNode::box_with(
                                                                            "rounded bg-sky-600 px-1.5 py-0.5",
                                                                            FuzzNode::text("L1", "text-[8px] leading-3 font-bold text-white"),
                                                                        ),
                                                                        FuzzNode::box_with(
                                                                            "rounded bg-zinc-900 px-1.5 py-0.5",
                                                                            FuzzNode::text("L2", "text-[8px] leading-3 font-bold text-amber-300"),
                                                                        ),
                                                                    ],
                                                                ),
                                                            ],
                                                        ),
                                                    ),
                                                ),
                                            ],
                                        ),
                                    ),
                                ),
                            ],
                        ),
                        // Card 6: Arbitrary [direction:rtl] + logical sizing [inline-size]/[block-size]/[padding-inline-start]
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "[DIR] + LOGICAL SIZE",
                                    "text-[9px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[108px] rounded-xl bg-stone-50 border border-stone-200 p-2 justify-between",
                                    vec![
                                        FuzzNode::row(
                                            "[direction:rtl] w-full h-9 rounded-lg bg-zinc-900 p-1.5 items-center gap-1.5",
                                            vec![
                                                FuzzNode::box_with(
                                                    "rounded bg-red-600 px-1.5 py-0.5",
                                                    FuzzNode::text("D1", "text-[8px] leading-3 font-bold text-white"),
                                                ),
                                                FuzzNode::box_with(
                                                    "rounded bg-amber-500 px-1.5 py-0.5",
                                                    FuzzNode::text("D2", "text-[8px] leading-3 font-bold text-zinc-950"),
                                                ),
                                                FuzzNode::text(
                                                    "CSS DIR",
                                                    "text-[8px] leading-3 font-mono text-stone-300",
                                                ),
                                            ],
                                        ),
                                        FuzzNode::box_with(
                                            "[inline-size:112px] [block-size:38px] [padding-inline-start:16px] [margin-inline-start:auto] rounded-lg bg-sky-600 border-2 border-zinc-950 flex items-center",
                                            FuzzNode::text(
                                                "112x38 INL",
                                                "text-[9px] leading-3 font-bold text-white",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "043-writing-mode-logical-press",
        wave: 14,
        mdn_property: "writing-mode",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/writing-mode",
        title: "Vertical Spine & BiDi Logical Press (Vertical-RL/LR, Upright/Sideways, RTL Logical Box, Flex/Grid/Inset, Nested RTL>LTR & Direction)",
        tested_classes: "[writing-mode:vertical-rl] [writing-mode:vertical-lr] [writing-mode:sideways-lr] [text-orientation:mixed] [text-orientation:upright] ps-5 pe-1.5 ms-5 me-1 border-s-4 border-e-2 rounded-s-xl rounded-e-lg rounded-ss-2xl rounded-ee-2xl start-1.5 end-1.5 text-start text-end rtl:bg-amber-100 ltr:bg-sky-100 [direction:rtl] [inline-size:112px] [block-size:38px] [padding-inline-start:16px] [margin-inline-start:auto]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Scene 044: MDN `list-style-type` - Editorial Index & Counter Ledger.
///
/// Exercises `list-disc`, `list-decimal`, `list-none`, `list-outside` vs `list-inside`
/// (including multi-line wrapped items and boxed `<li>` styling), counter keywords
/// (`list-[upper-roman]`, `list-[lower-alpha]`, `list-[decimal-leading-zero]`, `list-[square]`,
/// `list-['->']`), `marker:*` color/weight/size/content and per-item overrides, SVG data-URI
/// `list-image-[url(...)]`, `<ul>`-to-`<li>` font/color inheritance, RTL `dir_rtl` mirroring,
/// and arbitrary `[list-style-type:...]` / `[list-style-position:...]`.
fn scene_044_list_style_type() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-stone-100 p-3",
        FuzzNode::col(
            "w-full h-full gap-2",
            vec![
                // Header
                FuzzNode::row(
                    "w-full h-[30px] items-center justify-between border-b border-stone-300 pb-1.5",
                    vec![
                        FuzzNode::row(
                            "items-center gap-2",
                            vec![
                                FuzzNode::box_with(
                                    "rounded bg-zinc-900 px-1.5 py-0.5",
                                    FuzzNode::text(
                                        "LIST 044",
                                        "text-[9px] leading-3 font-mono font-bold text-amber-300",
                                    ),
                                ),
                                FuzzNode::text(
                                    "Editorial Index & Counter Ledger",
                                    "text-[13px] leading-4 font-bold tracking-tight text-zinc-950",
                                ),
                            ],
                        ),
                        FuzzNode::text(
                            "list-style-type / marker:*",
                            "text-[9px] leading-3 font-mono text-stone-500",
                        ),
                    ],
                ),
                // Row 1: Disc/Decimal Outside, Inside Wrapped + Boxed LI, Counter Keywords
                FuzzNode::row(
                    "w-full h-[145px] gap-2",
                    vec![
                        // Card 1: Canonical list-disc & list-decimal outside with marker:* color/weight
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "DISC + DECIMAL OUTSIDE",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[108px] justify-between",
                                    vec![
                                        FuzzNode::list(
                                            "list-disc list-outside pl-5 gap-0.5 text-[10px] leading-3.5 text-zinc-800 marker:text-red-600",
                                            vec![
                                                FuzzNode::list_item("Aperture check", "text-[10px] leading-3.5 text-zinc-800"),
                                                FuzzNode::list_item("Shutter timing", "text-[10px] leading-3.5 text-zinc-800"),
                                                FuzzNode::list_item("Film advance", "text-[10px] leading-3.5 text-zinc-800"),
                                            ],
                                        ),
                                        FuzzNode::list(
                                            "list-decimal list-outside pl-5 gap-0.5 text-[10px] leading-3.5 text-zinc-800 marker:text-sky-700 marker:font-bold",
                                            vec![
                                                FuzzNode::list_item("Mount plate", "text-[10px] leading-3.5 text-zinc-800"),
                                                FuzzNode::list_item("Lock collar", "text-[10px] leading-3.5 text-zinc-800"),
                                                FuzzNode::list_item("Log frame", "text-[10px] leading-3.5 text-zinc-800"),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: list-inside multi-line wrapping + boxed <li>
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "INSIDE WRAP + BOXED LI",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[108px] justify-between",
                                    vec![
                                        FuzzNode::list(
                                            "list-disc list-inside gap-1 text-[9px] leading-3.5 text-zinc-800 marker:text-amber-600",
                                            vec![
                                                FuzzNode::list_item(
                                                    "Inside marker aligns first line then wraps flush left",
                                                    "text-[9px] leading-3.5 text-zinc-800",
                                                ),
                                                FuzzNode::list_item(
                                                    "Padded amber badge item",
                                                    "text-[9px] leading-3.5 text-zinc-900 bg-amber-50 border border-amber-300 rounded px-1.5 py-0.5",
                                                ),
                                            ],
                                        ),
                                        FuzzNode::list(
                                            "list-decimal list-inside gap-0.5 text-[9px] leading-3.5 text-zinc-800 marker:text-sky-700 marker:font-bold",
                                            vec![
                                                FuzzNode::list_item("Indexed wrap line one two three four", "text-[9px] leading-3.5 text-zinc-800"),
                                                FuzzNode::list_item("Second entry", "text-[9px] leading-3.5 text-zinc-800"),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: Counter Keywords (upper-roman, lower-alpha, decimal-leading-zero, custom string)
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "COUNTER KEYWORDS",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[108px] justify-between",
                                    vec![
                                        FuzzNode::list(
                                            "list-[upper-roman] list-outside pl-6 gap-0.5 text-[9px] leading-3 text-zinc-800 marker:text-zinc-900 marker:font-bold",
                                            vec![
                                                FuzzNode::list_item("Roman first", "text-[9px] leading-3 text-zinc-800"),
                                                FuzzNode::list_item("Roman second", "text-[9px] leading-3 text-zinc-800"),
                                            ],
                                        ),
                                        FuzzNode::list(
                                            "list-[lower-alpha] list-outside pl-6 gap-0.5 text-[9px] leading-3 text-zinc-800 marker:text-red-600",
                                            vec![
                                                FuzzNode::list_item("Alpha a", "text-[9px] leading-3 text-zinc-800"),
                                                FuzzNode::list_item("Alpha b", "text-[9px] leading-3 text-zinc-800"),
                                            ],
                                        ),
                                        FuzzNode::list(
                                            "list-[decimal-leading-zero] list-outside pl-6 gap-0.5 text-[9px] leading-3 text-zinc-800 marker:text-sky-700",
                                            vec![
                                                FuzzNode::list_item("Zero-pad 01", "text-[9px] leading-3 text-zinc-800"),
                                                FuzzNode::list_item("Zero-pad 02", "text-[9px] leading-3 text-zinc-800"),
                                            ],
                                        ),
                                        FuzzNode::list(
                                            "list-['>>'] list-outside pl-6 gap-0.5 text-[9px] leading-3 text-zinc-800 marker:text-amber-600",
                                            vec![
                                                FuzzNode::list_item("String token", "text-[9px] leading-3 text-zinc-800"),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Marker Size/Content/Per-LI, List-Image + Inheritance, RTL + Arbitrary Props
                FuzzNode::row(
                    "w-full h-[145px] gap-2",
                    vec![
                        // Card 4: marker:text-[18px] size scaling, marker:content-['§'], per-<li> override
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "MARKER SIZE + PER-LI",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[108px] justify-between",
                                    vec![
                                        FuzzNode::list(
                                            "list-disc list-outside pl-6 gap-1 text-[10px] leading-4 text-zinc-800 marker:text-red-600 marker:text-[18px]",
                                            vec![
                                                FuzzNode::list_item("Big 18px disc", "text-[10px] leading-4 text-zinc-800"),
                                                FuzzNode::list_item("Per-LI sky", "text-[10px] leading-4 text-zinc-800 marker:text-sky-600"),
                                                FuzzNode::list_item("Per-LI none", "text-[10px] leading-4 text-zinc-800 list-none"),
                                            ],
                                        ),
                                        FuzzNode::list(
                                            "list-decimal list-outside pl-6 gap-0.5 text-[10px] leading-3.5 text-zinc-800 marker:content-['§'] marker:text-amber-700 marker:font-bold",
                                            vec![
                                                FuzzNode::list_item("Section alpha", "text-[10px] leading-3.5 text-zinc-800"),
                                                FuzzNode::list_item("Section beta", "text-[10px] leading-3.5 text-zinc-800"),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 5: list-image-[url(svg)] + parent <ul> text/font inheritance to bare <li>
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "LIST-IMAGE + INHERIT",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[108px] justify-between",
                                    vec![
                                        FuzzNode::list(
                                            "list-outside pl-5 gap-1 list-image-[url(data:image/svg+xml,%3Csvg%20xmlns=%27http://www.w3.org/2000/svg%27%20width=%278%27%20height=%278%27%3E%3Crect%20width=%278%27%20height=%278%27%20rx=%272%27%20fill=%27%23dc2626%27/%3E%3C/svg%3E)]",
                                            vec![
                                                FuzzNode::list_item("SVG data marker", "text-[10px] leading-3.5 text-zinc-800"),
                                                FuzzNode::list_item("Second SVG row", "text-[10px] leading-3.5 text-zinc-800"),
                                            ],
                                        ),
                                        FuzzNode::box_with(
                                            "w-full rounded-lg bg-stone-50 border border-stone-200 p-1.5",
                                            FuzzNode::list(
                                                "list-disc list-outside pl-4 gap-0.5 text-[10px] leading-3.5 font-semibold text-sky-800 marker:text-amber-600",
                                                vec![
                                                    FuzzNode::list_item("Inherited sky 10px", ""),
                                                    FuzzNode::list_item("Inherited bold row", ""),
                                                ],
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 6: RTL dir_rtl mirroring + arbitrary [list-style-type] / [list-style-position]
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "RTL + ARBITRARY PROPS",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[108px] justify-between",
                                    vec![
                                        FuzzNode::dir_scope(
                                            IssDirection::Rtl,
                                            FuzzNode::box_with(
                                                "w-full rounded-lg bg-amber-50 border border-amber-300 p-1.5",
                                                FuzzNode::list(
                                                    "list-decimal list-outside pe-6 gap-0.5 text-[10px] leading-3.5 text-zinc-900 marker:text-red-600 marker:font-bold",
                                                    vec![
                                                        FuzzNode::list_item("RTL item one", "text-[10px] leading-3.5 text-zinc-900 text-start"),
                                                        FuzzNode::list_item("RTL item two", "text-[10px] leading-3.5 text-zinc-900 text-start"),
                                                    ],
                                                ),
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full rounded-lg bg-stone-50 border border-stone-200 p-1.5",
                                            FuzzNode::list(
                                                "[list-style-type:square] [list-style-position:inside] gap-0.5 text-[10px] leading-3.5 text-zinc-800 marker:text-sky-700",
                                                vec![
                                                    FuzzNode::list_item("[type:square]", "text-[10px] leading-3.5 text-zinc-800"),
                                                    FuzzNode::list_item("[pos:inside]", "text-[10px] leading-3.5 text-zinc-800"),
                                                ],
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "044-list-style-type-editorial-index",
        wave: 14,
        mdn_property: "list-style-type",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/list-style-type",
        title: "Editorial Index & Counter Ledger (Disc/Decimal, Inside Wrap, Counter Keywords, Marker Pseudo, SVG Image, Inheritance & RTL)",
        tested_classes: "list-disc list-decimal list-none list-outside list-inside list-[upper-roman] list-[lower-alpha] list-[decimal-leading-zero] list-['>>'] marker:text-red-600 marker:text-sky-700 marker:font-bold marker:text-[18px] marker:content-['§'] list-image-[url(data:image/svg+xml,...)] [list-style-type:square] [list-style-position:inside]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Scene 045: MDN `text-wrap` - Editorial Typesetting & Line-Break Desk.
///
/// Exercises `text-wrap`, `text-balance` (including `w-fit` container preservation),
/// `text-pretty` (orphan/widow avoidance), `text-nowrap`, `break-words` (`wrap-break-word`)
/// vs `wrap-anywhere` intrinsic min-content sizing, `break-all`, `break-keep`,
/// `hyphens-none` vs `hyphens-manual` (`\u{00AD}`) vs `hyphens-auto` (`lang="en"`),
/// `whitespace-pre-line` / `pre-wrap` / `break-spaces`, and arbitrary `[text-wrap:balance]`,
/// `[word-break:break-all]`, `[overflow-wrap:anywhere]`, `[white-space:pre-wrap]`.
fn scene_045_text_wrap() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-stone-100 p-3",
        FuzzNode::col(
            "w-full h-full gap-2",
            vec![
                // Header
                FuzzNode::row(
                    "w-full h-[30px] items-center justify-between border-b border-stone-300 pb-1.5",
                    vec![
                        FuzzNode::row(
                            "items-center gap-2",
                            vec![
                                FuzzNode::box_with(
                                    "rounded bg-red-600 px-1.5 py-0.5",
                                    FuzzNode::text(
                                        "WRAP 045",
                                        "text-[9px] leading-3 font-mono font-bold text-white",
                                    ),
                                ),
                                FuzzNode::text(
                                    "Editorial Typesetting & Line-Break Desk",
                                    "text-[13px] leading-4 font-bold tracking-tight text-zinc-950",
                                ),
                            ],
                        ),
                        FuzzNode::text(
                            "text-wrap / break / hyphens",
                            "text-[9px] leading-3 font-mono text-stone-500",
                        ),
                    ],
                ),
                // Row 1: Balance vs Default + w-fit, Pretty vs Nowrap, Break-Words vs Wrap-Anywhere vs Break-All
                FuzzNode::row(
                    "w-full h-[145px] gap-2",
                    vec![
                        // Card 1: text-wrap vs text-balance & w-fit width preservation
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "WRAP VS TEXT-BALANCE",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[108px] justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[138px] rounded bg-stone-50 border border-stone-200 px-1.5 py-0.5",
                                            FuzzNode::text(
                                                "Optical Grid Typesetting Spec",
                                                "w-full text-[10px] leading-3.5 font-semibold text-zinc-900 text-wrap",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[138px] rounded bg-amber-50 border border-amber-300 px-1.5 py-0.5",
                                            FuzzNode::text(
                                                "Optical Grid Typesetting Spec",
                                                "w-full text-[10px] leading-3.5 font-semibold text-zinc-950 text-balance text-center",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-fit max-w-[138px] rounded bg-sky-50 border border-sky-400 px-1.5 py-0.5",
                                            FuzzNode::text(
                                                "Balanced Fit Box Heading Spec",
                                                "text-[9px] leading-3 font-bold text-sky-900 text-balance",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: text-pretty (orphan avoidance) vs text-nowrap
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "TEXT-PRETTY + NOWRAP",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[108px] justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[138px] rounded bg-stone-50 border border-stone-200 px-1.5 py-1",
                                            FuzzNode::text(
                                                "Precision optical rules keep every column line clean, neat and crisp now.",
                                                "w-full text-[10px] leading-3.5 text-zinc-900 text-pretty",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[138px] rounded bg-amber-50 border border-amber-300 px-1.5 py-1 overflow-hidden",
                                            FuzzNode::text(
                                                "Unbroken telemetry stream across viewport",
                                                "text-[9px] leading-3.5 font-mono font-bold text-zinc-900 text-nowrap",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: break-words vs break-all vs wrap-anywhere min-content
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "BREAK-WORDS / ANYWHERE",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[108px] justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[138px] rounded bg-stone-50 border border-stone-200 px-1.5 py-0.5",
                                            FuzzNode::text(
                                                "Ref: ELECTROMAGNETICCALIBRATION",
                                                "w-full text-[9px] leading-3 font-mono text-zinc-900 wrap-break-word",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[138px] rounded bg-amber-50 border border-amber-300 px-1.5 py-0.5",
                                            FuzzNode::text(
                                                "ID: CALIBRATION-994820-ALPHA",
                                                "w-full text-[9px] leading-3 font-mono text-zinc-900 break-all",
                                            ),
                                        ),
                                        FuzzNode::row(
                                            "w-[138px] h-[34px] gap-1.5 items-start overflow-hidden",
                                            vec![
                                                FuzzNode::box_with(
                                                    "w-min rounded bg-red-50 border border-red-300 px-1 py-0.5",
                                                    FuzzNode::text(
                                                        "OVERFLOW",
                                                        "text-[8px] leading-3 font-mono text-red-900 wrap-break-word",
                                                    ),
                                                ),
                                                FuzzNode::box_with(
                                                    "w-min rounded bg-sky-50 border border-sky-400 px-1 py-0.5",
                                                    FuzzNode::text(
                                                        "A1B",
                                                        "text-[8px] leading-3 font-mono text-sky-900 wrap-anywhere",
                                                    ),
                                                ),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Hyphens None/Manual/Auto, Whitespace Pre-Line/Pre-Wrap/Break-Spaces, Arbitrary + Break-Keep
                FuzzNode::row(
                    "w-full h-[145px] gap-2",
                    vec![
                        // Card 4: hyphens-none vs hyphens-manual vs hyphens-auto (lang="en")
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "HYPHENS NONE / MAN / AUTO",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[108px] justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[88px] rounded bg-stone-50 border border-stone-200 px-1.5 py-0.5 overflow-hidden",
                                            FuzzNode::text(
                                                "Raw trans\u{00AD}forma\u{00AD}tion",
                                                "w-full text-[9px] leading-3 text-zinc-900 hyphens-none",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[88px] rounded bg-amber-50 border border-amber-300 px-1.5 py-0.5",
                                            FuzzNode::text(
                                                "Man electro\u{00AD}mag\u{00AD}net\u{00AD}ic",
                                                "w-full text-[9px] leading-3 text-zinc-900 hyphens-manual",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[88px] rounded bg-sky-50 border border-sky-400 px-1.5 py-0.5",
                                            FuzzNode::text(
                                                "Auto internationalization",
                                                "w-full text-[9px] leading-3 text-zinc-900 hyphens-auto",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 5: whitespace-pre-line / whitespace-pre-wrap / whitespace-break-spaces
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "WHITESPACE MODES",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[108px] justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[138px] rounded bg-stone-50 border border-stone-200 px-1.5 py-0.5",
                                            FuzzNode::text(
                                                "Line   one\n  Line   two wraps",
                                                "w-full text-[9px] leading-3 font-mono text-zinc-900 whitespace-pre-line",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[138px] rounded bg-amber-50 border border-amber-300 px-1.5 py-0.5",
                                            FuzzNode::text(
                                                "A   B   C\n  Indent wraps",
                                                "w-full text-[9px] leading-3 font-mono text-zinc-900 whitespace-pre-wrap",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[138px] rounded bg-sky-50 border border-sky-300 px-1.5 py-0.5",
                                            FuzzNode::text(
                                                "Tag                   end",
                                                "w-full text-[9px] leading-3 font-mono text-zinc-900 whitespace-break-spaces",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 6: Arbitrary [text-wrap], [word-break], [overflow-wrap], [white-space]
                        FuzzNode::col(
                            "w-[160px] h-full rounded-2xl bg-white border border-stone-300 p-2.5 justify-between shadow-sm",
                            vec![
                                FuzzNode::text(
                                    "ARBITRARY [WRAP/BREAK]",
                                    "text-[8px] leading-3 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[108px] justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-[138px] rounded bg-stone-50 border border-stone-200 px-1.5 py-0.5",
                                            FuzzNode::text(
                                                "Compact Arbitrary Balance Heading",
                                                "w-full text-[9px] leading-3 font-semibold text-zinc-900 [text-wrap:balance] text-center",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[138px] rounded bg-amber-50 border border-amber-300 px-1.5 py-0.5",
                                            FuzzNode::text(
                                                "Key: ARBITRARYBREAKALL99",
                                                "w-full text-[9px] leading-3 font-mono text-zinc-900 [word-break:break-all]",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[138px] rounded bg-sky-50 border border-sky-300 px-1.5 py-0.5",
                                            FuzzNode::text(
                                                "ARBITRARYOVERFLOWWRAPTOKEN",
                                                "w-full text-[9px] leading-3 font-mono text-zinc-900 [overflow-wrap:anywhere]",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-[138px] rounded bg-red-50 border border-red-300 px-1.5 py-0.5",
                                            FuzzNode::text(
                                                "X   Y\n  Z",
                                                "w-full text-[8px] leading-3 font-mono text-red-900 [white-space:pre-wrap]",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "045-text-wrap-typesetting-desk",
        wave: 14,
        mdn_property: "text-wrap",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/text-wrap",
        title: "Editorial Typesetting & Line-Break Desk (Balance, Pretty, Nowrap, Wrap-Anywhere vs Break-Word, Hyphens, Whitespace & Arbitrary)",
        tested_classes: "text-wrap text-balance text-pretty text-nowrap wrap-break-word break-all wrap-anywhere w-min hyphens-none hyphens-manual hyphens-auto whitespace-pre-line whitespace-pre-wrap whitespace-break-spaces [text-wrap:balance] [word-break:break-all] [overflow-wrap:anywhere] [white-space:pre-wrap]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Wave 15 / Scene 046: MDN `background-position` (4-value edge offsets, 9 keyword corners,
/// bg-origin-border/padding/content + repeat-x/y/no-repeat, negative offsets, multi-layer
/// comma-separated positions with gradients and data-URI tiles, and arbitrary [background-position:...]).
fn scene_046_background_position() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-slate-100 p-3.5",
        FuzzNode::col(
            "w-full h-full justify-between",
            vec![
                // Header
                FuzzNode::row(
                    "w-full items-center justify-between px-0.5",
                    vec![
                        FuzzNode::text(
                            "REGISTRATION & ANCHOR BENCH",
                            "text-[11px] leading-4 font-bold tracking-widest text-slate-900",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-white border border-slate-300 px-2.5 py-0.5 shadow-xs",
                            FuzzNode::text(
                                "BACKGROUND-POSITION / ORIGIN",
                                "text-[10px] leading-4 font-semibold tracking-wider text-sky-700",
                            ),
                        ),
                    ],
                ),
                // Row 1: 9 Keyword Corners, 4-Value Edge Offsets, Origin x Repeat
                FuzzNode::row(
                    "w-full h-[146px] justify-between",
                    vec![
                        // Card 1: All 9 keyword corners bg-left-top through bg-right-bottom
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "9-CORNER KEYWORDS",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::grid(
                                    "w-full h-[102px] grid-cols-3 grid-rows-3 gap-1",
                                    vec![
                                        FuzzNode::empty_box("w-full h-full rounded bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[16px_8px] bg-no-repeat bg-left-top"),
                                        FuzzNode::empty_box("w-full h-full rounded bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[16px_8px] bg-no-repeat bg-top"),
                                        FuzzNode::empty_box("w-full h-full rounded bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[16px_8px] bg-no-repeat bg-right-top"),
                                        FuzzNode::empty_box("w-full h-full rounded bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[16px_8px] bg-no-repeat bg-left"),
                                        FuzzNode::empty_box("w-full h-full rounded bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[16px_8px] bg-no-repeat bg-center"),
                                        FuzzNode::empty_box("w-full h-full rounded bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[16px_8px] bg-no-repeat bg-right"),
                                        FuzzNode::empty_box("w-full h-full rounded bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[16px_8px] bg-no-repeat bg-left-bottom"),
                                        FuzzNode::empty_box("w-full h-full rounded bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[16px_8px] bg-no-repeat bg-bottom"),
                                        FuzzNode::empty_box("w-full h-full rounded bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[16px_8px] bg-no-repeat bg-right-bottom"),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: 4-value edge offsets (px and %)
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "4-VALUE EDGE OFFSETS",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::empty_box(
                                            "w-full h-[48px] rounded-lg border border-slate-400 bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[32px_16px] bg-no-repeat bg-position-[right_12px_bottom_8px]",
                                        ),
                                        FuzzNode::empty_box(
                                            "w-full h-[48px] rounded-lg border border-slate-400 bg-slate-900 bg-[linear-gradient(135deg,#f59e0b_50%,#0ea5e9_50%)] bg-size-[36px_18px] bg-no-repeat bg-position-[left_10%_top_20%]",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: bg-origin-border/padding/content interacting with position & repeat
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "ORIGIN x REPEAT",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::empty_box(
                                            "w-full h-[31px] rounded-md border-4 border-amber-500/45 p-1.5 bg-slate-900 bg-origin-border bg-clip-border bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[24px_12px] bg-left-top bg-no-repeat",
                                        ),
                                        FuzzNode::empty_box(
                                            "w-full h-[31px] rounded-md border-4 border-sky-500/45 p-1.5 bg-slate-900 bg-origin-padding bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[24px_12px] bg-right-bottom bg-repeat-x",
                                        ),
                                        FuzzNode::empty_box(
                                            "w-full h-[31px] rounded-md border-4 border-rose-500/45 p-1.5 bg-slate-900 bg-origin-content bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[24px_12px] bg-left-top bg-repeat-y",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Negative Offsets, Multi-Layer Positions, Arbitrary [background-position:...]
                FuzzNode::row(
                    "w-full h-[146px] justify-between",
                    vec![
                        // Card 4: Negative offsets (no-repeat clipped & repeat phase shift)
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "NEGATIVE OFFSETS",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::empty_box(
                                            "w-full h-[48px] rounded-lg border border-slate-400 bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[40px_20px] bg-no-repeat bg-position-[-8px_-6px]",
                                        ),
                                        FuzzNode::empty_box(
                                            "w-full h-[48px] rounded-lg border border-slate-400 bg-slate-900 bg-[linear-gradient(135deg,#fbbf24_50%,#0f172a_50%)] bg-size-[28px_18px] bg-repeat bg-position-[-8px_-6px]",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 5: Multi-layer comma-separated [background-position:left_top,right_bottom]
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "MULTI-LAYER POSITIONS",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::empty_box(
                                            "w-full h-[48px] rounded-lg border border-slate-400 bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC'),linear-gradient(135deg,#0284c7_0%,#f59e0b_100%)] [background-position:left_top,right_bottom] [background-size:32px_16px,64px_24px] [background-repeat:no-repeat,no-repeat]",
                                        ),
                                        FuzzNode::empty_box(
                                            "w-full h-[48px] rounded-lg border border-slate-400 bg-slate-900 bg-[radial-gradient(circle,#fb7185_55%,transparent_60%),linear-gradient(90deg,#38bdf8_0%,#1e3a8a_100%)] [background-position:right_8px_top_6px,left_bottom] [background-size:24px_24px,80px_18px] [background-repeat:no-repeat,no-repeat]",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 6: Arbitrary [background-position:...]
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "ARBITRARY [BG-POS]",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::empty_box(
                                            "w-full h-[48px] rounded-lg border border-slate-400 bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[32px_16px] bg-no-repeat [background-position:right_14px_bottom_6px]",
                                        ),
                                        FuzzNode::empty_box(
                                            "w-full h-[48px] rounded-lg border border-slate-400 bg-slate-900 bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-size-[28px_14px] bg-repeat-x [background-position:25%_75%]",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "046-background-position-registration-bench",
        wave: 15,
        mdn_property: "background-position",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/background-position",
        title: "Registration & Anchor Bench (4-Value Edge Offsets, 9 Corners, Origin x Repeat, Negative, Multi-Layer & Arbitrary)",
        tested_classes: "bg-left-top bg-top bg-right-top bg-left bg-center bg-right bg-left-bottom bg-bottom bg-right-bottom bg-position-[right_12px_bottom_8px] bg-position-[left_10%_top_20%] bg-position-[-8px_-6px] bg-origin-border bg-origin-padding bg-origin-content bg-no-repeat bg-repeat-x bg-repeat-y [background-position:left_top,right_bottom] [background-position:right_8px_top_6px,left_bottom] [background-position:right_14px_bottom_6px] [background-position:25%_75%]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Wave 15 / Scene 047: MDN `grid-auto-flow` (`grid-flow-row` vs `grid-flow-col`, sparse vs
/// `grid-flow-row-dense` / `grid-flow-col-dense` hole backfilling, explicit `col-start`/`row-start`
/// collisions, implicit track sizing `auto-cols-*`/`auto-rows-*`, and arbitrary `[grid-auto-*]`).
fn scene_047_grid_auto_flow() -> FuzzScene {
    let cell = |label: &'static str, classes: &'static str| {
        FuzzNode::box_with(
            classes,
            FuzzNode::text(
                label,
                "text-[8px] leading-3 font-bold text-white",
            ),
        )
    };

    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-stone-100 p-3.5",
        FuzzNode::col(
            "w-full h-full justify-between",
            vec![
                // Header
                FuzzNode::row(
                    "w-full items-center justify-between px-0.5",
                    vec![
                        FuzzNode::text(
                            "BENTO PACKING & IMPLICIT TRACKS",
                            "text-[11px] leading-4 font-bold tracking-widest text-stone-900",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-white border border-stone-300 px-2.5 py-0.5 shadow-xs",
                            FuzzNode::text(
                                "GRID-AUTO-FLOW / AUTO-TRACKS",
                                "text-[10px] leading-4 font-semibold tracking-wider text-amber-700",
                            ),
                        ),
                    ],
                ),
                // Row 1: Row Sparse vs Dense, Col Sparse vs Dense, Explicit Collision + Span-2
                FuzzNode::row(
                    "w-full h-[146px] justify-between",
                    vec![
                        // Card 1: grid-flow-row (sparse) vs grid-flow-row-dense (backfilled)
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "ROW SPARSE vs DENSE",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::grid(
                                            "w-full grid-cols-4 grid-flow-row auto-rows-[20px] gap-1 rounded-lg bg-stone-100 p-1",
                                            vec![
                                                cell("A", "rounded bg-slate-700 items-center justify-center"),
                                                cell("B2", "col-span-2 rounded bg-sky-600 items-center justify-center"),
                                                cell("C2", "col-span-2 rounded bg-amber-600 items-center justify-center"),
                                                cell("D", "rounded bg-emerald-600 items-center justify-center"),
                                                cell("E", "rounded bg-rose-600 items-center justify-center"),
                                            ],
                                        ),
                                        FuzzNode::grid(
                                            "w-full grid-cols-4 grid-flow-row-dense auto-rows-[20px] gap-1 rounded-lg bg-stone-100 p-1",
                                            vec![
                                                cell("A", "rounded bg-slate-700 items-center justify-center"),
                                                cell("B2", "col-span-2 rounded bg-sky-600 items-center justify-center"),
                                                cell("C2", "col-span-2 rounded bg-amber-600 items-center justify-center"),
                                                cell("D", "rounded bg-emerald-600 items-center justify-center"),
                                                cell("E", "rounded bg-rose-600 items-center justify-center"),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: grid-flow-col (sparse) vs grid-flow-col-dense (backfilled)
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "COL SPARSE vs DENSE",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::grid(
                                            "w-full h-[48px] grid-rows-2 grid-flow-col auto-cols-[27px] gap-1 rounded-lg bg-stone-100 p-1",
                                            vec![
                                                cell("1", "rounded bg-slate-700 items-center justify-center"),
                                                cell("2", "row-span-2 rounded bg-sky-600 items-center justify-center"),
                                                cell("3", "row-span-2 rounded bg-amber-600 items-center justify-center"),
                                                cell("4", "rounded bg-emerald-600 items-center justify-center"),
                                                cell("5", "rounded bg-rose-600 items-center justify-center"),
                                            ],
                                        ),
                                        FuzzNode::grid(
                                            "w-full h-[48px] grid-rows-2 grid-flow-col-dense auto-cols-[27px] gap-1 rounded-lg bg-stone-100 p-1",
                                            vec![
                                                cell("1", "rounded bg-slate-700 items-center justify-center"),
                                                cell("2", "row-span-2 rounded bg-sky-600 items-center justify-center"),
                                                cell("3", "row-span-2 rounded bg-amber-600 items-center justify-center"),
                                                cell("4", "rounded bg-emerald-600 items-center justify-center"),
                                                cell("5", "rounded bg-rose-600 items-center justify-center"),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: Explicit col-start / row-start colliding with 2x2 auto-placed bento
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "EXPLICIT COLLISION",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::grid(
                                    "w-full h-[102px] grid-cols-4 grid-flow-row-dense auto-rows-[22px] gap-1 rounded-lg bg-stone-100 p-1 content-start",
                                    vec![
                                        cell("PIN", "col-start-2 row-start-1 col-span-2 rounded bg-rose-600 items-center justify-center"),
                                        cell("R2", "col-start-1 row-start-2 rounded bg-amber-600 items-center justify-center"),
                                        cell("2x2", "col-span-2 row-span-2 rounded bg-sky-600 items-center justify-center"),
                                        cell("A", "rounded bg-slate-700 items-center justify-center"),
                                        cell("B", "rounded bg-emerald-600 items-center justify-center"),
                                        cell("C", "rounded bg-indigo-600 items-center justify-center"),
                                        cell("D", "rounded bg-teal-600 items-center justify-center"),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: auto-cols, auto-rows, Arbitrary [grid-auto-*]
                FuzzNode::row(
                    "w-full h-[146px] justify-between",
                    vec![
                        // Card 4: auto-cols-[44px] vs auto-cols-fr
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "AUTO-COLS SIZING",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::grid(
                                            "w-full h-[48px] grid-rows-2 grid-flow-col auto-cols-[44px] gap-1 rounded-lg bg-stone-100 p-1",
                                            vec![
                                                cell("44a", "rounded bg-sky-600 items-center justify-center"),
                                                cell("44b", "rounded bg-sky-800 items-center justify-center"),
                                                cell("44c", "row-span-2 rounded bg-amber-600 items-center justify-center"),
                                            ],
                                        ),
                                        FuzzNode::grid(
                                            "w-full h-[48px] grid-rows-2 grid-flow-col auto-cols-fr gap-1 rounded-lg bg-stone-100 p-1",
                                            vec![
                                                cell("FR1", "rounded bg-emerald-600 items-center justify-center"),
                                                cell("FR2", "rounded bg-emerald-800 items-center justify-center"),
                                                cell("FR3", "row-span-2 rounded bg-indigo-600 items-center justify-center"),
                                                cell("FR4", "row-span-2 rounded bg-rose-600 items-center justify-center"),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 5: auto-rows-[32px] vs auto-rows-min
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "AUTO-ROWS SIZING",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::grid(
                                            "w-full grid-cols-2 grid-flow-row auto-rows-[32px] gap-1 rounded-lg bg-stone-100 p-1",
                                            vec![
                                                cell("32A", "rounded bg-sky-600 items-center justify-center"),
                                                cell("32B", "rounded bg-amber-600 items-center justify-center"),
                                            ],
                                        ),
                                        FuzzNode::grid(
                                            "w-full h-[54px] grid-cols-2 grid-flow-row auto-rows-min gap-1 rounded-lg bg-stone-100 p-1 content-start",
                                            vec![
                                                cell("MIN1", "rounded bg-emerald-600 px-1 py-1 items-center justify-center"),
                                                cell("MIN2", "rounded bg-rose-600 px-1 py-1 items-center justify-center"),
                                                cell("MIN3", "col-span-2 rounded bg-slate-700 px-1 py-1 items-center justify-center"),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 6: Arbitrary [grid-auto-flow:column_dense], [grid-auto-columns:minmax(36px,1fr)], [grid-auto-rows:28px]
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "ARBITRARY [GRID-AUTO]",
                                    "text-[10px] leading-4 font-bold tracking-wider text-stone-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::grid(
                                            "w-full h-[46px] grid-rows-2 [grid-auto-flow:column_dense] [grid-auto-columns:minmax(36px,1fr)] gap-1 rounded-lg bg-stone-100 p-1",
                                            vec![
                                                cell("C1", "rounded bg-slate-700 items-center justify-center"),
                                                cell("C2", "row-span-2 rounded bg-sky-600 items-center justify-center"),
                                                cell("C3", "rounded bg-emerald-600 items-center justify-center"),
                                                cell("C4", "row-span-2 rounded bg-amber-600 items-center justify-center"),
                                            ],
                                        ),
                                        FuzzNode::grid(
                                            "w-full grid-cols-3 [grid-auto-flow:row_dense] [grid-auto-rows:28px] gap-1 rounded-lg bg-stone-100 p-1",
                                            vec![
                                                cell("R1", "rounded bg-slate-700 items-center justify-center"),
                                                cell("R2", "col-span-2 rounded bg-rose-600 items-center justify-center"),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "047-grid-auto-flow-bento-packer",
        wave: 15,
        mdn_property: "grid-auto-flow",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/grid-auto-flow",
        title: "Bento Packing & Implicit Tracks (Row/Col Sparse vs Dense, Span Collisions, Auto-Cols/Rows & Arbitrary)",
        tested_classes: "grid-flow-row grid-flow-col grid-flow-row-dense grid-flow-col-dense col-span-2 row-span-2 col-start-2 row-start-1 row-start-2 auto-cols-[44px] auto-cols-fr auto-rows-[32px] auto-rows-min [grid-auto-flow:column_dense] [grid-auto-flow:row_dense] [grid-auto-columns:minmax(36px,1fr)] [grid-auto-rows:28px]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Wave 15 / Scene 048: MDN `transition-property` (mid-frame snapshots at t=0.0, 0.25, 0.5, 0.75,
/// 1.0 with ease-in-out and cubic-bezier(0.22,1,0.36,1), color/alpha, border-radius, box-shadow and
/// opacity, transform translate/rotate/scale, padding/gap, property-mask filtering, and arbitrary
/// `[transition-property:...]`, `[transition-duration:...]`, `[transition-timing-function:...]`).
fn scene_048_transition_property() -> FuzzScene {
    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-slate-100 p-3.5",
        FuzzNode::col(
            "w-full h-full justify-between",
            vec![
                // Header
                FuzzNode::row(
                    "w-full items-center justify-between px-0.5",
                    vec![
                        FuzzNode::text(
                            "MID-FRAME TRANSITION MATRIX",
                            "text-[11px] leading-4 font-bold tracking-widest text-slate-900",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-white border border-slate-300 px-2.5 py-0.5 shadow-xs",
                            FuzzNode::text(
                                "TRANSITION-PROPERTY / EASING",
                                "text-[10px] leading-4 font-semibold tracking-wider text-indigo-700",
                            ),
                        ),
                    ],
                ),
                // Row 1: Ease-In-Out 5-Frame Color+Alpha+Radius, Cubic-Bezier 5-Frame, Shadow+Opacity
                FuzzNode::row(
                    "w-full h-[146px] justify-between",
                    vec![
                        // Card 1: 5-frame t=0, 0.25, 0.5, 0.75, 1.0 with ease-in-out (bg+alpha, border, text, radius)
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "EASE-IN-OUT 0..1",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        (0.0_f32, "0.00"),
                                        (100.0_f32, "0.25"),
                                        (200.0_f32, "0.50"),
                                        (300.0_f32, "0.75"),
                                        (400.0_f32, "1.00"),
                                    ]
                                    .into_iter()
                                    .map(|(ms, lbl)| {
                                        FuzzNode::transition_box(
                                            "w-full h-[18px] transition-all duration-400 ease-in-out bg-sky-600/35 border-2 border-sky-700 rounded-xs px-2 items-center justify-between",
                                            "w-full h-[18px] transition-all duration-400 ease-in-out bg-amber-500 border-2 border-rose-600 rounded-xl px-2 items-center justify-between",
                                            ms,
                                            Some(FuzzNode::transition_text(
                                                lbl,
                                                "transition-colors duration-400 ease-in-out text-[8px] leading-3 font-bold text-slate-900",
                                                "transition-colors duration-400 ease-in-out text-[8px] leading-3 font-bold text-white",
                                                ms,
                                            )),
                                        )
                                    })
                                    .collect(),
                                ),
                            ],
                        ),
                        // Card 2: 5-frame ease-[cubic-bezier(0.22,1,0.36,1)] (width + radius + color)
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "CUBIC-BEZIER 0..1",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![0.0_f32, 100.0, 200.0, 300.0, 400.0]
                                        .into_iter()
                                        .map(|ms| {
                                            FuzzNode::box_with(
                                                "w-full h-[18px] rounded bg-slate-100 p-0.5 items-center",
                                                FuzzNode::transition_box(
                                                    "w-[28px] h-[14px] transition-all duration-400 ease-[cubic-bezier(0.22,1,0.36,1)] bg-indigo-600 rounded-none",
                                                    "w-[130px] h-[14px] transition-all duration-400 ease-[cubic-bezier(0.22,1,0.36,1)] bg-emerald-500 rounded-full",
                                                    ms,
                                                    None,
                                                ),
                                            )
                                        })
                                        .collect(),
                                ),
                            ],
                        ),
                        // Card 3: Box-Shadow + Opacity at t=0.0, 0.5, 1.0
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "SHADOW + OPACITY",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between px-1 py-1",
                                    vec![(0.0_f32, "T0"), (200.0_f32, "T50"), (400.0_f32, "T100")]
                                        .into_iter()
                                        .map(|(ms, lbl)| {
                                            FuzzNode::transition_box(
                                                "w-full h-[26px] transition-all duration-400 ease-in-out rounded-lg bg-white border border-slate-300 opacity-35 shadow-none items-center justify-center",
                                                "w-full h-[26px] transition-all duration-400 ease-in-out rounded-lg bg-sky-50 border border-sky-500 opacity-100 shadow-lg items-center justify-center",
                                                ms,
                                                Some(FuzzNode::text(
                                                    lbl,
                                                    "text-[8px] leading-3 font-bold text-slate-800",
                                                )),
                                            )
                                        })
                                        .collect(),
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Transform (translate/rotate/scale), Property-Mask Filter, Padding/Gap & Arbitrary
                FuzzNode::row(
                    "w-full h-[146px] justify-between",
                    vec![
                        // Card 4: Transform (translate + rotate + scale) with transition-transform
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "TRANSFORM 0 / 0.5 / 1",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between py-1 px-1",
                                    vec![(0.0_f32, "0%"), (200.0_f32, "50%"), (400.0_f32, "100%")]
                                        .into_iter()
                                        .map(|(ms, lbl)| {
                                            FuzzNode::transition_box(
                                                "w-[72px] h-[22px] transition-transform duration-400 ease-in-out translate-x-0 rotate-0 scale-90 rounded-md bg-sky-600 items-center justify-center",
                                                "w-[72px] h-[22px] transition-transform duration-400 ease-in-out translate-x-6 rotate-12 scale-110 rounded-md bg-amber-500 items-center justify-center",
                                                ms,
                                                Some(FuzzNode::text(
                                                    lbl,
                                                    "text-[8px] leading-3 font-bold text-white",
                                                )),
                                            )
                                        })
                                        .collect(),
                                ),
                            ],
                        ),
                        // Card 5: Property-Mask Filtering at t=0.5 (colors / opacity / transform / none)
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "MASK FILTER @ 50%",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::transition_box(
                                            "w-[100px] h-[22px] transition-colors duration-400 ease-linear bg-sky-600 border-2 border-sky-900 opacity-30 translate-x-0 rounded-none items-center justify-center",
                                            "w-[100px] h-[22px] transition-colors duration-400 ease-linear bg-amber-500 border-2 border-rose-600 opacity-100 translate-x-4 rounded-xl items-center justify-center",
                                            200.0,
                                            Some(FuzzNode::text("COLORS", "text-[8px] leading-3 font-bold text-white")),
                                        ),
                                        FuzzNode::transition_box(
                                            "w-[100px] h-[22px] transition-opacity duration-400 ease-linear bg-sky-600 border-2 border-sky-900 opacity-30 translate-x-0 rounded-none items-center justify-center",
                                            "w-[100px] h-[22px] transition-opacity duration-400 ease-linear bg-amber-500 border-2 border-rose-600 opacity-100 translate-x-4 rounded-xl items-center justify-center",
                                            200.0,
                                            Some(FuzzNode::text("OPACITY", "text-[8px] leading-3 font-bold text-white")),
                                        ),
                                        FuzzNode::transition_box(
                                            "w-[100px] h-[22px] transition-transform duration-400 ease-linear bg-sky-600 border-2 border-sky-900 opacity-30 translate-x-0 rounded-none items-center justify-center",
                                            "w-[100px] h-[22px] transition-transform duration-400 ease-linear bg-amber-500 border-2 border-rose-600 opacity-100 translate-x-4 rounded-xl items-center justify-center",
                                            200.0,
                                            Some(FuzzNode::text("XFORM", "text-[8px] leading-3 font-bold text-white")),
                                        ),
                                        FuzzNode::transition_box(
                                            "w-[100px] h-[22px] transition-none duration-400 ease-linear bg-sky-600 border-2 border-sky-900 opacity-30 translate-x-0 rounded-none items-center justify-center",
                                            "w-[100px] h-[22px] transition-none duration-400 ease-linear bg-amber-500 border-2 border-rose-600 opacity-100 translate-x-4 rounded-xl items-center justify-center",
                                            200.0,
                                            Some(FuzzNode::text("NONE", "text-[8px] leading-3 font-bold text-white")),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 6: Padding/Gap + Arbitrary [transition-property/duration/timing-function]
                        FuzzNode::col(
                            "w-[158px] h-full rounded-2xl bg-white border border-slate-200 p-2.5 justify-between shadow-xs",
                            vec![
                                FuzzNode::text(
                                    "PAD/GAP & [ARB] @ 50%",
                                    "text-[10px] leading-4 font-bold tracking-wider text-slate-500",
                                ),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::transition_row(
                                            "w-full h-[46px] [transition-property:padding,gap] [transition-duration:400ms] [transition-timing-function:cubic-bezier(0.22,1,0.36,1)] p-1 gap-1 bg-slate-800 rounded-none items-center",
                                            "w-full h-[46px] [transition-property:padding,gap] [transition-duration:400ms] [transition-timing-function:cubic-bezier(0.22,1,0.36,1)] p-3 gap-4 bg-emerald-600 rounded-2xl items-center",
                                            200.0,
                                            vec![
                                                FuzzNode::empty_box("w-[24px] h-[20px] rounded bg-white"),
                                                FuzzNode::empty_box("w-[24px] h-[20px] rounded bg-amber-300"),
                                            ],
                                        ),
                                        FuzzNode::transition_box(
                                            "w-full h-[46px] [transition-property:border-radius,color] [transition-duration:400ms] [transition-timing-function:linear] rounded-none p-1 bg-sky-600 items-center justify-center",
                                            "w-full h-[46px] [transition-property:border-radius,color] [transition-duration:400ms] [transition-timing-function:linear] rounded-2xl p-3 bg-rose-600 items-center justify-center",
                                            200.0,
                                            Some(FuzzNode::transition_text(
                                                "RAD+CLR",
                                                "[transition-property:color] [transition-duration:400ms] [transition-timing-function:linear] text-[10px] leading-4 font-bold text-slate-900",
                                                "[transition-property:color] [transition-duration:400ms] [transition-timing-function:linear] text-[10px] leading-4 font-bold text-amber-200",
                                                200.0,
                                            )),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "048-transition-property-motion-matrix",
        wave: 15,
        mdn_property: "transition-property",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/transition-property",
        title: "Mid-Frame Transition Matrix (Ease-In-Out, Cubic-Bezier, Color/Radius/Shadow/Opacity/Transform/Padding/Gap, Masks & Arbitrary)",
        tested_classes: "transition-all transition-colors transition-opacity transition-transform transition-none duration-400 ease-in-out ease-linear ease-[cubic-bezier(0.22,1,0.36,1)] [transition-property:padding,gap] [transition-property:border-radius,color] [transition-duration:400ms] [transition-timing-function:cubic-bezier(0.22,1,0.36,1)] [transition-timing-function:linear]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Wave 16 / Scene 049: MDN `color-mix()` and CSS Color 4 (`in oklab` / `srgb` / `hsl` / `oklch`
/// interpolation spaces, `bg-current/25` + `border-current/40` with inherited `text-*`, arbitrary
/// `oklch()` / `oklab()` / `hwb()` / `light-dark()` inside `scheme-light` vs `scheme-dark`, CSS
/// Color 5 alpha normalization when percentages sum below 100%, and arbitrary
/// `[background-color:color-mix(...)]` / `[border-color:color-mix(...)]`).
fn scene_049_color_mix() -> FuzzScene {
    const CARD: &str =
        "w-[158px] h-full rounded-2xl bg-white border border-zinc-200 p-2.5 justify-between shadow-xs";
    const TITLE: &str = "text-[10px] leading-4 font-bold tracking-wider text-zinc-500";
    const SWATCH_LABEL: &str = "text-[8px] leading-3 font-bold tracking-wider text-white";

    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-100 p-3.5",
        FuzzNode::col(
            "w-full h-full justify-between",
            vec![
                // Header
                FuzzNode::row(
                    "w-full items-center justify-between px-0.5",
                    vec![
                        FuzzNode::text(
                            "PIGMENT MIXING LAB",
                            "text-[11px] leading-4 font-bold tracking-widest text-zinc-900",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-white border border-zinc-300 px-2.5 py-0.5 shadow-xs",
                            FuzzNode::text(
                                "COLOR-MIX() / CSS COLOR 4",
                                "text-[10px] leading-4 font-semibold tracking-wider text-violet-700",
                            ),
                        ),
                    ],
                ),
                // Row 1: Interpolation spaces, currentColor tints, arbitrary color functions
                FuzzNode::row(
                    "w-full h-[146px] justify-between",
                    vec![
                        // Card 1: the same 60/40 sky/rose mix in four interpolation spaces
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("MIX SPACES 60/40", TITLE),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[22px] rounded-md px-2 items-center bg-[color-mix(in_oklab,#0ea5e9_60%,#f43f5e)]",
                                            FuzzNode::text("OKLAB", SWATCH_LABEL),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[22px] rounded-md px-2 items-center bg-[color-mix(in_srgb,#0ea5e9_60%,#f43f5e)]",
                                            FuzzNode::text("SRGB", SWATCH_LABEL),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[22px] rounded-md px-2 items-center bg-[color-mix(in_hsl,#0ea5e9_60%,#f43f5e)]",
                                            FuzzNode::text("HSL", SWATCH_LABEL),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[22px] rounded-md px-2 items-center bg-[color-mix(in_oklch,#0ea5e9_60%,#f43f5e)]",
                                            FuzzNode::text("OKLCH", SWATCH_LABEL),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: bg-current/25 + border-current/40 resolved from own and inherited text-*
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("CURRENTCOLOR TINTS", TITLE),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[30px] rounded-lg text-emerald-600 bg-current/25 border-2 border-current/40 items-center justify-center",
                                            FuzzNode::text("SYNCED", "text-[10px] leading-4 font-bold"),
                                        ),
                                        FuzzNode::col(
                                            "w-full text-indigo-600",
                                            vec![FuzzNode::box_with(
                                                "w-full h-[30px] rounded-lg bg-current/25 border-2 border-current/40 items-center justify-center",
                                                FuzzNode::text("INHERITED", "text-[10px] leading-4 font-bold"),
                                            )],
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[30px] rounded-lg text-rose-600 bg-current/10 border border-current/40 items-center justify-center",
                                            FuzzNode::text("ALERT", "text-[10px] leading-4 font-bold"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: arbitrary oklch() / oklab() / hwb() and a default 50/50 oklch mix
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("ARBITRARY SPACES", TITLE),
                                FuzzNode::grid(
                                    "w-full h-[102px] grid-cols-2 grid-rows-2 gap-1.5",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-full rounded-lg p-1.5 items-end bg-[oklch(0.68_0.16_45)]",
                                            FuzzNode::text("OKLCH", SWATCH_LABEL),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-full rounded-lg p-1.5 items-end bg-[oklab(0.62_-0.08_0.11)]",
                                            FuzzNode::text("OKLAB", SWATCH_LABEL),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-full rounded-lg p-1.5 items-end bg-[hwb(205_12%_18%)]",
                                            FuzzNode::text("HWB", SWATCH_LABEL),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-full rounded-lg p-1.5 items-end bg-[color-mix(in_oklch,#7c3aed,#facc15)]",
                                            FuzzNode::text("50/50", SWATCH_LABEL),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: light-dark(), alpha normalization, arbitrary color-mix properties
                FuzzNode::row(
                    "w-full h-[146px] justify-between",
                    vec![
                        // Card 4: light-dark() resolved against the inherited color-scheme
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("LIGHT-DARK()", TITLE),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full rounded-lg bg-zinc-200 p-1 scheme-light",
                                            FuzzNode::box_with(
                                                "w-full h-[40px] rounded-md bg-[light-dark(#f4f4f5,#18181b)] border border-[light-dark(#a1a1aa,#52525b)] items-center justify-center",
                                                FuzzNode::text(
                                                    "SCHEME LIGHT",
                                                    "text-[10px] leading-4 font-bold text-[light-dark(#18181b,#f4f4f5)]",
                                                ),
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full rounded-lg bg-zinc-700 p-1 scheme-dark",
                                            FuzzNode::box_with(
                                                "w-full h-[40px] rounded-md bg-[light-dark(#f4f4f5,#18181b)] border border-[light-dark(#a1a1aa,#52525b)] items-center justify-center",
                                                FuzzNode::text(
                                                    "SCHEME DARK",
                                                    "text-[10px] leading-4 font-bold text-[light-dark(#18181b,#f4f4f5)]",
                                                ),
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 5: CSS Color 5 alpha normalization (sum < 100% becomes an alpha multiplier)
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("ALPHA NORMALIZE", TITLE),
                                FuzzNode::col(
                                    "w-full h-[102px] rounded-lg p-1.5 justify-between bg-[linear-gradient(90deg,#18181b_50%,#ffffff_50%)] border border-zinc-300",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[26px] rounded-md px-2 items-center bg-[color-mix(in_srgb,#4f46e5_30%,#f59e0b_30%)]",
                                            FuzzNode::text("30+30", SWATCH_LABEL),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[26px] rounded-md px-2 items-center bg-[color-mix(in_oklab,#10b981_40%,transparent)]",
                                            FuzzNode::text("40+T", SWATCH_LABEL),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[26px] rounded-md px-2 items-center bg-[color-mix(in_srgb,#ef4444_25%,#3b82f6_25%)]",
                                            FuzzNode::text("25+25", SWATCH_LABEL),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 6: arbitrary [background-color:color-mix(...)] / [border-color:color-mix(...)]
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("ARBITRARY PROPS", TITLE),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::box_with(
                                            "w-full h-[46px] rounded-lg items-center justify-center [background-color:color-mix(in_oklab,#f97316_70%,white)]",
                                            FuzzNode::text(
                                                "BG MIX 70%",
                                                "text-[10px] leading-4 font-bold text-orange-950",
                                            ),
                                        ),
                                        FuzzNode::box_with(
                                            "w-full h-[46px] rounded-lg bg-white border-4 items-center justify-center [border-color:color-mix(in_srgb,#0f172a_35%,#38bdf8)]",
                                            FuzzNode::text(
                                                "BORDER MIX",
                                                "text-[10px] leading-4 font-bold text-sky-900",
                                            ),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "049-color-mix-pigment-lab",
        wave: 16,
        mdn_property: "color-mix()",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Values/color_value/color-mix",
        title: "Pigment Mixing Lab (OKLab/sRGB/HSL/OKLCH Spaces, currentColor Tints, oklch/oklab/hwb, light-dark, Alpha Normalization & Arbitrary)",
        tested_classes: "bg-[color-mix(in_oklab,...)] bg-[color-mix(in_srgb,...)] bg-[color-mix(in_hsl,...)] bg-[color-mix(in_oklch,...)] bg-current/25 bg-current/10 border-current/40 bg-[oklch(0.68_0.16_45)] bg-[oklab(0.62_-0.08_0.11)] bg-[hwb(205_12%_18%)] bg-[light-dark(#f4f4f5,#18181b)] border-[light-dark(...)] text-[light-dark(...)] scheme-light scheme-dark [background-color:color-mix(...)] [border-color:color-mix(...)]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Wave 16 / Scene 050: MDN `vertical-align` on inline-level boxes (`align-baseline` / `top` /
/// `middle` / `bottom` / `text-top` / `text-bottom` / `sub` / `super` / `align-[6px]`), plus
/// `text-indent` (`indent-4`, `-indent-3`, `indent-[18px]`), `::first-letter` drop caps,
/// `::first-line`, and arbitrary `[vertical-align:middle]` / `[text-indent:14px]`.
fn scene_050_vertical_align() -> FuzzScene {
    const CARD: &str =
        "w-[158px] h-full rounded-2xl bg-white border border-stone-200 p-2.5 justify-between shadow-xs";
    const TITLE: &str = "text-[10px] leading-4 font-bold tracking-wider text-stone-500";

    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-stone-100 p-3.5",
        FuzzNode::col(
            "w-full h-full justify-between",
            vec![
                // Header
                FuzzNode::row(
                    "w-full items-center justify-between px-0.5",
                    vec![
                        FuzzNode::text(
                            "TYPESETTER'S INLINE PROOF",
                            "text-[11px] leading-4 font-bold tracking-widest text-stone-900",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-white border border-stone-300 px-2.5 py-0.5 shadow-xs",
                            FuzzNode::text(
                                "VERTICAL-ALIGN / TEXT-INDENT",
                                "text-[10px] leading-4 font-semibold tracking-wider text-rose-700",
                            ),
                        ),
                    ],
                ),
                // Row 1: Line-box keywords, sub/super/length, icon + label alignment
                FuzzNode::row(
                    "w-full h-[146px] justify-between",
                    vec![
                        // Card 1: baseline / top / middle / bottom and text-top / text-bottom
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("LINE-BOX KEYWORDS", TITLE),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::row(
                                            "block w-full h-[46px] rounded-md bg-stone-100 px-1.5 text-sm leading-[46px] text-stone-800",
                                            vec![
                                                FuzzNode::text("Ag", "inline text-sm text-stone-800"),
                                                FuzzNode::empty_box("inline-block w-3 h-5 ml-1 rounded-sm bg-sky-500 align-baseline"),
                                                FuzzNode::empty_box("inline-block w-3 h-3 ml-1 rounded-sm bg-emerald-500 align-top"),
                                                FuzzNode::empty_box("inline-block w-3 h-3 ml-1 rounded-sm bg-amber-500 align-middle"),
                                                FuzzNode::empty_box("inline-block w-3 h-3 ml-1 rounded-sm bg-rose-500 align-bottom"),
                                            ],
                                        ),
                                        FuzzNode::row(
                                            "block w-full h-[46px] rounded-md bg-stone-100 px-1.5 text-sm leading-[46px] text-stone-800",
                                            vec![
                                                FuzzNode::text("Hx", "inline text-sm text-stone-800"),
                                                FuzzNode::empty_box("inline-block w-3 h-3 ml-1 rounded-sm bg-violet-500 align-text-top"),
                                                FuzzNode::empty_box("inline-block w-3 h-3 ml-1 rounded-sm bg-cyan-500 align-text-bottom"),
                                                FuzzNode::empty_box("inline-block w-3 h-2 ml-1 rounded-sm bg-stone-400 align-baseline"),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: sub / super scripts and a raised align-[6px] chip
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("SUB / SUPER / LENGTH", TITLE),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::row(
                                            "block w-full h-[46px] rounded-md bg-stone-100 px-1.5 text-base leading-[46px] text-stone-800",
                                            vec![
                                                FuzzNode::text("H", "inline text-base text-stone-800"),
                                                FuzzNode::text("2", "inline text-[10px] font-bold text-sky-700 align-sub"),
                                                FuzzNode::text("O + x", "inline text-base text-stone-800"),
                                                FuzzNode::text("2", "inline text-[10px] font-bold text-rose-700 align-super"),
                                            ],
                                        ),
                                        FuzzNode::row(
                                            "block w-full h-[46px] rounded-md bg-stone-100 px-1.5 text-xs leading-[46px] text-stone-800",
                                            vec![
                                                FuzzNode::text("BASE", "inline text-xs font-bold text-stone-800"),
                                                FuzzNode::box_with(
                                                    "inline-flex h-4 px-1 ml-1 rounded bg-indigo-600 items-center align-[6px]",
                                                    FuzzNode::text("+6PX", "text-[8px] leading-3 font-bold text-white"),
                                                ),
                                                FuzzNode::box_with(
                                                    "inline-flex h-4 px-1 ml-1 rounded bg-stone-500 items-center align-baseline",
                                                    FuzzNode::text("0PX", "text-[8px] leading-3 font-bold text-white"),
                                                ),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: icon + label middle alignment in an inline line box
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("ICON + LABEL", TITLE),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::row(
                                            "block w-full h-[30px] rounded-md bg-stone-100 px-1.5 text-xs leading-[30px] text-stone-800",
                                            vec![
                                                FuzzNode::empty_box("inline-block w-4 h-4 mr-1.5 rounded bg-sky-600 align-middle"),
                                                FuzzNode::text("Inbox 24", "inline text-xs font-semibold text-stone-800"),
                                            ],
                                        ),
                                        FuzzNode::row(
                                            "block w-full h-[30px] rounded-md bg-stone-100 px-1.5 text-xs leading-[30px] text-stone-800",
                                            vec![
                                                FuzzNode::empty_box("inline-block w-4 h-4 mr-1.5 rounded-full bg-emerald-600 align-text-bottom"),
                                                FuzzNode::text("Sent 128", "inline text-xs font-semibold text-stone-800"),
                                            ],
                                        ),
                                        FuzzNode::row(
                                            "block w-full h-[30px] rounded-md bg-stone-100 px-1.5 text-xs leading-[30px] text-stone-800",
                                            vec![
                                                FuzzNode::empty_box("inline-block w-4 h-4 mr-1.5 rounded bg-amber-500 align-baseline"),
                                                FuzzNode::text("Drafts 3", "inline text-xs font-semibold text-stone-800"),
                                            ],
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: text-indent, drop cap, arbitrary vertical-align / text-indent
                FuzzNode::row(
                    "w-full h-[146px] justify-between",
                    vec![
                        // Card 4: indent-4, hanging -indent-3 with pl-3, indent-[18px]
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("TEXT-INDENT", TITLE),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::text(
                                            "Lede lines step in before they wrap.",
                                            "w-full text-[10px] leading-[14px] text-stone-700 indent-4",
                                        ),
                                        FuzzNode::text(
                                            "Hanging notes pull the first line out.",
                                            "w-full text-[10px] leading-[14px] text-stone-700 pl-3 -indent-3",
                                        ),
                                        FuzzNode::text(
                                            "Wide indents mark a fresh section.",
                                            "w-full text-[10px] leading-[14px] text-stone-700 indent-[18px]",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                        // Card 5: ::first-letter drop cap + ::first-line small caps tracking
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("DROP CAP", TITLE),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-start",
                                    vec![FuzzNode::text(
                                        "Quiet type reads best when the first letter leads the eye down the page.",
                                        "w-full text-[10px] leading-[14px] text-stone-700 first-letter:text-3xl first-letter:font-bold first-letter:float-left first-letter:mr-2 first-letter:text-rose-700 first-line:uppercase first-line:tracking-wider",
                                    )],
                                ),
                            ],
                        ),
                        // Card 6: arbitrary [vertical-align:middle] and [text-indent:14px]
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("ARBITRARY", TITLE),
                                FuzzNode::col(
                                    "w-full h-[102px] justify-between",
                                    vec![
                                        FuzzNode::row(
                                            "block w-full h-[34px] rounded-md bg-stone-100 px-1.5 text-xs leading-[34px] text-stone-800",
                                            vec![
                                                FuzzNode::empty_box("inline-block w-5 h-5 mr-1.5 rounded-full bg-amber-500 [vertical-align:middle]"),
                                                FuzzNode::text("Queued 3", "inline text-xs font-semibold text-stone-800"),
                                            ],
                                        ),
                                        FuzzNode::text(
                                            "Arbitrary indents nudge the opening words.",
                                            "w-full text-[10px] leading-[14px] text-stone-700 [text-indent:14px]",
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "050-vertical-align-inline-proof",
        wave: 16,
        mdn_property: "vertical-align",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/vertical-align",
        title: "Typesetter's Inline Proof (Baseline/Top/Middle/Bottom/Text-Top/Text-Bottom/Sub/Super/Length, Text-Indent, Drop Cap & Arbitrary)",
        tested_classes: "align-baseline align-top align-middle align-bottom align-text-top align-text-bottom align-sub align-super align-[6px] indent-4 -indent-3 indent-[18px] first-letter:text-3xl first-letter:font-bold first-letter:float-left first-letter:mr-2 first-line:uppercase first-line:tracking-wider [vertical-align:middle] [text-indent:14px]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}

/// Wave 16 / Scene 051: MDN `scroll-snap-type` (horizontal and vertical galleries with `snap-x` /
/// `snap-y`, `snap-mandatory` / `snap-proximity`, `snap-start` / `snap-center` / `snap-end`,
/// `snap-always`, `scroll-p-*` / `scroll-px-*` / `scroll-ps-*`, `scroll-m-*` / `scroll-ml-*`,
/// `overscroll-*`, initial snapped scroll offsets, and arbitrary scroll-snap properties).
fn scene_051_scroll_snap_type() -> FuzzScene {
    const CARD: &str =
        "w-[158px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between";
    const TITLE: &str = "text-[10px] leading-4 font-bold tracking-wider text-zinc-400";
    const LABEL: &str = "text-[10px] leading-4 font-bold text-white";

    let tile = |classes: &'static str, label: &'static str| {
        FuzzNode::box_with(classes, FuzzNode::text(label, LABEL))
    };

    let root = FuzzNode::box_with(
        "w-[520px] h-[360px] bg-zinc-950 p-3.5",
        FuzzNode::col(
            "w-full h-full justify-between",
            vec![
                // Header
                FuzzNode::row(
                    "w-full items-center justify-between px-0.5",
                    vec![
                        FuzzNode::text(
                            "MEDIA SHELF SNAP RAILS",
                            "text-[11px] leading-4 font-bold tracking-widest text-zinc-100",
                        ),
                        FuzzNode::box_with(
                            "rounded-full bg-zinc-900 border border-zinc-700 px-2.5 py-0.5",
                            FuzzNode::text(
                                "SCROLL-SNAP / PADDING / MARGIN",
                                "text-[10px] leading-4 font-semibold tracking-wider text-sky-300",
                            ),
                        ),
                    ],
                ),
                // Row 1: X mandatory start, X proximity center, Y mandatory end
                FuzzNode::row(
                    "w-full h-[146px] justify-between",
                    vec![
                        // Card 1: snap-x snap-mandatory + scroll-px-5, snap-start tiles after a lead-in
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("X MANDATORY START", TITLE),
                                FuzzNode::row(
                                    "w-full h-[96px] gap-1.5 p-1.5 rounded-xl bg-zinc-950 overflow-x-auto overscroll-contain snap-x snap-mandatory scroll-px-5",
                                    vec![
                                        FuzzNode::empty_box("shrink-0 w-[28px] h-full rounded-lg bg-zinc-800"),
                                        tile("shrink-0 w-[76px] h-full rounded-lg bg-sky-600 p-1.5 items-end snap-start", "01"),
                                        tile("shrink-0 w-[76px] h-full rounded-lg bg-indigo-600 p-1.5 items-end snap-start", "02"),
                                        tile("shrink-0 w-[76px] h-full rounded-lg bg-violet-600 p-1.5 items-end snap-start", "03"),
                                    ],
                                ),
                            ],
                        ),
                        // Card 2: snap-x snap-proximity with snap-center tiles
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("X PROXIMITY CENTER", TITLE),
                                FuzzNode::row(
                                    "w-full h-[96px] gap-1.5 p-1.5 rounded-xl bg-zinc-950 overflow-x-auto snap-x snap-proximity",
                                    vec![
                                        FuzzNode::empty_box("shrink-0 w-[36px] h-full rounded-lg bg-zinc-800"),
                                        tile("shrink-0 w-[76px] h-full rounded-lg bg-emerald-600 p-1.5 items-end snap-center", "A1"),
                                        tile("shrink-0 w-[76px] h-full rounded-lg bg-teal-600 p-1.5 items-end snap-center", "A2"),
                                        tile("shrink-0 w-[76px] h-full rounded-lg bg-cyan-600 p-1.5 items-end snap-center", "A3"),
                                    ],
                                ),
                            ],
                        ),
                        // Card 3: snap-y snap-mandatory + scroll-p-4 with snap-end snap-always rows
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("Y MANDATORY END", TITLE),
                                FuzzNode::col(
                                    "w-full h-[96px] gap-1.5 p-1.5 rounded-xl bg-zinc-950 overflow-y-auto snap-y snap-mandatory scroll-p-4",
                                    vec![
                                        FuzzNode::empty_box("shrink-0 w-full h-[70px] rounded-lg bg-zinc-800"),
                                        tile("shrink-0 w-full h-[34px] rounded-lg bg-amber-600 px-2 items-center snap-end snap-always", "ROW A"),
                                        tile("shrink-0 w-full h-[34px] rounded-lg bg-orange-600 px-2 items-center snap-end snap-always", "ROW B"),
                                        tile("shrink-0 w-full h-[34px] rounded-lg bg-red-600 px-2 items-center snap-end snap-always", "ROW C"),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
                // Row 2: Y proximity + scroll-m, logical scroll-ps + scroll-ml, arbitrary properties
                FuzzNode::row(
                    "w-full h-[146px] justify-between",
                    vec![
                        // Card 4: snap-y snap-proximity with snap-start scroll-m-2 rows
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("Y PROXIMITY + M-2", TITLE),
                                FuzzNode::col(
                                    "w-full h-[96px] gap-1.5 p-1.5 rounded-xl bg-zinc-950 overflow-y-auto snap-y snap-proximity",
                                    vec![
                                        FuzzNode::empty_box("shrink-0 w-full h-[26px] rounded-lg bg-zinc-800"),
                                        tile("shrink-0 w-full h-[30px] rounded-lg bg-fuchsia-600 px-2 items-center snap-start scroll-m-2", "TRACK 1"),
                                        tile("shrink-0 w-full h-[30px] rounded-lg bg-pink-600 px-2 items-center snap-start scroll-m-2", "TRACK 2"),
                                        tile("shrink-0 w-full h-[30px] rounded-lg bg-rose-600 px-2 items-center snap-start scroll-m-2", "TRACK 3"),
                                        tile("shrink-0 w-full h-[30px] rounded-lg bg-red-700 px-2 items-center snap-start scroll-m-2", "TRACK 4"),
                                    ],
                                ),
                            ],
                        ),
                        // Card 5: logical scroll-ps-4 + scroll-ml-3 with overscroll-none
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("LOGICAL PS + ML", TITLE),
                                FuzzNode::row(
                                    "w-full h-[96px] gap-1.5 p-1.5 rounded-xl bg-zinc-950 overflow-x-auto overscroll-none snap-x snap-mandatory scroll-ps-4",
                                    vec![
                                        FuzzNode::empty_box("shrink-0 w-[30px] h-full rounded-lg bg-zinc-800"),
                                        tile("shrink-0 w-[76px] h-full rounded-lg bg-lime-600 p-1.5 items-end snap-start scroll-ml-3", "B1"),
                                        tile("shrink-0 w-[76px] h-full rounded-lg bg-green-600 p-1.5 items-end snap-start scroll-ml-3", "B2"),
                                        tile("shrink-0 w-[76px] h-full rounded-lg bg-emerald-700 p-1.5 items-end snap-start scroll-ml-3", "B3"),
                                    ],
                                ),
                            ],
                        ),
                        // Card 6: arbitrary [scroll-snap-type] / [scroll-padding-inline] / [scroll-margin-inline] / [scroll-snap-align]
                        FuzzNode::col(
                            CARD,
                            vec![
                                FuzzNode::text("ARBITRARY [SNAP]", TITLE),
                                FuzzNode::row(
                                    "w-full h-[96px] gap-1.5 p-1.5 rounded-xl bg-zinc-950 overflow-x-auto [scroll-snap-type:x_mandatory] [scroll-padding-inline:16px]",
                                    vec![
                                        FuzzNode::empty_box("shrink-0 w-[44px] h-full rounded-lg bg-zinc-800"),
                                        tile("shrink-0 w-[76px] h-full rounded-lg bg-blue-600 p-1.5 items-end [scroll-snap-align:center] [scroll-margin-inline:8px]", "C1"),
                                        tile("shrink-0 w-[76px] h-full rounded-lg bg-sky-700 p-1.5 items-end [scroll-snap-align:center] [scroll-margin-inline:8px]", "C2"),
                                        tile("shrink-0 w-[76px] h-full rounded-lg bg-indigo-700 p-1.5 items-end [scroll-snap-align:center] [scroll-margin-inline:8px]", "C3"),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    );

    FuzzScene {
        id: "051-scroll-snap-type-media-rails",
        wave: 16,
        mdn_property: "scroll-snap-type",
        mdn_url: "https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/scroll-snap-type",
        title: "Media Shelf Snap Rails (X/Y Mandatory vs Proximity, Start/Center/End, Snap-Always, Scroll Padding/Margin, Overscroll & Arbitrary)",
        tested_classes: "snap-x snap-y snap-mandatory snap-proximity snap-start snap-center snap-end snap-always scroll-p-4 scroll-px-5 scroll-ps-4 scroll-m-2 scroll-ml-3 overscroll-contain overscroll-none overflow-x-auto overflow-y-auto [scroll-snap-type:x_mandatory] [scroll-padding-inline:16px] [scroll-margin-inline:8px] [scroll-snap-align:center]",
        width: FUZZ_WIDTH,
        height: FUZZ_HEIGHT,
        is_dark: false,
        root,
    }
}
