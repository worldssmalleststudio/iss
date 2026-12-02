//! Size hint, aspect-ratio, margin, positioning, and inner layout logic for [`IssBox`].

use iced::advanced::layout;
use iced::advanced::widget::tree::Tree;
use iced::alignment;
use iced::{Length, Padding, Point, Rectangle, Size};

use iss_core::{ColdTransforms, IssLength, OverscrollBehavior};

use super::IssBox;

impl<'a, Message, Theme, Renderer> IssBox<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn resolve_axis(len: Option<IssLength>, parent_max: f32, extra: f32) -> Option<f32> {
        match len? {
            IssLength::Px(px) => Some(px + extra),
            IssLength::Full
            | IssLength::Screen
            | IssLength::Svw
            | IssLength::Lvw
            | IssLength::Dvw
            | IssLength::Svh
            | IssLength::Lvh
            | IssLength::Dvh
                if parent_max.is_finite() =>
            {
                Some(parent_max + extra)
            }
            IssLength::Fraction(n, d) if parent_max.is_finite() && d > 0 => {
                Some(parent_max * (f32::from(n) / f32::from(d)) + extra)
            }
            IssLength::Percent(p) if parent_max.is_finite() => {
                Some(parent_max * (p / 100.0) + extra)
            }
            IssLength::Ch(c) => Some(c * 8.0 + extra),
            _ => None,
        }
    }

    #[inline]
    pub(super) fn blocks_overscroll(behavior: Option<OverscrollBehavior>) -> bool {
        matches!(
            behavior,
            Some(OverscrollBehavior::Contain | OverscrollBehavior::None)
        )
    }

    #[inline]
    fn surface_size_hint(&self) -> Size<Length> {
        let mut s = Size::new(self.cfg.width, self.cfg.height);
        if self.cfg.aspect_ratio.is_some() || self.cfg.needs_sized {
            if matches!(self.cfg.style_width, Some(IssLength::Fraction(_, _)))
                && !self.cfg.flex_grow
            {
                s.width = Length::Shrink;
            }
            if matches!(self.cfg.style_height, Some(IssLength::Fraction(_, _)))
                && !self.cfg.flex_grow
            {
                s.height = Length::Shrink;
            }
        }
        s
    }

    #[inline]
    pub(super) fn active_zoom(&self) -> Option<f32> {
        let z = self
            .cfg
            .cold_transforms
            .as_ref()
            .and_then(ColdTransforms::zoom)?;
        if (z - 1.0).abs() > 1e-4 {
            Some(z)
        } else {
            None
        }
    }

    #[inline]
    pub(super) fn box_size_hint(&self) -> Size<Length> {
        let inner = self.surface_size_hint();
        let auto_h = (self.cfg.margin_auto_mask & 0b1010) != 0;
        let auto_v = (self.cfg.margin_auto_mask & 0b0101) != 0;
        let mut sz = if auto_h || auto_v {
            Size::new(
                if auto_h || inner.width.is_fill() {
                    Length::Fill
                } else {
                    Length::Shrink
                },
                if auto_v || inner.height.is_fill() {
                    Length::Fill
                } else {
                    Length::Shrink
                },
            )
        } else if self.cfg.has_margin {
            let outer_w = if inner.width.is_fill() || self.cfg.is_flex_1 {
                Length::Fill
            } else {
                Length::Shrink
            };
            let outer_h = if inner.height.is_fill() {
                Length::Fill
            } else {
                Length::Shrink
            };
            Size::new(outer_w, outer_h)
        } else {
            inner
        };
        if let Some(z) = self.active_zoom() {
            if let Length::Fixed(w) = sz.width {
                sz.width = Length::Fixed((w * z).round());
            }
            if let Length::Fixed(h) = sz.height {
                sz.height = Length::Fixed((h * z).round());
            }
        }
        sz
    }

    pub(super) fn axis_clip_bounds(&self, bounds: Rectangle, viewport: &Rectangle) -> Option<Rectangle> {
        let clip_rect = Rectangle {
            x: if self.cfg.clip_x { bounds.x } else { viewport.x },
            y: if self.cfg.clip_y { bounds.y } else { viewport.y },
            width: if self.cfg.clip_x {
                bounds.width
            } else {
                viewport.width
            },
            height: if self.cfg.clip_y {
                bounds.height
            } else {
                viewport.height
            },
        };
        clip_rect.intersection(viewport)
    }

    fn layout_surface(
        &mut self,
        child_tree: &mut Tree,
        renderer: &Renderer,
        box_limits: &layout::Limits,
    ) -> layout::Node
    where
        Renderer: iced::advanced::Renderer,
    {
        // Step A: Aspect ratio or fractional/min/max sizing constraints
        let sized_limits = if let Some(ratio) = self.cfg.aspect_ratio {
            let parent_max = box_limits.max();
            let mut min_w = box_limits.min().width;
            let mut max_w = parent_max.width;
            let mut min_h = box_limits.min().height;
            let mut max_h = parent_max.height;

            if let Some(mw) =
                Self::resolve_axis(self.cfg.min_width, parent_max.width, self.cfg.content_extra.width)
            {
                min_w = min_w.max(mw).min(max_w);
            }
            if let Some(mw) = Self::resolve_axis(
                self.cfg.max_width_len,
                parent_max.width,
                self.cfg.content_extra.width,
            ) {
                max_w = max_w.min(mw);
                min_w = min_w.min(max_w);
            }
            if let Some(mh) = Self::resolve_axis(
                self.cfg.min_height,
                parent_max.height,
                self.cfg.content_extra.height,
            ) {
                min_h = min_h.max(mh).min(max_h);
            }
            if let Some(mh) = Self::resolve_axis(
                self.cfg.max_height_len,
                parent_max.height,
                self.cfg.content_extra.height,
            ) {
                max_h = max_h.min(mh);
                min_h = min_h.min(max_h);
            }

            let tight_w = max_w.is_finite() && (max_w - min_w).abs() < 1e-3 && max_w > 0.0;
            let tight_h = max_h.is_finite() && (max_h - min_h).abs() < 1e-3 && max_h > 0.0;

            let definite_w = Self::resolve_axis(
                self.cfg.style_width,
                parent_max.width,
                self.cfg.content_extra.width,
            )
            .or_else(|| {
                if ((self.cfg.flex_grow && self.cfg.style_height.is_none())
                    || self.cfg.abs_stretch_x
                    || tight_w)
                    && max_w.is_finite()
                {
                    Some(max_w)
                } else {
                    None
                }
            });

            let definite_h = Self::resolve_axis(
                self.cfg.style_height,
                parent_max.height,
                self.cfg.content_extra.height,
            )
            .or_else(|| {
                if ((self.cfg.flex_grow && self.cfg.style_width.is_some())
                    || self.cfg.abs_stretch_y
                    || tight_h)
                    && max_h.is_finite()
                {
                    Some(max_h)
                } else {
                    None
                }
            });

            match (definite_w, definite_h) {
                (Some(w), Some(h)) => {
                    let rw = w.clamp(min_w, max_w);
                    let rh = h.clamp(min_h, max_h);
                    layout::Limits::new(Size::new(rw, rh), Size::new(rw, rh))
                }
                (Some(w), None) => {
                    let rw = w.clamp(min_w, max_w);
                    let rh = (rw / ratio).clamp(min_h, max_h);
                    layout::Limits::new(Size::new(rw, rh), Size::new(rw, rh))
                }
                (None, Some(h)) => {
                    let rh = h.clamp(min_h, max_h);
                    let rw = (rh * ratio).clamp(min_w, max_w);
                    layout::Limits::new(Size::new(rw, rh), Size::new(rw, rh))
                }
                (None, None) => {
                    let probe_limits =
                        layout::Limits::new(Size::new(min_w, min_h), Size::new(max_w, max_h));
                    let probe = self.layout_surface_inner(child_tree, renderer, &probe_limits);
                    let psize = probe.size();
                    if psize.width > 0.0 {
                        let rw = psize.width.clamp(min_w, max_w);
                        let rh = (rw / ratio).max(psize.height).clamp(min_h, max_h);
                        layout::Limits::new(Size::new(rw, rh), Size::new(rw, rh))
                    } else if psize.height > 0.0 {
                        let rh = psize.height.clamp(min_h, max_h);
                        let rw = (rh * ratio).clamp(min_w, max_w);
                        layout::Limits::new(Size::new(rw, rh), Size::new(rw, rh))
                    } else {
                        probe_limits
                    }
                }
            }
        } else if self.cfg.needs_sized {
            let parent_max = box_limits.max();
            let mut min_w = box_limits.min().width;
            let mut max_w = parent_max.width;
            let mut min_h = box_limits.min().height;
            let mut max_h = parent_max.height;

            if let Some(w) = Self::resolve_axis(
                self.cfg.style_width,
                parent_max.width,
                self.cfg.content_extra.width,
            ) {
                min_w = w.clamp(min_w, max_w);
                max_w = min_w;
            }
            if let Some(h) = Self::resolve_axis(
                self.cfg.style_height,
                parent_max.height,
                self.cfg.content_extra.height,
            ) {
                min_h = h.clamp(min_h, max_h);
                max_h = min_h;
            }
            if let Some(mw) =
                Self::resolve_axis(self.cfg.min_width, parent_max.width, self.cfg.content_extra.width)
            {
                min_w = min_w.max(mw).min(max_w);
            }
            if let Some(mw) = Self::resolve_axis(
                self.cfg.max_width_len,
                parent_max.width,
                self.cfg.content_extra.width,
            ) {
                max_w = max_w.min(mw);
                min_w = min_w.min(max_w);
            }
            if let Some(mh) = Self::resolve_axis(
                self.cfg.min_height,
                parent_max.height,
                self.cfg.content_extra.height,
            ) {
                min_h = min_h.max(mh).min(max_h);
            }
            if let Some(mh) = Self::resolve_axis(
                self.cfg.max_height_len,
                parent_max.height,
                self.cfg.content_extra.height,
            ) {
                max_h = max_h.min(mh);
                min_h = min_h.min(max_h);
            }
            layout::Limits::new(Size::new(min_w, min_h), Size::new(max_w, max_h))
        } else {
            *box_limits
        };

        self.layout_surface_inner(child_tree, renderer, &sized_limits)
    }

    fn layout_surface_inner(
        &mut self,
        child_tree: &mut Tree,
        renderer: &Renderer,
        sized_limits: &layout::Limits,
    ) -> layout::Node
    where
        Renderer: iced::advanced::Renderer,
    {
        let limits = sized_limits
            .max_width(self.cfg.max_width)
            .max_height(self.cfg.max_height)
            .width(self.cfg.width)
            .height(self.cfg.height);

        let b_pad = self.cfg.border_pad;
        let u_pad = self.cfg.user_pad;

        if self.cfg.is_scrollable {
            let pad_h = b_pad.left + b_pad.right;
            let pad_v = b_pad.top + b_pad.bottom;
            let inner_limits = limits.shrink(Size::new(pad_h, pad_v));
            let content_node = self
                .content
                .as_widget_mut()
                .layout(child_tree, renderer, &inner_limits)
                .move_to(Point::new(b_pad.left, b_pad.top));
            let intrinsic = Size::new(
                content_node.size().width + pad_h,
                content_node.size().height + pad_v,
            );
            let size = limits.resolve(self.cfg.width, self.cfg.height, intrinsic);
            return layout::Node::with_children(size, vec![content_node]);
        }

        if self.cfg.is_clipped {
            let b_h = b_pad.left + b_pad.right;
            let b_v = b_pad.top + b_pad.bottom;
            let clip_limits = limits.shrink(Size::new(b_h, b_v));
            let hint = self.content.as_widget().size_hint();
            let inner_w = if hint.width.is_fill() || self.cfg.align_x.is_some() {
                Length::Fill
            } else {
                Length::Shrink
            };
            let inner_h = if hint.height.is_fill() || self.cfg.align_y.is_some() {
                Length::Fill
            } else {
                Length::Shrink
            };

            let c_max_w = if self.cfg.clip_x && !inner_w.is_fill() {
                f32::INFINITY
            } else {
                clip_limits.max().width
            };
            let c_max_h = if self.cfg.clip_y && !inner_h.is_fill() {
                f32::INFINITY
            } else {
                clip_limits.max().height
            };
            let c_min_w = if self.cfg.clip_x && !inner_w.is_fill() {
                0.0
            } else {
                clip_limits.min().width
            };
            let c_min_h = if self.cfg.clip_y && !inner_h.is_fill() {
                0.0
            } else {
                clip_limits.min().height
            };

            let ctr_limits = layout::Limits::new(
                Size::new(c_min_w, c_min_h),
                Size::new(c_max_w, c_max_h),
            )
            .width(inner_w)
            .height(inner_h);

            let u_h = u_pad.left + u_pad.right;
            let u_v = u_pad.top + u_pad.bottom;
            let content_limits = ctr_limits.loose().shrink(Size::new(u_h, u_v));
            let mut content_node =
                self.content
                    .as_widget_mut()
                    .layout(child_tree, renderer, &content_limits);
            let csize = content_node.size();
            let padded_size = ctr_limits.resolve(
                inner_w,
                inner_h,
                Size::new(csize.width + u_h, csize.height + u_v),
            );
            let avail_w = (padded_size.width - u_h).max(0.0);
            let avail_h = (padded_size.height - u_v).max(0.0);
            let ax_off = match self.cfg.align_x {
                Some(alignment::Horizontal::Center) => ((avail_w - csize.width) * 0.5).max(0.0),
                Some(alignment::Horizontal::Right) => (avail_w - csize.width).max(0.0),
                _ => 0.0,
            };
            let ay_off = match self.cfg.align_y {
                Some(alignment::Vertical::Center) => ((avail_h - csize.height) * 0.5).max(0.0),
                Some(alignment::Vertical::Bottom) => (avail_h - csize.height).max(0.0),
                _ => 0.0,
            };
            content_node = content_node.move_to(Point::new(
                b_pad.left + u_pad.left + ax_off,
                b_pad.top + u_pad.top + ay_off,
            ));

            let clamped_w = padded_size
                .width
                .clamp(clip_limits.min().width, clip_limits.max().width);
            let clamped_h = padded_size
                .height
                .clamp(clip_limits.min().height, clip_limits.max().height);
            let size = limits.resolve(
                self.cfg.width,
                self.cfg.height,
                Size::new(clamped_w + b_h, clamped_h + b_v),
            );
            return layout::Node::with_children(size, vec![content_node]);
        }

        // Unclipped surface (with optional allow_overflow_x/y and integer-snapped align)
        let total_pad = Padding {
            top: b_pad.top + u_pad.top,
            right: b_pad.right + u_pad.right,
            bottom: b_pad.bottom + u_pad.bottom,
            left: b_pad.left + u_pad.left,
        };
        let pad_h = total_pad.left + total_pad.right;
        let pad_v = total_pad.top + total_pad.bottom;
        let base_inner = limits.shrink(Size::new(pad_h, pad_v));

        if self.cfg.align_x.is_some() || self.cfg.align_y.is_some() {
            let align_child_fill_w = self.cfg.align_x.is_some();
            let align_child_fill_h = self.cfg.align_y.is_some();
            let child_hint = self.content.as_widget().size();
            let inner_min_w = if self.cfg.allow_overflow_x && !align_child_fill_w && !child_hint.width.is_fill() {
                0.0
            } else {
                base_inner.min().width
            };
            let inner_min_h = if self.cfg.allow_overflow_y && !align_child_fill_h && !child_hint.height.is_fill() {
                0.0
            } else {
                base_inner.min().height
            };
            let inner_max_w = if self.cfg.allow_overflow_x && !align_child_fill_w && !child_hint.width.is_fill() {
                f32::INFINITY
            } else {
                base_inner.max().width
            };
            let inner_max_h = if self.cfg.allow_overflow_y && !align_child_fill_h && !child_hint.height.is_fill() {
                f32::INFINITY
            } else {
                base_inner.max().height
            };
            let align_limits = layout::Limits::new(
                Size::new(inner_min_w, inner_min_h),
                Size::new(inner_max_w, inner_max_h),
            );
            let loose = align_limits.loose();
            let mut content_node = self.content.as_widget_mut().layout(child_tree, renderer, &loose);
            let csize = content_node.size();
            let aligned_w = if self.cfg.align_x.is_some()
                && !matches!(self.cfg.width, Length::Shrink)
                && align_limits.max().width.is_finite()
            {
                align_limits.max().width.max(csize.width)
            } else {
                csize.width.clamp(align_limits.min().width, align_limits.max().width)
            };
            let aligned_h = if self.cfg.align_y.is_some()
                && !matches!(self.cfg.height, Length::Shrink)
                && align_limits.max().height.is_finite()
            {
                align_limits.max().height.max(csize.height)
            } else {
                csize.height.clamp(align_limits.min().height, align_limits.max().height)
            };
            let dx = match self.cfg.align_x {
                Some(alignment::Horizontal::Center) => ((aligned_w - csize.width) * 0.5).round(),
                Some(alignment::Horizontal::Right) => (aligned_w - csize.width).round(),
                _ => 0.0,
            };
            let dy = match self.cfg.align_y {
                Some(alignment::Vertical::Center) => ((aligned_h - csize.height) * 0.5).round(),
                Some(alignment::Vertical::Bottom) => (aligned_h - csize.height).round(),
                _ => 0.0,
            };
            content_node = content_node.move_to(Point::new(
                total_pad.left + dx.max(0.0),
                total_pad.top + dy.max(0.0),
            ));
            let size = limits.resolve(
                self.cfg.width,
                self.cfg.height,
                Size::new(aligned_w + pad_h, aligned_h + pad_v),
            );
            return layout::Node::with_children(size, vec![content_node]);
        }

        let child_hint = self.content.as_widget().size();
        // True container boxes (not same-element layout/control delegates) pass loose `(0, 0)` min
        // constraints to their child, matching `iced::widget::Container::layout` (`&limits.loose()`)
        // and `IssBox`'s aligned branch so adding `hover:`/`shadow-lg` never stretches fixed children.
        let loose_child = !self.cfg.content_is_layout_delegate;
        let inner_min_w = if loose_child || (self.cfg.allow_overflow_x && !child_hint.width.is_fill()) {
            0.0
        } else {
            base_inner.min().width
        };
        let inner_min_h = if loose_child || (self.cfg.allow_overflow_y && !child_hint.height.is_fill()) {
            0.0
        } else {
            base_inner.min().height
        };
        let inner_max_w = if self.cfg.allow_overflow_x && !child_hint.width.is_fill() {
            f32::INFINITY
        } else {
            base_inner.max().width
        };
        let inner_max_h = if self.cfg.allow_overflow_y && !child_hint.height.is_fill() {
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
            .as_widget_mut()
            .layout(child_tree, renderer, &inner_limits)
            .move_to(Point::new(total_pad.left, total_pad.top));
        let intrinsic = Size::new(
            content_node.size().width + pad_h,
            content_node.size().height + pad_v,
        );
        let size = limits.resolve(self.cfg.width, self.cfg.height, intrinsic);
        layout::Node::with_children(size, vec![content_node])
    }

    pub(super) fn layout_with_margin(
        &mut self,
        child_tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> (layout::Node, Size)
    where
        Renderer: iced::advanced::Renderer,
    {
        if !self.cfg.has_margin && self.cfg.margin_auto_mask == 0 {
            let snode = self.layout_surface(child_tree, renderer, limits);
            let sz = snode.size();
            return (snode, sz);
        }

        let [mt, mr, mb, ml] = self.cfg.margin;
        let inner_hint = self.surface_size_hint();
        let am = self.cfg.margin_auto_mask;
        let auto_t = (am & 1) != 0;
        let auto_r = (am & 2) != 0;
        let auto_b = (am & 4) != 0;
        let auto_l = (am & 8) != 0;

        if am != 0 {
            let outer_w = if auto_l || auto_r || inner_hint.width.is_fill() || self.cfg.is_flex_1 {
                Length::Fill
            } else {
                Length::Shrink
            };
            let outer_h = if auto_t || auto_b || inner_hint.height.is_fill() {
                Length::Fill
            } else {
                Length::Shrink
            };
            let outer_limits = limits.width(outer_w).height(outer_h);
            let fixed_h_margin = (if auto_l { 0.0 } else { ml }) + (if auto_r { 0.0 } else { mr });
            let fixed_v_margin = (if auto_t { 0.0 } else { mt }) + (if auto_b { 0.0 } else { mb });
            let avail_w = if outer_limits.max().width.is_finite() {
                (outer_limits.max().width - fixed_h_margin).max(0.0)
            } else {
                f32::INFINITY
            };
            let avail_h = if outer_limits.max().height.is_finite() {
                (outer_limits.max().height - fixed_v_margin).max(0.0)
            } else {
                f32::INFINITY
            };
            let loose = layout::Limits::new(Size::ZERO, Size::new(avail_w, avail_h));
            let snode = self.layout_surface(child_tree, renderer, &loose);
            let ssz = snode.size();

            let aligned_w = if (auto_l || auto_r) && outer_limits.max().width.is_finite() {
                outer_limits.max().width.max(ssz.width + fixed_h_margin)
            } else {
                (ssz.width + fixed_h_margin)
                    .clamp(outer_limits.min().width, outer_limits.max().width)
            };
            let aligned_h = if (auto_t || auto_b) && outer_limits.max().height.is_finite() {
                outer_limits.max().height.max(ssz.height + fixed_v_margin)
            } else {
                (ssz.height + fixed_v_margin)
                    .clamp(outer_limits.min().height, outer_limits.max().height)
            };

            let dx = match (auto_l, auto_r) {
                (true, true) => ((aligned_w - ssz.width) * 0.5).round().max(0.0),
                (true, false) => (aligned_w - ssz.width - mr).round().max(0.0),
                (false, true) => ml,
                (false, false) => ml,
            };
            let dy = match (auto_t, auto_b) {
                (true, true) => ((aligned_h - ssz.height) * 0.5).round().max(0.0),
                (true, false) => (aligned_h - ssz.height - mb).round().max(0.0),
                (false, true) => mt,
                (false, false) => mt,
            };

            let outer_size = outer_limits.resolve(outer_w, outer_h, Size::new(aligned_w, aligned_h));
            (snode.move_to(Point::new(dx, dy)), outer_size)
        } else {
            let outer_w = if inner_hint.width.is_fill() || self.cfg.is_flex_1 {
                Length::Fill
            } else {
                Length::Shrink
            };
            let outer_h = if inner_hint.height.is_fill() {
                Length::Fill
            } else {
                Length::Shrink
            };
            let outer_limits = limits.width(outer_w).height(outer_h);
            let sum_h = ml + mr;
            let sum_v = mt + mb;
            let inner_limits = if sum_h >= 0.0 && sum_v >= 0.0 {
                outer_limits.shrink(Size::new(sum_h, sum_v))
            } else {
                // Support negative margins cleanly:
                // - For `w-full` / definite percentage width, CSS keeps the box width equal to
                //   parent width and shifts via margin;
                // - For `block` / `w-auto` fill boxes, negative horizontal margins expand the box!
                let explicit_full_w = matches!(
                    self.cfg.style_width,
                    Some(IssLength::Full | IssLength::Percent(_) | IssLength::Fraction(_, _))
                );
                let explicit_full_h = matches!(
                    self.cfg.style_height,
                    Some(IssLength::Full | IssLength::Percent(_) | IssLength::Fraction(_, _))
                );
                let max_w = if outer_limits.max().width.is_finite() {
                    if explicit_full_w && sum_h < 0.0 {
                        outer_limits.max().width
                    } else {
                        (outer_limits.max().width - sum_h).max(0.0)
                    }
                } else {
                    f32::INFINITY
                };
                let max_h = if outer_limits.max().height.is_finite() {
                    if explicit_full_h && sum_v < 0.0 {
                        outer_limits.max().height
                    } else {
                        (outer_limits.max().height - sum_v).max(0.0)
                    }
                } else {
                    f32::INFINITY
                };
                let min_w = if outer_w.is_fill() && max_w.is_finite() {
                    max_w
                } else {
                    (outer_limits.min().width - sum_h.max(0.0)).max(0.0).min(max_w)
                };
                let min_h = if outer_h.is_fill() && max_h.is_finite() {
                    max_h
                } else {
                    (outer_limits.min().height - sum_v.max(0.0)).max(0.0).min(max_h)
                };
                layout::Limits::new(Size::new(min_w, min_h), Size::new(max_w, max_h))
            };
            let snode = self.layout_surface(child_tree, renderer, &inner_limits);
            let ssz = snode.size();
            let outer_size = outer_limits.resolve(
                outer_w,
                outer_h,
                Size::new((ssz.width + sum_h).max(0.0), (ssz.height + sum_v).max(0.0)),
            );
            (snode.move_to(Point::new(ml, mt)), outer_size)
        }
    }

}
