//! Parse error diagnostics, Levenshtein typo suggestions, variant splitting, CSS `calc()`,
//! and shared spacing/sizing/numeric value parsers.

use super::is_known_variant_prefix;
use super::typography::decode_tailwind_arbitrary_str;
use super::visual::split_top_level_slash;
use std::fmt;

use crate::style::*;

/// Error returned when parsing a Tailwind utility class list fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub token: String,
    pub message: String,
}

impl ParseError {
    pub fn unknown(token: &str) -> Self {
        let message = match suggest_class_fix(token) {
            Some(hint) => format!("unknown Tailwind class '{token}' ({hint})"),
            None => format!("unknown Tailwind class '{token}'"),
        };
        Self {
            token: token.to_owned(),
            message,
        }
    }

    pub fn invalid(token: &str, reason: &str) -> Self {
        Self {
            token: token.to_owned(),
            message: format!("invalid Tailwind class '{token}': {reason}"),
        }
    }

    /// Formats a rich compile-time diagnostic message for `tw!(...)`, always naming the
    /// offending token and providing either a typo suggestion or a concise fix hint.
    pub fn diagnostic(&self) -> String {
        if self.message.contains("(did you mean ") || self.message.contains("(hint:") {
            format!("tw! error: {}", self.message)
        } else {
            format!(
                "tw! error: {} (hint: check Tailwind CSS v4 utility spelling or use arbitrary syntax like 'prop-[value]')",
                self.message
            )
        }
    }
}

pub(super) fn levenshtein_bounded(a: &str, b: &str, max_dist: usize) -> Option<usize> {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len().abs_diff(bb.len()) > max_dist {
        return None;
    }
    let m = bb.len();
    let mut prev: Vec<usize> = (0..=m).collect();
    let mut curr = vec![0usize; m + 1];
    for (i, &ac) in ab.iter().enumerate() {
        curr[0] = i + 1;
        let mut row_min = curr[0];
        for (j, &bc) in bb.iter().enumerate() {
            let cost = usize::from(ac != bc);
            let val = (prev[j + 1] + 1)
                .min(curr[j] + 1)
                .min(prev[j] + cost);
            curr[j + 1] = val;
            if val < row_min {
                row_min = val;
            }
        }
        if row_min > max_dist {
            return None;
        }
        core::mem::swap(&mut prev, &mut curr);
    }
    let d = prev[m];
    (d <= max_dist).then_some(d)
}

fn suggest_class_fix(raw_token: &str) -> Option<String> {
    if raw_token.len() > 256 {
        return None;
    }
    const VARIANTS: &[&str] = &[
        "sm", "md", "lg", "xl", "2xl", "max-sm", "max-md", "max-lg", "max-xl", "max-2xl",
        "@3xs", "@2xs", "@xs", "@sm", "@md", "@lg", "@xl", "@2xl", "@3xl", "@4xl", "@5xl",
        "@6xl", "@7xl", "@max-3xs", "@max-2xs", "@max-xs", "@max-sm", "@max-md", "@max-lg",
        "@max-xl", "@max-2xl", "dark", "hover", "active", "focus", "focus-visible",
        "disabled", "first", "last", "only", "odd", "even", "empty", "first-of-type",
        "last-of-type", "only-of-type", "group-hover", "group-focus", "group-active",
        "group-disabled", "group-checked", "peer-hover", "peer-focus", "peer-checked",
        "peer-invalid", "peer-disabled", "has-checked", "has-focus", "has-hover",
        "not-first", "not-last", "not-hover", "not-disabled", "in-focus", "in-hover",
    ];
    const COLOR_FAMILIES: &[&str] = &[
        "slate", "gray", "zinc", "neutral", "stone", "red", "orange", "amber", "yellow", "lime",
        "green", "emerald", "teal", "cyan", "sky", "blue", "indigo", "violet", "purple",
        "fuchsia", "pink", "rose",
    ];
    const COLOR_PREFIXES: &[&str] = &[
        "bg-", "text-", "border-t-", "border-r-", "border-b-", "border-l-", "border-x-",
        "border-y-", "border-s-", "border-e-", "border-", "divide-", "inset-ring-", "ring-",
        "outline-", "decoration-", "from-", "via-", "to-", "inset-shadow-", "text-shadow-",
        "drop-shadow-", "shadow-", "fill-", "stroke-", "accent-", "caret-",
        "scrollbar-thumb-", "scrollbar-track-",
    ];
    const COMMON_CLASSES: &[&str] = &[
        "@container", "@container-normal",
        "block", "inline", "inline-block", "flex", "inline-flex", "grid", "inline-grid", "hidden",
        "contents", "table", "relative", "absolute", "fixed", "sticky", "static",
        "flex-row", "flex-col", "flex-row-reverse", "flex-col-reverse", "flex-wrap", "flex-nowrap",
        "flex-1", "flex-auto", "flex-initial", "flex-none", "grow", "grow-0", "shrink", "shrink-0",
        "items-start", "items-center", "items-end", "items-stretch", "items-baseline",
        "justify-start", "justify-center", "justify-end", "justify-between", "justify-around",
        "justify-evenly", "justify-stretch", "place-items-center", "place-content-center",
        "self-auto", "self-start", "self-center", "self-end", "self-stretch",
        "overflow-hidden", "overflow-clip", "overflow-auto", "overflow-scroll", "overflow-visible",
        "w-full", "w-auto", "w-fit", "w-min", "w-max", "w-screen",
        "h-full", "h-auto", "h-fit", "h-min", "h-max", "h-screen",
        "rounded", "rounded-none", "rounded-xs", "rounded-sm", "rounded-md", "rounded-lg",
        "rounded-xl", "rounded-2xl", "rounded-3xl", "rounded-full",
        "border", "border-solid", "border-dashed", "border-dotted", "border-double", "border-none",
        "outline", "outline-none", "outline-hidden", "outline-solid", "outline-dashed",
        "shadow-2xs", "shadow-xs", "shadow-sm", "shadow-md", "shadow-lg", "shadow-xl",
        "shadow-2xl", "shadow-none",
        "opacity-0", "opacity-25", "opacity-50", "opacity-75", "opacity-100",
        "font-thin", "font-light", "font-normal", "font-medium", "font-semibold", "font-bold",
        "font-extrabold", "font-black", "font-sans", "font-serif", "font-mono",
        "italic", "not-italic", "underline", "overline", "line-through", "no-underline",
        "uppercase", "lowercase", "capitalize", "normal-case", "truncate", "whitespace-nowrap",
        "text-left", "text-center", "text-right", "text-justify", "text-xs", "text-sm",
        "text-base", "text-lg", "text-xl", "text-2xl", "text-3xl",
        "leading-none", "leading-tight", "leading-snug", "leading-normal", "leading-relaxed",
        "leading-loose", "tracking-tighter", "tracking-tight", "tracking-normal", "tracking-wide",
        "tracking-wider", "tracking-widest",
        "cursor-pointer", "cursor-default", "cursor-not-allowed", "cursor-text", "cursor-grab",
        "pointer-events-none", "pointer-events-auto", "select-none", "select-text", "select-all",
        "sr-only", "not-sr-only", "visible", "invisible", "collapse", "isolate",
        "transition", "transition-all", "transition-colors", "transition-opacity",
        "transition-transform", "transition-none", "animate-spin", "animate-ping",
        "animate-pulse", "animate-bounce", "animate-none",
        "backdrop-blur-sm", "backdrop-blur-md", "backdrop-blur-lg", "backdrop-blur-xl",
    ];

    // 1. Check variant prefix typo (e.g. `hovr:p-4`, `drak:bg-zinc-900`, `focus-visble:outline-2`).
    let mut prefix_acc = String::new();
    let mut rest = raw_token;
    let mut steps: u16 = 0;
    while let Some((p, next)) = split_variant_colon(rest) {
        if steps >= super::cursor::MAX_VARIANT_STEPS {
            return None;
        }
        steps += 1;
        if !is_known_variant_prefix(p) {
            let mut best: Option<(&str, usize)> = None;
            for &v in VARIANTS {
                if let Some(d) = levenshtein_bounded(p, v, 2) {
                    if best.is_none_or(|(_, bd)| d < bd) {
                        best = Some((v, d));
                    }
                }
            }
            if let Some((v, _)) = best {
                return Some(format!("did you mean '{prefix_acc}{v}:{next}'?"));
            }
            return None;
        }
        prefix_acc.push_str(p);
        prefix_acc.push(':');
        rest = next;
    }

    let (imp_prefix, core, imp_suffix) = if let Some(s) = rest.strip_suffix('!') {
        ("", s, "!")
    } else if let Some(s) = rest.strip_prefix('!') {
        ("!", s, "")
    } else {
        ("", rest, "")
    };

    // 2. Common Tailwind v3 -> v4 migration hints.
    if core.starts_with("bg-opacity-") {
        return Some(String::from(
            "hint: Tailwind v4 uses color opacity modifiers like 'bg-<color>/50'",
        ));
    }
    if core.starts_with("text-opacity-") {
        return Some(String::from(
            "hint: Tailwind v4 uses color opacity modifiers like 'text-<color>/50'",
        ));
    }
    if core.starts_with("border-opacity-") {
        return Some(String::from(
            "hint: Tailwind v4 uses color opacity modifiers like 'border-<color>/50'",
        ));
    }
    if core.starts_with("ring-opacity-") {
        return Some(String::from(
            "hint: Tailwind v4 uses color opacity modifiers like 'ring-<color>/50'",
        ));
    }
    if core == "flex-grow" || core == "flex-grow-1" {
        return Some(format!("did you mean '{prefix_acc}{imp_prefix}grow{imp_suffix}'?"));
    }
    if core == "flex-grow-0" {
        return Some(format!("did you mean '{prefix_acc}{imp_prefix}grow-0{imp_suffix}'?"));
    }
    if core == "flex-shrink" || core == "flex-shrink-1" {
        return Some(format!("did you mean '{prefix_acc}{imp_prefix}shrink{imp_suffix}'?"));
    }
    if core == "flex-shrink-0" {
        return Some(format!("did you mean '{prefix_acc}{imp_prefix}shrink-0{imp_suffix}'?"));
    }
    if core == "overflow-ellipsis" {
        return Some(format!("did you mean '{prefix_acc}{imp_prefix}text-ellipsis{imp_suffix}'?"));
    }

    // 3. Color family / shade typo on color utilities (e.g. `bg-blu-500` -> `bg-blue-500`).
    for &cp in COLOR_PREFIXES {
        if let Some(col_rest) = core.strip_prefix(cp) {
            let (base_col, alpha_part) = match split_top_level_slash(col_rest) {
                Some((l, r)) => (l, Some(r)),
                None => (col_rest, None),
            };
            if let Some((fam, shade)) = base_col.rsplit_once('-') {
                let valid_shades = [
                    "50", "100", "200", "300", "400", "500", "600", "700", "800", "900", "950",
                ];
                if COLOR_FAMILIES.contains(&fam) && !valid_shades.contains(&shade) {
                    return Some(String::from(
                        "hint: valid Tailwind color shades are 50, 100..900, 950",
                    ));
                }
                if valid_shades.contains(&shade) {
                    let max_d = if fam.len() <= 3 { 1 } else { 2 };
                    let mut best: Option<(&str, usize)> = None;
                    for &cf in COLOR_FAMILIES {
                        if let Some(d) = levenshtein_bounded(fam, cf, max_d) {
                            if best.is_none_or(|(_, bd)| d < bd) {
                                best = Some((cf, d));
                            }
                        }
                    }
                    if let Some((cf, _)) = best {
                        let alpha_s = alpha_part.map_or(String::new(), |a| format!("/{a}"));
                        return Some(format!(
                            "did you mean '{prefix_acc}{imp_prefix}{cp}{cf}-{shade}{alpha_s}{imp_suffix}'?"
                        ));
                    }
                }
            }
            break;
        }
    }

    // 4. Common utility class typos (Levenshtein distance <= 2).
    let max_d = if core.len() <= 4 { 1 } else { 2 };
    let mut best: Option<(&str, usize)> = None;
    for &cand in COMMON_CLASSES {
        if let Some(d) = levenshtein_bounded(core, cand, max_d) {
            if best.is_none_or(|(_, bd)| d < bd) {
                best = Some((cand, d));
            }
        }
    }
    best.map(|(cand, _)| format!("did you mean '{prefix_acc}{imp_prefix}{cand}{imp_suffix}'?"))
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ParseError {}

pub(super) fn split_variant_colon(s: &str) -> Option<(&str, &str)> {
    let mut depth: u32 = 0;
    for (idx, b) in s.bytes().enumerate() {
        match b {
            b'[' | b'(' => depth = depth.saturating_add(1),
            b']' | b')' => depth = depth.saturating_sub(1),
            b':' if depth == 0 => return Some((&s[..idx], &s[idx + 1..])),
            _ => {}
        }
    }
    None
}



/// Parses a signed positioning offset (`0`, `1.5`, `4`, `1/2`, `2/3`, `full`, `auto`, `[10px]`, `[-6px]`) with optional negation.
pub(super) fn gcd_u16(mut a: u16, mut b: u16) -> u16 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a.max(1)
}

pub(super) fn percent_to_offset(pct: f32) -> Option<IssOffset> {
    if !pct.is_finite() {
        return None;
    }
    // Store percentage as a reduced Fraction (up to 0.1% precision, exact for integers like 50% -> 1/2).
    let scaled = (pct * 10.0).round();
    if scaled < i16::MIN as f32 || scaled > i16::MAX as f32 {
        return None;
    }
    let num = scaled as i16;
    let g = gcd_u16(num.unsigned_abs(), 1000);
    Some(IssOffset::Fraction(num / (g as i16), 1000 / g))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CalcUnit {
    Px,
    Percent,
    Deg,
}

#[derive(Clone, Copy)]
pub(super) struct CalcVal {
    v: f32,
    has_unit: bool,
}

pub(super) fn eval_css_calc(raw: &str, unit: CalcUnit) -> Option<f32> {
    let decoded = decode_tailwind_arbitrary_str(raw);
    let trimmed = decoded.trim();
    let inner = trimmed.strip_prefix("calc(")?.strip_suffix(')')?.trim();
    if inner.is_empty() {
        return None;
    }
    let mut cur = super::cursor::ParseCursor::new(inner);
    let res = parse_calc_add_sub(&mut cur, unit)?;
    cur.skip_ws();
    if !cur.is_eof() || !res.v.is_finite() || (!res.has_unit && res.v != 0.0) {
        return None;
    }
    Some(res.v)
}

fn parse_calc_add_sub(cur: &mut super::cursor::ParseCursor<'_>, unit: CalcUnit) -> Option<CalcVal> {
    cur.with_depth(|cur| {
        let mut lhs = parse_calc_mul_div(cur, unit)?;
        loop {
            cur.skip_ws();
            let Some(op) = cur.peek() else {
                break;
            };
            if op != b'+' && op != b'-' {
                break;
            }
            cur.bump()?;
            let rhs = parse_calc_mul_div(cur, unit)?;
            lhs.v = if op == b'+' { lhs.v + rhs.v } else { lhs.v - rhs.v };
            lhs.has_unit = lhs.has_unit || rhs.has_unit;
        }
        Some(lhs)
    })
}

fn parse_calc_mul_div(cur: &mut super::cursor::ParseCursor<'_>, unit: CalcUnit) -> Option<CalcVal> {
    cur.with_depth(|cur| {
        let mut lhs = parse_calc_unary(cur, unit)?;
        loop {
            cur.skip_ws();
            let Some(op) = cur.peek() else {
                break;
            };
            if op != b'*' && op != b'/' {
                break;
            }
            cur.bump()?;
            let rhs = parse_calc_unary(cur, unit)?;
            if op == b'*' {
                lhs.v *= rhs.v;
                lhs.has_unit = lhs.has_unit || rhs.has_unit;
            } else {
                if rhs.v.abs() < 1e-12 {
                    return None;
                }
                lhs.v /= rhs.v;
            }
        }
        Some(lhs)
    })
}

fn parse_calc_unary(cur: &mut super::cursor::ParseCursor<'_>, unit: CalcUnit) -> Option<CalcVal> {
    cur.with_depth(|cur| {
        cur.skip_ws();
        let next = cur.peek()?;
        if next == b'+' {
            cur.bump()?;
            return parse_calc_unary(cur, unit);
        }
        if next == b'-' {
            cur.bump()?;
            let mut inner = parse_calc_unary(cur, unit)?;
            inner.v = -inner.v;
            return Some(inner);
        }
        if next == b'(' {
            cur.bump()?;
            let inner = parse_calc_add_sub(cur, unit)?;
            cur.skip_ws();
            if !cur.eat(b')') {
                return None;
            }
            return Some(inner);
        }
        let mut has_digit = false;
        let num_str = cur.take_while(|b| {
            if b.is_ascii_digit() {
                has_digit = true;
                true
            } else {
                b == b'.'
            }
        })?;
        if !has_digit {
            return None;
        }
        let n: f32 = num_str.parse().ok()?;
        if !n.is_finite() {
            return None;
        }
        let suffix = cur.take_while(|b| b.is_ascii_alphabetic() || b == b'%')?;
        match (unit, suffix) {
            (_, "") => Some(CalcVal { v: n, has_unit: false }),
            (CalcUnit::Px, "px") => Some(CalcVal { v: n, has_unit: true }),
            (CalcUnit::Px, "rem" | "em") => Some(CalcVal { v: n * 16.0, has_unit: true }),
            (CalcUnit::Percent, "%") => Some(CalcVal { v: n, has_unit: true }),
            (CalcUnit::Deg, "deg") => Some(CalcVal { v: n, has_unit: true }),
            (CalcUnit::Deg, "turn") => Some(CalcVal { v: n * 360.0, has_unit: true }),
            (CalcUnit::Deg, "grad") => Some(CalcVal { v: n * 0.9, has_unit: true }),
            (CalcUnit::Deg, "rad") => Some(CalcVal { v: n.to_degrees(), has_unit: true }),
            _ => None,
        }
    })
}

#[derive(Clone, Copy)]
struct LinearCalcVal {
    pct: f32,
    px: f32,
    scalar: f32,
    is_dim: bool,
}

/// Evaluates a linear mixed-unit CSS `calc(...)` expression combining `%` and `px`/`rem`/`em`
/// (e.g. `calc(100% - 2rem)`, `calc(50% + 12px)`, `calc((100% - 32px) / 2)`).
pub(super) fn eval_css_calc_linear(raw: &str) -> Option<IssLength> {
    let decoded = decode_tailwind_arbitrary_str(raw);
    let trimmed = decoded.trim();
    let inner = trimmed.strip_prefix("calc(")?.strip_suffix(')')?.trim();
    if inner.is_empty() {
        return None;
    }
    let mut cur = super::cursor::ParseCursor::new(inner);
    let res = parse_lin_add_sub(&mut cur)?;
    cur.skip_ws();
    if !cur.is_eof() {
        return None;
    }
    if res.is_dim {
        IssLength::calc_linear(res.pct, res.px)
    } else if res.scalar == 0.0 {
        Some(IssLength::Px(0.0))
    } else {
        None
    }
}

fn parse_lin_add_sub(cur: &mut super::cursor::ParseCursor<'_>) -> Option<LinearCalcVal> {
    cur.with_depth(|cur| {
        let mut lhs = parse_lin_mul_div(cur)?;
        loop {
            cur.skip_ws();
            let Some(op) = cur.peek() else {
                break;
            };
            if op != b'+' && op != b'-' {
                break;
            }
            cur.bump()?;
            let rhs = parse_lin_mul_div(cur)?;
            let sign = if op == b'+' { 1.0 } else { -1.0 };
            match (lhs.is_dim, rhs.is_dim) {
                (true, true) => {
                    lhs.pct += sign * rhs.pct;
                    lhs.px += sign * rhs.px;
                }
                (true, false) if rhs.scalar == 0.0 => {}
                (false, true) if lhs.scalar == 0.0 => {
                    lhs = LinearCalcVal {
                        pct: sign * rhs.pct,
                        px: sign * rhs.px,
                        scalar: 0.0,
                        is_dim: true,
                    };
                }
                (false, false) => {
                    lhs.scalar += sign * rhs.scalar;
                }
                _ => return None,
            }
        }
        Some(lhs)
    })
}

fn parse_lin_mul_div(cur: &mut super::cursor::ParseCursor<'_>) -> Option<LinearCalcVal> {
    cur.with_depth(|cur| {
        let mut lhs = parse_lin_unary(cur)?;
        loop {
            cur.skip_ws();
            let Some(op) = cur.peek() else {
                break;
            };
            if op != b'*' && op != b'/' {
                break;
            }
            cur.bump()?;
            let rhs = parse_lin_unary(cur)?;
            if op == b'*' {
                match (lhs.is_dim, rhs.is_dim) {
                    (true, false) => {
                        lhs.pct *= rhs.scalar;
                        lhs.px *= rhs.scalar;
                    }
                    (false, true) => {
                        lhs = LinearCalcVal {
                            pct: lhs.scalar * rhs.pct,
                            px: lhs.scalar * rhs.px,
                            scalar: 0.0,
                            is_dim: true,
                        };
                    }
                    (false, false) => {
                        lhs.scalar *= rhs.scalar;
                    }
                    (true, true) => return None,
                }
            } else {
                if rhs.is_dim || rhs.scalar.abs() < 1e-12 {
                    return None;
                }
                if lhs.is_dim {
                    lhs.pct /= rhs.scalar;
                    lhs.px /= rhs.scalar;
                } else {
                    lhs.scalar /= rhs.scalar;
                }
            }
        }
        Some(lhs)
    })
}

fn parse_lin_unary(cur: &mut super::cursor::ParseCursor<'_>) -> Option<LinearCalcVal> {
    cur.with_depth(|cur| {
        cur.skip_ws();
        let next = cur.peek()?;
        if next == b'+' {
            cur.bump()?;
            return parse_lin_unary(cur);
        }
        if next == b'-' {
            cur.bump()?;
            let mut inner = parse_lin_unary(cur)?;
            inner.pct = -inner.pct;
            inner.px = -inner.px;
            inner.scalar = -inner.scalar;
            return Some(inner);
        }
        if next == b'(' {
            cur.bump()?;
            let inner = parse_lin_add_sub(cur)?;
            cur.skip_ws();
            if !cur.eat(b')') {
                return None;
            }
            return Some(inner);
        }
        let mut has_digit = false;
        let num_str = cur.take_while(|b| {
            if b.is_ascii_digit() {
                has_digit = true;
                true
            } else {
                b == b'.'
            }
        })?;
        if !has_digit {
            return None;
        }
        let n: f32 = num_str.parse().ok()?;
        if !n.is_finite() {
            return None;
        }
        let suffix = cur.take_while(|b| b.is_ascii_alphabetic() || b == b'%')?;
        match suffix {
            "" => Some(LinearCalcVal {
                pct: 0.0,
                px: 0.0,
                scalar: n,
                is_dim: false,
            }),
            "px" => Some(LinearCalcVal {
                pct: 0.0,
                px: n,
                scalar: 0.0,
                is_dim: true,
            }),
            "rem" | "em" => Some(LinearCalcVal {
                pct: 0.0,
                px: n * 16.0,
                scalar: 0.0,
                is_dim: true,
            }),
            "%" => Some(LinearCalcVal {
                pct: n,
                px: 0.0,
                scalar: 0.0,
                is_dim: true,
            }),
            _ => None,
        }
    })
}

/// Parses a signed positioning offset (`0`, `1.5`, `4`, `1/2`, `2/3`, `full`, `auto`, `[10px]`, `[1rem]`, `[50%]`, `[calc(...)]`) with optional negation.
pub(super) fn parse_signed_offset(token: &str, negated: bool) -> Option<IssOffset> {
    if !negated && token == "auto" {
        return Some(IssOffset::Auto);
    }
    if token == "full" {
        return Some(IssOffset::Fraction(if negated { -1 } else { 1 }, 1));
    }
    if !token.starts_with('[') {
        if let Some((n_str, d_str)) = token.split_once('/') {
            let n: i16 = n_str.parse().ok()?;
            let d: u16 = d_str.parse().ok()?;
            if n > 0 && d > 0 {
                return Some(IssOffset::Fraction(super::cursor::sat_neg_i16(n, negated), d));
            }
            return None;
        }
    }
    if let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let s = inner.trim();
        if let Some(pct_str) = s.strip_suffix('%') {
            let p: f32 = pct_str.trim().parse().ok()?;
            return percent_to_offset(if negated { -p } else { p });
        }
        if let Some(p) = eval_css_calc(s, CalcUnit::Percent) {
            return percent_to_offset(if negated { -p } else { p });
        }
        if let Some(px) = parse_signed_css_px(s) {
            return Some(IssOffset::Px(if negated { -px } else { px }));
        }
        return None;
    }
    let px = parse_spacing_value(token)?;
    Some(IssOffset::Px(if negated { -px } else { px }))
}

pub(super) fn parse_z_index(token: &str, negated: bool) -> Option<ZIndex> {
    if !negated && token == "auto" {
        return Some(ZIndex::Auto);
    }
    if let Some(inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let v = inner.trim().parse::<i32>().ok()?;
        let signed = super::cursor::sat_neg_i32(v, negated);
        return Some(ZIndex::Value(
            signed.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
        ));
    }
    if !token.is_empty() && token.bytes().all(|b| b.is_ascii_digit()) {
        let base = token.parse::<i32>().ok()?;
        let signed = super::cursor::sat_neg_i32(base, negated);
        return Some(ZIndex::Value(
            signed.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
        ));
    }
    None
}

/// Strips an optional Tailwind v4 `length:` type-hint prefix inside an arbitrary bracket value.
#[inline]
fn strip_length_hint(inner: &str) -> &str {
    let s = inner.trim();
    s.strip_prefix("length:").map_or(s, str::trim)
}

/// Parses a Tailwind v4 spacing scale token (`px`, numeric multiplier `0`, `0.5`, `4`, `17`, ..., or arbitrary `[Npx]` / `[Nrem]` / `[calc(...)]`) into pixels (`1 = 4px`).
pub fn parse_spacing_value(token: &str) -> Option<f32> {
    if token == "px" {
        return Some(1.0);
    }
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(px);
    }
    if let Some(rem) = parse_arbitrary_rem(token) {
        let px = rem * 16.0;
        return px.is_finite().then_some(px);
    }
    if let Some(raw_inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let inner = strip_length_hint(raw_inner);
        if let Some(num_str) = inner.strip_suffix("em") {
            if !inner.ends_with("rem") {
                if let Ok(v) = num_str.parse::<f32>() {
                    let px = v * 16.0;
                    if px.is_finite() && px >= 0.0 {
                        return Some(px);
                    }
                }
            }
        }
        if let Some(px) = eval_css_calc(inner, CalcUnit::Px) {
            return (px.is_finite() && px >= 0.0).then_some(px);
        }
    }
    let units = parse_nonneg_decimal_token(token)?;
    let px = units * 4.0;
    px.is_finite().then_some(px)
}

pub(super) fn parse_signed_spacing_value(token: &str, negated: bool) -> Option<f32> {
    if let Some(px) = parse_signed_arbitrary_length_px(token) {
        return Some(if negated { -px } else { px });
    }
    let px = parse_spacing_value(token)?;
    Some(if negated { -px } else { px })
}

pub(super) fn parse_nonneg_decimal_token(token: &str) -> Option<f32> {
    if token.is_empty() {
        return None;
    }
    let mut dot_count = 0usize;
    let mut has_digit = false;
    for b in token.bytes() {
        if b.is_ascii_digit() {
            has_digit = true;
        } else if b == b'.' {
            dot_count += 1;
            if dot_count > 1 {
                return None;
            }
        } else {
            return None;
        }
    }
    if !has_digit {
        return None;
    }
    let v: f32 = token.parse().ok()?;
    (v.is_finite() && v >= 0.0).then_some(v)
}

pub(super) fn parse_arbitrary_rem(token: &str) -> Option<f32> {
    let raw_inner = token.strip_prefix('[')?.strip_suffix(']')?;
    let inner = strip_length_hint(raw_inner);
    let num_str = inner.strip_suffix("rem")?;
    let v: f32 = num_str.parse().ok()?;
    (v.is_finite() && v >= 0.0).then_some(v)
}

pub(super) fn parse_signed_arbitrary_length_px(token: &str) -> Option<f32> {
    let raw_inner = token.strip_prefix('[')?.strip_suffix(']')?;
    parse_signed_css_px(raw_inner)
}

pub(super) fn parse_signed_css_px(inner: &str) -> Option<f32> {
    let s = strip_length_hint(inner);
    if let Some(px) = eval_css_calc(s, CalcUnit::Px) {
        return Some(px);
    }
    if let Some(num_str) = s.strip_suffix("px") {
        let v: f32 = num_str.parse().ok()?;
        return v.is_finite().then_some(v);
    }
    if let Some(num_str) = s.strip_suffix("rem") {
        let v: f32 = num_str.parse().ok()?;
        let px = v * 16.0;
        return px.is_finite().then_some(px);
    }
    if let Some(num_str) = s.strip_suffix("em") {
        let v: f32 = num_str.parse().ok()?;
        let px = v * 16.0;
        return px.is_finite().then_some(px);
    }
    if s == "0" {
        return Some(0.0);
    }
    None
}

pub(super) fn parse_size_length(token: &str, allow_none: bool) -> Option<IssLength> {
    match token {
        "full" => return Some(IssLength::Full),
        "auto" => return Some(IssLength::Auto),
        "none" if allow_none => return Some(IssLength::Auto),
        "min" => return Some(IssLength::MinContent),
        "max" => return Some(IssLength::MaxContent),
        "fit" => return Some(IssLength::FitContent),
        "screen" => return Some(IssLength::Screen),
        "svw" => return Some(IssLength::Svw),
        "lvw" => return Some(IssLength::Lvw),
        "dvw" => return Some(IssLength::Dvw),
        "svh" => return Some(IssLength::Svh),
        "lvh" => return Some(IssLength::Lvh),
        "dvh" => return Some(IssLength::Dvh),
        "3xs" => return Some(IssLength::Px(256.0)),
        "2xs" => return Some(IssLength::Px(288.0)),
        "xs" => return Some(IssLength::Px(320.0)),
        "sm" => return Some(IssLength::Px(384.0)),
        "md" => return Some(IssLength::Px(448.0)),
        "lg" => return Some(IssLength::Px(512.0)),
        "xl" => return Some(IssLength::Px(576.0)),
        "2xl" => return Some(IssLength::Px(672.0)),
        "3xl" => return Some(IssLength::Px(768.0)),
        "4xl" => return Some(IssLength::Px(896.0)),
        "5xl" => return Some(IssLength::Px(1024.0)),
        "6xl" => return Some(IssLength::Px(1152.0)),
        "7xl" => return Some(IssLength::Px(1280.0)),
        "prose" => return Some(IssLength::Ch(65.0)),
        _ => {}
    }

    if !token.starts_with('[') {
        if let Some((n_str, d_str)) = token.split_once('/') {
            let n: u16 = n_str.parse().ok()?;
            let d: u16 = d_str.parse().ok()?;
            if n > 0 && d > 0 {
                return Some(IssLength::Fraction(n, d));
            }
            return None;
        }
    }

    if let Some(raw_inner) = token.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let inner = strip_length_hint(raw_inner);
        if let Some(calc_len) = eval_css_calc_linear(inner) {
            return Some(calc_len);
        }
        if let Some(pct_str) = inner.strip_suffix('%') {
            let v: f32 = pct_str.parse().ok()?;
            return (v.is_finite() && v >= 0.0).then_some(IssLength::Percent(v));
        }
        if let Some(ch_str) = inner.strip_suffix("ch") {
            let v: f32 = ch_str.parse().ok()?;
            return (v.is_finite() && v >= 0.0).then_some(IssLength::Ch(v));
        }
        if inner == "100vw" || inner == "100vh" {
            return Some(IssLength::Screen);
        }
        if inner == "100svw" { return Some(IssLength::Svw); }
        if inner == "100lvw" { return Some(IssLength::Lvw); }
        if inner == "100dvw" { return Some(IssLength::Dvw); }
        if inner == "100svh" { return Some(IssLength::Svh); }
        if inner == "100lvh" { return Some(IssLength::Lvh); }
        if inner == "100dvh" { return Some(IssLength::Dvh); }
        if inner == "min-content" { return Some(IssLength::MinContent); }
        if inner == "max-content" { return Some(IssLength::MaxContent); }
        if inner == "fit-content" { return Some(IssLength::FitContent); }
    }

    parse_spacing_value(token).map(IssLength::Px)
}

pub(super) fn parse_arbitrary_px(token: &str) -> Option<f32> {
    let raw_inner = token.strip_prefix('[')?.strip_suffix(']')?;
    let inner = strip_length_hint(raw_inner);
    let num_str = inner.strip_suffix("px")?;
    let v: f32 = num_str.parse().ok()?;
    if v.is_finite() && v >= 0.0 {
        Some(v)
    } else {
        None
    }
}

pub(super) fn parse_arbitrary_number(token: &str) -> Option<f32> {
    let inner = token.strip_prefix('[')?.strip_suffix(']')?;
    let v: f32 = inner.parse().ok()?;
    if v.is_finite() && v > 0.0 {
        Some(v)
    } else {
        None
    }
}

pub(super) fn parse_border_width(token: &str) -> Option<f32> {
    if let Some(px) = parse_arbitrary_px(token) {
        return Some(px);
    }
    if let Some(rem) = parse_arbitrary_rem(token) {
        let px = rem * 16.0;
        return px.is_finite().then_some(px);
    }
    if !token.is_empty() && token.bytes().all(|b| b.is_ascii_digit()) {
        let n: u16 = token.parse().ok()?;
        return Some(f32::from(n));
    }
    None
}

pub(super) fn parse_outline_offset(token: &str, negated: bool) -> Option<f32> {
    if let Some(px) = parse_signed_arbitrary_length_px(token) {
        return Some(if negated { -px } else { px });
    }
    if !token.is_empty() && token.bytes().all(|b| b.is_ascii_digit()) {
        let n: u16 = token.parse().ok()?;
        let base = f32::from(n);
        return Some(if negated { -base } else { base });
    }
    None
}
