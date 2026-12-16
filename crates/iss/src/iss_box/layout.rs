//! Size hint, aspect-ratio, margin, positioning, pseudo-element, and inner layout logic for [`IssBox`].

use iced::advanced::image as adv_image;
use iced::advanced::layout;
use iced::advanced::text as adv_text;
use iced::advanced::widget::tree::Tree;
use iced::advanced::Widget;
use iced::alignment;
use iced::font::Font;
use iced::widget::image as widget_image;
use iced::{Length, Padding, Point, Rectangle, Size};

use iss_core::{AlignItems, IssLength, IssStyle, OverscrollBehavior, Resize};

use crate::pseudo::{build_inflow_pseudo_box, build_pseudo_box, resolve_offset_px};

use super::{InflowPseudos, IssBox, IssBoxConfig};

#[inline]
fn resolve_finite(limits: layout::Limits, w: Length, h: Length, intrinsic: Size) -> Size {
    // CSS Sizing Level 3: percentage `100%` (`Length::Fill`) against an indefinite (`INFINITY`)
    // parent size computes to `auto` (`Length::Shrink` / intrinsic size), never `f32::INFINITY`.
    let rw = if w.is_fill() && !limits.max().width.is_finite() {
        Length::Shrink
    } else {
        w
    };
    let rh = if h.is_fill() && !limits.max().height.is_finite() {
        Length::Shrink
    } else {
        h
    };
    limits.resolve(rw, rh, intrinsic)
}

impl<'a, Message, Theme, Renderer> IssBox<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: adv_text::Renderer<Font = Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    #[inline]
    fn resolve_size(size: &iss_core::values::ResolvedSize, parent_max: f32, extra: f32) -> Option<f32> {
        size.resolve_px(parent_max, extra)
    }

    #[inline]
    fn resolve_user_padding(cfg: &IssBoxConfig, cb_width: f32) -> Padding {
        if !cfg.has_percent_padding {
            return cfg.user_pad;
        }
        let basis = if cb_width.is_finite() { cb_width.max(0.0) } else { 0.0 };
        let p = &cfg.computed.layout.padding;
        Padding {
            top: p.top.resolve_px(basis).max(0.0),
            right: p.right.resolve_px(basis).max(0.0),
            bottom: p.bottom.resolve_px(basis).max(0.0),
            left: p.left.resolve_px(basis).max(0.0),
        }
    }

    #[inline]
    fn resolve_margin(cfg: &IssBoxConfig, cb_width: f32) -> [f32; 4] {
        if !cfg.has_percent_margin {
            return cfg.margin;
        }
        let basis = if cb_width.is_finite() { cb_width.max(0.0) } else { 0.0 };
        let m = &cfg.computed.layout.margin;
        [
            m.top.resolve_px(basis).unwrap_or(0.0),
            m.right.resolve_px(basis).unwrap_or(0.0),
            m.bottom.resolve_px(basis).unwrap_or(0.0),
            m.left.resolve_px(basis).unwrap_or(0.0),
        ]
    }

    #[inline]
    pub(super) fn blocks_overscroll(behavior: Option<OverscrollBehavior>) -> bool {
        matches!(
            behavior,
            Some(OverscrollBehavior::Contain | OverscrollBehavior::None)
        )
    }

    /// `(width, height)` flags for a sole child whose authored size is relative to the content box
    /// (`w-1/2`, `h-1/2`, `h-[50%]`, `calc(100% - x)`) while its layout hint is `Shrink`
    /// (`surface_size_hint` downgrades fractions for aspect/sized wrappers). Such a child needs a
    /// finite parent extent, so the aligned / overflow uncapping must not hand it infinity.
    #[inline]
    fn child_relative_axes(child_hint: Size<Length>, child_trees: &[Tree]) -> (bool, bool) {
        let Some(tree) = child_trees.first() else {
            return (false, false);
        };
        let Some(st) = super::downcast_box_tree_state(super::unwrap_transparent_scopes(tree)) else {
            return (false, false);
        };
        let m = &st.meta.flex_grid;
        let rel = |hint: Length, explicit: bool| {
            explicit && !hint.is_fill() && !matches!(hint, Length::Fixed(_))
        };
        (
            rel(child_hint.width, m.has_explicit_width),
            rel(child_hint.height, m.has_explicit_height),
        )
    }

    #[inline]
    pub(super) fn surface_size_hint(cfg: &IssBoxConfig) -> Size<Length> {
        let mut s = Size::new(cfg.width, cfg.height);
        if cfg.aspect_ratio.is_some() || cfg.needs_sized {
            if matches!(cfg.style_width, Some(IssLength::Fraction(_, _))) && !cfg.flex_grow {
                s.width = Length::Shrink;
            }
            if matches!(cfg.style_height, Some(IssLength::Fraction(_, _))) && !cfg.flex_grow {
                s.height = Length::Shrink;
            }
        }
        // Interactive `resize` boxes override fixed initial dimensions in `layout()` via
        // `IssBoxTreeState::resize_state`; report `Shrink` on resizable fixed axes so parent
        // flex/row/column containers probe `IssBox::layout()` instead of clamping to initial size.
        if let Some(mode) = cfg.resize.filter(|&r| r != Resize::None) {
            if matches!(mode, Resize::Both | Resize::Horizontal)
                && matches!(s.width, Length::Fixed(_))
            {
                s.width = Length::Shrink;
            }
            if matches!(mode, Resize::Both | Resize::Vertical)
                && matches!(s.height, Length::Fixed(_))
            {
                s.height = Length::Shrink;
            }
        }
        s
    }

    #[inline]
    pub(super) fn box_size_hint(cfg: &IssBoxConfig) -> Size<Length> {
        if cfg.sr_only {
            return Size::new(Length::Fixed(1.0), Length::Fixed(1.0));
        }
        if cfg.is_contents {
            return Size::new(Length::Shrink, Length::Shrink);
        }
        let inner = Self::surface_size_hint(cfg);
        let auto_h = (cfg.margin_auto_mask & 0b1010) != 0;
        let auto_v = (cfg.margin_auto_mask & 0b0101) != 0;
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
        } else if cfg.has_margin {
            let outer_w = if inner.width.is_fill() || cfg.is_flex_1 {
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
        if let Some(z) = cfg.active_zoom() {
            if let Length::Fixed(w) = sz.width {
                sz.width = Length::Fixed((w * z).round());
            }
            if let Length::Fixed(h) = sz.height {
                sz.height = Length::Fixed((h * z).round());
            }
        }
        sz
    }

    pub(super) fn axis_clip_bounds(
        cfg: &IssBoxConfig,
        bounds: Rectangle,
        viewport: &Rectangle,
    ) -> Option<Rectangle> {
        let clip_rect = Rectangle {
            x: if cfg.clip_x { bounds.x } else { viewport.x },
            y: if cfg.clip_y { bounds.y } else { viewport.y },
            width: if cfg.clip_x {
                bounds.width
            } else {
                viewport.width
            },
            height: if cfg.clip_y {
                bounds.height
            } else {
                viewport.height
            },
        };
        clip_rect.intersection(viewport)
    }

    /// Lays out `[main_content, before_inflow, after_inflow]` inside `flow_limits`, returning
    /// `(total_flow_size, vec![main_node, before_node, after_node])`.
    fn layout_inflow_group_parts(
        content: &mut iced::Element<'a, Message, Theme, Renderer>,
        child_trees: &mut [Tree],
        renderer: &Renderer,
        flow_limits: &layout::Limits,
        inf: &InflowPseudos,
        main_fills_remaining: bool,
    ) -> (Size, Vec<layout::Node>) {
        let max = flow_limits.max();
        let loose = layout::Limits::new(Size::ZERO, max);

        if inf.vertical {
            let mut max_w = 0.0_f32;
            let mut before_raw = None;
            let mut before_h = 0.0_f32;
            if let Some(ref ps) = inf.before {
                let mut b = build_inflow_pseudo_box::<Message, Theme, Renderer>(ps, inf.rtl);
                child_trees[1].diff(&b as &dyn Widget<Message, Theme, Renderer>);
                let bn = <IssBox<'a, Message, Theme, Renderer> as Widget<
                    Message,
                    Theme,
                    Renderer,
                >>::layout(&mut b, &mut child_trees[1], renderer, &loose);
                let bsz = bn.size();
                max_w = max_w.max(bsz.width);
                before_h = bsz.height;
                before_raw = Some(bn);
            }
            let mut after_raw = None;
            let mut after_h = 0.0_f32;
            if let Some(ref ps) = inf.after {
                let mut a = build_inflow_pseudo_box::<Message, Theme, Renderer>(ps, inf.rtl);
                child_trees[2].diff(&a as &dyn Widget<Message, Theme, Renderer>);
                let an = <IssBox<'a, Message, Theme, Renderer> as Widget<
                    Message,
                    Theme,
                    Renderer,
                >>::layout(&mut a, &mut child_trees[2], renderer, &loose);
                let asz = an.size();
                max_w = max_w.max(asz.width);
                after_h = asz.height;
                after_raw = Some(an);
            }
            let gap_before = if before_raw.is_some() { inf.gap } else { 0.0 };
            let gap_after = if after_raw.is_some() { inf.gap } else { 0.0 };
            let rem_h = if max.height.is_finite() {
                (max.height - before_h - gap_before - after_h - gap_after).max(0.0)
            } else {
                f32::INFINITY
            };
            let main_limits = if main_fills_remaining {
                layout::Limits::new(
                    Size::new(flow_limits.min().width, flow_limits.min().height.min(rem_h)),
                    Size::new(max.width, rem_h),
                )
            } else {
                layout::Limits::new(Size::ZERO, Size::new(max.width, rem_h))
            };
            let main_node = content
                .as_widget_mut()
                .layout(&mut child_trees[0], renderer, &main_limits);
            let msz = main_node.size();
            max_w = max_w.max(msz.width);

            let b_am = inf
                .before
                .as_ref()
                .map_or(0, |s| s.as_style_ref().margin_auto_mask());
            let a_am = inf
                .after
                .as_ref()
                .map_or(0, |s| s.as_style_ref().margin_auto_mask());
            let b_mt = (b_am & 0b0001) != 0;
            let b_mb = (b_am & 0b0100) != 0;
            let a_mt = (a_am & 0b0001) != 0;
            let a_mb = (a_am & 0b0100) != 0;
            let auto_v_cnt = (b_mt as u8) + (b_mb as u8) + (a_mt as u8) + (a_mb as u8);
            let used_h = before_h + gap_before + msz.height + gap_after + after_h;
            let auto_v_each = if auto_v_cnt > 0 && max.height.is_finite() {
                (max.height - used_h).max(0.0) / f32::from(auto_v_cnt)
            } else {
                0.0
            };

            let mut cur_y = if b_mt { auto_v_each } else { 0.0 };
            let before_node = match before_raw {
                Some(bn) => {
                    let placed = bn.move_to(Point::new(0.0, cur_y));
                    cur_y += before_h + (if b_mb { auto_v_each } else { 0.0 }) + gap_before;
                    placed
                }
                None => layout::Node::new(Size::ZERO),
            };
            let main_placed = main_node.move_to(Point::new(0.0, cur_y));
            cur_y += msz.height;
            let after_node = match after_raw {
                Some(an) => {
                    cur_y += gap_after + (if a_mt { auto_v_each } else { 0.0 });
                    let placed = an.move_to(Point::new(0.0, cur_y));
                    cur_y += after_h + (if a_mb { auto_v_each } else { 0.0 });
                    placed
                }
                None => layout::Node::new(Size::ZERO),
            };
            return (
                Size::new(max_w, cur_y),
                vec![main_placed, before_node, after_node],
            );
        }

        // Horizontal inline flow (before -> main -> after in LTR; after -> main -> before in RTL).
        let mut before_raw = None;
        let mut before_w = 0.0_f32;
        if let Some(ref ps) = inf.before {
            let mut b = build_inflow_pseudo_box::<Message, Theme, Renderer>(ps, inf.rtl);
            child_trees[1].diff(&b as &dyn Widget<Message, Theme, Renderer>);
            let bn = <IssBox<'a, Message, Theme, Renderer> as Widget<
                Message,
                Theme,
                Renderer,
            >>::layout(&mut b, &mut child_trees[1], renderer, &loose);
            before_w = bn.size().width;
            before_raw = Some(bn);
        }
        let mut after_raw = None;
        let mut after_w = 0.0_f32;
        if let Some(ref ps) = inf.after {
            let mut a = build_inflow_pseudo_box::<Message, Theme, Renderer>(ps, inf.rtl);
            child_trees[2].diff(&a as &dyn Widget<Message, Theme, Renderer>);
            let an = <IssBox<'a, Message, Theme, Renderer> as Widget<
                Message,
                Theme,
                Renderer,
            >>::layout(&mut a, &mut child_trees[2], renderer, &loose);
            after_w = an.size().width;
            after_raw = Some(an);
        }
        let gap_before = if before_raw.is_some() { inf.gap } else { 0.0 };
        let gap_after = if after_raw.is_some() { inf.gap } else { 0.0 };
        let rem_w = if max.width.is_finite() {
            (max.width - before_w - after_w - gap_before - gap_after).max(0.0)
        } else {
            f32::INFINITY
        };
        let main_limits = if main_fills_remaining {
            layout::Limits::new(
                Size::new(flow_limits.min().width.min(rem_w), flow_limits.min().height),
                Size::new(rem_w, max.height),
            )
        } else {
            layout::Limits::new(Size::ZERO, Size::new(rem_w, max.height))
        };
        let main_raw = content
            .as_widget_mut()
            .layout(&mut child_trees[0], renderer, &main_limits);

        let bh = before_raw.as_ref().map_or(0.0, |n| n.size().height);
        let mh = main_raw.size().height;
        let ah = after_raw.as_ref().map_or(0.0, |n| n.size().height);
        let row_h = bh.max(mh).max(ah);
        let mw = main_raw.size().width;
        let used_w = before_w + gap_before + mw + gap_after + after_w;

        let b_am = inf
            .before
            .as_ref()
            .map_or(0, |s| s.as_style_ref().margin_auto_mask());
        let a_am = inf
            .after
            .as_ref()
            .map_or(0, |s| s.as_style_ref().margin_auto_mask());
        let b_ml = (b_am & 0b1000) != 0;
        let b_mr = (b_am & 0b0010) != 0;
        let a_ml = (a_am & 0b1000) != 0;
        let a_mr = (a_am & 0b0010) != 0;
        let auto_h_cnt = (b_ml as u8) + (b_mr as u8) + (a_ml as u8) + (a_mr as u8);
        let auto_h_each = if auto_h_cnt > 0 && max.width.is_finite() {
            (max.width - used_w).max(0.0) / f32::from(auto_h_cnt)
        } else {
            0.0
        };
        let total_w = if auto_h_cnt > 0 && max.width.is_finite() {
            max.width.max(used_w)
        } else {
            used_w
        };

        let cross_y = |h: f32| -> f32 {
            match inf.align_items {
                AlignItems::Center => ((row_h - h) * 0.5).max(0.0).round(),
                AlignItems::End => (row_h - h).max(0.0),
                _ => 0.0,
            }
        };

        let (bx, mx, ax) = if inf.rtl {
            let ax = if a_ml { auto_h_each } else { 0.0 };
            let mx = ax + after_w + (if a_mr { auto_h_each } else { 0.0 }) + gap_after;
            let bx = mx + mw + gap_before + (if b_ml { auto_h_each } else { 0.0 });
            (bx, mx, ax)
        } else {
            let bx = if b_ml { auto_h_each } else { 0.0 };
            let mx = bx + before_w + (if b_mr { auto_h_each } else { 0.0 }) + gap_before;
            let ax = mx + mw + gap_after + (if a_ml { auto_h_each } else { 0.0 });
            (bx, mx, ax)
        };

        let main_placed = main_raw.move_to(Point::new(mx, cross_y(mh)));
        let before_placed = match before_raw {
            Some(bn) => bn.move_to(Point::new(bx, cross_y(bh))),
            None => layout::Node::new(Size::ZERO),
        };
        let after_placed = match after_raw {
            Some(an) => an.move_to(Point::new(ax, cross_y(ah))),
            None => layout::Node::new(Size::ZERO),
        };
        (
            Size::new(total_w, row_h),
            vec![main_placed, before_placed, after_placed],
        )
    }

    fn shift_nodes(nodes: Vec<layout::Node>, dx: f32, dy: f32) -> Vec<layout::Node> {
        nodes
            .into_iter()
            .map(|n| {
                let p = n.bounds().position();
                n.move_to(Point::new(p.x + dx, p.y + dy))
            })
            .collect()
    }

    /// Clamps a user-resized `Size` strictly to the box's `min-w`/`max-w`/`min-h`/`max-h`
    /// constraints with a `24x24` logical floor.
    pub(super) fn clamp_user_resize(
        cfg: &IssBoxConfig,
        raw: Size,
        parent_max: Size,
    ) -> Size {
        let mut min_w = 24.0_f32;
        let mut max_w = if parent_max.width.is_finite() {
            parent_max.width.max(min_w)
        } else {
            f32::INFINITY
        };
        let mut min_h = 24.0_f32;
        let mut max_h = if parent_max.height.is_finite() {
            parent_max.height.max(min_h)
        } else {
            f32::INFINITY
        };
        if let Some(mw) =
            Self::resolve_size(&cfg.computed.layout.min_width, parent_max.width, cfg.content_extra.width)
        {
            min_w = min_w.max(mw);
        }
        if let Some(mw) =
            Self::resolve_size(&cfg.computed.layout.max_width, parent_max.width, cfg.content_extra.width)
        {
            max_w = max_w.min(mw);
        }
        if cfg.max_width.is_finite() {
            max_w = max_w.min(cfg.max_width);
        }
        min_w = min_w.min(max_w);

        if let Some(mh) =
            Self::resolve_size(&cfg.computed.layout.min_height, parent_max.height, cfg.content_extra.height)
        {
            min_h = min_h.max(mh);
        }
        if let Some(mh) =
            Self::resolve_size(&cfg.computed.layout.max_height, parent_max.height, cfg.content_extra.height)
        {
            max_h = max_h.min(mh);
        }
        if cfg.max_height.is_finite() {
            max_h = max_h.min(cfg.max_height);
        }
        min_h = min_h.min(max_h);

        Size::new(raw.width.clamp(min_w, max_w), raw.height.clamp(min_h, max_h))
    }

    #[allow(clippy::too_many_arguments)]
    fn layout_surface_parts(
        content: &mut iced::Element<'a, Message, Theme, Renderer>,
        has_wrapped_scrollable: bool,
        cfg: &IssBoxConfig,
        child_trees: &mut [Tree],
        renderer: &Renderer,
        box_limits: &layout::Limits,
        inflow: Option<&InflowPseudos>,
        user_resized: Option<Size>,
    ) -> layout::Node {
        // Consume any `items-stretch` cross-axis hint from our direct parent `IssFlex` so
        // grandchildren never inherit it, and explicit authored widths/heights are never erased
        // by a stale parent `items-stretch` tight `min_w`/`min_h`.
        let cross_stretch_axis =
            crate::frame_context::FrameContext::with(|fc| fc.flex_cross_stretch_axis.replace(0));
        // Step 0: CSS intrinsic-sizing probes (`min-content` / Flexbox §4.5 content-based min-main).
        let probe_mode =
            crate::frame_context::FrameContext::with(|fc| fc.layout_probe_mode.get());
        if probe_mode != crate::frame_context::LayoutProbeMode::Normal && !cfg.is_contents {
            let eff_u_pad = Self::resolve_user_padding(cfg, box_limits.max().width);
            let pad_h =
                cfg.border_pad.left + cfg.border_pad.right + eff_u_pad.left + eff_u_pad.right;
            let pad_v =
                cfg.border_pad.top + cfg.border_pad.bottom + eff_u_pad.top + eff_u_pad.bottom;
            match probe_mode {
                crate::frame_context::LayoutProbeMode::FlexContentMinMain { is_row: false } => {
                    // For layout delegates (`row_tw` / `col_tw` / `grid_tw`), forward
                    // `FlexContentMinMain` into the delegate so it resolves its own `Length::Fill`
                    // height as `Length::Shrink` instead of `f32::INFINITY`.
                    let _g = (!cfg.content_is_layout_delegate).then(|| {
                        crate::frame_context::LayoutProbeGuard::enter(
                            crate::frame_context::LayoutProbeMode::Normal,
                        )
                    });
                    let w_avail = Self::resolve_size(
                        &cfg.computed.layout.width,
                        box_limits.max().width,
                        cfg.content_extra.width,
                    )
                    .unwrap_or(box_limits.max().width);
                    let inner_w = if w_avail.is_finite() {
                        (w_avail - pad_h).max(0.0)
                    } else {
                        f32::INFINITY
                    };
                    let inner_lim =
                        layout::Limits::new(Size::ZERO, Size::new(inner_w, f32::INFINITY));
                    let cn = content
                        .as_widget_mut()
                        .layout(&mut child_trees[0], renderer, &inner_lim);
                    let sz = cn.size();
                    let out_w = if w_avail.is_finite() {
                        w_avail
                    } else {
                        sz.width + pad_h
                    };
                    return layout::Node::new(Size::new(out_w, sz.height + pad_v));
                }
                crate::frame_context::LayoutProbeMode::FlexContentMinMain { is_row: true } => {
                    let _g = crate::frame_context::LayoutProbeGuard::enter(
                        crate::frame_context::LayoutProbeMode::MinContentWidth,
                    );
                    let h_avail = Self::resolve_size(
                        &cfg.computed.layout.height,
                        box_limits.max().height,
                        cfg.content_extra.height,
                    )
                    .unwrap_or(box_limits.max().height);
                    let inner_h = if h_avail.is_finite() {
                        (h_avail - pad_v).max(0.0)
                    } else {
                        f32::INFINITY
                    };
                    let inner_lim =
                        layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, inner_h));
                    let cn = content
                        .as_widget_mut()
                        .layout(&mut child_trees[0], renderer, &inner_lim);
                    let sz = cn.size();
                    return layout::Node::new(Size::new(sz.width + pad_h, sz.height + pad_v));
                }
                crate::frame_context::LayoutProbeMode::MinContentWidth => {
                    if let iss_core::values::ResolvedSize::Length(
                        iss_core::values::ResolvedLength::Px(px),
                    ) = cfg.computed.layout.width
                    {
                        let w = (px + cfg.content_extra.width).max(0.0);
                        let h = Self::resolve_size(
                            &cfg.computed.layout.height,
                            box_limits.max().height,
                            cfg.content_extra.height,
                        )
                        .unwrap_or(pad_v);
                        return layout::Node::new(Size::new(w, h));
                    }
                    let h_avail = Self::resolve_size(
                        &cfg.computed.layout.height,
                        box_limits.max().height,
                        cfg.content_extra.height,
                    )
                    .unwrap_or(box_limits.max().height);
                    let inner_h = if h_avail.is_finite() {
                        (h_avail - pad_v).max(0.0)
                    } else {
                        f32::INFINITY
                    };
                    let inner_lim =
                        layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, inner_h));
                    let cn = content
                        .as_widget_mut()
                        .layout(&mut child_trees[0], renderer, &inner_lim);
                    let sz = cn.size();
                    return layout::Node::new(Size::new(sz.width + pad_h, sz.height + pad_v));
                }
                crate::frame_context::LayoutProbeMode::Normal => {}
            }
        }

        // CSS Sizing L3 `width: min-content` (`w-min`): probe child intrinsic min-content width
        // (respecting `overflow-wrap: anywhere` and `word-break: break-all`) and clamp max width.
        let min_content_limits;
        let box_limits = if matches!(
            cfg.computed.layout.width,
            iss_core::values::ResolvedSize::MinContent
        ) && !cfg.is_contents
        {
            let eff_u_pad = Self::resolve_user_padding(cfg, box_limits.max().width);
            let pad_h =
                cfg.border_pad.left + cfg.border_pad.right + eff_u_pad.left + eff_u_pad.right;
            let _g = crate::frame_context::LayoutProbeGuard::enter(
                crate::frame_context::LayoutProbeMode::MinContentWidth,
            );
            let probe_lim =
                layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, f32::INFINITY));
            let cn = content
                .as_widget_mut()
                .layout(&mut child_trees[0], renderer, &probe_lim);
            let target_w = (cn.size().width + pad_h)
                .clamp(box_limits.min().width, box_limits.max().width);
            min_content_limits = layout::Limits::new(
                box_limits.min(),
                Size::new(target_w, box_limits.max().height),
            );
            &min_content_limits
        } else {
            box_limits
        };

        // Step A: Interactive user `resize` override (clamped to min/max constraints),
        // aspect ratio, or fractional/min/max sizing constraints.
        let resize_mode = cfg.resize.filter(|&r| r != Resize::None);
        let sized_limits = if let (Some(mode), Some(rsz)) = (resize_mode, user_resized) {
            let parent_max = box_limits.max();
            let clamped = Self::clamp_user_resize(cfg, rsz, parent_max);
            let mut min_w = box_limits.min().width;
            let mut max_w = parent_max.width;
            let mut min_h = box_limits.min().height;
            let mut max_h = parent_max.height;
            if matches!(mode, Resize::Both | Resize::Horizontal) {
                min_w = clamped.width;
                max_w = clamped.width;
            } else if let Some(w) = Self::resolve_size(
                &cfg.computed.layout.width,
                parent_max.width,
                cfg.content_extra.width,
            ) {
                min_w = w.clamp(min_w, max_w);
                max_w = min_w;
            }
            if matches!(mode, Resize::Both | Resize::Vertical) {
                min_h = clamped.height;
                max_h = clamped.height;
            } else if let Some(h) = Self::resolve_size(
                &cfg.computed.layout.height,
                parent_max.height,
                cfg.content_extra.height,
            ) {
                min_h = h.clamp(min_h, max_h);
                max_h = min_h;
            }
            layout::Limits::new(Size::new(min_w, min_h), Size::new(max_w, max_h))
        } else if let Some(ratio) = cfg.aspect_ratio {
            let parent_max = box_limits.max();
            let ex_w = cfg.content_extra.width;
            let ex_h = cfg.content_extra.height;
            let mut min_w = box_limits.min().width;
            let mut max_w = parent_max.width;
            let mut min_h = box_limits.min().height;
            let mut max_h = parent_max.height;

            let explicit_max_w = Self::resolve_size(
                &cfg.computed.layout.max_width,
                parent_max.width,
                ex_w,
            )
            .map(|v| v.max(0.0));
            let explicit_min_w = Self::resolve_size(
                &cfg.computed.layout.min_width,
                parent_max.width,
                ex_w,
            )
            .map(|v| v.max(0.0));
            let explicit_max_h = Self::resolve_size(
                &cfg.computed.layout.max_height,
                parent_max.height,
                ex_h,
            )
            .map(|v| v.max(0.0));
            let explicit_min_h = Self::resolve_size(
                &cfg.computed.layout.min_height,
                parent_max.height,
                ex_h,
            )
            .map(|v| v.max(0.0));

            if let Some(mw) = explicit_max_w {
                max_w = max_w.min(mw);
                min_w = min_w.min(max_w);
            }
            if let Some(mw) = explicit_min_w {
                // CSS Sizing Level 3: `min-width` wins over `max-width` within parent bounds.
                min_w = min_w.max(mw).min(parent_max.width);
                max_w = max_w.max(min_w);
            }
            if let Some(mh) = explicit_max_h {
                max_h = max_h.min(mh);
                min_h = min_h.min(max_h);
            }
            if let Some(mh) = explicit_min_h {
                // CSS Sizing Level 3: `min-height` wins over `max-height` within parent bounds.
                min_h = min_h.max(mh).min(parent_max.height);
                max_h = max_h.max(min_h);
            }

            let tight_w = max_w.is_finite() && (max_w - min_w).abs() < 1e-3 && max_w > 0.0;
            let tight_h = max_h.is_finite() && (max_h - min_h).abs() < 1e-3 && max_h > 0.0;

            let definite_w = Self::resolve_size(&cfg.computed.layout.width, parent_max.width, ex_w)
                .or_else(|| {
                    if ((cfg.flex_grow && !cfg.computed.layout.height.is_definite())
                        || cfg.abs_stretch_x
                        || tight_w)
                        && max_w.is_finite()
                    {
                        Some(max_w)
                    } else {
                        None
                    }
                });

            let definite_h =
                Self::resolve_size(&cfg.computed.layout.height, parent_max.height, ex_h).or_else(
                    || {
                        if ((cfg.flex_grow && cfg.computed.layout.width.is_definite())
                            || cfg.abs_stretch_y
                            || tight_h)
                            && max_h.is_finite()
                        {
                            Some(max_h)
                        } else {
                            None
                        }
                    },
                );

            // CSS Box Sizing Level 4 Section 5.2: transfer definite min/max constraints through
            // `aspect-ratio` onto the opposite axis when that axis is auto-sized.
            if definite_w.is_none() {
                if let Some(emh) = explicit_max_h {
                    let t_max_w = (emh - ex_h).max(0.0) * ratio + ex_w;
                    max_w = max_w.min(t_max_w);
                    min_w = min_w.min(max_w);
                }
                if let Some(emh) = explicit_min_h {
                    let t_min_w = (emh - ex_h).max(0.0) * ratio + ex_w;
                    min_w = min_w.max(t_min_w.min(max_w));
                }
            }
            if definite_h.is_none() {
                if let Some(emw) = explicit_max_w {
                    let t_max_h = (emw - ex_w).max(0.0) / ratio + ex_h;
                    max_h = max_h.min(t_max_h);
                    min_h = min_h.min(max_h);
                }
                if let Some(emw) = explicit_min_w {
                    let t_min_h = (emw - ex_w).max(0.0) / ratio + ex_h;
                    min_h = min_h.max(t_min_h.min(max_h));
                }
            }

            let child_fills_h = content.as_widget().size().height.is_fill();
            let allow_auto_min_h = !cfg.is_clipped
                && !cfg.is_scrollable
                && cfg.style_height.is_none()
                && !tight_h
                && !child_fills_h;

            match (definite_w, definite_h) {
                (Some(w), Some(h)) => {
                    let rw = w.clamp(min_w, max_w);
                    let rh = h.clamp(min_h, max_h);
                    layout::Limits::new(Size::new(rw, rh), Size::new(rw, rh))
                }
                (Some(w), None) => {
                    let rw = w.clamp(min_w, max_w);
                    let content_h = (rw - ex_w).max(0.0) / ratio;
                    let rh = (content_h + ex_h).clamp(min_h, max_h);
                    if allow_auto_min_h {
                        layout::Limits::new(Size::new(rw, rh), Size::new(rw, max_h.max(rh)))
                    } else {
                        layout::Limits::new(Size::new(rw, rh), Size::new(rw, rh))
                    }
                }
                (None, Some(h)) => {
                    let rh = h.clamp(min_h, max_h);
                    let content_w = (rh - ex_h).max(0.0) * ratio;
                    let rw = (content_w + ex_w).clamp(min_w, max_w);
                    layout::Limits::new(Size::new(rw, rh), Size::new(rw, rh))
                }
                (None, None) => {
                    let probe_limits =
                        layout::Limits::new(Size::new(min_w, min_h), Size::new(max_w, max_h));
                    let probe = Self::layout_surface_inner_parts(
                        content,
                        has_wrapped_scrollable,
                        cfg,
                        child_trees,
                        renderer,
                        &probe_limits,
                        parent_max.width,
                        inflow,
                    );
                    let psize = probe.size();
                    if psize.width > 0.0 {
                        let rw = psize.width.clamp(min_w, max_w);
                        let content_h = (rw - ex_w).max(0.0) / ratio;
                        let rh = (content_h + ex_h).max(psize.height).clamp(min_h, max_h);
                        layout::Limits::new(Size::new(rw, rh), Size::new(rw, rh))
                    } else if psize.height > 0.0 {
                        let rh = psize.height.clamp(min_h, max_h);
                        let content_w = (rh - ex_h).max(0.0) * ratio;
                        let rw = (content_w + ex_w).clamp(min_w, max_w);
                        layout::Limits::new(Size::new(rw, rh), Size::new(rw, rh))
                    } else {
                        probe_limits
                    }
                }
            }
        } else if cfg.needs_sized {
            let parent_max = box_limits.max();
            let tight_parent_w = parent_max.width.is_finite()
                && (parent_max.width - box_limits.min().width).abs() < 1e-3
                && parent_max.width > 0.0;
            let tight_parent_h = parent_max.height.is_finite()
                && (parent_max.height - box_limits.min().height).abs() < 1e-3
                && parent_max.height > 0.0;
            let mut min_w = box_limits.min().width;
            let mut max_w = parent_max.width;
            let mut min_h = box_limits.min().height;
            let mut max_h = parent_max.height;

            let explicit_max_w = Self::resolve_size(
                &cfg.computed.layout.max_width,
                parent_max.width,
                cfg.content_extra.width,
            )
            .map(|v| v.max(0.0));
            let explicit_min_w = Self::resolve_size(
                &cfg.computed.layout.min_width,
                parent_max.width,
                cfg.content_extra.width,
            )
            .map(|v| v.max(0.0));
            let explicit_max_h = Self::resolve_size(
                &cfg.computed.layout.max_height,
                parent_max.height,
                cfg.content_extra.height,
            )
            .map(|v| v.max(0.0));
            let explicit_min_h = Self::resolve_size(
                &cfg.computed.layout.min_height,
                parent_max.height,
                cfg.content_extra.height,
            )
            .map(|v| v.max(0.0));

            if let Some(mw) = explicit_max_w {
                max_w = max_w.min(mw);
                min_w = min_w.min(max_w);
            }
            if let Some(mw) = explicit_min_w {
                // CSS Sizing Level 3: `min-width` wins over `max-width`; allow overflowing
                // parent when parent did not pass a tight flex-resolved width.
                if tight_parent_w {
                    min_w = min_w.max(mw).min(parent_max.width);
                } else {
                    min_w = min_w.max(mw);
                }
                max_w = max_w.max(min_w);
            }
            if let Some(mh) = explicit_max_h {
                max_h = max_h.min(mh);
                min_h = min_h.min(max_h);
            }
            if let Some(mh) = explicit_min_h {
                if tight_parent_h {
                    min_h = min_h.max(mh).min(parent_max.height);
                } else {
                    min_h = min_h.max(mh);
                }
                max_h = max_h.max(min_h);
            }
            if let Some(w) = Self::resolve_size(
                &cfg.computed.layout.width,
                parent_max.width,
                cfg.content_extra.width,
            ) {
                if tight_parent_w && cross_stretch_axis != 1 {
                    min_w = w.clamp(min_w, max_w);
                } else {
                    // CSS Box Sizing L3 + CSS Flexbox L1: a definite authored width (such as
                    // `w-full box-content`, `w-[clamp(...)]`, `w-(--var)`, or `@container:w-*`)
                    // is NOT clamped up by a parent's `items-stretch` `min_w` or down to
                    // `parent_max.width` unless `max-width` was explicitly authored.
                    let mut eff_w = w.max(0.0);
                    if let Some(cap) = explicit_max_w {
                        eff_w = eff_w.min(cap);
                    }
                    if let Some(floor) = explicit_min_w {
                        eff_w = eff_w.max(floor);
                    }
                    let floor_parent = if cross_stretch_axis == 1 {
                        0.0
                    } else {
                        box_limits.min().width
                    };
                    min_w = eff_w.max(floor_parent);
                }
                max_w = min_w;
            }
            if let Some(h) = Self::resolve_size(
                &cfg.computed.layout.height,
                parent_max.height,
                cfg.content_extra.height,
            ) {
                if tight_parent_h && cross_stretch_axis != 2 {
                    min_h = h.clamp(min_h, max_h);
                } else {
                    let mut eff_h = h.max(0.0);
                    if let Some(cap) = explicit_max_h {
                        eff_h = eff_h.min(cap);
                    }
                    if let Some(floor) = explicit_min_h {
                        eff_h = eff_h.max(floor);
                    }
                    let floor_parent = if cross_stretch_axis == 2 {
                        0.0
                    } else {
                        box_limits.min().height
                    };
                    min_h = eff_h.max(floor_parent);
                }
                max_h = min_h;
            }
            layout::Limits::new(Size::new(min_w, min_h), Size::new(max_w, max_h))
        } else {
            *box_limits
        };

        Self::layout_surface_inner_parts(
            content,
            has_wrapped_scrollable,
            cfg,
            child_trees,
            renderer,
            &sized_limits,
            box_limits.max().width,
            inflow,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn layout_surface_inner_parts(
        content: &mut iced::Element<'a, Message, Theme, Renderer>,
        has_wrapped_scrollable: bool,
        cfg: &IssBoxConfig,
        child_trees: &mut [Tree],
        renderer: &Renderer,
        sized_limits: &layout::Limits,
        parent_cb_width: f32,
        inflow: Option<&InflowPseudos>,
    ) -> layout::Node {
        if cfg.is_contents {
            let content_node = content
                .as_widget_mut()
                .layout(&mut child_trees[0], renderer, sized_limits);
            let sz = content_node.size();
            return layout::Node::with_children(sz, vec![content_node]);
        }
        let limits = sized_limits
            .max_width(cfg.max_width)
            .max_height(cfg.max_height)
            .width(cfg.width)
            .height(cfg.height);

        let b_pad = cfg.border_pad;
        let u_pad = Self::resolve_user_padding(cfg, parent_cb_width);

        // Reset `in_flex_item_layout` before descending into inner content so CSS Flexbox §8.1
        // auto-margin delegation applies only to direct flex items, never to nested boxes/stacks.
        let _reset_flex_item_guard = crate::frame_context::FlexItemLayoutGuard::enter(false);

        // Pass host box insets to immediate layout delegates (`IssFlex` / `IssGrid`) so
        // out-of-flow `position: absolute` children position against the padding box and
        // `grid-cols-subgrid` / `grid-rows-subgrid` trims start/end tracks by host border+padding.
        let _delegate_insets_guard = cfg.content_is_layout_delegate.then(|| {
            crate::frame_context::DelegateInsetsGuard::enter(
                crate::frame_context::DelegateInsets {
                    user_pad: u_pad,
                    border_pad: b_pad,
                    host_is_abs_cb: cfg.meta.is_abs_cb,
                },
            )
        });

        // Propagate or isolate active `FloatExclusionList` across this box's padding/border:
        // - BFC boxes isolate inner content from outer floats (push empty exclusion list).
        // - Non-BFC block boxes shift outer floats by `(border+pad.left, border+pad.top)` so
        //   inner inline text wraps cleanly around outer floats while the box background spans behind.
        let _float_ex_guard = {
            let active = crate::frame_context::FrameContext::with(|fc| {
                fc.float_exclusions.borrow().last().cloned()
            });
            match active {
                Some(ref list) if !list.is_empty() => {
                    if cfg.meta.establishes_bfc {
                        crate::frame_context::FloatExclusionGuard::push(
                            crate::frame_context::FloatExclusionList::default(),
                        )
                    } else {
                        let shift_x = b_pad.left + u_pad.left + cfg.margin[3];
                        let shift_y = b_pad.top + u_pad.top + cfg.margin[0];
                        crate::frame_context::FloatExclusionGuard::push(
                            list.shifted(shift_x, shift_y),
                        )
                    }
                }
                _ => crate::frame_context::FloatExclusionGuard::none(),
            }
        };

        // Explicitly guarded scrollable path: `user_pad` is ONLY delegated to the inner
        // `Scrollable(Container(inner).padding(u_pad))` when `has_wrapped_scrollable` is true!
        if cfg.is_scrollable && has_wrapped_scrollable {
            let pad_h = b_pad.left + b_pad.right;
            let pad_v = b_pad.top + b_pad.bottom;
            let inner_limits = limits.shrink(Size::new(pad_h, pad_v));
            let _scroll_flex_guard = if !cfg.is_block_container
                && !cfg.content_is_layout_delegate
                && cfg.align_y.is_none()
                && inner_limits.max().height.is_finite()
                && !matches!(cfg.height, Length::Shrink)
            {
                let cross_h = (inner_limits.max().height - u_pad.top - u_pad.bottom).max(0.0);
                Some(crate::frame_context::ScrollFlexCrossGuard::enter(Some(cross_h)))
            } else {
                None
            };
            if let Some(inf) = inflow.filter(|p| !p.is_empty()) {
                let (gsize, nodes) = Self::layout_inflow_group_parts(
                    content,
                    child_trees,
                    renderer,
                    &inner_limits,
                    inf,
                    true,
                );
                let placed = Self::shift_nodes(nodes, b_pad.left, b_pad.top);
                let intrinsic = Size::new(gsize.width + pad_h, gsize.height + pad_v);
                let size = resolve_finite(limits, cfg.width, cfg.height, intrinsic);
                return layout::Node::with_children(size, placed);
            }
            let content_node = content
                .as_widget_mut()
                .layout(&mut child_trees[0], renderer, &inner_limits)
                .move_to(Point::new(b_pad.left, b_pad.top));
            let intrinsic = Size::new(
                content_node.size().width + pad_h,
                content_node.size().height + pad_v,
            );
            let size = resolve_finite(limits, cfg.width, cfg.height, intrinsic);
            return layout::Node::with_children(size, vec![content_node]);
        }

        let child_is_block_auto_w = !cfg.content_is_layout_delegate
            && cfg.align_x.is_none()
            && !cfg.is_explicit_row_flex
            && super::is_block_auto_width_child(&child_trees[0]);

        let _cb_guard = if cfg.meta.is_abs_cb {
            let b_h = b_pad.left + b_pad.right;
            let b_v = b_pad.top + b_pad.bottom;
            let cb_w = (limits.max().width - b_h).max(0.0);
            let cb_h = (limits.max().height - b_v).max(0.0);
            if cb_w.is_finite() || cb_h.is_finite() {
                struct LayoutCbGuard;
                impl Drop for LayoutCbGuard {
                    fn drop(&mut self) {
                        let _ = crate::frame_context::FrameContext::try_with(|fc| {
                            fc.layout_cb_stack.borrow_mut().pop();
                        });
                    }
                }
                crate::frame_context::FrameContext::with(|fc| {
                    let prev = fc.layout_cb_stack.borrow().last().copied().unwrap_or(Size::ZERO);
                    let w = if cb_w.is_finite() { cb_w } else { prev.width };
                    let h = if cb_h.is_finite() { cb_h } else { prev.height };
                    fc.layout_cb_stack.borrow_mut().push(Size::new(w, h));
                });
                Some(LayoutCbGuard)
            } else {
                None
            }
        } else {
            None
        };

        if cfg.is_clipped || cfg.is_scrollable {
            let b_h = b_pad.left + b_pad.right;
            let b_v = b_pad.top + b_pad.bottom;
            let clip_limits = limits.shrink(Size::new(b_h, b_v));
            let clip_max_w = clip_limits.max().width;
            let clip_max_h = clip_limits.max().height;
            let tight_clip_w = clip_max_w.is_finite()
                && (clip_max_w - clip_limits.min().width).abs() < 1e-3
                && clip_max_w > 0.0;
            let tight_clip_h = clip_max_h.is_finite()
                && (clip_max_h - clip_limits.min().height).abs() < 1e-3
                && clip_max_h > 0.0;
            let definite_clip_w =
                clip_max_w.is_finite() && (!matches!(cfg.width, Length::Shrink) || tight_clip_w);
            let stretch_block_w = child_is_block_auto_w && definite_clip_w;
            let delegate_tight_w = cfg.content_is_layout_delegate && tight_clip_w;
            let delegate_tight_h = cfg.content_is_layout_delegate && tight_clip_h;

            let hint = content.as_widget().size_hint();
            let child_box_meta = super::downcast_box_tree_state(
                super::unwrap_transparent_scopes(&child_trees[0]),
            )
            .map(|st| st.meta);
            let child_has_explicit_h = matches!(hint.height, Length::Fixed(_))
                || child_box_meta.is_some_and(|m| m.flex_grid.has_explicit_height);
            let child_can_flex_shrink = child_box_meta
                .and_then(|m| m.flex_grid.flex_shrink)
                .unwrap_or(1.0)
                > 0.0;
            let definite_clip_h =
                clip_max_h.is_finite() && (!matches!(cfg.height, Length::Shrink) || tight_clip_h);
            // Default `box_tw` (`!is_block_container`) is a CSS single-child row flex container:
            // with default `align-items: stretch` (`align_y.is_none()`), an auto-height flex item
            // (including bare `IssFlex`/`IssGrid` with fixed width) stretches vertically to the
            // container's definite inner content height.
            let flex_stretch_child_h = !cfg.is_block_container
                && !cfg.content_is_layout_delegate
                && cfg.align_y.is_none()
                && definite_clip_h
                && !child_has_explicit_h
                && !hint.height.is_fill()
                && (child_box_meta.is_some()
                    || matches!(hint.width, Length::Fixed(_) | Length::Fill));

            let inner_w = if hint.width.is_fill()
                || cfg.align_x.is_some()
                || stretch_block_w
                || delegate_tight_w
            {
                Length::Fill
            } else {
                Length::Shrink
            };
            let inner_h = if hint.height.is_fill()
                || cfg.align_y.is_some()
                || delegate_tight_h
                || flex_stretch_child_h
            {
                Length::Fill
            } else {
                Length::Shrink
            };

            let c_max_w = if cfg.clip_x && !inner_w.is_fill() {
                f32::INFINITY
            } else {
                clip_limits.max().width
            };
            let c_max_h = if (cfg.clip_y || child_has_explicit_h) && !inner_h.is_fill() {
                f32::INFINITY
            } else {
                clip_limits.max().height
            };
            let c_min_w = if cfg.clip_x && !inner_w.is_fill() {
                0.0
            } else {
                clip_limits.min().width
            };
            let c_min_h = if (cfg.clip_y || child_has_explicit_h) && !inner_h.is_fill() {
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
            let base_content = ctr_limits.loose().shrink(Size::new(u_h, u_v));
            let content_min_w = if stretch_block_w && base_content.max().width.is_finite() {
                base_content.max().width
            } else if delegate_tight_w {
                (ctr_limits.min().width - u_h)
                    .max(0.0)
                    .min(base_content.max().width)
            } else {
                0.0
            };
            let content_min_h = if flex_stretch_child_h && base_content.max().height.is_finite() {
                base_content.max().height
            } else if delegate_tight_h {
                (ctr_limits.min().height - u_v)
                    .max(0.0)
                    .min(base_content.max().height)
            } else {
                0.0
            };
            let content_limits = layout::Limits::new(
                Size::new(content_min_w, content_min_h),
                base_content.max(),
            );
            let (csize, raw_children) = if let Some(inf) = inflow.filter(|p| !p.is_empty()) {
                Self::layout_inflow_group_parts(
                    content,
                    child_trees,
                    renderer,
                    &content_limits,
                    inf,
                    false,
                )
            } else {
                let mut cn = content
                    .as_widget_mut()
                    .layout(&mut child_trees[0], renderer, &content_limits);
                // Single-child CSS row-flex `flex-shrink: 1` floored at CSS §4.5 `min-width: auto`:
                // when an overflowing child inside a definite-width clipped flex box exceeds
                // `avail_w`, shrink it down to `max(avail_w, min_content_w)` unless `shrink-0`.
                let avail_w = (clip_max_w - u_h).max(0.0);
                if cfg.clip_x
                    && !cfg.is_block_container
                    && !cfg.content_is_layout_delegate
                    && !inner_w.is_fill()
                    && definite_clip_w
                    && child_box_meta.is_some()
                    && child_can_flex_shrink
                    && cn.size().width > avail_w + 0.5
                {
                    let min_c_w = {
                        let _g = crate::frame_context::LayoutProbeGuard::enter(
                            crate::frame_context::LayoutProbeMode::FlexContentMinMain {
                                is_row: true,
                            },
                        );
                        let min_lim =
                            layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, base_content.max().height));
                        content
                            .as_widget_mut()
                            .layout(&mut child_trees[0], renderer, &min_lim)
                            .size()
                            .width
                    };
                    let target_w = avail_w.max(min_c_w).min(cn.size().width);
                    if target_w < cn.size().width - 0.5 {
                        let shrunk_lim = layout::Limits::new(
                            Size::new(target_w, content_min_h),
                            Size::new(target_w, base_content.max().height),
                        );
                        cn = content
                            .as_widget_mut()
                            .layout(&mut child_trees[0], renderer, &shrunk_lim);
                    }
                }
                (cn.size(), vec![cn])
            };
            let padded_size = resolve_finite(
                ctr_limits,
                inner_w,
                inner_h,
                Size::new(csize.width + u_h, csize.height + u_v),
            );
            let avail_w = (padded_size.width - u_h).max(0.0);
            let avail_h = (padded_size.height - u_v).max(0.0);
            let ax_off = match cfg.align_x {
                Some(alignment::Horizontal::Center) => ((avail_w - csize.width) * 0.5).round(),
                Some(alignment::Horizontal::Right) => (avail_w - csize.width).round(),
                _ => 0.0,
            };
            let ay_off = match cfg.align_y {
                Some(alignment::Vertical::Center) => ((avail_h - csize.height) * 0.5).round(),
                Some(alignment::Vertical::Bottom) => (avail_h - csize.height).round(),
                _ => 0.0,
            };
            let placed = Self::shift_nodes(
                raw_children,
                b_pad.left + u_pad.left + ax_off,
                b_pad.top + u_pad.top + ay_off,
            );

            let clamped_w = padded_size
                .width
                .clamp(clip_limits.min().width, clip_limits.max().width);
            let clamped_h = padded_size
                .height
                .clamp(clip_limits.min().height, clip_limits.max().height);
            let size = resolve_finite(
                limits,
                cfg.width,
                cfg.height,
                Size::new(clamped_w + b_h, clamped_h + b_v),
            );
            return layout::Node::with_children(size, placed);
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

        if cfg.align_x.is_some() || cfg.align_y.is_some() {
            let align_child_fill_w = cfg.align_x.is_some();
            let align_child_fill_h = cfg.align_y.is_some();
            let child_hint = content.as_widget().size();
            let (child_rel_w, child_rel_h) = Self::child_relative_axes(child_hint, child_trees);
            let inner_min_w =
                if cfg.allow_overflow_x && !align_child_fill_w && !child_hint.width.is_fill() && !child_rel_w {
                    0.0
                } else {
                    base_inner.min().width
                };
            let inner_min_h =
                if cfg.allow_overflow_y && !align_child_fill_h && !child_hint.height.is_fill() && !child_rel_h {
                    0.0
                } else {
                    base_inner.min().height
                };
            let inner_max_w =
                if cfg.allow_overflow_x && !align_child_fill_w && !child_hint.width.is_fill() && !child_rel_w {
                    f32::INFINITY
                } else {
                    base_inner.max().width
                };
            // Per CSS Flexbox / Box Alignment (`align-items: center|end` with default
            // `overflow-y: visible`), a child taller than the padded content box (e.g. fixed
            // `h-5` with large padding) still measures at its natural height and centers
            // symmetrically across the box instead of being crushed to `content_h` and pinned
            // against `padding-top`.
            let inner_max_h =
                if (cfg.allow_overflow_y || cfg.align_y.is_some())
                    && !child_hint.height.is_fill()
                    && !child_rel_h
                {
                    f32::INFINITY
                } else {
                    base_inner.max().height
                };
            let align_limits = layout::Limits::new(
                Size::new(inner_min_w, inner_min_h),
                Size::new(inner_max_w, inner_max_h),
            );
            let tight_align_w = inner_max_w.is_finite()
                && (inner_max_w - inner_min_w).abs() < 1e-3
                && inner_max_w > 0.0;
            let definite_align_w = inner_max_w.is_finite()
                && (!matches!(cfg.width, Length::Shrink) || tight_align_w);
            let stretch_block_w =
                child_is_block_auto_w && definite_align_w && !cfg.allow_overflow_x;
            let loose = if stretch_block_w {
                layout::Limits::new(Size::new(inner_max_w, 0.0), align_limits.max())
            } else {
                align_limits.loose()
            };
            let (csize, raw_children) = if let Some(inf) = inflow.filter(|p| !p.is_empty()) {
                Self::layout_inflow_group_parts(content, child_trees, renderer, &loose, inf, false)
            } else {
                let cn = content
                    .as_widget_mut()
                    .layout(&mut child_trees[0], renderer, &loose);
                (cn.size(), vec![cn])
            };
            let aligned_w = if cfg.align_x.is_some()
                && !matches!(cfg.width, Length::Shrink)
                && base_inner.max().width.is_finite()
            {
                base_inner.max().width
            } else {
                csize
                    .width
                    .clamp(base_inner.min().width, base_inner.max().width)
            };
            let aligned_h = if cfg.align_y.is_some()
                && !matches!(cfg.height, Length::Shrink)
                && base_inner.max().height.is_finite()
            {
                base_inner.max().height
            } else {
                csize
                    .height
                    .clamp(base_inner.min().height, base_inner.max().height)
            };
            let dx = match cfg.align_x {
                Some(alignment::Horizontal::Center) => ((aligned_w - csize.width) * 0.5).round(),
                Some(alignment::Horizontal::Right) => (aligned_w - csize.width).round(),
                _ => 0.0,
            };
            let dy = match cfg.align_y {
                Some(alignment::Vertical::Center) => ((aligned_h - csize.height) * 0.5).round(),
                Some(alignment::Vertical::Bottom) => (aligned_h - csize.height).round(),
                _ => 0.0,
            };
            let placed = Self::shift_nodes(
                raw_children,
                total_pad.left + dx,
                total_pad.top + dy,
            );
            let size = resolve_finite(
                limits,
                cfg.width,
                cfg.height,
                Size::new(aligned_w + pad_h, aligned_h + pad_v),
            );
            return layout::Node::with_children(size, placed);
        }

        let child_hint = content.as_widget().size();
        let (child_rel_w, _child_rel_h) = Self::child_relative_axes(child_hint, child_trees);
        let child_has_explicit_fixed_h = !cfg.content_is_layout_delegate
            && !child_hint.height.is_fill()
            && (matches!(child_hint.height, Length::Fixed(_))
                || super::downcast_box_tree_state(super::unwrap_transparent_scopes(
                    &child_trees[0],
                ))
                .is_some_and(|st| st.meta.flex_grid.has_explicit_height));
        // True container boxes (not same-element layout/control delegates) pass loose `(0, 0)` min
        // constraints to their child, matching `iced::widget::Container::layout` (`&limits.loose()`)
        // and `IssBox`'s aligned branch so adding `hover:`/`shadow-lg` never stretches fixed children.
        // Block-level auto-width column children (`col_tw` without `w-*`/`w-fit`/`inline-flex`)
        // still expand to fill a definite-width block container per CSS block layout.
        let loose_child = !cfg.content_is_layout_delegate;
        let base_max_w = base_inner.max().width;
        let tight_base_w = base_max_w.is_finite()
            && (base_max_w - base_inner.min().width).abs() < 1e-3
            && base_max_w > 0.0;
        let definite_base_w =
            base_max_w.is_finite() && (!matches!(cfg.width, Length::Shrink) || tight_base_w);
        let stretch_block_w =
            child_is_block_auto_w && definite_base_w && !cfg.allow_overflow_x;
        let inner_min_w = if stretch_block_w {
            base_max_w
        } else if loose_child
            || (cfg.allow_overflow_x && !child_hint.width.is_fill() && !child_rel_w)
        {
            0.0
        } else {
            base_inner.min().width
        };
        let inner_min_h = if loose_child
            || (cfg.allow_overflow_y
                && !child_hint.height.is_fill()
                && !cfg.content_is_layout_delegate)
        {
            0.0
        } else {
            base_inner.min().height
        };
        let inner_max_w = if cfg.allow_overflow_x && !child_hint.width.is_fill() && !child_rel_w {
            f32::INFINITY
        } else {
            base_inner.max().width
        };
        let inner_max_h = if (cfg.allow_overflow_y
            && !child_hint.height.is_fill()
            && !cfg.content_is_layout_delegate)
            || child_has_explicit_fixed_h
        {
            f32::INFINITY
        } else {
            base_inner.max().height
        };
        let inner_limits = layout::Limits::new(
            Size::new(inner_min_w, inner_min_h),
            Size::new(inner_max_w, inner_max_h),
        );
        if let Some(inf) = inflow.filter(|p| !p.is_empty()) {
            let (csize, raw_children) = Self::layout_inflow_group_parts(
                content,
                child_trees,
                renderer,
                &inner_limits,
                inf,
                false,
            );
            let placed = Self::shift_nodes(raw_children, total_pad.left, total_pad.top);
            let intrinsic = Size::new(csize.width + pad_h, csize.height + pad_v);
            let size = resolve_finite(limits, cfg.width, cfg.height, intrinsic);
            return layout::Node::with_children(size, placed);
        }
        let raw_node = content
            .as_widget_mut()
            .layout(&mut child_trees[0], renderer, &inner_limits);
        let intrinsic = Size::new(
            raw_node.size().width + pad_h,
            raw_node.size().height + pad_v,
        );
        let size = resolve_finite(limits, cfg.width, cfg.height, intrinsic);
        // Under RTL, single-child non-block `box_tw` (`display: flex; justify-content: flex-start`)
        // places its child flush against the inline-start (right) padding edge.
        let rtl_dx = if !cfg.is_block_container
            && !cfg.content_is_layout_delegate
            && cfg.align_x.is_none()
            && crate::selector_ctx::is_current_direction_rtl()
        {
            ((size.width - pad_h - raw_node.size().width).max(0.0)).round()
        } else {
            0.0
        };
        let content_node = raw_node.move_to(Point::new(total_pad.left + rtl_dx, total_pad.top));
        layout::Node::with_children(size, vec![content_node])
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn layout_with_margin_parts(
        content: &mut iced::Element<'a, Message, Theme, Renderer>,
        has_wrapped_scrollable: bool,
        cfg: &IssBoxConfig,
        child_trees: &mut [Tree],
        renderer: &Renderer,
        limits: &layout::Limits,
        inflow: Option<&InflowPseudos>,
        user_resized: Option<Size>,
    ) -> (layout::Node, Size) {
        if cfg.is_contents || (!cfg.has_margin && cfg.margin_auto_mask == 0) {
            let snode = Self::layout_surface_parts(
                content,
                has_wrapped_scrollable,
                cfg,
                child_trees,
                renderer,
                limits,
                inflow,
                user_resized,
            );
            let sz = snode.size();
            return (snode, sz);
        }

        let [mt, mr, mb, ml] = Self::resolve_margin(cfg, limits.max().width);
        let inner_hint = Self::surface_size_hint(cfg);
        let am = cfg.margin_auto_mask;
        let auto_t = (am & 1) != 0;
        let auto_r = (am & 2) != 0;
        let auto_b = (am & 4) != 0;
        let auto_l = (am & 8) != 0;

        // Inside `IssFlex`, CSS Flexbox Section 8.1 auto margins are distributed directly by
        // `IssFlex` across line free space rather than expanding the flex item to `Length::Fill`.
        let in_flex_item =
            crate::frame_context::FrameContext::with(|fc| fc.in_flex_item_layout.get());
        if am != 0 && !in_flex_item {
            let outer_w = if auto_l || auto_r || inner_hint.width.is_fill() || cfg.is_flex_1 {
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
            let fixed_h_margin =
                (if auto_l { 0.0 } else { ml }) + (if auto_r { 0.0 } else { mr });
            let fixed_v_margin =
                (if auto_t { 0.0 } else { mt }) + (if auto_b { 0.0 } else { mb });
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
            let snode = Self::layout_surface_parts(
                content,
                has_wrapped_scrollable,
                cfg,
                child_trees,
                renderer,
                &loose,
                inflow,
                user_resized,
            );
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

            let outer_size =
                resolve_finite(outer_limits, outer_w, outer_h, Size::new(aligned_w, aligned_h));
            (snode.move_to(Point::new(dx, dy)), outer_size)
        } else {
            let eff_ml = if auto_l { 0.0 } else { ml };
            let eff_mr = if auto_r { 0.0 } else { mr };
            let eff_mt = if auto_t { 0.0 } else { mt };
            let eff_mb = if auto_b { 0.0 } else { mb };
            let outer_w = if inner_hint.width.is_fill() || cfg.is_flex_1 {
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
            let sum_h = eff_ml + eff_mr;
            let sum_v = eff_mt + eff_mb;
            let loose_w =
                outer_limits.max().width.is_finite() && outer_limits.min().width + 0.5 < outer_limits.max().width;
            let loose_h =
                outer_limits.max().height.is_finite() && outer_limits.min().height + 0.5 < outer_limits.max().height;
            let explicit_px_w = match cfg.style_width {
                Some(IssLength::Px(px)) => Some((px + cfg.content_extra.width).max(0.0)),
                _ => match cfg.width {
                    Length::Fixed(px) => Some(px.max(0.0)),
                    _ => None,
                },
            };
            let explicit_px_h = match cfg.style_height {
                Some(IssLength::Px(px)) => Some((px + cfg.content_extra.height).max(0.0)),
                _ => match cfg.height {
                    Length::Fixed(px) => Some(px.max(0.0)),
                    _ => None,
                },
            };
            let inner_limits = if sum_h >= 0.0 && sum_v >= 0.0 {
                let shrunk = outer_limits.shrink(Size::new(sum_h, sum_v));
                // Per CSS Box Model & Flexbox cross-axis sizing, a fixed `w-[Npx]` / `h-[Npx]`
                // box with positive margin (`ml-8 w-[64px]` inside `92px`) MUST NOT shrink below
                // its explicit pixel size when outer limits are loose; it overflows cleanly.
                let max_w = match explicit_px_w {
                    Some(px) if loose_w => shrunk.max().width.max(px),
                    _ => shrunk.max().width,
                };
                let max_h = match explicit_px_h {
                    Some(px) if loose_h => shrunk.max().height.max(px),
                    _ => shrunk.max().height,
                };
                layout::Limits::new(shrunk.min(), Size::new(max_w, max_h))
            } else {
                let explicit_full_w = matches!(
                    cfg.style_width,
                    Some(
                        IssLength::Full
                            | IssLength::Percent(_)
                            | IssLength::Fraction(_, _)
                            | IssLength::CalcLinear(_, _)
                    )
                );
                let explicit_full_h = matches!(
                    cfg.style_height,
                    Some(
                        IssLength::Full
                            | IssLength::Percent(_)
                            | IssLength::Fraction(_, _)
                            | IssLength::CalcLinear(_, _)
                    )
                );
                let tight_outer_w = outer_limits.max().width.is_finite()
                    && (outer_limits.max().width - outer_limits.min().width).abs() < 1e-3
                    && outer_limits.max().width > 0.0;
                let tight_outer_h = outer_limits.max().height.is_finite()
                    && (outer_limits.max().height - outer_limits.min().height).abs() < 1e-3
                    && outer_limits.max().height > 0.0;
                let mut max_w = if outer_limits.max().width.is_finite() {
                    if explicit_full_w && sum_h < 0.0 {
                        outer_limits.max().width
                    } else {
                        (outer_limits.max().width - sum_h).max(0.0)
                    }
                } else {
                    f32::INFINITY
                };
                if let Some(px) = explicit_px_w
                    && loose_w && sum_h > 0.0 {
                        max_w = max_w.max(px);
                    }
                let mut max_h = if outer_limits.max().height.is_finite() {
                    if explicit_full_h && sum_v < 0.0 {
                        outer_limits.max().height
                    } else {
                        (outer_limits.max().height - sum_v).max(0.0)
                    }
                } else {
                    f32::INFINITY
                };
                if let Some(px) = explicit_px_h
                    && loose_h && sum_v > 0.0 {
                        max_h = max_h.max(px);
                    }
                let min_w = if (outer_w.is_fill() || (tight_outer_w && sum_h < 0.0)) && max_w.is_finite() {
                    max_w
                } else {
                    (outer_limits.min().width - sum_h.max(0.0))
                        .max(0.0)
                        .min(max_w)
                };
                let min_h = if (outer_h.is_fill() || (tight_outer_h && sum_v < 0.0)) && max_h.is_finite() {
                    max_h
                } else {
                    (outer_limits.min().height - sum_v.max(0.0))
                        .max(0.0)
                        .min(max_h)
                };
                layout::Limits::new(Size::new(min_w, min_h), Size::new(max_w, max_h))
            };
            let snode = Self::layout_surface_parts(
                content,
                has_wrapped_scrollable,
                cfg,
                child_trees,
                renderer,
                &inner_limits,
                inflow,
                user_resized,
            );
            let ssz = snode.size();
            let outer_size = resolve_finite(
                outer_limits,
                outer_w,
                outer_h,
                Size::new((ssz.width + sum_h).max(0.0), (ssz.height + sum_v).max(0.0)),
            );
            (snode.move_to(Point::new(eff_ml, eff_mt)), outer_size)
        }
    }

    /// Lays out an out-of-flow (`position: absolute` / `fixed`) `::before` or `::after` pseudo
    /// element relative to the host's padding box.
    pub(super) fn layout_abs_pseudo(
        ps: &IssStyle,
        rtl: bool,
        ptree: &mut Tree,
        renderer: &Renderer,
        pad_box: Rectangle,
        host_pad: [f32; 4],
    ) -> layout::Node {
        let mut pbox = build_pseudo_box::<Message, Theme, Renderer>(ps, rtl);
        ptree.diff(&pbox as &dyn Widget<Message, Theme, Renderer>);
        let sref = ps.as_style_ref();
        let left = resolve_offset_px(sref.pos_left(), pad_box.width);
        let right = resolve_offset_px(sref.pos_right(), pad_box.width);
        let top = resolve_offset_px(sref.pos_top(), pad_box.height);
        let bottom = resolve_offset_px(sref.pos_bottom(), pad_box.height);

        let stretch_w = match (left, right) {
            (Some(l), Some(r)) if sref.effective_width().is_none() => {
                Some((pad_box.width - l - r).max(0.0))
            }
            _ => None,
        };
        let stretch_h = match (top, bottom) {
            (Some(t), Some(b)) if sref.effective_height().is_none() => {
                Some((pad_box.height - t - b).max(0.0))
            }
            _ => None,
        };

        let min_s = Size::new(stretch_w.unwrap_or(0.0), stretch_h.unwrap_or(0.0));
        let max_s = Size::new(
            stretch_w.unwrap_or(pad_box.width),
            stretch_h.unwrap_or(pad_box.height),
        );
        let plimits = layout::Limits::new(min_s, max_s);
        let node = <IssBox<'a, Message, Theme, Renderer> as Widget<
            Message,
            Theme,
            Renderer,
        >>::layout(&mut pbox, ptree, renderer, &plimits);
        let sz = node.size();
        let x = if let Some(l) = left {
            pad_box.x + l
        } else if let Some(r) = right {
            pad_box.x + pad_box.width - r - sz.width
        } else {
            pad_box.x + host_pad[3]
        };
        let y = if let Some(t) = top {
            pad_box.y + t
        } else if let Some(b) = bottom {
            pad_box.y + pad_box.height - b - sz.height
        } else {
            pad_box.y + host_pad[0]
        };
        node.move_to(Point::new(x, y))
    }
}
