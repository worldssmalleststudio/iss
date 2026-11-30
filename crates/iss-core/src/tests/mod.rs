//! Unit tests for `iss-core` style IR, parser, typed builders, and CSS emitter.

mod ir_and_layout;
mod m13_to_m15;
mod m17_selectors;
mod m18_states_p2;
mod m19_responsive_dark;
mod m20_theme_vars;
mod visual_and_effects;

use crate::{parse_classes, IssStyle};

pub(super) fn assert_tw_eq(cls: &str, typed: IssStyle) {
    let parsed = parse_classes(cls).unwrap_or_else(|e| panic!("failed to parse '{cls}': {e}"));
    assert_eq!(parsed, typed, "mismatch for '{cls}'");
}
