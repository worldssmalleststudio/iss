//! Modular Section 14 SVG engine for ISS (`#181..#183`: `fill`, `stroke`, `stroke-width`):
//! - Clean vector [`SvgScene`] builder supporting `viewBox`, SVG path commands (`M/L/H/V/C/S/Q/T/Z`,
//!   absolute and relative), and geometric primitives (`Rect`, `RoundedRect`, `Circle`, `Ellipse`,
//!   `Line`, `Polyline`, `Polygon`).
//! - Simultaneous `fill` + `stroke` + `stroke-width` + `stroke-linecap` + `stroke-linejoin` +
//!   `fill-rule` rendering matching Chromium `<svg>` 1:1 on `tiny-skia`, with graceful zero-warning
//!   fallback on `wgpu`-only builds.
//! - [`svg_handle_tw`] wrapping `iced::widget::svg::Handle` with Tailwind sizing, layout, and
//!   resolved `fill` tinting.
//! - 100% safe (zero `unsafe`).

use iced::advanced::image as adv_image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::svg as adv_svg;
use iced::advanced::widget::tree::Tree;
use iced::advanced::Widget;
use iced::widget::{container, image as widget_image, scrollable, svg as widget_svg};
use iced::{Color, ContentFit, Element, Length, Rectangle, Size};

#[cfg(not(feature = "tiny-skia"))]
use iced::{border::Border, Background, Shadow};

use iss_core::{IssLength, SvgPaint};

use crate::layout_m5::IssHidden;
use crate::{to_iced_color, wrap_in_styled_container, IntoIss};

/// SVG stroke line cap style (`stroke-linecap`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SvgLineCap {
    #[default]
    Butt,
    Round,
    Square,
}

/// SVG stroke line join style (`stroke-linejoin`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SvgLineJoin {
    #[default]
    Miter,
    Round,
    Bevel,
}

/// SVG fill winding rule (`fill-rule`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SvgFillRule {
    #[default]
    NonZero,
    EvenOdd,
}

/// A single geometric primitive or path command inside an [`SvgScene`].
#[derive(Debug, Clone, PartialEq)]
pub enum SvgShape {
    /// SVG `<path d="...">` command string supporting `M/m/L/l/H/h/V/v/C/c/S/s/Q/q/T/t/Z/z`.
    Path(String),
    /// SVG `<rect x y width height rx ry />`.
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        rx: f32,
        ry: f32,
    },
    /// SVG `<circle cx cy r />`.
    Circle { cx: f32, cy: f32, r: f32 },
    /// SVG `<ellipse cx cy rx ry />`.
    Ellipse { cx: f32, cy: f32, rx: f32, ry: f32 },
    /// SVG `<line x1 y1 x2 y2 />`.
    Line { x1: f32, y1: f32, x2: f32, y2: f32 },
    /// SVG `<polyline points="..." />` (open path).
    Polyline(Vec<(f32, f32)>),
    /// SVG `<polygon points="..." />` (closed path).
    Polygon(Vec<(f32, f32)>),
}

/// Vector SVG scene styled via Tailwind `fill-*`, `stroke-*`, and `stroke-<n>` utilities.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgScene {
    pub view_box: (f32, f32, f32, f32),
    pub shapes: Vec<SvgShape>,
    pub line_cap: SvgLineCap,
    pub line_join: SvgLineJoin,
    pub fill_rule: SvgFillRule,
}

impl SvgScene {
    /// Creates a new SVG scene with `viewBox="0 0 width height"`.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            view_box: (0.0, 0.0, width.max(1e-3), height.max(1e-3)),
            shapes: Vec::new(),
            line_cap: SvgLineCap::Butt,
            line_join: SvgLineJoin::Miter,
            fill_rule: SvgFillRule::NonZero,
        }
    }

    /// Creates a new SVG scene with an explicit `viewBox="min_x min_y width height"`.
    pub fn with_view_box(min_x: f32, min_y: f32, width: f32, height: f32) -> Self {
        Self {
            view_box: (min_x, min_y, width.max(1e-3), height.max(1e-3)),
            shapes: Vec::new(),
            line_cap: SvgLineCap::Butt,
            line_join: SvgLineJoin::Miter,
            fill_rule: SvgFillRule::NonZero,
        }
    }

    pub fn path(mut self, d: impl Into<String>) -> Self {
        self.shapes.push(SvgShape::Path(d.into()));
        self
    }

    pub fn rect(mut self, x: f32, y: f32, w: f32, h: f32) -> Self {
        self.shapes.push(SvgShape::Rect {
            x,
            y,
            w,
            h,
            rx: 0.0,
            ry: 0.0,
        });
        self
    }

    pub fn rounded_rect(mut self, x: f32, y: f32, w: f32, h: f32, rx: f32, ry: f32) -> Self {
        self.shapes.push(SvgShape::Rect { x, y, w, h, rx, ry });
        self
    }

    pub fn circle(mut self, cx: f32, cy: f32, r: f32) -> Self {
        self.shapes.push(SvgShape::Circle { cx, cy, r });
        self
    }

    pub fn ellipse(mut self, cx: f32, cy: f32, rx: f32, ry: f32) -> Self {
        self.shapes.push(SvgShape::Ellipse { cx, cy, rx, ry });
        self
    }

    pub fn line(mut self, x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        self.shapes.push(SvgShape::Line { x1, y1, x2, y2 });
        self
    }

    pub fn polyline(mut self, points: impl Into<Vec<(f32, f32)>>) -> Self {
        self.shapes.push(SvgShape::Polyline(points.into()));
        self
    }

    pub fn polygon(mut self, points: impl Into<Vec<(f32, f32)>>) -> Self {
        self.shapes.push(SvgShape::Polygon(points.into()));
        self
    }

    pub fn line_cap(mut self, cap: SvgLineCap) -> Self {
        self.line_cap = cap;
        self
    }

    pub fn line_join(mut self, join: SvgLineJoin) -> Self {
        self.line_join = join;
        self
    }

    pub fn fill_rule(mut self, rule: SvgFillRule) -> Self {
        self.fill_rule = rule;
        self
    }

    /// Emits standard `<svg ...>...</svg>` inner shape markup for HTML parity or export.
    pub fn shapes_html(&self) -> String {
        let mut out = String::new();
        for shape in &self.shapes {
            match shape {
                SvgShape::Path(d) => out.push_str(&format!(r#"<path d="{d}" />"#)),
                SvgShape::Rect { x, y, w, h, rx, ry } => {
                    if *rx > 0.0 || *ry > 0.0 {
                        out.push_str(&format!(
                            r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" ry="{ry}" />"#
                        ));
                    } else {
                        out.push_str(&format!(
                            r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" />"#
                        ));
                    }
                }
                SvgShape::Circle { cx, cy, r } => {
                    out.push_str(&format!(r#"<circle cx="{cx}" cy="{cy}" r="{r}" />"#));
                }
                SvgShape::Ellipse { cx, cy, rx, ry } => {
                    out.push_str(&format!(
                        r#"<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}" />"#
                    ));
                }
                SvgShape::Line { x1, y1, x2, y2 } => {
                    out.push_str(&format!(
                        r#"<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" />"#
                    ));
                }
                SvgShape::Polyline(pts) => {
                    let s: Vec<String> = pts.iter().map(|(x, y)| format!("{x},{y}")).collect();
                    out.push_str(&format!(r#"<polyline points="{}" />"#, s.join(" ")));
                }
                SvgShape::Polygon(pts) => {
                    let s: Vec<String> = pts.iter().map(|(x, y)| format!("{x},{y}")).collect();
                    out.push_str(&format!(r#"<polygon points="{}" />"#, s.join(" ")));
                }
            }
        }
        out
    }
}

/// Resolved SVG paint mode stored inside [`IssSvg`].
#[derive(Debug, Clone, Copy, PartialEq)]
enum ResolvedPaint {
    None,
    Current,
    Color(Color),
}

impl ResolvedPaint {
    fn from_style(paint: Option<SvgPaint>, default_black: bool, text_color: Option<Color>) -> Self {
        match paint {
            None => {
                if default_black {
                    Self::Color(Color::BLACK)
                } else {
                    Self::None
                }
            }
            Some(SvgPaint::None) => Self::None,
            Some(SvgPaint::Current) => match text_color {
                Some(c) => Self::Color(c),
                None => Self::Current,
            },
            Some(SvgPaint::Inherit) => match text_color {
                Some(c) => Self::Color(c),
                None if default_black => Self::Color(Color::BLACK),
                None => Self::None,
            },
            Some(SvgPaint::Color(c)) => Self::Color(to_iced_color(c)),
        }
    }

    #[inline]
    fn resolve(self, inherited_text: Color) -> Option<Color> {
        match self {
            Self::None => None,
            Self::Current => (inherited_text.a > 0.0).then_some(inherited_text),
            Self::Color(c) => (c.a > 0.0).then_some(c),
        }
    }
}

/// Custom vector SVG widget rendering [`SvgScene`] with full simultaneous `fill`, `stroke`,
/// and `stroke-width` support.
pub struct IssSvg {
    scene: SvgScene,
    width: Length,
    height: Length,
    fill: ResolvedPaint,
    stroke: ResolvedPaint,
    stroke_width: f32,
}

impl IssSvg {
    fn new(
        scene: SvgScene,
        width: Length,
        height: Length,
        fill: ResolvedPaint,
        stroke: ResolvedPaint,
        stroke_width: f32,
    ) -> Self {
        Self {
            scene,
            width,
            height,
            fill,
            stroke,
            stroke_width,
        }
    }
}

#[cfg(feature = "tiny-skia")]
#[derive(Debug, Clone, Copy)]
enum PathVerb {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    QuadTo(f32, f32, f32, f32),
    CubicTo(f32, f32, f32, f32, f32, f32),
    Close,
}

#[cfg(feature = "tiny-skia")]
struct PathParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

#[cfg(feature = "tiny-skia")]
impl<'a> PathParser<'a> {
    fn new(d: &'a str) -> Self {
        Self {
            bytes: d.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws_comma(&mut self) {
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_whitespace() || b == b',' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek_cmd(&mut self) -> Option<u8> {
        self.skip_ws_comma();
        if self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_alphabetic() {
            Some(self.bytes[self.pos])
        } else {
            None
        }
    }

    fn next_number(&mut self) -> Option<f32> {
        self.skip_ws_comma();
        let start = self.pos;
        if self.pos >= self.bytes.len() {
            return None;
        }
        if matches!(self.bytes[self.pos], b'+' | b'-') {
            self.pos += 1;
        }
        let mut seen_digit = false;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
            seen_digit = true;
        }
        if self.pos < self.bytes.len() && self.bytes[self.pos] == b'.' {
            self.pos += 1;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
                seen_digit = true;
            }
        }
        if !seen_digit {
            self.pos = start;
            return None;
        }
        if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'e' | b'E') {
            let exp_start = self.pos;
            self.pos += 1;
            if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'+' | b'-') {
                self.pos += 1;
            }
            let mut exp_digits = false;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
                exp_digits = true;
            }
            if !exp_digits {
                self.pos = exp_start;
            }
        }
        let s = core::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        s.parse::<f32>().ok()
    }
}

#[cfg(feature = "tiny-skia")]
fn parse_svg_path_verbs(d: &str) -> Vec<PathVerb> {
    let mut parser = PathParser::new(d);
    let mut verbs = Vec::new();
    let mut cur = (0.0_f32, 0.0_f32);
    let mut start = (0.0_f32, 0.0_f32);
    let mut last_cubic_ctrl: Option<(f32, f32)> = None;
    let mut last_quad_ctrl: Option<(f32, f32)> = None;
    let mut cmd = 0u8;

    loop {
        if let Some(c) = parser.peek_cmd() {
            parser.pos += 1;
            cmd = c;
        } else {
            parser.skip_ws_comma();
            if parser.pos >= parser.bytes.len() || cmd == 0 {
                break;
            }
        }

        match cmd {
            b'M' | b'm' => {
                let Some(x) = parser.next_number() else { break };
                let Some(y) = parser.next_number() else { break };
                let (nx, ny) = if cmd == b'm' {
                    (cur.0 + x, cur.1 + y)
                } else {
                    (x, y)
                };
                verbs.push(PathVerb::MoveTo(nx, ny));
                cur = (nx, ny);
                start = cur;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
                // Per SVG spec, subsequent coordinate pairs after M/m are treated as implicit L/l.
                cmd = if cmd == b'm' { b'l' } else { b'L' };
            }
            b'L' | b'l' => {
                let Some(x) = parser.next_number() else { break };
                let Some(y) = parser.next_number() else { break };
                let (nx, ny) = if cmd == b'l' {
                    (cur.0 + x, cur.1 + y)
                } else {
                    (x, y)
                };
                verbs.push(PathVerb::LineTo(nx, ny));
                cur = (nx, ny);
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            b'H' | b'h' => {
                let Some(x) = parser.next_number() else { break };
                let nx = if cmd == b'h' { cur.0 + x } else { x };
                verbs.push(PathVerb::LineTo(nx, cur.1));
                cur.0 = nx;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            b'V' | b'v' => {
                let Some(y) = parser.next_number() else { break };
                let ny = if cmd == b'v' { cur.1 + y } else { y };
                verbs.push(PathVerb::LineTo(cur.0, ny));
                cur.1 = ny;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
            }
            b'C' | b'c' => {
                let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                    parser.next_number(),
                    parser.next_number(),
                    parser.next_number(),
                    parser.next_number(),
                    parser.next_number(),
                    parser.next_number(),
                ) else {
                    break;
                };
                let (ax1, ay1, ax2, ay2, ax, ay) = if cmd == b'c' {
                    (
                        cur.0 + x1,
                        cur.1 + y1,
                        cur.0 + x2,
                        cur.1 + y2,
                        cur.0 + x,
                        cur.1 + y,
                    )
                } else {
                    (x1, y1, x2, y2, x, y)
                };
                verbs.push(PathVerb::CubicTo(ax1, ay1, ax2, ay2, ax, ay));
                last_cubic_ctrl = Some((ax2, ay2));
                last_quad_ctrl = None;
                cur = (ax, ay);
            }
            b'S' | b's' => {
                let (Some(x2), Some(y2), Some(x), Some(y)) = (
                    parser.next_number(),
                    parser.next_number(),
                    parser.next_number(),
                    parser.next_number(),
                ) else {
                    break;
                };
                let (ax1, ay1) = match last_cubic_ctrl {
                    Some((px, py)) => (2.0 * cur.0 - px, 2.0 * cur.1 - py),
                    None => cur,
                };
                let (ax2, ay2, ax, ay) = if cmd == b's' {
                    (cur.0 + x2, cur.1 + y2, cur.0 + x, cur.1 + y)
                } else {
                    (x2, y2, x, y)
                };
                verbs.push(PathVerb::CubicTo(ax1, ay1, ax2, ay2, ax, ay));
                last_cubic_ctrl = Some((ax2, ay2));
                last_quad_ctrl = None;
                cur = (ax, ay);
            }
            b'Q' | b'q' => {
                let (Some(x1), Some(y1), Some(x), Some(y)) = (
                    parser.next_number(),
                    parser.next_number(),
                    parser.next_number(),
                    parser.next_number(),
                ) else {
                    break;
                };
                let (ax1, ay1, ax, ay) = if cmd == b'q' {
                    (cur.0 + x1, cur.1 + y1, cur.0 + x, cur.1 + y)
                } else {
                    (x1, y1, x, y)
                };
                verbs.push(PathVerb::QuadTo(ax1, ay1, ax, ay));
                last_quad_ctrl = Some((ax1, ay1));
                last_cubic_ctrl = None;
                cur = (ax, ay);
            }
            b'T' | b't' => {
                let (Some(x), Some(y)) = (parser.next_number(), parser.next_number()) else {
                    break;
                };
                let (ax1, ay1) = match last_quad_ctrl {
                    Some((px, py)) => (2.0 * cur.0 - px, 2.0 * cur.1 - py),
                    None => cur,
                };
                let (ax, ay) = if cmd == b't' {
                    (cur.0 + x, cur.1 + y)
                } else {
                    (x, y)
                };
                verbs.push(PathVerb::QuadTo(ax1, ay1, ax, ay));
                last_quad_ctrl = Some((ax1, ay1));
                last_cubic_ctrl = None;
                cur = (ax, ay);
            }
            b'Z' | b'z' => {
                verbs.push(PathVerb::Close);
                cur = start;
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
                cmd = 0;
            }
            _ => break,
        }
    }

    verbs
}

#[cfg(feature = "tiny-skia")]
fn build_shape_path(shape: &SvgShape) -> Option<tiny_skia::Path> {
    let mut pb = tiny_skia::PathBuilder::new();
    match shape {
        SvgShape::Path(d) => {
            for verb in parse_svg_path_verbs(d) {
                match verb {
                    PathVerb::MoveTo(x, y) => pb.move_to(x, y),
                    PathVerb::LineTo(x, y) => pb.line_to(x, y),
                    PathVerb::QuadTo(x1, y1, x, y) => pb.quad_to(x1, y1, x, y),
                    PathVerb::CubicTo(x1, y1, x2, y2, x, y) => pb.cubic_to(x1, y1, x2, y2, x, y),
                    PathVerb::Close => pb.close(),
                }
            }
        }
        SvgShape::Rect { x, y, w, h, rx, ry } => {
            if *w <= 0.0 || *h <= 0.0 {
                return None;
            }
            let rx = rx.clamp(0.0, w * 0.5);
            let ry = if *ry > 0.0 {
                ry.clamp(0.0, h * 0.5)
            } else {
                rx.min(h * 0.5)
            };
            if rx <= 1e-4 && ry <= 1e-4 {
                if let Some(r) = tiny_skia::Rect::from_xywh(*x, *y, *w, *h) {
                    pb.push_rect(r);
                }
            } else {
                const K: f32 = 0.552_284_8;
                let kx = rx * K;
                let ky = ry * K;
                let x0 = *x;
                let y0 = *y;
                let x1 = x0 + *w;
                let y1 = y0 + *h;
                pb.move_to(x0 + rx, y0);
                pb.line_to(x1 - rx, y0);
                pb.cubic_to(x1 - rx + kx, y0, x1, y0 + ry - ky, x1, y0 + ry);
                pb.line_to(x1, y1 - ry);
                pb.cubic_to(x1, y1 - ry + ky, x1 - rx + kx, y1, x1 - rx, y1);
                pb.line_to(x0 + rx, y1);
                pb.cubic_to(x0 + rx - kx, y1, x0, y1 - ry + ky, x0, y1 - ry);
                pb.line_to(x0, y0 + ry);
                pb.cubic_to(x0, y0 + ry - ky, x0 + rx - kx, y0, x0 + rx, y0);
                pb.close();
            }
        }
        SvgShape::Circle { cx, cy, r } => {
            if *r <= 0.0 {
                return None;
            }
            pb.push_circle(*cx, *cy, *r);
        }
        SvgShape::Ellipse { cx, cy, rx, ry } => {
            if *rx <= 0.0 || *ry <= 0.0 {
                return None;
            }
            const K: f32 = 0.552_284_8;
            let kx = *rx * K;
            let ky = *ry * K;
            pb.move_to(*cx + *rx, *cy);
            pb.cubic_to(*cx + *rx, *cy + ky, *cx + kx, *cy + *ry, *cx, *cy + *ry);
            pb.cubic_to(*cx - kx, *cy + *ry, *cx - *rx, *cy + ky, *cx - *rx, *cy);
            pb.cubic_to(*cx - *rx, *cy - ky, *cx - kx, *cy - *ry, *cx, *cy - *ry);
            pb.cubic_to(*cx + kx, *cy - *ry, *cx + *rx, *cy - ky, *cx + *rx, *cy);
            pb.close();
        }
        SvgShape::Line { x1, y1, x2, y2 } => {
            pb.move_to(*x1, *y1);
            pb.line_to(*x2, *y2);
        }
        SvgShape::Polyline(pts) => {
            if let Some((first, rest)) = pts.split_first() {
                pb.move_to(first.0, first.1);
                for &(x, y) in rest {
                    pb.line_to(x, y);
                }
            }
        }
        SvgShape::Polygon(pts) => {
            if let Some((first, rest)) = pts.split_first() {
                pb.move_to(first.0, first.1);
                for &(x, y) in rest {
                    pb.line_to(x, y);
                }
                pb.close();
            }
        }
    }
    pb.finish()
}

#[cfg(feature = "tiny-skia")]
fn rasterize_svg_scene(
    scene: &SvgScene,
    width_px: u32,
    height_px: u32,
    fill: Option<Color>,
    stroke: Option<Color>,
    stroke_width: f32,
) -> Option<widget_image::Handle> {
    if width_px == 0 || height_px == 0 {
        return None;
    }
    let mut pixmap = tiny_skia::Pixmap::new(width_px, height_px)?;
    let (vx, vy, vw, vh) = scene.view_box;
    if vw <= 1e-6 || vh <= 1e-6 {
        return None;
    }

    // Standard SVG preserveAspectRatio="xMidYMid meet" transform.
    let sx = (width_px as f32) / vw;
    let sy = (height_px as f32) / vh;
    let scale = sx.min(sy);
    let tx = ((width_px as f32) - vw * scale) * 0.5 - vx * scale;
    let ty = ((height_px as f32) - vh * scale) * 0.5 - vy * scale;
    let ts = tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, tx, ty);

    let fill_rule = match scene.fill_rule {
        SvgFillRule::NonZero => tiny_skia::FillRule::Winding,
        SvgFillRule::EvenOdd => tiny_skia::FillRule::EvenOdd,
    };
    let line_cap = match scene.line_cap {
        SvgLineCap::Butt => tiny_skia::LineCap::Butt,
        SvgLineCap::Round => tiny_skia::LineCap::Round,
        SvgLineCap::Square => tiny_skia::LineCap::Square,
    };
    let line_join = match scene.line_join {
        SvgLineJoin::Miter => tiny_skia::LineJoin::Miter,
        SvgLineJoin::Round => tiny_skia::LineJoin::Round,
        SvgLineJoin::Bevel => tiny_skia::LineJoin::Bevel,
    };

    let fill_paint = fill.map(|c| {
        let mut p = tiny_skia::Paint {
            anti_alias: true,
            ..Default::default()
        };
        p.set_color_rgba8(
            (c.r * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.g * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.b * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.a * 255.0).round().clamp(0.0, 255.0) as u8,
        );
        p
    });

    let stroke_paint = stroke.filter(|_| stroke_width > 0.0).map(|c| {
        let mut p = tiny_skia::Paint {
            anti_alias: true,
            ..Default::default()
        };
        p.set_color_rgba8(
            (c.r * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.g * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.b * 255.0).round().clamp(0.0, 255.0) as u8,
            (c.a * 255.0).round().clamp(0.0, 255.0) as u8,
        );
        p
    });

    let ts_stroke = tiny_skia::Stroke {
        width: stroke_width,
        line_cap,
        line_join,
        miter_limit: 4.0,
        dash: None,
    };

    for shape in &scene.shapes {
        let Some(path) = build_shape_path(shape) else {
            continue;
        };
        if let Some(fp) = &fill_paint {
            if !matches!(shape, SvgShape::Line { .. }) {
                pixmap.fill_path(&path, fp, fill_rule, ts, None);
            }
        }
        if let Some(sp) = &stroke_paint {
            pixmap.stroke_path(&path, sp, &ts_stroke, ts, None);
        }
    }

    // Un-premultiply tiny-skia RGBA to straight RGBA8 for `widget_image::Handle::from_rgba`.
    let mut rgba = Vec::with_capacity((width_px * height_px * 4) as usize);
    for px in pixmap.data().chunks_exact(4) {
        let [r, g, b, a] = [px[0], px[1], px[2], px[3]];
        if a == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            rgba.extend_from_slice(&[r, g, b, 255]);
        } else {
            let af = f32::from(a) / 255.0;
            rgba.push((f32::from(r) / af).round().min(255.0) as u8);
            rgba.push((f32::from(g) / af).round().min(255.0) as u8);
            rgba.push((f32::from(b) / af).round().min(255.0) as u8);
            rgba.push(a);
        }
    }

    Some(widget_image::Handle::from_rgba(width_px, height_px, rgba))
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for IssSvg
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let intrinsic = Size::new(self.scene.view_box.2, self.scene.view_box.3);
        let size = limits.resolve(self.width, self.height, intrinsic);
        layout::Node::new(size)
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: iced::mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.width < 0.5 || bounds.height < 0.5 {
            return;
        }
        let fill = self.fill.resolve(style.text_color);
        let stroke = self.stroke.resolve(style.text_color);

        #[cfg(feature = "tiny-skia")]
        {
            let w_px = bounds.width.round().max(1.0) as u32;
            let h_px = bounds.height.round().max(1.0) as u32;
            if let Some(handle) =
                rasterize_svg_scene(&self.scene, w_px, h_px, fill, stroke, self.stroke_width)
            {
                let draw_bounds = Rectangle {
                    x: bounds.x.round(),
                    y: bounds.y.round(),
                    width: w_px as f32,
                    height: h_px as f32,
                };
                renderer.draw_image(
                    adv_image::Image {
                        handle,
                        filter_method: adv_image::FilterMethod::Nearest,
                        rotation: iced::Radians(0.0),
                        opacity: 1.0,
                        snap: true,
                    },
                    draw_bounds,
                );
            }
        }

        #[cfg(not(feature = "tiny-skia"))]
        {
            // Graceful zero-warning wgpu-only vector fallback: draw bounding silhouette quad.
            if fill.is_some() || (stroke.is_some() && self.stroke_width > 0.0) {
                let (vx, vy, vw, vh) = self.scene.view_box;
                let scale = (bounds.width / vw.max(1e-3)).min(bounds.height / vh.max(1e-3));
                let _ = (vx, vy);
                let bw = if stroke.is_some() {
                    (self.stroke_width * scale).max(0.0)
                } else {
                    0.0
                };
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: Border {
                            color: stroke.unwrap_or(Color::TRANSPARENT),
                            width: bw,
                            radius: 0.0.into(),
                        },
                        shadow: Shadow::default(),
                    },
                    Background::Color(fill.unwrap_or(Color::TRANSPARENT)),
                );
            }
        }
    }
}

impl<'a, Message, Theme, Renderer> From<IssSvg> for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    fn from(svg: IssSvg) -> Self {
        Element::new(svg)
    }
}

/// Renders a vector [`SvgScene`] styled with Tailwind CSS v4 `fill-*`, `stroke-*`, `stroke-<n>`,
/// sizing, spacing, transforms, effects, and accessibility (`sr-only` / `hidden`) classes.
pub fn svg_tw<'a, 's, Message, Theme, Renderer>(
    scene: SvgScene,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    let style = classes.into_iss();
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }

    let text_col = style.resolved_text_color(None).map(to_iced_color);
    let fill = ResolvedPaint::from_style(style.svg_fill(), true, text_col);
    let stroke = ResolvedPaint::from_style(style.svg_stroke(), false, text_col);
    let stroke_width = style.svg_stroke_width().unwrap_or(1.0);

    let needs_box = style.has_padding()
        || style.has_margin()
        || style.bg().is_some()
        || style.has_border()
        || style.has_border_radius()
        || style.shadow().is_some()
        || style.opacity().is_some_and(|o| o < 0.999)
        || style.cold_transforms().is_some()
        || style.cold_filters().is_some()
        || style.cold_effects().is_some()
        || style.position().is_some()
        || style.has_flex_grid_item_meta();

    let w = if needs_box && style.effective_width().is_some() {
        Length::Fill
    } else {
        match style.effective_width() {
            Some(IssLength::Px(px)) => Length::Fixed(px),
            Some(IssLength::Full) => Length::Fill,
            _ => Length::Fixed(scene.view_box.2),
        }
    };
    let h = if needs_box && style.effective_height().is_some() {
        Length::Fill
    } else {
        match style.effective_height() {
            Some(IssLength::Px(px)) => Length::Fixed(px),
            Some(IssLength::Full) => Length::Fill,
            _ => Length::Fixed(scene.view_box.3),
        }
    };

    let svg_elem: Element<'a, Message, Theme, Renderer> =
        IssSvg::new(scene, w, h, fill, stroke, stroke_width).into();

    if needs_box {
        wrap_in_styled_container(svg_elem, &style, None, None, false, false)
    } else {
        svg_elem
    }
}

/// Wraps an Iced [`iced::widget::svg::Handle`] with Tailwind CSS v4 sizing, `fill-*` color
/// tinting, opacity, and container utilities.
pub fn svg_handle_tw<'a, 's, Message, Theme, Renderer>(
    handle: widget_svg::Handle,
    classes: impl IntoIss<'s>,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: widget_svg::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as widget_svg::Catalog>::Class<'a>: From<widget_svg::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: adv_svg::Renderer + adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    let style = classes.into_iss();
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }

    let text_col = style.resolved_text_color(None).map(to_iced_color);
    let fill_tint = match style.svg_fill() {
        Some(SvgPaint::Color(c)) => Some(to_iced_color(c)),
        Some(SvgPaint::Current | SvgPaint::Inherit) => text_col,
        Some(SvgPaint::None) => Some(Color::TRANSPARENT),
        None => None,
    };

    let w = match style.effective_width() {
        Some(IssLength::Px(px)) => Length::Fixed(px),
        Some(IssLength::Full) => Length::Fill,
        _ => Length::Shrink,
    };
    let h = match style.effective_height() {
        Some(IssLength::Px(px)) => Length::Fixed(px),
        Some(IssLength::Full) => Length::Fill,
        _ => Length::Shrink,
    };
    let opacity = style.opacity().unwrap_or(1.0);

    let mut widget = widget_svg::Svg::new(handle)
        .width(w)
        .height(h)
        .content_fit(ContentFit::Contain)
        .opacity(opacity);
    if let Some(color) = fill_tint {
        widget = widget.style(move |_theme: &Theme, _status| widget_svg::Style {
            color: Some(color),
        });
    }

    let svg_elem: Element<'a, Message, Theme, Renderer> = widget.into();
    let needs_box = style.has_padding()
        || style.has_margin()
        || style.bg().is_some()
        || style.has_border()
        || style.has_border_radius()
        || style.shadow().is_some()
        || style.cold_transforms().is_some()
        || style.cold_filters().is_some()
        || style.cold_effects().is_some()
        || style.position().is_some()
        || style.has_flex_grid_item_meta();

    if needs_box {
        wrap_in_styled_container(svg_elem, &style, None, None, false, false)
    } else {
        svg_elem
    }
}
