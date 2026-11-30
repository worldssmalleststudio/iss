//! Styled Iced widget constructors and container/fast-path builders.

mod container;
mod layout_builders;
mod text_and_controls;

pub(crate) use container::wrap_in_styled_container;
#[cfg(test)]
pub(crate) use text_and_controls::InteractiveSnapshot;
pub use container::{box_tw, box_tw_force_iss_box, col_tw_force_iss_box, row_tw_force_iss_box};
pub use layout_builders::{
    col_tw, columns_tw, flex_tw, flow_tw, grid_tw, image_tw, inline_box_tw, row_tw, stack_tw,
};
pub use text_and_controls::{
    button_tw, input_tw, list_item_tw, list_tw, text_tw, text_tw_force_extended,
};
