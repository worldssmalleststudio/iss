//! Inline CSS serialization for fonts, text layout, decorations, lists, and wrapping.

use crate::style::{
    ContentValue, DecorationColor, FontFamily, FontSmoothing, FontStretch, FontStyle,
    FontVariantNumeric, Hyphens, LetterSpacing, LineClamp, LineHeight, ListStyleImage,
    ListStylePosition, ListStyleType, OverflowWrap, StyleRef, TextAlign, TextColorKeyword,
    TextDecorationLine, TextDecorationStyle, TextDecorationThickness, TextOverflow, TextTransform,
    TextUnderlineOffset, TextWrap, VerticalAlign, WhiteSpace, WordBreak,
};
use super::{fmt_num, fmt_px};

impl<'a> StyleRef<'a> {
    pub(super) fn emit_typography_css(&self, decls: &mut Vec<String>) {
        // Typography
        if let Some(sz) = self.font_size() {
            decls.push(format!("font-size: {}", fmt_px(sz)));
        }
        if let Some(lh) = self.resolved_line_height() {
            match lh {
                LineHeight::Relative(r) => decls.push(format!("line-height: {}", fmt_num(r))),
                LineHeight::Absolute(px) => decls.push(format!("line-height: {}", fmt_px(px))),
            }
        }
        if let Some(fw) = self.font_weight() {
            decls.push(format!("font-weight: {}", fw.numeric()));
        }
        if let Some(custom_ff) = self.font_family_custom() {
            if custom_ff.contains(' ') && !custom_ff.contains(',') && !custom_ff.starts_with('\'') && !custom_ff.starts_with('"') {
                decls.push(format!("font-family: '{custom_ff}'"));
            } else {
                decls.push(format!("font-family: {custom_ff}"));
            }
        } else if let Some(ff) = self.font_family() {
            decls.push(match ff {
                FontFamily::Sans => String::from("font-family: 'Inter', sans-serif"),
                FontFamily::Serif => String::from("font-family: 'Liberation Serif', Georgia, serif"),
                FontFamily::Mono => String::from("font-family: 'Liberation Mono', monospace"),
            });
        }
        if let Some(fs) = self.font_style() {
            decls.push(match fs {
                FontStyle::Normal => String::from("font-style: normal"),
                FontStyle::Italic => String::from("font-style: italic"),
            });
        }
        if let Some(sm) = self.font_smoothing() {
            match sm {
                FontSmoothing::Antialiased => {
                    decls.push(String::from("-webkit-font-smoothing: antialiased"));
                    decls.push(String::from("-moz-osx-font-smoothing: grayscale"));
                }
                FontSmoothing::Subpixel => {
                    decls.push(String::from("-webkit-font-smoothing: auto"));
                    decls.push(String::from("-moz-osx-font-smoothing: auto"));
                }
            }
        }
        if let Some(st) = self.font_stretch() {
            decls.push(match st {
                FontStretch::UltraCondensed => String::from("font-stretch: ultra-condensed"),
                FontStretch::ExtraCondensed => String::from("font-stretch: extra-condensed"),
                FontStretch::Condensed => String::from("font-stretch: condensed"),
                FontStretch::SemiCondensed => String::from("font-stretch: semi-condensed"),
                FontStretch::Normal => String::from("font-stretch: normal"),
                FontStretch::SemiExpanded => String::from("font-stretch: semi-expanded"),
                FontStretch::Expanded => String::from("font-stretch: expanded"),
                FontStretch::ExtraExpanded => String::from("font-stretch: extra-expanded"),
                FontStretch::UltraExpanded => String::from("font-stretch: ultra-expanded"),
                FontStretch::Percent(p) => format!("font-stretch: {p}%"),
            });
        }
        let fvn = self.font_variant_numeric();
        if !fvn.is_empty() {
            if fvn.contains(FontVariantNumeric::NORMAL) {
                decls.push(String::from("font-variant-numeric: normal"));
            } else {
                let mut parts: Vec<&'static str> = Vec::new();
                if fvn.contains(FontVariantNumeric::ORDINAL) { parts.push("ordinal"); }
                if fvn.contains(FontVariantNumeric::SLASHED_ZERO) { parts.push("slashed-zero"); }
                if fvn.contains(FontVariantNumeric::LINING_NUMS) { parts.push("lining-nums"); }
                if fvn.contains(FontVariantNumeric::OLDSTYLE_NUMS) { parts.push("oldstyle-nums"); }
                if fvn.contains(FontVariantNumeric::PROPORTIONAL_NUMS) { parts.push("proportional-nums"); }
                if fvn.contains(FontVariantNumeric::TABULAR_NUMS) { parts.push("tabular-nums"); }
                if fvn.contains(FontVariantNumeric::DIAGONAL_FRACTIONS) { parts.push("diagonal-fractions"); }
                if fvn.contains(FontVariantNumeric::STACKED_FRACTIONS) { parts.push("stacked-fractions"); }
                if !parts.is_empty() {
                    decls.push(format!("font-variant-numeric: {}", parts.join(" ")));
                }
            }
        }
        if let Some(ffs) = self.font_feature_settings() {
            decls.push(format!("font-feature-settings: {ffs}"));
        }
        if let Some(ls) = self.letter_spacing() {
            match ls {
                LetterSpacing::Em(e) => decls.push(format!("letter-spacing: {}em", fmt_num(e))),
                LetterSpacing::Px(px) => decls.push(format!("letter-spacing: {}", fmt_px(px))),
            }
        }
        if let Some(lc) = self.line_clamp() {
            match lc {
                LineClamp::None => {
                    decls.push(String::from("overflow: visible"));
                    decls.push(String::from("display: block"));
                    decls.push(String::from("-webkit-box-orient: horizontal"));
                    decls.push(String::from("-webkit-line-clamp: none"));
                }
                LineClamp::Lines(n) => {
                    decls.push(String::from("overflow: hidden"));
                    decls.push(String::from("display: -webkit-box"));
                    decls.push(String::from("-webkit-box-orient: vertical"));
                    decls.push(format!("-webkit-line-clamp: {n}"));
                }
            }
        }
        if let Some(lst) = self.list_style_type() {
            match lst {
                ListStyleType::None => decls.push(String::from("list-style-type: none")),
                ListStyleType::Disc => decls.push(String::from("list-style-type: disc")),
                ListStyleType::Decimal => decls.push(String::from("list-style-type: decimal")),
                ListStyleType::Custom => {
                    if let Some(custom) = self.list_style_type_custom() {
                        decls.push(format!("list-style-type: {custom}"));
                    }
                }
            }
        }
        if let Some(lsp) = self.list_style_position() {
            decls.push(match lsp {
                ListStylePosition::Inside => String::from("list-style-position: inside"),
                ListStylePosition::Outside => String::from("list-style-position: outside"),
            });
        }
        if let Some(lsi) = self.list_style_image() {
            match lsi {
                ListStyleImage::None => decls.push(String::from("list-style-image: none")),
                ListStyleImage::Custom => {
                    if let Some(custom) = self.list_style_image_custom() {
                        decls.push(format!("list-style-image: {custom}"));
                    }
                }
            }
        }
        if let Some(tc) = self.text_color() {
            decls.push(format!("color: {}", tc.to_css()));
        } else if let Some(kw) = self.text_color_keyword() {
            decls.push(match kw {
                TextColorKeyword::Inherit => String::from("color: inherit"),
                TextColorKeyword::Current => String::from("color: currentColor"),
            });
        }
        if let Some(ta) = self.text_align() {
            decls.push(match ta {
                TextAlign::Left => String::from("text-align: left"),
                TextAlign::Center => String::from("text-align: center"),
                TextAlign::Right => String::from("text-align: right"),
                TextAlign::Justify => String::from("text-align: justify"),
                TextAlign::Start => String::from("text-align: start"),
                TextAlign::End => String::from("text-align: end"),
            });
        }
        let dline = self.decoration_line();
        if !dline.is_empty() {
            if dline.contains(TextDecorationLine::NONE) {
                decls.push(String::from("text-decoration-line: none"));
            } else {
                let mut parts: Vec<&'static str> = Vec::new();
                if dline.contains(TextDecorationLine::UNDERLINE) { parts.push("underline"); }
                if dline.contains(TextDecorationLine::OVERLINE) { parts.push("overline"); }
                if dline.contains(TextDecorationLine::LINE_THROUGH) { parts.push("line-through"); }
                if !parts.is_empty() {
                    decls.push(format!("text-decoration-line: {}", parts.join(" ")));
                }
            }
        }
        if let Some(dc) = self.decoration_color() {
            decls.push(match dc {
                DecorationColor::Color(c) => format!("text-decoration-color: {}", c.to_css()),
                DecorationColor::Inherit => String::from("text-decoration-color: inherit"),
                DecorationColor::Current => String::from("text-decoration-color: currentColor"),
            });
        }
        if let Some(ds) = self.decoration_style() {
            decls.push(match ds {
                TextDecorationStyle::Solid => String::from("text-decoration-style: solid"),
                TextDecorationStyle::Double => String::from("text-decoration-style: double"),
                TextDecorationStyle::Dotted => String::from("text-decoration-style: dotted"),
                TextDecorationStyle::Dashed => String::from("text-decoration-style: dashed"),
                TextDecorationStyle::Wavy => String::from("text-decoration-style: wavy"),
            });
        }
        if let Some(dt) = self.decoration_thickness() {
            decls.push(match dt {
                TextDecorationThickness::Auto => String::from("text-decoration-thickness: auto"),
                TextDecorationThickness::FromFont => String::from("text-decoration-thickness: from-font"),
                TextDecorationThickness::Px(px) => format!("text-decoration-thickness: {}", fmt_px(px)),
            });
        }
        if let Some(uo) = self.underline_offset() {
            decls.push(match uo {
                TextUnderlineOffset::Auto => String::from("text-underline-offset: auto"),
                TextUnderlineOffset::Px(px) => format!("text-underline-offset: {}", fmt_px(px)),
            });
        }
        if let Some(tt) = self.text_transform() {
            decls.push(match tt {
                TextTransform::None => String::from("text-transform: none"),
                TextTransform::Uppercase => String::from("text-transform: uppercase"),
                TextTransform::Lowercase => String::from("text-transform: lowercase"),
                TextTransform::Capitalize => String::from("text-transform: capitalize"),
            });
        }
        if self.truncate() {
            if self.overflow_x().is_none() && self.overflow_y().is_none() {
                decls.push(String::from("overflow: hidden"));
            }
            decls.push(String::from("text-overflow: ellipsis"));
            decls.push(String::from("white-space: nowrap"));
        } else {
            if let Some(to) = self.text_overflow() {
                decls.push(match to {
                    TextOverflow::Clip => String::from("text-overflow: clip"),
                    TextOverflow::Ellipsis => String::from("text-overflow: ellipsis"),
                });
            }
            if let Some(ws) = self.white_space() {
                decls.push(match ws {
                    WhiteSpace::Normal => String::from("white-space: normal"),
                    WhiteSpace::Nowrap => String::from("white-space: nowrap"),
                    WhiteSpace::Pre => String::from("white-space: pre"),
                    WhiteSpace::PreLine => String::from("white-space: pre-line"),
                    WhiteSpace::PreWrap => String::from("white-space: pre-wrap"),
                    WhiteSpace::BreakSpaces => String::from("white-space: break-spaces"),
                });
            }
        }
        if let Some(tw) = self.text_wrap() {
            decls.push(match tw {
                TextWrap::Wrap => String::from("text-wrap: wrap"),
                TextWrap::Nowrap => String::from("text-wrap: nowrap"),
                TextWrap::Balance => String::from("text-wrap: balance"),
                TextWrap::Pretty => String::from("text-wrap: pretty"),
            });
        }
        if let Some(ind) = self.text_indent() {
            decls.push(format!("text-indent: {}", fmt_px(ind)));
        }
        if let Some(ts) = self.tab_size() {
            decls.push(format!("tab-size: {ts}"));
        }
        if let Some(va) = self.vertical_align() {
            decls.push(match va {
                VerticalAlign::Baseline => String::from("vertical-align: baseline"),
                VerticalAlign::Top => String::from("vertical-align: top"),
                VerticalAlign::Middle => String::from("vertical-align: middle"),
                VerticalAlign::Bottom => String::from("vertical-align: bottom"),
                VerticalAlign::TextTop => String::from("vertical-align: text-top"),
                VerticalAlign::TextBottom => String::from("vertical-align: text-bottom"),
                VerticalAlign::Sub => String::from("vertical-align: sub"),
                VerticalAlign::Super => String::from("vertical-align: super"),
                VerticalAlign::Px(px) => format!("vertical-align: {}", fmt_px(px)),
            });
        }
        if let Some(wb) = self.word_break() {
            decls.push(match wb {
                WordBreak::Normal => String::from("word-break: normal"),
                WordBreak::All => String::from("word-break: break-all"),
                WordBreak::Keep => String::from("word-break: keep-all"),
            });
        }
        if let Some(ow) = self.overflow_wrap() {
            decls.push(match ow {
                OverflowWrap::Normal => String::from("overflow-wrap: normal"),
                OverflowWrap::BreakWord => String::from("overflow-wrap: break-word"),
                OverflowWrap::Anywhere => String::from("overflow-wrap: anywhere"),
            });
        }
        if let Some(h) = self.hyphens() {
            decls.push(match h {
                Hyphens::None => String::from("hyphens: none"),
                Hyphens::Manual => String::from("hyphens: manual"),
                Hyphens::Auto => String::from("hyphens: auto"),
            });
        }
        if let Some(cv) = self.content_value() {
            match cv {
                ContentValue::None => decls.push(String::from("content: none")),
                ContentValue::Text => {
                    let s = self.content_str().unwrap_or("");
                    let escaped = s.replace('\\', "\\\\").replace('\'', "\\'");
                    decls.push(format!("content: '{escaped}'"));
                }
            }
        }
    }
}
