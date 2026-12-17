//! Unified `cosmic-text 0.15` + `harfrust` text shaper, `TextEnv::TAILWIND_PREFLIGHT`
//! inheritance stack, and L1 `Weak<ct::Buffer>` frame-lifetime pinning.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use iced::advanced::text as adv_text;
use iced::alignment;
use iced::font::Font;
use iced::Pixels;
use iced::{Color, Point, Rectangle, Size};

use iss_core::values::FontFeatureTag;
use iss_core::values::{ResolvedLineHeight, TextEnv};
use iss_core::FontSmoothing;
use iss_core::LineHeight;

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
        crate::frame_context::FrameContext::with(|ctx| {
            ctx.text_env_lh_stack.borrow_mut().push(resolved);
        });
        Self { pushed: true }
    }
}

impl Drop for TextEnvLineHeightGuard {
    fn drop(&mut self) {
        if self.pushed {
            let _ = crate::frame_context::FrameContext::try_with(|ctx| {
                ctx.text_env_lh_stack.borrow_mut().pop();
            });
        }
    }
}

/// Returns the active inherited `line-height`, defaulting to `TextEnv::TAILWIND_PREFLIGHT` (`1.5`).
#[inline]
pub(crate) fn current_inherited_line_height() -> ResolvedLineHeight {
    crate::frame_context::FrameContext::with(|ctx| {
        ctx.text_env_lh_stack
            .borrow()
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

/// Computes Blink/FreeType-parity rounded ascent / ceiled descent half-leading baseline Y relative
/// to the line-box top (`SimpleFontData::PlatformInit` + `FontHeight::AddLeading` floor).
#[inline]
pub(crate) fn blink_baseline_y(line_height_px: f32, ascent_px: f32, descent_px: f32) -> f32 {
    let b_asc = ascent_px.round();
    let b_desc = descent_px.ceil();
    let leading = line_height_px - (b_asc + b_desc);
    let half_leading = (leading * 0.5).floor();
    b_asc + half_leading
}

/// Inter / standard sans-serif `hhea` ascent ratio (`2728 / 2816`).
pub(crate) const SANS_ASCENT_RATIO: f32 = 2728.0 / 2816.0;
/// Inter / standard sans-serif `hhea` descent ratio (`680 / 2816`).
pub(crate) const SANS_DESCENT_RATIO: f32 = 680.0 / 2816.0;

/// Estimates Blink-parity baseline Y inside a single line box when only `(font_size_px, line_height_px)`
/// are known (e.g. `FlexGridItemMeta::baseline_hint` before font shaping), using Inter / standard
/// sans-serif ascent/descent ratios (`2728/2816` and `680/2816`) through [`blink_baseline_y`].
#[inline]
pub(crate) fn blink_estimated_baseline_y(font_size_px: f32, line_height_px: f32) -> f32 {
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

#[derive(Clone)]
pub(crate) struct RawTextBuffer {
    pub(super) buffer: Arc<iced_graphics::text::cosmic_text::Buffer>,
    pub(super) min_bounds: Size,
    pub(super) align_x: adv_text::Alignment,
    pub(super) align_y: alignment::Vertical,
    /// Delta (`blink_baseline_y - cosmic_text_line_y.round()`) aligning `cosmic-text 0.15`'s
    /// float half-leading baseline with Blink's integer ascent/descent + floor half-leading.
    pub(super) blink_y_offset: f32,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct RawTextCacheKey {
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

impl RawTextCacheKey {
    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn matches(
        &self,
        content: &str,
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
    ) -> bool {
        self.features_sig == features_sig
            && self.font_size_bits == font_size_bits
            && self.abs_lh_bits == abs_lh_bits
            && self.bounds_w_bits == bounds_w_bits
            && self.bounds_h_bits == bounds_h_bits
            && self.letter_spacing_bits == letter_spacing_bits
            && self.wrapping == wrapping
            && self.align_x == align_x
            && self.align_y == align_y
            && self.smoothing == smoothing
            && self.font == font
            && self.content == content
    }
}

const MAX_RAW_TEXT_CACHE: usize = 512;

#[allow(clippy::too_many_arguments)]
#[inline]
fn hash_raw_text_key(
    content: &str,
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
) -> u64 {
    struct FnvHasher(u64);
    impl Hasher for FnvHasher {
        #[inline]
        fn finish(&self) -> u64 {
            self.0
        }
        #[inline]
        fn write(&mut self, bytes: &[u8]) {
            for &b in bytes {
                self.0 ^= u64::from(b);
                self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
    }
    let mut h = FnvHasher(0xcbf2_9ce4_8422_2325);
    features_sig.hash(&mut h);
    font_size_bits.hash(&mut h);
    abs_lh_bits.hash(&mut h);
    letter_spacing_bits.hash(&mut h);
    bounds_w_bits.hash(&mut h);
    bounds_h_bits.hash(&mut h);
    wrapping.hash(&mut h);
    align_x.hash(&mut h);
    align_y.hash(&mut h);
    smoothing.hash(&mut h);
    font.hash(&mut h);
    content.hash(&mut h);
    h.finish()
}

struct RawTextLruNode {
    hash: u64,
    key: RawTextCacheKey,
    val: RawTextBuffer,
    prev: Option<usize>,
    next: Option<usize>,
}

/// Bounded O(1) hash-indexed LRU cache for shaped `cosmic-text` [`RawTextBuffer`]s.
/// Zero `String` allocation on hit and zero `Vec::remove` element shifting.
pub(crate) struct RawTextLruCache {
    nodes: Vec<RawTextLruNode>,
    index: HashMap<u64, usize>,
    head: Option<usize>,
    tail: Option<usize>,
}

impl RawTextLruCache {
    pub(crate) fn new() -> Self {
        Self {
            nodes: Vec::new(),
            index: HashMap::new(),
            head: None,
            tail: None,
        }
    }

    #[inline]
    fn unlink(&mut self, idx: usize) {
        let prev = self.nodes[idx].prev;
        let next = self.nodes[idx].next;
        match prev {
            Some(p) => self.nodes[p].next = next,
            None => self.head = next,
        }
        match next {
            Some(n) => self.nodes[n].prev = prev,
            None => self.tail = prev,
        }
        self.nodes[idx].prev = None;
        self.nodes[idx].next = None;
    }

    #[inline]
    fn push_front(&mut self, idx: usize) {
        self.nodes[idx].prev = None;
        self.nodes[idx].next = self.head;
        if let Some(old_head) = self.head {
            self.nodes[old_head].prev = Some(idx);
        } else {
            self.tail = Some(idx);
        }
        self.head = Some(idx);
    }

    #[inline]
    fn move_to_front(&mut self, idx: usize) {
        if self.head == Some(idx) {
            return;
        }
        self.unlink(idx);
        self.push_front(idx);
    }

    #[allow(clippy::too_many_arguments)]
    fn get(
        &mut self,
        hash: u64,
        content: &str,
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
    ) -> Option<RawTextBuffer> {
        let &slot = self.index.get(&hash)?;
        if !self.nodes[slot].key.matches(
            content,
            font,
            font_size_bits,
            abs_lh_bits,
            letter_spacing_bits,
            bounds_w_bits,
            bounds_h_bits,
            wrapping,
            align_x,
            align_y,
            smoothing,
            features_sig,
        ) {
            return None;
        }
        self.move_to_front(slot);
        Some(self.nodes[slot].val.clone())
    }

    fn insert(&mut self, hash: u64, key: RawTextCacheKey, val: RawTextBuffer) {
        if let Some(&slot) = self.index.get(&hash) {
            self.nodes[slot].key = key;
            self.nodes[slot].val = val;
            self.move_to_front(slot);
            return;
        }
        if self.nodes.len() < MAX_RAW_TEXT_CACHE {
            let slot = self.nodes.len();
            self.nodes.push(RawTextLruNode {
                hash,
                key,
                val,
                prev: None,
                next: None,
            });
            self.push_front(slot);
            self.index.insert(hash, slot);
        } else if let Some(evict_slot) = self.tail {
            let old_hash = self.nodes[evict_slot].hash;
            self.index.remove(&old_hash);
            self.unlink(evict_slot);
            self.nodes[evict_slot].hash = hash;
            self.nodes[evict_slot].key = key;
            self.nodes[evict_slot].val = val;
            self.push_front(evict_slot);
            self.index.insert(hash, evict_slot);
        }
    }
}

/// Eagerly pre-warms `cosmic-text` + `harfrust` font face parsing and `ShaperData` for the given
/// [`Font`] descriptors before animated frames begin, eliminating cold first-use shaping hitches.
pub fn warm_text_faces(fonts: &[Font]) {
    use iced_graphics::text as gtext;
    use iced_graphics::text::cosmic_text as ct;

    if fonts.is_empty() {
        return;
    }
    let mut font_system = gtext::font_system().write().expect("Write font system");
    let mut buffer = ct::Buffer::new(font_system.raw(), ct::Metrics::new(16.0, 24.0));
    buffer.set_wrap(font_system.raw(), ct::Wrap::None);
    for &font in fonts {
        let attrs = gtext::to_attributes(font);
        buffer.set_text(
            font_system.raw(),
            "Hg0123456789\u{00B7}",
            &attrs,
            ct::Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(font_system.raw(), false);
    }
}

static RAW_TEXT_SHAPE_CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static RAW_TEXT_SHAPE_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn _raw_text_shape_stats() -> (u64, u64) {
    (
        RAW_TEXT_SHAPE_CALLS.load(std::sync::atomic::Ordering::Relaxed),
        RAW_TEXT_SHAPE_US.load(std::sync::atomic::Ordering::Relaxed),
    )
}

pub fn _reset_raw_text_shape_stats() {
    RAW_TEXT_SHAPE_CALLS.store(0, std::sync::atomic::Ordering::Relaxed);
    RAW_TEXT_SHAPE_US.store(0, std::sync::atomic::Ordering::Relaxed);
}

/// Pins an `Arc<ct::Buffer>` for the lifetime of the current and next frame (L1 safety).
#[cfg(test)]
#[inline]
pub(crate) fn pin_text_buffer(buf: &Arc<iced_graphics::text::cosmic_text::Buffer>) {
    crate::frame_context::FrameContext::with(|ctx| ctx.pin_text_buffer(buf));
}

/// Rotates L1 text buffer pin pools at frame end (`frame_pinned -> prev_frame_pinned`).
pub fn end_text_frame() {
    crate::frame_context::FrameContext::with(crate::frame_context::FrameContext::end_frame);
}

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
    let font_size_bits = f32_norm_bits(font_size);
    let abs_lh_bits = f32_norm_bits(abs_lh);
    let letter_spacing_bits = f32_norm_bits(eff_tracking);
    // Canonicalize `bounds` for `Wrapping::None` so flex measurement probes (`INF`) and varying
    // or animating container widths hit the same cached shaped buffer instead of re-shaping.
    let canonical_w = if wrapping == adv_text::Wrapping::None
        && matches!(
            align_x,
            adv_text::Alignment::Default | adv_text::Alignment::Left
        )
    {
        f32::INFINITY
    } else {
        bounds.width
    };
    let canonical_h = if wrapping == adv_text::Wrapping::None
        && !content.contains('\n')
        && (!bounds.height.is_finite() || bounds.height >= abs_lh * 1.01)
    {
        f32::INFINITY
    } else {
        bounds.height
    };
    let bounds_w_bits = f32_norm_bits(canonical_w);
    let bounds_h_bits = f32_norm_bits(canonical_h);
    let key_hash = hash_raw_text_key(
        content,
        font,
        font_size_bits,
        abs_lh_bits,
        letter_spacing_bits,
        bounds_w_bits,
        bounds_h_bits,
        wrap_tag,
        ax_tag,
        ay_tag,
        sm_tag,
        features_sig,
    );
    if let Some(hit) = crate::frame_context::FrameContext::with(|ctx| {
        ctx.raw_text_cache.borrow_mut().get(
            key_hash,
            content,
            font,
            font_size_bits,
            abs_lh_bits,
            letter_spacing_bits,
            bounds_w_bits,
            bounds_h_bits,
            wrap_tag,
            ax_tag,
            ay_tag,
            sm_tag,
            features_sig,
        )
    }) {
        return hit;
    }

    #[cfg(not(target_arch = "wasm32"))]
    let t0 = iced::time::Instant::now();
    let mut font_system = gtext::font_system().write().expect("Write font system");
    let mut buffer = ct::Buffer::new(font_system.raw(), ct::Metrics::new(font_size, abs_lh));
    // Pass `None` for non-finite axes rather than `Some(f32::INFINITY)`: `iced_tiny_skia`
    // computes `Rectangle::new(pos, buffer.size()) * transformation`, and multiplying a 4x4
    // matrix by `INFINITY` yields `0.0 * INF = NaN`, silently culling the text draw call.
    let buf_w = canonical_w.is_finite().then_some(canonical_w);
    let buf_h = canonical_h.is_finite().then_some(canonical_h);
    buffer.set_size(font_system.raw(), buf_w, buf_h);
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
    let mut min_bounds = gtext::align(&mut buffer, font_system.raw(), align_x);
    if min_bounds.width.is_finite() && min_bounds.width > 0.0 {
        // Include a small float-rounding safety margin (larger when positive tracking is active)
        // without inflating widths past available bounds, so subsequent flex layout passes
        // constrained to `min_bounds.width` never wrap the last word due to 1e-5 f32 drift.
        let pad = if eff_tracking > 0.0 {
            eff_tracking.min(0.35)
        } else {
            0.02
        };
        if !bounds.width.is_finite() || min_bounds.width + pad <= bounds.width {
            min_bounds.width += pad;
        }
    }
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
    let key = RawTextCacheKey {
        content: content.to_owned(),
        font,
        font_size_bits,
        abs_lh_bits,
        letter_spacing_bits,
        bounds_w_bits,
        bounds_h_bits,
        wrapping: wrap_tag,
        align_x: ax_tag,
        align_y: ay_tag,
        smoothing: sm_tag,
        features_sig,
    };
    crate::frame_context::FrameContext::with(|ctx| {
        ctx.raw_text_cache
            .borrow_mut()
            .insert(key_hash, key, out.clone());
    });
    out
}

/// Computes the exact Blink/FreeType vertical baseline delta (`blink_baseline_y - ct_line_y`)
/// for a single-line control label (native `Checkbox` / `Radio`), cached via `raw_text_cache`.
pub(crate) fn blink_label_y_offset(
    font: Font,
    font_size: f32,
    line_height: adv_text::LineHeight,
) -> f32 {
    let raw = shape_raw_text_buffer(
        "Hg",
        font,
        font_size,
        line_height,
        0.0,
        Size::new(f32::INFINITY, f32::INFINITY),
        adv_text::Wrapping::None,
        adv_text::Alignment::Left,
        alignment::Vertical::Top,
        None,
        &[],
    );
    raw.blink_y_offset
}

/// Zero-`unsafe` dispatch to `iced_graphics::text::Renderer::fill_raw` through the single
/// [`crate::backend::draw_raw_text`] adapter boundary (pinning `Arc<ct::Buffer>` first for L1).
pub(super) fn draw_raw_text<R: 'static>(
    renderer: &mut R,
    raw: &RawTextBuffer,
    position: Point,
    color: Color,
    clip_bounds: Rectangle,
) -> bool {
    crate::frame_context::FrameContext::with(|ctx| {
        crate::backend::draw_raw_text(renderer, &raw.buffer, position, color, clip_bounds, ctx)
    })
}

/// Rasterizes a shaped [`RawTextBuffer`] at physical render scale and performs an exact lossless
/// 90-degree integer pixel transpose (`clockwise == true` -> +90 deg CW for `vertical-rl` /
/// `vertical-lr` / `sideways-rl`; `clockwise == false` -> -90 deg CCW for `sideways-lr`).
///
/// Produces crisp, identical output on both `wgpu` and `tiny-skia` with zero interpolation blur.
pub(crate) fn rasterize_rotated_text_buffer(
    raw: &RawTextBuffer,
    color: Color,
    clockwise: bool,
    text_hash: u64,
) -> Option<(iced::widget::image::Handle, Size, f32)> {
    use iced_graphics::text::cosmic_text as ct;

    if !raw.min_bounds.width.is_finite()
        || !raw.min_bounds.height.is_finite()
        || raw.min_bounds.width <= 0.0
        || raw.min_bounds.height <= 0.0
    {
        return None;
    }

    let s = crate::effects::current_render_scale().clamp(1.0, 3.0);
    let pad_px = 2.0_f32;
    let log_w = raw.min_bounds.width.ceil().max(1.0) + 2.0 * pad_px;
    let log_h = raw.min_bounds.height.ceil().max(1.0) + 2.0 * pad_px;
    let phys_w = (log_w * s).round().clamp(1.0, 2048.0) as u32;
    let phys_h = (log_h * s).round().clamp(1.0, 2048.0) as u32;
    let rot_w = phys_h;
    let rot_h = phys_w;
    let total_bytes = (rot_w as usize).checked_mul(rot_h as usize)?.checked_mul(4)?;

    let r_u8 = (color.r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let g_u8 = (color.g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let b_u8 = (color.b.clamp(0.0, 1.0) * 255.0).round() as u8;
    let a_u8 = (color.a.clamp(0.0, 1.0) * 255.0).round() as u8;
    if a_u8 == 0 {
        return None;
    }

    let mut key: u64 = 0xcbf2_9ce4_8422_2325;
    let mix = |k: &mut u64, bytes: &[u8]| {
        for &b in bytes {
            *k ^= u64::from(b);
            *k = k.wrapping_mul(0x0100_0000_01b3);
        }
    };
    mix(&mut key, &text_hash.to_le_bytes());
    mix(&mut key, &[r_u8, g_u8, b_u8, a_u8, u8::from(clockwise)]);
    mix(&mut key, &((s * 64.0).round() as u32).to_le_bytes());
    mix(&mut key, &phys_w.to_le_bytes());
    mix(&mut key, &phys_h.to_le_bytes());

    let rot_logical_size = Size::new(log_h, log_w);
    if let Some(hit) = crate::frame_context::FrameContext::with(|ctx| {
        ctx.rotated_text_cache.borrow().get(&key).cloned()
    }) {
        return Some((hit, rot_logical_size, pad_px));
    }

    let mut alpha_mask = vec![0u8; (phys_w as usize) * (phys_h as usize)];
    let mut color_rgba: Option<Vec<u8>> = None;
    let ox_rel = pad_px;
    // Per CSS Writing Modes Level 3 §4.2.1:
    // - `vertical-rl` / `vertical-lr` (`clockwise == true`) aligns rotated Latin runs on the
    //   central baseline (cap-height centered in the line box).
    // - `sideways-lr` (`clockwise == false`) rotates -90deg CCW around the alphabetic (under)
    //   baseline, shifting glyph ink toward the left/over side of the line box.
    let line_box_h = raw.min_bounds.height.ceil().max(1.0);
    let central_baseline_shift = raw
        .buffer
        .lines
        .first()
        .and_then(|line| line.layout_opt())
        .and_then(|layouts| layouts.first())
        .filter(|ll| ll.max_ascent > 0.0)
        .map_or(raw.blink_y_offset, |ll| {
            let lh = ll.line_height_opt.unwrap_or(line_box_h);
            let ct_line_y = ((lh - (ll.max_ascent + ll.max_descent)) * 0.5 + ll.max_ascent).round();
            let cap_h = (ll.max_ascent * 0.75).max(1.0);
            let target_y = if clockwise {
                (line_box_h + cap_h) * 0.5
            } else {
                (line_box_h + cap_h) * 0.5 - 1.5
            };
            target_y - ct_line_y
        });
    let oy_rel = pad_px + central_baseline_shift;
    {
        let mut fs_guard = iced_graphics::text::font_system().write().ok()?;
        let fs = fs_guard.raw();
        let mut swash_cache = ct::SwashCache::new();
        for run in raw.buffer.layout_runs() {
            for glyph in run.glyphs {
                let phys_glyph = glyph.physical((ox_rel, oy_rel + run.line_y), s);
                let Some(image) = swash_cache.get_image(fs, phys_glyph.cache_key) else {
                    continue;
                };
                let gw = image.placement.width as i32;
                let gh = image.placement.height as i32;
                if gw <= 0 || gh <= 0 {
                    continue;
                }
                let gx0 = phys_glyph.x + image.placement.left;
                let gy0 = phys_glyph.y - image.placement.top;
                match image.content {
                    ct::SwashContent::Mask => {
                        for sy in 0..gh {
                            let dy = gy0 + sy;
                            if dy < 0 || dy >= phys_h as i32 {
                                continue;
                            }
                            let src_row = (sy * gw) as usize;
                            let dst_row = (dy as usize) * (phys_w as usize);
                            for sx in 0..gw {
                                let dx = gx0 + sx;
                                if dx < 0 || dx >= phys_w as i32 {
                                    continue;
                                }
                                let a = image.data[src_row + sx as usize];
                                if a > 0 {
                                    let slot = &mut alpha_mask[dst_row + dx as usize];
                                    let cur = u32::from(*slot);
                                    let add = u32::from(a);
                                    *slot = (cur + add - (cur * add + 127) / 255).min(255) as u8;
                                }
                            }
                        }
                    }
                    ct::SwashContent::SubpixelMask => {
                        for sy in 0..gh {
                            let dy = gy0 + sy;
                            if dy < 0 || dy >= phys_h as i32 {
                                continue;
                            }
                            let src_row = (sy * gw * 4) as usize;
                            let dst_row = (dy as usize) * (phys_w as usize);
                            for sx in 0..gw {
                                let dx = gx0 + sx;
                                if dx < 0 || dx >= phys_w as i32 {
                                    continue;
                                }
                                let base = src_row + (sx as usize) * 4;
                                let a = ((u32::from(image.data[base])
                                    + u32::from(image.data[base + 1])
                                    + u32::from(image.data[base + 2]))
                                    / 3) as u8;
                                if a > 0 {
                                    let slot = &mut alpha_mask[dst_row + dx as usize];
                                    let cur = u32::from(*slot);
                                    let add = u32::from(a);
                                    *slot = (cur + add - (cur * add + 127) / 255).min(255) as u8;
                                }
                            }
                        }
                    }
                    ct::SwashContent::Color => {
                        let buf = color_rgba
                            .get_or_insert_with(|| vec![0u8; (phys_w as usize) * (phys_h as usize) * 4]);
                        for sy in 0..gh {
                            let dy = gy0 + sy;
                            if dy < 0 || dy >= phys_h as i32 {
                                continue;
                            }
                            let src_row = (sy * gw * 4) as usize;
                            let dst_row = (dy as usize) * (phys_w as usize) * 4;
                            for sx in 0..gw {
                                let dx = gx0 + sx;
                                if dx < 0 || dx >= phys_w as i32 {
                                    continue;
                                }
                                let sb = src_row + (sx as usize) * 4;
                                let db = dst_row + (dx as usize) * 4;
                                let sa = image.data[sb + 3];
                                if sa > 0 {
                                    buf[db] = image.data[sb];
                                    buf[db + 1] = image.data[sb + 1];
                                    buf[db + 2] = image.data[sb + 2];
                                    buf[db + 3] = ((u32::from(sa) * u32::from(a_u8) + 127) / 255) as u8;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let mut rgba = vec![0u8; total_bytes];
    let pw = phys_w as usize;
    let ph = phys_h as usize;
    let rw = rot_w as usize;
    for sy in 0..ph {
        let row = sy * pw;
        for sx in 0..pw {
            let (rx, ry) = if clockwise {
                (ph - 1 - sy, sx)
            } else {
                (sy, pw - 1 - sx)
            };
            let dst = (ry * rw + rx) * 4;
            if let Some(ref cbuf) = color_rgba {
                let sb = (row + sx) * 4;
                if cbuf[sb + 3] > 0 {
                    rgba[dst] = cbuf[sb];
                    rgba[dst + 1] = cbuf[sb + 1];
                    rgba[dst + 2] = cbuf[sb + 2];
                    rgba[dst + 3] = cbuf[sb + 3];
                    continue;
                }
            }
            let cov = alpha_mask[row + sx];
            if cov > 0 {
                let eff_a = ((u32::from(cov) * u32::from(a_u8) + 127) / 255) as u8;
                rgba[dst] = r_u8;
                rgba[dst + 1] = g_u8;
                rgba[dst + 2] = b_u8;
                rgba[dst + 3] = eff_a;
            }
        }
    }

    let handle = iced::widget::image::Handle::from_rgba(rot_w, rot_h, rgba);
    crate::frame_context::FrameContext::with(|ctx| {
        let mut cache = ctx.rotated_text_cache.borrow_mut();
        if cache.len() >= 128 {
            cache.clear();
        }
        cache.insert(key, handle.clone());
    });
    Some((handle, rot_logical_size, pad_px))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weak_ct_buffer_l1_pin_survives_512_runs_eviction() {
        // Clear any prior frame pins cleanly.
        end_text_frame();
        end_text_frame();

        let total = MAX_RAW_TEXT_CACHE + 64;
        let mut weaks = Vec::with_capacity(total);
        for i in 0..(total as u32) {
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

        // All `total` Weak handles MUST still be alive even though LRU cache capacity is smaller!
        assert_eq!(
            weaks.iter().filter(|w| w.upgrade().is_some()).count(),
            total,
            "all {total} buffers must remain pinned during current frame despite LRU eviction"
        );

        // First end_text_frame rotates current -> prev_frame_pinned_buffers: all stay alive!
        end_text_frame();
        assert_eq!(
            weaks.iter().filter(|w| w.upgrade().is_some()).count(),
            total,
            "all {total} buffers must stay alive across 1 extra frame in prev_frame_pinned_buffers"
        );

        // Second end_text_frame drops prev_frame_pinned_buffers: only <= MAX_RAW_TEXT_CACHE remain.
        end_text_frame();
        let remaining = weaks.iter().filter(|w| w.upgrade().is_some()).count();
        assert!(
            remaining <= MAX_RAW_TEXT_CACHE,
            "evicted buffers should release after 2 frames (remaining={remaining})"
        );
    }

    #[test]
    fn nowrap_text_cache_canonicalizes_bounds_across_varying_widths() {
        _reset_raw_text_shape_stats();
        let lh = resolve_iced_line_height(None, 22.0);
        let b1 = shape_raw_text_buffer(
            "Hold to ship 0.3.0",
            Font::DEFAULT,
            22.0,
            lh,
            -0.44,
            Size::new(f32::INFINITY, f32::INFINITY),
            adv_text::Wrapping::None,
            adv_text::Alignment::Left,
            alignment::Vertical::Top,
            None,
            &[],
        );
        let b2 = shape_raw_text_buffer(
            "Hold to ship 0.3.0",
            Font::DEFAULT,
            22.0,
            lh,
            -0.44,
            Size::new(180.0, 48.0),
            adv_text::Wrapping::None,
            adv_text::Alignment::Left,
            alignment::Vertical::Top,
            None,
            &[],
        );
        let b3 = shape_raw_text_buffer(
            "Hold to ship 0.3.0",
            Font::DEFAULT,
            22.0,
            lh,
            -0.44,
            Size::new(340.0, 56.0),
            adv_text::Wrapping::None,
            adv_text::Alignment::Left,
            alignment::Vertical::Top,
            None,
            &[],
        );
        assert!(
            Arc::ptr_eq(&b1.buffer, &b2.buffer) && Arc::ptr_eq(&b2.buffer, &b3.buffer),
            "Wrapping::None left-aligned labels must reuse the exact same cached buffer across widths"
        );
        let (calls, _) = _raw_text_shape_stats();
        assert_eq!(calls, 1, "expected 1 shape call across 3 widths, got {calls}");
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
