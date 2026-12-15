//! Styled `divide-x` / `divide-y` separator painter (`divide-solid`, `divide-dashed`,
//! `divide-dotted`, `divide-double`) drawn directly inside [`crate::IssFlex`].

use iced::advanced::renderer;
use iced::border::Border;
use iced::{Background, Color, Rectangle, Shadow};

use iss_core::BorderStyle;

use super::patterned::{draw_h_dash_run, draw_v_dash_run};
use super::{double_stripe_width, snap_rect};

/// Paints a single `divide-x` / `divide-y` separator rect with `solid`, `dashed`, `dotted`,
/// or `double` styling. When `color` is `None`, resolves to CSS `currentColor` (`current_color`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_divider_rect<Renderer: iced::advanced::Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    thickness: f32,
    horizontal: bool,
    color: Option<Color>,
    current_color: Color,
    opacity: f32,
    style: BorderStyle,
) {
    let bounds = snap_rect(bounds);
    let mut draw_color = color.unwrap_or(current_color);
    if opacity < 0.999 {
        draw_color.a = (draw_color.a * opacity).clamp(0.0, 1.0);
    }
    if bounds.width <= 0.0 || bounds.height <= 0.0 || draw_color.a <= 0.0 {
        return;
    }
    match style {
        BorderStyle::None | BorderStyle::Hidden => {}
        BorderStyle::Solid
        | BorderStyle::Groove
        | BorderStyle::Ridge
        | BorderStyle::Inset
        | BorderStyle::Outset => {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Color(draw_color),
            );
        }
        BorderStyle::Double => {
            let bw = thickness;
            if bw < 3.0 {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: Border::default(),
                        shadow: Shadow::default(),
                        snap: false,
                    },
                    Background::Color(draw_color),
                );
            } else {
                let stripe = double_stripe_width(bw);
                if horizontal {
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
                            snap: false,
                        },
                        Background::Color(draw_color),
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
                            snap: false,
                        },
                        Background::Color(draw_color),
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
                            snap: false,
                        },
                        Background::Color(draw_color),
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
                            snap: false,
                        },
                        Background::Color(draw_color),
                    );
                }
            }
        }
        BorderStyle::Dashed => {
            if horizontal {
                draw_h_dash_run(
                    renderer,
                    bounds.x,
                    bounds.x + bounds.width,
                    bounds.y,
                    thickness,
                    draw_color,
                    false,
                );
            } else {
                draw_v_dash_run(
                    renderer,
                    bounds.x,
                    bounds.y,
                    bounds.y + bounds.height,
                    thickness,
                    draw_color,
                    false,
                );
            }
        }
        BorderStyle::Dotted => {
            if horizontal {
                draw_h_dash_run(
                    renderer,
                    bounds.x,
                    bounds.x + bounds.width,
                    bounds.y,
                    thickness,
                    draw_color,
                    true,
                );
            } else {
                draw_v_dash_run(
                    renderer,
                    bounds.x,
                    bounds.y,
                    bounds.y + bounds.height,
                    thickness,
                    draw_color,
                    true,
                );
            }
        }
    }
}
