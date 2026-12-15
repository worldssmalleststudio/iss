//! Styled Iced widget constructors, native `.tw(...)` ergonomics, and container/fast-path builders.

mod container;
mod layout_builders;
pub(crate) mod text_and_controls;
mod tw_ext;
mod tw_ext_more;

pub(crate) use container::{
    build_iss_box_config_and_inner, build_iss_box_config_with_ctx, is_live_animation_preset,
    resolve_box_alignment, resolve_box_lengths_pub, style_has_active_animation,
    style_has_transition, wrap_in_styled_container,
};
pub(crate) use text_and_controls::ControlVisuals;
#[cfg(test)]
pub(crate) use text_and_controls::InteractiveSnapshot;
#[cfg(feature = "wgpu")]
pub(crate) use tw_ext::{iss_aligned_button_cache_hash, iss_native_text_cache_hash};
#[cfg(test)]
#[cfg(test)]
pub(crate) use tw_ext::strip_control_surface_for_outer;
pub use container::{
    box_tw, box_tw_force_iss_box, box_tw_state, col_tw_force_iss_box, row_tw_force_iss_box,
};
pub use layout_builders::{
    col_tw, col_tw_state, columns_tw, flex_tw, flex_tw_state, flow_tw, grid_tw, grid_tw_state,
    image_tw, inline_box_tw, row_tw, row_tw_state, stack_tw,
};
pub use text_and_controls::{
    button_tw, button_tw_state, input_tw, input_tw_state, list_item_tw, list_tw, text_tw,
    text_tw_force_extended, text_tw_state,
};
pub use tw_ext::TwExt;
