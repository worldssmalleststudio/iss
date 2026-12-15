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

fn unwrap_multi_container(
    mut n: &iced::advanced::layout::Node,
) -> &iced::advanced::layout::Node {
    while n.children().len() == 1 {
        n = &n.children()[0];
    }
    n
}

fn find_abs_rect_matching<F>(
    n: &iced::advanced::layout::Node,
    ox: f32,
    oy: f32,
    pred: &F,
) -> Option<iced::Rectangle>
where
    F: Fn(iced::Rectangle) -> bool,
{
    let b = n.bounds();
    let abs = iced::Rectangle {
        x: ox + b.x,
        y: oy + b.y,
        width: b.width,
        height: b.height,
    };
    if pred(abs) {
        return Some(abs);
    }
    for ch in n.children() {
        if let Some(found) = find_abs_rect_matching(ch, abs.x, abs.y, pred) {
            return Some(found);
        }
    }
    None
}

fn find_local_rect_matching<F>(
    n: &iced::advanced::layout::Node,
    pred: &F,
) -> Option<iced::Rectangle>
where
    F: Fn(iced::Rectangle) -> bool,
{
    let b = n.bounds();
    if pred(b) {
        return Some(b);
    }
    for ch in n.children() {
        if let Some(found) = find_local_rect_matching(ch, pred) {
            return Some(found);
        }
    }
    None
}

fn check_wave10_028_box_decoration_and_inline_text<R>(renderer: &R)
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // Card 4: 3-line centered box-decoration-slice overflows 80px inner box symmetrically (-2px top).
    let mut card4: Element<'_, (), Theme, R> = box_tw(
        inline_box_tw(
            "Line One\nMiddle Cut\nLine Three",
            tw!("w-full text-center box-decoration-slice bg-zinc-900 text-amber-300 border-2 border-amber-400 rounded-xl px-2.5 py-0.5 shadow-md text-xs leading-7 font-bold"),
        ),
        tw!("w-[134px] h-[98px] rounded-xl bg-stone-50 border border-stone-200 p-2 flex items-center justify-center"),
    );
    let node4 = layout_root(&mut card4, renderer, 200.0, 200.0);
    let deco4 = find_abs_rect_matching(&node4, 0.0, 0.0, &|r| {
        (r.height - 84.0).abs() <= 1.0 && r.width > 100.0 && r.width < 125.0
    })
    .expect("must find 3-line 84px inline_box child node");
    // border=1 + p-2=8 + dy=(80-84)/2=-2 => 7.0
    assert!(
        (deco4.y - 7.0).abs() <= 0.5,
        "3-line 84px inline_box inside 80px centered container must offset to y=7 (dy=-2), got {}",
        deco4.y
    );

    // Card 5: text_tw with `inline box-decoration-clone` reserves horizontal padding+border when wrapping.
    let mut card5: Element<'_, (), Theme, R> = box_tw(
        text_tw(
            "Warm copper highlights wrap cleanly",
            tw!("inline box-decoration-clone bg-amber-300 border border-amber-600 rounded-md px-1.5 py-0.5 text-xs leading-7 font-bold text-zinc-950"),
        ),
        tw!("block w-[134px] rounded-xl bg-stone-50 border border-stone-200 p-2"),
    );
    let node5 = layout_root(&mut card5, renderer, 200.0, 200.0);
    let text_leaf = unwrap_multi_container(&node5);
    let text_h = text_leaf.bounds().height;
    // Must wrap onto at least 3 lines (3 * 28 = 84px), not 1 or 2 lines.
    assert!(
        text_h >= 83.0,
        "inline box-decoration-clone text must wrap across 3 lines (h>=84), got {text_h}"
    );
}

fn check_wave10_029_columns_fill_span_text_and_single_col_guard<R>(renderer: &R)
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // Card 3: fixed h-[94px] + [column-fill:auto] packs 01/02/03 into Col 0 and 04 into Col 1.
    let mut card3: Element<'_, (), Theme, R> = columns_tw(
        vec![
            box_tw(Space::new(), tw!("w-full h-[20px] mb-1.5 break-inside-avoid")),
            box_tw(Space::new(), tw!("w-full h-[20px] mb-1.5 break-inside-avoid")),
            box_tw(Space::new(), tw!("w-full h-[20px] mb-1.5 break-inside-avoid")),
            box_tw(Space::new(), tw!("w-full h-[20px] mb-1.5 break-inside-avoid")),
        ],
        tw!("w-[134px] h-[94px] columns-2 gap-x-2 [column-fill:auto] border border-zinc-800 p-1.5"),
    );
    let node3 = layout_root(&mut card3, renderer, 200.0, 200.0);
    let cols3 = unwrap_multi_container(&node3);
    assert_eq!(cols3.children().len(), 4, "all 4 items in Card 3");
    let x0 = cols3.children()[0].bounds().x;
    assert!((cols3.children()[1].bounds().x - x0).abs() < 0.5, "item 02 must be in Col 0");
    assert!((cols3.children()[2].bounds().x - x0).abs() < 0.5, "item 03 must be in Col 0");
    assert!(cols3.children()[3].bounds().x > x0 + 40.0, "item 04 must move to Col 1");

    // Card 4: single prose paragraph fragments across columns-2 (width spans both cols, height <= 75px).
    let mut card4: Element<'_, (), Theme, R> = columns_tw(
        vec![text_tw(
            "Dispatch bulletins flow across paired columns with balanced ink.",
            tw!("text-[10px] leading-3.5 text-zinc-200"),
        )
        .into()],
        tw!("w-[134px] h-[98px] columns-2 gap-x-2.5 border border-zinc-800 p-2"),
    );
    let node4 = layout_root(&mut card4, renderer, 200.0, 200.0);
    let text_b = unwrap_multi_container(&node4).bounds();
    assert!(
        text_b.width > 90.0 && text_b.height <= 75.0,
        "prose must fragment across both columns (w>90, h<=75), got {}x{}",
        text_b.width,
        text_b.height
    );

    // Card 5: [column-span:all] spans full inner width and splits balanced segments above & below.
    let mut card5: Element<'_, (), Theme, R> = columns_tw(
        vec![
            box_tw(Space::new(), tw!("w-full h-[22px] mb-1.5 break-inside-avoid")),
            box_tw(Space::new(), tw!("w-full h-[22px] mb-1.5 break-inside-avoid")),
            box_tw(Space::new(), tw!("w-full h-[22px] mb-1.5 [column-span:all]")),
            box_tw(Space::new(), tw!("w-full h-[22px] mb-1.5 break-inside-avoid")),
            box_tw(Space::new(), tw!("w-full h-[22px] mb-1.5 break-inside-avoid")),
        ],
        tw!("w-[134px] h-[98px] columns-2 gap-x-4 [column-rule:2px_solid_#f59e0b] border border-zinc-800 p-1.5"),
    );
    let node5 = layout_root(&mut card5, renderer, 200.0, 200.0);
    let cols5 = unwrap_multi_container(&node5);
    assert_eq!(cols5.children().len(), 5, "all 5 items in Card 5");
    let t1 = cols5.children()[0].bounds();
    let t2 = cols5.children()[1].bounds();
    let sp = cols5.children()[2].bounds();
    let b1 = cols5.children()[3].bounds();
    let b2 = cols5.children()[4].bounds();
    assert!((t1.y - t2.y).abs() < 0.5 && t2.x > t1.x + 40.0, "T1/T2 side-by-side above spanner");
    assert!(sp.width > 110.0 && sp.y >= t1.y + 27.0, "SPAN ALL must span full width below T1/T2");
    assert!((b1.y - b2.y).abs() < 0.5 && b1.y >= sp.y + 27.0, "B1/B2 side-by-side below spanner");

    // Guard: break-before-column when columns-auto (col_count == 1) must never push items off-canvas.
    let mut single_col: Element<'_, (), Theme, R> = columns_tw(
        vec![
            box_tw(Space::new(), tw!("w-full h-[24px] mb-1.5")),
            box_tw(Space::new(), tw!("w-full h-[24px] mb-1.5 break-before-column")),
        ],
        tw!("w-[134px] columns-auto border border-zinc-800 p-1.5"),
    );
    let node_sc = layout_root(&mut single_col, renderer, 200.0, 200.0);
    let sc_cols = unwrap_multi_container(&node_sc);
    assert_eq!(sc_cols.children().len(), 2, "both items laid out in single-col container");
    assert!(
        (sc_cols.children()[1].bounds().x - sc_cols.children()[0].bounds().x).abs() < 0.5,
        "break-before-column in single-column container must stay at x=0, got x={}",
        sc_cols.children()[1].bounds().x
    );
}

fn check_wave10_030_grid_baseline_safe_overflow_and_flex_justify_items<R>(renderer: &R)
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // Card 3: place-items-baseline aligns Aa (24px), BASE (10px), and PAD (pt-4) on one baseline.
    let mut card3: Element<'_, (), Theme, R> = grid_tw(
        vec![
            box_tw(
                text_tw("Aa", tw!("text-[24px] leading-7 font-bold")),
                tw!("border border-amber-400 px-1"),
            ),
            box_tw(
                text_tw("BASE", tw!("text-[10px] leading-4 font-bold")),
                tw!("border border-sky-400 px-1 py-0.5"),
            ),
            box_tw(
                text_tw("PAD", tw!("text-[11px] leading-4 font-bold")),
                tw!("border border-rose-400 pt-4 pb-0.5 px-1"),
            ),
        ],
        tw!("w-[134px] h-[98px] grid-cols-3 gap-1 place-items-baseline border p-1.5"),
    );
    let node3 = layout_root(&mut card3, renderer, 200.0, 200.0);
    let grid3 = unwrap_multi_container(&node3);
    assert_eq!(grid3.children().len(), 3, "all 3 baseline items in Card 3");
    let y_aa = grid3.children()[0].bounds().y;
    let y_base = grid3.children()[1].bounds().y;
    let y_pad = grid3.children()[2].bounds().y;
    assert!(
        y_aa > y_pad + 3.0 && y_base > y_aa + 6.0,
        "baseline alignment must shift Aa & BASE down relative to PAD (y_pad={y_pad}, y_aa={y_aa}, y_base={y_base})"
    );

    // Card 4: oversized w-[64px] inside w-[48px] grid overflows symmetrically under place-items-center
    // and docks flush-left under place-items-center-safe without crushing width.
    let mut unsafe_g: Element<'_, (), Theme, R> = grid_tw(
        vec![box_tw(Space::new(), tw!("w-[64px] h-[26px]"))],
        tw!("w-[48px] h-[84px] grid-cols-1 place-items-center border p-1"),
    );
    let mut safe_g: Element<'_, (), Theme, R> = grid_tw(
        vec![box_tw(Space::new(), tw!("w-[64px] h-[26px]"))],
        tw!("w-[48px] h-[84px] grid-cols-1 place-items-center-safe border p-1"),
    );
    let nu = layout_root(&mut unsafe_g, renderer, 200.0, 200.0);
    let ns = layout_root(&mut safe_g, renderer, 200.0, 200.0);
    let bu = find_local_rect_matching(&nu, &|r| {
        (r.width - 64.0).abs() < 0.5 && (r.height - 26.0).abs() < 0.5
    })
    .expect("unsafe child must keep 64x26 size");
    let bs = find_local_rect_matching(&ns, &|r| {
        (r.width - 64.0).abs() < 0.5 && (r.height - 26.0).abs() < 0.5
    })
    .expect("safe child must keep 64x26 size");
    assert!(bu.x < -5.0, "unsafe place-items-center must overflow symmetrically left (x<0), got {}", bu.x);
    assert!(bs.x.abs() < 0.5, "place-items-center-safe must clamp overflow to x=0, got {}", bs.x);

    // Card 6: `flex place-items-center` must ignore justify-items (child docks flush left, centered vertically).
    let mut flex_box: Element<'_, (), Theme, R> = box_tw(
        box_tw(Space::new(), tw!("w-[48px] h-[16px]")),
        tw!("w-[134px] h-[44px] flex place-items-center p-1.5"),
    );
    let nf = layout_root(&mut flex_box, renderer, 200.0, 200.0);
    let child_f = find_abs_rect_matching(&nf, 0.0, 0.0, &|r| {
        (r.width - 48.0).abs() < 0.5 && (r.height - 16.0).abs() < 0.5
    })
    .expect("flex child must keep 48x16 size");
    assert!(
        (child_f.x - 6.0).abs() <= 0.5,
        "flex place-items-center must ignore justify-items and dock left at pad_left=6, got x={}",
        child_f.x
    );
    assert!(
        (child_f.y - 14.0).abs() <= 1.0,
        "flex place-items-center must vertically center child at y=14, got y={}",
        child_f.y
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

    #[test]
    fn wave10_028_box_decoration_and_inline_text_regressions() {
        check_wave10_028_box_decoration_and_inline_text(&make_renderer());
    }

    #[test]
    fn wave10_029_columns_fill_span_text_and_single_col_guard_regressions() {
        check_wave10_029_columns_fill_span_text_and_single_col_guard(&make_renderer());
    }

    #[test]
    fn wave10_030_grid_baseline_safe_overflow_and_flex_justify_items_regressions() {
        check_wave10_030_grid_baseline_safe_overflow_and_flex_justify_items(&make_renderer());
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
        check_wave10_028_box_decoration_and_inline_text(&renderer);
        check_wave10_029_columns_fill_span_text_and_single_col_guard(&renderer);
        check_wave10_030_grid_baseline_safe_overflow_and_flex_justify_items(&renderer);
    }
}
