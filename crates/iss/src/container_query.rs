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
    AlignContent, AlignItems, FlexDirection, FlexWrap, GridAutoFlow, GridTrack, IssLength,
    IssStyle, JustifyContent, JustifyItems, SelectorEvalContext,
};

use crate::iss_box::IssBoxConfig;

/// Single ancestor container query frame pushed by a `@container` or `@container/<name>` widget.
#[derive(Debug, Clone, PartialEq)]
pub struct ContainerQueryFrame {
    /// Resolved content-box inline width of the query container in CSS pixels.
    pub width: f32,
    /// Optional container name from `@container/<name>`.
    pub name: Option<String>,
}

impl ContainerQueryFrame {
    #[inline]
    pub fn new(width: f32, name: Option<&str>) -> Self {
        Self {
            width: width.max(0.0),
            name: name.filter(|s| !s.is_empty()).map(str::to_owned),
        }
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
    pub(crate) fn from_style(style: &IssStyle) -> Self {
        let sref = style.as_style_ref();
        let computed = sref.compute_default();
        let flex_direction = sref.flex_direction();
        let resolved_rtl = sref.rtl_flipped();
        Self {
            flex_direction,
            flex_wrap: sref.flex_wrap(),
            gap_x: sref.gap_x(),
            gap_y: sref.gap_y(),
            space_x: sref.space_x(),
            space_y: sref.space_y(),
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
        }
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
        crate::frame_context::FrameContext::with(|ctx| {
            ctx.cq_depth.set(ctx.cq_depth.get() + 1);
        });
        crate::selector_ctx::inc_selector_depth();
        crate::frame_context::FrameContext::with(|ctx| {
            ctx.cq_stack
                .borrow_mut()
                .push(ContainerQueryFrame::new(width, name));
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
            crate::frame_context::FrameContext::with(|ctx| {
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

    let mut surface_w = match cfg.style_width {
        Some(IssLength::Px(px)) => px + cfg.content_extra.width,
        Some(IssLength::Ch(ch)) => ch * 8.0 + cfg.content_extra.width,
        Some(IssLength::Percent(p)) if avail_surface.is_finite() => {
            avail_surface * (p / 100.0) + cfg.content_extra.width
        }
        Some(IssLength::CalcLinear(p, x)) if avail_surface.is_finite() => {
            IssLength::eval_calc_linear(p, x, avail_surface) + cfg.content_extra.width
        }
        Some(IssLength::Fraction(n, d)) if avail_surface.is_finite() && d > 0 => {
            avail_surface * (f32::from(n) / f32::from(d)) + cfg.content_extra.width
        }
        Some(
            IssLength::Full
            | IssLength::Screen
            | IssLength::Svw
            | IssLength::Lvw
            | IssLength::Dvw
            | IssLength::Svh
            | IssLength::Lvh
            | IssLength::Dvh,
        ) => {
            if avail_surface.is_finite() {
                avail_surface
            } else {
                limits.min().width
            }
        }
        _ => {
            // `container-type: inline-size` establishes inline-size containment: an auto-width
            // block/container takes its available inline width rather than shrinking to content.
            if avail_surface.is_finite() {
                avail_surface
            } else {
                limits.min().width
            }
        }
    };

    if cfg.max_width.is_finite() {
        surface_w = surface_w.min(cfg.max_width);
    }
    if let Some(max_l) = cfg.max_width_len {
        let resolved_max = match max_l {
            IssLength::Px(px) => Some(px + cfg.content_extra.width),
            IssLength::Percent(p) if avail_surface.is_finite() => Some(avail_surface * (p / 100.0)),
            IssLength::CalcLinear(p, x) if avail_surface.is_finite() => {
                Some(IssLength::eval_calc_linear(p, x, avail_surface))
            }
            IssLength::Fraction(n, d) if avail_surface.is_finite() && d > 0 => {
                Some(avail_surface * (f32::from(n) / f32::from(d)))
            }
            IssLength::Full if avail_surface.is_finite() => Some(avail_surface),
            _ => None,
        };
        if let Some(m) = resolved_max {
            surface_w = surface_w.min(m);
        }
    }
    if let Some(min_l) = cfg.min_width {
        let resolved_min = match min_l {
            IssLength::Px(px) => Some(px + cfg.content_extra.width),
            IssLength::Percent(p) if avail_surface.is_finite() => Some(avail_surface * (p / 100.0)),
            IssLength::CalcLinear(p, x) if avail_surface.is_finite() => {
                Some(IssLength::eval_calc_linear(p, x, avail_surface))
            }
            IssLength::Fraction(n, d) if avail_surface.is_finite() && d > 0 => {
                Some(avail_surface * (f32::from(n) / f32::from(d)))
            }
            IssLength::Full if avail_surface.is_finite() => Some(avail_surface),
            _ => None,
        };
        if let Some(m) = resolved_min {
            surface_w = surface_w.max(m);
        }
    }
    if avail_surface.is_finite() {
        surface_w = surface_w.min(avail_surface);
    }
    if limits.min().width > 0.0 && cfg.style_width.is_none() {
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
