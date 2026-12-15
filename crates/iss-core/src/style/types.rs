//! Core scalar primitives, bitpacked flags, theme tokens, and variant keys for the ISS style IR.

use crate::color::IssColor;
use super::Breakpoint;


/// Quiet NaN bit pattern reserved as the `None` sentinel for [`OptF32`].
const OPT_F32_NONE_BITS: u32 = 0x7FC0_0001;

/// Compact 4-byte optional `f32` using a reserved quiet NaN sentinel (`0x7FC0_0001`).
///
/// 100% safe `const fn` with zero `unsafe` code.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct OptF32(u32);

impl OptF32 {
    /// Empty (`None`) sentinel value.
    pub const NONE: Self = Self(OPT_F32_NONE_BITS);

    /// Wraps a finite `f32` value (normalizing `-0.0` to `+0.0`).
    #[inline]
    pub const fn some(v: f32) -> Self {
        let bits = v.to_bits();
        if bits == 0x8000_0000 {
            Self(0)
        } else if bits == OPT_F32_NONE_BITS {
            Self(0x7FC0_0000)
        } else {
            Self(bits)
        }
    }

    /// Converts an `Option<f32>` into an [`OptF32`].
    #[inline]
    pub const fn from_opt(v: Option<f32>) -> Self {
        match v {
            Some(x) => Self::some(x),
            None => Self::NONE,
        }
    }

    /// Constructs directly from raw IEEE-754 bits (used by `tw!()` `.rodata` emission).
    #[inline]
    pub const fn from_raw(bits: u32) -> Self {
        Self(bits)
    }

    /// Returns the underlying raw `u32` representation.
    #[inline]
    pub const fn to_raw(self) -> u32 {
        self.0
    }

    /// Returns `true` if a value is present.
    #[inline]
    pub const fn is_some(self) -> bool {
        self.0 != OPT_F32_NONE_BITS
    }

    /// Returns `true` if this slot is empty (`NONE`).
    #[inline]
    pub const fn is_none(self) -> bool {
        self.0 == OPT_F32_NONE_BITS
    }

    /// Extracts the contained `Option<f32>`.
    #[inline]
    pub const fn get(self) -> Option<f32> {
        if self.0 == OPT_F32_NONE_BITS {
            None
        } else {
            Some(f32::from_bits(self.0))
        }
    }

    /// Returns the contained value or `default` when empty.
    #[inline]
    pub const fn unwrap_or(self, default: f32) -> f32 {
        if self.0 == OPT_F32_NONE_BITS {
            default
        } else {
            f32::from_bits(self.0)
        }
    }
}

impl Default for OptF32 {
    #[inline]
    fn default() -> Self {
        Self::NONE
    }
}

impl core::fmt::Debug for OptF32 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self.get() {
            Some(v) => write!(f, "Some({v:?})"),
            None => f.write_str("None"),
        }
    }
}

/// Sizing value for width/height/inline-size/block-size/flex-basis utilities (`8 bytes`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IssLength {
    /// Fixed pixel size (`w-32` -> `128.0`, `w-[180px]` -> `180.0`).
    Px(f32),
    /// `w-full` / `h-full` / `basis-full` (`100%`).
    Full,
    /// `w-auto` / `h-auto` / `basis-auto` (shrink-to-content / auto).
    Auto,
    /// Fractional size (`w-1/2`, `basis-1/3`, `basis-2/3`, `basis-3/4`, `w-5/12`).
    Fraction(u16, u16),
    /// Percentage size (`basis-[40%]` -> `40.0`, `flex-1` basis -> `0.0`).
    Percent(f32),
    /// `w-min` / `h-min` (`min-content`).
    MinContent,
    /// `w-max` / `h-max` (`max-content`).
    MaxContent,
    /// `w-fit` / `h-fit` (`fit-content`).
    FitContent,
    /// `w-screen` (`100vw`) / `h-screen` (`100vh`).
    Screen,
    /// `w-svw` (`100svw`).
    Svw,
    /// `w-lvw` (`100lvw`).
    Lvw,
    /// `w-dvw` (`100dvw`).
    Dvw,
    /// `h-svh` (`100svh`).
    Svh,
    /// `h-lvh` (`100lvh`).
    Lvh,
    /// `h-dvh` (`100dvh`).
    Dvh,
    /// Character-width measure (`max-w-prose` -> `65ch`, `w-[40ch]`).
    Ch(f32),
    /// Linear mixed-unit CSS `calc()` expression `(pct_x100, px_x8)` representing
    /// `(pct_x100 * 0.01)% + (px_x8 * 0.125)px` (e.g. `w-[calc(100%-2rem)]` -> `(10000, -256)`).
    /// Keeps `size_of::<IssLength>() == 8` and `size_of::<Option<IssLength>>() == 8`.
    CalcLinear(i16, i16),
}

impl IssLength {
    /// Constructs a compact `IssLength` from linear `%` and `px` terms (reduces to `Px` or
    /// `Percent` when one component is zero, or packs `(pct_x100, px_x8)` into `CalcLinear`).
    #[inline]
    pub fn calc_linear(pct: f32, px: f32) -> Option<Self> {
        if !pct.is_finite() || !px.is_finite() {
            return None;
        }
        if pct.abs() < 1e-4 {
            return (px >= 0.0).then_some(Self::Px(px));
        }
        if px.abs() < 1e-4 {
            return (pct >= 0.0).then_some(Self::Percent(pct));
        }
        let pct_q = (pct * 100.0).round();
        let px_q = (px * 8.0).round();
        if pct_q < f32::from(i16::MIN)
            || pct_q > f32::from(i16::MAX)
            || px_q < f32::from(i16::MIN)
            || px_q > f32::from(i16::MAX)
        {
            return None;
        }
        Some(Self::CalcLinear(pct_q as i16, px_q as i16))
    }

    /// Evaluates a `CalcLinear(pct_x100, px_x8)` against `parent_max` (clamped to `>= 0.0`).
    #[inline]
    pub fn eval_calc_linear(pct_x100: i16, px_x8: i16, parent_max: f32) -> f32 {
        let pct = f32::from(pct_x100) * 0.01;
        let px = f32::from(px_x8) * 0.125;
        (parent_max * (pct * 0.01) + px).max(0.0)
    }

    /// Canonical axis-aware conversion into a [`crate::values::SizeExpr`].
    ///
    /// - `IssLength::Screen` maps to `100vh` when `vertical` is `true` and `100vw` when `false`.
    /// - `IssLength::CalcLinear(pct_x100, px_x8)` decodes using exact `/ 100.0` and `/ 8.0` divisors.
    /// - Preserves every viewport unit (`svw`/`lvw`/`dvw`/`svh`/`lvh`/`dvh`) losslessly.
    #[inline]
    pub fn to_size_expr(
        self,
        vertical: bool,
    ) -> crate::values::SizeExpr<crate::storage::OwnedStorage> {
        use crate::values::{LengthExpr, SizeExpr, ViewportUnit};
        match self {
            Self::Px(px) => SizeExpr::Length(LengthExpr::Px(px)),
            Self::Full => SizeExpr::Length(LengthExpr::Percent(100.0)),
            Self::Auto => SizeExpr::Auto,
            Self::Fraction(n, d) => {
                if d == 0 {
                    SizeExpr::Auto
                } else {
                    SizeExpr::Length(LengthExpr::Percent((f32::from(n) / f32::from(d)) * 100.0))
                }
            }
            Self::Percent(p) => SizeExpr::Length(LengthExpr::Percent(p)),
            Self::MinContent => SizeExpr::MinContent,
            Self::MaxContent => SizeExpr::MaxContent,
            Self::FitContent => SizeExpr::FitContent,
            Self::Screen => SizeExpr::Length(LengthExpr::Viewport(
                if vertical {
                    ViewportUnit::Vh
                } else {
                    ViewportUnit::Vw
                },
                100.0,
            )),
            Self::Svw => SizeExpr::Length(LengthExpr::Viewport(ViewportUnit::Svw, 100.0)),
            Self::Lvw => SizeExpr::Length(LengthExpr::Viewport(ViewportUnit::Lvw, 100.0)),
            Self::Dvw => SizeExpr::Length(LengthExpr::Viewport(ViewportUnit::Dvw, 100.0)),
            Self::Svh => SizeExpr::Length(LengthExpr::Viewport(ViewportUnit::Svh, 100.0)),
            Self::Lvh => SizeExpr::Length(LengthExpr::Viewport(ViewportUnit::Lvh, 100.0)),
            Self::Dvh => SizeExpr::Length(LengthExpr::Viewport(ViewportUnit::Dvh, 100.0)),
            Self::Ch(c) => SizeExpr::Ch(c),
            Self::CalcLinear(pct_x100, px_x8) => SizeExpr::Length(LengthExpr::Linear {
                pct: f32::from(pct_x100) / 100.0,
                px: f32::from(px_x8) / 8.0,
            }),
        }
    }
}


/// Line-height value (`leading-*` or paired Tailwind v4 `text-*` default).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineHeight {
    /// Relative multiplier (`leading-none` -> `1.0`, `leading-normal` -> `1.5`).
    Relative(f32),
    /// Absolute pixel height (`text-sm` -> `20.0`, `leading-6` -> `24.0`, `leading-[20px]`).
    Absolute(f32),
}

/// Horizontal text alignment (`text-left`, `text-center`, `text-right`, `text-justify`, `text-start`, `text-end`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TextAlign {
    Left = 1,
    Center = 2,
    Right = 3,
    Justify = 4,
    Start = 5,
    End = 6,
}

/// Tailwind v4 outer box-shadow scale (`shadow-2xs`..`shadow-2xl`, `shadow-none`, `shadow-[...]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ShadowPreset {
    None = 1,
    TwoXs = 2,
    Xs = 3,
    Sm = 4,
    Md = 5,
    Lg = 6,
    Xl = 7,
    TwoXl = 8,
    Custom = 9,
}

impl ShadowPreset {
    pub const fn to_iced_params(self) -> (f32, f32, f32, f32) {
        match self {
            Self::None | Self::Custom => (0.0, 0.0, 0.0, 0.0),
            Self::TwoXs => (0.0, 1.0, 0.0, 0.05),
            Self::Xs => (0.0, 1.0, 2.0, 0.05),
            Self::Sm => (0.0, 1.0, 3.0, 0.10),
            Self::Md => (0.0, 4.0, 6.0, 0.10),
            Self::Lg => (0.0, 10.0, 15.0, 0.10),
            Self::Xl => (0.0, 20.0, 25.0, 0.10),
            Self::TwoXl => (0.0, 25.0, 50.0, 0.25),
        }
    }

    /// Exact Tailwind CSS v4 drop shadow layers `(offset_x, offset_y, blur, spread, default_alpha)`.
    pub const fn layers(self) -> &'static [(f32, f32, f32, f32, f32)] {
        match self {
            Self::None | Self::Custom => &[],
            Self::TwoXs => &[(0.0, 1.0, 0.0, 0.0, 0.05)],
            Self::Xs => &[(0.0, 1.0, 2.0, 0.0, 0.05)],
            Self::Sm => &[(0.0, 1.0, 3.0, 0.0, 0.10), (0.0, 1.0, 2.0, -1.0, 0.10)],
            Self::Md => &[(0.0, 4.0, 6.0, -1.0, 0.10), (0.0, 2.0, 4.0, -2.0, 0.10)],
            Self::Lg => &[(0.0, 10.0, 15.0, -3.0, 0.10), (0.0, 4.0, 6.0, -4.0, 0.10)],
            Self::Xl => &[(0.0, 20.0, 25.0, -5.0, 0.10), (0.0, 8.0, 10.0, -6.0, 0.10)],
            Self::TwoXl => &[(0.0, 25.0, 50.0, -12.0, 0.25)],
        }
    }

    /// Exact Tailwind CSS v4 inset shadow layers `(offset_x, offset_y, blur, spread, default_alpha)`.
    pub const fn inset_layers(self) -> &'static [(f32, f32, f32, f32, f32)] {
        match self {
            Self::TwoXs => crate::InsetShadowPreset::TwoXs.layers(),
            Self::Xs => crate::InsetShadowPreset::Xs.layers(),
            Self::Sm => crate::InsetShadowPreset::Sm.layers(),
            Self::None | Self::Md | Self::Lg | Self::Xl | Self::TwoXl | Self::Custom => {
                self.layers()
            }
        }
    }

    pub const fn to_css(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::TwoXs => "0 1px rgb(0 0 0 / 0.05)",
            Self::Xs => "0 1px 2px 0 rgb(0 0 0 / 0.05)",
            Self::Sm => "0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1)",
            Self::Md => "0 4px 6px -1px rgb(0 0 0 / 0.1), 0 2px 4px -2px rgb(0 0 0 / 0.1)",
            Self::Lg => "0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1)",
            Self::Xl => "0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1)",
            Self::TwoXl => "0 25px 50px -12px rgb(0 0 0 / 0.25)",
            Self::Custom => "none",
        }
    }
}


/// Default ring color when `ring` is specified without `ring-<color>` (`blue-500/50`).
pub const DEFAULT_RING_COLOR: IssColor = IssColor::rgba(59, 130, 246, 128);

/// Default border/divider color matching Tailwind v4 (`gray-200`: `#e5e7eb`).
pub const DEFAULT_BORDER_COLOR: IssColor = IssColor::rgba(229, 231, 235, 255);


/// Compile-time and runtime feature bitmask enabling the zero-overhead native Iced `Container`
/// and `Text` fast paths when relevant bits are unset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct FeatureFlags(pub u32);

impl FeatureFlags {
    pub const NONE: Self = Self(0);
    pub const HAS_MARGIN: Self = Self(1 << 0);
    pub const HAS_CLIP_OR_SCROLL: Self = Self(1 << 1);
    pub const HAS_PER_SIDE_BORDER: Self = Self(1 << 2);
    pub const HAS_CONCENTRIC_RADIUS_CLIP: Self = Self(1 << 3);
    pub const HAS_ASPECT_OR_SIZED: Self = Self(1 << 4);
    pub const HAS_RING: Self = Self(1 << 5);
    pub const HAS_VISIBILITY_OR_HIDDEN: Self = Self(1 << 6);
    pub const HAS_ISOLATION: Self = Self(1 << 7);
    pub const HAS_FLOAT_OR_CLEAR: Self = Self(1 << 8);
    pub const HAS_BREAK_META: Self = Self(1 << 9);
    pub const HAS_FLEX_GRID_META: Self = Self(1 << 10);
    pub const HAS_POSITION: Self = Self(1 << 11);
    pub const HAS_OVERFLOW_VISIBLE: Self = Self(1 << 12);
    pub const HAS_ALIGN_SNAP: Self = Self(1 << 13);
    /// Extended typography features requiring `IssText` custom layout/rendering
    /// (decoration, tracking, line-clamp, text-indent, tab-size, white-space transforms,
    /// text-transform, vertical-align, tabular-nums, hyphens, text-overflow, content, etc.).
    pub const HAS_EXTENDED_TYPOGRAPHY: Self = Self(1 << 14);
    /// Child-spacing utilities (`space-x-*`, `space-y-*`).
    pub const HAS_SPACE_BETWEEN: Self = Self(1 << 15);
    /// List styling utilities (`list-*`).
    pub const HAS_LIST_STYLE: Self = Self(1 << 16);
    /// Advanced background features (gradients, `bg-clip-padding/content`, `bg-size`, `bg-position`, `bg-repeat`, `bg-origin`).
    pub const HAS_BG_EFFECTS: Self = Self(1 << 17);
    /// Advanced border & outline features (non-solid `border-style`, per-side border colors, `outline-*`).
    pub const HAS_BORDER_OUTLINE: Self = Self(1 << 18);
    /// Section 8 Effects requiring `IssBox` + `effects.rs` (colored/inset/custom shadows, inset rings,
    /// subtree `opacity < 1`, `mix-blend-mode`, `background-blend-mode`, and `mask-*`).
    pub const HAS_EFFECTS: Self = Self(1 << 19);
    /// Section 9 Filters requiring `IssBox` + `filters.rs` (element `filter` and `backdrop-filter`).
    pub const HAS_FILTERS: Self = Self(1 << 20);
    /// Section 12 Transforms & Zoom requiring `IssBox` + `transforms.rs` (2D/3D transforms,
    /// perspective, `transform-3d`, `backface-hidden`, and CSS `zoom`).
    pub const HAS_TRANSFORMS: Self = Self(1 << 21);
    /// Section 11 Active keyframe animations (`animate-spin`, `animate-ping`, `animate-pulse`,
    /// `animate-bounce`) evaluated against the active animation clock.
    pub const HAS_ANIMATION: Self = Self(1 << 22);
    /// Section 13 Interactivity features requiring `IssBox` (`cursor-*`, `pointer-events-*`,
    /// `scrollbar-gutter-*`, `scrollbar-width`/`scrollbar-color`, `scroll-snap-*`).
    pub const HAS_INTERACTIVITY: Self = Self(1 << 23);
    /// Core Concepts extended selector markers (`group`, `group/<name>`, `peer`, `peer/<name>`)
    /// or extended selector variants (`group-*`, `peer-*`, structural, `*:*`, `**:*`, `has-*`, `not-*`, `in-*`).
    pub const HAS_SELECTOR_STATE: Self = Self(1 << 24);
    /// Style carries at least one pseudo-element rule (`before:`, `after:`, `placeholder:`, `marker:`,
    /// `selection:`, `first-line:`, `first-letter:`, `file:`, `backdrop:`).
    pub const HAS_PSEUDO_ELEMENT: Self = Self(1 << 25);
    /// Style carries logical flow-relative spacing/border/radius/inset/alignment properties
    /// (`ps-*`, `pe-*`, `ms-*`, `me-*`, `start-*`, `end-*`, `border-s/e-*`, `rounded-s/e-*`, `text-start/end`)
    /// that flip automatically when `dir="rtl"` is active.
    pub const HAS_LOGICAL_PROPS: Self = Self(1 << 26);
    /// Style carries unresolved `dark:*` variants that evaluate live against the nearest
    /// enclosing dark/light theme scope (`dark_scope`, `light_scope`, `.dark`, `data-theme="dark"`).
    pub const HAS_DARK_VARIANT: Self = Self(1 << 27);
    /// Style carries unresolved Tailwind CSS v4 theme-variable bindings (`(--var)`, `[var(--var)]`)
    /// resolved dynamically against [`crate::IssTheme`] / `theme_provider`.
    pub const HAS_THEME_TOKENS: Self = Self(1 << 28);

    /// Container-affecting feature bits (simple boxes ignore typography/list/logical flags on LTR fast path).
    pub const CONTAINER_MASK: u32 =
        !(Self::HAS_EXTENDED_TYPOGRAPHY.0 | Self::HAS_LIST_STYLE.0 | Self::HAS_LOGICAL_PROPS.0);

    #[inline]
    pub const fn is_none(self) -> bool {
        self.0 == 0
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

impl core::ops::BitOr for FeatureFlags {
    type Output = Self;
    #[inline]
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// Conditional variant bitmask (`sm:`, `md:`, `lg:`, `xl:`, `2xl:`, `dark:`, `hover:`, `active:`, `focus:`, `focus-visible:`, `disabled:`, important precedence, and combinations).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct VariantKey(pub u16);

impl VariantKey {
    pub const BASE: Self = Self(0);
    pub const SM: Self = Self(1 << 0);
    pub const MD: Self = Self(1 << 1);
    pub const LG: Self = Self(1 << 2);
    pub const XL: Self = Self(1 << 3);
    pub const DARK: Self = Self(1 << 4);
    pub const HOVER: Self = Self(1 << 5);
    pub const ACTIVE: Self = Self(1 << 6);
    pub const FOCUS: Self = Self(1 << 7);
    pub const DISABLED: Self = Self(1 << 8);
    pub const XXL: Self = Self(1 << 9);
    pub const FOCUS_VISIBLE: Self = Self(1 << 10);
    pub const IMPORTANT: Self = Self(1 << 11);

    pub const BREAKPOINT_MASK: u16 =
        Self::SM.0 | Self::MD.0 | Self::LG.0 | Self::XL.0 | Self::XXL.0;
    pub const STATE_MASK: u16 =
        Self::HOVER.0 | Self::ACTIVE.0 | Self::FOCUS.0 | Self::FOCUS_VISIBLE.0 | Self::DISABLED.0;
    pub const CONTEXT_MASK: u16 = Self::BREAKPOINT_MASK | Self::DARK.0 | Self::IMPORTANT.0;

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    #[inline]
    pub const fn has_breakpoints(self) -> bool {
        (self.0 & Self::BREAKPOINT_MASK) != 0
    }

    #[inline]
    pub const fn has_dark(self) -> bool {
        (self.0 & Self::DARK.0) != 0
    }

    #[inline]
    pub const fn has_states(self) -> bool {
        (self.0 & Self::STATE_MASK) != 0
    }

    #[inline]
    pub const fn has_important(self) -> bool {
        (self.0 & Self::IMPORTANT.0) != 0
    }

    #[inline]
    pub const fn state_bits(self) -> Self {
        Self(self.0 & Self::STATE_MASK)
    }

    #[inline]
    pub const fn matches_states(self, active_states: Self) -> bool {
        let req = self.0 & Self::STATE_MASK;
        req == 0 || (active_states.0 & req) == req
    }

    /// Highest active standard responsive min-width threshold in CSS pixels, if any.
    #[inline]
    pub const fn min_width_px(self) -> Option<f32> {
        if self.contains(Self::XXL) {
            Some(Breakpoint::XXL_PX)
        } else if self.contains(Self::XL) {
            Some(Breakpoint::XL_PX)
        } else if self.contains(Self::LG) {
            Some(Breakpoint::LG_PX)
        } else if self.contains(Self::MD) {
            Some(Breakpoint::MD_PX)
        } else if self.contains(Self::SM) {
            Some(Breakpoint::SM_PX)
        } else {
            None
        }
    }

    #[inline]
    pub fn matches_width(self, viewport_width: f32) -> bool {
        if self.contains(Self::SM) && viewport_width < Breakpoint::SM_PX {
            return false;
        }
        if self.contains(Self::MD) && viewport_width < Breakpoint::MD_PX {
            return false;
        }
        if self.contains(Self::LG) && viewport_width < Breakpoint::LG_PX {
            return false;
        }
        if self.contains(Self::XL) && viewport_width < Breakpoint::XL_PX {
            return false;
        }
        if self.contains(Self::XXL) && viewport_width < Breakpoint::XXL_PX {
            return false;
        }
        true
    }
}
