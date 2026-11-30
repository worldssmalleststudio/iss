//! Real rendered Tailwind CSS v4 pseudo-elements (`before:`, `after:`, `first-line:`,
//! `first-letter:`) for ISS widgets.

mod types;

pub(crate) use types::{
    extract_first_pseudo_config, extract_inline_pseudo_run, resolve_generated_pseudo_style,
    FirstPseudoConfig, InlinePseudoRun,
};
use types::{
    build_pseudo_box, is_pseudo_absolute, is_pseudo_block, pseudo_z_index, resolve_offset_px,
    try_draw_rounded_clipped_solid_pseudo,
};

use std::cell::RefCell;
use std::rc::Rc;

use iced::advanced::image as adv_image;
use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::text as adv_text;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::alignment;
use iced::font::Font;
use iced::widget::{container, image as widget_image, scrollable};
use iced::{event, mouse, Element, Event, Length, Point, Rectangle, Size, Vector};

use iss_core::{AlignItems, IssStyle, NodeAttr, NodeStateFlags, PseudoElement, Visibility};

use crate::container_query::{
    compute_container_content_width, ContainerQueryGuard, DynamicLayoutOverride,
    PendingLayoutOverrideGuard,
};
use crate::iss_box::{IssBox, IssBoxConfig, IssItemMeta};
use crate::selector_ctx::{
    resolve_cascaded_style, snapshot_current_selector_env_with_theme, subtree_node_attrs,
    subtree_node_states, AncestorScopeGuard, IssNodeState, IssSelectorTreeState,
};
use crate::widgets::build_iss_box_config_and_inner;

/// Internal inline flow wrapper placing optional in-flow `::before` and `::after` boxes around
/// the host's main content inside the host's padding box.
struct PseudoInnerFlow<'a, Message, Theme, Renderer> {
    before: Option<IssBox<'a, Message, Theme, Renderer>>,
    main: Rc<RefCell<Element<'a, Message, Theme, Renderer>>>,
    after: Option<IssBox<'a, Message, Theme, Renderer>>,
    vertical: bool,
    rtl: bool,
    gap: f32,
    align_items: AlignItems,
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for PseudoInnerFlow<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    fn size(&self) -> Size<Length> {
        self.main.borrow().as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.main.borrow().as_widget().size_hint()
    }

    fn children(&self) -> Vec<Tree> {
        vec![
            Tree::new(&*self.main.borrow()),
            self.before
                .as_ref()
                .map_or_else(Tree::empty, |b| Tree::new(b as &dyn Widget<Message, Theme, Renderer>)),
            self.after
                .as_ref()
                .map_or_else(Tree::empty, |a| Tree::new(a as &dyn Widget<Message, Theme, Renderer>)),
        ]
    }

    fn diff(&self, _tree: &mut Tree) {}

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        while tree.children.len() < 3 {
            tree.children.push(Tree::empty());
        }
        let max = limits.max();
        let loose = layout::Limits::new(Size::ZERO, max);

        if self.vertical {
            let mut cur_y = 0.0_f32;
            let mut max_w = 0.0_f32;
            let mut before_node = layout::Node::new(Size::ZERO);
            if let Some(ref b) = self.before {
                tree.children[1].diff(b as &dyn Widget<Message, Theme, Renderer>);
                let bn = <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::layout(
                    b,
                    &mut tree.children[1],
                    renderer,
                    &loose,
                );
                let bsz = bn.size();
                max_w = max_w.max(bsz.width);
                before_node = bn.move_to(Point::new(0.0, cur_y));
                cur_y += bsz.height + self.gap;
            }
            let main_node = self
                .main
                .borrow()
                .as_widget()
                .layout(&mut tree.children[0], renderer, &loose);
            let msz = main_node.size();
            max_w = max_w.max(msz.width);
            let main_placed = main_node.move_to(Point::new(0.0, cur_y));
            cur_y += msz.height;

            let mut after_node = layout::Node::new(Size::ZERO);
            if let Some(ref a) = self.after {
                cur_y += self.gap;
                tree.children[2].diff(a as &dyn Widget<Message, Theme, Renderer>);
                let an = <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::layout(
                    a,
                    &mut tree.children[2],
                    renderer,
                    &loose,
                );
                let asz = an.size();
                max_w = max_w.max(asz.width);
                after_node = an.move_to(Point::new(0.0, cur_y));
                cur_y += asz.height;
            }
            let total = limits.resolve(Length::Shrink, Length::Shrink, Size::new(max_w, cur_y));
            return layout::Node::with_children(total, vec![main_placed, before_node, after_node]);
        }

        // Horizontal inline flow (before -> main -> after in LTR; after -> main -> before in RTL).
        let mut before_raw = None;
        let mut before_w = 0.0_f32;
        if let Some(ref b) = self.before {
            tree.children[1].diff(b as &dyn Widget<Message, Theme, Renderer>);
            let bn = <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::layout(
                b,
                &mut tree.children[1],
                renderer,
                &loose,
            );
            before_w = bn.size().width;
            before_raw = Some(bn);
        }
        let mut after_raw = None;
        let mut after_w = 0.0_f32;
        if let Some(ref a) = self.after {
            tree.children[2].diff(a as &dyn Widget<Message, Theme, Renderer>);
            let an = <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::layout(
                a,
                &mut tree.children[2],
                renderer,
                &loose,
            );
            after_w = an.size().width;
            after_raw = Some(an);
        }
        let gap_before = if before_raw.is_some() { self.gap } else { 0.0 };
        let gap_after = if after_raw.is_some() { self.gap } else { 0.0 };
        let rem_w = if max.width.is_finite() {
            (max.width - before_w - after_w - gap_before - gap_after).max(0.0)
        } else {
            f32::INFINITY
        };
        let main_limits = layout::Limits::new(Size::ZERO, Size::new(rem_w, max.height));
        let main_raw = self
            .main
            .borrow()
            .as_widget()
            .layout(&mut tree.children[0], renderer, &main_limits);

        let bh = before_raw.as_ref().map_or(0.0, |n| n.size().height);
        let mh = main_raw.size().height;
        let ah = after_raw.as_ref().map_or(0.0, |n| n.size().height);
        let row_h = bh.max(mh).max(ah);
        let mw = main_raw.size().width;
        let total_w = before_w + gap_before + mw + gap_after + after_w;

        let cross_y = |h: f32| -> f32 {
            match self.align_items {
                AlignItems::Center => ((row_h - h) * 0.5).max(0.0).round(),
                AlignItems::End => (row_h - h).max(0.0),
                _ => 0.0,
            }
        };

        let (bx, mx, ax) = if self.rtl {
            let ax = 0.0;
            let mx = after_w + gap_after;
            let bx = mx + mw + gap_before;
            (bx, mx, ax)
        } else {
            let bx = 0.0;
            let mx = before_w + gap_before;
            let ax = mx + mw + gap_after;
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

        let total = limits.resolve(Length::Shrink, Length::Shrink, Size::new(total_w, row_h));
        layout::Node::with_children(total, vec![main_placed, before_placed, after_placed])
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if let (Some(main_layout), Some(mt)) = (layout.children().next(), tree.children.first_mut())
        {
            self.main
                .borrow()
                .as_widget()
                .operate(mt, main_layout, renderer, operation);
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
        if let (Some(main_layout), Some(mt)) = (layout.children().next(), tree.children.first_mut())
        {
            return self.main.borrow_mut().as_widget_mut().on_event(
                mt,
                event,
                main_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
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
        let mut children = layout.children();
        let Some(main_layout) = children.next() else { return };
        let before_layout = children.next();
        let after_layout = children.next();

        if let (Some(ref b), Some(bl), Some(bt)) =
            (&self.before, before_layout, tree.children.get(1))
        {
            <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
                b, bt, renderer, theme, style, bl, cursor, viewport,
            );
        }
        if let Some(mt) = tree.children.first() {
            self.main.borrow().as_widget().draw(
                mt,
                renderer,
                theme,
                style,
                main_layout,
                cursor,
                viewport,
            );
        }
        if let (Some(ref a), Some(al), Some(at)) =
            (&self.after, after_layout, tree.children.get(2))
        {
            <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
                a, at, renderer, theme, style, al, cursor, viewport,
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
        if let (Some(main_layout), Some(mt)) = (layout.children().next(), tree.children.first()) {
            return self.main.borrow().as_widget().mouse_interaction(
                mt,
                main_layout,
                cursor,
                viewport,
                renderer,
            );
        }
        mouse::Interaction::None
    }
}

/// Container widget that renders real `before:` and `after:` pseudo-elements (both in-flow
/// prefixes/badges and `position: absolute` overlays) alongside full extended selector evaluation.
pub struct IssPseudoBox<'a, Message, Theme, Renderer> {
    content: Rc<RefCell<Element<'a, Message, Theme, Renderer>>>,
    base_style: Box<IssStyle>,
    align_x_override: Option<alignment::Horizontal>,
    align_y_override: Option<alignment::Vertical>,
    skip_user_padding: bool,
    forced_state: IssNodeState,
    content_is_layout_delegate: bool,
}

impl<'a, Message, Theme, Renderer> IssPseudoBox<'a, Message, Theme, Renderer> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        content: Element<'a, Message, Theme, Renderer>,
        base_style: IssStyle,
        align_x_override: Option<alignment::Horizontal>,
        align_y_override: Option<alignment::Vertical>,
        skip_user_padding: bool,
        forced_state: IssNodeState,
        content_is_layout_delegate: bool,
    ) -> Self {
        Self {
            content: Rc::new(RefCell::new(content)),
            base_style: Box::new(base_style),
            align_x_override,
            align_y_override,
            skip_user_padding,
            forced_state,
            content_is_layout_delegate,
        }
    }

    fn resolve_state_and_pseudos(
        &self,
        self_states: NodeStateFlags,
        desc_states: NodeStateFlags,
        desc_attrs: &[NodeAttr],
    ) -> (IssStyle, Option<IssStyle>, Option<IssStyle>, bool) {
        let is_empty = self.forced_state.flags().contains(NodeStateFlags::EMPTY);
        let (ctx, desc_ops, direct_ops) = snapshot_current_selector_env_with_theme(
            self_states,
            self.forced_state.attrs(),
            desc_states,
            desc_attrs,
            is_empty,
            self.forced_state.theme_scope_raw(),
        );
        let themed_base;
        let pseudo_src = if self.base_style.has_theme_tokens() {
            themed_base = crate::theme_scope::resolve_with_active_theme(&self.base_style);
            &themed_base
        } else {
            self.base_style.as_ref()
        };
        let effective = resolve_cascaded_style(pseudo_src, &ctx, &desc_ops, &direct_ops);
        let sref = pseudo_src.as_style_ref();
        let before = resolve_generated_pseudo_style(&sref, &effective, PseudoElement::Before, &ctx);
        let after = resolve_generated_pseudo_style(&sref, &effective, PseudoElement::After, &ctx);
        (effective, before, after, ctx.direction.is_rtl())
    }

    fn build_host_cfg(&self, effective: &IssStyle, rtl: bool) -> IssBoxConfig
    where
        Message: 'a,
        Theme: container::Catalog + scrollable::Catalog + 'a,
        <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
        <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
        Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        let sref = effective.as_style_ref();
        let has_hover_variant = !sref.variants().is_empty()
            && sref
                .variants()
                .iter()
                .any(|v| v.key.contains(iss_core::VariantKey::HOVER));
        let hover_state = if has_hover_variant {
            let hs = sref.hover_state();
            if hs.is_empty() { None } else { Some(hs) }
        } else {
            None
        };
        let eff_align_x = self.align_x_override.or(if rtl {
            Some(alignment::Horizontal::Right)
        } else {
            None
        });
        build_iss_box_config_and_inner(
            &sref,
            eff_align_x,
            self.align_y_override,
            self.skip_user_padding,
            hover_state,
        )
    }

    fn build_host_box(
        &self,
        effective: &IssStyle,
        before_inflow: Option<&IssStyle>,
        after_inflow: Option<&IssStyle>,
        rtl: bool,
    ) -> IssBox<'a, Message, Theme, Renderer>
    where
        Message: 'a,
        Theme: container::Catalog + scrollable::Catalog + 'a,
        <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
        <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
        Renderer: adv_text::Renderer<Font = Font>
            + adv_image::Renderer<Handle = widget_image::Handle>
            + 'static,
    {
        let cfg = self.build_host_cfg(effective, rtl);
        let vertical = before_inflow.is_some_and(is_pseudo_block)
            || after_inflow.is_some_and(is_pseudo_block);
        let eff_ref = effective.as_style_ref();
        let gap = if vertical {
            eff_ref.gap_y().unwrap_or(0.0)
        } else {
            eff_ref.gap_x().unwrap_or(0.0)
        };
        let align_items = eff_ref.align_items().unwrap_or(AlignItems::Center);
        let flow = PseudoInnerFlow {
            before: before_inflow.map(|ps| build_pseudo_box(ps, rtl)),
            main: Rc::clone(&self.content),
            after: after_inflow.map(|ps| build_pseudo_box(ps, rtl)),
            vertical,
            rtl,
            gap,
            align_items,
        };
        IssBox::new(Element::new(flow), cfg)
    }

    fn layout_abs_pseudo(
        ps: &IssStyle,
        pbox: &IssBox<'a, Message, Theme, Renderer>,
        ptree: &mut Tree,
        renderer: &Renderer,
        pad_box: Rectangle,
        host_pad: [f32; 4],
    ) -> layout::Node
    where
        Message: 'a,
        Theme: container::Catalog + scrollable::Catalog + 'a,
        <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
        <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
        Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
    {
        ptree.diff(pbox as &dyn Widget<Message, Theme, Renderer>);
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
        let node = <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::layout(
            pbox, ptree, renderer, &plimits,
        );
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

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssPseudoBox<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: adv_text::Renderer<Font = Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<IssSelectorTreeState>()
    }

    fn state(&self) -> tree::State {
        let is_empty = self.forced_state.flags().contains(NodeStateFlags::EMPTY);
        let attrs = if self.forced_state.attrs().is_empty() {
            None
        } else {
            Some(Box::new(self.forced_state.attrs().to_vec()))
        };
        let may_hide = self.base_style.is_hidden()
            || self.base_style.is_sr_only()
            || self.base_style.as_style_ref().variants().iter().any(|e| {
                matches!(
                    e.op,
                    iss_core::StyleOp::Display(iss_core::Display::None)
                        | iss_core::StyleOp::SrOnly(true)
                )
            })
            || self
                .base_style
                .as_style_ref()
                .extended_variants()
                .iter()
                .any(|e| {
                    matches!(
                        e.op,
                        iss_core::StyleOp::Display(iss_core::Display::None)
                            | iss_core::StyleOp::SrOnly(true)
                    )
                });
        tree::State::new(IssSelectorTreeState::new(
            *self.base_style.selector_markers(),
            self.forced_state.flags(),
            attrs,
            is_empty,
            may_hide,
        ))
    }

    fn children(&self) -> Vec<Tree> {
        let init_meta = self.build_host_cfg(&self.base_style, false).meta;
        let flow_tree = Tree {
            tag: tree::Tag::stateless(),
            state: tree::State::None,
            children: vec![Tree::new(&*self.content.borrow()), Tree::empty(), Tree::empty()],
        };
        let host_box_tree = Tree {
            tag: tree::Tag::of::<IssItemMeta>(),
            state: tree::State::new(init_meta),
            children: vec![flow_tree],
        };
        // [0] = host IssBox (containing PseudoInnerFlow: [main, in-flow before, in-flow after]),
        // [1] = abs before tree, [2] = abs after tree.
        vec![host_box_tree, Tree::empty(), Tree::empty()]
    }

    fn diff(&self, tree: &mut Tree) {
        let st = tree.state.downcast_mut::<IssSelectorTreeState>();
        st.markers = *self.base_style.selector_markers();
        st.forced_states = self.forced_state.flags();
        st.forced_attrs = if self.forced_state.attrs().is_empty() {
            None
        } else {
            Some(Box::new(self.forced_state.attrs().to_vec()))
        };
        st.is_empty = self.forced_state.flags().contains(NodeStateFlags::EMPTY);
        let init_meta = self.build_host_cfg(&self.base_style, false).meta;
        if tree.children.len() == 3
            && tree.children[0].tag == tree::Tag::of::<IssItemMeta>()
            && !tree.children[0].children.is_empty()
            && !tree.children[0].children[0].children.is_empty()
        {
            *tree.children[0].state.downcast_mut::<IssItemMeta>() = init_meta;
            tree.children[0].children[0].children[0].diff(&*self.content.borrow());
        } else {
            tree.children = self.children();
        }
    }

    fn size(&self) -> Size<Length> {
        let sref = self.base_style.as_style_ref();
        if sref.visibility() == Some(Visibility::Collapse) {
            return Size::new(Length::Fixed(0.0), Length::Fixed(0.0));
        }
        if matches!(
            sref.position(),
            Some(iss_core::Position::Absolute | iss_core::Position::Fixed)
        ) {
            return Size::new(Length::Fill, Length::Fill);
        }
        let (w, h, _) = crate::widgets::resolve_box_lengths_pub(&sref);
        let inner = Size::new(w, h);
        let auto_mask = sref.margin_auto_mask();
        let auto_h = (auto_mask & 0b1010) != 0;
        let auto_v = (auto_mask & 0b0101) != 0;
        if auto_h || auto_v {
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
        } else if sref.has_margin() {
            let is_flex_1 = sref.is_flex_grow()
                && sref.flex_basis() == Some(iss_core::IssLength::Percent(0.0));
            Size::new(
                if inner.width.is_fill() || is_flex_1 {
                    Length::Fill
                } else {
                    Length::Shrink
                },
                if inner.height.is_fill() {
                    Length::Fill
                } else {
                    Length::Shrink
                },
            )
        } else {
            inner
        }
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let main_tree = &tree.children[0].children[0].children[0];
        let desc_states = subtree_node_states(main_tree);
        let desc_attrs = subtree_node_attrs(main_tree);
        let self_states = tree
            .state
            .downcast_ref::<IssSelectorTreeState>()
            .effective_self_states();

        let (effective, before_opt, after_opt, rtl) =
            self.resolve_state_and_pseudos(self_states, desc_states, &desc_attrs);
        let is_hidden = effective.is_hidden() || effective.is_sr_only();
        tree.state.downcast_mut::<IssSelectorTreeState>().last_hidden = is_hidden;
        if is_hidden {
            return layout::Node::new(Size::ZERO);
        }

        let (before_inflow, before_abs) = match before_opt {
            Some(ps) if is_pseudo_absolute(&ps) => (None, Some(ps)),
            Some(ps) => (Some(ps), None),
            None => (None, None),
        };
        let (after_inflow, after_abs) = match after_opt {
            Some(ps) if is_pseudo_absolute(&ps) => (None, Some(ps)),
            Some(ps) => (Some(ps), None),
            None => (None, None),
        };

        let host_box = self.build_host_box(
            &effective,
            before_inflow.as_ref(),
            after_inflow.as_ref(),
            rtl,
        );
        let eff_ref = effective.as_style_ref();
        let bw = eff_ref.effective_border_widths();
        let host_pad = eff_ref.resolved_padding();

        let sref = self.base_style.as_style_ref();
        let _guard = AncestorScopeGuard::enter(
            *sref.selector_markers(),
            self_states,
            desc_states,
            self.forced_state.attrs().to_vec(),
            desc_attrs,
            sref.descendant_entries(),
            sref.direct_child_entries(),
            self.content_is_layout_delegate,
            self.forced_state.theme_scope_raw(),
        );
        let _cq_guard = if effective.is_query_container() {
            let host_cfg = self.build_host_cfg(&effective, rtl);
            let cq_w = compute_container_content_width(&host_cfg, limits);
            ContainerQueryGuard::enter(cq_w, effective.container_name())
        } else {
            ContainerQueryGuard::none()
        };
        let _layout_ov_guard = if self.content_is_layout_delegate {
            PendingLayoutOverrideGuard::enter(DynamicLayoutOverride::from_style(&effective))
        } else {
            PendingLayoutOverrideGuard::none()
        };

        let host_node = <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::layout(
            &host_box,
            &mut tree.children[0],
            renderer,
            limits,
        );
        let host_size = host_node.size();

        // Compute host padding-box rectangle relative to IssPseudoBox origin (0, 0).
        let surface_bounds = host_node
            .children()
            .first()
            .map_or_else(|| Rectangle::new(Point::ORIGIN, host_size), layout::Node::bounds);
        let pad_box = Rectangle {
            x: surface_bounds.x + bw[3],
            y: surface_bounds.y + bw[0],
            width: (surface_bounds.width - bw[3] - bw[1]).max(0.0),
            height: (surface_bounds.height - bw[0] - bw[2]).max(0.0),
        };

        let abs_before_node = if let Some(ref ps) = before_abs {
            let pbox = build_pseudo_box(ps, rtl);
            Self::layout_abs_pseudo(ps, &pbox, &mut tree.children[1], renderer, pad_box, host_pad)
        } else {
            layout::Node::new(Size::ZERO)
        };
        let abs_after_node = if let Some(ref ps) = after_abs {
            let pbox = build_pseudo_box(ps, rtl);
            Self::layout_abs_pseudo(ps, &pbox, &mut tree.children[2], renderer, pad_box, host_pad)
        } else {
            layout::Node::new(Size::ZERO)
        };

        layout::Node::with_children(host_size, vec![host_node, abs_before_node, abs_after_node])
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let Some(host_layout) = layout.children().next() else { return };
        let main_tree = &tree.children[0].children[0].children[0];
        let desc_states = subtree_node_states(main_tree);
        let desc_attrs = subtree_node_attrs(main_tree);
        let self_states = tree
            .state
            .downcast_ref::<IssSelectorTreeState>()
            .effective_self_states();
        let (effective, before_opt, after_opt, rtl) =
            self.resolve_state_and_pseudos(self_states, desc_states, &desc_attrs);
        let before_inflow = before_opt.filter(|ps| !is_pseudo_absolute(ps));
        let after_inflow = after_opt.filter(|ps| !is_pseudo_absolute(ps));
        let host_box = self.build_host_box(
            &effective,
            before_inflow.as_ref(),
            after_inflow.as_ref(),
            rtl,
        );
        let sref = self.base_style.as_style_ref();
        let _guard = AncestorScopeGuard::enter(
            *sref.selector_markers(),
            self_states,
            desc_states,
            self.forced_state.attrs().to_vec(),
            desc_attrs,
            sref.descendant_entries(),
            sref.direct_child_entries(),
            self.content_is_layout_delegate,
            self.forced_state.theme_scope_raw(),
        );
        let _cq_guard = if effective.is_query_container() {
            let surface_bounds = host_layout
                .children()
                .next()
                .map_or_else(|| host_layout.bounds(), |l| l.bounds());
            let bw = effective.as_style_ref().effective_border_widths();
            let pd = effective.as_style_ref().resolved_padding();
            let insets = bw[1] + bw[3] + pd[1] + pd[3];
            ContainerQueryGuard::enter(
                (surface_bounds.width - insets).max(0.0),
                effective.container_name(),
            )
        } else {
            ContainerQueryGuard::none()
        };
        <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::operate(
            &host_box,
            &mut tree.children[0],
            host_layout,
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
        let Some(host_layout) = layout.children().next() else {
            return event::Status::Ignored;
        };
        let surface_bounds = host_layout
            .children()
            .next()
            .map_or_else(|| host_layout.bounds(), |l| l.bounds());
        let is_over = cursor.is_over(surface_bounds);
        {
            let st = tree.state.downcast_mut::<IssSelectorTreeState>();
            st.live_hover = is_over;
            match &event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if is_over => {
                    st.live_pressed = true;
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    st.live_pressed = false;
                }
                _ => {}
            }
        }
        let main_tree = &tree.children[0].children[0].children[0];
        let desc_states = subtree_node_states(main_tree);
        let desc_attrs = subtree_node_attrs(main_tree);
        let self_states = tree
            .state
            .downcast_ref::<IssSelectorTreeState>()
            .effective_self_states();
        let (effective, before_opt, after_opt, rtl) =
            self.resolve_state_and_pseudos(self_states, desc_states, &desc_attrs);
        if effective.is_hidden() || effective.is_sr_only() {
            return event::Status::Ignored;
        }
        let before_inflow = before_opt.filter(|ps| !is_pseudo_absolute(ps));
        let after_inflow = after_opt.filter(|ps| !is_pseudo_absolute(ps));
        let mut host_box = self.build_host_box(
            &effective,
            before_inflow.as_ref(),
            after_inflow.as_ref(),
            rtl,
        );
        let sref = self.base_style.as_style_ref();
        let _guard = AncestorScopeGuard::enter(
            *sref.selector_markers(),
            self_states,
            desc_states,
            self.forced_state.attrs().to_vec(),
            desc_attrs,
            sref.descendant_entries(),
            sref.direct_child_entries(),
            self.content_is_layout_delegate,
            self.forced_state.theme_scope_raw(),
        );
        let _cq_guard = if effective.is_query_container() {
            let bw = effective.as_style_ref().effective_border_widths();
            let pd = effective.as_style_ref().resolved_padding();
            let insets = bw[1] + bw[3] + pd[1] + pd[3];
            ContainerQueryGuard::enter(
                (surface_bounds.width - insets).max(0.0),
                effective.container_name(),
            )
        } else {
            ContainerQueryGuard::none()
        };
        <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::on_event(
            &mut host_box,
            &mut tree.children[0],
            event,
            host_layout,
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
        let mut children = layout.children();
        let Some(host_layout) = children.next() else { return };
        let abs_before_layout = children.next();
        let abs_after_layout = children.next();

        let surface_bounds = host_layout
            .children()
            .next()
            .map_or_else(|| host_layout.bounds(), |l| l.bounds());
        let main_tree = &tree.children[0].children[0].children[0];
        let desc_states = subtree_node_states(main_tree);
        let desc_attrs = subtree_node_attrs(main_tree);
        let mut self_states = tree
            .state
            .downcast_ref::<IssSelectorTreeState>()
            .effective_self_states();
        if cursor.is_over(surface_bounds) {
            self_states = self_states.union(NodeStateFlags::HOVER);
        }

        let (effective, before_opt, after_opt, rtl) =
            self.resolve_state_and_pseudos(self_states, desc_states, &desc_attrs);
        if effective.is_hidden() || effective.is_sr_only() {
            return;
        }

        let (before_inflow, before_abs) = match before_opt {
            Some(ps) if is_pseudo_absolute(&ps) => (None, Some(ps)),
            Some(ps) => (Some(ps), None),
            None => (None, None),
        };
        let (after_inflow, after_abs) = match after_opt {
            Some(ps) if is_pseudo_absolute(&ps) => (None, Some(ps)),
            Some(ps) => (Some(ps), None),
            None => (None, None),
        };

        let host_box = self.build_host_box(
            &effective,
            before_inflow.as_ref(),
            after_inflow.as_ref(),
            rtl,
        );
        let sref = self.base_style.as_style_ref();
        let _guard = AncestorScopeGuard::enter(
            *sref.selector_markers(),
            self_states,
            desc_states,
            self.forced_state.attrs().to_vec(),
            desc_attrs,
            sref.descendant_entries(),
            sref.direct_child_entries(),
            self.content_is_layout_delegate,
            self.forced_state.theme_scope_raw(),
        );
        let _cq_guard = if effective.is_query_container() {
            let bw = effective.as_style_ref().effective_border_widths();
            let pd = effective.as_style_ref().resolved_padding();
            let insets = bw[1] + bw[3] + pd[1] + pd[3];
            ContainerQueryGuard::enter(
                (surface_bounds.width - insets).max(0.0),
                effective.container_name(),
            )
        } else {
            ContainerQueryGuard::none()
        };

        let draw_abs = |renderer: &mut Renderer, ps: &IssStyle, al: Layout<'_>, at: &Tree| {
            let pbox = build_pseudo_box(ps, rtl);
            <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
                &pbox, at, renderer, theme, style, al, cursor, viewport,
            );
        };

        // Negative z-index absolute pseudos behind host.
        if let (Some(ref ps), Some(al)) = (&before_abs, abs_before_layout) {
            if pseudo_z_index(ps) < 0 {
                draw_abs(renderer, ps, al, &tree.children[1]);
            }
        }
        if let (Some(ref ps), Some(al)) = (&after_abs, abs_after_layout) {
            if pseudo_z_index(ps) < 0 {
                draw_abs(renderer, ps, al, &tree.children[2]);
            }
        }

        <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
            &host_box,
            &tree.children[0],
            renderer,
            theme,
            style,
            host_layout,
            cursor,
            viewport,
        );

        // Non-negative z-index absolute pseudos above host (clipped to host inner padding-box
        // and rounded corners when `overflow-hidden` / `overflow-clip` is active).
        let eff_ref = effective.as_style_ref();
        let is_clipped = eff_ref.is_clipped();
        let bw = eff_ref.effective_border_widths();
        let inner_bounds = Rectangle {
            x: surface_bounds.x + bw[3],
            y: surface_bounds.y + bw[0],
            width: (surface_bounds.width - bw[3] - bw[1]).max(0.0),
            height: (surface_bounds.height - bw[0] - bw[2]).max(0.0),
        };
        let clip_rect = if is_clipped {
            inner_bounds.intersection(viewport)
        } else {
            Some(*viewport)
        };
        if let Some(clip) = clip_rect {
            if is_clipped {
                let outer_r = eff_ref.resolved_border_radius();
                let inner_r = [
                    (outer_r[0] - bw[0].max(bw[3])).max(0.0),
                    (outer_r[1] - bw[0].max(bw[1])).max(0.0),
                    (outer_r[2] - bw[2].max(bw[1])).max(0.0),
                    (outer_r[3] - bw[2].max(bw[3])).max(0.0),
                ];
                let has_inner_r = inner_r.iter().any(|&r| r > 0.0);
                let _rclip = has_inner_r.then(|| {
                    crate::decorators::RoundedClipGuard::push(crate::decorators::RoundedClipRect {
                        bounds: inner_bounds,
                        radius: inner_r,
                    })
                });
                renderer.with_layer(clip, |renderer| {
                    if let (Some(ref ps), Some(al)) = (&before_abs, abs_before_layout) {
                        let p_bounds = al
                            .children()
                            .next()
                            .map_or_else(|| al.bounds(), |l| l.bounds());
                        if pseudo_z_index(ps) >= 0
                            && (!has_inner_r
                                || !try_draw_rounded_clipped_solid_pseudo(
                                    renderer,
                                    ps,
                                    p_bounds,
                                    inner_bounds,
                                    inner_r,
                                ))
                        {
                            draw_abs(renderer, ps, al, &tree.children[1]);
                        }
                    }
                    if let (Some(ref ps), Some(al)) = (&after_abs, abs_after_layout) {
                        let p_bounds = al
                            .children()
                            .next()
                            .map_or_else(|| al.bounds(), |l| l.bounds());
                        if pseudo_z_index(ps) >= 0
                            && (!has_inner_r
                                || !try_draw_rounded_clipped_solid_pseudo(
                                    renderer,
                                    ps,
                                    p_bounds,
                                    inner_bounds,
                                    inner_r,
                                ))
                        {
                            draw_abs(renderer, ps, al, &tree.children[2]);
                        }
                    }
                });
            } else {
                if let (Some(ref ps), Some(al)) = (&before_abs, abs_before_layout) {
                    if pseudo_z_index(ps) >= 0 {
                        draw_abs(renderer, ps, al, &tree.children[1]);
                    }
                }
                if let (Some(ref ps), Some(al)) = (&after_abs, abs_after_layout) {
                    if pseudo_z_index(ps) >= 0 {
                        draw_abs(renderer, ps, al, &tree.children[2]);
                    }
                }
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
        let Some(host_layout) = layout.children().next() else {
            return mouse::Interaction::None;
        };
        let surface_bounds = host_layout
            .children()
            .next()
            .map_or_else(|| host_layout.bounds(), |l| l.bounds());
        let main_tree = &tree.children[0].children[0].children[0];
        let desc_states = subtree_node_states(main_tree);
        let desc_attrs = subtree_node_attrs(main_tree);
        let mut self_states = tree
            .state
            .downcast_ref::<IssSelectorTreeState>()
            .effective_self_states();
        if cursor.is_over(surface_bounds) {
            self_states = self_states.union(NodeStateFlags::HOVER);
        }
        let (effective, before_opt, after_opt, rtl) =
            self.resolve_state_and_pseudos(self_states, desc_states, &desc_attrs);
        let before_inflow = before_opt.filter(|ps| !is_pseudo_absolute(ps));
        let after_inflow = after_opt.filter(|ps| !is_pseudo_absolute(ps));
        let host_box = self.build_host_box(
            &effective,
            before_inflow.as_ref(),
            after_inflow.as_ref(),
            rtl,
        );
        let sref = self.base_style.as_style_ref();
        let _guard = AncestorScopeGuard::enter(
            *sref.selector_markers(),
            self_states,
            desc_states,
            self.forced_state.attrs().to_vec(),
            desc_attrs,
            sref.descendant_entries(),
            sref.direct_child_entries(),
            self.content_is_layout_delegate,
            self.forced_state.theme_scope_raw(),
        );
        let _cq_guard = if effective.is_query_container() {
            let bw = effective.as_style_ref().effective_border_widths();
            let pd = effective.as_style_ref().resolved_padding();
            let insets = bw[1] + bw[3] + pd[1] + pd[3];
            ContainerQueryGuard::enter(
                (surface_bounds.width - insets).max(0.0),
                effective.container_name(),
            )
        } else {
            ContainerQueryGuard::none()
        };
        <IssBox<'a, Message, Theme, Renderer> as Widget<Message, Theme, Renderer>>::mouse_interaction(
            &host_box,
            &tree.children[0],
            host_layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        _tree: &'b mut Tree,
        _layout: Layout<'_>,
        _renderer: &Renderer,
        _translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        None
    }
}

impl<'a, Message, Theme, Renderer> From<IssPseudoBox<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: adv_text::Renderer<Font = Font>
        + adv_image::Renderer<Handle = widget_image::Handle>
        + 'static,
{
    fn from(b: IssPseudoBox<'a, Message, Theme, Renderer>) -> Self {
        Element::new(b)
    }
}
