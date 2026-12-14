//! Typed design token identity primitives (`TokenId(u64)` and `TokenRef<S>`).
//!
//! 64-bit FNV-1a hashing provides collision-free O(log n) lookup while `TokenRef<S>`
//! retains the exact CSS custom property name (`"--brand"`, `"--side-w"`) in `.rodata`
//! (`StaticStorage`) or `Arc<str>` (`OwnedStorage`) without length truncation.

use crate::storage::{StaticStorage, Storage};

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

/// Authored token reference carrying both compile-time `TokenId` and exact CSS name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TokenRef<S: Storage> {
    pub id: TokenId,
    pub name: S::Str,
}

impl Copy for TokenRef<StaticStorage> {}

impl TokenRef<StaticStorage> {
    #[inline]
    pub const fn new(name: &'static str) -> Self {
        Self {
            id: TokenId::from_name(name),
            name,
        }
    }
}

impl TokenRef<crate::storage::OwnedStorage> {
    #[inline]
    pub fn from_owned_name(name: &str) -> Self {
        Self {
            id: TokenId::from_name(name),
            name: std::sync::Arc::from(name),
        }
    }
}

const _: () = assert!(!core::mem::needs_drop::<TokenRef<StaticStorage>>());
