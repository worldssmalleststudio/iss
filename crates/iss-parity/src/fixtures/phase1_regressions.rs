//! Phase 1 ISS v0.4 visual parity regression fixtures (a)-(d):
//! - (a) First-class `clip-path` diagonal polygon + backdrop-blur + shadow + circular badge clip
//! - (b) Non-commutative ordered `backdrop-filter` (`invert>sepia>hue>blur` & `brightness>contrast>blur`)
//! - (c) Multi-layer `background-image` + `repeating-linear-gradient` barcode + 4-stop scroll-fade `mask-[...]`
//! - (d) Unified `cosmic-text 0.15` typography (`11px` pill + `"FIELD DISPATCH"` + `84px` `"09"` `tabular-nums`)

use super::{ParityFixture, ParityNode};

/// Regression (a): `[clip-path:polygon(0_0,68%_0,46%_100%,0_100%)]` with `backdrop-blur-md shadow-xl`
/// plus circular badge `[clip-path:circle(50%_at_50%_50%)]` and rounded `inset(...)`.
pub fn phase1_a_clip_path() -> ParityFixture {
    ParityFixture::standard(
        "phase1_a_clip_path",
        "Phase 1 (a): Clip-Path Diagonal Polygon + Backdrop Blur + Circular Badge",
        95.0,
        ParityNode::row(
            "w-full h-full p-4 gap-4 bg-zinc-950 items-stretch",
            vec![
                // Left: Diagonal polygon banner over vibrant multi-color backdrop with backdrop-blur-md & shadow-xl
                ParityNode::stack(
                    "flex-1 h-full relative rounded-xl overflow-hidden bg-zinc-900",
                    vec![
                        // Vibrant colorful background behind the clipped glass polygon
                        ParityNode::grid(
                            "w-full h-full grid-cols-2 grid-rows-2",
                            vec![
                                ParityNode::empty_box("w-full h-full bg-rose-500"),
                                ParityNode::empty_box("w-full h-full bg-sky-500"),
                                ParityNode::empty_box("w-full h-full bg-amber-400"),
                                ParityNode::empty_box("w-full h-full bg-emerald-500"),
                            ],
                        ),
                        // Diagonal polygon overlay with backdrop-blur-md + shadow-xl + translucent white surface
                        ParityNode::box_with(
                            "absolute inset-0 bg-white/20 backdrop-blur-md shadow-xl [clip-path:polygon(0_0,68%_0,46%_100%,0_100%)] p-4 flex items-end",
                            ParityNode::text("POLYGON", "text-sm font-bold text-white tracking-wider"),
                        ),
                    ],
                ),
                // Right: Circular badge clip + inset rounded clip
                ParityNode::col(
                    "w-[168px] h-full gap-3 items-center justify-center bg-zinc-900 rounded-xl p-3 border border-zinc-800",
                    vec![
                        ParityNode::box_with(
                            "w-[116px] h-[116px] bg-linear-to-br from-rose-500 to-indigo-600 [clip-path:circle(50%_at_50%_50%)] flex items-center justify-center",
                            ParityNode::text("BADGE", "text-xs font-bold text-white tracking-wider"),
                        ),
                        ParityNode::empty_box(
                            "w-[136px] h-[72px] bg-linear-to-r from-emerald-400 to-sky-500 [clip-path:inset(8px_round_14px)]",
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Regression (b): Non-commutative ordered `backdrop-filter` chains + Chromium-parity 3*sigma blur:
/// - Top: `[backdrop-filter:invert(90%)_sepia(85%)_hue-rotate(150deg)_blur(4px)]`
/// - Bottom: `[backdrop-filter:brightness(145%)_contrast(160%)_blur(6px)]`
pub fn phase1_b_backdrop_filter() -> ParityFixture {
    ParityFixture::standard(
        "phase1_b_backdrop_filter",
        "Phase 1 (b): Ordered Backdrop-Filter Chains & 3*sigma Blur",
        95.0,
        ParityNode::col(
            "w-full h-full p-4 gap-4 bg-zinc-950 items-stretch",
            vec![
                // Top stage: invert(90%) sepia(85%) hue-rotate(150deg) blur(4px)
                ParityNode::stack(
                    "w-full flex-1 relative rounded-xl overflow-hidden bg-zinc-900",
                    vec![
                        ParityNode::row(
                            "w-full h-full items-stretch",
                            vec![
                                ParityNode::empty_box("flex-1 h-full bg-rose-600"),
                                ParityNode::empty_box("flex-1 h-full bg-amber-400"),
                                ParityNode::empty_box("flex-1 h-full bg-emerald-500"),
                                ParityNode::empty_box("flex-1 h-full bg-sky-500"),
                                ParityNode::empty_box("flex-1 h-full bg-indigo-600"),
                            ],
                        ),
                        ParityNode::empty_box(
                            "absolute top-4 left-8 right-8 bottom-4 rounded-xl border border-white/25 [backdrop-filter:invert(90%)_sepia(85%)_hue-rotate(150deg)_blur(4px)]",
                        ),
                    ],
                ),
                // Bottom stage: brightness(145%) contrast(160%) blur(6px)
                ParityNode::stack(
                    "w-full flex-1 relative rounded-xl overflow-hidden bg-zinc-900",
                    vec![
                        ParityNode::row(
                            "w-full h-full items-stretch",
                            vec![
                                ParityNode::empty_box("flex-1 h-full bg-slate-800"),
                                ParityNode::empty_box("flex-1 h-full bg-orange-500"),
                                ParityNode::empty_box("flex-1 h-full bg-teal-400"),
                                ParityNode::empty_box("flex-1 h-full bg-fuchsia-600"),
                                ParityNode::empty_box("flex-1 h-full bg-zinc-200"),
                            ],
                        ),
                        ParityNode::empty_box(
                            "absolute top-4 left-8 right-8 bottom-4 rounded-xl border border-white/25 [backdrop-filter:brightness(145%)_contrast(160%)_blur(6px)]",
                        ),
                    ],
                ),
            ],
        ),
    )
}

/// Regression (c): Multi-layer `bg-[radial-gradient(...),linear-gradient(...)]`, repeating
/// barcode `bg-[repeating-linear-gradient(...)]`, and 4-stop scroll-fade `mask-[...]`.
pub fn phase1_c_bg_and_mask() -> ParityFixture {
    ParityFixture::standard(
        "phase1_c_bg_and_mask",
        "Phase 1 (c): Multi-Layer Gradient, Repeating Barcode, and 4-Stop Fade Mask",
        95.0,
        ParityNode::row(
            "w-full h-full p-4 gap-3 bg-zinc-950 items-stretch",
            vec![
                // Left column: Multi-layer radial+linear gradient + repeating barcode below
                ParityNode::col(
                    "flex-1 h-full gap-3 items-stretch",
                    vec![
                        ParityNode::empty_box(
                            "w-full flex-1 rounded-xl border border-white/10 bg-[radial-gradient(circle_at_25%_25%,rgba(244,63,94,0.85),transparent_60%),linear-gradient(135deg,#0f172a,#1e3a8a)]",
                        ),
                        ParityNode::empty_box(
                            "w-full h-[88px] rounded-xl border border-white/10 bg-zinc-900 bg-[repeating-linear-gradient(90deg,#f8fafc_0px_4px,transparent_4px_10px)]",
                        ),
                    ],
                ),
                // Right column: 4-stop vertical scroll-fade mask preserving full opaque middle band
                ParityNode::box_with(
                    "w-[164px] h-full rounded-xl bg-zinc-900 border border-zinc-800 p-2",
                    ParityNode::col(
                        "w-full h-full gap-2 mask-[linear-gradient(transparent,black_10%,black_90%,transparent)]",
                        vec![
                            ParityNode::empty_box("w-full flex-1 rounded bg-emerald-400"),
                            ParityNode::empty_box("w-full flex-1 rounded bg-sky-400"),
                            ParityNode::empty_box("w-full flex-1 rounded bg-indigo-400"),
                            ParityNode::empty_box("w-full flex-1 rounded bg-rose-400"),
                            ParityNode::empty_box("w-full flex-1 rounded bg-amber-400"),
                        ],
                    ),
                ),
            ],
        ),
    )
}

/// Regression (d): Unified `cosmic-text 0.15` typography:
/// - `11px` pill (`text-[11px] font-semibold tracking-wider`) with `"FIELD DISPATCH"` (Preflight 1.5 lh + GPOS kerning)
/// - `10px` pill (`text-[10px] font-semibold tracking-wider`)
/// - `84px` display numeral `"09"` (`text-[84px] leading-none tracking-tighter tabular-nums font-bold`)
pub fn phase1_d_typography() -> ParityFixture {
    ParityFixture::standard(
        "phase1_d_typography",
        "Phase 1 (d): Preflight 1.5 Pill Heights, GPOS Tracking, and 84px Tabular Numerals",
        95.0,
        ParityNode::col(
            "w-full h-full p-5 gap-5 bg-zinc-950 items-start justify-center",
            vec![
                ParityNode::row(
                    "gap-3 items-center",
                    vec![
                        ParityNode::box_with(
                            "px-3 py-1 rounded-full bg-indigo-600",
                            ParityNode::text(
                                "FIELD DISPATCH",
                                "text-[11px] font-semibold tracking-wider text-white",
                            ),
                        ),
                        ParityNode::box_with(
                            "px-2.5 py-0.5 rounded-full bg-zinc-800 border border-zinc-700",
                            ParityNode::text(
                                "TELEMETRY 09",
                                "text-[10px] font-semibold tracking-wider text-zinc-200",
                            ),
                        ),
                    ],
                ),
                ParityNode::row(
                    "gap-6 items-baseline",
                    vec![
                        ParityNode::text(
                            "09",
                            "text-[84px] leading-none tracking-tighter tabular-nums font-bold text-white",
                        ),
                        ParityNode::text(
                            "11",
                            "text-[84px] leading-none tracking-tighter tabular-nums font-bold text-sky-400",
                        ),
                        ParityNode::text(
                            "88",
                            "text-[84px] leading-none tracking-tighter tabular-nums font-bold text-emerald-400",
                        ),
                    ],
                ),
                ParityNode::text(
                    "PHASE ONE TYPOGRAPHY PARITY",
                    "text-xl font-bold tracking-tight text-zinc-300",
                ),
            ],
        ),
    )
}
