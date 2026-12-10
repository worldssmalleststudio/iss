//! Compile-time `tw!("...")` proc-macro for ISS.
//!
//! Parses and validates Tailwind CSS v4 utilities at compile time, pre-folds the entire
//! base cascade into a compact `.rodata` `CompiledStyle` static, and evaluates to an
//! 8-byte `Copy` `TwStyle` handle (or emits a compile error with typo/migration hints).

#![forbid(unsafe_code)]

mod emit;
mod emit_op;

use iss_core::{parse_classes, parse_classes_with_theme, IssTheme};
use proc_macro::{Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree};

/// Parses Tailwind CSS v4 utility classes at compile time and returns a `Copy` `TwStyle` handle.
///
/// The base cascade is pre-folded into a static `.rodata` `CompiledStyle` item. Any unknown class
/// or invalid modifier fails at compile time with a typo or v3-to-v4 migration hint.
#[proc_macro]
pub fn tw(input: TokenStream) -> TokenStream {
    let default_root: Vec<TokenTree> = "::iss"
        .parse::<TokenStream>()
        .expect("valid default crate root")
        .into_iter()
        .collect();
    expand_tw(&default_root, input)
}

/// Internal entrypoint invoked by `iss::tw!` with a hygienic `$crate` root prefix
/// (`$crate::__private_tw!($crate; $($tt)*)`) so renamed `iss` crate imports resolve cleanly.
#[doc(hidden)]
#[proc_macro]
pub fn __private_tw(input: TokenStream) -> TokenStream {
    let (root_tokens, rest) = match split_root_prefix(input) {
        Ok(pair) => pair,
        Err((msg, span)) => return compile_error_tokens(&msg, span),
    };
    expand_tw(&root_tokens, rest)
}

/// Internal entrypoint invoked by `iss::define_theme_tw!` / themed `tw!` calls:
/// `$crate::__private_tw_themed!($crate; "<@theme css>"; "<classes>")`.
#[doc(hidden)]
#[proc_macro]
pub fn __private_tw_themed(input: TokenStream) -> TokenStream {
    let (root_tokens, rest) = match split_root_prefix(input) {
        Ok(pair) => pair,
        Err((msg, span)) => return compile_error_tokens(&msg, span),
    };
    let (theme_tokens, class_tokens) = match split_root_prefix(rest) {
        Ok(pair) => pair,
        Err((msg, span)) => return compile_error_tokens(&msg, span),
    };
    let (theme_css, theme_span) = match extract_string_literal(
        theme_tokens.into_iter().collect(),
        Span::call_site(),
    ) {
        Ok(pair) => pair,
        Err((msg, span)) => return compile_error_tokens(&msg, span),
    };
    let (class_str, lit_span) = match extract_string_literal(class_tokens, theme_span) {
        Ok(pair) => pair,
        Err((msg, span)) => return compile_error_tokens(&msg, span),
    };
    let theme = IssTheme::from_css_vars(&theme_css);
    let style = match parse_classes_with_theme(&class_str, &theme) {
        Ok(s) => s,
        Err(err) => return compile_error_tokens(&err.diagnostic(), lit_span),
    };
    emit::emit_compiled_style_tokens(&style, &root_tokens)
}

fn expand_tw(root_tokens: &[TokenTree], input: TokenStream) -> TokenStream {
    let tokens: Vec<TokenTree> = input.into_iter().collect();
    // Optional inline `@theme` form: `tw!(theme = "@theme { ... }", "bg-frost-shell ...")`
    if tokens.len() >= 5 {
        if let (
            TokenTree::Ident(kw),
            TokenTree::Punct(eq),
            TokenTree::Literal(theme_lit),
            TokenTree::Punct(comma),
        ) = (&tokens[0], &tokens[1], &tokens[2], &tokens[3])
        {
            if kw.to_string() == "theme" && eq.as_char() == '=' && comma.as_char() == ',' {
                let theme_css = match parse_rust_string_literal(&theme_lit.to_string()) {
                    Ok(s) => s,
                    Err(msg) => return compile_error_tokens(&msg, theme_lit.span()),
                };
                let rest: TokenStream = tokens[4..].iter().cloned().collect();
                let (class_str, lit_span) = match extract_string_literal(rest, comma.span()) {
                    Ok(pair) => pair,
                    Err((msg, span)) => return compile_error_tokens(&msg, span),
                };
                let theme = IssTheme::from_css_vars(&theme_css);
                let style = match parse_classes_with_theme(&class_str, &theme) {
                    Ok(s) => s,
                    Err(err) => return compile_error_tokens(&err.diagnostic(), lit_span),
                };
                return emit::emit_compiled_style_tokens(&style, root_tokens);
            }
        }
    }

    let (class_str, lit_span) =
        match extract_string_literal(tokens.into_iter().collect(), Span::call_site()) {
            Ok(pair) => pair,
            Err((msg, span)) => return compile_error_tokens(&msg, span),
        };

    let style = match parse_classes(&class_str) {
        Ok(s) => s,
        Err(err) => return compile_error_tokens(&err.diagnostic(), lit_span),
    };

    emit::emit_compiled_style_tokens(&style, root_tokens)
}

fn split_root_prefix(input: TokenStream) -> Result<(Vec<TokenTree>, TokenStream), (String, Span)> {
    let mut root = Vec::new();
    let mut iter = input.into_iter();
    while let Some(tt) = iter.next() {
        if let TokenTree::Punct(ref p) = tt {
            if p.as_char() == ';' {
                if root.is_empty() {
                    return Err((
                        String::from("__private_tw! expects a crate root path before ';'"),
                        p.span(),
                    ));
                }
                let rest: TokenStream = iter.collect();
                return Ok((root, rest));
            }
        }
        root.push(tt);
    }
    Err((
        String::from("__private_tw! expects '<crate_root>; \"...\"'"),
        Span::call_site(),
    ))
}

fn compile_error_tokens(msg: &str, span: Span) -> TokenStream {
    let mut colon1 = Punct::new(':', Spacing::Joint);
    colon1.set_span(span);
    let mut colon2 = Punct::new(':', Spacing::Alone);
    colon2.set_span(span);
    let core_ident = Ident::new("core", span);
    let mut colon3 = Punct::new(':', Spacing::Joint);
    colon3.set_span(span);
    let mut colon4 = Punct::new(':', Spacing::Alone);
    colon4.set_span(span);
    let err_ident = Ident::new("compile_error", span);
    let mut bang = Punct::new('!', Spacing::Alone);
    bang.set_span(span);
    let mut lit = Literal::string(msg);
    lit.set_span(span);
    let mut group = Group::new(
        Delimiter::Parenthesis,
        TokenStream::from(TokenTree::Literal(lit)),
    );
    group.set_span(span);

    [
        TokenTree::Punct(colon1),
        TokenTree::Punct(colon2),
        TokenTree::Ident(core_ident),
        TokenTree::Punct(colon3),
        TokenTree::Punct(colon4),
        TokenTree::Ident(err_ident),
        TokenTree::Punct(bang),
        TokenTree::Group(group),
    ]
    .into_iter()
    .collect()
}

fn extract_string_literal(
    input: TokenStream,
    fallback_span: Span,
) -> Result<(String, Span), (String, Span)> {
    let mut iter = input.into_iter();
    let first = iter.next().ok_or_else(|| {
        (
            String::from("tw! expects a string literal argument"),
            fallback_span,
        )
    })?;

    if let Some(extra) = iter.next() {
        return Err((
            String::from("tw! expects a single string literal argument, found extra tokens"),
            extra.span(),
        ));
    }

    match first {
        TokenTree::Literal(lit) => {
            let span = lit.span();
            parse_rust_string_literal(&lit.to_string())
                .map(|s| (s, span))
                .map_err(|msg| (msg, span))
        }
        TokenTree::Group(group) if group.delimiter() == Delimiter::None => {
            extract_string_literal(group.stream(), group.span())
        }
        other => Err((
            String::from("tw! expects a string literal argument"),
            other.span(),
        )),
    }
}

fn parse_rust_string_literal(raw: &str) -> Result<String, String> {
    if let Some(rest) = raw.strip_prefix('r') {
        let hashes = rest.bytes().take_while(|&b| b == b'#').count();
        let after_hashes = &rest[hashes..];
        if !after_hashes.starts_with('"') {
            return Err(String::from("tw! expects a string literal"));
        }
        let suffix = format!("\"{}", "#".repeat(hashes));
        let inner = after_hashes
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix(&suffix))
            .ok_or_else(|| String::from("malformed raw string literal in tw!"))?;
        return Ok(inner.to_owned());
    }

    let inner = raw
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or_else(|| String::from("tw! expects a string literal"))?;

    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some('"') => out.push('"'),
            Some('\'') => out.push('\''),
            Some('0') => out.push('\0'),
            Some('x') => {
                let h1 = chars.next().ok_or_else(|| {
                    String::from("unterminated \\x escape sequence in tw!")
                })?;
                let h2 = chars.next().ok_or_else(|| {
                    String::from("unterminated \\x escape sequence in tw!")
                })?;
                let d1 = h1.to_digit(16).ok_or_else(|| {
                    format!("invalid hex digit '{h1}' in \\x escape sequence in tw!")
                })?;
                let d2 = h2.to_digit(16).ok_or_else(|| {
                    format!("invalid hex digit '{h2}' in \\x escape sequence in tw!")
                })?;
                let code = (d1 << 4) | d2;
                if code > 0x7F {
                    return Err(format!(
                        "out-of-range \\x{h1}{h2} escape sequence in tw! (must be <= 0x7F)"
                    ));
                }
                out.push(code as u8 as char);
            }
            Some('u') => {
                if chars.next() != Some('{') {
                    return Err(String::from("expected '{' after \\u escape in tw!"));
                }
                let mut code: u32 = 0;
                let mut digits: u32 = 0;
                let mut closed = false;
                for ch in chars.by_ref() {
                    if ch == '}' {
                        closed = true;
                        break;
                    }
                    if ch == '_' {
                        if digits == 0 {
                            return Err(String::from(
                                "invalid leading '_' in \\u{...} escape in tw!",
                            ));
                        }
                        continue;
                    }
                    let Some(d) = ch.to_digit(16) else {
                        return Err(format!(
                            "invalid hex digit '{ch}' in \\u{{...}} escape in tw!"
                        ));
                    };
                    digits += 1;
                    if digits > 6 {
                        return Err(String::from(
                            "too many hex digits in \\u{...} escape in tw!",
                        ));
                    }
                    code = (code << 4) | d;
                }
                if !closed {
                    return Err(String::from("unterminated \\u{...} escape sequence in tw!"));
                }
                if digits == 0 {
                    return Err(String::from("empty \\u{} escape sequence in tw!"));
                }
                let Some(decoded) = char::from_u32(code) else {
                    return Err(format!(
                        "invalid Unicode scalar value \\u{{{code:x}}} in tw!"
                    ));
                };
                out.push(decoded);
            }
            Some('\n') => {
                while matches!(chars.peek(), Some(' ' | '\t' | '\n' | '\r')) {
                    chars.next();
                }
            }
            Some(other) => {
                return Err(format!("unsupported escape sequence '\\{other}' in tw!"));
            }
            None => return Err(String::from("unterminated escape sequence in tw!")),
        }
    }
    Ok(out)
}
