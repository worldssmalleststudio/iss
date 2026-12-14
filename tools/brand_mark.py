#!/usr/bin/env python3
"""The ISS mark: one source of truth for the logo geometry.

The emblem is two slanted sheets layered on an ink tile, the front sheet over a
sky sheet with the overlap tinted like glass. The wordmark is a custom heavy
geometric "iss": the i carries a slanted flag and a sky sheet for its dot, and
each s has terminals cut on the same slant.

Every shape is lines plus circular arcs, so the same data becomes SVG paths
(for the site, Starlight logos and favicon.svg) and PIL polygons (favicon.ico
and the OG card). `write_brand_assets()` regenerates all of them.
"""

from __future__ import annotations

import json
import math
import os

import sticker_mark

SLANT = 0.375  # dx per unit of height for every slanted cut

# ---------- wordmark (units; dot top at y=0, baseline at y=47) ----------

XH = 34.0  # x-height
TOP = 13.0  # y where the x-height starts


def _s_glyph(ox: float, oy: float) -> list[tuple]:
    """Heavy geometric s. Verticals 10, bars 8, slanted terminals."""
    p = lambda x, y: (ox + x, oy + y)  # noqa: E731
    return [
        ("M", *p(28, 0)),
        ("L", *p(12, 0)),
        ("A", 12, 0, *p(0, 12)),
        ("L", *p(0, 13)),
        ("A", 8, 0, *p(8, 21)),
        ("L", *p(14.5, 21)),
        ("A", 2.5, 1, *p(17, 23.5)),
        ("A", 2.5, 1, *p(14.5, 26)),
        ("L", *p(2, 26)),
        ("L", *p(-1, 34)),
        ("L", *p(15, 34)),
        ("A", 12, 0, *p(27, 22)),
        ("L", *p(27, 21)),
        ("A", 8, 0, *p(19, 13)),
        ("L", *p(12.5, 13)),
        ("A", 2.5, 1, *p(10, 10.5)),
        ("A", 2.5, 1, *p(12.5, 8)),
        ("L", *p(25, 8)),
        ("Z",),
    ]


def _parallelogram(x_bottom_left: float, y_bottom: float, width: float, height: float) -> list[tuple]:
    dx = height * SLANT
    return [
        ("M", x_bottom_left, y_bottom),
        ("L", x_bottom_left + width, y_bottom),
        ("L", x_bottom_left + width + dx, y_bottom - height),
        ("L", x_bottom_left + dx, y_bottom - height),
        ("Z",),
    ]


WORDMARK_W = 75.0
WORDMARK_H = 47.0

WORDMARK = {
    "i_stem": [("M", 3, TOP), ("L", 10, TOP), ("L", 10, TOP + XH), ("L", 0, TOP + XH), ("L", 0, TOP + 8), ("Z",)],
    "i_dot": _parallelogram(0, TOP - 4, 10, 9),
    "s1": _s_glyph(16, TOP),
    "s2": _s_glyph(47, TOP),
}

# ---------- emblem (32 x 32 tile) ----------

EMBLEM_SIZE = 32.0
EMBLEM_RADIUS = 8.0
EMBLEM = {
    "back": _parallelogram(10.9, 17.5, 13.0, 9.5),  # sky sheet, up and to the right
    "front": _parallelogram(4.5, 24.0, 13.0, 9.5),  # white sheet, down and to the left, over the sky one
}

COLORS = {
    "light": {"ink": "#09090B", "dot": "#0284C7", "tile": "#09090B", "tile_edge": None},
    "dark": {"ink": "#FAFAFA", "dot": "#38BDF8", "tile": "#18181B", "tile_edge": "#3F3F46"},
    "sheet_back": "#38BDF8",
    "sheet_front": "#FFFFFF",
    "sheet_overlap": "#BAE6FD",
}


# ---------- geometry helpers ----------


def _fmt(v: float) -> str:
    s = f"{v:.3f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def to_svg_d(ops: list[tuple]) -> str:
    out = []
    for op in ops:
        k = op[0]
        if k in ("M", "L"):
            out.append(f"{k}{_fmt(op[1])} {_fmt(op[2])}")
        elif k == "A":
            r, sweep, x, y = op[1:]
            out.append(f"A{_fmt(r)} {_fmt(r)} 0 0 {sweep} {_fmt(x)} {_fmt(y)}")
        elif k == "Z":
            out.append("Z")
    return "".join(out)


def _arc_points(x0, y0, x1, y1, r, sweep, steps=16):
    # Centre of a circular arc (small arc) from SVG endpoint parameters.
    mx, my = (x0 + x1) / 2, (y0 + y1) / 2
    dx, dy = (x1 - x0) / 2, (y1 - y0) / 2
    d2 = dx * dx + dy * dy
    h = math.sqrt(max(r * r - d2, 0.0))
    d = math.sqrt(d2) or 1e-9
    # SVG arc centre (F.6.5) with large-arc = 0: the sign is + when sweep = 1.
    ux, uy = -dy / d, dx / d
    sign = 1 if sweep else -1
    cx, cy = mx + sign * h * ux, my + sign * h * uy
    a0 = math.atan2(y0 - cy, x0 - cx)
    a1 = math.atan2(y1 - cy, x1 - cx)
    da = a1 - a0
    if sweep and da < 0:
        da += 2 * math.pi
    if not sweep and da > 0:
        da -= 2 * math.pi
    return [(cx + r * math.cos(a0 + da * i / steps), cy + r * math.sin(a0 + da * i / steps)) for i in range(1, steps + 1)]


def to_points(ops: list[tuple], scale: float = 1.0, ox: float = 0.0, oy: float = 0.0) -> list[tuple[float, float]]:
    pts: list[tuple[float, float]] = []
    cur = (0.0, 0.0)
    for op in ops:
        k = op[0]
        if k in ("M", "L"):
            cur = (op[1], op[2])
            pts.append(cur)
        elif k == "A":
            r, sweep, x, y = op[1:]
            pts.extend(_arc_points(cur[0], cur[1], x, y, r, sweep))
            cur = (x, y)
    return [(ox + x * scale, oy + y * scale) for x, y in pts]


def _overlap_polygon() -> list[tuple[float, float]]:
    """Intersection of the two emblem sheets (both convex), via Sutherland-Hodgman."""
    subject = to_points(EMBLEM["front"])
    clip = to_points(EMBLEM["back"])

    def inside(p, a, b):
        return (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) <= 0

    def inter(p1, p2, a, b):
        x1, y1 = p1
        x2, y2 = p2
        x3, y3 = a
        x4, y4 = b
        den = (x1 - x2) * (y3 - y4) - (y1 - y2) * (x3 - x4)
        t = ((x1 - x3) * (y3 - y4) - (y1 - y3) * (x3 - x4)) / den
        return (x1 + t * (x2 - x1), y1 + t * (y2 - y1))

    out = subject
    # Orientation of clip polygon decides which side is "inside".
    area = sum(clip[i][0] * clip[(i + 1) % len(clip)][1] - clip[(i + 1) % len(clip)][0] * clip[i][1] for i in range(len(clip)))
    if area > 0:
        clip = clip[::-1]
    for i in range(len(clip)):
        a, b = clip[i], clip[(i + 1) % len(clip)]
        inp, out = out, []
        if not inp:
            break
        s = inp[-1]
        for e in inp:
            if inside(e, a, b):
                if not inside(s, a, b):
                    out.append(inter(s, e, a, b))
                out.append(e)
            elif inside(s, a, b):
                out.append(inter(s, e, a, b))
            s = e
    return out


def overlap_d() -> str:
    pts = _overlap_polygon()
    return "M" + "L".join(f"{_fmt(x)} {_fmt(y)}" for x, y in pts) + "Z"


# ---------- SVG output ----------


def paths() -> dict:
    return {
        "wordmark": {
            "viewBox": f"0 0 {_fmt(WORDMARK_W)} {_fmt(WORDMARK_H)}",
            "ink": to_svg_d(WORDMARK["i_stem"]) + to_svg_d(WORDMARK["s1"]) + to_svg_d(WORDMARK["s2"]),
            "dot": to_svg_d(WORDMARK["i_dot"]),
        },
        "emblem": {
            "viewBox": f"0 0 {_fmt(EMBLEM_SIZE)} {_fmt(EMBLEM_SIZE)}",
            "radius": EMBLEM_RADIUS,
            "back": to_svg_d(EMBLEM["back"]),
            "front": to_svg_d(EMBLEM["front"]),
            "overlap": overlap_d(),
        },
    }


def emblem_svg_body(mode: str, x: float = 0, y: float = 0, size: float = EMBLEM_SIZE) -> str:
    p = paths()["emblem"]
    c = COLORS[mode]
    k = size / EMBLEM_SIZE
    edge = (
        f' stroke="{c["tile_edge"]}" stroke-width="{_fmt(1 / k)}"' if c["tile_edge"] else ""
    )
    inset = 0.5 / k if c["tile_edge"] else 0
    return (
        f'<g transform="translate({_fmt(x)} {_fmt(y)}) scale({_fmt(k)})">'
        f'<rect x="{_fmt(inset)}" y="{_fmt(inset)}" width="{_fmt(EMBLEM_SIZE - 2 * inset)}" height="{_fmt(EMBLEM_SIZE - 2 * inset)}" rx="{_fmt(EMBLEM_RADIUS)}" fill="{c["tile"]}"{edge}/>'
        f'<path d="{p["back"]}" fill="{COLORS["sheet_back"]}"/>'
        f'<path d="{p["front"]}" fill="{COLORS["sheet_front"]}"/>'
        f'<path d="{p["overlap"]}" fill="{COLORS["sheet_overlap"]}"/>'
        "</g>"
    )


def lockup_svg(mode: str) -> str:
    """Emblem plus wordmark, used as the Starlight header logo."""
    p = paths()["wordmark"]
    c = COLORS[mode]
    h = 32.0
    wk = 24.0 / WORDMARK_H  # wordmark 24 units tall beside a 32 unit emblem
    wx = h + 10
    wy = (h - WORDMARK_H * wk) / 2 + 1
    w = wx + WORDMARK_W * wk
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {_fmt(w)} {_fmt(h)}" width="{_fmt(w)}" height="{_fmt(h)}">'
        + emblem_svg_body(mode)
        + f'<g transform="translate({_fmt(wx)} {_fmt(wy)}) scale({_fmt(wk)})">'
        f'<path d="{p["ink"]}" fill="{c["ink"]}"/><path d="{p["dot"]}" fill="{c["dot"]}"/></g>'
        "</svg>\n"
    )


def favicon_svg() -> str:
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">'
        + emblem_svg_body("light")
        + "</svg>\n"
    )


# ---------- PIL drawing ----------


def _hex(c: str, a: int = 255) -> tuple[int, int, int, int]:
    c = c.lstrip("#")
    return (int(c[0:2], 16), int(c[2:4], 16), int(c[4:6], 16), a)


def draw_emblem(draw, x: float, y: float, size: float, mode: str = "light") -> None:
    k = size / EMBLEM_SIZE
    c = COLORS[mode]
    draw.rounded_rectangle([x, y, x + size - 1, y + size - 1], radius=EMBLEM_RADIUS * k, fill=_hex(c["tile"]))
    draw.polygon(to_points(EMBLEM["back"], k, x, y), fill=_hex(COLORS["sheet_back"]))
    draw.polygon(to_points(EMBLEM["front"], k, x, y), fill=_hex(COLORS["sheet_front"]))
    draw.polygon([(x + px * k, y + py * k) for px, py in _overlap_polygon()], fill=_hex(COLORS["sheet_overlap"]))


def draw_wordmark(draw, x: float, y: float, height: float, mode: str = "light") -> float:
    """Draws the wordmark with its top at y; returns the drawn width."""
    k = height / WORDMARK_H
    c = COLORS[mode]
    for key in ("i_stem", "s1", "s2"):
        draw.polygon(to_points(WORDMARK[key], k, x, y), fill=_hex(c["ink"]))
    draw.polygon(to_points(WORDMARK["i_dot"], k, x, y), fill=_hex(c["dot"]))
    return WORDMARK_W * k


def write_brand_assets(website_dir: str) -> None:
    """Writes favicon.svg, the light and dark header logos and the data the site reads.

    The sticker (tools/sticker_mark.py) is the default identity: favicon, header
    logo, hero and OG card. The geometric lockup above stays as the ?plain=true mark.
    """
    os.makedirs(os.path.join(website_dir, "src", "assets"), exist_ok=True)
    os.makedirs(os.path.join(website_dir, "src", "data"), exist_ok=True)
    with open(os.path.join(website_dir, "public", "favicon.svg"), "w", encoding="utf-8") as f:
        f.write(sticker_mark.favicon_svg())
    for mode in ("light", "dark"):
        with open(os.path.join(website_dir, "src", "assets", f"iss-logo-{mode}.svg"), "w", encoding="utf-8") as f:
            f.write(sticker_mark.sticker_svg(shadow=sticker_mark.SHADOW[mode]))
    with open(os.path.join(website_dir, "src", "data", "brand.json"), "w", encoding="utf-8") as f:
        json.dump(
            {
                "paths": paths(),
                "colors": COLORS,
                "sticker": sticker_mark.svg_parts(),
                "badge": sticker_mark.badge_parts(),
            },
            f,
            indent=2,
        )
        f.write("\n")


if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__))
    write_brand_assets(os.path.join(os.path.dirname(here), "website"))
    print("Wrote brand assets.")
