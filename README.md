<p align="center">
  <img src="https://raw.githubusercontent.com/worldssmalleststudio/iss/main/docs/brand/iss-cat-mark.svg" width="96" height="96" alt="ISS Logo" />
</p>

# ISS (Iced Style Sheet)

ISS is a styling library for Iced 0.14 that brings Tailwind CSS v4 utility classes and typed Rust builders over one shared style IR. The `tw!()` macro parses and validates class strings at compile time, so typos fail during compilation instead of at runtime. The workspace contains no `unsafe` code.

Documentation: [iss.worldssmalleststudio.com](https://iss.worldssmalleststudio.com/) | Repository: [github.com/worldssmalleststudio/iss](https://github.com/worldssmalleststudio/iss)

## Installation

`iss 0.3` targets **Iced 0.14**:

```bash
cargo add iced iss
```

```toml
[dependencies]
iced = "0.14"
iss = "0.3"
```

Need Iced 0.13? Use `iss = "0.1"` (`v0.1.0` remains on crates.io for Iced 0.13).

## Quick start

### Native Iced widgets with `.tw(tw!("..."))`

Import `TwExt` and attach styles directly to native Iced widgets (`button`, `text`, `container`, `text_input`, `checkbox`, `scrollable`, `slider`, `progress_bar`, `toggler`, `radio`, `svg`, or any `Element`):

```rust
use iced::widget::{button, container, text};
use iss::{row_tw, tw, TwExt};

let card = container(row_tw(
    [
        text("Vault").tw(tw!("text-base font-bold text-white")),
        button(text("Unlock").tw(tw!("text-sm font-semibold text-zinc-950")))
            .on_press(Message::Unlock)
            .tw(tw!("px-4 py-2 bg-amber-400 hover:bg-amber-300 rounded-lg")),
    ],
    tw!("w-full items-center justify-between gap-3"),
))
.tw(tw!(
    "w-full p-5 bg-zinc-900 border border-zinc-800 rounded-2xl shadow-lg"
));
```

For multi-child layout containers, use `row_tw`, `col_tw`, `flex_tw`, or `grid_tw`, because Iced keeps `Row` and `Column` children private so extension traits cannot inspect or restyle their child list.

### Typed Rust builders

If you prefer rust-analyzer autocomplete without class strings, import `iss::typed::*` (or `iss::short::*` for `s()` and `hex(...)`). Both surfaces build the exact same `IssStyle` IR and pass straight into `.tw(...)` or layout helpers:

```rust
use iced::widget::text;
use iss::typed::*;

let badge = text("Typed surface").tw(
    IssStyle::new()
        .px(3)
        .py(1.5)
        .bg(palette::ZINC_900)
        .border()
        .border_color(palette::ZINC_800)
        .rounded_xl()
        .hover(|s| s.bg(palette::ZINC_800)),
);
```

### Core concepts: states, container queries, dark mode, and `@theme` variables

Group/peer selectors, `@container` queries, and scoped dark subtrees work with the same `tw!()` and typed APIs:

```rust
use iced::widget::{container, text};
use iss::{col_tw, dark_scope, flex_tw, tw, IssViewport, TwExt};

let vp = IssViewport::with_theme(800.0, false);

let panel = dark_scope(col_tw(
    [flex_tw(
        [
            text("Dashboard").tw(tw!(
                "text-sm @sm:text-lg font-semibold text-zinc-900 dark:text-white \
                 group-hover:text-sky-400"
            )),
            container(text("Live").tw(tw!("text-xs font-medium text-emerald-300")))
                .tw(tw!("px-2 py-0.5 rounded-md bg-emerald-500/15")),
        ],
        tw!("w-full flex-col @sm:flex-row items-start @sm:items-center justify-between gap-2"),
    )],
    vp.tw(tw!(
        "@container group w-full p-4 md:max-xl:p-5 rounded-xl \
         bg-white dark:bg-zinc-900 border border-zinc-200 dark:border-zinc-800"
    )),
));
```

For dynamic design tokens, define an `IssTheme` (with Rust methods or Tailwind CSS v4 `@theme` syntax via `theme!()`) and wrap any subtree in `theme_provider`. Swapping a theme resolves `(--var)`, `(--var)/alpha`, and `[var(--var, fallback)]` live at layout and draw time without recompiling or re-parsing classes:

```rust
use std::sync::Arc;
use iced::widget::{button, text};
use iss::{col_tw, theme, theme_provider, tw, TwExt};

let cobalt = Arc::new(theme!(
    r#"@theme {
        --color-surface: #0f172a;
        --color-primary: #38bdf8;
        --color-fg: #f8fafc;
        --color-border: #1e3a5f;
        --spacing-card: 16px;
        --radius-card: 14px;
    }"#
));

let view = theme_provider(
    cobalt,
    col_tw(
        [
            text("Themed Card").tw(tw!("text-sm font-bold text-(--color-fg)")),
            button(text("Action").tw(tw!("text-xs font-semibold text-zinc-950")))
                .on_press(Message::Action)
                .tw(tw!("px-3 py-1.5 rounded-lg bg-(--color-primary) hover:bg-(--color-primary)/85")),
        ],
        tw!(
            "p-(--spacing-card) gap-3 rounded-(--radius-card) \
             bg-(--color-surface) border border-(--color-border)"
        ),
    ),
);
```

Runnable Iced examples live in `crates/iss/examples/card_glass.rs`, `crates/iss/examples/typed_builders.rs`, and `crates/iss/examples/v03_eye_test.rs`.

## How it works

`tw!("...")` evaluates at compile time and folds the base utility cascade into a static `CompiledStyle` in `.rodata`. At runtime, your view code passes a `Copy` `TwStyle` handle pointing to that static data, with conditional variants, selector chains, and dynamic theme-variable bindings stored sparsely out of line.

Plain containers and labels take a fast path that emits native Iced `Container` and `Text` widgets directly. When a style uses CSS features that native widgets do not support on their own (such as gradients, per-side borders, masks, filters, backdrop blur, 2D/3D transforms, CSS zoom, CSS Grid, scroll-snap, interactive resize, auto-clock animations, pseudo-elements, `@container` queries, or live theme tokens), ISS switches automatically to its custom widgets (`IssBox`, `IssText`, `IssFlex`, `IssGrid`, `IssTable`, `IssSvg`, `IssScrollBox`, `IssBackdropHost`, `IssSelectorBox`, `IssPseudoBox`).

Because the `tw!()` macro and typed builders share one `StyleOp` schema, you can use either or mix both. With thin LTO in release builds, whichever surface you omit drops out of the binary.

## Workspace crates

- `crates/iss`: Iced 0.14 integration (`wgpu` and `tiny-skia`), `TwExt::tw`, scoped providers (`theme_provider`, `dark_scope`, `light_scope`, `dir_ltr`, `dir_rtl`, `backdrop_host`), widget constructors (`box_tw`, `row_tw`, `col_tw`, `flex_tw`, `grid_tw`, `stack_tw`, `text_tw`, `button_tw`, `input_tw`, `table_tw`, `svg_tw`, `scroll_box_tw`), `theme!()`, and the `iss::typed` / `iss::short` preludes.
- `crates/iss-core`: Zero-dependency style IR, `IssTheme` token registry, Tailwind CSS v4 parser, typed builders, color palette, and inline/rule CSS emitter.
- `crates/iss-macros`: Zero-dependency `tw!()` proc-macro with compile-time validation and typo suggestions.
- `crates/iss-parity`: Offscreen HTML (headless Chromium) vs Iced (`iced_tiny_skia`) pixel comparison harness (`publish = false`).

### Feature flags (`iss`) and dual-backend parity

By default, `iss` enables `default = ["wgpu", "tiny-skia", "x11", "wayland"]` (matching `iced 0.14`; `x11` and `wayland` are Linux/Unix-gated no-ops on macOS, Windows, and WebAssembly). All **184 / 184** Tailwind CSS v4 utility classes execute at desktop runtime across both backends (**133 full / 51 partial / 0 `tiny-skia`-only / 0 no-op**):

| Feature | Default | Description |
| :--- | :---: | :--- |
| `default` | yes | Enables `wgpu`, `tiny-skia`, `x11`, and `wayland` to match `iced 0.14` defaults. |
| `wgpu` | yes | Enables the `iced/wgpu` and `iced_wgpu` GPU renderer path. |
| `tiny-skia` | yes | Enables the `iced/tiny-skia`, `iced_tiny_skia`, and `tiny-skia` CPU software renderer path. |
| `x11` | yes | Forwards `iced/x11` for X11 windowing and `softbuffer` support on Linux/Unix (no-op on macOS, Windows, and WASM). |
| `wayland` | yes | Forwards `iced/wayland` for Wayland windowing and `softbuffer` support on Linux/Unix (no-op on macOS, Windows, and WASM). |
| `web-colors` | no | Opt-in sRGB web-compatible color blending forwarded to `iced`, `iced_wgpu`, and `iced_graphics`. |
| `tw-lint-warn` | no | Sets the default `tw!()` compile-time lint mode to warn on duplicate or shadowed utility classes. |
| `tw-lint-deny` | no | Sets the default `tw!()` compile-time lint mode to fail compilation on duplicate or shadowed utility classes. |

- **`wgpu` GPU path (zero-readback GPU compositing)**: renders 2D/3D transforms (with CSS `zoom` and inverse hit-testing), group opacity, all 18 `mix-blend-*` modes, masks (`mask-type` and `mask-mode`), all 20 CSS `filter` and `backdrop-filter` utilities (including cross-overlay frosted glass via `backdrop_host`), Gaussian `text-shadow`, pure-Rust vector SVG fill/stroke overrides (`svg_tw`), auto-clock keyframe animations (`animate-*` with `motion-reduce:animate-none`), and `will-change` pooled GPU texture pinning directly through WGSL shaders and a bounded 64 MiB GPU texture pool. After the Frame 0 device handshake, steady-state frames composite GPU-to-GPU via offscreen `wgpu` textures with **0 synchronous `screenshot()` CPU readbacks**, half-resolution downscaling for large blur radii, and linear-time cached `IssFlex`/`IssGrid` layout and `IssText` shaping.
- **`tiny-skia` CPU path**: renders the same visual feature set through CPU offscreen layers when running without a GPU backend, in WebAssembly, or in offscreen parity tests.
- **Desktop typography, backgrounds, interactivity, and accessibility**: `list-image-[url(...)]` / `list-image-none`, `bg-fixed` / `bg-local` / `bg-scroll`, `touch-action` directional pan and pinch filtering, `forced-color-adjust` W3C Forced Colors Mode remapping, `antialiased` / `subpixel-antialiased` (`swash` `DISABLE_HINTING` + optical contrast), OpenType `font-features-[...]` (`cosmic-text 0.15` `harfrust` tags + universal `IssText` shaping for `tnum`/`smcp`/`c2sc`/`sups`/`subs`/`zero`/`frac`/`afrc`/`ordn`), `snap-*` / `scroll-smooth`, live interactive `resize` handles, local and base64 `bg-[url(...)]` (`bg-cover`, `bg-contain`), `sticky`/`fixed` positioning, `user-select`, `accent-*` across native `Checkbox`/`Slider`/`ProgressBar`/`Toggler`/`Radio`, and `field-sizing-content` work identically on both backends.

To build with `wgpu` only (dropping `iced_tiny_skia` and the CPU software renderer backend; note that `iced_wgpu`'s `svg` feature still pulls `resvg`/`tiny-skia` transitively for SVG rasterization) or `tiny-skia` only (CPU / headless / WASM):

```toml
[dependencies]
# GPU-only build (drops iced_tiny_skia software backend; iced_wgpu svg still pulls resvg/tiny-skia)
iss = { version = "0.3", default-features = false, features = ["wgpu", "x11", "wayland"] }

# CPU / headless / WASM build (add "x11", "wayland" on Linux desktop)
# iss = { version = "0.3", default-features = false, features = ["tiny-skia"] }
```

## Benchmarks and parity

Measurements below come from `cargo test --release -p iss --test perf_bench -- --test-threads=1 --nocapture` and the headless Chromium parity suite in [PARITY.md](PARITY.md).

| Metric | Value |
| :--- | ---: |
| `size_of::<TwStyle>()` | 8 B |
| `size_of::<StyleFlags>()` | 12 B |
| `size_of::<HotStyle>()` | 128 B |
| `size_of::<IssStyle>()` | 184 B |
| `1000x` static `resolve()` | 25.89 us |
| `1000x` responsive + dark `resolve()` | 94.44 us |
| `1000x` `group` / `peer` / structural `resolve()` | 127.54 us |
| `1000x` `@container` + `max-*` + dark `resolve()` | 183.98 us |
| `1000x` live `@theme` variable `resolve()` | 199.47 us |
| `1000-node` static card `view()` | 632.20 us |
| `1000-node` responsive + dark `resolve + view()` | 605.76 us |
| `1000-node` native `.tw()` `button` + `text` + `container` `view()` | 683.94 us |
| Tailwind CSS v4 utility reference coverage | 184 / 184 pages (133 full, 51 partial, 0 skia-only, 0 no-op) |
| Tailwind CSS v4 Core Concepts coverage | Complete (states, responsive, `@container`, dark mode, `@theme`) |
| Headless Chromium vs Iced 1:1 parity | 63 / 63 runs (98.92% mean match) |

## Development

Static documentation is published at [iss.worldssmalleststudio.com](https://iss.worldssmalleststudio.com/) from [docs/](docs/), and is regenerated and verified with `python3 tools/gen_docs.py` and `python3 tools/gen_docs.py --check`.

```bash
cargo test --workspace -- --test-threads=1
cargo test --release -p iss --test perf_bench -- --test-threads=1 --nocapture
cargo check --workspace --examples
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
```

## License

MIT. Open-source project by [World's Smallest Studio](https://github.com/worldssmalleststudio/iss) (by Jagrit Gumber). Copyright (c) 2026 Jagrit Gumber / World's Smallest Studio.
