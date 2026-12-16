//! Shared [`ParityNode`] AST, [`ParityFixture`] wrapper, Iced rendering, and deterministic test pattern.

//! 19 Tailwind CSS v4 documentation parity fixtures (Pages 1-19).
//!
//! Each fixture is expressed once via [`ParityNode`] using canonical Tailwind CSS v4 utility
//! classes and renders identically into BOTH:
//! - an Iced widget tree (`iced_tiny_skia::Renderer` and headless `iced_wgpu::Renderer`)
//! - an HTML document styled by real compiled Tailwind CSS v4 (`tailwindcss@4.x`)

use std::sync::OnceLock;

use iced::widget::{
    button, checkbox, container, image as iced_image, radio, slider, text, text_input, Space,
};
use iced::{Element, Font, Theme};
use iss::{
    box_tw, box_tw_state, button_tw, col_tw, col_tw_state, columns_tw, dark_scope, dir_ltr,
    dir_rtl, flex_tw, flow_tw, grid_tw, grid_tw_state, image_tw, inline_box_tw, interpolate_styles,
    light_scope, list_item_tw, list_tw, row_tw, row_tw_state, stack_tw, svg_tw, table_caption_tw,
    table_cell_tw, table_header_cell_tw, table_row_tw, table_tw, table_with_caption_tw, text_tw,
    theme_provider, IssColor, IssContext, IssContrast, IssDirection, IssNodeState, IssTheme,
    IssThemeMode, IssViewport, SvgScene, TwExt,
};

pub type ParityElement = Element<'static, (), Theme, iced_tiny_skia::Renderer>;
pub type ParityWgpuElement = Element<'static, (), Theme, iss::__testing::WgpuRenderer>;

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
    /// HiDPI (`320x200`) Kibby & WSS neutral/cerulean/amber architectural specimen image (zero green/purple).
    StudioImage {
        classes: &'static str,
    },
    /// Warm studio calibration card (`144x96`, 3:2) used by the MDN CSS parity fuzzer.
    FuzzStudioImage {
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
    /// Real Tailwind v4 scoped dark/light subtree (`.dark`/`data-theme="dark"` + nested light islands).
    ScopedTheme {
        mode: IssThemeMode,
        is_dark: Option<bool>,
        child: Box<ParityNode>,
    },
    /// Scoped Tailwind CSS v4 `@theme` design-token provider (`theme_provider(theme, child)`).
    ThemeTokens {
        theme: std::sync::Arc<IssTheme>,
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
    /// Deterministic mid-frame CSS transition flex row (`gap`/`padding`/surface transitions).
    TransitionRow {
        from_classes: &'static str,
        to_classes: &'static str,
        elapsed_ms: f32,
        children: Vec<ParityNode>,
    },
    /// Deterministic mid-frame CSS transition text node (`color`/typography transitions).
    TransitionText {
        content: &'static str,
        from_classes: &'static str,
        to_classes: &'static str,
        elapsed_ms: f32,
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
    /// Native `iced::widget::radio(...).tw(...)` ergonomics node.
    NativeRadio {
        label: &'static str,
        selected: bool,
        classes: &'static str,
    },
    /// Native `iced::widget::slider(...).tw(...)` ergonomics node.
    NativeSlider {
        value: u32,
        min: u32,
        max: u32,
        classes: &'static str,
    },
    /// Native `iced::widget::text_input(...).on_input(...).tw(...)` ergonomics node.
    NativeTextInput {
        placeholder: &'static str,
        value: &'static str,
        classes: &'static str,
    },
    /// Scopes writing direction (`dir="rtl"` / `dir="ltr"`) for its subtree.
    DirScope {
        dir: IssDirection,
        child: Box<ParityNode>,
    },
    /// Scopes viewport orientation & media preferences (`motion-reduce`, `contrast-more`, etc.).
    MediaScope {
        width: f32,
        height: f32,
        reduced_motion: bool,
        contrast: IssContrast,
        forced_colors: bool,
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

    pub fn studio_image(classes: &'static str) -> Self {
        Self::StudioImage { classes }
    }

    pub fn fuzz_studio_image(classes: &'static str) -> Self {
        Self::FuzzStudioImage { classes }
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

    pub fn transition_row(
        from_classes: &'static str,
        to_classes: &'static str,
        elapsed_ms: f32,
        children: Vec<ParityNode>,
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

    pub fn dir_scope(dir: IssDirection, child: ParityNode) -> Self {
        Self::DirScope {
            dir,
            child: Box::new(child),
        }
    }

    pub fn media_scope(
        width: f32,
        height: f32,
        reduced_motion: bool,
        contrast: IssContrast,
        forced_colors: bool,
        child: ParityNode,
    ) -> Self {
        Self::MediaScope {
            width,
            height,
            reduced_motion,
            contrast,
            forced_colors,
            child: Box::new(child),
        }
    }

    /// Converts this fixture node into an Iced widget tree at default `480px` light context.
    pub fn to_iced(&self) -> ParityElement {
        self.to_iced_vp(&IssViewport::new(VIEWPORT_WIDTH as f32))
    }

    /// Converts this fixture node into an Iced widget tree resolving breakpoints & `dark:`.
    pub fn to_iced_with(&self, viewport_width: f32, is_dark: bool) -> ParityElement {
        self.to_iced_vp(&IssViewport::with_theme(viewport_width, is_dark))
    }

    /// Converts this fixture node into a `tiny-skia` Iced widget tree using a full [`IssViewport`].
    pub fn to_iced_vp(&self, vp: &IssViewport) -> ParityElement {
        self.to_iced_vp_renderer::<iced_tiny_skia::Renderer>(vp)
    }

    /// Converts this fixture node into a `wgpu` Iced widget tree resolving breakpoints & `dark:`.
    pub fn to_iced_wgpu_with(&self, viewport_width: f32, is_dark: bool) -> ParityWgpuElement {
        self.to_iced_vp_renderer::<iss::__testing::WgpuRenderer>(&IssViewport::with_theme(
            viewport_width,
            is_dark,
        ))
    }

    /// Converts this fixture node into an Iced widget tree for any renderer `R` (`iced_tiny_skia` or `iced_wgpu`).
    pub fn to_iced_vp_renderer<R>(&self, vp: &IssViewport) -> Element<'static, (), Theme, R>
    where
        R: iced::advanced::text::Renderer<Font = Font>
            + iced::advanced::image::Renderer<Handle = iced_image::Handle>
            + iced::advanced::svg::Renderer
            + 'static,
    {
        let use_media_vp = vp.height > 0.0
            || vp.theme_mode != IssThemeMode::System
            || vp.direction.is_rtl()
            || vp.reduced_motion
            || vp.contrast != IssContrast::NoPreference
            || vp.forced_colors
            || vp.is_print
            || vp.is_noscript;
        let resolve = |classes: &str| {
            let parsed = iss_core::parse_classes(classes).expect("valid fixture classes");
            if use_media_vp {
                parsed.resolve_viewport(&vp.to_resolve_ctx())
            } else {
                parsed.resolve(vp.width, vp.is_dark)
            }
        };
        match self {
            Self::Box { classes, child } => {
                let style = resolve(classes);
                let is_empty = child.is_none();
                let inner: Element<'static, (), Theme, R> = match child {
                    Some(c) => c.to_iced_vp_renderer(vp),
                    None => Space::new().into(),
                };
                if is_empty && style.has_selector_features() {
                    box_tw_state(inner, style, IssNodeState::new().empty())
                } else {
                    box_tw(inner, style)
                }
            }
            Self::Row { classes, children } => {
                let style = resolve(classes);
                let elems: Vec<Element<'static, (), Theme, R>> = children
                    .iter()
                    .map(|c| c.to_iced_vp_renderer(vp))
                    .collect();
                row_tw(elems, style)
            }
            Self::Col { classes, children } => {
                let style = resolve(classes);
                let elems: Vec<Element<'static, (), Theme, R>> = children
                    .iter()
                    .map(|c| c.to_iced_vp_renderer(vp))
                    .collect();
                col_tw(elems, style)
            }
            Self::Flex { classes, children } => {
                let style = resolve(classes);
                let elems: Vec<Element<'static, (), Theme, R>> = children
                    .iter()
                    .map(|c| c.to_iced_vp_renderer(vp))
                    .collect();
                flex_tw(elems, style)
            }
            Self::Grid { classes, children } => {
                let style = resolve(classes);
                let elems: Vec<Element<'static, (), Theme, R>> = children
                    .iter()
                    .map(|c| c.to_iced_vp_renderer(vp))
                    .collect();
                grid_tw(elems, style)
            }
            Self::Columns { classes, children } => {
                let style = resolve(classes);
                let elems: Vec<Element<'static, (), Theme, R>> = children
                    .iter()
                    .map(|c| c.to_iced_vp_renderer(vp))
                    .collect();
                columns_tw(elems, style)
            }
            Self::InlineBox { content, classes } => {
                let style = resolve(classes);
                inline_box_tw(content, style)
            }
            Self::Stack { classes, children } => {
                let style = resolve(classes);
                let elems: Vec<Element<'static, (), Theme, R>> = children
                    .iter()
                    .map(|c| c.to_iced_vp_renderer(vp))
                    .collect();
                stack_tw(elems, style)
            }
            Self::Flow { classes, children } => {
                let style = resolve(classes);
                let elems: Vec<Element<'static, (), Theme, R>> = children
                    .iter()
                    .map(|c| c.to_iced_vp_renderer(vp))
                    .collect();
                flow_tw(elems, style)
            }
            Self::TestImage { classes } => {
                let style = resolve(classes);
                image_tw(test_pattern_handle(), style)
            }
            Self::StudioImage { classes } => {
                let style = resolve(classes);
                image_tw(studio_specimen_handle(), style)
            }
            Self::FuzzStudioImage { classes } => {
                let style = resolve(classes);
                image_tw(studio_pattern_handle(), style)
            }
            Self::Text { content, classes } => {
                let style = resolve(classes);
                text_tw(*content, style).into()
            }
            Self::Button { classes, child } => {
                let style = resolve(classes);
                button_tw(child.to_iced_vp_renderer(vp), style)
                    .on_press(())
                    .into()
            }
            Self::List { classes, children } => {
                let style = resolve(classes);
                let elems: Vec<Element<'static, (), Theme, R>> = children
                    .iter()
                    .map(|c| c.to_iced_vp_renderer(vp))
                    .collect();
                list_tw(elems, style)
            }
            Self::ListItem { content, classes } => {
                let style = resolve(classes);
                list_item_tw(*content, style)
            }
            Self::ThemeScope { is_dark: d, child } => {
                let mut sub = vp.clone();
                sub.is_dark = *d;
                child.to_iced_vp_renderer(&sub)
            }
            Self::ScopedTheme {
                mode,
                is_dark: scope_dark,
                child,
            } => {
                let mut sub = vp.clone();
                sub.theme_mode = *mode;
                let inner = child.to_iced_vp_renderer(&sub);
                match scope_dark {
                    Some(true) => dark_scope(inner),
                    Some(false) => light_scope(inner),
                    None => inner,
                }
            }
            Self::Table {
                classes,
                caption,
                rows,
            } => {
                let style = resolve(classes);
                let iced_rows = rows.iter().map(|r| {
                    let rstyle = resolve(r.classes);
                    let cells = r.cells.iter().map(|c| {
                        let cstyle = resolve(c.classes);
                        let elem = c.child.to_iced_vp_renderer(vp);
                        if c.is_header {
                            table_header_cell_tw(elem, cstyle)
                        } else {
                            table_cell_tw(elem, cstyle)
                        }
                    });
                    table_row_tw(cells, rstyle)
                });
                if let Some((cap_cls, cap_node)) = caption {
                    let cap_style = resolve(cap_cls);
                    let cap = table_caption_tw(cap_node.to_iced_vp_renderer(vp), cap_style);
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
                let ctx = IssContext::from_viewport(vp.clone()).with_animation_time(*time_secs);
                let style = ctx.resolve(*classes);
                let inner: Element<'static, (), Theme, R> = match child {
                    Some(c) => c.to_iced_vp_renderer(vp),
                    None => Space::new().into(),
                };
                box_tw(inner, style)
            }
            Self::TransitionBox {
                from_classes,
                to_classes,
                elapsed_ms,
                child,
            } => {
                let from_s = resolve(from_classes);
                let to_s = resolve(to_classes);
                let style = interpolate_styles(from_s, to_s, *elapsed_ms);
                let inner: Element<'static, (), Theme, R> = match child {
                    Some(c) => c.to_iced_vp_renderer(vp),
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
                let from_s = resolve(from_classes);
                let to_s = resolve(to_classes);
                let style = interpolate_styles(from_s, to_s, *elapsed_ms);
                let elems: Vec<Element<'static, (), Theme, R>> = children
                    .iter()
                    .map(|c| c.to_iced_vp_renderer(vp))
                    .collect();
                row_tw(elems, style)
            }
            Self::TransitionText {
                content,
                from_classes,
                to_classes,
                elapsed_ms,
            } => {
                let from_s = resolve(from_classes);
                let to_s = resolve(to_classes);
                let style = interpolate_styles(from_s, to_s, *elapsed_ms);
                text_tw(*content, style).into()
            }
            Self::Svg { scene, classes } => {
                let style = resolve(classes);
                svg_tw(scene.clone(), style)
            }
            Self::ViewportScope { width, child } => {
                let mut sub = vp.clone();
                sub.width = *width;
                child.to_iced_vp_renderer(&sub)
            }
            Self::StatefulBox {
                classes,
                state,
                child,
            } => {
                let style = resolve(classes);
                let eff_state = if child.is_none() {
                    state.clone().empty()
                } else {
                    state.clone()
                };
                let inner: Element<'static, (), Theme, R> = match child {
                    Some(c) => c.to_iced_vp_renderer(vp),
                    None => Space::new().into(),
                };
                box_tw_state(inner, style, eff_state)
            }
            Self::StatefulRow {
                classes,
                state,
                children,
            } => {
                let style = resolve(classes);
                let elems: Vec<Element<'static, (), Theme, R>> = children
                    .iter()
                    .map(|c| c.to_iced_vp_renderer(vp))
                    .collect();
                row_tw_state(elems, style, state.clone())
            }
            Self::StatefulCol {
                classes,
                state,
                children,
            } => {
                let style = resolve(classes);
                let elems: Vec<Element<'static, (), Theme, R>> = children
                    .iter()
                    .map(|c| c.to_iced_vp_renderer(vp))
                    .collect();
                col_tw_state(elems, style, state.clone())
            }
            Self::StatefulGrid {
                classes,
                state,
                children,
            } => {
                let style = resolve(classes);
                let elems: Vec<Element<'static, (), Theme, R>> = children
                    .iter()
                    .map(|c| c.to_iced_vp_renderer(vp))
                    .collect();
                grid_tw_state(elems, style, state.clone())
            }
            Self::NativeButton { classes, child } => {
                let style = resolve(classes);
                button(child.to_iced_vp_renderer(vp)).on_press(()).tw(style)
            }
            Self::NativeText { content, classes } => {
                let style = resolve(classes);
                text(*content).tw(style)
            }
            Self::NativeContainer { classes, child } => {
                let style = resolve(classes);
                container(child.to_iced_vp_renderer(vp)).tw(style)
            }
            Self::NativeCheckbox {
                label,
                checked,
                classes,
            } => {
                let style = resolve(classes);
                checkbox(*checked).label(*label).on_toggle(|_| ()).tw(style)
            }
            Self::NativeRadio {
                label,
                selected,
                classes,
            } => {
                let style = resolve(classes);
                radio(*label, true, selected.then_some(true), |_| ()).tw(style)
            }
            Self::NativeSlider {
                value,
                min,
                max,
                classes,
            } => {
                let style = resolve(classes);
                slider(*min..=*max, *value, |_| ()).tw(style)
            }
            Self::NativeTextInput {
                placeholder,
                value,
                classes,
            } => {
                let style = resolve(classes);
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
            Self::DirScope { dir, child } => {
                let inner = child.to_iced_vp_renderer(vp);
                if dir.is_rtl() {
                    dir_rtl(inner)
                } else {
                    dir_ltr(inner)
                }
            }
            Self::MediaScope {
                width,
                height,
                reduced_motion,
                contrast,
                forced_colors,
                child,
            } => {
                let sub = IssViewport::with_size(*width, *height)
                    .with_theme_flag(vp.is_dark)
                    .with_reduced_motion(*reduced_motion)
                    .with_contrast(*contrast)
                    .with_forced_colors(*forced_colors);
                child.to_iced_vp_renderer(&sub)
            }
            Self::ThemeTokens { theme, child } => {
                theme_provider(std::sync::Arc::clone(theme), child.to_iced_vp_renderer(vp))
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

/// HiDPI (`320x200`) architectural geometric specimen dimensions for docs `object-fit`/`object-position`.
pub const STUDIO_IMAGE_W: u32 = 320;
pub const STUDIO_IMAGE_H: u32 = 200;

fn generate_studio_specimen_rgba() -> Vec<u8> {
    let w = STUDIO_IMAGE_W;
    let h = STUDIO_IMAGE_H;
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let cx = (w as f32) * 0.5;
    let cy = (h as f32) * 0.5;
    for y in 0..h {
        for x in 0..w {
            // Cool slate-navy architectural grid canvas
            let mut rgb: [u8; 3] = if x % 40 < 2 || y % 40 < 2 {
                [0x2b, 0x37, 0x4b]
            } else {
                [0x15, 0x1d, 0x2c]
            };

            // 4 distinct asymmetric corner markers (zero green, zero purple)
            if x < 92 && y < 68 {
                rgb = if x < 44 && y < 34 {
                    [0x1e, 0x78, 0xb8] // cerulean
                } else {
                    [0x38, 0x98, 0xd8] // bright sky
                };
            } else if x >= w - 92 && y < 68 {
                rgb = if x >= w - 44 && y < 34 {
                    [0xb4, 0x62, 0x0e] // deep amber
                } else {
                    [0xe5, 0xa8, 0x5c] // warm amber
                };
            } else if x < 92 && y >= h - 68 {
                rgb = if x < 44 && y >= h - 34 {
                    [0x0f, 0x35, 0x5c] // deep navy
                } else {
                    [0x27, 0x4c, 0x77] // steel blue
                };
            } else if x >= w - 92 && y >= h - 68 {
                rgb = if x >= w - 44 && y >= h - 34 {
                    [0xc2, 0x41, 0x0c] // terracotta
                } else {
                    [0x47, 0x55, 0x69] // slate
                };
            }

            // Crisp architectural frame border
            if x < 6 || x >= w - 6 || y < 6 || y >= h - 6 {
                rgb = [0xf1, 0xf5, 0xf9];
            }

            // Center crosshair guides
            let dx = (x as f32 + 0.5) - cx;
            let dy = (y as f32 + 0.5) - cy;
            if dx.abs() < 2.0 || dy.abs() < 2.0 {
                rgb = [0xe2, 0xe8, 0xf0];
            }

            // Concentric geometric target circles
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= 52.0 {
                if dist >= 44.0 {
                    rgb = [0xf8, 0xfa, 0xfc]; // crisp white outer ring
                } else if dist >= 28.0 {
                    rgb = [0x1e, 0x78, 0xb8]; // cerulean ring
                } else if dist >= 22.0 {
                    rgb = [0xe5, 0xa8, 0x5c]; // warm amber inner ring
                } else {
                    rgb = [0x0f, 0x17, 0x2a]; // deep slate core
                }
            }

            let idx = ((y * w + x) * 4) as usize;
            pixels[idx] = rgb[0];
            pixels[idx + 1] = rgb[1];
            pixels[idx + 2] = rgb[2];
            pixels[idx + 3] = 255;
        }
    }
    pixels
}

/// Shared Iced image handle for the HiDPI (`320x200`) studio architectural specimen.
pub fn studio_specimen_handle() -> iced_image::Handle {
    static HANDLE: OnceLock<iced_image::Handle> = OnceLock::new();
    HANDLE
        .get_or_init(|| {
            iced_image::Handle::from_rgba(
                STUDIO_IMAGE_W,
                STUDIO_IMAGE_H,
                generate_studio_specimen_rgba(),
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

fn generate_studio_pattern_rgba() -> Vec<u8> {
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
                        [0xb4, 0x53, 0x09] // amber-700
                    } else {
                        [0xf5, 0x9e, 0x0b] // amber-500
                    }
                }
                (true, false) => {
                    if x < 24 && y >= TEST_PATTERN_H - 24 {
                        [0x57, 0x53, 0x4e] // stone-600
                    } else {
                        [0xd6, 0xd3, 0xd1] // stone-300
                    }
                }
                (false, false) => {
                    if x >= TEST_PATTERN_W - 24 && y >= TEST_PATTERN_H - 24 {
                        [0x99, 0x1b, 0x1b] // red-800
                    } else {
                        [0xdc, 0x26, 0x26] // red-600
                    }
                }
            };

            // Crisp 6px white center crosshair
            if (69..75).contains(&x) || (45..51).contains(&y) {
                rgb = [0xff, 0xff, 0xff];
            }
            // Crisp 24x24 zinc-950 center reticle with amber inner dot
            if (60..84).contains(&x) && (36..60).contains(&y) {
                rgb = if (68..76).contains(&x) && (44..52).contains(&y) {
                    [0xf5, 0x9e, 0x0b]
                } else {
                    [0x09, 0x09, 0x0b]
                };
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

/// Shared Iced image handle for the warm studio calibration card (144x96, 3:2, no green/purple).
pub fn studio_pattern_handle() -> iced_image::Handle {
    static HANDLE: OnceLock<iced_image::Handle> = OnceLock::new();
    HANDLE
        .get_or_init(|| {
            iced_image::Handle::from_rgba(
                TEST_PATTERN_W,
                TEST_PATTERN_H,
                generate_studio_pattern_rgba(),
            )
        })
        .clone()
}

/// Shared PNG `data:image/png;base64,...` URL for the warm studio calibration card.
pub fn studio_pattern_data_url() -> &'static str {
    static DATA_URL: OnceLock<String> = OnceLock::new();
    DATA_URL
        .get_or_init(|| {
            let rgba = generate_studio_pattern_rgba();
            let mut png_bytes = Vec::new();
            {
                let mut encoder = png::Encoder::new(&mut png_bytes, TEST_PATTERN_W, TEST_PATTERN_H);
                encoder.set_color(png::ColorType::Rgba);
                encoder.set_depth(png::BitDepth::Eight);
                let mut writer = encoder.write_header().expect("encode studio PNG header");
                writer
                    .write_image_data(&rgba)
                    .expect("encode studio PNG data");
            }
            format!("data:image/png;base64,{}", encode_base64(&png_bytes))
        })
        .as_str()
}
