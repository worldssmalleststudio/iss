use std::hint::black_box;
use std::mem::size_of;
use std::time::Instant;

use iced::widget::{button, container, text, Space};
use iced::Element;
use iss::ir::{
    ColdBackground, ColdBorderOutline, ColdEffects, ColdFilters, ColdGrid, ColdInteractivity,
    ColdLayout, ColdMotionSvg, ColdTextStrings, ColdTransforms, ColdTypography,
    ExtendedVariantEntry, HotStyle, StyleFlags, StyleOp,
};
use iss::{
    box_tw, col_tw, eval_animation, interpolate_styles, row_tw, svg_tw, table_caption_tw,
    table_cell_tw, table_row_tw, table_with_caption_tw, text_tw, tw, ChildPosition, FeatureFlags,
    IntoIss, IssStyle, IssViewport, NodeStateFlags, OptF32, ResolvedStyle, SelectorEvalContext,
    SvgScene, TwExt, TwStyle,
};

#[test]
fn benchmark_core_style_and_view_construction() {
    println!("=== AFTER OPTIMIZATION METRICS ===");
    println!("size_of::<TwStyle>() = {} B", size_of::<TwStyle>());
    println!("size_of::<OptF32>() = {} B", size_of::<OptF32>());
    println!(
        "size_of::<StyleFlags>() = {} B (used={}b, free={}b)",
        size_of::<StyleFlags>(),
        StyleFlags::USED_BITS,
        StyleFlags::FREE_BITS
    );
    println!("size_of::<FeatureFlags>() = {} B", size_of::<FeatureFlags>());
    println!("size_of::<StyleOp>() = {} B", size_of::<StyleOp>());
    println!("size_of::<HotStyle>() = {} B", size_of::<HotStyle>());
    println!("size_of::<IssStyle>() = {} B", size_of::<IssStyle>());
    println!("size_of::<ResolvedStyle>() = {} B", size_of::<ResolvedStyle>());
    println!("size_of::<ColdLayout>() = {} B", size_of::<ColdLayout>());
    println!("size_of::<ColdGrid>() = {} B", size_of::<ColdGrid>());
    println!("size_of::<ColdBackground>() = {} B", size_of::<ColdBackground>());
    println!("size_of::<ColdBorderOutline>() = {} B", size_of::<ColdBorderOutline>());
    println!("size_of::<ColdEffects>() = {} B", size_of::<ColdEffects>());
    println!("size_of::<ColdFilters>() = {} B", size_of::<ColdFilters>());
    println!("size_of::<ColdTransforms>() = {} B", size_of::<ColdTransforms>());
    println!("size_of::<ColdMotionSvg>() = {} B", size_of::<ColdMotionSvg>());
    println!("size_of::<ColdInteractivity>() = {} B", size_of::<ColdInteractivity>());
    println!("size_of::<ColdTypography>() = {} B", size_of::<ColdTypography>());
    println!("size_of::<ColdTextStrings>() = {} B", size_of::<ColdTextStrings>());
    println!("size_of::<SelectorAtom>() = {} B", size_of::<iss::SelectorAtom>());
    println!("size_of::<SelectorChain>() = {} B", size_of::<iss::SelectorChain>());
    println!(
        "size_of::<ExtendedVariantEntry>() = {} B",
        size_of::<ExtendedVariantEntry>()
    );
    println!(
        "size_of::<ThemeVarBinding>() = {} B",
        size_of::<iss::ThemeVarBinding>()
    );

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

    // Benchmark 5: 1,000x plain text_tw (native Iced Text fast path)
    let plain_text_style = tw!("text-sm font-semibold text-white");
    for _ in 0..10 {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            nodes.push(text_tw("Plain fast-path label", plain_text_style).into());
        }
        black_box(nodes);
    }
    let t5 = Instant::now();
    for _ in 0..iterations {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            nodes.push(text_tw("Plain fast-path label", plain_text_style).into());
        }
        black_box(nodes);
    }
    let plain_text_us = t5.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000-node plain text_tw() [fast path] = {:.2} us", plain_text_us);

    // Benchmark 6: 1,000x extended text_tw (decorations + tracking + tabular-nums + line-clamp)
    let ext_text_style = tw!("text-sm underline decoration-2 decoration-sky-400 tracking-wide tabular-nums line-clamp-2 text-white");
    for _ in 0..10 {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            nodes.push(text_tw("Extended typography 12345", ext_text_style).into());
        }
        black_box(nodes);
    }
    let t6 = Instant::now();
    for _ in 0..iterations {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            nodes.push(text_tw("Extended typography 12345", ext_text_style).into());
        }
        black_box(nodes);
    }
    let ext_text_us = t6.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000-node extended text_tw() [extended path] = {:.2} us", ext_text_us);

    // Benchmark 7: 1,000x Milestone 9 gradient + dashed border + outline box_tw() view()
    let m9_style = tw!(
        "p-4 bg-linear-to-r from-indigo-500 via-sky-500 to-emerald-500 \
         border-2 border-dashed border-t-rose-500 border-b-amber-400 \
         outline-2 outline-sky-400 outline-offset-2 rounded-xl"
    );
    for _ in 0..10 {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            nodes.push(box_tw(Space::new(0, 0), m9_style));
        }
        black_box(nodes);
    }
    let t7 = Instant::now();
    for _ in 0..iterations {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            nodes.push(box_tw(Space::new(0, 0), m9_style));
        }
        black_box(nodes);
    }
    let m9_box_us = t7.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000-node M9 gradient+dashed+outline box_tw() = {:.2} us", m9_box_us);

    // Benchmark 8: 1,000x Milestone 9 responsive + dark gradient/outline resolve()
    let m9_resp_style = tw!(
        "bg-linear-to-r from-indigo-500 via-sky-500 to-emerald-500 md:bg-linear-to-b dark:via-none \
         border-2 border-dashed dark:border-solid outline-2 outline-sky-400 dark:outline-none rounded-xl"
    );
    let t8 = Instant::now();
    for _ in 0..iterations {
        for _ in 0..1000 {
            let r = vp.resolve(black_box(m9_resp_style));
            black_box(r);
        }
    }
    let m9_resp_resolve_us = t8.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000x M9 responsive+dark gradient+outline resolve() = {:.2} us", m9_resp_resolve_us);

    // Benchmark 9: 1,000x Milestone 10 effects box_tw() view()
    let m10_style = tw!(
        "p-4 bg-sky-500 rounded-xl shadow-lg shadow-sky-500/50 \
         inset-shadow-sm inset-ring-2 inset-ring-white/25 \
         opacity-90 mask-b-from-60% mask-b-to-100%"
    );
    for _ in 0..10 {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            nodes.push(box_tw(Space::new(0, 0), m10_style));
        }
        black_box(nodes);
    }
    let t9 = Instant::now();
    for _ in 0..iterations {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            nodes.push(box_tw(Space::new(0, 0), m10_style));
        }
        black_box(nodes);
    }
    let m10_box_us = t9.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000-node M10 effects box_tw() = {:.2} us", m10_box_us);

    // Benchmark 10: 1,000x Milestone 10 responsive + dark effects resolve()
    let m10_resp_style = tw!(
        "shadow-lg shadow-sky-500/40 dark:shadow-none \
         inset-shadow-sm dark:inset-shadow-none inset-ring-2 dark:inset-ring-0 \
         text-shadow-md md:text-shadow-none opacity-75 dark:opacity-100 \
         mix-blend-multiply dark:mix-blend-normal mask-b-from-50% md:dark:mask-none"
    );
    let t10 = Instant::now();
    for _ in 0..iterations {
        for _ in 0..1000 {
            let r = vp.resolve(black_box(m10_resp_style));
            black_box(r);
        }
    }
    let m10_resp_resolve_us = t10.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!(
        "1000x M10 responsive+dark effects resolve() = {:.2} us",
        m10_resp_resolve_us
    );

    // Benchmark 11: 1,000x Milestone 11 filter + frosted-glass box_tw() view()
    let m11_style = tw!(
        "p-4 bg-white/20 border border-white/30 rounded-xl \
         backdrop-blur-md backdrop-saturate-150 \
         brightness-110 contrast-110 drop-shadow-md drop-shadow-sky-500/50"
    );
    for _ in 0..10 {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            nodes.push(box_tw(Space::new(0, 0), m11_style));
        }
        black_box(nodes);
    }
    let t11 = Instant::now();
    for _ in 0..iterations {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            nodes.push(box_tw(Space::new(0, 0), m11_style));
        }
        black_box(nodes);
    }
    let m11_box_us = t11.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000-node M11 filter+glass box_tw() = {:.2} us", m11_box_us);

    // Benchmark 12: 1,000x Milestone 11 responsive + dark filter/backdrop resolve()
    let m11_resp_style = tw!(
        "blur-sm brightness-110 grayscale md:blur-none dark:grayscale-0 dark:filter-none \
         backdrop-blur-md backdrop-saturate-150 dark:backdrop-filter-none"
    );
    let t12 = Instant::now();
    for _ in 0..iterations {
        for _ in 0..1000 {
            let r = vp.resolve(black_box(m11_resp_style));
            black_box(r);
        }
    }
    let m11_resp_resolve_us = t12.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!(
        "1000x M11 responsive+dark filter+glass resolve() = {:.2} us",
        m11_resp_resolve_us
    );

    // Benchmark 13: 1,000x Milestone 12 2D/3D transform + zoom box_tw() view()
    let m12_tr_style = tw!(
        "w-24 h-16 p-2 bg-sky-500 rounded-xl \
         perspective-near perspective-origin-center transform-3d backface-hidden \
         translate-x-2 rotate-6 rotate-y-30 scale-95 skew-x-6 origin-center zoom-110"
    );
    for _ in 0..10 {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            nodes.push(box_tw(Space::new(0, 0), m12_tr_style));
        }
        black_box(nodes);
    }
    let t13 = Instant::now();
    for _ in 0..iterations {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            nodes.push(box_tw(Space::new(0, 0), m12_tr_style));
        }
        black_box(nodes);
    }
    let m12_tr_us = t13.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000-node M12 transform+3d+zoom box_tw() = {:.2} us", m12_tr_us);

    // Benchmark 14: 1,000x Milestone 12 responsive + dark transform/table resolve()
    let m12_resp_style = tw!(
        "table-fixed border-separate border-spacing-x-3 border-spacing-y-1 \
         translate-x-4 rotate-12 scale-110 skew-x-6 zoom-125 \
         dark:border-collapse dark:rotate-none dark:translate-none dark:zoom-normal \
         md:scale-none md:transform-none"
    );
    let t14 = Instant::now();
    for _ in 0..iterations {
        for _ in 0..1000 {
            let r = vp.resolve(black_box(m12_resp_style));
            black_box(r);
        }
    }
    let m12_resp_resolve_us = t14.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!(
        "1000x M12 responsive+dark transform+table resolve() = {:.2} us",
        m12_resp_resolve_us
    );

    // Benchmark 15: 200x Milestone 12 styled table_with_caption_tw() view()
    let t15 = Instant::now();
    for _ in 0..iterations {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(200);
        for _ in 0..200 {
            let tbl = table_with_caption_tw(
                table_caption_tw(text_tw("Metrics", tw!("text-xs text-zinc-400")), tw!("caption-top pb-1")),
                [
                    table_row_tw(
                        [
                            table_cell_tw(text_tw("A", tw!("text-xs text-white")), tw!("border border-zinc-700 p-1")),
                            table_cell_tw(text_tw("B", tw!("text-xs text-white")), tw!("border border-zinc-700 p-1")),
                        ],
                        tw!("bg-zinc-900"),
                    ),
                ],
                tw!("w-full table-fixed border-collapse"),
            );
            nodes.push(tbl);
        }
        black_box(nodes);
    }
    let m12_table_us = t15.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("200-node M12 table_with_caption_tw() = {:.2} us", m12_table_us);

    // Benchmark 16: 1,000x Milestone 13 animation eval + transition interpolation
    let m13_anim = tw!("w-12 h-12 bg-sky-500 rounded-lg animate-spin");
    let m13_tr_a = tw!("w-16 h-10 bg-sky-500 opacity-100 rounded-md transition-all duration-400 ease-in-out");
    let m13_tr_b = tw!("w-32 h-10 bg-emerald-500 opacity-60 rounded-xl transition-all duration-400 ease-in-out");
    let t16 = Instant::now();
    for _ in 0..iterations {
        for _ in 0..500 {
            black_box(eval_animation(black_box(m13_anim), 0.25));
            black_box(interpolate_styles(black_box(m13_tr_a), black_box(m13_tr_b), 200.0));
        }
    }
    let m13_motion_us = t16.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000x M13 eval_animation+interpolate_styles() = {:.2} us", m13_motion_us);

    // Benchmark 17: 500x Milestone 13 vector svg_tw() + sr-only view() construction
    let icon_scene = SvgScene::new(24.0, 24.0)
        .circle(12.0, 12.0, 9.0)
        .path("M8 12l3 3 5-6");
    let m13_svg_style = tw!("size-10 fill-sky-500/30 stroke-sky-400 stroke-2");
    let m13_sr_style = tw!("sr-only");
    let t17 = Instant::now();
    for _ in 0..iterations {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..500 {
            nodes.push(svg_tw(icon_scene.clone(), m13_svg_style));
            nodes.push(text_tw("Hidden label", m13_sr_style).into());
        }
        black_box(nodes);
    }
    let m13_svg_sr_us = t17.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000-node M13 svg_tw+sr-only view() = {:.2} us", m13_svg_sr_us);

    // Benchmark 18: 1,000x Milestone 14 interactivity box_tw() view() + responsive/dark resolve()
    let m14_box_style = tw!(
        "p-3 bg-zinc-900 border border-zinc-800 rounded-xl \
         cursor-pointer pointer-events-auto select-none touch-manipulation \
         accent-sky-500 caret-rose-500 scheme-dark will-change-transform"
    );
    let m14_resp_style = tw!(
        "accent-sky-500 dark:accent-emerald-400 scheme-light dark:scheme-dark \
         cursor-default hover:cursor-pointer pointer-events-none md:pointer-events-auto \
         snap-x snap-mandatory md:snap-none select-none dark:select-auto \
         scrollbar-thin scrollbar-thumb-sky-500 dark:scrollbar-none"
    );
    for _ in 0..10 {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            nodes.push(box_tw(Space::new(0, 0), m14_box_style));
        }
        black_box(nodes);
    }
    let t18 = Instant::now();
    for _ in 0..iterations {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            nodes.push(box_tw(Space::new(0, 0), m14_box_style));
        }
        black_box(nodes);
    }
    let m14_box_us = t18.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000-node M14 interactivity box_tw() = {:.2} us", m14_box_us);

    let t19 = Instant::now();
    for _ in 0..iterations {
        for _ in 0..1000 {
            let r = vp.resolve(black_box(m14_resp_style));
            black_box(r);
        }
    }
    let m14_resp_us = t19.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000x M14 responsive+dark interactivity resolve() = {:.2} us", m14_resp_us);

    // Benchmark 19: 1,000x Milestone 17 native Iced `.tw(...)` ergonomics view()
    let m17_btn_style = tw!("px-4 py-2 bg-sky-500 hover:bg-sky-400 active:bg-sky-600 rounded-lg text-white");
    let m17_txt_style = tw!("text-xs font-semibold text-white");
    let m17_box_style = tw!("p-3 bg-zinc-900 border border-zinc-800 rounded-xl");
    for _ in 0..10 {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            let item = container(
                button(text("Save").tw(m17_txt_style))
                    .on_press(())
                    .tw(m17_btn_style),
            )
            .tw(m17_box_style);
            nodes.push(item);
        }
        black_box(nodes);
    }
    let t20 = Instant::now();
    for _ in 0..iterations {
        let mut nodes: Vec<Element<'_, (), iced::Theme, iced::Renderer>> = Vec::with_capacity(1000);
        for _ in 0..1000 {
            let item = container(
                button(text("Save").tw(m17_txt_style))
                    .on_press(())
                    .tw(m17_btn_style),
            )
            .tw(m17_box_style);
            nodes.push(item);
        }
        black_box(nodes);
    }
    let m17_native_tw_us = t20.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000-node M17 native .tw() button+text+container view() = {:.2} us", m17_native_tw_us);

    // Benchmark 20: 1,000x Milestone 17 group/peer/structural selector evaluation
    let m17_sel_style = tw!(
        "w-full px-3 py-2 bg-zinc-900 border border-zinc-800 \
         first:rounded-t-lg last:rounded-b-lg odd:bg-zinc-800 even:bg-zinc-950 \
         group-hover:bg-sky-600 group-hover/card:border-amber-400 peer-checked:bg-emerald-700 \
         not-first:mt-2 has-checked:border-sky-400 in-focus:text-white"
    )
    .into_iss()
    .into_owned();
    let m17_ctx = SelectorEvalContext::new()
        .with_child_pos(ChildPosition::new(1, 5))
        .with_group_states(NodeStateFlags::HOVER)
        .with_named_group("card", NodeStateFlags::HOVER)
        .with_peer_states(NodeStateFlags::CHECKED);
    let t21 = Instant::now();
    for _ in 0..iterations {
        for _ in 0..1000 {
            let r = black_box(&m17_sel_style).resolve_with_selector_ctx(black_box(&m17_ctx));
            black_box(r);
        }
    }
    let m17_sel_eval_us = t21.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!(
        "1000x M17 group/peer/structural resolve_with_selector_ctx() = {:.2} us",
        m17_sel_eval_us
    );

    // Benchmark 21: 1,000x Milestone 18 pseudo-element / ARIA / data / RTL logical resolution
    let m18_style = tw!(
        "relative ps-6 pe-2 rounded-s-xl border-s-4 border-s-sky-500 bg-zinc-900 \
         aria-expanded:bg-sky-700 data-[state=open]:border-emerald-400 rtl:bg-indigo-700 \
         motion-reduce:animate-none contrast-more:border-2 \
         before:content-[''] before:absolute before:inset-y-0 before:left-0 before:w-1 before:bg-sky-500"
    )
    .into_iss()
    .into_owned();
    let m18_ctx = SelectorEvalContext::new()
        .with_aria("expanded", "true")
        .with_data("state", "open")
        .with_direction(iss::IssDirection::Rtl)
        .with_reduced_motion(true)
        .with_contrast(iss::IssContrast::More);
    let t22 = Instant::now();
    for _ in 0..iterations {
        for _ in 0..1000 {
            let r = black_box(&m18_style).resolve_with_selector_ctx(black_box(&m18_ctx));
            let b = black_box(&m18_style)
                .resolve_pseudo_style(iss::PseudoElement::Before, black_box(&m18_ctx));
            black_box((r, b));
        }
    }
    let m18_eval_us = t22.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!(
        "1000x M18 pseudo+aria+data+rtl resolve_with_selector_ctx() = {:.2} us",
        m18_eval_us
    );

    // Benchmark 22: 1,000x Milestone 19 max-*/arbitrary/@container + scoped dark resolution
    let m19_style = tw!(
        "@container/card flex-col p-2 bg-white dark:bg-zinc-900 \
         max-md:p-3 min-[320px]:gap-2 max-[600px]:rounded-lg sm:max-lg:border-2 \
         @3xs:p-3 @sm:flex-row @sm/card:grid-cols-2 @min-[220px]:bg-sky-500 \
         @max-[400px]/card:text-xs @sm:dark:bg-zinc-800"
    )
    .into_iss()
    .into_owned();
    let m19_ctx = SelectorEvalContext::new()
        .with_viewport_width(700.0)
        .with_dark(true)
        .with_container_width(390.0)
        .with_named_container("card", 390.0);
    let t23 = Instant::now();
    for _ in 0..iterations {
        for _ in 0..1000 {
            let r = black_box(&m19_style).resolve_with_selector_ctx(black_box(&m19_ctx));
            black_box(r);
        }
    }
    let m19_eval_us = t23.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!(
        "1000x M19 max+arbitrary+container+dark resolve_with_selector_ctx() = {:.2} us",
        m19_eval_us
    );

    // Benchmark 23: 1,000x Milestone 20 theme-var resolve()
    let m20_theme = std::sync::Arc::new(
        iss::IssTheme::new()
            .color("surface", iss::IssColor::hex(0x0F172A))
            .color("surface-dark", iss::IssColor::hex(0x020617))
            .color("primary", iss::IssColor::hex(0x38BDF8))
            .color("fg", iss::IssColor::hex(0xF8FAFC))
            .color("border", iss::IssColor::hex(0x1E3A5F))
            .spacing("card", 16.0)
            .spacing("gap", 12.0)
            .radius("card", 14.0),
    );
    let vp_m20 = IssViewport::with_theme(800.0, true).with_theme_tokens(m20_theme);
    let m20_style = tw!(
        "p-(--spacing-card) gap-(--spacing-gap) rounded-(--radius-card) \
         bg-(--color-surface) dark:bg-(--color-surface-dark) \
         text-(--color-fg) border border-(--color-border) \
         hover:bg-(--color-primary)/20"
    );
    let t24 = Instant::now();
    for _ in 0..iterations {
        for _ in 0..1000 {
            let r = vp_m20.resolve(black_box(m20_style));
            black_box(r);
        }
    }
    let m20_resolve_us = t24.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    println!("1000x M20 theme-var resolve() = {:.2} us", m20_resolve_us);

    assert!(size_of::<ColdLayout>() <= 256);
    assert!(size_of::<ColdGrid>() <= 208);
    assert!(size_of::<ColdEffects>() <= 128);
    assert!(size_of::<ColdFilters>() <= 64);
    assert!(size_of::<ColdTransforms>() <= 64);
    assert!(size_of::<ColdMotionSvg>() <= 40);
    assert!(size_of::<ColdInteractivity>() <= 40);
    assert!(size_of::<ColdTextStrings>() <= 160);
}
