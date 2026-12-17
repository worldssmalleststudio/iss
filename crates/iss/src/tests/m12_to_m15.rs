//! Tables, transforms, animations, SVG, a11y, interactivity, and Milestone 15 tests.

#[cfg(feature = "tiny-skia")]
use iced::font::Font;
use iced::widget::{Space, TextInput};
#[cfg(feature = "tiny-skia")]
use iced::Pixels;
use crate::*;

    #[test]
    fn milestone12_compile_time_macro_and_typed_builder_parity() {
        const TW_M12: TwStyle = tw!(
            "table-fixed border-separate border-spacing-x-3 border-spacing-y-1 caption-bottom \
             perspective-near perspective-origin-[25%_50%] transform-3d backface-hidden \
             translate-x-4 rotate-12 rotate-x-30 -scale-x-100 skew-x-6 origin-[10px_20px_5px] zoom-125 \
             sm:origin-[33%_75%] md:rotate-none dark:scale-none md:dark:zoom-normal"
        );
        let runtime = parse_classes(
            "table-fixed border-separate border-spacing-x-3 border-spacing-y-1 caption-bottom \
             perspective-near perspective-origin-[25%_50%] transform-3d backface-hidden \
             translate-x-4 rotate-12 rotate-x-30 -scale-x-100 skew-x-6 origin-[10px_20px_5px] zoom-125 \
             sm:origin-[33%_75%] md:rotate-none dark:scale-none md:dark:zoom-normal",
        )
        .unwrap();
        let typed_s = IssStyle::new()
            .table_fixed()
            .border_separate()
            .border_spacing_x(3)
            .border_spacing_y(1)
            .caption_bottom()
            .perspective_near()
            .perspective_origin(BgCoord::Percent(25.0), BgCoord::Percent(50.0))
            .transform_3d()
            .backface_hidden()
            .translate_x(4)
            .rotate(12)
            .rotate_x(30)
            .scale_x(-100)
            .skew_x(6)
            .origin_3d(BgCoord::Px(10.0), BgCoord::Px(20.0), 5.0)
            .zoom(125)
            .sm(|s| s.origin(BgCoord::Percent(33.0), BgCoord::Percent(75.0)))
            .md(|s| s.rotate_none())
            .dark(|s| s.scale_none())
            .variant(VariantKey::MD.union(VariantKey::DARK), |s| s.zoom_normal());

        assert_eq!(TW_M12.into_iss().to_owned(), runtime);
        assert_eq!(runtime, typed_s);
        let r_md_dark_tw = TW_M12.resolve(800.0, true);
        let r_md_dark_typed = typed_s.resolve(800.0, true);
        assert_eq!(r_md_dark_tw.to_owned(), r_md_dark_typed);
        let c_md_dark = r_md_dark_tw.compute_default();
        assert_eq!(
            c_md_dark.effects.as_ref().map(|e| e.transform_origin[2].clone()),
            Some(iss_core::values::ResolvedLength::ZERO)
        );
        assert!(c_md_dark.effects.as_ref().is_none_or(|e| {
            !e.transforms.iter().any(|op| {
                matches!(
                    op,
                    iss_core::values::TransformOp::Rotate3d(_, _, _, _)
                        | iss_core::values::TransformOp::Scale3d(_, _, _)
                )
            })
        }));
        assert_eq!(c_md_dark.layout.zoom, 1.0);
    }

    #[test]
    fn milestone13_macro_animations_transitions_svg_and_a11y() {
        // 1. Compile-time tw!() == parse_classes == typed builders across Sections 11, 14, 15
        const TW_M13: TwStyle = tw!(
            "transition-all transition-discrete duration-400 ease-in-out delay-100 animate-spin \
             fill-amber-400/70 stroke-emerald-500 stroke-[3px] forced-color-adjust-none sr-only \
             sm:not-sr-only md:transition-none dark:animate-none dark:fill-none dark:stroke-none"
        );
        let runtime = parse_classes(
            "transition-all transition-discrete duration-400 ease-in-out delay-100 animate-spin \
             fill-amber-400/70 stroke-emerald-500 stroke-[3px] forced-color-adjust-none sr-only \
             sm:not-sr-only md:transition-none dark:animate-none dark:fill-none dark:stroke-none",
        )
        .unwrap();
        let typed_s = IssStyle::new()
            .transition_all()
            .transition_discrete()
            .duration(400)
            .ease_in_out()
            .delay_100()
            .animate_spin()
            .fill(palette::AMBER_400.alpha(70))
            .stroke(palette::EMERALD_500)
            .stroke_width_px(3)
            .forced_color_adjust_none()
            .sr_only()
            .sm(|s| s.not_sr_only())
            .md(|s| s.transition_none())
            .dark(|s| s.animate_none().fill_none().stroke_none());
        assert_eq!(TW_M13.into_iss().into_owned(), runtime);
        assert_eq!(runtime, typed_s);

        // 2. Cubic-bezier & steps math checks
        assert!((eval_cubic_bezier(0.4, 0.0, 0.2, 1.0, 0.0) - 0.0).abs() < 1e-6);
        assert!((eval_cubic_bezier(0.4, 0.0, 0.2, 1.0, 1.0) - 1.0).abs() < 1e-6);
        let mid_eio = eval_cubic_bezier(0.4, 0.0, 0.2, 1.0, 0.5);
        assert!(mid_eio > 0.7 && mid_eio < 0.85, "ease-in-out(0.5) should be ~0.80, got {mid_eio}");
        assert!((eval_steps(4, StepPosition::JumpEnd, 0.3) - 0.25).abs() < 1e-5);
        assert!((eval_steps(4, StepPosition::JumpStart, 0.3) - 0.5).abs() < 1e-5);

        // 3. Keyframe evaluations (spin, pulse, ping, bounce) + IssContext::with_animation_time
        let ctx_spin = IssContext::new(480.0).with_animation_time(0.25);
        let spun = ctx_spin.resolve(tw!("w-10 h-10 bg-sky-500 animate-spin"));
        let spun_rot = spun.compute_default().effects.as_ref().and_then(|e| {
            e.transforms.iter().find_map(|op| match *op {
                iss_core::values::TransformOp::Rotate3d(_, _, z, deg) if z.abs() > 0.5 => Some(deg),
                _ => None,
            })
        });
        assert!((spun_rot.unwrap() - 90.0).abs() < 0.1);

        let pulsed = eval_animation(tw!("w-10 h-10 bg-sky-500 animate-pulse"), 1.0);
        assert!((pulsed.get_opacity().unwrap() - 0.5).abs() < 0.01);

        let pinged = eval_animation(tw!("w-10 h-10 bg-sky-500 animate-ping"), 0.75);
        let ping_sx = pinged.compute_default().effects.as_ref().and_then(|e| {
            e.transforms.iter().find_map(|op| match *op {
                iss_core::values::TransformOp::Scale3d(sx, _, _) => Some(sx),
                _ => None,
            })
        });
        assert!((ping_sx.unwrap() - 2.0).abs() < 0.01);
        assert!(pinged.get_opacity().unwrap() < 0.01);

        let bounced = eval_animation(tw!("w-10 h-10 bg-sky-500 animate-bounce"), 0.0);
        let bounce_ty = |s: &IssStyle| -> Option<f32> {
            s.compute_default().effects.as_ref().and_then(|e| {
                e.transforms.iter().find_map(|op| match *op {
                    iss_core::values::TransformOp::TranslatePct(_, y) => Some(y),
                    iss_core::values::TransformOp::Translate3d(_, y, _) => Some(y),
                    _ => None,
                })
            })
        };
        assert_eq!(bounce_ty(&bounced), Some(-25.0));
        let bounced_mid = eval_animation(tw!("w-10 h-10 bg-sky-500 animate-bounce"), 0.5);
        assert!(bounce_ty(&bounced_mid).unwrap_or(0.0).abs() < 1e-4);

        // 4. Transition interpolation honors duration, delay, ease, and transition-property
        let from_s = tw!("w-16 h-10 bg-sky-500 opacity-100 transition-all duration-400 ease-in-out");
        let to_s = tw!("w-32 h-10 bg-emerald-500 opacity-50 transition-all duration-400 ease-in-out");
        let mid_s = interpolate_styles(from_s, to_s, 200.0);
        assert!(matches!(mid_s.width(), Some(IssLength::Px(w)) if w > 100.0 && w < 125.0));
        assert!(mid_s.get_opacity().unwrap() < 0.7 && mid_s.get_opacity().unwrap() > 0.52);

        // `transition-colors` must NOT interpolate width
        let from_c = tw!("w-16 bg-sky-500 transition-colors duration-400 ease-linear");
        let to_c = tw!("w-32 bg-emerald-500 transition-colors duration-400 ease-linear");
        let mid_c = interpolate_styles(from_c, to_c, 200.0);
        assert_eq!(mid_c.width(), Some(IssLength::Px(128.0)));
        assert_ne!(mid_c.get_bg(), from_c.as_style_ref().bg());
        assert_ne!(mid_c.get_bg(), to_c.as_style_ref().bg());

        // 5. Simple widgets remain on FeatureFlags::NONE fast path when using transition-* / forced-color-adjust-*
        assert_eq!(
            tw!("p-4 bg-zinc-900 rounded-xl transition duration-300 ease-out forced-color-adjust-none")
                .features(),
            FeatureFlags::NONE
        );
    }

    #[test]
    fn milestone13_opt_transition_defaults_fast_paths_and_cold_isolation() {
        // 1. Tailwind v4 default 150ms duration + cubic-bezier(0.4, 0, 0.2, 1) when only `transition` is specified
        let from_def = tw!("opacity-0 transition");
        let to_def = tw!("opacity-100 transition");
        let mid_def = interpolate_styles(from_def, to_def, 75.0);
        let expected_eio = eval_cubic_bezier(0.4, 0.0, 0.2, 1.0, 0.5);
        assert!(
            (mid_def.get_opacity().unwrap() - expected_eio).abs() < 1e-4,
            "default transition must use 150ms + cubic-bezier(0.4, 0, 0.2, 1)"
        );

        // 2. Non-transition ColdMotionSvg fields on `to` (e.g. `fill-emerald-500`) must NOT shadow `from`'s transition
        let from_svg = tw!("fill-sky-500 transition-colors duration-400 ease-linear");
        let to_svg = tw!("fill-emerald-500");
        let mid_svg = interpolate_styles(from_svg, to_svg, 200.0);
        assert_ne!(mid_svg.svg_fill(), from_svg.into_iss().svg_fill());
        assert_ne!(mid_svg.svg_fill(), to_svg.into_iss().svg_fill());

        // 3. `duration-initial` and `transition-none` snap immediately
        let from_init = tw!("opacity-0 transition duration-initial");
        let to_init = tw!("opacity-100 transition duration-initial");
        assert_eq!(interpolate_styles(from_init, to_init, 10.0).get_opacity(), Some(1.0));

        let from_none = tw!("opacity-0 transition-none duration-500");
        let to_none = tw!("opacity-100 transition-none duration-500");
        assert_eq!(interpolate_styles(from_none, to_none, 250.0).get_opacity(), Some(1.0));

        // 4. Linear 0-iteration fast paths in eval_cubic_bezier
        for &t in &[0.0_f32, 0.125, 0.5, 0.875, 1.0] {
            assert!((eval_cubic_bezier(0.0, 0.0, 1.0, 1.0, t) - t).abs() < 1e-6);
            assert!((eval_cubic_bezier(0.25, 0.25, 0.75, 0.75, t) - t).abs() < 1e-6);
        }

        // 5. No transform/filter/mask ops allocated when interpolating color + opacity styles
        let from_col = tw!("bg-sky-500 opacity-50 transition duration-200");
        let to_col = tw!("bg-emerald-500 opacity-100 transition duration-200");
        let mid_col = interpolate_styles(from_col, to_col, 100.0);
        assert!(
            !mid_col.prop_mask().contains(iss_core::schema::PropId::Transform)
                && mid_col.compute_default().effects.as_ref().is_none_or(|e| {
                    e.transforms.is_empty()
                        && e.filters.is_empty()
                        && e.backdrop_filters.is_empty()
                        && e.mask.is_empty()
                }),
            "interpolating colors/opacity must not synthesize transforms/filters/masks"
        );
    }

    #[test]
    fn milestone14_interactivity_dual_surface_variants_mix_and_css() {
        // 1. All 20 Interactivity pages (#161..#180) match across tw!(), parse_classes, typed builders, and CSS!
        let cls = "accent-sky-500 appearance-none caret-rose-500 scheme-dark cursor-pointer \
                   field-sizing-content pointer-events-none resize-y scroll-smooth \
                   scrollbar-thin scrollbar-thumb-sky-500 scrollbar-track-zinc-800 scrollbar-gutter-stable \
                   scroll-m-4 -scroll-mt-2 scroll-p-3 scroll-px-6 \
                   snap-x snap-mandatory snap-center snap-always \
                   touch-pan-x touch-pinch-zoom select-none will-change-transform";
        let compiled = tw!(
            "accent-sky-500 appearance-none caret-rose-500 scheme-dark cursor-pointer \
             field-sizing-content pointer-events-none resize-y scroll-smooth \
             scrollbar-thin scrollbar-thumb-sky-500 scrollbar-track-zinc-800 scrollbar-gutter-stable \
             scroll-m-4 -scroll-mt-2 scroll-p-3 scroll-px-6 \
             snap-x snap-mandatory snap-center snap-always \
             touch-pan-x touch-pinch-zoom select-none will-change-transform"
        );
        let parsed = parse_classes(cls).unwrap();
        let typed = IssStyle::new()
            .accent(palette::SKY_500)
            .appearance_none()
            .caret(palette::ROSE_500)
            .scheme_dark()
            .cursor_pointer()
            .field_sizing_content()
            .pointer_events_none()
            .resize_y()
            .scroll_smooth()
            .scrollbar_thin()
            .scrollbar_thumb(palette::SKY_500)
            .scrollbar_track(palette::ZINC_800)
            .scrollbar_gutter_stable()
            .scroll_m(4)
            .scroll_mt(-2)
            .scroll_p(3)
            .scroll_px(6)
            .snap_x()
            .snap_mandatory()
            .snap_center()
            .snap_always()
            .touch_pan_x()
            .touch_pinch_zoom()
            .select_none()
            .will_change_transform();

        assert_eq!(compiled, parsed);
        assert_eq!(compiled, typed);
        assert_eq!(core::mem::size_of::<TwStyle>(), 8);

        let css = crate::to_inline_css(compiled.to_style());
        for expected in [
            "accent-color: #00a6f4",
            "appearance: none",
            "caret-color: #ff2056",
            "color-scheme: dark",
            "cursor: pointer",
            "field-sizing: content",
            "pointer-events: none",
            "resize: vertical",
            "scroll-behavior: smooth",
            "scrollbar-color: #00a6f4 #27272a",
            "scrollbar-width: thin",
            "scrollbar-gutter: stable",
            "scroll-margin-top: -8px",
            "scroll-margin-right: 16px",
            "scroll-padding-left: 24px",
            "scroll-padding-top: 12px",
            "scroll-snap-align: center",
            "scroll-snap-stop: always",
            "scroll-snap-type: x mandatory",
            "touch-action: pan-x pinch-zoom",
            "user-select: none",
            "will-change: transform",
        ] {
            assert!(css.contains(expected), "missing '{expected}' in CSS: {css}");
        }

        // 2. Responsive / dark / hover VariantEntry overlays & resets
        let var_tw = tw!(
            "accent-sky-500 dark:accent-emerald-400 \
             scheme-light dark:scheme-dark \
             cursor-default hover:cursor-pointer \
             pointer-events-none md:pointer-events-auto \
             snap-x snap-mandatory md:snap-none \
             select-none dark:select-auto \
             touch-pan-x dark:touch-none"
        );
        let var_typed = IssStyle::new()
            .accent(palette::SKY_500)
            .scheme_light()
            .cursor_default()
            .pointer_events_none()
            .snap_x()
            .snap_mandatory()
            .select_none()
            .touch_pan_x()
            .dark(|s| {
                s.accent(palette::EMERALD_400)
                    .scheme_dark()
                    .select_auto()
                    .touch_none()
            })
            .hover(|s| s.cursor_pointer())
            .md(|s| s.pointer_events_auto().snap_none());
        assert_eq!(var_tw, var_typed);

        let narrow_light = var_tw.resolve(480.0, false);
        assert_eq!(narrow_light.accent_color(), Some(AccentColor::Color(palette::SKY_500)));
        assert_eq!(narrow_light.color_scheme(), Some(ColorScheme::Light));
        assert_eq!(narrow_light.pointer_events(), Some(PointerEvents::None));
        assert_eq!(narrow_light.scroll_snap_type(), Some(ScrollSnapType::X));
        assert_eq!(narrow_light.user_select(), Some(UserSelect::None));
        assert_eq!(narrow_light.touch_action(), TouchAction::PAN_X);
        assert_eq!(
            narrow_light.resolve_with_states(480.0, false, VariantKey::HOVER).cursor(),
            Some(Cursor::Pointer)
        );

        let wide_dark = var_tw.resolve(800.0, true);
        assert_eq!(wide_dark.accent_color(), Some(AccentColor::Color(palette::EMERALD_400)));
        assert_eq!(wide_dark.color_scheme(), Some(ColorScheme::Dark));
        assert_eq!(wide_dark.pointer_events(), Some(PointerEvents::Auto));
        assert_eq!(wide_dark.scroll_snap_type(), Some(ScrollSnapType::None));
        assert_eq!(wide_dark.user_select(), Some(UserSelect::Auto));
        assert_eq!(wide_dark.touch_action(), TouchAction::NONE);

        // 3. `IssStyle::mix()` overlay semantics
        let base = tw!("cursor-grab pointer-events-none select-none scrollbar-thin scrollbar-thumb-sky-500");
        let over = tw!("cursor-grabbing pointer-events-auto select-text scrollbar-none");
        let mixed = base.mix(over);
        assert_eq!(mixed.cursor(), Some(Cursor::Grabbing));
        assert_eq!(mixed.get_pointer_events(), Some(PointerEvents::Auto));
        assert_eq!(mixed.user_select(), Some(UserSelect::Text));
        assert_eq!(mixed.scrollbar_width(), Some(ScrollbarWidth::None));
        assert_eq!(
            mixed.compute_default().interaction.scrollbar_color,
            iss_core::values::ResolvedScrollbarColors::Custom {
                thumb: palette::SKY_500,
                track: IssColor::TRANSPARENT,
            }
        );

        // 4. All 37 cursor variants map cleanly to Iced mouse::Interaction
        use iced::mouse::Interaction;
        let expected_cursors = [
            (Cursor::Auto, Interaction::None),
            (Cursor::Default, Interaction::Idle),
            (Cursor::Pointer, Interaction::Pointer),
            (Cursor::Wait, Interaction::Wait),
            (Cursor::Text, Interaction::Text),
            (Cursor::Move, Interaction::Move),
            (Cursor::Help, Interaction::Help),
            (Cursor::NotAllowed, Interaction::NotAllowed),
            (Cursor::None, Interaction::Hidden),
            (Cursor::ContextMenu, Interaction::Pointer),
            (Cursor::Progress, Interaction::Progress),
            (Cursor::Cell, Interaction::Cell),
            (Cursor::Crosshair, Interaction::Crosshair),
            (Cursor::VerticalText, Interaction::Text),
            (Cursor::Alias, Interaction::Copy),
            (Cursor::Copy, Interaction::Copy),
            (Cursor::NoDrop, Interaction::NotAllowed),
            (Cursor::Grab, Interaction::Grab),
            (Cursor::Grabbing, Interaction::Grabbing),
            (Cursor::AllScroll, Interaction::Move),
            (Cursor::ColResize, Interaction::ResizingHorizontally),
            (Cursor::RowResize, Interaction::ResizingVertically),
            (Cursor::NResize, Interaction::ResizingVertically),
            (Cursor::EResize, Interaction::ResizingHorizontally),
            (Cursor::SResize, Interaction::ResizingVertically),
            (Cursor::WResize, Interaction::ResizingHorizontally),
            (Cursor::NeResize, Interaction::ResizingDiagonallyUp),
            (Cursor::NwResize, Interaction::ResizingDiagonallyDown),
            (Cursor::SeResize, Interaction::ResizingDiagonallyDown),
            (Cursor::SwResize, Interaction::ResizingDiagonallyUp),
            (Cursor::EwResize, Interaction::ResizingHorizontally),
            (Cursor::NsResize, Interaction::ResizingVertically),
            (Cursor::NeswResize, Interaction::ResizingDiagonallyUp),
            (Cursor::NwseResize, Interaction::ResizingDiagonallyDown),
            (Cursor::ZoomIn, Interaction::ZoomIn),
            (Cursor::ZoomOut, Interaction::ZoomOut),
            (Cursor::Custom, Interaction::Pointer),
        ];
        for (cur, expected) in expected_cursors {
            assert_eq!(cursor_to_iced_interaction(cur), expected, "cursor {cur:?}");
        }
        assert_eq!(
            cursor_with_custom_to_iced_interaction(Cursor::Custom, Some("url(hand.cur), grab")),
            Interaction::Grab
        );

        // 5. Simple cards stay on FeatureFlags::NONE fast path (0 interactivity overhead)
        let plain = tw!("p-4 bg-zinc-900 border border-zinc-800 rounded-xl");
        assert_eq!(plain.features(), FeatureFlags::NONE);
        assert!(!plain.to_style().prop_mask().contains(iss_core::schema::PropId::Cursor));

        // 6. Scroll snap target solver, scrollbar snapshot & control helper checks
        let items = [(0.0, 100.0), (116.0, 100.0), (232.0, 100.0)];
        let snapped = snap_offset_for_items(
            100.0,
            &items,
            200.0,
            ScrollSnapAlign::Start,
            16.0,
            0.0,
            ScrollSnapStrictness::Mandatory,
        );
        assert!((snapped - 100.0).abs() < 1e-4, "expected 100.0 (116 - 16), got {snapped}");

        let sb_style = tw!("overflow-y-auto scrollbar-thin scrollbar-thumb-sky-500 scrollbar-track-zinc-800 scrollbar-gutter-both");
        let sb_snap = ScrollbarStyleSnapshot::from_style(&sb_style.into_iss());
        assert_eq!(sb_snap.width_mode, Some(ScrollbarWidth::Thin));
        assert_eq!(sb_snap.thumb_color, Some(to_iced_color(palette::SKY_500)));
        assert_eq!(sb_snap.track_color, Some(to_iced_color(palette::ZINC_800)));
        assert_eq!(scrollbar_gutter_insets(&sb_style.into_iss()), (8.0, 8.0));

        let _cb: iced::widget::Checkbox<'_, (), iced::Theme, iced::Renderer> =
            checkbox_tw("Enable", true, tw!("accent-sky-500 scheme-dark text-xs text-white"));
        let _sb: Element<'_, (), iced::Theme, iced::Renderer> =
            scroll_box_tw(Space::new(), tw!("w-40 h-24 overflow-y-auto scrollbar-thin scrollbar-thumb-sky-500 scroll-p-2"));
        let _inp: TextInput<'_, (), iced::Theme, iced::Renderer> =
            input_tw("Type", "", tw!("caret-rose-500 field-sizing-content appearance-none"));
    }

    #[cfg(feature = "tiny-skia")]
    #[test]
    fn milestone14_iss_box_cursor_and_pointer_events_runtime_behavior() {
        use iced::advanced::layout::Limits;
        use iced::advanced::widget::Tree;
        use iced::advanced::{Clipboard, Shell};
        use iced::{event, mouse, Event, Point, Rectangle, Size};

        struct NoopClipboard;
        impl Clipboard for NoopClipboard {
            fn read(&self, _kind: iced::advanced::clipboard::Kind) -> Option<String> { None }
            fn write(&mut self, _kind: iced::advanced::clipboard::Kind, _contents: String) {}
        }

        let renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
        let viewport = Rectangle::new(Point::ORIGIN, Size::new(300.0, 200.0));
        let limits = Limits::new(Size::ZERO, Size::new(300.0, 200.0));

        // 1. Verify IssBox::mouse_interaction returns exact cursor interaction when hovered
        let mut cursor_box: Element<'_, &'static str, iced::Theme, iced_tiny_skia::Renderer> =
            box_tw(Space::new(), tw!("w-24 h-12 cursor-grab bg-sky-500"));
        let mut tree = Tree::new(cursor_box.as_widget());
        let layout_node = cursor_box.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let layout = iced::advanced::Layout::new(&layout_node);

        let inside = mouse::Cursor::Available(Point::new(20.0, 20.0));
        let outside = mouse::Cursor::Available(Point::new(200.0, 150.0));
        assert_eq!(
            cursor_box.as_widget().mouse_interaction(&tree, layout, inside, &viewport, &renderer),
            mouse::Interaction::Grab
        );
        assert_eq!(
            cursor_box.as_widget().mouse_interaction(&tree, layout, outside, &viewport, &renderer),
            mouse::Interaction::None
        );

        // 2. Verify `pointer-events-none` suppresses clicks AND cursor interaction on a child Button
        let blocked_btn = button_tw(Space::new().width(80).height(32), tw!("w-20 h-8 bg-sky-500")).on_press("blocked");
        let mut blocked_box: Element<'_, &'static str, iced::Theme, iced_tiny_skia::Renderer> =
            box_tw(blocked_btn, tw!("w-24 h-12 pointer-events-none cursor-pointer"));
        let mut blocked_tree = Tree::new(blocked_box.as_widget());
        let blocked_node = blocked_box.as_widget_mut().layout(&mut blocked_tree, &renderer, &limits);
        let blocked_layout = iced::advanced::Layout::new(&blocked_node);

        assert_eq!(
            blocked_box.as_widget().mouse_interaction(
                &blocked_tree,
                blocked_layout,
                inside,
                &viewport,
                &renderer,
            ),
            mouse::Interaction::None,
            "pointer-events-none must suppress mouse_interaction"
        );

        let mut msgs = Vec::new();
        let mut clip = NoopClipboard;
        let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let release = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
        let mut shell1 = Shell::new(&mut msgs);
        blocked_box.as_widget_mut().update(
            &mut blocked_tree,
            &press,
            blocked_layout,
            inside,
            &renderer,
            &mut clip,
            &mut shell1,
            &viewport,
        );
        let s1 = shell1.event_status();
        let mut shell2 = Shell::new(&mut msgs);
        blocked_box.as_widget_mut().update(
            &mut blocked_tree,
            &release,
            blocked_layout,
            inside,
            &renderer,
            &mut clip,
            &mut shell2,
            &viewport,
        );
        let s2 = shell2.event_status();
        assert_eq!(s1, event::Status::Ignored);
        assert_eq!(s2, event::Status::Ignored);
        assert!(msgs.is_empty(), "pointer-events-none must suppress button clicks");

        // 3. Verify nested `pointer-events-auto` descendant inside `pointer-events-none` opts back IN
        // while a plain sibling button inside the same `pointer-events-none` parent stays suppressed!
        let sibling_blocked = button_tw(Space::new().width(60).height(32), tw!("w-[60px] h-8 bg-rose-500"))
            .on_press("sibling_blocked");
        let child_enabled = box_tw(
            button_tw(Space::new().width(60).height(32), tw!("w-[60px] h-8 bg-emerald-500"))
                .on_press("child_enabled"),
            tw!("pointer-events-auto cursor-zoom-in"),
        );
        let mut layered: Element<'_, &'static str, iced::Theme, iced_tiny_skia::Renderer> = box_tw(
            row_tw(vec![sibling_blocked.into(), child_enabled], tw!("gap-2")),
            tw!("w-48 h-12 pointer-events-none"),
        );
        let mut layered_tree = Tree::new(layered.as_widget());
        let layered_node = layered.as_widget_mut().layout(&mut layered_tree, &renderer, &limits);
        let layered_layout = iced::advanced::Layout::new(&layered_node);

        // Over sibling_blocked (x=20, y=16): still suppressed!
        let over_sibling = mouse::Cursor::Available(Point::new(20.0, 16.0));
        assert_eq!(
            layered.as_widget().mouse_interaction(
                &layered_tree,
                layered_layout,
                over_sibling,
                &viewport,
                &renderer,
            ),
            mouse::Interaction::None
        );
        let mut sib_msgs = Vec::new();
        {
            let mut sib_shell = Shell::new(&mut sib_msgs);
            layered.as_widget_mut().update(
                &mut layered_tree,
                &press,
                layered_layout,
                over_sibling,
                &renderer,
                &mut clip,
                &mut sib_shell,
                &viewport,
            );
        }
        {
            let mut sib_shell = Shell::new(&mut sib_msgs);
            layered.as_widget_mut().update(
                &mut layered_tree,
                &release,
                layered_layout,
                over_sibling,
                &renderer,
                &mut clip,
                &mut sib_shell,
                &viewport,
            );
        }
        assert!(sib_msgs.is_empty(), "plain sibling inside pointer-events-none must stay blocked");

        // Over child_enabled (x=90, y=16): opted back in via pointer-events-auto!
        // Authored `cursor-zoom-in` on the `pointer-events-auto` wrapper inherits over
        // the native Button's default `Pointer` cursor while still allowing clicks through.
        let over_enabled = mouse::Cursor::Available(Point::new(90.0, 16.0));
        assert_eq!(
            layered.as_widget().mouse_interaction(
                &layered_tree,
                layered_layout,
                over_enabled,
                &viewport,
                &renderer,
            ),
            mouse::Interaction::ZoomIn,
            "nested pointer-events-auto wrapper must restore interaction and honor authored cursor-zoom-in"
        );
        let mut ok_msgs = Vec::new();
        let st_p = {
            let mut ok_shell = Shell::new(&mut ok_msgs);
            layered.as_widget_mut().update(
                &mut layered_tree,
                &press,
                layered_layout,
                over_enabled,
                &renderer,
                &mut clip,
                &mut ok_shell,
                &viewport,
            );
            ok_shell.event_status()
        };
        let st_r = {
            let mut ok_shell = Shell::new(&mut ok_msgs);
            layered.as_widget_mut().update(
                &mut layered_tree,
                &release,
                layered_layout,
                over_enabled,
                &renderer,
                &mut clip,
                &mut ok_shell,
                &viewport,
            );
            ok_shell.event_status()
        };
        assert_eq!(st_p, event::Status::Captured);
        assert_eq!(st_r, event::Status::Captured);
        assert_eq!(ok_msgs, vec!["child_enabled"]);

        // 4. Verify nested `pointer-events-auto` wrapping non-button widget returns its own `cursor-zoom-in`
        let mut zoom_child: Element<'_, &'static str, iced::Theme, iced_tiny_skia::Renderer> =
            box_tw(
                box_tw(Space::new().width(60).height(32), tw!("w-[60px] h-8 pointer-events-auto cursor-zoom-in")),
                tw!("w-32 h-12 pointer-events-none"),
            );
        let mut z_tree = Tree::new(zoom_child.as_widget());
        let z_node = zoom_child.as_widget_mut().layout(&mut z_tree, &renderer, &limits);
        let z_layout = iced::advanced::Layout::new(&z_node);
        assert_eq!(
            zoom_child.as_widget().mouse_interaction(
                &z_tree,
                z_layout,
                mouse::Cursor::Available(Point::new(20.0, 16.0)),
                &viewport,
                &renderer,
            ),
            mouse::Interaction::ZoomIn
        );

        // 5. M14.opt: `hover:cursor-pointer` WITHOUT a base `cursor-*` must still route
        // through `IssBox` and return `Interaction::Pointer` on hover!
        let mut hover_only: Element<'_, &'static str, iced::Theme, iced_tiny_skia::Renderer> =
            box_tw(Space::new().width(80).height(32), tw!("w-20 h-8 hover:cursor-pointer"));
        let mut h_tree = Tree::new(hover_only.as_widget());
        let h_node = hover_only.as_widget_mut().layout(&mut h_tree, &renderer, &limits);
        let h_layout = iced::advanced::Layout::new(&h_node);
        assert_eq!(
            hover_only.as_widget().mouse_interaction(
                &h_tree,
                h_layout,
                mouse::Cursor::Available(Point::new(16.0, 16.0)),
                &viewport,
                &renderer,
            ),
            mouse::Interaction::Pointer,
            "hover:cursor-pointer without base cursor must return Pointer when hovered"
        );
        assert_eq!(
            hover_only.as_widget().mouse_interaction(
                &h_tree,
                h_layout,
                mouse::Cursor::Available(Point::new(200.0, 200.0)),
                &viewport,
                &renderer,
            ),
            mouse::Interaction::None
        );

        // 6. M14.opt: 3-level nesting `pointer-events-none` -> `pointer-events-auto` -> `pointer-events-none`
        // must re-suppress the innermost child while keeping the middle level interactive.
        let inner_suppressed = box_tw(
            button_tw(Space::new().width(40).height(24), tw!("w-10 h-6 bg-rose-500")).on_press("inner_blocked"),
            tw!("pointer-events-none cursor-grab"),
        );
        let middle_enabled = box_tw(
            inner_suppressed,
            tw!("w-24 h-12 pointer-events-auto cursor-zoom-out"),
        );
        let mut tri_nested: Element<'_, &'static str, iced::Theme, iced_tiny_skia::Renderer> =
            box_tw(middle_enabled, tw!("w-32 h-16 pointer-events-none"));
        let mut tri_tree = Tree::new(tri_nested.as_widget());
        let tri_node = tri_nested.as_widget_mut().layout(&mut tri_tree, &renderer, &limits);
        let tri_layout = iced::advanced::Layout::new(&tri_node);

        // Over inner_suppressed (x=10, y=10): innermost button is blocked, middle's ZoomOut applies
        let over_inner = mouse::Cursor::Available(Point::new(10.0, 10.0));
        assert_eq!(
            tri_nested.as_widget().mouse_interaction(
                &tri_tree,
                tri_layout,
                over_inner,
                &viewport,
                &renderer,
            ),
            mouse::Interaction::ZoomOut,
            "inner pointer-events-none must suppress its button and fall through to middle pointer-events-auto cursor"
        );
        let mut tri_msgs = Vec::new();
        let p_ev = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        let r_ev = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
        {
            let mut tri_shell = Shell::new(&mut tri_msgs);
            tri_nested.as_widget_mut().update(
                &mut tri_tree,
                &p_ev,
                tri_layout,
                over_inner,
                &renderer,
                &mut clip,
                &mut tri_shell,
                &viewport,
            );
        }
        {
            let mut tri_shell = Shell::new(&mut tri_msgs);
            tri_nested.as_widget_mut().update(
                &mut tri_tree,
                &r_ev,
                tri_layout,
                over_inner,
                &renderer,
                &mut clip,
                &mut tri_shell,
                &viewport,
            );
        }
        assert!(
            tri_msgs.is_empty(),
            "innermost pointer-events-none inside pointer-events-auto must block button presses"
        );
    }

    #[test]
    fn milestone15_tw_macro_new_features_and_compactness() {
        // Verify compile-time tw!() handles trailing `!`, `2xl:`, `focus-visible:`, `calc()`,
        // `/[37%]`, `oklch()`, stacked variants, and zero optional slabs on simple styles.
        let simple = tw!("p-4 bg-zinc-900 rounded-xl").to_style();
        assert!(simple.compute_default().effects.is_none());
        assert!(simple.compute_default().animation.is_none());
        assert!(simple.compute_default().text.reset.is_none());
        assert!(!simple.has_conditional_decls());

        let grid_only = tw!("grid grid-cols-3 gap-2").to_style();
        assert!(grid_only.compute_default().effects.is_none());
        assert!(grid_only.grid_template_columns().is_some());

        let rich = tw!(
            "p-[calc(1rem+4px)] bg-sky-500/[37%] bg-red-500! bg-blue-500 \
             2xl:p-8 sm:dark:hover:bg-amber-500 sm:dark:hover:bg-emerald-500! dark:focus-visible:outline-2"
        );
        assert_eq!(rich.as_style_ref().pad_top(), Some(20.0));
        assert_eq!(rich.as_style_ref().bg(), Some(palette::RED_500));
        assert_eq!(rich.resolve(1536.0, false).pad_top(), Some(32.0));
        assert_eq!(
            rich.resolve_with_states(800.0, true, VariantKey::HOVER).bg(),
            Some(palette::EMERALD_500)
        );
        // Non-important hover does NOT beat base `!important`
        let imp_wins = tw!("bg-red-500! sm:dark:hover:bg-emerald-500");
        assert_eq!(
            imp_wins.resolve_with_states(800.0, true, VariantKey::HOVER).bg(),
            Some(palette::RED_500)
        );
        assert_eq!(
            rich.resolve_with_states(800.0, true, VariantKey::FOCUS_VISIBLE).outline_width(),
            Some(2.0)
        );
    }

    #[test]
    fn wave15_transition_property_mask_isolation_and_trs_transform_interp() {
        use iss_core::values::TransformOp;

        // 1. Exact per-PropId mask isolation: [transition-property:padding,gap] must interpolate
        // padding and gap while snapping border-radius and background-color immediately to `to`.
        let from_pg = parse_classes(
            "[transition-property:padding,gap] [transition-duration:400ms] [transition-timing-function:linear] \
             p-1 gap-1 bg-slate-800 rounded-none",
        )
        .unwrap();
        let to_pg = parse_classes(
            "[transition-property:padding,gap] [transition-duration:400ms] [transition-timing-function:linear] \
             p-5 gap-5 bg-emerald-600 rounded-2xl",
        )
        .unwrap();
        let mid_pg = interpolate_styles(&from_pg, &to_pg, 200.0);
        assert!((mid_pg.pad_top().unwrap() - 12.0).abs() < 0.05, "padding must lerp 4 -> 20 = 12");
        assert!((mid_pg.as_style_ref().gap_x().unwrap() - 12.0).abs() < 0.05, "gap must lerp 4 -> 20 = 12");
        assert_eq!(mid_pg.get_bg(), Some(palette::EMERALD_600), "bg must snap to target");
        let r_pg = mid_pg.as_style_ref().authored_border_radius().as_authored_raw();
        assert!((r_pg[0] - 16.0).abs() < 0.05, "border-radius must snap to 16px, got {}", r_pg[0]);

        // 2. Inverse isolation: [transition-property:border-radius] must interpolate border-radius
        // while snapping padding and gap immediately to `to`.
        let from_r = parse_classes(
            "[transition-property:border-radius] [transition-duration:400ms] [transition-timing-function:linear] \
             rounded-none p-1 gap-1",
        )
        .unwrap();
        let to_r = parse_classes(
            "[transition-property:border-radius] [transition-duration:400ms] [transition-timing-function:linear] \
             rounded-2xl p-5 gap-5",
        )
        .unwrap();
        let mid_r = interpolate_styles(&from_r, &to_r, 200.0);
        let r_mid = mid_r.as_style_ref().authored_border_radius().as_authored_raw();
        assert!((r_mid[0] - 8.0).abs() < 0.05, "border-radius must lerp 0 -> 16 = 8, got {}", r_mid[0]);
        assert!((mid_r.pad_top().unwrap() - 20.0).abs() < 0.05, "padding must snap to 20px");
        assert!((mid_r.as_style_ref().gap_x().unwrap() - 20.0).abs() < 0.05, "gap must snap to 20px");

        // 3. Canonical TRS slot-aligned interpolation: omitted identity translate-x-0/rotate-0 on
        // `from` must NOT snap `translate-x-6` / `rotate-12` to 100% or start `scale-90` at 1.0.
        let from_t = parse_classes(
            "transition-transform duration-400 ease-linear translate-x-0 rotate-0 scale-90",
        )
        .unwrap();
        let to_t = parse_classes(
            "transition-transform duration-400 ease-linear translate-x-6 rotate-12 scale-110",
        )
        .unwrap();
        let mid_t = interpolate_styles(&from_t, &to_t, 200.0).compute_default();
        let ops = &mid_t.effects.as_ref().expect("effects").transforms;
        assert_eq!(ops.len(), 2, "scale 0.9->1.1 at 50% is identity 1.0, translate=12px & rotate=6deg remain");
        assert!(
            matches!(ops.as_slice()[0], TransformOp::Translate3d(tx, 0.0, 0.0) if (tx - 12.0).abs() < 0.05),
            "expected Translate3d(12,0,0), got {:?}",
            ops.as_slice()[0]
        );
        assert!(
            matches!(ops.as_slice()[1], TransformOp::Rotate3d(0.0, 0.0, 1.0, deg) if (deg - 6.0).abs() < 0.05),
            "expected Rotate3d(0,0,1,6), got {:?}",
            ops.as_slice()[1]
        );

        let q_t = interpolate_styles(&from_t, &to_t, 100.0).compute_default();
        let q_ops = &q_t.effects.as_ref().expect("effects").transforms;
        assert!(
            q_ops.as_slice().iter().any(|op| matches!(*op, TransformOp::Scale3d(sx, sy, 1.0) if (sx - 0.95).abs() < 0.01 && (sy - 0.95).abs() < 0.01)),
            "at t=0.25 scale 0.9->1.1 must be 0.95, got {:?}",
            q_ops.as_slice()
        );
    }
