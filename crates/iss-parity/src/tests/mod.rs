//! Integration test suite for 1:1 HTML-vs-Iced parity, dual-surface bit-identity, and fast-path checks.

mod layout_overlap_audit;
mod parity_pages;
mod typed_m1_m5;
mod typed_m4;
mod typed_m5_m6;
mod typed_m6_m8;
mod typed_m9_m11;
mod typed_m12_m13;
mod typed_m14_m15;
mod typed_m17;
mod typed_m18;
mod typed_m19;
mod typed_m20;

use std::path::PathBuf;

use crate::fixtures::ParityFixture;
use crate::harness::run_fixture_dual;

pub(super) fn optional_out_dir() -> Option<PathBuf> {
    std::env::var("ISS_PARITY_OUT_DIR").ok().map(PathBuf::from)
}

pub(super) fn assert_fixture_parity(fixture: ParityFixture) {
    #[allow(clippy::assertions_on_constants)]
    {
        assert!(
            cfg!(feature = "web-colors"),
            "iss-parity compares headless wgpu against sRGB Chromium and requires `web-colors`; run: cargo test -p iss-parity --features web-colors -- --ignored"
        );
    }
    let out_dir = optional_out_dir();
    let (skia, wgpu) = run_fixture_dual(&fixture, out_dir.as_deref());
    println!(
        "[PARITY][tiny-skia] {}: tol_match={:.2}% exact={:.2}% mae={:.3} (min={:.1}%)",
        skia.fixture_id, skia.tol_match_pct, skia.exact_match_pct, skia.mae_rgb, skia.min_required_pct
    );
    println!(
        "[PARITY][wgpu]      {}: tol_match={:.2}% exact={:.2}% mae={:.3} (min={:.1}%)",
        wgpu.fixture_id, wgpu.tol_match_pct, wgpu.exact_match_pct, wgpu.mae_rgb, wgpu.min_required_pct
    );
    assert!(
        skia.passed,
        "tiny-skia parity failed for {}: got {:.2}% (exact {:.2}%, MAE {:.3}), required >= {:.1}%",
        skia.fixture_id, skia.tol_match_pct, skia.exact_match_pct, skia.mae_rgb, skia.min_required_pct
    );
    assert!(
        wgpu.passed,
        "wgpu parity failed for {}: got {:.2}% (exact {:.2}%, MAE {:.3}), required >= {:.1}%",
        wgpu.fixture_id, wgpu.tol_match_pct, wgpu.exact_match_pct, wgpu.mae_rgb, wgpu.min_required_pct
    );
}
