//! Bounded cursor, recursion depth, step fuel, and saturating integer helpers for `iss-core`.
//!
//! Prevents stack overflows on deeply nested `calc(...)` / unary chains, CPU blowups on
//! pathological variant chains, and debug-mode signed negation panics (`-i32::MIN`, `-i16::MIN`).

/// Maximum recursive descent nesting depth allowed in CSS expression parsers (`calc(...)`,
/// unary sign chains, and parenthesized sub-expressions).
pub(super) const MAX_PARSE_DEPTH: u8 = 16;

/// Maximum parser step fuel per token/expression to guarantee bounded O(1) worst-case runtime.
pub(super) const MAX_PARSE_FUEL: u16 = 256;

/// Maximum number of `variant:` prefixes scanned on a single class token.
pub(super) const MAX_VARIANT_STEPS: u16 = 32;

/// Bounded recursion-depth and step-fuel budget shared across recursive parsers.
#[derive(Debug, Clone, Copy)]
pub(super) struct ParseBudget {
    depth: u8,
    max_depth: u8,
    fuel: u16,
}

impl ParseBudget {
    #[inline]
    pub(super) const fn new() -> Self {
        Self {
            depth: 0,
            max_depth: MAX_PARSE_DEPTH,
            fuel: MAX_PARSE_FUEL,
        }
    }

    #[inline]
    pub(super) const fn with_fuel(fuel: u16) -> Self {
        Self {
            depth: 0,
            max_depth: MAX_PARSE_DEPTH,
            fuel,
        }
    }

    /// Consumes one unit of step fuel; returns `None` once the budget is exhausted.
    #[inline]
    pub(super) fn tick(&mut self) -> Option<()> {
        self.fuel = self.fuel.checked_sub(1)?;
        Some(())
    }

    /// Enters one level of recursion, checking both step fuel and `max_depth`.
    #[inline]
    pub(super) fn enter_depth(&mut self) -> Option<()> {
        self.tick()?;
        if self.depth >= self.max_depth {
            return None;
        }
        self.depth += 1;
        Some(())
    }

    /// Exits one level of recursion.
    #[inline]
    pub(super) fn exit_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }
}

/// Bounded byte cursor over UTF-8 source text with integrated recursion-depth and fuel limits.
#[derive(Debug, Clone, Copy)]
pub(super) struct ParseCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
    budget: ParseBudget,
}

impl<'a> ParseCursor<'a> {
    #[inline]
    pub(super) const fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
            budget: ParseBudget::new(),
        }
    }

    #[inline]
    pub(super) fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    #[inline]
    pub(super) fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    #[inline]
    pub(super) fn rest(&self) -> &'a str {
        core::str::from_utf8(&self.bytes[self.pos..]).unwrap_or("")
    }

    #[inline]
    pub(super) fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    /// Consumes and returns the next byte while deducting 1 step of fuel.
    #[inline]
    pub(super) fn bump(&mut self) -> Option<u8> {
        self.budget.tick()?;
        let b = *self.bytes.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }

    /// Consumes `expected` if it is at the cursor position (deducting 1 step of fuel).
    #[inline]
    pub(super) fn eat(&mut self, expected: u8) -> bool {
        if self.peek() == Some(expected) {
            self.bump().is_some()
        } else {
            false
        }
    }

    /// Runs `f` with recursion depth incremented by 1, automatically decrementing on return.
    /// Fails closed (`None`) if fuel or `MAX_PARSE_DEPTH` is exceeded.
    #[inline]
    pub(super) fn with_depth<T>(&mut self, f: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        self.budget.enter_depth()?;
        let out = f(self);
        self.budget.exit_depth();
        out
    }

    /// Consumes a contiguous span matching `pred`, bounded by the remaining step fuel.
    #[inline]
    pub(super) fn take_while(&mut self, mut pred: impl FnMut(u8) -> bool) -> Option<&'a str> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if !pred(b) {
                break;
            }
            self.bump()?;
        }
        core::str::from_utf8(self.bytes.get(start..self.pos)?).ok()
    }
}

/// Saturating conditional negation for `i32` (safe on `i32::MIN`).
#[inline]
pub(super) const fn sat_neg_i32(v: i32, negated: bool) -> i32 {
    if negated {
        v.saturating_neg()
    } else {
        v
    }
}

/// Saturating conditional negation for `i16` (safe on `i16::MIN`).
#[inline]
pub(super) const fn sat_neg_i16(v: i16, negated: bool) -> i16 {
    if negated {
        v.saturating_neg()
    } else {
        v
    }
}
