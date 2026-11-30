//! Unified single-allocation [`IssBox`] widget consolidating all custom ISS layout, surface,
//! clipping, ring, sizing, aspect-ratio, margin, visibility, isolation, positioning, and
//! container-item metadata features into ONE `Box<dyn Widget>` allocation (instead of 4 to 8
//! nested wrapper widgets).

use iced::advanced::image as adv_image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::alignment;
use iced::border::Border;
use iced::widget::image as widget_image;
use iced::{
    event, mouse, Background, Color, Element, Event, Length, Padding, Point, Rectangle, Shadow,
    Size, Vector,
};

use iss_core::{
    BorderStyle, BreakEdge, BreakInside, Clear, ColdBackground, ColdEffects, ColdFilters,
    ColdTransforms, Cursor, Float, IssLength, IssOffset, MixBlendMode, OutlineStyle,
    OverscrollBehavior, PointerEvents, ShadowPreset, StateStyle, Visibility,
};

use crate::decorators::{
    clamp_radii_to_clip_stack, corners_to_radius, current_z_pass, has_active_rounded_clip,
    subtree_has_escaping_z, ChildClampRadiusGuard, RoundedClipGuard, RoundedClipRect, ZPassGuard,
};
use crate::flex_grid::FlexGridItemMeta;
use crate::interactivity::{
    cursor_with_custom_to_iced_interaction, is_pointer_events_suppressed,
    subtree_has_pointer_events_auto, PointerEventsGuard,
};

/// Unified tree state stored on [`IssBox`] and read directly by [`crate::IssFlex`],
/// [`crate::IssGrid`], [`crate::IssColumns`], [`crate::IssFloatFlow`], and
/// [`crate::decorators::IssStack`].
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IssItemMeta {
    pub(crate) has_position: bool,
    pub(crate) is_relative: bool,
    pub(crate) z_index: i16,
    pub(crate) z_explicit: bool,
    pub(crate) isolated: bool,
    pub(crate) has_mix_blend: bool,
    pub(crate) has_backdrop_filter: bool,
    pub(crate) has_pointer_events_auto: bool,
    pub(crate) float: Option<Float>,
    pub(crate) clear: Option<Clear>,
    pub(crate) break_before: Option<BreakEdge>,
    pub(crate) break_after: Option<BreakEdge>,
    pub(crate) break_inside: Option<BreakInside>,
    pub(crate) margin_bottom: f32,
    pub(crate) has_flex_grid: bool,
    pub(crate) flex_grid: FlexGridItemMeta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PosMode {
    None,
    Relative,
    Absolute,
}

/// Complete configuration for one unified [`IssBox`] widget.
pub(crate) struct IssBoxConfig {
    // Surface box
    pub(crate) width: Length,
    pub(crate) height: Length,
    pub(crate) max_width: f32,
    pub(crate) max_height: f32,
    pub(crate) border_pad: Padding,
    pub(crate) user_pad: Padding,
    pub(crate) align_x: Option<alignment::Horizontal>,
    pub(crate) align_y: Option<alignment::Vertical>,
    pub(crate) background: Option<Color>,
    pub(crate) cold_bg: Option<ColdBackground>,
    pub(crate) cold_effects: Option<ColdEffects>,
    pub(crate) cold_filters: Option<ColdFilters>,
    pub(crate) cold_transforms: Option<ColdTransforms>,
    pub(crate) transform_arbitrary: Option<String>,
    pub(crate) shadow_preset: Option<ShadowPreset>,
    pub(crate) opacity: f32,
    pub(crate) border_widths: [f32; 4],
    pub(crate) border_colors: [Color; 4],
    pub(crate) border_style: BorderStyle,
    pub(crate) border_radius: [f32; 4],
    pub(crate) shadow: Shadow,
    pub(crate) text_color: Option<Color>,

    // Outline (`outline-*` / `outline-offset-*`)
    pub(crate) outline: Option<(f32, OutlineStyle, Color, f32)>,

    // Clipping / Overflow / Scroll
    pub(crate) is_scrollable: bool,
    pub(crate) is_clipped: bool,
    pub(crate) clip_x: bool,
    pub(crate) clip_y: bool,
    pub(crate) clip_rounded: bool,
    pub(crate) allow_overflow_x: bool,
    pub(crate) allow_overflow_y: bool,
    pub(crate) overscroll_x: Option<OverscrollBehavior>,
    pub(crate) overscroll_y: Option<OverscrollBehavior>,

    // Sizing / Aspect ratio constraints
    pub(crate) aspect_ratio: Option<f32>,
    pub(crate) needs_sized: bool,
    pub(crate) style_width: Option<IssLength>,
    pub(crate) style_height: Option<IssLength>,
    pub(crate) min_width: Option<IssLength>,
    pub(crate) max_width_len: Option<IssLength>,
    pub(crate) min_height: Option<IssLength>,
    pub(crate) max_height_len: Option<IssLength>,
    pub(crate) content_extra: Size,
    pub(crate) flex_grow: bool,
    pub(crate) is_flex_1: bool,
    pub(crate) abs_stretch_x: bool,
    pub(crate) abs_stretch_y: bool,

    // Ring, Inset Ring & Visibility
    pub(crate) ring_width: f32,
    pub(crate) ring_color: Color,
    pub(crate) ring_inset: bool,
    pub(crate) inset_ring_width: f32,
    pub(crate) inset_ring_color: Option<Color>,
    pub(crate) visibility: Visibility,

    // Outer Margin
    pub(crate) margin: [f32; 4],
    pub(crate) has_margin: bool,
    pub(crate) margin_auto_mask: u8,

    // Positioning
    pub(crate) pos_mode: PosMode,
    pub(crate) pos_top: Option<IssOffset>,
    pub(crate) pos_right: Option<IssOffset>,
    pub(crate) pos_bottom: Option<IssOffset>,
    pub(crate) pos_left: Option<IssOffset>,

    // Section 13: Interactivity (#165 cursor, #167 pointer-events) & hover overlay
    pub(crate) cursor: Option<Cursor>,
    pub(crate) cursor_custom: Option<String>,
    pub(crate) hover_cursor: Option<Cursor>,
    pub(crate) hover_state: Option<Box<StateStyle>>,
    pub(crate) pointer_events: Option<PointerEvents>,

    // Unified child metadata for parent containers
    pub(crate) meta: IssItemMeta,
}

#[inline]
fn scale_color_alpha(mut c: Color, opacity: f32) -> Color {
    if opacity < 0.999 {
        c.a = (c.a * opacity).clamp(0.0, 1.0);
    }
    c
}

/// Returns `true` if any descendant within the current isolation boundary uses `mix-blend-mode != normal`
/// or an active `backdrop-filter`.
pub(crate) fn subtree_needs_backdrop(tree: &Tree) -> bool {
    if tree.tag == tree::Tag::of::<IssItemMeta>() {
        let meta = tree.state.downcast_ref::<IssItemMeta>();
        if meta.has_mix_blend || meta.has_backdrop_filter {
            return true;
        }
        if meta.isolated {
            return false;
        }
    }
    for child in &tree.children {
        if subtree_needs_backdrop(child) {
            return true;
        }
    }
    false
}

/// Unified single-allocation ISS container widget.
pub struct IssBox<'a, Message, Theme, Renderer> {
    content: Element<'a, Message, Theme, Renderer>,
    cfg: IssBoxConfig,
}

impl<'a, Message, Theme, Renderer> IssBox<'a, Message, Theme, Renderer> {
    pub(crate) fn new(content: Element<'a, Message, Theme, Renderer>, cfg: IssBoxConfig) -> Self {
        Self { content, cfg }
    }

    #[inline]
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
    fn blocks_overscroll(behavior: Option<OverscrollBehavior>) -> bool {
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
    fn active_zoom(&self) -> Option<f32> {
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
    fn box_size_hint(&self) -> Size<Length> {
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

    fn axis_clip_bounds(&self, bounds: Rectangle, viewport: &Rectangle) -> Option<Rectangle> {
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

    fn uniform_border_width(&self) -> Option<f32> {
        let [t, r, b, l] = self.cfg.border_widths;
        if (t - r).abs() < 1e-4 && (r - b).abs() < 1e-4 && (b - l).abs() < 1e-4 {
            Some(t)
        } else {
            None
        }
    }

    fn layout_surface(
        &self,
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
        &self,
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
                .as_widget()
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
                    .as_widget()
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
            let mut content_node = self.content.as_widget().layout(child_tree, renderer, &loose);
            let csize = content_node.size();
            let aligned_w = if self.cfg.align_x.is_some() && align_limits.max().width.is_finite() {
                align_limits.max().width.max(csize.width)
            } else {
                csize.width.clamp(align_limits.min().width, align_limits.max().width)
            };
            let aligned_h = if self.cfg.align_y.is_some() && align_limits.max().height.is_finite() {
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
        let inner_min_w = if self.cfg.allow_overflow_x && !child_hint.width.is_fill() {
            0.0
        } else {
            base_inner.min().width
        };
        let inner_min_h = if self.cfg.allow_overflow_y && !child_hint.height.is_fill() {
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
            .as_widget()
            .layout(child_tree, renderer, &inner_limits)
            .move_to(Point::new(total_pad.left, total_pad.top));
        let intrinsic = Size::new(
            content_node.size().width + pad_h,
            content_node.size().height + pad_v,
        );
        let size = limits.resolve(self.cfg.width, self.cfg.height, intrinsic);
        layout::Node::with_children(size, vec![content_node])
    }

    fn layout_with_margin(
        &self,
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

    #[inline]
    fn has_uniform_solid_border(&self) -> Option<(f32, Color)> {
        if self.cfg.border_style != BorderStyle::Solid {
            return None;
        }
        let bw = self.uniform_border_width()?;
        let c = self.cfg.border_colors;
        let same_col = (c[0].r - c[1].r).abs() < 1e-4
            && (c[0].g - c[1].g).abs() < 1e-4
            && (c[0].b - c[1].b).abs() < 1e-4
            && (c[0].a - c[1].a).abs() < 1e-4
            && (c[1].r - c[2].r).abs() < 1e-4
            && (c[1].g - c[2].g).abs() < 1e-4
            && (c[1].b - c[2].b).abs() < 1e-4
            && (c[1].a - c[2].a).abs() < 1e-4
            && (c[2].r - c[3].r).abs() < 1e-4
            && (c[2].g - c[3].g).abs() < 1e-4
            && (c[2].b - c[3].b).abs() < 1e-4
            && (c[2].a - c[3].a).abs() < 1e-4;
        if same_col {
            Some((bw, c[0]))
        } else {
            None
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_and_ring(
        &self,
        child_tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        surface_layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        if self.cfg.opacity <= 0.001 {
            return;
        }
        let raw_bounds = surface_layout.bounds();
        let snap_for_outline_or_styled_border = self.cfg.outline.is_some()
            || matches!(
                self.cfg.border_style,
                BorderStyle::Dashed | BorderStyle::Dotted | BorderStyle::Double
            );
        let bounds = if snap_for_outline_or_styled_border {
            let x0 = raw_bounds.x.round();
            let y0 = raw_bounds.y.round();
            let x1 = (raw_bounds.x + raw_bounds.width).round();
            let y1 = (raw_bounds.y + raw_bounds.height).round();
            Rectangle {
                x: x0,
                y: y0,
                width: (x1 - x0).max(0.0),
                height: (y1 - y0).max(0.0),
            }
        } else {
            raw_bounds
        };
        if !bounds.width.is_finite()
            || !bounds.height.is_finite()
            || bounds.width <= 0.0
            || bounds.height <= 0.0
        {
            return;
        }

        let tr_opt = self.cfg.cold_transforms.as_ref();
        let zoom_opt = self.active_zoom();
        let has_transform = tr_opt.is_some_and(ColdTransforms::has_active_transform);
        let eff_bounds = match zoom_opt {
            Some(z) => Rectangle {
                x: bounds.x,
                y: bounds.y,
                width: (bounds.width * z).round(),
                height: (bounds.height * z).round(),
            },
            None => bounds,
        };

        let draw_with_zoom_and_effects = |r: &mut Renderer, vp: &Rectangle| {
            let _persp_guard = tr_opt
                .and_then(|tr| crate::transforms::perspective_ctx_for_container(tr, eff_bounds))
                .map(|ctx| crate::transforms::PerspectiveGuard::push(Some(ctx)));

            if let Some(z) = zoom_opt {
                if crate::transforms::draw_subtree_with_zoom(r, bounds, z, |zr, zvp| {
                    self.draw_surface_with_blend(
                        child_tree,
                        zr,
                        theme,
                        style,
                        surface_layout,
                        bounds,
                        cursor,
                        zvp,
                    );
                }) {
                    return;
                }
            }

            self.draw_surface_with_blend(
                child_tree,
                r,
                theme,
                style,
                surface_layout,
                bounds,
                cursor,
                vp,
            );
        };

        if has_transform {
            let tr = tr_opt.expect("checked");
            if crate::transforms::draw_subtree_with_transform(
                renderer,
                eff_bounds,
                tr,
                self.cfg.transform_arbitrary.as_deref(),
                viewport,
                draw_with_zoom_and_effects,
            ) {
                return;
            }
        }

        draw_with_zoom_and_effects(renderer, viewport);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_with_blend(
        &self,
        child_tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        surface_layout: Layout<'_>,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        let mix_blend = self
            .cfg
            .cold_effects
            .as_ref()
            .and_then(ColdEffects::mix_blend_mode)
            .filter(|&m| m != MixBlendMode::Normal);

        if let Some(mode) = mix_blend {
            if crate::effects::draw_with_mix_blend(renderer, bounds, mode, viewport, |r, vp| {
                self.draw_surface_layered(
                    child_tree,
                    r,
                    theme,
                    style,
                    surface_layout,
                    bounds,
                    cursor,
                    vp,
                );
            }) {
                return;
            }
        }

        self.draw_surface_layered(
            child_tree,
            renderer,
            theme,
            style,
            surface_layout,
            bounds,
            cursor,
            viewport,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_layered(
        &self,
        child_tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        surface_layout: Layout<'_>,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        // CSS `opacity: 0` hides the entire subtree on ALL backends (both `tiny-skia` and `wgpu`)
        // without allocating an offscreen surface.
        if self.cfg.opacity <= 1e-4 {
            return;
        }
        let has_mask = self
            .cfg
            .cold_effects
            .as_ref()
            .is_some_and(ColdEffects::has_active_mask);
        let has_element_filter = self
            .cfg
            .cold_filters
            .as_ref()
            .is_some_and(ColdFilters::has_active_element_filter);
        let needs_subtree_layer = self.cfg.opacity < 0.999 || has_mask || has_element_filter;

        // If this element has BOTH a backdrop-filter AND an offscreen subtree layer (opacity/mask/filter),
        // flush the active backdrop BEFORE swapping to the offscreen subtree renderer.
        #[cfg(feature = "tiny-skia")]
        let flushed_backdrop = {
            let has_backdrop_filter = self
                .cfg
                .cold_filters
                .as_ref()
                .is_some_and(ColdFilters::has_active_backdrop_filter);
            if has_backdrop_filter && needs_subtree_layer && crate::effects::has_active_backdrop() {
                crate::effects::flush_active_backdrop(renderer)
            } else {
                false
            }
        };
        #[cfg(not(feature = "tiny-skia"))]
        let flushed_backdrop = false;

        if has_element_filter {
            let filters = self.cfg.cold_filters.as_ref().expect("checked");
            let current_color = self.cfg.text_color.unwrap_or(style.text_color);
            if crate::filters::draw_subtree_with_filters(
                renderer,
                bounds,
                self.cfg.border_widths,
                self.cfg.border_radius,
                self.cfg.user_pad,
                current_color,
                self.cfg.opacity,
                self.cfg.cold_effects.as_ref(),
                filters,
                viewport,
                |r, vp| {
                    self.draw_surface_maybe_backdrop(
                        child_tree,
                        r,
                        theme,
                        style,
                        surface_layout,
                        bounds,
                        cursor,
                        vp,
                        1.0,
                        flushed_backdrop,
                    );
                },
            ) {
                return;
            }
        } else if needs_subtree_layer
            && crate::effects::draw_subtree_with_opacity_and_mask(
                renderer,
                bounds,
                self.cfg.border_widths,
                self.cfg.border_radius,
                self.cfg.user_pad,
                self.cfg.opacity,
                self.cfg.cold_effects.as_ref(),
                viewport,
                |r, vp| {
                    self.draw_surface_maybe_backdrop(
                        child_tree,
                        r,
                        theme,
                        style,
                        surface_layout,
                        bounds,
                        cursor,
                        vp,
                        1.0,
                        flushed_backdrop,
                    );
                },
            )
        {
            return;
        }

        let fallback_opacity = if needs_subtree_layer {
            self.cfg.opacity
        } else {
            1.0
        };
        self.draw_surface_maybe_backdrop(
            child_tree,
            renderer,
            theme,
            style,
            surface_layout,
            bounds,
            cursor,
            viewport,
            fallback_opacity,
            flushed_backdrop,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_maybe_backdrop(
        &self,
        child_tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        surface_layout: Layout<'_>,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        fallback_opacity: f32,
        flushed_backdrop: bool,
    ) where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        let starts_backdrop = subtree_needs_backdrop(child_tree)
            && (self.cfg.meta.isolated || !crate::effects::has_active_backdrop());

        if starts_backdrop {
            let clip_radii = if self.cfg.clip_rounded {
                Some(clamp_radii_to_clip_stack(bounds, self.cfg.border_radius))
            } else {
                None
            };
            if crate::effects::run_backdrop_group_clipped(
                renderer,
                bounds,
                clip_radii,
                viewport,
                |r, vp| {
                    self.draw_surface_raw(
                        child_tree,
                        r,
                        theme,
                        style,
                        surface_layout,
                        bounds,
                        cursor,
                        vp,
                        fallback_opacity,
                        flushed_backdrop,
                    );
                },
            ) {
                return;
            }
        }

        self.draw_surface_raw(
            child_tree,
            renderer,
            theme,
            style,
            surface_layout,
            bounds,
            cursor,
            viewport,
            fallback_opacity,
            flushed_backdrop,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_surface_raw(
        &self,
        child_tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        surface_layout: Layout<'_>,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        fallback_opacity: f32,
        flushed_backdrop: bool,
    ) where
        Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        let hovered_state = self
            .cfg
            .hover_state
            .as_deref()
            .filter(|_| cursor.is_over(bounds));
        let fallback_opacity = hovered_state
            .and_then(|hs| hs.opacity)
            .map_or(fallback_opacity, |op| op.clamp(0.0, 1.0));
        let resolved_text_color = hovered_state
            .and_then(|hs| hs.text_color)
            .map(crate::to_iced_color)
            .or(self.cfg.text_color)
            .unwrap_or(style.text_color);
        let child_style = renderer::Style {
            text_color: scale_color_alpha(resolved_text_color, fallback_opacity),
        };
        let content_layout = surface_layout.children().next().unwrap();
        let has_active_backdrop = self
            .cfg
            .cold_filters
            .as_ref()
            .is_some_and(ColdFilters::has_active_backdrop_filter);
        // Snap backdrop-filter surfaces to Blink integer pixel bounds (`ToPixelSnappedRect`)
        // so the filtered backdrop image, translucent surface quad, and 1px borders align 1:1.
        let bounds = if has_active_backdrop {
            let sx = bounds.x.round();
            let sy = bounds.y.round();
            let sw = ((bounds.x + bounds.width).round() - sx).max(0.0);
            let sh = ((bounds.y + bounds.height).round() - sy).max(0.0);
            Rectangle {
                x: sx,
                y: sy,
                width: sw,
                height: sh,
            }
        } else {
            bounds
        };
        let eff_radius = clamp_radii_to_clip_stack(bounds, self.cfg.border_radius);

        // Real frosted-glass `backdrop-filter` painted BEFORE the element's own surface & children.
        if has_active_backdrop {
            let filters = self.cfg.cold_filters.as_ref().expect("checked");
            crate::filters::draw_backdrop_filter(
                renderer,
                bounds,
                eff_radius,
                filters,
                !flushed_backdrop,
            );
        }
        let [bt, br, bb, bl] = self.cfg.border_widths;
        let inner_bounds = Rectangle {
            x: bounds.x + bl,
            y: bounds.y + bt,
            width: (bounds.width - bl - br).max(0.0),
            height: (bounds.height - bt - bb).max(0.0),
        };
        let inner_radius = [
            (eff_radius[0] - bt.max(bl)).max(0.0),
            (eff_radius[1] - bt.max(br)).max(0.0),
            (eff_radius[2] - bb.max(br)).max(0.0),
            (eff_radius[3] - bb.max(bl)).max(0.0),
        ];

        // Custom / colored / multi-layer outer box shadows via `effects.rs`.
        let custom_outer = crate::effects::needs_custom_outer_shadow(
            self.cfg.shadow_preset,
            self.cfg.cold_effects.as_ref(),
        );
        if custom_outer {
            if let Some(preset) = self.cfg.shadow_preset {
                let layers = crate::effects::resolve_outer_shadow_layers(
                    preset,
                    self.cfg.cold_effects.as_ref(),
                    resolved_text_color,
                    fallback_opacity,
                );
                crate::effects::draw_outer_shadows(renderer, bounds, eff_radius, &layers);
            }
        }
        let quad_shadow = if custom_outer {
            Shadow::default()
        } else {
            Shadow {
                color: scale_color_alpha(self.cfg.shadow.color, fallback_opacity),
                ..self.cfg.shadow
            }
        };
        let has_shadow = quad_shadow.color.a > 0.0;
        let bg_color = hovered_state
            .and_then(|hs| hs.bg)
            .map(crate::to_iced_color)
            .or(self.cfg.background)
            .map(|c| scale_color_alpha(c, fallback_opacity));
        let border_colors = match hovered_state.and_then(|hs| hs.border_color) {
            Some(hc) => [scale_color_alpha(crate::to_iced_color(hc), fallback_opacity); 4],
            None => self
                .cfg
                .border_colors
                .map(|c| scale_color_alpha(c, fallback_opacity)),
        };
        let bg_blend = self
            .cfg
            .cold_effects
            .as_ref()
            .and_then(ColdEffects::bg_blend_mode);

        let inset_layers = self
            .cfg
            .cold_effects
            .as_ref()
            .map(|ef| {
                crate::effects::resolve_inset_shadow_layers(ef, resolved_text_color, fallback_opacity)
            })
            .unwrap_or_default();
        let effective_inset_ring_color = self
            .cfg
            .inset_ring_color
            .unwrap_or(resolved_text_color);
        let has_inset_ring_or_shadow = !inset_layers.is_empty()
            || (self.cfg.inset_ring_width > 0.0 && effective_inset_ring_color.a > 0.0)
            || (self.cfg.ring_inset && self.cfg.ring_width > 0.0 && self.cfg.ring_color.a > 0.0);

        let draw_inset_effects = |renderer: &mut Renderer| {
            if !inset_layers.is_empty() {
                crate::effects::draw_inset_shadows(renderer, inner_bounds, inner_radius, &inset_layers);
            }
            if self.cfg.inset_ring_width > 0.0 && effective_inset_ring_color.a > 0.0 {
                let col = scale_color_alpha(effective_inset_ring_color, fallback_opacity);
                crate::effects::draw_inset_ring(
                    renderer,
                    inner_bounds,
                    inner_radius,
                    self.cfg.inset_ring_width,
                    col,
                );
            }
            if self.cfg.ring_inset && self.cfg.ring_width > 0.0 {
                let col = scale_color_alpha(self.cfg.ring_color, fallback_opacity);
                crate::effects::draw_inset_ring(
                    renderer,
                    inner_bounds,
                    inner_radius,
                    self.cfg.ring_width,
                    col,
                );
            }
        };

        let draw_content = |renderer: &mut Renderer, vp: &Rectangle| {
            let _child_r = if has_active_rounded_clip() {
                Some(ChildClampRadiusGuard::set_for_bounds(content_layout.bounds()))
            } else {
                None
            };
            self.content.as_widget().draw(
                child_tree,
                renderer,
                theme,
                &child_style,
                content_layout,
                cursor,
                vp,
            );
        };

        let has_custom_bg = self.cfg.cold_bg.is_some();

        if !self.cfg.clip_rounded && !(self.cfg.clip_x || self.cfg.clip_y) {
            if !has_custom_bg && !has_inset_ring_or_shadow {
                if let Some((bw, _)) = self.has_uniform_solid_border() {
                    let bcol = border_colors[0];
                    if bg_color.is_some() || (bw > 0.0 && bcol.a > 0.0) || has_shadow {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds,
                                border: Border {
                                    color: bcol,
                                    width: bw,
                                    radius: corners_to_radius(eff_radius),
                                },
                                shadow: quad_shadow,
                            },
                            bg_color
                                .map(Background::Color)
                                .unwrap_or(Background::Color(Color::TRANSPARENT)),
                        );
                    }
                    draw_content(renderer, viewport);
                } else {
                    if bg_color.is_some() || has_shadow {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds,
                                border: Border {
                                    color: Color::TRANSPARENT,
                                    width: 0.0,
                                    radius: corners_to_radius(eff_radius),
                                },
                                shadow: quad_shadow,
                            },
                            bg_color
                                .map(Background::Color)
                                .unwrap_or(Background::Color(Color::TRANSPARENT)),
                        );
                    }
                    draw_content(renderer, viewport);
                    crate::borders::draw_borders(
                        renderer,
                        bounds,
                        self.cfg.border_widths,
                        border_colors,
                        eff_radius,
                        self.cfg.border_style,
                        viewport,
                    );
                }
            } else {
                if has_custom_bg {
                    crate::backgrounds::draw_background(
                        renderer,
                        bounds,
                        self.cfg.border_widths,
                        self.cfg.user_pad,
                        eff_radius,
                        bg_color,
                        quad_shadow,
                        self.cfg.cold_bg.as_ref(),
                        bg_blend,
                        fallback_opacity,
                    );
                } else if bg_color.is_some() || has_shadow {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds,
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: corners_to_radius(eff_radius),
                            },
                            shadow: quad_shadow,
                        },
                        bg_color
                            .map(Background::Color)
                            .unwrap_or(Background::Color(Color::TRANSPARENT)),
                    );
                }
                draw_inset_effects(renderer);
                let skip_layer_for_backdrop =
                    crate::effects::has_active_backdrop() && subtree_needs_backdrop(child_tree);
                #[cfg(feature = "tiny-skia")]
                if has_custom_bg && skip_layer_for_backdrop {
                    crate::effects::flush_active_backdrop(renderer);
                }
                // `iced_tiny_skia` paints all quads in a layer before images. Because custom
                // backgrounds (gradients/images) and inset shadows/rings emit raster images,
                // children must render in a new layer so child quads (backgrounds, outlines,
                // text underlines) paint above the parent's background/inset-shadow image.
                if (has_custom_bg || has_inset_ring_or_shadow) && !skip_layer_for_backdrop {
                    renderer.with_layer(*viewport, |renderer| {
                        draw_content(renderer, viewport);
                    });
                } else {
                    draw_content(renderer, viewport);
                }
                crate::borders::draw_borders(
                    renderer,
                    bounds,
                    self.cfg.border_widths,
                    border_colors,
                    eff_radius,
                    self.cfg.border_style,
                    viewport,
                );
            }
        } else {
            // Clipped / rounded-clipped / scrollable path:
            if has_custom_bg {
                crate::backgrounds::draw_background(
                    renderer,
                    bounds,
                    self.cfg.border_widths,
                    self.cfg.user_pad,
                    eff_radius,
                    bg_color,
                    quad_shadow,
                    self.cfg.cold_bg.as_ref(),
                    bg_blend,
                    fallback_opacity,
                );
            } else if bg_color.is_some() || has_shadow {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: corners_to_radius(eff_radius),
                        },
                        shadow: quad_shadow,
                    },
                    bg_color
                        .map(Background::Color)
                        .unwrap_or(Background::Color(Color::TRANSPARENT)),
                );
            }

            draw_inset_effects(renderer);

            let skip_layer_for_backdrop =
                crate::effects::has_active_backdrop() && subtree_needs_backdrop(child_tree);
            // Flush custom background images onto the active backdrop before drawing child quads so
            // `iced_tiny_skia` does not paint child quads underneath the background image.
            #[cfg(feature = "tiny-skia")]
            if has_custom_bg && skip_layer_for_backdrop {
                crate::effects::flush_active_backdrop(renderer);
            }
            if self.cfg.clip_rounded {
                if let Some(clip_bounds) = inner_bounds.intersection(viewport) {
                    let _guard = RoundedClipGuard::push(RoundedClipRect {
                        bounds: inner_bounds,
                        radius: inner_radius,
                    });
                    if skip_layer_for_backdrop {
                        draw_content(renderer, &clip_bounds);
                    } else {
                        renderer.with_layer(clip_bounds, |renderer| {
                            draw_content(renderer, &clip_bounds);
                        });
                    }
                }
            } else if self.cfg.clip_x || self.cfg.clip_y {
                if let Some(clip_bounds) = self.axis_clip_bounds(inner_bounds, viewport) {
                    if skip_layer_for_backdrop {
                        draw_content(renderer, &clip_bounds);
                    } else {
                        renderer.with_layer(clip_bounds, |renderer| {
                            draw_content(renderer, &clip_bounds);
                        });
                    }
                }
            } else if (has_custom_bg || has_inset_ring_or_shadow) && !skip_layer_for_backdrop {
                renderer.with_layer(*viewport, |renderer| {
                    draw_content(renderer, viewport);
                });
            } else {
                draw_content(renderer, viewport);
            }

            crate::borders::draw_borders(
                renderer,
                bounds,
                self.cfg.border_widths,
                border_colors,
                eff_radius,
                self.cfg.border_style,
                viewport,
            );
        }

        // CSS outline (`outline-*` + `outline-offset-*`) drawn outside border box with zero layout shift
        if let Some((ow, ostyle, ocol, ooffset)) = self.cfg.outline {
            crate::borders::draw_outline(
                renderer,
                bounds,
                self.cfg.border_radius,
                ow,
                ostyle,
                scale_color_alpha(ocol, fallback_opacity),
                ooffset,
                viewport,
            );
        }

        // Outer ring (`ring-*` when not `ring-inset`) drawn outside border box with zero layout shift
        if !self.cfg.ring_inset && self.cfg.ring_width > 0.0 && self.cfg.ring_color.a > 0.0 {
            let expanded = bounds.expand(self.cfg.ring_width);
            let max_r = (bounds.width.min(bounds.height) * 0.5).max(0.0);
            let outer_r = self.cfg.border_radius.map(|r| {
                let eff = r.min(max_r);
                if eff > 0.0 {
                    eff + self.cfg.ring_width
                } else {
                    0.0
                }
            });
            renderer.fill_quad(
                renderer::Quad {
                    bounds: expanded,
                    border: Border {
                        color: scale_color_alpha(self.cfg.ring_color, fallback_opacity),
                        width: self.cfg.ring_width,
                        radius: corners_to_radius(outer_r),
                    },
                    shadow: Shadow::default(),
                },
                Background::Color(Color::TRANSPARENT),
            );
        }
    }
}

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
                if let Some(hc) = self.cfg.hover_cursor {
                    return cursor_with_custom_to_iced_interaction(hc, None);
                }
                if let Some(cur) = self.cfg.cursor {
                    return cursor_with_custom_to_iced_interaction(
                        cur,
                        self.cfg.cursor_custom.as_deref(),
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

impl<'a, Message, Theme, Renderer> From<IssBox<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    fn from(b: IssBox<'a, Message, Theme, Renderer>) -> Self {
        Element::new(b)
    }
}
