//! Shared offscreen GPU subtree capture helper ([`GpuSubtreeCapture`]) for Milestones G3-G5.
//!
//! Zero-readback GPU-to-GPU architecture (`#![forbid(unsafe_code)]`, zero `tiny-skia`):
//! - Once `IssGpuPipeline::new` registers the live window's `(wgpu::Device, wgpu::Queue, format,
//!   texture_layout)`, all offscreen subtree captures, backdrop groups, mix-blend stages, and
//!   cross-overlay frosted-glass snapshots render directly into 64px-bucketed pooled
//!   `wgpu::Texture`s on the SAME `wgpu::Device` via `iced_wgpu::Renderer::present(...)` (ZERO
//!   `screenshot()`, ZERO `device.poll(Wait)`, ZERO CPU pixel copies, ZERO `queue.write_texture`).
//! - Uses `Arc::strong_count == 1` slot recycling inside a 64 MiB VRAM-capped offscreen pool so
//!   cached textures and in-flight frame primitives can never alias.
//! - On Frame 0 before the live `wgpu::Device` has been observed (or if a test swaps to a fresh
//!   `wgpu::Device` mid-process), falls back transparently to `screenshot()` / one-shot readback
//!   without ever panicking.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::thread::ThreadId;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

use iced::advanced::renderer::Renderer as _;
use iced::advanced::text::Renderer as _;
use iced::{Color, Font, Pixels, Point, Rectangle, Size, Transformation, Vector};
use iced_graphics::{Shell, Viewport};
use iced_wgpu::wgpu;

use iss_core::{MixBlendMode, ResolvedCorners};

use super::pool::{bucket_dim, DEFAULT_MAX_IDLE_FRAMES, DEFAULT_MAX_VRAM_BYTES, MAX_TEXTURE_DIM};
use super::{downcast_wgpu_mut, draw_gpu_blit_captured, draw_gpu_mix_blend};

const MAX_POOLED_SUB_RENDERERS: usize = 4;
const MAX_CACHED_SUBTREES: usize = 96;
const MAX_CACHE_BYTES: usize = 64 * 1024 * 1024;
const MAX_SINGLE_CACHE_ENTRY_BYTES: usize = 48 * 1024 * 1024;
const MAX_OFFSCREEN_POOL_BYTES: usize = DEFAULT_MAX_VRAM_BYTES;
const MAX_GPU_SVG_CACHE_ENTRIES: usize = 256;
const MAX_GPU_SVG_CACHE_BYTES: usize = 64 * 1024 * 1024;

/// Live performance telemetry snapshot for GPU offscreen captures, readbacks, and uploads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GpuPerfStats {
    pub screenshot_calls: u64,
    pub screenshot_us: u64,
    pub screenshot_subtree_calls: u64,
    pub screenshot_backdrop_flush_calls: u64,
    pub screenshot_backdrop_final_calls: u64,
    pub screenshot_overlay_calls: u64,
    pub screenshot_mix_blend_calls: u64,
    pub gpu_present_calls: u64,
    pub gpu_present_us: u64,
    pub subtree_cache_hits: u64,
    pub subtree_cache_misses: u64,
    pub gpu_upload_calls: u64,
    pub gpu_upload_bytes: u64,
}

static PERF_SCREENSHOT_CALLS: AtomicU64 = AtomicU64::new(0);
static PERF_SCREENSHOT_US: AtomicU64 = AtomicU64::new(0);
static PERF_SCREENSHOT_SUBTREE: AtomicU64 = AtomicU64::new(0);
static PERF_SCREENSHOT_BACKDROP_FLUSH: AtomicU64 = AtomicU64::new(0);
static PERF_SCREENSHOT_BACKDROP_FINAL: AtomicU64 = AtomicU64::new(0);
static PERF_SCREENSHOT_OVERLAY: AtomicU64 = AtomicU64::new(0);
static PERF_SCREENSHOT_MIX_BLEND: AtomicU64 = AtomicU64::new(0);
static PERF_GPU_PRESENT_CALLS: AtomicU64 = AtomicU64::new(0);
static PERF_GPU_PRESENT_US: AtomicU64 = AtomicU64::new(0);
static PERF_CACHE_HITS: AtomicU64 = AtomicU64::new(0);
static PERF_CACHE_MISSES: AtomicU64 = AtomicU64::new(0);
static PERF_UPLOAD_CALLS: AtomicU64 = AtomicU64::new(0);
static PERF_UPLOAD_BYTES: AtomicU64 = AtomicU64::new(0);

static NEXT_DEVICE_EPOCH: AtomicU64 = AtomicU64::new(1);
#[cfg(not(target_arch = "wasm32"))]
static CACHED_ADAPTER: OnceLock<Option<wgpu::Adapter>> = OnceLock::new();

#[cfg(not(target_arch = "wasm32"))]
#[inline]
fn perf_timer_start() -> Instant {
    Instant::now()
}

#[cfg(not(target_arch = "wasm32"))]
#[inline]
fn perf_timer_elapsed_us(t0: Instant) -> u64 {
    t0.elapsed().as_micros() as u64
}

#[cfg(target_arch = "wasm32")]
#[inline]
fn perf_timer_start() {}

#[cfg(target_arch = "wasm32")]
#[inline]
fn perf_timer_elapsed_us(_t0: ()) -> u64 {
    0
}

#[inline]
pub(super) fn record_gpu_upload(bytes: usize) {
    PERF_UPLOAD_CALLS.fetch_add(1, Ordering::Relaxed);
    PERF_UPLOAD_BYTES.fetch_add(bytes as u64, Ordering::Relaxed);
}

#[inline]
pub(super) fn record_gpu_present(us: u64) {
    PERF_GPU_PRESENT_CALLS.fetch_add(1, Ordering::Relaxed);
    PERF_GPU_PRESENT_US.fetch_add(us, Ordering::Relaxed);
}

#[inline]
fn record_screenshot(kind: &AtomicU64, us: u64) {
    PERF_SCREENSHOT_CALLS.fetch_add(1, Ordering::Relaxed);
    PERF_SCREENSHOT_US.fetch_add(us, Ordering::Relaxed);
    kind.fetch_add(1, Ordering::Relaxed);
}

/// Returns a snapshot of GPU capture / readback / upload telemetry counters.
pub fn gpu_perf_stats() -> GpuPerfStats {
    GpuPerfStats {
        screenshot_calls: PERF_SCREENSHOT_CALLS.load(Ordering::Relaxed),
        screenshot_us: PERF_SCREENSHOT_US.load(Ordering::Relaxed),
        screenshot_subtree_calls: PERF_SCREENSHOT_SUBTREE.load(Ordering::Relaxed),
        screenshot_backdrop_flush_calls: PERF_SCREENSHOT_BACKDROP_FLUSH.load(Ordering::Relaxed),
        screenshot_backdrop_final_calls: PERF_SCREENSHOT_BACKDROP_FINAL.load(Ordering::Relaxed),
        screenshot_overlay_calls: PERF_SCREENSHOT_OVERLAY.load(Ordering::Relaxed),
        screenshot_mix_blend_calls: PERF_SCREENSHOT_MIX_BLEND.load(Ordering::Relaxed),
        gpu_present_calls: PERF_GPU_PRESENT_CALLS.load(Ordering::Relaxed),
        gpu_present_us: PERF_GPU_PRESENT_US.load(Ordering::Relaxed),
        subtree_cache_hits: PERF_CACHE_HITS.load(Ordering::Relaxed),
        subtree_cache_misses: PERF_CACHE_MISSES.load(Ordering::Relaxed),
        gpu_upload_calls: PERF_UPLOAD_CALLS.load(Ordering::Relaxed),
        gpu_upload_bytes: PERF_UPLOAD_BYTES.load(Ordering::Relaxed),
    }
}

/// Resets all GPU capture / readback / upload telemetry counters to zero.
pub fn reset_gpu_perf_stats() {
    PERF_SCREENSHOT_CALLS.store(0, Ordering::Relaxed);
    PERF_SCREENSHOT_US.store(0, Ordering::Relaxed);
    PERF_SCREENSHOT_SUBTREE.store(0, Ordering::Relaxed);
    PERF_SCREENSHOT_BACKDROP_FLUSH.store(0, Ordering::Relaxed);
    PERF_SCREENSHOT_BACKDROP_FINAL.store(0, Ordering::Relaxed);
    PERF_SCREENSHOT_OVERLAY.store(0, Ordering::Relaxed);
    PERF_SCREENSHOT_MIX_BLEND.store(0, Ordering::Relaxed);
    PERF_GPU_PRESENT_CALLS.store(0, Ordering::Relaxed);
    PERF_GPU_PRESENT_US.store(0, Ordering::Relaxed);
    PERF_CACHE_HITS.store(0, Ordering::Relaxed);
    PERF_CACHE_MISSES.store(0, Ordering::Relaxed);
    PERF_UPLOAD_CALLS.store(0, Ordering::Relaxed);
    PERF_UPLOAD_BYTES.store(0, Ordering::Relaxed);
}

#[cfg(not(target_arch = "wasm32"))]
fn cached_adapter() -> Option<&'static wgpu::Adapter> {
    CACHED_ADAPTER
        .get_or_init(|| {
            let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
                backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),
                flags: wgpu::InstanceFlags::empty(),
                ..Default::default()
            });
            iced::futures::executor::block_on(instance.request_adapter(
                &wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    compatible_surface: None,
                    force_fallback_adapter: false,
                },
            ))
            .ok()
            .or_else(|| {
                iced::futures::executor::block_on(instance.request_adapter(
                    &wgpu::RequestAdapterOptions {
                        power_preference: wgpu::PowerPreference::LowPower,
                        compatible_surface: None,
                        force_fallback_adapter: true,
                    },
                ))
                .ok()
            })
        })
        .as_ref()
}

#[cfg(target_arch = "wasm32")]
fn cached_adapter() -> Option<&'static wgpu::Adapter> {
    // Synchronous `block_on` is illegal on the wasm32 browser main thread; the live
    // WebGPU/WebGL adapter/device is registered asynchronously via `IssGpuPipeline::prepare`.
    None
}

/// Pooled offscreen GPU texture slot recycled safely whenever `Arc::strong_count == 1`.
#[derive(Debug)]
pub(crate) struct GpuTextureSlot {
    pub(crate) texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    pub(crate) view_id: u64,
    pub(crate) bind_group: wgpu::BindGroup,
    pub(crate) format: wgpu::TextureFormat,
    pub(crate) bucket_w: u32,
    pub(crate) bucket_h: u32,
    pub(crate) byte_size: usize,
}

static NEXT_TEX_GEN: AtomicU64 = AtomicU64::new(1);
static NEXT_CPU_RGBA_GEN: AtomicU64 = AtomicU64::new(1);

/// Reference-counted CPU RGBA8 pixel buffer paired with a monotonic ABA-free generation ID.
#[derive(Debug, Clone)]
pub struct GpuCpuRgba {
    id: u64,
    bytes: Arc<[u8]>,
}

impl GpuCpuRgba {
    #[inline]
    pub fn new(bytes: Arc<[u8]>) -> Self {
        Self {
            id: NEXT_CPU_RGBA_GEN.fetch_add(1, Ordering::Relaxed),
            bytes,
        }
    }

    #[inline]
    pub fn id(&self) -> u64 {
        self.id
    }

    #[inline]
    pub fn as_arc(&self) -> &Arc<[u8]> {
        &self.bytes
    }
}

impl std::ops::Deref for GpuCpuRgba {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &[u8] {
        &self.bytes
    }
}

impl AsRef<[u8]> for GpuCpuRgba {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        &self.bytes
    }
}

impl From<Arc<[u8]>> for GpuCpuRgba {
    #[inline]
    fn from(bytes: Arc<[u8]>) -> Self {
        Self::new(bytes)
    }
}

/// Zero-readback GPU-resident offscreen capture handle rendered directly via `Renderer::present`.
#[derive(Debug, Clone)]
pub struct GpuCapturedTexture {
    pub(crate) device_epoch: u64,
    pub(crate) tex_gen: u64,
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub(crate) slot: Arc<GpuTextureSlot>,
    pub(crate) phys_w: u32,
    pub(crate) phys_h: u32,
}

impl GpuCapturedTexture {
    #[inline]
    pub fn device_epoch(&self) -> u64 {
        self.device_epoch
    }

    #[inline]
    pub fn tex_gen(&self) -> u64 {
        self.tex_gen
    }

    #[inline]
    pub fn phys_w(&self) -> u32 {
        self.phys_w
    }

    #[inline]
    pub fn phys_h(&self) -> u32 {
        self.phys_h
    }

    #[inline]
    pub fn bucket_w(&self) -> u32 {
        self.slot.bucket_w
    }

    #[inline]
    pub fn bucket_h(&self) -> u32 {
        self.slot.bucket_h
    }

    #[inline]
    pub fn is_srgb(&self) -> bool {
        self.slot.format.is_srgb()
    }

    #[inline]
    pub fn byte_size(&self) -> usize {
        self.slot.byte_size
    }
}

/// Unified pixel input for [`super::GpuOp`] passes: zero-readback GPU texture or CPU RGBA8 slice.
#[derive(Debug, Clone)]
pub enum GpuPixelSource {
    GpuTexture(GpuCapturedTexture),
    CpuRgba(GpuCpuRgba),
}

impl GpuPixelSource {
    #[inline]
    pub fn cpu_rgba(bytes: Arc<[u8]>) -> Self {
        Self::CpuRgba(GpuCpuRgba::new(bytes))
    }

    #[inline]
    pub fn is_gpu(&self) -> bool {
        matches!(self, Self::GpuTexture(_))
    }

    #[inline]
    pub fn byte_size(&self) -> usize {
        match self {
            Self::GpuTexture(tex) => tex.byte_size(),
            Self::CpuRgba(bytes) => bytes.len(),
        }
    }

    #[inline]
    pub fn matches_device_epoch(&self, epoch: u64) -> bool {
        match self {
            Self::GpuTexture(tex) => epoch != 0 && tex.device_epoch == epoch,
            Self::CpuRgba(_) => true,
        }
    }

    /// Returns a unique ABA-safe cache identity for this pixel source (used to cache blurred
    /// `FilterChain` outputs across warm frames with zero `queue.submit()` calls).
    #[inline]
    pub fn cache_identity(&self) -> Option<u64> {
        match self {
            Self::GpuTexture(tex) if tex.tex_gen != 0 => Some(
                (tex.tex_gen ^ tex.device_epoch.wrapping_mul(0x9E37_79B9_7F4A_7C15))
                    & 0x7FFF_FFFF_FFFF_FFFF,
            ),
            Self::CpuRgba(buf) => Some(buf.id() | 0x8000_0000_0000_0000),
            _ => None,
        }
    }
}

impl From<Arc<[u8]>> for GpuPixelSource {
    #[inline]
    fn from(rgba: Arc<[u8]>) -> Self {
        Self::cpu_rgba(rgba)
    }
}

impl From<GpuCapturedTexture> for GpuPixelSource {
    #[inline]
    fn from(tex: GpuCapturedTexture) -> Self {
        Self::GpuTexture(tex)
    }
}

/// Emergency cross-device readback fallback (only used if a unit test swaps to a brand-new
/// `wgpu::Device` on the same thread on Frame 0 before `IssGpuPipeline::new` registers it).
pub(super) fn readback_gpu_texture_rgba(tex: &GpuCapturedTexture) -> Vec<u8> {
    let is_bgra = match tex.slot.format {
        wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => false,
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => true,
        _ => return Vec::new(),
    };
    let w = tex.phys_w.max(1).min(tex.slot.bucket_w.max(1));
    let h = tex.phys_h.max(1).min(tex.slot.bucket_h.max(1));
    let bpp = super::pool::bytes_per_pixel(tex.slot.format);
    if bpp != 4 {
        return Vec::new();
    }
    let Some(unpadded_bpr) = (w as usize).checked_mul(bpp) else {
        return Vec::new();
    };
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
    let padded_bpr = unpadded_bpr.div_ceil(align).saturating_mul(align);
    let Some(total_buf_bytes) = padded_bpr.checked_mul(h as usize) else {
        return Vec::new();
    };
    let Ok(padded_bpr_u32) = u32::try_from(padded_bpr) else {
        return Vec::new();
    };
    let Some(out_bytes) = unpadded_bpr.checked_mul(h as usize) else {
        return Vec::new();
    };
    let buf_size = total_buf_bytes as u64;

    let readback_buf = tex.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("iss::gpu cross-device fallback readback buffer"),
        size: buf_size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = tex
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("iss::gpu cross-device fallback readback encoder"),
        });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &tex.slot.texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback_buf,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bpr_u32),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    let idx = tex.queue.submit([encoder.finish()]);
    let slice = readback_buf.slice(..);
    let mapped_ok = Arc::new(AtomicBool::new(false));
    let mapped_ok_cb = Arc::clone(&mapped_ok);
    slice.map_async(wgpu::MapMode::Read, move |res| {
        if res.is_ok() {
            mapped_ok_cb.store(true, Ordering::Release);
        }
    });
    if tex
        .device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(idx),
            timeout: None,
        })
        .is_err()
    {
        return Vec::new();
    }
    if !mapped_ok.load(Ordering::Acquire) {
        return Vec::new();
    }
    let mapped = slice.get_mapped_range();
    let mut out = Vec::with_capacity(out_bytes);
    for row in mapped.chunks(padded_bpr).take(h as usize) {
        if row.len() < unpadded_bpr {
            break;
        }
        if is_bgra {
            for px in row[..unpadded_bpr].chunks_exact(4) {
                out.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
            }
        } else {
            out.extend_from_slice(&row[..unpadded_bpr]);
        }
    }
    drop(mapped);
    readback_buf.unmap();
    out
}

/// Cache key for GPU-blurred `FilterChain` outputs owned by an `IssGpuPipeline`.
pub(super) type BlurCacheKey = (u64, u32, u32, u32, u32, u32, u8, u32, u32);

/// Cache key for multi-stage `OrderedFilterChain` offscreen outputs (`(src_id, rx, ry, rw, rh, stages_hash)`).
pub(super) type OrderedBlurCacheKey = (u64, u32, u32, u32, u32, u64);

/// Deferred GPU Gaussian blur job enqueued during `Widget::draw` and batched inside one
/// `wgpu::CommandEncoder` + `queue.submit()` by the owning main `IssGpuPipeline::prepare`.
#[derive(Clone)]
pub(super) struct PendingBlurJob {
    pub(super) key: BlurCacheKey,
    pub(super) src_rgba: GpuPixelSource,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) is_srgb: bool,
    pub(super) rx: u32,
    pub(super) ry: u32,
    pub(super) rw: u32,
    pub(super) rh: u32,
    pub(super) blur_sigma: f32,
    pub(super) blur_edge_mode: u8,
    pub(super) out_w: u32,
    pub(super) out_h: u32,
    pub(super) ds: u32,
}

/// Deferred GPU `OrderedFilterChain` job enqueued during `Widget::draw` and batched inside one
/// shared `wgpu::CommandEncoder` + `queue.submit()` per frame/capture depth.
#[derive(Clone)]
pub(super) struct PendingOrderedFilterJob {
    pub(super) capture_depth: u32,
    pub(super) key: OrderedBlurCacheKey,
    pub(super) src_rgba: GpuPixelSource,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) is_srgb: bool,
    pub(super) src_region: Option<[u32; 4]>,
    pub(super) blur_edge_mode: u8,
    pub(super) passes: iss_core::storage::SmallCow<iss_core::values::FilterPass, 4>,
    pub(super) scale_factor: f32,
    pub(super) parent_rounded_clip: Option<([f32; 4], [f32; 4])>,
    pub(super) pin_key: Option<u64>,
}

struct PooledOffscreenSlot {
    slot: Arc<GpuTextureSlot>,
    last_used_frame: u64,
}

struct OffscreenTexPool {
    slots: Vec<PooledOffscreenSlot>,
    total_bytes: usize,
    frame_index: u64,
}

impl OffscreenTexPool {
    const fn new() -> Self {
        Self {
            slots: Vec::new(),
            total_bytes: 0,
            frame_index: 0,
        }
    }
}

struct CachedGpuSvgTexture {
    key: u64,
    tex: GpuCapturedTexture,
    byte_size: usize,
    last_used_frame: u64,
}

struct GpuSvgTextureCache {
    entries: Vec<CachedGpuSvgTexture>,
    total_bytes: usize,
    frame_index: u64,
}

impl GpuSvgTextureCache {
    const fn new() -> Self {
        Self {
            entries: Vec::new(),
            total_bytes: 0,
            frame_index: 0,
        }
    }
}

/// Owned per-engine GPU device context managed via `Arc<GpuDeviceContext>`.
///
/// Every device-bound GPU resource (sub-renderers, offscreen texture pool, batched blur jobs,
/// subtree capture cache, pre-glass backdrop cache, text-shadow glyph cache, and overlay backdrop
/// snapshot cache) is isolated per `wgpu::Device` engine so concurrent engines and nested
/// sub-pipelines can never alias, mix devices, or steal each other's blur jobs.
pub struct GpuDeviceContext {
    epoch: u64,
    owner_thread: ThreadId,
    is_srgb: bool,
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    texture_layout: wgpu::BindGroupLayout,
    sub_engine: Mutex<Option<iced_wgpu::Engine>>,
    alive: AtomicBool,
    sub_renderers: Mutex<Vec<(Font, Pixels, iced_wgpu::Renderer)>>,
    tex_pool: Mutex<OffscreenTexPool>,
    pending_blur_jobs: Mutex<Vec<PendingBlurJob>>,
    pending_ordered_jobs: Mutex<Vec<PendingOrderedFilterJob>>,
    subtree_cache: Mutex<SubtreeCaptureCache>,
    pre_glass_cache: Mutex<SubtreeCaptureCache>,
    text_shadow_cache: Mutex<SubtreeCaptureCache>,
    svg_texture_cache: Mutex<GpuSvgTextureCache>,
    overlay_backdrop_cache: Mutex<Option<(u64, GpuBackdropSnapshot)>>,
}

impl GpuDeviceContext {
    #[inline]
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    #[inline]
    pub fn is_srgb(&self) -> bool {
        self.is_srgb
    }

    #[inline]
    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    /// Looks up a live [`GpuDeviceContext`] by its monotonic `epoch` (`0` returns `None`).
    #[inline]
    pub(crate) fn lookup_by_epoch(epoch: u64) -> Option<Arc<Self>> {
        lookup_gpu_device_context_by_epoch(epoch)
    }

    /// Clears the transient overlay backdrop snapshot for `epoch` (falling back to the active
    /// context and fallback cache only when `epoch == 0`).
    #[inline]
    pub(crate) fn clear_overlay_backdrop_cache_for_epoch(epoch: u64) {
        clear_overlay_gpu_backdrop_cache_for_epoch(epoch);
    }

    fn acquire_renderer(&self, font: Font, size: Pixels) -> Option<iced_wgpu::Renderer> {
        if !self.is_alive() {
            return None;
        }
        {
            let mut pool = self
                .sub_renderers
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if let Some(pos) = pool
                .iter()
                .position(|(f, s, _)| *f == font && (s.0 - size.0).abs() < 1e-3)
            {
                return Some(pool.swap_remove(pos).2);
            }
        }
        let engine = self
            .sub_engine
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()?;
        Some(iced_wgpu::Renderer::new(engine, font, size))
    }

    fn release_renderer(&self, font: Font, size: Pixels, mut renderer: iced_wgpu::Renderer) {
        if !self.is_alive() {
            drop(renderer);
            return;
        }
        renderer.reset(Rectangle::with_size(Size::ZERO));
        let overflow = {
            let mut pool = self
                .sub_renderers
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if self.is_alive() && pool.len() < MAX_POOLED_SUB_RENDERERS {
                pool.push((font, size, renderer));
                None
            } else {
                Some(renderer)
            }
        };
        drop(overflow);
    }

    /// Evicts one oldest entry across `subtree_cache`, `pre_glass_cache`, and `text_shadow_cache`
    /// (picking whichever holds the most bytes) so pinned `Arc<GpuTextureSlot>`s drop back to
    /// `strong_count == 1` when `OffscreenTexPool` exceeds its VRAM budget.
    fn evict_one_cached_entry(&self) -> bool {
        let sub_bytes = self
            .subtree_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .total_bytes;
        let pre_bytes = self
            .pre_glass_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .total_bytes;
        let ts_bytes = self
            .text_shadow_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .total_bytes;
        let evicted = if sub_bytes == 0 && pre_bytes == 0 && ts_bytes == 0 {
            None
        } else if sub_bytes >= pre_bytes && sub_bytes >= ts_bytes {
            self.subtree_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .evict_oldest()
        } else if pre_bytes >= ts_bytes {
            self.pre_glass_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .evict_oldest()
        } else {
            self.text_shadow_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .evict_oldest()
        };
        let did_evict = evicted.is_some();
        drop(evicted);
        did_evict
    }

    /// Advances the offscreen pool's frame counter once per frame and evicts unpinned slots that
    /// have been idle for more than `DEFAULT_MAX_IDLE_FRAMES` frames.
    pub(super) fn end_frame_evict_idle_textures(&self) {
        let evicted_slots = {
            let mut pool = self.tex_pool.lock().unwrap_or_else(|e| e.into_inner());
            pool.frame_index = pool.frame_index.wrapping_add(1);
            let cur = pool.frame_index;
            let mut evicted = Vec::new();
            let mut i = pool.slots.len();
            while i > 0 {
                i -= 1;
                let idle = cur.saturating_sub(pool.slots[i].last_used_frame);
                if Arc::strong_count(&pool.slots[i].slot) == 1 && idle > DEFAULT_MAX_IDLE_FRAMES {
                    let removed = pool.slots.remove(i);
                    pool.total_bytes = pool.total_bytes.saturating_sub(removed.slot.byte_size);
                    evicted.push(removed.slot);
                }
            }
            evicted
        };
        drop(evicted_slots);

        let evicted_svgs = {
            let mut cache = self
                .svg_texture_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            cache.frame_index = cache.frame_index.wrapping_add(1);
            let cur = cache.frame_index;
            let mut evicted = Vec::new();
            let mut i = cache.entries.len();
            while i > 0 {
                i -= 1;
                let idle = cur.saturating_sub(cache.entries[i].last_used_frame);
                if idle > DEFAULT_MAX_IDLE_FRAMES {
                    let removed = cache.entries.remove(i);
                    cache.total_bytes = cache.total_bytes.saturating_sub(removed.byte_size);
                    evicted.push(removed);
                }
            }
            let prev_frame = cur.saturating_sub(1);
            while cache.entries.len() > MAX_GPU_SVG_CACHE_ENTRIES
                || cache.total_bytes > MAX_GPU_SVG_CACHE_BYTES
            {
                let Some(pos) = cache
                    .entries
                    .iter()
                    .position(|e| e.last_used_frame < prev_frame)
                else {
                    break;
                };
                let removed = cache.entries.remove(pos);
                cache.total_bytes = cache.total_bytes.saturating_sub(removed.byte_size);
                evicted.push(removed);
            }
            evicted
        };
        drop(evicted_svgs);
    }

    /// Synchronously uploads or retrieves a GPU-resident RGBA8 SVG texture owned by this device
    /// context, shared across `main_renderer` and all pooled offscreen `sub_renderer`s.
    pub fn get_or_upload_svg_texture(
        &self,
        key: u64,
        width_px: u32,
        height_px: u32,
        rgba: &[u8],
    ) -> Option<GpuCapturedTexture> {
        if !self.is_alive()
            || width_px == 0
            || height_px == 0
            || width_px > MAX_TEXTURE_DIM
            || height_px > MAX_TEXTURE_DIM
        {
            return None;
        }
        let expected = (width_px as usize)
            .checked_mul(height_px as usize)?
            .checked_mul(4)?;
        if rgba.len() < expected {
            return None;
        }

        if key != 0 {
            let mut cache = self
                .svg_texture_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let cur_frame = cache.frame_index;
            if let Some(pos) = cache
                .entries
                .iter()
                .position(|e| e.key == key && e.tex.phys_w == width_px && e.tex.phys_h == height_px)
            {
                let mut entry = cache.entries.remove(pos);
                entry.last_used_frame = cur_frame;
                let out = entry.tex.clone();
                cache.entries.push(entry);
                return Some(out);
            }
        }

        let tex_format = if self.is_srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("iss::gpu cached svg rgba texture"),
            size: wgpu::Extent3d {
                width: width_px,
                height: height_px,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: tex_format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        record_gpu_upload(expected);
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rgba[..expected],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width_px * 4),
                rows_per_image: Some(height_px),
            },
            wgpu::Extent3d {
                width: width_px,
                height: height_px,
                depth_or_array_layers: 1,
            },
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("iss::gpu cached svg rgba bind group"),
            layout: &self.texture_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });
        let slot = Arc::new(GpuTextureSlot {
            texture,
            view,
            view_id: super::pool::next_view_id(),
            bind_group,
            format: tex_format,
            bucket_w: width_px,
            bucket_h: height_px,
            byte_size: expected,
        });
        let tex = GpuCapturedTexture {
            device_epoch: self.epoch,
            tex_gen: NEXT_TEX_GEN.fetch_add(1, Ordering::Relaxed),
            device: self.device.clone(),
            queue: self.queue.clone(),
            slot,
            phys_w: width_px,
            phys_h: height_px,
        };

        if key != 0 && expected <= MAX_GPU_SVG_CACHE_BYTES {
            let evicted = {
                let mut cache = self
                    .svg_texture_cache
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                let cur_frame = cache.frame_index;
                let mut dropped = Vec::new();
                while !cache.entries.is_empty()
                    && (cache.entries.len() >= MAX_GPU_SVG_CACHE_ENTRIES
                        || cache.total_bytes.saturating_add(expected) > MAX_GPU_SVG_CACHE_BYTES)
                {
                    let Some(pos) = cache
                        .entries
                        .iter()
                        .position(|e| e.last_used_frame != cur_frame)
                    else {
                        break;
                    };
                    let removed = cache.entries.remove(pos);
                    cache.total_bytes = cache.total_bytes.saturating_sub(removed.byte_size);
                    dropped.push(removed);
                }
                cache.total_bytes = cache.total_bytes.saturating_add(expected);
                cache.entries.push(CachedGpuSvgTexture {
                    key,
                    tex: tex.clone(),
                    byte_size: expected,
                    last_used_frame: cur_frame,
                });
                dropped
            };
            drop(evicted);
        }

        Some(tex)
    }

    fn acquire_texture(&self, phys_w: u32, phys_h: u32) -> Option<GpuCapturedTexture> {
        if !self.is_alive() {
            return None;
        }
        let bw = bucket_dim(phys_w);
        let bh = bucket_dim(phys_h);
        let byte_size = (bw as usize)
            .saturating_mul(bh as usize)
            .saturating_mul(super::pool::bytes_per_pixel(self.format));
        let mut evicted_slots = Vec::new();

        // Try reuse + eviction, releasing `tex_pool` lock if we must evict oldest entries from
        // `subtree_cache` / `pre_glass_cache` / `text_shadow_cache` to stay within VRAM budget.
        for _attempt in 0..16 {
            let need_cache_eviction = {
                let mut pool = self.tex_pool.lock().unwrap_or_else(|e| e.into_inner());
                if !self.is_alive() {
                    drop(pool);
                    drop(evicted_slots);
                    return None;
                }
                let cur_frame = pool.frame_index;
                if let Some(pos) = pool.slots.iter().position(|entry| {
                    Arc::strong_count(&entry.slot) == 1
                        && entry.slot.bucket_w == bw
                        && entry.slot.bucket_h == bh
                        && entry.slot.format == self.format
                }) {
                    let mut entry = pool.slots.remove(pos);
                    entry.last_used_frame = cur_frame;
                    let out = Arc::clone(&entry.slot);
                    pool.slots.push(entry);
                    drop(pool);
                    drop(evicted_slots);
                    return Some(GpuCapturedTexture {
                        device_epoch: self.epoch,
                        tex_gen: NEXT_TEX_GEN.fetch_add(1, Ordering::Relaxed),
                        device: self.device.clone(),
                        queue: self.queue.clone(),
                        slot: out,
                        phys_w,
                        phys_h,
                    });
                }

                while pool.total_bytes.saturating_add(byte_size) > MAX_OFFSCREEN_POOL_BYTES {
                    let Some(evict_pos) = pool
                        .slots
                        .iter()
                        .position(|entry| Arc::strong_count(&entry.slot) == 1)
                    else {
                        break;
                    };
                    let removed = pool.slots.remove(evict_pos);
                    pool.total_bytes = pool.total_bytes.saturating_sub(removed.slot.byte_size);
                    evicted_slots.push(removed.slot);
                }

                pool.total_bytes.saturating_add(byte_size) > MAX_OFFSCREEN_POOL_BYTES
            };

            if !need_cache_eviction || !self.evict_one_cached_entry() {
                break;
            }
        }

        let mut pool = self.tex_pool.lock().unwrap_or_else(|e| e.into_inner());
        if !self.is_alive() {
            drop(pool);
            drop(evicted_slots);
            return None;
        }
        let cur_frame = pool.frame_index;
        if let Some(pos) = pool.slots.iter().position(|entry| {
            Arc::strong_count(&entry.slot) == 1
                && entry.slot.bucket_w == bw
                && entry.slot.bucket_h == bh
                && entry.slot.format == self.format
        }) {
            let mut entry = pool.slots.remove(pos);
            entry.last_used_frame = cur_frame;
            let out = Arc::clone(&entry.slot);
            pool.slots.push(entry);
            drop(pool);
            drop(evicted_slots);
            return Some(GpuCapturedTexture {
                device_epoch: self.epoch,
                tex_gen: NEXT_TEX_GEN.fetch_add(1, Ordering::Relaxed),
                device: self.device.clone(),
                queue: self.queue.clone(),
                slot: out,
                phys_w,
                phys_h,
            });
        }
        while pool.total_bytes.saturating_add(byte_size) > MAX_OFFSCREEN_POOL_BYTES {
            let Some(evict_pos) = pool
                .slots
                .iter()
                .position(|entry| Arc::strong_count(&entry.slot) == 1)
            else {
                break;
            };
            let removed = pool.slots.remove(evict_pos);
            pool.total_bytes = pool.total_bytes.saturating_sub(removed.slot.byte_size);
            evicted_slots.push(removed.slot);
        }

        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("iss::gpu zero-readback offscreen target"),
            size: wgpu::Extent3d {
                width: bw,
                height: bh,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("iss::gpu zero-readback offscreen bind group"),
            layout: &self.texture_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });
        let slot = Arc::new(GpuTextureSlot {
            texture,
            view,
            view_id: super::pool::next_view_id(),
            bind_group,
            format: self.format,
            bucket_w: bw,
            bucket_h: bh,
            byte_size,
        });
        let out = Arc::clone(&slot);
        pool.total_bytes = pool.total_bytes.saturating_add(byte_size);
        pool.slots.push(PooledOffscreenSlot {
            slot,
            last_used_frame: cur_frame,
        });
        drop(pool);
        drop(evicted_slots);

        Some(GpuCapturedTexture {
            device_epoch: self.epoch,
            tex_gen: NEXT_TEX_GEN.fetch_add(1, Ordering::Relaxed),
            device: self.device.clone(),
            queue: self.queue.clone(),
            slot: out,
            phys_w,
            phys_h,
        })
    }

    /// Renders `sub_renderer` directly into a pooled GPU texture owned by THIS exact
    /// `GpuDeviceContext` (ZERO cross-device risk, ZERO TOCTOU window, ZERO `screenshot()`).
    fn present_offscreen(
        self: &Arc<Self>,
        sub_renderer: &mut iced_wgpu::Renderer,
        phys_w: u32,
        phys_h: u32,
        scale: f32,
    ) -> Option<GpuCapturedTexture> {
        let gpu_tex = self.acquire_texture(phys_w, phys_h)?;
        let vp = Viewport::with_physical_size(
            Size::new(gpu_tex.bucket_w(), gpu_tex.bucket_h()),
            scale,
        );
        let _scope = ActiveGpuScopeGuard::enter_offscreen_present(Arc::clone(self));
        let t0 = perf_timer_start();
        let _sub = sub_renderer.present(
            Some(Color::TRANSPARENT),
            gpu_tex.slot.format,
            &gpu_tex.slot.view,
            &vp,
        );
        record_gpu_present(perf_timer_elapsed_us(t0));
        Some(gpu_tex)
    }

    pub(super) fn enqueue_pending_blur_job(&self, job: PendingBlurJob) {
        if !self.is_alive() {
            return;
        }
        let mut jobs = self
            .pending_blur_jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if jobs.len() < 128 && !jobs.iter().any(|j| j.key == job.key) {
            jobs.push(job);
        }
    }

    pub(super) fn drain_pending_blur_jobs(&self) -> Vec<PendingBlurJob> {
        let mut jobs = self
            .pending_blur_jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *jobs)
    }

    pub(super) fn clear_pending_blur_jobs(&self) {
        let dropped = {
            let mut jobs = self
                .pending_blur_jobs
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *jobs)
        };
        drop(dropped);
    }

    pub(super) fn enqueue_pending_ordered_job(&self, job: PendingOrderedFilterJob) {
        if !self.is_alive() {
            return;
        }
        let mut jobs = self
            .pending_ordered_jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if jobs.len() < 256
            && !jobs
                .iter()
                .any(|j| j.capture_depth == job.capture_depth && j.key == job.key)
        {
            jobs.push(job);
        }
    }

    pub(super) fn drain_pending_ordered_jobs_for_depth(
        &self,
        depth: u32,
    ) -> Vec<PendingOrderedFilterJob> {
        let mut jobs = self
            .pending_ordered_jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if jobs.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut i = 0;
        while i < jobs.len() {
            if jobs[i].capture_depth == depth {
                out.push(jobs.remove(i));
            } else {
                i += 1;
            }
        }
        out
    }

    pub(super) fn clear_pending_ordered_jobs(&self) {
        let dropped = {
            let mut jobs = self
                .pending_ordered_jobs
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *jobs)
        };
        drop(dropped);
    }

    fn get_subtree_cache(&self, key: u64) -> Option<CapturedSubtree> {
        if !self.is_alive() {
            return None;
        }
        self.subtree_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(key, self.epoch)
    }

    fn insert_subtree_cache(&self, key: u64, val: CapturedSubtree) {
        if !self.is_alive() {
            return;
        }
        let evicted = self
            .subtree_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key, val);
        drop(evicted);
    }

    fn get_pre_glass_cache(&self, key: u64) -> Option<CapturedSubtree> {
        if !self.is_alive() {
            return None;
        }
        self.pre_glass_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(key, self.epoch)
    }

    fn insert_pre_glass_cache(&self, key: u64, val: CapturedSubtree) {
        if !self.is_alive() {
            return;
        }
        let evicted = self
            .pre_glass_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key, val);
        drop(evicted);
    }

    fn get_text_shadow_cache(&self, key: u64) -> Option<CapturedSubtree> {
        if !self.is_alive() {
            return None;
        }
        self.text_shadow_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(key, self.epoch)
    }

    fn insert_text_shadow_cache(&self, key: u64, val: CapturedSubtree) {
        if !self.is_alive() {
            return;
        }
        let evicted = self
            .text_shadow_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key, val);
        drop(evicted);
    }

    fn get_overlay_backdrop(
        &self,
        base_sig: u64,
        union: Rectangle,
    ) -> Option<GpuBackdropSnapshot> {
        if !self.is_alive() {
            return None;
        }
        let guard = self
            .overlay_backdrop_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        guard.as_ref().and_then(|(cached_sig, snap)| {
            if *cached_sig == base_sig
                && snap.origin_x <= union.x + 0.5
                && snap.origin_y <= union.y + 0.5
                && (snap.origin_x + snap.log_w) + 0.5 >= (union.x + union.width)
                && (snap.origin_y + snap.log_h) + 0.5 >= (union.y + union.height)
                && snap.pixels.matches_device_epoch(self.epoch)
            {
                Some(snap.clone())
            } else {
                None
            }
        })
    }

    fn set_overlay_backdrop(&self, base_sig: u64, snap: GpuBackdropSnapshot) {
        if !self.is_alive() {
            return;
        }
        let prev = {
            let mut guard = self
                .overlay_backdrop_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            guard.replace((base_sig, snap))
        };
        drop(prev);
    }

    fn clear_overlay_backdrop(&self) {
        let prev = self
            .overlay_backdrop_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        drop(prev);
    }

    /// Invalidates this context and releases all held GPU resources outside mutex locks.
    fn invalidate(&self) {
        self.alive.store(false, Ordering::Release);
        let dropped_renderers = {
            let mut g = self
                .sub_renderers
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *g)
        };
        let dropped_engine = self
            .sub_engine
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        let dropped_tex = {
            let mut g = self.tex_pool.lock().unwrap_or_else(|e| e.into_inner());
            g.total_bytes = 0;
            std::mem::take(&mut g.slots)
        };
        let dropped_jobs = {
            let mut g = self
                .pending_blur_jobs
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *g)
        };
        let dropped_ordered_jobs = {
            let mut g = self
                .pending_ordered_jobs
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *g)
        };
        drop(dropped_ordered_jobs);
        let dropped_sub = {
            let mut g = self
                .subtree_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            g.total_bytes = 0;
            std::mem::take(&mut g.entries)
        };
        let dropped_pre = {
            let mut g = self
                .pre_glass_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            g.total_bytes = 0;
            std::mem::take(&mut g.entries)
        };
        let dropped_ts = {
            let mut g = self
                .text_shadow_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            g.total_bytes = 0;
            std::mem::take(&mut g.entries)
        };
        let dropped_svg = {
            let mut g = self
                .svg_texture_cache
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            g.total_bytes = 0;
            std::mem::take(&mut g.entries)
        };
        let dropped_ov = self
            .overlay_backdrop_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        drop(dropped_renderers);
        drop(dropped_engine);
        drop(dropped_tex);
        drop(dropped_jobs);
        drop(dropped_sub);
        drop(dropped_pre);
        drop(dropped_ts);
        drop(dropped_svg);
        drop(dropped_ov);
    }
}

/// Scoped guard marking a fallback headless offscreen `screenshot()` capture so the fallback
/// device never registers itself in the live `GpuDeviceContext` registry.
struct FallbackCaptureScope(bool);
impl FallbackCaptureScope {
    fn enter() -> Self {
        let prev = crate::frame_context::FrameContext::with(|ctx| {
            ctx.backend.wgpu.in_fallback_capture.replace(true)
        });
        Self(prev)
    }
}
impl Drop for FallbackCaptureScope {
    fn drop(&mut self) {
        let _ = crate::frame_context::FrameContext::try_with(|ctx| {
            ctx.backend.wgpu.in_fallback_capture.set(self.0);
        });
    }
}

#[derive(Clone, Default)]
pub(crate) struct ActiveGpuScope {
    ctx: Option<Weak<GpuDeviceContext>>,
    explicit_scope: bool,
    in_offscreen_present: bool,
}

/// RAII guard binding an active `Option<Arc<GpuDeviceContext>>` (and optional offscreen-present
/// flag) for the current thread's synchronous draw or present scope, restoring the previous scope
/// cleanly on `Drop` (normal exit or panic unwind).
pub struct ActiveGpuScopeGuard {
    prev: ActiveGpuScope,
}

impl ActiveGpuScopeGuard {
    /// Binds `ctx` as the current thread's active GPU context for the lifetime of this guard.
    #[inline]
    pub fn enter(ctx: Option<Arc<GpuDeviceContext>>) -> Self {
        let weak = ctx.as_ref().map(Arc::downgrade);
        let prev = crate::frame_context::FrameContext::with(|fc| {
            let mut slot = fc.backend.wgpu.active_gpu_scope.borrow_mut();
            std::mem::replace(
                &mut *slot,
                ActiveGpuScope {
                    ctx: weak,
                    explicit_scope: true,
                    in_offscreen_present: false,
                },
            )
        });
        Self { prev }
    }

    /// Pins the currently active `GpuDeviceContext` for the duration of a synchronous draw scope.
    #[inline]
    pub fn enter_current() -> Self {
        Self::enter(current_active_gpu_context())
    }

    /// Enters a nested live same-device `sub_renderer.present(...)` scope so nested
    /// `IssGpuPipeline::new` reuses `ctx` directly without creating a duplicate engine context.
    #[inline]
    fn enter_offscreen_present(ctx: Arc<GpuDeviceContext>) -> Self {
        let weak = Arc::downgrade(&ctx);
        let prev = crate::frame_context::FrameContext::with(|fc| {
            let mut slot = fc.backend.wgpu.active_gpu_scope.borrow_mut();
            std::mem::replace(
                &mut *slot,
                ActiveGpuScope {
                    ctx: Some(weak),
                    explicit_scope: true,
                    in_offscreen_present: true,
                },
            )
        });
        Self { prev }
    }
}

impl Drop for ActiveGpuScopeGuard {
    #[inline]
    fn drop(&mut self) {
        let prev = std::mem::take(&mut self.prev);
        let replaced = crate::frame_context::FrameContext::try_with(|fc| {
            std::mem::replace(&mut *fc.backend.wgpu.active_gpu_scope.borrow_mut(), prev)
        })
        .ok();
        drop(replaced);
    }
}

#[inline]
fn set_thread_active_gpu_context(ctx: Option<Arc<GpuDeviceContext>>) {
    let mut weak = ctx.as_ref().map(Arc::downgrade);
    let prev = crate::frame_context::FrameContext::try_with(|fc| {
        let mut slot = fc.backend.wgpu.active_gpu_scope.borrow_mut();
        if !slot.explicit_scope {
            std::mem::replace(&mut slot.ctx, weak.take())
        } else {
            None
        }
    })
    .ok()
    .flatten();
    drop(weak);
    drop(prev);
}

/// Returns the active live [`GpuDeviceContext`] for the current thread without ever leaking
/// across threads or guessing across multiple concurrent live engines on the same thread.
#[inline]
pub fn current_active_gpu_context() -> Option<Arc<GpuDeviceContext>> {
    let (explicit_scope, upgraded, stale) = crate::frame_context::FrameContext::with(|fc| {
        let mut slot = fc.backend.wgpu.active_gpu_scope.borrow_mut();
        let upgraded = slot.ctx.as_ref().and_then(Weak::upgrade);
        let is_live = upgraded.as_ref().is_some_and(|c| c.is_alive());
        let stale = if slot.ctx.is_some() && !is_live {
            slot.ctx.take()
        } else {
            None
        };
        (slot.explicit_scope, upgraded, stale)
    });
    drop(stale);
    if explicit_scope {
        return upgraded.filter(|c| c.is_alive());
    }
    drop(upgraded);

    let tid = std::thread::current().id();
    let matched = {
        let reg = gpu_device_registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut found: Option<Arc<GpuDeviceContext>> = None;
        let mut count = 0usize;
        for (_, ctx) in reg.iter() {
            if ctx.is_alive() && ctx.owner_thread == tid {
                count += 1;
                if count == 1 {
                    found = Some(Arc::clone(ctx));
                } else {
                    found = None;
                    break;
                }
            }
        }
        found
    };
    if let Some(ref ctx) = matched {
        set_thread_active_gpu_context(Some(Arc::clone(ctx)));
    }
    matched
}

fn lookup_gpu_device_context_by_epoch(epoch: u64) -> Option<Arc<GpuDeviceContext>> {
    if epoch == 0 {
        return None;
    }
    if let Some(ctx) = crate::frame_context::FrameContext::with(|fc| {
        fc.backend
            .wgpu
            .active_gpu_scope
            .borrow()
            .ctx
            .as_ref()
            .and_then(Weak::upgrade)
    })
    .filter(|c| c.epoch == epoch && c.is_alive())
    {
        return Some(ctx);
    }
    let reg = gpu_device_registry()
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    reg.iter()
        .find(|(_, ctx)| ctx.epoch == epoch && ctx.is_alive())
        .map(|(_, ctx)| Arc::clone(ctx))
}

/// Context handle stored inside [`super::IssGpuPipeline`].
///
/// Only the main pipeline owns a strong `Arc<GpuDeviceContext>`; nested offscreen pipelines inside
/// `GpuDeviceContext::sub_engine` hold strictly a `Weak<GpuDeviceContext>`, breaking any strong
/// reference cycle between `GpuDeviceContext`, `sub_engine`, and nested `IssGpuPipeline`s.
pub(super) enum RegisteredGpuContext {
    None,
    Main(Arc<GpuDeviceContext>),
    Nested {
        ctx: Weak<GpuDeviceContext>,
        epoch: u64,
    },
}

impl RegisteredGpuContext {
    #[inline]
    pub(super) fn epoch(&self) -> u64 {
        match self {
            Self::None => 0,
            Self::Main(ctx) => ctx.epoch,
            Self::Nested { epoch, .. } => *epoch,
        }
    }

    #[inline]
    pub(super) fn main_ctx(&self) -> Option<&Arc<GpuDeviceContext>> {
        match self {
            Self::Main(ctx) => Some(ctx),
            Self::None | Self::Nested { .. } => None,
        }
    }

    #[inline]
    pub(super) fn any_ctx(&self) -> Option<Arc<GpuDeviceContext>> {
        match self {
            Self::Main(ctx) => Some(Arc::clone(ctx)),
            Self::Nested { ctx, .. } => ctx.upgrade().filter(|c| c.is_alive()),
            Self::None => None,
        }
    }

    #[inline]
    pub(super) fn ensure_active(&self) -> u64 {
        match self {
            Self::None => 0,
            Self::Main(ctx) => ensure_live_gpu_device_active(Some(ctx)),
            Self::Nested { ctx, .. } => ctx
                .upgrade()
                .filter(|c| c.is_alive())
                .map_or(0, |c| c.epoch),
        }
    }
}

/// Prunes dead/invalidated contexts from `reg` and returns them so callers drop GPU handles
/// outside the registry mutex without ever evicting still-live engines.
fn prune_dead_gpu_contexts(
    reg: &mut Vec<(u64, Arc<GpuDeviceContext>)>,
) -> Vec<(u64, Arc<GpuDeviceContext>)> {
    let mut dead = Vec::new();
    let mut i = 0;
    while i < reg.len() {
        if !reg[i].1.is_alive() {
            dead.push(reg.swap_remove(i));
        } else {
            i += 1;
        }
    }
    dead
}

/// Registers the live `wgpu::Device` inside `IssGpuPipeline::new` and returns
/// `(RegisteredGpuContext, texture_layout)`:
/// - Fallback headless device (`IN_FALLBACK_CAPTURE`): returns `(RegisteredGpuContext::None, fresh_layout)`.
/// - Nested `sub_engine` (`ActiveGpuScope::in_offscreen_present`): returns a non-owning `Weak`
///   handle (`RegisteredGpuContext::Nested`) sharing the owning context's exact `texture_layout`.
/// - Live main window / test `Engine`: allocates a brand-new `Arc<GpuDeviceContext>` keyed by
///   monotonic `epoch: u64` and returns `RegisteredGpuContext::Main(ctx)`.
pub(super) fn get_or_register_live_gpu_device(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    make_layout: impl FnOnce() -> wgpu::BindGroupLayout,
) -> (RegisteredGpuContext, wgpu::BindGroupLayout) {
    if crate::frame_context::FrameContext::with(|fc| fc.backend.wgpu.in_fallback_capture.get()) {
        return (RegisteredGpuContext::None, make_layout());
    }
    let nested_ctx = crate::frame_context::FrameContext::with(|fc| {
        let s = fc.backend.wgpu.active_gpu_scope.borrow();
        if s.in_offscreen_present {
            s.ctx.as_ref().and_then(Weak::upgrade)
        } else {
            None
        }
    });
    if let Some(ctx) = nested_ctx.filter(|c| c.is_alive()) {
        return (
            RegisteredGpuContext::Nested {
                ctx: Arc::downgrade(&ctx),
                epoch: ctx.epoch,
            },
            ctx.texture_layout.clone(),
        );
    }

    // Always allocate a fresh `Arc<GpuDeviceContext>` keyed by monotonic `epoch: u64` for every
    // main `IssGpuPipeline::new`. NOTE: in `wgpu 27`, `CoreDevice::eq` compares only `DeviceId`
    // without comparing `ContextWgpuCore` (the `wgpu::Instance`), so two distinct `wgpu::Instance`s
    // can produce `device_a == device_b` while owning completely incompatible bind group layouts.
    let layout = make_layout();
    let Some(adapter) = cached_adapter() else {
        return (RegisteredGpuContext::None, layout);
    };
    let sub_engine = iced_wgpu::Engine::new(
        adapter,
        device.clone(),
        queue.clone(),
        format,
        None,
        Shell::headless(),
    );
    let epoch = NEXT_DEVICE_EPOCH.fetch_add(1, Ordering::Relaxed);
    let ctx = Arc::new(GpuDeviceContext {
        epoch,
        owner_thread: std::thread::current().id(),
        is_srgb: format.is_srgb(),
        device: device.clone(),
        queue: queue.clone(),
        format,
        texture_layout: layout.clone(),
        sub_engine: Mutex::new(Some(sub_engine)),
        alive: AtomicBool::new(true),
        sub_renderers: Mutex::new(Vec::new()),
        tex_pool: Mutex::new(OffscreenTexPool::new()),
        pending_blur_jobs: Mutex::new(Vec::new()),
        pending_ordered_jobs: Mutex::new(Vec::new()),
        subtree_cache: Mutex::new(SubtreeCaptureCache::new()),
        pre_glass_cache: Mutex::new(SubtreeCaptureCache::new()),
        text_shadow_cache: Mutex::new(SubtreeCaptureCache::new()),
        svg_texture_cache: Mutex::new(GpuSvgTextureCache::new()),
        overlay_backdrop_cache: Mutex::new(None),
    });
    let pruned = {
        let mut reg = gpu_device_registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let pruned = prune_dead_gpu_contexts(&mut reg);
        reg.push((epoch, Arc::clone(&ctx)));
        pruned
    };
    set_thread_active_gpu_context(Some(Arc::clone(&ctx)));
    drop(pruned);
    (RegisteredGpuContext::Main(ctx), layout)
}

/// Deterministically invalidates and unregisters `ctx` when its owning main `IssGpuPipeline` drops.
pub(super) fn release_live_gpu_device(ctx: &Arc<GpuDeviceContext>) {
    let removed = {
        let mut reg = gpu_device_registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        reg.iter()
            .position(|(_, c)| Arc::ptr_eq(c, ctx) || c.epoch == ctx.epoch)
            .map(|pos| reg.remove(pos))
    };
    let (cleared, upgraded) = crate::frame_context::FrameContext::try_with(|fc| {
        let mut slot = fc.backend.wgpu.active_gpu_scope.borrow_mut();
        let upgraded = slot.ctx.as_ref().and_then(Weak::upgrade);
        let should_clear = match &upgraded {
            Some(c) => c.epoch == ctx.epoch,
            None => slot.ctx.is_some(),
        };
        let cleared = if should_clear { slot.ctx.take() } else { None };
        (cleared, upgraded)
    })
    .unwrap_or((None, None));
    drop(cleared);
    drop(upgraded);
    ctx.invalidate();
    drop(removed);
}

/// Fast inline check called from `IssGpuPrimitive::prepare()` ensuring `ctx` remains active and
/// bound as the current thread's active GPU context while executing.
pub(super) fn ensure_live_gpu_device_active(ctx: Option<&Arc<GpuDeviceContext>>) -> u64 {
    let Some(ctx) = ctx else {
        return 0;
    };
    if !ctx.is_alive()
        || crate::frame_context::FrameContext::with(|fc| fc.backend.wgpu.in_fallback_capture.get())
    {
        return 0;
    }
    set_thread_active_gpu_context(Some(Arc::clone(ctx)));
    let pruned = {
        let mut reg = gpu_device_registry()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if reg.iter().any(|(_, c)| c.epoch == ctx.epoch) {
            Vec::new()
        } else {
            let dead = prune_dead_gpu_contexts(&mut reg);
            reg.push((ctx.epoch, Arc::clone(ctx)));
            dead
        }
    };
    drop(pruned);
    ctx.epoch
}

/// Returns the active live GPU device epoch for the current thread (or most recently registered
/// live engine; `0` before any `IssGpuPipeline` has initialized).
#[inline]
pub fn current_live_gpu_device_epoch() -> u64 {
    current_active_gpu_context().map_or(0, |ctx| ctx.epoch)
}

#[inline]
fn current_live_gpu_epoch_and_srgb() -> (Option<Arc<GpuDeviceContext>>, u64, bool) {
    match current_active_gpu_context() {
        Some(ctx) => {
            let epoch = ctx.epoch;
            let srgb = ctx.is_srgb;
            (Some(ctx), epoch, srgb)
        }
        None => (None, 0, iced_graphics::color::GAMMA_CORRECTION),
    }
}

struct SubtreeCaptureCache {
    entries: Vec<(u64, CapturedSubtree)>,
    total_bytes: usize,
}

impl SubtreeCaptureCache {
    const fn new() -> Self {
        Self {
            entries: Vec::new(),
            total_bytes: 0,
        }
    }

    fn get(&mut self, key: u64, active_epoch: u64) -> Option<CapturedSubtree> {
        // Search from newest (MRU) to oldest for a matching key compatible with `active_epoch`.
        // Never evict entries belonging to another live engine's epoch; dead epochs are purged
        // deterministically by `evict_epoch()`.
        let pos = self
            .entries
            .iter()
            .rposition(|(k, v)| *k == key && v.pixels.matches_device_epoch(active_epoch))?;
        let entry = self.entries.remove(pos);
        let out = entry.1.clone();
        self.entries.push(entry);
        Some(out)
    }

    fn evict_oldest(&mut self) -> Option<CapturedSubtree> {
        if self.entries.is_empty() {
            return None;
        }
        let evicted = self.entries.remove(0);
        self.total_bytes = self.total_bytes.saturating_sub(evicted.1.pixels.byte_size());
        Some(evicted.1)
    }

    fn insert(&mut self, key: u64, val: CapturedSubtree) -> Vec<CapturedSubtree> {
        let mut evicted_entries = Vec::new();
        let sz = val.pixels.byte_size();
        if sz > MAX_SINGLE_CACHE_ENTRY_BYTES {
            evicted_entries.push(val);
            return evicted_entries;
        }
        let val_epoch = match &val.pixels {
            GpuPixelSource::GpuTexture(tex) => tex.device_epoch,
            GpuPixelSource::CpuRgba(_) => 0,
        };
        if let Some(pos) = self.entries.iter().position(|(k, v)| {
            *k == key
                && match &v.pixels {
                    GpuPixelSource::GpuTexture(tex) => tex.device_epoch == val_epoch,
                    GpuPixelSource::CpuRgba(_) => val_epoch == 0,
                }
        }) {
            let old = self.entries.remove(pos);
            self.total_bytes = self.total_bytes.saturating_sub(old.1.pixels.byte_size());
            evicted_entries.push(old.1);
        }
        while !self.entries.is_empty()
            && (self.entries.len() >= MAX_CACHED_SUBTREES
                || self.total_bytes.saturating_add(sz) > MAX_CACHE_BYTES)
        {
            let evicted = self.entries.remove(0);
            self.total_bytes = self.total_bytes.saturating_sub(evicted.1.pixels.byte_size());
            evicted_entries.push(evicted.1);
        }
        self.total_bytes = self.total_bytes.saturating_add(sz);
        self.entries.push((key, val));
        evicted_entries
    }
}

/// Scoped RAII hint supplying a content-addressed cache key to the immediately following
/// [`GpuSubtreeCapture::capture_with_scale`] or [`run_gpu_backdrop_group_clipped`] call.
pub struct CaptureCacheKeyGuard {
    prev: Option<u64>,
}

impl CaptureCacheKeyGuard {
    #[inline]
    pub fn enter(key: Option<u64>) -> Self {
        let prev = crate::frame_context::FrameContext::with(|fc| {
            fc.backend.wgpu.pending_capture_cache_key.replace(key)
        });
        Self { prev }
    }
}

impl Drop for CaptureCacheKeyGuard {
    #[inline]
    fn drop(&mut self) {
        let _ = crate::frame_context::FrameContext::try_with(|fc| {
            fc.backend.wgpu.pending_capture_cache_key.set(self.prev);
        });
    }
}

#[inline]
fn take_pending_cache_key() -> Option<u64> {
    crate::frame_context::FrameContext::with(|fc| fc.backend.wgpu.pending_capture_cache_key.take())
}

#[inline]
fn mix_cache_key(mut h: u64, v: u64) -> u64 {
    h ^= v;
    h.wrapping_mul(0x0000_0100_0000_01b3)
}

/// Captured HiDPI offscreen GPU subtree (zero-readback GPU texture or premultiplied RGBA8).
#[derive(Debug, Clone)]
pub struct CapturedSubtree {
    pub pixels: GpuPixelSource,
    pub phys_w: u32,
    pub phys_h: u32,
    pub scale: f32,
    pub is_srgb: bool,
}

struct FallbackSubtreeRendererPool {
    /// `None` = not yet initialized; `Some(None)` = no GPU adapter available on host.
    engine: Option<Option<iced_wgpu::Engine>>,
    renderers: Vec<(Font, Pixels, iced_wgpu::Renderer)>,
}

impl FallbackSubtreeRendererPool {
    const fn new() -> Self {
        Self {
            engine: None,
            renderers: Vec::new(),
        }
    }

    fn acquire_from_global(font: Font, size: Pixels) -> Option<iced_wgpu::Renderer> {
        let cached_engine = {
            let mut pool = subtree_pool().lock().unwrap_or_else(|e| e.into_inner());
            if let Some(pos) = pool
                .renderers
                .iter()
                .position(|(f, s, _)| *f == font && (s.0 - size.0).abs() < 1e-3)
            {
                return Some(pool.renderers.swap_remove(pos).2);
            }
            match &pool.engine {
                Some(Some(engine)) => Some(engine.clone()),
                Some(None) => return None,
                None => None,
            }
        };
        let engine = match cached_engine {
            Some(e) => e,
            None => {
                let built = init_headless_wgpu_engine();
                let (chosen, unused) = {
                    let mut pool = subtree_pool().lock().unwrap_or_else(|e| e.into_inner());
                    if pool.engine.is_none() {
                        let chosen = built.clone();
                        pool.engine = Some(built);
                        (chosen, None)
                    } else {
                        let chosen = pool.engine.as_ref().and_then(Option::as_ref).cloned();
                        (chosen, built)
                    }
                };
                drop(unused);
                chosen?
            }
        };
        Some(iced_wgpu::Renderer::new(engine, font, size))
    }

    fn release(
        &mut self,
        font: Font,
        size: Pixels,
        renderer: iced_wgpu::Renderer,
    ) -> Option<iced_wgpu::Renderer> {
        if self.renderers.len() < MAX_POOLED_SUB_RENDERERS {
            self.renderers.push((font, size, renderer));
            None
        } else {
            Some(renderer)
        }
    }
}

/// Scoped guard marking Frame 0 inside `IssBackdropHost::draw` (before `DeviceHandshake`
/// registers `LIVE_GPU_CTX`) so base-scene captures skip duplicate headless `wgpu::Device`
/// creation and synchronous `screenshot()` readbacks (`ss# = 0` from Frame 0!).
pub struct FrameZeroHandshakeGuard(bool);

impl FrameZeroHandshakeGuard {
    #[inline]
    pub fn enter(active: bool) -> Self {
        let prev = crate::frame_context::FrameContext::with(|fc| {
            fc.backend.wgpu.in_frame0_handshake.replace(active)
        });
        Self(prev)
    }
}

impl Drop for FrameZeroHandshakeGuard {
    #[inline]
    fn drop(&mut self) {
        let _ = crate::frame_context::FrameContext::try_with(|fc| {
            fc.backend.wgpu.in_frame0_handshake.set(self.0);
        });
    }
}

/// Scoped hint supplying `(pre_glass_cache_key, single_pass_backdrop_only)` to the immediately
/// following [`run_gpu_backdrop_group_clipped`] call so backdrop-only groups skip the 2nd
/// offscreen `present()` and deduplicate identical behind-glass backdrops across sibling cards.
pub struct BackdropPreGlassKeyGuard {
    prev: Option<(Option<u64>, bool)>,
}

impl BackdropPreGlassKeyGuard {
    #[inline]
    pub fn enter(pre_glass_key: Option<u64>, single_pass: bool) -> Self {
        let prev = crate::frame_context::FrameContext::with(|fc| {
            fc.backend
                .wgpu
                .pending_backdrop_pre_glass_hint
                .replace(Some((pre_glass_key, single_pass)))
        });
        Self { prev }
    }
}

impl Drop for BackdropPreGlassKeyGuard {
    #[inline]
    fn drop(&mut self) {
        let _ = crate::frame_context::FrameContext::try_with(|fc| {
            fc.backend
                .wgpu
                .pending_backdrop_pre_glass_hint
                .set(self.prev);
        });
    }
}

#[inline]
fn take_pending_pre_glass_hint() -> (Option<u64>, bool) {
    crate::frame_context::FrameContext::with(|fc| {
        fc.backend.wgpu.pending_backdrop_pre_glass_hint.take()
    })
    .unwrap_or((None, false))
}

/// Records the active base-scene signature for persistent `OVERLAY_GPU_BACKDROP_CACHE` reuse
/// across unchanged warm modal frames.
#[inline]
pub fn set_overlay_base_scene_sig(sig: u64) {
    crate::frame_context::FrameContext::with(|fc| {
        fc.backend.wgpu.current_overlay_base_sig.set(sig);
    });
}

// Process-global GPU device registry and Frame 0 CPU fallback pools (`OnceLock<Mutex<...>>`) so
// `wgpu::Buffer`/`wgpu::Texture` handles are NEVER destroyed inside `__call_tls_dtors`, where
// `wgpu_core::snatch::trace::LockTrace` TLS may already be torn down and panic with `AccessError`.
type GpuDeviceRegistryList = Vec<(u64, Arc<GpuDeviceContext>)>;
static GPU_DEVICE_REGISTRY: OnceLock<Mutex<GpuDeviceRegistryList>> = OnceLock::new();
static SUBTREE_POOL: OnceLock<Mutex<FallbackSubtreeRendererPool>> = OnceLock::new();
static FALLBACK_CPU_SUBTREE_CACHE: OnceLock<Mutex<SubtreeCaptureCache>> = OnceLock::new();
static FALLBACK_CPU_PRE_GLASS_CACHE: OnceLock<Mutex<SubtreeCaptureCache>> = OnceLock::new();
static FALLBACK_CPU_TEXT_SHADOW_CACHE: OnceLock<Mutex<SubtreeCaptureCache>> = OnceLock::new();
static FALLBACK_OVERLAY_BACKDROP_CACHE: OnceLock<Mutex<Option<(u64, GpuBackdropSnapshot)>>> =
    OnceLock::new();

#[inline]
fn gpu_device_registry() -> &'static Mutex<Vec<(u64, Arc<GpuDeviceContext>)>> {
    GPU_DEVICE_REGISTRY.get_or_init(|| Mutex::new(Vec::new()))
}

#[inline]
fn subtree_pool() -> &'static Mutex<FallbackSubtreeRendererPool> {
    SUBTREE_POOL.get_or_init(|| Mutex::new(FallbackSubtreeRendererPool::new()))
}

#[inline]
fn fallback_cpu_subtree_cache() -> &'static Mutex<SubtreeCaptureCache> {
    FALLBACK_CPU_SUBTREE_CACHE.get_or_init(|| Mutex::new(SubtreeCaptureCache::new()))
}

#[inline]
fn fallback_cpu_pre_glass_cache() -> &'static Mutex<SubtreeCaptureCache> {
    FALLBACK_CPU_PRE_GLASS_CACHE.get_or_init(|| Mutex::new(SubtreeCaptureCache::new()))
}

#[inline]
fn fallback_cpu_text_shadow_cache() -> &'static Mutex<SubtreeCaptureCache> {
    FALLBACK_CPU_TEXT_SHADOW_CACHE.get_or_init(|| Mutex::new(SubtreeCaptureCache::new()))
}

/// Looks up a cached GPU text-shadow glyph silhouette in the active `GpuDeviceContext` (keyed
/// safely by `device_epoch` and cleared automatically on `invalidate()`), or falls back to the
/// Frame 0 CPU cache when no live GPU context is active yet.
pub fn get_cached_text_shadow(key: u64) -> Option<CapturedSubtree> {
    if let Some(ctx) = current_active_gpu_context()
        && let Some(hit) = ctx.get_text_shadow_cache(key) {
            return Some(hit);
        }
    fallback_cpu_text_shadow_cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(key, 0)
}

/// Stores a captured GPU text-shadow glyph silhouette inside its owning `GpuDeviceContext`
/// (never in `thread_local!`), or in the Frame 0 CPU fallback cache for `CpuRgba` captures.
pub fn insert_cached_text_shadow(key: u64, cap: CapturedSubtree) {
    match &cap.pixels {
        GpuPixelSource::GpuTexture(tex) => {
            if let Some(ctx) = lookup_gpu_device_context_by_epoch(tex.device_epoch) {
                ctx.insert_text_shadow_cache(key, cap);
            }
        }
        GpuPixelSource::CpuRgba(_) => {
            let evicted = fallback_cpu_text_shadow_cache()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(key, cap);
            drop(evicted);
        }
    }
}

/// Synchronously uploads or retrieves a cached GPU-resident SVG RGBA8 texture from the active
/// `GpuDeviceContext` (returns `None` on Frame 0 before `IssGpuPipeline::new` registers the
/// device, allowing the caller to submit `GpuPixelSource::CpuRgba` for synchronous upload).
pub fn get_or_upload_gpu_svg_texture(
    key: u64,
    width_px: u32,
    height_px: u32,
    rgba: &[u8],
) -> Option<GpuCapturedTexture> {
    let ctx = current_active_gpu_context()?;
    ctx.get_or_upload_svg_texture(key, width_px, height_px, rgba)
}

#[inline]
fn fallback_overlay_backdrop_cache() -> &'static Mutex<Option<(u64, GpuBackdropSnapshot)>> {
    FALLBACK_OVERLAY_BACKDROP_CACHE.get_or_init(|| Mutex::new(None))
}

/// Active GPU backdrop capture frame for `mix-blend-mode` (G4) and `backdrop-filter` (G5).
#[derive(Clone)]
pub struct GpuBackdropSnapshot {
    pub pixels: GpuPixelSource,
    pub origin_x: f32,
    pub origin_y: f32,
    pub log_w: f32,
    pub log_h: f32,
    pub phys_w: u32,
    pub phys_h: u32,
    pub scale: f32,
    pub is_srgb: bool,
    pub clip_radii: ResolvedCorners,
}

#[derive(Clone, Copy)]
enum GpuBackdropStackOp {
    Clip(Rectangle),
    Transform(Transformation),
}

#[inline]
fn replay_gpu_backdrop_ops(renderer: &mut iced_wgpu::Renderer, ops: &[GpuBackdropStackOp]) {
    for &op in ops {
        match op {
            GpuBackdropStackOp::Clip(clip) => renderer.start_layer(clip),
            GpuBackdropStackOp::Transform(tf) => renderer.start_transformation(tf),
        }
    }
}

#[inline]
fn unwind_gpu_backdrop_ops(renderer: &mut iced_wgpu::Renderer, ops: &[GpuBackdropStackOp]) {
    for &op in ops.iter().rev() {
        match op {
            GpuBackdropStackOp::Clip(_) => renderer.end_layer(),
            GpuBackdropStackOp::Transform(_) => renderer.end_transformation(),
        }
    }
}

pub(crate) struct GpuBackdropFrame {
    origin_x: f32,
    origin_y: f32,
    log_w: f32,
    log_h: f32,
    phys_w: u32,
    phys_h: u32,
    scale: f32,
    is_srgb: bool,
    ctx: Option<Arc<GpuDeviceContext>>,
    default_font: Font,
    default_size: Pixels,
    clip_radii: ResolvedCorners,
    pre_glass_key: Option<u64>,
    single_pass: bool,
    promoted_to_main: bool,
    /// When `single_pass == true`, holds the saved main `iced_wgpu::Renderer` prior to flush,
    /// and holds the unused `group_r` after promotion to main!
    stashed_renderer: Option<iced_wgpu::Renderer>,
    flushed: Option<GpuPixelSource>,
    active_ops: Vec<GpuBackdropStackOp>,
    /// `offscreen_capture_depth` at the time this backdrop group was entered, so nested isolated
    /// backdrop groups inside an enclosing offscreen capture (e.g. `overflow-hidden` / `opacity`)
    /// still allow `mix-blend-*` and `backdrop-filter` within their own group.
    capture_depth: u32,
    /// True once `draw_gpu_with_mix_blend` has emitted a `BlendState::REPLACE` primitive into
    /// Layer 0 and pushed a post-replace layer (`start_layer(local_rect)`) so subsequent quads
    /// in the same backdrop group are never reordered before `BlendState::REPLACE` by `iced_wgpu`.
    has_post_replace_layer: bool,
}

/// RAII guard recording a clip layer pushed onto the active GPU backdrop renderer so
/// [`flush_active_gpu_backdrop`] and [`draw_gpu_with_mix_blend`] restore exact clip &
/// transformation stack depth after replacing prior layers.
pub struct GpuBackdropClipGuard {
    pushed: bool,
}

impl GpuBackdropClipGuard {
    #[inline]
    pub fn push(clip: Rectangle) -> Self {
        let pushed = crate::frame_context::FrameContext::with(|fc| {
            let cur_depth = fc.backend.wgpu.offscreen_capture_depth.get();
            if let Some(top) = fc.backend.wgpu.gpu_backdrop_stack.borrow_mut().last_mut()
                && cur_depth <= top.capture_depth
            {
                top.active_ops.push(GpuBackdropStackOp::Clip(clip));
                true
            } else {
                false
            }
        });
        Self { pushed }
    }
}

impl Drop for GpuBackdropClipGuard {
    #[inline]
    fn drop(&mut self) {
        if self.pushed {
            let _ = crate::frame_context::FrameContext::try_with(|fc| {
                if let Some(top) = fc.backend.wgpu.gpu_backdrop_stack.borrow_mut().last_mut() {
                    let _ = top.active_ops.pop();
                }
            });
        }
    }
}

/// RAII guard recording a transformation pushed onto the active GPU backdrop renderer so
/// [`flush_active_gpu_backdrop`] and [`draw_gpu_with_mix_blend`] keep `layer::Stack` balanced.
pub struct GpuBackdropTransformGuard {
    pushed: bool,
}

impl GpuBackdropTransformGuard {
    #[inline]
    pub fn push(tf: Transformation) -> Self {
        let pushed = crate::frame_context::FrameContext::with(|fc| {
            let cur_depth = fc.backend.wgpu.offscreen_capture_depth.get();
            if let Some(top) = fc.backend.wgpu.gpu_backdrop_stack.borrow_mut().last_mut()
                && cur_depth <= top.capture_depth
            {
                top.active_ops.push(GpuBackdropStackOp::Transform(tf));
                true
            } else {
                false
            }
        });
        Self { pushed }
    }
}

impl Drop for GpuBackdropTransformGuard {
    #[inline]
    fn drop(&mut self) {
        if self.pushed {
            let _ = crate::frame_context::FrameContext::try_with(|fc| {
                if let Some(top) = fc.backend.wgpu.gpu_backdrop_stack.borrow_mut().last_mut() {
                    let _ = top.active_ops.pop();
                }
            });
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn init_headless_wgpu_engine() -> Option<iced_wgpu::Engine> {
    let adapter = cached_adapter()?;
    let (device, queue) = iced::futures::executor::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("iss::gpu offscreen subtree fallback device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits {
                max_bind_groups: 2,
                ..wgpu::Limits::default()
            },
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            trace: wgpu::Trace::Off,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
        },
    ))
    .ok()?;

    let format = if iced_graphics::color::GAMMA_CORRECTION {
        wgpu::TextureFormat::Rgba8UnormSrgb
    } else {
        wgpu::TextureFormat::Rgba8Unorm
    };

    Some(iced_wgpu::Engine::new(
        adapter,
        device,
        queue,
        format,
        None,
        Shell::headless(),
    ))
}

#[cfg(target_arch = "wasm32")]
fn init_headless_wgpu_engine() -> Option<iced_wgpu::Engine> {
    let _ = cached_adapter();
    None
}

/// RAII guard owning an acquired offscreen `iced_wgpu::Renderer` bound strictly to its owning
/// [`GpuDeviceContext`] (or the Frame 0 headless fallback pool when `ctx` is `None`).
///
/// On `Drop` (normal exit OR panic unwind), returns the sub-renderer strictly to its own owning
/// `GpuDeviceContext` (or drops it outside all locks if the context was invalidated), eliminating
/// cross-device renderer mixing and TOCTOU epoch windows.
struct SubRendererGuard {
    ctx: Option<Arc<GpuDeviceContext>>,
    renderer: Option<iced_wgpu::Renderer>,
    font: Font,
    size: Pixels,
    is_srgb: bool,
}

impl SubRendererGuard {
    fn acquire(font: Font, size: Pixels) -> Option<Self> {
        if let Some((ctx, renderer)) = current_active_gpu_context()
            .and_then(|ctx| ctx.acquire_renderer(font, size).map(|r| (ctx, r)))
        {
            let is_srgb = ctx.is_srgb;
            return Some(Self {
                ctx: Some(ctx),
                renderer: Some(renderer),
                font,
                size,
                is_srgb,
            });
        }
        if crate::frame_context::FrameContext::with(|fc| fc.backend.wgpu.in_frame0_handshake.get()) {
            return None;
        }
        let renderer = FallbackSubtreeRendererPool::acquire_from_global(font, size)?;
        Some(Self {
            ctx: None,
            renderer: Some(renderer),
            font,
            size,
            is_srgb: iced_graphics::color::GAMMA_CORRECTION,
        })
    }

    #[inline]
    fn is_srgb(&self) -> bool {
        self.is_srgb
    }

    #[inline]
    fn is_live_gpu(&self) -> bool {
        self.ctx.is_some()
    }

    #[inline]
    fn ctx_clone(&self) -> Option<Arc<GpuDeviceContext>> {
        self.ctx.clone()
    }

    #[inline]
    fn renderer_mut(&mut self) -> &mut iced_wgpu::Renderer {
        self.renderer
            .as_mut()
            .expect("SubRendererGuard renderer present")
    }

    #[inline]
    fn take_renderer(&mut self) -> iced_wgpu::Renderer {
        self.renderer
            .take()
            .expect("SubRendererGuard renderer present")
    }

    #[inline]
    fn put_renderer(&mut self, renderer: iced_wgpu::Renderer) {
        self.renderer = Some(renderer);
    }

    fn present_or_screenshot(
        &mut self,
        phys_w: u32,
        phys_h: u32,
        scale: f32,
        fallback_kind: &AtomicU64,
    ) -> GpuPixelSource {
        let r = self
            .renderer
            .as_mut()
            .expect("SubRendererGuard renderer present");
        if let Some(ref ctx) = self.ctx
            && let Some(tex) = ctx.present_offscreen(r, phys_w, phys_h, scale) {
                return GpuPixelSource::GpuTexture(tex);
            }
        let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale);
        GpuPixelSource::cpu_rgba(Arc::from(fallback_screenshot(r, &vp, fallback_kind)))
    }
}

impl Drop for SubRendererGuard {
    fn drop(&mut self) {
        let Some(mut renderer) = self.renderer.take() else {
            return;
        };
        if let Some(ref ctx) = self.ctx {
            ctx.release_renderer(self.font, self.size, renderer);
        } else {
            renderer.reset(Rectangle::with_size(Size::ZERO));
            let overflow = subtree_pool()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .release(self.font, self.size, renderer);
            drop(overflow);
        }
    }
}

struct OffscreenCaptureDepthGuard;

impl OffscreenCaptureDepthGuard {
    #[inline]
    fn enter() -> Self {
        crate::frame_context::FrameContext::with(|fc| {
            let d = &fc.backend.wgpu.offscreen_capture_depth;
            d.set(d.get().saturating_add(1));
        });
        Self
    }
}

impl Drop for OffscreenCaptureDepthGuard {
    #[inline]
    fn drop(&mut self) {
        let _ = crate::frame_context::FrameContext::try_with(|fc| {
            let d = &fc.backend.wgpu.offscreen_capture_depth;
            d.set(d.get().saturating_sub(1));
        });
    }
}

/// RAII guard unwinding `active_ops` layers/transforms (and optional base translation) from an
/// `iced_wgpu::Renderer` on construction and guaranteeing balanced restoration on `Drop`
/// (normal exit, early return, or panic unwind), unless explicitly disarmed via [`Self::disarm`]
/// when transferring the stack onto a promoted renderer.
struct SuspendedClipsGuard<'a> {
    renderer: &'a mut iced_wgpu::Renderer,
    ops: Vec<GpuBackdropStackOp>,
    restore_translation: Option<(f32, f32)>,
    post_replace_layer: Option<Rectangle>,
    disarmed: bool,
}

impl<'a> SuspendedClipsGuard<'a> {
    fn suspend(
        renderer: &'a mut iced_wgpu::Renderer,
        ops: Vec<GpuBackdropStackOp>,
        restore_translation: Option<(f32, f32)>,
        post_replace_layer: Option<Rectangle>,
    ) -> Self {
        unwind_gpu_backdrop_ops(renderer, &ops);
        if restore_translation.is_some() {
            renderer.end_transformation();
        }
        if post_replace_layer.is_some() {
            renderer.end_layer();
        }
        Self {
            renderer,
            ops,
            restore_translation,
            post_replace_layer,
            disarmed: false,
        }
    }

    #[inline]
    fn renderer_mut(&mut self) -> &mut iced_wgpu::Renderer {
        self.renderer
    }

    /// Disarms automatic restoration on the original renderer and returns the suspended op list
    /// so the caller can restore those exact layers/transforms on a promoted or swapped renderer.
    #[inline]
    fn disarm(mut self) -> Vec<GpuBackdropStackOp> {
        self.disarmed = true;
        std::mem::take(&mut self.ops)
    }
}

impl Drop for SuspendedClipsGuard<'_> {
    fn drop(&mut self) {
        if self.disarmed {
            return;
        }
        if let Some(local_rect) = self.post_replace_layer {
            self.renderer.start_layer(local_rect);
        }
        if let Some((tx, ty)) = self.restore_translation {
            self.renderer
                .start_transformation(Transformation::translate(tx, ty));
        }
        replay_gpu_backdrop_ops(self.renderer, &self.ops);
    }
}

#[inline]
fn fallback_screenshot(
    renderer: &mut iced_wgpu::Renderer,
    vp: &Viewport,
    kind: &AtomicU64,
) -> Vec<u8> {
    let _scope = FallbackCaptureScope::enter();
    let t_ss = perf_timer_start();
    let rgba = renderer.screenshot(vp, Color::TRANSPARENT);
    record_screenshot(kind, perf_timer_elapsed_us(t_ss));
    rgba
}

/// Shared offscreen GPU subtree capture entrypoint for Milestones G3-G5.
pub struct GpuSubtreeCapture;

impl GpuSubtreeCapture {
    /// Effective physical HiDPI capture scale factor (`current_render_scale().clamp(1.0, 3.0)`).
    #[inline]
    pub fn effective_scale() -> f32 {
        let s = crate::effects::current_render_scale();
        if s.is_finite() {
            s.clamp(1.0, 3.0)
        } else {
            1.0
        }
    }

    /// Captures `draw_fn` rendered into logical box `(origin_x, origin_y, logical_w, logical_h)`
    /// at physical scale `scale` using a pooled offscreen `iced_wgpu::Renderer`.
    ///
    /// Uses zero-readback GPU-to-GPU `present()` into a pooled `wgpu::Texture` once the live
    /// device is active (ZERO `screenshot()`, ZERO `device.poll(Wait)`).
    #[allow(clippy::too_many_arguments)]
    pub fn capture_with_scale<Renderer>(
        renderer: &mut Renderer,
        origin_x: f32,
        origin_y: f32,
        logical_w: f32,
        logical_h: f32,
        scale: f32,
        child_viewport: Rectangle,
        draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
    ) -> Option<CapturedSubtree>
    where
        Renderer: iced::advanced::Renderer + 'static,
    {
        let pending_key = take_pending_cache_key();
        if !origin_x.is_finite()
            || !origin_y.is_finite()
            || !logical_w.is_finite()
            || !logical_h.is_finite()
            || logical_w <= 0.0
            || logical_h <= 0.0
        {
            return None;
        }
        let log_w = logical_w.max(1.0);
        let log_h = logical_h.max(1.0);
        let max_dim = MAX_TEXTURE_DIM as f32;
        let eff_scale = if scale.is_finite() {
            scale
                .min(max_dim / log_w)
                .min(max_dim / log_h)
                .clamp(0.05, 4.0)
        } else {
            1.0
        };
        let phys_w = (log_w * eff_scale).ceil().clamp(1.0, max_dim) as u32;
        let phys_h = (log_h * eff_scale).ceil().clamp(1.0, max_dim) as u32;

        let (default_font, default_size) = {
            let wgpu_r = downcast_wgpu_mut(renderer)?;
            (wgpu_r.default_font(), wgpu_r.default_size())
        };
        // If an outer GPU backdrop group is active (e.g. a card with BOTH `scale-*`/`opacity-*`
        // AND `backdrop-blur-*`), flush the outer backdrop BEFORE swapping to the offscreen
        // sub-renderer so descendant `backdrop-filter` nodes sample the live backdrop behind us.
        let need_backdrop_flush = crate::frame_context::FrameContext::with(|fc| {
            let cur_depth = fc.backend.wgpu.offscreen_capture_depth.get();
            fc.backend
                .wgpu
                .gpu_backdrop_stack
                .borrow()
                .last()
                .is_some_and(|top| cur_depth <= top.capture_depth)
        });
        if need_backdrop_flush {
            flush_active_gpu_backdrop(renderer);
        }
        let (active_ctx, _active_epoch, is_srgb) = current_live_gpu_epoch_and_srgb();
        let _gpu_scope = ActiveGpuScopeGuard::enter(active_ctx.clone());
        let full_cache_key = pending_key.map(|k| {
            let mut h = mix_cache_key(k, 0x5355_4254_5245_4501);
            h = mix_cache_key(h, u64::from(phys_w));
            h = mix_cache_key(h, u64::from(phys_h));
            h = mix_cache_key(h, u64::from(eff_scale.to_bits()));
            h = mix_cache_key(h, u64::from(is_srgb));
            h
        });
        if let Some(ck) = full_cache_key {
            let hit = active_ctx
                .as_ref()
                .and_then(|ctx| ctx.get_subtree_cache(ck))
                .or_else(|| {
                    fallback_cpu_subtree_cache()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .get(ck, 0)
                });
            if let Some(hit) = hit {
                PERF_CACHE_HITS.fetch_add(1, Ordering::Relaxed);
                return Some(hit);
            }
        }
        PERF_CACHE_MISSES.fetch_add(1, Ordering::Relaxed);

        let mut sub_guard = SubRendererGuard::acquire(default_font, default_size)?;
        let sub_is_srgb = sub_guard.is_srgb();
        sub_guard
            .renderer_mut()
            .reset(Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h)));
        let sub = sub_guard.take_renderer();

        struct SwapBack<'a, R: 'static> {
            renderer: &'a mut R,
            saved: Option<iced_wgpu::Renderer>,
            sub_guard: &'a mut SubRendererGuard,
        }
        impl<R: 'static> Drop for SwapBack<'_, R> {
            fn drop(&mut self) {
                if let (Some(wgpu_r), Some(mut orig)) =
                    (downcast_wgpu_mut(self.renderer), self.saved.take())
                {
                    std::mem::swap(wgpu_r, &mut orig);
                    self.sub_guard.put_renderer(orig);
                }
            }
        }
        impl<R: 'static> SwapBack<'_, R> {
            fn finish(mut self) {
                let mut orig = self.saved.take().expect("saved main wgpu renderer");
                let wgpu_r = downcast_wgpu_mut(self.renderer).expect("checked wgpu renderer");
                std::mem::swap(wgpu_r, &mut orig);
                self.sub_guard.put_renderer(orig);
            }
        }

        let main_saved = {
            let wgpu_r = downcast_wgpu_mut(renderer).expect("checked wgpu renderer");
            std::mem::replace(wgpu_r, sub)
        };
        let guard = SwapBack {
            renderer,
            saved: Some(main_saved),
            sub_guard: &mut sub_guard,
        };
        let _depth_guard = OffscreenCaptureDepthGuard::enter();
        guard
            .renderer
            .with_translation(Vector::new(-origin_x, -origin_y), |r| {
                draw_fn(r, &child_viewport);
            });
        drop(_depth_guard);
        guard.finish();

        let pixels = sub_guard.present_or_screenshot(
            phys_w,
            phys_h,
            eff_scale,
            &PERF_SCREENSHOT_SUBTREE,
        );
        let owner_ctx = sub_guard.ctx_clone();
        drop(sub_guard);

        let captured = CapturedSubtree {
            pixels,
            phys_w,
            phys_h,
            scale: eff_scale,
            is_srgb: sub_is_srgb,
        };
        if let Some(ck) = full_cache_key {
            match owner_ctx.as_ref() {
                Some(ctx) => ctx.insert_subtree_cache(ck, captured.clone()),
                None => {
                    let evicted = fallback_cpu_subtree_cache()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .insert(ck, captured.clone());
                    drop(evicted);
                }
            }
        }
        Some(captured)
    }
}

/// Returns `true` when a GPU backdrop capture group is active on the current thread.
#[inline]
pub fn has_active_gpu_backdrop() -> bool {
    crate::frame_context::FrameContext::with(|fc| !fc.backend.wgpu.gpu_backdrop_stack.borrow().is_empty())
}

/// Flushes the currently accumulated GPU backdrop group into a cached GPU texture (or CPU fallback
/// on Frame 0) for `mix-blend-mode` (G4) and `backdrop-filter` (G5).
pub fn flush_active_gpu_backdrop<Renderer: 'static>(renderer: &mut Renderer) -> bool {
    flush_active_gpu_backdrop_for_cover(renderer, None)
}

/// Like [`flush_active_gpu_backdrop`], optionally skipping the pre-glass unblurred blit onto
/// `main_renderer` when an opaque blurred `backdrop-filter` (`cover_bounds`) replaces 100% of
/// the active backdrop rect (preserving blurred rounded-corner alpha over the outer background).
pub fn flush_active_gpu_backdrop_for_cover<Renderer: 'static>(
    renderer: &mut Renderer,
    cover_bounds: Option<Rectangle>,
) -> bool {
    let can_flush = crate::frame_context::FrameContext::with(|fc| {
        let cur_depth = fc.backend.wgpu.offscreen_capture_depth.get();
        fc.backend
            .wgpu
            .gpu_backdrop_stack
            .borrow()
            .last()
            .is_some_and(|top| cur_depth <= top.capture_depth)
    });
    if !can_flush {
        return false;
    }
    let Some(wgpu_r) = downcast_wgpu_mut(renderer) else {
        return false;
    };
    let meta = crate::frame_context::FrameContext::with(|fc| {
        fc.backend.wgpu.gpu_backdrop_stack.borrow().last().map(|f| {
            (
                f.origin_x,
                f.origin_y,
                f.log_w,
                f.log_h,
                f.phys_w,
                f.phys_h,
                f.scale,
                f.is_srgb,
                f.ctx.clone(),
                f.clip_radii,
                f.pre_glass_key,
                f.single_pass,
                f.promoted_to_main,
                f.flushed.is_some(),
                f.active_ops.clone(),
                f.has_post_replace_layer,
            )
        })
    });
    let Some((
        ox,
        oy,
        log_w,
        log_h,
        phys_w,
        phys_h,
        scale,
        is_srgb,
        frame_ctx,
        clip_radii,
        pre_glass_key,
        single_pass,
        promoted_to_main,
        already_flushed,
        active_ops,
        has_post_replace_layer,
    )) = meta
    else {
        return false;
    };

    // Already promoted to main renderer in a previous sibling flush inside the same group.
    if promoted_to_main && already_flushed {
        return true;
    }

    let uses_live_gpu = frame_ctx.is_some();
    let cached_hit = pre_glass_key.and_then(|pk| {
        frame_ctx
            .as_ref()
            .and_then(|c| c.get_pre_glass_cache(pk))
            .or_else(|| {
                fallback_cpu_pre_glass_cache()
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get(pk, 0)
            })
    });

    // Unwind `active_ops` + translation (+ post-replace layer if any) via RAII guard so every
    // clip/transform is guaranteed to be restored on normal exit, early return, or panic unwind.
    let local_rect = Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h));
    let mut suspended = SuspendedClipsGuard::suspend(
        wgpu_r,
        active_ops,
        Some((-ox, -oy)),
        has_post_replace_layer.then_some(local_rect),
    );

    let flushed = if let Some(hit) = cached_hit {
        PERF_CACHE_HITS.fetch_add(1, Ordering::Relaxed);
        hit.pixels
    } else {
        let px = if let Some(ref ctx) = frame_ctx {
            match ctx.present_offscreen(suspended.renderer_mut(), phys_w, phys_h, scale) {
                Some(tex) => GpuPixelSource::GpuTexture(tex),
                None => {
                    let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale);
                    GpuPixelSource::cpu_rgba(Arc::from(fallback_screenshot(
                        suspended.renderer_mut(),
                        &vp,
                        &PERF_SCREENSHOT_BACKDROP_FLUSH,
                    )))
                }
            }
        } else {
            let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale);
            GpuPixelSource::cpu_rgba(Arc::from(fallback_screenshot(
                suspended.renderer_mut(),
                &vp,
                &PERF_SCREENSHOT_BACKDROP_FLUSH,
            )))
        };
        if let Some(pk) = pre_glass_key {
            let entry = CapturedSubtree {
                pixels: px.clone(),
                phys_w,
                phys_h,
                scale,
                is_srgb,
            };
            match frame_ctx.as_ref() {
                Some(ctx) => ctx.insert_pre_glass_cache(pk, entry),
                None => {
                    let evicted = fallback_cpu_pre_glass_cache()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .insert(pk, entry);
                    drop(evicted);
                }
            }
        }
        px
    };

    let full_cover = cover_bounds.is_some_and(|cb| {
        cb.x <= ox + 0.5
            && cb.y <= oy + 0.5
            && (cb.x + cb.width) >= (ox + log_w) - 0.5
            && (cb.y + cb.height) >= (oy + log_h) - 0.5
    });

    if single_pass
        && uses_live_gpu
        && !full_cover
        && crate::frame_context::FrameContext::with(|fc| {
            fc.backend.wgpu.offscreen_capture_depth.get() == 0
        })
    {
        // Promote directly back to `main_renderer`! Blit the rounded-clipped backdrop onto
        // `main_renderer`, then re-push `active_clips` so `draw_backdrop_filter` and foreground
        // text draw directly onto `main_renderer` with ZERO 2nd offscreen `present()`!
        let main_r = crate::frame_context::FrameContext::with(|fc| {
            fc.backend
                .wgpu
                .gpu_backdrop_stack
                .borrow_mut()
                .last_mut()
                .and_then(|top| top.stashed_renderer.take())
        });
        if let Some(main_r) = main_r {
            let ops = suspended.disarm();
            let group_r = std::mem::replace(wgpu_r, main_r);
            crate::frame_context::FrameContext::with(|fc| {
                if let Some(top) = fc.backend.wgpu.gpu_backdrop_stack.borrow_mut().last_mut() {
                    top.stashed_renderer = Some(group_r);
                    top.promoted_to_main = true;
                    top.flushed = Some(flushed.clone());
                }
            });
            let dst_rect = Rectangle {
                x: ox,
                y: oy,
                width: log_w,
                height: log_h,
            };
            draw_gpu_blit_captured(
                renderer,
                dst_rect,
                flushed,
                phys_w,
                phys_h,
                clip_radii,
                1.0,
                true,
                is_srgb,
            );
            if let Some(main_wgpu) = downcast_wgpu_mut(renderer) {
                replay_gpu_backdrop_ops(main_wgpu, &ops);
            }
            return true;
        }
    }

    if full_cover {
        // The opaque blurred `backdrop-filter` covers 100% of this backdrop group: reset the
        // offscreen group renderer after capturing `flushed` so blurred rounded-corner alpha is
        // preserved cleanly instead of blending over the unblurred backdrop underneath.
        suspended
            .renderer_mut()
            .reset(Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h)));
        suspended.post_replace_layer = None;
        crate::frame_context::FrameContext::with(|fc| {
            if let Some(top) = fc.backend.wgpu.gpu_backdrop_stack.borrow_mut().last_mut() {
                top.has_post_replace_layer = false;
            }
        });
    } else {
        // 2-pass `!full_cover` path: `present_offscreen()` / `screenshot()` mutates
        // `group_r.layers` in place via `layers.merge()` + `trim()`. Reset `group_r`, seed Layer 0
        // with the exact captured `flushed` backdrop texture, and open a clean post-replace layer
        // so pre-glass surfaces are never double-rendered and `OrderedFilterChain` strictly
        // composites above `flushed` (matching `draw_gpu_with_mix_blend`).
        suspended.renderer_mut().reset(local_rect);
        draw_gpu_blit_captured(
            suspended.renderer_mut(),
            local_rect,
            flushed.clone(),
            phys_w,
            phys_h,
            ResolvedCorners::ZERO,
            1.0,
            true,
            is_srgb,
        );
        suspended.post_replace_layer = Some(local_rect);
        crate::frame_context::FrameContext::with(|fc| {
            if let Some(top) = fc.backend.wgpu.gpu_backdrop_stack.borrow_mut().last_mut() {
                top.has_post_replace_layer = true;
            }
        });
    }
    // `suspended` drops here and restores `Transformation::translate(-ox, -oy)` + every clip layer.
    drop(suspended);
    crate::frame_context::FrameContext::with(|fc| {
        if let Some(top) = fc.backend.wgpu.gpu_backdrop_stack.borrow_mut().last_mut() {
            top.flushed = Some(flushed);
        }
    });
    true
}

/// Returns the latest flushed GPU backdrop snapshot if a GPU backdrop group is active.
pub fn current_gpu_backdrop_snapshot() -> Option<GpuBackdropSnapshot> {
    crate::frame_context::FrameContext::with(|fc| {
        let stack = fc.backend.wgpu.gpu_backdrop_stack.borrow();
        let top = stack.last()?;
        let pixels = top.flushed.clone()?;
        Some(GpuBackdropSnapshot {
            pixels,
            origin_x: top.origin_x,
            origin_y: top.origin_y,
            log_w: top.log_w,
            log_h: top.log_h,
            phys_w: top.phys_w,
            phys_h: top.phys_h,
            scale: top.scale,
            is_srgb: top.is_srgb,
            clip_radii: top.clip_radii,
        })
    })
}

/// Returns `true` when the active GPU backdrop group carries a non-zero rounded clip.
#[inline]
pub fn active_gpu_backdrop_clip_radii() -> Option<(Rectangle, ResolvedCorners)> {
    crate::frame_context::FrameContext::with(|fc| {
        let stack = fc.backend.wgpu.gpu_backdrop_stack.borrow();
        let top = stack.last()?;
        if top.clip_radii.is_zero() {
            return None;
        }
        Some((
            Rectangle {
                x: top.origin_x,
                y: top.origin_y,
                width: top.log_w,
                height: top.log_h,
            },
            top.clip_radii,
        ))
    })
}

/// Clears the transient per-overlay-draw GPU backdrop snapshot for the active engine context
/// (called automatically on `OverlayDrawGuard::drop` so zero GPU/CPU backdrop bytes linger).
#[inline]
pub fn clear_overlay_gpu_backdrop_cache() {
    if let Some(ctx) = current_active_gpu_context() {
        ctx.clear_overlay_backdrop();
    }
    let prev = fallback_overlay_backdrop_cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    drop(prev);
}

/// Clears the transient per-overlay-draw GPU backdrop snapshot for the exact engine context
/// identified by `epoch` (preventing multi-window same-thread VRAM leaks when
/// `current_active_gpu_context()` returns `None`), falling back to
/// [`clear_overlay_gpu_backdrop_cache`] only when `epoch == 0`.
#[inline]
pub(crate) fn clear_overlay_gpu_backdrop_cache_for_epoch(epoch: u64) {
    if epoch == 0 {
        clear_overlay_gpu_backdrop_cache();
        return;
    }
    if let Some(ctx) = lookup_gpu_device_context_by_epoch(epoch) {
        ctx.clear_overlay_backdrop();
    }
}

/// Lazily snapshots the live `iced_wgpu::Renderer`'s already-recorded base-scene layers for
/// cross-overlay `backdrop-blur-*` (UI SDK Gap 8), caching the snapshot for the duration of
/// the active `ScopedOverlay::draw` pass so multiple glass cards in one overlay share 1 capture.
///
/// When `confirmed_device_epoch` resolves to a live `Arc<GpuDeviceContext>` (proven via
/// `IssBackdropHost`'s `DeviceHandshake` on Frame 0), renders directly GPU-to-GPU via
/// `ctx.present_offscreen(...)` with ZERO TOCTOU window and ZERO `screenshot()` readback.
pub fn capture_or_reuse_overlay_gpu_backdrop<Renderer: 'static>(
    renderer: &mut Renderer,
    needed_bounds: Rectangle,
    overlay_bounds: Rectangle,
) -> Option<GpuBackdropSnapshot> {
    let union = if overlay_bounds.width > 0.0 && overlay_bounds.height > 0.0 {
        needed_bounds.union(&overlay_bounds)
    } else {
        needed_bounds
    };
    let req_w = (union.x + union.width).ceil().max(1.0);
    let req_h = (union.y + union.height).ceil().max(1.0);
    if !req_w.is_finite() || !req_h.is_finite() {
        return None;
    }
    let base_sig =
        crate::frame_context::FrameContext::with(|fc| fc.backend.wgpu.current_overlay_base_sig.get());
    let confirmed_epoch = crate::effects::current_overlay_confirmed_device_epoch();
    let confirmed_ctx = lookup_gpu_device_context_by_epoch(confirmed_epoch);
    if let Some(ref ctx) = confirmed_ctx {
        if let Some(existing) = ctx.get_overlay_backdrop(base_sig, union) {
            return Some(existing);
        }
    } else if let Some(existing) = {
        let guard = fallback_overlay_backdrop_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        guard.as_ref().and_then(|(cached_sig, snap)| {
            if *cached_sig == base_sig
                && snap.origin_x <= union.x + 0.5
                && snap.origin_y <= union.y + 0.5
                && (snap.origin_x + snap.log_w) + 0.5 >= (union.x + union.width)
                && (snap.origin_y + snap.log_h) + 0.5 >= (union.y + union.height)
                && !snap.pixels.is_gpu()
            {
                Some(snap.clone())
            } else {
                None
            }
        })
    } {
        return Some(existing);
    }

    let wgpu_r = downcast_wgpu_mut(renderer)?;
    let max_dim = MAX_TEXTURE_DIM as f32;
    let eff_scale = GpuSubtreeCapture::effective_scale()
        .min(max_dim / req_w)
        .min(max_dim / req_h)
        .clamp(0.05, 4.0);
    let phys_w = (req_w * eff_scale).ceil().clamp(1.0, max_dim) as u32;
    let phys_h = (req_h * eff_scale).ceil().clamp(1.0, max_dim) as u32;

    let snap = match confirmed_ctx
        .as_ref()
        .and_then(|ctx| {
            ctx.present_offscreen(wgpu_r, phys_w, phys_h, eff_scale)
                .map(|tex| (ctx, tex))
        }) {
        Some((ctx, full_tex)) => {
            let srgb = full_tex.is_srgb();
            // `iced_graphics::Viewport::with_physical_size` always anchors `present()` at `(0, 0)`.
            // Crop the persistent cached snapshot tightly to `union` via GPU-only
            // `copy_texture_to_texture` and immediately release the full-window render target so
            // small modals/popovers only pin `(union.width, union.height)` of VRAM across frames.
            let crop_x_px = ((union.x.max(0.0) * eff_scale).floor() as u32)
                .min(phys_w.saturating_sub(1));
            let crop_y_px = ((union.y.max(0.0) * eff_scale).floor() as u32)
                .min(phys_h.saturating_sub(1));
            let crop_x1_px = (((union.x + union.width).max(0.0) * eff_scale).ceil() as u32)
                .clamp(crop_x_px.saturating_add(1), phys_w);
            let crop_y1_px = (((union.y + union.height).max(0.0) * eff_scale).ceil() as u32)
                .clamp(crop_y_px.saturating_add(1), phys_h);
            let crop_phys_w = crop_x1_px.saturating_sub(crop_x_px).max(1);
            let crop_phys_h = crop_y1_px.saturating_sub(crop_y_px).max(1);
            let crop_bucket_area =
                (bucket_dim(crop_phys_w) as u64) * (bucket_dim(crop_phys_h) as u64);
            let full_bucket_area = (full_tex.bucket_w() as u64) * (full_tex.bucket_h() as u64);

            if (crop_x_px > 0 || crop_y_px > 0) && crop_bucket_area < full_bucket_area {
                if let Some(crop_tex) = ctx.acquire_texture(crop_phys_w, crop_phys_h) {
                    let mut encoder =
                        ctx.device
                            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                                label: Some("iss::gpu overlay backdrop tight crop encoder"),
                            });
                    {
                        let _clear_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("iss::gpu overlay backdrop tight crop clear"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &crop_tex.slot.view,
                                depth_slice: None,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                    store: wgpu::StoreOp::Store,
                                },
                            })],
                            depth_stencil_attachment: None,
                            timestamp_writes: None,
                            occlusion_query_set: None,
                        });
                    }
                    encoder.copy_texture_to_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &full_tex.slot.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d {
                                x: crop_x_px,
                                y: crop_y_px,
                                z: 0,
                            },
                            aspect: wgpu::TextureAspect::All,
                        },
                        wgpu::TexelCopyTextureInfo {
                            texture: &crop_tex.slot.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        wgpu::Extent3d {
                            width: crop_phys_w,
                            height: crop_phys_h,
                            depth_or_array_layers: 1,
                        },
                    );
                    ctx.queue.submit([encoder.finish()]);
                    drop(full_tex);
                    let inv_s = 1.0 / eff_scale;
                    GpuBackdropSnapshot {
                        pixels: GpuPixelSource::GpuTexture(crop_tex),
                        origin_x: (crop_x_px as f32) * inv_s,
                        origin_y: (crop_y_px as f32) * inv_s,
                        log_w: (crop_phys_w as f32) * inv_s,
                        log_h: (crop_phys_h as f32) * inv_s,
                        phys_w: crop_phys_w,
                        phys_h: crop_phys_h,
                        scale: eff_scale,
                        is_srgb: srgb,
                        clip_radii: ResolvedCorners::ZERO,
                    }
                } else {
                    GpuBackdropSnapshot {
                        pixels: GpuPixelSource::GpuTexture(full_tex),
                        origin_x: 0.0,
                        origin_y: 0.0,
                        log_w: req_w,
                        log_h: req_h,
                        phys_w,
                        phys_h,
                        scale: eff_scale,
                        is_srgb: srgb,
                        clip_radii: ResolvedCorners::ZERO,
                    }
                }
            } else {
                GpuBackdropSnapshot {
                    pixels: GpuPixelSource::GpuTexture(full_tex),
                    origin_x: 0.0,
                    origin_y: 0.0,
                    log_w: req_w,
                    log_h: req_h,
                    phys_w,
                    phys_h,
                    scale: eff_scale,
                    is_srgb: srgb,
                    clip_radii: ResolvedCorners::ZERO,
                }
            }
        }
        None => {
            let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), eff_scale);
            let t_ss = perf_timer_start();
            let rgba: Arc<[u8]> = Arc::from(wgpu_r.screenshot(&vp, Color::TRANSPARENT));
            record_screenshot(&PERF_SCREENSHOT_OVERLAY, perf_timer_elapsed_us(t_ss));
            GpuBackdropSnapshot {
                pixels: GpuPixelSource::cpu_rgba(rgba),
                origin_x: 0.0,
                origin_y: 0.0,
                log_w: req_w,
                log_h: req_h,
                phys_w,
                phys_h,
                scale: eff_scale,
                is_srgb: iced_graphics::color::GAMMA_CORRECTION,
                clip_radii: ResolvedCorners::ZERO,
            }
        }
    };
    if let Some(ref ctx) = confirmed_ctx {
        ctx.set_overlay_backdrop(base_sig, snap.clone());
    } else {
        let prev = fallback_overlay_backdrop_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .replace((base_sig, snap.clone()));
        drop(prev);
    }
    Some(snap)
}

/// Runs a GPU backdrop capture group over `bounds` (with optional SDF rounded-rect clip) for
/// `mix-blend-mode` (G4), `isolation: isolate`, and `backdrop-filter` (G5).
pub fn run_gpu_backdrop_group_clipped<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    clip_radii: Option<ResolvedCorners>,
    viewport: &Rectangle,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: iced::advanced::Renderer + 'static,
{
    let pending_key = take_pending_cache_key();
    let (pre_glass_raw_key, single_pass_hint) = take_pending_pre_glass_hint();
    let (default_font, default_size) = {
        let Some(wgpu_r) = downcast_wgpu_mut(renderer) else {
            return false;
        };
        (wgpu_r.default_font(), wgpu_r.default_size())
    };
    if !bounds.x.is_finite()
        || !bounds.y.is_finite()
        || !bounds.width.is_finite()
        || !bounds.height.is_finite()
        || !viewport.x.is_finite()
        || !viewport.y.is_finite()
        || !viewport.width.is_finite()
        || !viewport.height.is_finite()
    {
        return true;
    }

    let vp_x0 = viewport.x.floor();
    let vp_y0 = viewport.y.floor();
    let vp_w = ((viewport.x + viewport.width).ceil() - vp_x0).clamp(0.0, 16_384.0) as u32;
    let vp_h = ((viewport.y + viewport.height).ceil() - vp_y0).clamp(0.0, 16_384.0) as u32;
    let Some(clamped_rel) = crate::effects::PixelRect::from_f32_clamped(
        bounds.x - vp_x0,
        bounds.y - vp_y0,
        bounds.width,
        bounds.height,
        vp_w,
        vp_h,
    ) else {
        return true;
    };
    let ox = vp_x0 + clamped_rel.x0() as f32;
    let oy = vp_y0 + clamped_rel.y0() as f32;
    let log_w = clamped_rel.width() as f32;
    let log_h = clamped_rel.height() as f32;

    let max_dim = MAX_TEXTURE_DIM as f32;
    let eff_scale = GpuSubtreeCapture::effective_scale()
        .min(max_dim / log_w)
        .min(max_dim / log_h)
        .clamp(0.05, 4.0);
    let phys_w = (log_w * eff_scale).ceil().clamp(1.0, max_dim) as u32;
    let phys_h = (log_h * eff_scale).ceil().clamp(1.0, max_dim) as u32;
    let (active_ctx, _active_epoch, is_srgb) = current_live_gpu_epoch_and_srgb();
    let _gpu_scope = ActiveGpuScopeGuard::enter(active_ctx.clone());
    let dst_rect = Rectangle {
        x: ox,
        y: oy,
        width: log_w,
        height: log_h,
    };
    let full_cache_key = if !has_active_gpu_backdrop() {
        pending_key.map(|k| {
            let mut h = mix_cache_key(k, 0x4241_434B_4452_4F50);
            h = mix_cache_key(h, u64::from(phys_w));
            h = mix_cache_key(h, u64::from(phys_h));
            h = mix_cache_key(h, u64::from(eff_scale.to_bits()));
            h = mix_cache_key(h, u64::from(is_srgb));
            h = mix_cache_key(h, u64::from((bounds.x - ox).to_bits()));
            h = mix_cache_key(h, u64::from((bounds.y - oy).to_bits()));
            h
        })
    } else {
        None
    };
    if let Some(ck) = full_cache_key {
        let hit = active_ctx
            .as_ref()
            .and_then(|ctx| ctx.get_subtree_cache(ck))
            .or_else(|| {
                fallback_cpu_subtree_cache()
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get(ck, 0)
            });
        if let Some(hit) = hit {
            PERF_CACHE_HITS.fetch_add(1, Ordering::Relaxed);
            draw_gpu_blit_captured(
                renderer,
                dst_rect,
                hit.pixels,
                phys_w,
                phys_h,
                clip_radii.unwrap_or(ResolvedCorners::ZERO),
                1.0,
                true,
                hit.is_srgb,
            );
            return true;
        }
    }
    PERF_CACHE_MISSES.fetch_add(1, Ordering::Relaxed);

    let Some(mut group_guard) = SubRendererGuard::acquire(default_font, default_size) else {
        return false;
    };
    let sub_is_srgb = group_guard.is_srgb();
    let uses_live_gpu = group_guard.is_live_gpu();
    let group_ctx = group_guard.ctx_clone();
    group_guard
        .renderer_mut()
        .reset(Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h)));
    group_guard
        .renderer_mut()
        .start_transformation(Transformation::translate(-ox, -oy));
    let group_r = group_guard.take_renderer();

    let use_single_pass = single_pass_hint && uses_live_gpu && !has_active_gpu_backdrop();
    let pre_glass_key = pre_glass_raw_key.map(|k| {
        let mut h = mix_cache_key(k, 0x5052_4547_4C41_5353);
        h = mix_cache_key(h, u64::from(phys_w));
        h = mix_cache_key(h, u64::from(phys_h));
        h = mix_cache_key(h, u64::from(eff_scale.to_bits()));
        h = mix_cache_key(h, u64::from(sub_is_srgb));
        h = mix_cache_key(h, u64::from((bounds.x - ox).to_bits()));
        h = mix_cache_key(h, u64::from((bounds.y - oy).to_bits()));
        h
    });

    struct BackdropGuard<'a, R: 'static> {
        renderer: &'a mut R,
        saved: Option<iced_wgpu::Renderer>,
        use_single_pass: bool,
        finished: bool,
        sub_guard: &'a mut SubRendererGuard,
    }
    impl<R: 'static> Drop for BackdropGuard<'_, R> {
        fn drop(&mut self) {
            if self.finished {
                return;
            }
            let popped = crate::frame_context::FrameContext::try_with(|fc| {
                fc.backend.wgpu.gpu_backdrop_stack.borrow_mut().pop()
            })
            .ok()
            .flatten();
            if let Some(frame) = popped
                && self.use_single_pass {
                    // If `flush_active_gpu_backdrop` did NOT promote yet (e.g. panic or no glass),
                    // `frame.stashed_renderer` holds the main renderer and must be swapped back.
                    if !frame.promoted_to_main {
                        if let (Some(wgpu_r), Some(mut orig)) =
                            (downcast_wgpu_mut(self.renderer), frame.stashed_renderer)
                        {
                            std::mem::swap(wgpu_r, &mut orig);
                            self.sub_guard.put_renderer(orig);
                        }
                    } else if let Some(unused_group) = frame.stashed_renderer {
                        self.sub_guard.put_renderer(unused_group);
                    }
                    return;
                }
            if let (Some(wgpu_r), Some(mut orig)) =
                (downcast_wgpu_mut(self.renderer), self.saved.take())
            {
                std::mem::swap(wgpu_r, &mut orig);
                self.sub_guard.put_renderer(orig);
            }
        }
    }
    impl<R: 'static> BackdropGuard<'_, R> {
        fn finish(mut self) -> (bool, bool) {
            self.finished = true;
            let popped = crate::frame_context::FrameContext::try_with(|fc| {
                fc.backend.wgpu.gpu_backdrop_stack.borrow_mut().pop()
            })
            .ok()
            .flatten();
            let has_post_replace = popped.as_ref().is_some_and(|f| f.has_post_replace_layer);
            if self.use_single_pass
                && let Some(mut frame) = popped {
                    if frame.promoted_to_main {
                        let unused_group = frame
                            .stashed_renderer
                            .take()
                            .expect("stashed group renderer");
                        self.sub_guard.put_renderer(unused_group);
                        return (true, false);
                    }
                    let mut orig = frame
                        .stashed_renderer
                        .take()
                        .expect("stashed main renderer");
                    let wgpu_r = downcast_wgpu_mut(self.renderer).expect("checked wgpu renderer");
                    std::mem::swap(wgpu_r, &mut orig);
                    self.sub_guard.put_renderer(orig);
                    return (false, has_post_replace);
                }
            let mut orig = self.saved.take().expect("saved main wgpu renderer");
            let wgpu_r = downcast_wgpu_mut(self.renderer).expect("checked wgpu renderer");
            std::mem::swap(wgpu_r, &mut orig);
            self.sub_guard.put_renderer(orig);
            (false, has_post_replace)
        }
    }

    let main_saved = {
        let wgpu_r = downcast_wgpu_mut(renderer).expect("checked wgpu renderer");
        std::mem::replace(wgpu_r, group_r)
    };
    let (frame_stash, guard_saved) = if use_single_pass {
        (Some(main_saved), None)
    } else {
        (None, Some(main_saved))
    };

    crate::frame_context::FrameContext::with(|fc| {
        let capture_depth = fc.backend.wgpu.offscreen_capture_depth.get();
        fc.backend.wgpu.gpu_backdrop_stack.borrow_mut().push(GpuBackdropFrame {
            origin_x: ox,
            origin_y: oy,
            log_w,
            log_h,
            phys_w,
            phys_h,
            scale: eff_scale,
            is_srgb: sub_is_srgb,
            ctx: group_ctx.clone(),
            default_font,
            default_size,
            clip_radii: clip_radii.unwrap_or(ResolvedCorners::ZERO),
            pre_glass_key,
            single_pass: use_single_pass,
            promoted_to_main: false,
            stashed_renderer: frame_stash,
            flushed: None,
            active_ops: Vec::new(),
            capture_depth,
            has_post_replace_layer: false,
        });
    });

    let guard = BackdropGuard {
        renderer,
        saved: guard_saved,
        use_single_pass,
        finished: false,
        sub_guard: &mut group_guard,
    };

    draw_fn(guard.renderer, viewport);

    let (promoted, has_post_replace) = guard.finish();
    if promoted {
        drop(group_guard);
        return true;
    }
    group_guard.renderer_mut().end_transformation();
    if has_post_replace {
        group_guard.renderer_mut().end_layer();
    }
    let final_pixels = group_guard.present_or_screenshot(
        phys_w,
        phys_h,
        eff_scale,
        &PERF_SCREENSHOT_BACKDROP_FINAL,
    );
    drop(group_guard);

    if let Some(ck) = full_cache_key {
        let entry = CapturedSubtree {
            pixels: final_pixels.clone(),
            phys_w,
            phys_h,
            scale: eff_scale,
            is_srgb: sub_is_srgb,
        };
        match group_ctx.as_ref() {
            Some(ctx) => ctx.insert_subtree_cache(ck, entry),
            None => {
                let evicted = fallback_cpu_subtree_cache()
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(ck, entry);
                drop(evicted);
            }
        }
    }

    draw_gpu_blit_captured(
        renderer,
        dst_rect,
        final_pixels,
        phys_w,
        phys_h,
        clip_radii.unwrap_or(ResolvedCorners::ZERO),
        1.0,
        true,
        sub_is_srgb,
    );
    true
}

/// Captures the active GPU backdrop and the blended child subtree, then composites them via
/// single-pass `MIX_BLEND_WGSL` across all 18 W3C `mix-blend-mode`s directly on the GPU.
pub fn draw_gpu_with_mix_blend<Renderer>(
    renderer: &mut Renderer,
    mode: MixBlendMode,
    viewport: &Rectangle,
    draw_fn: impl FnOnce(&mut Renderer, &Rectangle),
) -> bool
where
    Renderer: iced::advanced::Renderer + 'static,
{
    if downcast_wgpu_mut(renderer).is_none() {
        return false;
    }
    let meta = crate::frame_context::FrameContext::with(|fc| {
        fc.backend.wgpu.gpu_backdrop_stack.borrow().last().map(|f| {
            (
                f.origin_x,
                f.origin_y,
                f.log_w,
                f.log_h,
                f.phys_w,
                f.phys_h,
                f.scale,
                f.is_srgb,
                f.ctx.clone(),
                f.default_font,
                f.default_size,
                f.promoted_to_main,
                f.active_ops.clone(),
                f.capture_depth,
                f.has_post_replace_layer,
            )
        })
    });
    let Some((
        ox,
        oy,
        log_w,
        log_h,
        phys_w,
        phys_h,
        scale,
        is_srgb,
        backdrop_ctx,
        default_font,
        default_size,
        promoted_to_main,
        active_ops,
        frame_capture_depth,
        has_post_replace_layer,
    )) = meta
    else {
        return false;
    };

    // Defensive guard: never swap/reset `main_renderer` if the active backdrop group has already
    // been promoted to main, or while capturing an offscreen subtree started INSIDE this group.
    if promoted_to_main
        || crate::frame_context::FrameContext::with(|fc| {
            fc.backend.wgpu.offscreen_capture_depth.get() > frame_capture_depth
        })
    {
        return false;
    }

    let _gpu_scope = ActiveGpuScopeGuard::enter(backdrop_ctx.clone());
    let Some(mut elem_guard) = SubRendererGuard::acquire(default_font, default_size) else {
        return false;
    };
    elem_guard
        .renderer_mut()
        .reset(Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h)));
    elem_guard
        .renderer_mut()
        .start_transformation(Transformation::translate(-ox, -oy));
    let mut elem_r = elem_guard.take_renderer();

    struct BlendSwapGuard<'a, R: 'static> {
        renderer: &'a mut R,
        saved: Option<iced_wgpu::Renderer>,
        ox: f32,
        oy: f32,
        post_replace_rect: Option<Rectangle>,
        active_ops: Vec<GpuBackdropStackOp>,
        elem_guard: &'a mut SubRendererGuard,
    }
    impl<R: 'static> Drop for BlendSwapGuard<'_, R> {
        fn drop(&mut self) {
            if let (Some(wgpu_r), Some(mut orig)) =
                (downcast_wgpu_mut(self.renderer), self.saved.take())
            {
                if let Some(rect) = self.post_replace_rect {
                    orig.start_layer(rect);
                }
                orig.start_transformation(Transformation::translate(-self.ox, -self.oy));
                replay_gpu_backdrop_ops(&mut orig, &self.active_ops);
                std::mem::swap(wgpu_r, &mut orig);
                if !std::thread::panicking() {
                    unwind_gpu_backdrop_ops(&mut orig, &self.active_ops);
                    orig.end_transformation();
                }
                self.elem_guard.put_renderer(orig);
            }
        }
    }
    impl<R: 'static> BlendSwapGuard<'_, R> {
        fn finish(mut self) -> Vec<GpuBackdropStackOp> {
            let mut orig = self.saved.take().expect("saved prior wgpu renderer");
            let wgpu_r = downcast_wgpu_mut(self.renderer).expect("checked wgpu renderer");
            std::mem::swap(wgpu_r, &mut orig);
            self.elem_guard.put_renderer(orig);
            std::mem::take(&mut self.active_ops)
        }
    }

    // Suspend `active_ops` + translation (+ post-replace layer if any) on the active group
    // renderer while capturing `dst_pixels`, BEFORE swapping in `elem_r`.
    let local_rect = Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h));
    let (dst_pixels, saved_ops) = {
        let wgpu_r = downcast_wgpu_mut(renderer).expect("checked wgpu renderer");
        let mut suspended_prior = SuspendedClipsGuard::suspend(
            wgpu_r,
            active_ops,
            Some((-ox, -oy)),
            has_post_replace_layer.then_some(local_rect),
        );
        let dst_pixels = if let Some(ref ctx) = backdrop_ctx {
            match ctx.present_offscreen(suspended_prior.renderer_mut(), phys_w, phys_h, scale) {
                Some(tex) => GpuPixelSource::GpuTexture(tex),
                None => {
                    let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale);
                    GpuPixelSource::cpu_rgba(Arc::from(fallback_screenshot(
                        suspended_prior.renderer_mut(),
                        &vp,
                        &PERF_SCREENSHOT_MIX_BLEND,
                    )))
                }
            }
        } else {
            let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale);
            GpuPixelSource::cpu_rgba(Arc::from(fallback_screenshot(
                suspended_prior.renderer_mut(),
                &vp,
                &PERF_SCREENSHOT_MIX_BLEND,
            )))
        };
        suspended_prior
            .renderer_mut()
            .reset(Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h)));
        (dst_pixels, suspended_prior.disarm())
    };
    replay_gpu_backdrop_ops(&mut elem_r, &saved_ops);
    let prior_r = {
        let wgpu_r = downcast_wgpu_mut(renderer).expect("checked wgpu renderer");
        std::mem::replace(wgpu_r, elem_r)
    };

    let guard = BlendSwapGuard {
        renderer,
        saved: Some(prior_r),
        ox,
        oy,
        post_replace_rect: has_post_replace_layer.then_some(local_rect),
        active_ops: saved_ops,
        elem_guard: &mut elem_guard,
    };

    let _depth_guard = OffscreenCaptureDepthGuard::enter();
    draw_fn(guard.renderer, viewport);
    drop(_depth_guard);

    let restored_ops = guard.finish();
    unwind_gpu_backdrop_ops(elem_guard.renderer_mut(), &restored_ops);
    elem_guard.renderer_mut().end_transformation();
    let src_pixels = elem_guard.present_or_screenshot(
        phys_w,
        phys_h,
        scale,
        &PERF_SCREENSHOT_MIX_BLEND,
    );
    drop(elem_guard);

    draw_gpu_mix_blend(
        renderer,
        local_rect,
        src_pixels,
        dst_pixels,
        phys_w,
        phys_h,
        is_srgb,
        is_srgb,
        mode as u8,
    );
    if let Some(wgpu_r) = downcast_wgpu_mut(renderer) {
        // Push a fresh `iced_wgpu` layer strictly AFTER the `BlendState::REPLACE` mix-blend
        // primitive in Layer 0 so subsequent quads/borders in this backdrop group can never be
        // reordered ahead of `MixBlend` and wiped out!
        wgpu_r.start_layer(local_rect);
        wgpu_r.start_transformation(Transformation::translate(-ox, -oy));
        replay_gpu_backdrop_ops(wgpu_r, &restored_ops);
    }
    crate::frame_context::FrameContext::with(|fc| {
        if let Some(top) = fc.backend.wgpu.gpu_backdrop_stack.borrow_mut().last_mut() {
            top.flushed = None;
            top.has_post_replace_layer = true;
        }
    });
    true
}
