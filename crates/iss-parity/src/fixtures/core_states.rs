//! Milestone 17 Core Concepts Part 1 parity fixtures (Pages 54-56):
//! - `page_54_structural_nth_child_star`: `first`, `last`, `only`, `odd`, `even`, `nth-2`,
//!   `nth-[3n+1]`, `nth-last-1`, `empty`, `not-last`, `not-first`, `*:*`, and `**:*`.
//! - `page_55_group_peer_relational`: `group`/`group-hover:*`, nested named `group/outer` +
//!   `group/card` isolation, `peer`/`peer-checked:*`/`peer-invalid:*`, named `peer/toggle`,
//!   `has-checked:*`, and `in-focus:*`.
//! - `page_56_native_tw_ergonomics`: native Iced `.tw(...)` ergonomics on `button`, `text`,
//!   `container`, `checkbox`, and `text_input`.

use iss::IssNodeState;
use super::{ParityFixture, ParityNode};

/// Page 54: Structural pseudo-classes (`first`, `last`, `only`, `odd`, `even`, `nth-*`,
/// `nth-last-*`, `empty`, `not-first`, `not-last`), direct-child `*:*`, and descendant `**:*`.
pub fn page_54_structural_nth_child_star() -> ParityFixture {
    ParityFixture::standard(
        "page_54_structural_nth_child_star",
        "Page 54: Structural Pseudo-Classes, nth-*, not-*, Direct-Child *:* & Descendant **:*",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Striped list with first/last/odd/even/not-last/not-first
                ParityNode::col(
                    "w-full h-full p-2.5 gap-1.5 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Striped List", "text-xs font-semibold text-zinc-400"),
                        ParityNode::col(
                            "w-full",
                            vec![
                                ParityNode::box_with(
                                    "w-full px-2.5 py-1 first:rounded-t-lg last:rounded-b-lg odd:bg-zinc-800 even:bg-zinc-950 not-last:border-b border-zinc-700 not-first:mt-2",
                                    ParityNode::text("Alpha", "text-xs font-medium text-zinc-100"),
                                ),
                                ParityNode::box_with(
                                    "w-full px-2.5 py-1 first:rounded-t-lg last:rounded-b-lg odd:bg-zinc-800 even:bg-zinc-950 not-last:border-b border-zinc-700 not-first:mt-2",
                                    ParityNode::text("Beta", "text-xs font-medium text-zinc-100"),
                                ),
                                ParityNode::box_with(
                                    "w-full px-2.5 py-1 first:rounded-t-lg last:rounded-b-lg odd:bg-zinc-800 even:bg-zinc-950 not-last:border-b border-zinc-700 not-first:mt-2",
                                    ParityNode::text("Gamma", "text-xs font-medium text-zinc-100"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: nth-2, nth-[3n+1], nth-last-1, only, empty
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Nth / Only / Empty", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full gap-1.5 items-center",
                            vec![
                                ParityNode::box_with(
                                    "w-8 h-7 rounded-md bg-zinc-800 items-center justify-center nth-[3n+1]:bg-emerald-600 nth-2:bg-sky-600 nth-last-1:bg-rose-600",
                                    ParityNode::text("1", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-8 h-7 rounded-md bg-zinc-800 items-center justify-center nth-[3n+1]:bg-emerald-600 nth-2:bg-sky-600 nth-last-1:bg-rose-600",
                                    ParityNode::text("2", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-8 h-7 rounded-md bg-zinc-800 items-center justify-center nth-[3n+1]:bg-emerald-600 nth-2:bg-sky-600 nth-last-1:bg-rose-600",
                                    ParityNode::text("3", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-8 h-7 rounded-md bg-zinc-800 items-center justify-center nth-[3n+1]:bg-emerald-600 nth-2:bg-sky-600 nth-last-1:bg-rose-600",
                                    ParityNode::text("4", "text-xs font-bold text-white"),
                                ),
                                ParityNode::box_with(
                                    "w-8 h-7 rounded-md bg-zinc-800 items-center justify-center nth-[3n+1]:bg-emerald-600 nth-2:bg-sky-600 nth-last-1:bg-rose-600",
                                    ParityNode::text("5", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                        ParityNode::row(
                            "w-full gap-2 items-center",
                            vec![
                                ParityNode::row(
                                    "flex-1",
                                    vec![ParityNode::box_with(
                                        "w-full px-2 py-1 rounded-md bg-zinc-800 only:bg-amber-600 items-center justify-center",
                                        ParityNode::text("Only", "text-xs font-semibold text-white"),
                                    )],
                                ),
                                ParityNode::empty_box(
                                    "w-12 h-6 rounded-md bg-zinc-800 empty:bg-violet-600",
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: Tailwind v4 direct-child `*:*`
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Direct Children *:*", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full gap-1.5 items-center *:px-3 *:py-1.5 *:rounded-md *:bg-zinc-800",
                            vec![
                                ParityNode::box_with(
                                    "",
                                    ParityNode::text("One", "text-xs font-semibold text-zinc-100"),
                                ),
                                ParityNode::box_with(
                                    "bg-sky-600",
                                    ParityNode::text("Two", "text-xs font-semibold text-white"),
                                ),
                                ParityNode::box_with(
                                    "",
                                    ParityNode::text("Three", "text-xs font-semibold text-zinc-100"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Tailwind v4 all-descendants `**:*`
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Descendants **:*", "text-xs font-semibold text-zinc-400"),
                        ParityNode::col(
                            "w-full p-2 gap-1.5 bg-zinc-950 border border-zinc-800 rounded-lg **:text-sky-300",
                            vec![
                                ParityNode::box_with(
                                    "w-full px-2 py-1 bg-zinc-900 rounded-md",
                                    ParityNode::text("Inherited Sky", "text-xs font-semibold"),
                                ),
                                ParityNode::box_with(
                                    "w-full px-2 py-1 bg-zinc-900 rounded-md",
                                    ParityNode::text("Local Override", "text-xs font-semibold text-amber-300"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 55: `group` / `group/<name>` isolation, `peer` / `peer/<name>` sibling states,
/// `has-checked:*`, and implicit ancestor `in-focus:*`.
pub fn page_55_group_peer_relational() -> ParityFixture {
    let hovered = IssNodeState::new().hovered();
    let checked = IssNodeState::new().checked();
    let invalid = IssNodeState::new().invalid();
    let focused = IssNodeState::new().focused();

    ParityFixture::standard(
        "page_55_group_peer_relational",
        "Page 55: Group/Named Group, Peer/Named Peer, Has & In Ancestor Variants",
        98.5,
        ParityNode::grid(
            "w-full h-full p-3 grid-cols-2 grid-rows-2 gap-2.5 bg-zinc-950 items-stretch",
            vec![
                // Q1: Unnamed `group` + `group-hover:*` (hovered vs idle)
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Group", "text-xs font-semibold text-zinc-400"),
                        ParityNode::stateful_row(
                            "group w-full p-2 gap-2 items-center justify-between bg-zinc-950 border border-zinc-800 rounded-lg",
                            hovered.clone(),
                            vec![
                                ParityNode::text(
                                    "Hover",
                                    "text-xs font-semibold text-zinc-400 group-hover:text-white",
                                ),
                                ParityNode::box_with(
                                    "px-2 py-0.5 rounded-md bg-zinc-800 group-hover:bg-sky-600",
                                    ParityNode::text("ON", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                        ParityNode::row(
                            "group w-full p-2 gap-2 items-center justify-between bg-zinc-950 border border-zinc-800 rounded-lg",
                            vec![
                                ParityNode::text(
                                    "Idle",
                                    "text-xs font-semibold text-zinc-400 group-hover:text-white",
                                ),
                                ParityNode::box_with(
                                    "px-2 py-0.5 rounded-md bg-zinc-800 group-hover:bg-sky-600",
                                    ParityNode::text("OFF", "text-xs font-bold text-zinc-300"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q2: Named `group/card` nested inside hovered `group/outer` (proving isolation)
                ParityNode::stateful_col(
                    "group/outer w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    hovered.clone(),
                    vec![
                        ParityNode::text("Named Group", "text-xs font-semibold text-zinc-400"),
                        // Inner group/card NOT hovered -> only group-hover/outer fires
                        ParityNode::row(
                            "group/card w-full p-2 gap-2 items-center justify-between bg-zinc-950 border border-zinc-800 group-hover/outer:border-amber-400 rounded-lg",
                            vec![
                                ParityNode::text("Outer", "text-xs font-medium text-zinc-200"),
                                ParityNode::box_with(
                                    "w-8 h-4 rounded-sm bg-zinc-700 group-hover/card:bg-emerald-500",
                                    ParityNode::empty_box("w-0 h-0"),
                                ),
                            ],
                        ),
                        // Inner group/card IS hovered -> both outer + card fire
                        ParityNode::stateful_row(
                            "group/card w-full p-2 gap-2 items-center justify-between bg-zinc-950 border border-zinc-800 group-hover/outer:border-amber-400 rounded-lg",
                            hovered,
                            vec![
                                ParityNode::text("Card", "text-xs font-medium text-zinc-200"),
                                ParityNode::box_with(
                                    "w-8 h-4 rounded-sm bg-zinc-700 group-hover/card:bg-emerald-500",
                                    ParityNode::empty_box("w-0 h-0"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q3: `peer` (checked & invalid) + named `peer/toggle`
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Peer", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full gap-2 items-center",
                            vec![
                                ParityNode::stateful_empty_box(
                                    "peer w-4 h-4 rounded-sm bg-emerald-500",
                                    checked.clone(),
                                ),
                                ParityNode::box_with(
                                    "flex-1 px-2 py-1 rounded-md bg-zinc-800 peer-checked:bg-emerald-700",
                                    ParityNode::text("Checked", "text-xs font-semibold text-white"),
                                ),
                            ],
                        ),
                        ParityNode::row(
                            "w-full gap-2 items-center",
                            vec![
                                ParityNode::stateful_empty_box(
                                    "peer w-4 h-4 rounded-sm bg-rose-500",
                                    invalid,
                                ),
                                ParityNode::box_with(
                                    "flex-1 px-2 py-1 rounded-md bg-zinc-800 peer-invalid:bg-rose-700",
                                    ParityNode::text("Invalid", "text-xs font-semibold text-white"),
                                ),
                            ],
                        ),
                        ParityNode::row(
                            "w-full gap-2 items-center",
                            vec![
                                ParityNode::stateful_empty_box(
                                    "peer/toggle w-4 h-4 rounded-full bg-sky-500",
                                    checked.clone(),
                                ),
                                ParityNode::box_with(
                                    "flex-1 px-2 py-1 rounded-md bg-zinc-800 peer-checked/toggle:bg-sky-700",
                                    ParityNode::text("Toggle", "text-xs font-semibold text-white"),
                                ),
                            ],
                        ),
                    ],
                ),
                // Q4: Relational `has-checked:*` and implicit ancestor `in-focus:*`
                ParityNode::col(
                    "w-full h-full p-2.5 gap-2 bg-zinc-900 border border-zinc-800 rounded-xl",
                    vec![
                        ParityNode::text("Has / In", "text-xs font-semibold text-zinc-400"),
                        ParityNode::row(
                            "w-full p-2 gap-2 items-center rounded-lg border border-zinc-700 bg-zinc-950 has-checked:border-sky-400 has-checked:bg-sky-950",
                            vec![
                                ParityNode::stateful_empty_box(
                                    "w-4 h-4 rounded-sm bg-sky-500",
                                    checked,
                                ),
                                ParityNode::text("Has", "text-xs font-semibold text-sky-200"),
                            ],
                        ),
                        // Focused ancestor WITHOUT `group` marker -> `in-focus:*` triggers!
                        ParityNode::stateful_row(
                            "w-full p-2 gap-2 items-center justify-between rounded-lg bg-zinc-950 border border-zinc-800",
                            focused,
                            vec![
                                ParityNode::text("Focus", "text-xs font-medium text-zinc-300"),
                                ParityNode::box_with(
                                    "px-2 py-0.5 rounded-md bg-zinc-800 in-focus:bg-indigo-600",
                                    ParityNode::text("IN", "text-xs font-bold text-white"),
                                ),
                            ],
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Page 56: Native Iced `.tw(...)` ergonomics on `button`, `text`, `container`, `checkbox`, and `text_input`.
pub fn page_56_native_tw_ergonomics() -> ParityFixture {
    ParityFixture::standard(
        "page_56_native_tw_ergonomics",
        "Page 56: Native Iced .tw(...) Ergonomics (button, text, container, checkbox, text_input)",
        98.5,
        ParityNode::col(
            "w-full h-full p-3 gap-2.5 bg-zinc-950",
            vec![
                // Header card via native `container(...).tw(...)` + native `text(...).tw(...)`
                ParityNode::native_container(
                    "w-full p-3 bg-zinc-900 border border-zinc-800 rounded-xl",
                    ParityNode::row(
                        "w-full items-center justify-between",
                        vec![
                            ParityNode::col(
                                "gap-0.5",
                                vec![
                                    ParityNode::native_text(
                                        "Native .tw() Panel",
                                        "text-base font-bold text-white",
                                    ),
                                    ParityNode::native_text(
                                        "Direct Iced 0.13 widget styling",
                                        "text-xs font-medium text-zinc-400",
                                    ),
                                ],
                            ),
                            ParityNode::native_container(
                                "px-2.5 py-1 bg-emerald-500/20 border border-emerald-500/40 rounded-full",
                                ParityNode::native_text(
                                    "READY",
                                    "text-xs font-bold text-emerald-300",
                                ),
                            ),
                        ],
                    ),
                ),
                // Controls card: native `text_input(...).tw(...)` + native `checkbox(...).tw(...)`
                ParityNode::native_container(
                    "w-full p-3 bg-zinc-900 border border-zinc-800 rounded-xl",
                    ParityNode::col(
                        "w-full gap-2.5",
                        vec![
                            ParityNode::native_text_input(
                                "Workspace name",
                                "iss-engine",
                                "w-full px-3 py-1.5 bg-zinc-950 border border-zinc-700 rounded-lg text-xs text-zinc-100",
                            ),
                            ParityNode::row(
                                "w-full gap-4 items-center",
                                vec![
                                    ParityNode::native_checkbox(
                                        "Zero-copy fast path",
                                        true,
                                        "accent-sky-500 border-zinc-600 rounded-sm text-xs text-zinc-200 gap-2 scheme-dark",
                                    ),
                                    ParityNode::native_checkbox(
                                        "Debug borders",
                                        false,
                                        "accent-emerald-500 border-zinc-600 rounded-sm text-xs text-zinc-400 gap-2 scheme-dark",
                                    ),
                                ],
                            ),
                        ],
                    ),
                ),
                // Action footer: native `button(...).on_press(()).tw(...)`
                ParityNode::row(
                    "w-full gap-2.5 items-center justify-end",
                    vec![
                        ParityNode::native_button(
                            "px-3.5 py-2 bg-zinc-800 hover:bg-zinc-700 border border-zinc-700 rounded-lg text-zinc-200",
                            ParityNode::native_text("Cancel", "text-xs font-semibold text-zinc-200"),
                        ),
                        ParityNode::native_button(
                            "px-4 py-2 bg-sky-500 hover:bg-sky-400 active:bg-sky-600 rounded-lg text-white",
                            ParityNode::native_text("Save Changes", "text-xs font-semibold text-white"),
                        ),
                    ],
                ),
            ],
        ),
    )
}
