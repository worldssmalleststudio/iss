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
    AnimationPreset, BgCoord, ColdEffects, ColdMotionSvg, ColdTransforms, IssColor, IssLength,
    IssStyle, OptF32, StepPosition, StyleRef, SvgPaint, TransitionBehavior, TransitionProperty,
    TransitionTiming,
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

pub(crate) fn apply_animation_time_in_place(style: &mut IssStyle, t_secs: f32) {
    let Some(preset) = style.cold.motion_ref().and_then(ColdMotionSvg::animation) else {
        return;
    };
    if !matches!(
        preset,
        AnimationPreset::Spin
            | AnimationPreset::Ping
            | AnimationPreset::Pulse
            | AnimationPreset::Bounce
    ) {
        return;
    }
    let base_op = style.hot.opacity.unwrap_or(1.0);
    let frame = eval_animation_frame(preset, t_secs, base_op);
    // Clear the live preset once evaluated so deterministic `IssContext::with_animation_time`
    // and `eval_animation` snapshots do not re-trigger auto-clock playback inside `IssBox`.
    style.cold.make_mut_motion().set_animation(None);

    if let Some(op) = frame.opacity {
        style.hot.opacity = OptF32::some(op);
    }

    if frame.rotate_deg.is_some() || frame.scale.is_some() || frame.translate_y_pct.is_some() {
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
    }

    style.recompute_features();
}

#[inline]
fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn lerp_color(a: IssColor, b: IssColor, t: f32) -> IssColor {
    let t = t.clamp(0.0, 1.0);
    // Match Chromium CSS premultiplied sRGB color interpolation.
    let aa = f32::from(a.a) / 255.0;
    let ba = f32::from(b.a) / 255.0;
    let out_a = lerp_f32(aa, ba, t);
    if out_a <= 1e-6 {
        return IssColor::TRANSPARENT;
    }
    let r = lerp_f32(f32::from(a.r) * aa, f32::from(b.r) * ba, t) / out_a;
    let g = lerp_f32(f32::from(a.g) * aa, f32::from(b.g) * ba, t) / out_a;
    let bl = lerp_f32(f32::from(a.b) * aa, f32::from(b.b) * ba, t) / out_a;
    IssColor::rgba(
        r.round().clamp(0.0, 255.0) as u8,
        g.round().clamp(0.0, 255.0) as u8,
        bl.round().clamp(0.0, 255.0) as u8,
        (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

#[derive(Clone, Copy)]
struct TransitionMask {
    colors: bool,
    opacity: bool,
    shadow: bool,
    transform: bool,
    layout: bool,
}

impl TransitionMask {
    fn from_property(prop: TransitionProperty, custom: Option<&str>) -> Self {
        match prop {
            TransitionProperty::None => Self {
                colors: false,
                opacity: false,
                shadow: false,
                transform: false,
                layout: false,
            },
            TransitionProperty::Default => Self {
                colors: true,
                opacity: true,
                shadow: true,
                transform: true,
                layout: false,
            },
            TransitionProperty::All => Self {
                colors: true,
                opacity: true,
                shadow: true,
                transform: true,
                layout: true,
            },
            TransitionProperty::Colors => Self {
                colors: true,
                opacity: false,
                shadow: false,
                transform: false,
                layout: false,
            },
            TransitionProperty::Opacity => Self {
                colors: false,
                opacity: true,
                shadow: false,
                transform: false,
                layout: false,
            },
            TransitionProperty::Shadow => Self {
                colors: false,
                opacity: false,
                shadow: true,
                transform: false,
                layout: false,
            },
            TransitionProperty::Transform => Self {
                colors: false,
                opacity: false,
                shadow: false,
                transform: true,
                layout: false,
            },
            TransitionProperty::Custom => {
                let mut mask = Self {
                    colors: false,
                    opacity: false,
                    shadow: false,
                    transform: false,
                    layout: false,
                };
                if let Some(list) = custom {
                    for raw in list.split(',') {
                        match raw.trim() {
                            "all" => {
                                return Self {
                                    colors: true,
                                    opacity: true,
                                    shadow: true,
                                    transform: true,
                                    layout: true,
                                };
                            }
                            "color"
                            | "background-color"
                            | "border-color"
                            | "outline-color"
                            | "text-decoration-color"
                            | "fill"
                            | "stroke" => mask.colors = true,
                            "opacity" => mask.opacity = true,
                            "box-shadow" | "shadow" => mask.shadow = true,
                            "transform" | "translate" | "scale" | "rotate" => mask.transform = true,
                            "width" | "height" | "padding" | "margin" | "gap" | "border-radius"
                            | "border-width" | "font-size" | "stroke-width" | "zoom" => {
                                mask.layout = true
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
    } else if to_m.is_some_and(ColdMotionSvg::duration_initial) {
        0.0
    } else if let Some(ms) = from_m.and_then(ColdMotionSvg::duration_ms) {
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
        .or_else(|| from_m.and_then(ColdMotionSvg::delay_ms))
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
    } else if to_m.is_some_and(ColdMotionSvg::duration_initial) {
        0.0
    } else if let Some(ms) = from_m.and_then(ColdMotionSvg::duration_ms) {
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
        .or_else(|| from_m.and_then(ColdMotionSvg::delay_ms))
        .unwrap_or(0.0);
    if duration_ms <= 0.0 {
        return if elapsed_ms < delay_ms {
            from_ref.into_owned()
        } else {
            to_ref.into_owned()
        };
    }

    let raw_t = ((elapsed_ms - delay_ms) / duration_ms).clamp(0.0, 1.0);
    if raw_t <= 0.0 {
        return from_ref.into_owned();
    }
    if raw_t >= 1.0 {
        return to_ref.into_owned();
    }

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

    let e = if timing_opt == Some(TransitionTiming::Custom) && custom_timing == Some("ease") {
        eval_cubic_bezier(0.25, 0.1, 0.25, 1.0, raw_t)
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

    // Colors: bg, text_color, border_color, svg fill/stroke
    if mask.colors {
        if from_ref.bg().is_some() || to_ref.bg().is_some() {
            let a = from_ref.bg().unwrap_or(IssColor::TRANSPARENT);
            let b = to_ref.bg().unwrap_or(IssColor::TRANSPARENT);
            out.hot.bg = lerp_color(a, b, e);
            out.hot.flags.set_has_bg(true);
        }
        if let (Some(a), Some(b)) = (from_ref.text_color(), to_ref.text_color()) {
            out.hot.text_color = lerp_color(a, b, e);
            out.hot.flags.set_has_text_color(true);
        }
        if let (Some(a), Some(b)) = (from_ref.border_color(), to_ref.border_color()) {
            out.hot.border_color = lerp_color(a, b, e);
            out.hot.flags.set_has_border_color(true);
        }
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

    // Shadow alpha interpolation (avoid touching ColdEffects unless both sides define shadow alpha)
    if mask.shadow {
        if let (Some(fe), Some(te)) = (from_ref.cold_effects(), to_ref.cold_effects()) {
            if let (Some(a), Some(b)) = (fe.shadow_alpha(), te.shadow_alpha()) {
                out.cold.make_mut_effects().shadow_alpha_q =
                    ColdEffects::encode_alpha(lerp_f32(a, b, e));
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
        if let (Some(IssLength::Px(a)), Some(IssLength::Px(b))) =
            (from_ref.width(), to_ref.width())
        {
            out.hot.width = Some(IssLength::Px(lerp_f32(a, b, e).max(0.0)));
        }
        if let (Some(IssLength::Px(a)), Some(IssLength::Px(b))) =
            (from_ref.height(), to_ref.height())
        {
            out.hot.height = Some(IssLength::Px(lerp_f32(a, b, e).max(0.0)));
        }
        if from_ref.has_border_radius() || to_ref.has_border_radius() {
            let fr = from_ref.resolved_border_radius();
            let tr = to_ref.resolved_border_radius();
            for i in 0..4 {
                out.hot.border_radius[i] = OptF32::some(lerp_f32(fr[i], tr[i], e).max(0.0));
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

    out.recompute_features();
    out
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
