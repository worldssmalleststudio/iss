//! Typed CSS length and flat RPN `calc()` ASTs (`LengthExpr<S>`, `CalcOp<S>`, `ResolvedLength`).

use core::ops::{Add, Div, Mul, Neg, Sub};
use std::sync::Arc;

use crate::storage::{OwnedStorage, SmallCopyCow, StaticStorage, Storage};
use crate::token::{Token, TokenId, TokenRef};

/// Viewport-relative CSS length units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ViewportUnit {
    Vw,
    Vh,
    Vmin,
    Vmax,
    Dvw,
    Dvh,
    Svw,
    Svh,
    Lvw,
    Lvh,
}

/// Container-query-relative CSS length units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContainerUnit {
    Cqw,
    Cqh,
    Cqi,
    Cqb,
    Cqmin,
    Cqmax,
}

/// Rounding strategy for CSS Values Level 4 `round(<strategy>?, A, B?)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoundStrategy {
    Nearest,
    Up,
    Down,
    ToZero,
}

impl RoundStrategy {
    /// Applies CSS Values Level 4 stepped rounding of `a` to multiples of `b`.
    #[inline]
    pub fn apply(self, a: f32, b: f32) -> f32 {
        let step = b.abs();
        if !a.is_finite() || !step.is_finite() || step <= 1e-12 {
            return 0.0;
        }
        let q = a / step;
        let r = match self {
            Self::Nearest => (q + 0.5).floor(),
            Self::Up => q.ceil(),
            Self::Down => q.floor(),
            Self::ToZero => q.trunc(),
        };
        let out = r * step;
        if out.is_finite() { out } else { 0.0 }
    }
}

/// Flat RPN instruction for authored `calc()` / `min()` / `max()` / `clamp()` /
/// `round()` / `abs()` / `sign()` / `mod()` / `rem()` expressions.
#[derive(Debug, Clone, PartialEq)]
pub enum CalcOp<S: Storage> {
    Px(f32),
    Rem(f32),
    Em(f32),
    Lh(f32),
    Percent(f32),
    Viewport(ViewportUnit, f32),
    Container(ContainerUnit, f32),
    /// Pushes resolved token px, or `f32::NAN` if unbound (consumed by `Fallback`).
    Token(TokenRef<S>),
    /// Pops `(fallback, primary)`; pushes `if primary.is_finite() { primary } else { fallback }`.
    Fallback,
    Add,
    Sub,
    Mul(f32),
    Div(f32),
    /// Pops `(rhs, lhs)` and multiplies them (for dynamic `var(--k) * (100% + 2px)`).
    MulBinary,
    /// Pops `(rhs, lhs)` and divides `lhs / rhs` (when `rhs != 0`).
    DivBinary,
    Min,
    Max,
    Clamp,
    /// Pops `(step, value)` and rounds `value` to multiples of `step` per `RoundStrategy`.
    Round(RoundStrategy),
    /// Pops `value` and pushes `value.abs()`.
    Abs,
    /// Pops `value` and pushes `-1.0`, `0.0`, or `1.0`.
    Sign,
    /// Pops `(rhs, lhs)` and computes CSS Values 4 `mod(lhs, rhs)` (same sign as `rhs`).
    Mod,
    /// Pops `(rhs, lhs)` and computes CSS Values 4 `rem(lhs, rhs)` (same sign as `lhs`).
    RemOp,
}

impl Copy for CalcOp<StaticStorage> {}

impl<S: Storage> CalcOp<S> {
    pub fn to_owned_op(&self) -> CalcOp<OwnedStorage> {
        match self {
            Self::Px(v) => CalcOp::Px(*v),
            Self::Rem(v) => CalcOp::Rem(*v),
            Self::Em(v) => CalcOp::Em(*v),
            Self::Lh(v) => CalcOp::Lh(*v),
            Self::Percent(p) => CalcOp::Percent(*p),
            Self::Viewport(u, v) => CalcOp::Viewport(*u, *v),
            Self::Container(u, v) => CalcOp::Container(*u, *v),
            Self::Token(t) => CalcOp::Token(t.to_owned_ref()),
            Self::Fallback => CalcOp::Fallback,
            Self::Add => CalcOp::Add,
            Self::Sub => CalcOp::Sub,
            Self::Mul(k) => CalcOp::Mul(*k),
            Self::Div(k) => CalcOp::Div(*k),
            Self::MulBinary => CalcOp::MulBinary,
            Self::DivBinary => CalcOp::DivBinary,
            Self::Min => CalcOp::Min,
            Self::Max => CalcOp::Max,
            Self::Clamp => CalcOp::Clamp,
            Self::Round(s) => CalcOp::Round(*s),
            Self::Abs => CalcOp::Abs,
            Self::Sign => CalcOp::Sign,
            Self::Mod => CalcOp::Mod,
            Self::RemOp => CalcOp::RemOp,
        }
    }
}

/// Authored length AST inside `StyleSpecData<S>`.
#[derive(Debug, Clone, PartialEq)]
pub enum LengthExpr<S: Storage> {
    Px(f32),
    Rem(f32),
    Em(f32),
    Lh(f32),
    Percent(f32),
    Viewport(ViewportUnit, f32),
    Container(ContainerUnit, f32),
    /// Canonical affine `pct * basis + px`.
    Linear { pct: f32, px: f32 },
    /// Token reference carrying both `TokenId(u64)` and original name for verified CSS emission.
    Token {
        token: TokenRef<S>,
        fallback_px: Option<f32>,
    },
    /// General RPN tape for arbitrary nested expressions.
    Calc(S::Slice<CalcOp<S>>),
}

impl Copy for LengthExpr<StaticStorage> {}

impl LengthExpr<StaticStorage> {
    pub const ZERO: Self = Self::Px(0.0);
}

impl<S: Storage> LengthExpr<S> {
    /// Returns `true` when this length depends on live viewport, `@container`, inherited
    /// font (`em`/`lh`), or theme/custom-property tokens.
    pub fn has_live_unit(&self) -> bool {
        match self {
            Self::Px(_) | Self::Rem(_) | Self::Percent(_) | Self::Linear { .. } => false,
            Self::Em(_) | Self::Lh(_) | Self::Viewport(_, _) | Self::Container(_, _)
            | Self::Token { .. } => true,
            Self::Calc(ops) => ops.as_ref().iter().any(|op| {
                matches!(
                    op,
                    CalcOp::Em(_)
                        | CalcOp::Lh(_)
                        | CalcOp::Viewport(_, _)
                        | CalcOp::Container(_, _)
                        | CalcOp::Token(_)
                )
            }),
        }
    }

    /// Returns `true` when this length is a percentage, `calc()`/`min()`/`max()`/`clamp()`,
    /// or live-unit expression that cannot be collapsed to a fixed px literal at `view()` time.
    pub fn has_non_px_math(&self) -> bool {
        !matches!(self, Self::Px(_) | Self::Rem(_))
    }

    pub fn to_owned_expr(&self) -> LengthExpr<OwnedStorage> {
        match self {
            Self::Px(v) => LengthExpr::Px(*v),
            Self::Rem(v) => LengthExpr::Rem(*v),
            Self::Em(v) => LengthExpr::Em(*v),
            Self::Lh(v) => LengthExpr::Lh(*v),
            Self::Percent(p) => LengthExpr::Percent(*p),
            Self::Viewport(u, v) => LengthExpr::Viewport(*u, *v),
            Self::Container(u, v) => LengthExpr::Container(*u, *v),
            Self::Linear { pct, px } => LengthExpr::Linear { pct: *pct, px: *px },
            Self::Token { token, fallback_px } => LengthExpr::Token {
                token: token.to_owned_ref(),
                fallback_px: *fallback_px,
            },
            Self::Calc(ops) => {
                let owned: Vec<CalcOp<OwnedStorage>> =
                    ops.as_ref().iter().map(CalcOp::to_owned_op).collect();
                LengthExpr::Calc(Arc::from(owned))
            }
        }
    }

    /// Resolves font/root-relative units into a box-size-independent [`ResolvedLength`].
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_to_length(
        &self,
        root_font_px: f32,
        font_px: f32,
        lh_px: f32,
        vp_w: f32,
        vp_h: f32,
        cq_w: f32,
        cq_h: f32,
    ) -> ResolvedLength {
        self.resolve_with_tokens(
            root_font_px,
            font_px,
            lh_px,
            vp_w,
            vp_h,
            cq_w,
            cq_h,
            |_| None,
        )
    }

    /// Resolves font/root/viewport/container units AND typed design tokens into a
    /// box-size-independent [`ResolvedLength`], folding linear `calc()` tapes when possible.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_with_tokens<F>(
        &self,
        root_font_px: f32,
        font_px: f32,
        lh_px: f32,
        vp_w: f32,
        vp_h: f32,
        cq_w: f32,
        cq_h: f32,
        lookup_token: F,
    ) -> ResolvedLength
    where
        F: Fn(TokenId) -> Option<ResolvedLength>,
    {
        self.resolve_with_container_axes(
            root_font_px,
            font_px,
            lh_px,
            vp_w,
            vp_h,
            cq_w,
            cq_h,
            false,
            lookup_token,
        )
    }

    /// Like [`Self::resolve_with_tokens`], additionally taking whether the query container's
    /// inline axis is vertical (`writing-mode: vertical-*`), which swaps `cqi` / `cqb` relative to
    /// the physical `cqw` / `cqh`. Negative or non-finite container dimensions resolve as `0`.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_with_container_axes<F>(
        &self,
        root_font_px: f32,
        font_px: f32,
        lh_px: f32,
        vp_w: f32,
        vp_h: f32,
        cq_w: f32,
        cq_h: f32,
        cq_vertical: bool,
        lookup_token: F,
    ) -> ResolvedLength
    where
        F: Fn(TokenId) -> Option<ResolvedLength>,
    {
        match self {
            Self::Px(v) => ResolvedLength::Px(*v),
            Self::Rem(v) => ResolvedLength::Px(*v * root_font_px),
            Self::Em(v) => ResolvedLength::Px(*v * font_px),
            Self::Lh(v) => ResolvedLength::Px(*v * lh_px),
            Self::Percent(p) => ResolvedLength::Percent(*p),
            Self::Viewport(u, v) => ResolvedLength::Px(resolve_viewport(*u, *v, vp_w, vp_h)),
            Self::Container(u, v) => {
                ResolvedLength::Px(resolve_container(*u, *v, cq_w, cq_h, cq_vertical))
            }
            Self::Linear { pct, px } => ResolvedLength::Linear { pct: *pct, px: *px },
            Self::Token { token, fallback_px } => lookup_token(token.id)
                .unwrap_or_else(|| ResolvedLength::Px(fallback_px.unwrap_or(0.0))),
            Self::Calc(ops) => {
                // Track an operand-level stack of resolved sub-tapes so `CalcOp::Fallback`
                // cleanly selects between `primary` (bound vs unbound) and `fallback` without
                // leaving NaN sentinels in the output tape.
                #[derive(Clone)]
                enum StackItem {
                    Unbound,
                    Linear { pct: f32, px: f32 },
                    Tape(Vec<ResolvedCalcOp>),
                }

                impl StackItem {
                    fn into_tape(self) -> Vec<ResolvedCalcOp> {
                        match self {
                            Self::Unbound => vec![ResolvedCalcOp::Px(0.0)],
                            Self::Linear { pct, px } => {
                                if pct == 0.0 {
                                    vec![ResolvedCalcOp::Px(px)]
                                } else if px == 0.0 {
                                    vec![ResolvedCalcOp::Percent(pct)]
                                } else {
                                    vec![
                                        ResolvedCalcOp::Percent(pct),
                                        ResolvedCalcOp::Px(px),
                                        ResolvedCalcOp::Add,
                                    ]
                                }
                            }
                            Self::Tape(t) => t,
                        }
                    }

                    fn from_resolved(r: ResolvedLength) -> Self {
                        match r {
                            ResolvedLength::Px(px) => Self::Linear { pct: 0.0, px },
                            ResolvedLength::Percent(pct) => Self::Linear { pct, px: 0.0 },
                            ResolvedLength::Linear { pct, px } => Self::Linear { pct, px },
                            ResolvedLength::Calc(c) => Self::Tape(c.as_slice().to_vec()),
                        }
                    }
                }

                let mut stack: Vec<StackItem> = Vec::with_capacity(8);
                for op in ops.as_ref() {
                    match op {
                        CalcOp::Px(v) => stack.push(StackItem::Linear { pct: 0.0, px: *v }),
                        CalcOp::Rem(v) => {
                            stack.push(StackItem::Linear { pct: 0.0, px: *v * root_font_px })
                        }
                        CalcOp::Em(v) => {
                            stack.push(StackItem::Linear { pct: 0.0, px: *v * font_px })
                        }
                        CalcOp::Lh(v) => {
                            stack.push(StackItem::Linear { pct: 0.0, px: *v * lh_px })
                        }
                        CalcOp::Percent(p) => stack.push(StackItem::Linear { pct: *p, px: 0.0 }),
                        CalcOp::Viewport(u, v) => stack.push(StackItem::Linear {
                            pct: 0.0,
                            px: resolve_viewport(*u, *v, vp_w, vp_h),
                        }),
                        CalcOp::Container(u, v) => stack.push(StackItem::Linear {
                            pct: 0.0,
                            px: resolve_container(*u, *v, cq_w, cq_h, cq_vertical),
                        }),
                        CalcOp::Token(t) => match lookup_token(t.id) {
                            Some(resolved) => stack.push(StackItem::from_resolved(resolved)),
                            None => stack.push(StackItem::Unbound),
                        },
                        CalcOp::Fallback => {
                            if stack.len() >= 2 {
                                let fallback = stack.pop().unwrap();
                                let primary = stack.pop().unwrap();
                                match primary {
                                    StackItem::Unbound => stack.push(fallback),
                                    other => stack.push(other),
                                }
                            }
                        }
                        CalcOp::Add => {
                            if stack.len() >= 2 {
                                let rhs = stack.pop().unwrap();
                                let lhs = stack.pop().unwrap();
                                match (lhs, rhs) {
                                    (
                                        StackItem::Linear { pct: lp, px: lx },
                                        StackItem::Linear { pct: rp, px: rx },
                                    ) => stack.push(StackItem::Linear {
                                        pct: lp + rp,
                                        px: lx + rx,
                                    }),
                                    (l, r) => {
                                        let mut t = l.into_tape();
                                        t.extend(r.into_tape());
                                        t.push(ResolvedCalcOp::Add);
                                        stack.push(StackItem::Tape(t));
                                    }
                                }
                            }
                        }
                        CalcOp::Sub => {
                            if stack.len() >= 2 {
                                let rhs = stack.pop().unwrap();
                                let lhs = stack.pop().unwrap();
                                match (lhs, rhs) {
                                    (
                                        StackItem::Linear { pct: lp, px: lx },
                                        StackItem::Linear { pct: rp, px: rx },
                                    ) => stack.push(StackItem::Linear {
                                        pct: lp - rp,
                                        px: lx - rx,
                                    }),
                                    (l, r) => {
                                        let mut t = l.into_tape();
                                        t.extend(r.into_tape());
                                        t.push(ResolvedCalcOp::Sub);
                                        stack.push(StackItem::Tape(t));
                                    }
                                }
                            }
                        }
                        CalcOp::Mul(k) => {
                            if let Some(top) = stack.pop() {
                                match top {
                                    StackItem::Linear { pct, px } => stack.push(StackItem::Linear {
                                        pct: pct * *k,
                                        px: px * *k,
                                    }),
                                    other => {
                                        let mut t = other.into_tape();
                                        t.push(ResolvedCalcOp::Mul(*k));
                                        stack.push(StackItem::Tape(t));
                                    }
                                }
                            }
                        }
                        CalcOp::Div(k) => {
                            if let Some(top) = stack.pop() {
                                if k.abs() > 1e-12 {
                                    match top {
                                        StackItem::Linear { pct, px } => {
                                            stack.push(StackItem::Linear {
                                                pct: pct / *k,
                                                px: px / *k,
                                            })
                                        }
                                        other => {
                                            let mut t = other.into_tape();
                                            t.push(ResolvedCalcOp::Div(*k));
                                            stack.push(StackItem::Tape(t));
                                        }
                                    }
                                } else {
                                    // Division by zero is not foldable; defer to the tape so the
                                    // evaluator yields a non-finite result instead of the dividend.
                                    let mut t = top.into_tape();
                                    t.push(ResolvedCalcOp::Div(*k));
                                    stack.push(StackItem::Tape(t));
                                }
                            }
                        }
                        CalcOp::MulBinary => {
                            if stack.len() >= 2 {
                                let rhs = stack.pop().unwrap();
                                let lhs = stack.pop().unwrap();
                                match (lhs, rhs) {
                                    (
                                        StackItem::Linear { pct: 0.0, px: k },
                                        StackItem::Linear { pct, px },
                                    )
                                    | (
                                        StackItem::Linear { pct, px },
                                        StackItem::Linear { pct: 0.0, px: k },
                                    ) => stack.push(StackItem::Linear {
                                        pct: pct * k,
                                        px: px * k,
                                    }),
                                    (l, r) => {
                                        let mut t = l.into_tape();
                                        t.extend(r.into_tape());
                                        t.push(ResolvedCalcOp::MulBinary);
                                        stack.push(StackItem::Tape(t));
                                    }
                                }
                            }
                        }
                        CalcOp::DivBinary => {
                            if stack.len() >= 2 {
                                let rhs = stack.pop().unwrap();
                                let lhs = stack.pop().unwrap();
                                match (lhs, rhs) {
                                    (
                                        StackItem::Linear { pct, px },
                                        StackItem::Linear { pct: 0.0, px: k },
                                    ) if k.abs() > 1e-12 => stack.push(StackItem::Linear {
                                        pct: pct / k,
                                        px: px / k,
                                    }),
                                    (l, r) => {
                                        let mut t = l.into_tape();
                                        t.extend(r.into_tape());
                                        t.push(ResolvedCalcOp::DivBinary);
                                        stack.push(StackItem::Tape(t));
                                    }
                                }
                            }
                        }
                        CalcOp::Min => {
                            if stack.len() >= 2 {
                                let rhs = stack.pop().unwrap();
                                let lhs = stack.pop().unwrap();
                                match (lhs, rhs) {
                                    (
                                        StackItem::Linear { pct: lp, px: lx },
                                        StackItem::Linear { pct: rp, px: rx },
                                    ) if lp == 0.0 && rp == 0.0 => stack.push(StackItem::Linear {
                                        pct: 0.0,
                                        px: lx.min(rx),
                                    }),
                                    (l, r) => {
                                        let mut t = l.into_tape();
                                        t.extend(r.into_tape());
                                        t.push(ResolvedCalcOp::Min);
                                        stack.push(StackItem::Tape(t));
                                    }
                                }
                            }
                        }
                        CalcOp::Max => {
                            if stack.len() >= 2 {
                                let rhs = stack.pop().unwrap();
                                let lhs = stack.pop().unwrap();
                                match (lhs, rhs) {
                                    (
                                        StackItem::Linear { pct: lp, px: lx },
                                        StackItem::Linear { pct: rp, px: rx },
                                    ) if lp == 0.0 && rp == 0.0 => stack.push(StackItem::Linear {
                                        pct: 0.0,
                                        px: lx.max(rx),
                                    }),
                                    (l, r) => {
                                        let mut t = l.into_tape();
                                        t.extend(r.into_tape());
                                        t.push(ResolvedCalcOp::Max);
                                        stack.push(StackItem::Tape(t));
                                    }
                                }
                            }
                        }
                        CalcOp::Clamp => {
                            if stack.len() >= 3 {
                                let hi = stack.pop().unwrap();
                                let val = stack.pop().unwrap();
                                let lo = stack.pop().unwrap();
                                match (lo, val, hi) {
                                    (
                                        StackItem::Linear { pct: lp, px: lx },
                                        StackItem::Linear { pct: vp, px: vx },
                                        StackItem::Linear { pct: hp, px: hx },
                                    ) if lp == 0.0 && vp == 0.0 && hp == 0.0 => {
                                        stack.push(StackItem::Linear {
                                            pct: 0.0,
                                            px: vx.min(hx).max(lx),
                                        })
                                    }
                                    (l, v, h) => {
                                        let mut t = l.into_tape();
                                        t.extend(v.into_tape());
                                        t.extend(h.into_tape());
                                        t.push(ResolvedCalcOp::Clamp);
                                        stack.push(StackItem::Tape(t));
                                    }
                                }
                            }
                        }
                        CalcOp::Round(strategy) => {
                            if stack.len() >= 2 {
                                let step = stack.pop().unwrap();
                                let val = stack.pop().unwrap();
                                match (val, step) {
                                    (
                                        StackItem::Linear { pct: vp, px: vx },
                                        StackItem::Linear { pct: sp, px: sx },
                                    ) if vp == 0.0 && sp == 0.0 => {
                                        stack.push(StackItem::Linear {
                                            pct: 0.0,
                                            px: strategy.apply(vx, sx),
                                        })
                                    }
                                    (v, s) => {
                                        let mut t = v.into_tape();
                                        t.extend(s.into_tape());
                                        t.push(ResolvedCalcOp::Round(*strategy));
                                        stack.push(StackItem::Tape(t));
                                    }
                                }
                            }
                        }
                        CalcOp::Abs => {
                            if let Some(val) = stack.pop() {
                                match val {
                                    StackItem::Linear { pct: 0.0, px } => {
                                        stack.push(StackItem::Linear {
                                            pct: 0.0,
                                            px: px.abs(),
                                        })
                                    }
                                    other => {
                                        let mut t = other.into_tape();
                                        t.push(ResolvedCalcOp::Abs);
                                        stack.push(StackItem::Tape(t));
                                    }
                                }
                            }
                        }
                        CalcOp::Sign => {
                            if let Some(val) = stack.pop() {
                                match val {
                                    StackItem::Linear { pct: 0.0, px } => {
                                        let s = if px > 0.0 {
                                            1.0
                                        } else if px < 0.0 {
                                            -1.0
                                        } else {
                                            0.0
                                        };
                                        stack.push(StackItem::Linear { pct: 0.0, px: s });
                                    }
                                    other => {
                                        let mut t = other.into_tape();
                                        t.push(ResolvedCalcOp::Sign);
                                        stack.push(StackItem::Tape(t));
                                    }
                                }
                            }
                        }
                        CalcOp::Mod => {
                            if stack.len() >= 2 {
                                let rhs = stack.pop().unwrap();
                                let lhs = stack.pop().unwrap();
                                match (lhs, rhs) {
                                    (
                                        StackItem::Linear { pct: lp, px: lx },
                                        StackItem::Linear { pct: rp, px: rx },
                                    ) if lp == 0.0 && rp == 0.0 => {
                                        let res = if rx.abs() > 1e-12 {
                                            lx - rx * (lx / rx).floor()
                                        } else {
                                            0.0
                                        };
                                        stack.push(StackItem::Linear {
                                            pct: 0.0,
                                            px: if res.is_finite() { res } else { 0.0 },
                                        });
                                    }
                                    (l, r) => {
                                        let mut t = l.into_tape();
                                        t.extend(r.into_tape());
                                        t.push(ResolvedCalcOp::Mod);
                                        stack.push(StackItem::Tape(t));
                                    }
                                }
                            }
                        }
                        CalcOp::RemOp => {
                            if stack.len() >= 2 {
                                let rhs = stack.pop().unwrap();
                                let lhs = stack.pop().unwrap();
                                match (lhs, rhs) {
                                    (
                                        StackItem::Linear { pct: lp, px: lx },
                                        StackItem::Linear { pct: rp, px: rx },
                                    ) if lp == 0.0 && rp == 0.0 => {
                                        let res = if rx.abs() > 1e-12 { lx % rx } else { 0.0 };
                                        stack.push(StackItem::Linear {
                                            pct: 0.0,
                                            px: if res.is_finite() { res } else { 0.0 },
                                        });
                                    }
                                    (l, r) => {
                                        let mut t = l.into_tape();
                                        t.extend(r.into_tape());
                                        t.push(ResolvedCalcOp::RemOp);
                                        stack.push(StackItem::Tape(t));
                                    }
                                }
                            }
                        }
                    }
                }
                match stack.pop() {
                    Some(StackItem::Linear { pct, px }) => {
                        if pct == 0.0 {
                            ResolvedLength::Px(px)
                        } else if px == 0.0 {
                            ResolvedLength::Percent(pct)
                        } else {
                            ResolvedLength::Linear { pct, px }
                        }
                    }
                    Some(StackItem::Tape(t)) => ResolvedLength::Calc(SmallCopyCow::from_vec(t)),
                    Some(StackItem::Unbound) | None => ResolvedLength::ZERO,
                }
            }
        }
    }
}

#[inline]
fn resolve_viewport(unit: ViewportUnit, val: f32, vp_w: f32, vp_h: f32) -> f32 {
    let pct = val * 0.01;
    match unit {
        ViewportUnit::Vw | ViewportUnit::Dvw | ViewportUnit::Svw | ViewportUnit::Lvw => vp_w * pct,
        ViewportUnit::Vh | ViewportUnit::Dvh | ViewportUnit::Svh | ViewportUnit::Lvh => vp_h * pct,
        ViewportUnit::Vmin => vp_w.min(vp_h) * pct,
        ViewportUnit::Vmax => vp_w.max(vp_h) * pct,
    }
}

/// Clamps a container dimension: negative or non-finite sizes resolve to `0`.
#[inline]
fn sanitize_container_dim(v: f32) -> f32 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

#[inline]
fn resolve_container(unit: ContainerUnit, val: f32, cq_w: f32, cq_h: f32, vertical: bool) -> f32 {
    let pct = val * 0.01;
    let (cq_w, cq_h) = (sanitize_container_dim(cq_w), sanitize_container_dim(cq_h));
    // `cqi` / `cqb` follow the container's writing mode: the inline axis is the physical
    // height for vertical writing modes.
    let (inline, block) = if vertical { (cq_h, cq_w) } else { (cq_w, cq_h) };
    match unit {
        ContainerUnit::Cqw => cq_w * pct,
        ContainerUnit::Cqh => cq_h * pct,
        ContainerUnit::Cqi => inline * pct,
        ContainerUnit::Cqb => block * pct,
        ContainerUnit::Cqmin => cq_w.min(cq_h) * pct,
        ContainerUnit::Cqmax => cq_w.max(cq_h) * pct,
    }
}

/// Resolved RPN op for non-linear `min()` / `max()` / `clamp()` / `round()` / `abs()` /
/// `sign()` / `mod()` / `rem()` mixing `%` and `px`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResolvedCalcOp {
    Px(f32),
    Percent(f32),
    Add,
    Sub,
    Mul(f32),
    Div(f32),
    MulBinary,
    DivBinary,
    Min,
    Max,
    Clamp,
    Round(RoundStrategy),
    Abs,
    Sign,
    Mod,
    RemOp,
}

impl Default for ResolvedCalcOp {
    #[inline]
    fn default() -> Self {
        Self::Px(0.0)
    }
}

/// Box-size-independent resolved length stored in `ComputedStyle`.
#[derive(Debug, Clone, PartialEq)]
pub enum ResolvedLength {
    Px(f32),
    Percent(f32),
    Linear { pct: f32, px: f32 },
    Calc(SmallCopyCow<ResolvedCalcOp, 8>),
}

impl Default for ResolvedLength {
    #[inline]
    fn default() -> Self {
        Self::ZERO
    }
}

impl ResolvedLength {
    pub const ZERO: Self = Self::Px(0.0);

    /// Returns `true` when this length contains any percentage term (requiring a finite basis).
    #[inline]
    pub fn has_percent(&self) -> bool {
        match self {
            Self::Px(_) => false,
            Self::Percent(_) => true,
            Self::Linear { pct, .. } => *pct != 0.0,
            Self::Calc(ops) => ops
                .as_slice()
                .iter()
                .any(|op| matches!(op, ResolvedCalcOp::Percent(_))),
        }
    }

    /// Evaluates against `basis_px`, returning `None` when percentage-bearing and `basis_px` is
    /// indefinite (`!basis_px.is_finite()`).
    #[inline]
    pub fn resolve_px_checked(&self, basis_px: f32) -> Option<f32> {
        if self.has_percent() && !basis_px.is_finite() {
            None
        } else {
            Some(self.resolve_px(basis_px))
        }
    }

    /// Evaluates against a concrete containing-block axis length `basis_px` in O(nodes) with 0 allocs.
    #[inline]
    pub fn resolve_px(&self, basis_px: f32) -> f32 {
        match self {
            Self::Px(px) => *px,
            Self::Percent(p) => basis_px * (*p * 0.01),
            Self::Linear { pct, px } => basis_px * (*pct * 0.01) + *px,
            Self::Calc(ops) => eval_resolved_rpn(ops.as_slice(), basis_px),
        }
    }

    /// Converts a resolved length back into a `LengthExpr<OwnedStorage>` (preserving RPN `calc()`
    /// operations like `min()`/`max()`/`clamp()` after token substitution).
    pub fn to_length_expr(&self) -> LengthExpr<OwnedStorage> {
        match self {
            Self::Px(px) => LengthExpr::Px(*px),
            Self::Percent(p) => LengthExpr::Percent(*p),
            Self::Linear { pct, px } => LengthExpr::Linear { pct: *pct, px: *px },
            Self::Calc(ops) => {
                let converted: Vec<CalcOp<OwnedStorage>> = ops
                    .as_slice()
                    .iter()
                    .map(|op| match op {
                        ResolvedCalcOp::Px(v) => CalcOp::Px(*v),
                        ResolvedCalcOp::Percent(p) => CalcOp::Percent(*p),
                        ResolvedCalcOp::Add => CalcOp::Add,
                        ResolvedCalcOp::Sub => CalcOp::Sub,
                        ResolvedCalcOp::Mul(s) => CalcOp::Mul(*s),
                        ResolvedCalcOp::Div(s) => CalcOp::Div(*s),
                        ResolvedCalcOp::MulBinary => CalcOp::MulBinary,
                        ResolvedCalcOp::DivBinary => CalcOp::DivBinary,
                        ResolvedCalcOp::Min => CalcOp::Min,
                        ResolvedCalcOp::Max => CalcOp::Max,
                        ResolvedCalcOp::Clamp => CalcOp::Clamp,
                        ResolvedCalcOp::Round(s) => CalcOp::Round(*s),
                        ResolvedCalcOp::Abs => CalcOp::Abs,
                        ResolvedCalcOp::Sign => CalcOp::Sign,
                        ResolvedCalcOp::Mod => CalcOp::Mod,
                        ResolvedCalcOp::RemOp => CalcOp::RemOp,
                    })
                    .collect();
                LengthExpr::Calc(Arc::from(converted))
            }
        }
    }

    /// Parses a simple CSS length or percentage token (`0`, `16px`, `2rem`, `50%`, `calc(100% - 16px)`).
    pub fn parse_css_simple(raw: &str, root_font_px: f32) -> Option<Self> {
        let s = raw.trim();
        if s.is_empty() {
            return None;
        }
        if s == "0" {
            return Some(Self::Px(0.0));
        }
        if let Some(p) = s.strip_suffix('%') {
            let v: f32 = p.trim().parse().ok()?;
            return v.is_finite().then_some(Self::Percent(v));
        }
        if let Some(px) = s.strip_suffix("px") {
            let v: f32 = px.trim().parse().ok()?;
            return v.is_finite().then_some(Self::Px(v));
        }
        if let Some(rem) = s.strip_suffix("rem") {
            let v: f32 = rem.trim().parse().ok()?;
            return v.is_finite().then_some(Self::Px(v * root_font_px));
        }
        if let Some(em) = s.strip_suffix("em") {
            let v: f32 = em.trim().parse().ok()?;
            return v.is_finite().then_some(Self::Px(v * root_font_px));
        }
        if let Some(inner) = s
            .strip_prefix("calc(")
            .and_then(|rest| rest.strip_suffix(')'))
        {
            return parse_simple_calc_linear(inner.trim(), root_font_px);
        }
        if let Ok(v) = s.parse::<f32>()
            && v == 0.0 {
                return Some(Self::Px(0.0));
            }
        None
    }
}

fn parse_simple_calc_linear(expr: &str, root_font_px: f32) -> Option<ResolvedLength> {
    let mut pct = 0.0f32;
    let mut px = 0.0f32;
    let mut sign = 1.0f32;
    let tokens: Vec<&str> = expr.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    let mut i = 0;
    while i < tokens.len() {
        let tok = tokens[i];
        if tok == "+" {
            sign = 1.0;
            i += 1;
            continue;
        }
        if tok == "-" {
            sign = -1.0;
            i += 1;
            continue;
        }
        match ResolvedLength::parse_css_simple(tok, root_font_px)? {
            ResolvedLength::Px(v) => px += sign * v,
            ResolvedLength::Percent(p) => pct += sign * p,
            ResolvedLength::Linear { pct: lp, px: lx } => {
                pct += sign * lp;
                px += sign * lx;
            }
            ResolvedLength::Calc(_) => return None,
        }
        sign = 1.0;
        i += 1;
    }
    if pct == 0.0 {
        Some(ResolvedLength::Px(px))
    } else if px == 0.0 {
        Some(ResolvedLength::Percent(pct))
    } else {
        Some(ResolvedLength::Linear { pct, px })
    }
}

/// Inline operand stack depth for [`eval_resolved_rpn`]; deeper tapes spill to the heap.
const RPN_INLINE_STACK: usize = 16;

/// Evaluates a flat RPN [`ResolvedCalcOp`] tape.
///
/// Tapes whose operand depth fits `RPN_INLINE_STACK` run on a fixed stack array with zero
/// allocations; deeper tapes (e.g. nested `clamp()`) re-run on a heap stack sized to the tape so
/// operands are never silently dropped. Division by zero follows IEEE-754 (`+/-inf` or NaN) and a
/// non-finite final result resolves to `0.0`.
///
/// Exhaustive match with zero wildcard arms (RFC-00 R7).
#[inline]
pub fn eval_resolved_rpn(ops: &[ResolvedCalcOp], basis_px: f32) -> f32 {
    let mut inline = [0.0_f32; RPN_INLINE_STACK];
    if let Some(v) = eval_rpn_on(ops, basis_px, &mut inline) {
        return v;
    }
    let mut heap = vec![0.0_f32; ops.len().max(1)];
    eval_rpn_on(ops, basis_px, &mut heap).unwrap_or(0.0)
}

/// Core RPN loop over a caller-provided stack. Returns `None` when `stack` is too small.
fn eval_rpn_on(ops: &[ResolvedCalcOp], basis_px: f32, stack: &mut [f32]) -> Option<f32> {
    let cap = stack.len();
    let mut sp = 0usize;
    for &op in ops {
        match op {
            ResolvedCalcOp::Px(v) => {
                if sp >= cap {
                    return None;
                }
                stack[sp] = v;
                sp += 1;
            }
            ResolvedCalcOp::Percent(p) => {
                if sp >= cap {
                    return None;
                }
                stack[sp] = basis_px * (p * 0.01);
                sp += 1;
            }
            ResolvedCalcOp::Add => {
                if sp >= 2 {
                    sp -= 1;
                    stack[sp - 1] += stack[sp];
                }
            }
            ResolvedCalcOp::Sub => {
                if sp >= 2 {
                    sp -= 1;
                    stack[sp - 1] -= stack[sp];
                }
            }
            ResolvedCalcOp::Mul(k) => {
                if sp >= 1 {
                    stack[sp - 1] *= k;
                }
            }
            ResolvedCalcOp::Div(k) => {
                if sp >= 1 {
                    stack[sp - 1] /= k;
                }
            }
            ResolvedCalcOp::MulBinary => {
                if sp >= 2 {
                    sp -= 1;
                    stack[sp - 1] *= stack[sp];
                }
            }
            ResolvedCalcOp::DivBinary => {
                if sp >= 2 {
                    sp -= 1;
                    stack[sp - 1] /= stack[sp];
                }
            }
            ResolvedCalcOp::Min => {
                if sp >= 2 {
                    sp -= 1;
                    stack[sp - 1] = stack[sp - 1].min(stack[sp]);
                }
            }
            ResolvedCalcOp::Max => {
                if sp >= 2 {
                    sp -= 1;
                    stack[sp - 1] = stack[sp - 1].max(stack[sp]);
                }
            }
            ResolvedCalcOp::Clamp => {
                if sp >= 3 {
                    sp -= 2;
                    let lo = stack[sp - 1];
                    let val = stack[sp];
                    let hi = stack[sp + 1];
                    // CSS Values 4 section 10.4: `clamp(MIN, VAL, MAX)` is
                    // `max(MIN, min(VAL, MAX))`, so MIN wins when MIN > MAX.
                    stack[sp - 1] = val.min(hi).max(lo);
                }
            }
            ResolvedCalcOp::Round(strategy) => {
                if sp >= 2 {
                    sp -= 1;
                    stack[sp - 1] = strategy.apply(stack[sp - 1], stack[sp]);
                }
            }
            ResolvedCalcOp::Abs => {
                if sp >= 1 {
                    stack[sp - 1] = stack[sp - 1].abs();
                }
            }
            ResolvedCalcOp::Sign => {
                if sp >= 1 {
                    let v = stack[sp - 1];
                    stack[sp - 1] = if v > 0.0 {
                        1.0
                    } else if v < 0.0 {
                        -1.0
                    } else {
                        0.0
                    };
                }
            }
            ResolvedCalcOp::Mod => {
                if sp >= 2 {
                    sp -= 1;
                    let a = stack[sp - 1];
                    let b = stack[sp];
                    let res = if b.abs() > 1e-12 {
                        a - b * (a / b).floor()
                    } else {
                        0.0
                    };
                    stack[sp - 1] = if res.is_finite() { res } else { 0.0 };
                }
            }
            ResolvedCalcOp::RemOp => {
                if sp >= 2 {
                    sp -= 1;
                    let a = stack[sp - 1];
                    let b = stack[sp];
                    let res = if b.abs() > 1e-12 { a % b } else { 0.0 };
                    stack[sp - 1] = if res.is_finite() { res } else { 0.0 };
                }
            }
        }
    }
    Some(if sp > 0 && stack[sp - 1].is_finite() {
        stack[sp - 1]
    } else {
        0.0
    })
}

// ============================================================================
// Ergonomic typed Rust `LengthExpr` builders & arithmetic operators
// ============================================================================

impl LengthExpr<OwnedStorage> {
    fn push_rpn(&self, out: &mut Vec<CalcOp<OwnedStorage>>) {
        match self {
            Self::Px(v) => out.push(CalcOp::Px(*v)),
            Self::Rem(v) => out.push(CalcOp::Rem(*v)),
            Self::Em(v) => out.push(CalcOp::Em(*v)),
            Self::Lh(v) => out.push(CalcOp::Lh(*v)),
            Self::Percent(p) => out.push(CalcOp::Percent(*p)),
            Self::Viewport(u, v) => out.push(CalcOp::Viewport(*u, *v)),
            Self::Container(u, v) => out.push(CalcOp::Container(*u, *v)),
            Self::Linear { pct, px } => {
                out.push(CalcOp::Percent(*pct));
                out.push(CalcOp::Px(*px));
                out.push(CalcOp::Add);
            }
            Self::Token { token, fallback_px } => {
                out.push(CalcOp::Token(token.clone()));
                if let Some(fb) = fallback_px {
                    out.push(CalcOp::Px(*fb));
                    out.push(CalcOp::Fallback);
                }
            }
            Self::Calc(ops) => out.extend(ops.iter().cloned()),
        }
    }

    /// Combines two length expressions with `min(self, other)`.
    #[inline]
    pub fn min(self, other: Self) -> Self {
        let mut ops = Vec::with_capacity(4);
        self.push_rpn(&mut ops);
        other.push_rpn(&mut ops);
        ops.push(CalcOp::Min);
        Self::Calc(Arc::from(ops))
    }

    /// Combines two length expressions with `max(self, other)`.
    #[inline]
    pub fn max(self, other: Self) -> Self {
        let mut ops = Vec::with_capacity(4);
        self.push_rpn(&mut ops);
        other.push_rpn(&mut ops);
        ops.push(CalcOp::Max);
        Self::Calc(Arc::from(ops))
    }

    /// Clamps `self` between `min` and `max` (`clamp(min, self, max)`).
    #[inline]
    pub fn clamp_range(self, min: Self, max: Self) -> Self {
        let mut ops = Vec::with_capacity(6);
        min.push_rpn(&mut ops);
        self.push_rpn(&mut ops);
        max.push_rpn(&mut ops);
        ops.push(CalcOp::Clamp);
        Self::Calc(Arc::from(ops))
    }
}

impl Add for LengthExpr<OwnedStorage> {
    type Output = Self;

    #[inline]
    fn add(self, rhs: Self) -> Self::Output {
        let mut ops = Vec::with_capacity(4);
        self.push_rpn(&mut ops);
        rhs.push_rpn(&mut ops);
        ops.push(CalcOp::Add);
        Self::Calc(Arc::from(ops))
    }
}

impl Sub for LengthExpr<OwnedStorage> {
    type Output = Self;

    #[inline]
    fn sub(self, rhs: Self) -> Self::Output {
        let mut ops = Vec::with_capacity(4);
        self.push_rpn(&mut ops);
        rhs.push_rpn(&mut ops);
        ops.push(CalcOp::Sub);
        Self::Calc(Arc::from(ops))
    }
}

impl Mul<f32> for LengthExpr<OwnedStorage> {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: f32) -> Self::Output {
        let mut ops = Vec::with_capacity(3);
        self.push_rpn(&mut ops);
        ops.push(CalcOp::Mul(rhs));
        Self::Calc(Arc::from(ops))
    }
}

impl Mul<LengthExpr<OwnedStorage>> for f32 {
    type Output = LengthExpr<OwnedStorage>;

    #[inline]
    fn mul(self, rhs: LengthExpr<OwnedStorage>) -> Self::Output {
        rhs * self
    }
}

impl Div<f32> for LengthExpr<OwnedStorage> {
    type Output = Self;

    #[inline]
    fn div(self, rhs: f32) -> Self::Output {
        let mut ops = Vec::with_capacity(3);
        self.push_rpn(&mut ops);
        ops.push(CalcOp::Div(rhs));
        Self::Calc(Arc::from(ops))
    }
}

impl Neg for LengthExpr<OwnedStorage> {
    type Output = Self;

    #[inline]
    fn neg(self) -> Self::Output {
        match self {
            Self::Px(v) => Self::Px(-v),
            Self::Rem(v) => Self::Rem(-v),
            Self::Em(v) => Self::Em(-v),
            Self::Lh(v) => Self::Lh(-v),
            Self::Percent(p) => Self::Percent(-p),
            Self::Viewport(u, v) => Self::Viewport(u, -v),
            Self::Container(u, v) => Self::Container(u, -v),
            Self::Linear { pct, px } => Self::Linear { pct: -pct, px: -px },
            other => other * -1.0,
        }
    }
}

/// Ergonomic typed CSS length expression constructors (`px(16.0) + rem(1.5)`,
/// `pct(100.0) - token(SIDE_W)`, `clamp_len(px(24.0), vw(3.4), px(56.0))`).
pub mod builders {
    use super::{ContainerUnit, LengthExpr, ResolvedLength, Token, ViewportUnit};
    use crate::storage::OwnedStorage;

    #[inline]
    pub const fn px(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Px(v)
    }

    #[inline]
    pub const fn rem(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Rem(v)
    }

    #[inline]
    pub const fn em(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Em(v)
    }

    #[inline]
    pub const fn lh(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Lh(v)
    }

    #[inline]
    pub const fn pct(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Percent(v)
    }

    #[inline]
    pub const fn vw(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Viewport(ViewportUnit::Vw, v)
    }

    #[inline]
    pub const fn vh(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Viewport(ViewportUnit::Vh, v)
    }

    #[inline]
    pub const fn vmin(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Viewport(ViewportUnit::Vmin, v)
    }

    #[inline]
    pub const fn vmax(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Viewport(ViewportUnit::Vmax, v)
    }

    #[inline]
    pub const fn dvw(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Viewport(ViewportUnit::Dvw, v)
    }

    #[inline]
    pub const fn dvh(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Viewport(ViewportUnit::Dvh, v)
    }

    #[inline]
    pub const fn svw(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Viewport(ViewportUnit::Svw, v)
    }

    #[inline]
    pub const fn svh(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Viewport(ViewportUnit::Svh, v)
    }

    #[inline]
    pub const fn lvw(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Viewport(ViewportUnit::Lvw, v)
    }

    #[inline]
    pub const fn lvh(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Viewport(ViewportUnit::Lvh, v)
    }

    #[inline]
    pub const fn cqw(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Container(ContainerUnit::Cqw, v)
    }

    #[inline]
    pub const fn cqh(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Container(ContainerUnit::Cqh, v)
    }

    #[inline]
    pub const fn cqi(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Container(ContainerUnit::Cqi, v)
    }

    #[inline]
    pub const fn cqb(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Container(ContainerUnit::Cqb, v)
    }

    #[inline]
    pub const fn cqmin(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Container(ContainerUnit::Cqmin, v)
    }

    #[inline]
    pub const fn cqmax(v: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Container(ContainerUnit::Cqmax, v)
    }

    /// References a compile-time typed `Token<ResolvedLength>` inside a length expression.
    #[inline]
    pub fn token(tok: Token<ResolvedLength>) -> LengthExpr<OwnedStorage> {
        tok.as_length_expr()
    }

    /// References a compile-time typed `Token<ResolvedLength>` with a pixel fallback.
    #[inline]
    pub fn token_or(tok: Token<ResolvedLength>, fallback_px: f32) -> LengthExpr<OwnedStorage> {
        tok.with_fallback_px(fallback_px)
    }

    /// Constructs `min(a, b)`.
    #[inline]
    pub fn min_len(
        a: LengthExpr<OwnedStorage>,
        b: LengthExpr<OwnedStorage>,
    ) -> LengthExpr<OwnedStorage> {
        a.min(b)
    }

    /// Constructs `max(a, b)`.
    #[inline]
    pub fn max_len(
        a: LengthExpr<OwnedStorage>,
        b: LengthExpr<OwnedStorage>,
    ) -> LengthExpr<OwnedStorage> {
        a.max(b)
    }

    /// Constructs `clamp(lo, val, hi)`.
    #[inline]
    pub fn clamp_len(
        lo: LengthExpr<OwnedStorage>,
        val: LengthExpr<OwnedStorage>,
        hi: LengthExpr<OwnedStorage>,
    ) -> LengthExpr<OwnedStorage> {
        val.clamp_range(lo, hi)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rpn_eval_clamp_and_linear() {
        let len = ResolvedLength::Calc(SmallCopyCow::from_slice(&[
            ResolvedCalcOp::Px(100.0),
            ResolvedCalcOp::Percent(50.0),
            ResolvedCalcOp::Px(32.0),
            ResolvedCalcOp::Sub,
            ResolvedCalcOp::Px(400.0),
            ResolvedCalcOp::Clamp,
        ]));
        // 50% of 500 - 32 = 218, clamped to [100, 400] -> 218
        assert!((len.resolve_px(500.0) - 218.0).abs() < 1e-4);
        // 50% of 100 - 32 = 18, clamped to [100, 400] -> 100
        assert!((len.resolve_px(100.0) - 100.0).abs() < 1e-4);
        // 50% of 1000 - 32 = 468, clamped to [100, 400] -> 400
        assert!((len.resolve_px(1000.0) - 400.0).abs() < 1e-4);
    }

    #[test]
    fn static_length_expr_does_not_need_drop() {
        assert!(!core::mem::needs_drop::<LengthExpr<StaticStorage>>());
        assert!(!core::mem::needs_drop::<CalcOp<StaticStorage>>());
    }
}
