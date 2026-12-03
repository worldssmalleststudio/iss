//! Inline CSS serialization for backgrounds, borders, outlines, radii, effects, masks, and filters.

use crate::style::{BgColorKeyword, BgCoord};
use crate::style::{
    BgAttachment, BgClip, BgOrigin, BgRepeat, BgSize, BorderColorKeyword, BorderStyle,
    DropShadowPreset, InsetShadowPreset, OutlineColor, OutlineStyle, ShadowColor, ShadowPreset,
    StyleRef, TextShadowPreset, DEFAULT_BORDER_COLOR,
};
use super::{
    fmt_background_image, fmt_bg_coord, fmt_bg_size_dim, fmt_border_style,
    fmt_mask_image_layers, fmt_num, fmt_px, fmt_shadow_color_css,
};

impl<'a> StyleRef<'a> {
    pub(super) fn emit_visual_base_css(&self, decls: &mut Vec<String>) {
        // Background & Opacity
        if let Some(bg) = self.bg() {
            decls.push(format!("background-color: {}", bg.to_css()));
        } else if let Some(kw) = self.bg_color_keyword() {
            decls.push(match kw {
                BgColorKeyword::Inherit => String::from("background-color: inherit"),
                BgColorKeyword::Current => String::from("background-color: currentColor"),
            });
        }
        if let Some(cb) = self.cold_bg() {
            if let Some(img) = super::theme_vars::fmt_gradient_with_theme_vars(self, cb)
                .or_else(|| fmt_background_image(cb, self.bg_arbitrary_image()))
            {
                decls.push(format!("background-image: {img}"));
            }
            if let Some(att) = cb.attachment {
                decls.push(match att {
                    BgAttachment::Fixed => String::from("background-attachment: fixed"),
                    BgAttachment::Local => String::from("background-attachment: local"),
                    BgAttachment::Scroll => String::from("background-attachment: scroll"),
                });
            }
            if let Some(clip) = cb.clip {
                match clip {
                    BgClip::Border => decls.push(String::from("background-clip: border-box")),
                    BgClip::Padding => decls.push(String::from("background-clip: padding-box")),
                    BgClip::Content => decls.push(String::from("background-clip: content-box")),
                    BgClip::Text => {
                        decls.push(String::from("-webkit-background-clip: text"));
                        decls.push(String::from("background-clip: text"));
                    }
                }
            }
            if let Some(orig) = cb.origin {
                decls.push(match orig {
                    BgOrigin::Border => String::from("background-origin: border-box"),
                    BgOrigin::Padding => String::from("background-origin: padding-box"),
                    BgOrigin::Content => String::from("background-origin: content-box"),
                });
            }
            let pos_x = cb.position_x();
            let pos_y = cb.position_y();
            if pos_x.is_some() || pos_y.is_some() {
                let px = pos_x.unwrap_or(BgCoord::Percent(50.0));
                let py = pos_y.unwrap_or(BgCoord::Percent(50.0));
                decls.push(format!(
                    "background-position: {} {}",
                    fmt_bg_coord(px),
                    fmt_bg_coord(py)
                ));
            }
            if let Some(rep) = cb.repeat {
                decls.push(match rep {
                    BgRepeat::Repeat => String::from("background-repeat: repeat"),
                    BgRepeat::NoRepeat => String::from("background-repeat: no-repeat"),
                    BgRepeat::RepeatX => String::from("background-repeat: repeat-x"),
                    BgRepeat::RepeatY => String::from("background-repeat: repeat-y"),
                    BgRepeat::Space => String::from("background-repeat: space"),
                    BgRepeat::Round => String::from("background-repeat: round"),
                });
            }
            if let Some(sz) = cb.size() {
                match sz {
                    BgSize::Auto => decls.push(String::from("background-size: auto")),
                    BgSize::Cover => decls.push(String::from("background-size: cover")),
                    BgSize::Contain => decls.push(String::from("background-size: contain")),
                    BgSize::Custom(w, h) => decls.push(format!(
                        "background-size: {} {}",
                        fmt_bg_size_dim(w),
                        fmt_bg_size_dim(h)
                    )),
                }
            }
        }
        if let Some(op) = self.opacity() {
            decls.push(format!("opacity: {}", fmt_num(op)));
        }

        // Borders (uniform or per-side widths, styles, and per-side colors/keywords)
        let side_colors = self.border_side_colors();
        let side_kws = self.border_side_color_keywords();
        let has_side_colors =
            side_colors.iter().any(Option::is_some) || side_kws.iter().any(Option::is_some);
        let fmt_side_color = |idx: usize, fallback: Option<&str>| -> Option<String> {
            if let Some(c) = side_colors[idx] {
                Some(c.to_css())
            } else if let Some(kw) = side_kws[idx] {
                Some(String::from(match kw {
                    BorderColorKeyword::Inherit => "inherit",
                    BorderColorKeyword::Current => "currentColor",
                }))
            } else {
                fallback.map(str::to_owned)
            }
        };
        let lbits = self
            .cold()
            .filter(|c| !c.rtl_flipped())
            .map_or(0, crate::style::ColdLayout::logical_bits);
        if self.has_any_border_width_set() {
            let [bt, br, bb, bl] = self.resolved_border_widths();
            let bw_logical = (lbits
                & (crate::style::ColdLayout::LOGICAL_BORDER_START_BIT
                    | crate::style::ColdLayout::LOGICAL_BORDER_END_BIT))
                != 0;
            if let Some(bw) = self.uniform_border_width() {
                decls.push(format!("border-width: {}", fmt_px(bw)));
            } else if bw_logical {
                decls.push(format!("border-top-width: {}", fmt_px(bt)));
                decls.push(format!("border-bottom-width: {}", fmt_px(bb)));
                decls.push(format!("border-inline-start-width: {}", fmt_px(bl)));
                decls.push(format!("border-inline-end-width: {}", fmt_px(br)));
            } else {
                decls.push(format!("border-top-width: {}", fmt_px(bt)));
                decls.push(format!("border-right-width: {}", fmt_px(br)));
                decls.push(format!("border-bottom-width: {}", fmt_px(bb)));
                decls.push(format!("border-left-width: {}", fmt_px(bl)));
            }
            let bs = self.border_style().unwrap_or(BorderStyle::Solid);
            decls.push(format!("border-style: {}", fmt_border_style(bs)));
            if has_side_colors {
                let fallback_css = if let Some(kw) = self.border_color_keyword() {
                    String::from(match kw {
                        BorderColorKeyword::Inherit => "inherit",
                        BorderColorKeyword::Current => "currentColor",
                    })
                } else {
                    self.border_color().unwrap_or(DEFAULT_BORDER_COLOR).to_css()
                };
                let bc_logical = (lbits
                    & (crate::style::ColdLayout::LOGICAL_BORDER_COLOR_START_BIT
                        | crate::style::ColdLayout::LOGICAL_BORDER_COLOR_END_BIT))
                    != 0;
                decls.push(format!(
                    "border-top-color: {}",
                    fmt_side_color(0, Some(&fallback_css)).unwrap()
                ));
                decls.push(format!(
                    "border-bottom-color: {}",
                    fmt_side_color(2, Some(&fallback_css)).unwrap()
                ));
                if bc_logical {
                    decls.push(format!(
                        "border-inline-start-color: {}",
                        fmt_side_color(3, Some(&fallback_css)).unwrap()
                    ));
                    decls.push(format!(
                        "border-inline-end-color: {}",
                        fmt_side_color(1, Some(&fallback_css)).unwrap()
                    ));
                } else {
                    decls.push(format!(
                        "border-right-color: {}",
                        fmt_side_color(1, Some(&fallback_css)).unwrap()
                    ));
                    decls.push(format!(
                        "border-left-color: {}",
                        fmt_side_color(3, Some(&fallback_css)).unwrap()
                    ));
                }
            } else if let Some(kw) = self.border_color_keyword() {
                decls.push(match kw {
                    BorderColorKeyword::Inherit => String::from("border-color: inherit"),
                    BorderColorKeyword::Current => String::from("border-color: currentColor"),
                });
            } else if !super::theme_vars::has_base_binding(
                self,
                crate::style::ThemeVarTarget::BorderColor,
            ) {
                let bc = self.border_color().unwrap_or(DEFAULT_BORDER_COLOR);
                decls.push(format!("border-color: {}", bc.to_css()));
            }
        } else {
            if let Some(bs) = self.border_style() {
                decls.push(format!("border-style: {}", fmt_border_style(bs)));
            }
            if has_side_colors {
                if let Some(c) = fmt_side_color(0, None) { decls.push(format!("border-top-color: {c}")); }
                let r_prop = if (lbits & crate::style::ColdLayout::LOGICAL_BORDER_COLOR_END_BIT) != 0
                {
                    "border-inline-end-color"
                } else {
                    "border-right-color"
                };
                if let Some(c) = fmt_side_color(1, None) { decls.push(format!("{r_prop}: {c}")); }
                if let Some(c) = fmt_side_color(2, None) { decls.push(format!("border-bottom-color: {c}")); }
                let l_prop =
                    if (lbits & crate::style::ColdLayout::LOGICAL_BORDER_COLOR_START_BIT) != 0 {
                        "border-inline-start-color"
                    } else {
                        "border-left-color"
                    };
                if let Some(c) = fmt_side_color(3, None) { decls.push(format!("{l_prop}: {c}")); }
            } else if let Some(bc) = self.border_color() {
                decls.push(format!("border-color: {}", bc.to_css()));
            } else if let Some(kw) = self.border_color_keyword() {
                decls.push(match kw {
                    BorderColorKeyword::Inherit => String::from("border-color: inherit"),
                    BorderColorKeyword::Current => String::from("border-color: currentColor"),
                });
            }
        }

        // Outlines (#102..#105)
        // Per Tailwind CSS v4 docs (`tailwindcss.com/docs/outline-style`):
        // - `outline-none` -> `outline-style: none`
        // - `outline-hidden` -> `outline-style: none` (plus `@media (forced-colors: active)` fallback)
        if let Some(bo) = self.cold_border() {
            match bo.outline_style {
                Some(OutlineStyle::Hidden | OutlineStyle::None) => {
                    decls.push(String::from("outline-style: none"));
                    if let Some(ow) = bo.outline_width.get() {
                        decls.push(format!("outline-width: {}", fmt_px(ow)));
                    }
                    if let Some(off) = bo.outline_offset.get() {
                        decls.push(format!("outline-offset: {}", fmt_px(off)));
                    }
                }
                other => {
                    let eff_style = other.or_else(|| bo.outline_width.is_some().then_some(OutlineStyle::Solid));
                    if let Some(os) = eff_style {
                        decls.push(match os {
                            OutlineStyle::Solid => String::from("outline-style: solid"),
                            OutlineStyle::Dashed => String::from("outline-style: dashed"),
                            OutlineStyle::Dotted => String::from("outline-style: dotted"),
                            OutlineStyle::Double => String::from("outline-style: double"),
                            OutlineStyle::None => String::from("outline-style: none"),
                            OutlineStyle::Hidden => String::from("outline-style: solid"),
                        });
                    }
                    if let Some(ow) = bo.outline_width.get() {
                        decls.push(format!("outline-width: {}", fmt_px(ow)));
                    }
                    if let Some(oc) = bo.outline_color {
                        decls.push(match oc {
                            OutlineColor::Color(c) => format!("outline-color: {}", c.to_css()),
                            OutlineColor::Inherit => String::from("outline-color: inherit"),
                            OutlineColor::Current => String::from("outline-color: currentColor"),
                        });
                    }
                    if let Some(off) = bo.outline_offset.get() {
                        decls.push(format!("outline-offset: {}", fmt_px(off)));
                    }
                }
            }
        }

        // Per-Corner Border Radius (physical or W3C logical corners)
        if let Some([tl, tr, br, bl]) = self.border_radius() {
            let rad_logical = (lbits
                & (crate::style::ColdLayout::LOGICAL_RADIUS_SS_BIT
                    | crate::style::ColdLayout::LOGICAL_RADIUS_SE_BIT
                    | crate::style::ColdLayout::LOGICAL_RADIUS_EE_BIT
                    | crate::style::ColdLayout::LOGICAL_RADIUS_ES_BIT))
                != 0;
            if !rad_logical
                && (tl - tr).abs() < 1e-4
                && (tr - br).abs() < 1e-4
                && (br - bl).abs() < 1e-4
            {
                decls.push(format!("border-radius: {}", fmt_px(tl)));
            } else if rad_logical {
                decls.push(format!("border-start-start-radius: {}", fmt_px(tl)));
                decls.push(format!("border-start-end-radius: {}", fmt_px(tr)));
                decls.push(format!("border-end-end-radius: {}", fmt_px(br)));
                decls.push(format!("border-end-start-radius: {}", fmt_px(bl)));
            } else {
                decls.push(format!("border-top-left-radius: {}", fmt_px(tl)));
                decls.push(format!("border-top-right-radius: {}", fmt_px(tr)));
                decls.push(format!("border-bottom-right-radius: {}", fmt_px(br)));
                decls.push(format!("border-bottom-left-radius: {}", fmt_px(bl)));
            }
        }
    }

    pub(super) fn emit_effects_and_filters_css(&self, decls: &mut Vec<String>) {
        // Section 8: Effects (#106..#119)
        // Inset Shadow + Inset Ring + Ring + Outer Shadow combined in Tailwind v4 canonical order
        let mut shadows: Vec<String> = Vec::new();
        if let Some(ish) = self.inset_shadow() {
            match ish {
                InsetShadowPreset::None => {}
                InsetShadowPreset::Custom => {
                    if let Some(cs) = self.inset_shadow_custom() {
                        let col = match self.inset_shadow_color() {
                            Some(ShadowColor::Color(c)) => match self.inset_shadow_alpha() {
                                Some(a) => c.with_opacity(a).to_css(),
                                None => c.to_css(),
                            },
                            Some(ShadowColor::Current) => String::from("currentColor"),
                            Some(ShadowColor::Inherit) => String::from("inherit"),
                            None | Some(ShadowColor::Initial) => match self.inset_shadow_alpha() {
                                Some(a) => cs.color.with_opacity(a).to_css(),
                                None => cs.color.to_css(),
                            },
                        };
                        shadows.push(format!(
                            "inset {} {} {} {} {col}",
                            fmt_px(cs.dx()),
                            fmt_px(cs.dy()),
                            fmt_px(cs.blur()),
                            fmt_px(cs.spread()),
                        ));
                    }
                }
                preset => {
                    let sc = self.inset_shadow_color();
                    let sa = self.inset_shadow_alpha();
                    for &(dx, dy, blur, spread, def_a) in preset.layers() {
                        let col = fmt_shadow_color_css(sc, sa, def_a);
                        shadows.push(format!(
                            "inset {} {} {} {} {col}",
                            fmt_px(dx),
                            fmt_px(dy),
                            fmt_px(blur),
                            fmt_px(spread),
                        ));
                    }
                }
            }
        }
        if let Some(irw) = self.inset_ring_width() {
            if irw > 0.0 {
                let col = match self.inset_ring_color() {
                    Some(ShadowColor::Color(c)) => c.to_css(),
                    Some(ShadowColor::Inherit) => String::from("inherit"),
                    Some(ShadowColor::Current) | Some(ShadowColor::Initial) | None => {
                        String::from("currentColor")
                    }
                };
                shadows.push(format!("inset 0 0 0 {} {col}", fmt_px(irw)));
            }
        }
        if let Some(rw) = self.ring_width() {
            if rw > 0.0 {
                let inset_prefix = if self.ring_inset() { "inset " } else { "" };
                let rc = if let Some(c) = self.ring_color() {
                    c.to_css()
                } else if let Some(kw) = self.ring_color_keyword() {
                    match kw {
                        BorderColorKeyword::Inherit => String::from("inherit"),
                        BorderColorKeyword::Current => String::from("currentColor"),
                    }
                } else {
                    crate::style::DEFAULT_RING_COLOR.to_css()
                };
                shadows.push(format!("{inset_prefix}0 0 0 {} {rc}", fmt_px(rw)));
            }
        }
        if let Some(sh) = self.shadow() {
            match sh {
                ShadowPreset::None => {
                    if shadows.is_empty() {
                        shadows.push(String::from("none"));
                    }
                }
                ShadowPreset::Custom => {
                    if let Some(cs) = self.shadow_custom() {
                        let col = match self.shadow_color() {
                            Some(ShadowColor::Color(c)) => match self.shadow_alpha() {
                                Some(a) => c.with_opacity(a).to_css(),
                                None => c.to_css(),
                            },
                            Some(ShadowColor::Current) => String::from("currentColor"),
                            Some(ShadowColor::Inherit) => String::from("inherit"),
                            None | Some(ShadowColor::Initial) => match self.shadow_alpha() {
                                Some(a) => cs.color.with_opacity(a).to_css(),
                                None => cs.color.to_css(),
                            },
                        };
                        shadows.push(format!(
                            "{} {} {} {} {col}",
                            fmt_px(cs.dx()),
                            fmt_px(cs.dy()),
                            fmt_px(cs.blur()),
                            fmt_px(cs.spread()),
                        ));
                    }
                }
                preset => {
                    let sc = self.shadow_color();
                    let sa = self.shadow_alpha();
                    if matches!(sc, None | Some(ShadowColor::Initial)) && sa.is_none() {
                        shadows.push(preset.to_css().to_owned());
                    } else {
                        for &(dx, dy, blur, spread, def_a) in preset.layers() {
                            let col = fmt_shadow_color_css(sc, sa, def_a);
                            shadows.push(format!(
                                "{} {} {} {} {col}",
                                fmt_px(dx),
                                fmt_px(dy),
                                fmt_px(blur),
                                fmt_px(spread),
                            ));
                        }
                    }
                }
            }
        } else if self.inset_shadow() == Some(InsetShadowPreset::None) && shadows.is_empty() {
            shadows.push(String::from("none"));
        }
        if !shadows.is_empty() {
            decls.push(format!("box-shadow: {}", shadows.join(", ")));
        }

        // Text Shadow (#107)
        if let Some(tsh) = self.text_shadow() {
            match tsh {
                TextShadowPreset::None => decls.push(String::from("text-shadow: none")),
                TextShadowPreset::Custom => {
                    if let Some(cs) = self.text_shadow_custom() {
                        let col = match self.text_shadow_color() {
                            Some(ShadowColor::Color(c)) => match self.text_shadow_alpha() {
                                Some(a) => c.with_opacity(a).to_css(),
                                None => c.to_css(),
                            },
                            Some(ShadowColor::Current) => String::from("currentColor"),
                            Some(ShadowColor::Inherit) => String::from("inherit"),
                            None | Some(ShadowColor::Initial) => match self.text_shadow_alpha() {
                                Some(a) => cs.color.with_opacity(a).to_css(),
                                None => cs.color.to_css(),
                            },
                        };
                        decls.push(format!(
                            "text-shadow: {} {} {} {col}",
                            fmt_px(cs.dx()),
                            fmt_px(cs.dy()),
                            fmt_px(cs.blur()),
                        ));
                    }
                }
                preset => {
                    let sc = self.text_shadow_color();
                    let sa = self.text_shadow_alpha();
                    let layers: Vec<String> = preset
                        .layers()
                        .iter()
                        .map(|&(dx, dy, blur, def_a)| {
                            let col = fmt_shadow_color_css(sc, sa, def_a);
                            format!("{} {} {} {col}", fmt_px(dx), fmt_px(dy), fmt_px(blur))
                        })
                        .collect();
                    if !layers.is_empty() {
                        decls.push(format!("text-shadow: {}", layers.join(", ")));
                    }
                }
            }
        }

        // Blend Modes (#109..#110)
        if let Some(mbm) = self.mix_blend_mode() {
            decls.push(format!("mix-blend-mode: {}", mbm.to_css()));
        }
        if let Some(bbm) = self.bg_blend_mode() {
            decls.push(format!("background-blend-mode: {}", bbm.to_css()));
        }

        // Masking (#111..#119)
        if let Some(ef) = self.cold_effects() {
            let mut emitted_composite = false;
            if let Some((mask_img, is_grad_mask)) =
                fmt_mask_image_layers(ef, self.mask_arbitrary_image())
            {
                decls.push(format!("mask-image: {mask_img}"));
                if is_grad_mask {
                    let comp = ef
                        .mask_composite()
                        .unwrap_or(crate::style::MaskComposite::Intersect);
                    decls.push(format!("mask-composite: {}", comp.to_css()));
                    emitted_composite = true;
                }
            }
            if !emitted_composite {
                if let Some(mc) = ef.mask_composite() {
                    decls.push(format!("mask-composite: {}", mc.to_css()));
                }
            }
            if let Some(mc) = ef.mask_clip() {
                decls.push(format!("mask-clip: {}", mc.to_css()));
            }
            if let Some(mm) = ef.mask_mode() {
                decls.push(format!("mask-mode: {}", mm.to_css()));
            }
            if let Some(mo) = ef.mask_origin() {
                decls.push(format!("mask-origin: {}", mo.to_css()));
            }
            let mpx = ef.mask_position_x();
            let mpy = ef.mask_position_y();
            if mpx.is_some() || mpy.is_some() {
                let x = mpx.unwrap_or(BgCoord::Percent(50.0));
                let y = mpy.unwrap_or(BgCoord::Percent(50.0));
                decls.push(format!(
                    "mask-position: {} {}",
                    fmt_bg_coord(x),
                    fmt_bg_coord(y)
                ));
            }
            if let Some(mr) = ef.mask_repeat() {
                decls.push(format!("mask-repeat: {}", mr.to_css()));
            }
            if let Some(ms) = ef.mask_size() {
                match ms {
                    BgSize::Auto => decls.push(String::from("mask-size: auto")),
                    BgSize::Cover => decls.push(String::from("mask-size: cover")),
                    BgSize::Contain => decls.push(String::from("mask-size: contain")),
                    BgSize::Custom(w, h) => decls.push(format!(
                        "mask-size: {} {}",
                        fmt_bg_size_dim(w),
                        fmt_bg_size_dim(h)
                    )),
                }
            }
            if let Some(mt) = ef.mask_type() {
                decls.push(format!("mask-type: {}", mt.to_css()));
            }
        }

        // Section 9: Element Filters (#120..#129) and Backdrop Filters (#130..#139)
        if let Some(fi) = self.cold_filters() {
            if fi.filter_none() {
                decls.push(String::from("filter: none"));
            } else if let Some(raw) = self.filter_arbitrary() {
                decls.push(format!("filter: {raw}"));
            } else {
                let mut fns: Vec<String> = Vec::new();
                if let Some(b) = fi.blur() {
                    fns.push(format!("blur({})", fmt_px(b)));
                }
                if let Some(v) = fi.brightness() {
                    fns.push(format!("brightness({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.contrast() {
                    fns.push(format!("contrast({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.grayscale() {
                    fns.push(format!("grayscale({}%)", fmt_num(v * 100.0)));
                }
                if let Some(deg) = fi.hue_rotate() {
                    fns.push(format!("hue-rotate({}deg)", fmt_num(deg)));
                }
                if let Some(v) = fi.invert() {
                    fns.push(format!("invert({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.saturate() {
                    fns.push(format!("saturate({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.sepia() {
                    fns.push(format!("sepia({}%)", fmt_num(v * 100.0)));
                }
                if let Some(ds) = fi.drop_shadow() {
                    match ds {
                        DropShadowPreset::None => {}
                        DropShadowPreset::Custom => {
                            let cs = fi.drop_shadow_custom;
                            let col = match fi.drop_shadow_color() {
                                Some(ShadowColor::Color(c)) => match fi.drop_shadow_alpha() {
                                    Some(a) => c.with_opacity(a).to_css(),
                                    None => c.to_css(),
                                },
                                Some(ShadowColor::Current) => String::from("currentColor"),
                                Some(ShadowColor::Inherit) => String::from("inherit"),
                                None | Some(ShadowColor::Initial) => match fi.drop_shadow_alpha() {
                                    Some(a) => cs.color.with_opacity(a).to_css(),
                                    None => cs.color.to_css(),
                                },
                            };
                            fns.push(format!(
                                "drop-shadow({} {} {} {col})",
                                fmt_px(cs.dx()),
                                fmt_px(cs.dy()),
                                fmt_px(cs.blur()),
                            ));
                        }
                        preset => {
                            if let Some((dx, dy, blur, def_a)) = preset.layer() {
                                let col = fmt_shadow_color_css(
                                    fi.drop_shadow_color(),
                                    fi.drop_shadow_alpha(),
                                    def_a,
                                );
                                fns.push(format!(
                                    "drop-shadow({} {} {} {col})",
                                    fmt_px(dx),
                                    fmt_px(dy),
                                    fmt_px(blur),
                                ));
                            }
                        }
                    }
                }
                if !fns.is_empty() {
                    decls.push(format!("filter: {}", fns.join(" ")));
                } else if fi.blur_none() || fi.drop_shadow() == Some(DropShadowPreset::None) {
                    decls.push(String::from("filter: none"));
                }
            }

            if fi.backdrop_filter_none() {
                decls.push(String::from("backdrop-filter: none"));
            } else if let Some(raw) = self.backdrop_filter_arbitrary() {
                decls.push(format!("backdrop-filter: {raw}"));
            } else {
                let mut bfns: Vec<String> = Vec::new();
                if let Some(b) = fi.backdrop_blur() {
                    bfns.push(format!("blur({})", fmt_px(b)));
                }
                if let Some(v) = fi.backdrop_brightness() {
                    bfns.push(format!("brightness({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.backdrop_contrast() {
                    bfns.push(format!("contrast({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.backdrop_grayscale() {
                    bfns.push(format!("grayscale({}%)", fmt_num(v * 100.0)));
                }
                if let Some(deg) = fi.backdrop_hue_rotate() {
                    bfns.push(format!("hue-rotate({}deg)", fmt_num(deg)));
                }
                if let Some(v) = fi.backdrop_invert() {
                    bfns.push(format!("invert({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.backdrop_opacity() {
                    bfns.push(format!("opacity({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.backdrop_saturate() {
                    bfns.push(format!("saturate({}%)", fmt_num(v * 100.0)));
                }
                if let Some(v) = fi.backdrop_sepia() {
                    bfns.push(format!("sepia({}%)", fmt_num(v * 100.0)));
                }
                if !bfns.is_empty() {
                    decls.push(format!("backdrop-filter: {}", bfns.join(" ")));
                } else if fi.backdrop_blur_none() {
                    decls.push(String::from("backdrop-filter: none"));
                }
            }
        }
    }
}
