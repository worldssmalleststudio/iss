"""Guides (6 pages, including live PARITY.md parser) and Core Concepts (5 pages) for ISS docs."""

from html import escape
import os
import re

from .templates import code_block


def _inline_md_to_html(text: str) -> str:
    """Convert simple inline markdown (`code` and **bold**) safely to HTML."""
    out = []
    pos = 0
    pattern = re.compile(r"`([^`]+)`|\*\*([^*]+)\*\*")
    for m in pattern.finditer(text):
        if m.start() > pos:
            out.append(escape(text[pos:m.start()]))
        if m.group(1) is not None:
            out.append(f"<code>{escape(m.group(1))}</code>")
        else:
            out.append(f"<strong>{escape(m.group(2))}</strong>")
        pos = m.end()
    if pos < len(text):
        out.append(escape(text[pos:]))
    return "".join(out)


def parse_parity_md(repo_root: str) -> dict:
    """Auto-parse root PARITY.md into structured methodology metadata and all 63 fixture rows."""
    parity_path = os.path.join(repo_root, "PARITY.md")
    with open(parity_path, encoding="utf-8") as f:
        lines = f.readlines()

    meta = []
    rows = []
    overall = ""
    in_table = False
    for raw in lines:
        line = raw.strip()
        if line.startswith("- **") and not in_table:
            meta.append(line[2:])
        elif line.startswith("| `page_"):
            in_table = True
            cols = [c.strip() for c in line.strip("|").split("|")]
            if len(cols) >= 8:
                rows.append(
                    {
                        "fixture": cols[0].strip("`"),
                        "page": cols[1],
                        "viewport": cols[2].strip("`"),
                        "match_tol": cols[3].replace("**", ""),
                        "exact": cols[4],
                        "mae": cols[5],
                        "threshold": cols[6],
                        "status": cols[7],
                    }
                )
        elif line.startswith("**Overall Mean Parity:**"):
            overall = line

    return {"meta": meta, "rows": rows, "overall": overall}


def _render_parity_guide_body(repo_root: str) -> str:
    parsed = parse_parity_md(repo_root)
    meta_items = "".join(f"<li>{_inline_md_to_html(m)}</li>" for m in parsed["meta"])
    table_rows = []
    for r in parsed["rows"]:
        table_rows.append(
            "<tr>"
            f"<td><code>{escape(r['fixture'])}</code></td>"
            f"<td>{_inline_md_to_html(r['page'])}</td>"
            f"<td><code>{escape(r['viewport'])}</code></td>"
            f'<td class="num-col"><strong>{escape(r["match_tol"])}</strong></td>'
            f'<td class="num-col">{escape(r["exact"])}</td>'
            f'<td class="num-col">{escape(r["mae"])}</td>'
            f'<td class="num-col">{escape(r["threshold"])}</td>'
            f'<td><span class="pill pill-ok">{escape(r["status"])}</span></td>'
            "</tr>"
        )
    run_count = len(parsed["rows"])
    overall_html = _inline_md_to_html(parsed["overall"]) if parsed["overall"] else ""
    return f"""\
<span class="page-eyebrow">Guide &middot; Verification</span>
<h1>HTML vs Iced 1:1 Pixel Parity ({run_count} Runs)</h1>
<p class="lead">Every section of ISS is tested head-to-head against headless Chromium using identical pinned fonts and strict per-channel RGB tolerances. This table is parsed directly from root <code>PARITY.md</code>.</p>
<div class="callout">{overall_html}</div>

<h2>Test Methodology</h2>
<ul class="note-list">{meta_items}</ul>

<h2>Complete {run_count}-Run Parity Matrix</h2>
<div class="table-wrap">
  <table>
    <thead>
      <tr>
        <th>Fixture</th>
        <th>Tailwind Docs Scope</th>
        <th>Viewport</th>
        <th class="num-col">Match (&lt;=8 tol)</th>
        <th class="num-col">Exact %</th>
        <th class="num-col">RGB MAE</th>
        <th class="num-col">Threshold</th>
        <th>Status</th>
      </tr>
    </thead>
    <tbody>
      {"".join(table_rows)}
    </tbody>
  </table>
</div>

<h2>Reproducing Parity Runs</h2>
<p>Run the internal differential harness in <code>crates/iss-parity</code> locally (requires headless Chromium / Helium Browser):</p>
{code_block("cargo test -p iss-parity -- --test-threads=1 --nocapture", lang="bash", label="Shell")}
"""


def build_guides(repo_root: str) -> list[dict]:
    """Return all 6 Guide page specs."""
    return [
        {
            "slug": "getting-started",
            "nav_title": "Getting Started",
            "title": "Getting Started with ISS | Tailwind CSS v4 for Rust Iced",
            "description": "Install ISS in an Iced 0.13 Rust project, style native widgets with compile-time validated tw!() macros, and run typed IssStyle builders.",
            "keywords": "install cargo toml quick start tw macro TwExt iced 0.13 getting started",
            "body_html": f"""\
<span class="page-eyebrow">Guide &middot; Setup</span>
<h1>Getting Started</h1>
<p class="lead">Add ISS to any Iced 0.13 application to style widgets with compile-time validated Tailwind CSS v4 utility classes or typed Rust builders over one shared IR.</p>

<h2>1. Add Dependencies</h2>
<p>Add <code>iced</code> and <code>iss</code> to your <code>Cargo.toml</code>. Default features enable both <code>wgpu</code> and <code>tiny-skia</code> so gradients, masks, filters, and transforms render out of the box.</p>
{code_block('[dependencies]\niced = "0.13"\niss = "0.1.0"', lang="toml", label="Cargo.toml")}

<h2>2. Style Native Iced Widgets</h2>
<p>Import <code>TwExt</code> and call <code>.tw(tw!("..."))</code> directly on native Iced widgets such as <code>container</code>, <code>text</code>, <code>button</code>, <code>text_input</code>, <code>checkbox</code>, <code>scrollable</code>, and <code>svg</code>. Use <code>row_tw</code>, <code>col_tw</code>, <code>flex_tw</code>, or <code>grid_tw</code> for multi-child containers.</p>
{code_block(
'''use iced::widget::{button, container, text};
use iss::{row_tw, tw, TwExt};

#[derive(Clone)]
enum Message {
    Unlock,
}

fn view<'a>() -> iced::Element<'a, Message> {
    container(row_tw(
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
    ))
}''',
lang="rust",
label="src/main.rs",
)}

<h2>3. Compile-Time Validation</h2>
<p>The <code>tw!()</code> proc-macro parses every utility class at compile time and folds the base cascade into static <code>.rodata</code>. Unknown utilities or typos fail during compilation with closest-match suggestions instead of silently failing at runtime.</p>
{code_block(
'''use iss::{tw, TwStyle};

// 8-byte Copy handle backed by static .rodata
const CARD: TwStyle = tw!("p-4 bg-zinc-900 border border-zinc-800 rounded-xl shadow-md");

// Compile error: unknown class `bg-banana-500`
// let bad = tw!("p-4 bg-banana-500");''',
lang="rust",
label="Compile-time checks",
)}

<h2>4. Choose Your Surface</h2>
<div class="card-grid">
  <a class="card" href="../native-tw/">
    <span class="card-title">Native .tw() &amp; Layout Helpers</span>
    <p class="card-desc">Learn when to call .tw() on native widgets versus row_tw, col_tw, flex_tw, and grid_tw.</p>
    <span class="card-meta">Read guide &rarr;</span>
  </a>
  <a class="card" href="../typed-builders/">
    <span class="card-title">Typed Rust Builders</span>
    <p class="card-desc">Use iss::typed::* and iss::short::* for full rust-analyzer autocomplete.</p>
    <span class="card-meta">Read guide &rarr;</span>
  </a>
  <a class="card" href="../../core-concepts/styling-with-utilities/">
    <span class="card-title">Core Concepts</span>
    <p class="card-desc">States, group/peer selectors, @container queries, dark_scope, and @theme variables.</p>
    <span class="card-meta">Explore concepts &rarr;</span>
  </a>
  <a class="card" href="../../utilities/">
    <span class="card-title">184 Utility References</span>
    <p class="card-desc">Complete Tailwind CSS v4 class tables and typed method mappings.</p>
    <span class="card-meta">Browse utilities &rarr;</span>
  </a>
</div>
""",
        },
        {
            "slug": "native-tw",
            "nav_title": "Native .tw() Ergonomics",
            "title": "Native Iced .tw() & Layout Helpers | ISS Guide",
            "description": "Attach Tailwind CSS v4 styles directly to native Iced button, text, container, text_input, checkbox, scrollable, and svg widgets via TwExt.",
            "keywords": "TwExt native tw button text container text_input checkbox scrollable svg row_tw col_tw flex_tw grid_tw",
            "body_html": f"""\
<span class="page-eyebrow">Guide &middot; Ergonomics</span>
<h1>Native <code>.tw(...)</code> &amp; Layout Helpers</h1>
<p class="lead"><code>TwExt</code> attaches ISS styles directly onto native Iced 0.13 widgets with zero redundant wrapper layers on the fast path, while layout helpers power multi-child CSS Flexbox, Grid, and selector propagation.</p>

<h2>Native Widgets Supporting <code>.tw(...)</code></h2>
<p>Any widget implementing <code>TwExt</code> accepts compile-time <code>tw!("...")</code>, typed <code>IssStyle</code> builders, viewport-resolved <code>vp.tw(...)</code>, or dynamic <code>&amp;str</code> classes via <code>IntoIss</code>:</p>
<div class="table-wrap">
  <table>
    <thead><tr><th>Iced Widget</th><th>Direct Native Styling</th><th>Automatic Upgrade to Custom Widget</th></tr></thead>
    <tbody>
      <tr><td><code>container(...)</code></td><td>Padding, sizing, solid background, uniform border, radius, basic shadow</td><td>Gradients, per-side borders, masks, backdrop filters, transforms, pseudo-elements, <code>@container</code></td></tr>
      <tr><td><code>text(...)</code></td><td>Font family, weight, italic, size, line-height, color, alignment, wrapping</td><td>Decorations, letter-spacing, tabular-nums, line-clamp, text-shadow, <code>first-letter:</code></td></tr>
      <tr><td><code>button(...)</code></td><td>Padding, colors, borders, radius, <code>hover:</code>/<code>active:</code>/<code>disabled:</code> states</td><td>Outer margin, ring, outline, transforms, cursor/pointer-events, group/peer selectors</td></tr>
      <tr><td><code>text_input(...)</code></td><td>Padding, background, border, radius, <code>focus:</code>, <code>placeholder:</code>, <code>caret-*</code>, <code>field-sizing-*</code></td><td>Outer box effects, masks, transforms, selector chains</td></tr>
      <tr><td><code>checkbox(...)</code></td><td><code>accent-*</code>, <code>appearance-*</code>, <code>checked:</code>, borders, radius</td><td>Outer margin, ring, outline, transforms, group/peer selectors</td></tr>
      <tr><td><code>scrollable(...)</code></td><td><code>overflow-*</code>, <code>scrollbar-thin/none</code>, <code>scrollbar-thumb-*</code>, <code>scrollbar-track-*</code></td><td><code>scrollbar-gutter</code>, scroll-padding, outer box effects</td></tr>
      <tr><td><code>svg(...)</code> / <code>Element</code></td><td>Sizing, opacity, box decoration, vector handle styling</td><td>Use <code>svg_tw</code> / <code>svg_handle_tw</code> for CSS <code>fill-*</code> and <code>stroke-*</code></td></tr>
    </tbody>
  </table>
</div>

<h2>Controlled State Styling with <code>.tw_state(...)</code></h2>
<p>Pass an explicit <code>IssNodeState</code> when you want deterministic interactive state resolution (for custom focus management, validation flags, or visual regression tests):</p>
{code_block(
'''use iced::widget::{button, text, text_input};
use iss::{tw, IssNodeState, TwExt};

let input = text_input("Email", &state.email)
    .on_input(Message::EmailChanged)
    .tw_state(
        tw!("px-3 py-2 bg-zinc-900 border border-zinc-700 invalid:border-rose-500 rounded-lg"),
        if state.email_valid { IssNodeState::EMPTY } else { IssNodeState::INVALID },
    );

let save_btn = button(text("Save").tw(tw!("text-sm font-medium text-white")))
    .on_press(Message::Save)
    .tw(tw!("px-4 py-2 bg-blue-600 hover:bg-blue-500 active:bg-blue-700 rounded-lg"));''',
lang="rust",
label="Native .tw() and .tw_state()",
)}

<h2>Why <code>row_tw</code>, <code>col_tw</code>, <code>flex_tw</code>, and <code>grid_tw</code> Exist</h2>
<p>Iced keeps the child vector of <code>iced::widget::Row</code> and <code>iced::widget::Column</code> private. Because an extension trait cannot inspect or reorder children inside an already-constructed <code>Row</code> or <code>Column</code>, ISS provides dedicated multi-child constructors:</p>
<ul class="note-list">
  <li><strong><code>row_tw</code> / <code>col_tw</code>:</strong> Ergonomic horizontal and vertical stacks supporting <code>gap-*</code>, <code>divide-*</code>, <code>space-x/y-*</code>, <code>first:*</code>, <code>last:*</code>, <code>odd:*</code>, <code>peer-*</code>, and <code>*:*</code>.</li>
  <li><strong><code>flex_tw</code>:</strong> Full CSS Flexbox engine (<code>flex-wrap</code>, <code>flex-row-reverse</code>, <code>basis-*</code>, <code>grow-*</code>, <code>shrink-*</code>, <code>order-*</code>, <code>content-*</code>, <code>self-*</code>).</li>
  <li><strong><code>grid_tw</code>:</strong> Full 2D CSS Grid engine (<code>grid-cols-*</code>, <code>grid-rows-*</code>, <code>col-span-*</code>, <code>col-start/end-*</code>, <code>grid-flow-dense</code>, <code>auto-rows-*</code>, <code>place-*</code>).</li>
  <li><strong><code>list_tw</code> / <code>table_tw</code> / <code>columns_tw</code> / <code>stack_tw</code>:</strong> Specialized CSS lists (<code>marker:</code>), HTML tables (<code>border-collapse</code>, <code>table-fixed</code>), CSS multi-column masonry, and positioned overlay stacks.</li>
</ul>
""",
        },
        {
            "slug": "typed-builders",
            "nav_title": "Typed Builders",
            "title": "Typed Rust Builders (iss::typed & iss::short) | ISS Guide",
            "description": "Build Tailwind CSS v4 styles in pure Rust with iss::typed::* and iss::short::*, full rust-analyzer autocomplete, and zero-cost mixing with tw!().",
            "keywords": "iss::typed iss::short IssStyle style() s() hex() palette builder autocomplete",
            "body_html": f"""\
<span class="page-eyebrow">Guide &middot; Typed API</span>
<h1>Typed Rust Builders</h1>
<p class="lead">Every Tailwind CSS v4 utility and variant in ISS has a strongly typed Rust method on <code>IssStyle</code> and <code>VariantBuilder</code>. Both <code>tw!()</code> and <code>iss::typed::*</code> emit the exact same <code>StyleOp</code> IR.</p>

<h2>Importing <code>iss::typed::*</code> vs <code>iss::short::*</code></h2>
<ul class="note-list">
  <li><strong><code>use iss::typed::*;</code></strong> brings in <code>IssStyle</code>, <code>style()</code>, <code>palette</code>, <code>TwExt</code>, all layout helpers, and all CSS enums (<code>GridTrack</code>, <code>BgCoord</code>, <code>StepPosition</code>, etc.), plus <code>tw!</code> for seamless mixing.</li>
  <li><strong><code>use iss::short::*;</code></strong> re-exports everything in <code>iss::typed::*</code> and adds two concise helpers: <code>s()</code> (shorthand for <code>IssStyle::new()</code>) and <code>hex(0xRRGGBB)</code> (shorthand for <code>IssColor::hex(0xRRGGBB)</code>).</li>
</ul>

<div class="two-col">
  <div>
    {code_block(
'''use iced::widget::container;
use iss::typed::*;

let card = container(body).tw(
    IssStyle::new()
        .w_full()
        .p(5)
        .bg(palette::ZINC_900)
        .border()
        .border_color(palette::ZINC_800)
        .rounded_2xl()
        .shadow_lg()
        .dark(|s| s.bg(palette::ZINC_950))
        .hover(|s| s.border_color(palette::BLUE_500)),
);''',
lang="rust",
label="iss::typed::*",
    )}
  </div>
  <div>
    {code_block(
'''use iced::widget::text;
use iss::short::*;

let pill = text("Active").tw(
    s().px(2.5)
        .py(1)
        .text_xs()
        .font_semibold()
        .text_color(hex(0xBAE6FD))
        .bg(hex(0x2563EB).alpha(0.2))
        .rounded_full(),
);''',
lang="rust",
label="iss::short::*",
    )}
  </div>
</div>

<h2>Units: <code>TwUnit</code> vs Exact Pixels</h2>
<p>Spacing and sizing methods follow Tailwind's <code>1 unit = 4px</code> scale via the <code>TwUnit</code> trait (accepting integers and decimals such as <code>.p(4)</code> for <code>16px</code> or <code>.py(1.5)</code> for <code>6px</code>). Use the <code>_px</code> suffix when you want exact pixels (for example <code>.p_px(14)</code> or <code>.w_px(280)</code>).</p>

<h2>Variants, Selectors, and Live Theme Tokens</h2>
<p>Conditional closures take a <code>VariantBuilder</code> supporting every utility method:</p>
{code_block(
'''use iss::typed::*;

let item = IssStyle::new()
    .p(3)
    .bg_var("--color-surface")
    .rounded_var("--radius-card")
    .md(|s| s.p(5))
    .cq_sm(|s| s.flex_row())
    .group_hover(|s| s.bg_var_alpha("--color-primary", 0.2))
    .first(|s| s.rounded_t_xl())
    .dark(|s| s.bg(palette::ZINC_900));''',
lang="rust",
label="Typed variants and @theme variables",
)}

<div class="callout">
  <strong>Zero binary overhead for unused APIs:</strong> With <code>lto = "thin"</code> in release builds, whichever surface (<code>tw!()</code> or typed builders) you do not call is dead-code eliminated by the linker.
</div>
""",
        },
        {
            "slug": "rendering-and-features",
            "nav_title": "Rendering & Features",
            "title": "Rendering Pipeline & Cargo Features (wgpu, tiny-skia) | ISS",
            "description": "Understand ISS Cargo feature flags (wgpu and tiny-skia), the native Container and Text fast path, and automatic upgrades to IssBox and IssText.",
            "keywords": "wgpu tiny-skia default-features fast path Container Text IssBox IssText IssFlex IssGrid",
            "body_html": f"""\
<span class="page-eyebrow">Guide &middot; Architecture</span>
<h1>Rendering Pipeline &amp; Cargo Features</h1>
<p class="lead">ISS minimizes widget overhead by routing simple styles straight to native Iced widgets while seamlessly upgrading complex CSS features to custom zero-unsafe renderers.</p>

<h2>Cargo Feature Flags</h2>
<p>By default, <code>iss</code> enables <code>default = ["wgpu", "tiny-skia"]</code>. Both Iced's GPU backend (<code>wgpu</code>) and CPU-assisted offscreen rasterization (<code>tiny-skia</code> for Gaussian blur, frosted-glass backdrop filters, blend modes, CSS masks, and 3D perspective transforms) work out of the box.</p>
<div class="two-col">
  <div>
    {code_block(
'''[dependencies]
# Default: GPU rendering + full CSS effects/filters/masks
iss = "0.1.0"''',
lang="toml",
label="Default features",
    )}
  </div>
  <div>
    {code_block(
'''[dependencies]
# Minimal GPU-only build without tiny-skia raster stack
iss = { version = "0.1.0", default-features = false, features = ["wgpu"] }''',
lang="toml",
label="wgpu-only build",
    )}
  </div>
</div>

<h2>Fast Path vs Extended Custom Widgets</h2>
<p>Every compiled style carries a 4-byte <code>FeatureFlags</code> bitmask computed once at compile time (for <code>tw!()</code>) or during builder construction. At <code>view()</code> time, ISS inspects that single 32-bit mask to pick the cheapest renderer:</p>
<div class="table-wrap">
  <table>
    <thead><tr><th>Style Complexity</th><th>Widget Emitted</th><th>Runtime Cost</th></tr></thead>
    <tbody>
      <tr><td>Padding, width/height, solid bg, uniform border, radius, single shadow</td><td>Native Iced <code>Container</code></td><td>Zero custom wrapper allocation</td></tr>
      <tr><td>Font size, weight, italic, family, color, line-height, align, truncate</td><td>Native Iced <code>Text</code></td><td>Direct native Iced text shaping</td></tr>
      <tr><td>Gradients, per-side borders, outlines, inset rings, masks, filters, backdrop blur, 2D/3D transforms</td><td><code>IssBox</code></td><td>Full CSS Paint &amp; Compositing pipeline</td></tr>
      <tr><td>Decorations (wavy/dotted/dashed), tracking, tabular-nums, line-clamp, text-shadow</td><td><code>IssText</code></td><td>Custom glyph layout + LRU-cached blur</td></tr>
      <tr><td><code>group</code>, <code>peer</code>, <code>has-*</code>, <code>in-*</code>, <code>aria-*</code>, <code>data-*</code>, <code>@container</code>, <code>dark_scope</code></td><td><code>IssSelectorBox</code> / <code>IssThemeScope</code></td><td>Zero-alloc thread-local context stack</td></tr>
      <tr><td><code>before:</code>, <code>after:</code>, <code>first-letter:</code>, <code>first-line:</code></td><td><code>IssPseudoBox</code></td><td>In-flow + rounded-clipped absolute overlays</td></tr>
      <tr><td>CSS Flexbox, 2D CSS Grid, Tables, Vector SVG</td><td><code>IssFlex</code>, <code>IssGrid</code>, <code>IssTable</code>, <code>IssSvg</code></td><td>Spec-faithful Blink/W3C layout passes</td></tr>
    </tbody>
  </table>
</div>

<h2>Workspace Crate Split</h2>
<ul class="note-list">
  <li><strong><code>iss-core</code>:</strong> Zero-dependency style IR, <code>IssTheme</code> registry, Tailwind CSS v4 parser, typed builders, full Tailwind color palette, and CSS rule emitter.</li>
  <li><strong><code>iss-macros</code>:</strong> Zero-dependency <code>tw!()</code> proc-macro performing compile-time parsing, validation, typo suggestions, and static <code>.rodata</code> codegen.</li>
  <li><strong><code>iss</code>:</strong> Iced 0.13 widget integration, <code>TwExt</code>, scoped theme/direction providers, and GPU/raster rendering widgets.</li>
</ul>
""",
        },
        {
            "slug": "parity",
            "nav_title": "Parity Report (63/63)",
            "title": "63/63 Headless Chromium Pixel Parity Report | ISS",
            "description": "Full 63-run headless Chromium vs Iced tiny-skia 1:1 pixel parity matrix (98.92% mean match) auto-generated directly from ISS PARITY.md.",
            "keywords": "parity chromium headless pixel match tiny-skia methodology 63 runs 98.92%",
            "body_html": _render_parity_guide_body(repo_root),
        },
        {
            "slug": "benchmarks",
            "nav_title": "Benchmarks & Memory",
            "title": "Benchmarks & 25 Compile-Time Memory Budgets | ISS",
            "description": "Inspect all 25 compile-time const memory-budget assertions and release perf_bench microsecond timings for ISS style resolution and view() trees.",
            "keywords": "benchmarks memory budget const size_of TwStyle HotStyle IssStyle perf_bench microseconds",
            "body_html": f"""\
<span class="page-eyebrow">Guide &middot; Performance</span>
<h1>Benchmarks &amp; Memory Budgets</h1>
<p class="lead">ISS enforces 25 hard compile-time <code>const</code> size assertions in <code>crates/iss-core/src/style/mod.rs</code> so hot style structs never regress in memory footprint or cache locality.</p>

<h2>25 Compile-Time <code>const</code> Memory Budgets</h2>
<div class="table-wrap">
  <table>
    <thead><tr><th>#</th><th>Type / Invariant</th><th class="num-col">Compile-Time Budget</th><th>Role in IR</th></tr></thead>
    <tbody>
      <tr><td>1</td><td><code>size_of::&lt;TwStyle&gt;()</code></td><td class="num-col"><code>== 8 B</code></td><td>Copy pointer handle to static <code>.rodata</code> style</td></tr>
      <tr><td>2</td><td><code>size_of::&lt;OptF32&gt;()</code></td><td class="num-col"><code>== 4 B</code></td><td>NaN-sentinel optional float (half the size of <code>Option&lt;f32&gt;</code>)</td></tr>
      <tr><td>3</td><td><code>size_of::&lt;StyleFlags&gt;()</code></td><td class="num-col"><code>== 12 B</code></td><td>Bitpacked enum flags for hot layout and visual properties</td></tr>
      <tr><td>4</td><td><code>StyleFlags::FREE_BITS</code></td><td class="num-col"><code>&gt;= 20 bits</code></td><td>Headroom reserved inside the 12-byte bitfield</td></tr>
      <tr><td>5</td><td><code>size_of::&lt;FeatureFlags&gt;()</code></td><td class="num-col"><code>== 4 B</code></td><td>Fast-path dispatch mask checked in O(1) during <code>view()</code></td></tr>
      <tr><td>6</td><td><code>size_of::&lt;IssLength&gt;()</code></td><td class="num-col"><code>== 8 B</code></td><td>Tagged length (px, %, fr, auto, calc, viewport units)</td></tr>
      <tr><td>7</td><td><code>size_of::&lt;Option&lt;IssLength&gt;&gt;()</code></td><td class="num-col"><code>== 8 B</code></td><td>Niche-optimized optional length (0 B overhead)</td></tr>
      <tr><td>8</td><td><code>size_of::&lt;StyleOp&gt;()</code></td><td class="num-col"><code>&lt;= 16 B</code></td><td>Compact variant/builder delta operation</td></tr>
      <tr><td>9</td><td><code>size_of::&lt;HotStyle&gt;()</code></td><td class="num-col"><code>&lt;= 128 B</code></td><td>Two-cache-line hot style core (padding, size, bg, border, radius)</td></tr>
      <tr><td>10</td><td><code>size_of::&lt;ColdStorage&gt;()</code></td><td class="num-col"><code>== 16 B</code></td><td>Single-pointer tagged enum for cold slabs</td></tr>
      <tr><td>11</td><td><code>size_of::&lt;ColdLayout&gt;()</code></td><td class="num-col"><code>&lt;= 256 B</code></td><td>Margins, insets, aspect-ratio, columns, float, object-fit</td></tr>
      <tr><td>12</td><td><code>size_of::&lt;ColdGrid&gt;()</code></td><td class="num-col"><code>&lt;= 208 B</code></td><td>CSS Grid templates, spans, auto tracks, dense flow</td></tr>
      <tr><td>13</td><td><code>size_of::&lt;ColdBackground&gt;()</code></td><td class="num-col"><code>&lt;= 72 B</code></td><td>Linear/radial/conic gradients, stops, origin, repeat, size</td></tr>
      <tr><td>14</td><td><code>size_of::&lt;ColdBorderOutline&gt;()</code></td><td class="num-col"><code>&lt;= 40 B</code></td><td>Per-side border colors/styles, dividers, outlines</td></tr>
      <tr><td>15</td><td><code>size_of::&lt;ColdEffects&gt;()</code></td><td class="num-col"><code>&lt;= 128 B</code></td><td>Box/inset/text shadows, inset rings, opacity, blend modes, masks</td></tr>
      <tr><td>16</td><td><code>size_of::&lt;ColdFilters&gt;()</code></td><td class="num-col"><code>&lt;= 64 B</code></td><td>Element filters and frosted-glass backdrop filters</td></tr>
      <tr><td>17</td><td><code>size_of::&lt;ColdTransforms&gt;()</code></td><td class="num-col"><code>&lt;= 64 B</code></td><td>Translate, rotate, scale, skew, 3D perspective, zoom</td></tr>
      <tr><td>18</td><td><code>size_of::&lt;ColdMotionSvg&gt;()</code></td><td class="num-col"><code>&lt;= 40 B</code></td><td>Transitions, timing curves, animations, SVG fill/stroke</td></tr>
      <tr><td>19</td><td><code>size_of::&lt;ColdInteractivity&gt;()</code></td><td class="num-col"><code>&lt;= 40 B</code></td><td>Cursors, pointer-events, scrollbars, Q2-packed scroll-m/p, snap</td></tr>
      <tr><td>20</td><td><code>size_of::&lt;SelectorAtom&gt;()</code></td><td class="num-col"><code>&lt;= 36 B</code></td><td>Single selector condition (group, peer, nth, aria, data, @container)</td></tr>
      <tr><td>21</td><td><code>size_of::&lt;SelectorChain&gt;()</code></td><td class="num-col"><code>&lt;= 148 B</code></td><td>Stacked inline selector chain (zero heap allocation)</td></tr>
      <tr><td>22</td><td><code>size_of::&lt;ExtendedVariantEntry&gt;()</code></td><td class="num-col"><code>&lt;= 168 B</code></td><td>Selector-chained variant delta entry</td></tr>
      <tr><td>23</td><td><code>size_of::&lt;ThemeVarBinding&gt;()</code></td><td class="num-col"><code>&lt;= 256 B</code></td><td>Live <code>--var</code> binding with pre-hashed FNV-1a key and fallback</td></tr>
      <tr><td>24</td><td><code>size_of::&lt;ColdTextStrings&gt;()</code></td><td class="num-col"><code>&lt;= 160 B</code></td><td>Custom font family, feature-settings, list marker, content strings</td></tr>
      <tr><td>25</td><td><code>size_of::&lt;IssStyle&gt;()</code></td><td class="num-col"><code>&lt;= 192 B</code></td><td>Complete owned style (actual: 184 B)</td></tr>
    </tbody>
  </table>
</div>

<h2>Release <code>perf_bench</code> Results</h2>
<p>Measured via <code>cargo test --release -p iss --test perf_bench -- --test-threads=1 --nocapture</code> (averaged over 200 iterations after warmup):</p>
<div class="table-wrap">
  <table>
    <thead><tr><th>Workload</th><th class="num-col">Time (us)</th><th>Per-Item Cost</th></tr></thead>
    <tbody>
      <tr><td><code>1000x</code> static <code>resolve()</code></td><td class="num-col">25.89 us</td><td>~26 ns / style</td></tr>
      <tr><td><code>1000x</code> responsive + dark <code>resolve()</code></td><td class="num-col">94.44 us</td><td>~94 ns / style</td></tr>
      <tr><td><code>1000x</code> <code>group</code> / <code>peer</code> / structural <code>resolve_with_selector_ctx()</code></td><td class="num-col">127.54 us</td><td>~128 ns / style</td></tr>
      <tr><td><code>1000x</code> <code>@container</code> + <code>max-*</code> + dark <code>resolve_with_selector_ctx()</code></td><td class="num-col">183.98 us</td><td>~184 ns / style</td></tr>
      <tr><td><code>1000x</code> live <code>@theme</code> variable <code>resolve()</code></td><td class="num-col">199.47 us</td><td>~199 ns / style</td></tr>
      <tr><td><code>1000-node</code> responsive + dark <code>resolve + view()</code></td><td class="num-col">605.76 us</td><td>~0.61 us / node</td></tr>
      <tr><td><code>1000-node</code> static card <code>view()</code></td><td class="num-col">632.20 us</td><td>~0.63 us / node</td></tr>
      <tr><td><code>1000-node</code> native <code>.tw()</code> <code>button</code> + <code>text</code> + <code>container</code></td><td class="num-col">683.94 us</td><td>~0.68 us / node</td></tr>
    </tbody>
  </table>
</div>

<h2>Running the Benchmark Suite Locally</h2>
{code_block("cargo test --release -p iss --test perf_bench -- --test-threads=1 --nocapture", lang="bash", label="Shell")}
""",
        },
    ]


def build_core_concepts() -> list[dict]:
    """Return all 5 Tailwind CSS v4 Core Concept page specs."""
    return [
        {
            "slug": "styling-with-utilities",
            "nav_title": "Styling with Utilities",
            "title": "Styling with Utility Classes (tw!(), calc(), /alpha, !) | ISS",
            "card_desc": "Compile-time tw!() validation, arbitrary values, calc(), /alpha color opacity, and trailing ! important modifiers.",
            "description": "Learn Tailwind CSS v4 utility syntax in ISS: compile-time tw!() validation, typo suggestions, arbitrary values, calc(), /alpha modifiers, and trailing ! important.",
            "keywords": "tw! arbitrary values calc() alpha opacity important modifier compile-time validation",
            "body_html": f"""\
<span class="page-eyebrow">Core Concept &middot; 1 of 5</span>
<h1>Styling with Utility Classes</h1>
<p class="lead">Compose complex Iced interfaces directly from atomic Tailwind CSS v4 classes. Every <code>tw!()</code> call validates class names, arbitrary expressions, and variant chains at compile time.</p>

<h2>Compile-Time Validation &amp; Typo Diagnostics</h2>
<p>The <code>tw!()</code> proc-macro runs the exact same parser used by <code>iss-core</code> during compilation. Misspelled utilities or Tailwind v3 legacy names fail fast with clear suggestions:</p>
{code_block(
'''use iss::tw;

// Valid Tailwind CSS v4 utility string -> static 8-byte TwStyle handle
let card = tw!("p-5 bg-zinc-900/90 border border-zinc-800 rounded-2xl shadow-lg");

// Compile-time error with closest-match suggestion:
// let typo = tw!("bg-zinc-900 rounded-xll");''',
lang="rust",
label="Compile-time validation",
)}

<h2>Arbitrary Values, <code>calc()</code>, and Custom Properties</h2>
<p>Bracketed arbitrary syntax works across spacing, sizing, colors, grids, transforms, shadows, and CSS math expressions:</p>
<div class="table-wrap">
  <table>
    <thead><tr><th>Feature</th><th><code>tw!()</code> Syntax</th><th>Meaning in ISS</th></tr></thead>
    <tbody>
      <tr><td>Arbitrary lengths</td><td><code>w-[280px]</code>, <code>p-[1.25rem]</code>, <code>top-[12%]</code></td><td>Exact pixel, rem (16px base), or percentage value</td></tr>
      <tr><td>CSS <code>calc()</code></td><td><code>w-[calc(100%-32px)]</code>, <code>h-[calc(50%+8px)]</code></td><td>Evaluated cleanly during Iced layout measurement</td></tr>
      <tr><td>Arbitrary colors</td><td><code>bg-[#0f172a]</code>, <code>text-[rgb(56,189,248)]</code></td><td>Parsed at compile time into packed RGBA <code>IssColor</code></td></tr>
      <tr><td>Opacity modifier</td><td><code>bg-sky-500/20</code>, <code>border-white/15</code>, <code>text-[#38bdf8]/80</code></td><td>Scales alpha channel cleanly with zero extra allocations</td></tr>
      <tr><td>Type disambiguation</td><td><code>bg-[length:200px_100px]</code>, <code>bg-[position:20%_40%]</code></td><td>Tailwind v4 hint syntax for ambiguous property types</td></tr>
      <tr><td>Important modifier</td><td><code>p-6!</code>, <code>bg-rose-500!</code>, <code>hover:text-white!</code></td><td>Tailwind v4 trailing <code>!</code> overrides base cascade rules</td></tr>
    </tbody>
  </table>
</div>

<h2>Mixing <code>tw!()</code> with Typed Builders</h2>
<p>Static <code>TwStyle</code> handles and owned <code>IssStyle</code> builders both implement <code>IntoIss</code> and pass into any <code>.tw(...)</code> or layout helper:</p>
{code_block(
'''use iced::widget::{container, text};
use iss::typed::*;

let header = container(text("Inspector").tw(tw!("text-sm font-semibold text-white")))
    .tw(
        IssStyle::new()
            .px(4)
            .py(3)
            .bg(palette::ZINC_900)
            .border_b()
            .border_color(palette::ZINC_800),
    );''',
lang="rust",
label="Mixing tw!() and IssStyle",
)}
""",
        },
        {
            "slug": "hover-focus-and-other-states",
            "nav_title": "Hover, Focus & Other States",
            "title": "Hover, Focus, Group, Peer & Structural States in Iced | ISS",
            "card_desc": "Interactive states, named group/<name> and peer/<name>, nth-* structural selectors, before:/after: pseudo-elements, ARIA, data-*, and RTL.",
            "description": "Use Tailwind CSS v4 hover:, focus:, group/peer, nth-*, *:*, has-*, not-*, before:/after: pseudo-elements, aria-*, data-*, and rtl: variants in Rust Iced.",
            "keywords": "hover focus focus-visible active disabled group peer first last odd even nth empty has not in before after placeholder marker first-letter aria data rtl ltr motion-reduce",
            "body_html": f"""\
<span class="page-eyebrow">Core Concept &middot; 2 of 5</span>
<h1>Hover, Focus, and Other States</h1>
<p class="lead">ISS implements Tailwind CSS v4's full selector engine in Iced: interactive states, named <code>group</code> and <code>peer</code> combinators, structural child selectors, rendered pseudo-elements, ARIA/data attributes, RTL flipping, and media preferences.</p>

<h2>Interactive &amp; Form States</h2>
<p>Stack variants in any order (for example <code>dark:hover:bg-zinc-800</code> or <code>disabled:opacity-50</code>). Supported states include <code>hover:</code>, <code>focus:</code>, <code>focus-visible:</code>, <code>focus-within:</code>, <code>active:</code>, <code>disabled:</code>, <code>enabled:</code>, <code>checked:</code>, <code>indeterminate:</code>, <code>required:</code>, <code>valid:</code>, <code>invalid:</code>, <code>in-range:</code>, <code>out-of-range:</code>, <code>placeholder-shown:</code>, <code>autofill:</code>, <code>read-only:</code>, <code>open:</code>, <code>inert:</code>, <code>visited:</code>, and <code>target:</code>.</p>

<h2><code>group</code>, <code>peer</code>, and Relational Selectors</h2>
<p>Mark an ancestor with <code>group</code> (or isolated <code>group/card</code>) and style descendants with <code>group-hover:*</code> or <code>group-hover/card:*</code>. Mark a preceding sibling with <code>peer</code> (or <code>peer/email</code>) to drive <code>peer-checked:*</code> or <code>peer-invalid:*</code> styles. ISS also supports <code>has-*</code>, <code>not-*</code>, and <code>in-*</code>.</p>
{code_block(
'''use iced::widget::{container, text};
use iss::{col_tw, tw, TwExt};

let card = col_tw(
    [
        text("Project Alpha").tw(tw!(
            "text-sm font-semibold text-zinc-100 group-hover/card:text-sky-400"
        )),
        text("Hover the card to highlight this label").tw(tw!(
            "text-xs text-zinc-400 group-hover/card:text-zinc-200"
        )),
    ],
    tw!("group/card p-4 bg-zinc-900 hover:bg-zinc-800/80 border border-zinc-800 rounded-xl gap-1"),
);''',
lang="rust",
label="Named group/<name> selector",
)}

<h2>Structural Selectors &amp; Child Combinators</h2>
<p>Inside <code>row_tw</code>, <code>col_tw</code>, <code>flex_tw</code>, <code>grid_tw</code>, and <code>list_tw</code>, ISS evaluates child positions automatically for <code>first:</code>, <code>last:</code>, <code>only:</code>, <code>odd:</code>, <code>even:</code>, <code>first-of-type:</code>, <code>last-of-type:</code>, <code>nth-*</code>, <code>nth-last-*</code>, <code>empty:</code>, direct-child <code>*:*</code>, and descendant <code>**:*</code>.</p>
{code_block(
'''use iced::widget::text;
use iss::{col_tw, tw, TwExt};

let rows = col_tw(
    items.iter().map(|label| {
        text(label.as_str()).tw(tw!(
            "w-full px-3 py-2 text-sm text-zinc-100 \
             odd:bg-zinc-900 even:bg-zinc-950 \
             first:rounded-t-lg last:rounded-b-lg not-first:border-t border-zinc-800"
        ))
    }),
    tw!("w-full *:px-3"),
);''',
lang="rust",
label="Structural selectors and direct-child *:*",
)}

<h2>Rendered Pseudo-Elements</h2>
<p>ISS renders real pseudo-element widgets via <code>IssPseudoBox</code>: <code>before:</code> and <code>after:</code> (with Tailwind v4 automatic default <code>content: ""</code>, in-flow badges, and rounded-clipped absolute overlays), <code>placeholder:</code>, <code>marker:</code>, <code>selection:</code>, <code>first-line:</code>, <code>first-letter:</code> (including drop-caps), <code>file:</code>, and <code>backdrop:</code>.</p>
{code_block(
'''use iced::widget::{container, text};
use iss::{tw, TwExt};

let callout = container(text("Verified build").tw(tw!("text-sm text-zinc-100")))
    .tw(tw!(
        "relative pl-4 py-2 pr-3 bg-zinc-900 rounded-lg overflow-hidden \
         before:absolute before:inset-y-0 before:left-0 before:w-1 before:bg-blue-500"
    ));''',
lang="rust",
label="before: accent bar pseudo-element",
)}

<h2>ARIA, Data Attributes, RTL &amp; Media Preferences</h2>
<div class="table-wrap">
  <table>
    <thead><tr><th>Category</th><th>Supported Prefixes</th><th>Runtime Source</th></tr></thead>
    <tbody>
      <tr><td>ARIA attributes</td><td><code>aria-expanded:</code>, <code>aria-selected:</code>, <code>aria-checked:</code>, <code>aria-[sort=ascending]:</code></td><td><code>IssNodeState::with_aria</code> / <code>SelectorEvalContext</code></td></tr>
      <tr><td>Data attributes</td><td><code>data-active:</code>, <code>data-[state=open]:</code>, <code>group-data-[...]:</code>, <code>peer-data-[...]:</code></td><td><code>IssNodeState::with_data</code></td></tr>
      <tr><td>Directionality</td><td><code>rtl:</code>, <code>ltr:</code> + automatic W3C logical flipping (<code>ps/pe</code>, <code>ms/me</code>, <code>rounded-s/e</code>, <code>border-s/e</code>)</td><td><code>dir_rtl(...)</code>, <code>dir_ltr(...)</code>, or <code>IssViewport::rtl()</code></td></tr>
      <tr><td>Media preferences</td><td><code>motion-safe:</code>, <code>motion-reduce:</code>, <code>contrast-more:</code>, <code>contrast-less:</code>, <code>forced-colors:</code>, <code>portrait:</code>, <code>landscape:</code></td><td><code>IssViewport::with_reduced_motion</code> / <code>with_contrast</code></td></tr>
    </tbody>
  </table>
</div>
""",
        },
        {
            "slug": "responsive-design",
            "nav_title": "Responsive Design",
            "title": "Responsive Breakpoints & Container Queries (@container) in Iced | ISS",
            "card_desc": "Viewport breakpoints (sm..2xl, max-*, ranges, min-/max-[...]) and layout-time @container / named @sm/<name> queries.",
            "description": "Build responsive Rust Iced layouts with Tailwind CSS v4 sm..2xl, max-* breakpoints, ranges, arbitrary min-/max-[...] widths, and @container queries.",
            "keywords": "responsive breakpoints sm md lg xl 2xl max-md min-[...] @container @sm @container/card ContainerQueryStack",
            "body_html": f"""\
<span class="page-eyebrow">Core Concept &middot; 3 of 5</span>
<h1>Responsive Design &amp; Container Queries</h1>
<p class="lead">Adapt desktop and embedded Iced UIs to both window width and enclosing container size using standard Tailwind CSS v4 viewport prefixes and layout-time <code>@container</code> queries.</p>

<h2>Viewport Breakpoints, Ranges &amp; Arbitrary Widths</h2>
<p>Resolve viewport rules with <code>IssViewport::new(window_width)</code> (or <code>IssViewport::with_theme(width, is_dark)</code>). ISS supports min-width, strict max-width, closed ranges, and arbitrary pixel/rem thresholds:</p>
<div class="table-wrap">
  <table>
    <thead><tr><th>Prefix</th><th>Condition</th><th>Typed Equivalent</th></tr></thead>
    <tbody>
      <tr><td><code>sm:</code> / <code>md:</code> / <code>lg:</code> / <code>xl:</code> / <code>2xl:</code></td><td><code>width &gt;= 640 / 768 / 1024 / 1280 / 1536 px</code></td><td><code>.sm(...)</code> .. <code>.xxl(...)</code></td></tr>
      <tr><td><code>max-sm:</code> .. <code>max-2xl:</code></td><td><code>width &lt; 640 .. 1536 px</code> (strict Tailwind v4 <code>&lt;</code>)</td><td><code>.max_sm(...)</code> .. <code>.max_2xl(...)</code></td></tr>
      <tr><td><code>md:max-xl:</code></td><td><code>768 px &lt;= width &lt; 1280 px</code></td><td><code>.md(|s| s.max_xl(...))</code></td></tr>
      <tr><td><code>min-[520px]:</code> / <code>max-[900px]:</code></td><td>Arbitrary viewport breakpoint in px or rem</td><td><code>.min_w_bp(520.0, ...)</code> / <code>.max_w_bp(900.0, ...)</code></td></tr>
    </tbody>
  </table>
</div>

<h2>Container Queries (<code>@container</code>)</h2>
<p>Mark any parent with <code>@container</code> (or a named container such as <code>@container/sidebar</code>). During Iced's layout pass, ISS pushes that container's actual measured width onto a zero-<code>unsafe</code> <code>ContainerQueryStack</code> so descendants respond to their real allotted width regardless of window size:</p>
<div class="table-wrap">
  <table>
    <thead><tr><th>Container Variant</th><th>Threshold</th><th>Named Form</th></tr></thead>
    <tbody>
      <tr><td><code>@3xs:</code> / <code>@2xs:</code> / <code>@xs:</code></td><td><code>256 / 288 / 320 px</code></td><td><code>@xs/card:</code></td></tr>
      <tr><td><code>@sm:</code> / <code>@md:</code> / <code>@lg:</code> / <code>@xl:</code></td><td><code>384 / 448 / 512 / 576 px</code></td><td><code>@sm/card:</code></td></tr>
      <tr><td><code>@2xl:</code> .. <code>@7xl:</code></td><td><code>672 .. 1280 px</code></td><td><code>@2xl/main:</code></td></tr>
      <tr><td><code>@max-sm:</code>, <code>@min-[300px]:</code>, <code>@max-[500px]:</code></td><td>Max-width and arbitrary container bounds</td><td><code>@max-[420px]/card:</code></td></tr>
    </tbody>
  </table>
</div>

{code_block(
'''use iced::widget::{container, text};
use iss::{col_tw, flex_tw, tw, IssViewport, TwExt};

let vp = IssViewport::with_theme(window_width, true);

let panel = col_tw(
    [flex_tw(
        [
            text("Workspace").tw(tw!("text-sm @sm/panel:text-lg font-semibold text-white")),
            container(text("Online").tw(tw!("text-xs text-emerald-300")))
                .tw(tw!("px-2 py-0.5 rounded-md bg-emerald-500/15")),
        ],
        tw!("w-full flex-col @sm/panel:flex-row items-start @sm/panel:items-center justify-between gap-2"),
    )],
    vp.tw(tw!("@container/panel w-full p-3 md:max-xl:p-5 bg-zinc-900 rounded-xl")),
);''',
lang="rust",
label="Viewport ranges + named @container/panel query",
)}
""",
        },
        {
            "slug": "dark-mode",
            "nav_title": "Dark Mode",
            "title": "Dark Mode & Scoped Themes (dark_scope, IssThemeMode) | ISS",
            "card_desc": "Global dark mode with IssViewport::with_theme plus nested dark_scope, light_scope, and theme_scope islands.",
            "description": "Configure dark mode in Rust Iced with ISS: IssViewport::with_theme, IssThemeMode::System/Class/DataAttribute, and nested dark_scope / light_scope subtrees.",
            "keywords": "dark mode dark: IssViewport with_theme IssThemeMode System Class DataAttribute dark_scope light_scope theme_scope",
            "body_html": f"""\
<span class="page-eyebrow">Core Concept &middot; 4 of 5</span>
<h1>Dark Mode &amp; Scoped Themes</h1>
<p class="lead">ISS supports both global viewport dark mode and arbitrarily nested dark/light subtrees (such as a dark sidebar or preview card inside a light window) with zero extra style recompilation.</p>

<h2>1. Global Dark Mode via <code>IssViewport</code></h2>
<p>Pass your application's current theme boolean into <code>IssViewport::with_theme(width, is_dark)</code> (or <code>IssViewport::dark(width)</code> / <code>IssViewport::light(width)</code>) and resolve styles with <code>vp.tw(...)</code>:</p>
{code_block(
'''use iced::widget::{container, text};
use iss::{tw, IssViewport, TwExt};

let vp = IssViewport::with_theme(1024.0, app.is_dark);

let card = container(
    text("Settings").tw(vp.tw(tw!("text-base font-semibold text-zinc-900 dark:text-white"))),
)
.tw(vp.tw(tw!(
    "p-5 rounded-xl bg-white dark:bg-zinc-900 border border-zinc-200 dark:border-zinc-800"
)));''',
lang="rust",
label="Global viewport dark mode",
)}

<h2>2. Strategy Selection: <code>IssThemeMode</code></h2>
<div class="table-wrap">
  <table>
    <thead><tr><th>Mode</th><th>Viewport Helper</th><th>CSS Equivalent</th></tr></thead>
    <tbody>
      <tr><td><code>IssThemeMode::System</code></td><td>Default (<code>IssViewport::with_theme</code>)</td><td><code>@media (prefers-color-scheme: dark)</code></td></tr>
      <tr><td><code>IssThemeMode::Class</code></td><td><code>vp.with_class_dark_mode()</code></td><td><code>@custom-variant dark (&amp;:where(.dark, .dark *));</code></td></tr>
      <tr><td><code>IssThemeMode::DataAttribute</code></td><td><code>vp.with_data_theme_dark_mode()</code></td><td><code>@custom-variant dark (&amp;:where([data-theme=dark], [data-theme=dark] *));</code></td></tr>
    </tbody>
  </table>
</div>

<h2>3. Scoped Subtrees: <code>dark_scope</code>, <code>light_scope</code>, <code>theme_scope</code></h2>
<p>Wrap any subtree in <code>dark_scope(...)</code>, <code>light_scope(...)</code>, or <code>theme_scope(is_dark, child)</code>. Descendants read the nearest enclosing scope during layout and draw without needing <code>vp.tw(...)</code> on every leaf:</p>
{code_block(
'''use iced::widget::{container, text};
use iss::{col_tw, dark_scope, light_scope, tw, TwExt};

let page = col_tw(
    [
        // Light root panel
        container(text("Light Root").tw(tw!("text-zinc-900 dark:text-white")))
            .tw(tw!("p-4 bg-white dark:bg-zinc-900 rounded-xl")),
        // Dark panel inside light root, containing a light island
        dark_scope(col_tw(
            [
                text("Dark Panel").tw(tw!("text-zinc-900 dark:text-white font-semibold")),
                light_scope(
                    container(text("Light Island").tw(tw!("text-zinc-900 dark:text-white")))
                        .tw(tw!("p-3 bg-white dark:bg-zinc-800 rounded-lg")),
                ),
            ],
            tw!("p-4 gap-3 bg-white dark:bg-zinc-950 rounded-xl border border-zinc-800"),
        )),
    ],
    tw!("w-full p-5 gap-4 bg-zinc-100"),
);''',
lang="rust",
label="Nested light root -> dark panel -> light island",
)}
""",
        },
        {
            "slug": "theme-variables",
            "nav_title": "Theme Variables (@theme)",
            "title": "Theme Variables (@theme, IssTheme, (--var)) in Iced | ISS",
            "card_desc": "Define @theme design tokens with theme!() or IssTheme, propagate live via theme_provider, and resolve (--var)/alpha and var() fallbacks.",
            "description": "Use Tailwind CSS v4 @theme variables in Rust Iced with IssTheme, theme!(), theme_provider, (--var), (--var)/alpha, and nested var(--a, fallback).",
            "keywords": "@theme IssTheme theme! theme_provider --color --spacing --radius (--var) var() fallback dynamic theming",
            "body_html": f"""\
<span class="page-eyebrow">Core Concept &middot; 5 of 5</span>
<h1>Theme Variables (<code>@theme</code>)</h1>
<p class="lead">Define live design tokens with <code>IssTheme</code> or Tailwind CSS v4 <code>@theme</code> syntax via <code>theme!()</code>, then swap themes at runtime with <code>theme_provider</code> without recompiling or re-parsing utilities.</p>

<h2>Supported <code>@theme</code> Namespaces</h2>
<p><code>IssTheme</code> supports every Tailwind CSS v4 token namespace: <code>--color-*</code>, <code>--spacing</code>, <code>--spacing-*</code>, <code>--radius-*</code>, <code>--font-*</code>, <code>--text-*</code>, <code>--shadow-*</code>, <code>--ease-*</code>, <code>--breakpoint-*</code>, <code>--container-*</code>, plus arbitrary custom variables (<code>--*</code>).</p>

<h2>Defining a Theme with <code>theme!()</code> or Rust Methods</h2>
<div class="two-col">
  <div>
    {code_block(
'''use std::sync::Arc;
use iss::theme;

let cobalt = Arc::new(theme!(
    r#"@theme {
        --color-surface: #0f172a;
        --color-primary: #38bdf8;
        --color-fg: #f8fafc;
        --color-border: #1e3a5f;
        --spacing-card: 16px;
        --radius-card: 14px;
    }"#
));''',
lang="rust",
label="CSS @theme syntax",
    )}
  </div>
  <div>
    {code_block(
'''use std::sync::Arc;
use iss::{palette, IssTheme};

let emerald = Arc::new(
    IssTheme::new()
        .color("surface", palette::ZINC_950)
        .color("primary", palette::EMERALD_400)
        .color("fg", palette::ZINC_50)
        .color("border", palette::ZINC_800)
        .spacing("card", 16.0)
        .radius("card", 14.0),
);''',
lang="rust",
label="Typed IssTheme builder",
    )}
  </div>
</div>

<h2>Live Token Syntax &amp; Fallbacks</h2>
<div class="table-wrap">
  <table>
    <thead><tr><th>Syntax</th><th>Example</th><th>Behavior</th></tr></thead>
    <tbody>
      <tr><td>Shorthand <code>(--var)</code></td><td><code>bg-(--color-surface)</code>, <code>p-(--spacing-card)</code>, <code>rounded-(--radius-card)</code></td><td>Resolves token live from nearest <code>theme_provider</code> or <code>IssViewport::with_theme_tokens</code></td></tr>
      <tr><td>Alpha modifier <code>(--var)/alpha</code></td><td><code>bg-(--color-primary)/20</code>, <code>hover:bg-(--color-primary)/85</code></td><td>Applies opacity dynamically to resolved token color</td></tr>
      <tr><td>Fallback <code>[var(--a, fallback)]</code></td><td><code>bg-[var(--color-accent,#2563eb)]</code>, <code>p-[var(--pad,12px)]</code></td><td>Uses fallback value when the custom property is absent</td></tr>
      <tr><td>Nested <code>var()</code> fallbacks</td><td><code>text-[var(--fg-brand,var(--fg-default,#f8fafc))]</code></td><td>Walks balanced nested <code>var()</code> fallbacks deterministically</td></tr>
      <tr><td>Typed builder methods</td><td><code>.bg_var("--color-surface")</code>, <code>.bg_var_alpha("--color-primary", 0.2)</code></td><td>Zero-alloc FNV-1a hashed binding on <code>IssStyle</code></td></tr>
    </tbody>
  </table>
</div>

<h2>Runtime Re-Theming with <code>theme_provider</code></h2>
{code_block(
'''use iced::widget::{button, text};
use iss::{col_tw, theme_provider, tw, TwExt};

// Swap `active_theme: Arc<IssTheme>` in app state to re-theme the whole subtree live
let view = theme_provider(
    app.active_theme.clone(),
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
);''',
lang="rust",
label="Live theme_provider subtree",
)}

<p>Themes compose cleanly via <code>parent.merge(&amp;child)</code> and export back to standard CSS custom properties via <code>theme.to_css_vars()</code>.</p>
""",
        },
    ]
