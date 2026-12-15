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

fn render_rgba_headless<R>(
    renderer: &mut R,
    mut elem: Element<'_, (), Theme, R>,
    w: u32,
    h: u32,
    bg: iced::Color,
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
            text_color: iced::Color::BLACK,
        },
        layout,
        iced::mouse::Cursor::Unavailable,
        &viewport,
    );
    renderer.screenshot(iced::Size::new(w, h), 1.0, bg)
}

fn check_wave9_031_content_pseudos<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // 1. Single-owner positioning: before:-inset-1.5 on a 112x64 border-1 box (padding box 110x62)
    //    must measure 122x74 (NOT 2x stretched 134x89).
    let mut halo: Element<'_, (), Theme, R> = box_tw(
        box_tw(
            text_tw("READY", tw!("text-[12px] leading-4 font-bold")),
            tw!("relative isolate w-[112px] h-[64px] rounded-xl bg-white border border-stone-300 p-2 flex items-center justify-center before:content-[''] before:absolute before:-inset-1.5 before:-z-10 before:rounded-2xl before:bg-amber-400 after:content-['v4.3'] after:absolute after:-top-2.5 after:right-2 after:rounded-full after:bg-zinc-900 after:px-1.5 after:py-0.5 after:text-[9px] after:leading-3 after:text-amber-300"),
        ),
        tw!("w-[200px] h-[140px] flex items-center justify-center"),
    );
    let nh = layout_root(&mut halo, renderer, 200.0, 140.0);
    let halo_rect = find_abs_rect_matching(&nh, 0.0, 0.0, &|r| {
        (r.width - 122.0).abs() <= 1.0 && (r.height - 74.0).abs() <= 1.0
    })
    .expect("before:-inset-1.5 must resolve to 122x74 without 2x stretch");
    // Centered 112x64 inside 200x140 starts at (44, 38); padding box starts at (45, 39);
    // -inset-1.5 (-6px) puts halo at (39, 33).
    assert!(
        (halo_rect.x - 39.0).abs() <= 1.0 && (halo_rect.y - 33.0).abs() <= 1.0,
        "{label}: before:-inset-1.5 must sit at (39, 33), got ({}, {})",
        halo_rect.x,
        halo_rect.y
    );

    // 2. after:ml-auto inside in-flow flex pseudo container must dock inside right inner edge.
    let mut sync_pill: Element<'_, (), Theme, R> = box_tw(
        text_tw("Sync", tw!("text-[11px] leading-4 font-semibold")),
        tw!("w-[134px] rounded-lg border px-2 py-1.5 flex items-center gap-1.5 before:content-[''] before:w-2.5 before:h-2.5 before:rounded-full before:bg-rose-500 after:content-['OK'] after:ml-auto after:text-[9px] after:font-bold"),
    );
    let ns = layout_root(&mut sync_pill, renderer, 200.0, 80.0);
    // Right inner edge = 134 - 1 (border) - 8 (px-2) = 125. No descendant may extend past 126.
    let mut max_right = 0.0_f32;
    fn collect_max_right(n: &iced::advanced::layout::Node, ox: f32, out: &mut f32) {
        let b = n.bounds();
        let rx = ox + b.x + b.width;
        if n.children().is_empty() {
            *out = (*out).max(rx);
        }
        for ch in n.children() {
            collect_max_right(ch, ox + b.x, out);
        }
    }
    collect_max_right(&ns, 0.0, &mut max_right);
    assert!(
        (120.0..=126.0).contains(&max_right),
        "{label}: after:ml-auto must dock flush at right padding edge (~125px), got max_right={max_right}"
    );

    // 3. InlinePseudoRun empty w-2.5 h-2.5 dot must add 10px + 6px mr-1.5 = 16px to text width.
    let mut plain_txt: Element<'_, (), Theme, R> =
        text_tw("Live Feed", tw!("text-[11px] leading-4 font-semibold")).into();
    let mut dot_txt: Element<'_, (), Theme, R> = text_tw(
        "Live Feed",
        tw!("text-[11px] leading-4 font-semibold before:content-[''] before:inline-block before:w-2.5 before:h-2.5 before:rounded-full before:bg-sky-500 before:mr-1.5"),
    )
    .into();
    let np = layout_root(&mut plain_txt, renderer, 200.0, 40.0);
    let nd = layout_root(&mut dot_txt, renderer, 200.0, 40.0);
    let delta_w = nd.size().width - np.size().width;
    assert!(
        (delta_w - 16.0).abs() <= 1.0,
        "{label}: before:w-2.5 before:mr-1.5 dot must add ~16px advance, got delta={delta_w}"
    );

    // 4. CSS 2.2 Appendix E paint order: before:absolute before:inset-0 before:bg-sky-500/80 MUST
    //    paint BEHIND relative z-10 dark child on both wgpu and tiny-skia.
    let underlay_scene: Element<'_, (), Theme, R> = box_tw(
        box_tw(
            Space::new(),
            tw!("relative z-10 w-[40px] h-[24px] bg-zinc-950"),
        ),
        tw!("relative w-[100px] h-[60px] bg-white overflow-hidden flex items-center justify-center before:content-[''] before:absolute before:inset-0 before:bg-sky-500/80"),
    );
    let rgba = render_rgba_headless(renderer, underlay_scene, 100, 60, iced::Color::WHITE);
    // Center pixel (50, 30) is inside the relative z-10 bg-zinc-950 box -> must be very dark (< 30),
    // NOT washed out in sky-500/80 blue (b > 180).
    let c_idx = (30 * 100 + 50) * 4;
    let [cr, cg, cb, _] = [rgba[c_idx], rgba[c_idx + 1], rgba[c_idx + 2], rgba[c_idx + 3]];
    assert!(
        cr < 30 && cg < 30 && cb < 35,
        "{label}: relative z-10 child must paint ABOVE before:absolute underlay at center (50,30), got rgb=({cr},{cg},{cb})"
    );
    // Corner pixel (8, 8) outside child must show the sky-500/80 tint (high blue channel).
    let o_idx = (8 * 100 + 8) * 4;
    let [or, _, ob, _] = [rgba[o_idx], rgba[o_idx + 1], rgba[o_idx + 2], rgba[o_idx + 3]];
    assert!(
        ob > 180 && ob > or + 80,
        "{label}: before:bg-sky-500/80 must paint outside z-10 child at (8,8), got rgb=({or},_,{ob})"
    );
}

fn check_wave9_032_box_sizing<R>(renderer: &R)
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // 1. box-content w-full p-2 border-4 inside 104px border-1 p-1 (inner 94px) must overflow to 118px.
    let mut overflow_box: Element<'_, (), Theme, R> = col_tw(
        vec![box_tw(
            text_tw("100%+24", tw!("text-[10px] leading-4 whitespace-nowrap")),
            tw!("box-content w-full p-2 border-4 border-rose-400"),
        )],
        tw!("w-[104px] h-[80px] border p-1"),
    );
    let no = layout_root(&mut overflow_box, renderer, 200.0, 120.0);
    let child_o = find_abs_rect_matching(&no, 0.0, 0.0, &|r| (r.width - 118.0).abs() <= 1.0);
    assert!(
        child_o.is_some(),
        "box-content w-full p-2 border-4 inside 94px inner gauge must overflow to 118px"
    );

    // 2. Flex basis under box-content: basis-[58px] shrink-0 p-2 border-4 -> 82px outer.
    let mut flex_basis_row: Element<'_, (), Theme, R> = row_tw(
        vec![
            box_tw(
                text_tw("82", tw!("text-[10px] leading-4")),
                tw!("box-content basis-[58px] shrink-0 p-2 border-4"),
            ),
            box_tw(Space::new(), tw!("flex-1 h-[36px]")),
        ],
        tw!("w-[134px] gap-1.5 p-1.5 border"),
    );
    let nfb = layout_root(&mut flex_basis_row, renderer, 200.0, 80.0);
    let basis_rect = find_abs_rect_matching(&nfb, 0.0, 0.0, &|r| (r.width - 82.0).abs() <= 1.0);
    assert!(
        basis_rect.is_some(),
        "box-content basis-[58px] shrink-0 p-2 border-4 must measure 82px outer in IssFlex"
    );

    // 3. Wrapped text shrink-to-fit under box-content max-w-[76px] p-2 border-4 -> 100px outer.
    let mut wrap_box: Element<'_, (), Theme, R> = col_tw(
        vec![box_tw(
            text_tw("MAX 76 PLUS 24 WRAP", tw!("text-[10px] leading-3.5 font-bold")),
            tw!("box-content max-w-[76px] p-2 border-4"),
        )],
        tw!("w-[156px] items-start"),
    );
    let nw = layout_root(&mut wrap_box, renderer, 200.0, 120.0);
    let wrap_rect = find_abs_rect_matching(&nw, 0.0, 0.0, &|r| (r.width - 100.0).abs() <= 1.0);
    assert!(
        wrap_rect.is_some(),
        "box-content max-w-[76px] p-2 border-4 with wrapped text must preserve 100px shrink-to-fit width"
    );

    // 4. text_tw directly styled with box-border vs box-content + [box-sizing:content-box].
    let mut tb: Element<'_, (), Theme, R> = text_tw(
        "B-BOX 88",
        tw!("box-border w-[88px] p-2 border-4 border-sky-400 bg-zinc-950 rounded-md text-[10px] leading-4 whitespace-nowrap"),
    )
    .into();
    let mut tc: Element<'_, (), Theme, R> = text_tw(
        "C-BOX 112",
        tw!("box-content w-[88px] p-2 border-4 border-rose-400 bg-zinc-950 rounded-md text-[10px] leading-4 whitespace-nowrap"),
    )
    .into();
    let mut arb_c: Element<'_, (), Theme, R> = box_tw(
        text_tw("[CONTENT] 106", tw!("text-[10px] leading-4 whitespace-nowrap")),
        tw!("[box-sizing:content-box] w-[86px] h-[22px] p-1.5 border-4"),
    );
    let ntb = layout_root(&mut tb, renderer, 200.0, 100.0);
    let ntc = layout_root(&mut tc, renderer, 200.0, 100.0);
    let narb = layout_root(&mut arb_c, renderer, 200.0, 100.0);
    assert!((ntb.size().width - 88.0).abs() <= 0.5, "text_tw box-border w-[88px] got {}", ntb.size().width);
    assert!((ntc.size().width - 112.0).abs() <= 0.5, "text_tw box-content w-[88px] p-2 border-4 got {}", ntc.size().width);
    assert!(
        (narb.size().width - 106.0).abs() <= 0.5 && (narb.size().height - 42.0).abs() <= 0.5,
        "[box-sizing:content-box] w-[86px] h-[22px] p-1.5 border-4 must be 106x42, got {:?}",
        narb.size()
    );
}

fn check_wave9_033_object_fit<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::renderer::Headless
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    // Solid bright-red 144x96 (3:2) image handle for geometry & rounded-clip pixel checks.
    let mut red_rgba = vec![0u8; 144 * 96 * 4];
    for px in red_rgba.chunks_exact_mut(4) {
        px[0] = 240;
        px[1] = 32;
        px[2] = 32;
        px[3] = 255;
    }
    let handle = iced::widget::image::Handle::from_rgba(144, 96, red_rgba);

    // 1. Intrinsic 3:2 aspect-ratio transfer on width-only IssImage even under unbounded limits.
    let mut ratio_img: Element<'_, (), Theme, R> =
        IssImage::new(handle.clone(), ObjectFit::Fill, ObjectPosition::CENTER, 1.0, iced::Length::Fixed(66.0), iced::Length::Shrink).into();
    let mut tree = Tree::new(ratio_img.as_widget());
    let unbounded = Limits::NONE;
    let rn = ratio_img.as_widget_mut().layout(&mut tree, renderer, &unbounded);
    assert!(
        (rn.size().width - 66.0).abs() <= 0.5 && (rn.size().height - 44.0).abs() <= 0.5,
        "{label}: width-only 3:2 IssImage must resolve to 66x44, got {:?}",
        rn.size()
    );

    // 2. Position2D compute_draw_rect for percentage and pixel offsets.
    let bounds = iced::Rectangle::new(iced::Point::ORIGIN, Size::new(60.0, 88.0));
    let rect_pct = IssImage::compute_draw_rect(
        bounds,
        144.0,
        96.0,
        ObjectFit::Cover,
        Position2D::percent(15.0, 85.0),
    );
    // Cover scales 144x96 to 132x88 -> offset_x = (60 - 132) * 0.15 = -10.8, offset_y = 0.0.
    assert!(
        (rect_pct.x - (-10.8)).abs() <= 0.1 && rect_pct.y.abs() <= 0.1,
        "{label}: object-[15%_85%] cover offset expected (-10.8, 0.0), got ({}, {})",
        rect_pct.x,
        rect_pct.y
    );

    // 3. Padding + border corner-radius inset: rounded-xl (12px) inset by p-2 (8px) + border-2 (2px) = 2px.
    let padded_img = IssImage::new(
        handle.clone(),
        ObjectFit::Contain,
        ObjectPosition::LEFT,
        1.0,
        iced::Length::Fill,
        iced::Length::Fill,
    )
    .with_border_radius(iss_core::AuthoredCorners::from_px([12.0; 4]))
    .with_box_insets([10.0; 4]);
    let eff_r = padded_img.effective_border_radius(iced::Rectangle::new(
        iced::Point::ORIGIN,
        Size::new(114.0, 48.0),
    ));
    assert!(
        (eff_r.top_left() - 2.0).abs() <= 0.1,
        "{label}: padded image corner radius must inset 12px - 10px = 2px, got {}",
        eff_r.top_left()
    );

    // 4. Dual-backend rounded-full image clipping parity (tiny-skia must NOT leak square corners!).
    let rounded_img: Element<'_, (), Theme, R> = image_tw(
        handle,
        tw!("w-[60px] h-[60px] object-cover rounded-full"),
    );
    let rgba = render_rgba_headless(renderer, rounded_img, 60, 60, iced::Color::WHITE);
    // Corner pixel (2, 2) lies outside the r=30 circle (distance ~39.6 > 30) -> MUST stay pure white.
    let corner_idx = (2 * 60 + 2) * 4;
    let [cr, cg, cb, _] = [
        rgba[corner_idx],
        rgba[corner_idx + 1],
        rgba[corner_idx + 2],
        rgba[corner_idx + 3],
    ];
    assert!(
        cr >= 250 && cg >= 250 && cb >= 250,
        "{label}: rounded-full IssImage leaked red square corner at (2,2): rgb=({cr},{cg},{cb})"
    );
    // Center pixel (30, 30) lies inside the circle -> MUST be bright red.
    let center_idx = (30 * 60 + 30) * 4;
    let [mr, mg, mb, _] = [
        rgba[center_idx],
        rgba[center_idx + 1],
        rgba[center_idx + 2],
        rgba[center_idx + 3],
    ];
    assert!(
        mr > 200 && mg < 60 && mb < 60,
        "{label}: rounded-full IssImage center (30,30) must be red, got rgb=({mr},{mg},{mb})"
    );
}

fn check_arch_pass_a_tiling_and_rounded_url_bg<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + iced::advanced::renderer::Headless
        + 'static,
{
    // 32x16 opaque calibration PNG data URI (same tile used by MDN scene 035).
    // Render inside a 64x48 rounded-2xl box centered with p-4 inside a 96x80 white frame.
    let el: Element<'_, (), Theme, R> = box_tw(
        box_tw(
            Space::new(),
            tw!("w-[64px] h-[48px] rounded-2xl bg-[url('data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAACAAAAAQCAYAAAB3AH1ZAAAAYElEQVR42mPkF9f6zzCAgIlhgAELjPGs/SFJGpljPqLwubpOY1X3afd0rOLSN84MjhAYdQALuRrFZfVQBXLnjrAQIBbwuWZiFee9kTzEQ+Dl40tElQOj2XDQO4BxxNeGAJwdEzKIL2f5AAAAAElFTkSuQmCC')] bg-cover bg-center bg-no-repeat"),
        ),
        tw!("w-[96px] h-[80px] bg-white p-4"),
    );
    let rgba = render_rgba_headless(renderer, el, 96, 80, iced::Color::WHITE);
    let px = |x: usize, y: usize| -> [u8; 3] {
        let i = (y * 96 + x) * 4;
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    };
    // Outside box bounds (2, 40) MUST stay pure white (prevents tiny-skia unclipped tile blast).
    let out = px(2, 40);
    assert!(
        out[0] >= 250 && out[1] >= 250 && out[2] >= 250,
        "{label}: bg-cover URL leaked outside box at (2,40): rgb={out:?}"
    );
    // Outer rounded-2xl corner of the inner box (16+1, 16+1) = (17, 17) MUST stay white!
    let corner = px(17, 17);
    assert!(
        corner[0] >= 250 && corner[1] >= 250 && corner[2] >= 250,
        "{label}: bg-cover URL leaked square corner past rounded-2xl at (17,17): rgb={corner:?}"
    );
    // Center of inner box (48, 40) MUST have non-white tile pixels.
    let mid = px(48, 40);
    assert!(
        mid[0] < 245 || mid[1] < 245 || mid[2] < 245,
        "{label}: bg-cover URL did not paint inside box at (48,40): rgb={mid:?}"
    );
}

fn check_arch_pass_a_isolation_flex_host_and_wgpu_border<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + iced::advanced::renderer::Headless
        + 'static,
{
    // Styled flex row (bg-amber-400) containing an isolation-auto box + sibling [isolation:isolate]
    // box, each with a mix-blend-multiply bg-sky-500 child and a dark outer border.
    // Verifies:
    // 1. row_tw bg-amber-400 does NOT downgrade to Container and accidentally isolate auto children.
    // 2. [isolation:isolate] isolates mix-blend-multiply so it stays raw sky-500.
    // 3. wgpu BlendState::REPLACE does NOT erase the enclosing dark border.
    let el: Element<'_, (), Theme, R> = row_tw(
        vec![
            box_tw(
                box_tw(Space::new(), tw!("w-[36px] h-[36px] bg-sky-500 mix-blend-multiply")),
                tw!("isolation-auto w-[64px] h-[64px] border-2 border-slate-900 flex items-center justify-center"),
            ),
            box_tw(
                box_tw(Space::new(), tw!("w-[36px] h-[36px] bg-sky-500 mix-blend-multiply")),
                tw!("[isolation:isolate] w-[64px] h-[64px] border-2 border-slate-900 flex items-center justify-center"),
            ),
        ],
        tw!("w-[160px] h-[80px] bg-amber-400 p-2 gap-4 items-center"),
    );
    let rgba = render_rgba_headless(renderer, el, 160, 80, iced::Color::BLACK);
    let px = |x: usize, y: usize| -> [u8; 3] {
        let i = (y * 160 + x) * 4;
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    };
    // Left box center (8 + 32 = 40, 40): sky-500 (0,166,244) multiplied over amber-400 (255,185,0)
    // -> green ~ (0, 120, 0): blue MUST be low!
    let auto_c = px(40, 40);
    assert!(
        auto_c[1] > 80 && auto_c[2] < 40,
        "{label}: isolation-auto inside bg-amber-400 row_tw must multiply to green, got rgb={auto_c:?}"
    );
    // Right box center (8 + 64 + 16 + 32 = 120, 40): isolated sky-500 -> high blue!
    let iso_c = px(120, 40);
    assert!(
        iso_c[2] > 200,
        "{label}: [isolation:isolate] must block blending and keep sky-500 blue, got rgb={iso_c:?}"
    );
    // Enclosing dark border of left box at top edge (40, 9): MUST be dark slate-900 (NOT erased!).
    let border_c = px(40, 9);
    assert!(
        border_c[0] < 60 && border_c[1] < 60 && border_c[2] < 80,
        "{label}: enclosing dark border at (40,9) was erased by mix-blend REPLACE: rgb={border_c:?}"
    );
}

fn check_arch_pass_a_3d_and_4side_borders<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + iced::advanced::renderer::Headless
        + 'static,
{
    // Top box: 3D groove 6px amber-500 (top outer half darker than top inner half).
    // Bottom box: 4-side mixed [border-style:dashed_solid_dotted_double] border-4.
    let el: Element<'_, (), Theme, R> = col_tw(
        vec![
            box_tw(
                Space::new(),
                tw!("w-[120px] h-[36px] rounded-lg border-[6px] border-amber-500 [border-style:groove] bg-white"),
            ),
            box_tw(
                Space::new(),
                tw!("w-[120px] h-[36px] border-4 border-slate-900 [border-style:dashed_solid_dotted_double] bg-white"),
            ),
        ],
        tw!("w-[140px] h-[96px] bg-white p-2 gap-2"),
    );
    let rgba = render_rgba_headless(renderer, el, 140, 96, iced::Color::WHITE);
    let px = |x: usize, y: usize| -> [u8; 3] {
        let i = (y * 140 + x) * 4;
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    };
    // Groove top border sits at y = 8..14: outer pixel (70, 9) must be darker than inner pixel (70, 12).
    let g_outer = px(70, 9);
    let g_inner = px(70, 12);
    assert!(
        g_inner[0] > g_outer[0] + 40,
        "{label}: groove top edge must be two-tone (dark outer {g_outer:?}, light inner {g_inner:?})"
    );
    // 4-side mixed box sits at y = 8 + 36 + 8 = 52..88, x = 8..128:
    // Top dashed (y=53) must contain BOTH dark ink and white gaps along x=16..120.
    let mut top_dark = 0usize;
    let mut top_white = 0usize;
    for x in 16..120 {
        let c = px(x, 53);
        if c[0] < 60 {
            top_dark += 1;
        } else if c[0] > 235 {
            top_white += 1;
        }
    }
    assert!(
        top_dark >= 20 && top_white >= 15,
        "{label}: 4-side top dashed edge must alternate ink/gap (dark={top_dark}, white={top_white})"
    );
    // Left double (x = 8..12, y = 70): outer x=8 dark, middle x=9..10 white gap, inner x=11 dark.
    assert!(
        px(8, 70)[0] < 80 && px(10, 70)[0] > 220 && px(11, 70)[0] < 80,
        "{label}: 4-side left double edge must have 2 stripes with gap: {:?}",
        [px(8, 70), px(9, 70), px(10, 70), px(11, 70)]
    );
}

fn check_arch_pass_a_per_layer_mask_stops_and_space_tiling<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + iced::advanced::renderer::Headless
        + 'static,
{
    // 1. Explicit multi-layer [mask-image:g1,g2] + [mask-composite:exclude] XOR checkerboard.
    let xor_el: Element<'_, (), Theme, R> = box_tw(
        Space::new(),
        tw!("w-[80px] h-[60px] bg-sky-400 [mask-image:linear-gradient(90deg,black_55%,transparent_55%),linear-gradient(180deg,black_55%,transparent_55%)] [mask-composite:exclude]"),
    );
    let xor_rgba = render_rgba_headless(renderer, xor_el, 80, 60, iced::Color::BLACK);
    let xpx = |x: usize, y: usize| -> [u8; 3] {
        let i = (y * 80 + x) * 4;
        [xor_rgba[i], xor_rgba[i + 1], xor_rgba[i + 2]]
    };
    // Top-left (10, 10): both 1 -> XOR = 0 (black). Bottom-left (10, 50): 1 ^ 0 = 1 (sky blue).
    // Top-right (70, 10): 0 ^ 1 = 1 (sky blue). Bottom-right (70, 50): 0 ^ 0 = 0 (black).
    assert!(xpx(10, 10)[2] < 20, "{label}: [mask-composite:exclude] TL must be masked out: {:?}", xpx(10, 10));
    assert!(xpx(10, 50)[2] > 200, "{label}: [mask-composite:exclude] BL must be visible: {:?}", xpx(10, 50));
    assert!(xpx(70, 10)[2] > 200, "{label}: [mask-composite:exclude] TR must be visible: {:?}", xpx(70, 10));
    assert!(xpx(70, 50)[2] < 20, "{label}: [mask-composite:exclude] BR must be masked out: {:?}", xpx(70, 50));

    // 2. Per-layer stop independence: linear-from-black + radial-from-red-500/40 + [mask-composite:subtract].
    let sub_el: Element<'_, (), Theme, R> = box_tw(
        Space::new(),
        tw!("w-[120px] h-[50px] bg-white mask-linear-45 mask-linear-from-black mask-linear-from-45% mask-linear-to-transparent mask-linear-to-75% mask-radial-from-red-500/40 mask-radial-from-30% mask-radial-to-transparent mask-radial-to-80% [mask-composite:subtract]"),
    );
    let sub_rgba = render_rgba_headless(renderer, sub_el, 120, 50, iced::Color::BLACK);
    let spx = |x: usize, y: usize| -> u8 { sub_rgba[(y * 120 + x) * 4] };
    // Bottom-left (8, 42) is in linear=1.0, outside radial -> MUST remain bright white (~255, NOT dimmed to 40%!).
    let bl_lum = spx(8, 42);
    // Center (60, 25) sits at t=50% along mask-linear-45 (45%..75% -> linear=5/6) and inside
    // radial=0.40 -> exact active-layer subtract mask = (5/6) * (1 - 0.40) = 0.50
    // (~128 in sRGB tiny-skia, ~188 in linear-light wgpu; well below bl_lum and well above 0.16 clobber!).
    let mid_lum = spx(60, 25);
    assert!(
        bl_lum >= 240,
        "{label}: linear mask stop must NOT be clobbered by radial red-500/40 (BL lum={bl_lum})"
    );
    assert!(
        (120..=196).contains(&mid_lum) && mid_lum + 45 < bl_lum,
        "{label}: radial 40% subtract at center must yield ~0.50 mask (128 skia / 188 wgpu), got {mid_lum} (bl={bl_lum})"
    );

    // 3. Exact-multiple mask-repeat-space (132px / 22px = 6 dots) with mask-center.
    let space_el: Element<'_, (), Theme, R> = box_tw(
        Space::new(),
        tw!("w-[132px] h-[22px] bg-amber-400 mask-radial-from-45% mask-radial-to-55% mask-circle mask-size-[22px_22px] mask-repeat-space mask-center"),
    );
    let sp_rgba = render_rgba_headless(renderer, space_el, 132, 22, iced::Color::BLACK);
    for i in 0..6usize {
        let cx = i * 22 + 11;
        let idx = (11 * 132 + cx) * 4;
        assert!(
            sp_rgba[idx] > 200,
            "{label}: exact-multiple mask-repeat-space dot #{i} at x={cx} missing (r={})",
            sp_rgba[idx]
        );
    }
}

fn check_arch_pass_b_flex_grid_and_dynamic_widths<R>(renderer: &R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + 'static,
{
    fn collect_boxes(n: &iced::advanced::layout::Node, out: &mut Vec<iced::Rectangle>) {
        out.push(n.bounds());
        for ch in n.children() {
            collect_boxes(ch, out);
        }
    }

    // 1. Pillar 1: grid_tw with flex-1 inside an auto-height flex-col must NOT collapse to 0 or NaN.
    let mut grid_in_col: Element<'_, (), Theme, R> = col_tw(
        vec![grid_tw(
            vec![
                box_tw(Space::new(), tw!("h-[24px] bg-sky-500")),
                box_tw(Space::new(), tw!("h-[24px] bg-amber-500")),
            ],
            tw!("flex-1 grid-cols-2 gap-2"),
        )],
        tw!("w-[220px]"),
    );
    let tree_node = layout_root(&mut grid_in_col, renderer, 220.0, f32::INFINITY);
    let mut rects = Vec::new();
    collect_boxes(&tree_node, &mut rects);
    assert!(
        rects.iter().all(|r| r.width.is_finite() && r.height.is_finite()),
        "{label}: non-finite rect in flex-1 grid inside unbounded flex-col: {rects:?}"
    );
    assert!(
        tree_node.bounds().height >= 23.0,
        "{label}: flex-1 grid inside unbounded flex-col collapsed (h={})",
        tree_node.bounds().height
    );

    // 2. Pillar 1 + Pillar 2: flex-col items-stretch must NOT erase explicit dynamic widths
    //    (clamp, round, abs, 50cqw, 24cqh) inside a [container-type:size] container.
    let vp = IssViewport::with_size(600.0, 360.0);
    let mut math_el: Element<'_, (), Theme, R> = col_tw(
        vec![
            // 20vw of 600 = 120, clamp(48, 120, 96) = 96px
            box_tw(Space::new(), tw!("w-[clamp(48px,20vw,96px)] h-[12px] bg-sky-500")),
            // round(up, 73px, 16px) = 80px
            box_tw(Space::new(), tw!("w-[round(up,73px,16px)] h-[12px] bg-emerald-500")),
            // abs(-64px) = 64px
            box_tw(Space::new(), tw!("w-[abs(-64px)] h-[12px] bg-amber-500")),
            // 2D container: 200x100 -> 50cqw = 100px, 24cqh = 24px
            col_tw(
                vec![box_tw(
                    Space::new(),
                    tw!("w-[50cqw] h-[24cqh] bg-rose-500"),
                )],
                tw!("[container-type:size] w-[200px] h-[100px]"),
            ),
        ],
        tw!("w-[260px] gap-1"),
    );
    let math_node = with_media_prefs(&vp, || layout_root(&mut math_el, renderer, 600.0, 360.0));
    let mut math_rects = Vec::new();
    collect_boxes(&math_node, &mut math_rects);
    let has_box = |ew: f32, eh: f32| {
        math_rects
            .iter()
            .any(|r| (r.width - ew).abs() <= 1.5 && (r.height - eh).abs() <= 1.5)
    };
    assert!(
        has_box(96.0, 12.0),
        "{label}: w-[clamp(48px,20vw,96px)] missing 96x12 box in flex-col; rects={math_rects:?}"
    );
    assert!(
        has_box(80.0, 12.0),
        "{label}: w-[round(up,73px,16px)] missing 80x12 box in flex-col; rects={math_rects:?}"
    );
    assert!(
        has_box(64.0, 12.0),
        "{label}: w-[abs(-64px)] missing 64x12 box in flex-col; rects={math_rects:?}"
    );
    assert!(
        has_box(100.0, 24.0),
        "{label}: 50cqw x 24cqh inside 200x100 [container-type:size] missing 100x24 box; rects={math_rects:?}"
    );
}

fn check_arch_pass_b_controls_and_mix_blend_transform<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + iced::advanced::renderer::Headless
        + 'static,
{
    use iced::widget::{checkbox, radio, slider};

    // 1. Pillar 3: Ancestor accent-red-600 inherited by unset child AND accent-inherit child.
    let inherit_el: Element<'_, (), Theme, R> = row_tw(
        vec![
            checkbox(true).on_toggle(|_| ()).tw(tw!("w-[24px] h-[24px]")),
            checkbox(true)
                .on_toggle(|_| ())
                .tw(tw!("accent-inherit w-[24px] h-[24px]")),
        ],
        tw!("accent-red-600 gap-2 p-2 bg-zinc-950"),
    );
    let inh_rgba = render_rgba_headless(renderer, inherit_el, 80, 44, iced::Color::BLACK);
    let count_red_in = |x0: usize, x1: usize| -> usize {
        let mut c = 0usize;
        for y in 4..40 {
            for x in x0..x1 {
                let i = (y * 80 + x) * 4;
                // Account for linear/sRGB readback across tiny-skia and wgpu;
                // default sky-500 has B >> R, whereas inherited red-600 has R >> G, B.
                if inh_rgba[i] > 100 && inh_rgba[i + 1] < 40 && inh_rgba[i + 2] < 40 {
                    c += 1;
                }
            }
        }
        c
    };
    let c1 = count_red_in(4, 36);
    let c2 = count_red_in(36, 72);
    assert!(
        c1 > 30,
        "{label}: unset checkbox did not inherit ancestor accent-red-600 (c1={c1}, c2={c2})"
    );
    assert!(
        c2 > 30,
        "{label}: accent-inherit checkbox did not inherit ancestor accent-red-600 (c1={c1}, c2={c2})"
    );

    // 2. Pillar 3: WCAG contrast dark checkmark on light accent-amber-200.
    let wcag_el: Element<'_, (), Theme, R> = box_tw(
        checkbox(true)
            .on_toggle(|_| ())
            .tw(tw!("accent-amber-200 w-[24px] h-[24px]")),
        tw!("w-[40px] h-[40px] p-2 bg-white"),
    );
    let wcag_rgba = render_rgba_headless(renderer, wcag_el, 40, 40, iced::Color::WHITE);
    let dark_check_px = (10..30)
        .flat_map(|y| (10..30).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let i = (y * 40 + x) * 4;
            wcag_rgba[i] < 100 && wcag_rgba[i + 1] < 100 && wcag_rgba[i + 2] < 100
        })
        .count();
    assert!(
        dark_check_px >= 6,
        "{label}: accent-amber-200 checkbox must draw dark WCAG checkmark, got only {dark_check_px} dark pixels"
    );

    // 3. Pillar 3: appearance-none on checkbox, radio, and slider must paint clean custom bg
    //    with zero leaked white/dark UA checkmark or inner dot.
    let app_none_el: Element<'_, (), Theme, R> = row_tw(
        vec![
            checkbox(true)
                .on_toggle(|_| ())
                .tw(tw!("[appearance:none] w-[20px] h-[20px] bg-amber-500 border border-amber-300")),
            radio("", 1u8, Some(1u8), |_| ())
                .tw(tw!("appearance-none w-[20px] h-[20px] rounded-sm bg-emerald-500 border border-emerald-300")),
            slider(0.0..=100.0, 50.0, |_| ())
                .tw(tw!("appearance-none w-[36px] h-[14px] bg-sky-500 rounded-sm")),
        ],
        tw!("gap-2 p-2 bg-zinc-950 items-center"),
    );
    let an_rgba = render_rgba_headless(renderer, app_none_el, 120, 40, iced::Color::BLACK);
    // Center of appearance-none checkbox (x=18, y=18) must be pure amber-500 (no white/black checkmark;
    // headless draw without RedrawRequested uses Iced's Disabled 0.5x alpha: [132,82,6] skia / [186,112,5] wgpu).
    let cb_idx = (18 * 120 + 18) * 4;
    assert!(
        an_rgba[cb_idx] > 110 && an_rgba[cb_idx + 1] > 60 && an_rgba[cb_idx + 2] < 30,
        "{label}: [appearance:none] checkbox leaked checkmark at center: rgb={:?}",
        &an_rgba[cb_idx..cb_idx + 3]
    );
    // Center of appearance-none radio (x=46, y=18) must be emerald-500 (no leaked white dot).
    let rad_idx = (18 * 120 + 46) * 4;
    assert!(
        an_rgba[rad_idx] < 60 && an_rgba[rad_idx + 1] > 100 && an_rgba[rad_idx + 2] > 40,
        "{label}: appearance-none radio leaked UA dot at center: rgb={:?}",
        &an_rgba[rad_idx..rad_idx + 3]
    );

    // 4. Bonus Scene 005 regression: mix-blend-multiply + rotate-12 inside styled parent
    //    must render with 0 panics on both wgpu and tiny-skia (OffscreenCaptureDepthGuard).
    let blend_rot_el: Element<'_, (), Theme, R> = stack_tw(
        vec![
            box_tw(Space::new(), tw!("w-[80px] h-[80px] bg-amber-400")),
            box_tw(
                Space::new(),
                tw!("absolute top-2 left-2 w-[48px] h-[48px] bg-sky-500 mix-blend-multiply rotate-12"),
            ),
        ],
        tw!("relative w-[80px] h-[80px] bg-white overflow-hidden"),
    );
    let br_rgba = render_rgba_headless(renderer, blend_rot_el, 80, 80, iced::Color::WHITE);
    let mid_idx = (32 * 80 + 32) * 4;
    // Multiply of amber-400 (251, 191, 36) and sky-500 (14, 165, 233) is dark green/teal, not white.
    assert!(
        br_rgba[mid_idx] < 120 && br_rgba[mid_idx + 1] > 80 && br_rgba[mid_idx + 2] < 120,
        "{label}: mix-blend-multiply + rotate-12 center did not blend cleanly: rgb={:?}",
        &br_rgba[mid_idx..mid_idx + 3]
    );

    // 5. Dual-backend text visibility inside 2D container-type:size + cqw bars (039 Panel 5).
    let cq_text_el: Element<'_, (), Theme, R> = col_tw(
        vec![
            box_tw(
                text_tw("50cqw", tw!("text-[8px] leading-3 font-mono font-bold text-zinc-950")),
                tw!("w-[50cqw] h-6 rounded bg-sky-500 px-1.5 items-center"),
            ),
            box_tw(
                text_tw("75cqw", tw!("text-[8px] leading-3 font-mono font-bold text-zinc-950")),
                tw!("w-[75cqw] h-6 rounded bg-amber-400 px-1.5 items-center"),
            ),
        ],
        tw!("[container-type:size] w-[140px] h-[102px] rounded-xl bg-zinc-900 border border-zinc-700 p-2 justify-between"),
    );
    let cq_rgba = render_rgba_headless(renderer, cq_text_el, 160, 120, iced::Color::WHITE);
    let dark_in_50 = (12..30)
        .flat_map(|y| (10..66).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let i = (y * 160 + x) * 4;
            cq_rgba[i] < 40 && cq_rgba[i + 1] < 100 && cq_rgba[i + 2] < 140
        })
        .count();
    assert!(
        dark_in_50 >= 10,
        "{label}: 50cqw text missing inside [container-type:size] box (dark_px={dark_in_50})"
    );
}

fn check_arch_pass_c_all_consolidations<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + iced::advanced::renderer::Headless
        + 'static,
{
    // 0. Scene 039 tiny-skia text regression: throwaway flex shrink probe must NEVER clobber
    // `IssText` buffers inside `[container-type:size]` (Panel 2 M1/M2/M3 and Panel 5 50cqw).
    // Sample strictly inside the bright `bg-sky-500` interior so dark outer bg cannot false-pass!
    let cq_039: Element<'_, (), Theme, R> = col_tw(
        vec![col_tw(
            vec![
                box_tw(
                    text_tw(
                        "50cqw",
                        tw!("text-[8px] leading-3 font-mono font-bold text-zinc-950"),
                    ),
                    tw!("w-[50cqw] h-6 rounded bg-sky-500 px-1.5 items-center"),
                ),
                box_tw(
                    text_tw(
                        "M1",
                        tw!("text-[8px] leading-3 font-mono font-bold text-zinc-950"),
                    ),
                    tw!("w-[60px] h-6 rounded bg-amber-400 px-1.5 items-center"),
                ),
            ],
            tw!("[container-type:size] w-[140px] h-[72px] rounded-xl bg-zinc-900 p-2 justify-between"),
        )],
        tw!("w-[160px] h-[90px] bg-white p-2"),
    );
    let cq_rgba = render_rgba_headless(renderer, cq_039, 160, 90, iced::Color::WHITE);
    // Sky-500 bar sits at x=16..78, y=16..40 (outer p-2=8 + inner p-2=8 => top-left 16,16, width 62, height 24).
    // Sample strictly inside interior x=19..60, y=20..36: background is bright sky-500 (~14,165,233).
    let mut sky_bg_px = 0usize;
    let mut ink_px = 0usize;
    for y in 20..36 {
        for x in 19..60 {
            let i = (y * 160 + x) * 4;
            let (r, g, b) = (cq_rgba[i], cq_rgba[i + 1], cq_rgba[i + 2]);
            if g > 140 && b > 200 {
                sky_bg_px += 1;
            } else if r < 60 && g < 110 && b < 140 {
                ink_px += 1;
            }
        }
    }
    assert!(
        sky_bg_px >= 200 && ink_px >= 12,
        "{label}: 039 50cqw interior text missing (sky_bg_px={sky_bg_px}, ink_px={ink_px})"
    );

    // 1. Consolidation A: 2D per-segment collapsed border lattice (HIT red cell never bleeds to row 0).
    let cell_plain = |t: &'static str| {
        table_cell_tw(
            text_tw(t, tw!("text-[8px] leading-3 text-slate-900")),
            tw!("border border-slate-300 bg-white px-1 py-1 text-center"),
        )
    };
    let tbl_el: Element<'_, (), Theme, R> = box_tw(
        table_tw(
            vec![
                table_row_tw(vec![cell_plain("A1"), cell_plain("B1"), cell_plain("C1")], tw!("")),
                table_row_tw(
                    vec![
                        cell_plain("A2"),
                        table_cell_tw(
                            text_tw("HIT", tw!("text-[8px] leading-3 font-bold text-red-700")),
                            tw!("border-2 border-red-600 bg-red-50 px-1 py-1 text-center"),
                        ),
                        cell_plain("C2"),
                    ],
                    tw!(""),
                ),
                table_row_tw(vec![cell_plain("A3"), cell_plain("B3"), cell_plain("C3")], tw!("")),
            ],
            tw!("w-full table-fixed border-collapse"),
        ),
        tw!("w-[150px] bg-white p-2"),
    );
    let tbl_rgba = render_rgba_headless(renderer, tbl_el, 150, 90, iced::Color::WHITE);
    // Row 0 vertical border between col 0 and col 1 (~x=45..58, y=10..18) MUST have 0 red pixels!
    let mut row0_red_bleed = 0usize;
    for y in 10..18 {
        for x in 45..60 {
            let i = (y * 150 + x) * 4;
            if tbl_rgba[i] > 180 && tbl_rgba[i + 1] < 80 && tbl_rgba[i + 2] < 80 {
                row0_red_bleed += 1;
            }
        }
    }
    // Row 1 HIT cell border (~x=45..105, y=24..56) MUST have red border pixels!
    let mut row1_red_border = 0usize;
    for y in 24..56 {
        for x in 45..105 {
            let i = (y * 150 + x) * 4;
            if tbl_rgba[i] > 180 && tbl_rgba[i + 1] < 80 && tbl_rgba[i + 2] < 80 {
                row1_red_border += 1;
            }
        }
    }
    assert_eq!(
        row0_red_bleed, 0,
        "{label}: 2D collapsed border leaked red onto row 0 (px={row0_red_bleed})"
    );
    assert!(
        row1_red_border >= 40,
        "{label}: 2D collapsed border missing HIT red border (px={row1_red_border})"
    );

    // 2. Consolidation B: BFC vs non-BFC float flow + text_tw ml-auto in flex row.
    let mut flow_el: Element<'_, (), Theme, R> = flow_tw(
        vec![
            box_tw(
                text_tw("FLT", tw!("text-[8px] text-white")),
                tw!("float-left w-10 h-14 mr-2 bg-rose-600"),
            ),
            box_tw(
                text_tw("NON-BFC", tw!("text-[8px] text-slate-900")),
                tw!("block bg-sky-200 py-1 mb-1"),
            ),
            box_tw(
                text_tw("BFC", tw!("text-[8px] text-slate-900")),
                tw!("block overflow-hidden bg-amber-200 py-1"),
            ),
        ],
        tw!("w-[140px] h-[100px]"),
    );
    fn find_n_children(
        n: &iced::advanced::layout::Node,
        want: usize,
    ) -> &[iced::advanced::layout::Node] {
        if n.children().len() >= want {
            return n.children();
        }
        for ch in n.children() {
            let found = find_n_children(ch, want);
            if found.len() >= want {
                return found;
            }
        }
        n.children()
    }
    let flow_node = layout_root(&mut flow_el, renderer, 140.0, 100.0);
    let flow_children = find_n_children(&flow_node, 3);
    let non_bfc_b = flow_children[1].bounds();
    let bfc_b = flow_children[2].bounds();
    assert!(
        non_bfc_b.x < 1.0 && non_bfc_b.width > 130.0,
        "{label}: non-BFC block must span full container width behind float, got {non_bfc_b:?}"
    );
    assert!(
        bfc_b.x >= 46.0 && bfc_b.width < 100.0,
        "{label}: BFC overflow-hidden block must avoid left float, got {bfc_b:?}"
    );

    let mut ml_auto_row: Element<'_, (), Theme, R> = row_tw(
        vec![
            box_tw(text_tw("A", tw!("text-[8px]")), tw!("w-6 h-5 bg-sky-500")),
            text_tw("RIGHT", tw!("text-[8px] ml-auto")).into(),
        ],
        tw!("w-[140px] h-7 items-center"),
    );
    let ml_node = layout_root(&mut ml_auto_row, renderer, 140.0, 30.0);
    let right_b = find_n_children(&ml_node, 2)[1].bounds();
    assert!(
        right_b.x > 85.0,
        "{label}: text_tw ml-auto must push to right edge of flex row, got {right_b:?}"
    );

    // 3. Consolidation C: vertical writing-mode + upright + [direction:rtl] auto-mirror + logical sizing.
    let mut v_text: Element<'_, (), Theme, R> =
        text_tw("ISSUE 12", tw!("[writing-mode:vertical-rl] text-[10px] leading-4 font-bold")).into();
    let v_node = layout_root(&mut v_text, renderer, 200.0, 200.0);
    let v_sz = v_node.size();
    assert!(
        v_sz.height > v_sz.width * 2.0 && v_sz.width <= 18.0,
        "{label}: vertical-rl text must swap inline/block axes, got {v_sz:?}"
    );

    let mut dir_rtl_row: Element<'_, (), Theme, R> = row_tw(
        vec![
            box_tw(text_tw("D1", tw!("text-[8px]")), tw!("w-6 h-5 bg-red-600")),
            box_tw(text_tw("D2", tw!("text-[8px]")), tw!("w-6 h-5 bg-amber-500")),
        ],
        tw!("[direction:rtl] w-[140px] h-8 items-center gap-1"),
    );
    let dir_node = layout_root(&mut dir_rtl_row, renderer, 140.0, 40.0);
    let dir_ch = find_n_children(&dir_node, 2);
    let d1_x = dir_ch[0].bounds().x;
    let d2_x = dir_ch[1].bounds().x;
    assert!(
        d1_x > d2_x,
        "{label}: [direction:rtl] must automatically mirror flex row children (d1_x={d1_x}, d2_x={d2_x})"
    );

    let mut logical_box: Element<'_, (), Theme, R> = box_tw(
        text_tw("INL", tw!("text-[9px]")),
        tw!("[inline-size:112px] [block-size:38px]"),
    );
    let lb_sz = layout_root(&mut logical_box, renderer, 200.0, 200.0).size();
    assert!(
        (lb_sz.width - 112.0).abs() < 1.0 && (lb_sz.height - 38.0).abs() < 1.0,
        "{label}: logical [inline-size:112px] [block-size:38px] mismatch: {lb_sz:?}"
    );

    // 4. Consolidation D: list-image SVG, w-fit text-balance width preservation, w-min wrap-anywhere.
    let svg_list: Element<'_, (), Theme, R> = box_tw(
        list_tw(
            vec![list_item_tw("Row one", tw!("text-[10px] leading-3.5 text-zinc-800"))],
            tw!("list-outside pl-5 list-image-[url(data:image/svg+xml,%3Csvg%20xmlns=%27http://www.w3.org/2000/svg%27%20width=%278%27%20height=%278%27%3E%3Crect%20width=%278%27%20height=%278%27%20rx=%272%27%20fill=%27%23dc2626%27/%3E%3C/svg%3E)]"),
        ),
        tw!("w-[140px] h-[40px] bg-white p-1"),
    );
    let svg_rgba = render_rgba_headless(renderer, svg_list, 140, 40, iced::Color::WHITE);
    let red_svg_px = (0..40)
        .flat_map(|y| (0..26).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let i = (y * 140 + x) * 4;
            svg_rgba[i] > 180 && svg_rgba[i + 1] < 80 && svg_rgba[i + 2] < 80
        })
        .count();
    assert!(
        red_svg_px >= 36,
        "{label}: data:image/svg+xml list marker did not render crisp red pixels (px={red_svg_px})"
    );

    let mut fit_bal: Element<'_, (), Theme, R> = box_tw(
        text_tw(
            "Balanced Fit Box Heading Spec",
            tw!("text-[9px] leading-3 font-bold text-balance"),
        ),
        tw!("w-fit max-w-[138px] px-1.5 py-0.5"),
    );
    let fit_sz = layout_root(&mut fit_bal, renderer, 200.0, 100.0).size();
    assert!(
        fit_sz.width >= 108.0,
        "{label}: w-fit text-balance must preserve pre-balance intrinsic width, got {fit_sz:?}"
    );

    let mut min_any: Element<'_, (), Theme, R> = box_tw(
        text_tw("A1B", tw!("text-[8px] leading-3 font-mono wrap-anywhere")),
        tw!("w-min px-1 py-0.5"),
    );
    let mut min_bw: Element<'_, (), Theme, R> = box_tw(
        text_tw("OVERFLOW", tw!("text-[8px] leading-3 font-mono wrap-break-word")),
        tw!("w-min px-1 py-0.5"),
    );
    let any_sz = layout_root(&mut min_any, renderer, 140.0, 100.0).size();
    let bw_sz = layout_root(&mut min_bw, renderer, 140.0, 100.0).size();
    assert!(
        any_sz.width < 20.0 && any_sz.height >= 32.0,
        "{label}: w-min wrap-anywhere must collapse A1B to 1-char vertical stack, got {any_sz:?}"
    );
    assert!(
        bw_sz.width > 34.0 && bw_sz.height < 22.0,
        "{label}: w-min wrap-break-word must preserve full OVERFLOW word width, got {bw_sz:?}"
    );
}

/// Arch Pass B2+C2 dual-backend regression invariants:
/// 1. Native `Checkbox::tw` subpixel width guard keeps `accent-(--brand)` on 1 line in 120px.
/// 2. `Checkbox::tw` with `appearance-none` never leaks native accent fill/border/checkmark.
/// 3. Native `Radio::tw` paints a 1px outer accent border ring (not swallowed by `uniform_border_width`).
/// 4. Native `Slider::tw` renders 8px pill rails with WCAG-contrast dark track for bright accents.
/// 5. `box_tw` with `items-center` + `h-5` + heavy padding centers overflowing children symmetrically.
/// 6. Vertical upright `text-orientation: upright` synthesizes ~1.23em OpenType vertical advance.
fn check_arch_pass_b2_controls_math_and_writing_mode<R>(renderer: &mut R, label: &str)
where
    R: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced::widget::image::Handle>
        + iced::advanced::svg::Renderer
        + iced::advanced::renderer::Headless
        + 'static,
{
    use iced::widget::{checkbox, radio, slider};

    // 1. Checkbox subpixel guard: 16px box + 8px gap + 16*6.00097px Liberation Mono <= 120px stays 1 line.
    let mut cb_row: Element<'_, (), Theme, R> = col_tw(
        vec![checkbox(true)
            .label("accent-(--brand)")
            .on_toggle(|_| ())
            .tw(tw!("accent-red-600 text-[10px] leading-4 font-mono text-stone-100"))],
        tw!("w-[120px]"),
    );
    let cb_node = layout_root(&mut cb_row, renderer, 120.0, 80.0);
    let cb_h = cb_node.size().height;
    assert!(
        cb_h <= 20.0,
        "{label}: Checkbox subpixel guard must keep 'accent-(--brand)' on 1 line in 120px, got height {cb_h}"
    );

    // 2. Checked `appearance-none` checkbox with no `bg-*` / `border-*` stays transparent (zero accent leak).
    let raw_cb: Element<'_, (), Theme, R> = box_tw(
        checkbox(true)
            .on_toggle(|_| ())
            .tw(tw!("appearance-none accent-red-600")),
        tw!("w-[24px] h-[24px] bg-white items-center justify-center"),
    );
    let raw_px = render_rgba_headless(renderer, raw_cb, 24, 24, iced::Color::WHITE);
    let red_leak = raw_px
        .chunks_exact(4)
        .filter(|p| p[0] > 180 && p[1] < 80 && p[2] < 80)
        .count();
    assert_eq!(
        red_leak, 0,
        "{label}: appearance-none checkbox with no bg/border must not leak accent-red-600 pixels"
    );

    // 3. Selected native `Radio::tw` paints a visible outer accent border ring (16x16 circle).
    let mono_radio: Element<'_, (), Theme, R> = box_tw(
        radio("M", true, Some(true), |_| ())
            .tw(tw!("accent-red-600 text-[10px] leading-4 text-zinc-900")),
        tw!("w-[48px] h-[24px] bg-white items-center"),
    );
    let radio_px = render_rgba_headless(renderer, mono_radio, 48, 24, iced::Color::WHITE);
    // Outer ring at x=0 (leftmost pixel of 16px indicator) at vertical center y=12 must be red-tinted.
    let rim = &radio_px[(12 * 48) * 4..(12 * 48) * 4 + 4];
    assert!(
        rim[0] > 180 && rim[1] < 120 && rim[2] < 120,
        "{label}: selected native Radio::tw must draw outer accent border ring at x=0, got {rim:?}"
    );

    // 4. Native `Slider::tw` draws an 8px rail with dark WCAG-contrast right track for bright amber
    //    and light right track for dark red.
    let amber_sl: Element<'_, (), Theme, R> = box_tw(
        slider(0..=100, 30, |_| ()).tw(tw!("w-full accent-amber-500")),
        tw!("w-[120px] h-[24px] bg-white items-center"),
    );
    let red_sl: Element<'_, (), Theme, R> = box_tw(
        slider(0..=100, 30, |_| ()).tw(tw!("w-full accent-red-600")),
        tw!("w-[120px] h-[24px] bg-white items-center"),
    );
    let amber_px = render_rgba_headless(renderer, amber_sl, 120, 24, iced::Color::WHITE);
    let red_px = render_rgba_headless(renderer, red_sl, 120, 24, iced::Color::WHITE);
    // Right inactive track at (x=95, y=12): amber -> dark (#3b3b3b ~ 59), red -> light (#efefef ~ 239).
    let amb_r = amber_px[(12 * 120 + 95) * 4];
    let red_r = red_px[(12 * 120 + 95) * 4];
    assert!(
        amb_r < 90 && red_r > 220,
        "{label}: Slider WCAG contrast track mismatch: amber right track R={amb_r}, red right track R={red_r}"
    );
    // Rail height at x=95 should span >= 7px vertically (8px pill track, not old 4px thin line).
    let amb_track_h = (0..24)
        .filter(|&y| amber_px[(y * 120 + 95) * 4] < 200)
        .count();
    assert!(
        amb_track_h >= 7,
        "{label}: Slider native rail must be ~8px tall, got {amb_track_h}px"
    );

    // 5. `box_tw` with `h-5` + heavy padding + `items-center` centers child symmetrically (040 `[w:clamp]`).
    let mut padded_center: Element<'_, (), Theme, R> = box_tw(
        text_tw("[w:clamp]", tw!("text-[8px] leading-3 font-mono text-white")),
        tw!("w-[74px] h-5 p-[9px] bg-sky-600 items-center"),
    );
    let pc_node = layout_root(&mut padded_center, renderer, 120.0, 40.0);
    let child_y = pc_node.children()[0].bounds().y;
    assert!(
        child_y <= 5.5,
        "{label}: items-center in padded fixed h-5 box must center child symmetrically (y<=5.5), got y={child_y}"
    );

    // 6. Vertical upright `UP04` synthesizes ~1.23em OpenType vertical advance (> 42px for 4 glyphs at 9px).
    let mut up04: Element<'_, (), Theme, R> = text_tw(
        "UP04",
        tw!("[writing-mode:vertical-rl] [text-orientation:upright] text-[9px] leading-3 font-bold text-white"),
    )
    .into();
    let up_sz = layout_root(&mut up04, renderer, 60.0, 120.0).size();
    assert!(
        up_sz.height >= 42.0,
        "{label}: upright UP04 at 9px must span >=42px vertical advance, got {up_sz:?}"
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

    #[test]
    fn wave9_031_content_pseudo_positioning_stacking_inline_and_auto_margin() {
        let mut r = make_renderer();
        check_wave9_031_content_pseudos(&mut r, "tiny-skia");
    }

    #[test]
    fn wave9_032_box_sizing_overflow_flex_basis_shrink_and_text_box() {
        check_wave9_032_box_sizing(&make_renderer());
    }

    #[test]
    fn wave9_033_object_fit_position2d_ratio_and_rounded_clip() {
        let mut r = make_renderer();
        check_wave9_033_object_fit(&mut r, "tiny-skia");
    }

    #[test]
    fn arch_pass_a_all_four_consolidations_tiny_skia() {
        let mut r = make_renderer();
        check_arch_pass_a_tiling_and_rounded_url_bg(&mut r, "tiny-skia");
        check_arch_pass_a_isolation_flex_host_and_wgpu_border(&mut r, "tiny-skia");
        check_arch_pass_a_3d_and_4side_borders(&mut r, "tiny-skia");
        check_arch_pass_a_per_layer_mask_stops_and_space_tiling(&mut r, "tiny-skia");
    }

    #[test]
    fn arch_pass_b_flex_math_controls_and_mix_blend_tiny_skia() {
        let mut r = make_renderer();
        check_arch_pass_b_flex_grid_and_dynamic_widths(&r, "tiny-skia");
        check_arch_pass_b_controls_and_mix_blend_transform(&mut r, "tiny-skia");
    }

    #[test]
    fn arch_pass_c_all_consolidations_and_039_skia_text_tiny_skia() {
        let mut r = make_renderer();
        check_arch_pass_c_all_consolidations(&mut r, "tiny-skia");
    }

    #[test]
    fn arch_pass_b2_controls_math_and_writing_mode_tiny_skia() {
        let mut r = make_renderer();
        check_arch_pass_b2_controls_math_and_writing_mode(&mut r, "tiny-skia");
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
        let Some(mut renderer) = make_wgpu_renderer() else {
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
        check_wave9_031_content_pseudos(&mut renderer, "wgpu");
        check_wave9_032_box_sizing(&renderer);
        check_wave9_033_object_fit(&mut renderer, "wgpu");
        check_arch_pass_a_tiling_and_rounded_url_bg(&mut renderer, "wgpu");
        check_arch_pass_a_isolation_flex_host_and_wgpu_border(&mut renderer, "wgpu");
        check_arch_pass_a_3d_and_4side_borders(&mut renderer, "wgpu");
        check_arch_pass_a_per_layer_mask_stops_and_space_tiling(&mut renderer, "wgpu");
        check_arch_pass_b_flex_grid_and_dynamic_widths(&renderer, "wgpu");
        check_arch_pass_b_controls_and_mix_blend_transform(&mut renderer, "wgpu");
        check_arch_pass_c_all_consolidations(&mut renderer, "wgpu");
        check_arch_pass_b2_controls_math_and_writing_mode(&mut renderer, "wgpu");
    }
}
