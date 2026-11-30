//! Typed Rust builder methods for Tailwind CSS v4 live theme variables (`(--var)`,
//! `(--var)/alpha`, `[var(--var, fallback)]`) on both [`IssStyle`] and [`VariantBuilder`].

use crate::parser::StyleSink;
use crate::style::{InlineStr, IssStyle, OptF32, ThemeVarBinding, ThemeVarTarget};
use super::VariantBuilder;

#[inline]
fn norm_var_inline(name: &str) -> InlineStr<40> {
    let trimmed = name.trim();
    if trimmed.starts_with("--") {
        InlineStr::<40>::from_str(trimmed)
    } else {
        let mut buf = [0u8; 40];
        buf[0] = b'-';
        buf[1] = b'-';
        let src = trimmed.as_bytes();
        let take = src.len().min(38);
        buf[2..2 + take].copy_from_slice(&src[..take]);
        InlineStr {
            bytes: buf,
            len: (2 + take) as u8,
        }
    }
}

macro_rules! impl_theme_var_builders {
    ($target:ty) => {
        impl $target {
            /// Binds `background-color` to a live theme variable (`bg-(--var)`).
            #[inline]
            pub fn bg_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::Bg,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds `background-color` to a live theme variable with an alpha multiplier (`0.0..=1.0`, `bg-(--var)/<pct>`).
            #[inline]
            pub fn bg_var_alpha(mut self, var: &str, alpha: f32) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::Bg,
                    0,
                    false,
                    OptF32::some(alpha.clamp(0.0, 1.0)),
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds `background-color` to a live theme variable with a CSS fallback (`bg-[var(--var, fallback)]`).
            #[inline]
            pub fn bg_var_or(mut self, var: &str, fallback: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::Bg,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::<52>::from_str(fallback.trim()),
                ));
                self
            }

            /// Binds text `color` to a live theme variable (`text-(--var)`).
            #[inline]
            pub fn text_color_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::TextColor,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds text `color` to a live theme variable with an alpha multiplier (`text-(--var)/<pct>`).
            #[inline]
            pub fn text_color_var_alpha(mut self, var: &str, alpha: f32) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::TextColor,
                    0,
                    false,
                    OptF32::some(alpha.clamp(0.0, 1.0)),
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds `border-color` to a live theme variable (`border-(--var)`).
            #[inline]
            pub fn border_color_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::BorderColor,
                    0b1111,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds `border-color` to a live theme variable with an alpha multiplier (`border-(--var)/<pct>`).
            #[inline]
            pub fn border_color_var_alpha(mut self, var: &str, alpha: f32) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::BorderColor,
                    0b1111,
                    false,
                    OptF32::some(alpha.clamp(0.0, 1.0)),
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds uniform `border-width` to a live theme variable with optional fallback (`border-[var(--var,1px)]`).
            #[inline]
            pub fn border_width_var_or(mut self, var: &str, fallback: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::BorderWidth,
                    0b1111,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::<52>::from_str(fallback.trim()),
                ));
                self
            }

            /// Binds `outline-color` to a live theme variable (`outline-(--var)`).
            #[inline]
            pub fn outline_color_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::OutlineColor,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds `ring-color` to a live theme variable (`ring-(--var)`).
            #[inline]
            pub fn ring_color_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::RingColor,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds `inset-ring-color` to a live theme variable (`inset-ring-(--var)`).
            #[inline]
            pub fn inset_ring_color_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::InsetRingColor,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds `text-decoration-color` to a live theme variable (`decoration-(--var)`).
            #[inline]
            pub fn decoration_color_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::DecorationColor,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds gradient `from-*` color stop to a live theme variable (`from-(--var)`).
            #[inline]
            pub fn from_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::BgFromColor,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds gradient `from-*` color stop with alpha (`from-(--var)/60`).
            #[inline]
            pub fn from_var_alpha(mut self, var: &str, alpha: f32) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::BgFromColor,
                    0,
                    false,
                    OptF32::some(alpha.clamp(0.0, 1.0)),
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds gradient `via-*` color stop to a live theme variable (`via-(--var)`).
            #[inline]
            pub fn via_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::BgViaColor,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds gradient `via-*` color stop with alpha (`via-(--var)/50`).
            #[inline]
            pub fn via_var_alpha(mut self, var: &str, alpha: f32) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::BgViaColor,
                    0,
                    false,
                    OptF32::some(alpha.clamp(0.0, 1.0)),
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds gradient `to-*` color stop to a live theme variable (`to-(--var)`).
            #[inline]
            pub fn to_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::BgToColor,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds gradient `to-*` color stop with alpha (`to-(--var)/80`).
            #[inline]
            pub fn to_var_alpha(mut self, var: &str, alpha: f32) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::BgToColor,
                    0,
                    false,
                    OptF32::some(alpha.clamp(0.0, 1.0)),
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds `shadow-<color>` to a live theme variable with optional alpha (`shadow-(--var)/40`).
            #[inline]
            pub fn shadow_color_var(mut self, var: &str, alpha: Option<f32>) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::ShadowColor,
                    0,
                    false,
                    OptF32::from_opt(alpha.map(|a| a.clamp(0.0, 1.0))),
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds uniform `padding` to a live theme variable (`p-(--var)`).
            #[inline]
            pub fn p_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::Pad,
                    0b1111,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds horizontal `padding` (`px-(--var)`) to a live theme variable.
            #[inline]
            pub fn px_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::Pad,
                    0b1010,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds vertical `padding` (`py-(--var)`) to a live theme variable.
            #[inline]
            pub fn py_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::Pad,
                    0b0101,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds uniform `padding` to a live theme variable with a CSS fallback (`p-[var(--pad,16px)]`).
            #[inline]
            pub fn p_var_or(mut self, var: &str, fallback: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::Pad,
                    0b1111,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::<52>::from_str(fallback.trim()),
                ));
                self
            }

            /// Binds uniform `margin` to a live theme variable (`m-(--var)`).
            #[inline]
            pub fn m_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::Margin,
                    0b11111,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds `gap` (both axes) to a live theme variable (`gap-(--var)`).
            #[inline]
            pub fn gap_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::Gap,
                    0b11,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds `width` to a live theme variable (`w-(--var)`).
            #[inline]
            pub fn w_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::Width,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds `height` to a live theme variable (`h-(--var)`).
            #[inline]
            pub fn h_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::Height,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds uniform `border-radius` to a live theme variable (`rounded-(--var)`).
            #[inline]
            pub fn rounded_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::BorderRadius,
                    0b1111,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds `font-family` to a live theme variable (`font-(--var)`).
            #[inline]
            pub fn font_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::FontFamily,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds `font-size` to a live theme variable (`text-[length:var(--var)]`).
            #[inline]
            pub fn text_size_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::FontSize,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds `line-height` to a live theme variable (`leading-(--var)`).
            #[inline]
            pub fn leading_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::LineHeight,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds `letter-spacing` to a live theme variable (`tracking-(--var)`).
            #[inline]
            pub fn tracking_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::LetterSpacing,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds SVG `fill` to a live theme variable (`fill-(--var)`).
            #[inline]
            pub fn fill_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::SvgFill,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds SVG `stroke` to a live theme variable (`stroke-(--var)`).
            #[inline]
            pub fn stroke_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::SvgStroke,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds `accent-color` to a live theme variable (`accent-(--var)`).
            #[inline]
            pub fn accent_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::AccentColor,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }

            /// Binds `caret-color` to a live theme variable (`caret-(--var)`).
            #[inline]
            pub fn caret_var(mut self, var: &str) -> Self {
                self.push_theme_binding(ThemeVarBinding::new(
                    ThemeVarTarget::CaretColor,
                    0,
                    false,
                    OptF32::NONE,
                    norm_var_inline(var),
                    InlineStr::EMPTY,
                ));
                self
            }
        }
    };
}

impl_theme_var_builders!(IssStyle);
impl_theme_var_builders!(VariantBuilder);
