//! Section 7 Borders, Outlines, and Dividers (`#98..#105`).

mod divider;
mod patterned;

pub(crate) use divider::IssDivider;

use iced::advanced::image as adv_image;
use iced::advanced::renderer;
use iced::border::Border;
use iced::widget::image as widget_image;
use iced::{Background, Color, Rectangle, Shadow};

use iss_core::{BorderStyle, OutlineStyle};

use crate::decorators::corners_to_radius;
use patterned::{draw_dashed_borders, draw_dotted_borders};

pub(super) fn colors_equal(a: Color, b: Color) -> bool {
    (a.r - b.r).abs() < 1e-4
        && (a.g - b.g).abs() < 1e-4
        && (a.b - b.b).abs() < 1e-4
        && (a.a - b.a).abs() < 1e-4
}

#[inline]
pub(super) fn uniform_width(w: [f32; 4]) -> Option<f32> {
    if (w[0] - w[1]).abs() < 1e-4 && (w[1] - w[2]).abs() < 1e-4 && (w[2] - w[3]).abs() < 1e-4 {
        Some(w[0])
    } else {
        None
    }
}

#[inline]
pub(super) fn uniform_color(c: [Color; 4]) -> Option<Color> {
    if colors_equal(c[0], c[1]) && colors_equal(c[1], c[2]) && colors_equal(c[2], c[3]) {
        Some(c[0])
    } else {
        None
    }
}

/// Blink/Chromium exact double-border stripe width (`3->1`, `4->1`, `5->2`, `6->2`, `8->3`).
#[inline]
pub(super) fn double_stripe_width(bw: f32) -> f32 {
    ((bw + 1.0) / 3.0).floor().max(1.0)
}

#[inline]
pub(super) fn snap_rect(r: Rectangle) -> Rectangle {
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
pub(super) fn blink_dash_and_gap(thickness: f32) -> (f32, f32) {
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
                    snap: false,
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
                    snap: false,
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
                    snap: false,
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
                        snap: false,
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
                            snap: false,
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
                            snap: false,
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
                        snap: false,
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
                            snap: false,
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
                            snap: false,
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
                        snap: false,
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
        let clip_w = if (bt > 0.0 && !colors_equal(cl, ct)) || (bb > 0.0 && !colors_equal(cl, cb)) {
            bl.max(tl.min(bounds.width * 0.5).max(bl_r.min(bounds.width * 0.5)) * 0.5)
        } else {
            bl
        };
        let top_y = if tl > 0.0 && (bt <= 0.0 || colors_equal(cl, ct)) {
            bounds.y
        } else if tl > 0.0 {
            bounds.y + (tl * 0.5).min(bounds.height * 0.5)
        } else {
            bounds.y + bt
        };
        let bot_y = if bl_r > 0.0 && (bb <= 0.0 || colors_equal(cl, cb)) {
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
        let clip_w = if (bt > 0.0 && !colors_equal(cr, ct)) || (bb > 0.0 && !colors_equal(cr, cb)) {
            br.max(tr.min(bounds.width * 0.5).max(br_r.min(bounds.width * 0.5)) * 0.5)
        } else {
            br
        };
        let top_y = if tr > 0.0 && (bt <= 0.0 || colors_equal(cr, ct)) {
            bounds.y
        } else if tr > 0.0 {
            bounds.y + (tr * 0.5).min(bounds.height * 0.5)
        } else {
            bounds.y + bt
        };
        let bot_y = if br_r > 0.0 && (bb <= 0.0 || colors_equal(cr, cb)) {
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
