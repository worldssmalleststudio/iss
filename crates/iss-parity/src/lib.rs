//! `iss-parity` — 1:1 HTML (headless Chromium) vs Iced (`iced_tiny_skia`) pixel parity harness.

pub mod fixtures;
pub mod harness;

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::fixtures::{
        all_fixtures, page_01_spacing, page_02_sizing, page_03_flexbox,
        page_04_backgrounds_colors, page_05_borders_radius, page_06_card_component, ParityFixture,
    };
    use crate::harness::{format_parity_markdown, run_fixture};

    fn optional_out_dir() -> Option<PathBuf> {
        std::env::var("ISS_PARITY_OUT_DIR").ok().map(PathBuf::from)
    }

    fn assert_fixture_parity(fixture: ParityFixture) {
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

    #[test]
    fn parity_page_01_spacing() {
        assert_fixture_parity(page_01_spacing());
    }

    #[test]
    fn parity_page_02_sizing() {
        assert_fixture_parity(page_02_sizing());
    }

    #[test]
    fn parity_page_03_flexbox() {
        assert_fixture_parity(page_03_flexbox());
    }

    #[test]
    fn parity_page_04_backgrounds_colors() {
        assert_fixture_parity(page_04_backgrounds_colors());
    }

    #[test]
    fn parity_page_05_borders_radius() {
        assert_fixture_parity(page_05_borders_radius());
    }

    #[test]
    fn parity_page_06_card_component() {
        assert_fixture_parity(page_06_card_component());
    }

    #[test]
    fn generate_parity_summary_when_requested() {
        if std::env::var("ISS_WRITE_PARITY_MD").ok().as_deref() != Some("1") {
            return;
        }
        let out_dir = optional_out_dir();
        let results: Vec<_> = all_fixtures()
            .into_iter()
            .map(|f| run_fixture(&f, out_dir.as_deref()))
            .collect();

        for m in &results {
            assert!(
                m.passed,
                "Parity failed for {}: {:.2}% < {:.1}%",
                m.fixture_id, m.tol_match_pct, m.min_required_pct
            );
        }

        let md = format_parity_markdown(&results);
        let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("workspace root")
            .to_path_buf();
        std::fs::write(repo_root.join("PARITY.md"), &md).expect("write PARITY.md");

        if let Ok(extra_report) = std::env::var("ISS_PARITY_REPORT_PATH") {
            let p = PathBuf::from(extra_report);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).expect("create report parent dir");
            }
            std::fs::write(&p, &md).expect("write extra parity report");
        }
    }
}
