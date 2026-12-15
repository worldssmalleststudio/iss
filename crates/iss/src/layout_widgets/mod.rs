//! Milestone 4 layout widgets for ISS:
//! - [`IssAspectRatio`] (`aspect-square`, `aspect-video`, `aspect-auto`, `aspect-<w>/<h>`, `aspect-[<value>]`)
//! - [`IssColumns`] (`columns-<N>`, `columns-3xs`..`columns-7xl`, `columns-auto`, `columns-[<value>]`)
//! - [`IssBoxDecoration`] (`box-decoration-clone`, `box-decoration-slice` multi-line inline fragment painting)

mod aspect_ratio;
mod box_decoration;
mod columns;

pub use aspect_ratio::IssAspectRatio;
pub(crate) use box_decoration::{InlineDecorationStyle, IssBoxDecorationTag};
pub use box_decoration::IssBoxDecoration;
pub use columns::IssColumns;
