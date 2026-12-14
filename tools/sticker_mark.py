#!/usr/bin/env python3
"""The ISS sticker logo: the default identity since v5.

A chunky "iss" drawn as round-capped strokes: the i in sky, the first s in
peach, the second in butter, each with a uniform ink outline and a gloss
stroke. A cat head is the i's dot. Everything sits on a white die-cut sticker
with a thin ink rim and a hard ink offset shadow, plus three small sparkles.

Every shape is defined once here. `sticker_svg()` turns it into SVG (site,
Starlight logo) and `render_sticker()` into a PIL image (favicon.ico, OG card),
so the two never drift apart.
"""

from __future__ import annotations

import math

# ---------- palette (shared with the site CSS) ----------

INK = "#1E2028"
CREAM = "#FFFDF9"
SKY = "#7CC4FA"
PEACH = "#F5A3AE"
BUTTER = "#F7D37A"
FACE = "#FFF6EE"
# The hard offset shadow: ink on porcelain, a deeper ink on the slate dark ground.
SHADOW = {"light": INK, "dark": "#0B0C11"}

# ---------- stroke system (units) ----------

W = 16.5  # letter stroke
K = 3.0  # ink outline beyond each side of a letter
B = 7.0  # white die-cut beyond the ink
RIM = 1.6  # ink rim around the die-cut
DROP = 4.0  # hard shadow offset, straight down

INK_W = W + 2 * K
DIE_W = INK_W + 2 * B
RIM_W = DIE_W + 2 * RIM
CAT_INK = K  # cat outline matches the letters
CAT_DIE = CAT_INK + 2 * B  # die-cut stroke around the cat path
CAT_RIM = CAT_DIE + 2 * RIM

# ---------- letter geometry ----------

I_X, I_TOP, I_BOT = 46.0, 67.0, 121.0
RX, RY = 19.0, 14.0
CY1, CY2 = 80.0, 108.0  # upper and lower bowl centres of each s
S1_X, S2_X = 91.0, 153.0
T_START, T_END = -28.0, 152.0  # s terminals, degrees (y down)

VIEWBOX = (18.0, -6.0, 186.0, 154.0)


def _pt(cx, cy, rx, ry, deg):
    t = math.radians(deg)
    return (cx + rx * math.cos(t), cy + ry * math.sin(t))


def _arc_pts(cx, cy, rx, ry, a0, a1, n=48):
    return [_pt(cx, cy, rx, ry, a0 + (a1 - a0) * i / n) for i in range(n + 1)]


def _f(v: float) -> str:
    s = f"{v:.2f}".rstrip("0").rstrip(".")
    return "0" if s == "-0" else s


class Stroke:
    """An open path: exact SVG `d` plus sampled points for PIL."""

    def __init__(self, d: str, pts: list[tuple[float, float]]):
        self.d = d
        self.pts = pts


def _s_stroke(cx: float) -> Stroke:
    p0 = _pt(cx, CY1, RX, RY, T_START)
    p1 = (cx, CY1 + RY)
    p2 = _pt(cx, CY2, RX, RY, T_END)
    d = (
        f"M{_f(p0[0])} {_f(p0[1])}"
        f"A{_f(RX)} {_f(RY)} 0 1 0 {_f(p1[0])} {_f(p1[1])}"
        f"A{_f(RX)} {_f(RY)} 0 1 1 {_f(p2[0])} {_f(p2[1])}"
    )
    pts = _arc_pts(cx, CY1, RX, RY, T_START, -270) + _arc_pts(cx, CY2, RX, RY, -90, T_END)[1:]
    return Stroke(d, pts)


def _s_gloss(cx: float) -> Stroke:
    a0, a1 = -166.0, -122.0
    rx, ry = RX + 3.6, RY + 3.4
    p0, p1 = _pt(cx, CY1, rx, ry, a0), _pt(cx, CY1, rx, ry, a1)
    d = f"M{_f(p0[0])} {_f(p0[1])}A{_f(rx)} {_f(ry)} 0 0 1 {_f(p1[0])} {_f(p1[1])}"
    return Stroke(d, _arc_pts(cx, CY1, rx, ry, a0, a1, 16))


I_STEM = Stroke(f"M{_f(I_X)} {_f(I_TOP)}V{_f(I_BOT)}", [(I_X, I_TOP), (I_X, I_BOT)])
S1, S2 = _s_stroke(S1_X), _s_stroke(S2_X)
LETTERS = [(I_STEM, SKY), (S1, PEACH), (S2, BUTTER)]
GLOSS = [
    Stroke(f"M{_f(I_X - 4)} {_f(I_TOP - 1)}V{_f(I_TOP + 13)}", [(I_X - 4, I_TOP - 1), (I_X - 4, I_TOP + 13)]),
    _s_gloss(S1_X),
    _s_gloss(S2_X),
]

# ---------- cat head (the i's dot) ----------

CAT_DX = I_X - 40.0  # the head was drawn centred on x=40


def _cat_outline() -> Stroke:
    dx = CAT_DX
    ears = [(24, 20), (30, 6), (38, 18), (42, 18), (50, 6), (56, 20)]
    ears = [(x + dx, y) for x, y in ears]
    # Large arc of radius 17 from (56, 20) back round to (24, 20), below the chord.
    cy = 20 + math.sqrt(17**2 - 16**2)
    a0 = math.degrees(math.atan2(20 - cy, 16))  # right end
    a1 = math.degrees(math.atan2(20 - cy, -16)) + 360  # left end, going clockwise through the bottom
    arc = _arc_pts(40 + dx, cy, 17, 17, a0, a1, 40)
    d = "M" + " ".join(f"{_f(x)} {_f(y)}" for x, y in ears) + f"A17 17 0 1 1 {_f(24 + dx)} 20Z"
    return Stroke(d, ears + arc[1:])


CAT = _cat_outline()


def _quad(p0, c, p1, n=12):
    return [
        (
            (1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * c[0] + t**2 * p1[0],
            (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * c[1] + t**2 * p1[1],
        )
        for t in (i / n for i in range(n + 1))
    ]


def _cat_details():
    dx = CAT_DX
    s = lambda x, y: (x + dx, y)  # noqa: E731
    eyes = [(s(30.5, 31), s(33, 27.5), s(35.5, 31)), (s(44.5, 31), s(47, 27.5), s(49.5, 31))]
    mouth = [(s(36.5, 36.5), s(38.25, 39), s(40, 36.5)), (s(40, 36.5), s(41.75, 39), s(43.5, 36.5))]
    ears = [(s(29.5, 10.5), s(32, 16)), (s(50.5, 10.5), s(48, 16))]
    cheeks = [(s(28.5, 36), 3.6, 2.2), (s(51.5, 36), 3.6, 2.2)]
    return eyes, mouth, ears, cheeks


EYES, MOUTH, EAR_LINES, CHEEKS = _cat_details()


def _quad_d(q) -> str:
    p0, c, p1 = q
    return f"M{_f(p0[0])} {_f(p0[1])}Q{_f(c[0])} {_f(c[1])} {_f(p1[0])} {_f(p1[1])}"


# ---------- sparkles ----------


def _sparkle(cx, cy, r):
    """Four-point star with soft concave sides."""
    k = r * 0.3
    pts = []
    for i in range(4):
        a = math.radians(-90 + 90 * i)
        b = math.radians(-45 + 90 * i)
        pts.append((cx + r * math.cos(a), cy + r * math.sin(a)))
        pts.append((cx + k * math.cos(b), cy + k * math.sin(b)))
    d = "M" + "L".join(f"{_f(x)} {_f(y)}" for x, y in pts) + "Z"
    return d, pts


SPARKLES = [
    (_sparkle(194, 48, 10), BUTTER),
    (_sparkle(197, 113, 7), SKY),
    (_sparkle(75, 27, 7), PEACH),
]

# ---------- SVG ----------


def _stroke_el(s: Stroke, width: float, color: str, extra: str = "") -> str:
    return (
        f'<path d="{s.d}" fill="none" stroke="{color}" stroke-width="{_f(width)}" '
        f'stroke-linecap="round" stroke-linejoin="round"{extra}/>'
    )


def _body(shadow: str = INK) -> str:
    """The sticker's inner SVG (no <svg> wrapper), in VIEWBOX units."""
    out = []
    # Hard shadow, then the ink rim, then the white die-cut.
    for color, w_letter, w_cat, dy in ((shadow, RIM_W, CAT_RIM, DROP), (INK, RIM_W, CAT_RIM, 0), (CREAM, DIE_W, CAT_DIE, 0)):
        g = [f'<g class="iss-sticker-shadow" transform="translate(0 {_f(dy)})">' if dy else "<g>"]
        g += [_stroke_el(s, w_letter, color) for s, _ in LETTERS]
        g.append(
            f'<path class="c" d="{CAT.d}" fill="{color}" stroke="{color}" stroke-width="{_f(w_cat)}" stroke-linejoin="round"/>'
        )
        g.append("</g>")
        out.append("".join(g))
    # Letters: ink outline, colour, gloss.
    out.append("".join(_stroke_el(s, INK_W, INK) for s, _ in LETTERS))
    out.append("".join(_stroke_el(s, W, c) for s, c in LETTERS))
    out.append("".join(_stroke_el(s, 3.4, "#FFFFFF", ' opacity="0.85"') for s in GLOSS))
    # Cat head.
    out.append(
        f'<path d="{CAT.d}" fill="{FACE}" stroke="{INK}" stroke-width="{_f(CAT_INK)}" stroke-linejoin="round"/>'
    )
    out.append(
        "".join(
            f'<path d="M{_f(a[0])} {_f(a[1])}L{_f(b[0])} {_f(b[1])}" stroke="{PEACH}" stroke-width="2.6" stroke-linecap="round"/>'
            for a, b in EAR_LINES
        )
    )
    out.append(
        "".join(
            f'<ellipse cx="{_f(c[0])}" cy="{_f(c[1])}" rx="{_f(rx)}" ry="{_f(ry)}" fill="{PEACH}"/>'
            for c, rx, ry in CHEEKS
        )
    )
    out.append(
        "".join(
            f'<path d="{_quad_d(q)}" fill="none" stroke="{INK}" stroke-width="2.4" stroke-linecap="round"/>' for q in EYES
        )
    )
    (_, c, p1) = MOUTH[1]
    mouth = f"{_quad_d(MOUTH[0])}Q{_f(c[0])} {_f(c[1])} {_f(p1[0])} {_f(p1[1])}"
    out.append(
        f'<path d="{mouth}" fill="none" stroke="{INK}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>'
    )
    # Sparkles, with the same ink outline language.
    for i, ((d, _), color) in enumerate(SPARKLES):
        out.append(
            f'<path class="iss-twinkle iss-twinkle-{i}" d="{d}" fill="{color}" stroke="{INK}" stroke-width="1.4" stroke-linejoin="round"/>'
        )
    return "".join(out)


def sticker_svg(title: str = "ISS", shadow: str = INK) -> str:
    x, y, w, h = VIEWBOX
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{_f(x)} {_f(y)} {_f(w)} {_f(h)}" '
        f'width="{_f(w)}" height="{_f(h)}" role="img" aria-label="{title}">'
        f"<title>{title}</title>{_body(shadow)}</svg>\n"
    )


def svg_parts() -> dict:
    x, y, w, h = VIEWBOX
    return {"viewBox": f"{_f(x)} {_f(y)} {_f(w)} {_f(h)}", "body": _body()}


# Favicon: the cat head on a sky tile, so it reads at 16 px.
BADGE = 64.0
BADGE_SCALE = 1.18
BADGE_OFFSET = (32 - 46 * BADGE_SCALE, 33.5 - 24.5 * BADGE_SCALE)  # head centre (46, 24.5) to tile centre


def _badge_body() -> str:
    ox, oy = BADGE_OFFSET
    k = BADGE_SCALE
    return (
        f'<rect x="2.5" y="2.5" width="59" height="59" rx="17" fill="{SKY}" stroke="{INK}" stroke-width="3"/>'
        f'<g transform="translate({_f(ox)} {_f(oy)}) scale({_f(k)})">'
        f'<path d="{CAT.d}" fill="{FACE}" stroke="{INK}" stroke-width="{_f(CAT_INK + 0.6)}" stroke-linejoin="round"/>'
        + "".join(
            f'<ellipse cx="{_f(c[0])}" cy="{_f(c[1])}" rx="{_f(rx)}" ry="{_f(ry)}" fill="{PEACH}"/>' for c, rx, ry in CHEEKS
        )
        + "".join(
            f'<path d="{_quad_d(q)}" fill="none" stroke="{INK}" stroke-width="3" stroke-linecap="round"/>' for q in EYES
        )
        + "</g>"
    )


def favicon_svg() -> str:
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">{_badge_body()}</svg>\n'


def badge_parts() -> dict:
    return {"viewBox": "0 0 64 64", "body": _badge_body()}


# ---------- PIL ----------


def _rgba(c: str, a: float = 1.0):
    c = c.lstrip("#")
    return (int(c[0:2], 16), int(c[2:4], 16), int(c[4:6], 16), round(255 * a))


def _poly_stroke(draw, pts, width, color, closed=False):
    """A round-capped, round-joined stroke as quads plus discs.

    PIL's wide `line(joint="curve")` leaves spikes on dense curves, so each
    segment is filled as its own quad and every vertex gets a disc."""
    if closed:
        pts = pts + pts[:1]
    r = width / 2
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        dx, dy = x1 - x0, y1 - y0
        n = math.hypot(dx, dy)
        if n == 0:
            continue
        ox, oy = -dy / n * r, dx / n * r
        draw.polygon([(x0 + ox, y0 + oy), (x1 + ox, y1 + oy), (x1 - ox, y1 - oy), (x0 - ox, y0 - oy)], fill=color)
    for x, y in pts:
        draw.ellipse([x - r, y - r, x + r, y + r], fill=color)


def render_sticker(height: int):
    """The sticker as an RGBA image `height` pixels tall (drawn at 4x, then scaled down)."""
    from PIL import Image, ImageDraw

    vx, vy, vw, vh = VIEWBOX
    ss = 4
    k = height * ss / vh
    img = Image.new("RGBA", (round(vw * k), round(vh * k)), (0, 0, 0, 0))
    tx = lambda p, dy=0.0: ((p[0] - vx) * k, (p[1] - vy + dy) * k)  # noqa: E731

    def layer(fn):
        nonlocal img
        lay = Image.new("RGBA", img.size, (0, 0, 0, 0))
        fn(ImageDraw.Draw(lay))
        img = Image.alpha_composite(img, lay)

    def die(color, wl, wc, dy):
        def fn(d):
            for s, _ in LETTERS:
                _poly_stroke(d, [tx(p, dy) for p in s.pts], wl * k, _rgba(color))
            cat = [tx(p, dy) for p in CAT.pts]
            d.polygon(cat, fill=_rgba(color))
            _poly_stroke(d, cat, wc * k, _rgba(color), closed=True)

        layer(fn)

    die(INK, RIM_W, CAT_RIM, DROP)
    die(INK, RIM_W, CAT_RIM, 0)
    die(CREAM, DIE_W, CAT_DIE, 0)

    def letters(d):
        for s, _ in LETTERS:
            _poly_stroke(d, [tx(p) for p in s.pts], INK_W * k, _rgba(INK))
        for s, c in LETTERS:
            _poly_stroke(d, [tx(p) for p in s.pts], W * k, _rgba(c))

    layer(letters)
    layer(lambda d: [_poly_stroke(d, [tx(p) for p in s.pts], 3.4 * k, _rgba("#FFFFFF", 0.85)) for s in GLOSS])

    def cat(d):
        pts = [tx(p) for p in CAT.pts]
        d.polygon(pts, fill=_rgba(FACE))
        _poly_stroke(d, pts, CAT_INK * k, _rgba(INK), closed=True)
        for a, b in EAR_LINES:
            _poly_stroke(d, [tx(a), tx(b)], 2.6 * k, _rgba(PEACH))
        for c, rx, ry in CHEEKS:
            x, y = tx(c)
            d.ellipse([x - rx * k, y - ry * k, x + rx * k, y + ry * k], fill=_rgba(PEACH))
        for q in EYES:
            _poly_stroke(d, [tx(p) for p in _quad(*q)], 2.4 * k, _rgba(INK))
        _poly_stroke(d, [tx(p) for p in _quad(*MOUTH[0]) + _quad(*MOUTH[1])[1:]], 2.0 * k, _rgba(INK))
        for (_, pts_s), color in SPARKLES:
            sp = [tx(p) for p in pts_s]
            d.polygon(sp, fill=_rgba(color))
            _poly_stroke(d, sp, 1.6 * k, _rgba(INK), closed=True)

    layer(cat)
    return img.resize((round(vw * height / vh), height), Image.Resampling.LANCZOS)


def render_badge(size: int):
    """The favicon badge as an RGBA image `size` pixels square."""
    from PIL import Image, ImageDraw

    ss = 8
    k0 = size * ss / BADGE
    img = Image.new("RGBA", (size * ss, size * ss), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([2.5 * k0, 2.5 * k0, 61.5 * k0, 61.5 * k0], radius=17 * k0, fill=_rgba(SKY), outline=_rgba(INK), width=round(3 * k0))
    ox, oy = BADGE_OFFSET
    k = BADGE_SCALE
    tx = lambda p: ((ox + p[0] * k) * k0, (oy + p[1] * k) * k0)  # noqa: E731
    pts = [tx(p) for p in CAT.pts]
    d.polygon(pts, fill=_rgba(FACE))
    _poly_stroke(d, pts, (CAT_INK + 0.6) * k * k0, _rgba(INK), closed=True)
    for c, rx, ry in CHEEKS:
        x, y = tx(c)
        d.ellipse([x - rx * k * k0, y - ry * k * k0, x + rx * k * k0, y + ry * k * k0], fill=_rgba(PEACH))
    for q in EYES:
        _poly_stroke(d, [tx(p) for p in _quad(*q)], 3 * k * k0, _rgba(INK))
    return img.resize((size, size), Image.Resampling.LANCZOS)
