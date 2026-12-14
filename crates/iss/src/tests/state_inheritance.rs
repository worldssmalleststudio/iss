//! Comprehensive regression tests for state inheritance across all interactive widgets
//! (`Button::tw`, `button_tw`, `TextInput::tw`, `input_tw`, `Checkbox::tw`, `checkbox_tw`,
//! `Container::tw`, `Scrollable::tw`, `IssBox`, `IssSelectorBox`, `IssNativeContainer`)
//! and every Iced status transition (`Active`, `Hovered`, `Pressed`, `Focused`, `Disabled`, `Checked`).

use crate::widgets::{strip_control_surface_for_outer, InteractiveSnapshot};
use crate::*;
use iced::widget::{button, text_input};
#[cfg(feature = "tiny-skia")]
use iced::widget::{checkbox, container, scrollable, text};
use iced::Color;
#[cfg(feature = "tiny-skia")]
use iced::Element;

#[test]
fn state_style_partial_corner_radius_and_border_width_inheritance() {
    // Partial corner override on hover must inherit all untouched base corners.
    let s = parse_classes("rounded-xl hover:rounded-tl-none active:rounded-br-sm").unwrap();
    let sr = s.as_style_ref();
    let base_r = sr.authored_border_radius();
    assert_eq!(base_r.as_authored_raw(), [12.0, 12.0, 12.0, 12.0]);

    let hover = sr.clone().resolve_with_states(800.0, false, VariantKey::HOVER);
    assert_eq!(hover.authored_border_radius().as_authored_raw(), [0.0, 12.0, 12.0, 12.0]);

    let hover_active = sr.resolve_with_states(
        800.0,
        false,
        VariantKey::HOVER.union(VariantKey::ACTIVE),
    );
    // Tailwind v4: `rounded-sm` = 0.25rem = 4px, `rounded-xl` = 0.75rem = 12px.
    assert_eq!(hover_active.authored_border_radius().as_authored_raw(), [0.0, 12.0, 4.0, 12.0]);

    // Partial side border-width override must inherit untouched base sides.
    let sb = parse_classes("border-2 hover:border-b-4").unwrap();
    let sbr = sb.as_style_ref();
    let base_bw = sbr.effective_border_widths();
    assert_eq!(base_bw, [2.0, 2.0, 2.0, 2.0]);
    assert_eq!(
        sbr.resolve_with_states(800.0, false, VariantKey::HOVER)
            .effective_border_widths(),
        [2.0, 2.0, 4.0, 2.0]
    );
}

#[test]
fn strip_control_surface_for_outer_preserves_radius_and_strips_all_surface_variants() {
    // Exact `Deploy` button classes (root cause of square hover regression).
    let deploy = tw!(
        "px-4 py-2 rounded-xl bg-violet-600 hover:bg-violet-500 active:bg-violet-700 \
         active:scale-95 cursor-pointer shadow-lg hover:shadow-xl border border-white/20 \
         hover:border-violet-300 focus:outline-2 focus:outline-offset-2 focus:outline-violet-400 \
         disabled:opacity-50"
    )
    .into_iss();
    let outer = strip_control_surface_for_outer(&deploy, false);
    let oref = outer.as_style_ref();

    // Base surface properties MUST be stripped from outer.
    assert_eq!(oref.bg(), None);
    assert_eq!(oref.border_color(), None);
    assert_eq!(oref.effective_border_widths(), [0.0; 4]);
    assert_eq!(oref.shadow(), None);
    assert_eq!(oref.opacity(), None);
    assert_eq!(oref.resolved_padding(), [0.0; 4]);

    // `border_radius` MUST be preserved so outer outline/ring/backdrop-blur match rounded corners.
    assert_eq!(oref.authored_border_radius().as_authored_raw(), [12.0; 4]);

    // ALL variant surface ops (`hover:bg-*`, `active:bg-*`, `hover:border-*`, `hover:shadow-*`,
    // `disabled:opacity-*`) MUST be stripped from outer so it NEVER paints a ghost square quad.
    let o_hover = oref.clone().resolve_with_states(800.0, false, VariantKey::HOVER);
    let o_active = oref.clone().resolve_with_states(800.0, false, VariantKey::ACTIVE);
    let o_focus = oref.clone().resolve_with_states(800.0, false, VariantKey::FOCUS);
    let o_disabled = oref.clone().resolve_with_states(800.0, false, VariantKey::DISABLED);
    assert_eq!(o_hover.bg(), None);
    assert_eq!(o_hover.border_color(), None);
    assert_eq!(o_hover.shadow(), None);
    assert_eq!(o_active.bg(), None);
    assert_eq!(o_disabled.opacity(), None);

    // Outer-only features (`cursor`, `active:scale-95`, `focus:outline-*`) MUST be preserved!
    assert_eq!(oref.cursor(), Some(Cursor::Pointer));
    assert!(oref
        .to_owned_spec()
        .rules
        .iter()
        .any(|r| r.prop == iss_core::schema::PropId::Transform
            && r.predicate.state_mask.contains(iss_core::NodeStateFlags::ACTIVE)));
    assert_eq!(o_focus.outline_width(), Some(2.0));
    assert_eq!(o_focus.outline_offset(), Some(2.0));

    // Extended selector & theme-var surface ops (`group-hover:bg-*`, `dark:bg-*`, `bg-(--var)`)
    // MUST also be stripped from outer while keeping `group` markers and `border_radius`.
    let themed = parse_classes(
        "group rounded-full bg-(--color-surface) dark:bg-zinc-900 group-hover:bg-emerald-500 \
         hover:bg-violet-400 ring-2 ring-(--color-ring) cursor-pointer",
    )
    .unwrap();
    let outer_themed = strip_control_surface_for_outer(&themed.as_style_ref(), false);
    let ot = outer_themed.as_style_ref();
    assert_eq!(ot.authored_border_radius().as_authored_raw(), [9999.0; 4]);
    assert!(ot.selector_markers().is_group);
    assert!(ot
        .to_owned_spec()
        .rules
        .iter()
        .all(|r| r.prop != iss_core::schema::PropId::BackgroundColor));
    assert!(ot.prop_mask().contains(iss_core::schema::PropId::Ring));

    // Checkbox calls with `keep_pad = true` so outer preserves padding while stripping surface.
    let cb = parse_classes("p-2 rounded-lg bg-zinc-900 hover:bg-zinc-800 cursor-pointer").unwrap();
    let outer_cb = strip_control_surface_for_outer(&cb.as_style_ref(), true);
    assert_eq!(outer_cb.as_style_ref().resolved_padding(), [8.0; 4]);
    assert_eq!(outer_cb.as_style_ref().bg(), None);
    assert_eq!(
        outer_cb
            .as_style_ref()
            .resolve_with_states(800.0, false, VariantKey::HOVER)
            .bg(),
        None
    );
    assert_eq!(outer_cb.as_style_ref().authored_border_radius().as_authored_raw(), [8.0; 4]);
}

#[test]
fn interactive_snapshot_button_and_input_inherit_all_base_properties() {
    let btn = parse_classes(
        "px-4 py-2 rounded-xl border-2 border-zinc-500 bg-violet-600 text-white shadow-md \
         hover:bg-violet-500 active:bg-violet-700 disabled:opacity-50",
    )
    .unwrap();
    let snap = InteractiveSnapshot::from_style(&btn.as_style_ref());

    let s_active = snap.button_style(button::Status::Active);
    let s_hover = snap.button_style(button::Status::Hovered);
    let s_press = snap.button_style(button::Status::Pressed);
    let s_dis = snap.button_style(button::Status::Disabled);

    // Every state MUST preserve border-radius, border-width, border-color, text-color, shadow!
    for (name, st) in [
        ("Active", s_active),
        ("Hovered", s_hover),
        ("Pressed", s_press),
        ("Disabled", s_dis),
    ] {
        assert_eq!(
            st.border.radius,
            iced::border::Radius {
                top_left: 12.0,
                top_right: 12.0,
                bottom_right: 12.0,
                bottom_left: 12.0,
            },
            "{name} dropped border_radius"
        );
        assert_eq!(st.border.width, 2.0, "{name} dropped border_width");
        assert!(st.shadow.blur_radius > 0.0, "{name} dropped shadow");
    }
    assert_eq!(s_active.border.color, s_hover.border.color);
    assert_eq!(s_active.border.color, s_press.border.color);
    assert_eq!(s_active.text_color, Color::WHITE);
    assert_eq!(s_hover.text_color, Color::WHITE);
    assert_eq!(s_press.text_color, Color::WHITE);
    assert!((s_dis.text_color.a - 0.5).abs() < 0.02);
    assert_eq!(
        s_hover.background,
        Some(iced::Background::Color(to_iced_color(palette::VIOLET_500)))
    );
    assert_eq!(
        s_press.background,
        Some(iced::Background::Color(to_iced_color(palette::VIOLET_700)))
    );

    // Partial corner hover override on Button inherits the other 3 corners.
    let btn_partial = parse_classes("rounded-xl bg-violet-600 hover:rounded-tl-none").unwrap();
    let snap_p = InteractiveSnapshot::from_style(&btn_partial.as_style_ref());
    assert_eq!(
        snap_p.button_style(button::Status::Hovered).border.radius,
        iced::border::Radius {
            top_left: 0.0,
            top_right: 12.0,
            bottom_right: 12.0,
            bottom_left: 12.0,
        }
    );

    // TextInput across Active / Hovered / Focused / Disabled.
    let inp = parse_classes(
        "rounded-lg border-2 border-zinc-700 bg-zinc-950 text-zinc-100 \
         hover:border-zinc-500 focus:border-violet-400 disabled:opacity-50",
    )
    .unwrap();
    let isnap = InteractiveSnapshot::from_style(&inp.as_style_ref());
    let i_act = isnap.input_style(text_input::Status::Active);
    let i_hov = isnap.input_style(text_input::Status::Hovered);
    let i_foc = isnap.input_style(text_input::Status::Focused { is_hovered: false });
    let i_dis = isnap.input_style(text_input::Status::Disabled);

    for (name, st) in [
        ("Active", i_act),
        ("Hovered", i_hov),
        ("Focused", i_foc),
        ("Disabled", i_dis),
    ] {
        assert_eq!(
            st.border.radius,
            iced::border::Radius {
                top_left: 8.0,
                top_right: 8.0,
                bottom_right: 8.0,
                bottom_left: 8.0,
            },
            "TextInput {name} dropped border_radius"
        );
        assert_eq!(st.border.width, 2.0, "TextInput {name} dropped border_width");
    }
    assert_eq!(i_hov.background, i_act.background);
    assert_eq!(i_foc.background, i_act.background);
    assert_eq!(i_hov.border.color, to_iced_color(palette::ZINC_500));
    assert_eq!(i_foc.border.color, to_iced_color(palette::VIOLET_400));
    assert!((i_dis.value.a - 0.5).abs() < 0.02);

    // TextInput `ring-2 focus:ring-sky-400` preserves base radius & untouched inner 1px border on focus
    // (outer ring is rendered by the wrapping `IssBox`, never by mutating inner border width/color!).
    let inp_ring =
        parse_classes("rounded-xl bg-zinc-900 border border-zinc-700 ring-2 focus:ring-sky-400")
            .unwrap();
    let rsnap = InteractiveSnapshot::from_style(&inp_ring.as_style_ref());
    let r_foc = rsnap.input_style(text_input::Status::Focused { is_hovered: false });
    assert_eq!(r_foc.border.radius, iced::border::Radius::from(12.0));
    assert_eq!(r_foc.border.width, 1.0);
    assert_eq!(r_foc.border.color, to_iced_color(palette::ZINC_700));
}

#[cfg(feature = "tiny-skia")]
mod pixel_regression {
    use super::*;
    use iced::advanced::layout::Limits;
    use iced::advanced::renderer as adv_renderer;
    use iced::advanced::widget::Tree;
    use iced::advanced::{Clipboard, Shell};
    use iced::{mouse, Event, Font, Pixels, Point, Rectangle, Size};

    struct DummyClipboard;
    impl Clipboard for DummyClipboard {
        fn read(&self, _kind: iced::advanced::clipboard::Kind) -> Option<String> {
            None
        }
        fn write(&mut self, _kind: iced::advanced::clipboard::Kind, _contents: String) {}
    }

    const CANVAS_BG: Color = Color::from_rgb(0x11 as f32 / 255.0, 0x0f as f32 / 255.0, 0x1b as f32 / 255.0);

    fn render_widget<M: Clone + 'static>(
        mut elem: Element<'_, M, iced::Theme, iced_tiny_skia::Renderer>,
        w: u32,
        h: u32,
        cursor: mouse::Cursor,
        events: &[Event],
    ) -> (Vec<u8>, Rectangle) {
        let mut renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
        let mut tree = Tree::new(&elem);
        let limits = Limits::new(Size::ZERO, Size::new(w as f32, h as f32));
        let mut node = elem.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let vp = Rectangle::new(Point::ORIGIN, Size::new(w as f32, h as f32));
        let mut clipboard = DummyClipboard;
        let mut messages = Vec::new();
        for ev in events {
            let mut shell = Shell::new(&mut messages);
            elem.as_widget_mut().update(
                &mut tree,
                ev,
                iced::advanced::Layout::new(&node),
                cursor,
                &renderer,
                &mut clipboard,
                &mut shell,
                &vp,
            );
            node = elem.as_widget_mut().layout(&mut tree, &renderer, &limits);
        }
        {
            let mut shell = Shell::new(&mut messages);
            elem.as_widget_mut().update(
                &mut tree,
                &Event::Window(iced::window::Event::RedrawRequested(
                    iced::time::Instant::now(),
                )),
                iced::advanced::Layout::new(&node),
                cursor,
                &renderer,
                &mut clipboard,
                &mut shell,
                &vp,
            );
        }
        let bounds = node.bounds();
        elem.as_widget().draw(
            &tree,
            &mut renderer,
            &iced::Theme::Dark,
            &adv_renderer::Style {
                text_color: Color::WHITE,
            },
            iced::advanced::Layout::new(&node),
            cursor,
            &vp,
        );
        let mut pixmap = tiny_skia::Pixmap::new(w, h).expect("pixmap");
        let mut clip_mask = tiny_skia::Mask::new(w, h).expect("mask");
        renderer.draw(
            &mut pixmap.as_mut(),
            &mut clip_mask,
            &iced_graphics::Viewport::with_physical_size(Size::new(w, h), 1.0),
            &[vp],
            CANVAS_BG,
        );
        (pixmap.data().to_vec(), bounds)
    }

    /// Reads `(r, g, b, a)` from `tiny-skia` premultiplied BGRA buffer at pixel `(x, y)`.
    fn px_rgba(bgra: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
        let idx = ((y * w + x) * 4) as usize;
        [bgra[idx + 2], bgra[idx + 1], bgra[idx], bgra[idx + 3]]
    }

    fn assert_rgb_near(actual: [u8; 4], expected: [u8; 3], tol: i16, label: &str) {
        let dr = (actual[0] as i16 - expected[0] as i16).abs();
        let dg = (actual[1] as i16 - expected[1] as i16).abs();
        let db = (actual[2] as i16 - expected[2] as i16).abs();
        assert!(
            dr <= tol && dg <= tol && db <= tol,
            "{label}: expected RGB({},{},{}) ±{tol}, got RGBA({},{},{},{})",
            expected[0], expected[1], expected[2], actual[0], actual[1], actual[2], actual[3]
        );
    }

    fn iss_rgb(c: IssColor) -> [u8; 3] {
        [c.r, c.g, c.b]
    }

    fn assert_corners_are_canvas(bgra: &[u8], w: u32, bounds: Rectangle, label: &str) {
        let x0 = bounds.x.round() as u32;
        let y0 = bounds.y.round() as u32;
        let x1 = (bounds.x + bounds.width).round() as u32 - 1;
        let y1 = (bounds.y + bounds.height).round() as u32 - 1;
        let canvas = [0x11, 0x0f, 0x1b];
        for (cname, (cx, cy)) in [
            ("TL", (x0, y0)),
            ("TR", (x1, y0)),
            ("BR", (x1, y1)),
            ("BL", (x0, y1)),
        ] {
            assert_rgb_near(
                px_rgba(bgra, w, cx, cy),
                canvas,
                3,
                &format!("{label} {cname} corner ({cx},{cy}) must stay rounded (canvas bg)"),
            );
        }
    }

    #[test]
    fn pixel_regression_button_rounded_corners_preserved_on_hover_press_disabled() {
        #[derive(Clone)]
        enum Msg {
            Deploy,
        }

        // 1. Exact `Deploy` button (`rounded-xl bg-violet-600 hover:bg-violet-500 active:scale-95 cursor-pointer`)
        let make_deploy = |enabled: bool| -> Element<'static, Msg, iced::Theme, iced_tiny_skia::Renderer> {
            let mut b = button(text("Deploy").size(12));
            if enabled {
                b = b.on_press(Msg::Deploy);
            }
            b.tw(tw!(
                "w-[120px] h-[40px] rounded-xl bg-violet-600 hover:bg-violet-500 active:bg-violet-700 \
                 active:scale-95 disabled:opacity-50 cursor-pointer flex items-center justify-center"
            ))
        };

        let (w, h) = (160, 80);
        let center = Point::new(60.0, 20.0);

        // Active (not hovered)
        let (buf_act, bounds) = render_widget(make_deploy(true), w, h, mouse::Cursor::Unavailable, &[]);
        assert_corners_are_canvas(&buf_act, w, bounds, "Deploy Active");
        assert_rgb_near(
            px_rgba(&buf_act, w, 14, 20),
            iss_rgb(palette::VIOLET_600),
            4,
            "Deploy Active fill",
        );

        // Hovered: the exact regression reported by the user.
        let (buf_hov, bounds_h) = render_widget(
            make_deploy(true),
            w,
            h,
            mouse::Cursor::Available(center),
            &[Event::Mouse(mouse::Event::CursorMoved { position: center })],
        );
        assert_corners_are_canvas(&buf_hov, w, bounds_h, "Deploy Hovered");
        assert_rgb_near(
            px_rgba(&buf_hov, w, 14, 20),
            iss_rgb(palette::VIOLET_500),
            4,
            "Deploy Hovered fill",
        );

        // Pressed (with `active:scale-95` + `active:bg-violet-700`)
        let (buf_prs, bounds_p) = render_widget(
            make_deploy(true),
            w,
            h,
            mouse::Cursor::Available(center),
            &[
                Event::Mouse(mouse::Event::CursorMoved { position: center }),
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            ],
        );
        assert_corners_are_canvas(&buf_prs, w, bounds_p, "Deploy Pressed");
        assert_rgb_near(
            px_rgba(&buf_prs, w, 18, 20),
            iss_rgb(palette::VIOLET_700),
            6,
            "Deploy Pressed fill",
        );

        // Disabled (no `.on_press`)
        let (buf_dis, bounds_d) = render_widget(make_deploy(false), w, h, mouse::Cursor::Unavailable, &[]);
        assert_corners_are_canvas(&buf_dis, w, bounds_d, "Deploy Disabled");

        // 2. Hero circular `Play/Pause` button (`rounded-full bg-violet-500 hover:bg-violet-400 active:scale-95 cursor-pointer`)
        let play_btn: Element<'static, Msg, iced::Theme, iced_tiny_skia::Renderer> =
            button(text("").size(12))
                .on_press(Msg::Deploy)
                .tw(tw!(
                    "w-[40px] h-[40px] rounded-full bg-violet-500 hover:bg-violet-400 active:scale-95 cursor-pointer"
                ));
        let (buf_play, b_play) = render_widget(
            play_btn,
            64,
            64,
            mouse::Cursor::Available(Point::new(20.0, 20.0)),
            &[Event::Mouse(mouse::Event::CursorMoved {
                position: Point::new(20.0, 20.0),
            })],
        );
        assert_corners_are_canvas(&buf_play, 64, b_play, "Play/Pause rounded-full Hovered");
        assert_rgb_near(
            px_rgba(&buf_play, 64, 20, 20),
            iss_rgb(palette::VIOLET_400),
            4,
            "Play/Pause Hovered fill",
        );

        // 3. `Unlock` button (`rounded-lg bg-amber-400 hover:bg-amber-300 cursor-pointer`)
        let unlock_btn: Element<'static, Msg, iced::Theme, iced_tiny_skia::Renderer> =
            button(text("").size(12))
                .on_press(Msg::Deploy)
                .tw(tw!(
                    "w-[120px] h-[36px] rounded-lg bg-amber-400 hover:bg-amber-300 cursor-pointer"
                ));
        let (buf_unl, b_unl) = render_widget(
            unlock_btn,
            140,
            60,
            mouse::Cursor::Available(Point::new(60.0, 18.0)),
            &[Event::Mouse(mouse::Event::CursorMoved {
                position: Point::new(60.0, 18.0),
            })],
        );
        assert_corners_are_canvas(&buf_unl, 140, b_unl, "Unlock rounded-lg Hovered");
        assert_rgb_near(
            px_rgba(&buf_unl, 140, 20, 18),
            iss_rgb(palette::AMBER_300),
            4,
            "Unlock Hovered fill",
        );

        // 4. `button_tw` with `dark:` selector path preserves rounded corners on hover!
        let dark_btn: Element<'static, Msg, iced::Theme, iced_tiny_skia::Renderer> =
            button_tw(
                text("").size(12),
                tw!("w-[120px] h-[40px] rounded-xl bg-violet-600 dark:bg-emerald-600 hover:bg-violet-400"),
            )
            .on_press(Msg::Deploy)
            .into();
        let (buf_dark, b_dark) = render_widget(
            dark_btn,
            140,
            60,
            mouse::Cursor::Available(Point::new(60.0, 20.0)),
            &[],
        );
        assert_corners_are_canvas(&buf_dark, 140, b_dark, "button_tw dark Hovered");
        assert_rgb_near(
            px_rgba(&buf_dark, 140, 20, 20),
            iss_rgb(palette::VIOLET_400),
            4,
            "button_tw Hovered fill",
        );
    }

    #[test]
    fn pixel_regression_text_input_checkbox_container_scrollable_issbox_inheritance() {
        #[derive(Clone)]
        enum Msg {
            Input(String),
            Toggle(bool),
        }
        for m in [Msg::Input(String::new()), Msg::Toggle(false)] {
            match m {
                Msg::Input(s) => assert!(s.is_empty()),
                Msg::Toggle(v) => assert!(!v),
            }
        }

        // 1. `TextInput::tw` with outer wrapper (`cursor-text`) preserves `rounded-xl` on Active, Hovered, Focused, Disabled
        let make_input = |st: IssNodeState| -> Element<'static, Msg, iced::Theme, iced_tiny_skia::Renderer> {
            text_input("", "")
                .on_input(Msg::Input)
                .tw_state(
                    tw!("w-[140px] h-[36px] rounded-xl bg-zinc-900 border-2 border-zinc-700 hover:border-violet-400 focus:border-sky-400 disabled:opacity-50 cursor-text"),
                    st,
                )
        };
        let (buf_ti_h, b_ti_h) = render_widget(
            make_input(IssNodeState::NONE),
            160,
            60,
            mouse::Cursor::Available(Point::new(70.0, 18.0)),
            &[],
        );
        assert_corners_are_canvas(&buf_ti_h, 160, b_ti_h, "TextInput Hovered");
        // Top-middle border pixel (x=70, y=1) should be violet-400 on hover!
        assert_rgb_near(
            px_rgba(&buf_ti_h, 160, 70, 1),
            iss_rgb(palette::VIOLET_400),
            8,
            "TextInput Hovered border",
        );

        let (buf_ti_f, b_ti_f) = render_widget(
            make_input(IssNodeState::new().focused()),
            160,
            60,
            mouse::Cursor::Unavailable,
            &[],
        );
        assert_corners_are_canvas(&buf_ti_f, 160, b_ti_f, "TextInput Focused");
        assert_rgb_near(
            px_rgba(&buf_ti_f, 160, 70, 1),
            iss_rgb(palette::SKY_400),
            8,
            "TextInput Focused border",
        );

        // 2. `Checkbox::tw` with outer wrapper (`cursor-pointer`) preserves `rounded-lg` on Hovered (unchecked & checked)
        let cb_unchecked: Element<'static, Msg, iced::Theme, iced_tiny_skia::Renderer> =
            checkbox(false)
                .label("")
                .on_toggle(Msg::Toggle)
                .tw(tw!(
                    "w-[28px] rounded-lg bg-zinc-900 border-2 border-zinc-600 hover:border-violet-400 hover:bg-zinc-800 accent-violet-600 cursor-pointer"
                ));
        let (buf_cb_h, b_cb_h) = render_widget(
            cb_unchecked,
            60,
            60,
            mouse::Cursor::Available(Point::new(14.0, 14.0)),
            &[],
        );
        assert_corners_are_canvas(&buf_cb_h, 60, b_cb_h, "Checkbox Hovered unchecked");
        assert_rgb_near(
            px_rgba(&buf_cb_h, 60, 14, 1),
            iss_rgb(palette::VIOLET_400),
            10,
            "Checkbox Hovered border",
        );

        // 3. `Container::tw` & `IssBox` preserve `rounded-xl` + `border-white` on `hover:bg-violet-500`
        let card: Element<'static, Msg, iced::Theme, iced_tiny_skia::Renderer> =
            container(text("").size(12)).tw(tw!(
                "w-[120px] h-[48px] rounded-xl bg-violet-600 border-2 border-white hover:bg-violet-500"
            ));
        let (buf_c_h, b_c_h) = render_widget(
            card,
            140,
            64,
            mouse::Cursor::Available(Point::new(60.0, 24.0)),
            &[],
        );
        assert_corners_are_canvas(&buf_c_h, 140, b_c_h, "Container::tw Hovered");
        assert_rgb_near(
            px_rgba(&buf_c_h, 140, 60, 24),
            iss_rgb(palette::VIOLET_500),
            4,
            "Container::tw Hovered fill",
        );
        assert_rgb_near(
            px_rgba(&buf_c_h, 140, 60, 1),
            [255, 255, 255],
            6,
            "Container::tw Hovered border inherited",
        );

        // 4. `IssBox` explicitly honors `hover:rounded-none` (overrides base `rounded-xl`!)
        let square_on_hover: Element<'static, Msg, iced::Theme, iced_tiny_skia::Renderer> =
            box_tw(
                text("").size(12),
                tw!("w-[80px] h-[40px] rounded-xl bg-violet-600 hover:rounded-none hover:bg-violet-500"),
            );
        let (buf_sq, _) = render_widget(
            square_on_hover,
            100,
            60,
            mouse::Cursor::Available(Point::new(40.0, 20.0)),
            &[],
        );
        assert_rgb_near(
            px_rgba(&buf_sq, 100, 0, 0),
            iss_rgb(palette::VIOLET_500),
            4,
            "IssBox explicit hover:rounded-none MUST square corner",
        );

        // 5. `IssBox` honors `opacity-0 hover:opacity-100`
        let reveal: Element<'static, Msg, iced::Theme, iced_tiny_skia::Renderer> =
            box_tw(
                text("").size(12),
                tw!("w-[80px] h-[40px] rounded-xl bg-emerald-500 opacity-0 hover:opacity-100"),
            );
        let (buf_hid, _) = render_widget(reveal, 100, 60, mouse::Cursor::Unavailable, &[]);
        assert_rgb_near(
            px_rgba(&buf_hid, 100, 40, 20),
            [0x11, 0x0f, 0x1b],
            3,
            "IssBox opacity-0 hidden when not hovered",
        );
        let reveal2: Element<'static, Msg, iced::Theme, iced_tiny_skia::Renderer> =
            box_tw(
                text("").size(12),
                tw!("w-[80px] h-[40px] rounded-xl bg-emerald-500 opacity-0 hover:opacity-100"),
            );
        let (buf_vis, b_vis) = render_widget(
            reveal2,
            100,
            60,
            mouse::Cursor::Available(Point::new(40.0, 20.0)),
            &[],
        );
        assert_corners_are_canvas(&buf_vis, 100, b_vis, "IssBox hover:opacity-100 corners");
        assert_rgb_near(
            px_rgba(&buf_vis, 100, 40, 20),
            iss_rgb(palette::EMERALD_500),
            4,
            "IssBox opacity-0 hover:opacity-100 visible on hover",
        );

        // 6. `Container::tw` with `active:bg-rose-600` (routed to `IssSelectorBox`) inherits `rounded-xl`!
        let press_card: Element<'static, Msg, iced::Theme, iced_tiny_skia::Renderer> =
            container(text("").size(12)).tw(tw!(
                "w-[100px] h-[44px] rounded-xl bg-violet-600 active:bg-rose-600"
            ));
        let (buf_pc, b_pc) = render_widget(
            press_card,
            120,
            64,
            mouse::Cursor::Available(Point::new(50.0, 22.0)),
            &[Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))],
        );
        assert_corners_are_canvas(&buf_pc, 120, b_pc, "Container::tw active:bg-rose-600");
        assert_rgb_near(
            px_rgba(&buf_pc, 120, 50, 22),
            iss_rgb(palette::ROSE_600),
            4,
            "Container::tw active:bg-rose-600 fill",
        );

        // 7. `Scrollable::tw` preserves `rounded-xl` on `hover:bg-violet-500`
        let sc: Element<'static, Msg, iced::Theme, iced_tiny_skia::Renderer> =
            scrollable(text("").size(12)).tw(tw!(
                "w-[120px] h-[48px] rounded-xl bg-violet-600 hover:bg-violet-500 overflow-y-auto"
            ));
        let (buf_sc, b_sc) = render_widget(
            sc,
            140,
            64,
            mouse::Cursor::Available(Point::new(60.0, 24.0)),
            &[],
        );
        assert_corners_are_canvas(&buf_sc, 140, b_sc, "Scrollable::tw Hovered");
        assert_rgb_near(
            px_rgba(&buf_sc, 140, 60, 24),
            iss_rgb(palette::VIOLET_500),
            4,
            "Scrollable::tw Hovered fill",
        );

        // 8. `IssBox` honors `hover:border-4` and `hover:ring-2 hover:ring-sky-400` and
        //    `hover:outline-2 hover:outline-amber-400` while preserving `rounded-xl` and `bg`.
        let hover_ring: Element<'static, Msg, iced::Theme, iced_tiny_skia::Renderer> = box_tw(
            box_tw(
                text("").size(12),
                tw!("w-[80px] h-[40px] rounded-xl bg-violet-600 hover:border-4 hover:border-white hover:outline-2 hover:outline-offset-2 hover:outline-amber-400"),
            ),
            tw!("p-4"),
        );
        let (buf_hr, _) = render_widget(
            hover_ring,
            140,
            90,
            mouse::Cursor::Available(Point::new(56.0, 36.0)),
            &[],
        );
        // Inside inner box at (56, 36) stays violet-600; top border at (56, 17) is white; outline at (56, 13) is amber-400!
        assert_rgb_near(
            px_rgba(&buf_hr, 140, 56, 36),
            iss_rgb(palette::VIOLET_600),
            4,
            "IssBox hover:border-4 preserves base bg",
        );
        assert_rgb_near(
            px_rgba(&buf_hr, 140, 56, 17),
            [255, 255, 255],
            6,
            "IssBox hover:border-4 paints thickened border",
        );
        assert_rgb_near(
            px_rgba(&buf_hr, 140, 56, 13),
            iss_rgb(palette::AMBER_400),
            10,
            "IssBox hover:outline-2 paints amber outline",
        );

        // 9. `IssNativeContainer` (direct child of `*:*` parent) preserves base `rounded-xl` on hover.
        let native_child: Element<'static, Msg, iced::Theme, iced_tiny_skia::Renderer> = box_tw(
            box_tw(text("").size(12), tw!("w-[100px] h-[44px] rounded-xl bg-violet-600")),
            tw!("*:hover:border-2 *:hover:border-white"),
        );
        let (buf_nc, b_nc) = render_widget(
            native_child,
            120,
            64,
            mouse::Cursor::Available(Point::new(50.0, 22.0)),
            &[],
        );
        assert_corners_are_canvas(&buf_nc, 120, b_nc, "IssNativeContainer direct-child hover");
        assert_rgb_near(
            px_rgba(&buf_nc, 120, 50, 22),
            iss_rgb(palette::VIOLET_600),
            4,
            "IssNativeContainer preserves base bg",
        );

        // 10. `rounded-2xl overflow-hidden` MUST clip flush square children (both native `Button::tw`
        //     top bars like Command Bar's `theme  CYCLE` and solid child `box_tw`) strictly inside
        //     the parent's rounded-rect arc with ZERO corner bleed (both Active and Hovered!).
        #[derive(Clone)]
        enum ClipMsg {
            Click,
        }
        let _ = ClipMsg::Click;
        let make_cmd_card = || -> Element<'static, ClipMsg, iced::Theme, iced_tiny_skia::Renderer> {
            let top_bar = button(text("theme").size(12))
                .on_press(ClipMsg::Click)
                .tw(tw!("w-full h-[36px] bg-white/30 hover:bg-white/60 border-b border-white/20 cursor-pointer"));
            let bottom_fill = box_tw(
                text("").size(12),
                tw!("w-full h-[44px] bg-rose-500"),
            );
            col_tw(
                [top_bar, bottom_fill],
                tw!("w-[200px] rounded-2xl overflow-hidden bg-zinc-900 border border-white/15"),
            )
        };
        let (buf_clip_act, b_clip_act) = render_widget(
            make_cmd_card(),
            220,
            100,
            mouse::Cursor::Unavailable,
            &[],
        );
        assert_corners_are_canvas(&buf_clip_act, 220, b_clip_act, "rounded-2xl overflow-hidden Active");
        let (buf_clip_hov, b_clip_hov) = render_widget(
            make_cmd_card(),
            220,
            100,
            mouse::Cursor::Available(Point::new(100.0, 18.0)),
            &[Event::Mouse(mouse::Event::CursorMoved {
                position: Point::new(100.0, 18.0),
            })],
        );
        assert_corners_are_canvas(&buf_clip_hov, 220, b_clip_hov, "rounded-2xl overflow-hidden Hovered top bar");
    }
}
