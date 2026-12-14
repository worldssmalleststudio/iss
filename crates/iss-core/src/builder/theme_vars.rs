//! Typed Rust builder methods for Tailwind CSS v4 live theme variables (`(--var)`,
//! `(--var)/alpha`, `[var(--var, fallback)]`) on both [`IssStyle`] and [`VariantBuilder`].

use std::sync::Arc;

use super::{SpecBuilderSink, VariantBuilder};
use crate::color::{parse_arbitrary_color, parse_color_token};
use crate::schema::PropValue;
use crate::storage::OwnedStorage;
use crate::style::IssStyle;
use crate::token::TokenRef;
use crate::values::{
    ColorExpr, ColorOrAuto, FontFamilyEntrySpec, GradientStopSpec, LengthExpr, LetterSpacingExpr,
    LineHeightExpr, OffsetExpr, RingDecl, SizeExpr, ViaSlot,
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
        }
    };
}

impl_theme_var_builders!(IssStyle);
impl_theme_var_builders!(VariantBuilder);
