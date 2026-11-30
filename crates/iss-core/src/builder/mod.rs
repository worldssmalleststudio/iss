//! Typed Rust builder surface directly over the single [`IssStyle`] + [`StyleOp`] IR.
//!
//! Both base styles ([`IssStyle`]) and conditional variant closures (`.sm(|s| ...)`,
//! `.md(|s| ...)`, `.dark(|s| ...)`, `.hover(|s| ...)`, etc. via [`VariantBuilder`]) share one
//! single [`StyleOp`] schema.

use crate::parser::StyleSink;
use crate::style::{
    ExtendedVariantEntry, IssStyle, SelectorAtom, SelectorChain, StyleOp, ThemeVarBinding,
    VariantEntry, VariantKey,
};

/// Tailwind spacing/sizing unit (`1 = 4px`), supporting integer and fractional literals
/// (e.g. `.p(4)` -> `16px`, `.px(2.5)` -> `10px`, `.top(-1)` -> `-4px`).
pub trait TwUnit: Copy {
    fn to_px(self) -> f32;
}

impl TwUnit for i32 {
    #[inline]
    fn to_px(self) -> f32 { (self as f32) * 4.0 }
}
impl TwUnit for u16 {
    #[inline]
    fn to_px(self) -> f32 { f32::from(self) * 4.0 }
}
impl TwUnit for u32 {
    #[inline]
    fn to_px(self) -> f32 { (self as f32) * 4.0 }
}
impl TwUnit for usize {
    #[inline]
    fn to_px(self) -> f32 { (self as f32) * 4.0 }
}
impl TwUnit for f32 {
    #[inline]
    fn to_px(self) -> f32 { self * 4.0 }
}
impl TwUnit for f64 {
    #[inline]
    fn to_px(self) -> f32 { (self as f32) * 4.0 }
}

/// Exact pixel value (e.g. `.w_px(180)` or `.border_w(1.5)`).
pub trait Px: Copy {
    fn to_px_raw(self) -> f32;
}

impl Px for i32 {
    #[inline]
    fn to_px_raw(self) -> f32 { self as f32 }
}
impl Px for u16 {
    #[inline]
    fn to_px_raw(self) -> f32 { f32::from(self) }
}
impl Px for u32 {
    #[inline]
    fn to_px_raw(self) -> f32 { self as f32 }
}
impl Px for f32 {
    #[inline]
    fn to_px_raw(self) -> f32 { self }
}
impl Px for f64 {
    #[inline]
    fn to_px_raw(self) -> f32 { self as f32 }
}

/// Sparse recorder passed to conditional variant closures (`.sm(|s| ...)`, `.md(|s| ...)`,
/// `.lg(|s| ...)`, `.xl(|s| ...)`, `.dark(|s| ...)`, `.hover(|s| ...)`, `.active(|s| ...)`,
/// `.focus(|s| ...)`, `.disabled(|s| ...)`, `.group_hover(|s| ...)`, `.first(|s| ...)`, etc.).
#[derive(Debug, Clone)]
pub struct VariantBuilder {
    key: VariantKey,
    chain: SelectorChain,
    entries: Vec<VariantEntry>,
    extended: Vec<ExtendedVariantEntry>,
    theme_bindings: Vec<ThemeVarBinding>,
}

impl VariantBuilder {
    #[inline]
    pub fn new(key: VariantKey) -> Self {
        Self {
            key,
            chain: SelectorChain::EMPTY,
            entries: Vec::new(),
            extended: Vec::new(),
            theme_bindings: Vec::new(),
        }
    }

    #[inline]
    pub fn with_chain(key: VariantKey, chain: SelectorChain) -> Self {
        Self {
            key,
            chain,
            entries: Vec::new(),
            extended: Vec::new(),
            theme_bindings: Vec::new(),
        }
    }

    #[inline]
    pub(crate) fn into_parts(
        self,
    ) -> (Vec<VariantEntry>, Vec<ExtendedVariantEntry>, Vec<ThemeVarBinding>) {
        (self.entries, self.extended, self.theme_bindings)
    }
}

impl StyleSink for VariantBuilder {
    #[inline]
    fn push_op(&mut self, op: StyleOp) {
        if self.chain.is_empty() {
            self.entries.push(VariantEntry { key: self.key, op });
        } else {
            self.extended.push(ExtendedVariantEntry {
                key: self.key,
                chain: self.chain,
                op,
            });
        }
    }

    #[inline]
    fn push_variant_op(&mut self, sub_key: VariantKey, op: StyleOp) {
        let key = self.key.union(sub_key);
        if self.chain.is_empty() {
            self.entries.push(VariantEntry { key, op });
        } else {
            self.extended.push(ExtendedVariantEntry {
                key,
                chain: self.chain,
                op,
            });
        }
    }

    #[inline]
    fn push_theme_binding(&mut self, binding: ThemeVarBinding) {
        self.theme_bindings
            .push(binding.with_variant(self.key, self.chain));
    }
}

macro_rules! op_fns {
    ($( $name:ident => $op:expr ; )*) => {
        $(
            #[inline]
            pub fn $name(mut self) -> Self {
                self.push_op($op);
                self
            }
        )*
    };
}

macro_rules! op2_fns {
    ($( $name:ident => $op1:expr , $op2:expr ; )*) => {
        $(
            #[inline]
            pub fn $name(mut self) -> Self {
                self.push_op($op1);
                self.push_op($op2);
                self
            }
        )*
    };
}

macro_rules! impl_corner_radius_group {
    (
        $prefix:ident,
        $none:ident, $xs:ident, $sm:ident, $md:ident, $lg:ident,
        $xl:ident, $r2xl:ident, $r3xl:ident, $r4xl:ident, $full:ident, $px:ident,
        $mask:expr
    ) => {
        op_fns! {
            $prefix => StyleOp::BorderRadius { mask: $mask, px: 6.0 };
            $none   => StyleOp::BorderRadius { mask: $mask, px: 0.0 };
            $xs     => StyleOp::BorderRadius { mask: $mask, px: 2.0 };
            $sm     => StyleOp::BorderRadius { mask: $mask, px: 4.0 };
            $md     => StyleOp::BorderRadius { mask: $mask, px: 6.0 };
            $lg     => StyleOp::BorderRadius { mask: $mask, px: 8.0 };
            $xl     => StyleOp::BorderRadius { mask: $mask, px: 12.0 };
            $r2xl   => StyleOp::BorderRadius { mask: $mask, px: 16.0 };
            $r3xl   => StyleOp::BorderRadius { mask: $mask, px: 24.0 };
            $r4xl   => StyleOp::BorderRadius { mask: $mask, px: 32.0 };
            $full   => StyleOp::BorderRadius { mask: $mask, px: 9999.0 };
        }
        #[inline]
        pub fn $px(mut self, px: impl Px) -> Self {
            self.push_op(StyleOp::BorderRadius { mask: $mask, px: px.to_px_raw() });
            self
        }
    };
}

macro_rules! impl_border_side_group {
    ($base:ident, $b0:ident, $b2:ident, $b4:ident, $b8:ident, $bw:ident, $mask:expr) => {
        op_fns! {
            $base => StyleOp::BorderWidth { mask: $mask, px: 1.0 };
            $b0   => StyleOp::BorderWidth { mask: $mask, px: 0.0 };
            $b2   => StyleOp::BorderWidth { mask: $mask, px: 2.0 };
            $b4   => StyleOp::BorderWidth { mask: $mask, px: 4.0 };
            $b8   => StyleOp::BorderWidth { mask: $mask, px: 8.0 };
        }
        #[inline]
        pub fn $bw(mut self, px: impl Px) -> Self {
            self.push_op(StyleOp::BorderWidth { mask: $mask, px: px.to_px_raw() });
            self
        }
    };
}

macro_rules! impl_corner_radius_logical_group {
    (
        $prefix:ident,
        $none:ident, $xs:ident, $sm:ident, $md:ident, $lg:ident,
        $xl:ident, $r2xl:ident, $r3xl:ident, $r4xl:ident, $full:ident, $px:ident,
        $mask:expr
    ) => {
        op_fns! {
            $prefix => StyleOp::BorderRadiusLogical { mask: $mask, px: 6.0 };
            $none   => StyleOp::BorderRadiusLogical { mask: $mask, px: 0.0 };
            $xs     => StyleOp::BorderRadiusLogical { mask: $mask, px: 2.0 };
            $sm     => StyleOp::BorderRadiusLogical { mask: $mask, px: 4.0 };
            $md     => StyleOp::BorderRadiusLogical { mask: $mask, px: 6.0 };
            $lg     => StyleOp::BorderRadiusLogical { mask: $mask, px: 8.0 };
            $xl     => StyleOp::BorderRadiusLogical { mask: $mask, px: 12.0 };
            $r2xl   => StyleOp::BorderRadiusLogical { mask: $mask, px: 16.0 };
            $r3xl   => StyleOp::BorderRadiusLogical { mask: $mask, px: 24.0 };
            $r4xl   => StyleOp::BorderRadiusLogical { mask: $mask, px: 32.0 };
            $full   => StyleOp::BorderRadiusLogical { mask: $mask, px: 9999.0 };
        }
        #[inline]
        pub fn $px(mut self, px: impl Px) -> Self {
            self.push_op(StyleOp::BorderRadiusLogical { mask: $mask, px: px.to_px_raw() });
            self
        }
    };
}

macro_rules! impl_border_logical_group {
    ($base:ident, $b0:ident, $b2:ident, $b4:ident, $b8:ident, $bw:ident, $mask:expr) => {
        op_fns! {
            $base => StyleOp::BorderWidthLogical { mask: $mask, px: 1.0 };
            $b0   => StyleOp::BorderWidthLogical { mask: $mask, px: 0.0 };
            $b2   => StyleOp::BorderWidthLogical { mask: $mask, px: 2.0 };
            $b4   => StyleOp::BorderWidthLogical { mask: $mask, px: 4.0 };
            $b8   => StyleOp::BorderWidthLogical { mask: $mask, px: 8.0 };
        }
        #[inline]
        pub fn $bw(mut self, px: impl Px) -> Self {
            self.push_op(StyleOp::BorderWidthLogical { mask: $mask, px: px.to_px_raw() });
            self
        }
    };
}

#[macro_use]
mod layout;
#[macro_use]
mod visual;
#[macro_use]
mod typography_motion;
mod selectors;
mod theme_vars;

impl VariantBuilder {
    /// Stacks another [`VariantKey`] layer on top of this builder (e.g. `.sm(|s| s.dark(|s| s.hover(|s| ...)))`).
    #[inline]
    pub fn variant(mut self, key: VariantKey, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        let (entries, extended, bindings) =
            f(VariantBuilder::with_chain(self.key.union(key), self.chain)).into_parts();
        self.entries.extend(entries);
        self.extended.extend(extended);
        self.theme_bindings.extend(bindings);
        self
    }

    /// Stacks an extended [`SelectorAtom`] onto this builder (e.g. `.children(|s| s.odd(|s| ...))`).
    #[inline]
    pub fn selector(
        mut self,
        atom: SelectorAtom,
        f: impl FnOnce(VariantBuilder) -> VariantBuilder,
    ) -> Self {
        let next_chain = self
            .chain
            .push(atom)
            .expect("too many stacked extended selector variants (max 4)");
        let (entries, extended, bindings) =
            f(VariantBuilder::with_chain(self.key, next_chain)).into_parts();
        self.entries.extend(entries);
        self.extended.extend(extended);
        self.theme_bindings.extend(bindings);
        self
    }

    #[inline] pub fn hover(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::HOVER, f) }
    #[inline] pub fn active(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::ACTIVE, f) }
    #[inline] pub fn focus(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::FOCUS, f) }
    #[inline] pub fn focus_visible(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::FOCUS_VISIBLE, f) }
    #[inline] pub fn disabled(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::DISABLED, f) }
    #[inline] pub fn sm(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::SM, f) }
    #[inline] pub fn md(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::MD, f) }
    #[inline] pub fn lg(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::LG, f) }
    #[inline] pub fn xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::XL, f) }
    #[inline] pub fn xxl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::XXL, f) }
    #[inline] pub fn dark(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::DARK, f) }
    #[inline] pub fn important(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::IMPORTANT, f) }
}

impl IssStyle {
    /// Creates an empty [`IssStyle`] ready for typed fluent composition.
    #[inline]
    pub const fn new() -> Self {
        Self::EMPTY
    }

    /// Applies conditional overrides for any [`VariantKey`] combination (e.g. `VariantKey::SM.union(VariantKey::DARK)`).
    #[inline]
    pub fn variant(mut self, key: VariantKey, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        let (entries, extended, bindings) = f(VariantBuilder::new(key)).into_parts();
        let has_dark = key.has_dark()
            || entries.iter().any(|e| e.key.has_dark())
            || bindings.iter().any(|b| b.key.has_dark());
        self.variants.extend_from_slice(&entries);
        self.variants.extend_extended(&extended);
        self.variants.extend_theme_bindings(&bindings);
        if !extended.is_empty() || !bindings.is_empty() || has_dark {
            self.recompute_features();
        }
        self
    }

    #[inline] pub fn hover(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::HOVER, f) }
    #[inline] pub fn active(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::ACTIVE, f) }
    #[inline] pub fn focus(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::FOCUS, f) }
    #[inline] pub fn focus_visible(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::FOCUS_VISIBLE, f) }
    #[inline] pub fn disabled(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::DISABLED, f) }

    #[inline] pub fn sm(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::SM, f) }
    #[inline] pub fn md(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::MD, f) }
    #[inline] pub fn lg(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::LG, f) }
    #[inline] pub fn xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::XL, f) }
    #[inline] pub fn xxl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::XXL, f) }

    #[inline] pub fn dark(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::DARK, f) }
    #[inline] pub fn dark_hover(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::DARK.union(VariantKey::HOVER), f) }
    #[inline] pub fn dark_active(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::DARK.union(VariantKey::ACTIVE), f) }
    #[inline] pub fn dark_focus(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::DARK.union(VariantKey::FOCUS), f) }
    #[inline] pub fn dark_focus_visible(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::DARK.union(VariantKey::FOCUS_VISIBLE), f) }
    #[inline] pub fn dark_disabled(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::DARK.union(VariantKey::DISABLED), f) }
    /// Applies unconditional Tailwind v4 `!important` utilities both to the immediate base style
    /// (matching `tw!("bg-zinc-900!")` even without calling `.resolve()`) and into `VariantKey::IMPORTANT`
    /// so important declarations still outrank subsequent non-important variant overrides on `.resolve()`.
    #[inline]
    pub fn important(mut self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        let (entries, extended, bindings) = f(VariantBuilder::new(VariantKey::IMPORTANT)).into_parts();
        for entry in &entries {
            self.apply_op_raw(entry.op);
        }
        self.variants.extend_from_slice(&entries);
        self.variants.extend_extended(&extended);
        self.variants.extend_theme_bindings(&bindings);
        self.recompute_features();
        self
    }
}
