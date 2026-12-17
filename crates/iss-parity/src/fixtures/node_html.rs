//! Real Tailwind CSS v4 HTML document serialization for [`ParityNode`] Chromium reference rendering.
//!
//! Emits honest semantic HTML with real `class="..."` attributes compiled by official
//! `tailwindcss@4.x` (`crate::tailwind_v4::compile_tailwind_v4`). Zero `iss_core::to_inline_css()`,
//! zero injected `align-items: flex-start`, zero artificial `width: fit-content` / `height: fit-content`,
//! and zero fake divider `<div>` overrides.

use iss::{IssNodeState, IssThemeMode, NodeStateFlags, SvgFillRule, SvgLineCap, SvgLineJoin};

use super::media_html::{filter_token_for_synthetic_scope, SyntheticScope, PINNED_FONTS_CSS};
use super::{
    studio_pattern_data_url, test_pattern_data_url, ParityNode, CANVAS_BG, VIEWPORT_HEIGHT,
    VIEWPORT_WIDTH,
};
use crate::tailwind_v4::compile_tailwind_v4;

struct HtmlEmitCtx {
    candidates: Vec<String>,
    has_stateful: bool,
    has_transitions: bool,
    has_dark_class_scope: bool,
    has_viewport_scope: bool,
    has_media_scope: bool,
    has_dir_scope: bool,
    data_theme_mode: Option<(&'static str, &'static str)>,
}

impl HtmlEmitCtx {
    fn new() -> Self {
        Self {
            candidates: Vec::new(),
            has_stateful: false,
            has_transitions: false,
            has_dark_class_scope: false,
            has_viewport_scope: false,
            has_media_scope: false,
            has_dir_scope: false,
            data_theme_mode: None,
        }
    }

    fn record_classes(&mut self, tokens: &[String]) {
        for t in tokens {
            if !t.is_empty() {
                self.candidates.push(t.clone());
            }
        }
    }
}

fn escape_html_attr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

fn strip_important(tok: &str) -> &str {
    tok.strip_prefix('!')
        .or_else(|| tok.strip_suffix('!'))
        .unwrap_or(tok)
}

fn is_base_token(tok: &str) -> Option<&str> {
    let mut depth = 0usize;
    for ch in tok.chars() {
        match ch {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => return None,
            _ => {}
        }
    }
    Some(strip_important(tok))
}

fn has_explicit_display(tokens: &[String]) -> bool {
    tokens.iter().any(|t| {
        let Some(b) = is_base_token(t) else {
            return false;
        };
        if b.starts_with("line-clamp-") && b != "line-clamp-none" {
            return true;
        }
        matches!(
            b,
            "block"
                | "inline-block"
                | "inline"
                | "flex"
                | "inline-flex"
                | "table"
                | "inline-table"
                | "table-caption"
                | "table-cell"
                | "table-column"
                | "table-column-group"
                | "table-footer-group"
                | "table-header-group"
                | "table-row-group"
                | "table-row"
                | "flow-root"
                | "grid"
                | "inline-grid"
                | "contents"
                | "list-item"
                | "hidden"
        )
    })
}

fn has_explicit_flex_dir(tokens: &[String]) -> bool {
    tokens.iter().any(|t| {
        matches!(
            is_base_token(t),
            Some("flex-row" | "flex-row-reverse" | "flex-col" | "flex-col-reverse")
        )
    })
}

fn has_explicit_position(tokens: &[String]) -> bool {
    tokens.iter().any(|t| {
        matches!(
            is_base_token(t),
            Some("static" | "fixed" | "absolute" | "relative" | "sticky")
        )
    })
}

fn has_explicit_appearance(tokens: &[String]) -> bool {
    tokens
        .iter()
        .any(|t| is_base_token(t).is_some_and(|b| b.starts_with("appearance-")))
}

fn has_explicit_outline(tokens: &[String]) -> bool {
    tokens
        .iter()
        .any(|t| is_base_token(t).is_some_and(|b| b == "outline" || b.starts_with("outline-")))
}

fn parse_tokens(classes: &str, scope: Option<&SyntheticScope>) -> Vec<String> {
    classes
        .split_whitespace()
        .filter_map(|raw| match scope {
            Some(sc) => filter_token_for_synthetic_scope(raw, sc),
            None => Some(raw.to_owned()),
        })
        .collect()
}

fn push_state_marker_classes(tokens: &mut Vec<String>, state: &IssNodeState) {
    let f = state.flags();
    if f.contains(NodeStateFlags::HOVER) {
        tokens.push(String::from("iss-hover"));
    }
    if f.contains(NodeStateFlags::FOCUS) {
        tokens.push(String::from("iss-focus"));
    }
    if f.contains(NodeStateFlags::FOCUS_WITHIN) {
        tokens.push(String::from("iss-focus-within"));
    }
    if f.contains(NodeStateFlags::FOCUS_VISIBLE) {
        tokens.push(String::from("iss-focus-visible"));
    }
    if f.contains(NodeStateFlags::ACTIVE) {
        tokens.push(String::from("iss-active"));
    }
    if f.contains(NodeStateFlags::DISABLED) {
        tokens.push(String::from("iss-disabled"));
    }
    if f.contains(NodeStateFlags::ENABLED) {
        tokens.push(String::from("iss-enabled"));
    }
    if f.contains(NodeStateFlags::CHECKED) {
        tokens.push(String::from("iss-checked"));
    }
    if f.contains(NodeStateFlags::INDETERMINATE) {
        tokens.push(String::from("iss-indeterminate"));
    }
    if f.contains(NodeStateFlags::DEFAULT) {
        tokens.push(String::from("iss-default"));
    }
    if f.contains(NodeStateFlags::INVALID) {
        tokens.push(String::from("iss-invalid"));
    }
    if f.contains(NodeStateFlags::VALID) {
        tokens.push(String::from("iss-valid"));
    }
    if f.contains(NodeStateFlags::REQUIRED) {
        tokens.push(String::from("iss-required"));
    }
    if f.contains(NodeStateFlags::IN_RANGE) {
        tokens.push(String::from("iss-in-range"));
    }
    if f.contains(NodeStateFlags::OUT_OF_RANGE) {
        tokens.push(String::from("iss-out-of-range"));
    }
    if f.contains(NodeStateFlags::PLACEHOLDER_SHOWN) {
        tokens.push(String::from("iss-placeholder-shown"));
    }
    if f.contains(NodeStateFlags::AUTOFILL) {
        tokens.push(String::from("iss-autofill"));
    }
    if f.contains(NodeStateFlags::READ_ONLY) {
        tokens.push(String::from("iss-read-only"));
    }
    if f.contains(NodeStateFlags::OPEN) {
        tokens.push(String::from("iss-open"));
    }
    if f.contains(NodeStateFlags::INERT) {
        tokens.push(String::from("iss-inert"));
    }
    if f.contains(NodeStateFlags::VISITED) {
        tokens.push(String::from("iss-visited"));
    }
    if f.contains(NodeStateFlags::TARGET) {
        tokens.push(String::from("iss-target"));
    }
    if f.contains(NodeStateFlags::DARK) {
        tokens.push(String::from("iss-dark"));
    }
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
                escape_html_attr(attr.value.as_str())
            ));
        } else {
            out.push_str(&format!(" {prefix}{}", attr.key.as_str()));
        }
    }
    out
}

fn format_class_attr(tokens: &[String]) -> String {
    let joined = tokens.join(" ");
    format!(r#"class="{}""#, escape_html_attr(&joined))
}

fn is_inline_box_wrapper_token(tok: &str) -> bool {
    let Some(b) = is_base_token(tok) else {
        return false;
    };
    b.starts_with("leading-")
        || b.starts_with("w-")
        || matches!(
            b,
            "text-xs"
                | "text-sm"
                | "text-base"
                | "text-lg"
                | "text-xl"
                | "text-2xl"
                | "text-3xl"
                | "text-4xl"
                | "text-5xl"
                | "text-6xl"
                | "text-7xl"
                | "text-8xl"
                | "text-9xl"
                | "text-left"
                | "text-center"
                | "text-right"
                | "text-justify"
                | "text-start"
                | "text-end"
        )
        || b.starts_with("text-[length:")
}

fn is_inline_box_span_excluded(tok: &str) -> bool {
    let Some(b) = is_base_token(tok) else {
        return false;
    };
    b.starts_with("w-")
        || b.starts_with("h-")
        || b.starts_with("m-")
        || b.starts_with("mx-")
        || b.starts_with("my-")
        || b.starts_with("mt-")
        || b.starts_with("mr-")
        || b.starts_with("mb-")
        || b.starts_with("ml-")
}

fn is_checkbox_input_token(tok: &str) -> bool {
    let base = is_base_token(tok).or_else(|| tok.strip_prefix("checked:").and_then(is_base_token));
    let Some(b) = base else {
        return false;
    };
    b.starts_with("accent-")
        || b.starts_with("[accent-color:")
        || b.starts_with("border")
        || b.starts_with("rounded")
        || b.starts_with("bg-")
        || b.starts_with("appearance-")
        || b.starts_with("[appearance:")
        || b.starts_with("scheme-")
        || b.starts_with("w-")
        || b.starts_with("h-")
        || b.starts_with("size-")
}

fn is_checkbox_label_token(tok: &str) -> bool {
    let Some(b) = is_base_token(tok) else {
        return false;
    };
    b.starts_with("text-")
        || b.starts_with("font-")
        || b.starts_with("leading-")
        || b.starts_with("gap-")
        || b.starts_with("scheme-")
        || b.starts_with("opacity-")
}

fn build_custom_variants_css(ctx: &HtmlEmitCtx) -> String {
    let mut css = String::new();

    if let Some((attr_name, attr_val)) = ctx.data_theme_mode {
        let key = attr_name.strip_prefix("data-").unwrap_or(attr_name);
        css.push_str(&format!(
            "@custom-variant dark (&:where([data-{key}=\"{attr_val}\"], [data-{key}=\"{attr_val}\"] *):not(:where([data-{key}=\"light\"], [data-{key}=\"light\"] *)));\n"
        ));
    } else if ctx.has_dark_class_scope {
        css.push_str(
            "@custom-variant dark (&:where(.dark, .dark *):not(:where(.light, .light *)));\n",
        );
    }

    if ctx.has_stateful {
        css.push_str(
            "@custom-variant hover (&:hover, &.iss-hover);\n\
             @custom-variant focus (&:focus, &.iss-focus);\n\
             @custom-variant focus-within (&:focus-within, &.iss-focus-within);\n\
             @custom-variant focus-visible (&:focus-visible, &.iss-focus-visible);\n\
             @custom-variant active (&:active, &.iss-active);\n\
             @custom-variant disabled (&:disabled, &.iss-disabled);\n\
             @custom-variant enabled (&:enabled, &.iss-enabled);\n\
             @custom-variant checked (&:checked, &.iss-checked);\n\
             @custom-variant indeterminate (&:indeterminate, &.iss-indeterminate);\n\
             @custom-variant default (&:default, &.iss-default);\n\
             @custom-variant invalid (&:invalid, &.iss-invalid);\n\
             @custom-variant valid (&:valid, &.iss-valid);\n\
             @custom-variant required (&:required, &.iss-required);\n\
             @custom-variant in-range (&:in-range, &.iss-in-range);\n\
             @custom-variant out-of-range (&:out-of-range, &.iss-out-of-range);\n\
             @custom-variant placeholder-shown (&:placeholder-shown, &.iss-placeholder-shown);\n\
             @custom-variant autofill (&:autofill, &.iss-autofill);\n\
             @custom-variant read-only (&:read-only, &.iss-read-only);\n\
             @custom-variant open (&:is([open], :popover-open, :open), &.iss-open);\n\
             @custom-variant visited (&:visited, &.iss-visited);\n\
             @custom-variant target (&:target, &.iss-target);\n",
        );
    }

    if ctx.has_viewport_scope {
        css.push_str(
            "@custom-variant iss-vp-lo (&:where([data-iss-vp], [data-iss-vp] *));\n\
             @custom-variant iss-vp-hi (&:where([data-iss-vp], [data-iss-vp] *));\n",
        );
    }

    if ctx.has_dir_scope {
        // Override Tailwind v4's legacy `[dir="rtl"] *` / `[dir="ltr"] *` fallback with standard
        // CSS `:dir()` (supported natively in Chromium 120+) so nested `dir="ltr"` inside
        // `dir="rtl"` resets directionality cleanly, matching the `@custom-variant dark` override.
        css.push_str(
            "@custom-variant ltr (&:dir(ltr));\n\
             @custom-variant rtl (&:dir(rtl));\n",
        );
    }

    if ctx.has_media_scope {
        css.push_str(
            "@custom-variant motion-reduce (&:where([data-iss-motion-reduce], [data-iss-motion-reduce] *));\n\
             @custom-variant motion-safe (&:where([data-iss-motion-safe], [data-iss-motion-safe] *));\n\
             @custom-variant contrast-more (&:where([data-iss-contrast-more], [data-iss-contrast-more] *));\n\
             @custom-variant contrast-less (&:where([data-iss-contrast-less], [data-iss-contrast-less] *));\n\
             @custom-variant forced-colors (&:where([data-iss-forced-colors], [data-iss-forced-colors] *));\n\
             @custom-variant portrait (&:where([data-iss-portrait], [data-iss-portrait] *));\n\
             @custom-variant landscape (&:where([data-iss-landscape], [data-iss-landscape] *));\n",
        );
    }

    css
}

const TRANSITION_FREEZE_SCRIPT: &str = r#"<script>
(function() {
  const nodes = document.querySelectorAll('[data-iss-transition-to]');
  if (!nodes.length) return;
  void document.body.offsetWidth;
  for (const el of nodes) {
    const toCls = el.getAttribute('data-iss-transition-to');
    const ms = parseFloat(el.getAttribute('data-iss-transition-ms') || '0');
    el.className = toCls;
    void el.offsetWidth;
    for (const anim of el.getAnimations()) {
      anim.pause();
      anim.currentTime = ms;
    }
  }
})();
</script>"#;

impl ParityNode {
    pub fn to_html(&self) -> String {
        let mut ctx = HtmlEmitCtx::new();
        self.emit_tw4_html(&mut ctx, None)
    }

    fn emit_tw4_html(&self, ctx: &mut HtmlEmitCtx, scope: Option<&SyntheticScope>) -> String {
        match self {
            Self::Box { classes, child }
            | Self::StatefulBox {
                classes,
                child,
                ..
            } => {
                let state = match self {
                    Self::StatefulBox { state, .. } => {
                        ctx.has_stateful = true;
                        state
                    }
                    _ => &IssNodeState::NONE,
                };
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 4);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("flex"));
                }
                tokens.extend(user_tokens);
                push_state_marker_classes(&mut tokens, state);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                let extra_attrs = format_html_node_attrs(state);
                let inner = child
                    .as_deref()
                    .map_or_else(String::new, |c| c.emit_tw4_html(ctx, scope));
                format!("<div {class_attr}{extra_attrs}>{inner}</div>")
            }
            Self::Row { classes, children }
            | Self::StatefulRow {
                classes,
                children,
                ..
            } => {
                let state = match self {
                    Self::StatefulRow { state, .. } => {
                        ctx.has_stateful = true;
                        state
                    }
                    _ => &IssNodeState::NONE,
                };
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 4);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("flex"));
                }
                if !has_explicit_flex_dir(&user_tokens) {
                    tokens.push(String::from("flex-row"));
                }
                tokens.extend(user_tokens);
                push_state_marker_classes(&mut tokens, state);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                let extra_attrs = format_html_node_attrs(state);
                let inner: String = children.iter().map(|c| c.emit_tw4_html(ctx, scope)).collect();
                format!("<div {class_attr}{extra_attrs}>{inner}</div>")
            }
            Self::Col { classes, children }
            | Self::StatefulCol {
                classes,
                children,
                ..
            } => {
                let state = match self {
                    Self::StatefulCol { state, .. } => {
                        ctx.has_stateful = true;
                        state
                    }
                    _ => &IssNodeState::NONE,
                };
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 4);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("flex"));
                }
                if !has_explicit_flex_dir(&user_tokens) {
                    tokens.push(String::from("flex-col"));
                }
                tokens.extend(user_tokens);
                push_state_marker_classes(&mut tokens, state);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                let extra_attrs = format_html_node_attrs(state);
                let inner: String = children.iter().map(|c| c.emit_tw4_html(ctx, scope)).collect();
                format!("<div {class_attr}{extra_attrs}>{inner}</div>")
            }
            Self::Flex { classes, children } => {
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 2);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("flex"));
                }
                tokens.extend(user_tokens);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                let inner: String = children.iter().map(|c| c.emit_tw4_html(ctx, scope)).collect();
                format!("<div {class_attr}>{inner}</div>")
            }
            Self::Grid { classes, children }
            | Self::StatefulGrid {
                classes,
                children,
                ..
            } => {
                let state = match self {
                    Self::StatefulGrid { state, .. } => {
                        ctx.has_stateful = true;
                        state
                    }
                    _ => &IssNodeState::NONE,
                };
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 4);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("grid"));
                }
                tokens.extend(user_tokens);
                push_state_marker_classes(&mut tokens, state);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                let extra_attrs = format_html_node_attrs(state);
                let inner: String = children.iter().map(|c| c.emit_tw4_html(ctx, scope)).collect();
                format!("<div {class_attr}{extra_attrs}>{inner}</div>")
            }
            Self::Columns { classes, children } => {
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 2);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("block"));
                }
                tokens.extend(user_tokens);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                let inner: String = children.iter().map(|c| c.emit_tw4_html(ctx, scope)).collect();
                format!("<div {class_attr}>{inner}</div>")
            }
            Self::InlineBox { content, classes } => {
                let user_tokens = parse_tokens(classes, scope);
                let mut wrap_tokens = vec![String::from("block")];
                for t in &user_tokens {
                    if is_inline_box_wrapper_token(t) {
                        wrap_tokens.push(t.clone());
                    }
                }
                let mut span_tokens = vec![String::from("inline"), String::from("whitespace-nowrap")];
                for t in &user_tokens {
                    if !is_inline_box_span_excluded(t) {
                        span_tokens.push(t.clone());
                    }
                }
                ctx.record_classes(&wrap_tokens);
                ctx.record_classes(&span_tokens);
                let wrap_attr = format_class_attr(&wrap_tokens);
                let span_attr = format_class_attr(&span_tokens);
                let html_lines = content.replace('\n', "<br>");
                format!("<div {wrap_attr}><span {span_attr}>{html_lines}</span></div>")
            }
            Self::Stack { classes, children } => {
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 2);
                if !has_explicit_position(&user_tokens) {
                    tokens.push(String::from("relative"));
                }
                tokens.extend(user_tokens);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                let inner: String = children.iter().map(|c| c.emit_tw4_html(ctx, scope)).collect();
                format!("<div {class_attr}>{inner}</div>")
            }
            Self::Flow { classes, children } => {
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 2);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("flow-root"));
                }
                tokens.extend(user_tokens);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                let inner: String = children.iter().map(|c| c.emit_tw4_html(ctx, scope)).collect();
                format!("<div {class_attr}>{inner}</div>")
            }
            Self::TestImage { classes } | Self::StudioImage { classes } => {
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 2);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("block"));
                }
                tokens.extend(user_tokens);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                let data_url = test_pattern_data_url();
                format!(r#"<img src="{data_url}" {class_attr} />"#)
            }
            Self::FuzzStudioImage { classes } => {
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 2);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("block"));
                }
                tokens.extend(user_tokens);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                let data_url = studio_pattern_data_url();
                format!(r#"<img src="{data_url}" {class_attr} />"#)
            }
            Self::Text { content, classes } | Self::NativeText { content, classes } => {
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 2);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("block"));
                }
                tokens.extend(user_tokens);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                format!("<span {class_attr}>{content}</span>")
            }
            Self::Button { classes, child } | Self::NativeButton { classes, child } => {
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 2);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("inline-flex"));
                }
                tokens.extend(user_tokens);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                let inner = child.emit_tw4_html(ctx, scope);
                format!(r#"<button type="button" {class_attr}>{inner}</button>"#)
            }
            Self::List { classes, children } => {
                let user_tokens = parse_tokens(classes, scope);
                let is_ordered = user_tokens
                    .iter()
                    .any(|t| is_base_token(t) == Some("list-decimal"));
                let tag = if is_ordered { "ol" } else { "ul" };
                let mut tokens = Vec::with_capacity(user_tokens.len() + 2);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("flex"));
                }
                if !has_explicit_flex_dir(&user_tokens) {
                    tokens.push(String::from("flex-col"));
                }
                tokens.extend(user_tokens);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                let inner: String = children.iter().map(|c| c.emit_tw4_html(ctx, scope)).collect();
                format!("<{tag} {class_attr}>{inner}</{tag}>")
            }
            Self::ListItem { content, classes } => {
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 2);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("list-item"));
                }
                tokens.extend(user_tokens);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                format!("<li {class_attr}>{content}</li>")
            }
            Self::ThemeScope { is_dark, child } => {
                ctx.has_dark_class_scope = true;
                let cls = if *is_dark { "dark" } else { "light" };
                let tokens = vec![String::from(cls), String::from("contents")];
                ctx.record_classes(&tokens);
                let inner = child.emit_tw4_html(ctx, scope);
                format!(r#"<div class="{cls} contents">{inner}</div>"#)
            }
            Self::ScopedTheme {
                mode,
                is_dark,
                child,
            } => {
                match mode {
                    IssThemeMode::Class => {
                        ctx.has_dark_class_scope = true;
                    }
                    IssThemeMode::DataAttribute { name, value } => {
                        ctx.data_theme_mode = Some((name, value));
                    }
                    IssThemeMode::System => {}
                }
                let inner = child.emit_tw4_html(ctx, scope);
                ctx.record_classes(&[String::from("contents")]);
                match (mode, is_dark) {
                    (IssThemeMode::Class, Some(true)) => {
                        format!(r#"<div class="dark contents">{inner}</div>"#)
                    }
                    (IssThemeMode::Class, Some(false)) => {
                        format!(r#"<div class="light contents">{inner}</div>"#)
                    }
                    (IssThemeMode::DataAttribute { name, value }, Some(true)) => {
                        let k = name.strip_prefix("data-").unwrap_or(name);
                        format!(r#"<div data-{k}="{value}" class="contents">{inner}</div>"#)
                    }
                    (IssThemeMode::DataAttribute { name, .. }, Some(false)) => {
                        let k = name.strip_prefix("data-").unwrap_or(name);
                        format!(r#"<div data-{k}="light" class="contents">{inner}</div>"#)
                    }
                    _ => inner,
                }
            }
            Self::ThemeTokens { theme, child } => {
                let vars = theme.to_css_vars();
                ctx.record_classes(&[String::from("contents")]);
                let inner = child.emit_tw4_html(ctx, scope);
                format!(r#"<div class="contents" style="{vars}">{inner}</div>"#)
            }
            Self::Table {
                classes,
                caption,
                rows,
            } => {
                let t_tokens = parse_tokens(classes, scope);
                ctx.record_classes(&t_tokens);
                let t_attr = format_class_attr(&t_tokens);
                let mut inner = String::new();
                if let Some((cap_cls, cap_node)) = caption {
                    let cap_tokens = parse_tokens(cap_cls, scope);
                    ctx.record_classes(&cap_tokens);
                    let cap_attr = format_class_attr(&cap_tokens);
                    let cap_html = cap_node.emit_tw4_html(ctx, scope);
                    inner.push_str(&format!("<caption {cap_attr}>{cap_html}</caption>"));
                }
                inner.push_str("<tbody>");
                for r in rows {
                    let r_tokens = parse_tokens(r.classes, scope);
                    ctx.record_classes(&r_tokens);
                    let r_attr = format_class_attr(&r_tokens);
                    inner.push_str(&format!("<tr {r_attr}>"));
                    for c in &r.cells {
                        let c_tokens = parse_tokens(c.classes, scope);
                        ctx.record_classes(&c_tokens);
                        let c_attr = format_class_attr(&c_tokens);
                        let tag = if c.is_header { "th" } else { "td" };
                        let cell_html = c.child.emit_tw4_html(ctx, scope);
                        inner.push_str(&format!("<{tag} {c_attr}>{cell_html}</{tag}>"));
                    }
                    inner.push_str("</tr>");
                }
                inner.push_str("</tbody>");
                format!("<table {t_attr}>{inner}</table>")
            }
            Self::AnimatedBox {
                classes,
                time_secs,
                child,
            } => {
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 2);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("flex"));
                }
                tokens.extend(user_tokens);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                let inner = child
                    .as_deref()
                    .map_or_else(String::new, |c| c.emit_tw4_html(ctx, scope));
                format!(
                    r#"<div {class_attr} style="animation-delay: -{time_secs}s; animation-play-state: paused;">{inner}</div>"#
                )
            }
            Self::TransitionBox {
                from_classes,
                to_classes,
                elapsed_ms,
                child,
            } => {
                ctx.has_transitions = true;
                let from_user = parse_tokens(from_classes, scope);
                let mut from_tokens = Vec::with_capacity(from_user.len() + 2);
                if !has_explicit_display(&from_user) {
                    from_tokens.push(String::from("flex"));
                }
                from_tokens.extend(from_user);
                let to_user = parse_tokens(to_classes, scope);
                let mut to_tokens = Vec::with_capacity(to_user.len() + 2);
                if !has_explicit_display(&to_user) {
                    to_tokens.push(String::from("flex"));
                }
                to_tokens.extend(to_user);
                ctx.record_classes(&from_tokens);
                ctx.record_classes(&to_tokens);
                let from_attr = format_class_attr(&from_tokens);
                let to_joined = escape_html_attr(&to_tokens.join(" "));
                let inner = child
                    .as_deref()
                    .map_or_else(String::new, |c| c.emit_tw4_html(ctx, scope));
                format!(
                    r#"<div {from_attr} data-iss-transition-to="{to_joined}" data-iss-transition-ms="{elapsed_ms}">{inner}</div>"#
                )
            }
            Self::TransitionRow {
                from_classes,
                to_classes,
                elapsed_ms,
                children,
            } => {
                ctx.has_transitions = true;
                let from_user = parse_tokens(from_classes, scope);
                let mut from_tokens = Vec::with_capacity(from_user.len() + 3);
                if !has_explicit_display(&from_user) {
                    from_tokens.push(String::from("flex"));
                }
                if !has_explicit_flex_dir(&from_user) {
                    from_tokens.push(String::from("flex-row"));
                }
                from_tokens.extend(from_user);
                let to_user = parse_tokens(to_classes, scope);
                let mut to_tokens = Vec::with_capacity(to_user.len() + 3);
                if !has_explicit_display(&to_user) {
                    to_tokens.push(String::from("flex"));
                }
                if !has_explicit_flex_dir(&to_user) {
                    to_tokens.push(String::from("flex-row"));
                }
                to_tokens.extend(to_user);
                ctx.record_classes(&from_tokens);
                ctx.record_classes(&to_tokens);
                let from_attr = format_class_attr(&from_tokens);
                let to_joined = escape_html_attr(&to_tokens.join(" "));
                let inner: String = children.iter().map(|c| c.emit_tw4_html(ctx, scope)).collect();
                format!(
                    r#"<div {from_attr} data-iss-transition-to="{to_joined}" data-iss-transition-ms="{elapsed_ms}">{inner}</div>"#
                )
            }
            Self::TransitionText {
                content,
                from_classes,
                to_classes,
                elapsed_ms,
            } => {
                ctx.has_transitions = true;
                let from_user = parse_tokens(from_classes, scope);
                let mut from_tokens = Vec::with_capacity(from_user.len() + 2);
                if !has_explicit_display(&from_user) {
                    from_tokens.push(String::from("block"));
                }
                from_tokens.extend(from_user);
                let to_user = parse_tokens(to_classes, scope);
                let mut to_tokens = Vec::with_capacity(to_user.len() + 2);
                if !has_explicit_display(&to_user) {
                    to_tokens.push(String::from("block"));
                }
                to_tokens.extend(to_user);
                ctx.record_classes(&from_tokens);
                ctx.record_classes(&to_tokens);
                let from_attr = format_class_attr(&from_tokens);
                let to_joined = escape_html_attr(&to_tokens.join(" "));
                format!(
                    r#"<span {from_attr} data-iss-transition-to="{to_joined}" data-iss-transition-ms="{elapsed_ms}">{content}</span>"#
                )
            }
            Self::Svg { scene, classes } => {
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
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 2);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("block"));
                }
                tokens.extend(user_tokens);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                let shapes = scene.shapes_html();
                format!(
                    r#"<svg viewBox="{vx} {vy} {vw} {vh}" stroke-linecap="{cap}" stroke-linejoin="{join}" fill-rule="{rule}" {class_attr}>{shapes}</svg>"#
                )
            }
            Self::ViewportScope { width, child } => {
                ctx.has_viewport_scope = true;
                ctx.record_classes(&[String::from("contents")]);
                let sub = SyntheticScope {
                    viewport_width: Some(*width),
                };
                let inner = child.emit_tw4_html(ctx, Some(&sub));
                format!(r#"<div data-iss-vp class="contents">{inner}</div>"#)
            }
            Self::NativeContainer { classes, child } => {
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 2);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("flex"));
                }
                tokens.extend(user_tokens);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                let inner = child.emit_tw4_html(ctx, scope);
                format!("<div {class_attr}>{inner}</div>")
            }
            Self::NativeCheckbox {
                label,
                checked,
                classes,
            } => {
                let user_tokens = parse_tokens(classes, scope);
                let mut wrap_tokens = vec![String::from("inline-flex"), String::from("items-center")];
                let mut input_tokens = vec![String::from("w-4"), String::from("h-4"), String::from("shrink-0")];
                let uses_accent_current = user_tokens
                    .iter()
                    .any(|t| is_base_token(t) == Some("accent-current"));
                for t in &user_tokens {
                    if is_checkbox_label_token(t) {
                        wrap_tokens.push(t.clone());
                    }
                    if is_checkbox_input_token(t)
                        || (uses_accent_current
                            && is_base_token(t).is_some_and(|b| b.starts_with("text-")))
                    {
                        input_tokens.push(t.clone());
                    }
                }
                if !wrap_tokens.iter().any(|t| is_base_token(t).is_some_and(|b| b.starts_with("gap-"))) {
                    wrap_tokens.push(String::from("gap-2"));
                }
                ctx.record_classes(&wrap_tokens);
                ctx.record_classes(&input_tokens);
                let wrap_attr = format_class_attr(&wrap_tokens);
                let input_attr = format_class_attr(&input_tokens);
                let checked_attr = if *checked { " checked" } else { "" };
                format!(
                    r#"<label {wrap_attr}><input type="checkbox"{checked_attr} {input_attr} /><span>{label}</span></label>"#
                )
            }
            Self::NativeRadio {
                label,
                selected,
                classes,
            } => {
                let user_tokens = parse_tokens(classes, scope);
                let mut wrap_tokens = vec![String::from("inline-flex"), String::from("items-center")];
                let mut input_tokens = vec![String::from("w-4"), String::from("h-4"), String::from("shrink-0")];
                for t in &user_tokens {
                    if is_checkbox_label_token(t) {
                        wrap_tokens.push(t.clone());
                    }
                    if is_checkbox_input_token(t) {
                        input_tokens.push(t.clone());
                    }
                }
                if !wrap_tokens.iter().any(|t| is_base_token(t).is_some_and(|b| b.starts_with("gap-"))) {
                    wrap_tokens.push(String::from("gap-2"));
                }
                ctx.record_classes(&wrap_tokens);
                ctx.record_classes(&input_tokens);
                let wrap_attr = format_class_attr(&wrap_tokens);
                let input_attr = format_class_attr(&input_tokens);
                let checked_attr = if *selected { " checked" } else { "" };
                format!(
                    r#"<label {wrap_attr}><input type="radio"{checked_attr} {input_attr} /><span>{label}</span></label>"#
                )
            }
            Self::NativeSlider {
                value,
                min,
                max,
                classes,
            } => {
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 2);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("block"));
                }
                tokens.extend(user_tokens);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                format!(
                    r#"<input type="range" min="{min}" max="{max}" value="{value}" {class_attr} />"#
                )
            }
            Self::NativeTextInput {
                placeholder,
                value,
                classes,
            } => {
                let user_tokens = parse_tokens(classes, scope);
                let mut tokens = Vec::with_capacity(user_tokens.len() + 4);
                if !has_explicit_display(&user_tokens) {
                    tokens.push(String::from("block"));
                }
                if !has_explicit_appearance(&user_tokens) {
                    tokens.push(String::from("appearance-none"));
                }
                if !has_explicit_outline(&user_tokens) {
                    tokens.push(String::from("outline-none"));
                }
                tokens.extend(user_tokens);
                ctx.record_classes(&tokens);
                let class_attr = format_class_attr(&tokens);
                let ph = escape_html_attr(placeholder);
                let val = escape_html_attr(value);
                format!(r#"<input type="text" placeholder="{ph}" value="{val}" {class_attr} />"#)
            }
            Self::DirScope { dir, child } => {
                ctx.has_dir_scope = true;
                let dir_str = if dir.is_rtl() { "rtl" } else { "ltr" };
                let tokens = vec![
                    String::from("w-full"),
                    String::from("h-full"),
                    String::from("flex"),
                    String::from("flex-col"),
                ];
                ctx.record_classes(&tokens);
                let inner = child.emit_tw4_html(ctx, scope);
                format!(r#"<div dir="{dir_str}" class="w-full h-full flex flex-col">{inner}</div>"#)
            }
            Self::MediaScope {
                width,
                height,
                reduced_motion,
                contrast,
                forced_colors,
                child,
            } => {
                ctx.has_media_scope = true;
                ctx.record_classes(&[String::from("contents")]);
                let mut attrs = String::new();
                if *reduced_motion {
                    attrs.push_str(" data-iss-motion-reduce");
                } else {
                    attrs.push_str(" data-iss-motion-safe");
                }
                match contrast {
                    iss::IssContrast::More => attrs.push_str(" data-iss-contrast-more"),
                    iss::IssContrast::Less => attrs.push_str(" data-iss-contrast-less"),
                    iss::IssContrast::NoPreference => {}
                }
                if *forced_colors {
                    attrs.push_str(" data-iss-forced-colors");
                }
                if *height >= *width {
                    attrs.push_str(" data-iss-portrait");
                } else {
                    attrs.push_str(" data-iss-landscape");
                }
                let inner = child.emit_tw4_html(ctx, scope);
                format!(r#"<div{attrs} class="contents">{inner}</div>"#)
            }
        }
    }

    /// Wraps the rendered fixture HTML in a full deterministic document at `width x height`
    /// styled exclusively by real compiled Tailwind CSS v4 (`tailwindcss@4.x`) and the exact
    /// pinned SIL OFL `Inter`, `Liberation Serif`, and `Liberation Mono` fonts.
    pub fn to_html_document_sized(&self, width: u32, height: u32, is_dark: bool) -> String {
        self.to_html_document_with_bg(width, height, is_dark, CANVAS_BG)
    }

    /// Same as [`Self::to_html_document_sized`] with an explicit root canvas background color
    /// (e.g. `#FFFFFF` for light-canvas parity checks).
    pub fn to_html_document_with_bg(
        &self,
        width: u32,
        height: u32,
        is_dark: bool,
        canvas_bg: iss::IssColor,
    ) -> String {
        let mut ctx = HtmlEmitCtx::new();
        if is_dark {
            ctx.has_dark_class_scope = true;
        }
        let body = self.emit_tw4_html(&mut ctx, None);
        let extra_directives = build_custom_variants_css(&ctx);
        let tw4_css = compile_tailwind_v4(&extra_directives, &ctx.candidates);
        let bg = canvas_bg.to_css();
        let html_class = if is_dark && ctx.data_theme_mode.is_none() {
            r#" class="dark""#
        } else {
            ""
        };
        let transition_script = if ctx.has_transitions {
            TRANSITION_FREEZE_SCRIPT
        } else {
            ""
        };
        format!(
            r#"<!doctype html>
<html lang="en"{html_class}>
<head>
<meta charset="utf-8">
<style>
{PINNED_FONTS_CSS}
{tw4_css}
html, body {{
  width: {width}px;
  height: {height}px;
  overflow: hidden;
  background-color: {bg};
  color: #ffffff;
  font-family: 'Inter', sans-serif;
  font-size: 16px;
  text-rendering: geometricPrecision;
  -webkit-font-smoothing: antialiased;
}}
</style>
</head>
<body>{body}{transition_script}</body>
</html>
"#
        )
    }

    pub fn to_html_document(&self) -> String {
        self.to_html_document_sized(VIEWPORT_WIDTH, VIEWPORT_HEIGHT, false)
    }
}
