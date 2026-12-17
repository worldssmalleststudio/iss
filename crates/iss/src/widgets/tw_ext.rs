//! First-class native Iced `.tw(...)` widget ergonomics ([`TwExt`]).
//!
//! Styling native Iced 0.14 widgets directly with `.tw(tw!("..."))`, `.tw(IssStyle::new()...)`,
//! or `.tw(vp.tw(tw!("...")))` applies ISS styles **directly** onto the underlying native widget
//! without redundant wrapper layers whenever possible:
//!
//! ```no_run
//! use iced::widget::{button, checkbox, container, text, text_input};
//! use iss::{tw, TwExt};
//!
//! #[derive(Clone)]
//! enum Msg { Save, Toggle(bool), Edit(String) }
//!
//! fn demo<'a>() -> iced::Element<'a, Msg> {
//!     button(text("Save").tw(tw!("text-sm font-semibold text-white")))
//!         .on_press(Msg::Save)
//!         .tw(tw!("px-4 py-2 bg-sky-500 hover:bg-sky-400 active:bg-sky-600 rounded-lg"))
//! }
//! ```
//!
//! # Why `row_tw` / `col_tw` / `flex_tw` / `grid_tw` still exist
//! Iced keeps `iced::widget::Row` and `iced::widget::Column` children private, so CSS flex-wrap,
//! 2D grid tracks, dividers (`divide-y`), structural child positions (`first:*`, `odd:*`, `nth-*`),
//! `peer` sibling propagation, and direct-child `*:*` utilities cannot inspect children inside an
//! already-built `Row`/`Column`. Use `row_tw`, `col_tw`, `flex_tw`, `grid_tw`, and `list_tw` for
//! multi-child CSS flex/grid/list containers, and `.tw(...)` directly on native Iced widgets.

use iced::advanced::layout::{self, Layout};
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::tree::{self, Tree};
use iced::advanced::widget::Operation;
use iced::advanced::{Clipboard, Shell, Widget};
use iced::alignment;
use iced::font::Font;
use iced::widget::{
    button, checkbox, container, image as iced_widget_image, progress_bar, radio, scrollable,
    slider, svg as iced_svg, text, text_input, toggler, Button, Checkbox, Column, Container,
    ProgressBar, Radio, Row, Scrollable, Slider, Space, Stack, Svg, Text, TextInput, Toggler,
};
use iced::border::Border;
use iced::{
    mouse, Background, Color, ContentFit, Element, Event, Length, Padding, Point, Rectangle, Size,
    Vector,
};

use iss_core::*;

use crate::interactivity::{
    apply_checkbox_style, apply_scrollable_style_with_state, strip_scroll_overflow_for_outer,
};
use crate::layout_m5::IssHidden;
use crate::selector_ctx::IssNodeState;
use crate::typography::{
    resolve_fast_wrapping, resolve_horizontal_align, resolve_iced_font, IssText,
};
use crate::{to_iced_color, to_iced_line_height, IntoIss};
use super::container::{
    apply_native_container_fast, box_tw, box_tw_state, effective_padding, resolve_box_alignment,
    resolve_box_lengths, wrap_in_styled_container_with_state,
};
use super::text_and_controls::{
    apply_input_style_inner, compute_input_padding_inner, measure_field_content_metrics,
    resolve_input_font, InteractiveSnapshot,
};

/// Extension trait adding direct Tailwind CSS v4 `.tw(...)` styling to native Iced 0.14 widgets
/// and [`Element`]s.
///
/// Accepts compile-time `tw!("...")`, typed [`IssStyle`] builders, responsive `vp.tw(...)`, and
/// dynamic `&str` classes via [`IntoIss`].
///
/// Native widgets (`Button`, `Text`, `TextInput`, `Checkbox`, `Container`, `Scrollable`, `Svg`,
/// `Image`) receive ISS styles directly on their native properties and style closures with zero
/// extra wrapper overhead unless outer box features (margin, ring, outline, transforms, effects,
/// or extended selector states) require an [`crate::IssBox`].
///
/// For multi-child CSS flex/grid/list containers (`gap-*`, `flex-wrap`, `grid-cols-*`, `divide-*`,
/// `first:*`/`odd:*`/`nth-*`, `peer-*`, `*:*`), use [`crate::row_tw`], [`crate::col_tw`],
/// [`crate::flex_tw`], [`crate::grid_tw`], and [`crate::list_tw`] (since Iced keeps `Row` and
/// `Column` children private).
pub trait TwExt<'a, Message, Theme, Renderer>: Sized
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    /// Styles this widget directly using Tailwind CSS v4 utilities or a typed [`IssStyle`].
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer>;

    /// Styles this widget with an explicit deterministic [`IssNodeState`] (e.g. `hovered`,
    /// `focused`, `checked`, `invalid`) for controlled interactive states and static parity renders.
    fn tw_state<'s>(
        self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer>;
}

/// Returns `true` if a native control (`Button`, `TextInput`, `Checkbox`) needs an outer
/// `IssBox`/`IssSelectorBox` wrapper beyond what the native widget's own style closure renders.
#[inline]
pub(super) fn control_needs_outer_wrapper(style: &StyleRef<'_>, state: &IssNodeState) -> bool {
    if !state.is_empty()
        || style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || style.has_before_or_after()
        || style.user_select().is_some()
        || !style.touch_action().is_empty()
        || style.will_change().is_some()
        || style.has_scoped_tokens()
        || style.forced_color_adjust().is_some()
        || crate::selector_ctx::is_current_forced_colors()
        || style.resize().is_some_and(|r| r != Resize::None)
        || super::style_has_active_animation(style)
    {
        return true;
    }
    let f = style.features();
    if f.contains(FeatureFlags::HAS_MARGIN)
        || f.contains(FeatureFlags::HAS_ASPECT_OR_SIZED)
        || f.contains(FeatureFlags::HAS_RING)
        || f.contains(FeatureFlags::HAS_BORDER_OUTLINE)
        || f.contains(FeatureFlags::HAS_BG_EFFECTS)
        || f.contains(FeatureFlags::HAS_EFFECTS)
        || f.contains(FeatureFlags::HAS_FILTERS)
        || f.contains(FeatureFlags::HAS_TRANSFORMS)
        || f.contains(FeatureFlags::HAS_ANIMATION)
        || f.contains(FeatureFlags::HAS_POSITION)
        || f.contains(FeatureFlags::HAS_VISIBILITY_OR_HIDDEN)
        || f.contains(FeatureFlags::HAS_ISOLATION)
        || f.contains(FeatureFlags::HAS_FLOAT_OR_CLEAR)
        || f.contains(FeatureFlags::HAS_BREAK_META)
        || f.contains(FeatureFlags::HAS_FLEX_GRID_META)
        || f.contains(FeatureFlags::HAS_PER_SIDE_BORDER)
    {
        return true;
    }
    if f.contains(FeatureFlags::HAS_INTERACTIVITY)
        && (style.cursor().is_some() || style.pointer_events().is_some())
    {
        return true;
    }
    style.has_conditional_control_outer_rule()
}

/// Builds an outer-only `IssStyle` stripping base AND conditional/variant surface properties
/// already rendered by the native widget (`bg`, `border`, `shadow`, `opacity`, `width`/`height`,
/// and optionally `pad`) while **preserving `border_radius`** (plus `outline`, `ring`, `transform`,
/// `cursor`, `margin`, `backdrop-filter`, `markers`, and `::before`/`::after`) so outer rings,
/// outlines, and clips follow the control's rounded corners without painting a ghost surface.
#[cfg(test)]
pub(crate) fn strip_control_surface_for_outer(style: &StyleRef<'_>, keep_pad: bool) -> IssStyle {
    strip_control_surface_for_outer_with_opts(style, keep_pad, false, false, false)
}

fn strip_control_surface_for_outer_with_opts(
    style: &StyleRef<'_>,
    keep_pad: bool,
    keep_border: bool,
    keep_width: bool,
    keep_height: bool,
) -> IssStyle {
    use iss_core::schema::PropId;
    let strip_pad = !keep_pad;
    let strip_border = !keep_border;
    style.without_props_where(|prop| match prop {
        PropId::BackgroundColor
        | PropId::BoxShadow
        | PropId::Opacity
        | PropId::Color
        | PropId::AccentColor
        | PropId::CaretColor => true,
        PropId::Width => !keep_width,
        PropId::Height => !keep_height,
        PropId::BorderTopColor
        | PropId::BorderRightColor
        | PropId::BorderBottomColor
        | PropId::BorderLeftColor
        | PropId::BorderTopWidth
        | PropId::BorderRightWidth
        | PropId::BorderBottomWidth
        | PropId::BorderLeftWidth
        | PropId::BorderStyle => strip_border,
        PropId::PaddingTop
        | PropId::PaddingRight
        | PropId::PaddingBottom
        | PropId::PaddingLeft => strip_pad,
        _ => false,
    })
}

/// Returns `true` if `Text` styling also includes container/box properties requiring an outer box.
#[inline]
fn text_style_needs_box_wrapper(style: &StyleRef<'_>, state: &IssNodeState) -> bool {
    if !state.is_empty()
        || style.has_selector_features()
        || style.has_state_variants()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || style.has_before_or_after()
        || style.user_select().is_some()
        || !style.touch_action().is_empty()
        || style.will_change().is_some()
        || style.has_scoped_tokens()
        || style.forced_color_adjust().is_some()
        || crate::selector_ctx::is_current_forced_colors()
        || style.resize().is_some_and(|r| r != Resize::None)
        || super::style_has_active_animation(style)
    {
        return true;
    }
    style.has_padding()
        || style.has_margin()
        || style.bg().is_some()
        || style.bg_color_keyword().is_some()
        || style.has_border()
        || style.has_border_radius()
        || style.shadow().is_some()
        || style.has_flex_grid_item_meta()
        || (style.features().0 & FeatureFlags::CONTAINER_MASK) != 0
}

#[inline]
fn length_for_native_text(len: IssLength) -> Length {
    match len {
        IssLength::Px(px) => Length::Fixed(px),
        IssLength::Full
        | IssLength::Fraction(_, _)
        | IssLength::Percent(_)
        | IssLength::CalcLinear(_, _)
        | IssLength::Screen
        | IssLength::Svw
        | IssLength::Lvw
        | IssLength::Dvw
        | IssLength::Svh
        | IssLength::Lvh
        | IssLength::Dvh => Length::Fill,
        IssLength::Ch(c) => Length::Fixed(c * 8.0),
        IssLength::Auto | IssLength::MinContent | IssLength::MaxContent | IssLength::FitContent => {
            Length::Shrink
        }
    }
}

/// Wraps a native Iced control (`Button`, `TextInput`, `Checkbox`) in an outer `IssBox`/
/// `IssSelectorBox` with already-owned surface properties stripped, preserving `width`/`height`
/// on non-`box-content` wrappers when requested so parent flex/grid layouts see exact sizing.
#[allow(clippy::too_many_arguments)]
pub(super) fn wrap_control_outer<'a, Message, Theme, Renderer>(
    inner: Element<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
    keep_pad: bool,
    keep_width: bool,
    keep_height: bool,
    keep_border: bool,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    let allow_size = style.box_sizing() != Some(BoxSizing::Content);
    let outer = strip_control_surface_for_outer_with_opts(
        style,
        keep_pad,
        keep_border,
        allow_size && keep_width,
        allow_size && keep_height,
    );
    wrap_in_styled_container_with_state(
        inner,
        &outer.as_style_ref(),
        None,
        None,
        false,
        false,
        state,
        true,
    )
}

/// Zero-tree-overhead wrapper around native `iced::widget::Button` that applies padding once,
/// gives the button's child loose `(0, 0)` min limits (matching `Container` and CSS `<button>`),
#[inline]
fn hash_style_quick(style: &StyleRef<'_>, state: &IssNodeState) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mix = |h: &mut u64, v: u64| {
        *h ^= v;
        *h = h.wrapping_mul(0x1000_0000_01b3);
    };
    let mix_col = |h: &mut u64, c: iss_core::IssColor| {
        mix(
            h,
            u64::from(c.r)
                | (u64::from(c.g) << 8)
                | (u64::from(c.b) << 16)
                | (u64::from(c.a) << 24),
        );
    };
    if let Some(bg) = style.resolved_bg(None) {
        mix_col(&mut h, bg);
    }
    if let Some(tc) = style.resolved_text_color(None) {
        mix_col(&mut h, tc);
    }
    if let Some(bc) = style.resolved_border_color(None) {
        mix_col(&mut h, bc);
    }
    for bw in style.effective_border_widths() {
        mix(&mut h, u64::from(bw.to_bits()));
    }
    for br in style.authored_border_radius().as_authored_raw() {
        mix(&mut h, u64::from(br.to_bits()));
    }
    if let Some(sz) = style.font_size() {
        mix(&mut h, u64::from(sz.to_bits()));
    }
    if let Some(op) = style.opacity() {
        mix(&mut h, u64::from(op.to_bits()));
    }
    mix(&mut h, style.rule_count() as u64);
    mix(&mut h, u64::from(style.has_selector_chains()));
    mix(
        &mut h,
        u64::from(style.has_unresolved_dark())
            | (u64::from(style.has_selector_features()) << 1)
            | (u64::from(style.has_theme_tokens()) << 2)
            | (u64::from(state.flags().0) << 8),
    );
    h
}

/// Tree state for [`IssAlignedButton`] enabling content-addressed GPU subtree cache keys without
/// busting on unrelated `Tree::diff()` cycles (`diff_epoch`).
#[derive(Debug, Clone, Copy, Default)]
struct IssAlignedButtonState {
    style_hash: u64,
    is_hovered: bool,
    is_pressed: bool,
}

#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn iss_aligned_button_cache_hash(tree: &Tree) -> Option<(u64, bool)> {
    if tree.tag != tree::Tag::of::<IssAlignedButtonState>() {
        return None;
    }
    let st = tree.state.downcast_ref::<IssAlignedButtonState>();
    Some((st.style_hash, st.is_pressed))
}

/// and aligns the child inside the padded content box.
struct IssAlignedButton<'a, Message, Theme, Renderer>
where
    Theme: button::Catalog,
    Renderer: iced::advanced::Renderer,
{
    inner: Button<'a, Message, Theme, Renderer>,
    width: Length,
    height: Length,
    padding: Padding,
    rtl_padding: Option<Padding>,
    dynamic_pad: Option<Box<(IssStyle, IssNodeState, bool)>>,
    align_x: Option<alignment::Horizontal>,
    align_y: Option<alignment::Vertical>,
    forced_color_adjust: Option<ForcedColorAdjust>,
    style_hash: u64,
}

impl<'a, Message, Theme, Renderer> IssAlignedButton<'a, Message, Theme, Renderer>
where
    Theme: button::Catalog,
    Renderer: iced::advanced::Renderer,
{
    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn new(
        inner: Button<'a, Message, Theme, Renderer>,
        width: Length,
        height: Length,
        padding: Padding,
        rtl_padding: Option<Padding>,
        dynamic_pad: Option<Box<(IssStyle, IssNodeState, bool)>>,
        align_x: Option<alignment::Horizontal>,
        align_y: Option<alignment::Vertical>,
        forced_color_adjust: Option<ForcedColorAdjust>,
        style_hash: u64,
    ) -> Self {
        Self {
            inner: inner.width(Length::Shrink).height(Length::Shrink).padding(Padding::ZERO),
            width,
            height,
            padding,
            rtl_padding,
            dynamic_pad,
            align_x,
            align_y,
            forced_color_adjust,
            style_hash,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssAlignedButton<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: button::Catalog + 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    #[inline] fn tag(&self) -> tree::Tag { tree::Tag::of::<IssAlignedButtonState>() }
    #[inline]
    fn state(&self) -> tree::State {
        tree::State::new(IssAlignedButtonState {
            style_hash: self.style_hash,
            is_hovered: false,
            is_pressed: false,
        })
    }
    #[inline]
    fn children(&self) -> Vec<Tree> {
        vec![Tree {
            tag: Widget::tag(&self.inner),
            state: Widget::state(&self.inner),
            children: Widget::children(&self.inner),
        }]
    }
    #[inline]
    fn diff(&self, tree: &mut Tree) {
        let st = tree.state.downcast_mut::<IssAlignedButtonState>();
        st.style_hash = self.style_hash;
        if let Some(btn_tree) = tree.children.first_mut() {
            Widget::diff(&self.inner, btn_tree);
        } else {
            tree.children = self.children();
        }
    }
    #[inline] fn size(&self) -> Size<Length> { Size::new(self.width, self.height) }
    #[inline] fn size_hint(&self) -> Size<Length> { Size::new(self.width, self.height) }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let limits = limits.width(self.width).height(self.height);
        let pad = if let Some(dyn_p) = self.dynamic_pad.as_deref() {
            let st = tree.state.downcast_ref::<IssAlignedButtonState>();
            let mut self_f = dyn_p.1.flags();
            if st.is_pressed {
                self_f = self_f
                    .union(NodeStateFlags::HOVER)
                    .union(NodeStateFlags::ACTIVE)
                    .union(NodeStateFlags::ENABLED);
            } else if st.is_hovered {
                self_f = self_f
                    .union(NodeStateFlags::HOVER)
                    .union(NodeStateFlags::ENABLED);
            } else if !self_f.contains(NodeStateFlags::DISABLED) {
                self_f = self_f.union(NodeStateFlags::ENABLED);
            }
            let (ctx, desc_ops, direct_ops) =
                crate::selector_ctx::snapshot_current_selector_env_with_theme(
                    self_f,
                    dyn_p.1.attrs(),
                    NodeStateFlags::NONE,
                    &[],
                    false,
                    dyn_p.1.theme_scope_raw(),
                );
            let eff = crate::selector_ctx::resolve_cascaded_style(
                &dyn_p.0,
                &ctx,
                &desc_ops,
                &direct_ops,
            );
            button_inner_padding(&eff.as_style_ref(), dyn_p.2)
        } else if crate::selector_ctx::is_current_direction_rtl() {
            self.rtl_padding.unwrap_or(self.padding)
        } else {
            self.padding
        };
        let pad_h = pad.left + pad.right;
        let pad_v = pad.top + pad.bottom;

        // Loose `(0, 0)` min limits prevent fixed-size children (`svg_tw`, `text`) from being
        // stretched up to `w-10 h-10`, while `w-full`/`h-full` children still fill `inner_max`.
        let content_limits = layout::Limits::new(Size::ZERO, limits.shrink(Size::new(pad_h, pad_v)).max());
        let btn_node = Widget::layout(&mut self.inner, &mut tree.children[0], renderer, &content_limits);
        let Some(content_node) = btn_node.children().first().cloned() else {
            return layout::Node::new(limits.resolve(self.width, self.height, Size::new(pad_h, pad_v)));
        };

        let csize = content_node.size();
        let total_size = limits.resolve(
            self.width,
            self.height,
            Size::new(csize.width + pad_h, csize.height + pad_v),
        );
        let avail_w = total_size.width - pad_h;
        let avail_h = total_size.height - pad_v;

        let x = if avail_w >= csize.width {
            pad.left
                + match self.align_x {
                    Some(alignment::Horizontal::Center) => ((avail_w - csize.width) * 0.5).round(),
                    Some(alignment::Horizontal::Right) => (avail_w - csize.width).round(),
                    _ => 0.0,
                }
                .max(0.0)
        } else {
            match self.align_x {
                Some(alignment::Horizontal::Center) => ((total_size.width - csize.width) * 0.5).round().max(0.0),
                Some(alignment::Horizontal::Right) => (total_size.width - pad.right - csize.width).round().max(0.0),
                _ => pad.fit(csize, total_size).left,
            }
        };
        let y = if avail_h >= csize.height {
            pad.top
                + match self.align_y {
                    Some(alignment::Vertical::Center) => ((avail_h - csize.height) * 0.5).round(),
                    Some(alignment::Vertical::Bottom) => (avail_h - csize.height).round(),
                    _ => 0.0,
                }
                .max(0.0)
        } else {
            match self.align_y {
                Some(alignment::Vertical::Center) => ((total_size.height - csize.height) * 0.5).round().max(0.0),
                Some(alignment::Vertical::Bottom) => (total_size.height - pad.bottom - csize.height).round().max(0.0),
                _ => pad.fit(csize, total_size).top,
            }
        };

        layout::Node::with_children(total_size, vec![content_node.move_to(Point::new(x, y))])
    }

    #[inline]
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, op: &mut dyn Operation) {
        Widget::operate(&mut self.inner, &mut tree.children[0], layout, renderer, op);
    }

    #[inline]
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
        let st = tree.state.downcast_mut::<IssAlignedButtonState>();
        let prev = (st.is_hovered, st.is_pressed);
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                st.is_hovered = cursor.is_over(layout.bounds());
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if cursor.is_over(layout.bounds()) {
                    st.is_hovered = true;
                    st.is_pressed = true;
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                st.is_pressed = false;
                st.is_hovered = cursor.is_over(layout.bounds());
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                st.is_hovered = false;
                st.is_pressed = false;
            }
            _ => {}
        }
        if self.dynamic_pad.is_some() && prev != (st.is_hovered, st.is_pressed) {
            shell.invalidate_layout();
            shell.request_redraw();
        }
        Widget::update(&mut self.inner, &mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
    }

    #[inline]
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
        let _fca_guard = crate::selector_ctx::ForcedColorAdjustGuard::enter(self.forced_color_adjust);
        Widget::draw(&self.inner, &tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    #[inline]
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        Widget::mouse_interaction(&self.inner, &tree.children[0], layout, cursor, viewport, renderer)
    }

    #[inline]
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        Widget::overlay(&mut self.inner, &mut tree.children[0], layout, renderer, viewport, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<IssAlignedButton<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: button::Catalog + 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    #[inline]
    fn from(btn: IssAlignedButton<'a, Message, Theme, Renderer>) -> Self {
        Element::new(btn)
    }
}

#[inline]
fn button_inner_padding(style: &StyleRef<'_>, exclude_border: bool) -> Padding {
    if exclude_border {
        let [t, r, b, l] = style.resolved_padding();
        Padding {
            top: t,
            right: r,
            bottom: b,
            left: l,
        }
    } else {
        effective_padding(style)
    }
}

#[inline]
fn suppress_native_button_border(mut bs: button::Style, hide_border: bool) -> button::Style {
    if hide_border {
        bs.border.width = 0.0;
        bs.border.color = Color::TRANSPARENT;
    }
    bs
}

#[inline]
fn button_has_dynamic_padding(style: &StyleRef<'_>, state: &IssNodeState) -> bool {
    if !style.has_unresolved_dark()
        && !style.has_theme_tokens()
        && !style.has_selector_features()
        && !style.has_conditional_decls()
        && state.is_empty()
    {
        return false;
    }
    style.has_conditional_padding_or_border_rule()
}

#[inline]
fn eval_button_style_in_scope(
    owned: &IssStyle,
    closure_state: &IssNodeState,
    status: button::Status,
    hide_border: bool,
) -> button::Style {
    let mut self_f = closure_state.flags();
    match status {
        button::Status::Hovered => {
            self_f = self_f
                .union(NodeStateFlags::HOVER)
                .union(NodeStateFlags::ENABLED);
        }
        button::Status::Pressed => {
            self_f = self_f
                .union(NodeStateFlags::HOVER)
                .union(NodeStateFlags::ACTIVE)
                .union(NodeStateFlags::ENABLED);
        }
        button::Status::Disabled => self_f = self_f.union(NodeStateFlags::DISABLED),
        button::Status::Active => {
            if !self_f.contains(NodeStateFlags::DISABLED) {
                self_f = self_f.union(NodeStateFlags::ENABLED);
            }
        }
    }
    let (ctx, desc_ops, direct_ops) =
        crate::selector_ctx::snapshot_current_selector_env_with_theme(
            self_f,
            closure_state.attrs(),
            NodeStateFlags::NONE,
            &[],
            false,
            closure_state.theme_scope_raw(),
        );
    let eff = crate::selector_ctx::resolve_cascaded_style(owned, &ctx, &desc_ops, &direct_ops);
    suppress_native_button_border(
        InteractiveSnapshot::button_style_from_resolved(&eff.as_style_ref(), status),
        hide_border,
    )
}

/// Shared finalizer for `Button::tw` (both static and selector/theme paths).
fn finish_styled_button<'a, Message, Theme, Renderer>(
    mut btn: Button<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
    force_outer: bool,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: button::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as button::Catalog>::Class<'a>: From<button::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    let (width, height, needs_sized) = resolve_box_lengths(style);
    let (align_x, align_y) = resolve_box_alignment(style, true);
    if style.is_clipped() {
        btn = btn.clip(true);
    }
    let has_per_side_border = style.features().contains(FeatureFlags::HAS_PER_SIDE_BORDER);
    let style_hash = hash_style_quick(style, &state);
    let dynamic_pad = if button_has_dynamic_padding(style, &state) {
        Some(Box::new((
            style.clone().into_owned(),
            state.clone(),
            has_per_side_border,
        )))
    } else {
        None
    };
    let rtl_padding = if dynamic_pad.is_none()
        && style.features().contains(FeatureFlags::HAS_LOGICAL_PROPS)
        && !style.rtl_flipped()
    {
        let rtl_ctx = iss_core::EvalCtx {
            direction: iss_core::IssDirection::Rtl,
            ..iss_core::EvalCtx::default()
        };
        let rtl_resolved = iss_core::evaluate(style, &rtl_ctx);
        Some(button_inner_padding(
            &rtl_resolved.as_style_ref(),
            has_per_side_border,
        ))
    } else {
        None
    };
    let aligned: Element<'a, Message, Theme, Renderer> = IssAlignedButton::new(
        btn,
        width,
        height,
        button_inner_padding(style, has_per_side_border),
        rtl_padding,
        dynamic_pad,
        align_x,
        align_y,
        style.forced_color_adjust(),
        style_hash,
    )
    .into();

    if force_outer
        || needs_sized
        || has_per_side_border
        || control_needs_outer_wrapper(style, &state)
    {
        wrap_control_outer(
            aligned,
            style,
            state,
            false,
            true,
            true,
            has_per_side_border,
        )
    } else {
        aligned
    }
}

#[cold]
#[inline(never)]
fn style_native_button_selector<'a, Message, Theme, Renderer>(
    btn: Button<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: button::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as button::Catalog>::Class<'a>: From<button::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    let owned = style.clone().into_owned();
    let closure_state = state.clone();
    let hide_border = style.features().contains(FeatureFlags::HAS_PER_SIDE_BORDER);
    let styled = btn.style(move |_theme: &Theme, status| {
        eval_button_style_in_scope(&owned, &closure_state, status, hide_border)
    });
    finish_styled_button(styled, style, state, true)
}

/// Applies ISS style directly onto a native `iced::widget::Button` preserving `.on_press(...)`.
#[inline]
fn style_native_button<'a, Message, Theme, Renderer>(
    btn: Button<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: button::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as button::Catalog>::Class<'a>: From<button::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    if style.is_statically_hidden() {
        return IssHidden::new().into();
    }
    let has_logical =
        style.features().contains(FeatureFlags::HAS_LOGICAL_PROPS) && !style.rtl_flipped();
    let hide_border = style.features().contains(FeatureFlags::HAS_PER_SIDE_BORDER);
    // Fast light/dark path (95% of `dark:*` buttons): precompute `[light, dark]` snapshots once,
    // honoring both `dark_scope()`/`light_scope()` and `IssViewport::is_dark` (`System` mode),
    // and falling back cleanly to live cascade resolution if an ancestor pushed `*:*`/`**:*` ops.
    if style.has_unresolved_dark()
        && !has_logical
        && !style.has_selector_features()
        && !style.has_theme_tokens()
        && state.is_empty()
        && !crate::selector_ctx::is_current_forced_colors()
    {
        let light_style = style.clone().resolve_dark(false);
        let dark_style = style.clone().resolve_dark(true);
        let light_snap = InteractiveSnapshot::from_style_for_button(&light_style);
        let dark_snap = InteractiveSnapshot::from_style_for_button(&dark_style);
        let styled = if let Some(compiled) = style.as_static() {
            btn.style(move |_theme: &Theme, status| {
                if crate::selector_ctx::has_active_inherited_ops() {
                    let owned = StyleSpec::Static(compiled);
                    return eval_button_style_in_scope(
                        &owned,
                        &IssNodeState::NONE,
                        status,
                        hide_border,
                    );
                }
                let bs = if crate::selector_ctx::current_effective_dark() {
                    dark_snap.button_style(status)
                } else {
                    light_snap.button_style(status)
                };
                suppress_native_button_border(bs, hide_border)
            })
        } else {
            let owned = style.clone().into_owned();
            btn.style(move |_theme: &Theme, status| {
                if crate::selector_ctx::has_active_inherited_ops() {
                    return eval_button_style_in_scope(
                        &owned,
                        &IssNodeState::NONE,
                        status,
                        hide_border,
                    );
                }
                let bs = if crate::selector_ctx::current_effective_dark() {
                    dark_snap.button_style(status)
                } else {
                    light_snap.button_style(status)
                };
                suppress_native_button_border(bs, hide_border)
            })
        };
        return finish_styled_button(styled, style, state, false);
    }
    if style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || !state.is_empty()
    {
        return style_native_button_selector(btn, style, state);
    }
    if has_logical {
        let ltr_snap = InteractiveSnapshot::from_style_for_button(style);
        let rtl_ctx =
            iss_core::SelectorEvalContext::new().with_direction(iss_core::IssDirection::Rtl);
        let rtl_snap = InteractiveSnapshot::from_style_with_ctx_for_button(style, &rtl_ctx);
        let styled = if let Some(compiled) = style.as_static() {
            btn.style(move |_theme: &Theme, status| {
                if crate::selector_ctx::has_active_inherited_ops() {
                    let owned = StyleSpec::Static(compiled);
                    return eval_button_style_in_scope(
                        &owned,
                        &IssNodeState::NONE,
                        status,
                        hide_border,
                    );
                }
                let bs = if crate::selector_ctx::is_current_direction_rtl() {
                    rtl_snap.button_style(status)
                } else {
                    ltr_snap.button_style(status)
                };
                suppress_native_button_border(bs, hide_border)
            })
        } else {
            let owned = style.clone().into_owned();
            btn.style(move |_theme: &Theme, status| {
                if crate::selector_ctx::has_active_inherited_ops() {
                    return eval_button_style_in_scope(
                        &owned,
                        &IssNodeState::NONE,
                        status,
                        hide_border,
                    );
                }
                let bs = if crate::selector_ctx::is_current_direction_rtl() {
                    rtl_snap.button_style(status)
                } else {
                    ltr_snap.button_style(status)
                };
                suppress_native_button_border(bs, hide_border)
            })
        };
        return finish_styled_button(styled, style, state, false);
    }
    let snap = InteractiveSnapshot::from_style_for_button(style);
    let styled = if let Some(compiled) = style.as_static() {
        btn.style(move |_theme: &Theme, status| {
            if crate::selector_ctx::has_active_inherited_ops() {
                let owned = StyleSpec::Static(compiled);
                return eval_button_style_in_scope(
                    &owned,
                    &IssNodeState::NONE,
                    status,
                    hide_border,
                );
            }
            suppress_native_button_border(snap.button_style(status), hide_border)
        })
    } else {
        let owned = style.clone().into_owned();
        btn.style(move |_theme: &Theme, status| {
            if crate::selector_ctx::has_active_inherited_ops() {
                return eval_button_style_in_scope(
                    &owned,
                    &IssNodeState::NONE,
                    status,
                    hide_border,
                );
            }
            suppress_native_button_border(snap.button_style(status), hide_border)
        })
    };
    finish_styled_button(styled, style, state, false)
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for Button<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: button::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as button::Catalog>::Class<'a>: From<button::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_button(self, &style, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_button(self, &style, state)
    }
}

/// Zero-overhead wrapper around `iced::widget::Text` for `Text::tw(...)` that records a
/// content+style hash in `Tree` so `compute_subtree_cache_key` never treats styled native text
/// as opaque (`diff_epoch`-busting).
#[derive(Debug, Clone, Copy, Default)]
struct IssNativeTextState {
    style_hash: u64,
}

#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn iss_native_text_cache_hash<P: iced::advanced::text::Paragraph<Font = Font> + 'static>(
    tree: &Tree,
) -> Option<u64> {
    if tree.tag != tree::Tag::of::<IssNativeTextState>() {
        return None;
    }
    let st = tree.state.downcast_ref::<IssNativeTextState>();
    let child = tree.children.first()?;
    if child.tag != tree::Tag::of::<iced::advanced::text::paragraph::Plain<P>>() {
        return None;
    }
    let plain = child
        .state
        .downcast_ref::<iced::advanced::text::paragraph::Plain<P>>();
    let mut h = st.style_hash ^ 0x7E58_0000_u64;
    for &b in plain.content().as_bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h ^= u64::from(plain.raw().size().0.to_bits());
    h = h.wrapping_mul(0x1000_0000_01b3);
    Some(h)
}

struct IssNativeText<'a, Theme, Renderer>
where
    Theme: text::Catalog,
    Renderer: iced::advanced::text::Renderer,
{
    inner: Option<Text<'a, Theme, Renderer>>,
    style_hash: u64,
    logical_align: Option<TextAlign>,
    applied_rtl: bool,
    auto_fill_when_right: bool,
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssNativeText<'a, Theme, Renderer>
where
    Theme: text::Catalog + 'a,
    Renderer: iced::advanced::text::Renderer + 'a,
{
    #[inline] fn tag(&self) -> tree::Tag { tree::Tag::of::<IssNativeTextState>() }
    #[inline]
    fn state(&self) -> tree::State {
        tree::State::new(IssNativeTextState { style_hash: self.style_hash })
    }
    #[inline]
    fn children(&self) -> Vec<Tree> {
        let inner = self.inner.as_ref().expect("inner Text");
        vec![Tree {
            tag: <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::tag(inner),
            state: <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::state(inner),
            children: Vec::new(),
        }]
    }
    #[inline]
    fn diff(&self, tree: &mut Tree) {
        tree.state.downcast_mut::<IssNativeTextState>().style_hash = self.style_hash;
        if tree.children.is_empty() {
            tree.children = <Self as Widget<Message, Theme, Renderer>>::children(self);
        }
    }
    #[inline] fn size(&self) -> Size<Length> { <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::size(self.inner.as_ref().expect("inner Text")) }
    #[inline] fn size_hint(&self) -> Size<Length> { <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::size_hint(self.inner.as_ref().expect("inner Text")) }
    #[inline]
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        if let Some(la) = self.logical_align {
            let rtl = crate::selector_ctx::is_current_direction_rtl();
            if rtl != self.applied_rtl {
                let h = match (la, rtl) {
                    (TextAlign::Start, false) | (TextAlign::End, true) => text::Alignment::Left,
                    (TextAlign::Start, true) | (TextAlign::End, false) => text::Alignment::Right,
                    _ => text::Alignment::Left,
                };
                if let Some(mut inner) = self.inner.take() {
                    inner = inner.align_x(h);
                    if self.auto_fill_when_right {
                        inner = inner.width(if matches!(h, text::Alignment::Right) {
                            Length::Fill
                        } else {
                            Length::Shrink
                        });
                    }
                    self.inner = Some(inner);
                    self.applied_rtl = rtl;
                }
            }
        }
        <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::layout(
            self.inner.as_mut().expect("inner Text"),
            &mut tree.children[0],
            renderer,
            limits,
        )
    }
    #[inline]
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, op: &mut dyn Operation) {
        <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::operate(
            self.inner.as_mut().expect("inner Text"),
            &mut tree.children[0],
            layout,
            renderer,
            op,
        );
    }
    #[inline]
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
        <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(
            self.inner.as_ref().expect("inner Text"),
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }
}

/// Applies ISS typography (and optional box wrapper if bg/padding/border/margin are set)
/// directly onto a native `iced::widget::Text`.
fn style_native_text<'a, Message, Theme, Renderer>(
    mut t: Text<'a, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: text::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as text::Catalog>::Class<'a>: From<text::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    if style.is_statically_hidden() {
        return IssHidden::new().into();
    }
    let text_style_hash = hash_style_quick(style, &state);
    t = t.shaping(text::Shaping::Advanced);
    if let Some(sz) = style.font_size() {
        t = t.size(sz);
    }
    if let Some(lh) = style.resolved_line_height() {
        let iced_lh = match (lh, style.font_size()) {
            (LineHeight::Relative(r), Some(sz)) => {
                text::LineHeight::Absolute(iced::Pixels((sz * r).round()))
            }
            _ => to_iced_line_height(lh),
        };
        t = t.line_height(iced_lh);
    }
    if let Some(font) = resolve_iced_font(style) {
        t = t.font(font);
    }
    let has_dynamic_text_color = style.has_dynamic_text_color_rule();
    let fca = style.forced_color_adjust();
    let static_col = style.resolved_text_color(None).map(to_iced_color);
    if !has_dynamic_text_color && (static_col.is_some() || fca.is_some()) {
        t = t.style(move |_theme: &Theme| {
            let color = crate::selector_ctx::effective_forced_colors_palette(fca)
                .map(|pal| pal.canvas_text)
                .or(static_col);
            text::Style { color }
        });
    }
    let align_x = style.text_align();
    let needs_box = text_style_needs_box_wrapper(style, &state);
    if !needs_box {
        let width = match style.effective_width() {
            Some(l) => length_for_native_text(l),
            None => {
                if matches!(
                    align_x,
                    Some(TextAlign::Center | TextAlign::Right | TextAlign::End)
                ) {
                    Length::Fill
                } else {
                    Length::Shrink
                }
            }
        };
        t = t.width(width);
        if let Some(hl) = style.effective_height() {
            t = t.height(length_for_native_text(hl));
        }
    }
    if let Some(a) = align_x {
        t = t.align_x(resolve_horizontal_align(Some(a)));
    }
    t = t.wrapping(resolve_fast_wrapping(style));

    if needs_box
        && style.effective_width().is_some()
        && matches!(
            align_x,
            Some(TextAlign::Center | TextAlign::Right | TextAlign::Start | TextAlign::End)
        )
    {
        t = t.width(Length::Fill);
    }
    let logical_align = if !style.rtl_flipped()
        && matches!(align_x, Some(TextAlign::Start | TextAlign::End))
    {
        align_x
    } else {
        None
    };
    let auto_fill_when_right = !needs_box && style.effective_width().is_none();
    let wrapped: Element<'a, Message, Theme, Renderer> = Element::new(IssNativeText {
        inner: Some(t),
        style_hash: text_style_hash,
        logical_align,
        applied_rtl: false,
        auto_fill_when_right,
    });
    if needs_box {
        let (box_ax, box_ay) = resolve_box_alignment(style, true);
        wrap_in_styled_container_with_state(
            wrapped,
            style,
            box_ax,
            box_ay,
            false,
            false,
            state,
            false,
        )
    } else {
        wrapped
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer> for Text<'a, Theme, Renderer>
where
    Message: 'a,
    Theme: text::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as text::Catalog>::Class<'a>: From<text::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_text(self, &style, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_text(self, &style, state)
    }
}

#[derive(Default)]
struct IssTextInputLiveState {
    hovered: bool,
    focused: bool,
}

/// Live RTL, interactive dynamic padding (`hover:p-*`/`focus:p-*`), and `field-sizing-content`
/// wrapper around native `iced::widget::TextInput` for `TextInput::tw(...)`.
struct IssRtlTextInput<'a, Message, Theme, Renderer>
where
    Theme: text_input::Catalog,
    Renderer: iced::advanced::text::Renderer<Font = Font>,
{
    inner: Option<TextInput<'a, Message, Theme, Renderer>>,
    ltr_pad: Padding,
    rtl_pad: Padding,
    dyn_style: Option<Box<(IssStyle, IssNodeState, bool)>>,
    applied_pad: Padding,
    field_sizing_content: bool,
    applied_width: Option<f32>,
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for IssRtlTextInput<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: text_input::Catalog + 'a,
    Renderer: iced::advanced::text::Renderer<Font = Font> + 'a,
{
    #[inline]
    fn tag(&self) -> tree::Tag {
        Widget::tag(self.inner.as_ref().expect("inner TextInput"))
    }
    #[inline]
    fn state(&self) -> tree::State {
        Widget::state(self.inner.as_ref().expect("inner TextInput"))
    }
    #[inline]
    fn children(&self) -> Vec<Tree> {
        vec![Tree {
            tag: tree::Tag::of::<IssTextInputLiveState>(),
            state: tree::State::new(IssTextInputLiveState::default()),
            children: Vec::new(),
        }]
    }
    #[inline]
    fn diff(&self, tree: &mut Tree) {
        Widget::diff(self.inner.as_ref().expect("inner TextInput"), tree);
        if tree.children.len() != 1
            || tree.children[0].tag != tree::Tag::of::<IssTextInputLiveState>()
        {
            tree.children = vec![Tree {
                tag: tree::Tag::of::<IssTextInputLiveState>(),
                state: tree::State::new(IssTextInputLiveState::default()),
                children: Vec::new(),
            }];
        }
    }
    #[inline]
    fn size(&self) -> Size<Length> {
        Widget::size(self.inner.as_ref().expect("inner TextInput"))
    }
    #[inline]
    fn size_hint(&self) -> Size<Length> {
        Widget::size_hint(self.inner.as_ref().expect("inner TextInput"))
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let hovered = tree
            .children
            .first()
            .filter(|c| c.tag == tree::Tag::of::<IssTextInputLiveState>())
            .is_some_and(|c| c.state.downcast_ref::<IssTextInputLiveState>().hovered);
        let focused = tree
            .state
            .downcast_ref::<text_input::State<Renderer::Paragraph>>()
            .is_focused();
        let resolved_eff = self.dyn_style.as_deref().map(|dyn_st| {
            let mut self_f = dyn_st.1.flags();
            if hovered {
                self_f = self_f.union(NodeStateFlags::HOVER);
            }
            if focused {
                self_f = self_f.union(NodeStateFlags::FOCUS);
                if crate::frame_context::FrameContext::with(
                    crate::frame_context::FrameContext::is_keyboard_focus_modality,
                ) {
                    self_f = self_f.union(NodeStateFlags::FOCUS_VISIBLE);
                }
            }
            if !self_f.contains(NodeStateFlags::DISABLED) {
                self_f = self_f.union(NodeStateFlags::ENABLED);
            }
            let (ctx, desc_ops, direct_ops) =
                crate::selector_ctx::snapshot_current_selector_env_with_theme(
                    self_f,
                    dyn_st.1.attrs(),
                    NodeStateFlags::NONE,
                    &[],
                    false,
                    dyn_st.1.theme_scope_raw(),
                );
            let eff = crate::selector_ctx::resolve_cascaded_style(
                &dyn_st.0,
                &ctx,
                &desc_ops,
                &direct_ops,
            );
            (eff, dyn_st.2)
        });
        let next_pad = if let Some((ref eff, hide_border)) = resolved_eff {
            compute_input_padding_inner(&eff.as_style_ref(), hide_border)
        } else if crate::selector_ctx::is_current_direction_rtl() {
            self.rtl_pad
        } else {
            self.ltr_pad
        };
        if next_pad != self.applied_pad
            && let Some(ti) = self.inner.take() {
                self.inner = Some(ti.padding(next_pad));
                self.applied_pad = next_pad;
            }
        let first_node = Widget::layout(
            self.inner.as_mut().expect("inner TextInput"),
            tree,
            renderer,
            limits,
        );
        if self.field_sizing_content
            && let Some((ref eff, _)) = resolved_eff {
                use iced::advanced::widget::operation::TextInput as _;
                let content_str = tree
                    .state
                    .downcast_ref::<text_input::State<Renderer::Paragraph>>()
                    .text()
                    .to_owned();
                let sref = eff.as_style_ref();
                let font = resolve_input_font(&sref, false)
                    .unwrap_or_else(|| iced::advanced::text::Renderer::default_font(renderer));
                let lh = sref
                    .resolved_line_height()
                    .map(to_iced_line_height)
                    .unwrap_or_default();
                let (measured_w, right_borrow) =
                    measure_field_content_metrics::<Renderer::Paragraph>(
                        &content_str,
                        &sref,
                        next_pad,
                        font,
                        lh,
                    );
                let adj_pad = Padding {
                    right: (next_pad.right - right_borrow).max(0.0),
                    ..next_pad
                };
                if self.applied_width.is_none_or(|w| (w - measured_w).abs() > 0.25)
                    || adj_pad != self.applied_pad
                {
                    if let Some(ti) = self.inner.take() {
                        self.inner = Some(ti.width(Length::Fixed(measured_w)).padding(adj_pad));
                        self.applied_width = Some(measured_w);
                        self.applied_pad = adj_pad;
                    }
                    return Widget::layout(
                        self.inner.as_mut().expect("inner TextInput"),
                        tree,
                        renderer,
                        limits,
                    );
                }
            }
        first_node
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        Widget::operate(
            self.inner.as_mut().expect("inner TextInput"),
            tree,
            layout,
            renderer,
            operation,
        );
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
        let scale_changed =
            crate::frame_context::FrameContext::with(|fc| fc.record_input_modality(event));
        if scale_changed {
            shell.request_redraw();
        }
        Widget::update(
            self.inner.as_mut().expect("inner TextInput"),
            tree,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        if self.dyn_style.is_some() {
            let hovered = cursor.is_over(layout.bounds());
            let focused = tree
                .state
                .downcast_ref::<text_input::State<Renderer::Paragraph>>()
                .is_focused();
            let mut changed = false;
            if let Some(child) = tree
                .children
                .first_mut()
                .filter(|c| c.tag == tree::Tag::of::<IssTextInputLiveState>())
            {
                let st = child.state.downcast_mut::<IssTextInputLiveState>();
                if st.hovered != hovered || st.focused != focused {
                    st.hovered = hovered;
                    st.focused = focused;
                    changed = true;
                }
            }
            if changed {
                shell.invalidate_layout();
                shell.request_redraw();
            }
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
        Widget::draw(
            self.inner.as_ref().expect("inner TextInput"),
            tree,
            renderer,
            theme,
            style,
            layout,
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
        Widget::mouse_interaction(
            self.inner.as_ref().expect("inner TextInput"),
            tree,
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        Widget::overlay(
            self.inner.as_mut().expect("inner TextInput"),
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

/// Applies ISS styling directly onto a native `iced::widget::TextInput` preserving `.on_input(...)` etc.
///
/// Note: because `iced::widget::TextInput` keeps its value string private, callers using
/// `field-sizing-content` should use [`crate::input_tw`] (which receives `placeholder` and `value`
/// directly and measures exact content-fitted width on every keystroke).
fn style_native_text_input<'a, Message, Theme, Renderer>(
    input: TextInput<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: text_input::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as text_input::Catalog>::Class<'a>: From<text_input::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    if style.is_statically_hidden() {
        return IssHidden::new().into();
    }
    let has_per_side_border = style.features().contains(FeatureFlags::HAS_PER_SIDE_BORDER);
    let styled = apply_input_style_inner(
        input,
        style,
        &state,
        state.flags().contains(NodeStateFlags::PLACEHOLDER_SHOWN),
        None,
        has_per_side_border,
    );
    let has_unflipped_logical =
        style.features().contains(FeatureFlags::HAS_LOGICAL_PROPS) && !style.rtl_flipped();
    let needs_dyn_pad = button_has_dynamic_padding(style, &state);
    let wants_field_sizing_content =
        style.effective_width().is_none() && style.field_sizing() == Some(FieldSizing::Content);
    let inner_elem: Element<'a, Message, Theme, Renderer> =
        if has_unflipped_logical || needs_dyn_pad || wants_field_sizing_content {
            let ltr_pad = compute_input_padding_inner(style, has_per_side_border);
            let rtl_ctx = iss_core::EvalCtx {
                direction: iss_core::IssDirection::Rtl,
                ..iss_core::EvalCtx::default()
            };
            let rtl_pad = compute_input_padding_inner(
                &iss_core::evaluate(style, &rtl_ctx).as_style_ref(),
                has_per_side_border,
            );
            let initial_rtl = crate::selector_ctx::is_current_direction_rtl();
            let applied_pad = if initial_rtl { rtl_pad } else { ltr_pad };
            let dyn_style = (needs_dyn_pad || wants_field_sizing_content).then(|| {
                Box::new((
                    style.clone().into_owned(),
                    state.clone(),
                    has_per_side_border,
                ))
            });
            Element::new(IssRtlTextInput {
                inner: Some(styled),
                ltr_pad,
                rtl_pad,
                dyn_style,
                applied_pad,
                field_sizing_content: wants_field_sizing_content,
                applied_width: None,
            })
        } else {
            styled.into()
        };

    let (_, _, needs_sized) = resolve_box_lengths(style);
    if needs_sized || has_per_side_border || control_needs_outer_wrapper(style, &state) {
        wrap_control_outer(
            inner_elem,
            style,
            state,
            false,
            true,
            false,
            has_per_side_border,
        )
    } else {
        inner_elem
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for TextInput<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: text_input::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as text_input::Catalog>::Class<'a>: From<text_input::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_text_input(self, &style, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_text_input(self, &style, state)
    }
}

/// Subpixel width & Blink baseline alignment guard around native Iced `Checkbox` / `Radio`.
///
/// 1. Adds a `0.25px` subpixel tolerance during layout so `cosmic-text` advance drift (e.g.
///    Liberation Mono `1229/2048 * 10px = 6.0009765px` vs Blink's 1/64 px `LayoutUnit` `6.0px`)
///    never triggers spurious word wraps when a label fits exact container width.
/// 2. Shifts the label child node (`children[1]`) by the exact Blink/FreeType vertical baseline
///    delta (`blink_label_y_offset`) so checkbox & radio labels match Chromium vertically.
struct ControlLabelGuard<'a, Message, Theme, Renderer> {
    inner: Element<'a, Message, Theme, Renderer>,
    font: Option<Font>,
    font_size: Option<f32>,
    line_height: Option<text::LineHeight>,
}

impl<'a, Message, Theme, Renderer> ControlLabelGuard<'a, Message, Theme, Renderer> {
    fn from_style(inner: Element<'a, Message, Theme, Renderer>, style: &StyleRef<'_>) -> Self {
        let font = resolve_iced_font(style);
        let font_size = style.font_size();
        let line_height = style.resolved_line_height().map(|lh| match (lh, font_size) {
            (iss_core::LineHeight::Relative(r), Some(sz)) => {
                text::LineHeight::Absolute(iced::Pixels((sz * r).round()))
            }
            _ => to_iced_line_height(lh),
        });
        Self {
            inner,
            font,
            font_size,
            line_height,
        }
    }
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for ControlLabelGuard<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::text::Renderer<Font = Font>,
{
    fn size(&self) -> Size<Length> {
        self.inner.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.inner.as_widget().size_hint()
    }

    fn tag(&self) -> tree::Tag {
        self.inner.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.inner.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.inner.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.inner.as_widget().diff(tree);
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let max_w = limits.max().width;
        let mut node = if max_w.is_finite() && max_w > 0.0 {
            let relaxed = layout::Limits::new(
                limits.min(),
                Size::new(max_w + 0.25, limits.max().height),
            );
            let n = self.inner.as_widget_mut().layout(tree, renderer, &relaxed);
            let sz = n.size();
            if sz.width > max_w {
                let children = n.children().to_vec();
                layout::Node::with_children(Size::new(max_w, sz.height), children)
            } else {
                n
            }
        } else {
            self.inner.as_widget_mut().layout(tree, renderer, limits)
        };
        let font = self.font.unwrap_or_else(|| renderer.default_font());
        let font_sz = self.font_size.unwrap_or_else(|| renderer.default_size().0);
        let lh = self.line_height.unwrap_or_default();
        let dy = crate::typography::shaper::blink_label_y_offset(font, font_sz, lh);
        if dy.abs() > 1e-3 && node.children().len() >= 2 {
            let sz = node.size();
            let mut children = node.children().to_vec();
            let b = children[1].bounds();
            children[1] = children[1].clone().move_to(Point::new(b.x, b.y + dy));
            node = layout::Node::with_children(sz, children);
        }
        node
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
        self.inner.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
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
        self.inner
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.inner
            .as_widget_mut()
            .operate(tree, layout, renderer, operation);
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
        self.inner
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
    }
}

/// Applies ISS `accent-*`, border, radius, text color, font, and spacing directly onto a native `Checkbox`.
fn style_native_checkbox<'a, Message, Theme, Renderer>(
    cb: Checkbox<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: checkbox::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as checkbox::Catalog>::Class<'a>: From<checkbox::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    if style.is_statically_hidden() {
        return IssHidden::new().into();
    }
    let styled = apply_checkbox_style(cb, style, &state);
    let guarded: Element<'a, Message, Theme, Renderer> =
        Element::new(ControlLabelGuard::from_style(styled.into(), style));

    if control_needs_outer_wrapper(style, &state) || style.has_padding() {
        wrap_control_outer(guarded, style, state, true, false, false, false)
    } else {
        guarded
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for Checkbox<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: checkbox::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as checkbox::Catalog>::Class<'a>: From<checkbox::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_checkbox(self, &style, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_checkbox(self, &style, state)
    }
}

/// Applies ISS styling directly onto a native `iced::widget::Container` (zero extra wrapper on
/// `FeatureFlags::NONE`, full `IssBox`/`IssSelectorBox` fallback when advanced features are used).
fn style_native_container<'a, Message, Theme, Renderer>(
    c: Container<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    if style.is_statically_hidden() {
        return IssHidden::new().into();
    }
    let container_features = FeatureFlags(style.features().0 & FeatureFlags::CONTAINER_MASK);
    let (align_x, align_y) = resolve_box_alignment(style, false);
    let eff_features = if align_x.is_none() && align_y.is_none() {
        container_features.without(FeatureFlags::HAS_ALIGN_SNAP)
    } else {
        container_features
    };
    let has_interactive_variants = style.has_state_variants();
    let has_unflipped_logical =
        style.features().contains(FeatureFlags::HAS_LOGICAL_PROPS) && !style.rtl_flipped();
    if state.is_empty()
        && !has_unflipped_logical
        && !style.has_selector_features()
        && !style.has_unresolved_dark()
        && !style.has_theme_tokens()
        && !style.has_before_or_after()
        && eff_features.is_none()
        && !has_interactive_variants
        && !super::style_has_transition(style)
        && !super::style_has_active_animation(style)
        && style.display() != Some(Display::Contents)
        && !super::container::style_needs_iss_box_g7(style)
        && !super::container::style_needs_custom_outer_shadow(style)
    {
        return apply_native_container_fast(
            c,
            style,
            align_x,
            align_y,
            false,
            style.has_border_radius(),
        );
    }
    // Reset native container padding before wrapping so `hover:` / outer-wrapper path never
    // stacks any pre-existing container padding on top of ISS `p-*` padding (matching the fast path).
    wrap_in_styled_container_with_state(
        c.padding(Padding::ZERO).into(),
        style,
        align_x,
        align_y,
        false,
        false,
        state,
        false,
    )
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for Container<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_container(self, &style, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_container(self, &style, state)
    }
}

/// Applies scrollbar + container ISS styling directly onto a native `iced::widget::Scrollable`.
fn style_native_scrollable<'a, Message, Theme, Renderer>(
    scroller: Scrollable<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
) -> Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    if style.is_statically_hidden() {
        return IssHidden::new().into();
    }
    let mut scroller = apply_scrollable_style_with_state(scroller, style, &state, false);

    let has_interactive_variants = style.has_state_variants();
    let needs_outer = !state.is_empty()
        || style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || style.has_before_or_after()
        || has_interactive_variants
        || style.has_padding()
        || style.has_margin()
        || style.bg().is_some()
        || style.has_border()
        || style.has_border_radius()
        || style.shadow().is_some()
        || (style.features().0
            & FeatureFlags::CONTAINER_MASK
            & !FeatureFlags::HAS_CLIP_OR_SCROLL.0)
            != 0;
    let (w, h, _) = resolve_box_lengths(style);
    if needs_outer {
        if !matches!(w, Length::Shrink) {
            scroller = scroller.width(Length::Fill);
        }
        if !matches!(h, Length::Shrink) {
            scroller = scroller.height(Length::Fill);
        }
    } else {
        if style.effective_width().is_some() {
            scroller = scroller.width(w);
        }
        if style.effective_height().is_some() {
            scroller = scroller.height(h);
        }
    }

    let scroller_wrapped: Element<'a, Message, Theme, Renderer> =
        crate::snap_scroll::IssSnapScrollable::new(
            scroller.into(),
            crate::snap_scroll::SnapScrollConfig::from_style(style),
        )
        .into();

    if needs_outer {
        let outer = strip_scroll_overflow_for_outer(style, false);
        wrap_in_styled_container_with_state(
            scroller_wrapped,
            &outer.as_style_ref(),
            None,
            None,
            false,
            false,
            state,
            true,
        )
    } else {
        scroller_wrapped
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for Scrollable<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_scrollable(self, &style, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        style_native_scrollable(self, &style, state)
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer> for Svg<'a, Theme>
where
    Message: 'a,
    Theme: iced_svg::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as iced_svg::Catalog>::Class<'a>: From<iced_svg::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::svg::Renderer
        + iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        self.tw_state(classes, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        mut self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        if style.is_statically_hidden() {
            return IssHidden::new().into();
        }
        let (w, h, _) = resolve_box_lengths(&style);
        if style.effective_width().is_some() {
            self = self.width(w);
        }
        if style.effective_height().is_some() {
            self = self.height(h);
        }
        if let Some(fit) = style.object_fit() {
            self = self.content_fit(match fit {
                ObjectFit::Contain => ContentFit::Contain,
                ObjectFit::Cover => ContentFit::Cover,
                ObjectFit::Fill => ContentFit::Fill,
                ObjectFit::None => ContentFit::None,
                ObjectFit::ScaleDown => ContentFit::ScaleDown,
            });
        }
        let (align_x, align_y) = resolve_box_alignment(&style, false);
        let needs_outer = control_needs_outer_wrapper(&style, &state)
            || style.has_padding()
            || style.bg().is_some()
            || style.has_border()
            || style.has_border_radius()
            || style.shadow().is_some()
            || style.has_conditional_decls()
            || align_x.is_some()
            || align_y.is_some();
        if !needs_outer
            && let Some(op) = style.opacity() {
                self = self.opacity(op.clamp(0.0, 1.0));
            }
        if style.has_unresolved_dark()
            || style.has_selector_features()
            || style.has_theme_tokens()
            || style.has_state_variants()
        {
            let owned = style.clone().into_owned();
            let closure_state = state.clone();
            self = self.style(move |_theme: &Theme, status| {
                let mut self_f = closure_state.flags();
                if matches!(status, iced_svg::Status::Hovered) {
                    self_f = self_f.union(NodeStateFlags::HOVER);
                }
                if !self_f.contains(NodeStateFlags::DISABLED) {
                    self_f = self_f.union(NodeStateFlags::ENABLED);
                }
                let (ctx, desc_ops, direct_ops) =
                    crate::selector_ctx::snapshot_current_selector_env_with_theme(
                        self_f,
                        closure_state.attrs(),
                        NodeStateFlags::NONE,
                        &[],
                        false,
                        closure_state.theme_scope_raw(),
                    );
                let eff = crate::selector_ctx::resolve_cascaded_style(
                    &owned,
                    &ctx,
                    &desc_ops,
                    &direct_ops,
                );
                let sref = eff.as_style_ref();
                let tint = match sref.svg_fill() {
                    Some(SvgPaint::Color(c)) => Some(to_iced_color(c)),
                    Some(SvgPaint::Current | SvgPaint::Inherit) => {
                        sref.text_color().map(to_iced_color)
                    }
                    Some(SvgPaint::None) => Some(iced::Color::TRANSPARENT),
                    None => match sref.svg_stroke() {
                        Some(SvgPaint::Color(c)) => Some(to_iced_color(c)),
                        Some(SvgPaint::Current | SvgPaint::Inherit) => {
                            sref.text_color().map(to_iced_color)
                        }
                        _ => sref.text_color().map(to_iced_color),
                    },
                };
                iced_svg::Style { color: tint }
            });
        } else {
            let tint = match style.svg_fill() {
                Some(SvgPaint::Color(c)) => Some(to_iced_color(c)),
                Some(SvgPaint::Current | SvgPaint::Inherit) => style.text_color().map(to_iced_color),
                Some(SvgPaint::None) => Some(iced::Color::TRANSPARENT),
                None => match style.svg_stroke() {
                    Some(SvgPaint::Color(c)) => Some(to_iced_color(c)),
                    Some(SvgPaint::Current | SvgPaint::Inherit) => {
                        style.text_color().map(to_iced_color)
                    }
                    _ => style.text_color().map(to_iced_color),
                },
            };
            if let Some(color) = tint {
                self = self.style(move |_theme: &Theme, _status| iced_svg::Style { color: Some(color) });
            }
        }
        if needs_outer {
            wrap_in_styled_container_with_state(
                self.into(),
                &style,
                align_x,
                align_y,
                false,
                false,
                state,
                false,
            )
        } else {
            self.into()
        }
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for iced_widget_image::Image<iced_widget_image::Handle>
where
    Message: 'a,
    Theme: container::Catalog + scrollable::Catalog + 'a,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        self.tw_state(classes, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        mut self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        if !style.has_conditional_decls() && style.is_hidden() {
            return IssHidden::new().into();
        }
        if let Some(fit) = style.object_fit() {
            self = self.content_fit(match fit {
                ObjectFit::Contain => ContentFit::Contain,
                ObjectFit::Cover => ContentFit::Cover,
                ObjectFit::Fill => ContentFit::Fill,
                ObjectFit::None => ContentFit::None,
                ObjectFit::ScaleDown => ContentFit::ScaleDown,
            });
        }
        let (align_x, align_y) = resolve_box_alignment(&style, false);
        let needs_outer = control_needs_outer_wrapper(&style, &state)
            || style.has_padding()
            || style.bg().is_some()
            || style.has_border()
            || style.has_percent_border_radius()
            || style.shadow().is_some()
            || style.is_clipped()
            || style.is_scrollable()
            || style.has_conditional_decls()
            || align_x.is_some()
            || align_y.is_some();
        let (box_w, box_h, _) = resolve_box_lengths(&style);
        if needs_outer {
            let has_ratio = matches!(style.aspect_ratio(), Some(AspectRatio::Ratio(_, _)));
            if !matches!(box_w, Length::Shrink) || has_ratio {
                self = self.width(Length::Fill);
            }
            if !matches!(box_h, Length::Shrink) || has_ratio {
                self = self.height(Length::Fill);
            }
            if style.has_border_radius()
                && !style.has_percent_border_radius()
                && !style.has_padding()
            {
                self = self.border_radius(crate::to_iced_radius(
                    style.resolve_border_radius(0.0, 0.0),
                ));
            }
            wrap_in_styled_container_with_state(
                self.into(),
                &style,
                align_x,
                align_y,
                false,
                false,
                state,
                false,
            )
        } else {
            if style.effective_width().is_some() {
                self = self.width(box_w);
            }
            if style.effective_height().is_some() {
                self = self.height(box_h);
            }
            if let Some(op) = style.opacity() {
                self = self.opacity(op.clamp(0.0, 1.0));
            }
            if style.has_border_radius() {
                self = self.border_radius(crate::to_iced_radius(
                    style.resolve_border_radius(0.0, 0.0),
                ));
            }
            self.into()
        }
    }
}

macro_rules! impl_tw_ext_wrap {
    ($($ty:ty),* $(,)?) => {
        $(
            impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer> for $ty
            where
                Message: 'a,
                Theme: container::Catalog + scrollable::Catalog + 'a,
                <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
                <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
                Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
            {
                fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
                    box_tw(self, classes)
                }

                fn tw_state<'s>(
                    self,
                    classes: impl IntoIss<'s>,
                    state: IssNodeState,
                ) -> Element<'a, Message, Theme, Renderer> {
                    box_tw_state(self, classes, state)
                }
            }
        )*
    };
}

impl_tw_ext_wrap!(
    Element<'a, Message, Theme, Renderer>,
    Row<'a, Message, Theme, Renderer>,
    Column<'a, Message, Theme, Renderer>,
    Stack<'a, Message, Theme, Renderer>,
    Space,
    crate::IssBox<'a, Message, Theme, Renderer>,
    crate::IssFlex<'a, Message, Theme, Renderer>,
    crate::IssGrid<'a, Message, Theme, Renderer>,
    crate::IssSvg,
    crate::IssImage,
);

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for IssText<'a, Theme, Renderer>
where
    Message: 'a,
    Theme: text::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as text::Catalog>::Class<'a>: From<text::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        box_tw(self, classes)
    }

    fn tw_state<'s>(
        self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        box_tw_state(self, classes, state)
    }
}

#[inline]
pub(super) fn resolve_control_accent(style: &StyleRef<'_>, fallback: Color) -> Color {
    crate::interactivity::resolve_accent_color_from_style(style, fallback)
}

#[inline]
fn control_is_dark_scheme(style: &StyleRef<'_>) -> bool {
    crate::interactivity::effective_dark_color_scheme(style.color_scheme())
}

#[inline]
pub(super) fn is_static_control_style(style: &StyleRef<'_>, state: &IssNodeState) -> bool {
    if style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || !state.is_empty()
        || (style.features().contains(FeatureFlags::HAS_LOGICAL_PROPS) && !style.rtl_flipped())
    {
        return false;
    }
    let vku = super::text_and_controls::style_ref_variant_key_union(style);
    !super::text_and_controls::style_ref_has_selector_chains(style)
        && (vku & (VariantKey::STATE_MASK | VariantKey::BREAKPOINT_MASK)) == 0
}

#[derive(Clone, Copy)]
pub(super) struct SliderStaticSnap {
    accent: Color,
    has_explicit_accent: bool,
    opacity: f32,
    appearance_none: bool,
    explicit_bg: Option<Color>,
    explicit_border_col: Option<Color>,
    track_bg_light: Color,
    track_bg_dark: Color,
    own_color_scheme: Option<ColorScheme>,
    bw: f32,
    rad: iced::border::Radius,
    rail_w: f32,
    forced_color_adjust: Option<ForcedColorAdjust>,
}

impl SliderStaticSnap {
    pub(super) fn from_style(er: &StyleRef<'_>) -> Self {
        let op = er.opacity().unwrap_or(1.0).clamp(0.0, 1.0);
        let scale_a = |mut c: Color| {
            c.a = (c.a * op).clamp(0.0, 1.0);
            c
        };
        let own_color_scheme = er.color_scheme();
        let appearance_none = er.appearance() == Some(Appearance::None);
        let has_explicit_accent = matches!(
            er.accent_color(),
            Some(AccentColor::Color(_) | AccentColor::Current | AccentColor::Auto)
        ) || er.accent_color_custom().is_some();
        let default_accent = to_iced_color(IssColor::hex(0x0ea5e9));
        let accent = scale_a(resolve_control_accent(er, default_accent));
        let explicit_bg = er.resolved_bg(None).map(|c| scale_a(to_iced_color(c)));
        let track_bg_light =
            explicit_bg.unwrap_or_else(|| scale_a(to_iced_color(IssColor::hex(0xefefef))));
        let track_bg_dark =
            explicit_bg.unwrap_or_else(|| scale_a(to_iced_color(IssColor::hex(0x3b3b3b))));
        let explicit_border_col = er
            .resolved_border_color(None)
            .map(|c| scale_a(to_iced_color(c)));
        let bw = if er.has_any_border_width_set() {
            er.uniform_border_width().unwrap_or(0.0)
        } else {
            0.0
        };
        let rail_w = if appearance_none {
            match er.effective_height() {
                Some(IssLength::Px(h)) => h.max(2.0),
                _ => 12.0,
            }
        } else {
            match er.effective_height() {
                Some(IssLength::Px(h)) => (h * 0.5).clamp(4.0, 12.0),
                _ => 8.0,
            }
        };
        let rad = if er.has_border_radius() {
            let authored_r = er.authored_border_radius();
            let resolved_r = if authored_r.has_percent() {
                match (er.effective_width(), er.effective_height()) {
                    (Some(IssLength::Px(w)), Some(IssLength::Px(h))) => authored_r.resolve(w, h),
                    _ => authored_r.resolve_px_only(),
                }
            } else {
                authored_r.resolve_px_only()
            };
            crate::decorators::corners_to_radius(resolved_r)
        } else {
            iced::border::Radius::from(rail_w * 0.5)
        };
        Self {
            accent,
            has_explicit_accent,
            opacity: op,
            appearance_none,
            explicit_bg,
            explicit_border_col,
            track_bg_light,
            track_bg_dark,
            own_color_scheme,
            bw,
            rad,
            rail_w,
            forced_color_adjust: er.forced_color_adjust(),
        }
    }

    #[inline]
    pub(super) fn to_style(self, status: slider::Status) -> slider::Style {
        if self.appearance_none {
            let bg = self.explicit_bg.unwrap_or(Color::TRANSPARENT);
            let bcol = self.explicit_border_col.unwrap_or(Color::TRANSPARENT);
            return slider::Style {
                rail: slider::Rail {
                    backgrounds: (Background::Color(bg), Background::Color(bg)),
                    width: self.rail_w,
                    border: Border {
                        color: bcol,
                        width: self.bw,
                        radius: self.rad,
                    },
                },
                handle: slider::Handle {
                    shape: slider::HandleShape::Rectangle {
                        width: 0,
                        border_radius: iced::border::Radius::from(0.0),
                    },
                    background: Background::Color(Color::TRANSPARENT),
                    border_width: 0.0,
                    border_color: Color::TRANSPARENT,
                },
            };
        }
        let dark = crate::interactivity::effective_dark_color_scheme(self.own_color_scheme);
        let live_accent = if self.has_explicit_accent {
            self.accent
        } else if let Some(inh) = crate::frame_context::current_inherited_accent_color() {
            let mut c = to_iced_color(inh);
            c.a = (c.a * self.opacity).clamp(0.0, 1.0);
            c
        } else {
            self.accent
        };
        let live_border = self.explicit_border_col.unwrap_or(live_accent);
        let (accent, track_bg, border_col, rail_border_col, rail_bw) =
            if let Some(pal) =
                crate::selector_ctx::effective_forced_colors_palette(self.forced_color_adjust)
            {
                (
                    pal.highlight,
                    pal.canvas,
                    pal.canvas_text,
                    pal.canvas_text,
                    1.0,
                )
            } else {
                let use_dark_track = dark
                    || (self.explicit_bg.is_none()
                        && crate::interactivity::wcag_contrast_ink(live_accent).r < 0.5);
                let track_bg = if use_dark_track {
                    self.track_bg_dark
                } else {
                    self.track_bg_light
                };
                let (rail_border_col, rail_bw) = if self.explicit_border_col.is_some() {
                    (live_border, self.bw)
                } else if use_dark_track {
                    let mut c = to_iced_color(IssColor::hex(0x858585));
                    c.a = (c.a * self.opacity).clamp(0.0, 1.0);
                    (c, 1.0)
                } else {
                    let c = Color::from_rgba8(118, 118, 118, 0.5 * self.opacity);
                    (c, 1.0)
                };
                (live_accent, track_bg, live_border, rail_border_col, rail_bw)
            };
        let handle_r = match status {
            slider::Status::Dragged => 9.0,
            slider::Status::Hovered => 8.0,
            slider::Status::Active => 7.0,
        };
        slider::Style {
            rail: slider::Rail {
                backgrounds: (Background::Color(accent), Background::Color(track_bg)),
                width: self.rail_w,
                border: Border {
                    color: rail_border_col,
                    width: rail_bw,
                    radius: self.rad,
                },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius: handle_r },
                background: Background::Color(accent),
                border_width: self.bw,
                border_color: border_col,
            },
        }
    }
}

pub(super) fn eval_slider_style(
    owned: &IssStyle,
    state: &IssNodeState,
    status: slider::Status,
) -> slider::Style {
    let mut self_f = state.flags();
    if !self_f.contains(NodeStateFlags::DISABLED) {
        self_f = self_f.union(NodeStateFlags::ENABLED);
    }
    match status {
        slider::Status::Active => {}
        slider::Status::Hovered => self_f = self_f.union(NodeStateFlags::HOVER),
        slider::Status::Dragged => {
            self_f = self_f
                .union(NodeStateFlags::HOVER)
                .union(NodeStateFlags::ACTIVE);
        }
    }
    let (ctx, desc_ops, direct_ops) =
        crate::selector_ctx::snapshot_current_selector_env_with_theme(
            self_f,
            state.attrs(),
            NodeStateFlags::NONE,
            &[],
            false,
            state.theme_scope_raw(),
        );
    let eff = crate::selector_ctx::resolve_cascaded_style(owned, &ctx, &desc_ops, &direct_ops);
    SliderStaticSnap::from_style(&eff.as_style_ref()).to_style(status)
}

#[derive(Clone, Copy)]
struct ProgressBarStaticSnap {
    bar_col: Color,
    has_explicit_accent: bool,
    opacity: f32,
    bg_light: Color,
    bg_dark: Color,
    own_color_scheme: Option<ColorScheme>,
    bcol: Color,
    bw: f32,
    rad: iced::border::Radius,
    forced_color_adjust: Option<ForcedColorAdjust>,
}

impl ProgressBarStaticSnap {
    fn from_style(er: &StyleRef<'_>) -> Self {
        let op = er.opacity().unwrap_or(1.0).clamp(0.0, 1.0);
        let scale_a = |mut c: Color| {
            c.a = (c.a * op).clamp(0.0, 1.0);
            c
        };
        let own_color_scheme = er.color_scheme();
        let has_explicit_accent = matches!(
            er.accent_color(),
            Some(AccentColor::Color(_) | AccentColor::Current | AccentColor::Auto)
        ) || er.accent_color_custom().is_some();
        let default_accent = to_iced_color(IssColor::hex(0x0ea5e9));
        let bar_col = scale_a(resolve_control_accent(
            er,
            er.text_color()
                .map(to_iced_color)
                .unwrap_or(default_accent),
        ));
        let explicit_bg = er.resolved_bg(None).map(|c| scale_a(to_iced_color(c)));
        let bg_light =
            explicit_bg.unwrap_or_else(|| scale_a(to_iced_color(IssColor::hex(0xe4e4e7))));
        let bg_dark =
            explicit_bg.unwrap_or_else(|| scale_a(to_iced_color(IssColor::hex(0x27272a))));
        let bcol = er
            .resolved_border_color(None)
            .map(|c| scale_a(to_iced_color(c)))
            .unwrap_or(Color::TRANSPARENT);
        let bw = er.uniform_border_width().unwrap_or(0.0);
        let rad = if er.has_border_radius() {
            let authored_r = er.authored_border_radius();
            let resolved_r = if authored_r.has_percent() {
                match (er.effective_width(), er.effective_height()) {
                    (Some(IssLength::Px(w)), Some(IssLength::Px(h))) => authored_r.resolve(w, h),
                    _ => authored_r.resolve_px_only(),
                }
            } else {
                authored_r.resolve_px_only()
            };
            crate::decorators::corners_to_radius(resolved_r)
        } else {
            iced::border::Radius::from(4.0)
        };
        Self {
            bar_col,
            has_explicit_accent,
            opacity: op,
            bg_light,
            bg_dark,
            own_color_scheme,
            bcol,
            bw,
            rad,
            forced_color_adjust: er.forced_color_adjust(),
        }
    }

    #[inline]
    fn to_style(self) -> progress_bar::Style {
        let dark = crate::interactivity::effective_dark_color_scheme(self.own_color_scheme);
        let live_bar_col = if self.has_explicit_accent {
            self.bar_col
        } else if let Some(inh) = crate::frame_context::current_inherited_accent_color() {
            let mut c = to_iced_color(inh);
            c.a = (c.a * self.opacity).clamp(0.0, 1.0);
            c
        } else {
            self.bar_col
        };
        let (bg_col, bar_col, bcol, bw) = if let Some(pal) =
            crate::selector_ctx::effective_forced_colors_palette(self.forced_color_adjust)
        {
            (pal.canvas, pal.highlight, pal.canvas_text, self.bw.max(1.0))
        } else {
            let bg_col = if dark { self.bg_dark } else { self.bg_light };
            (bg_col, live_bar_col, self.bcol, self.bw)
        };
        progress_bar::Style {
            background: Background::Color(bg_col),
            bar: Background::Color(bar_col),
            border: Border {
                color: bcol,
                width: bw,
                radius: self.rad,
            },
        }
    }
}

fn eval_progress_bar_style(owned: &IssStyle, state: &IssNodeState) -> progress_bar::Style {
    let mut self_f = state.flags();
    if !self_f.contains(NodeStateFlags::DISABLED) {
        self_f = self_f.union(NodeStateFlags::ENABLED);
    }
    let (ctx, desc_ops, direct_ops) =
        crate::selector_ctx::snapshot_current_selector_env_with_theme(
            self_f,
            state.attrs(),
            NodeStateFlags::NONE,
            &[],
            false,
            state.theme_scope_raw(),
        );
    let eff = crate::selector_ctx::resolve_cascaded_style(owned, &ctx, &desc_ops, &direct_ops);
    ProgressBarStaticSnap::from_style(&eff.as_style_ref()).to_style()
}

#[derive(Clone, Copy)]
struct TogglerStateColors {
    accent: Color,
    off_bg_light: Color,
    off_bg_dark: Color,
    bcol: Color,
    fg: Color,
    tc: Option<Color>,
}

#[derive(Clone, Copy)]
struct TogglerStaticSnap {
    active: TogglerStateColors,
    disabled: TogglerStateColors,
    has_explicit_accent: bool,
    opacity_active: f32,
    opacity_disabled: f32,
    own_color_scheme: Option<ColorScheme>,
    bw: f32,
    border_radius: Option<iced::border::Radius>,
    forced_color_adjust: Option<ForcedColorAdjust>,
}

impl TogglerStaticSnap {
    fn build_colors(er: &StyleRef<'_>, disabled: bool) -> TogglerStateColors {
        let op = er
            .opacity()
            .unwrap_or(if disabled { 0.5 } else { 1.0 })
            .clamp(0.0, 1.0);
        let scale_a = |mut c: Color| {
            c.a = (c.a * op).clamp(0.0, 1.0);
            c
        };
        let disabled_extra = if er.opacity().is_none() && disabled {
            0.5
        } else {
            1.0
        };
        let scale_resolved = |mut c: Color| {
            c.a = (c.a * disabled_extra).clamp(0.0, 1.0);
            c
        };
        let default_accent = to_iced_color(IssColor::hex(0x0ea5e9));
        let accent = scale_a(resolve_control_accent(er, default_accent));
        let explicit_bg = er
            .resolved_bg(None)
            .map(|c| scale_resolved(to_iced_color(c)));
        let off_bg_light =
            explicit_bg.unwrap_or_else(|| scale_a(to_iced_color(IssColor::hex(0xd4d4d8))));
        let off_bg_dark =
            explicit_bg.unwrap_or_else(|| scale_a(to_iced_color(IssColor::hex(0x3f3f46))));
        let bcol = er
            .resolved_border_color(None)
            .map(|c| scale_resolved(to_iced_color(c)))
            .unwrap_or(Color::TRANSPARENT);
        let tc = er
            .resolved_text_color(None)
            .map(|c| scale_resolved(to_iced_color(c)));
        TogglerStateColors {
            accent,
            off_bg_light,
            off_bg_dark,
            bcol,
            fg: scale_a(Color::WHITE),
            tc,
        }
    }

    fn from_style(er: &StyleRef<'_>) -> Self {
        let own_color_scheme = er.color_scheme();
        let has_explicit_accent = matches!(
            er.accent_color(),
            Some(AccentColor::Color(_) | AccentColor::Current | AccentColor::Auto)
        ) || er.accent_color_custom().is_some();
        let opacity_active = er.opacity().unwrap_or(1.0).clamp(0.0, 1.0);
        let opacity_disabled = er.opacity().unwrap_or(0.5).clamp(0.0, 1.0);
        let bw = er.uniform_border_width().unwrap_or(0.0);
        let border_radius = er.has_border_radius().then(|| {
            let authored_r = er.authored_border_radius();
            let resolved_r = if authored_r.has_percent() {
                match (er.effective_width(), er.effective_height()) {
                    (Some(IssLength::Px(w)), Some(IssLength::Px(h))) => authored_r.resolve(w, h),
                    _ => authored_r.resolve_px_only(),
                }
            } else {
                authored_r.resolve_px_only()
            };
            crate::decorators::corners_to_radius(resolved_r)
        });
        Self {
            active: Self::build_colors(er, false),
            disabled: Self::build_colors(er, true),
            has_explicit_accent,
            opacity_active,
            opacity_disabled,
            own_color_scheme,
            bw,
            border_radius,
            forced_color_adjust: er.forced_color_adjust(),
        }
    }

    #[inline]
    fn to_style(self, status: toggler::Status) -> toggler::Style {
        let (toggled, disabled) = match status {
            toggler::Status::Active { is_toggled } | toggler::Status::Hovered { is_toggled } => {
                (is_toggled, false)
            }
            toggler::Status::Disabled { is_toggled } => (is_toggled, true),
        };
        let dark = crate::interactivity::effective_dark_color_scheme(self.own_color_scheme);
        let cols = if disabled {
            self.disabled
        } else {
            self.active
        };
        let live_accent = if self.has_explicit_accent {
            cols.accent
        } else if let Some(inh) = crate::frame_context::current_inherited_accent_color() {
            let mut c = to_iced_color(inh);
            let op = if disabled {
                self.opacity_disabled
            } else {
                self.opacity_active
            };
            c.a = (c.a * op).clamp(0.0, 1.0);
            c
        } else {
            cols.accent
        };
        let (bg, bw, bcol, fg, tc) = if let Some(pal) =
            crate::selector_ctx::effective_forced_colors_palette(self.forced_color_adjust)
        {
            (
                if toggled { pal.highlight } else { pal.canvas },
                self.bw.max(1.0),
                pal.canvas_text,
                if toggled { pal.canvas } else { pal.canvas_text },
                Some(pal.canvas_text),
            )
        } else {
            let bg = if toggled {
                live_accent
            } else if dark {
                cols.off_bg_dark
            } else {
                cols.off_bg_light
            };
            (bg, self.bw, cols.bcol, cols.fg, cols.tc)
        };
        toggler::Style {
            background: Background::Color(bg),
            background_border_width: bw,
            background_border_color: bcol,
            foreground: Background::Color(fg),
            foreground_border_width: 0.0,
            foreground_border_color: Color::TRANSPARENT,
            text_color: tc,
            border_radius: self.border_radius,
            padding_ratio: 0.1,
        }
    }
}

fn eval_toggler_style(
    owned: &IssStyle,
    state: &IssNodeState,
    status: toggler::Status,
) -> toggler::Style {
    let (toggled, hovered, disabled) = match status {
        toggler::Status::Active { is_toggled } => (is_toggled, false, false),
        toggler::Status::Hovered { is_toggled } => (is_toggled, true, false),
        toggler::Status::Disabled { is_toggled } => (is_toggled, false, true),
    };
    let mut self_f = state.flags();
    if toggled {
        self_f = self_f.union(NodeStateFlags::CHECKED);
    }
    if hovered {
        self_f = self_f.union(NodeStateFlags::HOVER);
    }
    if disabled {
        self_f = self_f.union(NodeStateFlags::DISABLED);
    } else if !self_f.contains(NodeStateFlags::DISABLED) {
        self_f = self_f.union(NodeStateFlags::ENABLED);
    }
    let (ctx, desc_ops, direct_ops) =
        crate::selector_ctx::snapshot_current_selector_env_with_theme(
            self_f,
            state.attrs(),
            NodeStateFlags::NONE,
            &[],
            false,
            state.theme_scope_raw(),
        );
    let eff = crate::selector_ctx::resolve_cascaded_style(owned, &ctx, &desc_ops, &direct_ops);
    TogglerStaticSnap::from_style(&eff.as_style_ref()).to_style(status)
}

impl<'a, T, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for Slider<'a, T, Message, Theme>
where
    T: Copy + From<u8> + PartialOrd + 'a,
    Self: Into<Element<'a, Message, Theme, Renderer>>,
    Message: Clone + 'a,
    Theme: slider::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as slider::Catalog>::Class<'a>: From<slider::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        self.tw_state(classes, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        mut self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        if style.is_statically_hidden() {
            return IssHidden::new().into();
        }
        let (w, _, _) = resolve_box_lengths(&style);
        if style.effective_width().is_some() {
            self = self.width(w);
        }
        if let Some(IssLength::Px(h)) = style.effective_height() {
            self = self.height(h.max(4.0));
        }

        if is_static_control_style(&style, &state) {
            let snap = SliderStaticSnap::from_style(&style);
            if let Some(compiled) = style.as_static() {
                self = self.style(move |_theme: &Theme, status| {
                    if crate::selector_ctx::has_active_inherited_ops() {
                        let owned = StyleSpec::Static(compiled);
                        return eval_slider_style(&owned, &IssNodeState::NONE, status);
                    }
                    snap.to_style(status)
                });
            } else {
                let owned = style.clone().into_owned();
                self = self.style(move |_theme: &Theme, status| {
                    if crate::selector_ctx::has_active_inherited_ops() {
                        return eval_slider_style(&owned, &IssNodeState::NONE, status);
                    }
                    snap.to_style(status)
                });
            }
        } else {
            let owned = style.clone().into_owned();
            let closure_state = state.clone();
            self = self.style(move |_theme: &Theme, status| {
                eval_slider_style(&owned, &closure_state, status)
            });
        }

        if control_needs_outer_wrapper(&style, &state) || style.has_padding() {
            wrap_control_outer(self.into(), &style, state, true, false, false, false)
        } else {
            self.into()
        }
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer> for ProgressBar<'a, Theme>
where
    Message: 'a,
    Theme: progress_bar::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as progress_bar::Catalog>::Class<'a>: From<progress_bar::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        self.tw_state(classes, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        mut self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        if style.is_statically_hidden() {
            return IssHidden::new().into();
        }
        let (w, h, _) = resolve_box_lengths(&style);
        if style.effective_width().is_some() {
            self = self.length(w);
        }
        if style.effective_height().is_some() {
            self = self.girth(h);
        }

        if is_static_control_style(&style, &state) {
            let snap = ProgressBarStaticSnap::from_style(&style);
            if let Some(compiled) = style.as_static() {
                self = self.style(move |_theme: &Theme| {
                    if crate::selector_ctx::has_active_inherited_ops() {
                        let owned = StyleSpec::Static(compiled);
                        return eval_progress_bar_style(&owned, &IssNodeState::NONE);
                    }
                    snap.to_style()
                });
            } else {
                let owned = style.clone().into_owned();
                self = self.style(move |_theme: &Theme| {
                    if crate::selector_ctx::has_active_inherited_ops() {
                        return eval_progress_bar_style(&owned, &IssNodeState::NONE);
                    }
                    snap.to_style()
                });
            }
        } else {
            let owned = style.clone().into_owned();
            let closure_state = state.clone();
            self = self.style(move |_theme: &Theme| {
                eval_progress_bar_style(&owned, &closure_state)
            });
        }

        if control_needs_outer_wrapper(&style, &state) || style.has_padding() {
            wrap_control_outer(self.into(), &style, state, true, false, false, false)
        } else {
            self.into()
        }
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for Toggler<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: toggler::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as toggler::Catalog>::Class<'a>: From<toggler::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        self.tw_state(classes, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        mut self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        if style.is_statically_hidden() {
            return IssHidden::new().into();
        }
        if let Some(IssLength::Px(h)) = style.effective_height() {
            self = self.size(h.max(12.0));
        }
        if let Some(sz) = style.font_size() {
            self = self.text_size(sz);
        }
        if let Some(font) = resolve_iced_font(&style) {
            self = self.font(font);
        }
        if let Some(gap) = style.gap_x() {
            self = self.spacing(gap);
        }

        if is_static_control_style(&style, &state) {
            let snap = TogglerStaticSnap::from_style(&style);
            if let Some(compiled) = style.as_static() {
                self = self.style(move |_theme: &Theme, status| {
                    if crate::selector_ctx::has_active_inherited_ops() {
                        let owned = StyleSpec::Static(compiled);
                        return eval_toggler_style(&owned, &IssNodeState::NONE, status);
                    }
                    snap.to_style(status)
                });
            } else {
                let owned = style.clone().into_owned();
                self = self.style(move |_theme: &Theme, status| {
                    if crate::selector_ctx::has_active_inherited_ops() {
                        return eval_toggler_style(&owned, &IssNodeState::NONE, status);
                    }
                    snap.to_style(status)
                });
            }
        } else {
            let owned = style.clone().into_owned();
            let closure_state = state.clone();
            self = self.style(move |_theme: &Theme, status| {
                eval_toggler_style(&owned, &closure_state, status)
            });
        }

        if control_needs_outer_wrapper(&style, &state) || style.has_padding() {
            wrap_control_outer(self.into(), &style, state, true, false, false, false)
        } else {
            self.into()
        }
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for Radio<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: radio::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as radio::Catalog>::Class<'a>: From<radio::StyleFn<'a, Theme>>,
    <Theme as container::Catalog>::Class<'a>: From<container::StyleFn<'a, Theme>>,
    <Theme as scrollable::Catalog>::Class<'a>: From<scrollable::StyleFn<'a, Theme>>,
    Renderer: iced::advanced::text::Renderer<Font = Font>
        + iced::advanced::image::Renderer<Handle = iced_widget_image::Handle>
        + 'static,
{
    fn tw<'s>(self, classes: impl IntoIss<'s>) -> Element<'a, Message, Theme, Renderer> {
        self.tw_state(classes, IssNodeState::NONE)
    }

    fn tw_state<'s>(
        mut self,
        classes: impl IntoIss<'s>,
        state: IssNodeState,
    ) -> Element<'a, Message, Theme, Renderer> {
        let style = classes.into_iss();
        if style.is_statically_hidden() {
            return IssHidden::new().into();
        }
        let radio_size = match style.effective_width() {
            Some(IssLength::Px(sz)) => sz.max(10.0),
            _ => 16.0,
        };
        self = self.size(radio_size).text_shaping(text::Shaping::Advanced);
        if let Some(sz) = style.font_size() {
            self = self.text_size(sz);
        }
        if let Some(lh) = style.resolved_line_height() {
            let iced_lh = match (lh, style.font_size()) {
                (iss_core::LineHeight::Relative(r), Some(sz)) => {
                    text::LineHeight::Absolute(iced::Pixels((sz * r).round()))
                }
                _ => to_iced_line_height(lh),
            };
            self = self.text_line_height(iced_lh);
        }
        if let Some(font) = resolve_iced_font(&style) {
            self = self.font(font);
        }
        if let Some(gap) = style.gap_x() {
            self = self.spacing(gap);
        }

        let is_appearance_none = style.appearance() == Some(Appearance::None);
        let radio_status_cell = is_appearance_none.then(|| {
            std::rc::Rc::new(std::cell::Cell::new((false, false)))
        });
        let status_writer = radio_status_cell.clone();
        let owned = style.clone().into_owned();
        let closure_state = state.clone();
        self = self.style(move |_theme: &Theme, status| {
            let (selected, hovered) = match status {
                radio::Status::Active { is_selected } => (is_selected, false),
                radio::Status::Hovered { is_selected } => (is_selected, true),
            };
            if let Some(ref cell) = status_writer {
                cell.set((selected, hovered));
            }
            let mut self_f = closure_state.flags();
            if selected {
                self_f = self_f.union(NodeStateFlags::CHECKED);
            }
            if hovered {
                self_f = self_f.union(NodeStateFlags::HOVER);
            }
            if !self_f.contains(NodeStateFlags::DISABLED) {
                self_f = self_f.union(NodeStateFlags::ENABLED);
            }
            let (ctx, desc_ops, direct_ops) =
                crate::selector_ctx::snapshot_current_selector_env_with_theme(
                    self_f,
                    closure_state.attrs(),
                    NodeStateFlags::NONE,
                    &[],
                    false,
                    closure_state.theme_scope_raw(),
                );
            let eff =
                crate::selector_ctx::resolve_cascaded_style(&owned, &ctx, &desc_ops, &direct_ops);
            let er = eff.as_style_ref();
            let tc = er.resolved_text_color(None).map(to_iced_color);
            if er.appearance() == Some(Appearance::None) {
                return radio::Style {
                    background: Background::Color(Color::TRANSPARENT),
                    dot_color: Color::TRANSPARENT,
                    border_width: 0.0,
                    border_color: Color::TRANSPARENT,
                    text_color: tc,
                };
            }
            let bw = if er.has_any_border_width_set() {
                er.uniform_border_width().unwrap_or(1.0)
            } else {
                1.0
            };
            if let Some(pal) =
                crate::selector_ctx::effective_forced_colors_palette(er.forced_color_adjust())
            {
                return radio::Style {
                    background: Background::Color(pal.canvas),
                    dot_color: pal.highlight,
                    border_width: bw.max(1.0),
                    border_color: if selected {
                        pal.highlight
                    } else {
                        pal.canvas_text
                    },
                    text_color: Some(pal.canvas_text),
                };
            }
            let op = er.opacity().unwrap_or(1.0).clamp(0.0, 1.0);
            let scale_a = |mut c: Color| {
                c.a = (c.a * op).clamp(0.0, 1.0);
                c
            };
            let dark = control_is_dark_scheme(&er);
            let default_accent = to_iced_color(IssColor::hex(0x0ea5e9));
            let accent = scale_a(resolve_control_accent(&er, default_accent));
            let bg = er.resolved_bg(None).map(to_iced_color).unwrap_or_else(|| {
                scale_a(if dark {
                    to_iced_color(IssColor::hex(0x18181b))
                } else {
                    Color::WHITE
                })
            });
            let bcol = er
                .resolved_border_color(None)
                .map(to_iced_color)
                .unwrap_or_else(|| {
                    if selected {
                        accent
                    } else if let Some(tc) = er.text_color() {
                        scale_a(to_iced_color(tc))
                    } else if dark {
                        scale_a(to_iced_color(IssColor::hex(0x52525b)))
                    } else {
                        scale_a(to_iced_color(DEFAULT_BORDER_COLOR))
                    }
                });
            radio::Style {
                background: Background::Color(bg),
                dot_color: accent,
                border_width: bw,
                border_color: bcol,
                text_color: tc,
            }
        });

        let guarded_radio: Element<'a, Message, Theme, Renderer> =
            Element::new(ControlLabelGuard::from_style(self.into(), &style));
        let elem: Element<'a, Message, Theme, Renderer> = if let Some(status_cell) =
            radio_status_cell
        {
            Element::new(AppearanceNoneRadio {
                inner: guarded_radio,
                style: style.clone().into_owned(),
                state: state.clone(),
                indicator_size: radio_size,
                status_cell,
            })
        } else {
            guarded_radio
        };

        if control_needs_outer_wrapper(&style, &state) || style.has_padding() {
            wrap_control_outer(elem, &style, state, true, false, false, false)
        } else {
            elem
        }
    }
}

/// Custom indicator painter for `Radio::tw` with `appearance-none` / `[appearance:none]`.
///
/// The inner native Iced `Radio` paints only its label (with transparent circle/dot) while
/// preserving 100% of native layout, click hit-testing, and `on_click` message handling.
/// This wrapper paints the authored `bg-*`, `border-*`, and `rounded-*` box cleanly over the
/// indicator slot with zero leaked UA circle or center dot.
struct AppearanceNoneRadio<'a, Message, Theme, Renderer> {
    inner: Element<'a, Message, Theme, Renderer>,
    style: IssStyle,
    state: IssNodeState,
    indicator_size: f32,
    status_cell: std::rc::Rc<std::cell::Cell<(bool, bool)>>,
}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for AppearanceNoneRadio<'a, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn size(&self) -> Size<Length> {
        self.inner.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.inner.as_widget().size_hint()
    }

    fn tag(&self) -> tree::Tag {
        self.inner.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.inner.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.inner.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.inner.as_widget().diff(tree);
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.inner.as_widget_mut().layout(tree, renderer, limits)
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
        self.inner.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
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
        self.inner
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.inner
            .as_widget_mut()
            .operate(tree, layout, renderer, operation);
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
        // Draw inner Radio first: paints only the label (circle/dot are transparent) and updates
        // `status_cell` with live `(is_selected, is_hovered)`.
        self.inner
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);

        let (selected, hovered) = self.status_cell.get();
        let mut self_f = self.state.flags();
        if selected {
            self_f = self_f.union(NodeStateFlags::CHECKED);
        }
        if hovered {
            self_f = self_f.union(NodeStateFlags::HOVER);
        }
        if !self_f.contains(NodeStateFlags::DISABLED) {
            self_f = self_f.union(NodeStateFlags::ENABLED);
        }
        let (ctx, desc_ops, direct_ops) =
            crate::selector_ctx::snapshot_current_selector_env_with_theme(
                self_f,
                self.state.attrs(),
                NodeStateFlags::NONE,
                &[],
                false,
                self.state.theme_scope_raw(),
            );
        let eff = crate::selector_ctx::resolve_cascaded_style(
            &self.style,
            &ctx,
            &desc_ops,
            &direct_ops,
        );
        let er = eff.as_style_ref();
        let op = er.opacity().unwrap_or(1.0).clamp(0.0, 1.0);
        let scale_a = |mut c: Color| {
            c.a = (c.a * op).clamp(0.0, 1.0);
            c
        };
        let bg = er
            .resolved_bg(None)
            .map(|c| scale_a(to_iced_color(c)))
            .unwrap_or(Color::TRANSPARENT);
        let bw = if er.has_any_border_width_set() {
            er.uniform_border_width().unwrap_or(1.0)
        } else {
            0.0
        };
        let bcol = er
            .resolved_border_color(None)
            .map(|c| scale_a(to_iced_color(c)))
            .unwrap_or_else(|| {
                if bw > 0.0 {
                    scale_a(to_iced_color(DEFAULT_BORDER_COLOR))
                } else {
                    Color::TRANSPARENT
                }
            });
        let sz = self.indicator_size;
        let rad = if er.has_border_radius() {
            crate::decorators::corners_to_radius(er.resolve_border_radius(sz, sz))
        } else {
            iced::border::Radius::from(0.0)
        };
        let bounds = layout.bounds();
        let x = if crate::selector_ctx::is_current_direction_rtl() {
            bounds.x + (bounds.width - sz).max(0.0)
        } else {
            bounds.x
        };
        let y = bounds.y + ((bounds.height - sz) * 0.5).max(0.0);
        let quad_bounds = Rectangle {
            x,
            y,
            width: sz,
            height: sz,
        };
        if bg.a > 0.0 || (bw > 0.0 && bcol.a > 0.0) {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: quad_bounds,
                    border: Border {
                        color: bcol,
                        width: bw,
                        radius: rad,
                    },
                    shadow: iced::Shadow::default(),
                    snap: true,
                },
                Background::Color(bg),
            );
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.inner
            .as_widget_mut()
            .overlay(tree, layout, renderer, viewport, translation)
    }
}
