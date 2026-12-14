//! Unified ISS v0.4 style specification ([`StyleSpec`]), Ladybird-inspired 3-phase
//! [`ComputedStyle`] cascade engine, right-biased composition monoid, and pure CSS leaf enums.

pub mod compute;
pub mod computed;
pub mod enums;
pub mod monoid;
pub mod spec;
pub mod spec_api;

mod breakpoints;
mod combinators;
mod corners;
mod logical;
mod selector_eval;
mod selectors;
mod types;

pub use breakpoints::*;
pub use combinators::*;
pub use compute::{compute_data, compute_data_with_ctx};
pub use computed::{
    ComputedAnimation, ComputedEffects, ComputedInteraction, ComputedLayout, ComputedStyle,
    ComputedSurface, ComputedText, ComputedTextReset, EvalEnv, InheritedEnv, InheritedInteraction,
    ResolvedLineHeight, TextEnv,
};
pub use corners::*;
pub use enums::*;
pub use logical::*;
pub use monoid::{
    canonicalize_intra_tw, canonicalize_rules, compose_bg_image_decl, compose_box_shadow_decl,
    compose_filter_decl, compose_mask_image_decl, compose_prop_values, compose_transform_decl,
    RawTwRule,
};
pub use selector_eval::*;
pub use selectors::*;
pub use spec::{
    DirMask, IntraTier, MediaFlags, OwnedStyleSpec, Predicate, PredicateFlags, Rule, SelectorAtom,
    SelectorMarkers, StaticStyleSpec, StyleSpec, StyleSpecData, TokenRule, TwStyle,
};
pub use spec_api::{
    evaluate, evaluate_pseudo, evaluate_ref, forward_nested_inherited, predicate_from_variant_key,
    variant_key_to_node_states, BasePropRef, EvalCtx, IssStyle, ResolvedStyle, StyleRef,
};
pub use types::*;
pub use crate::css::escape_css_class_ident;
pub use crate::theme::{IntoThemeEase, IssTheme, ThemeValue};

// Compile-time memory-budget invariants (RFC-00 / RFC-01).
const _: () = assert!(core::mem::size_of::<TwStyle>() == core::mem::size_of::<usize>());
const _: () = assert!(!core::mem::needs_drop::<TwStyle>());
const _: () = assert!(!core::mem::needs_drop::<StaticStyleSpec>());
const _: () = assert!(core::mem::size_of::<StyleSpec>() <= 2 * core::mem::size_of::<usize>());
const _: () = assert!(core::mem::size_of::<OptF32>() == 4);
const _: () = assert!(core::mem::size_of::<FeatureFlags>() == 4);
const _: () = assert!(core::mem::size_of::<IssLength>() == 8);
const _: () = assert!(core::mem::size_of::<Option<IssLength>>() == 8);
const _: () = assert!(core::mem::size_of::<AuthoredCorners>() == 16);
const _: () = assert!(core::mem::size_of::<ResolvedCorners>() == 16);
