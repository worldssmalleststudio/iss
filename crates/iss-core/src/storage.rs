//! Zero-dependency, zero-unsafe storage abstractions for ISS v0.4.
//!
//! Authored ASTs inside `StyleSpecData<S>` are parameterized by the GAT [`Storage`] trait:
//! - [`StaticStorage`] stores `&'static [T]`, `&'static T`, and `&'static str`, keeping
//!   static ASTs `!core::mem::needs_drop()` and promotable into `.rodata` inside `const` items.
//! - [`OwnedStorage`] stores `Arc<[T]>`, `Arc<T>`, and `Arc<str>` for O(1) runtime cloning.
//!
//! Resolved values in `ComputedStyle` and `PaintPlan` use the four canonical containers:
//! [`SmallCopyCow`], [`SmallCow`], [`CowSlice`], and [`CowStr`].

use core::fmt::Debug;
use core::hash::{Hash, Hasher};
use core::ops::Deref;
use std::sync::Arc;

/// Storage backend for authored ASTs parameterized by `S: Storage`.
pub trait Storage: Copy + PartialEq + Eq + Debug + 'static {
    type Slice<T: PartialEq + Debug + 'static>: AsRef<[T]> + Deref<Target = [T]> + Clone + PartialEq + Debug;
    type Ref<T: PartialEq + Debug + 'static>: Deref<Target = T> + Clone + PartialEq + Debug;
    type Str: AsRef<str> + Deref<Target = str> + Clone + PartialEq + Eq + Hash + Debug;

    fn to_small_copy_cow<T: Copy + Default + PartialEq + Debug + 'static, const N: usize>(
        slice: &Self::Slice<T>,
    ) -> SmallCopyCow<T, N>;

    fn to_small_cow<T: Clone + PartialEq + Debug + 'static, const N: usize>(
        slice: &Self::Slice<T>,
    ) -> SmallCow<T, N>;

    fn to_cow_slice<T: PartialEq + Debug + 'static>(slice: &Self::Slice<T>) -> CowSlice<T>;

    fn to_cow_str(s: &Self::Str) -> CowStr;
}

/// Compile-time `.rodata` storage (`!needs_drop`, `Copy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StaticStorage;

impl Storage for StaticStorage {
    type Slice<T: PartialEq + Debug + 'static> = &'static [T];
    type Ref<T: PartialEq + Debug + 'static> = &'static T;
    type Str = &'static str;

    #[inline]
    fn to_small_copy_cow<T: Copy + Default + PartialEq + Debug + 'static, const N: usize>(
        slice: &&'static [T],
    ) -> SmallCopyCow<T, N> {
        SmallCopyCow::Static(slice)
    }

    #[inline]
    fn to_small_cow<T: Clone + PartialEq + Debug + 'static, const N: usize>(
        slice: &&'static [T],
    ) -> SmallCow<T, N> {
        SmallCow::Static(slice)
    }

    #[inline]
    fn to_cow_slice<T: PartialEq + Debug + 'static>(slice: &&'static [T]) -> CowSlice<T> {
        CowSlice::Static(slice)
    }

    #[inline]
    fn to_cow_str(s: &&'static str) -> CowStr {
        CowStr::Static(s)
    }
}

/// Runtime heap-shared storage (`Arc<[T]>`, `Arc<T>`, `Arc<str>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OwnedStorage;

impl Storage for OwnedStorage {
    type Slice<T: PartialEq + Debug + 'static> = Arc<[T]>;
    type Ref<T: PartialEq + Debug + 'static> = Arc<T>;
    type Str = Arc<str>;

    #[inline]
    fn to_small_copy_cow<T: Copy + Default + PartialEq + Debug + 'static, const N: usize>(
        slice: &Arc<[T]>,
    ) -> SmallCopyCow<T, N> {
        SmallCopyCow::Shared(Arc::clone(slice))
    }

    #[inline]
    fn to_small_cow<T: Clone + PartialEq + Debug + 'static, const N: usize>(
        slice: &Arc<[T]>,
    ) -> SmallCow<T, N> {
        SmallCow::Shared(Arc::clone(slice))
    }

    #[inline]
    fn to_cow_slice<T: PartialEq + Debug + 'static>(slice: &Arc<[T]>) -> CowSlice<T> {
        CowSlice::Shared(Arc::clone(slice))
    }

    #[inline]
    fn to_cow_str(s: &Arc<str>) -> CowStr {
        CowStr::Shared(Arc::clone(s))
    }
}

/// Out-of-line storage reference wrapper (`&'static T` for [`StaticStorage`], `Arc<T>` for
/// [`OwnedStorage`]) keeping rare large `PropValue` payloads compact (8 bytes inline) with
/// `!core::mem::needs_drop()` for `.rodata` styles.
#[derive(Debug, PartialEq)]
#[repr(transparent)]
pub struct RefSpec<S: Storage, T: PartialEq + Debug + 'static>(pub S::Ref<T>);

impl<S: Storage, T: PartialEq + Debug + 'static> Clone for RefSpec<S, T> {
    #[inline]
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: PartialEq + Debug + 'static> Copy for RefSpec<StaticStorage, T> {}

impl<S: Storage, T: PartialEq + Debug + 'static> Deref for RefSpec<S, T> {
    type Target = T;

    #[inline]
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: PartialEq + Debug + 'static> RefSpec<OwnedStorage, T> {
    #[inline]
    pub fn new(value: T) -> Self {
        Self(Arc::new(value))
    }
}

/// Zero-unsafe resolved contiguous slice container for `Copy + Default` items.
///
/// Zero heap allocation for `.rodata` slices (`Static`) and dynamic sequences of length `<= N`
/// (`Inline`). Spills to `Shared(Arc<[T]>)` only when dynamic length exceeds `N`.
#[derive(Debug, Clone)]
pub enum SmallCopyCow<T: Copy + Default + 'static, const N: usize> {
    Static(&'static [T]),
    Inline { len: u8, items: [T; N] },
    Shared(Arc<[T]>),
}

impl<T: Copy + Default + 'static, const N: usize> Default for SmallCopyCow<T, N> {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl<T: Copy + Default + 'static, const N: usize> SmallCopyCow<T, N> {
    pub const EMPTY: Self = Self::Static(&[]);

    #[inline]
    pub const fn from_static(slice: &'static [T]) -> Self {
        Self::Static(slice)
    }

    #[inline]
    pub fn from_slice(slice: &[T]) -> Self {
        if slice.is_empty() {
            return Self::EMPTY;
        }
        if slice.len() <= N && slice.len() <= usize::from(u8::MAX) {
            let mut items = [T::default(); N];
            items[..slice.len()].copy_from_slice(slice);
            Self::Inline {
                len: slice.len() as u8,
                items,
            }
        } else {
            Self::Shared(Arc::from(slice))
        }
    }

    #[inline]
    pub fn from_iter_bounded(iter: impl ExactSizeIterator<Item = T>) -> Self {
        let len = iter.len();
        if len == 0 {
            return Self::EMPTY;
        }
        if len <= N && len <= usize::from(u8::MAX) {
            let mut items = [T::default(); N];
            let mut count = 0usize;
            for (slot, val) in items.iter_mut().zip(iter) {
                *slot = val;
                count += 1;
            }
            Self::Inline {
                len: count as u8,
                items,
            }
        } else {
            let v: Vec<T> = iter.collect();
            Self::Shared(Arc::from(v))
        }
    }

    #[inline]
    pub fn from_vec(v: Vec<T>) -> Self {
        if v.is_empty() {
            return Self::EMPTY;
        }
        if v.len() <= N && v.len() <= usize::from(u8::MAX) {
            let mut items = [T::default(); N];
            items[..v.len()].copy_from_slice(&v);
            Self::Inline {
                len: v.len() as u8,
                items,
            }
        } else {
            Self::Shared(Arc::from(v))
        }
    }

    #[inline]
    pub fn as_slice(&self) -> &[T] {
        match self {
            Self::Static(s) => s,
            Self::Inline { len, items } => &items[..usize::from(*len).min(N)],
            Self::Shared(a) => a.as_ref(),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.as_slice().len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.as_slice().is_empty()
    }

    #[inline]
    pub fn iter(&self) -> core::slice::Iter<'_, T> {
        self.as_slice().iter()
    }
}

impl<T: Copy + Default + PartialEq + 'static, const N: usize> PartialEq for SmallCopyCow<T, N> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Copy + Default + Eq + 'static, const N: usize> Eq for SmallCopyCow<T, N> {}

impl<T: Copy + Default + Hash + 'static, const N: usize> Hash for SmallCopyCow<T, N> {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_slice().hash(state);
    }
}

impl<T: Copy + Default + 'static, const N: usize> AsRef<[T]> for SmallCopyCow<T, N> {
    #[inline]
    fn as_ref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T: Copy + Default + 'static, const N: usize> Deref for SmallCopyCow<T, N> {
    type Target = [T];

    #[inline]
    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

/// Zero-unsafe resolved slice container for non-`Copy` items (`BgLayer`, `MaskLayer`, `FilterPass`, etc.).
#[derive(Debug, Clone)]
pub enum SmallCow<T: 'static, const N: usize> {
    Static(&'static [T]),
    Inline { len: u8, items: [Option<T>; N] },
    Shared(Arc<[T]>),
}

impl<T: 'static, const N: usize> Default for SmallCow<T, N> {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl<T: 'static, const N: usize> SmallCow<T, N> {
    pub const EMPTY: Self = Self::Static(&[]);

    #[inline]
    pub const fn from_static(slice: &'static [T]) -> Self {
        Self::Static(slice)
    }

    #[inline]
    pub fn len(&self) -> usize {
        match self {
            Self::Static(s) => s.len(),
            Self::Inline { len, .. } => usize::from(*len).min(N),
            Self::Shared(a) => a.len(),
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub fn get(&self, idx: usize) -> Option<&T> {
        match self {
            Self::Static(s) => s.get(idx),
            Self::Inline { len, items } if idx < usize::from(*len).min(N) => items[idx].as_ref(),
            Self::Inline { .. } => None,
            Self::Shared(a) => a.get(idx),
        }
    }

    #[inline]
    pub fn iter(&self) -> SmallCowIter<'_, T, N> {
        SmallCowIter {
            inner: self,
            idx: 0,
            end: self.len(),
        }
    }

    #[inline]
    pub fn from_iter_bounded(iter: impl ExactSizeIterator<Item = T>) -> Self {
        let len = iter.len();
        if len == 0 {
            return Self::EMPTY;
        }
        if len <= N && len <= usize::from(u8::MAX) {
            let mut items: [Option<T>; N] = core::array::from_fn(|_| None);
            let mut count = 0usize;
            for (slot, val) in items.iter_mut().zip(iter) {
                *slot = Some(val);
                count += 1;
            }
            Self::Inline {
                len: count as u8,
                items,
            }
        } else {
            let v: Vec<T> = iter.collect();
            Self::Shared(Arc::from(v))
        }
    }

    #[inline]
    pub fn from_vec(v: Vec<T>) -> Self {
        Self::from_iter_bounded(v.into_iter())
    }
}

/// Iterator over [`SmallCow`].
pub struct SmallCowIter<'a, T: 'static, const N: usize> {
    inner: &'a SmallCow<T, N>,
    idx: usize,
    end: usize,
}

impl<'a, T: 'static, const N: usize> Iterator for SmallCowIter<'a, T, N> {
    type Item = &'a T;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if self.idx >= self.end {
            return None;
        }
        let item = self.inner.get(self.idx);
        self.idx += 1;
        item
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let rem = self.end.saturating_sub(self.idx);
        (rem, Some(rem))
    }
}

impl<'a, T: 'static, const N: usize> DoubleEndedIterator for SmallCowIter<'a, T, N> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.idx >= self.end {
            return None;
        }
        self.end -= 1;
        self.inner.get(self.end)
    }
}

impl<'a, T: 'static, const N: usize> ExactSizeIterator for SmallCowIter<'a, T, N> {}

impl<T: PartialEq + 'static, const N: usize> PartialEq for SmallCow<T, N> {
    fn eq(&self, other: &Self) -> bool {
        if self.len() != other.len() {
            return false;
        }
        self.iter().zip(other.iter()).all(|(a, b)| a == b)
    }
}

impl<T: Eq + 'static, const N: usize> Eq for SmallCow<T, N> {}

impl<T: Hash + 'static, const N: usize> Hash for SmallCow<T, N> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.len().hash(state);
        for item in self.iter() {
            item.hash(state);
        }
    }
}

/// Unbounded copy-on-write slice (`Static` `.rodata` borrow or `Shared` `Arc<[T]>`).
#[derive(Debug, Clone)]
pub enum CowSlice<T: 'static> {
    Static(&'static [T]),
    Shared(Arc<[T]>),
}

impl<T: 'static> Default for CowSlice<T> {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl<T: 'static> CowSlice<T> {
    pub const EMPTY: Self = Self::Static(&[]);

    #[inline]
    pub const fn from_static(slice: &'static [T]) -> Self {
        Self::Static(slice)
    }

    #[inline]
    pub fn from_vec(v: Vec<T>) -> Self {
        if v.is_empty() {
            Self::EMPTY
        } else {
            Self::Shared(Arc::from(v))
        }
    }

    #[inline]
    pub fn as_slice(&self) -> &[T] {
        match self {
            Self::Static(s) => s,
            Self::Shared(a) => a.as_ref(),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.as_slice().len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.as_slice().is_empty()
    }
}

impl<T: PartialEq + 'static> PartialEq for CowSlice<T> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Eq + 'static> Eq for CowSlice<T> {}

impl<T: Hash + 'static> Hash for CowSlice<T> {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_slice().hash(state);
    }
}

impl<T: 'static> AsRef<[T]> for CowSlice<T> {
    #[inline]
    fn as_ref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T: 'static> Deref for CowSlice<T> {
    type Target = [T];

    #[inline]
    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

/// UTF-8-safe copy-on-write string (`Static` `.rodata` borrow or `Shared` `Arc<str>`).
#[derive(Debug, Clone)]
pub enum CowStr {
    Static(&'static str),
    Shared(Arc<str>),
}

impl Default for CowStr {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl CowStr {
    pub const EMPTY: Self = Self::Static("");

    #[inline]
    pub const fn from_static(s: &'static str) -> Self {
        Self::Static(s)
    }

    #[inline]
    pub fn from_owned(s: impl Into<Arc<str>>) -> Self {
        Self::Shared(s.into())
    }

    #[inline]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Static(s) => s,
            Self::Shared(a) => a.as_ref(),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.as_str().len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.as_str().is_empty()
    }
}

impl PartialEq for CowStr {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for CowStr {}

impl Hash for CowStr {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl AsRef<str> for CowStr {
    #[inline]
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl Deref for CowStr {
    type Target = str;

    #[inline]
    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl From<&'static str> for CowStr {
    #[inline]
    fn from(s: &'static str) -> Self {
        Self::Static(s)
    }
}

impl From<String> for CowStr {
    #[inline]
    fn from(s: String) -> Self {
        Self::Shared(Arc::from(s))
    }
}

impl From<Arc<str>> for CowStr {
    #[inline]
    fn from(s: Arc<str>) -> Self {
        Self::Shared(s)
    }
}

// Compile-time invariants for `.rodata` promotion safety.
const _: () = assert!(!core::mem::needs_drop::<StaticStorage>());
const _: () = assert!(!core::mem::needs_drop::<<StaticStorage as Storage>::Slice<u32>>());
const _: () = assert!(!core::mem::needs_drop::<<StaticStorage as Storage>::Ref<u32>>());
const _: () = assert!(!core::mem::needs_drop::<<StaticStorage as Storage>::Str>());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_copy_cow_content_equality_and_spill() {
        let s: SmallCopyCow<u32, 3> = SmallCopyCow::from_static(&[1, 2, 3]);
        let inline: SmallCopyCow<u32, 3> = SmallCopyCow::from_slice(&[1, 2, 3]);
        let shared: SmallCopyCow<u32, 3> = SmallCopyCow::Shared(Arc::from([1u32, 2, 3]));
        assert_eq!(s, inline);
        assert_eq!(inline, shared);
        assert!(matches!(inline, SmallCopyCow::Inline { len: 3, .. }));

        let spilled: SmallCopyCow<u32, 3> = SmallCopyCow::from_slice(&[1, 2, 3, 4]);
        assert!(matches!(spilled, SmallCopyCow::Shared(_)));
        assert_eq!(spilled.as_slice(), &[1, 2, 3, 4]);
    }

    #[test]
    fn small_cow_equality_and_double_ended_iter() {
        let a: SmallCow<String, 2> = SmallCow::from_vec(vec!["x".into(), "y".into()]);
        assert!(matches!(a, SmallCow::Inline { len: 2, .. }));
        let b: SmallCow<String, 2> =
            SmallCow::Shared(Arc::from(vec!["x".to_string(), "y".to_string()]));
        assert_eq!(a, b);
        let rev: Vec<&str> = a.iter().rev().map(String::as_str).collect();
        assert_eq!(rev, vec!["y", "x"]);
    }

    #[test]
    fn cow_str_equality_across_variants() {
        let a = CowStr::Static("--brand");
        let b = CowStr::from(String::from("--brand"));
        assert_eq!(a, b);
    }
}
