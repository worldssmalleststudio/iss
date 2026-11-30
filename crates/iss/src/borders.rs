//! Modular border, divider, and CSS outline renderer for ISS (`Section 7: Borders #98..#105`).
//!
//! Renders purely via `iced::advanced::Renderer` (`fill_quad` + `with_layer`) with zero
//! per-frame heap allocations, supporting:
//! - `border-solid`, `border-dashed`, `border-dotted`, `border-double`, `border-hidden`, `border-none`
//! - Uniform & per-side border widths (`border-t/r/b/l/x/y/s/e-*`)
//! - Uniform & per-side border colors (`border-t/r/b/l/x/y/s/e-<color>`) on both square & rounded boxes
//! - Styled `divide-solid/dashed/dotted/double` separators ([`IssDivider`])
//! - Zero-layout-shift CSS outlines (`outline-*`, `outline-offset-*`, negative offsets, rounded radius expansion)

use std::cell::RefCell;
use std::f32::consts::{FRAC_PI_2, PI};

use iced::advanced::image as adv_image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::Tree;
use iced::advanced::Widget;
use iced::border::{Border, Radius};
use iced::widget::image as widget_image;
use iced::{mouse, Background, Color, Element, Length, Rectangle, Shadow, Size};

use iss_core::{BorderStyle, OutlineStyle};

use crate::decorators::corners_to_radius;

const MAX_BORDER_CACHE_ENTRIES: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
struct BorderRasterKey {
    w: u32,
    h: u32,
    bw_bits: u32,
    radii_bits: [u32; 4],
    rgba: [u8; 4],
    is_dotted: bool,
}

struct CachedBorderEntry {
    key: BorderRasterKey,
    handle: widget_image::Handle,
}

thread_local! {
    static BORDER_RASTER_CACHE: RefCell<Vec<CachedBorderEntry>> = const { RefCell::new(Vec::new()) };
}

#[inline]
fn colors_equal(a: Color, b: Color) -> bool {
    (a.r - b.r).abs() < 1e-4
        && (a.g - b.g).abs() < 1e-4
        && (a.b - b.b).abs() < 1e-4
        && (a.a - b.a).abs() < 1e-4
}

#[inline]
fn uniform_width(w: [f32; 4]) -> Option<f32> {
    if (w[0] - w[1]).abs() < 1e-4 && (w[1] - w[2]).abs() < 1e-4 && (w[2] - w[3]).abs() < 1e-4 {
        Some(w[0])
    } else {
        None
    }
}

#[inline]
fn uniform_color(c: [Color; 4]) -> Option<Color> {
    if colors_equal(c[0], c[1]) && colors_equal(c[1], c[2]) && colors_equal(c[2], c[3]) {
        Some(c[0])
    } else {
        None
    }
}

/// Blink/Chromium exact double-border stripe width (`3->1`, `4->1`, `5->2`, `6->2`, `8->3`).
#[inline]
fn double_stripe_width(bw: f32) -> f32 {
    ((bw + 1.0) / 3.0).floor().max(1.0)
}

#[inline]
fn snap_rect(r: Rectangle) -> Rectangle {
    let x0 = r.x.round();
    let y0 = r.y.round();
    let x1 = (r.x + r.width).round();
    let y1 = (r.y + r.height).round();
    Rectangle {
        x: x0,
        y: y0,
        width: (x1 - x0).max(0.0),
        height: (y1 - y0).max(0.0),
    }
}

/// Blink/Chromium exact dashed border lengths (`stroke_data.cc`):
/// `< 3px` uses `3w` dash / `2w` gap (`1->3/2`, `2->6/4`);
/// `>= 3px` uses `2w` dash / `1w` gap (`3->6/3`, `4->8/4`, `8->16/8`).
#[inline]
fn blink_dash_and_gap(thickness: f32) -> (f32, f32) {
    if thickness < 3.0 {
        ((thickness * 3.0).max(2.0), (thickness * 2.0).max(2.0))
    } else {
        (thickness * 2.0, thickness)
    }
}

/// Draws box borders (`solid`, `dashed`, `dotted`, `double`, `hidden`, `none`) with full support
/// for per-side widths, per-side colors, and per-corner border radii.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_borders<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    widths: [f32; 4],
    colors: [Color; 4],
    eff_radius: [f32; 4],
    style: BorderStyle,
    viewport: &Rectangle,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    if matches!(style, BorderStyle::None | BorderStyle::Hidden) {
        return;
    }
    if widths[0] <= 0.0 && widths[1] <= 0.0 && widths[2] <= 0.0 && widths[3] <= 0.0 {
        return;
    }
    if colors[0].a <= 0.0 && colors[1].a <= 0.0 && colors[2].a <= 0.0 && colors[3].a <= 0.0 {
        return;
    }

    let snapped = snap_rect(bounds);
    match style {
        BorderStyle::Solid => draw_solid_borders(renderer, snapped, widths, colors, eff_radius, viewport),
        BorderStyle::Double => draw_double_borders(renderer, snapped, widths, colors, eff_radius, viewport),
        BorderStyle::Dashed => draw_dashed_borders(renderer, snapped, widths, colors, eff_radius),
        BorderStyle::Dotted => draw_dotted_borders(renderer, snapped, widths, colors, eff_radius),
        BorderStyle::None | BorderStyle::Hidden => {}
    }
}

/// Draws a CSS outline outside `bounds` expanded by `offset` (`outline-*` + `outline-offset-*`)
/// without affecting layout geometry.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_outline<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    border_radius: [f32; 4],
    width: f32,
    style: OutlineStyle,
    color: Color,
    offset: f32,
    viewport: &Rectangle,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>, {
    if width <= 0.0 || color.a <= 0.0 {
        return;
    }
    let border_style = match style {
        OutlineStyle::Solid => BorderStyle::Solid,
        OutlineStyle::Dashed => BorderStyle::Dashed,
        OutlineStyle::Dotted => BorderStyle::Dotted,
        OutlineStyle::Double => BorderStyle::Double,
        OutlineStyle::None | OutlineStyle::Hidden => return,
    };

    let bounds = snap_rect(bounds);
    let expand = offset + width;
    let out_bounds = Rectangle {
        x: bounds.x - expand,
        y: bounds.y - expand,
        width: (bounds.width + expand * 2.0).max(0.0),
        height: (bounds.height + expand * 2.0).max(0.0),
    };
    if out_bounds.width <= 0.0 || out_bounds.height <= 0.0 {
        return;
    }

    let max_box_r = (bounds.width.min(bounds.height) * 0.5).max(0.0);
    let max_out_r = (out_bounds.width.min(out_bounds.height) * 0.5).max(0.0);
    let out_radius = border_radius.map(|r| {
        let eff = r.min(max_box_r);
        if eff > 0.0 {
            let inner = eff + offset;
            if inner > 0.0 {
                (inner + width).min(max_out_r)
            } else {
                0.0
            }
        } else {
            0.0
        }
    });

    draw_borders(
        renderer,
        out_bounds,
        [width; 4],
        [color; 4],
        out_radius,
        border_style,
        viewport,
    );
}

fn draw_solid_borders<Renderer: iced::advanced::Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    widths: [f32; 4],
    colors: [Color; 4],
    eff_radius: [f32; 4],
    viewport: &Rectangle,
) {
    if let (Some(bw), Some(col)) = (uniform_width(widths), uniform_color(colors)) {
        if bw > 0.0 && col.a > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border {
                        color: col,
                        width: bw,
                        radius: corners_to_radius(eff_radius),
                    },
                    shadow: Shadow::default(),
                },
                Background::Color(Color::TRANSPARENT),
            );
        }
        return;
    }

    let [bt, br, bb, bl] = widths;
    let [ct, cr, cb, cl] = colors;
    let [tl, tr, br_r, bl_r] = eff_radius;
    let has_any_radius = tl > 0.0 || tr > 0.0 || br_r > 0.0 || bl_r > 0.0;

    if !has_any_radius {
        // Crisp per-side solid edges with stepped 45-degree corner joins when adjacent colors differ.
        if bt > 0.0 && ct.a > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x: bounds.x, y: bounds.y, width: bounds.width, height: bt },
                    border: Border::default(),
                    shadow: Shadow::default(),
                },
                Background::Color(ct),
            );
        }
        if bb > 0.0 && cb.a > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: bounds.x,
                        y: bounds.y + bounds.height - bb,
                        width: bounds.width,
                        height: bb,
                    },
                    border: Border::default(),
                    shadow: Shadow::default(),
                },
                Background::Color(cb),
            );
        }
        if bl > 0.0 && cl.a > 0.0 {
            let y = bounds.y + bt;
            let h = (bounds.height - bt - bb).max(0.0);
            if h > 0.0 {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle { x: bounds.x, y, width: bl, height: h },
                        border: Border::default(),
                        shadow: Shadow::default(),
                    },
                    Background::Color(cl),
                );
            }
            // Miter corner pixels when top/bottom and left colors differ
            if bt > 1.0 && !colors_equal(ct, cl) {
                let steps = bt.min(bl).round() as i32;
                for i in 1..steps {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle {
                                x: bounds.x,
                                y: bounds.y + i as f32,
                                width: i as f32,
                                height: 1.0,
                            },
                            border: Border::default(),
                            shadow: Shadow::default(),
                        },
                        Background::Color(cl),
                    );
                }
            }
            if bb > 1.0 && !colors_equal(cb, cl) {
                let steps = bb.min(bl).round() as i32;
                for i in 1..steps {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle {
                                x: bounds.x,
                                y: bounds.y + bounds.height - 1.0 - i as f32,
                                width: i as f32,
                                height: 1.0,
                            },
                            border: Border::default(),
                            shadow: Shadow::default(),
                        },
                        Background::Color(cl),
                    );
                }
            }
        }
        if br > 0.0 && cr.a > 0.0 {
            let y = bounds.y + bt;
            let h = (bounds.height - bt - bb).max(0.0);
            if h > 0.0 {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: bounds.x + bounds.width - br,
                            y,
                            width: br,
                            height: h,
                        },
                        border: Border::default(),
                        shadow: Shadow::default(),
                    },
                    Background::Color(cr),
                );
            }
            if bt > 1.0 && !colors_equal(ct, cr) {
                let steps = bt.min(br).round() as i32;
                for i in 1..steps {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle {
                                x: bounds.x + bounds.width - i as f32,
                                y: bounds.y + i as f32,
                                width: i as f32,
                                height: 1.0,
                            },
                            border: Border::default(),
                            shadow: Shadow::default(),
                        },
                        Background::Color(cr),
                    );
                }
            }
            if bb > 1.0 && !colors_equal(cb, cr) {
                let steps = bb.min(br).round() as i32;
                for i in 1..steps {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle {
                                x: bounds.x + bounds.width - i as f32,
                                y: bounds.y + bounds.height - 1.0 - i as f32,
                                width: i as f32,
                                height: 1.0,
                            },
                            border: Border::default(),
                            shadow: Shadow::default(),
                        },
                        Background::Color(cr),
                    );
                }
            }
        }
        return;
    }

    // Rounded box with per-side widths or per-side colors: clip each side's region cleanly.
    let draw_clipped_edge = |renderer: &mut Renderer, clip_rect: Rectangle, bw: f32, col: Color| {
        if bw <= 0.0 || col.a <= 0.0 || clip_rect.width <= 0.0 || clip_rect.height <= 0.0 {
            return;
        }
        if let Some(clip) = clip_rect.intersection(viewport) {
            renderer.with_layer(clip, |renderer| {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: Border {
                            color: col,
                            width: bw,
                            radius: corners_to_radius(eff_radius),
                        },
                        shadow: Shadow::default(),
                    },
                    Background::Color(Color::TRANSPARENT),
                );
            });
        }
    };

    if bt > 0.0 {
        let clip_h = if !colors_equal(ct, cl) || !colors_equal(ct, cr) {
            bt.max(tl.min(bounds.height * 0.5).max(tr.min(bounds.height * 0.5)) * 0.5)
        } else {
            bt
        };
        draw_clipped_edge(
            renderer,
            Rectangle { x: bounds.x, y: bounds.y, width: bounds.width, height: clip_h },
            bt,
            ct,
        );
    }
    if bb > 0.0 {
        let clip_h = if !colors_equal(cb, cl) || !colors_equal(cb, cr) {
            bb.max(bl_r.min(bounds.height * 0.5).max(br_r.min(bounds.height * 0.5)) * 0.5)
        } else {
            bb
        };
        draw_clipped_edge(
            renderer,
            Rectangle {
                x: bounds.x,
                y: bounds.y + bounds.height - clip_h,
                width: bounds.width,
                height: clip_h,
            },
            bb,
            cb,
        );
    }
    if bl > 0.0 {
        let clip_w = if !colors_equal(cl, ct) || !colors_equal(cl, cb) {
            bl.max(tl.min(bounds.width * 0.5).max(bl_r.min(bounds.width * 0.5)) * 0.5)
        } else {
            bl
        };
        let top_y = if tl > 0.0 && colors_equal(cl, ct) {
            bounds.y
        } else if tl > 0.0 {
            bounds.y + (tl * 0.5).min(bounds.height * 0.5)
        } else {
            bounds.y + bt
        };
        let bot_y = if bl_r > 0.0 && colors_equal(cl, cb) {
            bounds.y + bounds.height
        } else if bl_r > 0.0 {
            bounds.y + bounds.height - (bl_r * 0.5).min(bounds.height * 0.5)
        } else {
            bounds.y + bounds.height - bb
        };
        draw_clipped_edge(
            renderer,
            Rectangle {
                x: bounds.x,
                y: top_y,
                width: clip_w,
                height: (bot_y - top_y).max(0.0),
            },
            bl,
            cl,
        );
    }
    if br > 0.0 {
        let clip_w = if !colors_equal(cr, ct) || !colors_equal(cr, cb) {
            br.max(tr.min(bounds.width * 0.5).max(br_r.min(bounds.width * 0.5)) * 0.5)
        } else {
            br
        };
        let top_y = if tr > 0.0 && colors_equal(cr, ct) {
            bounds.y
        } else if tr > 0.0 {
            bounds.y + (tr * 0.5).min(bounds.height * 0.5)
        } else {
            bounds.y + bt
        };
        let bot_y = if br_r > 0.0 && colors_equal(cr, cb) {
            bounds.y + bounds.height
        } else if br_r > 0.0 {
            bounds.y + bounds.height - (br_r * 0.5).min(bounds.height * 0.5)
        } else {
            bounds.y + bounds.height - bb
        };
        draw_clipped_edge(
            renderer,
            Rectangle {
                x: bounds.x + bounds.width - clip_w,
                y: top_y,
                width: clip_w,
                height: (bot_y - top_y).max(0.0),
            },
            br,
            cr,
        );
    }
}

fn draw_double_borders<Renderer: iced::advanced::Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    widths: [f32; 4],
    colors: [Color; 4],
    eff_radius: [f32; 4],
    viewport: &Rectangle,
) {
    let outer_w = widths.map(|w| if w >= 3.0 { double_stripe_width(w) } else { w });
    draw_solid_borders(renderer, bounds, outer_w, colors, eff_radius, viewport);

    let has_inner = widths.iter().any(|&w| w >= 3.0);
    if !has_inner {
        return;
    }

    let inset = [
        if widths[0] >= 3.0 { widths[0] - outer_w[0] } else { 0.0 },
        if widths[1] >= 3.0 { widths[1] - outer_w[1] } else { 0.0 },
        if widths[2] >= 3.0 { widths[2] - outer_w[2] } else { 0.0 },
        if widths[3] >= 3.0 { widths[3] - outer_w[3] } else { 0.0 },
    ];
    let inner_bounds = Rectangle {
        x: bounds.x + inset[3],
        y: bounds.y + inset[0],
        width: (bounds.width - inset[3] - inset[1]).max(0.0),
        height: (bounds.height - inset[0] - inset[2]).max(0.0),
    };
    if inner_bounds.width <= 0.0 || inner_bounds.height <= 0.0 {
        return;
    }
    let inner_radius = [
        (eff_radius[0] - inset[0].max(inset[3])).max(0.0),
        (eff_radius[1] - inset[0].max(inset[1])).max(0.0),
        (eff_radius[2] - inset[2].max(inset[1])).max(0.0),
        (eff_radius[3] - inset[2].max(inset[3])).max(0.0),
    ];
    let inner_w = widths.map(|w| if w >= 3.0 { double_stripe_width(w) } else { 0.0 });
    draw_solid_borders(renderer, inner_bounds, inner_w, colors, inner_radius, viewport);
}

#[inline]
fn draw_h_dash_run<Renderer: iced::advanced::Renderer>(
    renderer: &mut Renderer,
    x0: f32,
    x1: f32,
    y: f32,
    thickness: f32,
    color: Color,
    is_dotted: bool,
) {
    let len = x1 - x0;
    if len <= 0.0 || thickness <= 0.0 || color.a <= 0.0 {
        return;
    }
    if is_dotted {
        let dot = thickness;
        let step = (dot * 2.0).max(2.0);
        let r = if dot > 2.5 { Radius::from(dot * 0.5) } else { Radius::from(0.0) };
        let count = ((len + dot) / step).floor().max(1.0) as usize;
        let actual_step = if count > 1 {
            (len - dot) / (count - 1) as f32
        } else {
            step
        };
        for i in 0..count {
            let cx = (x0 + i as f32 * actual_step).round();
            let dw = dot.min(x1 - cx).max(0.0);
            if dw <= 0.0 {
                break;
            }
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x: cx, y: y.round(), width: dw, height: dot },
                    border: Border { color: Color::TRANSPARENT, width: 0.0, radius: r },
                    shadow: Shadow::default(),
                },
                Background::Color(color),
            );
        }
    } else {
        let (target_dash, target_gap) = blink_dash_and_gap(thickness);
        let period = target_dash + target_gap;
        let count = ((len + target_gap) / period).round().max(1.0) as usize;
        if count == 1 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x: x0.round(), y: y.round(), width: len.round(), height: thickness },
                    border: Border::default(),
                    shadow: Shadow::default(),
                },
                Background::Color(color),
            );
            return;
        }
        let gap = target_gap.min(len / (count as f32 * 2.0));
        let dash = ((len - gap * (count - 1) as f32) / count as f32).max(1.0);
        for i in 0..count {
            let cx = (x0 + i as f32 * (dash + gap)).round();
            let dw = dash.round().max(1.0).min((x1 - cx).max(0.0));
            if dw <= 0.0 {
                break;
            }
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x: cx, y: y.round(), width: dw, height: thickness },
                    border: Border::default(),
                    shadow: Shadow::default(),
                },
                Background::Color(color),
            );
        }
    }
}

#[inline]
fn draw_v_dash_run<Renderer: iced::advanced::Renderer>(
    renderer: &mut Renderer,
    x: f32,
    y0: f32,
    y1: f32,
    thickness: f32,
    color: Color,
    is_dotted: bool,
) {
    let len = y1 - y0;
    if len <= 0.0 || thickness <= 0.0 || color.a <= 0.0 {
        return;
    }
    if is_dotted {
        let dot = thickness;
        let step = (dot * 2.0).max(2.0);
        let r = if dot > 2.5 { Radius::from(dot * 0.5) } else { Radius::from(0.0) };
        let count = ((len + dot) / step).floor().max(1.0) as usize;
        let actual_step = if count > 1 {
            (len - dot) / (count - 1) as f32
        } else {
            step
        };
        for i in 0..count {
            let cy = (y0 + i as f32 * actual_step).round();
            let dh = dot.min(y1 - cy).max(0.0);
            if dh <= 0.0 {
                break;
            }
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x: x.round(), y: cy, width: dot, height: dh },
                    border: Border { color: Color::TRANSPARENT, width: 0.0, radius: r },
                    shadow: Shadow::default(),
                },
                Background::Color(color),
            );
        }
    } else {
        let (target_dash, target_gap) = blink_dash_and_gap(thickness);
        let period = target_dash + target_gap;
        let count = ((len + target_gap) / period).round().max(1.0) as usize;
        if count == 1 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x: x.round(), y: y0.round(), width: thickness, height: len.round() },
                    border: Border::default(),
                    shadow: Shadow::default(),
                },
                Background::Color(color),
            );
            return;
        }
        let gap = target_gap.min(len / (count as f32 * 2.0));
        let dash = ((len - gap * (count - 1) as f32) / count as f32).max(1.0);
        for i in 0..count {
            let cy = (y0 + i as f32 * (dash + gap)).round();
            let dh = dash.round().max(1.0).min((y1 - cy).max(0.0));
            if dh <= 0.0 {
                break;
            }
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x: x.round(), y: cy, width: thickness, height: dh },
                    border: Border::default(),
                    shadow: Shadow::default(),
                },
                Background::Color(color),
            );
        }
    }
}

/// Draws a dashed or dotted quarter-circle corner arc centered at `(cx, cy)` with centerline radius `r_mid`.
#[allow(clippy::too_many_arguments)]
fn draw_corner_arc_pattern<Renderer: iced::advanced::Renderer>(
    renderer: &mut Renderer,
    cx: f32,
    cy: f32,
    r_mid: f32,
    start_angle: f32,
    thickness: f32,
    color: Color,
    is_dotted: bool,
) {
    if r_mid <= 0.0 || thickness <= 0.0 || color.a <= 0.0 {
        return;
    }
    let arc_len = FRAC_PI_2 * r_mid;
    let stamp_r = if thickness > 2.5 {
        Radius::from(thickness * 0.5)
    } else {
        Radius::from(0.0)
    };
    let half_w = thickness * 0.5;

    if is_dotted {
        let step = (thickness * 2.0).max(2.0);
        let count = (arc_len / step).round().max(1.0) as usize;
        for i in 0..=count {
            let frac = i as f32 / count as f32;
            let ang = start_angle + frac * FRAC_PI_2;
            let px = (cx + r_mid * ang.cos() - half_w).round();
            let py = (cy + r_mid * ang.sin() - half_w).round();
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { x: px, y: py, width: thickness, height: thickness },
                    border: Border { color: Color::TRANSPARENT, width: 0.0, radius: stamp_r },
                    shadow: Shadow::default(),
                },
                Background::Color(color),
            );
        }
    } else {
        let (dash, gap) = blink_dash_and_gap(thickness);
        let period = dash + gap;
        let sample_step = (thickness * 0.45).clamp(0.5, 1.5);
        let total_samples = (arc_len / sample_step).ceil().max(1.0) as usize;
        for i in 0..=total_samples {
            let s = (i as f32 / total_samples as f32) * arc_len;
            if (s % period) <= dash {
                let ang = start_angle + (s / arc_len) * FRAC_PI_2;
                let px = (cx + r_mid * ang.cos() - half_w).round();
                let py = (cy + r_mid * ang.sin() - half_w).round();
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle { x: px, y: py, width: thickness, height: thickness },
                        border: Border { color: Color::TRANSPARENT, width: 0.0, radius: stamp_r },
                        shadow: Shadow::default(),
                    },
                    Background::Color(color),
                );
            }
        }
    }
}

fn draw_dashed_borders<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    widths: [f32; 4],
    colors: [Color; 4],
    eff_radius: [f32; 4],
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    draw_patterned_borders(renderer, bounds, widths, colors, eff_radius, false);
}

fn draw_dotted_borders<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    widths: [f32; 4],
    colors: [Color; 4],
    eff_radius: [f32; 4],
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    draw_patterned_borders(renderer, bounds, widths, colors, eff_radius, true);
}

#[inline]
fn sdf_rrect(px: f32, py: f32, w: f32, h: f32, radii: [f32; 4]) -> f32 {
    let hw = w * 0.5;
    let hh = h * 0.5;
    let dx = px - hw;
    let dy = py - hh;
    let r = if dx < 0.0 {
        if dy < 0.0 { radii[0] } else { radii[3] }
    } else if dy < 0.0 {
        radii[1]
    } else {
        radii[2]
    };
    let r = r.min(hw).min(hh).max(0.0);
    let qx = dx.abs() - (hw - r);
    let qy = dy.abs() - (hh - r);
    let outside = (qx.max(0.0) * qx.max(0.0) + qy.max(0.0) * qy.max(0.0)).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - r
}

fn get_or_rasterize_patterned_border(
    w: u32,
    h: u32,
    bw: f32,
    radii: [f32; 4],
    color: Color,
    is_dotted: bool,
) -> widget_image::Handle {
    let rgba = [
        (color.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    ];
    let key = BorderRasterKey {
        w,
        h,
        bw_bits: (bw * 16.0).round().to_bits(),
        radii_bits: radii.map(|r| (r * 16.0).round().to_bits()),
        rgba,
        is_dotted,
    };

    if let Some(hit) = BORDER_RASTER_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(pos) = cache.iter().position(|e| e.key == key) {
            let last = cache.len() - 1;
            if pos != last {
                cache[pos..].rotate_left(1);
            }
            return Some(cache[last].handle.clone());
        }
        None
    }) {
        return hit;
    }

    let wf = w as f32;
    let hf = h as f32;
    let max_r = (wf.min(hf) * 0.5).max(0.0);
    let [tl, tr, br_r, bl_r] = radii.map(|r| r.min(max_r).max(0.0));
    let inner_radii = [
        (tl - bw).max(0.0),
        (tr - bw).max(0.0),
        (br_r - bw).max(0.0),
        (bl_r - bw).max(0.0),
    ];

    // Centerline corner radii (for exact continuous perimeter arc length matching Skia SkDashPathEffect)
    let r_tl = (tl - bw * 0.5).max(0.0);
    let r_tr = (tr - bw * 0.5).max(0.0);
    let r_br = (br_r - bw * 0.5).max(0.0);
    let r_bl = (bl_r - bw * 0.5).max(0.0);

    let len_t = (wf - tl - tr).max(0.0);
    let arc_tr = FRAC_PI_2 * r_tr;
    let len_r = (hf - tr - br_r).max(0.0);
    let arc_br = FRAC_PI_2 * r_br;
    let len_b = (wf - br_r - bl_r).max(0.0);
    let arc_bl = FRAC_PI_2 * r_bl;
    let len_l = (hf - bl_r - tl).max(0.0);
    let arc_tl = FRAC_PI_2 * r_tl;

    let s1 = len_t;
    let s2 = s1 + arc_tr;
    let s3 = s2 + len_r;
    let s4 = s3 + arc_br;
    let s5 = s4 + len_b;
    let s6 = s5 + arc_bl;
    let s7 = s6 + len_l;
    let perim = (s7 + arc_tl).max(1.0);

    let (period, on_len) = if is_dotted {
        let dot = bw.max(1.0);
        (dot * 2.0, dot)
    } else {
        let (raw_dash, raw_gap) = blink_dash_and_gap(bw);
        if bw < 3.0 {
            // Blink uses exact unscaled 3w/2w periods on 1px/2px dashed strokes
            (raw_dash + raw_gap, raw_dash)
        } else {
            let raw_period = raw_dash + raw_gap;
            let n = (perim / raw_period).round().max(1.0);
            let p = perim / n;
            (p, p * (raw_dash / raw_period))
        }
    };

    let skip_x0 = (bw.max(tl).max(bl_r).ceil() as u32 + 1).min(w);
    let skip_x1 = w.saturating_sub(bw.max(tr).max(br_r).ceil() as u32 + 1);
    let skip_y0 = (bw.max(tl).max(tr).ceil() as u32 + 1).min(h);
    let skip_y1 = h.saturating_sub(bw.max(bl_r).max(br_r).ceil() as u32 + 1);

    let mut data = vec![0u8; (w as usize) * (h as usize) * 4];
    let iw = (wf - 2.0 * bw).max(0.0);
    let ih = (hf - 2.0 * bw).max(0.0);

    for py in 0..h {
        let y = py as f32 + 0.5;
        let row_in_middle = py >= skip_y0 && py < skip_y1 && skip_x0 < skip_x1;
        for px in 0..w {
            if row_in_middle && px >= skip_x0 && px < skip_x1 {
                continue;
            }
            let x = px as f32 + 0.5;
            let d_out = sdf_rrect(x, y, wf, hf, [tl, tr, br_r, bl_r]);
            if d_out > 0.75 {
                continue;
            }
            let d_in = if iw > 0.0 && ih > 0.0 {
                sdf_rrect(x - bw, y - bw, iw, ih, inner_radii)
            } else {
                10.0
            };
            if d_in < -0.75 {
                continue;
            }
            let ring_cov = (0.5 - d_out).clamp(0.0, 1.0) * (d_in + 0.5).clamp(0.0, 1.0);
            if ring_cov <= 0.001 {
                continue;
            }

            // Continuous clockwise arc-length parameter `s` starting at top-left tangent `(tl, bw/2)`
            let s = if x < tl && y < tl && r_tl > 0.0 {
                let ang = (y - tl).atan2(x - tl); // in [-PI, -PI/2]
                let t = (ang + PI).clamp(0.0, FRAC_PI_2);
                s7 + r_tl * t
            } else if x > wf - tr && y < tr && r_tr > 0.0 {
                let ang = (y - tr).atan2(x - (wf - tr)); // in [-PI/2, 0]
                let t = (ang + FRAC_PI_2).clamp(0.0, FRAC_PI_2);
                s1 + r_tr * t
            } else if x > wf - br_r && y > hf - br_r && r_br > 0.0 {
                let ang = (y - (hf - br_r)).atan2(x - (wf - br_r)); // in [0, PI/2]
                let t = ang.clamp(0.0, FRAC_PI_2);
                s3 + r_br * t
            } else if x < bl_r && y > hf - bl_r && r_bl > 0.0 {
                let ang = (y - (hf - bl_r)).atan2(x - bl_r); // in [PI/2, PI]
                let t = (ang - FRAC_PI_2).clamp(0.0, FRAC_PI_2);
                s5 + r_bl * t
            } else {
                // Closest straight side
                let dt = y;
                let dr = wf - x;
                let db = hf - y;
                let dl = x;
                if dt <= dr && dt <= db && dt <= dl {
                    (x - tl).clamp(0.0, len_t)
                } else if dr <= db && dr <= dl {
                    s2 + (y - tr).clamp(0.0, len_r)
                } else if db <= dl {
                    s4 + ((wf - br_r) - x).clamp(0.0, len_b)
                } else {
                    s6 + ((hf - bl_r) - y).clamp(0.0, len_l)
                }
            };

            let u = s.rem_euclid(period);
            let pat_cov = if is_dotted && bw > 2.5 {
                // Circular dot centered at u = on_len * 0.5 on centerline
                let du = u - on_len * 0.5;
                let d_mid = d_out + bw * 0.5;
                let dist = (du * du + d_mid * d_mid).sqrt();
                (bw * 0.5 + 0.5 - dist).clamp(0.0, 1.0)
            } else {
                let signed = if u <= on_len {
                    u.min(on_len - u)
                } else {
                    -((u - on_len).min(period - u))
                };
                (signed * 2.0 + 0.5).clamp(0.0, 1.0)
            };

            let alpha = (color.a * ring_cov * pat_cov).clamp(0.0, 1.0);
            if alpha > 0.001 {
                let idx = ((py as usize) * (w as usize) + (px as usize)) * 4;
                data[idx] = rgba[0];
                data[idx + 1] = rgba[1];
                data[idx + 2] = rgba[2];
                data[idx + 3] = (alpha * 255.0).round() as u8;
            }
        }
    }

    let handle = widget_image::Handle::from_rgba(w, h, data);
    BORDER_RASTER_CACHE.with(|cache| {
        let mut list = cache.borrow_mut();
        if list.len() >= MAX_BORDER_CACHE_ENTRIES {
            list.remove(0);
        }
        list.push(CachedBorderEntry {
            key,
            handle: handle.clone(),
        });
    });
    handle
}

fn draw_patterned_borders<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    widths: [f32; 4],
    colors: [Color; 4],
    eff_radius: [f32; 4],
    is_dotted: bool,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    let [bt, br, bb, bl] = widths;
    let [ct, cr, cb, cl] = colors;
    let max_r = (bounds.width.min(bounds.height) * 0.5).max(0.0);
    let [tl, tr, br_r, bl_r] = eff_radius.map(|r| r.min(max_r).max(0.0));
    let has_radius = tl > 0.0 || tr > 0.0 || br_r > 0.0 || bl_r > 0.0;

    // Continuous-perimeter SDF path for uniform rounded dashed/dotted borders (matches Chromium SkDashPathEffect)
    if let (Some(bw), Some(col)) = (uniform_width(widths), uniform_color(colors)) {
        if bw > 0.0 && col.a > 0.0 && (has_radius || col.a < 0.999) {
            let w = bounds.width.round().max(1.0) as u32;
            let h = bounds.height.round().max(1.0) as u32;
            let handle =
                get_or_rasterize_patterned_border(w, h, bw, [tl, tr, br_r, bl_r], col, is_dotted);
            renderer.draw_image(
                adv_image::Image::new(handle)
                    .filter_method(adv_image::FilterMethod::Nearest)
                    .snap(true),
                bounds,
            );
            return;
        }
    }

    // Top straight run
    if bt > 0.0 && ct.a > 0.0 {
        let x0 = bounds.x + tl;
        let x1 = bounds.x + bounds.width - tr;
        draw_h_dash_run(renderer, x0, x1, bounds.y, bt, ct, is_dotted);
    }
    // Bottom straight run
    if bb > 0.0 && cb.a > 0.0 {
        let x0 = bounds.x + bl_r;
        let x1 = bounds.x + bounds.width - br_r;
        draw_h_dash_run(
            renderer,
            x0,
            x1,
            bounds.y + bounds.height - bb,
            bb,
            cb,
            is_dotted,
        );
    }
    // Left straight run
    if bl > 0.0 && cl.a > 0.0 {
        let y0 = bounds.y + if tl > 0.0 { tl } else { bt };
        let y1 = bounds.y + bounds.height - if bl_r > 0.0 { bl_r } else { bb };
        draw_v_dash_run(renderer, bounds.x, y0, y1, bl, cl, is_dotted);
    }
    // Right straight run
    if br > 0.0 && cr.a > 0.0 {
        let y0 = bounds.y + if tr > 0.0 { tr } else { bt };
        let y1 = bounds.y + bounds.height - if br_r > 0.0 { br_r } else { bb };
        draw_v_dash_run(
            renderer,
            bounds.x + bounds.width - br,
            y0,
            y1,
            br,
            cr,
            is_dotted,
        );
    }

    // Rounded corner arcs (angles in screen space: 0 = +x, pi/2 = +y, pi = -x, 3pi/2 = -y)
    if tl > 0.0 && (bt > 0.0 || bl > 0.0) {
        let w = bt.max(bl);
        let c = if bt > 0.0 { ct } else { cl };
        let r_mid = (tl - w * 0.5).max(0.5);
        draw_corner_arc_pattern(
            renderer,
            bounds.x + tl,
            bounds.y + tl,
            r_mid,
            std::f32::consts::PI,
            w,
            c,
            is_dotted,
        );
    }
    if tr > 0.0 && (bt > 0.0 || br > 0.0) {
        let w = bt.max(br);
        let c = if bt > 0.0 { ct } else { cr };
        let r_mid = (tr - w * 0.5).max(0.5);
        draw_corner_arc_pattern(
            renderer,
            bounds.x + bounds.width - tr,
            bounds.y + tr,
            r_mid,
            3.0 * FRAC_PI_2,
            w,
            c,
            is_dotted,
        );
    }
    if br_r > 0.0 && (bb > 0.0 || br > 0.0) {
        let w = bb.max(br);
        let c = if bb > 0.0 { cb } else { cr };
        let r_mid = (br_r - w * 0.5).max(0.5);
        draw_corner_arc_pattern(
            renderer,
            bounds.x + bounds.width - br_r,
            bounds.y + bounds.height - br_r,
            r_mid,
            0.0,
            w,
            c,
            is_dotted,
        );
    }
    if bl_r > 0.0 && (bb > 0.0 || bl > 0.0) {
        let w = bb.max(bl);
        let c = if bb > 0.0 { cb } else { cl };
        let r_mid = (bl_r - w * 0.5).max(0.5);
        draw_corner_arc_pattern(
            renderer,
            bounds.x + bl_r,
            bounds.y + bounds.height - bl_r,
            r_mid,
            FRAC_PI_2,
            w,
            c,
            is_dotted,
        );
    }
}

/// Lightweight divider separator widget for `divide-x` / `divide-y` supporting
/// `divide-solid`, `divide-dashed`, `divide-dotted`, and `divide-double`.
pub(crate) struct IssDivider {
    width: Length,
    height: Length,
    thickness: f32,
    horizontal: bool,
    color: Color,
    style: BorderStyle,
}

impl IssDivider {
    pub(crate) fn new(
        width: Length,
        height: Length,
        thickness: f32,
        horizontal: bool,
        color: Color,
        style: BorderStyle,
    ) -> Self {
        Self {
            width,
            height,
            thickness,
            horizontal,
            color,
            style,
        }
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for IssDivider
where
    Renderer: iced::advanced::Renderer,
{
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let size = limits.resolve(self.width, self.height, Size::ZERO);
        layout::Node::new(size)
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = snap_rect(layout.bounds());
        if bounds.width <= 0.0 || bounds.height <= 0.0 || self.color.a <= 0.0 {
            return;
        }
        match self.style {
            BorderStyle::None | BorderStyle::Hidden => {}
            BorderStyle::Solid => {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: Border::default(),
                        shadow: Shadow::default(),
                    },
                    Background::Color(self.color),
                );
            }
            BorderStyle::Double => {
                let bw = self.thickness;
                if bw < 3.0 {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds,
                            border: Border::default(),
                            shadow: Shadow::default(),
                        },
                        Background::Color(self.color),
                    );
                } else {
                    let stripe = double_stripe_width(bw);
                    if self.horizontal {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle {
                                    x: bounds.x,
                                    y: bounds.y,
                                    width: bounds.width,
                                    height: stripe,
                                },
                                border: Border::default(),
                                shadow: Shadow::default(),
                            },
                            Background::Color(self.color),
                        );
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle {
                                    x: bounds.x,
                                    y: bounds.y + bounds.height - stripe,
                                    width: bounds.width,
                                    height: stripe,
                                },
                                border: Border::default(),
                                shadow: Shadow::default(),
                            },
                            Background::Color(self.color),
                        );
                    } else {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle {
                                    x: bounds.x,
                                    y: bounds.y,
                                    width: stripe,
                                    height: bounds.height,
                                },
                                border: Border::default(),
                                shadow: Shadow::default(),
                            },
                            Background::Color(self.color),
                        );
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: Rectangle {
                                    x: bounds.x + bounds.width - stripe,
                                    y: bounds.y,
                                    width: stripe,
                                    height: bounds.height,
                                },
                                border: Border::default(),
                                shadow: Shadow::default(),
                            },
                            Background::Color(self.color),
                        );
                    }
                }
            }
            BorderStyle::Dashed => {
                if self.horizontal {
                    draw_h_dash_run(
                        renderer,
                        bounds.x,
                        bounds.x + bounds.width,
                        bounds.y,
                        self.thickness,
                        self.color,
                        false,
                    );
                } else {
                    draw_v_dash_run(
                        renderer,
                        bounds.x,
                        bounds.y,
                        bounds.y + bounds.height,
                        self.thickness,
                        self.color,
                        false,
                    );
                }
            }
            BorderStyle::Dotted => {
                if self.horizontal {
                    draw_h_dash_run(
                        renderer,
                        bounds.x,
                        bounds.x + bounds.width,
                        bounds.y,
                        self.thickness,
                        self.color,
                        true,
                    );
                } else {
                    draw_v_dash_run(
                        renderer,
                        bounds.x,
                        bounds.y,
                        bounds.y + bounds.height,
                        self.thickness,
                        self.color,
                        true,
                    );
                }
            }
        }
    }
}

impl<'a, Message, Theme, Renderer> From<IssDivider> for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(d: IssDivider) -> Self {
        Element::new(d)
    }
}
