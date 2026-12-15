//! Stage H2 root-cause hardening regression tests:
//! 1. `define_tokens!` `default_table()` through `theme_provider` into live `StyleSpec::compute()`
//! 2. Live `EvalEnv` (`clamp`, `min`, `max`, `50vw`, `50cqw`, `2em`, `1lh`, `calc(10%+4px)`, `calc(var(--*))`)
//! 3. `resolve_cache` 100% hit rate across repeated identical `diff()` cycles
//! 4. `end_text_frame()` L1 `cosmic-text` pin rotation
//! 5. `enabled:*` on `IssBox`, keyboard vs pointer `focus-visible:*`, and `IssAlignSnap` safety

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use std::sync::Arc;

#[cfg(feature = "tiny-skia")]
use iced::advanced::layout::Limits;
#[cfg(feature = "tiny-skia")]
use iced::advanced::widget::Tree;
#[cfg(feature = "tiny-skia")]
use iced::widget::Space;
#[cfg(feature = "tiny-skia")]
use iced::{Element, Font, Pixels, Size};

#[cfg(feature = "tiny-skia")]
use crate::{box_tw, theme_provider, with_iss_theme, IssColor, IssTheme, ResolvedLength};

#[cfg(feature = "tiny-skia")]
fn render_skia_bgra(
    mut elem: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer>,
    w: u32,
    h: u32,
) -> (Vec<u8>, Size) {
    use iced::advanced::renderer as adv_renderer;
    use iced::{mouse, Color, Point, Rectangle};

    let mut renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    let mut tree = Tree::new(&elem);
    let limits = Limits::new(Size::ZERO, Size::new(w as f32, h as f32));
    let node = elem.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let measured = node.size();
    let vp = Rectangle::new(Point::ORIGIN, Size::new(w as f32, h as f32));
    elem.as_widget().draw(
        &tree,
        &mut renderer,
        &iced::Theme::Dark,
        &adv_renderer::Style {
            text_color: Color::WHITE,
        },
        iced::advanced::Layout::new(&node),
        mouse::Cursor::Unavailable,
        &vp,
    );
    let mut pixmap = tiny_skia::Pixmap::new(w, h).expect("pixmap");
    let mut clip_mask = tiny_skia::Mask::new(w, h).expect("mask");
    renderer.draw(
        &mut pixmap.as_mut(),
        &mut clip_mask,
        &iced_graphics::Viewport::with_physical_size(Size::new(w, h), 1.0),
        &[vp],
        Color::BLACK,
    );
    (pixmap.data().to_vec(), measured)
}

#[cfg(feature = "tiny-skia")]
fn has_rgb_near(bgra: &[u8], tr: u8, tg: u8, tb: u8) -> bool {
    bgra.chunks_exact(4).any(|px| {
        let [b, g, r, a] = [px[0], px[1], px[2], px[3]];
        a > 240
            && (r as i16 - tr as i16).abs() <= 4
            && (g as i16 - tg as i16).abs() <= 4
            && (b as i16 - tb as i16).abs() <= 4
    })
}

iss_core::define_tokens! {
    mod h2_design_tokens {
        pub BRAND: IssColor = "--brand" => IssColor::hex(0x1E78B8);
        pub CARD_W: ResolvedLength = "--card-w" => ResolvedLength::Px(144.0);
        pub CARD_PAD: ResolvedLength = "--card-pad" => ResolvedLength::Px(12.0);
    }
}

#[cfg(feature = "tiny-skia")]
#[test]
fn define_tokens_flows_through_theme_provider_into_rendered_widgets() {
    let table = h2_design_tokens::default_table();

    // 1. Typed `Token<T>` + `var(--*)` flow through `theme_provider(table, ...)` into live
    //    `StyleSpec::compute()` and rendered pixels & layout dimensions.
    let typed_style = crate::typed::style()
        .bg_token(h2_design_tokens::BRAND)
        .w_token(h2_design_tokens::CARD_W)
        .h_px(48.0);
    let elem: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = theme_provider(
        Arc::clone(&table),
        box_tw(Space::new(), typed_style),
    );
    let (bgra, measured) = render_skia_bgra(elem, 200, 80);
    assert!(
        (measured.width - 144.0).abs() <= 1.0,
        "expected Token<ResolvedLength> width 144px from theme_provider, got {:?}",
        measured
    );
    assert!(
        has_rgb_near(&bgra, 0x1E, 0x78, 0xB8),
        "expected Token<IssColor> #1E78B8 rendered via theme_provider(define_tokens!::default_table())"
    );

    // 2. `tw!("bg-(--brand) w-[var(--card-w)] p-(--card-pad)")` also resolves from `default_table()`.
    let var_elem: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = theme_provider(
        Arc::clone(&table),
        box_tw(
            Space::new(),
            tw!("bg-(--brand) w-[var(--card-w)] h-[40px] p-(--card-pad)"),
        ),
    );
    let (var_bgra, var_measured) = render_skia_bgra(var_elem, 200, 80);
    assert!(
        (var_measured.width - 144.0).abs() <= 1.0,
        "expected var(--card-w) width 144px, got {:?}",
        var_measured
    );
    assert!(
        has_rgb_near(&var_bgra, 0x1E, 0x78, 0xB8),
        "expected bg-(--brand) #1E78B8 rendered from Arc<TokenTable>"
    );

    // 3. Nested precedence: outer `IssTheme` overridden by inner `Arc<TokenTable>` (lexical order).
    let outer_theme = Arc::new(IssTheme::new().var("--brand", IssColor::hex(0xDC2626)));
    let nested_elem: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = theme_provider(
        outer_theme,
        theme_provider(
            Arc::clone(&table),
            box_tw(Space::new(), tw!("bg-(--brand) w-[64px] h-[32px]")),
        ),
    );
    let (nested_bgra, _) = render_skia_bgra(nested_elem, 100, 60);
    assert!(
        has_rgb_near(&nested_bgra, 0x1E, 0x78, 0xB8),
        "inner Arc<TokenTable> must override outer IssTheme"
    );
    assert!(
        !has_rgb_near(&nested_bgra, 0xDC, 0x26, 0x26),
        "outer IssTheme color must not overwrite inner Arc<TokenTable>"
    );

    // 4. `with_iss_theme` accepts `Arc<TokenTable>` and feeds `current_active_token_table()`.
    with_iss_theme(Arc::clone(&table), || {
        let active = crate::current_active_token_table();
        assert_eq!(active.get_typed(h2_design_tokens::BRAND), Some(IssColor::hex(0x1E78B8)));
        assert_eq!(
            active.get_typed(h2_design_tokens::CARD_W),
            Some(ResolvedLength::Px(144.0))
        );
    });
}

#[cfg(feature = "tiny-skia")]
fn layout_box_size(
    mut elem: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer>,
    max_w: f32,
    max_h: f32,
) -> Size {
    let renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    let mut tree = Tree::new(&elem);
    let limits = Limits::new(Size::ZERO, Size::new(max_w, max_h));
    elem.as_widget_mut().layout(&mut tree, &renderer, &limits).size()
}

#[cfg(feature = "tiny-skia")]
#[test]
fn live_eval_env_resolves_clamp_min_max_vw_cqw_em_lh_and_calc_var() {
    // 1. `w-[clamp(200px,50%,600px)]` evaluates dynamically across 300px / 800px / 1600px parents.
    for (parent_w, expected_w) in [(300.0, 200.0), (800.0, 400.0), (1600.0, 600.0)] {
        let elem: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
            box_tw(Space::new(), tw!("w-[clamp(200px,50%,600px)] h-[24px]"));
        let sz = layout_box_size(elem, parent_w, 200.0);
        assert!(
            (sz.width - expected_w).abs() <= 1.0,
            "clamp(200px,50%,600px) in {parent_w}px parent: expected {expected_w}, got {:?}",
            sz
        );
    }

    // 2. `w-[min(100%,400px)]` and `w-[max(50%,300px)]` evaluate cleanly against parent bounds.
    let min_narrow = layout_box_size(
        box_tw(Space::new(), tw!("w-[min(100%,400px)] h-[20px]")),
        300.0,
        200.0,
    );
    let min_wide = layout_box_size(
        box_tw(Space::new(), tw!("w-[min(100%,400px)] h-[20px]")),
        800.0,
        200.0,
    );
    assert!((min_narrow.width - 300.0).abs() <= 1.0, "min(100%,400px) @300: {min_narrow:?}");
    assert!((min_wide.width - 400.0).abs() <= 1.0, "min(100%,400px) @800: {min_wide:?}");

    let max_narrow = layout_box_size(
        box_tw(Space::new(), tw!("w-[max(50%,300px)] h-[20px]")),
        400.0,
        200.0,
    );
    let max_wide = layout_box_size(
        box_tw(Space::new(), tw!("w-[max(50%,300px)] h-[20px]")),
        800.0,
        200.0,
    );
    assert!((max_narrow.width - 300.0).abs() <= 1.0, "max(50%,300px) @400: {max_narrow:?}");
    assert!((max_wide.width - 400.0).abs() <= 1.0, "max(50%,300px) @800: {max_wide:?}");

    // 3. `w-[50vw]` uses real viewport width (480px -> 240px, NOT hardcoded 640px).
    let vw_sz = layout_box_size(
        box_tw(Space::new(), tw!("w-[50vw] h-[20px]")),
        480.0,
        320.0,
    );
    assert!(
        (vw_sz.width - 240.0).abs() <= 1.0,
        "w-[50vw] on 480x320 viewport must be 240px, got {:?}",
        vw_sz
    );

    // 4. `w-[50cqw]` inside a 300px `@container` resolves to 150px.
    let mut cq_elem: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = box_tw(
        box_tw(Space::new(), tw!("w-[50cqw] h-[20px]")),
        tw!("@container w-[300px] h-[100px]"),
    );
    let renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    let mut tree = Tree::new(&cq_elem);
    let node = cq_elem.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &Limits::new(Size::ZERO, Size::new(800.0, 400.0)),
    );
    let child_bounds = node.children()[0].children()[0].bounds();
    assert!(
        (child_bounds.width - 150.0).abs() <= 1.0,
        "w-[50cqw] inside 300px @container must be 150px, got {:?}",
        child_bounds
    );

    // 5. `text-[32px] p-[2em]` resolves 2em = 64px padding (128px horizontal padding + 10px inner).
    let em_sz = layout_box_size(
        box_tw(
            box_tw(Space::new(), tw!("w-[10px] h-[10px]")),
            tw!("text-[32px] p-[2em]"),
        ),
        400.0,
        400.0,
    );
    assert!(
        (em_sz.width - 138.0).abs() <= 1.0 && (em_sz.height - 138.0).abs() <= 1.0,
        "text-[32px] p-[2em] around 10x10 must be 138x138, got {:?}",
        em_sz
    );

    // 6. `leading-10 p-[1lh]` resolves 1lh = 40px padding (80px + 10px = 90px).
    let lh_sz = layout_box_size(
        box_tw(
            box_tw(Space::new(), tw!("w-[10px] h-[10px]")),
            tw!("leading-10 p-[1lh]"),
        ),
        400.0,
        400.0,
    );
    assert!(
        (lh_sz.width - 90.0).abs() <= 1.0 && (lh_sz.height - 90.0).abs() <= 1.0,
        "leading-10 p-[1lh] around 10x10 must be 90x90, got {:?}",
        lh_sz
    );

    // 7. `p-[calc(10%+4px)]` inside 200px parent resolves to 24px per side (48 + 10 = 58px).
    let calc_pad_sz = layout_box_size(
        box_tw(
            box_tw(Space::new(), tw!("w-[10px] h-[10px]")),
            tw!("p-[calc(10%+4px)]"),
        ),
        200.0,
        200.0,
    );
    assert!(
        (calc_pad_sz.width - 58.0).abs() <= 1.0 && (calc_pad_sz.height - 58.0).abs() <= 1.0,
        "p-[calc(10%+4px)] in 200px parent around 10x10 must be 58x58, got {:?}",
        calc_pad_sz
    );

    // 8. `w-[calc(var(--card-w)+24px)]` via `theme_provider(default_table())` resolves 144+24 = 168px.
    let table = h2_design_tokens::default_table();
    let calc_var_sz = layout_box_size(
        theme_provider(
            table,
            box_tw(Space::new(), tw!("w-[calc(var(--card-w)+24px)] h-[20px]")),
        ),
        400.0,
        200.0,
    );
    assert!(
        (calc_var_sz.width - 168.0).abs() <= 1.0,
        "w-[calc(var(--card-w)+24px)] must be 168px, got {:?}",
        calc_var_sz
    );

    // 9. `IssRuntime::consume_computed` dispatches `overflow_clip_margin`.
    let clip_computed = tw!("overflow-clip [overflow-clip-margin:12px]")
        .as_style_ref()
        .compute_default();
    let rt = crate::runtime::IssRuntime::consume_computed(&clip_computed);
    assert!(
        (rt.overflow_clip_margin_px - 12.0).abs() <= 1e-3,
        "IssRuntime must consume overflow_clip_margin=12px, got {}",
        rt.overflow_clip_margin_px
    );
}

#[cfg(feature = "tiny-skia")]
#[test]
fn resolve_cache_hits_100_percent_across_repeated_identical_diffs() {
    use std::rc::Rc;

    let renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    let limits = Limits::new(Size::ZERO, Size::new(400.0, 200.0));

    // 1. Dynamic `IssBox` with `TwStyle` static spec: 100% cache hit across repeated `diff()`.
    let make_static_dyn = || -> Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> {
        box_tw(Space::new(), tw!("w-[120px] h-[40px] bg-blue-500 hover:bg-red-500"))
    };
    let mut elem = make_static_dyn();
    let mut tree = Tree::new(&elem);
    let _ = elem.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let (epoch0, ptr0) = {
        let st = tree.state.downcast_ref::<crate::iss_box::IssBoxTreeState>();
        let ptr = Rc::as_ptr(st.resolve_cache.borrow().as_ref().expect("cached box"));
        (st.diff_epoch, ptr)
    };
    for _ in 0..5 {
        let mut next = make_static_dyn();
        tree.diff(&next);
        let _ = next.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let st = tree.state.downcast_ref::<crate::iss_box::IssBoxTreeState>();
        assert_eq!(st.diff_epoch, epoch0, "identical diff must not bump diff_epoch");
        let ptr = Rc::as_ptr(st.resolve_cache.borrow().as_ref().expect("cached box"));
        assert_eq!(ptr, ptr0, "resolve_cache Rc must be reused with 100% hit rate");
    }

    // Mutating the style MUST bump `diff_epoch` and invalidate the cached resolution.
    let mut changed: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
        box_tw(Space::new(), tw!("w-[120px] h-[40px] bg-emerald-500 hover:bg-red-500"));
    tree.diff(&changed);
    let _ = changed.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let st_changed = tree.state.downcast_ref::<crate::iss_box::IssBoxTreeState>();
    assert_eq!(st_changed.diff_epoch, epoch0 + 1, "changed style must bump diff_epoch");

    // 2. Dynamic `IssBox` with freshly rebuilt `Owned` `IssStyle` (`.with()`): also 100% hit.
    let make_owned_dyn = || -> Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> {
        let composed = tw!("w-[100px] h-[32px]").with(tw!("bg-indigo-500 hover:bg-indigo-600"));
        box_tw(Space::new(), composed)
    };
    let mut owned_elem = make_owned_dyn();
    let mut owned_tree = Tree::new(&owned_elem);
    let _ = owned_elem.as_widget_mut().layout(&mut owned_tree, &renderer, &limits);
    let (owned_epoch0, owned_ptr0) = {
        let st = owned_tree
            .state
            .downcast_ref::<crate::iss_box::IssBoxTreeState>();
        let ptr = Rc::as_ptr(st.resolve_cache.borrow().as_ref().expect("cached owned box"));
        (st.diff_epoch, ptr)
    };
    for _ in 0..5 {
        let mut next = make_owned_dyn();
        owned_tree.diff(&next);
        let _ = next.as_widget_mut().layout(&mut owned_tree, &renderer, &limits);
        let st = owned_tree
            .state
            .downcast_ref::<crate::iss_box::IssBoxTreeState>();
        assert_eq!(st.diff_epoch, owned_epoch0, "equal Owned style diff must not bump diff_epoch");
        let ptr = Rc::as_ptr(st.resolve_cache.borrow().as_ref().expect("cached owned box"));
        assert_eq!(ptr, owned_ptr0, "equal Owned style must hit resolve_cache");
    }

    // 3. Dynamic `IssSurface`: 100% cache hit across repeated identical `diff()` cycles.
    let make_surf = || -> Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> {
        crate::surface_tw(
            Space::new(),
            tw!("w-[96px] h-[32px] bg-slate-800 hover:bg-slate-700"),
        )
    };
    let mut surf = make_surf();
    let mut surf_tree = Tree::new(&surf);
    let _ = surf.as_widget_mut().layout(&mut surf_tree, &renderer, &limits);
    let (surf_epoch0, surf_ptr0) = {
        let st = surf_tree
            .state
            .downcast_ref::<crate::iss_box::IssBoxTreeState>();
        let ptr = Rc::as_ptr(st.resolve_cache.borrow().as_ref().expect("cached surface"));
        (st.diff_epoch, ptr)
    };
    for _ in 0..5 {
        let mut next = make_surf();
        surf_tree.diff(&next);
        let _ = next.as_widget_mut().layout(&mut surf_tree, &renderer, &limits);
        let st = surf_tree
            .state
            .downcast_ref::<crate::iss_box::IssBoxTreeState>();
        assert_eq!(st.diff_epoch, surf_epoch0, "identical surface diff must not bump diff_epoch");
        let ptr = Rc::as_ptr(st.resolve_cache.borrow().as_ref().expect("cached surface"));
        assert_eq!(ptr, surf_ptr0, "identical surface must reuse resolve_cache");
    }
}

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
#[test]
fn end_text_frame_rotates_l1_cosmic_text_pins() {
    use iced_graphics::text as gtext;
    use iced_graphics::text::cosmic_text as ct;

    crate::end_text_frame();
    crate::end_text_frame();
    assert_eq!(
        crate::frame_context::FrameContext::with(crate::frame_context::FrameContext::text_pin_counts),
        (0, 0)
    );

    let buf = {
        let mut fs = gtext::font_system().write().expect("font system");
        Arc::new(ct::Buffer::new(fs.raw(), ct::Metrics::new(16.0, 24.0)))
    };
    let weak = Arc::downgrade(&buf);
    crate::typography::shaper::pin_text_buffer(&buf);
    drop(buf);

    assert_eq!(
        crate::frame_context::FrameContext::with(crate::frame_context::FrameContext::text_pin_counts),
        (1, 0)
    );
    assert!(weak.upgrade().is_some());

    crate::end_text_frame();
    assert_eq!(
        crate::frame_context::FrameContext::with(crate::frame_context::FrameContext::text_pin_counts),
        (0, 1)
    );
    assert!(weak.upgrade().is_some());

    crate::end_text_frame();
    assert_eq!(
        crate::frame_context::FrameContext::with(crate::frame_context::FrameContext::text_pin_counts),
        (0, 0)
    );
    assert!(weak.upgrade().is_none(), "buffer must drop after 2 frame rotations");
}

#[test]
fn occupancy_grid_bitset_handles_word_boundaries_and_growth() {
    let mut g = crate::flex_grid::OccupancyGrid::new(2, 4);
    assert!(g.is_free(0, 0, 2, 4));
    g.occupy(0, 1, 2, 2);
    assert!(!g.is_free(0, 2, 1, 1));
    assert!(!g.is_free(1, 1, 1, 1));
    assert!(g.is_free(0, 0, 2, 1));
    assert!(g.is_free(0, 3, 2, 1));

    // Grow across 64-bit word boundary (col 62..68 spans words 0 and 1).
    g.occupy(3, 62, 2, 6);
    assert!(!g.is_free(3, 63, 1, 1));
    assert!(!g.is_free(4, 64, 1, 1));
    assert!(!g.is_free(3, 67, 1, 1));
    assert!(g.is_free(3, 61, 2, 1));
    assert!(g.is_free(3, 68, 2, 1));
    assert!(!g.is_free(0, 1, 1, 1));
    assert!(g.is_free(0, 0, 1, 1));

    // Span across 3 words (col 2..140).
    g.occupy(5, 2, 1, 138);
    assert!(g.is_free(5, 0, 1, 2));
    assert!(!g.is_free(5, 70, 1, 1));
    assert!(!g.is_free(5, 139, 1, 1));
    assert!(g.is_free(5, 140, 1, 1));
}

#[cfg(feature = "tiny-skia")]
#[test]
fn measure_width_cache_bounded_eviction_keeps_hot_entries() {
    use iced::advanced::text as adv_text;

    crate::frame_context::FrameContext::with(|fc| {
        fc.measure_width_cache.borrow_mut().clear();
        fc.measure_width_tick.set(0);
    });
    let lh = adv_text::LineHeight::Absolute(Pixels(20.0));
    let hot = "hot-label-stage-h2";
    let _ = crate::typography::wrap::measure_str_plain_width::<
        iced_graphics::text::Paragraph,
    >(hot, Font::DEFAULT, 16.0, lh);

    for i in 0..2050u32 {
        if i == 2040 {
            let _ = crate::typography::wrap::measure_str_plain_width::<
                iced_graphics::text::Paragraph,
            >(hot, Font::DEFAULT, 16.0, lh);
        }
        let s = format!("w{i}");
        let _ = crate::typography::wrap::measure_str_plain_width::<
            iced_graphics::text::Paragraph,
        >(&s, Font::DEFAULT, 16.0, lh);
    }
    let (len, has_hot) = crate::frame_context::FrameContext::with(|fc| {
        let map = fc.measure_width_cache.borrow();
        let has_hot = map.values().any(|e| e.5 == hot);
        (map.len(), has_hot)
    });
    assert!(
        (900..crate::typography::wrap::MEASURE_WIDTH_CACHE_CAP).contains(&len),
        "bounded half eviction must keep ~half cache instead of clearing to 0, got {len}"
    );
    assert!(has_hot, "recently accessed hot entry must survive half eviction");
}

#[cfg(feature = "tiny-skia")]
#[test]
fn enabled_variant_matches_on_iss_box_unless_disabled() {
    let style = tw!("w-[80px] h-[30px] bg-slate-500 enabled:bg-emerald-500 disabled:bg-red-500");
    let em = iss_core::palette::EMERALD_500;
    let red = iss_core::palette::RED_500;

    // Enabled IssBox (default) must match `enabled:bg-emerald-500`.
    let (bgra_en, _) = render_skia_bgra(box_tw(Space::new(), style), 100, 50);
    assert!(
        has_rgb_near(&bgra_en, em.r, em.g, em.b),
        "enabled IssBox must match enabled:bg-emerald-500"
    );
    assert!(
        !has_rgb_near(&bgra_en, red.r, red.g, red.b),
        "enabled IssBox must not match disabled:bg-red-500"
    );

    // Disabled IssBox must match `disabled:bg-red-500` and NOT `enabled:*`.
    let (bgra_dis, _) = render_skia_bgra(
        crate::box_tw_state(Space::new(), style, crate::IssNodeState::new().disabled()),
        100,
        50,
    );
    assert!(
        has_rgb_near(&bgra_dis, red.r, red.g, red.b),
        "disabled IssBox must match disabled:bg-red-500"
    );
    assert!(
        !has_rgb_near(&bgra_dis, em.r, em.g, em.b),
        "disabled IssBox must not match enabled:bg-emerald-500"
    );
}

#[cfg(feature = "tiny-skia")]
#[test]
fn focus_visible_distinguishes_pointer_click_from_keyboard_navigation() {
    use iced::advanced::clipboard::Null as NullClipboard;
    use iced::advanced::renderer as adv_renderer;
    use iced::advanced::Shell;
    use iced::{keyboard, mouse, Color, Event, Point, Rectangle};

    let amber = iss_core::palette::AMBER_500;
    let blue = iss_core::palette::BLUE_500;

    let render_elem = |elem: &Element<'_, (), iced::Theme, iced_tiny_skia::Renderer>,
                       tree: &Tree,
                       node: &iced::advanced::layout::Node|
     -> Vec<u8> {
        let mut renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
        let vp = Rectangle::new(Point::ORIGIN, Size::new(200.0, 80.0));
        elem.as_widget().draw(
            tree,
            &mut renderer,
            &iced::Theme::Dark,
            &adv_renderer::Style {
                text_color: Color::WHITE,
            },
            iced::advanced::Layout::new(node),
            mouse::Cursor::Unavailable,
            &vp,
        );
        let mut pixmap = tiny_skia::Pixmap::new(200, 80).expect("pixmap");
        let mut clip_mask = tiny_skia::Mask::new(200, 80).expect("mask");
        renderer.draw(
            &mut pixmap.as_mut(),
            &mut clip_mask,
            &iced_graphics::Viewport::with_physical_size(Size::new(200, 80), 1.0),
            &[vp],
            Color::BLACK,
        );
        pixmap.data().to_vec()
    };

    // 1. `IssBox` wrapping a `TextInput` with distinct `focus:` (amber) vs `focus-visible:` (blue).
    let mut elem: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = box_tw(
        iced::widget::text_input("Type", ""),
        tw!("w-[160px] h-[36px] p-2 bg-slate-800 focus:bg-amber-500 focus-visible:bg-blue-500"),
    );
    let renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    let mut tree = Tree::new(&elem);
    let limits = Limits::new(Size::ZERO, Size::new(200.0, 80.0));
    let node = elem.as_widget_mut().layout(&mut tree, &renderer, &limits);
    let vp = Rectangle::new(Point::ORIGIN, Size::new(200.0, 80.0));

    // Step A: Mouse click focuses the input (`focus:*` ON), must NOT trigger `focus-visible:*`.
    let click_pos = Point::new(80.0, 18.0);
    let mut msgs = Vec::new();
    let mut shell = Shell::new(&mut msgs);
    let mut clip = NullClipboard;
    elem.as_widget_mut().update(
        &mut tree,
        &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        iced::advanced::Layout::new(&node),
        mouse::Cursor::Available(click_pos),
        &renderer,
        &mut clip,
        &mut shell,
        &vp,
    );
    {
        let st = tree.state.downcast_ref::<crate::iss_box::IssBoxTreeState>();
        assert!(st.live_focused, "mouse click must set live_focused");
        assert!(
            !st.live_focus_visible,
            "mouse click must NOT set live_focus_visible"
        );
    }
    let click_bgra = render_elem(&elem, &tree, &node);
    assert!(
        has_rgb_near(&click_bgra, amber.r, amber.g, amber.b),
        "mouse-focused IssBox must match focus:bg-amber-500"
    );
    assert!(
        !has_rgb_near(&click_bgra, blue.r, blue.g, blue.b),
        "mouse-focused IssBox must NOT match focus-visible:bg-blue-500"
    );

    // Also verify `input_tw` respects pointer modality when focused via mouse click.
    let mut inp: Element<'_, (), iced::Theme, iced_tiny_skia::Renderer> = crate::input_tw(
        "Type",
        "",
        tw!("w-[160px] h-[36px] bg-slate-800 focus:bg-amber-500 focus-visible:bg-blue-500"),
    )
    .on_input(|_| ())
    .into();
    let mut inp_tree = Tree::new(&inp);
    let inp_node = inp.as_widget_mut().layout(&mut inp_tree, &renderer, &limits);
    let mut inp_msgs = Vec::new();
    let mut inp_shell = Shell::new(&mut inp_msgs);
    inp.as_widget_mut().update(
        &mut inp_tree,
        &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        iced::advanced::Layout::new(&inp_node),
        mouse::Cursor::Available(click_pos),
        &renderer,
        &mut clip,
        &mut inp_shell,
        &vp,
    );
    // Iced 0.14 `TextInput` latches `last_status` on `RedrawRequested` before `draw()`.
    let mut redraw_msgs = Vec::new();
    let mut redraw_shell = Shell::new(&mut redraw_msgs);
    inp.as_widget_mut().update(
        &mut inp_tree,
        &Event::Window(iced::window::Event::RedrawRequested(iced::time::Instant::now())),
        iced::advanced::Layout::new(&inp_node),
        mouse::Cursor::Unavailable,
        &renderer,
        &mut clip,
        &mut redraw_shell,
        &vp,
    );
    let inp_click_bgra = render_elem(&inp, &inp_tree, &inp_node);
    assert!(
        has_rgb_near(&inp_click_bgra, amber.r, amber.g, amber.b),
        "mouse-focused input_tw must match focus:bg-amber-500"
    );
    assert!(
        !has_rgb_near(&inp_click_bgra, blue.r, blue.g, blue.b),
        "mouse-focused input_tw must NOT match focus-visible:bg-blue-500"
    );

    // Step B: Keyboard Tab press switches modality to keyboard (`focus-visible:*` ON).
    let tab_event = Event::Keyboard(keyboard::Event::KeyPressed {
        key: keyboard::Key::Named(keyboard::key::Named::Tab),
        modified_key: keyboard::Key::Named(keyboard::key::Named::Tab),
        physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Tab),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: None,
        repeat: false,
    });
    elem.as_widget_mut().update(
        &mut tree,
        &tab_event,
        iced::advanced::Layout::new(&node),
        mouse::Cursor::Unavailable,
        &renderer,
        &mut clip,
        &mut shell,
        &vp,
    );
    {
        let st = tree.state.downcast_ref::<crate::iss_box::IssBoxTreeState>();
        assert!(st.live_focused, "keyboard navigation keeps live_focused");
        assert!(
            st.live_focus_visible,
            "keyboard Tab must activate live_focus_visible"
        );
    }
    let kb_bgra = render_elem(&elem, &tree, &node);
    assert!(
        has_rgb_near(&kb_bgra, blue.r, blue.g, blue.b),
        "keyboard-focused IssBox must match focus-visible:bg-blue-500"
    );

    let inp_kb_bgra = render_elem(&inp, &inp_tree, &inp_node);
    assert!(
        has_rgb_near(&inp_kb_bgra, blue.r, blue.g, blue.b),
        "keyboard-focused input_tw must match focus-visible:bg-blue-500"
    );
}

#[cfg(feature = "tiny-skia")]
#[test]
fn iss_align_snap_empty_layout_does_not_panic() {
    use iced::advanced::clipboard::Null as NullClipboard;
    use iced::advanced::layout::Node;
    use iced::advanced::renderer as adv_renderer;
    use iced::advanced::widget::Operation;
    use iced::advanced::{Layout, Shell, Widget};
    use iced::{mouse, Color, Event, Point, Rectangle, Vector};

    struct NoopOp;
    impl Operation for NoopOp {
        fn container(&mut self, _id: Option<&iced::advanced::widget::Id>, _bounds: Rectangle) {}
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }
    }

    let mut snap: crate::decorators::IssAlignSnap<'_, (), iced::Theme, iced_tiny_skia::Renderer> =
        crate::decorators::IssAlignSnap::new(Space::new().into(), None, None, false, false);
    let mut tree = Tree::new(&snap as &dyn Widget<_, _, _>);
    let mut renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0));
    let empty_node = Node::new(Size::ZERO);
    let empty_layout = Layout::new(&empty_node);
    let vp = Rectangle::new(Point::ORIGIN, Size::new(100.0, 100.0));
    let mut msgs = Vec::new();
    let mut shell = Shell::new(&mut msgs);
    let mut clip = NullClipboard;
    let mut op = NoopOp;

    // None of the 5 Widget methods may unwrap-panic on an empty layout node.
    snap.operate(&mut tree, empty_layout, &renderer, &mut op);
    snap.update(
        &mut tree,
        &Event::Mouse(mouse::Event::CursorLeft),
        empty_layout,
        mouse::Cursor::Unavailable,
        &renderer,
        &mut clip,
        &mut shell,
        &vp,
    );
    snap.draw(
        &tree,
        &mut renderer,
        &iced::Theme::Dark,
        &adv_renderer::Style {
            text_color: Color::WHITE,
        },
        empty_layout,
        mouse::Cursor::Unavailable,
        &vp,
    );
    let inter = snap.mouse_interaction(
        &tree,
        empty_layout,
        mouse::Cursor::Unavailable,
        &vp,
        &renderer,
    );
    assert_eq!(inter, mouse::Interaction::None);
    assert!(snap
        .overlay(&mut tree, empty_layout, &renderer, &vp, Vector::ZERO)
        .is_none());
}
