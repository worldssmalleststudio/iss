//! Typed Rust builder surface directly over the single [`IssStyle`] + [`StyleOp`] IR.
//!
//! Both base styles ([`IssStyle`]) and conditional variant closures (`.sm(|s| ...)`,
//! `.md(|s| ...)`, `.dark(|s| ...)`, `.hover(|s| ...)`, etc. via [`VariantBuilder`]) share one
//! single [`StyleOp`] schema.

use crate::color::IssColor;
use crate::style::{
    ExtendedVariantEntry, IssStyle, PropertyOrder, SelectorAtom, SelectorChain, StyleOp,
    TextStrSlot, ThemeVarBinding, VariantEntry, VariantKey,
};

pub(super) trait BuilderStyleSink {
    fn push_op(&mut self, op: StyleOp);
    #[inline]
    fn push_op_with_order(&mut self, op: StyleOp, _prop_order: PropertyOrder) {
        self.push_op(op);
    }
    fn push_variant_op(&mut self, key: VariantKey, op: StyleOp);
    fn push_theme_binding(&mut self, binding: ThemeVarBinding);

    #[inline]
    fn set_bg_image_str(&mut self, value: &str) {
        self.push_op(StyleOp::BgImageStrReset);
        for chunk in value.as_bytes().chunks(10) {
            let mut bytes = [0u8; 10];
            bytes[..chunk.len()].copy_from_slice(chunk);
            self.push_op(StyleOp::BgImageStrChunk {
                len: chunk.len() as u8,
                bytes,
            });
        }
    }

    #[inline]
    fn set_text_str(&mut self, slot: TextStrSlot, value: &str) {
        self.push_op(StyleOp::TextStrReset(slot));
        for chunk in value.as_bytes().chunks(10) {
            let mut bytes = [0u8; 10];
            bytes[..chunk.len()].copy_from_slice(chunk);
            self.push_op(StyleOp::TextStrChunk {
                slot,
                len: chunk.len() as u8,
                bytes,
            });
        }
    }
}

impl BuilderStyleSink for IssStyle {
    #[inline]
    fn push_op(&mut self, op: StyleOp) {
        self.push_op_with_order(op, op.property_order());
    }

    #[inline]
    fn push_op_with_order(&mut self, op: StyleOp, po: PropertyOrder) {
        self.decls
            .push_op_fluent(VariantKey::BASE, SelectorChain::EMPTY, op, Some(po));
        let eff_dir = if self.decls.resolved_rtl() {
            crate::style::IssDirection::Rtl
        } else {
            crate::style::IssDirection::Ltr
        };
        if self.decls.has_base_important_decls() {
            crate::style::evaluate_base_from_decls(self, eff_dir);
            self.recompute_features();
        } else {
            self.apply_op_dir(op, eff_dir);
            self.recompute_features();
        }
    }

    #[inline]
    fn push_variant_op(&mut self, key: VariantKey, op: StyleOp) {
        self.decls.push_op_fluent(key, SelectorChain::EMPTY, op, None);
        self.recompute_features();
    }

    #[inline]
    fn push_theme_binding(&mut self, binding: ThemeVarBinding) {
        let payload = crate::style::ThemeVarPayload::from_binding(&binding);
        self.decls
            .push_theme_var_fluent(binding.key, binding.chain, payload);
        self.recompute_features();
    }
}

pub(super) fn apply_glass_preset_builder<T: BuilderStyleSink + ?Sized>(
    sink: &mut T,
    preset: &str,
) -> bool {
    match preset {
        "glass-sheet-dark" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(8, 10, 18, 143)));
            true
        }
        "glass-sheet-light" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(255, 255, 255, 6)));
            true
        }
        "glass-sidebar" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(4, 6, 14, 87)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 16.0 });
            true
        }
        "glass-pane-dark" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(220, 228, 255, 8)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 16.0 });
            true
        }
        "glass-pane-light" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(255, 255, 255, 29)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 16.0 });
            true
        }
        "glass-card-dark" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(220, 228, 255, 10)));
            sink.push_op(StyleOp::BorderWidth { mask: 0b1111, px: 1.0 });
            sink.push_op(StyleOp::BorderColor(IssColor::rgba(255, 255, 255, 26)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 12.0 });
            true
        }
        "glass-card-light" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(255, 255, 255, 36)));
            sink.push_op(StyleOp::BorderWidth { mask: 0b1111, px: 1.0 });
            sink.push_op(StyleOp::BorderColor(IssColor::rgba(20, 20, 26, 23)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 12.0 });
            true
        }
        "glass-input-dark" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(6, 8, 14, 87)));
            sink.push_op(StyleOp::BorderWidth { mask: 0b1111, px: 1.0 });
            sink.push_op(StyleOp::BorderColor(IssColor::rgba(255, 255, 255, 36)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 10.0 });
            sink.push_op(StyleOp::TextColor(IssColor::rgba(245, 245, 248, 255)));
            sink.push_variant_op(VariantKey::HOVER, StyleOp::Bg(IssColor::rgba(6, 8, 14, 107)));
            sink.push_variant_op(VariantKey::HOVER, StyleOp::BorderColor(IssColor::rgba(255, 255, 255, 56)));
            sink.push_variant_op(VariantKey::FOCUS, StyleOp::Bg(IssColor::rgba(6, 8, 14, 122)));
            sink.push_variant_op(VariantKey::FOCUS, StyleOp::BorderWidth { mask: 0b1111, px: 1.25 });
            sink.push_variant_op(VariantKey::FOCUS, StyleOp::BorderColor(IssColor::rgba(245, 224, 39, 166)));
            sink.push_variant_op(VariantKey::DISABLED, StyleOp::Bg(IssColor::rgba(6, 8, 14, 56)));
            sink.push_variant_op(VariantKey::DISABLED, StyleOp::BorderColor(IssColor::rgba(255, 255, 255, 20)));
            true
        }
        "glass-input-light" => {
            sink.push_op(StyleOp::Bg(IssColor::rgba(255, 255, 255, 46)));
            sink.push_op(StyleOp::BorderWidth { mask: 0b1111, px: 1.0 });
            sink.push_op(StyleOp::BorderColor(IssColor::rgba(20, 20, 26, 31)));
            sink.push_op(StyleOp::BorderRadius { mask: 0b1111, px: 10.0 });
            sink.push_op(StyleOp::TextColor(IssColor::rgba(20, 20, 26, 255)));
            sink.push_variant_op(VariantKey::HOVER, StyleOp::Bg(IssColor::rgba(255, 255, 255, 71)));
            sink.push_variant_op(VariantKey::HOVER, StyleOp::BorderColor(IssColor::rgba(20, 20, 26, 46)));
            sink.push_variant_op(VariantKey::FOCUS, StyleOp::Bg(IssColor::rgba(255, 255, 255, 92)));
            sink.push_variant_op(VariantKey::FOCUS, StyleOp::BorderColor(IssColor::rgba(20, 20, 26, 66)));
            sink.push_variant_op(VariantKey::DISABLED, StyleOp::Bg(IssColor::rgba(255, 255, 255, 31)));
            sink.push_variant_op(VariantKey::DISABLED, StyleOp::BorderColor(IssColor::rgba(20, 20, 26, 20)));
            true
        }
        _ => false,
    }
}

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
    entries: Vec<(VariantEntry, Option<PropertyOrder>)>,
    extended: Vec<(ExtendedVariantEntry, Option<PropertyOrder>)>,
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
    #[allow(clippy::type_complexity)]
    pub(crate) fn into_parts(
        self,
    ) -> (
        Vec<(VariantEntry, Option<PropertyOrder>)>,
        Vec<(ExtendedVariantEntry, Option<PropertyOrder>)>,
        Vec<ThemeVarBinding>,
    ) {
        (self.entries, self.extended, self.theme_bindings)
    }
}

impl BuilderStyleSink for VariantBuilder {
    #[inline]
    fn push_op(&mut self, op: StyleOp) {
        if self.chain.is_empty() {
            self.entries.push((VariantEntry { key: self.key, op }, None));
        } else {
            self.extended.push((
                ExtendedVariantEntry {
                    key: self.key,
                    chain: self.chain,
                    op,
                },
                None,
            ));
        }
    }

    #[inline]
    fn push_op_with_order(&mut self, op: StyleOp, prop_order: PropertyOrder) {
        if self.chain.is_empty() {
            self.entries
                .push((VariantEntry { key: self.key, op }, Some(prop_order)));
        } else {
            self.extended.push((
                ExtendedVariantEntry {
                    key: self.key,
                    chain: self.chain,
                    op,
                },
                Some(prop_order),
            ));
        }
    }

    #[inline]
    fn push_variant_op(&mut self, sub_key: VariantKey, op: StyleOp) {
        let key = self.key.union(sub_key);
        if self.chain.is_empty() {
            self.entries.push((VariantEntry { key, op }, None));
        } else {
            self.extended.push((
                ExtendedVariantEntry {
                    key,
                    chain: self.chain,
                    op,
                },
                None,
            ));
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
                let ops = [$op1, $op2];
                if let Some(po) = crate::style::PropertyOrder::shorthand_override_for_token_ops(&ops) {
                    self.push_op_with_order(ops[0], po);
                    self.push_op_with_order(ops[1], po);
                } else {
                    self.push_op(ops[0]);
                    self.push_op(ops[1]);
                }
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
            $prefix => StyleOp::BorderRadius { mask: $mask, px: 4.0 };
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
            $prefix => StyleOp::BorderRadiusLogical { mask: $mask, px: 4.0 };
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

    #[inline]
    fn has_child_combinator(&self) -> bool {
        self.chain.contains_direct_child() || self.chain.contains_all_descendants()
    }

    #[inline]
    pub fn hover(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        if self.has_child_combinator() {
            self.selector(SelectorAtom::SelfState(crate::style::SimpleState::Hover), f)
        } else {
            self.variant(VariantKey::HOVER, f)
        }
    }
    #[inline]
    pub fn active(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        if self.has_child_combinator() {
            self.selector(SelectorAtom::SelfState(crate::style::SimpleState::Active), f)
        } else {
            self.variant(VariantKey::ACTIVE, f)
        }
    }
    #[inline]
    pub fn focus(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        if self.has_child_combinator() {
            self.selector(SelectorAtom::SelfState(crate::style::SimpleState::Focus), f)
        } else {
            self.variant(VariantKey::FOCUS, f)
        }
    }
    #[inline]
    pub fn focus_visible(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        if self.has_child_combinator() {
            self.selector(
                SelectorAtom::SelfState(crate::style::SimpleState::FocusVisible),
                f,
            )
        } else {
            self.variant(VariantKey::FOCUS_VISIBLE, f)
        }
    }
    #[inline]
    pub fn disabled(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        if self.has_child_combinator() {
            self.selector(
                SelectorAtom::SelfState(crate::style::SimpleState::Disabled),
                f,
            )
        } else {
            self.variant(VariantKey::DISABLED, f)
        }
    }
    #[inline] pub fn sm(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::SM, f) }
    #[inline] pub fn md(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::MD, f) }
    #[inline] pub fn lg(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::LG, f) }
    #[inline] pub fn xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::XL, f) }
    #[inline] pub fn xxl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::XXL, f) }
    #[inline]
    pub fn dark(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        if self.has_child_combinator() {
            self.selector(SelectorAtom::SelfState(crate::style::SimpleState::Dark), f)
        } else {
            self.variant(VariantKey::DARK, f)
        }
    }
    #[inline] pub fn important(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::IMPORTANT, f) }
}

impl IssStyle {
    /// Creates an empty [`IssStyle`] ready for typed fluent composition.
    #[inline]
    pub const fn new() -> Self {
        Self::EMPTY
    }

    pub(crate) fn push_variant_parts(
        &mut self,
        entries: &[(VariantEntry, Option<PropertyOrder>)],
        extended: &[(ExtendedVariantEntry, Option<PropertyOrder>)],
        bindings: &[ThemeVarBinding],
    ) {
        for (e, po) in entries {
            self.decls
                .push_op_fluent(e.key, SelectorChain::EMPTY, e.op, *po);
        }
        for (e, po) in extended {
            self.decls.push_op_fluent(e.key, e.chain, e.op, *po);
        }
        for b in bindings {
            self.decls.push_theme_var_fluent(
                b.key,
                b.chain,
                crate::style::ThemeVarPayload::from_binding(b),
            );
        }
    }

    /// Applies conditional overrides for any [`VariantKey`] combination (e.g. `VariantKey::SM.union(VariantKey::DARK)`).
    #[inline]
    pub fn variant(mut self, key: VariantKey, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        let (entries, extended, bindings) = f(VariantBuilder::new(key)).into_parts();
        self.push_variant_parts(&entries, &extended, &bindings);
        self.recompute_features();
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
    /// Applies unconditional Tailwind v4 `!important` utilities into `VariantKey::IMPORTANT`
    /// and materializes the base snapshot through [`evaluate_base_from_decls`] so immediate
    /// snapshot fields and `.resolve()` always follow identical canonical [`CascadeKey`] order.
    #[inline]
    pub fn important(mut self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        let (entries, extended, bindings) = f(VariantBuilder::new(VariantKey::IMPORTANT)).into_parts();
        self.push_variant_parts(&entries, &extended, &bindings);
        let dir = if self.decls.resolved_rtl() {
            crate::style::IssDirection::Rtl
        } else {
            crate::style::IssDirection::Ltr
        };
        if self.decls.has_unbacked_snapshot() {
            for (entry, _) in &entries {
                if entry.key == VariantKey::IMPORTANT {
                    self.apply_op_dir(entry.op, dir);
                }
            }
        } else {
            crate::style::evaluate_base_from_decls(&mut self, dir);
        }
        self.recompute_features();
        self
    }
}
