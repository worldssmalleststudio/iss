//! First-class CSS `clip-path` geometry ASTs (`ClipShapeSpec<S>`, `ClipShape`, `ResolvedClipGeometry`)
//! and exact geometric pointer hit-testing (`contains_point`).

use crate::storage::{SmallCopyCow, StaticStorage, Storage};
use crate::values::{LengthExpr, ResolvedLength};
use crate::ResolvedCorners;

/// Fill rule for polygon and SVG path clip shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ClipFillRule {
    #[default]
    NonZero,
    EvenOdd,
}

/// Reference box for CSS `clip-path` geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ClipBoxRef {
    #[default]
    BorderBox,
    PaddingBox,
    ContentBox,
    MarginBox,
}

/// Shared vector path verb used by both `clip-path: path(...)` and `IssSvg`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathVerb {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    QuadTo(f32, f32, f32, f32),
    CubicTo(f32, f32, f32, f32, f32, f32),
    Close,
}

impl Default for PathVerb {
    #[inline]
    fn default() -> Self {
        Self::Close
    }
}

/// Authored radius specification for `circle()` / `ellipse()`.
#[derive(Debug, Clone, PartialEq)]
pub enum ClipRadiusSpec<S: Storage> {
    Length(LengthExpr<S>),
    ClosestSide,
    FarthestSide,
}

impl Copy for ClipRadiusSpec<StaticStorage> {}

/// Resolved radius specification stored in [`ClipShape`].
#[derive(Debug, Clone, PartialEq)]
pub enum ClipRadius {
    Length(ResolvedLength),
    ClosestSide,
    FarthestSide,
}

/// Authored `clip-path` shape inside `StyleSpecData<S>`.
#[derive(Debug, Clone, PartialEq)]
pub enum ClipShapeSpec<S: Storage> {
    None,
    Inset {
        top: LengthExpr<S>,
        right: LengthExpr<S>,
        bottom: LengthExpr<S>,
        left: LengthExpr<S>,
        radius: [LengthExpr<S>; 4],
        ref_box: ClipBoxRef,
    },
    Circle {
        radius: ClipRadiusSpec<S>,
        center: (LengthExpr<S>, LengthExpr<S>),
        ref_box: ClipBoxRef,
    },
    Ellipse {
        rx: ClipRadiusSpec<S>,
        ry: ClipRadiusSpec<S>,
        center: (LengthExpr<S>, LengthExpr<S>),
        ref_box: ClipBoxRef,
    },
    Polygon {
        fill_rule: ClipFillRule,
        points: S::Slice<(LengthExpr<S>, LengthExpr<S>)>,
        ref_box: ClipBoxRef,
    },
    Path {
        fill_rule: ClipFillRule,
        verbs: S::Slice<PathVerb>,
        ref_box: ClipBoxRef,
    },
}

impl Copy for ClipShapeSpec<StaticStorage> {}

/// Box-size-independent resolved `clip-path` stored in `ComputedEffects`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ClipShape {
    #[default]
    None,
    Inset {
        top: ResolvedLength,
        right: ResolvedLength,
        bottom: ResolvedLength,
        left: ResolvedLength,
        radius: [ResolvedLength; 4],
        ref_box: ClipBoxRef,
    },
    Circle {
        radius: ClipRadius,
        center: (ResolvedLength, ResolvedLength),
        ref_box: ClipBoxRef,
    },
    Ellipse {
        rx: ClipRadius,
        ry: ClipRadius,
        center: (ResolvedLength, ResolvedLength),
        ref_box: ClipBoxRef,
    },
    Polygon {
        fill_rule: ClipFillRule,
        points: crate::storage::SmallCow<(ResolvedLength, ResolvedLength), 8>,
        ref_box: ClipBoxRef,
    },
    Path {
        fill_rule: ClipFillRule,
        verbs: SmallCopyCow<PathVerb, 16>,
        ref_box: ClipBoxRef,
    },
}

impl ClipShape {
    #[inline]
    pub fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }

    /// Resolves this clip shape against concrete reference-box dimensions `(w, h)`.
    pub fn resolve(&self, w: f32, h: f32) -> ResolvedClipGeometry {
        let w = w.max(0.0);
        let h = h.max(0.0);
        match self {
            Self::None => ResolvedClipGeometry::None,
            Self::Inset {
                top,
                right,
                bottom,
                left,
                radius,
                ..
            } => {
                let t = top.resolve_px(h);
                let r = right.resolve_px(w);
                let b = bottom.resolve_px(h);
                let l = left.resolve_px(w);
                let iw = (w - l - r).max(0.0);
                let ih = (h - t - b).max(0.0);
                let min_dim = iw.min(ih);
                let corners = ResolvedCorners::from_px([
                    radius[0].resolve_px(min_dim),
                    radius[1].resolve_px(min_dim),
                    radius[2].resolve_px(min_dim),
                    radius[3].resolve_px(min_dim),
                ]);
                ResolvedClipGeometry::Inset {
                    rect: [l, t, iw, ih],
                    radius: corners,
                }
            }
            Self::Circle { radius, center, .. } => {
                let cx = center.0.resolve_px(w);
                let cy = center.1.resolve_px(h);
                let r = match radius {
                    ClipRadius::Length(len) => {
                        // CSS Shapes L1: percentage radius for circle() uses sqrt(w^2 + h^2) / sqrt(2)
                        let diag_ref = ((w * w + h * h) * 0.5).sqrt();
                        len.resolve_px(diag_ref).max(0.0)
                    }
                    ClipRadius::ClosestSide => {
                        let dx = cx.abs().min((w - cx).abs());
                        let dy = cy.abs().min((h - cy).abs());
                        dx.min(dy).max(0.0)
                    }
                    ClipRadius::FarthestSide => {
                        let dx = cx.abs().max((w - cx).abs());
                        let dy = cy.abs().max((h - cy).abs());
                        dx.max(dy).max(0.0)
                    }
                };
                ResolvedClipGeometry::Circle { cx, cy, r }
            }
            Self::Ellipse { rx, ry, center, .. } => {
                let cx = center.0.resolve_px(w);
                let cy = center.1.resolve_px(h);
                let dx_min = cx.abs().min((w - cx).abs());
                let dy_min = cy.abs().min((h - cy).abs());
                let dx_max = cx.abs().max((w - cx).abs());
                let dy_max = cy.abs().max((h - cy).abs());
                let rx_px = match rx {
                    ClipRadius::Length(l) => l.resolve_px(w).max(0.0),
                    ClipRadius::ClosestSide => dx_min.max(0.0),
                    ClipRadius::FarthestSide => dx_max.max(0.0),
                };
                let ry_px = match ry {
                    ClipRadius::Length(l) => l.resolve_px(h).max(0.0),
                    ClipRadius::ClosestSide => dy_min.max(0.0),
                    ClipRadius::FarthestSide => dy_max.max(0.0),
                };
                ResolvedClipGeometry::Ellipse {
                    cx,
                    cy,
                    rx: rx_px,
                    ry: ry_px,
                }
            }
            Self::Polygon {
                fill_rule, points, ..
            } => {
                let pts: Vec<[f32; 2]> = points
                    .iter()
                    .map(|(lx, ly)| [lx.resolve_px(w), ly.resolve_px(h)])
                    .collect();
                ResolvedClipGeometry::Polygon {
                    fill_rule: *fill_rule,
                    points: SmallCopyCow::from_vec(pts),
                }
            }
            Self::Path {
                fill_rule, verbs, ..
            } => ResolvedClipGeometry::Path {
                fill_rule: *fill_rule,
                verbs: verbs.clone(),
            },
        }
    }
}

/// Concrete pixel-space clip geometry (relative to `ref_box` origin `(0, 0)`).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ResolvedClipGeometry {
    #[default]
    None,
    Inset {
        rect: [f32; 4], // [x, y, w, h] relative to ref_box
        radius: ResolvedCorners,
    },
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
    },
    Ellipse {
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
    },
    Polygon {
        fill_rule: ClipFillRule,
        points: SmallCopyCow<[f32; 2], 8>,
    },
    Path {
        fill_rule: ClipFillRule,
        verbs: SmallCopyCow<PathVerb, 16>,
    },
}

impl ResolvedClipGeometry {
    #[inline]
    pub fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }

    /// Exact geometric hit-test in `ref_box`-local coordinates.
    pub fn contains_point(&self, pt: [f32; 2]) -> bool {
        match self {
            Self::None => true,
            Self::Inset {
                rect: [rx, ry, rw, rh],
                radius,
            } => {
                if *rw <= 0.0 || *rh <= 0.0 {
                    return false;
                }
                if pt[0] < *rx || pt[1] < *ry || pt[0] > rx + rw || pt[1] > ry + rh {
                    return false;
                }
                rounded_rect_sdf_local(pt[0] - rx, pt[1] - ry, *rw, *rh, *radius) <= 0.0
            }
            Self::Circle { cx, cy, r } => {
                if *r <= 0.0 {
                    return false;
                }
                let dx = pt[0] - cx;
                let dy = pt[1] - cy;
                (dx * dx + dy * dy) <= r * r
            }
            Self::Ellipse { cx, cy, rx, ry } => {
                if *rx <= 0.0 || *ry <= 0.0 {
                    return false;
                }
                let dx = (pt[0] - cx) / rx;
                let dy = (pt[1] - cy) / ry;
                (dx * dx + dy * dy) <= 1.0
            }
            Self::Polygon { fill_rule, points } => {
                point_in_polygon(pt, points.as_slice(), *fill_rule)
            }
            Self::Path { fill_rule, verbs } => {
                point_in_flattened_path(pt, verbs.as_slice(), *fill_rule)
            }
        }
    }

    /// Returns the tight axis-aligned bounding box `[x, y, w, h]` in local coordinates, or `None`
    /// for `ResolvedClipGeometry::None` / empty geometry.
    pub fn local_bounds(&self) -> Option<[f32; 4]> {
        match self {
            Self::None => None,
            Self::Inset { rect, .. } => Some(*rect),
            Self::Circle { cx, cy, r } => Some([cx - r, cy - r, r * 2.0, r * 2.0]),
            Self::Ellipse { cx, cy, rx, ry } => Some([cx - rx, cy - ry, rx * 2.0, ry * 2.0]),
            Self::Polygon { points, .. } => {
                let pts = points.as_slice();
                if pts.is_empty() {
                    return None;
                }
                let mut min_x = f32::INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                for &[x, y] in pts {
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
                Some([min_x, min_y, (max_x - min_x).max(0.0), (max_y - min_y).max(0.0)])
            }
            Self::Path { verbs, .. } => {
                let subpaths = flatten_path_to_subpaths(verbs.as_slice(), 0.25);
                let mut min_x = f32::INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                let mut any = false;
                for sp in &subpaths {
                    for &[x, y] in sp {
                        any = true;
                        min_x = min_x.min(x);
                        min_y = min_y.min(y);
                        max_x = max_x.max(x);
                        max_y = max_y.max(y);
                    }
                }
                if any {
                    Some([min_x, min_y, (max_x - min_x).max(0.0), (max_y - min_y).max(0.0)])
                } else {
                    None
                }
            }
        }
    }
}

/// Signed distance to a rounded rectangle `[0, 0, w, h]` with per-corner radii.
/// Returns `<= 0.0` inside or on the boundary.
#[inline]
pub fn rounded_rect_sdf_local(px: f32, py: f32, w: f32, h: f32, radius: ResolvedCorners) -> f32 {
    let half_w = w * 0.5;
    let half_h = h * 0.5;
    let cx = px - half_w;
    let cy = py - half_h;

    let [tl, tr, br, bl] = radius.to_array();
    // CSS corner overlap scaling factor (CSS Backgrounds L3 Section 5.5).
    let mut scale = 1.0f32;
    if tl + tr > w && (tl + tr) > 0.0 {
        scale = scale.min(w / (tl + tr));
    }
    if bl + br > w && (bl + br) > 0.0 {
        scale = scale.min(w / (bl + br));
    }
    if tl + bl > h && (tl + bl) > 0.0 {
        scale = scale.min(h / (tl + bl));
    }
    if tr + br > h && (tr + br) > 0.0 {
        scale = scale.min(h / (tr + br));
    }

    let r = if cx >= 0.0 {
        if cy >= 0.0 {
            br * scale
        } else {
            tr * scale
        }
    } else if cy >= 0.0 {
        bl * scale
    } else {
        tl * scale
    };

    let qx = cx.abs() - half_w + r;
    let qy = cy.abs() - half_h + r;
    let outside = (qx.max(0.0).hypot(qy.max(0.0))) - r;
    let inside = qx.max(qy).min(0.0);
    outside + inside
}

/// Point-in-polygon test supporting both `NonZero` winding and `EvenOdd` parity.
pub fn point_in_polygon(pt: [f32; 2], points: &[[f32; 2]], fill_rule: ClipFillRule) -> bool {
    let n = points.len();
    if n < 3 {
        return false;
    }
    let [px, py] = pt;
    match fill_rule {
        ClipFillRule::EvenOdd => {
            let mut inside = false;
            let mut j = n - 1;
            for i in 0..n {
                let [xi, yi] = points[i];
                let [xj, yj] = points[j];
                if (yi > py) != (yj > py) {
                    let x_int = xi + (py - yi) * (xj - xi) / (yj - yi);
                    if px < x_int {
                        inside = !inside;
                    }
                }
                j = i;
            }
            inside
        }
        ClipFillRule::NonZero => {
            let mut winding = 0i32;
            for i in 0..n {
                let a = points[i];
                let b = points[(i + 1) % n];
                if a[1] <= py {
                    if b[1] > py && cross_2d(a, b, pt) > 0.0 {
                        winding += 1;
                    }
                } else if b[1] <= py && cross_2d(a, b, pt) < 0.0 {
                    winding -= 1;
                }
            }
            winding != 0
        }
    }
}

#[inline]
fn cross_2d(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (p[1] - a[1]) - (p[0] - a[0]) * (b[1] - a[1])
}

/// Flattens [`PathVerb`] commands into closed polyline subpaths with flatness tolerance `tol`.
pub fn flatten_path_to_subpaths(verbs: &[PathVerb], tol: f32) -> Vec<Vec<[f32; 2]>> {
    let mut subpaths: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut cur: Vec<[f32; 2]> = Vec::new();
    let mut pen = [0.0f32, 0.0f32];
    let mut start = [0.0f32, 0.0f32];

    for &v in verbs {
        match v {
            PathVerb::MoveTo(x, y) => {
                if cur.len() >= 3 {
                    subpaths.push(core::mem::take(&mut cur));
                } else {
                    cur.clear();
                }
                pen = [x, y];
                start = pen;
                cur.push(pen);
            }
            PathVerb::LineTo(x, y) => {
                pen = [x, y];
                cur.push(pen);
            }
            PathVerb::QuadTo(cx, cy, x, y) => {
                flatten_quad(pen, [cx, cy], [x, y], tol, 0, &mut cur);
                pen = [x, y];
            }
            PathVerb::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                flatten_cubic(pen, [c1x, c1y], [c2x, c2y], [x, y], tol, 0, &mut cur);
                pen = [x, y];
            }
            PathVerb::Close => {
                if pen != start {
                    cur.push(start);
                }
                pen = start;
                if cur.len() >= 3 {
                    subpaths.push(core::mem::take(&mut cur));
                } else {
                    cur.clear();
                }
            }
        }
    }
    if cur.len() >= 3 {
        subpaths.push(cur);
    }
    subpaths
}

fn flatten_quad(
    p0: [f32; 2],
    p1: [f32; 2],
    p2: [f32; 2],
    tol: f32,
    depth: u32,
    out: &mut Vec<[f32; 2]>,
) {
    let mx = 0.5 * (p0[0] + p2[0]) - p1[0];
    let my = 0.5 * (p0[1] + p2[1]) - p1[1];
    if depth >= 10 || (mx * mx + my * my) <= tol * tol {
        out.push(p2);
        return;
    }
    let q0 = [0.5 * (p0[0] + p1[0]), 0.5 * (p0[1] + p1[1])];
    let q1 = [0.5 * (p1[0] + p2[0]), 0.5 * (p1[1] + p2[1])];
    let r = [0.5 * (q0[0] + q1[0]), 0.5 * (q0[1] + q1[1])];
    flatten_quad(p0, q0, r, tol, depth + 1, out);
    flatten_quad(r, q1, p2, tol, depth + 1, out);
}

fn flatten_cubic(
    p0: [f32; 2],
    p1: [f32; 2],
    p2: [f32; 2],
    p3: [f32; 2],
    tol: f32,
    depth: u32,
    out: &mut Vec<[f32; 2]>,
) {
    let d1x = 3.0 * p1[0] - 2.0 * p0[0] - p3[0];
    let d1y = 3.0 * p1[1] - 2.0 * p0[1] - p3[1];
    let d2x = 3.0 * p2[0] - p0[0] - 2.0 * p3[0];
    let d2y = 3.0 * p2[1] - p0[1] - 2.0 * p3[1];
    let max_d2 = (d1x * d1x + d1y * d1y).max(d2x * d2x + d2y * d2y);
    if depth >= 10 || max_d2 <= 16.0 * tol * tol {
        out.push(p3);
        return;
    }
    let m01 = [0.5 * (p0[0] + p1[0]), 0.5 * (p0[1] + p1[1])];
    let m12 = [0.5 * (p1[0] + p2[0]), 0.5 * (p1[1] + p2[1])];
    let m23 = [0.5 * (p2[0] + p3[0]), 0.5 * (p2[1] + p3[1])];
    let m012 = [0.5 * (m01[0] + m12[0]), 0.5 * (m01[1] + m12[1])];
    let m123 = [0.5 * (m12[0] + m23[0]), 0.5 * (m12[1] + m23[1])];
    let mid = [0.5 * (m012[0] + m123[0]), 0.5 * (m012[1] + m123[1])];
    flatten_cubic(p0, m01, m012, mid, tol, depth + 1, out);
    flatten_cubic(mid, m123, m23, p3, tol, depth + 1, out);
}

/// Point-in-path hit-test over flattened Bezier subpaths.
pub fn point_in_flattened_path(pt: [f32; 2], verbs: &[PathVerb], fill_rule: ClipFillRule) -> bool {
    let subpaths = flatten_path_to_subpaths(verbs, 0.25);
    if subpaths.is_empty() {
        return false;
    }
    let [px, py] = pt;
    match fill_rule {
        ClipFillRule::EvenOdd => {
            let mut inside = false;
            for pts in &subpaths {
                let n = pts.len();
                let mut j = n - 1;
                for i in 0..n {
                    let [xi, yi] = pts[i];
                    let [xj, yj] = pts[j];
                    if (yi > py) != (yj > py) {
                        let x_int = xi + (py - yi) * (xj - xi) / (yj - yi);
                        if px < x_int {
                            inside = !inside;
                        }
                    }
                    j = i;
                }
            }
            inside
        }
        ClipFillRule::NonZero => {
            let mut winding = 0i32;
            for pts in &subpaths {
                let n = pts.len();
                for i in 0..n {
                    let a = pts[i];
                    let b = pts[(i + 1) % n];
                    if a[1] <= py {
                        if b[1] > py && cross_2d(a, b, pt) > 0.0 {
                            winding += 1;
                        }
                    } else if b[1] <= py && cross_2d(a, b, pt) < 0.0 {
                        winding -= 1;
                    }
                }
            }
            winding != 0
        }
    }
}

/// Zero-dependency SVG path data (`d="..."`) parser returning [`PathVerb`]s.
/// Supports `M/m`, `L/l`, `H/h`, `V/v`, `C/c`, `S/s`, `Q/q`, `T/t`, `A/a`, and `Z/z`.
pub fn parse_svg_path_verbs(d: &str) -> Option<Vec<PathVerb>> {
    struct Scanner<'a> {
        bytes: &'a [u8],
        pos: usize,
    }
    impl<'a> Scanner<'a> {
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
        fn next_num(&mut self) -> Option<f32> {
            self.skip_ws_comma();
            let start = self.pos;
            if self.pos >= self.bytes.len() {
                return None;
            }
            if matches!(self.bytes[self.pos], b'+' | b'-') {
                self.pos += 1;
            }
            let mut seen = false;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
                seen = true;
            }
            if self.pos < self.bytes.len() && self.bytes[self.pos] == b'.' {
                self.pos += 1;
                while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                    self.pos += 1;
                    seen = true;
                }
            }
            if !seen {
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
        fn next_flag(&mut self) -> Option<bool> {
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

    let mut sc = Scanner {
        bytes: d.as_bytes(),
        pos: 0,
    };
    let mut verbs = Vec::new();
    let mut cmd = 0u8;
    let mut cur = [0.0f32, 0.0f32];
    let mut start = [0.0f32, 0.0f32];
    let mut last_ctrl: Option<[f32; 2]> = None;
    let mut last_cmd = 0u8;

    loop {
        if let Some(c) = sc.peek_cmd() {
            cmd = c;
            sc.pos += 1;
        } else {
            sc.skip_ws_comma();
            if sc.pos >= sc.bytes.len() {
                break;
            }
            if cmd == 0 {
                return None;
            }
        }

        match cmd {
            b'M' | b'm' => {
                let x = sc.next_num()?;
                let y = sc.next_num()?;
                cur = if cmd == b'm' {
                    [cur[0] + x, cur[1] + y]
                } else {
                    [x, y]
                };
                start = cur;
                verbs.push(PathVerb::MoveTo(cur[0], cur[1]));
                last_ctrl = None;
                last_cmd = cmd;
                // Subsequent coordinate pairs are implicit L/l.
                cmd = if cmd == b'm' { b'l' } else { b'L' };
            }
            b'L' | b'l' => {
                let x = sc.next_num()?;
                let y = sc.next_num()?;
                cur = if cmd == b'l' {
                    [cur[0] + x, cur[1] + y]
                } else {
                    [x, y]
                };
                verbs.push(PathVerb::LineTo(cur[0], cur[1]));
                last_ctrl = None;
                last_cmd = cmd;
            }
            b'H' | b'h' => {
                let x = sc.next_num()?;
                cur[0] = if cmd == b'h' { cur[0] + x } else { x };
                verbs.push(PathVerb::LineTo(cur[0], cur[1]));
                last_ctrl = None;
                last_cmd = cmd;
            }
            b'V' | b'v' => {
                let y = sc.next_num()?;
                cur[1] = if cmd == b'v' { cur[1] + y } else { y };
                verbs.push(PathVerb::LineTo(cur[0], cur[1]));
                last_ctrl = None;
                last_cmd = cmd;
            }
            b'C' | b'c' => {
                let rel = cmd == b'c';
                let (x1, y1) = (sc.next_num()?, sc.next_num()?);
                let (x2, y2) = (sc.next_num()?, sc.next_num()?);
                let (x, y) = (sc.next_num()?, sc.next_num()?);
                let (c1, c2, end) = if rel {
                    (
                        [cur[0] + x1, cur[1] + y1],
                        [cur[0] + x2, cur[1] + y2],
                        [cur[0] + x, cur[1] + y],
                    )
                } else {
                    ([x1, y1], [x2, y2], [x, y])
                };
                verbs.push(PathVerb::CubicTo(c1[0], c1[1], c2[0], c2[1], end[0], end[1]));
                last_ctrl = Some(c2);
                cur = end;
                last_cmd = cmd;
            }
            b'S' | b's' => {
                let rel = cmd == b's';
                let (x2, y2) = (sc.next_num()?, sc.next_num()?);
                let (x, y) = (sc.next_num()?, sc.next_num()?);
                let c1 = if matches!(last_cmd, b'C' | b'c' | b'S' | b's') {
                    if let Some(lc) = last_ctrl {
                        [2.0 * cur[0] - lc[0], 2.0 * cur[1] - lc[1]]
                    } else {
                        cur
                    }
                } else {
                    cur
                };
                let (c2, end) = if rel {
                    ([cur[0] + x2, cur[1] + y2], [cur[0] + x, cur[1] + y])
                } else {
                    ([x2, y2], [x, y])
                };
                verbs.push(PathVerb::CubicTo(c1[0], c1[1], c2[0], c2[1], end[0], end[1]));
                last_ctrl = Some(c2);
                cur = end;
                last_cmd = cmd;
            }
            b'Q' | b'q' => {
                let rel = cmd == b'q';
                let (x1, y1) = (sc.next_num()?, sc.next_num()?);
                let (x, y) = (sc.next_num()?, sc.next_num()?);
                let (c, end) = if rel {
                    ([cur[0] + x1, cur[1] + y1], [cur[0] + x, cur[1] + y])
                } else {
                    ([x1, y1], [x, y])
                };
                verbs.push(PathVerb::QuadTo(c[0], c[1], end[0], end[1]));
                last_ctrl = Some(c);
                cur = end;
                last_cmd = cmd;
            }
            b'T' | b't' => {
                let rel = cmd == b't';
                let (x, y) = (sc.next_num()?, sc.next_num()?);
                let c = if matches!(last_cmd, b'Q' | b'q' | b'T' | b't') {
                    if let Some(lc) = last_ctrl {
                        [2.0 * cur[0] - lc[0], 2.0 * cur[1] - lc[1]]
                    } else {
                        cur
                    }
                } else {
                    cur
                };
                let end = if rel { [cur[0] + x, cur[1] + y] } else { [x, y] };
                verbs.push(PathVerb::QuadTo(c[0], c[1], end[0], end[1]));
                last_ctrl = Some(c);
                cur = end;
                last_cmd = cmd;
            }
            b'A' | b'a' => {
                let rel = cmd == b'a';
                let rx = sc.next_num()?;
                let ry = sc.next_num()?;
                let rot_deg = sc.next_num()?;
                let large_arc = sc.next_flag()?;
                let sweep = sc.next_flag()?;
                let x = sc.next_num()?;
                let y = sc.next_num()?;
                let end = if rel { [cur[0] + x, cur[1] + y] } else { [x, y] };
                append_arc_cubics(cur, end, rx, ry, rot_deg, large_arc, sweep, &mut verbs);
                cur = end;
                last_ctrl = None;
                last_cmd = cmd;
            }
            b'Z' | b'z' => {
                verbs.push(PathVerb::Close);
                cur = start;
                last_ctrl = None;
                last_cmd = cmd;
                cmd = 0;
            }
            _ => return None,
        }
    }

    (!verbs.is_empty()).then_some(verbs)
}

#[allow(clippy::too_many_arguments)]
fn append_arc_cubics(
    p0: [f32; 2],
    p1: [f32; 2],
    rx_in: f32,
    ry_in: f32,
    rot_deg: f32,
    large_arc: bool,
    sweep: bool,
    out: &mut Vec<PathVerb>,
) {
    let mut rx = rx_in.abs();
    let mut ry = ry_in.abs();
    if rx < 1e-6 || ry < 1e-6 || ((p0[0] - p1[0]).abs() < 1e-6 && (p0[1] - p1[1]).abs() < 1e-6) {
        out.push(PathVerb::LineTo(p1[0], p1[1]));
        return;
    }
    let phi = rot_deg.to_radians();
    let (sin_p, cos_p) = phi.sin_cos();
    let dx2 = 0.5 * (p0[0] - p1[0]);
    let dy2 = 0.5 * (p0[1] - p1[1]);
    let x1p = cos_p * dx2 + sin_p * dy2;
    let y1p = -sin_p * dx2 + cos_p * dy2;

    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }

    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let x1p2 = x1p * x1p;
    let y1p2 = y1p * y1p;
    let num = (rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2).max(0.0);
    let den = (rx2 * y1p2 + ry2 * x1p2).max(1e-12);
    let mut coef = (num / den).sqrt();
    if large_arc == sweep {
        coef = -coef;
    }
    let cxp = coef * (rx * y1p / ry);
    let cyp = coef * (-ry * x1p / rx);
    let cx = cos_p * cxp - sin_p * cyp + 0.5 * (p0[0] + p1[0]);
    let cy = sin_p * cxp + cos_p * cyp + 0.5 * (p0[1] + p1[1]);

    let vec_angle = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let dot = ux * vx + uy * vy;
        let det = ux * vy - uy * vx;
        det.atan2(dot)
    };
    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let theta1 = vec_angle(1.0, 0.0, ux, uy);
    let mut dtheta = vec_angle(ux, uy, vx, vy);
    if !sweep && dtheta > 0.0 {
        dtheta -= core::f32::consts::TAU;
    } else if sweep && dtheta < 0.0 {
        dtheta += core::f32::consts::TAU;
    }

    let segs = (dtheta.abs() / (core::f32::consts::FRAC_PI_2)).ceil().max(1.0) as usize;
    let delta = dtheta / segs as f32;
    let alpha = (4.0 / 3.0) * (delta * 0.25).tan();

    let map_pt = |a: f32| -> [f32; 2] {
        let (sa, ca) = a.sin_cos();
        let ex = rx * ca;
        let ey = ry * sa;
        [cos_p * ex - sin_p * ey + cx, sin_p * ex + cos_p * ey + cy]
    };
    let map_tan = |a: f32| -> [f32; 2] {
        let (sa, ca) = a.sin_cos();
        let tx = -rx * sa;
        let ty = ry * ca;
        [cos_p * tx - sin_p * ty, sin_p * tx + cos_p * ty]
    };

    for s in 0..segs {
        let t0 = theta1 + s as f32 * delta;
        let t1 = t0 + delta;
        let q0 = map_pt(t0);
        let q1 = map_pt(t1);
        let d0 = map_tan(t0);
        let d1 = map_tan(t1);
        let c1 = [q0[0] + alpha * d0[0], q0[1] + alpha * d0[1]];
        let c2 = [q1[0] - alpha * d1[0], q1[1] - alpha * d1[1]];
        out.push(PathVerb::CubicTo(c1[0], c1[1], c2[0], c2[1], q1[0], q1[1]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagonal_polygon_contains_point_matches_rfc_trace() {
        // polygon(0 0, 68% 0, 46% 100%, 0 100%) on a 200x100 box
        let poly = ResolvedClipGeometry::Polygon {
            fill_rule: ClipFillRule::NonZero,
            points: SmallCopyCow::from_slice(&[
                [0.0, 0.0],
                [136.0, 0.0],
                [92.0, 100.0],
                [0.0, 100.0],
            ]),
        };
        // At (90%, 10%) = (180, 10), slanted edge is at x = 136 - 0.1 * 44 = 131.6 < 180 -> outside!
        assert!(!poly.contains_point([180.0, 10.0]));
        // At (30%, 50%) = (60, 50), well inside -> true!
        assert!(poly.contains_point([60.0, 50.0]));
        // Just inside slanted edge at y = 50 (edge at x = 114):
        assert!(poly.contains_point([113.0, 50.0]));
        assert!(!poly.contains_point([115.0, 50.0]));
    }

    #[test]
    fn circle_ellipse_inset_and_path_contains_point() {
        let circle = ResolvedClipGeometry::Circle {
            cx: 50.0,
            cy: 50.0,
            r: 40.0,
        };
        assert!(circle.contains_point([50.0, 50.0]));
        assert!(circle.contains_point([90.0, 50.0]));
        assert!(!circle.contains_point([91.0, 50.0]));
        assert!(!circle.contains_point([5.0, 5.0]));

        let ellipse = ResolvedClipGeometry::Ellipse {
            cx: 50.0,
            cy: 50.0,
            rx: 40.0,
            ry: 20.0,
        };
        assert!(ellipse.contains_point([85.0, 50.0]));
        assert!(!ellipse.contains_point([50.0, 75.0]));

        let inset = ResolvedClipGeometry::Inset {
            rect: [10.0, 10.0, 80.0, 80.0],
            radius: ResolvedCorners::uniform(20.0),
        };
        assert!(inset.contains_point([50.0, 50.0]));
        // Corner (11, 11) is outside the 20px rounded corner of [10..90, 10..90]
        assert!(!inset.contains_point([11.0, 11.0]));

        let verbs = parse_svg_path_verbs("M 0 0 L 100 0 L 100 100 L 0 100 Z").unwrap();
        let path = ResolvedClipGeometry::Path {
            fill_rule: ClipFillRule::NonZero,
            verbs: SmallCopyCow::from_vec(verbs),
        };
        assert!(path.contains_point([50.0, 50.0]));
        assert!(!path.contains_point([120.0, 50.0]));
    }

    #[test]
    fn static_clip_shape_spec_needs_no_drop() {
        assert!(!core::mem::needs_drop::<ClipShapeSpec<StaticStorage>>());
        assert!(!core::mem::needs_drop::<PathVerb>());
    }
}
