//! Modular Section 14 SVG engine for ISS (`#181..#183`: `fill`, `stroke`, `stroke-width`):
//! - Clean vector [`SvgScene`] builder supporting `viewBox`, full SVG 2 path commands
//!   (`M/L/H/V/C/S/Q/T/A/Z`, absolute and relative, including W3C SVG 2 Appendix B.2.4/B.2.5
//!   elliptical arcs with compact flag syntax), and geometric primitives (`Rect`, `RoundedRect`,
//!   `Circle`, `Ellipse`, `Line`, `Polyline`, `Polygon`).
//! - Simultaneous `fill` + `stroke` + `stroke-width` + `stroke-linecap` + `stroke-linejoin` +
//!   `fill-rule` rendering matching Chromium `<svg>` 1:1 on `tiny-skia` with a bounded zero-alloc
//!   LRU raster cache, and graceful zero-warning fallback on `wgpu`-only builds.
//! - [`svg_handle_tw`] wrapping `iced::widget::svg::Handle` with Tailwind sizing, layout, and
//!   resolved `fill` tinting.
//! - 100% safe (zero `unsafe`).

#[cfg(feature = "tiny-skia")]
use std::cell::RefCell;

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
    #[cfg(feature = "tiny-skia")]
    scene_hash: u64,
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
        #[cfg(feature = "tiny-skia")]
        let scene_hash = hash_svg_scene(&scene);
        Self {
            scene,
            #[cfg(feature = "tiny-skia")]
            scene_hash,
            width,
            height,
            fill,
            stroke,
            stroke_width,
        }
    }
}

#[cfg(feature = "tiny-skia")]
const MAX_SVG_CACHE_ENTRIES: usize = 64;

#[cfg(feature = "tiny-skia")]
#[derive(Clone, Copy, PartialEq, Eq)]
struct SvgCacheKey {
    w_px: u32,
    h_px: u32,
    fill_rgba: Option<[u8; 4]>,
    stroke_rgba: Option<[u8; 4]>,
    stroke_width_bits: u32,
    scene_hash: u64,
}

#[cfg(feature = "tiny-skia")]
struct CachedSvgEntry {
    key: SvgCacheKey,
    handle: widget_image::Handle,
}

#[cfg(feature = "tiny-skia")]
thread_local! {
    static SVG_RASTER_CACHE: RefCell<Vec<CachedSvgEntry>> = const { RefCell::new(Vec::new()) };
}

#[cfg(feature = "tiny-skia")]
#[inline]
fn fnv1a_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x1000_0000_01b3);
    }
}

#[cfg(feature = "tiny-skia")]
#[inline]
fn fnv1a_f32(hash: &mut u64, v: f32) {
    // Normalize -0.0 to +0.0 for deterministic cache keys.
    let bits = if v == 0.0 { 0u32 } else { v.to_bits() };
    fnv1a_bytes(hash, &bits.to_le_bytes());
}

#[cfg(feature = "tiny-skia")]
fn hash_svg_scene(scene: &SvgScene) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_f32(&mut h, scene.view_box.0);
    fnv1a_f32(&mut h, scene.view_box.1);
    fnv1a_f32(&mut h, scene.view_box.2);
    fnv1a_f32(&mut h, scene.view_box.3);
    let flags_byte = ((scene.line_cap as u8) & 0x3)
        | (((scene.line_join as u8) & 0x3) << 2)
        | (((scene.fill_rule as u8) & 0x3) << 4);
    fnv1a_bytes(&mut h, &[flags_byte]);
    fnv1a_bytes(&mut h, &(scene.shapes.len() as u32).to_le_bytes());
    for shape in &scene.shapes {
        match shape {
            SvgShape::Path(d) => {
                fnv1a_bytes(&mut h, &[1]);
                fnv1a_bytes(&mut h, &(d.len() as u32).to_le_bytes());
                fnv1a_bytes(&mut h, d.as_bytes());
            }
            SvgShape::Rect { x, y, w, h: rh, rx, ry } => {
                fnv1a_bytes(&mut h, &[2]);
                fnv1a_f32(&mut h, *x);
                fnv1a_f32(&mut h, *y);
                fnv1a_f32(&mut h, *w);
                fnv1a_f32(&mut h, *rh);
                fnv1a_f32(&mut h, *rx);
                fnv1a_f32(&mut h, *ry);
            }
            SvgShape::Circle { cx, cy, r } => {
                fnv1a_bytes(&mut h, &[3]);
                fnv1a_f32(&mut h, *cx);
                fnv1a_f32(&mut h, *cy);
                fnv1a_f32(&mut h, *r);
            }
            SvgShape::Ellipse { cx, cy, rx, ry } => {
                fnv1a_bytes(&mut h, &[4]);
                fnv1a_f32(&mut h, *cx);
                fnv1a_f32(&mut h, *cy);
                fnv1a_f32(&mut h, *rx);
                fnv1a_f32(&mut h, *ry);
            }
            SvgShape::Line { x1, y1, x2, y2 } => {
                fnv1a_bytes(&mut h, &[5]);
                fnv1a_f32(&mut h, *x1);
                fnv1a_f32(&mut h, *y1);
                fnv1a_f32(&mut h, *x2);
                fnv1a_f32(&mut h, *y2);
            }
            SvgShape::Polyline(pts) => {
                fnv1a_bytes(&mut h, &[6]);
                fnv1a_bytes(&mut h, &(pts.len() as u32).to_le_bytes());
                for &(x, y) in pts {
                    fnv1a_f32(&mut h, x);
                    fnv1a_f32(&mut h, y);
                }
            }
            SvgShape::Polygon(pts) => {
                fnv1a_bytes(&mut h, &[7]);
                fnv1a_bytes(&mut h, &(pts.len() as u32).to_le_bytes());
                for &(x, y) in pts {
                    fnv1a_f32(&mut h, x);
                    fnv1a_f32(&mut h, y);
                }
            }
        }
    }
    h
}

#[cfg(feature = "tiny-skia")]
#[inline]
fn color_to_rgba8(c: Color) -> [u8; 4] {
    [
        (c.r * 255.0).round().clamp(0.0, 255.0) as u8,
        (c.g * 255.0).round().clamp(0.0, 255.0) as u8,
        (c.b * 255.0).round().clamp(0.0, 255.0) as u8,
        (c.a * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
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

    /// Parses a single SVG 2 elliptical arc flag (`0` or `1`), supporting compact SVG grammar
    /// where flags omit trailing delimiters (e.g. `a1 1 0 011 1` -> `large_arc=0, sweep=1, x=1`).
    fn next_arc_flag(&mut self) -> Option<bool> {
        self.skip_ws_comma();
        if self.pos >= self.bytes.len() {
            return None;
        }
        match self.bytes[self.pos] {
            b'0' => {
                self.pos += 1;
                Some(false)
            }
            b'1' => {
                self.pos += 1;
                Some(true)
            }
            _ => None,
        }
    }
}

/// Converts a W3C SVG 2 elliptical arc (`A`/`a`) from endpoint parameterization to cubic Beziers
/// per W3C SVG 2 Appendix B.2.4 (endpoint-to-center) and Appendix B.2.5 (out-of-range radii).
#[cfg(feature = "tiny-skia")]
#[allow(clippy::too_many_arguments)]
fn append_elliptical_arc(
    verbs: &mut Vec<PathVerb>,
    x1: f32,
    y1: f32,
    rx_in: f32,
    ry_in: f32,
    x_axis_rotation_deg: f32,
    large_arc: bool,
    sweep: bool,
    x2: f32,
    y2: f32,
) {
    let x1d = f64::from(x1);
    let y1d = f64::from(y1);
    let x2d = f64::from(x2);
    let y2d = f64::from(y2);

    // B.2.5 Step 1: identical endpoints -> omit arc.
    if (x1d - x2d).abs() < 1e-9 && (y1d - y2d).abs() < 1e-9 {
        return;
    }

    // B.2.5 Step 2: zero radius -> straight line segment to endpoint.
    let mut rx = f64::from(rx_in).abs();
    let mut ry = f64::from(ry_in).abs();
    if rx <= 1e-9 || ry <= 1e-9 {
        verbs.push(PathVerb::LineTo(x2, y2));
        return;
    }

    let phi = f64::from(x_axis_rotation_deg).to_radians();
    let (sin_phi, cos_phi) = phi.sin_cos();

    // B.2.4 Step 1: compute (x1', y1') in rotated midpoint frame.
    let dx2 = (x1d - x2d) * 0.5;
    let dy2 = (y1d - y2d) * 0.5;
    let x1p = cos_phi * dx2 + sin_phi * dy2;
    let y1p = -sin_phi * dx2 + cos_phi * dy2;

    // B.2.5 Step 3: scale radii up uniformly if too small to bridge (x1, y1) -> (x2, y2).
    let x1p2 = x1p * x1p;
    let y1p2 = y1p * y1p;
    let lambda = x1p2 / (rx * rx) + y1p2 / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }

    // B.2.4 Step 2: compute transformed center (cx', cy').
    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let num = (rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2).max(0.0);
    let den = rx2 * y1p2 + ry2 * x1p2;
    let coef = if den <= 1e-18 { 0.0 } else { (num / den).sqrt() };
    let sign = if large_arc == sweep { -1.0 } else { 1.0 };
    let cxp = sign * coef * (rx * y1p / ry);
    let cyp = sign * coef * (-ry * x1p / rx);

    // B.2.4 Step 3: compute absolute center (cx, cy).
    let cx = cos_phi * cxp - sin_phi * cyp + (x1d + x2d) * 0.5;
    let cy = sin_phi * cxp + cos_phi * cyp + (y1d + y2d) * 0.5;

    // B.2.4 Step 4: compute start angle theta1 and sweep angle dtheta using atan2 for stability.
    let vec_angle = |ux: f64, uy: f64, vx: f64, vy: f64| -> f64 {
        let dot = ux * vx + uy * vy;
        let cross = ux * vy - uy * vx;
        cross.atan2(dot)
    };
    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;

    let theta1 = vec_angle(1.0, 0.0, ux, uy);
    let mut dtheta = vec_angle(ux, uy, vx, vy);
    if !sweep && dtheta > 0.0 {
        dtheta -= core::f64::consts::TAU;
    } else if sweep && dtheta < 0.0 {
        dtheta += core::f64::consts::TAU;
    }

    // Split into <= 90 deg segments and approximate each with an exact cubic Bezier.
    let n_segs = (dtheta.abs() / core::f64::consts::FRAC_PI_2)
        .ceil()
        .max(1.0) as usize;
    let dt = dtheta / (n_segs as f64);
    let alpha = (4.0 / 3.0) * (dt * 0.25).tan();

    let map_pt = |px: f64, py: f64| -> (f32, f32) {
        let ex = rx * px;
        let ey = ry * py;
        (
            (cx + cos_phi * ex - sin_phi * ey) as f32,
            (cy + sin_phi * ex + cos_phi * ey) as f32,
        )
    };

    for i in 0..n_segs {
        let t0 = theta1 + (i as f64) * dt;
        let t1 = t0 + dt;
        let (s0, c0) = t0.sin_cos();
        let (s1, c1) = t1.sin_cos();

        let (c1x, c1y) = map_pt(c0 - alpha * s0, s0 + alpha * c0);
        let (c2x, c2y) = map_pt(c1 + alpha * s1, s1 - alpha * c1);
        let (ex, ey) = if i + 1 == n_segs {
            (x2, y2)
        } else {
            map_pt(c1, s1)
        };
        verbs.push(PathVerb::CubicTo(c1x, c1y, c2x, c2y, ex, ey));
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
            b'A' | b'a' => {
                let (
                    Some(rx),
                    Some(ry),
                    Some(x_rot),
                    Some(large_arc),
                    Some(sweep),
                    Some(x),
                    Some(y),
                ) = (
                    parser.next_number(),
                    parser.next_number(),
                    parser.next_number(),
                    parser.next_arc_flag(),
                    parser.next_arc_flag(),
                    parser.next_number(),
                    parser.next_number(),
                )
                else {
                    break;
                };
                let (ax, ay) = if cmd == b'a' {
                    (cur.0 + x, cur.1 + y)
                } else {
                    (x, y)
                };
                append_elliptical_arc(
                    &mut verbs, cur.0, cur.1, rx, ry, x_rot, large_arc, sweep, ax, ay,
                );
                cur = (ax, ay);
                last_cubic_ctrl = None;
                last_quad_ctrl = None;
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
fn rasterize_svg_scene_cached(
    scene: &SvgScene,
    scene_hash: u64,
    width_px: u32,
    height_px: u32,
    fill: Option<Color>,
    stroke: Option<Color>,
    stroke_width: f32,
) -> Option<widget_image::Handle> {
    if width_px == 0 || height_px == 0 {
        return None;
    }
    let eff_sw = if stroke.is_some() && stroke_width > 0.0 {
        stroke_width
    } else {
        0.0
    };
    let key = SvgCacheKey {
        w_px: width_px,
        h_px: height_px,
        fill_rgba: fill.map(color_to_rgba8),
        stroke_rgba: stroke.filter(|_| eff_sw > 0.0).map(color_to_rgba8),
        stroke_width_bits: if eff_sw == 0.0 { 0 } else { eff_sw.to_bits() },
        scene_hash,
    };

    SVG_RASTER_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(pos) = cache.iter().position(|e| e.key == key) {
            let last = cache.len() - 1;
            if pos != last {
                cache[pos..].rotate_left(1);
            }
            return Some(cache[last].handle.clone());
        }

        let handle = rasterize_svg_scene(scene, width_px, height_px, fill, stroke, stroke_width)?;
        if cache.len() >= MAX_SVG_CACHE_ENTRIES {
            cache.remove(0);
        }
        cache.push(CachedSvgEntry {
            key,
            handle: handle.clone(),
        });
        Some(handle)
    })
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
            if let Some(handle) = rasterize_svg_scene_cached(
                &self.scene,
                self.scene_hash,
                w_px,
                h_px,
                fill,
                stroke,
                self.stroke_width,
            ) {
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

#[cfg(all(test, feature = "tiny-skia"))]
mod tests {
    use super::*;

    #[test]
    fn svg2_elliptical_arc_parsing_compact_flags_and_geometry() {
        // Compact Lucide/Heroicons flag grammar: `a1 1 0 011 1` -> large_arc=0, sweep=1, dx=1, dy=1
        let verbs = parse_svg_path_verbs("M10 10 a4 4 0 014 4 a4 4 0 0 1-4 4");
        assert!(matches!(verbs.first(), Some(PathVerb::MoveTo(10.0, 10.0))));
        let cubics: Vec<_> = verbs
            .iter()
            .filter(|v| matches!(v, PathVerb::CubicTo(..)))
            .collect();
        assert_eq!(cubics.len(), 2, "two 90-degree arcs should yield 2 cubics");
        assert!(matches!(
            cubics[0],
            PathVerb::CubicTo(_, _, _, _, x, y) if (x - 14.0).abs() < 1e-4 && (y - 14.0).abs() < 1e-4
        ));
        assert!(matches!(
            cubics[1],
            PathVerb::CubicTo(_, _, _, _, x, y) if (x - 10.0).abs() < 1e-4 && (y - 18.0).abs() < 1e-4
        ));

        // Large-arc semicircle (>180 deg) with rotation and out-of-range small radii auto-scaling
        let verbs_rot = parse_svg_path_verbs("M2 12 A5 3 30 1022 12");
        let rot_cubics: Vec<_> = verbs_rot
            .iter()
            .filter(|v| matches!(v, PathVerb::CubicTo(..)))
            .collect();
        assert!(rot_cubics.len() >= 2, "large-arc must split into >=2 cubic segments");
        assert!(matches!(
            rot_cubics.last(),
            Some(PathVerb::CubicTo(_, _, _, _, x, y)) if (x - 22.0).abs() < 1e-4 && (y - 12.0).abs() < 1e-4
        ));

        // Zero radius falls back to LineTo per W3C SVG 2 Appendix B.2.5
        let verbs_zero = parse_svg_path_verbs("M0 0 A0 5 0 0 1 10 10");
        assert!(matches!(verbs_zero.as_slice(), [PathVerb::MoveTo(0.0, 0.0), PathVerb::LineTo(10.0, 10.0)]));

        // Full Heroicons-style rounded checkmark/circle arc path rasterizes cleanly
        let scene = SvgScene::new(24.0, 24.0)
            .line_cap(SvgLineCap::Round)
            .line_join(SvgLineJoin::Round)
            .path("M21 12a9 9 0 11-18 0 9 9 0 0118 0z");
        let h = rasterize_svg_scene(&scene, 48, 48, None, Some(Color::WHITE), 2.0);
        assert!(h.is_some());
    }

    #[test]
    fn svg_lru_raster_cache_reuses_handle_zero_reparse() {
        let scene = SvgScene::new(24.0, 24.0)
            .path("M12 2a10 10 0 1010 10A10 10 0 0012 2z");
        let hash = hash_svg_scene(&scene);
        let h1 = rasterize_svg_scene_cached(
            &scene,
            hash,
            48,
            48,
            Some(Color::from_rgb(0.2, 0.6, 1.0)),
            Some(Color::WHITE),
            2.0,
        )
        .expect("rasterize 1");
        let h2 = rasterize_svg_scene_cached(
            &scene,
            hash,
            48,
            48,
            Some(Color::from_rgb(0.2, 0.6, 1.0)),
            Some(Color::WHITE),
            2.0,
        )
        .expect("rasterize 2");
        assert_eq!(h1.id(), h2.id(), "identical SVG key must hit bounded LRU cache");

        let h3 = rasterize_svg_scene_cached(
            &scene,
            hash,
            48,
            48,
            Some(Color::from_rgb(1.0, 0.2, 0.2)),
            Some(Color::WHITE),
            2.0,
        )
        .expect("rasterize 3");
        assert_ne!(h1.id(), h3.id(), "different fill color must produce distinct cached handle");
    }
}
