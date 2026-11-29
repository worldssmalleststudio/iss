//! Low-level zero-overhead Iced widget wrappers for:
//! - True rounded `overflow-hidden` clipping ([`IssRoundedClip`] + [`IssSurface`])
//! - Per-side borders (`border-t/r/b/l`) with zero layout shift
//! - CSS-exact rectangular clipping ([`IssClip`])
//! - Outer rings (`ring`, `ring-1`, `ring-2`, `ring-<color>`) ([`IssRing`])
//! - Integer-snapped alignment ([`IssAlignSnap`])
//! - Relative/Absolute overlay stacking (`relative`, `absolute`, `inset-0`, `top/right/bottom/left-*`, `z-*`) ([`IssStack`], [`IssPositioned`])

use std::cell::{Cell, RefCell};

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::border::{Border, Radius};
use iced::{
    event, mouse, Background, Color, Element, Event, Length, Padding, Point, Rectangle, Shadow,
    Size, Vector,
};
use iss_core::{IssOffset, ZIndex};

// Active z-index paint pass for CSS stacking contexts (`isolation: isolate` vs `isolation: auto`).
thread_local! {
    static ACTIVE_Z_PASS: Cell<Option<i16>> = const { Cell::new(None) };
}

#[inline]
fn current_z_pass() -> Option<i16> {
    ACTIVE_Z_PASS.with(Cell::get)
}

struct ZPassGuard {
    prev: Option<i16>,
}

impl ZPassGuard {
    #[inline]
    fn set(next: Option<i16>) -> Self {
        let prev = ACTIVE_Z_PASS.with(|cell| {
            let old = cell.get();
            cell.set(next);
            old
        });
        Self { prev }
    }
}

impl Drop for ZPassGuard {
    fn drop(&mut self) {
        ACTIVE_Z_PASS.with(|cell| cell.set(self.prev));
    }
}

/// Tree metadata for stacking context containers (`IssStack` and `IssIsolate`).
#[derive(Debug, Clone, Copy)]
struct StackState {
    isolated: bool,
}

fn collect_escaping_z_layers(tree: &Tree, out: &mut Vec<i16>) {
    let pos_tag = tree::Tag::of::<PositionedState>();
    let stack_tag = tree::Tag::of::<StackState>();
    if tree.tag == pos_tag {
        let st = *tree.state.downcast_ref::<PositionedState>();
        if st.z_explicit {
            out.push(st.z_index);
            return;
        }
    } else if tree.tag == stack_tag {
        let st = *tree.state.downcast_ref::<StackState>();
        if st.isolated {
            return;
        }
    }
    for child in &tree.children {
        collect_escaping_z_layers(child, out);
    }
}

fn subtree_has_escaping_z(tree: &Tree, target_z: i16) -> bool {
    let pos_tag = tree::Tag::of::<PositionedState>();
    let stack_tag = tree::Tag::of::<StackState>();
    if tree.tag == pos_tag {
        let st = *tree.state.downcast_ref::<PositionedState>();
        if st.z_explicit {
            return st.z_index == target_z;
        }
    } else if tree.tag == stack_tag {
        let st = *tree.state.downcast_ref::<StackState>();
        if st.isolated {
            return false;
        }
    }
    tree.children
        .iter()
        .any(|child| subtree_has_escaping_z(child, target_z))
}

/// Active rounded clipping ancestor pushed onto the synchronous render-thread stack
/// during [`IssSurface::draw`] / [`IssRoundedClip::draw`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct RoundedClipRect {
    pub bounds: Rectangle,
    pub radius: [f32; 4],
}

thread_local! {
    static ROUNDED_CLIP_STACK: RefCell<Vec<RoundedClipRect>> = const { RefCell::new(Vec::new()) };
}

struct RoundedClipGuard;

impl RoundedClipGuard {
    fn push(rect: RoundedClipRect) -> Self {
        ROUNDED_CLIP_STACK.with(|stack| stack.borrow_mut().push(rect));
        Self
    }
}

impl Drop for RoundedClipGuard {
    fn drop(&mut self) {
        ROUNDED_CLIP_STACK.with(|stack| {
            stack.borrow_mut().pop();
        });
    }
}

/// Converts `[top_left, top_right, bottom_right, bottom_left]` into an Iced [`Radius`].
#[inline]
pub(crate) fn corners_to_radius(r: [f32; 4]) -> Radius {
    Radius {
        top_left: r[0],
        top_right: r[1],
        bottom_right: r[2],
        bottom_left: r[3],
    }
}

/// Clamps a child quad's corner radii against all enclosing `overflow-hidden` rounded ancestors
/// so flush edge children cannot poke square corners outside a parent's rounded arc.
fn clamp_radii_to_clip_stack(bounds: Rectangle, base: [f32; 4]) -> [f32; 4] {
    ROUNDED_CLIP_STACK.with(|stack| {
        let stack = stack.borrow();
        if stack.is_empty() {
            return base;
        }
        let mut out = base;
        for clip in stack.iter() {
            let [ctl, ctr, cbr, cbl] = clip.radius;
            let clip_r = clip.bounds.x + clip.bounds.width;
            let clip_b = clip.bounds.y + clip.bounds.height;
            let box_r = bounds.x + bounds.width;
            let box_b = bounds.y + bounds.height;

            // Only clamp a corner when the child actually ends within the clip's corner region
            let fits_l = bounds.x >= clip.bounds.x - 0.5;
            let fits_t = bounds.y >= clip.bounds.y - 0.5;
            let fits_r = box_r <= clip_r + 0.5;
            let fits_b = box_b <= clip_b + 0.5;

            let dx_l = (bounds.x - clip.bounds.x).max(0.0);
            let dy_t = (bounds.y - clip.bounds.y).max(0.0);
            let dx_r = (clip_r - box_r).max(0.0);
            let dy_b = (clip_b - box_b).max(0.0);

            if ctl > 0.0 && fits_l && fits_t && dx_l < ctl && dy_t < ctl {
                let inset = dx_l.max(dy_t);
                out[0] = out[0].max((ctl - inset).max(0.0));
            }
            if ctr > 0.0 && fits_r && fits_t && dx_r < ctr && dy_t < ctr {
                let inset = dx_r.max(dy_t);
                out[1] = out[1].max((ctr - inset).max(0.0));
            }
            if cbr > 0.0 && fits_r && fits_b && dx_r < cbr && dy_b < cbr {
                let inset = dx_r.max(dy_b);
                out[2] = out[2].max((cbr - inset).max(0.0));
            }
            if cbl > 0.0 && fits_l && fits_b && dx_l < cbl && dy_b < cbl {
                let inset = dx_l.max(dy_b);
                out[3] = out[3].max((cbl - inset).max(0.0));
            }
        }
        out
    })
}

/// Core ISS styled container widget supporting:
/// - Uniform and per-side borders (`border-t/r/b/l`) with zero layout shift
/// - Per-corner border radii (`[top_left, top_right, bottom_right, bottom_left]`)
/// - True rounded `overflow-hidden` corner clipping for flush children
/// - Inherited `text_color` and CSS `box-shadow`
pub(crate) struct IssSurface<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    padding: Padding,
    width: Length,
    height: Length,
    max_width: f32,
    max_height: f32,
    background: Option<Color>,
    border_widths: [f32; 4],
    border_color: Color,
    border_radius: [f32; 4],
    shadow: Shadow,
    text_color: Option<Color>,
    clip_x: bool,
    clip_y: bool,
    clip_rounded: bool,
    allow_overflow_x: bool,
    allow_overflow_y: bool,
}

impl<'a, Message, Theme, Renderer> IssSurface<'a, Message, Theme, Renderer> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        content: Element<'a, Message, Theme, Renderer>,
        padding: Padding,
        width: Length,
        height: Length,
        max_width: f32,
        max_height: f32,
        background: Option<Color>,
        border_widths: [f32; 4],
        border_color: Color,
        border_radius: [f32; 4],
        shadow: Shadow,
        text_color: Option<Color>,
        clip_x: bool,
        clip_y: bool,
        clip_rounded: bool,
        allow_overflow_x: bool,
        allow_overflow_y: bool,
    ) -> Self {
        Self {
            content,
            padding,
            width,
            height,
            max_width,
            max_height,
            background,
            border_widths,
            border_color,
            border_radius,
            shadow,
            text_color,
            clip_x,
            clip_y,
            clip_rounded,
            allow_overflow_x,
            allow_overflow_y,
        }
    }

    fn axis_clip_bounds(&self, bounds: Rectangle, viewport: &Rectangle) -> Option<Rectangle> {
        let clip_rect = Rectangle {
            x: if self.clip_x { bounds.x } else { viewport.x },
            y: if self.clip_y { bounds.y } else { viewport.y },
            width: if self.clip_x {
                bounds.width
            } else {
                viewport.width
            },
            height: if self.clip_y {
                bounds.height
            } else {
                viewport.height
            },
        };
        clip_rect.intersection(viewport)
    }

    fn uniform_border_width(&self) -> Option<f32> {
        let [t, r, b, l] = self.border_widths;
        if (t - r).abs() < 1e-4 && (r - b).abs() < 1e-4 && (b - l).abs() < 1e-4 {
            Some(t)
        } else {
            None
        }
    }

    fn draw_per_side_borders(
        &self,
        renderer: &mut Renderer,
        bounds: Rectangle,
        eff_radius: [f32; 4],
        viewport: &Rectangle,
    ) where
        Renderer: iced::advanced::Renderer,
    {
        if self.border_color.a <= 0.0 {
            return;
        }
        let [bt, br, bb, bl] = self.border_widths;
        let [tl, tr, br_r, bl_r] = eff_radius;

        let draw_edge = |renderer: &mut Renderer, rect: Rectangle, is_rounded: bool, bw: f32| {
            if rect.width <= 0.0 || rect.height <= 0.0 {
                return;
            }
            if is_rounded {
                if let Some(clip) = rect.intersection(viewport) {
                    renderer.with_layer(clip, |renderer| {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds,
                                border: Border {
                                    color: self.border_color,
                                    width: bw,
                                    radius: corners_to_radius(eff_radius),
                                },
                                shadow: Shadow::default(),
                            },
                            Background::Color(Color::TRANSPARENT),
                        );
                    });
                }
            } else {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: rect,
                        border: Border::default(),
                        shadow: Shadow::default(),
                    },
                    Background::Color(self.border_color),
                );
            }
        };

        if bt > 0.0 {
            let rect = Rectangle {
                x: bounds.x,
                y: bounds.y,
                width: bounds.width,
                height: bt,
            };
            draw_edge(renderer, rect, tl > 0.0 || tr > 0.0, bt);
        }
        if bb > 0.0 {
            let rect = Rectangle {
                x: bounds.x,
                y: bounds.y + bounds.height - bb,
                width: bounds.width,
                height: bb,
            };
            draw_edge(renderer, rect, bl_r > 0.0 || br_r > 0.0, bb);
        }
        if bl > 0.0 {
            let y = if tl > 0.0 { bounds.y } else { bounds.y + bt };
            let h = if tl > 0.0 || bl_r > 0.0 {
                bounds.height
            } else {
                (bounds.height - bt - bb).max(0.0)
            };
            let rect = Rectangle {
                x: bounds.x,
                y,
                width: bl,
                height: h,
            };
            draw_edge(renderer, rect, tl > 0.0 || bl_r > 0.0, bl);
        }
        if br > 0.0 {
            let y = if tr > 0.0 { bounds.y } else { bounds.y + bt };
            let h = if tr > 0.0 || br_r > 0.0 {
                bounds.height
            } else {
                (bounds.height - bt - bb).max(0.0)
            };
            let rect = Rectangle {
                x: bounds.x + bounds.width - br,
                y,
                width: br,
                height: h,
            };
            draw_edge(renderer, rect, tr > 0.0 || br_r > 0.0, br);
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssSurface<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: self.width,
            height: self.height,
        }
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let limits = limits
            .max_width(self.max_width)
            .max_height(self.max_height)
            .width(self.width)
            .height(self.height);
        let pad_h = self.padding.left + self.padding.right;
        let pad_v = self.padding.top + self.padding.bottom;
        let base_inner = limits.shrink(Size::new(pad_h, pad_v));
        let child_hint = self.content.as_widget().size();
        let inner_min_w = if self.allow_overflow_x && !child_hint.width.is_fill() {
            0.0
        } else {
            base_inner.min().width
        };
        let inner_min_h = if self.allow_overflow_y && !child_hint.height.is_fill() {
            0.0
        } else {
            base_inner.min().height
        };
        let inner_max_w = if self.allow_overflow_x && !child_hint.width.is_fill() {
            f32::INFINITY
        } else {
            base_inner.max().width
        };
        let inner_max_h = if self.allow_overflow_y && !child_hint.height.is_fill() {
            f32::INFINITY
        } else {
            base_inner.max().height
        };
        let inner_limits = layout::Limits::new(
            Size::new(inner_min_w, inner_min_h),
            Size::new(inner_max_w, inner_max_h),
        );
        let content_node = self
            .content
            .as_widget()
            .layout(tree, renderer, &inner_limits)
            .move_to(Point::new(self.padding.left, self.padding.top));
        let intrinsic = Size::new(
            content_node.size().width + pad_h,
            content_node.size().height + pad_v,
        );
        let size = limits.resolve(self.width, self.height, intrinsic);
        layout::Node::with_children(size, vec![content_node])
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget().operate(
            tree,
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        let child_viewport = if self.clip_x || self.clip_y {
            self.axis_clip_bounds(layout.bounds(), viewport)
                .unwrap_or_else(|| Rectangle::with_size(Size::ZERO))
        } else {
            *viewport
        };
        self.content.as_widget_mut().on_event(
            tree,
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            &child_viewport,
        )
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
        let bounds = layout.bounds();
        if !bounds.width.is_finite()
            || !bounds.height.is_finite()
            || bounds.width <= 0.0
            || bounds.height <= 0.0
        {
            return;
        }
        let child_style = renderer::Style {
            text_color: self.text_color.unwrap_or(style.text_color),
        };
        let child_layout = layout.children().next().unwrap();

        // During a non-zero z-index paint pass from an enclosing stacking context, skip
        // painting this surface's own background/border (already drawn at z == 0) and only
        // forward into descendants that participate at `target_z`.
        if let Some(target_z) = current_z_pass() {
            if target_z != 0 {
                if subtree_has_escaping_z(tree, target_z) {
                    if self.clip_x || self.clip_y {
                        if let Some(clip_bounds) = self.axis_clip_bounds(bounds, viewport) {
                            renderer.with_layer(clip_bounds, |renderer| {
                                self.content.as_widget().draw(
                                    tree,
                                    renderer,
                                    theme,
                                    &child_style,
                                    child_layout,
                                    cursor,
                                    &clip_bounds,
                                );
                            });
                        }
                    } else {
                        self.content.as_widget().draw(
                            tree,
                            renderer,
                            theme,
                            &child_style,
                            child_layout,
                            cursor,
                            viewport,
                        );
                    }
                }
                return;
            }
        }

        let eff_radius = clamp_radii_to_clip_stack(bounds, self.border_radius);
        let uniform_bw = self.uniform_border_width();
        let has_shadow = self.shadow.color.a > 0.0;

        let [bt, br, bb, bl] = self.border_widths;
        let inner_bounds = Rectangle {
            x: bounds.x + bl,
            y: bounds.y + bt,
            width: (bounds.width - bl - br).max(0.0),
            height: (bounds.height - bt - bb).max(0.0),
        };

        if !self.clip_rounded && !(self.clip_x || self.clip_y) {
            if let Some(bw) = uniform_bw {
                if self.background.is_some() || (bw > 0.0 && self.border_color.a > 0.0) || has_shadow
                {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds,
                            border: Border {
                                color: self.border_color,
                                width: bw,
                                radius: corners_to_radius(eff_radius),
                            },
                            shadow: self.shadow,
                        },
                        self.background
                            .map(Background::Color)
                            .unwrap_or(Background::Color(Color::TRANSPARENT)),
                    );
                }

                self.content.as_widget().draw(
                    tree,
                    renderer,
                    theme,
                    &child_style,
                    child_layout,
                    cursor,
                    viewport,
                );
                return;
            }
        }

        // Rounded overflow-hidden, clipped, or per-side border path:
        // 1. Paint background + shadow first
        if self.background.is_some() || has_shadow {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: corners_to_radius(eff_radius),
                    },
                    shadow: self.shadow,
                },
                self.background
                    .map(Background::Color)
                    .unwrap_or(Background::Color(Color::TRANSPARENT)),
            );
        }

        // 2. Paint children (with inner rounded-clip propagation when `clip_rounded`)
        if self.clip_rounded {
            let inner_radius = [
                (eff_radius[0] - bt.max(bl)).max(0.0),
                (eff_radius[1] - bt.max(br)).max(0.0),
                (eff_radius[2] - bb.max(br)).max(0.0),
                (eff_radius[3] - bb.max(bl)).max(0.0),
            ];
            if let Some(clip_bounds) = inner_bounds.intersection(viewport) {
                let _guard = RoundedClipGuard::push(RoundedClipRect {
                    bounds: inner_bounds,
                    radius: inner_radius,
                });
                renderer.with_layer(clip_bounds, |renderer| {
                    self.content.as_widget().draw(
                        tree,
                        renderer,
                        theme,
                        &child_style,
                        child_layout,
                        cursor,
                        &clip_bounds,
                    );
                });
            }
        } else if self.clip_x || self.clip_y {
            if let Some(clip_bounds) = self.axis_clip_bounds(inner_bounds, viewport) {
                renderer.with_layer(clip_bounds, |renderer| {
                    self.content.as_widget().draw(
                        tree,
                        renderer,
                        theme,
                        &child_style,
                        child_layout,
                        cursor,
                        &clip_bounds,
                    );
                });
            }
        } else {
            self.content.as_widget().draw(
                tree,
                renderer,
                theme,
                &child_style,
                child_layout,
                cursor,
                viewport,
            );
        }

        // 3. Paint crisp outer border on top so clipped children can never overdraw the border arc
        if let Some(bw) = uniform_bw {
            if bw > 0.0 && self.border_color.a > 0.0 {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: Border {
                            color: self.border_color,
                            width: bw,
                            radius: corners_to_radius(eff_radius),
                        },
                        shadow: Shadow::default(),
                    },
                    Background::Color(Color::TRANSPARENT),
                );
            }
        } else {
            self.draw_per_side_borders(renderer, bounds, eff_radius, viewport);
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
        let child_viewport = if self.clip_x || self.clip_y {
            self.axis_clip_bounds(layout.bounds(), viewport)
                .unwrap_or_else(|| Rectangle::with_size(Size::ZERO))
        } else {
            *viewport
        };
        self.content.as_widget().mouse_interaction(
            tree,
            layout.children().next().unwrap(),
            cursor,
            &child_viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            tree,
            layout.children().next().unwrap(),
            renderer,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<IssSurface<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(surface: IssSurface<'a, Message, Theme, Renderer>) -> Self {
        Element::new(surface)
    }
}

/// Standalone rounded clipping wrapper for arbitrary Iced subtrees (`overflow-hidden` + corner radii).
///
/// Propagates concentric inner corner radii `[top_left, top_right, bottom_right, bottom_left]`
/// to flush ISS children during drawing while clipping to `bounds`.
pub struct IssRoundedClip<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    radius: [f32; 4],
}

impl<'a, Message, Theme, Renderer> IssRoundedClip<'a, Message, Theme, Renderer> {
    pub fn new(content: impl Into<Element<'a, Message, Theme, Renderer>>, radius: [f32; 4]) -> Self {
        Self {
            content: content.into(),
            radius,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssRoundedClip<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content.as_widget().layout(tree, renderer, limits)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget()
            .operate(tree, layout, renderer, operation);
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        let clip_bounds = layout
            .bounds()
            .intersection(viewport)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
        self.content.as_widget_mut().on_event(
            tree,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            &clip_bounds,
        )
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
        let bounds = layout.bounds();
        if let Some(clip_bounds) = bounds.intersection(viewport) {
            let _guard = RoundedClipGuard::push(RoundedClipRect {
                bounds,
                radius: self.radius,
            });
            renderer.with_layer(clip_bounds, |renderer| {
                self.content.as_widget().draw(
                    tree,
                    renderer,
                    theme,
                    style,
                    layout,
                    cursor,
                    &clip_bounds,
                );
            });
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
        let clip_bounds = layout
            .bounds()
            .intersection(viewport)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
        self.content
            .as_widget()
            .mouse_interaction(tree, layout, cursor, &clip_bounds, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(tree, layout, renderer, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<IssRoundedClip<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(clip: IssRoundedClip<'a, Message, Theme, Renderer>) -> Self {
        Element::new(clip)
    }
}

/// Clips its child cleanly to its own bounds using `renderer.with_layer(...)` while allowing
/// fixed/shrink children to lay out at their natural CSS size before clipping (matching CSS `overflow: hidden`).
pub(crate) struct IssClip<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    clip_x: bool,
    clip_y: bool,
}

impl<'a, Message, Theme, Renderer> IssClip<'a, Message, Theme, Renderer> {
    pub(crate) fn new(
        content: Element<'a, Message, Theme, Renderer>,
        clip_x: bool,
        clip_y: bool,
    ) -> Self {
        Self {
            content,
            clip_x,
            clip_y,
        }
    }

    fn axis_clip_bounds(&self, bounds: Rectangle, viewport: &Rectangle) -> Option<Rectangle> {
        let clip_rect = Rectangle {
            x: if self.clip_x { bounds.x } else { viewport.x },
            y: if self.clip_y { bounds.y } else { viewport.y },
            width: if self.clip_x {
                bounds.width
            } else {
                viewport.width
            },
            height: if self.clip_y {
                bounds.height
            } else {
                viewport.height
            },
        };
        clip_rect.intersection(viewport)
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssClip<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let child_hint = self.content.as_widget().size();
        let max = limits.max();
        let min = limits.min();

        let child_max_w = if self.clip_x && !child_hint.width.is_fill() {
            f32::INFINITY
        } else {
            max.width
        };
        let child_max_h = if self.clip_y && !child_hint.height.is_fill() {
            f32::INFINITY
        } else {
            max.height
        };
        let child_min_w = if self.clip_x && !child_hint.width.is_fill() {
            0.0
        } else {
            min.width
        };
        let child_min_h = if self.clip_y && !child_hint.height.is_fill() {
            0.0
        } else {
            min.height
        };

        let child_limits = layout::Limits::new(
            Size::new(child_min_w, child_min_h),
            Size::new(child_max_w, child_max_h),
        );
        let child_node = self
            .content
            .as_widget()
            .layout(tree, renderer, &child_limits);

        let w = child_node.size().width.clamp(min.width, max.width);
        let h = child_node.size().height.clamp(min.height, max.height);

        layout::Node::with_children(Size::new(w, h), vec![child_node])
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget().operate(
            tree,
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        let clip_bounds = self
            .axis_clip_bounds(layout.bounds(), viewport)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
        self.content.as_widget_mut().on_event(
            tree,
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            &clip_bounds,
        )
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
        if let Some(clip_bounds) = self.axis_clip_bounds(layout.bounds(), viewport) {
            renderer.with_layer(clip_bounds, |renderer| {
                self.content.as_widget().draw(
                    tree,
                    renderer,
                    theme,
                    style,
                    layout.children().next().unwrap(),
                    cursor,
                    &clip_bounds,
                );
            });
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
        let clip_bounds = self
            .axis_clip_bounds(layout.bounds(), viewport)
            .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
        self.content.as_widget().mouse_interaction(
            tree,
            layout.children().next().unwrap(),
            cursor,
            &clip_bounds,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            tree,
            layout.children().next().unwrap(),
            renderer,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<IssClip<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(clip: IssClip<'a, Message, Theme, Renderer>) -> Self {
        Element::new(clip)
    }
}

/// Draws a Tailwind CSS v4 outer ring (`box-shadow: 0 0 0 <w>px <color>`) strictly outside
/// the child's border box with concentric per-corner radii and **zero layout shift**.
pub(crate) struct IssRing<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    ring_width: f32,
    ring_color: Color,
    inner_radius: [f32; 4],
}

impl<'a, Message, Theme, Renderer> IssRing<'a, Message, Theme, Renderer> {
    pub(crate) fn new(
        content: Element<'a, Message, Theme, Renderer>,
        ring_width: f32,
        ring_color: Color,
        inner_radius: [f32; 4],
    ) -> Self {
        Self {
            content,
            ring_width,
            ring_color,
            inner_radius,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssRing<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content.as_widget().layout(tree, renderer, limits)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget()
            .operate(tree, layout, renderer, operation);
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        self.content.as_widget_mut().on_event(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
        )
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
        self.content
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);

        if self.ring_width > 0.0 && self.ring_color.a > 0.0 {
            let bounds = layout.bounds();
            let expanded = bounds.expand(self.ring_width);
            let max_r = (bounds.width.min(bounds.height) * 0.5).max(0.0);
            let outer_r = self.inner_radius.map(|r| {
                let eff = r.min(max_r);
                if eff > 0.0 {
                    eff + self.ring_width
                } else {
                    0.0
                }
            });

            renderer.fill_quad(
                renderer::Quad {
                    bounds: expanded,
                    border: Border {
                        color: self.ring_color,
                        width: self.ring_width,
                        radius: corners_to_radius(outer_r),
                    },
                    shadow: Shadow::default(),
                },
                Background::Color(Color::TRANSPARENT),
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
        self.content
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(tree, layout, renderer, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<IssRing<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(ring: IssRing<'a, Message, Theme, Renderer>) -> Self {
        Element::new(ring)
    }
}

/// Aligns its child inside available space while snapping the computed offset to integer
/// device pixels (`.round()`), preventing half-pixel subpixel blur on 1px borders/dividers
/// inside centered odd-height containers (matching Chromium's integer layout rounding).
pub(crate) struct IssAlignSnap<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    align_x: Option<iced::alignment::Horizontal>,
    align_y: Option<iced::alignment::Vertical>,
}

impl<'a, Message, Theme, Renderer> IssAlignSnap<'a, Message, Theme, Renderer> {
    pub(crate) fn new(
        content: Element<'a, Message, Theme, Renderer>,
        align_x: Option<iced::alignment::Horizontal>,
        align_y: Option<iced::alignment::Vertical>,
    ) -> Self {
        Self {
            content,
            align_x,
            align_y,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssAlignSnap<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        let mut s = self.content.as_widget().size();
        if self.align_x.is_some() {
            s.width = Length::Fill;
        }
        if self.align_y.is_some() {
            s.height = Length::Fill;
        }
        s
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let loose = limits.loose();
        let mut child_node = self.content.as_widget().layout(tree, renderer, &loose);
        let child_size = child_node.size();

        let width = if self.align_x.is_some() && limits.max().width.is_finite() {
            limits.max().width.max(child_size.width)
        } else {
            child_size.width.clamp(limits.min().width, limits.max().width)
        };
        let height = if self.align_y.is_some() && limits.max().height.is_finite() {
            limits.max().height.max(child_size.height)
        } else {
            child_size
                .height
                .clamp(limits.min().height, limits.max().height)
        };

        let dx = match self.align_x {
            Some(iced::alignment::Horizontal::Center) => ((width - child_size.width) * 0.5).round(),
            Some(iced::alignment::Horizontal::Right) => (width - child_size.width).round(),
            _ => 0.0,
        };
        let dy = match self.align_y {
            Some(iced::alignment::Vertical::Center) => ((height - child_size.height) * 0.5).round(),
            Some(iced::alignment::Vertical::Bottom) => (height - child_size.height).round(),
            _ => 0.0,
        };

        child_node = child_node.move_to(Point::new(dx.max(0.0), dy.max(0.0)));
        layout::Node::with_children(Size::new(width, height), vec![child_node])
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget().operate(
            tree,
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        self.content.as_widget_mut().on_event(
            tree,
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        )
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
        self.content.as_widget().draw(
            tree,
            renderer,
            theme,
            style,
            layout.children().next().unwrap(),
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            tree,
            layout.children().next().unwrap(),
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            tree,
            layout.children().next().unwrap(),
            renderer,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<IssAlignSnap<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(snap: IssAlignSnap<'a, Message, Theme, Renderer>) -> Self {
        Element::new(snap)
    }
}

/// Internal tree state tag for [`IssPositioned`] layers inside [`IssStack`].
#[derive(Debug, Clone, Copy)]
struct PositionedState {
    z_index: i16,
    z_explicit: bool,
    is_relative: bool,
}

/// Positions an `absolute`, `fixed`, or `relative` layer using CSS `top`, `right`, `bottom`,
/// `left`, `inset-*` (including fractional & negative offsets), and `z-*` semantics.
pub(crate) struct IssPositioned<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    top: Option<IssOffset>,
    right: Option<IssOffset>,
    bottom: Option<IssOffset>,
    left: Option<IssOffset>,
    z_index: i16,
    z_explicit: bool,
    is_relative: bool,
}

impl<'a, Message, Theme, Renderer> IssPositioned<'a, Message, Theme, Renderer> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        content: Element<'a, Message, Theme, Renderer>,
        top: Option<IssOffset>,
        right: Option<IssOffset>,
        bottom: Option<IssOffset>,
        left: Option<IssOffset>,
        z_index: Option<ZIndex>,
        is_relative: bool,
    ) -> Self {
        let (z_val, z_explicit) = match z_index {
            Some(ZIndex::Value(v)) => (v, true),
            Some(ZIndex::Auto) | None => (0, false),
        };
        Self {
            content,
            top,
            right,
            bottom,
            left,
            z_index: z_val,
            z_explicit,
            is_relative,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssPositioned<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<PositionedState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(PositionedState {
            z_index: self.z_index,
            z_explicit: self.z_explicit,
            is_relative: self.is_relative,
        })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        *tree.state.downcast_mut::<PositionedState>() = PositionedState {
            z_index: self.z_index,
            z_explicit: self.z_explicit,
            is_relative: self.is_relative,
        };
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        if self.is_relative {
            self.content.as_widget().size()
        } else {
            Size::new(Length::Fill, Length::Fill)
        }
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        if self.is_relative {
            let ref_size = limits.max();
            let mut child_node =
                self.content
                    .as_widget()
                    .layout(&mut tree.children[0], renderer, limits);
            let child_size = child_node.size();
            let dx = match (
                self.left.and_then(|o| o.resolve(ref_size.width)),
                self.right.and_then(|o| o.resolve(ref_size.width)),
            ) {
                (Some(l), _) => l,
                (None, Some(r)) => -r,
                (None, None) => 0.0,
            };
            let dy = match (
                self.top.and_then(|o| o.resolve(ref_size.height)),
                self.bottom.and_then(|o| o.resolve(ref_size.height)),
            ) {
                (Some(t), _) => t,
                (None, Some(b)) => -b,
                (None, None) => 0.0,
            };
            child_node = child_node.move_to(Point::new(dx.round(), dy.round()));
            return layout::Node::with_children(child_size, vec![child_node]);
        }

        let stack_size = limits.max();
        let child_hint = self.content.as_widget().size();
        let left_px = self.left.and_then(|o| o.resolve(stack_size.width));
        let right_px = self.right.and_then(|o| o.resolve(stack_size.width));
        let top_px = self.top.and_then(|o| o.resolve(stack_size.height));
        let bottom_px = self.bottom.and_then(|o| o.resolve(stack_size.height));

        let (min_w, max_w) = match (left_px, right_px) {
            (Some(l), Some(r)) => {
                let avail = (stack_size.width - l - r).max(0.0);
                if matches!(child_hint.width, Length::Fixed(_)) {
                    (0.0, avail)
                } else {
                    (avail, avail)
                }
            }
            _ => (0.0, stack_size.width.max(0.0)),
        };

        let (min_h, max_h) = match (top_px, bottom_px) {
            (Some(t), Some(b)) => {
                let avail = (stack_size.height - t - b).max(0.0);
                if matches!(child_hint.height, Length::Fixed(_)) {
                    (0.0, avail)
                } else {
                    (avail, avail)
                }
            }
            _ => (0.0, stack_size.height.max(0.0)),
        };

        let child_limits = layout::Limits::new(Size::new(min_w, min_h), Size::new(max_w, max_h));
        let mut child_node =
            self.content
                .as_widget()
                .layout(&mut tree.children[0], renderer, &child_limits);
        let child_size = child_node.size();

        let x = match (left_px, right_px) {
            (Some(l), _) => l,
            (None, Some(r)) => stack_size.width - r - child_size.width,
            (None, None) => 0.0,
        };
        let y = match (top_px, bottom_px) {
            (Some(t), _) => t,
            (None, Some(b)) => stack_size.height - b - child_size.height,
            (None, None) => 0.0,
        };

        child_node = child_node.move_to(Point::new(x.round(), y.round()));
        layout::Node::with_children(stack_size, vec![child_node])
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget().operate(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        self.content.as_widget_mut().on_event(
            &mut tree.children[0],
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        )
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
        if let Some(target_z) = current_z_pass() {
            if self.z_explicit {
                if self.z_index != target_z {
                    return;
                }
                let _guard = ZPassGuard::set(None);
                self.content.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    layout.children().next().unwrap(),
                    cursor,
                    viewport,
                );
                return;
            }
        }
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout.children().next().unwrap(),
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout.children().next().unwrap(),
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<IssPositioned<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(pos: IssPositioned<'a, Message, Theme, Renderer>) -> Self {
        Element::new(pos)
    }
}

/// Stacking-context isolation boundary wrapper (`isolate`) for non-stack containers.
pub(crate) struct IssIsolate<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
}

impl<'a, Message, Theme, Renderer> IssIsolate<'a, Message, Theme, Renderer> {
    pub(crate) fn new(content: Element<'a, Message, Theme, Renderer>) -> Self {
        Self { content }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssIsolate<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<StackState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(StackState { isolated: true })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.state.downcast_mut::<StackState>().isolated = true;
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let child_node = self
            .content
            .as_widget()
            .layout(&mut tree.children[0], renderer, limits);
        let size = child_node.size();
        layout::Node::with_children(size, vec![child_node])
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget().operate(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        self.content.as_widget_mut().on_event(
            &mut tree.children[0],
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        )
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
        if let Some(target_z) = current_z_pass() {
            if target_z != 0 {
                return;
            }
        }
        let _guard = ZPassGuard::set(None);
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout.children().next().unwrap(),
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout.children().next().unwrap(),
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<IssIsolate<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(iso: IssIsolate<'a, Message, Theme, Renderer>) -> Self {
        Element::new(iso)
    }
}

/// Overlay stack container (`relative`) that lays out non-positioned flow children inside
/// `base_padding`, positions `absolute`/`fixed` ([`IssPositioned`]) children against the full
/// padding box, honors `isolate` vs `isolation-auto` stacking contexts, and renders layers in
/// stable `z-*` order (including negative `-z-*`).
pub(crate) struct IssStack<'a, Message, Theme, Renderer> {
    children: Vec<Element<'a, Message, Theme, Renderer>>,
    base_padding: Padding,
    width: Length,
    height: Length,
    isolated: bool,
}

impl<'a, Message, Theme, Renderer> IssStack<'a, Message, Theme, Renderer> {
    pub(crate) fn new(
        children: Vec<Element<'a, Message, Theme, Renderer>>,
        base_padding: Padding,
        width: Length,
        height: Length,
        isolated: bool,
    ) -> Self {
        Self {
            children,
            base_padding,
            width,
            height,
            isolated,
        }
    }

    fn child_pos_state(child_tree: &Tree) -> Option<PositionedState> {
        if child_tree.tag == tree::Tag::of::<PositionedState>() {
            Some(*child_tree.state.downcast_ref::<PositionedState>())
        } else {
            None
        }
    }

    fn z_sorted_indices(&self, tree: &Tree) -> Vec<usize> {
        let mut order: Vec<(i16, usize)> = self
            .children
            .iter()
            .enumerate()
            .map(|(i, _)| {
                let z = Self::child_pos_state(&tree.children[i])
                    .map(|st| st.z_index)
                    .unwrap_or(0);
                (z, i)
            })
            .collect();
        order.sort_by_key(|&(z, idx)| (z, idx));
        order.into_iter().map(|(_, idx)| idx).collect()
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssStack<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<StackState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(StackState {
            isolated: self.isolated,
        })
    }

    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.state.downcast_mut::<StackState>().isolated = self.isolated;
        tree.diff_children(&self.children);
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let pad_h = self.base_padding.left + self.base_padding.right;
        let pad_v = self.base_padding.top + self.base_padding.bottom;
        let base_limits = limits.loose().shrink(Size::new(pad_h, pad_v));

        let mut nodes: Vec<Option<layout::Node>> = (0..self.children.len()).map(|_| None).collect();
        let mut intrinsic_w: f32 = 0.0;
        let mut intrinsic_h: f32 = 0.0;

        // Pass 1: non-positioned and `relative` flow layers determine intrinsic stack size
        for (i, child) in self.children.iter().enumerate() {
            let is_out_of_flow = Self::child_pos_state(&tree.children[i])
                .map(|st| !st.is_relative)
                .unwrap_or(false);
            if !is_out_of_flow {
                let node = child
                    .as_widget()
                    .layout(&mut tree.children[i], renderer, &base_limits)
                    .move_to(Point::new(self.base_padding.left, self.base_padding.top));
                intrinsic_w = intrinsic_w.max(node.size().width + pad_h);
                intrinsic_h = intrinsic_h.max(node.size().height + pad_v);
                nodes[i] = Some(node);
            }
        }

        let stack_size = limits.resolve(
            self.width,
            self.height,
            Size::new(intrinsic_w, intrinsic_h),
        );

        // Pass 2: `absolute` and `fixed` overlay layers position against the full padding box
        let overlay_limits = layout::Limits::new(stack_size, stack_size);
        for (i, child) in self.children.iter().enumerate() {
            if nodes[i].is_none() {
                let node =
                    child
                        .as_widget()
                        .layout(&mut tree.children[i], renderer, &overlay_limits);
                nodes[i] = Some(node);
            }
        }

        layout::Node::with_children(
            stack_size,
            nodes.into_iter().map(Option::unwrap).collect(),
        )
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        for ((child, child_tree), child_layout) in self
            .children
            .iter()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child
                .as_widget()
                .operate(child_tree, child_layout, renderer, operation);
        }
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        let layouts: Vec<Layout<'_>> = layout.children().collect();
        let order = self.z_sorted_indices(tree);
        for i in order.into_iter().rev() {
            let status = self.children[i].as_widget_mut().on_event(
                &mut tree.children[i],
                event.clone(),
                layouts[i],
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
            if status == event::Status::Captured {
                return status;
            }
        }
        event::Status::Ignored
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
        let layouts: Vec<Layout<'_>> = layout.children().collect();

        if let Some(outer_z) = current_z_pass() {
            if !self.isolated {
                // Non-isolated nested stack participates directly in the enclosing stacking context.
                for i in 0..self.children.len() {
                    let pos = Self::child_pos_state(&tree.children[i]);
                    if outer_z == 0 {
                        match pos {
                            Some(st) if st.z_explicit => {
                                if st.z_index == 0 {
                                    let _guard = ZPassGuard::set(None);
                                    self.children[i].as_widget().draw(
                                        &tree.children[i],
                                        renderer,
                                        theme,
                                        style,
                                        layouts[i],
                                        cursor,
                                        viewport,
                                    );
                                }
                            }
                            _ => {
                                self.children[i].as_widget().draw(
                                    &tree.children[i],
                                    renderer,
                                    theme,
                                    style,
                                    layouts[i],
                                    cursor,
                                    viewport,
                                );
                            }
                        }
                    } else {
                        match pos {
                            Some(st) if st.z_explicit => {
                                if st.z_index == outer_z {
                                    let _guard = ZPassGuard::set(None);
                                    self.children[i].as_widget().draw(
                                        &tree.children[i],
                                        renderer,
                                        theme,
                                        style,
                                        layouts[i],
                                        cursor,
                                        viewport,
                                    );
                                }
                            }
                            _ => {
                                if subtree_has_escaping_z(&tree.children[i], outer_z) {
                                    self.children[i].as_widget().draw(
                                        &tree.children[i],
                                        renderer,
                                        theme,
                                        style,
                                        layouts[i],
                                        cursor,
                                        viewport,
                                    );
                                }
                            }
                        }
                    }
                }
                return;
            }
            // Isolated stack paints atomically during outer_z == 0 and skips outer_z != 0.
            if outer_z != 0 {
                return;
            }
        }

        // Stacking-context root: collect all distinct z-layers participating in this context.
        let mut layers: Vec<i16> = vec![0];
        for i in 0..self.children.len() {
            collect_escaping_z_layers(&tree.children[i], &mut layers);
        }
        layers.sort_unstable();
        layers.dedup();

        let use_layers = layers.len() > 1;
        for layer_z in layers {
            let draw_layer = |renderer: &mut Renderer| {
                let _pass = ZPassGuard::set(Some(layer_z));
                for i in 0..self.children.len() {
                    let pos = Self::child_pos_state(&tree.children[i]);
                    if layer_z == 0 {
                        match pos {
                            Some(st) if st.z_explicit => {
                                if st.z_index == 0 {
                                    let _local = ZPassGuard::set(None);
                                    self.children[i].as_widget().draw(
                                        &tree.children[i],
                                        renderer,
                                        theme,
                                        style,
                                        layouts[i],
                                        cursor,
                                        viewport,
                                    );
                                }
                            }
                            _ => {
                                self.children[i].as_widget().draw(
                                    &tree.children[i],
                                    renderer,
                                    theme,
                                    style,
                                    layouts[i],
                                    cursor,
                                    viewport,
                                );
                            }
                        }
                    } else {
                        match pos {
                            Some(st) if st.z_explicit => {
                                if st.z_index == layer_z {
                                    let _local = ZPassGuard::set(None);
                                    self.children[i].as_widget().draw(
                                        &tree.children[i],
                                        renderer,
                                        theme,
                                        style,
                                        layouts[i],
                                        cursor,
                                        viewport,
                                    );
                                }
                            }
                            _ => {
                                if subtree_has_escaping_z(&tree.children[i], layer_z) {
                                    self.children[i].as_widget().draw(
                                        &tree.children[i],
                                        renderer,
                                        theme,
                                        style,
                                        layouts[i],
                                        cursor,
                                        viewport,
                                    );
                                }
                            }
                        }
                    }
                }
            };
            if use_layers {
                renderer.with_layer(*viewport, draw_layer);
            } else {
                draw_layer(renderer);
            }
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
        let layouts: Vec<Layout<'_>> = layout.children().collect();
        let order = self.z_sorted_indices(tree);
        for i in order.into_iter().rev() {
            let interaction = self.children[i].as_widget().mouse_interaction(
                &tree.children[i],
                layouts[i],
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
        layout: Layout<'_>,
        renderer: &Renderer,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(&mut self.children, tree, layout, renderer, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<IssStack<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(stack: IssStack<'a, Message, Theme, Renderer>) -> Self {
        Element::new(stack)
    }
}
