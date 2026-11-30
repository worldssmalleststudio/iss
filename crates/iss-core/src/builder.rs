//! Typed Rust builder surface directly over the single [`IssStyle`] + [`StyleOp`] IR.
//!
//! Eliminates the duplicated `StylePatch` / `StateStyle` boilerplate completely: both base styles
//! ([`IssStyle`]) and conditional variant closures (`.sm(|s| ...)`, `.md(|s| ...)`, `.dark(|s| ...)`,
//! `.hover(|s| ...)`, etc. via [`VariantBuilder`]) share one single [`StyleOp`] schema.

use crate::color::IssColor;
use crate::parser::{apply_glass_preset_sink, StyleSink};
use crate::style::{
    AccentColor, AlignContent, AlignItems, AlignSelf, AnimationPreset, Appearance, AspectRatio,
    BackfaceVisibility, BgAttachment, BgBlendMode, BgClip, BgColorKeyword, BgCoord, BgOrigin,
    BgPositionPreset, BgRepeat, BgSizeDim, BgSizePreset, BorderCollapse, BorderColorKeyword,
    BorderStyle, BoxDecorationBreak, BoxSizing, BreakEdge, BreakInside, CaptionSide, CaretColor,
    Clear, ColorScheme, Columns, CompactGridTrack, CompactShadow, ContentValue, Cursor,
    DecorationColor, Display, DropShadowPreset, FieldSizing, FlexDirection, FlexWrap, Float,
    FontFamily, FontSmoothing, FontStretch, FontStyle, FontVariantNumeric, FontWeight,
    ForcedColorAdjust, GradientDirection, GradientInterp, GridAutoFlow, GridLine, GridTemplate,
    GridTrack, GridTrackBound, Hyphens, InsetShadowPreset, Isolation, IssLength, IssOffset,
    IssStyle, JustifyContent, JustifyItems, JustifySelf, LetterSpacing, LineClamp, LineHeight,
    ListStyleImage, ListStylePosition, ListStyleType, MaskClip, MaskComposite, MaskMode,
    MaskOrigin, MaskRepeat, MaskType, MixBlendMode, ObjectFit, ObjectPosition, OutlineColor,
    OutlineStyle, Overflow, OverflowWrap, OverscrollBehavior, PointerEvents, Position,
    RadialExtent, RadialShape, Resize, ScrollBehavior, ScrollSnapAlign, ScrollSnapStop,
    ScrollSnapStrictness, ScrollSnapType, ScrollbarColorPart, ScrollbarGutter, ScrollbarWidth,
    ShadowColor, ShadowPreset, StepPosition, StyleOp, SvgPaint, TableLayout, TextAlign,
    TextColorKeyword, TextDecorationLine, TextDecorationStyle, TextDecorationThickness,
    TextOverflow, TextShadowPreset, TextStrSlot, TextTransform, TextUnderlineOffset, TextWrap,
    TouchAction, TransformStyle, TransitionBehavior, TransitionProperty, TransitionTiming,
    UserSelect, VariantEntry, VariantKey, VerticalAlign, Visibility, WhiteSpace, WillChange,
    WordBreak, ZIndex,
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
/// `.focus(|s| ...)`, `.disabled(|s| ...)`, `.dark_hover(|s| ...)`, etc.).
#[derive(Debug, Clone)]
pub struct VariantBuilder {
    key: VariantKey,
    entries: Vec<VariantEntry>,
}

impl VariantBuilder {
    #[inline]
    pub fn new(key: VariantKey) -> Self {
        Self {
            key,
            entries: Vec::new(),
        }
    }

    #[inline]
    pub(crate) fn into_entries(self) -> Vec<VariantEntry> {
        self.entries
    }
}

impl StyleSink for VariantBuilder {
    #[inline]
    fn push_op(&mut self, op: StyleOp) {
        self.entries.push(VariantEntry { key: self.key, op });
    }

    #[inline]
    fn push_variant_op(&mut self, sub_key: VariantKey, op: StyleOp) {
        self.entries.push(VariantEntry {
            key: self.key.union(sub_key),
            op,
        });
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

macro_rules! impl_style_builders {
    ($ty:ty) => {
        impl $ty {
            // --- Spacing: Padding ---
            #[inline] pub fn p(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Pad { mask: 0b1111, px: u.to_px() }); self }
            #[inline] pub fn p_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Pad { mask: 0b1111, px: px.to_px_raw() }); self }
            #[inline] pub fn px(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Pad { mask: 0b1010, px: u.to_px() }); self }
            #[inline] pub fn px_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Pad { mask: 0b1010, px: px.to_px_raw() }); self }
            #[inline] pub fn py(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Pad { mask: 0b0101, px: u.to_px() }); self }
            #[inline] pub fn py_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Pad { mask: 0b0101, px: px.to_px_raw() }); self }
            #[inline] pub fn pt(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Pad { mask: 0b0001, px: u.to_px() }); self }
            #[inline] pub fn pt_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Pad { mask: 0b0001, px: px.to_px_raw() }); self }
            #[inline] pub fn pr(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Pad { mask: 0b0010, px: u.to_px() }); self }
            #[inline] pub fn pr_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Pad { mask: 0b0010, px: px.to_px_raw() }); self }
            #[inline] pub fn pb(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Pad { mask: 0b0100, px: u.to_px() }); self }
            #[inline] pub fn pb_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Pad { mask: 0b0100, px: px.to_px_raw() }); self }
            #[inline] pub fn pl(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Pad { mask: 0b1000, px: u.to_px() }); self }
            #[inline] pub fn pl_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Pad { mask: 0b1000, px: px.to_px_raw() }); self }
            #[inline] pub fn ps(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Pad { mask: 0b1000, px: u.to_px() }); self }
            #[inline] pub fn ps_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Pad { mask: 0b1000, px: px.to_px_raw() }); self }
            #[inline] pub fn pe(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Pad { mask: 0b0010, px: u.to_px() }); self }
            #[inline] pub fn pe_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Pad { mask: 0b0010, px: px.to_px_raw() }); self }

            // --- Spacing: Margin (physical + logical, positive + negative, auto) ---
            #[inline] pub fn m(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Margin { mask: 0b11111, px: u.to_px() }); self }
            #[inline] pub fn m_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Margin { mask: 0b11111, px: px.to_px_raw() }); self }
            #[inline] pub fn mx(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Margin { mask: 0b11010, px: u.to_px() }); self }
            #[inline] pub fn mx_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Margin { mask: 0b11010, px: px.to_px_raw() }); self }
            #[inline] pub fn m_auto(mut self) -> Self { self.push_op(StyleOp::MarginAuto(0b1111)); self }
            #[inline] pub fn mx_auto(mut self) -> Self { self.push_op(StyleOp::MarginXAuto); self }
            #[inline] pub fn my_auto(mut self) -> Self { self.push_op(StyleOp::MarginAuto(0b0101)); self }
            #[inline] pub fn mt_auto(mut self) -> Self { self.push_op(StyleOp::MarginAuto(0b0001)); self }
            #[inline] pub fn mr_auto(mut self) -> Self { self.push_op(StyleOp::MarginAuto(0b0010)); self }
            #[inline] pub fn mb_auto(mut self) -> Self { self.push_op(StyleOp::MarginAuto(0b0100)); self }
            #[inline] pub fn ml_auto(mut self) -> Self { self.push_op(StyleOp::MarginAuto(0b1000)); self }
            #[inline] pub fn ms_auto(mut self) -> Self { self.push_op(StyleOp::MarginAuto(0b1000)); self }
            #[inline] pub fn me_auto(mut self) -> Self { self.push_op(StyleOp::MarginAuto(0b0010)); self }
            #[inline] pub fn my(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Margin { mask: 0b00101, px: u.to_px() }); self }
            #[inline] pub fn my_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Margin { mask: 0b00101, px: px.to_px_raw() }); self }
            #[inline] pub fn mt(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Margin { mask: 0b00001, px: u.to_px() }); self }
            #[inline] pub fn mt_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Margin { mask: 0b00001, px: px.to_px_raw() }); self }
            #[inline] pub fn mr(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Margin { mask: 0b10010, px: u.to_px() }); self }
            #[inline] pub fn mr_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Margin { mask: 0b10010, px: px.to_px_raw() }); self }
            #[inline] pub fn mb(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Margin { mask: 0b00100, px: u.to_px() }); self }
            #[inline] pub fn mb_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Margin { mask: 0b00100, px: px.to_px_raw() }); self }
            #[inline] pub fn ml(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Margin { mask: 0b11000, px: u.to_px() }); self }
            #[inline] pub fn ml_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Margin { mask: 0b11000, px: px.to_px_raw() }); self }
            #[inline] pub fn ms(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Margin { mask: 0b11000, px: u.to_px() }); self }
            #[inline] pub fn ms_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Margin { mask: 0b11000, px: px.to_px_raw() }); self }
            #[inline] pub fn me(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Margin { mask: 0b10010, px: u.to_px() }); self }
            #[inline] pub fn me_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Margin { mask: 0b10010, px: px.to_px_raw() }); self }
            #[inline] pub fn space_x(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::SpaceX(u.to_px())); self }
            #[inline] pub fn space_x_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::SpaceX(px.to_px_raw())); self }
            #[inline] pub fn space_y(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::SpaceY(u.to_px())); self }
            #[inline] pub fn space_y_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::SpaceY(px.to_px_raw())); self }
            #[inline] pub fn space_x_reverse(mut self) -> Self { self.push_op(StyleOp::SpaceXReverse); self }
            #[inline] pub fn space_y_reverse(mut self) -> Self { self.push_op(StyleOp::SpaceYReverse); self }

            // --- Spacing: Gap ---
            #[inline] pub fn gap(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Gap { mask: 0b11, px: u.to_px() }); self }
            #[inline] pub fn gap_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Gap { mask: 0b11, px: px.to_px_raw() }); self }
            #[inline] pub fn gap_x(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Gap { mask: 0b01, px: u.to_px() }); self }
            #[inline] pub fn gap_x_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Gap { mask: 0b01, px: px.to_px_raw() }); self }
            #[inline] pub fn gap_y(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Gap { mask: 0b10, px: u.to_px() }); self }
            #[inline] pub fn gap_y_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Gap { mask: 0b10, px: px.to_px_raw() }); self }

            // --- Sizing (physical + logical) ---
            #[inline] pub fn w(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Width(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn w_len(mut self, len: IssLength) -> Self { self.push_op(StyleOp::Width(len)); self }
            #[inline] pub fn w_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Width(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn w_frac(mut self, n: u16, d: u16) -> Self { self.push_op(StyleOp::Width(IssLength::Fraction(n, d))); self }
            #[inline] pub fn h(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Height(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn h_len(mut self, len: IssLength) -> Self { self.push_op(StyleOp::Height(len)); self }
            #[inline] pub fn h_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Height(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn h_frac(mut self, n: u16, d: u16) -> Self { self.push_op(StyleOp::Height(IssLength::Fraction(n, d))); self }
            #[inline] pub fn size(mut self, u: impl TwUnit) -> Self { let l = IssLength::Px(u.to_px()); self.push_op(StyleOp::Width(l)); self.push_op(StyleOp::Height(l)); self }
            #[inline] pub fn size_len(mut self, len: IssLength) -> Self { self.push_op(StyleOp::Width(len)); self.push_op(StyleOp::Height(len)); self }
            #[inline] pub fn size_px(mut self, px: impl Px) -> Self { let l = IssLength::Px(px.to_px_raw()); self.push_op(StyleOp::Width(l)); self.push_op(StyleOp::Height(l)); self }
            #[inline] pub fn min_w(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MinWidth(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn min_w_len(mut self, len: IssLength) -> Self { self.push_op(StyleOp::MinWidth(len)); self }
            #[inline] pub fn min_w_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MinWidth(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn max_w(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MaxWidth(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn max_w_len(mut self, len: IssLength) -> Self { self.push_op(StyleOp::MaxWidth(len)); self }
            #[inline] pub fn max_w_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaxWidth(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn min_h(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MinHeight(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn min_h_len(mut self, len: IssLength) -> Self { self.push_op(StyleOp::MinHeight(len)); self }
            #[inline] pub fn min_h_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MinHeight(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn max_h(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MaxHeight(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn max_h_len(mut self, len: IssLength) -> Self { self.push_op(StyleOp::MaxHeight(len)); self }
            #[inline] pub fn max_h_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaxHeight(IssLength::Px(px.to_px_raw()))); self }

            // Logical Sizing (#52..#57)
            #[inline] pub fn inline_size(mut self, len: IssLength) -> Self { self.push_op(StyleOp::InlineSize(len)); self }
            #[inline] pub fn inline_u(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::InlineSize(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn inline_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::InlineSize(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn inline_frac(mut self, n: u16, d: u16) -> Self { self.push_op(StyleOp::InlineSize(IssLength::Fraction(n, d))); self }
            #[inline] pub fn min_inline_size(mut self, len: IssLength) -> Self { self.push_op(StyleOp::MinInlineSize(len)); self }
            #[inline] pub fn min_inline_u(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MinInlineSize(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn min_inline_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MinInlineSize(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn max_inline_size(mut self, len: IssLength) -> Self { self.push_op(StyleOp::MaxInlineSize(len)); self }
            #[inline] pub fn max_inline_u(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MaxInlineSize(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn max_inline_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaxInlineSize(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn block_size(mut self, len: IssLength) -> Self { self.push_op(StyleOp::BlockSize(len)); self }
            #[inline] pub fn block_u(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::BlockSize(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn block_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::BlockSize(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn block_frac(mut self, n: u16, d: u16) -> Self { self.push_op(StyleOp::BlockSize(IssLength::Fraction(n, d))); self }
            #[inline] pub fn min_block_size(mut self, len: IssLength) -> Self { self.push_op(StyleOp::MinBlockSize(len)); self }
            #[inline] pub fn min_block_u(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MinBlockSize(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn min_block_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MinBlockSize(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn max_block_size(mut self, len: IssLength) -> Self { self.push_op(StyleOp::MaxBlockSize(len)); self }
            #[inline] pub fn max_block_u(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::MaxBlockSize(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn max_block_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaxBlockSize(IssLength::Px(px.to_px_raw()))); self }

            op_fns! {
                w_full => StyleOp::Width(IssLength::Full);
                w_auto => StyleOp::Width(IssLength::Auto);
                w_min => StyleOp::Width(IssLength::MinContent);
                w_max => StyleOp::Width(IssLength::MaxContent);
                w_fit => StyleOp::Width(IssLength::FitContent);
                w_screen => StyleOp::Width(IssLength::Screen);
                w_svw => StyleOp::Width(IssLength::Svw);
                w_lvw => StyleOp::Width(IssLength::Lvw);
                w_dvw => StyleOp::Width(IssLength::Dvw);
                w_3xs => StyleOp::Width(IssLength::Px(256.0));
                w_2xs => StyleOp::Width(IssLength::Px(288.0));
                w_xs => StyleOp::Width(IssLength::Px(320.0));
                w_sm => StyleOp::Width(IssLength::Px(384.0));
                w_md => StyleOp::Width(IssLength::Px(448.0));
                w_lg => StyleOp::Width(IssLength::Px(512.0));
                w_xl => StyleOp::Width(IssLength::Px(576.0));
                w_2xl => StyleOp::Width(IssLength::Px(672.0));
                w_3xl => StyleOp::Width(IssLength::Px(768.0));
                w_4xl => StyleOp::Width(IssLength::Px(896.0));
                w_5xl => StyleOp::Width(IssLength::Px(1024.0));
                w_6xl => StyleOp::Width(IssLength::Px(1152.0));
                w_7xl => StyleOp::Width(IssLength::Px(1280.0));
                w_half => StyleOp::Width(IssLength::Fraction(1, 2));
                w_third => StyleOp::Width(IssLength::Fraction(1, 3));
                w_two_thirds => StyleOp::Width(IssLength::Fraction(2, 3));
                w_quarter => StyleOp::Width(IssLength::Fraction(1, 4));
                w_three_quarters => StyleOp::Width(IssLength::Fraction(3, 4));
                h_full => StyleOp::Height(IssLength::Full);
                h_auto => StyleOp::Height(IssLength::Auto);
                h_min => StyleOp::Height(IssLength::MinContent);
                h_max => StyleOp::Height(IssLength::MaxContent);
                h_fit => StyleOp::Height(IssLength::FitContent);
                h_screen => StyleOp::Height(IssLength::Screen);
                h_svh => StyleOp::Height(IssLength::Svh);
                h_lvh => StyleOp::Height(IssLength::Lvh);
                h_dvh => StyleOp::Height(IssLength::Dvh);
                min_w_full => StyleOp::MinWidth(IssLength::Full);
                min_w_min => StyleOp::MinWidth(IssLength::MinContent);
                min_w_max => StyleOp::MinWidth(IssLength::MaxContent);
                min_w_fit => StyleOp::MinWidth(IssLength::FitContent);
                max_w_full => StyleOp::MaxWidth(IssLength::Full);
                max_w_none => StyleOp::MaxWidth(IssLength::Auto);
                max_w_min => StyleOp::MaxWidth(IssLength::MinContent);
                max_w_max => StyleOp::MaxWidth(IssLength::MaxContent);
                max_w_fit => StyleOp::MaxWidth(IssLength::FitContent);
                max_w_3xs => StyleOp::MaxWidth(IssLength::Px(256.0));
                max_w_2xs => StyleOp::MaxWidth(IssLength::Px(288.0));
                max_w_xs => StyleOp::MaxWidth(IssLength::Px(320.0));
                max_w_sm => StyleOp::MaxWidth(IssLength::Px(384.0));
                max_w_md => StyleOp::MaxWidth(IssLength::Px(448.0));
                max_w_lg => StyleOp::MaxWidth(IssLength::Px(512.0));
                max_w_xl => StyleOp::MaxWidth(IssLength::Px(576.0));
                max_w_2xl => StyleOp::MaxWidth(IssLength::Px(672.0));
                max_w_3xl => StyleOp::MaxWidth(IssLength::Px(768.0));
                max_w_4xl => StyleOp::MaxWidth(IssLength::Px(896.0));
                max_w_5xl => StyleOp::MaxWidth(IssLength::Px(1024.0));
                max_w_6xl => StyleOp::MaxWidth(IssLength::Px(1152.0));
                max_w_7xl => StyleOp::MaxWidth(IssLength::Px(1280.0));
                max_w_prose => StyleOp::MaxWidth(IssLength::Ch(65.0));
                min_h_full => StyleOp::MinHeight(IssLength::Full);
                min_h_screen => StyleOp::MinHeight(IssLength::Screen);
                min_h_min => StyleOp::MinHeight(IssLength::MinContent);
                min_h_max => StyleOp::MinHeight(IssLength::MaxContent);
                min_h_fit => StyleOp::MinHeight(IssLength::FitContent);
                max_h_full => StyleOp::MaxHeight(IssLength::Full);
                max_h_none => StyleOp::MaxHeight(IssLength::Auto);
                max_h_screen => StyleOp::MaxHeight(IssLength::Screen);
                max_h_min => StyleOp::MaxHeight(IssLength::MinContent);
                max_h_max => StyleOp::MaxHeight(IssLength::MaxContent);
                max_h_fit => StyleOp::MaxHeight(IssLength::FitContent);
                inline_full => StyleOp::InlineSize(IssLength::Full);
                inline_auto => StyleOp::InlineSize(IssLength::Auto);
                inline_half => StyleOp::InlineSize(IssLength::Fraction(1, 2));
                inline_min => StyleOp::InlineSize(IssLength::MinContent);
                inline_max => StyleOp::InlineSize(IssLength::MaxContent);
                inline_fit => StyleOp::InlineSize(IssLength::FitContent);
                inline_screen => StyleOp::InlineSize(IssLength::Screen);
                inline_svw => StyleOp::InlineSize(IssLength::Svw);
                inline_lvw => StyleOp::InlineSize(IssLength::Lvw);
                inline_dvw => StyleOp::InlineSize(IssLength::Dvw);
                inline_3xs => StyleOp::InlineSize(IssLength::Px(256.0));
                inline_2xs => StyleOp::InlineSize(IssLength::Px(288.0));
                inline_xs => StyleOp::InlineSize(IssLength::Px(320.0));
                inline_sm => StyleOp::InlineSize(IssLength::Px(384.0));
                inline_md => StyleOp::InlineSize(IssLength::Px(448.0));
                inline_lg => StyleOp::InlineSize(IssLength::Px(512.0));
                inline_xl => StyleOp::InlineSize(IssLength::Px(576.0));
                inline_2xl => StyleOp::InlineSize(IssLength::Px(672.0));
                inline_3xl => StyleOp::InlineSize(IssLength::Px(768.0));
                inline_4xl => StyleOp::InlineSize(IssLength::Px(896.0));
                inline_5xl => StyleOp::InlineSize(IssLength::Px(1024.0));
                inline_6xl => StyleOp::InlineSize(IssLength::Px(1152.0));
                inline_7xl => StyleOp::InlineSize(IssLength::Px(1280.0));
                min_inline_full => StyleOp::MinInlineSize(IssLength::Full);
                min_inline_min => StyleOp::MinInlineSize(IssLength::MinContent);
                min_inline_max => StyleOp::MinInlineSize(IssLength::MaxContent);
                min_inline_fit => StyleOp::MinInlineSize(IssLength::FitContent);
                max_inline_full => StyleOp::MaxInlineSize(IssLength::Full);
                max_inline_none => StyleOp::MaxInlineSize(IssLength::Auto);
                max_inline_min => StyleOp::MaxInlineSize(IssLength::MinContent);
                max_inline_max => StyleOp::MaxInlineSize(IssLength::MaxContent);
                max_inline_fit => StyleOp::MaxInlineSize(IssLength::FitContent);
                max_inline_3xs => StyleOp::MaxInlineSize(IssLength::Px(256.0));
                max_inline_2xs => StyleOp::MaxInlineSize(IssLength::Px(288.0));
                max_inline_xs => StyleOp::MaxInlineSize(IssLength::Px(320.0));
                max_inline_sm => StyleOp::MaxInlineSize(IssLength::Px(384.0));
                max_inline_md => StyleOp::MaxInlineSize(IssLength::Px(448.0));
                max_inline_lg => StyleOp::MaxInlineSize(IssLength::Px(512.0));
                max_inline_xl => StyleOp::MaxInlineSize(IssLength::Px(576.0));
                max_inline_2xl => StyleOp::MaxInlineSize(IssLength::Px(672.0));
                max_inline_3xl => StyleOp::MaxInlineSize(IssLength::Px(768.0));
                max_inline_4xl => StyleOp::MaxInlineSize(IssLength::Px(896.0));
                max_inline_5xl => StyleOp::MaxInlineSize(IssLength::Px(1024.0));
                max_inline_6xl => StyleOp::MaxInlineSize(IssLength::Px(1152.0));
                max_inline_7xl => StyleOp::MaxInlineSize(IssLength::Px(1280.0));
                max_inline_prose => StyleOp::MaxInlineSize(IssLength::Ch(65.0));
                block_full => StyleOp::BlockSize(IssLength::Full);
                block_auto => StyleOp::BlockSize(IssLength::Auto);
                block_min => StyleOp::BlockSize(IssLength::MinContent);
                block_max => StyleOp::BlockSize(IssLength::MaxContent);
                block_fit => StyleOp::BlockSize(IssLength::FitContent);
                block_screen => StyleOp::BlockSize(IssLength::Screen);
                block_svh => StyleOp::BlockSize(IssLength::Svh);
                block_lvh => StyleOp::BlockSize(IssLength::Lvh);
                block_dvh => StyleOp::BlockSize(IssLength::Dvh);
                min_block_full => StyleOp::MinBlockSize(IssLength::Full);
                min_block_screen => StyleOp::MinBlockSize(IssLength::Screen);
                min_block_min => StyleOp::MinBlockSize(IssLength::MinContent);
                min_block_max => StyleOp::MinBlockSize(IssLength::MaxContent);
                min_block_fit => StyleOp::MinBlockSize(IssLength::FitContent);
                max_block_full => StyleOp::MaxBlockSize(IssLength::Full);
                max_block_none => StyleOp::MaxBlockSize(IssLength::Auto);
                max_block_screen => StyleOp::MaxBlockSize(IssLength::Screen);
                max_block_min => StyleOp::MaxBlockSize(IssLength::MinContent);
                max_block_max => StyleOp::MaxBlockSize(IssLength::MaxContent);
                max_block_fit => StyleOp::MaxBlockSize(IssLength::FitContent);

                // Aspect Ratio
                aspect_square => StyleOp::AspectRatio(AspectRatio::Ratio(1.0, 1.0));
                aspect_video => StyleOp::AspectRatio(AspectRatio::Ratio(16.0, 9.0));
                aspect_auto => StyleOp::AspectRatio(AspectRatio::Auto);

                // Columns
                columns_auto => StyleOp::Columns(Columns::Auto);
                columns_3xs => StyleOp::Columns(Columns::Width(256.0));
                columns_2xs => StyleOp::Columns(Columns::Width(288.0));
                columns_xs => StyleOp::Columns(Columns::Width(320.0));
                columns_sm => StyleOp::Columns(Columns::Width(384.0));
                columns_md => StyleOp::Columns(Columns::Width(448.0));
                columns_lg => StyleOp::Columns(Columns::Width(512.0));
                columns_xl => StyleOp::Columns(Columns::Width(576.0));
                columns_2xl => StyleOp::Columns(Columns::Width(672.0));
                columns_3xl => StyleOp::Columns(Columns::Width(768.0));
                columns_4xl => StyleOp::Columns(Columns::Width(896.0));
                columns_5xl => StyleOp::Columns(Columns::Width(1024.0));
                columns_6xl => StyleOp::Columns(Columns::Width(1152.0));
                columns_7xl => StyleOp::Columns(Columns::Width(1280.0));

                // Breaks
                break_after_auto => StyleOp::BreakAfter(BreakEdge::Auto);
                break_after_avoid => StyleOp::BreakAfter(BreakEdge::Avoid);
                break_after_all => StyleOp::BreakAfter(BreakEdge::All);
                break_after_avoid_page => StyleOp::BreakAfter(BreakEdge::AvoidPage);
                break_after_page => StyleOp::BreakAfter(BreakEdge::Page);
                break_after_left => StyleOp::BreakAfter(BreakEdge::Left);
                break_after_right => StyleOp::BreakAfter(BreakEdge::Right);
                break_after_column => StyleOp::BreakAfter(BreakEdge::Column);
                break_before_auto => StyleOp::BreakBefore(BreakEdge::Auto);
                break_before_avoid => StyleOp::BreakBefore(BreakEdge::Avoid);
                break_before_all => StyleOp::BreakBefore(BreakEdge::All);
                break_before_avoid_page => StyleOp::BreakBefore(BreakEdge::AvoidPage);
                break_before_page => StyleOp::BreakBefore(BreakEdge::Page);
                break_before_left => StyleOp::BreakBefore(BreakEdge::Left);
                break_before_right => StyleOp::BreakBefore(BreakEdge::Right);
                break_before_column => StyleOp::BreakBefore(BreakEdge::Column);
                break_inside_auto => StyleOp::BreakInside(BreakInside::Auto);
                break_inside_avoid => StyleOp::BreakInside(BreakInside::Avoid);
                break_inside_avoid_page => StyleOp::BreakInside(BreakInside::AvoidPage);
                break_inside_avoid_column => StyleOp::BreakInside(BreakInside::AvoidColumn);
                box_decoration_clone => StyleOp::BoxDecorationBreak(BoxDecorationBreak::Clone);
                box_decoration_slice => StyleOp::BoxDecorationBreak(BoxDecorationBreak::Slice);

                // Box Model, Display, Visibility, Float, Clear, Isolation, Object Fit/Pos
                box_border => StyleOp::BoxSizing(BoxSizing::Border);
                box_content => StyleOp::BoxSizing(BoxSizing::Content);
                block => StyleOp::Display(Display::Block);
                inline_block => StyleOp::Display(Display::InlineBlock);
                inline => StyleOp::Display(Display::Inline);
                flex => StyleOp::Display(Display::Flex);
                inline_flex => StyleOp::Display(Display::InlineFlex);
                grid => StyleOp::Display(Display::Grid);
                inline_grid => StyleOp::Display(Display::InlineGrid);
                contents => StyleOp::Display(Display::Contents);
                hidden => StyleOp::Display(Display::None);
                visible => StyleOp::Visibility(Visibility::Visible);
                invisible => StyleOp::Visibility(Visibility::Hidden);
                collapse => StyleOp::Visibility(Visibility::Collapse);
                float_none => StyleOp::Float(Float::None);
                float_left => StyleOp::Float(Float::Left);
                float_right => StyleOp::Float(Float::Right);
                float_start => StyleOp::Float(Float::Start);
                float_end => StyleOp::Float(Float::End);
                clear_none => StyleOp::Clear(Clear::None);
                clear_left => StyleOp::Clear(Clear::Left);
                clear_right => StyleOp::Clear(Clear::Right);
                clear_both => StyleOp::Clear(Clear::Both);
                clear_start => StyleOp::Clear(Clear::Start);
                clear_end => StyleOp::Clear(Clear::End);
                isolate => StyleOp::Isolation(Isolation::Isolate);
                isolation_auto => StyleOp::Isolation(Isolation::Auto);
                object_contain => StyleOp::ObjectFit(ObjectFit::Contain);
                object_cover => StyleOp::ObjectFit(ObjectFit::Cover);
                object_fill => StyleOp::ObjectFit(ObjectFit::Fill);
                object_none => StyleOp::ObjectFit(ObjectFit::None);
                object_scale_down => StyleOp::ObjectFit(ObjectFit::ScaleDown);
                object_center => StyleOp::ObjectPosition(ObjectPosition::Center);
                object_top => StyleOp::ObjectPosition(ObjectPosition::Top);
                object_bottom => StyleOp::ObjectPosition(ObjectPosition::Bottom);
                object_left => StyleOp::ObjectPosition(ObjectPosition::Left);
                object_right => StyleOp::ObjectPosition(ObjectPosition::Right);
                object_top_left => StyleOp::ObjectPosition(ObjectPosition::TopLeft);
                object_left_top => StyleOp::ObjectPosition(ObjectPosition::TopLeft);
                object_top_right => StyleOp::ObjectPosition(ObjectPosition::TopRight);
                object_right_top => StyleOp::ObjectPosition(ObjectPosition::TopRight);
                object_bottom_left => StyleOp::ObjectPosition(ObjectPosition::BottomLeft);
                object_left_bottom => StyleOp::ObjectPosition(ObjectPosition::BottomLeft);
                object_bottom_right => StyleOp::ObjectPosition(ObjectPosition::BottomRight);
                object_right_bottom => StyleOp::ObjectPosition(ObjectPosition::BottomRight);

                // Flexbox
                flex_row => StyleOp::FlexDirection(FlexDirection::Row);
                flex_row_reverse => StyleOp::FlexDirection(FlexDirection::RowReverse);
                flex_col => StyleOp::FlexDirection(FlexDirection::Col);
                flex_col_reverse => StyleOp::FlexDirection(FlexDirection::ColReverse);
                flex_nowrap => StyleOp::FlexWrap(FlexWrap::Nowrap);
                flex_wrap => StyleOp::FlexWrap(FlexWrap::Wrap);
                flex_wrap_reverse => StyleOp::FlexWrap(FlexWrap::WrapReverse);
                basis_auto => StyleOp::FlexBasis(IssLength::Auto);
                basis_full => StyleOp::FlexBasis(IssLength::Full);
                basis_half => StyleOp::FlexBasis(IssLength::Fraction(1, 2));
                basis_third => StyleOp::FlexBasis(IssLength::Fraction(1, 3));
                basis_two_thirds => StyleOp::FlexBasis(IssLength::Fraction(2, 3));
                basis_quarter => StyleOp::FlexBasis(IssLength::Fraction(1, 4));
                basis_three_quarters => StyleOp::FlexBasis(IssLength::Fraction(3, 4));
                basis_3xs => StyleOp::FlexBasis(IssLength::Px(256.0));
                basis_2xs => StyleOp::FlexBasis(IssLength::Px(288.0));
                basis_xs => StyleOp::FlexBasis(IssLength::Px(320.0));
                basis_sm => StyleOp::FlexBasis(IssLength::Px(384.0));
                basis_md => StyleOp::FlexBasis(IssLength::Px(448.0));
                basis_lg => StyleOp::FlexBasis(IssLength::Px(512.0));
                basis_xl => StyleOp::FlexBasis(IssLength::Px(576.0));
                basis_2xl => StyleOp::FlexBasis(IssLength::Px(672.0));
                basis_3xl => StyleOp::FlexBasis(IssLength::Px(768.0));
                basis_4xl => StyleOp::FlexBasis(IssLength::Px(896.0));
                basis_5xl => StyleOp::FlexBasis(IssLength::Px(1024.0));
                basis_6xl => StyleOp::FlexBasis(IssLength::Px(1152.0));
                basis_7xl => StyleOp::FlexBasis(IssLength::Px(1280.0));
                grow => StyleOp::FlexGrow(1.0);
                grow_0 => StyleOp::FlexGrow(0.0);
                shrink => StyleOp::FlexShrink(1.0);
                shrink_0 => StyleOp::FlexShrink(0.0);
                order_first => StyleOp::Order(-9999);
                order_last => StyleOp::Order(9999);
                order_none => StyleOp::Order(0);

                // Grid templates & flow
                grid_cols_none => StyleOp::GridColsNone;
                grid_cols_subgrid => StyleOp::GridColsSubgrid;
                grid_rows_none => StyleOp::GridRowsNone;
                grid_rows_subgrid => StyleOp::GridRowsSubgrid;
                col_start_auto => StyleOp::GridColStart(GridLine::Auto);
                col_end_auto => StyleOp::GridColEnd(GridLine::Auto);
                row_start_auto => StyleOp::GridRowStart(GridLine::Auto);
                row_end_auto => StyleOp::GridRowEnd(GridLine::Auto);
                grid_flow_row => StyleOp::GridAutoFlow(GridAutoFlow::Row);
                grid_flow_col => StyleOp::GridAutoFlow(GridAutoFlow::Col);
                grid_flow_dense => StyleOp::GridAutoFlow(GridAutoFlow::Dense);
                grid_flow_row_dense => StyleOp::GridAutoFlow(GridAutoFlow::RowDense);
                grid_flow_col_dense => StyleOp::GridAutoFlow(GridAutoFlow::ColDense);
                auto_cols_auto => StyleOp::GridAutoColumns(CompactGridTrack::from_track(GridTrack::Auto));
                auto_cols_min => StyleOp::GridAutoColumns(CompactGridTrack::from_track(GridTrack::MinContent));
                auto_cols_max => StyleOp::GridAutoColumns(CompactGridTrack::from_track(GridTrack::MaxContent));
                auto_cols_fr => StyleOp::GridAutoColumns(CompactGridTrack::from_track(GridTrack::MinMax(GridTrackBound::Px(0.0), GridTrackBound::Fr(1.0))));
                auto_rows_auto => StyleOp::GridAutoRows(CompactGridTrack::from_track(GridTrack::Auto));
                auto_rows_min => StyleOp::GridAutoRows(CompactGridTrack::from_track(GridTrack::MinContent));
                auto_rows_max => StyleOp::GridAutoRows(CompactGridTrack::from_track(GridTrack::MaxContent));
                auto_rows_fr => StyleOp::GridAutoRows(CompactGridTrack::from_track(GridTrack::MinMax(GridTrackBound::Px(0.0), GridTrackBound::Fr(1.0))));

                // 2D Alignment
                justify_normal => StyleOp::JustifyContent(JustifyContent::Normal);
                justify_start => StyleOp::JustifyContent(JustifyContent::Start);
                justify_end => StyleOp::JustifyContent(JustifyContent::End);
                justify_center => StyleOp::JustifyContent(JustifyContent::Center);
                justify_between => StyleOp::JustifyContent(JustifyContent::Between);
                justify_around => StyleOp::JustifyContent(JustifyContent::Around);
                justify_evenly => StyleOp::JustifyContent(JustifyContent::Evenly);
                justify_stretch => StyleOp::JustifyContent(JustifyContent::Stretch);
                justify_items_start => StyleOp::JustifyItems(JustifyItems::Start);
                justify_items_end => StyleOp::JustifyItems(JustifyItems::End);
                justify_items_center => StyleOp::JustifyItems(JustifyItems::Center);
                justify_items_stretch => StyleOp::JustifyItems(JustifyItems::Stretch);
                justify_items_normal => StyleOp::JustifyItems(JustifyItems::Normal);
                justify_self_auto => StyleOp::JustifySelf(JustifySelf::Auto);
                justify_self_start => StyleOp::JustifySelf(JustifySelf::Start);
                justify_self_end => StyleOp::JustifySelf(JustifySelf::End);
                justify_self_center => StyleOp::JustifySelf(JustifySelf::Center);
                justify_self_stretch => StyleOp::JustifySelf(JustifySelf::Stretch);
                content_normal => StyleOp::AlignContent(AlignContent::Normal);
                content_center => StyleOp::AlignContent(AlignContent::Center);
                content_start => StyleOp::AlignContent(AlignContent::Start);
                content_end => StyleOp::AlignContent(AlignContent::End);
                content_between => StyleOp::AlignContent(AlignContent::Between);
                content_around => StyleOp::AlignContent(AlignContent::Around);
                content_evenly => StyleOp::AlignContent(AlignContent::Evenly);
                content_stretch => StyleOp::AlignContent(AlignContent::Stretch);
                content_baseline => StyleOp::AlignContent(AlignContent::Baseline);
                items_start => StyleOp::AlignItems(AlignItems::Start);
                items_end => StyleOp::AlignItems(AlignItems::End);
                items_center => StyleOp::AlignItems(AlignItems::Center);
                items_baseline => StyleOp::AlignItems(AlignItems::Baseline);
                items_stretch => StyleOp::AlignItems(AlignItems::Stretch);
                self_auto => StyleOp::AlignSelf(AlignSelf::Auto);
                self_start => StyleOp::AlignSelf(AlignSelf::Start);
                self_end => StyleOp::AlignSelf(AlignSelf::End);
                self_center => StyleOp::AlignSelf(AlignSelf::Center);
                self_stretch => StyleOp::AlignSelf(AlignSelf::Stretch);
                self_baseline => StyleOp::AlignSelf(AlignSelf::Baseline);

                // Overflow & Overscroll single-axis
                overflow_x_auto => StyleOp::OverflowX(Overflow::Auto);
                overflow_y_auto => StyleOp::OverflowY(Overflow::Auto);
                overflow_x_hidden => StyleOp::OverflowX(Overflow::Hidden);
                overflow_y_hidden => StyleOp::OverflowY(Overflow::Hidden);
                overflow_x_clip => StyleOp::OverflowX(Overflow::Clip);
                overflow_y_clip => StyleOp::OverflowY(Overflow::Clip);
                overflow_x_visible => StyleOp::OverflowX(Overflow::Visible);
                overflow_y_visible => StyleOp::OverflowY(Overflow::Visible);
                overflow_x_scroll => StyleOp::OverflowX(Overflow::Scroll);
                overflow_y_scroll => StyleOp::OverflowY(Overflow::Scroll);
                overscroll_x_auto => StyleOp::OverscrollX(OverscrollBehavior::Auto);
                overscroll_x_contain => StyleOp::OverscrollX(OverscrollBehavior::Contain);
                overscroll_x_none => StyleOp::OverscrollX(OverscrollBehavior::None);
                overscroll_y_auto => StyleOp::OverscrollY(OverscrollBehavior::Auto);
                overscroll_y_contain => StyleOp::OverscrollY(OverscrollBehavior::Contain);
                overscroll_y_none => StyleOp::OverscrollY(OverscrollBehavior::None);

                // Position & Z-Index
                pos_static => StyleOp::Position(Position::Static);
                relative => StyleOp::Position(Position::Relative);
                absolute => StyleOp::Position(Position::Absolute);
                fixed => StyleOp::Position(Position::Fixed);
                sticky => StyleOp::Position(Position::Sticky);
                top_half => StyleOp::PosTop(IssOffset::Fraction(1, 2));
                top_auto => StyleOp::PosTop(IssOffset::Auto);
                right_half => StyleOp::PosRight(IssOffset::Fraction(1, 2));
                right_auto => StyleOp::PosRight(IssOffset::Auto);
                bottom_half => StyleOp::PosBottom(IssOffset::Fraction(1, 2));
                bottom_auto => StyleOp::PosBottom(IssOffset::Auto);
                left_half => StyleOp::PosLeft(IssOffset::Fraction(1, 2));
                left_auto => StyleOp::PosLeft(IssOffset::Auto);
                start_auto => StyleOp::PosLeft(IssOffset::Auto);
                end_auto => StyleOp::PosRight(IssOffset::Auto);
                z_auto => StyleOp::ZIndex(ZIndex::Auto);
                z_0 => StyleOp::ZIndex(ZIndex::Value(0));
                z_10 => StyleOp::ZIndex(ZIndex::Value(10));
                z_20 => StyleOp::ZIndex(ZIndex::Value(20));
                z_30 => StyleOp::ZIndex(ZIndex::Value(30));
                z_40 => StyleOp::ZIndex(ZIndex::Value(40));
                z_50 => StyleOp::ZIndex(ZIndex::Value(50));
                neg_z_10 => StyleOp::ZIndex(ZIndex::Value(-10));
                neg_z_20 => StyleOp::ZIndex(ZIndex::Value(-20));
                neg_z_30 => StyleOp::ZIndex(ZIndex::Value(-30));
                neg_z_40 => StyleOp::ZIndex(ZIndex::Value(-40));
                neg_z_50 => StyleOp::ZIndex(ZIndex::Value(-50));

                // Ring & Divide
                ring => StyleOp::RingWidth(1.0);
                ring_0 => StyleOp::RingWidth(0.0);
                ring_1 => StyleOp::RingWidth(1.0);
                ring_2 => StyleOp::RingWidth(2.0);
                ring_4 => StyleOp::RingWidth(4.0);
                divide_y => StyleOp::DivideY(1.0);
                divide_y_0 => StyleOp::DivideY(0.0);
                divide_y_2 => StyleOp::DivideY(2.0);
                divide_y_4 => StyleOp::DivideY(4.0);
                divide_x => StyleOp::DivideX(1.0);
                divide_x_0 => StyleOp::DivideX(0.0);
                divide_x_2 => StyleOp::DivideX(2.0);
                divide_x_4 => StyleOp::DivideX(4.0);

                // Typography (#58..#89)
                text_xs => StyleOp::FontSize { px: 12.0, paired_lh_idx: 1 };
                text_sm => StyleOp::FontSize { px: 14.0, paired_lh_idx: 2 };
                text_base => StyleOp::FontSize { px: 16.0, paired_lh_idx: 3 };
                text_lg => StyleOp::FontSize { px: 18.0, paired_lh_idx: 4 };
                text_xl => StyleOp::FontSize { px: 20.0, paired_lh_idx: 4 };
                text_2xl => StyleOp::FontSize { px: 24.0, paired_lh_idx: 5 };
                text_3xl => StyleOp::FontSize { px: 30.0, paired_lh_idx: 6 };
                text_4xl => StyleOp::FontSize { px: 36.0, paired_lh_idx: 7 };
                text_5xl => StyleOp::FontSize { px: 48.0, paired_lh_idx: 8 };
                text_6xl => StyleOp::FontSize { px: 60.0, paired_lh_idx: 8 };
                text_7xl => StyleOp::FontSize { px: 72.0, paired_lh_idx: 8 };
                text_8xl => StyleOp::FontSize { px: 96.0, paired_lh_idx: 8 };
                text_9xl => StyleOp::FontSize { px: 128.0, paired_lh_idx: 8 };
                leading_none => StyleOp::LineHeight(LineHeight::Relative(1.0));
                leading_tight => StyleOp::LineHeight(LineHeight::Relative(1.25));
                leading_snug => StyleOp::LineHeight(LineHeight::Relative(1.375));
                leading_normal => StyleOp::LineHeight(LineHeight::Relative(1.5));
                leading_relaxed => StyleOp::LineHeight(LineHeight::Relative(1.625));
                leading_loose => StyleOp::LineHeight(LineHeight::Relative(2.0));
                font_thin => StyleOp::FontWeight(FontWeight::Thin);
                font_extralight => StyleOp::FontWeight(FontWeight::ExtraLight);
                font_light => StyleOp::FontWeight(FontWeight::Light);
                font_normal => StyleOp::FontWeight(FontWeight::Normal);
                font_medium => StyleOp::FontWeight(FontWeight::Medium);
                font_semibold => StyleOp::FontWeight(FontWeight::Semibold);
                font_bold => StyleOp::FontWeight(FontWeight::Bold);
                font_extrabold => StyleOp::FontWeight(FontWeight::ExtraBold);
                font_black => StyleOp::FontWeight(FontWeight::Black);
                font_sans => StyleOp::FontFamily(FontFamily::Sans);
                font_serif => StyleOp::FontFamily(FontFamily::Serif);
                font_mono => StyleOp::FontFamily(FontFamily::Mono);
                antialiased => StyleOp::FontSmoothing(FontSmoothing::Antialiased);
                subpixel_antialiased => StyleOp::FontSmoothing(FontSmoothing::Subpixel);
                italic => StyleOp::FontStyle(FontStyle::Italic);
                not_italic => StyleOp::FontStyle(FontStyle::Normal);
                font_stretch_ultra_condensed => StyleOp::FontStretch(FontStretch::UltraCondensed);
                font_stretch_extra_condensed => StyleOp::FontStretch(FontStretch::ExtraCondensed);
                font_stretch_condensed => StyleOp::FontStretch(FontStretch::Condensed);
                font_stretch_semi_condensed => StyleOp::FontStretch(FontStretch::SemiCondensed);
                font_stretch_normal => StyleOp::FontStretch(FontStretch::Normal);
                font_stretch_semi_expanded => StyleOp::FontStretch(FontStretch::SemiExpanded);
                font_stretch_expanded => StyleOp::FontStretch(FontStretch::Expanded);
                font_stretch_extra_expanded => StyleOp::FontStretch(FontStretch::ExtraExpanded);
                font_stretch_ultra_expanded => StyleOp::FontStretch(FontStretch::UltraExpanded);
                normal_nums => StyleOp::FontVariantNumeric(FontVariantNumeric::NORMAL);
                ordinal => StyleOp::FontVariantNumeric(FontVariantNumeric::ORDINAL);
                slashed_zero => StyleOp::FontVariantNumeric(FontVariantNumeric::SLASHED_ZERO);
                lining_nums => StyleOp::FontVariantNumeric(FontVariantNumeric::LINING_NUMS);
                oldstyle_nums => StyleOp::FontVariantNumeric(FontVariantNumeric::OLDSTYLE_NUMS);
                proportional_nums => StyleOp::FontVariantNumeric(FontVariantNumeric::PROPORTIONAL_NUMS);
                tabular_nums => StyleOp::FontVariantNumeric(FontVariantNumeric::TABULAR_NUMS);
                diagonal_fractions => StyleOp::FontVariantNumeric(FontVariantNumeric::DIAGONAL_FRACTIONS);
                stacked_fractions => StyleOp::FontVariantNumeric(FontVariantNumeric::STACKED_FRACTIONS);
                tracking_tighter => StyleOp::LetterSpacing(LetterSpacing::Em(-0.05));
                tracking_tight => StyleOp::LetterSpacing(LetterSpacing::Em(-0.025));
                tracking_normal => StyleOp::LetterSpacing(LetterSpacing::Em(0.0));
                tracking_wide => StyleOp::LetterSpacing(LetterSpacing::Em(0.025));
                tracking_wider => StyleOp::LetterSpacing(LetterSpacing::Em(0.05));
                tracking_widest => StyleOp::LetterSpacing(LetterSpacing::Em(0.1));
                line_clamp_1 => StyleOp::LineClamp(LineClamp::Lines(1));
                line_clamp_2 => StyleOp::LineClamp(LineClamp::Lines(2));
                line_clamp_3 => StyleOp::LineClamp(LineClamp::Lines(3));
                line_clamp_4 => StyleOp::LineClamp(LineClamp::Lines(4));
                line_clamp_5 => StyleOp::LineClamp(LineClamp::Lines(5));
                line_clamp_6 => StyleOp::LineClamp(LineClamp::Lines(6));
                line_clamp_none => StyleOp::LineClamp(LineClamp::None);
                list_none => StyleOp::ListStyleType(ListStyleType::None);
                list_disc => StyleOp::ListStyleType(ListStyleType::Disc);
                list_decimal => StyleOp::ListStyleType(ListStyleType::Decimal);
                list_inside => StyleOp::ListStylePosition(ListStylePosition::Inside);
                list_outside => StyleOp::ListStylePosition(ListStylePosition::Outside);
                list_image_none => StyleOp::ListStyleImage(ListStyleImage::None);
                text_left => StyleOp::TextAlign(TextAlign::Left);
                text_center => StyleOp::TextAlign(TextAlign::Center);
                text_right => StyleOp::TextAlign(TextAlign::Right);
                text_justify => StyleOp::TextAlign(TextAlign::Justify);
                text_start => StyleOp::TextAlign(TextAlign::Start);
                text_end => StyleOp::TextAlign(TextAlign::End);
                text_inherit => StyleOp::TextColorKeyword(TextColorKeyword::Inherit);
                text_current => StyleOp::TextColorKeyword(TextColorKeyword::Current);
                text_transparent => StyleOp::TextColor(IssColor::TRANSPARENT);
                underline => StyleOp::TextDecorationLine(TextDecorationLine::UNDERLINE);
                overline => StyleOp::TextDecorationLine(TextDecorationLine::OVERLINE);
                line_through => StyleOp::TextDecorationLine(TextDecorationLine::LINE_THROUGH);
                no_underline => StyleOp::TextDecorationLine(TextDecorationLine::NONE);
                decoration_inherit => StyleOp::TextDecorationColor(DecorationColor::Inherit);
                decoration_current => StyleOp::TextDecorationColor(DecorationColor::Current);
                decoration_transparent => StyleOp::TextDecorationColor(DecorationColor::Color(IssColor::TRANSPARENT));
                decoration_solid => StyleOp::TextDecorationStyle(TextDecorationStyle::Solid);
                decoration_double => StyleOp::TextDecorationStyle(TextDecorationStyle::Double);
                decoration_dotted => StyleOp::TextDecorationStyle(TextDecorationStyle::Dotted);
                decoration_dashed => StyleOp::TextDecorationStyle(TextDecorationStyle::Dashed);
                decoration_wavy => StyleOp::TextDecorationStyle(TextDecorationStyle::Wavy);
                decoration_auto => StyleOp::TextDecorationThickness(TextDecorationThickness::Auto);
                decoration_from_font => StyleOp::TextDecorationThickness(TextDecorationThickness::FromFont);
                decoration_0 => StyleOp::TextDecorationThickness(TextDecorationThickness::Px(0.0));
                decoration_1 => StyleOp::TextDecorationThickness(TextDecorationThickness::Px(1.0));
                decoration_2 => StyleOp::TextDecorationThickness(TextDecorationThickness::Px(2.0));
                decoration_4 => StyleOp::TextDecorationThickness(TextDecorationThickness::Px(4.0));
                decoration_8 => StyleOp::TextDecorationThickness(TextDecorationThickness::Px(8.0));
                underline_offset_auto => StyleOp::TextUnderlineOffset(TextUnderlineOffset::Auto);
                underline_offset_0 => StyleOp::TextUnderlineOffset(TextUnderlineOffset::Px(0.0));
                underline_offset_1 => StyleOp::TextUnderlineOffset(TextUnderlineOffset::Px(1.0));
                underline_offset_2 => StyleOp::TextUnderlineOffset(TextUnderlineOffset::Px(2.0));
                underline_offset_4 => StyleOp::TextUnderlineOffset(TextUnderlineOffset::Px(4.0));
                underline_offset_8 => StyleOp::TextUnderlineOffset(TextUnderlineOffset::Px(8.0));
                uppercase => StyleOp::TextTransform(TextTransform::Uppercase);
                lowercase => StyleOp::TextTransform(TextTransform::Lowercase);
                capitalize => StyleOp::TextTransform(TextTransform::Capitalize);
                normal_case => StyleOp::TextTransform(TextTransform::None);
                text_ellipsis => StyleOp::TextOverflow(TextOverflow::Ellipsis);
                text_clip => StyleOp::TextOverflow(TextOverflow::Clip);
                text_wrap => StyleOp::TextWrap(TextWrap::Wrap);
                text_nowrap => StyleOp::TextWrap(TextWrap::Nowrap);
                text_balance => StyleOp::TextWrap(TextWrap::Balance);
                text_pretty => StyleOp::TextWrap(TextWrap::Pretty);
                tab_size_0 => StyleOp::TabSize(0);
                tab_size_2 => StyleOp::TabSize(2);
                tab_size_4 => StyleOp::TabSize(4);
                tab_size_8 => StyleOp::TabSize(8);
                align_baseline => StyleOp::VerticalAlign(VerticalAlign::Baseline);
                align_top => StyleOp::VerticalAlign(VerticalAlign::Top);
                align_middle => StyleOp::VerticalAlign(VerticalAlign::Middle);
                align_bottom => StyleOp::VerticalAlign(VerticalAlign::Bottom);
                align_text_top => StyleOp::VerticalAlign(VerticalAlign::TextTop);
                align_text_bottom => StyleOp::VerticalAlign(VerticalAlign::TextBottom);
                align_sub => StyleOp::VerticalAlign(VerticalAlign::Sub);
                align_super => StyleOp::VerticalAlign(VerticalAlign::Super);
                whitespace_normal => StyleOp::WhiteSpace(WhiteSpace::Normal);
                whitespace_nowrap => StyleOp::WhiteSpace(WhiteSpace::Nowrap);
                whitespace_pre => StyleOp::WhiteSpace(WhiteSpace::Pre);
                whitespace_pre_line => StyleOp::WhiteSpace(WhiteSpace::PreLine);
                whitespace_pre_wrap => StyleOp::WhiteSpace(WhiteSpace::PreWrap);
                whitespace_break_spaces => StyleOp::WhiteSpace(WhiteSpace::BreakSpaces);
                truncate => StyleOp::Truncate;
                text_truncate => StyleOp::Truncate;
                break_normal => StyleOp::WordBreak(WordBreak::Normal);
                break_all => StyleOp::WordBreak(WordBreak::All);
                break_keep => StyleOp::WordBreak(WordBreak::Keep);
                wrap_normal => StyleOp::OverflowWrap(OverflowWrap::Normal);
                wrap_break_word => StyleOp::OverflowWrap(OverflowWrap::BreakWord);
                break_words => StyleOp::OverflowWrap(OverflowWrap::BreakWord);
                wrap_anywhere => StyleOp::OverflowWrap(OverflowWrap::Anywhere);
                hyphens_none => StyleOp::Hyphens(Hyphens::None);
                hyphens_manual => StyleOp::Hyphens(Hyphens::Manual);
                hyphens_auto => StyleOp::Hyphens(Hyphens::Auto);
                content_none => StyleOp::ContentValue(ContentValue::None);

                // Section 8: Effects (#106..#119)
                shadow_none => StyleOp::Shadow(ShadowPreset::None);
                shadow_2xs => StyleOp::Shadow(ShadowPreset::TwoXs);
                shadow_xs => StyleOp::Shadow(ShadowPreset::Xs);
                shadow_sm => StyleOp::Shadow(ShadowPreset::Sm);
                shadow_md => StyleOp::Shadow(ShadowPreset::Md);
                shadow_lg => StyleOp::Shadow(ShadowPreset::Lg);
                shadow_xl => StyleOp::Shadow(ShadowPreset::Xl);
                shadow_2xl => StyleOp::Shadow(ShadowPreset::TwoXl);
                shadow_initial => StyleOp::ShadowColor(ShadowColor::Initial);
                shadow_inherit => StyleOp::ShadowColor(ShadowColor::Inherit);
                shadow_current => StyleOp::ShadowColor(ShadowColor::Current);
                shadow_transparent => StyleOp::ShadowColor(ShadowColor::Color(IssColor::TRANSPARENT));
                inset_shadow_none => StyleOp::InsetShadow(InsetShadowPreset::None);
                inset_shadow_2xs => StyleOp::InsetShadow(InsetShadowPreset::TwoXs);
                inset_shadow_xs => StyleOp::InsetShadow(InsetShadowPreset::Xs);
                inset_shadow_sm => StyleOp::InsetShadow(InsetShadowPreset::Sm);
                inset_shadow_initial => StyleOp::InsetShadowColor(ShadowColor::Initial);
                inset_shadow_inherit => StyleOp::InsetShadowColor(ShadowColor::Inherit);
                inset_shadow_current => StyleOp::InsetShadowColor(ShadowColor::Current);
                inset_shadow_transparent => StyleOp::InsetShadowColor(ShadowColor::Color(IssColor::TRANSPARENT));
                ring_inset => StyleOp::RingInset;
                ring_inherit => StyleOp::RingColorKeyword(BorderColorKeyword::Inherit);
                ring_current => StyleOp::RingColorKeyword(BorderColorKeyword::Current);
                ring_transparent => StyleOp::RingColor(IssColor::TRANSPARENT);
                inset_ring => StyleOp::InsetRingWidth(1.0);
                inset_ring_0 => StyleOp::InsetRingWidth(0.0);
                inset_ring_1 => StyleOp::InsetRingWidth(1.0);
                inset_ring_2 => StyleOp::InsetRingWidth(2.0);
                inset_ring_4 => StyleOp::InsetRingWidth(4.0);
                inset_ring_8 => StyleOp::InsetRingWidth(8.0);
                inset_ring_inherit => StyleOp::InsetRingColor(ShadowColor::Inherit);
                inset_ring_current => StyleOp::InsetRingColor(ShadowColor::Current);
                inset_ring_transparent => StyleOp::InsetRingColor(ShadowColor::Color(IssColor::TRANSPARENT));
                text_shadow_none => StyleOp::TextShadow(TextShadowPreset::None);
                text_shadow_2xs => StyleOp::TextShadow(TextShadowPreset::TwoXs);
                text_shadow_xs => StyleOp::TextShadow(TextShadowPreset::Xs);
                text_shadow_sm => StyleOp::TextShadow(TextShadowPreset::Sm);
                text_shadow_md => StyleOp::TextShadow(TextShadowPreset::Md);
                text_shadow_lg => StyleOp::TextShadow(TextShadowPreset::Lg);
                text_shadow_initial => StyleOp::TextShadowColor(ShadowColor::Initial);
                text_shadow_inherit => StyleOp::TextShadowColor(ShadowColor::Inherit);
                text_shadow_current => StyleOp::TextShadowColor(ShadowColor::Current);
                text_shadow_transparent => StyleOp::TextShadowColor(ShadowColor::Color(IssColor::TRANSPARENT));
                mix_blend_normal => StyleOp::MixBlendMode(MixBlendMode::Normal);
                mix_blend_multiply => StyleOp::MixBlendMode(MixBlendMode::Multiply);
                mix_blend_screen => StyleOp::MixBlendMode(MixBlendMode::Screen);
                mix_blend_overlay => StyleOp::MixBlendMode(MixBlendMode::Overlay);
                mix_blend_darken => StyleOp::MixBlendMode(MixBlendMode::Darken);
                mix_blend_lighten => StyleOp::MixBlendMode(MixBlendMode::Lighten);
                mix_blend_color_dodge => StyleOp::MixBlendMode(MixBlendMode::ColorDodge);
                mix_blend_color_burn => StyleOp::MixBlendMode(MixBlendMode::ColorBurn);
                mix_blend_hard_light => StyleOp::MixBlendMode(MixBlendMode::HardLight);
                mix_blend_soft_light => StyleOp::MixBlendMode(MixBlendMode::SoftLight);
                mix_blend_difference => StyleOp::MixBlendMode(MixBlendMode::Difference);
                mix_blend_exclusion => StyleOp::MixBlendMode(MixBlendMode::Exclusion);
                mix_blend_hue => StyleOp::MixBlendMode(MixBlendMode::Hue);
                mix_blend_saturation => StyleOp::MixBlendMode(MixBlendMode::Saturation);
                mix_blend_color => StyleOp::MixBlendMode(MixBlendMode::Color);
                mix_blend_luminosity => StyleOp::MixBlendMode(MixBlendMode::Luminosity);
                mix_blend_plus_darker => StyleOp::MixBlendMode(MixBlendMode::PlusDarker);
                mix_blend_plus_lighter => StyleOp::MixBlendMode(MixBlendMode::PlusLighter);
                bg_blend_normal => StyleOp::BgBlendMode(BgBlendMode::Normal);
                bg_blend_multiply => StyleOp::BgBlendMode(BgBlendMode::Multiply);
                bg_blend_screen => StyleOp::BgBlendMode(BgBlendMode::Screen);
                bg_blend_overlay => StyleOp::BgBlendMode(BgBlendMode::Overlay);
                bg_blend_darken => StyleOp::BgBlendMode(BgBlendMode::Darken);
                bg_blend_lighten => StyleOp::BgBlendMode(BgBlendMode::Lighten);
                bg_blend_color_dodge => StyleOp::BgBlendMode(BgBlendMode::ColorDodge);
                bg_blend_color_burn => StyleOp::BgBlendMode(BgBlendMode::ColorBurn);
                bg_blend_hard_light => StyleOp::BgBlendMode(BgBlendMode::HardLight);
                bg_blend_soft_light => StyleOp::BgBlendMode(BgBlendMode::SoftLight);
                bg_blend_difference => StyleOp::BgBlendMode(BgBlendMode::Difference);
                bg_blend_exclusion => StyleOp::BgBlendMode(BgBlendMode::Exclusion);
                bg_blend_hue => StyleOp::BgBlendMode(BgBlendMode::Hue);
                bg_blend_saturation => StyleOp::BgBlendMode(BgBlendMode::Saturation);
                bg_blend_color => StyleOp::BgBlendMode(BgBlendMode::Color);
                bg_blend_luminosity => StyleOp::BgBlendMode(BgBlendMode::Luminosity);
                mask_clip_border => StyleOp::MaskClip(MaskClip::Border);
                mask_clip_padding => StyleOp::MaskClip(MaskClip::Padding);
                mask_clip_content => StyleOp::MaskClip(MaskClip::Content);
                mask_clip_fill => StyleOp::MaskClip(MaskClip::Fill);
                mask_clip_stroke => StyleOp::MaskClip(MaskClip::Stroke);
                mask_clip_view => StyleOp::MaskClip(MaskClip::View);
                mask_no_clip => StyleOp::MaskClip(MaskClip::NoClip);
                mask_add => StyleOp::MaskComposite(MaskComposite::Add);
                mask_subtract => StyleOp::MaskComposite(MaskComposite::Subtract);
                mask_intersect => StyleOp::MaskComposite(MaskComposite::Intersect);
                mask_exclude => StyleOp::MaskComposite(MaskComposite::Exclude);
                mask_alpha => StyleOp::MaskMode(MaskMode::Alpha);
                mask_luminance => StyleOp::MaskMode(MaskMode::Luminance);
                mask_match => StyleOp::MaskMode(MaskMode::MatchSource);
                mask_origin_border => StyleOp::MaskOrigin(MaskOrigin::Border);
                mask_origin_padding => StyleOp::MaskOrigin(MaskOrigin::Padding);
                mask_origin_content => StyleOp::MaskOrigin(MaskOrigin::Content);
                mask_origin_fill => StyleOp::MaskOrigin(MaskOrigin::Fill);
                mask_origin_stroke => StyleOp::MaskOrigin(MaskOrigin::Stroke);
                mask_origin_view => StyleOp::MaskOrigin(MaskOrigin::View);
                mask_top_left => StyleOp::MaskPosPreset(BgPositionPreset::TopLeft);
                mask_top => StyleOp::MaskPosPreset(BgPositionPreset::Top);
                mask_top_right => StyleOp::MaskPosPreset(BgPositionPreset::TopRight);
                mask_left => StyleOp::MaskPosPreset(BgPositionPreset::Left);
                mask_center => StyleOp::MaskPosPreset(BgPositionPreset::Center);
                mask_right => StyleOp::MaskPosPreset(BgPositionPreset::Right);
                mask_bottom_left => StyleOp::MaskPosPreset(BgPositionPreset::BottomLeft);
                mask_bottom => StyleOp::MaskPosPreset(BgPositionPreset::Bottom);
                mask_bottom_right => StyleOp::MaskPosPreset(BgPositionPreset::BottomRight);
                mask_repeat => StyleOp::MaskRepeat(MaskRepeat::Repeat);
                mask_no_repeat => StyleOp::MaskRepeat(MaskRepeat::NoRepeat);
                mask_repeat_x => StyleOp::MaskRepeat(MaskRepeat::RepeatX);
                mask_repeat_y => StyleOp::MaskRepeat(MaskRepeat::RepeatY);
                mask_repeat_space => StyleOp::MaskRepeat(MaskRepeat::Space);
                mask_repeat_round => StyleOp::MaskRepeat(MaskRepeat::Round);
                mask_auto => StyleOp::MaskSizePreset(BgSizePreset::Auto);
                mask_cover => StyleOp::MaskSizePreset(BgSizePreset::Cover);
                mask_contain => StyleOp::MaskSizePreset(BgSizePreset::Contain);
                mask_type_alpha => StyleOp::MaskType(MaskType::Alpha);
                mask_type_luminance => StyleOp::MaskType(MaskType::Luminance);
                mask_none => StyleOp::MaskNone;
                mask_linear => StyleOp::MaskLinearAngle(0.0);
                mask_radial => StyleOp::MaskRadial;
                mask_conic => StyleOp::MaskConicAngle(0.0);
                mask_circle => StyleOp::MaskRadialShape(RadialShape::Circle);
                mask_ellipse => StyleOp::MaskRadialShape(RadialShape::Ellipse);
                mask_radial_circle => StyleOp::MaskRadialShape(RadialShape::Circle);
                mask_radial_ellipse => StyleOp::MaskRadialShape(RadialShape::Ellipse);
                mask_radial_closest_side => StyleOp::MaskRadialExtent(RadialExtent::ClosestSide);
                mask_radial_farthest_side => StyleOp::MaskRadialExtent(RadialExtent::FarthestSide);
                mask_radial_closest_corner => StyleOp::MaskRadialExtent(RadialExtent::ClosestCorner);
                mask_radial_farthest_corner => StyleOp::MaskRadialExtent(RadialExtent::FarthestCorner);

                // Section 10: Tables (#140..#143)
                border_collapse => StyleOp::BorderCollapse(BorderCollapse::Collapse);
                border_separate => StyleOp::BorderCollapse(BorderCollapse::Separate);
                table_auto => StyleOp::TableLayout(TableLayout::Auto);
                table_fixed => StyleOp::TableLayout(TableLayout::Fixed);
                caption_top => StyleOp::CaptionSide(CaptionSide::Top);
                caption_bottom => StyleOp::CaptionSide(CaptionSide::Bottom);

                // Section 12: Transforms & Zoom (#150..#160)
                backface_visible => StyleOp::BackfaceVisibility(BackfaceVisibility::Visible);
                backface_hidden => StyleOp::BackfaceVisibility(BackfaceVisibility::Hidden);
                perspective_dramatic => StyleOp::Perspective(100.0);
                perspective_near => StyleOp::Perspective(300.0);
                perspective_normal => StyleOp::Perspective(500.0);
                perspective_midrange => StyleOp::Perspective(800.0);
                perspective_distant => StyleOp::Perspective(1200.0);
                perspective_none => StyleOp::PerspectiveNone;
                perspective_origin_center => StyleOp::PerspectiveOriginPreset(BgPositionPreset::Center);
                perspective_origin_top => StyleOp::PerspectiveOriginPreset(BgPositionPreset::Top);
                perspective_origin_top_right => StyleOp::PerspectiveOriginPreset(BgPositionPreset::TopRight);
                perspective_origin_right => StyleOp::PerspectiveOriginPreset(BgPositionPreset::Right);
                perspective_origin_bottom_right => StyleOp::PerspectiveOriginPreset(BgPositionPreset::BottomRight);
                perspective_origin_bottom => StyleOp::PerspectiveOriginPreset(BgPositionPreset::Bottom);
                perspective_origin_bottom_left => StyleOp::PerspectiveOriginPreset(BgPositionPreset::BottomLeft);
                perspective_origin_left => StyleOp::PerspectiveOriginPreset(BgPositionPreset::Left);
                perspective_origin_top_left => StyleOp::PerspectiveOriginPreset(BgPositionPreset::TopLeft);
                rotate_none => StyleOp::RotateNone;
                scale_none => StyleOp::ScaleNone;
                scale_3d => StyleOp::Scale3d;
                transform_none => StyleOp::TransformNone;
                transform_gpu => StyleOp::TransformGpu;
                transform_cpu => StyleOp::TransformCpu;
                transform_3d => StyleOp::TransformStyle(TransformStyle::Preserve3d);
                transform_flat => StyleOp::TransformStyle(TransformStyle::Flat);
                origin_center => StyleOp::TransformOriginPreset(BgPositionPreset::Center);
                origin_top => StyleOp::TransformOriginPreset(BgPositionPreset::Top);
                origin_top_right => StyleOp::TransformOriginPreset(BgPositionPreset::TopRight);
                origin_right => StyleOp::TransformOriginPreset(BgPositionPreset::Right);
                origin_bottom_right => StyleOp::TransformOriginPreset(BgPositionPreset::BottomRight);
                origin_bottom => StyleOp::TransformOriginPreset(BgPositionPreset::Bottom);
                origin_bottom_left => StyleOp::TransformOriginPreset(BgPositionPreset::BottomLeft);
                origin_left => StyleOp::TransformOriginPreset(BgPositionPreset::Left);
                origin_top_left => StyleOp::TransformOriginPreset(BgPositionPreset::TopLeft);
                translate_none => StyleOp::TranslateNone;
                translate_3d => StyleOp::Translate3d;
                translate_full => StyleOp::Translate(BgCoord::Percent(100.0));
                translate_x_full => StyleOp::TranslateX(BgCoord::Percent(100.0));
                translate_y_full => StyleOp::TranslateY(BgCoord::Percent(100.0));
                translate_px => StyleOp::Translate(BgCoord::Px(1.0));
                translate_x_px_1 => StyleOp::TranslateX(BgCoord::Px(1.0));
                translate_y_px_1 => StyleOp::TranslateY(BgCoord::Px(1.0));
                zoom_normal => StyleOp::ZoomNormal;
            }

            op2_fns! {
                col_auto => StyleOp::GridColStart(GridLine::Auto), StyleOp::GridColEnd(GridLine::Auto);
                col_span_full => StyleOp::GridColStart(GridLine::Line(1)), StyleOp::GridColEnd(GridLine::Line(-1));
                row_auto => StyleOp::GridRowStart(GridLine::Auto), StyleOp::GridRowEnd(GridLine::Auto);
                row_span_full => StyleOp::GridRowStart(GridLine::Line(1)), StyleOp::GridRowEnd(GridLine::Line(-1));

                place_content_center => StyleOp::AlignContent(AlignContent::Center), StyleOp::JustifyContent(JustifyContent::Center);
                place_content_start => StyleOp::AlignContent(AlignContent::Start), StyleOp::JustifyContent(JustifyContent::Start);
                place_content_end => StyleOp::AlignContent(AlignContent::End), StyleOp::JustifyContent(JustifyContent::End);
                place_content_between => StyleOp::AlignContent(AlignContent::Between), StyleOp::JustifyContent(JustifyContent::Between);
                place_content_around => StyleOp::AlignContent(AlignContent::Around), StyleOp::JustifyContent(JustifyContent::Around);
                place_content_evenly => StyleOp::AlignContent(AlignContent::Evenly), StyleOp::JustifyContent(JustifyContent::Evenly);
                place_content_baseline => StyleOp::AlignContent(AlignContent::Baseline), StyleOp::JustifyContent(JustifyContent::Start);
                place_content_stretch => StyleOp::AlignContent(AlignContent::Stretch), StyleOp::JustifyContent(JustifyContent::Stretch);

                place_items_start => StyleOp::AlignItems(AlignItems::Start), StyleOp::JustifyItems(JustifyItems::Start);
                place_items_end => StyleOp::AlignItems(AlignItems::End), StyleOp::JustifyItems(JustifyItems::End);
                place_items_center => StyleOp::AlignItems(AlignItems::Center), StyleOp::JustifyItems(JustifyItems::Center);
                place_items_baseline => StyleOp::AlignItems(AlignItems::Baseline), StyleOp::JustifyItems(JustifyItems::Start);
                place_items_stretch => StyleOp::AlignItems(AlignItems::Stretch), StyleOp::JustifyItems(JustifyItems::Stretch);

                place_self_auto => StyleOp::AlignSelf(AlignSelf::Auto), StyleOp::JustifySelf(JustifySelf::Auto);
                place_self_start => StyleOp::AlignSelf(AlignSelf::Start), StyleOp::JustifySelf(JustifySelf::Start);
                place_self_end => StyleOp::AlignSelf(AlignSelf::End), StyleOp::JustifySelf(JustifySelf::End);
                place_self_center => StyleOp::AlignSelf(AlignSelf::Center), StyleOp::JustifySelf(JustifySelf::Center);
                place_self_stretch => StyleOp::AlignSelf(AlignSelf::Stretch), StyleOp::JustifySelf(JustifySelf::Stretch);

                overflow_hidden => StyleOp::OverflowX(Overflow::Hidden), StyleOp::OverflowY(Overflow::Hidden);
                overflow_clip => StyleOp::OverflowX(Overflow::Clip), StyleOp::OverflowY(Overflow::Clip);
                overflow_visible => StyleOp::OverflowX(Overflow::Visible), StyleOp::OverflowY(Overflow::Visible);
                overflow_auto => StyleOp::OverflowX(Overflow::Auto), StyleOp::OverflowY(Overflow::Auto);
                overflow_scroll => StyleOp::OverflowX(Overflow::Scroll), StyleOp::OverflowY(Overflow::Scroll);
                overscroll_auto => StyleOp::OverscrollX(OverscrollBehavior::Auto), StyleOp::OverscrollY(OverscrollBehavior::Auto);
                overscroll_contain => StyleOp::OverscrollX(OverscrollBehavior::Contain), StyleOp::OverscrollY(OverscrollBehavior::Contain);
                overscroll_none => StyleOp::OverscrollX(OverscrollBehavior::None), StyleOp::OverscrollY(OverscrollBehavior::None);

                inset_x_0 => StyleOp::PosLeft(IssOffset::Px(0.0)), StyleOp::PosRight(IssOffset::Px(0.0));
                inset_x_auto => StyleOp::PosLeft(IssOffset::Auto), StyleOp::PosRight(IssOffset::Auto);
                inset_y_0 => StyleOp::PosTop(IssOffset::Px(0.0)), StyleOp::PosBottom(IssOffset::Px(0.0));
                inset_y_auto => StyleOp::PosTop(IssOffset::Auto), StyleOp::PosBottom(IssOffset::Auto);
            }

            // Parameterized builders
            #[inline] pub fn aspect_ratio(mut self, w: impl Px, h: impl Px) -> Self { self.push_op(StyleOp::AspectRatio(AspectRatio::Ratio(w.to_px_raw(), h.to_px_raw()))); self }
            #[inline] pub fn columns(mut self, count: u16) -> Self { self.push_op(StyleOp::Columns(Columns::Count(count.max(1)))); self }
            #[inline] pub fn columns_width(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Columns(Columns::Width(px.to_px_raw()))); self }
            #[inline] pub fn basis(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::FlexBasis(IssLength::Px(u.to_px()))); self }
            #[inline] pub fn basis_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::FlexBasis(IssLength::Px(px.to_px_raw()))); self }
            #[inline] pub fn basis_frac(mut self, n: u16, d: u16) -> Self { self.push_op(StyleOp::FlexBasis(IssLength::Fraction(n, d))); self }
            #[inline] pub fn basis_percent(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::FlexBasis(IssLength::Percent(pct.to_px_raw()))); self }

            #[inline] pub fn flex_1(mut self) -> Self { self.push_op(StyleOp::FlexGrow(1.0)); self.push_op(StyleOp::FlexShrink(1.0)); self.push_op(StyleOp::FlexBasis(IssLength::Percent(0.0))); self }
            #[inline] pub fn flex_auto(mut self) -> Self { self.push_op(StyleOp::FlexGrow(1.0)); self.push_op(StyleOp::FlexShrink(1.0)); self.push_op(StyleOp::FlexBasis(IssLength::Auto)); self }
            #[inline] pub fn flex_initial(mut self) -> Self { self.push_op(StyleOp::FlexGrow(0.0)); self.push_op(StyleOp::FlexShrink(1.0)); self.push_op(StyleOp::FlexBasis(IssLength::Auto)); self }
            #[inline] pub fn flex_none(mut self) -> Self { self.push_op(StyleOp::FlexGrow(0.0)); self.push_op(StyleOp::FlexShrink(0.0)); self.push_op(StyleOp::FlexBasis(IssLength::Auto)); self }
            #[inline] pub fn flex_num(mut self, n: impl Px) -> Self { self.push_op(StyleOp::FlexGrow(n.to_px_raw())); self.push_op(StyleOp::FlexShrink(1.0)); self.push_op(StyleOp::FlexBasis(IssLength::Percent(0.0))); self }
            #[inline] pub fn flex_shorthand(mut self, g: impl Px, s: impl Px, b: IssLength) -> Self { self.push_op(StyleOp::FlexGrow(g.to_px_raw())); self.push_op(StyleOp::FlexShrink(s.to_px_raw())); self.push_op(StyleOp::FlexBasis(b)); self }
            #[inline] pub fn grow_n(mut self, n: impl Px) -> Self { self.push_op(StyleOp::FlexGrow(n.to_px_raw())); self }
            #[inline] pub fn shrink_n(mut self, n: impl Px) -> Self { self.push_op(StyleOp::FlexShrink(n.to_px_raw())); self }
            #[inline] pub fn order(mut self, n: i32) -> Self { self.push_op(StyleOp::Order(n)); self }

            #[inline] pub fn grid_cols(mut self, cols: u8) -> Self { self.push_op(StyleOp::GridColsRepeat(cols)); self }
            #[inline] pub fn grid_cols_tracks(mut self, tracks: &[GridTrack]) -> Self {
                self.push_op(StyleOp::GridColsResetTracks);
                for &t in tracks.iter().take(crate::MAX_GRID_TRACKS) {
                    self.push_op(StyleOp::GridColsPushTrack(CompactGridTrack::from_track(t)));
                }
                self
            }
            #[inline] pub fn grid_cols_template(mut self, tpl: GridTemplate) -> Self {
                match tpl {
                    GridTemplate::None => self.push_op(StyleOp::GridColsNone),
                    GridTemplate::Subgrid => self.push_op(StyleOp::GridColsSubgrid),
                    GridTemplate::RepeatEqual(n) => self.push_op(StyleOp::GridColsRepeat(n)),
                    GridTemplate::Tracks { tracks, len } => {
                        self.push_op(StyleOp::GridColsResetTracks);
                        for &t in tracks.iter().take(len as usize) {
                            self.push_op(StyleOp::GridColsPushTrack(t));
                        }
                    }
                }
                self
            }
            #[inline] pub fn grid_rows(mut self, rows: u8) -> Self { self.push_op(StyleOp::GridRowsRepeat(rows)); self }
            #[inline] pub fn grid_rows_tracks(mut self, tracks: &[GridTrack]) -> Self {
                self.push_op(StyleOp::GridRowsResetTracks);
                for &t in tracks.iter().take(crate::MAX_GRID_TRACKS) {
                    self.push_op(StyleOp::GridRowsPushTrack(CompactGridTrack::from_track(t)));
                }
                self
            }
            #[inline] pub fn grid_rows_template(mut self, tpl: GridTemplate) -> Self {
                match tpl {
                    GridTemplate::None => self.push_op(StyleOp::GridRowsNone),
                    GridTemplate::Subgrid => self.push_op(StyleOp::GridRowsSubgrid),
                    GridTemplate::RepeatEqual(n) => self.push_op(StyleOp::GridRowsRepeat(n)),
                    GridTemplate::Tracks { tracks, len } => {
                        self.push_op(StyleOp::GridRowsResetTracks);
                        for &t in tracks.iter().take(len as usize) {
                            self.push_op(StyleOp::GridRowsPushTrack(t));
                        }
                    }
                }
                self
            }
            #[inline] pub fn col_span(mut self, n: u16) -> Self { let s = n.max(1); self.push_op(StyleOp::GridColStart(GridLine::Span(s))); self.push_op(StyleOp::GridColEnd(GridLine::Span(s))); self }
            #[inline] pub fn col_start(mut self, line: i16) -> Self { self.push_op(StyleOp::GridColStart(GridLine::Line(line))); self }
            #[inline] pub fn col_end(mut self, line: i16) -> Self { self.push_op(StyleOp::GridColEnd(GridLine::Line(line))); self }
            #[inline] pub fn col_lines(mut self, s: GridLine, e: GridLine) -> Self { self.push_op(StyleOp::GridColStart(s)); self.push_op(StyleOp::GridColEnd(e)); self }
            #[inline] pub fn row_span(mut self, n: u16) -> Self { let s = n.max(1); self.push_op(StyleOp::GridRowStart(GridLine::Span(s))); self.push_op(StyleOp::GridRowEnd(GridLine::Span(s))); self }
            #[inline] pub fn row_start(mut self, line: i16) -> Self { self.push_op(StyleOp::GridRowStart(GridLine::Line(line))); self }
            #[inline] pub fn row_end(mut self, line: i16) -> Self { self.push_op(StyleOp::GridRowEnd(GridLine::Line(line))); self }
            #[inline] pub fn row_lines(mut self, s: GridLine, e: GridLine) -> Self { self.push_op(StyleOp::GridRowStart(s)); self.push_op(StyleOp::GridRowEnd(e)); self }
            #[inline] pub fn auto_cols(mut self, track: GridTrack) -> Self { self.push_op(StyleOp::GridAutoColumns(CompactGridTrack::from_track(track))); self }
            #[inline] pub fn auto_cols_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::GridAutoColumns(CompactGridTrack::from_track(GridTrack::Px(px.to_px_raw())))); self }
            #[inline] pub fn auto_rows(mut self, track: GridTrack) -> Self { self.push_op(StyleOp::GridAutoRows(CompactGridTrack::from_track(track))); self }
            #[inline] pub fn auto_rows_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::GridAutoRows(CompactGridTrack::from_track(GridTrack::Px(px.to_px_raw())))); self }

            // Inset & offsets
            #[inline] pub fn inset_0(mut self) -> Self { let o = IssOffset::Px(0.0); self.push_op(StyleOp::PosTop(o)); self.push_op(StyleOp::PosRight(o)); self.push_op(StyleOp::PosBottom(o)); self.push_op(StyleOp::PosLeft(o)); self }
            #[inline] pub fn inset_auto(mut self) -> Self { let o = IssOffset::Auto; self.push_op(StyleOp::PosTop(o)); self.push_op(StyleOp::PosRight(o)); self.push_op(StyleOp::PosBottom(o)); self.push_op(StyleOp::PosLeft(o)); self }
            #[inline] pub fn inset(mut self, u: impl TwUnit) -> Self { let o = IssOffset::Px(u.to_px()); self.push_op(StyleOp::PosTop(o)); self.push_op(StyleOp::PosRight(o)); self.push_op(StyleOp::PosBottom(o)); self.push_op(StyleOp::PosLeft(o)); self }
            #[inline] pub fn inset_px(mut self, px: impl Px) -> Self { let o = IssOffset::Px(px.to_px_raw()); self.push_op(StyleOp::PosTop(o)); self.push_op(StyleOp::PosRight(o)); self.push_op(StyleOp::PosBottom(o)); self.push_op(StyleOp::PosLeft(o)); self }
            #[inline] pub fn inset_frac(mut self, n: i16, d: u16) -> Self { let o = IssOffset::Fraction(n, d); self.push_op(StyleOp::PosTop(o)); self.push_op(StyleOp::PosRight(o)); self.push_op(StyleOp::PosBottom(o)); self.push_op(StyleOp::PosLeft(o)); self }
            #[inline] pub fn inset_half(self) -> Self { self.inset_frac(1, 2) }
            #[inline] pub fn inset_x(mut self, u: impl TwUnit) -> Self { let o = IssOffset::Px(u.to_px()); self.push_op(StyleOp::PosLeft(o)); self.push_op(StyleOp::PosRight(o)); self }
            #[inline] pub fn inset_x_frac(mut self, n: i16, d: u16) -> Self { let o = IssOffset::Fraction(n, d); self.push_op(StyleOp::PosLeft(o)); self.push_op(StyleOp::PosRight(o)); self }
            #[inline] pub fn inset_y(mut self, u: impl TwUnit) -> Self { let o = IssOffset::Px(u.to_px()); self.push_op(StyleOp::PosTop(o)); self.push_op(StyleOp::PosBottom(o)); self }
            #[inline] pub fn inset_y_frac(mut self, n: i16, d: u16) -> Self { let o = IssOffset::Fraction(n, d); self.push_op(StyleOp::PosTop(o)); self.push_op(StyleOp::PosBottom(o)); self }
            #[inline] pub fn top(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::PosTop(IssOffset::Px(u.to_px()))); self }
            #[inline] pub fn top_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::PosTop(IssOffset::Px(px.to_px_raw()))); self }
            #[inline] pub fn top_frac(mut self, n: i16, d: u16) -> Self { self.push_op(StyleOp::PosTop(IssOffset::Fraction(n, d))); self }
            #[inline] pub fn right(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::PosRight(IssOffset::Px(u.to_px()))); self }
            #[inline] pub fn right_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::PosRight(IssOffset::Px(px.to_px_raw()))); self }
            #[inline] pub fn right_frac(mut self, n: i16, d: u16) -> Self { self.push_op(StyleOp::PosRight(IssOffset::Fraction(n, d))); self }
            #[inline] pub fn bottom(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::PosBottom(IssOffset::Px(u.to_px()))); self }
            #[inline] pub fn bottom_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::PosBottom(IssOffset::Px(px.to_px_raw()))); self }
            #[inline] pub fn bottom_frac(mut self, n: i16, d: u16) -> Self { self.push_op(StyleOp::PosBottom(IssOffset::Fraction(n, d))); self }
            #[inline] pub fn left(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::PosLeft(IssOffset::Px(u.to_px()))); self }
            #[inline] pub fn left_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::PosLeft(IssOffset::Px(px.to_px_raw()))); self }
            #[inline] pub fn left_frac(mut self, n: i16, d: u16) -> Self { self.push_op(StyleOp::PosLeft(IssOffset::Fraction(n, d))); self }
            #[inline] pub fn start(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::PosLeft(IssOffset::Px(u.to_px()))); self }
            #[inline] pub fn start_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::PosLeft(IssOffset::Px(px.to_px_raw()))); self }
            #[inline] pub fn start_frac(mut self, n: i16, d: u16) -> Self { self.push_op(StyleOp::PosLeft(IssOffset::Fraction(n, d))); self }
            #[inline] pub fn end(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::PosRight(IssOffset::Px(u.to_px()))); self }
            #[inline] pub fn end_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::PosRight(IssOffset::Px(px.to_px_raw()))); self }
            #[inline] pub fn end_frac(mut self, n: i16, d: u16) -> Self { self.push_op(StyleOp::PosRight(IssOffset::Fraction(n, d))); self }
            #[inline] pub fn z(mut self, z: i16) -> Self { self.push_op(StyleOp::ZIndex(ZIndex::Value(z))); self }

            // Colors, Backgrounds, Gradients, Opacity, Borders, Radius, Ring, Divide, Outline, Typography
            #[inline] pub fn bg(mut self, c: IssColor) -> Self { self.push_op(StyleOp::Bg(c)); self }
            #[inline] pub fn bg_transparent(mut self) -> Self { self.push_op(StyleOp::Bg(IssColor::TRANSPARENT)); self }
            #[inline] pub fn bg_inherit(mut self) -> Self { self.push_op(StyleOp::BgColorKeyword(BgColorKeyword::Inherit)); self }
            #[inline] pub fn bg_current(mut self) -> Self { self.push_op(StyleOp::BgColorKeyword(BgColorKeyword::Current)); self }
            #[inline] pub fn bg_linear_deg(mut self, deg: f32) -> Self { self.push_op(StyleOp::BgLinearAngle(deg)); self }
            #[inline] pub fn bg_radial_extent(mut self, ex: RadialExtent) -> Self { self.push_op(StyleOp::BgRadialExtent(ex)); self }
            #[inline] pub fn bg_radial_at(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_op(StyleOp::BgGradAtX(x)); self.push_op(StyleOp::BgGradAtY(y)); self }
            #[inline] pub fn bg_conic_deg(mut self, deg: f32) -> Self { self.push_op(StyleOp::BgConic(deg)); self }
            #[inline] pub fn bg_conic_at(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_op(StyleOp::BgGradAtX(x)); self.push_op(StyleOp::BgGradAtY(y)); self }
            #[inline] pub fn bg_interp(mut self, i: GradientInterp) -> Self { self.push_op(StyleOp::BgInterp(i)); self }
            #[inline] pub fn from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BgFromColor(c)); self }
            #[inline] pub fn from_inherit(mut self) -> Self { self.push_op(StyleOp::BgFromColorKeyword(BgColorKeyword::Inherit)); self }
            #[inline] pub fn from_current(mut self) -> Self { self.push_op(StyleOp::BgFromColorKeyword(BgColorKeyword::Current)); self }
            #[inline] pub fn from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::BgFromPos(pct)); self }
            #[inline] pub fn via_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BgViaColor(c)); self }
            #[inline] pub fn via_inherit(mut self) -> Self { self.push_op(StyleOp::BgViaColorKeyword(BgColorKeyword::Inherit)); self }
            #[inline] pub fn via_current(mut self) -> Self { self.push_op(StyleOp::BgViaColorKeyword(BgColorKeyword::Current)); self }
            #[inline] pub fn via_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::BgViaPos(pct)); self }
            #[inline] pub fn to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BgToColor(c)); self }
            #[inline] pub fn to_inherit(mut self) -> Self { self.push_op(StyleOp::BgToColorKeyword(BgColorKeyword::Inherit)); self }
            #[inline] pub fn to_current(mut self) -> Self { self.push_op(StyleOp::BgToColorKeyword(BgColorKeyword::Current)); self }
            #[inline] pub fn to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::BgToPos(pct)); self }
            #[inline] pub fn bg_image_raw(mut self, raw: &str) -> Self { self.set_bg_image_str(raw); self }
            #[inline] pub fn bg_position(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_op(StyleOp::BgPosX(x)); self.push_op(StyleOp::BgPosY(y)); self }
            #[inline] pub fn bg_size(mut self, w: BgSizeDim, h: BgSizeDim) -> Self { self.push_op(StyleOp::BgSizeX(w)); self.push_op(StyleOp::BgSizeY(h)); self }
            #[inline] pub fn bg_size_px(mut self, w: impl Px, h: impl Px) -> Self { self.push_op(StyleOp::BgSizeX(BgSizeDim::Px(w.to_px_raw()))); self.push_op(StyleOp::BgSizeY(BgSizeDim::Px(h.to_px_raw()))); self }
            #[inline] pub fn opacity(mut self, pct: u8) -> Self { self.push_op(StyleOp::Opacity(f32::from(pct.min(100)) / 100.0)); self }
            #[inline] pub fn opacity_f32(mut self, alpha: f32) -> Self { self.push_op(StyleOp::Opacity(alpha.clamp(0.0, 1.0))); self }

            op_fns! {
                // Section 6: Backgrounds (#90..#97)
                bg_fixed => StyleOp::BgAttachment(BgAttachment::Fixed);
                bg_local => StyleOp::BgAttachment(BgAttachment::Local);
                bg_scroll => StyleOp::BgAttachment(BgAttachment::Scroll);
                bg_clip_border => StyleOp::BgClip(BgClip::Border);
                bg_clip_padding => StyleOp::BgClip(BgClip::Padding);
                bg_clip_content => StyleOp::BgClip(BgClip::Content);
                bg_clip_text => StyleOp::BgClip(BgClip::Text);
                bg_origin_border => StyleOp::BgOrigin(BgOrigin::Border);
                bg_origin_padding => StyleOp::BgOrigin(BgOrigin::Padding);
                bg_origin_content => StyleOp::BgOrigin(BgOrigin::Content);
                bg_none => StyleOp::BgImageNone;
                bg_linear_to_t => StyleOp::BgLinearDir(GradientDirection::ToT);
                bg_linear_to_tr => StyleOp::BgLinearDir(GradientDirection::ToTr);
                bg_linear_to_r => StyleOp::BgLinearDir(GradientDirection::ToR);
                bg_linear_to_br => StyleOp::BgLinearDir(GradientDirection::ToBr);
                bg_linear_to_b => StyleOp::BgLinearDir(GradientDirection::ToB);
                bg_linear_to_bl => StyleOp::BgLinearDir(GradientDirection::ToBl);
                bg_linear_to_l => StyleOp::BgLinearDir(GradientDirection::ToL);
                bg_linear_to_tl => StyleOp::BgLinearDir(GradientDirection::ToTl);
                bg_radial => StyleOp::BgRadial;
                bg_radial_circle => StyleOp::BgRadialShape(RadialShape::Circle);
                bg_radial_ellipse => StyleOp::BgRadialShape(RadialShape::Ellipse);
                bg_conic => StyleOp::BgConic(0.0);
                bg_interp_oklab => StyleOp::BgInterp(GradientInterp::Oklab);
                bg_interp_oklch => StyleOp::BgInterp(GradientInterp::Oklch);
                bg_interp_srgb => StyleOp::BgInterp(GradientInterp::Srgb);
                bg_interp_hsl => StyleOp::BgInterp(GradientInterp::Hsl);
                bg_interp_longer => StyleOp::BgInterp(GradientInterp::OklchLonger);
                bg_interp_shorter => StyleOp::BgInterp(GradientInterp::OklchShorter);
                bg_interp_increasing => StyleOp::BgInterp(GradientInterp::OklchIncreasing);
                bg_interp_decreasing => StyleOp::BgInterp(GradientInterp::OklchDecreasing);
                via_none => StyleOp::BgViaNone;
                bg_top_left => StyleOp::BgPositionPreset(BgPositionPreset::TopLeft);
                bg_top => StyleOp::BgPositionPreset(BgPositionPreset::Top);
                bg_top_right => StyleOp::BgPositionPreset(BgPositionPreset::TopRight);
                bg_left => StyleOp::BgPositionPreset(BgPositionPreset::Left);
                bg_center => StyleOp::BgPositionPreset(BgPositionPreset::Center);
                bg_right => StyleOp::BgPositionPreset(BgPositionPreset::Right);
                bg_bottom_left => StyleOp::BgPositionPreset(BgPositionPreset::BottomLeft);
                bg_bottom => StyleOp::BgPositionPreset(BgPositionPreset::Bottom);
                bg_bottom_right => StyleOp::BgPositionPreset(BgPositionPreset::BottomRight);
                bg_repeat => StyleOp::BgRepeat(BgRepeat::Repeat);
                bg_no_repeat => StyleOp::BgRepeat(BgRepeat::NoRepeat);
                bg_repeat_x => StyleOp::BgRepeat(BgRepeat::RepeatX);
                bg_repeat_y => StyleOp::BgRepeat(BgRepeat::RepeatY);
                bg_repeat_space => StyleOp::BgRepeat(BgRepeat::Space);
                bg_repeat_round => StyleOp::BgRepeat(BgRepeat::Round);
                bg_auto => StyleOp::BgSizePreset(BgSizePreset::Auto);
                bg_cover => StyleOp::BgSizePreset(BgSizePreset::Cover);
                bg_contain => StyleOp::BgSizePreset(BgSizePreset::Contain);
                // Section 7: Border Styles, Divide Styles & Outlines (#101..#105)
                border_solid => StyleOp::BorderStyle(BorderStyle::Solid);
                border_dashed => StyleOp::BorderStyle(BorderStyle::Dashed);
                border_dotted => StyleOp::BorderStyle(BorderStyle::Dotted);
                border_double => StyleOp::BorderStyle(BorderStyle::Double);
                border_hidden => StyleOp::BorderStyle(BorderStyle::Hidden);
                border_none => StyleOp::BorderStyle(BorderStyle::None);
                border_inherit => StyleOp::BorderColorKeyword(BorderColorKeyword::Inherit);
                border_current => StyleOp::BorderColorKeyword(BorderColorKeyword::Current);
                border_t_inherit => StyleOp::BorderSideColorKeyword { mask: 0b0001, kw: BorderColorKeyword::Inherit };
                border_t_current => StyleOp::BorderSideColorKeyword { mask: 0b0001, kw: BorderColorKeyword::Current };
                border_r_inherit => StyleOp::BorderSideColorKeyword { mask: 0b0010, kw: BorderColorKeyword::Inherit };
                border_r_current => StyleOp::BorderSideColorKeyword { mask: 0b0010, kw: BorderColorKeyword::Current };
                border_b_inherit => StyleOp::BorderSideColorKeyword { mask: 0b0100, kw: BorderColorKeyword::Inherit };
                border_b_current => StyleOp::BorderSideColorKeyword { mask: 0b0100, kw: BorderColorKeyword::Current };
                border_l_inherit => StyleOp::BorderSideColorKeyword { mask: 0b1000, kw: BorderColorKeyword::Inherit };
                border_l_current => StyleOp::BorderSideColorKeyword { mask: 0b1000, kw: BorderColorKeyword::Current };
                border_x_inherit => StyleOp::BorderSideColorKeyword { mask: 0b1010, kw: BorderColorKeyword::Inherit };
                border_x_current => StyleOp::BorderSideColorKeyword { mask: 0b1010, kw: BorderColorKeyword::Current };
                border_y_inherit => StyleOp::BorderSideColorKeyword { mask: 0b0101, kw: BorderColorKeyword::Inherit };
                border_y_current => StyleOp::BorderSideColorKeyword { mask: 0b0101, kw: BorderColorKeyword::Current };
                border_s_inherit => StyleOp::BorderSideColorKeyword { mask: 0b1000, kw: BorderColorKeyword::Inherit };
                border_s_current => StyleOp::BorderSideColorKeyword { mask: 0b1000, kw: BorderColorKeyword::Current };
                border_e_inherit => StyleOp::BorderSideColorKeyword { mask: 0b0010, kw: BorderColorKeyword::Inherit };
                border_e_current => StyleOp::BorderSideColorKeyword { mask: 0b0010, kw: BorderColorKeyword::Current };
                divide_solid => StyleOp::DivideStyle(BorderStyle::Solid);
                divide_dashed => StyleOp::DivideStyle(BorderStyle::Dashed);
                divide_dotted => StyleOp::DivideStyle(BorderStyle::Dotted);
                divide_double => StyleOp::DivideStyle(BorderStyle::Double);
                divide_none => StyleOp::DivideStyle(BorderStyle::None);
                divide_x_reverse => StyleOp::DivideXReverse;
                divide_y_reverse => StyleOp::DivideYReverse;
                divide_inherit => StyleOp::DivideColorKeyword(BorderColorKeyword::Inherit);
                divide_current => StyleOp::DivideColorKeyword(BorderColorKeyword::Current);
                outline_0 => StyleOp::OutlineWidth(0.0);
                outline_1 => StyleOp::OutlineWidth(1.0);
                outline_2 => StyleOp::OutlineWidth(2.0);
                outline_4 => StyleOp::OutlineWidth(4.0);
                outline_8 => StyleOp::OutlineWidth(8.0);
                outline_solid => StyleOp::OutlineStyle(OutlineStyle::Solid);
                outline_dashed => StyleOp::OutlineStyle(OutlineStyle::Dashed);
                outline_dotted => StyleOp::OutlineStyle(OutlineStyle::Dotted);
                outline_double => StyleOp::OutlineStyle(OutlineStyle::Double);
                outline_none => StyleOp::OutlineStyle(OutlineStyle::None);
                outline_hidden => StyleOp::OutlineStyle(OutlineStyle::Hidden);
                outline_inherit => StyleOp::OutlineColor(OutlineColor::Inherit);
                outline_current => StyleOp::OutlineColor(OutlineColor::Current);
                outline_transparent => StyleOp::OutlineColor(OutlineColor::Color(IssColor::TRANSPARENT));
                outline_offset_0 => StyleOp::OutlineOffset(0.0);
                outline_offset_1 => StyleOp::OutlineOffset(1.0);
                outline_offset_2 => StyleOp::OutlineOffset(2.0);
                outline_offset_4 => StyleOp::OutlineOffset(4.0);
                outline_offset_8 => StyleOp::OutlineOffset(8.0);
            }

            #[inline]
            pub fn outline(mut self) -> Self {
                self.push_op(StyleOp::OutlineStyle(OutlineStyle::Solid));
                self.push_op(StyleOp::OutlineWidth(1.0));
                self
            }
            #[inline] pub fn outline_w(mut self, px: impl Px) -> Self { self.push_op(StyleOp::OutlineWidth(px.to_px_raw())); self }
            #[inline] pub fn outline_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::OutlineColor(OutlineColor::Color(c))); self }
            #[inline] pub fn outline_offset(mut self, px: impl Px) -> Self { self.push_op(StyleOp::OutlineOffset(px.to_px_raw())); self }
            #[inline] pub fn outline_offset_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::OutlineOffset(px.to_px_raw())); self }

            // Section 9: Filters & Backdrop Filters (#120..#139)
            op_fns! {
                filter_none => StyleOp::FilterNone;
                blur_none => StyleOp::FilterBlurNone;
                blur_xs => StyleOp::FilterBlur(4.0);
                blur_sm => StyleOp::FilterBlur(8.0);
                blur_md => StyleOp::FilterBlur(12.0);
                blur_lg => StyleOp::FilterBlur(16.0);
                blur_xl => StyleOp::FilterBlur(24.0);
                blur_2xl => StyleOp::FilterBlur(40.0);
                blur_3xl => StyleOp::FilterBlur(64.0);
                drop_shadow_none => StyleOp::FilterDropShadow(DropShadowPreset::None);
                drop_shadow_xs => StyleOp::FilterDropShadow(DropShadowPreset::Xs);
                drop_shadow_sm => StyleOp::FilterDropShadow(DropShadowPreset::Sm);
                drop_shadow_md => StyleOp::FilterDropShadow(DropShadowPreset::Md);
                drop_shadow_lg => StyleOp::FilterDropShadow(DropShadowPreset::Lg);
                drop_shadow_xl => StyleOp::FilterDropShadow(DropShadowPreset::Xl);
                drop_shadow_2xl => StyleOp::FilterDropShadow(DropShadowPreset::TwoXl);
                drop_shadow_initial => StyleOp::FilterDropShadowColor(ShadowColor::Initial);
                drop_shadow_inherit => StyleOp::FilterDropShadowColor(ShadowColor::Inherit);
                drop_shadow_current => StyleOp::FilterDropShadowColor(ShadowColor::Current);
                drop_shadow_transparent => StyleOp::FilterDropShadowColor(ShadowColor::Color(IssColor::TRANSPARENT));
                grayscale => StyleOp::FilterGrayscale(1.0);
                grayscale_0 => StyleOp::FilterGrayscale(0.0);
                invert => StyleOp::FilterInvert(1.0);
                invert_0 => StyleOp::FilterInvert(0.0);
                sepia => StyleOp::FilterSepia(1.0);
                sepia_0 => StyleOp::FilterSepia(0.0);
                backdrop_filter_none => StyleOp::BackdropFilterNone;
                backdrop_blur_none => StyleOp::BackdropBlurNone;
                backdrop_blur_xs => StyleOp::BackdropBlur(4.0);
                backdrop_blur_sm => StyleOp::BackdropBlur(8.0);
                backdrop_blur_md => StyleOp::BackdropBlur(12.0);
                backdrop_blur_lg => StyleOp::BackdropBlur(16.0);
                backdrop_blur_xl => StyleOp::BackdropBlur(24.0);
                backdrop_blur_2xl => StyleOp::BackdropBlur(40.0);
                backdrop_blur_3xl => StyleOp::BackdropBlur(64.0);
                backdrop_grayscale => StyleOp::BackdropGrayscale(1.0);
                backdrop_grayscale_0 => StyleOp::BackdropGrayscale(0.0);
                backdrop_invert => StyleOp::BackdropInvert(1.0);
                backdrop_invert_0 => StyleOp::BackdropInvert(0.0);
                backdrop_sepia => StyleOp::BackdropSepia(1.0);
                backdrop_sepia_0 => StyleOp::BackdropSepia(0.0);
            }

            #[inline] pub fn filter_raw(mut self, raw: &str) -> Self { self.set_text_str(TextStrSlot::FilterCustom, raw); self }
            #[inline] pub fn blur_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::FilterBlur(px.to_px_raw())); self }
            #[inline] pub fn brightness(mut self, pct: u16) -> Self { self.push_op(StyleOp::FilterBrightness(f32::from(pct) / 100.0)); self }
            #[inline] pub fn brightness_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::FilterBrightness(factor.max(0.0))); self }
            #[inline] pub fn contrast(mut self, pct: u16) -> Self { self.push_op(StyleOp::FilterContrast(f32::from(pct) / 100.0)); self }
            #[inline] pub fn contrast_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::FilterContrast(factor.max(0.0))); self }
            #[inline] pub fn drop_shadow_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::FilterDropShadowColor(ShadowColor::Color(c))); self }
            #[inline] pub fn drop_shadow_alpha(mut self, pct: f32) -> Self { self.push_op(StyleOp::FilterDropShadowAlpha((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn drop_shadow_custom(mut self, dx: f32, dy: f32, blur: f32, color: IssColor) -> Self {
                self.push_op(StyleOp::FilterDropShadowCustom(CompactShadow::from_px(dx, dy, blur, 0.0, color)));
                self
            }
            #[inline] pub fn grayscale_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::FilterGrayscale((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn hue_rotate(mut self, deg: f32) -> Self { self.push_op(StyleOp::FilterHueRotate(deg)); self }
            #[inline] pub fn invert_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::FilterInvert((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn saturate(mut self, pct: u16) -> Self { self.push_op(StyleOp::FilterSaturate(f32::from(pct) / 100.0)); self }
            #[inline] pub fn saturate_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::FilterSaturate(factor.max(0.0))); self }
            #[inline] pub fn sepia_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::FilterSepia((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn backdrop_filter_raw(mut self, raw: &str) -> Self { self.set_text_str(TextStrSlot::BackdropFilterCustom, raw); self }
            #[inline] pub fn backdrop_blur_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::BackdropBlur(px.to_px_raw())); self }
            #[inline] pub fn backdrop_brightness(mut self, pct: u16) -> Self { self.push_op(StyleOp::BackdropBrightness(f32::from(pct) / 100.0)); self }
            #[inline] pub fn backdrop_brightness_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::BackdropBrightness(factor.max(0.0))); self }
            #[inline] pub fn backdrop_contrast(mut self, pct: u16) -> Self { self.push_op(StyleOp::BackdropContrast(f32::from(pct) / 100.0)); self }
            #[inline] pub fn backdrop_contrast_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::BackdropContrast(factor.max(0.0))); self }
            #[inline] pub fn backdrop_grayscale_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::BackdropGrayscale((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn backdrop_hue_rotate(mut self, deg: f32) -> Self { self.push_op(StyleOp::BackdropHueRotate(deg)); self }
            #[inline] pub fn backdrop_invert_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::BackdropInvert((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn backdrop_opacity(mut self, pct: u16) -> Self { self.push_op(StyleOp::BackdropOpacity((f32::from(pct) / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn backdrop_opacity_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::BackdropOpacity(factor.clamp(0.0, 1.0))); self }
            #[inline] pub fn backdrop_saturate(mut self, pct: u16) -> Self { self.push_op(StyleOp::BackdropSaturate(f32::from(pct) / 100.0)); self }
            #[inline] pub fn backdrop_saturate_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::BackdropSaturate(factor.max(0.0))); self }
            #[inline] pub fn backdrop_sepia_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::BackdropSepia((pct / 100.0).clamp(0.0, 1.0))); self }

            impl_border_side_group!(border, border_0, border_2, border_4, border_8, border_w, 0b1111);
            impl_border_side_group!(border_t, border_t_0, border_t_2, border_t_4, border_t_8, border_t_w, 0b0001);
            impl_border_side_group!(border_r, border_r_0, border_r_2, border_r_4, border_r_8, border_r_w, 0b0010);
            impl_border_side_group!(border_b, border_b_0, border_b_2, border_b_4, border_b_8, border_b_w, 0b0100);
            impl_border_side_group!(border_l, border_l_0, border_l_2, border_l_4, border_l_8, border_l_w, 0b1000);
            impl_border_side_group!(border_x, border_x_0, border_x_2, border_x_4, border_x_8, border_x_w, 0b1010);
            impl_border_side_group!(border_y, border_y_0, border_y_2, border_y_4, border_y_8, border_y_w, 0b0101);
            impl_border_side_group!(border_s, border_s_0, border_s_2, border_s_4, border_s_8, border_s_w, 0b1000);
            impl_border_side_group!(border_e, border_e_0, border_e_2, border_e_4, border_e_8, border_e_w, 0b0010);

            #[inline] pub fn border_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderColor(c)); self }
            #[inline] pub fn border_t_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderSideColor { mask: 0b0001, color: c }); self }
            #[inline] pub fn border_r_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderSideColor { mask: 0b0010, color: c }); self }
            #[inline] pub fn border_b_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderSideColor { mask: 0b0100, color: c }); self }
            #[inline] pub fn border_l_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderSideColor { mask: 0b1000, color: c }); self }
            #[inline] pub fn border_x_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderSideColor { mask: 0b1010, color: c }); self }
            #[inline] pub fn border_y_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderSideColor { mask: 0b0101, color: c }); self }
            #[inline] pub fn border_s_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderSideColor { mask: 0b1000, color: c }); self }
            #[inline] pub fn border_e_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::BorderSideColor { mask: 0b0010, color: c }); self }

            impl_corner_radius_group!(rounded, rounded_none, rounded_xs, rounded_sm, rounded_md, rounded_lg, rounded_xl, rounded_2xl, rounded_3xl, rounded_4xl, rounded_full, rounded_px, 0b1111);
            impl_corner_radius_group!(rounded_t, rounded_t_none, rounded_t_xs, rounded_t_sm, rounded_t_md, rounded_t_lg, rounded_t_xl, rounded_t_2xl, rounded_t_3xl, rounded_t_4xl, rounded_t_full, rounded_t_px, 0b0011);
            impl_corner_radius_group!(rounded_r, rounded_r_none, rounded_r_xs, rounded_r_sm, rounded_r_md, rounded_r_lg, rounded_r_xl, rounded_r_2xl, rounded_r_3xl, rounded_r_4xl, rounded_r_full, rounded_r_px, 0b0110);
            impl_corner_radius_group!(rounded_b, rounded_b_none, rounded_b_xs, rounded_b_sm, rounded_b_md, rounded_b_lg, rounded_b_xl, rounded_b_2xl, rounded_b_3xl, rounded_b_4xl, rounded_b_full, rounded_b_px, 0b1100);
            impl_corner_radius_group!(rounded_l, rounded_l_none, rounded_l_xs, rounded_l_sm, rounded_l_md, rounded_l_lg, rounded_l_xl, rounded_l_2xl, rounded_l_3xl, rounded_l_4xl, rounded_l_full, rounded_l_px, 0b1001);
            impl_corner_radius_group!(rounded_tl, rounded_tl_none, rounded_tl_xs, rounded_tl_sm, rounded_tl_md, rounded_tl_lg, rounded_tl_xl, rounded_tl_2xl, rounded_tl_3xl, rounded_tl_4xl, rounded_tl_full, rounded_tl_px, 0b0001);
            impl_corner_radius_group!(rounded_tr, rounded_tr_none, rounded_tr_xs, rounded_tr_sm, rounded_tr_md, rounded_tr_lg, rounded_tr_xl, rounded_tr_2xl, rounded_tr_3xl, rounded_tr_4xl, rounded_tr_full, rounded_tr_px, 0b0010);
            impl_corner_radius_group!(rounded_br, rounded_br_none, rounded_br_xs, rounded_br_sm, rounded_br_md, rounded_br_lg, rounded_br_xl, rounded_br_2xl, rounded_br_3xl, rounded_br_4xl, rounded_br_full, rounded_br_px, 0b0100);
            impl_corner_radius_group!(rounded_bl, rounded_bl_none, rounded_bl_xs, rounded_bl_sm, rounded_bl_md, rounded_bl_lg, rounded_bl_xl, rounded_bl_2xl, rounded_bl_3xl, rounded_bl_4xl, rounded_bl_full, rounded_bl_px, 0b1000);
            impl_corner_radius_group!(rounded_s, rounded_s_none, rounded_s_xs, rounded_s_sm, rounded_s_md, rounded_s_lg, rounded_s_xl, rounded_s_2xl, rounded_s_3xl, rounded_s_4xl, rounded_s_full, rounded_s_px, 0b1001);
            impl_corner_radius_group!(rounded_e, rounded_e_none, rounded_e_xs, rounded_e_sm, rounded_e_md, rounded_e_lg, rounded_e_xl, rounded_e_2xl, rounded_e_3xl, rounded_e_4xl, rounded_e_full, rounded_e_px, 0b0110);
            impl_corner_radius_group!(rounded_ss, rounded_ss_none, rounded_ss_xs, rounded_ss_sm, rounded_ss_md, rounded_ss_lg, rounded_ss_xl, rounded_ss_2xl, rounded_ss_3xl, rounded_ss_4xl, rounded_ss_full, rounded_ss_px, 0b0001);
            impl_corner_radius_group!(rounded_se, rounded_se_none, rounded_se_xs, rounded_se_sm, rounded_se_md, rounded_se_lg, rounded_se_xl, rounded_se_2xl, rounded_se_3xl, rounded_se_4xl, rounded_se_full, rounded_se_px, 0b0010);
            impl_corner_radius_group!(rounded_ee, rounded_ee_none, rounded_ee_xs, rounded_ee_sm, rounded_ee_md, rounded_ee_lg, rounded_ee_xl, rounded_ee_2xl, rounded_ee_3xl, rounded_ee_4xl, rounded_ee_full, rounded_ee_px, 0b0100);
            impl_corner_radius_group!(rounded_es, rounded_es_none, rounded_es_xs, rounded_es_sm, rounded_es_md, rounded_es_lg, rounded_es_xl, rounded_es_2xl, rounded_es_3xl, rounded_es_4xl, rounded_es_full, rounded_es_px, 0b1000);

            #[inline] pub fn ring_w(mut self, px: impl Px) -> Self { self.push_op(StyleOp::RingWidth(px.to_px_raw())); self }
            #[inline] pub fn ring_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::RingColor(c)); self }
            #[inline] pub fn inset_ring_w(mut self, px: impl Px) -> Self { self.push_op(StyleOp::InsetRingWidth(px.to_px_raw())); self }
            #[inline] pub fn inset_ring_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::InsetRingColor(ShadowColor::Color(c))); self }
            #[inline] pub fn shadow_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::ShadowColor(ShadowColor::Color(c))); self }
            #[inline] pub fn shadow_alpha(mut self, pct: f32) -> Self { self.push_op(StyleOp::ShadowAlpha((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn shadow_custom(mut self, dx: f32, dy: f32, blur: f32, spread: f32, color: IssColor) -> Self {
                self.push_op(StyleOp::ShadowCustom(CompactShadow::from_px(dx, dy, blur, spread, color)));
                self
            }
            #[inline] pub fn inset_shadow_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::InsetShadowColor(ShadowColor::Color(c))); self }
            #[inline] pub fn inset_shadow_alpha(mut self, pct: f32) -> Self { self.push_op(StyleOp::InsetShadowAlpha((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn inset_shadow_custom(mut self, dx: f32, dy: f32, blur: f32, spread: f32, color: IssColor) -> Self {
                self.push_op(StyleOp::InsetShadowCustom(CompactShadow::from_px(dx, dy, blur, spread, color)));
                self
            }
            #[inline] pub fn text_shadow_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::TextShadowColor(ShadowColor::Color(c))); self }
            #[inline] pub fn text_shadow_alpha(mut self, pct: f32) -> Self { self.push_op(StyleOp::TextShadowAlpha((pct / 100.0).clamp(0.0, 1.0))); self }
            #[inline] pub fn text_shadow_custom(mut self, dx: f32, dy: f32, blur: f32, color: IssColor) -> Self {
                self.push_op(StyleOp::TextShadowCustom(CompactShadow::from_px(dx, dy, blur, 0.0, color)));
                self
            }
            #[inline] pub fn mask_position(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_op(StyleOp::MaskPosX(x)); self.push_op(StyleOp::MaskPosY(y)); self }
            #[inline] pub fn mask_size(mut self, w: BgSizeDim, h: BgSizeDim) -> Self { self.push_op(StyleOp::MaskSizeX(w)); self.push_op(StyleOp::MaskSizeY(h)); self }
            #[inline] pub fn mask_size_px(mut self, w: impl Px, h: impl Px) -> Self { self.push_op(StyleOp::MaskSizeX(BgSizeDim::Px(w.to_px_raw()))); self.push_op(StyleOp::MaskSizeY(BgSizeDim::Px(h.to_px_raw()))); self }
            #[inline] pub fn mask_linear_deg(mut self, deg: f32) -> Self { self.push_op(StyleOp::MaskLinearAngle(deg)); self }
            #[inline] pub fn mask_conic_deg(mut self, deg: f32) -> Self { self.push_op(StyleOp::MaskConicAngle(deg)); self }
            #[inline] pub fn mask_radial_at(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_op(StyleOp::MaskRadialAtX(x)); self.push_op(StyleOp::MaskRadialAtY(y)); self }
            #[inline] pub fn mask_radial_at_top_left(self) -> Self { self.mask_radial_at(BgCoord::Percent(0.0), BgCoord::Percent(0.0)) }
            #[inline] pub fn mask_radial_at_top(self) -> Self { self.mask_radial_at(BgCoord::Percent(50.0), BgCoord::Percent(0.0)) }
            #[inline] pub fn mask_radial_at_top_right(self) -> Self { self.mask_radial_at(BgCoord::Percent(100.0), BgCoord::Percent(0.0)) }
            #[inline] pub fn mask_radial_at_left(self) -> Self { self.mask_radial_at(BgCoord::Percent(0.0), BgCoord::Percent(50.0)) }
            #[inline] pub fn mask_radial_at_center(self) -> Self { self.mask_radial_at(BgCoord::Percent(50.0), BgCoord::Percent(50.0)) }
            #[inline] pub fn mask_radial_at_right(self) -> Self { self.mask_radial_at(BgCoord::Percent(100.0), BgCoord::Percent(50.0)) }
            #[inline] pub fn mask_radial_at_bottom_left(self) -> Self { self.mask_radial_at(BgCoord::Percent(0.0), BgCoord::Percent(100.0)) }
            #[inline] pub fn mask_radial_at_bottom(self) -> Self { self.mask_radial_at(BgCoord::Percent(50.0), BgCoord::Percent(100.0)) }
            #[inline] pub fn mask_radial_at_bottom_right(self) -> Self { self.mask_radial_at(BgCoord::Percent(100.0), BgCoord::Percent(100.0)) }
            #[inline] pub fn mask_image_raw(mut self, raw: &str) -> Self { self.set_text_str(TextStrSlot::MaskImageCustom, raw); self }
            #[inline] pub fn mask_t_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 0, is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_t_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 0, is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_t_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 0, is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_t_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 0, is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_t_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 0, is_to: false, color: c }); self }
            #[inline] pub fn mask_t_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 0, is_to: true, color: c }); self }
            #[inline] pub fn mask_r_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 1, is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_r_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 1, is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_r_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 1, is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_r_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 1, is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_r_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 1, is_to: false, color: c }); self }
            #[inline] pub fn mask_r_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 1, is_to: true, color: c }); self }
            #[inline] pub fn mask_b_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 2, is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_b_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 2, is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_b_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 2, is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_b_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 2, is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_b_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 2, is_to: false, color: c }); self }
            #[inline] pub fn mask_b_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 2, is_to: true, color: c }); self }
            #[inline] pub fn mask_l_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 3, is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_l_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 3, is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_l_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 3, is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_l_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 3, is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_l_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 3, is_to: false, color: c }); self }
            #[inline] pub fn mask_l_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 3, is_to: true, color: c }); self }
            #[inline] pub fn mask_x_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: (1 << 1) | (1 << 3), is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_x_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: (1 << 1) | (1 << 3), is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_x_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: (1 << 1) | (1 << 3), is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_x_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: (1 << 1) | (1 << 3), is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_x_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: (1 << 1) | (1 << 3), is_to: false, color: c }); self }
            #[inline] pub fn mask_x_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: (1 << 1) | (1 << 3), is_to: true, color: c }); self }
            #[inline] pub fn mask_y_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: (1 << 0) | (1 << 2), is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_y_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: (1 << 0) | (1 << 2), is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_y_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: (1 << 0) | (1 << 2), is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_y_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: (1 << 0) | (1 << 2), is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_y_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: (1 << 0) | (1 << 2), is_to: false, color: c }); self }
            #[inline] pub fn mask_y_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: (1 << 0) | (1 << 2), is_to: true, color: c }); self }
            #[inline] pub fn mask_linear_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 4, is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_linear_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 4, is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_linear_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 4, is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_linear_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 4, is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_linear_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 4, is_to: false, color: c }); self }
            #[inline] pub fn mask_linear_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 4, is_to: true, color: c }); self }
            #[inline] pub fn mask_radial_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 5, is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_radial_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 5, is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_radial_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 5, is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_radial_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 5, is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_radial_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 5, is_to: false, color: c }); self }
            #[inline] pub fn mask_radial_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 5, is_to: true, color: c }); self }
            #[inline] pub fn mask_conic_from_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 6, is_to: false, is_px: false, val: pct }); self }
            #[inline] pub fn mask_conic_to_pct(mut self, pct: f32) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 6, is_to: true, is_px: false, val: pct }); self }
            #[inline] pub fn mask_conic_from_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 6, is_to: false, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_conic_to_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::MaskStopPos { mask: 1 << 6, is_to: true, is_px: true, val: px.to_px_raw() }); self }
            #[inline] pub fn mask_conic_from_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 6, is_to: false, color: c }); self }
            #[inline] pub fn mask_conic_to_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::MaskStopColor { mask: 1 << 6, is_to: true, color: c }); self }
            #[inline] pub fn divide_y_w(mut self, px: impl Px) -> Self { self.push_op(StyleOp::DivideY(px.to_px_raw())); self }
            #[inline] pub fn divide_x_w(mut self, px: impl Px) -> Self { self.push_op(StyleOp::DivideX(px.to_px_raw())); self }
            #[inline] pub fn divide_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::DivideColor(c)); self }

            #[inline] pub fn text_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::FontSize { px: px.to_px_raw(), paired_lh_idx: 0 }); self }
            #[inline] pub fn leading(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::LineHeight(LineHeight::Absolute(u.to_px()))); self }
            #[inline] pub fn leading_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::LineHeight(LineHeight::Absolute(px.to_px_raw()))); self }
            #[inline] pub fn leading_rel(mut self, factor: f32) -> Self { self.push_op(StyleOp::LineHeight(LineHeight::Relative(factor))); self }
            #[inline] pub fn text_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::TextColor(c)); self }
            #[inline] pub fn color(self, c: IssColor) -> Self { self.text_color(c) }
            #[inline] pub fn font_weight_num(mut self, weight: u16) -> Self { self.push_op(StyleOp::FontWeight(FontWeight::Custom(weight))); self }
            #[inline] pub fn font_stretch_pct(mut self, pct: u16) -> Self { self.push_op(StyleOp::FontStretch(FontStretch::Percent(pct))); self }
            #[inline] pub fn font_family_custom(mut self, family: &str) -> Self { self.set_text_str(TextStrSlot::FontFamilyCustom, family); self }
            #[inline] pub fn font_feature_settings(mut self, features: &str) -> Self { self.set_text_str(TextStrSlot::FontFeatureSettings, features); self }
            #[inline] pub fn tracking_em(mut self, em: f32) -> Self { self.push_op(StyleOp::LetterSpacing(LetterSpacing::Em(em))); self }
            #[inline] pub fn tracking_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::LetterSpacing(LetterSpacing::Px(px.to_px_raw()))); self }
            #[inline] pub fn line_clamp(mut self, lines: u16) -> Self { self.push_op(StyleOp::LineClamp(LineClamp::Lines(lines.max(1)))); self }
            #[inline] pub fn list_type_custom(mut self, marker: &str) -> Self { self.set_text_str(TextStrSlot::ListStyleTypeCustom, marker); self }
            #[inline] pub fn list_image(mut self, image: &str) -> Self { self.set_text_str(TextStrSlot::ListStyleImage, image); self }
            #[inline] pub fn decoration_color(mut self, c: IssColor) -> Self { self.push_op(StyleOp::TextDecorationColor(DecorationColor::Color(c))); self }
            #[inline] pub fn decoration_thickness_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::TextDecorationThickness(TextDecorationThickness::Px(px.to_px_raw()))); self }
            #[inline] pub fn underline_offset_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::TextUnderlineOffset(TextUnderlineOffset::Px(px.to_px_raw()))); self }
            #[inline] pub fn indent(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::TextIndent(u.to_px())); self }
            #[inline] pub fn indent_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::TextIndent(px.to_px_raw())); self }
            #[inline] pub fn tab_size(mut self, n: u8) -> Self { self.push_op(StyleOp::TabSize(n)); self }
            #[inline] pub fn tab(mut self, n: u8) -> Self { self.push_op(StyleOp::TabSize(n)); self }
            #[inline] pub fn align_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::VerticalAlign(VerticalAlign::Px(px.to_px_raw()))); self }
            #[inline] pub fn content_str(mut self, s: &str) -> Self { self.set_text_str(TextStrSlot::Content, s); self }

            // Section 10: Tables parameterized builders
            #[inline] pub fn border_spacing(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::BorderSpacing(u.to_px())); self }
            #[inline] pub fn border_spacing_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::BorderSpacing(px.to_px_raw())); self }
            #[inline] pub fn border_spacing_x(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::BorderSpacingX(u.to_px())); self }
            #[inline] pub fn border_spacing_x_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::BorderSpacingX(px.to_px_raw())); self }
            #[inline] pub fn border_spacing_y(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::BorderSpacingY(u.to_px())); self }
            #[inline] pub fn border_spacing_y_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::BorderSpacingY(px.to_px_raw())); self }

            // Section 12: Transforms & Zoom parameterized builders
            #[inline] pub fn perspective_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Perspective(px.to_px_raw())); self }
            #[inline] pub fn perspective_origin(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_op(StyleOp::PerspectiveOriginX(x)); self.push_op(StyleOp::PerspectiveOriginY(y)); self }
            #[inline] pub fn rotate(mut self, deg: impl Px) -> Self { self.push_op(StyleOp::Rotate(deg.to_px_raw())); self }
            #[inline] pub fn rotate_x(mut self, deg: impl Px) -> Self { self.push_op(StyleOp::RotateX(deg.to_px_raw())); self }
            #[inline] pub fn rotate_y(mut self, deg: impl Px) -> Self { self.push_op(StyleOp::RotateY(deg.to_px_raw())); self }
            #[inline] pub fn rotate_z(mut self, deg: impl Px) -> Self { self.push_op(StyleOp::RotateZ(deg.to_px_raw())); self }
            #[inline] pub fn scale(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::Scale(pct.to_px_raw() / 100.0)); self }
            #[inline] pub fn scale_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::Scale(factor)); self }
            #[inline] pub fn scale_x(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::ScaleX(pct.to_px_raw() / 100.0)); self }
            #[inline] pub fn scale_x_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::ScaleX(factor)); self }
            #[inline] pub fn scale_y(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::ScaleY(pct.to_px_raw() / 100.0)); self }
            #[inline] pub fn scale_y_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::ScaleY(factor)); self }
            #[inline] pub fn scale_z(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::ScaleZ(pct.to_px_raw() / 100.0)); self }
            #[inline] pub fn scale_z_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::ScaleZ(factor)); self }
            #[inline] pub fn skew(mut self, deg: impl Px) -> Self { self.push_op(StyleOp::Skew(deg.to_px_raw())); self }
            #[inline] pub fn skew_x(mut self, deg: impl Px) -> Self { self.push_op(StyleOp::SkewX(deg.to_px_raw())); self }
            #[inline] pub fn skew_y(mut self, deg: impl Px) -> Self { self.push_op(StyleOp::SkewY(deg.to_px_raw())); self }
            #[inline] pub fn transform_raw(mut self, raw: &str) -> Self { self.set_text_str(TextStrSlot::TransformCustom, raw); self }
            #[inline] pub fn origin(mut self, x: BgCoord, y: BgCoord) -> Self { self.push_op(StyleOp::TransformOriginX(x)); self.push_op(StyleOp::TransformOriginY(y)); self.push_op(StyleOp::TransformOriginClearZ); self }
            #[inline] pub fn origin_3d(mut self, x: BgCoord, y: BgCoord, z: impl Px) -> Self { self.push_op(StyleOp::TransformOriginX(x)); self.push_op(StyleOp::TransformOriginY(y)); self.push_op(StyleOp::TransformOriginZ(z.to_px_raw())); self }
            #[inline] pub fn translate(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::Translate(BgCoord::Px(u.to_px()))); self }
            #[inline] pub fn translate_px_val(mut self, px: impl Px) -> Self { self.push_op(StyleOp::Translate(BgCoord::Px(px.to_px_raw()))); self }
            #[inline] pub fn translate_pct(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::Translate(BgCoord::Percent(pct.to_px_raw()))); self }
            #[inline] pub fn translate_frac(mut self, n: i32, d: i32) -> Self { self.push_op(StyleOp::Translate(BgCoord::Percent((n as f32 / d as f32) * 100.0))); self }
            #[inline] pub fn translate_x(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::TranslateX(BgCoord::Px(u.to_px()))); self }
            #[inline] pub fn translate_x_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::TranslateX(BgCoord::Px(px.to_px_raw()))); self }
            #[inline] pub fn translate_x_pct(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::TranslateX(BgCoord::Percent(pct.to_px_raw()))); self }
            #[inline] pub fn translate_x_frac(mut self, n: i32, d: i32) -> Self { self.push_op(StyleOp::TranslateX(BgCoord::Percent((n as f32 / d as f32) * 100.0))); self }
            #[inline] pub fn translate_y(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::TranslateY(BgCoord::Px(u.to_px()))); self }
            #[inline] pub fn translate_y_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::TranslateY(BgCoord::Px(px.to_px_raw()))); self }
            #[inline] pub fn translate_y_pct(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::TranslateY(BgCoord::Percent(pct.to_px_raw()))); self }
            #[inline] pub fn translate_y_frac(mut self, n: i32, d: i32) -> Self { self.push_op(StyleOp::TranslateY(BgCoord::Percent((n as f32 / d as f32) * 100.0))); self }
            #[inline] pub fn translate_z(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::TranslateZ(u.to_px())); self }
            #[inline] pub fn translate_z_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::TranslateZ(px.to_px_raw())); self }
            #[inline] pub fn zoom(mut self, pct: impl Px) -> Self { self.push_op(StyleOp::Zoom(pct.to_px_raw() / 100.0)); self }
            #[inline] pub fn zoom_factor(mut self, factor: f32) -> Self { self.push_op(StyleOp::Zoom(factor)); self }

            // Section 11: Transitions & Animation (#144..#149)
            op_fns! {
                transition           => StyleOp::TransitionProperty(TransitionProperty::Default);
                transition_all       => StyleOp::TransitionProperty(TransitionProperty::All);
                transition_colors    => StyleOp::TransitionProperty(TransitionProperty::Colors);
                transition_opacity   => StyleOp::TransitionProperty(TransitionProperty::Opacity);
                transition_shadow    => StyleOp::TransitionProperty(TransitionProperty::Shadow);
                transition_transform => StyleOp::TransitionProperty(TransitionProperty::Transform);
                transition_none      => StyleOp::TransitionProperty(TransitionProperty::None);
                transition_normal    => StyleOp::TransitionBehavior(TransitionBehavior::Normal);
                transition_discrete  => StyleOp::TransitionBehavior(TransitionBehavior::Discrete);
                duration_0           => StyleOp::TransitionDuration(0.0);
                duration_75          => StyleOp::TransitionDuration(75.0);
                duration_100         => StyleOp::TransitionDuration(100.0);
                duration_150         => StyleOp::TransitionDuration(150.0);
                duration_200         => StyleOp::TransitionDuration(200.0);
                duration_300         => StyleOp::TransitionDuration(300.0);
                duration_500         => StyleOp::TransitionDuration(500.0);
                duration_700         => StyleOp::TransitionDuration(700.0);
                duration_1000        => StyleOp::TransitionDuration(1000.0);
                duration_initial     => StyleOp::TransitionDurationInitial;
                ease_linear          => StyleOp::TransitionTiming(TransitionTiming::Linear);
                ease_in              => StyleOp::TransitionTiming(TransitionTiming::In);
                ease_out             => StyleOp::TransitionTiming(TransitionTiming::Out);
                ease_in_out          => StyleOp::TransitionTiming(TransitionTiming::InOut);
                ease_initial         => StyleOp::TransitionTiming(TransitionTiming::Initial);
                delay_0              => StyleOp::TransitionDelay(0.0);
                delay_75             => StyleOp::TransitionDelay(75.0);
                delay_100            => StyleOp::TransitionDelay(100.0);
                delay_150            => StyleOp::TransitionDelay(150.0);
                delay_200            => StyleOp::TransitionDelay(200.0);
                delay_300            => StyleOp::TransitionDelay(300.0);
                delay_500            => StyleOp::TransitionDelay(500.0);
                delay_700            => StyleOp::TransitionDelay(700.0);
                delay_1000           => StyleOp::TransitionDelay(1000.0);
                animate_none         => StyleOp::Animation(AnimationPreset::None);
                animate_spin         => StyleOp::Animation(AnimationPreset::Spin);
                animate_ping         => StyleOp::Animation(AnimationPreset::Ping);
                animate_pulse        => StyleOp::Animation(AnimationPreset::Pulse);
                animate_bounce       => StyleOp::Animation(AnimationPreset::Bounce);
            }
            #[inline] pub fn transition_property_custom(mut self, props: &str) -> Self { self.set_text_str(TextStrSlot::TransitionPropertyCustom, props); self }
            #[inline] pub fn duration(mut self, ms: impl Px) -> Self { self.push_op(StyleOp::TransitionDuration(ms.to_px_raw())); self }
            #[inline] pub fn duration_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::DurationCustom, value); self }
            #[inline] pub fn ease_cubic_bezier(mut self, x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
                self.push_op(StyleOp::TransitionBezierP1(x1, y1));
                self.push_op(StyleOp::TransitionBezierP2(x2, y2));
                self
            }
            #[inline] pub fn ease_steps(mut self, count: u16, pos: StepPosition) -> Self { self.push_op(StyleOp::TransitionSteps { count: count.max(1), pos }); self }
            #[inline] pub fn ease_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::EaseCustom, value); self }
            #[inline] pub fn delay(mut self, ms: impl Px) -> Self { self.push_op(StyleOp::TransitionDelay(ms.to_px_raw())); self }
            #[inline] pub fn delay_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::DelayCustom, value); self }
            #[inline] pub fn animate_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::AnimationCustom, value); self }

            // Section 14: SVG (#181..#183)
            op_fns! {
                fill_none          => StyleOp::SvgFill(SvgPaint::None);
                fill_inherit       => StyleOp::SvgFill(SvgPaint::Inherit);
                fill_current       => StyleOp::SvgFill(SvgPaint::Current);
                fill_transparent   => StyleOp::SvgFill(SvgPaint::Color(IssColor::TRANSPARENT));
                stroke_none        => StyleOp::SvgStroke(SvgPaint::None);
                stroke_inherit     => StyleOp::SvgStroke(SvgPaint::Inherit);
                stroke_current     => StyleOp::SvgStroke(SvgPaint::Current);
                stroke_transparent => StyleOp::SvgStroke(SvgPaint::Color(IssColor::TRANSPARENT));
                stroke_0           => StyleOp::SvgStrokeWidth { val: 0.0, is_px: false };
                stroke_1           => StyleOp::SvgStrokeWidth { val: 1.0, is_px: false };
                stroke_2           => StyleOp::SvgStrokeWidth { val: 2.0, is_px: false };
            }
            #[inline] pub fn fill(mut self, c: IssColor) -> Self { self.push_op(StyleOp::SvgFill(SvgPaint::Color(c))); self }
            #[inline] pub fn stroke(mut self, c: IssColor) -> Self { self.push_op(StyleOp::SvgStroke(SvgPaint::Color(c))); self }
            #[inline] pub fn stroke_width(mut self, n: impl Px) -> Self { self.push_op(StyleOp::SvgStrokeWidth { val: n.to_px_raw(), is_px: false }); self }
            #[inline] pub fn stroke_width_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::SvgStrokeWidth { val: px.to_px_raw(), is_px: true }); self }

            // Section 15: Accessibility (#184 + sr-only / not-sr-only)
            op_fns! {
                forced_color_adjust_auto => StyleOp::ForcedColorAdjust(ForcedColorAdjust::Auto);
                forced_color_adjust_none => StyleOp::ForcedColorAdjust(ForcedColorAdjust::None);
                sr_only                  => StyleOp::SrOnly(true);
                not_sr_only              => StyleOp::SrOnly(false);
            }

            // Section 13: Interactivity (#161..#180)
            op_fns! {
                accent_auto              => StyleOp::AccentColor(AccentColor::Auto);
                accent_inherit           => StyleOp::AccentColor(AccentColor::Inherit);
                accent_current           => StyleOp::AccentColor(AccentColor::Current);
                accent_transparent       => StyleOp::AccentColor(AccentColor::Color(IssColor::TRANSPARENT));
                appearance_none          => StyleOp::Appearance(Appearance::None);
                appearance_auto          => StyleOp::Appearance(Appearance::Auto);
                caret_auto               => StyleOp::CaretColor(CaretColor::Auto);
                caret_inherit            => StyleOp::CaretColor(CaretColor::Inherit);
                caret_current            => StyleOp::CaretColor(CaretColor::Current);
                caret_transparent        => StyleOp::CaretColor(CaretColor::Color(IssColor::TRANSPARENT));
                scheme_normal            => StyleOp::ColorScheme(ColorScheme::Normal);
                scheme_dark              => StyleOp::ColorScheme(ColorScheme::Dark);
                scheme_light             => StyleOp::ColorScheme(ColorScheme::Light);
                scheme_light_dark        => StyleOp::ColorScheme(ColorScheme::LightDark);
                scheme_only_dark         => StyleOp::ColorScheme(ColorScheme::OnlyDark);
                scheme_only_light        => StyleOp::ColorScheme(ColorScheme::OnlyLight);
                cursor_auto              => StyleOp::Cursor(Cursor::Auto);
                cursor_default           => StyleOp::Cursor(Cursor::Default);
                cursor_pointer           => StyleOp::Cursor(Cursor::Pointer);
                cursor_wait              => StyleOp::Cursor(Cursor::Wait);
                cursor_text              => StyleOp::Cursor(Cursor::Text);
                cursor_move              => StyleOp::Cursor(Cursor::Move);
                cursor_help              => StyleOp::Cursor(Cursor::Help);
                cursor_not_allowed       => StyleOp::Cursor(Cursor::NotAllowed);
                cursor_none              => StyleOp::Cursor(Cursor::None);
                cursor_context_menu      => StyleOp::Cursor(Cursor::ContextMenu);
                cursor_progress          => StyleOp::Cursor(Cursor::Progress);
                cursor_cell              => StyleOp::Cursor(Cursor::Cell);
                cursor_crosshair         => StyleOp::Cursor(Cursor::Crosshair);
                cursor_vertical_text     => StyleOp::Cursor(Cursor::VerticalText);
                cursor_alias             => StyleOp::Cursor(Cursor::Alias);
                cursor_copy              => StyleOp::Cursor(Cursor::Copy);
                cursor_no_drop           => StyleOp::Cursor(Cursor::NoDrop);
                cursor_grab              => StyleOp::Cursor(Cursor::Grab);
                cursor_grabbing          => StyleOp::Cursor(Cursor::Grabbing);
                cursor_all_scroll        => StyleOp::Cursor(Cursor::AllScroll);
                cursor_col_resize        => StyleOp::Cursor(Cursor::ColResize);
                cursor_row_resize        => StyleOp::Cursor(Cursor::RowResize);
                cursor_n_resize          => StyleOp::Cursor(Cursor::NResize);
                cursor_e_resize          => StyleOp::Cursor(Cursor::EResize);
                cursor_s_resize          => StyleOp::Cursor(Cursor::SResize);
                cursor_w_resize          => StyleOp::Cursor(Cursor::WResize);
                cursor_ne_resize         => StyleOp::Cursor(Cursor::NeResize);
                cursor_nw_resize         => StyleOp::Cursor(Cursor::NwResize);
                cursor_se_resize         => StyleOp::Cursor(Cursor::SeResize);
                cursor_sw_resize         => StyleOp::Cursor(Cursor::SwResize);
                cursor_ew_resize         => StyleOp::Cursor(Cursor::EwResize);
                cursor_ns_resize         => StyleOp::Cursor(Cursor::NsResize);
                cursor_nesw_resize       => StyleOp::Cursor(Cursor::NeswResize);
                cursor_nwse_resize       => StyleOp::Cursor(Cursor::NwseResize);
                cursor_zoom_in           => StyleOp::Cursor(Cursor::ZoomIn);
                cursor_zoom_out          => StyleOp::Cursor(Cursor::ZoomOut);
                field_sizing_fixed       => StyleOp::FieldSizing(FieldSizing::Fixed);
                field_sizing_content     => StyleOp::FieldSizing(FieldSizing::Content);
                pointer_events_none      => StyleOp::PointerEvents(PointerEvents::None);
                pointer_events_auto      => StyleOp::PointerEvents(PointerEvents::Auto);
                resize_none              => StyleOp::Resize(Resize::None);
                resize                   => StyleOp::Resize(Resize::Both);
                resize_y                 => StyleOp::Resize(Resize::Vertical);
                resize_x                 => StyleOp::Resize(Resize::Horizontal);
                scroll_auto              => StyleOp::ScrollBehavior(ScrollBehavior::Auto);
                scroll_smooth            => StyleOp::ScrollBehavior(ScrollBehavior::Smooth);
                scrollbar_color_auto     => StyleOp::ScrollbarColorAuto;
                scrollbar_thumb_auto     => StyleOp::ScrollbarThumb(ScrollbarColorPart::Auto);
                scrollbar_thumb_inherit  => StyleOp::ScrollbarThumb(ScrollbarColorPart::Inherit);
                scrollbar_thumb_current  => StyleOp::ScrollbarThumb(ScrollbarColorPart::Current);
                scrollbar_thumb_transparent => StyleOp::ScrollbarThumb(ScrollbarColorPart::Color(IssColor::TRANSPARENT));
                scrollbar_track_auto     => StyleOp::ScrollbarTrack(ScrollbarColorPart::Auto);
                scrollbar_track_inherit  => StyleOp::ScrollbarTrack(ScrollbarColorPart::Inherit);
                scrollbar_track_current  => StyleOp::ScrollbarTrack(ScrollbarColorPart::Current);
                scrollbar_track_transparent => StyleOp::ScrollbarTrack(ScrollbarColorPart::Color(IssColor::TRANSPARENT));
                scrollbar_auto           => StyleOp::ScrollbarWidth(ScrollbarWidth::Auto);
                scrollbar_thin           => StyleOp::ScrollbarWidth(ScrollbarWidth::Thin);
                scrollbar_none           => StyleOp::ScrollbarWidth(ScrollbarWidth::None);
                scrollbar_gutter_auto    => StyleOp::ScrollbarGutter(ScrollbarGutter::Auto);
                scrollbar_gutter_stable  => StyleOp::ScrollbarGutter(ScrollbarGutter::Stable);
                scrollbar_gutter_both    => StyleOp::ScrollbarGutter(ScrollbarGutter::StableBothEdges);
                snap_start               => StyleOp::ScrollSnapAlign(ScrollSnapAlign::Start);
                snap_end                 => StyleOp::ScrollSnapAlign(ScrollSnapAlign::End);
                snap_center              => StyleOp::ScrollSnapAlign(ScrollSnapAlign::Center);
                snap_align_none          => StyleOp::ScrollSnapAlign(ScrollSnapAlign::None);
                snap_normal              => StyleOp::ScrollSnapStop(ScrollSnapStop::Normal);
                snap_always              => StyleOp::ScrollSnapStop(ScrollSnapStop::Always);
                snap_none                => StyleOp::ScrollSnapType(ScrollSnapType::None);
                snap_x                   => StyleOp::ScrollSnapType(ScrollSnapType::X);
                snap_y                   => StyleOp::ScrollSnapType(ScrollSnapType::Y);
                snap_both                => StyleOp::ScrollSnapType(ScrollSnapType::Both);
                snap_mandatory           => StyleOp::ScrollSnapStrictness(ScrollSnapStrictness::Mandatory);
                snap_proximity           => StyleOp::ScrollSnapStrictness(ScrollSnapStrictness::Proximity);
                touch_auto               => StyleOp::TouchAction(TouchAction::AUTO);
                touch_none               => StyleOp::TouchAction(TouchAction::NONE);
                touch_pan_x              => StyleOp::TouchAction(TouchAction::PAN_X);
                touch_pan_left           => StyleOp::TouchAction(TouchAction::PAN_LEFT);
                touch_pan_right          => StyleOp::TouchAction(TouchAction::PAN_RIGHT);
                touch_pan_y              => StyleOp::TouchAction(TouchAction::PAN_Y);
                touch_pan_up             => StyleOp::TouchAction(TouchAction::PAN_UP);
                touch_pan_down           => StyleOp::TouchAction(TouchAction::PAN_DOWN);
                touch_pinch_zoom         => StyleOp::TouchAction(TouchAction::PINCH_ZOOM);
                touch_manipulation       => StyleOp::TouchAction(TouchAction::MANIPULATION);
                select_none              => StyleOp::UserSelect(UserSelect::None);
                select_text              => StyleOp::UserSelect(UserSelect::Text);
                select_all               => StyleOp::UserSelect(UserSelect::All);
                select_auto              => StyleOp::UserSelect(UserSelect::Auto);
                will_change_auto         => StyleOp::WillChange(WillChange::Auto);
                will_change_scroll       => StyleOp::WillChange(WillChange::Scroll);
                will_change_contents     => StyleOp::WillChange(WillChange::Contents);
                will_change_transform    => StyleOp::WillChange(WillChange::Transform);
            }
            #[inline] pub fn accent(mut self, c: IssColor) -> Self { self.push_op(StyleOp::AccentColor(AccentColor::Color(c))); self }
            #[inline] pub fn accent_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::AccentColorCustom, value); self }
            #[inline] pub fn caret(mut self, c: IssColor) -> Self { self.push_op(StyleOp::CaretColor(CaretColor::Color(c))); self }
            #[inline] pub fn caret_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::CaretColorCustom, value); self }
            #[inline] pub fn cursor_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::CursorCustom, value); self }
            #[inline] pub fn scrollbar_thumb(mut self, c: IssColor) -> Self { self.push_op(StyleOp::ScrollbarThumb(ScrollbarColorPart::Color(c))); self }
            #[inline] pub fn scrollbar_track(mut self, c: IssColor) -> Self { self.push_op(StyleOp::ScrollbarTrack(ScrollbarColorPart::Color(c))); self }
            #[inline] pub fn scrollbar_color_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::ScrollbarColorCustom, value); self }
            #[inline] pub fn will_change_custom(mut self, value: &str) -> Self { self.set_text_str(TextStrSlot::WillChangeCustom, value); self }
            #[inline] pub fn scroll_m(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b1111, px: u.to_px() }); self }
            #[inline] pub fn scroll_m_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b1111, px: px.to_px_raw() }); self }
            #[inline] pub fn scroll_mx(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b1010, px: u.to_px() }); self }
            #[inline] pub fn scroll_mx_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b1010, px: px.to_px_raw() }); self }
            #[inline] pub fn scroll_my(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b0101, px: u.to_px() }); self }
            #[inline] pub fn scroll_my_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b0101, px: px.to_px_raw() }); self }
            #[inline] pub fn scroll_mt(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b0001, px: u.to_px() }); self }
            #[inline] pub fn scroll_mr(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b0010, px: u.to_px() }); self }
            #[inline] pub fn scroll_mb(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b0100, px: u.to_px() }); self }
            #[inline] pub fn scroll_ml(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b1000, px: u.to_px() }); self }
            #[inline] pub fn scroll_ms(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b1000, px: u.to_px() }); self }
            #[inline] pub fn scroll_me(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollMargin { mask: 0b0010, px: u.to_px() }); self }
            #[inline] pub fn scroll_p(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b1111, px: u.to_px() }); self }
            #[inline] pub fn scroll_p_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b1111, px: px.to_px_raw() }); self }
            #[inline] pub fn scroll_px(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b1010, px: u.to_px() }); self }
            #[inline] pub fn scroll_px_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b1010, px: px.to_px_raw() }); self }
            #[inline] pub fn scroll_py(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b0101, px: u.to_px() }); self }
            #[inline] pub fn scroll_py_px(mut self, px: impl Px) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b0101, px: px.to_px_raw() }); self }
            #[inline] pub fn scroll_pt(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b0001, px: u.to_px() }); self }
            #[inline] pub fn scroll_pr(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b0010, px: u.to_px() }); self }
            #[inline] pub fn scroll_pb(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b0100, px: u.to_px() }); self }
            #[inline] pub fn scroll_pl(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b1000, px: u.to_px() }); self }
            #[inline] pub fn scroll_ps(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b1000, px: u.to_px() }); self }
            #[inline] pub fn scroll_pe(mut self, u: impl TwUnit) -> Self { self.push_op(StyleOp::ScrollPadding { mask: 0b0010, px: u.to_px() }); self }

            // Glass presets
            #[inline] pub fn glass_sheet_dark(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-sheet-dark"); self }
            #[inline] pub fn glass_sheet_light(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-sheet-light"); self }
            #[inline] pub fn glass_sidebar(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-sidebar"); self }
            #[inline] pub fn glass_pane_dark(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-pane-dark"); self }
            #[inline] pub fn glass_pane_light(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-pane-light"); self }
            #[inline] pub fn glass_card_dark(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-card-dark"); self }
            #[inline] pub fn glass_card_light(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-card-light"); self }
            #[inline] pub fn glass_input_dark(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-input-dark"); self }
            #[inline] pub fn glass_input_light(mut self) -> Self { let _ = apply_glass_preset_sink(&mut self, "glass-input-light"); self }
        }
    };
}

impl_style_builders!(IssStyle);
impl_style_builders!(VariantBuilder);

impl VariantBuilder {
    /// Stacks another [`VariantKey`] layer on top of this builder (e.g. `.sm(|s| s.dark(|s| s.hover(|s| ...)))`).
    #[inline]
    pub fn variant(mut self, key: VariantKey, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        let entries = f(VariantBuilder::new(self.key.union(key))).into_entries();
        self.entries.extend(entries);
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
        let entries = f(VariantBuilder::new(key)).into_entries();
        self.variants.extend_from_slice(&entries);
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
        let entries = f(VariantBuilder::new(VariantKey::IMPORTANT)).into_entries();
        for entry in &entries {
            self.apply_op_raw(entry.op);
        }
        self.recompute_features();
        self.variants.extend_from_slice(&entries);
        self
    }
}
