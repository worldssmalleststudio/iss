//! Backgrounds, borders, outlines, effects, filters, tables, and transforms tests.

use crate::*;

    #[test]
    fn milestone9_backgrounds_borders_outlines_and_variants() {
        // Section 6: linear, radial, conic gradients, interp, stops, clip/origin/pos/repeat/size
        let g = parse_classes(
            "bg-linear-45/oklch from-rose-500 from-15% via-amber-400 via-55% to-sky-500 to-95% \
             bg-clip-content bg-origin-border bg-top-left bg-repeat-x bg-size-[32px_32px] bg-local",
        )
        .unwrap();
        let g_css = g.to_inline_css();
        assert!(g_css.contains("linear-gradient(45deg in oklch"));
        assert!(g_css.contains("background-clip: content-box"));
        assert!(g_css.contains("background-origin: border-box"));
        assert!(g_css.contains("background-size: 32px 32px"));
        assert!(g_css.contains("background-repeat: repeat-x"));
        assert!(g_css.contains("background-attachment: local"));
        let g_layer = g.compute_default().surface.background_layers.iter().next().cloned().expect("gradient layer");
        assert_eq!(g_layer.clip, BgClip::Content);
        assert_eq!(g_layer.origin, BgOrigin::Border);
        assert_eq!(g_layer.repeat, BgRepeat::RepeatX);
        assert_eq!(g_layer.attachment, BgAttachment::Local);
        assert_eq!(g_layer.size, BgSize::Custom(BgSizeDim::Px(32.0), BgSizeDim::Px(32.0)));
        match g_layer.source {
            crate::values::PaintImage::Gradient(grad) => {
                assert_eq!(grad.interp, GradientInterp::Oklch);
                let cols: Vec<IssColor> = grad.stops.iter().map(|s| s.color).collect();
                assert_eq!(cols, vec![palette::ROSE_500, palette::AMBER_400, palette::SKY_500]);
            }
            other => panic!("expected gradient, got {other:?}"),
        }

        // Radial & conic + negative angles + via-none variant
        let rad = parse_classes("bg-radial-[at_25%_25%] from-white to-indigo-900").unwrap();
        assert!(rad.to_inline_css().contains("radial-gradient("));
        assert!(rad.to_inline_css().contains("at 25% 25%"));

        let conic = parse_classes("-bg-conic-90 from-emerald-400 via-sky-500 to-emerald-400 dark:via-none").unwrap();
        assert!(conic.to_inline_css().contains("-90deg"));
        let stop_count = |spec: &IssStyle| -> usize {
            match &spec.compute_default().surface.background_layers.iter().next().unwrap().source {
                crate::values::PaintImage::Gradient(grad) => grad.stops.len(),
                _ => 0,
            }
        };
        assert_eq!(stop_count(&conic.resolve(800.0, false)), 3);
        assert_eq!(stop_count(&conic.resolve(800.0, true)), 2);

        // Section 7: logical radii/widths, per-side border colors, border styles, outlines
        let b = parse_classes(
            "rounded-4xl rounded-s-lg border-s-4 border-e-2 border-t-rose-500 border-b-sky-500 \
             border-double outline-2 outline-dashed outline-amber-400 -outline-offset-2 \
             divide-y-2 divide-dotted divide-zinc-700",
        )
        .unwrap();
        let bref = b.as_style_ref();
        assert_eq!(bref.authored_border_radius().as_authored_raw(), [8.0, 32.0, 32.0, 8.0]);
        assert_eq!(bref.effective_border_widths(), [0.0, 2.0, 0.0, 4.0]);
        assert_eq!(bref.border_style(), Some(BorderStyle::Double));
        assert_eq!(bref.divide_style(), Some(BorderStyle::Dotted));
        let ol = bref.resolved_outline().expect("outline must resolve");
        assert_eq!(ol.width_px, 2.0);
        assert_eq!(ol.style, OutlineStyle::Dashed);
        assert_eq!(ol.color, palette::AMBER_400);
        assert_eq!(ol.offset_px, -2.0);
        let b_css = b.to_inline_css();
        assert!(b_css.contains("border-style: double"));
        assert!(b_css.contains("outline-width: 2px"));
        assert!(b_css.contains("outline-style: dashed"));
        assert!(b_css.contains("outline-offset: -2px"));

        // border-none and border-hidden collapse effective border widths to 0
        let bnone = parse_classes("border-4 border-none").unwrap();
        assert_eq!(bnone.as_style_ref().effective_border_widths(), [0.0; 4]);
        let bhidden = parse_classes("border-4 border-hidden").unwrap();
        assert_eq!(bhidden.as_style_ref().effective_border_widths(), [0.0; 4]);

        // Zero effects overhead for plain styles
        let plain = parse_classes("p-4 bg-zinc-900 border border-zinc-700 rounded-xl").unwrap();
        assert!(plain.compute_default().effects.is_none());
        assert_eq!(plain.as_style_ref().features(), FeatureFlags::NONE);
    }

    #[test]
    fn milestone9_opt_tailwind_v4_discrepancy_audit_and_memory_budgets() {
        const {
            assert!(core::mem::size_of::<TwStyle>() == 8);
            assert!(!core::mem::needs_drop::<StaticStyleSpec>());
            assert!(core::mem::size_of::<IssStyle>() <= 192);
        }

        // 1. `from-*` without `to-*` fades to transparent (Tailwind CSS v4)
        let from_only = parse_classes("bg-linear-to-r from-indigo-500").unwrap();
        let from_only_css = from_only.to_inline_css();
        let expected_from_only = format!(
            "linear-gradient(to right in oklab, {}, {})",
            palette::INDIGO_500.to_css(),
            IssColor::TRANSPARENT.to_css()
        );
        assert!(
            from_only_css.contains(&expected_from_only),
            "unexpected from-only CSS: {from_only_css}"
        );

        // 2. Polar hue interpolation modifiers: /increasing, /decreasing, /longer, /shorter
        let conic_dec = parse_classes("bg-conic/decreasing from-violet-700 via-lime-300 to-violet-700").unwrap();
        assert!(conic_dec.to_inline_css().contains("in oklch decreasing hue"));
        let lin_inc = parse_classes("bg-linear-to-r/increasing from-blue-500 to-yellow-400").unwrap();
        assert!(lin_inc.to_inline_css().contains("in oklch increasing hue"));
        let typed_inc = IssStyle::new().bg_linear_to_r().bg_interp_increasing().from_color(palette::BLUE_500).to_color(palette::YELLOW_400);
        assert_eq!(lin_inc, typed_inc);

        // 3. `bg-[position:...]` and `bg-position-[...]`, `bg-[length:...]` and `bg-size-[...]`
        let pos_typed = parse_classes("bg-[position:12px_24px]").unwrap();
        let pos_v4 = parse_classes("bg-position-[12px_24px]").unwrap();
        assert_eq!(pos_typed, pos_v4);
        assert!(pos_typed.to_inline_css().contains("background-position: 12px 24px"));
        let len_typed = parse_classes("bg-[length:24px_16px]").unwrap();
        let len_v4 = parse_classes("bg-size-[24px_16px]").unwrap();
        assert_eq!(len_typed, len_v4);
        assert!(len_typed.to_inline_css().contains("background-size: 24px 16px"));
        // Remote URLs are intentionally rejected in v0.4 (no network image fetches)
        assert!(parse_classes("bg-[url('https://example.com/bg.png')]").is_err());

        // 4. `outline-hidden` vs `outline-none` (Tailwind v4: outline-style: none, preserving explicit offset)
        let oh = parse_classes("outline-hidden outline-offset-4").unwrap();
        let oh_css = oh.to_inline_css();
        assert!(oh_css.contains("outline-style: none"));
        assert!(oh_css.contains("outline-offset: 4px"));
        assert!(oh.as_style_ref().resolved_outline().is_none());

        // 5. `bg-clip-text` sets both HAS_BG_EFFECTS and HAS_EXTENDED_TYPOGRAPHY
        let clip_text = parse_classes("bg-linear-to-r from-pink-500 to-violet-500 bg-clip-text text-transparent").unwrap();
        assert!(clip_text.as_style_ref().features().contains(FeatureFlags::HAS_BG_EFFECTS));
        assert!(clip_text.as_style_ref().features().contains(FeatureFlags::HAS_EXTENDED_TYPOGRAPHY));
        assert!(clip_text.to_inline_css().contains("background-clip: text"));

        // 6. Local `bg-[url(...)]` parses cleanly and dark:bg-none clears it
        let bg_url = parse_classes("bg-[url('/img/hero.png')] dark:bg-none").unwrap();
        assert!(bg_url.to_inline_css().contains("background-image: url('/img/hero.png')"));
        let bg_url_dark = bg_url.resolve(800.0, true);
        assert!(bg_url_dark.compute_default().surface.background_layers.is_empty());
        assert!(bg_url_dark.to_inline_css().contains("background-image: none"));

        // 7. `mix()` preserves `via-none` clearing and uniform border-color clearing per-side colors
        let base_grad = parse_classes("bg-linear-to-r from-rose-500 via-amber-400 to-sky-500").unwrap();
        let cleared = base_grad.mix(IssStyle::new().via_none());
        match &cleared.compute_default().surface.background_layers.iter().next().unwrap().source {
            crate::values::PaintImage::Gradient(grad) => assert_eq!(grad.stops.len(), 2),
            other => panic!("expected gradient, got {other:?}"),
        }
        let side_border = parse_classes("border-2 border-t-rose-500 border-b-sky-500").unwrap();
        let uniform_override = side_border.mix(IssStyle::new().border_color(palette::EMERALD_500));
        assert_eq!(uniform_override.as_style_ref().border_color(), Some(palette::EMERALD_500));
        assert_eq!(uniform_override.compute_default().surface.border_colors, Sides::splat(palette::EMERALD_500));

        // 8. Responsive + dark variant overlays & resets across #90..#105
        let var_style = parse_classes(
            "bg-linear-to-r from-indigo-500 via-sky-500 to-emerald-500 \
             dark:bg-none sm:bg-linear-to-b md:via-none \
             border-2 border-dashed border-t-rose-500 dark:border-solid dark:border-emerald-400 \
             outline-2 outline-sky-500 dark:outline-none",
        )
        .unwrap();
        let light_base = var_style.resolve(400.0, false);
        assert!(!light_base.compute_default().surface.background_layers.is_empty());
        assert_eq!(light_base.as_style_ref().border_style(), Some(BorderStyle::Dashed));
        assert!(light_base.as_style_ref().resolved_outline().is_some());

        let light_md = var_style.resolve(800.0, false);
        assert!(light_md.to_inline_css().contains("to bottom"));
        match &light_md.compute_default().surface.background_layers.iter().next().unwrap().source {
            crate::values::PaintImage::Gradient(grad) => assert_eq!(grad.stops.len(), 2),
            other => panic!("expected gradient, got {other:?}"),
        }

        let dark_base = var_style.resolve(400.0, true);
        assert!(dark_base.compute_default().surface.background_layers.is_empty());
        assert_eq!(dark_base.as_style_ref().border_style(), Some(BorderStyle::Solid));
        assert_eq!(dark_base.as_style_ref().border_color(), Some(palette::EMERALD_400));
        assert_eq!(dark_base.compute_default().surface.border_colors, Sides::splat(palette::EMERALD_400));
        assert!(dark_base.as_style_ref().resolved_outline().is_none());
    }

    #[test]
    fn milestone10_effects_complete_and_matches_typed_builders() {
        const {
            assert!(core::mem::size_of::<TwStyle>() == 8);
            assert!(core::mem::size_of::<OptF32>() == 4);
            assert!(core::mem::size_of::<FeatureFlags>() == 4);
            assert!(core::mem::size_of::<IssLength>() == 8);
            assert!(core::mem::size_of::<IssStyle>() <= 192);
        }

        // 1. Plain black shadow stays lightweight
        let plain_shadow = parse_classes("p-4 bg-zinc-900 rounded-xl shadow-md").unwrap();
        assert!(plain_shadow.compute_default().effects.is_none());
        assert_eq!(plain_shadow.as_style_ref().features(), FeatureFlags::NONE);
        assert_eq!(plain_shadow.as_style_ref().shadow(), Some(ShadowPreset::Md));

        // 2. Effects-only style matches typed builders
        let fx_only = parse_classes(
            "shadow-lg shadow-sky-500/50 inset-shadow-sm inset-shadow-indigo-500/40 \
             inset-ring-2 inset-ring-amber-400",
        )
        .unwrap();
        assert!(fx_only.as_style_ref().features().contains(FeatureFlags::HAS_EFFECTS));
        let fx_typed = IssStyle::new()
            .shadow_lg()
            .shadow_color(palette::SKY_500.with_opacity(0.5))
            .inset_shadow_sm()
            .inset_shadow_color(palette::INDIGO_500.with_opacity(0.4))
            .inset_ring_2()
            .inset_ring_color(palette::AMBER_400);
        assert_eq!(fx_only, fx_typed);

        // Combined with ring-2 ring-inset
        let fx_ring = parse_classes(
            "shadow-lg shadow-sky-500/50 inset-shadow-sm inset-shadow-indigo-500/40 \
             inset-ring-2 inset-ring-amber-400 ring-2 ring-inset ring-rose-500/60",
        )
        .unwrap();
        let fx_ring_typed = fx_typed
            .ring_2()
            .ring_inset()
            .ring_color(palette::ROSE_500.with_opacity(0.6));
        assert_eq!(fx_ring, fx_ring_typed);
        let fx_css = fx_ring.to_inline_css();
        assert!(fx_css.contains("box-shadow:"));
        assert!(fx_css.contains("inset 0px 2px 4px"));
        assert!(fx_css.contains("inset 0 0 0 2px"));

        // 3. Prefix disambiguation: inset-shadow/inset-ring vs inset-*, text-shadow vs text-*, bg-blend vs bg-*
        let disambig = parse_classes(
            "inset-4 inset-shadow-xs inset-ring-2 text-sm text-white text-shadow-md text-shadow-sky-500/50 \
             bg-zinc-900 bg-blend-multiply mix-blend-difference opacity-75",
        )
        .unwrap();
        assert_eq!(disambig.as_style_ref().pos_top(), Some(IssOffset::Px(16.0)));
        assert_eq!(disambig.as_style_ref().font_size(), Some(14.0));
        assert_eq!(disambig.as_style_ref().text_color(), Some(palette::WHITE));
        assert_eq!(disambig.as_style_ref().bg(), Some(palette::ZINC_900));
        assert_eq!(disambig.as_style_ref().opacity(), Some(0.75));
        let dc = disambig.compute_default();
        assert!(!dc.surface.box_shadows.is_empty());
        assert_eq!(dc.surface.ring.as_ref().map(|r| r.inset_width_px), Some(2.0));
        assert!(!dc.text.reset.as_ref().unwrap().text_shadows.is_empty());
        assert_eq!(disambig.as_style_ref().bg_blend_mode(), Some(BgBlendMode::Multiply));
        assert_eq!(disambig.as_style_ref().mix_blend_mode(), Some(MixBlendMode::Difference));
        assert!(disambig.as_style_ref().features().contains(FeatureFlags::HAS_EXTENDED_TYPOGRAPHY));
        let d_css = disambig.to_inline_css();
        assert!(d_css.contains("text-shadow:"));
        assert!(d_css.contains("background-blend-mode: multiply"));
        assert!(d_css.contains("mix-blend-mode: difference"));
        assert!(d_css.contains("opacity: 0.75"));

        // 4. All 9 mask-* pages (#111..#119) parse == typed builder == CSS serialization
        let masked = parse_classes(
            "mask-x-from-70% mask-b-from-40% mask-b-to-95% mask-clip-padding mask-origin-content \
             mask-luminance mask-intersect mask-center mask-no-repeat mask-size-[48px_32px] mask-type-luminance",
        )
        .unwrap();
        let masked_typed = IssStyle::new()
            .mask_x_from_pct(70.0)
            .mask_b_from_pct(40.0)
            .mask_b_to_pct(95.0)
            .mask_clip_padding()
            .mask_origin_content()
            .mask_luminance()
            .mask_intersect()
            .mask_center()
            .mask_no_repeat()
            .mask_size_px(48, 32)
            .mask_type_luminance();
        assert_eq!(masked, masked_typed);
        let m_css = masked.to_inline_css();
        assert!(m_css.contains("mask-image:"));
        assert!(m_css.contains("mask-composite: intersect"));
        assert!(m_css.contains("mask-clip: padding-box"));
        assert!(m_css.contains("mask-origin: content-box"));
        assert!(m_css.contains("mask-mode: luminance"));
        assert!(m_css.contains("mask-position: 50% 50%"));
        assert!(m_css.contains("mask-repeat: no-repeat"));
        assert!(m_css.contains("mask-size: 48px 32px"));
        assert!(m_css.contains("mask-type: luminance"));

        // 5. Angled linear, radial, and conic masks + signed negative angles
        let lin_mask = parse_classes("-mask-linear-45 mask-linear-from-25% mask-linear-to-80%").unwrap();
        assert_eq!(lin_mask, IssStyle::new().mask_linear_deg(-45.0).mask_linear_from_pct(25.0).mask_linear_to_pct(80.0));
        assert!(lin_mask.to_inline_css().contains("linear-gradient(-45deg"));

        let rad_mask = parse_classes("mask-radial-from-50% mask-radial-circle mask-radial-closest-side mask-radial-at-top-left").unwrap();
        assert_eq!(
            rad_mask,
            IssStyle::new()
                .mask_radial_from_pct(50.0)
                .mask_radial_circle()
                .mask_radial_closest_side()
                .mask_radial_at_top_left()
        );
        assert!(rad_mask.to_inline_css().contains("radial-gradient(circle closest-side at 0% 0%"));

        let conic_mask = parse_classes("-mask-conic-90 mask-conic-from-50%").unwrap();
        assert_eq!(conic_mask, IssStyle::new().mask_conic_deg(-90.0).mask_conic_from_pct(50.0));
        assert!(conic_mask.to_inline_css().contains("conic-gradient(from -90deg"));

        // 6. Responsive & dark variant overlays for Section 8 utilities
        let vars = parse_classes(
            "shadow-sm dark:shadow-lg dark:shadow-sky-500/40 \
             text-shadow-sm md:text-shadow-none \
             mix-blend-multiply dark:mix-blend-screen \
             bg-blend-overlay md:bg-blend-difference \
             mask-b-from-50% dark:mask-none opacity-67 md:opacity-[0.9]",
        )
        .unwrap();
        let base = vars.resolve(400.0, false);
        assert_eq!(base.as_style_ref().shadow(), Some(ShadowPreset::Sm));
        assert_eq!(base.as_style_ref().mix_blend_mode(), Some(MixBlendMode::Multiply));
        assert_eq!(base.as_style_ref().bg_blend_mode(), Some(BgBlendMode::Overlay));
        assert!((base.as_style_ref().opacity().unwrap() - 0.67).abs() < 1e-4);

        let md_dark = vars.resolve(800.0, true);
        assert_eq!(md_dark.as_style_ref().shadow(), Some(ShadowPreset::Lg));
        assert!(md_dark.compute_default().text.reset.as_ref().is_none_or(|r| r.text_shadows.is_empty()));
        assert_eq!(md_dark.as_style_ref().mix_blend_mode(), Some(MixBlendMode::Screen));
        assert_eq!(md_dark.as_style_ref().bg_blend_mode(), Some(BgBlendMode::Difference));
        assert!(md_dark.compute_default().effects.as_ref().is_none_or(|e| e.mask.is_empty()));
        assert!((md_dark.as_style_ref().opacity().unwrap() - 0.9).abs() < 1e-4);
    }

    #[test]
    fn milestone10_opt_variants_resets_mix_and_compaction() {
        const {
            assert!(core::mem::size_of::<TwStyle>() == 8);
            assert!(core::mem::size_of::<IssStyle>() <= 192);
        }

        // 3. New Tailwind v4.1 mask utilities: bare mask-linear/mask-conic, mask-radial-[...],
        //    arbitrary mask-linear-[...]/mask-conic-[...], and mask-radial-from-0
        let bare_lin = parse_classes("mask-linear mask-linear-from-50%").unwrap();
        assert_eq!(bare_lin, IssStyle::new().mask_linear().mask_linear_from_pct(50.0));
        assert!(bare_lin.to_inline_css().contains("linear-gradient(0deg"));

        let bare_conic = parse_classes("mask-conic mask-conic-from-25%").unwrap();
        assert_eq!(bare_conic, IssStyle::new().mask_conic().mask_conic_from_pct(25.0));
        assert!(bare_conic.to_inline_css().contains("conic-gradient(from 0deg"));

        let rad_arb = parse_classes("mask-radial-[circle_closest-side_at_30%_40%] mask-radial-from-0 mask-radial-to-80%").unwrap();
        let rad_arb_css = rad_arb.to_inline_css();
        assert!(
            rad_arb_css.contains("radial-gradient(circle closest-side at 30% 40%,")
                && rad_arb_css.contains(" 0px,")
                && rad_arb_css.contains(" 80%)"),
            "unexpected rad_arb CSS: {rad_arb_css}"
        );

        let rad_sz = parse_classes("mask-radial-[100%_100%] mask-radial-from-50%").unwrap();
        assert_eq!(
            rad_sz.compute_default().effects.as_ref().and_then(|e| e.mask.iter().next()).map(|m| m.size),
            Some(BgSize::Custom(BgSizeDim::Percent(100.0), BgSizeDim::Percent(100.0)))
        );

        let lin_arb_grad = parse_classes("mask-linear-[70deg,transparent_10%,black,transparent_80%]").unwrap();
        assert!(lin_arb_grad.to_inline_css().contains("linear-gradient(70deg"));

        // 4. All Section 8 resets across dark:/sm:/md:/md:dark: variants
        let resets = parse_classes(
            "shadow-xl shadow-sky-500/50 dark:shadow-none \
             inset-shadow-sm inset-shadow-indigo-500/40 dark:inset-shadow-none \
             inset-ring-2 inset-ring-amber-400 dark:inset-ring-0 \
             text-shadow-lg text-shadow-rose-500/60 dark:text-shadow-none \
             opacity-50 dark:opacity-100 \
             mix-blend-multiply dark:mix-blend-normal \
             bg-blend-overlay dark:bg-blend-normal \
             mask-[linear-gradient(to_bottom,black,transparent)] sm:mask-b-from-50% md:dark:mask-none",
        )
        .unwrap();
        let light_base = resets.resolve(400.0, false);
        assert_eq!(light_base.as_style_ref().shadow(), Some(ShadowPreset::Xl));
        assert_eq!(light_base.as_style_ref().inset_ring_width(), Some(2.0));
        assert_eq!(light_base.as_style_ref().opacity(), Some(0.5));
        assert_eq!(light_base.as_style_ref().mix_blend_mode(), Some(MixBlendMode::Multiply));
        assert_eq!(light_base.as_style_ref().bg_blend_mode(), Some(BgBlendMode::Overlay));
        assert!(!light_base.compute_default().effects.as_ref().unwrap().mask.is_empty());

        let light_sm = resets.resolve(700.0, false);
        assert!(!light_sm.compute_default().effects.as_ref().unwrap().mask.is_empty());

        let md_dark = resets.resolve(900.0, true);
        assert_eq!(md_dark.as_style_ref().shadow(), Some(ShadowPreset::None));
        assert_eq!(md_dark.as_style_ref().inset_ring_width(), Some(0.0));
        assert_eq!(md_dark.as_style_ref().opacity(), Some(1.0));
        assert_eq!(md_dark.as_style_ref().mix_blend_mode(), Some(MixBlendMode::Normal));
        assert_eq!(md_dark.as_style_ref().bg_blend_mode(), Some(BgBlendMode::Normal));
        assert!(md_dark.compute_default().effects.as_ref().is_none_or(|e| e.mask.is_empty()));
        assert!(md_dark.to_inline_css().contains("mask-image: none"));

        // 5. IssStyle::mix() overrides clear mask on mask-none and gradient switch
        let arb_masked = parse_classes("mask-[linear-gradient(to_right,black,transparent)]").unwrap();
        let cleared_mix = arb_masked.clone().mix(IssStyle::new().mask_none());
        assert!(cleared_mix.compute_default().effects.as_ref().is_none_or(|e| e.mask.is_empty()));
        let switched_mix = arb_masked.mix(IssStyle::new().mask_b_from_pct(50.0));
        assert!(!switched_mix.compute_default().effects.as_ref().unwrap().mask.is_empty());
    }

    #[test]
    fn parses_section9_filters_and_backdrop_filters_with_css_variants_and_builders() {
        const {
            assert!(core::mem::size_of::<TwStyle>() == 8);
            assert!(core::mem::size_of::<IssStyle>() <= 192);
        }

        // 2. Simple widget without filters keeps FeatureFlags::NONE
        let plain = parse_classes("p-4 bg-zinc-900 rounded-xl").unwrap();
        assert_eq!(plain.as_style_ref().features(), FeatureFlags::NONE);
        assert!(plain.compute_default().effects.is_none());

        // 3. All 10 Element Filters (#120..#129): scale, dynamic numeric stops, arbitrary, colored drop-shadow
        let elem = parse_classes(
            "blur-md brightness-110 contrast-125 grayscale-50 -hue-rotate-60 invert-25 \
             saturate-150 sepia-50 drop-shadow-lg drop-shadow-sky-500/60",
        )
        .unwrap();
        assert!(elem.as_style_ref().features().contains(FeatureFlags::HAS_FILTERS));
        let typed_elem = IssStyle::new()
            .blur_md()
            .brightness(110)
            .contrast(125)
            .grayscale_pct(50.0)
            .hue_rotate(-60.0)
            .invert_pct(25.0)
            .saturate(150)
            .sepia_pct(50.0)
            .drop_shadow_lg()
            .drop_shadow_color(palette::SKY_500.with_opacity(0.60));
        assert_eq!(elem, typed_elem);
        let elem_css = elem.to_inline_css();
        assert!(
            elem_css.contains("filter: blur(12px) brightness(110%) contrast(125%) grayscale(50%) hue-rotate(-60deg) invert(25%) saturate(150%) sepia(50%) drop-shadow(0px 4px 4px "),
            "unexpected element filter CSS: {elem_css}"
        );

        // Verify v4 blur scale exact px values
        for (cls, expected) in [
            ("blur-xs", 4.0),
            ("blur-sm", 8.0),
            ("blur-md", 12.0),
            ("blur-lg", 16.0),
            ("blur-xl", 24.0),
            ("blur-2xl", 40.0),
            ("blur-3xl", 64.0),
            ("blur-[5px]", 5.0),
        ] {
            let s = parse_classes(cls).unwrap();
            assert_eq!(s.as_style_ref().filter_blur(), Some(expected), "class {cls}");
        }

        // Verify bare keywords (grayscale, invert, sepia = 100%) and arbitrary values
        let bare = parse_classes("grayscale invert sepia brightness-[1.75] contrast-[80%] hue-rotate-[0.5turn]").unwrap();
        assert_eq!(bare.as_style_ref().filter_grayscale(), Some(1.0));
        assert_eq!(bare.as_style_ref().filter_invert(), Some(1.0));
        assert_eq!(bare.as_style_ref().filter_sepia(), Some(1.0));
        assert_eq!(bare.as_style_ref().filter_brightness(), Some(1.75));
        assert_eq!(bare.as_style_ref().filter_contrast(), Some(0.8));
        assert_eq!(bare.as_style_ref().filter_hue_rotate(), Some(180.0));

        // Verify drop-shadow keywords & arbitrary
        let ds_kw = parse_classes("drop-shadow-md drop-shadow-current drop-shadow-initial drop-shadow-inherit drop-shadow-transparent").unwrap();
        assert!(ds_kw.compute_default().effects.as_ref().unwrap().filters.iter().any(|op| {
            matches!(op, crate::values::FilterOp::DropShadow(d) if d.color == IssColor::TRANSPARENT)
        }));
        let ds_arb = parse_classes("drop-shadow-[0_10px_8px_rgba(14,165,233,0.5)]").unwrap();
        assert!(ds_arb.to_inline_css().contains("drop-shadow(0px 10px 8px rgba(14, 165, 233,"));

        // Verify arbitrary `filter-[...]` structured parsing and SVG url() rejection in v0.4
        let arb_struct = parse_classes("filter-[blur(6px)_brightness(120%)_saturate(1.5)]").unwrap();
        assert_eq!(arb_struct.as_style_ref().filter_blur(), Some(6.0));
        assert_eq!(arb_struct.as_style_ref().filter_brightness(), Some(1.2));
        assert_eq!(arb_struct.as_style_ref().filter_saturate(), Some(1.5));
        assert!(parse_classes("filter-[url(#custom-glow)]").is_err());

        // 4. All 10 Backdrop Filters (#130..#139)
        let bd = parse_classes(
            "backdrop-blur-md backdrop-brightness-125 backdrop-contrast-110 backdrop-grayscale \
             -backdrop-hue-rotate-45 backdrop-invert-50 backdrop-opacity-75 backdrop-saturate-150 backdrop-sepia-50",
        )
        .unwrap();
        assert!(bd.as_style_ref().features().contains(FeatureFlags::HAS_FILTERS));
        let typed_bd = IssStyle::new()
            .backdrop_blur_md()
            .backdrop_brightness(125)
            .backdrop_contrast(110)
            .backdrop_grayscale()
            .backdrop_hue_rotate(-45.0)
            .backdrop_invert_pct(50.0)
            .backdrop_opacity(75)
            .backdrop_saturate(150)
            .backdrop_sepia_pct(50.0);
        assert_eq!(bd, typed_bd);
        let bd_css = bd.to_inline_css();
        assert!(
            bd_css.contains("backdrop-filter: blur(12px) brightness(125%) contrast(110%) grayscale(100%) hue-rotate(-45deg) invert(50%) opacity(75%) saturate(150%) sepia(50%)"),
            "unexpected backdrop-filter CSS: {bd_css}"
        );

        // 5. Responsive/dark resets (`dark:filter-none`, `dark:backdrop-filter-none`, `md:blur-none`, `dark:grayscale-0`)
        let resets = parse_classes(
            "blur-md grayscale brightness-125 backdrop-blur-lg backdrop-saturate-150 \
             md:blur-none dark:grayscale-0 dark:filter-none dark:backdrop-filter-none hover:brightness-150",
        )
        .unwrap();
        let base_r = resets.resolve(400.0, false);
        assert_eq!(base_r.as_style_ref().filter_blur(), Some(12.0));
        assert_eq!(base_r.as_style_ref().filter_grayscale(), Some(1.0));
        assert_eq!(base_r.as_style_ref().backdrop_blur(), Some(16.0));
        assert!(base_r.as_style_ref().features().contains(FeatureFlags::HAS_FILTERS));

        let md_light = resets.resolve(800.0, false);
        assert_eq!(md_light.as_style_ref().filter_blur(), None);
        assert_eq!(md_light.as_style_ref().filter_grayscale(), Some(1.0));

        // In Tailwind CSS v4 `dark:` sorts before `md:`, so test `dark:filter-none` below `md:`
        // and verify `md:blur-none` overrides `dark:filter-none` at `>= 768px`.
        let dark_r = resets.resolve(400.0, true);
        assert!(dark_r.compute_default().effects.as_ref().is_none_or(|e| e.filters.is_empty()));
        assert!(dark_r.compute_default().effects.as_ref().is_none_or(|e| e.backdrop_filters.is_empty()));
        let dark_css = dark_r.to_inline_css();
        assert!(dark_css.contains("filter: none"));
        assert!(dark_css.contains("backdrop-filter: none"));

        let md_dark_r = resets.resolve(800.0, true);
        assert!(md_dark_r.compute_default().effects.as_ref().is_none_or(|e| e.backdrop_filters.is_empty()));
        assert_eq!(md_dark_r.as_style_ref().filter_blur(), None);
    }

    #[test]
    fn milestone11_opt_discrepancies_resets_reapply_mix() {
        // 1. Verify exact Tailwind v4 drop-shadow scale presets & alpha/color overrides
        assert_eq!(DropShadowPreset::Xs.layer(), Some((0.0, 1.0, 1.0, 0.05)));
        assert_eq!(DropShadowPreset::Sm.layer(), Some((0.0, 1.0, 2.0, 0.15)));
        assert_eq!(DropShadowPreset::Md.layer(), Some((0.0, 3.0, 3.0, 0.12)));
        assert_eq!(DropShadowPreset::Lg.layer(), Some((0.0, 4.0, 4.0, 0.15)));
        assert_eq!(DropShadowPreset::Xl.layer(), Some((0.0, 9.0, 7.0, 0.10)));
        assert_eq!(DropShadowPreset::TwoXl.layer(), Some((0.0, 25.0, 25.0, 0.15)));

        // Switching drop-shadow preset in a variant clears stale `/<alpha>` modifier
        let ds_alpha = parse_classes("drop-shadow-md/50 dark:drop-shadow-lg").unwrap();
        let ds_light_a = ds_alpha.resolve(800.0, false).compute_default().effects.unwrap().filters.iter().find_map(|op| match op {
            crate::values::FilterOp::DropShadow(d) => Some(d.color.a),
            _ => None,
        });
        assert!(ds_light_a.is_some_and(|a| a >= 120));
        let ds_dark_a = ds_alpha.resolve(800.0, true).compute_default().effects.unwrap().filters.iter().find_map(|op| match op {
            crate::values::FilterOp::DropShadow(d) => Some(d.color.a),
            _ => None,
        });
        assert!(ds_dark_a.is_some_and(|a| a < 100));

        // Arbitrary `[color:...]/<alpha>` + negative turn/rad/grad + decimal/percentage factors
        let arb = parse_classes(
            "drop-shadow-md drop-shadow-[color:#0ea5e9]/60 -hue-rotate-[0.25turn] \
             brightness-[1.15] contrast-[0.8] backdrop-opacity-[0.65] -backdrop-hue-rotate-[100grad]",
        )
        .unwrap();
        assert_eq!(arb.as_style_ref().filter_hue_rotate(), Some(-90.0));
        assert!((arb.as_style_ref().filter_brightness().unwrap() - 1.15).abs() < 1e-3);
        assert!((arb.as_style_ref().filter_contrast().unwrap() - 0.8).abs() < 1e-3);
        let arb_ef = arb.compute_default().effects.unwrap();
        let bd_op = arb_ef.backdrop_filters.iter().find_map(|op| match op {
            crate::values::FilterOp::Opacity(v) => Some(*v),
            _ => None,
        });
        assert!((bd_op.unwrap() - 0.65).abs() < 1e-3);
        let bd_hue = arb_ef.backdrop_filters.iter().find_map(|op| match op {
            crate::values::FilterOp::HueRotateDeg(v) => Some(*v),
            _ => None,
        });
        assert_eq!(bd_hue, Some(-90.0));
        assert!(arb_ef.filters.iter().any(|op| matches!(op, crate::values::FilterOp::DropShadow(d) if d.color == IssColor::hex(0x0ea5e9).with_opacity(0.6))));

        // 2. Re-applying a filter AFTER `filter-none` / `backdrop-filter-none` in variants & `mix()`
        let reapply = parse_classes(
            "filter-none backdrop-filter-none dark:blur-sm dark:backdrop-blur-md md:dark:drop-shadow-lg",
        )
        .unwrap();
        let base_none = reapply.resolve(400.0, false);
        assert!(base_none.compute_default().effects.as_ref().is_none_or(|e| e.filters.is_empty()));
        assert!(base_none.compute_default().effects.as_ref().is_none_or(|e| e.backdrop_filters.is_empty()));

        let sm_dark = reapply.resolve(400.0, true);
        assert_eq!(sm_dark.as_style_ref().filter_blur(), Some(8.0));
        assert_eq!(sm_dark.as_style_ref().backdrop_blur(), Some(12.0));
        assert!(sm_dark.as_style_ref().features().contains(FeatureFlags::HAS_FILTERS));

        let md_dark = reapply.resolve(800.0, true);
        assert_eq!(md_dark.as_style_ref().filter_blur(), Some(8.0));
        assert!(md_dark.compute_default().effects.as_ref().unwrap().filters.iter().any(|op| matches!(op, crate::values::FilterOp::DropShadow(_))));

        // 3. `filter-[...]` in a variant REPLACES prior individual filters (CSS shorthand semantics)
        let replace_arb = parse_classes("blur-sm brightness-150 dark:filter-[contrast(125%)]").unwrap();
        let rep_dark = replace_arb.resolve(800.0, true);
        assert_eq!(rep_dark.as_style_ref().filter_blur(), None);
        assert_eq!(rep_dark.as_style_ref().filter_brightness(), None);
        assert_eq!(rep_dark.as_style_ref().filter_contrast(), Some(1.25));
        assert!(rep_dark.to_inline_css().contains("filter: contrast(125%)"));

        // 4. `IssStyle::mix()` reset + re-apply + typed builder parity
        let base = parse_classes("blur-md brightness-125 drop-shadow-md drop-shadow-sky-500/60 backdrop-blur-sm backdrop-saturate-150").unwrap();
        let cleared = base.clone().mix(IssStyle::new().filter_none().backdrop_filter_none());
        assert_eq!(cleared.as_style_ref().filter_blur(), None);
        assert_eq!(cleared.as_style_ref().backdrop_blur(), None);
        assert!(cleared.compute_default().effects.as_ref().is_none_or(|e| e.filters.is_empty()));

        let reapplied = cleared.mix(IssStyle::new().blur_xs().backdrop_blur_lg().backdrop_opacity(80));
        assert_eq!(reapplied.as_style_ref().filter_blur(), Some(4.0));
        assert_eq!(reapplied.as_style_ref().backdrop_blur(), Some(16.0));
        let reap_op = reapplied.compute_default().effects.unwrap().backdrop_filters.iter().find_map(|op| match op {
            crate::values::FilterOp::Opacity(v) => Some(*v),
            _ => None,
        });
        assert_eq!(reap_op, Some(0.8));

        // Typed VariantBuilder parity for resets & re-apply
        let typed_v = IssStyle::new()
            .filter_none()
            .backdrop_filter_none()
            .dark(|d| d.blur_sm().backdrop_blur_md())
            .variant(VariantKey::MD.union(VariantKey::DARK), |md| md.drop_shadow_lg());
        assert_eq!(reapply, typed_v);

        // 5. Identity filters produce empty/identity computed chain
        let ident = parse_classes(
            "blur-0 brightness-100 contrast-100 grayscale-0 hue-rotate-0 invert-0 saturate-100 sepia-0 \
             backdrop-blur-0 backdrop-brightness-100 backdrop-contrast-100 backdrop-grayscale-0 \
             backdrop-hue-rotate-0 backdrop-invert-0 backdrop-opacity-100 backdrop-saturate-100 backdrop-sepia-0",
        )
        .unwrap();
        assert!(ident.compute_default().effects.as_ref().is_none_or(|e| e.filters.is_empty() && e.backdrop_filters.is_empty()));
    }

    #[test]
    fn parses_m12_tables_and_transforms_with_typed_css_and_variant_resets() {
        // Section 10: Tables (#140..#143)
        let tbl = parse_classes(
            "table-fixed border-separate border-spacing-x-3 border-spacing-y-1 caption-bottom",
        )
        .unwrap();
        let typed_tbl = IssStyle::new()
            .table_fixed()
            .border_separate()
            .border_spacing_x(3)
            .border_spacing_y(1)
            .caption_bottom();
        assert_eq!(tbl, typed_tbl);
        let tcss = tbl.to_inline_css();
        assert!(tcss.contains("table-layout: fixed"), "{tcss}");
        assert!(tcss.contains("border-collapse: separate"), "{tcss}");
        assert!(tcss.contains("border-spacing: 12px 4px"), "{tcss}");
        assert!(tcss.contains("caption-side: bottom"), "{tcss}");
        // Table-only utilities stay off the HAS_TRANSFORMS path
        assert!(!tbl.as_style_ref().features().contains(FeatureFlags::HAS_TRANSFORMS));

        let tbl_col = parse_classes("table-auto border-collapse border-spacing-[6px] caption-top").unwrap();
        assert_eq!(tbl_col.compute_default().layout.table_layout, TableLayout::Auto);
        assert_eq!(tbl_col.compute_default().layout.border_collapse, BorderCollapse::Collapse);
        assert_eq!(tbl_col.compute_default().layout.border_spacing_x.resolve_px(0.0), 6.0);
        assert_eq!(tbl_col.compute_default().layout.border_spacing_y.resolve_px(0.0), 6.0);
        assert_eq!(tbl_col.compute_default().layout.caption_side, CaptionSide::Top);

        // Section 12: 2D & 3D Transforms + Zoom (#150..#160)
        let tr2d = parse_classes(
            "translate-x-4 -translate-y-2 rotate-12 scale-110 skew-x-6 -skew-y-3 origin-top-left",
        )
        .unwrap();
        let typed_tr2d = IssStyle::new()
            .translate_x(4)
            .translate_y(-2)
            .rotate(12)
            .scale(110)
            .skew_x(6)
            .skew_y(-3)
            .origin_top_left();
        assert_eq!(tr2d, typed_tr2d);
        assert!(tr2d.as_style_ref().features().contains(FeatureFlags::HAS_TRANSFORMS));
        let css2d = tr2d.to_inline_css();
        assert!(css2d.contains("translate: 16px -8px"), "{css2d}");
        assert!(css2d.contains("rotate: 12deg"), "{css2d}");
        assert!(css2d.contains("scale: 110% 110%"), "{css2d}");
        assert!(css2d.contains("transform: skewX(6deg) skewY(-3deg)"), "{css2d}");
        assert!(css2d.contains("transform-origin: 0% 0%"), "{css2d}");

        // Fractions, 3D transforms, perspective, backface, zoom
        let tr3d = parse_classes(
            "perspective-near perspective-origin-top-left transform-3d backface-hidden \
             rotate-x-30 -rotate-y-45 rotate-z-15 translate-1/2 translate-z-8 scale-z-125 zoom-125",
        )
        .unwrap();
        let typed_tr3d = IssStyle::new()
            .perspective_near()
            .perspective_origin_top_left()
            .transform_3d()
            .backface_hidden()
            .rotate_x(30)
            .rotate_y(-45)
            .rotate_z(15)
            .translate_frac(1, 2)
            .translate_z(8)
            .scale_z(125)
            .zoom(125);
        assert_eq!(tr3d, typed_tr3d);
        let css3d = tr3d.to_inline_css();
        assert!(css3d.contains("perspective: 300px"), "{css3d}");
        assert!(css3d.contains("perspective-origin: 0% 0%"), "{css3d}");
        assert!(css3d.contains("transform-style: preserve-3d"), "{css3d}");
        assert!(css3d.contains("backface-visibility: hidden"), "{css3d}");
        assert!(css3d.contains("translate: 50% 50% 32px"), "{css3d}");
        assert!(css3d.contains("scale: 100% 100% 125%"), "{css3d}");
        assert!(css3d.contains("transform: rotateX(30deg) rotateY(-45deg) rotateZ(15deg)"), "{css3d}");
        assert!(css3d.contains("zoom: 125%"), "{css3d}");

        // Responsive + dark resets (`dark:rotate-none`, `md:scale-none`, `dark:translate-none`, `md:transform-none`, `dark:border-collapse`, `dark:zoom-normal`)
        let v = parse_classes(
            "border-separate translate-x-4 rotate-12 scale-110 skew-x-6 zoom-125 \
             dark:border-collapse dark:rotate-none dark:translate-none dark:zoom-normal \
             md:scale-none md:transform-none",
        )
        .unwrap();
        let resolved = v.resolve(800.0, true);
        assert_eq!(resolved.compute_default().layout.border_collapse, BorderCollapse::Collapse);
        assert!(resolved.compute_default().effects.as_ref().is_none_or(|e| e.transforms.is_empty()));
        assert_eq!(resolved.compute_default().layout.zoom, 1.0);

        // Arbitrary values + mix()
        let arb = parse_classes("perspective-[750px] origin-[33%_75%] transform-[rotate(15deg)_scale(1.1)] zoom-[1.1]").unwrap();
        assert_eq!(arb.compute_default().effects.as_ref().and_then(|e| e.perspective_px), Some(750.0));
        assert!(!arb.compute_default().effects.as_ref().unwrap().transforms.is_empty());
        assert!((arb.compute_default().layout.zoom - 1.1).abs() < 0.002);
        let mixed = arb.mix(IssStyle::new().transform_none().zoom_normal());
        assert!(mixed.compute_default().effects.as_ref().is_none_or(|e| e.transforms.is_empty()));
        assert_eq!(mixed.compute_default().layout.zoom, 1.0);
    }

    #[test]
    fn milestone12_opt_discrepancies_resets_reapply_mix_and_budgets() {
        const {
            assert!(core::mem::size_of::<TwStyle>() == 8);
            assert!(core::mem::size_of::<OptF32>() == 4);
            assert!(core::mem::size_of::<FeatureFlags>() == 4);
            assert!(core::mem::size_of::<IssLength>() == 8);
            assert!(core::mem::size_of::<IssStyle>() <= 192);
        }

        // 2. Combining independent `rotate-12` + `transform: rotateX(30deg)` (`rotate-x-30`)
        let combo = parse_classes("rotate-12 rotate-x-30 -scale-x-100 backface-hidden").unwrap();
        let combo_typed = IssStyle::new()
            .rotate(12)
            .rotate_x(30)
            .scale_x(-100)
            .backface_hidden();
        assert_eq!(combo, combo_typed);
        let combo_css = combo.to_inline_css();
        assert!(combo_css.contains("rotate: 12deg"), "{combo_css}");
        assert!(combo_css.contains("transform: rotateX(30deg)"), "{combo_css}");
        assert!(combo_css.contains("scale: -100% 100%"), "{combo_css}");
        assert!(combo_css.contains("backface-visibility: hidden"), "{combo_css}");

        // 3. Negative scales (`-scale-x-100`, `-scale-y-100`, `-scale-100`)
        let neg_sc = parse_classes("-scale-100").unwrap();
        assert_eq!(neg_sc.get_scale_x(), Some(-1.0));
        assert_eq!(neg_sc.get_scale_y(), Some(-1.0));
        assert!(neg_sc.to_inline_css().contains("scale: -100% -100%"));
        let neg_sy = parse_classes("-scale-y-100").unwrap();
        assert_eq!(neg_sy.get_scale_x(), Some(1.0));
        assert_eq!(neg_sy.get_scale_y(), Some(-1.0));
        assert!(neg_sy.to_inline_css().contains("scale: 100% -100%"));

        // 4. Arbitrary angle units (deg, rad, grad, turn) + negative + malformed rejection
        let ang = parse_classes(
            "-rotate-[0.25turn] -skew-x-[10grad] rotate-y-[1.5707963rad] skew-y-[15deg]",
        )
        .unwrap();
        assert!((ang.get_rotate().unwrap() + 90.0).abs() < 0.1);
        assert!((ang.get_skew_x().unwrap() + 9.0).abs() < 0.1);
        assert!((ang.get_rotate_y().unwrap() - 90.0).abs() < 0.2);
        assert!((ang.get_skew_y().unwrap() - 15.0).abs() < 0.1);
        assert!(parse_classes("rotate--12").is_err(), "double-negative bare angle must error");
        assert!(parse_classes("skew-x--6").is_err(), "double-negative bare skew must error");

        // 5. Origin 2-value and 3-value arbitrary values + Z-reset on 2D override
        let orig3d = parse_classes("origin-[10px_20px_5px] perspective-origin-[25%_50%]").unwrap();
        assert_eq!(orig3d.as_style_ref().origin_x(), Some(BgCoord::Px(10.0)));
        assert_eq!(orig3d.as_style_ref().origin_y(), Some(BgCoord::Px(20.0)));
        let orig3d_ef = orig3d.compute_default().effects.unwrap();
        assert_eq!(orig3d_ef.transform_origin[2].resolve_px(0.0), 5.0);
        assert_eq!(orig3d_ef.perspective_origin[0], crate::values::ResolvedLength::Percent(25.0));
        assert_eq!(orig3d_ef.perspective_origin[1], crate::values::ResolvedLength::Percent(50.0));
        assert!(orig3d.to_inline_css().contains("transform-origin: 10px 20px 5px"));
        assert!(orig3d.to_inline_css().contains("perspective-origin: 25% 50%"));

        let orig_override = parse_classes("origin-[10px_20px_5px] md:origin-[33%_75%] dark:origin-center").unwrap();
        let orig_md = orig_override.resolve(800.0, false);
        assert_eq!(orig_md.as_style_ref().origin_x(), Some(BgCoord::Percent(33.0)));
        assert_eq!(orig_md.as_style_ref().origin_y(), Some(BgCoord::Percent(75.0)));
        assert_eq!(orig_md.compute_default().effects.unwrap().transform_origin[2].resolve_px(0.0), 0.0, "2-value origin must clear prior Z");
        let orig_dark_sm = orig_override.resolve(480.0, true);
        assert_eq!(orig_dark_sm.as_style_ref().origin_x(), Some(BgCoord::Percent(50.0)));
        assert_eq!(orig_dark_sm.compute_default().effects.unwrap().transform_origin[2].resolve_px(0.0), 0.0, "preset origin must clear prior Z");
        let orig_dark_md = orig_override.resolve(800.0, true);
        assert_eq!(orig_dark_md.as_style_ref().origin_x(), Some(BgCoord::Percent(33.0)));
        assert_eq!(orig_dark_md.compute_default().effects.unwrap().transform_origin[2].resolve_px(0.0), 0.0, "2-value origin must clear prior Z");
        let orig_mixed = orig3d.mix(IssStyle::new().origin(BgCoord::Percent(33.0), BgCoord::Percent(75.0)));
        assert_eq!(orig_mixed.compute_default().effects.unwrap().transform_origin[2].resolve_px(0.0), 0.0, "mix 2D origin must clear prior Z");

        // 6. Tailwind v4.3 zoom utilities
        let z_pct = parse_classes("zoom-[150%]").unwrap();
        assert!((z_pct.compute_default().layout.zoom - 1.5).abs() < 0.002);
        assert!(z_pct.to_inline_css().contains("zoom: 150%"));
        let z_num = parse_classes("zoom-[1.1]").unwrap();
        assert!((z_num.compute_default().layout.zoom - 1.1).abs() < 0.002);
        let z_norm = parse_classes("zoom-125 md:zoom-normal").unwrap().resolve(800.0, false);
        assert_eq!(z_norm.compute_default().layout.zoom, 1.0);
        assert!(z_norm.to_inline_css().contains("zoom: normal"));

        // 7. Tables: border-spacing-x-0, border-spacing-y-0, border-spacing-[10px], dark:border-separate
        let tbl_sp = parse_classes("border-collapse border-spacing-[10px] border-spacing-x-0 dark:border-separate md:border-spacing-y-0").unwrap();
        let tbl_sp_md_dark = tbl_sp.resolve(800.0, true);
        let tbl_l = tbl_sp_md_dark.compute_default().layout;
        assert_eq!(tbl_l.border_collapse, BorderCollapse::Separate);
        assert_eq!(tbl_l.border_spacing_x.resolve_px(0.0), 0.0);
        assert_eq!(tbl_l.border_spacing_y.resolve_px(0.0), 0.0);
        assert!(tbl_sp_md_dark.to_inline_css().contains("border-spacing: 0px 0px"));

        // 8. Resets AND re-applying after `*-none` across sm:/md:/dark:/md:dark: on BOTH parser & typed builders
        let reapply_tw = parse_classes(
            "rotate-none scale-none translate-none transform-none perspective-none zoom-normal \
             sm:rotate-12 sm:scale-x-75 md:translate-y-2 md:rotate-y-45 \
             dark:perspective-near dark:zoom-125 md:dark:rotate-none",
        )
        .unwrap();
        let reapply_typed = IssStyle::new()
            .rotate_none()
            .scale_none()
            .translate_none()
            .transform_none()
            .perspective_none()
            .zoom_normal()
            .sm(|s| s.rotate(12).scale_x(75))
            .md(|s| s.translate_y(2).rotate_y(45))
            .dark(|s| s.perspective_near().zoom(125))
            .variant(VariantKey::MD.union(VariantKey::DARK), |s| s.rotate_none());
        assert_eq!(reapply_tw, reapply_typed);

        let r_sm = reapply_tw.resolve(680.0, false);
        assert_eq!(r_sm.get_rotate(), Some(12.0));
        assert_eq!(r_sm.get_scale_x(), Some(0.75));
        assert_eq!(r_sm.get_translate_x(), None);
        assert_eq!(r_sm.get_translate_y(), None);

        let r_md_light = reapply_tw.resolve(800.0, false);
        assert_eq!(r_md_light.get_rotate(), Some(12.0));
        assert_eq!(r_md_light.get_translate_y(), Some(BgCoord::Px(8.0)));
        assert_eq!(r_md_light.get_rotate_y(), Some(45.0));

        let r_md_dark = reapply_tw.resolve(800.0, true);
        assert_eq!(r_md_dark.get_rotate(), None);
        assert_eq!(r_md_dark.compute_default().effects.as_ref().and_then(|e| e.perspective_px), Some(300.0));
        assert!((r_md_dark.compute_default().layout.zoom - 1.25).abs() < 0.002);

        // 9. `IssStyle::mix()` re-apply after `*-none` and arbitrary transform clearing
        let base_none = parse_classes("rotate-none scale-none translate-none perspective-none transform-none zoom-normal").unwrap();
        let mixed_active = base_none.mix(
            IssStyle::new()
                .rotate(15)
                .scale(110)
                .translate_x(3)
                .perspective_normal()
                .skew_x(12)
                .zoom(75),
        );
        assert_eq!(mixed_active.get_rotate(), Some(15.0));
        assert_eq!(mixed_active.get_scale_x(), Some(1.1));
        assert_eq!(mixed_active.get_translate_x(), Some(BgCoord::Px(12.0)));
        assert_eq!(mixed_active.compute_default().effects.as_ref().and_then(|e| e.perspective_px), Some(500.0));
        assert_eq!(mixed_active.get_skew_x(), Some(12.0));
        assert!((mixed_active.compute_default().layout.zoom - 0.75).abs() < 0.002);
    }

    #[test]
    fn solid_bg_clip_padding_and_content_preserved_in_computed_surface() {
        let b = parse_classes("bg-sky-600 bg-clip-border").unwrap().compute_default();
        let p = parse_classes("bg-sky-600 bg-clip-padding").unwrap().compute_default();
        let c = parse_classes("bg-sky-600 bg-clip-content").unwrap().compute_default();
        assert_eq!(b.surface.background_clip, BgClip::Border);
        assert_eq!(p.surface.background_clip, BgClip::Padding);
        assert_eq!(c.surface.background_clip, BgClip::Content);
    }

    #[test]
    fn pass1_compositor_overflow_opacity_bg_blend_clip_and_stacking_context_laws() {
        // 1. Canonical creates_stacking_context() predicate
        assert!(!parse_classes("relative bg-zinc-900").unwrap().compute_default().creates_stacking_context());
        assert!(parse_classes("relative z-10").unwrap().compute_default().creates_stacking_context());
        assert!(parse_classes("absolute z-0").unwrap().compute_default().creates_stacking_context());
        assert!(!parse_classes("z-10").unwrap().compute_default().creates_stacking_context());
        assert!(parse_classes("opacity-95").unwrap().compute_default().creates_stacking_context());
        assert!(!parse_classes("opacity-100").unwrap().compute_default().creates_stacking_context());
        assert!(parse_classes("isolate").unwrap().compute_default().creates_stacking_context());
        assert!(parse_classes("-rotate-6").unwrap().compute_default().creates_stacking_context());
        assert!(parse_classes("mix-blend-difference").unwrap().compute_default().creates_stacking_context());
        assert!(parse_classes("backdrop-blur-md").unwrap().compute_default().creates_stacking_context());
        assert!(parse_classes("blur-sm").unwrap().compute_default().creates_stacking_context());
        assert!(parse_classes("[clip-path:circle(50%)]").unwrap().compute_default().creates_stacking_context());
        assert!(parse_classes("mask-r-from-45%").unwrap().compute_default().creates_stacking_context());

        // 2. Arbitrary overflow and overflow-clip-margin properties
        let ov = parse_classes("[overflow:hidden] [overflow-clip-margin:10px]").unwrap();
        let ov_c = ov.compute_default();
        assert_eq!(ov_c.layout.overflow_x, Overflow::Hidden);
        assert_eq!(ov_c.layout.overflow_y, Overflow::Hidden);
        assert_eq!(ov.as_style_ref().overflow_clip_margin(), Some(10.0));
        let ov2 = parse_classes("[overflow:clip_visible]").unwrap().compute_default();
        assert_eq!(ov2.layout.overflow_x, Overflow::Clip);
        assert_eq!(ov2.layout.overflow_y, Overflow::Visible);
        assert!(parse_classes("[overflow-clip-margin:-4px]").is_err());

        // 3. CSS Color 4 opacity clamping (`opacity-[1.4]`, `opacity-[125%]`)
        let op = parse_classes("opacity-[1.4]").unwrap().compute_default();
        assert_eq!(op.effects.as_ref().map(|e| e.opacity), Some(1.0));
        let op_pct = parse_classes("opacity-[125%]").unwrap().compute_default();
        assert_eq!(op_pct.effects.as_ref().map(|e| e.opacity), Some(1.0));
        assert!(parse_classes("opacity-[-0.2]").is_err());

        // 4. Arbitrary `[background-clip:content-box]` and multi-layer `[background-blend-mode:screen,multiply]`
        let bc = parse_classes("bg-rose-600 [background-clip:content-box]")
            .unwrap()
            .compute_default();
        assert_eq!(bc.surface.background_clip, BgClip::Content);

        let multi = parse_classes(
            "bg-stone-900 bg-[radial-gradient(circle,#f59e0b,transparent),linear-gradient(135deg,#0ea5e9,#f43f5e)] [background-blend-mode:screen,multiply]",
        )
        .unwrap()
        .compute_default();
        let blends: Vec<BgBlendMode> = multi
            .surface
            .background_layers
            .iter()
            .map(|l| l.blend)
            .collect();
        assert_eq!(blends, vec![BgBlendMode::Screen, BgBlendMode::Multiply]);

        let dodge = parse_classes("bg-amber-400 bg-linear-to-r from-sky-500 to-white [background-blend-mode:color-dodge]")
            .unwrap()
            .compute_default();
        let dodge_blends: Vec<BgBlendMode> = dodge
            .surface
            .background_layers
            .iter()
            .map(|l| l.blend)
            .collect();
        assert_eq!(dodge_blends, vec![BgBlendMode::ColorDodge]);
    }

    #[test]
    fn pass2_transform_shadow_radius_border_image_outline_and_3d_props() {
        // 1. 006 transform: combined skew(ax, ay) vs separate skew-x/skew-y, % scale, rotate3d
        let skew_comb = parse_classes("transform-[skew(20deg,10deg)_scale(105%,95%)_rotate3d(1,1,0,38deg)]")
            .unwrap()
            .compute_default();
        let ops = &skew_comb.effects.as_ref().unwrap().transforms;
        assert_eq!(ops.len(), 3, "expected 3 transform ops, got {ops:?}");
        assert_eq!(ops[0], crate::values::TransformOp::Skew(20.0, 10.0));
        assert_eq!(ops[1], crate::values::TransformOp::Scale3d(1.05, 0.95, 1.0));
        assert_eq!(
            ops[2],
            crate::values::TransformOp::Rotate3d(1.0, 1.0, 0.0, 38.0)
        );

        let skew_sep = parse_classes("skew-x-12 skew-y-6").unwrap().compute_default();
        let sep_ops = &skew_sep.effects.as_ref().unwrap().transforms;
        assert_eq!(
            sep_ops.as_slice(),
            &[
                crate::values::TransformOp::Skew(12.0, 0.0),
                crate::values::TransformOp::Skew(0.0, 6.0),
            ],
            "separate skew-x and skew-y utilities must emit sequential Skew ops"
        );

        // 2. 007 box-shadow: multi-layer shadow-[...], mixed inset/outer [box-shadow:...], inset-shadow-sm, theme shadow
        let multi_sh = parse_classes("shadow-[5px_5px_0px_0px_#f59e0b,10px_10px_0px_0px_#0ea5e9]")
            .unwrap()
            .compute_default();
        assert_eq!(multi_sh.surface.box_shadows.len(), 2);
        assert_eq!(multi_sh.surface.box_shadows.as_slice()[0].offset_x, 5.0);
        assert_eq!(multi_sh.surface.box_shadows.as_slice()[1].offset_x, 10.0);
        assert_eq!(multi_sh.surface.box_shadows.as_slice()[1].color, IssColor::hex(0x0ea5e9));

        let mixed_sh = parse_classes(
            "[box-shadow:inset_0_3px_10px_rgba(0,0,0,0.85),inset_0_-2px_0_rgba(251,191,36,0.55),0_10px_22px_-4px_rgba(14,165,233,0.45)]",
        )
        .unwrap()
        .compute_default();
        let m_layers = mixed_sh.surface.box_shadows.as_slice();
        assert_eq!(m_layers.len(), 3);
        assert!(m_layers[0].inset && m_layers[1].inset && !m_layers[2].inset);
        assert_eq!(m_layers[2].spread, -4.0);

        let inset_sm = parse_classes("inset-shadow-sm").unwrap().compute_default();
        let is_layers = inset_sm.surface.box_shadows.as_slice();
        assert_eq!(is_layers.len(), 1, "inset-shadow-sm must use Tailwind v4 1-layer inset preset");
        assert!(is_layers[0].inset);
        assert_eq!(is_layers[0].offset_y, 2.0);
        assert_eq!(is_layers[0].blur, 4.0);

        let theme = crate::IssTheme::new()
            .shadow("stack", "5px 5px 0px #f59e0b, 10px 10px 0px #0ea5e9");
        let tbl = theme.to_token_table();
        let tok = tbl.get(crate::TokenId::from_name("--shadow-stack"));
        match tok {
            Some(crate::TokenValue::Shadow(list)) => {
                assert_eq!(list.len(), 2, "theme multi-layer shadow must preserve all layers");
            }
            other => panic!("expected TokenValue::Shadow with 2 layers, got {other:?}"),
        }

        // 3. 009 border-radius: elliptical slash, 8-value shorthand, 50% against (w,h), W3C 5.5 overlap clamping
        let slash = parse_classes("rounded-[56px/20px]").unwrap().compute_default();
        let rc = crate::ResolvedEllipticalCorners::from_computed(
            &slash.surface.border_radius,
            200.0,
            100.0,
        );
        assert_eq!(rc.rx, [56.0; 4]);
        assert_eq!(rc.ry, [20.0; 4]);

        let eight = parse_classes("[border-radius:42px_10px_42px_10px/14px_38px_14px_38px]")
            .unwrap()
            .compute_default();
        let rc8 = crate::ResolvedEllipticalCorners::from_computed(
            &eight.surface.border_radius,
            200.0,
            100.0,
        );
        assert_eq!(rc8.rx, [42.0, 10.0, 42.0, 10.0]);
        assert_eq!(rc8.ry, [14.0, 38.0, 14.0, 38.0]);

        let pct50 = parse_classes("rounded-[50%]").unwrap().compute_default();
        let rc50 = crate::ResolvedEllipticalCorners::from_computed(
            &pct50.surface.border_radius,
            214.0,
            116.0,
        );
        assert!((rc50.rx[0] - 107.0).abs() < 0.01);
        assert!((rc50.ry[0] - 58.0).abs() < 0.01);

        let overlap = parse_classes("rounded-[180px_180px_24px_24px]")
            .unwrap()
            .compute_default();
        let rc_ov = crate::ResolvedEllipticalCorners::from_computed(
            &overlap.surface.border_radius,
            214.0,
            116.0,
        );
        let expected_f = (214.0_f32 / 360.0).min(116.0 / 204.0);
        assert!((rc_ov.rx[0] - 180.0 * expected_f).abs() < 0.05);
        assert!((rc_ov.rx[3] - 24.0 * expected_f).abs() < 0.05);

        // 4. 010 border-image shorthand + longhands
        let bi_short = parse_classes("[border-image:linear-gradient(135deg,#f59e0b,#0ea5e9)_1]")
            .unwrap()
            .compute_default();
        let bi = bi_short.surface.border_image.as_ref().expect("border_image resolved");
        assert!(bi.source.is_some());
        assert_eq!(bi.slice.sides, [crate::values::BorderImageSliceDim::Number(1.0); 4]);

        let bi_long = parse_classes(
            "[border-image-source:linear-gradient(90deg,#ef4444,#38bdf8)] [border-image-slice:12_fill] [border-image-width:6px] [border-image-outset:4px] [border-image-repeat:round_space]",
        )
        .unwrap();
        let bi_l = bi_long.compute_default().surface.border_image.unwrap();
        assert!(bi_l.source.is_some());
        assert!(bi_l.slice.fill);
        assert_eq!(bi_l.slice.sides[0], crate::values::BorderImageSliceDim::Number(12.0));
        assert_eq!(
            bi_l.repeat,
            crate::values::BorderImageRepeatSpec {
                x: crate::values::BorderImageRepeatMode::Round,
                y: crate::values::BorderImageRepeatMode::Space,
            }
        );
        let bi_css = bi_long.to_inline_css();
        assert!(bi_css.contains("border-image-source:"), "{bi_css}");
        assert!(bi_css.contains("border-image-slice: 12 12 12 12 fill"), "{bi_css}");
        assert!(bi_css.contains("border-image-repeat: round space"), "{bi_css}");

        // 5. 011 outline arbitrary shorthand + offset
        let ol = parse_classes("[outline:3px_dotted_#38bdf8] [outline-offset:5px]")
            .unwrap()
            .compute_default();
        let ol_s = ol.surface.outline.expect("outline resolved");
        assert_eq!(ol_s.width_px, 3.0);
        assert_eq!(ol_s.style, OutlineStyle::Dotted);
        assert_eq!(ol_s.color, IssColor::hex(0x38bdf8));
        assert_eq!(ol_s.offset_px, 5.0);

        // 6. 024 perspective arbitrary 3D properties
        let p3d = parse_classes(
            "[perspective:260px] [perspective-origin:85%_85%] [transform-style:preserve-3d] [backface-visibility:hidden]",
        )
        .unwrap();
        let p3d_ef = p3d.compute_default().effects.expect("effects resolved");
        assert_eq!(p3d_ef.perspective_px, Some(260.0));
        assert_eq!(p3d_ef.perspective_origin[0], crate::values::ResolvedLength::Percent(85.0));
        assert_eq!(p3d_ef.perspective_origin[1], crate::values::ResolvedLength::Percent(85.0));
        assert_eq!(p3d_ef.transform_style, TransformStyle::Preserve3d);
        assert_eq!(p3d_ef.backface_visibility, BackfaceVisibility::Hidden);
        let p3d_css = p3d.to_inline_css();
        assert!(p3d_css.contains("perspective: 260px"), "{p3d_css}");
        assert!(p3d_css.contains("transform-style: preserve-3d"), "{p3d_css}");
        assert!(p3d_css.contains("backface-visibility: hidden"), "{p3d_css}");
    }
