//! Compile-time `tw!("...")` proc-macro for ISS.
//!
//! Parses and validates Tailwind CSS v4 utilities at compile time, pre-folds the entire
//! base cascade into a compact `.rodata` `CompiledStyle` static, and evaluates to an
//! 8-byte `Copy` `TwStyle` handle (or emits a compile error with typo/migration hints).

#![forbid(unsafe_code)]

mod emit;
mod emit_op;

use iss_core::parse_classes;
use proc_macro::{TokenStream, TokenTree};

/// Parses Tailwind CSS v4 utility classes at compile time and returns a `Copy` `TwStyle` handle.
///
/// The base cascade is pre-folded into a static `.rodata` `CompiledStyle` item. Any unknown class
/// or invalid modifier fails at compile time with a typo or v3-to-v4 migration hint.
#[proc_macro]
pub fn tw(input: TokenStream) -> TokenStream {
    let class_str = match extract_string_literal(input) {
        Ok(s) => s,
        Err(msg) => return compile_error_tokens(&msg),
    };

    let style = match parse_classes(&class_str) {
        Ok(s) => s,
        Err(err) => return compile_error_tokens(&err.diagnostic()),
    };

    emit::emit_compiled_style(&style)
        .parse()
        .expect("generated TwStyle tokens must be valid Rust")
}

fn compile_error_tokens(msg: &str) -> TokenStream {
    format!("compile_error!({msg:?})")
        .parse()
        .expect("valid compile_error! invocation")
}

fn extract_string_literal(input: TokenStream) -> Result<String, String> {
    let mut iter = input.into_iter();
    let first = iter
        .next()
        .ok_or_else(|| String::from("tw! expects a string literal argument"))?;

    if iter.next().is_some() {
        return Err(String::from(
            "tw! expects a single string literal argument, found extra tokens",
        ));
    }

    match first {
        TokenTree::Literal(lit) => parse_rust_string_literal(&lit.to_string()),
        _ => Err(String::from("tw! expects a string literal argument")),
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
