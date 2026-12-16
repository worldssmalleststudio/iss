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
}
