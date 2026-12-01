"""HTML templates, SEO/JSON-LD builders, and lightweight syntax highlighter for ISS docs."""

from html import escape
import json
import re

REPO_URL = "https://github.com/JagritGumber/iss"
THEME_INIT_SCRIPT = (
    "<script>(function(){try{var t=localStorage.getItem('iss-theme');"
    "if(!t){t=window.matchMedia&&window.matchMedia('(prefers-color-scheme:light)').matches?'light':'dark';}"
    "document.documentElement.setAttribute('data-theme',t);}catch(_){}})();</script>"
)

_RUST_TOKEN_RE = re.compile(
    r"(?P<cm>//[^\n]*)"
    r"|(?P<rstr>r#\"[\s\S]*?\"#)"
    r"|(?P<str>\"(?:\\.|[^\"\\])*\")"
    r"|(?P<mac>\b(?:tw|theme|vec|format|println|assert_eq|assert)!)"
    r"|(?P<kw>\b(?:use|let|mut|const|fn|pub|struct|enum|impl|match|if|else|for|in|return|true|false|as|where|self|Self)\b)"
    r"|(?P<ty>\b(?:IssStyle|TwStyle|IssTheme|IssViewport|IssColor|IssContext|IssDirection|IssThemeMode|IssContrast|IssNodeState|StyleRef|Element|Arc|Option|Some|None|Ok|Err|Color|GridTrack|BgCoord|StepPosition|SimpleState|PseudoElement|MediaPref|ContainerBreakpoint|RadialExtent|GradientInterp|SvgScene|TwExt)\b)"
    r"|(?P<num>\b\d+(?:\.\d+)?\b)"
)

_TOML_TOKEN_RE = re.compile(
    r"(?P<cm>#[^\n]*)"
    r"|(?P<str>\"(?:\\.|[^\"\\])*\")"
    r"|(?P<kw>^\[[^\]]+\])"
    r"|(?P<ty>\b(?:true|false)\b)",
    re.M,
)

_CSS_TOKEN_RE = re.compile(
    r"(?P<cm>/\*[\s\S]*?\*/)"
    r"|(?P<kw>@[a-zA-Z-]+)"
    r"|(?P<mac>--[a-zA-Z0-9-]+)"
    r"|(?P<str>\"(?:\\.|[^\"\\])*\")"
)


def highlight_code(code: str, lang: str) -> str:
    """Zero-dependency build-time syntax highlighter producing compact spans."""
    text = code.strip("\n")
    pattern = {
        "rust": _RUST_TOKEN_RE,
        "toml": _TOML_TOKEN_RE,
        "css": _CSS_TOKEN_RE,
    }.get(lang.lower())
    if not pattern:
        return escape(text)

    out = []
    last = 0
    for m in pattern.finditer(text):
        if m.start() > last:
            out.append(escape(text[last:m.start()]))
        kind = m.lastgroup
        cls = "str" if kind == "rstr" else kind
        out.append(f'<span class="{cls}">{escape(m.group(0))}</span>')
        last = m.end()
    if last < len(text):
        out.append(escape(text[last:]))
    return "".join(out)


def code_block(code: str, lang: str = "rust", label: str = "") -> str:
    """Render a clean code frame with language label and copy button (zero macOS chrome)."""
    hdr_label = escape(label or lang)
    highlighted = highlight_code(code, lang)
    return (
        '<div class="code-block">'
        f'<div class="code-hdr"><span class="code-lang">{hdr_label}</span>'
        '<button type="button" class="copy-btn" aria-label="Copy code">Copy</button></div>'
        f"<pre><code>{highlighted}</code></pre>"
        "</div>"
    )


def rel_root(rel_path: str) -> str:
    """Compute relative path prefix from a page's directory back to docs root."""
    clean = rel_path.strip("/")
    if not clean:
        return "."
    depth = len(clean.split("/"))
    return "/".join([".."] * depth)


def rel_href(from_rel_path: str, to_rel_path: str) -> str:
    """Compute clean relative directory link from one docs page to another."""
    root = rel_root(from_rel_path)
    target = to_rel_path.strip("/")
    if not target:
        return f"{root}/"
    return f"{root}/{target}/"


def _json_ld_script(data: dict) -> str:
    raw = json.dumps(data, ensure_ascii=True, separators=(",", ":"))
    raw = raw.replace("</", "<\\/")
    return f'<script type="application/ld+json">{raw}</script>'


def build_json_ld_landing(base_url: str, description: str) -> str:
    data = {
        "@context": "https://schema.org",
        "@type": "SoftwareSourceCode",
        "name": "ISS (Iced Style Sheet)",
        "alternateName": "ISS",
        "description": description,
        "url": f"{base_url}/",
        "codeRepository": REPO_URL,
        "programmingLanguage": "Rust",
        "runtimePlatform": "Iced 0.13",
        "license": "https://opensource.org/licenses/MIT",
        "image": f"{base_url}/assets/og-card.png",
        "author": {
            "@type": "Person",
            "name": "Jagrit Gumber",
            "url": "https://github.com/JagritGumber",
        },
    }
    return _json_ld_script(data)


def build_json_ld_article(
    base_url: str,
    rel_path: str,
    title: str,
    description: str,
    breadcrumbs: list[tuple[str, str]],
) -> str:
    canonical = f"{base_url}/{rel_path.strip('/')}/" if rel_path.strip("/") else f"{base_url}/"
    crumb_items = []
    for idx, (name, path) in enumerate(breadcrumbs, start=1):
        item_url = f"{base_url}/{path.strip('/')}/" if path.strip("/") else f"{base_url}/"
        crumb_items.append(
            {
                "@type": "ListItem",
                "position": idx,
                "name": name,
                "item": item_url,
            }
        )
    data = {
        "@context": "https://schema.org",
        "@graph": [
            {
                "@type": "TechArticle",
                "headline": title,
                "description": description,
                "url": canonical,
                "image": f"{base_url}/assets/og-card.png",
                "inLanguage": "en",
                "author": {
                    "@type": "Person",
                    "name": "Jagrit Gumber",
                    "url": "https://github.com/JagritGumber",
                },
                "publisher": {
                    "@type": "Person",
                    "name": "Jagrit Gumber",
                },
                "isPartOf": {
                    "@type": "WebSite",
                    "name": "ISS Docs",
                    "url": f"{base_url}/",
                },
            },
            {
                "@type": "BreadcrumbList",
                "itemListElement": crumb_items,
            },
        ],
    }
    return _json_ld_script(data)


def render_head(
    *,
    base_url: str,
    rel_path: str,
    title: str,
    description: str,
    og_type: str,
    json_ld: str,
) -> str:
    root = rel_root(rel_path)
    clean = rel_path.strip("/")
    canonical = f"{base_url}/{clean}/" if clean else f"{base_url}/"
    og_image = f"{base_url}/assets/og-card.png"
    esc_title = escape(title)
    esc_desc = escape(description)
    esc_canon = escape(canonical)
    esc_img = escape(og_image)
    return (
        "<head>\n"
        '<meta charset="utf-8">\n'
        '<meta name="viewport" content="width=device-width,initial-scale=1">\n'
        f"<title>{esc_title}</title>\n"
        f'<meta name="description" content="{esc_desc}">\n'
        f'<link rel="canonical" href="{esc_canon}">\n'
        f'<meta property="og:type" content="{escape(og_type)}">\n'
        '<meta property="og:site_name" content="ISS Docs">\n'
        f'<meta property="og:title" content="{esc_title}">\n'
        f'<meta property="og:description" content="{esc_desc}">\n'
        f'<meta property="og:url" content="{esc_canon}">\n'
        f'<meta property="og:image" content="{esc_img}">\n'
        '<meta property="og:image:width" content="1200">\n'
        '<meta property="og:image:height" content="630">\n'
        '<meta name="twitter:card" content="summary_large_image">\n'
        f'<meta name="twitter:title" content="{esc_title}">\n'
        f'<meta name="twitter:description" content="{esc_desc}">\n'
        f'<meta name="twitter:image" content="{esc_img}">\n'
        f'<link rel="icon" type="image/svg+xml" href="{root}/assets/favicon.svg">\n'
        f"{THEME_INIT_SCRIPT}\n"
        f'<link rel="stylesheet" href="{root}/assets/style.css">\n'
        f"{json_ld}\n"
        "</head>"
    )


def render_topbar(rel_path: str, active_nav: str, show_menu_btn: bool = True) -> str:
    root = rel_root(rel_path)
    menu_html = (
        '<button type="button" id="menu-toggle" class="icon-btn menu-btn" '
        'aria-label="Toggle navigation" aria-expanded="false">Menu</button>'
        if show_menu_btn
        else ""
    )

    def nav_link(label: str, target: str, key: str) -> str:
        cls = ' class="active"' if active_nav == key else ""
        return f'<a href="{rel_href(rel_path, target)}"{cls}>{escape(label)}</a>'

    return (
        '<header class="topbar">'
        '<div class="topbar-left">'
        f"{menu_html}"
        f'<a class="brand" href="{rel_href(rel_path, "")}">'
        f'<img src="{root}/assets/favicon.svg" alt="ISS logo" width="28" height="28">'
        '<span>ISS</span><span class="brand-badge">v0.1</span>'
        "</a>"
        '<nav class="topnav" aria-label="Primary">'
        f'{nav_link("Guides", "guides/getting-started", "guides")}'
        f'{nav_link("Core Concepts", "core-concepts/styling-with-utilities", "concepts")}'
        f'{nav_link("Utilities", "utilities", "utilities")}'
        f'{nav_link("Parity", "guides/parity", "parity")}'
        "</nav>"
        "</div>"
        '<div class="topbar-right">'
        '<button type="button" id="search-open" class="search-trigger" aria-label="Search documentation">'
        '<span class="search-label">Search docs</span><kbd>Ctrl+K</kbd>'
        "</button>"
        '<button type="button" id="theme-toggle" class="icon-btn" aria-label="Toggle color theme">Light</button>'
        f'<a class="icon-btn" href="{REPO_URL}" rel="noopener noreferrer" target="_blank">GitHub</a>'
        "</div>"
        "</header>"
    )


def render_modal() -> str:
    return (
        '<div id="search-modal" class="modal-backdrop" hidden role="dialog" '
        'aria-modal="true" aria-label="Quick search">'
        '<div class="modal-box">'
        '<input id="modal-input" class="modal-input" type="search" '
        'placeholder="Jump to utility, concept, or guide (e.g. backdrop-blur, grid, @container)..." '
        'autocomplete="off" spellcheck="false">'
        '<ul id="modal-list" class="modal-list"></ul>'
        "</div></div>"
    )


def render_sidebar(
    *,
    rel_path: str,
    guides: list[dict],
    concepts: list[dict],
    sections: list[dict],
    utilities_by_section: dict[str, list[dict]],
    active_section: str = "",
) -> str:
    parts = [
        '<aside class="sidebar" aria-label="Documentation navigation">',
        '<input id="sidebar-filter" class="sidebar-filter" type="search" '
        'placeholder="Filter pages..." aria-label="Filter documentation pages" '
        'autocomplete="off" spellcheck="false">',
        '<div id="sb-results" class="sb-results" hidden></div>',
    ]

    # Guides
    parts.append('<div class="sb-group"><div class="sb-heading">Guides</div><ul class="sb-list">')
    for g in guides:
        p = f"guides/{g['slug']}"
        cls = ' class="active"' if rel_path.strip("/") == p else ""
        parts.append(f'<li><a href="{rel_href(rel_path, p)}"{cls}>{escape(g["nav_title"])}</a></li>')
    parts.append("</ul></div>")

    # Core Concepts
    parts.append('<div class="sb-group"><div class="sb-heading">Core Concepts</div><ul class="sb-list">')
    for c in concepts:
        p = f"core-concepts/{c['slug']}"
        cls = ' class="active"' if rel_path.strip("/") == p else ""
        parts.append(f'<li><a href="{rel_href(rel_path, p)}"{cls}>{escape(c["nav_title"])}</a></li>')
    parts.append("</ul></div>")

    # Utilities (master index + 15 sections; expand active section utilities)
    all_cls = ' class="active"' if rel_path.strip("/") == "utilities" else ""
    parts.append('<div class="sb-group"><div class="sb-heading">Utilities</div><ul class="sb-list">')
    parts.append(
        f'<li><a href="{rel_href(rel_path, "utilities")}"{all_cls}>'
        '<span>All Utilities</span><span class="sb-count">184</span></a></li>'
    )
    for sec in sections:
        sec_path = f"utilities/{sec['slug']}"
        sec_cls = ' class="active"' if rel_path.strip("/") == sec_path else ""
        items = utilities_by_section[sec["slug"]]
        parts.append(
            f'<li><a href="{rel_href(rel_path, sec_path)}"{sec_cls}>'
            f'<span>{escape(sec["title"])}</span><span class="sb-count">{len(items)}</span></a>'
        )
        if active_section == sec["slug"]:
            parts.append('<ul class="sb-sub">')
            for u in items:
                u_path = f"utilities/{u['slug']}"
                u_cls = ' class="active"' if rel_path.strip("/") == u_path else ""
                parts.append(
                    f'<li><a href="{rel_href(rel_path, u_path)}"{u_cls}>{escape(u["title"])}</a></li>'
                )
            parts.append("</ul>")
        parts.append("</li>")
    parts.append("</ul></div></aside>")
    return "\n".join(parts)


def render_breadcrumbs(rel_path: str, breadcrumbs: list[tuple[str, str]]) -> str:
    items = []
    for i, (label, target) in enumerate(breadcrumbs):
        if i > 0:
            items.append('<span aria-hidden="true">/</span>')
        if i < len(breadcrumbs) - 1:
            items.append(f'<a href="{rel_href(rel_path, target)}">{escape(label)}</a>')
        else:
            items.append(f'<span aria-current="page">{escape(label)}</span>')
    return f'<nav class="breadcrumb" aria-label="Breadcrumb">{"".join(items)}</nav>'


def render_pager(rel_path: str, prev_item: tuple[str, str] | None, next_item: tuple[str, str] | None) -> str:
    if not prev_item and not next_item:
        return ""
    left = (
        f'<a href="{rel_href(rel_path, prev_item[1])}">'
        '<span class="pager-label">Previous</span>'
        f'<span class="pager-title">&larr; {escape(prev_item[0])}</span></a>'
        if prev_item
        else "<div></div>"
    )
    right = (
        f'<a class="pager-next" href="{rel_href(rel_path, next_item[1])}">'
        '<span class="pager-label">Next</span>'
        f'<span class="pager-title">{escape(next_item[0])} &rarr;</span></a>'
        if next_item
        else "<div></div>"
    )
    return f'<nav class="pager" aria-label="Pagination">{left}{right}</nav>'


def render_footer(rel_path: str) -> str:
    return (
        '<footer class="footer"><div class="footer-inner">'
        '<div>ISS (Iced Style Sheet) &middot; MIT License &middot; Copyright (c) 2026 Jagrit Gumber</div>'
        '<div class="footer-links">'
        f'<a href="{rel_href(rel_path, "guides/getting-started")}">Getting Started</a>'
        f'<a href="{rel_href(rel_path, "utilities")}">184 Utilities</a>'
        f'<a href="{rel_href(rel_path, "guides/parity")}">Parity Report</a>'
        f'<a href="{rel_href(rel_path, "guides/benchmarks")}">Benchmarks</a>'
        f'<a href="{REPO_URL}" rel="noopener noreferrer" target="_blank">GitHub</a>'
        "</div></div></footer>"
    )


def render_docs_page(
    *,
    base_url: str,
    rel_path: str,
    title: str,
    description: str,
    active_nav: str,
    breadcrumbs: list[tuple[str, str]],
    body_html: str,
    guides: list[dict],
    concepts: list[dict],
    sections: list[dict],
    utilities_by_section: dict[str, list[dict]],
    active_section: str = "",
    prev_item: tuple[str, str] | None = None,
    next_item: tuple[str, str] | None = None,
) -> str:
    root = rel_root(rel_path)
    json_ld = build_json_ld_article(base_url, rel_path, title, description, breadcrumbs)
    head = render_head(
        base_url=base_url,
        rel_path=rel_path,
        title=title,
        description=description,
        og_type="article",
        json_ld=json_ld,
    )
    topbar = render_topbar(rel_path, active_nav, show_menu_btn=True)
    sidebar = render_sidebar(
        rel_path=rel_path,
        guides=guides,
        concepts=concepts,
        sections=sections,
        utilities_by_section=utilities_by_section,
        active_section=active_section,
    )
    crumb_html = render_breadcrumbs(rel_path, breadcrumbs)
    pager_html = render_pager(rel_path, prev_item, next_item)
    footer = render_footer(rel_path)
    modal = render_modal()
    return (
        "<!doctype html>\n"
        '<html lang="en" data-theme="dark">\n'
        f"{head}\n"
        f'<body data-root="{root}">\n'
        '<a class="skip-link" href="#main">Skip to content</a>\n'
        f"{topbar}\n"
        '<div class="shell">\n'
        f"{sidebar}\n"
        '<main id="main" class="content">\n'
        f"{crumb_html}\n"
        f"{body_html}\n"
        f"{pager_html}\n"
        f"{footer}\n"
        "</main>\n"
        "</div>\n"
        f"{modal}\n"
        f'<script src="{root}/assets/docs.js" defer></script>\n'
        "</body>\n"
        "</html>\n"
    )


def render_landing_page(
    *,
    base_url: str,
    title: str,
    description: str,
    concepts: list[dict],
    sections: list[dict],
    utilities_by_section: dict[str, list[dict]],
) -> str:
    rel_path = ""
    root = "."
    json_ld = build_json_ld_landing(base_url, description)
    head = render_head(
        base_url=base_url,
        rel_path=rel_path,
        title=title,
        description=description,
        og_type="website",
        json_ld=json_ld,
    )
    topbar = render_topbar(rel_path, "", show_menu_btn=False)

    install_code = code_block(
        '[dependencies]\niced = "0.13"\niss = "0.1.0"',
        lang="toml",
        label="Cargo.toml",
    )
    tw_code = code_block(
        'use iced::widget::{button, container, text};\n'
        'use iss::{row_tw, tw, TwExt};\n\n'
        'let card = container(row_tw(\n'
        '    [\n'
        '        text("Vault").tw(tw!("text-base font-bold text-white")),\n'
        '        button(text("Unlock").tw(tw!("text-sm font-semibold text-zinc-950")))\n'
        '            .on_press(Message::Unlock)\n'
        '            .tw(tw!("px-4 py-2 bg-amber-400 hover:bg-amber-300 rounded-lg")),\n'
        '    ],\n'
        '    tw!("w-full items-center justify-between gap-3"),\n'
        '))\n'
        '.tw(tw!("w-full p-5 bg-zinc-900 border border-zinc-800 rounded-2xl shadow-lg"));',
        lang="rust",
        label="Native Iced .tw(tw!(...))",
    )
    typed_code = code_block(
        'use iced::widget::text;\n'
        'use iss::typed::*;\n\n'
        'let badge = text("Typed surface").tw(\n'
        '    IssStyle::new()\n'
        '        .px(3)\n'
        '        .py(1.5)\n'
        '        .bg(palette::ZINC_900)\n'
        '        .border()\n'
        '        .border_color(palette::ZINC_800)\n'
        '        .rounded_xl()\n'
        '        .hover(|s| s.bg(palette::ZINC_800)),\n'
        ');',
        lang="rust",
        label="Typed Builders (iss::typed::*)",
    )

    concept_cards = "".join(
        f'<a class="card" href="core-concepts/{c["slug"]}/">'
        f'<span class="card-title">{escape(c["nav_title"])}</span>'
        f'<p class="card-desc">{escape(c["card_desc"])}</p>'
        '<span class="card-meta">Read concept &rarr;</span></a>'
        for c in concepts
    )

    sec_chips = "".join(
        f'<a class="chip" href="utilities/{s["slug"]}/">'
        f'{escape(s["title"])} ({len(utilities_by_section[s["slug"]])})</a>'
        for s in sections
    )

    main_html = f"""\
<main id="main" class="landing-main">
  <section class="hero">
    <div>
      <span class="page-eyebrow">Iced 0.13 &middot; Zero unsafe &middot; MIT License</span>
      <h1>Tailwind CSS v4 for Rust Iced</h1>
      <p class="lead">ISS brings all 184 Tailwind CSS v4 utility classes and typed Rust builders over one shared style IR. The <code>tw!()</code> macro validates class strings at compile time, catching typos before your binary builds.</p>
      <div class="cta-row">
        <a class="btn btn-primary" href="guides/getting-started/">Get Started</a>
        <a class="btn" href="utilities/">Browse 184 Utilities</a>
        <a class="btn" href="guides/parity/">63/63 Parity Report</a>
        <a class="btn" href="{REPO_URL}" rel="noopener noreferrer" target="_blank">View on GitHub</a>
      </div>
    </div>
    <img class="hero-logo" src="assets/favicon.svg" alt="ISS Offset Planes logo" width="112" height="112">
  </section>

  <section>
    <h2>Install</h2>
    {install_code}
  </section>

  <section>
    <h2>Two APIs, One Compiled Style IR</h2>
    <p class="lead">Write compile-time checked <code>tw!()</code> utility strings directly on native Iced widgets, or use <code>iss::typed::*</code> for rust-analyzer autocomplete. Both lower into the same <code>IssStyle</code> representation.</p>
    <div class="two-col">
      <div>{tw_code}</div>
      <div>{typed_code}</div>
    </div>
  </section>

  <section>
    <h2>Tailwind CSS v4 Core Concepts</h2>
    <div class="card-grid">{concept_cards}</div>
  </section>

  <section>
    <h2>All 184 Utility References</h2>
    <p class="lead">Every Tailwind CSS v4 reference page across all 15 sections, documented with ISS <code>tw!()</code> syntax and verified <code>iss::typed</code> builder equivalents.</p>
    <div class="chip-list">{sec_chips}</div>
  </section>

  <section>
    <h2>Benchmarks &amp; Chromium Parity</h2>
    <p class="lead">Measured from <code>cargo test --release -p iss --test perf_bench</code> and the headless Chromium vs <code>iced_tiny_skia</code> suite. See <a href="guides/benchmarks/">Benchmarks</a> and <a href="guides/parity/">Parity Report</a> for full tables.</p>
    <div class="table-wrap">
      <table>
        <thead><tr><th>Metric</th><th class="num-col">Measured Value</th></tr></thead>
        <tbody>
          <tr><td><code>size_of::&lt;TwStyle&gt;()</code> / <code>HotStyle</code> / <code>IssStyle</code></td><td class="num-col">8 B / 128 B / 184 B</td></tr>
          <tr><td><code>1000x</code> static <code>resolve()</code></td><td class="num-col">25.89 us</td></tr>
          <tr><td><code>1000x</code> responsive + dark <code>resolve()</code></td><td class="num-col">94.44 us</td></tr>
          <tr><td><code>1000x</code> live <code>@theme</code> variable <code>resolve()</code></td><td class="num-col">199.47 us</td></tr>
          <tr><td><code>1000-node</code> native <code>.tw()</code> <code>button</code> + <code>text</code> + <code>container</code></td><td class="num-col">683.94 us</td></tr>
          <tr><td>Tailwind CSS v4 utility reference coverage</td><td class="num-col">184 / 184 pages</td></tr>
          <tr><td>Headless Chromium vs Iced 1:1 pixel parity</td><td class="num-col">63 / 63 runs (98.92% mean)</td></tr>
        </tbody>
      </table>
    </div>
  </section>
</main>"""

    return (
        "<!doctype html>\n"
        '<html lang="en" data-theme="dark">\n'
        f"{head}\n"
        f'<body data-root="{root}">\n'
        '<a class="skip-link" href="#main">Skip to content</a>\n'
        f"{topbar}\n"
        f"{main_html}\n"
        f"{render_footer(rel_path)}\n"
        f"{render_modal()}\n"
        '<script src="assets/docs.js" defer></script>\n'
        "</body>\n"
        "</html>\n"
    )
