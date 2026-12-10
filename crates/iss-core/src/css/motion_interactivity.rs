//! Inline CSS serialization for tables, transforms, transitions, animations, SVG, a11y, and interactivity.

use crate::style::BgCoord;
use crate::style::{
    AccentColor, AnimationPreset, Appearance, CaretColor, ColorScheme, Cursor, FieldSizing,
    ForcedColorAdjust, PointerEvents, Resize, ScrollBehavior, ScrollSnapAlign, ScrollSnapStop,
    ScrollSnapStrictness, ScrollSnapType, ScrollbarColorPart, ScrollbarGutter, ScrollbarWidth,
    StepPosition, StyleRef, SvgPaint, TransitionBehavior, TransitionProperty, TransitionTiming,
    UserSelect, WillChange,
};
use super::{fmt_bg_coord, fmt_num, fmt_px};

impl<'a> StyleRef<'a> {
    pub(super) fn emit_motion_and_interactivity_css(&self, decls: &mut Vec<String>) {
        // Section 10: Tables (#140..#143) & Section 12: Transforms + Zoom (#150..#160)
        if let Some(tr) = self.cold_transforms() {
            if let Some(bc) = tr.border_collapse() {
                decls.push(format!("border-collapse: {}", bc.to_css()));
            }
            if tr.border_spacing_x().is_some() || tr.border_spacing_y().is_some() {
                let sx = tr.border_spacing_x().unwrap_or(0.0);
                let sy = tr.border_spacing_y().unwrap_or(0.0);
                decls.push(format!("border-spacing: {} {}", fmt_px(sx), fmt_px(sy)));
            }
            if let Some(tl) = tr.table_layout() {
                decls.push(format!("table-layout: {}", tl.to_css()));
            }
            if let Some(cs) = tr.caption_side() {
                decls.push(format!("caption-side: {}", cs.to_css()));
            }

            if let Some(bv) = tr.backface_visibility() {
                decls.push(format!("backface-visibility: {}", bv.to_css()));
            }
            if tr.perspective_none() {
                decls.push(String::from("perspective: none"));
            } else if let Some(p) = tr.perspective() {
                decls.push(format!("perspective: {}", fmt_px(p)));
            }
            if tr.perspective_origin_x().is_some() || tr.perspective_origin_y().is_some() {
                let px = tr.perspective_origin_x().unwrap_or(BgCoord::Percent(50.0));
                let py = tr.perspective_origin_y().unwrap_or(BgCoord::Percent(50.0));
                decls.push(format!(
                    "perspective-origin: {} {}",
                    fmt_bg_coord(px),
                    fmt_bg_coord(py)
                ));
            }
            if let Some(ts) = tr.transform_style() {
                decls.push(format!("transform-style: {}", ts.to_css()));
            }
            if tr.origin_x().is_some() || tr.origin_y().is_some() || tr.origin_z().is_some() {
                let ox = tr.origin_x().unwrap_or(BgCoord::Percent(50.0));
                let oy = tr.origin_y().unwrap_or(BgCoord::Percent(50.0));
                if let Some(oz) = tr.origin_z() {
                    decls.push(format!(
                        "transform-origin: {} {} {}",
                        fmt_bg_coord(ox),
                        fmt_bg_coord(oy),
                        fmt_px(oz)
                    ));
                } else {
                    decls.push(format!(
                        "transform-origin: {} {}",
                        fmt_bg_coord(ox),
                        fmt_bg_coord(oy)
                    ));
                }
            }
            if tr.translate_none() {
                decls.push(String::from("translate: none"));
            } else if tr.translate_x().is_some()
                || tr.translate_y().is_some()
                || tr.translate_z().is_some()
                || tr.translate_3d()
            {
                let tx = tr.translate_x().unwrap_or(BgCoord::Px(0.0));
                let ty = tr.translate_y().unwrap_or(BgCoord::Px(0.0));
                if tr.translate_z().is_some() || tr.translate_3d() {
                    let tz = tr.translate_z().unwrap_or(0.0);
                    decls.push(format!(
                        "translate: {} {} {}",
                        fmt_bg_coord(tx),
                        fmt_bg_coord(ty),
                        fmt_px(tz)
                    ));
                } else {
                    decls.push(format!(
                        "translate: {} {}",
                        fmt_bg_coord(tx),
                        fmt_bg_coord(ty)
                    ));
                }
            }
            if tr.rotate_none() {
                decls.push(String::from("rotate: none"));
            } else if let Some(deg) = tr.rotate() {
                decls.push(format!("rotate: {}deg", fmt_num(deg)));
            }
            if tr.scale_none() {
                decls.push(String::from("scale: none"));
            } else if tr.scale_x().is_some()
                || tr.scale_y().is_some()
                || tr.scale_z().is_some()
                || tr.scale_3d()
            {
                let sx = tr.scale_x().unwrap_or(1.0) * 100.0;
                let sy = tr.scale_y().unwrap_or(1.0) * 100.0;
                if tr.scale_z().is_some() || tr.scale_3d() {
                    let sz = tr.scale_z().unwrap_or(1.0) * 100.0;
                    decls.push(format!(
                        "scale: {}% {}% {}%",
                        fmt_num(sx),
                        fmt_num(sy),
                        fmt_num(sz)
                    ));
                } else {
                    decls.push(format!("scale: {}% {}%", fmt_num(sx), fmt_num(sy)));
                }
            }
            if tr.transform_none() {
                decls.push(String::from("transform: none"));
            } else if let Some(raw) = self.transform_arbitrary() {
                decls.push(format!("transform: {raw}"));
            } else {
                let mut tfns: Vec<String> = Vec::new();
                if tr.transform_gpu() {
                    tfns.push(String::from("translateZ(0)"));
                }
                if let Some(rx) = tr.rotate_x() {
                    tfns.push(format!("rotateX({}deg)", fmt_num(rx)));
                }
                if let Some(ry) = tr.rotate_y() {
                    tfns.push(format!("rotateY({}deg)", fmt_num(ry)));
                }
                if let Some(rz) = tr.rotate_z() {
                    tfns.push(format!("rotateZ({}deg)", fmt_num(rz)));
                }
                if let Some(kx) = tr.skew_x() {
                    tfns.push(format!("skewX({}deg)", fmt_num(kx)));
                }
                if let Some(ky) = tr.skew_y() {
                    tfns.push(format!("skewY({}deg)", fmt_num(ky)));
                }
                if !tfns.is_empty() {
                    decls.push(format!("transform: {}", tfns.join(" ")));
                }
            }
            if tr.zoom_normal() {
                decls.push(String::from("zoom: normal"));
            } else if let Some(z) = tr.zoom() {
                decls.push(format!("zoom: {}%", fmt_num(z * 100.0)));
            }
        }

        // Section 11 Transitions & Animation (#144..#149), Section 14 SVG (#181..#183), Section 15 A11y (#184 + sr-only)
        if let Some(m) = self.cold_motion() {
            let mut has_active_transition = false;
            if let Some(tp) = m.transition_property() {
                match tp {
                    TransitionProperty::Default => {
                        decls.push(String::from(
                            "transition-property: color, background-color, border-color, outline-color, text-decoration-color, fill, stroke, --tw-gradient-from, --tw-gradient-via, --tw-gradient-to, opacity, box-shadow, transform, translate, scale, rotate, filter, -webkit-backdrop-filter, backdrop-filter",
                        ));
                        has_active_transition = true;
                    }
                    TransitionProperty::All => {
                        decls.push(String::from("transition-property: all"));
                        has_active_transition = true;
                    }
                    TransitionProperty::Colors => {
                        decls.push(String::from(
                            "transition-property: color, background-color, border-color, outline-color, text-decoration-color, fill, stroke, --tw-gradient-from, --tw-gradient-via, --tw-gradient-to",
                        ));
                        has_active_transition = true;
                    }
                    TransitionProperty::Opacity => {
                        decls.push(String::from("transition-property: opacity"));
                        has_active_transition = true;
                    }
                    TransitionProperty::Shadow => {
                        decls.push(String::from("transition-property: box-shadow"));
                        has_active_transition = true;
                    }
                    TransitionProperty::Transform => {
                        decls.push(String::from("transition-property: transform, translate, scale, rotate"));
                        has_active_transition = true;
                    }
                    TransitionProperty::None => {
                        decls.push(String::from("transition-property: none"));
                    }
                    TransitionProperty::Custom => {
                        if let Some(custom) = self.transition_property_custom() {
                            decls.push(format!("transition-property: {custom}"));
                            has_active_transition = true;
                        }
                    }
                }
            }
            if let Some(tb) = m.transition_behavior() {
                let s = match tb {
                    TransitionBehavior::Normal => "normal",
                    TransitionBehavior::Discrete => "allow-discrete",
                };
                decls.push(format!("transition-behavior: {s}"));
            }
            if let Some(tt) = m.timing() {
                match tt {
                    TransitionTiming::Linear => decls.push(String::from("transition-timing-function: linear")),
                    TransitionTiming::In => decls.push(String::from("transition-timing-function: cubic-bezier(0.4, 0, 1, 1)")),
                    TransitionTiming::Out => decls.push(String::from("transition-timing-function: cubic-bezier(0, 0, 0.2, 1)")),
                    TransitionTiming::InOut => decls.push(String::from("transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1)")),
                    TransitionTiming::Initial => decls.push(String::from("transition-timing-function: initial")),
                    TransitionTiming::CubicBezier => {
                        let [x1, y1, x2, y2] = m.bezier;
                        decls.push(format!(
                            "transition-timing-function: cubic-bezier({}, {}, {}, {})",
                            fmt_num(x1),
                            fmt_num(y1),
                            fmt_num(x2),
                            fmt_num(y2)
                        ));
                    }
                    TransitionTiming::Steps => {
                        if let Some((cnt, pos)) = m.timing_steps() {
                            let pos_str = match pos {
                                StepPosition::JumpEnd => "jump-end",
                                StepPosition::JumpStart => "jump-start",
                                StepPosition::JumpNone => "jump-none",
                                StepPosition::JumpBoth => "jump-both",
                            };
                            decls.push(format!("transition-timing-function: steps({cnt}, {pos_str})"));
                        }
                    }
                    TransitionTiming::Custom => {
                        if let Some(custom) = self.transition_timing_custom() {
                            decls.push(format!("transition-timing-function: {custom}"));
                        }
                    }
                }
            } else if has_active_transition {
                decls.push(String::from(
                    "transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1)",
                ));
            }
            if let Some(ms) = m.duration_ms() {
                decls.push(format!("transition-duration: {}ms", fmt_num(ms)));
            } else if m.duration_initial() {
                decls.push(String::from("transition-duration: initial"));
            } else if m.duration_is_custom() {
                if let Some(custom) = self.transition_duration_custom() {
                    decls.push(format!("transition-duration: {custom}"));
                }
            } else if has_active_transition {
                decls.push(String::from("transition-duration: 150ms"));
            }
            if let Some(ms) = m.delay_ms() {
                decls.push(format!("transition-delay: {}ms", fmt_num(ms)));
            } else if m.delay_is_custom() {
                if let Some(custom) = self.transition_delay_custom() {
                    decls.push(format!("transition-delay: {custom}"));
                }
            }
            if let Some(anim) = m.animation() {
                match anim {
                    AnimationPreset::None => decls.push(String::from("animation: none")),
                    AnimationPreset::Spin => decls.push(String::from("animation: spin 1s linear infinite")),
                    AnimationPreset::Ping => decls.push(String::from("animation: ping 1s cubic-bezier(0, 0, 0.2, 1) infinite")),
                    AnimationPreset::Pulse => decls.push(String::from("animation: pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite")),
                    AnimationPreset::Bounce => decls.push(String::from("animation: bounce 1s infinite")),
                    AnimationPreset::Custom => {
                        if let Some(custom) = self.animation_custom() {
                            decls.push(format!("animation: {custom}"));
                        }
                    }
                }
            }
            if let Some(fill) = m.fill() {
                match fill {
                    SvgPaint::None => decls.push(String::from("fill: none")),
                    SvgPaint::Inherit => decls.push(String::from("fill: inherit")),
                    SvgPaint::Current => decls.push(String::from("fill: currentColor")),
                    SvgPaint::Color(c) => decls.push(format!("fill: {}", c.to_css())),
                }
            }
            if let Some(stroke) = m.stroke() {
                match stroke {
                    SvgPaint::None => decls.push(String::from("stroke: none")),
                    SvgPaint::Inherit => decls.push(String::from("stroke: inherit")),
                    SvgPaint::Current => decls.push(String::from("stroke: currentColor")),
                    SvgPaint::Color(c) => decls.push(format!("stroke: {}", c.to_css())),
                }
            }
            if let Some(sw) = m.stroke_width() {
                if m.stroke_width_is_px() {
                    decls.push(format!("stroke-width: {}px", fmt_num(sw)));
                } else {
                    decls.push(format!("stroke-width: {}", fmt_num(sw)));
                }
            }
            if let Some(fca) = m.forced_color_adjust() {
                let s = match fca {
                    ForcedColorAdjust::Auto => "auto",
                    ForcedColorAdjust::None => "none",
                };
                decls.push(format!("forced-color-adjust: {s}"));
            }
            if m.is_sr_only() {
                decls.push(String::from("position: absolute"));
                decls.push(String::from("width: 1px"));
                decls.push(String::from("height: 1px"));
                decls.push(String::from("padding: 0"));
                decls.push(String::from("margin: -1px"));
                decls.push(String::from("overflow: hidden"));
                decls.push(String::from("clip-path: inset(50%)"));
                decls.push(String::from("white-space: nowrap"));
                decls.push(String::from("border-width: 0"));
            }
        }

        // Section 13: Interactivity (#161..#180)
        if let Some(ia) = self.cold_interactivity() {
            if let Some(ac) = ia.accent_color() {
                match ac {
                    AccentColor::Auto => decls.push(String::from("accent-color: auto")),
                    AccentColor::Inherit => decls.push(String::from("accent-color: inherit")),
                    AccentColor::Current => decls.push(String::from("accent-color: currentColor")),
                    AccentColor::Color(c) => decls.push(format!("accent-color: {}", c.to_css())),
                    AccentColor::Custom
                        if !super::theme_vars::has_base_binding(
                            self,
                            crate::style::ThemeVarTarget::AccentColor,
                        ) =>
                    {
                        if let Some(custom) = self.accent_color_custom() {
                            decls.push(format!("accent-color: {custom}"));
                        }
                    }
                    AccentColor::Custom => {}
                }
            }
            if let Some(ap) = ia.appearance() {
                let s = match ap {
                    Appearance::None => "none",
                    Appearance::Auto => "auto",
                };
                decls.push(format!("appearance: {s}"));
            }
            if let Some(cc) = ia.caret_color() {
                match cc {
                    CaretColor::Auto => decls.push(String::from("caret-color: auto")),
                    CaretColor::Inherit => decls.push(String::from("caret-color: inherit")),
                    CaretColor::Current => decls.push(String::from("caret-color: currentColor")),
                    CaretColor::Color(c) => decls.push(format!("caret-color: {}", c.to_css())),
                    CaretColor::Custom => {
                        if let Some(custom) = self.caret_color_custom() {
                            decls.push(format!("caret-color: {custom}"));
                        }
                    }
                }
            }
            if let Some(cs) = ia.color_scheme() {
                let s = match cs {
                    ColorScheme::Normal => "normal",
                    ColorScheme::Dark => "dark",
                    ColorScheme::Light => "light",
                    ColorScheme::LightDark => "light dark",
                    ColorScheme::OnlyDark => "only dark",
                    ColorScheme::OnlyLight => "only light",
                };
                decls.push(format!("color-scheme: {s}"));
            }
            if let Some(cur) = ia.cursor() {
                match cur {
                    Cursor::Custom => {
                        if let Some(custom) = self.cursor_custom() {
                            decls.push(format!("cursor: {custom}"));
                        }
                    }
                    other => decls.push(format!("cursor: {}", other.to_css())),
                }
            }
            if let Some(fs) = ia.field_sizing() {
                let s = match fs {
                    FieldSizing::Fixed => "fixed",
                    FieldSizing::Content => "content",
                };
                decls.push(format!("field-sizing: {s}"));
            }
            if let Some(pe) = ia.pointer_events() {
                let s = match pe {
                    PointerEvents::None => "none",
                    PointerEvents::Auto => "auto",
                };
                decls.push(format!("pointer-events: {s}"));
            }
            if let Some(r) = ia.resize() {
                let s = match r {
                    Resize::None => "none",
                    Resize::Both => "both",
                    Resize::Vertical => "vertical",
                    Resize::Horizontal => "horizontal",
                };
                decls.push(format!("resize: {s}"));
            }
            if let Some(sb) = ia.scroll_behavior() {
                let s = match sb {
                    ScrollBehavior::Auto => "auto",
                    ScrollBehavior::Smooth => "smooth",
                };
                decls.push(format!("scroll-behavior: {s}"));
            }
            let thumb = ia.scrollbar_thumb();
            let track = ia.scrollbar_track();
            if thumb.is_some() || track.is_some() {
                if thumb == Some(ScrollbarColorPart::Custom) {
                    if let Some(custom) = self.scrollbar_color_custom() {
                        decls.push(format!("scrollbar-color: {custom}"));
                    }
                } else if (thumb == Some(ScrollbarColorPart::Auto) && track.is_none())
                    || (track == Some(ScrollbarColorPart::Auto) && thumb.is_none())
                    || (thumb == Some(ScrollbarColorPart::Auto) && track == Some(ScrollbarColorPart::Auto))
                {
                    decls.push(String::from("scrollbar-color: auto"));
                } else if (thumb == Some(ScrollbarColorPart::Inherit) && matches!(track, None | Some(ScrollbarColorPart::Inherit | ScrollbarColorPart::Auto)))
                    || (track == Some(ScrollbarColorPart::Inherit) && matches!(thumb, None | Some(ScrollbarColorPart::Inherit | ScrollbarColorPart::Auto)))
                {
                    // CSS Scrollbars Level 1: `inherit` is only valid as a CSS-wide keyword for the entire property.
                    decls.push(String::from("scrollbar-color: inherit"));
                } else {
                    let fmt_part = |p: Option<ScrollbarColorPart>, default_css: &str| -> String {
                        match p {
                            Some(ScrollbarColorPart::Auto | ScrollbarColorPart::Inherit | ScrollbarColorPart::Custom) | None => {
                                String::from(default_css)
                            }
                            Some(ScrollbarColorPart::Current) => String::from("currentColor"),
                            Some(ScrollbarColorPart::Color(c)) => c.to_css(),
                        }
                    };
                    let th_s = fmt_part(thumb, "currentColor");
                    let tr_s = fmt_part(track, "transparent");
                    decls.push(format!("scrollbar-color: {th_s} {tr_s}"));
                }
            }
            if let Some(sw) = ia.scrollbar_width() {
                let s = match sw {
                    ScrollbarWidth::Auto => "auto",
                    ScrollbarWidth::Thin => "thin",
                    ScrollbarWidth::None => "none",
                };
                decls.push(format!("scrollbar-width: {s}"));
            }
            if let Some(sg) = ia.scrollbar_gutter() {
                let s = match sg {
                    ScrollbarGutter::Auto => "auto",
                    ScrollbarGutter::Stable => "stable",
                    ScrollbarGutter::StableBothEdges => "stable both-edges",
                };
                decls.push(format!("scrollbar-gutter: {s}"));
            }
            let lbits = super::base_logical_css_mask(self);
            let mixed = super::base_mixed_logical_css(self);
            if ia.has_scroll_margin() {
                let sm = ia.scroll_margin_px();
                if let Some(v) = sm[0] {
                    decls.push(format!("scroll-margin-top: {}", fmt_px(v)));
                }
                match (mixed.scroll_m_end, mixed.scroll_m_right) {
                    (Some((se, ve)), Some((sr, vr))) => {
                        if se <= sr {
                            decls.push(format!("scroll-margin-inline-end: {}", fmt_px(ve)));
                            decls.push(format!("scroll-margin-right: {}", fmt_px(vr)));
                        } else {
                            decls.push(format!("scroll-margin-right: {}", fmt_px(vr)));
                            decls.push(format!("scroll-margin-inline-end: {}", fmt_px(ve)));
                        }
                    }
                    (Some((_, ve)), None) => {
                        decls.push(format!("scroll-margin-inline-end: {}", fmt_px(ve)));
                    }
                    _ => {
                        if let Some(v) = sm[1] {
                            let prop = if (lbits & super::CSS_LOG_SCROLL_M_END) != 0 {
                                "scroll-margin-inline-end"
                            } else {
                                "scroll-margin-right"
                            };
                            decls.push(format!("{prop}: {}", fmt_px(v)));
                        }
                    }
                }
                if let Some(v) = sm[2] {
                    decls.push(format!("scroll-margin-bottom: {}", fmt_px(v)));
                }
                match (mixed.scroll_m_start, mixed.scroll_m_left) {
                    (Some((ss, vs)), Some((sl, vl))) => {
                        if ss <= sl {
                            decls.push(format!("scroll-margin-inline-start: {}", fmt_px(vs)));
                            decls.push(format!("scroll-margin-left: {}", fmt_px(vl)));
                        } else {
                            decls.push(format!("scroll-margin-left: {}", fmt_px(vl)));
                            decls.push(format!("scroll-margin-inline-start: {}", fmt_px(vs)));
                        }
                    }
                    (Some((_, vs)), None) => {
                        decls.push(format!("scroll-margin-inline-start: {}", fmt_px(vs)));
                    }
                    _ => {
                        if let Some(v) = sm[3] {
                            let prop = if (lbits & super::CSS_LOG_SCROLL_M_START) != 0 {
                                "scroll-margin-inline-start"
                            } else {
                                "scroll-margin-left"
                            };
                            decls.push(format!("{prop}: {}", fmt_px(v)));
                        }
                    }
                }
            }
            if ia.has_scroll_padding() {
                let sp = ia.scroll_padding_px();
                if let Some(v) = sp[0] {
                    decls.push(format!("scroll-padding-top: {}", fmt_px(v)));
                }
                match (mixed.scroll_p_end, mixed.scroll_p_right) {
                    (Some((se, ve)), Some((sr, vr))) => {
                        if se <= sr {
                            decls.push(format!("scroll-padding-inline-end: {}", fmt_px(ve)));
                            decls.push(format!("scroll-padding-right: {}", fmt_px(vr)));
                        } else {
                            decls.push(format!("scroll-padding-right: {}", fmt_px(vr)));
                            decls.push(format!("scroll-padding-inline-end: {}", fmt_px(ve)));
                        }
                    }
                    (Some((_, ve)), None) => {
                        decls.push(format!("scroll-padding-inline-end: {}", fmt_px(ve)));
                    }
                    _ => {
                        if let Some(v) = sp[1] {
                            let prop = if (lbits & super::CSS_LOG_SCROLL_P_END) != 0 {
                                "scroll-padding-inline-end"
                            } else {
                                "scroll-padding-right"
                            };
                            decls.push(format!("{prop}: {}", fmt_px(v)));
                        }
                    }
                }
                if let Some(v) = sp[2] {
                    decls.push(format!("scroll-padding-bottom: {}", fmt_px(v)));
                }
                match (mixed.scroll_p_start, mixed.scroll_p_left) {
                    (Some((ss, vs)), Some((sl, vl))) => {
                        if ss <= sl {
                            decls.push(format!("scroll-padding-inline-start: {}", fmt_px(vs)));
                            decls.push(format!("scroll-padding-left: {}", fmt_px(vl)));
                        } else {
                            decls.push(format!("scroll-padding-left: {}", fmt_px(vl)));
                            decls.push(format!("scroll-padding-inline-start: {}", fmt_px(vs)));
                        }
                    }
                    (Some((_, vs)), None) => {
                        decls.push(format!("scroll-padding-inline-start: {}", fmt_px(vs)));
                    }
                    _ => {
                        if let Some(v) = sp[3] {
                            let prop = if (lbits & super::CSS_LOG_SCROLL_P_START) != 0 {
                                "scroll-padding-inline-start"
                            } else {
                                "scroll-padding-left"
                            };
                            decls.push(format!("{prop}: {}", fmt_px(v)));
                        }
                    }
                }
            }
            if let Some(ssa) = ia.scroll_snap_align() {
                let s = match ssa {
                    ScrollSnapAlign::Start => "start",
                    ScrollSnapAlign::End => "end",
                    ScrollSnapAlign::Center => "center",
                    ScrollSnapAlign::None => "none",
                };
                decls.push(format!("scroll-snap-align: {s}"));
            }
            if let Some(sss) = ia.scroll_snap_stop() {
                let s = match sss {
                    ScrollSnapStop::Normal => "normal",
                    ScrollSnapStop::Always => "always",
                };
                decls.push(format!("scroll-snap-stop: {s}"));
            }
            if let Some(sst) = ia.scroll_snap_type() {
                match sst {
                    ScrollSnapType::None => decls.push(String::from("scroll-snap-type: none")),
                    axis => {
                        let axis_s = match axis {
                            ScrollSnapType::X => "x",
                            ScrollSnapType::Y => "y",
                            ScrollSnapType::Both => "both",
                            ScrollSnapType::None => unreachable!(),
                        };
                        let strict_s = match ia.scroll_snap_strictness() {
                            Some(ScrollSnapStrictness::Mandatory) => "mandatory",
                            Some(ScrollSnapStrictness::Proximity) | None => "proximity",
                        };
                        decls.push(format!("scroll-snap-type: {axis_s} {strict_s}"));
                    }
                }
            }
            let ta = ia.touch_action();
            if !ta.is_empty() {
                if let Some(excl) = ta.exclusive_css() {
                    decls.push(format!("touch-action: {excl}"));
                } else {
                    let mut parts: Vec<&'static str> = Vec::with_capacity(3);
                    if let Some(px) = ta.pan_x_css() {
                        parts.push(px);
                    }
                    if let Some(py) = ta.pan_y_css() {
                        parts.push(py);
                    }
                    if ta.has_pinch_zoom() {
                        parts.push("pinch-zoom");
                    }
                    if !parts.is_empty() {
                        decls.push(format!("touch-action: {}", parts.join(" ")));
                    }
                }
            }
            if let Some(us) = ia.user_select() {
                let s = match us {
                    UserSelect::None => "none",
                    UserSelect::Text => "text",
                    UserSelect::All => "all",
                    UserSelect::Auto => "auto",
                };
                decls.push(format!("user-select: {s}"));
            }
            if let Some(wc) = ia.will_change() {
                match wc {
                    WillChange::Auto => decls.push(String::from("will-change: auto")),
                    WillChange::Scroll => decls.push(String::from("will-change: scroll-position")),
                    WillChange::Contents => decls.push(String::from("will-change: contents")),
                    WillChange::Transform => decls.push(String::from("will-change: transform")),
                    WillChange::Custom => {
                        if let Some(custom) = self.will_change_custom() {
                            decls.push(format!("will-change: {custom}"));
                        }
                    }
                }
            }
        }
    }
}
