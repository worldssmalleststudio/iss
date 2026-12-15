//! Shared, VRAM-bounded, 64px-bucketed GPU offscreen texture pool with LRU frame eviction.
//!
//! Stored inside [`super::IssGpuPipeline`] (within `iced_wgpu::primitive::Storage`) so offscreen
//! render targets, bind groups, and samplers are allocated once and reused across frames with
//! zero per-frame pipeline recompiles and bounded laptop GPU memory.

use std::sync::atomic::{AtomicU64, Ordering};

use iced_wgpu::wgpu;

static NEXT_GPU_VIEW_ID: AtomicU64 = AtomicU64::new(16);

/// Allocates a globally unique, monotonic ABA-free ID for a GPU `wgpu::TextureView`.
#[inline]
pub(crate) fn next_view_id() -> u64 {
    NEXT_GPU_VIEW_ID.fetch_add(1, Ordering::Relaxed)
}

/// Default hard VRAM cap for pooled offscreen GPU textures (64 MiB).
pub const DEFAULT_MAX_VRAM_BYTES: usize = 64 * 1024 * 1024;
/// Default idle age (in frames) after which unused pooled textures are evicted.
pub const DEFAULT_MAX_IDLE_FRAMES: u64 = 8;
/// Idle grace window (in frames) after which unused `will-change` pinned slots unpin and evict.
pub const DEFAULT_MAX_PINNED_IDLE_FRAMES: u64 = 60;
/// Size-bucketing quantum in physical pixels to eliminate resize/animation texture churn.
pub const TEXTURE_BUCKET_QUANTUM: u32 = 64;
/// Maximum single offscreen texture dimension in physical pixels (matches HiDPI cap).
pub const MAX_TEXTURE_DIM: u32 = 4096;

/// Rounds a physical pixel dimension up to the nearest multiple of [`TEXTURE_BUCKET_QUANTUM`]
/// (clamped to `64..=MAX_TEXTURE_DIM`).
#[inline]
pub const fn bucket_dim(px: u32) -> u32 {
    let clamped = if px == 0 {
        1
    } else if px > MAX_TEXTURE_DIM {
        MAX_TEXTURE_DIM
    } else {
        px
    };
    clamped.div_ceil(TEXTURE_BUCKET_QUANTUM) * TEXTURE_BUCKET_QUANTUM
}

/// Computes physical pixel dimensions for a logical box at HiDPI `scale` (`1.0..=3.0`).
#[inline]
pub fn physical_size(logical_w: f32, logical_h: f32, scale: f32) -> (u32, u32) {
    let s = if scale.is_finite() {
        scale.clamp(1.0, 3.0)
    } else {
        1.0
    };
    let pw = (logical_w.max(1.0) * s)
        .ceil()
        .clamp(1.0, MAX_TEXTURE_DIM as f32) as u32;
    let ph = (logical_h.max(1.0) * s)
        .ceil()
        .clamp(1.0, MAX_TEXTURE_DIM as f32) as u32;
    (pw, ph)
}

/// Returns bytes per pixel for a `wgpu::TextureFormat` used by offscreen pool accounting.
#[inline]
pub const fn bytes_per_pixel(format: wgpu::TextureFormat) -> usize {
    match format {
        wgpu::TextureFormat::R8Unorm | wgpu::TextureFormat::R8Snorm => 1,
        wgpu::TextureFormat::Rg8Unorm | wgpu::TextureFormat::R16Float => 2,
        wgpu::TextureFormat::Rgba16Float => 8,
        wgpu::TextureFormat::Rgba32Float => 16,
        _ => 4,
    }
}

/// Snapshot of pool residency and cache efficiency counters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PoolStats {
    pub live_textures: usize,
    pub pinned_slots: usize,
    pub total_bytes: usize,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub frame_index: u64,
}

/// Pure-data slot descriptor for deterministic pool bucketing & LRU eviction accounting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AccountingSlot {
    id: u64,
    bucket_w: u32,
    bucket_h: u32,
    format: wgpu::TextureFormat,
    byte_size: usize,
    in_use: bool,
    last_used_frame: u64,
    /// Optional `will-change` pin key (`#180`) skipping idle-age eviction while respecting VRAM cap.
    pin_key: Option<u64>,
}

/// Deterministic, GPU-device-independent pool policy engine powering [`GpuTexturePool`].
///
/// Separating bucketing, reuse, idle-age eviction, and VRAM cap enforcement from raw `wgpu`
/// handles allows exact deterministic testing on any CI host (with or without a live GPU).
#[derive(Debug, Clone)]
pub struct PoolAccounting {
    slots: Vec<AccountingSlot>,
    next_id: u64,
    total_bytes: usize,
    max_vram_bytes: usize,
    max_idle_frames: u64,
    frame_index: u64,
    hits: u64,
    misses: u64,
    evictions: u64,
}

impl PoolAccounting {
    pub fn new(max_vram_bytes: usize, max_idle_frames: u64) -> Self {
        Self {
            slots: Vec::new(),
            next_id: 1,
            total_bytes: 0,
            max_vram_bytes: max_vram_bytes.max(64 * 64 * 4),
            max_idle_frames,
            frame_index: 0,
            hits: 0,
            misses: 0,
            evictions: 0,
        }
    }

    #[inline]
    pub fn stats(&self) -> PoolStats {
        PoolStats {
            live_textures: self.slots.len(),
            pinned_slots: self.slots.iter().filter(|s| s.pin_key.is_some()).count(),
            total_bytes: self.total_bytes,
            hits: self.hits,
            misses: self.misses,
            evictions: self.evictions,
            frame_index: self.frame_index,
        }
    }

    /// Returns the number of currently pinned (`will-change`) pooled slots.
    #[inline]
    pub fn pinned_slots(&self) -> usize {
        self.slots.iter().filter(|s| s.pin_key.is_some()).count()
    }

    /// Releases any `will-change` pin held by `pin_key` so the slot re-enters normal LRU aging.
    pub fn unpin(&mut self, pin_key: u64) {
        for slot in &mut self.slots {
            if slot.pin_key == Some(pin_key) {
                slot.pin_key = None;
            }
        }
    }

    /// Acquires a pooled slot index for `(req_w, req_h, format)`.
    ///
    /// Returns `(slot_index, bucket_w, bucket_h, was_hit)`.
    #[inline]
    pub fn acquire_slot(
        &mut self,
        req_w: u32,
        req_h: u32,
        format: wgpu::TextureFormat,
    ) -> (usize, u32, u32, bool) {
        self.acquire_slot_pinned(req_w, req_h, format, None)
    }

    /// Acquires a pooled slot index for `(req_w, req_h, format)` with optional CSS `will-change`
    /// surface pinning (`#180`).
    ///
    /// When `pin_key` is `Some(k)`, the slot is promoted and skips normal idle-age eviction while
    /// still strictly obeying the hard `max_vram_bytes` safety ceiling.
    pub fn acquire_slot_pinned(
        &mut self,
        req_w: u32,
        req_h: u32,
        format: wgpu::TextureFormat,
        pin_key: Option<u64>,
    ) -> (usize, u32, u32, bool) {
        let bw = bucket_dim(req_w);
        let bh = bucket_dim(req_h);

        // 1. If pinned, prefer the exact previously pinned slot for this layer.
        if let Some(pk) = pin_key {
            if let Some((idx, slot)) = self.slots.iter_mut().enumerate().find(|(_, s)| {
                !s.in_use
                    && s.pin_key == Some(pk)
                    && s.bucket_w == bw
                    && s.bucket_h == bh
                    && s.format == format
            }) {
                slot.in_use = true;
                slot.last_used_frame = self.frame_index;
                self.hits += 1;
                return (idx, bw, bh, true);
            }
        }

        // 2. Otherwise reuse any unpinned free slot of matching bucket + format.
        if let Some((idx, slot)) = self.slots.iter_mut().enumerate().find(|(_, s)| {
            !s.in_use
                && s.pin_key.is_none()
                && s.bucket_w == bw
                && s.bucket_h == bh
                && s.format == format
        }) {
            slot.in_use = true;
            slot.last_used_frame = self.frame_index;
            if pin_key.is_some() {
                slot.pin_key = pin_key;
            }
            self.hits += 1;
            return (idx, bw, bh, true);
        }

        let byte_size = (bw as usize)
            .saturating_mul(bh as usize)
            .saturating_mul(bytes_per_pixel(format));
        let id = self.next_id;
        self.next_id += 1;
        let idx = self.slots.len();
        self.slots.push(AccountingSlot {
            id,
            bucket_w: bw,
            bucket_h: bh,
            format,
            byte_size,
            in_use: true,
            last_used_frame: self.frame_index,
            pin_key,
        });
        self.total_bytes = self.total_bytes.saturating_add(byte_size);
        self.misses += 1;
        (idx, bw, bh, false)
    }

    /// Marks all slots free at frame end, advances `frame_index`, and returns the list
    /// of slot indices evicted due to idle age or VRAM budget pressure.
    ///
    /// Callers MUST apply the returned indices sequentially via `Vec::remove(idx)` on parallel
    /// GPU resource vecs (never `swap_remove`, because step 2 VRAM-cap evictions are not
    /// guaranteed to be in descending index order).
    pub fn end_frame_evictions(&mut self) -> Vec<usize> {
        for slot in &mut self.slots {
            slot.in_use = false;
        }
        self.frame_index += 1;

        let mut evicted_indices = Vec::new();

        // 1. Expire stale `will-change` pins after 60 idle unused frames, and evict unpinned
        //    slots that have been idle longer than `max_idle_frames`.
        let max_pinned_idle = self.max_idle_frames.max(DEFAULT_MAX_PINNED_IDLE_FRAMES);
        let mut i = self.slots.len();
        while i > 0 {
            i -= 1;
            let age = self.frame_index.saturating_sub(self.slots[i].last_used_frame);
            if !self.slots[i].in_use
                && self.slots[i].pin_key.is_some()
                && age > max_pinned_idle
            {
                self.slots[i].pin_key = None;
            }
            if !self.slots[i].in_use
                && self.slots[i].pin_key.is_none()
                && age > self.max_idle_frames
            {
                let removed = self.slots.remove(i);
                self.total_bytes = self.total_bytes.saturating_sub(removed.byte_size);
                self.evictions += 1;
                evicted_indices.push(i);
            }
        }

        // 2. Enforce strict VRAM cap (64 MiB default) by evicting least-recently-used unpinned
        //    slots first, and only evicting oldest pinned slots if VRAM still exceeds the ceiling.
        while self.total_bytes > self.max_vram_bytes {
            let oldest = self
                .slots
                .iter()
                .enumerate()
                .filter(|(_, s)| !s.in_use)
                .min_by_key(|(_, s)| (s.pin_key.is_some(), s.last_used_frame, s.id))
                .map(|(idx, _)| idx);
            let Some(idx) = oldest else {
                break;
            };
            let removed = self.slots.remove(idx);
            self.total_bytes = self.total_bytes.saturating_sub(removed.byte_size);
            self.evictions += 1;
            evicted_indices.push(idx);
        }

        evicted_indices
    }
}

impl Default for PoolAccounting {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_VRAM_BYTES, DEFAULT_MAX_IDLE_FRAMES)
    }
}

/// Live GPU texture + view + prebuilt `@group(1)` bind group owned by [`GpuTexturePool`].
pub struct PooledGpuTexture {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub view_id: u64,
    pub bind_group: wgpu::BindGroup,
    pub bucket_w: u32,
    pub bucket_h: u32,
    pub format: wgpu::TextureFormat,
}

/// Handle returned by [`GpuTexturePool::acquire`] pointing into the pool's active slot array.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PooledTextureHandle {
    pub index: usize,
    pub bucket_w: u32,
    pub bucket_h: u32,
}

/// VRAM-bounded, size-bucketed GPU offscreen texture pool stored inside `IssGpuPipeline`.
pub struct GpuTexturePool {
    accounting: PoolAccounting,
    resources: Vec<PooledGpuTexture>,
}

impl GpuTexturePool {
    pub fn new(max_vram_bytes: usize, max_idle_frames: u64) -> Self {
        Self {
            accounting: PoolAccounting::new(max_vram_bytes, max_idle_frames),
            resources: Vec::new(),
        }
    }

    #[inline]
    pub fn stats(&self) -> PoolStats {
        self.accounting.stats()
    }

    /// Returns the number of currently pinned (`will-change`) GPU textures in the pool.
    #[inline]
    pub fn pinned_slots(&self) -> usize {
        self.accounting.pinned_slots()
    }

    /// Releases any `will-change` pin associated with `pin_key`.
    #[inline]
    pub fn unpin(&mut self, pin_key: u64) {
        self.accounting.unpin(pin_key);
    }

    /// Acquires a reusable GPU texture sized to the 64px bucket covering `(req_w, req_h)`.
    ///
    /// Allocates a new `wgpu::Texture` + `TextureView` + `@group(1)` `BindGroup` only on a
    /// cache miss; cache hits perform zero GPU allocations.
    #[inline]
    pub fn acquire(
        &mut self,
        device: &wgpu::Device,
        texture_layout: &wgpu::BindGroupLayout,
        req_w: u32,
        req_h: u32,
        format: wgpu::TextureFormat,
    ) -> PooledTextureHandle {
        self.acquire_pinned(device, texture_layout, req_w, req_h, format, None)
    }

    /// Acquires a reusable GPU texture with optional CSS `will-change` surface pinning (`#180`).
    pub fn acquire_pinned(
        &mut self,
        device: &wgpu::Device,
        texture_layout: &wgpu::BindGroupLayout,
        req_w: u32,
        req_h: u32,
        format: wgpu::TextureFormat,
        pin_key: Option<u64>,
    ) -> PooledTextureHandle {
        let (index, bucket_w, bucket_h, hit) =
            self.accounting
                .acquire_slot_pinned(req_w, req_h, format, pin_key);
        if !hit {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("iss::gpu pooled offscreen texture"),
                size: wgpu::Extent3d {
                    width: bucket_w,
                    height: bucket_h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let view_id = next_view_id();
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("iss::gpu pooled texture bind group"),
                layout: texture_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                }],
            });
            debug_assert_eq!(index, self.resources.len());
            self.resources.push(PooledGpuTexture {
                texture,
                view,
                view_id,
                bind_group,
                bucket_w,
                bucket_h,
                format,
            });
        }
        PooledTextureHandle {
            index,
            bucket_w,
            bucket_h,
        }
    }

    #[inline]
    pub fn get(&self, handle: PooledTextureHandle) -> Option<&PooledGpuTexture> {
        self.resources.get(handle.index)
    }

    /// Releases all frame-transient texture acquisitions and runs idle-age + VRAM-cap LRU eviction.
    pub fn end_frame(&mut self) {
        let evicted = self.accounting.end_frame_evictions();
        for idx in evicted {
            let _ = self.resources.remove(idx);
        }
    }
}

impl Default for GpuTexturePool {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_VRAM_BYTES, DEFAULT_MAX_IDLE_FRAMES)
    }
}
