#!/usr/bin/env python3
"""Unified ISS documentation build and verification pipeline.

Builds:
  1. Real `iced_tiny_skia` HiDPI WebP previews via `crates/iss-parity` (`render_docs_previews`)
  2. Starlight MDX content, sidebar config, and OG card via `tools/sync_starlight_content.py`
  3. Static GitHub Pages site into `docs/` via `bun run build` in `website/`

Usage:
    python3 tools/gen_docs.py            # full rebuild (previews + MDX + Starlight build)
    python3 tools/gen_docs.py --no-render # skip Rust preview re-render, rebuild Starlight site
    python3 tools/gen_docs.py --check    # verify tw!() snippets, zero em-dashes, links & assets
"""

from __future__ import annotations

import argparse
from html.parser import HTMLParser
import os
import subprocess
import sys
from urllib.parse import unquote

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.dirname(SCRIPT_DIR)
WEBSITE_DIR = os.path.join(REPO_ROOT, "website")
DOCS_DIR = os.path.join(REPO_ROOT, "docs")


def run_step(cmd: list[str], cwd: str = REPO_ROOT, env: dict[str, str] | None = None) -> None:
    print(f"$ {' '.join(cmd)}")
    subprocess.run(cmd, cwd=cwd, env=env, check=True)


def cargo_env() -> dict[str, str]:
    env = os.environ.copy()
    env["CARGO_BUILD_JOBS"] = "1"
    return env


def verify_docs() -> None:
    # 1. Verify 100% of tw!() snippets via real iss_core::parse_classes
    run_step(
        [
            "nice",
            "-n",
            "19",
            "ionice",
            "-c",
            "3",
            "cargo",
            "run",
            "-p",
            "iss-parity",
            "--bin",
            "render_docs_previews",
            "--",
            "--verify-snippets",
            "website/src/content/docs",
        ],
        env=cargo_env(),
    )

    # 2. Verify required static files
    required = [
        os.path.join(DOCS_DIR, ".nojekyll"),
        os.path.join(DOCS_DIR, "_headers"),
        os.path.join(DOCS_DIR, "robots.txt"),
        os.path.join(DOCS_DIR, "404.html"),
        os.path.join(DOCS_DIR, "favicon.svg"),
        os.path.join(DOCS_DIR, "favicon.ico"),
        os.path.join(DOCS_DIR, "sitemap-index.xml"),
        os.path.join(DOCS_DIR, "pagefind"),
        os.path.join(DOCS_DIR, "assets", "og-card.png"),
        os.path.join(DOCS_DIR, "wasm", "iss_web_preview.js"),
        os.path.join(DOCS_DIR, "wasm", "iss_web_preview_bg.wasm"),
    ]
    for path in required:
        if not os.path.exists(path):
            raise SystemExit(f"FAIL: missing required build output {path}")

    og_kb = os.path.getsize(os.path.join(DOCS_DIR, "assets", "og-card.png")) / 1024.0
    if og_kb > 80.0:
        raise SystemExit(f"FAIL: og-card.png exceeds 80 KB ({og_kb:.1f} KB)")

    class LinkCollector(HTMLParser):
        def __init__(self) -> None:
            super().__init__()
            self.refs: list[tuple[str, str]] = []

        def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
            for k, v in attrs:
                if k in ("href", "src", "data-frame-src") and v:
                    self.refs.append((tag, v))

    html_files: list[str] = []
    for root, _, files in os.walk(DOCS_DIR):
        for fname in files:
            if fname.endswith(".html"):
                html_files.append(os.path.join(root, fname))

    errors: list[str] = []
    retired_markers = (
        "/guides/parity",
        "/guides/benchmarks",
        "/guides/rendering-and-features",
        "Parity Report",
        "63/63",
        "184/184",
        "const memory budget",
        "zero-unsafe style IR",
        "OptF32",
        "ColdLayout",
        "iced_tiny_skia",
        "Static ISS render",
    )
    for retired_dir in ("guides/parity", "guides/benchmarks", "guides/rendering-and-features"):
        if os.path.exists(os.path.join(DOCS_DIR, retired_dir)):
            errors.append(f"retired directory still present: docs/{retired_dir}")

    for meta_file in ("robots.txt", "sitemap-index.xml", "sitemap-0.xml"):
        mp = os.path.join(DOCS_DIR, meta_file)
        if os.path.exists(mp):
            mtxt = open(mp, encoding="utf-8").read()
            if "worldssmalleststudio.github.io" in mtxt:
                errors.append(f"stale github.io URL in docs/{meta_file}")
            if "https://iss.worldssmalleststudio.com" not in mtxt:
                errors.append(f"missing iss.worldssmalleststudio.com domain in docs/{meta_file}")

    for hf in sorted(html_files):
        txt = open(hf, encoding="utf-8").read()
        if "\u2014" in txt or "&mdash;" in txt:
            errors.append(f"em-dash in {hf}")
        if "JagritGumber/iss" in txt:
            errors.append(f"stale JagritGumber/iss URL in {hf}")
        if "worldssmalleststudio.github.io" in txt:
            errors.append(f"stale worldssmalleststudio.github.io URL in {hf}")
        if "starlight-theme-select" in txt:
            errors.append(f"theme switcher still present in {hf}")
        for marker in retired_markers:
            if marker in txt:
                errors.append(f"retired/internal marker {marker!r} in {hf}")
        low = txt.lower()
        if any(m in low for m in ("#ff5f56", "#ffbd2e", "#27c93f", "traffic-light")):
            errors.append(f"macOS chrome marker in {hf}")

        collector = LinkCollector()
        collector.feed(txt)
        for _tag, val in collector.refs:
            if val.startswith(("http://", "https://", "mailto:", "#", "data:", "javascript:")):
                continue
            clean = val.split("#", 1)[0].split("?", 1)[0]
            if not clean:
                continue
            if clean == "/iss" or clean.startswith("/iss/"):
                errors.append(f"stale /iss subpath link {val} in {hf}")
            elif clean.startswith("/"):
                rel = unquote(clean.lstrip("/"))
                cand = os.path.join(DOCS_DIR, rel) if rel else os.path.join(DOCS_DIR, "index.html")
                if os.path.isdir(cand):
                    cand = os.path.join(cand, "index.html")
                if not os.path.exists(cand):
                    errors.append(f"broken link {val} in {hf}")
            else:
                errors.append(f"relative link {val} in {hf}")

    # 3. Verify outermost 2px border of every non-hero preview WebP blends seamlessly into #111113
    renders_dir = os.path.join(DOCS_DIR, "renders")
    if not os.path.isdir(renders_dir):
        raise SystemExit(f"FAIL: missing renders directory {renders_dir}")

    from PIL import Image

    stage_rgb = (0x11, 0x11, 0x13)
    max_allowed_delta = 2
    audited_webps = 0
    worst_delta = 0
    for fname in sorted(os.listdir(renders_dir)):
        if not fname.endswith(".webp") or fname.startswith(("hero-", "landing-")):
            continue
        audited_webps += 1
        img = Image.open(os.path.join(renders_dir, fname)).convert("RGB")
        w, h = img.size
        px = img.load()
        file_max = 0
        bad_edges: set[str] = set()
        for y in (0, 1, h - 2, h - 1):
            edge = "top" if y < 2 else "bottom"
            for x in range(w):
                r, g, b = px[x, y]
                d = max(abs(r - stage_rgb[0]), abs(g - stage_rgb[1]), abs(b - stage_rgb[2]))
                if d > file_max:
                    file_max = d
                if d > max_allowed_delta:
                    bad_edges.add(edge)
        for x in (0, 1, w - 2, w - 1):
            edge = "left" if x < 2 else "right"
            for y in range(2, h - 2):
                r, g, b = px[x, y]
                d = max(abs(r - stage_rgb[0]), abs(g - stage_rgb[1]), abs(b - stage_rgb[2]))
                if d > file_max:
                    file_max = d
                if d > max_allowed_delta:
                    bad_edges.add(edge)
        if file_max > worst_delta:
            worst_delta = file_max
        if bad_edges:
            errors.append(
                f"preview seam/edge clip in docs/renders/{fname}: "
                f"max_rgb_delta={file_max} > {max_allowed_delta} on {sorted(bad_edges)}"
            )

    if errors:
        for err in errors[:20]:
            print(f"FAIL: {err}", file=sys.stderr)
        raise SystemExit(f"Verification failed with {len(errors)} error(s).")

    print(
        f"PASS: audited {len(html_files)} built HTML pages, {audited_webps} non-hero WebPs "
        f"(2px border max delta={worst_delta} <= {max_allowed_delta} vs #111113), "
        f"OG card ({og_kb:.1f} KB), 0 em-dashes, 0 stale URLs, 0 macOS chrome, 0 broken links."
    )


def main() -> None:
    parser = argparse.ArgumentParser(description="Build and verify ISS Starlight docs.")
    parser.add_argument("--check", action="store_true", help="Verify built docs and snippets.")
    parser.add_argument(
        "--no-render",
        action="store_true",
        help="Skip regenerating Rust iced_tiny_skia WebP renders.",
    )
    args = parser.parse_args()

    if args.check:
        verify_docs()
        return

    if not args.no_render:
        run_step(
            [
                "nice",
                "-n",
                "19",
                "ionice",
                "-c",
                "3",
                "cargo",
                "run",
                "-p",
                "iss-parity",
                "--bin",
                "render_docs_previews",
            ],
            env=cargo_env(),
        )
    run_step([sys.executable, os.path.join(SCRIPT_DIR, "sync_starlight_content.py")])
    run_step(["bun", "run", "build"], cwd=WEBSITE_DIR)
    verify_docs()


if __name__ == "__main__":
    main()
