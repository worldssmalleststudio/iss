//! Core macro/typed parity, fast-path, typography, backgrounds, effects, and wgpu fallback tests.

use iced::widget::{button, text_input, Space};
use iced::Background;
use crate::widgets::InteractiveSnapshot;
use crate::*;

    const COMPILE_TIME_CARD: TwStyle = tw!(
        "p-4 bg-zinc-900 border border-zinc-700 rounded-xl shadow-md \
         hover:bg-zinc-800 active:bg-zinc-700 focus:border-[#F5E027] disabled:opacity-50"
    );

    const COMPILE_TIME_M2: TwStyle = tw!(
        "m-2 mx-auto grid grid-cols-3 gap-3 overflow-hidden ring-2 ring-amber-400 \
         divide-y divide-zinc-800 text-sm leading-tight font-mono truncate"
    );

    const COMPILE_TIME_M3: TwStyle = tw!(
        "relative w-full p-3 border-b border-l-2 border-zinc-200 rounded-t-2xl rounded-br-lg \
         bg-white text-zinc-900 sm:p-4 md:w-[280px] lg:w-[320px] \
         dark:bg-zinc-900 dark:text-zinc-100 dark:border-zinc-800 dark:hover:bg-zinc-800"
    );

    const COMPILE_TIME_M4: TwStyle = tw!(
        "w-40 aspect-video columns-3 break-before-column break-after-avoid \
         break-inside-avoid-column box-decoration-clone"
    );

    const COMPILE_TIME_M5: TwStyle = tw!(
        "box-content inline-block invisible float-left clear-both isolate \
         object-cover object-top-left overflow-x-clip overscroll-contain \
         fixed top-1/2 left-1/2 -z-10"
    );

    const COMPILE_TIME_M6: TwStyle = tw!(
        "flex-row-reverse flex-wrap-reverse basis-1/3 flex-auto grow-2 shrink-0 -order-1 \
         grid-cols-4 grid-rows-3 col-span-2 row-start-1 row-end-3 grid-flow-dense \
         auto-cols-fr auto-rows-[48px] justify-evenly justify-items-center justify-self-end \
         content-between items-stretch self-center place-items-center place-self-stretch"
    );


    #[test]
    fn compile_time_tw_matches_runtime_parser_and_typed_builder() {
        assert_eq!(core::mem::size_of::<TwStyle>(), 8);
        assert_eq!(COMPILE_TIME_CARD.features(), FeatureFlags::NONE);

        let runtime = parse_classes(
            "p-4 bg-zinc-900 border border-zinc-700 rounded-xl shadow-md \
             hover:bg-zinc-800 active:bg-zinc-700 focus:border-[#F5E027] disabled:opacity-50",
        )
        .unwrap();
        let typed = IssStyle::new()
            .p(4)
            .bg(palette::ZINC_900)
            .border()
            .border_color(palette::ZINC_700)
            .rounded_xl()
            .shadow_md()
            .hover(|s| s.bg(palette::ZINC_800))
            .active(|s| s.bg(palette::ZINC_700))
            .focus(|s| s.border_color(IssColor::hex(0xF5E027)))
            .disabled(|s| s.opacity(50));

        assert_eq!(COMPILE_TIME_CARD, runtime);
        assert_eq!(COMPILE_TIME_CARD, typed);
        assert!(matches!(
            COMPILE_TIME_CARD.resolve(800.0, true).as_spec(),
            iss_core::StyleSpec::Static(_)
        ));

        let typed_m2 = IssStyle::new()
            .m(2)
            .mx_auto()
            .grid()
            .grid_cols(3)
            .gap(3)
            .overflow_hidden()
            .ring_2()
            .ring_color(palette::AMBER_400)
            .divide_y()
            .divide_color(palette::ZINC_800)
            .text_sm()
            .leading_tight()
            .font_mono()
            .truncate();
        assert_eq!(COMPILE_TIME_M2, typed_m2);

        let typed_m3 = IssStyle::new()
            .relative()
            .w_full()
            .p(3)
            .border_b()
            .border_l_2()
            .border_color(palette::ZINC_200)
            .rounded_t_2xl()
            .rounded_br_lg()
            .bg(palette::WHITE)
            .text_color(palette::ZINC_900)
            .sm(|p| p.p(4))
            .md(|p| p.w_px(280))
            .lg(|p| p.w_px(320))
            .dark(|p| {
                p.bg(palette::ZINC_900)
                    .text_color(palette::ZINC_100)
                    .border_color(palette::ZINC_800)
            })
            .dark_hover(|h| h.bg(palette::ZINC_800));
        assert_eq!(COMPILE_TIME_M3, typed_m3);

        let typed_m4 = IssStyle::new()
            .w(40)
            .aspect_video()
            .columns(3)
            .break_before_column()
            .break_after_avoid()
            .break_inside_avoid_column()
            .box_decoration_clone();
        assert_eq!(COMPILE_TIME_M4, typed_m4);

        let typed_m5 = IssStyle::new()
            .box_content()
            .inline_block()
            .invisible()
            .float_left()
            .clear_both()
            .isolate()
            .object_cover()
            .object_top_left()
            .overflow_x_clip()
            .overscroll_contain()
            .fixed()
            .top_half()
            .left_half()
            .neg_z_10();
        assert_eq!(COMPILE_TIME_M5, typed_m5);

        let typed_m6 = IssStyle::new()
            .flex_row_reverse()
            .flex_wrap_reverse()
            .flex_auto()
            .basis_third()
            .grow_n(2)
            .shrink_0()
            .order(-1)
            .grid_cols(4)
            .grid_rows(3)
            .col_span(2)
            .row_start(1)
            .row_end(3)
            .grid_flow_dense()
            .auto_cols_fr()
            .auto_rows_px(48)
            .place_items_center()
            .place_self_stretch()
            .justify_evenly()
            .justify_items_center()
            .justify_self_end()
            .content_between()
            .items_stretch()
            .self_center();
        assert_eq!(COMPILE_TIME_M6, typed_m6);

        let vp = IssViewport::dark(800.0);
        assert_eq!(vp.breakpoint(), Breakpoint::Md);
        let resolved = vp.resolve(COMPILE_TIME_M3);
        assert_eq!(resolved.width(), Some(IssLength::Px(280.0)));
        assert_eq!(resolved.bg(), Some(palette::ZINC_900));
        assert_eq!(
            resolved.resolve_with_states(800.0, true, VariantKey::HOVER).bg(),
            Some(palette::ZINC_800)
        );
        assert_eq!(
            tw_responsive(COMPILE_TIME_M3, 1024.0).width(),
            Some(IssLength::Px(320.0))
        );

        let mixed = COMPILE_TIME_CARD.mix(tw!("bg-amber-400"));
        assert_eq!(mixed.get_bg(), Some(palette::AMBER_400));
        assert_eq!(mixed.pad_top(), Some(16.0));
    }

    #[test]
    fn typed_and_short_preludes_pass_into_tw_ergonomically() {
        let typed_card: Element<'_, (), iced::Theme, iced::Renderer> = {
            use crate::typed::*;
            let s = style()
                .p(4)
                .bg(palette::ZINC_900)
                .rounded_t_2xl()
                .hover(|h| h.bg(palette::ZINC_800));
            iced::widget::text("Typed surface").tw(&s)
        };
        let _short_box: Element<'_, (), iced::Theme, iced::Renderer> = {
            use crate::short::*;
            typed_card.tw(s()
                .p(2)
                .bg(hex(0x141416))
                .border_b()
                .border_color(palette::ZINC_800))
        };
    }

    #[test]
    fn button_and_input_state_transitions_apply_overrides() {
        let snap = InteractiveSnapshot::from_style(&COMPILE_TIME_CARD.as_style_ref());
        let idle = snap.button_style(button::Status::Active);
        let hovered = snap.button_style(button::Status::Hovered);
        let pressed = snap.button_style(button::Status::Pressed);
        let disabled = snap.button_style(button::Status::Disabled);

        assert_eq!(
            idle.background,
            Some(Background::Color(to_iced_color(IssColor::from_hex_u32(
                0x18181b
            ))))
        );
        assert_eq!(
            hovered.background,
            Some(Background::Color(to_iced_color(IssColor::from_hex_u32(
                0x27272a
            ))))
        );
        assert_eq!(
            pressed.background,
            Some(Background::Color(to_iced_color(IssColor::from_hex_u32(
                0x3f3f46
            ))))
        );
        assert_eq!(
            disabled.background,
            Some(Background::Color(to_iced_color(
                IssColor::from_hex_u32(0x18181b).with_opacity(0.5)
            )))
        );

        let focused = snap.input_style(text_input::Status::Focused { is_hovered: false });
        assert_eq!(
            focused.border.color,
            to_iced_color(IssColor::from_hex_u32(0xf5e027))
        );

        let glass_in = tw!("glass-input-dark");
        let glass_snap = InteractiveSnapshot::from_style(&glass_in.as_style_ref());
        let glass_focused = glass_snap.input_style(text_input::Status::Focused { is_hovered: false });
        assert_eq!(glass_focused.border.width, 1.25);
        assert_eq!(
            glass_focused.border.color,
            to_iced_color(IssColor::rgba(245, 224, 39, 166))
        );
    }

    #[test]
    fn widget_constructors_compile_with_default_iced_renderer() {
        let label = text_tw::<iced::Theme, iced::Renderer>(
            "ISS Ready",
            tw!("text-sm leading-tight font-bold font-mono truncate text-white"),
        );
        let btn: Element<'_, (), iced::Theme, iced::Renderer> = button_tw(
            label,
            tw!("px-4 py-2 bg-[#F5E027] hover:bg-yellow-300 text-[#141416] rounded-lg"),
        )
        .on_press(())
        .into();
        let inp: Element<'_, (), iced::Theme, iced::Renderer> =
            input_tw("Placeholder", "", tw!("w-full px-3 py-2 glass-input-dark")).into();
        let grid: Element<'_, (), iced::Theme, iced::Renderer> = grid_tw(
            [
                box_tw(Space::new(), tw!("w-full h-8 bg-zinc-800 rounded-lg")),
                box_tw(Space::new(), tw!("w-full h-8 bg-zinc-800 rounded-lg")),
            ],
            tw!("w-full grid-cols-2 gap-3"),
        );
        let overlay: Element<'_, (), iced::Theme, iced::Renderer> = stack_tw(
            [
                box_tw(Space::new(), tw!("size-12 bg-zinc-800 rounded-xl")),
                box_tw(
                    text_tw("3", tw!("text-xs font-bold text-white")),
                    tw!("absolute -top-1 -right-1 px-1.5 bg-rose-500 rounded-full z-10"),
                ),
            ],
            tw!("relative"),
        );
        let _tree: Element<'_, (), iced::Theme, iced::Renderer> = col_tw(
            [
                flex_tw([btn, overlay], tw!("w-full flex-row items-center justify-between gap-3")),
                grid,
                inp,
            ],
            tw!("w-full p-4 gap-3 bg-zinc-950 divide-y divide-zinc-800 overflow-y-auto"),
        );
        let _ext: Element<'_, (), iced::Theme, iced::Renderer> =
            iced::widget::text("Dynamic")
                .tw("p-2 m-2 bg-zinc-800 rounded-md ring-2 ring-amber-400");
    }

    const COMPILE_TIME_M8: TwStyle = tw!(
        "inline-48 block-16 ps-4 pe-3 -mt-2 font-serif italic tracking-wide underline decoration-wavy decoration-amber-400 underline-offset-4 uppercase tabular-nums line-clamp-2"
    );

    #[test]
    fn milestone8_compile_time_macro_and_text_fast_path() {
        let s = COMPILE_TIME_M8.as_style_ref();
        assert_eq!(s.effective_width(), Some(IssLength::Px(192.0)));
        assert_eq!(s.effective_height(), Some(IssLength::Px(64.0)));
        assert_eq!(s.pad_left(), Some(16.0));
        assert_eq!(s.pad_right(), Some(12.0));
        assert_eq!(s.m_top(), Some(-8.0));

        let plain = text_tw::<iced::Theme, iced::Renderer>(
            "Plain fast-path text",
            tw!("text-sm font-bold font-mono text-white leading-6"),
        );
        assert!(plain.is_fast_path(), "Plain text_tw must stay on native Iced Text fast path");

        let styled = text_tw::<iced::Theme, iced::Renderer>(
            "Extended decorated text",
            tw!("text-sm underline decoration-wavy tracking-wide"),
        );
        assert!(
            !styled.is_fast_path(),
            "Decorated/tracked text_tw must dispatch to ExtendedText"
        );

        let _list: Element<'_, (), iced::Theme, iced::Renderer> = list_tw(
            [
                list_item_tw("First item", tw!("text-xs text-zinc-200")),
                list_item_tw("Second item", tw!("text-xs text-zinc-200")),
            ],
            tw!("list-disc list-outside pl-5 text-zinc-200"),
        );
    }

    const COMPILE_TIME_M9_BG: TwStyle = tw!(
        "bg-linear-to-br/oklab from-indigo-500 from-10% via-sky-500 via-50% to-emerald-500 to-90% \
         bg-clip-padding bg-origin-content bg-center bg-no-repeat bg-cover bg-fixed"
    );

    const COMPILE_TIME_M9_BORDERS: TwStyle = tw!(
        "rounded-4xl rounded-ss-lg border-4 border-dashed border-t-rose-500 border-r-sky-500 \
         border-b-emerald-500 border-l-amber-400 outline-2 outline-dotted outline-cyan-400 \
         outline-offset-4 divide-y-2 divide-dashed divide-zinc-700"
    );

    #[test]
    fn milestone9_compile_time_macro_and_typed_builder_parity() {
        let typed_bg = IssStyle::new()
            .bg_linear_to_br()
            .bg_interp(GradientInterp::Oklab)
            .from_color(palette::INDIGO_500)
            .from_pct(10.0)
            .via_color(palette::SKY_500)
            .via_pct(50.0)
            .to_color(palette::EMERALD_500)
            .to_pct(90.0)
            .bg_clip_padding()
            .bg_origin_content()
            .bg_center()
            .bg_no_repeat()
            .bg_cover()
            .bg_fixed();
        assert_eq!(COMPILE_TIME_M9_BG, typed_bg);
        assert!((COMPILE_TIME_M9_BG.features().0 & FeatureFlags::HAS_BG_EFFECTS.0) != 0);
        assert!((COMPILE_TIME_M9_BG.features().0 & FeatureFlags::HAS_BORDER_OUTLINE.0) == 0);

        let typed_borders = IssStyle::new()
            .rounded_4xl()
            .rounded_ss_lg()
            .border_4()
            .border_dashed()
            .border_t_color(palette::ROSE_500)
            .border_r_color(palette::SKY_500)
            .border_b_color(palette::EMERALD_500)
            .border_l_color(palette::AMBER_400)
            .outline_2()
            .outline_dotted()
            .outline_color(palette::CYAN_400)
            .outline_offset_4()
            .divide_y_2()
            .divide_dashed()
            .divide_color(palette::ZINC_700);
        assert_eq!(COMPILE_TIME_M9_BORDERS, typed_borders);
        assert!((COMPILE_TIME_M9_BORDERS.features().0 & FeatureFlags::HAS_BORDER_OUTLINE.0) != 0);
        assert!((COMPILE_TIME_M9_BORDERS.features().0 & FeatureFlags::HAS_BG_EFFECTS.0) == 0);

        // Fast-path preservation: plain border + solid bg keeps FeatureFlags::NONE
        let plain = tw!("p-4 bg-zinc-900 border border-zinc-700 rounded-xl");
        assert_eq!(plain.features(), FeatureFlags::NONE);

        // Widgets build cleanly with default iced::Renderer
        let _grad_card: Element<'_, (), iced::Theme, iced::Renderer> =
            box_tw(Space::new().width(80).height(40), COMPILE_TIME_M9_BG);
        let _border_card: Element<'_, (), iced::Theme, iced::Renderer> =
            box_tw(Space::new().width(80).height(40), COMPILE_TIME_M9_BORDERS);

        // Milestone 9.opt: `bg-clip-text` dispatches to ExtendedText while plain text stays fast-path
        let plain_label: IssText<'_, iced::Theme, iced::Renderer> =
            text_tw("Plain", tw!("text-sm font-semibold text-white"));
        assert!(plain_label.is_fast_path());
        let clip_label: IssText<'_, iced::Theme, iced::Renderer> = text_tw(
            "Gradient Heading",
            tw!("text-xl font-bold bg-linear-to-r from-pink-500 to-violet-500 bg-clip-text text-transparent"),
        );
        assert!(!clip_label.is_fast_path());
        let _clip_el: Element<'_, (), iced::Theme, iced::Renderer> = clip_label.into();

        // Milestone 9.opt: tw!() vs typed builder parity for /increasing, /decreasing, bg-[position:...], outline-hidden
        let m9_opt_macro = tw!(
            "bg-conic/decreasing from-violet-700 via-lime-300 to-violet-700 bg-[position:10px_20px] outline-hidden outline-offset-4"
        );
        let m9_opt_typed = IssStyle::new()
            .bg_conic()
            .bg_interp_decreasing()
            .from_color(palette::VIOLET_700)
            .via_color(palette::LIME_300)
            .to_color(palette::VIOLET_700)
            .bg_position(BgCoord::Px(10.0), BgCoord::Px(20.0))
            .outline_hidden()
            .outline_offset_4();
        assert_eq!(m9_opt_macro, m9_opt_typed);
    }

    const COMPILE_TIME_M10_SHADOWS: TwStyle = tw!(
        "shadow-lg shadow-sky-500/50 inset-shadow-sm inset-shadow-indigo-500/40 \
         inset-ring-2 inset-ring-amber-400 text-shadow-md text-shadow-rose-500/50"
    );

    const COMPILE_TIME_M10_BLEND_MASK: TwStyle = tw!(
        "bg-zinc-900 bg-linear-to-r from-sky-500 to-rose-500 bg-blend-multiply \
         mix-blend-screen opacity-75 mask-x-from-70% mask-clip-padding mask-luminance \
         mask-no-repeat mask-center mask-size-[48px_48px]"
    );

    #[test]
    fn milestone10_compile_time_macro_and_typed_builder_parity() {
        assert_eq!(core::mem::size_of::<Option<std::sync::Arc<iss_core::style::ComputedEffects>>>(), 8);
        assert_eq!(core::mem::size_of::<TwStyle>(), 8);

        let typed_shadows = IssStyle::new()
            .shadow_lg()
            .shadow_color(palette::SKY_500.with_opacity(0.5))
            .inset_shadow_sm()
            .inset_shadow_color(palette::INDIGO_500.with_opacity(0.4))
            .inset_ring_2()
            .inset_ring_color(palette::AMBER_400)
            .text_shadow_md()
            .text_shadow_color(palette::ROSE_500.with_opacity(0.5));
        assert_eq!(COMPILE_TIME_M10_SHADOWS, typed_shadows);
        assert!(COMPILE_TIME_M10_SHADOWS.features().contains(FeatureFlags::HAS_EFFECTS));
        assert!(COMPILE_TIME_M10_SHADOWS
            .features()
            .contains(FeatureFlags::HAS_EXTENDED_TYPOGRAPHY));

        let typed_blend_mask = IssStyle::new()
            .bg(palette::ZINC_900)
            .bg_linear_to_r()
            .from_color(palette::SKY_500)
            .to_color(palette::ROSE_500)
            .bg_blend_multiply()
            .mix_blend_screen()
            .opacity(75)
            .mask_x_from_pct(70.0)
            .mask_clip_padding()
            .mask_luminance()
            .mask_no_repeat()
            .mask_center()
            .mask_size_px(48, 48);
        assert_eq!(COMPILE_TIME_M10_BLEND_MASK, typed_blend_mask);

        // Plain black shadow stays on FeatureFlags::NONE native fast path
        let plain_shadow = tw!("p-4 bg-zinc-900 rounded-xl shadow-md");
        assert_eq!(plain_shadow.features(), FeatureFlags::NONE);

        // Text shadow dispatches to ExtendedText; plain text remains fast-path
        let plain_txt: IssText<'_, iced::Theme, iced::Renderer> =
            text_tw("Plain", tw!("text-sm text-white"));
        assert!(plain_txt.is_fast_path());
        let shadowed_txt: IssText<'_, iced::Theme, iced::Renderer> =
            text_tw("Shadowed", tw!("text-sm text-white text-shadow-md"));
        assert!(!shadowed_txt.is_fast_path());

        let _fx_card: Element<'_, (), iced::Theme, iced::Renderer> =
            box_tw(shadowed_txt, COMPILE_TIME_M10_SHADOWS);
        let _mask_card: Element<'_, (), iced::Theme, iced::Renderer> =
            box_tw(Space::new().width(64).height(40), COMPILE_TIME_M10_BLEND_MASK);
    }

    #[test]
    fn milestone10_opt_non_tiny_skia_wgpu_fallback_safety() {
        use iced::advanced::image as adv_image;
        use iced::advanced::layout;
        use iced::advanced::renderer as adv_renderer;
        use iced::advanced::widget::Tree;
        use iced::{mouse, Background, Point, Rectangle, Size, Transformation};

        #[derive(Default)]
        struct MockWgpuLikeRenderer {
            quads: usize,
            images: usize,
        }

        impl adv_renderer::Renderer for MockWgpuLikeRenderer {
            fn start_layer(&mut self, _bounds: Rectangle) {}
            fn end_layer(&mut self) {}
            fn start_transformation(&mut self, _transformation: Transformation) {}
            fn end_transformation(&mut self) {}
            fn fill_quad(&mut self, _quad: adv_renderer::Quad, _background: impl Into<Background>) {
                self.quads += 1;
            }
            fn reset(&mut self, _new_bounds: Rectangle) {}
            fn allocate_image(
                &mut self,
                _handle: &adv_image::Handle,
                callback: impl FnOnce(Result<adv_image::Allocation, adv_image::Error>)
                    + Send
                    + 'static,
            ) {
                callback(Err(adv_image::Error::Unsupported));
            }
        }

        impl adv_image::Renderer for MockWgpuLikeRenderer {
            type Handle = iced_widget_image::Handle;
            fn load_image(
                &self,
                _handle: &Self::Handle,
            ) -> Result<adv_image::Allocation, adv_image::Error> {
                Err(adv_image::Error::Unsupported)
            }
            fn measure_image(&self, _handle: &Self::Handle) -> Option<Size<u32>> {
                Some(Size::new(16, 16))
            }
            fn draw_image(
                &mut self,
                _image: adv_image::Image<Self::Handle>,
                _bounds: Rectangle,
                _clip_bounds: Rectangle,
            ) {
                self.images += 1;
            }
        }

        impl iced::advanced::text::Renderer for MockWgpuLikeRenderer {
            type Font = iced::font::Font;
            type Paragraph = ();
            type Editor = ();
            const ICON_FONT: iced::font::Font = iced::font::Font::DEFAULT;
            const CHECKMARK_ICON: char = '\u{2713}';
            const ARROW_DOWN_ICON: char = '\u{25BE}';
            const SCROLL_UP_ICON: char = '\u{25B4}';
            const SCROLL_DOWN_ICON: char = '\u{25BE}';
            const SCROLL_LEFT_ICON: char = '\u{25C2}';
            const SCROLL_RIGHT_ICON: char = '\u{25B8}';
            const ICED_LOGO: char = '\u{2744}';
            fn default_font(&self) -> iced::font::Font {
                iced::font::Font::DEFAULT
            }
            fn default_size(&self) -> iced::Pixels {
                iced::Pixels(16.0)
            }
            fn fill_paragraph(
                &mut self,
                _text: &Self::Paragraph,
                _position: Point,
                _color: Color,
                _clip_bounds: Rectangle,
            ) {
            }
            fn fill_editor(
                &mut self,
                _editor: &Self::Editor,
                _position: Point,
                _color: Color,
                _clip_bounds: Rectangle,
            ) {
            }
            fn fill_text(
                &mut self,
                _text: iced::advanced::Text<String, iced::font::Font>,
                _position: Point,
                _color: Color,
                _clip_bounds: Rectangle,
            ) {
            }
        }

        let draw_box = |tw_style: TwStyle| -> (usize, usize) {
            let mut elem: Element<'_, (), iced::Theme, MockWgpuLikeRenderer> =
                box_tw(Space::new().width(40).height(24), tw_style);
            let mut tree = Tree::new(&elem);
            let mut renderer = MockWgpuLikeRenderer::default();
            let limits = layout::Limits::new(Size::ZERO, Size::new(200.0, 200.0));
            let node = elem.as_widget_mut().layout(&mut tree, &renderer, &limits);
            let vp = Rectangle::new(Point::ORIGIN, Size::new(200.0, 200.0));
            elem.as_widget().draw(
                &tree,
                &mut renderer,
                &iced::Theme::Dark,
                &adv_renderer::Style {
                    text_color: Color::from_rgb(0.2, 0.6, 1.0),
                },
                layout::Layout::new(&node),
                mouse::Cursor::Unavailable,
                &vp,
            );
            (renderer.quads, renderer.images)
        };

        // 1. `opacity-0` hides the entire subtree cleanly on wgpu/non-tiny-skia too (0 draws)
        assert_eq!(draw_box(tw!("w-16 h-10 bg-sky-500 rounded-lg opacity-0")), (0, 0));

        // 2. `opacity-50`, colored outer shadow, inset shadow, inset-ring (inheriting currentColor),
        //    mix-blend-mode, and mask-* all degrade gracefully with 0 panics and visible draws!
        let (q_op, i_op) = draw_box(tw!("w-16 h-10 bg-sky-500 rounded-lg opacity-50"));
        assert!(q_op + i_op > 0, "opacity-50 fallback must still render visible content");

        let (q_sh, i_sh) = draw_box(tw!(
            "w-16 h-10 bg-white rounded-lg shadow-lg shadow-sky-500/50 inset-shadow-sm inset-ring-2"
        ));
        assert!(q_sh >= 2 && i_sh >= 2, "shadows & inset-ring must render on non-tiny-skia");

        let (q_bm, i_bm) = draw_box(tw!(
            "w-16 h-10 bg-sky-500 rounded-lg mix-blend-multiply mask-b-from-50%"
        ));
        assert!(q_bm + i_bm > 0, "mix-blend/mask fallback must remain visible without panicking");

        // 3. M11 element filters & frosted-glass backdrop filters degrade gracefully on non-tiny-skia (`wgpu`)
        let (q_fi, i_fi) = draw_box(tw!(
            "w-16 h-10 bg-sky-500 rounded-lg blur-sm brightness-125 drop-shadow-lg drop-shadow-sky-500/60"
        ));
        assert!(q_fi + i_fi > 0, "element filter fallback must remain visible without panicking");

        let (q_bd, i_bd) = draw_box(tw!(
            "w-16 h-10 bg-white/20 border border-white/30 rounded-xl backdrop-blur-md backdrop-saturate-150"
        ));
        assert!(q_bd + i_bd > 0, "backdrop-filter fallback must remain visible without panicking");

        // 4. Compile-time `tw!()` stores typed arbitrary filter chain in `StaticStyleSpec`
        const LONG_FILTER: TwStyle = tw!(
            "filter-[blur(4px)_saturate(150%)_brightness(110%)_contrast(120%)]"
        );
        assert_eq!(
            LONG_FILTER.to_style().compute_default().effects.as_ref().map(|e| e.filters.len()),
            Some(4)
        );

        // 5. M12 transforms & zoom on non-tiny-skia (`wgpu`):
        //    - `rotate-y-180 backface-hidden` culls cleanly to (0, 0) on ALL backends
        //    - `-scale-x-100 backface-hidden` stays visible (Chromium/W3C 2D mirror behavior!)
        //    - 2D/3D transforms + `zoom-125` degrade gracefully with 0 panics and visible content
        assert_eq!(
            draw_box(tw!("w-16 h-10 bg-sky-500 rounded-lg rotate-y-180 backface-hidden")),
            (0, 0),
            "rotate-y-180 backface-hidden must cull even on wgpu"
        );
        let (q_flip, i_flip) = draw_box(tw!(
            "w-16 h-10 bg-sky-500 rounded-lg -scale-x-100 backface-hidden"
        ));
        assert!(
            q_flip + i_flip > 0,
            "-scale-x-100 backface-hidden must remain visible on wgpu"
        );
        let (q_tr, i_tr) = draw_box(tw!(
            "w-16 h-10 bg-sky-500 rounded-lg rotate-12 scale-110 zoom-125"
        ));
        assert!(
            q_tr + i_tr > 0,
            "transforms + zoom fallback must remain visible on wgpu without panicking"
        );
    }

    #[test]
    fn cn_macro_monoid_laws_override_and_length_expr_css_interop() {
        use crate::{
            length::*, to_inline_css, EvalEnv, InheritedEnv, ResolvedLength, StyleSpec, TwStyle,
        };

        // Empty `cn![]` is exact monoid identity `StyleSpec::EMPTY`.
        assert_eq!(cn![], StyleSpec::EMPTY);
        let a = tw!("p-4 bg-slate-900 rounded-xl");
        let b = tw!("px-6 hover:bg-sky-600");
        let c = tw!("p-2 rounded-t-none");

        // Identity, idempotency, associativity directly through `cn![]`.
        assert_eq!(cn![StyleSpec::EMPTY, a], a);
        assert_eq!(cn![a, StyleSpec::EMPTY], a);
        assert_eq!(cn![a, a], a);
        assert_eq!(cn![cn![a, b], c], cn![a, cn![b, c]]);
        assert_eq!(cn![a, b, c], a.with(b).with(c));

        // Conditional Option and (bool, T) entries lower cleanly.
        assert_eq!(cn![a, None::<TwStyle>, (false, b), (true, c)], a.with(c));

        // Intra-string TW v4 PropertyOrder (`px-4 p-6` -> [24, 16, 24, 16]) vs
        // cross-style monoid `cn![tw!("px-4"), tw!("p-6")]` -> [24, 24, 24, 24].
        assert_eq!(
            tw!("px-4 p-6").as_style_ref().resolved_padding(),
            [24.0, 16.0, 24.0, 16.0]
        );
        assert_eq!(
            cn![tw!("px-4"), tw!("p-6")].as_style_ref().resolved_padding(),
            [24.0, 24.0, 24.0, 24.0]
        );

        // `with_override` strips base breakpoints without `!important`.
        let base = tw!("p-4 md:p-8");
        let caller = tw!("p-2");
        let mobile = EvalEnv::default().with_viewport(375.0, 812.0);
        let desktop = EvalEnv::default().with_viewport(1024.0, 768.0);
        let root = InheritedEnv::default();

        let normal = base.with(caller);
        assert_eq!(
            normal.compute(&root, &desktop).layout.padding.top,
            ResolvedLength::Px(32.0)
        );
        let forced = base.with_override(caller);
        assert_eq!(
            forced.compute(&root, &mobile).layout.padding.top,
            ResolvedLength::Px(8.0)
        );
        assert_eq!(
            forced.compute(&root, &desktop).layout.padding.top,
            ResolvedLength::Px(8.0)
        );

        // `concat_tw_cascade` preserves intra-string `!important` precedence.
        let cascaded = tw!("p-4!").concat_tw_cascade(tw!("p-6"));
        assert_eq!(
            cascaded.compute(&root, &mobile).layout.padding.top,
            ResolvedLength::Px(16.0)
        );

        // Ergonomic `LengthExpr` builder emits valid CSS via `to_inline_css`.
        define_tokens! {
            mod nav_tokens {
                pub SIDE_W: ResolvedLength = "--side-w" => ResolvedLength::Px(216.0);
            }
        }
        assert_eq!(
            nav_tokens::default_table().get_length(nav_tokens::SIDE_W.id),
            Some(ResolvedLength::Px(216.0))
        );
        let layout_spec = StyleSpec::new()
            .w_expr(pct(100.0) - token(nav_tokens::SIDE_W))
            .p_expr(px(16.0) + rem(1.5));
        let css = to_inline_css(&layout_spec);
        assert!(css.contains("var(--side-w)"), "expected var(--side-w) in css: {css}");
        assert!(css.contains("calc("), "expected calc() in css: {css}");
    }

    #[test]
    fn hidpi_offscreen_rasterizers_scale_pixmaps_at_2x_and_preserve_1x() {
        use iced::advanced::image as adv_image;
        use iced::advanced::layout;
        use iced::advanced::renderer as adv_renderer;
        use iced::advanced::widget::Tree;
        use iced::{mouse, Background, Point, Rectangle, Size, Transformation};

        #[derive(Default)]
        struct RecordingImageRenderer {
            rgba_dims: Vec<(u32, u32)>,
            filters: Vec<adv_image::FilterMethod>,
        }

        impl adv_renderer::Renderer for RecordingImageRenderer {
            fn start_layer(&mut self, _bounds: Rectangle) {}
            fn end_layer(&mut self) {}
            fn start_transformation(&mut self, _transformation: Transformation) {}
            fn end_transformation(&mut self) {}
            fn fill_quad(&mut self, _quad: adv_renderer::Quad, _background: impl Into<Background>) {}
            fn reset(&mut self, _new_bounds: Rectangle) {}
            fn allocate_image(
                &mut self,
                _handle: &adv_image::Handle,
                callback: impl FnOnce(Result<adv_image::Allocation, adv_image::Error>)
                    + Send
                    + 'static,
            ) {
                callback(Err(adv_image::Error::Unsupported));
            }
        }

        impl adv_image::Renderer for RecordingImageRenderer {
            type Handle = iced_widget_image::Handle;
            fn load_image(
                &self,
                _handle: &Self::Handle,
            ) -> Result<adv_image::Allocation, adv_image::Error> {
                Err(adv_image::Error::Unsupported)
            }
            fn measure_image(&self, handle: &Self::Handle) -> Option<Size<u32>> {
                match handle {
                    iced_widget_image::Handle::Rgba { width, height, .. } => {
                        Some(Size::new(*width, *height))
                    }
                    _ => Some(Size::new(16, 16)),
                }
            }
            fn draw_image(
                &mut self,
                image: adv_image::Image<Self::Handle>,
                _bounds: Rectangle,
                _clip_bounds: Rectangle,
            ) {
                if let iced_widget_image::Handle::Rgba { width, height, .. } = image.handle {
                    self.rgba_dims.push((width, height));
                    self.filters.push(image.filter_method);
                }
            }
        }

        impl iced::advanced::text::Renderer for RecordingImageRenderer {
            type Font = iced::font::Font;
            type Paragraph = ();
            type Editor = ();
            const ICON_FONT: iced::font::Font = iced::font::Font::DEFAULT;
            const CHECKMARK_ICON: char = '\u{2713}';
            const ARROW_DOWN_ICON: char = '\u{25BE}';
            const SCROLL_UP_ICON: char = '\u{25B4}';
            const SCROLL_DOWN_ICON: char = '\u{25BE}';
            const SCROLL_LEFT_ICON: char = '\u{25C2}';
            const SCROLL_RIGHT_ICON: char = '\u{25B8}';
            const ICED_LOGO: char = '\u{2744}';
            fn default_font(&self) -> iced::font::Font {
                iced::font::Font::DEFAULT
            }
            fn default_size(&self) -> iced::Pixels {
                iced::Pixels(16.0)
            }
            fn fill_paragraph(
                &mut self,
                _text: &Self::Paragraph,
                _position: Point,
                _color: Color,
                _clip_bounds: Rectangle,
            ) {
            }
            fn fill_editor(
                &mut self,
                _editor: &Self::Editor,
                _position: Point,
                _color: Color,
                _clip_bounds: Rectangle,
            ) {
            }
            fn fill_text(
                &mut self,
                _text: iced::advanced::Text<String, iced::font::Font>,
                _position: Point,
                _color: Color,
                _clip_bounds: Rectangle,
            ) {
            }
        }

        let draw_at_scale = |style: TwStyle, scale: f32| -> (Vec<(u32, u32)>, Vec<adv_image::FilterMethod>) {
            crate::with_render_scale(scale, || {
                let mut elem: Element<'_, (), iced::Theme, RecordingImageRenderer> =
                    box_tw(Space::new(), style);
                let mut tree = Tree::new(&elem);
                let mut renderer = RecordingImageRenderer::default();
                let limits = layout::Limits::new(Size::ZERO, Size::new(240.0, 240.0));
                let node = elem.as_widget_mut().layout(&mut tree, &renderer, &limits);
                let vp = Rectangle::new(Point::ORIGIN, Size::new(240.0, 240.0));
                elem.as_widget().draw(
                    &tree,
                    &mut renderer,
                    &iced::Theme::Dark,
                    &adv_renderer::Style {
                        text_color: Color::WHITE,
                    },
                    layout::Layout::new(&node),
                    mouse::Cursor::Unavailable,
                    &vp,
                );
                (renderer.rgba_dims, renderer.filters)
            })
        };

        // 1. Radial gradient background (`backgrounds/mod.rs`)
        let bg_style = tw!("w-[100px] h-[50px] rounded-xl bg-radial from-sky-400 to-indigo-700");
        let (bg_1x, bg_1x_f) = draw_at_scale(bg_style, 1.0);
        let (bg_2x, bg_2x_f) = draw_at_scale(bg_style, 2.0);
        let (bg_1x_after, _) = draw_at_scale(bg_style, 1.0);
        assert_eq!(bg_1x, vec![(100, 50)], "bg gradient @1x must stay exact 100x50");
        assert_eq!(bg_2x, vec![(200, 100)], "bg gradient @2x must rasterize at 200x100");
        assert_eq!(bg_1x_after, vec![(100, 50)], "bg cache must separate 1x and 2x by scale_q");
        assert_eq!(bg_1x_f, vec![adv_image::FilterMethod::Nearest]);
        assert_eq!(bg_2x_f, vec![adv_image::FilterMethod::Linear]);

        // 2. Rounded dashed & dotted borders (`borders/patterned.rs`)
        let dashed_style = tw!("w-[100px] h-[50px] rounded-xl border-2 border-dashed border-sky-500");
        let (bd_1x, bd_1x_f) = draw_at_scale(dashed_style, 1.0);
        let (bd_2x, bd_2x_f) = draw_at_scale(dashed_style, 2.0);
        let (bd_1x_after, _) = draw_at_scale(dashed_style, 1.0);
        assert_eq!(bd_1x, vec![(100, 50)], "dashed border @1x must stay exact 100x50");
        assert_eq!(bd_2x, vec![(200, 100)], "dashed border @2x must rasterize at 200x100");
        assert_eq!(bd_1x_after, vec![(100, 50)], "border cache must separate 1x and 2x by scale_q");
        assert_eq!(bd_1x_f, vec![adv_image::FilterMethod::Nearest]);
        assert_eq!(bd_2x_f, vec![adv_image::FilterMethod::Linear]);

        let dotted_style = tw!("w-[80px] h-[40px] rounded-lg border-2 border-dotted border-rose-500");
        assert_eq!(draw_at_scale(dotted_style, 1.0).0, vec![(80, 40)]);
        assert_eq!(draw_at_scale(dotted_style, 2.0).0, vec![(160, 80)]);

        // 3. Colored outer shadow + inset shadow (`effects/shadows.rs`)
        let shadow_style =
            tw!("w-[80px] h-[40px] rounded-xl bg-white shadow-lg shadow-sky-500/50 inset-shadow-sm");
        let (sh_1x, _) = draw_at_scale(shadow_style, 1.0);
        let (sh_2x, _) = draw_at_scale(shadow_style, 2.0);
        let (sh_1x_after, _) = draw_at_scale(shadow_style, 1.0);
        assert_eq!(sh_1x.len(), 2, "expected outer + inset shadow pixmaps");
        assert_eq!(sh_2x.len(), 2);
        assert_eq!(sh_1x_after, sh_1x, "shadow cache must preserve @1x dimensions after @2x");
        for ((w1, h1), (w2, h2)) in sh_1x.iter().zip(sh_2x.iter()) {
            assert!(
                *w2 >= w1.saturating_mul(2).saturating_sub(2)
                    && *h2 >= h1.saturating_mul(2).saturating_sub(2),
                "expected @2x shadow pixmap ({w2}x{h2}) to scale ~2x from @1x ({w1}x{h1})"
            );
        }
    }

    #[cfg(feature = "tiny-skia")]
    #[test]
    fn hidpi_2x_tiny_skia_offscreen_compositor_filters_transforms_and_backdrop() {
        use iced::advanced::layout::{Layout, Limits};
        use iced::advanced::renderer;
        use iced::advanced::widget::Tree;
        use iced::{mouse, Font, Pixels, Point, Rectangle, Size, Theme};
        use iced_graphics::Viewport;

        type SkiaElem = Element<'static, (), Theme, iced_tiny_skia::Renderer>;

        let build_scene = || -> SkiaElem {
            stack_tw(
                [
                    // Radial gradient + rounded dashed border + colored shadow + inset shadow
                    box_tw(
                        text_tw("HiDPI", tw!("text-sm text-white text-shadow-sm")),
                        tw!("absolute top-[8px] left-[8px] w-[144px] h-[52px] rounded-xl bg-radial from-sky-400 to-indigo-700 border-2 border-dashed border-white shadow-md shadow-sky-500/60 inset-shadow-sm p-2"),
                    ),
                    // Frosted backdrop-filter over gradient
                    box_tw(
                        Space::new(),
                        tw!("absolute top-[24px] left-[92px] w-[52px] h-[36px] rounded-lg bg-white/25 backdrop-blur-sm border border-white/40"),
                    ),
                    // Element filter + opacity + mask
                    box_tw(
                        Space::new(),
                        tw!("absolute top-[68px] left-[12px] w-[60px] h-[40px] rounded-lg bg-emerald-400 opacity-80 mask-b-from-60% blur-[1px] drop-shadow-md"),
                    ),
                    // 2D rotated transform card
                    box_tw(
                        Space::new(),
                        tw!("absolute top-[70px] left-[90px] w-[50px] h-[36px] rounded-md bg-rose-500 rotate-12"),
                    ),
                ],
                tw!("w-[160px] h-[120px] bg-slate-900"),
            )
        };

        let render_at = |scale: f32| -> Vec<u8> {
            let log_w = 160u32;
            let log_h = 120u32;
            let phys_w = (log_w as f32 * scale).round() as u32;
            let phys_h = (log_h as f32 * scale).round() as u32;
            crate::with_render_scale(scale, || {
                let mut elem = build_scene();
                let viewport = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale);
                let mut renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
                let mut tree = Tree::new(&elem);
                let limits = Limits::new(Size::ZERO, Size::new(log_w as f32, log_h as f32));
                let node = elem.as_widget_mut().layout(&mut tree, &renderer, &limits);
                let vp_rect = Rectangle::new(Point::ORIGIN, Size::new(log_w as f32, log_h as f32));
                elem.as_widget().draw(
                    &tree,
                    &mut renderer,
                    &Theme::Dark,
                    &renderer::Style::default(),
                    Layout::new(&node),
                    mouse::Cursor::Unavailable,
                    &vp_rect,
                );
                let mut pixmap = tiny_skia::Pixmap::new(phys_w, phys_h).expect("pixmap");
                let mut clip_mask = tiny_skia::Mask::new(phys_w, phys_h).expect("clip mask");
                renderer.draw(
                    &mut pixmap.as_mut(),
                    &mut clip_mask,
                    &viewport,
                    &[Rectangle::with_size(viewport.logical_size())],
                    Color::BLACK,
                );
                pixmap.data().to_vec()
            })
        };

        let img_1x_before = render_at(1.0);
        let img_2x = render_at(2.0);
        let img_1x_after = render_at(1.0);

        assert_eq!(img_1x_before.len(), 160 * 120 * 4);
        assert_eq!(img_2x.len(), 320 * 240 * 4);
        // Exact zero regression at scale 1.0 even after rendering & caching at 2.0.
        assert_eq!(
            img_1x_before, img_1x_after,
            "@1x render must be bit-identical before and after @2x render"
        );

        // Verify true sub-pixel @2x crispness: within 2x2 physical pixel blocks,
        // curved/rotated/gradient/filtered features must have distinct sub-pixels
        // rather than uniform 2x2 nearest-neighbor duplicated blocks.
        let mut subpixel_blocks = 0usize;
        for ly in 0..120usize {
            for lx in 0..160usize {
                let px_at = |x: usize, y: usize| -> [u8; 4] {
                    let i = (y * 320 + x) * 4;
                    [img_2x[i], img_2x[i + 1], img_2x[i + 2], img_2x[i + 3]]
                };
                let p00 = px_at(lx * 2, ly * 2);
                let p10 = px_at(lx * 2 + 1, ly * 2);
                let p01 = px_at(lx * 2, ly * 2 + 1);
                let p11 = px_at(lx * 2 + 1, ly * 2 + 1);
                if p00 != p10 || p00 != p01 || p00 != p11 {
                    subpixel_blocks += 1;
                }
            }
        }
        assert!(
            subpixel_blocks >= 500,
            "expected rich true @2x sub-pixel detail across offscreen rasterizers, got only {subpixel_blocks} distinct 2x2 blocks"
        );
    }
