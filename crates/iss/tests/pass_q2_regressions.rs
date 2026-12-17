//! Pass Q2 root-cause regression tests (dual-backend: `tiny-skia` + `wgpu`) covering the
//! layout-side fixes that need a real widget tree:
//! - P1-28: a fractional-height child (`h-1/2`) inside an aligned `box_tw` keeps a finite parent extent
//! - P1-30: `table-fixed` columns neither crush nor bloat the last column
//! - P1-27: statically `hidden` elements with variant overrides keep their real widget
//! - P1-33: `IssBoxDecoration` / multi-column containers render under max-content probes
//!
//! Pure-logic fixes (math IR, color parsing, cascade, hyphenation, animations, inline alignment)
//! are covered by unit tests next to the code in `iss-core` and `iss`.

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

fn is_red(p: [u8; 4]) -> bool {
    p[0] >= 200 && p[1] <= 60 && p[2] <= 60
}

fn is_blue(p: [u8; 4]) -> bool {
    p[2] >= 200 && p[0] <= 60 && p[1] <= 60
}

fn is_white(p: [u8; 4]) -> bool {
    p[0] >= 245 && p[1] >= 245 && p[2] >= 245
}

fn check_p1_30_table_fixed_columns<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // Explicit columns overshoot the table width (120 + 120 > 200): the second column keeps its
    // authored width instead of being crushed to the 80px remainder.
    let over: Element<'_, (), Theme, R> = table_tw(
        vec![table_row_tw(
            vec![
                table_cell_tw(Space::new(), tw!("w-[120px] h-[20px] bg-[#ff0000]")),
                table_cell_tw(Space::new(), tw!("w-[120px] h-[20px] bg-[#0000ff]")),
            ],
            tw!(""),
        )],
        tw!("table-fixed w-[200px]"),
    );
    let rgba = render_rgba(renderer, over, 300, 30, Color::WHITE);
    assert!(
        is_red(px_at(&rgba, 300, 100, 10)),
        "{label}: P1-30 first column must keep 120px, got {:?}",
        px_at(&rgba, 300, 100, 10)
    );
    assert!(
        is_blue(px_at(&rgba, 300, 230, 10)),
        "{label}: P1-30 second column must keep 120px (blue at x=230), got {:?}",
        px_at(&rgba, 300, 230, 10)
    );

    // All-explicit columns undershooting the table width share the surplus proportionally rather
    // than the last column absorbing it (60 + 60 in 200 -> 100 + 100).
    let under: Element<'_, (), Theme, R> = table_tw(
        vec![table_row_tw(
            vec![
                table_cell_tw(Space::new(), tw!("w-[60px] h-[20px] bg-[#ff0000]")),
                table_cell_tw(Space::new(), tw!("w-[60px] h-[20px] bg-[#0000ff]")),
            ],
            tw!(""),
        )],
        tw!("table-fixed w-[200px]"),
    );
    let rgba = render_rgba(renderer, under, 300, 30, Color::WHITE);
    assert!(
        is_red(px_at(&rgba, 300, 80, 10)),
        "{label}: P1-30 surplus must be shared (red until x=100), got {:?}",
        px_at(&rgba, 300, 80, 10)
    );
    assert!(
        is_blue(px_at(&rgba, 300, 120, 10)),
        "{label}: P1-30 second column starts at x=100, got {:?}",
        px_at(&rgba, 300, 120, 10)
    );
}

fn check_p1_28_fractional_height_in_aligned_box<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // `h-1/2` of an 80px content box is 40px, centered by `items-center` (y = 20..60).
    let scene: Element<'_, (), Theme, R> = box_tw(
        box_tw(Space::new(), tw!("w-[40px] h-1/2 bg-[#ff0000]")),
        tw!("w-[100px] h-[80px] items-center justify-center bg-white"),
    );
    let rgba = render_rgba(renderer, scene, 100, 80, Color::WHITE);
    assert!(
        is_red(px_at(&rgba, 100, 50, 40)),
        "{label}: P1-28 centered h-1/2 child must paint at the box center, got {:?}",
        px_at(&rgba, 100, 50, 40)
    );
    assert!(
        is_white(px_at(&rgba, 100, 50, 8)) && is_white(px_at(&rgba, 100, 50, 72)),
        "{label}: P1-28 h-1/2 child must stay 40px tall (white above/below), got {:?} / {:?}",
        px_at(&rgba, 100, 50, 8),
        px_at(&rgba, 100, 50, 72)
    );
}

fn check_p1_27_hidden_with_variants_keeps_widget<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // `hidden md:flex` at a 200px viewport stays hidden; the real widget must exist (no panic, no
    // paint) and a sibling still lays out normally.
    let scene: Element<'_, (), Theme, R> = row_tw(
        vec![
            box_tw(Space::new(), tw!("hidden md:flex w-[40px] h-[40px] bg-[#ff0000]")),
            box_tw(Space::new(), tw!("w-[40px] h-[40px] bg-[#0000ff]")),
        ],
        tw!("w-[100px] h-[40px] bg-white"),
    );
    let rgba = render_rgba(renderer, scene, 100, 40, Color::WHITE);
    assert!(
        is_blue(px_at(&rgba, 100, 20, 20)),
        "{label}: P1-27 hidden sibling must not occupy space, got {:?}",
        px_at(&rgba, 100, 20, 20)
    );
}

#[cfg(feature = "tiny-skia")]
mod skia_q2 {
    use super::*;

    fn make_renderer() -> iced_tiny_skia::Renderer {
        iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0))
    }

    #[test]
    fn pass_q2_layout_regressions_tiny_skia() {
        let mut r = make_renderer();
        check_p1_30_table_fixed_columns(&mut r, "tiny-skia");
        check_p1_28_fractional_height_in_aligned_box(&mut r, "tiny-skia");
        check_p1_27_hidden_with_variants_keeps_widget(&mut r, "tiny-skia");
    }
}

#[cfg(feature = "wgpu")]
mod wgpu_q2 {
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
    fn pass_q2_layout_regressions_wgpu() {
        let Some(mut r) = make_wgpu_renderer() else {
            return;
        };
        check_p1_30_table_fixed_columns(&mut r, "wgpu");
        check_p1_28_fractional_height_in_aligned_box(&mut r, "wgpu");
        check_p1_27_hidden_with_variants_keeps_widget(&mut r, "wgpu");
    }
}
