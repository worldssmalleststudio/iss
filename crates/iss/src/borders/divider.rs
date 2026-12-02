//! Styled `divide-x` / `divide-y` separator widget ([`IssDivider`]).

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::Tree;
use iced::advanced::Widget;
use iced::border::Border;
use iced::{mouse, Background, Color, Element, Length, Rectangle, Shadow, Size};

use iss_core::BorderStyle;

use super::{double_stripe_width, snap_rect};
use super::patterned::{draw_h_dash_run, draw_v_dash_run};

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
        &mut self,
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
                        snap: false,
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
                            snap: false,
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
                                snap: false,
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
                                snap: false,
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
                                snap: false,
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
                                snap: false,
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
