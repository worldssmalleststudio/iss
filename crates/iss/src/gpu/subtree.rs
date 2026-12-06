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

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use iced::advanced::renderer::Renderer as _;
use iced::advanced::text::Renderer as _;
use iced::{Color, Font, Pixels, Point, Rectangle, Size, Transformation, Vector};
use iced_graphics::{Shell, Viewport};
use iced_wgpu::wgpu;

use iss_core::MixBlendMode;

use super::pool::{bucket_dim, DEFAULT_MAX_VRAM_BYTES, MAX_TEXTURE_DIM};
use super::{downcast_wgpu_mut, draw_gpu_blit_captured, draw_gpu_mix_blend};

const MAX_POOLED_SUB_RENDERERS: usize = 4;
const MAX_CACHED_SUBTREES: usize = 96;
const MAX_CACHE_BYTES: usize = 48 * 1024 * 1024;
const MAX_OFFSCREEN_POOL_BYTES: usize = DEFAULT_MAX_VRAM_BYTES;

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
static CACHED_ADAPTER: OnceLock<Option<wgpu::Adapter>> = OnceLock::new();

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

/// Pooled offscreen GPU texture slot recycled safely whenever `Arc::strong_count == 1`.
#[derive(Debug)]
pub struct GpuTextureSlot {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub bind_group: wgpu::BindGroup,
    pub format: wgpu::TextureFormat,
    pub bucket_w: u32,
    pub bucket_h: u32,
    pub byte_size: usize,
}

static NEXT_TEX_GEN: AtomicU64 = AtomicU64::new(1);

/// Zero-readback GPU-resident offscreen capture handle rendered directly via `Renderer::present`.
#[derive(Debug, Clone)]
pub struct GpuCapturedTexture {
    pub device_epoch: u64,
    pub tex_gen: u64,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub slot: Arc<GpuTextureSlot>,
    pub phys_w: u32,
    pub phys_h: u32,
}

impl GpuCapturedTexture {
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
        (self.phys_w as usize)
            .saturating_mul(self.phys_h as usize)
            .saturating_mul(4)
    }
}

/// Unified pixel input for [`super::GpuOp`] passes: zero-readback GPU texture or CPU RGBA8 slice.
#[derive(Debug, Clone)]
pub enum GpuPixelSource {
    GpuTexture(GpuCapturedTexture),
    CpuRgba(Arc<[u8]>),
}

impl GpuPixelSource {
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
                tex.tex_gen
                    ^ tex.device_epoch.wrapping_mul(0x9E37_79B9_7F4A_7C15),
            ),
            Self::CpuRgba(bytes) => {
                let ptr = Arc::as_ptr(bytes) as *const u8 as usize as u64;
                let len = bytes.len() as u64;
                Some(ptr ^ len.wrapping_mul(0x517C_C1B7_2722_0A95) ^ 0xC000_0000_0000_0001)
            }
            _ => None,
        }
    }
}

impl From<Arc<[u8]>> for GpuPixelSource {
    #[inline]
    fn from(rgba: Arc<[u8]>) -> Self {
        Self::CpuRgba(rgba)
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
    let w = tex.phys_w.max(1);
    let h = tex.phys_h.max(1);
    let unpadded_bpr = (w as usize) * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
    let padded_bpr = unpadded_bpr.div_ceil(align) * align;
    let buf_size = (padded_bpr * h as usize) as u64;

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
                bytes_per_row: Some(padded_bpr as u32),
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
    slice.map_async(wgpu::MapMode::Read, |_| {});
    let _ = tex.device.poll(wgpu::PollType::Wait {
        submission_index: Some(idx),
        timeout: None,
    });
    let mapped = slice.get_mapped_range();
    let is_bgra = matches!(
        tex.slot.format,
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
    );
    let mut out = Vec::with_capacity(unpadded_bpr * h as usize);
    for row in mapped.chunks(padded_bpr).take(h as usize) {
        if is_bgra {
            for px in row[..unpadded_bpr].chunks_exact(4) {
                out.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
            }
        } else {
            out.extend_from_slice(&row[..unpadded_bpr]);
        }
    }
    out
}

struct LiveGpuOffscreenCtx {
    device_epoch: u64,
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    texture_layout: wgpu::BindGroupLayout,
    sub_engine: iced_wgpu::Engine,
    renderers: Vec<(Font, Pixels, iced_wgpu::Renderer)>,
    tex_pool: Vec<Arc<GpuTextureSlot>>,
    tex_pool_bytes: usize,
}

impl LiveGpuOffscreenCtx {
    fn acquire_renderer(&mut self, font: Font, size: Pixels) -> iced_wgpu::Renderer {
        if let Some(pos) = self
            .renderers
            .iter()
            .position(|(f, s, _)| *f == font && (s.0 - size.0).abs() < 1e-3)
        {
            return self.renderers.swap_remove(pos).2;
        }
        iced_wgpu::Renderer::new(self.sub_engine.clone(), font, size)
    }

    fn release_renderer(&mut self, font: Font, size: Pixels, mut renderer: iced_wgpu::Renderer) {
        renderer.reset(Rectangle::with_size(Size::ZERO));
        if self.renderers.len() < MAX_POOLED_SUB_RENDERERS {
            self.renderers.push((font, size, renderer));
        }
    }

    fn acquire_texture(&mut self, phys_w: u32, phys_h: u32) -> GpuCapturedTexture {
        let bw = bucket_dim(phys_w);
        let bh = bucket_dim(phys_h);
        if let Some(pos) = self.tex_pool.iter().position(|slot| {
            Arc::strong_count(slot) == 1
                && slot.bucket_w == bw
                && slot.bucket_h == bh
                && slot.format == self.format
        }) {
            let slot = self.tex_pool.remove(pos);
            let out = Arc::clone(&slot);
            self.tex_pool.push(slot);
            return GpuCapturedTexture {
                device_epoch: self.device_epoch,
                tex_gen: NEXT_TEX_GEN.fetch_add(1, Ordering::Relaxed),
                device: self.device.clone(),
                queue: self.queue.clone(),
                slot: out,
                phys_w,
                phys_h,
            };
        }

        let byte_size = (bw as usize).saturating_mul(bh as usize).saturating_mul(4);
        // Evict oldest unreferenced slots if adding this texture would exceed the VRAM cap.
        while self.tex_pool_bytes.saturating_add(byte_size) > MAX_OFFSCREEN_POOL_BYTES {
            let Some(evict_pos) = self
                .tex_pool
                .iter()
                .position(|slot| Arc::strong_count(slot) == 1)
            else {
                break;
            };
            let removed = self.tex_pool.remove(evict_pos);
            self.tex_pool_bytes = self.tex_pool_bytes.saturating_sub(removed.byte_size);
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
                | wgpu::TextureUsages::COPY_SRC,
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
            bind_group,
            format: self.format,
            bucket_w: bw,
            bucket_h: bh,
            byte_size,
        });
        let out = Arc::clone(&slot);
        self.tex_pool_bytes = self.tex_pool_bytes.saturating_add(byte_size);
        self.tex_pool.push(slot);

        GpuCapturedTexture {
            device_epoch: self.device_epoch,
            tex_gen: NEXT_TEX_GEN.fetch_add(1, Ordering::Relaxed),
            device: self.device.clone(),
            queue: self.queue.clone(),
            slot: out,
            phys_w,
            phys_h,
        }
    }
}

/// Scoped guard marking a fallback headless offscreen `screenshot()` capture so the fallback
/// device never registers itself as the live window's `LIVE_GPU_CTX`.
struct FallbackCaptureScope(bool);
impl FallbackCaptureScope {
    fn enter() -> Self {
        let prev = IN_FALLBACK_CAPTURE.with(|c| c.replace(true));
        Self(prev)
    }
}
impl Drop for FallbackCaptureScope {
    fn drop(&mut self) {
        IN_FALLBACK_CAPTURE.with(|c| c.set(self.0));
    }
}

/// Scoped guard marking a live same-device `sub_renderer.present(...)` call so nested
/// `IssGpuPipeline::new` shares the exact same `device_epoch` and `BindGroupLayout`.
struct LiveOffscreenPresentScope(bool);
impl LiveOffscreenPresentScope {
    fn enter() -> Self {
        let prev = IN_LIVE_OFFSCREEN_PRESENT.with(|c| c.replace(true));
        Self(prev)
    }
}
impl Drop for LiveOffscreenPresentScope {
    fn drop(&mut self) {
        IN_LIVE_OFFSCREEN_PRESENT.with(|c| c.set(self.0));
    }
}

/// Registers the live `wgpu::Device` inside `IssGpuPipeline::new` and returns
/// `(device_epoch, is_main_pipeline, texture_layout)`:
/// - Fallback headless device (`IN_FALLBACK_CAPTURE`): returns `(0, false, fresh_layout)` without touching `LIVE_GPU_CTX`.
/// - Nested `sub_engine` (`IN_LIVE_OFFSCREEN_PRESENT`): reuses `LIVE_GPU_CTX`'s exact `device_epoch` and `texture_layout`.
/// - Live main window / test `Engine`: allocates a brand-new monotonic `device_epoch` and registers `LIVE_GPU_CTX`.
pub(super) fn get_or_register_live_gpu_device(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    make_layout: impl FnOnce() -> wgpu::BindGroupLayout,
) -> (u64, bool, wgpu::BindGroupLayout) {
    if IN_FALLBACK_CAPTURE.with(Cell::get) {
        return (0, false, make_layout());
    }
    if IN_LIVE_OFFSCREEN_PRESENT.with(Cell::get) {
        let reused = LIVE_GPU_CTX.with(|cell| {
            cell.borrow()
                .as_ref()
                .map(|ctx| (ctx.device_epoch, false, ctx.texture_layout.clone()))
        });
        if let Some(triple) = reused {
            return triple;
        }
    }
    let old_ctx = LIVE_GPU_CTX.with(|cell| {
        let mut guard = cell.borrow_mut();
        let layout = make_layout();
        let Some(adapter) = cached_adapter() else {
            return (0, false, layout, None);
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
        let prev = guard.replace(LiveGpuOffscreenCtx {
            device_epoch: epoch,
            device: device.clone(),
            queue: queue.clone(),
            format,
            texture_layout: layout.clone(),
            sub_engine,
            renderers: Vec::new(),
            tex_pool: Vec::new(),
            tex_pool_bytes: 0,
        });
        SUBTREE_CAPTURE_CACHE.with(|c| c.borrow_mut().evict_mismatched_epoch(epoch));
        BACKDROP_PRE_GLASS_CACHE.with(|c| c.borrow_mut().evict_mismatched_epoch(epoch));
        (epoch, true, layout, prev)
    });
    // Drop any previous context OUTSIDE the `LIVE_GPU_CTX` RefCell borrow.
    drop(old_ctx.3);
    (old_ctx.0, old_ctx.1, old_ctx.2)
}

/// Deterministically releases `LIVE_GPU_CTX` and cached GPU textures when the owning main
/// `IssGpuPipeline` drops (prevents `wgpu` GPU teardown during OS thread-local destruction).
pub(super) fn release_live_gpu_device(device_epoch: u64) {
    if device_epoch == 0 {
        return;
    }
    let taken = LIVE_GPU_CTX
        .try_with(|cell| {
            let mut guard = cell.borrow_mut();
            if guard.as_ref().is_some_and(|c| c.device_epoch == device_epoch) {
                guard.take()
            } else {
                None
            }
        })
        .ok()
        .flatten();
    let _ = SUBTREE_CAPTURE_CACHE.try_with(|c| {
        c.borrow_mut().evict_epoch(device_epoch);
    });
    let _ = BACKDROP_PRE_GLASS_CACHE.try_with(|c| {
        c.borrow_mut().evict_epoch(device_epoch);
    });
    let _ = OVERLAY_GPU_BACKDROP_CACHE.try_with(|c| {
        let mut g = c.borrow_mut();
        if g.as_ref()
            .is_some_and(|(_, snap)| !snap.pixels.matches_device_epoch(0))
        {
            *g = None;
        }
    });
    drop(taken);
}

/// Fast inline check called from `IssGpuPrimitive::prepare()` ensuring `LIVE_GPU_CTX` tracks
/// the currently executing main `IssGpuPipeline` when multiple engines coexist on one thread.
pub(super) fn ensure_live_gpu_device_active(
    pipeline_epoch: u64,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    texture_layout: &wgpu::BindGroupLayout,
) -> u64 {
    if pipeline_epoch == 0 || IN_FALLBACK_CAPTURE.with(Cell::get) {
        return 0;
    }
    LIVE_GPU_CTX.with(|cell| {
        {
            let guard = cell.borrow();
            if let Some(ref ctx) = *guard {
                if ctx.device_epoch == pipeline_epoch {
                    return pipeline_epoch;
                }
            }
        }
        let mut guard = cell.borrow_mut();
        let Some(adapter) = cached_adapter() else {
            return 0;
        };
        let sub_engine = iced_wgpu::Engine::new(
            adapter,
            device.clone(),
            queue.clone(),
            format,
            None,
            Shell::headless(),
        );
        *guard = Some(LiveGpuOffscreenCtx {
            device_epoch: pipeline_epoch,
            device: device.clone(),
            queue: queue.clone(),
            format,
            texture_layout: texture_layout.clone(),
            sub_engine,
            renderers: Vec::new(),
            tex_pool: Vec::new(),
            tex_pool_bytes: 0,
        });
        SUBTREE_CAPTURE_CACHE.with(|c| c.borrow_mut().evict_mismatched_epoch(pipeline_epoch));
        pipeline_epoch
    })
}

/// Returns the active live GPU device epoch (`0` before any `IssGpuPipeline` has initialized).
#[inline]
pub fn current_live_gpu_device_epoch() -> u64 {
    LIVE_GPU_CTX.with(|cell| cell.borrow().as_ref().map_or(0, |ctx| ctx.device_epoch))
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

    fn evict_mismatched_epoch(&mut self, active_epoch: u64) {
        let mut i = self.entries.len();
        while i > 0 {
            i -= 1;
            if !self.entries[i].1.pixels.matches_device_epoch(active_epoch) {
                let removed = self.entries.remove(i);
                self.total_bytes = self.total_bytes.saturating_sub(removed.1.pixels.byte_size());
            }
        }
    }

    fn evict_epoch(&mut self, dead_epoch: u64) {
        let mut i = self.entries.len();
        while i > 0 {
            i -= 1;
            if let GpuPixelSource::GpuTexture(ref tex) = self.entries[i].1.pixels {
                if tex.device_epoch == dead_epoch {
                    let removed = self.entries.remove(i);
                    self.total_bytes =
                        self.total_bytes.saturating_sub(removed.1.pixels.byte_size());
                }
            }
        }
    }

    fn get(&mut self, key: u64, active_epoch: u64) -> Option<CapturedSubtree> {
        let pos = self.entries.iter().position(|(k, _)| *k == key)?;
        if !self.entries[pos].1.pixels.matches_device_epoch(active_epoch) {
            let removed = self.entries.remove(pos);
            self.total_bytes = self.total_bytes.saturating_sub(removed.1.pixels.byte_size());
            return None;
        }
        let entry = self.entries.remove(pos);
        let out = entry.1.clone();
        self.entries.push(entry);
        Some(out)
    }

    fn insert(&mut self, key: u64, val: CapturedSubtree) {
        let sz = val.pixels.byte_size();
        if sz > MAX_CACHE_BYTES / 2 {
            return;
        }
        if let Some(pos) = self.entries.iter().position(|(k, _)| *k == key) {
            let old = self.entries.remove(pos);
            self.total_bytes = self.total_bytes.saturating_sub(old.1.pixels.byte_size());
        }
        while !self.entries.is_empty()
            && (self.entries.len() >= MAX_CACHED_SUBTREES
                || self.total_bytes.saturating_add(sz) > MAX_CACHE_BYTES)
        {
            let evicted = self.entries.remove(0);
            self.total_bytes = self.total_bytes.saturating_sub(evicted.1.pixels.byte_size());
        }
        self.total_bytes = self.total_bytes.saturating_add(sz);
        self.entries.push((key, val));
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
        let prev = PENDING_CAPTURE_CACHE_KEY.with(|c| c.replace(key));
        Self { prev }
    }
}

impl Drop for CaptureCacheKeyGuard {
    #[inline]
    fn drop(&mut self) {
        PENDING_CAPTURE_CACHE_KEY.with(|c| c.set(self.prev));
    }
}

#[inline]
fn take_pending_cache_key() -> Option<u64> {
    PENDING_CAPTURE_CACHE_KEY.with(Cell::take)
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

    fn ensure_engine(&mut self) -> Option<&iced_wgpu::Engine> {
        if self.engine.is_none() {
            self.engine = Some(init_headless_wgpu_engine());
        }
        self.engine.as_ref().and_then(Option::as_ref)
    }

    fn acquire(&mut self, font: Font, size: Pixels) -> Option<iced_wgpu::Renderer> {
        if let Some(pos) = self
            .renderers
            .iter()
            .position(|(f, s, _)| *f == font && (s.0 - size.0).abs() < 1e-3)
        {
            return Some(self.renderers.swap_remove(pos).2);
        }
        let engine = self.ensure_engine()?.clone();
        Some(iced_wgpu::Renderer::new(engine, font, size))
    }

    fn release(&mut self, font: Font, size: Pixels, mut renderer: iced_wgpu::Renderer) {
        renderer.reset(Rectangle::with_size(Size::ZERO));
        if self.renderers.len() < MAX_POOLED_SUB_RENDERERS {
            self.renderers.push((font, size, renderer));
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
        let prev = IN_FRAME0_HANDSHAKE.with(|c| c.replace(active));
        Self(prev)
    }
}

impl Drop for FrameZeroHandshakeGuard {
    #[inline]
    fn drop(&mut self) {
        IN_FRAME0_HANDSHAKE.with(|c| c.set(self.0));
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
        let prev =
            PENDING_BACKDROP_PRE_GLASS_HINT.with(|c| c.replace(Some((pre_glass_key, single_pass))));
        Self { prev }
    }
}

impl Drop for BackdropPreGlassKeyGuard {
    #[inline]
    fn drop(&mut self) {
        PENDING_BACKDROP_PRE_GLASS_HINT.with(|c| c.set(self.prev));
    }
}

#[inline]
fn take_pending_pre_glass_hint() -> (Option<u64>, bool) {
    PENDING_BACKDROP_PRE_GLASS_HINT
        .with(Cell::take)
        .unwrap_or((None, false))
}

/// Records the active base-scene signature for persistent `OVERLAY_GPU_BACKDROP_CACHE` reuse
/// across unchanged warm modal frames.
#[inline]
pub fn set_overlay_base_scene_sig(sig: u64) {
    CURRENT_OVERLAY_BASE_SIG.with(|c| c.set(sig));
}

thread_local! {
    static LIVE_GPU_CTX: RefCell<Option<LiveGpuOffscreenCtx>> = const { RefCell::new(None) };
    static IN_FALLBACK_CAPTURE: Cell<bool> = const { Cell::new(false) };
    static IN_LIVE_OFFSCREEN_PRESENT: Cell<bool> = const { Cell::new(false) };
    static IN_FRAME0_HANDSHAKE: Cell<bool> = const { Cell::new(false) };
    static SUBTREE_POOL: RefCell<FallbackSubtreeRendererPool> = const { RefCell::new(FallbackSubtreeRendererPool::new()) };
    static SUBTREE_CAPTURE_CACHE: RefCell<SubtreeCaptureCache> = const { RefCell::new(SubtreeCaptureCache::new()) };
    static BACKDROP_PRE_GLASS_CACHE: RefCell<SubtreeCaptureCache> = const { RefCell::new(SubtreeCaptureCache::new()) };
    static PENDING_CAPTURE_CACHE_KEY: Cell<Option<u64>> = const { Cell::new(None) };
    static PENDING_BACKDROP_PRE_GLASS_HINT: Cell<Option<(Option<u64>, bool)>> = const { Cell::new(None) };
    static GPU_BACKDROP_STACK: RefCell<Vec<GpuBackdropFrame>> = const { RefCell::new(Vec::new()) };
    static OVERLAY_GPU_BACKDROP_CACHE: RefCell<Option<(u64, GpuBackdropSnapshot)>> = const { RefCell::new(None) };
    static CURRENT_OVERLAY_BASE_SIG: Cell<u64> = const { Cell::new(0) };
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
}

struct GpuBackdropFrame {
    origin_x: f32,
    origin_y: f32,
    log_w: f32,
    log_h: f32,
    phys_w: u32,
    phys_h: u32,
    scale: f32,
    is_srgb: bool,
    uses_live_gpu: bool,
    default_font: Font,
    default_size: Pixels,
    clip_radii: [f32; 4],
    pre_glass_key: Option<u64>,
    single_pass: bool,
    promoted_to_main: bool,
    /// When `single_pass == true`, holds the saved main `iced_wgpu::Renderer` prior to flush,
    /// and holds the unused `group_r` after promotion to main!
    stashed_renderer: Option<iced_wgpu::Renderer>,
    flushed: Option<GpuPixelSource>,
    active_clips: Vec<Rectangle>,
}

/// RAII guard recording a clip layer pushed onto the active GPU backdrop renderer so
/// [`draw_gpu_with_mix_blend`] restores exact clip stack depth after replacing prior layers.
pub struct GpuBackdropClipGuard {
    pushed: bool,
}

impl GpuBackdropClipGuard {
    #[inline]
    pub fn push(clip: Rectangle) -> Self {
        let pushed = GPU_BACKDROP_STACK.with(|s| {
            if let Some(top) = s.borrow_mut().last_mut() {
                top.active_clips.push(clip);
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
            GPU_BACKDROP_STACK.with(|s| {
                if let Some(top) = s.borrow_mut().last_mut() {
                    let _ = top.active_clips.pop();
                }
            });
        }
    }
}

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

/// Acquires an offscreen `iced_wgpu::Renderer`, preferring the live same-device `LIVE_GPU_CTX`
/// (zero-readback GPU-to-GPU) and falling back to the headless pool only on Frame 0.
fn acquire_sub_renderer(font: Font, size: Pixels) -> Option<(iced_wgpu::Renderer, bool, bool)> {
    let live = LIVE_GPU_CTX.with(|cell| {
        let mut guard = cell.borrow_mut();
        let ctx = guard.as_mut()?;
        Some((ctx.acquire_renderer(font, size), true, ctx.format.is_srgb()))
    });
    if live.is_some() {
        return live;
    }
    if IN_FRAME0_HANDSHAKE.with(Cell::get) {
        return None;
    }
    SUBTREE_POOL
        .with(|pool| pool.borrow_mut().acquire(font, size))
        .map(|r| (r, false, iced_graphics::color::GAMMA_CORRECTION))
}

fn release_sub_renderer(
    font: Font,
    size: Pixels,
    renderer: iced_wgpu::Renderer,
    uses_live_gpu: bool,
) {
    if uses_live_gpu {
        LIVE_GPU_CTX.with(|cell| {
            if let Some(ref mut ctx) = *cell.borrow_mut() {
                ctx.release_renderer(font, size, renderer);
            }
        });
    } else {
        SUBTREE_POOL.with(|pool| pool.borrow_mut().release(font, size, renderer));
    }
}

/// Renders `sub_renderer` directly into a pooled GPU texture on the live `wgpu::Device`
/// (ZERO `screenshot()`, ZERO `device.poll(Wait)`, ZERO CPU pixel copies).
fn present_live_gpu_offscreen(
    sub_renderer: &mut iced_wgpu::Renderer,
    phys_w: u32,
    phys_h: u32,
    scale: f32,
) -> Option<GpuCapturedTexture> {
    let gpu_tex = LIVE_GPU_CTX.with(|cell| {
        let mut guard = cell.borrow_mut();
        let ctx = guard.as_mut()?;
        Some(ctx.acquire_texture(phys_w, phys_h))
    })?;
    let vp = Viewport::with_physical_size(
        Size::new(gpu_tex.bucket_w(), gpu_tex.bucket_h()),
        scale,
    );
    let _scope = LiveOffscreenPresentScope::enter();
    let t0 = Instant::now();
    let _sub = sub_renderer.present(
        Some(Color::TRANSPARENT),
        gpu_tex.slot.format,
        &gpu_tex.slot.view,
        &vp,
    );
    record_gpu_present(t0.elapsed().as_micros() as u64);
    Some(gpu_tex)
}

#[inline]
fn fallback_screenshot(
    renderer: &mut iced_wgpu::Renderer,
    vp: &Viewport,
    kind: &AtomicU64,
) -> Vec<u8> {
    let _scope = FallbackCaptureScope::enter();
    let t_ss = Instant::now();
    let rgba = renderer.screenshot(vp, Color::TRANSPARENT);
    record_screenshot(kind, t_ss.elapsed().as_micros() as u64);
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
        let (active_epoch, is_srgb) = LIVE_GPU_CTX.with(|cell| {
            cell.borrow().as_ref().map_or(
                (0u64, iced_graphics::color::GAMMA_CORRECTION),
                |ctx| (ctx.device_epoch, ctx.format.is_srgb()),
            )
        });
        let full_cache_key = pending_key.map(|k| {
            let mut h = mix_cache_key(k, 0x5355_4254_5245_4501);
            h = mix_cache_key(h, u64::from(phys_w));
            h = mix_cache_key(h, u64::from(phys_h));
            h = mix_cache_key(h, u64::from(eff_scale.to_bits()));
            h = mix_cache_key(h, u64::from(is_srgb));
            h
        });
        if let Some(ck) = full_cache_key {
            if let Some(hit) =
                SUBTREE_CAPTURE_CACHE.with(|c| c.borrow_mut().get(ck, active_epoch))
            {
                PERF_CACHE_HITS.fetch_add(1, Ordering::Relaxed);
                return Some(hit);
            }
        }
        PERF_CACHE_MISSES.fetch_add(1, Ordering::Relaxed);

        let (mut sub, uses_live_gpu, sub_is_srgb) =
            acquire_sub_renderer(default_font, default_size)?;
        sub.reset(Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h)));

        struct SwapBack<'a, R: 'static> {
            renderer: &'a mut R,
            saved: Option<iced_wgpu::Renderer>,
        }
        impl<R: 'static> Drop for SwapBack<'_, R> {
            fn drop(&mut self) {
                if let (Some(wgpu_r), Some(mut orig)) =
                    (downcast_wgpu_mut(self.renderer), self.saved.take())
                {
                    std::mem::swap(wgpu_r, &mut orig);
                }
            }
        }
        impl<R: 'static> SwapBack<'_, R> {
            fn finish(mut self) -> iced_wgpu::Renderer {
                let mut orig = self.saved.take().expect("saved main wgpu renderer");
                let wgpu_r = downcast_wgpu_mut(self.renderer).expect("checked wgpu renderer");
                std::mem::swap(wgpu_r, &mut orig);
                orig
            }
        }

        let main_saved = {
            let wgpu_r = downcast_wgpu_mut(renderer).expect("checked wgpu renderer");
            std::mem::replace(wgpu_r, sub)
        };
        let guard = SwapBack {
            renderer,
            saved: Some(main_saved),
        };
        guard
            .renderer
            .with_translation(Vector::new(-origin_x, -origin_y), |r| {
                draw_fn(r, &child_viewport);
            });
        let mut captured_renderer = guard.finish();

        let pixels = if uses_live_gpu {
            match present_live_gpu_offscreen(&mut captured_renderer, phys_w, phys_h, eff_scale) {
                Some(tex) => GpuPixelSource::GpuTexture(tex),
                None => {
                    let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), eff_scale);
                    GpuPixelSource::CpuRgba(Arc::from(fallback_screenshot(
                        &mut captured_renderer,
                        &vp,
                        &PERF_SCREENSHOT_SUBTREE,
                    )))
                }
            }
        } else {
            let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), eff_scale);
            GpuPixelSource::CpuRgba(Arc::from(fallback_screenshot(
                &mut captured_renderer,
                &vp,
                &PERF_SCREENSHOT_SUBTREE,
            )))
        };

        release_sub_renderer(default_font, default_size, captured_renderer, uses_live_gpu);

        let captured = CapturedSubtree {
            pixels,
            phys_w,
            phys_h,
            scale: eff_scale,
            is_srgb: sub_is_srgb,
        };
        if let Some(ck) = full_cache_key {
            SUBTREE_CAPTURE_CACHE.with(|c| c.borrow_mut().insert(ck, captured.clone()));
        }
        Some(captured)
    }
}

/// Returns `true` when a GPU backdrop capture group is active on the current thread.
#[inline]
pub fn has_active_gpu_backdrop() -> bool {
    GPU_BACKDROP_STACK.with(|s| !s.borrow().is_empty())
}

/// Flushes the currently accumulated GPU backdrop group into a cached GPU texture (or CPU fallback
/// on Frame 0) for `mix-blend-mode` (G4) and `backdrop-filter` (G5).
pub fn flush_active_gpu_backdrop<Renderer: 'static>(renderer: &mut Renderer) -> bool {
    let Some(wgpu_r) = downcast_wgpu_mut(renderer) else {
        return false;
    };
    let meta = GPU_BACKDROP_STACK.with(|s| {
        s.borrow().last().map(|f| {
            (
                f.origin_x,
                f.origin_y,
                f.log_w,
                f.log_h,
                f.phys_w,
                f.phys_h,
                f.scale,
                f.is_srgb,
                f.uses_live_gpu,
                f.clip_radii,
                f.pre_glass_key,
                f.single_pass,
                f.promoted_to_main,
                f.flushed.is_some(),
                f.active_clips.clone(),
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
        uses_live_gpu,
        clip_radii,
        pre_glass_key,
        single_pass,
        promoted_to_main,
        already_flushed,
        active_clips,
    )) = meta
    else {
        return false;
    };

    // Already promoted to main renderer in a previous sibling flush inside the same group.
    if promoted_to_main && already_flushed {
        return true;
    }

    let active_epoch = current_live_gpu_device_epoch();
    let cached_hit = pre_glass_key.and_then(|pk| {
        BACKDROP_PRE_GLASS_CACHE.with(|c| c.borrow_mut().get(pk, active_epoch))
    });

    // If promoting to main renderer, unwind `active_clips` on `group_r` before ending transform.
    if single_pass && uses_live_gpu {
        for _ in 0..active_clips.len() {
            wgpu_r.end_layer();
        }
    }
    wgpu_r.end_transformation();

    let flushed = if let Some(hit) = cached_hit {
        PERF_CACHE_HITS.fetch_add(1, Ordering::Relaxed);
        hit.pixels
    } else {
        let px = if uses_live_gpu {
            match present_live_gpu_offscreen(wgpu_r, phys_w, phys_h, scale) {
                Some(tex) => GpuPixelSource::GpuTexture(tex),
                None => {
                    let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale);
                    GpuPixelSource::CpuRgba(Arc::from(fallback_screenshot(
                        wgpu_r,
                        &vp,
                        &PERF_SCREENSHOT_BACKDROP_FLUSH,
                    )))
                }
            }
        } else {
            let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale);
            GpuPixelSource::CpuRgba(Arc::from(fallback_screenshot(
                wgpu_r,
                &vp,
                &PERF_SCREENSHOT_BACKDROP_FLUSH,
            )))
        };
        if let Some(pk) = pre_glass_key {
            BACKDROP_PRE_GLASS_CACHE.with(|c| {
                c.borrow_mut().insert(
                    pk,
                    CapturedSubtree {
                        pixels: px.clone(),
                        phys_w,
                        phys_h,
                        scale,
                        is_srgb,
                    },
                );
            });
        }
        px
    };

    if single_pass && uses_live_gpu {
        // Promote directly back to `main_renderer`! Blit the rounded-clipped backdrop onto
        // `main_renderer`, then re-push `active_clips` so `draw_backdrop_filter` and foreground
        // text draw directly onto `main_renderer` with ZERO 2nd offscreen `present()`!
        let main_r = GPU_BACKDROP_STACK.with(|s| {
            s.borrow_mut()
                .last_mut()
                .and_then(|top| top.stashed_renderer.take())
        });
        if let Some(main_r) = main_r {
            let group_r = std::mem::replace(wgpu_r, main_r);
            GPU_BACKDROP_STACK.with(|s| {
                if let Some(top) = s.borrow_mut().last_mut() {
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
                for &clip in &active_clips {
                    main_wgpu.start_layer(clip);
                }
            }
            return true;
        }
    }

    wgpu_r.start_transformation(Transformation::translate(-ox, -oy));
    GPU_BACKDROP_STACK.with(|s| {
        if let Some(top) = s.borrow_mut().last_mut() {
            top.flushed = Some(flushed);
        }
    });
    true
}

/// Returns the latest flushed GPU backdrop snapshot if a GPU backdrop group is active.
pub fn current_gpu_backdrop_snapshot() -> Option<GpuBackdropSnapshot> {
    GPU_BACKDROP_STACK.with(|s| {
        let stack = s.borrow();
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
        })
    })
}

/// Clears the transient per-overlay-draw GPU backdrop snapshot (called automatically on
/// `OverlayDrawGuard::drop` so zero GPU/CPU backdrop bytes linger between frames).
#[inline]
pub fn clear_overlay_gpu_backdrop_cache() {
    OVERLAY_GPU_BACKDROP_CACHE.with(|c| {
        *c.borrow_mut() = None;
    });
}

/// Lazily snapshots the live `iced_wgpu::Renderer`'s already-recorded base-scene layers for
/// cross-overlay `backdrop-blur-*` (UI SDK Gap 8), caching the snapshot for the duration of
/// the active `ScopedOverlay::draw` pass so multiple glass cards in one overlay share 1 capture.
///
/// When `confirmed_device_epoch` matches `LIVE_GPU_CTX.device_epoch` (proven via
/// `IssBackdropHost`'s `DeviceHandshake` on Frame 0), renders directly GPU-to-GPU via
/// `wgpu_r.present(...)` into a pooled `wgpu::Texture` with ZERO `screenshot()` readback.
pub fn capture_or_reuse_overlay_gpu_backdrop<Renderer: 'static>(
    renderer: &mut Renderer,
    needed_bounds: Rectangle,
    overlay_bounds: Rectangle,
) -> Option<GpuBackdropSnapshot> {
    let union = needed_bounds.union(&overlay_bounds);
    let req_w = (union.x + union.width + 64.0).ceil().max(1.0);
    let req_h = (union.y + union.height + 64.0).ceil().max(1.0);
    if !req_w.is_finite() || !req_h.is_finite() {
        return None;
    }
    let base_sig = CURRENT_OVERLAY_BASE_SIG.with(Cell::get);
    let active_epoch = current_live_gpu_device_epoch();
    if let Some(existing) = OVERLAY_GPU_BACKDROP_CACHE.with(|c| {
        let guard = c.borrow();
        guard.as_ref().and_then(|(cached_sig, snap)| {
            if *cached_sig == base_sig
                && snap.log_w + 0.5 >= req_w
                && snap.log_h + 0.5 >= req_h
                && snap.pixels.matches_device_epoch(active_epoch)
            {
                Some(snap.clone())
            } else {
                None
            }
        })
    }) {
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

    let confirmed_epoch = crate::effects::current_overlay_confirmed_device_epoch();
    let live_matches = confirmed_epoch != 0 && current_live_gpu_device_epoch() == confirmed_epoch;

    let (pixels, is_srgb) = if live_matches {
        match present_live_gpu_offscreen(wgpu_r, phys_w, phys_h, eff_scale) {
            Some(tex) => {
                let srgb = tex.is_srgb();
                (GpuPixelSource::GpuTexture(tex), srgb)
            }
            None => {
                let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), eff_scale);
                let t_ss = Instant::now();
                let rgba: Arc<[u8]> = Arc::from(wgpu_r.screenshot(&vp, Color::TRANSPARENT));
                record_screenshot(&PERF_SCREENSHOT_OVERLAY, t_ss.elapsed().as_micros() as u64);
                (
                    GpuPixelSource::CpuRgba(rgba),
                    iced_graphics::color::GAMMA_CORRECTION,
                )
            }
        }
    } else {
        let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), eff_scale);
        let t_ss = Instant::now();
        let rgba: Arc<[u8]> = Arc::from(wgpu_r.screenshot(&vp, Color::TRANSPARENT));
        record_screenshot(&PERF_SCREENSHOT_OVERLAY, t_ss.elapsed().as_micros() as u64);
        (
            GpuPixelSource::CpuRgba(rgba),
            iced_graphics::color::GAMMA_CORRECTION,
        )
    };

    let snap = GpuBackdropSnapshot {
        pixels,
        origin_x: 0.0,
        origin_y: 0.0,
        log_w: req_w,
        log_h: req_h,
        phys_w,
        phys_h,
        scale: eff_scale,
        is_srgb,
    };
    OVERLAY_GPU_BACKDROP_CACHE.with(|c| {
        *c.borrow_mut() = Some((base_sig, snap.clone()));
    });
    Some(snap)
}

/// Runs a GPU backdrop capture group over `bounds` (with optional SDF rounded-rect clip) for
/// `mix-blend-mode` (G4), `isolation: isolate`, and `backdrop-filter` (G5).
pub fn run_gpu_backdrop_group_clipped<Renderer>(
    renderer: &mut Renderer,
    bounds: Rectangle,
    clip_radii: Option<[f32; 4]>,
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

    let ox = bounds.x.floor().max(viewport.x.floor());
    let oy = bounds.y.floor().max(viewport.y.floor());
    let x1 = (bounds.x + bounds.width)
        .ceil()
        .min((viewport.x + viewport.width).ceil());
    let y1 = (bounds.y + bounds.height)
        .ceil()
        .min((viewport.y + viewport.height).ceil());
    let log_w = (x1 - ox).max(0.0);
    let log_h = (y1 - oy).max(0.0);
    if log_w < 1.0 || log_h < 1.0 {
        return true;
    }

    let max_dim = MAX_TEXTURE_DIM as f32;
    let eff_scale = GpuSubtreeCapture::effective_scale()
        .min(max_dim / log_w)
        .min(max_dim / log_h)
        .clamp(0.05, 4.0);
    let phys_w = (log_w * eff_scale).ceil().clamp(1.0, max_dim) as u32;
    let phys_h = (log_h * eff_scale).ceil().clamp(1.0, max_dim) as u32;
    let (active_epoch, is_srgb) = LIVE_GPU_CTX.with(|cell| {
        cell.borrow().as_ref().map_or(
            (0u64, iced_graphics::color::GAMMA_CORRECTION),
            |ctx| (ctx.device_epoch, ctx.format.is_srgb()),
        )
    });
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
        if let Some(hit) = SUBTREE_CAPTURE_CACHE.with(|c| c.borrow_mut().get(ck, active_epoch)) {
            PERF_CACHE_HITS.fetch_add(1, Ordering::Relaxed);
            draw_gpu_blit_captured(
                renderer,
                dst_rect,
                hit.pixels,
                phys_w,
                phys_h,
                clip_radii.unwrap_or([0.0; 4]),
                1.0,
                true,
                hit.is_srgb,
            );
            return true;
        }
    }
    PERF_CACHE_MISSES.fetch_add(1, Ordering::Relaxed);

    let Some((mut group_r, uses_live_gpu, sub_is_srgb)) =
        acquire_sub_renderer(default_font, default_size)
    else {
        return false;
    };
    group_r.reset(Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h)));
    group_r.start_transformation(Transformation::translate(-ox, -oy));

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
    }
    impl<R: 'static> Drop for BackdropGuard<'_, R> {
        fn drop(&mut self) {
            let popped = GPU_BACKDROP_STACK.with(|s| s.borrow_mut().pop());
            if let Some(frame) = popped {
                if self.use_single_pass {
                    // If `flush_active_gpu_backdrop` did NOT promote yet (e.g. panic or no glass),
                    // `frame.stashed_renderer` holds the main renderer and must be swapped back.
                    if !frame.promoted_to_main {
                        if let (Some(wgpu_r), Some(mut orig)) =
                            (downcast_wgpu_mut(self.renderer), frame.stashed_renderer)
                        {
                            std::mem::swap(wgpu_r, &mut orig);
                        }
                    }
                    return;
                }
            }
            if let (Some(wgpu_r), Some(mut orig)) =
                (downcast_wgpu_mut(self.renderer), self.saved.take())
            {
                std::mem::swap(wgpu_r, &mut orig);
            }
        }
    }
    impl<R: 'static> BackdropGuard<'_, R> {
        fn finish(mut self) -> (iced_wgpu::Renderer, bool) {
            let popped = GPU_BACKDROP_STACK.with(|s| s.borrow_mut().pop());
            if self.use_single_pass {
                if let Some(mut frame) = popped {
                    if frame.promoted_to_main {
                        let unused_group = frame
                            .stashed_renderer
                            .take()
                            .expect("stashed group renderer");
                        return (unused_group, true);
                    }
                    let mut orig = frame
                        .stashed_renderer
                        .take()
                        .expect("stashed main renderer");
                    let wgpu_r = downcast_wgpu_mut(self.renderer).expect("checked wgpu renderer");
                    std::mem::swap(wgpu_r, &mut orig);
                    return (orig, false);
                }
            }
            let mut orig = self.saved.take().expect("saved main wgpu renderer");
            let wgpu_r = downcast_wgpu_mut(self.renderer).expect("checked wgpu renderer");
            std::mem::swap(wgpu_r, &mut orig);
            (orig, false)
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

    GPU_BACKDROP_STACK.with(|s| {
        s.borrow_mut().push(GpuBackdropFrame {
            origin_x: ox,
            origin_y: oy,
            log_w,
            log_h,
            phys_w,
            phys_h,
            scale: eff_scale,
            is_srgb: sub_is_srgb,
            uses_live_gpu,
            default_font,
            default_size,
            clip_radii: clip_radii.unwrap_or([0.0; 4]),
            pre_glass_key,
            single_pass: use_single_pass,
            promoted_to_main: false,
            stashed_renderer: frame_stash,
            flushed: None,
            active_clips: Vec::new(),
        });
    });

    let guard = BackdropGuard {
        renderer,
        saved: guard_saved,
        use_single_pass,
    };

    draw_fn(guard.renderer, viewport);

    let (mut final_r, promoted) = guard.finish();
    if promoted {
        release_sub_renderer(default_font, default_size, final_r, uses_live_gpu);
        return true;
    }
    final_r.end_transformation();
    let final_pixels = if uses_live_gpu {
        match present_live_gpu_offscreen(&mut final_r, phys_w, phys_h, eff_scale) {
            Some(tex) => GpuPixelSource::GpuTexture(tex),
            None => {
                let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), eff_scale);
                GpuPixelSource::CpuRgba(Arc::from(fallback_screenshot(
                    &mut final_r,
                    &vp,
                    &PERF_SCREENSHOT_BACKDROP_FINAL,
                )))
            }
        }
    } else {
        let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), eff_scale);
        GpuPixelSource::CpuRgba(Arc::from(fallback_screenshot(
            &mut final_r,
            &vp,
            &PERF_SCREENSHOT_BACKDROP_FINAL,
        )))
    };
    release_sub_renderer(default_font, default_size, final_r, uses_live_gpu);

    if let Some(ck) = full_cache_key {
        SUBTREE_CAPTURE_CACHE.with(|c| {
            c.borrow_mut().insert(
                ck,
                CapturedSubtree {
                    pixels: final_pixels.clone(),
                    phys_w,
                    phys_h,
                    scale: eff_scale,
                    is_srgb: sub_is_srgb,
                },
            );
        });
    }

    draw_gpu_blit_captured(
        renderer,
        dst_rect,
        final_pixels,
        phys_w,
        phys_h,
        clip_radii.unwrap_or([0.0; 4]),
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
    let meta = GPU_BACKDROP_STACK.with(|s| {
        s.borrow().last().map(|f| {
            (
                f.origin_x,
                f.origin_y,
                f.log_w,
                f.log_h,
                f.phys_w,
                f.phys_h,
                f.scale,
                f.is_srgb,
                f.uses_live_gpu,
                f.default_font,
                f.default_size,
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
        uses_live_gpu,
        default_font,
        default_size,
    )) = meta
    else {
        return false;
    };

    let Some((mut elem_r, elem_uses_live, _)) = acquire_sub_renderer(default_font, default_size)
    else {
        return false;
    };
    elem_r.reset(Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h)));
    elem_r.start_transformation(Transformation::translate(-ox, -oy));

    struct BlendSwapGuard<'a, R: 'static> {
        renderer: &'a mut R,
        saved: Option<iced_wgpu::Renderer>,
        ox: f32,
        oy: f32,
    }
    impl<R: 'static> Drop for BlendSwapGuard<'_, R> {
        fn drop(&mut self) {
            if let (Some(wgpu_r), Some(mut orig)) =
                (downcast_wgpu_mut(self.renderer), self.saved.take())
            {
                orig.start_transformation(Transformation::translate(-self.ox, -self.oy));
                std::mem::swap(wgpu_r, &mut orig);
            }
        }
    }
    impl<R: 'static> BlendSwapGuard<'_, R> {
        fn finish(mut self) -> iced_wgpu::Renderer {
            let mut orig = self.saved.take().expect("saved prior wgpu renderer");
            let wgpu_r = downcast_wgpu_mut(self.renderer).expect("checked wgpu renderer");
            std::mem::swap(wgpu_r, &mut orig);
            orig
        }
    }

    let mut prior_r = {
        let wgpu_r = downcast_wgpu_mut(renderer).expect("checked wgpu renderer");
        std::mem::replace(wgpu_r, elem_r)
    };
    prior_r.end_transformation();
    let dst_pixels = if uses_live_gpu {
        match present_live_gpu_offscreen(&mut prior_r, phys_w, phys_h, scale) {
            Some(tex) => GpuPixelSource::GpuTexture(tex),
            None => {
                let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale);
                GpuPixelSource::CpuRgba(Arc::from(fallback_screenshot(
                    &mut prior_r,
                    &vp,
                    &PERF_SCREENSHOT_MIX_BLEND,
                )))
            }
        }
    } else {
        let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale);
        GpuPixelSource::CpuRgba(Arc::from(fallback_screenshot(
            &mut prior_r,
            &vp,
            &PERF_SCREENSHOT_MIX_BLEND,
        )))
    };
    prior_r.reset(Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h)));

    let guard = BlendSwapGuard {
        renderer,
        saved: Some(prior_r),
        ox,
        oy,
    };

    draw_fn(guard.renderer, viewport);

    let mut captured_elem = guard.finish();
    captured_elem.end_transformation();
    let src_pixels = if elem_uses_live {
        match present_live_gpu_offscreen(&mut captured_elem, phys_w, phys_h, scale) {
            Some(tex) => GpuPixelSource::GpuTexture(tex),
            None => {
                let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale);
                GpuPixelSource::CpuRgba(Arc::from(fallback_screenshot(
                    &mut captured_elem,
                    &vp,
                    &PERF_SCREENSHOT_MIX_BLEND,
                )))
            }
        }
    } else {
        let vp = Viewport::with_physical_size(Size::new(phys_w, phys_h), scale);
        GpuPixelSource::CpuRgba(Arc::from(fallback_screenshot(
            &mut captured_elem,
            &vp,
            &PERF_SCREENSHOT_MIX_BLEND,
        )))
    };
    release_sub_renderer(default_font, default_size, captured_elem, elem_uses_live);

    let local_rect = Rectangle::new(Point::ORIGIN, Size::new(log_w, log_h));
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
        wgpu_r.start_transformation(Transformation::translate(-ox, -oy));
        let clips: Vec<Rectangle> = GPU_BACKDROP_STACK.with(|s| {
            s.borrow()
                .last()
                .map(|f| f.active_clips.clone())
                .unwrap_or_default()
        });
        for clip in clips {
            wgpu_r.start_layer(clip);
        }
    }
    GPU_BACKDROP_STACK.with(|s| {
        if let Some(top) = s.borrow_mut().last_mut() {
            top.flushed = None;
        }
    });
    true
}
