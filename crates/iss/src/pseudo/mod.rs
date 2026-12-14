//! Real rendered Tailwind CSS v4 pseudo-elements (`before:`, `after:`, `first-line:`,
//! `first-letter:`) integrated directly into unified [`crate::IssBox`] and [`crate::IssText`].

pub(crate) mod types;

pub(crate) use types::{
    build_pseudo_box, extract_first_pseudo_config, extract_inline_pseudo_run, is_pseudo_absolute,
    is_pseudo_block, pseudo_z_index, resolve_generated_pseudo_style, resolve_offset_px,
    try_draw_rounded_clipped_solid_pseudo, FirstPseudoConfig, InlinePseudoRun,
};

/// Backwards-compatible type alias for unified [`crate::IssBox`] (which now handles `before:` and
/// `after:` pseudo-elements natively without a separate wrapper widget).
pub type IssPseudoBox<'a, Message, Theme, Renderer> =
    crate::iss_box::IssBox<'a, Message, Theme, Renderer>;
