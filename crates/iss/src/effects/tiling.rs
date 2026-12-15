//! Unified CSS Backgrounds 3 (3.4) / CSS Masking 1 (7.6) tile axis solver.
//!
//! Shared across `backgrounds/url_image.rs`, `backgrounds/raster.rs`, `backgrounds/mod.rs`
//! (including GPU gradient tiling), and `effects/masks.rs` so `repeat`, `no-repeat`,
//! `repeat-x`, `repeat-y`, `round`, and `space` obey one spec-exact geometry implementation.
//!
//! Critical spec invariants enforced here:
//! - `space` repeats along an axis whenever `floor(origin_len / raw_tile) >= 2`, EVEN when the
//!   remainder is zero (`gap == 0.0`, e.g. `132px / 22px == 6`). Never branch on `gap > 0.0`.
//! - When `repeat == Space` and `n >= 2` on an axis, `background-position` / `mask-position` is
//!   ignored on that axis so the first and last tiles sit flush against the origin box edges.
//! - When `repeat == Space` and `n < 2`, only a single tile is drawn (`repeats = false`), placed
//!   normally by `position`.

use iss_core::values::ResolvedLength;
use iss_core::{BgRepeat, MaskRepeat};

/// Per-axis repeat mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AxisRepeat {
    Repeat,
    NoRepeat,
    Round,
    Space,
}

/// Solved single-axis tiling geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TileAxisLayout {
    /// Final tile extent along this axis (after `round` rescaling if applicable), >= 1.0.
    pub tile_size: f32,
    /// Stride between consecutive tile starts (`tile_size + gap`), >= `tile_size`.
    pub stride: f32,
    /// Anchor offset relative to the origin box start (`0.0` when `Space` fits >= 2 tiles).
    pub pos_offset: f32,
    /// Whether this axis repeats (for `Space`, true iff `floor(origin / raw_tile) >= 2`).
    pub repeats: bool,
}

/// Solved 2D tile grid geometry in target-local coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TileGridLayout {
    pub tw: f32,
    pub th: f32,
    pub anchor_x: f32,
    pub anchor_y: f32,
    pub stride_x: f32,
    pub stride_y: f32,
    pub repeat_x: bool,
    pub repeat_y: bool,
}

#[inline]
pub(crate) fn resolve_pos_offset(len: &ResolvedLength, container: f32, tile: f32) -> f32 {
    match len {
        ResolvedLength::Percent(p) => (container - tile) * (*p * 0.01),
        other => other.resolve_px(container - tile),
    }
}

/// Solves CSS Backgrounds 3 / CSS Masking 1 tiling geometry for one axis.
#[inline]
pub(crate) fn compute_tile_axis(
    origin_len: f32,
    raw_tile_len: f32,
    repeat: AxisRepeat,
    pos: &ResolvedLength,
) -> TileAxisLayout {
    let origin = origin_len.max(1.0);
    let raw = raw_tile_len.max(1.0);
    match repeat {
        AxisRepeat::NoRepeat => {
            let pos_offset = resolve_pos_offset(pos, origin, raw);
            TileAxisLayout {
                tile_size: raw,
                stride: raw,
                pos_offset,
                repeats: false,
            }
        }
        AxisRepeat::Repeat => {
            let pos_offset = resolve_pos_offset(pos, origin, raw);
            TileAxisLayout {
                tile_size: raw,
                stride: raw,
                pos_offset,
                repeats: true,
            }
        }
        AxisRepeat::Round => {
            let n = (origin / raw).round().max(1.0);
            let tile_size = (origin / n).max(1.0);
            let pos_offset = resolve_pos_offset(pos, origin, tile_size);
            TileAxisLayout {
                tile_size,
                stride: tile_size,
                pos_offset,
                repeats: true,
            }
        }
        AxisRepeat::Space => {
            let n = (origin / raw).floor();
            if n >= 2.0 {
                let gap = ((origin - n * raw) / (n - 1.0)).max(0.0);
                TileAxisLayout {
                    tile_size: raw,
                    stride: (raw + gap).max(raw),
                    pos_offset: 0.0,
                    repeats: true,
                }
            } else {
                let pos_offset = resolve_pos_offset(pos, origin, raw);
                TileAxisLayout {
                    tile_size: raw,
                    stride: raw,
                    pos_offset,
                    repeats: false,
                }
            }
        }
    }
}

#[inline]
pub(crate) fn bg_repeat_axes(repeat: BgRepeat) -> (AxisRepeat, AxisRepeat) {
    match repeat {
        BgRepeat::Repeat => (AxisRepeat::Repeat, AxisRepeat::Repeat),
        BgRepeat::NoRepeat => (AxisRepeat::NoRepeat, AxisRepeat::NoRepeat),
        BgRepeat::RepeatX => (AxisRepeat::Repeat, AxisRepeat::NoRepeat),
        BgRepeat::RepeatY => (AxisRepeat::NoRepeat, AxisRepeat::Repeat),
        BgRepeat::Round => (AxisRepeat::Round, AxisRepeat::Round),
        BgRepeat::Space => (AxisRepeat::Space, AxisRepeat::Space),
    }
}

#[inline]
pub(crate) fn mask_repeat_axes(repeat: MaskRepeat) -> (AxisRepeat, AxisRepeat) {
    match repeat {
        MaskRepeat::Repeat => (AxisRepeat::Repeat, AxisRepeat::Repeat),
        MaskRepeat::NoRepeat => (AxisRepeat::NoRepeat, AxisRepeat::NoRepeat),
        MaskRepeat::RepeatX => (AxisRepeat::Repeat, AxisRepeat::NoRepeat),
        MaskRepeat::RepeatY => (AxisRepeat::NoRepeat, AxisRepeat::Repeat),
        MaskRepeat::Round => (AxisRepeat::Round, AxisRepeat::Round),
        MaskRepeat::Space => (AxisRepeat::Space, AxisRepeat::Space),
    }
}

/// Solves a 2D tile grid given origin offset/size, raw tile size, per-axis repeat modes, and position.
#[allow(clippy::too_many_arguments)]
#[inline]
pub(crate) fn compute_tile_grid(
    origin_off_x: f32,
    origin_off_y: f32,
    origin_w: f32,
    origin_h: f32,
    raw_tw: f32,
    raw_th: f32,
    rep_x: AxisRepeat,
    rep_y: AxisRepeat,
    pos: &(ResolvedLength, ResolvedLength),
) -> TileGridLayout {
    let ax = compute_tile_axis(origin_w, raw_tw, rep_x, &pos.0);
    let ay = compute_tile_axis(origin_h, raw_th, rep_y, &pos.1);
    TileGridLayout {
        tw: ax.tile_size,
        th: ay.tile_size,
        anchor_x: origin_off_x + ax.pos_offset,
        anchor_y: origin_off_y + ay.pos_offset,
        stride_x: ax.stride,
        stride_y: ay.stride,
        repeat_x: ax.repeats,
        repeat_y: ay.repeats,
    }
}

/// Maps a coordinate delta (`coord - anchor`) into a tile-local coordinate in `[0, tile_size)`,
/// returning `None` inside inter-tile `space` gaps or outside a non-repeating tile.
#[inline]
pub(crate) fn sample_tile_axis(
    delta: f32,
    tile_size: f32,
    stride: f32,
    repeats: bool,
) -> Option<f32> {
    if repeats {
        let m = delta.rem_euclid(stride);
        (m < tile_size).then_some(m)
    } else {
        (delta >= 0.0 && delta < tile_size).then_some(delta)
    }
}

/// Encodes `(repeat_x, repeat_y)` into the 2-bit flag passed to the WGSL analytical gradient shader.
#[cfg(feature = "wgpu")]
#[inline]
pub(crate) fn encode_gpu_repeat_bits(repeat_x: bool, repeat_y: bool) -> u32 {
    u32::from(repeat_x) | (u32::from(repeat_y) << 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_exact_multiple_repeats_all_tiles_and_ignores_position() {
        // 132px origin / 22px tile = exact 6 tiles (gap = 0). Must branch on n >= 2 (NOT gap > 0!)
        // and ignore 50% (center) position per CSS Backgrounds 3 3.4 / CSS Masking 1 7.6.
        let ax = compute_tile_axis(
            132.0,
            22.0,
            AxisRepeat::Space,
            &ResolvedLength::Percent(50.0),
        );
        assert!(ax.repeats, "exact multiple n=6 must still repeat");
        assert!((ax.tile_size - 22.0).abs() < 1e-4);
        assert!((ax.stride - 22.0).abs() < 1e-4);
        assert!(ax.pos_offset.abs() < 1e-4, "position must be ignored when n >= 2");
        for i in 0..6 {
            let x = i as f32 * 22.0 + 11.0;
            let s = sample_tile_axis(x - ax.pos_offset, ax.tile_size, ax.stride, ax.repeats);
            assert!(
                s.is_some_and(|v| (v - 11.0).abs() < 1e-3),
                "tile {i} center must sample inside tile"
            );
        }
    }

    #[test]
    fn space_single_tile_honors_position_and_does_not_repeat() {
        // 30px origin / 22px tile -> n = 1 -> honors center position (offset = (30 - 22) * 0.5 = 4px).
        let ax = compute_tile_axis(
            30.0,
            22.0,
            AxisRepeat::Space,
            &ResolvedLength::Percent(50.0),
        );
        assert!(!ax.repeats);
        assert!((ax.pos_offset - 4.0).abs() < 1e-4);
        assert!(sample_tile_axis(1.0 - ax.pos_offset, ax.tile_size, ax.stride, ax.repeats).is_none());
        assert!(sample_tile_axis(15.0 - ax.pos_offset, ax.tile_size, ax.stride, ax.repeats).is_some());
    }

    #[test]
    fn space_with_gap_anchors_flush_at_edges() {
        // 120px origin / 34px tile -> n = 3, gap = (120 - 102) / 2 = 9px, stride = 43px, offset = 0.
        let ax = compute_tile_axis(
            120.0,
            34.0,
            AxisRepeat::Space,
            &ResolvedLength::Percent(50.0),
        );
        assert!(ax.repeats);
        assert!((ax.pos_offset).abs() < 1e-4);
        assert!((ax.stride - 43.0).abs() < 1e-4);
        assert!(sample_tile_axis(10.0, ax.tile_size, ax.stride, ax.repeats).is_some());
        assert!(sample_tile_axis(38.0, ax.tile_size, ax.stride, ax.repeats).is_none());
        assert!(sample_tile_axis(44.0, ax.tile_size, ax.stride, ax.repeats).is_some());
    }
}
