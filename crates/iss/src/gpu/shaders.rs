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
    let size = max(half_size * 2.0, vec2<f32>(1e-4, 1e-4));
    var r = max(radii, vec4<f32>(0.0));
    var f = 1.0;
    if (r.x + r.y > 0.0) { f = min(f, size.x / (r.x + r.y)); }
    if (r.w + r.z > 0.0) { f = min(f, size.x / (r.w + r.z)); }
    if (r.x + r.w > 0.0) { f = min(f, size.y / (r.x + r.w)); }
    if (r.y + r.z > 0.0) { f = min(f, size.y / (r.y + r.z)); }
    if (f < 1.0) { r = r * max(f, 0.0); }
    let local = p + half_size;
    if (local.x < r.x && local.y < r.x && r.x > 0.0) {
        return length(vec2<f32>(r.x - local.x, r.x - local.y)) - r.x;
    }
    if (local.x > size.x - r.y && local.y < r.y && r.y > 0.0) {
        return length(vec2<f32>(local.x - (size.x - r.y), r.y - local.y)) - r.y;
    }
    if (local.x > size.x - r.z && local.y > size.y - r.z && r.z > 0.0) {
        return length(vec2<f32>(local.x - (size.x - r.z), local.y - (size.y - r.z))) - r.z;
    }
    if (local.x < r.w && local.y > size.y - r.w && r.w > 0.0) {
        return length(vec2<f32>(r.w - local.x, local.y - (size.y - r.w))) - r.w;
    }
    let d = abs(p) - half_size;
    return min(max(d.x, d.y), 0.0) + length(max(d, vec2<f32>(0.0)));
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
    // Clamp per-fragment to valid texel centers inside `params.uv_rect` so upscaled bucketed
    // textures (e.g. downscaled blurs) never bleed into bucket padding without zooming UVs.
    let src_dims = vec2<f32>(textureDimensions(u_src));
    let half_tex = vec2<f32>(0.5, 0.5) / max(src_dims, vec2<f32>(1.0, 1.0));
    let rect_lo = min(params.uv_rect.xy, params.uv_rect.zw);
    let rect_hi = max(params.uv_rect.xy, params.uv_rect.zw);
    let uv_lo = rect_lo + half_tex;
    let uv_hi = max(rect_hi - half_tex, uv_lo);
    let sample_uv = clamp(input.uv, uv_lo, uv_hi);
    let sampled = textureSample(u_src, u_sampler, sample_uv);

    if (mode >= 1.25) {
        // Premultiplied-alpha textured blit with SDF rounded clip anchored to an offset box:
        // `tint_color` packs `(sdf_off_x, sdf_off_y, sdf_w, sdf_h)` in physical pixels relative
        // to this quad's top-left corner (`inner_bounds.xy - clip_bounds.xy`).
        let sdf_size = max(params.tint_color.zw, vec2<f32>(1.0, 1.0));
        let sdf_half = sdf_size * 0.5;
        let sdf_p = (input.local_px - params.tint_color.xy) - sdf_half;
        let sdf_d = rounded_box_sdf(sdf_p, sdf_half, params.border_radius);
        let sdf_aa = clamp(0.5 - sdf_d, 0.0, 1.0);
        let factor = opacity * sdf_aa;
        return vec4<f32>(sampled.rgb * factor, sampled.a * factor);
    }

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

fn eval_warp_tap(uv: vec2<f32>, src_size: vec2<f32>, fw_src: vec2<f32>) -> vec4<f32> {
    let q = vec3<f32>(uv.x, uv.y, 1.0);
    let u = dot(params.inv_row0.xyz, q);
    let v = dot(params.inv_row1.xyz, q);
    let w = dot(params.inv_row2.xyz, q);

    let valid_w = w > 1e-5;
    let safe_w = select(1.0, w, valid_w);
    let src_norm = vec2<f32>(u / safe_w, v / safe_w);

    let src_px = src_norm * src_size;
    let cov_min = clamp(src_px / fw_src + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    let cov_max = clamp((src_size - src_px) / fw_src + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    let edge_aa = cov_min.x * cov_min.y * cov_max.x * cov_max.y * f32(valid_w);

    // Clamp sample coordinates to valid texel centers [0.5, src_size - 0.5] so bucket padding never bleeds in
    let clamped_px = clamp(src_px, vec2<f32>(0.5), max(src_size - vec2<f32>(0.5), vec2<f32>(0.5)));
    let safe_norm = clamped_px / src_size;
    let tex_uv = mix(params.uv_rect.xy, params.uv_rect.zw, safe_norm);
    let sampled = textureSample(u_src, u_sampler, tex_uv);
    let premul = select(
        vec4<f32>(sampled.rgb * sampled.a, sampled.a),
        sampled,
        params.src_size_opacity.w >= 0.5,
    );
    return premul * edge_aa;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let src_size = max(params.src_size_opacity.xy, vec2<f32>(1.0, 1.0));
    let duv_dx = dpdx(input.dst_uv);
    let duv_dy = dpdy(input.dst_uv);

    // Compute half-pixel source derivative for smooth 4-tap RGSS edge coverage AA.
    let qc = vec3<f32>(input.dst_uv.x, input.dst_uv.y, 1.0);
    let wc = dot(params.inv_row2.xyz, qc);
    let safe_wc = select(1.0, wc, wc > 1e-5);
    let center_px = vec2<f32>(
        dot(params.inv_row0.xyz, qc) / safe_wc,
        dot(params.inv_row1.xyz, qc) / safe_wc,
    ) * src_size;
    let fw_src = max(fwidth(center_px) * 0.5, vec2<f32>(1e-4));

    // 4-tap Rotated-Grid Supersampling (RGSS) eliminates 2x-source Nyquist stair-stepping
    // along diagonal, skewed, and 3D perspective card borders and rounded arcs.
    let t0 = eval_warp_tap(input.dst_uv + duv_dx * -0.375 + duv_dy * -0.125, src_size, fw_src);
    let t1 = eval_warp_tap(input.dst_uv + duv_dx *  0.125 + duv_dy * -0.375, src_size, fw_src);
    let t2 = eval_warp_tap(input.dst_uv + duv_dx * -0.125 + duv_dy *  0.375, src_size, fw_src);
    let t3 = eval_warp_tap(input.dst_uv + duv_dx *  0.375 + duv_dy *  0.125, src_size, fw_src);

    let opacity = clamp(params.src_size_opacity.z, 0.0, 1.0);
    return (t0 + t1 + t2 + t3) * (0.25 * opacity);
}
"#;

/// Single-pass CSS Masking Level 1 composite shader (strictly 2 bind groups).
///
/// Bind groups:
/// - `@group(0) @binding(0)`: `MaskCompositeUniforms` (64 bytes, 16-byte aligned)
/// - `@group(0) @binding(1)`: linear `sampler`
/// - `@group(1) @binding(0)`: `u_src` (`texture_2d<f32>`, captured subtree RGBA8)
/// - `@group(1) @binding(1)`: `u_mask` (`texture_2d<f32>`, pooled `R8Unorm` scalar mask field)
pub const MASK_COMPOSITE_WGSL: &str = r#"
struct MaskCompositeUniforms {
    src_uv_rect: vec4<f32>,
    mask_uv_rect: vec4<f32>,
    // (opacity, premultiplied_flag, 0.0, 0.0)
    opacity_premul: vec4<f32>,
    _pad: vec4<f32>,
}

@group(0) @binding(0) var<uniform> params: MaskCompositeUniforms;
@group(0) @binding(1) var u_sampler: sampler;
@group(1) @binding(0) var u_src: texture_2d<f32>;
@group(1) @binding(1) var u_mask: texture_2d<f32>;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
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
    out.uv = corner;
    return out;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let src_dims = vec2<f32>(textureDimensions(u_src));
    let src_half_tex = vec2<f32>(0.5, 0.5) / max(src_dims, vec2<f32>(1.0, 1.0));
    let raw_src_uv = mix(params.src_uv_rect.xy, params.src_uv_rect.zw, input.uv);
    let src_uv_lo = params.src_uv_rect.xy + src_half_tex;
    let src_uv_hi = max(params.src_uv_rect.zw - src_half_tex, src_uv_lo);
    let src_uv = clamp(raw_src_uv, src_uv_lo, src_uv_hi);

    let mask_dims = vec2<f32>(textureDimensions(u_mask));
    let mask_half_tex = vec2<f32>(0.5, 0.5) / max(mask_dims, vec2<f32>(1.0, 1.0));
    let raw_mask_uv = mix(params.mask_uv_rect.xy, params.mask_uv_rect.zw, input.uv);
    let mask_uv_lo = params.mask_uv_rect.xy + mask_half_tex;
    let mask_uv_hi = max(params.mask_uv_rect.zw - mask_half_tex, mask_uv_lo);
    let mask_uv = clamp(raw_mask_uv, mask_uv_lo, mask_uv_hi);

    let src = textureSample(u_src, u_sampler, src_uv);
    let mask_a = textureSample(u_mask, u_sampler, mask_uv).r;
    let factor = clamp(params.opacity_premul.x, 0.0, 1.0) * mask_a;
    if (params.opacity_premul.y >= 0.5) {
        return src * factor;
    }
    return vec4<f32>(src.rgb * (src.a * factor), src.a * factor);
}
"#;

/// Single-pass W3C Compositing & Blending Level 1/2 shader supporting all 18 `mix-blend-mode`s
/// (strictly 2 bind groups).
///
/// Bind groups:
/// - `@group(0) @binding(0)`: `MixBlendUniforms` (64 bytes, 16-byte aligned)
/// - `@group(0) @binding(1)`: linear `sampler`
/// - `@group(1) @binding(0)`: `u_src` (`texture_2d<f32>`, blended element RGBA8)
/// - `@group(1) @binding(1)`: `u_dst` (`texture_2d<f32>`, captured backdrop RGBA8)
pub const MIX_BLEND_WGSL: &str = r#"
struct MixBlendUniforms {
    src_uv_rect: vec4<f32>,
    dst_uv_rect: vec4<f32>,
    // (mode_id 1..=18, target_is_srgb, src_is_srgb, dst_is_srgb)
    mode_flags: vec4<f32>,
    _pad: vec4<f32>,
}

@group(0) @binding(0) var<uniform> params: MixBlendUniforms;
@group(0) @binding(1) var u_sampler: sampler;
@group(1) @binding(0) var u_src: texture_2d<f32>;
@group(1) @binding(1) var u_dst: texture_2d<f32>;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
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
    out.uv = corner;
    return out;
}

fn lin_to_srgb_ch(x: f32) -> f32 {
    let c = clamp(x, 0.0, 1.0);
    if (c <= 0.0031308) {
        return c * 12.92;
    }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}

fn lin_to_srgb(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(lin_to_srgb_ch(c.r), lin_to_srgb_ch(c.g), lin_to_srgb_ch(c.b));
}

fn srgb_to_lin_ch(x: f32) -> f32 {
    let c = clamp(x, 0.0, 1.0);
    if (c <= 0.04045) {
        return c / 12.92;
    }
    return pow((c + 0.055) / 1.055, 2.4);
}

fn srgb_to_lin(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_to_lin_ch(c.r), srgb_to_lin_ch(c.g), srgb_to_lin_ch(c.b));
}

fn blend_lum(c: vec3<f32>) -> f32 {
    return 0.3 * c.r + 0.59 * c.g + 0.11 * c.b;
}

fn blend_clip_color(c_in: vec3<f32>) -> vec3<f32> {
    var c = c_in;
    let l = blend_lum(c);
    let n = min(c.r, min(c.g, c.b));
    let x = max(c.r, max(c.g, c.b));
    if (n < 0.0) {
        let denom = max(l - n, 1e-6);
        c = vec3<f32>(l) + ((c - vec3<f32>(l)) * l) / denom;
    }
    if (x > 1.0) {
        let denom = max(x - l, 1e-6);
        c = vec3<f32>(l) + ((c - vec3<f32>(l)) * (1.0 - l)) / denom;
    }
    return clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn blend_set_lum(c: vec3<f32>, l: f32) -> vec3<f32> {
    let d = l - blend_lum(c);
    return blend_clip_color(c + vec3<f32>(d));
}

fn blend_sat(c: vec3<f32>) -> f32 {
    return max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b));
}

fn blend_set_sat(c: vec3<f32>, s: f32) -> vec3<f32> {
    let c_min = min(c.r, min(c.g, c.b));
    let c_max = max(c.r, max(c.g, c.b));
    let span = c_max - c_min;
    if (span <= 1e-6) {
        return vec3<f32>(0.0);
    }
    return ((c - vec3<f32>(c_min)) * s) / span;
}

fn ch_hard_light(cb: f32, cs: f32) -> f32 {
    if (cs <= 0.5) {
        return cb * (2.0 * cs);
    }
    let s2 = 2.0 * cs - 1.0;
    return cb + s2 - cb * s2;
}

fn ch_soft_light(cb: f32, cs: f32) -> f32 {
    if (cs <= 0.5) {
        return cb - (1.0 - 2.0 * cs) * cb * (1.0 - cb);
    }
    var d: f32;
    if (cb <= 0.25) {
        d = ((16.0 * cb - 12.0) * cb + 4.0) * cb;
    } else {
        d = sqrt(max(cb, 0.0));
    }
    return cb + (2.0 * cs - 1.0) * (d - cb);
}

fn ch_color_dodge(cb: f32, cs: f32) -> f32 {
    if (cb <= 0.0) {
        return 0.0;
    }
    if (cs >= 1.0) {
        return 1.0;
    }
    return min(cb / max(1.0 - cs, 1e-6), 1.0);
}

fn ch_color_burn(cb: f32, cs: f32) -> f32 {
    if (cb >= 1.0) {
        return 1.0;
    }
    if (cs <= 0.0) {
        return 0.0;
    }
    return 1.0 - min((1.0 - cb) / max(cs, 1e-6), 1.0);
}

fn blend_rgb_core(mode_id: i32, cb: vec3<f32>, cs: vec3<f32>) -> vec3<f32> {
    switch (mode_id) {
        case 2: { return cb * cs; } // Multiply
        case 3: { return cb + cs - cb * cs; } // Screen
        case 4: { // Overlay
            return vec3<f32>(
                ch_hard_light(cs.r, cb.r),
                ch_hard_light(cs.g, cb.g),
                ch_hard_light(cs.b, cb.b),
            );
        }
        case 5: { return min(cb, cs); } // Darken
        case 6: { return max(cb, cs); } // Lighten
        case 7: { // ColorDodge
            return vec3<f32>(
                ch_color_dodge(cb.r, cs.r),
                ch_color_dodge(cb.g, cs.g),
                ch_color_dodge(cb.b, cs.b),
            );
        }
        case 8: { // ColorBurn
            return vec3<f32>(
                ch_color_burn(cb.r, cs.r),
                ch_color_burn(cb.g, cs.g),
                ch_color_burn(cb.b, cs.b),
            );
        }
        case 9: { // HardLight
            return vec3<f32>(
                ch_hard_light(cb.r, cs.r),
                ch_hard_light(cb.g, cs.g),
                ch_hard_light(cb.b, cs.b),
            );
        }
        case 10: { // SoftLight
            return vec3<f32>(
                ch_soft_light(cb.r, cs.r),
                ch_soft_light(cb.g, cs.g),
                ch_soft_light(cb.b, cs.b),
            );
        }
        case 11: { return abs(cb - cs); } // Difference
        case 12: { return cb + cs - 2.0 * cb * cs; } // Exclusion
        case 13: { return blend_set_lum(blend_set_sat(cs, blend_sat(cb)), blend_lum(cb)); } // Hue
        case 14: { return blend_set_lum(blend_set_sat(cb, blend_sat(cs)), blend_lum(cb)); } // Saturation
        case 15: { return blend_set_lum(cs, blend_lum(cb)); } // Color
        case 16: { return blend_set_lum(cb, blend_lum(cs)); } // Luminosity
        default: { return cs; } // Normal (1)
    }
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let src_uv = mix(params.src_uv_rect.xy, params.src_uv_rect.zw, input.uv);
    let dst_uv = mix(params.dst_uv_rect.xy, params.dst_uv_rect.zw, input.uv);
    let src_raw = textureSample(u_src, u_sampler, src_uv);
    let dst_raw = textureSample(u_dst, u_sampler, dst_uv);

    let as_ = clamp(src_raw.a, 0.0, 1.0);
    if (as_ <= 1e-5) {
        if (abs(params.mode_flags.w - params.mode_flags.y) < 0.5) {
            return dst_raw;
        }
        let ab0 = clamp(dst_raw.a, 0.0, 1.0);
        if (ab0 <= 1e-5) {
            return vec4<f32>(0.0);
        }
        let d_lin = clamp(dst_raw.rgb / max(ab0, 1e-6), vec3<f32>(0.0), vec3<f32>(1.0));
        let d_srgb = select(d_lin, lin_to_srgb(d_lin), params.mode_flags.w >= 0.5);
        let d_out = select(d_srgb, srgb_to_lin(d_srgb), params.mode_flags.y >= 0.5);
        return vec4<f32>(d_out * ab0, ab0);
    }
    let ab = clamp(dst_raw.a, 0.0, 1.0);

    let src_straight_lin = clamp(src_raw.rgb / max(as_, 1e-6), vec3<f32>(0.0), vec3<f32>(1.0));
    let dst_straight_lin = select(
        vec3<f32>(0.0),
        clamp(dst_raw.rgb / max(ab, 1e-6), vec3<f32>(0.0), vec3<f32>(1.0)),
        ab > 1e-5,
    );

    let cs = select(src_straight_lin, lin_to_srgb(src_straight_lin), params.mode_flags.z >= 0.5);
    let cb = select(dst_straight_lin, lin_to_srgb(dst_straight_lin), params.mode_flags.w >= 0.5);

    let mode_id = i32(round(params.mode_flags.x));
    var out_srgb: vec3<f32>;
    var ao: f32;

    if (mode_id == 18) {
        // PlusLighter
        ao = min(as_ + ab, 1.0);
        if (ao <= 1e-6) {
            return vec4<f32>(0.0);
        }
        out_srgb = clamp(min(cs * as_ + cb * ab, vec3<f32>(1.0)) / ao, vec3<f32>(0.0), vec3<f32>(1.0));
    } else if (mode_id == 17) {
        // PlusDarker
        ao = min(as_ + ab, 1.0);
        if (ao <= 1e-6) {
            return vec4<f32>(0.0);
        }
        let prem = clamp(
            vec3<f32>(ao) - ((vec3<f32>(as_) - cs * as_) + (vec3<f32>(ab) - cb * ab)),
            vec3<f32>(0.0),
            vec3<f32>(ao),
        );
        out_srgb = clamp(prem / ao, vec3<f32>(0.0), vec3<f32>(1.0));
    } else {
        ao = clamp(as_ + ab * (1.0 - as_), 0.0, 1.0);
        if (ao <= 1e-6) {
            return vec4<f32>(0.0);
        }
        let b = blend_rgb_core(mode_id, cb, cs);
        let cr = (1.0 - ab) * cs + ab * b;
        out_srgb = clamp((as_ * cr + ab * (1.0 - as_) * cb) / ao, vec3<f32>(0.0), vec3<f32>(1.0));
    }

    let out_rgb = select(out_srgb, srgb_to_lin(out_srgb), params.mode_flags.y >= 0.5);
    return vec4<f32>(out_rgb * ao, ao);
}
"#;

/// Separable 1D Gaussian blur shader for GPU `text-shadow` (G4) and `blur-*`/`drop-shadow-*`/
/// `backdrop-blur-*` (G5), strictly 2 bind groups.
///
/// Bind groups:
/// - `@group(0) @binding(0)`: `GaussianBlurUniforms` (64 bytes, 16-byte aligned)
/// - `@group(0) @binding(1)`: linear `sampler`
/// - `@group(1) @binding(0)`: `u_src` (`texture_2d<f32>`)
pub const GAUSSIAN_BLUR_WGSL: &str = r#"
struct GaussianBlurUniforms {
    // (u_min, v_min, u_max, v_max) active sub-rect inside bucketed texture
    uv_rect: vec4<f32>,
    // (step_u, step_v, sigma_px, radius_px)
    dir_sigma_radius: vec4<f32>,
    // Shadow tint color (r, g, b, a) in target color space when tint_mode >= 0.5
    tint_color: vec4<f32>,
    // (tint_mode, clamp_edge, shift_u, shift_v)
    mode_flags: vec4<f32>,
}

@group(0) @binding(0) var<uniform> params: GaussianBlurUniforms;
@group(0) @binding(1) var u_sampler: sampler;
@group(1) @binding(0) var u_src: texture_2d<f32>;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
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
    out.uv = corner;
    return out;
}

fn mirror_coord(v: f32, lo: f32, hi: f32) -> f32 {
    let span = max(hi - lo, 1e-6);
    let rel = v - lo;
    let period = 2.0 * span;
    let m = rel - period * floor(rel / period);
    let reflected = select(m, period - m, m > span);
    return clamp(lo + reflected, lo, hi);
}

fn sample_blur_1d(
    coord: f32,
    fixed_other: f32,
    horiz: bool,
    lo_rect: f32,
    hi_rect: f32,
    lo_safe: f32,
    hi_safe: f32,
    edge_mode: f32,
) -> vec4<f32> {
    var s_coord: f32;
    if (edge_mode >= 1.5) {
        // Skia `SkTileMode::kMirror` reflection about outer rect edges `[lo_rect, hi_rect]`,
        // clamped to `[lo_safe, hi_safe]` so bucket padding never bleeds in.
        s_coord = clamp(mirror_coord(coord, lo_rect, hi_rect), lo_safe, hi_safe);
    } else if (edge_mode >= 0.5) {
        s_coord = clamp(coord, lo_safe, hi_safe);
    } else {
        if (coord < lo_rect || coord > hi_rect) {
            return vec4<f32>(0.0);
        }
        s_coord = clamp(coord, lo_safe, hi_safe);
    }
    let uv = select(vec2<f32>(fixed_other, s_coord), vec2<f32>(s_coord, fixed_other), horiz);
    return textureSampleLevel(u_src, u_sampler, uv, 0.0);
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let src_dims = vec2<f32>(textureDimensions(u_src));
    let half_tex = vec2<f32>(0.5, 0.5) / max(src_dims, vec2<f32>(1.0, 1.0));
    let uv_min_safe = params.uv_rect.xy + half_tex;
    let uv_max_safe = max(params.uv_rect.zw - half_tex, uv_min_safe);

    // 4-tap bilinear quad box-downsample mode (exact 2x2 / 4x4 prefilter before separable blur).
    if (params.dir_sigma_radius.w < -0.5) {
        let center = mix(params.uv_rect.xy, params.uv_rect.zw, input.uv);
        let off = abs(params.dir_sigma_radius.xy);
        let s0 = textureSampleLevel(
            u_src,
            u_sampler,
            clamp(center + vec2<f32>(-off.x, -off.y), uv_min_safe, uv_max_safe),
            0.0,
        );
        let s1 = textureSampleLevel(
            u_src,
            u_sampler,
            clamp(center + vec2<f32>(off.x, -off.y), uv_min_safe, uv_max_safe),
            0.0,
        );
        let s2 = textureSampleLevel(
            u_src,
            u_sampler,
            clamp(center + vec2<f32>(-off.x, off.y), uv_min_safe, uv_max_safe),
            0.0,
        );
        let s3 = textureSampleLevel(
            u_src,
            u_sampler,
            clamp(center + vec2<f32>(off.x, off.y), uv_min_safe, uv_max_safe),
            0.0,
        );
        return (s0 + s1 + s2 + s3) * 0.25;
    }

    let base_uv = mix(params.uv_rect.xy, params.uv_rect.zw, input.uv) - params.mode_flags.zw;
    let step_uv = params.dir_sigma_radius.xy;
    let sigma = max(params.dir_sigma_radius.z, 0.05);
    let radius = clamp(i32(ceil(params.dir_sigma_radius.w)), 0, 64);
    let edge_mode = params.mode_flags.y;

    // Determine active blur axis once so `mirror_coord` and bounds checks apply only to it.
    let horiz = abs(step_uv.x) >= abs(step_uv.y);
    let other_raw = select(base_uv.x, base_uv.y, horiz);
    let other_lo_rect = select(params.uv_rect.x, params.uv_rect.y, horiz);
    let other_hi_rect = select(params.uv_rect.z, params.uv_rect.w, horiz);
    let other_lo_safe = select(uv_min_safe.x, uv_min_safe.y, horiz);
    let other_hi_safe = select(uv_max_safe.x, uv_max_safe.y, horiz);
    if (edge_mode < 0.5 && (other_raw < other_lo_rect || other_raw > other_hi_rect)) {
        return vec4<f32>(0.0);
    }
    let fixed_other = select(
        clamp(other_raw, other_lo_safe, other_hi_safe),
        clamp(
            mirror_coord(other_raw, other_lo_rect, other_hi_rect),
            other_lo_safe,
            other_hi_safe,
        ),
        edge_mode >= 1.5,
    );

    let base_axis = select(base_uv.y, base_uv.x, horiz);
    let step_axis = abs(select(step_uv.y, step_uv.x, horiz));
    let lo_rect = select(params.uv_rect.y, params.uv_rect.x, horiz);
    let hi_rect = select(params.uv_rect.w, params.uv_rect.z, horiz);
    let lo_safe = select(uv_min_safe.y, uv_min_safe.x, horiz);
    let hi_safe = select(uv_max_safe.y, uv_max_safe.x, horiz);

    // Center tap (i = 0, weight = 1.0).
    var acc = sample_blur_1d(
        base_axis,
        fixed_other,
        horiz,
        lo_rect,
        hi_rect,
        lo_safe,
        hi_safe,
        edge_mode,
    );
    var weight_sum = 1.0;

    // Incremental Gaussian weights (0 per-tap exp()).
    // Bilinear tap-halving is only mathematically exact at 1-texel steps (`step_px ~= 1.0`)
    // and when both taps of a pair lie strictly inside `[lo_safe, hi_safe]`.
    if (radius > 0) {
        let inv_2s2 = 1.0 / (2.0 * sigma * sigma);
        var g = 1.0;
        var g_step = exp(-inv_2s2);
        let g_step2 = g_step * g_step;
        let axis_dim = select(src_dims.y, src_dims.x, horiz);
        let step_px = step_axis * axis_dim;
        let base_texel = base_axis * axis_dim - 0.5;
        let texel_aligned = abs(base_texel - round(base_texel)) <= 0.01;

        if (abs(step_px - 1.0) <= 0.01 && texel_aligned) {
            for (var i = 1; i <= radius; i = i + 2) {
                g = g * g_step;
                g_step = g_step * g_step2;
                let w1 = g;
                if (i + 1 <= radius) {
                    g = g * g_step;
                    g_step = g_step * g_step2;
                    let w2 = g;
                    let w_pair = w1 + w2;
                    let off = f32(i) + select(0.0, w2 / max(w_pair, 1e-20), w_pair > 1e-20);
                    let d1 = step_axis * f32(i);
                    let d2 = step_axis * f32(i + 1);
                    let d_pair = step_axis * off;

                    let pos1 = base_axis + d1;
                    let pos2 = base_axis + d2;
                    if (pos1 >= lo_safe && pos2 <= hi_safe) {
                        acc = acc + sample_blur_1d(
                            base_axis + d_pair,
                            fixed_other,
                            horiz,
                            lo_rect,
                            hi_rect,
                            lo_safe,
                            hi_safe,
                            edge_mode,
                        ) * w_pair;
                    } else {
                        acc = acc + sample_blur_1d(
                            pos1,
                            fixed_other,
                            horiz,
                            lo_rect,
                            hi_rect,
                            lo_safe,
                            hi_safe,
                            edge_mode,
                        ) * w1 + sample_blur_1d(
                            pos2,
                            fixed_other,
                            horiz,
                            lo_rect,
                            hi_rect,
                            lo_safe,
                            hi_safe,
                            edge_mode,
                        ) * w2;
                    }

                    let neg1 = base_axis - d1;
                    let neg2 = base_axis - d2;
                    if (neg2 >= lo_safe && neg1 <= hi_safe) {
                        acc = acc + sample_blur_1d(
                            base_axis - d_pair,
                            fixed_other,
                            horiz,
                            lo_rect,
                            hi_rect,
                            lo_safe,
                            hi_safe,
                            edge_mode,
                        ) * w_pair;
                    } else {
                        acc = acc + sample_blur_1d(
                            neg1,
                            fixed_other,
                            horiz,
                            lo_rect,
                            hi_rect,
                            lo_safe,
                            hi_safe,
                            edge_mode,
                        ) * w1 + sample_blur_1d(
                            neg2,
                            fixed_other,
                            horiz,
                            lo_rect,
                            hi_rect,
                            lo_safe,
                            hi_safe,
                            edge_mode,
                        ) * w2;
                    }
                    weight_sum = weight_sum + 2.0 * w_pair;
                } else {
                    let delta = step_axis * f32(i);
                    let s_pos = sample_blur_1d(
                        base_axis + delta,
                        fixed_other,
                        horiz,
                        lo_rect,
                        hi_rect,
                        lo_safe,
                        hi_safe,
                        edge_mode,
                    );
                    let s_neg = sample_blur_1d(
                        base_axis - delta,
                        fixed_other,
                        horiz,
                        lo_rect,
                        hi_rect,
                        lo_safe,
                        hi_safe,
                        edge_mode,
                    );
                    acc = acc + (s_pos + s_neg) * w1;
                    weight_sum = weight_sum + 2.0 * w1;
                }
            }
        } else {
            for (var i = 1; i <= radius; i = i + 1) {
                g = g * g_step;
                g_step = g_step * g_step2;
                let w = g;
                let delta = step_axis * f32(i);
                let s_pos = sample_blur_1d(
                    base_axis + delta,
                    fixed_other,
                    horiz,
                    lo_rect,
                    hi_rect,
                    lo_safe,
                    hi_safe,
                    edge_mode,
                );
                let s_neg = sample_blur_1d(
                    base_axis - delta,
                    fixed_other,
                    horiz,
                    lo_rect,
                    hi_rect,
                    lo_safe,
                    hi_safe,
                    edge_mode,
                );
                acc = acc + (s_pos + s_neg) * w;
                weight_sum = weight_sum + 2.0 * w;
            }
        }
    }

    let blurred = acc / max(weight_sum, 1e-6);
    if (params.mode_flags.x >= 0.5) {
        let out_a = clamp(blurred.a * params.tint_color.a, 0.0, 1.0);
        return vec4<f32>(params.tint_color.rgb * out_a, out_a);
    }
    return blurred;
}
"#;

/// Single-pass W3C Filter Effects Level 1 pre-folded color-matrix shader with analytical
/// rounded-rect SDF clip, optional `R8Unorm` mask, and `opacity` / `backdrop-opacity`
/// (strictly 2 bind groups).
///
/// Bind groups (strictly `<= 2`, default `wgpu::Features::empty()`):
/// - `@group(0) @binding(0)`: `ColorFilterUniforms` (208 bytes, 16-byte aligned)
/// - `@group(0) @binding(1)`: linear `sampler`
/// - `@group(1) @binding(0)`: `u_src` (`texture_2d<f32>`, source or blurred RGBA8)
/// - `@group(1) @binding(1)`: `u_mask` (`texture_2d<f32>`, pooled `R8Unorm` mask or 1x1 white)
pub const COLOR_FILTER_WGSL: &str = r#"
struct ColorFilterUniforms {
    // Up to 8 ordered ColorFilterOp instructions: (opcode, p0, p1, p2)
    // opcode: 1=Brightness(v), 2=Contrast(v), 3=Grayscale(v), 4=HueRotate(cos, sin),
    //         5=Invert(v), 6=Opacity(v), 7=Saturate(v), 8=Sepia(v)
    // Legacy matrix fallback: op_count >= 900.0 interprets ops[0..3] as 3x3+offset rows.
    ops: array<vec4<f32>, 8>,
    // (u_min, v_min, u_max, v_max) active crop sub-rect inside bucketed source texture
    uv_rect: vec4<f32>,
    // (tl, tr, br, bl) corner radii in physical pixels, or analytical circle/ellipse SDF params
    border_radius: vec4<f32>,
    // (phys_w, phys_h, opacity, op_count)
    phys_size_opacity: vec4<f32>,
    // (src_is_srgb, target_is_srgb, has_mask, mask_u_max)
    flags: vec4<f32>,
    // (mask_v_max, sdf_kind, color_opacity_legacy, 0.0)
    // sdf_kind: 0=rounded_rect, 1=circle(cx,cy,r), 2=ellipse(cx,cy,rx,ry),
    //           3=parent_rounded_preclip(ops[0]=box_rect, border_radius=radii)
    mask_extra: vec4<f32>,
}

@group(0) @binding(0) var<uniform> params: ColorFilterUniforms;
@group(0) @binding(1) var u_sampler: sampler;
@group(1) @binding(0) var u_src: texture_2d<f32>;
@group(1) @binding(1) var u_mask: texture_2d<f32>;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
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
    out.uv = corner;
    return out;
}

fn lin_to_srgb_ch(x: f32) -> f32 {
    let c = clamp(x, 0.0, 1.0);
    if (c <= 0.0031308) {
        return c * 12.92;
    }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}

fn lin_to_srgb(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(lin_to_srgb_ch(c.r), lin_to_srgb_ch(c.g), lin_to_srgb_ch(c.b));
}

fn srgb_to_lin_ch(x: f32) -> f32 {
    let c = clamp(x, 0.0, 1.0);
    if (c <= 0.04045) {
        return c / 12.92;
    }
    return pow((c + 0.055) / 1.055, 2.4);
}

fn srgb_to_lin(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_to_lin_ch(c.r), srgb_to_lin_ch(c.g), srgb_to_lin_ch(c.b));
}

fn rounded_rect_sdf(p: vec2<f32>, half_size: vec2<f32>, radii: vec4<f32>) -> f32 {
    let size = max(half_size * 2.0, vec2<f32>(1e-4, 1e-4));
    var r = max(radii, vec4<f32>(0.0));
    var f = 1.0;
    if (r.x + r.y > 0.0) { f = min(f, size.x / (r.x + r.y)); }
    if (r.w + r.z > 0.0) { f = min(f, size.x / (r.w + r.z)); }
    if (r.x + r.w > 0.0) { f = min(f, size.y / (r.x + r.w)); }
    if (r.y + r.z > 0.0) { f = min(f, size.y / (r.y + r.z)); }
    if (f < 1.0) { r = r * max(f, 0.0); }
    let local = p + half_size;
    if (local.x < r.x && local.y < r.x && r.x > 0.0) {
        return length(vec2<f32>(r.x - local.x, r.x - local.y)) - r.x;
    }
    if (local.x > size.x - r.y && local.y < r.y && r.y > 0.0) {
        return length(vec2<f32>(local.x - (size.x - r.y), r.y - local.y)) - r.y;
    }
    if (local.x > size.x - r.z && local.y > size.y - r.z && r.z > 0.0) {
        return length(vec2<f32>(local.x - (size.x - r.z), local.y - (size.y - r.z))) - r.z;
    }
    if (local.x < r.w && local.y > size.y - r.w && r.w > 0.0) {
        return length(vec2<f32>(r.w - local.x, local.y - (size.y - r.w))) - r.w;
    }
    let d = abs(p) - half_size;
    return min(max(d.x, d.y), 0.0) + length(max(d, vec2<f32>(0.0, 0.0)));
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let src_dims = vec2<f32>(textureDimensions(u_src));
    let half_tex = vec2<f32>(0.5, 0.5) / max(src_dims, vec2<f32>(1.0, 1.0));
    let raw_uv = mix(params.uv_rect.xy, params.uv_rect.zw, input.uv);
    let uv_lo = params.uv_rect.xy + half_tex;
    let uv_hi = max(params.uv_rect.zw - half_tex, uv_lo);
    let src_uv = clamp(raw_uv, uv_lo, uv_hi);
    let src_raw = textureSample(u_src, u_sampler, src_uv);
    let a0 = clamp(src_raw.a, 0.0, 1.0);
    if (a0 <= 1e-5) {
        return vec4<f32>(0.0);
    }

    let straight_in = clamp(src_raw.rgb / max(a0, 1e-6), vec3<f32>(0.0), vec3<f32>(1.0));
    let cs = select(straight_in, lin_to_srgb(straight_in), params.flags.x >= 0.5);
    var out_srgb = cs;
    var op_alpha_mul = params.mask_extra.z;
    let op_count_f = params.phys_size_opacity.w;
    if (op_count_f >= 900.0) {
        out_srgb = clamp(
            vec3<f32>(
                dot(params.ops[0].xyz, cs) + params.ops[0].w,
                dot(params.ops[1].xyz, cs) + params.ops[1].w,
                dot(params.ops[2].xyz, cs) + params.ops[2].w,
            ),
            vec3<f32>(0.0),
            vec3<f32>(1.0),
        );
    } else {
        let count = min(u32(round(max(op_count_f, 0.0))), 8u);
        for (var i = 0u; i < count; i = i + 1u) {
            let op = params.ops[i];
            let code = i32(round(op.x));
            if (code == 1) {
                // Brightness(v)
                out_srgb = clamp(out_srgb * max(op.y, 0.0), vec3<f32>(0.0), vec3<f32>(1.0));
            } else if (code == 2) {
                // Contrast(v)
                let co = max(op.y, 0.0);
                out_srgb = clamp(
                    out_srgb * co + vec3<f32>(0.5 * (1.0 - co)),
                    vec3<f32>(0.0),
                    vec3<f32>(1.0),
                );
            } else if (code == 3) {
                // Grayscale(v)
                let s = 1.0 - clamp(op.y, 0.0, 1.0);
                let r = (0.2126 + 0.7874 * s) * out_srgb.r
                    + (0.7152 - 0.7152 * s) * out_srgb.g
                    + (0.0722 - 0.0722 * s) * out_srgb.b;
                let gg = (0.2126 - 0.2126 * s) * out_srgb.r
                    + (0.7152 + 0.2848 * s) * out_srgb.g
                    + (0.0722 - 0.0722 * s) * out_srgb.b;
                let b = (0.2126 - 0.2126 * s) * out_srgb.r
                    + (0.7152 - 0.7152 * s) * out_srgb.g
                    + (0.0722 + 0.9278 * s) * out_srgb.b;
                out_srgb = clamp(vec3<f32>(r, gg, b), vec3<f32>(0.0), vec3<f32>(1.0));
            } else if (code == 4) {
                // HueRotate(cos, sin)
                let hc = op.y;
                let hs = op.z;
                let r = (0.213 + 0.787 * hc - 0.213 * hs) * out_srgb.r
                    + (0.715 - 0.715 * hc - 0.715 * hs) * out_srgb.g
                    + (0.072 - 0.072 * hc + 0.928 * hs) * out_srgb.b;
                let gg = (0.213 - 0.213 * hc + 0.143 * hs) * out_srgb.r
                    + (0.715 + 0.285 * hc + 0.140 * hs) * out_srgb.g
                    + (0.072 - 0.072 * hc - 0.283 * hs) * out_srgb.b;
                let b = (0.213 - 0.213 * hc - 0.787 * hs) * out_srgb.r
                    + (0.715 - 0.715 * hc + 0.715 * hs) * out_srgb.g
                    + (0.072 + 0.928 * hc + 0.072 * hs) * out_srgb.b;
                out_srgb = clamp(vec3<f32>(r, gg, b), vec3<f32>(0.0), vec3<f32>(1.0));
            } else if (code == 5) {
                // Invert(v)
                let inv = clamp(op.y, 0.0, 1.0);
                let k = 1.0 - 2.0 * inv;
                out_srgb = clamp(out_srgb * k + vec3<f32>(inv), vec3<f32>(0.0), vec3<f32>(1.0));
            } else if (code == 6) {
                // Opacity(v)
                op_alpha_mul = op_alpha_mul * clamp(op.y, 0.0, 1.0);
            } else if (code == 7) {
                // Saturate(v)
                let s = max(op.y, 0.0);
                let r = (0.213 + 0.787 * s) * out_srgb.r
                    + (0.715 - 0.715 * s) * out_srgb.g
                    + (0.072 - 0.072 * s) * out_srgb.b;
                let gg = (0.213 - 0.213 * s) * out_srgb.r
                    + (0.715 + 0.285 * s) * out_srgb.g
                    + (0.072 - 0.072 * s) * out_srgb.b;
                let b = (0.213 - 0.213 * s) * out_srgb.r
                    + (0.715 - 0.715 * s) * out_srgb.g
                    + (0.072 + 0.928 * s) * out_srgb.b;
                out_srgb = clamp(vec3<f32>(r, gg, b), vec3<f32>(0.0), vec3<f32>(1.0));
            } else if (code == 8) {
                // Sepia(v)
                let s = 1.0 - clamp(op.y, 0.0, 1.0);
                let r = (0.393 + 0.607 * s) * out_srgb.r
                    + (0.769 - 0.769 * s) * out_srgb.g
                    + (0.189 - 0.189 * s) * out_srgb.b;
                let gg = (0.349 - 0.349 * s) * out_srgb.r
                    + (0.686 + 0.314 * s) * out_srgb.g
                    + (0.168 - 0.168 * s) * out_srgb.b;
                let b = (0.272 - 0.272 * s) * out_srgb.r
                    + (0.534 - 0.534 * s) * out_srgb.g
                    + (0.131 + 0.869 * s) * out_srgb.b;
                out_srgb = clamp(vec3<f32>(r, gg, b), vec3<f32>(0.0), vec3<f32>(1.0));
            }
        }
    }
    let out_rgb = select(out_srgb, srgb_to_lin(out_srgb), params.flags.y >= 0.5);

    var cov = 1.0;
    let sdf_kind = i32(round(params.mask_extra.y));
    if (sdf_kind == 1) {
        // Analytical Circle SDF: border_radius = (cx, cy, r, 0) in physical px
        let px_p = input.uv * params.phys_size_opacity.xy;
        let dist = length(px_p - params.border_radius.xy) - params.border_radius.z;
        cov = clamp(0.5 - dist, 0.0, 1.0);
    } else if (sdf_kind == 2) {
        // Analytical Ellipse SDF: border_radius = (cx, cy, rx, ry) in physical px
        let px_p = input.uv * params.phys_size_opacity.xy;
        let rx = max(params.border_radius.z, 1e-4);
        let ry = max(params.border_radius.w, 1e-4);
        let d = px_p - params.border_radius.xy;
        let q = vec2<f32>(d.x / rx, d.y / ry);
        let k0 = length(q);
        let k1 = length(vec2<f32>(q.x / rx, q.y / ry));
        let dist = select(-min(rx, ry), k0 * (k0 - 1.0) / max(k1, 1e-6), k0 > 1e-6);
        cov = clamp(0.5 - dist, 0.0, 1.0);
    } else if (sdf_kind == 3) {
        // Parent rounded-clip pre-mask applied BEFORE backdrop blur so unclipped child pixels
        // outside an enclosing `rounded-* overflow-hidden` arc cannot bleed into the blur kernel.
        let px_p = input.uv * params.phys_size_opacity.xy;
        let box_half = max(params.ops[0].zw * 0.5, vec2<f32>(0.5, 0.5));
        let local_p = (px_p - params.ops[0].xy) - box_half;
        let dist = rounded_rect_sdf(local_p, box_half, params.border_radius);
        let clip_cov = clamp(0.5 - dist, 0.0, 1.0);
        let out_a = clamp(a0 * params.phys_size_opacity.z * op_alpha_mul * clip_cov, 0.0, 1.0);
        return vec4<f32>(out_rgb * out_a, out_a);
    } else {
        let radii = params.border_radius;
        if (max(max(radii.x, radii.y), max(radii.z, radii.w)) > 0.05) {
            let half_size = max(params.phys_size_opacity.xy * 0.5, vec2<f32>(0.5, 0.5));
            let local_p = (input.uv - vec2<f32>(0.5, 0.5)) * params.phys_size_opacity.xy;
            let dist = rounded_rect_sdf(local_p, half_size, radii);
            cov = clamp(0.5 - dist, 0.0, 1.0);
        }
    }

    var mask_a = 1.0;
    if (params.flags.z >= 0.5) {
        let mask_dims = vec2<f32>(textureDimensions(u_mask));
        let mask_half_tex = vec2<f32>(0.5, 0.5) / max(mask_dims, vec2<f32>(1.0, 1.0));
        let raw_m_uv = vec2<f32>(input.uv.x * params.flags.w, input.uv.y * params.mask_extra.x);
        let m_uv_hi = max(vec2<f32>(params.flags.w, params.mask_extra.x) - mask_half_tex, mask_half_tex);
        let m_uv = clamp(raw_m_uv, mask_half_tex, m_uv_hi);
        mask_a = textureSampleLevel(u_mask, u_sampler, m_uv, 0.0).r;
    }

    let out_a = clamp(
        a0 * params.phys_size_opacity.z * op_alpha_mul * cov * mask_a,
        0.0,
        1.0,
    );
    return vec4<f32>(out_rgb * out_a, out_a);
}
"#;

/// Analytical N-stop, repeating, OKLab/OKLCH/HSL/sRGB gradient shader (`GRADIENT_WGSL`).
///
/// Respects both Iced's `max_bind_groups <= 2` and default `wgpu::Features::empty()`:
/// - `@group(0) @binding(0)`: `GradientUniforms` (496 bytes, `<= 16` inline stops pre-converted via
///   `PALETTE_WIDE_OKLAB`).
/// - `@group(0) @binding(1)`: linear sampler (used ONLY for `u_clip_mask`).
/// - `@group(1) @binding(0)`: `u_stop_table` (`Rgba32Float`, `filterable: false`, read strictly via
///   `textureLoad` for `> 16` stops; 1x1 dummy otherwise).
/// - `@group(1) @binding(1)`: `u_clip_mask` (`R8Unorm` anti-aliased clip mask or 1x1 white).
pub const GRADIENT_WGSL: &str = r#"
struct GradientUniforms {
    header: vec4<f32>,         // (kind: 0=Lin|1=Rad|2=Conic, repeating: 0|1, interp_space, stop_count)
    geom: vec4<f32>,           // Lin: (p0.x, p0.y, p1.x, p1.y); Rad: (cx, cy, rx, ry); Conic: (cx, cy, from_rad, 0)
    repeat_bounds: vec4<f32>,  // (repeat_start, repeat_span, phys_w, phys_h)
    border_radius: vec4<f32>,  // (tl, tr, br, bl) in physical px
    flags: vec4<f32>,          // (target_is_srgb, has_clip_mask, mask_u_max, mask_v_max)
    tile_a: vec4<f32>,         // (opacity, anchor_x_phys, anchor_y_phys, tile_w_phys)
    tile_b: vec4<f32>,         // (tile_h_phys, stride_x_phys, stride_y_phys, bg_repeat_mode)
    stop_colors: array<vec4<f32>, 16>,
    stop_meta: array<vec4<f32>, 8>,
}

@group(0) @binding(0)
var<uniform> params: GradientUniforms;
@group(0) @binding(1)
var u_sampler: sampler;
@group(1) @binding(0)
var u_stop_table: texture_2d<f32>;
@group(1) @binding(1)
var u_clip_mask: texture_2d<f32>;

struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOut {
    var positions = array<vec2<f32>, 6>(
        vec2<f32>(-1.0,  1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
    );
    var uvs = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 1.0),
    );
    var out: VertexOut;
    out.pos = vec4<f32>(positions[idx], 0.0, 1.0);
    out.uv = uvs[idx];
    return out;
}

fn srgb_to_lin_ch(c: f32) -> f32 {
    let x = clamp(c, 0.0, 1.0);
    return select(pow((x + 0.055) / 1.055, 2.4), x / 12.92, x <= 0.04045);
}

fn srgb_to_lin(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_to_lin_ch(c.r), srgb_to_lin_ch(c.g), srgb_to_lin_ch(c.b));
}

fn lin_to_srgb_ch(c: f32) -> f32 {
    let x = clamp(c, 0.0, 1.0);
    return select(1.055 * pow(x, 1.0 / 2.4) - 0.055, 12.92 * x, x <= 0.0031308);
}

fn oklab_to_srgb(l_in: f32, a_in: f32, b_in: f32) -> vec3<f32> {
    let l_ = l_in + 0.39633778 * a_in + 0.21580376 * b_in;
    let m_ = l_in - 0.105561346 * a_in - 0.06385417 * b_in;
    let s_ = l_in - 0.08948418 * a_in - 1.2914855 * b_in;
    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;
    let lr = 4.0767417 * l - 3.3077116 * m + 0.23096994 * s;
    let lg = -1.268438 * l + 2.6097574 * m - 0.34131938 * s;
    let lb = -0.0041960863 * l - 0.7034186 * m + 1.7076147 * s;
    return vec3<f32>(lin_to_srgb_ch(lr), lin_to_srgb_ch(lg), lin_to_srgb_ch(lb));
}

fn rem_euclid(x: f32, m: f32) -> f32 {
    return x - floor(x / m) * m;
}

fn hsl_to_srgb(h_in: f32, s: f32, l: f32) -> vec3<f32> {
    let h = rem_euclid(h_in, 360.0);
    let c = (1.0 - abs(2.0 * l - 1.0)) * s;
    let hp = h / 60.0;
    let x = c * (1.0 - abs(rem_euclid(hp, 2.0) - 1.0));
    let m = l - c * 0.5;
    var rgb = vec3<f32>(0.0);
    if (h < 60.0) {
        rgb = vec3<f32>(c, x, 0.0);
    } else if (h < 120.0) {
        rgb = vec3<f32>(x, c, 0.0);
    } else if (h < 180.0) {
        rgb = vec3<f32>(0.0, c, x);
    } else if (h < 240.0) {
        rgb = vec3<f32>(0.0, x, c);
    } else if (h < 300.0) {
        rgb = vec3<f32>(x, 0.0, c);
    } else {
        rgb = vec3<f32>(c, 0.0, x);
    }
    return clamp(rgb + vec3<f32>(m), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn lerp_hue(h0: f32, h1: f32, t: f32, mode: u32, period: f32) -> f32 {
    var d = rem_euclid(h1 - h0, period);
    if (mode == 0u) {
        if (d > period * 0.5) {
            d = d - period;
        }
    } else if (mode == 1u) {
        if (d > 0.0 && d < period * 0.5) {
            d = d - period;
        } else if (d == 0.0) {
            d = period;
        }
    } else if (mode == 3u) {
        if (d > 0.0) {
            d = d - period;
        }
    }
    return rem_euclid(h0 + d * t, period);
}

fn apply_hint(u: f32, hint_ratio: f32) -> f32 {
    if (abs(hint_ratio - 0.5) <= 1e-4) {
        return u;
    }
    if (hint_ratio <= 1e-5) {
        return 1.0;
    }
    if (hint_ratio >= 0.99999) {
        return 0.0;
    }
    if (u <= 0.0) {
        return 0.0;
    }
    if (u >= 1.0) {
        return 1.0;
    }
    let exp_v = 0.69314718 / (-log(hint_ratio));
    return clamp(pow(u, exp_v), 0.0, 1.0);
}

fn fetch_stop_color(idx: u32, use_table: bool) -> vec4<f32> {
    if (use_table) {
        return textureLoad(u_stop_table, vec2<i32>(i32(idx), 0), 0);
    }
    return params.stop_colors[idx];
}

fn fetch_stop_meta(idx: u32, use_table: bool) -> vec2<f32> {
    if (use_table) {
        return textureLoad(u_stop_table, vec2<i32>(i32(idx), 1), 0).xy;
    }
    let m = params.stop_meta[idx >> 1u];
    return select(m.xy, m.zw, (idx & 1u) != 0u);
}

fn interp_stops_to_srgb(c0: vec4<f32>, c1: vec4<f32>, u: f32, space: u32) -> vec4<f32> {
    let a0 = c0.w;
    let a1 = c1.w;
    let a = a0 + (a1 - a0) * u;
    if (a <= 1e-6) {
        return vec4<f32>(0.0);
    }
    let inv_a = 1.0 / a;
    if (space == 0u) {
        let rgb = (c0.xyz * a0 + (c1.xyz * a1 - c0.xyz * a0) * u) * inv_a;
        return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), a);
    }
    if (space == 1u) {
        let lab = (c0.xyz * a0 + (c1.xyz * a1 - c0.xyz * a0) * u) * inv_a;
        return vec4<f32>(oklab_to_srgb(lab.x, lab.y, lab.z), a);
    }
    if (space >= 2u && space <= 5u) {
        let l = (c0.x * a0 + (c1.x * a1 - c0.x * a0) * u) * inv_a;
        let ch = (c0.y * a0 + (c1.y * a1 - c0.y * a0) * u) * inv_a;
        let mode = space - 2u;
        var h = 0.0;
        if (c0.y < 1e-4) {
            h = c1.z;
        } else if (c1.y < 1e-4) {
            h = c0.z;
        } else {
            h = lerp_hue(c0.z, c1.z, u, mode, 6.2831853);
        }
        return vec4<f32>(oklab_to_srgb(l, ch * cos(h), ch * sin(h)), a);
    }
    // space 6..9: HSL
    let mode = space - 6u;
    var h = 0.0;
    if (c0.y < 1e-4) {
        h = c1.x;
    } else if (c1.y < 1e-4) {
        h = c0.x;
    } else {
        h = lerp_hue(c0.x, c1.x, u, mode, 360.0);
    }
    let s = (c0.y * a0 + (c1.y * a1 - c0.y * a0) * u) * inv_a;
    let l = (c0.z * a0 + (c1.z * a1 - c0.z * a0) * u) * inv_a;
    return vec4<f32>(hsl_to_srgb(h, s, l), a);
}

fn single_stop_to_srgb(c: vec4<f32>, space: u32) -> vec4<f32> {
    if (space == 0u) {
        return vec4<f32>(clamp(c.xyz, vec3<f32>(0.0), vec3<f32>(1.0)), c.w);
    }
    if (space == 1u) {
        return vec4<f32>(oklab_to_srgb(c.x, c.y, c.z), c.w);
    }
    if (space >= 2u && space <= 5u) {
        return vec4<f32>(oklab_to_srgb(c.x, c.y * cos(c.z), c.y * sin(c.z)), c.w);
    }
    return vec4<f32>(hsl_to_srgb(c.x, c.y, c.z), c.w);
}

fn rounded_rect_sdf(p: vec2<f32>, half_size: vec2<f32>, radii: vec4<f32>) -> f32 {
    let size = max(half_size * 2.0, vec2<f32>(1e-4, 1e-4));
    var r = max(radii, vec4<f32>(0.0));
    var f = 1.0;
    if (r.x + r.y > 0.0) { f = min(f, size.x / (r.x + r.y)); }
    if (r.w + r.z > 0.0) { f = min(f, size.x / (r.w + r.z)); }
    if (r.x + r.w > 0.0) { f = min(f, size.y / (r.x + r.w)); }
    if (r.y + r.z > 0.0) { f = min(f, size.y / (r.y + r.z)); }
    if (f < 1.0) { r = r * max(f, 0.0); }
    let local = p + half_size;
    if (local.x < r.x && local.y < r.x && r.x > 0.0) {
        return length(vec2<f32>(r.x - local.x, r.x - local.y)) - r.x;
    }
    if (local.x > size.x - r.y && local.y < r.y && r.y > 0.0) {
        return length(vec2<f32>(local.x - (size.x - r.y), r.y - local.y)) - r.y;
    }
    if (local.x > size.x - r.z && local.y > size.y - r.z && r.z > 0.0) {
        return length(vec2<f32>(local.x - (size.x - r.z), local.y - (size.y - r.z))) - r.z;
    }
    if (local.x < r.w && local.y > size.y - r.w && r.w > 0.0) {
        return length(vec2<f32>(r.w - local.x, local.y - (size.y - r.w))) - r.w;
    }
    let d = abs(p) - half_size;
    return min(max(d.x, d.y), 0.0) + length(max(d, vec2<f32>(0.0, 0.0)));
}

@fragment
fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    let stop_count = u32(round(params.header.w));
    if (stop_count == 0u) {
        return vec4<f32>(0.0);
    }
    let phys_size = params.repeat_bounds.zw;
    let px = input.uv * phys_size;

    let tw = max(params.tile_a.w, 1.0);
    let th = max(params.tile_b.x, 1.0);
    let stride_x = max(params.tile_b.y, tw);
    let stride_y = max(params.tile_b.z, th);
    let rep_mode = u32(round(params.tile_b.w));

    let rx = px.x - params.tile_a.y;
    let ry = px.y - params.tile_a.z;
    var tx = rx;
    var ty = ry;
    if (rep_mode == 0u) {
        tx = rem_euclid(rx, tw);
        ty = rem_euclid(ry, th);
    } else if (rep_mode == 1u) {
        if (rx < 0.0 || rx >= tw || ry < 0.0 || ry >= th) {
            return vec4<f32>(0.0);
        }
    } else if (rep_mode == 2u) {
        tx = rem_euclid(rx, tw);
        if (ry < 0.0 || ry >= th) {
            return vec4<f32>(0.0);
        }
    } else if (rep_mode == 3u) {
        if (rx < 0.0 || rx >= tw) {
            return vec4<f32>(0.0);
        }
        ty = rem_euclid(ry, th);
    } else {
        // Space
        if (stride_x > tw + 0.01) {
            tx = rem_euclid(rx, stride_x);
            if (tx >= tw) { return vec4<f32>(0.0); }
        } else if (rx < 0.0 || rx >= tw) {
            return vec4<f32>(0.0);
        }
        if (stride_y > th + 0.01) {
            ty = rem_euclid(ry, stride_y);
            if (ty >= th) { return vec4<f32>(0.0); }
        } else if (ry < 0.0 || ry >= th) {
            return vec4<f32>(0.0);
        }
    }

    let kind = u32(round(params.header.x));
    var t_raw = 0.0;
    if (kind == 0u) {
        let p0 = params.geom.xy;
        let v = params.geom.zw - p0;
        let denom = max(dot(v, v), 1e-6);
        t_raw = dot(vec2<f32>(tx, ty) - p0, v) / denom;
    } else if (kind == 1u) {
        let d = (vec2<f32>(tx, ty) - params.geom.xy) / max(params.geom.zw, vec2<f32>(1e-4));
        t_raw = length(d);
    } else {
        let d = vec2<f32>(tx, ty) - params.geom.xy;
        let a = select(atan2(d.x, -d.y), 0.0, d.x == 0.0 && d.y == 0.0);
        t_raw = rem_euclid(a - params.geom.z, 6.2831853) / 6.2831853;
    }

    var t = t_raw;
    if (params.header.y >= 0.5 && params.repeat_bounds.y > 1e-6) {
        t = params.repeat_bounds.x + rem_euclid(t_raw - params.repeat_bounds.x, params.repeat_bounds.y);
    }

    let space = u32(round(params.header.z));
    let use_table = stop_count > 16u;
    let first_m = fetch_stop_meta(0u, use_table);
    let last_idx = stop_count - 1u;
    let last_m = fetch_stop_meta(last_idx, use_table);

    var srgb_a = vec4<f32>(0.0);
    if (t <= first_m.x || stop_count == 1u) {
        srgb_a = single_stop_to_srgb(fetch_stop_color(0u, use_table), space);
    } else if (t >= last_m.x) {
        srgb_a = single_stop_to_srgb(fetch_stop_color(last_idx, use_table), space);
    } else {
        var prev_m = first_m;
        var found = false;
        for (var i = 0u; i < last_idx; i = i + 1u) {
            let next_m = fetch_stop_meta(i + 1u, use_table);
            if (t < next_m.x || (i + 1u == last_idx && t <= next_m.x)) {
                let span = next_m.x - prev_m.x;
                if (span <= 1e-6) {
                    srgb_a = single_stop_to_srgb(fetch_stop_color(i + 1u, use_table), space);
                } else {
                    let raw_u = clamp((t - prev_m.x) / span, 0.0, 1.0);
                    let u = apply_hint(raw_u, prev_m.y);
                    let c0 = fetch_stop_color(i, use_table);
                    let c1 = fetch_stop_color(i + 1u, use_table);
                    srgb_a = interp_stops_to_srgb(c0, c1, u, space);
                }
                found = true;
                break;
            }
            prev_m = next_m;
        }
        if (!found) {
            srgb_a = single_stop_to_srgb(fetch_stop_color(last_idx, use_table), space);
        }
    }

    var cov = 1.0;
    let radii = params.border_radius;
    if (max(max(radii.x, radii.y), max(radii.z, radii.w)) > 0.05) {
        let half_size = max(phys_size * 0.5, vec2<f32>(0.5, 0.5));
        let local_p = (input.uv - vec2<f32>(0.5, 0.5)) * phys_size;
        let dist = rounded_rect_sdf(local_p, half_size, radii);
        cov = clamp(0.5 - dist, 0.0, 1.0);
    }

    var mask_a = 1.0;
    if (params.flags.y >= 0.5) {
        let mask_dims = vec2<f32>(textureDimensions(u_clip_mask));
        let mask_half_tex = vec2<f32>(0.5, 0.5) / max(mask_dims, vec2<f32>(1.0, 1.0));
        let raw_m_uv = vec2<f32>(input.uv.x * params.flags.z, input.uv.y * params.flags.w);
        let m_uv_hi = max(vec2<f32>(params.flags.z, params.flags.w) - mask_half_tex, mask_half_tex);
        let m_uv = clamp(raw_m_uv, mask_half_tex, m_uv_hi);
        mask_a = textureSampleLevel(u_clip_mask, u_sampler, m_uv, 0.0).r;
    }

    let out_a = clamp(srgb_a.w * params.tile_a.x * cov * mask_a, 0.0, 1.0);
    let out_rgb = select(srgb_a.xyz, srgb_to_lin(srgb_a.xyz), params.flags.x >= 0.5);
    return vec4<f32>(out_rgb * out_a, out_a);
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
    /// Premultiplied-alpha textured blit with SDF rounded clip anchored to an offset box
    /// packed into `tint_color = [off_x, off_y, box_w, box_h]` (`mode = 1.5`).
    PremultipliedOffsetSdf,
}

impl BlitMode {
    #[inline]
    pub const fn as_f32(self) -> f32 {
        match self {
            Self::StraightTexture => 0.0,
            Self::PremultipliedTexture => 0.5,
            Self::SolidSdf => 1.0,
            Self::PremultipliedOffsetSdf => 1.5,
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

    /// Constructs a premultiplied-alpha textured blit uniform block whose rounded-rect SDF clip
    /// is anchored to `sdf_box_phys = [off_x, off_y, box_w, box_h]` relative to the quad origin.
    #[inline]
    pub const fn textured_offset_sdf(
        uv_rect: [f32; 4],
        border_radius: [f32; 4],
        phys_size: [f32; 2],
        opacity: f32,
        sdf_box_phys: [f32; 4],
    ) -> Self {
        Self {
            uv_rect,
            border_radius,
            phys_size,
            opacity,
            mode: BlitMode::PremultipliedOffsetSdf,
            tint_color: sdf_box_phys,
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

/// 64-byte WGSL uniform block matching `struct MaskCompositeUniforms` in [`MASK_COMPOSITE_WGSL`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaskCompositeUniforms {
    pub src_uv_rect: [f32; 4],
    pub mask_uv_rect: [f32; 4],
    pub opacity: f32,
    pub premultiplied: bool,
}

impl MaskCompositeUniforms {
    /// Exact byte size in WGSL `var<uniform>` layout (`4 * 16 = 64 B`).
    pub const BYTE_SIZE: usize = 64;

    /// Packs this uniform block into little-endian bytes with zero `unsafe`.
    #[inline]
    pub fn to_bytes(&self) -> [u8; Self::BYTE_SIZE] {
        pack_f32x16([
            self.src_uv_rect[0],
            self.src_uv_rect[1],
            self.src_uv_rect[2],
            self.src_uv_rect[3],
            self.mask_uv_rect[0],
            self.mask_uv_rect[1],
            self.mask_uv_rect[2],
            self.mask_uv_rect[3],
            self.opacity,
            if self.premultiplied { 1.0 } else { 0.0 },
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ])
    }
}

/// 64-byte WGSL uniform block matching `struct MixBlendUniforms` in [`MIX_BLEND_WGSL`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MixBlendUniforms {
    pub src_uv_rect: [f32; 4],
    pub dst_uv_rect: [f32; 4],
    pub mode_id: u8,
    pub target_is_srgb: bool,
    pub src_is_srgb: bool,
    pub dst_is_srgb: bool,
}

impl MixBlendUniforms {
    /// Exact byte size in WGSL `var<uniform>` layout (`4 * 16 = 64 B`).
    pub const BYTE_SIZE: usize = 64;

    /// Packs this uniform block into little-endian bytes with zero `unsafe`.
    #[inline]
    pub fn to_bytes(&self) -> [u8; Self::BYTE_SIZE] {
        pack_f32x16([
            self.src_uv_rect[0],
            self.src_uv_rect[1],
            self.src_uv_rect[2],
            self.src_uv_rect[3],
            self.dst_uv_rect[0],
            self.dst_uv_rect[1],
            self.dst_uv_rect[2],
            self.dst_uv_rect[3],
            f32::from(self.mode_id),
            if self.target_is_srgb { 1.0 } else { 0.0 },
            if self.src_is_srgb { 1.0 } else { 0.0 },
            if self.dst_is_srgb { 1.0 } else { 0.0 },
            0.0,
            0.0,
            0.0,
            0.0,
        ])
    }
}

/// 64-byte WGSL uniform block matching `struct GaussianBlurUniforms` in [`GAUSSIAN_BLUR_WGSL`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GaussianBlurUniforms {
    pub uv_rect: [f32; 4],
    pub step_uv: [f32; 2],
    pub sigma: f32,
    pub radius_px: f32,
    pub tint_color: [f32; 4],
    pub tint_mode: bool,
    /// Edge boundary mode: `0 = zero`, `1 = clamp`, `2 = mirror` (`SkTileMode::kMirror`).
    pub edge_mode: u8,
}

impl GaussianBlurUniforms {
    /// Exact byte size in WGSL `var<uniform>` layout (`4 * 16 = 64 B`).
    pub const BYTE_SIZE: usize = 64;

    /// Constructs a 4-tap bilinear quad box-downsample uniform block (`radius_px = -1.0`)
    /// that prefilters `uv_rect` into an `(out_w, out_h)` target before separable Gaussian passes.
    #[inline]
    pub fn box_downsample(uv_rect: [f32; 4], out_w: u32, out_h: u32) -> Self {
        let ow = out_w.max(1) as f32;
        let oh = out_h.max(1) as f32;
        let du = 0.25 * (uv_rect[2] - uv_rect[0]).max(0.0) / ow;
        let dv = 0.25 * (uv_rect[3] - uv_rect[1]).max(0.0) / oh;
        Self {
            uv_rect,
            step_uv: [du, dv],
            sigma: 1.0,
            radius_px: -1.0,
            tint_color: [1.0, 1.0, 1.0, 1.0],
            tint_mode: false,
            edge_mode: 1,
        }
    }

    /// Packs this uniform block into little-endian bytes with zero `unsafe`.
    #[inline]
    pub fn to_bytes(&self) -> [u8; Self::BYTE_SIZE] {
        self.to_bytes_shifted([0.0, 0.0])
    }

    /// Packs this uniform block with an explicit UV sample shift `[shift_u, shift_v]` (used by
    /// shifted `drop-shadow` blur passes).
    #[inline]
    pub fn to_bytes_shifted(&self, shift_uv: [f32; 2]) -> [u8; Self::BYTE_SIZE] {
        pack_f32x16([
            self.uv_rect[0],
            self.uv_rect[1],
            self.uv_rect[2],
            self.uv_rect[3],
            self.step_uv[0],
            self.step_uv[1],
            self.sigma,
            self.radius_px,
            self.tint_color[0],
            self.tint_color[1],
            self.tint_color[2],
            self.tint_color[3],
            if self.tint_mode { 1.0 } else { 0.0 },
            f32::from(self.edge_mode),
            shift_uv[0],
            shift_uv[1],
        ])
    }
}

/// 208-byte WGSL uniform block matching `struct ColorFilterUniforms` in [`COLOR_FILTER_WGSL`].
///
/// Layout (strictly 16-byte aligned, `13 * 16 = 208 B`, zero implicit padding):
/// - `0..128`:   `ops: [[f32; 4]; 8]` (up to 8 ordered `ColorFilterOp` opcodes)
/// - `128..144`: `uv_rect` (`[u_min, v_min, u_max, v_max]`)
/// - `144..160`: `border_radius` (`[tl, tr, br, bl]` in physical px or circle/ellipse params)
/// - `160..176`: `phys_size_opacity` (`[phys_w, phys_h, opacity, op_count]`)
/// - `176..192`: `flags` (`[src_is_srgb, target_is_srgb, has_mask, mask_u_max]`)
/// - `192..208`: `mask_extra` (`[mask_v_max, sdf_kind, color_opacity_legacy, 0]`)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorFilterUniforms {
    pub color_matrix: [f32; 12],
    pub uv_rect: [f32; 4],
    pub border_radius: [f32; 4],
    pub phys_size: [f32; 2],
    pub opacity: f32,
    pub color_opacity: f32,
    pub src_is_srgb: bool,
    pub target_is_srgb: bool,
    pub has_mask: bool,
    pub mask_uv_max: [f32; 2],
}

impl ColorFilterUniforms {
    /// Exact byte size in WGSL `var<uniform>` layout (`13 * 16 = 208 B`).
    pub const BYTE_SIZE: usize = 208;

    /// Identity sRGB 3x3 + zero-offset matrix (`[1,0,0,0, 0,1,0,0, 0,0,1,0]`).
    pub const IDENTITY_MATRIX: [f32; 12] = [
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0,
    ];

    /// Encodes up to 8 ordered [`iss_core::values::ColorFilterOp`] instructions into `[[f32; 4]; 8]`.
    #[inline]
    pub fn pack_ordered_ops(ops: &[iss_core::values::ColorFilterOp]) -> ([[f32; 4]; 8], u32) {
        use iss_core::values::ColorFilterOp;
        let mut out = [[0.0f32; 4]; 8];
        let mut count = 0usize;
        for &op in ops.iter().take(8) {
            out[count] = match op {
                ColorFilterOp::Brightness(v) => [1.0, v, 0.0, 0.0],
                ColorFilterOp::Contrast(v) => [2.0, v, 0.0, 0.0],
                ColorFilterOp::Grayscale(v) => [3.0, v, 0.0, 0.0],
                ColorFilterOp::HueRotateDeg(d) => {
                    let rad = d.to_radians();
                    [4.0, rad.cos(), rad.sin(), 0.0]
                }
                ColorFilterOp::Invert(v) => [5.0, v, 0.0, 0.0],
                ColorFilterOp::Opacity(v) => [6.0, v, 0.0, 0.0],
                ColorFilterOp::Saturate(v) => [7.0, v, 0.0, 0.0],
                ColorFilterOp::Sepia(v) => [8.0, v, 0.0, 0.0],
            };
            count += 1;
        }
        (out, count as u32)
    }

    /// Packs ordered color filter ops and optional analytical SDF clip into 208-byte WGSL uniform bytes.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn pack_ordered_bytes(
        ops: &[iss_core::values::ColorFilterOp],
        uv_rect: [f32; 4],
        border_radius: [f32; 4],
        phys_size: [f32; 2],
        opacity: f32,
        src_is_srgb: bool,
        target_is_srgb: bool,
        has_mask: bool,
        mask_uv_max: [f32; 2],
        sdf_kind: u8,
    ) -> [u8; Self::BYTE_SIZE] {
        let (packed_ops, op_count) = Self::pack_ordered_ops(ops);
        Self::serialize_raw(
            packed_ops,
            op_count as f32,
            uv_rect,
            border_radius,
            phys_size,
            opacity,
            1.0,
            src_is_srgb,
            target_is_srgb,
            has_mask,
            mask_uv_max,
            sdf_kind as f32,
        )
    }

    /// Packs a parent rounded-clip pre-mask pass (`sdf_kind = 3`, `op_count = 0`) that masks RGB
    /// outside `parent_box_phys` (`[off_x, off_y, w, h]` relative to the capture region) using
    /// `parent_radii_phys` while optionally converting linear sRGB -> premultiplied sRGB `Rgba8Unorm`.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn pack_parent_rounded_clip_bytes(
        parent_box_phys: [f32; 4],
        parent_radii_phys: [f32; 4],
        uv_rect: [f32; 4],
        phys_size: [f32; 2],
        src_is_srgb: bool,
    ) -> [u8; Self::BYTE_SIZE] {
        let mut packed_ops = [[0.0f32; 4]; 8];
        packed_ops[0] = parent_box_phys;
        Self::serialize_raw(
            packed_ops,
            0.0,
            uv_rect,
            parent_radii_phys,
            phys_size,
            1.0,
            1.0,
            src_is_srgb,
            false,
            false,
            [1.0, 1.0],
            3.0,
        )
    }

    /// Packs this uniform block into little-endian bytes with zero `unsafe`.
    #[inline]
    pub fn to_bytes(&self) -> [u8; Self::BYTE_SIZE] {
        self.to_bytes_with_mode(false)
    }

    /// Packs this uniform block (supports both legacy 3x3 matrix and staged parameter packing).
    #[inline]
    pub fn to_bytes_with_mode(&self, staged: bool) -> [u8; Self::BYTE_SIZE] {
        let m = self.color_matrix;
        if staged {
            let mut ops = Vec::with_capacity(7);
            if (m[0] - 1.0).abs() > 1e-4 {
                ops.push(iss_core::values::ColorFilterOp::Brightness(m[0]));
            }
            if (m[1] - 1.0).abs() > 1e-4 {
                ops.push(iss_core::values::ColorFilterOp::Contrast(m[1]));
            }
            if m[2] > 1e-4 {
                ops.push(iss_core::values::ColorFilterOp::Grayscale(m[2]));
            }
            if m[8] >= 0.5 {
                let rad = m[7].atan2(m[6]);
                ops.push(iss_core::values::ColorFilterOp::HueRotateDeg(rad.to_degrees()));
            }
            if m[3] > 1e-4 {
                ops.push(iss_core::values::ColorFilterOp::Invert(m[3]));
            }
            if (m[4] - 1.0).abs() > 1e-4 {
                ops.push(iss_core::values::ColorFilterOp::Saturate(m[4]));
            }
            if m[5] > 1e-4 {
                ops.push(iss_core::values::ColorFilterOp::Sepia(m[5]));
            }
            let (packed_ops, op_count) = Self::pack_ordered_ops(&ops);
            return Self::serialize_raw(
                packed_ops,
                op_count as f32,
                self.uv_rect,
                self.border_radius,
                self.phys_size,
                self.opacity,
                self.color_opacity,
                self.src_is_srgb,
                self.target_is_srgb,
                self.has_mask,
                self.mask_uv_max,
                0.0,
            );
        }
        let mut ops = [[0.0f32; 4]; 8];
        ops[0] = [m[0], m[1], m[2], m[3]];
        ops[1] = [m[4], m[5], m[6], m[7]];
        ops[2] = [m[8], m[9], m[10], m[11]];
        Self::serialize_raw(
            ops,
            999.0,
            self.uv_rect,
            self.border_radius,
            self.phys_size,
            self.opacity,
            self.color_opacity,
            self.src_is_srgb,
            self.target_is_srgb,
            self.has_mask,
            self.mask_uv_max,
            0.0,
        )
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn serialize_raw(
        ops: [[f32; 4]; 8],
        op_count_f: f32,
        uv_rect: [f32; 4],
        border_radius: [f32; 4],
        phys_size: [f32; 2],
        opacity: f32,
        color_opacity_legacy: f32,
        src_is_srgb: bool,
        target_is_srgb: bool,
        has_mask: bool,
        mask_uv_max: [f32; 2],
        sdf_kind: f32,
    ) -> [u8; Self::BYTE_SIZE] {
        let mut out = [0u8; Self::BYTE_SIZE];
        let mut off = 0usize;
        let mut push_vec4 = |v: [f32; 4]| {
            for f in v {
                out[off..off + 4].copy_from_slice(&f.to_le_bytes());
                off += 4;
            }
        };
        for row in ops {
            push_vec4(row);
        }
        push_vec4(uv_rect);
        push_vec4(border_radius);
        push_vec4([phys_size[0], phys_size[1], opacity, op_count_f]);
        push_vec4([
            if src_is_srgb { 1.0 } else { 0.0 },
            if target_is_srgb { 1.0 } else { 0.0 },
            if has_mask { 1.0 } else { 0.0 },
            mask_uv_max[0],
        ]);
        push_vec4([mask_uv_max[1], sdf_kind, color_opacity_legacy, 0.0]);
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
const _: () = assert!(MaskCompositeUniforms::BYTE_SIZE.is_multiple_of(16));
const _: () = assert!(MixBlendUniforms::BYTE_SIZE.is_multiple_of(16));
const _: () = assert!(GaussianBlurUniforms::BYTE_SIZE.is_multiple_of(16));
const _: () = assert!(ColorFilterUniforms::BYTE_SIZE.is_multiple_of(16));
const _: () = assert!(TransformUniforms::BYTE_SIZE.is_multiple_of(16));

/// 496-byte 16-byte-aligned uniform payload for [`GRADIENT_WGSL`].
#[derive(Debug, Clone, Copy)]
pub struct GradientUniforms;

impl GradientUniforms {
    pub const BYTE_SIZE: usize = 496;

    #[allow(clippy::too_many_arguments)]
    pub fn pack_bytes(
        kind: u32,
        repeating: bool,
        interp_code: u32,
        stop_count: u32,
        geom: [f32; 4],
        repeat_start: f32,
        repeat_span: f32,
        phys_size: [f32; 2],
        border_radius: [f32; 4],
        target_is_srgb: bool,
        has_clip_mask: bool,
        mask_uv_max: [f32; 2],
        opacity: f32,
        anchor_phys: [f32; 2],
        tile_size_phys: [f32; 2],
        stride_phys: [f32; 2],
        repeat_mode: u32,
        inline_colors: &[[f32; 4]; 16],
        inline_meta: &[[f32; 4]; 8],
    ) -> [u8; Self::BYTE_SIZE] {
        let mut out = [0u8; Self::BYTE_SIZE];
        let mut off = 0usize;
        let mut push_vec4 = |v: [f32; 4]| {
            for f in v {
                out[off..off + 4].copy_from_slice(&f.to_le_bytes());
                off += 4;
            }
        };
        push_vec4([
            kind as f32,
            if repeating { 1.0 } else { 0.0 },
            interp_code as f32,
            stop_count as f32,
        ]);
        push_vec4(geom);
        push_vec4([repeat_start, repeat_span, phys_size[0], phys_size[1]]);
        push_vec4(border_radius);
        push_vec4([
            if target_is_srgb { 1.0 } else { 0.0 },
            if has_clip_mask { 1.0 } else { 0.0 },
            mask_uv_max[0],
            mask_uv_max[1],
        ]);
        push_vec4([opacity, anchor_phys[0], anchor_phys[1], tile_size_phys[0]]);
        push_vec4([tile_size_phys[1], stride_phys[0], stride_phys[1], repeat_mode as f32]);
        for &c in inline_colors {
            push_vec4(c);
        }
        for &m in inline_meta {
            push_vec4(m);
        }
        out
    }
}

const _: () = assert!(GradientUniforms::BYTE_SIZE.is_multiple_of(16));
