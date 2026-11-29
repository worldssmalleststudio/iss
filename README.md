# ISS — Iced Style Sheet

One unified **`IssStyle` IR** for **Iced 0.13** with two zero-duplication, tree-shakeable entrypoints:

1. **Tailwind surface** (AI + Tailwind devs): `widget.tw(tw!("p-4 bg-zinc-900 rounded-xl hover:bg-zinc-800"))` and dynamic `widget.tw("...")`.
2. **Typed Rust surface** (Rust purists wanting full `rust-analyzer` autocomplete & zero strings): `IssStyle::new().p(4).bg(palette::ZINC_900).rounded_xl().hover(|s| s.bg(palette::ZINC_800))`, passable straight into `.tw(style)` via `IntoIss` and available through clean separate preludes (`iss::typed::*` / `iss::short::*`) so unused surfaces tree-shake to 0 bytes with `lto = "thin"`.

`tw!("...")` parses and validates every class at compile time and expands directly into the exact same `IssStyle` struct literal as the typed builders—guaranteeing **100.00% bit-for-bit behavioral and visual identity** across both surfaces in the 1:1 HTML-vs-Iced parity harness.

## Workspace Crates

| Crate | Purpose |
| :--- | :--- |
| `crates/iss-core` | Zero-dependency unified `IssStyle` IR, Tailwind CSS v4 utility parser, typed Rust fluent builders (`IssStyle::new()...`), full 22×11 official `palette::*` constants, and exact inline CSS emitter (`IssStyle::to_inline_css()`). |
| `crates/iss-macros` | Zero-dependency compile-time `tw!("...")` proc-macro expanding directly into `const`-constructible `IssStyle` values or crisp `compile_error!` diagnostics. |
| `crates/iss` | Iced 0.13 (`wgpu` + `tiny-skia`) integration exporting `tw!`, `IssStyle`, `palette`, `IntoIss`, `TwExt::tw`, widget constructors (`box_tw`, `row_tw`, `col_tw`, `text_tw`, `button_tw`, `input_tw`), and optional preludes `iss::typed::*` / `iss::short::*`. |
| `crates/iss-parity` | Automated 1:1 HTML (headless Chromium) vs Iced (`iced_tiny_skia`) offscreen pixel parity harness covering Tailwind CSS v4 Docs Pages 1–6 plus bit-identical typed-vs-`tw!()` verification. |

## Quick Examples

### Tailwind Surface (`tw!()` + `.tw()`)

```rust
use iss::{button_tw, col_tw, row_tw, text_tw, tw};

let card = col_tw(
    [row_tw(
        [
            text_tw("WSS Vault", tw!("text-base font-bold text-white")).into(),
            button_tw(
                text_tw("Unlock", tw!("text-sm font-bold text-[#141416]")),
                tw!("px-4 py-2 bg-[#F5E027] hover:bg-yellow-300 rounded-lg"),
            )
            .on_press(Message::Unlock)
            .into(),
        ],
        tw!("w-full items-center justify-between gap-3"),
    )],
    tw!("w-full p-5 gap-4 bg-[#141416] border border-[#27272A] rounded-2xl shadow-lg"),
);
```

### Typed Rust Builder Surface (`iss::typed::*` / `iss::short::*`)

```rust
use iss::typed::*;

let card_style = IssStyle::new()
    .p(4)
    .bg(palette::ZINC_900)
    .rounded_xl()
    .hover(|s| s.bg(palette::ZINC_800));

let view = iced::widget::text("Zero strings, full autocomplete").tw(card_style);
```

## 1:1 HTML-vs-Iced Parity

See [PARITY.md](PARITY.md) for the full 6-page pixel comparison report (**99.21%** overall mean parity across Spacing, Sizing, Flexbox, Backgrounds & Colors, Borders & Radius, and the WSS Mini Card component, plus **100.00%** bit-for-bit identity between the typed Rust builder surface and `tw!()`).

## License

MIT — Copyright (c) 2026 World's Smallest Studio.
