use std::sync::Arc;
use std::time::Instant;

use iced::advanced::layout::Limits;
use iced::advanced::renderer::{self, Renderer as _};
use iced::advanced::widget::Tree;
use iced::advanced::Shell;
use iced::border::Radius;
use iced::mouse::Cursor;
use iced::widget::{button, column, container, image, row, stack, text, Space};
use iced::{Background, Border, Color, ContentFit, Element, Event, Font, Length, Pixels, Rectangle, Shadow, Size, Theme, Vector};
use iced_graphics::Viewport;
use iss::__testing::gpu::{self, wgpu};
use iss::__testing::{
    reset_skia_perf_stats, set_skia_perf_enabled, skia_perf_stats, WgpuEngine, WgpuRenderer,
    WgpuSettings,
};
use iss::{
    box_tw, cn, col_tw, dark_scope, light_scope, parse_classes, row_tw, stack_tw, svg_tw,
    theme_provider, tw, IssStyle, SvgLineCap, SvgLineJoin, SvgScene, TwExt,
};
use iss_parity::harness::ensure_pinned_fonts_loaded;
use iss_web_preview::demos::landing::{backdrop_handle, LandingLook};
use iss_web_preview::{FrameBreakdown, PreviewApp};

fn make_wgpu_renderer() -> Option<(wgpu::Device, wgpu::Queue, wgpu::TextureFormat, WgpuRenderer)> {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),
        flags: wgpu::InstanceFlags::empty(),
        ..Default::default()
    });
    let adapter = iced::futures::executor::block_on(instance.request_adapter(
        &wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        },
    ))
    .ok()?;
    let (device, queue) = iced::futures::executor::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("perf_profile_device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        },
    ))
    .ok()?;
    let format = wgpu::TextureFormat::Bgra8UnormSrgb;
    let shell = iced_graphics::Shell::headless();
    let engine = WgpuEngine::new(&adapter, device.clone(), queue.clone(), format, None, shell);
    let renderer = WgpuRenderer::new(engine, Font::with_name("Inter"), Pixels(16.0));
    let _ = WgpuSettings::default();
    Some((device, queue, format, renderer))
}

fn make_target_texture(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    pw: u32,
    ph: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("perf_profile_target"),
        size: wgpu::Extent3d {
            width: pw,
            height: ph,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    (tex, view)
}

/// Pure raw stock Base Iced 0.14.0 card (ZERO ISS wrappers, macros, or effects).
fn base_iced_card_view<'a, R>(
    handle: Option<image::Handle>,
    phase: f32,
    with_shadow: bool,
) -> Element<'a, (), Theme, R>
where
    R: iced::advanced::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = image::Handle>
        + 'a,
{
    let h0 = 4.0 + (0.5 - 0.5 * phase.cos()) * 9.0;
    let h1 = 4.0 + (0.5 - 0.5 * (phase + 1.2).cos()) * 9.0;
    let h2 = 4.0 + (0.5 - 0.5 * (phase + 2.4).cos()) * 9.0;

    let eq = row![
        container(Space::new())
            .width(Length::Fixed(3.0))
            .height(Length::Fixed(h0))
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x1e, 0x78, 0xb8))),
                border: Border {
                    radius: Radius::from(2.0),
                    ..Default::default()
                },
                ..Default::default()
            }),
        container(Space::new())
            .width(Length::Fixed(3.0))
            .height(Length::Fixed(h1))
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x1e, 0x78, 0xb8))),
                border: Border {
                    radius: Radius::from(2.0),
                    ..Default::default()
                },
                ..Default::default()
            }),
        container(Space::new())
            .width(Length::Fixed(3.0))
            .height(Length::Fixed(h2))
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x1e, 0x78, 0xb8))),
                border: Border {
                    radius: Radius::from(2.0),
                    ..Default::default()
                },
                ..Default::default()
            }),
    ]
    .spacing(3)
    .align_y(iced::Alignment::End)
    .height(Length::Fixed(14.0));

    let pct_w = 100.0 + (phase * 15.0) % 160.0;
    let bar = container(
        container(Space::new())
            .width(Length::Fixed(pct_w))
            .height(Length::Fixed(4.0))
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgb8(0x11, 0x16, 0x22))),
                border: Border {
                    radius: Radius::from(2.0),
                    ..Default::default()
                },
                ..Default::default()
            }),
    )
    .width(Length::Fill)
    .height(Length::Fixed(4.0))
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba8(0x11, 0x16, 0x22, 0.15))),
        border: Border {
            radius: Radius::from(2.0),
            ..Default::default()
        },
        ..Default::default()
    });

    let card_body = column![
        row![
            container(Space::new())
                .width(Length::Fixed(46.0))
                .height(Length::Fixed(46.0))
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb8(0x86, 0xc6, 0xf4))),
                    border: Border {
                        radius: Radius::from(12.0),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            column![
                text("Soft Static").size(15),
                text("Kibby and the Iced Loops").size(12),
            ]
            .spacing(2)
            .width(Length::Fill),
            eq,
            button(text("*").size(13)).on_press(()),
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center),
        bar,
        row![text("1:48").size(11), Space::new().width(Length::Fill), text("2:54").size(11)],
        row![
            button(text("<").size(13)).on_press(()),
            button(text("||").size(13)).on_press(()),
            button(text(">").size(13)).on_press(()),
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center),
    ]
    .spacing(10);

    let card = container(card_body)
        .width(Length::Fixed(320.0))
        .padding(20)
        .style(move |_| container::Style {
            background: Some(Background::Color(Color::from_rgba8(255, 255, 255, 0.78))),
            border: Border {
                color: Color::from_rgba8(255, 255, 255, 0.56),
                width: 1.0,
                radius: Radius::from(24.0),
            },
            shadow: if with_shadow {
                Shadow {
                    color: Color::from_rgba8(15, 23, 42, 0.16),
                    offset: Vector::new(0.0, 14.0),
                    blur_radius: 32.0,
                }
            } else {
                Shadow::default()
            },
            ..Default::default()
        });

    let centered = container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill);

    if let Some(h) = handle {
        stack![
            image(h)
                .content_fit(ContentFit::Cover)
                .width(Length::Fill)
                .height(Length::Fill),
            centered
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    } else {
        centered.into()
    }
}

fn bench_raw_base_iced_skia(dpr: f32) {
    let w = 480u32;
    let h = 320u32;
    let pw = ((w as f32) * dpr).round() as u32;
    let ph = ((h as f32) * dpr).round() as u32;
    let viewport = Viewport::with_physical_size(Size::new(pw, ph), dpr);
    let log_size = viewport.logical_size();
    let vp_rect = Rectangle::with_size(log_size);
    let limits = Limits::new(Size::ZERO, log_size);
    let bg = Color::from_rgb8(0xDB, 0xE8, 0xF5);
    let handle = backdrop_handle(LandingLook::Daylight);

    for (label, with_photo, with_shadow, use_damage) in [
        ("Raw Base Iced (no photo, no shadow, full)", false, false, false),
        ("Raw Base Iced (photo, no shadow, full)", true, false, false),
        ("Raw Base Iced (photo, no shadow, damage)", true, false, true),
        ("Raw Base Iced (photo + shadow, damage)", true, true, true),
    ] {
        let mut renderer = iced_tiny_skia::Renderer::new(Font::with_name("Inter"), Pixels(16.0));
        let mut pixmap = tiny_skia::Pixmap::new(pw, ph).unwrap();
        let mut clip_mask = tiny_skia::Mask::new(pw, ph).unwrap();
        let mut tree: Option<Tree> = None;
        let mut prev_layers: Vec<iced_tiny_skia::Layer> = Vec::new();
        let mut prev_paras: Vec<iced_graphics::text::Paragraph> = Vec::new();

        // Warmup 3 frames
        for i in 0..3 {
            let mut elem = base_iced_card_view::<iced_tiny_skia::Renderer>(
                with_photo.then(|| handle.clone()).flatten(),
                i as f32 * 0.1,
                with_shadow,
            );
            let mut t = match tree.take() {
                Some(mut t) => {
                    t.diff(&elem);
                    t
                }
                None => Tree::new(&elem),
            };
            let node = elem.as_widget_mut().layout(&mut t, &renderer, &limits);
            renderer.reset(vp_rect);
            elem.as_widget().draw(
                &t,
                &mut renderer,
                &Theme::Light,
                &renderer::Style::default(),
                iced::advanced::Layout::new(&node),
                Cursor::Unavailable,
                &vp_rect,
            );
            tree = Some(t);
            let curr = renderer.layers();
            let dmg = if !use_damage || prev_layers.is_empty() {
                vec![vp_rect]
            } else {
                iced_graphics::damage::diff(
                    &prev_layers,
                    curr,
                    |l| vec![l.bounds],
                    iced_tiny_skia::Layer::damage,
                )
            };
            prev_paras.clear();
            for l in curr {
                for item in &l.text {
                    for tx in item.as_slice() {
                        if let iced_graphics::text::Text::Paragraph { paragraph, .. } = tx
                            && let Some(p) = paragraph.upgrade()
                        {
                            prev_paras.push(p);
                        }
                    }
                }
            }
            prev_layers = curr.to_vec();
            if !dmg.is_empty() {
                renderer.draw(&mut pixmap.as_mut(), &mut clip_mask, &viewport, &dmg, bg);
            }
        }

        let n = 40u32;
        let mut total_us = 0u64;
        let mut rast_us = 0u64;
        for i in 0..n {
            let t0 = Instant::now();
            let mut elem = base_iced_card_view::<iced_tiny_skia::Renderer>(
                with_photo.then(|| handle.clone()).flatten(),
                (i + 3) as f32 * 0.15,
                with_shadow,
            );
            let mut t = tree.take().unwrap();
            t.diff(&elem);
            let node = elem.as_widget_mut().layout(&mut t, &renderer, &limits);
            renderer.reset(vp_rect);
            elem.as_widget().draw(
                &t,
                &mut renderer,
                &Theme::Light,
                &renderer::Style::default(),
                iced::advanced::Layout::new(&node),
                Cursor::Unavailable,
                &vp_rect,
            );
            tree = Some(t);
            let curr = renderer.layers();
            let dmg = if !use_damage {
                vec![vp_rect]
            } else {
                let raw = iced_graphics::damage::diff(
                    &prev_layers,
                    curr,
                    |l| vec![l.bounds],
                    iced_tiny_skia::Layer::damage,
                );
                if raw.is_empty() {
                    Vec::new()
                } else {
                    let mut min_x = f32::INFINITY;
                    let mut min_y = f32::INFINITY;
                    let mut max_x = f32::NEG_INFINITY;
                    let mut max_y = f32::NEG_INFINITY;
                    for r in &raw {
                        if let Some(inter) = r.intersection(&vp_rect) {
                            min_x = min_x.min(inter.x);
                            min_y = min_y.min(inter.y);
                            max_x = max_x.max(inter.x + inter.width);
                            max_y = max_y.max(inter.y + inter.height);
                        }
                    }
                    if min_x.is_finite() && max_x > min_x && max_y > min_y {
                        vec![Rectangle {
                            x: (min_x - 8.0).max(0.0),
                            y: (min_y - 8.0).max(0.0),
                            width: ((max_x + 8.0).min(log_size.width) - (min_x - 8.0).max(0.0)).max(1.0),
                            height: ((max_y + 8.0).min(log_size.height) - (min_y - 8.0).max(0.0)).max(1.0),
                        }]
                    } else {
                        Vec::new()
                    }
                }
            };
            prev_paras.clear();
            for l in curr {
                for item in &l.text {
                    for tx in item.as_slice() {
                        if let iced_graphics::text::Text::Paragraph { paragraph, .. } = tx
                            && let Some(p) = paragraph.upgrade()
                        {
                            prev_paras.push(p);
                        }
                    }
                }
            }
            prev_layers = curr.to_vec();
            let tr = Instant::now();
            if !dmg.is_empty() {
                renderer.draw(&mut pixmap.as_mut(), &mut clip_mask, &viewport, &dmg, bg);
            }
            rast_us += tr.elapsed().as_micros() as u64;
            total_us += t0.elapsed().as_micros() as u64;
        }
        let mean_ms = (total_us as f64 / f64::from(n)) / 1000.0;
        let rast_ms = (rast_us as f64 / f64::from(n)) / 1000.0;
        println!(
            "  {:<44} mean={:6.2}ms ({:6.0} FPS) | rast={:6.2}ms",
            label,
            mean_ms,
            1000.0 / mean_ms.max(0.001),
            rast_ms
        );
    }
}

fn bench_raw_base_iced_wgpu(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    renderer: &mut WgpuRenderer,
    dpr: f32,
) {
    let w = 480u32;
    let h = 320u32;
    let pw = ((w as f32) * dpr).round() as u32;
    let ph = ((h as f32) * dpr).round() as u32;
    let viewport = Viewport::with_physical_size(Size::new(pw, ph), dpr);
    let log_size = viewport.logical_size();
    let vp_rect = Rectangle::with_size(log_size);
    let limits = Limits::new(Size::ZERO, log_size);
    let bg = Color::from_rgb8(0xDB, 0xE8, 0xF5);
    let handle = backdrop_handle(LandingLook::Daylight);
    let (_tex, view) = make_target_texture(device, format, pw, ph);

    for (label, with_photo, with_shadow) in [
        ("Raw Base Iced wgpu (photo, no shadow)", true, false),
        ("Raw Base Iced wgpu (photo + shadow)", true, true),
    ] {
        let mut tree: Option<Tree> = None;
        for i in 0..5 {
            let mut elem = base_iced_card_view::<WgpuRenderer>(
                with_photo.then(|| handle.clone()).flatten(),
                i as f32 * 0.1,
                with_shadow,
            );
            let mut t = match tree.take() {
                Some(mut t) => {
                    t.diff(&elem);
                    t
                }
                None => Tree::new(&elem),
            };
            let node = elem.as_widget_mut().layout(&mut t, renderer, &limits);
            renderer.reset(vp_rect);
            elem.as_widget().draw(
                &t,
                renderer,
                &Theme::Light,
                &renderer::Style::default(),
                iced::advanced::Layout::new(&node),
                Cursor::Unavailable,
                &vp_rect,
            );
            tree = Some(t);
            let idx = renderer.present(Some(bg), format, &view, &viewport);
            let _ = device.poll(wgpu::PollType::Wait {
                submission_index: Some(idx),
                timeout: None,
            });
        }

        let n = 60u32;
        let mut cpu_us = 0u64;
        let mut gpu_total_us = 0u64;
        for i in 0..n {
            let t0 = Instant::now();
            let mut elem = base_iced_card_view::<WgpuRenderer>(
                with_photo.then(|| handle.clone()).flatten(),
                (i + 5) as f32 * 0.15,
                with_shadow,
            );
            let mut t = tree.take().unwrap();
            t.diff(&elem);
            let node = elem.as_widget_mut().layout(&mut t, renderer, &limits);
            renderer.reset(vp_rect);
            elem.as_widget().draw(
                &t,
                renderer,
                &Theme::Light,
                &renderer::Style::default(),
                iced::advanced::Layout::new(&node),
                Cursor::Unavailable,
                &vp_rect,
            );
            tree = Some(t);
            let idx = renderer.present(Some(bg), format, &view, &viewport);
            cpu_us += t0.elapsed().as_micros() as u64;
            let _ = device.poll(wgpu::PollType::Wait {
                submission_index: Some(idx),
                timeout: None,
            });
            gpu_total_us += t0.elapsed().as_micros() as u64;
        }
        let cpu_ms = (cpu_us as f64 / f64::from(n)) / 1000.0;
        let tot_ms = (gpu_total_us as f64 / f64::from(n)) / 1000.0;
        println!(
            "  {:<44} cpu={:6.2}ms ({:5.0} FPS) | gpu+wait={:6.2}ms ({:5.0} FPS)",
            label,
            cpu_ms,
            1000.0 / cpu_ms.max(0.001),
            tot_ms,
            1000.0 / tot_ms.max(0.001)
        );
    }
}

fn bench_iss_preview_app_skia(dpr: f32) {
    let demos = [
        ("landing-soft-static", 480u32, 320u32),
        ("landing-notif-deck", 480, 340),
        ("landing-glass-pass", 480, 320),
        ("landing-releases-panel", 480, 360),
        ("landing-kibby-review", 480, 320),
    ];

    set_skia_perf_enabled(true);
    for (id, w, h) in demos {
        let mut app = PreviewApp::new_native(id, w, h, dpr).expect("init");
        // Cold frame
        reset_skia_perf_stats();
        let (_, cold_fb) = app.render_frame_profiled();

        // Active frames
        let n = 20u32;
        reset_skia_perf_stats();
        let mut sum = FrameBreakdown::default();
        let mut drawn_frames = 0u64;

        if id == "landing-notif-deck" {
            app.set_params(1, 0);
            let _ = app.render_frame_profiled();
            reset_skia_perf_stats();
        }

        for i in 0..n {
            if id == "landing-soft-static" {
                app.tick(16.67);
            } else if id == "landing-notif-deck" {
                if i == 10 {
                    app.set_params(0, 1);
                }
                app.tick(16.67);
            } else if id == "landing-glass-pass" {
                let px = 80.0 + ((i * 17) % 320) as f32;
                let py = 50.0 + ((i * 11) % 180) as f32;
                app.pointer_move(px, py);
                app.tick(16.67);
            } else if id == "landing-releases-panel" {
                let pts = [
                    (120.0, 60.0),
                    (360.0, 60.0),
                    (160.0, 130.0),
                    (360.0, 130.0),
                    (160.0, 175.0),
                    (360.0, 175.0),
                    (280.0, 265.0),
                    (365.0, 265.0),
                ];
                let (px, py) = pts[(i as usize) % pts.len()];
                app.pointer_move(px, py);
                app.tick(16.67);
            } else if id == "landing-kibby-review" {
                if i % 4 == 0 {
                    app.pointer_move(340.0, 225.0);
                } else if i % 4 == 2 {
                    app.pointer_move(270.0, 225.0);
                } else {
                    app.pointer_move(20.0, 20.0);
                }
                app.tick(16.67);
            }
            let (drew, fb) = app.render_frame_profiled();
            if drew {
                drawn_frames += 1;
            }
            sum.total_us += fb.total_us;
            sum.view_diff_us += fb.view_diff_us;
            sum.layout_us += fb.layout_us;
            sum.update_us += fb.update_us;
            sum.widget_draw_us += fb.widget_draw_us;
            sum.damage_us += fb.damage_us;
            sum.rasterize_us += fb.rasterize_us;
            sum.unpremul_us += fb.unpremul_us;
            sum.dirty_pixels += fb.dirty_pixels;
        }
        let sp = skia_perf_stats();
        let d = f64::from(n);
        let mean_ms = (sum.total_us as f64 / d) / 1000.0;
        println!(
            "  {:<22} cold={:6.2}ms | mean={:6.2}ms ({:5.0} FPS) drawn={}/{} | view={:4.0}us lay={:4.0}us upd={:3.0}us draw={:5.0}us dmg={:3.0}us rast={:5.0}us unp={:4.0}us dpx={}",
            id,
            cold_fb.total_us as f64 / 1000.0,
            mean_ms,
            1000.0 / mean_ms.max(0.001),
            drawn_frames,
            n,
            sum.view_diff_us as f64 / d,
            sum.layout_us as f64 / d,
            sum.update_us as f64 / d,
            sum.widget_draw_us as f64 / d,
            sum.damage_us as f64 / d,
            sum.rasterize_us as f64 / d,
            sum.unpremul_us as f64 / d,
            sum.dirty_pixels / u64::from(n),
        );
        println!(
            "    [iss internals / frame] flush={:.0}us (h={} m={}) | bdFilter={:.0}us (h={} m={} blur={:.0}us col={:.0}us sdf={:.0}us clr={:.0}us) | warp={:.0}us+{:.0}us (t1={} t2={} m={}) | shd={:.0}us (h={}/{}) | op={:.0}us | bdExit={:.0}us (h={}/{})",
            sp.flush_us as f64 / d,
            sp.flush_hits,
            sp.flush_misses,
            sp.bd_filter_us as f64 / d,
            sp.bd_filter_hits,
            sp.bd_filter_misses,
            sp.bd_blur_us as f64 / d,
            sp.bd_color_us as f64 / d,
            sp.bd_sdf_out_us as f64 / d,
            sp.bd_clear_us as f64 / d,
            sp.warp_raster_us as f64 / d,
            sp.warp_pix_us as f64 / d,
            sp.warp_t1_hits,
            sp.warp_t2_hits,
            sp.warp_misses,
            sp.shadow_us as f64 / d,
            sp.shadow_hits,
            sp.shadow_calls,
            sp.opacity_us as f64 / d,
            sp.bd_exit_us as f64 / d,
            sp.bd_exit_cache_hits,
            sp.bd_exit_calls,
        );

        // Also test blurScrub on landing-glass-pass
        if id == "landing-glass-pass" {
            app.pointer_leave();
            for _ in 0..30 {
                app.tick(50.0);
                let _ = app.render_frame_profiled();
            }
            reset_skia_perf_stats();
            let mut bs = FrameBreakdown::default();
            let radii = [4u32, 8, 12, 16, 20, 24, 28, 32];
            for &b in &radii {
                app.set_blur_px(b);
                let (_, fb) = app.render_frame_profiled();
                bs.total_us += fb.total_us;
                bs.widget_draw_us += fb.widget_draw_us;
                bs.rasterize_us += fb.rasterize_us;
                bs.unpremul_us += fb.unpremul_us;
            }
            let bsp = skia_perf_stats();
            let bd = radii.len() as f64;
            println!(
                "    [glass blurScrub] mean={:.2}ms ({:.0} FPS) | draw={:.0}us rast={:.0}us | flush={:.0}us (h={} m={}) bdFilter={:.0}us (blur={:.0}us col={:.0}us sdf={:.0}us clr={:.0}us) bdExit={:.0}us (h={}/{})",
                (bs.total_us as f64 / bd) / 1000.0,
                1000.0 / ((bs.total_us as f64 / bd) / 1000.0).max(0.001),
                bs.widget_draw_us as f64 / bd,
                bs.rasterize_us as f64 / bd,
                bsp.flush_us as f64 / bd,
                bsp.flush_hits,
                bsp.flush_misses,
                bsp.bd_filter_us as f64 / bd,
                bsp.bd_blur_us as f64 / bd,
                bsp.bd_color_us as f64 / bd,
                bsp.bd_sdf_out_us as f64 / bd,
                bsp.bd_clear_us as f64 / bd,
                bsp.bd_exit_us as f64 / bd,
                bsp.bd_exit_cache_hits,
                bsp.bd_exit_calls,
            );
        }
    }
    set_skia_perf_enabled(false);
}

fn wgpu_landing_scene<'a>(
    id: &str,
    look: LandingLook,
    step: u32,
) -> Element<'a, (), Theme, WgpuRenderer> {
    let theme = look.theme();
    let handle = backdrop_handle(look).unwrap();
    let rim: IssStyle =
        tw!("border border-white/56 inset-shadow-[0_1px_0_rgba(255,255,255,0.92)]").into();
    let bg_layers: Vec<Element<'a, (), Theme, WgpuRenderer>> = vec![
        box_tw(Space::new(), tw!("absolute inset-0 bg-(--color-stage-top)")),
        box_tw(
            image(handle)
                .content_fit(ContentFit::Cover)
                .width(Length::Fill)
                .height(Length::Fill),
            tw!("absolute inset-0 w-full h-full overflow-hidden"),
        ),
    ];

    let mut layers = bg_layers;
    let phase = (step as f32) * 0.15;

    match id {
        "landing-soft-static" => {
            let h0 = 4.0 + (0.5 - 0.5 * phase.cos()) * 9.0;
            let h1 = 4.0 + (0.5 - 0.5 * (phase + 1.1).cos()) * 9.0;
            let h2 = 4.0 + (0.5 - 0.5 * (phase + 2.2).cos()) * 9.0;
            let eq = row_tw(
                [h0, h1, h2].into_iter().map(|hv| {
                    let st = parse_classes(&format!(
                        "w-[2.5px] h-[{hv:.1}px] rounded-full bg-(--color-brand)"
                    ))
                    .unwrap();
                    box_tw(Space::new(), st)
                }),
                tw!("h-[14px] items-end gap-[2.5px] shrink-0"),
            );
            let pct = 30.0 + ((step * 3) % 60) as f32;
            let fill_st = parse_classes(&format!("w-[{pct:.1}%] h-full rounded-full bg-(--color-ink)"))
                .unwrap();
            let ico_star = SvgScene::new(24.0, 24.0)
                .line_cap(SvgLineCap::Round)
                .line_join(SvgLineJoin::Round)
                .path("M12 3.5l2.6 5.3 5.9.86-4.25 4.14 1 5.86L12 16.9l-5.25 2.76 1-5.86L3.5 9.66l5.9-.86z");
            let card = col_tw(
                vec![
                    row_tw(
                        vec![
                            box_tw(
                                Space::new(),
                                tw!("w-[46px] h-[46px] rounded-xl bg-linear-to-br from-[#86c6f4] via-[#cbe4fa] to-[#f7dfc2]"),
                            ),
                            col_tw(
                                vec![
                                    text("Soft Static").tw(tw!(
                                        "text-[15px] font-semibold leading-tight text-(--color-ink)"
                                    )),
                                    text("Kibby and the Iced Loops").tw(tw!(
                                        "text-xs leading-snug text-(--color-ink)/65 truncate"
                                    )),
                                ],
                                tw!("flex-1 min-w-0 gap-0.5"),
                            ),
                            eq,
                            svg_tw(ico_star, tw!("w-[15px] h-[15px] fill-(--color-brand)")),
                        ],
                        tw!("w-full items-center gap-3"),
                    ),
                    box_tw(
                        box_tw(Space::new(), fill_st),
                        tw!("mt-[11px] w-full h-1 rounded-full bg-(--color-ink)/15 overflow-hidden"),
                    ),
                    row_tw(
                        vec![
                            text("1:48").tw(tw!("text-[11px] font-medium tabular-nums text-(--color-ink)/55")),
                            text("2:54").tw(tw!("text-[11px] font-medium tabular-nums text-(--color-ink)/55")),
                        ],
                        tw!("mt-0.5 w-full items-center justify-between"),
                    ),
                ],
                cn![
                    tw!("w-full p-5 rounded-3xl bg-(--color-card)/75 backdrop-blur-xl backdrop-saturate-150 shadow-[0_14px_32px_rgba(15,23,42,0.16)] scale-105 text-(--color-ink)"),
                    rim,
                ],
            );
            layers.push(box_tw(
                box_tw(card, tw!("w-[320px]")),
                tw!("absolute inset-0 flex items-center justify-center p-6"),
            ));
        }
        "landing-notif-deck" => {
            let mut deck_cards = Vec::new();
            for pos in [2usize, 1, 0] {
                let y = 58.0 + (pos as f32) * 16.0 + (phase.sin() * 12.0 * (pos as f32));
                let s = 1.0 - (pos as f32) * 0.055;
                let o = 1.0 - (pos as f32) * 0.14;
                let dyn_st = parse_classes(&format!(
                    "absolute left-0 right-0 top-[{y:.1}px] origin-top scale-[{s:.4}] opacity-[{o:.3}]"
                ))
                .unwrap();
                let card = col_tw(
                    vec![
                        text("Junco Mail").tw(tw!("text-xs font-semibold text-(--color-ink)")),
                        text("All four wgpu and tiny-skia suites are ready.")
                            .tw(tw!("text-[11px] text-(--color-ink)/65 truncate")),
                    ],
                    cn![
                        tw!("px-[13px] py-[10px] rounded-[15px] bg-(--color-card)/82 backdrop-blur-[20px] backdrop-saturate-150 shadow-[0_14px_30px_rgba(0,0,0,0.16)]"),
                        rim.clone(),
                        dyn_st,
                    ],
                );
                deck_cards.push(card);
            }
            layers.push(box_tw(
                stack_tw(deck_cards, tw!("w-full h-[244px]")),
                tw!("absolute inset-0 p-4 flex items-center justify-center"),
            ));
        }
        "landing-glass-pass" => {
            let rx = phase.sin() * 6.0;
            let ry = phase.cos() * 7.0;
            let tilt = parse_classes(&format!(
                "transform-3d rotate-x-[{rx:.2}deg] rotate-y-[{ry:.2}deg]"
            ))
            .unwrap();
            let card = col_tw(
                vec![
                    text("184 / 184")
                        .tw(tw!("text-2xl font-bold text-(--color-ink) tabular-nums")),
                    text("Tailwind v4 utilities verified")
                        .tw(tw!("text-xs text-(--color-ink)/65")),
                ],
                cn![
                    tw!("w-[340px] p-5 gap-3.5 rounded-3xl overflow-hidden bg-(--color-card)/72 backdrop-blur-[20px] backdrop-saturate-[160%] shadow-[0_18px_38px_rgba(0,0,0,0.16)]"),
                    rim,
                    tilt,
                ],
            );
            layers.push(box_tw(
                text("ISS . 0.3")
                    .tw(tw!("text-[46px] font-extrabold text-(--color-ink)/14")),
                tw!("absolute inset-0 flex items-center justify-center"),
            ));
            layers.push(box_tw(
                card,
                tw!("absolute inset-0 flex items-center justify-center p-4 perspective-[800px]"),
            ));
        }
        "landing-releases-panel" => {
            let panel = col_tw(
                vec![
                    row_tw(
                        vec![
                            text("Releases").tw(tw!("text-xl font-semibold text-(--color-ink)")),
                            box_tw(
                                text("3 ready").tw(tw!("text-sm font-semibold text-(--color-on-brand)")),
                                tw!("px-3 py-1 rounded-full bg-(--color-brand)"),
                            ),
                        ],
                        tw!("w-full flex items-center justify-between px-4 pt-3 pb-4"),
                    ),
                    col_tw(
                        vec![
                            text("iss 0.3.0").tw(tw!("text-sm font-medium text-(--color-ink)")),
                            text("iss-core 0.3.0").tw(tw!("text-sm font-medium text-(--color-ink)")),
                            text("iss-macros 0.3.0").tw(tw!("text-sm font-medium text-(--color-ink)")),
                        ],
                        tw!("w-full p-5 rounded-2xl bg-(--color-card) shadow-sm gap-2"),
                    ),
                ],
                cn![
                    tw!("w-[424px] p-2 rounded-3xl bg-(--color-card)/70 backdrop-blur-xl backdrop-saturate-150 shadow-2xl"),
                    rim,
                ],
            );
            layers.push(box_tw(
                panel,
                tw!("absolute inset-0 flex items-center justify-center p-4"),
            ));
        }
        _ => {
            let card = col_tw(
                vec![
                    text("Kibby").tw(tw!("text-[15px] font-semibold text-(--color-ink)")),
                    text("Three widgets changed in settings.rs. Want a second look before you ship?")
                        .tw(tw!("mt-3.5 text-sm leading-relaxed text-(--color-ink)/85")),
                ],
                cn![
                    tw!("w-[340px] p-6 rounded-3xl bg-(--color-card)/80 backdrop-blur-xl backdrop-saturate-150 text-(--color-ink) shadow-xl"),
                    rim,
                ],
            );
            layers.push(box_tw(
                card,
                tw!("absolute inset-0 flex items-center justify-center p-6"),
            ));
        }
    }

    let root = stack_tw(layers, tw!("w-full h-full overflow-hidden"));
    let themed = theme_provider(Arc::clone(&theme), root);
    if look.is_dark() {
        dark_scope(themed)
    } else {
        light_scope(themed)
    }
}

fn bench_iss_landing_wgpu(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    renderer: &mut WgpuRenderer,
    dpr: f32,
) {
    let demos = [
        ("landing-soft-static", 480u32, 320u32),
        ("landing-notif-deck", 480, 340),
        ("landing-glass-pass", 480, 320),
        ("landing-releases-panel", 480, 360),
        ("landing-kibby-review", 480, 320),
    ];
    let bg = Color::from_rgb8(0xDB, 0xE8, 0xF5);
    let mut clipboard = iced::advanced::clipboard::Null;

    for (id, w, h) in demos {
        let pw = ((w as f32) * dpr).round() as u32;
        let ph = ((h as f32) * dpr).round() as u32;
        let viewport = Viewport::with_physical_size(Size::new(pw, ph), dpr);
        let log_size = viewport.logical_size();
        let vp_rect = Rectangle::with_size(log_size);
        let limits = Limits::new(Size::ZERO, log_size);
        let (_tex, view) = make_target_texture(device, format, pw, ph);

        let mut tree: Option<Tree> = None;
        // Warmup 4 frames so device epoch is confirmed & caches warm
        for i in 0..4u32 {
            let mut elem = wgpu_landing_scene(id, LandingLook::Daylight, i);
            let mut t = match tree.take() {
                Some(mut t) => {
                    t.diff(&elem);
                    t
                }
                None => Tree::new(&elem),
            };
            let node = elem.as_widget_mut().layout(&mut t, renderer, &limits);
            let mut msgs = Vec::new();
            let mut shell = Shell::new(&mut msgs);
            elem.as_widget_mut().update(
                &mut t,
                &Event::Window(iced::window::Event::RedrawRequested(iced::time::Instant::now())),
                iced::advanced::Layout::new(&node),
                Cursor::Unavailable,
                renderer,
                &mut clipboard,
                &mut shell,
                &vp_rect,
            );
            renderer.reset(vp_rect);
            iss::with_render_scale(dpr, || {
                elem.as_widget().draw(
                    &t,
                    renderer,
                    &Theme::Light,
                    &renderer::Style::default(),
                    iced::advanced::Layout::new(&node),
                    Cursor::Unavailable,
                    &vp_rect,
                );
            });
            tree = Some(t);
            let idx = renderer.present(Some(bg), format, &view, &viewport);
            iss::end_text_frame();
            let _ = device.poll(wgpu::PollType::Wait {
                submission_index: Some(idx),
                timeout: None,
            });
        }

        gpu::reset_gpu_perf_stats();
        let n = 30u32;
        let mut cpu_us = 0u64;
        let mut draw_us = 0u64;
        let mut present_us = 0u64;
        let mut tot_us = 0u64;
        for i in 0..n {
            let t0 = Instant::now();
            let mut elem = wgpu_landing_scene(id, LandingLook::Daylight, i + 4);
            let mut t = tree.take().unwrap();
            t.diff(&elem);
            let node = elem.as_widget_mut().layout(&mut t, renderer, &limits);
            renderer.reset(vp_rect);
            let td = Instant::now();
            iss::with_render_scale(dpr, || {
                elem.as_widget().draw(
                    &t,
                    renderer,
                    &Theme::Light,
                    &renderer::Style::default(),
                    iced::advanced::Layout::new(&node),
                    Cursor::Unavailable,
                    &vp_rect,
                );
            });
            draw_us += td.elapsed().as_micros() as u64;
            tree = Some(t);
            let tp = Instant::now();
            let idx = renderer.present(Some(bg), format, &view, &viewport);
            iss::end_text_frame();
            present_us += tp.elapsed().as_micros() as u64;
            cpu_us += t0.elapsed().as_micros() as u64;
            let _ = device.poll(wgpu::PollType::Wait {
                submission_index: Some(idx),
                timeout: None,
            });
            tot_us += t0.elapsed().as_micros() as u64;
        }
        let gs = gpu::gpu_perf_stats();
        let d = f64::from(n);
        let cpu_ms = (cpu_us as f64 / d) / 1000.0;
        let tot_ms = (tot_us as f64 / d) / 1000.0;
        println!(
            "  {:<22} cpu={:6.2}ms ({:5.0} FPS) | gpu+wait={:6.2}ms ({:5.0} FPS) | draw={:4.0}us pres={:4.0}us | gpuPres={} shot={} hits={} miss={} upl={}",
            id,
            cpu_ms,
            1000.0 / cpu_ms.max(0.001),
            tot_ms,
            1000.0 / tot_ms.max(0.001),
            draw_us as f64 / d,
            present_us as f64 / d,
            gs.gpu_present_calls,
            gs.screenshot_calls,
            gs.subtree_cache_hits,
            gs.subtree_cache_misses,
            gs.gpu_upload_calls,
        );
    }
}

fn main() {
    ensure_pinned_fonts_loaded();
    let mut wgpu_ctx = make_wgpu_renderer();
    if wgpu_ctx.is_none() {
        println!("WARNING: No wgpu adapter available!");
    }

    for dpr in [1.0_f32, 2.0_f32] {
        println!("\n======================================================================");
        println!("DPR = {:.1}x", dpr);
        println!("======================================================================");

        println!("\n[1] RAW STOCK BASE ICED 0.14.0 (tiny-skia, ZERO ISS):");
        bench_raw_base_iced_skia(dpr);

        if let Some((ref dev, ref _q, fmt, ref mut wr)) = wgpu_ctx {
            println!("\n[2] RAW STOCK BASE ICED 0.14.0 (wgpu, ZERO ISS):");
            bench_raw_base_iced_wgpu(dev, fmt, wr, dpr);
        }

        println!("\n[3] ISS LANDING CARDS (PreviewApp / tiny-skia):");
        bench_iss_preview_app_skia(dpr);

        if let Some((ref dev, ref _q, fmt, ref mut wr)) = wgpu_ctx {
            println!("\n[4] ISS LANDING CARDS (native wgpu):");
            bench_iss_landing_wgpu(dev, fmt, wr, dpr);
        }
    }
}
