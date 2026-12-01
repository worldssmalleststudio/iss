//! Dual-surface bit-identity tests (Pages 11 & 14), differential fast-path tests, and parity report generator.

use std::path::PathBuf;

use crate::fixtures::*;
use crate::harness::{
    format_parity_markdown, run_fixture_with_image, stack_images_vertical, write_png_rgba,
};
use iss::__testing::{
    box_tw_force_iss_box, col_tw_force_iss_box, row_tw_force_iss_box, text_tw_force_extended,
};
use iss::{box_tw, col_tw, row_tw, text_tw, tw, FeatureFlags, IntoIss};
use super::optional_out_dir;

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_on_page_14_dark_mode() {
        use iced::widget::Space;
        use iss::typed::*;

        let fixture = page_14_dark_mode();
        let tw_img = crate::harness::render_iced(&fixture);

        let build_typed_card = |is_dark: bool| -> crate::fixtures::ParityElement {
            let theme = IssTheme::from_dark(is_dark);

            let wrap_s = theme.resolve(
                style()
                    .flex_1()
                    .h_full()
                    .p(4)
                    .justify_center()
                    .bg(palette::ZINC_100)
                    .dark(|d| d.bg(palette::ZINC_950)),
            );
            let card_s = theme.resolve(
                style()
                    .w_full()
                    .p(4)
                    .gap(3)
                    .bg(palette::WHITE)
                    .border()
                    .border_color(palette::ZINC_200)
                    .rounded_2xl()
                    .shadow_md()
                    .dark(|d| d.bg(palette::ZINC_900).border_color(palette::ZINC_800)),
            );
            let icon_s = theme.resolve(
                style()
                    .size(7)
                    .bg(palette::ZINC_900)
                    .rounded_lg()
                    .dark(|d| d.bg(IssColor::hex(0xF5E027))),
            );
            let title_s = theme.resolve(
                style()
                    .text_sm()
                    .font_bold()
                    .text_color(palette::ZINC_900)
                    .dark(|d| d.text_color(palette::ZINC_100)),
            );
            let badge_box_s = theme.resolve(
                style()
                    .px(2)
                    .py(0.5)
                    .bg(palette::EMERALD_100)
                    .border()
                    .border_color(palette::EMERALD_300)
                    .rounded_full()
                    .dark(|d| {
                        d.bg(palette::EMERALD_500.alpha(20))
                            .border_color(palette::EMERALD_500.alpha(40))
                    }),
            );
            let badge_txt_s = theme.resolve(
                style()
                    .text_xs()
                    .font_semibold()
                    .text_color(palette::EMERALD_700)
                    .dark(|d| d.text_color(palette::EMERALD_400)),
            );
            let desc_s = theme.resolve(
                style()
                    .w_full()
                    .text_xs()
                    .text_color(palette::ZINC_600)
                    .dark(|d| d.text_color(palette::ZINC_400)),
            );
            let stat_box_s = theme.resolve(
                style()
                    .w_full()
                    .p(2.5)
                    .gap(1)
                    .bg(palette::ZINC_100)
                    .border()
                    .border_color(palette::ZINC_200)
                    .rounded_xl()
                    .dark(|d| d.bg(palette::ZINC_800).border_color(palette::ZINC_700)),
            );
            let stat_lbl_s = theme.resolve(
                style()
                    .text_xs()
                    .text_color(palette::ZINC_500)
                    .dark(|d| d.text_color(palette::ZINC_400)),
            );
            let stat_val_s = theme.resolve(
                style()
                    .text_xs()
                    .font_mono()
                    .font_bold()
                    .text_color(palette::ZINC_900)
                    .dark(|d| d.text_color(IssColor::hex(0xF5E027))),
            );
            let btn_s = theme.resolve(
                style()
                    .w_full()
                    .px(3)
                    .py(2)
                    .justify_center()
                    .bg(palette::ZINC_900)
                    .rounded_lg()
                    .dark(|d| d.bg(IssColor::hex(0xF5E027))),
            );
            let btn_txt_s = theme.resolve(
                style()
                    .text_xs()
                    .font_bold()
                    .text_color(palette::WHITE)
                    .dark(|d| d.text_color(IssColor::hex(0x141416))),
            );

            col_tw(
                [col_tw(
                    [
                        row_tw(
                            [
                                row_tw(
                                    [
                                        box_tw(Space::new(0, 0), icon_s),
                                        text_tw("Vault Key", title_s).into(),
                                    ],
                                    style().items_center().gap(2),
                                ),
                                box_tw(text_tw("SYNC", badge_txt_s), badge_box_s),
                            ],
                            style().w_full().items_center().justify_between().gap(2),
                        ),
                        text_tw("One component, zero duplicate closures.", desc_s).into(),
                        col_tw(
                            [
                                text_tw("Cipher", stat_lbl_s).into(),
                                text_tw("XChaCha20", stat_val_s).into(),
                            ],
                            stat_box_s,
                        ),
                        button_tw(text_tw("Continue", btn_txt_s), btn_s)
                            .on_press(())
                            .into(),
                    ],
                    card_s,
                )],
                wrap_s,
            )
        };

        let typed_tree = row_tw(
            [build_typed_card(false), build_typed_card(true)],
            style().w_full().h_full().bg(palette::ZINC_950),
        );

        let typed_img = crate::harness::render_iced_element(typed_tree);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() surface on page_14_dark_mode"
        );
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
                                                "ISS Vault",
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

    #[inline(never)]
    fn build_typed_page_11_sidebar() -> crate::fixtures::ParityElement {
        use iced::widget::Space;
        use iss::typed::*;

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
        )
    }

    #[inline(never)]
    fn build_typed_page_11_list() -> crate::fixtures::ParityElement {
        use iss::typed::*;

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
                            "dev@iss.rs",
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
                            "ops@iss.rs",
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
                            "dns@iss.rs",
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
        )
    }

    #[inline(never)]
    fn build_typed_page_11_detail_header() -> crate::fixtures::ParityElement {
        use iss::typed::*;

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
        )
    }

    #[inline(never)]
    fn build_typed_page_11_detail_grid() -> crate::fixtures::ParityElement {
        use iss::typed::*;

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
        )
    }

    #[inline(never)]
    fn build_typed_page_11_detail_rows() -> crate::fixtures::ParityElement {
        use iss::typed::*;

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
                            "dev@iss.rs",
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
        )
    }

    #[inline(never)]
    fn build_typed_page_11_app_shell() -> crate::fixtures::ParityElement {
        use iss::typed::*;

        let detail = col_tw(
            [
                build_typed_page_11_detail_header(),
                build_typed_page_11_detail_grid(),
                build_typed_page_11_detail_rows(),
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
        );

        row_tw(
            [
                build_typed_page_11_sidebar(),
                build_typed_page_11_list(),
                detail,
            ],
            style()
                .w_full()
                .h_full()
                .p(3)
                .gap(2.5)
                .bg(IssColor::hex(0x09090B)),
        )
    }

    #[test]
    fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_on_page_11_app_shell() {
        let fixture = page_11_app_shell();
        let tw_img = crate::harness::render_iced(&fixture);
        let typed_tree = build_typed_page_11_app_shell();
        let typed_img = crate::harness::render_iced_element(typed_tree);
        assert_eq!(
            tw_img.data, typed_img.data,
            "Typed Rust builder surface must render bit-for-bit identically to tw!() surface on page_11_app_shell"
        );
    }

    #[test]
    fn differential_fast_path_container_is_bit_identical_to_forced_iss_box() {
        use iced::widget::Space;
        
        // Verify all styles below qualify for the zero-overhead native Iced Container fast path.
        let s_root = tw!("w-full h-full p-4 gap-3 bg-zinc-950");
        let s_card = tw!("w-full p-3.5 gap-2.5 bg-zinc-900 border border-zinc-800 rounded-2xl shadow-md");
        let s_header = tw!("w-full items-center justify-between gap-2");
        let s_badge = tw!("px-2.5 py-1 bg-yellow-400/15 border border-yellow-400/40 rounded-full");
        let s_pill_tl = tw!("w-20 h-10 p-2 bg-sky-500 rounded-tl-2xl rounded-br-lg border-2 border-sky-300");
        let s_pill_mid = tw!("w-24 h-10 p-2 bg-emerald-600 rounded-xl border border-emerald-400 shadow-sm");
        let s_pill_end = tw!("flex-1 h-10 p-2 bg-violet-600/80 rounded-lg border border-violet-400/60");
        let s_footer = tw!("w-full p-3 gap-2 bg-[#141416] border border-[#27272A] rounded-xl");
        let s_bar_bg = tw!("w-full h-3 bg-zinc-800 rounded-full");
        let s_bar_fg = tw!("w-40 h-3 bg-[#F5E027] rounded-full");

        for s in [
            s_root, s_card, s_badge, s_pill_tl, s_pill_mid, s_footer, s_bar_bg, s_bar_fg,
        ] {
            assert_eq!(
                s.into_iss().features(),
                FeatureFlags::NONE,
                "Expected fast-path FeatureFlags::NONE for differential test style"
            );
        }
        assert_eq!(
            s_header
                .into_iss()
                .features()
                .without(FeatureFlags::HAS_ALIGN_SNAP),
            FeatureFlags::NONE,
            "Expected row_tw header style to take the fast path once flex alignment is consumed"
        );

        let build_scene = |force_iss_box: bool| -> crate::fixtures::ParityElement {
            let mk_box = |c: crate::fixtures::ParityElement, s: iss::TwStyle| {
                if force_iss_box {
                    box_tw_force_iss_box(c, s)
                } else {
                    box_tw(c, s)
                }
            };
            let mk_row = |cs: Vec<crate::fixtures::ParityElement>, s: iss::TwStyle| {
                if force_iss_box {
                    row_tw_force_iss_box(cs, s)
                } else {
                    row_tw(cs, s)
                }
            };
            let mk_col = |cs: Vec<crate::fixtures::ParityElement>, s: iss::TwStyle| {
                if force_iss_box {
                    col_tw_force_iss_box(cs, s)
                } else {
                    col_tw(cs, s)
                }
            };

            let header = mk_row(
                vec![
                    text_tw("Differential Check", tw!("text-base font-bold text-white")).into(),
                    mk_box(
                        text_tw("FAST PATH", tw!("text-xs font-semibold text-yellow-300")).into(),
                        s_badge,
                    ),
                ],
                s_header,
            );
            let pills = mk_row(
                vec![
                    mk_box(text_tw("A", tw!("text-xs font-bold text-white")).into(), s_pill_tl),
                    mk_box(text_tw("B", tw!("text-xs font-bold text-white")).into(), s_pill_mid),
                    mk_box(text_tw("C", tw!("text-xs font-bold text-white")).into(), s_pill_end),
                ],
                tw!("w-full gap-2.5 items-center"),
            );
            let card = mk_col(vec![header, pills], s_card);
            let footer = mk_col(
                vec![
                    text_tw(
                        "Native Container vs Unified IssBox",
                        tw!("text-xs font-medium text-zinc-400"),
                    )
                    .into(),
                    mk_box(mk_box(Space::new(0, 0).into(), s_bar_fg), s_bar_bg),
                ],
                s_footer,
            );
            mk_col(vec![card, footer], s_root)
        };

        let fast_img = crate::harness::render_iced_element(build_scene(false));
        let full_img = crate::harness::render_iced_element(build_scene(true));
        assert_eq!(
            fast_img.data, full_img.data,
            "Native Iced Container fast path and forced IssBox full path MUST render 100.00% bit-for-bit identical RGBA output"
        );
    }

    #[test]
    fn differential_fast_path_text_is_bit_identical_to_forced_extended_text() {
        
        let s_title = tw!("w-full text-lg font-bold text-white");
        let s_center = tw!("w-full text-sm font-semibold text-center text-sky-300 leading-5");
        let s_right = tw!("w-full text-xs font-mono text-right text-emerald-400");
        let s_serif = tw!("w-full text-base font-serif italic text-amber-300 leading-6");
        let s_wrap = tw!("w-full text-xs leading-4 text-zinc-200");
        let s_nowrap = tw!("text-xs font-medium whitespace-nowrap text-violet-300");

        let build_scene = |force_ext: bool| -> crate::fixtures::ParityElement {
            let mk_text = |txt: &'static str, s: iss::TwStyle| -> crate::fixtures::ParityElement {
                let widget = if force_ext {
                    text_tw_force_extended(txt, s)
                } else {
                    text_tw(txt, s)
                };
                assert_eq!(
                    widget.is_fast_path(),
                    !force_ext,
                    "text_tw must take Fast path and text_tw_force_extended must take Extended path"
                );
                widget.into()
            };

            let card = col_tw(
                vec![
                    mk_text("Fast vs Extended Text Parity", s_title),
                    mk_text("Centered medium line height 20px", s_center),
                    mk_text("Right-aligned mono 0123456789", s_right),
                    mk_text("Serif italic typography check", s_serif),
                    mk_text(
                        "Multi-line word wrapping across a constrained container width must match bit for bit between native Iced Text and ExtendedText.",
                        s_wrap,
                    ),
                    row_tw(
                        vec![
                            mk_text("Nowrap Left", s_nowrap),
                            mk_text("Nowrap Right", s_nowrap),
                        ],
                        tw!("w-full justify-between items-center"),
                    ),
                ],
                tw!("w-full h-full p-4 gap-2.5 bg-zinc-900 border border-zinc-800 rounded-2xl"),
            );
            col_tw(vec![card], tw!("w-full h-full p-3 bg-zinc-950"))
        };

        let fast_img = crate::harness::render_iced_element(build_scene(false));
        let ext_img = crate::harness::render_iced_element(build_scene(true));
        assert_eq!(
            fast_img.data, ext_img.data,
            "Native Iced Text fast path and forced ExtendedText path MUST render 100.00% bit-for-bit identical RGBA output"
        );
    }

    #[test]
    fn generate_parity_summary_when_requested() {
        if std::env::var("ISS_WRITE_PARITY_MD").ok().as_deref() != Some("1") {
            return;
        }
        let out_dir = optional_out_dir();
        let mut results = Vec::new();
        let mut img_13_narrow = None;
        let mut img_13_wide = None;

        for f in all_fixtures() {
            let (m, img) = run_fixture_with_image(&f);
            if let Some(dir) = out_dir.as_deref() {
                if f.id == "page_13_responsive_narrow" {
                    img_13_narrow = Some(img);
                } else if f.id == "page_13_responsive_wide" {
                    img_13_wide = Some(img);
                } else {
                    write_png_rgba(&dir.join(format!("{}.png", f.id)), &img);
                }
            }
            results.push(m);
        }

        if let (Some(dir), Some(n), Some(w)) = (out_dir.as_deref(), img_13_narrow, img_13_wide) {
            let combined = stack_images_vertical(&n, &w);
            write_png_rgba(&dir.join("page_13_responsive.png"), &combined);
        }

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
