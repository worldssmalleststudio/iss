//! Shared typed directional merge combinators ([`Sides`], [`Corners`], [`Axes`]) and
//! zero-parsing style composition trait ([`IntoOptionalStyle`]).
//!
//! Every directional property in `iss-core` (`padding`, `margin`, `border_width`,
//! `border_color`, `border_radius`, `gap`, `size`/`width`/`height`, `overflow`, `inset`,
//! and [`StateStyle`] border/radius overrides) merges through these combinators so
//! `tailwind-merge` shorthand/longhand and per-side conflict rules hold by construction.

use super::{IssStyle, OptF32, StyleRef, TwStyle};

/// Four box sides in CSS clockwise order: `[top, right, bottom, left]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sides<T> {
    pub top: T,
    pub right: T,
    pub bottom: T,
    pub left: T,
}

impl<T> Sides<T> {
    pub const TOP: u8 = 0b0001;
    pub const RIGHT: u8 = 0b0010;
    pub const BOTTOM: u8 = 0b0100;
    pub const LEFT: u8 = 0b1000;
    pub const X: u8 = Self::LEFT | Self::RIGHT;
    pub const Y: u8 = Self::TOP | Self::BOTTOM;
    pub const ALL: u8 = 0b1111;

    #[inline]
    pub const fn new(top: T, right: T, bottom: T, left: T) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    #[inline]
    pub const fn from_array([top, right, bottom, left]: [T; 4]) -> Self
    where
        T: Copy,
    {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    #[inline]
    pub const fn into_array(self) -> [T; 4]
    where
        T: Copy,
    {
        [self.top, self.right, self.bottom, self.left]
    }
}

impl<T: Copy> Sides<T> {
    #[inline]
    pub const fn splat(val: T) -> Self {
        Self {
            top: val,
            right: val,
            bottom: val,
            left: val,
        }
    }
}

impl Sides<OptF32> {
    pub const EMPTY: Self = Self {
        top: OptF32::NONE,
        right: OptF32::NONE,
        bottom: OptF32::NONE,
        left: OptF32::NONE,
    };

    #[inline]
    pub const fn from_mask(mask: u8, px: f32) -> Self {
        let v = OptF32::some(px);
        Self {
            top: if (mask & Self::TOP) != 0 { v } else { OptF32::NONE },
            right: if (mask & Self::RIGHT) != 0 { v } else { OptF32::NONE },
            bottom: if (mask & Self::BOTTOM) != 0 { v } else { OptF32::NONE },
            left: if (mask & Self::LEFT) != 0 { v } else { OptF32::NONE },
        }
    }

    #[inline]
    pub const fn apply_mask(&mut self, mask: u8, px: f32) {
        let v = OptF32::some(px);
        if (mask & Self::TOP) != 0 {
            self.top = v;
        }
        if (mask & Self::RIGHT) != 0 {
            self.right = v;
        }
        if (mask & Self::BOTTOM) != 0 {
            self.bottom = v;
        }
        if (mask & Self::LEFT) != 0 {
            self.left = v;
        }
    }

    #[inline]
    pub const fn merge(self, overlay: Self) -> Self {
        Self {
            top: if overlay.top.is_some() { overlay.top } else { self.top },
            right: if overlay.right.is_some() { overlay.right } else { self.right },
            bottom: if overlay.bottom.is_some() { overlay.bottom } else { self.bottom },
            left: if overlay.left.is_some() { overlay.left } else { self.left },
        }
    }

    #[inline]
    pub const fn resolve(self, fallback: [f32; 4]) -> [f32; 4] {
        [
            self.top.unwrap_or(fallback[0]),
            self.right.unwrap_or(fallback[1]),
            self.bottom.unwrap_or(fallback[2]),
            self.left.unwrap_or(fallback[3]),
        ]
    }

    #[inline]
    pub const fn any_set(self) -> bool {
        self.top.is_some() || self.right.is_some() || self.bottom.is_some() || self.left.is_some()
    }

    #[inline]
    pub const fn set_mask(self) -> u8 {
        (if self.top.is_some() { Self::TOP } else { 0 })
            | (if self.right.is_some() { Self::RIGHT } else { 0 })
            | (if self.bottom.is_some() { Self::BOTTOM } else { 0 })
            | (if self.left.is_some() { Self::LEFT } else { 0 })
    }

    #[inline]
    pub const fn merge_opt_f32(base: &mut [OptF32; 4], overlay: [OptF32; 4]) {
        *base = Self::from_array(*base)
            .merge(Self::from_array(overlay))
            .into_array();
    }

    #[inline]
    pub const fn apply_opt_f32_mask(base: &mut [OptF32; 4], mask: u8, px: f32) {
        let mut s = Self::from_array(*base);
        s.apply_mask(mask, px);
        *base = s.into_array();
    }

    #[inline]
    pub const fn opt_f32_mask(vals: [OptF32; 4]) -> u8 {
        Self::from_array(vals).set_mask()
    }
}

impl<T: Copy> Sides<Option<T>> {
    pub const NONE: Self = Self {
        top: None,
        right: None,
        bottom: None,
        left: None,
    };

    #[inline]
    pub const fn apply_mask(&mut self, mask: u8, val: T) {
        if (mask & Self::TOP) != 0 {
            self.top = Some(val);
        }
        if (mask & Self::RIGHT) != 0 {
            self.right = Some(val);
        }
        if (mask & Self::BOTTOM) != 0 {
            self.bottom = Some(val);
        }
        if (mask & Self::LEFT) != 0 {
            self.left = Some(val);
        }
    }

    #[inline]
    pub const fn merge(self, overlay: Self) -> Self {
        Self {
            top: match overlay.top {
                Some(v) => Some(v),
                None => self.top,
            },
            right: match overlay.right {
                Some(v) => Some(v),
                None => self.right,
            },
            bottom: match overlay.bottom {
                Some(v) => Some(v),
                None => self.bottom,
            },
            left: match overlay.left {
                Some(v) => Some(v),
                None => self.left,
            },
        }
    }

    #[inline]
    pub const fn resolve(self, fallback: [T; 4]) -> [T; 4] {
        [
            match self.top {
                Some(v) => v,
                None => fallback[0],
            },
            match self.right {
                Some(v) => v,
                None => fallback[1],
            },
            match self.bottom {
                Some(v) => v,
                None => fallback[2],
            },
            match self.left {
                Some(v) => v,
                None => fallback[3],
            },
        ]
    }

    #[inline]
    pub const fn any_set(self) -> bool {
        self.top.is_some() || self.right.is_some() || self.bottom.is_some() || self.left.is_some()
    }

    #[inline]
    pub const fn set_mask(self) -> u8 {
        (if self.top.is_some() { Self::TOP } else { 0 })
            | (if self.right.is_some() { Self::RIGHT } else { 0 })
            | (if self.bottom.is_some() { Self::BOTTOM } else { 0 })
            | (if self.left.is_some() { Self::LEFT } else { 0 })
    }
}

/// Four box corners in CSS clockwise order: `[top_left, top_right, bottom_right, bottom_left]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Corners<T> {
    pub top_left: T,
    pub top_right: T,
    pub bottom_right: T,
    pub bottom_left: T,
}

impl<T> Corners<T> {
    pub const TOP_LEFT: u8 = 0b0001;
    pub const TOP_RIGHT: u8 = 0b0010;
    pub const BOTTOM_RIGHT: u8 = 0b0100;
    pub const BOTTOM_LEFT: u8 = 0b1000;
    pub const TOP: u8 = Self::TOP_LEFT | Self::TOP_RIGHT;
    pub const RIGHT: u8 = Self::TOP_RIGHT | Self::BOTTOM_RIGHT;
    pub const BOTTOM: u8 = Self::BOTTOM_RIGHT | Self::BOTTOM_LEFT;
    pub const LEFT: u8 = Self::TOP_LEFT | Self::BOTTOM_LEFT;
    pub const ALL: u8 = 0b1111;

    #[inline]
    pub const fn new(top_left: T, top_right: T, bottom_right: T, bottom_left: T) -> Self {
        Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }

    #[inline]
    pub const fn from_array([top_left, top_right, bottom_right, bottom_left]: [T; 4]) -> Self
    where
        T: Copy,
    {
        Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }

    #[inline]
    pub const fn into_array(self) -> [T; 4]
    where
        T: Copy,
    {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
    }
}

impl<T: Copy> Corners<T> {
    #[inline]
    pub const fn splat(val: T) -> Self {
        Self {
            top_left: val,
            top_right: val,
            bottom_right: val,
            bottom_left: val,
        }
    }
}

impl Corners<OptF32> {
    pub const EMPTY: Self = Self {
        top_left: OptF32::NONE,
        top_right: OptF32::NONE,
        bottom_right: OptF32::NONE,
        bottom_left: OptF32::NONE,
    };

    #[inline]
    pub const fn from_mask(mask: u8, px: f32) -> Self {
        let v = OptF32::some(px);
        Self {
            top_left: if (mask & Self::TOP_LEFT) != 0 { v } else { OptF32::NONE },
            top_right: if (mask & Self::TOP_RIGHT) != 0 { v } else { OptF32::NONE },
            bottom_right: if (mask & Self::BOTTOM_RIGHT) != 0 { v } else { OptF32::NONE },
            bottom_left: if (mask & Self::BOTTOM_LEFT) != 0 { v } else { OptF32::NONE },
        }
    }

    #[inline]
    pub const fn apply_mask(&mut self, mask: u8, px: f32) {
        let v = OptF32::some(px);
        if (mask & Self::TOP_LEFT) != 0 {
            self.top_left = v;
        }
        if (mask & Self::TOP_RIGHT) != 0 {
            self.top_right = v;
        }
        if (mask & Self::BOTTOM_RIGHT) != 0 {
            self.bottom_right = v;
        }
        if (mask & Self::BOTTOM_LEFT) != 0 {
            self.bottom_left = v;
        }
    }

    #[inline]
    pub const fn merge(self, overlay: Self) -> Self {
        Self {
            top_left: if overlay.top_left.is_some() {
                overlay.top_left
            } else {
                self.top_left
            },
            top_right: if overlay.top_right.is_some() {
                overlay.top_right
            } else {
                self.top_right
            },
            bottom_right: if overlay.bottom_right.is_some() {
                overlay.bottom_right
            } else {
                self.bottom_right
            },
            bottom_left: if overlay.bottom_left.is_some() {
                overlay.bottom_left
            } else {
                self.bottom_left
            },
        }
    }

    #[inline]
    pub const fn resolve(self, fallback: [f32; 4]) -> [f32; 4] {
        [
            self.top_left.unwrap_or(fallback[0]),
            self.top_right.unwrap_or(fallback[1]),
            self.bottom_right.unwrap_or(fallback[2]),
            self.bottom_left.unwrap_or(fallback[3]),
        ]
    }

    #[inline]
    pub const fn any_set(self) -> bool {
        self.top_left.is_some()
            || self.top_right.is_some()
            || self.bottom_right.is_some()
            || self.bottom_left.is_some()
    }

    #[inline]
    pub const fn set_mask(self) -> u8 {
        (if self.top_left.is_some() { Self::TOP_LEFT } else { 0 })
            | (if self.top_right.is_some() { Self::TOP_RIGHT } else { 0 })
            | (if self.bottom_right.is_some() { Self::BOTTOM_RIGHT } else { 0 })
            | (if self.bottom_left.is_some() { Self::BOTTOM_LEFT } else { 0 })
    }

    #[inline]
    pub const fn merge_opt_f32(base: &mut [OptF32; 4], overlay: [OptF32; 4]) {
        *base = Self::from_array(*base)
            .merge(Self::from_array(overlay))
            .into_array();
    }

    #[inline]
    pub const fn apply_opt_f32_mask(base: &mut [OptF32; 4], mask: u8, px: f32) {
        let mut c = Self::from_array(*base);
        c.apply_mask(mask, px);
        *base = c.into_array();
    }
}

impl<T: Copy> Corners<Option<T>> {
    pub const NONE: Self = Self {
        top_left: None,
        top_right: None,
        bottom_right: None,
        bottom_left: None,
    };

    #[inline]
    pub const fn apply_mask(&mut self, mask: u8, val: T) {
        if (mask & Self::TOP_LEFT) != 0 {
            self.top_left = Some(val);
        }
        if (mask & Self::TOP_RIGHT) != 0 {
            self.top_right = Some(val);
        }
        if (mask & Self::BOTTOM_RIGHT) != 0 {
            self.bottom_right = Some(val);
        }
        if (mask & Self::BOTTOM_LEFT) != 0 {
            self.bottom_left = Some(val);
        }
    }

    #[inline]
    pub const fn merge(self, overlay: Self) -> Self {
        Self {
            top_left: match overlay.top_left {
                Some(v) => Some(v),
                None => self.top_left,
            },
            top_right: match overlay.top_right {
                Some(v) => Some(v),
                None => self.top_right,
            },
            bottom_right: match overlay.bottom_right {
                Some(v) => Some(v),
                None => self.bottom_right,
            },
            bottom_left: match overlay.bottom_left {
                Some(v) => Some(v),
                None => self.bottom_left,
            },
        }
    }

    #[inline]
    pub const fn any_set(self) -> bool {
        self.top_left.is_some()
            || self.top_right.is_some()
            || self.bottom_right.is_some()
            || self.bottom_left.is_some()
    }
}

/// Two orthogonal axes: `[x, y]` (used for `gap`, `size`/`w`/`h`, `overflow`, `overscroll`, `space`, `divide`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Axes<T> {
    pub x: T,
    pub y: T,
}

impl<T> Axes<T> {
    pub const X: u8 = 0b01;
    pub const Y: u8 = 0b10;
    pub const BOTH: u8 = 0b11;

    #[inline]
    pub const fn new(x: T, y: T) -> Self {
        Self { x, y }
    }

    #[inline]
    pub const fn from_array([x, y]: [T; 2]) -> Self
    where
        T: Copy,
    {
        Self { x, y }
    }

    #[inline]
    pub const fn into_array(self) -> [T; 2]
    where
        T: Copy,
    {
        [self.x, self.y]
    }
}

impl<T: Copy> Axes<T> {
    #[inline]
    pub const fn splat(val: T) -> Self {
        Self { x: val, y: val }
    }
}

impl Axes<OptF32> {
    pub const EMPTY: Self = Self {
        x: OptF32::NONE,
        y: OptF32::NONE,
    };

    #[inline]
    pub const fn apply_mask(&mut self, mask: u8, px: f32) {
        let v = OptF32::some(px);
        if (mask & Self::X) != 0 {
            self.x = v;
        }
        if (mask & Self::Y) != 0 {
            self.y = v;
        }
    }

    #[inline]
    pub const fn merge(self, overlay: Self) -> Self {
        Self {
            x: if overlay.x.is_some() { overlay.x } else { self.x },
            y: if overlay.y.is_some() { overlay.y } else { self.y },
        }
    }

    #[inline]
    pub const fn resolve(self, fallback: [f32; 2]) -> [f32; 2] {
        [self.x.unwrap_or(fallback[0]), self.y.unwrap_or(fallback[1])]
    }

    #[inline]
    pub const fn any_set(self) -> bool {
        self.x.is_some() || self.y.is_some()
    }

    #[inline]
    pub const fn merge_opt_f32(base: &mut [OptF32; 2], overlay: [OptF32; 2]) {
        *base = Self::from_array(*base)
            .merge(Self::from_array(overlay))
            .into_array();
    }

    #[inline]
    pub const fn apply_opt_f32_mask(base: &mut [OptF32; 2], mask: u8, px: f32) {
        let mut a = Self::from_array(*base);
        a.apply_mask(mask, px);
        *base = a.into_array();
    }
}

impl<T: Copy> Axes<Option<T>> {
    pub const NONE: Self = Self { x: None, y: None };

    #[inline]
    pub const fn apply_mask(&mut self, mask: u8, val: T) {
        if (mask & Self::X) != 0 {
            self.x = Some(val);
        }
        if (mask & Self::Y) != 0 {
            self.y = Some(val);
        }
    }

    #[inline]
    pub const fn merge(self, overlay: Self) -> Self {
        Self {
            x: match overlay.x {
                Some(v) => Some(v),
                None => self.x,
            },
            y: match overlay.y {
                Some(v) => Some(v),
                None => self.y,
            },
        }
    }

    #[inline]
    pub const fn resolve(self, fallback: [T; 2]) -> [T; 2] {
        [
            match self.x {
                Some(v) => v,
                None => fallback[0],
            },
            match self.y {
                Some(v) => v,
                None => fallback[1],
            },
        ]
    }

    #[inline]
    pub const fn any_set(self) -> bool {
        self.x.is_some() || self.y.is_some()
    }
}

/// Zero-parsing conversion of compiled/typed styles and optional conditional styles for `iss::cn!`.
///
/// Deliberately NOT implemented for `&str` / `String` so `cn![...]` is guaranteed to perform zero
/// runtime CSS class parsing.
pub trait IntoOptionalStyle<'a> {
    fn into_optional_style(self) -> Option<StyleRef<'a>>;
}

impl<'a> IntoOptionalStyle<'a> for TwStyle {
    #[inline]
    fn into_optional_style(self) -> Option<StyleRef<'a>> {
        Some(StyleRef::Static(self.0))
    }
}

impl<'a> IntoOptionalStyle<'a> for &TwStyle {
    #[inline]
    fn into_optional_style(self) -> Option<StyleRef<'a>> {
        Some(StyleRef::Static(self.0))
    }
}

impl<'a> IntoOptionalStyle<'a> for IssStyle {
    #[inline]
    fn into_optional_style(self) -> Option<StyleRef<'a>> {
        Some(StyleRef::Owned(self))
    }
}

impl<'a> IntoOptionalStyle<'a> for &'a IssStyle {
    #[inline]
    fn into_optional_style(self) -> Option<StyleRef<'a>> {
        Some(StyleRef::Borrowed(self))
    }
}

impl<'a> IntoOptionalStyle<'a> for StyleRef<'a> {
    #[inline]
    fn into_optional_style(self) -> Option<StyleRef<'a>> {
        Some(self)
    }
}

impl<'a> IntoOptionalStyle<'a> for &'a StyleRef<'a> {
    #[inline]
    fn into_optional_style(self) -> Option<StyleRef<'a>> {
        Some(match self {
            StyleRef::Static(c) => StyleRef::Static(c),
            StyleRef::Borrowed(s) => StyleRef::Borrowed(s),
            StyleRef::Owned(s) => StyleRef::Borrowed(s),
        })
    }
}

impl<'a, T: IntoOptionalStyle<'a>> IntoOptionalStyle<'a> for Option<T> {
    #[inline]
    fn into_optional_style(self) -> Option<StyleRef<'a>> {
        self.and_then(IntoOptionalStyle::into_optional_style)
    }
}

impl<'a, T> IntoOptionalStyle<'a> for &'a Option<T>
where
    &'a T: IntoOptionalStyle<'a>,
{
    #[inline]
    fn into_optional_style(self) -> Option<StyleRef<'a>> {
        self.as_ref().and_then(IntoOptionalStyle::into_optional_style)
    }
}

impl<'a, T: IntoOptionalStyle<'a>> IntoOptionalStyle<'a> for (bool, T) {
    #[inline]
    fn into_optional_style(self) -> Option<StyleRef<'a>> {
        if self.0 {
            self.1.into_optional_style()
        } else {
            None
        }
    }
}
