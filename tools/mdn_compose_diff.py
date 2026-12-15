#!/usr/bin/env python3
"""
Crisp 3-panel visual diff composer for the ISS MDN CSS Visual Parity Fuzzer.

Composes:
  - Labeled header banner (MDN CSS property, MDN URL, Tailwind classes,
    match % within +/-16 for wgpu & tiny-skia, MAE/255, and parse status)
  - 3 side-by-side panels:
      [ Chromium Tailwind v4 | ISS Native (wgpu) | Pixel Diff x4 ]
  - Optional per-scene CRT layer exports (`diff_x4.png` + `<id>-diff.png`)
  - Optional combined vertical sheet stacking all failing scenes in a wave.

Usage:
  python3 tools/mdn_compose_diff.py <report.json>
"""

import json
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont


def load_font(repo_root: Path, filename: str, size: int):
    font_path = repo_root / "crates" / "iss-parity" / "assets" / "fonts" / filename
    if font_path.is_file():
        return ImageFont.truetype(str(font_path), size)
    return ImageFont.load_default()


def truncate_text(draw: ImageDraw.ImageDraw, text: str, font, max_w: int) -> str:
    if draw.textlength(text, font=font) <= max_w:
        return text
    ell = "..."
    lo, hi = 0, len(text)
    while lo < hi:
        mid = (lo + hi + 1) // 2
        if draw.textlength(text[:mid] + ell, font=font) <= max_w:
            lo = mid
        else:
            hi = mid - 1
    return text[:lo] + ell


def make_diff_x4_image(html_img: Image.Image, iss_img: Image.Image, tol: int = 16) -> Image.Image:
    w, h = html_img.size
    a = html_img.convert("RGB").tobytes()
    b = iss_img.convert("RGB").tobytes()
    out = bytearray(w * h * 3)
    for idx in range(0, w * h * 3, 3):
        dr = abs(a[idx] - b[idx])
        dg = abs(a[idx + 1] - b[idx + 1])
        db = abs(a[idx + 2] - b[idx + 2])
        m = dr if dr >= dg and dr >= db else (dg if dg >= db else db)
        if m <= tol:
            # Muted dark preview of matching pixels
            out[idx] = b[idx] // 4
            out[idx + 1] = b[idx + 1] // 4
            out[idx + 2] = b[idx + 2] // 4
        else:
            # Amplified x4 warm vermilion/amber heatmap for mismatches
            r4 = min(255, dr * 4)
            g4 = min(255, dg * 4)
            b4 = min(255, db * 4)
            mag = min(255, m * 4)
            out[idx] = max(180, mag)
            out[idx + 1] = max(r4 // 4, min(220, (255 - mag) // 2 + g4 // 3))
            out[idx + 2] = min(140, b4 // 2)
    return Image.frombytes("RGB", (w, h), bytes(out))


def render_panic_panel(repo_root: Path, item: dict, size: tuple[int, int]) -> Image.Image:
    pw0, ph0 = size
    wgpu_panic = item.get("wgpu_panic")
    skia_panic = item.get("skia_panic")
    iss_img = Image.new("RGB", (pw0, ph0), (42, 12, 16))
    pdraw = ImageDraw.Draw(iss_img)
    f_phead = load_font(repo_root, "Inter-Bold.otf", 17)
    f_pbody = load_font(repo_root, "LiberationMono-Regular.ttf", 12)
    pdraw.rectangle([18, 18, pw0 - 18, ph0 - 18], outline=(185, 28, 28), width=2)
    pdraw.text((34, 42), "HARD PANIC ON BOTH BACKENDS", font=f_phead, fill=(254, 202, 202))
    pdraw.text((34, 76), "wgpu:", font=f_pbody, fill=(251, 191, 36))
    pdraw.text((34, 96), truncate_text(pdraw, str(wgpu_panic), f_pbody, pw0 - 68), font=f_pbody, fill=(244, 244, 245))
    pdraw.text((34, 132), "tiny-skia:", font=f_pbody, fill=(251, 191, 36))
    pdraw.text((34, 152), truncate_text(pdraw, str(skia_panic), f_pbody, pw0 - 68), font=f_pbody, fill=(244, 244, 245))
    pdraw.text((34, 202), "Scene classes:", font=f_pbody, fill=(161, 161, 170))
    pdraw.text((34, 222), truncate_text(pdraw, item["tested_classes"], f_pbody, pw0 - 68), font=f_pbody, fill=(251, 191, 36))
    pdraw.text((34, 268), "Render aborted before frame completion.", font=f_pbody, fill=(252, 165, 165))
    return iss_img


def compose_scene_card(repo_root: Path, item: dict) -> tuple[Image.Image, Image.Image]:
    html_img = Image.open(item["html_png"]).convert("RGB")
    wgpu_panic = item.get("wgpu_panic")
    skia_panic = item.get("skia_panic")
    if wgpu_panic and not skia_panic:
        iss_img = Image.open(item["skia_png"]).convert("RGB")
    elif wgpu_panic and skia_panic:
        iss_img = render_panic_panel(repo_root, item, html_img.size)
    else:
        iss_img = Image.open(item["wgpu_png"]).convert("RGB")
    diff_img = make_diff_x4_image(html_img, iss_img, tol=16)

    pw, ph = html_img.size
    pad = 16
    gap = 12
    banner_h = 98
    sub_h = 28

    total_w = pad * 2 + pw * 3 + gap * 2
    total_h = banner_h + sub_h + ph + pad

    canvas = Image.new("RGB", (total_w, total_h), (15, 15, 18))
    draw = ImageDraw.Draw(canvas)

    f_title = load_font(repo_root, "Inter-Bold.otf", 18)
    f_badge = load_font(repo_root, "Inter-Bold.otf", 13)
    f_meta = load_font(repo_root, "Inter-Medium.otf", 13)
    f_mono = load_font(repo_root, "LiberationMono-Regular.ttf", 12)
    f_sub = load_font(repo_root, "Inter-SemiBold.otf", 12)

    # Top banner background & bottom hairline
    draw.rectangle([0, 0, total_w, banner_h], fill=(20, 20, 24))
    draw.line([0, banner_h - 1, total_w, banner_h - 1], fill=(48, 48, 56), width=1)

    # Status pill
    failed = item["needs_diff_png"]
    parse_errs = item.get("parse_errors", [])
    if wgpu_panic or skia_panic:
        badge_text = "PANIC (BOTH)" if (wgpu_panic and skia_panic) else ("WGPU PANIC" if wgpu_panic else "SKIA PANIC")
        badge_bg = (153, 27, 27)
        badge_fg = (254, 242, 242)
    elif parse_errs:
        badge_text = "PARSE FAIL"
        badge_bg = (185, 28, 28)
        badge_fg = (255, 245, 245)
    elif failed:
        badge_text = "FAIL < 97%"
        badge_bg = (194, 65, 12)
        badge_fg = (255, 247, 237)
    else:
        badge_text = "PASS >= 97%"
        badge_bg = (30, 64, 175)
        badge_fg = (239, 246, 255)

    bw = int(draw.textlength(badge_text, font=f_badge)) + 20
    bh = 24
    bx1 = total_w - pad
    bx0 = bx1 - bw
    by0 = 14
    draw.rounded_rectangle([bx0, by0, bx1, by0 + bh], radius=6, fill=badge_bg)
    draw.text((bx0 + 10, by0 + 4), badge_text, font=f_badge, fill=badge_fg)

    # Line 1: Property + Scene Title
    title_str = f"MDN `{item['mdn_property']}`  |  {item['title']}"
    title_str = truncate_text(draw, title_str, f_title, bx0 - pad - 16)
    draw.text((pad, 13), title_str, font=f_title, fill=(244, 244, 245))

    # Line 2: Metrics + MDN URL
    wgpu_pct = item["wgpu_tol16_pct"]
    wgpu_mae = item["wgpu_mae"]
    skia_pct = item["skia_tol16_pct"]
    skia_mae = item["skia_mae"]
    parse_note = f"Parse: {len(parse_errs)} rejected token(s)" if parse_errs else "Parse: OK"
    wgpu_str = "wgpu: PANIC" if wgpu_panic else f"wgpu: {wgpu_pct:.2f}% (+/-16)  MAE {wgpu_mae:.2f}/255"
    skia_str = "tiny-skia: PANIC" if skia_panic else f"tiny-skia: {skia_pct:.2f}%  MAE {skia_mae:.2f}/255"
    meta_str = (
        f"{wgpu_str}   |   "
        f"{skia_str}   |   "
        f"{parse_note}   |   {item['mdn_url']}"
    )
    meta_str = truncate_text(draw, meta_str, f_meta, total_w - pad * 2)
    draw.text((pad, 42), meta_str, font=f_meta, fill=(212, 212, 216))

    # Line 3: Exact tested Tailwind v4 classes
    cls_str = f"Classes: {item['tested_classes']}"
    cls_str = truncate_text(draw, cls_str, f_mono, total_w - pad * 2)
    draw.text((pad, 68), cls_str, font=f_mono, fill=(251, 191, 36))

    # Panel subheaders & images
    panel_y = banner_h + sub_h
    iss_label = (
        f"ISS tiny-skia fallback ({skia_pct:.2f}% | wgpu PANICKED)"
        if (wgpu_panic and not skia_panic)
        else (
            "ISS Native wgpu (PANICKED)"
            if wgpu_panic
            else f"ISS Native wgpu ({wgpu_pct:.2f}% | tiny-skia {skia_pct:.2f}%)"
        )
    )
    panels = [
        (f"Chromium Tailwind v4 ({pw}x{ph} @ 1x)", html_img),
        (iss_label, iss_img),
        ("Diff x4 (<=16/255 tol muted, mismatches amplified)", diff_img),
    ]
    for i, (label, img) in enumerate(panels):
        px = pad + i * (pw + gap)
        draw.text((px, banner_h + 7), label, font=f_sub, fill=(161, 161, 170))
        # Subtle 1px frame around each panel
        draw.rectangle([px - 1, panel_y - 1, px + pw, panel_y + ph], outline=(56, 56, 66), width=1)
        canvas.paste(img, (px, panel_y))

    return canvas, diff_img


def main():
    if len(sys.argv) < 2:
        print("Usage: python3 tools/mdn_compose_diff.py <report.json>", file=sys.stderr)
        sys.exit(2)

    report_path = Path(sys.argv[1])
    report = json.loads(report_path.read_text(encoding="utf-8"))
    repo_root = Path(report["repo_root"])
    out_dir = Path(report["diff_out_dir"])
    out_dir.mkdir(parents=True, exist_ok=True)
    export_layers_raw = report.get("export_layers_dir")
    export_layers_dir = Path(export_layers_raw) if export_layers_raw else None

    always_sheet = bool(report.get("always_sheet", False))
    sheet_path = report.get("wave_sheet_path")

    failing_cards = []
    all_cards = []
    for item in report["results"]:
        need_export = export_layers_dir is not None
        need_card = item["needs_diff_png"] or need_export or (always_sheet and sheet_path is not None)
        if need_card:
            card, diff_img = compose_scene_card(repo_root, item)
            all_cards.append(card)
            if item["needs_diff_png"]:
                out_path = Path(item["diff_png_path"])
                out_path.parent.mkdir(parents=True, exist_ok=True)
                card.save(out_path, format="PNG")
                print(f"[mdn_compose_diff] saved {out_path}")
                failing_cards.append(card)
            if export_layers_dir is not None:
                scene_dir = export_layers_dir / item["id"]
                scene_dir.mkdir(parents=True, exist_ok=True)
                diff_img.save(scene_dir / "diff_x4.png", format="PNG")
                card.save(scene_dir / f"{item['id']}-diff.png", format="PNG")
                # Also write diff_skia_x4.png if skia differs or panicked for full CRT audit
                if not item.get("skia_panic"):
                    html_img = Image.open(item["html_png"]).convert("RGB")
                    skia_img = Image.open(item["skia_png"]).convert("RGB")
                    skia_diff = make_diff_x4_image(html_img, skia_img, tol=16)
                    skia_diff.save(scene_dir / "diff_skia_x4.png", format="PNG")

    sheet_cards = all_cards if always_sheet else failing_cards
    if sheet_path and (len(sheet_cards) >= 1 if always_sheet else len(sheet_cards) > 1):
        gap = 12
        max_w = max(c.width for c in sheet_cards)
        total_h = sum(c.height for c in sheet_cards) + gap * (len(sheet_cards) - 1)
        sheet = Image.new("RGB", (max_w, total_h), (9, 9, 11))
        y = 0
        for c in sheet_cards:
            sheet.paste(c, ((max_w - c.width) // 2, y))
            y += c.height + gap
        Path(sheet_path).parent.mkdir(parents=True, exist_ok=True)
        sheet.save(sheet_path, format="PNG")
        print(f"[mdn_compose_diff] saved combined wave sheet -> {sheet_path}")


if __name__ == "__main__":
    main()
