//! Additional native Iced 0.14 [`TwExt`] widget adapters eliminating raw `.style(...)` bypasses:
//! - [`PickList`] (trigger + dropdown menu resolved live at draw time)
//! - [`Rule`] (color, radius, opacity resolved live at draw time)
//! - [`ComboBox`] (text input + dropdown menu resolved live at draw time)
//! - [`TextEditor`] (active/hovered/focused/disabled + caret selection tint live at draw time)
//! - [`MouseArea`] (cursor interaction + full box styling)
//! - [`Tooltip`] (gap, padding, and live themed popup surface styling)
//! - [`VerticalSlider`] (full parity with `Slider` live at draw time)

use std::borrow::Borrow;

use iced::border::Border;
use iced::font::Font;
use iced::overlay::menu;
use iced::widget::{
    combo_box, container, image as iced_widget_image, pick_list, rule, scrollable, slider,
    text_editor, text_input, ComboBox, MouseArea, PickList, Rule, TextEditor, Tooltip,
    VerticalSlider,
};
use iced::{Background, Color, Element, Padding, Pixels, Shadow, Vector};

use iss_core::*;

use crate::interactivity::{
    cursor_with_custom_to_iced_interaction, resolve_caret_selection_tint,
};
use crate::layout_m5::IssHidden;
use crate::selector_ctx::IssNodeState;
use crate::typography::resolve_iced_font;
use crate::{to_iced_color, to_iced_line_height, IntoIss};
use super::container::{
    effective_padding, resolve_box_lengths, wrap_in_styled_container_with_state,
};
use super::text_and_controls::compute_input_padding_inner;
use super::tw_ext::{
    control_needs_outer_wrapper, eval_slider_style, is_static_control_style,
    resolve_control_accent, wrap_control_outer, SliderStaticSnap, TwExt,
};

fn resolve_style_radius(er: &StyleRef<'_>, default_px: f32) -> iced::border::Radius {
    if er.has_border_radius() {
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
        iced::border::Radius::from(default_px)
    }
}

fn eval_live_style(
    owned: &IssStyle,
    state: &IssNodeState,
    extra_flags: NodeStateFlags,
) -> IssStyle {
    let mut self_f = state.flags().union(extra_flags);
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
    crate::selector_ctx::resolve_cascaded_style(owned, &ctx, &desc_ops, &direct_ops)
}

fn menu_style_from_resolved(er: &StyleRef<'_>) -> menu::Style {
    let dark = matches!(
        er.color_scheme(),
        Some(ColorScheme::Dark | ColorScheme::OnlyDark)
    ) || crate::selector_ctx::current_effective_dark();
    let op = er.opacity().unwrap_or(1.0).clamp(0.0, 1.0);
    let scale_a = |mut c: Color| {
        c.a = (c.a * op).clamp(0.0, 1.0);
        c
    };
    let default_bg = if dark {
        Color::from_rgba8(24, 24, 27, 0.96)
    } else {
        Color::from_rgba8(255, 255, 255, 0.98)
    };
    let default_text = if dark {
        Color::from_rgba8(244, 244, 245, 1.0)
    } else {
        Color::from_rgba8(24, 24, 27, 1.0)
    };
    let default_border = if dark {
        Color::from_rgba8(63, 63, 70, 1.0)
    } else {
        Color::from_rgba8(228, 228, 231, 1.0)
    };
    let bg = scale_a(er.resolved_bg(None).map(to_iced_color).unwrap_or(default_bg));
    let text_color = scale_a(er.text_color().map(to_iced_color).unwrap_or(default_text));
    let border_col = scale_a(
        er.resolved_border_color(None)
            .map(to_iced_color)
            .unwrap_or(default_border),
    );
    let bw = er.uniform_border_width().unwrap_or(1.0);
    let rad = resolve_style_radius(er, 8.0);
    let accent = scale_a(resolve_control_accent(
        er,
        to_iced_color(IssColor::hex(0x0ea5e9)),
    ));
    let sel_bg = Color {
        a: (accent.a * 0.18).clamp(0.10, 0.35),
        ..accent
    };
    let shadow = match er.shadow() {
        Some(ShadowPreset::None) => Shadow::default(),
        Some(preset) => crate::to_iced_shadow(preset, er.opacity()),
        None => Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if dark { 0.38 } else { 0.12 }),
            offset: Vector::new(0.0, 6.0),
            blur_radius: 18.0,
        },
    };
    menu::Style {
        background: Background::Color(bg),
        border: Border {
            color: border_col,
            width: bw,
            radius: rad,
        },
        text_color,
        selected_text_color: text_color,
        selected_background: Background::Color(sel_bg),
        shadow,
    }
}

fn eval_pick_list_style(
    owned: &IssStyle,
    state: &IssNodeState,
    status: pick_list::Status,
) -> pick_list::Style {
    let extra = match status {
        pick_list::Status::Active => NodeStateFlags::NONE,
        pick_list::Status::Hovered => NodeStateFlags::HOVER,
        pick_list::Status::Opened { is_hovered } => {
            let f = NodeStateFlags::OPEN.union(NodeStateFlags::FOCUS);
            if is_hovered {
                f.union(NodeStateFlags::HOVER)
            } else {
                f
            }
        }
    };
    let eff = eval_live_style(owned, state, extra);
    let er = eff.as_style_ref();
    let dark = matches!(
        er.color_scheme(),
        Some(ColorScheme::Dark | ColorScheme::OnlyDark)
    ) || crate::selector_ctx::current_effective_dark();
    let op = er.opacity().unwrap_or(1.0).clamp(0.0, 1.0);
    let scale_a = |mut c: Color| {
        c.a = (c.a * op).clamp(0.0, 1.0);
        c
    };
    let default_bg = if dark {
        Color::from_rgba8(39, 39, 42, 0.9)
    } else {
        Color::from_rgba8(255, 255, 255, 0.95)
    };
    let default_text = if dark {
        Color::from_rgba8(244, 244, 245, 1.0)
    } else {
        Color::from_rgba8(24, 24, 27, 1.0)
    };
    let default_border = if dark {
        Color::from_rgba8(63, 63, 70, 1.0)
    } else {
        Color::from_rgba8(212, 212, 216, 1.0)
    };
    let bg = scale_a(er.resolved_bg(None).map(to_iced_color).unwrap_or(default_bg));
    let text_color = scale_a(er.text_color().map(to_iced_color).unwrap_or(default_text));
    let placeholder_color = Color {
        a: (text_color.a * 0.55).clamp(0.0, 1.0),
        ..text_color
    };
    let handle_color = Color {
        a: (text_color.a * 0.72).clamp(0.0, 1.0),
        ..text_color
    };
    let border_col = scale_a(
        er.resolved_border_color(None)
            .map(to_iced_color)
            .unwrap_or(default_border),
    );
    let bw = er.uniform_border_width().unwrap_or(if er.has_border() { 1.0 } else { 0.0 });
    let rad = resolve_style_radius(&er, 8.0);
    pick_list::Style {
        text_color,
        placeholder_color,
        handle_color,
        background: Background::Color(bg),
        border: Border {
            color: border_col,
            width: bw,
            radius: rad,
        },
    }
}

impl<'a, T, L, V, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for PickList<'a, T, L, V, Message, Theme, Renderer>
where
    T: ToString + PartialEq + Clone + 'a,
    L: Borrow<[T]> + 'a,
    V: Borrow<T> + 'a,
    Message: Clone + 'a,
    Theme: pick_list::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as pick_list::Catalog>::Class<'a>: From<pick_list::StyleFn<'a, Theme>>,
    <Theme as menu::Catalog>::Class<'a>: From<menu::StyleFn<'a, Theme>>,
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
        if style.is_hidden() {
            return IssHidden::new().into();
        }
        let (w, _, _) = resolve_box_lengths(&style);
        if style.effective_width().is_some() {
            self = self.width(w);
        }
        if style.has_padding() {
            self = self.padding(effective_padding(&style));
        }
        if let Some(fs) = style.font_size() {
            self = self.text_size(fs);
        }
        if let Some(lh) = style.line_height() {
            self = self.text_line_height(to_iced_line_height(lh));
        }
        if style.font_family().is_some()
            || style.font_weight().is_some()
            || style.font_style().is_some()
            || style.font_family_custom().is_some()
        {
            if let Some(f) = resolve_iced_font(&style) {
                self = self.font(f);
            }
        }

        let owned = style.clone().into_owned();
        let owned_menu = owned.clone();
        let state_trigger = state.clone();
        let state_menu = state.clone();
        self = self
            .style(move |_theme: &Theme, status| {
                eval_pick_list_style(&owned, &state_trigger, status)
            })
            .menu_style(move |_theme: &Theme| {
                let eff = eval_live_style(&owned_menu, &state_menu, NodeStateFlags::NONE);
                menu_style_from_resolved(&eff.as_style_ref())
            });

        if control_needs_outer_wrapper(&style, &state) {
            wrap_control_outer(self.into(), &style, state, true, false, false, false)
        } else {
            self.into()
        }
    }
}

fn eval_rule_style(owned: &IssStyle, state: &IssNodeState) -> rule::Style {
    let eff = eval_live_style(owned, state, NodeStateFlags::NONE);
    let er = eff.as_style_ref();
    let dark = matches!(
        er.color_scheme(),
        Some(ColorScheme::Dark | ColorScheme::OnlyDark)
    ) || crate::selector_ctx::current_effective_dark();
    let op = er.opacity().unwrap_or(1.0).clamp(0.0, 1.0);
    let default_col = if dark {
        Color::from_rgba8(255, 255, 255, 0.10)
    } else {
        Color::from_rgba8(20, 20, 26, 0.10)
    };
    let mut color = er
        .resolved_bg(None)
        .or_else(|| er.resolved_border_color(None))
        .or_else(|| er.text_color())
        .map(to_iced_color)
        .unwrap_or(default_col);
    color.a = (color.a * op).clamp(0.0, 1.0);
    let radius = resolve_style_radius(&er, 0.0);
    rule::Style {
        color,
        radius,
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer> for Rule<'a, Theme>
where
    Message: 'a,
    Theme: rule::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as rule::Catalog>::Class<'a>: From<rule::StyleFn<'a, Theme>>,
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
        if style.is_hidden() {
            return IssHidden::new().into();
        }
        let owned = style.clone().into_owned();
        let closure_state = state.clone();
        self = self.style(move |_theme: &Theme| eval_rule_style(&owned, &closure_state));

        if control_needs_outer_wrapper(&style, &state) || style.has_padding() || style.has_margin() {
            wrap_control_outer(self.into(), &style, state, true, false, false, false)
        } else {
            self.into()
        }
    }
}

fn eval_text_input_style_for_combo(
    owned: &IssStyle,
    state: &IssNodeState,
    status: text_input::Status,
) -> text_input::Style {
    let extra = match status {
        text_input::Status::Active => NodeStateFlags::NONE,
        text_input::Status::Hovered => NodeStateFlags::HOVER,
        text_input::Status::Focused { is_hovered } => {
            let f = NodeStateFlags::FOCUS;
            if is_hovered {
                f.union(NodeStateFlags::HOVER)
            } else {
                f
            }
        }
        text_input::Status::Disabled => NodeStateFlags::DISABLED,
    };
    let eff = eval_live_style(owned, state, extra);
    let er = eff.as_style_ref();
    let dark = matches!(
        er.color_scheme(),
        Some(ColorScheme::Dark | ColorScheme::OnlyDark)
    ) || crate::selector_ctx::current_effective_dark();
    let default_bg = if dark {
        Color::from_rgba8(24, 24, 27, 0.9)
    } else {
        Color::from_rgba8(255, 255, 255, 0.95)
    };
    let default_val = if dark {
        Color::from_rgba8(244, 244, 245, 1.0)
    } else {
        Color::from_rgba8(24, 24, 27, 1.0)
    };
    let default_border = if dark {
        Color::from_rgba8(63, 63, 70, 1.0)
    } else {
        Color::from_rgba8(212, 212, 216, 1.0)
    };
    let bg = er.resolved_bg(None).map(to_iced_color).unwrap_or(default_bg);
    let value = er.text_color().map(to_iced_color).unwrap_or(default_val);
    let placeholder = Color {
        a: (value.a * 0.5).clamp(0.0, 1.0),
        ..value
    };
    let border_col = er
        .resolved_border_color(None)
        .map(to_iced_color)
        .unwrap_or(default_border);
    let bw = er.uniform_border_width().unwrap_or(if er.has_border() { 1.0 } else { 0.0 });
    let rad = resolve_style_radius(&er, 8.0);
    text_input::Style {
        background: Background::Color(bg),
        border: Border {
            color: border_col,
            width: bw,
            radius: rad,
        },
        icon: placeholder,
        placeholder,
        value,
        selection: resolve_caret_selection_tint(&er),
    }
}

impl<'a, T, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for ComboBox<'a, T, Message, Theme, Renderer>
where
    T: std::fmt::Display + Clone + 'static,
    Message: Clone + 'a,
    Theme: combo_box::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as text_input::Catalog>::Class<'a>: From<text_input::StyleFn<'a, Theme>>,
    <Theme as menu::Catalog>::Class<'a>: From<menu::StyleFn<'a, Theme>>,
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
        if style.is_hidden() {
            return IssHidden::new().into();
        }
        let (w, _, _) = resolve_box_lengths(&style);
        if style.effective_width().is_some() {
            self = self.width(w);
        }
        if style.has_padding() {
            self = self.padding(compute_input_padding_inner(&style, false));
        }
        if let Some(fs) = style.font_size() {
            self = self.size(fs);
        }
        if let Some(lh) = style.line_height() {
            self = self.line_height(to_iced_line_height(lh));
        }
        if style.font_family().is_some()
            || style.font_weight().is_some()
            || style.font_style().is_some()
            || style.font_family_custom().is_some()
        {
            if let Some(f) = resolve_iced_font(&style) {
                self = self.font(f);
            }
        }

        let owned = style.clone().into_owned();
        let owned_menu = owned.clone();
        let state_in = state.clone();
        let state_menu = state.clone();
        self = self
            .input_style(move |_theme: &Theme, status| {
                eval_text_input_style_for_combo(&owned, &state_in, status)
            })
            .menu_style(move |_theme: &Theme| {
                let eff = eval_live_style(&owned_menu, &state_menu, NodeStateFlags::NONE);
                menu_style_from_resolved(&eff.as_style_ref())
            });

        if control_needs_outer_wrapper(&style, &state) {
            wrap_control_outer(self.into(), &style, state, true, false, false, false)
        } else {
            self.into()
        }
    }
}

fn eval_text_editor_style(
    owned: &IssStyle,
    state: &IssNodeState,
    status: text_editor::Status,
) -> text_editor::Style {
    let extra = match status {
        text_editor::Status::Active => NodeStateFlags::NONE,
        text_editor::Status::Hovered => NodeStateFlags::HOVER,
        text_editor::Status::Focused { is_hovered } => {
            let f = NodeStateFlags::FOCUS;
            if is_hovered {
                f.union(NodeStateFlags::HOVER)
            } else {
                f
            }
        }
        text_editor::Status::Disabled => NodeStateFlags::DISABLED,
    };
    let eff = eval_live_style(owned, state, extra);
    let er = eff.as_style_ref();
    let dark = matches!(
        er.color_scheme(),
        Some(ColorScheme::Dark | ColorScheme::OnlyDark)
    ) || crate::selector_ctx::current_effective_dark();
    let op = er.opacity().unwrap_or(1.0).clamp(0.0, 1.0);
    let scale_a = |mut c: Color| {
        c.a = (c.a * op).clamp(0.0, 1.0);
        c
    };
    let default_bg = if dark {
        Color::from_rgba8(24, 24, 27, 0.9)
    } else {
        Color::from_rgba8(255, 255, 255, 0.95)
    };
    let default_val = if dark {
        Color::from_rgba8(244, 244, 245, 1.0)
    } else {
        Color::from_rgba8(24, 24, 27, 1.0)
    };
    let default_border = if dark {
        Color::from_rgba8(63, 63, 70, 1.0)
    } else {
        Color::from_rgba8(212, 212, 216, 1.0)
    };
    let bg = scale_a(er.resolved_bg(None).map(to_iced_color).unwrap_or(default_bg));
    let value = scale_a(er.text_color().map(to_iced_color).unwrap_or(default_val));
    let placeholder = Color {
        a: (value.a * 0.5).clamp(0.0, 1.0),
        ..value
    };
    let border_col = scale_a(
        er.resolved_border_color(None)
            .map(to_iced_color)
            .unwrap_or(default_border),
    );
    let bw = er.uniform_border_width().unwrap_or(if er.has_border() { 1.0 } else { 0.0 });
    let rad = resolve_style_radius(&er, 8.0);
    text_editor::Style {
        background: Background::Color(bg),
        border: Border {
            color: border_col,
            width: bw,
            radius: rad,
        },
        placeholder,
        value,
        selection: resolve_caret_selection_tint(&er),
    }
}

impl<'a, Highlighter, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for TextEditor<'a, Highlighter, Message, Theme, Renderer>
where
    Highlighter: iced::advanced::text::Highlighter,
    Self: Into<Element<'a, Message, Theme, Renderer>>,
    Message: Clone + 'a,
    Theme: text_editor::Catalog + container::Catalog + scrollable::Catalog + 'a,
    <Theme as text_editor::Catalog>::Class<'a>: From<text_editor::StyleFn<'a, Theme>>,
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
        if style.is_hidden() {
            return IssHidden::new().into();
        }
        let (_, h, _) = resolve_box_lengths(&style);
        if let Some(IssLength::Px(w_px)) = style.effective_width() {
            self = self.width(Pixels(w_px));
        }
        if style.effective_height().is_some() {
            self = self.height(h);
        }
        if style.has_padding() {
            self = self.padding(effective_padding(&style));
        }
        if let Some(fs) = style.font_size() {
            self = self.size(fs);
        }
        if let Some(lh) = style.line_height() {
            self = self.line_height(to_iced_line_height(lh));
        }
        if style.font_family().is_some()
            || style.font_weight().is_some()
            || style.font_style().is_some()
            || style.font_family_custom().is_some()
        {
            if let Some(f) = resolve_iced_font(&style) {
                self = self.font(f);
            }
        }

        let owned = style.clone().into_owned();
        let closure_state = state.clone();
        self = self.style(move |_theme: &Theme, status| {
            eval_text_editor_style(&owned, &closure_state, status)
        });

        if control_needs_outer_wrapper(&style, &state) {
            wrap_control_outer(self.into(), &style, state, true, false, false, false)
        } else {
            self.into()
        }
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for MouseArea<'a, Message, Theme, Renderer>
where
    Message: 'a + Clone,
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
        if style.is_hidden() {
            return IssHidden::new().into();
        }
        if let Some(cur) = style.cursor() {
            if cur != Cursor::Auto {
                self = self.interaction(cursor_with_custom_to_iced_interaction(
                    cur,
                    style.cursor_custom(),
                ));
            }
        }
        wrap_in_styled_container_with_state(
            self.into(),
            &style,
            None,
            None,
            false,
            false,
            state,
            false,
        )
    }
}

fn eval_tooltip_container_style(owned: &IssStyle, state: &IssNodeState) -> container::Style {
    let eff = eval_live_style(owned, state, NodeStateFlags::NONE);
    let er = eff.as_style_ref();
    let dark = matches!(
        er.color_scheme(),
        Some(ColorScheme::Dark | ColorScheme::OnlyDark)
    ) || crate::selector_ctx::current_effective_dark();
    let op = er.opacity().unwrap_or(1.0).clamp(0.0, 1.0);
    let scale_a = |mut c: Color| {
        c.a = (c.a * op).clamp(0.0, 1.0);
        c
    };
    let default_bg = if dark {
        Color::from_rgba8(24, 24, 27, 0.96)
    } else {
        Color::from_rgba8(255, 255, 255, 0.98)
    };
    let bg = scale_a(er.resolved_bg(None).map(to_iced_color).unwrap_or(default_bg));
    let text_color = er.text_color().map(|c| scale_a(to_iced_color(c)));
    let border_col = er
        .resolved_border_color(None)
        .map(|c| scale_a(to_iced_color(c)))
        .unwrap_or(Color::TRANSPARENT);
    let bw = er.uniform_border_width().unwrap_or(0.0);
    let rad = resolve_style_radius(&er, 8.0);
    let shadow = match er.shadow() {
        Some(ShadowPreset::None) | None => Shadow::default(),
        Some(preset) => crate::to_iced_shadow(preset, er.opacity()),
    };
    container::Style {
        text_color,
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_col,
            width: bw,
            radius: rad,
        },
        shadow,
        snap: true,
    }
}

impl<'a, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for Tooltip<'a, Message, Theme, Renderer>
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
        if style.is_hidden() {
            return IssHidden::new().into();
        }
        if let Some(gap) = style.gap_y().or_else(|| style.gap_x()) {
            self = self.gap(Pixels(gap));
        }
        if style.has_padding() {
            let p: Padding = effective_padding(&style);
            let uniform = p.top.max(p.right).max(p.bottom).max(p.left);
            self = self.padding(Pixels(uniform));
        }
        let owned = style.clone().into_owned();
        let closure_state = state.clone();
        self = self.style(move |_theme: &Theme| {
            eval_tooltip_container_style(&owned, &closure_state)
        });
        self.into()
    }
}

impl<'a, T, Message, Theme, Renderer> TwExt<'a, Message, Theme, Renderer>
    for VerticalSlider<'a, T, Message, Theme>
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
        if style.is_hidden() {
            return IssHidden::new().into();
        }
        let (_, h, _) = resolve_box_lengths(&style);
        if let Some(IssLength::Px(w)) = style.effective_width() {
            self = self.width(w.max(4.0));
        }
        if style.effective_height().is_some() {
            self = self.height(h);
        }

        if is_static_control_style(&style, &state) {
            let snap = SliderStaticSnap::from_style(&style);
            if let StyleRef::Static(compiled) = &style {
                let tw_style = TwStyle(compiled);
                self = self.style(move |_theme: &Theme, status| {
                    if crate::selector_ctx::has_active_inherited_ops() {
                        let owned = tw_style.to_style();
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
