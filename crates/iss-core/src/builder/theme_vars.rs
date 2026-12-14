//! Typed Rust builder methods for Tailwind CSS v4 live theme variables (`(--var)`,
//! `(--var)/alpha`, `[var(--var, fallback)]`) on both [`IssStyle`] and [`VariantBuilder`].

use std::sync::Arc;

use super::{SpecBuilderSink, VariantBuilder};
use crate::color::{parse_arbitrary_color, parse_color_token, IssColor};
use crate::schema::PropValue;
use crate::storage::OwnedStorage;
use crate::style::IssStyle;
use crate::token::{Token, TokenRef, TokenSettable, TokenTyped};
use crate::values::{
    ColorExpr, ColorOrAuto, FontFamilyEntrySpec, GradientStopSpec, LengthExpr, LetterSpacingExpr,
    LineHeightExpr, OffsetExpr, ResolvedLength, RingDecl, SizeExpr, ViaSlot,
};

#[inline]
fn token_ref(name: &str) -> TokenRef<OwnedStorage> {
    let trimmed = name.trim();
    let full = if trimmed.starts_with("--") {
        trimmed.to_owned()
    } else {
        format!("--{trimmed}")
    };
    TokenRef {
        id: crate::token::TokenId::from_name(&full),
        name: Arc::from(full),
    }
}

#[inline]
fn color_var(var: &str) -> ColorExpr<OwnedStorage> {
    ColorExpr::Token {
        token: token_ref(var),
        alpha: None,
        fallback: None,
    }
}

#[inline]
fn color_var_alpha(var: &str, alpha: f32) -> ColorExpr<OwnedStorage> {
    ColorExpr::Token {
        token: token_ref(var),
        alpha: Some(crate::values::AlphaMod::Fixed(alpha.clamp(0.0, 1.0))),
        fallback: None,
    }
}

#[inline]
fn color_var_or(var: &str, fallback: &str) -> ColorExpr<OwnedStorage> {
    let fb = parse_color_token(fallback.trim())
        .or_else(|| parse_arbitrary_color(fallback.trim()));
    ColorExpr::Token {
        token: token_ref(var),
        alpha: None,
        fallback: fb,
    }
}

#[inline]
fn len_var(var: &str) -> LengthExpr<OwnedStorage> {
    LengthExpr::Token {
        token: token_ref(var),
        fallback_px: None,
    }
}

#[inline]
fn len_var_or(var: &str, fallback: &str) -> LengthExpr<OwnedStorage> {
    let fb = crate::theme::parse_theme_length_px(fallback.trim());
    LengthExpr::Token {
        token: token_ref(var),
        fallback_px: fb,
    }
}

macro_rules! impl_theme_var_builders {
    ($target:ty) => {
        impl $target {
            #[inline]
            pub fn bg_var(mut self, var: &str) -> Self {
                self.push_prop(PropValue::BackgroundColor(color_var(var)));
                self
            }

            #[inline]
            pub fn bg_var_alpha(mut self, var: &str, alpha: f32) -> Self {
                self.push_prop(PropValue::BackgroundColor(color_var_alpha(var, alpha)));
                self
            }

            #[inline]
            pub fn bg_var_or(mut self, var: &str, fallback: &str) -> Self {
                self.push_prop(PropValue::BackgroundColor(color_var_or(var, fallback)));
                self
            }

            #[inline]
            pub fn text_color_var(mut self, var: &str) -> Self {
                self.push_prop(PropValue::Color(color_var(var)));
                self
            }

            #[inline]
            pub fn text_color_var_alpha(mut self, var: &str, alpha: f32) -> Self {
                self.push_prop(PropValue::Color(color_var_alpha(var, alpha)));
                self
            }

            #[inline]
            pub fn border_color_var(mut self, var: &str) -> Self {
                self.push_border_color(0b1111, color_var(var));
                self
            }

            #[inline]
            pub fn border_color_var_alpha(mut self, var: &str, alpha: f32) -> Self {
                self.push_border_color(0b1111, color_var_alpha(var, alpha));
                self
            }

            #[inline]
            pub fn border_width_var_or(mut self, var: &str, fallback: &str) -> Self {
                self.push_border_width(0b1111, len_var_or(var, fallback));
                self
            }

            #[inline]
            pub fn outline_color_var(mut self, var: &str) -> Self {
                self.push_prop(PropValue::OutlineColor(color_var(var)));
                self
            }

            #[inline]
            pub fn ring_color_var(mut self, var: &str) -> Self {
                self.push_ring(RingDecl {
                    color: Some(color_var(var)),
                    ..RingDecl::empty()
                });
                self
            }

            #[inline]
            pub fn inset_ring_color_var(mut self, var: &str) -> Self {
                self.push_ring(RingDecl {
                    inset_color: Some(color_var(var)),
                    ..RingDecl::empty()
                });
                self
            }

            #[inline]
            pub fn decoration_color_var(mut self, var: &str) -> Self {
                self.push_prop(PropValue::TextDecorationColor(color_var(var)));
                self
            }

            #[inline]
            pub fn from_var(mut self, var: &str) -> Self {
                self.push_bg_slot(|s| {
                    s.from = Some(GradientStopSpec {
                        color: color_var(var),
                        position: None, position_end: None, hint: None,
                    });
                });
                self
            }

            #[inline]
            pub fn from_var_alpha(mut self, var: &str, alpha: f32) -> Self {
                self.push_bg_slot(|s| {
                    s.from = Some(GradientStopSpec {
                        color: color_var_alpha(var, alpha),
                        position: None, position_end: None, hint: None,
                    });
                });
                self
            }

            #[inline]
            pub fn via_var(mut self, var: &str) -> Self {
                self.push_bg_slot(|s| {
                    s.via = ViaSlot::Set(GradientStopSpec {
                        color: color_var(var),
                        position: None, position_end: None, hint: None,
                    });
                });
                self
            }

            #[inline]
            pub fn via_var_alpha(mut self, var: &str, alpha: f32) -> Self {
                self.push_bg_slot(|s| {
                    s.via = ViaSlot::Set(GradientStopSpec {
                        color: color_var_alpha(var, alpha),
                        position: None, position_end: None, hint: None,
                    });
                });
                self
            }

            #[inline]
            pub fn to_var(mut self, var: &str) -> Self {
                self.push_bg_slot(|s| {
                    s.to = Some(GradientStopSpec {
                        color: color_var(var),
                        position: None, position_end: None, hint: None,
                    });
                });
                self
            }

            #[inline]
            pub fn to_var_alpha(mut self, var: &str, alpha: f32) -> Self {
                self.push_bg_slot(|s| {
                    s.to = Some(GradientStopSpec {
                        color: color_var_alpha(var, alpha),
                        position: None, position_end: None, hint: None,
                    });
                });
                self
            }

            #[inline]
            pub fn shadow_color_var(mut self, var: &str, alpha: Option<f32>) -> Self {
                self.push_shadow_slot(|s| {
                    s.outer_color = Some(match alpha {
                        Some(a) => color_var_alpha(var, a),
                        None => color_var(var),
                    });
                });
                self
            }

            #[inline]
            pub fn p_var(mut self, var: &str) -> Self {
                self.push_pad_len(0b1111, len_var(var));
                self
            }

            #[inline]
            pub fn px_var(mut self, var: &str) -> Self {
                self.push_pad_len(0b1010, len_var(var));
                self
            }

            #[inline]
            pub fn py_var(mut self, var: &str) -> Self {
                self.push_pad_len(0b0101, len_var(var));
                self
            }

            #[inline]
            pub fn p_var_or(mut self, var: &str, fallback: &str) -> Self {
                self.push_pad_len(0b1111, len_var_or(var, fallback));
                self
            }

            #[inline]
            pub fn m_var(mut self, var: &str) -> Self {
                self.push_margin(0b1111, OffsetExpr::Length(len_var(var)));
                self
            }

            #[inline]
            pub fn gap_var(mut self, var: &str) -> Self {
                let l = len_var(var);
                self.push_prop(PropValue::GapX(l.clone()));
                self.push_prop(PropValue::GapY(l));
                self
            }

            #[inline]
            pub fn w_var(mut self, var: &str) -> Self {
                self.push_prop(PropValue::Width(SizeExpr::Length(len_var(var))));
                self
            }

            #[inline]
            pub fn h_var(mut self, var: &str) -> Self {
                self.push_prop(PropValue::Height(SizeExpr::Length(len_var(var))));
                self
            }

            #[inline]
            pub fn rounded_var(mut self, var: &str) -> Self {
                self.push_radius(0b1111, len_var(var));
                self
            }

            #[inline]
            pub fn font_var(mut self, var: &str) -> Self {
                self.push_prop(PropValue::FontFamily(crate::values::FontFamilyStackSpec(Arc::from([FontFamilyEntrySpec::Named(Arc::from(var))]))));
                self
            }

            #[inline]
            pub fn text_size_var(mut self, var: &str) -> Self {
                self.push_prop(PropValue::FontSize(len_var(var)));
                self
            }

            #[inline]
            pub fn leading_var(mut self, var: &str) -> Self {
                self.push_prop(PropValue::LineHeight(LineHeightExpr::Length(len_var(var))));
                self
            }

            #[inline]
            pub fn tracking_var(mut self, var: &str) -> Self {
                self.push_prop(PropValue::LetterSpacing(LetterSpacingExpr::Length(len_var(var))));
                self
            }

            #[inline]
            pub fn fill_var(mut self, _var: &str) -> Self {
                self.push_prop(PropValue::SvgFill(crate::values::SvgPaintSpec::Color(color_var(_var))));
                self
            }

            #[inline]
            pub fn stroke_var(mut self, _var: &str) -> Self {
                self.push_prop(PropValue::SvgStroke(crate::values::SvgPaintSpec::Color(color_var(_var))));
                self
            }

            #[inline]
            pub fn accent_var(mut self, var: &str) -> Self {
                self.push_prop(PropValue::AccentColor(ColorOrAuto::Color(color_var(var))));
                self
            }

            #[inline]
            pub fn caret_var(mut self, var: &str) -> Self {
                self.push_prop(PropValue::CaretColor(ColorOrAuto::Color(color_var(var))));
                self
            }

            // ================================================================
            // Compile-time typed design token builders (`Token<IssColor>`,
            // `Token<ResolvedLength>`, `set_token<T>`)
            // ================================================================

            /// Sets `background-color` from a compile-time typed `Token<IssColor>`.
            #[inline]
            pub fn bg_token(mut self, token: Token<IssColor>) -> Self {
                self.push_prop(PropValue::BackgroundColor(token.as_color_expr()));
                self
            }

            /// Sets `background-color` from a typed `Token<IssColor>` with a fixed alpha (`0.0..=1.0`).
            #[inline]
            pub fn bg_token_alpha(mut self, token: Token<IssColor>, alpha: f32) -> Self {
                self.push_prop(PropValue::BackgroundColor(token.with_alpha(alpha)));
                self
            }

            /// Sets `background-color` from a typed `Token<IssColor>` with a typed fallback color.
            #[inline]
            pub fn bg_token_or(mut self, token: Token<IssColor>, fallback: IssColor) -> Self {
                self.push_prop(PropValue::BackgroundColor(token.with_fallback(fallback)));
                self
            }

            /// Sets text `color` from a compile-time typed `Token<IssColor>`.
            #[inline]
            pub fn text_color_token(mut self, token: Token<IssColor>) -> Self {
                self.push_prop(PropValue::Color(token.as_color_expr()));
                self
            }

            /// Sets text `color` from a typed `Token<IssColor>` with a fixed alpha (`0.0..=1.0`).
            #[inline]
            pub fn text_color_token_alpha(mut self, token: Token<IssColor>, alpha: f32) -> Self {
                self.push_prop(PropValue::Color(token.with_alpha(alpha)));
                self
            }

            /// Sets text `color` from a typed `Token<IssColor>` with a typed fallback color.
            #[inline]
            pub fn text_color_token_or(
                mut self,
                token: Token<IssColor>,
                fallback: IssColor,
            ) -> Self {
                self.push_prop(PropValue::Color(token.with_fallback(fallback)));
                self
            }

            /// Sets all four border colors from a compile-time typed `Token<IssColor>`.
            #[inline]
            pub fn border_color_token(mut self, token: Token<IssColor>) -> Self {
                self.push_border_color(0b1111, token.as_color_expr());
                self
            }

            /// Sets all four border colors from a typed `Token<IssColor>` with a fixed alpha.
            #[inline]
            pub fn border_color_token_alpha(mut self, token: Token<IssColor>, alpha: f32) -> Self {
                self.push_border_color(0b1111, token.with_alpha(alpha));
                self
            }

            /// Sets all four border colors from a typed `Token<IssColor>` with a fallback color.
            #[inline]
            pub fn border_color_token_or(
                mut self,
                token: Token<IssColor>,
                fallback: IssColor,
            ) -> Self {
                self.push_border_color(0b1111, token.with_fallback(fallback));
                self
            }

            /// Sets `outline-color` from a compile-time typed `Token<IssColor>`.
            #[inline]
            pub fn outline_color_token(mut self, token: Token<IssColor>) -> Self {
                self.push_prop(PropValue::OutlineColor(token.as_color_expr()));
                self
            }

            /// Sets ring color from a compile-time typed `Token<IssColor>`.
            #[inline]
            pub fn ring_color_token(mut self, token: Token<IssColor>) -> Self {
                self.push_ring(RingDecl {
                    color: Some(token.as_color_expr()),
                    ..RingDecl::empty()
                });
                self
            }

            /// Sets inset ring color from a compile-time typed `Token<IssColor>`.
            #[inline]
            pub fn inset_ring_color_token(mut self, token: Token<IssColor>) -> Self {
                self.push_ring(RingDecl {
                    inset_color: Some(token.as_color_expr()),
                    ..RingDecl::empty()
                });
                self
            }

            /// Sets `text-decoration-color` from a compile-time typed `Token<IssColor>`.
            #[inline]
            pub fn decoration_color_token(mut self, token: Token<IssColor>) -> Self {
                self.push_prop(PropValue::TextDecorationColor(token.as_color_expr()));
                self
            }

            /// Sets gradient `from-*` stop color from a typed `Token<IssColor>`.
            #[inline]
            pub fn from_token(mut self, token: Token<IssColor>) -> Self {
                self.push_bg_slot(|s| {
                    s.from = Some(GradientStopSpec {
                        color: token.as_color_expr(),
                        position: None,
                        position_end: None,
                        hint: None,
                    });
                });
                self
            }

            /// Sets gradient `from-*` stop color with alpha from a typed `Token<IssColor>`.
            #[inline]
            pub fn from_token_alpha(mut self, token: Token<IssColor>, alpha: f32) -> Self {
                self.push_bg_slot(|s| {
                    s.from = Some(GradientStopSpec {
                        color: token.with_alpha(alpha),
                        position: None,
                        position_end: None,
                        hint: None,
                    });
                });
                self
            }

            /// Sets gradient `via-*` stop color from a typed `Token<IssColor>`.
            #[inline]
            pub fn via_token(mut self, token: Token<IssColor>) -> Self {
                self.push_bg_slot(|s| {
                    s.via = ViaSlot::Set(GradientStopSpec {
                        color: token.as_color_expr(),
                        position: None,
                        position_end: None,
                        hint: None,
                    });
                });
                self
            }

            /// Sets gradient `via-*` stop color with alpha from a typed `Token<IssColor>`.
            #[inline]
            pub fn via_token_alpha(mut self, token: Token<IssColor>, alpha: f32) -> Self {
                self.push_bg_slot(|s| {
                    s.via = ViaSlot::Set(GradientStopSpec {
                        color: token.with_alpha(alpha),
                        position: None,
                        position_end: None,
                        hint: None,
                    });
                });
                self
            }

            /// Sets gradient `to-*` stop color from a typed `Token<IssColor>`.
            #[inline]
            pub fn to_token(mut self, token: Token<IssColor>) -> Self {
                self.push_bg_slot(|s| {
                    s.to = Some(GradientStopSpec {
                        color: token.as_color_expr(),
                        position: None,
                        position_end: None,
                        hint: None,
                    });
                });
                self
            }

            /// Sets gradient `to-*` stop color with alpha from a typed `Token<IssColor>`.
            #[inline]
            pub fn to_token_alpha(mut self, token: Token<IssColor>, alpha: f32) -> Self {
                self.push_bg_slot(|s| {
                    s.to = Some(GradientStopSpec {
                        color: token.with_alpha(alpha),
                        position: None,
                        position_end: None,
                        hint: None,
                    });
                });
                self
            }

            /// Sets outer box-shadow color from a typed `Token<IssColor>`.
            #[inline]
            pub fn shadow_color_token(
                mut self,
                token: Token<IssColor>,
                alpha: Option<f32>,
            ) -> Self {
                self.push_shadow_slot(|s| {
                    s.outer_color = Some(match alpha {
                        Some(a) => token.with_alpha(a),
                        None => token.as_color_expr(),
                    });
                });
                self
            }

            /// Sets SVG `fill` from a typed `Token<IssColor>`.
            #[inline]
            pub fn fill_token(mut self, token: Token<IssColor>) -> Self {
                self.push_prop(PropValue::SvgFill(crate::values::SvgPaintSpec::Color(
                    token.as_color_expr(),
                )));
                self
            }

            /// Sets SVG `stroke` from a typed `Token<IssColor>`.
            #[inline]
            pub fn stroke_token(mut self, token: Token<IssColor>) -> Self {
                self.push_prop(PropValue::SvgStroke(crate::values::SvgPaintSpec::Color(
                    token.as_color_expr(),
                )));
                self
            }

            /// Sets `accent-color` from a typed `Token<IssColor>`.
            #[inline]
            pub fn accent_token(mut self, token: Token<IssColor>) -> Self {
                self.push_prop(PropValue::AccentColor(ColorOrAuto::Color(
                    token.as_color_expr(),
                )));
                self
            }

            /// Sets `caret-color` from a typed `Token<IssColor>`.
            #[inline]
            pub fn caret_token(mut self, token: Token<IssColor>) -> Self {
                self.push_prop(PropValue::CaretColor(ColorOrAuto::Color(
                    token.as_color_expr(),
                )));
                self
            }

            /// Sets all four padding edges from a compile-time typed `Token<ResolvedLength>`.
            #[inline]
            pub fn p_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_pad_len(0b1111, token.as_length_expr());
                self
            }

            /// Sets all four padding edges from a typed `Token<ResolvedLength>` with a pixel fallback.
            #[inline]
            pub fn p_token_or(mut self, token: Token<ResolvedLength>, fallback_px: f32) -> Self {
                self.push_pad_len(0b1111, token.with_fallback_px(fallback_px));
                self
            }

            /// Sets horizontal padding (`left` and `right`) from a typed `Token<ResolvedLength>`.
            #[inline]
            pub fn px_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_pad_len(0b1010, token.as_length_expr());
                self
            }

            /// Sets vertical padding (`top` and `bottom`) from a typed `Token<ResolvedLength>`.
            #[inline]
            pub fn py_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_pad_len(0b0101, token.as_length_expr());
                self
            }

            #[inline]
            pub fn pt_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_pad_len(0b0001, token.as_length_expr());
                self
            }

            #[inline]
            pub fn pr_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_pad_len(0b0010, token.as_length_expr());
                self
            }

            #[inline]
            pub fn pb_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_pad_len(0b0100, token.as_length_expr());
                self
            }

            #[inline]
            pub fn pl_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_pad_len(0b1000, token.as_length_expr());
                self
            }

            /// Sets all four margin edges from a typed `Token<ResolvedLength>`.
            #[inline]
            pub fn m_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_margin(0b1111, OffsetExpr::Length(token.as_length_expr()));
                self
            }

            #[inline]
            pub fn mx_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_margin(0b1010, OffsetExpr::Length(token.as_length_expr()));
                self
            }

            #[inline]
            pub fn my_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_margin(0b0101, OffsetExpr::Length(token.as_length_expr()));
                self
            }

            #[inline]
            pub fn mt_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_margin(0b0001, OffsetExpr::Length(token.as_length_expr()));
                self
            }

            #[inline]
            pub fn mr_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_margin(0b0010, OffsetExpr::Length(token.as_length_expr()));
                self
            }

            #[inline]
            pub fn mb_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_margin(0b0100, OffsetExpr::Length(token.as_length_expr()));
                self
            }

            #[inline]
            pub fn ml_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_margin(0b1000, OffsetExpr::Length(token.as_length_expr()));
                self
            }

            /// Sets both column and row gap from a typed `Token<ResolvedLength>`.
            #[inline]
            pub fn gap_token(mut self, token: Token<ResolvedLength>) -> Self {
                let l = token.as_length_expr();
                self.push_prop(PropValue::GapX(l.clone()));
                self.push_prop(PropValue::GapY(l));
                self
            }

            #[inline]
            pub fn gap_x_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_prop(PropValue::GapX(token.as_length_expr()));
                self
            }

            #[inline]
            pub fn gap_y_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_prop(PropValue::GapY(token.as_length_expr()));
                self
            }

            /// Sets `width` from a compile-time typed `Token<ResolvedLength>`.
            #[inline]
            pub fn w_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_prop(PropValue::Width(SizeExpr::Length(token.as_length_expr())));
                self
            }

            /// Sets `height` from a compile-time typed `Token<ResolvedLength>`.
            #[inline]
            pub fn h_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_prop(PropValue::Height(SizeExpr::Length(token.as_length_expr())));
                self
            }

            #[inline]
            pub fn min_w_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_prop(PropValue::MinWidth(SizeExpr::Length(
                    token.as_length_expr(),
                )));
                self
            }

            #[inline]
            pub fn max_w_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_prop(PropValue::MaxWidth(SizeExpr::Length(
                    token.as_length_expr(),
                )));
                self
            }

            #[inline]
            pub fn min_h_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_prop(PropValue::MinHeight(SizeExpr::Length(
                    token.as_length_expr(),
                )));
                self
            }

            #[inline]
            pub fn max_h_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_prop(PropValue::MaxHeight(SizeExpr::Length(
                    token.as_length_expr(),
                )));
                self
            }

            /// Sets both `width` and `height` from a typed `Token<ResolvedLength>`.
            #[inline]
            pub fn size_token(mut self, token: Token<ResolvedLength>) -> Self {
                let s = SizeExpr::Length(token.as_length_expr());
                self.push_prop(PropValue::Width(s.clone()));
                self.push_prop(PropValue::Height(s));
                self
            }

            /// Sets all four corner radii from a typed `Token<ResolvedLength>`.
            #[inline]
            pub fn rounded_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_radius(0b1111, token.as_length_expr());
                self
            }

            /// Sets all four border widths from a typed `Token<ResolvedLength>`.
            #[inline]
            pub fn border_width_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_border_width(0b1111, token.as_length_expr());
                self
            }

            /// Sets `font-size` from a typed `Token<ResolvedLength>`.
            #[inline]
            pub fn text_size_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_prop(PropValue::FontSize(token.as_length_expr()));
                self
            }

            /// Sets `line-height` from a typed `Token<ResolvedLength>`.
            #[inline]
            pub fn leading_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_prop(PropValue::LineHeight(LineHeightExpr::Length(
                    token.as_length_expr(),
                )));
                self
            }

            /// Sets `letter-spacing` from a typed `Token<ResolvedLength>`.
            #[inline]
            pub fn tracking_token(mut self, token: Token<ResolvedLength>) -> Self {
                self.push_prop(PropValue::LetterSpacing(LetterSpacingExpr::Length(
                    token.as_length_expr(),
                )));
                self
            }

            /// Emits a scoped token override (`[--name:value]`) with compile-time type checking
            /// linking `token: Token<T>` and `value: impl TokenSettable<T>`.
            #[inline]
            pub fn set_token<T: TokenTyped>(
                mut self,
                token: Token<T>,
                value: impl TokenSettable<T>,
            ) -> Self {
                self.push_token_rule(token.as_owned_ref(), value.into_token_expr());
                self
            }

            // ================================================================
            // Ergonomic typed `LengthExpr<OwnedStorage>` builders
            // (`pct(100.0) - token(SIDE_W)`, `px(16.0) + rem(1.5)`, ...)
            // ================================================================

            /// Sets `width` from a typed `LengthExpr` (e.g. `pct(100.0) - token(SIDE_W)`).
            #[inline]
            pub fn w_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_prop(PropValue::Width(SizeExpr::Length(len)));
                self
            }

            /// Sets `height` from a typed `LengthExpr`.
            #[inline]
            pub fn h_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_prop(PropValue::Height(SizeExpr::Length(len)));
                self
            }

            #[inline]
            pub fn min_w_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_prop(PropValue::MinWidth(SizeExpr::Length(len)));
                self
            }

            #[inline]
            pub fn max_w_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_prop(PropValue::MaxWidth(SizeExpr::Length(len)));
                self
            }

            #[inline]
            pub fn min_h_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_prop(PropValue::MinHeight(SizeExpr::Length(len)));
                self
            }

            #[inline]
            pub fn max_h_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_prop(PropValue::MaxHeight(SizeExpr::Length(len)));
                self
            }

            #[inline]
            pub fn size_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                let s = SizeExpr::Length(len);
                self.push_prop(PropValue::Width(s.clone()));
                self.push_prop(PropValue::Height(s));
                self
            }

            #[inline]
            pub fn basis_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_prop(PropValue::FlexBasis(SizeExpr::Length(len)));
                self
            }

            /// Sets all four padding edges from a typed `LengthExpr` (e.g. `px(16.0) + rem(1.5)`).
            #[inline]
            pub fn p_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_pad_len(0b1111, len);
                self
            }

            #[inline]
            pub fn px_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_pad_len(0b1010, len);
                self
            }

            #[inline]
            pub fn py_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_pad_len(0b0101, len);
                self
            }

            #[inline]
            pub fn pt_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_pad_len(0b0001, len);
                self
            }

            #[inline]
            pub fn pr_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_pad_len(0b0010, len);
                self
            }

            #[inline]
            pub fn pb_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_pad_len(0b0100, len);
                self
            }

            #[inline]
            pub fn pl_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_pad_len(0b1000, len);
                self
            }

            #[inline]
            pub fn m_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_margin(0b1111, OffsetExpr::Length(len));
                self
            }

            #[inline]
            pub fn mx_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_margin(0b1010, OffsetExpr::Length(len));
                self
            }

            #[inline]
            pub fn my_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_margin(0b0101, OffsetExpr::Length(len));
                self
            }

            #[inline]
            pub fn mt_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_margin(0b0001, OffsetExpr::Length(len));
                self
            }

            #[inline]
            pub fn mr_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_margin(0b0010, OffsetExpr::Length(len));
                self
            }

            #[inline]
            pub fn mb_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_margin(0b0100, OffsetExpr::Length(len));
                self
            }

            #[inline]
            pub fn ml_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_margin(0b1000, OffsetExpr::Length(len));
                self
            }

            #[inline]
            pub fn gap_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_prop(PropValue::GapX(len.clone()));
                self.push_prop(PropValue::GapY(len));
                self
            }

            #[inline]
            pub fn gap_x_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_prop(PropValue::GapX(len));
                self
            }

            #[inline]
            pub fn gap_y_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_prop(PropValue::GapY(len));
                self
            }

            #[inline]
            pub fn top_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_prop(PropValue::InsetTop(OffsetExpr::Length(len)));
                self
            }

            #[inline]
            pub fn right_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_prop(PropValue::InsetRight(OffsetExpr::Length(len)));
                self
            }

            #[inline]
            pub fn bottom_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_prop(PropValue::InsetBottom(OffsetExpr::Length(len)));
                self
            }

            #[inline]
            pub fn left_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_prop(PropValue::InsetLeft(OffsetExpr::Length(len)));
                self
            }

            #[inline]
            pub fn rounded_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_radius(0b1111, len);
                self
            }

            #[inline]
            pub fn border_width_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_border_width(0b1111, len);
                self
            }

            #[inline]
            pub fn text_size_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_prop(PropValue::FontSize(len));
                self
            }

            #[inline]
            pub fn leading_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_prop(PropValue::LineHeight(LineHeightExpr::Length(len)));
                self
            }

            #[inline]
            pub fn tracking_expr(mut self, len: LengthExpr<OwnedStorage>) -> Self {
                self.push_prop(PropValue::LetterSpacing(LetterSpacingExpr::Length(len)));
                self
            }
        }
    };
}

impl_theme_var_builders!(IssStyle);
impl_theme_var_builders!(VariantBuilder);
