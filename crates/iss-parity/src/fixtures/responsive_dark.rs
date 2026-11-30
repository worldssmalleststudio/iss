//! Milestone 19-20 parity fixtures: Pages 60-62 (Max-width/Arbitrary/Range/Container Queries,
//! Complete Scoped Dark Mode, and Tailwind CSS v4 Theme Variables).

use std::sync::Arc;

use iss::{IssColor, IssTheme, IssThemeMode};

use super::{ParityFixture, ParityNode};

/// Page 60: Max-width breakpoints (`max-md:`, `max-sm:`), arbitrary viewport breakpoints
/// (`min-[320px]:`, `max-[600px]:`), ranges (`sm:max-lg:`), and real `@container` / named
/// `@container/sidebar` queries (`@3xs:`, `@max-3xs:`, `@min-[210px]:`, `@max-[210px]:`,
/// `@min-[200px]/sidebar:`).
pub fn page_60_responsive_max_arbitrary_container() -> ParityFixture {
    // Identical viewport-responsive status card rendered at 520px (narrow) vs 800px (mid-range).
    let viewport_card = |label: &'static str, badge: &'static str| {
        ParityNode::col(
            "w-full p-2.5 gap-1.5 rounded-xl bg-zinc-900 border border-zinc-800 \
             min-[320px]:bg-slate-900 max-md:border-amber-500 max-[600px]:border-2 \
             sm:max-lg:bg-emerald-950 sm:max-lg:border-emerald-500",
            vec![
                ParityNode::text(label, "text-xs font-semibold text-zinc-200"),
                ParityNode::box_with(
                    "px-2 py-0.5 rounded-md bg-zinc-700 max-sm:bg-amber-600 sm:max-lg:bg-emerald-600",
                    ParityNode::text(badge, "text-xs font-bold text-white"),
                ),
            ],
        )
    };

    // Identical @container-adaptive card placed inside a narrow 168px pane vs a wide 278px pane.
    let adaptive_card = || {
        ParityNode::flex(
            "w-full flex-col @min-[210px]:flex-row gap-2 p-2 rounded-lg \
             bg-zinc-900 @min-[210px]:bg-slate-900 border border-zinc-800 \
             @3xs:border-sky-500 @max-3xs:border-amber-500",
            vec![
                ParityNode::box_with(
                    "w-full @min-[210px]:w-11 h-9 rounded-md bg-amber-600 @min-[210px]:bg-sky-600 items-center justify-center",
                    ParityNode::text("A", "text-xs font-bold text-white"),
                ),
                ParityNode::box_with(
                    "w-full @min-[210px]:w-24 h-9 px-2 rounded-md bg-zinc-800 @3xs:bg-sky-900 items-center",
                    ParityNode::text("Card", "text-xs font-semibold text-zinc-100"),
                ),
                ParityNode::box_with(
                    "w-12 h-9 rounded-md bg-emerald-600 @max-[210px]:hidden items-center justify-center",
                    ParityNode::text("OK", "text-xs font-bold text-white"),
                ),
            ],
        )
    };

    ParityFixture::standard(
        "page_60_responsive_max_arbitrary_container",
        "Responsive Max / Arbitrary / Container Queries",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-2.5 bg-zinc-950",
            vec![
                // Top row: max-*, arbitrary min-[...]/max-[...], and sm:max-lg: range queries
                ParityNode::grid(
                    "w-full grid-cols-2 gap-2.5",
                    vec![
                        ParityNode::ViewportScope {
                            width: 520.0,
                            child: Box::new(viewport_card("520px", "Narrow")),
                        },
                        ParityNode::ViewportScope {
                            width: 800.0,
                            child: Box::new(viewport_card("800px", "Range")),
                        },
                    ],
                ),
                // Bottom split-pane: identical @container component in narrow vs wide @container/sidebar
                ParityNode::row(
                    "w-full flex-1 gap-2.5 items-stretch",
                    vec![
                        ParityNode::col(
                            "@container w-[168px] p-2 gap-1.5 bg-zinc-950 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("Narrow", "text-xs font-semibold text-zinc-400"),
                                adaptive_card(),
                            ],
                        ),
                        ParityNode::col(
                            "@container/sidebar flex-1 p-2 gap-1.5 bg-zinc-950 border border-zinc-800 rounded-xl",
                            vec![
                                ParityNode::text("Wide /sidebar", "text-xs font-semibold text-zinc-400"),
                                adaptive_card(),
                                ParityNode::grid(
                                    "w-full grid-cols-1 @min-[200px]/sidebar:grid-cols-2 gap-1.5",
                                    vec![
                                        ParityNode::box_with(
                                            "h-7 px-2 rounded-md bg-indigo-600 @min-[200px]/sidebar:bg-emerald-700 items-center",
                                            ParityNode::text("Named 1", "text-xs font-semibold text-white"),
                                        ),
                                        ParityNode::box_with(
                                            "h-7 px-2 rounded-md bg-indigo-600 @min-[200px]/sidebar:bg-sky-700 items-center",
                                            ParityNode::text("Named 2", "text-xs font-semibold text-white"),
                                        ),
                                    ],
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 61: Complete Scoped Dark Mode (`IssThemeMode::DATA_THEME_DARK`): light root canvas,
/// scoped `data-theme="dark"` panel, and a nested `data-theme="light"` island inside that panel,
/// all rendering the exact same `dark:*`, `dark:before:*`, `dark:bg-linear-to-r`, `dark:border-*`,
/// `dark:shadow-*`, and `dark:text-*` component classes.
pub fn page_61_scoped_dark_mode() -> ParityFixture {
    let themed_card = |title: &'static str, pill: &'static str| {
        ParityNode::row(
            "relative w-full pl-4 pr-2.5 py-2 gap-2 items-center justify-between rounded-xl \
             bg-white dark:bg-zinc-900 border border-zinc-300 dark:border-zinc-700 \
             shadow-sm dark:shadow-lg overflow-hidden \
             before:absolute before:inset-y-0 before:left-0 before:w-1.5 \
             before:bg-sky-500 dark:before:bg-amber-400",
            vec![
                ParityNode::text(
                    title,
                    "text-xs font-bold text-zinc-900 dark:text-zinc-100",
                ),
                ParityNode::box_with(
                    "px-2.5 py-1 rounded-md bg-linear-to-r from-sky-500 to-indigo-500 \
                     dark:bg-linear-to-r dark:from-emerald-500 dark:to-teal-600",
                    ParityNode::text(pill, "text-xs font-semibold text-white"),
                ),
            ],
        )
    };

    ParityFixture::standard(
        "page_61_scoped_dark_mode",
        "Scoped Dark Mode (Light Root / Dark Panel / Light Island)",
        98.5,
        ParityNode::ScopedTheme {
            mode: IssThemeMode::DATA_THEME_DARK,
            is_dark: None,
            child: Box::new(ParityNode::col(
                "w-full h-full p-3 gap-2.5 bg-zinc-100",
                vec![
                    ParityNode::text("Light Root", "text-xs font-semibold text-zinc-700"),
                    themed_card("Root", "Light"),
                    ParityNode::ScopedTheme {
                        mode: IssThemeMode::DATA_THEME_DARK,
                        is_dark: Some(true),
                        child: Box::new(ParityNode::col(
                            "w-full flex-1 p-2.5 gap-2 rounded-xl bg-white dark:bg-zinc-950 \
                             border border-zinc-300 dark:border-zinc-800",
                            vec![
                                ParityNode::text(
                                    "Dark Panel",
                                    "text-xs font-semibold text-zinc-700 dark:text-zinc-300",
                                ),
                                themed_card("Dark", "Dark"),
                                ParityNode::ScopedTheme {
                                    mode: IssThemeMode::DATA_THEME_DARK,
                                    is_dark: Some(false),
                                    child: Box::new(ParityNode::col(
                                        "w-full p-2 gap-1.5 rounded-lg bg-zinc-100 dark:bg-zinc-900 \
                                         border border-zinc-300 dark:border-zinc-700",
                                        vec![
                                            ParityNode::text(
                                                "Light Island",
                                                "text-xs font-semibold text-zinc-600 dark:text-zinc-400",
                                            ),
                                            themed_card("Island", "Light"),
                                        ],
                                    )),
                                },
                            ],
                        )),
                    },
                ],
            )),
        },
    )
}

/// Shared Cobalt and Amber/Obsidian [`IssTheme`] token registries used by `page_62_theme_variables`
/// and the `typed_m20` bit-identity test.
pub fn page_62_themes() -> (Arc<IssTheme>, Arc<IssTheme>) {
    let cobalt = Arc::new(
        IssTheme::new()
            .color("surface", IssColor::hex(0x0F172A))
            .color("surface-dark", IssColor::hex(0x020617))
            .color("primary", IssColor::hex(0x38BDF8))
            .color("fg", IssColor::hex(0xF8FAFC))
            .color("border", IssColor::hex(0x1E3A5F))
            .color("a", IssColor::hex(0x0EA5E9))
            .color("b", IssColor::hex(0x6366F1))
            .spacing("card", 12.0)
            .spacing("gap", 8.0)
            .radius("card", 14.0),
    );
    let amber = Arc::new(
        IssTheme::from_css_vars(
            r#"@theme {
                --color-surface: #1c1917;
                --color-surface-dark: #0c0a09;
                --color-primary: #f59e0b;
                --color-fg: #fef3c7;
                --color-border: #78350f;
                --color-a: #f59e0b;
                --color-b: #ef4444;
                --spacing-card: 12px;
                --spacing-gap: 8px;
                --radius-card: 14px;
            }"#,
        ),
    );
    (cobalt, amber)
}

/// Page 62: Tailwind CSS v4 Theme Variables (`@theme` / `IssTheme` / scoped `theme_provider`).
///
/// Renders two live-themed cards side-by-side (Cobalt on the left, scoped Amber/Obsidian
/// `theme_provider` sub-theme on the right) from the EXACT SAME `tw!()` classes:
/// `bg-(--color-surface)`, `bg-(--color-primary)/20`, `text-(--color-fg)`, `border-(--color-border)`,
/// `p-(--spacing-card)`, `gap-(--spacing-gap)`, `rounded-(--radius-card)`,
/// `bg-linear-to-r from-(--color-a) to-(--color-b)`, `bg-[var(--color-missing,#22c55e)]`,
/// and `dark:bg-(--color-surface-dark)`.
pub fn page_62_theme_variables() -> ParityFixture {
    let (cobalt, amber) = page_62_themes();

    let card = |title: &'static str, tag: &'static str| {
        ParityNode::col(
            "flex-1 h-full p-(--spacing-card) gap-(--spacing-gap) rounded-(--radius-card) \
             bg-(--color-surface) border border-(--color-border)",
            vec![
                ParityNode::row(
                    "w-full items-center justify-between gap-2",
                    vec![
                        ParityNode::text(title, "text-sm font-bold text-(--color-fg)"),
                        ParityNode::box_with(
                            "px-2 py-0.5 rounded-md bg-(--color-primary)/20 border border-(--color-border)",
                            ParityNode::text(tag, "text-xs font-semibold text-(--color-fg)"),
                        ),
                    ],
                ),
                ParityNode::empty_box(
                    "w-full h-10 rounded-lg bg-linear-to-r from-(--color-a) to-(--color-b)",
                ),
                ParityNode::row(
                    "w-full gap-(--spacing-gap) items-center",
                    vec![
                        ParityNode::box_with(
                            "px-2.5 py-1 rounded-md bg-[var(--color-missing,#22c55e)]",
                            ParityNode::text("FB", "text-xs font-bold text-zinc-950"),
                        ),
                        ParityNode::box_with(
                            "flex-1 px-2.5 py-1 rounded-md bg-(--color-primary)/20",
                            ParityNode::text("20%", "text-xs font-semibold text-(--color-fg)"),
                        ),
                    ],
                ),
                ParityNode::ScopedTheme {
                    mode: IssThemeMode::DATA_THEME_DARK,
                    is_dark: Some(true),
                    child: Box::new(ParityNode::col(
                        "w-full flex-1 p-2.5 gap-1 rounded-lg bg-(--color-surface) \
                         dark:bg-(--color-surface-dark) border border-(--color-border)",
                        vec![
                            ParityNode::text(
                                "Dark",
                                "text-xs font-semibold text-(--color-fg)",
                            ),
                        ],
                    )),
                },
            ],
        )
    };

    ParityFixture::standard(
        "page_62_theme_variables",
        "Theme Variables (`@theme` / `IssTheme` / Live `(--*)` & `var(--*, fallback)`)",
        98.5,
        ParityNode::ScopedTheme {
            mode: IssThemeMode::DATA_THEME_DARK,
            is_dark: None,
            child: Box::new(ParityNode::ThemeTokens {
                theme: cobalt,
                child: Box::new(ParityNode::row(
                    "w-full h-full p-3 gap-3 bg-zinc-950 items-stretch",
                    vec![
                        card("Cobalt", "Root"),
                        ParityNode::ThemeTokens {
                            theme: amber,
                            child: Box::new(card("Amber", "Scoped")),
                        },
                    ],
                )),
            }),
        },
    )
}
