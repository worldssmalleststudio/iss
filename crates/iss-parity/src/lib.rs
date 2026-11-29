//! `iss-parity` — 1:1 HTML (headless Chromium) vs Iced (`iced_tiny_skia`) pixel parity harness.

pub mod fixtures;
pub mod harness;

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::fixtures::{
        all_fixtures, page_01_spacing, page_02_sizing, page_03_flexbox,
        page_04_backgrounds_colors, page_05_borders_radius, page_06_card_component,
        page_07_margins, page_08_typography, page_09_overflow, page_10_grid_dividers,
        page_11_app_shell, ParityFixture,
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
    fn parity_page_07_margins() {
        assert_fixture_parity(page_07_margins());
    }

    #[test]
    fn parity_page_08_typography() {
        assert_fixture_parity(page_08_typography());
    }

    #[test]
    fn parity_page_09_overflow() {
        assert_fixture_parity(page_09_overflow());
    }

    #[test]
    fn parity_page_10_grid_dividers() {
        assert_fixture_parity(page_10_grid_dividers());
    }

    #[test]
    fn parity_page_11_app_shell() {
        assert_fixture_parity(page_11_app_shell());
    }

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface() {
        use iced::widget::Space;
        use iss::typed::*;

        let fixture = page_06_card_component();
        let tw_img = crate::harness::render_iced(&fixture);

        let typed_tree: crate::fixtures::ParityElement = col_tw(
            [col_tw(
                [
                    row_tw(
                        [
                            row_tw(
                                [
                                    box_tw(
                                        Space::new(0, 0),
                                        style().size(10).bg(IssColor::hex(0xF5E027)).rounded_xl(),
                                    ),
                                    col_tw(
                                        [
                                            text_tw(
                                                "WSS Vault",
                                                style()
                                                    .text_base()
                                                    .font_bold()
                                                    .text_color(palette::WHITE),
                                            )
                                            .into(),
                                            text_tw(
                                                "Zero-knowledge sync ready",
                                                style()
                                                    .text_xs()
                                                    .font_normal()
                                                    .text_color(palette::ZINC_400),
                                            )
                                            .into(),
                                        ],
                                        style().gap(1),
                                    ),
                                ],
                                style().items_center().gap(3),
                            ),
                            box_tw(
                                text_tw(
                                    "LOCKED",
                                    style()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(palette::EMERALD_400),
                                ),
                                style()
                                    .px(2.5)
                                    .py(1)
                                    .bg(palette::EMERALD_500.alpha(20))
                                    .border()
                                    .border_color(palette::EMERALD_500.alpha(40))
                                    .rounded_full(),
                            ),
                        ],
                        style().w_full().items_center().justify_between().gap(3),
                    ),
                    box_tw(
                        Space::new(0, 0),
                        style().w_full().h_px(1).bg(IssColor::hex(0x27272A)),
                    ),
                    row_tw(
                        [
                            col_tw(
                                [
                                    text_tw(
                                        "Items",
                                        style().text_xs().text_color(palette::ZINC_400),
                                    )
                                    .into(),
                                    text_tw(
                                        "128",
                                        style()
                                            .text_xl()
                                            .font_bold()
                                            .text_color(palette::WHITE),
                                    )
                                    .into(),
                                ],
                                style()
                                    .flex_1()
                                    .p(3)
                                    .gap(1)
                                    .bg(palette::ZINC_900)
                                    .border()
                                    .border_color(palette::ZINC_800)
                                    .rounded_xl(),
                            ),
                            col_tw(
                                [
                                    text_tw(
                                        "2FA Codes",
                                        style().text_xs().text_color(palette::ZINC_400),
                                    )
                                    .into(),
                                    text_tw(
                                        "14",
                                        style()
                                            .text_xl()
                                            .font_bold()
                                            .text_color(IssColor::hex(0xF5E027)),
                                    )
                                    .into(),
                                ],
                                style()
                                    .flex_1()
                                    .p(3)
                                    .gap(1)
                                    .bg(palette::ZINC_900)
                                    .border()
                                    .border_color(palette::ZINC_800)
                                    .rounded_xl(),
                            ),
                        ],
                        style().w_full().gap(3),
                    ),
                    row_tw(
                        [
                            button_tw(
                                text_tw(
                                    "Settings",
                                    style()
                                        .text_sm()
                                        .font_medium()
                                        .text_color(palette::ZINC_200),
                                ),
                                style()
                                    .px(4)
                                    .py(2)
                                    .bg(palette::ZINC_800)
                                    .hover(|h| h.bg(palette::ZINC_700))
                                    .border()
                                    .border_color(palette::ZINC_700)
                                    .rounded_lg(),
                            )
                            .on_press(())
                            .into(),
                            button_tw(
                                text_tw(
                                    "Unlock",
                                    style()
                                        .text_sm()
                                        .font_bold()
                                        .text_color(IssColor::hex(0x141416)),
                                ),
                                style()
                                    .px(4)
                                    .py(2)
                                    .bg(IssColor::hex(0xF5E027))
                                    .hover(|h| h.bg(palette::YELLOW_300))
                                    .rounded_lg(),
                            )
                            .on_press(())
                            .into(),
                        ],
                        style().w_full().gap(3).justify_end().items_center(),
                    ),
                ],
                style()
                    .w_full()
                    .p(5)
                    .gap(4)
                    .bg(IssColor::hex(0x141416))
                    .border()
                    .border_color(IssColor::hex(0x27272A))
                    .rounded_2xl()
                    .shadow_lg(),
            )],
            style()
                .w_full()
                .h_full()
                .p(6)
                .items_center()
                .justify_center()
                .bg(palette::ZINC_950),
        );

        let typed_img = crate::harness::render_iced_element(typed_tree);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() surface on page_06"
        );
    }

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_on_page_11_app_shell() {
        use iced::widget::Space;
        use iss::typed::*;

        let fixture = page_11_app_shell();
        let tw_img = crate::harness::render_iced(&fixture);

        let typed_tree: crate::fixtures::ParityElement = row_tw(
            [
                col_tw(
                    [
                        row_tw(
                            [
                                box_tw(
                                    Space::new(0, 0),
                                    style().size(6).bg(IssColor::hex(0xF5E027)).rounded_md(),
                                ),
                                text_tw(
                                    "Vault",
                                    style().text_sm().font_bold().text_color(palette::WHITE),
                                )
                                .into(),
                            ],
                            style().w_full().items_center().gap(2).pb(1),
                        ),
                        box_tw(
                            text_tw(
                                "All Items",
                                style().text_xs().font_semibold().text_color(palette::WHITE),
                            ),
                            style()
                                .w_full()
                                .px(2)
                                .py(1.5)
                                .bg(palette::ZINC_800)
                                .rounded_lg(),
                        ),
                        box_tw(
                            text_tw(
                                "Favorites",
                                style()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(palette::ZINC_400),
                            ),
                            style().w_full().px(2).py(1.5).rounded_lg(),
                        ),
                        box_tw(
                            text_tw(
                                "2FA Codes",
                                style()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(palette::ZINC_400),
                            ),
                            style().w_full().px(2).py(1.5).rounded_lg(),
                        ),
                        box_tw(
                            text_tw(
                                "Notes",
                                style()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(palette::ZINC_400),
                            ),
                            style().w_full().px(2).py(1.5).rounded_lg(),
                        ),
                    ],
                    style()
                        .w(24)
                        .h_full()
                        .p(2.5)
                        .gap(2)
                        .bg(IssColor::hex(0x101014))
                        .border()
                        .border_color(IssColor::hex(0x1F1F24))
                        .rounded_2xl(),
                ),
                col_tw(
                    [
                        col_tw(
                            [
                                text_tw(
                                    "GitHub",
                                    style().text_xs().font_semibold().text_color(palette::WHITE),
                                )
                                .into(),
                                text_tw(
                                    "dev@wss.io",
                                    style().text_xs().text_color(palette::ZINC_400),
                                )
                                .into(),
                            ],
                            style()
                                .w_full()
                                .p(2.5)
                                .gap(0.5)
                                .bg(palette::ZINC_800.alpha(80)),
                        ),
                        col_tw(
                            [
                                text_tw(
                                    "Linear",
                                    style()
                                        .text_xs()
                                        .font_medium()
                                        .text_color(palette::ZINC_200),
                                )
                                .into(),
                                text_tw(
                                    "ops@wss.io",
                                    style().text_xs().text_color(palette::ZINC_500),
                                )
                                .into(),
                            ],
                            style().w_full().p(2.5).gap(0.5),
                        ),
                        col_tw(
                            [
                                text_tw(
                                    "Cloudflare",
                                    style()
                                        .text_xs()
                                        .font_medium()
                                        .text_color(palette::ZINC_200),
                                )
                                .into(),
                                text_tw(
                                    "dns@wss.io",
                                    style().text_xs().text_color(palette::ZINC_500),
                                )
                                .into(),
                            ],
                            style().w_full().p(2.5).gap(0.5),
                        ),
                    ],
                    style()
                        .w(28)
                        .h_full()
                        .bg(IssColor::hex(0x141416))
                        .border()
                        .border_color(IssColor::hex(0x232329))
                        .rounded_2xl()
                        .overflow_hidden()
                        .divide_y()
                        .divide_color(palette::ZINC_800),
                ),
                col_tw(
                    [
                        row_tw(
                            [
                                col_tw(
                                    [
                                        text_tw(
                                            "GitHub",
                                            style()
                                                .text_base()
                                                .font_bold()
                                                .text_color(palette::WHITE),
                                        )
                                        .into(),
                                        text_tw(
                                            "github.com",
                                            style().text_xs().text_color(palette::ZINC_400),
                                        )
                                        .into(),
                                    ],
                                    style().gap(0.5),
                                ),
                                row_tw(
                                    [
                                        button_tw(
                                            text_tw(
                                                "Edit",
                                                style()
                                                    .text_xs()
                                                    .font_medium()
                                                    .whitespace_nowrap()
                                                    .text_color(palette::ZINC_200),
                                            ),
                                            style()
                                                .px(2.5)
                                                .py(1)
                                                .bg(palette::ZINC_800)
                                                .hover(|h| h.bg(palette::ZINC_700))
                                                .rounded_full(),
                                        )
                                        .on_press(())
                                        .into(),
                                        button_tw(
                                            text_tw(
                                                "Copy",
                                                style()
                                                    .text_xs()
                                                    .font_bold()
                                                    .whitespace_nowrap()
                                                    .text_color(IssColor::hex(0x141416)),
                                            ),
                                            style()
                                                .px(2.5)
                                                .py(1)
                                                .bg(IssColor::hex(0xF5E027))
                                                .hover(|h| h.bg(palette::YELLOW_300))
                                                .rounded_full(),
                                        )
                                        .on_press(())
                                        .into(),
                                    ],
                                    style().gap(1.5).items_center(),
                                ),
                            ],
                            style().w_full().items_center().justify_between().gap(2),
                        ),
                        grid_tw(
                            [
                                col_tw(
                                    [
                                        text_tw(
                                            "Strength",
                                            style().text_xs().text_color(palette::ZINC_400),
                                        )
                                        .into(),
                                        text_tw(
                                            "Strong",
                                            style()
                                                .text_sm()
                                                .font_bold()
                                                .text_color(palette::EMERALD_400),
                                        )
                                        .into(),
                                    ],
                                    style()
                                        .w_full()
                                        .p(2)
                                        .bg(palette::ZINC_900)
                                        .border()
                                        .border_color(palette::ZINC_800)
                                        .rounded_xl(),
                                ),
                                col_tw(
                                    [
                                        text_tw(
                                            "TOTP",
                                            style().text_xs().text_color(palette::ZINC_400),
                                        )
                                        .into(),
                                        text_tw(
                                            "482 910",
                                            style()
                                                .text_sm()
                                                .font_mono()
                                                .font_bold()
                                                .text_color(IssColor::hex(0xF5E027)),
                                        )
                                        .into(),
                                    ],
                                    style()
                                        .w_full()
                                        .p(2)
                                        .bg(palette::ZINC_900)
                                        .border()
                                        .border_color(palette::ZINC_800)
                                        .rounded_xl(),
                                ),
                            ],
                            style().w_full().grid_cols(2).gap(2),
                        ),
                        col_tw(
                            [
                                row_tw(
                                    [
                                        text_tw(
                                            "User",
                                            style().text_xs().text_color(palette::ZINC_400),
                                        )
                                        .into(),
                                        text_tw(
                                            "dev@wss.io",
                                            style()
                                                .text_xs()
                                                .font_medium()
                                                .text_color(palette::ZINC_200),
                                        )
                                        .into(),
                                    ],
                                    style()
                                        .w_full()
                                        .px(2.5)
                                        .py(2)
                                        .justify_between()
                                        .items_center(),
                                ),
                                row_tw(
                                    [
                                        text_tw(
                                            "Sync",
                                            style().text_xs().text_color(palette::ZINC_400),
                                        )
                                        .into(),
                                        text_tw(
                                            "Encrypted",
                                            style()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(palette::EMERALD_400),
                                        )
                                        .into(),
                                    ],
                                    style()
                                        .w_full()
                                        .px(2.5)
                                        .py(2)
                                        .justify_between()
                                        .items_center(),
                                ),
                                row_tw(
                                    [
                                        text_tw(
                                            "Key",
                                            style().text_xs().text_color(palette::ZINC_400),
                                        )
                                        .into(),
                                        text_tw(
                                            "Ed25519",
                                            style()
                                                .text_xs()
                                                .font_mono()
                                                .text_color(palette::ZINC_200),
                                        )
                                        .into(),
                                    ],
                                    style()
                                        .w_full()
                                        .px(2.5)
                                        .py(2)
                                        .justify_between()
                                        .items_center(),
                                ),
                            ],
                            style()
                                .w_full()
                                .bg(palette::ZINC_900)
                                .border()
                                .border_color(palette::ZINC_800)
                                .rounded_xl()
                                .divide_y()
                                .divide_color(palette::ZINC_800),
                        ),
                    ],
                    style()
                        .flex_1()
                        .h_full()
                        .p(3)
                        .gap(2.5)
                        .bg(IssColor::hex(0x141416))
                        .border()
                        .border_color(IssColor::hex(0x232329))
                        .rounded_2xl(),
                ),
            ],
            style()
                .w_full()
                .h_full()
                .p(3)
                .gap(2.5)
                .bg(IssColor::hex(0x09090B)),
        );

        let typed_img = crate::harness::render_iced_element(typed_tree);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() surface on page_11_app_shell"
        );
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
