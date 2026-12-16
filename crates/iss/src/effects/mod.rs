//! Section 8 Effects rendering for ISS (`#106..#119`):
//! - Outer box shadows, inset box shadows, and inset rings
//! - Paragraph text shadows
//! - W3C Compositing & Blending Level 1 blend modes (`bg-blend-*`, `mix-blend-*`)
//! - CSS Masks (`mask-*` linear, radial, conic, edge gradients, clip/origin/size/position/repeat/composite/mode)
//! - Offscreen opacity, mask, and backdrop compositing (`tiny-skia` software compositor + safe `wgpu` fallback)

mod blend;
pub(crate) mod compositor;
pub(crate) mod masks;
#[cfg(any(feature = "wgpu", feature = "tiny-skia", test))]
mod pixel_rect;
pub(crate) mod shadows;
mod text_shadow;
pub(crate) mod tiling;

pub(crate) use blend::{bg_to_mix_blend, blend_rgba};
#[cfg(any(feature = "wgpu", feature = "tiny-skia"))]
pub(crate) use pixel_rect::PixelRect;
#[cfg(feature = "tiny-skia")]
pub(crate) use compositor::{
    active_backdrop_flush_key, barrier_active_backdrop, clear_active_backdrop_rounded,
    downcast_skia_mut, flush_active_backdrop_if_intersects, hash_skia_layers,
    with_active_backdrop, with_overlay_skia_backdrop, OffscreenBuffer, SkiaBackdropClipGuard,
};
#[cfg(feature = "wgpu")]
pub(crate) use compositor::{current_overlay_confirmed_device_epoch, observe_viewport_scale};
#[cfg(any(feature = "tiny-skia", feature = "wgpu"))]
pub(crate) use compositor::{
    current_overlay_draw_bounds, current_overlay_viewport_size, flush_active_backdrop,
};
pub(crate) use compositor::{
    active_backdrop_rounded_clip, current_inherited_fallback_opacity, draw_subtree_rounded_clip,
    draw_subtree_with_opacity_and_mask_with_pad,
    draw_with_mix_blend, has_active_backdrop, is_in_overlay_draw, run_backdrop_group_clipped,
    with_backdrop_tracked_translation, FallbackOpacityGuard, OverlayDrawGuard, RenderScaleGuard,
};
pub use compositor::{current_render_scale, with_fallback_opacity_mode, with_render_scale};
#[cfg(feature = "tiny-skia")]
pub use compositor::rasterize_skia_layers_fast;
#[cfg(feature = "wgpu")]
pub(crate) use masks::cached_gpu_mask_r8;
#[cfg(feature = "tiny-skia")]
pub(crate) use masks::eval_mask_field;
#[cfg(feature = "tiny-skia")]
pub(crate) use shadows::gaussian_blur_alpha;
pub(crate) use shadows::{
    draw_inset_ring, draw_inset_shadows, draw_outer_shadows, f32_q, fnv1a_u64,
    needs_custom_outer_shadow, resolve_inset_shadow_layers, resolve_outer_shadow_layers,
    rounded_rect_sdf,
};
pub(crate) use text_shadow::{
    draw_paragraph_text_shadow, draw_raw_text_shadow, resolve_text_shadow_layers,
};
