//! HTML document and inline CSS serialization for [`ParityNode`] reference Chromium rendering.

use iss::{IssNodeState, NodeStateFlags, SvgFillRule, SvgLineCap, SvgLineJoin};
use super::media_html::render_media_scoped_html;
use super::node::{ACTIVE_THEME_MODE, EXTRA_CSS_RULES, EXTRA_KEYFRAMES, NODE_CLASS_SEQ};
use super::{test_pattern_data_url, ParityNode, CANVAS_BG, VIEWPORT_HEIGHT, VIEWPORT_WIDTH};

fn resolve_html_style(classes: &str, viewport_width: f32, is_dark: bool) -> iss_core::IssStyle {
    let parsed = iss_core::parse_classes(classes).expect("valid fixture classes");
    let mode = ACTIVE_THEME_MODE.with(std::cell::Cell::get);
    if mode == iss::IssThemeMode::System {
        parsed.resolve(viewport_width, is_dark)
    } else {
        parsed.resolve_for_width(viewport_width)
    }
}

fn next_node_class() -> String {
    NODE_CLASS_SEQ.with(|c| {
        let id = c.get();
        c.set(id + 1);
        format!("n{id}")
    })
}

fn format_marker_and_state_classes(
    style: &iss_core::IssStyle,
    state: &IssNodeState,
    base_cls: &str,
) -> String {
    let mut parts: Vec<String> = vec![base_cls.to_owned()];
    let m = style.selector_markers();
    if m.is_group {
        parts.push(String::from("group"));
    }
    for name in m.group_names_slice() {
        parts.push(format!("group/{}", name.as_str()));
    }
    if m.is_peer {
        parts.push(String::from("peer"));
    }
    for name in m.peer_names_slice() {
        parts.push(format!("peer/{}", name.as_str()));
    }
    let f = state.flags();
    if f.contains(NodeStateFlags::HOVER) { parts.push(String::from("iss-hover")); }
    if f.contains(NodeStateFlags::FOCUS) { parts.push(String::from("iss-focus")); }
    if f.contains(NodeStateFlags::FOCUS_WITHIN) { parts.push(String::from("iss-focus-within")); }
    if f.contains(NodeStateFlags::FOCUS_VISIBLE) { parts.push(String::from("iss-focus-visible")); }
    if f.contains(NodeStateFlags::ACTIVE) { parts.push(String::from("iss-active")); }
    if f.contains(NodeStateFlags::DISABLED) { parts.push(String::from("iss-disabled")); }
    if f.contains(NodeStateFlags::ENABLED) { parts.push(String::from("iss-enabled")); }
    if f.contains(NodeStateFlags::CHECKED) { parts.push(String::from("iss-checked")); }
    if f.contains(NodeStateFlags::INDETERMINATE) { parts.push(String::from("iss-indeterminate")); }
    if f.contains(NodeStateFlags::DEFAULT) { parts.push(String::from("iss-default")); }
    if f.contains(NodeStateFlags::INVALID) { parts.push(String::from("iss-invalid")); }
    if f.contains(NodeStateFlags::VALID) { parts.push(String::from("iss-valid")); }
    if f.contains(NodeStateFlags::REQUIRED) { parts.push(String::from("iss-required")); }
    if f.contains(NodeStateFlags::IN_RANGE) { parts.push(String::from("iss-in-range")); }
    if f.contains(NodeStateFlags::OUT_OF_RANGE) { parts.push(String::from("iss-out-of-range")); }
    if f.contains(NodeStateFlags::PLACEHOLDER_SHOWN) { parts.push(String::from("iss-placeholder-shown")); }
    if f.contains(NodeStateFlags::AUTOFILL) { parts.push(String::from("iss-autofill")); }
    if f.contains(NodeStateFlags::READ_ONLY) { parts.push(String::from("iss-read-only")); }
    if f.contains(NodeStateFlags::OPEN) { parts.push(String::from("iss-open")); }
    if f.contains(NodeStateFlags::INERT) { parts.push(String::from("iss-inert")); }
    if f.contains(NodeStateFlags::VISITED) { parts.push(String::from("iss-visited")); }
    if f.contains(NodeStateFlags::TARGET) { parts.push(String::from("iss-target")); }
    if f.contains(NodeStateFlags::DARK) { parts.push(String::from("iss-dark")); }
    parts.join(" ")
}

fn format_html_node_attrs(state: &IssNodeState) -> String {
    let mut out = String::new();
    let f = state.flags();
    if f.contains(NodeStateFlags::OPEN) {
        out.push_str(" open");
    }
    if f.contains(NodeStateFlags::INERT) {
        out.push_str(" inert");
    }
    if f.contains(NodeStateFlags::RTL) {
        out.push_str(r#" dir="rtl""#);
    } else if f.contains(NodeStateFlags::LTR) {
        out.push_str(r#" dir="ltr""#);
    }
    for attr in state.attrs() {
        let prefix = match attr.kind {
            iss::AttrKind::Aria => "aria-",
            iss::AttrKind::Data => "data-",
        };
        if attr.has_value {
            out.push_str(&format!(
                r#" {prefix}{}="{}""#,
                attr.key.as_str(),
                attr.value.as_str()
            ));
        } else {
            out.push_str(&format!(" {prefix}{}", attr.key.as_str()));
        }
    }
    out
}

fn emit_element_attrs(
    style: &iss_core::IssStyle,
    state: &IssNodeState,
    full_css: &str,
    stylesheet_mode: bool,
) -> String {
    let extra_attrs = format_html_node_attrs(state);
    if !stylesheet_mode {
        return format!(r#"style="{full_css}"{extra_attrs}"#);
    }
    let cls = next_node_class();
    let selector = format!(".{cls}");
    let theme_mode = ACTIVE_THEME_MODE.with(std::cell::Cell::get);
    let rules = style.to_css_rules_with_theme_mode(&selector, theme_mode);
    EXTRA_CSS_RULES.with(|buf| {
        let mut v = buf.borrow_mut();
        v.push(format!("{selector} {{ {full_css} }}"));
        v.extend(rules);
    });
    let class_attr = format_marker_and_state_classes(style, state, &cls);
    format!(r#"class="{class_attr}"{extra_attrs}"#)
}

fn tree_uses_stylesheet_selectors(node: &ParityNode) -> bool {
    let classes_have_sel = |cls: &str| {
        iss_core::parse_classes(cls).ok().is_some_and(|s| {
            s.has_selector_features()
                || s.hot.features.contains(iss::FeatureFlags::HAS_PSEUDO_ELEMENT)
        })
    };
    match node {
        ParityNode::StatefulBox { .. }
        | ParityNode::StatefulRow { .. }
        | ParityNode::StatefulCol { .. }
        | ParityNode::StatefulGrid { .. }
        | ParityNode::DirScope { .. }
        | ParityNode::ScopedTheme { .. } => true,
        ParityNode::Box { classes, child } => {
            classes_have_sel(classes)
                || child.as_deref().is_some_and(tree_uses_stylesheet_selectors)
        }
        ParityNode::Row { classes, children }
        | ParityNode::Col { classes, children }
        | ParityNode::Flex { classes, children }
        | ParityNode::Grid { classes, children }
        | ParityNode::Columns { classes, children }
        | ParityNode::Stack { classes, children }
        | ParityNode::Flow { classes, children }
        | ParityNode::List { classes, children } => {
            classes_have_sel(classes) || children.iter().any(tree_uses_stylesheet_selectors)
        }
        ParityNode::Text { classes, .. }
        | ParityNode::ListItem { classes, .. }
        | ParityNode::InlineBox { classes, .. }
        | ParityNode::TestImage { classes }
        | ParityNode::Svg { classes, .. }
        | ParityNode::NativeText { classes, .. }
        | ParityNode::NativeCheckbox { classes, .. }
        | ParityNode::NativeTextInput { classes, .. } => classes_have_sel(classes),
        ParityNode::Button { classes, child }
        | ParityNode::NativeButton { classes, child }
        | ParityNode::NativeContainer { classes, child } => {
            classes_have_sel(classes) || tree_uses_stylesheet_selectors(child)
        }
        ParityNode::ThemeScope { child, .. }
        | ParityNode::ViewportScope { child, .. }
        | ParityNode::MediaScope { child, .. } => tree_uses_stylesheet_selectors(child),
        ParityNode::Table {
            classes,
            caption,
            rows,
        } => {
            classes_have_sel(classes)
                || caption
                    .as_ref()
                    .is_some_and(|(c, n)| classes_have_sel(c) || tree_uses_stylesheet_selectors(n))
                || rows.iter().any(|r| {
                    classes_have_sel(r.classes)
                        || r.cells
                            .iter()
                            .any(|c| classes_have_sel(c.classes) || tree_uses_stylesheet_selectors(&c.child))
                })
        }
        ParityNode::AnimatedBox { classes, child, .. } => {
            classes_have_sel(classes)
                || child.as_deref().is_some_and(tree_uses_stylesheet_selectors)
        }
        ParityNode::TransitionBox { child, .. } => {
            child.as_deref().is_some_and(tree_uses_stylesheet_selectors)
        }
    }
}

impl ParityNode {
    pub fn to_html(&self) -> String {
        self.to_html_with(VIEWPORT_WIDTH as f32, false)
    }

    /// Emits exact HTML markup styled by `iss_core::parse_classes(classes).resolve(...).to_inline_css()`.
    pub fn to_html_with(&self, viewport_width: f32, is_dark: bool) -> String {
        let ss = tree_uses_stylesheet_selectors(self);
        self.to_html_ctx(viewport_width, is_dark, false, false, ss)
    }

    pub(super) fn to_html_ctx(
        &self,
        viewport_width: f32,
        is_dark: bool,
        parent_stretch_x: bool,
        parent_stretch_y: bool,
        stylesheet_mode: bool,
    ) -> String {
        match self {
            Self::Box { classes, child }
            | Self::StatefulBox {
                classes,
                child,
                ..
            } => {
                let state: &IssNodeState = match self {
                    Self::StatefulBox { state, .. } => state,
                    _ => &IssNodeState::NONE,
                };
                let style = resolve_html_style(classes, viewport_width, is_dark);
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
                let attrs = emit_element_attrs(&style, state, &css, stylesheet_mode);
                let inner = child.as_deref().map_or_else(String::new, |c| {
                    c.to_html_ctx(viewport_width, is_dark, false, false, stylesheet_mode)
                });
                format!("<div {attrs}>{inner}</div>")
            }
            Self::Row { classes, children }
            | Self::StatefulRow {
                classes,
                children,
                ..
            } => {
                let state: &IssNodeState = match self {
                    Self::StatefulRow { state, .. } => state,
                    _ => &IssNodeState::NONE,
                };
                let style = resolve_html_style(classes, viewport_width, is_dark);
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
                let attrs = emit_element_attrs(&style, state, &css, stylesheet_mode);
                let f_stretch_y = style.align_items() == Some(iss_core::AlignItems::Stretch);
                let inner = render_children_with_dividers_ctx(
                    children,
                    &style,
                    false,
                    viewport_width,
                    is_dark,
                    false,
                    f_stretch_y,
                    stylesheet_mode,
                );
                format!("<div {attrs}>{inner}</div>")
            }
            Self::Col { classes, children }
            | Self::StatefulCol {
                classes,
                children,
                ..
            } => {
                let state: &IssNodeState = match self {
                    Self::StatefulCol { state, .. } => state,
                    _ => &IssNodeState::NONE,
                };
                let style = resolve_html_style(classes, viewport_width, is_dark);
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
                let attrs = emit_element_attrs(&style, state, &css, stylesheet_mode);
                let f_stretch_x = style.align_items() == Some(iss_core::AlignItems::Stretch);
                let inner = render_children_with_dividers_ctx(
                    children,
                    &style,
                    true,
                    viewport_width,
                    is_dark,
                    f_stretch_x,
                    false,
                    stylesheet_mode,
                );
                format!("<div {attrs}>{inner}</div>")
            }
            Self::Flex { classes, children } => {
                let style = resolve_html_style(classes, viewport_width, is_dark);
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
                let attrs = emit_element_attrs(&style, &IssNodeState::NONE, &css, stylesheet_mode);
                let stretch_cross = style.align_items() == Some(iss_core::AlignItems::Stretch);
                let inner = render_children_with_dividers_ctx(
                    children,
                    &style,
                    !is_row,
                    viewport_width,
                    is_dark,
                    !is_row && stretch_cross,
                    is_row && stretch_cross,
                    stylesheet_mode,
                );
                format!("<div {attrs}>{inner}</div>")
            }
            Self::Grid { classes, children }
            | Self::StatefulGrid {
                classes,
                children,
                ..
            } => {
                let state: &IssNodeState = match self {
                    Self::StatefulGrid { state, .. } => state,
                    _ => &IssNodeState::NONE,
                };
                let style = resolve_html_style(classes, viewport_width, is_dark);
                let mut css = String::from("display: grid; align-items: start;");
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let attrs = emit_element_attrs(&style, state, &css, stylesheet_mode);
                let g_stretch_x = matches!(
                    style.hot.flags.justify_items(),
                    None | Some(iss_core::JustifyItems::Stretch | iss_core::JustifyItems::Normal)
                );
                let g_stretch_y = style.align_items() == Some(iss_core::AlignItems::Stretch);
                let inner: String = children
                    .iter()
                    .map(|c| {
                        c.to_html_ctx(
                            viewport_width,
                            is_dark,
                            g_stretch_x,
                            g_stretch_y,
                            stylesheet_mode,
                        )
                    })
                    .collect();
                format!("<div {attrs}>{inner}</div>")
            }
            Self::Columns { classes, children } => {
                let style = resolve_html_style(classes, viewport_width, is_dark);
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
                let style = resolve_html_style(classes, viewport_width, is_dark);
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
                let style = resolve_html_style(classes, viewport_width, is_dark);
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
                let style = resolve_html_style(classes, viewport_width, is_dark);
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
                let style = resolve_html_style(classes, viewport_width, is_dark);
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
            Self::Text { content, classes } | Self::NativeText { content, classes } => {
                let style = resolve_html_style(classes, viewport_width, is_dark);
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
                let attrs = emit_element_attrs(&style, &IssNodeState::NONE, &css, stylesheet_mode);
                format!("<span {attrs}>{text_body}</span>")
            }
            Self::Button { classes, child } | Self::NativeButton { classes, child } => {
                let style = resolve_html_style(classes, viewport_width, is_dark);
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
                let attrs = emit_element_attrs(&style, &IssNodeState::NONE, &css, stylesheet_mode);
                let inner = child.to_html_ctx(viewport_width, is_dark, false, false, stylesheet_mode);
                format!(r#"<button type="button" {attrs}>{inner}</button>"#)
            }
            Self::List { classes, children } => {
                let style = resolve_html_style(classes, viewport_width, is_dark);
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
                let attrs = emit_element_attrs(&style, &IssNodeState::NONE, &css, stylesheet_mode);
                let inner: String = children
                    .iter()
                    .map(|c| c.to_html_ctx(viewport_width, is_dark, false, false, stylesheet_mode))
                    .collect();
                format!("<{tag} {attrs}>{inner}</{tag}>")
            }
            Self::ListItem { content, classes } => {
                let style = resolve_html_style(classes, viewport_width, is_dark);
                let mut css = String::from("display: list-item;");
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let attrs = emit_element_attrs(&style, &IssNodeState::NONE, &css, stylesheet_mode);
                format!("<li {attrs}>{content}</li>")
            }
            Self::ThemeScope { is_dark: d, child } => child.to_html_with(viewport_width, *d),
            Self::Table {
                classes,
                caption,
                rows,
            } => {
                let style = resolve_html_style(classes, viewport_width, is_dark);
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
                let style = resolve_html_style(classes, viewport_width, is_dark);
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
                let style = resolve_html_style(classes, viewport_width, is_dark);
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
            Self::ViewportScope { width, child } => {
                child.to_html_ctx(*width, is_dark, parent_stretch_x, parent_stretch_y, stylesheet_mode)
            }
            Self::NativeContainer { classes, child } => {
                let style = resolve_html_style(classes, viewport_width, is_dark);
                let mut css = String::from(
                    "display: flex; align-items: flex-start; justify-content: flex-start;",
                );
                if style.effective_width().is_none() && !parent_stretch_x {
                    css.push_str(" width: fit-content;");
                }
                if style.effective_height().is_none() && !parent_stretch_y {
                    css.push_str(" height: fit-content;");
                }
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let attrs = emit_element_attrs(&style, &IssNodeState::NONE, &css, stylesheet_mode);
                let inner = child.to_html_ctx(viewport_width, is_dark, false, false, stylesheet_mode);
                format!("<div {attrs}>{inner}</div>")
            }
            Self::NativeCheckbox {
                label,
                checked,
                classes,
            } => {
                let style = resolve_html_style(classes, viewport_width, is_dark);
                let sref = style.as_style_ref();
                let accent = match sref.accent_color() {
                    Some(iss_core::AccentColor::Color(c)) => c.to_css(),
                    _ => String::from("rgb(59 130 246)"),
                };
                let is_dark_scheme = matches!(
                    sref.color_scheme(),
                    Some(iss_core::ColorScheme::Dark | iss_core::ColorScheme::OnlyDark)
                );
                let unchecked_bg = sref
                    .bg()
                    .map(|c| c.to_css())
                    .unwrap_or_else(|| {
                        if sref.appearance() == Some(iss_core::Appearance::None) {
                            String::from("transparent")
                        } else if is_dark_scheme {
                            String::from("#18181b")
                        } else {
                            String::from("#ffffff")
                        }
                    });
                let border_col = sref.border_color().map(|c| c.to_css()).unwrap_or_else(|| {
                    if is_dark_scheme {
                        String::from("#52525b")
                    } else {
                        iss_core::DEFAULT_BORDER_COLOR.to_css()
                    }
                });
                let bw = sref.uniform_border_width().unwrap_or(1.5);
                let rad = if sref.has_border_radius() {
                    sref.resolved_border_radius()[0]
                } else {
                    4.0
                };
                let sz = match sref.effective_width() {
                    Some(iss_core::IssLength::Px(px)) if px > 0.0 => px,
                    _ => 16.0,
                };
                let spacing = sref.gap_x().unwrap_or(8.0);
                let text_col = sref
                    .text_color()
                    .map(|c| c.to_css())
                    .unwrap_or_else(|| String::from("#ffffff"));
                let font_sz = sref.font_size().unwrap_or(16.0);
                let lh_css = match sref.resolved_line_height() {
                    Some(iss_core::LineHeight::Absolute(px)) => format!("{px}px"),
                    Some(iss_core::LineHeight::Relative(r)) => format!("{r}"),
                    None => String::from("1.3"),
                };
                let box_bg = if *checked { accent.as_str() } else { unchecked_bg.as_str() };
                let box_bc = if *checked { accent.as_str() } else { border_col.as_str() };
                let check_svg = if *checked {
                    format!(
                        r##"<svg viewBox="0 0 12 12" style="width: {}px; height: {}px; display: block;"><path d="M2.2 6.3 L4.8 8.9 L9.8 3.3" fill="none" stroke="#ffffff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
                        (sz * 0.72).round(),
                        (sz * 0.72).round()
                    )
                } else {
                    String::new()
                };
                format!(
                    r#"<div style="display: inline-flex; align-items: center; gap: {spacing}px;"><div style="width: {sz}px; height: {sz}px; background-color: {box_bg}; border: {bw}px solid {box_bc}; border-radius: {rad}px; display: flex; align-items: center; justify-content: center; flex-shrink: 0;">{check_svg}</div><span style="color: {text_col}; font-size: {font_sz}px; line-height: {lh_css};">{label}</span></div>"#
                )
            }
            Self::NativeTextInput {
                placeholder,
                value,
                classes,
            } => {
                let style = resolve_html_style(classes, viewport_width, is_dark);
                let mut css = String::from(
                    "appearance: none; outline: none; font-family: 'Inter', sans-serif; display: block;",
                );
                let inline = style.to_inline_css();
                if !inline.is_empty() {
                    css.push(' ');
                    css.push_str(&inline);
                    css.push(';');
                }
                let attrs = emit_element_attrs(&style, &IssNodeState::NONE, &css, stylesheet_mode);
                format!(r#"<input type="text" placeholder="{placeholder}" value="{value}" {attrs} />"#)
            }
            Self::DirScope { dir, child } => {
                let dir_str = if dir.is_rtl() { "rtl" } else { "ltr" };
                let inner = child.to_html_ctx(
                    viewport_width,
                    is_dark,
                    parent_stretch_x,
                    parent_stretch_y,
                    stylesheet_mode,
                );
                format!(
                    r#"<div dir="{dir_str}" style="width: 100%; height: 100%; display: flex; flex-direction: column;">{inner}</div>"#
                )
            }
            Self::ScopedTheme {
                mode,
                is_dark: scope_dark,
                child,
            } => {
                let prev = ACTIVE_THEME_MODE.with(|c| {
                    let p = c.get();
                    c.set(*mode);
                    p
                });
                let inner = child.to_html_ctx(
                    viewport_width,
                    is_dark,
                    parent_stretch_x,
                    parent_stretch_y,
                    true,
                );
                ACTIVE_THEME_MODE.with(|c| c.set(prev));
                let scope_attr = match (mode, scope_dark) {
                    (iss::IssThemeMode::Class, Some(true)) => String::from(r#"class="dark""#),
                    (iss::IssThemeMode::Class, Some(false)) => String::from(r#"class="light""#),
                    (iss::IssThemeMode::DataAttribute { name, value }, Some(true)) => {
                        let k = name.strip_prefix("data-").unwrap_or(name);
                        format!(r#"data-{k}="{value}""#)
                    }
                    (iss::IssThemeMode::DataAttribute { name, .. }, Some(false)) => {
                        let k = name.strip_prefix("data-").unwrap_or(name);
                        format!(r#"data-{k}="light""#)
                    }
                    _ => String::new(),
                };
                if scope_attr.is_empty() {
                    inner
                } else {
                    format!(r#"<div {scope_attr} style="display: contents;">{inner}</div>"#)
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
                let vp = iss::ViewportResolveCtx {
                    width: *width,
                    height: *height,
                    is_dark,
                    theme_mode: iss::IssThemeMode::System,
                    direction: iss::IssDirection::Ltr,
                    reduced_motion: *reduced_motion,
                    contrast: *contrast,
                    forced_colors: *forced_colors,
                    is_print: false,
                    is_noscript: false,
                };
                render_media_scoped_html(child, &vp, parent_stretch_x, parent_stretch_y)
            }
        }
    }

    /// Wraps the rendered fixture HTML in a full deterministic document at `width x height`
    /// using the exact same pinned SIL OFL `Inter` and `Liberation Mono` fonts loaded into `iced_tiny_skia`.
    pub fn to_html_document_sized(&self, width: u32, height: u32, is_dark: bool) -> String {
        EXTRA_KEYFRAMES.with(|kf| kf.borrow_mut().clear());
        EXTRA_CSS_RULES.with(|r| r.borrow_mut().clear());
        NODE_CLASS_SEQ.with(|c| c.set(0));
        let body = self.to_html_with(width as f32, is_dark);
        let extra_kf = EXTRA_KEYFRAMES.with(|kf| kf.borrow().join("\n"));
        let extra_css = EXTRA_CSS_RULES.with(|r| r.borrow().join("\n"));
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
{extra_css}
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

#[allow(clippy::too_many_arguments)]
fn render_children_with_dividers_ctx(
    children: &[ParityNode],
    style: &iss_core::IssStyle,
    vertical_stack: bool,
    viewport_width: f32,
    is_dark: bool,
    stretch_x: bool,
    stretch_y: bool,
    stylesheet_mode: bool,
) -> String {
    if let Some((_, sep_css)) = style.divide_separator_css(vertical_stack) {
        if children.len() >= 2 {
            let mut out = String::new();
            let last = children.len() - 1;
            for (idx, child) in children.iter().enumerate() {
                out.push_str(&child.to_html_ctx(
                    viewport_width,
                    is_dark,
                    stretch_x,
                    stretch_y,
                    stylesheet_mode,
                ));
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
            let rendered = c.to_html_ctx(
                viewport_width,
                is_dark,
                stretch_x,
                stretch_y,
                stylesheet_mode,
            );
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
