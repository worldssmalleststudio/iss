//! W3C Compositing & Blending Level 1 separable and non-separable blend modes.

use iss_core::{BgBlendMode, MixBlendMode};

// ============================================================================
// 1. Exact CSS Compositing & Blending Level 1 + Porter-Duff Plus Modes
// ============================================================================

#[inline]
fn blend_lum(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

#[inline]
fn blend_clip_color(mut c: [f32; 3]) -> [f32; 3] {
    let l = blend_lum(c);
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    if n < 0.0 {
        let denom = (l - n).max(1e-6);
        c[0] = l + ((c[0] - l) * l) / denom;
        c[1] = l + ((c[1] - l) * l) / denom;
        c[2] = l + ((c[2] - l) * l) / denom;
    }
    if x > 1.0 {
        let denom = (x - l).max(1e-6);
        c[0] = l + ((c[0] - l) * (1.0 - l)) / denom;
        c[1] = l + ((c[1] - l) * (1.0 - l)) / denom;
        c[2] = l + ((c[2] - l) * (1.0 - l)) / denom;
    }
    [
        c[0].clamp(0.0, 1.0),
        c[1].clamp(0.0, 1.0),
        c[2].clamp(0.0, 1.0),
    ]
}

#[inline]
fn blend_set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - blend_lum(c);
    blend_clip_color([c[0] + d, c[1] + d, c[2] + d])
}

#[inline]
fn blend_sat(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

#[inline]
fn blend_set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let mut idx = [0usize, 1, 2];
    if c[idx[0]] > c[idx[1]] {
        idx.swap(0, 1);
    }
    if c[idx[1]] > c[idx[2]] {
        idx.swap(1, 2);
    }
    if c[idx[0]] > c[idx[1]] {
        idx.swap(0, 1);
    }
    let min_i = idx[0];
    let mid_i = idx[1];
    let max_i = idx[2];
    let mut out = [0.0f32; 3];
    if c[max_i] > c[min_i] {
        out[mid_i] = ((c[mid_i] - c[min_i]) * s) / (c[max_i] - c[min_i]);
        out[max_i] = s;
        out[min_i] = 0.0;
    }
    out
}

#[inline]
fn blend_chan_hard_light(cb: f32, cs: f32) -> f32 {
    if cs <= 0.5 {
        cb * (2.0 * cs)
    } else {
        let s2 = 2.0 * cs - 1.0;
        cb + s2 - cb * s2
    }
}

#[inline]
fn blend_chan_soft_light(cb: f32, cs: f32) -> f32 {
    if cs <= 0.5 {
        cb - (1.0 - 2.0 * cs) * cb * (1.0 - cb)
    } else {
        let d = if cb <= 0.25 {
            ((16.0 * cb - 12.0) * cb + 4.0) * cb
        } else {
            cb.sqrt()
        };
        cb + (2.0 * cs - 1.0) * (d - cb)
    }
}

#[inline]
fn blend_chan_color_dodge(cb: f32, cs: f32) -> f32 {
    if cb <= 0.0 {
        0.0
    } else if cs >= 1.0 {
        1.0
    } else {
        (cb / (1.0 - cs)).min(1.0)
    }
}

#[inline]
fn blend_chan_color_burn(cb: f32, cs: f32) -> f32 {
    if cb >= 1.0 {
        1.0
    } else if cs <= 0.0 {
        0.0
    } else {
        1.0 - ((1.0 - cb) / cs).min(1.0)
    }
}

#[inline]
fn blend_rgb_core(mode: MixBlendMode, cb: [f32; 3], cs: [f32; 3]) -> [f32; 3] {
    match mode {
        MixBlendMode::Normal => cs,
        MixBlendMode::Multiply => [cb[0] * cs[0], cb[1] * cs[1], cb[2] * cs[2]],
        MixBlendMode::Screen => [
            cb[0] + cs[0] - cb[0] * cs[0],
            cb[1] + cs[1] - cb[1] * cs[1],
            cb[2] + cs[2] - cb[2] * cs[2],
        ],
        MixBlendMode::Overlay => [
            blend_chan_hard_light(cs[0], cb[0]),
            blend_chan_hard_light(cs[1], cb[1]),
            blend_chan_hard_light(cs[2], cb[2]),
        ],
        MixBlendMode::Darken => [cb[0].min(cs[0]), cb[1].min(cs[1]), cb[2].min(cs[2])],
        MixBlendMode::Lighten => [cb[0].max(cs[0]), cb[1].max(cs[1]), cb[2].max(cs[2])],
        MixBlendMode::ColorDodge => [
            blend_chan_color_dodge(cb[0], cs[0]),
            blend_chan_color_dodge(cb[1], cs[1]),
            blend_chan_color_dodge(cb[2], cs[2]),
        ],
        MixBlendMode::ColorBurn => [
            blend_chan_color_burn(cb[0], cs[0]),
            blend_chan_color_burn(cb[1], cs[1]),
            blend_chan_color_burn(cb[2], cs[2]),
        ],
        MixBlendMode::HardLight => [
            blend_chan_hard_light(cb[0], cs[0]),
            blend_chan_hard_light(cb[1], cs[1]),
            blend_chan_hard_light(cb[2], cs[2]),
        ],
        MixBlendMode::SoftLight => [
            blend_chan_soft_light(cb[0], cs[0]),
            blend_chan_soft_light(cb[1], cs[1]),
            blend_chan_soft_light(cb[2], cs[2]),
        ],
        MixBlendMode::Difference => [
            (cb[0] - cs[0]).abs(),
            (cb[1] - cs[1]).abs(),
            (cb[2] - cs[2]).abs(),
        ],
        MixBlendMode::Exclusion => [
            cb[0] + cs[0] - 2.0 * cb[0] * cs[0],
            cb[1] + cs[1] - 2.0 * cb[1] * cs[1],
            cb[2] + cs[2] - 2.0 * cb[2] * cs[2],
        ],
        MixBlendMode::Hue => blend_set_lum(blend_set_sat(cs, blend_sat(cb)), blend_lum(cb)),
        MixBlendMode::Saturation => blend_set_lum(blend_set_sat(cb, blend_sat(cs)), blend_lum(cb)),
        MixBlendMode::Color => blend_set_lum(cs, blend_lum(cb)),
        MixBlendMode::Luminosity => blend_set_lum(cb, blend_lum(cs)),
        MixBlendMode::PlusDarker | MixBlendMode::PlusLighter => cs,
    }
}

/// Converts [`BgBlendMode`] into the corresponding [`MixBlendMode`].
#[inline]
pub(crate) const fn bg_to_mix_blend(m: BgBlendMode) -> MixBlendMode {
    match m {
        BgBlendMode::Normal => MixBlendMode::Normal,
        BgBlendMode::Multiply => MixBlendMode::Multiply,
        BgBlendMode::Screen => MixBlendMode::Screen,
        BgBlendMode::Overlay => MixBlendMode::Overlay,
        BgBlendMode::Darken => MixBlendMode::Darken,
        BgBlendMode::Lighten => MixBlendMode::Lighten,
        BgBlendMode::ColorDodge => MixBlendMode::ColorDodge,
        BgBlendMode::ColorBurn => MixBlendMode::ColorBurn,
        BgBlendMode::HardLight => MixBlendMode::HardLight,
        BgBlendMode::SoftLight => MixBlendMode::SoftLight,
        BgBlendMode::Difference => MixBlendMode::Difference,
        BgBlendMode::Exclusion => MixBlendMode::Exclusion,
        BgBlendMode::Hue => MixBlendMode::Hue,
        BgBlendMode::Saturation => MixBlendMode::Saturation,
        BgBlendMode::Color => MixBlendMode::Color,
        BgBlendMode::Luminosity => MixBlendMode::Luminosity,
    }
}

/// Composites un-premultiplied RGBA source `src` over backdrop `dst` using exact CSS Compositing & Blending 1.
#[inline]
pub(crate) fn blend_rgba(mode: MixBlendMode, dst: [f32; 4], src: [f32; 4]) -> [f32; 4] {
    let as_ = src[3].clamp(0.0, 1.0);
    let ab = dst[3].clamp(0.0, 1.0);
    if as_ <= 0.0 {
        return dst;
    }

    match mode {
        MixBlendMode::PlusLighter => {
            let ao = (as_ + ab).min(1.0);
            if ao <= 1e-6 {
                return [0.0; 4];
            }
            let r = (src[0] * as_ + dst[0] * ab).min(1.0) / ao;
            let g = (src[1] * as_ + dst[1] * ab).min(1.0) / ao;
            let b = (src[2] * as_ + dst[2] * ab).min(1.0) / ao;
            [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), ao]
        }
        MixBlendMode::PlusDarker => {
            let ao = (as_ + ab).min(1.0);
            if ao <= 1e-6 {
                return [0.0; 4];
            }
            let pr = (ao - ((as_ - src[0] * as_) + (ab - dst[0] * ab))).clamp(0.0, ao);
            let pg = (ao - ((as_ - src[1] * as_) + (ab - dst[1] * ab))).clamp(0.0, ao);
            let pb = (ao - ((as_ - src[2] * as_) + (ab - dst[2] * ab))).clamp(0.0, ao);
            [
                (pr / ao).clamp(0.0, 1.0),
                (pg / ao).clamp(0.0, 1.0),
                (pb / ao).clamp(0.0, 1.0),
                ao,
            ]
        }
        _ => {
            let ao = as_ + ab * (1.0 - as_);
            if ao <= 1e-6 {
                return [0.0; 4];
            }
            let cb = [dst[0], dst[1], dst[2]];
            let cs = [src[0], src[1], src[2]];
            let b = blend_rgb_core(mode, cb, cs);
            let cr = [
                (1.0 - ab) * cs[0] + ab * b[0],
                (1.0 - ab) * cs[1] + ab * b[1],
                (1.0 - ab) * cs[2] + ab * b[2],
            ];
            let inv_as = 1.0 - as_;
            let out_r = (as_ * cr[0] + ab * inv_as * cb[0]) / ao;
            let out_g = (as_ * cr[1] + ab * inv_as * cb[1]) / ao;
            let out_b = (as_ * cr[2] + ab * inv_as * cb[2]) / ao;
            [
                out_r.clamp(0.0, 1.0),
                out_g.clamp(0.0, 1.0),
                out_b.clamp(0.0, 1.0),
                ao.clamp(0.0, 1.0),
            ]
        }
    }
}
