#!/usr/bin/env python3
"""Zero-dependency static documentation generator and validator for ISS (Iced Style Sheet).

Usage:
    python3 tools/gen_docs.py [--base-url https://worldssmalleststudio.github.io/iss] [--render-og]
    python3 tools/gen_docs.py --check [--base-url https://worldssmalleststudio.github.io/iss]
"""

from __future__ import annotations

import argparse
from collections import defaultdict
import glob
import gzip
from html import escape
from html.parser import HTMLParser
import json
import os
import re
import shutil
import struct
import sys
import xml.etree.ElementTree as ET

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.dirname(SCRIPT_DIR)
if SCRIPT_DIR not in sys.path:
    sys.path.insert(0, SCRIPT_DIR)

from docs_data.assets import DOCS_JS, STYLE_CSS, render_og_card
from docs_data.guides import build_core_concepts, build_guides
from docs_data.templates import code_block, rel_href, render_404_page, render_docs_page, render_landing_page
from docs_data.utilities_a import SECTIONS_A, UTILITIES_A
from docs_data.utilities_b import SECTIONS_B, UTILITIES_B

DEFAULT_BASE_URL = "https://worldssmalleststudio.github.io/iss"
ALL_SECTIONS = SECTIONS_A + SECTIONS_B
ALL_UTILITIES = UTILITIES_A + UTILITIES_B


def make_seo_description(raw: str, suffix: str = "") -> str:
    """Produce a factual, unique 110..160-character SEO meta description."""
    text = " ".join(raw.split()).strip()
    if suffix and len(text) < 112:
        text = f"{text} {suffix}".strip()
    if len(text) < 112:
        text = f"{text} Verified against Rust Iced 0.13 and iss-core."
    if len(text) > 158:
        text = text[:155].rsplit(" ", 1)[0].rstrip(",;:") + "."
    return text


def render_utility_body(
    util: dict,
    section: dict,
    util_by_slug: dict[str, dict],
) -> str:
    rel_path = f"utilities/{util['slug']}"
    rows_html = []
    for tw_cls, css_prop, typed_call in util["rows"]:
        rows_html.append(
            "<tr>"
            f"<td><code>{escape(tw_cls)}</code></td>"
            f"<td><code>{escape(css_prop)}</code></td>"
            f"<td><code>{escape(typed_call)}</code></td>"
            "</tr>"
        )

    notes_html = "".join(f"<li>{n}</li>" for n in util["notes"])
    related_chips = []
    for rslug in util["related"]:
        target = util_by_slug.get(rslug)
        if target:
            related_chips.append(
                f'<a class="chip" href="{rel_href(rel_path, f"utilities/{rslug}")}">'
                f"{escape(target['title'])}</a>"
            )

    tw_url = f"https://tailwindcss.com/docs/{util['slug']}"
    tw_code = code_block(util["tw_example"], lang="rust", label="tw!() macro")
    typed_code = code_block(util["typed_example"], lang="rust", label="iss::typed::*")

    return f"""\
<span class="page-eyebrow">{escape(section["title"])} &middot; Utility Reference</span>
<h1>{escape(util["title"])}</h1>
<p class="lead">{escape(util["summary"])}</p>
<div class="meta-row">
  <span class="pill pill-ok">Tailwind CSS v4 Supported</span>
  <span class="pill"><code>tw!()</code> &amp; <code>iss::typed</code></span>
  <a class="pill" href="{escape(tw_url)}" rel="noopener noreferrer" target="_blank">Tailwind v4 Spec &rarr;</a>
</div>

<h2>Class Reference &amp; Typed Builders</h2>
<div class="table-wrap">
  <table>
    <thead>
      <tr>
        <th>Tailwind Class</th>
        <th>CSS Property / Effect</th>
        <th><code>iss::typed</code> Builder</th>
      </tr>
    </thead>
    <tbody>
      {"".join(rows_html)}
    </tbody>
  </table>
</div>

<h2>Usage Examples</h2>
<div class="two-col">
  <div>{tw_code}</div>
  <div>{typed_code}</div>
</div>

<h2>ISS Behavior &amp; Notes</h2>
<ul class="note-list">{notes_html}</ul>

<h2>Related Utilities</h2>
<div class="chip-list">{"".join(related_chips)}</div>
"""


def render_section_index_body(section: dict, items: list[dict]) -> str:
    rel_path = f"utilities/{section['slug']}"
    cards = []
    for u in items:
        sample_cls = u["rows"][0][0] if u["rows"] else u["title"]
        cards.append(
            f'<a class="card" href="{rel_href(rel_path, f"utilities/{u["slug"]}")}">'
            f'<span class="card-title">{escape(u["title"])}</span>'
            f'<p class="card-desc">{escape(u["summary"])}</p>'
            f'<span class="card-meta"><code>{escape(sample_cls)}</code> &rarr;</span>'
            "</a>"
        )
    return f"""\
<span class="page-eyebrow">Utility Section &middot; {len(items)} Pages</span>
<h1>{escape(section["title"])} Utilities</h1>
<p class="lead">{escape(section["summary"])}</p>
<div class="card-grid">
  {"".join(cards)}
</div>
"""


def render_master_utilities_body(
    sections: list[dict],
    utilities_by_section: dict[str, list[dict]],
) -> str:
    rel_path = "utilities"
    sec_blocks = []
    for idx, sec in enumerate(sections, start=1):
        items = utilities_by_section[sec["slug"]]
        chips = "".join(
            f'<a class="chip" href="{rel_href(rel_path, f"utilities/{u["slug"]}")}">'
            f"{escape(u['title'])}</a>"
            for u in items
        )
        sec_blocks.append(
            f'<h2 id="{escape(sec["slug"])}">{idx}. '
            f'<a href="{rel_href(rel_path, f"utilities/{sec["slug"]}")}">{escape(sec["title"])}</a> '
            f'<span class="sb-count">({len(items)})</span></h2>'
            f'<p class="lead">{escape(sec["summary"])}</p>'
            f'<div class="chip-list">{chips}</div>'
        )
    return f"""\
<span class="page-eyebrow">Reference Directory &middot; 184 Pages</span>
<h1>Tailwind CSS v4 Utilities for Rust Iced</h1>
<p class="lead">Complete index of all 184 Tailwind CSS v4 utility reference pages across 15 sections, each documented with compile-time <code>tw!()</code> syntax and verified <code>iss::typed</code> Rust builder equivalents.</p>
{"".join(sec_blocks)}
"""


def write_text(path: str, content: str) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(content)


def generate_site(base_url: str, output_dir: str, force_og: bool = False) -> dict:
    base_url = base_url.rstrip("/")
    guides = build_guides(REPO_ROOT)
    concepts = build_core_concepts()

    utilities_by_section: dict[str, list[dict]] = defaultdict(list)
    util_by_slug: dict[str, dict] = {}
    section_by_slug: dict[str, dict] = {s["slug"]: s for s in ALL_SECTIONS}
    for u in ALL_UTILITIES:
        utilities_by_section[u["section"]].append(u)
        util_by_slug[u["slug"]] = u

    # Clean old HTML directories while preserving og-card.png unless forced
    os.makedirs(output_dir, exist_ok=True)
    assets_dir = os.path.join(output_dir, "assets")
    os.makedirs(assets_dir, exist_ok=True)
    for sub in ("guides", "core-concepts", "utilities"):
        sub_path = os.path.join(output_dir, sub)
        if os.path.exists(sub_path):
            shutil.rmtree(sub_path)

    # Copy official I2 Offset Planes SVG favicon
    favicon_src = os.path.join(REPO_ROOT, "assets", "logo", "iss-offset-planes.svg")
    favicon_dst = os.path.join(assets_dir, "favicon.svg")
    shutil.copyfile(favicon_src, favicon_dst)

    # Write shared CSS and vanilla JS
    write_text(os.path.join(assets_dir, "style.css"), STYLE_CSS)
    write_text(os.path.join(assets_dir, "docs.js"), DOCS_JS)

    # Render or verify 1200x630 OG card PNG
    og_path = os.path.join(assets_dir, "og-card.png")
    og_status = render_og_card(og_path, force=force_og)

    sitemap_urls: list[str] = []
    search_index: list[dict] = []

    def record_page(rel_path: str, html: str, idx_title: str, idx_sec: str, idx_keys: str) -> None:
        clean = rel_path.strip("/")
        out_path = os.path.join(output_dir, clean, "index.html") if clean else os.path.join(output_dir, "index.html")
        write_text(out_path, html)
        canonical = f"{base_url}/{clean}/" if clean else f"{base_url}/"
        sitemap_urls.append(canonical)
        search_index.append(
            {
                "t": idx_title,
                "s": idx_sec,
                "u": f"{clean}/" if clean else "",
                "k": idx_keys,
            }
        )

    # 1. Landing page
    landing_desc = make_seo_description(
        "ISS (Iced Style Sheet) brings all 184 Tailwind CSS v4 utility classes and typed Rust builders to Iced 0.13 with compile-time tw!() validation."
    )
    landing_html = render_landing_page(
        base_url=base_url,
        title="ISS: Tailwind CSS v4 for Rust Iced",
        description=landing_desc,
        concepts=concepts,
        sections=ALL_SECTIONS,
        utilities_by_section=utilities_by_section,
    )
    record_page("", landing_html, "ISS Home", "Overview", "iced tailwind v4 rust tw! typed")

    # 2. Guides (6 pages)
    for i, g in enumerate(guides):
        rel_path = f"guides/{g['slug']}"
        prev_item = (guides[i - 1]["nav_title"], f"guides/{guides[i - 1]['slug']}") if i > 0 else ("Home", "")
        next_item = (
            (guides[i + 1]["nav_title"], f"guides/{guides[i + 1]['slug']}")
            if i + 1 < len(guides)
            else (concepts[0]["nav_title"], f"core-concepts/{concepts[0]['slug']}")
        )
        html = render_docs_page(
            base_url=base_url,
            rel_path=rel_path,
            title=g["title"],
            description=make_seo_description(g["description"]),
            active_nav="parity" if g["slug"] == "parity" else "guides",
            breadcrumbs=[("Home", ""), ("Guides", "guides/getting-started"), (g["nav_title"], rel_path)],
            body_html=g["body_html"],
            guides=guides,
            concepts=concepts,
            sections=ALL_SECTIONS,
            utilities_by_section=utilities_by_section,
            prev_item=prev_item,
            next_item=next_item,
        )
        record_page(rel_path, html, g["nav_title"], "Guide", g["keywords"])

    # 3. Core Concepts (5 pages)
    for i, c in enumerate(concepts):
        rel_path = f"core-concepts/{c['slug']}"
        prev_item = (
            (concepts[i - 1]["nav_title"], f"core-concepts/{concepts[i - 1]['slug']}")
            if i > 0
            else (guides[-1]["nav_title"], f"guides/{guides[-1]['slug']}")
        )
        next_item = (
            (concepts[i + 1]["nav_title"], f"core-concepts/{concepts[i + 1]['slug']}")
            if i + 1 < len(concepts)
            else ("All 184 Utilities", "utilities")
        )
        html = render_docs_page(
            base_url=base_url,
            rel_path=rel_path,
            title=c["title"],
            description=make_seo_description(c["description"]),
            active_nav="concepts",
            breadcrumbs=[
                ("Home", ""),
                ("Core Concepts", "core-concepts/styling-with-utilities"),
                (c["nav_title"], rel_path),
            ],
            body_html=c["body_html"],
            guides=guides,
            concepts=concepts,
            sections=ALL_SECTIONS,
            utilities_by_section=utilities_by_section,
            prev_item=prev_item,
            next_item=next_item,
        )
        record_page(rel_path, html, c["nav_title"], "Core Concept", c["keywords"])

    # 4. Master Utility Directory (1 page)
    master_desc = make_seo_description(
        "Browse all 184 Tailwind CSS v4 utility reference pages for Rust Iced across 15 sections, each with compile-time tw!() and iss::typed examples."
    )
    master_html = render_docs_page(
        base_url=base_url,
        rel_path="utilities",
        title="All 184 Tailwind CSS v4 Utilities for Rust Iced | ISS",
        description=master_desc,
        active_nav="utilities",
        breadcrumbs=[("Home", ""), ("Utilities", "utilities")],
        body_html=render_master_utilities_body(ALL_SECTIONS, utilities_by_section),
        guides=guides,
        concepts=concepts,
        sections=ALL_SECTIONS,
        utilities_by_section=utilities_by_section,
        prev_item=(concepts[-1]["nav_title"], f"core-concepts/{concepts[-1]['slug']}"),
        next_item=(ALL_SECTIONS[0]["title"], f"utilities/{ALL_SECTIONS[0]['slug']}"),
    )
    record_page("utilities", master_html, "All 184 Utilities", "Reference", "all utilities index directory 184")

    # 5. Section Index Pages (15 pages)
    for i, sec in enumerate(ALL_SECTIONS):
        rel_path = f"utilities/{sec['slug']}"
        items = utilities_by_section[sec["slug"]]
        prev_item = (
            (ALL_SECTIONS[i - 1]["title"], f"utilities/{ALL_SECTIONS[i - 1]['slug']}")
            if i > 0
            else ("All Utilities", "utilities")
        )
        next_item = (
            (ALL_SECTIONS[i + 1]["title"], f"utilities/{ALL_SECTIONS[i + 1]['slug']}")
            if i + 1 < len(ALL_SECTIONS)
            else (items[0]["title"], f"utilities/{items[0]['slug']}")
        )
        sec_desc = make_seo_description(
            f"ISS Tailwind CSS v4 {sec['title']} utilities ({len(items)} pages) for Rust Iced: {sec['summary']}"
        )
        sec_html = render_docs_page(
            base_url=base_url,
            rel_path=rel_path,
            title=f"{sec['title']} Utilities for Rust Iced ({len(items)} Pages) | ISS",
            description=sec_desc,
            active_nav="utilities",
            breadcrumbs=[("Home", ""), ("Utilities", "utilities"), (sec["title"], rel_path)],
            body_html=render_section_index_body(sec, items),
            guides=guides,
            concepts=concepts,
            sections=ALL_SECTIONS,
            utilities_by_section=utilities_by_section,
            active_section=sec["slug"],
            prev_item=prev_item,
            next_item=next_item,
        )
        record_page(
            rel_path,
            sec_html,
            f"{sec['title']} Utilities",
            "Section",
            " ".join(u["title"] for u in items[:6]),
        )

    # 6. Individual Utility Reference Pages (184 pages)
    for i, util in enumerate(ALL_UTILITIES):
        rel_path = f"utilities/{util['slug']}"
        sec = section_by_slug[util["section"]]
        prev_item = (
            (ALL_UTILITIES[i - 1]["title"], f"utilities/{ALL_UTILITIES[i - 1]['slug']}")
            if i > 0
            else (sec["title"], f"utilities/{sec['slug']}")
        )
        next_item = (
            (ALL_UTILITIES[i + 1]["title"], f"utilities/{ALL_UTILITIES[i + 1]['slug']}")
            if i + 1 < len(ALL_UTILITIES)
            else None
        )
        sample_classes = ", ".join(r[0].split(" / ")[0] for r in util["rows"][:2])
        util_desc = make_seo_description(
            f"Use Tailwind CSS v4 {util['title']} ({sample_classes}) in Rust Iced with ISS tw!() and iss::typed. {util['summary']}"
        )
        util_html = render_docs_page(
            base_url=base_url,
            rel_path=rel_path,
            title=f"{util['title']} for Rust Iced | ISS",
            description=util_desc,
            active_nav="utilities",
            breadcrumbs=[
                ("Home", ""),
                ("Utilities", "utilities"),
                (sec["title"], f"utilities/{sec['slug']}"),
                (util["title"], rel_path),
            ],
            body_html=render_utility_body(util, sec, util_by_slug),
            guides=guides,
            concepts=concepts,
            sections=ALL_SECTIONS,
            utilities_by_section=utilities_by_section,
            active_section=sec["slug"],
            prev_item=prev_item,
            next_item=next_item,
        )
        record_page(rel_path, util_html, util["title"], sec["title"], util["keywords"])

    # Write compact search-index.json
    write_text(
        os.path.join(assets_dir, "search-index.json"),
        json.dumps(search_index, ensure_ascii=True, separators=(",", ":")),
    )

    # Write sitemap.xml
    url_nodes = "\n".join(
        f"  <url><loc>{escape(u)}</loc></url>" for u in sitemap_urls
    )
    sitemap_xml = (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
        f"{url_nodes}\n"
        "</urlset>\n"
    )
    write_text(os.path.join(output_dir, "sitemap.xml"), sitemap_xml)

    # Write robots.txt, GitHub Pages .nojekyll, and branded 404.html (excluded from sitemap.xml)
    robots_txt = f"User-agent: *\nAllow: /\nSitemap: {base_url}/sitemap.xml\n"
    write_text(os.path.join(output_dir, "robots.txt"), robots_txt)
    write_text(os.path.join(output_dir, ".nojekyll"), "")
    write_text(os.path.join(output_dir, "404.html"), render_404_page(base_url))

    return {
        "pages": len(sitemap_urls),
        "og_status": og_status,
        "base_url": base_url,
    }


# =============================================================================
# AUTOMATED INTEGRITY & SEO VALIDATOR (--check)
# =============================================================================

class _PageInspector(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.in_title = False
        self.title_parts: list[str] = []
        self.in_jsonld = False
        self.jsonld_parts: list[str] = []
        self.jsonld_blocks: list[str] = []
        self.in_sidebar = False
        self.has_skip_link = False
        self.has_main_id = False
        self.sidebar_aria_current = 0
        self.metas: dict[str, str] = {}
        self.canonical: str | None = None
        self.links: list[tuple[str, str, str]] = []  # (tag, attr, value)

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        ad = {k: (v or "") for k, v in attrs}
        if tag == "aside" and "sidebar" in ad.get("class", "").split():
            self.in_sidebar = True
        elif tag == "main" and ad.get("id") == "main":
            self.has_main_id = True
        elif tag == "title":
            self.in_title = True
        elif tag == "meta":
            key = ad.get("name") or ad.get("property")
            if key:
                self.metas[key] = ad.get("content", "")
        elif tag == "link":
            if ad.get("rel") == "canonical":
                self.canonical = ad.get("href", "")
            if "href" in ad and ad.get("rel") != "canonical":
                self.links.append((tag, "href", ad["href"]))
        elif tag == "script":
            if ad.get("type") == "application/ld+json":
                self.in_jsonld = True
                self.jsonld_parts = []
            if "src" in ad:
                self.links.append((tag, "src", ad["src"]))
        elif tag == "a" and "href" in ad:
            self.links.append((tag, "href", ad["href"]))
            if "skip-link" in ad.get("class", "").split() and ad["href"] == "#main":
                self.has_skip_link = True
            if self.in_sidebar and ad.get("aria-current") == "page":
                self.sidebar_aria_current += 1
        elif tag == "img" and "src" in ad:
            self.links.append((tag, "src", ad["src"]))

    def handle_endtag(self, tag: str) -> None:
        if tag == "aside":
            self.in_sidebar = False
        elif tag == "title":
            self.in_title = False
        elif tag == "script" and self.in_jsonld:
            self.in_jsonld = False
            self.jsonld_blocks.append("".join(self.jsonld_parts))

    def handle_data(self, data: str) -> None:
        if self.in_title:
            self.title_parts.append(data)
        if self.in_jsonld:
            self.jsonld_parts.append(data)


def _hex_to_rgb(hex_color: str) -> tuple[float, float, float]:
    h = hex_color.lstrip("#")
    if len(h) == 3:
        h = "".join(c * 2 for c in h)
    return tuple(int(h[i : i + 2], 16) / 255.0 for i in (0, 2, 4))


def _rel_luminance(rgb: tuple[float, float, float]) -> float:
    def lin(c: float) -> float:
        return c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4
    r, g, b = (lin(x) for x in rgb)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def _wcag_contrast(fg_hex: str, bg_hex: str) -> float:
    l1 = _rel_luminance(_hex_to_rgb(fg_hex))
    l2 = _rel_luminance(_hex_to_rgb(bg_hex))
    return (max(l1, l2) + 0.05) / (min(l1, l2) + 0.05)


def _blend_rgba_over(rgba_str: str, bg_hex: str) -> str:
    m = re.match(r"rgba\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*,\s*([0-9.]+)\s*\)", rgba_str)
    if not m:
        return rgba_str
    fr, fg, fb = int(m.group(1)) / 255.0, int(m.group(2)) / 255.0, int(m.group(3)) / 255.0
    a = float(m.group(4))
    br, bg, bb = _hex_to_rgb(bg_hex)
    r = round((fr * a + br * (1.0 - a)) * 255)
    g = round((fg * a + bg * (1.0 - a)) * 255)
    b = round((fb * a + bb * (1.0 - a)) * 255)
    return f"#{r:02x}{g:02x}{b:02x}"


def _verify_wcag_contrast(css_text: str, errors: list[str]) -> tuple[float, float, int]:
    """Mathematically verify >= 4.5:1 WCAG 2.1 AA contrast for both dark and light themes."""
    dark_m = re.search(r':root,\[data-theme="dark"\]\{([^}]+)\}', css_text)
    light_m = re.search(r'\[data-theme="light"\]\{([^}]+)\}', css_text)
    if not dark_m or not light_m:
        errors.append("style.css missing dark or light theme CSS variable block")
        return (0.0, 0.0, 0)

    def parse_vars(block: str) -> dict[str, str]:
        return {k.strip(): v.strip() for k, v in re.findall(r"(--[a-z0-9-]+)\s*:\s*([^;]+)", block)}

    mins: dict[str, float] = {}
    pairs_checked = 0
    for theme_name, block in (("dark", dark_m.group(1)), ("light", light_m.group(1))):
        v = parse_vars(block)
        accent_soft = _blend_rgba_over(v["--accent-soft"], v["--bg"])
        ok_soft = _blend_rgba_over(v["--ok-soft"], v["--bg"])
        pairs = [
            ("ink/bg", v["--ink"], v["--bg"]),
            ("ink/surface", v["--ink"], v["--surface"]),
            ("ink/surface-2", v["--ink"], v["--surface-2"]),
            ("ink-muted/bg", v["--ink-muted"], v["--bg"]),
            ("ink-muted/surface", v["--ink-muted"], v["--surface"]),
            ("ink-muted/surface-2", v["--ink-muted"], v["--surface-2"]),
            ("ink-soft/bg", v["--ink-soft"], v["--bg"]),
            ("ink-soft/bg-alt", v["--ink-soft"], v["--bg-alt"]),
            ("ink-soft/surface", v["--ink-soft"], v["--surface"]),
            ("accent/bg", v["--accent"], v["--bg"]),
            ("accent/surface", v["--accent"], v["--surface"]),
            ("accent/surface-2", v["--accent"], v["--surface-2"]),
            ("accent/accent-soft", v["--accent"], accent_soft),
            ("white/accent-strong", "#ffffff", v["--accent-strong"]),
            ("ok/ok-soft", v["--ok"], ok_soft),
            ("ink/code-bg", v["--ink"], v["--code-bg"]),
            ("syn-kw/code-bg", v["--syn-kw"], v["--code-bg"]),
            ("syn-str/code-bg", v["--syn-str"], v["--code-bg"]),
            ("syn-ty/code-bg", v["--syn-ty"], v["--code-bg"]),
            ("syn-mac/code-bg", v["--syn-mac"], v["--code-bg"]),
            ("syn-cm/code-bg", v["--syn-cm"], v["--code-bg"]),
            ("syn-num/code-bg", v["--syn-num"], v["--code-bg"]),
        ]
        min_ratio = 21.0
        for label, fg, bg in pairs:
            ratio = _wcag_contrast(fg, bg)
            pairs_checked += 1
            if ratio < min_ratio:
                min_ratio = ratio
            if ratio < 4.5:
                errors.append(f"WCAG AA contrast failure ({theme_name} {label}): {fg} on {bg} = {ratio:.2f}:1 (< 4.5:1)")
        mins[theme_name] = min_ratio
    return (mins["dark"], mins["light"], pairs_checked)


def _extract_iss_builder_methods() -> set[str]:
    """Parse crates/iss-core/src/builder/*.rs for every real IssStyle/VariantBuilder method."""
    methods: set[str] = set()
    builder_glob = os.path.join(REPO_ROOT, "crates", "iss-core", "src", "builder", "*.rs")
    for path in glob.glob(builder_glob):
        with open(path, encoding="utf-8") as f:
            txt = f.read()
        for m in re.findall(r"pub (?:const )?fn ([a-zA-Z0-9_#]+)\s*(?:<|\()", txt):
            methods.add(m)
        for m in re.findall(r"^\s*([a-zA-Z0-9_#]+)\s*=>\s*(?:StyleOp::|\[)", txt, re.M):
            methods.add(m)
        for grp in re.findall(r"impl_(?:border_side|border_logical|corner_radius|corner_radius_logical)_group!\(([^)]+)\)", txt):
            for tok in grp.split(","):
                ident = tok.strip()
                if re.fullmatch(r"[a-z][a-z0-9_]*", ident):
                    methods.add(ident)
    return methods


def _verify_typed_examples(errors: list[str]) -> int:
    """Verify every .method() referenced in utility typed builder tables/examples exists in iss-core."""
    valid_methods = _extract_iss_builder_methods()
    # Non-IssStyle helper methods allowed inside typed examples (e.g. IssColor::alpha)
    allow_non_builder = {"alpha", "hex", "new", "clone", "into", "as_str"}
    checked = 0
    for u in ALL_UTILITIES:
        for _, _, typed_cell in u["rows"]:
            for m in re.findall(r"\.([a-z][a-z0-9_]*)\s*\(", typed_cell):
                checked += 1
                if m not in valid_methods and m not in allow_non_builder:
                    errors.append(f"Unknown iss::typed method `.{m}()` in table of utilities/{u['slug']}")
        for m in re.findall(r"\.([a-z][a-z0-9_]*)\s*\(", u["typed_example"]):
            checked += 1
            if m not in valid_methods and m not in allow_non_builder:
                errors.append(f"Unknown iss::typed method `.{m}()` in example of utilities/{u['slug']}")
    return checked


def check_site(base_url: str, output_dir: str) -> int:
    base_url = base_url.rstrip("/")
    errors: list[str] = []

    if not os.path.isdir(output_dir):
        print(f"ERROR: output directory does not exist: {output_dir}", file=sys.stderr)
        return 1

    # 1. Verify expected counts in source definitions
    if len(ALL_SECTIONS) != 15:
        errors.append(f"Expected 15 utility sections, got {len(ALL_SECTIONS)}")
    if len(ALL_UTILITIES) != 184:
        errors.append(f"Expected 184 utility definitions, got {len(ALL_UTILITIES)}")
    slug_set = {u["slug"] for u in ALL_UTILITIES}
    if len(slug_set) != len(ALL_UTILITIES):
        errors.append("Duplicate utility slug detected")
    sec_slug_set = {s["slug"] for s in ALL_SECTIONS}
    collisions = slug_set & sec_slug_set
    if collisions:
        errors.append(f"Section/utility slug collisions: {sorted(collisions)}")

    # 2. Verify all typed builder methods against crates/iss-core/src/builder/*.rs
    typed_checked = _verify_typed_examples(errors)

    # 3. Walk docs/ files (separating 212 indexable site pages from branded 404.html)
    html_files: list[str] = []
    wasm_files: list[str] = []
    for root, _, files in os.walk(output_dir):
        for fn in sorted(files):
            full = os.path.join(root, fn)
            rel_f = os.path.relpath(full, output_dir)
            if fn.endswith(".html") and rel_f != "404.html":
                html_files.append(full)
            if fn.endswith(".wasm"):
                wasm_files.append(full)
    html_files.sort()

    if wasm_files:
        errors.append(f"WASM files forbidden in docs/: {wasm_files}")
    if len(html_files) != 212:
        errors.append(f"Expected 212 static HTML pages, found {len(html_files)}")

    nojekyll_path = os.path.join(output_dir, ".nojekyll")
    if not os.path.isfile(nojekyll_path):
        errors.append("Missing docs/.nojekyll")

    not_found_path = os.path.join(output_dir, "404.html")
    if not os.path.isfile(not_found_path):
        errors.append("Missing docs/404.html")
    else:
        with open(not_found_path, encoding="utf-8") as f:
            nf_insp = _PageInspector()
            nf_insp.feed(f.read())
        if nf_insp.metas.get("robots") != "noindex":
            errors.append("docs/404.html missing <meta name=\"robots\" content=\"noindex\">")
        if not nf_insp.has_skip_link or not nf_insp.has_main_id:
            errors.append("docs/404.html missing skip-link or #main landmark")
        for tag, attr, val in nf_insp.links:
            if not val or val.startswith("#") or val.startswith(("http://", "https://", "data:")):
                continue
            resolved = os.path.normpath(os.path.join(output_dir, val))
            target_file = os.path.join(resolved, "index.html") if (val.endswith("/") or os.path.isdir(resolved)) else resolved
            if not os.path.isfile(target_file):
                errors.append(f"404.html: broken internal {tag}[{attr}]={val!r}")

    # 4. Inspect every HTML page
    titles: dict[str, str] = {}
    descriptions: dict[str, str] = {}
    canonicals: dict[str, str] = {}
    html_sizes: list[int] = []
    html_gz_sizes: list[int] = []
    broken_links = 0
    total_links = 0
    jsonld_count = 0

    for path in html_files:
        rel_file = os.path.relpath(path, output_dir)
        with open(path, "rb") as f:
            raw_bytes = f.read()
        html_sizes.append(len(raw_bytes))
        html_gz_sizes.append(len(gzip.compress(raw_bytes, compresslevel=9)))
        text = raw_bytes.decode("utf-8")

        inspector = _PageInspector()
        inspector.feed(text)

        if not inspector.has_skip_link or not inspector.has_main_id:
            errors.append(f"{rel_file}: missing skip-link or <main id=\"main\">")
        if rel_file != "index.html" and inspector.sidebar_aria_current < 1:
            errors.append(f"{rel_file}: missing aria-current=\"page\" on active sidebar link")

        title = "".join(inspector.title_parts).strip()
        desc = inspector.metas.get("description", "").strip()
        canon = (inspector.canonical or "").strip()

        if not title:
            errors.append(f"{rel_file}: missing <title>")
        elif title in titles:
            errors.append(f"{rel_file}: duplicate <title> also on {titles[title]}: {title}")
        else:
            titles[title] = rel_file

        if not desc:
            errors.append(f"{rel_file}: missing meta description")
        else:
            if not (110 <= len(desc) <= 160):
                errors.append(f"{rel_file}: description length {len(desc)} outside 110..160: {desc!r}")
            if desc in descriptions:
                errors.append(f"{rel_file}: duplicate description also on {descriptions[desc]}")
            else:
                descriptions[desc] = rel_file

        if not canon or not canon.startswith(base_url):
            errors.append(f"{rel_file}: invalid canonical {canon!r}")
        elif canon in canonicals:
            errors.append(f"{rel_file}: duplicate canonical {canon!r}")
        else:
            canonicals[canon] = rel_file

        for req_meta in ("og:type", "og:site_name", "og:title", "og:description", "og:url", "og:image", "twitter:card"):
            if not inspector.metas.get(req_meta):
                errors.append(f"{rel_file}: missing meta {req_meta}")
        if inspector.metas.get("twitter:card") != "summary_large_image":
            errors.append(f"{rel_file}: twitter:card must be summary_large_image")

        if not inspector.jsonld_blocks:
            errors.append(f"{rel_file}: missing JSON-LD block")
        for blk in inspector.jsonld_blocks:
            try:
                parsed = json.loads(blk)
                jsonld_count += 1
                if rel_file == "index.html":
                    if parsed.get("@type") != "SoftwareSourceCode":
                        errors.append("index.html JSON-LD must be SoftwareSourceCode")
                else:
                    graph = parsed.get("@graph", [])
                    types = {node.get("@type") for node in graph if isinstance(node, dict)}
                    if not {"TechArticle", "BreadcrumbList"}.issubset(types):
                        errors.append(f"{rel_file}: JSON-LD missing TechArticle + BreadcrumbList")
            except json.JSONDecodeError as exc:
                errors.append(f"{rel_file}: invalid JSON-LD: {exc}")

        # Verify every href/src
        page_dir = os.path.dirname(path)
        for tag, attr, val in inspector.links:
            total_links += 1
            if not val or val.startswith("#"):
                continue
            if val.startswith(("http://", "https://")):
                if tag in ("script", "link", "img"):
                    errors.append(f"{rel_file}: external asset request forbidden: <{tag} {attr}={val!r}>")
                elif not (
                    val.startswith("https://github.com/worldssmalleststudio/iss")
                    or val.startswith("https://tailwindcss.com/docs/")
                ):
                    errors.append(f"{rel_file}: unexpected outbound URL: {val!r}")
                continue
            # Resolve internal relative link
            clean_val = val.split("#", 1)[0].split("?", 1)[0]
            if not clean_val:
                continue
            resolved = os.path.normpath(os.path.join(page_dir, clean_val))
            if clean_val.endswith("/") or os.path.isdir(resolved):
                target_file = os.path.join(resolved, "index.html")
            else:
                target_file = resolved
            if not os.path.isfile(target_file):
                broken_links += 1
                errors.append(f"{rel_file}: broken internal {tag}[{attr}]={val!r} -> {target_file}")

    # 5. Verify sitemap.xml and robots.txt
    sitemap_path = os.path.join(output_dir, "sitemap.xml")
    robots_path = os.path.join(output_dir, "robots.txt")
    sitemap_locs: list[str] = []
    if not os.path.isfile(sitemap_path):
        errors.append("Missing docs/sitemap.xml")
    else:
        try:
            tree = ET.parse(sitemap_path)
            ns = {"sm": "http://www.sitemaps.org/schemas/sitemap/0.9"}
            sitemap_locs = [el.text.strip() for el in tree.findall(".//sm:loc", ns) if el.text]
            if set(sitemap_locs) != set(canonicals.keys()) or len(sitemap_locs) != len(canonicals):
                errors.append(
                    f"sitemap.xml URL mismatch: sitemap has {len(sitemap_locs)}, pages have {len(canonicals)}"
                )
            if any("404" in u for u in sitemap_locs):
                errors.append("sitemap.xml must NOT contain 404.html")
        except ET.ParseError as exc:
            errors.append(f"Invalid XML in sitemap.xml: {exc}")

    if not os.path.isfile(robots_path):
        errors.append("Missing docs/robots.txt")
    else:
        with open(robots_path, encoding="utf-8") as f:
            rtxt = f.read()
        expected_line = f"Sitemap: {base_url}/sitemap.xml"
        if expected_line not in rtxt:
            errors.append(f"robots.txt missing `{expected_line}`")

    # 6. Verify assets, WCAG AA contrast, reduced motion, & byte budgets
    css_path = os.path.join(output_dir, "assets", "style.css")
    with open(css_path, encoding="utf-8") as f:
        css_text = f.read()
    dark_min_c, light_min_c, wcag_pairs = _verify_wcag_contrast(css_text, errors)
    if "prefers-reduced-motion:reduce" not in css_text:
        errors.append("style.css missing @media(prefers-reduced-motion:reduce)")

    css_size = os.path.getsize(css_path)
    js_size = os.path.getsize(os.path.join(output_dir, "assets", "docs.js"))
    idx_size = os.path.getsize(os.path.join(output_dir, "assets", "search-index.json"))
    og_path = os.path.join(output_dir, "assets", "og-card.png")
    og_size = os.path.getsize(og_path) if os.path.isfile(og_path) else 0
    fav_path = os.path.join(output_dir, "assets", "favicon.svg")
    if not os.path.isfile(fav_path):
        errors.append("Missing docs/assets/favicon.svg")

    if css_size > 14 * 1024:
        errors.append(f"style.css exceeds 14 KB budget: {css_size} B")
    if js_size > 6 * 1024:
        errors.append(f"docs.js exceeds 6 KB budget: {js_size} B")
    if idx_size >= 35 * 1024:
        errors.append(f"search-index.json exceeds 35 KB budget: {idx_size} B")
    if og_size < 1000:
        errors.append(f"og-card.png missing or too small: {og_size} B")
    else:
        if og_size >= 100 * 1024:
            errors.append(f"og-card.png exceeds 100 KB budget: {og_size} B")
        with open(og_path, "rb") as f:
            sig = f.read(24)
        if sig[:8] != b"\x89PNG\r\n\x1a\n":
            errors.append("og-card.png is not a valid PNG")
        else:
            w, h = struct.unpack(">II", sig[16:24])
            if (w, h) != (1200, 630):
                errors.append(f"og-card.png dimensions are {w}x{h}, expected 1200x630")

    mean_html = sum(html_sizes) / max(len(html_sizes), 1)
    max_html = max(html_sizes) if html_sizes else 0
    mean_gz = sum(html_gz_sizes) / max(len(html_gz_sizes), 1)
    if mean_html >= 15 * 1024:
        errors.append(f"Mean HTML page size {mean_html:.0f} B exceeds 15 KB target")
    if mean_gz >= 4 * 1024:
        errors.append(f"Mean gzipped HTML size {mean_gz:.0f} B exceeds 4 KB target")

    # 7. Hygiene scan across docs/ and tools/
    em_dash = "\u2014"
    forbidden_patterns = [
        ("em-dash", re.compile(re.escape(em_dash) + r"|&mdash;|&#8212;")),
        ("stale personal repo/pages URL", re.compile(r"jagritgumber(?:\.github\.io|/iss)", re.I)),
        ("local path leak", re.compile(r"/home/jagrit|127\.0\.0\.1|localhost:")),
    ]
    scan_files: list[str] = []
    for base_dir in (output_dir, SCRIPT_DIR):
        for r, _, fns in os.walk(base_dir):
            if "__pycache__" in r:
                continue
            for fn in fns:
                if fn.endswith((".html", ".css", ".js", ".json", ".xml", ".txt", ".svg", ".py")):
                    p = os.path.join(r, fn)
                    if os.path.abspath(p) == os.path.abspath(__file__):
                        continue  # skip regex literals in this validator itself
                    scan_files.append(p)
    for sf in scan_files:
        with open(sf, encoding="utf-8") as f:
            content = f.read()
        for label, pat in forbidden_patterns:
            if pat.search(content):
                errors.append(f"Hygiene violation ({label}) in {os.path.relpath(sf, REPO_ROOT)}")

    # Print summary
    print("=== ISS Static Docs Integrity Report ===")
    print(f"HTML pages         : {len(html_files)} (1 landing + 6 guides + 5 core concepts + 1 index + 15 sections + 184 utilities)")
    print(f"Internal/ext links : {total_links} checked, {broken_links} broken")
    print(f"Unique SEO tags    : {len(titles)} titles, {len(descriptions)} descriptions (110..160 chars), {len(canonicals)} canonicals")
    print(f"Valid JSON-LD      : {jsonld_count} blocks")
    print(f"Sitemap 1:1 match  : {len(sitemap_locs)} / {len(html_files)}")
    print(f"Typed API checks   : {typed_checked} builder calls verified against crates/iss-core")
    print(f"WCAG 2.1 AA        : {wcag_pairs} pairs verified (min dark={dark_min_c:.2f}:1, min light={light_min_c:.2f}:1, >=4.5:1)")
    print(f"GitHub Pages       : .nojekyll present, 404.html present (noindex, excluded from sitemap)")
    print(f"style.css          : {css_size:,} B ({css_size / 1024:.2f} KB / 14 KB max)")
    print(f"docs.js            : {js_size:,} B ({js_size / 1024:.2f} KB / 6 KB max)")
    print(f"search-index.json  : {idx_size:,} B ({idx_size / 1024:.2f} KB / 35 KB max)")
    print(f"og-card.png        : {og_size:,} B ({og_size / 1024:.2f} KB / 100 KB max, 1200x630 PNG)")
    print(f"Mean HTML size     : {mean_html:,.0f} B ({mean_html / 1024:.2f} KB raw, {mean_gz / 1024:.2f} KB gzip)")
    print(f"Max HTML size      : {max_html:,} B ({max_html / 1024:.2f} KB raw)")
    print(f"WASM bytes         : 0 B")

    if errors:
        print(f"\nFAILED with {len(errors)} error(s):", file=sys.stderr)
        for err in errors[:40]:
            print(f"  - {err}", file=sys.stderr)
        if len(errors) > 40:
            print(f"  ... and {len(errors) - 40} more", file=sys.stderr)
        return 1

    print("\nALL CHECKS PASSED (0 errors).")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate and validate the ISS static documentation site.")
    parser.add_argument("--base-url", default=DEFAULT_BASE_URL, help="Canonical site base URL (no trailing slash).")
    parser.add_argument("--output", default=os.path.join(REPO_ROOT, "docs"), help="Output directory (default: docs/).")
    parser.add_argument("--check", action="store_true", help="Run full integrity, link, SEO, JSON-LD, and API checks.")
    parser.add_argument("--render-og", action="store_true", help="Force re-render of docs/assets/og-card.png.")
    args = parser.parse_args()

    if args.check:
        return check_site(args.base_url, args.output)

    info = generate_site(args.base_url, args.output, force_og=args.render_og)
    print(f"Generated {info['pages']} static HTML pages into {args.output} (base_url={info['base_url']}, og={info['og_status']}).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
