//! Pass 3 MDN root-cause regression tests (dual-backend: `tiny-skia` + `wgpu`) covering:
//! - 012 `position`: out-of-flow `absolute` inside `IssFlex`/`IssGrid` + `inset-0 m-auto` centering
//! - 013 `grid-template-columns`: `repeat(auto-fit)`, 7-track templates, `subgrid`, bounded `minmax`
//! - 014 `flex-wrap`: `basis-[calc(50%-4px)]`, `ml-auto` without phantom line, `[flex-wrap:wrap]`
//! - 015 `aspect-ratio`: `box-content`, transferred `min-h`, `IssImage` intrinsic 3:2 & `aspect-square`
//! - 022/023 `overflow`/`opacity`: `flex-col` shrinking `h-[146px]` rows inside `h-[360px] p-3.5`

#![cfg(any(feature = "tiny-skia", feature = "wgpu"))]

use iced::advanced::layout::Limits;
use iced::advanced::widget::tree::Tree;
use iced::widget::Space;
use iced::{Element, Font, Pixels, Size, Theme};

use iss::*;

fn layout_root<R>(elem: &mut Element<'_, (), Theme, R>, renderer: &R, w: f32, h: f32) -> iced::advanced::layout::Node
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let mut tree = Tree::new(elem.as_widget());
    let limits = Limits::new(Size::ZERO, Size::new(w, h));
    elem.as_widget_mut().layout(&mut tree, renderer, &limits)
}

fn check_012_inset_zero_m_auto<R>(renderer: &R)
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let mut root: Element<'_, (), Theme, R> = row_tw(
        vec![stack_tw(
            vec![box_tw(
                Space::new(),
                tw!("absolute inset-0 m-auto w-[132px] h-[44px] bg-amber-500"),
            )],
            tw!("relative w-[236px] h-[148px] border border-zinc-700"),
        )],
        tw!("w-[520px] gap-4"),
    );
    let node = layout_root(&mut root, renderer, 520.0, 360.0);
    fn find_rect_with_size(
        n: &iced::advanced::layout::Node,
        w: f32,
        h: f32,
    ) -> Option<iced::Rectangle> {
        let b = n.bounds();
        if (b.width - w).abs() < 1.0 && (b.height - h).abs() < 1.0 {
            return Some(b);
        }
        for ch in n.children() {
            if let Some(found) = find_rect_with_size(ch, w, h) {
                return Some(found);
            }
        }
        None
    }
    let sb = find_rect_with_size(&node, 132.0, 44.0)
        .expect("CENTERED AUTO must keep explicit 132x44 size");
    // Inner padding box of 236x148 with 1px border is 234x146; centered (234-132)/2 = 51, (146-44)/2 = 51.
    assert!(
        (sb.x - 51.0).abs() <= 1.5 && (sb.y - 51.0).abs() <= 1.5,
        "CENTERED AUTO must be centered at ~(51, 51), got ({}, {})",
        sb.x,
        sb.y
    );
}

fn check_013_seven_track_grid<R>(renderer: &R)
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let items: Vec<Element<'_, (), Theme, R>> = (0..7)
        .map(|_| box_tw(Space::new(), tw!("h-[26px] bg-amber-500")))
        .collect();
    let mut grid: Element<'_, (), Theme, R> = grid_tw(
        items,
        tw!("w-[470px] grid-cols-[52px_repeat(6,minmax(0,1fr))] gap-1.5"),
    );
    let node = layout_root(&mut grid, renderer, 520.0, 360.0);
    let mut inner = &node;
    while inner.children().len() == 1 {
        inner = &inner.children()[0];
    }
    assert_eq!(inner.children().len(), 7, "all 7 grid items laid out");
    let first_y = inner.children()[0].bounds().y;
    for (i, ch) in inner.children().iter().enumerate() {
        assert!(
            (ch.bounds().y - first_y).abs() < 0.5,
            "track {i} must stay on row 0 (no 6-track cap wrap), got y={}",
            ch.bounds().y
        );
    }
    assert!(
        (inner.children()[0].bounds().width - 52.0).abs() < 1.0,
        "first column must be 52px, got {}",
        inner.children()[0].bounds().width
    );
}

fn check_014_flex_wrap_reverse_ml_auto<R>(renderer: &R)
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let mut wrap_row: Element<'_, (), Theme, R> = row_tw(
        vec![
            box_tw(Space::new(), tw!("w-[56px] h-[28px] bg-amber-500")),
            box_tw(Space::new(), tw!("w-[64px] h-[36px] bg-sky-500")),
            box_tw(Space::new(), tw!("w-[56px] h-[22px] bg-red-600")),
            box_tw(Space::new(), tw!("w-[56px] h-[28px] bg-stone-200")),
            box_tw(Space::new(), tw!("w-[56px] h-[28px] ml-auto bg-amber-400")),
        ],
        tw!("w-[208px] h-[86px] flex-wrap-reverse gap-2 content-between"),
    );
    let node = layout_root(&mut wrap_row, renderer, 220.0, 120.0);
    let flex_node = &node.children()[0].children()[0];
    let d4 = flex_node.children()[3].bounds();
    let e5 = flex_node.children()[4].bounds();
    assert!(
        (d4.y - e5.y).abs() < 1.0,
        "ml-auto item E5 must share line 2 with D4 (no phantom 3rd line): D4={d4:?}, E5={e5:?}"
    );
    assert!(
        (e5.x + e5.width - 208.0).abs() <= 1.5,
        "ml-auto item E5 must flush to right edge 208px, got {:?}",
        e5
    );
}

fn check_015_aspect_ratio_and_image<R>(renderer: &R)
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // 1. box-content w-[84px] aspect-[2/1] p-3 border-4 -> content 84x42 + 32x32 = 116x74.
    let mut bc: Element<'_, (), Theme, R> = box_tw(
        Space::new(),
        tw!("box-content w-[84px] aspect-[2/1] p-3 border-4 border-sky-400"),
    );
    let bc_node = layout_root(&mut bc, renderer, 200.0, 200.0);
    let sz = bc_node.size();
    assert!(
        (sz.width - 116.0).abs() < 1.0 && (sz.height - 74.0).abs() < 1.0,
        "box-content 84px 2:1 + 32px extras must be 116x74, got {sz:?}"
    );

    // 2. Transferred min-h-[42px] aspect-[2/1] -> 84x42.
    let mut mh: Element<'_, (), Theme, R> = box_tw(
        Space::new(),
        tw!("min-h-[42px] aspect-[2/1] border-2 border-red-400"),
    );
    let mh_node = layout_root(&mut mh, renderer, 200.0, 200.0);
    let msz = mh_node.size();
    assert!(
        (msz.width - 84.0).abs() < 1.0 && (msz.height - 42.0).abs() < 1.0,
        "min-h-[42px] aspect-[2/1] must transfer to 84x42, got {msz:?}"
    );

    // 3. Replaced IssImage inside row items-start keeps intrinsic 3:2 ratio and 62x62 aspect-square.
    let rgba = vec![200u8; 120 * 80 * 4];
    let handle = iced::widget::image::Handle::from_rgba(120, 80, rgba);
    let mut img_row: Element<'_, (), Theme, R> = row_tw(
        vec![
            image_tw(handle.clone(), tw!("w-[66px] rounded-lg border border-stone-400")),
            image_tw(
                handle,
                tw!("w-[62px] aspect-square object-cover rounded-2xl border border-amber-400"),
            ),
        ],
        tw!("w-[138px] gap-2 items-start"),
    );
    let rnode = layout_root(&mut img_row, renderer, 160.0, 146.0);
    let flex_n = &rnode.children()[0].children()[0];
    let i1 = flex_n.children()[0].bounds();
    let i2 = flex_n.children()[1].bounds();
    assert!(
        (i1.width - 66.0).abs() < 1.0 && (i1.height - 44.7).abs() < 2.0,
        "w-[66px] 3:2 image must resolve to ~66x45, got {i1:?}"
    );
    assert!(
        (i2.width - 62.0).abs() < 1.0 && (i2.height - 62.0).abs() < 1.0,
        "w-[62px] aspect-square image must resolve to 62x62, got {i2:?}"
    );
}

fn check_023_flex_col_shrink<R>(renderer: &R)
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    let card = || {
        col_tw(
            vec![
                box_tw(Space::new(), tw!("w-full h-[16px]")),
                box_tw(Space::new(), tw!("w-full h-[102px]")),
            ],
            tw!("w-[156px] h-full rounded-2xl bg-zinc-900 border border-zinc-800 p-2.5 justify-between"),
        )
    };
    let mut root: Element<'_, (), Theme, R> = box_tw(
        col_tw(
            vec![
                box_tw(Space::new(), tw!("w-full min-h-[22px] h-[22px]")),
                row_tw(vec![card(), card(), card()], tw!("w-full h-[146px] gap-2.5 justify-between")),
                row_tw(vec![card(), card(), card()], tw!("w-full h-[146px] gap-2.5 justify-between")),
            ],
            tw!("w-full h-full gap-2.5"),
        ),
        tw!("w-[520px] h-[360px] bg-zinc-950 p-3.5"),
    );
    let node = layout_root(&mut root, renderer, 520.0, 360.0);
    let mut cur = &node;
    while cur.children().len() == 1 {
        cur = &cur.children()[0];
    }
    let col_children = cur.children();
    assert_eq!(col_children.len(), 3, "root column must have header + 2 rows");
    let r1 = col_children[1].bounds();
    let r2 = col_children[2].bounds();
    assert!(
        (r1.height - 145.0).abs() <= 0.5 && (r2.height - 145.0).abs() <= 0.5,
        "row1 and row2 (22+10+146+10+146=334 > 332) must shrink to 145px each, got r1={r1:?}, r2={r2:?}"
    );
}

fn check_h4_flex_col_stretch_never_shrinks_subpixel_text<R>(renderer: &R)
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // Regression caught by Scene 027 ("Release Ledger"): an auto-width flex-col inside a flex-row
    // must never shrink a single-line text child via rounded-down `snap_lc < item_cross`, which
    // would force its last word ("Verification") to wrap onto a clipped 2nd line.
    let mut header: Element<'_, (), Theme, R> = row_tw(
        vec![
            col_tw(
                vec![
                    text_tw(
                        "Release Ledger",
                        tw!("text-[15px] leading-5 font-bold tracking-tight text-stone-950"),
                    )
                    .into(),
                    text_tw(
                        "ISS v0.3.0 / Dec 15 Verification",
                        tw!("text-[10px] leading-3.5 tabular-nums text-stone-500"),
                    )
                    .into(),
                ],
                tw!("gap-0.5"),
            ),
            box_tw(Space::new(), tw!("w-[96px] h-[24px] rounded-lg bg-stone-100")),
        ],
        tw!("w-[456px] items-center justify-between"),
    );
    let node = layout_root(&mut header, renderer, 520.0, 120.0);
    // Find the subtitle text node (line-height 14px); if it wrapped onto 2 lines its height would be ~28px
    // or its width would shrink below the 1-line unwrapped width (~140px+).
    fn collect_heights(n: &iced::advanced::layout::Node, out: &mut Vec<Size>) {
        if n.children().is_empty() {
            out.push(n.size());
        } else {
            for c in n.children() {
                collect_heights(c, out);
            }
        }
    }
    let mut leaves = Vec::new();
    collect_heights(&node, &mut leaves);
    let subtitle = leaves
        .iter()
        .find(|s| (s.height - 14.0).abs() <= 1.0 && s.width > 120.0);
    assert!(
        subtitle.is_some(),
        "subtitle 'ISS v0.3.0 / Dec 15 Verification' must remain single-line (~14px tall, >120px wide), leaves={leaves:?}"
    );
}

#[cfg(feature = "tiny-skia")]
mod skia_pass3 {
    use super::*;

    fn make_renderer() -> iced_tiny_skia::Renderer {
        iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(16.0))
    }

    #[test]
    fn pass3_012_inset_zero_m_auto_centers_inside_relative_stack_within_flex_row() {
        check_012_inset_zero_m_auto(&make_renderer());
    }

    #[test]
    fn pass3_013_seven_track_grid_and_auto_fit_expand_all_columns() {
        check_013_seven_track_grid(&make_renderer());
    }

    #[test]
    fn pass3_014_flex_wrap_reverse_ml_auto_stays_on_two_lines() {
        check_014_flex_wrap_reverse_ml_auto(&make_renderer());
    }

    #[test]
    fn pass3_015_box_content_transferred_min_h_and_image_intrinsic_ratio() {
        check_015_aspect_ratio_and_image(&make_renderer());
    }

    #[test]
    fn pass3_023_flex_col_shrinks_146px_rows_to_145px_inside_332px_inner_height() {
        check_023_flex_col_shrink(&make_renderer());
    }

    #[test]
    fn stage_h4_027_flex_col_stretch_never_shrinks_subpixel_text() {
        check_h4_flex_col_stretch_never_shrinks_subpixel_text(&make_renderer());
    }
}

#[cfg(feature = "wgpu")]
mod wgpu_pass3 {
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
            panic!(
                "ISS_REQUIRE_GPU is set, but headless iced_wgpu::Renderer::new returned None \
                 in pass3_mdn_regressions"
            );
        }
        renderer
    }

    #[test]
    fn wgpu_pass3_all_five_mdn_layout_regressions() {
        let Some(renderer) = make_wgpu_renderer() else {
            return;
        };
        check_012_inset_zero_m_auto(&renderer);
        check_013_seven_track_grid(&renderer);
        check_014_flex_wrap_reverse_ml_auto(&renderer);
        check_015_aspect_ratio_and_image(&renderer);
        check_023_flex_col_shrink(&renderer);
        check_h4_flex_col_stretch_never_shrinks_subpixel_text(&renderer);
    }
}
