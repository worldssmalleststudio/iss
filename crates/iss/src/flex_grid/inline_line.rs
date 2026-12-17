//! CSS 2.2 Section 10.8 line-box vertical alignment for inline formatting context rows.
//!
//! A non-flex (`block` / `inline-block` / `flow-root`) row whose children are inline-level boxes
//! establishes an inline formatting context: its children share one line box whose root inline
//! box (the "strut") carries the row's own font and `line-height`. Every inline-level child is
//! positioned by `vertical-align` relative to the strut baseline, and the line box grows to
//! enclose every aligned box (CSS 2.2 Section 10.8.1, CSS Inline Layout 3 Section 4).

use iss_core::VerticalAlign;

use crate::typography::shaper::{blink_baseline_y, SANS_ASCENT_RATIO, SANS_DESCENT_RATIO};

/// Inter / standard sans-serif OS/2 `sxHeight / unitsPerEm` (`1536 / 2816`), the x-height Blink
/// reads from the primary font for `vertical-align: middle`.
const SANS_X_HEIGHT_RATIO: f32 = 1536.0 / 2816.0;

/// Typography of the inline formatting context root (its font size and `line-height`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LineBoxStrut {
    pub(crate) font_size: f32,
    pub(crate) line_height: f32,
    /// Baseline offset from the top of the root inline box (Blink half-leading rounding).
    pub(crate) baseline: f32,
    /// Rounded ascent / descent of the root font (its content area around the baseline).
    pub(crate) ascent: f32,
    pub(crate) descent: f32,
    pub(crate) x_height: f32,
}

impl LineBoxStrut {
    pub(crate) fn new(font_size: f32, line_height: f32) -> Self {
        let ascent = font_size * SANS_ASCENT_RATIO;
        let descent = font_size * SANS_DESCENT_RATIO;
        Self {
            font_size,
            line_height,
            baseline: blink_baseline_y(line_height, ascent, descent),
            ascent: ascent.round(),
            descent: descent.ceil(),
            x_height: font_size * SANS_X_HEIGHT_RATIO,
        }
    }
}

/// One inline-level box in the line: its margin-box height, baseline offset from its top, and
/// its `vertical-align` (`None` is the initial `baseline`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LineBoxItem {
    pub(crate) height: f32,
    pub(crate) baseline: f32,
    pub(crate) align: Option<VerticalAlign>,
}

/// Aligns `items` in one line box, returning the line box height and each item's top offset
/// from the line box top.
pub(crate) fn align_line_box(strut: &LineBoxStrut, items: &[LineBoxItem]) -> (f32, Vec<f32>) {
    // Offsets are measured relative to the strut baseline (positive is downward).
    let mut min_top = -strut.baseline;
    let mut max_bottom = strut.line_height - strut.baseline;
    let mut rel: Vec<Option<f32>> = Vec::with_capacity(items.len());
    for it in items {
        let top = match it.align.unwrap_or(VerticalAlign::Baseline) {
            VerticalAlign::Baseline => Some(-it.baseline),
            // Blink `InlineBoxState::ComputeVerticalAlign`: `sub` lowers the baseline by
            // `font-size / 5 + 1`, `super` raises it by `font-size / 3 + 1` (parent font size).
            VerticalAlign::Sub => Some(-it.baseline + strut.font_size / 5.0 + 1.0),
            VerticalAlign::Super => Some(-it.baseline - (strut.font_size / 3.0 + 1.0)),
            VerticalAlign::Px(raise) => Some(-it.baseline - raise),
            // Box midpoint on the parent baseline raised by half the parent x-height.
            VerticalAlign::Middle => Some(-strut.x_height * 0.5 - it.height * 0.5),
            // Box top / bottom on the parent content area top / bottom.
            VerticalAlign::TextTop => Some(-strut.ascent),
            VerticalAlign::TextBottom => Some(strut.descent - it.height),
            VerticalAlign::Top | VerticalAlign::Bottom => None,
        };
        if let Some(t) = top {
            min_top = min_top.min(t);
            max_bottom = max_bottom.max(t + it.height);
        }
        rel.push(top);
    }
    let mut line_h = max_bottom - min_top;
    let mut baseline_y = -min_top;
    // `top` / `bottom` boxes are aligned against the line box after every baseline-relative box.
    // A taller `bottom` box pushes the baseline group down; a taller `top` box only grows the
    // line. Both are reduced over all items first so the result never depends on DOM order.
    let mut max_top_h = 0.0_f32;
    let mut max_bottom_h = 0.0_f32;
    for it in items {
        match it.align {
            Some(VerticalAlign::Top) => max_top_h = max_top_h.max(it.height),
            Some(VerticalAlign::Bottom) => max_bottom_h = max_bottom_h.max(it.height),
            _ => {}
        }
    }
    if max_bottom_h > line_h {
        baseline_y += max_bottom_h - line_h;
        line_h = max_bottom_h;
    }
    line_h = line_h.max(max_top_h);
    let tops = items
        .iter()
        .zip(rel)
        .map(|(it, r)| match (it.align, r) {
            (_, Some(t)) => baseline_y + t,
            (Some(VerticalAlign::Bottom), None) => line_h - it.height,
            _ => 0.0,
        })
        .collect();
    (line_h, tops)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(height: f32, baseline: f32, align: VerticalAlign) -> LineBoxItem {
        LineBoxItem {
            height,
            baseline,
            align: Some(align),
        }
    }

    #[test]
    fn strut_centers_the_baseline_in_tall_line_heights() {
        let s = LineBoxStrut::new(14.0, 46.0);
        // 14px Inter: ascent 14, descent 4, half-leading floor(28 / 2) = 14.
        assert_eq!(s.baseline, 28.0);
        let (h, tops) = align_line_box(&s, &[item(20.0, 20.0, VerticalAlign::Baseline)]);
        assert_eq!(h, 46.0);
        assert_eq!(tops, vec![8.0]);
    }

    #[test]
    fn keywords_follow_css_2_2_section_10_8() {
        let s = LineBoxStrut::new(16.0, 46.0);
        let b = s.baseline;
        let items = [
            item(12.0, 12.0, VerticalAlign::Top),
            item(12.0, 12.0, VerticalAlign::Bottom),
            item(12.0, 12.0, VerticalAlign::TextTop),
            item(12.0, 12.0, VerticalAlign::TextBottom),
            item(12.0, 9.0, VerticalAlign::Sub),
            item(12.0, 9.0, VerticalAlign::Super),
            item(12.0, 12.0, VerticalAlign::Px(6.0)),
        ];
        let (h, tops) = align_line_box(&s, &items);
        assert_eq!(h, 46.0);
        assert_eq!(tops[0], 0.0);
        assert_eq!(tops[1], 34.0);
        assert_eq!(tops[2], b - 16.0);
        assert_eq!(tops[3], b + 4.0 - 12.0);
        assert!((tops[4] - (b - 9.0 + 16.0 / 5.0 + 1.0)).abs() < 1e-4);
        assert!((tops[5] - (b - 9.0 - (16.0 / 3.0 + 1.0))).abs() < 1e-4);
        assert_eq!(tops[6], b - 18.0);
    }

    #[test]
    fn tall_boxes_grow_the_line_box() {
        let s = LineBoxStrut::new(12.0, 18.0);
        let (h, tops) = align_line_box(
            &s,
            &[
                item(40.0, 40.0, VerticalAlign::Baseline),
                item(10.0, 10.0, VerticalAlign::Top),
            ],
        );
        assert_eq!(h, 40.0 + (18.0 - s.baseline));
        assert_eq!(tops, vec![0.0, 0.0]);
        let (h2, tops2) = align_line_box(&s, &[item(60.0, 60.0, VerticalAlign::Bottom)]);
        assert_eq!(h2, 60.0);
        assert_eq!(tops2, vec![0.0]);
    }

    #[test]
    fn q2_top_and_bottom_alignment_is_dom_order_independent() {
        let s = LineBoxStrut::new(12.0, 18.0);
        let top = item(40.0, 40.0, VerticalAlign::Top);
        let bottom = item(30.0, 30.0, VerticalAlign::Bottom);
        let base = item(10.0, 10.0, VerticalAlign::Baseline);
        let (h_a, tops_a) = align_line_box(&s, &[top, bottom, base]);
        let (h_b, tops_b) = align_line_box(&s, &[bottom, top, base]);
        assert_eq!(h_a, h_b, "line height must not depend on Top/Bottom order");
        assert_eq!(tops_a[2], tops_b[2], "baseline group shift must not depend on order");
        assert_eq!(tops_a[0], tops_b[1], "top box offset");
        assert_eq!(tops_a[1], tops_b[0], "bottom box offset");
    }
}
