//! Automated 1:1 HTML (headless Chromium + real Tailwind CSS v4) vs Iced (`iced_tiny_skia` & `iced_wgpu`) pixel parity harness.

pub mod docs_previews;
pub mod fixtures;
pub mod harness;
pub mod mdn_fuzzer;
pub mod tailwind_v4;

#[cfg(test)]
mod tests;
