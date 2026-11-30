# ISS 1:1 HTML-vs-Iced Pixel Parity Report

- **Viewport:** `480x320` (`1x` device scale factor; Page 13 verified at both `360x320` and `720x320`)
- **HTML Reference:** Headless Chromium (`/usr/bin/helium-browser --headless=new`)
- **Iced Renderer:** `iced_tiny_skia` offscreen (`iced 0.13`)
- **Pinned Fonts:** Exact identical SIL OFL `Inter` (`400/500/600/700`) + `Liberation Serif` (`400/700/italic`) + `Liberation Mono` (`400/700/italic`) bytes loaded into both HTML `@font-face` and `iced_tiny_skia` `font_system`
- **Pixel Tolerance:** `<= 8/255` per RGB channel (strict geometric + color fidelity)

| Fixture | Tailwind Docs Page | Viewport | Match % (<=8 tol) | Exact Match % | RGB MAE | Threshold | Status |
| :--- | :--- | :---: | ---: | ---: | ---: | ---: | :---: |
| `page_01_spacing` | Page 1: Spacing (`p-*`, `px-*`, `py-*`, `pt/pr/pb/pl-*`, `gap-*`) | `480x320` | **100.00%** | 100.00% | 0.000 | >= 98.5% | PASS |
| `page_02_sizing` | Page 2: Sizing (`w-*`, `h-*`, `size-*`, `w-1/2`, `w-full`, arbitrary px) | `480x320` | **100.00%** | 100.00% | 0.000 | >= 98.5% | PASS |
| `page_03_flexbox` | Page 3: Flexbox (`flex-row`, `flex-col`, `items-*`, `justify-*`, `flex-1`) | `480x320` | **100.00%** | 100.00% | 0.000 | >= 98.5% | PASS |
| `page_04_backgrounds_colors` | Page 4: Backgrounds & Colors (palette, `/opacity`, arbitrary hex) | `480x320` | **100.00%** | 85.42% | 0.146 | >= 98.5% | PASS |
| `page_05_borders_radius` | Page 5: Borders & Radius (`border-*`, `rounded-*`, `rounded-full`, arbitrary) | `480x320` | **99.40%** | 98.91% | 0.128 | >= 98.5% | PASS |
| `page_06_card_component` | Page 6: Mini Vault Card (pinned Inter + paired line-height + shadow + buttons) | `480x320` | **98.93%** | 85.24% | 0.390 | >= 98.0% | PASS |
| `page_07_margins` | Page 7: Margins (`m-*`, `mx-*`, `my-*`, `mt/mr/mb/ml-*`, `mx-auto`, `m-[12px]`) | `480x320` | **99.82%** | 99.48% | 0.039 | >= 99.0% | PASS |
| `page_08_typography` | Page 8: Typography (`leading-*`, weights, `font-mono`, align, `truncate`) | `480x320` | **97.63%** | 94.46% | 0.543 | >= 97.5% | PASS |
| `page_09_overflow` | Page 9: Overflow & Clipping (`overflow-hidden`, `overflow-y-auto`, `overflow-x-auto`) | `480x320` | **99.69%** | 99.30% | 0.062 | >= 98.5% | PASS |
| `page_10_grid_dividers` | Page 10: Grid, Rings & Dividers (`grid-cols-*`, `divide-y`, `ring-*`) | `480x320` | **98.77%** | 97.45% | 0.257 | >= 98.5% | PASS |
| `page_11_app_shell` | Page 11: Desktop Multi-Pane App Shell (true rounded clip + sidebar + list + grid) | `480x320` | **97.99%** | 91.58% | 0.698 | >= 97.5% | PASS |
| `page_12_corners_sides` | Page 12: Per-Corner Radii & Per-Side Borders (`rounded-t/b/l/r-*`, `border-b`, `border-l-2`) | `480x320` | **98.73%** | 85.45% | 0.554 | >= 98.5% | PASS |
| `page_13_responsive_narrow` | Page 13a: Responsive Breakpoints at 360px (`base` stacked) | `360x320` | **99.04%** | 96.45% | 0.203 | >= 98.5% | PASS |
| `page_13_responsive_wide` | Page 13b: Responsive Breakpoints at 720px (`sm:` wide) | `720x320` | **98.76%** | 97.53% | 1.162 | >= 98.5% | PASS |
| `page_14_dark_mode` | Page 14: Dark Mode (`dark:`) & `IssTheme` (Light vs Dark side-by-side) | `480x320` | **98.16%** | 89.53% | 0.809 | >= 98.0% | PASS |
| `page_15_overlays` | Page 15: Position & Stack Overlays (`relative`, `absolute`, `inset-0`, `top/right/bottom/left`, `z-*`) | `480x320` | **98.15%** | 91.65% | 0.838 | >= 98.0% | PASS |
| `page_16_aspect_ratio` | Page 16: Aspect Ratio (`aspect-square`, `aspect-video`, `aspect-4/3`, `aspect-[3/2]`, `aspect-auto`) | `480x320` | **99.34%** | 98.92% | 0.183 | >= 99.0% | PASS |
| `page_17_columns` | Page 17: Columns (`columns-3 gap-3` masonry + `columns-[140px] gap-2` responsive auto-count) | `480x320` | **99.32%** | 99.10% | 0.173 | >= 98.5% | PASS |
| `page_18_column_breaks` | Page 18: Column Breaks (`break-after-column`, `break-before-column`, `break-inside-avoid-column`) | `480x320` | **99.14%** | 83.83% | 0.363 | >= 98.5% | PASS |
| `page_19_box_decoration` | Page 19: Box Decoration Break (`box-decoration-clone` vs `box-decoration-slice`) | `480x320` | **97.73%** | 89.92% | 0.944 | >= 97.5% | PASS |
| `page_20_box_display_visibility` | Page 20: Box Sizing, Display & Visibility (`box-border`, `box-content`, `block`, `inline-block`, `hidden`, `invisible`) | `480x320` | **99.38%** | 92.95% | 0.166 | >= 99.0% | PASS |
| `page_21_float_clear_isolation` | Page 21: Float, Clear & Isolation (`float-left`, `float-right`, `clear-both`, `isolate`, `isolation-auto`) | `480x320` | **98.71%** | 87.93% | 0.350 | >= 98.5% | PASS |
| `page_22_object_fit_position` | Page 22: Object Fit & Object Position (`object-contain/cover/fill/none/scale-down`, `object-top-left/center/bottom-right`) | `480x320` | **99.54%** | 98.40% | 0.114 | >= 98.5% | PASS |
| `page_23_overflow_position_z` | Page 23: Overflow, Fractional Position & Negative Z (`overflow-visible/clip/x-hidden`, `top-1/2 left-1/2`, `-z-10`) | `480x320` | **98.68%** | 96.90% | 0.326 | >= 98.5% | PASS |
| `page_24_flex_wrap_order_basis` | Page 24: Flex Wrap, Reverse Axes, Basis & Order (`flex-wrap/wrap-reverse`, `flex-row/col-reverse`, `basis-*`, `order-*`) | `480x320` | **98.62%** | 97.33% | 0.287 | >= 98.5% | PASS |
| `page_25_flex_grow_shrink_align` | Page 25: Flex Grow, Shrink & Alignment (`flex-auto/initial/none`, `grow-*`, `shrink-*`, `justify-around/evenly`, `content-*`, `self-*`) | `480x320` | **98.55%** | 97.55% | 0.355 | >= 98.5% | PASS |
| `page_26_grid_spans_rows_flow` | Page 26: 2D Grid Spans, Rows & Dense Flow (`grid-cols-4 grid-rows-3`, `col-span-*`, `col-start/end`, `row-span-2`, `grid-flow-dense`, `auto-rows-[48px]`) | `480x320` | **99.48%** | 98.92% | 0.107 | >= 98.5% | PASS |
| `page_27_place_alignment` | Page 27: 2D Alignment & Place Shorthands (`justify-items-*`, `justify-self-*`, `place-content-*`, `place-items-*`, `place-self-*`) | `480x320` | **98.91%** | 98.26% | 0.228 | >= 98.5% | PASS |
| `page_28_sizing_spacing_logical` | Page 28: Logical Sizing, Container Stops, Logical Spacing & Negative Margins | `480x320` | **98.62%** | 96.88% | 0.292 | >= 98.5% | PASS |
| `page_29_font_style_tracking_transform` | Page 29: Font Family, Style, Weight, Stretch, Tracking, Transform & Tabular Nums | `480x320` | **98.08%** | 95.49% | 0.519 | >= 97.5% | PASS |
| `page_30_text_decoration` | Page 30: Text Decoration Line, Color, Style, Thickness & Underline Offset | `480x320` | **97.87%** | 95.90% | 0.822 | >= 97.5% | PASS |
| `page_31_clamp_whitespace_wrap` | Page 31: Line Clamp, Truncate, Overflow, Whitespace, Word Break & Tab Size | `480x320` | **97.52%** | 93.71% | 0.469 | >= 97.5% | PASS |
| `page_32_lists_indent_align` | Page 32: Lists, Text Indent, Vertical Align, Content & Hyphens | `480x320` | **98.04%** | 95.68% | 0.816 | >= 97.5% | PASS |

**Overall Mean Parity:** `98.87%` (tolerance match) / `94.85%` (exact 0-diff match) / `0.374` RGB MAE across all 33 fixture runs (Pages 1-32).

## Tailwind CSS v4 Layout Docs Sidebar Progress (19/19 DONE)

- [x] `aspect-ratio` (`page_16_aspect_ratio`) - **99.34%** (DONE)
- [x] `columns` (`page_17_columns`) - **99.32%** (DONE)
- [x] `break-after` (`page_18_column_breaks`) - **99.14%** (DONE)
- [x] `break-before` (`page_18_column_breaks`) - **99.14%** (DONE)
- [x] `break-inside` (`page_18_column_breaks`) - **99.14%** (DONE)
- [x] `box-decoration-break` (`page_19_box_decoration`) - **97.73%** (DONE)
- [x] `box-sizing` (`page_20_box_display_visibility`) - **99.38%** (DONE)
- [x] `display` (`page_20_box_display_visibility`) - **99.38%** (DONE)
- [x] `float` (`page_21_float_clear_isolation`) - **98.71%** (DONE)
- [x] `clear` (`page_21_float_clear_isolation`) - **98.71%** (DONE)
- [x] `isolation` (`page_21_float_clear_isolation`) - **98.71%** (DONE)
- [x] `object-fit` (`page_22_object_fit_position`) - **99.54%** (DONE)
- [x] `object-position` (`page_22_object_fit_position`) - **99.54%** (DONE)
- [x] `overflow` (`page_09_overflow` + `page_23_overflow_position_z`) - **99.69%** / **98.68%** (DONE)
- [x] `overscroll-behavior` (`page_23_overflow_position_z`) - **98.68%** (DONE)
- [x] `position` (`page_15_overlays` + `page_23_overflow_position_z`) - **98.15%** / **98.68%** (DONE)
- [x] `top / right / bottom / left` (`page_15_overlays` + `page_23_overflow_position_z`) - **98.15%** / **98.68%** (DONE)
- [x] `visibility` (`page_20_box_display_visibility`) - **99.38%** (DONE)
- [x] `z-index` (`page_15_overlays` + `page_23_overflow_position_z`) - **98.15%** / **98.68%** (DONE)

## Tailwind CSS v4 Flexbox & Grid Docs Sidebar Progress (24/24 DONE)

- [x] `flex-basis` (`page_24_flex_wrap_order_basis`) - **98.62%** (DONE)
- [x] `flex-direction` (`page_24_flex_wrap_order_basis`) - **98.62%** (DONE)
- [x] `flex-wrap` (`page_24_flex_wrap_order_basis`) - **98.62%** (DONE)
- [x] `flex` (`page_25_flex_grow_shrink_align`) - **98.55%** (DONE)
- [x] `flex-grow` (`page_25_flex_grow_shrink_align`) - **98.55%** (DONE)
- [x] `flex-shrink` (`page_25_flex_grow_shrink_align`) - **98.55%** (DONE)
- [x] `order` (`page_24_flex_wrap_order_basis`) - **98.62%** (DONE)
- [x] `grid-template-columns` (`page_26_grid_spans_rows_flow`) - **99.48%** (DONE)
- [x] `grid-column` (`page_26_grid_spans_rows_flow`) - **99.48%** (DONE)
- [x] `grid-template-rows` (`page_26_grid_spans_rows_flow`) - **99.48%** (DONE)
- [x] `grid-row` (`page_26_grid_spans_rows_flow`) - **99.48%** (DONE)
- [x] `grid-auto-flow` (`page_26_grid_spans_rows_flow`) - **99.48%** (DONE)
- [x] `grid-auto-columns` (`page_26_grid_spans_rows_flow`) - **99.48%** (DONE)
- [x] `grid-auto-rows` (`page_26_grid_spans_rows_flow`) - **99.48%** (DONE)
- [x] `gap` (`page_24_flex_wrap_order_basis`) - **98.62%** (DONE)
- [x] `justify-content` (`page_25_flex_grow_shrink_align`) - **98.55%** (DONE)
- [x] `justify-items` (`page_27_place_alignment`) - **98.91%** (DONE)
- [x] `justify-self` (`page_27_place_alignment`) - **98.91%** (DONE)
- [x] `align-content` (`page_25_flex_grow_shrink_align`) - **98.55%** (DONE)
- [x] `align-items` (`page_25_flex_grow_shrink_align`) - **98.55%** (DONE)
- [x] `align-self` (`page_25_flex_grow_shrink_align`) - **98.55%** (DONE)
- [x] `place-content` (`page_27_place_alignment`) - **98.91%** (DONE)
- [x] `place-items` (`page_27_place_alignment`) - **98.91%** (DONE)
- [x] `place-self` (`page_27_place_alignment`) - **98.91%** (DONE)

## Tailwind CSS v4 Spacing & Sizing Docs Sidebar Progress (14/14 DONE)

- [x] `padding` (`page_01_spacing` + `page_28_sizing_spacing_logical`) - **100.00%** / **98.62%** (DONE)
- [x] `margin` (`page_07_margins` + `page_28_sizing_spacing_logical`) - **99.82%** / **98.62%** (DONE)
- [x] `width` (`page_02_sizing` + `page_28_sizing_spacing_logical`) - **100.00%** / **98.62%** (DONE)
- [x] `min-width` (`page_02_sizing` + `page_28_sizing_spacing_logical`) - **100.00%** / **98.62%** (DONE)
- [x] `max-width` (`page_02_sizing` + `page_28_sizing_spacing_logical`) - **100.00%** / **98.62%** (DONE)
- [x] `height` (`page_02_sizing` + `page_28_sizing_spacing_logical`) - **100.00%** / **98.62%** (DONE)
- [x] `min-height` (`page_02_sizing` + `page_28_sizing_spacing_logical`) - **100.00%** / **98.62%** (DONE)
- [x] `max-height` (`page_02_sizing` + `page_28_sizing_spacing_logical`) - **100.00%** / **98.62%** (DONE)
- [x] `inline-size` (`page_28_sizing_spacing_logical`) - **98.62%** (DONE)
- [x] `min-inline-size` (`page_28_sizing_spacing_logical`) - **98.62%** (DONE)
- [x] `max-inline-size` (`page_28_sizing_spacing_logical`) - **98.62%** (DONE)
- [x] `block-size` (`page_28_sizing_spacing_logical`) - **98.62%** (DONE)
- [x] `min-block-size` (`page_28_sizing_spacing_logical`) - **98.62%** (DONE)
- [x] `max-block-size` (`page_28_sizing_spacing_logical`) - **98.62%** (DONE)

## Tailwind CSS v4 Typography Docs Sidebar Progress (32/32 DONE)

- [x] `font-family` (`page_29_font_style_tracking_transform`) - **98.08%** (DONE)
- [x] `font-size` (`page_08_typography`) - **97.63%** (DONE)
- [x] `font-smoothing` (`page_29_font_style_tracking_transform`) - **98.08%** (DONE)
- [x] `font-style` (`page_29_font_style_tracking_transform`) - **98.08%** (DONE)
- [x] `font-weight` (`page_29_font_style_tracking_transform`) - **98.08%** (DONE)
- [x] `font-stretch` (`page_29_font_style_tracking_transform`) - **98.08%** (DONE)
- [x] `font-variant-numeric` (`page_29_font_style_tracking_transform`) - **98.08%** (DONE)
- [x] `font-feature-settings` (`page_29_font_style_tracking_transform`) - **98.08%** (DONE)
- [x] `letter-spacing` (`page_29_font_style_tracking_transform`) - **98.08%** (DONE)
- [x] `line-clamp` (`page_31_clamp_whitespace_wrap`) - **97.52%** (DONE)
- [x] `line-height` (`page_08_typography`) - **97.63%** (DONE)
- [x] `list-style-image` (`page_32_lists_indent_align`) - **98.04%** (DONE)
- [x] `list-style-position` (`page_32_lists_indent_align`) - **98.04%** (DONE)
- [x] `list-style-type` (`page_32_lists_indent_align`) - **98.04%** (DONE)
- [x] `text-align` (`page_08_typography`) - **97.63%** (DONE)
- [x] `color` (`page_08_typography`) - **97.63%** (DONE)
- [x] `text-decoration-line` (`page_30_text_decoration`) - **97.87%** (DONE)
- [x] `text-decoration-color` (`page_30_text_decoration`) - **97.87%** (DONE)
- [x] `text-decoration-style` (`page_30_text_decoration`) - **97.87%** (DONE)
- [x] `text-decoration-thickness` (`page_30_text_decoration`) - **97.87%** (DONE)
- [x] `text-underline-offset` (`page_30_text_decoration`) - **97.87%** (DONE)
- [x] `text-transform` (`page_29_font_style_tracking_transform`) - **98.08%** (DONE)
- [x] `text-overflow` (`page_31_clamp_whitespace_wrap`) - **97.52%** (DONE)
- [x] `text-wrap` (`page_31_clamp_whitespace_wrap`) - **97.52%** (DONE)
- [x] `text-indent` (`page_32_lists_indent_align`) - **98.04%** (DONE)
- [x] `tab-size` (`page_31_clamp_whitespace_wrap`) - **97.52%** (DONE)
- [x] `vertical-align` (`page_32_lists_indent_align`) - **98.04%** (DONE)
- [x] `white-space` (`page_31_clamp_whitespace_wrap`) - **97.52%** (DONE)
- [x] `word-break` (`page_31_clamp_whitespace_wrap`) - **97.52%** (DONE)
- [x] `overflow-wrap` (`page_31_clamp_whitespace_wrap`) - **97.52%** (DONE)
- [x] `hyphens` (`page_32_lists_indent_align`) - **98.04%** (DONE)
- [x] `content` (`page_32_lists_indent_align`) - **98.04%** (DONE)
