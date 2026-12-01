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
use crate::harness::run_fixture;

pub(super) fn optional_out_dir() -> Option<PathBuf> {
    std::env::var("ISS_PARITY_OUT_DIR").ok().map(PathBuf::from)
}

pub(super) fn assert_fixture_parity(fixture: ParityFixture) {
    let out_dir = optional_out_dir();
    let metrics = run_fixture(&fixture, out_dir.as_deref());
    println!(
        "[PARITY] {}: tol_match={:.2}% exact={:.2}% mae={:.3} (min={:.1}%)",
        metrics.fixture_id,
        metrics.tol_match_pct,
        metrics.exact_match_pct,
        metrics.mae_rgb,
        metrics.min_required_pct
    );
    assert!(
        metrics.passed,
        "Parity failed for {}: got {:.2}% (exact {:.2}%, MAE {:.3}), required >= {:.1}%",
        metrics.fixture_id,
        metrics.tol_match_pct,
        metrics.exact_match_pct,
        metrics.mae_rgb,
        metrics.min_required_pct
    );
}
