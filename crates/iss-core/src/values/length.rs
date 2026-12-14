//! Typed CSS length and flat RPN `calc()` ASTs (`LengthExpr<S>`, `CalcOp<S>`, `ResolvedLength`).

use crate::storage::{SmallCopyCow, StaticStorage, Storage};
use crate::token::TokenRef;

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

/// Flat RPN instruction for authored `calc()` / `min()` / `max()` / `clamp()` expressions.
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
    Min,
    Max,
    Clamp,
}

impl Copy for CalcOp<StaticStorage> {}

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
    /// Resolves font/root-relative units into a box-size-independent [`ResolvedLength`].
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
        match self {
            Self::Px(v) => ResolvedLength::Px(*v),
            Self::Rem(v) => ResolvedLength::Px(*v * root_font_px),
            Self::Em(v) => ResolvedLength::Px(*v * font_px),
            Self::Lh(v) => ResolvedLength::Px(*v * lh_px),
            Self::Percent(p) => ResolvedLength::Percent(*p),
            Self::Viewport(u, v) => ResolvedLength::Px(resolve_viewport(*u, *v, vp_w, vp_h)),
            Self::Container(u, v) => ResolvedLength::Px(resolve_container(*u, *v, cq_w, cq_h)),
            Self::Linear { pct, px } => ResolvedLength::Linear { pct: *pct, px: *px },
            Self::Token { fallback_px, .. } => ResolvedLength::Px(fallback_px.unwrap_or(0.0)),
            Self::Calc(ops) => {
                let mut resolved = Vec::with_capacity(ops.as_ref().len());
                for op in ops.as_ref() {
                    match op {
                        CalcOp::Px(v) => resolved.push(ResolvedCalcOp::Px(*v)),
                        CalcOp::Rem(v) => resolved.push(ResolvedCalcOp::Px(*v * root_font_px)),
                        CalcOp::Em(v) => resolved.push(ResolvedCalcOp::Px(*v * font_px)),
                        CalcOp::Lh(v) => resolved.push(ResolvedCalcOp::Px(*v * lh_px)),
                        CalcOp::Percent(p) => resolved.push(ResolvedCalcOp::Percent(*p)),
                        CalcOp::Viewport(u, v) => {
                            resolved.push(ResolvedCalcOp::Px(resolve_viewport(*u, *v, vp_w, vp_h)))
                        }
                        CalcOp::Container(u, v) => {
                            resolved.push(ResolvedCalcOp::Px(resolve_container(*u, *v, cq_w, cq_h)))
                        }
                        CalcOp::Token(_) => resolved.push(ResolvedCalcOp::Px(f32::NAN)),
                        CalcOp::Fallback => {
                            // Unbound token fallback is folded when resolving with TokenTable.
                            resolved.push(ResolvedCalcOp::Max);
                        }
                        CalcOp::Add => resolved.push(ResolvedCalcOp::Add),
                        CalcOp::Sub => resolved.push(ResolvedCalcOp::Sub),
                        CalcOp::Mul(k) => resolved.push(ResolvedCalcOp::Mul(*k)),
                        CalcOp::Div(k) => resolved.push(ResolvedCalcOp::Div(*k)),
                        CalcOp::Min => resolved.push(ResolvedCalcOp::Min),
                        CalcOp::Max => resolved.push(ResolvedCalcOp::Max),
                        CalcOp::Clamp => resolved.push(ResolvedCalcOp::Clamp),
                    }
                }
                ResolvedLength::Calc(SmallCopyCow::from_vec(resolved))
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

#[inline]
fn resolve_container(unit: ContainerUnit, val: f32, cq_w: f32, cq_h: f32) -> f32 {
    let pct = val * 0.01;
    match unit {
        ContainerUnit::Cqw | ContainerUnit::Cqi => cq_w * pct,
        ContainerUnit::Cqh | ContainerUnit::Cqb => cq_h * pct,
        ContainerUnit::Cqmin => cq_w.min(cq_h) * pct,
        ContainerUnit::Cqmax => cq_w.max(cq_h) * pct,
    }
}

/// Resolved RPN op for non-linear `min()` / `max()` / `clamp()` mixing `%` and `px`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResolvedCalcOp {
    Px(f32),
    Percent(f32),
    Add,
    Sub,
    Mul(f32),
    Div(f32),
    Min,
    Max,
    Clamp,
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
        if let Ok(v) = s.parse::<f32>() {
            if v == 0.0 {
                return Some(Self::Px(0.0));
            }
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

/// Evaluates a flat RPN [`ResolvedCalcOp`] tape on a fixed `[f32; 16]` stack.
///
/// Exhaustive match with zero wildcard arms (RFC-00 R7).
#[inline]
pub fn eval_resolved_rpn(ops: &[ResolvedCalcOp], basis_px: f32) -> f32 {
    let mut stack = [0.0_f32; 16];
    let mut sp = 0usize;
    for &op in ops {
        match op {
            ResolvedCalcOp::Px(v) => {
                if sp < 16 {
                    stack[sp] = v;
                    sp += 1;
                }
            }
            ResolvedCalcOp::Percent(p) => {
                if sp < 16 {
                    stack[sp] = basis_px * (p * 0.01);
                    sp += 1;
                }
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
                if sp >= 1 && k.abs() > 1e-12 {
                    stack[sp - 1] /= k;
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
                    stack[sp - 1] = val.max(lo).min(hi);
                }
            }
        }
    }
    if sp > 0 && stack[sp - 1].is_finite() {
        stack[sp - 1]
    } else {
        0.0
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
