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
| `page_04_backgrounds_colors` | Page 4: Backgrounds & Colors (palette, `/opacity`, arbitrary hex) | `480x320` | **100.00%** | 88.33% | 0.117 | >= 98.5% | PASS |
| `page_05_borders_radius` | Page 5: Borders & Radius (`border-*`, `rounded-*`, `rounded-full`, arbitrary) | `480x320` | **99.40%** | 98.91% | 0.128 | >= 98.5% | PASS |
| `page_06_card_component` | Page 6: Mini Vault Card (pinned Inter + paired line-height + shadow + buttons) | `480x320` | **98.93%** | 87.96% | 0.378 | >= 98.0% | PASS |
| `page_07_margins` | Page 7: Margins (`m-*`, `mx-*`, `my-*`, `mt/mr/mb/ml-*`, `mx-auto`, `m-[12px]`) | `480x320` | **99.82%** | 99.48% | 0.039 | >= 99.0% | PASS |
| `page_08_typography` | Page 8: Typography (`leading-*`, weights, `font-mono`, align, `truncate`) | `480x320` | **97.63%** | 94.46% | 0.543 | >= 97.5% | PASS |
| `page_09_overflow` | Page 9: Overflow & Clipping (`overflow-hidden`, `overflow-y-auto`, `overflow-x-auto`) | `480x320` | **99.69%** | 99.30% | 0.062 | >= 98.5% | PASS |
| `page_10_grid_dividers` | Page 10: Grid, Rings & Dividers (`grid-cols-*`, `divide-y`, `ring-*`) | `480x320` | **98.77%** | 97.45% | 0.257 | >= 98.5% | PASS |
| `page_11_app_shell` | Page 11: Desktop Multi-Pane App Shell (true rounded clip + sidebar + list + grid) | `480x320` | **97.99%** | 91.58% | 0.698 | >= 97.5% | PASS |
| `page_12_corners_sides` | Page 12: Per-Corner Radii & Per-Side Borders (`rounded-t/b/l/r-*`, `border-b`, `border-l-2`) | `480x320` | **98.75%** | 85.47% | 0.556 | >= 98.5% | PASS |
| `page_13_responsive_narrow` | Page 13a: Responsive Breakpoints at 360px (`base` stacked) | `360x320` | **99.04%** | 96.45% | 0.203 | >= 98.5% | PASS |
| `page_13_responsive_wide` | Page 13b: Responsive Breakpoints at 720px (`sm:` wide) | `720x320` | **98.76%** | 97.53% | 1.162 | >= 98.5% | PASS |
| `page_14_dark_mode` | Page 14: Dark Mode (`dark:`) & `IssTheme` (Light vs Dark side-by-side) | `480x320` | **98.28%** | 90.20% | 0.846 | >= 98.0% | PASS |
| `page_15_overlays` | Page 15: Position & Stack Overlays (`relative`, `absolute`, `inset-0`, `top/right/bottom/left`, `z-*`) | `480x320` | **98.15%** | 92.32% | 0.847 | >= 98.0% | PASS |
| `page_16_aspect_ratio` | Page 16: Aspect Ratio (`aspect-square`, `aspect-video`, `aspect-4/3`, `aspect-[3/2]`, `aspect-auto`) | `480x320` | **99.34%** | 98.92% | 0.183 | >= 99.0% | PASS |
| `page_17_columns` | Page 17: Columns (`columns-3 gap-3` masonry + `columns-[140px] gap-2` responsive auto-count) | `480x320` | **99.32%** | 99.10% | 0.173 | >= 98.5% | PASS |
| `page_18_column_breaks` | Page 18: Column Breaks (`break-after-column`, `break-before-column`, `break-inside-avoid-column`) | `480x320` | **99.14%** | 83.83% | 0.363 | >= 98.5% | PASS |
| `page_19_box_decoration` | Page 19: Box Decoration Break (`box-decoration-clone` vs `box-decoration-slice`) | `480x320` | **97.73%** | 89.92% | 0.944 | >= 97.5% | PASS |
| `page_20_box_display_visibility` | Page 20: Box Sizing, Display & Visibility (`box-border`, `box-content`, `block`, `inline-block`, `hidden`, `invisible`) | `480x320` | **99.38%** | 92.95% | 0.166 | >= 99.0% | PASS |
| `page_21_float_clear_isolation` | Page 21: Float, Clear & Isolation (`float-left`, `float-right`, `clear-both`, `isolate`, `isolation-auto`) | `480x320` | **98.71%** | 87.93% | 0.350 | >= 98.5% | PASS |
| `page_22_object_fit_position` | Page 22: Object Fit & Object Position (`object-contain/cover/fill/none/scale-down`, `object-top-left/center/bottom-right`) | `480x320` | **99.54%** | 98.40% | 0.114 | >= 98.5% | PASS |
| `page_23_overflow_position_z` | Page 23: Overflow, Fractional Position & Negative Z (`overflow-visible/clip/x-hidden`, `top-1/2 left-1/2`, `-z-10`) | `480x320` | **98.68%** | 96.90% | 0.326 | >= 98.5% | PASS |
| `page_24_flex_wrap_order_basis` | Page 24: Flex Wrap, Reverse Axes, Basis & Order (`flex-wrap/wrap-reverse`, `flex-row/col-reverse`, `basis-*`, `order-*`) | `480x320` | **98.62%** | 97.33% | 0.287 | >= 98.5% | PASS |
| `page_25_flex_grow_shrink_align` | Page 25: Flex Grow, Shrink & Alignment (`flex-auto/initial/none`, `grow-*`, `shrink-*`, `justify-around/evenly`, `content-*`, `self-*`) | `480x320` | **98.57%** | 97.56% | 0.349 | >= 98.5% | PASS |
| `page_26_grid_spans_rows_flow` | Page 26: 2D Grid Spans, Rows & Dense Flow (`grid-cols-4 grid-rows-3`, `col-span-*`, `col-start/end`, `row-span-2`, `grid-flow-dense`, `auto-rows-[48px]`) | `480x320` | **99.48%** | 98.92% | 0.107 | >= 98.5% | PASS |
| `page_27_place_alignment` | Page 27: 2D Alignment & Place Shorthands (`justify-items-*`, `justify-self-*`, `place-content-*`, `place-items-*`, `place-self-*`) | `480x320` | **98.91%** | 98.26% | 0.228 | >= 98.5% | PASS |
| `page_28_sizing_spacing_logical` | Page 28: Logical Sizing, Container Stops, Logical Spacing & Negative Margins | `480x320` | **98.62%** | 96.88% | 0.292 | >= 98.5% | PASS |
| `page_29_font_style_tracking_transform` | Page 29: Font Family, Style, Weight, Stretch, Tracking, Transform & Tabular Nums | `480x320` | **98.08%** | 95.49% | 0.519 | >= 97.5% | PASS |
| `page_30_text_decoration` | Page 30: Text Decoration Line, Color, Style, Thickness & Underline Offset | `480x320` | **98.06%** | 96.09% | 0.538 | >= 97.5% | PASS |
| `page_31_clamp_whitespace_wrap` | Page 31: Line Clamp, Truncate, Overflow, Whitespace, Word Break & Tab Size | `480x320` | **97.52%** | 93.71% | 0.469 | >= 97.5% | PASS |
| `page_32_lists_indent_align` | Page 32: Lists, Text Indent, Vertical Align, Content & Hyphens | `480x320` | **98.44%** | 96.04% | 0.363 | >= 97.5% | PASS |
| `page_33_bg_linear_gradients` | Page 33: Linear Gradients, Color Stops & Background Clip | `480x320` | **98.93%** | 78.41% | 0.424 | >= 98.5% | PASS |
| `page_34_bg_radial_conic_size_pos` | Page 34: Radial & Conic Gradients, Size, Position, Repeat & Origin | `480x320` | **99.29%** | 79.91% | 0.317 | >= 98.0% | PASS |
| `page_35_border_styles_logical` | Page 35: Border Styles, Per-Side Colors, Logical Borders & Styled Dividers | `480x320` | **98.84%** | 97.26% | 0.413 | >= 98.5% | PASS |
| `page_36_outlines` | Page 36: Outlines (Widths, Styles, Colors, Offsets & Zero Layout Shift) | `480x320` | **98.89%** | 96.86% | 0.303 | >= 98.5% | PASS |
| `page_37_shadows_inset_rings` | Page 37: Box Shadows, Colored Shadows, Inset Shadows & Inset Rings | `480x320` | **99.16%** | 86.82% | 0.333 | >= 98.5% | PASS |
| `page_38_text_shadow_opacity` | Page 38: Text Shadows & Subtree Opacity Compositing | `480x320` | **98.53%** | 78.26% | 0.439 | >= 97.5% | PASS |
| `page_39_blend_modes` | Page 39: Background Blend Modes & Mix Blend Modes (Isolate) | `480x320` | **99.31%** | 87.31% | 0.211 | >= 98.0% | PASS |
| `page_40_masks` | Page 40: CSS Masking (Edge/Linear/Radial/Conic, Luminance, Clip, Size & Repeat) | `480x320` | **99.01%** | 69.77% | 0.512 | >= 98.0% | PASS |
| `page_41_filters_color_matrix` | Page 41: Element Color Filters (Brightness, Contrast, Grayscale, Hue-Rotate, Invert, Saturate & Sepia) | `480x320` | **99.36%** | 77.11% | 0.267 | >= 98.5% | PASS |
| `page_42_filters_blur_drop_shadow` | Page 42: Gaussian Blur & Shape-Following Drop Shadows (Colored + Silhouette) | `480x320` | **99.06%** | 83.74% | 0.584 | >= 98.5% | PASS |
| `page_43_backdrop_filters_glass` | Page 43: Backdrop Filters & Frosted Glass (Blur, Matrix, Opacity & Saturated Glass) | `480x320` | **99.27%** | 51.76% | 0.475 | >= 98.0% | PASS |
| `page_44_tables` | Page 44: Tables (Fixed/Auto Layout, Collapse/Separate Borders, Border Spacing & Captions) | `480x320` | **98.86%** | 93.97% | 0.376 | >= 98.5% | PASS |
| `page_45_transforms_2d` | Page 45: 2D Transforms (Translate, Rotate, Scale, Skew, Origins & Composition) | `480x320` | **99.39%** | 97.57% | 0.121 | >= 98.5% | PASS |
| `page_46_transforms_3d_zoom` | Page 46: 3D Perspective, Rotate-X/Y, Backface Culling & CSS Zoom | `480x320` | **98.75%** | 96.50% | 0.330 | >= 98.0% | PASS |
| `page_47_animations_transitions` | Page 47: Keyframe Animations (Spin/Pulse/Ping/Bounce) & Cubic-Bezier Transitions | `480x320` | **98.90%** | 88.38% | 0.378 | >= 98.5% | PASS |
| `page_48_svg_fill_stroke` | Page 48: SVG Fill, Stroke Color & Stroke Width | `480x320` | **99.01%** | 96.52% | 0.242 | >= 98.5% | PASS |
| `page_49_accessibility_sr_only` | Page 49: Accessibility (sr-only, not-sr-only, sm:not-sr-only & forced-color-adjust) | `480x320` | **98.76%** | 96.52% | 0.277 | >= 98.5% | PASS |
| `page_50_interactivity_controls` | Page 50: Interactivity Controls (accent, appearance, caret, scheme, field-sizing, resize & select) | `480x320` | **98.84%** | 96.38% | 0.337 | >= 98.5% | PASS |
| `page_51_interactivity_scroll_snap` | Page 51: Interactivity Scroll & Snap (scroll-smooth, scrollbar-*, scroll-m/p-* & snap-*) | `480x320` | **99.37%** | 97.28% | 0.155 | >= 98.5% | PASS |
| `page_52_interactivity_cursor_pointer` | Page 52: Interactivity Cursor, Pointer Events, Touch Action & Will Change | `480x320` | **98.84%** | 86.07% | 0.407 | >= 98.5% | PASS |
| `page_53_kitchen_sink_stress` | Page 53: Cross-Section Kitchen-Sink Stress (All 15 Sections Combined) | `480x320` | **98.76%** | 56.76% | 0.622 | >= 98.5% | PASS |
| `page_54_structural_nth_child_star` | Page 54: Structural Pseudo-Classes, `nth-*`, `not-*`, Direct-Child `*:*` & Descendant `**:*` | `480x320` | **98.81%** | 96.68% | 0.248 | >= 98.5% | PASS |
| `page_55_group_peer_relational` | Page 55: `group` / Named `group/<name>`, `peer` / Named `peer/<name>`, `has-*` & `in-*` | `480x320` | **98.84%** | 97.22% | 0.208 | >= 98.5% | PASS |
| `page_56_native_tw_ergonomics` | Page 56: Native Iced `.tw(...)` Ergonomics (`button`, `text`, `container`, `checkbox`, `text_input`) | `480x320` | **98.77%** | 96.29% | 0.277 | >= 98.5% | PASS |
| `page_57_pseudo_elements` | Page 57: Pseudo-Elements (`before:`, `after:`, `placeholder:`, `marker:`, `selection:`, `first-line:`, `first-letter:`) | `480x320` | **98.86%** | 97.03% | 0.258 | >= 98.5% | PASS |
| `page_58_aria_data_form_states` | Page 58: ARIA, Data Attributes, Group/Peer Combinators & Form States | `480x320` | **98.65%** | 96.91% | 0.234 | >= 98.5% | PASS |
| `page_59_rtl_ltr_media_prefs` | Page 59: RTL/LTR Directionality, Logical Flipping & Media Preferences | `480x320` | **98.89%** | 97.51% | 0.204 | >= 98.5% | PASS |
| `page_60_responsive_max_arbitrary_container` | Page 60: Max-Width, Ranges, Arbitrary Viewport & `@container` / Named Queries | `480x320` | **98.85%** | 97.68% | 0.204 | >= 98.5% | PASS |
| `page_61_scoped_dark_mode` | Page 61: Complete Scoped Dark Mode (Light Root / `data-theme="dark"` Panel / Light Island) | `480x320` | **98.78%** | 89.41% | 0.301 | >= 98.5% | PASS |
| `page_62_theme_variables` | Page 62: Theme Variables (`@theme` / `IssTheme` / Live `(--*)`, `(--*)/alpha`, `var(--*, fallback)`, `dark:bg-(--*)`) | `480x320` | **99.04%** | 87.45% | 0.466 | >= 98.5% | PASS |

**Overall Mean Parity:** `98.92%` (tolerance match) / `91.86%` (exact 0-diff match) / `0.342` RGB MAE across all 63 fixture runs (Pages 1-62).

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

- [x] `padding` (`page_01_spacing`) - **100.00%** (DONE)
- [x] `margin` (`page_07_margins`) - **99.82%** (DONE)
- [x] `width` (`page_02_sizing`) - **100.00%** (DONE)
- [x] `min-width` (`page_02_sizing`) - **100.00%** (DONE)
- [x] `max-width` (`page_02_sizing`) - **100.00%** (DONE)
- [x] `height` (`page_02_sizing`) - **100.00%** (DONE)
- [x] `min-height` (`page_02_sizing`) - **100.00%** (DONE)
- [x] `max-height` (`page_02_sizing`) - **100.00%** (DONE)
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
- [x] `list-style-image` (`page_32_lists_indent_align`) - **98.43%** (DONE)
- [x] `list-style-position` (`page_32_lists_indent_align`) - **98.43%** (DONE)
- [x] `list-style-type` (`page_32_lists_indent_align`) - **98.43%** (DONE)
- [x] `text-align` (`page_08_typography`) - **97.63%** (DONE)
- [x] `color` (`page_08_typography`) - **97.63%** (DONE)
- [x] `text-decoration-line` (`page_30_text_decoration`) - **98.06%** (DONE)
- [x] `text-decoration-color` (`page_30_text_decoration`) - **98.06%** (DONE)
- [x] `text-decoration-style` (`page_30_text_decoration`) - **98.06%** (DONE)
- [x] `text-decoration-thickness` (`page_30_text_decoration`) - **98.06%** (DONE)
- [x] `text-underline-offset` (`page_30_text_decoration`) - **98.06%** (DONE)
- [x] `text-transform` (`page_29_font_style_tracking_transform`) - **98.08%** (DONE)
- [x] `text-overflow` (`page_31_clamp_whitespace_wrap`) - **97.52%** (DONE)
- [x] `text-wrap` (`page_31_clamp_whitespace_wrap`) - **97.52%** (DONE)
- [x] `text-indent` (`page_32_lists_indent_align`) - **98.43%** (DONE)
- [x] `tab-size` (`page_31_clamp_whitespace_wrap`) - **97.52%** (DONE)
- [x] `vertical-align` (`page_32_lists_indent_align`) - **98.43%** (DONE)
- [x] `white-space` (`page_31_clamp_whitespace_wrap`) - **97.52%** (DONE)
- [x] `word-break` (`page_31_clamp_whitespace_wrap`) - **97.52%** (DONE)
- [x] `overflow-wrap` (`page_31_clamp_whitespace_wrap`) - **97.52%** (DONE)
- [x] `hyphens` (`page_32_lists_indent_align`) - **98.43%** (DONE)
- [x] `content` (`page_32_lists_indent_align`) - **98.43%** (DONE)

## Tailwind CSS v4 Backgrounds Docs Sidebar Progress (8/8 DONE)

- [x] `background-attachment` (`page_33_bg_linear_gradients`) - **98.93%** (DONE)
- [x] `background-clip` (`page_33_bg_linear_gradients`) - **98.93%** (DONE)
- [x] `background-color` (`page_04_backgrounds_colors`) - **100.00%** (DONE)
- [x] `background-image` (`page_33_bg_linear_gradients`) - **98.93%** (DONE)
- [x] `background-origin` (`page_34_bg_radial_conic_size_pos`) - **99.29%** (DONE)
- [x] `background-position` (`page_34_bg_radial_conic_size_pos`) - **99.29%** (DONE)
- [x] `background-repeat` (`page_34_bg_radial_conic_size_pos`) - **99.29%** (DONE)
- [x] `background-size` (`page_34_bg_radial_conic_size_pos`) - **99.29%** (DONE)

## Tailwind CSS v4 Borders Docs Sidebar Progress (8/8 DONE)

- [x] `border-radius` (`page_35_border_styles_logical`) - **98.84%** (DONE)
- [x] `border-width` (`page_35_border_styles_logical`) - **98.84%** (DONE)
- [x] `border-color` (`page_35_border_styles_logical`) - **98.84%** (DONE)
- [x] `border-style` (`page_35_border_styles_logical`) - **98.84%** (DONE)
- [x] `outline-width` (`page_36_outlines`) - **98.89%** (DONE)
- [x] `outline-color` (`page_36_outlines`) - **98.89%** (DONE)
- [x] `outline-style` (`page_36_outlines`) - **98.89%** (DONE)
- [x] `outline-offset` (`page_36_outlines`) - **98.89%** (DONE)

## Tailwind CSS v4 Effects Docs Sidebar Progress (14/14 DONE)

- [x] `box-shadow` (`page_37_shadows_inset_rings`) - **99.16%** (DONE)
- [x] `text-shadow` (`page_38_text_shadow_opacity`) - **98.53%** (DONE)
- [x] `opacity` (`page_38_text_shadow_opacity`) - **98.53%** (DONE)
- [x] `mix-blend-mode` (`page_39_blend_modes`) - **99.31%** (DONE)
- [x] `background-blend-mode` (`page_39_blend_modes`) - **99.31%** (DONE)
- [x] `mask-clip` (`page_40_masks`) - **99.01%** (DONE)
- [x] `mask-composite` (`page_40_masks`) - **99.01%** (DONE)
- [x] `mask-image` (`page_40_masks`) - **99.01%** (DONE)
- [x] `mask-mode` (`page_40_masks`) - **99.01%** (DONE)
- [x] `mask-origin` (`page_40_masks`) - **99.01%** (DONE)
- [x] `mask-position` (`page_40_masks`) - **99.01%** (DONE)
- [x] `mask-repeat` (`page_40_masks`) - **99.01%** (DONE)
- [x] `mask-size` (`page_40_masks`) - **99.01%** (DONE)
- [x] `mask-type` (`page_40_masks`) - **99.01%** (DONE)

## Tailwind CSS v4 Filters Docs Sidebar Progress (20/20 DONE)

- [x] `filter` (`page_42_filters_blur_drop_shadow`) - **99.06%** (DONE)
- [x] `blur` (`page_42_filters_blur_drop_shadow`) - **99.06%** (DONE)
- [x] `brightness` (`page_41_filters_color_matrix`) - **99.36%** (DONE)
- [x] `contrast` (`page_41_filters_color_matrix`) - **99.36%** (DONE)
- [x] `drop-shadow` (`page_42_filters_blur_drop_shadow`) - **99.06%** (DONE)
- [x] `grayscale` (`page_41_filters_color_matrix`) - **99.36%** (DONE)
- [x] `hue-rotate` (`page_41_filters_color_matrix`) - **99.36%** (DONE)
- [x] `invert` (`page_41_filters_color_matrix`) - **99.36%** (DONE)
- [x] `saturate` (`page_41_filters_color_matrix`) - **99.36%** (DONE)
- [x] `sepia` (`page_41_filters_color_matrix`) - **99.36%** (DONE)
- [x] `backdrop-filter` (`page_43_backdrop_filters_glass`) - **99.27%** (DONE)
- [x] `backdrop-blur` (`page_43_backdrop_filters_glass`) - **99.27%** (DONE)
- [x] `backdrop-brightness` (`page_43_backdrop_filters_glass`) - **99.27%** (DONE)
- [x] `backdrop-contrast` (`page_43_backdrop_filters_glass`) - **99.27%** (DONE)
- [x] `backdrop-grayscale` (`page_43_backdrop_filters_glass`) - **99.27%** (DONE)
- [x] `backdrop-hue-rotate` (`page_43_backdrop_filters_glass`) - **99.27%** (DONE)
- [x] `backdrop-invert` (`page_43_backdrop_filters_glass`) - **99.27%** (DONE)
- [x] `backdrop-opacity` (`page_43_backdrop_filters_glass`) - **99.27%** (DONE)
- [x] `backdrop-saturate` (`page_43_backdrop_filters_glass`) - **99.27%** (DONE)
- [x] `backdrop-sepia` (`page_43_backdrop_filters_glass`) - **99.27%** (DONE)

## Tailwind CSS v4 Tables Docs Sidebar Progress (4/4 DONE)

- [x] `border-collapse` (`page_44_tables`) - **98.86%** (DONE)
- [x] `border-spacing` (`page_44_tables`) - **98.86%** (DONE)
- [x] `table-layout` (`page_44_tables`) - **98.86%** (DONE)
- [x] `caption-side` (`page_44_tables`) - **98.86%** (DONE)

## Tailwind CSS v4 Transitions & Animation Docs Sidebar Progress (6/6 DONE)

- [x] `transition-property` (`page_47_animations_transitions`) - **98.90%** (DONE)
- [x] `transition-behavior` (`page_47_animations_transitions`) - **98.90%** (DONE)
- [x] `transition-duration` (`page_47_animations_transitions`) - **98.90%** (DONE)
- [x] `transition-timing-function` (`page_47_animations_transitions`) - **98.90%** (DONE)
- [x] `transition-delay` (`page_47_animations_transitions`) - **98.90%** (DONE)
- [x] `animation` (`page_47_animations_transitions`) - **98.90%** (DONE)

## Tailwind CSS v4 Transforms Docs Sidebar Progress (11/11 DONE)

- [x] `backface-visibility` (`page_46_transforms_3d_zoom`) - **98.75%** (DONE)
- [x] `perspective` (`page_46_transforms_3d_zoom`) - **98.75%** (DONE)
- [x] `perspective-origin` (`page_46_transforms_3d_zoom`) - **98.75%** (DONE)
- [x] `rotate` (`page_45_transforms_2d`) - **99.39%** (DONE)
- [x] `scale` (`page_45_transforms_2d`) - **99.39%** (DONE)
- [x] `skew` (`page_45_transforms_2d`) - **99.39%** (DONE)
- [x] `transform` (`page_45_transforms_2d`) - **99.39%** (DONE)
- [x] `transform-origin` (`page_45_transforms_2d`) - **99.39%** (DONE)
- [x] `transform-style` (`page_46_transforms_3d_zoom`) - **98.75%** (DONE)
- [x] `translate` (`page_45_transforms_2d`) - **99.39%** (DONE)
- [x] `zoom` (`page_46_transforms_3d_zoom`) - **98.75%** (DONE)

## Tailwind CSS v4 Interactivity Docs Sidebar Progress (20/20 DONE)

- [x] `accent-color` (`page_50_interactivity_controls`) - **98.84%** (DONE)
- [x] `appearance` (`page_50_interactivity_controls`) - **98.84%** (DONE)
- [x] `caret-color` (`page_50_interactivity_controls`) - **98.84%** (DONE)
- [x] `color-scheme` (`page_50_interactivity_controls`) - **98.84%** (DONE)
- [x] `cursor` (`page_52_interactivity_cursor_pointer`) - **98.84%** (DONE)
- [x] `field-sizing` (`page_50_interactivity_controls`) - **98.84%** (DONE)
- [x] `pointer-events` (`page_52_interactivity_cursor_pointer`) - **98.84%** (DONE)
- [x] `resize` (`page_50_interactivity_controls`) - **98.84%** (DONE)
- [x] `scroll-behavior` (`page_51_interactivity_scroll_snap`) - **99.37%** (DONE)
- [x] `scrollbar-color` (`page_51_interactivity_scroll_snap`) - **99.37%** (DONE)
- [x] `scrollbar-width` (`page_51_interactivity_scroll_snap`) - **99.37%** (DONE)
- [x] `scrollbar-gutter` (`page_51_interactivity_scroll_snap`) - **99.37%** (DONE)
- [x] `scroll-margin` (`page_51_interactivity_scroll_snap`) - **99.37%** (DONE)
- [x] `scroll-padding` (`page_51_interactivity_scroll_snap`) - **99.37%** (DONE)
- [x] `scroll-snap-align` (`page_51_interactivity_scroll_snap`) - **99.37%** (DONE)
- [x] `scroll-snap-stop` (`page_51_interactivity_scroll_snap`) - **99.37%** (DONE)
- [x] `scroll-snap-type` (`page_51_interactivity_scroll_snap`) - **99.37%** (DONE)
- [x] `touch-action` (`page_52_interactivity_cursor_pointer`) - **98.84%** (DONE)
- [x] `user-select` (`page_50_interactivity_controls`) - **98.84%** (DONE)
- [x] `will-change` (`page_52_interactivity_cursor_pointer`) - **98.84%** (DONE)

## Tailwind CSS v4 SVG Docs Sidebar Progress (3/3 DONE)

- [x] `fill` (`page_48_svg_fill_stroke`) - **99.01%** (DONE)
- [x] `stroke` (`page_48_svg_fill_stroke`) - **99.01%** (DONE)
- [x] `stroke-width` (`page_48_svg_fill_stroke`) - **99.01%** (DONE)

## Tailwind CSS v4 Accessibility Docs Sidebar Progress (1/1 DONE + `sr-only`)

- [x] `forced-color-adjust` (`page_49_accessibility_sr_only`) - **98.76%** (DONE)
- [x] `sr-only / not-sr-only` (`page_49_accessibility_sr_only`) - **98.76%** (DONE)

## Cross-Section Kitchen-Sink Stress Verification

- [x] All 15 sections combined (`page_53_kitchen_sink_stress`) - **98.76%** (DONE)

## Tailwind CSS v4 Core Concepts & Native `.tw(...)` Ergonomics (Milestones 17-20)

- [x] Structural pseudo-classes (`first`, `last`, `only`, `odd`, `even`, `*-of-type`, `nth-*`, `nth-last-*`, `empty`), `not-*`, direct-child `*:*`, and all-descendant `**:*` (`page_54_structural_nth_child_star`) - **98.81%** (DONE)
- [x] `group` / named `group/<name>` isolation, `peer` / named `peer/<name>` sibling propagation, `has-*`, and `in-*` (`page_55_group_peer_relational`) - **98.84%** (DONE)
- [x] First-class native Iced `.tw(...)` widget ergonomics on `button`, `text`, `text_input`, `checkbox`, `container`, `scrollable`, `svg`, and `Element` (`page_56_native_tw_ergonomics`) - **98.77%** (DONE)
- [x] Real rendered pseudo-elements: `before:`, `after:` (automatic Tailwind v4 default `content: ""`, in-flow prefixes/badges + rounded-clipped absolute overlays), `placeholder:`, `marker:`, `selection:`, `first-line:`, `first-letter:` (including `float-left` drop-caps), plus `file:` and `backdrop:` (`page_57_pseudo_elements`) - **98.86%** (DONE)
- [x] Complete form states (`focus-within`, `checked`, `indeterminate`, `default`, `required`, `valid`, `invalid`, `in-range`, `out-of-range`, `placeholder-shown`, `autofill`, `read-only`, `open`, `inert`, `visited`, `target`, `enabled`), strict `aria-*="true"` + arbitrary `aria-[...]:*`, bare `data-<name>:*` + bracketed `data-[...]:*`, and `group`/`peer`/`in`/`not-in`/`has`/`not` ARIA/data combinators (`page_58_aria_data_form_states`) - **98.65%** (DONE)
- [x] `rtl:`/`ltr:` directionality with idempotent W3C logical flipping (`ps`/`pe`, `ms`/`me`, `start`/`end`, `text-start`/`text-end`, `rounded-s`/`e`/`ss`/`se`/`es`/`ee`, `border-s`/`e`, `scroll-ms`/`me`/`ps`/`pe`, `flex-row`, `float-start`/`end`, `clear-start`/`end`) plus media preferences (`motion-safe`/`reduce`, `contrast-more`/`less`, `forced-colors`, `portrait`/`landscape`, `print`, `noscript`, `starting`) (`page_59_rtl_ltr_media_prefs`) - **98.89%** (DONE)
- [x] Max-width viewport breakpoints (`max-sm:`..`max-2xl:`, strict `<`), ranges (`sm:max-lg:`, `md:max-xl:`), arbitrary viewport breakpoints (`min-[...]:`, `max-[...]:`), and first-class Tailwind v4 container queries (`@container`, `@container/<name>`, `@container-normal`, `@3xs:`..`@7xl:`, `@max-3xs:`..`@max-7xl:`, `@min-[...]:`, `@max-[...]:`, named `@sm/<name>:`) with a zero-`unsafe` Iced layout-time `ContainerQueryStack` engine (`page_60_responsive_max_arbitrary_container`) - **98.85%** (DONE + M19.opt audited)
- [x] Complete Scoped Dark Mode (`IssThemeMode::{System, Class, DataAttribute}`, `dark_scope` / `light_scope` / `theme_scope`, `.dark` / `data-theme="dark"` / custom `data-<name>="<value>"` with light root -> dark panel -> light island nesting across `tw!()`, typed builders, CSS emission, and Iced runtime) (`page_61_scoped_dark_mode`) - **98.78%** (DONE + M19.opt audited)
- [x] Tailwind CSS v4 Theme Variables (`IssTheme` registry covering `--color-*`, `--spacing`, `--spacing-*`, `--radius-*`, `--font-*`, `--text-*`, `--shadow-*`, `--ease-*`, `--breakpoint-*`, `--container-*`, `theme!()`, `from_css_vars()`, `merge()`, `to_css_vars()`, live `(--var)` / `(--var)/alpha` / `[var(--var, fallback)]` / nested `var(--a, var(--b, fallback))` across colors, gradients, spacing, sizing, radii, borders, fonts, and typography, plus scoped `theme_provider(theme, child)` and `IssViewport::with_theme_tokens`) (`page_62_theme_variables`) - **99.04%** (DONE + M20.opt audited)
