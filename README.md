<p align="center">
  <img src="assets/logo/iss-offset-planes.svg" width="96" height="96" alt="ISS Logo" />
</p>

# ISS: Iced Style Sheet

An independent, open-source Layer-0 Tailwind CSS v4 styling engine for **Iced 0.13**, built on one unified **`IssStyle` IR** with two zero-duplication, tree-shakeable entrypoints:

1. **Tailwind surface** (AI + Tailwind devs): `widget.tw(tw!("p-4 bg-zinc-900 rounded-xl hover:bg-zinc-800"))` and dynamic `widget.tw("...")`.
2. **Typed Rust surface** (Rust purists wanting full `rust-analyzer` autocomplete and zero strings): `IssStyle::new().p(4).bg(palette::ZINC_900).rounded_xl().hover(|s| s.bg(palette::ZINC_800))`, passable straight into `.tw(style)` via `IntoIss` and available through clean separate preludes (`iss::typed::*` / `iss::short::*`) so unused surfaces tree-shake to 0 bytes with `lto = "thin"`.

`tw!("...")` parses and validates every class at compile time, pre-folds the entire base cascade into a compact `.rodata` `CompiledStyle` (HotStyle `<= 128 B` + out-of-line `ColdLayout` + sparse `StyleOp` variants), and evaluates to an **8-byte `Copy` `TwStyle` handle** backed by the exact same core schema as the typed builders, guaranteeing **100.00% bit-for-bit behavioral and visual identity** across both surfaces in the 1:1 HTML-vs-Iced parity harness.

## Workspace Crates

| Crate | Purpose |
| :--- | :--- |
| `crates/iss-core` | Zero-dependency compact core IR (`OptF32` 4 B NaN-sentinel, bitpacked `StyleFlags`, Stylo-style `HotStyle` `<= 128 B` / out-of-line `ColdLayout` split, single-schema `StyleOp` + sparse `VariantEntry`, 8-byte `Copy` `TwStyle` handle, zero-copy `StyleRef<'a>`), Tailwind CSS v4 utility parser (19/19 Layout + 24/24 Flexbox & Grid, per-corner radii, per-side borders, `sm:`/`md:`/`lg:`/`xl:` breakpoints, `dark:` mode, `IssTheme` tokens, `relative`/`absolute` offsets, `z-*`), typed Rust fluent builders (`IssStyle::new()...`), full 22x11 official `palette::*` constants, and exact inline CSS emitter (`to_inline_css()`). |
| `crates/iss-macros` | Zero-dependency compile-time `tw!("...")` proc-macro pre-folding base cascades into minimal `.rodata` `CompiledStyle` statics returning an 8-byte `Copy` `TwStyle` handle, or crisp `compile_error!` diagnostics. |
| `crates/iss` | Iced 0.13 (`wgpu` + `tiny-skia`) integration with compile-time `FeatureFlags` native Iced `Container` fast path + unified single-allocation `IssBox` widget, exporting `tw!`, `TwStyle`, `StyleRef`, `IssStyle`, `IssTheme`, `IssViewport`, `IssFlex`, `IssGrid`, `IssRoundedClip`, `palette`, `IntoIss`, `TwExt::tw`, `tw_responsive`, `tw_themed`, `tw_resolve`, widget constructors (`box_tw`, `row_tw`, `col_tw`, `flex_tw`, `grid_tw`, `stack_tw`, `flow_tw`, `image_tw`, `text_tw`, `button_tw`, `input_tw`), and optional preludes `iss::typed::*` / `iss::short::*`. |
| `crates/iss-parity` | Automated 1:1 HTML (headless Chromium) vs Iced (`iced_tiny_skia`) offscreen pixel parity harness covering Tailwind CSS v4 Docs Pages 1-27 (19/19 Layout + 24/24 Flexbox & Grid), bit-identical typed-vs-`tw!()` verification, and fast-path `Container` vs `IssBox` differential self-check. |

## Quick Examples

### Tailwind Surface (`tw!()` + `.tw()`)

```rust
use iss::{button_tw, col_tw, row_tw, text_tw, tw, IssViewport};

let vp = IssViewport::with_theme(800.0, true);
let card = col_tw(
    [row_tw(
        [
            text_tw("ISS Vault", vp.tw(tw!("text-base font-bold text-zinc-900 dark:text-white"))).into(),
            button_tw(
                text_tw("Unlock", tw!("text-sm font-bold text-[#141416]")),
                tw!("px-4 py-2 bg-[#F5E027] hover:bg-yellow-300 rounded-lg"),
            )
            .on_press(Message::Unlock)
            .into(),
        ],
        tw!("w-full items-center justify-between gap-3"),
    )],
    vp.tw(tw!(
        "w-full p-3 md:p-5 gap-4 bg-white dark:bg-[#141416] \
         border border-zinc-200 dark:border-[#27272A] rounded-2xl shadow-lg"
    )),
);
```

### Typed Rust Builder Surface (`iss::typed::*` / `iss::short::*`)

```rust
use iss::typed::*;

let card_style = IssStyle::new()
    .p(3)
    .md(|s| s.p(5))
    .bg(palette::WHITE)
    .dark(|s| s.bg(palette::ZINC_900))
    .rounded_t_2xl()
    .border_b()
    .border_color(palette::ZINC_800)
    .hover(|s| s.bg(palette::ZINC_800));

let view = iced::widget::text("Zero strings, full autocomplete").tw(card_style.resolve(800.0, true));
```

## 1:1 HTML-vs-Iced Parity

See [PARITY.md](PARITY.md) for the full 27-page pixel comparison report (**99.01%** overall mean parity across all 28 fixture runs covering Pages 1-27, including 19/19 Layout pages, 24/24 Flexbox & Grid pages with true multi-line `IssFlex` and 2D occupancy-matrix `IssGrid`, true rounded `overflow-hidden` corner clipping, per-corner radii, per-side borders, responsive breakpoints at `360px` and `720px`, `dark:` mode, and `relative`/`absolute` stack overlays, plus **100.00%** bit-for-bit identity between the typed Rust builder surface and `tw!()`).

## License

MIT. Copyright (c) 2026 Jagrit Gumber.
