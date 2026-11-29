# ISS 1:1 HTML-vs-Iced Pixel Parity Report

- **Viewport:** `480x320` (`1x` device scale factor)
- **HTML Reference:** Headless Chromium (`/usr/bin/helium-browser --headless=new`)
- **Iced Renderer:** `iced_tiny_skia` offscreen (`iced 0.13`)
- **Pixel Tolerance:** `<= 8/255` per RGB channel (strict geometric + color fidelity)

| Fixture | Tailwind Docs Page | Match % (<=8 tol) | Exact Match % | RGB MAE | Threshold | Status |
| :--- | :--- | ---: | ---: | ---: | ---: | :---: |
| `page_01_spacing` | Page 1 — Spacing (`p-*`, `px-*`, `py-*`, `pt/pr/pb/pl-*`, `gap-*`) | **100.00%** | 100.00% | 0.000 | >= 98.5% | PASS |
| `page_02_sizing` | Page 2 — Sizing (`w-*`, `h-*`, `size-*`, `w-1/2`, `w-full`, arbitrary px) | **100.00%** | 100.00% | 0.000 | >= 98.5% | PASS |
| `page_03_flexbox` | Page 3 — Flexbox (`flex-row`, `flex-col`, `items-*`, `justify-*`, `flex-1`) | **100.00%** | 100.00% | 0.000 | >= 98.5% | PASS |
| `page_04_backgrounds_colors` | Page 4 — Backgrounds & Colors (palette, `/opacity`, arbitrary hex) | **100.00%** | 85.42% | 0.146 | >= 98.5% | PASS |
| `page_05_borders_radius` | Page 5 — Borders & Radius (`border-*`, `rounded-*`, `rounded-full`, arbitrary) | **99.40%** | 98.91% | 0.128 | >= 98.5% | PASS |
| `page_06_card_component` | Page 6 — WSS Mini Card (spacing + flex + colors + borders + shadow + text + buttons) | **95.88%** | 81.55% | 2.906 | >= 95.0% | PASS |

**Overall Mean Parity:** `99.21%` (tolerance match) / `94.31%` (exact 0-diff match) / `0.530` RGB MAE across all 6 pages.
