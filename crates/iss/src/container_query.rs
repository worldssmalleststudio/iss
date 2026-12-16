//! Zero-`unsafe` layout-time container query engine (`@container`, `@container/<name>`,
//! `@container-normal`, `@3xs:`..`@7xl:`, `@max-3xs:`..`@max-7xl:`, `@min-[...]:`, `@max-[...]:`).
//!
//! When an [`crate::IssSelectorBox`] or [`crate::IssPseudoBox`] carries `@container` (or
//! `@container/<name>`), it resolves its own content-box inline width during `layout()` (and
//! from laid-out `surface_bounds` during `draw()`/`on_event()`/`operate()`/`mouse_interaction()`)
//! and pushes a [`ContainerQueryFrame`] onto the thread-local stack via RAII [`ContainerQueryGuard`].
//! Descendants resolve `@sm:`, `@max-xs:`, `@min-[220px]/sidebar:`, etc. directly against the
//! nearest matching ancestor container's live width with zero `unsafe` and a single-branch O(1)
//! fast-skip (`CQ_DEPTH == 0`) for plain widgets.


use iced::advanced::layout;

use iss_core::values::ResolvedGridTemplate;
use iss_core::{
    AlignContent, AlignItems, FlexDirection, FlexWrap, GridAutoFlow, GridTrack, IssStyle,
    JustifyContent, JustifyItems, SelectorEvalContext,
};

use crate::iss_box::IssBoxConfig;

/// Single ancestor container query frame pushed by a `@container` or `@container/<name>` widget.
#[derive(Debug, Clone, PartialEq)]
pub struct ContainerQueryFrame {
    /// Resolved content-box inline width of the query container in CSS pixels.
    pub width: f32,
    /// Resolved content-box block height of a `container-type: size` container in CSS pixels,
    /// or `None` for `container-type: inline-size` containers (so `cqh`/`cqb` skip to the
    /// nearest `size` ancestor or fall back to viewport height per CSS Containment Level 3 §4).
    pub height: Option<f32>,
    /// Optional container name from `@container/<name>`.
    pub name: Option<String>,
    /// `true` when the container's inline axis is vertical (`writing-mode: vertical-*`), so
    /// `cqi` / `cqb` resolve against the physical height / width respectively.
    pub vertical: bool,
}

impl ContainerQueryFrame {
    #[inline]
    pub fn new(width: f32, name: Option<&str>) -> Self {
        Self::with_size(width, None, name)
    }

    #[inline]
    pub fn with_size(width: f32, height: Option<f32>, name: Option<&str>) -> Self {
        Self {
            width: width.max(0.0),
            height: height.and_then(|h| h.is_finite().then(|| h.max(0.0))),
            name: name.filter(|s| !s.is_empty()).map(str::to_owned),
            vertical: false,
        }
    }

    /// Marks this frame's inline axis as vertical (`writing-mode: vertical-*`).
    #[inline]
    pub fn with_vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    #[inline]
    pub fn name_str(&self) -> Option<&str> {
        self.name.as_deref()
    }
}

/// Snapshot of the active thread-local container query stack (for inspection and deterministic tests).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ContainerQueryStack {
    frames: Vec<ContainerQueryFrame>,
}

impl ContainerQueryStack {
    /// Captures the currently active container query stack on this thread.
    pub fn current() -> Self {
        if !has_active_container_query() {
            return Self { frames: Vec::new() };
        }
        crate::frame_context::FrameContext::with(|ctx| Self {
            frames: ctx.cq_stack.borrow().clone(),
        })
    }

    #[inline]
    pub fn frames(&self) -> &[ContainerQueryFrame] {
        &self.frames
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// Nearest enclosing query container width (matching unnamed `@3xs:`..`@7xl:` queries).
    #[inline]
    pub fn nearest_width(&self) -> Option<f32> {
        self.frames.last().map(|f| f.width)
    }

    /// Nearest enclosing query container width matching `name` (for `@sm/<name>:` queries).
    #[inline]
    pub fn width_for(&self, name: &str) -> Option<f32> {
        self.frames
            .iter()
            .rev()
            .find(|f| f.name_str() == Some(name))
            .map(|f| f.width)
    }
}

/// Dynamic layout properties resolved on a `@container`- or `dark:`-responsive flex/grid parent
/// and consumed once by its immediate child [`crate::IssFlex`] or [`crate::IssGrid`] during `layout()`.
#[derive(Debug, Clone)]
pub(crate) struct DynamicLayoutOverride {
    pub(crate) flex_direction: Option<FlexDirection>,
    pub(crate) flex_wrap: Option<FlexWrap>,
    pub(crate) gap_x: Option<f32>,
    pub(crate) gap_y: Option<f32>,
    pub(crate) space_x: Option<f32>,
    pub(crate) space_y: Option<f32>,
    pub(crate) space_x_reverse: bool,
    pub(crate) space_y_reverse: bool,
    pub(crate) justify_content: Option<JustifyContent>,
    pub(crate) align_content: Option<AlignContent>,
    pub(crate) align_items: Option<AlignItems>,
    pub(crate) justify_items: Option<JustifyItems>,
    pub(crate) grid_template_columns: Option<ResolvedGridTemplate>,
    pub(crate) grid_template_rows: Option<ResolvedGridTemplate>,
    pub(crate) grid_auto_flow: Option<GridAutoFlow>,
    pub(crate) grid_auto_columns: Option<GridTrack>,
    pub(crate) grid_auto_rows: Option<GridTrack>,
    /// `true` only when `flex_direction` was explicitly present and already flipped by RTL.
    pub(crate) rtl_flipped: bool,
    /// `true` when the parent style was evaluated under RTL direction.
    pub(crate) resolved_rtl: bool,
}

impl DynamicLayoutOverride {
    pub(crate) fn from_style(
        style: &IssStyle,
        sel_ctx: Option<&SelectorEvalContext>,
    ) -> Self {
        use iss_core::schema::PropId;
        let sref = style.as_style_ref();
        let computed = crate::frame_context::compute_style_live(&sref, sel_ctx);
        let mask = sref.prop_mask();
        let flex_direction = sref.flex_direction();
        let resolved_rtl = sref.rtl_flipped();
        let gap_x = if mask.contains(PropId::GapX) {
            Some(computed.layout.gap_x.resolve_px(0.0))
        } else {
            None
        };
        let gap_y = if mask.contains(PropId::GapY) {
            Some(computed.layout.gap_y.resolve_px(0.0))
        } else {
            None
        };
        let space_x = if mask.contains(PropId::SpaceX) {
            Some(computed.layout.space_x.resolve_px(0.0))
        } else {
            None
        };
        let space_y = if mask.contains(PropId::SpaceY) {
            Some(computed.layout.space_y.resolve_px(0.0))
        } else {
            None
        };
        Self {
            flex_direction,
            flex_wrap: sref.flex_wrap(),
            gap_x,
            gap_y,
            space_x,
            space_y,
            space_x_reverse: sref.space_x_reverse(),
            space_y_reverse: sref.space_y_reverse(),
            justify_content: sref.justify_content(),
            align_content: sref.align_content(),
            align_items: sref.align_items(),
            justify_items: sref.justify_items(),
            grid_template_columns: match computed.layout.grid_template_columns {
                ResolvedGridTemplate::None => None,
                other => Some(other),
            },
            grid_template_rows: match computed.layout.grid_template_rows {
                ResolvedGridTemplate::None => None,
                other => Some(other),
            },
            grid_auto_flow: sref.grid_auto_flow(),
            grid_auto_columns: sref.grid_auto_columns(),
            grid_auto_rows: sref.grid_auto_rows(),
            rtl_flipped: resolved_rtl && flex_direction.is_some(),
            resolved_rtl,
        }
    }
}

/// Fast O(1) check returning `true` only when inside at least one `@container` ancestor.
#[inline]
pub(crate) fn has_active_container_query() -> bool {
    crate::frame_context::FrameContext::with(|ctx| ctx.cq_depth.get() > 0)
}

/// Returns `(width, height_opt)` of the nearest active `@container` ancestor in O(1),
/// or `None` when no `@container` scope is active. Per CSS Containment Level 3 §4, `height_opt`
/// walks outward to the nearest `container-type: size` ancestor (skipping `inline-size` frames).
#[inline]
pub(crate) fn current_nearest_container_dims() -> Option<(f32, Option<f32>)> {
    if !has_active_container_query() {
        return None;
    }
    crate::frame_context::FrameContext::with(|fc| {
        let stack = fc.cq_stack.borrow();
        let width = stack.last()?.width;
        let height = stack.iter().rev().find_map(|f| f.height);
        Some((width, height))
    })
}

/// Returns whether the nearest active `@container` ancestor has a vertical inline axis.
#[inline]
pub(crate) fn current_nearest_container_vertical() -> bool {
    if !has_active_container_query() {
        return false;
    }
    crate::frame_context::FrameContext::with(|fc| fc.cq_stack.borrow().last().is_some_and(|f| f.vertical))
}

/// Copies the active container query stack widths into `ctx` (zero work when stack is empty).
#[inline]
pub(crate) fn snapshot_containers_into(ctx: &mut SelectorEvalContext) {
    if !has_active_container_query() {
        return;
    }
    crate::frame_context::FrameContext::with(|fc| {
        let stack = fc.cq_stack.borrow();
        if let Some(nearest) = stack.last() {
            ctx.container_width = Some(nearest.width);
            ctx.container_vertical = nearest.vertical;
        }
        ctx.container_height = stack.iter().rev().find_map(|f| f.height);
        for frame in stack.iter() {
            if let Some(ref name) = frame.name {
                ctx.push_named_container(name.as_str(), frame.width);
            }
        }
    });
}

/// RAII guard pushing a container query frame onto the thread-local stack.
pub(crate) struct ContainerQueryGuard {
    active: bool,
}

impl ContainerQueryGuard {
    #[inline]
    pub(crate) fn enter(width: f32, name: Option<&str>) -> Self {
        Self::enter_with_size(width, None, name)
    }

    #[inline]
    pub(crate) fn enter_with_size(width: f32, height: Option<f32>, name: Option<&str>) -> Self {
        Self::enter_with_axes(width, height, name, false)
    }

    #[inline]
    pub(crate) fn enter_with_axes(
        width: f32,
        height: Option<f32>,
        name: Option<&str>,
        vertical: bool,
    ) -> Self {
        crate::frame_context::FrameContext::with(|ctx| {
            ctx.cq_depth.set(ctx.cq_depth.get() + 1);
        });
        crate::selector_ctx::inc_selector_depth();
        crate::frame_context::FrameContext::with(|ctx| {
            ctx.cq_stack
                .borrow_mut()
                .push(ContainerQueryFrame::with_size(width, height, name).with_vertical(vertical));
        });
        Self { active: true }
    }

    #[inline]
    pub(crate) fn none() -> Self {
        Self { active: false }
    }
}

impl Drop for ContainerQueryGuard {
    #[inline]
    fn drop(&mut self) {
        if self.active {
            let _ = crate::frame_context::FrameContext::try_with(|ctx| {
                ctx.cq_stack.borrow_mut().pop();
                ctx.cq_depth.set(ctx.cq_depth.get().saturating_sub(1));
            });
            crate::selector_ctx::dec_selector_depth();
        }
    }
}

/// RAII guard handing a resolved [`DynamicLayoutOverride`] to an immediate child [`crate::IssFlex`]
/// or [`crate::IssGrid`] widget during `layout()`.
pub(crate) struct PendingLayoutOverrideGuard {
    prev: Option<DynamicLayoutOverride>,
    active: bool,
}

impl PendingLayoutOverrideGuard {
    #[inline]
    pub(crate) fn enter(ov: DynamicLayoutOverride) -> Self {
        let prev = crate::frame_context::FrameContext::with(|ctx| {
            ctx.pending_layout_override.borrow_mut().replace(ov)
        });
        Self { prev, active: true }
    }

    #[inline]
    pub(crate) fn none() -> Self {
        Self {
            prev: None,
            active: false,
        }
    }
}

impl Drop for PendingLayoutOverrideGuard {
    #[inline]
    fn drop(&mut self) {
        if self.active {
            let prev = self.prev.take();
            let _ = crate::frame_context::FrameContext::try_with(|ctx| {
                *ctx.pending_layout_override.borrow_mut() = prev;
            });
        }
    }
}

/// Consumes any pending dynamic layout override passed by an enclosing selector box.
#[inline]
pub(crate) fn take_pending_layout_override() -> Option<DynamicLayoutOverride> {
    crate::frame_context::FrameContext::with(|ctx| ctx.pending_layout_override.borrow_mut().take())
}

/// Computes the CSS content-box `(width, height)` of a `@container` box from its [`IssBoxConfig`]
/// and incoming Iced layout [`layout::Limits`], reading `ResolvedSize` directly from `ComputedLayout`.
pub(crate) fn compute_container_content_size(
    cfg: &IssBoxConfig,
    limits: &layout::Limits,
) -> (f32, f32) {
    let w = compute_container_content_width(cfg, limits);
    let avail_outer_h = limits.max().height;
    let margin_v = cfg.margin[0] + cfg.margin[2];
    let avail_h = if avail_outer_h.is_finite() {
        (avail_outer_h - margin_v).max(0.0)
    } else {
        f32::INFINITY
    };
    let mut surface_h = cfg
        .computed
        .layout
        .height
        .resolve_px(avail_h, cfg.content_extra.height)
        .unwrap_or(0.0);
    if surface_h > 0.0 {
        if let Some(m) = cfg
            .computed
            .layout
            .max_height
            .resolve_px(avail_h, cfg.content_extra.height)
        {
            surface_h = surface_h.min(m);
        }
        if let Some(m) = cfg
            .computed
            .layout
            .min_height
            .resolve_px(avail_h, cfg.content_extra.height)
        {
            surface_h = surface_h.max(m);
        }
        let insets_v =
            cfg.border_pad.top + cfg.border_pad.bottom + cfg.user_pad.top + cfg.user_pad.bottom;
        surface_h = (surface_h - insets_v).max(0.0);
    }
    (w, surface_h)
}

/// Computes the CSS content-box inline width of a `@container` box from its [`IssBoxConfig`] and
/// incoming Iced layout [`layout::Limits`], matching CSS Containment Level 3 (`container-type: inline-size`).
pub(crate) fn compute_container_content_width(cfg: &IssBoxConfig, limits: &layout::Limits) -> f32 {
    let avail_outer = limits.max().width;
    let margin_h = cfg.margin[1] + cfg.margin[3];
    let avail_surface = if avail_outer.is_finite() {
        (avail_outer - margin_h).max(0.0)
    } else {
        f32::INFINITY
    };

    let mut surface_w = cfg
        .computed
        .layout
        .width
        .resolve_px(avail_surface, cfg.content_extra.width)
        .unwrap_or_else(|| {
            if avail_surface.is_finite() {
                avail_surface
            } else {
                limits.min().width
            }
        });

    if cfg.max_width.is_finite() {
        surface_w = surface_w.min(cfg.max_width);
    }
    if let Some(m) = cfg
        .computed
        .layout
        .max_width
        .resolve_px(avail_surface, cfg.content_extra.width)
    {
        surface_w = surface_w.min(m);
    }
    if let Some(m) = cfg
        .computed
        .layout
        .min_width
        .resolve_px(avail_surface, cfg.content_extra.width)
    {
        surface_w = surface_w.max(m);
    }
    if avail_surface.is_finite() {
        surface_w = surface_w.min(avail_surface);
    }
    if limits.min().width > 0.0 && !cfg.computed.layout.width.is_definite() {
        surface_w = surface_w.max((limits.min().width - margin_h).max(0.0));
    }

    let insets = cfg.border_pad.left + cfg.border_pad.right + cfg.user_pad.left + cfg.user_pad.right;
    (surface_w - insets).max(0.0)
}

/// Runs a closure with a deterministic container query width active on the current thread
/// (useful for unit tests and headless resolution helpers).
pub fn with_container_width<R>(width: f32, name: Option<&str>, f: impl FnOnce() -> R) -> R {
    let _g = ContainerQueryGuard::enter(width, name);
    f()
}
