#!/usr/bin/env python3
"""Generate Astro Starlight configuration and MDX docs pages for ISS.

Reads structured utility metadata from tools/docs_data/, emits:
  - website/astro.config.mjs (with 15 collapsible utility sidebar groups)
  - (the landing page lives in website/src/pages/index.astro and is not generated)
  - website/src/content/docs/guides/*.mdx (6 practical guides)
  - website/src/content/docs/core-concepts/*.mdx (5 core concepts)
  - website/src/content/docs/utilities/*.mdx (directory + all 184 utilities)
  - website/public/assets/og-card.png (1200x630 Daylight OG card, <= 80 KB)
  - website/public/favicon.ico (16/32/48, matching website/public/favicon.svg)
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
        "caption": "Click presets to toggle live ISS drop shadows in Iced",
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

# Multi-frame interactive ISS render sets for 17 key utilities.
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
                "collapsed": False,
                "items": items,
            }
        )

    sidebar = [
        {
            "label": "Guides",
            "collapsed": False,
            "items": [
                {"label": "Getting Started", "slug": "guides/getting-started"},
                {"label": "Styling Native Widgets", "slug": "guides/native-tw"},
                {"label": "Reusable Styles & .mix()", "slug": "guides/reusable-styles"},
                {"label": "Arbitrary Values & Escape Hatches", "slug": "guides/arbitrary-values"},
                {"label": "Typed Rust Builders", "slug": "guides/typed-builders"},
                {"label": "Troubleshooting & Compiler Errors", "slug": "guides/troubleshooting"},
            ],
        },
        {
            "label": "Core Concepts",
            "collapsed": False,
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
            "collapsed": False,
            "items": util_groups,
        },
    ]

    sidebar_json = json.dumps(sidebar, indent=2)
    config_src = f"""import {{ defineConfig }} from 'astro/config';
import starlight from '@astrojs/starlight';

export default defineConfig({{
  site: 'https://iss.worldssmalleststudio.com',
  base: '/',
  outDir: '../docs',
  trailingSlash: 'ignore',
  integrations: [
    starlight({{
      title: 'ISS',
      description: 'Compile-time Tailwind CSS v4 utility classes and typed Rust builders for Iced.',
      logo: {{
        light: './src/assets/iss-logo-light.svg',
        dark: './src/assets/iss-logo-dark.svg',
        alt: 'ISS',
        replacesTitle: true,
      }},
      favicon: '/favicon.svg',
      components: {{
        ThemeSelect: './src/components/LookSelect.astro',
        ThemeProvider: './src/components/LookProvider.astro',
      }},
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
          attrs: {{ rel: 'icon', href: '/favicon.svg', type: 'image/svg+xml' }},
        }},
        {{
          tag: 'link',
          attrs: {{ rel: 'icon', href: '/favicon.ico', sizes: 'any' }},
        }},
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
            href: 'https://fonts.googleapis.com/css2?family=Inter:wght@400..700&family=JetBrains+Mono:wght@400;500&display=swap',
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
            content: 'https://iss.worldssmalleststudio.com/assets/og-card.png',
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
            content: 'https://iss.worldssmalleststudio.com/assets/og-card.png',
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
    """The landing page is a standalone Astro page (website/src/pages/index.astro), not Starlight MDX.

    Remove the old splash MDX if an older build left it behind, so the two never fight over `/`.
    """
    stale = os.path.join(DOCS_CONTENT_DIR, "index.mdx")
    if os.path.exists(stale):
        os.remove(stale)


def write_guides() -> None:
    # Remove retired internal/meta guide pages if present from older builds.
    for retired in ("parity.mdx", "benchmarks.mdx", "rendering-and-features.mdx"):
        stale_path = os.path.join(DOCS_CONTENT_DIR, "guides", retired)
        if os.path.exists(stale_path):
            os.remove(stale_path)

    # 1. Getting Started
    getting_started = """---
title: Getting Started
description: Install ISS in a Rust Iced app, configure Cargo features, and style your first interactive widget with tw!() or iss::typed.
---

import { Tabs, TabItem, CardGrid, LinkCard } from '@astrojs/starlight/components';
import IssLiveCanvas from '../../../components/IssLiveCanvas.astro';

Style native Rust Iced widgets with compile-time validated Tailwind CSS v4 utility classes (`tw!()`) or strongly typed Rust builders (`iss::typed::*`).

## 1. Install ISS

Add `iced` and `iss` to your `Cargo.toml`, or run `cargo add iss`.

```toml
[dependencies]
iced = "0.13"
iss = "0.1.0"
```

### Cargo Features

Default features enable both `wgpu` and `tiny-skia` so gradients, frosted glass (`backdrop-blur-*`), masks, and filters work out of the box.

| Feature | Included by Default | What It Enables |
| --- | --- | --- |
| `default` (`wgpu` + `tiny-skia`) | Yes | GPU rendering plus frosted glass (`backdrop-blur-*`), blur filters, blend modes, CSS masks, and rounded child clipping |
| `wgpu` | Yes | Minimal GPU-only build (`default-features = false, features = ["wgpu"]`) if your app does not need blur or masks |
| `tiny-skia` | Yes | Software renderer (`default-features = false, features = ["tiny-skia"]`) for CPU-only, headless, or WebAssembly builds |

:::tip[Frosted glass (`backdrop-blur-*`)]
To render translucent frosted glass over background content, wrap the background and glass panel in an `isolate` container (`stack_tw` or `box_tw`) and give the glass card a translucent fill such as `bg-[#120f1d]/62 backdrop-blur-xl`.
:::

## 2. Style Your First Widget

Import `TwExt` and call `.tw(...)` directly on built-in Iced widgets (`container`, `text`, `button`, `text_input`, `checkbox`, `scrollable`). Hover and click **Unlock** below to test the live Iced widget in your browser.

<IssLiveCanvas
  demoId="vault-card"
  poster="getting-started-vault-card.webp"
  width={520}
  height={176}
  alt="Interactive Vault card widget with Unlock button rendered live by Rust Iced and ISS"
  caption="Hover and click Unlock to toggle locked and unlocked state"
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
                box_tw(Space::new(0, 0), tw!("w-2 h-2 rounded-full bg-fuchsia-300")),
                text("Keyring unlocked").tw(tw!("text-xs font-medium text-[#f5d0fe]")),
            ],
            tw!("items-center gap-1.5"),
        )
    } else {
        text("Encrypted keyring locked").tw(tw!("text-xs text-[#a5a0b8]"))
    };

    let action = if unlocked {
        button(text("Lock").tw(tw!("text-sm font-semibold text-[#f2f0f7]")))
            .on_press(Message::ToggleLock)
            .tw(tw!("px-4 py-2 bg-[#2a2442] hover:bg-[#362e54] active:bg-[#221d36] border border-violet-400/35 rounded-xl cursor-pointer"))
    } else {
        button(text("Unlock").tw(tw!("text-sm font-semibold text-white")))
            .on_press(Message::ToggleLock)
            .tw(tw!("px-4 py-2 bg-violet-600 hover:bg-violet-500 active:bg-violet-700 rounded-xl shadow-lg shadow-violet-600/35 cursor-pointer"))
    };

    container(row_tw(
        [
            col_tw([text("Vault").tw(tw!("text-base font-bold text-[#f2f0f7]")), status], tw!("gap-0.5")),
            action,
        ],
        tw!("w-full items-center justify-between gap-3.5"),
    ))
    .tw(if unlocked {
        tw!("w-[412px] p-5 bg-[#1a1826] border border-violet-400/40 rounded-2xl shadow-2xl")
    } else {
        tw!("w-[412px] p-5 bg-[#1a1826] border border-white/10 rounded-2xl shadow-2xl")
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
        .w_px(412.0)
        .p(5)
        .bg(IssColor::hex(0x1a1826))
        .border()
        .border_color(if unlocked { palette::VIOLET_400.alpha(0.4) } else { palette::WHITE.alpha(0.1) })
        .rounded_2xl()
        .shadow_2xl();

    let btn_style = if unlocked {
        IssStyle::new()
            .px(4)
            .py(2)
            .bg(IssColor::hex(0x2a2442))
            .hover(|s| s.bg(IssColor::hex(0x362e54)))
            .active(|s| s.bg(IssColor::hex(0x221d36)))
            .border()
            .border_color(palette::VIOLET_400.alpha(0.35))
            .rounded_xl()
            .cursor_pointer()
    } else {
        IssStyle::new()
            .px(4)
            .py(2)
            .bg(palette::VIOLET_600)
            .hover(|s| s.bg(palette::VIOLET_500))
            .active(|s| s.bg(palette::VIOLET_700))
            .rounded_xl()
            .shadow_lg()
            .shadow_color(palette::VIOLET_600.alpha(0.35))
            .cursor_pointer()
    };

    let status = if unlocked {
        row_tw(
            [
                box_tw(Space::new(0, 0), IssStyle::new().w(2).h(2).rounded_full().bg(palette::FUCHSIA_300)),
                text("Keyring unlocked").tw(IssStyle::new().text_xs().font_medium().text_color(IssColor::hex(0xf5d0fe))),
            ],
            IssStyle::new().items_center().gap(1.5),
        )
    } else {
        text("Encrypted keyring locked").tw(IssStyle::new().text_xs().text_color(IssColor::hex(0xa5a0b8)))
    };

    container(row_tw(
        [
            col_tw(
                [
                    text("Vault").tw(IssStyle::new().text_base().font_bold().text_color(IssColor::hex(0xf2f0f7))),
                    status,
                ],
                IssStyle::new().gap(0.5),
            ),
            button(text(if unlocked { "Lock" } else { "Unlock" }).tw(IssStyle::new().text_sm().font_semibold().text_color(palette::WHITE)))
                .on_press(Message::ToggleLock)
                .tw(btn_style),
        ],
        IssStyle::new().w_full().items_center().justify_between().gap(3.5),
    ))
    .tw(card)
}
```
  </TabItem>
</Tabs>

## 3. Compile-Time Validation

`tw!()` parses and validates every class name at compile time, so typos fail during `cargo check` with closest-match suggestions instead of failing silently at runtime.

```rust
use iss::{tw, TwStyle};

const CARD: TwStyle = tw!("p-4 bg-zinc-900 border border-zinc-800 rounded-xl shadow-md");

// Compile-time error: unknown Tailwind class 'bg-banana-500'
// let bad = tw!("p-4 bg-banana-500");
```

## Next Steps

<CardGrid>
  <LinkCard
    title="Styling Native Widgets"
    description="Cheat sheet for container, button, text, text_input, checkbox, scrollable, svg, and multi-child layouts."
    href="/guides/native-tw/"
  />
  <LinkCard
    title="Reusable Styles & .mix()"
    description="Share const styles, compose button variants with .mix(), and build clean widget helpers."
    href="/guides/reusable-styles/"
  />
  <LinkCard
    title="Arbitrary Values & Escape Hatches"
    description="Use exact pixels, hex colors, calc(), opacity modifiers, and raw Iced overrides."
    href="/guides/arbitrary-values/"
  />
  <LinkCard
    title="Browse Utilities"
    description="Look up any Tailwind CSS v4 utility class and its iss::typed equivalent."
    href="/utilities/"
  />
</CardGrid>
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "guides", "getting-started.mdx"), getting_started)

    # 2. Styling Native Widgets
    native_tw = """---
title: Styling Native Widgets
description: Practical cheat sheet for styling built-in Iced widgets with .tw() and composing multi-child layouts with row_tw, col_tw, flex_tw, and grid_tw.
---

import { Tabs, TabItem } from '@astrojs/starlight/components';
import IssLiveCanvas from '../../../components/IssLiveCanvas.astro';

Call `.tw(...)` on any native Iced widget after importing `TwExt`, and use ISS layout helpers (`row_tw`, `col_tw`, `flex_tw`, `grid_tw`) for multi-child containers.

<IssLiveCanvas
  demoId="guide-native-tw"
  poster="util-accent-color.webp"
  width={520}
  height={184}
  alt="Live interactive native Iced text_input, button, and checkbox styled with .tw()"
  caption="Type in the input, toggle the checkbox, and click Save"
/>

## Native Widget Cheat Sheet

Every widget below accepts compile-time `tw!("...")`, typed `IssStyle` builders, or viewport-resolved `vp.tw(...)`.

| Iced Widget | Common Classes | Notes |
| --- | --- | --- |
| `container(...)` | `p-*`, `w-*`, `h-*`, `bg-*`, `bg-linear-to-*`, `border`, `rounded-*`, `shadow-*`, `backdrop-blur-*`, `overflow-hidden` | Add `overflow-hidden` when flush children touch `rounded-*` corners |
| `button(...)` | `px-*`, `py-*`, `bg-*`, `hover:*`, `active:*`, `disabled:*`, `border`, `rounded-*`, `cursor-pointer` | Hover/active overrides automatically inherit base `rounded-*`, `border`, and `shadow-*` |
| `text(...)` | `text-sm`, `font-semibold`, `italic`, `leading-*`, `tracking-*`, `text-*`, `underline`, `truncate`, `line-clamp-*` | Wrap text inside `button(text("Save").tw(...))` to style button label typography |
| `text_input(...)` | `px-*`, `py-*`, `bg-*`, `border`, `focus:border-*`, `placeholder:*`, `caret-*`, `rounded-*` | Use `.tw_state(...)` to drive `invalid:*` validation styles |
| `checkbox(...)` | `accent-*`, `border`, `rounded-*`, `checked:*`, `cursor-pointer` | `accent-*` sets the checked box fill color |
| `scrollable(...)` | `overflow-y-auto`, `scrollbar-thin`, `scrollbar-none`, `scrollbar-thumb-*`, `scrollbar-track-*` | Pair with `max-h-*` or `min-h-0` inside flex columns |
| `svg(...)` | `w-*`, `h-*`, `opacity-*` | Use `svg_tw` / `svg_handle_tw` for CSS `fill-*` and `stroke-*` |

## Controlled State Styling with `.tw_state(...)`

Pass an explicit `IssNodeState` when a state comes from your app model (such as form validation or selection).

<Tabs syncKey="api">
  <TabItem label="tw!()">
```rust
use iced::widget::{button, text, text_input};
use iss::{tw, IssNodeState, TwExt};

let input = text_input("Email", &state.email)
    .on_input(Message::EmailChanged)
    .tw_state(
        tw!("px-3 py-2 bg-zinc-900 border border-zinc-700 focus:border-violet-400 invalid:border-rose-500 rounded-lg"),
        if state.email_valid { IssNodeState::EMPTY } else { IssNodeState::INVALID },
    );

let save_btn = button(text("Save").tw(tw!("text-sm font-medium text-white")))
    .on_press(Message::Save)
    .tw(tw!("px-4 py-2 bg-violet-600 hover:bg-violet-500 active:bg-violet-700 rounded-lg cursor-pointer"));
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
    .focus(|s| s.border_color(palette::VIOLET_400))
    .invalid(|s| s.border_color(palette::ROSE_500))
    .rounded_lg();

let save_style = IssStyle::new()
    .px(4)
    .py(2)
    .bg(palette::VIOLET_600)
    .hover(|s| s.bg(palette::VIOLET_500))
    .active(|s| s.bg(palette::VIOLET_700))
    .rounded_lg()
    .cursor_pointer();

let input = text_input("Email", &state.email)
    .on_input(Message::EmailChanged)
    .tw_state(input_style, if state.email_valid { IssNodeState::EMPTY } else { IssNodeState::INVALID });

let save_btn = button(text("Save").tw(IssStyle::new().text_sm().font_medium().text_color(palette::WHITE)))
    .on_press(Message::Save)
    .tw(save_style);
```
  </TabItem>
</Tabs>

## Multi-Child Layouts: `row_tw`, `col_tw`, `flex_tw`, `grid_tw`

Iced keeps the children inside `Row` and `Column` private, so ISS provides layout helpers that handle `gap-*`, `justify-*`, `items-*`, wrapping, 2D grids, `divide-*`, and structural child selectors (`first:*`, `odd:*`, `peer-*`).

<Tabs syncKey="api">
  <TabItem label="tw!()">
```rust
use iced::widget::{button, container, text};
use iss::{col_tw, flex_tw, grid_tw, row_tw, tw, TwExt};

// Horizontal toolbar with spaced actions
let toolbar = row_tw(
    [
        text("Releases").tw(tw!("text-base font-semibold text-white")),
        button(text("New").tw(tw!("text-xs font-semibold text-white")))
            .on_press(Message::NewRelease)
            .tw(tw!("px-3 py-1.5 bg-violet-600 hover:bg-violet-500 rounded-lg cursor-pointer")),
    ],
    tw!("w-full items-center justify-between gap-4"),
);

// Wrapping tag bar
let tags = flex_tw(
    [
        container(text("v0.1.0").tw(tw!("text-xs text-violet-200"))).tw(tw!("px-2.5 py-1 bg-violet-500/20 rounded-full")),
        container(text("iced 0.13").tw(tw!("text-xs text-zinc-200"))).tw(tw!("px-2.5 py-1 bg-zinc-800 rounded-full")),
        container(text("tailwind v4").tw(tw!("text-xs text-zinc-200"))).tw(tw!("px-2.5 py-1 bg-zinc-800 rounded-full")),
    ],
    tw!("flex-row flex-wrap gap-2"),
);

// 2D grid with sidebar + fluid content track
let shell = grid_tw(
    [
        container(text("Sidebar").tw(tw!("text-sm text-zinc-300"))).tw(tw!("p-4 bg-zinc-900 rounded-xl")),
        col_tw([toolbar, tags], tw!("p-4 gap-4 bg-zinc-900 rounded-xl")),
    ],
    tw!("w-full grid-cols-[220px_1fr] gap-4"),
);
```
  </TabItem>
  <TabItem label="iss::typed">
```rust
use iced::widget::{button, container, text};
use iss::typed::*;

let toolbar = row_tw(
    [
        text("Releases").tw(IssStyle::new().text_base().font_semibold().text_color(palette::WHITE)),
        button(text("New").tw(IssStyle::new().text_xs().font_semibold().text_color(palette::WHITE)))
            .on_press(Message::NewRelease)
            .tw(IssStyle::new().px(3).py(1.5).bg(palette::VIOLET_600).hover(|s| s.bg(palette::VIOLET_500)).rounded_lg().cursor_pointer()),
    ],
    IssStyle::new().w_full().items_center().justify_between().gap(4),
);

let tags = flex_tw(
    [
        container(text("v0.1.0").tw(IssStyle::new().text_xs().text_color(palette::VIOLET_200)))
            .tw(IssStyle::new().px(2.5).py(1).bg(palette::VIOLET_500.alpha(0.2)).rounded_full()),
        container(text("iced 0.13").tw(IssStyle::new().text_xs().text_color(palette::ZINC_200)))
            .tw(IssStyle::new().px(2.5).py(1).bg(palette::ZINC_800).rounded_full()),
    ],
    IssStyle::new().flex_row().flex_wrap().gap(2),
);

let shell = grid_tw(
    [
        container(text("Sidebar").tw(IssStyle::new().text_sm().text_color(palette::ZINC_300)))
            .tw(IssStyle::new().p(4).bg(palette::ZINC_900).rounded_xl()),
        col_tw([toolbar, tags], IssStyle::new().p(4).gap(4).bg(palette::ZINC_900).rounded_xl()),
    ],
    IssStyle::new().w_full().grid_cols(2).gap(4),
);
```
  </TabItem>
</Tabs>

Other specialized multi-child helpers available in `iss`: `stack_tw` (layered `absolute` overlays and `z-*`), `list_tw` (`list-disc` / `marker:*`), `table_tw` (`border-collapse`), and `columns_tw` (multi-column flows).
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "guides", "native-tw.mdx"), native_tw)

    # 3. Reusable Styles & .mix() (NEW)
    reusable_styles = """---
title: Reusable Styles & .mix()
description: Organize real Iced apps with shared const TwStyle definitions, .mix() variant overrides, dynamic runtime styles, and reusable widget helpers.
---

import { Tabs, TabItem } from '@astrojs/starlight/components';

As an Iced app grows, repeating long utility strings across every `view()` function gets noisy. ISS lets you extract shared `const` styles, compose variants with `.mix(...)`, and wrap recurring patterns in small Rust helper functions.

## 1. Shared `const` Styles

Every `tw!("...")` call evaluates to a `Copy` `TwStyle` value that you can store in `const` items and reuse across modules.

```rust
use iced::widget::{button, container, text};
use iss::{col_tw, tw, TwExt, TwStyle};

const CARD: TwStyle = tw!("p-5 bg-zinc-900 border border-zinc-800 rounded-2xl shadow-lg");
const HEADING: TwStyle = tw!("text-base font-semibold text-white");
const MUTED: TwStyle = tw!("text-xs text-zinc-400");
const BTN_PRIMARY: TwStyle = tw!(
    "px-4 py-2 bg-violet-600 hover:bg-violet-500 active:bg-violet-700 rounded-lg cursor-pointer"
);

fn panel<'a>(on_save: Message) -> iced::Element<'a, Message> {
    container(col_tw(
        [
            text("API Keys").tw(HEADING),
            text("Rotate credentials without restarting services.").tw(MUTED),
            button(text("Generate key").tw(tw!("text-sm font-medium text-white")))
                .on_press(on_save)
                .tw(BTN_PRIMARY),
        ],
        tw!("gap-3"),
    ))
    .tw(CARD)
}
```

## 2. Composing Variants with `.mix(...)`

Both `TwStyle` and `IssStyle` implement `.mix(other)` (also aliased as `.merge(other)`). Properties in `other` override matching properties in the base style using last-write-wins precedence while preserving everything else (padding, radius, cursor, borders).

<Tabs syncKey="api">
  <TabItem label="tw!()">
```rust
use iced::widget::{button, text};
use iss::{row_tw, tw, TwExt, TwStyle};

const BTN_BASE: TwStyle = tw!("px-4 py-2 rounded-lg border border-transparent cursor-pointer");
const BTN_PRIMARY: TwStyle = tw!("bg-violet-600 hover:bg-violet-500 active:bg-violet-700");
const BTN_DANGER: TwStyle = tw!("bg-rose-600 hover:bg-rose-500 active:bg-rose-700");
const BTN_GHOST: TwStyle = tw!("bg-transparent border-zinc-700 hover:bg-zinc-800");

let actions = row_tw(
    [
        button(text("Save").tw(tw!("text-sm font-medium text-white")))
            .on_press(Message::Save)
            .tw(BTN_BASE.mix(BTN_PRIMARY)),
        button(text("Delete").tw(tw!("text-sm font-medium text-white")))
            .on_press(Message::Delete)
            .tw(BTN_BASE.mix(BTN_DANGER)),
        button(text("Cancel").tw(tw!("text-sm font-medium text-zinc-200")))
            .on_press(Message::Cancel)
            .tw(BTN_BASE.mix(BTN_GHOST)),
    ],
    tw!("gap-2"),
);
```
  </TabItem>
  <TabItem label="iss::typed">
```rust
use iced::widget::{button, text};
use iss::typed::*;

let btn_base = IssStyle::new()
    .px(4)
    .py(2)
    .rounded_lg()
    .border()
    .border_color(IssColor::TRANSPARENT)
    .cursor_pointer();

let btn_danger = IssStyle::new()
    .bg(palette::ROSE_600)
    .hover(|s| s.bg(palette::ROSE_500))
    .active(|s| s.bg(palette::ROSE_700));

let btn_ghost = IssStyle::new()
    .bg_transparent()
    .border_color(palette::ZINC_700)
    .hover(|s| s.bg(palette::ZINC_800));

let actions = row_tw(
    [
        button(text("Delete").tw(IssStyle::new().text_sm().font_medium().text_color(palette::WHITE)))
            .on_press(Message::Delete)
            .tw(btn_base.clone().mix(btn_danger)),
        button(text("Cancel").tw(IssStyle::new().text_sm().font_medium().text_color(palette::ZINC_200)))
            .on_press(Message::Cancel)
            .tw(btn_base.mix(btn_ghost)),
    ],
    IssStyle::new().gap(2),
);
```
  </TabItem>
</Tabs>

You can also chain multiple `.mix(...)` calls conditionally:

```rust
let mut style = BTN_BASE.mix(BTN_PRIMARY);
if is_compact {
    style = style.mix(tw!("px-2.5 py-1 rounded-md"));
}
if is_full_width {
    style = style.mix(tw!("w-full"));
}
```

## 3. Mixing `tw!()` with Dynamic Runtime Values

Static `tw!()` styles compose directly with dynamic `IssStyle` values computed from application state (such as a live progress bar percentage or a user-picked color).

```rust
use iced::widget::{container, Space};
use iss::typed::*;

fn progress_bar<'a, M: 'a>(progress: f32, accent: IssColor) -> iced::Element<'a, M> {
    let pct = (progress.clamp(0.0, 1.0)) * 100.0;

    let fill_style = tw!("h-full rounded-full")
        .mix(IssStyle::new().w_len(IssLength::Percent(pct)).bg(accent));

    container(container(Space::new(0, 0)).tw(fill_style))
        .tw(tw!("w-full h-2 rounded-full bg-zinc-800 overflow-hidden"))
}
```

## 4. Reusable Styled Helper Functions

Wrap recurring UI primitives into plain Rust functions instead of duplicating widget trees:

```rust
use iced::widget::{button, text};
use iced::Element;
use iss::{tw, TwExt, TwStyle};

const BTN_BASE: TwStyle = tw!(
    "px-4 py-2 rounded-lg bg-violet-600 hover:bg-violet-500 active:bg-violet-700 cursor-pointer"
);

pub fn primary_button<'a, M: Clone + 'a>(label: &'a str, on_press: M) -> Element<'a, M> {
    button(text(label).tw(tw!("text-sm font-semibold text-white")))
        .on_press(on_press)
        .tw(BTN_BASE)
}

pub fn secondary_button<'a, M: Clone + 'a>(label: &'a str, on_press: M) -> Element<'a, M> {
    button(text(label).tw(tw!("text-sm font-medium text-zinc-200")))
        .on_press(on_press)
        .tw(BTN_BASE.mix(tw!("bg-zinc-800 hover:bg-zinc-700 active:bg-zinc-900 border border-zinc-700")))
}
```
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "guides", "reusable-styles.mdx"), reusable_styles)

    # 4. Arbitrary Values & Escape Hatches (NEW)
    arbitrary_values = """---
title: Arbitrary Values & Escape Hatches
description: Use exact pixel sizes, hex colors, custom grid tracks, opacity modifiers, negative offsets, calc(), theme variables, and raw Iced overrides.
---

import { Tabs, TabItem } from '@astrojs/starlight/components';

When design tokens or standard spacing steps are not exact enough, ISS supports Tailwind CSS v4 arbitrary bracket syntax, opacity modifiers, negative values, `!important`, `calc()`, CSS variables, and direct escape hatches back to raw Iced widget methods.

## 1. Square-Bracket Arbitrary Values

Use `[...]` anywhere you need an exact pixel size, percentage, color, grid track list, or custom box shadow. Underscores (`_`) inside brackets represent spaces, just like Tailwind CSS.

| Category | Example | Effect |
| --- | --- | --- |
| Exact sizing & padding | `w-[324px]`, `h-[52px]`, `p-[18px]`, `gap-[14px]` | Exact pixel (or `rem` / `%`) dimensions |
| Custom corner radius | `rounded-[18px]`, `rounded-t-[20px]` | Exact corner radii outside the named scale |
| Hex & RGB colors | `bg-[#120f1d]`, `text-[rgb(245,208,254)]` | Exact color values with optional `/alpha` |
| Grid track lists | `grid-cols-[240px_1fr]`, `grid-rows-[auto_1fr_48px]` | Fixed sidebars + fluid columns or rows |
| Custom shadows | `shadow-[0_12px_32px_rgba(0,0,0,0.45)]` | Arbitrary offset, blur, spread, and color |
| Type hints | `bg-[length:200px_100px]`, `bg-[position:20%_40%]` | Disambiguates size/position from colors |

```rust
use iced::widget::{container, text};
use iss::{grid_tw, tw, TwExt};

let layout = grid_tw(
    [
        container(text("Navigation").tw(tw!("text-sm text-zinc-300")))
            .tw(tw!("p-[18px] rounded-[18px] bg-[#120f1d]/62 shadow-[0_12px_32px_rgba(0,0,0,0.45)]")),
        container(text("Workspace").tw(tw!("text-sm text-white")))
            .tw(tw!("w-[324px] p-[18px] rounded-[18px] bg-zinc-900 border border-white/10")),
    ],
    tw!("grid-cols-[240px_1fr] gap-4"),
);
```

## 2. Opacity Modifiers, Negatives, and `!important`

- **Opacity modifiers:** Append `/60` (percentage) or `/[0.42]` (arbitrary alpha) to any palette color, arbitrary hex color, or theme variable: `bg-violet-500/60`, `bg-[#120f1d]/[0.42]`, `border-white/15`.
- **Negative values:** Prefix margin, inset, translate, rotate, skew, or z-index utilities with `-`: `-mt-2`, `-mx-4`, `-translate-x-1/2`, `-rotate-3`, `-z-10`.
- **Important overrides:** Both Tailwind v4 trailing `!` (`p-4!`, `hover:bg-rose-500!`) and v3 leading `!` (`!p-4`) override later non-important classes in the cascade or `.mix()` chain.

```rust
use iced::widget::{container, text};
use iss::{tw, TwExt};

let badge = container(text("LIVE").tw(tw!("text-xs font-bold text-rose-200")))
    .tw(tw!("-mt-2 -rotate-3 px-2.5 py-1 bg-rose-500/[0.42] border border-rose-400/60 rounded-full p-2!"));
```

## 3. `calc()` and Custom Properties (`var(--token)`)

Fold arithmetic expressions at compile time with `calc(...)` (such as `w-[calc(100px+2rem)]`, `w-[calc(50%+25%)]`, or `p-[calc(1rem+4px)]`), or reference live `theme_provider` design tokens with Tailwind v4 shorthand `(--token)` or standard `var(--token, fallback)`.

<Tabs syncKey="api">
  <TabItem label="tw!()">
```rust
use iced::widget::{container, text};
use iss::{tw, TwExt};

let card = container(text("Adaptive width").tw(tw!("text-sm text-(--color-ink)")))
    .tw(tw!(
        "w-[calc(100px+2rem)] p-[var(--pad,16px)] rounded-(--radius-card) bg-[var(--color-surface,#18181b)]/90"
    ));
```
  </TabItem>
  <TabItem label="iss::typed">
```rust
use iced::widget::{container, text};
use iss::typed::*;

let card = container(text("Adaptive width").tw(IssStyle::new().text_sm().text_color_var("--color-ink")))
    .tw(
        IssStyle::new()
            .p_var("--pad")
            .rounded_var("--radius-card")
            .bg_var_alpha("--color-surface", 0.9),
    );
```
  </TabItem>
</Tabs>

## 4. Escaping Back to Raw Iced

Because `.tw(...)` works on standard Iced widgets and returns an `iced::Element`, you can always drop back to raw Iced methods before `.tw(...)`, or skip ISS entirely for a custom widget or canvas:

```rust
use iced::widget::{button, container, text};
use iced::Length;
use iss::{tw, TwExt};

// Configure raw Iced widget options first, then apply ISS styling:
let custom_btn = button(text("Submit").tw(tw!("text-sm font-semibold text-white")))
    .width(Length::FillPortion(2))
    .padding([10, 18])
    .on_press(Message::Submit)
    .tw(tw!("bg-violet-600 hover:bg-violet-500 rounded-xl cursor-pointer"));

// Or use a raw Iced container::Style closure for one-off custom painting
// and place it right inside an ISS row_tw / col_tw / grid_tw layout:
let raw_panel = container(text("Custom Iced widget"))
    .width(Length::Fill)
    .padding(16)
    .style(container::rounded_box);
```
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "guides", "arbitrary-values.mdx"), arbitrary_values)

    # 5. Typed Rust Builders
    typed_builders = """---
title: Typed Rust Builders
description: Build Tailwind CSS v4 styles in pure Rust with iss::typed::* and iss::short::* for IDE autocomplete and compile-time type checking.
---

import { Tabs, TabItem } from '@astrojs/starlight/components';

If you prefer Rust methods and IDE autocomplete over utility class strings, every Tailwind CSS v4 utility and variant is also available as a typed method on `IssStyle`.

## `iss::typed::*` vs `iss::short::*`

- `use iss::typed::*;` imports `IssStyle`, `style()`, `palette`, `IssColor`, `IssLength`, `TwExt`, layout helpers, and `tw!`.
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

## Units: `TwUnit` vs Exact Pixels (`_px`)

Spacing and sizing methods follow Tailwind's `1 unit = 4px` scale via `TwUnit`, accepting integers and decimals (`.p(4)` = `16px`, `.py(1.5)` = `6px`). Append `_px` for exact pixels (`.p_px(14)`, `.w_px(280)`).

## State Builders, `.mix()`, and Mixing with `tw!()`

Chain state closures (`.hover(...)`, `.focus(...)`, `.active(...)`, `.disabled(...)`, `.dark(...)`), compose styles with `.mix(...)`, and freely mix typed builders with `tw!()` strings:

```rust
use iced::widget::{button, text};
use iss::typed::*;

let base = tw!("px-4 py-2 rounded-lg border border-zinc-700 cursor-pointer");

let interactive = IssStyle::new()
    .bg(palette::VIOLET_600)
    .hover(|s| s.bg(palette::VIOLET_500))
    .focus(|s| s.border_color(palette::VIOLET_300))
    .active(|s| s.bg(palette::VIOLET_700))
    .dark(|s| s.border_color(palette::ZINC_600));

let save_btn = button(text("Save").tw(tw!("text-sm font-semibold text-white")))
    .on_press(Message::Save)
    .tw(base.mix(interactive));
```
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "guides", "typed-builders.mdx"), typed_builders)

    # 6. Troubleshooting & Compiler Errors (NEW)
    troubleshooting = """---
title: Troubleshooting & Compiler Errors
description: Understand tw!() compile-time diagnostics, Tailwind v3 to v4 renames, rounded overflow clipping, Cargo features, and dynamic themes.
---

Because `tw!()` validates every utility class during compilation, most styling bugs show up immediately in `cargo check` instead of at runtime.

## 1. Mistyped Classes & `did you mean` Suggestions

When you mistype a utility name, color family, shade, or variant prefix inside `tw!("...")`, the compiler stops on that exact token and prints the closest valid match:

```rust
let bad = tw!("p-4 bg-blu-500"); // compile_fail: typo in color family
```

```text
error: tw! error: unknown Tailwind class 'bg-blu-500' (did you mean 'bg-blue-500'?)
```

Variant prefix typos and invalid shades produce targeted hints as well:

```text
error: tw! error: unknown Tailwind class 'hovr:bg-zinc-800' (did you mean 'hover:bg-zinc-800'?)
error: tw! error: unknown Tailwind class 'bg-violet-550' (hint: valid Tailwind color shades are 50, 100..900, 950)
```

Note that `tw!()` expects a **single string literal** (`tw!("p-4 bg-zinc-900")`). If you want to split a long style across variables or compose conditional classes, use [`.mix()`](/guides/reusable-styles/).

## 2. Common Tailwind v3 to v4 Renames

ISS targets **Tailwind CSS v4**. Several v3 utility names were renamed or replaced in v4:

| Tailwind v3 | Tailwind v4 (Use in ISS) | What ISS Does |
| --- | --- | --- |
| `bg-opacity-50` / `text-opacity-75` | `bg-violet-500/50` / `text-white/75` | Compile error with `/alpha` migration hint |
| `flex-shrink-0` / `flex-shrink` | `shrink-0` / `shrink` | Compile error suggesting `shrink-0` / `shrink` |
| `flex-grow-0` / `flex-grow` | `grow-0` / `grow` | Compile error suggesting `grow-0` / `grow` |
| `overflow-ellipsis` | `text-ellipsis` | Compile error suggesting `text-ellipsis` |
| `bg-gradient-to-r` | `bg-linear-to-r` | Prefer `bg-linear-to-*` in v4 (v3 alias also parses) |
| `shadow` / `rounded` | `shadow-sm` / `rounded-sm` | Prefer explicit v4 size suffixes (`shadow-sm`, `rounded-sm`) |

## 3. Common Iced Gotchas

### Child headers or buttons poke past `rounded-*` corners

If a card has `rounded-2xl` and its first child is a flush top bar or full-bleed image, add `overflow-hidden` to the rounded parent container so ISS clips child corners strictly to the parent's rounded arc:

```rust
use iced::widget::{button, container, text};
use iss::{col_tw, tw, TwExt};

let card = container(col_tw(
    [
        button(text("Header").tw(tw!("text-sm text-white")))
            .on_press(Message::HeaderClick)
            .tw(tw!("w-full px-4 py-3 bg-zinc-800 hover:bg-zinc-700")),
        container(text("Body").tw(tw!("text-sm text-zinc-300"))).tw(tw!("p-4")),
    ],
    tw!("w-full"),
))
.tw(tw!("w-[340px] rounded-2xl overflow-hidden bg-zinc-900 border border-zinc-800"));
```

### `backdrop-blur-*`, `blur-*`, or `mask-*` has no visible effect

Check two things:

1. **Cargo features:** Keep the default `tiny-skia` feature enabled in `Cargo.toml` (`iss = "0.1.0"`). If you set `default-features = false, features = ["wgpu"]`, software blur/mask effects fall back gracefully to solid fills.
2. **Translucent background + `isolate`:** `backdrop-blur-xl` blurs content *behind* the card. Make sure the parent stage has `isolate` (e.g. `stack_tw(..., tw!("isolate ..."))`) and the glass card uses a translucent background like `bg-[#120f1d]/65` instead of an opaque `bg-zinc-900`.

### `dark:*` or `(--token)` classes do not update at runtime

- For **dark mode**, either resolve styles with `vp.tw(...)` where `let vp = IssViewport::with_theme(width, is_dark);` or wrap your root tree in `theme_scope(is_dark, content)` / `dark_scope(content)` / `light_scope(content)`.
- For **theme variables** (`bg-(--color-brand)`), wrap your view in `theme_provider(Arc::clone(&self.theme), content)` so descendants read the active `IssTheme` live on every render.
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "guides", "troubleshooting.mdx"), troubleshooting)


def write_core_concepts() -> None:
    # 1. Styling with Utilities
    styling = """---
title: Styling with Utilities
description: Compile-time tw!() validation, arbitrary values, calc(), /alpha color opacity, and trailing ! important modifiers.
---

import { Tabs, TabItem } from '@astrojs/starlight/components';

Compose native Iced interfaces from atomic Tailwind CSS v4 classes. Every `tw!()` call validates class names, arbitrary expressions, and variant chains at compile time.

## Compile-Time Validation & Typo Diagnostics

`tw!()` validates every class name during compilation. Misspelled utilities fail fast during `cargo check` with closest-match suggestions.

<Tabs syncKey="api">
  <TabItem label="tw!()">
```rust
use iss::tw;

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
| CSS `calc()` | `w-[calc(100px+2rem)]`, `w-[calc(50%+25%)]`, `p-[calc(1rem+4px)]` | Folded at compile time for matching length or angle units |
| Arbitrary colors | `bg-[#0f172a]`, `text-[rgb(56,189,248)]` | Exact hex or RGB color parsed at compile time |
| Opacity modifier | `bg-violet-500/20`, `border-white/15`, `text-[#c4b5fd]/80` | Scales the color alpha channel |
| Type disambiguation | `bg-[length:200px_100px]`, `bg-[position:20%_40%]` | Tailwind v4 hint syntax for ambiguous property types |
| Important modifier | `p-6!`, `bg-rose-500!`, `hover:text-white!` | Trailing `!` (or leading `!`) overrides base cascade rules |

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

Inside `row_tw`, `col_tw`, `flex_tw`, `grid_tw`, and `list_tw`, ISS evaluates `first:`, `last:`, `only:`, `odd:`, `even:`, `nth-*`, `empty:`, direct-child `*:*`, and descendant `**:*`. Pseudo-element prefixes (`before:`, `after:`, `placeholder:`, `marker:`, `first-line:`, and `first-letter:`) render directly alongside your widget.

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

Mark any parent with `@container` (or a named container like `@container/panel`). During layout, ISS measures that container's actual width so descendants respond to their allotted space regardless of window size.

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
    .cq_named(ContainerBreakpoint::Sm, "panel", |s| s.flex_row().items_center())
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
| Typed builder methods | `.bg_var("--color-surface")`, `.bg_var_alpha("--color-brand", 0.2)` | Live theme variable binding on `IssStyle` |
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "core-concepts", "theme-variables.mdx"), theme_vars)


def write_utilities(utilities_by_section: dict[str, list[dict]]) -> None:
    util_by_slug = {u["slug"]: u for u in ALL_UTILITIES}
    section_by_slug = {s["slug"]: s for s in ALL_SECTIONS}

    # Master utilities directory page (/utilities/)
    sec_blocks = []
    for idx, sec in enumerate(ALL_SECTIONS, start=1):
        items = utilities_by_section[sec["slug"]]
        links = " · ".join(
            f"[{u['title']}](/utilities/{u['slug']}/)" for u in items
        )
        sec_blocks.append(
            f"## {idx}. {sec['title']}\n\n{strip_em_dashes(sec['summary'])}\n\n{links}\n"
        )

    master_mdx = f"""---
title: Utilities
description: Complete directory of Tailwind CSS v4 utility classes and typed Rust builders supported by ISS.
---

Every utility page below includes a rendered Iced preview, compile-time `tw!()` syntax, `iss::typed` Rust builder equivalents, and class reference tables.

{chr(10).join(sec_blocks)}
"""
    write_text(os.path.join(DOCS_CONTENT_DIR, "utilities", "index.mdx"), master_mdx)

    # All 184 individual utility pages
    for u in ALL_UTILITIES:
        slug = u["slug"]
        sec = section_by_slug[u["section"]]
        tw_url = f"https://tailwindcss.com/docs/{slug}"

        title_txt = u["title"]
        alt_txt = f"Iced + ISS preview demonstrating {title_txt}"
        cap_txt = f"ISS preview for {title_txt}"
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

        notes_section = ""
        if u["notes"]:
            notes_md = "\n".join(f"- {html_note_to_md(n)}" for n in u["notes"])
            notes_section = f"\n## Behavior Notes\n\n{notes_md}\n"

        related_links = []
        for rslug in u["related"]:
            target = util_by_slug.get(rslug)
            if target:
                related_links.append(f"[{target['title']}](/utilities/{rslug}/)")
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
{notes_section}{related_section}"""
        write_text(os.path.join(DOCS_CONTENT_DIR, "utilities", f"{slug}.mdx"), page_mdx)


# The "iss" wordmark from website/src/components/site/Wordmark.astro (viewBox 0 0 63 46),
# as polylines so PIL can draw it. Each "s" is two straight runs joined by quarter arcs.
def _wordmark_polylines(ox: float, oy: float, k: float) -> list[list[tuple[float, float]]]:
    import math

    def arc(cx: float, cy: float, r: float, a0: float, a1: float, n: int = 10) -> list[tuple[float, float]]:
        return [
            (cx + r * math.cos(math.radians(a0 + (a1 - a0) * i / n)), cy + r * math.sin(math.radians(a0 + (a1 - a0) * i / n)))
            for i in range(n + 1)
        ]

    def s_glyph(dx: float) -> list[tuple[float, float]]:
        pts = [(35 + dx, 19)]
        pts += arc(18.5 + dx, 23.5, 4.5, -90, -180)
        pts += arc(18.5 + dx, 26.5, 4.5, 180, 90)
        pts += arc(27.5 + dx, 35.5, 4.5, -90, 0)
        pts += arc(27.5 + dx, 38.5, 4.5, 0, 90)
        pts.append((11 + dx, 43))
        return pts

    lines = [[(3, 16), (3, 46)], s_glyph(0), s_glyph(28)]
    return [[(ox + x * k, oy + y * k) for x, y in line] for line in lines]


def _draw_wordmark(draw, ox: float, oy: float, k: float, ink, sheet) -> None:
    draw.rounded_rectangle([ox + 3.4 * k, oy + 1.6 * k, ox + 9.4 * k, oy + 7.6 * k], radius=1.3 * k, fill=sheet)
    draw.rounded_rectangle([ox, oy + 5 * k, ox + 6 * k, oy + 11 * k], radius=1.3 * k, fill=ink)
    for line in _wordmark_polylines(ox, oy, k):
        draw.line(line, fill=ink, width=round(6 * k), joint="curve")


def generate_og_card() -> None:
    """Render the 1200x630 Daylight OG card (<= 80 KB): wordmark, headline and the four looks."""
    from PIL import Image, ImageDraw, ImageFilter, ImageFont, features

    out_path = os.path.join(WEBSITE_DIR, "public", "assets", "og-card.png")
    os.makedirs(os.path.dirname(out_path), exist_ok=True)

    W, H, SS = 1200, 630, 2  # drawn at 2x and scaled down for clean edges

    # Sky mist ground with a warm glow in the top right, like the home page in Daylight.
    small = Image.new("RGB", (240, 126))
    px = small.load()
    for y in range(126):
        ny = y / 126.0
        for x in range(240):
            nx = x / 240.0
            top = (205, 226, 245)
            bottom = (236, 242, 248)
            r, g, b = (top[i] + (bottom[i] - top[i]) * ny for i in range(3))
            d = ((nx - 0.86) / 0.34) ** 2 + ((ny - 0.08) / 0.5) ** 2
            glow = max(0.0, 1.0 - d) ** 2 * 0.55
            r += (255 - r) * glow
            g += (226 - g) * glow
            b += (178 - b) * glow
            px[x, y] = (int(r), int(g), int(b))
    img = small.resize((W * SS, H * SS), Image.Resampling.BICUBIC).convert("RGBA")

    font_dir = os.path.join(REPO_ROOT, "crates", "iss-parity", "assets", "fonts")
    f_h1 = ImageFont.truetype(os.path.join(font_dir, "Inter-SemiBold.otf"), 58 * SS)
    f_sub = ImageFont.truetype(os.path.join(font_dir, "Inter-Regular.otf"), 25 * SS)
    f_card = ImageFont.truetype(os.path.join(font_dir, "Inter-SemiBold.otf"), 17 * SS)
    f_small = ImageFont.truetype(os.path.join(font_dir, "Inter-Regular.otf"), 14 * SS)
    f_mono = ImageFont.truetype(os.path.join(font_dir, "LiberationMono-Regular.ttf"), 20 * SS)

    ink = (17, 19, 24, 255)
    ink2 = (59, 67, 84, 255)
    accent = (47, 107, 222, 255)

    # Four look cards on the right, each with the same small settings panel.
    looks = [
        ("Daylight", (226, 238, 249), (255, 255, 255), ink, (47, 107, 222)),
        ("Midnight", (16, 21, 36), (27, 33, 50), (238, 242, 248, 255), (142, 197, 255)),
        ("Paper", (241, 235, 224), (255, 253, 248), (27, 25, 21, 255), (194, 81, 28)),
        ("Smoked Glass", (22, 23, 28), (38, 40, 46), (244, 239, 232, 255), (240, 180, 90)),
    ]
    cw, ch, gap = 228, 168, 18
    gx, gy = 700, 128
    shadow = Image.new("RGBA", img.size, (0, 0, 0, 0))
    sd = ImageDraw.Draw(shadow)
    for i in range(4):
        x = (gx + (i % 2) * (cw + gap)) * SS
        y = (gy + (i // 2) * (ch + gap)) * SS
        sd.rounded_rectangle([x, y + 18 * SS, x + cw * SS, y + (ch + 10) * SS], radius=22 * SS, fill=(29, 52, 96, 60))
    # Draw on RGB so translucent fills blend with what is underneath.
    img = Image.alpha_composite(img, shadow.filter(ImageFilter.GaussianBlur(18 * SS))).convert("RGB")
    draw = ImageDraw.Draw(img, "RGBA")
    for i, (name, ground, panel, text, acc) in enumerate(looks):
        x = (gx + (i % 2) * (cw + gap)) * SS
        y = (gy + (i // 2) * (ch + gap)) * SS
        draw.rounded_rectangle([x, y, x + cw * SS, y + ch * SS], radius=22 * SS, fill=ground + (255,))
        p0, p1 = x + 14 * SS, y + 14 * SS
        draw.rounded_rectangle([p0, p1, x + (cw - 14) * SS, y + 104 * SS], radius=14 * SS, fill=panel + (255,))
        draw.text((p0 + 14 * SS, p1 + 12 * SS), "Night light", font=f_card, fill=text)
        draw.text((p0 + 14 * SS, p1 + 36 * SS), "Until 07:00", font=f_small, fill=text[:3] + (150,))
        tx = x + (cw - 14 - 14 - 40) * SS
        draw.rounded_rectangle([tx, p1 + 16 * SS, tx + 40 * SS, p1 + 40 * SS], radius=12 * SS, fill=acc + (255,))
        draw.ellipse([tx + 19 * SS, p1 + 19 * SS, tx + 37 * SS, p1 + 37 * SS], fill=(255, 255, 255, 255))
        draw.rounded_rectangle([p0 + 14 * SS, p1 + 66 * SS, x + (cw - 28) * SS, p1 + 72 * SS], radius=3 * SS, fill=text[:3] + (36,))
        draw.rounded_rectangle([p0 + 14 * SS, p1 + 66 * SS, p0 + 120 * SS, p1 + 72 * SS], radius=3 * SS, fill=acc + (255,))
        draw.text((x + 16 * SS, y + 124 * SS), name, font=f_card, fill=text)

    # Wordmark, headline, one line of copy and the install command.
    _draw_wordmark(draw, 76 * SS, 82 * SS, 1.35 * SS, ink, accent)
    draw.text((72 * SS, 190 * SS), "Tailwind classes", font=f_h1, fill=ink)
    draw.text((72 * SS, 256 * SS), "for native Rust apps", font=f_h1, fill=ink)
    draw.text((76 * SS, 360 * SS), "Style Iced widgets with the classes you already", font=f_sub, fill=ink2)
    draw.text((76 * SS, 394 * SS), "know, checked when your app compiles.", font=f_sub, fill=ink2)
    draw.rounded_rectangle([74 * SS, 466 * SS, 350 * SS, 520 * SS], radius=27 * SS, fill=(255, 255, 255, 170), outline=(17, 19, 24, 22), width=SS)
    draw.text((98 * SS, 482 * SS), "$", font=f_mono, fill=(100, 109, 129, 255))
    draw.text((122 * SS, 482 * SS), "cargo add iced iss", font=f_mono, fill=ink)

    img = img.resize((W, H), Image.Resampling.LANCZOS).convert("RGB")
    # libimagequant keeps the small accent areas and dithers the sky without banding.
    method = Image.Quantize.LIBIMAGEQUANT if features.check_feature("libimagequant") else Image.Quantize.FASTOCTREE
    for colors in (256, 192, 128):
        img.quantize(colors=colors, method=method).save(out_path, format="PNG", optimize=True)
        size_kb = os.path.getsize(out_path) / 1024.0
        if size_kb <= 80.0:
            break
    print(f"Generated {out_path} ({W}x{H}, {size_kb:.1f} KB)")


def generate_favicon_ico() -> None:
    """Render a multi-size (16/32/48) favicon.ico matching website/public/favicon.svg."""
    from PIL import Image, ImageDraw

    out_path = os.path.join(WEBSITE_DIR, "public", "favicon.ico")
    os.makedirs(os.path.dirname(out_path), exist_ok=True)

    # favicon.svg uses a 32 unit grid; draw it 16x larger and let the ICO writer scale down.
    k = 16
    img = Image.new("RGBA", (32 * k, 32 * k), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img, "RGBA")
    draw.rounded_rectangle([0, 0, 32 * k - 1, 32 * k - 1], radius=8 * k, fill=(17, 19, 24, 255))
    draw.rounded_rectangle([12 * k, 7 * k, 24 * k, 19 * k], radius=3 * k, fill=(142, 197, 255, 255))
    draw.rounded_rectangle([8 * k, 13 * k, 20 * k, 25 * k], radius=3 * k, fill=(255, 255, 255, 255))

    img.save(out_path, format="ICO", sizes=[(16, 16), (32, 32), (48, 48)])
    print(f"Generated {out_path} ({os.path.getsize(out_path)} bytes)")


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
    generate_favicon_ico()
    generate_og_card()
    print(
        f"Synced Starlight content: 6 guides + 5 core concepts + 1 utilities index + {len(ALL_UTILITIES)} utility pages."
    )


if __name__ == "__main__":
    main()
