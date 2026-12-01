//! CLI binary that renders all ISS documentation preview images through real
//! `iss` + `iced_tiny_skia` into `website/public/renders/` as compact HiDPI WebP images.
//!
//! Usage:
//!   cargo run -p iss-parity --bin render_docs_previews
//!   cargo run -p iss-parity --bin render_docs_previews -- --verify-snippets website/src/content/docs

use std::path::PathBuf;
use std::process::ExitCode;

use iss_parity::docs_previews::{render_all_to_dir, verify_mdx_tw_snippets};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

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

    let out_dir = args
        .first()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("website/public/renders"));

    let scale = 2_u32;
    println!(
        "Rendering all ISS docs previews via real iced_tiny_skia (@{scale}x) -> {}...",
        out_dir.display()
    );
    let count = render_all_to_dir(&out_dir, scale);
    println!("Done! Generated {count} real ISS preview images in {}.", out_dir.display());
    ExitCode::SUCCESS
}
