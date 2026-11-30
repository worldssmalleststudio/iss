//! [`iced::advanced::Widget`] trait implementation for [`IssBox`].

use iced::advanced::image as adv_image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::widget::image as widget_image;
use iced::{event, mouse, Event, Length, Point, Rectangle, Size, Vector};

use iss_core::{PointerEvents, Visibility};

use crate::decorators::{current_z_pass, subtree_has_escaping_z, ZPassGuard};
use crate::interactivity::{
    cursor_with_custom_to_iced_interaction, is_pointer_events_suppressed,
    subtree_has_pointer_events_auto, PointerEventsGuard,
};
use super::{IssBox, IssItemMeta, PosMode};


impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssBox<'a, Message, Theme, Renderer>
where
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<IssItemMeta>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(self.cfg.meta)
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        *tree.state.downcast_mut::<IssItemMeta>() = self.cfg.meta;
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        if self.cfg.visibility == Visibility::Collapse {
            return Size::new(Length::Fixed(0.0), Length::Fixed(0.0));
        }
        if self.cfg.pos_mode == PosMode::Absolute {
            return Size::new(Length::Fill, Length::Fill);
        }
        self.box_size_hint()
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        if self.cfg.visibility == Visibility::Collapse {
            return layout::Node::new(Size::ZERO);
        }

        let child_tree = &mut tree.children[0];
        let zoom_opt = self.active_zoom();
        if let Some(z) = zoom_opt {
            if z <= 1e-4 {
                return layout::Node::new(Size::ZERO);
            }
            let inv_z = 1.0 / z;
            let unzoomed_limits = layout::Limits::new(
                Size::new(limits.min().width * inv_z, limits.min().height * inv_z),
                Size::new(limits.max().width * inv_z, limits.max().height * inv_z),
            );
            let (snode, unzoomed_outer) =
                self.layout_with_margin(child_tree, renderer, &unzoomed_limits);
            let pos = snode.bounds().position();
            let shifted = snode.move_to(Point::new((pos.x * z).round(), (pos.y * z).round()));
            let zoomed_outer = Size::new(
                (unzoomed_outer.width * z).round(),
                (unzoomed_outer.height * z).round(),
            );
            return layout::Node::with_children(zoomed_outer, vec![shifted]);
        }

        match self.cfg.pos_mode {
            PosMode::None => {
                let (snode, outer_size) = self.layout_with_margin(child_tree, renderer, limits);
                layout::Node::with_children(outer_size, vec![snode])
            }
            PosMode::Relative => {
                let ref_size = limits.max();
                let (snode, outer_size) = self.layout_with_margin(child_tree, renderer, limits);
                let dx = match (
                    self.cfg.pos_left.and_then(|o| o.resolve(ref_size.width)),
                    self.cfg.pos_right.and_then(|o| o.resolve(ref_size.width)),
                ) {
                    (Some(l), _) => l,
                    (None, Some(r)) => -r,
                    (None, None) => 0.0,
                };
                let dy = match (
                    self.cfg.pos_top.and_then(|o| o.resolve(ref_size.height)),
                    self.cfg.pos_bottom.and_then(|o| o.resolve(ref_size.height)),
                ) {
                    (Some(t), _) => t,
                    (None, Some(b)) => -b,
                    (None, None) => 0.0,
                };
                let pos = snode.bounds().position();
                let shifted = snode.move_to(Point::new(pos.x + dx.round(), pos.y + dy.round()));
                layout::Node::with_children(outer_size, vec![shifted])
            }
            PosMode::Absolute => {
                let stack_size = limits.max();
                let child_hint = self.box_size_hint();
                let left_px = self.cfg.pos_left.and_then(|o| o.resolve(stack_size.width));
                let right_px = self.cfg.pos_right.and_then(|o| o.resolve(stack_size.width));
                let top_px = self.cfg.pos_top.and_then(|o| o.resolve(stack_size.height));
                let bottom_px = self.cfg.pos_bottom.and_then(|o| o.resolve(stack_size.height));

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

                let child_limits =
                    layout::Limits::new(Size::new(min_w, min_h), Size::new(max_w, max_h));
                let (snode, box_size) =
                    self.layout_with_margin(child_tree, renderer, &child_limits);

                let x = match (left_px, right_px) {
                    (Some(l), _) => l,
                    (None, Some(r)) => stack_size.width - r - box_size.width,
                    (None, None) => 0.0,
                };
                let y = match (top_px, bottom_px) {
                    (Some(t), _) => t,
                    (None, Some(b)) => stack_size.height - b - box_size.height,
                    (None, None) => 0.0,
                };
                let pos = snode.bounds().position();
                let shifted = snode.move_to(Point::new(pos.x + x.round(), pos.y + y.round()));
                layout::Node::with_children(stack_size, vec![shifted])
            }
        }
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if self.cfg.visibility != Visibility::Visible {
            return;
        }
        if let Some(surface_layout) = layout.children().next() {
            if let Some(content_layout) = surface_layout.children().next() {
                self.content.as_widget().operate(
                    &mut tree.children[0],
                    content_layout,
                    renderer,
                    operation,
                );
            }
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
        if self.cfg.visibility != Visibility::Visible {
            return event::Status::Ignored;
        }
        let Some(surface_layout) = layout.children().next() else {
            return event::Status::Ignored;
        };
        let Some(content_layout) = surface_layout.children().next() else {
            return event::Status::Ignored;
        };

        // Zero-cost fast path: skip PointerEventsGuard and subtree walk whenever neither
        // this box nor any ancestor suppresses pointer events.
        let (_pe_guard, suppressed, eff_cursor) =
            if self.cfg.pointer_events != Some(PointerEvents::None)
                && !is_pointer_events_suppressed()
            {
                (None, false, cursor)
            } else if self.cfg.pointer_events.is_some() {
                let (g, s, c) = PointerEventsGuard::enter(self.cfg.pointer_events, cursor);
                (Some(g), s, c)
            } else {
                (None, true, mouse::Cursor::Unavailable)
            };
        if suppressed
            && matches!(event, Event::Mouse(_) | Event::Touch(_))
            && !subtree_has_pointer_events_auto(&tree.children[0])
        {
            return event::Status::Ignored;
        }

        let wheel_delta = if !suppressed && self.cfg.is_scrollable {
            match &event {
                Event::Mouse(mouse::Event::WheelScrolled { delta }) => Some(*delta),
                _ => None,
            }
        } else {
            None
        };
        let child_viewport = if self.cfg.clip_x || self.cfg.clip_y {
            self.axis_clip_bounds(surface_layout.bounds(), viewport)
                .unwrap_or_else(|| Rectangle::with_size(Size::ZERO))
        } else {
            *viewport
        };
        let status = self.content.as_widget_mut().on_event(
            &mut tree.children[0],
            event,
            content_layout,
            eff_cursor,
            renderer,
            clipboard,
            shell,
            &child_viewport,
        );
        if status == event::Status::Captured {
            return status;
        }
        if let Some(delta) = wheel_delta {
            if eff_cursor.is_over(surface_layout.bounds()) {
                let (dx, dy) = match delta {
                    mouse::ScrollDelta::Lines { x, y } | mouse::ScrollDelta::Pixels { x, y } => {
                        (x, y)
                    }
                };
                if (dx.abs() > 0.0 && Self::blocks_overscroll(self.cfg.overscroll_x))
                    || (dy.abs() > 0.0 && Self::blocks_overscroll(self.cfg.overscroll_y))
                {
                    return event::Status::Captured;
                }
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
        if self.cfg.visibility != Visibility::Visible {
            return;
        }
        let Some(surface_layout) = layout.children().next() else {
            return;
        };
        let child_tree = &tree.children[0];

        if let Some(target_z) = current_z_pass() {
            if self.cfg.meta.has_position && self.cfg.meta.z_explicit {
                if self.cfg.meta.z_index != target_z {
                    return;
                }
                let _guard = ZPassGuard::set(None);
                self.draw_surface_and_ring(
                    child_tree,
                    renderer,
                    theme,
                    style,
                    surface_layout,
                    cursor,
                    viewport,
                );
                return;
            }
            if self.cfg.meta.isolated {
                if target_z != 0 {
                    return;
                }
                let _guard = ZPassGuard::set(None);
                self.draw_surface_and_ring(
                    child_tree,
                    renderer,
                    theme,
                    style,
                    surface_layout,
                    cursor,
                    viewport,
                );
                return;
            }
            if target_z != 0 {
                if subtree_has_escaping_z(child_tree, target_z) {
                    let child_style = renderer::Style {
                        text_color: self.cfg.text_color.unwrap_or(style.text_color),
                    };
                    let content_layout = surface_layout.children().next().unwrap();
                    if self.cfg.clip_x || self.cfg.clip_y {
                        if let Some(clip_bounds) =
                            self.axis_clip_bounds(surface_layout.bounds(), viewport)
                        {
                            renderer.with_layer(clip_bounds, |renderer| {
                                self.content.as_widget().draw(
                                    child_tree,
                                    renderer,
                                    theme,
                                    &child_style,
                                    content_layout,
                                    cursor,
                                    &clip_bounds,
                                );
                            });
                        }
                    } else {
                        self.content.as_widget().draw(
                            child_tree,
                            renderer,
                            theme,
                            &child_style,
                            content_layout,
                            cursor,
                            viewport,
                        );
                    }
                }
                return;
            }
        }

        let _iso_guard = if self.cfg.meta.isolated {
            Some(ZPassGuard::set(None))
        } else {
            None
        };
        self.draw_surface_and_ring(
            child_tree,
            renderer,
            theme,
            style,
            surface_layout,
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
        if self.cfg.visibility != Visibility::Visible {
            return mouse::Interaction::None;
        }
        let Some(surface_layout) = layout.children().next() else {
            return mouse::Interaction::None;
        };
        let Some(content_layout) = surface_layout.children().next() else {
            return mouse::Interaction::None;
        };

        // Zero-cost fast path: skip PointerEventsGuard and subtree walk whenever neither
        // this box nor any ancestor suppresses pointer events.
        let (_pe_guard, suppressed, eff_cursor) =
            if self.cfg.pointer_events != Some(PointerEvents::None)
                && !is_pointer_events_suppressed()
            {
                (None, false, cursor)
            } else if self.cfg.pointer_events.is_some() {
                let (g, s, c) = PointerEventsGuard::enter(self.cfg.pointer_events, cursor);
                (Some(g), s, c)
            } else {
                (None, true, mouse::Cursor::Unavailable)
            };
        if suppressed && !subtree_has_pointer_events_auto(&tree.children[0]) {
            return mouse::Interaction::None;
        }

        let child_viewport = if self.cfg.clip_x || self.cfg.clip_y {
            self.axis_clip_bounds(surface_layout.bounds(), viewport)
                .unwrap_or_else(|| Rectangle::with_size(Size::ZERO))
        } else {
            *viewport
        };
        let child_interaction = self.content.as_widget().mouse_interaction(
            &tree.children[0],
            content_layout,
            eff_cursor,
            &child_viewport,
            renderer,
        );
        if child_interaction != mouse::Interaction::None {
            return child_interaction;
        }
        if !suppressed {
            let hit_bounds = surface_layout
                .bounds()
                .intersection(viewport)
                .unwrap_or_else(|| Rectangle::with_size(Size::ZERO));
            if eff_cursor.is_over(hit_bounds) {
                if let Some(hc) = self.cfg.hover_cursor() {
                    return cursor_with_custom_to_iced_interaction(hc, None);
                }
                if let Some(cur) = self.cfg.cursor {
                    return cursor_with_custom_to_iced_interaction(
                        cur,
                        self.cfg.cursor_custom(),
                    );
                }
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
        if self.cfg.visibility != Visibility::Visible {
            return None;
        }
        let surface_layout = layout.children().next()?;
        let content_layout = surface_layout.children().next()?;
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            content_layout,
            renderer,
            translation,
        )
    }
}
