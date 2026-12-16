//! Pass Q1 root-cause regression tests (dual-backend: `tiny-skia` + `wgpu`) covering:
//! - P0-1: 1px 3D projective warp and steep grazing-angle perspective without OOB or fixed16 wrap
//! - P0-2: High `backdrop-saturate-[20000%]` Q8 backdrop blur without signed `i32` overflow/black wrap
//! - P0-3: `mix-blend-*` sibling after `backdrop-filter` sibling preserving foreground Z-order & pixels
//! - P0-4: Non-integer-dimension raster sprite X/Y origin in `rasterize_skia_layers_fast`
//! - P0-5: Asymmetric-width rounded borders (`border-l-*`, `border-b-*`, `border-t-0`) & vertical dashed
//! - P0-6: Extended `IssText` & nested `divide-x` surviving `FlexContentMinMain` throwaway probe reuse
//! - P0-7: Balanced `PaintOp::PopLayer` when `backdrop-filter` combines with `opacity < 1`
//! - P0-8: Static `sr-only` `IssText` overridden to `not-sr-only` via ancestor `*:not-sr-only`

#![cfg(any(feature = "tiny-skia", feature = "wgpu"))]

use iced::advanced::layout::Limits;
use iced::advanced::widget::tree::Tree;
use iced::widget::Space;
use iced::{Color, Element, Font, Pixels, Size, Theme};

use iss::*;

fn render_rgba<R>(
    renderer: &mut R,
    mut elem: Element<'_, (), Theme, R>,
    w: u32,
    h: u32,
    bg: Color,
) -> Vec<u8>
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let mut tree = Tree::new(elem.as_widget());
    let limits = Limits::new(Size::ZERO, Size::new(w as f32, h as f32));
    let node = elem.as_widget_mut().layout(&mut tree, renderer, &limits);
    let layout = iced::advanced::Layout::new(&node);
    let viewport = iced::Rectangle::new(iced::Point::ORIGIN, Size::new(w as f32, h as f32));
    renderer.reset(viewport);
    elem.as_widget().draw(
        &tree,
        renderer,
        &Theme::Light,
        &iced::advanced::renderer::Style {
            text_color: Color::BLACK,
        },
        layout,
        iced::mouse::Cursor::Unavailable,
        &viewport,
    );
    renderer.screenshot(Size::new(w, h), 1.0, bg)
}

#[inline]
fn px_at(rgba: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) as usize) * 4;
    [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
}

fn check_p0_1_1px_and_grazing_3d_transform<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let scene: Element<'_, (), Theme, R> = row_tw(
        vec![
            box_tw(
                Space::new(),
                tw!("w-[1px] h-[40px] bg-red-500 [transform:perspective(80px)_rotateY(35deg)]"),
            ),
            box_tw(
                Space::new(),
                tw!("w-[40px] h-[1px] bg-emerald-500 [transform:perspective(80px)_rotateX(35deg)]"),
            ),
            box_tw(
                Space::new(),
                tw!("w-[60px] h-[40px] bg-sky-500 [transform:perspective(40px)_rotateY(89.5deg)]"),
            ),
        ],
        tw!("w-[180px] h-[80px] p-4 gap-4 items-center bg-white"),
    );
    let rgba = render_rgba(renderer, scene, 180, 80, Color::WHITE);
    assert_eq!(rgba.len(), 180 * 80 * 4, "{label}: P0-1 buffer length");
}

fn check_p0_2_high_saturate_backdrop_blur<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // Base is muted warm rose (#c08080); backdrop-saturate-[20000%] boosts red to ~255 without
    // overflowing signed i32 to black.
    let scene: Element<'_, (), Theme, R> = backdrop_host(stack_tw(
        vec![
            box_tw(Space::new(), tw!("w-[100px] h-[80px] bg-[#c08080]")),
            box_tw(
                Space::new(),
                tw!("absolute inset-2 backdrop-blur-md backdrop-saturate-[20000%]"),
            ),
        ],
        tw!("relative w-[100px] h-[80px]"),
    ));
    let rgba = render_rgba(renderer, scene, 100, 80, Color::WHITE);
    let center = px_at(&rgba, 100, 50, 40);
    assert!(
        center[0] >= 240 && center[1] <= 30 && center[2] <= 30,
        "{label}: P0-2 high backdrop-saturate must clamp to bright red instead of wrapping, got {center:?}"
    );
}

fn check_p0_3_mix_blend_after_backdrop_z_order<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // White base -> glass sibling with solid pure-red (#ff0000) foreground -> later sibling with
    // `mix-blend-difference bg-white` overlapping the red foreground.
    // Correct CSS order: difference(white, red) = cyan (0, 255, 255).
    // Buggy order (deferred_fg_batches replayed AFTER mix-blend): pure red (255, 0, 0)!
    let scene: Element<'_, (), Theme, R> = backdrop_host(stack_tw(
        vec![
            box_tw(Space::new(), tw!("w-[120px] h-[80px] bg-white")),
            box_tw(
                box_tw(Space::new(), tw!("w-full h-full bg-[#ff0000]")),
                tw!("absolute left-4 top-4 w-[60px] h-[48px] backdrop-blur-sm"),
            ),
            box_tw(
                Space::new(),
                tw!("absolute left-4 top-4 w-[60px] h-[48px] bg-white mix-blend-difference"),
            ),
        ],
        tw!("relative w-[120px] h-[80px]"),
    ));
    let rgba = render_rgba(renderer, scene, 120, 80, Color::WHITE);
    let mid = px_at(&rgba, 120, 44, 40);
    assert!(
        mid[0] <= 25 && mid[1] >= 230 && mid[2] >= 230,
        "{label}: P0-3 mix-blend-difference must blend against and paint above prior backdrop foreground (expected cyan, got {mid:?})"
    );
}

fn check_p0_4_fractional_sprite_origin_in_backdrop<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // Place a 10x10 pure-red RGBA image styled to fractional width `w-[10.4px] h-[10.4px]` at
    // `left-[300px] top-[20px]`, followed by a non-overlapping backdrop-blur sibling that triggers
    // `flush_active_backdrop` -> `rasterize_skia_layers_fast`.
    let red_pixels = [255u8, 0, 0, 255].repeat(10 * 10);
    let handle = iced::widget::image::Handle::from_rgba(10, 10, red_pixels);
    let scene: Element<'_, (), Theme, R> = backdrop_host(stack_tw(
        vec![
            box_tw(Space::new(), tw!("w-[360px] h-[60px] bg-white")),
            box_tw(
                image_tw(handle, tw!("w-[10.4px] h-[10.4px]")),
                tw!("absolute left-[300px] top-[20px]"),
            ),
            box_tw(
                Space::new(),
                tw!("absolute left-[295px] top-[15px] w-[24px] h-[24px] backdrop-brightness-100"),
            ),
        ],
        tw!("relative w-[360px] h-[60px]"),
    ));
    let rgba = render_rgba(renderer, scene, 360, 60, Color::WHITE);
    let at_target = px_at(&rgba, 360, 305, 25);
    let shifted_left = px_at(&rgba, 360, 289, 25);
    assert!(
        at_target[0] >= 220 && at_target[1] <= 40,
        "{label}: P0-4 fractional-size sprite must stay at x=300..310, got {at_target:?}"
    );
    assert!(
        shifted_left[1] >= 240 && shifted_left[2] >= 240,
        "{label}: P0-4 sprite must not shift left to x=289, got {shifted_left:?}"
    );
}

fn check_p0_5_asymmetric_rounded_and_dashed_borders<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let scene: Element<'_, (), Theme, R> = row_tw(
        vec![
            // Asymmetric left-only border with rounded corners (top width = 0).
            box_tw(
                Space::new(),
                tw!("w-[60px] h-[60px] rounded-lg border-l-8 border-[#ef4444] bg-white"),
            ),
            // Asymmetric bottom-only border with rounded top corners (top width = 0).
            box_tw(
                Space::new(),
                tw!("w-[60px] h-[60px] rounded-t-xl border-b-8 border-[#10b981] bg-white"),
            ),
            // Uniform sharp dashed border: vertical left edge at x=162 must alternate dashes & gaps along Y.
            box_tw(
                Space::new(),
                tw!("w-[60px] h-[60px] border-4 border-dashed border-[#2563eb] bg-white"),
            ),
        ],
        tw!("w-[240px] h-[80px] p-2 gap-4 bg-white"),
    );
    let rgba = render_rgba(renderer, scene, 240, 80, Color::WHITE);

    // Card 1 starts at (8, 8): left 8px border at (11, 38) must be red.
    let left_b = px_at(&rgba, 240, 11, 38);
    assert!(
        left_b[0] >= 200 && left_b[1] <= 100,
        "{label}: P0-5 border-l-8 rounded-lg vanished at (11, 38): {left_b:?}"
    );

    // Card 2 starts at (84, 8): bottom 8px border at (114, 64) must be emerald.
    let bot_b = px_at(&rgba, 240, 114, 64);
    assert!(
        bot_b[1] >= 150 && bot_b[0] <= 60,
        "{label}: P0-5 border-b-8 rounded-t-xl vanished at (114, 64): {bot_b:?}"
    );

    // Card 3 starts at (160, 8): vertical left dashed edge x=162 across y=12..64 must have both blue dash and white gap pixels!
    let mut saw_blue = false;
    let mut saw_gap = false;
    for y in 12..64 {
        let p = px_at(&rgba, 240, 162, y);
        if p[2] >= 200 && p[0] <= 80 {
            saw_blue = true;
        }
        if p[0] >= 240 && p[1] >= 240 && p[2] >= 240 {
            saw_gap = true;
        }
    }
    assert!(
        saw_blue && saw_gap,
        "{label}: P0-5 sharp dashed vertical edge must alternate dashes and gaps along Y (saw_blue={saw_blue}, saw_gap={saw_gap})"
    );
}

fn check_p0_6_extended_text_survives_flex_throwaway_probe_reuse<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // Row overflows (`base_main` total > 180px), triggering `FlexContentMinMain` probe on all items!
    // Item 0 has `shrink-0` or `min-w` == `base_main` (via content min == base_main on single word),
    // so `final_main[0] == base_main[0]` and `can_reuse_probe` reuses `probe_nodes[0]`, while Item 1 shrinks.
    // Extended `IssText` (`underline tracking-wider` forces extended `layout_lines` path) MUST NOT
    // have its `state.lines` wiped by the `FlexContentMinMain` throwaway probe!
    let scene: Element<'_, (), Theme, R> = row_tw(
        vec![
            box_tw(
                text_tw(
                    "HELLO",
                    tw!("text-[20px] leading-6 font-bold tracking-wider underline text-[#dc2626]"),
                ),
                tw!("bg-white"),
            ),
            box_tw(
                text_tw(
                    "Long shrinking sibling text that forces flex overflow",
                    tw!("text-[14px] leading-5 text-zinc-700"),
                ),
                tw!("w-[240px] bg-white"),
            ),
        ],
        tw!("w-[180px] h-[60px] items-start bg-white"),
    );
    let rgba = render_rgba(renderer, scene, 180, 60, Color::WHITE);
    let mut red_ink_pixels = 0usize;
    for y in 0..32 {
        for x in 0..85 {
            let p = px_at(&rgba, 180, x, y);
            if p[0] >= 180 && p[1] <= 100 && p[2] <= 100 {
                red_ink_pixels += 1;
            }
        }
    }
    assert!(
        red_ink_pixels >= 20,
        "{label}: P0-6 extended IssText inside probed flex item vanished (red_ink_pixels={red_ink_pixels})"
    );
}

fn check_p0_7_backdrop_plus_opacity_balanced_layer_stack<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // Outer `w-[60px] h-[60px] overflow-hidden` clips an overflowing blue child AFTER a
    // `backdrop-blur-md opacity-50` child (`BackdropDrawMode::DrawnExternally`).
    // If `DrawnExternally` emitted an unmatched `PopLayer`, it could pop an enclosing layer or panic.
    let scene: Element<'_, (), Theme, R> = backdrop_host(box_tw(
        stack_tw(
            vec![
                box_tw(
                    Space::new(),
                    tw!("w-[40px] h-[40px] backdrop-blur-md opacity-50 bg-red-500"),
                ),
                box_tw(
                    Space::new(),
                    tw!("absolute left-[40px] top-0 w-[60px] h-[40px] bg-[#2563eb]"),
                ),
            ],
            tw!("relative w-[60px] h-[60px] overflow-hidden bg-white"),
        ),
        tw!("w-[120px] h-[80px] bg-white"),
    ));
    let rgba = render_rgba(renderer, scene, 120, 80, Color::WHITE);
    // Inside clip (50, 20) -> blue; outside clip (80, 20) -> white!
    let inside = px_at(&rgba, 120, 50, 20);
    let outside = px_at(&rgba, 120, 80, 20);
    assert!(
        inside[2] >= 200 && inside[0] <= 80,
        "{label}: P0-7 inside clip at (50,20) should be blue, got {inside:?}"
    );
    assert!(
        outside[0] >= 245 && outside[1] >= 245 && outside[2] >= 245,
        "{label}: P0-7 unmatched PopLayer leaked clip outside bounds at (80,20): {outside:?}"
    );
}

fn check_p0_8_static_sr_only_overridden_by_not_sr_only<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let scene: Element<'_, (), Theme, R> = col_tw(
        vec![
            box_tw(
                text_tw("KEEP", tw!("sr-only text-[14px]")),
                tw!("*:not-sr-only bg-white"),
            ),
            box_tw(
                text_tw("VISIBLE", tw!("sr-only text-[20px] font-bold text-[#dc2626]")),
                tw!("*:not-sr-only! bg-white"),
            ),
            row_tw(
                vec![
                    text_tw(
                        "FLOW",
                        tw!("sr-only text-[20px] font-bold text-[#2563eb]"),
                    )
                    .into(),
                ],
                tw!("**:not-sr-only! bg-white"),
            ),
        ],
        tw!("w-[140px] h-[96px] bg-white"),
    );
    let rgba = render_rgba(renderer, scene, 140, 96, Color::WHITE);
    let has_red = rgba
        .chunks_exact(4)
        .any(|p| p[0] >= 180 && p[1] <= 90 && p[2] <= 90);
    let has_blue = rgba
        .chunks_exact(4)
        .any(|p| p[2] >= 180 && p[0] <= 90 && p[1] <= 120);
    assert!(
        has_red && has_blue,
        "{label}: P0-8 static sr-only overridden by *:!not-sr-only / **:!not-sr-only must render visibly (has_red={has_red}, has_blue={has_blue})"
    );
}

fn render_rgba_with_tree<R>(
    renderer: &mut R,
    tree: &mut Tree,
    mut elem: Element<'_, (), Theme, R>,
    w: u32,
    h: u32,
    bg: Color,
) -> Vec<u8>
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    tree.diff(elem.as_widget());
    let limits = Limits::new(Size::ZERO, Size::new(w as f32, h as f32));
    let node = elem.as_widget_mut().layout(tree, renderer, &limits);
    let layout = iced::advanced::Layout::new(&node);
    let viewport = iced::Rectangle::new(iced::Point::ORIGIN, Size::new(w as f32, h as f32));
    renderer.reset(viewport);
    elem.as_widget().draw(
        tree,
        renderer,
        &Theme::Light,
        &iced::advanced::renderer::Style {
            text_color: Color::BLACK,
        },
        layout,
        iced::mouse::Cursor::Unavailable,
        &viewport,
    );
    renderer.screenshot(Size::new(w, h), 1.0, bg)
}

fn check_p1_2_3_scheme_and_layer_cache_invalidation<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // Reusing the SAME widget `Tree` across frames:
    // Frame 1 uses `scheme-light` on the outer box while the inner `opacity-90` subtree uses
    // `bg-[light-dark(#ef4444,#2563eb)]` (unchanged class string on the child!).
    // Frame 2 switches the outer box to `scheme-dark`. Both `IssBoxConfig::visual_hash` and
    // the GPU/skia subtree cache keys must include inherited + own color-scheme and layer fields.
    let build_scene = |dark: bool| -> Element<'static, (), Theme, R> {
        let outer_cls = if dark {
            tw!("w-[100px] h-[60px] p-2 scheme-dark bg-white")
        } else {
            tw!("w-[100px] h-[60px] p-2 scheme-light bg-white")
        };
        box_tw(
            box_tw(
                text_tw(
                    "AB",
                    tw!("text-[16px] font-bold text-[light-dark(#ffffff,#fef08a)]"),
                ),
                tw!("w-[84px] h-[44px] opacity-90 bg-[light-dark(#ef4444,#2563eb)] border-2 border-[light-dark(#dc2626,#1d4ed8)]"),
            ),
            outer_cls,
        )
    };

    let first_elem = build_scene(false);
    let mut tree = Tree::new(first_elem.as_widget());
    let f1 = render_rgba_with_tree(renderer, &mut tree, first_elem, 100, 60, Color::WHITE);
    let p1 = px_at(&f1, 100, 70, 30);
    assert!(
        p1[0] >= 200 && p1[2] <= 110,
        "{label}: P1-3 frame 1 (scheme-light) must paint red light-dark() fill, got {p1:?}"
    );

    let second_elem = build_scene(true);
    let f2 = render_rgba_with_tree(renderer, &mut tree, second_elem, 100, 60, Color::WHITE);
    let p2 = px_at(&f2, 100, 70, 30);
    assert!(
        p2[2] >= 200 && p2[0] <= 110,
        "{label}: P1-3 frame 2 (scheme-dark) served stale cached subtree instead of blue light-dark() fill, got {p2:?}"
    );
}

fn check_p1_4_iss_box_text_env_guard_in_draw<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // Parent `IssBox` sets `text-[30px] leading-[40px]` and forces `IssBox` via `opacity-95` or
    // `box_tw`; child uses `[width:2em] [height:1lh] bg-[#10b981]`. Across repeated frames reusing
    // the same `Tree`, `draw()` must push `TextEnvGuard` and `TextEnvLineHeightGuard` so child
    // `resolve_cache` stays keyed to `(30px, 40px)` (60x40 box) with zero 16px thrashing.
    let build = || -> Element<'static, (), Theme, R> {
        box_tw(
            box_tw(Space::new(), tw!("w-[2em] h-[1lh] bg-[#10b981]")),
            tw!("w-[100px] h-[60px] text-[30px] leading-[40px] bg-white"),
        )
    };
    let e1 = build();
    let mut tree = Tree::new(e1.as_widget());
    let _ = render_rgba_with_tree(renderer, &mut tree, e1, 100, 60, Color::WHITE);
    let f2 = render_rgba_with_tree(renderer, &mut tree, build(), 100, 60, Color::WHITE);
    // At (50, 35) we are inside 60x40 (2em x 1lh at 30px/40px) but outside 32x24 (2em at 16px).
    let p = px_at(&f2, 100, 50, 35);
    assert!(
        p[1] >= 150 && p[0] <= 60,
        "{label}: P1-4 child [width:2em] [height:1lh] lost inherited 30px/40px TextEnv across frames, got {p:?}"
    );
}

fn check_p1_5_object_fit_premultiplied_bilinear_and_cache<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // 4x4 sprite: left half opaque white (255,255,255,255), right half transparent black (0,0,0,0).
    // Straight-alpha bilinear interpolation produces a ~191 gray halo at x=18..22 over white bg;
    // premultiplied bilinear interpolation composites pure white everywhere!
    let mut pixels = Vec::with_capacity(4 * 4 * 4);
    for _y in 0..4 {
        for x in 0..4 {
            if x < 2 {
                pixels.extend_from_slice(&[255, 255, 255, 255]);
            } else {
                pixels.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    let handle = iced::widget::image::Handle::from_rgba(4, 4, pixels);
    let build = |h: iced::widget::image::Handle| -> Element<'static, (), Theme, R> {
        box_tw(
            image_tw(h, tw!("w-[40px] h-[40px] object-cover rounded-lg")),
            tw!("w-[60px] h-[60px] p-2 bg-white"),
        )
    };
    let e1 = build(handle.clone());
    let mut tree = Tree::new(e1.as_widget());
    let f1 = render_rgba_with_tree(renderer, &mut tree, e1, 60, 60, Color::WHITE);
    let f2 = render_rgba_with_tree(renderer, &mut tree, build(handle), 60, 60, Color::WHITE);
    assert_eq!(f1, f2, "{label}: P1-5 cached object-fit frame must match cold frame");
    for x in 10..46 {
        let p = px_at(&f2, 60, x, 28);
        assert!(
            p[0] >= 248 && p[1] >= 248 && p[2] >= 248,
            "{label}: P1-5 dark straight-alpha fringe detected at x={x}: {p:?}"
        );
    }
}

fn check_p1_6_hyphenation_skip_ink_and_collapsed_table_caches<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let build = || -> Element<'static, (), Theme, R> {
        col_tw(
            vec![
                text_tw(
                    "internationalization gjpqy",
                    tw!("w-[96px] text-[14px] leading-5 hyphens-auto underline text-[#111827]"),
                )
                .into(),
                table_tw(
                    vec![
                        table_row_tw(
                            vec![
                                table_cell_tw(
                                    text_tw("A", tw!("text-[12px]")),
                                    tw!("p-1 border-2 border-[#dc2626]"),
                                ),
                                table_cell_tw(
                                    text_tw("B", tw!("text-[12px]")),
                                    tw!("p-1 border-2 border-[#2563eb]"),
                                ),
                            ],
                            tw!(""),
                        ),
                    ],
                    tw!("w-[100px] border-collapse bg-white"),
                ),
            ],
            tw!("w-[120px] h-[100px] p-1 gap-1 bg-white"),
        )
    };
    let e1 = build();
    let mut tree = Tree::new(e1.as_widget());
    let f1 = render_rgba_with_tree(renderer, &mut tree, e1, 120, 100, Color::WHITE);
    let f2 = render_rgba_with_tree(renderer, &mut tree, build(), 120, 100, Color::WHITE);
    assert_eq!(f1, f2, "{label}: P1-6 warm frame with cached table/skip-ink must match cold frame");
    let has_red_border = f2
        .chunks_exact(4)
        .any(|p| p[0] >= 190 && p[1] <= 80 && p[2] <= 80);
    assert!(
        has_red_border,
        "{label}: P1-6 collapsed table border segments must render visibly"
    );
}

fn render_rgba_with_overlays<R>(
    renderer: &mut R,
    tree: &mut Tree,
    mut elem: Element<'_, (), Theme, R>,
    w: u32,
    h: u32,
    bg: Color,
) -> Vec<u8>
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    tree.diff(elem.as_widget());
    let win_size = Size::new(w as f32, h as f32);
    let limits = Limits::new(Size::ZERO, win_size);
    let node = elem.as_widget_mut().layout(tree, renderer, &limits);
    let viewport = iced::Rectangle::new(iced::Point::ORIGIN, win_size);
    renderer.reset(viewport);
    let style = iced::advanced::renderer::Style {
        text_color: Color::BLACK,
    };
    {
        let layout = iced::advanced::Layout::new(&node);
        elem.as_widget().draw(
            tree,
            renderer,
            &Theme::Light,
            &style,
            layout,
            iced::mouse::Cursor::Unavailable,
            &viewport,
        );
    }
    {
        let layout = iced::advanced::Layout::new(&node);
        if let Some(mut ov) = elem.as_widget_mut().overlay(
            tree,
            layout,
            renderer,
            &viewport,
            iced::Vector::ZERO,
        ) {
            let ov_node = ov.as_overlay_mut().layout(renderer, win_size);
            let ov_layout = iced::advanced::Layout::new(&ov_node);
            ov.as_overlay().draw(
                renderer,
                &Theme::Light,
                &style,
                ov_layout,
                iced::mouse::Cursor::Unavailable,
            );
        }
    }
    renderer.screenshot(Size::new(w, h), 1.0, bg)
}

fn check_p1_7_backdrop_filter_inside_offscreen_capture_ancestor<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // Outer `opacity-95 rounded-2xl overflow-hidden` forces an enclosing offscreen capture
    // (`offscreen_capture_depth == 1`). Inside it, `backdrop_host` establishes a nested backdrop
    // group (`capture_depth == 1`) with a sharp red/blue vertical split at x=50 and an overlapping
    // `backdrop-blur-md` card spanning x=20..80. Near x=46, blurred glass must blend red AND blue!
    let build = || -> Element<'static, (), Theme, R> {
        box_tw(
            backdrop_host(stack_tw(
                vec![
                    row_tw(
                        vec![
                            box_tw(Space::new(), tw!("w-[50px] h-[60px] bg-[#ff0000]")),
                            box_tw(Space::new(), tw!("w-[50px] h-[60px] bg-[#0000ff]")),
                        ],
                        tw!("w-[100px] h-[60px]"),
                    ),
                    box_tw(
                        Space::new(),
                        tw!("absolute left-[20px] top-[10px] w-[60px] h-[40px] backdrop-blur-md"),
                    ),
                ],
                tw!("relative w-[100px] h-[60px]"),
            )),
            tw!("w-[100px] h-[60px] opacity-95 rounded-2xl overflow-hidden bg-white"),
        )
    };
    let e1 = build();
    let mut tree = Tree::new(e1.as_widget());
    let _ = render_rgba_with_tree(renderer, &mut tree, e1, 100, 60, Color::WHITE);
    let f2 = render_rgba_with_tree(renderer, &mut tree, build(), 100, 60, Color::WHITE);
    let p = px_at(&f2, 100, 46, 30);
    assert!(
        p[0] >= 55 && p[2] >= 55,
        "{label}: P1-7 backdrop-blur inside opacity-95 ancestor failed to blur across split (expected mixed red+blue, got {p:?})"
    );
}

fn check_p1_8_preserve_3d_plane_opacity_parity<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let scene: Element<'_, (), Theme, R> = box_tw(
        box_tw(
            Space::new(),
            tw!("w-[60px] h-[60px] bg-[#ff0000] opacity-40 [transform:rotateY(20deg)]"),
        ),
        tw!("w-[100px] h-[80px] p-2 items-center justify-center [transform-style:preserve-3d] [perspective:200px] bg-white"),
    );
    let rgba = render_rgba(renderer, scene, 100, 80, Color::WHITE);
    let p = px_at(&rgba, 100, 38, 38);
    assert!(
        p[0] >= 240 && p[1] >= 115 && p[1] <= 215 && p[2] >= 115 && p[2] <= 215,
        "{label}: P1-8 preserve-3d plane opacity-40 over white must blend to pink (not opaque red), got {p:?}"
    );
}

struct FixedPosOverlayHost<'a, R> {
    base: Element<'a, (), Theme, R>,
    popup: Element<'a, (), Theme, R>,
    popup_rect: iced::Rectangle,
}

struct FixedPosOverlay<'a, 'b, R> {
    popup: &'b mut Element<'a, (), Theme, R>,
    tree: &'b mut Tree,
    rect: iced::Rectangle,
}

impl<'a, R> iced::advanced::overlay::Overlay<(), Theme, R> for FixedPosOverlay<'a, '_, R>
where
    R: iced::advanced::Renderer + 'static,
{
    fn layout(&mut self, renderer: &R, _bounds: Size) -> iced::advanced::layout::Node {
        let limits = Limits::new(self.rect.size(), self.rect.size());
        self.popup
            .as_widget_mut()
            .layout(self.tree, renderer, &limits)
            .move_to(self.rect.position())
    }

    fn draw(
        &self,
        renderer: &mut R,
        theme: &Theme,
        style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::mouse::Cursor,
    ) {
        let vp = self.rect;
        self.popup
            .as_widget()
            .draw(self.tree, renderer, theme, style, layout, cursor, &vp);
    }
}

impl<'a, R> iced::advanced::Widget<(), Theme, R> for FixedPosOverlayHost<'a, R>
where
    R: iced::advanced::Renderer + 'static,
{
    fn size(&self) -> Size<iced::Length> {
        self.base.as_widget().size()
    }

    fn children(&self) -> Vec<Tree> {
        vec![
            Tree::new(self.base.as_widget()),
            Tree::new(self.popup.as_widget()),
        ]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.base, &self.popup]);
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &R,
        limits: &Limits,
    ) -> iced::advanced::layout::Node {
        self.base
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut R,
        theme: &Theme,
        style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: iced::mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        self.base.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        _layout: iced::advanced::Layout<'b>,
        _renderer: &R,
        _viewport: &iced::Rectangle,
        _translation: iced::Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, (), Theme, R>> {
        let [_, popup_tree] = tree.children.as_mut_slice() else {
            return None;
        };
        Some(iced::advanced::overlay::Element::new(Box::new(
            FixedPosOverlay {
                popup: &mut self.popup,
                tree: popup_tree,
                rect: self.popup_rect,
            },
        )))
    }
}

fn check_p1_9_overlay_backdrop_3_sigma_blur_padding<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // Base scene is 130x130 vivid pure red (#ff0000) with a 50x50 pure white square at (40, 40).
    // Overlay modal sits strictly over (40, 40, 50, 50) with `backdrop-blur-lg` (sigma=16px).
    // Without 3*sigma padding outside (40, 40, 50, 50), edge clamping blurs white with white so
    // all 4 edges stay pure white (g=255, b=255). With 3*sigma padding, red bleeds inward on all
    // 4 edges (left, right, top, bottom)!
    let build = || -> Element<'static, (), Theme, R> {
        let base = col_tw(
            vec![box_tw(Space::new(), tw!("w-[50px] h-[50px] bg-white"))],
            tw!("w-[130px] h-[130px] items-center justify-center bg-[#ff0000]"),
        );
        let popup = box_tw(Space::new(), tw!("w-[50px] h-[50px] backdrop-blur-lg"));
        let host = Element::new(FixedPosOverlayHost {
            base,
            popup,
            popup_rect: iced::Rectangle::new(iced::Point::new(40.0, 40.0), Size::new(50.0, 50.0)),
        });
        backdrop_host(host)
    };

    let e1 = build();
    let mut tree = Tree::new(e1.as_widget());
    let _ = render_rgba_with_overlays(renderer, &mut tree, e1, 130, 130, Color::WHITE);
    let f2 = render_rgba_with_overlays(renderer, &mut tree, build(), 130, 130, Color::WHITE);

    for (edge_name, x, y) in [
        ("left", 43, 65),
        ("right", 87, 65),
        ("top", 65, 43),
        ("bottom", 65, 87),
    ] {
        let p = px_at(&f2, 130, x, y);
        assert!(
            p[0] >= 245 && p[1] <= 230 && p[2] <= 230,
            "{label}: P1-9 overlay backdrop-blur-lg missed 3*sigma red halo on {edge_name} edge at ({x},{y}): {p:?}"
        );
    }
}

fn check_p1_10_translated_text_backdrop_tight_bounds<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // Translated black text positioned at (60, 20) inside a white backdrop group, covered by a
    // `backdrop-invert` card at (55, 15, 70, 40). Inverted backdrop must turn white -> black and
    // black glyph ink -> bright white pixels!
    let scene: Element<'_, (), Theme, R> = backdrop_host(stack_tw(
        vec![
            box_tw(Space::new(), tw!("w-[140px] h-[70px] bg-white")),
            box_tw(
                text_tw("HI", tw!("text-[24px] font-bold text-black")),
                tw!("absolute left-[60px] top-[18px]"),
            ),
            box_tw(
                Space::new(),
                tw!("absolute left-[55px] top-[15px] w-[70px] h-[40px] backdrop-invert"),
            ),
        ],
        tw!("relative w-[140px] h-[70px]"),
    ));
    let rgba = render_rgba(renderer, scene, 140, 70, Color::WHITE);
    let mut inverted_glyph_px = 0usize;
    for y in 18..50 {
        for x in 58..120 {
            let p = px_at(&rgba, 140, x, y);
            if p[0] >= 180 && p[1] >= 180 && p[2] >= 180 {
                inverted_glyph_px += 1;
            }
        }
    }
    assert!(
        inverted_glyph_px >= 12,
        "{label}: P1-10 backdrop-invert over translated text missed glyph ink (inverted_glyph_px={inverted_glyph_px})"
    );
}

fn check_p1_11_multilayer_mask_geometry_and_position_cache_key<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // Two non-overlapping 30x30 opaque mask spotlights at (0, 0) and (60, 30) on a 100x60 red box.
    let multi: Element<'_, (), Theme, R> = box_tw(
        box_tw(
            Space::new(),
            tw!("w-[100px] h-[60px] bg-[#ff0000] [mask-image:linear-gradient(#000,#000),linear-gradient(#000,#000)] [mask-size:30px_30px,30px_30px] [mask-repeat:no-repeat,no-repeat] [mask-position:0px_0px,60px_30px]"),
        ),
        tw!("w-[100px] h-[60px] bg-white"),
    );
    let rgba = render_rgba(renderer, multi, 100, 60, Color::WHITE);
    let spot1 = px_at(&rgba, 100, 15, 15);
    let spot2 = px_at(&rgba, 100, 75, 45);
    let masked_gap = px_at(&rgba, 100, 45, 15);
    assert!(
        spot1[0] >= 230 && spot1[1] <= 30,
        "{label}: P1-11 layer 0 spotlight at (15,15) missing: {spot1:?}"
    );
    assert!(
        spot2[0] >= 230 && spot2[1] <= 30,
        "{label}: P1-11 layer 1 spotlight at (75,45) dropped by layer 0 geometry: {spot2:?}"
    );
    assert!(
        masked_gap[0] >= 245 && masked_gap[1] >= 245 && masked_gap[2] >= 245,
        "{label}: P1-11 gap between spotlights at (45,15) should be masked out: {masked_gap:?}"
    );

    // Verify `50px` vs `50%` mask-position do not collide in GPU mask cache on a 200px-wide box
    // (with 40px mask width: `50px` places mask at x=50..90; `50%` places mask at x=80..120).
    let build_pos = |pct: bool| -> Element<'static, (), Theme, R> {
        let cls = if pct {
            tw!("w-[200px] h-[40px] bg-[#ff0000] [mask-image:linear-gradient(#000,#000)] [mask-size:40px_40px] [mask-repeat:no-repeat] [mask-position:50%_0px]")
        } else {
            tw!("w-[200px] h-[40px] bg-[#ff0000] [mask-image:linear-gradient(#000,#000)] [mask-size:40px_40px] [mask-repeat:no-repeat] [mask-position:50px_0px]")
        };
        box_tw(box_tw(Space::new(), cls), tw!("w-[200px] h-[40px] bg-white"))
    };
    let e_px = build_pos(false);
    let mut tree = Tree::new(e_px.as_widget());
    let f_px = render_rgba_with_tree(renderer, &mut tree, e_px, 200, 40, Color::WHITE);
    let f_pct = render_rgba_with_tree(renderer, &mut tree, build_pos(true), 200, 40, Color::WHITE);
    assert!(
        px_at(&f_px, 200, 60, 20)[1] <= 30 && px_at(&f_px, 200, 110, 20)[1] >= 240,
        "{label}: P1-11 50px mask-position expected red at x=60 and white at x=110"
    );
    assert!(
        px_at(&f_pct, 200, 60, 20)[1] >= 240 && px_at(&f_pct, 200, 110, 20)[1] <= 30,
        "{label}: P1-11 50% mask-position collided with 50px mask cache key!"
    );
}

fn check_p1_12_bg_blend_plus_bg_space_no_double_blend<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // 20x20 50%-alpha gray SVG data-URI tiled across a 76x20 box with `bg-repeat-space bg-blend-multiply`
    // over `bg-[#80c0ff]`: fits floor(76/20)=3 tiles at x=0..20, x=28..48, x=56..76 with 8px gaps.
    // Tile 1 (x=10), Tile 2 (x=38), and Tile 3 (x=66) must have identical blended RGB (zero
    // double-blend on tiles 2..3), while gap at x=24 must show unblended `#80c0ff`!
    let scene: Element<'_, (), Theme, R> = box_tw(
        Space::new(),
        tw!("w-[76px] h-[20px] bg-[#80c0ff] bg-[url('data:image/svg+xml;utf8,<svg%20xmlns=\"http://www.w3.org/2000/svg\"%20width=\"20\"%20height=\"20\"><rect%20width=\"20\"%20height=\"20\"%20fill=\"%23808080\"%20fill-opacity=\"0.5\"/></svg>')] bg-[length:20px_20px] bg-repeat-space bg-blend-multiply"),
    );
    let rgba = render_rgba(renderer, scene, 76, 20, Color::WHITE);
    let tile1 = px_at(&rgba, 76, 10, 10);
    let gap12 = px_at(&rgba, 76, 24, 10);
    let tile2 = px_at(&rgba, 76, 38, 10);
    let tile3 = px_at(&rgba, 76, 66, 10);
    for ch in 0..3 {
        assert!(
            tile1[ch].abs_diff(tile2[ch]) <= 3 && tile1[ch].abs_diff(tile3[ch]) <= 3,
            "{label}: P1-12 bg-space + bg-blend-multiply double-blended tiles 2..3 (tile1={tile1:?}, tile2={tile2:?}, tile3={tile3:?})"
        );
    }
    assert!(
        gap12[2] > tile1[2].saturating_add(25),
        "{label}: P1-12 inter-tile gap at x=27 must show unblended #80c0ff base (gap={gap12:?}, tile1={tile1:?})"
    );
}

#[cfg(feature = "tiny-skia")]
mod skia_q1 {
    use super::*;

    fn make_renderer() -> iced_tiny_skia::Renderer {
        iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0))
    }

    #[test]
    fn pass_q1_all_p0_regressions_tiny_skia() {
        let mut r = make_renderer();
        check_p0_1_1px_and_grazing_3d_transform(&mut r, "tiny-skia");
        check_p0_2_high_saturate_backdrop_blur(&mut r, "tiny-skia");
        check_p0_3_mix_blend_after_backdrop_z_order(&mut r, "tiny-skia");
        check_p0_4_fractional_sprite_origin_in_backdrop(&mut r, "tiny-skia");
        check_p0_5_asymmetric_rounded_and_dashed_borders(&mut r, "tiny-skia");
        check_p0_6_extended_text_survives_flex_throwaway_probe_reuse(&mut r, "tiny-skia");
        check_p0_7_backdrop_plus_opacity_balanced_layer_stack(&mut r, "tiny-skia");
        check_p0_8_static_sr_only_overridden_by_not_sr_only(&mut r, "tiny-skia");
    }

    #[test]
    fn pass_q1_p1_hot_path_regressions_tiny_skia() {
        let mut r = make_renderer();
        check_p1_2_3_scheme_and_layer_cache_invalidation(&mut r, "tiny-skia");
        check_p1_4_iss_box_text_env_guard_in_draw(&mut r, "tiny-skia");
        check_p1_5_object_fit_premultiplied_bilinear_and_cache(&mut r, "tiny-skia");
        check_p1_6_hyphenation_skip_ink_and_collapsed_table_caches(&mut r, "tiny-skia");
    }

    #[test]
    fn pass_q1_p1_dual_backend_parity_regressions_tiny_skia() {
        let mut r = make_renderer();
        check_p1_7_backdrop_filter_inside_offscreen_capture_ancestor(&mut r, "tiny-skia");
        check_p1_8_preserve_3d_plane_opacity_parity(&mut r, "tiny-skia");
        check_p1_9_overlay_backdrop_3_sigma_blur_padding(&mut r, "tiny-skia");
        check_p1_10_translated_text_backdrop_tight_bounds(&mut r, "tiny-skia");
        check_p1_11_multilayer_mask_geometry_and_position_cache_key(&mut r, "tiny-skia");
        check_p1_12_bg_blend_plus_bg_space_no_double_blend(&mut r, "tiny-skia");
    }
}

#[cfg(feature = "wgpu")]
mod wgpu_q1 {
    use super::*;

    fn make_wgpu_renderer() -> Option<iced_wgpu::Renderer> {
        let renderer = iced::futures::executor::block_on(
            <iced_wgpu::Renderer as iced::advanced::renderer::Headless>::new(
                Font::DEFAULT,
                Pixels(16.0),
                Some("wgpu"),
            ),
        );
        if renderer.is_none() && std::env::var_os("ISS_REQUIRE_GPU").is_some() {
            panic!("ISS_REQUIRE_GPU is set, but headless iced_wgpu::Renderer::new returned None");
        }
        renderer
    }

    #[test]
    fn pass_q1_all_p0_regressions_wgpu() {
        let Some(mut r) = make_wgpu_renderer() else {
            return;
        };
        check_p0_1_1px_and_grazing_3d_transform(&mut r, "wgpu");
        check_p0_2_high_saturate_backdrop_blur(&mut r, "wgpu");
        check_p0_3_mix_blend_after_backdrop_z_order(&mut r, "wgpu");
        check_p0_4_fractional_sprite_origin_in_backdrop(&mut r, "wgpu");
        check_p0_5_asymmetric_rounded_and_dashed_borders(&mut r, "wgpu");
        check_p0_6_extended_text_survives_flex_throwaway_probe_reuse(&mut r, "wgpu");
        check_p0_7_backdrop_plus_opacity_balanced_layer_stack(&mut r, "wgpu");
        check_p0_8_static_sr_only_overridden_by_not_sr_only(&mut r, "wgpu");
    }

    #[test]
    fn pass_q1_p1_dual_backend_parity_regressions_wgpu() {
        let Some(mut r) = make_wgpu_renderer() else {
            return;
        };
        check_p1_7_backdrop_filter_inside_offscreen_capture_ancestor(&mut r, "wgpu");
        check_p1_8_preserve_3d_plane_opacity_parity(&mut r, "wgpu");
        check_p1_9_overlay_backdrop_3_sigma_blur_padding(&mut r, "wgpu");
        check_p1_10_translated_text_backdrop_tight_bounds(&mut r, "wgpu");
        check_p1_11_multilayer_mask_geometry_and_position_cache_key(&mut r, "wgpu");
        check_p1_12_bg_blend_plus_bg_space_no_double_blend(&mut r, "wgpu");
    }

    #[test]
    fn pass_q1_p1_hot_path_regressions_wgpu() {
        let Some(mut r) = make_wgpu_renderer() else {
            return;
        };
        check_p1_2_3_scheme_and_layer_cache_invalidation(&mut r, "wgpu");
        check_p1_4_iss_box_text_env_guard_in_draw(&mut r, "wgpu");
        check_p1_5_object_fit_premultiplied_bilinear_and_cache(&mut r, "wgpu");
        check_p1_6_hyphenation_skip_ink_and_collapsed_table_caches(&mut r, "wgpu");

        // P1-1: Verify multi-card `OrderedFilterChain` batches all 4 glass cards into ONE shared
        // CommandEncoder submit on cold frame, and hits `ordered_blur_cache` with ZERO submits on
        // warm frame, with bit-identical RGBA output!
        let build_glass_deck = || -> Element<'static, (), Theme, iced_wgpu::Renderer> {
            backdrop_host(stack_tw(
                vec![
                    row_tw(
                        vec![
                            box_tw(Space::new(), tw!("w-[120px] h-[80px] bg-[#ef4444]")),
                            box_tw(Space::new(), tw!("w-[120px] h-[80px] bg-[#3b82f6]")),
                        ],
                        tw!("w-[240px] h-[80px]"),
                    ),
                    row_tw(
                        vec![
                            box_tw(
                                Space::new(),
                                tw!("w-[48px] h-[48px] rounded-lg backdrop-blur-md backdrop-saturate-150 bg-white/15"),
                            ),
                            box_tw(
                                Space::new(),
                                tw!("w-[48px] h-[48px] rounded-lg backdrop-blur-lg backdrop-contrast-125 bg-white/15"),
                            ),
                            box_tw(
                                Space::new(),
                                tw!("w-[48px] h-[48px] rounded-lg backdrop-blur-md backdrop-brightness-110 bg-white/15"),
                            ),
                            box_tw(
                                Space::new(),
                                tw!("w-[48px] h-[48px] rounded-lg backdrop-blur-sm backdrop-saturate-125 bg-white/15"),
                            ),
                        ],
                        tw!("absolute inset-3 gap-2 items-center"),
                    ),
                ],
                tw!("relative w-[240px] h-[80px]"),
            ))
        };

        // Prime live wgpu handshake frame first so cold/warm measurements run on GPU-to-GPU textures.
        let prime = build_glass_deck();
        let mut tree = Tree::new(prime.as_widget());
        let _ = render_rgba_with_tree(&mut r, &mut tree, prime, 240, 80, Color::WHITE);

        // Cold measurement: shift base colors so backdrop snapshot has a fresh identity, forcing
        // all 4 OrderedFilterChain blurs to execute once in a single batched CommandEncoder submit.
        let build_glass_deck_alt = || -> Element<'static, (), Theme, iced_wgpu::Renderer> {
            backdrop_host(stack_tw(
                vec![
                    row_tw(
                        vec![
                            box_tw(Space::new(), tw!("w-[120px] h-[80px] bg-[#10b981]")),
                            box_tw(Space::new(), tw!("w-[120px] h-[80px] bg-[#8b5cf6]")),
                        ],
                        tw!("w-[240px] h-[80px]"),
                    ),
                    row_tw(
                        vec![
                            box_tw(
                                Space::new(),
                                tw!("w-[48px] h-[48px] rounded-lg backdrop-blur-md backdrop-saturate-150 bg-white/15"),
                            ),
                            box_tw(
                                Space::new(),
                                tw!("w-[48px] h-[48px] rounded-lg backdrop-blur-lg backdrop-contrast-125 bg-white/15"),
                            ),
                            box_tw(
                                Space::new(),
                                tw!("w-[48px] h-[48px] rounded-lg backdrop-blur-md backdrop-brightness-110 bg-white/15"),
                            ),
                            box_tw(
                                Space::new(),
                                tw!("w-[48px] h-[48px] rounded-lg backdrop-blur-sm backdrop-saturate-125 bg-white/15"),
                            ),
                        ],
                        tw!("absolute inset-3 gap-2 items-center"),
                    ),
                ],
                tw!("relative w-[240px] h-[80px]"),
            ))
        };

        iss::__testing::gpu::_reset_ordered_filter_stats();
        let cold_rgba = render_rgba_with_tree(
            &mut r,
            &mut tree,
            build_glass_deck_alt(),
            240,
            80,
            Color::WHITE,
        );
        let (cold_submits, _cold_hits) = iss::__testing::gpu::_ordered_filter_stats();
        assert_eq!(
            cold_submits, 1,
            "wgpu: P1-1 4 OrderedFilterChain glass cards must batch into 1 CommandEncoder submit, got {cold_submits}"
        );

        iss::__testing::gpu::_reset_ordered_filter_stats();
        let warm_rgba = render_rgba_with_tree(
            &mut r,
            &mut tree,
            build_glass_deck_alt(),
            240,
            80,
            Color::WHITE,
        );
        let (warm_submits, warm_hits) = iss::__testing::gpu::_ordered_filter_stats();
        assert_eq!(
            warm_submits, 0,
            "wgpu: P1-1 warm frame must execute 0 OrderedFilterChain submits, got {warm_submits}"
        );
        assert!(
            warm_hits >= 4,
            "wgpu: P1-1 warm frame must hit ordered_blur_cache for all 4 cards, got {warm_hits}"
        );
        assert_eq!(
            cold_rgba, warm_rgba,
            "wgpu: P1-1 warm cached frame RGBA must equal cold frame RGBA bit-for-bit"
        );
    }
}
