//! Section 7 Borders, Outlines, and Dividers (`#98..#105`).

mod border_image;
mod divider;
pub(crate) mod patterned;

pub(crate) use border_image::draw_border_image;
pub(crate) use divider::draw_divider_rect;

use iced::advanced::image as adv_image;
use iced::advanced::renderer;
use iced::border::Border;
use iced::widget::image as widget_image;
use iced::{Background, Color, Rectangle, Shadow};

use iss_core::{BorderStyle, BorderStyles, OutlineStyle, ResolvedCorners, ResolvedEllipticalCorners};

use crate::decorators::corners_to_radius;
use patterned::{
    draw_dashed_borders, draw_dotted_borders, draw_elliptical_solid_or_double_borders,
    draw_unified_per_side_borders,
};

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

/// Draws box borders supporting all 10 CSS `border-style` values per side (`solid`, `dashed`,
/// `dotted`, `double`, `groove`, `ridge`, `inset`, `outset`, `hidden`, `none`) with per-side
/// widths, per-side colors, diagonal 45-degree corner miters, and circular/elliptical corner radii.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_borders<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    widths: [f32; 4],
    colors: [Color; 4],
    eff_radius: ResolvedEllipticalCorners,
    styles: BorderStyles,
    viewport: &Rectangle,
) where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle>,
{
    if styles.is_all_none_or_hidden() {
        return;
    }
    if widths[0] <= 0.0 && widths[1] <= 0.0 && widths[2] <= 0.0 && widths[3] <= 0.0 {
        return;
    }
    if colors[0].a <= 0.0 && colors[1].a <= 0.0 && colors[2].a <= 0.0 && colors[3].a <= 0.0 {
        return;
    }

    let snapped = snap_rect(bounds);
    let clamped = eff_radius.clamp_for_size(snapped.width, snapped.height);
    let Some(style) = styles.uniform_style() else {
        draw_unified_per_side_borders(renderer, snapped, widths, colors, clamped, styles);
        return;
    };
    match style {
        BorderStyle::Solid => {
            if !clamped.fits_native_quad(snapped.width, snapped.height)
                || (!clamped.is_zero()
                    && (uniform_width(widths).is_none() || uniform_color(colors).is_none()))
            {
                draw_elliptical_solid_or_double_borders(
                    renderer, snapped, widths, colors, clamped, false,
                );
            } else {
                draw_solid_borders(
                    renderer,
                    snapped,
                    widths,
                    colors,
                    clamped.to_circular(),
                    viewport,
                );
            }
        }
        BorderStyle::Double => {
            if !clamped.fits_native_quad(snapped.width, snapped.height)
                || (!clamped.is_zero()
                    && (uniform_width(widths).is_none() || uniform_color(colors).is_none()))
            {
                draw_elliptical_solid_or_double_borders(
                    renderer, snapped, widths, colors, clamped, true,
                );
            } else {
                draw_double_borders(
                    renderer,
                    snapped,
                    widths,
                    colors,
                    clamped.to_circular(),
                    viewport,
                );
            }
        }
        BorderStyle::Dashed => draw_dashed_borders(renderer, snapped, widths, colors, clamped),
        BorderStyle::Dotted => draw_dotted_borders(renderer, snapped, widths, colors, clamped),
        BorderStyle::Groove | BorderStyle::Ridge | BorderStyle::Inset | BorderStyle::Outset => {
            draw_unified_per_side_borders(renderer, snapped, widths, colors, clamped, styles);
        }
        BorderStyle::None | BorderStyle::Hidden => {}
    }
}

/// Draws a CSS outline outside `bounds` expanded by `offset` (`outline-*` + `outline-offset-*`)
/// without affecting layout geometry.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_outline<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    border_radius: ResolvedEllipticalCorners,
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

    // Per CSS UI Level 4 §4.5 & Blink outline geometry:
    // First apply W3C §5.5 clamping to the element's border-box radii, then compute the
    // outline's outer corner radius as `max(0, r + offset + width)` whenever `r > 0`
    // (so negative offsets with `r + offset <= 0 < r + offset + width` keep a rounded outer
    // corner while sharpening the inner edge to 0), and W3C §5.5-clamp against `out_bounds`.
    let clamped_box = border_radius.clamp_for_size(bounds.width, bounds.height);
    let adjust_axis = |r: f32| -> f32 {
        if r > 0.0 {
            (r + offset + width).max(0.0)
        } else {
            0.0
        }
    };
    let out_radius = ResolvedEllipticalCorners::from_xy(
        clamped_box.rx.map(adjust_axis),
        clamped_box.ry.map(adjust_axis),
    )
    .clamp_for_size(out_bounds.width, out_bounds.height);

    draw_borders(
        renderer,
        out_bounds,
        [width; 4],
        [color; 4],
        out_radius,
        BorderStyles::uniform(border_style),
        viewport,
    );
}

fn draw_solid_borders<Renderer: iced::advanced::Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    widths: [f32; 4],
    colors: [Color; 4],
    eff_radius: ResolvedCorners,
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
    let [tl, tr, br_r, bl_r] = eff_radius.to_array();
    let has_any_radius = !eff_radius.is_zero();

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

    // Rounded box with per-side widths or per-side colors: partition all 4 sides cleanly along
    // pixel-snapped 45-degree inner-arc corner splits so every rounded corner arc is 100% intact
    // (including when adjacent sides share a color, e.g. Forced Colors or `border border-t-2`)
    // with zero gaps and zero double-blended overlap.
    let half_w = bounds.width * 0.5;
    let half_h = bounds.height * 0.5;
    let tl_e = tl.min(half_w).min(half_h).max(0.0);
    let tr_e = tr.min(half_w).min(half_h).max(0.0);
    let br_e = br_r.min(half_w).min(half_h).max(0.0);
    let bl_e = bl_r.min(half_w).min(half_h).max(0.0);

    let corner_split_y = |r: f32, bh: f32, bv: f32| -> f32 {
        if bh <= 0.0 {
            0.0
        } else if r > 0.0 {
            let diag = r * 0.292_893_22 + bh.max(bv) * 0.707_106_77;
            bh.max(diag).round().min(half_h)
        } else {
            bh.min(half_h)
        }
    };

    let top_l = corner_split_y(tl_e, bt, bl);
    let top_r = corner_split_y(tr_e, bt, br);
    let bot_l = corner_split_y(bl_e, bb, bl);
    let bot_r = corner_split_y(br_e, bb, br);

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
        if (top_l - top_r).abs() < 0.5 {
            draw_clipped_edge(
                renderer,
                Rectangle {
                    x: bounds.x,
                    y: bounds.y,
                    width: bounds.width,
                    height: top_l,
                },
                bt,
                ct,
            );
        } else {
            let mid_x = half_w.round();
            draw_clipped_edge(
                renderer,
                Rectangle {
                    x: bounds.x,
                    y: bounds.y,
                    width: mid_x,
                    height: top_l,
                },
                bt,
                ct,
            );
            draw_clipped_edge(
                renderer,
                Rectangle {
                    x: bounds.x + mid_x,
                    y: bounds.y,
                    width: (bounds.width - mid_x).max(0.0),
                    height: top_r,
                },
                bt,
                ct,
            );
        }
    }
    if bb > 0.0 {
        if (bot_l - bot_r).abs() < 0.5 {
            draw_clipped_edge(
                renderer,
                Rectangle {
                    x: bounds.x,
                    y: bounds.y + bounds.height - bot_l,
                    width: bounds.width,
                    height: bot_l,
                },
                bb,
                cb,
            );
        } else {
            let mid_x = half_w.round();
            draw_clipped_edge(
                renderer,
                Rectangle {
                    x: bounds.x,
                    y: bounds.y + bounds.height - bot_l,
                    width: mid_x,
                    height: bot_l,
                },
                bb,
                cb,
            );
            draw_clipped_edge(
                renderer,
                Rectangle {
                    x: bounds.x + mid_x,
                    y: bounds.y + bounds.height - bot_r,
                    width: (bounds.width - mid_x).max(0.0),
                    height: bot_r,
                },
                bb,
                cb,
            );
        }
    }
    if bl > 0.0 {
        let top_y = bounds.y + top_l;
        let bot_y = bounds.y + bounds.height - bot_l;
        let tl_cov = if bt > 0.0 && top_l >= bl - 0.5 { tl_e } else { 0.0 };
        let bl_cov = if bb > 0.0 && bot_l >= bl - 0.5 { bl_e } else { 0.0 };
        let clip_w = bl.max(tl_cov).max(bl_cov).ceil().min(half_w);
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
        let top_y = bounds.y + top_r;
        let bot_y = bounds.y + bounds.height - bot_r;
        let tr_cov = if bt > 0.0 && top_r >= br - 0.5 { tr_e } else { 0.0 };
        let br_cov = if bb > 0.0 && bot_r >= br - 0.5 { br_e } else { 0.0 };
        let clip_w = br.max(tr_cov).max(br_cov).ceil().min(half_w);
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
    eff_radius: ResolvedCorners,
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
    let inner_radius = eff_radius.inset_edges(inset[0], inset[1], inset[2], inset[3]);
    let inner_w = widths.map(|w| if w >= 3.0 { double_stripe_width(w) } else { 0.0 });
    draw_solid_borders(renderer, inner_bounds, inner_w, colors, inner_radius, viewport);
}
