//! Transitions, SVG, accessibility, interactivity, and Milestone 15 cross-section sweep tests.

use crate::*;

    #[test]
    fn milestone13_transitions_animation_svg_and_accessibility_full_coverage() {
        // 1. Section 11 Transitions & Animation (#144..#149): parser == typed builders + CSS
        let tr = parse_classes(
            "transition-all transition-discrete duration-300 ease-in-out delay-150 animate-spin",
        )
        .unwrap();
        let tr_typed = IssStyle::new()
            .transition_all()
            .transition_discrete()
            .duration_300()
            .ease_in_out()
            .delay_150()
            .animate_spin();
        assert_eq!(tr, tr_typed);
        let tr_anim = tr.compute_default().animation.unwrap();
        assert_eq!(tr_anim.transition_property, crate::values::ResolvedTransitionTarget::All);
        assert_eq!(tr_anim.transition_behavior, TransitionBehavior::Discrete);
        assert_eq!(tr_anim.transition_duration_ms, 300.0);
        assert_eq!(tr_anim.transition_timing, crate::values::EasingSpec::EaseInOut);
        assert_eq!(tr_anim.transition_delay_ms, 150.0);
        assert_eq!(tr.get_animation(), Some(AnimationPreset::Spin));
        let tr_css = tr.to_inline_css();
        assert!(tr_css.contains("transition-property: all"));
        assert!(tr_css.contains("transition-behavior: allow-discrete"));
        assert!(tr_css.contains("transition-duration: 300ms"));
        assert!(tr_css.contains("transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1)"));
        assert!(tr_css.contains("transition-delay: 150ms"));
        assert!(tr_css.contains("animation: spin 1s linear infinite"));

        // Dynamic ms, duration-initial, ease-initial, cubic-bezier, steps, arbitrary values
        let dyn_tr = parse_classes(
            "transition-[color,transform] duration-[0.45s] delay-[250ms] \
             ease-[cubic-bezier(0.95,0.05,0.795,0.035)] animate-[wiggle_1s_ease-in-out_infinite]",
        )
        .unwrap();
        let dyn_typed = IssStyle::new()
            .transition_property_custom("color,transform")
            .duration(450)
            .delay(250)
            .ease_cubic_bezier(0.95, 0.05, 0.795, 0.035)
            .animate_custom("wiggle 1s ease-in-out infinite");
        assert_eq!(dyn_tr, dyn_typed);
        let dyn_css = dyn_tr.to_inline_css();
        assert!(dyn_css.contains("transition-property: color,transform"));
        assert!(dyn_css.contains("transition-duration: 450ms"));
        assert!(dyn_css.contains("transition-delay: 250ms"));
        assert!(dyn_css.contains("cubic-bezier(0.95, 0.05, 0.795, 0.035)"));
        assert!(dyn_css.contains("animation: wiggle 1s ease-in-out infinite"));

        let steps = parse_classes("transition duration-400 ease-[steps(4,jump-start)]").unwrap();
        assert_eq!(
            steps.compute_default().animation.unwrap().transition_timing,
            crate::values::EasingSpec::Steps { count: 4, pos: StepPosition::JumpStart }
        );
        assert!(steps.to_inline_css().contains("steps(4, jump-start)"));
        assert_eq!(
            steps,
            IssStyle::new()
                .transition()
                .duration(400)
                .ease_steps(4, StepPosition::JumpStart)
        );

        let initials = parse_classes("transition-colors duration-initial ease-initial").unwrap();
        assert_eq!(
            initials.compute_default().animation.unwrap().transition_timing,
            crate::values::EasingSpec::Initial
        );
        let init_css = initials.to_inline_css();
        assert!(init_css.contains("transition-duration: initial"));
        assert!(init_css.contains("transition-timing-function: initial"));

        // Default `transition` emits default 150ms & ease-in-out in CSS
        let def_tr = parse_classes("transition").unwrap();
        let def_css = def_tr.to_inline_css();
        assert!(def_css.contains("transition-duration: 150ms"));
        assert!(def_css.contains("transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1)"));
        assert!(def_css.contains("outline-color"));
        assert!(def_css.contains("translate, scale, rotate"));

        // All 4 built-in animation keyframes CSS
        assert!(parse_classes("animate-ping").unwrap().to_inline_css().contains("ping 1s cubic-bezier(0, 0, 0.2, 1) infinite"));
        assert!(parse_classes("animate-pulse").unwrap().to_inline_css().contains("pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite"));
        assert!(parse_classes("animate-bounce").unwrap().to_inline_css().contains("bounce 1s infinite"));
        assert!(parse_classes("animate-none").unwrap().to_inline_css().contains("animation: none"));

        // 2. Section 14 SVG (#181..#183): fill, stroke, stroke-width
        let svg_s = parse_classes("fill-amber-400/70 stroke-emerald-500 stroke-[3px]").unwrap();
        let svg_typed = IssStyle::new()
            .fill(palette::AMBER_400.alpha(70))
            .stroke(palette::EMERALD_500)
            .stroke_width_px(3);
        assert_eq!(svg_s, svg_typed);
        let svg_css = svg_s.to_inline_css();
        assert!(svg_css.contains("fill: rgba("));
        assert!(svg_css.contains("stroke: #00bc7d"));
        assert!(svg_css.contains("stroke-width: 3px"));

        let svg_kw = parse_classes("fill-current stroke-none stroke-2").unwrap();
        assert_eq!(svg_kw.get_svg_fill(), Some(SvgPaint::Current));
        assert_eq!(svg_kw.get_svg_stroke(), Some(SvgPaint::None));
        assert_eq!(svg_kw.get_svg_stroke_width(), Some(2.0));
        let kw_css = svg_kw.to_inline_css();
        assert!(kw_css.contains("fill: currentColor"));
        assert!(kw_css.contains("stroke: none"));
        assert!(kw_css.contains("stroke-width: 2"));

        let svg_dyn = parse_classes("fill-[#123456] stroke-inherit stroke-4").unwrap();
        assert_eq!(svg_dyn.get_svg_fill(), Some(SvgPaint::Color(IssColor::hex(0x123456))));
        assert_eq!(svg_dyn.get_svg_stroke(), Some(SvgPaint::Inherit));
        assert_eq!(svg_dyn.get_svg_stroke_width(), Some(4.0));

        // 3. Section 15 Accessibility (#184 + sr-only / not-sr-only)
        let a11y = parse_classes("forced-color-adjust-none sr-only sm:not-sr-only dark:forced-color-adjust-auto").unwrap();
        let a11y_typed = IssStyle::new()
            .forced_color_adjust_none()
            .sr_only()
            .sm(|s| s.not_sr_only())
            .dark(|s| s.forced_color_adjust_auto());
        assert_eq!(a11y, a11y_typed);
        assert!(a11y.is_sr_only());
        assert!(a11y.as_style_ref().features().contains(FeatureFlags::HAS_VISIBILITY_OR_HIDDEN));
        let sr_css = a11y.to_inline_css();
        assert!(sr_css.contains("forced-color-adjust: none"));
        assert!(sr_css.contains("clip-path: inset(50%)"));
        assert!(sr_css.contains("margin: -1px"));

        let a11y_wide_dark = a11y.resolve(720.0, true);
        assert!(!a11y_wide_dark.is_sr_only());
        assert_eq!(a11y_wide_dark.compute_default().interaction.forced_color_adjust, ForcedColorAdjust::Auto);
        let nsr_css = a11y_wide_dark.to_inline_css();
        assert!(nsr_css.contains("forced-color-adjust: auto"));
        assert!(nsr_css.contains("clip-path: none"));
        assert!(nsr_css.contains("position: static"));

        // 4. Variant resets & IssStyle::mix() parity
        let resets = parse_classes(
            "animate-spin transition-all duration-500 ease-in fill-sky-500 stroke-emerald-500 \
             dark:animate-none md:transition-none dark:fill-none dark:stroke-none md:duration-initial md:ease-initial",
        )
        .unwrap();
        let resolved = resets.resolve(800.0, true);
        assert_eq!(resolved.get_animation(), Some(AnimationPreset::None));
        let res_anim = resolved.compute_default().animation.unwrap();
        assert_eq!(res_anim.transition_property, crate::values::ResolvedTransitionTarget::None);
        assert_eq!(resolved.get_svg_fill(), Some(SvgPaint::None));
        assert_eq!(resolved.get_svg_stroke(), Some(SvgPaint::None));
        assert_eq!(res_anim.transition_timing, crate::values::EasingSpec::Initial);

        let mixed = parse_classes("animate-bounce fill-sky-500 stroke-rose-500 sr-only")
            .unwrap()
            .mix(IssStyle::new().animate_none().fill_none().stroke_none().not_sr_only());
        assert_eq!(mixed.get_animation(), Some(AnimationPreset::None));
        assert_eq!(mixed.get_svg_fill(), Some(SvgPaint::None));
        assert_eq!(mixed.get_svg_stroke(), Some(SvgPaint::None));
        assert!(!mixed.is_sr_only());

        // Malformed inputs rejected cleanly
        assert!(parse_classes("duration--100").is_err());
        assert!(parse_classes("duration-abc").is_err());
        assert!(parse_classes("delay-abc").is_err());
        assert!(parse_classes("fill-banana-500").is_err());
        assert!(parse_classes("stroke-banana-500").is_err());
    }

    #[test]
    fn milestone13_opt_defaults_variants_mix_and_custom_props() {
        // 1. Tailwind CSS v4 default 150ms duration + cubic-bezier(0.4, 0, 0.2, 1) implied by every active transition-*
        for cls in [
            "transition",
            "transition-all",
            "transition-colors",
            "transition-opacity",
            "transition-shadow",
            "transition-transform",
            "transition-[width,opacity]",
        ] {
            let css = parse_classes(cls).unwrap().to_inline_css();
            assert!(
                css.contains("transition-duration: 150ms"),
                "{cls} must imply default 150ms duration, got: {css}"
            );
            assert!(
                css.contains("transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1)"),
                "{cls} must imply default cubic-bezier(0.4, 0, 0.2, 1) timing, got: {css}"
            );
        }

        // `transition-none` must NOT emit default duration/timing; `duration-initial`/`ease-initial` must override defaults
        let t_none_css = parse_classes("transition-none").unwrap().to_inline_css();
        assert_eq!(t_none_css, "transition-property: none");

        let t_init_css = parse_classes("transition duration-initial ease-initial")
            .unwrap()
            .to_inline_css();
        assert!(t_init_css.contains("transition-duration: initial"));
        assert!(t_init_css.contains("transition-timing-function: initial"));
        assert!(!t_init_css.contains("150ms"));
        assert!(!t_init_css.contains("cubic-bezier(0.4, 0, 0.2, 1)"));

        // 2. Duration/delay edge cases: 0, fractional seconds, negative delay, steps()
        let timing_s = parse_classes(
            "duration-0 delay-0 duration-[0.25s] delay-[150ms] ease-[steps(4,jump-end)]",
        )
        .unwrap();
        let ta = timing_s.compute_default().animation.unwrap();
        assert_eq!(ta.transition_duration_ms, 250.0);
        assert_eq!(ta.transition_delay_ms, 150.0);
        assert_eq!(ta.transition_timing, crate::values::EasingSpec::Steps { count: 4, pos: StepPosition::JumpEnd });
        let step_start = parse_classes("ease-[steps(4,start)]").unwrap();
        assert_eq!(
            step_start.compute_default().animation.unwrap().transition_timing,
            crate::values::EasingSpec::Steps { count: 4, pos: StepPosition::JumpStart }
        );
        let step_end = parse_classes("ease-[steps(4,end)]").unwrap();
        assert_eq!(
            step_end.compute_default().animation.unwrap().transition_timing,
            crate::values::EasingSpec::Steps { count: 4, pos: StepPosition::JumpEnd }
        );
        let neg_delay = parse_classes("delay-[-150ms]").unwrap();
        assert_eq!(neg_delay.compute_default().animation.unwrap().transition_delay_ms, -150.0);

        // 3. Tailwind v4 CSS custom-property shorthands `(--my-var)` parse cleanly into typed ASTs
        //    (v0.4 closes raw-string CustomVars slots for scalar/enum motion properties).
        let vars_s =
            parse_classes("duration-(--my-dur) delay-(--my-delay) animate-(--my-anim)").unwrap();
        let vars_css = vars_s.to_inline_css();
        assert!(vars_css.contains("transition-duration:"));
        assert!(vars_css.contains("transition-delay:"));
        assert!(vars_css.contains("animation:"));
        // `transition-property` / `transition-timing-function` have no typed token slot, so a bare
        // `var(--x)` is rejected instead of silently substituting a default (Pass Q2).
        assert!(parse_classes("transition-(--my-prop)").is_err());
        assert!(parse_classes("ease-(--my-ease)").is_err());

        // 4. Variant reset & re-apply matrix (`animate-none dark:animate-spin`, `sr-only dark:not-sr-only`, `md:stroke-2`)
        let reapply = parse_classes(
            "animate-none dark:animate-spin sr-only dark:not-sr-only fill-none dark:fill-current \
             stroke-none dark:stroke-current stroke-1 md:stroke-2",
        )
        .unwrap();
        let base_r = reapply.resolve(480.0, false);
        assert_eq!(base_r.get_animation(), Some(AnimationPreset::None));
        assert!(base_r.is_sr_only());
        assert_eq!(base_r.get_svg_fill(), Some(SvgPaint::None));
        assert_eq!(base_r.get_svg_stroke(), Some(SvgPaint::None));
        assert_eq!(base_r.get_svg_stroke_width(), Some(1.0));

        let md_dark = reapply.resolve(800.0, true);
        assert_eq!(md_dark.get_animation(), Some(AnimationPreset::Spin));
        assert!(md_dark.as_style_ref().features().contains(FeatureFlags::HAS_ANIMATION));
        assert!(!md_dark.is_sr_only());
        assert_eq!(md_dark.get_svg_fill(), Some(SvgPaint::Current));
        assert_eq!(md_dark.get_svg_stroke(), Some(SvgPaint::Current));
        assert_eq!(md_dark.get_svg_stroke_width(), Some(2.0));

        // 5. `mix()` clearing custom slots when overridden by concrete presets
        let custom_then_preset = parse_classes("duration-(--my-dur) animate-(--my-anim)")
            .unwrap()
            .mix(parse_classes("duration-300 ease-out animate-pulse").unwrap());
        let ctp_anim = custom_then_preset.compute_default().animation.unwrap();
        assert_eq!(ctp_anim.transition_duration_ms, 300.0);
        assert_eq!(ctp_anim.transition_timing, crate::values::EasingSpec::EaseOut);
        assert_eq!(ctp_anim.animation, crate::values::ResolvedAnimationSpec::Pulse);
        assert_eq!(custom_then_preset.get_animation(), Some(AnimationPreset::Pulse));
    }

    #[test]
    fn milestone14_opt_discrepancy_audit_and_compaction() {
        // 1. Compact TwStyle / StaticStyleSpec memory budget
        assert_eq!(core::mem::size_of::<TwStyle>(), 8);
        assert!(!core::mem::needs_drop::<StaticStyleSpec>());

        // 2. CSS Scrollbars Level 1 `scrollbar-color` valid single-side, inherit, auto, pair & reset semantics
        let thumb_only = parse_classes("scrollbar-thumb-sky-500").unwrap().to_inline_css();
        assert_eq!(thumb_only, "scrollbar-color: #00a6f4 transparent");

        let track_only = parse_classes("scrollbar-track-zinc-800").unwrap().to_inline_css();
        assert_eq!(track_only, "scrollbar-color: currentColor #27272a");

        // `inherit` / `auto` must NEVER emit invalid 2-token `inherit transparent` or `auto <color>`!
        let thumb_inherit = parse_classes("scrollbar-thumb-inherit").unwrap().to_inline_css();
        assert_eq!(thumb_inherit, "scrollbar-color: inherit");

        let track_inherit = parse_classes("scrollbar-track-inherit").unwrap().to_inline_css();
        assert_eq!(track_inherit, "scrollbar-color: inherit");

        let color_auto = parse_classes("scrollbar-color-auto").unwrap().to_inline_css();
        assert_eq!(color_auto, "scrollbar-color: auto");

        let color_pair = parse_classes("scrollbar-color-[#0ea5e9_#18181b]")
            .unwrap()
            .to_inline_css();
        assert_eq!(color_pair, "scrollbar-color: #0ea5e9 #18181b");

        let sb_reset = parse_classes(
            "scrollbar-thumb-sky-500 scrollbar-track-zinc-800 dark:scrollbar-color-auto",
        )
        .unwrap();
        assert_eq!(
            sb_reset.resolve(800.0, false).to_inline_css(),
            "scrollbar-color: #00a6f4 #27272a"
        );
        assert_eq!(
            sb_reset.resolve(800.0, true).to_inline_css(),
            "scrollbar-color: auto"
        );

        let sb_mixed = parse_classes("scrollbar-thumb-sky-500 scrollbar-track-zinc-800")
            .unwrap()
            .mix(parse_classes("scrollbar-color-auto").unwrap());
        assert_eq!(sb_mixed.to_inline_css(), "scrollbar-color: auto");

        // 3. CSS Scrollbar Gutter valid spec values (`both` -> `stable both-edges`, never bare `both-edges`)
        assert_eq!(
            parse_classes("scrollbar-gutter-auto").unwrap().to_inline_css(),
            "scrollbar-gutter: auto"
        );
        assert_eq!(
            parse_classes("scrollbar-gutter-stable").unwrap().to_inline_css(),
            "scrollbar-gutter: stable"
        );
        assert_eq!(
            parse_classes("scrollbar-gutter-both").unwrap().to_inline_css(),
            "scrollbar-gutter: stable both-edges"
        );

        // 4. CSS Scroll Snap Type default proximity, order independence & `snap-none` variant resets
        assert_eq!(
            parse_classes("snap-x").unwrap().to_inline_css(),
            "scroll-snap-type: x proximity"
        );
        assert_eq!(
            parse_classes("snap-y").unwrap().to_inline_css(),
            "scroll-snap-type: y proximity"
        );
        assert_eq!(
            parse_classes("snap-both").unwrap().to_inline_css(),
            "scroll-snap-type: both proximity"
        );
        assert_eq!(
            parse_classes("snap-mandatory snap-x").unwrap(),
            parse_classes("snap-x snap-mandatory").unwrap()
        );
        let snap_var = parse_classes("snap-x snap-mandatory md:snap-none").unwrap();
        assert_eq!(
            snap_var.resolve(480.0, false).to_inline_css(),
            "scroll-snap-type: x mandatory"
        );
        assert_eq!(
            snap_var.resolve(800.0, false).to_inline_css(),
            "scroll-snap-type: none"
        );
        let snap_reenable = parse_classes("snap-none md:snap-y").unwrap();
        assert_eq!(
            snap_reenable.resolve(800.0, false).to_inline_css(),
            "scroll-snap-type: y proximity"
        );

        // 5. Scroll Margin & Scroll Padding logical edges, negative, fractional precision & 0 resets
        let sm = parse_classes(
            "scroll-m-2.5 -scroll-mt-2 scroll-ms-3 scroll-me-4 scroll-mbs-[18.5px] scroll-mbe-0",
        )
        .unwrap();
        assert_eq!(
            sm.as_style_ref().scroll_margin(),
            Sides::new(
                Some(IssLength::Px(18.5)),
                Some(IssLength::Px(16.0)),
                Some(IssLength::Px(0.0)),
                Some(IssLength::Px(12.0)),
            )
        );
        let sm_neg = parse_classes("-scroll-m-2.5 scroll-mx-0").unwrap();
        assert_eq!(
            sm_neg.as_style_ref().scroll_margin(),
            Sides::new(
                Some(IssLength::Px(-10.0)),
                Some(IssLength::Px(0.0)),
                Some(IssLength::Px(-10.0)),
                Some(IssLength::Px(0.0)),
            )
        );
        let sp = parse_classes("scroll-p-1.5 scroll-ps-[12.25px] scroll-pe-0 scroll-pbs-2 scroll-pbe-3")
            .unwrap();
        assert_eq!(
            sp.as_style_ref().scroll_padding(),
            Sides::new(
                Some(IssLength::Px(8.0)),
                Some(IssLength::Px(0.0)),
                Some(IssLength::Px(12.0)),
                Some(IssLength::Px(12.25)),
            )
        );

        // 6. All 36 named Tailwind v4 cursors + arbitrary URL + CSS custom property
        let all_cursors = [
            ("cursor-auto", "cursor: auto"),
            ("cursor-default", "cursor: default"),
            ("cursor-pointer", "cursor: pointer"),
            ("cursor-wait", "cursor: wait"),
            ("cursor-text", "cursor: text"),
            ("cursor-move", "cursor: move"),
            ("cursor-help", "cursor: help"),
            ("cursor-not-allowed", "cursor: not-allowed"),
            ("cursor-none", "cursor: none"),
            ("cursor-context-menu", "cursor: context-menu"),
            ("cursor-progress", "cursor: progress"),
            ("cursor-cell", "cursor: cell"),
            ("cursor-crosshair", "cursor: crosshair"),
            ("cursor-vertical-text", "cursor: vertical-text"),
            ("cursor-alias", "cursor: alias"),
            ("cursor-copy", "cursor: copy"),
            ("cursor-no-drop", "cursor: no-drop"),
            ("cursor-grab", "cursor: grab"),
            ("cursor-grabbing", "cursor: grabbing"),
            ("cursor-all-scroll", "cursor: all-scroll"),
            ("cursor-col-resize", "cursor: col-resize"),
            ("cursor-row-resize", "cursor: row-resize"),
            ("cursor-n-resize", "cursor: n-resize"),
            ("cursor-e-resize", "cursor: e-resize"),
            ("cursor-s-resize", "cursor: s-resize"),
            ("cursor-w-resize", "cursor: w-resize"),
            ("cursor-ne-resize", "cursor: ne-resize"),
            ("cursor-nw-resize", "cursor: nw-resize"),
            ("cursor-se-resize", "cursor: se-resize"),
            ("cursor-sw-resize", "cursor: sw-resize"),
            ("cursor-ew-resize", "cursor: ew-resize"),
            ("cursor-ns-resize", "cursor: ns-resize"),
            ("cursor-nesw-resize", "cursor: nesw-resize"),
            ("cursor-nwse-resize", "cursor: nwse-resize"),
            ("cursor-zoom-in", "cursor: zoom-in"),
            ("cursor-zoom-out", "cursor: zoom-out"),
        ];
        for (cls, css_expected) in all_cursors {
            let s = parse_classes(cls).unwrap();
            assert_eq!(s.to_inline_css(), css_expected, "cursor class {cls}");
        }
        assert_eq!(
            parse_classes("cursor-[url(hand.cur),_grab]").unwrap().to_inline_css(),
            "cursor: url(hand.cur), grab"
        );
        assert!(
            parse_classes("cursor-(--my-cur)").unwrap().to_inline_css().contains("cursor:")
        );

        // 7. Touch-action composable flags vs exclusive resets in base, variants & mix()
        let ta_comp = parse_classes("touch-pan-x touch-pan-y touch-pinch-zoom").unwrap();
        assert_eq!(
            ta_comp.to_inline_css(),
            "touch-action: pan-x pan-y pinch-zoom"
        );
        let ta_var = parse_classes("touch-none md:touch-pan-x dark:touch-manipulation").unwrap();
        assert_eq!(ta_var.resolve(480.0, false).to_inline_css(), "touch-action: none");
        assert_eq!(ta_var.resolve(480.0, true).to_inline_css(), "touch-action: manipulation");
        assert_eq!(ta_var.resolve(800.0, false).to_inline_css(), "touch-action: pan-x");
        // Tailwind CSS v4: responsive `md:` sorts AFTER `dark:`, so `md:touch-pan-x` wins at 800px dark.
        assert_eq!(
            ta_var.resolve(800.0, true).to_inline_css(),
            "touch-action: pan-x"
        );
        let ta_mix = parse_classes("touch-pan-x touch-pinch-zoom")
            .unwrap()
            .mix(parse_classes("touch-none").unwrap());
        assert_eq!(ta_mix.to_inline_css(), "touch-action: none");
        let ta_mix2 = parse_classes("touch-none")
            .unwrap()
            .mix(parse_classes("touch-pan-y").unwrap());
        assert_eq!(ta_mix2.to_inline_css(), "touch-action: pan-y");
    }

    #[test]
    fn milestone15_uniform_color_alpha_and_arbitrary_matrix() {
        // 1. Uniform `/alpha` (0..100, `/[0.37]`, `/[37%]`), arbitrary `#rgb`, `#rgba`, `#rrggbb`,
        //    `#rrggbbaa`, `rgb(...)`, `hsl(...)`, `oklch(...)`, `[color:...]`, `transparent`,
        //    `current`, `inherit` across all 22 color utilities.
        let alpha_37_u8 = (0.37_f32 * 255.0).round() as u8;
        let expected_sky_37 = palette::SKY_500.with_opacity(0.37);
        assert_eq!(expected_sky_37.a, alpha_37_u8);
        assert_eq!(
            parse_classes("bg-sky-500/[0.37]").unwrap().get_bg(),
            Some(expected_sky_37)
        );
        assert_eq!(
            parse_classes("bg-sky-500/[37%]").unwrap().get_bg(),
            Some(expected_sky_37)
        );
        assert_eq!(
            parse_classes("bg-[#0f88]").unwrap().get_bg(),
            Some(IssColor::rgba(0x00, 0xff, 0x88, 0x88))
        );
        assert_eq!(
            parse_classes("bg-[#141416cc]").unwrap().get_bg(),
            Some(IssColor::rgba(0x14, 0x14, 0x16, 0xcc))
        );
        assert_eq!(
            parse_classes("bg-[rgb(14_165_233_/_0.5)]").unwrap().get_bg(),
            Some(IssColor::rgba(14, 165, 233, 128))
        );
        assert_eq!(
            parse_classes("bg-[hsl(210_100%_50%_/_0.5)]").unwrap().get_bg(),
            Some(IssColor::rgba(0, 128, 255, 128))
        );
        // W3C CSS Color 4 oklch(0.623 0.214 259.815) ~ Tailwind blue-500 (#2b7fff / #3b82f6)
        let oklch_c = parse_classes("bg-[oklch(0.623_0.214_259.815)]")
            .unwrap()
            .get_bg()
            .unwrap();
        assert!(oklch_c.b > 220 && oklch_c.r < 90 && oklch_c.a == 255);
        let oklch_half = parse_classes("bg-[oklch(0.623_0.214_259.815)]/50")
            .unwrap()
            .get_bg()
            .unwrap();
        assert_eq!(oklch_half.a, 128);
        assert_eq!(
            parse_classes("text-[rgb(14_165_233_/_0.5)]").unwrap().get_text_color(),
            Some(IssColor::rgba(14, 165, 233, 128))
        );
        assert_eq!(
            parse_classes("bg-[color:#0ea5e9]/[37%]").unwrap().get_bg(),
            Some(IssColor::rgba(0x0e, 0xa5, 0xe9, alpha_37_u8))
        );

        let all_22_prefixes = [
            "bg",
            "text",
            "border",
            "border-t",
            "border-r",
            "border-b",
            "border-l",
            "border-x",
            "border-y",
            "border-s",
            "border-e",
            "divide",
            "ring",
            "inset-ring",
            "outline",
            "decoration",
            "from",
            "via",
            "to",
            "shadow",
            "inset-shadow",
            "text-shadow",
            "drop-shadow",
            "fill",
            "stroke",
            "accent",
            "caret",
            "scrollbar-thumb",
            "scrollbar-track",
        ];
        for p in all_22_prefixes {
            for suffix in [
                "sky-500/50",
                "sky-500/[0.37]",
                "sky-500/[37%]",
                "[#0af]",
                "[#0af8]",
                "[#0ea5e9]",
                "[#0ea5e980]",
                "[rgb(14_165_233_/_0.5)]",
                "[oklch(0.623_0.214_259.815)]",
                "[color:#0ea5e9]/50",
                "transparent",
                "current",
                "inherit",
            ] {
                let cls = format!("{p}-{suffix}");
                let parsed = parse_classes(&cls);
                assert!(parsed.is_ok(), "color matrix failed on '{cls}': {parsed:?}");
            }
        }

        // Verify per-side border current/inherit & gradient stop current/inherit CSS emission & typed parity.
        let bs_kw = parse_classes("border border-t-current border-b-inherit").unwrap();
        assert_eq!(
            bs_kw,
            IssStyle::new().border().border_t_current().border_b_inherit()
        );
        let bs_css = bs_kw.to_inline_css();
        assert!(bs_css.contains("border-top-color: currentColor"));
        assert!(bs_css.contains("border-bottom-color: inherit"));

        let grad_kw = parse_classes("bg-linear-to-r from-current via-inherit to-sky-500/[37%]").unwrap();
        assert_eq!(
            grad_kw,
            IssStyle::new()
                .bg_linear_to_r()
                .from_current()
                .via_inherit()
                .to_color(expected_sky_37)
        );
        let grad_css = grad_kw.to_inline_css();
        assert!(grad_css.contains("currentColor, inherit,"));
    }

    #[test]
    fn milestone15_important_modifier_v4_and_v3_precedence() {
        // Tailwind v4 trailing `!` and v3 leading `!` both override later non-important utilities.
        let s1 = parse_classes("bg-red-500! bg-blue-500").unwrap();
        assert_eq!(s1.get_bg(), Some(palette::RED_500));
        assert!(s1.to_inline_css().contains("!important"));

        let s2 = parse_classes("!bg-red-500 bg-blue-500").unwrap();
        assert_eq!(s2.get_bg(), Some(palette::RED_500));
        assert_eq!(s1, s2);

        // Two important classes: later important wins.
        let s3 = parse_classes("bg-red-500! bg-emerald-500! bg-blue-500").unwrap();
        assert_eq!(s3.get_bg(), Some(palette::EMERALD_500));

        // Base `!important` beats non-important responsive/dark overrides.
        let s4 = parse_classes("p-4! md:p-8 dark:p-10").unwrap();
        let r4 = s4.resolve(1024.0, true);
        assert_eq!(r4.pad_top(), Some(16.0));

        // Responsive `!important` beats larger non-important breakpoint; larger `!important` beats smaller `!important`.
        let s5 = parse_classes("p-2 md:p-4! lg:p-8").unwrap();
        assert_eq!(s5.resolve(480.0, false).pad_top(), Some(8.0));
        assert_eq!(s5.resolve(1200.0, false).pad_top(), Some(16.0));

        let s6 = parse_classes("p-2 md:!p-4 lg:p-8!").unwrap();
        assert_eq!(s6.resolve(800.0, false).pad_top(), Some(16.0));
        assert_eq!(s6.resolve(1200.0, false).pad_top(), Some(32.0));

        // Hover `!important` overrides non-important hover.
        let s7 = parse_classes("hover:bg-sky-500! hover:bg-zinc-800").unwrap();
        assert_eq!(
            s7.resolve_with_states(800.0, false, VariantKey::HOVER).get_bg(),
            Some(palette::SKY_500)
        );

        // Reject malformed double bangs.
        assert!(parse_classes("!!p-4").is_err());
        assert!(parse_classes("p-4!!").is_err());
        assert!(parse_classes("!p-4!").is_err());
        assert!(parse_classes("!").is_err());
    }

    #[test]
    fn milestone15_bracket_safe_calc_vars_and_negative_arbitrary() {
        // Bracket-safe calc() expressions for spacing, sizing, offsets, transforms.
        assert_eq!(parse_classes("p-[calc(1rem+4px)]").unwrap().pad_top(), Some(20.0));
        assert_eq!(parse_classes("w-[calc(100px+2rem)]").unwrap().width(), Some(IssLength::Px(132.0)));
        assert_eq!(parse_classes("w-[calc(50%+25%)]").unwrap().width(), Some(IssLength::Percent(75.0)));
        assert_eq!(parse_classes("-m-[calc(8px+4px)]").unwrap().resolved_margin()[0], -12.0);
        assert_eq!(parse_classes("rotate-[calc(45deg*2)]").unwrap().get_rotate(), Some(90.0));
        assert_eq!(parse_classes("-rotate-[15deg]").unwrap().get_rotate(), Some(-15.0));

        // Negative arbitrary offsets including % and rem!
        assert_eq!(parse_classes("-m-[12px]").unwrap().resolved_margin()[0], -12.0);
        assert_eq!(parse_classes("-top-[50%]").unwrap().pos_top(), Some(IssOffset::Fraction(-1, 2)));
        assert_eq!(parse_classes("-top-[1rem]").unwrap().pos_top(), Some(IssOffset::Px(-16.0)));
        assert_eq!(
            parse_classes("-translate-x-[50%]").unwrap().get_translate_x(),
            Some(BgCoord::Percent(-50.0))
        );

        // Colons inside brackets / parens do not split as variant prefixes; remote URLs are rejected in v0.4.
        let colon_safe = parse_classes("md:bg-[color:#0ea5e9]/50 dark:bg-[url(/assets/a.png)]").unwrap();
        let resolved = colon_safe.resolve(800.0, true);
        assert_eq!(resolved.get_bg(), Some(IssColor::rgba(0x0e, 0xa5, 0xe9, 128)));
        assert!(resolved.to_inline_css().contains("/assets/a.png"));
        assert!(parse_classes("dark:bg-[url(https://example.com/a.png)]").is_err());

        // CSS variable shorthand `(--my-var)` with variants.
        let var_s = parse_classes("dark:cursor-(--my-cur) md:accent-(--brand)").unwrap();
        let var_r = var_s.resolve(800.0, true);
        assert!(var_r.to_inline_css().contains("cursor:"));
        assert!(var_r.to_inline_css().contains("accent-color: var(--brand)"));
    }

    #[test]
    fn milestone15_cross_section_variant_stress_all_15_sections() {
        // Exercises all 15 Tailwind v4 sections across sm/md/lg/xl/2xl, dark, hover, focus,
        // focus-visible, active, disabled, and stacked combinations.
        let cls = "\
            p-2 sm:p-3 md:p-4 lg:p-5 xl:p-6 2xl:p-8 \
            grid-cols-1 md:grid-cols-2 2xl:grid-cols-4 \
            flex-col lg:flex-row \
            w-full xl:max-w-4xl \
            text-sm hover:underline focus:tracking-wide \
            bg-white dark:bg-zinc-950 sm:dark:hover:bg-sky-500 \
            border border-zinc-200 dark:border-zinc-800 hover:border-dashed \
            dark:focus-visible:outline-2 dark:focus-visible:outline-sky-400 \
            shadow-sm hover:shadow-lg \
            blur-none hover:blur-xs \
            table-auto md:table-fixed \
            transition duration-150 hover:duration-300 \
            scale-100 hover:scale-105 active:translate-y-0.5 \
            cursor-default hover:cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed \
            fill-zinc-400 hover:fill-sky-400 \
            sr-only md:not-sr-only";

        let s = parse_classes(cls).unwrap();

        // Breakpoints including 2xl (1536px)
        assert_eq!(s.resolve(480.0, false).pad_top(), Some(8.0));
        assert_eq!(s.resolve(640.0, false).pad_top(), Some(12.0));
        assert_eq!(s.resolve(768.0, false).pad_top(), Some(16.0));
        assert_eq!(s.resolve(1024.0, false).pad_top(), Some(20.0));
        assert_eq!(s.resolve(1280.0, false).pad_top(), Some(24.0));
        assert_eq!(s.resolve(1536.0, false).pad_top(), Some(32.0));
        assert_eq!(
            s.resolve(1536.0, false).grid_template_columns(),
            Some(GridTemplate::RepeatEqual(4))
        );

        // Stacked sm:dark:hover + hover across all sections via resolve_with_states
        let hovered = s.resolve_with_states(800.0, true, VariantKey::HOVER);
        assert_eq!(hovered.get_bg(), Some(palette::SKY_500));
        assert_eq!(hovered.as_style_ref().decoration_line(), TextDecorationLine::UNDERLINE);
        assert_eq!(hovered.as_style_ref().border_style(), Some(BorderStyle::Dashed));
        assert_eq!(hovered.shadow(), Some(ShadowPreset::Lg));
        assert_eq!(hovered.as_style_ref().filter_blur(), Some(4.0));
        assert_eq!(hovered.get_scale_x(), Some(1.05));
        assert_eq!(hovered.compute_default().animation.unwrap().transition_duration_ms, 300.0);
        assert_eq!(hovered.as_style_ref().cursor(), Some(Cursor::Pointer));
        assert_eq!(hovered.get_svg_fill(), Some(SvgPaint::Color(palette::SKY_400)));
        assert!(!hovered.is_sr_only());

        // dark:focus-visible
        let fv_dark = s.resolve_with_states(800.0, true, VariantKey::FOCUS_VISIBLE);
        assert_eq!(fv_dark.as_style_ref().outline_width(), Some(2.0));
        assert_eq!(
            fv_dark.as_style_ref().outline_color(),
            Some(OutlineColor::Color(palette::SKY_400))
        );

        // active & disabled
        let act = s.resolve_with_states(800.0, false, VariantKey::ACTIVE);
        assert_eq!(act.get_translate_y(), Some(BgCoord::Px(2.0)));
        let dis = s.resolve_with_states(800.0, false, VariantKey::DISABLED);
        assert_eq!(dis.get_opacity(), Some(0.5));
        assert_eq!(dis.as_style_ref().cursor(), Some(Cursor::NotAllowed));

        // Typed composable stacked variants match tw parser bit-identically!
        let stacked_parsed = parse_classes("sm:dark:hover:bg-sky-500 2xl:p-8 dark:focus-visible:outline-2").unwrap();
        let stacked_typed = IssStyle::new()
            .sm(|s| s.dark(|s| s.hover(|s| s.bg(palette::SKY_500))))
            .xxl(|s| s.p(8))
            .dark_focus_visible(|s| s.outline_2());
        assert_eq!(stacked_parsed, stacked_typed);

        // mix() preserves ColdGrid and variants
        let mixed = parse_classes("grid-cols-2 gap-4")
            .unwrap()
            .mix(parse_classes("grid-rows-3 2xl:grid-cols-4").unwrap());
        assert_eq!(mixed.grid_template_columns(), Some(GridTemplate::RepeatEqual(2)));
        assert_eq!(
            mixed.as_style_ref().grid_template_rows(),
            Some(GridTemplate::RepeatEqual(3))
        );
        assert_eq!(
            mixed.resolve(1536.0, false).grid_template_columns(),
            Some(GridTemplate::RepeatEqual(4))
        );
    }

    #[test]
    fn milestone15_helpful_parse_error_diagnostics_and_typo_suggestions() {
        let e1 = parse_classes("p-4 bg-blu-500").unwrap_err();
        assert_eq!(e1.token, "bg-blu-500");
        assert!(e1.diagnostic().contains("bg-blu-500"));
        assert!(e1.diagnostic().contains("bg-blue-500"), "got: {}", e1.diagnostic());

        let e2 = parse_classes("hovr:p-4").unwrap_err();
        assert_eq!(e2.token, "hovr:p-4");
        assert!(e2.diagnostic().contains("hover:p-4"), "got: {}", e2.diagnostic());

        let e3 = parse_classes("bg-opacity-50").unwrap_err();
        assert!(e3.diagnostic().contains("bg-<color>/50"), "got: {}", e3.diagnostic());

        let e4 = parse_classes("flex-cl").unwrap_err();
        assert!(e4.diagnostic().contains("flex-col"), "got: {}", e4.diagnostic());

        let e5 = parse_classes("unknown-cls").unwrap_err();
        assert_eq!(e5.token, "unknown-cls");
        assert!(e5.diagnostic().contains("unknown-cls"));
        assert!(e5.diagnostic().contains("hint:"), "got: {}", e5.diagnostic());
    }
