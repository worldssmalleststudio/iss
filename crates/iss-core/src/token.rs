//! Typed design tokens, 64-bit [`TokenId`], lossless [`TokenRef`], and structurally shared
//! [`TokenTable`] (eliminating stringly-typed `var(--...)` / `calc(...)` escape hatches).
//!
//! 64-bit FNV-1a hashing provides deterministic `const` O(log n) lookup while `TokenRef<S>`
//! retains the exact CSS custom property name (`"--brand"`, `"--side-w"`) in `.rodata`
//! (`StaticStorage`) or `Arc<str>` (`OwnedStorage`) without length truncation.

use core::cmp::Ordering;
use core::marker::PhantomData;
use std::sync::Arc;

use crate::color::IssColor;
use crate::storage::{OwnedStorage, SmallCow, StaticStorage, Storage};
use crate::values::{
    BoxShadowDecl, BoxShadowList, ColorExpr, EasingSpec, FilterChain, FilterDecl,
    FontFamilyEntry, FontFamilyEntrySpec, LengthExpr, PaintImage, PaintImageSpec, ResolvedLength,
};

/// Deterministic 64-bit FNV-1a hash usable in `const` contexts.
#[inline]
pub const fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        i += 1;
    }
    hash
}

/// 64-bit token identity for O(log n) binary-searched token table lookups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct TokenId(pub u64);

impl TokenId {
    #[inline]
    pub const fn from_name(name: &str) -> Self {
        Self(fnv1a_64(name.as_bytes()))
    }
}

/// Compile-time duplicate check for `define_tokens!` (O(n^2) const loop over token declarations).
pub const fn assert_unique_token_ids(ids: &[TokenId]) {
    let mut i = 0;
    while i < ids.len() {
        let mut j = i + 1;
        while j < ids.len() {
            if ids[i].0 == ids[j].0 {
                panic!("duplicate TokenId detected in define_tokens!");
            }
            j += 1;
        }
        i += 1;
    }
}

/// Authored token reference carrying both compile-time [`TokenId`] and exact CSS name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TokenRef<S: Storage> {
    pub id: TokenId,
    pub name: S::Str,
}

impl Copy for TokenRef<StaticStorage> {}

impl<S: Storage> PartialOrd for TokenRef<S> {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<S: Storage> Ord for TokenRef<S> {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        self.id
            .cmp(&other.id)
            .then_with(|| self.name.as_ref().cmp(other.name.as_ref()))
    }
}

impl TokenRef<StaticStorage> {
    #[inline]
    pub const fn new(name: &'static str) -> Self {
        Self {
            id: TokenId::from_name(name),
            name,
        }
    }
}

impl TokenRef<OwnedStorage> {
    #[inline]
    pub fn from_owned_name(name: &str) -> Self {
        Self {
            id: TokenId::from_name(name),
            name: Arc::from(name),
        }
    }
}

impl<S: Storage> TokenRef<S> {
    #[inline]
    pub fn to_owned_ref(&self) -> TokenRef<OwnedStorage> {
        TokenRef {
            id: self.id,
            name: Arc::from(self.name.as_ref()),
        }
    }
}

/// Compile-time typed design token handle (`Copy`).
///
/// Misspelling a token or passing `Token<ResolvedLength>` where `Token<IssColor>` is expected
/// fails at compile time.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Token<T: TokenTyped> {
    pub id: TokenId,
    pub name: &'static str,
    _ty: PhantomData<fn() -> T>,
}

impl<T: TokenTyped> Clone for Token<T> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: TokenTyped> Copy for Token<T> {}

impl<T: TokenTyped> Token<T> {
    #[inline]
    pub const fn new(name: &'static str) -> Self {
        Self {
            id: TokenId::from_name(name),
            name,
            _ty: PhantomData,
        }
    }

    #[inline]
    pub const fn as_static_ref(self) -> TokenRef<StaticStorage> {
        TokenRef {
            id: self.id,
            name: self.name,
        }
    }

    #[inline]
    pub fn as_owned_ref(self) -> TokenRef<OwnedStorage> {
        TokenRef {
            id: self.id,
            name: Arc::from(self.name),
        }
    }
}

impl Token<IssColor> {
    /// Converts this typed color token into a [`ColorExpr<OwnedStorage>`] with no alpha modifier.
    #[inline]
    pub fn as_color_expr(self) -> ColorExpr<OwnedStorage> {
        ColorExpr::Token {
            token: self.as_owned_ref(),
            alpha: None,
            fallback: None,
        }
    }

    /// Converts this typed color token into a [`ColorExpr<OwnedStorage>`] with a fixed alpha in `0.0..=1.0`.
    #[inline]
    pub fn with_alpha(self, alpha: f32) -> ColorExpr<OwnedStorage> {
        ColorExpr::Token {
            token: self.as_owned_ref(),
            alpha: Some(crate::values::AlphaMod::Fixed(alpha.clamp(0.0, 1.0))),
            fallback: None,
        }
    }

    /// Converts this typed color token into a [`ColorExpr<OwnedStorage>`] with a fallback color.
    #[inline]
    pub fn with_fallback(self, fallback: IssColor) -> ColorExpr<OwnedStorage> {
        ColorExpr::Token {
            token: self.as_owned_ref(),
            alpha: None,
            fallback: Some(fallback),
        }
    }
}

impl Token<ResolvedLength> {
    /// Converts this typed length token into a [`LengthExpr<OwnedStorage>`].
    #[inline]
    pub fn as_length_expr(self) -> LengthExpr<OwnedStorage> {
        LengthExpr::Token {
            token: self.as_owned_ref(),
            fallback_px: None,
        }
    }

    /// Converts this typed length token into a [`LengthExpr<OwnedStorage>`] with a pixel fallback.
    #[inline]
    pub fn with_fallback_px(self, fallback_px: f32) -> LengthExpr<OwnedStorage> {
        LengthExpr::Token {
            token: self.as_owned_ref(),
            fallback_px: Some(fallback_px),
        }
    }
}

/// Trait mapping typed Rust values into authored [`TokenExpr<OwnedStorage>`] for a given [`Token<T>`].
///
/// Enforces compile-time type safety on [`crate::StyleSpec::set_token`]: assigning a
/// [`ResolvedLength`] to a `Token<IssColor>` (or vice versa) fails to compile.
pub trait TokenSettable<T: TokenTyped> {
    fn into_token_expr(self) -> TokenExpr<OwnedStorage>;
}

impl TokenSettable<IssColor> for IssColor {
    #[inline]
    fn into_token_expr(self) -> TokenExpr<OwnedStorage> {
        TokenExpr::Color(ColorExpr::Solid(self))
    }
}

impl TokenSettable<IssColor> for ColorExpr<OwnedStorage> {
    #[inline]
    fn into_token_expr(self) -> TokenExpr<OwnedStorage> {
        TokenExpr::Color(self)
    }
}

impl TokenSettable<ResolvedLength> for ResolvedLength {
    #[inline]
    fn into_token_expr(self) -> TokenExpr<OwnedStorage> {
        let expr = match self {
            ResolvedLength::Px(px) => LengthExpr::Px(px),
            ResolvedLength::Percent(p) => LengthExpr::Percent(p),
            ResolvedLength::Linear { pct, px } => LengthExpr::Linear { pct, px },
            ResolvedLength::Calc(ops) => {
                use crate::values::{CalcOp, ResolvedCalcOp};
                let converted: Vec<CalcOp<OwnedStorage>> = ops
                    .as_slice()
                    .iter()
                    .map(|op| match *op {
                        ResolvedCalcOp::Px(v) => CalcOp::Px(v),
                        ResolvedCalcOp::Percent(p) => CalcOp::Percent(p),
                        ResolvedCalcOp::Add => CalcOp::Add,
                        ResolvedCalcOp::Sub => CalcOp::Sub,
                        ResolvedCalcOp::Mul(k) => CalcOp::Mul(k),
                        ResolvedCalcOp::Div(k) => CalcOp::Div(k),
                        ResolvedCalcOp::MulBinary => CalcOp::MulBinary,
                        ResolvedCalcOp::DivBinary => CalcOp::DivBinary,
                        ResolvedCalcOp::Min => CalcOp::Min,
                        ResolvedCalcOp::Max => CalcOp::Max,
                        ResolvedCalcOp::Clamp => CalcOp::Clamp,
                        ResolvedCalcOp::Round(s) => CalcOp::Round(s),
                        ResolvedCalcOp::Abs => CalcOp::Abs,
                        ResolvedCalcOp::Sign => CalcOp::Sign,
                        ResolvedCalcOp::Mod => CalcOp::Mod,
                        ResolvedCalcOp::RemOp => CalcOp::RemOp,
                    })
                    .collect();
                LengthExpr::Calc(Arc::from(converted))
            }
        };
        TokenExpr::Length(expr)
    }
}

impl TokenSettable<ResolvedLength> for LengthExpr<OwnedStorage> {
    #[inline]
    fn into_token_expr(self) -> TokenExpr<OwnedStorage> {
        TokenExpr::Length(self)
    }
}

impl TokenSettable<f32> for f32 {
    #[inline]
    fn into_token_expr(self) -> TokenExpr<OwnedStorage> {
        TokenExpr::Number(self)
    }
}

impl TokenSettable<EasingSpec> for EasingSpec {
    #[inline]
    fn into_token_expr(self) -> TokenExpr<OwnedStorage> {
        TokenExpr::Easing(self)
    }
}

/// Trait binding concrete Rust value types to [`TokenValue`] variants.
pub trait TokenTyped: Sized + 'static {
    fn into_token_value(self) -> TokenValue;
    fn from_token_value(v: &TokenValue) -> Option<Self>;
}

/// Typed runtime token payload (replaces stringly-typed `ThemeValue::Raw` round-trips).
#[derive(Debug, Clone, PartialEq)]
pub enum TokenValue {
    Color(IssColor),
    Length(ResolvedLength),
    Number(f32),
    FontStack(SmallCow<FontFamilyEntry, 2>),
    Shadow(BoxShadowList),
    Easing(EasingSpec),
    Image(PaintImage),
    Filter(FilterChain),
}

impl TokenTyped for IssColor {
    #[inline]
    fn into_token_value(self) -> TokenValue {
        TokenValue::Color(self)
    }

    #[inline]
    fn from_token_value(v: &TokenValue) -> Option<Self> {
        match v {
            TokenValue::Color(c) => Some(*c),
            TokenValue::Length(_)
            | TokenValue::Number(_)
            | TokenValue::FontStack(_)
            | TokenValue::Shadow(_)
            | TokenValue::Easing(_)
            | TokenValue::Image(_)
            | TokenValue::Filter(_) => None,
        }
    }
}

impl TokenTyped for ResolvedLength {
    #[inline]
    fn into_token_value(self) -> TokenValue {
        TokenValue::Length(self)
    }

    #[inline]
    fn from_token_value(v: &TokenValue) -> Option<Self> {
        match v {
            TokenValue::Length(l) => Some(l.clone()),
            TokenValue::Color(_)
            | TokenValue::Number(_)
            | TokenValue::FontStack(_)
            | TokenValue::Shadow(_)
            | TokenValue::Easing(_)
            | TokenValue::Image(_)
            | TokenValue::Filter(_) => None,
        }
    }
}

impl TokenTyped for f32 {
    #[inline]
    fn into_token_value(self) -> TokenValue {
        TokenValue::Number(self)
    }

    #[inline]
    fn from_token_value(v: &TokenValue) -> Option<Self> {
        match v {
            TokenValue::Number(n) => Some(*n),
            TokenValue::Color(_)
            | TokenValue::Length(_)
            | TokenValue::FontStack(_)
            | TokenValue::Shadow(_)
            | TokenValue::Easing(_)
            | TokenValue::Image(_)
            | TokenValue::Filter(_) => None,
        }
    }
}

impl TokenTyped for SmallCow<FontFamilyEntry, 2> {
    #[inline]
    fn into_token_value(self) -> TokenValue {
        TokenValue::FontStack(self)
    }

    #[inline]
    fn from_token_value(v: &TokenValue) -> Option<Self> {
        match v {
            TokenValue::FontStack(f) => Some(f.clone()),
            TokenValue::Color(_)
            | TokenValue::Length(_)
            | TokenValue::Number(_)
            | TokenValue::Shadow(_)
            | TokenValue::Easing(_)
            | TokenValue::Image(_)
            | TokenValue::Filter(_) => None,
        }
    }
}

impl TokenTyped for BoxShadowList {
    #[inline]
    fn into_token_value(self) -> TokenValue {
        TokenValue::Shadow(self)
    }

    #[inline]
    fn from_token_value(v: &TokenValue) -> Option<Self> {
        match v {
            TokenValue::Shadow(s) => Some(s.clone()),
            TokenValue::Color(_)
            | TokenValue::Length(_)
            | TokenValue::Number(_)
            | TokenValue::FontStack(_)
            | TokenValue::Easing(_)
            | TokenValue::Image(_)
            | TokenValue::Filter(_) => None,
        }
    }
}

impl TokenTyped for EasingSpec {
    #[inline]
    fn into_token_value(self) -> TokenValue {
        TokenValue::Easing(self)
    }

    #[inline]
    fn from_token_value(v: &TokenValue) -> Option<Self> {
        match v {
            TokenValue::Easing(e) => Some(*e),
            TokenValue::Color(_)
            | TokenValue::Length(_)
            | TokenValue::Number(_)
            | TokenValue::FontStack(_)
            | TokenValue::Shadow(_)
            | TokenValue::Image(_)
            | TokenValue::Filter(_) => None,
        }
    }
}

impl TokenTyped for PaintImage {
    #[inline]
    fn into_token_value(self) -> TokenValue {
        TokenValue::Image(self)
    }

    #[inline]
    fn from_token_value(v: &TokenValue) -> Option<Self> {
        match v {
            TokenValue::Image(i) => Some(i.clone()),
            TokenValue::Color(_)
            | TokenValue::Length(_)
            | TokenValue::Number(_)
            | TokenValue::FontStack(_)
            | TokenValue::Shadow(_)
            | TokenValue::Easing(_)
            | TokenValue::Filter(_) => None,
        }
    }
}

impl TokenTyped for FilterChain {
    #[inline]
    fn into_token_value(self) -> TokenValue {
        TokenValue::Filter(self)
    }

    #[inline]
    fn from_token_value(v: &TokenValue) -> Option<Self> {
        match v {
            TokenValue::Filter(f) => Some(f.clone()),
            TokenValue::Color(_)
            | TokenValue::Length(_)
            | TokenValue::Number(_)
            | TokenValue::FontStack(_)
            | TokenValue::Shadow(_)
            | TokenValue::Easing(_)
            | TokenValue::Image(_) => None,
        }
    }
}

/// Authored token expression stored inside `TokenRule<S>` (`[--side-w:216px]`, `[--bg:var(--surface)]`).
#[derive(Debug, Clone, PartialEq)]
pub enum TokenExpr<S: Storage> {
    Color(ColorExpr<S>),
    Length(LengthExpr<S>),
    Number(f32),
    FontStack(S::Slice<FontFamilyEntrySpec<S>>),
    Shadow(BoxShadowDecl<S>),
    Easing(EasingSpec),
    Image(PaintImageSpec<S>),
    Filter(FilterDecl<S>),
    /// Dynamic reference chain to other tokens (`[--accent:var(--brand, var(--fallback))]`),
    /// resolved in Phase 0 with cycle detection.
    Alias {
        chain: S::Slice<TokenRef<S>>,
    },
}

impl Copy for TokenExpr<StaticStorage> {}

impl<S: Storage> TokenExpr<S> {
    pub fn to_owned_expr(&self) -> TokenExpr<OwnedStorage> {
        match self {
            Self::Color(c) => TokenExpr::Color(c.to_owned_expr()),
            Self::Length(l) => TokenExpr::Length(l.to_owned_expr()),
            Self::Number(n) => TokenExpr::Number(*n),
            Self::FontStack(fs) => {
                let owned: Vec<FontFamilyEntrySpec<OwnedStorage>> = fs
                    .as_ref()
                    .iter()
                    .map(FontFamilyEntrySpec::to_owned_spec)
                    .collect();
                TokenExpr::FontStack(Arc::from(owned))
            }
            Self::Shadow(s) => TokenExpr::Shadow(s.to_owned_decl()),
            Self::Easing(e) => TokenExpr::Easing(*e),
            Self::Image(i) => TokenExpr::Image(i.to_owned_spec()),
            Self::Filter(f) => TokenExpr::Filter(f.to_owned_decl()),
            Self::Alias { chain } => {
                let owned: Vec<TokenRef<OwnedStorage>> =
                    chain.as_ref().iter().map(TokenRef::to_owned_ref).collect();
                TokenExpr::Alias {
                    chain: Arc::from(owned),
                }
            }
        }
    }
}

/// Structurally shared, inherited token table modeled on Ladybird's `CustomPropertyStore`.
///
/// - Flat sorted `Arc<[(TokenId, TokenValue)]>` binary-searched by `TokenId(u64)`.
/// - Optional parent chain capped at `MAX_CHAIN_DEPTH = 8`; when depth exceeds 8 or parent has
///   `<= ABSORB_THRESHOLD = 16` entries, entries absorb into a flat sorted slice.
/// - Passed down `FrameContext` via `Arc::clone` (O(1), zero string serialization).
#[derive(Debug, Clone, PartialEq)]
pub struct TokenTable {
    own: Arc<[(TokenId, TokenValue)]>,
    parent: Option<Arc<TokenTable>>,
    depth: u8,
}

impl Default for TokenTable {
    #[inline]
    fn default() -> Self {
        Self {
            own: Arc::from([]),
            parent: None,
            depth: 0,
        }
    }
}

impl TokenTable {
    pub const MAX_CHAIN_DEPTH: u8 = 8;
    pub const ABSORB_THRESHOLD: usize = 16;

    /// Creates an empty root [`TokenTable`].
    pub fn empty() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Creates a flat root [`TokenTable`] from `(TokenId, TokenValue)` entries.
    /// Later entries win on duplicate `TokenId`s.
    pub fn from_entries(entries: impl IntoIterator<Item = (TokenId, TokenValue)>) -> Arc<Self> {
        let mut vec: Vec<(TokenId, TokenValue)> = Vec::new();
        for (id, val) in entries {
            match vec.binary_search_by_key(&id, |(k, _)| *k) {
                Ok(idx) => vec[idx].1 = val,
                Err(idx) => vec.insert(idx, (id, val)),
            }
        }
        vec.shrink_to_fit();
        Arc::new(Self {
            own: Arc::from(vec),
            parent: None,
            depth: 0,
        })
    }

    /// Creates a flat root [`TokenTable`] from `(&str, TokenValue)` pairs.
    pub fn from_named_entries<'a>(
        entries: impl IntoIterator<Item = (&'a str, TokenValue)>,
    ) -> Arc<Self> {
        Self::from_entries(entries.into_iter().map(|(n, v)| (TokenId::from_name(n), v)))
    }

    /// Looks up a token value by [`TokenId`] in O(depth * log n).
    #[inline]
    pub fn get(&self, id: TokenId) -> Option<&TokenValue> {
        let mut cur = Some(self);
        while let Some(table) = cur {
            if let Ok(idx) = table.own.binary_search_by_key(&id, |(k, _)| *k) {
                return Some(&table.own[idx].1);
            }
            cur = table.parent.as_deref();
        }
        None
    }

    /// Looks up a token by exact name (hashes name once with FNV-1a).
    #[inline]
    pub fn get_by_name(&self, name: &str) -> Option<&TokenValue> {
        self.get(TokenId::from_name(name))
    }

    /// Looks up a compile-time typed [`Token<T>`].
    #[inline]
    pub fn get_typed<T: TokenTyped>(&self, token: Token<T>) -> Option<T> {
        self.get(token.id).and_then(T::from_token_value)
    }

    /// Convenience typed lookup for `IssColor` tokens.
    #[inline]
    pub fn get_color(&self, id: TokenId) -> Option<IssColor> {
        self.get(id).and_then(IssColor::from_token_value)
    }

    /// Convenience typed lookup for `ResolvedLength` tokens.
    #[inline]
    pub fn get_length(&self, id: TokenId) -> Option<ResolvedLength> {
        self.get(id).and_then(ResolvedLength::from_token_value)
    }

    /// Convenience typed lookup for scalar `f32` tokens.
    #[inline]
    pub fn get_number(&self, id: TokenId) -> Option<f32> {
        self.get(id).and_then(f32::from_token_value)
    }

    /// Convenience typed lookup for `EasingSpec` tokens.
    #[inline]
    pub fn get_easing(&self, id: TokenId) -> Option<EasingSpec> {
        self.get(id).and_then(EasingSpec::from_token_value)
    }

    /// Returns the number of entries stored directly on this table node (excluding ancestors).
    #[inline]
    pub fn own_len(&self) -> usize {
        self.own.len()
    }

    /// Returns the parent-chain depth of this table (`0` for a flat root/absorbed table).
    #[inline]
    pub const fn depth(&self) -> u8 {
        self.depth
    }

    /// Merges `child` on top of `parent` with O(1) `Arc::clone` fast-paths when either side is empty.
    pub fn merge_over(parent: &Arc<Self>, child: &Arc<Self>) -> Arc<Self> {
        if child.is_empty() {
            return Arc::clone(parent);
        }
        if parent.is_empty() {
            return Arc::clone(child);
        }
        let entries = child.flatten_to_vec();
        Self::extend(parent, &entries)
    }

    /// Returns `true` when neither this table nor any ancestor holds any token binding.
    #[inline]
    pub fn is_empty(&self) -> bool {
        let mut cur = Some(self);
        while let Some(table) = cur {
            if !table.own.is_empty() {
                return false;
            }
            cur = table.parent.as_deref();
        }
        true
    }

    /// Flattens the entire ancestor chain into a canonical sorted `Vec<(TokenId, TokenValue)>`
    /// where child entries override parent entries.
    pub fn flatten_to_vec(&self) -> Vec<(TokenId, TokenValue)> {
        let mut chain: Vec<&Self> = Vec::with_capacity(usize::from(self.depth) + 1);
        let mut cur = Some(self);
        while let Some(table) = cur {
            chain.push(table);
            cur = table.parent.as_deref();
        }
        let mut out: Vec<(TokenId, TokenValue)> = Vec::new();
        for table in chain.into_iter().rev() {
            for (id, val) in table.own.iter() {
                match out.binary_search_by_key(id, |(k, _)| *k) {
                    Ok(i) => out[i].1 = val.clone(),
                    Err(i) => out.insert(i, (*id, val.clone())),
                }
            }
        }
        out
    }

    /// Extends `parent` with `overrides`, preserving O(1) `Arc::clone` when empty and
    /// absorbing short or deep parent chains (Ladybird `CustomPropertyStore` rule).
    pub fn extend(parent: &Arc<Self>, overrides: &[(TokenId, TokenValue)]) -> Arc<Self> {
        if overrides.is_empty() {
            return Arc::clone(parent);
        }
        let absorb =
            parent.depth >= Self::MAX_CHAIN_DEPTH || parent.own.len() <= Self::ABSORB_THRESHOLD;
        let mut merged: Vec<(TokenId, TokenValue)> = if absorb {
            let mut entries = parent.flatten_to_vec();
            for (id, val) in overrides {
                match entries.binary_search_by_key(id, |(k, _)| *k) {
                    Ok(i) => entries[i].1 = val.clone(),
                    Err(i) => entries.insert(i, (*id, val.clone())),
                }
            }
            entries
        } else {
            let mut entries: Vec<(TokenId, TokenValue)> = Vec::with_capacity(overrides.len());
            for (id, val) in overrides {
                match entries.binary_search_by_key(id, |(k, _)| *k) {
                    Ok(i) => entries[i].1 = val.clone(),
                    Err(i) => entries.insert(i, (*id, val.clone())),
                }
            }
            entries
        };
        merged.shrink_to_fit();
        Arc::new(Self {
            own: Arc::from(merged),
            parent: if absorb {
                None
            } else {
                Some(Arc::clone(parent))
            },
            depth: if absorb { 0 } else { parent.depth + 1 },
        })
    }
}

/// Declares compile-time typed design tokens with duplicate `TokenId` checking and a
/// pre-sorted `default_table() -> Arc<TokenTable>` constructor.
///
/// Duplicate CSS token names fail at compile time:
/// ```compile_fail,E0080
/// use iss_core::{define_tokens, IssColor};
/// define_tokens! {
///     pub mod dup_tokens {
///         pub A: IssColor = "--brand" => IssColor::hex(0x1e78b8);
///         pub B: IssColor = "--brand" => IssColor::hex(0xb45309);
///     }
/// }
/// ```
#[macro_export]
macro_rules! define_tokens {
    (
        $(#[$mod_meta:meta])*
        $vis:vis mod $mod_name:ident {
            $(
                $(#[$t_meta:meta])*
                $t_vis:vis $const_name:ident : $ty:ty = $css_name:literal => $default:expr;
            )*
        }
    ) => {
        $(#[$mod_meta])*
        $vis mod $mod_name {
            #[allow(unused_imports)]
            use super::*;
            #[allow(unused_imports)]
            use $crate::{EasingSpec, IssColor, ResolvedLength};

            $(
                $(#[$t_meta])*
                $t_vis const $const_name: $crate::token::Token<$ty> =
                    $crate::token::Token::new($css_name);
            )*

            const _: () = $crate::token::assert_unique_token_ids(&[
                $($const_name.id,)*
            ]);

            pub fn default_table() -> ::std::sync::Arc<$crate::token::TokenTable> {
                $crate::token::TokenTable::from_entries([
                    $(
                        (
                            $const_name.id,
                            <$ty as $crate::token::TokenTyped>::into_token_value($default),
                        ),
                    )*
                ])
            }
        }
    };
}

// Compile-time `.rodata` promotion invariants.
const _: () = assert!(!core::mem::needs_drop::<TokenId>());
const _: () = assert!(!core::mem::needs_drop::<TokenRef<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<TokenExpr<StaticStorage>>());
const _: () = assert!(!core::mem::needs_drop::<Token<IssColor>>());

#[cfg(test)]
mod tests {
    use super::*;

    define_tokens! {
        mod sample_tokens {
            pub BRAND: IssColor = "--brand" => IssColor::hex(0x7c3aed);
            pub SIDE_W: ResolvedLength = "--side-w" => ResolvedLength::Px(216.0);
            pub EASE_SNAPPY: EasingSpec = "--ease-snappy" => EasingSpec::cubic_bezier(0.2, 0.8, 0.2, 1.0);
        }
    }

    #[test]
    fn fnv1a_64_is_deterministic_and_distinct() {
        let a = TokenId::from_name("--brand");
        let b = TokenId::from_name("--side-w");
        let a2 = TokenId::from_name("--brand");
        assert_eq!(a, a2);
        assert_ne!(a, b);
    }

    #[test]
    fn define_tokens_and_typed_lookup_work() {
        let table = sample_tokens::default_table();
        assert_eq!(
            table.get_typed(sample_tokens::BRAND),
            Some(IssColor::hex(0x7c3aed))
        );
        assert_eq!(
            table.get_typed(sample_tokens::SIDE_W),
            Some(ResolvedLength::Px(216.0))
        );
        assert_eq!(
            table.get_typed(sample_tokens::EASE_SNAPPY),
            Some(EasingSpec::cubic_bezier(0.2, 0.8, 0.2, 1.0))
        );
        // Same TokenId interoperates with raw name lookup.
        assert_eq!(
            table.get_color(TokenId::from_name("--brand")),
            Some(IssColor::hex(0x7c3aed))
        );
    }

    #[test]
    fn token_table_inherits_and_absorbs_deep_chains() {
        // Seed > ABSORB_THRESHOLD entries so parent chaining engages.
        let base_entries: Vec<(TokenId, TokenValue)> = (0..24)
            .map(|i| {
                let name = format!("--tok-{i}");
                (TokenId::from_name(&name), TokenValue::Number(i as f32))
            })
            .collect();
        let mut cur = TokenTable::from_entries(base_entries);
        assert_eq!(cur.depth(), 0);

        // Extend with empty overrides preserves pointer identity (0 allocs).
        let same = TokenTable::extend(&cur, &[]);
        assert!(Arc::ptr_eq(&cur, &same));

        // Walk beyond MAX_CHAIN_DEPTH = 8 and verify absorption resets depth to 0 while keeping all values.
        for step in 1..=10u32 {
            let key = format!("--layer-{step}");
            // Provide > 16 overrides per layer? Even with 1 override, once depth hits MAX_CHAIN_DEPTH it absorbs!
            let next = TokenTable::extend(
                &cur,
                &[(TokenId::from_name(&key), TokenValue::Number(step as f32))],
            );
            assert!(next.depth() <= TokenTable::MAX_CHAIN_DEPTH);
            cur = next;
        }
        assert_eq!(cur.get_number(TokenId::from_name("--tok-0")), Some(0.0));
        assert_eq!(cur.get_number(TokenId::from_name("--tok-23")), Some(23.0));
        for step in 1..=10u32 {
            let key = format!("--layer-{step}");
            assert_eq!(cur.get_number(TokenId::from_name(&key)), Some(step as f32));
        }

        // Override an existing token cleanly.
        let overridden = TokenTable::extend(
            &cur,
            &[(TokenId::from_name("--tok-5"), TokenValue::Number(999.0))],
        );
        assert_eq!(
            overridden.get_number(TokenId::from_name("--tok-5")),
            Some(999.0)
        );
        // Parent remains untouched.
        assert_eq!(cur.get_number(TokenId::from_name("--tok-5")), Some(5.0));
    }

    #[test]
    fn typed_style_spec_token_builders_and_tw_interop() {
        use crate::style::{EvalEnv, InheritedEnv, NodeStateFlags, StyleSpec};
        use crate::values::ResolvedSize;

        define_tokens! {
            /// App design system tokens.
            pub mod ui_tokens {
                pub BRAND: IssColor = "--brand" => IssColor::hex(0x1e78b8);
                pub BRAND_HOVER: IssColor = "--brand-hover" => IssColor::hex(0x0284c7);
                pub SIDE_W: ResolvedLength = "--side-w" => ResolvedLength::Px(216.0);
                pub PAD_CARD: ResolvedLength = "--pad-card" => ResolvedLength::Px(20.0);
                pub RADIUS_CARD: ResolvedLength = "--radius-card" => ResolvedLength::Px(12.0);
                pub SCALE_K: f32 = "--scale-k" => 1.5;
            }
        }

        let table = ui_tokens::default_table();
        assert_eq!(table.get_typed(ui_tokens::SCALE_K), Some(1.5));

        let spec = StyleSpec::new()
            .bg_token(ui_tokens::BRAND)
            .text_color_token_alpha(ui_tokens::BRAND, 0.5)
            .border_color_token(ui_tokens::BRAND)
            .w_token(ui_tokens::SIDE_W)
            .p_token(ui_tokens::PAD_CARD)
            .rounded_token(ui_tokens::RADIUS_CARD)
            .hover(|s| s.bg_token_alpha(ui_tokens::BRAND_HOVER, 0.8))
            .md(|s| s.set_token(ui_tokens::SIDE_W, ResolvedLength::Px(280.0)));

        let parent = InheritedEnv::root(Arc::clone(&table));
        let mobile = EvalEnv::default().with_viewport(375.0, 812.0);
        let desktop_hover = EvalEnv::default()
            .with_viewport(1024.0, 768.0)
            .with_states(NodeStateFlags::HOVER);

        let c_mobile = spec.compute(&parent, &mobile);
        assert_eq!(
            c_mobile.surface.background_color,
            Some(IssColor::hex(0x1e78b8))
        );
        assert_eq!(
            c_mobile.text.env.color,
            IssColor::hex(0x1e78b8).with_opacity(0.5)
        );
        assert_eq!(
            c_mobile.surface.border_colors.top,
            IssColor::hex(0x1e78b8)
        );
        assert_eq!(
            c_mobile.layout.width,
            ResolvedSize::Length(ResolvedLength::Px(216.0))
        );
        assert_eq!(c_mobile.layout.padding.top, ResolvedLength::Px(20.0));
        assert_eq!(
            c_mobile.surface.border_radius.top_left,
            crate::values::ResolvedCornerRadius::uniform(ResolvedLength::Px(12.0))
        );

        let c_desktop = spec.compute(&parent, &desktop_hover);
        assert_eq!(
            c_desktop.surface.background_color,
            Some(IssColor::hex(0x0284c7).with_opacity(0.8))
        );
        assert_eq!(
            c_desktop.layout.width,
            ResolvedSize::Length(ResolvedLength::Px(280.0))
        );

        // Interop: `tw!` class string resolves against the exact same `default_table()`.
        let parsed = StyleSpec::from(
            crate::parse_classes_spec("bg-(--brand) w-(--side-w) p-(--pad-card)").unwrap(),
        );
        let c_parsed = parsed.compute(&parent, &mobile);
        assert_eq!(c_parsed.surface.background_color, c_mobile.surface.background_color);
        assert_eq!(c_parsed.layout.width, c_mobile.layout.width);
        assert_eq!(c_parsed.layout.padding, c_mobile.layout.padding);

        // Fallback when token is unbound.
        let unbound_spec = StyleSpec::new()
            .bg_token_or(ui_tokens::BRAND, IssColor::hex(0x111622))
            .p_token_or(ui_tokens::PAD_CARD, 14.0);
        let c_empty = unbound_spec.compute(&InheritedEnv::default(), &mobile);
        assert_eq!(
            c_empty.surface.background_color,
            Some(IssColor::hex(0x111622))
        );
        assert_eq!(c_empty.layout.padding.top, ResolvedLength::Px(14.0));
    }
}
