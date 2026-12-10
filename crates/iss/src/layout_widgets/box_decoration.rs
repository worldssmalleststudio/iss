//! Multi-line inline box decoration widget ([`IssBoxDecoration`]).

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::Tree;
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::border::Border;
use iced::{
    mouse, Background, Color, Element, Event, Length, Point, Rectangle, Shadow, Size, Vector,
};

use iss_core::{AuthoredCorners, BoxDecorationBreak, TextAlign};

use crate::decorators::corners_to_radius;

/// Multi-line inline box decoration widget implementing CSS `box-decoration-break: clone | slice`
/// (`box-decoration-clone` / `box-decoration-slice`).
///
/// Renders each wrapped/explicit line fragment with per-fragment padding, background, border,
/// and corner radii matching CSS inline fragment box decoration rules.
pub struct IssBoxDecoration<'a, Message, Theme, Renderer> {
    lines: Vec<Element<'a, Message, Theme, Renderer>>,
    mode: BoxDecorationBreak,
    padding: [f32; 4],       // [top, right, bottom, left]
    border_widths: [f32; 4], // [top, right, bottom, left]
    border_color: Color,
    border_radius: AuthoredCorners, // [tl, tr, br, bl]
    background: Option<Color>,
    shadow: Shadow,
    line_height: f32,
    content_height: f32,
    text_align: TextAlign,
    width: Length,
}

impl<'a, Message, Theme, Renderer> IssBoxDecoration<'a, Message, Theme, Renderer> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        lines: Vec<Element<'a, Message, Theme, Renderer>>,
        mode: BoxDecorationBreak,
        padding: [f32; 4],
        border_widths: [f32; 4],
        border_color: Color,
        border_radius: AuthoredCorners,
        background: Option<Color>,
        shadow: Shadow,
        line_height: f32,
        content_height: f32,
        text_align: TextAlign,
        width: Length,
    ) -> Self {
        Self {
            lines,
            mode,
            padding,
            border_widths,
            border_color,
            border_radius,
            background,
            shadow,
            line_height: line_height.max(1.0),
            content_height: content_height.max(1.0),
            text_align,
            width,
        }
    }

    /// Computes `(pad_left, pad_right, bw_left, bw_right, corner_radii)` for fragment `idx` of `total`.
    fn fragment_edges(&self, idx: usize, total: usize) -> (f32, f32, f32, f32, AuthoredCorners) {
        let [_pt, pr, _pb, pl] = self.padding;
        let [_bt, br, _bb, bl] = self.border_widths;
        let [tl, tr, br_r, bl_r] = self.border_radius.as_authored_raw();

        if self.mode == BoxDecorationBreak::Clone || total <= 1 {
            return (pl, pr, bl, br, self.border_radius);
        }

        let is_first = idx == 0;
        let is_last = idx + 1 == total;
        let eff_pl = if is_first { pl } else { 0.0 };
        let eff_pr = if is_last { pr } else { 0.0 };
        let eff_bl = if is_first { bl } else { 0.0 };
        let eff_br = if is_last { br } else { 0.0 };
        let eff_rad = AuthoredCorners::from_raw_authored([
            if is_first { tl } else { 0.0 },
            if is_last { tr } else { 0.0 },
            if is_last { br_r } else { 0.0 },
            if is_first { bl_r } else { 0.0 },
        ]);
        (eff_pl, eff_pr, eff_bl, eff_br, eff_rad)
    }

    fn draw_fragment_box(
        &self,
        renderer: &mut Renderer,
        bounds: Rectangle,
        bw: [f32; 4],
        radius: AuthoredCorners,
        viewport: &Rectangle,
    ) where
        Renderer: iced::advanced::Renderer,
    {
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return;
        }
        let radius = radius.resolve(bounds.width, bounds.height);
        let [bt, br, bb, bl] = bw;
        let uniform = (bt - br).abs() < 1e-4 && (br - bb).abs() < 1e-4 && (bb - bl).abs() < 1e-4;
        let has_shadow = self.shadow.color.a > 0.0;

        if uniform {
            if self.background.is_some() || (bt > 0.0 && self.border_color.a > 0.0) || has_shadow {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: Border {
                            color: if bt > 0.0 {
                                self.border_color
                            } else {
                                Color::TRANSPARENT
                            },
                            width: bt,
                            radius: corners_to_radius(radius),
                        },
                        shadow: self.shadow,
                        snap: false,
                    },
                    self.background
                        .map(Background::Color)
                        .unwrap_or(Background::Color(Color::TRANSPARENT)),
                );
            }
            return;
        }

        // Non-uniform borders (e.g. `box-decoration-slice` with `border`):
        // 1. Paint background + shadow in the base layer so it always sits behind text.
        if self.background.is_some() || has_shadow {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: corners_to_radius(radius),
                    },
                    shadow: self.shadow,
                    snap: false,
                },
                self.background
                    .map(Background::Color)
                    .unwrap_or(Background::Color(Color::TRANSPARENT)),
            );
        }

        if self.border_color.a <= 0.0 {
            return;
        }

        // 2. Paint transparent-interior border clipped to `bounds`, expanding absent sides
        // outward so present sides and rounded corner arcs draw as one unbroken border path
        // without ever dimming the interior text.
        let max_bw = bt.max(br).max(bb).max(bl);
        let all_present_equal = [bt, br, bb, bl]
            .iter()
            .filter(|&&w| w > 0.0)
            .all(|&w| (w - max_bw).abs() < 1e-4);

        if all_present_equal && max_bw > 0.0 {
            let pad_l = if bl <= 0.0 { max_bw } else { 0.0 };
            let pad_r = if br <= 0.0 { max_bw } else { 0.0 };
            let pad_t = if bt <= 0.0 { max_bw } else { 0.0 };
            let pad_b = if bb <= 0.0 { max_bw } else { 0.0 };
            let expanded = Rectangle {
                x: bounds.x - pad_l,
                y: bounds.y - pad_t,
                width: bounds.width + pad_l + pad_r,
                height: bounds.height + pad_t + pad_b,
            };
            if let Some(clip) = bounds.intersection(viewport) {
                renderer.with_layer(clip, |renderer| {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: expanded,
                            border: Border {
                                color: self.border_color,
                                width: max_bw,
                                radius: corners_to_radius(radius),
                            },
                            shadow: Shadow::default(),
                            snap: false,
                        },
                        Background::Color(Color::TRANSPARENT),
                    );
                });
            }
            return;
        }

        if bt > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: bounds.x,
                        y: bounds.y,
                        width: bounds.width,
                        height: bt,
                    },
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Color(self.border_color),
            );
        }
        if bb > 0.0 {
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
                Background::Color(self.border_color),
            );
        }
        if bl > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: bounds.x,
                        y: bounds.y + bt,
                        width: bl,
                        height: (bounds.height - bt - bb).max(0.0),
                    },
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Color(self.border_color),
            );
        }
        if br > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: bounds.x + bounds.width - br,
                        y: bounds.y + bt,
                        width: br,
                        height: (bounds.height - bt - bb).max(0.0),
                    },
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: false,
                },
                Background::Color(self.border_color),
            );
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssBoxDecoration<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn children(&self) -> Vec<Tree> {
        self.lines.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.lines);
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let total = self.lines.len();
        if total == 0 {
            let size = limits.resolve(self.width, Length::Shrink, Size::ZERO);
            return layout::Node::new(size);
        }

        let loose = layout::Limits::new(Size::ZERO, Size::new(limits.max().width, self.line_height));
        let mut raw_nodes: Vec<layout::Node> = Vec::with_capacity(total);
        let mut frag_widths: Vec<f32> = Vec::with_capacity(total);
        let mut max_w: f32 = 0.0;

        for i in 0..total {
            let node = self.lines[i]
                .as_widget_mut()
                .layout(&mut tree.children[i], renderer, &loose);
            let (pl, pr, bl, br, _) = self.fragment_edges(i, total);
            let fw = bl + pl + node.size().width + pr + br;
            max_w = max_w.max(fw);
            frag_widths.push(fw);
            raw_nodes.push(node);
        }

        let total_h = (total as f32) * self.line_height;
        let resolved = limits.resolve(self.width, Length::Shrink, Size::new(max_w, total_h));

        let mut positioned: Vec<layout::Node> = Vec::with_capacity(total);
        for (i, node) in raw_nodes.into_iter().enumerate() {
            let (pl, _pr, bl, _br, _) = self.fragment_edges(i, total);
            let fw = frag_widths[i];
            let box_x = match self.text_align {
                TextAlign::Left | TextAlign::Start | TextAlign::Justify => 0.0,
                TextAlign::Center => ((resolved.width - fw) * 0.5).round().max(0.0),
                TextAlign::Right | TextAlign::End => (resolved.width - fw).round().max(0.0),
            };
            let y = (i as f32) * self.line_height;
            positioned.push(node.move_to(Point::new(box_x + bl + pl, y)));
        }

        layout::Node::with_children(resolved, positioned)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.traverse(&mut |operation| {
            for ((child, child_tree), child_layout) in self
                .lines
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                child
                    .as_widget_mut()
                    .operate(child_tree, child_layout, renderer, operation);
            }
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        for ((child, child_tree), child_layout) in self
            .lines
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child.as_widget_mut().update(
                child_tree,
                event,
                child_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let total = self.lines.len();
        let [pt, _pr, pb, _pl] = self.padding;
        let [bt, _br, bb, _bl] = self.border_widths;
        let deco_h = self.content_height + pt + pb + bt + bb;
        let content_offset_y = ((self.line_height - self.content_height) * 0.5).floor();
        let deco_offset_y = content_offset_y - pt - bt;

        for (i, ((child, child_tree), child_layout)) in self
            .lines
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .enumerate()
        {
            let (pl, pr, bl, br, rad) = self.fragment_edges(i, total);
            let tb = child_layout.bounds();
            let frag_bounds = Rectangle {
                x: (tb.x - bl - pl).round(),
                y: (tb.y + deco_offset_y).round(),
                width: (bl + pl + tb.width + pr + br).round(),
                height: deco_h.round(),
            };
            self.draw_fragment_box(renderer, frag_bounds, [bt, br, bb, bl], rad, viewport);
            child.as_widget().draw(
                child_tree,
                renderer,
                theme,
                style,
                child_layout,
                cursor,
                viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        for ((child, child_tree), child_layout) in self
            .lines
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
        {
            let interaction = child.as_widget().mouse_interaction(
                child_tree,
                child_layout,
                cursor,
                viewport,
                renderer,
            );
            if interaction != mouse::Interaction::None {
                return interaction;
            }
        }
        mouse::Interaction::None
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(&mut self.lines, tree, layout, renderer, viewport, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<IssBoxDecoration<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(deco: IssBoxDecoration<'a, Message, Theme, Renderer>) -> Self {
        Element::new(deco)
    }
}
