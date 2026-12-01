//! Ergonomic short-alias prelude for the typed Rust builder surface (`use iss::short::*;`).
//!
//! Re-exports everything in [`crate::typed`] plus short [`s()`] and [`hex()`] helpers.

pub use crate::typed::*;

/// Shorthand for `IssStyle::new()`.
#[inline]
pub const fn s() -> IssStyle {
    IssStyle::new()
}

/// Shorthand for `IssColor::hex(0xRRGGBB)`.
#[inline]
pub const fn hex(rgb: u32) -> IssColor {
    IssColor::hex(rgb)
}
