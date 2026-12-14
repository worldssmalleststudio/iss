//! CLI binary that renders all ISS documentation preview images through real
//! `iss` + `iced_tiny_skia` into dual-theme (`light/` and `dark/`) lossless VP8L `@2x` WebP images.
//!
//! Usage:
//!   cargo run -p iss-parity --bin render_docs_previews -- <out_dir> [--manifest <manifest.json>] [--filter <prefix>]
//!   cargo run -p iss-parity --bin render_docs_previews -- --verify-snippets <docs_dir>

use std::path::PathBuf;
use std::process::ExitCode;

use iss_parity::docs_previews::{
    render_dual_theme_to_dir, verify_mdx_tw_snippets, verify_wasm_poster_parity,
};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if let Some(pos) = args.iter().position(|a| a == "--verify-wasm-parity") {
        let dir = args
            .get(pos + 1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("website/public/renders"));
        println!(
            "Verifying 1:1 WASM frame-0 poster parity (@2x) against {}...",
            dir.display()
        );
        match verify_wasm_poster_parity(&dir, 2) {
            Ok(results) => {
                let min_pct = results
                    .iter()
                    .map(|(_, p)| *p)
                    .fold(f64::INFINITY, f64::min);
                for (lbl, pct) in &results {
                    println!("  PASS {lbl}: {pct:.2}%");
                }
                println!(
                    "PASS: verified all {} dual-theme WASM posters (min match = {min_pct:.2}%, threshold >= 98.0%).",
                    results.len()
                );
                return ExitCode::SUCCESS;
            }
            Err(errors) => {
                eprintln!("FAIL: {} WASM poster parity mismatch(es):", errors.len());
                for err in &errors {
                    eprintln!("  - {err}");
                }
                return ExitCode::FAILURE;
            }
        }
    }

    if let Some(pos) = args.iter().position(|a| a == "--verify-snippets") {
        let dir = args
            .get(pos + 1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("website/src/content/docs"));
        println!("Verifying all tw!() snippets under {}...", dir.display());
        match verify_mdx_tw_snippets(&dir) {
            Ok((files, checked)) => {
                println!(
                    "PASS: verified {checked} tw!() invocations across {files} MDX files via iss_core::parse_classes."
                );
                return ExitCode::SUCCESS;
            }
            Err(errors) => {
                eprintln!("FAIL: {} invalid tw!() snippet(s):", errors.len());
                for err in &errors {
                    eprintln!("  - {err}");
                }
                return ExitCode::FAILURE;
            }
        }
    }

    let filter = args
        .iter()
        .position(|a| a == "--filter")
        .and_then(|pos| args.get(pos + 1))
        .map(String::as_str);

    let manifest_arg = args
        .iter()
        .position(|a| a == "--manifest")
        .and_then(|pos| args.get(pos + 1))
        .map(PathBuf::from);

    let out_dir = args
        .iter()
        .enumerate()
        .find(|(idx, a)| {
            !a.starts_with("--")
                && (*idx == 0
                    || (args[*idx - 1] != "--filter"
                        && args[*idx - 1] != "--manifest"
                        && args[*idx - 1] != "--verify-snippets"))
        })
        .map(|(_, a)| PathBuf::from(a))
        .unwrap_or_else(|| PathBuf::from("website/public/renders"));

    let scale = 2_u32;
    println!(
        "Rendering dual-theme lossless VP8L ISS docs previews (filter={filter:?}) via real iced_tiny_skia (@{scale}x) -> {}...",
        out_dir.display()
    );
    let count = render_dual_theme_to_dir(&out_dir, scale, filter, manifest_arg.as_deref());
    println!(
        "Done! Generated {count} dual-theme (light + dark) real ISS preview pairs in {}.",
        out_dir.display()
    );
    ExitCode::SUCCESS
}
