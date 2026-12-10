//! Typed builder methods for spacing, sizing, layout, flexbox, grid, positioning, and borders/radii.

use crate::parser::StyleSink;
use crate::style::*;
use super::{Px, TwUnit, VariantBuilder};

macro_rules! impl_layout_builders {
    ($target:ty) => {
        impl $target {
            // --- Spacing: Padding ---
            #[inline] pub fn p(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Pad { mask: 0b1111, px: u.to_px() }); self }
            #[inline] pub fn p_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Pad { mask: 0b1111, px: px.to_px_raw() }); self }
            #[inline] pub fn px(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Pad { mask: 0b1010, px: u.to_px() }); self }
            #[inline] pub fn px_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Pad { mask: 0b1010, px: px.to_px_raw() }); self }
            #[inline] pub fn py(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Pad { mask: 0b0101, px: u.to_px() }); self }
            #[inline] pub fn py_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Pad { mask: 0b0101, px: px.to_px_raw() }); self }
            #[inline] pub fn pt(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Pad { mask: 0b0001, px: u.to_px() }); self }
            #[inline] pub fn pt_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Pad { mask: 0b0001, px: px.to_px_raw() }); self }
            #[inline] pub fn pr(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Pad { mask: 0b0010, px: u.to_px() }); self }
            #[inline] pub fn pr_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Pad { mask: 0b0010, px: px.to_px_raw() }); self }
            #[inline] pub fn pb(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Pad { mask: 0b0100, px: u.to_px() }); self }
            #[inline] pub fn pb_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Pad { mask: 0b0100, px: px.to_px_raw() }); self }
            #[inline] pub fn pl(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Pad { mask: 0b1000, px: u.to_px() }); self }
            #[inline] pub fn pl_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Pad { mask: 0b1000, px: px.to_px_raw() }); self }
            #[inline] pub fn ps(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::PadLogical { mask: 0b01, px: u.to_px() }); self }
            #[inline] pub fn ps_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::PadLogical { mask: 0b01, px: px.to_px_raw() }); self }
            #[inline] pub fn pe(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::PadLogical { mask: 0b10, px: u.to_px() }); self }
            #[inline] pub fn pe_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::PadLogical { mask: 0b10, px: px.to_px_raw() }); self }

            // --- Spacing: Margin (physical + logical, positive + negative, auto) ---
            #[inline] pub fn m(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Margin { mask: 0b11111, px: u.to_px() }); self }
            #[inline] pub fn m_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Margin { mask: 0b11111, px: px.to_px_raw() }); self }
            #[inline] pub fn mx(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Margin { mask: 0b11010, px: u.to_px() }); self }
            #[inline] pub fn mx_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Margin { mask: 0b11010, px: px.to_px_raw() }); self }
            #[inline] pub fn m_auto(mut self) -> Self { self.push_op(StyleOp::MarginAuto(0b1111)); self }
            #[inline] pub fn mx_auto(mut self) -> Self { self.push_op(StyleOp::MarginXAuto); self }
            #[inline] pub fn my_auto(mut self) -> Self { self.push_op(StyleOp::MarginAuto(0b0101)); self }
            #[inline] pub fn mt_auto(mut self) -> Self { self.push_op(StyleOp::MarginAuto(0b0001)); self }
            #[inline] pub fn mr_auto(mut self) -> Self { self.push_op(StyleOp::MarginAuto(0b0010)); self }
            #[inline] pub fn mb_auto(mut self) -> Self { self.push_op(StyleOp::MarginAuto(0b0100)); self }
            #[inline] pub fn ml_auto(mut self) -> Self { self.push_op(StyleOp::MarginAuto(0b1000)); self }
            #[inline] pub fn ms_auto(mut self) -> Self { self.push_op(StyleOp::MarginAutoLogical(0b01)); self }
            #[inline] pub fn me_auto(mut self) -> Self { self.push_op(StyleOp::MarginAutoLogical(0b10)); self }
            #[inline] pub fn my(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Margin { mask: 0b00101, px: u.to_px() }); self }
            #[inline] pub fn my_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Margin { mask: 0b00101, px: px.to_px_raw() }); self }
            #[inline] pub fn mt(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Margin { mask: 0b00001, px: u.to_px() }); self }
            #[inline] pub fn mt_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Margin { mask: 0b00001, px: px.to_px_raw() }); self }
            #[inline] pub fn mr(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Margin { mask: 0b0010, px: u.to_px() }); self }
            #[inline] pub fn mr_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Margin { mask: 0b0010, px: px.to_px_raw() }); self }
            #[inline] pub fn mb(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Margin { mask: 0b0100, px: u.to_px() }); self }
            #[inline] pub fn mb_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Margin { mask: 0b0100, px: px.to_px_raw() }); self }
            #[inline] pub fn ml(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Margin { mask: 0b1000, px: u.to_px() }); self }
            #[inline] pub fn ml_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Margin { mask: 0b1000, px: px.to_px_raw() }); self }
            #[inline] pub fn ms(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MarginLogical { mask: 0b01, px: u.to_px() }); self }
            #[inline] pub fn ms_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MarginLogical { mask: 0b01, px: px.to_px_raw() }); self }
            #[inline] pub fn me(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MarginLogical { mask: 0b10, px: u.to_px() }); self }
            #[inline] pub fn me_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MarginLogical { mask: 0b10, px: px.to_px_raw() }); self }
            #[inline] pub fn space_x(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::SpaceX(u.to_px())); self }
            #[inline] pub fn space_x_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::SpaceX(px.to_px_raw())); self }
            #[inline] pub fn space_y(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::SpaceY(u.to_px())); self }
            #[inline] pub fn space_y_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::SpaceY(px.to_px_raw())); self }
            #[inline] pub fn space_x_reverse(mut self) -> Self { self.push_op(StyleOp::SpaceXReverse); self }
            #[inline] pub fn space_y_reverse(mut self) -> Self { self.push_op(StyleOp::SpaceYReverse); self }

            // --- Spacing: Gap ---
            #[inline] pub fn gap(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Gap { mask: 0b11, px: u.to_px() }); self }
            #[inline] pub fn gap_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Gap { mask: 0b11, px: px.to_px_raw() }); self }
            #[inline] pub fn gap_x(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Gap { mask: 0b01, px: u.to_px() }); self }
            #[inline] pub fn gap_x_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Gap { mask: 0b01, px: px.to_px_raw() }); self }
            #[inline] pub fn gap_y(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Gap { mask: 0b10, px: u.to_px() }); self }
            #[inline] pub fn gap_y_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Gap { mask: 0b10, px: px.to_px_raw() }); self }

            // --- Sizing (physical + logical) ---
            #[inline] pub fn w(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Width(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn w_len(mut self, len: IssLength) -> Self { self.push_op(StyleOp::Width(len)); self }
            #[inline] pub fn w_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Width(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn w_frac(mut self, n: u16, d: u16) -> Self { self.push_op(StyleOp::Width(IssLength::Fraction(n, d))); self }
            #[inline] pub fn h(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Height(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn h_len(mut self, len: IssLength) -> Self { self.push_op(StyleOp::Height(len)); self }
            #[inline] pub fn h_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Height(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn h_frac(mut self, n: u16, d: u16) -> Self { self.push_op(StyleOp::Height(IssLength::Fraction(n, d))); self }
            #[inline] pub fn size(mut self, u: impl TwUnit) -> Self { let l = IssLength::Px(u.to_px()); self.push_op_with_order(StyleOp::Width(l), PropertyOrder::SIZE_SHORTHAND); self.push_op_with_order(StyleOp::Height(l), PropertyOrder::SIZE_SHORTHAND); self }
            #[inline] pub fn size_len(mut self, len: IssLength) -> Self { self.push_op_with_order(StyleOp::Width(len), PropertyOrder::SIZE_SHORTHAND); self.push_op_with_order(StyleOp::Height(len), PropertyOrder::SIZE_SHORTHAND); self }
            #[inline] pub fn size_px(mut self, px: impl Px) -> Self { let l = IssLength::Px(px.to_px_raw()); self.push_op_with_order(StyleOp::Width(l), PropertyOrder::SIZE_SHORTHAND); self.push_op_with_order(StyleOp::Height(l), PropertyOrder::SIZE_SHORTHAND); self }
            #[inline] pub fn min_w(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MinWidth(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn min_w_len(mut self, len: IssLength) -> Self { self.push_op(StyleOp::MinWidth(len)); self }
            #[inline] pub fn min_w_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MinWidth(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn max_w(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MaxWidth(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn max_w_len(mut self, len: IssLength) -> Self { self.push_op(StyleOp::MaxWidth(len)); self }
            #[inline] pub fn max_w_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaxWidth(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn min_h(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MinHeight(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn min_h_len(mut self, len: IssLength) -> Self { self.push_op(StyleOp::MinHeight(len)); self }
            #[inline] pub fn min_h_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MinHeight(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn max_h(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MaxHeight(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn max_h_len(mut self, len: IssLength) -> Self { self.push_op(StyleOp::MaxHeight(len)); self }
            #[inline] pub fn max_h_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaxHeight(IssLength::Px(px.to_px_raw()))); self }

            // Logical Sizing (#52..#57)
            #[inline] pub fn inline_size(mut self, len: IssLength) -> Self { self.push_op(StyleOp::InlineSize(len)); self }
            #[inline] pub fn inline_u(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::InlineSize(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn inline_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::InlineSize(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn inline_frac(mut self, n: u16, d: u16) -> Self { self.push_op(StyleOp::InlineSize(IssLength::Fraction(n, d))); self }
            #[inline] pub fn min_inline_size(mut self, len: IssLength) -> Self { self.push_op(StyleOp::MinInlineSize(len)); self }
            #[inline] pub fn min_inline_u(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MinInlineSize(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn min_inline_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MinInlineSize(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn max_inline_size(mut self, len: IssLength) -> Self { self.push_op(StyleOp::MaxInlineSize(len)); self }
            #[inline] pub fn max_inline_u(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MaxInlineSize(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn max_inline_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaxInlineSize(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn block_size(mut self, len: IssLength) -> Self { self.push_op(StyleOp::BlockSize(len)); self }
            #[inline] pub fn block_u(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::BlockSize(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn block_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::BlockSize(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn block_frac(mut self, n: u16, d: u16) -> Self { self.push_op(StyleOp::BlockSize(IssLength::Fraction(n, d))); self }
            #[inline] pub fn min_block_size(mut self, len: IssLength) -> Self { self.push_op(StyleOp::MinBlockSize(len)); self }
            #[inline] pub fn min_block_u(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MinBlockSize(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn min_block_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MinBlockSize(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn max_block_size(mut self, len: IssLength) -> Self { self.push_op(StyleOp::MaxBlockSize(len)); self }
            #[inline] pub fn max_block_u(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MaxBlockSize(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn max_block_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaxBlockSize(IssLength::Px(px.to_px_raw()))); self }

            op_fns! {
                w_full => StyleOp::Width(IssLength::Full);
                w_auto => StyleOp::Width(IssLength::Auto);
                w_min => StyleOp::Width(IssLength::MinContent);
                w_max => StyleOp::Width(IssLength::MaxContent);
                w_fit => StyleOp::Width(IssLength::FitContent);
                w_screen => StyleOp::Width(IssLength::Screen);
                w_svw => StyleOp::Width(IssLength::Svw);
                w_lvw => StyleOp::Width(IssLength::Lvw);
                w_dvw => StyleOp::Width(IssLength::Dvw);
                w_3xs => StyleOp::Width(IssLength::Px(256.0));
                w_2xs => StyleOp::Width(IssLength::Px(288.0));
                w_xs => StyleOp::Width(IssLength::Px(320.0));
                w_sm => StyleOp::Width(IssLength::Px(384.0));
                w_md => StyleOp::Width(IssLength::Px(448.0));
                w_lg => StyleOp::Width(IssLength::Px(512.0));
                w_xl => StyleOp::Width(IssLength::Px(576.0));
                w_2xl => StyleOp::Width(IssLength::Px(672.0));
                w_3xl => StyleOp::Width(IssLength::Px(768.0));
                w_4xl => StyleOp::Width(IssLength::Px(896.0));
                w_5xl => StyleOp::Width(IssLength::Px(1024.0));
                w_6xl => StyleOp::Width(IssLength::Px(1152.0));
                w_7xl => StyleOp::Width(IssLength::Px(1280.0));
                w_half => StyleOp::Width(IssLength::Fraction(1, 2));
                w_third => StyleOp::Width(IssLength::Fraction(1, 3));
                w_two_thirds => StyleOp::Width(IssLength::Fraction(2, 3));
                w_quarter => StyleOp::Width(IssLength::Fraction(1, 4));
                w_three_quarters => StyleOp::Width(IssLength::Fraction(3, 4));
                h_full => StyleOp::Height(IssLength::Full);
                h_auto => StyleOp::Height(IssLength::Auto);
                h_min => StyleOp::Height(IssLength::MinContent);
                h_max => StyleOp::Height(IssLength::MaxContent);
                h_fit => StyleOp::Height(IssLength::FitContent);
                h_screen => StyleOp::Height(IssLength::Screen);
                h_svh => StyleOp::Height(IssLength::Svh);
                h_lvh => StyleOp::Height(IssLength::Lvh);
                h_dvh => StyleOp::Height(IssLength::Dvh);
                min_w_full => StyleOp::MinWidth(IssLength::Full);
                min_w_min => StyleOp::MinWidth(IssLength::MinContent);
                min_w_max => StyleOp::MinWidth(IssLength::MaxContent);
                min_w_fit => StyleOp::MinWidth(IssLength::FitContent);
                max_w_full => StyleOp::MaxWidth(IssLength::Full);
                max_w_none => StyleOp::MaxWidth(IssLength::Auto);
                max_w_min => StyleOp::MaxWidth(IssLength::MinContent);
                max_w_max => StyleOp::MaxWidth(IssLength::MaxContent);
                max_w_fit => StyleOp::MaxWidth(IssLength::FitContent);
                max_w_3xs => StyleOp::MaxWidth(IssLength::Px(256.0));
                max_w_2xs => StyleOp::MaxWidth(IssLength::Px(288.0));
                max_w_xs => StyleOp::MaxWidth(IssLength::Px(320.0));
                max_w_sm => StyleOp::MaxWidth(IssLength::Px(384.0));
                max_w_md => StyleOp::MaxWidth(IssLength::Px(448.0));
                max_w_lg => StyleOp::MaxWidth(IssLength::Px(512.0));
                max_w_xl => StyleOp::MaxWidth(IssLength::Px(576.0));
                max_w_2xl => StyleOp::MaxWidth(IssLength::Px(672.0));
                max_w_3xl => StyleOp::MaxWidth(IssLength::Px(768.0));
                max_w_4xl => StyleOp::MaxWidth(IssLength::Px(896.0));
                max_w_5xl => StyleOp::MaxWidth(IssLength::Px(1024.0));
                max_w_6xl => StyleOp::MaxWidth(IssLength::Px(1152.0));
                max_w_7xl => StyleOp::MaxWidth(IssLength::Px(1280.0));
                max_w_prose => StyleOp::MaxWidth(IssLength::Ch(65.0));
                min_h_full => StyleOp::MinHeight(IssLength::Full);
                min_h_screen => StyleOp::MinHeight(IssLength::Screen);
                min_h_min => StyleOp::MinHeight(IssLength::MinContent);
                min_h_max => StyleOp::MinHeight(IssLength::MaxContent);
                min_h_fit => StyleOp::MinHeight(IssLength::FitContent);
                max_h_full => StyleOp::MaxHeight(IssLength::Full);
                max_h_none => StyleOp::MaxHeight(IssLength::Auto);
                max_h_screen => StyleOp::MaxHeight(IssLength::Screen);
                max_h_min => StyleOp::MaxHeight(IssLength::MinContent);
                max_h_max => StyleOp::MaxHeight(IssLength::MaxContent);
                max_h_fit => StyleOp::MaxHeight(IssLength::FitContent);
                inline_full => StyleOp::InlineSize(IssLength::Full);
                inline_auto => StyleOp::InlineSize(IssLength::Auto);
                inline_half => StyleOp::InlineSize(IssLength::Fraction(1, 2));
                inline_min => StyleOp::InlineSize(IssLength::MinContent);
                inline_max => StyleOp::InlineSize(IssLength::MaxContent);
                inline_fit => StyleOp::InlineSize(IssLength::FitContent);
                inline_screen => StyleOp::InlineSize(IssLength::Screen);
                inline_svw => StyleOp::InlineSize(IssLength::Svw);
                inline_lvw => StyleOp::InlineSize(IssLength::Lvw);
                inline_dvw => StyleOp::InlineSize(IssLength::Dvw);
                inline_3xs => StyleOp::InlineSize(IssLength::Px(256.0));
                inline_2xs => StyleOp::InlineSize(IssLength::Px(288.0));
                inline_xs => StyleOp::InlineSize(IssLength::Px(320.0));
                inline_sm => StyleOp::InlineSize(IssLength::Px(384.0));
                inline_md => StyleOp::InlineSize(IssLength::Px(448.0));
                inline_lg => StyleOp::InlineSize(IssLength::Px(512.0));
                inline_xl => StyleOp::InlineSize(IssLength::Px(576.0));
                inline_2xl => StyleOp::InlineSize(IssLength::Px(672.0));
                inline_3xl => StyleOp::InlineSize(IssLength::Px(768.0));
                inline_4xl => StyleOp::InlineSize(IssLength::Px(896.0));
                inline_5xl => StyleOp::InlineSize(IssLength::Px(1024.0));
                inline_6xl => StyleOp::InlineSize(IssLength::Px(1152.0));
                inline_7xl => StyleOp::InlineSize(IssLength::Px(1280.0));
                min_inline_full => StyleOp::MinInlineSize(IssLength::Full);
                min_inline_min => StyleOp::MinInlineSize(IssLength::MinContent);
                min_inline_max => StyleOp::MinInlineSize(IssLength::MaxContent);
                min_inline_fit => StyleOp::MinInlineSize(IssLength::FitContent);
                max_inline_full => StyleOp::MaxInlineSize(IssLength::Full);
                max_inline_none => StyleOp::MaxInlineSize(IssLength::Auto);
                max_inline_min => StyleOp::MaxInlineSize(IssLength::MinContent);
                max_inline_max => StyleOp::MaxInlineSize(IssLength::MaxContent);
                max_inline_fit => StyleOp::MaxInlineSize(IssLength::FitContent);
                max_inline_3xs => StyleOp::MaxInlineSize(IssLength::Px(256.0));
                max_inline_2xs => StyleOp::MaxInlineSize(IssLength::Px(288.0));
                max_inline_xs => StyleOp::MaxInlineSize(IssLength::Px(320.0));
                max_inline_sm => StyleOp::MaxInlineSize(IssLength::Px(384.0));
                max_inline_md => StyleOp::MaxInlineSize(IssLength::Px(448.0));
                max_inline_lg => StyleOp::MaxInlineSize(IssLength::Px(512.0));
                max_inline_xl => StyleOp::MaxInlineSize(IssLength::Px(576.0));
                max_inline_2xl => StyleOp::MaxInlineSize(IssLength::Px(672.0));
                max_inline_3xl => StyleOp::MaxInlineSize(IssLength::Px(768.0));
                max_inline_4xl => StyleOp::MaxInlineSize(IssLength::Px(896.0));
                max_inline_5xl => StyleOp::MaxInlineSize(IssLength::Px(1024.0));
                max_inline_6xl => StyleOp::MaxInlineSize(IssLength::Px(1152.0));
                max_inline_7xl => StyleOp::MaxInlineSize(IssLength::Px(1280.0));
                max_inline_prose => StyleOp::MaxInlineSize(IssLength::Ch(65.0));
                block_full => StyleOp::BlockSize(IssLength::Full);
                block_auto => StyleOp::BlockSize(IssLength::Auto);
                block_min => StyleOp::BlockSize(IssLength::MinContent);
                block_max => StyleOp::BlockSize(IssLength::MaxContent);
                block_fit => StyleOp::BlockSize(IssLength::FitContent);
                block_screen => StyleOp::BlockSize(IssLength::Screen);
                block_svh => StyleOp::BlockSize(IssLength::Svh);
                block_lvh => StyleOp::BlockSize(IssLength::Lvh);
                block_dvh => StyleOp::BlockSize(IssLength::Dvh);
                min_block_full => StyleOp::MinBlockSize(IssLength::Full);
                min_block_screen => StyleOp::MinBlockSize(IssLength::Screen);
                min_block_min => StyleOp::MinBlockSize(IssLength::MinContent);
                min_block_max => StyleOp::MinBlockSize(IssLength::MaxContent);
                min_block_fit => StyleOp::MinBlockSize(IssLength::FitContent);
                max_block_full => StyleOp::MaxBlockSize(IssLength::Full);
                max_block_none => StyleOp::MaxBlockSize(IssLength::Auto);
                max_block_screen => StyleOp::MaxBlockSize(IssLength::Screen);
                max_block_min => StyleOp::MaxBlockSize(IssLength::MinContent);
                max_block_max => StyleOp::MaxBlockSize(IssLength::MaxContent);
                max_block_fit => StyleOp::MaxBlockSize(IssLength::FitContent);

                // Aspect Ratio
                aspect_square => StyleOp::AspectRatio(AspectRatio::Ratio(1.0, 1.0));
                aspect_video => StyleOp::AspectRatio(AspectRatio::Ratio(16.0, 9.0));
                aspect_auto => StyleOp::AspectRatio(AspectRatio::Auto);

                // Columns
                columns_auto => StyleOp::Columns(Columns::Auto);
                columns_3xs => StyleOp::Columns(Columns::Width(256.0));
                columns_2xs => StyleOp::Columns(Columns::Width(288.0));
                columns_xs => StyleOp::Columns(Columns::Width(320.0));
                columns_sm => StyleOp::Columns(Columns::Width(384.0));
                columns_md => StyleOp::Columns(Columns::Width(448.0));
                columns_lg => StyleOp::Columns(Columns::Width(512.0));
                columns_xl => StyleOp::Columns(Columns::Width(576.0));
                columns_2xl => StyleOp::Columns(Columns::Width(672.0));
                columns_3xl => StyleOp::Columns(Columns::Width(768.0));
                columns_4xl => StyleOp::Columns(Columns::Width(896.0));
                columns_5xl => StyleOp::Columns(Columns::Width(1024.0));
                columns_6xl => StyleOp::Columns(Columns::Width(1152.0));
                columns_7xl => StyleOp::Columns(Columns::Width(1280.0));

                // Breaks
                break_after_auto => StyleOp::BreakAfter(BreakEdge::Auto);
                break_after_avoid => StyleOp::BreakAfter(BreakEdge::Avoid);
                break_after_all => StyleOp::BreakAfter(BreakEdge::All);
                break_after_avoid_page => StyleOp::BreakAfter(BreakEdge::AvoidPage);
                break_after_page => StyleOp::BreakAfter(BreakEdge::Page);
                break_after_left => StyleOp::BreakAfter(BreakEdge::Left);
                break_after_right => StyleOp::BreakAfter(BreakEdge::Right);
                break_after_column => StyleOp::BreakAfter(BreakEdge::Column);
                break_before_auto => StyleOp::BreakBefore(BreakEdge::Auto);
                break_before_avoid => StyleOp::BreakBefore(BreakEdge::Avoid);
                break_before_all => StyleOp::BreakBefore(BreakEdge::All);
                break_before_avoid_page => StyleOp::BreakBefore(BreakEdge::AvoidPage);
                break_before_page => StyleOp::BreakBefore(BreakEdge::Page);
                break_before_left => StyleOp::BreakBefore(BreakEdge::Left);
                break_before_right => StyleOp::BreakBefore(BreakEdge::Right);
                break_before_column => StyleOp::BreakBefore(BreakEdge::Column);
                break_inside_auto => StyleOp::BreakInside(BreakInside::Auto);
                break_inside_avoid => StyleOp::BreakInside(BreakInside::Avoid);
                break_inside_avoid_page => StyleOp::BreakInside(BreakInside::AvoidPage);
                break_inside_avoid_column => StyleOp::BreakInside(BreakInside::AvoidColumn);
                box_decoration_clone => StyleOp::BoxDecorationBreak(BoxDecorationBreak::Clone);
                box_decoration_slice => StyleOp::BoxDecorationBreak(BoxDecorationBreak::Slice);

                // Box Model, Display, Visibility, Float, Clear, Isolation, Object Fit/Pos
                box_border => StyleOp::BoxSizing(BoxSizing::Border);
                box_content => StyleOp::BoxSizing(BoxSizing::Content);
                block => StyleOp::Display(Display::Block);
                inline_block => StyleOp::Display(Display::InlineBlock);
                inline => StyleOp::Display(Display::Inline);
                flex => StyleOp::Display(Display::Flex);
                inline_flex => StyleOp::Display(Display::InlineFlex);
                grid => StyleOp::Display(Display::Grid);
                inline_grid => StyleOp::Display(Display::InlineGrid);
                contents => StyleOp::Display(Display::Contents);
                hidden => StyleOp::Display(Display::None);
                visible => StyleOp::Visibility(Visibility::Visible);
                invisible => StyleOp::Visibility(Visibility::Hidden);
                collapse => StyleOp::Visibility(Visibility::Collapse);
                float_none => StyleOp::Float(Float::None);
                float_left => StyleOp::Float(Float::Left);
                float_right => StyleOp::Float(Float::Right);
                float_start => StyleOp::Float(Float::Start);
                float_end => StyleOp::Float(Float::End);
                clear_none => StyleOp::Clear(Clear::None);
                clear_left => StyleOp::Clear(Clear::Left);
                clear_right => StyleOp::Clear(Clear::Right);
                clear_both => StyleOp::Clear(Clear::Both);
                clear_start => StyleOp::Clear(Clear::Start);
                clear_end => StyleOp::Clear(Clear::End);
                isolate => StyleOp::Isolation(Isolation::Isolate);
                isolation_auto => StyleOp::Isolation(Isolation::Auto);
                object_contain => StyleOp::ObjectFit(ObjectFit::Contain);
                object_cover => StyleOp::ObjectFit(ObjectFit::Cover);
                object_fill => StyleOp::ObjectFit(ObjectFit::Fill);
                object_none => StyleOp::ObjectFit(ObjectFit::None);
                object_scale_down => StyleOp::ObjectFit(ObjectFit::ScaleDown);
                object_center => StyleOp::ObjectPosition(ObjectPosition::Center);
                object_top => StyleOp::ObjectPosition(ObjectPosition::Top);
                object_bottom => StyleOp::ObjectPosition(ObjectPosition::Bottom);
                object_left => StyleOp::ObjectPosition(ObjectPosition::Left);
                object_right => StyleOp::ObjectPosition(ObjectPosition::Right);
                object_top_left => StyleOp::ObjectPosition(ObjectPosition::TopLeft);
                object_left_top => StyleOp::ObjectPosition(ObjectPosition::TopLeft);
                object_top_right => StyleOp::ObjectPosition(ObjectPosition::TopRight);
                object_right_top => StyleOp::ObjectPosition(ObjectPosition::TopRight);
                object_bottom_left => StyleOp::ObjectPosition(ObjectPosition::BottomLeft);
                object_left_bottom => StyleOp::ObjectPosition(ObjectPosition::BottomLeft);
                object_bottom_right => StyleOp::ObjectPosition(ObjectPosition::BottomRight);
                object_right_bottom => StyleOp::ObjectPosition(ObjectPosition::BottomRight);

                // Flexbox
                flex_row => StyleOp::FlexDirection(FlexDirection::Row);
                flex_row_reverse => StyleOp::FlexDirection(FlexDirection::RowReverse);
                flex_col => StyleOp::FlexDirection(FlexDirection::Col);
                flex_col_reverse => StyleOp::FlexDirection(FlexDirection::ColReverse);
                flex_nowrap => StyleOp::FlexWrap(FlexWrap::Nowrap);
                flex_wrap => StyleOp::FlexWrap(FlexWrap::Wrap);
                flex_wrap_reverse => StyleOp::FlexWrap(FlexWrap::WrapReverse);
                basis_auto => StyleOp::FlexBasis(IssLength::Auto);
                basis_full => StyleOp::FlexBasis(IssLength::Full);
                basis_half => StyleOp::FlexBasis(IssLength::Fraction(1, 2));
                basis_third => StyleOp::FlexBasis(IssLength::Fraction(1, 3));
                basis_two_thirds => StyleOp::FlexBasis(IssLength::Fraction(2, 3));
                basis_quarter => StyleOp::FlexBasis(IssLength::Fraction(1, 4));
                basis_three_quarters => StyleOp::FlexBasis(IssLength::Fraction(3, 4));
                basis_3xs => StyleOp::FlexBasis(IssLength::Px(256.0));
                basis_2xs => StyleOp::FlexBasis(IssLength::Px(288.0));
                basis_xs => StyleOp::FlexBasis(IssLength::Px(320.0));
                basis_sm => StyleOp::FlexBasis(IssLength::Px(384.0));
                basis_md => StyleOp::FlexBasis(IssLength::Px(448.0));
                basis_lg => StyleOp::FlexBasis(IssLength::Px(512.0));
                basis_xl => StyleOp::FlexBasis(IssLength::Px(576.0));
                basis_2xl => StyleOp::FlexBasis(IssLength::Px(672.0));
                basis_3xl => StyleOp::FlexBasis(IssLength::Px(768.0));
                basis_4xl => StyleOp::FlexBasis(IssLength::Px(896.0));
                basis_5xl => StyleOp::FlexBasis(IssLength::Px(1024.0));
                basis_6xl => StyleOp::FlexBasis(IssLength::Px(1152.0));
                basis_7xl => StyleOp::FlexBasis(IssLength::Px(1280.0));
                grow => StyleOp::FlexGrow(1.0);
                grow_0 => StyleOp::FlexGrow(0.0);
                shrink => StyleOp::FlexShrink(1.0);
                shrink_0 => StyleOp::FlexShrink(0.0);
                order_first => StyleOp::Order(-9999);
                order_last => StyleOp::Order(9999);
                order_none => StyleOp::Order(0);

                // Grid templates & flow
                grid_cols_none => StyleOp::GridColsNone;
                grid_cols_subgrid => StyleOp::GridColsSubgrid;
                grid_rows_none => StyleOp::GridRowsNone;
                grid_rows_subgrid => StyleOp::GridRowsSubgrid;
                col_start_auto => StyleOp::GridColStart(GridLine::Auto);
                col_end_auto => StyleOp::GridColEnd(GridLine::Auto);
                row_start_auto => StyleOp::GridRowStart(GridLine::Auto);
                row_end_auto => StyleOp::GridRowEnd(GridLine::Auto);
                grid_flow_row => StyleOp::GridAutoFlow(GridAutoFlow::Row);
                grid_flow_col => StyleOp::GridAutoFlow(GridAutoFlow::Col);
                grid_flow_dense => StyleOp::GridAutoFlow(GridAutoFlow::Dense);
                grid_flow_row_dense => StyleOp::GridAutoFlow(GridAutoFlow::RowDense);
                grid_flow_col_dense => StyleOp::GridAutoFlow(GridAutoFlow::ColDense);
                auto_cols_auto => StyleOp::GridAutoColumns(CompactGridTrack::from_track(GridTrack::Auto));
                auto_cols_min => StyleOp::GridAutoColumns(CompactGridTrack::from_track(GridTrack::MinContent));
                auto_cols_max => StyleOp::GridAutoColumns(CompactGridTrack::from_track(GridTrack::MaxContent));
                auto_cols_fr => StyleOp::GridAutoColumns(CompactGridTrack::from_track(GridTrack::MinMax(GridTrackBound::Px(0.0), GridTrackBound::Fr(1.0))));
                auto_rows_auto => StyleOp::GridAutoRows(CompactGridTrack::from_track(GridTrack::Auto));
                auto_rows_min => StyleOp::GridAutoRows(CompactGridTrack::from_track(GridTrack::MinContent));
                auto_rows_max => StyleOp::GridAutoRows(CompactGridTrack::from_track(GridTrack::MaxContent));
                auto_rows_fr => StyleOp::GridAutoRows(CompactGridTrack::from_track(GridTrack::MinMax(GridTrackBound::Px(0.0), GridTrackBound::Fr(1.0))));

                // 2D Alignment
                justify_normal => StyleOp::JustifyContent(JustifyContent::Normal);
                justify_start => StyleOp::JustifyContent(JustifyContent::Start);
                justify_end => StyleOp::JustifyContent(JustifyContent::End);
                justify_center => StyleOp::JustifyContent(JustifyContent::Center);
                justify_between => StyleOp::JustifyContent(JustifyContent::Between);
                justify_around => StyleOp::JustifyContent(JustifyContent::Around);
                justify_evenly => StyleOp::JustifyContent(JustifyContent::Evenly);
                justify_stretch => StyleOp::JustifyContent(JustifyContent::Stretch);
                justify_items_start => StyleOp::JustifyItems(JustifyItems::Start);
                justify_items_end => StyleOp::JustifyItems(JustifyItems::End);
                justify_items_center => StyleOp::JustifyItems(JustifyItems::Center);
                justify_items_stretch => StyleOp::JustifyItems(JustifyItems::Stretch);
                justify_items_normal => StyleOp::JustifyItems(JustifyItems::Normal);
                justify_self_auto => StyleOp::JustifySelf(JustifySelf::Auto);
                justify_self_start => StyleOp::JustifySelf(JustifySelf::Start);
                justify_self_end => StyleOp::JustifySelf(JustifySelf::End);
                justify_self_center => StyleOp::JustifySelf(JustifySelf::Center);
                justify_self_stretch => StyleOp::JustifySelf(JustifySelf::Stretch);
                content_normal => StyleOp::AlignContent(AlignContent::Normal);
                content_center => StyleOp::AlignContent(AlignContent::Center);
                content_start => StyleOp::AlignContent(AlignContent::Start);
                content_end => StyleOp::AlignContent(AlignContent::End);
                content_between => StyleOp::AlignContent(AlignContent::Between);
                content_around => StyleOp::AlignContent(AlignContent::Around);
                content_evenly => StyleOp::AlignContent(AlignContent::Evenly);
                content_stretch => StyleOp::AlignContent(AlignContent::Stretch);
                content_baseline => StyleOp::AlignContent(AlignContent::Baseline);
                items_start => StyleOp::AlignItems(AlignItems::Start);
                items_end => StyleOp::AlignItems(AlignItems::End);
                items_center => StyleOp::AlignItems(AlignItems::Center);
                items_baseline => StyleOp::AlignItems(AlignItems::Baseline);
                items_stretch => StyleOp::AlignItems(AlignItems::Stretch);
                self_auto => StyleOp::AlignSelf(AlignSelf::Auto);
                self_start => StyleOp::AlignSelf(AlignSelf::Start);
                self_end => StyleOp::AlignSelf(AlignSelf::End);
                self_center => StyleOp::AlignSelf(AlignSelf::Center);
                self_stretch => StyleOp::AlignSelf(AlignSelf::Stretch);
                self_baseline => StyleOp::AlignSelf(AlignSelf::Baseline);

                // Overflow & Overscroll single-axis
                overflow_x_auto => StyleOp::OverflowX(Overflow::Auto);
                overflow_y_auto => StyleOp::OverflowY(Overflow::Auto);
                overflow_x_hidden => StyleOp::OverflowX(Overflow::Hidden);
                overflow_y_hidden => StyleOp::OverflowY(Overflow::Hidden);
                overflow_x_clip => StyleOp::OverflowX(Overflow::Clip);
                overflow_y_clip => StyleOp::OverflowY(Overflow::Clip);
                overflow_x_visible => StyleOp::OverflowX(Overflow::Visible);
                overflow_y_visible => StyleOp::OverflowY(Overflow::Visible);
                overflow_x_scroll => StyleOp::OverflowX(Overflow::Scroll);
                overflow_y_scroll => StyleOp::OverflowY(Overflow::Scroll);
                overscroll_x_auto => StyleOp::OverscrollX(OverscrollBehavior::Auto);
                overscroll_x_contain => StyleOp::OverscrollX(OverscrollBehavior::Contain);
                overscroll_x_none => StyleOp::OverscrollX(OverscrollBehavior::None);
                overscroll_y_auto => StyleOp::OverscrollY(OverscrollBehavior::Auto);
                overscroll_y_contain => StyleOp::OverscrollY(OverscrollBehavior::Contain);
                overscroll_y_none => StyleOp::OverscrollY(OverscrollBehavior::None);

                // Position & Z-Index
                pos_static => StyleOp::Position(Position::Static);
                relative => StyleOp::Position(Position::Relative);
                absolute => StyleOp::Position(Position::Absolute);
                fixed => StyleOp::Position(Position::Fixed);
                sticky => StyleOp::Position(Position::Sticky);
                top_half => StyleOp::PosTop(IssOffset::Fraction(1, 2));
                top_auto => StyleOp::PosTop(IssOffset::Auto);
                right_half => StyleOp::PosRight(IssOffset::Fraction(1, 2));
                right_auto => StyleOp::PosRight(IssOffset::Auto);
                bottom_half => StyleOp::PosBottom(IssOffset::Fraction(1, 2));
                bottom_auto => StyleOp::PosBottom(IssOffset::Auto);
                left_half => StyleOp::PosLeft(IssOffset::Fraction(1, 2));
                left_auto => StyleOp::PosLeft(IssOffset::Auto);
                start_auto => StyleOp::InsetInlineStart(IssOffset::Auto);
                end_auto => StyleOp::InsetInlineEnd(IssOffset::Auto);
                z_auto => StyleOp::ZIndex(ZIndex::Auto);
                z_0 => StyleOp::ZIndex(ZIndex::Value(0));
                z_10 => StyleOp::ZIndex(ZIndex::Value(10));
                z_20 => StyleOp::ZIndex(ZIndex::Value(20));
                z_30 => StyleOp::ZIndex(ZIndex::Value(30));
                z_40 => StyleOp::ZIndex(ZIndex::Value(40));
                z_50 => StyleOp::ZIndex(ZIndex::Value(50));
                neg_z_10 => StyleOp::ZIndex(ZIndex::Value(-10));
                neg_z_20 => StyleOp::ZIndex(ZIndex::Value(-20));
                neg_z_30 => StyleOp::ZIndex(ZIndex::Value(-30));
                neg_z_40 => StyleOp::ZIndex(ZIndex::Value(-40));
                neg_z_50 => StyleOp::ZIndex(ZIndex::Value(-50));

                // Ring & Divide
                ring => StyleOp::RingWidth(1.0);
                ring_0 => StyleOp::RingWidth(0.0);
                ring_1 => StyleOp::RingWidth(1.0);
                ring_2 => StyleOp::RingWidth(2.0);
                ring_4 => StyleOp::RingWidth(4.0);
                divide_y => StyleOp::DivideY(1.0);
                divide_y_0 => StyleOp::DivideY(0.0);
                divide_y_2 => StyleOp::DivideY(2.0);
                divide_y_4 => StyleOp::DivideY(4.0);
                divide_x => StyleOp::DivideX(1.0);
                divide_x_0 => StyleOp::DivideX(0.0);
                divide_x_2 => StyleOp::DivideX(2.0);
                divide_x_4 => StyleOp::DivideX(4.0);
            }
        }
    };
}

impl_layout_builders!(IssStyle);
impl_layout_builders!(VariantBuilder);
