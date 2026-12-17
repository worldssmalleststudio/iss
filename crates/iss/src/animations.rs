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

use std::sync::Arc;

use iss_core::schema::{PropBitSet, PropId, PropValue};
use iss_core::storage::OwnedStorage;
use iss_core::values::{
    BoxShadowDecl, BoxShadowItemSpec, ColorExpr, EasingSpec, FilterChain, FilterChainSpec,
    FilterDecl, FilterOp, GridTemplateSpec, GridTrackBoundSpec, GridTrackSpec, LengthExpr,
    OffsetExpr, ResolvedAnimationSpec, ResolvedBoxShadow, ResolvedTransitionTarget, RingDecl,
    SizeExpr, SvgPaintSpec, TransformDecl, TransformList, TransformOp, TransformOpSpec,
    TransformSlots,
};
use iss_core::{
    AnimationPreset, GridTemplate, GridTrack, GridTrackBound, IssColor, IssLength, IssStyle, Rule,
    StepPosition, StyleRef, SvgPaint, TransitionBehavior, TransitionTiming, Visibility,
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
        let found = crate::theme_scope::current_active_token_table()
            .get_number(iss_core::token::TokenId::from_name(var_name))
            .or_else(|| {
                crate::theme_scope::with_active_theme_refs(|themes| {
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
                })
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
        let found = crate::theme_scope::current_active_token_table()
            .get_easing(iss_core::token::TokenId::from_name(var_name))
            .map(|e| match e {
                iss_core::values::EasingSpec::Linear => t.clamp(0.0, 1.0),
                iss_core::values::EasingSpec::EaseIn => eval_cubic_bezier(0.4, 0.0, 1.0, 1.0, t),
                iss_core::values::EasingSpec::EaseOut => eval_cubic_bezier(0.0, 0.0, 0.2, 1.0, t),
                iss_core::values::EasingSpec::EaseInOut => eval_cubic_bezier(0.4, 0.0, 0.2, 1.0, t),
                iss_core::values::EasingSpec::Initial => eval_cubic_bezier(0.25, 0.1, 0.25, 1.0, t),
                iss_core::values::EasingSpec::CubicBezier([x1, y1, x2, y2]) => {
                    eval_cubic_bezier(x1, y1, x2, y2, t)
                }
                iss_core::values::EasingSpec::Steps { count, pos } => eval_steps(count, pos, t),
            })
            .or_else(|| {
                crate::theme_scope::with_active_theme_refs(|themes| {
                    for th in themes.iter().rev() {
                        if let Some(pts) = th.get_ease(var_name) {
                            return Some(eval_cubic_bezier(pts[0], pts[1], pts[2], pts[3], t));
                        }
                        if let Some(s) = th.get(var_name).and_then(|v| v.as_str()) {
                            return Some(eval_custom_timing_str(s, t));
                        }
                    }
                    None
                })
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
    eval_custom_animation_core(
        anim_name,
        duration_s,
        delay_s,
        timing.map(CustomTiming::Css),
        if infinite { f32::INFINITY } else { 1.0 },
        t_secs,
        base_opacity,
    )
}

/// Timing source for a custom animation: an authored CSS string (resolved against the active
/// theme at evaluation time) or an already-typed [`EasingSpec`] from the computed style.
#[derive(Clone, Copy)]
enum CustomTiming<'a> {
    Css(&'a str),
    Typed(EasingSpec),
}

/// Shared evaluator for named custom animations. `iterations` follows CSS
/// `animation-iteration-count` (`f32::INFINITY` loops forever; finite counts hold the end state).
fn eval_custom_animation_core(
    anim_name: &str,
    duration_s: Option<f32>,
    delay_s: f32,
    timing: Option<CustomTiming<'_>>,
    iterations: f32,
    t_secs: f32,
    base_opacity: f32,
) -> (AnimationFrame, Option<f32>) {
    let dur = duration_s.unwrap_or(0.3).max(0.001);
    let elapsed = (t_secs - delay_s).max(0.0);
    let iterations = if iterations.is_nan() { 1.0 } else { iterations.max(0.0) };
    let raw_p = if iterations.is_infinite() {
        (elapsed / dur).rem_euclid(1.0)
    } else if elapsed >= iterations * dur {
        1.0
    } else {
        (elapsed / dur).rem_euclid(1.0)
    };
    let e = match timing {
        Some(CustomTiming::Css(ts)) => eval_custom_timing_str(ts, raw_p),
        Some(CustomTiming::Typed(spec)) => eval_easing_spec(spec, raw_p),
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
    let Some(anim) = style.animation_spec() else {
        return;
    };
    let base_op = style.get_opacity().unwrap_or(1.0);
    let (frame, extra_ty_px) = match anim {
        ResolvedAnimationSpec::Spin => (eval_animation_frame(AnimationPreset::Spin, t_secs, base_op), None),
        ResolvedAnimationSpec::Ping => (eval_animation_frame(AnimationPreset::Ping, t_secs, base_op), None),
        ResolvedAnimationSpec::Pulse => (eval_animation_frame(AnimationPreset::Pulse, t_secs, base_op), None),
        ResolvedAnimationSpec::Bounce => (eval_animation_frame(AnimationPreset::Bounce, t_secs, base_op), None),
        ResolvedAnimationSpec::Custom {
            name,
            duration_ms,
            delay_ms,
            timing,
            iterations,
        } => eval_custom_animation_core(
            name.as_str(),
            Some(duration_ms / 1000.0),
            delay_ms / 1000.0,
            Some(CustomTiming::Typed(timing)),
            iterations,
            t_secs,
            base_op,
        ),
        ResolvedAnimationSpec::None => return,
    };

    // Strip `PropId::Animation` so evaluated snapshots do not re-trigger live clock playback.
    let mut strip = PropBitSet::EMPTY;
    strip.insert(PropId::Animation);
    let mut base = style.without_props(strip);

    let mut rules = Vec::new();
    if let Some(op) = frame.opacity {
        rules.push(Rule::base(PropValue::Opacity(op)));
    }
    if frame.rotate_deg.is_some()
        || frame.scale.is_some()
        || frame.translate_y_pct.is_some()
        || extra_ty_px.is_some()
    {
        let mut slots = TransformSlots::empty();
        if let Some(deg) = frame.rotate_deg {
            slots.rotate_z_deg = Some(deg);
        }
        if let Some(sc) = frame.scale {
            slots.scale_x = Some(sc);
            slots.scale_y = Some(sc);
        }
        if let Some(ty_pct) = frame.translate_y_pct {
            slots.translate_y = Some(LengthExpr::Percent(ty_pct));
        }
        if let Some(ty_px) = extra_ty_px {
            slots.translate_y = Some(LengthExpr::Px(ty_px));
        }
        rules.push(Rule::base(PropValue::Transform(TransformDecl::Slots {
            slots: Arc::new(slots),
            resets_prior: false,
        })));
    }
    if !rules.is_empty() {
        base = base.with(IssStyle::from_rules(rules));
    }
    *style = base;
}

/// Interpolates two angles (radians) along the shortest arc, so `350deg -> 10deg` crosses `0`
/// instead of sweeping the long way around.
#[inline]
fn lerp_angle_rad(a: f32, b: f32, t: f32) -> f32 {
    let delta = (b - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    a + delta * t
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
    all: bool,
    props: PropBitSet,
}

impl TransitionMask {
    const NONE: Self = Self {
        all: false,
        props: PropBitSet::EMPTY,
    };

    const ALL: Self = Self {
        all: true,
        props: PropBitSet::EMPTY,
    };

    #[inline]
    fn allows(&self, prop: PropId) -> bool {
        self.all || self.props.contains(prop)
    }

    #[inline]
    fn allows_any(&self, ids: &[PropId]) -> bool {
        self.all || ids.iter().any(|&p| self.props.contains(p))
    }

    fn all_colors() -> Self {
        let mut props = PropBitSet::EMPTY;
        for id in [
            PropId::Color,
            PropId::BackgroundColor,
            PropId::BorderTopColor,
            PropId::BorderRightColor,
            PropId::BorderBottomColor,
            PropId::BorderLeftColor,
            PropId::Ring,
            PropId::OutlineColor,
            PropId::TextDecorationColor,
            PropId::SvgFill,
            PropId::SvgStroke,
        ] {
            props.insert(id);
        }
        Self { all: false, props }
    }

    fn from_target(target: &ResolvedTransitionTarget) -> Self {
        match target {
            ResolvedTransitionTarget::None => Self::NONE,
            ResolvedTransitionTarget::All => Self::ALL,
            ResolvedTransitionTarget::Colors => Self::all_colors(),
            ResolvedTransitionTarget::Default => {
                let mut m = Self::all_colors();
                for id in [
                    PropId::Opacity,
                    PropId::BoxShadow,
                    PropId::TextShadow,
                    PropId::Transform,
                    PropId::Filter,
                    PropId::BackdropFilter,
                ] {
                    m.props.insert(id);
                }
                m
            }
            ResolvedTransitionTarget::Opacity => {
                let mut props = PropBitSet::EMPTY;
                props.insert(PropId::Opacity);
                Self { all: false, props }
            }
            ResolvedTransitionTarget::Shadow => {
                let mut props = PropBitSet::EMPTY;
                props.insert(PropId::BoxShadow);
                props.insert(PropId::TextShadow);
                Self { all: false, props }
            }
            ResolvedTransitionTarget::Transform => {
                let mut props = PropBitSet::EMPTY;
                props.insert(PropId::Transform);
                Self { all: false, props }
            }
            ResolvedTransitionTarget::Props(list) => {
                let mut props = PropBitSet::EMPTY;
                for &p in list.as_slice() {
                    props.insert(p);
                    if matches!(
                        p,
                        PropId::BorderTopColor
                            | PropId::BorderRightColor
                            | PropId::BorderBottomColor
                            | PropId::BorderLeftColor
                    ) {
                        props.insert(PropId::Ring);
                    }
                }
                Self { all: false, props }
            }
        }
    }
}

fn eval_easing_spec(spec: EasingSpec, t: f32) -> f32 {
    match spec {
        EasingSpec::Initial => eval_timing(Some(TransitionTiming::Initial), None, None, t),
        EasingSpec::Linear => eval_timing(Some(TransitionTiming::Linear), None, None, t),
        EasingSpec::EaseIn => eval_timing(Some(TransitionTiming::In), None, None, t),
        EasingSpec::EaseOut => eval_timing(Some(TransitionTiming::Out), None, None, t),
        EasingSpec::EaseInOut => eval_timing(Some(TransitionTiming::InOut), None, None, t),
        EasingSpec::CubicBezier(c) => eval_cubic_bezier(c[0], c[1], c[2], c[3], t),
        EasingSpec::Steps { count, pos } => eval_steps(count, pos, t),
    }
}

/// Computes the total CSS transition duration (`delay_ms + duration_ms`) in milliseconds between
/// `from` and `to` using the exact same resolution rules as [`interpolate_styles`].
#[inline]
pub(crate) fn transition_total_ms(from_ref: &StyleRef<'_>, to_ref: &StyleRef<'_>) -> f32 {
    let prop_opt = to_ref
        .transition_property()
        .or_else(|| from_ref.transition_property());
    if matches!(prop_opt, Some(ResolvedTransitionTarget::None)) {
        return 0.0;
    }
    let (parent, eval_env) = crate::frame_context::current_live_compute_env(None);
    let resolve_dur = |s: &StyleRef<'_>| -> Option<f32> {
        if !s.prop_mask().contains(iss_core::schema::PropId::TransitionDuration) {
            return None;
        }
        s.as_spec()
            .compute(&parent, &eval_env)
            .animation
            .as_ref()
            .map(|a| a.transition_duration_ms)
    };
    let resolve_dly = |s: &StyleRef<'_>| -> Option<f32> {
        if !s.prop_mask().contains(iss_core::schema::PropId::TransitionDelay) {
            return None;
        }
        s.as_spec()
            .compute(&parent, &eval_env)
            .animation
            .as_ref()
            .map(|a| a.transition_delay_ms)
    };
    let duration_ms = resolve_dur(to_ref)
        .or_else(|| resolve_dur(from_ref))
        .unwrap_or_else(|| if prop_opt.is_some() { 150.0 } else { 0.0 });
    let delay_ms = resolve_dly(to_ref)
        .or_else(|| resolve_dly(from_ref))
        .unwrap_or(0.0);
    if duration_ms <= 0.0 {
        delay_ms.max(0.0)
    } else {
        (delay_ms + duration_ms).max(0.0)
    }
}

fn size_expr_from_iss(len: IssLength) -> SizeExpr<OwnedStorage> {
    match len {
        IssLength::Px(px) => SizeExpr::Length(LengthExpr::Px(px)),
        IssLength::Percent(p) => SizeExpr::Length(LengthExpr::Percent(p)),
        IssLength::Full => SizeExpr::Length(LengthExpr::Percent(100.0)),
        IssLength::Auto => SizeExpr::Auto,
        IssLength::MinContent => SizeExpr::MinContent,
        IssLength::MaxContent => SizeExpr::MaxContent,
        IssLength::FitContent => SizeExpr::FitContent,
        IssLength::Ch(c) => SizeExpr::Ch(c),
        _ => SizeExpr::Auto,
    }
}

fn grid_bound_spec(b: GridTrackBound) -> GridTrackBoundSpec<OwnedStorage> {
    match b {
        GridTrackBound::Auto => GridTrackBoundSpec::Auto,
        GridTrackBound::MinContent => GridTrackBoundSpec::MinContent,
        GridTrackBound::MaxContent => GridTrackBoundSpec::MaxContent,
        GridTrackBound::Px(v) => GridTrackBoundSpec::Length(LengthExpr::Px(v)),
        GridTrackBound::Percent(p) => GridTrackBoundSpec::Length(LengthExpr::Percent(p)),
        GridTrackBound::Fr(f) => GridTrackBoundSpec::Fr(f),
    }
}

fn grid_track_spec(t: GridTrack) -> GridTrackSpec<OwnedStorage> {
    match t {
        GridTrack::Auto => GridTrackSpec::Auto,
        GridTrack::MinContent => GridTrackSpec::MinContent,
        GridTrack::MaxContent => GridTrackSpec::MaxContent,
        GridTrack::Px(v) => GridTrackSpec::Length(LengthExpr::Px(v)),
        GridTrack::Percent(p) => GridTrackSpec::Length(LengthExpr::Percent(p)),
        GridTrack::Fr(f) => GridTrackSpec::Fr(f),
        GridTrack::MinMax(a, b) => GridTrackSpec::MinMax {
            min: grid_bound_spec(a),
            max: grid_bound_spec(b),
        },
    }
}

fn grid_template_spec(tpl: GridTemplate) -> GridTemplateSpec<OwnedStorage> {
    match tpl {
        GridTemplate::None => GridTemplateSpec::None,
        GridTemplate::Subgrid => GridTemplateSpec::Subgrid,
        GridTemplate::RepeatEqual(n) => GridTemplateSpec::RepeatEqual(u16::from(n)),
        GridTemplate::Tracks { .. } => {
            let mut v = Vec::with_capacity(tpl.track_count());
            for i in 0..tpl.track_count() {
                if let Some(tr) = tpl.track_at(i) {
                    v.push(grid_track_spec(tr));
                }
            }
            GridTemplateSpec::Tracks(Arc::from(v))
        }
    }
}

fn lerp_filter_chains(a: &FilterChain, b: &FilterChain, e: f32) -> FilterChain {
    let n = a.len().max(b.len());
    if n == 0 {
        return FilterChain::EMPTY;
    }
    let identity_for = |op: FilterOp| -> FilterOp {
        match op {
            FilterOp::Blur(_) => FilterOp::Blur(0.0),
            FilterOp::Brightness(_) => FilterOp::Brightness(1.0),
            FilterOp::Contrast(_) => FilterOp::Contrast(1.0),
            FilterOp::Grayscale(_) => FilterOp::Grayscale(0.0),
            FilterOp::HueRotateDeg(_) => FilterOp::HueRotateDeg(0.0),
            FilterOp::Invert(_) => FilterOp::Invert(0.0),
            FilterOp::Opacity(_) => FilterOp::Opacity(1.0),
            FilterOp::Saturate(_) => FilterOp::Saturate(1.0),
            FilterOp::Sepia(_) => FilterOp::Sepia(0.0),
            FilterOp::DropShadow(ds) => FilterOp::DropShadow(iss_core::values::DropShadowOp {
                offset_x: 0.0,
                offset_y: 0.0,
                blur_sigma: 0.0,
                color: IssColor::rgba(ds.color.r, ds.color.g, ds.color.b, 0),
            }),
        }
    };
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let oa = a.as_slice().get(i).copied();
        let ob = b.as_slice().get(i).copied();
        let (fa, fb) = match (oa, ob) {
            (Some(x), Some(y)) => (x, y),
            (Some(x), None) => (x, identity_for(x)),
            (None, Some(y)) => (identity_for(y), y),
            (None, None) => continue,
        };
        let lerped = match (fa, fb) {
            (FilterOp::Blur(x), FilterOp::Blur(y)) => FilterOp::Blur(lerp_f32(x, y, e).max(0.0)),
            (FilterOp::Brightness(x), FilterOp::Brightness(y)) => {
                FilterOp::Brightness(lerp_f32(x, y, e).max(0.0))
            }
            (FilterOp::Contrast(x), FilterOp::Contrast(y)) => {
                FilterOp::Contrast(lerp_f32(x, y, e).max(0.0))
            }
            (FilterOp::Grayscale(x), FilterOp::Grayscale(y)) => {
                FilterOp::Grayscale(lerp_f32(x, y, e).clamp(0.0, 1.0))
            }
            (FilterOp::HueRotateDeg(x), FilterOp::HueRotateDeg(y)) => {
                FilterOp::HueRotateDeg(lerp_f32(x, y, e))
            }
            (FilterOp::Invert(x), FilterOp::Invert(y)) => {
                FilterOp::Invert(lerp_f32(x, y, e).clamp(0.0, 1.0))
            }
            (FilterOp::Opacity(x), FilterOp::Opacity(y)) => {
                FilterOp::Opacity(lerp_f32(x, y, e).clamp(0.0, 1.0))
            }
            (FilterOp::Saturate(x), FilterOp::Saturate(y)) => {
                FilterOp::Saturate(lerp_f32(x, y, e).max(0.0))
            }
            (FilterOp::Sepia(x), FilterOp::Sepia(y)) => {
                FilterOp::Sepia(lerp_f32(x, y, e).clamp(0.0, 1.0))
            }
            (FilterOp::DropShadow(x), FilterOp::DropShadow(y)) => {
                FilterOp::DropShadow(iss_core::values::DropShadowOp {
                    offset_x: lerp_f32(x.offset_x, y.offset_x, e),
                    offset_y: lerp_f32(x.offset_y, y.offset_y, e),
                    blur_sigma: lerp_f32(x.blur_sigma, y.blur_sigma, e).max(0.0),
                    color: lerp_color(x.color, y.color, e),
                })
            }
            (x, y) => {
                if e < 0.5 {
                    x
                } else {
                    y
                }
            }
        };
        out.push(lerped);
    }
    FilterChain::from_vec(out)
}

#[derive(Default, Clone, Copy)]
struct CanonicalTrsSlots {
    translate_pct: Option<(f32, f32)>,
    translate_px: Option<(f32, f32, f32)>,
    rotate_z: Option<f32>,
    scale: Option<(f32, f32, f32)>,
    rotate_x: Option<f32>,
    rotate_y: Option<f32>,
    skew_x: Option<f32>,
    skew_y: Option<f32>,
}

/// Extracts canonical CSS Transforms L2 / Tailwind slot order if `list` matches a non-decreasing
/// subsequence of `(TranslatePct, Translate3d, RotateZ, Scale3d, RotateX, RotateY, SkewX, SkewY)`.
/// This allows omitted identity slots (e.g. `translate-x-0` omitted on `from` vs `translate-x-6`
/// on `to`) to interpolate smoothly per axis instead of snapping on index mismatch.
fn try_extract_canonical_trs(list: &TransformList) -> Option<CanonicalTrsSlots> {
    let mut slots = CanonicalTrsSlots::default();
    let mut stage: u8 = 0;
    for &op in list.as_slice() {
        match op {
            TransformOp::TranslatePct(px, py) if stage < 1 => {
                slots.translate_pct = Some((px, py));
                stage = 1;
            }
            TransformOp::Translate3d(x, y, z) if stage < 2 => {
                slots.translate_px = Some((x, y, z));
                stage = 2;
            }
            TransformOp::Rotate3d(rx, ry, rz, deg)
                if rx.abs() < 1e-4 && ry.abs() < 1e-4 && (rz - 1.0).abs() < 1e-4 && stage < 3 =>
            {
                slots.rotate_z = Some(deg);
                stage = 3;
            }
            TransformOp::Scale3d(sx, sy, sz) if stage < 4 => {
                slots.scale = Some((sx, sy, sz));
                stage = 4;
            }
            TransformOp::Rotate3d(rx, ry, rz, deg)
                if (rx - 1.0).abs() < 1e-4 && ry.abs() < 1e-4 && rz.abs() < 1e-4 && stage < 5 =>
            {
                slots.rotate_x = Some(deg);
                stage = 5;
            }
            TransformOp::Rotate3d(rx, ry, rz, deg)
                if rx.abs() < 1e-4 && (ry - 1.0).abs() < 1e-4 && rz.abs() < 1e-4 && stage < 6 =>
            {
                slots.rotate_y = Some(deg);
                stage = 6;
            }
            TransformOp::Skew(kx, ky) if ky.abs() < 1e-4 && stage < 7 => {
                slots.skew_x = Some(kx);
                stage = 7;
            }
            TransformOp::Skew(kx, ky) if kx.abs() < 1e-4 && stage < 8 => {
                slots.skew_y = Some(ky);
                stage = 8;
            }
            _ => return None,
        }
    }
    Some(slots)
}

/// Composes a pure 2D transform list into a 2D affine matrix `[a, b, c, d, e, f]`
/// (`x' = a*x + c*y + e`, `y' = b*x + d*y + f`), returning `None` for 3D or percentage ops.
fn try_compose_2d_affine(list: &TransformList) -> Option<[f32; 6]> {
    let mut m = [1.0_f32, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mul = |lhs: [f32; 6], rhs: [f32; 6]| -> [f32; 6] {
        [
            lhs[0] * rhs[0] + lhs[2] * rhs[1],
            lhs[1] * rhs[0] + lhs[3] * rhs[1],
            lhs[0] * rhs[2] + lhs[2] * rhs[3],
            lhs[1] * rhs[2] + lhs[3] * rhs[3],
            lhs[0] * rhs[4] + lhs[2] * rhs[5] + lhs[4],
            lhs[1] * rhs[4] + lhs[3] * rhs[5] + lhs[5],
        ]
    };
    for &op in list.as_slice() {
        let step = match op {
            TransformOp::Translate3d(tx, ty, tz) if tz.abs() < 1e-4 => [1.0, 0.0, 0.0, 1.0, tx, ty],
            TransformOp::Scale3d(sx, sy, sz) if (sz - 1.0).abs() < 1e-4 => {
                [sx, 0.0, 0.0, sy, 0.0, 0.0]
            }
            TransformOp::Rotate3d(rx, ry, rz, deg)
                if rx.abs() < 1e-4 && ry.abs() < 1e-4 && (rz - 1.0).abs() < 1e-4 =>
            {
                let rad = deg.to_radians();
                let (s, c) = rad.sin_cos();
                [c, s, -s, c, 0.0, 0.0]
            }
            TransformOp::Skew(kx, ky) => [
                1.0,
                ky.to_radians().tan(),
                kx.to_radians().tan(),
                1.0,
                0.0,
                0.0,
            ],
            _ => return None,
        };
        m = mul(m, step);
    }
    Some(m)
}

/// W3C CSS Transforms L1 Section 10 2D matrix decomposition `(tx, ty, angle_rad, skew_x, sx, sy)`.
fn decompose_2d_affine(m: [f32; 6]) -> (f32, f32, f32, f32, f32, f32) {
    let mut row0 = [m[0], m[1]];
    let mut row1 = [m[2], m[3]];
    let tx = m[4];
    let ty = m[5];

    let mut sx = (row0[0] * row0[0] + row0[1] * row0[1]).sqrt();
    if sx > 1e-6 {
        row0[0] /= sx;
        row0[1] /= sx;
    }
    let mut skew = row0[0] * row1[0] + row0[1] * row1[1];
    row1[0] -= row0[0] * skew;
    row1[1] -= row0[1] * skew;

    let sy = (row1[0] * row1[0] + row1[1] * row1[1]).sqrt();
    if sy > 1e-6 {
        row1[0] /= sy;
        row1[1] /= sy;
        skew /= sy;
    } else {
        skew = 0.0;
    }

    if row0[0] * row1[1] - row0[1] * row1[0] < 0.0 {
        // CSS Transforms L1 unmatrix: a reflected matrix flips the first row, its scale and skew.
        sx = -sx;
        skew = -skew;
        row0[0] = -row0[0];
        row0[1] = -row0[1];
    }
    let angle = row0[1].atan2(row0[0]);
    (tx, ty, angle, skew, sx, sy)
}

fn lerp_transform_lists(a: &TransformList, b: &TransformList, e: f32) -> Vec<TransformOpSpec<OwnedStorage>> {
    // 1. Canonical CSS Transforms L2 slot-aligned interpolation (translate/rotate/scale/skew).
    if let (Some(sa), Some(sb)) = (try_extract_canonical_trs(a), try_extract_canonical_trs(b)) {
        let mut out = Vec::with_capacity(8);
        if sa.translate_pct.is_some() || sb.translate_pct.is_some() {
            let (ax, ay) = sa.translate_pct.unwrap_or((0.0, 0.0));
            let (bx, by) = sb.translate_pct.unwrap_or((0.0, 0.0));
            let lx = lerp_f32(ax, bx, e);
            let ly = lerp_f32(ay, by, e);
            if lx.abs() > 1e-5 || ly.abs() > 1e-5 {
                out.push(TransformOpSpec::Translate3d(
                    LengthExpr::Percent(lx),
                    LengthExpr::Percent(ly),
                    LengthExpr::Px(0.0),
                ));
            }
        }
        if sa.translate_px.is_some() || sb.translate_px.is_some() {
            let (ax, ay, az) = sa.translate_px.unwrap_or((0.0, 0.0, 0.0));
            let (bx, by, bz) = sb.translate_px.unwrap_or((0.0, 0.0, 0.0));
            let lx = lerp_f32(ax, bx, e);
            let ly = lerp_f32(ay, by, e);
            let lz = lerp_f32(az, bz, e);
            if lx.abs() > 1e-5 || ly.abs() > 1e-5 || lz.abs() > 1e-5 {
                out.push(TransformOpSpec::Translate3d(
                    LengthExpr::Px(lx),
                    LengthExpr::Px(ly),
                    LengthExpr::Px(lz),
                ));
            }
        }
        if sa.rotate_z.is_some() || sb.rotate_z.is_some() {
            let deg = lerp_f32(sa.rotate_z.unwrap_or(0.0), sb.rotate_z.unwrap_or(0.0), e);
            if deg.abs() > 1e-5 {
                out.push(TransformOpSpec::Rotate3d(0.0, 0.0, 1.0, deg));
            }
        }
        if sa.scale.is_some() || sb.scale.is_some() {
            let (ax, ay, az) = sa.scale.unwrap_or((1.0, 1.0, 1.0));
            let (bx, by, bz) = sb.scale.unwrap_or((1.0, 1.0, 1.0));
            let sx = lerp_f32(ax, bx, e);
            let sy = lerp_f32(ay, by, e);
            let sz = lerp_f32(az, bz, e);
            if (sx - 1.0).abs() > 1e-5 || (sy - 1.0).abs() > 1e-5 || (sz - 1.0).abs() > 1e-5 {
                out.push(TransformOpSpec::Scale3d(sx, sy, sz));
            }
        }
        if sa.rotate_x.is_some() || sb.rotate_x.is_some() {
            let deg = lerp_f32(sa.rotate_x.unwrap_or(0.0), sb.rotate_x.unwrap_or(0.0), e);
            if deg.abs() > 1e-5 {
                out.push(TransformOpSpec::Rotate3d(1.0, 0.0, 0.0, deg));
            }
        }
        if sa.rotate_y.is_some() || sb.rotate_y.is_some() {
            let deg = lerp_f32(sa.rotate_y.unwrap_or(0.0), sb.rotate_y.unwrap_or(0.0), e);
            if deg.abs() > 1e-5 {
                out.push(TransformOpSpec::Rotate3d(0.0, 1.0, 0.0, deg));
            }
        }
        if sa.skew_x.is_some() || sb.skew_x.is_some() {
            let kx = lerp_f32(sa.skew_x.unwrap_or(0.0), sb.skew_x.unwrap_or(0.0), e);
            if kx.abs() > 1e-5 {
                out.push(TransformOpSpec::Skew(kx, 0.0));
            }
        }
        if sa.skew_y.is_some() || sb.skew_y.is_some() {
            let ky = lerp_f32(sa.skew_y.unwrap_or(0.0), sb.skew_y.unwrap_or(0.0), e);
            if ky.abs() > 1e-5 {
                out.push(TransformOpSpec::Skew(0.0, ky));
            }
        }
        return out;
    }

    let n = a.len().max(b.len());
    let identity_for = |op: TransformOp| -> TransformOp {
        match op {
            TransformOp::Translate3d(_, _, _) => TransformOp::Translate3d(0.0, 0.0, 0.0),
            TransformOp::TranslatePct(_, _) => TransformOp::TranslatePct(0.0, 0.0),
            TransformOp::Scale3d(_, _, _) => TransformOp::Scale3d(1.0, 1.0, 1.0),
            TransformOp::Rotate3d(x, y, z, _) => TransformOp::Rotate3d(x, y, z, 0.0),
            TransformOp::Skew(_, _) => TransformOp::Skew(0.0, 0.0),
            TransformOp::Perspective(d) => TransformOp::Perspective(d),
            TransformOp::Matrix3d(_) => TransformOp::Matrix3d([
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ]),
        }
    };
    let to_spec = |op: TransformOp| -> TransformOpSpec<OwnedStorage> {
        match op {
            TransformOp::Translate3d(x, y, z) => TransformOpSpec::Translate3d(
                LengthExpr::Px(x),
                LengthExpr::Px(y),
                LengthExpr::Px(z),
            ),
            TransformOp::TranslatePct(px, py) => TransformOpSpec::Translate3d(
                LengthExpr::Percent(px),
                LengthExpr::Percent(py),
                LengthExpr::Px(0.0),
            ),
            TransformOp::Scale3d(x, y, z) => TransformOpSpec::Scale3d(x, y, z),
            TransformOp::Rotate3d(x, y, z, deg) => TransformOpSpec::Rotate3d(x, y, z, deg),
            TransformOp::Skew(x, y) => TransformOpSpec::Skew(x, y),
            TransformOp::Perspective(d) => TransformOpSpec::Perspective(LengthExpr::Px(d)),
            TransformOp::Matrix3d(m) => TransformOpSpec::Matrix3d(m),
        }
    };

    // 2. Check if function sequences match op-by-op; otherwise use CSS Transforms L1 2D matrix decomposition.
    let ops_compatible = (0..a.len().min(b.len())).all(|i| {
        matches!(
            (a.as_slice()[i], b.as_slice()[i]),
            (TransformOp::Translate3d(..), TransformOp::Translate3d(..))
                | (TransformOp::TranslatePct(..), TransformOp::TranslatePct(..))
                | (TransformOp::Scale3d(..), TransformOp::Scale3d(..))
                | (TransformOp::Skew(..), TransformOp::Skew(..))
        ) || matches!(
            (a.as_slice()[i], b.as_slice()[i]),
            (TransformOp::Rotate3d(ax, ay, az, _), TransformOp::Rotate3d(bx, by, bz, _))
                if (ax - bx).abs() < 1e-4 && (ay - by).abs() < 1e-4 && (az - bz).abs() < 1e-4
        )
    });
    if !ops_compatible
        && let (Some(ma), Some(mb)) = (try_compose_2d_affine(a), try_compose_2d_affine(b))
    {
        let (tx0, ty0, ang0, sk0, sx0, sy0) = decompose_2d_affine(ma);
        let (tx1, ty1, ang1, sk1, sx1, sy1) = decompose_2d_affine(mb);
        let tx = lerp_f32(tx0, tx1, e);
        let ty = lerp_f32(ty0, ty1, e);
        let ang_deg = lerp_angle_rad(ang0, ang1, e).to_degrees();
        let sk_deg = lerp_f32(sk0, sk1, e).atan().to_degrees();
        let sx = lerp_f32(sx0, sx1, e);
        let sy = lerp_f32(sy0, sy1, e);
        let mut out = Vec::with_capacity(4);
        if tx.abs() > 1e-5 || ty.abs() > 1e-5 {
            out.push(TransformOpSpec::Translate3d(
                LengthExpr::Px(tx),
                LengthExpr::Px(ty),
                LengthExpr::Px(0.0),
            ));
        }
        if ang_deg.abs() > 1e-5 {
            out.push(TransformOpSpec::Rotate3d(0.0, 0.0, 1.0, ang_deg));
        }
        if sk_deg.abs() > 1e-5 {
            out.push(TransformOpSpec::Skew(sk_deg, 0.0));
        }
        if (sx - 1.0).abs() > 1e-5 || (sy - 1.0).abs() > 1e-5 {
            out.push(TransformOpSpec::Scale3d(sx, sy, 1.0));
        }
        return out;
    }

    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let oa = a.as_slice().get(i).copied();
        let ob = b.as_slice().get(i).copied();
        let (fa, fb) = match (oa, ob) {
            (Some(x), Some(y)) => (x, y),
            (Some(x), None) => (x, identity_for(x)),
            (None, Some(y)) => (identity_for(y), y),
            (None, None) => continue,
        };
        let lerped = match (fa, fb) {
            (TransformOp::Translate3d(ax, ay, az), TransformOp::Translate3d(bx, by, bz)) => {
                TransformOp::Translate3d(
                    lerp_f32(ax, bx, e),
                    lerp_f32(ay, by, e),
                    lerp_f32(az, bz, e),
                )
            }
            (TransformOp::TranslatePct(ax, ay), TransformOp::TranslatePct(bx, by)) => {
                TransformOp::TranslatePct(lerp_f32(ax, bx, e), lerp_f32(ay, by, e))
            }
            (TransformOp::Scale3d(ax, ay, az), TransformOp::Scale3d(bx, by, bz)) => {
                TransformOp::Scale3d(
                    lerp_f32(ax, bx, e),
                    lerp_f32(ay, by, e),
                    lerp_f32(az, bz, e),
                )
            }
            (
                TransformOp::Rotate3d(ax, ay, az, ad),
                TransformOp::Rotate3d(bx, by, bz, bd),
            ) if (ax - bx).abs() < 1e-4 && (ay - by).abs() < 1e-4 && (az - bz).abs() < 1e-4 => {
                TransformOp::Rotate3d(ax, ay, az, lerp_f32(ad, bd, e))
            }
            (TransformOp::Skew(ax, ay), TransformOp::Skew(bx, by)) => {
                TransformOp::Skew(lerp_f32(ax, bx, e), lerp_f32(ay, by, e))
            }
            (x, y) => {
                if e < 0.5 {
                    x
                } else {
                    y
                }
            }
        };
        out.push(to_spec(lerped));
    }
    out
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

    let prop_opt = to_ref
        .transition_property()
        .or_else(|| from_ref.transition_property());
    let has_any_trans = prop_opt.is_some()
        || to_ref.transition_duration_ms().is_some()
        || from_ref.transition_duration_ms().is_some()
        || to_ref.transition_delay_ms().is_some()
        || from_ref.transition_delay_ms().is_some();
    if !has_any_trans {
        return to_ref.into_owned();
    }
    if matches!(prop_opt, Some(ResolvedTransitionTarget::None)) {
        return to_ref.into_owned();
    }

    let duration_ms = to_ref
        .transition_duration_ms()
        .or_else(|| from_ref.transition_duration_ms())
        .unwrap_or_else(|| if prop_opt.is_some() { 150.0 } else { 0.0 });
    let delay_ms = to_ref
        .transition_delay_ms()
        .or_else(|| from_ref.transition_delay_ms())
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

    let easing = to_ref
        .transition_timing()
        .or_else(|| from_ref.transition_timing())
        .unwrap_or_else(|| {
            if prop_opt.is_some() {
                EasingSpec::EaseInOut
            } else {
                EasingSpec::Initial
            }
        });
    let e = if raw_t <= 0.0 {
        0.0
    } else {
        eval_easing_spec(easing, raw_t)
    };

    let target = prop_opt.unwrap_or(ResolvedTransitionTarget::All);
    let mask = TransitionMask::from_target(&target);
    let discrete = to_ref
        .transition_behavior()
        .or_else(|| from_ref.transition_behavior())
        == Some(TransitionBehavior::Discrete);

    let base_out = if discrete && e < 0.5 {
        from_ref.clone().into_owned()
    } else {
        to_ref.clone().into_owned()
    };

    // Resolve both endpoints against the live viewport/container/scheme env (not 1280x720 defaults)
    // so `vw`/`cq*`/`light-dark()` values interpolate from what is actually on screen.
    let (live_parent, live_env) = crate::frame_context::current_live_compute_env(None);
    let from_c = from_ref.as_spec().compute(&live_parent, &live_env);
    let to_c = to_ref.as_spec().compute(&live_parent, &live_env);
    let mut rules: Vec<Rule<OwnedStorage>> = Vec::new();
    let mut strip = PropBitSet::EMPTY;

    if mask.allows(PropId::BackgroundColor)
        && (from_c.surface.background_color.is_some() || to_c.surface.background_color.is_some())
    {
        let a = from_c.surface.background_color.unwrap_or(IssColor::TRANSPARENT);
        let b = to_c.surface.background_color.unwrap_or(IssColor::TRANSPARENT);
        rules.push(Rule::base(PropValue::BackgroundColor(ColorExpr::Solid(
            lerp_color(a, b, e),
        ))));
    }
    if mask.allows(PropId::Color) {
        match (from_ref.text_color(), to_ref.text_color()) {
            (Some(a), Some(b)) => {
                rules.push(Rule::base(PropValue::Color(ColorExpr::Solid(lerp_color(
                    a, b, e,
                )))));
            }
            (None, Some(_)) if raw_t <= 0.0 => {
                strip.insert(PropId::Color);
            }
            (Some(a), None) if raw_t <= 0.0 => {
                rules.push(Rule::base(PropValue::Color(ColorExpr::Solid(a))));
            }
            _ => {}
        }
    }
    {
        let side_props = [
            (PropId::BorderTopColor, from_c.surface.border_colors.top, to_c.surface.border_colors.top),
            (PropId::BorderRightColor, from_c.surface.border_colors.right, to_c.surface.border_colors.right),
            (PropId::BorderBottomColor, from_c.surface.border_colors.bottom, to_c.surface.border_colors.bottom),
            (PropId::BorderLeftColor, from_c.surface.border_colors.left, to_c.surface.border_colors.left),
        ];
        for (pid, fa, tb) in side_props {
            if mask.allows(pid) && (from_ref.prop_mask().contains(pid) || to_ref.prop_mask().contains(pid)) {
                let c = ColorExpr::Solid(lerp_color(fa, tb, e));
                let pv = match pid {
                    PropId::BorderTopColor => PropValue::BorderTopColor(c),
                    PropId::BorderRightColor => PropValue::BorderRightColor(c),
                    PropId::BorderBottomColor => PropValue::BorderBottomColor(c),
                    _ => PropValue::BorderLeftColor(c),
                };
                rules.push(Rule::base(pv));
            }
        }
    }
    if mask.allows(PropId::Ring) && (from_c.surface.ring.is_some() || to_c.surface.ring.is_some()) {
        let fr = from_c.surface.ring;
        let tr = to_c.surface.ring;
        let mut decl = RingDecl::empty();
        let fc = fr.map_or(IssColor::TRANSPARENT, |r| r.color);
        let tc = tr.map_or(IssColor::TRANSPARENT, |r| r.color);
        decl.color = Some(ColorExpr::Solid(lerp_color(fc, tc, e)));
        if fr.is_some_and(|r| r.inset_width_px > 0.0) || tr.is_some_and(|r| r.inset_width_px > 0.0) {
            let fic = fr.map_or(IssColor::TRANSPARENT, |r| r.inset_color);
            let tic = tr.map_or(IssColor::TRANSPARENT, |r| r.inset_color);
            decl.inset_color = Some(ColorExpr::Solid(lerp_color(fic, tic, e)));
        }
        rules.push(Rule::base(PropValue::Ring(
            iss_core::storage::RefSpec::new(decl),
        )));
    }
    if mask.allows(PropId::OutlineColor) && (from_c.surface.outline.is_some() || to_c.surface.outline.is_some()) {
        let fa = from_c
            .surface
            .outline
            .map_or(from_c.text.env.color, |o| o.color);
        let tb = to_c
            .surface
            .outline
            .map_or(to_c.text.env.color, |o| o.color);
        rules.push(Rule::base(PropValue::OutlineColor(ColorExpr::Solid(
            lerp_color(fa, tb, e),
        ))));
    }
    if mask.allows(PropId::TextDecorationColor)
        && (from_ref.prop_mask().contains(PropId::TextDecorationColor)
            || to_ref.prop_mask().contains(PropId::TextDecorationColor))
    {
        let fa = from_c
            .text
            .reset
            .as_ref()
            .map_or(from_c.text.env.color, |r| r.decoration_color);
        let tb = to_c
            .text
            .reset
            .as_ref()
            .map_or(to_c.text.env.color, |r| r.decoration_color);
        rules.push(Rule::base(PropValue::TextDecorationColor(
            ColorExpr::Solid(lerp_color(fa, tb, e)),
        )));
    }
    if mask.allows(PropId::SvgFill)
        && let (Some(SvgPaint::Color(a)), Some(SvgPaint::Color(b))) =
            (from_ref.svg_fill(), to_ref.svg_fill())
    {
        rules.push(Rule::base(PropValue::SvgFill(SvgPaintSpec::Color(
            ColorExpr::Solid(lerp_color(a, b, e)),
        ))));
    }
    if mask.allows(PropId::SvgStroke)
        && let (Some(SvgPaint::Color(a)), Some(SvgPaint::Color(b))) =
            (from_ref.svg_stroke(), to_ref.svg_stroke())
    {
        rules.push(Rule::base(PropValue::SvgStroke(SvgPaintSpec::Color(
            ColorExpr::Solid(lerp_color(a, b, e)),
        ))));
    }
    if mask.allows(PropId::Opacity) && (from_ref.opacity().is_some() || to_ref.opacity().is_some()) {
        let a = from_ref.opacity().unwrap_or(1.0);
        let b = to_ref.opacity().unwrap_or(1.0);
        rules.push(Rule::base(PropValue::Opacity(
            lerp_f32(a, b, e).clamp(0.0, 1.0),
        )));
    }
    if mask.allows(PropId::BoxShadow)
        && (!from_c.surface.box_shadows.is_empty() || !to_c.surface.box_shadows.is_empty())
    {
        let fs = from_c.surface.box_shadows.as_slice();
        let ts = to_c.surface.box_shadows.as_slice();
        let n = fs.len().max(ts.len());
        let mut specs = Vec::with_capacity(n);
        for i in 0..n {
            let zero_for = |s: ResolvedBoxShadow| ResolvedBoxShadow {
                offset_x: 0.0,
                offset_y: 0.0,
                blur: 0.0,
                spread: 0.0,
                color: IssColor::rgba(s.color.r, s.color.g, s.color.b, 0),
                inset: s.inset,
            };
            let (a, b) = match (fs.get(i).copied(), ts.get(i).copied()) {
                (Some(x), Some(y)) => (x, y),
                (Some(x), None) => (x, zero_for(x)),
                (None, Some(y)) => (zero_for(y), y),
                (None, None) => continue,
            };
            specs.push(BoxShadowItemSpec {
                offset_x: LengthExpr::Px(lerp_f32(a.offset_x, b.offset_x, e)),
                offset_y: LengthExpr::Px(lerp_f32(a.offset_y, b.offset_y, e)),
                blur: LengthExpr::Px(lerp_f32(a.blur, b.blur, e).max(0.0)),
                spread: LengthExpr::Px(lerp_f32(a.spread, b.spread, e)),
                color: ColorExpr::Solid(lerp_color(a.color, b.color, e)),
                inset: if e < 0.5 { a.inset } else { b.inset },
            });
        }
        rules.push(Rule::base(PropValue::BoxShadow(BoxShadowDecl::Explicit(
            Arc::from(specs),
        ))));
    }
    let text_shadows_of = |c: &iss_core::ComputedStyle| -> Vec<ResolvedBoxShadow> {
        c.text.reset
            .as_ref()
            .map(|t| t.text_shadows.as_slice().to_vec())
            .unwrap_or_default()
    };
    let from_ts = text_shadows_of(&from_c);
    let to_ts = text_shadows_of(&to_c);
    if mask.allows(PropId::TextShadow) && (!from_ts.is_empty() || !to_ts.is_empty()) {
        let fs = from_ts.as_slice();
        let ts = to_ts.as_slice();
        let n = fs.len().max(ts.len());
        let mut specs = Vec::with_capacity(n);
        for i in 0..n {
            let zero_for = |s: ResolvedBoxShadow| ResolvedBoxShadow {
                offset_x: 0.0,
                offset_y: 0.0,
                blur: 0.0,
                spread: 0.0,
                color: IssColor::rgba(s.color.r, s.color.g, s.color.b, 0),
                inset: s.inset,
            };
            let (a, b) = match (fs.get(i).copied(), ts.get(i).copied()) {
                (Some(x), Some(y)) => (x, y),
                (Some(x), None) => (x, zero_for(x)),
                (None, Some(y)) => (zero_for(y), y),
                (None, None) => continue,
            };
            specs.push(BoxShadowItemSpec {
                offset_x: LengthExpr::Px(lerp_f32(a.offset_x, b.offset_x, e)),
                offset_y: LengthExpr::Px(lerp_f32(a.offset_y, b.offset_y, e)),
                blur: LengthExpr::Px(lerp_f32(a.blur, b.blur, e).max(0.0)),
                spread: LengthExpr::Px(lerp_f32(a.spread, b.spread, e)),
                color: ColorExpr::Solid(lerp_color(a.color, b.color, e)),
                inset: false,
            });
        }
        rules.push(Rule::base(PropValue::TextShadow(BoxShadowDecl::Explicit(
            Arc::from(specs),
        ))));
        strip.insert(PropId::TextShadow);
    }
    if mask.allows(PropId::Filter) {
        let ff = from_c
            .effects
            .as_ref()
            .map(|x| &x.filters)
            .cloned()
            .unwrap_or(FilterChain::EMPTY);
        let tf = to_c
            .effects
            .as_ref()
            .map(|x| &x.filters)
            .cloned()
            .unwrap_or(FilterChain::EMPTY);
        if !ff.is_empty() || !tf.is_empty() {
            let lerped = lerp_filter_chains(&ff, &tf, e);
            rules.push(Rule::base(PropValue::Filter(FilterDecl::Explicit(
                FilterChainSpec::Concrete(Arc::from(lerped.as_slice())),
            ))));
        }
    }
    if mask.allows(PropId::BackdropFilter) {
        let fbf = from_c
            .effects
            .as_ref()
            .map(|x| &x.backdrop_filters)
            .cloned()
            .unwrap_or(FilterChain::EMPTY);
        let tbf = to_c
            .effects
            .as_ref()
            .map(|x| &x.backdrop_filters)
            .cloned()
            .unwrap_or(FilterChain::EMPTY);
        if !fbf.is_empty() || !tbf.is_empty() {
            let lerped = lerp_filter_chains(&fbf, &tbf, e);
            rules.push(Rule::base(PropValue::BackdropFilter(FilterDecl::Explicit(
                FilterChainSpec::Concrete(Arc::from(lerped.as_slice())),
            ))));
        }
    }
    if mask.allows(PropId::Transform) {
        let ft = from_c
            .effects
            .as_ref()
            .map(|x| &x.transforms)
            .cloned()
            .unwrap_or(TransformList::EMPTY);
        let tt = to_c
            .effects
            .as_ref()
            .map(|x| &x.transforms)
            .cloned()
            .unwrap_or(TransformList::EMPTY);
        if !ft.is_empty() || !tt.is_empty() {
            let ops = lerp_transform_lists(&ft, &tt, e);
            rules.push(Rule::base(PropValue::Transform(TransformDecl::Explicit(
                Arc::from(ops),
            ))));
        }
    }
    if mask.allows(PropId::Visibility) {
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
            rules.push(Rule::base(PropValue::Visibility(eff_vis)));
        }
    }
    if (from_ref.has_padding() || to_ref.has_padding())
        && mask.allows_any(&[
            PropId::PaddingTop,
            PropId::PaddingRight,
            PropId::PaddingBottom,
            PropId::PaddingLeft,
        ])
    {
        let fp = from_ref.resolved_padding();
        let tp = to_ref.resolved_padding();
        if mask.allows(PropId::PaddingTop) {
            rules.push(Rule::base(PropValue::PaddingTop(LengthExpr::Px(lerp_f32(fp[0], tp[0], e)))));
        }
        if mask.allows(PropId::PaddingRight) {
            rules.push(Rule::base(PropValue::PaddingRight(LengthExpr::Px(lerp_f32(fp[1], tp[1], e)))));
        }
        if mask.allows(PropId::PaddingBottom) {
            rules.push(Rule::base(PropValue::PaddingBottom(LengthExpr::Px(lerp_f32(fp[2], tp[2], e)))));
        }
        if mask.allows(PropId::PaddingLeft) {
            rules.push(Rule::base(PropValue::PaddingLeft(LengthExpr::Px(lerp_f32(fp[3], tp[3], e)))));
        }
    }
    if (from_ref.has_margin() || to_ref.has_margin())
        && mask.allows_any(&[
            PropId::MarginTop,
            PropId::MarginRight,
            PropId::MarginBottom,
            PropId::MarginLeft,
        ])
    {
        let fm = from_ref.resolved_margin();
        let tm = to_ref.resolved_margin();
        if mask.allows(PropId::MarginTop) {
            rules.push(Rule::base(PropValue::MarginTop(OffsetExpr::Length(LengthExpr::Px(lerp_f32(fm[0], tm[0], e))))));
        }
        if mask.allows(PropId::MarginRight) {
            rules.push(Rule::base(PropValue::MarginRight(OffsetExpr::Length(LengthExpr::Px(lerp_f32(fm[1], tm[1], e))))));
        }
        if mask.allows(PropId::MarginBottom) {
            rules.push(Rule::base(PropValue::MarginBottom(OffsetExpr::Length(LengthExpr::Px(lerp_f32(fm[2], tm[2], e))))));
        }
        if mask.allows(PropId::MarginLeft) {
            rules.push(Rule::base(PropValue::MarginLeft(OffsetExpr::Length(LengthExpr::Px(lerp_f32(fm[3], tm[3], e))))));
        }
    }
    if mask.allows(PropId::GapX) && (from_ref.gap_x().is_some() || to_ref.gap_x().is_some()) {
        rules.push(Rule::base(PropValue::GapX(LengthExpr::Px(
            lerp_f32(from_ref.gap_x().unwrap_or(0.0), to_ref.gap_x().unwrap_or(0.0), e).max(0.0),
        ))));
    }
    if mask.allows(PropId::GapY) && (from_ref.gap_y().is_some() || to_ref.gap_y().is_some()) {
        rules.push(Rule::base(PropValue::GapY(LengthExpr::Px(
            lerp_f32(from_ref.gap_y().unwrap_or(0.0), to_ref.gap_y().unwrap_or(0.0), e).max(0.0),
        ))));
    }
    if mask.allows(PropId::Width)
        && let Some(w) = lerp_opt_length(from_ref.width(), to_ref.width(), e)
    {
        rules.push(Rule::base(PropValue::Width(size_expr_from_iss(w))));
    }
    if mask.allows(PropId::Height)
        && let Some(h) = lerp_opt_length(from_ref.height(), to_ref.height(), e)
    {
        rules.push(Rule::base(PropValue::Height(size_expr_from_iss(h))));
    }
    if mask.allows(PropId::MinWidth)
        && let Some(mw) = lerp_opt_length(from_ref.min_width(), to_ref.min_width(), e)
    {
        rules.push(Rule::base(PropValue::MinWidth(size_expr_from_iss(mw))));
    }
    if mask.allows(PropId::MaxWidth)
        && let Some(mw) = lerp_opt_length(from_ref.max_width(), to_ref.max_width(), e)
    {
        rules.push(Rule::base(PropValue::MaxWidth(size_expr_from_iss(mw))));
    }
    if mask.allows(PropId::MinHeight)
        && let Some(mh) = lerp_opt_length(from_ref.min_height(), to_ref.min_height(), e)
    {
        rules.push(Rule::base(PropValue::MinHeight(size_expr_from_iss(mh))));
    }
    if mask.allows(PropId::MaxHeight)
        && let Some(mh) = lerp_opt_length(from_ref.max_height(), to_ref.max_height(), e)
    {
        rules.push(Rule::base(PropValue::MaxHeight(size_expr_from_iss(mh))));
    }
    if mask.allows(PropId::FlexGrow) && (from_ref.flex_grow().is_some() || to_ref.flex_grow().is_some()) {
        rules.push(Rule::base(PropValue::FlexGrow(
            lerp_f32(from_ref.flex_grow().unwrap_or(0.0), to_ref.flex_grow().unwrap_or(0.0), e).max(0.0),
        )));
    }
    if mask.allows(PropId::FlexShrink) && (from_ref.flex_shrink().is_some() || to_ref.flex_shrink().is_some()) {
        rules.push(Rule::base(PropValue::FlexShrink(
            lerp_f32(from_ref.flex_shrink().unwrap_or(1.0), to_ref.flex_shrink().unwrap_or(1.0), e).max(0.0),
        )));
    }
    if mask.allows(PropId::FlexBasis)
        && let Some(fb) = lerp_opt_length(from_ref.flex_basis(), to_ref.flex_basis(), e)
    {
        rules.push(Rule::base(PropValue::FlexBasis(size_expr_from_iss(fb))));
    }
    if mask.allows(PropId::GridTemplateColumns)
        && let (Some(ft), Some(tt)) = (
            from_ref.grid_template_columns(),
            to_ref.grid_template_columns(),
        )
        && let Some(interp) = lerp_grid_template(ft, tt, e)
    {
        rules.push(Rule::base(PropValue::GridTemplateColumns(
            grid_template_spec(interp),
        )));
    }
    if mask.allows(PropId::GridTemplateRows)
        && let (Some(ft), Some(tt)) = (from_ref.grid_template_rows(), to_ref.grid_template_rows())
        && let Some(interp) = lerp_grid_template(ft, tt, e)
    {
        rules.push(Rule::base(PropValue::GridTemplateRows(grid_template_spec(
            interp,
        ))));
    }
    if (from_ref.has_border_radius() || to_ref.has_border_radius())
        && mask.allows_any(&[
            PropId::BorderTopLeftRadius,
            PropId::BorderTopRightRadius,
            PropId::BorderBottomRightRadius,
            PropId::BorderBottomLeftRadius,
        ])
    {
        let interp = from_ref
            .authored_border_radius()
            .interpolate(to_ref.authored_border_radius(), e)
            .as_authored_raw();
        let rad_len = |v: f32| {
            let l = if v < 0.0 {
                LengthExpr::Percent(-v)
            } else {
                LengthExpr::Px(v)
            };
            iss_core::values::CornerRadiusExpr::uniform(l)
        };
        if mask.allows(PropId::BorderTopLeftRadius) {
            rules.push(Rule::base(PropValue::BorderTopLeftRadius(rad_len(interp[0]))));
        }
        if mask.allows(PropId::BorderTopRightRadius) {
            rules.push(Rule::base(PropValue::BorderTopRightRadius(rad_len(interp[1]))));
        }
        if mask.allows(PropId::BorderBottomRightRadius) {
            rules.push(Rule::base(PropValue::BorderBottomRightRadius(rad_len(interp[2]))));
        }
        if mask.allows(PropId::BorderBottomLeftRadius) {
            rules.push(Rule::base(PropValue::BorderBottomLeftRadius(rad_len(interp[3]))));
        }
    }
    if (from_ref.has_any_border_width_set() || to_ref.has_any_border_width_set())
        && mask.allows_any(&[
            PropId::BorderTopWidth,
            PropId::BorderRightWidth,
            PropId::BorderBottomWidth,
            PropId::BorderLeftWidth,
        ])
    {
        let fb = from_ref.resolved_border_widths();
        let tb = to_ref.resolved_border_widths();
        if mask.allows(PropId::BorderTopWidth) {
            rules.push(Rule::base(PropValue::BorderTopWidth(LengthExpr::Px(lerp_f32(fb[0], tb[0], e).max(0.0)))));
        }
        if mask.allows(PropId::BorderRightWidth) {
            rules.push(Rule::base(PropValue::BorderRightWidth(LengthExpr::Px(lerp_f32(fb[1], tb[1], e).max(0.0)))));
        }
        if mask.allows(PropId::BorderBottomWidth) {
            rules.push(Rule::base(PropValue::BorderBottomWidth(LengthExpr::Px(lerp_f32(fb[2], tb[2], e).max(0.0)))));
        }
        if mask.allows(PropId::BorderLeftWidth) {
            rules.push(Rule::base(PropValue::BorderLeftWidth(LengthExpr::Px(lerp_f32(fb[3], tb[3], e).max(0.0)))));
        }
    }
    if mask.allows(PropId::FontSize)
        && let (Some(a), Some(b)) = (from_ref.font_size(), to_ref.font_size())
    {
        rules.push(Rule::base(PropValue::FontSize(LengthExpr::Px(
            lerp_f32(a, b, e).max(1.0),
        ))));
    }
    if mask.allows(PropId::SvgStrokeWidth)
        && let (Some(a), Some(b)) = (from_ref.svg_stroke_width(), to_ref.svg_stroke_width())
    {
        rules.push(Rule::base(PropValue::SvgStrokeWidth(Some(LengthExpr::Px(
            lerp_f32(a, b, e).max(0.0),
        )))));
    }
    if mask.allows(PropId::Zoom) && (from_ref.zoom().is_some() || to_ref.zoom().is_some()) {
        let a = from_ref.zoom().unwrap_or(1.0);
        let b = to_ref.zoom().unwrap_or(1.0);
        rules.push(Rule::base(PropValue::Zoom(lerp_f32(a, b, e).max(0.05))));
    }

    let mut out = if strip.is_empty() {
        base_out
    } else {
        base_out.without_props(strip)
    };
    if !rules.is_empty() {
        out = out.with(IssStyle::from_rules(rules));
    }
    out
}

fn lerp_opt_length(a: Option<IssLength>, b: Option<IssLength>, t: f32) -> Option<IssLength> {
    // `w-full` is `100%`: normalize so `Full <-> Percent(n)` interpolates instead of dropping.
    let norm = |l: Option<IssLength>| match l {
        Some(IssLength::Full) => Some(IssLength::Percent(100.0)),
        other => other,
    };
    match (norm(a), norm(b)) {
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
        if let Some(t) = self.animation_time_secs
            && resolved.features().contains(iss_core::FeatureFlags::HAS_ANIMATION) {
                let mut owned = resolved.into_owned();
                apply_animation_time_in_place(&mut owned, t);
                return StyleRef::owned(owned);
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

#[cfg(test)]
mod q2_tests {
    use super::*;

    #[test]
    fn reflected_matrix_decomposition_negates_skew() {
        // det < 0 with a shear component: sx and skew must both flip (CSS Transforms unmatrix).
        let (_, _, angle, skew, sx, sy) = decompose_2d_affine([1.0, 0.0, 0.5, -1.0, 0.0, 0.0]);
        assert!((skew + 0.5).abs() < 1e-6, "skew must be negated, got {skew}");
        assert!(sx < 0.0 && sy > 0.0);
        assert!((angle.abs() - std::f32::consts::PI).abs() < 1e-5);
    }

    #[test]
    fn angles_interpolate_along_the_shortest_arc() {
        let a = 350.0_f32.to_radians();
        let b = 10.0_f32.to_radians();
        let mid = lerp_angle_rad(a, b, 0.5).to_degrees().rem_euclid(360.0);
        assert!(mid < 1e-3 || (360.0 - mid) < 1e-3, "midpoint must be 0deg, got {mid}");
        let mid2 = lerp_angle_rad(10.0_f32.to_radians(), 350.0_f32.to_radians(), 0.25)
            .to_degrees()
            .rem_euclid(360.0);
        assert!((mid2 - 5.0).abs() < 1e-3, "got {mid2}");
    }

    #[test]
    fn full_and_percent_lengths_interpolate() {
        assert_eq!(
            lerp_opt_length(Some(IssLength::Full), Some(IssLength::Percent(50.0)), 0.5),
            Some(IssLength::Percent(75.0))
        );
        assert_eq!(
            lerp_opt_length(Some(IssLength::Percent(0.0)), Some(IssLength::Full), 0.5),
            Some(IssLength::Percent(50.0))
        );
    }

    #[test]
    fn typed_custom_animation_keeps_iterations_and_timing() {
        // 3 iterations of a 1s `fade-in`: at t = 1.5s progress is 0.5 of the 2nd iteration, not the
        // clamped end state a single-iteration string round-trip would produce.
        let (frame, _) = eval_custom_animation_core(
            "fade-in",
            Some(1.0),
            0.0,
            Some(CustomTiming::Typed(EasingSpec::Linear)),
            3.0,
            1.5,
            1.0,
        );
        assert!((frame.opacity.unwrap() - 0.5).abs() < 1e-4, "{frame:?}");
        // After all iterations complete the end state is held.
        let (done, _) = eval_custom_animation_core(
            "fade-in",
            Some(1.0),
            0.0,
            Some(CustomTiming::Typed(EasingSpec::Linear)),
            3.0,
            4.0,
            1.0,
        );
        assert!((done.opacity.unwrap() - 1.0).abs() < 1e-4);
        // `infinite` loops forever.
        let (looped, _) = eval_custom_animation_core(
            "fade-in",
            Some(1.0),
            0.0,
            Some(CustomTiming::Typed(EasingSpec::Linear)),
            f32::INFINITY,
            10.25,
            1.0,
        );
        assert!((looped.opacity.unwrap() - 0.25).abs() < 1e-3);
        // Typed `steps(2)` timing is honored (progress 0.4 snaps to 0.0).
        let (stepped, _) = eval_custom_animation_core(
            "fade-in",
            Some(1.0),
            0.0,
            Some(CustomTiming::Typed(EasingSpec::Steps {
                count: 2,
                pos: StepPosition::JumpEnd,
            })),
            1.0,
            0.4,
            1.0,
        );
        assert!(stepped.opacity.unwrap().abs() < 1e-4, "{stepped:?}");
    }
}

