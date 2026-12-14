//! Const `.rodata` codegen for `tw!("...")` via `iss_core::emit_const::EmitConst`.

use iss_core::emit_const::EmitConst;
use iss_core::style::OwnedStyleSpec;
use proc_macro::{Delimiter, Group, TokenStream, TokenTree};

/// Emits a `const S: StaticStyleSpec` expression wrapped in an 8-byte `Copy` `TwStyle(&S)`,
/// plus optional compile-time warning hooks for opt-in `tw!(lint = "warn", "...")` diagnostics.
pub(crate) fn emit_style_spec_tokens(
    spec: &OwnedStyleSpec,
    root_tokens: &[TokenTree],
    lint_warnings: &[String],
) -> TokenStream {
    if spec.is_empty() && lint_warnings.is_empty() {
        let mut out: Vec<TokenTree> = root_tokens.to_vec();
        let tail: TokenStream = "::__private_core::TwStyle::EMPTY"
            .parse()
            .expect("valid empty TwStyle tokens");
        out.extend(tail);
        return out.into_iter().collect();
    }

    let mut body = String::with_capacity(512);
    spec.emit_const(&mut body, "_i");

    let mut warn_prefix = String::new();
    for (idx, msg) in lint_warnings.iter().enumerate() {
        let escaped = msg.escape_default();
        warn_prefix.push_str(&format!(
            "#[deprecated(note = \"tw! lint: {escaped}\")]const fn __iss_tw_lint_{idx}(){{}}__iss_tw_lint_{idx}();"
        ));
    }

    let mut block: Vec<TokenTree> = Vec::with_capacity(root_tokens.len() + 32);
    block.extend("use ".parse::<TokenStream>().expect("valid use prefix"));
    block.extend(root_tokens.iter().cloned());
    let tail: TokenStream = format!(
        "::__private_core as _i;{warn_prefix}const S:_i::style::StaticStyleSpec={body};_i::TwStyle(&S)"
    )
    .parse()
    .expect("generated StaticStyleSpec tokens must be valid Rust");
    block.extend(tail);

    let group = Group::new(Delimiter::Brace, block.into_iter().collect());
    TokenStream::from(TokenTree::Group(group))
}
