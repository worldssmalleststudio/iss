//! Validated WGSL compositor shaders and zero-`unsafe` 16-byte-aligned uniform packers.
//!
//! Strictly adheres to Iced 0.14's `wgpu::Limits { max_bind_groups: 2 }` constraint:
//! - `@group(0)`: Uniform buffer (`@binding(0)`) + filtering sampler (`@binding(1)`).
//! - `@group(1)`: Source texture(s) (`@binding(0)`, and optional `@binding(1)` for blend/backdrop).

/// Core textured blit + analytical rounded-rect SDF clip + group alpha WGSL shader.
///
/// Generates a 6-vertex fullscreen quad over the active `RenderPass` viewport (zero vertex buffer
/// required), maps sub-region UVs inside 64px-bucketed textures via `uv_rect`, computes crisp
/// per-corner rounded-rect SDF antialiasing (`[TL, TR, BR, BL]` in physical pixels), and applies
/// group `opacity` + `tint_color` in either straight-alpha, premultiplied-alpha, or solid-SDF mode.
pub const BLIT_SDF_WGSL: &str = r#"
struct BlitUniforms {
    uv_rect: vec4<f32>,
    border_radius: vec4<f32>,
    size_opacity_mode: vec4<f32>,
    tint_color: vec4<f32>,
}

@group(0) @binding(0) var<uniform> params: BlitUniforms;
@group(0) @binding(1) var u_sampler: sampler;
@group(1) @binding(0) var u_src: texture_2d<f32>;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) local_px: vec2<f32>,
}

fn quad_corner(vertex_index: u32) -> vec2<f32> {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 1.0),
    );
    return corners[vertex_index];
}

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;
    let corner = quad_corner(vertex_index);
    let ndc = vec2<f32>(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0);
    out.position = vec4<f32>(ndc, 0.0, 1.0);
    out.uv = mix(params.uv_rect.xy, params.uv_rect.zw, corner);
    out.local_px = corner * params.size_opacity_mode.xy;
    return out;
}

fn rounded_box_sdf(p: vec2<f32>, half_size: vec2<f32>, radii: vec4<f32>) -> f32 {
    let max_r = min(half_size.x, half_size.y);
    let clamped = clamp(radii, vec4<f32>(0.0), vec4<f32>(max_r));
    // radii: x = top-left, y = top-right, z = bottom-right, w = bottom-left
    let tb = select(
        vec2<f32>(clamped.x, clamped.w),
        vec2<f32>(clamped.y, clamped.z),
        p.x > 0.0,
    );
    let r = select(tb.x, tb.y, p.y > 0.0);
    let q = abs(p) - half_size + vec2<f32>(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - r;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let size = max(params.size_opacity_mode.xy, vec2<f32>(1.0, 1.0));
    let opacity = clamp(params.size_opacity_mode.z, 0.0, 1.0);
    let mode = params.size_opacity_mode.w;

    let half_size = size * 0.5;
    let p = input.local_px - half_size;
    let d = rounded_box_sdf(p, half_size, params.border_radius);
    let aa = clamp(0.5 - d, 0.0, 1.0);

    // Sample unconditionally in uniform control flow for strict WebGPU/WGSL compliance.
    let sampled = textureSample(u_src, u_sampler, input.uv);

    if (mode >= 0.75) {
        // Solid analytical rounded-rect SDF fill.
        return vec4<f32>(params.tint_color.rgb, params.tint_color.a * opacity * aa);
    }

    if (mode >= 0.25) {
        // Premultiplied-alpha textured blit.
        let factor = opacity * aa;
        return vec4<f32>(
            sampled.rgb * params.tint_color.rgb * factor,
            sampled.a * params.tint_color.a * factor,
        );
    }

    // Straight-alpha textured blit.
    return vec4<f32>(
        sampled.rgb * params.tint_color.rgb,
        sampled.a * params.tint_color.a * opacity * aa,
    );
}
"#;

/// 4x4 projective transform warp WGSL shader for CSS Transforms Level 2 (`rotate`, `scale`,
/// `skew`, `transform`, `transform-origin`, `perspective`, `perspective-origin`, `transform-3d`).
///
/// Strictly uses 2 bind groups (`@group(0)` 80-byte `TransformWarpUniforms` + linear sampler,
/// `@group(1)` 64px-bucketed captured subtree texture). Uses exact per-fragment inverse homography
/// (`u/w, v/w`) with `fwidth`-based analytical 1px edge antialiasing and premultiplied alpha output.
pub const TRANSFORM_WARP_WGSL: &str = r#"
struct TransformWarpUniforms {
    // Row-major 3x3 inverse homography mapping dst_uv [0..1] -> src_norm [0..1] (xyz used, w = 0)
    inv_row0: vec4<f32>,
    inv_row1: vec4<f32>,
    inv_row2: vec4<f32>,
    // (u_min, v_min, u_max, v_max) active sub-rect inside 64px-bucketed texture
    uv_rect: vec4<f32>,
    // (src_phys_w, src_phys_h, opacity, premultiplied_flag)
    src_size_opacity: vec4<f32>,
}

@group(0) @binding(0) var<uniform> params: TransformWarpUniforms;
@group(0) @binding(1) var u_sampler: sampler;
@group(1) @binding(0) var u_src: texture_2d<f32>;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) dst_uv: vec2<f32>,
}

fn quad_corner(vertex_index: u32) -> vec2<f32> {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 1.0),
    );
    return corners[vertex_index];
}

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;
    let corner = quad_corner(vertex_index);
    let ndc = vec2<f32>(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0);
    out.position = vec4<f32>(ndc, 0.0, 1.0);
    out.dst_uv = corner;
    return out;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let q = vec3<f32>(input.dst_uv.x, input.dst_uv.y, 1.0);
    let u = dot(params.inv_row0.xyz, q);
    let v = dot(params.inv_row1.xyz, q);
    let w = dot(params.inv_row2.xyz, q);

    let valid_w = w > 1e-5;
    let safe_w = select(1.0, w, valid_w);
    let src_norm = vec2<f32>(u / safe_w, v / safe_w);

    let src_size = max(params.src_size_opacity.xy, vec2<f32>(1.0, 1.0));
    let src_px = src_norm * src_size;
    let fw = max(fwidth(src_px), vec2<f32>(1e-4));
    let cov_min = clamp(src_px / fw + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    let cov_max = clamp((src_size - src_px) / fw + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    let edge_aa = cov_min.x * cov_min.y * cov_max.x * cov_max.y * f32(valid_w);

    // Clamp sample coordinates to valid texel centers [0.5, src_size - 0.5] so bucket padding never bleeds in
    let clamped_px = clamp(src_px, vec2<f32>(0.5), max(src_size - vec2<f32>(0.5), vec2<f32>(0.5)));
    let safe_norm = clamped_px / src_size;
    let tex_uv = mix(params.uv_rect.xy, params.uv_rect.zw, safe_norm);
    let sampled = textureSample(u_src, u_sampler, tex_uv);

    let opacity = clamp(params.src_size_opacity.z, 0.0, 1.0);
    let factor = opacity * edge_aa;
    if (params.src_size_opacity.w >= 0.5) {
        return sampled * factor;
    }
    return vec4<f32>(sampled.rgb * (sampled.a * factor), sampled.a * factor);
}
"#;

/// Blit shader mode selector packed into `BlitUniforms::mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlitMode {
    /// Sample straight-alpha RGBA8 texture (`mode = 0.0`).
    StraightTexture,
    /// Sample premultiplied-alpha offscreen texture (`mode = 0.5`).
    PremultipliedTexture,
    /// Analytical rounded-rect SDF fill using `tint_color` (`mode = 1.0`).
    SolidSdf,
}

impl BlitMode {
    #[inline]
    pub const fn as_f32(self) -> f32 {
        match self {
            Self::StraightTexture => 0.0,
            Self::PremultipliedTexture => 0.5,
            Self::SolidSdf => 1.0,
        }
    }
}

/// 64-byte WGSL uniform block matching `struct BlitUniforms` in [`BLIT_SDF_WGSL`].
///
/// Layout (strictly 16-byte aligned, zero implicit padding):
/// - `0..16`:  `uv_rect: [f32; 4]` (`[u_min, v_min, u_max, v_max]`)
/// - `16..32`: `border_radius: [f32; 4]` (`[tl, tr, br, bl]` in physical pixels)
/// - `32..48`: `[phys_width, phys_height, opacity, mode]`
/// - `48..64`: `tint_color: [f32; 4]` (`[r, g, b, a]`)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlitUniforms {
    pub uv_rect: [f32; 4],
    pub border_radius: [f32; 4],
    pub phys_size: [f32; 2],
    pub opacity: f32,
    pub mode: BlitMode,
    pub tint_color: [f32; 4],
}

impl BlitUniforms {
    /// Exact byte size in WGSL `var<uniform>` layout (`4 * 16 = 64 B`).
    pub const BYTE_SIZE: usize = 64;

    /// Constructs a textured blit uniform block with white identity tint.
    #[inline]
    pub const fn textured(
        uv_rect: [f32; 4],
        border_radius: [f32; 4],
        phys_size: [f32; 2],
        opacity: f32,
        premultiplied: bool,
    ) -> Self {
        Self {
            uv_rect,
            border_radius,
            phys_size,
            opacity,
            mode: if premultiplied {
                BlitMode::PremultipliedTexture
            } else {
                BlitMode::StraightTexture
            },
            tint_color: [1.0, 1.0, 1.0, 1.0],
        }
    }

    /// Constructs a solid analytical rounded-rect SDF fill uniform block.
    #[inline]
    pub const fn solid_sdf(
        color: [f32; 4],
        border_radius: [f32; 4],
        phys_size: [f32; 2],
        opacity: f32,
    ) -> Self {
        Self {
            uv_rect: [0.0, 0.0, 1.0, 1.0],
            border_radius,
            phys_size,
            opacity,
            mode: BlitMode::SolidSdf,
            tint_color: color,
        }
    }

    /// Packs this uniform block into little-endian bytes with zero `unsafe`.
    #[inline]
    pub fn to_bytes(&self) -> [u8; Self::BYTE_SIZE] {
        let words: [f32; 16] = [
            self.uv_rect[0],
            self.uv_rect[1],
            self.uv_rect[2],
            self.uv_rect[3],
            self.border_radius[0],
            self.border_radius[1],
            self.border_radius[2],
            self.border_radius[3],
            self.phys_size[0],
            self.phys_size[1],
            self.opacity,
            self.mode.as_f32(),
            self.tint_color[0],
            self.tint_color[1],
            self.tint_color[2],
            self.tint_color[3],
        ];
        pack_f32x16(words)
    }
}

/// 80-byte WGSL uniform block matching `struct TransformWarpUniforms` in [`TRANSFORM_WARP_WGSL`].
///
/// Layout (strictly 16-byte aligned, zero implicit padding):
/// - `0..16`:  `inv_row0: [f32; 4]` (row 0 of inverse homography `M_inv`, `w = 0`)
/// - `16..32`: `inv_row1: [f32; 4]` (row 1 of inverse homography `M_inv`, `w = 0`)
/// - `32..48`: `inv_row2: [f32; 4]` (row 2 of inverse homography `M_inv`, `w = 0`)
/// - `48..64`: `uv_rect: [f32; 4]` (`[u_min, v_min, u_max, v_max]` inside bucketed texture)
/// - `64..80`: `src_size_opacity: [f32; 4]` (`[src_phys_w, src_phys_h, opacity, premultiplied]`)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransformWarpUniforms {
    pub inv_homography: [f32; 9],
    pub uv_rect: [f32; 4],
    pub src_phys_size: [f32; 2],
    pub opacity: f32,
    pub premultiplied: bool,
}

impl TransformWarpUniforms {
    /// Exact byte size in WGSL `var<uniform>` layout (`5 * 16 = 80 B`).
    pub const BYTE_SIZE: usize = 80;

    /// Packs this uniform block into little-endian bytes with zero `unsafe`.
    #[inline]
    pub fn to_bytes(&self) -> [u8; Self::BYTE_SIZE] {
        let h = self.inv_homography;
        let words: [f32; 20] = [
            h[0],
            h[1],
            h[2],
            0.0,
            h[3],
            h[4],
            h[5],
            0.0,
            h[6],
            h[7],
            h[8],
            0.0,
            self.uv_rect[0],
            self.uv_rect[1],
            self.uv_rect[2],
            self.uv_rect[3],
            self.src_phys_size[0],
            self.src_phys_size[1],
            self.opacity,
            if self.premultiplied { 1.0 } else { 0.0 },
        ];
        let mut out = [0u8; Self::BYTE_SIZE];
        for (i, w) in words.into_iter().enumerate() {
            let base = i * 4;
            out[base..base + 4].copy_from_slice(&w.to_le_bytes());
        }
        out
    }
}

/// 80-byte WGSL uniform block scaffold for Milestone G3 4x4 projective transforms & zoom.
///
/// Layout (strictly 16-byte aligned):
/// - `0..64`:  `matrix: [[f32; 4]; 4]` (column-major 4x4 projective matrix)
/// - `64..80`: `origin_zoom_opacity: [f32; 4]` (`[origin_x, origin_y, zoom, opacity]`)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransformUniforms {
    pub matrix: [[f32; 4]; 4],
    pub origin_zoom_opacity: [f32; 4],
}

impl TransformUniforms {
    /// Exact byte size in WGSL `var<uniform>` layout (`5 * 16 = 80 B`).
    pub const BYTE_SIZE: usize = 80;

    pub const IDENTITY: Self = Self {
        matrix: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
        origin_zoom_opacity: [0.5, 0.5, 1.0, 1.0],
    };

    /// Packs this uniform block into little-endian bytes with zero `unsafe`.
    #[inline]
    pub fn to_bytes(&self) -> [u8; Self::BYTE_SIZE] {
        let mut out = [0u8; Self::BYTE_SIZE];
        let mut offset = 0usize;
        for col in self.matrix {
            for v in col {
                out[offset..offset + 4].copy_from_slice(&v.to_le_bytes());
                offset += 4;
            }
        }
        for v in self.origin_zoom_opacity {
            out[offset..offset + 4].copy_from_slice(&v.to_le_bytes());
            offset += 4;
        }
        out
    }
}

#[inline]
fn pack_f32x16(words: [f32; 16]) -> [u8; 64] {
    let mut out = [0u8; 64];
    for (i, w) in words.into_iter().enumerate() {
        let base = i * 4;
        out[base..base + 4].copy_from_slice(&w.to_le_bytes());
    }
    out
}

const _: () = assert!(BlitUniforms::BYTE_SIZE.is_multiple_of(16));
const _: () = assert!(TransformWarpUniforms::BYTE_SIZE.is_multiple_of(16));
const _: () = assert!(TransformUniforms::BYTE_SIZE.is_multiple_of(16));
