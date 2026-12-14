//! Inline CSS serialization for backgrounds, borders, outlines, radii, effects, masks, and filters.

use crate::style::{BgColorKeyword, BgCoord};
use crate::style::{
    BgAttachment, BgClip, BgOrigin, BgRepeat, BgSize, BorderColorKeyword, BorderStyle,
    DropShadowPreset, InsetShadowPreset, OutlineColor, OutlineStyle, ShadowColor, ShadowPreset,
    StyleRef, TextShadowPreset,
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
        let lbits = super::base_logical_css_mask(self);
        let mixed = super::base_mixed_logical_css(self);
        if self.has_any_border_width_set() {
            let bw_raw = self.hot().border_width;
            let bw_logical = (lbits & (super::CSS_LOG_BORDER_START | super::CSS_LOG_BORDER_END))
                != 0
                || mixed.bw_start.is_some()
                || mixed.bw_end.is_some();
            if !bw_logical {
                if let Some(bw) = self.uniform_border_width() {
                    decls.push(format!("border-width: {}", fmt_px(bw)));
                } else {
                    if let Some(bt) = bw_raw[0].get() {
                        decls.push(format!("border-top-width: {}", fmt_px(bt)));
                    }
                    if let Some(br) = bw_raw[1].get() {
                        decls.push(format!("border-right-width: {}", fmt_px(br)));
                    }
                    if let Some(bb) = bw_raw[2].get() {
                        decls.push(format!("border-bottom-width: {}", fmt_px(bb)));
                    }
                    if let Some(bl) = bw_raw[3].get() {
                        decls.push(format!("border-left-width: {}", fmt_px(bl)));
                    }
                }
            } else {
                if let Some(bt) = bw_raw[0].get() {
                    decls.push(format!("border-top-width: {}", fmt_px(bt)));
                }
                if let Some(bb) = bw_raw[2].get() {
                    decls.push(format!("border-bottom-width: {}", fmt_px(bb)));
                }
                match (mixed.bw_start, mixed.bw_left) {
                    (Some((ss, vs)), Some((sl, vl))) => {
                        if ss <= sl {
                            decls.push(format!("border-inline-start-width: {}", fmt_px(vs)));
                            decls.push(format!("border-left-width: {}", fmt_px(vl)));
                        } else {
                            decls.push(format!("border-left-width: {}", fmt_px(vl)));
                            decls.push(format!("border-inline-start-width: {}", fmt_px(vs)));
                        }
                    }
                    (Some((_, vs)), None) => {
                        decls.push(format!("border-inline-start-width: {}", fmt_px(vs)));
                    }
                    _ => {
                        if let Some(bl) = bw_raw[3].get() {
                            if (lbits & super::CSS_LOG_BORDER_START) != 0 {
                                decls.push(format!("border-inline-start-width: {}", fmt_px(bl)));
                            } else {
                                decls.push(format!("border-left-width: {}", fmt_px(bl)));
                            }
                        }
                    }
                }
                match (mixed.bw_end, mixed.bw_right) {
                    (Some((se, ve)), Some((sr, vr))) => {
                        if se <= sr {
                            decls.push(format!("border-inline-end-width: {}", fmt_px(ve)));
                            decls.push(format!("border-right-width: {}", fmt_px(vr)));
                        } else {
                            decls.push(format!("border-right-width: {}", fmt_px(vr)));
                            decls.push(format!("border-inline-end-width: {}", fmt_px(ve)));
                        }
                    }
                    (Some((_, ve)), None) => {
                        decls.push(format!("border-inline-end-width: {}", fmt_px(ve)));
                    }
                    _ => {
                        if let Some(br) = bw_raw[1].get() {
                            if (lbits & super::CSS_LOG_BORDER_END) != 0 {
                                decls.push(format!("border-inline-end-width: {}", fmt_px(br)));
                            } else {
                                decls.push(format!("border-right-width: {}", fmt_px(br)));
                            }
                        }
                    }
                }
            }
            let bs = self.border_style().unwrap_or(BorderStyle::Solid);
            decls.push(format!("border-style: {}", fmt_border_style(bs)));
            if has_side_colors {
                let fallback_css = if let Some(kw) = self.border_color_keyword() {
                    String::from(match kw {
                        BorderColorKeyword::Inherit => "inherit",
                        BorderColorKeyword::Current => "currentColor",
                    })
                } else if let Some(bc) = self.border_color() {
                    bc.to_css()
                } else {
                    String::from("currentColor")
                };
                let bc_logical =
                    (lbits & (super::CSS_LOG_BCOLOR_START | super::CSS_LOG_BCOLOR_END)) != 0
                        || mixed.bc_start.is_some()
                        || mixed.bc_end.is_some();
                decls.push(format!(
                    "border-top-color: {}",
                    fmt_side_color(0, Some(&fallback_css)).unwrap()
                ));
                decls.push(format!(
                    "border-bottom-color: {}",
                    fmt_side_color(2, Some(&fallback_css)).unwrap()
                ));
                if bc_logical {
                    match (mixed.bc_start, mixed.bc_left) {
                        (Some((ss, vs)), Some((sl, vl))) => {
                            if ss <= sl {
                                decls.push(format!("border-inline-start-color: {}", vs.to_css()));
                                decls.push(format!("border-left-color: {}", vl.to_css()));
                            } else {
                                decls.push(format!("border-left-color: {}", vl.to_css()));
                                decls.push(format!("border-inline-start-color: {}", vs.to_css()));
                            }
                        }
                        (Some((_, vs)), None) => {
                            decls.push(format!("border-inline-start-color: {}", vs.to_css()));
                        }
                        _ => {
                            let l_prop = if (lbits & super::CSS_LOG_BCOLOR_START) != 0 {
                                "border-inline-start-color"
                            } else {
                                "border-left-color"
                            };
                            decls.push(format!(
                                "{l_prop}: {}",
                                fmt_side_color(3, Some(&fallback_css)).unwrap()
                            ));
                        }
                    }
                    match (mixed.bc_end, mixed.bc_right) {
                        (Some((se, ve)), Some((sr, vr))) => {
                            if se <= sr {
                                decls.push(format!("border-inline-end-color: {}", ve.to_css()));
                                decls.push(format!("border-right-color: {}", vr.to_css()));
                            } else {
                                decls.push(format!("border-right-color: {}", vr.to_css()));
                                decls.push(format!("border-inline-end-color: {}", ve.to_css()));
                            }
                        }
                        (Some((_, ve)), None) => {
                            decls.push(format!("border-inline-end-color: {}", ve.to_css()));
                        }
                        _ => {
                            let r_prop = if (lbits & super::CSS_LOG_BCOLOR_END) != 0 {
                                "border-inline-end-color"
                            } else {
                                "border-right-color"
                            };
                            decls.push(format!(
                                "{r_prop}: {}",
                                fmt_side_color(1, Some(&fallback_css)).unwrap()
                            ));
                        }
                    }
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
                match self.border_color() {
                    Some(bc) => decls.push(format!("border-color: {}", bc.to_css())),
                    None => decls.push(String::from("border-color: currentColor")),
                }
            }
        } else {
            if let Some(bs) = self.border_style() {
                decls.push(format!("border-style: {}", fmt_border_style(bs)));
            }
            if has_side_colors {
                if let Some(bc) = self.border_color() {
                    decls.push(format!("border-color: {}", bc.to_css()));
                } else if let Some(kw) = self.border_color_keyword() {
                    decls.push(match kw {
                        BorderColorKeyword::Inherit => String::from("border-color: inherit"),
                        BorderColorKeyword::Current => String::from("border-color: currentColor"),
                    });
                }
                if let Some(c) = fmt_side_color(0, None) { decls.push(format!("border-top-color: {c}")); }
                match (mixed.bc_end, mixed.bc_right) {
                    (Some((se, ve)), Some((sr, vr))) => {
                        if se <= sr {
                            decls.push(format!("border-inline-end-color: {}", ve.to_css()));
                            decls.push(format!("border-right-color: {}", vr.to_css()));
                        } else {
                            decls.push(format!("border-right-color: {}", vr.to_css()));
                            decls.push(format!("border-inline-end-color: {}", ve.to_css()));
                        }
                    }
                    (Some((_, ve)), None) => decls.push(format!("border-inline-end-color: {}", ve.to_css())),
                    _ => {
                        let r_prop = if (lbits & super::CSS_LOG_BCOLOR_END) != 0 {
                            "border-inline-end-color"
                        } else {
                            "border-right-color"
                        };
                        if let Some(c) = fmt_side_color(1, None) { decls.push(format!("{r_prop}: {c}")); }
                    }
                }
                if let Some(c) = fmt_side_color(2, None) { decls.push(format!("border-bottom-color: {c}")); }
                match (mixed.bc_start, mixed.bc_left) {
                    (Some((ss, vs)), Some((sl, vl))) => {
                        if ss <= sl {
                            decls.push(format!("border-inline-start-color: {}", vs.to_css()));
                            decls.push(format!("border-left-color: {}", vl.to_css()));
                        } else {
                            decls.push(format!("border-left-color: {}", vl.to_css()));
                            decls.push(format!("border-inline-start-color: {}", vs.to_css()));
                        }
                    }
                    (Some((_, vs)), None) => decls.push(format!("border-inline-start-color: {}", vs.to_css())),
                    _ => {
                        let l_prop = if (lbits & super::CSS_LOG_BCOLOR_START) != 0 {
                            "border-inline-start-color"
                        } else {
                            "border-left-color"
                        };
                        if let Some(c) = fmt_side_color(3, None) { decls.push(format!("{l_prop}: {c}")); }
                    }
                }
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

        // Per-Corner Border Radius (physical or W3C logical corners, partial-safe, including `0px` resets)
        if self.hot().border_radius.iter().any(|v| v.is_some()) {
            let fmt_rad = |r: f32| {
                if r < 0.0 {
                    format!("{}%", fmt_num(-r))
                } else {
                    fmt_px(r)
                }
            };
            let rad_raw = self.hot().border_radius;
            let rad_logical = (lbits
                & (super::CSS_LOG_RAD_SS
                    | super::CSS_LOG_RAD_SE
                    | super::CSS_LOG_RAD_EE
                    | super::CSS_LOG_RAD_ES))
                != 0
                || mixed.rad_ss.is_some()
                || mixed.rad_se.is_some()
                || mixed.rad_ee.is_some()
                || mixed.rad_es.is_some();
            if !rad_logical {
                if let (Some(tl), Some(tr), Some(br), Some(bl)) = (
                    rad_raw[0].get(),
                    rad_raw[1].get(),
                    rad_raw[2].get(),
                    rad_raw[3].get(),
                ) {
                    if (tl - tr).abs() < 1e-4
                        && (tr - br).abs() < 1e-4
                        && (br - bl).abs() < 1e-4
                    {
                        decls.push(format!("border-radius: {}", fmt_rad(tl)));
                    } else {
                        decls.push(format!("border-top-left-radius: {}", fmt_rad(tl)));
                        decls.push(format!("border-top-right-radius: {}", fmt_rad(tr)));
                        decls.push(format!("border-bottom-right-radius: {}", fmt_rad(br)));
                        decls.push(format!("border-bottom-left-radius: {}", fmt_rad(bl)));
                    }
                } else {
                    if let Some(tl) = rad_raw[0].get() {
                        decls.push(format!("border-top-left-radius: {}", fmt_rad(tl)));
                    }
                    if let Some(tr) = rad_raw[1].get() {
                        decls.push(format!("border-top-right-radius: {}", fmt_rad(tr)));
                    }
                    if let Some(br) = rad_raw[2].get() {
                        decls.push(format!("border-bottom-right-radius: {}", fmt_rad(br)));
                    }
                    if let Some(bl) = rad_raw[3].get() {
                        decls.push(format!("border-bottom-left-radius: {}", fmt_rad(bl)));
                    }
                }
            } else {
                let emit_corner_pair = |decls: &mut Vec<String>,
                                        log_val: Option<(u32, f32)>,
                                        phys_val: Option<(u32, f32)>,
                                        raw_opt: Option<f32>,
                                        log_bit: u32,
                                        log_name: &str,
                                        phys_name: &str| {
                    match (log_val, phys_val) {
                        (Some((sl, vl)), Some((sp, vp))) => {
                            if sl <= sp {
                                decls.push(format!("{log_name}: {}", fmt_rad(vl)));
                                decls.push(format!("{phys_name}: {}", fmt_rad(vp)));
                            } else {
                                decls.push(format!("{phys_name}: {}", fmt_rad(vp)));
                                decls.push(format!("{log_name}: {}", fmt_rad(vl)));
                            }
                        }
                        (Some((_, vl)), None) => decls.push(format!("{log_name}: {}", fmt_rad(vl))),
                        (None, Some((_, vp))) => decls.push(format!("{phys_name}: {}", fmt_rad(vp))),
                        (None, None) => {
                            if let Some(v) = raw_opt {
                                if (lbits & log_bit) != 0 {
                                    decls.push(format!("{log_name}: {}", fmt_rad(v)));
                                } else {
                                    decls.push(format!("{phys_name}: {}", fmt_rad(v)));
                                }
                            }
                        }
                    }
                };
                emit_corner_pair(
                    decls,
                    mixed.rad_ss,
                    mixed.rad_tl,
                    rad_raw[0].get(),
                    super::CSS_LOG_RAD_SS,
                    "border-start-start-radius",
                    "border-top-left-radius",
                );
                emit_corner_pair(
                    decls,
                    mixed.rad_se,
                    mixed.rad_tr,
                    rad_raw[1].get(),
                    super::CSS_LOG_RAD_SE,
                    "border-start-end-radius",
                    "border-top-right-radius",
                );
                emit_corner_pair(
                    decls,
                    mixed.rad_ee,
                    mixed.rad_br,
                    rad_raw[2].get(),
                    super::CSS_LOG_RAD_EE,
                    "border-end-end-radius",
                    "border-bottom-right-radius",
                );
                emit_corner_pair(
                    decls,
                    mixed.rad_es,
                    mixed.rad_bl,
                    rad_raw[3].get(),
                    super::CSS_LOG_RAD_ES,
                    "border-end-start-radius",
                    "border-bottom-left-radius",
                );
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
                    String::from("currentColor")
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

        if let Some(cp) = self.clip_path_raw() {
            decls.push(format!("clip-path: {cp}"));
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
