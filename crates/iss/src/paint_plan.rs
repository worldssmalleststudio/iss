//! Backend-agnostic DisplayList (`PaintPlan` / `PaintOp`) for ISS v0.4.
//!
//! Analogous to Ladybird's `PaintingCommand` / `DisplayList`: every widget records concrete
//! logical-pixel drawing commands into a pooled `PaintPlan` with ZERO backend `#[cfg]` guards
//! and ZERO `Any` renderer downcasts. Execution dispatches through `crate::backend::execute_plan`
//! onto the sealed `CompositorBackend` trait (`WgpuBackend` and `SkiaBackend`).

#![deny(
    clippy::wildcard_enum_match_arm,
    unreachable_patterns,
    unused_variables,
    dead_code
)]

use std::sync::Arc;

use iced::widget::image as widget_image;
use iced::{Color, Point, Rectangle, Shadow};
use iced_graphics::text::cosmic_text as ct;
use iss_core::values::{CompositorHint, FilterChain, ResolvedClipGeometry};
use iss_core::{BorderStyle, MixBlendMode, ResolvedCorners};

/// Identifies a child or custom draw slot closure supplied alongside a [`PaintPlan`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ChildSlot(pub(crate) u16);

/// Concrete geometric clip specification (`ref_box` + resolved shape).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LayerClipSpec {
    pub(crate) ref_box: Rectangle,
    pub(crate) shape: ResolvedClipGeometry,
}

/// Semantic role of a [`PaintOp::PushLayer`] boundary shared across both backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LayerRole {
    /// Standard Iced layer isolation (z-order / clip / border separation).
    Standard,
    /// Foreground layer immediately following [`PaintOp::DrawBackdrop`]; opens a real
    /// compositing layer only when the preceding `DrawBackdrop` emitted a filtered backdrop.
    BackdropForeground { flush_on_pop: bool },
    /// Isolation layer above a custom background or inset ring/shadow.
    AboveCustomBg {
        skip_for_backdrop: bool,
        flush_backdrop_first: bool,
    },
}

/// Background fill / ring painting command recorded in a [`PaintPlan`].
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BackgroundPaintOp {
    /// Solid color (and optional quad shadow) fill with per-corner radii.
    Solid {
        bounds: Rectangle,
        color: Color,
        radius: ResolvedCorners,
        shadow: Shadow,
        snap: bool,
    },
    /// Outer CSS `ring-*` halo painted underneath the element surface.
    OuterRing {
        bounds: Rectangle,
        width: f32,
        color: Color,
        outer_radius: ResolvedCorners,
        opaque_solid_fill: bool,
        uniform_solid_border: Option<(f32, Color)>,
    },
    /// Inset CSS `inset-ring-*` or `ring-inset` ring painted over the background.
    InsetRing {
        bounds: Rectangle,
        width: f32,
        color: Color,
        radius: ResolvedCorners,
    },
    /// Multi-layer / gradient / image background rendered via an indexed slot closure.
    CustomSlot(ChildSlot),
}

/// Box-shadow painting command (outer or inset).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoxShadowPaintOp {
    OuterSlot(ChildSlot),
    InsetSlot(ChildSlot),
}

/// Border, outline, or divider painting command.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum BorderPaintOp {
    /// Fast-path uniform solid border quad.
    UniformSolid {
        bounds: Rectangle,
        width: f32,
        color: Color,
        radius: ResolvedCorners,
    },
    /// Per-side, patterned (`dashed`/`dotted`/`double`), or outline border slot.
    StyledSlot(ChildSlot),
    /// Straight divider stroke between two points.
    Divider {
        from: Point,
        to: Point,
        width: f32,
        color: Color,
        style: BorderStyle,
    },
}

/// Unified `cosmic-text 0.15` raw shaped buffer draw command (L1 pinned by `FrameContext`).
#[derive(Debug, Clone)]
pub(crate) enum TextPaintOp {
    RawBuffer {
        buffer: Arc<ct::Buffer>,
        position: Point,
        color: Color,
        clip_bounds: Rectangle,
    },
}

/// Rasterized SVG draw command.
#[derive(Debug, Clone)]
pub(crate) enum SvgPaintOp {
    RasterImage {
        handle: widget_image::Handle,
        bounds: Rectangle,
        clip_bounds: Rectangle,
        opacity: f32,
        linear_filter: bool,
    },
    /// Synchronous RGBA8 raster blit routed through ISS's GPU primitive pipeline on `wgpu`
    /// (bypassing `iced_wgpu`'s 2 MiB async upload cutoff and sublayer-4 image ordering).
    RasterRgba {
        cache_key: u64,
        rgba: Arc<[u8]>,
        width_px: u32,
        height_px: u32,
        bounds: Rectangle,
        clip_bounds: Rectangle,
        opacity: f32,
        linear_filter: bool,
    },
}

/// Backend-agnostic DisplayList command executed exhaustively by every `CompositorBackend`.
///
/// ZERO `#[cfg(feature = "wgpu")]` or `#[cfg(feature = "tiny-skia")]` guards anywhere here.
#[derive(Debug, Clone)]
pub(crate) enum PaintOp {
    /// Pushes a geometric clip rectangle (and optional resolved clip geometry).
    PushClip {
        bounds: Rectangle,
        shape: ResolvedClipGeometry,
    },
    /// Pops the most recently pushed geometric clip.
    PopClip,

    /// Opens a compositing / isolation layer boundary (`opacity`, `filter`, `clip-path`, `blend`,
    /// or `with_layer` z-order separation).
    PushLayer {
        border_box: Rectangle,
        ink_bounds: Rectangle,
        opacity: f32,
        blend: MixBlendMode,
        filters: FilterChain,
        clip_path: Option<LayerClipSpec>,
        isolate: bool,
        hint: CompositorHint,
        cache_key: Option<u64>,
        role: LayerRole,
    },
    /// Pops the most recently pushed compositing / isolation layer.
    PopLayer,

    /// Samples the enclosing backdrop-root surface with parent rounded-clip applied BEFORE
    /// backdrop blur/filter execution so rounded overflow corners never bleed unclipped pixels.
    DrawBackdrop {
        bounds: Rectangle,
        eff_radius: ResolvedCorners,
        filters: FilterChain,
        opacity: f32,
        flush_before_read: bool,
        parent_rounded_clip: Option<(Rectangle, ResolvedCorners)>,
    },

    DrawBackground(BackgroundPaintOp),
    DrawBoxShadow(BoxShadowPaintOp),
    DrawBorder(BorderPaintOp),
    DrawText(TextPaintOp),
    DrawSvg(SvgPaintOp),
    DrawChild(ChildSlot),
}

/// Pooled DisplayList recording a widget's backend-agnostic paint commands.
#[derive(Debug, Default)]
pub(crate) struct PaintPlan {
    pub(crate) ops: Vec<PaintOp>,
}

impl PaintPlan {
    #[inline]
    pub(crate) fn clear(&mut self) {
        self.ops.clear();
    }

    #[inline]
    pub(crate) fn push(&mut self, op: PaintOp) {
        self.ops.push(op);
    }
}

/// Ergonomic builder recording commands into a pooled [`PaintPlan`].
pub(crate) struct PaintPlanBuilder {
    plan: PaintPlan,
}

impl PaintPlanBuilder {
    #[inline]
    pub(crate) fn from_plan(mut plan: PaintPlan) -> Self {
        plan.clear();
        Self { plan }
    }

    #[inline]
    pub(crate) fn push_clip(&mut self, bounds: Rectangle, shape: ResolvedClipGeometry) {
        self.plan.push(PaintOp::PushClip { bounds, shape });
    }

    #[inline]
    pub(crate) fn pop_clip(&mut self) {
        self.plan.push(PaintOp::PopClip);
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn push_layer(
        &mut self,
        border_box: Rectangle,
        ink_bounds: Rectangle,
        opacity: f32,
        blend: MixBlendMode,
        filters: FilterChain,
        clip_path: Option<LayerClipSpec>,
        isolate: bool,
        hint: CompositorHint,
        cache_key: Option<u64>,
        role: LayerRole,
    ) {
        self.plan.push(PaintOp::PushLayer {
            border_box,
            ink_bounds,
            opacity,
            blend,
            filters,
            clip_path,
            isolate,
            hint,
            cache_key,
            role,
        });
    }

    #[inline]
    pub(crate) fn pop_layer(&mut self) {
        self.plan.push(PaintOp::PopLayer);
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_backdrop(
        &mut self,
        bounds: Rectangle,
        eff_radius: ResolvedCorners,
        filters: FilterChain,
        opacity: f32,
        flush_before_read: bool,
        parent_rounded_clip: Option<(Rectangle, ResolvedCorners)>,
    ) {
        self.plan.push(PaintOp::DrawBackdrop {
            bounds,
            eff_radius,
            filters,
            opacity,
            flush_before_read,
            parent_rounded_clip,
        });
    }

    #[inline]
    pub(crate) fn draw_background(&mut self, op: BackgroundPaintOp) {
        self.plan.push(PaintOp::DrawBackground(op));
    }

    #[inline]
    pub(crate) fn draw_box_shadow(&mut self, op: BoxShadowPaintOp) {
        self.plan.push(PaintOp::DrawBoxShadow(op));
    }

    #[inline]
    pub(crate) fn draw_border(&mut self, op: BorderPaintOp) {
        self.plan.push(PaintOp::DrawBorder(op));
    }

    #[inline]
    pub(crate) fn draw_text(&mut self, op: TextPaintOp) {
        self.plan.push(PaintOp::DrawText(op));
    }

    #[inline]
    pub(crate) fn draw_svg(&mut self, op: SvgPaintOp) {
        self.plan.push(PaintOp::DrawSvg(op));
    }

    #[inline]
    pub(crate) fn draw_child(&mut self, slot: ChildSlot) {
        self.plan.push(PaintOp::DrawChild(slot));
    }

    #[inline]
    pub(crate) fn finish(self) -> PaintPlan {
        self.plan
    }
}
