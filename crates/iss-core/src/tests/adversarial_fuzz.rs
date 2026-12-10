//! Deterministic adversarial fuzz and property test suite for `iss-core`.
//!
//! Zero external dependencies: uses a seeded xorshift64 PRNG plus a curated corpus of
//! pathological inputs (deep `calc(...)`, long unary chains, integer min/max edge cases,
//! NaN/inf/-0 floats, unbalanced brackets, NUL bytes, multi-byte UTF-8, huge variant chains)
//! fed through `parse_classes`, `evaluate`, `CompiledStyle::EMPTY`, and `to_inline_css()`.

use std::time::Instant;

use crate::{
    evaluate, parse_classes, EvalCtx, IssDirection, SelectorEvalContext, TwStyle, VariantKey,
};

struct XorShift64(u64);

impl XorShift64 {
    const fn new(seed: u64) -> Self {
        Self(seed)
    }

    #[inline]
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    #[inline]
    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        let idx = (self.next_u64() as usize) % items.len();
        &items[idx]
    }
}

fn assert_resolved_finite(input: &str, resolved: &crate::ResolvedStyle) {
    let r = resolved.as_style_ref();
    for v in resolved.resolved_padding() {
        assert!(v.is_finite(), "non-finite padding {v} for input: {input:?}");
    }
    for v in resolved.resolved_margin() {
        assert!(v.is_finite(), "non-finite margin {v} for input: {input:?}");
    }
    for v in resolved.resolved_border_widths() {
        assert!(v.is_finite(), "non-finite border width {v} for input: {input:?}");
    }
    for v in resolved.authored_border_radius().resolve(120.0, 80.0).to_array() {
        assert!(v.is_finite(), "non-finite border radius {v} for input: {input:?}");
    }
    for v in resolved.authored_border_radius().resolve_px_only().to_array() {
        assert!(v.is_finite(), "non-finite px border radius {v} for input: {input:?}");
    }
    let opt_f32s: [(&str, Option<f32>); 24] = [
        ("gap_x", r.gap_x()),
        ("gap_y", r.gap_y()),
        ("space_x", r.space_x()),
        ("space_y", r.space_y()),
        ("flex_grow", r.flex_grow()),
        ("flex_shrink", r.flex_shrink()),
        ("font_size", resolved.hot.font_size.get()),
        ("line_height", resolved.hot.line_height.get()),
        ("opacity", resolved.hot.opacity.get()),
        ("filter_blur", r.filter_blur()),
        ("filter_brightness", r.filter_brightness()),
        ("filter_contrast", r.filter_contrast()),
        ("filter_hue_rotate", r.filter_hue_rotate()),
        ("filter_saturate", r.filter_saturate()),
        ("backdrop_blur", r.backdrop_blur()),
        ("backdrop_brightness", r.backdrop_brightness()),
        ("backdrop_contrast", r.backdrop_contrast()),
        ("backdrop_hue_rotate", r.backdrop_hue_rotate()),
        ("backdrop_saturate", r.backdrop_saturate()),
        ("rotate", r.rotate()),
        ("scale_x", r.scale_x()),
        ("scale_y", r.scale_y()),
        ("skew_x", r.skew_x()),
        ("zoom", r.zoom()),
    ];
    for (name, val) in opt_f32s {
        if let Some(v) = val {
            assert!(v.is_finite(), "non-finite {name}={v} for input: {input:?}");
        }
    }
}

fn exercise_style(input: &str, eval_ctxs: &[EvalCtx<'_>]) {
    if let Ok(style) = parse_classes(input) {
        let sref = style.as_style_ref();
        for ctx in eval_ctxs {
            let resolved = evaluate(&sref, ctx);
            assert_resolved_finite(input, &resolved);
        }
        let _ = style.to_inline_css();
    }
}

#[test]
fn adversarial_parser_and_evaluator_fuzz_suite() {
    let start = Instant::now();

    let sel_ctx = SelectorEvalContext::new();
    let eval_ctxs = [
        EvalCtx::default(),
        EvalCtx {
            direction: Some(IssDirection::Rtl),
            active_states: Some(VariantKey::HOVER.union(VariantKey::DARK)),
            selector_ctx: Some(&sel_ctx),
            ..EvalCtx::default()
        },
    ];

    // Also verify `TwStyle::EMPTY` (`CompiledStyle::EMPTY`) evaluates cleanly under all contexts.
    for ctx in &eval_ctxs {
        let r = evaluate(&TwStyle::EMPTY.as_style_ref(), ctx);
        assert!(r.authored_border_radius().is_zero());
    }

    // 1. Curated nasty corpus targeting every historical and structural edge case.
    let mut curated: Vec<String> = vec![
        String::new(),
        String::from("   \t\n\r  "),
        String::from("!"),
        String::from("!!"),
        String::from(":::"),
        String::from("[]"),
        String::from("[[]]"),
        String::from("w-[[[[[["),
        String::from("w-]]]]]]"),
        String::from("bg-[rgb(1,2"),
        String::from("filter-[()]"),
        String::from("filter-[blur(]"),
        String::from("filter-[)]"),
        String::from("w-[calc()]"),
        String::from("w-[calc(1px+)]"),
        String::from("w-[calc(100%/0)]"),
        String::from("w-[calc(100%/0.0000000000001)]"),
        String::from("w-[calc(100%*100%)]"),
        String::from("w-[\0]"),
        String::from("bg-[\0red\0]"),
        String::from("content-['\0hello\0']"),
        String::from("bg-[\u{1F525}]"),
        String::from("content-['\u{65E5}\u{672C}\u{8A9E}']"),
        String::from("w-[calc(1px+\u{1F680})]"),
        String::from("nth-[-32768n-32768]:bg-red-500"),
        String::from("nth-[-1n-32768]:bg-red-500"),
        String::from("nth-[0n+0]:bg-red-500"),
    ];

    // Deeply nested calc parentheses and long +- unary chains.
    for depth in [17usize, 64, 300, 1000] {
        curated.push(format!("w-[calc({}1px{})]", "(".repeat(depth), ")".repeat(depth)));
        curated.push(format!("p-[calc({}1px{})]", "(".repeat(depth), ")".repeat(depth)));
        curated.push(format!("w-[calc({}1px)]", "+".repeat(depth)));
        curated.push(format!("w-[calc({}1px)]", "-".repeat(depth)));
        curated.push(format!("p-[calc({}1px)]", "+-".repeat(depth / 2 + 1)));
        curated.push(format!("rotate-[calc({}45deg)]", "-+".repeat(depth / 2 + 1)));
        curated.push(format!("top-[calc({}50%)]", "+".repeat(depth)));
    }

    // Huge variant chains (must fail closed cleanly within ParseBudget).
    curated.push(format!("{}bg-red-500", "hover:".repeat(200)));
    curated.push(format!("{}p-4", "dark:focus:hover:".repeat(120)));
    curated.push(format!("{}text-white", "a:".repeat(500)));

    // Extreme numbers in every arbitrary utility slot.
    let extreme_vals = [
        "-2147483648",
        "2147483647",
        "-9223372036854775808",
        "9223372036854775807",
        "-32768",
        "32767",
        "4294967295",
        "NaN",
        "nan",
        "inf",
        "-inf",
        "infinity",
        "-0",
        "0",
        "1e39",
        "-1e39",
        "-50%",
        "50%",
        "-99999999%",
        "99999999px",
        "-99999999px",
    ];
    let arb_prefixes = [
        "z",
        "-z",
        "order",
        "-order",
        "col-start",
        "-col-start",
        "col-end",
        "-col-end",
        "row-start",
        "-row-start",
        "row-end",
        "-row-end",
        "w",
        "h",
        "rounded",
        "rounded-tl",
        "text",
        "rotate",
        "-rotate",
        "scale",
        "-scale",
        "opacity",
        "grid-cols",
        "bg",
        "top",
        "-top",
        "p",
        "m",
        "-m",
    ];
    for prefix in arb_prefixes {
        for val in extreme_vals {
            curated.push(format!("{prefix}-[{val}]"));
        }
    }

    for sample in &curated {
        exercise_style(sample, &eval_ctxs);
    }

    // Verify specific saturating integer boundaries explicitly.
    assert_eq!(
        parse_classes("-z-[-2147483648]").unwrap().as_style_ref().z_index(),
        Some(crate::ZIndex::Value(i16::MAX))
    );
    assert_eq!(
        parse_classes("-order-[-2147483648]").unwrap().as_style_ref().order(),
        Some(i16::MAX as i32)
    );
    assert_eq!(
        parse_classes("-col-start-[-32768]").unwrap().as_style_ref().grid_col_start(),
        Some(crate::GridLine::Line(i16::MAX))
    );
    // Huge variant chains must fail closed cleanly.
    assert!(parse_classes(&format!("{}bg-red-500", "hover:".repeat(64))).is_err());

    // 2. Deterministic xorshift64 fuzzing: 3,000 generated adversarial inputs.
    let mut rng = XorShift64::new(0x1550_F022_C0DE_0323);
    let variants = [
        "",
        "hover:",
        "dark:",
        "focus:",
        "md:",
        "rtl:",
        "before:",
        "group-hover:",
        "nth-[2n+1]:",
        "not-hover:",
        "bad-var:",
        "*:",
    ];
    let stems = [
        "w",
        "h",
        "p",
        "-m",
        "z",
        "-z",
        "order",
        "-order",
        "rounded",
        "rounded-tl",
        "text",
        "bg",
        "border",
        "rotate",
        "-rotate",
        "scale",
        "opacity",
        "grid-cols",
        "col-start",
        "-col-start",
        "top",
        "-top",
        "filter",
        "backdrop-blur",
        "shadow",
    ];
    let payloads = [
        "0",
        "4",
        "full",
        "auto",
        "1/2",
        "-2147483648",
        "-32768",
        "[50%]",
        "[-50%]",
        "[NaN]",
        "[inf]",
        "[-0px]",
        "[calc(100%-2rem)]",
        "[calc((((10px))))]",
        "[calc(++++1px)]",
        "[calc(10px/0)]",
        "[#ff00aa/50]",
        "[rgb(1,2,3)]",
        "[url(a:b)]",
        "[(((",
        "[]",
        "[\0]",
        "[\u{00E9}\u{1F600}]",
        "(--my-var)",
    ];
    let noise_chars: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789-_:[]()/.,+%*!@# \t\0";

    for i in 0..3_000usize {
        let candidate = if i % 3 == 0 {
            // Structured adversarial utility combinations
            let mut s = String::with_capacity(96);
            let n_tokens = (rng.next_u64() % 4) as usize + 1;
            for t in 0..n_tokens {
                if t > 0 {
                    s.push(' ');
                }
                let n_vars = (rng.next_u64() % 5) as usize;
                for _ in 0..n_vars {
                    s.push_str(rng.pick(&variants));
                }
                if rng.next_u64().is_multiple_of(7) {
                    s.push('!');
                }
                s.push_str(rng.pick(&stems));
                s.push('-');
                s.push_str(rng.pick(&payloads));
                if rng.next_u64().is_multiple_of(7) {
                    s.push('!');
                }
            }
            s
        } else if i % 3 == 1 {
            // Random calc / bracketed punctuation soup
            let len = (rng.next_u64() % 48) as usize + 1;
            let mut expr = String::with_capacity(len + 16);
            expr.push_str(rng.pick(&stems));
            expr.push_str("-[calc(");
            let ops = b"()+-*/0123456789.pxrem% \0";
            for _ in 0..len {
                expr.push(*rng.pick(ops) as char);
            }
            if rng.next_u64().is_multiple_of(2) {
                expr.push_str(")]");
            }
            expr
        } else {
            // Raw ASCII + UTF-8 + NUL garbage
            let len = (rng.next_u64() % 64) as usize;
            let mut s = String::with_capacity(len + 8);
            for _ in 0..len {
                let r = rng.next_u64();
                if r.is_multiple_of(19) {
                    s.push('\u{2603}');
                } else {
                    s.push(*rng.pick(noise_chars) as char);
                }
            }
            s
        };
        exercise_style(&candidate, &eval_ctxs);
    }

    let elapsed = start.elapsed();
    assert!(
        elapsed.as_secs_f64() < 2.0,
        "adversarial fuzz suite took too long: {elapsed:?}"
    );
}

#[test]
fn wave3b_regressions_non_ascii_hex_tiny_columns_and_rem_overflow() {
    let eval_ctxs = [EvalCtx::default()];

    // Non-ASCII hex color must fail cleanly without panicking on UTF-8 byte slicing.
    assert!(parse_classes("bg-[#\u{1F525}]").is_err());

    // Subnormal / tiny column width must never panic or produce non-finite output.
    exercise_style("columns-[1e-30px]", &eval_ctxs);

    // Overflowing `rem * 16.0` (1e38 * 16.0 -> inf) must be rejected cleanly.
    assert!(parse_classes("p-[1e38rem]").is_err());
}
