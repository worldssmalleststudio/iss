//! Media-scoped (`MediaScope`) HTML serialization and pinned font/keyframe stylesheet constants
//! for [`ParityNode`] fixtures.

use super::ParityNode;

pub(super) const PINNED_FONTS_CSS: &str = r#"@font-face {
  font-family: 'Inter';
  src: url('Inter-Regular.otf') format('opentype');
  font-weight: 400;
  font-style: normal;
}
@font-face {
  font-family: 'Inter';
  src: url('Inter-Medium.otf') format('opentype');
  font-weight: 500;
  font-style: normal;
}
@font-face {
  font-family: 'Inter';
  src: url('Inter-SemiBold.otf') format('opentype');
  font-weight: 600;
  font-style: normal;
}
@font-face {
  font-family: 'Inter';
  src: url('Inter-Bold.otf') format('opentype');
  font-weight: 700;
  font-style: normal;
}
@font-face {
  font-family: 'Liberation Mono';
  src: url('LiberationMono-Regular.ttf') format('truetype');
  font-weight: 400;
  font-style: normal;
}
@font-face {
  font-family: 'Liberation Mono';
  src: url('LiberationMono-Bold.ttf') format('truetype');
  font-weight: 700;
  font-style: normal;
}
@font-face {
  font-family: 'Liberation Mono';
  src: url('LiberationMono-Italic.ttf') format('truetype');
  font-weight: 400;
  font-style: italic;
}
@font-face {
  font-family: 'Liberation Serif';
  src: url('LiberationSerif-Regular.ttf') format('truetype');
  font-weight: 400;
  font-style: normal;
}
@font-face {
  font-family: 'Liberation Serif';
  src: url('LiberationSerif-Bold.ttf') format('truetype');
  font-weight: 700;
  font-style: normal;
}
@font-face {
  font-family: 'Liberation Serif';
  src: url('LiberationSerif-Italic.ttf') format('truetype');
  font-weight: 400;
  font-style: italic;
}
*, *::before, *::after {
  box-sizing: border-box;
  margin: 0;
  padding: 0;
}"#;

pub(super) const BUILTIN_KEYFRAMES_CSS: &str = r#"@keyframes spin {
  to { transform: rotate(360deg); }
}
@keyframes ping {
  75%, 100% { transform: scale(2); opacity: 0; }
}
@keyframes pulse {
  50% { opacity: 0.5; }
}
@keyframes bounce {
  0%, 100% { transform: translateY(-25%); animation-timing-function: cubic-bezier(0.8, 0, 1, 1); }
  50% { transform: none; animation-timing-function: cubic-bezier(0, 0, 0.2, 1); }
}"#;

pub(super) fn render_media_scoped_html(
    node: &ParityNode,
    vp: &iss::ViewportResolveCtx,
    parent_stretch_x: bool,
    parent_stretch_y: bool,
) -> String {
    match node {
        ParityNode::Box { classes, child } => {
            let style = iss_core::parse_classes(classes)
                .expect("valid fixture classes")
                .resolve_viewport(vp);
            let mut css = String::from(
                "display: flex; align-items: flex-start; justify-content: flex-start;",
            );
            if style.effective_width().is_none() && !parent_stretch_x && !style.is_flex_grow() {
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
            let inner = child
                .as_deref()
                .map_or_else(String::new, |c| render_media_scoped_html(c, vp, false, false));
            format!(r#"<div style="{css}">{inner}</div>"#)
        }
        ParityNode::Row { classes, children } => {
            let style = iss_core::parse_classes(classes)
                .expect("valid fixture classes")
                .resolve_viewport(vp);
            let mut css =
                String::from("display: flex; flex-direction: row; align-items: flex-start;");
            if style.effective_width().is_none() && !parent_stretch_x && !style.is_flex_grow() {
                css.push_str(" width: fit-content;");
            }
            let inline = style.to_inline_css();
            if !inline.is_empty() {
                css.push(' ');
                css.push_str(&inline);
                css.push(';');
            }
            let inner: String = children
                .iter()
                .map(|c| render_media_scoped_html(c, vp, false, false))
                .collect();
            format!(r#"<div style="{css}">{inner}</div>"#)
        }
        ParityNode::Col { classes, children } => {
            let style = iss_core::parse_classes(classes)
                .expect("valid fixture classes")
                .resolve_viewport(vp);
            let mut css =
                String::from("display: flex; flex-direction: column; align-items: flex-start;");
            if style.effective_width().is_none() && !parent_stretch_x && !style.is_flex_grow() {
                css.push_str(" width: fit-content;");
            }
            let inline = style.to_inline_css();
            if !inline.is_empty() {
                css.push(' ');
                css.push_str(&inline);
                css.push(';');
            }
            let inner: String = children
                .iter()
                .map(|c| render_media_scoped_html(c, vp, false, false))
                .collect();
            format!(r#"<div style="{css}">{inner}</div>"#)
        }
        ParityNode::Text { content, classes } => {
            let style = iss_core::parse_classes(classes)
                .expect("valid fixture classes")
                .resolve_viewport(vp);
            let mut css = String::from("display: block;");
            let inline = style.to_inline_css();
            if !inline.is_empty() {
                css.push(' ');
                css.push_str(&inline);
                css.push(';');
            }
            format!(r#"<span style="{css}">{content}</span>"#)
        }
        ParityNode::AnimatedBox {
            classes,
            time_secs,
            child,
        } => {
            let style = iss_core::parse_classes(classes)
                .expect("valid fixture classes")
                .resolve_viewport(vp);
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
                .map_or_else(String::new, |c| render_media_scoped_html(c, vp, false, false));
            format!(r#"<div style="{css}">{inner}</div>"#)
        }
        other => other.to_html_ctx(vp.width, vp.is_dark, parent_stretch_x, parent_stretch_y, false),
    }
}
