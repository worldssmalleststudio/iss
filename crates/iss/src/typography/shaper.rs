//! Unified `cosmic-text 0.15` + `harfrust` text shaper, `TextEnv::TAILWIND_PREFLIGHT`
//! inheritance stack, and L1 `Weak<ct::Buffer>` frame-lifetime pinning.

use std::cell::RefCell;
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use std::any::Any;
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use std::sync::Arc;

use iced::advanced::text as adv_text;
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use iced::alignment;
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use iced::font::Font;
use iced::Pixels;
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use iced::{Color, Point, Rectangle, Size};

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use iss_core::values::FontFeatureTag;
use iss_core::values::{ResolvedLineHeight, TextEnv};
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
use iss_core::FontSmoothing;
use iss_core::LineHeight;

thread_local! {
    /// Inherited `TextEnv::line_height` stack rooted at `TextEnv::TAILWIND_PREFLIGHT` (`1.5`).
    static TEXT_ENV_LH_STACK: RefCell<Vec<ResolvedLineHeight>> =
        const { RefCell::new(Vec::new()) };
}

/// RAII scope guard for inherited `TextEnv` line-height propagation.
pub(crate) struct TextEnvLineHeightGuard {
    pushed: bool,
}

impl TextEnvLineHeightGuard {
    #[inline]
    pub(crate) fn push(lh: Option<LineHeight>) -> Self {
        let Some(lh) = lh else {
            return Self { pushed: false };
        };
        let resolved = match lh {
            LineHeight::Relative(r) => ResolvedLineHeight::Relative(r),
            LineHeight::Absolute(px) => ResolvedLineHeight::AbsolutePx(px),
        };
        TEXT_ENV_LH_STACK.with(|s| s.borrow_mut().push(resolved));
        Self { pushed: true }
    }
}

impl Drop for TextEnvLineHeightGuard {
    fn drop(&mut self) {
        if self.pushed {
            TEXT_ENV_LH_STACK.with(|s| {
                s.borrow_mut().pop();
            });
        }
    }
}

/// Returns the active inherited `line-height`, defaulting to `TextEnv::TAILWIND_PREFLIGHT` (`1.5`).
#[inline]
pub(crate) fn current_inherited_line_height() -> ResolvedLineHeight {
    TEXT_ENV_LH_STACK.with(|s| {
        s.borrow()
            .last()
            .copied()
            .unwrap_or(TextEnv::TAILWIND_PREFLIGHT.line_height)
    })
}

/// Resolves CSS `line-height` into concrete logical pixels using `TextEnv::TAILWIND_PREFLIGHT` (`1.5`)
/// when unspecified, snapped to Blink-parity integer CSS pixel line-box height (`text-[10px]` ->
/// `15.0px`, `text-[11px]` * `1.5` = `16.5px` -> `16.0px`).
#[inline]
pub(crate) fn resolve_line_height_px(lh: Option<LineHeight>, font_sz: f32) -> f32 {
    let raw = match lh {
        Some(LineHeight::Absolute(px)) => px,
        Some(LineHeight::Relative(r)) => font_sz * r,
        None => current_inherited_line_height().to_abs_px(font_sz),
    };
    if raw.is_finite() && raw > 0.0 {
        (raw - 1e-4).round().max(1.0)
    } else {
        raw
    }
}

/// Computes Blink-parity integer-rounded ascent/descent half-leading baseline Y relative to the
/// line-box top (`SimpleFontData` integer ascent/descent + `FontHeight::AddLeading` floor half-leading).
#[inline]
pub(crate) fn blink_baseline_y(line_height_px: f32, ascent_px: f32, descent_px: f32) -> f32 {
    let b_asc = ascent_px.round();
    let b_desc = descent_px.round();
    let leading = line_height_px - (b_asc + b_desc);
    let half_leading = (leading * 0.5).floor();
    b_asc + half_leading
}

/// Estimates Blink-parity baseline Y inside a single line box when only `(font_size_px, line_height_px)`
/// are known (e.g. `FlexGridItemMeta::baseline_hint` before font shaping), using Inter / standard
/// sans-serif ascent/descent ratios (`2728/2816` and `680/2816`) through [`blink_baseline_y`].
#[inline]
pub(crate) fn blink_estimated_baseline_y(font_size_px: f32, line_height_px: f32) -> f32 {
    const SANS_ASCENT_RATIO: f32 = 2728.0 / 2816.0;
    const SANS_DESCENT_RATIO: f32 = 680.0 / 2816.0;
    blink_baseline_y(
        line_height_px,
        font_size_px * SANS_ASCENT_RATIO,
        font_size_px * SANS_DESCENT_RATIO,
    )
}

/// Resolves CSS `line-height` into an Iced [`adv_text::LineHeight`], inheriting
/// `TextEnv::TAILWIND_PREFLIGHT` (`1.5`) instead of Iced's `1.3` default.
#[inline]
pub(crate) fn resolve_iced_line_height(lh: Option<LineHeight>, font_sz: f32) -> adv_text::LineHeight {
    adv_text::LineHeight::Absolute(Pixels(resolve_line_height_px(lh, font_sz)))
}

// ============================================================================
// Unified `cosmic-text 0.15` (`harfrust` + `swash`) Buffer Shaper & L1 Pinning
// ============================================================================

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
#[derive(Clone)]
pub(super) struct RawTextBuffer {
    pub(super) buffer: Arc<iced_graphics::text::cosmic_text::Buffer>,
    pub(super) min_bounds: Size,
    pub(super) align_x: adv_text::Alignment,
    pub(super) align_y: alignment::Vertical,
    /// Delta (`blink_baseline_y - cosmic_text_line_y.round()`) aligning `cosmic-text 0.15`'s
    /// float half-leading baseline with Blink's integer ascent/descent + floor half-leading.
    pub(super) blink_y_offset: f32,
}

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
#[derive(Clone, PartialEq, Eq)]
struct RawTextCacheKey {
    content: String,
    font: Font,
    font_size_bits: u32,
    abs_lh_bits: u32,
    letter_spacing_bits: u32,
    bounds_w_bits: u32,
    bounds_h_bits: u32,
    wrapping: u8,
    align_x: u8,
    align_y: u8,
    smoothing: u8,
    features_sig: u64,
}

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
const MAX_RAW_TEXT_CACHE: usize = 256;

/// Upper bound safety valve if an application never calls `end_text_frame()`.
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
const MAX_UNROTATED_PINS: usize = 16_384;

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
thread_local! {
    static RAW_TEXT_CACHE: RefCell<Vec<(RawTextCacheKey, RawTextBuffer)>> =
        const { RefCell::new(Vec::new()) };
    /// L1 safety: pins every `Arc<ct::Buffer>` submitted to `fill_raw` during the current frame
    /// so LRU eviction can never drop a live `Weak<ct::Buffer>`.
    static FRAME_PINNED_BUFFERS: RefCell<Vec<Arc<iced_graphics::text::cosmic_text::Buffer>>> =
        const { RefCell::new(Vec::new()) };
    /// L1 safety: retains previous frame's buffers across 1 extra frame (for damage diffing).
    static PREV_FRAME_PINNED_BUFFERS: RefCell<Vec<Arc<iced_graphics::text::cosmic_text::Buffer>>> =
        const { RefCell::new(Vec::new()) };
}

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
static RAW_TEXT_SHAPE_CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
static RAW_TEXT_SHAPE_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
pub fn _raw_text_shape_stats() -> (u64, u64) {
    (
        RAW_TEXT_SHAPE_CALLS.load(std::sync::atomic::Ordering::Relaxed),
        RAW_TEXT_SHAPE_US.load(std::sync::atomic::Ordering::Relaxed),
    )
}

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
pub fn _reset_raw_text_shape_stats() {
    RAW_TEXT_SHAPE_CALLS.store(0, std::sync::atomic::Ordering::Relaxed);
    RAW_TEXT_SHAPE_US.store(0, std::sync::atomic::Ordering::Relaxed);
}

/// Pins an `Arc<ct::Buffer>` for the lifetime of the current and next frame (L1 safety).
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
#[inline]
pub(crate) fn pin_text_buffer(buf: &Arc<iced_graphics::text::cosmic_text::Buffer>) {
    FRAME_PINNED_BUFFERS.with(|pins| {
        let mut guard = pins.borrow_mut();
        if guard.last().is_some_and(|prev| Arc::ptr_eq(prev, buf)) {
            return;
        }
        if guard.len() >= MAX_UNROTATED_PINS {
            let drain_n = guard.len() / 2;
            guard.drain(..drain_n);
        }
        guard.push(Arc::clone(buf));
    });
}

/// Rotates L1 text buffer pin pools at frame end (`frame_pinned -> prev_frame_pinned`).
pub fn end_text_frame() {
    #[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
    {
        FRAME_PINNED_BUFFERS.with(|cur| {
            PREV_FRAME_PINNED_BUFFERS.with(|prev| {
                let mut cur_g = cur.borrow_mut();
                let mut prev_g = prev.borrow_mut();
                std::mem::swap(&mut *prev_g, &mut *cur_g);
                cur_g.clear();
            });
        });
    }
}

#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
#[inline]
fn f32_norm_bits(v: f32) -> u32 {
    if v == 0.0 {
        0
    } else {
        v.to_bits()
    }
}

/// Shapes a text run via `cosmic-text 0.15` + `harfrust`, applying native `Attrs::letter_spacing`
/// (after HarfRust GPOS kerning) and typed OpenType [`FontFeatureTag`]s (including `tnum`).
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
#[allow(clippy::too_many_arguments)]
pub(super) fn shape_raw_text_buffer(
    content: &str,
    font: Font,
    font_size: f32,
    line_height: adv_text::LineHeight,
    letter_spacing_px: f32,
    bounds: Size,
    wrapping: adv_text::Wrapping,
    align_x: adv_text::Alignment,
    align_y: alignment::Vertical,
    smoothing: Option<FontSmoothing>,
    features: &[FontFeatureTag],
) -> RawTextBuffer {
    use iced_graphics::text as gtext;
    use iced_graphics::text::cosmic_text as ct;

    let abs_lh: f32 = line_height.to_absolute(Pixels(font_size)).into();
    let eff_tracking = if letter_spacing_px.abs() > 1e-4 {
        letter_spacing_px
    } else {
        0.0
    };
    let wrap_tag = match wrapping {
        adv_text::Wrapping::None => 0u8,
        adv_text::Wrapping::Word => 1,
        adv_text::Wrapping::Glyph => 2,
        adv_text::Wrapping::WordOrGlyph => 3,
    };
    let ax_tag = match align_x {
        adv_text::Alignment::Default => 0u8,
        adv_text::Alignment::Left => 1,
        adv_text::Alignment::Center => 2,
        adv_text::Alignment::Right => 3,
        adv_text::Alignment::Justified => 4,
    };
    let ay_tag = match align_y {
        alignment::Vertical::Top => 0u8,
        alignment::Vertical::Center => 1,
        alignment::Vertical::Bottom => 2,
    };
    let sm_tag = match smoothing {
        None => 0u8,
        Some(FontSmoothing::Antialiased) => 1,
        Some(FontSmoothing::Subpixel) => 2,
    };
    let mut features_sig: u64 = 0xcbf2_9ce4_8422_2325;
    for feat in features {
        features_sig ^= u64::from(u32::from_le_bytes(feat.tag));
        features_sig = features_sig.wrapping_mul(0x0100_0000_01b3);
        features_sig ^= u64::from(feat.value);
        features_sig = features_sig.wrapping_mul(0x0100_0000_01b3);
    }
    let key = RawTextCacheKey {
        content: content.to_owned(),
        font,
        font_size_bits: f32_norm_bits(font_size),
        abs_lh_bits: f32_norm_bits(abs_lh),
        letter_spacing_bits: f32_norm_bits(eff_tracking),
        bounds_w_bits: f32_norm_bits(bounds.width),
        bounds_h_bits: f32_norm_bits(bounds.height),
        wrapping: wrap_tag,
        align_x: ax_tag,
        align_y: ay_tag,
        smoothing: sm_tag,
        features_sig,
    };
    if let Some(hit) = RAW_TEXT_CACHE.with(|c| {
        let mut cache = c.borrow_mut();
        let pos = cache.iter().position(|(k, _)| *k == key)?;
        let entry = cache.remove(pos);
        let out = entry.1.clone();
        cache.push(entry);
        Some(out)
    }) {
        return hit;
    }

    #[cfg(not(target_arch = "wasm32"))]
    let t0 = iced::time::Instant::now();
    let mut font_system = gtext::font_system().write().expect("Write font system");
    let mut buffer = ct::Buffer::new(font_system.raw(), ct::Metrics::new(font_size, abs_lh));
    buffer.set_size(font_system.raw(), Some(bounds.width), Some(bounds.height));
    buffer.set_wrap(font_system.raw(), gtext::to_wrap(wrapping));

    let mut attrs = gtext::to_attributes(font);
    if smoothing == Some(FontSmoothing::Antialiased) {
        attrs = attrs.cache_key_flags(ct::CacheKeyFlags::DISABLE_HINTING);
    }
    if eff_tracking != 0.0 {
        // cosmic-text 0.15 adds letter_spacing in EM units AFTER HarfRust GPOS pair kerning.
        let tracking_em = eff_tracking / font_size.max(1.0);
        attrs = attrs.letter_spacing(tracking_em);
    }
    if !features.is_empty() {
        let mut ff = ct::FontFeatures::new();
        for feat in features {
            ff.set(ct::FeatureTag::new(&feat.tag), feat.value);
        }
        attrs = attrs.font_features(ff);
    }

    let shaping = ct::Shaping::Advanced;
    buffer.set_text(font_system.raw(), content, &attrs, shaping, None);
    let min_bounds = gtext::align(&mut buffer, font_system.raw(), align_x);
    RAW_TEXT_SHAPE_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    #[cfg(not(target_arch = "wasm32"))]
    RAW_TEXT_SHAPE_US.fetch_add(
        t0.elapsed().as_micros() as u64,
        std::sync::atomic::Ordering::Relaxed,
    );

    let blink_y_offset = buffer
        .lines
        .first()
        .and_then(|line| line.layout_opt())
        .and_then(|layouts| layouts.first())
        .filter(|ll| ll.max_ascent > 0.0)
        .map_or(0.0, |ll| {
            let lh = ll.line_height_opt.unwrap_or(abs_lh);
            let asc = ll.max_ascent;
            let desc = ll.max_descent;
            let ct_line_y = ((lh - (asc + desc)) * 0.5 + asc).round();
            let blink_y = blink_baseline_y(lh, asc, desc);
            blink_y - ct_line_y
        });

    let out = RawTextBuffer {
        buffer: Arc::new(buffer),
        min_bounds,
        align_x,
        align_y,
        blink_y_offset,
    };
    RAW_TEXT_CACHE.with(|c| {
        let mut cache = c.borrow_mut();
        if cache.len() >= MAX_RAW_TEXT_CACHE {
            cache.remove(0);
        }
        cache.push((key, out.clone()));
    });
    out
}

/// Zero-`unsafe` dispatch to `iced_graphics::text::Renderer::fill_raw` across `iced::Renderer`,
/// `iced_wgpu::Renderer`, and `iced_tiny_skia::Renderer`, pinning `Arc<ct::Buffer>` first (L1).
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
pub(super) fn draw_raw_text<R: 'static>(
    renderer: &mut R,
    raw: &RawTextBuffer,
    position: Point,
    color: Color,
    clip_bounds: Rectangle,
) -> bool {
    use iced_graphics::text::{Raw, Renderer as GTextRenderer};

    pin_text_buffer(&raw.buffer);

    let make_raw = || Raw {
        buffer: Arc::downgrade(&raw.buffer),
        position,
        color,
        clip_bounds,
    };

    let any = renderer as &mut dyn Any;
    #[cfg(all(feature = "wgpu", feature = "tiny-skia"))]
    if let Some(r) = any.downcast_mut::<iced::Renderer>() {
        GTextRenderer::fill_raw(r, make_raw());
        return true;
    }
    #[cfg(feature = "wgpu")]
    if let Some(r) = any.downcast_mut::<iced_wgpu::Renderer>() {
        GTextRenderer::fill_raw(r, make_raw());
        return true;
    }
    #[cfg(feature = "tiny-skia")]
    if let Some(r) = any.downcast_mut::<iced_tiny_skia::Renderer>() {
        GTextRenderer::fill_raw(r, make_raw());
        return true;
    }
    false
}

#[cfg(all(test, any(feature = "wgpu", feature = "tiny-skia")))]
mod tests {
    use super::*;

    #[test]
    fn weak_ct_buffer_l1_pin_survives_512_runs_eviction() {
        // Clear any prior frame pins cleanly.
        end_text_frame();
        end_text_frame();

        let mut weaks = Vec::with_capacity(512);
        for i in 0..512u32 {
            let text = format!("FIELD DISPATCH #{i:03}");
            let buf = shape_raw_text_buffer(
                &text,
                Font::DEFAULT,
                11.0,
                resolve_iced_line_height(None, 11.0),
                0.55,
                Size::new(400.0, 40.0),
                adv_text::Wrapping::None,
                adv_text::Alignment::Left,
                alignment::Vertical::Top,
                None,
                &[FontFeatureTag::new(*b"tnum", 1)],
            );
            pin_text_buffer(&buf.buffer);
            weaks.push(Arc::downgrade(&buf.buffer));
        }

        // All 512 Weak handles MUST still be alive even though LRU cache capacity is 256!
        assert_eq!(
            weaks.iter().filter(|w| w.upgrade().is_some()).count(),
            512,
            "all 512 buffers must remain pinned during current frame despite 256-entry LRU eviction"
        );

        // First end_text_frame rotates current -> prev_frame_pinned_buffers: all 512 stay alive!
        end_text_frame();
        assert_eq!(
            weaks.iter().filter(|w| w.upgrade().is_some()).count(),
            512,
            "all 512 buffers must stay alive across 1 extra frame in prev_frame_pinned_buffers"
        );

        // Second end_text_frame drops prev_frame_pinned_buffers: only the <= 256 LRU entries remain.
        end_text_frame();
        let remaining = weaks.iter().filter(|w| w.upgrade().is_some()).count();
        assert!(
            remaining <= MAX_RAW_TEXT_CACHE,
            "evicted buffers should release after 2 frames (remaining={remaining})"
        );
    }

    #[test]
    fn tailwind_preflight_line_height_matches_1_5() {
        assert!((resolve_line_height_px(None, 10.0) - 15.0).abs() < 1e-4);
        // 11px * 1.5 = 16.5px snaps to Blink-parity integer 16.0px line-box height.
        assert!((resolve_line_height_px(None, 11.0) - 16.0).abs() < 1e-4);
        assert!((resolve_line_height_px(None, 16.0) - 24.0).abs() < 1e-4);
        {
            let _g = TextEnvLineHeightGuard::push(Some(LineHeight::Relative(1.25)));
            assert!((resolve_line_height_px(None, 16.0) - 20.0).abs() < 1e-4);
        }
        assert!((resolve_line_height_px(None, 16.0) - 24.0).abs() < 1e-4);
        // Blink integer ascent/descent + floor half-leading calibration checks.
        assert!((blink_estimated_baseline_y(11.0, 16.0) - 12.0).abs() < 1e-4);
        assert!((blink_estimated_baseline_y(20.0, 28.0) - 21.0).abs() < 1e-4);
        assert!((blink_estimated_baseline_y(84.0, 84.0) - 72.0).abs() < 1e-4);
    }
}
