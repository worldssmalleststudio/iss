# ISS 1:1 HTML-vs-Iced Pixel Parity Report

- **Viewport:** `480x320` (`1x` device scale factor)
- **HTML Reference:** Headless Chromium (`/usr/bin/helium-browser --headless=new`)
- **Iced Renderer:** `iced_tiny_skia` offscreen (`iced 0.13`)
- **Pinned Fonts:** Exact identical SIL OFL `Inter` (`400/500/600/700`) + `Liberation Mono` (`400/700`) bytes loaded into both HTML `@font-face` and `iced_tiny_skia` `font_system`
- **Pixel Tolerance:** `<= 8/255` per RGB channel (strict geometric + color fidelity)

| Fixture | Tailwind Docs Page | Match % (<=8 tol) | Exact Match % | RGB MAE | Threshold | Status |
| :--- | :--- | ---: | ---: | ---: | ---: | :---: |
| `page_01_spacing` | Page 1 — Spacing (`p-*`, `px-*`, `py-*`, `pt/pr/pb/pl-*`, `gap-*`) | **100.00%** | 100.00% | 0.000 | >= 98.5% | PASS |
| `page_02_sizing` | Page 2 — Sizing (`w-*`, `h-*`, `size-*`, `w-1/2`, `w-full`, arbitrary px) | **100.00%** | 100.00% | 0.000 | >= 98.5% | PASS |
| `page_03_flexbox` | Page 3 — Flexbox (`flex-row`, `flex-col`, `items-*`, `justify-*`, `flex-1`) | **100.00%** | 100.00% | 0.000 | >= 98.5% | PASS |
| `page_04_backgrounds_colors` | Page 4 — Backgrounds & Colors (palette, `/opacity`, arbitrary hex) | **100.00%** | 85.42% | 0.146 | >= 98.5% | PASS |
| `page_05_borders_radius` | Page 5 — Borders & Radius (`border-*`, `rounded-*`, `rounded-full`, arbitrary) | **99.40%** | 98.91% | 0.128 | >= 98.5% | PASS |
| `page_06_card_component` | Page 6 — WSS Mini Card (pinned Inter + paired line-height + shadow + buttons) | **98.88%** | 85.16% | 0.431 | >= 98.0% | PASS |
| `page_07_margins` | Page 7 — Margins (`m-*`, `mx-*`, `my-*`, `mt/mr/mb/ml-*`, `mx-auto`, `m-[12px]`) | **99.82%** | 99.48% | 0.039 | >= 99.0% | PASS |
| `page_08_typography` | Page 8 — Typography (`leading-*`, weights, `font-mono`, align, `truncate`) | **97.56%** | 94.39% | 0.610 | >= 97.5% | PASS |
| `page_09_overflow` | Page 9 — Overflow & Clipping (`overflow-hidden`, `overflow-y-auto`, `overflow-x-auto`) | **99.69%** | 99.30% | 0.062 | >= 98.5% | PASS |
| `page_10_grid_dividers` | Page 10 — Grid, Rings & Dividers (`grid-cols-*`, `divide-y`, `ring-*`) | **98.77%** | 97.45% | 0.257 | >= 98.5% | PASS |
| `page_11_app_shell` | Page 11 — Desktop Multi-Pane App Shell (sidebar + list + grid + divide-y + pills) | **97.94%** | 91.54% | 0.709 | >= 97.5% | PASS |

**Overall Mean Parity:** `99.28%` (tolerance match) / `95.61%` (exact 0-diff match) / `0.217` RGB MAE across all 11 pages.
