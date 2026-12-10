//! Modular Section 11 Transitions & Animation engine for ISS (`#144..#149`):
//! - Exact W3C CSS Easing Functions Level 1 cubic-bezier solver (`eval_cubic_bezier`) and
//!   `steps(count, position)` evaluator (`eval_steps`).
//! - Exact Tailwind CSS v4 `@keyframes` evaluation (`animate-spin`, `animate-ping`,
//!   `animate-pulse`, `animate-bounce`) at any elapsed time `t_secs`.
//! - Real CSS transition interpolation (`interpolate_styles(from, to, elapsed_ms)`) honoring
//!   `transition-property`, `transition-behavior`, `transition-duration`,
//!   `transition-timing-function`, and `transition-delay`.
//! - Ergonomic [`IssContext`] carrying viewport width, dark mode, and animation clock so
//!   animated styles automatically feed into ISS's Milestone 10/12 rendering pipeline.
//! - 100% safe (zero `unsafe`), backend-agnostic (`tiny-skia` and `wgpu`).

use iss_core::{
    AnimationPreset, BgCoord, ColdEffects, ColdFilters, ColdMotionSvg, ColdTransforms,
    CompactShadow, DecorationColor, GridTemplate, GridTrack, GridTrackBound, IssColor, IssLength,
    IssStyle, OptF32, OutlineColor, ShadowColor, ShadowPreset, StepPosition, StyleRef, SvgPaint,
    TransitionBehavior, TransitionProperty, TransitionTiming, Visibility, DEFAULT_BORDER_COLOR,
};

use crate::{IntoIss, IssViewport};

/// Evaluated keyframe animation delta at a specific point in time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimationFrame {
    /// Additional rotation in degrees (e.g. `animate-spin`: `0..360 deg`).
    pub rotate_deg: Option<f32>,
    /// Multiplicative uniform scale factor (e.g. `animate-ping`: `1.0..2.0`).
    pub scale: Option<f32>,
    /// Additional Y translation in percentage of element height (e.g. `animate-bounce`: `-25%..0%`).
    pub translate_y_pct: Option<f32>,
    /// Target opacity value `0.0..=1.0` (e.g. `animate-pulse`: `1.0..0.5`, `animate-ping`: `1.0..0.0`).
    pub opacity: Option<f32>,
}

impl AnimationFrame {
    pub const IDENTITY: Self = Self {
        rotate_deg: None,
        scale: None,
        translate_y_pct: None,
        opacity: None,
    };

    #[inline]
    pub const fn is_identity(&self) -> bool {
        self.rotate_deg.is_none()
            && self.scale.is_none()
            && self.translate_y_pct.is_none()
            && self.opacity.is_none()
    }
}

/// Evaluates a W3C CSS cubic-bezier easing curve `cubic-bezier(x1, y1, x2, y2)` at progress `t` in `[0, 1]`.
///
/// Matches Chromium `gfx::CubicBezier::Solve()` via Newton-Raphson with guaranteed bisection fallback.
#[inline]
pub fn eval_cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    // 0-iteration fast path for linear curves (e.g. cubic-bezier(0, 0, 1, 1) or diagonal control points).
    if (x1 - y1).abs() < 1e-6 && (x2 - y2).abs() < 1e-6 {
        return t;
    }
    let t = f64::from(t);
    let x1 = f64::from(x1).clamp(0.0, 1.0);
    let y1 = f64::from(y1);
    let x2 = f64::from(x2).clamp(0.0, 1.0);
    let y2 = f64::from(y2);

    let cx = 3.0 * x1;
    let bx = 3.0 * (x2 - x1) - cx;
    let ax = 1.0 - cx - bx;

    let cy = 3.0 * y1;
    let by = 3.0 * (y2 - y1) - cy;
    let ay = 1.0 - cy - by;

    let sample_x = |u: f64| ((ax * u + bx) * u + cx) * u;
    let sample_y = |u: f64| ((ay * u + by) * u + cy) * u;
    let sample_dx = |u: f64| (3.0 * ax * u + 2.0 * bx) * u + cx;

    // Fast Newton-Raphson solver.
    let mut u = t;
    for _ in 0..8 {
        let err = sample_x(u) - t;
        if err.abs() < 1e-7 {
            return sample_y(u) as f32;
        }
        let dx = sample_dx(u);
        if dx.abs() < 1e-6 {
            break;
        }
        u -= err / dx;
        if !(0.0..=1.0).contains(&u) {
            break;
        }
    }

    // Guaranteed monotonic bisection fallback.
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    u = t;
    for _ in 0..28 {
        let x = sample_x(u);
        if (x - t).abs() < 1e-7 {
            break;
        }
        if x < t {
            lo = u;
        } else {
            hi = u;
        }
        u = 0.5 * (lo + hi);
    }
    sample_y(u) as f32
}

/// Evaluates a W3C CSS `steps(count, position)` timing function at progress `t` in `[0, 1]`.
#[inline]
pub fn eval_steps(count: u16, pos: StepPosition, t: f32) -> f32 {
    let n = f32::from(count.max(1));
    let t = t.clamp(0.0, 1.0);
    let mut current_step = (t * n).floor();
    if matches!(pos, StepPosition::JumpStart | StepPosition::JumpBoth) {
        current_step += 1.0;
    }
    let jumps = match pos {
        StepPosition::JumpEnd | StepPosition::JumpStart => n,
        StepPosition::JumpNone => (n - 1.0).max(1.0),
        StepPosition::JumpBoth => n + 1.0,
    };
    (current_step.clamp(0.0, jumps) / jumps).clamp(0.0, 1.0)
}

/// Evaluates any [`TransitionTiming`] preset or custom curve at normalized progress `t` in `[0, 1]`.
#[inline]
pub fn eval_timing(
    timing: Option<TransitionTiming>,
    bezier: Option<[f32; 4]>,
    steps: Option<(u16, StepPosition)>,
    t: f32,
) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match timing {
        Some(TransitionTiming::Linear) => t,
        Some(TransitionTiming::In) => eval_cubic_bezier(0.4, 0.0, 1.0, 1.0, t),
        Some(TransitionTiming::Out) => eval_cubic_bezier(0.0, 0.0, 0.2, 1.0, t),
        Some(TransitionTiming::InOut) | None => eval_cubic_bezier(0.4, 0.0, 0.2, 1.0, t),
        Some(TransitionTiming::Initial) => eval_cubic_bezier(0.25, 0.1, 0.25, 1.0, t), // CSS `ease`
        Some(TransitionTiming::CubicBezier) => {
            let [x1, y1, x2, y2] = bezier.unwrap_or([0.4, 0.0, 0.2, 1.0]);
            eval_cubic_bezier(x1, y1, x2, y2, t)
        }
        Some(TransitionTiming::Steps) => {
            let (count, pos) = steps.unwrap_or((1, StepPosition::JumpEnd));
            eval_steps(count, pos, t)
        }
        Some(TransitionTiming::Custom) => t,
    }
}

/// Evaluates an official Tailwind CSS v4 [`AnimationPreset`] at elapsed time `t_secs` (in seconds).
///
/// Exact Tailwind v4 `@keyframes` specifications:
/// - `animate-spin`: `1s linear infinite` (`to { transform: rotate(360deg); }`)
/// - `animate-ping`: `1s cubic-bezier(0, 0, 0.2, 1) infinite` (`75%, 100% { transform: scale(2); opacity: 0; }`)
/// - `animate-pulse`: `2s cubic-bezier(0.4, 0, 0.6, 1) infinite` (`50% { opacity: 0.5; }`)
/// - `animate-bounce`: `1s infinite` (`0%, 100% { translateY(-25%); cubic-bezier(0.8,0,1,1) }`, `50% { none; cubic-bezier(0,0,0.2,1) }`)
pub fn eval_animation_frame(
    preset: AnimationPreset,
    t_secs: f32,
    base_opacity: f32,
) -> AnimationFrame {
    match preset {
        AnimationPreset::None | AnimationPreset::Custom => AnimationFrame::IDENTITY,
        AnimationPreset::Spin => {
            let phase = t_secs.rem_euclid(1.0);
            AnimationFrame {
                rotate_deg: Some(phase * 360.0),
                ..AnimationFrame::IDENTITY
            }
        }
        AnimationPreset::Ping => {
            let phase = t_secs.rem_euclid(1.0);
            let e = if phase < 0.75 {
                eval_cubic_bezier(0.0, 0.0, 0.2, 1.0, phase / 0.75)
            } else {
                1.0
            };
            AnimationFrame {
                scale: Some(1.0 + e),
                opacity: Some((base_opacity * (1.0 - e)).clamp(0.0, 1.0)),
                ..AnimationFrame::IDENTITY
            }
        }
        AnimationPreset::Pulse => {
            let phase = (t_secs / 2.0).rem_euclid(1.0);
            let op = if phase <= 0.5 {
                let e = eval_cubic_bezier(0.4, 0.0, 0.6, 1.0, phase / 0.5);
                base_opacity + (0.5 - base_opacity) * e
            } else {
                let e = eval_cubic_bezier(0.4, 0.0, 0.6, 1.0, (phase - 0.5) / 0.5);
                0.5 + (base_opacity - 0.5) * e
            };
            AnimationFrame {
                opacity: Some(op.clamp(0.0, 1.0)),
                ..AnimationFrame::IDENTITY
            }
        }
        AnimationPreset::Bounce => {
            let phase = t_secs.rem_euclid(1.0);
            let ty_pct = if phase <= 0.5 {
                let e = eval_cubic_bezier(0.8, 0.0, 1.0, 1.0, phase / 0.5);
                -25.0 * (1.0 - e)
            } else {
                let e = eval_cubic_bezier(0.0, 0.0, 0.2, 1.0, (phase - 0.5) / 0.5);
                -25.0 * e
            };
            AnimationFrame {
                translate_y_pct: Some(ty_pct),
                ..AnimationFrame::IDENTITY
            }
        }
    }
}

/// Applies an evaluated animation frame at `t_secs` onto `style`, folding animated `rotate`,
/// `scale`, `translateY(%)`, and `opacity` into the style's Milestone 10/12 rendering properties.
pub fn eval_animation<'s>(style: impl IntoIss<'s>, t_secs: f32) -> IssStyle {
    let sref = style.into_iss();
    let mut out = sref.into_owned();
    apply_animation_time_in_place(&mut out, t_secs);
    out
}

/// Evaluates a custom CSS animation shorthand string (e.g. `"fade-up .22s cubic-bezier(.23,1,.32,1)"`,
/// `"fade-up 220ms var(--ease-out-quint)"`, `"spin 2s linear infinite"`, `"pulse 1.5s infinite"`).
pub fn eval_custom_animation_frame(spec: &str, t_secs: f32, base_opacity: f32) -> AnimationFrame {
    eval_custom_animation_detail(spec, t_secs, base_opacity).0
}

fn parse_css_time_ms(raw: &str) -> Option<f32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(var_inner) = trimmed.strip_prefix("var(").and_then(|s| s.strip_suffix(')')) {
        let (var_name, fb) = match var_inner.split_once(',') {
            Some((n, f)) => (n.trim(), Some(f.trim())),
            None => (var_inner.trim(), None),
        };
        let found = crate::theme_scope::with_active_theme_refs(|themes| {
            for t in themes.iter().rev() {
                if let Some(s) = t.get(var_name).and_then(|v| v.as_str()) {
                    if let Some(ms) = parse_css_time_ms(s) {
                        return Some(ms);
                    }
                } else if let Some(n) = t.get_number(var_name) {
                    return Some(n);
                }
            }
            None
        });
        return found.or_else(|| fb.and_then(parse_css_time_ms));
    }
    if let Some(inner) = trimmed.strip_prefix("calc(").and_then(|s| s.strip_suffix(')')) {
        let expr = inner.trim();
        for op in ['*', '/', '+', '-'] {
            if let Some((lhs, rhs)) = expr.split_once(op) {
                if op == '-' && lhs.trim().is_empty() {
                    continue;
                }
                if let (Some(a), Some(b)) = (
                    parse_css_time_ms(lhs).or_else(|| lhs.trim().parse::<f32>().ok()),
                    parse_css_time_ms(rhs).or_else(|| rhs.trim().parse::<f32>().ok()),
                ) {
                    let res = match op {
                        '+' => a + b,
                        '-' => a - b,
                        '*' => a * b,
                        '/' if b.abs() > 1e-6 => a / b,
                        _ => return None,
                    };
                    return (res.is_finite() && res >= 0.0).then_some(res);
                }
            }
        }
        return parse_css_time_ms(expr);
    }
    if let Some(ms_s) = trimmed.strip_suffix("ms") {
        let v: f32 = ms_s.trim().parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(v);
    }
    if let Some(s_s) = trimmed.strip_suffix('s') {
        let v: f32 = s_s.trim().parse().ok()?;
        return (v.is_finite() && v >= 0.0).then_some(v * 1000.0);
    }
    None
}

fn eval_custom_timing_str(raw: &str, t: f32) -> f32 {
    let trimmed = raw.trim();
    if let Some(var_inner) = trimmed.strip_prefix("var(").and_then(|s| s.strip_suffix(')')) {
        let (var_name, fb) = match var_inner.split_once(',') {
            Some((n, f)) => (n.trim(), Some(f.trim())),
            None => (var_inner.trim(), None),
        };
        let found = crate::theme_scope::with_active_theme_refs(|themes| {
            for th in themes.iter().rev() {
                if let Some(pts) = th.get_ease(var_name) {
                    return Some(eval_cubic_bezier(pts[0], pts[1], pts[2], pts[3], t));
                }
                if let Some(s) = th.get(var_name).and_then(|v| v.as_str()) {
                    return Some(eval_custom_timing_str(s, t));
                }
            }
            None
        });
        if let Some(v) = found {
            return v;
        }
        if let Some(f) = fb {
            return eval_custom_timing_str(f, t);
        }
    }
    match trimmed {
        "linear" => t,
        "ease" => eval_cubic_bezier(0.25, 0.1, 0.25, 1.0, t),
        "ease-in" => eval_cubic_bezier(0.42, 0.0, 1.0, 1.0, t),
        "ease-out" => eval_cubic_bezier(0.0, 0.0, 0.58, 1.0, t),
        "ease-in-out" => eval_cubic_bezier(0.42, 0.0, 0.58, 1.0, t),
        other => {
            if let Some(body) = other
                .strip_prefix("cubic-bezier(")
                .and_then(|s| s.strip_suffix(')'))
            {
                let nums: Vec<f32> = body
                    .split(',')
                    .filter_map(|p| p.trim().parse::<f32>().ok())
                    .collect();
                if nums.len() == 4 {
                    return eval_cubic_bezier(nums[0], nums[1], nums[2], nums[3], t);
                }
            }
            if let Some(body) = other
                .strip_prefix("steps(")
                .and_then(|s| s.strip_suffix(')'))
            {
                let mut parts = body.split(',');
                if let Some(cnt) = parts.next().and_then(|s| s.trim().parse::<u16>().ok()) {
                    let pos = match parts.next().map(str::trim) {
                        Some("start" | "jump-start") => StepPosition::JumpStart,
                        Some("jump-both") => StepPosition::JumpBoth,
                        Some("jump-none") => StepPosition::JumpNone,
                        _ => StepPosition::JumpEnd,
                    };
                    return eval_steps(cnt, pos, t);
                }
            }
            t
        }
    }
}

fn split_anim_tokens(spec: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start: Option<usize> = None;
    for (i, b) in spec.bytes().enumerate() {
        match b {
            b'(' => {
                if start.is_none() {
                    start = Some(i);
                }
                depth += 1;
            }
            b')' => depth = depth.saturating_sub(1),
            b' ' | b'\t' | b'\n' | b'\r' if depth == 0 => {
                if let Some(st) = start.take() {
                    out.push(&spec[st..i]);
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(i);
                }
            }
        }
    }
    if let Some(st) = start {
        out.push(&spec[st..]);
    }
    out
}

fn eval_custom_animation_detail(
    spec: &str,
    t_secs: f32,
    base_opacity: f32,
) -> (AnimationFrame, Option<f32>) {
    let tokens = split_anim_tokens(spec.trim());
    if tokens.is_empty() {
        return (AnimationFrame::IDENTITY, None);
    }
    let mut name: Option<&str> = None;
    let mut duration_s: Option<f32> = None;
    let mut delay_s: f32 = 0.0;
    let mut timing: Option<&str> = None;
    let mut infinite = false;

    for tok in tokens {
        if tok == "infinite" {
            infinite = true;
            continue;
        }
        if matches!(
            tok,
            "normal" | "reverse" | "alternate" | "alternate-reverse" | "both" | "forwards" | "backwards" | "none" | "running" | "paused"
        ) {
            continue;
        }
        if let Some(ms) = parse_css_time_ms(tok) {
            if duration_s.is_none() {
                duration_s = Some(ms / 1000.0);
            } else {
                delay_s = ms / 1000.0;
            }
            continue;
        }
        if matches!(tok, "linear" | "ease" | "ease-in" | "ease-out" | "ease-in-out")
            || tok.starts_with("cubic-bezier(")
            || tok.starts_with("steps(")
            || tok.starts_with("var(")
        {
            timing = Some(tok);
            continue;
        }
        if tok.parse::<f32>().is_ok() {
            continue;
        }
        if name.is_none() {
            name = Some(tok);
        }
    }

    let Some(anim_name) = name else {
        return (AnimationFrame::IDENTITY, None);
    };
    let dur = duration_s.unwrap_or(0.3).max(0.001);
    let elapsed = (t_secs - delay_s).max(0.0);
    let raw_p = if infinite {
        (elapsed / dur).rem_euclid(1.0)
    } else {
        (elapsed / dur).clamp(0.0, 1.0)
    };
    let e = match timing {
        Some(ts) => eval_custom_timing_str(ts, raw_p),
        None => eval_cubic_bezier(0.25, 0.1, 0.25, 1.0, raw_p),
    };

    match anim_name {
        "spin" => (
            AnimationFrame {
                rotate_deg: Some(e * 360.0),
                ..AnimationFrame::IDENTITY
            },
            None,
        ),
        "ping" => (
            AnimationFrame {
                scale: Some(1.0 + e),
                opacity: Some((base_opacity * (1.0 - e)).clamp(0.0, 1.0)),
                ..AnimationFrame::IDENTITY
            },
            None,
        ),
        "pulse" => {
            let wave = if raw_p <= 0.5 {
                raw_p * 2.0
            } else {
                (1.0 - raw_p) * 2.0
            };
            let op = base_opacity + (0.5 - base_opacity) * wave;
            (
                AnimationFrame {
                    opacity: Some(op.clamp(0.0, 1.0)),
                    ..AnimationFrame::IDENTITY
                },
                None,
            )
        }
        "bounce" => (eval_animation_frame(AnimationPreset::Bounce, raw_p, base_opacity), None),
        "fade-up" | "fadeUp" => (
            AnimationFrame {
                opacity: Some((base_opacity * e).clamp(0.0, 1.0)),
                ..AnimationFrame::IDENTITY
            },
            Some(8.0 * (1.0 - e)),
        ),
        "fade-down" | "fadeDown" => (
            AnimationFrame {
                opacity: Some((base_opacity * e).clamp(0.0, 1.0)),
                ..AnimationFrame::IDENTITY
            },
            Some(-8.0 * (1.0 - e)),
        ),
        "fade-in" | "fadeIn" => (
            AnimationFrame {
                opacity: Some((base_opacity * e).clamp(0.0, 1.0)),
                ..AnimationFrame::IDENTITY
            },
            None,
        ),
        "scale-in" | "scaleIn" => (
            AnimationFrame {
                scale: Some(0.95 + 0.05 * e),
                opacity: Some((base_opacity * e).clamp(0.0, 1.0)),
                ..AnimationFrame::IDENTITY
            },
            None,
        ),
        _ => (
            // Unknown named custom keyframe: fade-in smoothly over its duration so it never silently freezes.
            AnimationFrame {
                opacity: Some((base_opacity * e).clamp(0.0, 1.0)),
                ..AnimationFrame::IDENTITY
            },
            None,
        ),
    }
}

pub(crate) fn apply_animation_time_in_place(style: &mut IssStyle, t_secs: f32) {
    let Some(preset) = style.cold.motion_ref().and_then(ColdMotionSvg::animation) else {
        return;
    };
    let base_op = style.hot.opacity.unwrap_or(1.0);
    let (frame, extra_ty_px) = match preset {
        AnimationPreset::Spin
        | AnimationPreset::Ping
        | AnimationPreset::Pulse
        | AnimationPreset::Bounce => (eval_animation_frame(preset, t_secs, base_op), None),
        AnimationPreset::Custom => {
            let Some(spec) = style.as_style_ref().animation_custom().map(str::to_owned) else {
                return;
            };
            eval_custom_animation_detail(&spec, t_secs, base_op)
        }
        AnimationPreset::None => return,
    };
    // Clear the live preset once evaluated so deterministic `IssContext::with_animation_time`
    // and `eval_animation` snapshots do not re-trigger auto-clock playback inside `IssBox`.
    style.cold.make_mut_motion().set_animation(None);
    if !style.decls.is_empty() {
        style
            .decls
            .retain_ops(|op| !matches!(op, iss_core::StyleOp::Animation(_)), |_| true);
        style.recompute_features();
    }

    if let Some(op) = frame.opacity {
        style.hot.opacity = OptF32::some(op);
    }

    if frame.rotate_deg.is_some()
        || frame.scale.is_some()
        || frame.translate_y_pct.is_some()
        || extra_ty_px.is_some()
    {
        let tr = style.cold.make_mut_transforms();
        if let Some(deg) = frame.rotate_deg {
            let cur = tr.rotate().unwrap_or(0.0);
            tr.set_rotate(cur + deg);
        }
        if let Some(sc) = frame.scale {
            let sx = tr.scale_x().unwrap_or(1.0);
            let sy = tr.scale_y().unwrap_or(1.0);
            tr.set_scale_x(sx * sc);
            tr.set_scale_y(sy * sc);
        }
        if let Some(ty_pct) = frame.translate_y_pct {
            let next_y = match tr.translate_y() {
                Some(BgCoord::Percent(p)) => BgCoord::Percent(p + ty_pct),
                _ => BgCoord::Percent(ty_pct),
            };
            tr.set_translate_y(next_y);
        }
        if let Some(ty_px) = extra_ty_px {
            let next_y = match tr.translate_y() {
                Some(BgCoord::Px(p)) => BgCoord::Px(p + ty_px),
                _ => BgCoord::Px(ty_px),
            };
            tr.set_translate_y(next_y);
        }
    }

    let mutated_opacity = frame.opacity.is_some();
    let mutated_rotate = frame.rotate_deg.is_some();
    let mutated_scale = frame.scale.is_some();
    let mutated_translate = frame.translate_y_pct.is_some() || extra_ty_px.is_some();
    if mutated_opacity || mutated_rotate || mutated_scale || mutated_translate {
        style.decls.retain_base_ops(|op| {
            !(matches!(op, iss_core::StyleOp::Animation(_))
                || (mutated_opacity && matches!(op, iss_core::StyleOp::Opacity(_)))
                || (mutated_rotate
                    && matches!(
                        op,
                        iss_core::StyleOp::Rotate(_) | iss_core::StyleOp::RotateNone
                    ))
                || (mutated_scale
                    && matches!(
                        op,
                        iss_core::StyleOp::Scale(_)
                            | iss_core::StyleOp::ScaleX(_)
                            | iss_core::StyleOp::ScaleY(_)
                            | iss_core::StyleOp::ScaleZ(_)
                            | iss_core::StyleOp::Scale3d
                            | iss_core::StyleOp::ScaleNone
                    ))
                || (mutated_translate
                    && matches!(
                        op,
                        iss_core::StyleOp::TranslateY(_) | iss_core::StyleOp::TranslateNone
                    )))
        });
        style.decls.set_has_unbacked_snapshot(true);
    }

    style.recompute_features();
}

#[inline]
fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn lerp_color(a: IssColor, b: IssColor, t: f32) -> IssColor {
    crate::backgrounds::lerp_color_css4(a, b, t)
}

#[derive(Clone, Copy)]
struct TransitionMask {
    bg_color: bool,
    text_color: bool,
    border_color: bool,
    ring_color: bool,
    outline_color: bool,
    decoration_color: bool,
    svg_color: bool,
    opacity: bool,
    shadow: bool,
    transform: bool,
    filters: bool,
    layout: bool,
    visibility: bool,
}

impl TransitionMask {
    const NONE: Self = Self {
        bg_color: false,
        text_color: false,
        border_color: false,
        ring_color: false,
        outline_color: false,
        decoration_color: false,
        svg_color: false,
        opacity: false,
        shadow: false,
        transform: false,
        filters: false,
        layout: false,
        visibility: false,
    };

    const ALL_COLORS: Self = Self {
        bg_color: true,
        text_color: true,
        border_color: true,
        ring_color: true,
        outline_color: true,
        decoration_color: true,
        svg_color: true,
        ..Self::NONE
    };

    const ALL: Self = Self {
        bg_color: true,
        text_color: true,
        border_color: true,
        ring_color: true,
        outline_color: true,
        decoration_color: true,
        svg_color: true,
        opacity: true,
        shadow: true,
        transform: true,
        filters: true,
        layout: true,
        visibility: true,
    };

    fn from_property(prop: TransitionProperty, custom: Option<&str>) -> Self {
        match prop {
            TransitionProperty::None => Self::NONE,
            TransitionProperty::Default => Self {
                opacity: true,
                shadow: true,
                transform: true,
                filters: true,
                ..Self::ALL_COLORS
            },
            TransitionProperty::All => Self::ALL,
            TransitionProperty::Colors => Self::ALL_COLORS,
            TransitionProperty::Opacity => Self {
                opacity: true,
                ..Self::NONE
            },
            TransitionProperty::Shadow => Self {
                shadow: true,
                ..Self::NONE
            },
            TransitionProperty::Transform => Self {
                transform: true,
                ..Self::NONE
            },
            TransitionProperty::Custom => {
                let mut mask = Self::NONE;
                if let Some(list) = custom {
                    for raw in list.split(',') {
                        match raw.trim() {
                            "all" => return Self::ALL,
                            "color" => mask.text_color = true,
                            "background-color" => mask.bg_color = true,
                            "border-color" => {
                                mask.border_color = true;
                                mask.ring_color = true;
                            }
                            "ring-color" => mask.ring_color = true,
                            "outline-color" => mask.outline_color = true,
                            "text-decoration-color" => mask.decoration_color = true,
                            "fill" | "stroke" => mask.svg_color = true,
                            "opacity" => mask.opacity = true,
                            "box-shadow" | "shadow" => mask.shadow = true,
                            "transform" | "translate" | "scale" | "rotate" => mask.transform = true,
                            "filter" | "backdrop-filter" => mask.filters = true,
                            "width" | "height" | "min-width" | "max-width" | "min-height"
                            | "max-height" | "padding" | "margin" | "gap" | "border-radius"
                            | "border-width" | "font-size" | "stroke-width" | "zoom"
                            | "flex-grow" | "flex-shrink" | "flex-basis"
                            | "grid-template-columns" | "grid-template-rows" => {
                                mask.layout = true
                            }
                            "visibility" => mask.visibility = true,
                            other if other.starts_with("--") => {
                                mask.bg_color = true;
                                mask.text_color = true;
                                mask.border_color = true;
                                mask.ring_color = true;
                                mask.outline_color = true;
                                mask.decoration_color = true;
                                mask.svg_color = true;
                                mask.shadow = true;
                                mask.layout = true;
                            }
                            _ => {}
                        }
                    }
                }
                mask
            }
        }
    }
}

fn resolve_shadow_color_value(
    sc: Option<ShadowColor>,
    alpha_override: Option<f32>,
    default_alpha: f32,
    text_color: Option<IssColor>,
) -> IssColor {
    match sc {
        Some(ShadowColor::Color(c)) => match alpha_override {
            Some(a) => c.with_opacity(a),
            None => c,
        },
        Some(ShadowColor::Current) => {
            let c = text_color.unwrap_or(IssColor::BLACK);
            match alpha_override {
                Some(a) => c.with_opacity(a),
                None => c,
            }
        }
        _ => {
            let a = (alpha_override.unwrap_or(default_alpha).clamp(0.0, 1.0) * 255.0).round() as u8;
            IssColor::rgba(0, 0, 0, a)
        }
    }
}

fn extract_primary_shadow(style: &StyleRef<'_>) -> Option<(f32, f32, f32, f32, IssColor)> {
    let preset = style.shadow()?;
    let eff = style.cold_effects();
    let sc = eff.and_then(ColdEffects::shadow_color);
    let sa = eff.and_then(ColdEffects::shadow_alpha);
    match preset {
        ShadowPreset::None => None,
        ShadowPreset::Custom => {
            let e = eff?;
            let cs = e.outer_shadow_custom;
            let mut col = match sc {
                Some(ShadowColor::Color(c)) => c,
                Some(ShadowColor::Current) => style.text_color().unwrap_or(IssColor::BLACK),
                _ => cs.color,
            };
            if let Some(a) = sa {
                col = col.with_opacity(a);
            }
            Some((cs.dx(), cs.dy(), cs.blur(), cs.spread(), col))
        }
        p => {
            let &(dx, dy, blur, spread, def_a) = p.layers().first()?;
            let col = resolve_shadow_color_value(sc, sa, def_a, style.text_color());
            Some((dx, dy, blur, spread, col))
        }
    }
}

/// Computes the total CSS transition duration (`delay_ms + duration_ms`) in milliseconds between
/// `from` and `to` using the exact same resolution rules as [`interpolate_styles`].
///
/// Returns `0.0` when no transition is active or `transition-none` is set.
#[inline]
pub(crate) fn transition_total_ms(from_ref: &StyleRef<'_>, to_ref: &StyleRef<'_>) -> f32 {
    let to_m = to_ref.cold_motion();
    let from_m = from_ref.cold_motion();
    if to_m.is_none() && from_m.is_none() {
        return 0.0;
    }
    let prop_opt = to_m
        .and_then(ColdMotionSvg::transition_property)
        .or_else(|| from_m.and_then(ColdMotionSvg::transition_property));
    if prop_opt == Some(TransitionProperty::None) {
        return 0.0;
    }
    let duration_ms = if let Some(ms) = to_m.and_then(ColdMotionSvg::duration_ms) {
        ms
    } else if let Some(ms) = to_ref.transition_duration_custom().and_then(parse_css_time_ms) {
        ms
    } else if to_m.is_some_and(ColdMotionSvg::duration_initial) {
        0.0
    } else if let Some(ms) = from_m.and_then(ColdMotionSvg::duration_ms) {
        ms
    } else if let Some(ms) = from_ref.transition_duration_custom().and_then(parse_css_time_ms) {
        ms
    } else if from_m.is_some_and(ColdMotionSvg::duration_initial) {
        0.0
    } else if prop_opt.is_some() {
        150.0
    } else {
        0.0
    };
    let delay_ms = to_m
        .and_then(ColdMotionSvg::delay_ms)
        .or_else(|| to_ref.transition_delay_custom().and_then(parse_css_time_ms))
        .or_else(|| from_m.and_then(ColdMotionSvg::delay_ms))
        .or_else(|| from_ref.transition_delay_custom().and_then(parse_css_time_ms))
        .unwrap_or(0.0);
    if duration_ms <= 0.0 {
        delay_ms.max(0.0)
    } else {
        (delay_ms + duration_ms).max(0.0)
    }
}

/// Interpolates between `from` and `to` styles at `elapsed_ms` milliseconds according to CSS
/// Transitions (`transition-property`, `transition-behavior`, `transition-duration`,
/// `transition-timing-function`, and `transition-delay`) and Tailwind CSS v4 defaults
/// (`--default-transition-duration: 150ms`, `--default-transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1)`).
pub fn interpolate_styles<'a, 'b>(
    from: impl IntoIss<'a>,
    to: impl IntoIss<'b>,
    elapsed_ms: f32,
) -> IssStyle {
    let from_ref = from.into_iss();
    let to_ref = to.into_iss();

    let to_m = to_ref.cold_motion();
    let from_m = from_ref.cold_motion();
    if to_m.is_none() && from_m.is_none() {
        return to_ref.into_owned();
    }

    // Resolve each transition parameter independently (`to` overrides `from` only when set),
    // so non-transition ColdMotionSvg fields (e.g. SVG fill/stroke or sr-only) on `to`
    // never shadow `from`'s transition configuration.
    let prop_opt = to_m
        .and_then(ColdMotionSvg::transition_property)
        .or_else(|| from_m.and_then(ColdMotionSvg::transition_property));
    if prop_opt == Some(TransitionProperty::None) {
        return to_ref.into_owned();
    }

    let duration_ms = if let Some(ms) = to_m.and_then(ColdMotionSvg::duration_ms) {
        ms
    } else if let Some(ms) = to_ref.transition_duration_custom().and_then(parse_css_time_ms) {
        ms
    } else if to_m.is_some_and(ColdMotionSvg::duration_initial) {
        0.0
    } else if let Some(ms) = from_m.and_then(ColdMotionSvg::duration_ms) {
        ms
    } else if let Some(ms) = from_ref.transition_duration_custom().and_then(parse_css_time_ms) {
        ms
    } else if from_m.is_some_and(ColdMotionSvg::duration_initial) {
        0.0
    } else if prop_opt.is_some() {
        // Tailwind CSS v4 `--default-transition-duration: 150ms` implied by `transition*`.
        150.0
    } else {
        0.0
    };

    let delay_ms = to_m
        .and_then(ColdMotionSvg::delay_ms)
        .or_else(|| to_ref.transition_delay_custom().and_then(parse_css_time_ms))
        .or_else(|| from_m.and_then(ColdMotionSvg::delay_ms))
        .or_else(|| from_ref.transition_delay_custom().and_then(parse_css_time_ms))
        .unwrap_or(0.0);
    let raw_t = if duration_ms <= 0.0 {
        if elapsed_ms < delay_ms {
            0.0
        } else {
            return to_ref.into_owned();
        }
    } else {
        let t = ((elapsed_ms - delay_ms) / duration_ms).clamp(0.0, 1.0);
        if t >= 1.0 {
            return to_ref.into_owned();
        }
        t
    };

    let (timing_opt, bezier_opt, steps_opt, custom_timing) =
        if let Some(tt) = to_m.and_then(ColdMotionSvg::timing) {
            (
                Some(tt),
                to_m.and_then(ColdMotionSvg::timing_bezier),
                to_m.and_then(ColdMotionSvg::timing_steps),
                to_ref.transition_timing_custom(),
            )
        } else if let Some(tt) = from_m.and_then(ColdMotionSvg::timing) {
            (
                Some(tt),
                from_m.and_then(ColdMotionSvg::timing_bezier),
                from_m.and_then(ColdMotionSvg::timing_steps),
                from_ref.transition_timing_custom(),
            )
        } else if prop_opt.is_some() {
            // Tailwind CSS v4 `--default-transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1)`
            (Some(TransitionTiming::InOut), None, None, None)
        } else {
            // CSS initial `transition-timing-function: ease` when only `duration-*` is set
            (Some(TransitionTiming::Initial), None, None, None)
        };

    let e = if raw_t <= 0.0 {
        0.0
    } else if timing_opt == Some(TransitionTiming::Custom) {
        match custom_timing {
            Some(ct) => eval_custom_timing_str(ct, raw_t),
            None => eval_timing(timing_opt, bezier_opt, steps_opt, raw_t),
        }
    } else {
        eval_timing(timing_opt, bezier_opt, steps_opt, raw_t)
    };

    // Per CSS Transitions, initial `transition-property` is `all` when only `duration-*` is set.
    let prop = prop_opt.unwrap_or(TransitionProperty::All);
    let custom_prop = to_ref
        .transition_property_custom()
        .or_else(|| from_ref.transition_property_custom());
    let mask = TransitionMask::from_property(prop, custom_prop);
    let discrete = to_m
        .and_then(ColdMotionSvg::transition_behavior)
        .or_else(|| from_m.and_then(ColdMotionSvg::transition_behavior))
        == Some(TransitionBehavior::Discrete);

    let mut out = if discrete && e < 0.5 {
        from_ref.clone().into_owned()
    } else {
        to_ref.clone().into_owned()
    };

    // Colors: bg, text_color, border_color (+ per-side), ring/inset-ring, outline, decoration, svg
    if mask.bg_color && (from_ref.bg().is_some() || to_ref.bg().is_some()) {
        let a = from_ref.bg().unwrap_or(IssColor::TRANSPARENT);
        let b = to_ref.bg().unwrap_or(IssColor::TRANSPARENT);
        out.hot.bg = lerp_color(a, b, e);
        out.hot.flags.set_has_bg(true);
    }
    if mask.text_color {
        match (from_ref.text_color(), to_ref.text_color()) {
            (Some(a), Some(b)) => {
                out.hot.text_color = lerp_color(a, b, e);
                out.hot.flags.set_has_text_color(true);
            }
            (None, Some(_)) if raw_t <= 0.0 => {
                out.hot.flags.set_has_text_color(false);
            }
            (Some(a), None) if raw_t <= 0.0 => {
                out.hot.text_color = a;
                out.hot.flags.set_has_text_color(true);
            }
            _ => {}
        }
    }
    if mask.border_color {
        if from_ref.border_color().is_some() || to_ref.border_color().is_some() {
            let a = from_ref.border_color().unwrap_or_else(|| {
                from_ref.text_color().unwrap_or(if from_ref.has_any_border_width_set() {
                    DEFAULT_BORDER_COLOR
                } else {
                    IssColor::TRANSPARENT
                })
            });
            let b = to_ref.border_color().unwrap_or_else(|| {
                to_ref.text_color().unwrap_or(if to_ref.has_any_border_width_set() {
                    DEFAULT_BORDER_COLOR
                } else {
                    IssColor::TRANSPARENT
                })
            });
            out.hot.border_color = lerp_color(a, b, e);
            out.hot.flags.set_has_border_color(true);
        }
        let fb = from_ref.cold_border();
        let tb = to_ref.cold_border();
        if fb.is_some() || tb.is_some() {
            for side in 0..4 {
                let fa = fb.and_then(|b| b.side_color(side));
                let ta = tb.and_then(|b| b.side_color(side));
                if fa.is_some() || ta.is_some() {
                    let a = fa
                        .or_else(|| from_ref.border_color())
                        .or_else(|| from_ref.text_color())
                        .unwrap_or(IssColor::TRANSPARENT);
                    let b = ta
                        .or_else(|| to_ref.border_color())
                        .or_else(|| to_ref.text_color())
                        .unwrap_or(IssColor::TRANSPARENT);
                    out.cold
                        .make_mut_border()
                        .set_side_color(1u8 << side, lerp_color(a, b, e));
                }
            }
        }
    }
    if mask.ring_color {
        if from_ref.ring_color().is_some() || to_ref.ring_color().is_some() {
            let a = from_ref
                .ring_color()
                .or_else(|| from_ref.text_color())
                .unwrap_or(IssColor::TRANSPARENT);
            let b = to_ref
                .ring_color()
                .or_else(|| to_ref.text_color())
                .unwrap_or(IssColor::TRANSPARENT);
            out.cold.make_mut().set_ring_color(Some(lerp_color(a, b, e)));
            if out.cold.effects_ref().is_some() {
                out.cold.make_mut_effects().set_ring_color_keyword(None);
            }
        }
        let fir = from_ref.inset_ring_color();
        let tir = to_ref.inset_ring_color();
        if fir.is_some() || tir.is_some() {
            let resolve_ir = |sc: Option<ShadowColor>, tc: Option<IssColor>| match sc {
                Some(ShadowColor::Color(c)) => c,
                Some(ShadowColor::Current) => tc.unwrap_or(IssColor::TRANSPARENT),
                _ => IssColor::TRANSPARENT,
            };
            let a = resolve_ir(fir, from_ref.text_color());
            let b = resolve_ir(tir, to_ref.text_color());
            out.cold
                .make_mut_effects()
                .set_inset_ring_color(Some(ShadowColor::Color(lerp_color(a, b, e))));
        }
    }
    if mask.outline_color {
        let fo = from_ref.outline_color();
        let to_oc = to_ref.outline_color();
        if fo.is_some() || to_oc.is_some() {
            let resolve_oc = |oc: Option<OutlineColor>, tc: Option<IssColor>| match oc {
                Some(OutlineColor::Color(c)) => c,
                Some(OutlineColor::Current) => tc.unwrap_or(IssColor::TRANSPARENT),
                _ => tc.unwrap_or(IssColor::TRANSPARENT),
            };
            let a = resolve_oc(fo, from_ref.text_color());
            let b = resolve_oc(to_oc, to_ref.text_color());
            out.cold.make_mut_border().outline_color =
                Some(OutlineColor::Color(lerp_color(a, b, e)));
        }
    }
    if mask.decoration_color {
        let fd = from_ref.decoration_color();
        let td = to_ref.decoration_color();
        if fd.is_some() || td.is_some() {
            let resolve_dc = |dc: Option<DecorationColor>, tc: Option<IssColor>| match dc {
                Some(DecorationColor::Color(c)) => c,
                Some(DecorationColor::Current) => tc.unwrap_or(IssColor::TRANSPARENT),
                _ => tc.unwrap_or(IssColor::TRANSPARENT),
            };
            let a = resolve_dc(fd, from_ref.text_color());
            let b = resolve_dc(td, to_ref.text_color());
            out.typo.make_mut().decoration_color =
                Some(DecorationColor::Color(lerp_color(a, b, e)));
        }
    }
    if mask.svg_color {
        let svg_fill_lerp = match (from_ref.svg_fill(), to_ref.svg_fill()) {
            (Some(SvgPaint::Color(a)), Some(SvgPaint::Color(b))) => Some(lerp_color(a, b, e)),
            _ => None,
        };
        let svg_stroke_lerp = match (from_ref.svg_stroke(), to_ref.svg_stroke()) {
            (Some(SvgPaint::Color(a)), Some(SvgPaint::Color(b))) => Some(lerp_color(a, b, e)),
            _ => None,
        };
        if svg_fill_lerp.is_some() || svg_stroke_lerp.is_some() {
            let m = out.cold.make_mut_motion();
            if let Some(c) = svg_fill_lerp {
                m.set_fill(Some(SvgPaint::Color(c)));
            }
            if let Some(c) = svg_stroke_lerp {
                m.set_stroke(Some(SvgPaint::Color(c)));
            }
        }
    }

    // Opacity
    if mask.opacity && (from_ref.opacity().is_some() || to_ref.opacity().is_some()) {
        let a = from_ref.opacity().unwrap_or(1.0);
        let b = to_ref.opacity().unwrap_or(1.0);
        out.hot.opacity = OptF32::some(lerp_f32(a, b, e).clamp(0.0, 1.0));
    }

    // Shadow geometry + color + alpha interpolation across presets, none, and custom shadows
    if mask.shadow {
        let fp = from_ref.shadow();
        let tp = to_ref.shadow();
        if raw_t <= 0.0 {
            out.hot.flags.set_shadow(fp);
            if let Some(fe) = from_ref.cold_effects() {
                let oe = out.cold.make_mut_effects();
                oe.outer_shadow_custom = fe.outer_shadow_custom;
                oe.set_shadow_color(fe.shadow_color());
                oe.shadow_alpha_q = fe.shadow_alpha_q;
            } else if out.cold.effects_ref().is_some() {
                let oe = out.cold.make_mut_effects();
                oe.outer_shadow_custom = CompactShadow::ZERO;
                oe.set_shadow_color(None);
                oe.shadow_alpha_q = ColdEffects::ALPHA_UNSET;
            }
        } else if fp == tp
            && matches!(fp, Some(p) if p != ShadowPreset::None && p != ShadowPreset::Custom)
        {
            let def_a = fp
                .and_then(|p| p.layers().first().map(|l| l.4))
                .unwrap_or(0.1);
            let fe = from_ref.cold_effects();
            let te = to_ref.cold_effects();
            let fsc = fe.and_then(ColdEffects::shadow_color);
            let tsc = te.and_then(ColdEffects::shadow_color);
            let fsa = fe.and_then(ColdEffects::shadow_alpha);
            let tsa = te.and_then(ColdEffects::shadow_alpha);
            if fsc.is_some() || tsc.is_some() {
                let fc = resolve_shadow_color_value(fsc, fsa, def_a, from_ref.text_color());
                let tc = resolve_shadow_color_value(tsc, tsa, def_a, to_ref.text_color());
                let oe = out.cold.make_mut_effects();
                oe.set_shadow_color(Some(ShadowColor::Color(lerp_color(fc, tc, e))));
                oe.shadow_alpha_q = ColdEffects::ALPHA_UNSET;
            } else if fsa.is_some() || tsa.is_some() {
                let fa = fsa.unwrap_or(def_a);
                let ta = tsa.unwrap_or(def_a);
                out.cold.make_mut_effects().shadow_alpha_q =
                    ColdEffects::encode_alpha(lerp_f32(fa, ta, e));
            }
        } else {
            let fg = extract_primary_shadow(&from_ref);
            let tg = extract_primary_shadow(&to_ref);
            if fg.is_some() || tg.is_some() {
                let (a, b) = match (fg, tg) {
                    (Some(a), Some(b)) => (a, b),
                    (None, Some((dx, dy, blur, spread, col))) => (
                        (0.0, 0.0, 0.0, 0.0, IssColor::rgba(col.r, col.g, col.b, 0)),
                        (dx, dy, blur, spread, col),
                    ),
                    (Some((dx, dy, blur, spread, col)), None) => (
                        (dx, dy, blur, spread, col),
                        (0.0, 0.0, 0.0, 0.0, IssColor::rgba(col.r, col.g, col.b, 0)),
                    ),
                    (None, None) => unreachable!(),
                };
                out.hot.flags.set_shadow(Some(ShadowPreset::Custom));
                let oe = out.cold.make_mut_effects();
                oe.outer_shadow_custom = CompactShadow::from_px(
                    lerp_f32(a.0, b.0, e),
                    lerp_f32(a.1, b.1, e),
                    lerp_f32(a.2, b.2, e).max(0.0),
                    lerp_f32(a.3, b.3, e),
                    lerp_color(a.4, b.4, e),
                );
                oe.set_shadow_color(None);
                oe.shadow_alpha_q = ColdEffects::ALPHA_UNSET;
            }
        }
    }

    // Filter & backdrop-filter numeric interpolation (`transition-all` / `transition` / `transition-[filter]`)
    if mask.filters && (from_ref.cold_filters().is_some() || to_ref.cold_filters().is_some()) {
        let ff = from_ref.cold_filters().unwrap_or(&ColdFilters::EMPTY);
        let tf = to_ref.cold_filters().unwrap_or(&ColdFilters::EMPTY);
        let has_any_filter = ff.blur().is_some()
            || tf.blur().is_some()
            || ff.brightness().is_some()
            || tf.brightness().is_some()
            || ff.contrast().is_some()
            || tf.contrast().is_some()
            || ff.saturate().is_some()
            || tf.saturate().is_some()
            || ff.grayscale().is_some()
            || tf.grayscale().is_some()
            || ff.sepia().is_some()
            || tf.sepia().is_some()
            || ff.invert().is_some()
            || tf.invert().is_some()
            || ff.hue_rotate().is_some()
            || tf.hue_rotate().is_some()
            || ff.backdrop_blur().is_some()
            || tf.backdrop_blur().is_some()
            || ff.backdrop_brightness().is_some()
            || tf.backdrop_brightness().is_some()
            || ff.backdrop_contrast().is_some()
            || tf.backdrop_contrast().is_some()
            || ff.backdrop_saturate().is_some()
            || tf.backdrop_saturate().is_some()
            || ff.backdrop_grayscale().is_some()
            || tf.backdrop_grayscale().is_some()
            || ff.backdrop_sepia().is_some()
            || tf.backdrop_sepia().is_some()
            || ff.backdrop_invert().is_some()
            || tf.backdrop_invert().is_some()
            || ff.backdrop_hue_rotate().is_some()
            || tf.backdrop_hue_rotate().is_some()
            || ff.backdrop_opacity().is_some()
            || tf.backdrop_opacity().is_some();
        if has_any_filter {
            let of = out.cold.make_mut_filters();
            if ff.blur().is_some() || tf.blur().is_some() {
                of.set_blur(lerp_f32(ff.blur().unwrap_or(0.0), tf.blur().unwrap_or(0.0), e).max(0.0));
            }
            if ff.brightness().is_some() || tf.brightness().is_some() {
                of.set_brightness(
                    lerp_f32(ff.brightness().unwrap_or(1.0), tf.brightness().unwrap_or(1.0), e)
                        .max(0.0),
                );
            }
            if ff.contrast().is_some() || tf.contrast().is_some() {
                of.set_contrast(
                    lerp_f32(ff.contrast().unwrap_or(1.0), tf.contrast().unwrap_or(1.0), e)
                        .max(0.0),
                );
            }
            if ff.saturate().is_some() || tf.saturate().is_some() {
                of.set_saturate(
                    lerp_f32(ff.saturate().unwrap_or(1.0), tf.saturate().unwrap_or(1.0), e)
                        .max(0.0),
                );
            }
            if ff.grayscale().is_some() || tf.grayscale().is_some() {
                of.set_grayscale(
                    lerp_f32(ff.grayscale().unwrap_or(0.0), tf.grayscale().unwrap_or(0.0), e)
                        .clamp(0.0, 1.0),
                );
            }
            if ff.sepia().is_some() || tf.sepia().is_some() {
                of.set_sepia(
                    lerp_f32(ff.sepia().unwrap_or(0.0), tf.sepia().unwrap_or(0.0), e)
                        .clamp(0.0, 1.0),
                );
            }
            if ff.invert().is_some() || tf.invert().is_some() {
                of.set_invert(
                    lerp_f32(ff.invert().unwrap_or(0.0), tf.invert().unwrap_or(0.0), e)
                        .clamp(0.0, 1.0),
                );
            }
            if ff.hue_rotate().is_some() || tf.hue_rotate().is_some() {
                of.set_hue_rotate(lerp_f32(
                    ff.hue_rotate().unwrap_or(0.0),
                    tf.hue_rotate().unwrap_or(0.0),
                    e,
                ));
            }
            if ff.backdrop_blur().is_some() || tf.backdrop_blur().is_some() {
                of.set_backdrop_blur(
                    lerp_f32(
                        ff.backdrop_blur().unwrap_or(0.0),
                        tf.backdrop_blur().unwrap_or(0.0),
                        e,
                    )
                    .max(0.0),
                );
            }
            if ff.backdrop_brightness().is_some() || tf.backdrop_brightness().is_some() {
                of.set_backdrop_brightness(
                    lerp_f32(
                        ff.backdrop_brightness().unwrap_or(1.0),
                        tf.backdrop_brightness().unwrap_or(1.0),
                        e,
                    )
                    .max(0.0),
                );
            }
            if ff.backdrop_contrast().is_some() || tf.backdrop_contrast().is_some() {
                of.set_backdrop_contrast(
                    lerp_f32(
                        ff.backdrop_contrast().unwrap_or(1.0),
                        tf.backdrop_contrast().unwrap_or(1.0),
                        e,
                    )
                    .max(0.0),
                );
            }
            if ff.backdrop_saturate().is_some() || tf.backdrop_saturate().is_some() {
                of.set_backdrop_saturate(
                    lerp_f32(
                        ff.backdrop_saturate().unwrap_or(1.0),
                        tf.backdrop_saturate().unwrap_or(1.0),
                        e,
                    )
                    .max(0.0),
                );
            }
            if ff.backdrop_grayscale().is_some() || tf.backdrop_grayscale().is_some() {
                of.set_backdrop_grayscale(
                    lerp_f32(
                        ff.backdrop_grayscale().unwrap_or(0.0),
                        tf.backdrop_grayscale().unwrap_or(0.0),
                        e,
                    )
                    .clamp(0.0, 1.0),
                );
            }
            if ff.backdrop_sepia().is_some() || tf.backdrop_sepia().is_some() {
                of.set_backdrop_sepia(
                    lerp_f32(
                        ff.backdrop_sepia().unwrap_or(0.0),
                        tf.backdrop_sepia().unwrap_or(0.0),
                        e,
                    )
                    .clamp(0.0, 1.0),
                );
            }
            if ff.backdrop_invert().is_some() || tf.backdrop_invert().is_some() {
                of.set_backdrop_invert(
                    lerp_f32(
                        ff.backdrop_invert().unwrap_or(0.0),
                        tf.backdrop_invert().unwrap_or(0.0),
                        e,
                    )
                    .clamp(0.0, 1.0),
                );
            }
            if ff.backdrop_hue_rotate().is_some() || tf.backdrop_hue_rotate().is_some() {
                of.set_backdrop_hue_rotate(lerp_f32(
                    ff.backdrop_hue_rotate().unwrap_or(0.0),
                    tf.backdrop_hue_rotate().unwrap_or(0.0),
                    e,
                ));
            }
            if ff.backdrop_opacity().is_some() || tf.backdrop_opacity().is_some() {
                of.set_backdrop_opacity(
                    lerp_f32(
                        ff.backdrop_opacity().unwrap_or(1.0),
                        tf.backdrop_opacity().unwrap_or(1.0),
                        e,
                    )
                    .clamp(0.0, 1.0),
                );
            }
        }
    }

    // Transforms: skip cold slab completely when neither `from` nor `to` has transforms,
    // and borrow `make_mut_transforms()` once instead of repeatedly per channel.
    if mask.transform
        && (from_ref.cold_transforms().is_some() || to_ref.cold_transforms().is_some())
    {
        let ft = from_ref.cold_transforms().unwrap_or(&ColdTransforms::EMPTY);
        let tt = to_ref.cold_transforms().unwrap_or(&ColdTransforms::EMPTY);

        let has_any = ft.rotate().is_some()
            || tt.rotate().is_some()
            || ft.rotate_x().is_some()
            || tt.rotate_x().is_some()
            || ft.rotate_y().is_some()
            || tt.rotate_y().is_some()
            || ft.rotate_z().is_some()
            || tt.rotate_z().is_some()
            || ft.scale_x().is_some()
            || tt.scale_x().is_some()
            || ft.scale_y().is_some()
            || tt.scale_y().is_some()
            || ft.scale_z().is_some()
            || tt.scale_z().is_some()
            || ft.skew_x().is_some()
            || tt.skew_x().is_some()
            || ft.skew_y().is_some()
            || tt.skew_y().is_some()
            || ft.translate_x().is_some()
            || tt.translate_x().is_some()
            || ft.translate_y().is_some()
            || tt.translate_y().is_some()
            || ft.translate_z().is_some()
            || tt.translate_z().is_some();

        if has_any {
            let tr = out.cold.make_mut_transforms();
            if ft.rotate().is_some() || tt.rotate().is_some() {
                tr.set_rotate(lerp_f32(ft.rotate().unwrap_or(0.0), tt.rotate().unwrap_or(0.0), e));
            }
            if ft.rotate_x().is_some() || tt.rotate_x().is_some() {
                tr.set_rotate_x(lerp_f32(ft.rotate_x().unwrap_or(0.0), tt.rotate_x().unwrap_or(0.0), e));
            }
            if ft.rotate_y().is_some() || tt.rotate_y().is_some() {
                tr.set_rotate_y(lerp_f32(ft.rotate_y().unwrap_or(0.0), tt.rotate_y().unwrap_or(0.0), e));
            }
            if ft.rotate_z().is_some() || tt.rotate_z().is_some() {
                tr.set_rotate_z(lerp_f32(ft.rotate_z().unwrap_or(0.0), tt.rotate_z().unwrap_or(0.0), e));
            }
            if ft.scale_x().is_some() || tt.scale_x().is_some() {
                tr.set_scale_x(lerp_f32(ft.scale_x().unwrap_or(1.0), tt.scale_x().unwrap_or(1.0), e));
            }
            if ft.scale_y().is_some() || tt.scale_y().is_some() {
                tr.set_scale_y(lerp_f32(ft.scale_y().unwrap_or(1.0), tt.scale_y().unwrap_or(1.0), e));
            }
            if ft.scale_z().is_some() || tt.scale_z().is_some() {
                tr.set_scale_z(lerp_f32(ft.scale_z().unwrap_or(1.0), tt.scale_z().unwrap_or(1.0), e));
            }
            if ft.skew_x().is_some() || tt.skew_x().is_some() {
                tr.set_skew_x(lerp_f32(ft.skew_x().unwrap_or(0.0), tt.skew_x().unwrap_or(0.0), e));
            }
            if ft.skew_y().is_some() || tt.skew_y().is_some() {
                tr.set_skew_y(lerp_f32(ft.skew_y().unwrap_or(0.0), tt.skew_y().unwrap_or(0.0), e));
            }
            if let Some(tx) = lerp_opt_coord(ft.translate_x(), tt.translate_x(), e) {
                tr.set_translate_x(tx);
            }
            if let Some(ty) = lerp_opt_coord(ft.translate_y(), tt.translate_y(), e) {
                tr.set_translate_y(ty);
            }
            if ft.translate_z().is_some() || tt.translate_z().is_some() {
                tr.set_translate_z(lerp_f32(
                    ft.translate_z().unwrap_or(0.0),
                    tt.translate_z().unwrap_or(0.0),
                    e,
                ));
            }
        }
    }

    // W3C CSS Transitions Level 1 `visibility` interpolation: stays `Visible` throughout
    // `(0, 1)` when transitioning to or from `Visible` (e.g. `transition-[opacity,visibility]`).
    if mask.visibility {
        let fv = from_ref.visibility().unwrap_or(Visibility::Visible);
        let tv = to_ref.visibility().unwrap_or(Visibility::Visible);
        if fv != tv {
            let eff_vis = if raw_t <= 0.0 {
                fv
            } else if raw_t < 1.0 && (fv == Visibility::Visible || tv == Visibility::Visible) {
                Visibility::Visible
            } else {
                tv
            };
            out.cold.make_mut().set_visibility(Some(eff_vis));
        }
    }

    // Numeric layout properties (`transition-all` or custom layout transition)
    if mask.layout {
        if from_ref.has_padding() || to_ref.has_padding() {
            let fp = from_ref.resolved_padding();
            let tp = to_ref.resolved_padding();
            for i in 0..4 {
                out.hot.pad[i] = OptF32::some(lerp_f32(fp[i], tp[i], e));
            }
        }
        if from_ref.has_margin() || to_ref.has_margin() {
            let fm = from_ref.resolved_margin();
            let tm = to_ref.resolved_margin();
            for i in 0..4 {
                out.hot.margin[i] = OptF32::some(lerp_f32(fm[i], tm[i], e));
            }
        }
        if from_ref.gap_x().is_some() || to_ref.gap_x().is_some() {
            out.hot.gap[0] = OptF32::some(
                lerp_f32(from_ref.gap_x().unwrap_or(0.0), to_ref.gap_x().unwrap_or(0.0), e)
                    .max(0.0),
            );
        }
        if from_ref.gap_y().is_some() || to_ref.gap_y().is_some() {
            out.hot.gap[1] = OptF32::some(
                lerp_f32(from_ref.gap_y().unwrap_or(0.0), to_ref.gap_y().unwrap_or(0.0), e)
                    .max(0.0),
            );
        }
        if let Some(w) = lerp_opt_length(from_ref.width(), to_ref.width(), e) {
            out.hot.width = Some(w);
        }
        if let Some(h) = lerp_opt_length(from_ref.height(), to_ref.height(), e) {
            out.hot.height = Some(h);
        }
        if let Some(mw) = lerp_opt_length(from_ref.min_width(), to_ref.min_width(), e) {
            out.cold.make_mut().min_width = Some(mw);
        }
        if let Some(mw) = lerp_opt_length(from_ref.max_width(), to_ref.max_width(), e) {
            out.cold.make_mut().max_width = Some(mw);
        }
        if let Some(mh) = lerp_opt_length(from_ref.min_height(), to_ref.min_height(), e) {
            out.cold.make_mut().min_height = Some(mh);
        }
        if let Some(mh) = lerp_opt_length(from_ref.max_height(), to_ref.max_height(), e) {
            out.cold.make_mut().max_height = Some(mh);
        }
        if from_ref.flex_grow().is_some() || to_ref.flex_grow().is_some() {
            let a = from_ref.flex_grow().unwrap_or(0.0);
            let b = to_ref.flex_grow().unwrap_or(0.0);
            out.cold.make_mut().flex_grow = OptF32::some(lerp_f32(a, b, e).max(0.0));
        }
        if from_ref.flex_shrink().is_some() || to_ref.flex_shrink().is_some() {
            let a = from_ref.flex_shrink().unwrap_or(1.0);
            let b = to_ref.flex_shrink().unwrap_or(1.0);
            out.cold.make_mut().flex_shrink = OptF32::some(lerp_f32(a, b, e).max(0.0));
        }
        if let Some(fb) = lerp_opt_length(from_ref.flex_basis(), to_ref.flex_basis(), e) {
            out.cold.make_mut().flex_basis = Some(fb);
        }
        if let (Some(ft), Some(tt)) = (
            from_ref.grid_template_columns(),
            to_ref.grid_template_columns(),
        ) {
            if let Some(interp) = lerp_grid_template(ft, tt, e) {
                out.cold.make_mut_grid().grid_template_columns = Some(interp);
            }
        }
        if let (Some(ft), Some(tt)) = (from_ref.grid_template_rows(), to_ref.grid_template_rows()) {
            if let Some(interp) = lerp_grid_template(ft, tt, e) {
                out.cold.make_mut_grid().grid_template_rows = Some(interp);
            }
        }
        if from_ref.has_border_radius() || to_ref.has_border_radius() {
            let interp = from_ref
                .authored_border_radius()
                .interpolate(to_ref.authored_border_radius(), e)
                .as_authored_raw();
            for (dst, &val) in out.hot.border_radius.iter_mut().zip(&interp) {
                *dst = OptF32::some(val);
            }
        }
        if from_ref.has_any_border_width_set() || to_ref.has_any_border_width_set() {
            let fb = from_ref.resolved_border_widths();
            let tb = to_ref.resolved_border_widths();
            for i in 0..4 {
                out.hot.border_width[i] = OptF32::some(lerp_f32(fb[i], tb[i], e).max(0.0));
            }
        }
        if let (Some(a), Some(b)) = (from_ref.font_size(), to_ref.font_size()) {
            out.hot.font_size = OptF32::some(lerp_f32(a, b, e).max(1.0));
        }
        if let (Some(a), Some(b)) = (from_ref.svg_stroke_width(), to_ref.svg_stroke_width()) {
            let is_px = to_ref.svg_stroke_width_is_px();
            out.cold
                .make_mut_motion()
                .set_stroke_width(lerp_f32(a, b, e).max(0.0), is_px);
        }
        if from_ref.zoom().is_some() || to_ref.zoom().is_some() {
            let a = from_ref.zoom().unwrap_or(1.0);
            let b = to_ref.zoom().unwrap_or(1.0);
            out.cold
                .make_mut_transforms()
                .set_zoom(lerp_f32(a, b, e).max(0.05));
        }
    }

    out.decls.retain_base_ops(|_| false);
    out.decls.set_has_unbacked_snapshot(true);
    out.recompute_features();
    out
}

fn lerp_opt_length(a: Option<IssLength>, b: Option<IssLength>, t: f32) -> Option<IssLength> {
    match (a, b) {
        (Some(IssLength::Px(va)), Some(IssLength::Px(vb))) => {
            Some(IssLength::Px(lerp_f32(va, vb, t).max(0.0)))
        }
        (Some(IssLength::Percent(va)), Some(IssLength::Percent(vb))) => {
            Some(IssLength::Percent(lerp_f32(va, vb, t).max(0.0)))
        }
        _ => None,
    }
}

fn lerp_grid_track_bound(a: GridTrackBound, b: GridTrackBound, t: f32) -> Option<GridTrackBound> {
    match (a, b) {
        (GridTrackBound::Px(va), GridTrackBound::Px(vb)) => {
            Some(GridTrackBound::Px(lerp_f32(va, vb, t).max(0.0)))
        }
        (GridTrackBound::Percent(va), GridTrackBound::Percent(vb)) => {
            Some(GridTrackBound::Percent(lerp_f32(va, vb, t).max(0.0)))
        }
        (GridTrackBound::Fr(va), GridTrackBound::Fr(vb)) => {
            Some(GridTrackBound::Fr(lerp_f32(va, vb, t).max(0.0)))
        }
        (x, y) if x == y => Some(x),
        _ => None,
    }
}

fn lerp_grid_track(a: GridTrack, b: GridTrack, t: f32) -> Option<GridTrack> {
    match (a, b) {
        (GridTrack::Px(va), GridTrack::Px(vb)) => Some(GridTrack::Px(lerp_f32(va, vb, t).max(0.0))),
        (GridTrack::Percent(va), GridTrack::Percent(vb)) => {
            Some(GridTrack::Percent(lerp_f32(va, vb, t).max(0.0)))
        }
        (GridTrack::Fr(va), GridTrack::Fr(vb)) => Some(GridTrack::Fr(lerp_f32(va, vb, t).max(0.0))),
        (GridTrack::MinMax(a0, a1), GridTrack::MinMax(b0, b1)) => Some(GridTrack::MinMax(
            lerp_grid_track_bound(a0, b0, t)?,
            lerp_grid_track_bound(a1, b1, t)?,
        )),
        (x, y) if x == y => Some(x),
        _ => None,
    }
}

fn lerp_grid_template(a: GridTemplate, b: GridTemplate, t: f32) -> Option<GridTemplate> {
    let n = a.track_count();
    if n == 0 || n != b.track_count() {
        return None;
    }
    let mut tracks = Vec::with_capacity(n);
    for i in 0..n {
        tracks.push(lerp_grid_track(a.track_at(i)?, b.track_at(i)?, t)?);
    }
    Some(GridTemplate::from_tracks(&tracks))
}

fn lerp_opt_coord(a: Option<BgCoord>, b: Option<BgCoord>, t: f32) -> Option<BgCoord> {
    match (a, b) {
        (None, None) => None,
        (Some(BgCoord::Px(va)), Some(BgCoord::Px(vb))) => Some(BgCoord::Px(lerp_f32(va, vb, t))),
        (Some(BgCoord::Percent(va)), Some(BgCoord::Percent(vb))) => {
            Some(BgCoord::Percent(lerp_f32(va, vb, t)))
        }
        (Some(BgCoord::Px(va)), None) => Some(BgCoord::Px(lerp_f32(va, 0.0, t))),
        (None, Some(BgCoord::Px(vb))) => Some(BgCoord::Px(lerp_f32(0.0, vb, t))),
        (Some(BgCoord::Percent(va)), None) => Some(BgCoord::Percent(lerp_f32(va, 0.0, t))),
        (None, Some(BgCoord::Percent(vb))) => Some(BgCoord::Percent(lerp_f32(0.0, vb, t))),
        (_, Some(other)) => Some(other),
    }
}

/// Complete rendering context combining responsive viewport width, dark mode theme, and an
/// optional animation clock (in seconds) for evaluating Tailwind CSS v4 `animate-*` utilities.
#[derive(Debug, Clone, PartialEq)]
pub struct IssContext {
    pub viewport: IssViewport,
    pub animation_time_secs: Option<f32>,
}

impl IssContext {
    #[inline]
    pub const fn new(width: f32) -> Self {
        Self {
            viewport: IssViewport::new(width),
            animation_time_secs: None,
        }
    }

    #[inline]
    pub const fn with_theme(width: f32, is_dark: bool) -> Self {
        Self {
            viewport: IssViewport::with_theme(width, is_dark),
            animation_time_secs: None,
        }
    }

    #[inline]
    pub const fn from_viewport(viewport: IssViewport) -> Self {
        Self {
            viewport,
            animation_time_secs: None,
        }
    }

    /// Attaches an animation timestamp (in seconds) used to evaluate active `animate-*` styles.
    #[inline]
    pub const fn with_animation_time(mut self, secs: f32) -> Self {
        self.animation_time_secs = Some(secs);
        self
    }

    /// Resolves responsive breakpoints, `dark:` overrides, and active keyframe animations.
    ///
    /// Stays zero-copy (`0 ns`) for static non-animated styles without responsive/dark variants.
    #[inline]
    pub fn resolve<'s>(&self, classes: impl IntoIss<'s>) -> StyleRef<'s> {
        let resolved = self.viewport.resolve(classes);
        if let Some(t) = self.animation_time_secs {
            if resolved.features().contains(iss_core::FeatureFlags::HAS_ANIMATION) {
                let mut owned = resolved.into_owned();
                apply_animation_time_in_place(&mut owned, t);
                return StyleRef::Owned(owned);
            }
        }
        resolved
    }

    /// Shorthand alias for [`Self::resolve`].
    #[inline]
    pub fn tw<'s>(&self, classes: impl IntoIss<'s>) -> StyleRef<'s> {
        self.resolve(classes)
    }

    /// Interpolates between `from` and `to` (each resolved for this viewport/theme) at `elapsed_ms`.
    #[inline]
    pub fn transition<'a, 'b>(
        &self,
        from: impl IntoIss<'a>,
        to: impl IntoIss<'b>,
        elapsed_ms: f32,
    ) -> IssStyle {
        let f = self.viewport.resolve(from);
        let t = self.viewport.resolve(to);
        interpolate_styles(f, t, elapsed_ms)
    }
}
