//! Dual-surface bit-identity verification (`iss::typed::*` == `tw!()`) for Milestone 20
//! (`page_62_theme_variables`: live `@theme` / `IssTheme` / scoped `theme_provider`).

use std::sync::Arc;

use iced::widget::Space;
use iss::tw;
use iss::typed::*;

use crate::fixtures::*;

fn assert_rgba_bit_identical(
    label: &str,
    a: &crate::harness::RgbaImage,
    b: &crate::harness::RgbaImage,
) {
    assert_eq!(a.width, b.width, "{label}: width mismatch");
    assert_eq!(a.height, b.height, "{label}: height mismatch");
    assert_eq!(
        a.data, b.data,
        "{label}: typed builder surface must be 100.00% bit-for-bit identical to tw!() surface"
    );
}

#[test]
fn typed_rust_builder_surface_is_bit_identical_to_tw_surface_m20() {
    let p62_fixture = crate::harness::render_iced(&page_62_theme_variables());
    let (cobalt, amber) = page_62_themes();

    let card_tw = |title: &'static str, tag: &'static str| -> ParityElement {
        col_tw(
            vec![
                row_tw(
                    vec![
                        text_tw(title, tw!("text-sm font-bold text-(--color-fg)")).into(),
                        box_tw(
                            text_tw(tag, tw!("text-xs font-semibold text-(--color-fg)")),
                            tw!("px-2 py-0.5 rounded-md bg-(--color-primary)/20 border border-(--color-border)"),
                        ),
                    ],
                    tw!("w-full items-center justify-between gap-2"),
                ),
                box_tw(
                    Space::new(0, 0),
                    tw!("w-full h-10 rounded-lg bg-linear-to-r from-(--color-a) to-(--color-b)"),
                ),
                row_tw(
                    vec![
                        box_tw(
                            text_tw("FB", tw!("text-xs font-bold text-zinc-950")),
                            tw!("px-2.5 py-1 rounded-md bg-[var(--color-missing,#22c55e)]"),
                        ),
                        box_tw(
                            text_tw("20%", tw!("text-xs font-semibold text-(--color-fg)")),
                            tw!("flex-1 px-2.5 py-1 rounded-md bg-(--color-primary)/20"),
                        ),
                    ],
                    tw!("w-full gap-(--spacing-gap) items-center"),
                ),
                dark_scope(col_tw(
                    vec![
                        text_tw("Dark", tw!("text-xs font-semibold text-(--color-fg)")).into(),
                    ],
                    tw!("w-full flex-1 p-2.5 gap-1 rounded-lg bg-(--color-surface) \
                         dark:bg-(--color-surface-dark) border border-(--color-border)"),
                )),
            ],
            tw!("flex-1 h-full p-(--spacing-card) gap-(--spacing-gap) rounded-(--radius-card) \
                 bg-(--color-surface) border border-(--color-border)"),
        )
    };

    let p62_tw: ParityElement = theme_provider(
        Arc::clone(&cobalt),
        row_tw(
            vec![
                card_tw("Cobalt", "Root"),
                theme_provider(Arc::clone(&amber), card_tw("Amber", "Scoped")),
            ],
            tw!("w-full h-full p-3 gap-3 bg-zinc-950 items-stretch"),
        ),
    );

    let card_typed = |title: &'static str, tag: &'static str| -> ParityElement {
        col_tw(
            vec![
                row_tw(
                    vec![
                        text_tw(
                            title,
                            style()
                                .text_sm()
                                .font_bold()
                                .text_color_var("--color-fg"),
                        )
                        .into(),
                        box_tw(
                            text_tw(
                                tag,
                                style()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color_var("--color-fg"),
                            ),
                            style()
                                .px(2)
                                .py(0.5)
                                .rounded_md()
                                .bg_var_alpha("--color-primary", 0.2)
                                .border()
                                .border_color_var("--color-border"),
                        ),
                    ],
                    style().w_full().items_center().justify_between().gap(2),
                ),
                box_tw(
                    Space::new(0, 0),
                    style()
                        .w_full()
                        .h(10)
                        .rounded_lg()
                        .bg_linear_to_r()
                        .from_var("--color-a")
                        .to_var("--color-b"),
                ),
                row_tw(
                    vec![
                        box_tw(
                            text_tw(
                                "FB",
                                style().text_xs().font_bold().text_color(palette::ZINC_950),
                            ),
                            style()
                                .px(2.5)
                                .py(1)
                                .rounded_md()
                                .bg_var_or("--color-missing", "#22c55e"),
                        ),
                        box_tw(
                            text_tw(
                                "20%",
                                style()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color_var("--color-fg"),
                            ),
                            style()
                                .flex_1()
                                .px(2.5)
                                .py(1)
                                .rounded_md()
                                .bg_var_alpha("--color-primary", 0.2),
                        ),
                    ],
                    style().w_full().gap_var("--spacing-gap").items_center(),
                ),
                dark_scope(col_tw(
                    vec![
                        text_tw(
                            "Dark",
                            style()
                                .text_xs()
                                .font_semibold()
                                .text_color_var("--color-fg"),
                        )
                        .into(),
                    ],
                    style()
                        .w_full()
                        .flex_1()
                        .p(2.5)
                        .gap(1)
                        .rounded_lg()
                        .bg_var("--color-surface")
                        .dark(|s| s.bg_var("--color-surface-dark"))
                        .border()
                        .border_color_var("--color-border"),
                )),
            ],
            style()
                .flex_1()
                .h_full()
                .p_var("--spacing-card")
                .gap_var("--spacing-gap")
                .rounded_var("--radius-card")
                .bg_var("--color-surface")
                .border()
                .border_color_var("--color-border"),
        )
    };

    let p62_typed: ParityElement = theme_provider(
        cobalt,
        row_tw(
            vec![
                card_typed("Cobalt", "Root"),
                theme_provider(amber, card_typed("Amber", "Scoped")),
            ],
            style()
                .w_full()
                .h_full()
                .p(3)
                .gap(3)
                .bg(palette::ZINC_950)
                .items_stretch(),
        ),
    );

    let img_tw = crate::harness::render_iced_element(p62_tw);
    let img_typed = crate::harness::render_iced_element(p62_typed);
    assert_rgba_bit_identical("page_62_theme_variables (fixture vs tw!)", &p62_fixture, &img_tw);
    assert_rgba_bit_identical("page_62_theme_variables (tw! vs typed)", &img_tw, &img_typed);
}
