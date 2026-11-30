//! Milestone 18 Core Concepts Part 2 parity fixtures (Pages 57-59):
//! - `page_57_pseudo_elements`: real rendered `before:`/`after:` (absolute accent bar & in-flow
//!   prefixes/badges), `placeholder:` & `selection:` on styled inputs, `marker:` colored disc and
//!   decimal lists, and `first-line:`/`first-letter:` drop-cap typography.
//! - `page_58_aria_data_form_states`: `aria-expanded`, `aria-selected`, arbitrary `aria-[sort=ascending]`,
//!   `data-[active]`, `data-[state=open]`, `group-data-[active]`, `group-aria-expanded`,
//!   `peer-data-[error]`, and form states (`checked`, `invalid`, `required`, `focus-within`, `open`, `read-only`).
//! - `page_59_rtl_ltr_media_prefs`: side-by-side `dir="ltr"` vs `dir="rtl"` cards proving `rtl:`/`ltr:`
//!   variants AND real logical flipping (`ps-6 pe-2`, `ms-4`, `rounded-s-xl`, `border-s-4`,
//!   `text-start`/`text-end`, `flex-row`), plus `motion-reduce:animate-none`, `contrast-more:border-2`,
//!   and `portrait:`/`landscape:`.

use iss::{IssContrast, IssDirection, IssNodeState};
use super::{ParityFixture, ParityNode};

/// Page 57: Real rendered pseudo-elements (`before:`, `after:`, `placeholder:`, `marker:`,
/// `selection:`, `first-line:`, `first-letter:`).
pub fn page_57_pseudo_elements() -> ParityFixture {
    ParityFixture::standard(
        "page_57_pseudo_elements",
        "Page 57: Pseudo-Elements (before/after, placeholder, marker, selection, first-line/first-letter)",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Real rendered `before:` & `after:` (absolute accent bar + in-flow prefix/badge)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Before / After", "text-xs font-semibold text-zinc-400"),
                        ParityNode::box_with(
                            "relative w-full pl-3.5 pr-2.5 py-1.5 bg-zinc-950 border border-zinc-800 rounded-lg overflow-hidden before:content-[''] before:absolute before:inset-y-0 before:left-0 before:w-1 before:bg-sky-500 before:rounded-l-lg",
                            ParityNode::text("Accent Bar", "text-xs font-semibold text-zinc-100"),
                        ),
                        ParityNode::box_with(
                            "w-full px-2.5 py-1.5 bg-zinc-950 border border-zinc-800 rounded-lg items-center gap-2 before:content-['+'] before:text-amber-400 before:text-xs before:font-bold after:content-['NEW'] after:text-xs after:font-bold after:text-emerald-400",
                            ParityNode::text("Featured", "text-xs font-semibold text-white"),
                        ),
                    ],
                ),
                // Q2: `placeholder:` & `selection:` on styled inputs
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Placeholder", "text-xs font-semibold text-zinc-400"),
                        ParityNode::native_text_input(
                            "Search...",
                            "",
                            "w-full px-2.5 py-1.5 bg-zinc-950 border border-zinc-700 rounded-lg text-xs text-white placeholder:text-sky-400 selection:bg-fuchsia-500",
                        ),
                        ParityNode::native_text_input(
                            "Email...",
                            "",
                            "w-full px-2.5 py-1.5 bg-zinc-950 border border-zinc-700 rounded-lg text-xs text-white placeholder:text-amber-300",
                        ),
                    ],
                ),
                // Q3: `marker:` on disc & decimal lists
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Markers", "text-xs font-semibold text-zinc-400"),
                        ParityNode::list(
                            "list-disc pl-5 gap-1 text-xs text-zinc-200 marker:text-sky-400",
                            vec![
                                ParityNode::list_item("Alpha", "text-xs text-zinc-200"),
                                ParityNode::list_item("Beta", "text-xs text-zinc-200"),
                            ],
                        ),
                        ParityNode::list(
                            "list-decimal pl-5 gap-1 text-xs text-zinc-200 marker:text-emerald-400 marker:font-bold",
                            vec![
                                ParityNode::list_item("First", "text-xs text-zinc-200"),
                                ParityNode::list_item("Second", "text-xs text-zinc-200"),
                            ],
                        ),
                    ],
                ),
                // Q4: `first-line:` & `first-letter:` drop-cap editorial card
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Drop Cap", "text-xs font-semibold text-zinc-400"),
                        ParityNode::text(
                            "Editorial lead wraps around the drop cap cleanly.",
                            "w-full text-xs leading-4 text-zinc-300 first-line:uppercase first-line:text-white first-letter:text-3xl first-letter:leading-none first-letter:font-bold first-letter:text-sky-400 first-letter:mr-2 first-letter:float-left",
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 58: ARIA attributes, data attributes, group/peer ARIA/data combinators, and form states.
pub fn page_58_aria_data_form_states() -> ParityFixture {
    ParityFixture::standard(
        "page_58_aria_data_form_states",
        "Page 58: ARIA, Data Attributes, Group/Peer Combinators & Form States",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-3 bg-zinc-950 items-stretch",
            vec![
                // Q1: ARIA built-in & arbitrary `aria-[...]`
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("ARIA", "text-xs font-semibold text-zinc-400"),
                        ParityNode::stateful_box(
                            "w-full px-2.5 py-1 rounded-md bg-zinc-800 border border-zinc-700 aria-expanded:bg-sky-700 aria-expanded:border-sky-400",
                            IssNodeState::new().aria_expanded(),
                            ParityNode::text("Expand", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::stateful_box(
                            "w-full px-2.5 py-1 rounded-md bg-zinc-800 border border-zinc-700 aria-selected:bg-emerald-700 aria-selected:border-emerald-400",
                            IssNodeState::new().aria_selected(),
                            ParityNode::text("Select", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::stateful_box(
                            "w-full px-2.5 py-1 rounded-md bg-zinc-800 border border-zinc-700 aria-[sort=ascending]:bg-indigo-700 aria-[sort=ascending]:border-indigo-400",
                            IssNodeState::new().with_aria("sort", "ascending"),
                            ParityNode::text("Sort", "text-xs font-semibold text-white"),
                        ),
                    ],
                ),
                // Q2: Data attributes (boolean presence + exact value + quoted value)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Data", "text-xs font-semibold text-zinc-400"),
                        ParityNode::stateful_box(
                            "w-full px-2.5 py-1 rounded-md bg-zinc-800 border border-zinc-700 data-[active]:bg-emerald-700 data-[active]:border-emerald-400",
                            IssNodeState::new().with_data_flag("active"),
                            ParityNode::text("Active", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::stateful_box(
                            "w-full px-2.5 py-1 rounded-md bg-zinc-800 border border-zinc-700 data-[state=open]:bg-sky-700 data-[state=open]:border-sky-400",
                            IssNodeState::new().with_data("state", "open"),
                            ParityNode::text("Open", "text-xs font-semibold text-white"),
                        ),
                        ParityNode::stateful_box(
                            "w-full px-2.5 py-1 rounded-md bg-zinc-800 border border-zinc-700 data-[size=\"lg\"]:bg-amber-700 data-[size=\"lg\"]:border-amber-400",
                            IssNodeState::new().with_data("size", "lg"),
                            ParityNode::text("Large", "text-xs font-semibold text-white"),
                        ),
                    ],
                ),
                // Q3: Group & Peer ARIA/Data combinators
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Group", "text-xs font-semibold text-zinc-400"),
                        ParityNode::stateful_row(
                            "group w-full p-2 gap-2 items-center justify-between bg-zinc-950 border border-zinc-800 rounded-lg",
                            IssNodeState::new().with_data_flag("active").aria_expanded(),
                            vec![
                                ParityNode::text(
                                    "Menu",
                                    "text-xs font-semibold text-zinc-400 group-aria-expanded:text-white",
                                ),
                                ParityNode::box_with(
                                    "px-2 py-0.5 rounded-md bg-zinc-800 group-data-[active]:bg-sky-600",
                                    ParityNode::text("OPEN", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                        ParityNode::row(
                            "w-full gap-2 items-center",
                            vec![
                                ParityNode::stateful_empty_box(
                                    "peer w-4 h-4 rounded-sm bg-rose-500",
                                    IssNodeState::new().with_data_flag("error"),
                                ),
                                ParityNode::box_with(
                                    "flex-1 px-2 py-1 rounded-md bg-zinc-800 peer-data-[error]:bg-rose-700",
                                    ParityNode::text("Error", "text-xs font-semibold text-white"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Form states (`checked`, `invalid`, `required`, `focus-within`, `open`, `read-only`)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Forms", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full gap-1.5",
                            vec![
                                ParityNode::stateful_box(
                                    "flex-1 px-2 py-1 rounded-md bg-zinc-800 border border-zinc-700 checked:bg-emerald-700 checked:border-emerald-400",
                                    IssNodeState::new().checked(),
                                    ParityNode::text("Checked", "text-xs font-semibold text-white"),
                                ),
                                ParityNode::stateful_box(
                                    "flex-1 px-2 py-1 rounded-md bg-zinc-800 border border-zinc-700 invalid:bg-rose-900 invalid:border-rose-500",
                                    IssNodeState::new().invalid(),
                                    ParityNode::text("Invalid", "text-xs font-semibold text-white"),
                                ),
                            ],
                        ),
                        ParityNode::row(
                            "w-full gap-1.5",
                            vec![
                                ParityNode::stateful_box(
                                    "flex-1 px-2 py-1 rounded-md bg-zinc-800 border border-zinc-700 required:border-amber-400 focus-within:bg-sky-900",
                                    IssNodeState::new().required().focus_within(),
                                    ParityNode::text("Req", "text-xs font-semibold text-white"),
                                ),
                                ParityNode::stateful_box(
                                    "flex-1 px-2 py-1 rounded-md bg-zinc-800 border border-zinc-700 open:bg-indigo-800 open:border-indigo-400",
                                    IssNodeState::new().open(),
                                    ParityNode::text("Open", "text-xs font-semibold text-white"),
                                ),
                            ],
                        ),
                        ParityNode::stateful_box(
                            "w-full px-2 py-1 rounded-md bg-zinc-950 border border-zinc-700 read-only:bg-zinc-800 read-only:border-zinc-500",
                            IssNodeState::new().read_only(),
                            ParityNode::text("Read-Only", "text-xs font-medium text-zinc-300"),
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 59: Side-by-side `dir="ltr"` vs `dir="rtl"` logical flipping + media preferences.
pub fn page_59_rtl_ltr_media_prefs() -> ParityFixture {
    let logical_card = |label: &'static str| {
        ParityNode::col(
            "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
            vec![
                ParityNode::text(label, "w-full text-xs font-semibold text-zinc-400 text-start"),
                // Logical padding, border-start, rounded-start, rtl:/ltr: bg
                ParityNode::box_with(
                    "w-full ps-6 pe-2 py-1.5 border-s-4 border-s-sky-500 rounded-s-lg ltr:bg-zinc-800 rtl:bg-indigo-800",
                    ParityNode::text(
                        "Start",
                        "w-full text-xs font-semibold text-white text-start",
                    ),
                ),
                // Logical flex-row horizontal flow + ms-4
                ParityNode::row(
                    "w-full flex-row gap-1.5 items-center",
                    vec![
                        ParityNode::box_with(
                            "px-2 py-1 rounded-md bg-sky-600",
                            ParityNode::text("1", "text-xs font-bold text-white"),
                        ),
                        ParityNode::box_with(
                            "px-2 py-1 rounded-md bg-emerald-600 ms-4",
                            ParityNode::text("2", "text-xs font-bold text-white"),
                        ),
                        ParityNode::box_with(
                            "px-2 py-1 rounded-md bg-amber-600",
                            ParityNode::text("3", "text-xs font-bold text-white"),
                        ),
                    ],
                ),
                // text-end logical alignment
                ParityNode::text(
                    "End",
                    "w-full text-xs font-medium text-sky-300 text-end",
                ),
            ],
        )
    };

    ParityFixture::standard(
        "page_59_rtl_ltr_media_prefs",
        "Page 59: RTL/LTR Directionality, Logical Flipping & Media Preferences",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-2.5 bg-zinc-950",
            vec![
                // Top half: side-by-side LTR vs RTL logical cards
                ParityNode::grid(
                    "w-full flex-1 grid-cols-2 gap-2.5 items-stretch",
                    vec![
                        ParityNode::dir_scope(IssDirection::Ltr, logical_card("LTR Flow")),
                        ParityNode::dir_scope(IssDirection::Rtl, logical_card("RTL Flipped")),
                    ],
                ),
                // Bottom half: Media preference variants (motion-reduce, contrast-more, portrait/landscape)
                ParityNode::grid(
                    "w-full grid-cols-2 gap-2.5 items-stretch",
                    vec![
                        ParityNode::media_scope(
                            360.0,
                            640.0,
                            true,
                            IssContrast::More,
                            false,
                            ParityNode::col(
                                "w-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-700 contrast-more:border-2 contrast-more:border-white rounded-xl",
                                vec![
                                    ParityNode::text(
                                        "Motion + Contrast",
                                        "text-xs font-semibold text-white",
                                    ),
                                    ParityNode::row(
                                        "w-full gap-2 items-center",
                                        vec![
                                            ParityNode::animated_box(
                                                "w-6 h-6 rounded-md bg-sky-500 animate-pulse motion-reduce:animate-none",
                                                1.0,
                                                None,
                                            ),
                                            ParityNode::box_with(
                                                "px-2 py-1 rounded-md bg-zinc-800 portrait:bg-violet-700 landscape:bg-emerald-700",
                                                ParityNode::text("Portrait", "text-xs font-bold text-white"),
                                            ),
                                        ],
                                    ),
                                ],
                            ),
                        ),
                        ParityNode::media_scope(
                            640.0,
                            360.0,
                            false,
                            IssContrast::NoPreference,
                            true,
                            ParityNode::col(
                                "w-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-700 forced-colors:border-sky-400 rounded-xl",
                                vec![
                                    ParityNode::text(
                                        "Forced Colors",
                                        "text-xs font-semibold text-white",
                                    ),
                                    ParityNode::row(
                                        "w-full gap-2 items-center",
                                        vec![
                                            ParityNode::animated_box(
                                                "w-6 h-6 rounded-md bg-sky-500 animate-pulse motion-reduce:animate-none",
                                                1.0,
                                                None,
                                            ),
                                            ParityNode::box_with(
                                                "px-2 py-1 rounded-md bg-zinc-800 portrait:bg-violet-700 landscape:bg-emerald-700",
                                                ParityNode::text("Landscape", "text-xs font-bold text-white"),
                                            ),
                                        ],
                                    ),
                                ],
                            ),
                        ),
                    ],
                ),
            ],
        ),
    )
}
