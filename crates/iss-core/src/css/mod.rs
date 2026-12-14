//! Runtime-verified CSS serializer gated on [`crate::schema::VerifiedRuntime`].
//!
//! Zero unverified public CSS emitters and zero raw-string pass-through slots exist:
//! every emitted CSS declaration is serialized directly from a typed [`crate::schema::PropValue`]
//! whose property is proven handled by `R: VerifiedRuntime`.

pub mod verified;

pub use verified::{
    emit_verified_css, emit_verified_css_data, emit_verified_css_rules,
    emit_verified_css_rules_data, emit_verified_css_rules_with_theme_mode,
};

/// Formats a finite `f32` cleanly without trailing `.0` noise (e.g. `12`, `0.5`, `1.25`).
pub(crate) fn fmt_num(v: f32) -> String {
    if !v.is_finite() {
        return String::from("0");
    }
    let v = if v == 0.0 { 0.0 } else { v };
    if (v - v.round()).abs() < 1e-4 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.4}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s == "-0" {
            String::from("0")
        } else {
            s.to_owned()
        }
    }
}

/// Escapes non-identifier characters in a CSS class name so arbitrary class names
/// (e.g. `iss-box`, `hover:bg-blue-500`) serialize as valid CSS class selectors.
pub fn escape_css_class_ident(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else {
            out.push('\\');
            out.push(ch);
        }
    }
    out
}
