<p align="center">
  <img src="assets/logo/iss-offset-planes.svg" width="96" height="96" alt="ISS Logo" />
</p>

# ISS (Iced Style Sheet)

ISS is a styling library for Iced 0.13 that gives you Tailwind CSS v4 utility classes and typed Rust builders over one shared style IR. The `tw!()` macro parses and validates class strings at compile time, so bad class names fail during compilation instead of at runtime. The workspace contains no `unsafe` code.

## Quick start

### Tailwind classes with `tw!()`

```rust
use iss::{button_tw, col_tw, row_tw, text_tw, tw};

let card = col_tw(
    [row_tw(
        [
            text_tw("Vault", tw!("text-base font-bold text-white")).into(),
            button_tw(
                text_tw("Unlock", tw!("text-sm font-semibold text-zinc-950")),
                tw!("px-4 py-2 bg-amber-400 hover:bg-amber-300 rounded-lg"),
            )
            .on_press(Message::Unlock)
            .into(),
        ],
        tw!("w-full items-center justify-between gap-3"),
    )],
    tw!("w-full p-5 gap-4 bg-zinc-900 border border-zinc-800 rounded-2xl shadow-lg"),
);
```

### Typed Rust builders

If you prefer rust-analyzer autocomplete without class strings, import `iss::typed::*` (or `iss::short::*` for `s()` and `hex(...)`). Both surfaces construct the exact same `IssStyle` representation and pass straight into `.tw(...)` or widget helpers like `col_tw` and `button_tw`.

```rust
use iss::typed::*;

let style = IssStyle::new()
    .p(5)
    .bg(palette::ZINC_900)
    .border()
    .border_color(palette::ZINC_800)
    .rounded_2xl()
    .hover(|s| s.bg(palette::ZINC_800));

let view = iced::widget::text("Typed surface").tw(style);
```

### Responsive breakpoints, dark mode, and hover states

Pass an `IssViewport` when resolving `sm:`, `md:`, `lg:`, `xl:`, `2xl:`, and `dark:` overrides:

```rust
use iss::{col_tw, text_tw, tw, IssViewport};

let vp = IssViewport::with_theme(800.0, true);
let banner = col_tw(
    [text_tw(
        "Dashboard",
        vp.tw(tw!("text-sm md:text-lg font-semibold text-zinc-900 dark:text-white")),
    )
    .into()],
    vp.tw(tw!(
        "w-full p-3 md:p-6 bg-white dark:bg-zinc-900 \
         hover:bg-zinc-50 dark:hover:bg-zinc-800 rounded-xl border border-zinc-200 dark:border-zinc-800"
    )),
);
```

Runnable Iced apps live in `crates/iss/examples/card_glass.rs` and `crates/iss/examples/typed_builders.rs`.

## How it works

`tw!("...")` evaluates at compile time and folds the base utility cascade into a static `CompiledStyle` in `.rodata`. At runtime, your view code only passes around a `Copy` `TwStyle` handle pointing to that static data, with conditional variants stored sparsely alongside it.

Common containers and labels take a fast path that emits native Iced `Container` and `Text` widgets directly. When a style uses CSS features that native widgets do not support on their own (such as gradients, per-side borders, masks, backdrop filters, 2D/3D transforms, or CSS Grid), ISS switches automatically to its custom widgets (`IssBox`, `IssText`, `IssFlex`, `IssGrid`, `IssTable`, `IssSvg`).

Because the Tailwind macro surface and the typed builder surface share one `StyleOp` schema, you can use either or mix both. With thin LTO enabled in release builds, whichever entrypoint you skip drops out of the binary.

## Workspace crates

- `crates/iss`: Iced 0.13 integration (`wgpu` and `tiny-skia`), widget constructors (`box_tw`, `row_tw`, `col_tw`, `flex_tw`, `grid_tw`, `stack_tw`, `text_tw`, `button_tw`, `input_tw`, `table_tw`, `svg_tw`), `TwExt::tw`, and the `iss::typed` / `iss::short` preludes.
- `crates/iss-core`: Zero-dependency style IR, Tailwind v4 parser, typed builders, color palette, and inline CSS emitter.
- `crates/iss-macros`: Zero-dependency `tw!()` proc-macro with compile-time validation and typo suggestions.
- `crates/iss-parity`: Offscreen HTML (headless Chromium) vs Iced (`iced_tiny_skia`) pixel comparison harness.

## Benchmarks and parity

Measurements below come from `cargo test --release -p iss --test perf_bench -- --test-threads=1 --nocapture` and the full Chromium parity suite in [PARITY.md](PARITY.md).

| Metric | Value |
| :--- | ---: |
| `size_of::<TwStyle>()` | 8 B |
| `size_of::<StyleFlags>()` | 12 B |
| `size_of::<HotStyle>()` | 128 B |
| `size_of::<IssStyle>()` | 184 B |
| `1000x` static `resolve()` | 14.82 us |
| `1000x` responsive + dark `resolve()` | 62.63 us |
| `1000-node` static card `view()` | 645.91 us |
| `1000-node` responsive + dark `resolve + view()` | 602.72 us |
| Tailwind CSS v4 utility reference coverage | 184 / 184 pages |
| Headless Chromium vs Iced 1:1 parity | 54 / 54 runs (98.93% mean match) |

## Development

```bash
cargo test --workspace -- --test-threads=1
cargo test --release -p iss --test perf_bench -- --test-threads=1 --nocapture
cargo check --workspace --examples
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
```

## License

MIT. Copyright (c) 2026 Jagrit Gumber.
