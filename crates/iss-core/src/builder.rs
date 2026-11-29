//! Typed Rust builder surface directly over the single [`IssStyle`] / [`StateStyle`] IR.
//!
//! Produces the exact same `IssStyle` values as `parse_classes(...)` and `tw!(...)`,
//! guaranteeing 100% behavioral and visual equivalence with full rust-analyzer autocomplete
//! and zero runtime string parsing.

use crate::color::IssColor;
use crate::parser::apply_glass_preset;
use crate::style::{
    AlignItems, FlexDirection, FontFamily, FontWeight, IssLength, IssStyle, JustifyContent,
    LineHeight, Overflow, ShadowPreset, StateStyle, TextAlign,
};

/// Tailwind spacing/sizing unit (`1 = 4px`), supporting integer and fractional literals
/// (e.g. `.p(4)` -> `16px`, `.px(2.5)` -> `10px`).
pub trait TwUnit: Copy {
    fn to_px(self) -> f32;
}

impl TwUnit for i32 {
    #[inline]
    fn to_px(self) -> f32 {
        (self as f32) * 4.0
    }
}

impl TwUnit for u16 {
    #[inline]
    fn to_px(self) -> f32 {
        f32::from(self) * 4.0
    }
}

impl TwUnit for u32 {
    #[inline]
    fn to_px(self) -> f32 {
        (self as f32) * 4.0
    }
}

impl TwUnit for usize {
    #[inline]
    fn to_px(self) -> f32 {
        (self as f32) * 4.0
    }
}

impl TwUnit for f32 {
    #[inline]
    fn to_px(self) -> f32 {
        self * 4.0
    }
}

impl TwUnit for f64 {
    #[inline]
    fn to_px(self) -> f32 {
        (self as f32) * 4.0
    }
}

/// Exact pixel value (e.g. `.w_px(180)` or `.border_w(1.5)`).
pub trait Px: Copy {
    fn to_px_raw(self) -> f32;
}

impl Px for i32 {
    #[inline]
    fn to_px_raw(self) -> f32 {
        self as f32
    }
}

impl Px for u16 {
    #[inline]
    fn to_px_raw(self) -> f32 {
        f32::from(self)
    }
}

impl Px for u32 {
    #[inline]
    fn to_px_raw(self) -> f32 {
        self as f32
    }
}

impl Px for f32 {
    #[inline]
    fn to_px_raw(self) -> f32 {
        self
    }
}

impl Px for f64 {
    #[inline]
    fn to_px_raw(self) -> f32 {
        self as f32
    }
}

impl StateStyle {
    /// Creates an empty interactive state override.
    #[inline]
    pub const fn new() -> Self {
        Self::EMPTY
    }

    #[inline]
    pub const fn bg(mut self, color: IssColor) -> Self {
        self.bg = Some(color);
        self
    }

    #[inline]
    pub const fn text_color(mut self, color: IssColor) -> Self {
        self.text_color = Some(color);
        self
    }

    #[inline]
    pub const fn color(self, color: IssColor) -> Self {
        self.text_color(color)
    }

    #[inline]
    pub const fn border(mut self) -> Self {
        self.border_width = Some(1.0);
        self
    }

    #[inline]
    pub const fn border_0(mut self) -> Self {
        self.border_width = Some(0.0);
        self
    }

    #[inline]
    pub const fn border_2(mut self) -> Self {
        self.border_width = Some(2.0);
        self
    }

    #[inline]
    pub const fn border_4(mut self) -> Self {
        self.border_width = Some(4.0);
        self
    }

    #[inline]
    pub const fn border_8(mut self) -> Self {
        self.border_width = Some(8.0);
        self
    }

    #[inline]
    pub fn border_w(mut self, px: impl Px) -> Self {
        self.border_width = Some(px.to_px_raw());
        self
    }

    #[inline]
    pub const fn border_color(mut self, color: IssColor) -> Self {
        self.border_color = Some(color);
        self
    }

    #[inline]
    pub const fn rounded_none(mut self) -> Self {
        self.border_radius = Some(0.0);
        self
    }

    #[inline]
    pub const fn rounded_xs(mut self) -> Self {
        self.border_radius = Some(2.0);
        self
    }

    #[inline]
    pub const fn rounded_sm(mut self) -> Self {
        self.border_radius = Some(4.0);
        self
    }

    #[inline]
    pub const fn rounded(mut self) -> Self {
        self.border_radius = Some(6.0);
        self
    }

    #[inline]
    pub const fn rounded_md(mut self) -> Self {
        self.border_radius = Some(6.0);
        self
    }

    #[inline]
    pub const fn rounded_lg(mut self) -> Self {
        self.border_radius = Some(8.0);
        self
    }

    #[inline]
    pub const fn rounded_xl(mut self) -> Self {
        self.border_radius = Some(12.0);
        self
    }

    #[inline]
    pub const fn rounded_2xl(mut self) -> Self {
        self.border_radius = Some(16.0);
        self
    }

    #[inline]
    pub const fn rounded_3xl(mut self) -> Self {
        self.border_radius = Some(24.0);
        self
    }

    #[inline]
    pub const fn rounded_full(mut self) -> Self {
        self.border_radius = Some(9999.0);
        self
    }

    #[inline]
    pub fn rounded_px(mut self, px: impl Px) -> Self {
        self.border_radius = Some(px.to_px_raw());
        self
    }

    #[inline]
    pub const fn shadow_none(mut self) -> Self {
        self.shadow = Some(ShadowPreset::None);
        self
    }

    #[inline]
    pub const fn shadow_xs(mut self) -> Self {
        self.shadow = Some(ShadowPreset::Xs);
        self
    }

    #[inline]
    pub const fn shadow_sm(mut self) -> Self {
        self.shadow = Some(ShadowPreset::Sm);
        self
    }

    #[inline]
    pub const fn shadow_md(mut self) -> Self {
        self.shadow = Some(ShadowPreset::Md);
        self
    }

    #[inline]
    pub const fn shadow_lg(mut self) -> Self {
        self.shadow = Some(ShadowPreset::Lg);
        self
    }

    #[inline]
    pub const fn shadow_xl(mut self) -> Self {
        self.shadow = Some(ShadowPreset::Xl);
        self
    }

    #[inline]
    pub const fn ring(mut self) -> Self {
        self.ring_width = Some(1.0);
        self
    }

    #[inline]
    pub const fn ring_0(mut self) -> Self {
        self.ring_width = Some(0.0);
        self
    }

    #[inline]
    pub const fn ring_1(mut self) -> Self {
        self.ring_width = Some(1.0);
        self
    }

    #[inline]
    pub const fn ring_2(mut self) -> Self {
        self.ring_width = Some(2.0);
        self
    }

    #[inline]
    pub const fn ring_4(mut self) -> Self {
        self.ring_width = Some(4.0);
        self
    }

    #[inline]
    pub fn ring_w(mut self, px: impl Px) -> Self {
        self.ring_width = Some(px.to_px_raw());
        self
    }

    #[inline]
    pub const fn ring_color(mut self, color: IssColor) -> Self {
        self.ring_color = Some(color);
        self
    }

    /// Sets opacity using Tailwind's `0..=100` integer percentage scale (e.g. `.opacity(50)`).
    #[inline]
    pub fn opacity(mut self, pct: u8) -> Self {
        self.opacity = Some((f32::from(pct.min(100))) / 100.0);
        self
    }

    #[inline]
    pub fn opacity_f32(mut self, alpha: f32) -> Self {
        self.opacity = Some(alpha.clamp(0.0, 1.0));
        self
    }
}

impl IssStyle {
    /// Creates an empty [`IssStyle`] ready for typed fluent composition.
    #[inline]
    pub const fn new() -> Self {
        Self::EMPTY
    }

    // --- Spacing: Padding ---

    #[inline]
    pub fn p(mut self, units: impl TwUnit) -> Self {
        let px = units.to_px();
        self.pad_top = Some(px);
        self.pad_right = Some(px);
        self.pad_bottom = Some(px);
        self.pad_left = Some(px);
        self
    }

    #[inline]
    pub fn p_px(mut self, px: impl Px) -> Self {
        let v = px.to_px_raw();
        self.pad_top = Some(v);
        self.pad_right = Some(v);
        self.pad_bottom = Some(v);
        self.pad_left = Some(v);
        self
    }

    #[inline]
    pub fn px(mut self, units: impl TwUnit) -> Self {
        let px = units.to_px();
        self.pad_left = Some(px);
        self.pad_right = Some(px);
        self
    }

    #[inline]
    pub fn px_px(mut self, px: impl Px) -> Self {
        let v = px.to_px_raw();
        self.pad_left = Some(v);
        self.pad_right = Some(v);
        self
    }

    #[inline]
    pub fn py(mut self, units: impl TwUnit) -> Self {
        let px = units.to_px();
        self.pad_top = Some(px);
        self.pad_bottom = Some(px);
        self
    }

    #[inline]
    pub fn py_px(mut self, px: impl Px) -> Self {
        let v = px.to_px_raw();
        self.pad_top = Some(v);
        self.pad_bottom = Some(v);
        self
    }

    #[inline]
    pub fn pt(mut self, units: impl TwUnit) -> Self {
        self.pad_top = Some(units.to_px());
        self
    }

    #[inline]
    pub fn pt_px(mut self, px: impl Px) -> Self {
        self.pad_top = Some(px.to_px_raw());
        self
    }

    #[inline]
    pub fn pr(mut self, units: impl TwUnit) -> Self {
        self.pad_right = Some(units.to_px());
        self
    }

    #[inline]
    pub fn pr_px(mut self, px: impl Px) -> Self {
        self.pad_right = Some(px.to_px_raw());
        self
    }

    #[inline]
    pub fn pb(mut self, units: impl TwUnit) -> Self {
        self.pad_bottom = Some(units.to_px());
        self
    }

    #[inline]
    pub fn pb_px(mut self, px: impl Px) -> Self {
        self.pad_bottom = Some(px.to_px_raw());
        self
    }

    #[inline]
    pub fn pl(mut self, units: impl TwUnit) -> Self {
        self.pad_left = Some(units.to_px());
        self
    }

    #[inline]
    pub fn pl_px(mut self, px: impl Px) -> Self {
        self.pad_left = Some(px.to_px_raw());
        self
    }

    // --- Spacing: Margin ---

    #[inline]
    pub fn m(mut self, units: impl TwUnit) -> Self {
        let px = units.to_px();
        self.margin_top = Some(px);
        self.margin_right = Some(px);
        self.margin_bottom = Some(px);
        self.margin_left = Some(px);
        self.margin_x_auto = false;
        self
    }

    #[inline]
    pub fn m_px(mut self, px: impl Px) -> Self {
        let v = px.to_px_raw();
        self.margin_top = Some(v);
        self.margin_right = Some(v);
        self.margin_bottom = Some(v);
        self.margin_left = Some(v);
        self.margin_x_auto = false;
        self
    }

    #[inline]
    pub fn mx(mut self, units: impl TwUnit) -> Self {
        let px = units.to_px();
        self.margin_left = Some(px);
        self.margin_right = Some(px);
        self.margin_x_auto = false;
        self
    }

    #[inline]
    pub fn mx_px(mut self, px: impl Px) -> Self {
        let v = px.to_px_raw();
        self.margin_left = Some(v);
        self.margin_right = Some(v);
        self.margin_x_auto = false;
        self
    }

    #[inline]
    pub const fn mx_auto(mut self) -> Self {
        self.margin_x_auto = true;
        self.margin_left = None;
        self.margin_right = None;
        self
    }

    #[inline]
    pub fn my(mut self, units: impl TwUnit) -> Self {
        let px = units.to_px();
        self.margin_top = Some(px);
        self.margin_bottom = Some(px);
        self
    }

    #[inline]
    pub fn my_px(mut self, px: impl Px) -> Self {
        let v = px.to_px_raw();
        self.margin_top = Some(v);
        self.margin_bottom = Some(v);
        self
    }

    #[inline]
    pub fn mt(mut self, units: impl TwUnit) -> Self {
        self.margin_top = Some(units.to_px());
        self
    }

    #[inline]
    pub fn mt_px(mut self, px: impl Px) -> Self {
        self.margin_top = Some(px.to_px_raw());
        self
    }

    #[inline]
    pub fn mr(mut self, units: impl TwUnit) -> Self {
        self.margin_right = Some(units.to_px());
        self.margin_x_auto = false;
        self
    }

    #[inline]
    pub fn mr_px(mut self, px: impl Px) -> Self {
        self.margin_right = Some(px.to_px_raw());
        self.margin_x_auto = false;
        self
    }

    #[inline]
    pub fn mb(mut self, units: impl TwUnit) -> Self {
        self.margin_bottom = Some(units.to_px());
        self
    }

    #[inline]
    pub fn mb_px(mut self, px: impl Px) -> Self {
        self.margin_bottom = Some(px.to_px_raw());
        self
    }

    #[inline]
    pub fn ml(mut self, units: impl TwUnit) -> Self {
        self.margin_left = Some(units.to_px());
        self.margin_x_auto = false;
        self
    }

    #[inline]
    pub fn ml_px(mut self, px: impl Px) -> Self {
        self.margin_left = Some(px.to_px_raw());
        self.margin_x_auto = false;
        self
    }

    // --- Spacing: Gap ---

    #[inline]
    pub fn gap(mut self, units: impl TwUnit) -> Self {
        let px = units.to_px();
        self.gap_x = Some(px);
        self.gap_y = Some(px);
        self
    }

    #[inline]
    pub fn gap_px(mut self, px: impl Px) -> Self {
        let v = px.to_px_raw();
        self.gap_x = Some(v);
        self.gap_y = Some(v);
        self
    }

    #[inline]
    pub fn gap_x(mut self, units: impl TwUnit) -> Self {
        self.gap_x = Some(units.to_px());
        self
    }

    #[inline]
    pub fn gap_x_px(mut self, px: impl Px) -> Self {
        self.gap_x = Some(px.to_px_raw());
        self
    }

    #[inline]
    pub fn gap_y(mut self, units: impl TwUnit) -> Self {
        self.gap_y = Some(units.to_px());
        self
    }

    #[inline]
    pub fn gap_y_px(mut self, px: impl Px) -> Self {
        self.gap_y = Some(px.to_px_raw());
        self
    }

    // --- Sizing ---

    #[inline]
    pub fn w(mut self, units: impl TwUnit) -> Self {
        self.width = Some(IssLength::Px(units.to_px()));
        self
    }

    #[inline]
    pub fn w_px(mut self, px: impl Px) -> Self {
        self.width = Some(IssLength::Px(px.to_px_raw()));
        self
    }

    #[inline]
    pub const fn w_full(mut self) -> Self {
        self.width = Some(IssLength::Full);
        self
    }

    #[inline]
    pub const fn w_auto(mut self) -> Self {
        self.width = Some(IssLength::Auto);
        self
    }

    #[inline]
    pub const fn w_frac(mut self, num: u16, den: u16) -> Self {
        self.width = Some(IssLength::Fraction(num, den));
        self
    }

    #[inline]
    pub const fn w_half(self) -> Self {
        self.w_frac(1, 2)
    }

    #[inline]
    pub const fn w_third(self) -> Self {
        self.w_frac(1, 3)
    }

    #[inline]
    pub const fn w_two_thirds(self) -> Self {
        self.w_frac(2, 3)
    }

    #[inline]
    pub const fn w_quarter(self) -> Self {
        self.w_frac(1, 4)
    }

    #[inline]
    pub const fn w_three_quarters(self) -> Self {
        self.w_frac(3, 4)
    }

    #[inline]
    pub fn h(mut self, units: impl TwUnit) -> Self {
        self.height = Some(IssLength::Px(units.to_px()));
        self
    }

    #[inline]
    pub fn h_px(mut self, px: impl Px) -> Self {
        self.height = Some(IssLength::Px(px.to_px_raw()));
        self
    }

    #[inline]
    pub const fn h_full(mut self) -> Self {
        self.height = Some(IssLength::Full);
        self
    }

    #[inline]
    pub const fn h_auto(mut self) -> Self {
        self.height = Some(IssLength::Auto);
        self
    }

    #[inline]
    pub const fn h_frac(mut self, num: u16, den: u16) -> Self {
        self.height = Some(IssLength::Fraction(num, den));
        self
    }

    #[inline]
    pub fn size(mut self, units: impl TwUnit) -> Self {
        let len = IssLength::Px(units.to_px());
        self.width = Some(len);
        self.height = Some(len);
        self
    }

    #[inline]
    pub fn size_px(mut self, px: impl Px) -> Self {
        let len = IssLength::Px(px.to_px_raw());
        self.width = Some(len);
        self.height = Some(len);
        self
    }

    #[inline]
    pub fn min_w(mut self, units: impl TwUnit) -> Self {
        self.min_width = Some(IssLength::Px(units.to_px()));
        self
    }

    #[inline]
    pub fn min_w_px(mut self, px: impl Px) -> Self {
        self.min_width = Some(IssLength::Px(px.to_px_raw()));
        self
    }

    #[inline]
    pub const fn min_w_full(mut self) -> Self {
        self.min_width = Some(IssLength::Full);
        self
    }

    #[inline]
    pub fn max_w(mut self, units: impl TwUnit) -> Self {
        self.max_width = Some(IssLength::Px(units.to_px()));
        self
    }

    #[inline]
    pub fn max_w_px(mut self, px: impl Px) -> Self {
        self.max_width = Some(IssLength::Px(px.to_px_raw()));
        self
    }

    #[inline]
    pub const fn max_w_full(mut self) -> Self {
        self.max_width = Some(IssLength::Full);
        self
    }

    #[inline]
    pub const fn max_w_none(mut self) -> Self {
        self.max_width = Some(IssLength::Auto);
        self
    }

    #[inline]
    pub fn min_h(mut self, units: impl TwUnit) -> Self {
        self.min_height = Some(IssLength::Px(units.to_px()));
        self
    }

    #[inline]
    pub fn min_h_px(mut self, px: impl Px) -> Self {
        self.min_height = Some(IssLength::Px(px.to_px_raw()));
        self
    }

    #[inline]
    pub const fn min_h_full(mut self) -> Self {
        self.min_height = Some(IssLength::Full);
        self
    }

    #[inline]
    pub fn max_h(mut self, units: impl TwUnit) -> Self {
        self.max_height = Some(IssLength::Px(units.to_px()));
        self
    }

    #[inline]
    pub fn max_h_px(mut self, px: impl Px) -> Self {
        self.max_height = Some(IssLength::Px(px.to_px_raw()));
        self
    }

    #[inline]
    pub const fn max_h_full(mut self) -> Self {
        self.max_height = Some(IssLength::Full);
        self
    }

    #[inline]
    pub const fn max_h_none(mut self) -> Self {
        self.max_height = Some(IssLength::Auto);
        self
    }

    // --- Flexbox & Alignment ---

    #[inline]
    pub const fn flex(mut self) -> Self {
        self.display_flex = true;
        self
    }

    #[inline]
    pub const fn flex_row(mut self) -> Self {
        self.display_flex = true;
        self.flex_direction = Some(FlexDirection::Row);
        self
    }

    #[inline]
    pub const fn flex_col(mut self) -> Self {
        self.display_flex = true;
        self.flex_direction = Some(FlexDirection::Col);
        self
    }

    #[inline]
    pub const fn items_start(mut self) -> Self {
        self.align_items = Some(AlignItems::Start);
        self
    }

    #[inline]
    pub const fn items_center(mut self) -> Self {
        self.align_items = Some(AlignItems::Center);
        self
    }

    #[inline]
    pub const fn items_end(mut self) -> Self {
        self.align_items = Some(AlignItems::End);
        self
    }

    #[inline]
    pub const fn justify_start(mut self) -> Self {
        self.justify_content = Some(JustifyContent::Start);
        self
    }

    #[inline]
    pub const fn justify_center(mut self) -> Self {
        self.justify_content = Some(JustifyContent::Center);
        self
    }

    #[inline]
    pub const fn justify_end(mut self) -> Self {
        self.justify_content = Some(JustifyContent::End);
        self
    }

    #[inline]
    pub const fn justify_between(mut self) -> Self {
        self.justify_content = Some(JustifyContent::Between);
        self
    }

    #[inline]
    pub const fn grow(mut self) -> Self {
        self.flex_grow = true;
        self
    }

    #[inline]
    pub const fn flex_1(mut self) -> Self {
        self.flex_grow = true;
        self
    }

    #[inline]
    pub const fn shrink_0(mut self) -> Self {
        self.flex_shrink_zero = true;
        self
    }

    // --- Grid ---

    #[inline]
    pub const fn grid(mut self) -> Self {
        self.display_grid = true;
        self
    }

    #[inline]
    pub const fn grid_cols(mut self, cols: u8) -> Self {
        self.display_grid = true;
        self.grid_cols = Some(cols);
        self
    }

    // --- Overflow & Clipping ---

    #[inline]
    pub const fn overflow_hidden(mut self) -> Self {
        self.overflow_x = Some(Overflow::Hidden);
        self.overflow_y = Some(Overflow::Hidden);
        self
    }

    #[inline]
    pub const fn overflow_visible(mut self) -> Self {
        self.overflow_x = Some(Overflow::Visible);
        self.overflow_y = Some(Overflow::Visible);
        self
    }

    #[inline]
    pub const fn overflow_auto(mut self) -> Self {
        self.overflow_x = Some(Overflow::Auto);
        self.overflow_y = Some(Overflow::Auto);
        self
    }

    #[inline]
    pub const fn overflow_x_auto(mut self) -> Self {
        self.overflow_x = Some(Overflow::Auto);
        self
    }

    #[inline]
    pub const fn overflow_y_auto(mut self) -> Self {
        self.overflow_y = Some(Overflow::Auto);
        self
    }

    #[inline]
    pub const fn overflow_x_hidden(mut self) -> Self {
        self.overflow_x = Some(Overflow::Hidden);
        self
    }

    #[inline]
    pub const fn overflow_y_hidden(mut self) -> Self {
        self.overflow_y = Some(Overflow::Hidden);
        self
    }

    // --- Backgrounds, Colors & Opacity ---

    #[inline]
    pub const fn bg(mut self, color: IssColor) -> Self {
        self.bg = Some(color);
        self
    }

    /// Sets opacity using Tailwind's `0..=100` integer percentage scale (e.g. `.opacity(50)`).
    #[inline]
    pub fn opacity(mut self, pct: u8) -> Self {
        self.opacity = Some((f32::from(pct.min(100))) / 100.0);
        self
    }

    #[inline]
    pub fn opacity_f32(mut self, alpha: f32) -> Self {
        self.opacity = Some(alpha.clamp(0.0, 1.0));
        self
    }

    // --- Borders & Radius ---

    #[inline]
    pub const fn border(mut self) -> Self {
        self.border_width = Some(1.0);
        self
    }

    #[inline]
    pub const fn border_0(mut self) -> Self {
        self.border_width = Some(0.0);
        self
    }

    #[inline]
    pub const fn border_2(mut self) -> Self {
        self.border_width = Some(2.0);
        self
    }

    #[inline]
    pub const fn border_4(mut self) -> Self {
        self.border_width = Some(4.0);
        self
    }

    #[inline]
    pub const fn border_8(mut self) -> Self {
        self.border_width = Some(8.0);
        self
    }

    #[inline]
    pub fn border_w(mut self, px: impl Px) -> Self {
        self.border_width = Some(px.to_px_raw());
        self
    }

    #[inline]
    pub const fn border_color(mut self, color: IssColor) -> Self {
        self.border_color = Some(color);
        self
    }

    #[inline]
    pub const fn rounded_none(mut self) -> Self {
        self.border_radius = Some(0.0);
        self
    }

    #[inline]
    pub const fn rounded_xs(mut self) -> Self {
        self.border_radius = Some(2.0);
        self
    }

    #[inline]
    pub const fn rounded_sm(mut self) -> Self {
        self.border_radius = Some(4.0);
        self
    }

    #[inline]
    pub const fn rounded(mut self) -> Self {
        self.border_radius = Some(6.0);
        self
    }

    #[inline]
    pub const fn rounded_md(mut self) -> Self {
        self.border_radius = Some(6.0);
        self
    }

    #[inline]
    pub const fn rounded_lg(mut self) -> Self {
        self.border_radius = Some(8.0);
        self
    }

    #[inline]
    pub const fn rounded_xl(mut self) -> Self {
        self.border_radius = Some(12.0);
        self
    }

    #[inline]
    pub const fn rounded_2xl(mut self) -> Self {
        self.border_radius = Some(16.0);
        self
    }

    #[inline]
    pub const fn rounded_3xl(mut self) -> Self {
        self.border_radius = Some(24.0);
        self
    }

    #[inline]
    pub const fn rounded_full(mut self) -> Self {
        self.border_radius = Some(9999.0);
        self
    }

    #[inline]
    pub fn rounded_px(mut self, px: impl Px) -> Self {
        self.border_radius = Some(px.to_px_raw());
        self
    }

    // --- Rings & Dividers ---

    #[inline]
    pub const fn ring(mut self) -> Self {
        self.ring_width = Some(1.0);
        self
    }

    #[inline]
    pub const fn ring_0(mut self) -> Self {
        self.ring_width = Some(0.0);
        self
    }

    #[inline]
    pub const fn ring_1(mut self) -> Self {
        self.ring_width = Some(1.0);
        self
    }

    #[inline]
    pub const fn ring_2(mut self) -> Self {
        self.ring_width = Some(2.0);
        self
    }

    #[inline]
    pub const fn ring_4(mut self) -> Self {
        self.ring_width = Some(4.0);
        self
    }

    #[inline]
    pub fn ring_w(mut self, px: impl Px) -> Self {
        self.ring_width = Some(px.to_px_raw());
        self
    }

    #[inline]
    pub const fn ring_color(mut self, color: IssColor) -> Self {
        self.ring_color = Some(color);
        self
    }

    #[inline]
    pub const fn divide_y(mut self) -> Self {
        self.divide_y = Some(1.0);
        self
    }

    #[inline]
    pub const fn divide_y_0(mut self) -> Self {
        self.divide_y = Some(0.0);
        self
    }

    #[inline]
    pub const fn divide_y_2(mut self) -> Self {
        self.divide_y = Some(2.0);
        self
    }

    #[inline]
    pub const fn divide_y_4(mut self) -> Self {
        self.divide_y = Some(4.0);
        self
    }

    #[inline]
    pub fn divide_y_w(mut self, px: impl Px) -> Self {
        self.divide_y = Some(px.to_px_raw());
        self
    }

    #[inline]
    pub const fn divide_x(mut self) -> Self {
        self.divide_x = Some(1.0);
        self
    }

    #[inline]
    pub const fn divide_x_0(mut self) -> Self {
        self.divide_x = Some(0.0);
        self
    }

    #[inline]
    pub const fn divide_x_2(mut self) -> Self {
        self.divide_x = Some(2.0);
        self
    }

    #[inline]
    pub const fn divide_x_4(mut self) -> Self {
        self.divide_x = Some(4.0);
        self
    }

    #[inline]
    pub fn divide_x_w(mut self, px: impl Px) -> Self {
        self.divide_x = Some(px.to_px_raw());
        self
    }

    #[inline]
    pub const fn divide_color(mut self, color: IssColor) -> Self {
        self.divide_color = Some(color);
        self
    }

    // --- Typography ---

    #[inline]
    pub const fn text_xs(mut self) -> Self {
        self.font_size = Some(12.0);
        self.paired_line_height = Some(16.0);
        self
    }

    #[inline]
    pub const fn text_sm(mut self) -> Self {
        self.font_size = Some(14.0);
        self.paired_line_height = Some(20.0);
        self
    }

    #[inline]
    pub const fn text_base(mut self) -> Self {
        self.font_size = Some(16.0);
        self.paired_line_height = Some(24.0);
        self
    }

    #[inline]
    pub const fn text_lg(mut self) -> Self {
        self.font_size = Some(18.0);
        self.paired_line_height = Some(28.0);
        self
    }

    #[inline]
    pub const fn text_xl(mut self) -> Self {
        self.font_size = Some(20.0);
        self.paired_line_height = Some(28.0);
        self
    }

    #[inline]
    pub const fn text_2xl(mut self) -> Self {
        self.font_size = Some(24.0);
        self.paired_line_height = Some(32.0);
        self
    }

    #[inline]
    pub const fn text_3xl(mut self) -> Self {
        self.font_size = Some(30.0);
        self.paired_line_height = Some(36.0);
        self
    }

    #[inline]
    pub fn text_px(mut self, px: impl Px) -> Self {
        self.font_size = Some(px.to_px_raw());
        self.paired_line_height = None;
        self
    }

    #[inline]
    pub const fn leading_none(mut self) -> Self {
        self.line_height = Some(LineHeight::Relative(1.0));
        self
    }

    #[inline]
    pub const fn leading_tight(mut self) -> Self {
        self.line_height = Some(LineHeight::Relative(1.25));
        self
    }

    #[inline]
    pub const fn leading_snug(mut self) -> Self {
        self.line_height = Some(LineHeight::Relative(1.375));
        self
    }

    #[inline]
    pub const fn leading_normal(mut self) -> Self {
        self.line_height = Some(LineHeight::Relative(1.5));
        self
    }

    #[inline]
    pub const fn leading_relaxed(mut self) -> Self {
        self.line_height = Some(LineHeight::Relative(1.625));
        self
    }

    #[inline]
    pub const fn leading_loose(mut self) -> Self {
        self.line_height = Some(LineHeight::Relative(2.0));
        self
    }

    #[inline]
    pub fn leading(mut self, units: impl TwUnit) -> Self {
        self.line_height = Some(LineHeight::Absolute(units.to_px()));
        self
    }

    #[inline]
    pub fn leading_px(mut self, px: impl Px) -> Self {
        self.line_height = Some(LineHeight::Absolute(px.to_px_raw()));
        self
    }

    #[inline]
    pub const fn leading_rel(mut self, factor: f32) -> Self {
        self.line_height = Some(LineHeight::Relative(factor));
        self
    }

    #[inline]
    pub const fn text_color(mut self, color: IssColor) -> Self {
        self.text_color = Some(color);
        self
    }

    #[inline]
    pub const fn color(self, color: IssColor) -> Self {
        self.text_color(color)
    }

    #[inline]
    pub const fn font_normal(mut self) -> Self {
        self.font_weight = Some(FontWeight::Normal);
        self
    }

    #[inline]
    pub const fn font_medium(mut self) -> Self {
        self.font_weight = Some(FontWeight::Medium);
        self
    }

    #[inline]
    pub const fn font_semibold(mut self) -> Self {
        self.font_weight = Some(FontWeight::Semibold);
        self
    }

    #[inline]
    pub const fn font_bold(mut self) -> Self {
        self.font_weight = Some(FontWeight::Bold);
        self
    }

    #[inline]
    pub const fn font_sans(mut self) -> Self {
        self.font_family = Some(FontFamily::Sans);
        self
    }

    #[inline]
    pub const fn font_mono(mut self) -> Self {
        self.font_family = Some(FontFamily::Mono);
        self
    }

    #[inline]
    pub const fn text_left(mut self) -> Self {
        self.text_align = Some(TextAlign::Left);
        self
    }

    #[inline]
    pub const fn text_center(mut self) -> Self {
        self.text_align = Some(TextAlign::Center);
        self
    }

    #[inline]
    pub const fn text_right(mut self) -> Self {
        self.text_align = Some(TextAlign::Right);
        self
    }

    #[inline]
    pub const fn whitespace_nowrap(mut self) -> Self {
        self.whitespace_nowrap = true;
        self
    }

    #[inline]
    pub const fn truncate(mut self) -> Self {
        self.truncate = true;
        self.whitespace_nowrap = true;
        self
    }

    // --- Shadows ---

    #[inline]
    pub const fn shadow_none(mut self) -> Self {
        self.shadow = Some(ShadowPreset::None);
        self
    }

    #[inline]
    pub const fn shadow_xs(mut self) -> Self {
        self.shadow = Some(ShadowPreset::Xs);
        self
    }

    #[inline]
    pub const fn shadow_sm(mut self) -> Self {
        self.shadow = Some(ShadowPreset::Sm);
        self
    }

    #[inline]
    pub const fn shadow_md(mut self) -> Self {
        self.shadow = Some(ShadowPreset::Md);
        self
    }

    #[inline]
    pub const fn shadow_lg(mut self) -> Self {
        self.shadow = Some(ShadowPreset::Lg);
        self
    }

    #[inline]
    pub const fn shadow_xl(mut self) -> Self {
        self.shadow = Some(ShadowPreset::Xl);
        self
    }

    // --- Interactive States ---

    #[inline]
    pub fn hover(mut self, f: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.hover = f(self.hover);
        self
    }

    #[inline]
    pub fn active(mut self, f: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.active = f(self.active);
        self
    }

    #[inline]
    pub fn focus(mut self, f: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.focus = f(self.focus);
        self
    }

    #[inline]
    pub fn disabled(mut self, f: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.disabled = f(self.disabled);
        self
    }

    // --- ISS Desktop Glass Extensions (opt-in, `wgpu` linear-sRGB calibrated) ---

    /// ISS Desktop Extension: dark smoked outer window glass sheet (`rgba(8, 10, 18, 0.56)`).
    #[inline]
    pub fn glass_sheet_dark(mut self) -> Self {
        let _ = apply_glass_preset(&mut self, "glass-sheet-dark");
        self
    }

    /// ISS Desktop Extension: light crystal outer window glass sheet (`rgba(255, 255, 255, 0.025)`).
    #[inline]
    pub fn glass_sheet_light(mut self) -> Self {
        let _ = apply_glass_preset(&mut self, "glass-sheet-light");
        self
    }

    /// ISS Desktop Extension: neutral smoked dark-glass sidebar rail (`rgba(4, 6, 14, 0.34)`, `16px` radius).
    #[inline]
    pub fn glass_sidebar(mut self) -> Self {
        let _ = apply_glass_preset(&mut self, "glass-sidebar");
        self
    }

    /// ISS Desktop Extension: dark raised concentric glass pane (`rgba(220, 228, 255, 0.032)`, `16px` radius).
    #[inline]
    pub fn glass_pane_dark(mut self) -> Self {
        let _ = apply_glass_preset(&mut self, "glass-pane-dark");
        self
    }

    /// ISS Desktop Extension: light raised concentric glass pane (`rgba(255, 255, 255, 0.115)`, `16px` radius).
    #[inline]
    pub fn glass_pane_light(mut self) -> Self {
        let _ = apply_glass_preset(&mut self, "glass-pane-light");
        self
    }

    /// ISS Desktop Extension: dark nested frosted glass card (`rgba(220, 228, 255, 0.038)` + `1px` specular hairline).
    #[inline]
    pub fn glass_card_dark(mut self) -> Self {
        let _ = apply_glass_preset(&mut self, "glass-card-dark");
        self
    }

    /// ISS Desktop Extension: light nested frosted glass card (`rgba(255, 255, 255, 0.14)` + `1px` subtle hairline).
    #[inline]
    pub fn glass_card_light(mut self) -> Self {
        let _ = apply_glass_preset(&mut self, "glass-card-light");
        self
    }

    /// ISS Desktop Extension: dark recessed smoked-glass input with calibrated hover/focus/disabled states.
    #[inline]
    pub fn glass_input_dark(mut self) -> Self {
        let _ = apply_glass_preset(&mut self, "glass-input-dark");
        self
    }

    /// ISS Desktop Extension: light recessed frosted-white glass input with calibrated hover/focus/disabled states.
    #[inline]
    pub fn glass_input_light(mut self) -> Self {
        let _ = apply_glass_preset(&mut self, "glass-input-light");
        self
    }
}
