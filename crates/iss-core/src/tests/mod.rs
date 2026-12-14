//! Unit tests for `iss-core` style IR, parser, typed builders, and CSS emitter.

mod adversarial_fuzz;
mod cascade_cold_fixes;
mod cascade_phase1;
mod cascade_phase2_3;
mod cascade_phase4;
mod cascade_round3_fixes;
mod cascade_round4_fixes;
mod ir_and_layout;
mod m13_to_m15;
mod m17_selectors;
mod m18_states_p2;
mod m19_responsive_dark;
mod m20_theme_vars;
mod parser_spec_v04;
mod style_spec_laws;
mod v4_wave1;
mod v4_wave2;
mod visual_and_effects;

use crate::css::{
    emit_verified_css, emit_verified_css_rules, emit_verified_css_rules_with_theme_mode,
};
use crate::values::{FilterOp, ResolvedLength, TransformOp};
use crate::{
    parse_classes, schema::TestSchemaRuntime, BgCoord, IssStyle, IssThemeMode, Overflow,
    StyleRef, StyleSpec, SvgPaint, TextOverflow, WhiteSpace,
};

fn resolved_len_to_bg_coord(l: &ResolvedLength) -> BgCoord {
    match *l {
        ResolvedLength::Px(v) => BgCoord::Px(v),
        ResolvedLength::Percent(p) => BgCoord::Percent(p),
        ResolvedLength::Linear { px, pct } => {
            if pct == 0.0 {
                BgCoord::Px(px)
            } else {
                BgCoord::Percent(pct)
            }
        }
        ResolvedLength::Calc(_) => BgCoord::Px(l.resolve_px(0.0)),
    }
}

impl StyleSpec {
    pub(super) fn to_inline_css(&self) -> String {
        emit_verified_css::<TestSchemaRuntime>(self)
    }

    pub(super) fn to_css_rules(&self, scope_selector: &str) -> Vec<String> {
        emit_verified_css_rules::<TestSchemaRuntime>(self, scope_selector)
    }

    pub(super) fn to_css_rules_with_theme_mode(
        &self,
        scope_selector: &str,
        theme_mode: IssThemeMode,
    ) -> Vec<String> {
        emit_verified_css_rules_with_theme_mode::<TestSchemaRuntime>(
            self,
            scope_selector,
            theme_mode,
        )
    }

    pub(super) fn get_scale_x(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.transforms.iter().rev().find_map(|op| match op {
                TransformOp::Scale3d(x, _, _) => Some(*x),
                _ => None,
            })
        })
    }

    pub(super) fn get_scale_y(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.transforms.iter().rev().find_map(|op| match op {
                TransformOp::Scale3d(_, y, _) => Some(*y),
                _ => None,
            })
        })
    }

    pub(super) fn get_scale_z(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.transforms.iter().rev().find_map(|op| match op {
                TransformOp::Scale3d(_, _, z) => Some(*z),
                _ => None,
            })
        })
    }

    pub(super) fn get_rotate(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.transforms.iter().rev().find_map(|op| match op {
                TransformOp::Rotate3d(x, y, z, deg) if *x == 0.0 && *y == 0.0 && *z == 1.0 => {
                    Some(*deg)
                }
                _ => None,
            })
        })
    }

    pub(super) fn get_rotate_x(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.transforms.iter().rev().find_map(|op| match op {
                TransformOp::Rotate3d(x, y, z, deg) if *x == 1.0 && *y == 0.0 && *z == 0.0 => {
                    Some(*deg)
                }
                _ => None,
            })
        })
    }

    pub(super) fn get_rotate_y(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.transforms.iter().rev().find_map(|op| match op {
                TransformOp::Rotate3d(x, y, z, deg) if *x == 0.0 && *y == 1.0 && *z == 0.0 => {
                    Some(*deg)
                }
                _ => None,
            })
        })
    }

    pub(super) fn get_translate_x(&self) -> Option<BgCoord> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.transforms.iter().rev().find_map(|op| match op {
                TransformOp::Translate3d(x, _, _) if *x != 0.0 => Some(BgCoord::Px(*x)),
                TransformOp::TranslatePct(px, _) if *px != 0.0 => Some(BgCoord::Percent(*px)),
                _ => None,
            })
        })
    }

    pub(super) fn get_translate_y(&self) -> Option<BgCoord> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.transforms.iter().rev().find_map(|op| match op {
                TransformOp::Translate3d(_, y, _) if *y != 0.0 => Some(BgCoord::Px(*y)),
                TransformOp::TranslatePct(_, py) if *py != 0.0 => Some(BgCoord::Percent(*py)),
                _ => None,
            })
        })
    }

    pub(super) fn get_translate_z(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.transforms.iter().rev().find_map(|op| match op {
                TransformOp::Translate3d(_, _, z) if *z != 0.0 => Some(*z),
                _ => None,
            })
        })
    }

    pub(super) fn get_skew_x(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.transforms.iter().rev().find_map(|op| match op {
                TransformOp::Skew(x, _) if *x != 0.0 => Some(*x),
                _ => None,
            })
        })
    }

    pub(super) fn get_skew_y(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.transforms.iter().rev().find_map(|op| match op {
                TransformOp::Skew(_, y) if *y != 0.0 => Some(*y),
                _ => None,
            })
        })
    }

    pub(super) fn get_svg_fill(&self) -> Option<SvgPaint> {
        self.compute_default().surface.svg_fill
    }

    pub(super) fn get_svg_stroke(&self) -> Option<SvgPaint> {
        self.compute_default().surface.svg_stroke
    }

    pub(super) fn get_svg_stroke_width(&self) -> Option<f32> {
        self.compute_default().surface.svg_stroke_width
    }

    pub(super) fn is_truncate(&self) -> bool {
        let c = self.compute_default();
        c.layout.overflow_x == Overflow::Hidden
            && c.text.env.white_space == WhiteSpace::Nowrap
            && c.text
                .reset
                .as_ref()
                .is_some_and(|r| r.text_overflow == TextOverflow::Ellipsis)
    }

    pub(super) fn filter_blur(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.filters.iter().rev().find_map(|op| match op {
                FilterOp::Blur(v) => Some(*v),
                _ => None,
            })
        })
    }

    pub(super) fn filter_brightness(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.filters.iter().rev().find_map(|op| match op {
                FilterOp::Brightness(v) => Some(*v),
                _ => None,
            })
        })
    }

    pub(super) fn filter_contrast(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.filters.iter().rev().find_map(|op| match op {
                FilterOp::Contrast(v) => Some(*v),
                _ => None,
            })
        })
    }

    pub(super) fn filter_grayscale(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.filters.iter().rev().find_map(|op| match op {
                FilterOp::Grayscale(v) => Some(*v),
                _ => None,
            })
        })
    }

    pub(super) fn filter_hue_rotate(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.filters.iter().rev().find_map(|op| match op {
                FilterOp::HueRotateDeg(v) => Some(*v),
                _ => None,
            })
        })
    }

    pub(super) fn filter_invert(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.filters.iter().rev().find_map(|op| match op {
                FilterOp::Invert(v) => Some(*v),
                _ => None,
            })
        })
    }

    pub(super) fn filter_saturate(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.filters.iter().rev().find_map(|op| match op {
                FilterOp::Saturate(v) => Some(*v),
                _ => None,
            })
        })
    }

    pub(super) fn filter_sepia(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.filters.iter().rev().find_map(|op| match op {
                FilterOp::Sepia(v) => Some(*v),
                _ => None,
            })
        })
    }

    pub(super) fn backdrop_blur(&self) -> Option<f32> {
        self.compute_default().effects.as_ref().and_then(|e| {
            e.backdrop_filters.iter().rev().find_map(|op| match op {
                FilterOp::Blur(v) => Some(*v),
                _ => None,
            })
        })
    }

    pub(super) fn origin_x(&self) -> Option<BgCoord> {
        self.compute_default()
            .effects
            .as_ref()
            .map(|e| resolved_len_to_bg_coord(&e.transform_origin[0]))
    }

    pub(super) fn origin_y(&self) -> Option<BgCoord> {
        self.compute_default()
            .effects
            .as_ref()
            .map(|e| resolved_len_to_bg_coord(&e.transform_origin[1]))
    }
}

impl StyleRef<'_> {
    pub(super) fn filter_blur(&self) -> Option<f32> {
        self.as_spec().filter_blur()
    }
    pub(super) fn filter_brightness(&self) -> Option<f32> {
        self.as_spec().filter_brightness()
    }
    pub(super) fn filter_contrast(&self) -> Option<f32> {
        self.as_spec().filter_contrast()
    }
    pub(super) fn filter_grayscale(&self) -> Option<f32> {
        self.as_spec().filter_grayscale()
    }
    pub(super) fn filter_hue_rotate(&self) -> Option<f32> {
        self.as_spec().filter_hue_rotate()
    }
    pub(super) fn filter_invert(&self) -> Option<f32> {
        self.as_spec().filter_invert()
    }
    pub(super) fn filter_saturate(&self) -> Option<f32> {
        self.as_spec().filter_saturate()
    }
    pub(super) fn filter_sepia(&self) -> Option<f32> {
        self.as_spec().filter_sepia()
    }
    pub(super) fn backdrop_blur(&self) -> Option<f32> {
        self.as_spec().backdrop_blur()
    }
    pub(super) fn origin_x(&self) -> Option<BgCoord> {
        self.as_spec().origin_x()
    }
    pub(super) fn origin_y(&self) -> Option<BgCoord> {
        self.as_spec().origin_y()
    }
    pub(super) fn get_scale_x(&self) -> Option<f32> {
        self.as_spec().get_scale_x()
    }
    pub(super) fn get_scale_y(&self) -> Option<f32> {
        self.as_spec().get_scale_y()
    }
    pub(super) fn get_rotate(&self) -> Option<f32> {
        self.as_spec().get_rotate()
    }
    pub(super) fn get_translate_x(&self) -> Option<BgCoord> {
        self.as_spec().get_translate_x()
    }
    pub(super) fn get_translate_y(&self) -> Option<BgCoord> {
        self.as_spec().get_translate_y()
    }
    pub(super) fn get_skew_x(&self) -> Option<f32> {
        self.as_spec().get_skew_x()
    }
    pub(super) fn get_skew_y(&self) -> Option<f32> {
        self.as_spec().get_skew_y()
    }
}

pub(super) fn assert_tw_eq(cls: &str, typed: IssStyle) {
    let parsed = parse_classes(cls).unwrap_or_else(|e| panic!("failed to parse '{cls}': {e}"));
    assert_eq!(parsed, typed, "mismatch for '{cls}'");
}
