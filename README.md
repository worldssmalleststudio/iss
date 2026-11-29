# ISS — Iced Style Sheet

One canonical **Tailwind CSS v4** utility styling engine for **Iced 0.13**.

## Golden Design Law

- **One and only one API:** Pure Tailwind CSS v4 utility classes via compile-time `tw!("...")` and `.tw(...)`.
- **Zero runtime parsing** with `tw!("...")`: every class is parsed and validated at compile time into a static, zero-cost `IssStyle`, emitting an exact `compile_error!` on unknown classes or invalid syntax.
- **Unified grammar:** `.tw("...")` accepts dynamic `&str` strings through `IntoIss` using the exact same single Tailwind v4 parser.
- **MIT-licensed**, `lto = "thin"`, compatible with dual `wgpu` + `tiny-skia` Iced 0.13 renderers.

## Workspace Crates

| Crate | Purpose |
| :--- | :--- |
| `crates/iss-core` | Zero-dependency Tailwind CSS v4 utility parser, full 22×11 official color palette, `/opacity` & arbitrary `[...]` support, and exact inline CSS emitter (`IssStyle::to_inline_css()`). |
| `crates/iss-macros` | Zero-dependency compile-time `tw!("...")` proc-macro emitting `const`-constructible `IssStyle` literals or crisp `compile_error!` diagnostics. |
| `crates/iss` | Iced 0.13 integration exporting `tw!`, `IssStyle`, `IntoIss`, `TwExt::tw`, and constructors `box_tw`, `row_tw`, `col_tw`, `text_tw`, `button_tw`, `input_tw`. |
| `crates/iss-parity` | Automated 1:1 HTML (headless Chromium) vs Iced (`iced_tiny_skia`) offscreen pixel parity harness covering Tailwind CSS v4 Docs Pages 1–6. |

## Quick Example

```rust
use iss::{button_tw, col_tw, row_tw, text_tw, tw, TwExt};

let card = col_tw(
    [
        row_tw(
            [
                text_tw("WSS Vault", tw!("text-base font-bold text-white")).into(),
                button_tw(
                    text_tw("Unlock", tw!("text-sm font-bold text-[#141416]")),
                    tw!("px-4 py-2 bg-[#F5E027] hover:bg-yellow-300 active:bg-yellow-500 rounded-lg"),
                )
                .on_press(Message::Unlock)
                .into(),
            ],
            tw!("w-full items-center justify-between gap-3"),
        ),
    ],
    tw!("w-full p-5 gap-4 bg-[#141416] border border-[#27272A] rounded-2xl shadow-lg"),
);
```

## 1:1 HTML-vs-Iced Parity

See [PARITY.md](PARITY.md) for the full 6-page pixel comparison report (99.21% overall mean parity across Spacing, Sizing, Flexbox, Backgrounds & Colors, Borders & Radius, and the WSS Mini Card component).

## License

MIT — Copyright (c) 2026 World's Smallest Studio.
