//! Lightweight native-only microsecond telemetry for profiling ISS rendering hot paths.
//!
//! Completely compiled out on `wasm32` and gated behind a single relaxed atomic flag on native
//! so normal execution incurs zero timer overhead.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

#[cfg(not(target_arch = "wasm32"))]
static ENABLED: AtomicBool = AtomicBool::new(false);

#[cfg(not(target_arch = "wasm32"))]
static FLUSH_CALLS: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static FLUSH_HITS: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static FLUSH_MISSES: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static FLUSH_US: AtomicU64 = AtomicU64::new(0);

#[cfg(not(target_arch = "wasm32"))]
static BD_FILTER_CALLS: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static BD_FILTER_HITS: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static BD_FILTER_MISSES: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static BD_FILTER_US: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static BD_BLUR_US: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static BD_COLOR_US: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static BD_SDF_OUT_US: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static BD_CLEAR_US: AtomicU64 = AtomicU64::new(0);

#[cfg(not(target_arch = "wasm32"))]
static WARP_CALLS: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static WARP_T1_HITS: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static WARP_T2_HITS: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static WARP_MISSES: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static WARP_RASTER_US: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static WARP_PIX_US: AtomicU64 = AtomicU64::new(0);

#[cfg(not(target_arch = "wasm32"))]
static SHADOW_CALLS: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static SHADOW_HITS: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static SHADOW_US: AtomicU64 = AtomicU64::new(0);

#[cfg(not(target_arch = "wasm32"))]
static OPACITY_CALLS: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static OPACITY_US: AtomicU64 = AtomicU64::new(0);

#[cfg(not(target_arch = "wasm32"))]
static BD_EXIT_CALLS: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static BD_EXIT_CACHE_HITS: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static BD_EXIT_US: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, Default)]
pub struct SkiaPerfStats {
    pub flush_calls: u64,
    pub flush_hits: u64,
    pub flush_misses: u64,
    pub flush_us: u64,
    pub bd_filter_calls: u64,
    pub bd_filter_hits: u64,
    pub bd_filter_misses: u64,
    pub bd_filter_us: u64,
    pub bd_blur_us: u64,
    pub bd_color_us: u64,
    pub bd_sdf_out_us: u64,
    pub bd_clear_us: u64,
    pub warp_calls: u64,
    pub warp_t1_hits: u64,
    pub warp_t2_hits: u64,
    pub warp_misses: u64,
    pub warp_raster_us: u64,
    pub warp_pix_us: u64,
    pub shadow_calls: u64,
    pub shadow_hits: u64,
    pub shadow_us: u64,
    pub opacity_calls: u64,
    pub opacity_us: u64,
    pub bd_exit_calls: u64,
    pub bd_exit_cache_hits: u64,
    pub bd_exit_us: u64,
}

#[cfg(not(target_arch = "wasm32"))]
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

#[cfg(target_arch = "wasm32")]
pub fn set_enabled(_on: bool) {}

#[cfg(not(target_arch = "wasm32"))]
pub fn reset() {
    FLUSH_CALLS.store(0, Ordering::Relaxed);
    FLUSH_HITS.store(0, Ordering::Relaxed);
    FLUSH_MISSES.store(0, Ordering::Relaxed);
    FLUSH_US.store(0, Ordering::Relaxed);
    BD_FILTER_CALLS.store(0, Ordering::Relaxed);
    BD_FILTER_HITS.store(0, Ordering::Relaxed);
    BD_FILTER_MISSES.store(0, Ordering::Relaxed);
    BD_FILTER_US.store(0, Ordering::Relaxed);
    BD_BLUR_US.store(0, Ordering::Relaxed);
    BD_COLOR_US.store(0, Ordering::Relaxed);
    BD_SDF_OUT_US.store(0, Ordering::Relaxed);
    BD_CLEAR_US.store(0, Ordering::Relaxed);
    WARP_CALLS.store(0, Ordering::Relaxed);
    WARP_T1_HITS.store(0, Ordering::Relaxed);
    WARP_T2_HITS.store(0, Ordering::Relaxed);
    WARP_MISSES.store(0, Ordering::Relaxed);
    WARP_RASTER_US.store(0, Ordering::Relaxed);
    WARP_PIX_US.store(0, Ordering::Relaxed);
    SHADOW_CALLS.store(0, Ordering::Relaxed);
    SHADOW_HITS.store(0, Ordering::Relaxed);
    SHADOW_US.store(0, Ordering::Relaxed);
    OPACITY_CALLS.store(0, Ordering::Relaxed);
    OPACITY_US.store(0, Ordering::Relaxed);
    BD_EXIT_CALLS.store(0, Ordering::Relaxed);
    BD_EXIT_CACHE_HITS.store(0, Ordering::Relaxed);
    BD_EXIT_US.store(0, Ordering::Relaxed);
}

#[cfg(target_arch = "wasm32")]
pub fn reset() {}

#[cfg(not(target_arch = "wasm32"))]
pub fn snapshot() -> SkiaPerfStats {
    SkiaPerfStats {
        flush_calls: FLUSH_CALLS.load(Ordering::Relaxed),
        flush_hits: FLUSH_HITS.load(Ordering::Relaxed),
        flush_misses: FLUSH_MISSES.load(Ordering::Relaxed),
        flush_us: FLUSH_US.load(Ordering::Relaxed),
        bd_filter_calls: BD_FILTER_CALLS.load(Ordering::Relaxed),
        bd_filter_hits: BD_FILTER_HITS.load(Ordering::Relaxed),
        bd_filter_misses: BD_FILTER_MISSES.load(Ordering::Relaxed),
        bd_filter_us: BD_FILTER_US.load(Ordering::Relaxed),
        bd_blur_us: BD_BLUR_US.load(Ordering::Relaxed),
        bd_color_us: BD_COLOR_US.load(Ordering::Relaxed),
        bd_sdf_out_us: BD_SDF_OUT_US.load(Ordering::Relaxed),
        bd_clear_us: BD_CLEAR_US.load(Ordering::Relaxed),
        warp_calls: WARP_CALLS.load(Ordering::Relaxed),
        warp_t1_hits: WARP_T1_HITS.load(Ordering::Relaxed),
        warp_t2_hits: WARP_T2_HITS.load(Ordering::Relaxed),
        warp_misses: WARP_MISSES.load(Ordering::Relaxed),
        warp_raster_us: WARP_RASTER_US.load(Ordering::Relaxed),
        warp_pix_us: WARP_PIX_US.load(Ordering::Relaxed),
        shadow_calls: SHADOW_CALLS.load(Ordering::Relaxed),
        shadow_hits: SHADOW_HITS.load(Ordering::Relaxed),
        shadow_us: SHADOW_US.load(Ordering::Relaxed),
        opacity_calls: OPACITY_CALLS.load(Ordering::Relaxed),
        opacity_us: OPACITY_US.load(Ordering::Relaxed),
        bd_exit_calls: BD_EXIT_CALLS.load(Ordering::Relaxed),
        bd_exit_cache_hits: BD_EXIT_CACHE_HITS.load(Ordering::Relaxed),
        bd_exit_us: BD_EXIT_US.load(Ordering::Relaxed),
    }
}

#[cfg(target_arch = "wasm32")]
pub fn snapshot() -> SkiaPerfStats {
    SkiaPerfStats::default()
}

#[cfg(not(target_arch = "wasm32"))]
#[inline]
pub(crate) fn start() -> Option<Instant> {
    if ENABLED.load(Ordering::Relaxed) {
        Some(Instant::now())
    } else {
        None
    }
}

#[cfg(target_arch = "wasm32")]
#[inline]
pub(crate) fn start() -> Option<()> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
#[inline]
fn elapsed_us(t0: Option<Instant>) -> u64 {
    t0.map_or(0, |t| t.elapsed().as_micros() as u64)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) type Timer = Option<Instant>;
#[cfg(target_arch = "wasm32")]
pub(crate) type Timer = Option<()>;

#[inline]
pub(crate) fn rec_flush(t0: Timer, hit: bool) {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(t) = t0 {
        FLUSH_CALLS.fetch_add(1, Ordering::Relaxed);
        if hit {
            FLUSH_HITS.fetch_add(1, Ordering::Relaxed);
        } else {
            FLUSH_MISSES.fetch_add(1, Ordering::Relaxed);
        }
        FLUSH_US.fetch_add(t.elapsed().as_micros() as u64, Ordering::Relaxed);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (t0, hit);
}

#[inline]
pub(crate) fn rec_bd_filter(t0: Timer, hit: bool) {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(t) = t0 {
        BD_FILTER_CALLS.fetch_add(1, Ordering::Relaxed);
        if hit {
            BD_FILTER_HITS.fetch_add(1, Ordering::Relaxed);
        } else {
            BD_FILTER_MISSES.fetch_add(1, Ordering::Relaxed);
        }
        BD_FILTER_US.fetch_add(t.elapsed().as_micros() as u64, Ordering::Relaxed);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (t0, hit);
}

#[inline]
pub(crate) fn rec_bd_blur(t0: Timer) {
    #[cfg(not(target_arch = "wasm32"))]
    if t0.is_some() {
        BD_BLUR_US.fetch_add(elapsed_us(t0), Ordering::Relaxed);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = t0;
}

#[inline]
pub(crate) fn rec_bd_color(t0: Timer) {
    #[cfg(not(target_arch = "wasm32"))]
    if t0.is_some() {
        BD_COLOR_US.fetch_add(elapsed_us(t0), Ordering::Relaxed);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = t0;
}

#[inline]
pub(crate) fn rec_bd_sdf_out(t0: Timer) {
    #[cfg(not(target_arch = "wasm32"))]
    if t0.is_some() {
        BD_SDF_OUT_US.fetch_add(elapsed_us(t0), Ordering::Relaxed);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = t0;
}

#[inline]
pub(crate) fn rec_bd_clear(t0: Timer) {
    #[cfg(not(target_arch = "wasm32"))]
    if t0.is_some() {
        BD_CLEAR_US.fetch_add(elapsed_us(t0), Ordering::Relaxed);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = t0;
}

#[inline]
pub(crate) fn rec_warp_hit(t1: bool) {
    #[cfg(not(target_arch = "wasm32"))]
    if ENABLED.load(Ordering::Relaxed) {
        WARP_CALLS.fetch_add(1, Ordering::Relaxed);
        if t1 {
            WARP_T1_HITS.fetch_add(1, Ordering::Relaxed);
        } else {
            WARP_T2_HITS.fetch_add(1, Ordering::Relaxed);
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = t1;
}

#[inline]
pub(crate) fn rec_warp_miss(raster_us: u64, pix_us: u64) {
    #[cfg(not(target_arch = "wasm32"))]
    if ENABLED.load(Ordering::Relaxed) {
        WARP_CALLS.fetch_add(1, Ordering::Relaxed);
        WARP_MISSES.fetch_add(1, Ordering::Relaxed);
        WARP_RASTER_US.fetch_add(raster_us, Ordering::Relaxed);
        WARP_PIX_US.fetch_add(pix_us, Ordering::Relaxed);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (raster_us, pix_us);
}

#[inline]
pub(crate) fn rec_shadow(t0: Timer, hit: bool) {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(t) = t0 {
        SHADOW_CALLS.fetch_add(1, Ordering::Relaxed);
        if hit {
            SHADOW_HITS.fetch_add(1, Ordering::Relaxed);
        }
        SHADOW_US.fetch_add(t.elapsed().as_micros() as u64, Ordering::Relaxed);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (t0, hit);
}

#[inline]
pub(crate) fn rec_opacity(t0: Timer) {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(t) = t0 {
        OPACITY_CALLS.fetch_add(1, Ordering::Relaxed);
        OPACITY_US.fetch_add(t.elapsed().as_micros() as u64, Ordering::Relaxed);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = t0;
}

#[inline]
pub(crate) fn rec_bd_exit(t0: Timer, cache_hit: bool) {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(t) = t0 {
        BD_EXIT_CALLS.fetch_add(1, Ordering::Relaxed);
        if cache_hit {
            BD_EXIT_CACHE_HITS.fetch_add(1, Ordering::Relaxed);
        }
        BD_EXIT_US.fetch_add(t.elapsed().as_micros() as u64, Ordering::Relaxed);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (t0, cache_hit);
}
