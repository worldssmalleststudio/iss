//! Typed builder methods for spacing, sizing, layout, flexbox, grid, positioning, and borders/radii.

use super::{
    grid_track_to_spec, iss_length_to_size_expr, Px, SpecBuilderSink, TwUnit, VariantBuilder,
};
use crate::schema::PropValue;
use crate::style::*;
use crate::values::{
    GridTemplateSpec, LengthExpr, OffsetExpr, RingDecl, SizeExpr,
};

macro_rules! impl_layout_builders {
    ($target:ty) => {
        impl $target {
            // --- Spacing: Padding ---
            #[inline] pub fn p(mut self, u: impl TwUnit) -> Self { self.push_pad(0b1111, u.to_px()); self }
            #[inline] pub fn p_px(mut self, px: impl Px) -> Self { self.push_pad(0b1111, px.to_px_raw()); self }
            #[inline] pub fn px(mut self, u: impl TwUnit) -> Self { self.push_pad(0b1010, u.to_px()); self }
            #[inline] pub fn px_px(mut self, px: impl Px) -> Self { self.push_pad(0b1010, px.to_px_raw()); self }
            #[inline] pub fn py(mut self, u: impl TwUnit) -> Self { self.push_pad(0b0101, u.to_px()); self }
            #[inline] pub fn py_px(mut self, px: impl Px) -> Self { self.push_pad(0b0101, px.to_px_raw()); self }
            #[inline] pub fn pt(mut self, u: impl TwUnit) -> Self { self.push_pad(0b0001, u.to_px()); self }
            #[inline] pub fn pt_px(mut self, px: impl Px) -> Self { self.push_pad(0b0001, px.to_px_raw()); self }
            #[inline] pub fn pr(mut self, u: impl TwUnit) -> Self { self.push_pad(0b0010, u.to_px()); self }
            #[inline] pub fn pr_px(mut self, px: impl Px) -> Self { self.push_pad(0b0010, px.to_px_raw()); self }
            #[inline] pub fn pb(mut self, u: impl TwUnit) -> Self { self.push_pad(0b0100, u.to_px()); self }
            #[inline] pub fn pb_px(mut self, px: impl Px) -> Self { self.push_pad(0b0100, px.to_px_raw()); self }
            #[inline] pub fn pl(mut self, u: impl TwUnit) -> Self { self.push_pad(0b1000, u.to_px()); self }
            #[inline] pub fn pl_px(mut self, px: impl Px) -> Self { self.push_pad(0b1000, px.to_px_raw()); self }
            #[inline] pub fn ps(mut self, u: impl TwUnit) -> Self { self.push_pad_logical(0b01, u.to_px()); self }
            #[inline] pub fn ps_px(mut self, px: impl Px) -> Self { self.push_pad_logical(0b01, px.to_px_raw()); self }
            #[inline] pub fn pe(mut self, u: impl TwUnit) -> Self { self.push_pad_logical(0b10, u.to_px()); self }
            #[inline] pub fn pe_px(mut self, px: impl Px) -> Self { self.push_pad_logical(0b10, px.to_px_raw()); self }

            // --- Spacing: Margin ---
            #[inline] pub fn m(mut self, u: impl TwUnit) -> Self { self.push_margin(0b1111, OffsetExpr::Length(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn m_px(mut self, px: impl Px) -> Self { self.push_margin(0b1111, OffsetExpr::Length(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn mx(mut self, u: impl TwUnit) -> Self { self.push_margin(0b1010, OffsetExpr::Length(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn mx_px(mut self, px: impl Px) -> Self { self.push_margin(0b1010, OffsetExpr::Length(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn m_auto(mut self) -> Self { self.push_margin(0b1111, OffsetExpr::Auto); self }
            #[inline] pub fn mx_auto(mut self) -> Self { self.push_margin(0b1010, OffsetExpr::Auto); self }
            #[inline] pub fn my_auto(mut self) -> Self { self.push_margin(0b0101, OffsetExpr::Auto); self }
            #[inline] pub fn mt_auto(mut self) -> Self { self.push_margin(0b0001, OffsetExpr::Auto); self }
            #[inline] pub fn mr_auto(mut self) -> Self { self.push_margin(0b0010, OffsetExpr::Auto); self }
            #[inline] pub fn mb_auto(mut self) -> Self { self.push_margin(0b0100, OffsetExpr::Auto); self }
            #[inline] pub fn ml_auto(mut self) -> Self { self.push_margin(0b1000, OffsetExpr::Auto); self }
            #[inline] pub fn ms_auto(mut self) -> Self { self.push_margin_logical(0b01, OffsetExpr::Auto); self }
            #[inline] pub fn me_auto(mut self) -> Self { self.push_margin_logical(0b10, OffsetExpr::Auto); self }
            #[inline] pub fn my(mut self, u: impl TwUnit) -> Self { self.push_margin(0b0101, OffsetExpr::Length(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn my_px(mut self, px: impl Px) -> Self { self.push_margin(0b0101, OffsetExpr::Length(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn mt(mut self, u: impl TwUnit) -> Self { self.push_margin(0b0001, OffsetExpr::Length(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn mt_px(mut self, px: impl Px) -> Self { self.push_margin(0b0001, OffsetExpr::Length(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn mr(mut self, u: impl TwUnit) -> Self { self.push_margin(0b0010, OffsetExpr::Length(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn mr_px(mut self, px: impl Px) -> Self { self.push_margin(0b0010, OffsetExpr::Length(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn mb(mut self, u: impl TwUnit) -> Self { self.push_margin(0b0100, OffsetExpr::Length(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn mb_px(mut self, px: impl Px) -> Self { self.push_margin(0b0100, OffsetExpr::Length(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn ml(mut self, u: impl TwUnit) -> Self { self.push_margin(0b1000, OffsetExpr::Length(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn ml_px(mut self, px: impl Px) -> Self { self.push_margin(0b1000, OffsetExpr::Length(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn ms(mut self, u: impl TwUnit) -> Self { self.push_margin_logical(0b01, OffsetExpr::Length(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn ms_px(mut self, px: impl Px) -> Self { self.push_margin_logical(0b01, OffsetExpr::Length(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn me(mut self, u: impl TwUnit) -> Self { self.push_margin_logical(0b10, OffsetExpr::Length(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn me_px(mut self, px: impl Px) -> Self { self.push_margin_logical(0b10, OffsetExpr::Length(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn space_x(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::SpaceX(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn space_x_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::SpaceX(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn space_y(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::SpaceY(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn space_y_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::SpaceY(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn space_x_reverse(mut self) -> Self { self.push_prop(PropValue::SpaceXReverse(true)); self }
            #[inline] pub fn space_y_reverse(mut self) -> Self { self.push_prop(PropValue::SpaceYReverse(true)); self }

            // --- Spacing: Gap ---
            #[inline] pub fn gap(mut self, u: impl TwUnit) -> Self { let l = LengthExpr::Px(u.to_px()); self.push_prop(PropValue::GapX(l.clone())); self.push_prop(PropValue::GapY(l)); self }
            #[inline] pub fn gap_px(mut self, px: impl Px) -> Self { let l = LengthExpr::Px(px.to_px_raw()); self.push_prop(PropValue::GapX(l.clone())); self.push_prop(PropValue::GapY(l)); self }
            #[inline] pub fn gap_x(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::GapX(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn gap_x_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::GapX(LengthExpr::Px(px.to_px_raw()))); self }
            #[inline] pub fn gap_y(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::GapY(LengthExpr::Px(u.to_px()))); self }
            #[inline] pub fn gap_y_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::GapY(LengthExpr::Px(px.to_px_raw()))); self }

            // --- Sizing (physical + logical) ---
            #[inline] pub fn w(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::Width(SizeExpr::Length(LengthExpr::Px(u.to_px())))); self }
            #[inline] pub fn w_len(mut self, len: IssLength) -> Self { self.push_prop(PropValue::Width(iss_length_to_size_expr(len, false))); self }
            #[inline] pub fn w_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::Width(SizeExpr::Length(LengthExpr::Px(px.to_px_raw())))); self }
            #[inline] pub fn w_frac(mut self, n: u16, d: u16) -> Self { self.push_prop(PropValue::Width(iss_length_to_size_expr(IssLength::Fraction(n, d), false))); self }
            #[inline] pub fn h(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::Height(SizeExpr::Length(LengthExpr::Px(u.to_px())))); self }
            #[inline] pub fn h_len(mut self, len: IssLength) -> Self { self.push_prop(PropValue::Height(iss_length_to_size_expr(len, true))); self }
            #[inline] pub fn h_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::Height(SizeExpr::Length(LengthExpr::Px(px.to_px_raw())))); self }
            #[inline] pub fn h_frac(mut self, n: u16, d: u16) -> Self { self.push_prop(PropValue::Height(iss_length_to_size_expr(IssLength::Fraction(n, d), true))); self }
            #[inline] pub fn size(mut self, u: impl TwUnit) -> Self { let l = SizeExpr::Length(LengthExpr::Px(u.to_px())); self.push_prop(PropValue::Width(l.clone())); self.push_prop(PropValue::Height(l)); self }
            #[inline] pub fn size_len(mut self, len: IssLength) -> Self { self.push_prop(PropValue::Width(iss_length_to_size_expr(len, false))); self.push_prop(PropValue::Height(iss_length_to_size_expr(len, true))); self }
            #[inline] pub fn size_px(mut self, px: impl Px) -> Self { let l = SizeExpr::Length(LengthExpr::Px(px.to_px_raw())); self.push_prop(PropValue::Width(l.clone())); self.push_prop(PropValue::Height(l)); self }
            #[inline] pub fn min_w(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::MinWidth(SizeExpr::Length(LengthExpr::Px(u.to_px())))); self }
            #[inline] pub fn min_w_len(mut self, len: IssLength) -> Self { self.push_prop(PropValue::MinWidth(iss_length_to_size_expr(len, false))); self }
            #[inline] pub fn min_w_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::MinWidth(SizeExpr::Length(LengthExpr::Px(px.to_px_raw())))); self }
            #[inline] pub fn max_w(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(u.to_px())))); self }
            #[inline] pub fn max_w_len(mut self, len: IssLength) -> Self { self.push_prop(PropValue::MaxWidth(iss_length_to_size_expr(len, false))); self }
            #[inline] pub fn max_w_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(px.to_px_raw())))); self }
            #[inline] pub fn min_h(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::MinHeight(SizeExpr::Length(LengthExpr::Px(u.to_px())))); self }
            #[inline] pub fn min_h_len(mut self, len: IssLength) -> Self { self.push_prop(PropValue::MinHeight(iss_length_to_size_expr(len, true))); self }
            #[inline] pub fn min_h_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::MinHeight(SizeExpr::Length(LengthExpr::Px(px.to_px_raw())))); self }
            #[inline] pub fn max_h(mut self, u: impl TwUnit) -> Self { self.push_prop(PropValue::MaxHeight(SizeExpr::Length(LengthExpr::Px(u.to_px())))); self }
            #[inline] pub fn max_h_len(mut self, len: IssLength) -> Self { self.push_prop(PropValue::MaxHeight(iss_length_to_size_expr(len, true))); self }
            #[inline] pub fn max_h_px(mut self, px: impl Px) -> Self { self.push_prop(PropValue::MaxHeight(SizeExpr::Length(LengthExpr::Px(px.to_px_raw())))); self }

            // Logical Sizing (horizontal writing-mode: inline=width, block=height)
            #[inline] pub fn inline_size(self, len: IssLength) -> Self { self.w_len(len) }
            #[inline] pub fn inline_u(self, u: impl TwUnit) -> Self { self.w(u) }
            #[inline] pub fn inline_px(self, px: impl Px) -> Self { self.w_px(px) }
            #[inline] pub fn inline_frac(self, n: u16, d: u16) -> Self { self.w_frac(n, d) }
            #[inline] pub fn min_inline_size(self, len: IssLength) -> Self { self.min_w_len(len) }
            #[inline] pub fn min_inline_u(self, u: impl TwUnit) -> Self { self.min_w(u) }
            #[inline] pub fn min_inline_px(self, px: impl Px) -> Self { self.min_w_px(px) }
            #[inline] pub fn max_inline_size(self, len: IssLength) -> Self { self.max_w_len(len) }
            #[inline] pub fn max_inline_u(self, u: impl TwUnit) -> Self { self.max_w(u) }
            #[inline] pub fn max_inline_px(self, px: impl Px) -> Self { self.max_w_px(px) }
            #[inline] pub fn block_size(self, len: IssLength) -> Self { self.h_len(len) }
            #[inline] pub fn block_u(self, u: impl TwUnit) -> Self { self.h(u) }
            #[inline] pub fn block_px(self, px: impl Px) -> Self { self.h_px(px) }
            #[inline] pub fn block_frac(self, n: u16, d: u16) -> Self { self.h_frac(n, d) }
            #[inline] pub fn min_block_size(self, len: IssLength) -> Self { self.min_h_len(len) }
            #[inline] pub fn min_block_u(self, u: impl TwUnit) -> Self { self.min_h(u) }
            #[inline] pub fn min_block_px(self, px: impl Px) -> Self { self.min_h_px(px) }
            #[inline] pub fn max_block_size(self, len: IssLength) -> Self { self.max_h_len(len) }
            #[inline] pub fn max_block_u(self, u: impl TwUnit) -> Self { self.max_h(u) }
            #[inline] pub fn max_block_px(self, px: impl Px) -> Self { self.max_h_px(px) }

            prop_fns! {
                w_full => PropValue::Width(SizeExpr::Length(LengthExpr::Percent(100.0)));
                w_auto => PropValue::Width(SizeExpr::Auto);
                w_min => PropValue::Width(SizeExpr::MinContent);
                w_max => PropValue::Width(SizeExpr::MaxContent);
                w_fit => PropValue::Width(SizeExpr::FitContent);
                w_screen => PropValue::Width(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Vw, 100.0)));
                w_svw => PropValue::Width(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Svw, 100.0)));
                w_lvw => PropValue::Width(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Lvw, 100.0)));
                w_dvw => PropValue::Width(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Dvw, 100.0)));
                w_3xs => PropValue::Width(SizeExpr::Length(LengthExpr::Px(256.0)));
                w_2xs => PropValue::Width(SizeExpr::Length(LengthExpr::Px(288.0)));
                w_xs => PropValue::Width(SizeExpr::Length(LengthExpr::Px(320.0)));
                w_sm => PropValue::Width(SizeExpr::Length(LengthExpr::Px(384.0)));
                w_md => PropValue::Width(SizeExpr::Length(LengthExpr::Px(448.0)));
                w_lg => PropValue::Width(SizeExpr::Length(LengthExpr::Px(512.0)));
                w_xl => PropValue::Width(SizeExpr::Length(LengthExpr::Px(576.0)));
                w_2xl => PropValue::Width(SizeExpr::Length(LengthExpr::Px(672.0)));
                w_3xl => PropValue::Width(SizeExpr::Length(LengthExpr::Px(768.0)));
                w_4xl => PropValue::Width(SizeExpr::Length(LengthExpr::Px(896.0)));
                w_5xl => PropValue::Width(SizeExpr::Length(LengthExpr::Px(1024.0)));
                w_6xl => PropValue::Width(SizeExpr::Length(LengthExpr::Px(1152.0)));
                w_7xl => PropValue::Width(SizeExpr::Length(LengthExpr::Px(1280.0)));
                w_half => PropValue::Width(SizeExpr::Length(LengthExpr::Percent(50.0)));
                w_third => PropValue::Width(SizeExpr::Length(LengthExpr::Percent((1.0_f32 / 3.0_f32) * 100.0)));
                w_two_thirds => PropValue::Width(SizeExpr::Length(LengthExpr::Percent((2.0_f32 / 3.0_f32) * 100.0)));
                w_quarter => PropValue::Width(SizeExpr::Length(LengthExpr::Percent(25.0)));
                w_three_quarters => PropValue::Width(SizeExpr::Length(LengthExpr::Percent(75.0)));
                h_full => PropValue::Height(SizeExpr::Length(LengthExpr::Percent(100.0)));
                h_auto => PropValue::Height(SizeExpr::Auto);
                h_min => PropValue::Height(SizeExpr::MinContent);
                h_max => PropValue::Height(SizeExpr::MaxContent);
                h_fit => PropValue::Height(SizeExpr::FitContent);
                h_screen => PropValue::Height(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Vh, 100.0)));
                h_svh => PropValue::Height(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Svh, 100.0)));
                h_lvh => PropValue::Height(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Lvh, 100.0)));
                h_dvh => PropValue::Height(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Dvh, 100.0)));
                min_w_full => PropValue::MinWidth(SizeExpr::Length(LengthExpr::Percent(100.0)));
                min_w_min => PropValue::MinWidth(SizeExpr::MinContent);
                min_w_max => PropValue::MinWidth(SizeExpr::MaxContent);
                min_w_fit => PropValue::MinWidth(SizeExpr::FitContent);
                max_w_full => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Percent(100.0)));
                max_w_none => PropValue::MaxWidth(SizeExpr::None);
                max_w_min => PropValue::MaxWidth(SizeExpr::MinContent);
                max_w_max => PropValue::MaxWidth(SizeExpr::MaxContent);
                max_w_fit => PropValue::MaxWidth(SizeExpr::FitContent);
                max_w_3xs => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(256.0)));
                max_w_2xs => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(288.0)));
                max_w_xs => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(320.0)));
                max_w_sm => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(384.0)));
                max_w_md => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(448.0)));
                max_w_lg => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(512.0)));
                max_w_xl => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(576.0)));
                max_w_2xl => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(672.0)));
                max_w_3xl => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(768.0)));
                max_w_4xl => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(896.0)));
                max_w_5xl => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(1024.0)));
                max_w_6xl => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(1152.0)));
                max_w_7xl => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(1280.0)));
                max_w_prose => PropValue::MaxWidth(SizeExpr::Ch(65.0));
                min_h_full => PropValue::MinHeight(SizeExpr::Length(LengthExpr::Percent(100.0)));
                min_h_screen => PropValue::MinHeight(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Vh, 100.0)));
                min_h_min => PropValue::MinHeight(SizeExpr::MinContent);
                min_h_max => PropValue::MinHeight(SizeExpr::MaxContent);
                min_h_fit => PropValue::MinHeight(SizeExpr::FitContent);
                max_h_full => PropValue::MaxHeight(SizeExpr::Length(LengthExpr::Percent(100.0)));
                max_h_none => PropValue::MaxHeight(SizeExpr::None);
                max_h_screen => PropValue::MaxHeight(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Vh, 100.0)));
                max_h_min => PropValue::MaxHeight(SizeExpr::MinContent);
                max_h_max => PropValue::MaxHeight(SizeExpr::MaxContent);
                max_h_fit => PropValue::MaxHeight(SizeExpr::FitContent);
                inline_full => PropValue::Width(SizeExpr::Length(LengthExpr::Percent(100.0)));
                inline_auto => PropValue::Width(SizeExpr::Auto);
                inline_half => PropValue::Width(SizeExpr::Length(LengthExpr::Percent(50.0)));
                inline_min => PropValue::Width(SizeExpr::MinContent);
                inline_max => PropValue::Width(SizeExpr::MaxContent);
                inline_fit => PropValue::Width(SizeExpr::FitContent);
                inline_screen => PropValue::Width(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Vw, 100.0)));
                inline_svw => PropValue::Width(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Svw, 100.0)));
                inline_lvw => PropValue::Width(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Lvw, 100.0)));
                inline_dvw => PropValue::Width(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Dvw, 100.0)));
                inline_3xs => PropValue::Width(SizeExpr::Length(LengthExpr::Px(256.0)));
                inline_2xs => PropValue::Width(SizeExpr::Length(LengthExpr::Px(288.0)));
                inline_xs => PropValue::Width(SizeExpr::Length(LengthExpr::Px(320.0)));
                inline_sm => PropValue::Width(SizeExpr::Length(LengthExpr::Px(384.0)));
                inline_md => PropValue::Width(SizeExpr::Length(LengthExpr::Px(448.0)));
                inline_lg => PropValue::Width(SizeExpr::Length(LengthExpr::Px(512.0)));
                inline_xl => PropValue::Width(SizeExpr::Length(LengthExpr::Px(576.0)));
                inline_2xl => PropValue::Width(SizeExpr::Length(LengthExpr::Px(672.0)));
                inline_3xl => PropValue::Width(SizeExpr::Length(LengthExpr::Px(768.0)));
                inline_4xl => PropValue::Width(SizeExpr::Length(LengthExpr::Px(896.0)));
                inline_5xl => PropValue::Width(SizeExpr::Length(LengthExpr::Px(1024.0)));
                inline_6xl => PropValue::Width(SizeExpr::Length(LengthExpr::Px(1152.0)));
                inline_7xl => PropValue::Width(SizeExpr::Length(LengthExpr::Px(1280.0)));
                min_inline_full => PropValue::MinWidth(SizeExpr::Length(LengthExpr::Percent(100.0)));
                min_inline_min => PropValue::MinWidth(SizeExpr::MinContent);
                min_inline_max => PropValue::MinWidth(SizeExpr::MaxContent);
                min_inline_fit => PropValue::MinWidth(SizeExpr::FitContent);
                max_inline_full => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Percent(100.0)));
                max_inline_none => PropValue::MaxWidth(SizeExpr::None);
                max_inline_min => PropValue::MaxWidth(SizeExpr::MinContent);
                max_inline_max => PropValue::MaxWidth(SizeExpr::MaxContent);
                max_inline_fit => PropValue::MaxWidth(SizeExpr::FitContent);
                max_inline_3xs => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(256.0)));
                max_inline_2xs => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(288.0)));
                max_inline_xs => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(320.0)));
                max_inline_sm => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(384.0)));
                max_inline_md => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(448.0)));
                max_inline_lg => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(512.0)));
                max_inline_xl => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(576.0)));
                max_inline_2xl => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(672.0)));
                max_inline_3xl => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(768.0)));
                max_inline_4xl => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(896.0)));
                max_inline_5xl => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(1024.0)));
                max_inline_6xl => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(1152.0)));
                max_inline_7xl => PropValue::MaxWidth(SizeExpr::Length(LengthExpr::Px(1280.0)));
                max_inline_prose => PropValue::MaxWidth(SizeExpr::Ch(65.0));
                block_full => PropValue::Height(SizeExpr::Length(LengthExpr::Percent(100.0)));
                block_auto => PropValue::Height(SizeExpr::Auto);
                block_min => PropValue::Height(SizeExpr::MinContent);
                block_max => PropValue::Height(SizeExpr::MaxContent);
                block_fit => PropValue::Height(SizeExpr::FitContent);
                block_screen => PropValue::Height(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Vh, 100.0)));
                block_svh => PropValue::Height(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Svh, 100.0)));
                block_lvh => PropValue::Height(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Lvh, 100.0)));
                block_dvh => PropValue::Height(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Dvh, 100.0)));
                min_block_full => PropValue::MinHeight(SizeExpr::Length(LengthExpr::Percent(100.0)));
                min_block_screen => PropValue::MinHeight(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Vh, 100.0)));
                min_block_min => PropValue::MinHeight(SizeExpr::MinContent);
                min_block_max => PropValue::MinHeight(SizeExpr::MaxContent);
                min_block_fit => PropValue::MinHeight(SizeExpr::FitContent);
                max_block_full => PropValue::MaxHeight(SizeExpr::Length(LengthExpr::Percent(100.0)));
                max_block_none => PropValue::MaxHeight(SizeExpr::None);
                max_block_screen => PropValue::MaxHeight(SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Vh, 100.0)));
                max_block_min => PropValue::MaxHeight(SizeExpr::MinContent);
                max_block_max => PropValue::MaxHeight(SizeExpr::MaxContent);
                max_block_fit => PropValue::MaxHeight(SizeExpr::FitContent);

                // Aspect Ratio
                aspect_square => PropValue::AspectRatio(AspectRatio::Ratio(1.0, 1.0));
                aspect_video => PropValue::AspectRatio(AspectRatio::Ratio(16.0, 9.0));
                aspect_auto => PropValue::AspectRatio(AspectRatio::Auto);

                // Columns
                columns_auto => PropValue::Columns(Columns::Auto);
                columns_3xs => PropValue::Columns(Columns::Width(256.0));
                columns_2xs => PropValue::Columns(Columns::Width(288.0));
                columns_xs => PropValue::Columns(Columns::Width(320.0));
                columns_sm => PropValue::Columns(Columns::Width(384.0));
                columns_md => PropValue::Columns(Columns::Width(448.0));
                columns_lg => PropValue::Columns(Columns::Width(512.0));
                columns_xl => PropValue::Columns(Columns::Width(576.0));
                columns_2xl => PropValue::Columns(Columns::Width(672.0));
                columns_3xl => PropValue::Columns(Columns::Width(768.0));
                columns_4xl => PropValue::Columns(Columns::Width(896.0));
                columns_5xl => PropValue::Columns(Columns::Width(1024.0));
                columns_6xl => PropValue::Columns(Columns::Width(1152.0));
                columns_7xl => PropValue::Columns(Columns::Width(1280.0));

                // Breaks
                break_after_auto => PropValue::BreakAfter(BreakEdge::Auto);
                break_after_avoid => PropValue::BreakAfter(BreakEdge::Avoid);
                break_after_all => PropValue::BreakAfter(BreakEdge::All);
                break_after_avoid_page => PropValue::BreakAfter(BreakEdge::AvoidPage);
                break_after_page => PropValue::BreakAfter(BreakEdge::Page);
                break_after_left => PropValue::BreakAfter(BreakEdge::Left);
                break_after_right => PropValue::BreakAfter(BreakEdge::Right);
                break_after_column => PropValue::BreakAfter(BreakEdge::Column);
                break_before_auto => PropValue::BreakBefore(BreakEdge::Auto);
                break_before_avoid => PropValue::BreakBefore(BreakEdge::Avoid);
                break_before_all => PropValue::BreakBefore(BreakEdge::All);
                break_before_avoid_page => PropValue::BreakBefore(BreakEdge::AvoidPage);
                break_before_page => PropValue::BreakBefore(BreakEdge::Page);
                break_before_left => PropValue::BreakBefore(BreakEdge::Left);
                break_before_right => PropValue::BreakBefore(BreakEdge::Right);
                break_before_column => PropValue::BreakBefore(BreakEdge::Column);
                break_inside_auto => PropValue::BreakInside(BreakInside::Auto);
                break_inside_avoid => PropValue::BreakInside(BreakInside::Avoid);
                break_inside_avoid_page => PropValue::BreakInside(BreakInside::AvoidPage);
                break_inside_avoid_column => PropValue::BreakInside(BreakInside::AvoidColumn);
                box_decoration_clone => PropValue::BoxDecorationBreak(BoxDecorationBreak::Clone);
                box_decoration_slice => PropValue::BoxDecorationBreak(BoxDecorationBreak::Slice);

                // Box Model, Display, Visibility, Float, Clear, Isolation, Object Fit/Pos
                box_border => PropValue::BoxSizing(BoxSizing::Border);
                box_content => PropValue::BoxSizing(BoxSizing::Content);
                block => PropValue::Display(Display::Block);
                inline_block => PropValue::Display(Display::InlineBlock);
                inline => PropValue::Display(Display::Inline);
                flex => PropValue::Display(Display::Flex);
                inline_flex => PropValue::Display(Display::InlineFlex);
                grid => PropValue::Display(Display::Grid);
                inline_grid => PropValue::Display(Display::InlineGrid);
                contents => PropValue::Display(Display::Contents);
                flow_root => PropValue::Display(Display::FlowRoot);
                table => PropValue::Display(Display::Table);
                hidden => PropValue::Display(Display::None);
                visible => PropValue::Visibility(Visibility::Visible);
                invisible => PropValue::Visibility(Visibility::Hidden);
                collapse => PropValue::Visibility(Visibility::Collapse);
                float_none => PropValue::Float(Float::None);
                float_left => PropValue::Float(Float::Left);
                float_right => PropValue::Float(Float::Right);
                float_start => PropValue::Float(Float::Start);
                float_end => PropValue::Float(Float::End);
                clear_none => PropValue::Clear(Clear::None);
                clear_left => PropValue::Clear(Clear::Left);
                clear_right => PropValue::Clear(Clear::Right);
                clear_both => PropValue::Clear(Clear::Both);
                clear_start => PropValue::Clear(Clear::Start);
                clear_end => PropValue::Clear(Clear::End);
                isolate => PropValue::Isolation(Isolation::Isolate);
                isolation_auto => PropValue::Isolation(Isolation::Auto);
                object_contain => PropValue::ObjectFit(ObjectFit::Contain);
                object_cover => PropValue::ObjectFit(ObjectFit::Cover);
                object_fill => PropValue::ObjectFit(ObjectFit::Fill);
                object_none => PropValue::ObjectFit(ObjectFit::None);
                object_scale_down => PropValue::ObjectFit(ObjectFit::ScaleDown);
                object_center => PropValue::ObjectPosition(ObjectPosition::CENTER);
                object_top => PropValue::ObjectPosition(ObjectPosition::TOP);
                object_bottom => PropValue::ObjectPosition(ObjectPosition::BOTTOM);
                object_left => PropValue::ObjectPosition(ObjectPosition::LEFT);
                object_right => PropValue::ObjectPosition(ObjectPosition::RIGHT);
                object_top_left => PropValue::ObjectPosition(ObjectPosition::TOP_LEFT);
                object_left_top => PropValue::ObjectPosition(ObjectPosition::TOP_LEFT);
                object_top_right => PropValue::ObjectPosition(ObjectPosition::TOP_RIGHT);
                object_right_top => PropValue::ObjectPosition(ObjectPosition::TOP_RIGHT);
                object_bottom_left => PropValue::ObjectPosition(ObjectPosition::BOTTOM_LEFT);
                object_left_bottom => PropValue::ObjectPosition(ObjectPosition::BOTTOM_LEFT);
                object_bottom_right => PropValue::ObjectPosition(ObjectPosition::BOTTOM_RIGHT);
                object_right_bottom => PropValue::ObjectPosition(ObjectPosition::BOTTOM_RIGHT);

                // Flexbox
                flex_row => PropValue::FlexDirection(FlexDirection::Row);
                flex_row_reverse => PropValue::FlexDirection(FlexDirection::RowReverse);
                flex_col => PropValue::FlexDirection(FlexDirection::Col);
                flex_col_reverse => PropValue::FlexDirection(FlexDirection::ColReverse);
                flex_nowrap => PropValue::FlexWrap(FlexWrap::Nowrap);
                flex_wrap => PropValue::FlexWrap(FlexWrap::Wrap);
                flex_wrap_reverse => PropValue::FlexWrap(FlexWrap::WrapReverse);
                basis_auto => PropValue::FlexBasis(SizeExpr::Auto);
                basis_full => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Percent(100.0)));
                basis_half => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Percent(50.0)));
                basis_third => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Percent((1.0_f32 / 3.0_f32) * 100.0)));
                basis_two_thirds => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Percent((2.0_f32 / 3.0_f32) * 100.0)));
                basis_quarter => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Percent(25.0)));
                basis_three_quarters => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Percent(75.0)));
                basis_3xs => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Px(256.0)));
                basis_2xs => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Px(288.0)));
                basis_xs => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Px(320.0)));
                basis_sm => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Px(384.0)));
                basis_md => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Px(448.0)));
                basis_lg => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Px(512.0)));
                basis_xl => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Px(576.0)));
                basis_2xl => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Px(672.0)));
                basis_3xl => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Px(768.0)));
                basis_4xl => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Px(896.0)));
                basis_5xl => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Px(1024.0)));
                basis_6xl => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Px(1152.0)));
                basis_7xl => PropValue::FlexBasis(SizeExpr::Length(LengthExpr::Px(1280.0)));
                grow => PropValue::FlexGrow(1.0);
                grow_0 => PropValue::FlexGrow(0.0);
                shrink => PropValue::FlexShrink(1.0);
                shrink_0 => PropValue::FlexShrink(0.0);
                order_first => PropValue::Order(-9999);
                order_last => PropValue::Order(9999);
                order_none => PropValue::Order(0);

                // Grid templates & flow
                grid_cols_none => PropValue::GridTemplateColumns(GridTemplateSpec::None);
                grid_cols_subgrid => PropValue::GridTemplateColumns(GridTemplateSpec::Subgrid);
                grid_rows_none => PropValue::GridTemplateRows(GridTemplateSpec::None);
                grid_rows_subgrid => PropValue::GridTemplateRows(GridTemplateSpec::Subgrid);
                col_start_auto => PropValue::GridColumnStart(GridLine::Auto);
                col_end_auto => PropValue::GridColumnEnd(GridLine::Auto);
                row_start_auto => PropValue::GridRowStart(GridLine::Auto);
                row_end_auto => PropValue::GridRowEnd(GridLine::Auto);
                grid_flow_row => PropValue::GridAutoFlow(GridAutoFlow::Row);
                grid_flow_col => PropValue::GridAutoFlow(GridAutoFlow::Col);
                grid_flow_dense => PropValue::GridAutoFlow(GridAutoFlow::Dense);
                grid_flow_row_dense => PropValue::GridAutoFlow(GridAutoFlow::RowDense);
                grid_flow_col_dense => PropValue::GridAutoFlow(GridAutoFlow::ColDense);
                auto_cols_auto => PropValue::GridAutoColumns(crate::storage::RefSpec::new(grid_track_to_spec(GridTrack::Auto)));
                auto_cols_min => PropValue::GridAutoColumns(crate::storage::RefSpec::new(grid_track_to_spec(GridTrack::MinContent)));
                auto_cols_max => PropValue::GridAutoColumns(crate::storage::RefSpec::new(grid_track_to_spec(GridTrack::MaxContent)));
                auto_cols_fr => PropValue::GridAutoColumns(crate::storage::RefSpec::new(grid_track_to_spec(GridTrack::MinMax(GridTrackBound::Px(0.0), GridTrackBound::Fr(1.0)))));
                auto_rows_auto => PropValue::GridAutoRows(crate::storage::RefSpec::new(grid_track_to_spec(GridTrack::Auto)));
                auto_rows_min => PropValue::GridAutoRows(crate::storage::RefSpec::new(grid_track_to_spec(GridTrack::MinContent)));
                auto_rows_max => PropValue::GridAutoRows(crate::storage::RefSpec::new(grid_track_to_spec(GridTrack::MaxContent)));
                auto_rows_fr => PropValue::GridAutoRows(crate::storage::RefSpec::new(grid_track_to_spec(GridTrack::MinMax(GridTrackBound::Px(0.0), GridTrackBound::Fr(1.0)))));

                // 2D Alignment
                justify_normal => PropValue::JustifyContent(JustifyContent::Normal);
                justify_start => PropValue::JustifyContent(JustifyContent::Start);
                justify_end => PropValue::JustifyContent(JustifyContent::End);
                justify_center => PropValue::JustifyContent(JustifyContent::Center);
                justify_between => PropValue::JustifyContent(JustifyContent::Between);
                justify_around => PropValue::JustifyContent(JustifyContent::Around);
                justify_evenly => PropValue::JustifyContent(JustifyContent::Evenly);
                justify_stretch => PropValue::JustifyContent(JustifyContent::Stretch);
                justify_items_start => PropValue::JustifyItems(JustifyItems::Start);
                justify_items_end => PropValue::JustifyItems(JustifyItems::End);
                justify_items_center => PropValue::JustifyItems(JustifyItems::Center);
                justify_items_stretch => PropValue::JustifyItems(JustifyItems::Stretch);
                justify_items_normal => PropValue::JustifyItems(JustifyItems::Normal);
                justify_self_auto => PropValue::JustifySelf(JustifySelf::Auto);
                justify_self_start => PropValue::JustifySelf(JustifySelf::Start);
                justify_self_end => PropValue::JustifySelf(JustifySelf::End);
                justify_self_center => PropValue::JustifySelf(JustifySelf::Center);
                justify_self_stretch => PropValue::JustifySelf(JustifySelf::Stretch);
                content_normal => PropValue::AlignContent(AlignContent::Normal);
                content_center => PropValue::AlignContent(AlignContent::Center);
                content_start => PropValue::AlignContent(AlignContent::Start);
                content_end => PropValue::AlignContent(AlignContent::End);
                content_between => PropValue::AlignContent(AlignContent::Between);
                content_around => PropValue::AlignContent(AlignContent::Around);
                content_evenly => PropValue::AlignContent(AlignContent::Evenly);
                content_stretch => PropValue::AlignContent(AlignContent::Stretch);
                content_baseline => PropValue::AlignContent(AlignContent::Baseline);
                items_start => PropValue::AlignItems(AlignItems::Start);
                items_end => PropValue::AlignItems(AlignItems::End);
                items_center => PropValue::AlignItems(AlignItems::Center);
                items_baseline => PropValue::AlignItems(AlignItems::Baseline);
                items_stretch => PropValue::AlignItems(AlignItems::Stretch);
                self_auto => PropValue::AlignSelf(AlignSelf::Auto);
                self_start => PropValue::AlignSelf(AlignSelf::Start);
                self_end => PropValue::AlignSelf(AlignSelf::End);
                self_center => PropValue::AlignSelf(AlignSelf::Center);
                self_stretch => PropValue::AlignSelf(AlignSelf::Stretch);
                self_baseline => PropValue::AlignSelf(AlignSelf::Baseline);

                // Overflow & Overscroll single-axis
                overflow_x_auto => PropValue::OverflowX(Overflow::Auto);
                overflow_y_auto => PropValue::OverflowY(Overflow::Auto);
                overflow_x_hidden => PropValue::OverflowX(Overflow::Hidden);
                overflow_y_hidden => PropValue::OverflowY(Overflow::Hidden);
                overflow_x_clip => PropValue::OverflowX(Overflow::Clip);
                overflow_y_clip => PropValue::OverflowY(Overflow::Clip);
                overflow_x_visible => PropValue::OverflowX(Overflow::Visible);
                overflow_y_visible => PropValue::OverflowY(Overflow::Visible);
                overflow_x_scroll => PropValue::OverflowX(Overflow::Scroll);
                overflow_y_scroll => PropValue::OverflowY(Overflow::Scroll);
                overscroll_x_auto => PropValue::OverscrollX(OverscrollBehavior::Auto);
                overscroll_x_contain => PropValue::OverscrollX(OverscrollBehavior::Contain);
                overscroll_x_none => PropValue::OverscrollX(OverscrollBehavior::None);
                overscroll_y_auto => PropValue::OverscrollY(OverscrollBehavior::Auto);
                overscroll_y_contain => PropValue::OverscrollY(OverscrollBehavior::Contain);
                overscroll_y_none => PropValue::OverscrollY(OverscrollBehavior::None);

                // Position & Z-Index
                pos_static => PropValue::Position(Position::Static);
                relative => PropValue::Position(Position::Relative);
                absolute => PropValue::Position(Position::Absolute);
                fixed => PropValue::Position(Position::Fixed);
                sticky => PropValue::Position(Position::Sticky);
                top_half => PropValue::InsetTop(OffsetExpr::Length(LengthExpr::Percent(50.0)));
                top_auto => PropValue::InsetTop(OffsetExpr::Auto);
                right_half => PropValue::InsetRight(OffsetExpr::Length(LengthExpr::Percent(50.0)));
                right_auto => PropValue::InsetRight(OffsetExpr::Auto);
                bottom_half => PropValue::InsetBottom(OffsetExpr::Length(LengthExpr::Percent(50.0)));
                bottom_auto => PropValue::InsetBottom(OffsetExpr::Auto);
                left_half => PropValue::InsetLeft(OffsetExpr::Length(LengthExpr::Percent(50.0)));
                left_auto => PropValue::InsetLeft(OffsetExpr::Auto);
                z_auto => PropValue::ZIndex(ZIndex::Auto);
                z_0 => PropValue::ZIndex(ZIndex::Value(0));
                z_10 => PropValue::ZIndex(ZIndex::Value(10));
                z_20 => PropValue::ZIndex(ZIndex::Value(20));
                z_30 => PropValue::ZIndex(ZIndex::Value(30));
                z_40 => PropValue::ZIndex(ZIndex::Value(40));
                z_50 => PropValue::ZIndex(ZIndex::Value(50));
                neg_z_10 => PropValue::ZIndex(ZIndex::Value(-10));
                neg_z_20 => PropValue::ZIndex(ZIndex::Value(-20));
                neg_z_30 => PropValue::ZIndex(ZIndex::Value(-30));
                neg_z_40 => PropValue::ZIndex(ZIndex::Value(-40));
                neg_z_50 => PropValue::ZIndex(ZIndex::Value(-50));

                // Ring & Divide
                ring => PropValue::Ring(crate::storage::RefSpec::new(RingDecl { width: Some(LengthExpr::Px(1.0)), ..RingDecl::empty() }));
                ring_0 => PropValue::Ring(crate::storage::RefSpec::new(RingDecl { width: Some(LengthExpr::Px(0.0)), ..RingDecl::empty() }));
                ring_1 => PropValue::Ring(crate::storage::RefSpec::new(RingDecl { width: Some(LengthExpr::Px(1.0)), ..RingDecl::empty() }));
                ring_2 => PropValue::Ring(crate::storage::RefSpec::new(RingDecl { width: Some(LengthExpr::Px(2.0)), ..RingDecl::empty() }));
                ring_4 => PropValue::Ring(crate::storage::RefSpec::new(RingDecl { width: Some(LengthExpr::Px(4.0)), ..RingDecl::empty() }));
                divide_y => PropValue::DivideY(Some(LengthExpr::Px(1.0)));
                divide_y_0 => PropValue::DivideY(Some(LengthExpr::Px(0.0)));
                divide_y_2 => PropValue::DivideY(Some(LengthExpr::Px(2.0)));
                divide_y_4 => PropValue::DivideY(Some(LengthExpr::Px(4.0)));
                divide_x => PropValue::DivideX(Some(LengthExpr::Px(1.0)));
                divide_x_0 => PropValue::DivideX(Some(LengthExpr::Px(0.0)));
                divide_x_2 => PropValue::DivideX(Some(LengthExpr::Px(2.0)));
                divide_x_4 => PropValue::DivideX(Some(LengthExpr::Px(4.0)));
            }

            #[inline]
            pub fn start_auto(mut self) -> Self {
                self.push_dir_prop(DirMask::Ltr, PropValue::InsetLeft(OffsetExpr::Auto));
                self.push_dir_prop(DirMask::Rtl, PropValue::InsetRight(OffsetExpr::Auto));
                self
            }

            #[inline]
            pub fn end_auto(mut self) -> Self {
                self.push_dir_prop(DirMask::Ltr, PropValue::InsetRight(OffsetExpr::Auto));
                self.push_dir_prop(DirMask::Rtl, PropValue::InsetLeft(OffsetExpr::Auto));
                self
            }
        }
    };
}

impl_layout_builders!(IssStyle);
impl_layout_builders!(VariantBuilder);
