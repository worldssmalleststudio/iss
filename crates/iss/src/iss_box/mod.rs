//! Unified single-allocation styled box widget ([`IssBox`]).
//!
//! Combines backgrounds, gradients, per-side/patterned borders, outlines, outer/inset shadows,
//! masks, blend modes, filters, backdrop filters, 2D/3D transforms, zoom, clipping, scrolling,
//! positioning, margins, cursor, and pointer-events in one widget node.

mod draw;
mod layout;
mod widget;

use iced::advanced::image as adv_image;
use iced::advanced::widget::tree::{self, Tree};
use iced::alignment;
use iced::widget::image as widget_image;
use iced::{Color, Element, Length, Padding, Shadow, Size};

use iss_core::{
    BorderStyle, BreakEdge, BreakInside, Clear, ColdBackground, ColdEffects, ColdFilters,
    ColdTransforms, Cursor, Float, IssLength, IssOffset, OutlineStyle, OverscrollBehavior,
    PointerEvents, ShadowPreset, StateStyle, Visibility,
};

use crate::flex_grid::FlexGridItemMeta;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IssItemMeta {
    pub(crate) has_position: bool,
    pub(crate) is_relative: bool,
    pub(crate) z_index: i16,
    pub(crate) z_explicit: bool,
    pub(crate) isolated: bool,
    pub(crate) has_mix_blend: bool,
    pub(crate) has_backdrop_filter: bool,
    pub(crate) has_pointer_events_auto: bool,
    pub(crate) float: Option<Float>,
    pub(crate) clear: Option<Clear>,
    pub(crate) break_before: Option<BreakEdge>,
    pub(crate) break_after: Option<BreakEdge>,
    pub(crate) break_inside: Option<BreakInside>,
    pub(crate) margin_bottom: f32,
    pub(crate) has_flex_grid: bool,
    pub(crate) flex_grid: FlexGridItemMeta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PosMode {
    None,
    Relative,
    Absolute,
}

/// Out-of-line storage for rare string/hover fields on [`IssBoxConfig`].
///
/// Bundling these into a single `Option<Box<IssBoxExtras>>` keeps `IssBoxConfig`
/// 48+ bytes smaller and reduces `Drop` glue to a single null check on the common path.
pub(crate) struct IssBoxExtras {
    pub(crate) transform_arbitrary: Option<String>,
    pub(crate) cursor_custom: Option<String>,
    pub(crate) hover_cursor: Option<Cursor>,
    pub(crate) hover_state: Option<StateStyle>,
}

impl IssBoxExtras {
    #[inline]
    pub(crate) fn pack(
        transform_arbitrary: Option<String>,
        cursor_custom: Option<String>,
        hover_cursor: Option<Cursor>,
        hover_state: Option<StateStyle>,
    ) -> Option<Box<Self>> {
        if transform_arbitrary.is_none()
            && cursor_custom.is_none()
            && hover_cursor.is_none()
            && hover_state.is_none()
        {
            None
        } else {
            Some(Box::new(Self {
                transform_arbitrary,
                cursor_custom,
                hover_cursor,
                hover_state,
            }))
        }
    }
}

/// Complete configuration for one unified [`IssBox`] widget.
pub(crate) struct IssBoxConfig {
    // Surface box
    pub(crate) width: Length,
    pub(crate) height: Length,
    pub(crate) max_width: f32,
    pub(crate) max_height: f32,
    pub(crate) border_pad: Padding,
    pub(crate) user_pad: Padding,
    pub(crate) align_x: Option<alignment::Horizontal>,
    pub(crate) align_y: Option<alignment::Vertical>,
    pub(crate) content_is_layout_delegate: bool,
    pub(crate) background: Option<Color>,
    pub(crate) cold_bg: Option<ColdBackground>,
    pub(crate) cold_effects: Option<ColdEffects>,
    pub(crate) cold_filters: Option<ColdFilters>,
    pub(crate) cold_transforms: Option<ColdTransforms>,
    pub(crate) shadow_preset: Option<ShadowPreset>,
    pub(crate) opacity: f32,
    pub(crate) border_widths: [f32; 4],
    pub(crate) border_colors: [Color; 4],
    pub(crate) border_style: BorderStyle,
    pub(crate) border_radius: [f32; 4],
    pub(crate) shadow: Shadow,
    pub(crate) text_color: Option<Color>,

    // Outline (`outline-*` / `outline-offset-*`)
    pub(crate) outline: Option<(f32, OutlineStyle, Color, f32)>,

    // Clipping / Overflow / Scroll
    pub(crate) is_scrollable: bool,
    pub(crate) is_clipped: bool,
    pub(crate) clip_x: bool,
    pub(crate) clip_y: bool,
    pub(crate) clip_rounded: bool,
    pub(crate) allow_overflow_x: bool,
    pub(crate) allow_overflow_y: bool,
    pub(crate) overscroll_x: Option<OverscrollBehavior>,
    pub(crate) overscroll_y: Option<OverscrollBehavior>,

    // Sizing / Aspect ratio constraints
    pub(crate) aspect_ratio: Option<f32>,
    pub(crate) needs_sized: bool,
    pub(crate) style_width: Option<IssLength>,
    pub(crate) style_height: Option<IssLength>,
    pub(crate) min_width: Option<IssLength>,
    pub(crate) max_width_len: Option<IssLength>,
    pub(crate) min_height: Option<IssLength>,
    pub(crate) max_height_len: Option<IssLength>,
    pub(crate) content_extra: Size,
    pub(crate) flex_grow: bool,
    pub(crate) is_flex_1: bool,
    pub(crate) abs_stretch_x: bool,
    pub(crate) abs_stretch_y: bool,

    // Ring, Inset Ring & Visibility
    pub(crate) ring_width: f32,
    pub(crate) ring_color: Color,
    pub(crate) ring_inset: bool,
    pub(crate) inset_ring_width: f32,
    pub(crate) inset_ring_color: Option<Color>,
    pub(crate) visibility: Visibility,

    // Outer Margin
    pub(crate) margin: [f32; 4],
    pub(crate) has_margin: bool,
    pub(crate) margin_auto_mask: u8,

    // Positioning
    pub(crate) pos_mode: PosMode,
    pub(crate) pos_top: Option<IssOffset>,
    pub(crate) pos_right: Option<IssOffset>,
    pub(crate) pos_bottom: Option<IssOffset>,
    pub(crate) pos_left: Option<IssOffset>,

    // Section 13: Interactivity (#165 cursor, #167 pointer-events) & boxed rare extras
    pub(crate) cursor: Option<Cursor>,
    pub(crate) pointer_events: Option<PointerEvents>,
    pub(crate) extras: Option<Box<IssBoxExtras>>,

    // Unified child metadata for parent containers
    pub(crate) meta: IssItemMeta,
}

impl IssBoxConfig {
    #[inline]
    pub(super) fn transform_arbitrary(&self) -> Option<&str> {
        self.extras
            .as_deref()
            .and_then(|e| e.transform_arbitrary.as_deref())
    }

    #[inline]
    pub(super) fn cursor_custom(&self) -> Option<&str> {
        self.extras
            .as_deref()
            .and_then(|e| e.cursor_custom.as_deref())
    }

    #[inline]
    pub(super) fn hover_cursor(&self) -> Option<Cursor> {
        self.extras.as_deref().and_then(|e| e.hover_cursor)
    }

    #[inline]
    pub(super) fn hover_state(&self) -> Option<&StateStyle> {
        self.extras.as_deref().and_then(|e| e.hover_state.as_ref())
    }
}

#[inline]
fn scale_color_alpha(mut c: Color, opacity: f32) -> Color {
    if opacity < 0.999 {
        c.a = (c.a * opacity).clamp(0.0, 1.0);
    }
    c
}

/// Returns `true` if any descendant within the current isolation boundary uses `mix-blend-mode != normal`
/// or an active `backdrop-filter`.
pub(crate) fn subtree_needs_backdrop(tree: &Tree) -> bool {
    if tree.tag == tree::Tag::of::<IssItemMeta>() {
        let meta = tree.state.downcast_ref::<IssItemMeta>();
        if meta.has_backdrop_filter {
            return true;
        }
        if meta.has_mix_blend {
            return true;
        }
        // Per CSS Filter Effects 2 & Compositing 1, `isolation: isolate` isolates `mix-blend-mode`
        // descendants, NOT `backdrop-filter` descendants (which still sample the enclosing backdrop).
        if meta.isolated {
            return subtree_needs_backdrop_filter(tree);
        }
    }
    for child in &tree.children {
        if subtree_needs_backdrop(child) {
            return true;
        }
    }
    false
}

pub(crate) fn subtree_needs_backdrop_filter(tree: &Tree) -> bool {
    for child in &tree.children {
        if child.tag == tree::Tag::of::<IssItemMeta>()
            && child.state.downcast_ref::<IssItemMeta>().has_backdrop_filter
        {
            return true;
        }
        if subtree_needs_backdrop_filter(child) {
            return true;
        }
    }
    false
}

pub(crate) fn subtree_needs_mix_blend(tree: &Tree) -> bool {
    if tree.tag == tree::Tag::of::<IssItemMeta>() {
        let meta = tree.state.downcast_ref::<IssItemMeta>();
        if meta.has_mix_blend {
            return true;
        }
        if meta.isolated {
            return false;
        }
    }
    for child in &tree.children {
        if subtree_needs_mix_blend(child) {
            return true;
        }
    }
    false
}

/// Unified single-allocation ISS container widget.
pub struct IssBox<'a, Message, Theme, Renderer> {
    pub(super) content: Element<'a, Message, Theme, Renderer>,
    pub(super) cfg: IssBoxConfig,
}

impl<'a, Message, Theme, Renderer> IssBox<'a, Message, Theme, Renderer> {
    pub(crate) fn new(content: Element<'a, Message, Theme, Renderer>, cfg: IssBoxConfig) -> Self {
        Self { content, cfg }
    }

    #[inline]
    pub(crate) fn into_content(self) -> Element<'a, Message, Theme, Renderer> {
        self.content
    }
}


impl<'a, Message, Theme, Renderer> From<IssBox<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: adv_image::Renderer<Handle = widget_image::Handle> + 'static,
{
    fn from(b: IssBox<'a, Message, Theme, Renderer>) -> Self {
        Element::new(b)
    }
}
