//! Typed Rust builder surface directly over the single [`IssStyle`] / [`StylePatch`] / [`StateStyle`] IR.
//!
//! Produces the exact same `IssStyle` values as `parse_classes(...)` and `tw!(...)`,
//! guaranteeing 100% behavioral and visual equivalence with full rust-analyzer autocomplete
//! and zero runtime string parsing.

use crate::color::IssColor;
use crate::parser::{apply_glass_preset, apply_glass_preset_patch};
use crate::style::{
    AlignContent, AlignItems, AlignSelf, AspectRatio, BoxDecorationBreak, BoxSizing, BreakEdge,
    BreakInside, Clear, Columns, Display, FlexDirection, FlexWrap, Float, FontFamily, FontWeight,
    GridAutoFlow, GridLine, GridTemplate, GridTrack, GridTrackBound, Isolation, IssLength,
    IssOffset, IssStyle, JustifyContent, JustifyItems, JustifySelf, LineHeight, ObjectFit,
    ObjectPosition, Overflow, OverscrollBehavior, Position, ShadowPreset, StateStyle, StylePatch,
    TextAlign, Visibility, ZIndex,
};

/// Tailwind spacing/sizing unit (`1 = 4px`), supporting integer and fractional literals
/// (e.g. `.p(4)` -> `16px`, `.px(2.5)` -> `10px`, `.top(-1)` -> `-4px`).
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

/// Generates per-corner border radius builder methods (`rounded_t_*`, `rounded_b_*`, etc.)
/// for a given setter helper `self.set_corners(tl, tr, br, bl)`.
macro_rules! impl_corner_radius_group {
    (
        $prefix:ident,
        $none:ident, $xs:ident, $sm:ident, $md:ident, $lg:ident,
        $xl:ident, $r2xl:ident, $r3xl:ident, $full:ident, $px:ident,
        $tl:expr, $tr:expr, $br:expr, $bl:expr
    ) => {
        #[inline]
        pub const fn $prefix(mut self) -> Self {
            self.apply_corner_mask(6.0, $tl, $tr, $br, $bl);
            self
        }
        #[inline]
        pub const fn $none(mut self) -> Self {
            self.apply_corner_mask(0.0, $tl, $tr, $br, $bl);
            self
        }
        #[inline]
        pub const fn $xs(mut self) -> Self {
            self.apply_corner_mask(2.0, $tl, $tr, $br, $bl);
            self
        }
        #[inline]
        pub const fn $sm(mut self) -> Self {
            self.apply_corner_mask(4.0, $tl, $tr, $br, $bl);
            self
        }
        #[inline]
        pub const fn $md(mut self) -> Self {
            self.apply_corner_mask(6.0, $tl, $tr, $br, $bl);
            self
        }
        #[inline]
        pub const fn $lg(mut self) -> Self {
            self.apply_corner_mask(8.0, $tl, $tr, $br, $bl);
            self
        }
        #[inline]
        pub const fn $xl(mut self) -> Self {
            self.apply_corner_mask(12.0, $tl, $tr, $br, $bl);
            self
        }
        #[inline]
        pub const fn $r2xl(mut self) -> Self {
            self.apply_corner_mask(16.0, $tl, $tr, $br, $bl);
            self
        }
        #[inline]
        pub const fn $r3xl(mut self) -> Self {
            self.apply_corner_mask(24.0, $tl, $tr, $br, $bl);
            self
        }
        #[inline]
        pub const fn $full(mut self) -> Self {
            self.apply_corner_mask(9999.0, $tl, $tr, $br, $bl);
            self
        }
        #[inline]
        pub fn $px(mut self, px: impl Px) -> Self {
            self.apply_corner_mask(px.to_px_raw(), $tl, $tr, $br, $bl);
            self
        }
    };
}

macro_rules! impl_all_rounded_builders {
    () => {
        impl_corner_radius_group!(
            rounded,
            rounded_none, rounded_xs, rounded_sm, rounded_md, rounded_lg,
            rounded_xl, rounded_2xl, rounded_3xl, rounded_full, rounded_px,
            true, true, true, true
        );
        impl_corner_radius_group!(
            rounded_t,
            rounded_t_none, rounded_t_xs, rounded_t_sm, rounded_t_md, rounded_t_lg,
            rounded_t_xl, rounded_t_2xl, rounded_t_3xl, rounded_t_full, rounded_t_px,
            true, true, false, false
        );
        impl_corner_radius_group!(
            rounded_r,
            rounded_r_none, rounded_r_xs, rounded_r_sm, rounded_r_md, rounded_r_lg,
            rounded_r_xl, rounded_r_2xl, rounded_r_3xl, rounded_r_full, rounded_r_px,
            false, true, true, false
        );
        impl_corner_radius_group!(
            rounded_b,
            rounded_b_none, rounded_b_xs, rounded_b_sm, rounded_b_md, rounded_b_lg,
            rounded_b_xl, rounded_b_2xl, rounded_b_3xl, rounded_b_full, rounded_b_px,
            false, false, true, true
        );
        impl_corner_radius_group!(
            rounded_l,
            rounded_l_none, rounded_l_xs, rounded_l_sm, rounded_l_md, rounded_l_lg,
            rounded_l_xl, rounded_l_2xl, rounded_l_3xl, rounded_l_full, rounded_l_px,
            true, false, false, true
        );
        impl_corner_radius_group!(
            rounded_tl,
            rounded_tl_none, rounded_tl_xs, rounded_tl_sm, rounded_tl_md, rounded_tl_lg,
            rounded_tl_xl, rounded_tl_2xl, rounded_tl_3xl, rounded_tl_full, rounded_tl_px,
            true, false, false, false
        );
        impl_corner_radius_group!(
            rounded_tr,
            rounded_tr_none, rounded_tr_xs, rounded_tr_sm, rounded_tr_md, rounded_tr_lg,
            rounded_tr_xl, rounded_tr_2xl, rounded_tr_3xl, rounded_tr_full, rounded_tr_px,
            false, true, false, false
        );
        impl_corner_radius_group!(
            rounded_br,
            rounded_br_none, rounded_br_xs, rounded_br_sm, rounded_br_md, rounded_br_lg,
            rounded_br_xl, rounded_br_2xl, rounded_br_3xl, rounded_br_full, rounded_br_px,
            false, false, true, false
        );
        impl_corner_radius_group!(
            rounded_bl,
            rounded_bl_none, rounded_bl_xs, rounded_bl_sm, rounded_bl_md, rounded_bl_lg,
            rounded_bl_xl, rounded_bl_2xl, rounded_bl_3xl, rounded_bl_full, rounded_bl_px,
            false, false, false, true
        );
    };
}

macro_rules! impl_border_side_group {
    ($base:ident, $b0:ident, $b2:ident, $b4:ident, $b8:ident, $bw:ident, $t:expr, $r:expr, $b:expr, $l:expr) => {
        #[inline]
        pub const fn $base(mut self) -> Self {
            self.apply_border_side_mask(1.0, $t, $r, $b, $l);
            self
        }
        #[inline]
        pub const fn $b0(mut self) -> Self {
            self.apply_border_side_mask(0.0, $t, $r, $b, $l);
            self
        }
        #[inline]
        pub const fn $b2(mut self) -> Self {
            self.apply_border_side_mask(2.0, $t, $r, $b, $l);
            self
        }
        #[inline]
        pub const fn $b4(mut self) -> Self {
            self.apply_border_side_mask(4.0, $t, $r, $b, $l);
            self
        }
        #[inline]
        pub const fn $b8(mut self) -> Self {
            self.apply_border_side_mask(8.0, $t, $r, $b, $l);
            self
        }
        #[inline]
        pub fn $bw(mut self, px: impl Px) -> Self {
            self.apply_border_side_mask(px.to_px_raw(), $t, $r, $b, $l);
            self
        }
    };
}

impl StateStyle {
    /// Creates an empty interactive state override.
    #[inline]
    pub const fn new() -> Self {
        Self::EMPTY
    }

    #[inline]
    const fn apply_corner_mask(&mut self, r: f32, tl: bool, tr: bool, br: bool, bl: bool) {
        let mut cur = match self.border_radius {
            Some(c) => c,
            None => [0.0; 4],
        };
        if tl { cur[0] = r; }
        if tr { cur[1] = r; }
        if br { cur[2] = r; }
        if bl { cur[3] = r; }
        self.border_radius = Some(cur);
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

    impl_all_rounded_builders!();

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

/// Shared fluent builders for both [`IssStyle`] and [`StylePatch`] so `.sm(|s| ...)`,
/// `.md(|s| ...)`, `.lg(|s| ...)`, `.xl(|s| ...)`, and `.dark(|s| ...)` expose the exact same API.
macro_rules! impl_common_style_builders {
    (
        $ty:ty,
        bool_true = $bt:expr,
        bool_false = $bf:expr,
        glass_fn = $glass_fn:path
    ) => {
        impl $ty {
            #[inline]
            const fn apply_border_side_mask(&mut self, w: f32, t: bool, r: bool, b: bool, l: bool) {
                if t { self.border_top = Some(w); }
                if r { self.border_right = Some(w); }
                if b { self.border_bottom = Some(w); }
                if l { self.border_left = Some(w); }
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
                self.margin_x_auto = $bf;
                self
            }

            #[inline]
            pub fn m_px(mut self, px: impl Px) -> Self {
                let v = px.to_px_raw();
                self.margin_top = Some(v);
                self.margin_right = Some(v);
                self.margin_bottom = Some(v);
                self.margin_left = Some(v);
                self.margin_x_auto = $bf;
                self
            }

            #[inline]
            pub fn mx(mut self, units: impl TwUnit) -> Self {
                let px = units.to_px();
                self.margin_left = Some(px);
                self.margin_right = Some(px);
                self.margin_x_auto = $bf;
                self
            }

            #[inline]
            pub fn mx_px(mut self, px: impl Px) -> Self {
                let v = px.to_px_raw();
                self.margin_left = Some(v);
                self.margin_right = Some(v);
                self.margin_x_auto = $bf;
                self
            }

            #[inline]
            pub const fn mx_auto(mut self) -> Self {
                self.margin_x_auto = $bt;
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
                self.margin_x_auto = $bf;
                self
            }

            #[inline]
            pub fn mr_px(mut self, px: impl Px) -> Self {
                self.margin_right = Some(px.to_px_raw());
                self.margin_x_auto = $bf;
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
                self.margin_x_auto = $bf;
                self
            }

            #[inline]
            pub fn ml_px(mut self, px: impl Px) -> Self {
                self.margin_left = Some(px.to_px_raw());
                self.margin_x_auto = $bf;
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

            // --- Aspect Ratio ---

            #[inline]
            pub const fn aspect_square(mut self) -> Self {
                self.aspect_ratio = Some(AspectRatio::Ratio(1.0, 1.0));
                self
            }

            #[inline]
            pub const fn aspect_video(mut self) -> Self {
                self.aspect_ratio = Some(AspectRatio::Ratio(16.0, 9.0));
                self
            }

            #[inline]
            pub const fn aspect_auto(mut self) -> Self {
                self.aspect_ratio = Some(AspectRatio::Auto);
                self
            }

            #[inline]
            pub fn aspect_ratio(mut self, w: impl Px, h: impl Px) -> Self {
                self.aspect_ratio = Some(AspectRatio::Ratio(w.to_px_raw(), h.to_px_raw()));
                self
            }

            // --- Multi-Column Layout ---

            #[inline]
            pub const fn columns(mut self, count: u16) -> Self {
                self.columns = Some(Columns::Count(if count == 0 { 1 } else { count }));
                self
            }

            #[inline]
            pub fn columns_width(mut self, px: impl Px) -> Self {
                self.columns = Some(Columns::Width(px.to_px_raw()));
                self
            }

            #[inline]
            pub const fn columns_auto(mut self) -> Self {
                self.columns = Some(Columns::Auto);
                self
            }

            #[inline]
            pub const fn columns_3xs(mut self) -> Self {
                self.columns = Some(Columns::Width(256.0));
                self
            }

            #[inline]
            pub const fn columns_2xs(mut self) -> Self {
                self.columns = Some(Columns::Width(288.0));
                self
            }

            #[inline]
            pub const fn columns_xs(mut self) -> Self {
                self.columns = Some(Columns::Width(320.0));
                self
            }

            #[inline]
            pub const fn columns_sm(mut self) -> Self {
                self.columns = Some(Columns::Width(384.0));
                self
            }

            #[inline]
            pub const fn columns_md(mut self) -> Self {
                self.columns = Some(Columns::Width(448.0));
                self
            }

            #[inline]
            pub const fn columns_lg(mut self) -> Self {
                self.columns = Some(Columns::Width(512.0));
                self
            }

            #[inline]
            pub const fn columns_xl(mut self) -> Self {
                self.columns = Some(Columns::Width(576.0));
                self
            }

            #[inline]
            pub const fn columns_2xl(mut self) -> Self {
                self.columns = Some(Columns::Width(672.0));
                self
            }

            #[inline]
            pub const fn columns_3xl(mut self) -> Self {
                self.columns = Some(Columns::Width(768.0));
                self
            }

            #[inline]
            pub const fn columns_4xl(mut self) -> Self {
                self.columns = Some(Columns::Width(896.0));
                self
            }

            #[inline]
            pub const fn columns_5xl(mut self) -> Self {
                self.columns = Some(Columns::Width(1024.0));
                self
            }

            #[inline]
            pub const fn columns_6xl(mut self) -> Self {
                self.columns = Some(Columns::Width(1152.0));
                self
            }

            #[inline]
            pub const fn columns_7xl(mut self) -> Self {
                self.columns = Some(Columns::Width(1280.0));
                self
            }

            // --- Break After / Before / Inside ---

            #[inline]
            pub const fn break_after_auto(mut self) -> Self {
                self.break_after = Some(BreakEdge::Auto);
                self
            }

            #[inline]
            pub const fn break_after_avoid(mut self) -> Self {
                self.break_after = Some(BreakEdge::Avoid);
                self
            }

            #[inline]
            pub const fn break_after_all(mut self) -> Self {
                self.break_after = Some(BreakEdge::All);
                self
            }

            #[inline]
            pub const fn break_after_avoid_page(mut self) -> Self {
                self.break_after = Some(BreakEdge::AvoidPage);
                self
            }

            #[inline]
            pub const fn break_after_page(mut self) -> Self {
                self.break_after = Some(BreakEdge::Page);
                self
            }

            #[inline]
            pub const fn break_after_left(mut self) -> Self {
                self.break_after = Some(BreakEdge::Left);
                self
            }

            #[inline]
            pub const fn break_after_right(mut self) -> Self {
                self.break_after = Some(BreakEdge::Right);
                self
            }

            #[inline]
            pub const fn break_after_column(mut self) -> Self {
                self.break_after = Some(BreakEdge::Column);
                self
            }

            #[inline]
            pub const fn break_before_auto(mut self) -> Self {
                self.break_before = Some(BreakEdge::Auto);
                self
            }

            #[inline]
            pub const fn break_before_avoid(mut self) -> Self {
                self.break_before = Some(BreakEdge::Avoid);
                self
            }

            #[inline]
            pub const fn break_before_all(mut self) -> Self {
                self.break_before = Some(BreakEdge::All);
                self
            }

            #[inline]
            pub const fn break_before_avoid_page(mut self) -> Self {
                self.break_before = Some(BreakEdge::AvoidPage);
                self
            }

            #[inline]
            pub const fn break_before_page(mut self) -> Self {
                self.break_before = Some(BreakEdge::Page);
                self
            }

            #[inline]
            pub const fn break_before_left(mut self) -> Self {
                self.break_before = Some(BreakEdge::Left);
                self
            }

            #[inline]
            pub const fn break_before_right(mut self) -> Self {
                self.break_before = Some(BreakEdge::Right);
                self
            }

            #[inline]
            pub const fn break_before_column(mut self) -> Self {
                self.break_before = Some(BreakEdge::Column);
                self
            }

            #[inline]
            pub const fn break_inside_auto(mut self) -> Self {
                self.break_inside = Some(BreakInside::Auto);
                self
            }

            #[inline]
            pub const fn break_inside_avoid(mut self) -> Self {
                self.break_inside = Some(BreakInside::Avoid);
                self
            }

            #[inline]
            pub const fn break_inside_avoid_page(mut self) -> Self {
                self.break_inside = Some(BreakInside::AvoidPage);
                self
            }

            #[inline]
            pub const fn break_inside_avoid_column(mut self) -> Self {
                self.break_inside = Some(BreakInside::AvoidColumn);
                self
            }

            // --- Box Decoration Break ---

            #[inline]
            pub const fn box_decoration_clone(mut self) -> Self {
                self.box_decoration_break = Some(BoxDecorationBreak::Clone);
                self
            }

            #[inline]
            pub const fn box_decoration_slice(mut self) -> Self {
                self.box_decoration_break = Some(BoxDecorationBreak::Slice);
                self
            }

            // --- Box Sizing ---

            #[inline]
            pub const fn box_border(mut self) -> Self {
                self.box_sizing = Some(BoxSizing::Border);
                self
            }

            #[inline]
            pub const fn box_content(mut self) -> Self {
                self.box_sizing = Some(BoxSizing::Content);
                self
            }

            // --- Display ---

            #[inline]
            pub const fn block(mut self) -> Self {
                self.display = Some(Display::Block);
                self.display_flex = $bf;
                self.display_grid = $bf;
                self
            }

            #[inline]
            pub const fn inline_block(mut self) -> Self {
                self.display = Some(Display::InlineBlock);
                self.display_flex = $bf;
                self.display_grid = $bf;
                self
            }

            #[inline]
            pub const fn inline(mut self) -> Self {
                self.display = Some(Display::Inline);
                self.display_flex = $bf;
                self.display_grid = $bf;
                self
            }

            #[inline]
            pub const fn inline_flex(mut self) -> Self {
                self.display = Some(Display::InlineFlex);
                self.display_flex = $bt;
                self.display_grid = $bf;
                self
            }

            #[inline]
            pub const fn inline_grid(mut self) -> Self {
                self.display = Some(Display::InlineGrid);
                self.display_flex = $bf;
                self.display_grid = $bt;
                self
            }

            #[inline]
            pub const fn contents(mut self) -> Self {
                self.display = Some(Display::Contents);
                self.display_flex = $bf;
                self.display_grid = $bf;
                self
            }

            #[inline]
            pub const fn hidden(mut self) -> Self {
                self.display = Some(Display::None);
                self.display_flex = $bf;
                self.display_grid = $bf;
                self
            }

            // --- Visibility ---

            #[inline]
            pub const fn visible(mut self) -> Self {
                self.visibility = Some(Visibility::Visible);
                self
            }

            #[inline]
            pub const fn invisible(mut self) -> Self {
                self.visibility = Some(Visibility::Hidden);
                self
            }

            #[inline]
            pub const fn collapse(mut self) -> Self {
                self.visibility = Some(Visibility::Collapse);
                self
            }

            // --- Float & Clear ---

            #[inline]
            pub const fn float_none(mut self) -> Self {
                self.float = Some(Float::None);
                self
            }

            #[inline]
            pub const fn float_left(mut self) -> Self {
                self.float = Some(Float::Left);
                self
            }

            #[inline]
            pub const fn float_right(mut self) -> Self {
                self.float = Some(Float::Right);
                self
            }

            #[inline]
            pub const fn float_start(mut self) -> Self {
                self.float = Some(Float::Start);
                self
            }

            #[inline]
            pub const fn float_end(mut self) -> Self {
                self.float = Some(Float::End);
                self
            }

            #[inline]
            pub const fn clear_none(mut self) -> Self {
                self.clear = Some(Clear::None);
                self
            }

            #[inline]
            pub const fn clear_left(mut self) -> Self {
                self.clear = Some(Clear::Left);
                self
            }

            #[inline]
            pub const fn clear_right(mut self) -> Self {
                self.clear = Some(Clear::Right);
                self
            }

            #[inline]
            pub const fn clear_both(mut self) -> Self {
                self.clear = Some(Clear::Both);
                self
            }

            #[inline]
            pub const fn clear_start(mut self) -> Self {
                self.clear = Some(Clear::Start);
                self
            }

            #[inline]
            pub const fn clear_end(mut self) -> Self {
                self.clear = Some(Clear::End);
                self
            }

            // --- Isolation ---

            #[inline]
            pub const fn isolate(mut self) -> Self {
                self.isolation = Some(Isolation::Isolate);
                self
            }

            #[inline]
            pub const fn isolation_auto(mut self) -> Self {
                self.isolation = Some(Isolation::Auto);
                self
            }

            // --- Object Fit & Object Position ---

            #[inline]
            pub const fn object_contain(mut self) -> Self {
                self.object_fit = Some(ObjectFit::Contain);
                self
            }

            #[inline]
            pub const fn object_cover(mut self) -> Self {
                self.object_fit = Some(ObjectFit::Cover);
                self
            }

            #[inline]
            pub const fn object_fill(mut self) -> Self {
                self.object_fit = Some(ObjectFit::Fill);
                self
            }

            #[inline]
            pub const fn object_none(mut self) -> Self {
                self.object_fit = Some(ObjectFit::None);
                self
            }

            #[inline]
            pub const fn object_scale_down(mut self) -> Self {
                self.object_fit = Some(ObjectFit::ScaleDown);
                self
            }

            #[inline]
            pub const fn object_center(mut self) -> Self {
                self.object_position = Some(ObjectPosition::Center);
                self
            }

            #[inline]
            pub const fn object_top(mut self) -> Self {
                self.object_position = Some(ObjectPosition::Top);
                self
            }

            #[inline]
            pub const fn object_bottom(mut self) -> Self {
                self.object_position = Some(ObjectPosition::Bottom);
                self
            }

            #[inline]
            pub const fn object_left(mut self) -> Self {
                self.object_position = Some(ObjectPosition::Left);
                self
            }

            #[inline]
            pub const fn object_right(mut self) -> Self {
                self.object_position = Some(ObjectPosition::Right);
                self
            }

            #[inline]
            pub const fn object_top_left(mut self) -> Self {
                self.object_position = Some(ObjectPosition::TopLeft);
                self
            }

            #[inline]
            pub const fn object_left_top(self) -> Self {
                self.object_top_left()
            }

            #[inline]
            pub const fn object_top_right(mut self) -> Self {
                self.object_position = Some(ObjectPosition::TopRight);
                self
            }

            #[inline]
            pub const fn object_right_top(self) -> Self {
                self.object_top_right()
            }

            #[inline]
            pub const fn object_bottom_left(mut self) -> Self {
                self.object_position = Some(ObjectPosition::BottomLeft);
                self
            }

            #[inline]
            pub const fn object_left_bottom(self) -> Self {
                self.object_bottom_left()
            }

            #[inline]
            pub const fn object_bottom_right(mut self) -> Self {
                self.object_position = Some(ObjectPosition::BottomRight);
                self
            }

            #[inline]
            pub const fn object_right_bottom(self) -> Self {
                self.object_bottom_right()
            }

            // --- Flexbox, Ordering & Alignment ---

            #[inline]
            pub const fn flex(mut self) -> Self {
                self.display = Some(Display::Flex);
                self.display_flex = $bt;
                self.display_grid = $bf;
                self
            }

            #[inline]
            pub const fn flex_row(mut self) -> Self {
                self.display_flex = $bt;
                self.flex_direction = Some(FlexDirection::Row);
                self
            }

            #[inline]
            pub const fn flex_row_reverse(mut self) -> Self {
                self.display_flex = $bt;
                self.flex_direction = Some(FlexDirection::RowReverse);
                self
            }

            #[inline]
            pub const fn flex_col(mut self) -> Self {
                self.display_flex = $bt;
                self.flex_direction = Some(FlexDirection::Col);
                self
            }

            #[inline]
            pub const fn flex_col_reverse(mut self) -> Self {
                self.display_flex = $bt;
                self.flex_direction = Some(FlexDirection::ColReverse);
                self
            }

            #[inline]
            pub const fn flex_nowrap(mut self) -> Self {
                self.display_flex = $bt;
                self.flex_wrap = Some(FlexWrap::Nowrap);
                self
            }

            #[inline]
            pub const fn flex_wrap(mut self) -> Self {
                self.display_flex = $bt;
                self.flex_wrap = Some(FlexWrap::Wrap);
                self
            }

            #[inline]
            pub const fn flex_wrap_reverse(mut self) -> Self {
                self.display_flex = $bt;
                self.flex_wrap = Some(FlexWrap::WrapReverse);
                self
            }

            // --- Flex Basis ---

            #[inline]
            pub fn basis(mut self, units: impl TwUnit) -> Self {
                self.flex_basis = Some(IssLength::Px(units.to_px()));
                self
            }

            #[inline]
            pub fn basis_px(mut self, px: impl Px) -> Self {
                self.flex_basis = Some(IssLength::Px(px.to_px_raw()));
                self
            }

            #[inline]
            pub const fn basis_auto(mut self) -> Self {
                self.flex_basis = Some(IssLength::Auto);
                self
            }

            #[inline]
            pub const fn basis_full(mut self) -> Self {
                self.flex_basis = Some(IssLength::Full);
                self
            }

            #[inline]
            pub const fn basis_frac(mut self, num: u16, den: u16) -> Self {
                self.flex_basis = Some(IssLength::Fraction(num, den));
                self
            }

            #[inline]
            pub const fn basis_half(self) -> Self {
                self.basis_frac(1, 2)
            }

            #[inline]
            pub const fn basis_third(self) -> Self {
                self.basis_frac(1, 3)
            }

            #[inline]
            pub const fn basis_two_thirds(self) -> Self {
                self.basis_frac(2, 3)
            }

            #[inline]
            pub const fn basis_quarter(self) -> Self {
                self.basis_frac(1, 4)
            }

            #[inline]
            pub const fn basis_three_quarters(self) -> Self {
                self.basis_frac(3, 4)
            }

            #[inline]
            pub fn basis_percent(mut self, pct: impl Px) -> Self {
                self.flex_basis = Some(IssLength::Percent(pct.to_px_raw()));
                self
            }

            #[inline]
            pub const fn basis_3xs(mut self) -> Self {
                self.flex_basis = Some(IssLength::Px(256.0));
                self
            }

            #[inline]
            pub const fn basis_2xs(mut self) -> Self {
                self.flex_basis = Some(IssLength::Px(288.0));
                self
            }

            #[inline]
            pub const fn basis_xs(mut self) -> Self {
                self.flex_basis = Some(IssLength::Px(320.0));
                self
            }

            #[inline]
            pub const fn basis_sm(mut self) -> Self {
                self.flex_basis = Some(IssLength::Px(384.0));
                self
            }

            #[inline]
            pub const fn basis_md(mut self) -> Self {
                self.flex_basis = Some(IssLength::Px(448.0));
                self
            }

            #[inline]
            pub const fn basis_lg(mut self) -> Self {
                self.flex_basis = Some(IssLength::Px(512.0));
                self
            }

            #[inline]
            pub const fn basis_xl(mut self) -> Self {
                self.flex_basis = Some(IssLength::Px(576.0));
                self
            }

            #[inline]
            pub const fn basis_2xl(mut self) -> Self {
                self.flex_basis = Some(IssLength::Px(672.0));
                self
            }

            #[inline]
            pub const fn basis_3xl(mut self) -> Self {
                self.flex_basis = Some(IssLength::Px(768.0));
                self
            }

            #[inline]
            pub const fn basis_4xl(mut self) -> Self {
                self.flex_basis = Some(IssLength::Px(896.0));
                self
            }

            #[inline]
            pub const fn basis_5xl(mut self) -> Self {
                self.flex_basis = Some(IssLength::Px(1024.0));
                self
            }

            #[inline]
            pub const fn basis_6xl(mut self) -> Self {
                self.flex_basis = Some(IssLength::Px(1152.0));
                self
            }

            #[inline]
            pub const fn basis_7xl(mut self) -> Self {
                self.flex_basis = Some(IssLength::Px(1280.0));
                self
            }

            // --- Flex Shorthand, Grow, Shrink & Order ---

            #[inline]
            pub const fn flex_1(mut self) -> Self {
                self.flex_grow = Some(1.0);
                self.flex_shrink = Some(1.0);
                self.flex_basis = Some(IssLength::Percent(0.0));
                self
            }

            #[inline]
            pub const fn flex_auto(mut self) -> Self {
                self.flex_grow = Some(1.0);
                self.flex_shrink = Some(1.0);
                self.flex_basis = Some(IssLength::Auto);
                self
            }

            #[inline]
            pub const fn flex_initial(mut self) -> Self {
                self.flex_grow = Some(0.0);
                self.flex_shrink = Some(1.0);
                self.flex_basis = Some(IssLength::Auto);
                self
            }

            #[inline]
            pub const fn flex_none(mut self) -> Self {
                self.flex_grow = Some(0.0);
                self.flex_shrink = Some(0.0);
                self.flex_basis = Some(IssLength::Auto);
                self
            }

            #[inline]
            pub fn flex_num(mut self, n: impl Px) -> Self {
                self.flex_grow = Some(n.to_px_raw());
                self.flex_shrink = Some(1.0);
                self.flex_basis = Some(IssLength::Percent(0.0));
                self
            }

            #[inline]
            pub fn flex_shorthand(mut self, grow: impl Px, shrink: impl Px, basis: IssLength) -> Self {
                self.flex_grow = Some(grow.to_px_raw());
                self.flex_shrink = Some(shrink.to_px_raw());
                self.flex_basis = Some(basis);
                self
            }

            #[inline]
            pub const fn grow(mut self) -> Self {
                self.flex_grow = Some(1.0);
                self
            }

            #[inline]
            pub const fn grow_0(mut self) -> Self {
                self.flex_grow = Some(0.0);
                self
            }

            #[inline]
            pub fn grow_n(mut self, n: impl Px) -> Self {
                self.flex_grow = Some(n.to_px_raw());
                self
            }

            #[inline]
            pub const fn shrink(mut self) -> Self {
                self.flex_shrink = Some(1.0);
                self
            }

            #[inline]
            pub const fn shrink_0(mut self) -> Self {
                self.flex_shrink = Some(0.0);
                self
            }

            #[inline]
            pub fn shrink_n(mut self, n: impl Px) -> Self {
                self.flex_shrink = Some(n.to_px_raw());
                self
            }

            #[inline]
            pub const fn order(mut self, n: i32) -> Self {
                self.order = Some(n);
                self
            }

            #[inline]
            pub const fn order_first(mut self) -> Self {
                self.order = Some(-9999);
                self
            }

            #[inline]
            pub const fn order_last(mut self) -> Self {
                self.order = Some(9999);
                self
            }

            #[inline]
            pub const fn order_none(mut self) -> Self {
                self.order = Some(0);
                self
            }

            // --- Grid 2D Placement & Auto-Flow ---

            #[inline]
            pub const fn grid(mut self) -> Self {
                self.display = Some(Display::Grid);
                self.display_flex = $bf;
                self.display_grid = $bt;
                self
            }

            #[inline]
            pub const fn grid_cols(mut self, cols: u8) -> Self {
                self.display_grid = $bt;
                self.grid_template_columns = Some(GridTemplate::RepeatEqual(cols));
                self
            }

            #[inline]
            pub const fn grid_cols_none(mut self) -> Self {
                self.display_grid = $bt;
                self.grid_template_columns = Some(GridTemplate::None);
                self
            }

            #[inline]
            pub const fn grid_cols_subgrid(mut self) -> Self {
                self.display_grid = $bt;
                self.grid_template_columns = Some(GridTemplate::Subgrid);
                self
            }

            #[inline]
            pub const fn grid_cols_tracks(mut self, tracks: &[GridTrack]) -> Self {
                self.display_grid = $bt;
                self.grid_template_columns = Some(GridTemplate::from_tracks(tracks));
                self
            }

            #[inline]
            pub const fn grid_cols_template(mut self, tpl: GridTemplate) -> Self {
                self.display_grid = $bt;
                self.grid_template_columns = Some(tpl);
                self
            }

            #[inline]
            pub const fn grid_rows(mut self, rows: u8) -> Self {
                self.display_grid = $bt;
                self.grid_template_rows = Some(GridTemplate::RepeatEqual(rows));
                self
            }

            #[inline]
            pub const fn grid_rows_none(mut self) -> Self {
                self.display_grid = $bt;
                self.grid_template_rows = Some(GridTemplate::None);
                self
            }

            #[inline]
            pub const fn grid_rows_subgrid(mut self) -> Self {
                self.display_grid = $bt;
                self.grid_template_rows = Some(GridTemplate::Subgrid);
                self
            }

            #[inline]
            pub const fn grid_rows_tracks(mut self, tracks: &[GridTrack]) -> Self {
                self.display_grid = $bt;
                self.grid_template_rows = Some(GridTemplate::from_tracks(tracks));
                self
            }

            #[inline]
            pub const fn grid_rows_template(mut self, tpl: GridTemplate) -> Self {
                self.display_grid = $bt;
                self.grid_template_rows = Some(tpl);
                self
            }

            #[inline]
            pub const fn col_auto(mut self) -> Self {
                self.grid_col_start = Some(GridLine::Auto);
                self.grid_col_end = Some(GridLine::Auto);
                self
            }

            #[inline]
            pub const fn col_span(mut self, n: u16) -> Self {
                let s = if n == 0 { 1 } else { n };
                self.grid_col_start = Some(GridLine::Span(s));
                self.grid_col_end = Some(GridLine::Span(s));
                self
            }

            #[inline]
            pub const fn col_span_full(mut self) -> Self {
                self.grid_col_start = Some(GridLine::Line(1));
                self.grid_col_end = Some(GridLine::Line(-1));
                self
            }

            #[inline]
            pub const fn col_start(mut self, line: i16) -> Self {
                self.grid_col_start = Some(GridLine::Line(line));
                self
            }

            #[inline]
            pub const fn col_start_auto(mut self) -> Self {
                self.grid_col_start = Some(GridLine::Auto);
                self
            }

            #[inline]
            pub const fn col_end(mut self, line: i16) -> Self {
                self.grid_col_end = Some(GridLine::Line(line));
                self
            }

            #[inline]
            pub const fn col_end_auto(mut self) -> Self {
                self.grid_col_end = Some(GridLine::Auto);
                self
            }

            #[inline]
            pub const fn col_lines(mut self, start: GridLine, end: GridLine) -> Self {
                self.grid_col_start = Some(start);
                self.grid_col_end = Some(end);
                self
            }

            #[inline]
            pub const fn row_auto(mut self) -> Self {
                self.grid_row_start = Some(GridLine::Auto);
                self.grid_row_end = Some(GridLine::Auto);
                self
            }

            #[inline]
            pub const fn row_span(mut self, n: u16) -> Self {
                let s = if n == 0 { 1 } else { n };
                self.grid_row_start = Some(GridLine::Span(s));
                self.grid_row_end = Some(GridLine::Span(s));
                self
            }

            #[inline]
            pub const fn row_span_full(mut self) -> Self {
                self.grid_row_start = Some(GridLine::Line(1));
                self.grid_row_end = Some(GridLine::Line(-1));
                self
            }

            #[inline]
            pub const fn row_start(mut self, line: i16) -> Self {
                self.grid_row_start = Some(GridLine::Line(line));
                self
            }

            #[inline]
            pub const fn row_start_auto(mut self) -> Self {
                self.grid_row_start = Some(GridLine::Auto);
                self
            }

            #[inline]
            pub const fn row_end(mut self, line: i16) -> Self {
                self.grid_row_end = Some(GridLine::Line(line));
                self
            }

            #[inline]
            pub const fn row_end_auto(mut self) -> Self {
                self.grid_row_end = Some(GridLine::Auto);
                self
            }

            #[inline]
            pub const fn row_lines(mut self, start: GridLine, end: GridLine) -> Self {
                self.grid_row_start = Some(start);
                self.grid_row_end = Some(end);
                self
            }

            #[inline]
            pub const fn grid_flow_row(mut self) -> Self {
                self.grid_auto_flow = Some(GridAutoFlow::Row);
                self
            }

            #[inline]
            pub const fn grid_flow_col(mut self) -> Self {
                self.grid_auto_flow = Some(GridAutoFlow::Col);
                self
            }

            #[inline]
            pub const fn grid_flow_dense(mut self) -> Self {
                self.grid_auto_flow = Some(GridAutoFlow::Dense);
                self
            }

            #[inline]
            pub const fn grid_flow_row_dense(mut self) -> Self {
                self.grid_auto_flow = Some(GridAutoFlow::RowDense);
                self
            }

            #[inline]
            pub const fn grid_flow_col_dense(mut self) -> Self {
                self.grid_auto_flow = Some(GridAutoFlow::ColDense);
                self
            }

            #[inline]
            pub const fn auto_cols_auto(mut self) -> Self {
                self.grid_auto_columns = Some(GridTrack::Auto);
                self
            }

            #[inline]
            pub const fn auto_cols_min(mut self) -> Self {
                self.grid_auto_columns = Some(GridTrack::MinContent);
                self
            }

            #[inline]
            pub const fn auto_cols_max(mut self) -> Self {
                self.grid_auto_columns = Some(GridTrack::MaxContent);
                self
            }

            #[inline]
            pub const fn auto_cols_fr(mut self) -> Self {
                self.grid_auto_columns = Some(GridTrack::MinMax(
                    GridTrackBound::Px(0.0),
                    GridTrackBound::Fr(1.0),
                ));
                self
            }

            #[inline]
            pub const fn auto_cols(mut self, track: GridTrack) -> Self {
                self.grid_auto_columns = Some(track);
                self
            }

            #[inline]
            pub fn auto_cols_px(mut self, px: impl Px) -> Self {
                self.grid_auto_columns = Some(GridTrack::Px(px.to_px_raw()));
                self
            }

            #[inline]
            pub const fn auto_rows_auto(mut self) -> Self {
                self.grid_auto_rows = Some(GridTrack::Auto);
                self
            }

            #[inline]
            pub const fn auto_rows_min(mut self) -> Self {
                self.grid_auto_rows = Some(GridTrack::MinContent);
                self
            }

            #[inline]
            pub const fn auto_rows_max(mut self) -> Self {
                self.grid_auto_rows = Some(GridTrack::MaxContent);
                self
            }

            #[inline]
            pub const fn auto_rows_fr(mut self) -> Self {
                self.grid_auto_rows = Some(GridTrack::MinMax(
                    GridTrackBound::Px(0.0),
                    GridTrackBound::Fr(1.0),
                ));
                self
            }

            #[inline]
            pub const fn auto_rows(mut self, track: GridTrack) -> Self {
                self.grid_auto_rows = Some(track);
                self
            }

            #[inline]
            pub fn auto_rows_px(mut self, px: impl Px) -> Self {
                self.grid_auto_rows = Some(GridTrack::Px(px.to_px_raw()));
                self
            }

            // --- 2D Alignment (justify-*, content-*, items-*, self-*, place-*) ---

            #[inline]
            pub const fn justify_normal(mut self) -> Self {
                self.justify_content = Some(JustifyContent::Normal);
                self
            }

            #[inline]
            pub const fn justify_start(mut self) -> Self {
                self.justify_content = Some(JustifyContent::Start);
                self
            }

            #[inline]
            pub const fn justify_end(mut self) -> Self {
                self.justify_content = Some(JustifyContent::End);
                self
            }

            #[inline]
            pub const fn justify_center(mut self) -> Self {
                self.justify_content = Some(JustifyContent::Center);
                self
            }

            #[inline]
            pub const fn justify_between(mut self) -> Self {
                self.justify_content = Some(JustifyContent::Between);
                self
            }

            #[inline]
            pub const fn justify_around(mut self) -> Self {
                self.justify_content = Some(JustifyContent::Around);
                self
            }

            #[inline]
            pub const fn justify_evenly(mut self) -> Self {
                self.justify_content = Some(JustifyContent::Evenly);
                self
            }

            #[inline]
            pub const fn justify_stretch(mut self) -> Self {
                self.justify_content = Some(JustifyContent::Stretch);
                self
            }

            #[inline]
            pub const fn justify_items_start(mut self) -> Self {
                self.justify_items = Some(JustifyItems::Start);
                self
            }

            #[inline]
            pub const fn justify_items_end(mut self) -> Self {
                self.justify_items = Some(JustifyItems::End);
                self
            }

            #[inline]
            pub const fn justify_items_center(mut self) -> Self {
                self.justify_items = Some(JustifyItems::Center);
                self
            }

            #[inline]
            pub const fn justify_items_stretch(mut self) -> Self {
                self.justify_items = Some(JustifyItems::Stretch);
                self
            }

            #[inline]
            pub const fn justify_items_normal(mut self) -> Self {
                self.justify_items = Some(JustifyItems::Normal);
                self
            }

            #[inline]
            pub const fn justify_self_auto(mut self) -> Self {
                self.justify_self = Some(JustifySelf::Auto);
                self
            }

            #[inline]
            pub const fn justify_self_start(mut self) -> Self {
                self.justify_self = Some(JustifySelf::Start);
                self
            }

            #[inline]
            pub const fn justify_self_end(mut self) -> Self {
                self.justify_self = Some(JustifySelf::End);
                self
            }

            #[inline]
            pub const fn justify_self_center(mut self) -> Self {
                self.justify_self = Some(JustifySelf::Center);
                self
            }

            #[inline]
            pub const fn justify_self_stretch(mut self) -> Self {
                self.justify_self = Some(JustifySelf::Stretch);
                self
            }

            #[inline]
            pub const fn content_normal(mut self) -> Self {
                self.align_content = Some(AlignContent::Normal);
                self
            }

            #[inline]
            pub const fn content_center(mut self) -> Self {
                self.align_content = Some(AlignContent::Center);
                self
            }

            #[inline]
            pub const fn content_start(mut self) -> Self {
                self.align_content = Some(AlignContent::Start);
                self
            }

            #[inline]
            pub const fn content_end(mut self) -> Self {
                self.align_content = Some(AlignContent::End);
                self
            }

            #[inline]
            pub const fn content_between(mut self) -> Self {
                self.align_content = Some(AlignContent::Between);
                self
            }

            #[inline]
            pub const fn content_around(mut self) -> Self {
                self.align_content = Some(AlignContent::Around);
                self
            }

            #[inline]
            pub const fn content_evenly(mut self) -> Self {
                self.align_content = Some(AlignContent::Evenly);
                self
            }

            #[inline]
            pub const fn content_stretch(mut self) -> Self {
                self.align_content = Some(AlignContent::Stretch);
                self
            }

            #[inline]
            pub const fn content_baseline(mut self) -> Self {
                self.align_content = Some(AlignContent::Baseline);
                self
            }

            #[inline]
            pub const fn items_start(mut self) -> Self {
                self.align_items = Some(AlignItems::Start);
                self
            }

            #[inline]
            pub const fn items_end(mut self) -> Self {
                self.align_items = Some(AlignItems::End);
                self
            }

            #[inline]
            pub const fn items_center(mut self) -> Self {
                self.align_items = Some(AlignItems::Center);
                self
            }

            #[inline]
            pub const fn items_baseline(mut self) -> Self {
                self.align_items = Some(AlignItems::Baseline);
                self
            }

            #[inline]
            pub const fn items_stretch(mut self) -> Self {
                self.align_items = Some(AlignItems::Stretch);
                self
            }

            #[inline]
            pub const fn self_auto(mut self) -> Self {
                self.align_self = Some(AlignSelf::Auto);
                self
            }

            #[inline]
            pub const fn self_start(mut self) -> Self {
                self.align_self = Some(AlignSelf::Start);
                self
            }

            #[inline]
            pub const fn self_end(mut self) -> Self {
                self.align_self = Some(AlignSelf::End);
                self
            }

            #[inline]
            pub const fn self_center(mut self) -> Self {
                self.align_self = Some(AlignSelf::Center);
                self
            }

            #[inline]
            pub const fn self_stretch(mut self) -> Self {
                self.align_self = Some(AlignSelf::Stretch);
                self
            }

            #[inline]
            pub const fn self_baseline(mut self) -> Self {
                self.align_self = Some(AlignSelf::Baseline);
                self
            }

            #[inline]
            pub const fn place_content_center(mut self) -> Self {
                self.align_content = Some(AlignContent::Center);
                self.justify_content = Some(JustifyContent::Center);
                self
            }

            #[inline]
            pub const fn place_content_start(mut self) -> Self {
                self.align_content = Some(AlignContent::Start);
                self.justify_content = Some(JustifyContent::Start);
                self
            }

            #[inline]
            pub const fn place_content_end(mut self) -> Self {
                self.align_content = Some(AlignContent::End);
                self.justify_content = Some(JustifyContent::End);
                self
            }

            #[inline]
            pub const fn place_content_between(mut self) -> Self {
                self.align_content = Some(AlignContent::Between);
                self.justify_content = Some(JustifyContent::Between);
                self
            }

            #[inline]
            pub const fn place_content_around(mut self) -> Self {
                self.align_content = Some(AlignContent::Around);
                self.justify_content = Some(JustifyContent::Around);
                self
            }

            #[inline]
            pub const fn place_content_evenly(mut self) -> Self {
                self.align_content = Some(AlignContent::Evenly);
                self.justify_content = Some(JustifyContent::Evenly);
                self
            }

            #[inline]
            pub const fn place_content_baseline(mut self) -> Self {
                self.align_content = Some(AlignContent::Baseline);
                self.justify_content = Some(JustifyContent::Start);
                self
            }

            #[inline]
            pub const fn place_content_stretch(mut self) -> Self {
                self.align_content = Some(AlignContent::Stretch);
                self.justify_content = Some(JustifyContent::Stretch);
                self
            }

            #[inline]
            pub const fn place_items_start(mut self) -> Self {
                self.align_items = Some(AlignItems::Start);
                self.justify_items = Some(JustifyItems::Start);
                self
            }

            #[inline]
            pub const fn place_items_end(mut self) -> Self {
                self.align_items = Some(AlignItems::End);
                self.justify_items = Some(JustifyItems::End);
                self
            }

            #[inline]
            pub const fn place_items_center(mut self) -> Self {
                self.align_items = Some(AlignItems::Center);
                self.justify_items = Some(JustifyItems::Center);
                self
            }

            #[inline]
            pub const fn place_items_baseline(mut self) -> Self {
                self.align_items = Some(AlignItems::Baseline);
                self.justify_items = Some(JustifyItems::Start);
                self
            }

            #[inline]
            pub const fn place_items_stretch(mut self) -> Self {
                self.align_items = Some(AlignItems::Stretch);
                self.justify_items = Some(JustifyItems::Stretch);
                self
            }

            #[inline]
            pub const fn place_self_auto(mut self) -> Self {
                self.align_self = Some(AlignSelf::Auto);
                self.justify_self = Some(JustifySelf::Auto);
                self
            }

            #[inline]
            pub const fn place_self_start(mut self) -> Self {
                self.align_self = Some(AlignSelf::Start);
                self.justify_self = Some(JustifySelf::Start);
                self
            }

            #[inline]
            pub const fn place_self_end(mut self) -> Self {
                self.align_self = Some(AlignSelf::End);
                self.justify_self = Some(JustifySelf::End);
                self
            }

            #[inline]
            pub const fn place_self_center(mut self) -> Self {
                self.align_self = Some(AlignSelf::Center);
                self.justify_self = Some(JustifySelf::Center);
                self
            }

            #[inline]
            pub const fn place_self_stretch(mut self) -> Self {
                self.align_self = Some(AlignSelf::Stretch);
                self.justify_self = Some(JustifySelf::Stretch);
                self
            }

            // --- Overflow, Clipping & Overscroll ---

            #[inline]
            pub const fn overflow_hidden(mut self) -> Self {
                self.overflow_x = Some(Overflow::Hidden);
                self.overflow_y = Some(Overflow::Hidden);
                self
            }

            #[inline]
            pub const fn overflow_clip(mut self) -> Self {
                self.overflow_x = Some(Overflow::Clip);
                self.overflow_y = Some(Overflow::Clip);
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
            pub const fn overflow_scroll(mut self) -> Self {
                self.overflow_x = Some(Overflow::Scroll);
                self.overflow_y = Some(Overflow::Scroll);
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

            #[inline]
            pub const fn overflow_x_clip(mut self) -> Self {
                self.overflow_x = Some(Overflow::Clip);
                self
            }

            #[inline]
            pub const fn overflow_y_clip(mut self) -> Self {
                self.overflow_y = Some(Overflow::Clip);
                self
            }

            #[inline]
            pub const fn overflow_x_visible(mut self) -> Self {
                self.overflow_x = Some(Overflow::Visible);
                self
            }

            #[inline]
            pub const fn overflow_y_visible(mut self) -> Self {
                self.overflow_y = Some(Overflow::Visible);
                self
            }

            #[inline]
            pub const fn overflow_x_scroll(mut self) -> Self {
                self.overflow_x = Some(Overflow::Scroll);
                self
            }

            #[inline]
            pub const fn overflow_y_scroll(mut self) -> Self {
                self.overflow_y = Some(Overflow::Scroll);
                self
            }

            #[inline]
            pub const fn overscroll_auto(mut self) -> Self {
                self.overscroll_x = Some(OverscrollBehavior::Auto);
                self.overscroll_y = Some(OverscrollBehavior::Auto);
                self
            }

            #[inline]
            pub const fn overscroll_contain(mut self) -> Self {
                self.overscroll_x = Some(OverscrollBehavior::Contain);
                self.overscroll_y = Some(OverscrollBehavior::Contain);
                self
            }

            #[inline]
            pub const fn overscroll_none(mut self) -> Self {
                self.overscroll_x = Some(OverscrollBehavior::None);
                self.overscroll_y = Some(OverscrollBehavior::None);
                self
            }

            #[inline]
            pub const fn overscroll_x_auto(mut self) -> Self {
                self.overscroll_x = Some(OverscrollBehavior::Auto);
                self
            }

            #[inline]
            pub const fn overscroll_x_contain(mut self) -> Self {
                self.overscroll_x = Some(OverscrollBehavior::Contain);
                self
            }

            #[inline]
            pub const fn overscroll_x_none(mut self) -> Self {
                self.overscroll_x = Some(OverscrollBehavior::None);
                self
            }

            #[inline]
            pub const fn overscroll_y_auto(mut self) -> Self {
                self.overscroll_y = Some(OverscrollBehavior::Auto);
                self
            }

            #[inline]
            pub const fn overscroll_y_contain(mut self) -> Self {
                self.overscroll_y = Some(OverscrollBehavior::Contain);
                self
            }

            #[inline]
            pub const fn overscroll_y_none(mut self) -> Self {
                self.overscroll_y = Some(OverscrollBehavior::None);
                self
            }

            // --- Positioning & Stacking ---

            #[inline]
            pub const fn pos_static(mut self) -> Self {
                self.position = Some(Position::Static);
                self
            }

            #[inline]
            pub const fn relative(mut self) -> Self {
                self.position = Some(Position::Relative);
                self
            }

            #[inline]
            pub const fn absolute(mut self) -> Self {
                self.position = Some(Position::Absolute);
                self
            }

            #[inline]
            pub const fn fixed(mut self) -> Self {
                self.position = Some(Position::Fixed);
                self
            }

            #[inline]
            pub const fn sticky(mut self) -> Self {
                self.position = Some(Position::Sticky);
                self
            }

            #[inline]
            pub const fn inset_0(mut self) -> Self {
                self.pos_top = Some(IssOffset::Px(0.0));
                self.pos_right = Some(IssOffset::Px(0.0));
                self.pos_bottom = Some(IssOffset::Px(0.0));
                self.pos_left = Some(IssOffset::Px(0.0));
                self
            }

            #[inline]
            pub const fn inset_auto(mut self) -> Self {
                self.pos_top = Some(IssOffset::Auto);
                self.pos_right = Some(IssOffset::Auto);
                self.pos_bottom = Some(IssOffset::Auto);
                self.pos_left = Some(IssOffset::Auto);
                self
            }

            #[inline]
            pub fn inset(mut self, units: impl TwUnit) -> Self {
                let px = IssOffset::Px(units.to_px());
                self.pos_top = Some(px);
                self.pos_right = Some(px);
                self.pos_bottom = Some(px);
                self.pos_left = Some(px);
                self
            }

            #[inline]
            pub fn inset_px(mut self, px: impl Px) -> Self {
                let v = IssOffset::Px(px.to_px_raw());
                self.pos_top = Some(v);
                self.pos_right = Some(v);
                self.pos_bottom = Some(v);
                self.pos_left = Some(v);
                self
            }

            #[inline]
            pub const fn inset_frac(mut self, num: i16, den: u16) -> Self {
                let f = IssOffset::Fraction(num, den);
                self.pos_top = Some(f);
                self.pos_right = Some(f);
                self.pos_bottom = Some(f);
                self.pos_left = Some(f);
                self
            }

            #[inline]
            pub const fn inset_half(self) -> Self {
                self.inset_frac(1, 2)
            }

            #[inline]
            pub const fn inset_x_0(mut self) -> Self {
                self.pos_left = Some(IssOffset::Px(0.0));
                self.pos_right = Some(IssOffset::Px(0.0));
                self
            }

            #[inline]
            pub const fn inset_x_auto(mut self) -> Self {
                self.pos_left = Some(IssOffset::Auto);
                self.pos_right = Some(IssOffset::Auto);
                self
            }

            #[inline]
            pub fn inset_x(mut self, units: impl TwUnit) -> Self {
                let px = IssOffset::Px(units.to_px());
                self.pos_left = Some(px);
                self.pos_right = Some(px);
                self
            }

            #[inline]
            pub const fn inset_x_frac(mut self, num: i16, den: u16) -> Self {
                let f = IssOffset::Fraction(num, den);
                self.pos_left = Some(f);
                self.pos_right = Some(f);
                self
            }

            #[inline]
            pub const fn inset_y_0(mut self) -> Self {
                self.pos_top = Some(IssOffset::Px(0.0));
                self.pos_bottom = Some(IssOffset::Px(0.0));
                self
            }

            #[inline]
            pub const fn inset_y_auto(mut self) -> Self {
                self.pos_top = Some(IssOffset::Auto);
                self.pos_bottom = Some(IssOffset::Auto);
                self
            }

            #[inline]
            pub fn inset_y(mut self, units: impl TwUnit) -> Self {
                let px = IssOffset::Px(units.to_px());
                self.pos_top = Some(px);
                self.pos_bottom = Some(px);
                self
            }

            #[inline]
            pub const fn inset_y_frac(mut self, num: i16, den: u16) -> Self {
                let f = IssOffset::Fraction(num, den);
                self.pos_top = Some(f);
                self.pos_bottom = Some(f);
                self
            }

            #[inline]
            pub fn top(mut self, units: impl TwUnit) -> Self {
                self.pos_top = Some(IssOffset::Px(units.to_px()));
                self
            }

            #[inline]
            pub fn top_px(mut self, px: impl Px) -> Self {
                self.pos_top = Some(IssOffset::Px(px.to_px_raw()));
                self
            }

            #[inline]
            pub const fn top_frac(mut self, num: i16, den: u16) -> Self {
                self.pos_top = Some(IssOffset::Fraction(num, den));
                self
            }

            #[inline]
            pub const fn top_half(self) -> Self {
                self.top_frac(1, 2)
            }

            #[inline]
            pub const fn top_auto(mut self) -> Self {
                self.pos_top = Some(IssOffset::Auto);
                self
            }

            #[inline]
            pub fn right(mut self, units: impl TwUnit) -> Self {
                self.pos_right = Some(IssOffset::Px(units.to_px()));
                self
            }

            #[inline]
            pub fn right_px(mut self, px: impl Px) -> Self {
                self.pos_right = Some(IssOffset::Px(px.to_px_raw()));
                self
            }

            #[inline]
            pub const fn right_frac(mut self, num: i16, den: u16) -> Self {
                self.pos_right = Some(IssOffset::Fraction(num, den));
                self
            }

            #[inline]
            pub const fn right_half(self) -> Self {
                self.right_frac(1, 2)
            }

            #[inline]
            pub const fn right_auto(mut self) -> Self {
                self.pos_right = Some(IssOffset::Auto);
                self
            }

            #[inline]
            pub fn bottom(mut self, units: impl TwUnit) -> Self {
                self.pos_bottom = Some(IssOffset::Px(units.to_px()));
                self
            }

            #[inline]
            pub fn bottom_px(mut self, px: impl Px) -> Self {
                self.pos_bottom = Some(IssOffset::Px(px.to_px_raw()));
                self
            }

            #[inline]
            pub const fn bottom_frac(mut self, num: i16, den: u16) -> Self {
                self.pos_bottom = Some(IssOffset::Fraction(num, den));
                self
            }

            #[inline]
            pub const fn bottom_half(self) -> Self {
                self.bottom_frac(1, 2)
            }

            #[inline]
            pub const fn bottom_auto(mut self) -> Self {
                self.pos_bottom = Some(IssOffset::Auto);
                self
            }

            #[inline]
            pub fn left(mut self, units: impl TwUnit) -> Self {
                self.pos_left = Some(IssOffset::Px(units.to_px()));
                self
            }

            #[inline]
            pub fn left_px(mut self, px: impl Px) -> Self {
                self.pos_left = Some(IssOffset::Px(px.to_px_raw()));
                self
            }

            #[inline]
            pub const fn left_frac(mut self, num: i16, den: u16) -> Self {
                self.pos_left = Some(IssOffset::Fraction(num, den));
                self
            }

            #[inline]
            pub const fn left_half(self) -> Self {
                self.left_frac(1, 2)
            }

            #[inline]
            pub const fn left_auto(mut self) -> Self {
                self.pos_left = Some(IssOffset::Auto);
                self
            }

            #[inline]
            pub fn start(mut self, units: impl TwUnit) -> Self {
                self.pos_left = Some(IssOffset::Px(units.to_px()));
                self
            }

            #[inline]
            pub fn start_px(mut self, px: impl Px) -> Self {
                self.pos_left = Some(IssOffset::Px(px.to_px_raw()));
                self
            }

            #[inline]
            pub const fn start_frac(mut self, num: i16, den: u16) -> Self {
                self.pos_left = Some(IssOffset::Fraction(num, den));
                self
            }

            #[inline]
            pub const fn start_auto(mut self) -> Self {
                self.pos_left = Some(IssOffset::Auto);
                self
            }

            #[inline]
            pub fn end(mut self, units: impl TwUnit) -> Self {
                self.pos_right = Some(IssOffset::Px(units.to_px()));
                self
            }

            #[inline]
            pub fn end_px(mut self, px: impl Px) -> Self {
                self.pos_right = Some(IssOffset::Px(px.to_px_raw()));
                self
            }

            #[inline]
            pub const fn end_frac(mut self, num: i16, den: u16) -> Self {
                self.pos_right = Some(IssOffset::Fraction(num, den));
                self
            }

            #[inline]
            pub const fn end_auto(mut self) -> Self {
                self.pos_right = Some(IssOffset::Auto);
                self
            }

            #[inline]
            pub const fn z_auto(mut self) -> Self {
                self.z_index = Some(ZIndex::Auto);
                self
            }

            #[inline]
            pub const fn z(mut self, z: i16) -> Self {
                self.z_index = Some(ZIndex::Value(z));
                self
            }

            #[inline]
            pub const fn z_0(mut self) -> Self {
                self.z_index = Some(ZIndex::Value(0));
                self
            }

            #[inline]
            pub const fn z_10(mut self) -> Self {
                self.z_index = Some(ZIndex::Value(10));
                self
            }

            #[inline]
            pub const fn z_20(mut self) -> Self {
                self.z_index = Some(ZIndex::Value(20));
                self
            }

            #[inline]
            pub const fn z_30(mut self) -> Self {
                self.z_index = Some(ZIndex::Value(30));
                self
            }

            #[inline]
            pub const fn z_40(mut self) -> Self {
                self.z_index = Some(ZIndex::Value(40));
                self
            }

            #[inline]
            pub const fn z_50(mut self) -> Self {
                self.z_index = Some(ZIndex::Value(50));
                self
            }

            #[inline]
            pub const fn neg_z_10(mut self) -> Self {
                self.z_index = Some(ZIndex::Value(-10));
                self
            }

            #[inline]
            pub const fn neg_z_20(mut self) -> Self {
                self.z_index = Some(ZIndex::Value(-20));
                self
            }

            #[inline]
            pub const fn neg_z_30(mut self) -> Self {
                self.z_index = Some(ZIndex::Value(-30));
                self
            }

            #[inline]
            pub const fn neg_z_40(mut self) -> Self {
                self.z_index = Some(ZIndex::Value(-40));
                self
            }

            #[inline]
            pub const fn neg_z_50(mut self) -> Self {
                self.z_index = Some(ZIndex::Value(-50));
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

            // --- Borders (Uniform & Per-Side) & Per-Corner Radius ---

            impl_border_side_group!(border, border_0, border_2, border_4, border_8, border_w, true, true, true, true);
            impl_border_side_group!(border_t, border_t_0, border_t_2, border_t_4, border_t_8, border_t_w, true, false, false, false);
            impl_border_side_group!(border_r, border_r_0, border_r_2, border_r_4, border_r_8, border_r_w, false, true, false, false);
            impl_border_side_group!(border_b, border_b_0, border_b_2, border_b_4, border_b_8, border_b_w, false, false, true, false);
            impl_border_side_group!(border_l, border_l_0, border_l_2, border_l_4, border_l_8, border_l_w, false, false, false, true);
            impl_border_side_group!(border_x, border_x_0, border_x_2, border_x_4, border_x_8, border_x_w, false, true, false, true);
            impl_border_side_group!(border_y, border_y_0, border_y_2, border_y_4, border_y_8, border_y_w, true, false, true, false);

            #[inline]
            pub const fn border_color(mut self, color: IssColor) -> Self {
                self.border_color = Some(color);
                self
            }

            impl_all_rounded_builders!();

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
                self.whitespace_nowrap = $bt;
                self
            }

            #[inline]
            pub const fn truncate(mut self) -> Self {
                self.truncate = $bt;
                self.whitespace_nowrap = $bt;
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

            // --- ISS Desktop Glass Extensions ---

            #[inline]
            pub fn glass_sheet_dark(mut self) -> Self {
                let _ = $glass_fn(&mut self, "glass-sheet-dark");
                self
            }

            #[inline]
            pub fn glass_sheet_light(mut self) -> Self {
                let _ = $glass_fn(&mut self, "glass-sheet-light");
                self
            }

            #[inline]
            pub fn glass_sidebar(mut self) -> Self {
                let _ = $glass_fn(&mut self, "glass-sidebar");
                self
            }

            #[inline]
            pub fn glass_pane_dark(mut self) -> Self {
                let _ = $glass_fn(&mut self, "glass-pane-dark");
                self
            }

            #[inline]
            pub fn glass_pane_light(mut self) -> Self {
                let _ = $glass_fn(&mut self, "glass-pane-light");
                self
            }

            #[inline]
            pub fn glass_card_dark(mut self) -> Self {
                let _ = $glass_fn(&mut self, "glass-card-dark");
                self
            }

            #[inline]
            pub fn glass_card_light(mut self) -> Self {
                let _ = $glass_fn(&mut self, "glass-card-light");
                self
            }

            #[inline]
            pub fn glass_input_dark(mut self) -> Self {
                let _ = $glass_fn(&mut self, "glass-input-dark");
                self
            }

            #[inline]
            pub fn glass_input_light(mut self) -> Self {
                let _ = $glass_fn(&mut self, "glass-input-light");
                self
            }
        }
    };
}

impl_common_style_builders!(
    IssStyle,
    bool_true = true,
    bool_false = false,
    glass_fn = apply_glass_preset
);

impl_common_style_builders!(
    StylePatch,
    bool_true = Some(true),
    bool_false = Some(false),
    glass_fn = apply_glass_preset_patch
);

impl StylePatch {
    /// Creates an empty [`StylePatch`] override layer.
    #[inline]
    pub const fn new() -> Self {
        Self::EMPTY
    }

    #[inline]
    const fn apply_corner_mask(&mut self, r: f32, tl: bool, tr: bool, br: bool, bl: bool) {
        if tl { self.border_radius[0] = Some(r); }
        if tr { self.border_radius[1] = Some(r); }
        if br { self.border_radius[2] = Some(r); }
        if bl { self.border_radius[3] = Some(r); }
    }
}

impl IssStyle {
    /// Creates an empty [`IssStyle`] ready for typed fluent composition.
    #[inline]
    pub const fn new() -> Self {
        Self::EMPTY
    }

    #[inline]
    const fn apply_corner_mask(&mut self, r: f32, tl: bool, tr: bool, br: bool, bl: bool) {
        let mut cur = match self.border_radius {
            Some(c) => c,
            None => [0.0; 4],
        };
        if tl { cur[0] = r; }
        if tr { cur[1] = r; }
        if br { cur[2] = r; }
        if bl { cur[3] = r; }
        self.border_radius = Some(cur);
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

    // --- Responsive Breakpoints (`sm:`, `md:`, `lg:`, `xl:`) ---

    #[inline]
    pub fn sm(mut self, f: impl FnOnce(StylePatch) -> StylePatch) -> Self {
        let next = f(self.sm.unwrap_or(StylePatch::EMPTY));
        self.sm = if next.is_empty() { None } else { Some(next) };
        self
    }

    #[inline]
    pub fn md(mut self, f: impl FnOnce(StylePatch) -> StylePatch) -> Self {
        let next = f(self.md.unwrap_or(StylePatch::EMPTY));
        self.md = if next.is_empty() { None } else { Some(next) };
        self
    }

    #[inline]
    pub fn lg(mut self, f: impl FnOnce(StylePatch) -> StylePatch) -> Self {
        let next = f(self.lg.unwrap_or(StylePatch::EMPTY));
        self.lg = if next.is_empty() { None } else { Some(next) };
        self
    }

    #[inline]
    pub fn xl(mut self, f: impl FnOnce(StylePatch) -> StylePatch) -> Self {
        let next = f(self.xl.unwrap_or(StylePatch::EMPTY));
        self.xl = if next.is_empty() { None } else { Some(next) };
        self
    }

    // --- Dark Mode (`dark:` & `dark:hover/active/focus/disabled:*`) ---

    #[inline]
    pub fn dark(mut self, f: impl FnOnce(StylePatch) -> StylePatch) -> Self {
        let next = f(self.dark.unwrap_or(StylePatch::EMPTY));
        self.dark = if next.is_empty() { None } else { Some(next) };
        self
    }

    #[inline]
    pub fn dark_hover(mut self, f: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.dark_hover = f(self.dark_hover);
        self
    }

    #[inline]
    pub fn dark_active(mut self, f: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.dark_active = f(self.dark_active);
        self
    }

    #[inline]
    pub fn dark_focus(mut self, f: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.dark_focus = f(self.dark_focus);
        self
    }

    #[inline]
    pub fn dark_disabled(mut self, f: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.dark_disabled = f(self.dark_disabled);
        self
    }
}
