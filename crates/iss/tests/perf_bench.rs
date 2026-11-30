use std::hint::black_box;
use std::mem::size_of;
use std::time::Instant;

use iced::widget::Space;
use iced::Element;
use iss::{
    box_tw, col_tw, row_tw, text_tw, tw, FeatureFlags, HotStyle, IssStyle, IssViewport, OptF32,
    ResolvedStyle, StyleFlags, StyleOp, TwStyle,
};

#[test]
fn benchmark_core_style_and_view_construction() {
    println!("=== AFTER OPTIMIZATION METRICS ===");
    println!("size_of::<TwStyle>() = {} B", size_of::<TwStyle>());
    println!("size_of::<OptF32>() = {} B", size_of::<OptF32>());
    println!("size_of::<StyleFlags>() = {} B", size_of::<StyleFlags>());
    println!("size_of::<FeatureFlags>() = {} B", size_of::<FeatureFlags>());
    println!("size_of::<StyleOp>() = {} B", size_of::<StyleOp>());
    println!("size_of::<HotStyle>() = {} B", size_of::<HotStyle>());
    println!("size_of::<IssStyle>() = {} B", size_of::<IssStyle>());
    println!("size_of::<ResolvedStyle>() = {} B", size_of::<ResolvedStyle>());

    // Benchmark 1: 1,000-node view() style construction + widget wrapping (typical card)
    let vp = IssViewport::with_theme(800.0, true);
    let iterations = 200u32;

    // Warmup
    for _ in 0..10 {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            let card = col_tw(
                [
                    text_tw("Card Title", tw!("text-sm font-semibold text-white")).into(),
                    box_tw(Space::new(0, 0), tw!("w-full h-4 bg-zinc-800 rounded-md")),
                ],
                tw!("p-4 bg-zinc-900 border border-zinc-800 rounded-xl gap-2"),
            );
            nodes.push(card);
        }
        black_box(nodes);
    }

    let t0 = Instant::now();
    for _ in 0..iterations {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            let card = col_tw(
                [
                    text_tw("Card Title", tw!("text-sm font-semibold text-white")).into(),
                    box_tw(Space::new(0, 0), tw!("w-full h-4 bg-zinc-800 rounded-md")),
                ],
                tw!("p-4 bg-zinc-900 border border-zinc-800 rounded-xl gap-2"),
            );
            nodes.push(card);
        }
        black_box(nodes);
    }
    let static_card_us = t0.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000-node static card view() = {:.2} us", static_card_us);

    // Benchmark 2: 1,000-node responsive + dark resolve + widget wrapping
    for _ in 0..10 {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            let st = vp.resolve(tw!(
                "w-full p-3 md:p-5 gap-3 bg-white dark:bg-zinc-900 border border-zinc-200 dark:border-zinc-800 rounded-xl"
            ));
            let row = row_tw(
                [box_tw(
                    Space::new(0, 0),
                    vp.resolve(tw!("w-8 h-8 bg-zinc-200 dark:bg-zinc-800 rounded-lg")),
                )],
                st,
            );
            nodes.push(row);
        }
        black_box(nodes);
    }

    let t1 = Instant::now();
    for _ in 0..iterations {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            let st = vp.resolve(tw!(
                "w-full p-3 md:p-5 gap-3 bg-white dark:bg-zinc-900 border border-zinc-200 dark:border-zinc-800 rounded-xl"
            ));
            let row = row_tw(
                [box_tw(
                    Space::new(0, 0),
                    vp.resolve(tw!("w-8 h-8 bg-zinc-200 dark:bg-zinc-800 rounded-lg")),
                )],
                st,
            );
            nodes.push(row);
        }
        black_box(nodes);
    }
    let resp_dark_us = t1.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000-node responsive+dark resolve+view() = {:.2} us", resp_dark_us);

    // Benchmark 3: pure style resolve 1,000x (static vs responsive+dark)
    let static_style = tw!("p-4 bg-zinc-900 rounded-xl");
    let resp_style = tw!("w-full p-3 md:p-5 bg-white dark:bg-zinc-900 border border-zinc-200 dark:border-zinc-800 rounded-xl");
    let t2 = Instant::now();
    for _ in 0..iterations {
        for _ in 0..1000 {
            let r = vp.resolve(black_box(static_style));
            black_box(r);
        }
    }
    let pure_static_resolve_us = t2.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000x pure static resolve() = {:.2} us", pure_static_resolve_us);

    let t3 = Instant::now();
    for _ in 0..iterations {
        for _ in 0..1000 {
            let r = vp.resolve(black_box(resp_style));
            black_box(r);
        }
    }
    let pure_resp_resolve_us = t3.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000x pure responsive+dark resolve() = {:.2} us", pure_resp_resolve_us);

    // Benchmark 4: 1,000x simple box_tw (native Container fast path)
    let t4 = Instant::now();
    for _ in 0..iterations {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            nodes.push(box_tw(
                Space::new(0, 0),
                tw!("p-4 bg-zinc-900 border border-zinc-800 rounded-xl"),
            ));
        }
        black_box(nodes);
    }
    let simple_box_us = t4.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000-node simple box_tw() = {:.2} us", simple_box_us);
}
