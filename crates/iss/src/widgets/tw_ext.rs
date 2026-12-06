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
    apply_checkbox_style, apply_scrollable_style, strip_scroll_overflow_for_outer,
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
use super::text_and_controls::{apply_input_style, InteractiveSnapshot};

/// Extension trait adding direct Tailwind CSS v4 `.tw(...)` styling to native Iced 0.14 widgets
/// and [`Element`]s.
///
/// Accepts compile-time `tw!("...")`, typed [`IssStyle`] builders, responsive `vp.tw(...)`, and
/// dynamic `&str` classes via [`IntoIss`].
///
/// Native widgets (`Button`, `Text`, `TextInput`, `Checkbox`, `Container`, `Scrollable`, `Svg`)
/// receive ISS styles directly on their native properties and style closures with zero extra
/// wrapper overhead unless outer box features (margin, ring, outline, transforms, effects, or
/// extended selector states) require an [`crate::IssBox`].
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
fn control_needs_outer_wrapper(style: &StyleRef<'_>, state: &IssNodeState) -> bool {
    if !state.is_empty()
        || style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || style.has_before_or_after()
        || style.user_select().is_some()
        || !style.touch_action().is_empty()
        || style.will_change().is_some()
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
    let vars = style.variants();
    if !vars.is_empty() {
        for v in vars {
            if matches!(
                v.op,
                StyleOp::Cursor(_)
                    | StyleOp::PointerEvents(_)
                    | StyleOp::Scale(_)
                    | StyleOp::ScaleX(_)
                    | StyleOp::ScaleY(_)
                    | StyleOp::ScaleZ(_)
                    | StyleOp::Scale3d
                    | StyleOp::ScaleNone
                    | StyleOp::Rotate(_)
                    | StyleOp::RotateX(_)
                    | StyleOp::RotateY(_)
                    | StyleOp::RotateZ(_)
                    | StyleOp::RotateNone
                    | StyleOp::Translate(_)
                    | StyleOp::TranslateX(_)
                    | StyleOp::TranslateY(_)
                    | StyleOp::TranslateZ(_)
                    | StyleOp::Translate3d
                    | StyleOp::TranslateNone
                    | StyleOp::Skew(_)
                    | StyleOp::SkewX(_)
                    | StyleOp::SkewY(_)
                    | StyleOp::Zoom(_)
                    | StyleOp::ZoomNormal
                    | StyleOp::RingWidth(_)
                    | StyleOp::RingColor(_)
                    | StyleOp::RingInset
                    | StyleOp::InsetRingWidth(_)
                    | StyleOp::InsetRingColor(_)
                    | StyleOp::OutlineWidth(_)
                    | StyleOp::OutlineColor(_)
                    | StyleOp::OutlineStyle(_)
                    | StyleOp::OutlineOffset(_)
                    | StyleOp::Margin { .. }
                    | StyleOp::MarginLogical { .. }
                    | StyleOp::FilterBlur(_)
                    | StyleOp::FilterBrightness(_)
                    | StyleOp::FilterContrast(_)
                    | StyleOp::FilterGrayscale(_)
                    | StyleOp::FilterSaturate(_)
                    | StyleOp::FilterHueRotate(_)
                    | StyleOp::FilterInvert(_)
                    | StyleOp::FilterSepia(_)
                    | StyleOp::BackdropBlur(_)
                    | StyleOp::BackdropBrightness(_)
                    | StyleOp::BackdropContrast(_)
            ) {
                return true;
            }
        }
    }
    false
}

/// Returns `true` if `op` is a control-surface property already owned by a native Iced widget
/// (`Button`, `TextInput`, `Checkbox`) and therefore must be stripped from its outer wrapper
/// (across base, `variants`, and `extended_variants`) so the outer box never paints a duplicate
/// or square surface behind the rounded native control on state transitions.
#[inline]
fn is_control_surface_op(op: &StyleOp, strip_pad: bool) -> bool {
    match op {
        StyleOp::Bg(_)
        | StyleOp::BgColorKeyword(_)
        | StyleOp::BorderColor(_)
        | StyleOp::BorderSideColor { .. }
        | StyleOp::BorderSideColorLogical { .. }
        | StyleOp::BorderSideColorKeyword { .. }
        | StyleOp::BorderSideColorKeywordLogical { .. }
        | StyleOp::BorderColorKeyword(_)
        | StyleOp::BorderWidth { .. }
        | StyleOp::BorderWidthLogical { .. }
        | StyleOp::BorderStyle(_)
        | StyleOp::Shadow(_)
        | StyleOp::ShadowColor(_)
        | StyleOp::ShadowAlpha(_)
        | StyleOp::ShadowCustom(_)
        | StyleOp::Opacity(_)
        | StyleOp::Width(_)
        | StyleOp::Height(_)
        | StyleOp::InlineSize(_)
        | StyleOp::BlockSize(_)
        | StyleOp::TextColor(_)
        | StyleOp::TextColorKeyword(_)
        | StyleOp::AccentColor(_)
        | StyleOp::CaretColor(_) => true,
        StyleOp::Pad { .. } | StyleOp::PadLogical { .. } => strip_pad,
        _ => false,
    }
}

/// Returns `true` if a theme-variable binding targets a control-surface property owned by the
/// native widget rather than the outer wrapper.
#[inline]
fn is_control_surface_theme_target(target: ThemeVarTarget, strip_pad: bool) -> bool {
    match target {
        ThemeVarTarget::Bg
        | ThemeVarTarget::TextColor
        | ThemeVarTarget::BorderColor
        | ThemeVarTarget::BorderSideColor
        | ThemeVarTarget::BorderSideColorLogical
        | ThemeVarTarget::BorderWidth
        | ThemeVarTarget::BorderWidthLogical
        | ThemeVarTarget::ShadowColor
        | ThemeVarTarget::BoxShadow
        | ThemeVarTarget::Width
        | ThemeVarTarget::Height
        | ThemeVarTarget::InlineSize
        | ThemeVarTarget::BlockSize
        | ThemeVarTarget::AccentColor
        | ThemeVarTarget::CaretColor => true,
        ThemeVarTarget::Pad | ThemeVarTarget::PadLogical => strip_pad,
        _ => false,
    }
}

/// Builds an outer-only `IssStyle` stripping base AND conditional/variant surface properties
/// already rendered by the native widget (`bg`, `border`, `shadow`, `opacity`, `width`/`height`,
/// and optionally `pad`) while **preserving `border_radius`** (plus `outline`, `ring`, `transform`,
/// `cursor`, `margin`, `backdrop-filter`, `markers`, and `::before`/`::after`) so outer rings,
/// outlines, and clips follow the control's rounded corners without painting a ghost surface.
pub(crate) fn strip_control_surface_for_outer(style: &StyleRef<'_>, keep_pad: bool) -> IssStyle {
    let strip_pad = !keep_pad;
    let mut outer = style.clone().into_owned();
    if strip_pad {
        outer.hot.pad = [OptF32::NONE; 4];
    }
    outer.hot.border_width = [OptF32::NONE; 4];
    // Preserve `outer.hot.border_radius` so outer `outline-*`, `ring-*`, `backdrop-blur-*`,
    // and rounded clipping match the native control's rounded corners.
    outer.hot.flags.set_has_bg(false);
    outer.hot.flags.set_has_border_color(false);
    outer.hot.flags.set_shadow(None);
    outer.hot.opacity = OptF32::NONE;
    outer.hot.width = None;
    outer.hot.height = None;
    if outer.cold.border_ref().is_some() {
        let bo = outer.cold.make_mut_border();
        bo.side_color_meta = 0;
        bo.border_color_keyword = None;
        bo.border_style = None;
    }
    if outer.cold.effects_ref().is_some() {
        let ef = outer.cold.make_mut_effects();
        ef.outer_shadow_custom = CompactShadow::ZERO;
    }
    outer.variants.retain_ops(
        |op| !is_control_surface_op(op, strip_pad),
        |b| !is_control_surface_theme_target(b.target, strip_pad),
    );
    outer.recompute_features();
    outer
}

/// Returns `true` if `Text` styling also includes container/box properties requiring an outer box.
#[inline]
fn text_style_needs_box_wrapper(style: &StyleRef<'_>, state: &IssNodeState) -> bool {
    if !state.is_empty()
        || style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || style.has_before_or_after()
        || style.user_select().is_some()
        || !style.touch_action().is_empty()
        || style.will_change().is_some()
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
        || style.has_border()
        || style.has_border_radius()
        || style.shadow().is_some()
        || (style.features().0 & FeatureFlags::CONTAINER_MASK) != 0
}

#[inline]
fn length_for_native_text(len: IssLength) -> Length {
    match len {
        IssLength::Px(px) => Length::Fixed(px),
        IssLength::Full
        | IssLength::Fraction(_, _)
        | IssLength::Percent(_)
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
fn wrap_control_outer<'a, Message, Theme, Renderer>(
    inner: Element<'a, Message, Theme, Renderer>,
    style: &StyleRef<'_>,
    state: IssNodeState,
    keep_pad: bool,
    keep_width: bool,
    keep_height: bool,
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
    let mut outer = strip_control_surface_for_outer(style, keep_pad);
    if style.box_sizing() != Some(BoxSizing::Content) && (keep_width || keep_height) {
        if keep_width {
            outer.hot.width = style.effective_width();
        }
        if keep_height {
            outer.hot.height = style.effective_height();
        }
        outer.recompute_features();
    }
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
    for br in style.resolved_border_radius() {
        mix(&mut h, u64::from(br.to_bits()));
    }
    if let Some(sz) = style.font_size() {
        mix(&mut h, u64::from(sz.to_bits()));
    }
    if let Some(op) = style.opacity() {
        mix(&mut h, u64::from(op.to_bits()));
    }
    mix(&mut h, style.variants().len() as u64);
    mix(&mut h, style.extended_variants().len() as u64);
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
    align_x: Option<alignment::Horizontal>,
    align_y: Option<alignment::Vertical>,
    style_hash: u64,
}

impl<'a, Message, Theme, Renderer> IssAlignedButton<'a, Message, Theme, Renderer>
where
    Theme: button::Catalog,
    Renderer: iced::advanced::Renderer,
{
    #[inline]
    fn new(
        inner: Button<'a, Message, Theme, Renderer>,
        width: Length,
        height: Length,
        padding: Padding,
        align_x: Option<alignment::Horizontal>,
        align_y: Option<alignment::Vertical>,
        style_hash: u64,
    ) -> Self {
        Self {
            inner: inner.width(Length::Shrink).height(Length::Shrink).padding(Padding::ZERO),
            width,
            height,
            padding,
            align_x,
            align_y,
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
        let pad = self.padding;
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
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if cursor.is_over(layout.bounds()) {
                    st.is_pressed = true;
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Mouse(mouse::Event::CursorLeft) => {
                st.is_pressed = false;
            }
            _ => {}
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
    let style_hash = hash_style_quick(style, &state);
    let aligned: Element<'a, Message, Theme, Renderer> = IssAlignedButton::new(
        btn,
        width,
        height,
        effective_padding(style),
        align_x,
        align_y,
        style_hash,
    )
    .into();

    if force_outer || needs_sized || control_needs_outer_wrapper(style, &state) {
        wrap_control_outer(aligned, style, state, false, true, true)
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
    let styled = btn.style(move |_theme: &Theme, status| {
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
        let eff =
            crate::selector_ctx::resolve_cascaded_style(&owned, &ctx, &desc_ops, &direct_ops);
        InteractiveSnapshot::from_style_with_ctx(&eff.as_style_ref(), &ctx).button_style(status)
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
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    // Fast light/dark path (95% of `dark:*` buttons): precompute `[light, dark]` snapshots once
    // instead of running `snapshot_current_selector_env` + `resolve_cascaded_style` every draw!
    if style.has_unresolved_dark()
        && !style.has_selector_features()
        && !style.has_theme_tokens()
        && state.is_empty()
        && !crate::selector_ctx::is_current_forced_colors()
    {
        let light_style = style.clone().resolve_dark(false);
        let dark_style = style.clone().resolve_dark(true);
        let light_snap = InteractiveSnapshot::from_style(&light_style);
        let dark_snap = InteractiveSnapshot::from_style(&dark_style);
        let styled = btn.style(move |_theme: &Theme, status| {
            let is_dark = crate::theme_scope::current_theme_scope().unwrap_or(false);
            if is_dark {
                dark_snap.button_style(status)
            } else {
                light_snap.button_style(status)
            }
        });
        return finish_styled_button(styled, style, state, false);
    }
    if style.has_selector_features()
        || style.has_unresolved_dark()
        || style.has_theme_tokens()
        || !state.is_empty()
    {
        return style_native_button_selector(btn, style, state);
    }
    let snap = InteractiveSnapshot::from_style(style);
    let styled = btn.style(move |_theme: &Theme, status| snap.button_style(status));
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
    inner: Text<'a, Theme, Renderer>,
    style_hash: u64,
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
        vec![Tree {
            tag: <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::tag(&self.inner),
            state: <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::state(&self.inner),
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
    #[inline] fn size(&self) -> Size<Length> { <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::size(&self.inner) }
    #[inline] fn size_hint(&self) -> Size<Length> { <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::size_hint(&self.inner) }
    #[inline]
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::layout(&mut self.inner, &mut tree.children[0], renderer, limits)
    }
    #[inline]
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, op: &mut dyn Operation) {
        <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::operate(&mut self.inner, &mut tree.children[0], layout, renderer, op);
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
        <Text<'a, Theme, Renderer> as Widget<Message, Theme, Renderer>>::draw(&self.inner, &tree.children[0], renderer, theme, style, layout, cursor, viewport);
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
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let text_style_hash = hash_style_quick(style, &state);
    t = t.shaping(text::Shaping::Auto);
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
    let has_dynamic_text_color = (style.has_selector_features()
        && style
            .extended_variants()
            .iter()
            .any(|e| matches!(e.op, StyleOp::TextColor(_))))
        || (style.has_unresolved_dark()
            && style
                .variants()
                .iter()
                .any(|e| e.key.has_dark() && matches!(e.op, StyleOp::TextColor(_))));
    if !has_dynamic_text_color {
        if let Some(pal) =
            crate::selector_ctx::effective_forced_colors_palette(style.forced_color_adjust())
        {
            t = t.color(pal.canvas_text);
        } else if let Some(c) = style.resolved_text_color(None) {
            t = t.color(to_iced_color(c));
        }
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
        && matches!(align_x, Some(TextAlign::Center | TextAlign::Right | TextAlign::End))
    {
        t = t.width(Length::Fill);
    }
    let wrapped: Element<'a, Message, Theme, Renderer> = Element::new(IssNativeText {
        inner: t,
        style_hash: text_style_hash,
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
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let styled = apply_input_style(
        input,
        style,
        &state,
        state.flags().contains(NodeStateFlags::PLACEHOLDER_SHOWN),
        None,
    );

    let (_, _, needs_sized) = resolve_box_lengths(style);
    if needs_sized || control_needs_outer_wrapper(style, &state) {
        wrap_control_outer(styled.into(), style, state, false, true, false)
    } else {
        styled.into()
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
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let styled = apply_checkbox_style(cb, style, &state);

    if control_needs_outer_wrapper(style, &state) || style.has_padding() {
        wrap_control_outer(styled.into(), style, state, true, false, false)
    } else {
        styled.into()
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
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let container_features = FeatureFlags(style.features().0 & FeatureFlags::CONTAINER_MASK);
    let (align_x, align_y) = resolve_box_alignment(style, false);
    let eff_features = if align_x.is_none() && align_y.is_none() {
        container_features.without(FeatureFlags::HAS_ALIGN_SNAP)
    } else {
        container_features
    };
    let has_interactive_variants = !style.variants().is_empty()
        && style.variants().iter().any(|v| v.key.has_states());
    if state.is_empty()
        && !style.has_selector_features()
        && !style.has_unresolved_dark()
        && !style.has_theme_tokens()
        && !style.has_before_or_after()
        && eff_features.is_none()
        && !has_interactive_variants
        && !super::style_has_transition(style)
        && !super::style_has_active_animation(style)
        && !super::container::style_needs_iss_box_g7(style)
        && !crate::effects::needs_custom_outer_shadow(style.shadow(), style.cold_effects())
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
    if style.is_hidden() || style.is_sr_only() {
        return IssHidden::new().into();
    }
    let mut scroller = apply_scrollable_style(scroller, style, false);

    let has_interactive_variants = !style.variants().is_empty()
        && style.variants().iter().any(|v| v.key.has_states());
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
            & !FeatureFlags::HAS_CLIP_OR_SCROLL.0
            & !FeatureFlags::HAS_INTERACTIVITY.0)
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
        if style.is_hidden() || style.is_sr_only() {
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
        if let Some(op) = style.opacity() {
            self = self.opacity(op.clamp(0.0, 1.0));
        }
        if style.has_unresolved_dark() || style.has_selector_features() || style.has_theme_tokens() {
            let owned = style.clone().into_owned();
            let closure_state = state.clone();
            self = self.style(move |_theme: &Theme, _status| {
                let (ctx, desc_ops, direct_ops) =
                    crate::selector_ctx::snapshot_current_selector_env_with_theme(
                        closure_state.flags(),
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
                        sref.resolved_text_color(None).map(to_iced_color)
                    }
                    Some(SvgPaint::None) => Some(iced::Color::TRANSPARENT),
                    None => sref.resolved_text_color(None).map(to_iced_color),
                };
                iced_svg::Style { color: tint }
            });
        } else {
            let tint = match style.svg_fill() {
                Some(SvgPaint::Color(c)) => Some(to_iced_color(c)),
                Some(SvgPaint::Current | SvgPaint::Inherit) => style.text_color().map(to_iced_color),
                Some(SvgPaint::None) => Some(iced::Color::TRANSPARENT),
                None => style.text_color().map(to_iced_color),
            };
            if let Some(color) = tint {
                self = self.style(move |_theme: &Theme, _status| iced_svg::Style { color: Some(color) });
            }
        }
        let (align_x, align_y) = resolve_box_alignment(&style, false);
        if control_needs_outer_wrapper(&style, &state)
            || style.has_padding()
            || style.bg().is_some()
            || style.has_border()
            || style.has_border_radius()
            || style.shadow().is_some()
            || !style.variants().is_empty()
            || align_x.is_some()
            || align_y.is_some()
        {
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
fn resolve_control_accent(style: &StyleRef<'_>, fallback: Color) -> Color {
    match style.accent_color() {
        Some(AccentColor::Color(c)) => to_iced_color(c),
        Some(AccentColor::Current) => style
            .resolved_text_color(None)
            .map(to_iced_color)
            .unwrap_or(fallback),
        _ => fallback,
    }
}

#[inline]
fn control_is_dark_scheme(style: &StyleRef<'_>) -> bool {
    matches!(
        style.color_scheme(),
        Some(ColorScheme::Dark | ColorScheme::OnlyDark)
    ) || crate::theme_scope::current_theme_scope().unwrap_or(false)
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
        if style.is_hidden() || style.is_sr_only() {
            return IssHidden::new().into();
        }
        let (w, _, _) = resolve_box_lengths(&style);
        if style.effective_width().is_some() {
            self = self.width(w);
        }
        if let Some(IssLength::Px(h)) = style.effective_height() {
            self = self.height(h.max(4.0));
        }

        let owned = style.clone().into_owned();
        let closure_state = state.clone();
        self = self.style(move |_theme: &Theme, status| {
            let mut self_f = closure_state.flags();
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
                    closure_state.attrs(),
                    NodeStateFlags::NONE,
                    &[],
                    false,
                    closure_state.theme_scope_raw(),
                );
            let eff =
                crate::selector_ctx::resolve_cascaded_style(&owned, &ctx, &desc_ops, &direct_ops);
            let er = eff.as_style_ref();
            let op = er.opacity().unwrap_or(1.0).clamp(0.0, 1.0);
            let scale_a = |mut c: Color| {
                c.a = (c.a * op).clamp(0.0, 1.0);
                c
            };
            let dark = control_is_dark_scheme(&er);
            let default_accent = to_iced_color(IssColor::hex(0x0ea5e9));
            let accent = scale_a(resolve_control_accent(&er, default_accent));
            let track_bg = scale_a(er.resolved_bg(None).map(to_iced_color).unwrap_or_else(|| {
                if dark {
                    to_iced_color(IssColor::hex(0x3f3f46))
                } else {
                    to_iced_color(IssColor::hex(0xd4d4d8))
                }
            }));
            let border_col = scale_a(
                er.resolved_border_color(None)
                    .map(to_iced_color)
                    .unwrap_or(accent),
            );
            let bw = er.uniform_border_width().unwrap_or(1.0);
            let rad = if er.has_border_radius() {
                crate::decorators::corners_to_radius(er.resolved_border_radius())
            } else {
                iced::border::Radius::from(4.0)
            };
            let rail_w = match er.effective_height() {
                Some(IssLength::Px(h)) => (h * 0.35).clamp(2.0, 12.0),
                _ => 4.0,
            };
            let handle_r = match status {
                slider::Status::Dragged => 9.0,
                slider::Status::Hovered => 8.0,
                slider::Status::Active => 7.0,
            };
            slider::Style {
                rail: slider::Rail {
                    backgrounds: (Background::Color(accent), Background::Color(track_bg)),
                    width: rail_w,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: rad,
                    },
                },
                handle: slider::Handle {
                    shape: slider::HandleShape::Circle { radius: handle_r },
                    background: Background::Color(accent),
                    border_width: bw,
                    border_color: border_col,
                },
            }
        });

        if control_needs_outer_wrapper(&style, &state) || style.has_padding() {
            wrap_control_outer(self.into(), &style, state, true, false, false)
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
        if style.is_hidden() || style.is_sr_only() {
            return IssHidden::new().into();
        }
        let (w, h, _) = resolve_box_lengths(&style);
        if style.effective_width().is_some() {
            self = self.length(w);
        }
        if style.effective_height().is_some() {
            self = self.girth(h);
        }

        let owned = style.clone().into_owned();
        let closure_state = state.clone();
        self = self.style(move |_theme: &Theme| {
            let (ctx, desc_ops, direct_ops) =
                crate::selector_ctx::snapshot_current_selector_env_with_theme(
                    closure_state.flags(),
                    closure_state.attrs(),
                    NodeStateFlags::NONE,
                    &[],
                    false,
                    closure_state.theme_scope_raw(),
                );
            let eff =
                crate::selector_ctx::resolve_cascaded_style(&owned, &ctx, &desc_ops, &direct_ops);
            let er = eff.as_style_ref();
            let op = er.opacity().unwrap_or(1.0).clamp(0.0, 1.0);
            let scale_a = |mut c: Color| {
                c.a = (c.a * op).clamp(0.0, 1.0);
                c
            };
            let dark = control_is_dark_scheme(&er);
            let default_accent = to_iced_color(IssColor::hex(0x0ea5e9));
            let bar_col = scale_a(resolve_control_accent(
                &er,
                er.resolved_text_color(None)
                    .map(to_iced_color)
                    .unwrap_or(default_accent),
            ));
            let bg_col = scale_a(er.resolved_bg(None).map(to_iced_color).unwrap_or_else(|| {
                if dark {
                    to_iced_color(IssColor::hex(0x27272a))
                } else {
                    to_iced_color(IssColor::hex(0xe4e4e7))
                }
            }));
            let bcol = scale_a(
                er.resolved_border_color(None)
                    .map(to_iced_color)
                    .unwrap_or(Color::TRANSPARENT),
            );
            let bw = er.uniform_border_width().unwrap_or(0.0);
            let rad = if er.has_border_radius() {
                crate::decorators::corners_to_radius(er.resolved_border_radius())
            } else {
                iced::border::Radius::from(4.0)
            };
            progress_bar::Style {
                background: Background::Color(bg_col),
                bar: Background::Color(bar_col),
                border: Border {
                    color: bcol,
                    width: bw,
                    radius: rad,
                },
            }
        });

        if control_needs_outer_wrapper(&style, &state) || style.has_padding() {
            wrap_control_outer(self.into(), &style, state, true, false, false)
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
        if style.is_hidden() || style.is_sr_only() {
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

        let owned = style.clone().into_owned();
        let closure_state = state.clone();
        self = self.style(move |_theme: &Theme, status| {
            let (toggled, hovered, disabled) = match status {
                toggler::Status::Active { is_toggled } => (is_toggled, false, false),
                toggler::Status::Hovered { is_toggled } => (is_toggled, true, false),
                toggler::Status::Disabled { is_toggled } => (is_toggled, false, true),
            };
            let mut self_f = closure_state.flags();
            if toggled {
                self_f = self_f.union(NodeStateFlags::CHECKED);
            }
            if hovered {
                self_f = self_f.union(NodeStateFlags::HOVER);
            }
            if disabled {
                self_f = self_f.union(NodeStateFlags::DISABLED);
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
            let op = er.opacity().unwrap_or(if disabled { 0.5 } else { 1.0 }).clamp(0.0, 1.0);
            let scale_a = |mut c: Color| {
                c.a = (c.a * op).clamp(0.0, 1.0);
                c
            };
            let dark = control_is_dark_scheme(&er);
            let default_accent = to_iced_color(IssColor::hex(0x0ea5e9));
            let accent = scale_a(resolve_control_accent(&er, default_accent));
            let off_bg = scale_a(er.resolved_bg(None).map(to_iced_color).unwrap_or_else(|| {
                if dark {
                    to_iced_color(IssColor::hex(0x3f3f46))
                } else {
                    to_iced_color(IssColor::hex(0xd4d4d8))
                }
            }));
            let bg = if toggled { accent } else { off_bg };
            let bcol = scale_a(
                er.resolved_border_color(None)
                    .map(to_iced_color)
                    .unwrap_or(Color::TRANSPARENT),
            );
            let bw = er.uniform_border_width().unwrap_or(0.0);
            let border_radius = er
                .has_border_radius()
                .then(|| crate::decorators::corners_to_radius(er.resolved_border_radius()));
            let tc = er
                .resolved_text_color(None)
                .map(to_iced_color)
                .map(scale_a);
            toggler::Style {
                background: Background::Color(bg),
                background_border_width: bw,
                background_border_color: bcol,
                foreground: Background::Color(scale_a(Color::WHITE)),
                foreground_border_width: 0.0,
                foreground_border_color: Color::TRANSPARENT,
                text_color: tc,
                border_radius,
                padding_ratio: 0.1,
            }
        });

        if control_needs_outer_wrapper(&style, &state) || style.has_padding() {
            wrap_control_outer(self.into(), &style, state, true, false, false)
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
        if style.is_hidden() || style.is_sr_only() {
            return IssHidden::new().into();
        }
        if let Some(IssLength::Px(sz)) = style.effective_width() {
            self = self.size(sz.max(10.0));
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

        let owned = style.clone().into_owned();
        let closure_state = state.clone();
        self = self.style(move |_theme: &Theme, status| {
            let (selected, hovered) = match status {
                radio::Status::Active { is_selected } => (is_selected, false),
                radio::Status::Hovered { is_selected } => (is_selected, true),
            };
            let mut self_f = closure_state.flags();
            if selected {
                self_f = self_f.union(NodeStateFlags::CHECKED);
            }
            if hovered {
                self_f = self_f.union(NodeStateFlags::HOVER);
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
            let op = er.opacity().unwrap_or(1.0).clamp(0.0, 1.0);
            let scale_a = |mut c: Color| {
                c.a = (c.a * op).clamp(0.0, 1.0);
                c
            };
            let dark = control_is_dark_scheme(&er);
            let default_accent = to_iced_color(IssColor::hex(0x0ea5e9));
            let accent = scale_a(resolve_control_accent(&er, default_accent));
            let bg = scale_a(er.resolved_bg(None).map(to_iced_color).unwrap_or_else(|| {
                if dark {
                    to_iced_color(IssColor::hex(0x18181b))
                } else {
                    Color::WHITE
                }
            }));
            let bcol = scale_a(
                er.resolved_border_color(None)
                    .map(to_iced_color)
                    .unwrap_or_else(|| {
                        if selected {
                            accent
                        } else if dark {
                            to_iced_color(IssColor::hex(0x52525b))
                        } else {
                            to_iced_color(DEFAULT_BORDER_COLOR)
                        }
                    }),
            );
            let bw = er.uniform_border_width().unwrap_or(1.5);
            let tc = er
                .resolved_text_color(None)
                .map(to_iced_color)
                .map(scale_a);
            radio::Style {
                background: Background::Color(bg),
                dot_color: accent,
                border_width: bw,
                border_color: bcol,
                text_color: tc,
            }
        });

        if control_needs_outer_wrapper(&style, &state) || style.has_padding() {
            wrap_control_outer(self.into(), &style, state, true, false, false)
        } else {
            self.into()
        }
    }
}
