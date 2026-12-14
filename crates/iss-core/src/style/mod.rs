//! Compact single-schema style IR for ISS:
//! - 4-byte NaN-sentinel [`OptF32`]
//! - 12-byte bitpacked [`StyleFlags`] + 4-byte [`FeatureFlags`]
//! - Stylo-style [`HotStyle`] (`<= 128 B`) / out-of-line cold slab split
//! - Single-schema [`StyleOp`] (`<= 16 B`) + sparse [`VariantEntry`] storage
//! - 8-byte `Copy` [`TwStyle`] handle backed by `.rodata` [`CompiledStyle`] and zero-copy [`StyleRef`]

pub mod compute;
pub mod computed;
pub mod monoid;
pub mod spec;
pub(crate) mod spec_bridge;

mod accessors;
mod apply;
mod apply_cold;
mod breakpoints;
mod cold_effects;
mod cold_filters;
mod cold_interactivity;
mod cold_layout;
mod cold_motion;
mod cold_storage;
mod cold_text;
mod cold_transforms;
mod cold_visual;
mod combinators;
mod corners;
mod hot;
mod logical;
mod mix;
mod ops;
mod resolve;
mod selector_eval;
mod selectors;
mod theme_resolve;
mod theme_vars;
mod types;

pub use compute::compute_data;
pub use computed::{
    ComputedAnimation, ComputedEffects, ComputedInteraction, ComputedLayout, ComputedStyle,
    ComputedSurface, ComputedText, ComputedTextReset, EvalEnv, InheritedEnv, InheritedInteraction,
    ResolvedLineHeight, TextEnv,
};
pub use monoid::{
    canonicalize_intra_tw, canonicalize_rules, compose_bg_image_decl, compose_box_shadow_decl,
    compose_filter_decl, compose_mask_image_decl, compose_prop_values, compose_transform_decl,
    RawTwRule,
};
pub use spec::{
    DirMask, IntraTier, MediaFlags, OwnedStyleSpec, Predicate, PredicateFlags, Rule,
    SelectorAtom as SpecSelectorAtom, SelectorMarkers as SpecSelectorMarkers, StaticStyleSpec,
    StyleSpec, StyleSpecData, TokenRule, TwStyle,
};
pub use breakpoints::*;
pub use cold_effects::*;
pub use cold_filters::*;
pub use cold_interactivity::*;
pub use cold_layout::*;
pub use cold_motion::*;
pub use cold_storage::*;
pub use cold_text::*;
pub use cold_transforms::*;
pub use cold_visual::*;
pub use combinators::*;
pub use corners::*;
pub use hot::*;
pub use logical::*;
pub use ops::*;
pub use resolve::{
    evaluate, evaluate_pseudo, evaluate_ref, forward_nested_inherited, CascadeKey, EvalCtx,
};
pub(crate) use resolve::evaluate_base_from_decls;
pub use selector_eval::*;
pub use selectors::*;
pub use theme_vars::*;
pub use types::*;
pub use crate::theme::{IntoThemeEase, IssTheme, ThemeValue};
pub use crate::css::{
    escape_css_class_ident, format_selector_css, format_selector_css_with_theme_mode,
};

// Ladybird-style hard compile-time memory-budget assertions.
const _: () = assert!(core::mem::size_of::<TwStyle>() == core::mem::size_of::<usize>());
const _: () = assert!(core::mem::size_of::<OptF32>() == 4);
const _: () = assert!(core::mem::size_of::<StyleFlags>() == 12);
const _: () = assert!(StyleFlags::FREE_BITS >= 20);
const _: () = assert!(core::mem::size_of::<FeatureFlags>() == 4);
const _: () = assert!(core::mem::size_of::<IssLength>() == 8);
const _: () = assert!(core::mem::size_of::<Option<IssLength>>() == 8);
const _: () = assert!(core::mem::size_of::<StyleOp>() <= 16);
const _: () = assert!(core::mem::size_of::<CascadeKey>() <= 16);
const _: () = assert!(core::mem::size_of::<Decl>() <= 48);
const _: () = assert!(core::mem::size_of::<DeclStorage>() == 2 * core::mem::size_of::<usize>());
const _: () = assert!(core::mem::size_of::<AuthoredCorners>() == 16);
const _: () = assert!(core::mem::size_of::<ResolvedCorners>() == 16);
const _: () = assert!(core::mem::size_of::<HotStyle>() <= 128);
const _: () = assert!(core::mem::size_of::<ColdStorage>() == 2 * core::mem::size_of::<usize>());
const _: () = assert!(core::mem::size_of::<ColdLayout>() <= 256);
const _: () = assert!(core::mem::size_of::<ColdGrid>() <= 208);
const _: () = assert!(core::mem::size_of::<ColdBackground>() <= 72);
const _: () = assert!(core::mem::size_of::<ColdBorderOutline>() <= 40);
const _: () = assert!(core::mem::size_of::<ColdEffects>() <= 128);
const _: () = assert!(core::mem::size_of::<ColdFilters>() <= 64);
const _: () = assert!(core::mem::size_of::<ColdTransforms>() <= 64);
const _: () = assert!(core::mem::size_of::<ColdMotionSvg>() <= 40);
const _: () = assert!(core::mem::size_of::<ColdInteractivity>() <= 40);
const _: () = assert!(core::mem::size_of::<SelectorAtom>() <= 36);
const _: () = assert!(core::mem::size_of::<SelectorChain>() <= 148);
const _: () = assert!(core::mem::size_of::<ExtendedVariantEntry>() <= 168);
const _: () = assert!(core::mem::size_of::<ThemeVarBinding>() <= 256);
const _: () = assert!(core::mem::size_of::<ColdTextStrings>() <= 160);
const _: () = assert!(core::mem::size_of::<CompiledStyle>() <= 192);
const _: () = assert!(core::mem::size_of::<IssStyle>() <= 192);
