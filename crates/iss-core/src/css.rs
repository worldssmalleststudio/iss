//! Exact Tailwind CSS v4 inline CSS emitter for 1:1 HTML parity fixtures.

use crate::style::{
    AlignItems, FlexDirection, FontWeight, IssLength, IssStyle, JustifyContent, TextAlign,
};

fn fmt_px(v: f32) -> String {
    if (v - v.round()).abs() < 1e-4 {
        format!("{}px", v.round() as i32)
    } else {
        let s = format!("{v:.3}");
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        format!("{trimmed}px")
    }
}

fn fmt_length(len: IssLength) -> String {
    match len {
        IssLength::Px(px) => fmt_px(px),
        IssLength::Full => String::from("100%"),
        IssLength::Auto => String::from("auto"),
        IssLength::Fraction(n, d) => {
            let pct = (f64::from(n) / f64::from(d)) * 100.0;
            if (pct - pct.round()).abs() < 1e-6 {
                format!("{}%", pct.round() as i32)
            } else {
                format!("{pct:.6}%")
            }
        }
    }
}

impl IssStyle {
    /// Emits exact standard CSS declarations matching Tailwind CSS v4 specifications.
    pub fn to_inline_css(&self) -> String {
        let mut decls: Vec<String> = Vec::new();

        // Flexbox & Alignment
        if self.display_flex || self.flex_direction.is_some() {
            decls.push(String::from("display: flex"));
        }
        if let Some(dir) = self.flex_direction {
            decls.push(match dir {
                FlexDirection::Row => String::from("flex-direction: row"),
                FlexDirection::Col => String::from("flex-direction: column"),
            });
        }
        if let Some(align) = self.align_items {
            decls.push(match align {
                AlignItems::Start => String::from("align-items: flex-start"),
                AlignItems::Center => String::from("align-items: center"),
                AlignItems::End => String::from("align-items: flex-end"),
            });
        }
        if let Some(justify) = self.justify_content {
            decls.push(match justify {
                JustifyContent::Start => String::from("justify-content: flex-start"),
                JustifyContent::Center => String::from("justify-content: center"),
                JustifyContent::End => String::from("justify-content: flex-end"),
                JustifyContent::Between => String::from("justify-content: space-between"),
            });
        }
        if self.flex_grow {
            decls.push(String::from("flex: 1 1 0%"));
        }
        if self.flex_shrink_zero {
            decls.push(String::from("flex-shrink: 0"));
        }

        // Spacing: Padding
        if self.has_padding() {
            let [t, r, b, l] = self.resolved_padding();
            if t == r && r == b && b == l {
                decls.push(format!("padding: {}", fmt_px(t)));
            } else if t == b && l == r {
                decls.push(format!("padding: {} {}", fmt_px(t), fmt_px(r)));
            } else {
                decls.push(format!(
                    "padding: {} {} {} {}",
                    fmt_px(t),
                    fmt_px(r),
                    fmt_px(b),
                    fmt_px(l)
                ));
            }
        }

        // Spacing: Gap
        match (self.gap_x, self.gap_y) {
            (Some(gx), Some(gy)) if (gx - gy).abs() < 1e-4 => {
                decls.push(format!("gap: {}", fmt_px(gx)));
            }
            (gx, gy) => {
                if let Some(x) = gx {
                    decls.push(format!("column-gap: {}", fmt_px(x)));
                }
                if let Some(y) = gy {
                    decls.push(format!("row-gap: {}", fmt_px(y)));
                }
            }
        }

        // Sizing
        if let Some(w) = self.width {
            decls.push(format!("width: {}", fmt_length(w)));
        }
        if let Some(h) = self.height {
            decls.push(format!("height: {}", fmt_length(h)));
        }
        if let Some(min_w) = self.min_width {
            decls.push(format!("min-width: {}", fmt_length(min_w)));
        }
        if let Some(max_w) = self.max_width {
            decls.push(format!(
                "max-width: {}",
                if matches!(max_w, IssLength::Auto) {
                    String::from("none")
                } else {
                    fmt_length(max_w)
                }
            ));
        }
        if let Some(min_h) = self.min_height {
            decls.push(format!("min-height: {}", fmt_length(min_h)));
        }
        if let Some(max_h) = self.max_height {
            decls.push(format!(
                "max-height: {}",
                if matches!(max_h, IssLength::Auto) {
                    String::from("none")
                } else {
                    fmt_length(max_h)
                }
            ));
        }

        // Background & Opacity
        if let Some(bg) = self.bg {
            decls.push(format!("background-color: {}", bg.to_css()));
        }
        if let Some(op) = self.opacity {
            decls.push(format!("opacity: {op}"));
        }

        // Borders & Radius
        if let Some(bw) = self.border_width {
            decls.push(format!("border-width: {}", fmt_px(bw)));
            decls.push(String::from("border-style: solid"));
            let bc = self
                .border_color
                .unwrap_or(crate::color::IssColor::rgba(229, 231, 235, 255));
            decls.push(format!("border-color: {}", bc.to_css()));
        } else if let Some(bc) = self.border_color {
            decls.push(format!("border-color: {}", bc.to_css()));
        }

        if let Some(r) = self.border_radius {
            decls.push(format!("border-radius: {}", fmt_px(r)));
        }

        // Typography
        if let Some(sz) = self.font_size {
            decls.push(format!("font-size: {}", fmt_px(sz)));
        }
        if let Some(fw) = self.font_weight {
            decls.push(match fw {
                FontWeight::Normal => String::from("font-weight: 400"),
                FontWeight::Medium => String::from("font-weight: 500"),
                FontWeight::Semibold => String::from("font-weight: 600"),
                FontWeight::Bold => String::from("font-weight: 700"),
            });
        }
        if let Some(tc) = self.text_color {
            decls.push(format!("color: {}", tc.to_css()));
        }
        if let Some(ta) = self.text_align {
            decls.push(match ta {
                TextAlign::Left => String::from("text-align: left"),
                TextAlign::Center => String::from("text-align: center"),
                TextAlign::Right => String::from("text-align: right"),
            });
        }

        // Shadow
        if let Some(sh) = self.shadow {
            decls.push(format!("box-shadow: {}", sh.to_css()));
        }

        decls.join("; ")
    }
}
