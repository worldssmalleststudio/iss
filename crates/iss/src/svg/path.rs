//! SVG 2 path data (`d="..."`) parser, elliptical arc converter, and `tiny-skia` path builder.

use super::SvgShape;

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
#[derive(Debug, Clone, Copy)]
pub(super) enum PathVerb {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    QuadTo(f32, f32, f32, f32),
    CubicTo(f32, f32, f32, f32, f32, f32),
    Close,
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
struct PathParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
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
        let v = s.parse::<f32>().ok()?;
        v.is_finite().then_some(v)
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
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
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

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
pub(super) fn parse_svg_path_verbs(d: &str) -> Vec<PathVerb> {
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

#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
pub(super) fn shape_to_verbs(shape: &SvgShape) -> Vec<PathVerb> {
    const K: f32 = 0.552_284_8;
    match shape {
        SvgShape::Path(d) => parse_svg_path_verbs(d),
        SvgShape::Rect { x, y, w, h, rx, ry } => {
            if !x.is_finite()
                || !y.is_finite()
                || !w.is_finite()
                || !h.is_finite()
                || *w <= 0.0
                || *h <= 0.0
            {
                return Vec::new();
            }
            let rx = if rx.is_finite() {
                rx.clamp(0.0, w * 0.5)
            } else {
                0.0
            };
            let ry = if ry.is_finite() && *ry > 0.0 {
                ry.clamp(0.0, h * 0.5)
            } else {
                rx.min(h * 0.5)
            };
            let x0 = *x;
            let y0 = *y;
            let x1 = x0 + *w;
            let y1 = y0 + *h;
            if rx <= 1e-4 && ry <= 1e-4 {
                vec![
                    PathVerb::MoveTo(x0, y0),
                    PathVerb::LineTo(x1, y0),
                    PathVerb::LineTo(x1, y1),
                    PathVerb::LineTo(x0, y1),
                    PathVerb::Close,
                ]
            } else {
                let kx = rx * K;
                let ky = ry * K;
                vec![
                    PathVerb::MoveTo(x0 + rx, y0),
                    PathVerb::LineTo(x1 - rx, y0),
                    PathVerb::CubicTo(x1 - rx + kx, y0, x1, y0 + ry - ky, x1, y0 + ry),
                    PathVerb::LineTo(x1, y1 - ry),
                    PathVerb::CubicTo(x1, y1 - ry + ky, x1 - rx + kx, y1, x1 - rx, y1),
                    PathVerb::LineTo(x0 + rx, y1),
                    PathVerb::CubicTo(x0 + rx - kx, y1, x0, y1 - ry + ky, x0, y1 - ry),
                    PathVerb::LineTo(x0, y0 + ry),
                    PathVerb::CubicTo(x0, y0 + ry - ky, x0 + rx - kx, y0, x0 + rx, y0),
                    PathVerb::Close,
                ]
            }
        }
        SvgShape::Circle { cx, cy, r } => {
            if !cx.is_finite() || !cy.is_finite() || !r.is_finite() || *r <= 0.0 {
                return Vec::new();
            }
            let k = *r * K;
            vec![
                PathVerb::MoveTo(*cx + *r, *cy),
                PathVerb::CubicTo(*cx + *r, *cy + k, *cx + k, *cy + *r, *cx, *cy + *r),
                PathVerb::CubicTo(*cx - k, *cy + *r, *cx - *r, *cy + k, *cx - *r, *cy),
                PathVerb::CubicTo(*cx - *r, *cy - k, *cx - k, *cy - *r, *cx, *cy - *r),
                PathVerb::CubicTo(*cx + k, *cy - *r, *cx + *r, *cy - k, *cx + *r, *cy),
                PathVerb::Close,
            ]
        }
        SvgShape::Ellipse { cx, cy, rx, ry } => {
            if !cx.is_finite()
                || !cy.is_finite()
                || !rx.is_finite()
                || !ry.is_finite()
                || *rx <= 0.0
                || *ry <= 0.0
            {
                return Vec::new();
            }
            let kx = *rx * K;
            let ky = *ry * K;
            vec![
                PathVerb::MoveTo(*cx + *rx, *cy),
                PathVerb::CubicTo(*cx + *rx, *cy + ky, *cx + kx, *cy + *ry, *cx, *cy + *ry),
                PathVerb::CubicTo(*cx - kx, *cy + *ry, *cx - *rx, *cy + ky, *cx - *rx, *cy),
                PathVerb::CubicTo(*cx - *rx, *cy - ky, *cx - kx, *cy - *ry, *cx, *cy - *ry),
                PathVerb::CubicTo(*cx + kx, *cy - *ry, *cx + *rx, *cy - ky, *cx + *rx, *cy),
                PathVerb::Close,
            ]
        }
        SvgShape::Line { x1, y1, x2, y2 } => {
            vec![PathVerb::MoveTo(*x1, *y1), PathVerb::LineTo(*x2, *y2)]
        }
        SvgShape::Polyline(pts) => {
            let mut out = Vec::with_capacity(pts.len());
            if let Some((first, rest)) = pts.split_first() {
                out.push(PathVerb::MoveTo(first.0, first.1));
                for &(x, y) in rest {
                    out.push(PathVerb::LineTo(x, y));
                }
            }
            out
        }
        SvgShape::Polygon(pts) => {
            let mut out = Vec::with_capacity(pts.len() + 1);
            if let Some((first, rest)) = pts.split_first() {
                out.push(PathVerb::MoveTo(first.0, first.1));
                for &(x, y) in rest {
                    out.push(PathVerb::LineTo(x, y));
                }
                out.push(PathVerb::Close);
            }
            out
        }
    }
}

#[cfg(feature = "tiny-skia")]
pub(super) fn build_shape_path(shape: &SvgShape) -> Option<tiny_skia::Path> {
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
            if !x.is_finite()
                || !y.is_finite()
                || !w.is_finite()
                || !h.is_finite()
                || *w <= 0.0
                || *h <= 0.0
            {
                return None;
            }
            let rx = if rx.is_finite() {
                rx.clamp(0.0, w * 0.5)
            } else {
                0.0
            };
            let ry = if ry.is_finite() && *ry > 0.0 {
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
            if !cx.is_finite() || !cy.is_finite() || !r.is_finite() || *r <= 0.0 {
                return None;
            }
            pb.push_circle(*cx, *cy, *r);
        }
        SvgShape::Ellipse { cx, cy, rx, ry } => {
            if !cx.is_finite()
                || !cy.is_finite()
                || !rx.is_finite()
                || !ry.is_finite()
                || *rx <= 0.0
                || *ry <= 0.0
            {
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
