#!/usr/bin/env python3
"""Generate Astro Starlight configuration and MDX docs pages for ISS.

Reads structured utility metadata from tools/docs_data/ and PARITY.md, emits:
  - website/astro.config.mjs (with 15 collapsible utility sidebar groups)
  - website/src/content/docs/index.mdx (Hero v2 splash page)
  - website/src/content/docs/guides/*.mdx (6 guides)
  - website/src/content/docs/core-concepts/*.mdx (5 core concepts)
  - website/src/content/docs/utilities/*.mdx (directory + all 184 utilities)
  - website/public/assets/og-card.png (1200x630 Royal Orchid Dusk OG card, <= 80 KB)
"""

from __future__ import annotations

from collections import defaultdict
import json
import os
import re
import shutil
import sys

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.dirname(SCRIPT_DIR)
if SCRIPT_DIR not in sys.path:
    sys.path.insert(0, SCRIPT_DIR)

from docs_data.guides import parse_parity_md
from docs_data.utilities_a import SECTIONS_A, UTILITIES_A
from docs_data.utilities_b import SECTIONS_B, UTILITIES_B

ALL_SECTIONS = SECTIONS_A + SECTIONS_B
ALL_UTILITIES = UTILITIES_A + UTILITIES_B

WEBSITE_DIR = os.path.join(REPO_ROOT, "website")
DOCS_CONTENT_DIR = os.path.join(WEBSITE_DIR, "src", "content", "docs")

# Live interactive Rust Iced + ISS WASM canvases for select utility pages.
LIVE_UTILITY_DEMOS: dict[str, dict[str, object]] = {
    "cursor": {
        "demoId": "util-cursor",
        "poster": "util-cursor.webp",
        "width": 520,
        "height": 196,
        "caption": "Hover each tile to inspect live Iced mouse::Interaction CSS cursors",
    },
    "background-color": {
        "demoId": "util-background-color",
        "poster": "util-background-color.webp",
        "width": 520,
        "height": 196,
        "caption": "Click swatch pills to switch live ISS background colors in Iced",
    },
    "opacity": {
        "demoId": "util-opacity",
        "poster": "opacity-100.webp",
        "width": 520,
        "height": 188,
        "caption": "Click pills inside Iced to test live subtree opacity compositing",
    },
    "box-shadow": {
        "demoId": "util-box-shadow",
        "poster": "shadow-2xl.webp",
        "width": 520,
        "height": 188,
        "caption": "Click presets to toggle live ISS drop shadows in iced_tiny_skia",
    },
    "backdrop-filter-blur": {
        "demoId": "util-backdrop-blur",
        "poster": "backdrop-blur-xl.webp",
        "width": 520,
        "height": 188,
        "caption": "Click blur presets to adjust live frosted-glass backdrop filtering in Iced",
    },
    "scale": {
        "demoId": "util-scale",
        "poster": "scale-110.webp",
        "width": 520,
        "height": 188,
        "caption": "Click scale presets to transform the live Iced widget",
    },
    "rotate": {
        "demoId": "util-rotate",
        "poster": "rotate-6.webp",
        "width": 520,
        "height": 188,
        "caption": "Click angle presets to rotate the live Iced widget",
    },
}

# Multi-frame interactive real iced_tiny_skia render sets for 17 key utilities.
INTERACTIVE_FRAMES: dict[str, list[dict[str, str]]] = {
    "padding": [
        {"label": "p-2", "src": "padding-p2.webp", "twClass": "p-2", "typedCall": ".p(2)"},
        {"label": "p-4", "src": "padding-p4.webp", "twClass": "p-4", "typedCall": ".p(4)"},
        {"label": "p-6", "src": "padding-p6.webp", "twClass": "p-6", "typedCall": ".p(6)"},
        {"label": "p-8", "src": "padding-p8.webp", "twClass": "p-8", "typedCall": ".p(8)"},
        {"label": "px-8 py-3", "src": "padding-sides.webp", "twClass": "px-8 py-3", "typedCall": ".px(8).py(3)"},
    ],
    "margin": [
        {"label": "m-2", "src": "margin-m2.webp", "twClass": "m-2", "typedCall": ".m(2)"},
        {"label": "m-4", "src": "margin-m4.webp", "twClass": "m-4", "typedCall": ".m(4)"},
        {"label": "m-6", "src": "margin-m6.webp", "twClass": "m-6", "typedCall": ".m(6)"},
        {"label": "m-8", "src": "margin-m8.webp", "twClass": "m-8", "typedCall": ".m(8)"},
    ],
    "flex-direction": [
        {"label": "flex-row", "src": "flex-row.webp", "twClass": "flex-row", "typedCall": ".flex_row()"},
        {"label": "flex-row-reverse", "src": "flex-row-reverse.webp", "twClass": "flex-row-reverse", "typedCall": ".flex_row_reverse()"},
        {"label": "flex-col", "src": "flex-col.webp", "twClass": "flex-col", "typedCall": ".flex_col()"},
    ],
    "justify-content": [
        {"label": "justify-start", "src": "justify-start.webp", "twClass": "justify-start", "typedCall": ".justify_start()"},
        {"label": "justify-center", "src": "justify-center.webp", "twClass": "justify-center", "typedCall": ".justify_center()"},
        {"label": "justify-between", "src": "justify-between.webp", "twClass": "justify-between", "typedCall": ".justify_between()"},
        {"label": "justify-end", "src": "justify-end.webp", "twClass": "justify-end", "typedCall": ".justify_end()"},
    ],
    "align-items": [
        {"label": "items-start", "src": "items-start.webp", "twClass": "items-start", "typedCall": ".items_start()"},
        {"label": "items-center", "src": "items-center.webp", "twClass": "items-center", "typedCall": ".items_center()"},
        {"label": "items-end", "src": "items-end.webp", "twClass": "items-end", "typedCall": ".items_end()"},
    ],
    "gap": [
        {"label": "gap-2", "src": "gap-2.webp", "twClass": "gap-2", "typedCall": ".gap(2)"},
        {"label": "gap-4", "src": "gap-4.webp", "twClass": "gap-4", "typedCall": ".gap(4)"},
        {"label": "gap-8", "src": "gap-8.webp", "twClass": "gap-8", "typedCall": ".gap(8)"},
    ],
    "border-radius": [
        {"label": "rounded-none", "src": "rounded-none.webp", "twClass": "rounded-none", "typedCall": ".rounded_none()"},
        {"label": "rounded-md", "src": "rounded-md.webp", "twClass": "rounded-md", "typedCall": ".rounded_md()"},
        {"label": "rounded-xl", "src": "rounded-xl.webp", "twClass": "rounded-xl", "typedCall": ".rounded_xl()"},
        {"label": "rounded-full", "src": "rounded-full.webp", "twClass": "rounded-full", "typedCall": ".rounded_full()"},
    ],
    "box-shadow": [
        {"label": "shadow-sm", "src": "shadow-sm.webp", "twClass": "shadow-sm", "typedCall": ".shadow_sm()"},
        {"label": "shadow-lg", "src": "shadow-lg.webp", "twClass": "shadow-lg", "typedCall": ".shadow_lg()"},
        {"label": "shadow-2xl", "src": "shadow-2xl.webp", "twClass": "shadow-2xl", "typedCall": ".shadow_2xl()"},
        {"label": "shadow-violet", "src": "shadow-violet.webp", "twClass": "shadow-xl shadow-violet-600/50", "typedCall": ".shadow_xl().shadow_color(...)"},
    ],
    "backdrop-filter-blur": [
        {"label": "none", "src": "backdrop-blur-none.webp", "twClass": "backdrop-blur-none", "typedCall": ".backdrop_blur_none()"},
        {"label": "sm", "src": "backdrop-blur-sm.webp", "twClass": "backdrop-blur-sm", "typedCall": ".backdrop_blur_sm()"},
        {"label": "md", "src": "backdrop-blur-md.webp", "twClass": "backdrop-blur-md", "typedCall": ".backdrop_blur_md()"},
        {"label": "xl", "src": "backdrop-blur-xl.webp", "twClass": "backdrop-blur-xl", "typedCall": ".backdrop_blur_xl()"},
    ],
    "opacity": [
        {"label": "opacity-25", "src": "opacity-25.webp", "twClass": "opacity-25", "typedCall": ".opacity(0.25)"},
        {"label": "opacity-50", "src": "opacity-50.webp", "twClass": "opacity-50", "typedCall": ".opacity(0.50)"},
        {"label": "opacity-75", "src": "opacity-75.webp", "twClass": "opacity-75", "typedCall": ".opacity(0.75)"},
        {"label": "opacity-100", "src": "opacity-100.webp", "twClass": "opacity-100", "typedCall": ".opacity(1.0)"},
    ],
    "scale": [
        {"label": "scale-75", "src": "scale-75.webp", "twClass": "scale-75", "typedCall": ".scale(0.75)"},
        {"label": "scale-100", "src": "scale-100.webp", "twClass": "scale-100", "typedCall": ".scale(1.0)"},
        {"label": "scale-110", "src": "scale-110.webp", "twClass": "scale-110", "typedCall": ".scale(1.10)"},
        {"label": "scale-125", "src": "scale-125.webp", "twClass": "scale-125", "typedCall": ".scale(1.25)"},
    ],
    "rotate": [
        {"label": "rotate-0", "src": "rotate-0.webp", "twClass": "rotate-0", "typedCall": ".rotate(0.0)"},
        {"label": "rotate-6", "src": "rotate-6.webp", "twClass": "rotate-6", "typedCall": ".rotate(6.0)"},
        {"label": "rotate-12", "src": "rotate-12.webp", "twClass": "rotate-12", "typedCall": ".rotate(12.0)"},
        {"label": "rotate-45", "src": "rotate-45.webp", "twClass": "rotate-45", "typedCall": ".rotate(45.0)"},
    ],
    "font-size": [
        {"label": "text-xs", "src": "text-xs.webp", "twClass": "text-xs", "typedCall": ".text_xs()"},
        {"label": "text-sm", "src": "text-sm.webp", "twClass": "text-sm", "typedCall": ".text_sm()"},
        {"label": "text-lg", "src": "text-lg.webp", "twClass": "text-lg", "typedCall": ".text_lg()"},
        {"label": "text-2xl", "src": "text-2xl.webp", "twClass": "text-2xl", "typedCall": ".text_2xl()"},
    ],
    "font-weight": [
        {"label": "font-normal", "src": "font-normal.webp", "twClass": "font-normal", "typedCall": ".font_normal()"},
        {"label": "font-medium", "src": "font-medium.webp", "twClass": "font-medium", "typedCall": ".font_medium()"},
        {"label": "font-semibold", "src": "font-semibold.webp", "twClass": "font-semibold", "typedCall": ".font_semibold()"},
        {"label": "font-bold", "src": "font-bold.webp", "twClass": "font-bold", "typedCall": ".font_bold()"},
    ],
    "background-image": [
        {"label": "linear-to-r", "src": "bg-grad-r.webp", "twClass": "bg-linear-to-r from-violet-600 to-fuchsia-200", "typedCall": ".bg_linear_to_r(...)"},
        {"label": "linear-to-br", "src": "bg-grad-br.webp", "twClass": "bg-linear-to-br from-indigo-600 to-pink-300", "typedCall": ".bg_linear_to_br(...)"},
        {"label": "radial", "src": "bg-grad-radial.webp", "twClass": "bg-radial from-fuchsia-300 to-[#161124]", "typedCall": ".bg_radial()"},
        {"label": "conic", "src": "bg-grad-conic.webp", "twClass": "bg-conic from-violet-600 via-fuchsia-300", "typedCall": ".bg_conic()"},
    ],
    "border-style": [
        {"label": "solid", "src": "border-solid.webp", "twClass": "border-solid", "typedCall": ".border_solid()"},
        {"label": "dashed", "src": "border-dashed.webp", "twClass": "border-dashed", "typedCall": ".border_dashed()"},
        {"label": "dotted", "src": "border-dotted.webp", "twClass": "border-dotted", "typedCall": ".border_dotted()"},
        {"label": "double", "src": "border-double.webp", "twClass": "border-double", "typedCall": ".border_double()"},
    ],
    "filter-blur": [
        {"label": "blur-none", "src": "blur-none.webp", "twClass": "blur-none", "typedCall": ".blur_none()"},
        {"label": "blur-xs", "src": "blur-xs.webp", "twClass": "blur-xs", "typedCall": ".blur_xs()"},
        {"label": "blur-sm", "src": "blur-sm.webp", "twClass": "blur-sm", "typedCall": ".blur_sm()"},
        {"label": "blur-md", "src": "blur-md.webp", "twClass": "blur-md", "typedCall": ".blur_md()"},
    ],
}


def strip_em_dashes(s: str) -> str:
    return s.replace("\u2014", " - ").replace("\u2013", "-")


def md_code_cell(val: str) -> str:
    """Format a Markdown table inline code cell safely (escaping pipe chars)."""
    clean = strip_em_dashes(val).replace("|", "\\|")
    if "`" in clean:
        return f"`` {clean} ``"
    return f"`{clean}`"


def html_note_to_md(note: str) -> str:
    """Convert simple <code>...</code> / <strong>...</strong> notes cleanly to Markdown."""
    s = strip_em_dashes(note)
    s = re.sub(r"<code>(.*?)</code>", lambda m: f"`{m.group(1)}`", s)
    s = re.sub(r"<strong>(.*?)</strong>", lambda m: f"**{m.group(1)}**", s)
    s = s.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">")
    # Escape stray angle brackets outside backticks so MDX does not parse them as JSX tags
    parts = re.split(r"(`[^`]*`)", s)
    for idx in range(0, len(parts), 2):
        parts[idx] = parts[idx].replace("<", "&lt;").replace(">", "&gt;")
    return "".join(parts)


def yaml_str(s: str) -> str:
    return json.dumps(strip_em_dashes(s), ensure_ascii=False)


def write_text(path: str, content: str) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    cleaned = strip_em_dashes(content)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(cleaned)


def write_astro_config(utilities_by_section: dict[str, list[dict]]) -> None:
    util_groups = [
        {"label": "Overview", "slug": "utilities"},
    ]
    for sec in ALL_SECTIONS:
        items = [
            {"label": u["title"], "slug": f"utilities/{u['slug']}"}
            for u in utilities_by_section[sec["slug"]]
        ]
        util_groups.append(
            {
                "label": sec["title"],
                "collapsed": True,
                "items": items,
            }
        )

    sidebar = [
        {
            "label": "Guides",
            "items": [
                {"label": "Getting Started", "slug": "guides/getting-started"},
                {"label": "Native .tw() Ergonomics", "slug": "guides/native-tw"},
                {"label": "Typed Builders", "slug": "guides/typed-builders"},
                {"label": "Rendering & Features", "slug": "guides/rendering-and-features"},
                {"label": "Parity Report", "slug": "guides/parity"},
                {"label": "Benchmarks & Memory", "slug": "guides/benchmarks"},
            ],
        },
        {
            "label": "Core Concepts",
            "items": [
                {"label": "Styling with Utilities", "slug": "core-concepts/styling-with-utilities"},
                {"label": "Hover, Focus & States", "slug": "core-concepts/hover-focus-and-other-states"},
                {"label": "Responsive & Container Queries", "slug": "core-concepts/responsive-design"},
                {"label": "Dark Mode", "slug": "core-concepts/dark-mode"},
                {"label": "Theme Variables", "slug": "core-concepts/theme-variables"},
            ],
        },
        {
            "label": "Utilities",
            "items": util_groups,
        },
    ]

    sidebar_json = json.dumps(sidebar, indent=2)
    config_src = f"""import {{ defineConfig }} from 'astro/config';
import starlight from '@astrojs/starlight';

export default defineConfig({{
  site: 'https://worldssmalleststudio.github.io',
  base: '/iss',
  outDir: '../docs',
  trailingSlash: 'always',
  integrations: [
    starlight({{
      title: 'ISS',
      description: 'Compile-time Tailwind CSS v4 utility classes and typed Rust builders for Iced.',
      logo: {{
        src: './src/assets/iss-logo.svg',
        alt: 'ISS',
      }},
      favicon: '/favicon.svg',
      social: [
        {{
          icon: 'github',
          label: 'GitHub',
          href: 'https://github.com/worldssmalleststudio/iss',
        }},
      ],
      customCss: ['./src/styles/custom.css'],
      head: [
        {{
          tag: 'link',
          attrs: {{ rel: 'preconnect', href: 'https://fonts.googleapis.com' }},
        }},
        {{
          tag: 'link',
          attrs: {{ rel: 'preconnect', href: 'https://fonts.gstatic.com', crossorigin: '' }},
        }},
        {{
          tag: 'link',
          attrs: {{
            rel: 'stylesheet',
            href: 'https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@400;500&family=Reddit+Sans:wght@400..700&display=swap',
          }},
        }},
        {{
          tag: 'meta',
          attrs: {{ property: 'og:type', content: 'website' }},
        }},
        {{
          tag: 'meta',
          attrs: {{ property: 'og:site_name', content: 'ISS' }},
        }},
        {{
          tag: 'meta',
          attrs: {{
            property: 'og:image',
            content: 'https://worldssmalleststudio.github.io/iss/assets/og-card.png',
          }},
        }},
        {{
          tag: 'meta',
          attrs: {{ property: 'og:image:width', content: '1200' }},
        }},
        {{
          tag: 'meta',
          attrs: {{ property: 'og:image:height', content: '630' }},
        }},
        {{
          tag: 'meta',
          attrs: {{ name: 'twitter:card', content: 'summary_large_image' }},
        }},
        {{
          tag: 'meta',
          attrs: {{
            name: 'twitter:image',
            content: 'https://worldssmalleststudio.github.io/iss/assets/og-card.png',
          }},
        }},
      ],
      sidebar: {sidebar_json},
    }}),
  ],
}});
"""
    write_text(os.path.join(WEBSITE_DIR, "astro.config.mjs"), config_src)


def write_home_page() -> None:
    mdx = """---
title: ISS - Tailwind for Rust Iced
description: Compile-time Tailwind CSS v4 utility classes and typed Rust builders for Iced. Zero runtime parsing.
template: splash
tableOfContents: false
pagefind: false
---

import HeroShowcase from '../../components/HeroShowcase.astro';

<HeroShowcase />
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "index.mdx"), mdx)


def write_guides() -> None:
    # 1. Getting Started
    getting_started = """---
title: Getting Started
description: Add ISS to a Rust Iced project and style native widgets with compile-time tw!() classes or iss::typed builders.
---

import { Tabs, TabItem, CardGrid, LinkCard } from '@astrojs/starlight/components';
import IssLiveCanvas from '../../../components/IssLiveCanvas.astro';

Style native Iced widgets with compile-time validated Tailwind CSS v4 utility classes or strongly typed Rust builders over one shared style IR.

## 1. Install ISS

Add `iced` and `iss` to your `Cargo.toml`, or run `cargo add iss`. Default features enable both `wgpu` and `tiny-skia` so gradients, masks, filters, and transforms render out of the box.

```toml
[dependencies]
iced = "0.13"
iss = "0.1.0"
```

## 2. Style a Native Iced Widget

Import `TwExt` and call `.tw(...)` directly on native Iced widgets such as `container`, `text`, `button`, `text_input`, `checkbox`, and `scrollable`. Hover and click **Unlock** below to interact with the live Rust Iced widget compiled to WebAssembly.

<IssLiveCanvas
  demoId="vault-card"
  poster="getting-started-vault-card.webp"
  width={520}
  height={176}
  alt="Interactive Vault card widget with Unlock button rendered live by Rust Iced and ISS"
  caption="Hover and click Unlock to toggle live locked/unlocked state in Rust Iced (iced_tiny_skia)"
/>

<Tabs syncKey="api">
  <TabItem label="tw!()">
```rust
use iced::widget::{button, container, text, Space};
use iss::{box_tw, col_tw, row_tw, tw, TwExt};

#[derive(Clone)]
enum Message {
    ToggleLock,
}

fn view<'a>(unlocked: bool) -> iced::Element<'a, Message> {
    let status = if unlocked {
        row_tw(
            [
                box_tw(Space::new(0, 0), tw!("w-2 h-2 rounded-full bg-emerald-400")),
                text("Keyring unlocked").tw(tw!("text-xs font-medium text-emerald-300")),
            ],
            tw!("items-center gap-1.5"),
        )
    } else {
        text("Encrypted keyring locked").tw(tw!("text-xs text-zinc-400"))
    };

    let action = if unlocked {
        button(text("Lock").tw(tw!("text-sm font-semibold text-zinc-950")))
            .on_press(Message::ToggleLock)
            .tw(tw!("px-4 py-2 bg-emerald-400 hover:bg-emerald-300 active:bg-emerald-500 rounded-lg cursor-pointer"))
    } else {
        button(text("Unlock").tw(tw!("text-sm font-semibold text-zinc-950")))
            .on_press(Message::ToggleLock)
            .tw(tw!("px-4 py-2 bg-amber-400 hover:bg-amber-300 active:bg-amber-500 rounded-lg cursor-pointer"))
    };

    container(row_tw(
        [
            col_tw([text("Vault").tw(tw!("text-base font-bold text-white")), status], tw!("gap-0.5")),
            action,
        ],
        tw!("w-full items-center justify-between gap-3"),
    ))
    .tw(if unlocked {
        tw!("w-[400px] p-5 bg-zinc-900 border border-emerald-500/40 rounded-2xl shadow-xl")
    } else {
        tw!("w-[400px] p-5 bg-zinc-900 border border-zinc-800 rounded-2xl shadow-xl")
    })
}
```
  </TabItem>
  <TabItem label="iss::typed">
```rust
use iced::widget::{button, container, text, Space};
use iss::typed::*;

#[derive(Clone)]
enum Message {
    ToggleLock,
}

fn view<'a>(unlocked: bool) -> iced::Element<'a, Message> {
    let card = IssStyle::new()
        .w_px(400.0)
        .p(5)
        .bg(palette::ZINC_900)
        .border()
        .border_color(if unlocked { palette::EMERALD_500.alpha(0.4) } else { palette::ZINC_800 })
        .rounded_2xl()
        .shadow_xl();

    let btn_style = if unlocked {
        IssStyle::new()
            .px(4)
            .py(2)
            .bg(palette::EMERALD_400)
            .hover(|s| s.bg(palette::EMERALD_300))
            .active(|s| s.bg(palette::EMERALD_500))
            .rounded_lg()
            .cursor_pointer()
    } else {
        IssStyle::new()
            .px(4)
            .py(2)
            .bg(palette::AMBER_400)
            .hover(|s| s.bg(palette::AMBER_300))
            .active(|s| s.bg(palette::AMBER_500))
            .rounded_lg()
            .cursor_pointer()
    };

    let status = if unlocked {
        row_tw(
            [
                box_tw(Space::new(0, 0), IssStyle::new().w(2).h(2).rounded_full().bg(palette::EMERALD_400)),
                text("Keyring unlocked").tw(IssStyle::new().text_xs().font_medium().text_color(palette::EMERALD_300)),
            ],
            IssStyle::new().items_center().gap(1.5),
        )
    } else {
        text("Encrypted keyring locked").tw(IssStyle::new().text_xs().text_color(palette::ZINC_400))
    };

    container(row_tw(
        [
            col_tw(
                [
                    text("Vault").tw(IssStyle::new().text_base().font_bold().text_color(palette::WHITE)),
                    status,
                ],
                IssStyle::new().gap(0.5),
            ),
            button(text(if unlocked { "Lock" } else { "Unlock" }).tw(IssStyle::new().text_sm().font_semibold().text_color(palette::ZINC_950)))
                .on_press(Message::ToggleLock)
                .tw(btn_style),
        ],
        IssStyle::new().w_full().items_center().justify_between().gap(3),
    ))
    .tw(card)
}
```
  </TabItem>
</Tabs>

## 3. Compile-Time Validation

`tw!()` parses every utility class during compilation and folds static styles into `.rodata`. Unknown classes or typos fail at compile time with closest-match suggestions.

```rust
use iss::{tw, TwStyle};

// 8-byte Copy handle backed by static .rodata
const CARD: TwStyle = tw!("p-4 bg-zinc-900 border border-zinc-800 rounded-xl shadow-md");

// Compile-time error: unknown Tailwind class `bg-banana-500`
// let bad = tw!("p-4 bg-banana-500");
```

## Next Steps

<CardGrid>
  <LinkCard
    title="Native .tw() Ergonomics"
    description="Attach styles directly to native widgets or upgrade cleanly to flex_tw and grid_tw."
    href="/iss/guides/native-tw/"
  />
  <LinkCard
    title="Typed Builders"
    description="Use iss::typed::* and iss::short::* for full rust-analyzer autocomplete."
    href="/iss/guides/typed-builders/"
  />
  <LinkCard
    title="Hover, Focus & States"
    description="Compose interactive states, group/peer combinators, and rendered pseudo-elements."
    href="/iss/core-concepts/hover-focus-and-other-states/"
  />
  <LinkCard
    title="Browse Utilities"
    description="Explore every utility section with real Iced renders and reference tables."
    href="/iss/utilities/"
  />
</CardGrid>
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "guides", "getting-started.mdx"), getting_started)

    # 2. Native .tw() Ergonomics
    native_tw = """---
title: Native .tw() Ergonomics
description: Attach Tailwind CSS v4 styles directly to native Iced button, text, container, text_input, checkbox, scrollable, and svg widgets via TwExt.
---

import { Tabs, TabItem } from '@astrojs/starlight/components';
import IssLiveCanvas from '../../../components/IssLiveCanvas.astro';

`TwExt` attaches ISS styles directly onto native Iced widgets with zero redundant wrapper layers on the fast path, while layout helpers power multi-child CSS Flexbox, Grid, and selector propagation.

<IssLiveCanvas
  demoId="guide-native-tw"
  poster="util-accent-color.webp"
  width={520}
  height={184}
  alt="Live interactive native Iced text_input, button, and checkbox styled with .tw()"
  caption="Type in the input, toggle the checkbox, and click Save directly inside Rust Iced"
/>

## Native Widgets Supporting `.tw(...)`

Any widget implementing `TwExt` accepts compile-time `tw!("...")`, typed `IssStyle` builders, viewport-resolved `vp.tw(...)`, or dynamic `&str` classes via `IntoIss`.

| Iced Widget | Direct Native Styling | Automatic Upgrade |
| --- | --- | --- |
| `container(...)` | Padding, sizing, solid background, uniform border, radius, single shadow | Gradients, per-side borders, masks, backdrop filters, transforms, pseudo-elements, `@container` |
| `text(...)` | Font family, weight, italic, size, line-height, color, alignment, wrapping | Decorations, letter-spacing, tabular-nums, line-clamp, text-shadow, `first-letter:` |
| `button(...)` | Padding, colors, borders, radius, `hover:` / `active:` / `disabled:` states | Outer margin, ring, outline, transforms, cursor/pointer-events, group/peer selectors |
| `text_input(...)` | Padding, background, border, radius, `focus:`, `placeholder:`, `caret-*`, `field-sizing-*` | Outer box effects, masks, transforms, selector chains |
| `checkbox(...)` | `accent-*`, `appearance-*`, `checked:`, borders, radius | Outer margin, ring, outline, transforms, group/peer selectors |
| `scrollable(...)` | `overflow-*`, `scrollbar-thin/none`, `scrollbar-thumb-*`, `scrollbar-track-*` | `scrollbar-gutter`, scroll-padding, outer box effects |
| `svg(...)` / `Element` | Sizing, opacity, box decoration, vector handle styling | Use `svg_tw` / `svg_handle_tw` for CSS `fill-*` and `stroke-*` |

## Controlled State Styling with `.tw_state(...)`

Pass an explicit `IssNodeState` for deterministic interactive states such as form validation or custom focus management.

<Tabs syncKey="api">
  <TabItem label="tw!()">
```rust
use iced::widget::{button, text, text_input};
use iss::{tw, IssNodeState, TwExt};

let input = text_input("Email", &state.email)
    .on_input(Message::EmailChanged)
    .tw_state(
        tw!("px-3 py-2 bg-zinc-900 border border-zinc-700 invalid:border-rose-500 rounded-lg"),
        if state.email_valid { IssNodeState::EMPTY } else { IssNodeState::INVALID },
    );

let save_btn = button(text("Save").tw(tw!("text-sm font-medium text-white")))
    .on_press(Message::Save)
    .tw(tw!("px-4 py-2 bg-violet-600 hover:bg-violet-500 active:bg-violet-700 rounded-lg"));
```
  </TabItem>
  <TabItem label="iss::typed">
```rust
use iced::widget::{button, text, text_input};
use iss::typed::*;

let input_style = IssStyle::new()
    .px(3)
    .py(2)
    .bg(palette::ZINC_900)
    .border()
    .border_color(palette::ZINC_700)
    .invalid(|s| s.border_color(palette::ROSE_500))
    .rounded_lg();

let save_style = IssStyle::new()
    .px(4)
    .py(2)
    .bg(palette::VIOLET_600)
    .hover(|s| s.bg(palette::VIOLET_500))
    .active(|s| s.bg(palette::VIOLET_700))
    .rounded_lg();

let input = text_input("Email", &state.email)
    .on_input(Message::EmailChanged)
    .tw_state(input_style, if state.email_valid { IssNodeState::EMPTY } else { IssNodeState::INVALID });

let save_btn = button(text("Save").tw(IssStyle::new().text_sm().font_medium().text_color(palette::WHITE)))
    .on_press(Message::Save)
    .tw(save_style);
```
  </TabItem>
</Tabs>

## Multi-Child Layout Helpers

Because Iced keeps the child vectors inside `Row` and `Column` private, ISS provides dedicated multi-child constructors:

- `row_tw` / `col_tw`: Horizontal and vertical stacks with `gap-*`, `divide-*`, `space-x/y-*`, `first:*`, `last:*`, `odd:*`, `peer-*`, and `*:*`.
- `flex_tw`: Full CSS Flexbox (`flex-wrap`, `flex-row-reverse`, `basis-*`, `grow-*`, `shrink-*`, `order-*`, `content-*`, `self-*`).
- `grid_tw`: Full 2D CSS Grid (`grid-cols-*`, `grid-rows-*`, `col-span-*`, `col-start/end-*`, `grid-flow-dense`, `auto-rows-*`, `place-*`).
- `list_tw`, `table_tw`, `columns_tw`, `stack_tw`: Specialized lists, tables, multi-column masonry, and positioned overlay stacks.
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "guides", "native-tw.mdx"), native_tw)

    # 3. Typed Builders
    typed_builders = """---
title: Typed Builders
description: Build Tailwind CSS v4 styles in pure Rust with iss::typed::* and iss::short::* with full rust-analyzer autocomplete.
---

import { Tabs, TabItem } from '@astrojs/starlight/components';

Every Tailwind CSS v4 utility and variant in ISS has a strongly typed Rust method on `IssStyle` and `VariantBuilder`. Both `tw!()` and `iss::typed::*` emit the exact same `StyleOp` IR.

## `iss::typed::*` vs `iss::short::*`

- `use iss::typed::*;` exports `IssStyle`, `style()`, `palette`, `TwExt`, layout helpers, CSS enums, and `tw!` for seamless mixing.
- `use iss::short::*;` re-exports everything in `iss::typed::*` plus `s()` (shorthand for `IssStyle::new()`) and `hex(0xRRGGBB)`.

<Tabs syncKey="api">
  <TabItem label="tw!()">
```rust
use iced::widget::container;
use iss::{tw, TwExt};

let card = container(body).tw(tw!(
    "w-full p-5 bg-zinc-900 border border-zinc-800 rounded-2xl shadow-lg dark:bg-zinc-950 hover:border-violet-500"
));
```
  </TabItem>
  <TabItem label="iss::typed">
```rust
use iced::widget::container;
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
        .hover(|s| s.border_color(palette::VIOLET_500)),
);
```
  </TabItem>
</Tabs>

## Concise Builder with `iss::short::*`

```rust
use iced::widget::text;
use iss::short::*;

let pill = text("Active").tw(
    s().px(2.5)
        .py(1)
        .text_xs()
        .font_semibold()
        .text_color(hex(0xF5D0FE))
        .bg(hex(0x7C3AED).alpha(0.24))
        .rounded_full(),
);
```

## Units: `TwUnit` vs Exact Pixels

Spacing and sizing methods follow Tailwind's `1 unit = 4px` scale via `TwUnit` (accepting integers and decimals like `.p(4)` for `16px` or `.py(1.5)` for `6px`). Use the `_px` suffix for exact pixels (`.p_px(14)`, `.w_px(280)`).

## Variants, Selectors, and Theme Tokens

```rust
use iss::typed::*;

let item = IssStyle::new()
    .p(3)
    .bg_var("--color-surface")
    .rounded_var("--radius-card")
    .md(|s| s.p(5))
    .cq_sm(|s| s.flex_row())
    .group_hover(|s| s.bg_var_alpha("--color-primary", 0.2))
    .first(|s| s.rounded_t_xl())
    .dark(|s| s.bg(palette::ZINC_900));
```

:::tip[Zero unused API overhead]
With `lto = "thin"` in release builds, whichever surface (`tw!()` or typed builders) you do not call is dead-code eliminated by the linker.
:::
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "guides", "typed-builders.mdx"), typed_builders)

    # 4. Rendering & Features
    rendering = """---
title: Rendering & Features
description: Cargo feature flags (wgpu and tiny-skia), the native Container/Text fast path, and automatic upgrades to IssBox and IssText.
---

ISS routes simple styles directly to native Iced widgets while automatically upgrading complex CSS features to custom renderers.

## Cargo Feature Flags

By default, `iss` enables `default = ["wgpu", "tiny-skia"]`. Both Iced's GPU backend (`wgpu`) and CPU-assisted offscreen rasterization (`tiny-skia` for Gaussian blur, frosted-glass backdrop filters, blend modes, CSS masks, and 3D perspective transforms) work out of the box.

```toml
# Default: GPU rendering + full CSS effects, filters, and masks
[dependencies]
iss = "0.1.0"
```

```toml
# Minimal GPU-only build without tiny-skia raster stack
[dependencies]
iss = { version = "0.1.0", default-features = false, features = ["wgpu"] }
```

## Fast Path vs Extended Custom Widgets

Every compiled style carries a 4-byte `FeatureFlags` bitmask computed once at compile time (for `tw!()`) or during builder construction. During `view()`, ISS checks that mask in O(1) to select the cheapest widget:

| Style Complexity | Widget Emitted | Runtime Cost |
| --- | --- | --- |
| Padding, sizing, solid bg, uniform border, radius, single shadow | Native Iced `Container` | Zero custom wrapper allocation |
| Font size, weight, italic, family, color, line-height, align, truncate | Native Iced `Text` | Direct native Iced text shaping |
| Gradients, per-side borders, outlines, inset rings, masks, filters, backdrop blur, 2D/3D transforms | `IssBox` | Full CSS Paint and Compositing pipeline |
| Decorations (wavy/dotted/dashed), tracking, tabular-nums, line-clamp, text-shadow | `IssText` | Custom glyph layout + LRU-cached blur |
| `group`, `peer`, `has-*`, `in-*`, `aria-*`, `data-*`, `@container`, `dark_scope` | `IssSelectorBox` / `IssThemeScope` | Zero-alloc thread-local context stack |
| `before:`, `after:`, `first-letter:`, `first-line:` | `IssPseudoBox` | In-flow + rounded-clipped overlays |
| CSS Flexbox, 2D CSS Grid, Tables, Vector SVG | `IssFlex`, `IssGrid`, `IssTable`, `IssSvg` | Spec-faithful layout passes |

## Workspace Crate Split

- `iss-core`: Zero-dependency style IR, `IssTheme` registry, Tailwind CSS v4 parser, typed builders, full palette, and CSS rule emitter.
- `iss-macros`: Zero-dependency `tw!()` proc-macro for compile-time validation, typo suggestions, and static `.rodata` codegen.
- `iss`: Iced 0.13 widget integration, `TwExt`, scoped theme/direction providers, and rendering widgets.
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "guides", "rendering-and-features.mdx"), rendering)

    # 5. Parity Report (auto-parsed from root PARITY.md)
    parsed = parse_parity_md(REPO_ROOT)
    run_count = len(parsed["rows"])
    meta_bullets = "\n".join(f"- {html_note_to_md(m)}" for m in parsed["meta"])
    table_lines = [
        "| Fixture | Tailwind Docs Scope | Viewport | Match (&lt;=8 tol) | Exact % | RGB MAE | Threshold | Status |",
        "| --- | --- | --- | ---: | ---: | ---: | ---: | --- |",
    ]
    for r in parsed["rows"]:
        page_txt = html_note_to_md(r["page"]).replace("|", "\\|")
        table_lines.append(
            f"| `{r['fixture']}` | {page_txt} | `{r['viewport']}` | **{r['match_tol']}** | {r['exact']} | {r['mae']} | {r['threshold']} | {r['status']} |"
        )
    overall_line = html_note_to_md(parsed["overall"])

    parity_mdx = f"""---
title: Parity Report
description: Complete {run_count}-run headless Chromium vs Iced tiny-skia 1:1 pixel parity matrix parsed directly from PARITY.md.
---

Every Tailwind CSS v4 utility family in ISS (all 184 utility pages across 15 sections) is tested head-to-head against headless Chromium using identical pinned fonts and strict per-channel RGB tolerances.

:::note[Verified Pixel Parity]
{overall_line}
:::

## Test Methodology

{meta_bullets}

## Complete {run_count}-Run Parity Matrix

{chr(10).join(table_lines)}

## Reproducing Parity Runs

Run the internal differential harness in `crates/iss-parity` locally:

```bash
cargo test -p iss-parity -- --test-threads=1 --nocapture
```
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "guides", "parity.mdx"), parity_mdx)

    # 6. Benchmarks & Memory
    benchmarks_mdx = """---
title: Benchmarks & Memory
description: Inspect all 25 compile-time const memory-budget assertions and release perf_bench timings for ISS.
---

ISS enforces 25 hard compile-time `const` size assertions in `crates/iss-core/src/style/mod.rs` so hot style structs never regress in memory footprint or cache locality.

## 25 Compile-Time `const` Memory Budgets

| # | Type / Invariant | Compile-Time Budget | Role in IR |
| ---: | --- | ---: | --- |
| 1 | `size_of::<TwStyle>()` | `== 8 B` | Copy pointer handle to static `.rodata` style |
| 2 | `size_of::<OptF32>()` | `== 4 B` | NaN-sentinel optional float (half the size of `Option<f32>`) |
| 3 | `size_of::<StyleFlags>()` | `== 12 B` | Bitpacked enum flags for hot layout and visual properties |
| 4 | `StyleFlags::FREE_BITS` | `>= 20 bits` | Headroom reserved inside the 12-byte bitfield |
| 5 | `size_of::<FeatureFlags>()` | `== 4 B` | Fast-path dispatch mask checked in O(1) during `view()` |
| 6 | `size_of::<IssLength>()` | `== 8 B` | Tagged length (px, %, fr, auto, calc, viewport units) |
| 7 | `size_of::<Option<IssLength>>()` | `== 8 B` | Niche-optimized optional length (0 B overhead) |
| 8 | `size_of::<StyleOp>()` | `<= 16 B` | Compact variant/builder delta operation |
| 9 | `size_of::<HotStyle>()` | `<= 128 B` | Two-cache-line hot style core (padding, size, bg, border, radius) |
| 10 | `size_of::<ColdStorage>()` | `== 16 B` | Single-pointer tagged enum for cold slabs |
| 11 | `size_of::<ColdLayout>()` | `<= 256 B` | Margins, insets, aspect-ratio, columns, float, object-fit |
| 12 | `size_of::<ColdGrid>()` | `<= 208 B` | CSS Grid templates, spans, auto tracks, dense flow |
| 13 | `size_of::<ColdBackground>()` | `<= 72 B` | Linear/radial/conic gradients, stops, origin, repeat, size |
| 14 | `size_of::<ColdBorderOutline>()` | `<= 40 B` | Per-side border colors/styles, dividers, outlines |
| 15 | `size_of::<ColdEffects>()` | `<= 128 B` | Box/inset/text shadows, inset rings, opacity, blend modes, masks |
| 16 | `size_of::<ColdFilters>()` | `<= 64 B` | Element filters and frosted-glass backdrop filters |
| 17 | `size_of::<ColdTransforms>()` | `<= 64 B` | Translate, rotate, scale, skew, 3D perspective, zoom |
| 18 | `size_of::<ColdMotionSvg>()` | `<= 40 B` | Transitions, timing curves, animations, SVG fill/stroke |
| 19 | `size_of::<ColdInteractivity>()` | `<= 40 B` | Cursors, pointer-events, scrollbars, Q2-packed scroll-m/p, snap |
| 20 | `size_of::<SelectorAtom>()` | `<= 36 B` | Single selector condition (group, peer, nth, aria, data, `@container`) |
| 21 | `size_of::<SelectorChain>()` | `<= 148 B` | Stacked inline selector chain (zero heap allocation) |
| 22 | `size_of::<ExtendedVariantEntry>()` | `<= 168 B` | Selector-chained variant delta entry |
| 23 | `size_of::<ThemeVarBinding>()` | `<= 256 B` | Live `--var` binding with pre-hashed FNV-1a key and fallback |
| 24 | `size_of::<ColdTextStrings>()` | `<= 160 B` | Custom font family, feature-settings, list marker, content strings |
| 25 | `size_of::<IssStyle>()` | `<= 192 B` | Complete owned style (actual: 184 B) |

## Release `perf_bench` Results

Measured via `cargo test --release -p iss --test perf_bench -- --test-threads=1 --nocapture` (averaged over 200 iterations after warmup):

| Workload | Time (us) | Per-Item Cost |
| --- | ---: | --- |
| `1000x` static `resolve()` | 25.89 us | ~26 ns / style |
| `1000x` responsive + dark `resolve()` | 94.44 us | ~94 ns / style |
| `1000x` `group` / `peer` / structural `resolve_with_selector_ctx()` | 127.54 us | ~128 ns / style |
| `1000x` `@container` + `max-*` + dark `resolve_with_selector_ctx()` | 183.98 us | ~184 ns / style |
| `1000x` live `@theme` variable `resolve()` | 199.47 us | ~199 ns / style |
| `1000-node` responsive + dark `resolve + view()` | 605.76 us | ~0.61 us / node |
| `1000-node` static card `view()` | 632.20 us | ~0.63 us / node |
| `1000-node` native `.tw()` `button` + `text` + `container` | 683.94 us | ~0.68 us / node |

## Running Locally

```bash
cargo test --release -p iss --test perf_bench -- --test-threads=1 --nocapture
```
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "guides", "benchmarks.mdx"), benchmarks_mdx)


def write_core_concepts() -> None:
    # 1. Styling with Utilities
    styling = """---
title: Styling with Utilities
description: Compile-time tw!() validation, arbitrary values, calc(), /alpha color opacity, and trailing ! important modifiers.
---

import { Tabs, TabItem } from '@astrojs/starlight/components';

Compose native Iced interfaces from atomic Tailwind CSS v4 classes. Every `tw!()` call validates class names, arbitrary expressions, and variant chains at compile time.

## Compile-Time Validation & Typo Diagnostics

The `tw!()` proc-macro runs the exact same parser used by `iss-core` during compilation. Misspelled utilities fail fast with closest-match suggestions.

<Tabs syncKey="api">
  <TabItem label="tw!()">
```rust
use iss::tw;

// Valid Tailwind CSS v4 utility string -> static 8-byte TwStyle handle
let card = tw!("p-5 bg-zinc-900/90 border border-zinc-800 rounded-2xl shadow-lg");

// Compile-time error with closest-match suggestion:
// let typo = tw!("p-4 bg-banana-500");
```
  </TabItem>
  <TabItem label="iss::typed">
```rust
use iss::typed::*;

let card = IssStyle::new()
    .p(5)
    .bg(palette::ZINC_900.alpha(0.9))
    .border()
    .border_color(palette::ZINC_800)
    .rounded_2xl()
    .shadow_lg();
```
  </TabItem>
</Tabs>

## Arbitrary Values, `calc()`, and Custom Properties

| Feature | `tw!()` Syntax | Meaning in ISS |
| --- | --- | --- |
| Arbitrary lengths | `w-[280px]`, `p-[1.25rem]`, `top-[12%]` | Exact pixel, rem (16px base), or percentage value |
| CSS `calc()` | `w-[calc(100%-32px)]`, `h-[calc(50%+8px)]` | Evaluated cleanly during Iced layout measurement |
| Arbitrary colors | `bg-[#0f172a]`, `text-[rgb(56,189,248)]` | Parsed at compile time into packed RGBA `IssColor` |
| Opacity modifier | `bg-violet-500/20`, `border-white/15`, `text-[#c4b5fd]/80` | Scales alpha channel cleanly with zero extra allocations |
| Type disambiguation | `bg-[length:200px_100px]`, `bg-[position:20%_40%]` | Tailwind v4 hint syntax for ambiguous property types |
| Important modifier | `p-6!`, `bg-rose-500!`, `hover:text-white!` | Tailwind v4 trailing `!` overrides base cascade rules |

## Mixing `tw!()` with Typed Builders

Static `TwStyle` handles and owned `IssStyle` builders both implement `IntoIss` and pass into any `.tw(...)` call or layout helper:

```rust
use iced::widget::{container, text};
use iss::typed::*;

let header = container(text("Inspector").tw(tw!("text-sm font-semibold text-white")))
    .tw(
        IssStyle::new()
            .px(4)
            .py(3)
            .bg(palette::ZINC_900)
            .border_b()
            .border_color(palette::ZINC_800),
    );
```
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "core-concepts", "styling-with-utilities.mdx"), styling)

    # 2. Hover, Focus & States
    states = """---
title: Hover, Focus & States
description: Interactive states, named group/<name> and peer/<name>, nth-* structural selectors, rendered pseudo-elements, ARIA, data-*, and RTL.
---

import { Tabs, TabItem } from '@astrojs/starlight/components';
import IssLiveCanvas from '../../../components/IssLiveCanvas.astro';

ISS implements Tailwind CSS v4's full selector engine in Iced: interactive states, named `group` and `peer` combinators, structural child selectors, rendered pseudo-elements, ARIA/data attributes, RTL flipping, and media preferences.

<IssLiveCanvas
  demoId="concepts-states"
  poster="concepts-hover-focus.webp"
  width={520}
  height={184}
  alt="Live interactive Rust Iced controls demonstrating hover:, active:, focus:, group-hover:, and disabled:"
  caption="Hover, press, and click controls below to trigger live ISS state variants in Rust Iced"
/>

## Interactive & Form States

Stack variants in any order (for example `dark:hover:bg-zinc-800` or `disabled:opacity-50`). Supported states include `hover:`, `focus:`, `focus-visible:`, `focus-within:`, `active:`, `disabled:`, `enabled:`, `checked:`, `indeterminate:`, `required:`, `valid:`, `invalid:`, `in-range:`, `out-of-range:`, `placeholder-shown:`, `autofill:`, `read-only:`, `open:`, `inert:`, `visited:`, and `target:`.

## `group`, `peer`, and Relational Selectors

Mark an ancestor with `group` (or isolated `group/card`) and style descendants with `group-hover:*` or `group-hover/card:*`. Mark a preceding sibling with `peer` to drive `peer-checked:*` or `peer-invalid:*` styles. ISS also supports `has-*`, `not-*`, and `in-*`.

<Tabs syncKey="api">
  <TabItem label="tw!()">
```rust
use iced::widget::text;
use iss::{col_tw, tw, TwExt};

let card = col_tw(
    [
        text("Project Alpha").tw(tw!(
            "text-sm font-semibold text-zinc-100 group-hover/card:text-violet-300"
        )),
        text("Hover the card to highlight this label").tw(tw!(
            "text-xs text-zinc-400 group-hover/card:text-zinc-200"
        )),
    ],
    tw!("group/card p-4 bg-zinc-900 hover:bg-zinc-800/80 border border-zinc-800 rounded-xl gap-1"),
);
```
  </TabItem>
  <TabItem label="iss::typed">
```rust
use iced::widget::text;
use iss::typed::*;

let title_style = IssStyle::new()
    .text_sm()
    .font_semibold()
    .text_color(palette::ZINC_100)
    .group_hover_named("card", |s| s.text_color(palette::VIOLET_300));

let card_style = IssStyle::new()
    .group_named("card")
    .p(4)
    .bg(palette::ZINC_900)
    .hover(|s| s.bg(palette::ZINC_800.alpha(0.8)))
    .border()
    .border_color(palette::ZINC_800)
    .rounded_xl()
    .gap(1);

let card = col_tw([text("Project Alpha").tw(title_style)], card_style);
```
  </TabItem>
</Tabs>

## Structural Selectors & Rendered Pseudo-Elements

Inside `row_tw`, `col_tw`, `flex_tw`, `grid_tw`, and `list_tw`, ISS evaluates `first:`, `last:`, `only:`, `odd:`, `even:`, `nth-*`, `empty:`, direct-child `*:*`, and descendant `**:*`. Real pseudo-element widgets render via `IssPseudoBox` for `before:`, `after:`, `placeholder:`, `marker:`, `first-line:`, and `first-letter:`.

```rust
use iced::widget::{container, text};
use iss::{tw, TwExt};

let callout = container(text("Verified build").tw(tw!("text-sm text-zinc-100")))
    .tw(tw!(
        "relative pl-4 py-2 pr-3 bg-zinc-900 rounded-lg overflow-hidden before:absolute before:inset-y-0 before:left-0 before:w-1 before:bg-violet-500"
    ));
```

## ARIA, Data Attributes, RTL & Media Preferences

| Category | Supported Prefixes | Runtime Source |
| --- | --- | --- |
| ARIA attributes | `aria-expanded:`, `aria-selected:`, `aria-checked:`, `aria-[sort=ascending]:` | `IssNodeState::with_aria` / `SelectorEvalContext` |
| Data attributes | `data-active:`, `data-[state=open]:`, `group-data-[...]:`, `peer-data-[...]:` | `IssNodeState::with_data` |
| Directionality | `rtl:`, `ltr:` + automatic W3C logical flipping (`ps/pe`, `ms/me`, `rounded-s/e`, `border-s/e`) | `dir_rtl(...)`, `dir_ltr(...)`, or `IssViewport::rtl()` |
| Media preferences | `motion-safe:`, `motion-reduce:`, `contrast-more:`, `contrast-less:`, `forced-colors:`, `portrait:`, `landscape:` | `IssViewport::with_reduced_motion` / `with_contrast` |
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "core-concepts", "hover-focus-and-other-states.mdx"), states)

    # 3. Responsive Design
    responsive = """---
title: Responsive & Container Queries
description: Viewport breakpoints (sm..2xl, max-*, ranges, min-/max-[...]) and layout-time @container queries in Rust Iced.
---

import { Tabs, TabItem } from '@astrojs/starlight/components';
import IssPreview from '../../../components/IssPreview.astro';

Adapt desktop and embedded Iced UIs to both window width and enclosing container width using standard Tailwind CSS v4 viewport prefixes and layout-time `@container` queries.

<IssPreview
  src="concepts-responsive.webp"
  alt="Responsive Iced card switching from stacked column at 360px to horizontal row at 840px"
  caption="Same flex-col md:flex-row style resolved at 360px vs 840px"
/>

## Viewport Breakpoints & Ranges

| Prefix | Condition | Typed Equivalent |
| --- | --- | --- |
| `sm:` / `md:` / `lg:` / `xl:` / `2xl:` | `width >= 640 / 768 / 1024 / 1280 / 1536 px` | `.sm(...)` .. `.xxl(...)` |
| `max-sm:` .. `max-2xl:` | `width < 640 .. 1536 px` | `.max_sm(...)` .. `.max_2xl(...)` |
| `md:max-xl:` | `768 px <= width < 1280 px` | `.md(|s| s.max_xl(...))` |
| `min-[520px]:` / `max-[900px]:` | Arbitrary pixel or rem threshold | `.min_w_bp(520.0, ...)` / `.max_w_bp(900.0, ...)` |

## Container Queries (`@container`)

Mark any parent with `@container` (or a named container like `@container/panel`). During Iced's layout pass, ISS pushes that container's actual measured width onto `ContainerQueryStack` so descendants respond to their allotted width regardless of window size.

| Container Variant | Threshold | Named Form |
| --- | --- | --- |
| `@3xs:` / `@2xs:` / `@xs:` | `256 / 288 / 320 px` | `@xs/card:` |
| `@sm:` / `@md:` / `@lg:` / `@xl:` | `384 / 448 / 512 / 576 px` | `@sm/card:` |
| `@2xl:` .. `@7xl:` | `672 .. 1280 px` | `@2xl/main:` |
| `@max-sm:`, `@min-[300px]:`, `@max-[500px]:` | Max-width and arbitrary bounds | `@max-[420px]/card:` |

<Tabs syncKey="api">
  <TabItem label="tw!()">
```rust
use iced::widget::{container, text};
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
);
```
  </TabItem>
  <TabItem label="iss::typed">
```rust
use iced::widget::{container, text};
use iss::typed::*;

let vp = IssViewport::with_theme(window_width, true);

let header_row = IssStyle::new()
    .w_full()
    .flex_col()
    .cq_sm_named("panel", |s| s.flex_row().items_center())
    .items_start()
    .justify_between()
    .gap(2);

let panel_style = IssStyle::new()
    .container_named("panel")
    .w_full()
    .p(3)
    .md(|s| s.max_xl(|s| s.p(5)))
    .bg(palette::ZINC_900)
    .rounded_xl();

let panel = col_tw(
    [flex_tw([text("Workspace").into(), container(text("Online")).into()], header_row)],
    vp.tw(panel_style),
);
```
  </TabItem>
</Tabs>
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "core-concepts", "responsive-design.mdx"), responsive)

    # 4. Dark Mode
    dark_mode = """---
title: Dark Mode
description: Global dark mode with IssViewport::with_theme plus nested dark_scope, light_scope, and theme_scope islands.
---

import { Tabs, TabItem } from '@astrojs/starlight/components';
import IssLiveCanvas from '../../../components/IssLiveCanvas.astro';

ISS supports both global viewport dark mode and arbitrarily nested dark/light subtrees (such as a dark preview card inside a light window) with zero style recompilation.

<IssLiveCanvas
  demoId="concepts-dark-mode"
  poster="concepts-dark-mode.webp"
  width={520}
  height={200}
  alt="Live interactive Rust Iced card toggling dark_scope and light_scope at runtime"
  caption="Click Switch to Light / Switch to Dark to toggle live dark_scope resolution inside Rust Iced"
/>

## 1. Global Dark Mode via `IssViewport`

<Tabs syncKey="api">
  <TabItem label="tw!()">
```rust
use iced::widget::{container, text};
use iss::{tw, IssViewport, TwExt};

let vp = IssViewport::with_theme(1024.0, app.is_dark);

let card = container(
    text("Settings").tw(vp.tw(tw!("text-base font-semibold text-zinc-900 dark:text-white"))),
)
.tw(vp.tw(tw!(
    "p-5 rounded-xl bg-white dark:bg-zinc-900 border border-zinc-200 dark:border-zinc-800"
)));
```
  </TabItem>
  <TabItem label="iss::typed">
```rust
use iced::widget::{container, text};
use iss::typed::*;

let vp = IssViewport::with_theme(1024.0, app.is_dark);

let card_style = IssStyle::new()
    .p(5)
    .rounded_xl()
    .bg(palette::WHITE)
    .border()
    .border_color(palette::ZINC_200)
    .dark(|s| s.bg(palette::ZINC_900).border_color(palette::ZINC_800));

let label_style = IssStyle::new()
    .text_base()
    .font_semibold()
    .text_color(palette::ZINC_900)
    .dark(|s| s.text_color(palette::WHITE));

let card = container(text("Settings").tw(vp.tw(label_style))).tw(vp.tw(card_style));
```
  </TabItem>
</Tabs>

## 2. Strategy Selection (`IssThemeMode`)

| Mode | Viewport Helper | CSS Equivalent |
| --- | --- | --- |
| `IssThemeMode::System` | Default (`IssViewport::with_theme`) | `@media (prefers-color-scheme: dark)` |
| `IssThemeMode::Class` | `vp.with_class_dark_mode()` | `@custom-variant dark (&:where(.dark, .dark *));` |
| `IssThemeMode::DataAttribute` | `vp.with_data_theme_dark_mode()` | `@custom-variant dark (&:where([data-theme=dark], [data-theme=dark] *));` |

## 3. Scoped Subtrees: `dark_scope` & `light_scope`

Wrap any subtree in `dark_scope(...)`, `light_scope(...)`, or `theme_scope(is_dark, child)`. Descendants read the nearest enclosing scope during layout and draw without needing `vp.tw(...)` on every leaf.

```rust
use iced::widget::{container, text};
use iss::{col_tw, dark_scope, light_scope, tw, TwExt};

let page = col_tw(
    [
        container(text("Light Root").tw(tw!("text-zinc-900 dark:text-white")))
            .tw(tw!("p-4 bg-white dark:bg-zinc-900 rounded-xl")),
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
);
```
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "core-concepts", "dark-mode.mdx"), dark_mode)

    # 5. Theme Variables
    theme_vars = """---
title: Theme Variables
description: Define @theme design tokens with theme!() or IssTheme, propagate live via theme_provider, and resolve (--var)/alpha and var() fallbacks.
---

import { Tabs, TabItem } from '@astrojs/starlight/components';
import IssLiveCanvas from '../../../components/IssLiveCanvas.astro';

Define live design tokens with `IssTheme` or Tailwind CSS v4 `@theme` syntax via `theme!()`, then swap themes at runtime with `theme_provider` without recompiling or re-parsing utilities.

<IssLiveCanvas
  demoId="concepts-theme-vars"
  poster="concepts-theme-vars.webp"
  width={520}
  height={168}
  alt="Live Rust Iced card mutating IssTheme @theme variables via Violet, Rose, and Emerald swatches"
  caption="Click Violet, Rose, or Emerald to mutate live IssTheme @theme tokens at runtime"
/>

## Supported `@theme` Namespaces

`IssTheme` supports every Tailwind CSS v4 token namespace: `--color-*`, `--spacing`, `--spacing-*`, `--radius-*`, `--font-*`, `--text-*`, `--shadow-*`, `--ease-*`, `--breakpoint-*`, `--container-*`, plus arbitrary custom properties (`--*`).

## Defining a Theme & Applying Tokens

<Tabs syncKey="api">
  <TabItem label="tw!()">
```rust
use std::sync::Arc;
use iced::widget::{button, text};
use iss::{col_tw, theme, theme_provider, tw, TwExt};

let royal = Arc::new(theme!(
    r#"@theme {
        --color-surface: #1b1729;
        --color-brand: #7c3aed;
        --color-orchid: #f5d0fe;
        --radius-card: 16px;
    }"#
));

let view = theme_provider(
    royal,
    col_tw(
        [
            text("Themed Card").tw(tw!("text-sm font-bold text-(--color-orchid)")),
            button(text("Action").tw(tw!("text-xs font-semibold text-white")))
                .on_press(Message::Action)
                .tw(tw!("px-3 py-1.5 rounded-lg bg-(--color-brand) hover:bg-(--color-brand)/85")),
        ],
        tw!("p-4 gap-3 rounded-(--radius-card) bg-(--color-surface)"),
    ),
);
```
  </TabItem>
  <TabItem label="iss::typed">
```rust
use std::sync::Arc;
use iced::widget::{button, text};
use iss::typed::*;

let royal = Arc::new(
    IssTheme::new()
        .color("surface", IssColor::hex(0x1b1729))
        .color("brand", palette::VIOLET_600)
        .color("orchid", palette::FUCHSIA_200)
        .radius("card", 16.0),
);

let card_style = IssStyle::new()
    .p(4)
    .gap(3)
    .rounded_var("--radius-card")
    .bg_var("--color-surface");

let btn_style = IssStyle::new()
    .px(3)
    .py(1.5)
    .rounded_lg()
    .bg_var("--color-brand")
    .hover(|s| s.bg_var_alpha("--color-brand", 0.85));

let view = theme_provider(
    royal,
    col_tw(
        [
            text("Themed Card").tw(IssStyle::new().text_sm().font_bold().text_color_var("--color-orchid")),
            button(text("Action").tw(IssStyle::new().text_xs().font_semibold().text_color(palette::WHITE)))
                .on_press(Message::Action)
                .tw(btn_style),
        ],
        card_style,
    ),
);
```
  </TabItem>
</Tabs>

## Live Token Syntax & Fallbacks

| Syntax | Example | Behavior |
| --- | --- | --- |
| Shorthand `(--var)` | `bg-(--color-surface)`, `p-(--spacing-card)`, `rounded-(--radius-card)` | Resolves token live from nearest `theme_provider` |
| Alpha modifier `(--var)/alpha` | `bg-(--color-brand)/20`, `hover:bg-(--color-brand)/85` | Applies opacity dynamically to resolved token color |
| Fallback `[var(--a, fallback)]` | `bg-[var(--color-accent,#7c3aed)]`, `p-[var(--pad,12px)]` | Uses fallback value when the custom property is absent |
| Nested `var()` fallbacks | `text-[var(--fg-brand,var(--fg-default,#f8fafc))]` | Walks balanced nested fallbacks deterministically |
| Typed builder methods | `.bg_var("--color-surface")`, `.bg_var_alpha("--color-brand", 0.2)` | Zero-alloc FNV-1a hashed binding on `IssStyle` |
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "core-concepts", "theme-variables.mdx"), theme_vars)


def write_utilities(utilities_by_section: dict[str, list[dict]]) -> None:
    util_by_slug = {u["slug"]: u for u in ALL_UTILITIES}
    section_by_slug = {s["slug"]: s for s in ALL_SECTIONS}

    # Master utilities directory page (/iss/utilities/)
    sec_blocks = []
    for idx, sec in enumerate(ALL_SECTIONS, start=1):
        items = utilities_by_section[sec["slug"]]
        links = " · ".join(
            f"[{u['title']}](/iss/utilities/{u['slug']}/)" for u in items
        )
        sec_blocks.append(
            f"## {idx}. {sec['title']}\n\n{strip_em_dashes(sec['summary'])}\n\n{links}\n"
        )

    master_mdx = f"""---
title: Utilities
description: Complete directory of Tailwind CSS v4 utility classes and typed Rust builders supported by ISS.
---

Every utility page below includes a real `iced_tiny_skia` render, compile-time `tw!()` syntax, `iss::typed` Rust builder equivalents, and class reference tables.

{chr(10).join(sec_blocks)}
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "utilities", "index.mdx"), master_mdx)

    # All 184 individual utility pages
    for u in ALL_UTILITIES:
        slug = u["slug"]
        sec = section_by_slug[u["section"]]
        tw_url = f"https://tailwindcss.com/docs/{slug}"

        title_txt = u["title"]
        alt_txt = f"Real Iced + ISS render demonstrating {title_txt}"
        cap_txt = f"Static Iced preview for {title_txt}"
        # Build live WASM canvas OR static <IssPreview /> block
        if slug in LIVE_UTILITY_DEMOS:
            spec = LIVE_UTILITY_DEMOS[slug]
            preview_import = "import IssLiveCanvas from '../../../components/IssLiveCanvas.astro';"
            preview_block = (
                f"<IssLiveCanvas\n"
                f"  demoId={yaml_str(str(spec['demoId']))}\n"
                f"  poster={yaml_str(str(spec['poster']))}\n"
                f"  width={{{spec['width']}}}\n"
                f"  height={{{spec['height']}}}\n"
                f"  alt={yaml_str(alt_txt)}\n"
                f"  caption={yaml_str(str(spec['caption']))}\n"
                f"/>"
            )
        elif slug in INTERACTIVE_FRAMES:
            preview_import = "import IssPreview from '../../../components/IssPreview.astro';"
            frames_json = json.dumps(INTERACTIVE_FRAMES[slug], ensure_ascii=False)
            preview_block = (
                f"<IssPreview\n"
                f"  alt={yaml_str(alt_txt)}\n"
                f"  frames={{{frames_json}}}\n"
                f"/>"
            )
        else:
            preview_import = "import IssPreview from '../../../components/IssPreview.astro';"
            preview_block = (
                f"<IssPreview\n"
                f"  src={yaml_str(f'util-{slug}.webp')}\n"
                f"  alt={yaml_str(alt_txt)}\n"
                f"  caption={yaml_str(cap_txt)}\n"
                f"/>"
            )

        # Class reference table
        rows_md = [
            "| Tailwind Class | CSS Property / Effect | `iss::typed` Builder |",
            "| --- | --- | --- |",
        ]
        for tw_cls, css_prop, typed_call in u["rows"]:
            rows_md.append(
                f"| {md_code_cell(tw_cls)} | {md_code_cell(css_prop)} | {md_code_cell(typed_call)} |"
            )

        notes_md = "\n".join(f"- {html_note_to_md(n)}" for n in u["notes"])

        related_links = []
        for rslug in u["related"]:
            target = util_by_slug.get(rslug)
            if target:
                related_links.append(f"[{target['title']}](/iss/utilities/{rslug}/)")
        related_section = ""
        if related_links:
            related_section = "\n## Related Utilities\n\n" + " · ".join(related_links) + "\n"

        tw_code = strip_em_dashes(u["tw_example"]).rstrip()
        typed_code = strip_em_dashes(u["typed_example"]).rstrip()

        page_mdx = f"""---
title: {yaml_str(u['title'])}
description: {yaml_str(u['summary'])}
---

import {{ Tabs, TabItem }} from '@astrojs/starlight/components';
{preview_import}

{strip_em_dashes(u['summary'])}

<div class="iss-meta-row not-content">
  <span class="iss-pill iss-pill-accent">{sec['title']}</span>
  <a class="iss-pill" href="{tw_url}" target="_blank" rel="noopener noreferrer">Tailwind v4 Spec</a>
</div>

{preview_block}

## Examples

<Tabs syncKey="api">
  <TabItem label="tw!()">
```rust
{tw_code}
```
  </TabItem>
  <TabItem label="iss::typed">
```rust
{typed_code}
```
  </TabItem>
</Tabs>

## Class Reference

{chr(10).join(rows_md)}

## Behavior Notes

{notes_md}
{related_section}"""
        write_text(os.path.join(DOCS_CONTENT_DIR, "utilities", f"{slug}.mdx"), page_mdx)


def generate_og_card() -> None:
    """Render a crisp 1200x630 Royal Orchid Dusk OG card (<= 80 KB) featuring real ISS art."""
    from PIL import Image, ImageDraw, ImageFont

    out_path = os.path.join(WEBSITE_DIR, "public", "assets", "og-card.png")
    os.makedirs(os.path.dirname(out_path), exist_ok=True)

    W, H = 1200, 630
    img = Image.new("RGBA", (W, H), (14, 13, 19, 255))

    # Soft Royal Orchid twilight radial glows (drawn on low-res and smoothly upscaled)
    glow = Image.new("RGBA", (240, 126), (14, 13, 19, 255))
    gpx = glow.load()
    for y in range(126):
        ny = y / 126.0
        for x in range(240):
            nx = x / 240.0
            # Top-center violet aurora
            d1 = ((nx - 0.50) / 0.55) ** 2 + ((ny + 0.08) / 0.58) ** 2
            a1 = max(0.0, 1.0 - d1) ** 2 * 0.42
            # Right orchid rose glow
            d2 = ((nx - 0.85) / 0.45) ** 2 + ((ny - 0.35) / 0.50) ** 2
            a2 = max(0.0, 1.0 - d2) ** 2 * 0.24
            r = min(255, int(14 + 124 * a1 + 245 * a2))
            g = min(255, int(13 + 58 * a1 + 208 * a2))
            b = min(255, int(19 + 237 * a1 + 254 * a2))
            gpx[x, y] = (r, g, b, 255)
    img = glow.resize((W, H), Image.Resampling.BICUBIC)
    draw = ImageDraw.Draw(img, "RGBA")

    # Subtle smoked outer glass frame (no bright white 1px wireframe!)
    draw.rounded_rectangle([28, 28, W - 29, H - 29], radius=24, fill=(22, 20, 31, 130), outline=(56, 50, 76, 255), width=1)

    # Royal Orchid (Variant B) SVG icon geometry at top-left
    ix, iy, isz = 74, 74, 52
    s = isz / 512.0
    draw.rounded_rectangle([ix, iy, ix + isz, iy + isz], radius=12, fill=(124, 58, 237, 255))
    draw.polygon([(ix + 154*s, iy + 116*s), (ix + 400*s, iy + 116*s), (ix + 346*s, iy + 236*s), (ix + 100*s, iy + 236*s)], fill=(255, 255, 255, 255))
    draw.polygon([(ix + 166*s, iy + 276*s), (ix + 412*s, iy + 276*s), (ix + 358*s, iy + 396*s), (ix + 112*s, iy + 396*s)], fill=(245, 208, 254, 255))
    draw.polygon([(ix + 222*s, iy + 236*s), (ix + 290*s, iy + 236*s), (ix + 274*s, iy + 276*s), (ix + 206*s, iy + 276*s)], fill=(255, 255, 255, 255))

    font_dir = os.path.join(REPO_ROOT, "crates", "iss-parity", "assets", "fonts")
    f_brand = ImageFont.truetype(os.path.join(font_dir, "Inter-Bold.otf"), 32)
    f_h1 = ImageFont.truetype(os.path.join(font_dir, "Inter-SemiBold.otf"), 64)
    f_sub = ImageFont.truetype(os.path.join(font_dir, "Inter-Regular.otf"), 25)
    f_mono = ImageFont.truetype(os.path.join(font_dir, "LiberationMono-Regular.ttf"), 20)

    draw.text((ix + 68, iy + 8), "ISS", font=f_brand, fill=(242, 240, 247, 255))
    draw.text((74, 186), "Tailwind for", font=f_h1, fill=(242, 240, 247, 255))
    draw.text((74, 260), "Rust Iced.", font=f_h1, fill=(224, 194, 254, 255))
    draw.text((74, 360), "Compile-time classes and typed builders.", font=f_sub, fill=(168, 162, 188, 255))
    draw.text((74, 396), "Zero runtime parsing.", font=f_sub, fill=(168, 162, 188, 255))

    # Clean cargo pill
    draw.rounded_rectangle([74, 470, 320, 524], radius=12, fill=(11, 10, 16, 235), outline=(58, 52, 80, 255), width=1)
    draw.text((96, 486), "$ cargo add iss", font=f_mono, fill=(218, 213, 234, 255))

    # Composite the REAL iced_tiny_skia Now Playing render on the right side!
    hero_webp = os.path.join(WEBSITE_DIR, "public", "renders", "hero-now-playing.webp")
    if os.path.exists(hero_webp):
        with Image.open(hero_webp) as raw_hero:
            card = raw_hero.convert("RGBA").resize((520, 334), Image.Resampling.LANCZOS)
            mask = Image.new("L", card.size, 0)
            ImageDraw.Draw(mask).rounded_rectangle([0, 0, card.width - 1, card.height - 1], radius=18, fill=255)
            px, py = 612, 148
            draw.rounded_rectangle([px - 6, py - 6, px + card.width + 6, py + card.height + 6], radius=22, fill=(36, 31, 52, 200), outline=(86, 70, 128, 255), width=1)
            img.paste(card, (px, py), mask)

    # Save quantized compact PNG <= 80 KB
    rgb = img.convert("RGB").quantize(colors=192, method=Image.Quantize.MEDIANCUT)
    rgb.save(out_path, format="PNG", optimize=True)
    size_kb = os.path.getsize(out_path) / 1024.0
    print(f"Generated {out_path} ({W}x{H}, {size_kb:.1f} KB)")
    if size_kb > 80.0:
        rgb2 = img.convert("RGB").quantize(colors=96, method=Image.Quantize.MEDIANCUT)
        rgb2.save(out_path, format="PNG", optimize=True)
        print(f"Re-quantized {out_path} ({os.path.getsize(out_path) / 1024.0:.1f} KB)")


def main() -> None:
    utilities_by_section: dict[str, list[dict]] = defaultdict(list)
    for u in ALL_UTILITIES:
        utilities_by_section[u["section"]].append(u)

    # Clean and regenerate content directories
    for sub in ("guides", "core-concepts", "utilities"):
        p = os.path.join(DOCS_CONTENT_DIR, sub)
        if os.path.exists(p):
            shutil.rmtree(p)

    write_astro_config(utilities_by_section)
    write_home_page()
    write_guides()
    write_core_concepts()
    write_utilities(utilities_by_section)
    generate_og_card()
    print(
        f"Synced Starlight content: 1 home + 6 guides + 5 core concepts + 1 utilities index + {len(ALL_UTILITIES)} utility pages."
    )


if __name__ == "__main__":
    main()
