//! Single-schema [`StyleOp`], lossless [`Decl`] stream, [`DeclStorage`], and extracted [`StateStyle`].

use crate::color::IssColor;
use super::*;

/// Canonical Tailwind CSS v4 `@layer utilities` property-group cascade order.
///
/// Shorthands strictly precede axis utilities, which strictly precede single-side/corner
/// longhands, while orthogonal properties and same-specificity peers preserve source order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[repr(transparent)]
pub struct PropertyOrder(pub u16);

impl PropertyOrder {
    // 1. Padding
    pub const PADDING_ALL: Self = Self(100);
    pub const PADDING_AXIS: Self = Self(101);
    pub const PADDING_SIDE: Self = Self(102);

    // 2. Margin
    pub const MARGIN_ALL: Self = Self(110);
    pub const MARGIN_AXIS: Self = Self(111);
    pub const MARGIN_SIDE: Self = Self(112);

    // 3. Space-between
    pub const SPACE: Self = Self(115);

    // 4. Border width & color
    pub const BORDER_WIDTH_ALL: Self = Self(120);
    pub const BORDER_WIDTH_AXIS: Self = Self(121);
    pub const BORDER_WIDTH_SIDE: Self = Self(122);
    pub const BORDER_COLOR_ALL: Self = Self(125);
    pub const BORDER_COLOR_AXIS: Self = Self(126);
    pub const BORDER_COLOR_SIDE: Self = Self(127);
    pub const BORDER_STYLE: Self = Self(128);

    // 5. Border radius
    pub const RADIUS_ALL: Self = Self(130);
    pub const RADIUS_SIDE: Self = Self(131);
    pub const RADIUS_CORNER: Self = Self(132);

    // 6. Inset / Positioning
    pub const POSITION: Self = Self(139);
    pub const INSET_ALL: Self = Self(140);
    pub const INSET_AXIS: Self = Self(141);
    pub const INSET_SIDE: Self = Self(142);
    pub const Z_INDEX: Self = Self(145);

    // 7. Sizing
    pub const SIZE_SHORTHAND: Self = Self(150);
    pub const SIZE_AXIS: Self = Self(151);
    pub const SIZE_BOUNDS: Self = Self(152);
    pub const ASPECT_RATIO: Self = Self(155);

    // 8. Gap
    pub const GAP_ALL: Self = Self(160);
    pub const GAP_AXIS: Self = Self(161);

    // 9. Overflow & Overscroll
    pub const OVERFLOW_ALL: Self = Self(170);
    pub const OVERFLOW_AXIS: Self = Self(171);
    pub const OVERSCROLL_ALL: Self = Self(175);
    pub const OVERSCROLL_AXIS: Self = Self(176);

    // 10. Scroll margin & scroll padding
    pub const SCROLL_MARGIN_ALL: Self = Self(180);
    pub const SCROLL_MARGIN_AXIS: Self = Self(181);
    pub const SCROLL_MARGIN_SIDE: Self = Self(182);
    pub const SCROLL_PADDING_ALL: Self = Self(185);
    pub const SCROLL_PADDING_AXIS: Self = Self(186);
    pub const SCROLL_PADDING_SIDE: Self = Self(187);

    // 11. Mask stops, position, size
    pub const MASK_STOP_AXIS: Self = Self(190);
    pub const MASK_POSITION: Self = Self(193);
    pub const MASK_SIZE: Self = Self(195);
    pub const MASK_PROP: Self = Self(197);

    // 12. Flexbox shorthand vs longhands
    pub const FLEX_SHORTHAND: Self = Self(200);
    pub const FLEX_LONGHAND: Self = Self(201);
    pub const FLEX_CONTAINER: Self = Self(202);
    pub const ORDER: Self = Self(203);

    // 13. Grid placement shorthand vs start/end longhands
    pub const GRID_TEMPLATE_COLS: Self = Self(208);
    pub const GRID_TEMPLATE_ROWS: Self = Self(209);
    pub const GRID_COL_SHORTHAND: Self = Self(210);
    pub const GRID_COL_LONGHAND: Self = Self(211);
    pub const GRID_ROW_SHORTHAND: Self = Self(215);
    pub const GRID_ROW_LONGHAND: Self = Self(216);
    pub const GRID_AUTO: Self = Self(218);

    // 14. 2D Alignment (`place-*` before `items-*`/`justify-*`/`content-*`/`self-*`)
    pub const PLACE_CONTENT: Self = Self(220);
    pub const ALIGN_CONTENT: Self = Self(221);
    pub const PLACE_ITEMS: Self = Self(222);
    pub const ALIGN_ITEMS: Self = Self(223);
    pub const PLACE_SELF: Self = Self(224);
    pub const ALIGN_SELF: Self = Self(225);

    // 15. Outline shorthand vs width/style/color/offset
    pub const OUTLINE_SHORTHAND: Self = Self(230);
    pub const OUTLINE_LONGHAND: Self = Self(231);

    // 16. Ring & Divide
    pub const RING: Self = Self(235);
    pub const DIVIDE: Self = Self(237);

    // 17. Table & Border spacing
    pub const BORDER_SPACING_ALL: Self = Self(240);
    pub const BORDER_SPACING_AXIS: Self = Self(241);
    pub const TABLE_PROP: Self = Self(242);

    // 18. Transforms (CSS `scale`, `translate`, `rotate`, and `transform` functions)
    pub const SCALE_ALL: Self = Self(250);
    pub const TRANSLATE_ALL: Self = Self(260);
    /// CSS `rotate` property (orthogonal to `transform: rotateX/Y/Z(...)`).
    pub const ROTATE_PROP: Self = Self(270);
    /// `transform` function list (`skewX/Y`, `rotateX/Y/Z`, `transform-none/gpu/cpu/[...]`).
    pub const TRANSFORM_FN: Self = Self(276);
    pub const TRANSFORM_ORIGIN: Self = Self(278);
    pub const PERSPECTIVE_ORIGIN: Self = Self(280);
    pub const TRANSFORM_MISC: Self = Self(282);

    // 19. Backgrounds
    pub const BG_COLOR: Self = Self(300);
    pub const BG_IMAGE: Self = Self(301);
    pub const BG_GRAD_STOP: Self = Self(302);
    pub const BG_POSITION: Self = Self(303);
    pub const BG_SIZE: Self = Self(305);
    pub const BG_MISC: Self = Self(307);

    // 20. Effects & Shadows
    pub const SHADOW: Self = Self(310);
    pub const INSET_SHADOW: Self = Self(311);
    pub const TEXT_SHADOW: Self = Self(312);
    pub const OPACITY_BLEND: Self = Self(315);

    // 21. Filters & Backdrop filters
    pub const FILTER: Self = Self(320);
    pub const DROP_SHADOW: Self = Self(321);
    pub const BACKDROP_FILTER: Self = Self(325);
    pub const CLIP_PATH: Self = Self(327);

    // 22. Typography
    pub const FONT_SIZE: Self = Self(340);
    pub const LINE_HEIGHT: Self = Self(341);
    pub const TYPO_PROP: Self = Self(345);

    // 23. Box model, layout misc, motion, SVG, interactivity, a11y, container
    pub const LAYOUT_MISC: Self = Self(360);
    pub const MOTION: Self = Self(370);
    pub const SVG: Self = Self(380);
    pub const INTERACTIVITY: Self = Self(390);
    pub const A11Y: Self = Self(395);
    pub const CONTAINER: Self = Self(398);

    /// Returns the shorthand-override [`PropertyOrder`] when a single utility token emits a
    /// canonical multi-op shorthand (such as `flex-1`, `col-span-3`, `size-4`, `inset-0`,
    /// `overflow-hidden`, `place-items-center`, `outline`, or `text-sm/6`), or `None` when each
    /// emitted [`StyleOp`] should use its own [`StyleOp::property_order`].
    #[inline]
    pub fn shorthand_override_for_token_ops(ops: &[StyleOp]) -> Option<Self> {
        if ops.len() < 2 {
            return None;
        }
        match ops {
            [StyleOp::FlexGrow(_), StyleOp::FlexShrink(_), StyleOp::FlexBasis(_)] => {
                Some(Self::FLEX_SHORTHAND)
            }
            [StyleOp::GridColStart(_), StyleOp::GridColEnd(_)] => Some(Self::GRID_COL_SHORTHAND),
            [StyleOp::GridRowStart(_), StyleOp::GridRowEnd(_)] => Some(Self::GRID_ROW_SHORTHAND),
            [StyleOp::Width(_), StyleOp::Height(_)] => Some(Self::SIZE_SHORTHAND),
            [StyleOp::PosTop(_), StyleOp::PosRight(_), StyleOp::PosBottom(_), StyleOp::PosLeft(_)] => {
                Some(Self::INSET_ALL)
            }
            [StyleOp::PosRight(_), StyleOp::PosLeft(_)]
            | [StyleOp::PosLeft(_), StyleOp::PosRight(_)]
            | [StyleOp::PosTop(_), StyleOp::PosBottom(_)]
            | [StyleOp::PosBottom(_), StyleOp::PosTop(_)] => Some(Self::INSET_AXIS),
            [StyleOp::OverflowX(_), StyleOp::OverflowY(_)] => Some(Self::OVERFLOW_ALL),
            [StyleOp::OverscrollX(_), StyleOp::OverscrollY(_)] => Some(Self::OVERSCROLL_ALL),
            [StyleOp::AlignContent(_), StyleOp::JustifyContent(_)]
            | [StyleOp::JustifyContent(_), StyleOp::AlignContent(_)] => Some(Self::PLACE_CONTENT),
            [StyleOp::AlignItems(_), StyleOp::JustifyItems(_)]
            | [StyleOp::JustifyItems(_), StyleOp::AlignItems(_)] => Some(Self::PLACE_ITEMS),
            [StyleOp::AlignSelf(_), StyleOp::JustifySelf(_)]
            | [StyleOp::JustifySelf(_), StyleOp::AlignSelf(_)] => Some(Self::PLACE_SELF),
            [StyleOp::OutlineStyle(_), StyleOp::OutlineWidth(_)]
            | [StyleOp::OutlineWidth(_), StyleOp::OutlineStyle(_)] => Some(Self::OUTLINE_SHORTHAND),
            [StyleOp::FontSize { .. }, StyleOp::LineHeight(_)] => Some(Self::FONT_SIZE),
            _ => None,
        }
    }

    /// Returns the shorthand-override [`PropertyOrder`] when a single utility token emits
    /// multiple theme-variable bindings for a canonical shorthand (such as `size-(--s)`),
    /// ensuring `tw!("w-10 size-(--s)")` keeps `w-10` ahead of `size-(--s)`.
    #[inline]
    pub fn shorthand_override_for_theme_bindings(bindings: &[ThemeVarBinding]) -> Option<Self> {
        if bindings.len() < 2 {
            return None;
        }
        match bindings {
            [a, b]
                if a.target == ThemeVarTarget::Width && b.target == ThemeVarTarget::Height =>
            {
                Some(Self::SIZE_SHORTHAND)
            }
            _ => None,
        }
    }

    /// Returns a compact family ID when this [`PropertyOrder`] participates in a shorthand < axis
    /// < longhand cascade group, so fluent builders only bump `merge_layer` when a lower-order
    /// shorthand overrides a higher-order longhand in the **same** property family (zero
    /// cross-property layer creep).
    #[inline]
    pub const fn family_id(self) -> Option<u8> {
        match self.0 {
            100..=102 => Some(1),  // padding
            110..=112 => Some(2),  // margin
            120..=122 => Some(3),  // border-width
            125..=127 => Some(4),  // border-color
            130..=132 => Some(5),  // border-radius
            140..=142 => Some(6),  // inset
            150..=152 => Some(7),  // sizing
            160..=161 => Some(8),  // gap
            170..=171 => Some(9),  // overflow
            175..=176 => Some(10), // overscroll
            180..=182 => Some(11), // scroll-margin
            185..=187 => Some(12), // scroll-padding
            190..=191 => Some(13), // mask stops/image
            200..=201 => Some(14), // flex
            210..=211 => Some(15), // grid-col
            215..=216 => Some(16), // grid-row
            220..=221 => Some(17), // place-content
            222..=223 => Some(18), // place-items
            224..=225 => Some(19), // place-self
            230..=231 => Some(20), // outline
            240..=241 => Some(21), // border-spacing
            250..=251 => Some(22), // scale
            260..=261 => Some(23), // translate
            275..=276 => Some(24), // skew / transform-fn
            340..=341 => Some(25), // font-size / line-height
            _ => None,
        }
    }
}

///
/// Replaces the duplicated 87-field `StylePatch` mirror completely.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StyleOp {
    /// Padding sides (`mask`: bit0=top, bit1=right, bit2=bottom, bit3=left).
    Pad { mask: u8, px: f32 },
    /// Logical inline padding (`mask`: bit0=inline-start, bit1=inline-end).
    PadLogical { mask: u8, px: f32 },
    /// Margin sides (`mask`: bit0=top, bit1=right, bit2=bottom, bit3=left).
    Margin { mask: u8, px: f32 },
    /// Logical inline margin (`mask`: bit0=inline-start, bit1=inline-end, bit4=clear_auto).
    MarginLogical { mask: u8, px: f32 },
    /// Auto margin sides (`mask`: bit0=top, bit1=right, bit2=bottom, bit3=left).
    MarginAuto(u8),
    /// Logical inline auto margin (`mask`: bit0=inline-start, bit1=inline-end).
    MarginAutoLogical(u8),
    MarginXAuto,
    /// Space-between utilities (`space-x-*`, `space-y-*`, `space-x-reverse`, `space-y-reverse`).
    SpaceX(f32),
    SpaceY(f32),
    SpaceXReverse,
    SpaceYReverse,
    /// Gap axes (`mask`: bit0=x, bit1=y).
    Gap { mask: u8, px: f32 },

    // Sizing (physical + logical)
    Width(IssLength),
    Height(IssLength),
    MinWidth(IssLength),
    MaxWidth(IssLength),
    MinHeight(IssLength),
    MaxHeight(IssLength),
    InlineSize(IssLength),
    MinInlineSize(IssLength),
    MaxInlineSize(IssLength),
    BlockSize(IssLength),
    MinBlockSize(IssLength),
    MaxBlockSize(IssLength),
    AspectRatio(AspectRatio),

    // Multi-Column & Breaks
    Columns(Columns),
    BreakBefore(BreakEdge),
    BreakAfter(BreakEdge),
    BreakInside(BreakInside),
    BoxDecorationBreak(BoxDecorationBreak),

    // Box Model, Display, Visibility, Float/Clear, Isolation, Replaced Media
    BoxSizing(BoxSizing),
    Display(Display),
    Visibility(Visibility),
    Float(Float),
    Clear(Clear),
    Isolation(Isolation),
    ObjectFit(ObjectFit),
    ObjectPosition(ObjectPosition),

    // Flexbox
    FlexDirection(FlexDirection),
    FlexWrap(FlexWrap),
    FlexBasis(IssLength),
    FlexGrow(f32),
    FlexShrink(f32),
    Order(i32),

    // Grid
    GridColsNone,
    GridColsSubgrid,
    GridColsRepeat(u8),
    GridColsResetTracks,
    GridColsPushTrack(CompactGridTrack),
    GridRowsNone,
    GridRowsSubgrid,
    GridRowsRepeat(u8),
    GridRowsResetTracks,
    GridRowsPushTrack(CompactGridTrack),
    GridColStart(GridLine),
    GridColEnd(GridLine),
    GridRowStart(GridLine),
    GridRowEnd(GridLine),
    GridAutoFlow(GridAutoFlow),
    GridAutoColumns(CompactGridTrack),
    GridAutoRows(CompactGridTrack),

    // 2D Alignment
    JustifyContent(JustifyContent),
    JustifyItems(JustifyItems),
    JustifySelf(JustifySelf),
    AlignContent(AlignContent),
    AlignItems(AlignItems),
    AlignSelf(AlignSelf),

    // Overflow & Overscroll
    OverflowX(Overflow),
    OverflowY(Overflow),
    OverscrollX(OverscrollBehavior),
    OverscrollY(OverscrollBehavior),

    // Positioning & Stacking
    Position(Position),
    PosTop(IssOffset),
    PosRight(IssOffset),
    PosBottom(IssOffset),
    PosLeft(IssOffset),
    InsetInlineStart(IssOffset),
    InsetInlineEnd(IssOffset),
    ZIndex(ZIndex),

    // Backgrounds & Opacity
    Bg(IssColor),
    BgColorKeyword(BgColorKeyword),
    BgAttachment(BgAttachment),
    BgClip(BgClip),
    BgOrigin(BgOrigin),
    BgPositionPreset(BgPositionPreset),
    BgPosX(BgCoord),
    BgPosY(BgCoord),
    BgRepeat(BgRepeat),
    BgSizePreset(BgSizePreset),
    BgSizeX(BgSizeDim),
    BgSizeY(BgSizeDim),
    BgImageNone,
    BgLinearDir(GradientDirection),
    BgLinearAngle(f32),
    BgRadial,
    BgRadialShape(RadialShape),
    BgRadialExtent(RadialExtent),
    BgGradAtX(BgCoord),
    BgGradAtY(BgCoord),
    BgConic(f32),
    BgInterp(GradientInterp),
    BgFromColor(IssColor),
    BgFromColorKeyword(BgColorKeyword),
    BgFromPos(f32),
    BgViaColor(IssColor),
    BgViaColorKeyword(BgColorKeyword),
    BgViaPos(f32),
    BgViaNone,
    BgToColor(IssColor),
    BgToColorKeyword(BgColorKeyword),
    BgToPos(f32),
    BgImageStrReset,
    BgImageStrChunk { len: u8, bytes: [u8; 10] },
    Opacity(f32),

    // Borders, Radius, Ring, Divide, Outline
    BorderWidth { mask: u8, px: f32 },
    /// Logical inline border widths (`mask`: bit0=inline-start, bit1=inline-end).
    BorderWidthLogical { mask: u8, px: f32 },
    BorderColor(IssColor),
    BorderSideColor { mask: u8, color: IssColor },
    /// Logical inline border side colors (`mask`: bit0=inline-start, bit1=inline-end).
    BorderSideColorLogical { mask: u8, color: IssColor },
    BorderSideColorKeyword { mask: u8, kw: BorderColorKeyword },
    /// Logical inline border side color keywords (`mask`: bit0=inline-start, bit1=inline-end).
    BorderSideColorKeywordLogical { mask: u8, kw: BorderColorKeyword },
    BorderColorKeyword(BorderColorKeyword),
    BorderStyle(BorderStyle),
    BorderRadius { mask: u8, px: f32 },
    /// Logical corner radii (`mask`: bit0=start-start, bit1=start-end, bit2=end-end, bit3=end-start).
    BorderRadiusLogical { mask: u8, px: f32 },
    RingWidth(f32),
    RingColor(IssColor),
    DivideX(f32),
    DivideY(f32),
    DivideColor(IssColor),
    DivideColorKeyword(BorderColorKeyword),
    DivideStyle(BorderStyle),
    DivideXReverse,
    DivideYReverse,
    OutlineWidth(f32),
    OutlineColor(OutlineColor),
    OutlineStyle(OutlineStyle),
    OutlineOffset(f32),

    // Typography
    FontSize { px: f32, paired_lh_idx: u8 },
    LineHeight(LineHeight),
    FontWeight(FontWeight),
    FontFamily(FontFamily),
    FontStyle(FontStyle),
    FontSmoothing(FontSmoothing),
    FontStretch(FontStretch),
    FontVariantNumeric(FontVariantNumeric),
    LetterSpacing(LetterSpacing),
    LineClamp(LineClamp),
    ListStyleType(ListStyleType),
    ListStylePosition(ListStylePosition),
    ListStyleImage(ListStyleImage),
    TextColor(IssColor),
    TextColorKeyword(TextColorKeyword),
    TextAlign(TextAlign),
    TextDecorationLine(TextDecorationLine),
    TextDecorationColor(DecorationColor),
    TextDecorationStyle(TextDecorationStyle),
    TextDecorationThickness(TextDecorationThickness),
    TextUnderlineOffset(TextUnderlineOffset),
    TextTransform(TextTransform),
    TextOverflow(TextOverflow),
    TextWrap(TextWrap),
    TextIndent(f32),
    TabSize(u8),
    VerticalAlign(VerticalAlign),
    WhiteSpace(WhiteSpace),
    WhitespaceNowrap,
    Truncate,
    WordBreak(WordBreak),
    OverflowWrap(OverflowWrap),
    Hyphens(Hyphens),
    ContentValue(ContentValue),
    /// Resets a cold inline string slot before chunked writes (`<= 16 B`).
    TextStrReset(TextStrSlot),
    /// Appends up to 10 UTF-8 bytes into a cold inline string slot (`<= 16 B`).
    TextStrChunk { slot: TextStrSlot, len: u8, bytes: [u8; 10] },

    // Section 8: Effects (#106..#119)
    Shadow(ShadowPreset),
    ShadowColor(ShadowColor),
    ShadowAlpha(f32),
    ShadowCustom(CompactShadow),
    InsetShadow(InsetShadowPreset),
    InsetShadowColor(ShadowColor),
    InsetShadowAlpha(f32),
    InsetShadowCustom(CompactShadow),
    RingInset,
    RingColorKeyword(BorderColorKeyword),
    InsetRingWidth(f32),
    InsetRingColor(ShadowColor),
    TextShadow(TextShadowPreset),
    TextShadowColor(ShadowColor),
    TextShadowAlpha(f32),
    TextShadowCustom(CompactShadow),
    MixBlendMode(MixBlendMode),
    BgBlendMode(BgBlendMode),
    MaskClip(MaskClip),
    MaskComposite(MaskComposite),
    MaskMode(MaskMode),
    MaskOrigin(MaskOrigin),
    MaskPosPreset(BgPositionPreset),
    MaskPosX(BgCoord),
    MaskPosY(BgCoord),
    MaskRepeat(MaskRepeat),
    MaskSizePreset(BgSizePreset),
    MaskSizeX(BgSizeDim),
    MaskSizeY(BgSizeDim),
    MaskType(MaskType),
    MaskNone,
    MaskLinearAngle(f32),
    MaskRadial,
    MaskRadialShape(RadialShape),
    MaskRadialExtent(RadialExtent),
    MaskRadialAtX(BgCoord),
    MaskRadialAtY(BgCoord),
    MaskConicAngle(f32),
    /// Sets stop color on one or more mask layers (`mask` bits 0..7 = T,R,B,L,Linear,Radial,Conic).
    MaskStopColor { mask: u8, is_to: bool, color: IssColor },
    /// Sets stop position on one or more mask layers (`mask` bits 0..7 = T,R,B,L,Linear,Radial,Conic).
    MaskStopPos { mask: u8, is_to: bool, is_px: bool, val: f32 },

    // Section 9: Filters & Backdrop Filters (#120..#139)
    FilterNone,
    FilterBlur(f32),
    FilterBlurNone,
    FilterBrightness(f32),
    FilterContrast(f32),
    FilterDropShadow(DropShadowPreset),
    FilterDropShadowColor(ShadowColor),
    FilterDropShadowAlpha(f32),
    FilterDropShadowCustom(CompactShadow),
    FilterGrayscale(f32),
    FilterHueRotate(f32),
    FilterInvert(f32),
    FilterSaturate(f32),
    FilterSepia(f32),
    BackdropFilterNone,
    BackdropBlur(f32),
    BackdropBlurNone,
    BackdropBrightness(f32),
    BackdropContrast(f32),
    BackdropGrayscale(f32),
    BackdropHueRotate(f32),
    BackdropInvert(f32),
    BackdropOpacity(f32),
    BackdropSaturate(f32),
    BackdropSepia(f32),

    // Section 10: Tables (#140..#143)
    BorderCollapse(BorderCollapse),
    BorderSpacing(f32),
    BorderSpacingX(f32),
    BorderSpacingY(f32),
    TableLayout(TableLayout),
    CaptionSide(CaptionSide),

    // Section 12: Transforms & Zoom (#150..#160)
    BackfaceVisibility(BackfaceVisibility),
    Perspective(f32),
    PerspectiveNone,
    PerspectiveOriginPreset(BgPositionPreset),
    PerspectiveOriginX(BgCoord),
    PerspectiveOriginY(BgCoord),
    Rotate(f32),
    RotateNone,
    RotateX(f32),
    RotateY(f32),
    RotateZ(f32),
    Scale(f32),
    ScaleX(f32),
    ScaleY(f32),
    ScaleZ(f32),
    Scale3d,
    ScaleNone,
    Skew(f32),
    SkewX(f32),
    SkewY(f32),
    TransformNone,
    TransformGpu,
    TransformCpu,
    TransformOriginPreset(BgPositionPreset),
    TransformOriginX(BgCoord),
    TransformOriginY(BgCoord),
    TransformOriginZ(f32),
    TransformOriginClearZ,
    TransformStyle(TransformStyle),
    Translate(BgCoord),
    TranslateX(BgCoord),
    TranslateY(BgCoord),
    TranslateZ(f32),
    Translate3d,
    TranslateNone,
    Zoom(f32),
    ZoomNormal,

    // Section 11: Transitions & Animation (#144..#149)
    TransitionProperty(TransitionProperty),
    TransitionBehavior(TransitionBehavior),
    TransitionDuration(f32),
    TransitionDurationInitial,
    TransitionDelay(f32),
    TransitionTiming(TransitionTiming),
    TransitionBezierP1(f32, f32),
    TransitionBezierP2(f32, f32),
    TransitionSteps { count: u16, pos: StepPosition },
    Animation(AnimationPreset),

    // Section 14: SVG (#181..#183)
    SvgFill(SvgPaint),
    SvgStroke(SvgPaint),
    SvgStrokeWidth { val: f32, is_px: bool },

    // Section 15: Accessibility (#184 + sr-only / not-sr-only)
    ForcedColorAdjust(ForcedColorAdjust),
    SrOnly(bool),

    // Section 13: Interactivity (#161..#180)
    AccentColor(AccentColor),
    Appearance(Appearance),
    CaretColor(CaretColor),
    ColorScheme(ColorScheme),
    Cursor(Cursor),
    FieldSizing(FieldSizing),
    PointerEvents(PointerEvents),
    Resize(Resize),
    ScrollBehavior(ScrollBehavior),
    ScrollbarThumb(ScrollbarColorPart),
    ScrollbarTrack(ScrollbarColorPart),
    ScrollbarColorAuto,
    ScrollbarWidth(ScrollbarWidth),
    ScrollbarGutter(ScrollbarGutter),
    ScrollMargin { mask: u8, px: f32 },
    ScrollPadding { mask: u8, px: f32 },
    ScrollSnapAlign(ScrollSnapAlign),
    ScrollSnapStop(ScrollSnapStop),
    ScrollSnapType(ScrollSnapType),
    ScrollSnapStrictness(ScrollSnapStrictness),
    TouchAction(TouchAction),
    UserSelect(UserSelect),
    WillChange(WillChange),

    // Container Queries (`@container`, `@container-normal`)
    ContainerType(ContainerType),
}

/// Single-source-of-truth static metadata for every [`StyleOp`] variant.
///
/// Returned by [`StyleOp::meta`] via ONE exhaustive `match` with ZERO wildcard arms,
/// ensuring adding a new [`StyleOp`] triggers a compile error if its canonical
/// [`PropertyOrder`], implied [`FeatureFlags`], or single-slot deduplication key is omitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StyleOpMeta {
    pub property_order: PropertyOrder,
    pub features: FeatureFlags,
    pub single_slot_key: Option<u8>,
}

impl StyleOpMeta {
    #[inline]
    const fn of(property_order: PropertyOrder) -> Self {
        Self {
            property_order,
            features: FeatureFlags::NONE,
            single_slot_key: None,
        }
    }

    #[inline]
    const fn with_features(mut self, features: FeatureFlags) -> Self {
        self.features = self.features.union(features);
        self
    }

    #[inline]
    const fn with_slot(mut self, slot: u8) -> Self {
        self.single_slot_key = Some(slot);
        self
    }
}

impl StyleOp {
    /// Single-source-of-truth exhaustive metadata for every [`StyleOp`] variant.
    ///
    /// Intentionally has NO wildcard arm so adding any new [`StyleOp`] forces a compile error
    /// until its canonical Tailwind CSS v4 [`PropertyOrder`], implied [`FeatureFlags`], and
    /// deduplication slot are assigned in one place.
    #[inline]
    pub const fn meta(self) -> StyleOpMeta {
        use FeatureFlags as F;
        use PropertyOrder as P;
        use StyleOpMeta as M;
        match self {
            // Padding
            Self::Pad { mask, .. } => M::of(match (mask & 0x0F).count_ones() {
                4 => P::PADDING_ALL,
                2 => P::PADDING_AXIS,
                _ => P::PADDING_SIDE,
            }),
            Self::PadLogical { mask, .. } => M::of(if (mask & 0b11) == 0b11 {
                P::PADDING_AXIS
            } else {
                P::PADDING_SIDE
            })
            .with_features(F::HAS_LOGICAL_PROPS),

            // Margin
            Self::Margin { mask, .. } => M::of(match (mask & 0x0F).count_ones() {
                4 => P::MARGIN_ALL,
                2 => P::MARGIN_AXIS,
                _ => P::MARGIN_SIDE,
            })
            .with_features(F::HAS_MARGIN),
            Self::MarginLogical { mask, .. } | Self::MarginAutoLogical(mask) => {
                M::of(if (mask & 0b11) == 0b11 {
                    P::MARGIN_AXIS
                } else {
                    P::MARGIN_SIDE
                })
                .with_features(F::HAS_MARGIN.union(F::HAS_LOGICAL_PROPS))
            }
            Self::MarginAuto(mask) => M::of(match (mask & 0x0F).count_ones() {
                4 => P::MARGIN_ALL,
                2 => P::MARGIN_AXIS,
                _ => P::MARGIN_SIDE,
            })
            .with_features(F::HAS_MARGIN),
            Self::MarginXAuto => M::of(P::MARGIN_AXIS).with_features(F::HAS_MARGIN),

            // Space-between
            Self::SpaceX(_) | Self::SpaceY(_) | Self::SpaceXReverse | Self::SpaceYReverse => {
                M::of(P::SPACE).with_features(F::HAS_SPACE_BETWEEN)
            }

            // Gap
            Self::Gap { mask, .. } => M::of(if (mask & 0b11) == 0b11 {
                P::GAP_ALL
            } else {
                P::GAP_AXIS
            }),

            // Sizing
            Self::Width(len) | Self::Height(len) | Self::InlineSize(len) | Self::BlockSize(len) => {
                let mut m = M::of(P::SIZE_AXIS);
                if matches!(
                    len,
                    IssLength::Fraction(_, _) | IssLength::Percent(_) | IssLength::CalcLinear(_, _)
                ) {
                    m = m.with_features(F::HAS_ASPECT_OR_SIZED);
                }
                m
            }
            Self::MinWidth(_)
            | Self::MinHeight(_)
            | Self::MaxHeight(_)
            | Self::MinInlineSize(_)
            | Self::MinBlockSize(_)
            | Self::MaxBlockSize(_) => M::of(P::SIZE_BOUNDS)
                .with_features(F::HAS_ASPECT_OR_SIZED.union(F::HAS_FLEX_GRID_META)),
            Self::MaxWidth(len) | Self::MaxInlineSize(len) => {
                let mut m = M::of(P::SIZE_BOUNDS);
                if matches!(
                    len,
                    IssLength::Full
                        | IssLength::Fraction(_, _)
                        | IssLength::Percent(_)
                        | IssLength::CalcLinear(_, _)
                ) {
                    m = m.with_features(F::HAS_ASPECT_OR_SIZED);
                }
                m
            }
            Self::AspectRatio(_) => M::of(P::ASPECT_RATIO).with_features(F::HAS_ASPECT_OR_SIZED),

            // Multi-Column, Breaks, Box Model, Display, Visibility, Float/Clear, Isolation, Media
            Self::Columns(_) => M::of(P::LAYOUT_MISC),
            Self::BreakBefore(_) | Self::BreakAfter(_) | Self::BreakInside(_) => {
                M::of(P::LAYOUT_MISC).with_features(F::HAS_BREAK_META)
            }
            Self::BoxDecorationBreak(_) | Self::ObjectFit(_) | Self::ObjectPosition(_) => {
                M::of(P::LAYOUT_MISC)
            }
            Self::BoxSizing(bs) => {
                let mut m = M::of(P::LAYOUT_MISC);
                if matches!(bs, BoxSizing::Content) {
                    m = m.with_features(F::HAS_ASPECT_OR_SIZED);
                }
                m
            }
            Self::Display(d) => {
                let mut m = M::of(P::LAYOUT_MISC).with_slot(12);
                if matches!(d, Display::None) {
                    m = m.with_features(F::HAS_VISIBILITY_OR_HIDDEN);
                }
                m
            }
            Self::Visibility(v) => {
                let mut m = M::of(P::LAYOUT_MISC).with_slot(13);
                if matches!(v, Visibility::Hidden | Visibility::Collapse) {
                    m = m.with_features(F::HAS_VISIBILITY_OR_HIDDEN);
                }
                m
            }
            Self::Float(fl) => {
                let mut m = M::of(P::LAYOUT_MISC).with_features(F::HAS_FLOAT_OR_CLEAR);
                if matches!(fl, Float::Start | Float::End) {
                    m = m.with_features(F::HAS_LOGICAL_PROPS);
                }
                m
            }
            Self::Clear(cl) => {
                let mut m = M::of(P::LAYOUT_MISC).with_features(F::HAS_FLOAT_OR_CLEAR);
                if matches!(cl, Clear::Start | Clear::End) {
                    m = m.with_features(F::HAS_LOGICAL_PROPS);
                }
                m
            }
            Self::Isolation(iso) => {
                let mut m = M::of(P::LAYOUT_MISC);
                if matches!(iso, Isolation::Isolate) {
                    m = m.with_features(F::HAS_ISOLATION);
                }
                m
            }

            // Flexbox
            Self::FlexDirection(_) => M::of(P::FLEX_CONTAINER),
            Self::FlexWrap(_) => M::of(P::FLEX_CONTAINER).with_slot(18),
            Self::FlexBasis(_) | Self::FlexGrow(_) | Self::FlexShrink(_) => {
                M::of(P::FLEX_LONGHAND).with_features(F::HAS_FLEX_GRID_META)
            }
            Self::Order(_) => M::of(P::ORDER).with_features(F::HAS_FLEX_GRID_META),

            // Grid
            Self::GridColsNone
            | Self::GridColsSubgrid
            | Self::GridColsRepeat(_)
            | Self::GridColsResetTracks
            | Self::GridColsPushTrack(_) => M::of(P::GRID_TEMPLATE_COLS),
            Self::GridRowsNone
            | Self::GridRowsSubgrid
            | Self::GridRowsRepeat(_)
            | Self::GridRowsResetTracks
            | Self::GridRowsPushTrack(_) => M::of(P::GRID_TEMPLATE_ROWS),
            Self::GridColStart(_) | Self::GridColEnd(_) => {
                M::of(P::GRID_COL_LONGHAND).with_features(F::HAS_FLEX_GRID_META)
            }
            Self::GridRowStart(_) | Self::GridRowEnd(_) => {
                M::of(P::GRID_ROW_LONGHAND).with_features(F::HAS_FLEX_GRID_META)
            }
            Self::GridAutoFlow(_) | Self::GridAutoColumns(_) | Self::GridAutoRows(_) => {
                M::of(P::GRID_AUTO)
            }

            // 2D Alignment
            Self::JustifyContent(_) | Self::AlignContent(_) => M::of(P::ALIGN_CONTENT),
            Self::JustifyItems(_) | Self::AlignItems(_) => M::of(P::ALIGN_ITEMS),
            Self::JustifySelf(_) | Self::AlignSelf(_) => {
                M::of(P::ALIGN_SELF).with_features(F::HAS_FLEX_GRID_META)
            }

            // Overflow & Overscroll
            Self::OverflowX(ov) => {
                let mut m = M::of(P::OVERFLOW_AXIS).with_slot(19);
                if matches!(ov, Overflow::Visible) {
                    m = m.with_features(F::HAS_OVERFLOW_VISIBLE);
                } else {
                    m = m.with_features(F::HAS_CLIP_OR_SCROLL);
                }
                m
            }
            Self::OverflowY(ov) => {
                let mut m = M::of(P::OVERFLOW_AXIS).with_slot(20);
                if matches!(ov, Overflow::Visible) {
                    m = m.with_features(F::HAS_OVERFLOW_VISIBLE);
                } else {
                    m = m.with_features(F::HAS_CLIP_OR_SCROLL);
                }
                m
            }
            Self::OverscrollX(_) | Self::OverscrollY(_) => {
                M::of(P::OVERSCROLL_AXIS).with_features(F::HAS_CLIP_OR_SCROLL)
            }

            // Positioning & Stacking
            Self::Position(p) => {
                let mut m = M::of(P::POSITION).with_slot(14);
                if matches!(p, Position::Absolute | Position::Fixed | Position::Sticky) {
                    m = m.with_features(F::HAS_POSITION);
                }
                m
            }
            Self::PosTop(_) | Self::PosRight(_) | Self::PosBottom(_) | Self::PosLeft(_) => {
                M::of(P::INSET_SIDE).with_features(F::HAS_POSITION)
            }
            Self::InsetInlineStart(_) | Self::InsetInlineEnd(_) => {
                M::of(P::INSET_SIDE).with_features(F::HAS_POSITION.union(F::HAS_LOGICAL_PROPS))
            }
            Self::ZIndex(_) => M::of(P::Z_INDEX).with_slot(15),

            // Backgrounds & Opacity
            Self::Bg(_) => M::of(P::BG_COLOR).with_slot(1),
            Self::BgColorKeyword(_) => M::of(P::BG_COLOR).with_slot(1),
            Self::BgAttachment(_) | Self::BgClip(_) | Self::BgOrigin(_) | Self::BgRepeat(_) => {
                M::of(P::BG_MISC).with_features(F::HAS_BG_EFFECTS)
            }
            Self::BgPositionPreset(_) | Self::BgPosX(_) | Self::BgPosY(_) => {
                M::of(P::BG_POSITION).with_features(F::HAS_BG_EFFECTS)
            }
            Self::BgSizePreset(_) | Self::BgSizeX(_) | Self::BgSizeY(_) => {
                M::of(P::BG_SIZE).with_features(F::HAS_BG_EFFECTS)
            }
            Self::BgImageNone
            | Self::BgLinearDir(_)
            | Self::BgLinearAngle(_)
            | Self::BgRadial
            | Self::BgRadialShape(_)
            | Self::BgRadialExtent(_)
            | Self::BgGradAtX(_)
            | Self::BgGradAtY(_)
            | Self::BgConic(_)
            | Self::BgInterp(_)
            | Self::BgImageStrReset
            | Self::BgImageStrChunk { .. } => M::of(P::BG_IMAGE).with_features(F::HAS_BG_EFFECTS),
            Self::BgFromColor(_)
            | Self::BgFromColorKeyword(_)
            | Self::BgFromPos(_)
            | Self::BgViaColor(_)
            | Self::BgViaColorKeyword(_)
            | Self::BgViaPos(_)
            | Self::BgViaNone
            | Self::BgToColor(_)
            | Self::BgToColorKeyword(_)
            | Self::BgToPos(_) => M::of(P::BG_GRAD_STOP).with_features(F::HAS_BG_EFFECTS),
            Self::Opacity(_) => M::of(P::OPACITY_BLEND).with_slot(5),

            // Borders, Radius, Ring, Divide, Outline
            Self::BorderWidth { mask, .. } => {
                let ones = (mask & 0x0F).count_ones();
                let mut m = M::of(match ones {
                    4 => P::BORDER_WIDTH_ALL,
                    2 => P::BORDER_WIDTH_AXIS,
                    _ => P::BORDER_WIDTH_SIDE,
                });
                if ones < 4 {
                    m = m.with_features(F::HAS_PER_SIDE_BORDER);
                }
                m
            }
            Self::BorderWidthLogical { mask, .. } => M::of(if (mask & 0b11) == 0b11 {
                P::BORDER_WIDTH_AXIS
            } else {
                P::BORDER_WIDTH_SIDE
            })
            .with_features(F::HAS_PER_SIDE_BORDER.union(F::HAS_LOGICAL_PROPS)),
            Self::BorderColor(_) | Self::BorderColorKeyword(_) => M::of(P::BORDER_COLOR_ALL),
            Self::BorderSideColor { mask, .. } | Self::BorderSideColorKeyword { mask, .. } => {
                M::of(if (mask & 0x0F).count_ones() == 2 {
                    P::BORDER_COLOR_AXIS
                } else {
                    P::BORDER_COLOR_SIDE
                })
                .with_features(F::HAS_BORDER_OUTLINE)
            }
            Self::BorderSideColorLogical { mask, .. }
            | Self::BorderSideColorKeywordLogical { mask, .. } => {
                M::of(if (mask & 0b11) == 0b11 {
                    P::BORDER_COLOR_AXIS
                } else {
                    P::BORDER_COLOR_SIDE
                })
                .with_features(F::HAS_BORDER_OUTLINE.union(F::HAS_LOGICAL_PROPS))
            }
            Self::BorderStyle(_) => {
                M::of(P::BORDER_STYLE).with_features(F::HAS_BORDER_OUTLINE).with_slot(17)
            }
            Self::BorderRadius { mask, .. } => M::of(match (mask & 0x0F).count_ones() {
                4 => P::RADIUS_ALL,
                2 => P::RADIUS_SIDE,
                _ => P::RADIUS_CORNER,
            }),
            Self::BorderRadiusLogical { mask, .. } => M::of(match (mask & 0x0F).count_ones() {
                4 => P::RADIUS_ALL,
                2 => P::RADIUS_SIDE,
                _ => P::RADIUS_CORNER,
            })
            .with_features(F::HAS_LOGICAL_PROPS),
            Self::RingWidth(_) => M::of(P::RING).with_features(F::HAS_RING).with_slot(6),
            Self::RingColor(_) | Self::RingColorKeyword(_) => {
                M::of(P::RING).with_features(F::HAS_RING).with_slot(3)
            }
            Self::RingInset | Self::InsetRingWidth(_) | Self::InsetRingColor(_) => {
                M::of(P::RING).with_features(F::HAS_RING.union(F::HAS_EFFECTS))
            }
            Self::DivideColor(_) | Self::DivideColorKeyword(_) => {
                M::of(P::DIVIDE).with_features(F::HAS_BORDER_OUTLINE).with_slot(4)
            }
            Self::DivideX(_)
            | Self::DivideY(_)
            | Self::DivideStyle(_)
            | Self::DivideXReverse
            | Self::DivideYReverse => M::of(P::DIVIDE).with_features(F::HAS_BORDER_OUTLINE),
            Self::OutlineWidth(_) => {
                M::of(P::OUTLINE_LONGHAND).with_features(F::HAS_BORDER_OUTLINE).with_slot(7)
            }
            Self::OutlineColor(_) => {
                M::of(P::OUTLINE_LONGHAND).with_features(F::HAS_BORDER_OUTLINE).with_slot(8)
            }
            Self::OutlineStyle(_) => {
                M::of(P::OUTLINE_LONGHAND).with_features(F::HAS_BORDER_OUTLINE).with_slot(9)
            }
            Self::OutlineOffset(_) => {
                M::of(P::OUTLINE_LONGHAND).with_features(F::HAS_BORDER_OUTLINE).with_slot(10)
            }

            // Typography
            Self::FontSize { .. } => M::of(P::FONT_SIZE),
            Self::LineHeight(_) => M::of(P::LINE_HEIGHT),
            Self::FontWeight(_) => M::of(P::TYPO_PROP).with_slot(16),
            Self::FontFamily(_) | Self::FontStyle(_) | Self::WhiteSpace(_) | Self::WhitespaceNowrap => {
                M::of(P::TYPO_PROP)
            }
            Self::TextColor(_) | Self::TextColorKeyword(_) => M::of(P::TYPO_PROP).with_slot(2),
            Self::TextAlign(ta) => {
                let mut m = M::of(P::TYPO_PROP);
                if matches!(ta, TextAlign::Start | TextAlign::End) {
                    m = m.with_features(F::HAS_LOGICAL_PROPS);
                }
                m
            }
            Self::Truncate => M::of(P::TYPO_PROP).with_features(F::HAS_CLIP_OR_SCROLL),
            Self::ListStyleType(_) | Self::ListStylePosition(_) | Self::ListStyleImage(_) => {
                M::of(P::TYPO_PROP)
                    .with_features(F::HAS_EXTENDED_TYPOGRAPHY.union(F::HAS_LIST_STYLE))
            }
            Self::FontSmoothing(_)
            | Self::FontStretch(_)
            | Self::FontVariantNumeric(_)
            | Self::LetterSpacing(_)
            | Self::LineClamp(_)
            | Self::TextDecorationLine(_)
            | Self::TextDecorationColor(_)
            | Self::TextDecorationStyle(_)
            | Self::TextDecorationThickness(_)
            | Self::TextUnderlineOffset(_)
            | Self::TextTransform(_)
            | Self::TextOverflow(_)
            | Self::TextWrap(_)
            | Self::TextIndent(_)
            | Self::TabSize(_)
            | Self::VerticalAlign(_)
            | Self::WordBreak(_)
            | Self::OverflowWrap(_)
            | Self::Hyphens(_)
            | Self::ContentValue(_) => M::of(P::TYPO_PROP).with_features(F::HAS_EXTENDED_TYPOGRAPHY),
            Self::TextStrReset(slot) | Self::TextStrChunk { slot, .. } => {
                M::of(slot.property_order()).with_features(slot.implied_features())
            }

            // Effects & Masks
            Self::Shadow(_) => M::of(P::SHADOW),
            Self::ShadowColor(_) | Self::ShadowAlpha(_) | Self::ShadowCustom(_) => {
                M::of(P::SHADOW).with_features(F::HAS_EFFECTS)
            }
            Self::InsetShadow(_)
            | Self::InsetShadowColor(_)
            | Self::InsetShadowAlpha(_)
            | Self::InsetShadowCustom(_) => M::of(P::INSET_SHADOW).with_features(F::HAS_EFFECTS),
            Self::TextShadow(_)
            | Self::TextShadowColor(_)
            | Self::TextShadowAlpha(_)
            | Self::TextShadowCustom(_) => M::of(P::TEXT_SHADOW).with_features(F::HAS_EFFECTS),
            Self::MixBlendMode(_) | Self::BgBlendMode(_) => {
                M::of(P::OPACITY_BLEND).with_features(F::HAS_EFFECTS)
            }
            Self::MaskClip(_)
            | Self::MaskComposite(_)
            | Self::MaskMode(_)
            | Self::MaskOrigin(_)
            | Self::MaskRepeat(_)
            | Self::MaskType(_) => M::of(P::MASK_PROP).with_features(F::HAS_EFFECTS),
            Self::MaskPosPreset(_) | Self::MaskPosX(_) | Self::MaskPosY(_) => {
                M::of(P::MASK_POSITION).with_features(F::HAS_EFFECTS)
            }
            Self::MaskSizePreset(_) | Self::MaskSizeX(_) | Self::MaskSizeY(_) => {
                M::of(P::MASK_SIZE).with_features(F::HAS_EFFECTS)
            }
            Self::MaskNone
            | Self::MaskLinearAngle(_)
            | Self::MaskRadial
            | Self::MaskRadialShape(_)
            | Self::MaskRadialExtent(_)
            | Self::MaskRadialAtX(_)
            | Self::MaskRadialAtY(_)
            | Self::MaskConicAngle(_)
            | Self::MaskStopColor { .. }
            | Self::MaskStopPos { .. } => M::of(P::MASK_STOP_AXIS).with_features(F::HAS_EFFECTS),

            // Filters & Backdrop Filters
            Self::FilterNone
            | Self::FilterBlur(_)
            | Self::FilterBlurNone
            | Self::FilterBrightness(_)
            | Self::FilterContrast(_)
            | Self::FilterGrayscale(_)
            | Self::FilterHueRotate(_)
            | Self::FilterInvert(_)
            | Self::FilterSaturate(_)
            | Self::FilterSepia(_) => M::of(P::FILTER).with_features(F::HAS_FILTERS),
            Self::FilterDropShadow(_)
            | Self::FilterDropShadowColor(_)
            | Self::FilterDropShadowAlpha(_)
            | Self::FilterDropShadowCustom(_) => M::of(P::FILTER).with_features(F::HAS_FILTERS),
            Self::BackdropFilterNone
            | Self::BackdropBlur(_)
            | Self::BackdropBlurNone
            | Self::BackdropBrightness(_)
            | Self::BackdropContrast(_)
            | Self::BackdropGrayscale(_)
            | Self::BackdropHueRotate(_)
            | Self::BackdropInvert(_)
            | Self::BackdropOpacity(_)
            | Self::BackdropSaturate(_)
            | Self::BackdropSepia(_) => M::of(P::BACKDROP_FILTER).with_features(F::HAS_FILTERS),

            // Tables
            Self::BorderSpacing(_) => M::of(P::BORDER_SPACING_ALL).with_features(F::HAS_TRANSFORMS),
            Self::BorderSpacingX(_) | Self::BorderSpacingY(_) => {
                M::of(P::BORDER_SPACING_AXIS).with_features(F::HAS_TRANSFORMS)
            }
            Self::BorderCollapse(_) | Self::TableLayout(_) | Self::CaptionSide(_) => {
                M::of(P::TABLE_PROP).with_features(F::HAS_TRANSFORMS)
            }

            // Transforms & Zoom (unified per-CSS-property order so resets work identically
            // in single strings, `merge_css_cascade`, and `VariantBuilder` without lookback)
            Self::Scale(_)
            | Self::ScaleNone
            | Self::ScaleX(_)
            | Self::ScaleY(_)
            | Self::ScaleZ(_)
            | Self::Scale3d => M::of(P::SCALE_ALL).with_features(F::HAS_TRANSFORMS),
            Self::Translate(_)
            | Self::TranslateNone
            | Self::TranslateX(_)
            | Self::TranslateY(_)
            | Self::TranslateZ(_)
            | Self::Translate3d => M::of(P::TRANSLATE_ALL).with_features(F::HAS_TRANSFORMS),
            Self::Rotate(_) | Self::RotateNone => {
                M::of(P::ROTATE_PROP).with_features(F::HAS_TRANSFORMS)
            }
            Self::Skew(_)
            | Self::TransformNone
            | Self::RotateX(_)
            | Self::RotateY(_)
            | Self::RotateZ(_)
            | Self::SkewX(_)
            | Self::SkewY(_)
            | Self::TransformGpu
            | Self::TransformCpu => M::of(P::TRANSFORM_FN).with_features(F::HAS_TRANSFORMS),
            Self::TransformOriginPreset(_)
            | Self::TransformOriginX(_)
            | Self::TransformOriginY(_)
            | Self::TransformOriginZ(_)
            | Self::TransformOriginClearZ => {
                M::of(P::TRANSFORM_ORIGIN).with_features(F::HAS_TRANSFORMS)
            }
            Self::PerspectiveOriginPreset(_)
            | Self::PerspectiveOriginX(_)
            | Self::PerspectiveOriginY(_) => {
                M::of(P::PERSPECTIVE_ORIGIN).with_features(F::HAS_TRANSFORMS)
            }
            Self::BackfaceVisibility(_)
            | Self::Perspective(_)
            | Self::PerspectiveNone
            | Self::TransformStyle(_)
            | Self::Zoom(_)
            | Self::ZoomNormal => M::of(P::TRANSFORM_MISC).with_features(F::HAS_TRANSFORMS),

            // Motion, SVG, Accessibility, Interactivity, Container
            Self::TransitionProperty(_)
            | Self::TransitionBehavior(_)
            | Self::TransitionDuration(_)
            | Self::TransitionDurationInitial
            | Self::TransitionDelay(_)
            | Self::TransitionTiming(_)
            | Self::TransitionBezierP1(_, _)
            | Self::TransitionBezierP2(_, _)
            | Self::TransitionSteps { .. } => M::of(P::MOTION).with_features(F::HAS_ANIMATION),
            Self::Animation(_) => M::of(P::MOTION).with_features(F::HAS_ANIMATION).with_slot(25),
            Self::SvgFill(_) | Self::SvgStroke(_) | Self::SvgStrokeWidth { .. } => {
                M::of(P::SVG).with_features(F::HAS_ANIMATION)
            }
            Self::ForcedColorAdjust(_) => M::of(P::A11Y).with_features(F::HAS_ANIMATION),
            Self::SrOnly(sr) => {
                let mut m = M::of(P::A11Y).with_features(F::HAS_ANIMATION);
                if sr {
                    m = m.with_features(F::HAS_VISIBILITY_OR_HIDDEN);
                }
                m
            }
            Self::ScrollMargin { mask, .. } => {
                let mut m = M::of(if (mask & 0x30) == 0 && (mask & 0x0F) == 0b1111 {
                    P::SCROLL_MARGIN_ALL
                } else if (mask & 0x30) == 0 && (mask & 0x0F).count_ones() == 2 {
                    P::SCROLL_MARGIN_AXIS
                } else {
                    P::SCROLL_MARGIN_SIDE
                })
                .with_features(F::HAS_INTERACTIVITY);
                if (mask & 0x30) != 0 {
                    m = m.with_features(F::HAS_LOGICAL_PROPS);
                }
                m
            }
            Self::ScrollPadding { mask, .. } => {
                let mut m = M::of(if (mask & 0x30) == 0 && (mask & 0x0F) == 0b1111 {
                    P::SCROLL_PADDING_ALL
                } else if (mask & 0x30) == 0 && (mask & 0x0F).count_ones() == 2 {
                    P::SCROLL_PADDING_AXIS
                } else {
                    P::SCROLL_PADDING_SIDE
                })
                .with_features(F::HAS_INTERACTIVITY);
                if (mask & 0x30) != 0 {
                    m = m.with_features(F::HAS_LOGICAL_PROPS);
                }
                m
            }
            Self::AccentColor(_) => {
                M::of(P::INTERACTIVITY).with_features(F::HAS_INTERACTIVITY).with_slot(23)
            }
            Self::CaretColor(_) => {
                M::of(P::INTERACTIVITY).with_features(F::HAS_INTERACTIVITY).with_slot(24)
            }
            Self::Cursor(_) => {
                M::of(P::INTERACTIVITY).with_features(F::HAS_INTERACTIVITY).with_slot(11)
            }
            Self::PointerEvents(_) => {
                M::of(P::INTERACTIVITY).with_features(F::HAS_INTERACTIVITY).with_slot(21)
            }
            Self::UserSelect(_) => {
                M::of(P::INTERACTIVITY).with_features(F::HAS_INTERACTIVITY).with_slot(22)
            }
            Self::Appearance(_)
            | Self::ColorScheme(_)
            | Self::FieldSizing(_)
            | Self::Resize(_)
            | Self::ScrollBehavior(_)
            | Self::ScrollbarThumb(_)
            | Self::ScrollbarTrack(_)
            | Self::ScrollbarColorAuto
            | Self::ScrollbarWidth(_)
            | Self::ScrollbarGutter(_)
            | Self::ScrollSnapAlign(_)
            | Self::ScrollSnapStop(_)
            | Self::ScrollSnapType(_)
            | Self::ScrollSnapStrictness(_)
            | Self::TouchAction(_)
            | Self::WillChange(_) => M::of(P::INTERACTIVITY).with_features(F::HAS_INTERACTIVITY),
            Self::ContainerType(ct) => {
                let mut m = M::of(P::CONTAINER);
                if matches!(ct, ContainerType::InlineSize) {
                    m = m.with_features(F::HAS_SELECTOR_STATE);
                }
                m
            }
        }
    }

    /// Exhaustive canonical Tailwind CSS v4 [`PropertyOrder`] derived from [`Self::meta`].
    #[inline]
    pub const fn property_order(self) -> PropertyOrder {
        self.meta().property_order
    }

    /// Implied [`FeatureFlags`] derived from [`Self::meta`].
    #[inline]
    pub const fn implied_features(self) -> FeatureFlags {
        self.meta().features
    }

    /// Returns `true` when this op writes direction-sensitive logical inline edges/corners or
    /// logical alignment/float/clear, derived from [`Self::meta`].
    #[inline]
    pub const fn is_logical(self) -> bool {
        self.meta().features.contains(FeatureFlags::HAS_LOGICAL_PROPS)
    }

    /// Returns a compact slot ID for pure independent single-slot concrete ops that can safely
    /// deduplicate an earlier identical-condition decl in [`DeclStorage::merge_from`],
    /// derived from [`Self::meta`].
    #[inline]
    pub(crate) const fn exact_single_slot_key(self) -> Option<u8> {
        self.meta().single_slot_key
    }
}

/// One sparse conditional style override entry (`VariantKey` + [`StyleOp`]).
/// Retained for compatibility inspection APIs (`variants()`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VariantEntry {
    pub key: VariantKey,
    pub op: StyleOp,
}

/// Compact (`40 B`), `Copy`, `.rodata`-embeddable authored declaration in canonical cascade order.
///
/// Unifies unconditional base utilities, `!important` utilities, responsive/dark/state variants,
/// extended selector chains (`chain_idx`), and Tailwind v4 theme variables (`theme_idx`) into a
/// single lossless stream.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decl {
    /// Condition key (`VariantKey::BASE` for normal base, `VariantKey::IMPORTANT` for `!important` base).
    pub key: VariantKey,
    /// `0` = empty selector chain; `1..=N` = 1-based index into `chains` table.
    pub chain_idx: u16,
    /// `0` = concrete `op`; `1..=M` = 1-based index into `theme_vars` table.
    pub theme_idx: u16,
    /// Canonical Tailwind CSS v4 cascade sort key (including `merge_layer`).
    pub cascade: CascadeKey,
    /// Concrete [`StyleOp`] (valid when `theme_idx == 0`; placeholder when `theme_idx != 0`).
    pub op: StyleOp,
}

impl Decl {
    pub const PLACEHOLDER_OP: StyleOp = StyleOp::FlexGrow(0.0);

    /// Precomputed summary bit: at least one declaration references a `SelectorChain` (`chain_idx != 0`).
    pub const FLAG_HAS_CHAINS: u8 = 1 << 0;
    /// Precomputed summary bit: at least one declaration uses a descendant-state selector
    /// (`has-*`, `not-has-*`, `has-[...]`, `group-has-*`, `peer-has-*`, or `focus-within:`).
    pub const FLAG_HAS_HAS_SELECTOR: u8 = 1 << 1;
    /// Precomputed summary bit: at least one declaration uses a descendant attribute selector
    /// (`has-[data-*]`, `has-[aria-*]`, `not-has-[data-*]`, `not-has-[aria-*]`).
    pub const FLAG_HAS_HAS_ATTR_SELECTOR: u8 = 1 << 2;
    /// Precomputed summary bit: at least one declaration uses the all-descendant combinator (`**:*`).
    pub const FLAG_HAS_DESCENDANT_COMBINATOR: u8 = 1 << 3;
    /// Precomputed summary bit: at least one declaration uses the direct-child combinator (`*:*`).
    pub const FLAG_HAS_DIRECT_CHILD_COMBINATOR: u8 = 1 << 4;

    /// Concise `const` constructor for an unconditional base declaration with default
    /// [`StyleOp::property_order`] (used by `tw!()` `.rodata` codegen).
    #[inline]
    pub const fn base(op: StyleOp, order: u16) -> Self {
        Self {
            key: VariantKey::BASE,
            chain_idx: 0,
            theme_idx: 0,
            cascade: CascadeKey {
                head: 0,
                vp_rank: 0,
                cq_rank: 0,
                merge_layer: 0,
                prop_order: op.property_order(),
                source_order: order,
            },
            op,
        }
    }

    /// Concise `const` constructor for an unconditional base declaration with an explicit
    /// shorthand [`PropertyOrder`] override (used by `tw!()` `.rodata` codegen).
    #[inline]
    pub const fn base_po(op: StyleOp, prop_order: u16, order: u16) -> Self {
        Self {
            key: VariantKey::BASE,
            chain_idx: 0,
            theme_idx: 0,
            cascade: CascadeKey {
                head: 0,
                vp_rank: 0,
                cq_rank: 0,
                merge_layer: 0,
                prop_order: PropertyOrder(prop_order),
                source_order: order,
            },
            op,
        }
    }

    /// Concise `const` constructor for a non-chain variant declaration (responsive, `dark:`,
    /// interactive state, or `!important`) with default [`StyleOp::property_order`].
    #[inline]
    pub const fn var(
        key: u16,
        head: u16,
        vp_rank: u32,
        cq_rank: u32,
        order: u16,
        op: StyleOp,
    ) -> Self {
        Self {
            key: VariantKey(key),
            chain_idx: 0,
            theme_idx: 0,
            cascade: CascadeKey {
                head,
                vp_rank,
                cq_rank,
                merge_layer: 0,
                prop_order: op.property_order(),
                source_order: order,
            },
            op,
        }
    }

    /// Concise `const` constructor for a chain-bearing variant declaration with default
    /// [`StyleOp::property_order`] (used by `tw!()` `.rodata` codegen).
    #[inline]
    pub const fn var_chain(
        key: u16,
        chain_idx: u16,
        head: u16,
        vp_rank: u32,
        cq_rank: u32,
        order: u16,
        op: StyleOp,
    ) -> Self {
        Self {
            key: VariantKey(key),
            chain_idx,
            theme_idx: 0,
            cascade: CascadeKey {
                head,
                vp_rank,
                cq_rank,
                merge_layer: 0,
                prop_order: op.property_order(),
                source_order: order,
            },
            op,
        }
    }

    #[inline]
    pub const fn concrete(
        key: VariantKey,
        chain_idx: u16,
        cascade: CascadeKey,
        op: StyleOp,
    ) -> Self {
        Self {
            key,
            chain_idx,
            theme_idx: 0,
            cascade,
            op,
        }
    }

    #[inline]
    pub const fn theme_var(
        key: VariantKey,
        chain_idx: u16,
        theme_idx: u16,
        cascade: CascadeKey,
    ) -> Self {
        Self {
            key,
            chain_idx,
            theme_idx,
            cascade,
            op: Self::PLACEHOLDER_OP,
        }
    }

    /// Returns `true` when this declaration is unconditional (base or base `!important`, no chain).
    #[inline]
    pub const fn is_base(self) -> bool {
        self.chain_idx == 0 && (self.key.0 & !VariantKey::IMPORTANT.0) == 0
    }

    /// Returns `true` when this declaration is guarded by any breakpoint, dark, state, or selector condition.
    #[inline]
    pub const fn is_conditional(self) -> bool {
        !self.is_base()
    }

    /// Returns `true` when this declaration references a live theme-variable payload (`theme_idx != 0`).
    #[inline]
    pub const fn is_theme_var(self) -> bool {
        self.theme_idx != 0
    }

    /// Returns `true` when this declaration carries `!important`.
    #[inline]
    pub const fn is_important(self) -> bool {
        self.cascade.is_important()
    }
}

/// Static `.rodata` side-table bundle referenced by [`CompiledStyle::ext`] only when a style
/// uses extended selector chains, theme variables, or group/peer/container markers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaticDeclBundle {
    pub chains: &'static [SelectorChain],
    pub theme_vars: &'static [ThemeVarPayload],
    pub markers: SelectorMarkers,
    /// Bitmask of `PseudoElement` variants present (`1u16 << (pseudo as u8)`).
    pub pseudo_mask: u16,
    /// Minimum index of any pseudo-element entry in `CompiledStyle::decls` (or `decls.len()` when none).
    pub first_pseudo: u16,
    /// Exclusive upper bound (`1 + max index`) of non-pseudo entries in `CompiledStyle::decls` (or `0` when none).
    pub last_non_pseudo: u16,
}

/// Computes the [`Decl`] summary flag bits contributed by a single [`SelectorChain`].
#[inline]
pub fn decl_flags_for_chain(chain: &SelectorChain) -> u8 {
    let mut flags: u8 = 0;
    for atom in chain.iter() {
        match atom {
            SelectorAtom::DirectChild => {
                flags |= Decl::FLAG_HAS_DIRECT_CHILD_COMBINATOR;
            }
            SelectorAtom::AllDescendants => {
                flags |= Decl::FLAG_HAS_DESCENDANT_COMBINATOR;
            }
            SelectorAtom::HasState(_)
            | SelectorAtom::NotHas(_)
            | SelectorAtom::HasArbitrary(_)
            | SelectorAtom::GroupHas { .. }
            | SelectorAtom::GroupHasArbitrary { .. }
            | SelectorAtom::PeerHas { .. }
            | SelectorAtom::PeerHasArbitrary { .. }
            | SelectorAtom::SelfState(SimpleState::FocusWithin)
            | SelectorAtom::NotState(SimpleState::FocusWithin) => {
                flags |= Decl::FLAG_HAS_HAS_SELECTOR;
            }
            SelectorAtom::Attr {
                target: AttrTarget::HasDescendant | AttrTarget::NotHasDescendant,
                ..
            } => {
                flags |= Decl::FLAG_HAS_HAS_ATTR_SELECTOR;
            }
            SelectorAtom::NamedAttr { meta, ref buf } => {
                let (_, target, _, _) = SelectorAtom::named_attr_parts(meta, buf);
                if matches!(
                    target,
                    AttrTarget::HasDescendant | AttrTarget::NotHasDescendant
                ) {
                    flags |= Decl::FLAG_HAS_HAS_ATTR_SELECTOR;
                }
            }
            _ => {}
        }
    }
    flags
}

/// Heap-allocated authored declaration stream for runtime `parse_classes()`, typed builders,
/// `.merge()`, and dynamically resolved styles.
#[derive(Debug, Clone, Default)]
pub struct OwnedDeclSet {
    pub decls: Vec<Decl>,
    pub chains: Vec<SelectorChain>,
    pub theme_vars: Vec<ThemeVarPayload>,
    pub markers: SelectorMarkers,
    pub max_layer: u16,
    pub next_source_order: u16,
    /// Cached index of the first pseudo-element declaration in `decls` (or `decls.len()` when none).
    pub first_pseudo: u16,
    /// Bitwise union of `d.key.0` across all declarations in `decls`.
    pub variant_key_union: u16,
    /// Compact summary bitmask (`Decl::FLAG_*`) across all declarations in `decls`.
    pub decl_flags: u8,
    pub resolved_rtl: bool,
    /// `true` when the owning `IssStyle` snapshot carries materialized fields without backing
    /// base `Decl`s (e.g. merged from `interpolate_styles()` or a `drop_resolved_decls` frame),
    /// preventing subsequent `.merge()` / `.resolve()` / `.important()` from wiping the snapshot.
    pub has_unbacked_snapshot: bool,
}

#[inline]
fn hash_slot_key(k: u64) -> usize {
    let h = k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    (h ^ (h >> 32)) as usize
}

/// Stack-allocated open-addressed set for `compact_exact_single_slots` (0 heap allocations for
/// up to 64 distinct `(VariantKey, chain_idx, op_slot)` triples, growing into a heap table only
/// above 64 distinct keys).
struct SeenSlotSet {
    stack: [u64; 128],
    heap: Vec<u64>,
    len: usize,
}

impl SeenSlotSet {
    #[inline]
    fn new() -> Self {
        Self {
            stack: [0u64; 128],
            heap: Vec::new(),
            len: 0,
        }
    }

    #[inline]
    fn insert(&mut self, key: u64) -> bool {
        if self.heap.is_empty() {
            if self.len < 64 {
                let mask = self.stack.len() - 1;
                let mut idx = hash_slot_key(key) & mask;
                loop {
                    let cur = self.stack[idx];
                    if cur == 0 {
                        self.stack[idx] = key;
                        self.len += 1;
                        return true;
                    }
                    if cur == key {
                        return false;
                    }
                    idx = (idx + 1) & mask;
                }
            }
            self.migrate_to_heap(256);
        } else if self.len * 2 >= self.heap.len() {
            let next_cap = self.heap.len() * 2;
            self.rehash_heap(next_cap);
        }
        let mask = self.heap.len() - 1;
        let mut idx = hash_slot_key(key) & mask;
        loop {
            let cur = self.heap[idx];
            if cur == 0 {
                self.heap[idx] = key;
                self.len += 1;
                return true;
            }
            if cur == key {
                return false;
            }
            idx = (idx + 1) & mask;
        }
    }

    #[cold]
    fn migrate_to_heap(&mut self, cap: usize) {
        let mut next = vec![0u64; cap];
        let mask = cap - 1;
        for &k in &self.stack {
            if k != 0 {
                let mut idx = hash_slot_key(k) & mask;
                while next[idx] != 0 {
                    idx = (idx + 1) & mask;
                }
                next[idx] = k;
            }
        }
        self.heap = next;
    }

    #[cold]
    fn rehash_heap(&mut self, cap: usize) {
        let mut next = vec![0u64; cap];
        let mask = cap - 1;
        for &k in &self.heap {
            if k != 0 {
                let mut idx = hash_slot_key(k) & mask;
                while next[idx] != 0 {
                    idx = (idx + 1) & mask;
                }
                next[idx] = k;
            }
        }
        self.heap = next;
    }
}

impl OwnedDeclSet {
    #[inline]
    pub fn non_pseudo_decls(&self) -> &[Decl] {
        let split = (self.first_pseudo as usize).min(self.decls.len());
        &self.decls[..split]
    }

    #[inline]
    pub fn pseudo_decls(&self) -> &[Decl] {
        let split = (self.first_pseudo as usize).min(self.decls.len());
        &self.decls[split..]
    }

    /// Recomputes cached `first_pseudo`, `variant_key_union`, and `decl_flags` in one O(D) pass.
    pub fn recompute_summary(&mut self) {
        let mut first_pseudo = self.decls.len();
        let mut key_union: u16 = 0;
        let mut flags: u8 = 0;
        for (idx, d) in self.decls.iter().enumerate() {
            key_union |= d.key.0;
            if d.chain_idx != 0 {
                flags |= Decl::FLAG_HAS_CHAINS;
                if let Some(ch) = self.chains.get((d.chain_idx - 1) as usize) {
                    if ch.contains_pseudo() && idx < first_pseudo {
                        first_pseudo = idx;
                    }
                    flags |= decl_flags_for_chain(ch);
                }
            }
        }
        self.first_pseudo = first_pseudo.min(u16::MAX as usize) as u16;
        self.variant_key_union = key_union;
        self.decl_flags = flags;
    }

    #[inline]
    fn push_sorted_decl(&mut self, decl: Decl, chain: &SelectorChain) {
        let is_pseudo = chain.contains_pseudo();
        let needs_sort = self.decls.last().is_some_and(|prev| {
            let prev_pseudo = self.is_pseudo_decl(prev);
            (is_pseudo, decl.cascade) < (prev_pseudo, prev.cascade)
        });
        self.decls.push(decl);
        if needs_sort {
            self.sort_canonical();
        } else {
            if !is_pseudo {
                self.first_pseudo = self.decls.len().min(u16::MAX as usize) as u16;
            }
            self.variant_key_union |= decl.key.0;
            if decl.chain_idx != 0 {
                self.decl_flags |= Decl::FLAG_HAS_CHAINS | decl_flags_for_chain(chain);
            }
        }
    }

    /// Appends declarations, chains, theme variables, and markers from an external slice set
    /// without running `sort_canonical` or compaction (caller must finalize after batching).
    pub(crate) fn append_from_raw(
        &mut self,
        other_decls: &[Decl],
        other_chains: &[SelectorChain],
        other_themes: &[ThemeVarPayload],
        other_markers: &SelectorMarkers,
        other_max_layer: u16,
        bump_layer: bool,
    ) {
        if !other_markers.is_empty() {
            self.markers.merge(other_markers);
        }
        if other_decls.is_empty() {
            return;
        }
        let layer_shift: u16 = if bump_layer {
            self.max_layer.saturating_add(1)
        } else {
            // Merge into `self`'s top layer so `a.merge(b).merge_css_cascade(c)` lets `c`
            // compete against `b` under pure CSS `PropertyOrder` rather than being buried
            // underneath `b` at layer 0, while `a.merge_css_cascade(b)` stays at layer 0.
            self.max_layer
        };
        let src_shift: u16 = if bump_layer {
            0
        } else {
            self.next_source_order
        };

        // Pre-remap chain and theme tables in O(chains + themes).
        let mut chain_map: [u16; 16] = [0; 16];
        let mut chain_map_vec: Vec<u16> = Vec::new();
        if other_chains.len() <= 16 {
            for (i, ch) in other_chains.iter().enumerate() {
                chain_map[i] = self.intern_chain(*ch);
            }
        } else {
            chain_map_vec.reserve(other_chains.len());
            for ch in other_chains {
                chain_map_vec.push(self.intern_chain(*ch));
            }
        }

        let mut theme_map: [u16; 16] = [0; 16];
        let mut theme_map_vec: Vec<u16> = Vec::new();
        if other_themes.len() <= 16 {
            for (i, tv) in other_themes.iter().enumerate() {
                theme_map[i] = self.intern_theme_var(*tv);
            }
        } else {
            theme_map_vec.reserve(other_themes.len());
            for tv in other_themes {
                theme_map_vec.push(self.intern_theme_var(*tv));
            }
        }

        self.decls.reserve(other_decls.len());
        let mut max_src = self.next_source_order;
        for &d in other_decls {
            let chain_idx = if d.chain_idx == 0 {
                0
            } else {
                let idx = (d.chain_idx - 1) as usize;
                if other_chains.len() <= 16 {
                    chain_map[idx]
                } else {
                    chain_map_vec[idx]
                }
            };
            let theme_idx = if d.theme_idx == 0 {
                0
            } else {
                let idx = (d.theme_idx - 1) as usize;
                if other_themes.len() <= 16 {
                    theme_map[idx]
                } else {
                    theme_map_vec[idx]
                }
            };
            let mut cascade = d.cascade;
            cascade.merge_layer = cascade.merge_layer.saturating_add(layer_shift);
            if !bump_layer {
                cascade.source_order = cascade.source_order.saturating_add(src_shift);
            }
            if cascade.source_order.saturating_add(1) > max_src {
                max_src = cascade.source_order.saturating_add(1);
            }
            self.decls.push(Decl {
                key: d.key,
                chain_idx,
                theme_idx,
                cascade,
                op: d.op,
            });
        }
        self.next_source_order = max_src;
        self.max_layer = layer_shift.saturating_add(other_max_layer);
    }

    #[inline]
    pub fn intern_chain(&mut self, chain: SelectorChain) -> u16 {
        if chain.is_empty() {
            return 0;
        }
        if let Some(pos) = self.chains.iter().position(|c| *c == chain) {
            return (pos + 1) as u16;
        }
        self.chains.push(chain);
        self.chains.len() as u16
    }

    #[inline]
    pub fn intern_theme_var(&mut self, payload: ThemeVarPayload) -> u16 {
        if let Some(pos) = self.theme_vars.iter().position(|t| *t == payload) {
            return (pos + 1) as u16;
        }
        self.theme_vars.push(payload);
        self.theme_vars.len() as u16
    }

    #[inline]
    pub fn chain_for(&self, chain_idx: u16) -> Option<&SelectorChain> {
        if chain_idx == 0 {
            None
        } else {
            self.chains.get((chain_idx - 1) as usize)
        }
    }

    #[inline]
    pub fn theme_for(&self, theme_idx: u16) -> Option<&ThemeVarPayload> {
        if theme_idx == 0 {
            None
        } else {
            self.theme_vars.get((theme_idx - 1) as usize)
        }
    }

    #[inline]
    pub fn is_pseudo_decl(&self, d: &Decl) -> bool {
        self.chain_for(d.chain_idx)
            .is_some_and(SelectorChain::contains_pseudo)
    }

    /// Sorts `self.decls` into canonical `(is_pseudo, CascadeKey)` order so non-pseudo decls
    /// precede pseudo decls and each partition is strictly ordered by [`CascadeKey`],
    /// and refreshes cached summary fields (`first_pseudo`, `variant_key_union`, `decl_flags`).
    pub fn sort_canonical(&mut self) {
        if self.decls.len() > 1 {
            let chains = &self.chains;
            self.decls.sort_by_key(|d| {
                let is_pseudo = d.chain_idx != 0
                    && chains
                        .get((d.chain_idx - 1) as usize)
                        .is_some_and(SelectorChain::contains_pseudo);
                (is_pseudo, d.cascade)
            });
        }
        self.recompute_summary();
    }

    /// Removes strictly-dead earlier single-slot concrete duplicates with the exact same
    /// `(key, chain_idx, exact_single_slot_key)` when no theme vars are present, in O(D) time
    /// with zero heap allocations for up to 64 distinct keys.
    pub(crate) fn compact_exact_single_slots(&mut self) {
        let len = self.decls.len();
        if len <= 1 || !self.theme_vars.is_empty() {
            return;
        }
        let mut seen = SeenSlotSet::new();
        let mut write = len;
        let mut i = len;
        while i > 0 {
            i -= 1;
            let d = self.decls[i];
            if let Some(slot) = d.op.exact_single_slot_key() {
                let packed: u64 = (1u64 << 63)
                    | (u64::from(d.key.0) << 24)
                    | (u64::from(d.chain_idx) << 8)
                    | u64::from(slot);
                if !seen.insert(packed) {
                    continue;
                }
            }
            write -= 1;
            if write != i {
                self.decls[write] = d;
            }
        }
        if write > 0 {
            self.decls.copy_within(write..len, 0);
            self.decls.truncate(len - write);
            self.recompute_summary();
        }
    }
}

/// Zero-copy out-of-line storage for the lossless authored [`Decl`] stream and selector markers.
///
/// Single-pointer payload variants keep `size_of::<DeclStorage>() == 16 B` and
/// `size_of::<IssStyle>() <= 192 B`.
#[derive(Debug, Clone, Default)]
pub enum DeclStorage {
    #[default]
    None,
    /// Fully resolved RTL style with no remaining conditional/pseudo decls or markers (0 heap allocs).
    ResolvedRtl,
    /// Full zero-copy reference to a `.rodata` [`CompiledStyle`].
    Static(&'static CompiledStyle),
    /// Resolved style retaining only static pseudo-element decls and/or selector markers
    /// (`group`, `peer`, `@container`) from a `.rodata` [`CompiledStyle`] with zero heap allocations.
    StaticPseudoOrMarkers {
        style: &'static CompiledStyle,
        resolved_rtl: bool,
    },
    /// Heap-allocated authored declaration stream for runtime parsing, typed builders, `.merge()`, and resolved styles.
    Owned(Box<OwnedDeclSet>),
}

impl DeclStorage {
    #[inline]
    pub fn decls(&self) -> &[Decl] {
        match self {
            Self::None | Self::ResolvedRtl => &[],
            Self::Static(c) => c.decls,
            Self::StaticPseudoOrMarkers { style, .. } => match style.ext {
                Some(ext) => {
                    let start = (ext.first_pseudo as usize).min(style.decls.len());
                    &style.decls[start..]
                }
                None => &[],
            },
            Self::Owned(s) => s.decls.as_slice(),
        }
    }

    #[inline]
    pub fn non_pseudo_decls(&self) -> &[Decl] {
        match self {
            Self::None | Self::ResolvedRtl | Self::StaticPseudoOrMarkers { .. } => &[],
            Self::Static(c) => match c.ext {
                Some(ext) => {
                    let end = (ext.last_non_pseudo as usize).min(c.decls.len());
                    &c.decls[..end]
                }
                None => c.decls,
            },
            Self::Owned(s) => s.non_pseudo_decls(),
        }
    }

    #[inline]
    pub fn pseudo_decls(&self) -> &[Decl] {
        match self {
            Self::None | Self::ResolvedRtl => &[],
            Self::Static(c) | Self::StaticPseudoOrMarkers { style: c, .. } => match c.ext {
                Some(ext) => {
                    let start = (ext.first_pseudo as usize).min(c.decls.len());
                    &c.decls[start..]
                }
                None => &[],
            },
            Self::Owned(s) => s.pseudo_decls(),
        }
    }

    #[inline]
    pub fn chains(&self) -> &[SelectorChain] {
        match self {
            Self::None | Self::ResolvedRtl => &[],
            Self::Static(c) | Self::StaticPseudoOrMarkers { style: c, .. } => match c.ext {
                Some(ext) => ext.chains,
                None => &[],
            },
            Self::Owned(s) => s.chains.as_slice(),
        }
    }

    #[inline]
    pub fn theme_vars(&self) -> &[ThemeVarPayload] {
        match self {
            Self::None | Self::ResolvedRtl => &[],
            Self::Static(c) | Self::StaticPseudoOrMarkers { style: c, .. } => match c.ext {
                Some(ext) => ext.theme_vars,
                None => &[],
            },
            Self::Owned(s) => s.theme_vars.as_slice(),
        }
    }

    #[inline]
    pub fn chain_for(&self, chain_idx: u16) -> Option<&SelectorChain> {
        if chain_idx == 0 {
            None
        } else {
            self.chains().get((chain_idx - 1) as usize)
        }
    }

    #[inline]
    pub fn theme_for(&self, theme_idx: u16) -> Option<&ThemeVarPayload> {
        if theme_idx == 0 {
            None
        } else {
            self.theme_vars().get((theme_idx - 1) as usize)
        }
    }

    #[inline]
    pub fn markers(&self) -> &SelectorMarkers {
        match self {
            Self::None | Self::ResolvedRtl => &SelectorMarkers::EMPTY,
            Self::Static(c) | Self::StaticPseudoOrMarkers { style: c, .. } => match c.ext {
                Some(ext) => &ext.markers,
                None => &SelectorMarkers::EMPTY,
            },
            Self::Owned(s) => &s.markers,
        }
    }

    #[inline]
    pub const fn resolved_rtl(&self) -> bool {
        match self {
            Self::None | Self::Static(_) => false,
            Self::ResolvedRtl => true,
            Self::StaticPseudoOrMarkers { resolved_rtl, .. } => *resolved_rtl,
            Self::Owned(s) => s.resolved_rtl,
        }
    }

    #[inline]
    pub fn set_resolved_rtl(&mut self, v: bool) {
        match self {
            Self::None => {
                if v {
                    *self = Self::ResolvedRtl;
                }
            }
            Self::ResolvedRtl => {
                if !v {
                    *self = Self::None;
                }
            }
            Self::StaticPseudoOrMarkers { resolved_rtl, .. } => {
                *resolved_rtl = v;
            }
            Self::Static(_) => {
                if v {
                    self.ensure_owned().resolved_rtl = true;
                }
            }
            Self::Owned(s) => {
                s.resolved_rtl = v;
            }
        }
    }

    #[inline]
    pub fn max_layer(&self) -> u16 {
        match self {
            Self::None
            | Self::ResolvedRtl
            | Self::Static(_)
            | Self::StaticPseudoOrMarkers { .. } => 0,
            Self::Owned(s) => s.max_layer,
        }
    }

    #[inline]
    pub const fn static_compiled(&self) -> Option<&'static CompiledStyle> {
        match self {
            Self::Static(c) | Self::StaticPseudoOrMarkers { style: c, .. } => Some(c),
            _ => None,
        }
    }

    #[inline]
    pub const fn is_static_pseudo_or_markers(&self) -> bool {
        matches!(self, Self::StaticPseudoOrMarkers { .. })
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.decls().is_empty() && self.markers().is_empty()
    }

    #[inline]
    pub fn has_theme_bindings(&self) -> bool {
        self.decls().iter().any(|d| d.theme_idx != 0)
    }

    #[inline]
    pub fn pseudo_mask(&self) -> u16 {
        match self {
            Self::None | Self::ResolvedRtl => 0,
            Self::Static(c) | Self::StaticPseudoOrMarkers { style: c, .. } => {
                c.ext.map_or(0, |e| e.pseudo_mask)
            }
            Self::Owned(s) => {
                let mut mask = 0u16;
                for c in &s.chains {
                    if let Some(p) = c.pseudo_element() {
                        mask |= 1u16 << (p as u8);
                    }
                }
                mask
            }
        }
    }

    #[inline]
    pub fn has_pseudo(&self) -> bool {
        self.pseudo_mask() != 0
    }

    #[inline]
    pub fn has_logical_decls(&self) -> bool {
        let themes = self.theme_vars();
        for d in self.decls() {
            if d.theme_idx != 0 {
                if themes
                    .get((d.theme_idx - 1) as usize)
                    .is_some_and(ThemeVarPayload::is_logical)
                {
                    return true;
                }
            } else if d.op.is_logical() {
                return true;
            }
        }
        false
    }

    #[inline]
    pub fn variant_key_union(&self) -> u16 {
        match self {
            Self::None | Self::ResolvedRtl => 0,
            Self::Static(c) => c.variant_key_union,
            Self::StaticPseudoOrMarkers { .. } => {
                let mut u = 0u16;
                for d in self.decls() {
                    u |= d.key.0;
                }
                u
            }
            Self::Owned(s) => s.variant_key_union,
        }
    }

    #[inline]
    pub fn decl_flags(&self) -> u8 {
        match self {
            Self::None | Self::ResolvedRtl => 0,
            Self::Static(c) => c.decl_flags,
            Self::StaticPseudoOrMarkers { style, .. } => {
                let chains = style.ext.map_or(&[][..], |e| e.chains);
                let mut flags = 0u8;
                for d in self.decls() {
                    if d.chain_idx != 0 {
                        flags |= Decl::FLAG_HAS_CHAINS;
                        if let Some(ch) = chains.get((d.chain_idx - 1) as usize) {
                            flags |= decl_flags_for_chain(ch);
                        }
                    }
                }
                flags
            }
            Self::Owned(s) => s.decl_flags,
        }
    }

    #[inline]
    pub fn has_selector_chains(&self) -> bool {
        (self.decl_flags() & Decl::FLAG_HAS_CHAINS) != 0
    }

    #[inline]
    pub fn has_has_selector(&self) -> bool {
        (self.decl_flags() & Decl::FLAG_HAS_HAS_SELECTOR) != 0
    }

    #[inline]
    pub fn has_has_attr_selector(&self) -> bool {
        (self.decl_flags() & Decl::FLAG_HAS_HAS_ATTR_SELECTOR) != 0
    }

    #[inline]
    pub fn has_descendant_combinator(&self) -> bool {
        (self.decl_flags() & Decl::FLAG_HAS_DESCENDANT_COMBINATOR) != 0
    }

    #[inline]
    pub fn has_direct_child_combinator(&self) -> bool {
        (self.decl_flags() & Decl::FLAG_HAS_DIRECT_CHILD_COMBINATOR) != 0
    }

    #[inline]
    pub fn has_dark_decls(&self) -> bool {
        (self.variant_key_union() & VariantKey::DARK.0) != 0
    }

    #[inline]
    pub fn has_selector_decls(&self) -> bool {
        self.has_selector_chains()
    }

    #[inline]
    pub fn has_conditional_decls(&self) -> bool {
        self.has_selector_chains() || (self.variant_key_union() & !VariantKey::IMPORTANT.0) != 0
    }

    #[inline]
    pub fn has_base_important_decls(&self) -> bool {
        self.decls().iter().any(|d| d.is_base() && d.is_important())
    }

    #[inline]
    pub fn has_unbacked_snapshot(&self) -> bool {
        match self {
            Self::Owned(s) => s.has_unbacked_snapshot,
            _ => false,
        }
    }

    #[inline]
    pub fn set_has_unbacked_snapshot(&mut self, v: bool) {
        if v || matches!(self, Self::Owned(_)) {
            self.ensure_owned().has_unbacked_snapshot = v;
        }
    }

    pub fn ensure_owned(&mut self) -> &mut OwnedDeclSet {
        match self {
            Self::None => {
                *self = Self::Owned(Box::default());
            }
            Self::ResolvedRtl => {
                *self = Self::Owned(Box::new(OwnedDeclSet {
                    resolved_rtl: true,
                    ..OwnedDeclSet::default()
                }));
            }
            Self::Static(c) => {
                let (chains, theme_vars, markers) = match c.ext {
                    Some(ext) => (ext.chains.to_vec(), ext.theme_vars.to_vec(), ext.markers),
                    None => (Vec::new(), Vec::new(), SelectorMarkers::EMPTY),
                };
                let next_source_order = c
                    .decls
                    .iter()
                    .map(|d| d.cascade.source_order.saturating_add(1))
                    .max()
                    .unwrap_or(0);
                let first_pseudo = match c.ext {
                    Some(ext) => ext.first_pseudo.min(c.decls.len().min(u16::MAX as usize) as u16),
                    None => c.decls.len().min(u16::MAX as usize) as u16,
                };
                *self = Self::Owned(Box::new(OwnedDeclSet {
                    decls: c.decls.to_vec(),
                    chains,
                    theme_vars,
                    markers,
                    max_layer: 0,
                    next_source_order,
                    first_pseudo,
                    variant_key_union: c.variant_key_union,
                    decl_flags: c.decl_flags,
                    resolved_rtl: false,
                    has_unbacked_snapshot: false,
                }));
            }
            Self::StaticPseudoOrMarkers {
                style: c,
                resolved_rtl,
            } => {
                let rtl = *resolved_rtl;
                let (decls, chains, theme_vars, markers) = match c.ext {
                    Some(ext) => {
                        let start = (ext.first_pseudo as usize).min(c.decls.len());
                        (
                            c.decls[start..].to_vec(),
                            ext.chains.to_vec(),
                            ext.theme_vars.to_vec(),
                            ext.markers,
                        )
                    }
                    None => (Vec::new(), Vec::new(), Vec::new(), SelectorMarkers::EMPTY),
                };
                let next_source_order = decls
                    .iter()
                    .map(|d| d.cascade.source_order.saturating_add(1))
                    .max()
                    .unwrap_or(0);
                let mut set = OwnedDeclSet {
                    decls,
                    chains,
                    theme_vars,
                    markers,
                    max_layer: 0,
                    next_source_order,
                    first_pseudo: 0,
                    variant_key_union: 0,
                    decl_flags: 0,
                    resolved_rtl: rtl,
                    has_unbacked_snapshot: false,
                };
                set.recompute_summary();
                *self = Self::Owned(Box::new(set));
            }
            Self::Owned(_) => {}
        }
        match self {
            Self::Owned(s) => s,
            _ => unreachable!(),
        }
    }

    /// Appends a concrete [`StyleOp`] declaration with canonical [`CascadeKey`] (preserving
    /// sorted `(is_pseudo, CascadeKey)` order).
    pub fn push_op(
        &mut self,
        key: VariantKey,
        chain: SelectorChain,
        op: StyleOp,
        prop_order_override: Option<PropertyOrder>,
    ) {
        let set = self.ensure_owned();
        let chain_idx = set.intern_chain(chain);
        let src = set.next_source_order;
        set.next_source_order = src.saturating_add(1);
        let prop_order = prop_order_override.unwrap_or_else(|| op.property_order());
        let mut cascade = CascadeKey::from_variant(key, &chain, prop_order, src);
        cascade.merge_layer = set.max_layer;
        let decl = Decl::concrete(key, chain_idx, cascade, op);
        set.push_sorted_decl(decl, &chain);
    }

    /// Appends a concrete [`StyleOp`] declaration using fluent builder override semantics:
    /// if an earlier declaration in the exact same `(key, chain)` bucket and property family
    /// already has a higher [`PropertyOrder`] at the bucket's current `merge_layer`, bumps
    /// `merge_layer` by 1 so fluent calls like `.px(2).p(4)` or `.hover(|s| s.px(2).p(4))`
    /// consistently honor call order.
    pub fn push_op_fluent(
        &mut self,
        key: VariantKey,
        chain: SelectorChain,
        op: StyleOp,
        prop_order_override: Option<PropertyOrder>,
    ) {
        let set = self.ensure_owned();
        let chain_idx = set.intern_chain(chain);
        let prop_order = prop_order_override.unwrap_or_else(|| op.property_order());
        let layer = Self::compute_fluent_merge_layer(set, key, chain_idx, prop_order);
        if layer > set.max_layer {
            set.max_layer = layer;
        }
        let src = set.next_source_order;
        set.next_source_order = src.saturating_add(1);
        let mut cascade = CascadeKey::from_variant(key, &chain, prop_order, src);
        cascade.merge_layer = layer;
        let decl = Decl::concrete(key, chain_idx, cascade, op);
        set.push_sorted_decl(decl, &chain);
    }

    /// Appends a live theme-variable declaration using fluent builder override semantics.
    pub fn push_theme_var_fluent(
        &mut self,
        key: VariantKey,
        chain: SelectorChain,
        payload: ThemeVarPayload,
    ) {
        let set = self.ensure_owned();
        let chain_idx = set.intern_chain(chain);
        let prop_order = payload.property_order();
        let layer = Self::compute_fluent_merge_layer(set, key, chain_idx, prop_order);
        if layer > set.max_layer {
            set.max_layer = layer;
        }
        let theme_idx = set.intern_theme_var(payload);
        let src = set.next_source_order;
        set.next_source_order = src.saturating_add(1);
        let mut cascade = CascadeKey::from_variant(key, &chain, prop_order, src);
        cascade.merge_layer = layer;
        let decl = Decl::theme_var(key, chain_idx, theme_idx, cascade);
        set.push_sorted_decl(decl, &chain);
    }

    fn compute_fluent_merge_layer(
        set: &OwnedDeclSet,
        key: VariantKey,
        chain_idx: u16,
        prop_order: PropertyOrder,
    ) -> u16 {
        let mut bucket_max_layer = 0u16;
        for d in &set.decls {
            if d.key == key && d.chain_idx == chain_idx && d.cascade.merge_layer > bucket_max_layer
            {
                bucket_max_layer = d.cascade.merge_layer;
            }
        }
        let fam = prop_order.family_id();
        let needs_bump = fam.is_some()
            && set
                .decls
                .iter()
                .filter(|d| {
                    d.key == key
                        && d.chain_idx == chain_idx
                        && d.cascade.merge_layer == bucket_max_layer
                        && d.cascade.prop_order.family_id() == fam
                })
                .map(|d| d.cascade.prop_order)
                .max()
                .is_some_and(|max_po| prop_order < max_po);
        if needs_bump {
            bucket_max_layer.saturating_add(1)
        } else {
            bucket_max_layer
        }
    }

    /// Appends a live theme-variable declaration with canonical [`CascadeKey`].
    pub fn push_theme_var(
        &mut self,
        key: VariantKey,
        chain: SelectorChain,
        payload: ThemeVarPayload,
    ) {
        let set = self.ensure_owned();
        let chain_idx = set.intern_chain(chain);
        let theme_idx = set.intern_theme_var(payload);
        let src = set.next_source_order;
        set.next_source_order = src.saturating_add(1);
        let mut cascade = CascadeKey::from_variant(key, &chain, payload.property_order(), src);
        cascade.merge_layer = set.max_layer;
        let decl = Decl::theme_var(key, chain_idx, theme_idx, cascade);
        set.push_sorted_decl(decl, &chain);
    }

    #[inline]
    pub fn markers_mut(&mut self) -> &mut SelectorMarkers {
        &mut self.ensure_owned().markers
    }

    #[inline]
    pub fn merge_markers(&mut self, other: &SelectorMarkers) {
        if other.is_empty() {
            return;
        }
        self.ensure_owned().markers.merge(other);
    }

    /// Losslessly merges all declarations and selector markers from `other` into `self`.
    ///
    /// When `bump_layer` is `true` (default `.merge()` / `.mix()` / `cn![]`), every incoming
    /// decl's `merge_layer` is shifted by `self.max_layer + 1` (strictly associative across
    /// `(a.merge(b)).merge(c) == a.merge(b.merge(c))` while preserving `tailwind-merge` caller
    /// override semantics). When `bump_layer` is `false` (`merge_css_cascade`), incoming decls
    /// merge at layer `0` using pure CSS cascade `PropertyOrder`.
    pub fn merge_from(&mut self, other: &DeclStorage, bump_layer: bool) {
        let keep_rtl = self.resolved_rtl() || other.resolved_rtl();
        let other_decls = other.decls();
        let other_markers = other.markers();
        if other_decls.is_empty() && other_markers.is_empty() {
            if keep_rtl {
                self.set_resolved_rtl(true);
            }
            return;
        }
        if self.is_empty() {
            *self = other.clone();
            if keep_rtl {
                self.set_resolved_rtl(true);
            }
            return;
        }
        let other_chains = other.chains();
        let other_themes = other.theme_vars();
        let other_max_layer = other.max_layer();
        let set = self.ensure_owned();
        set.resolved_rtl = keep_rtl;
        set.append_from_raw(
            other_decls,
            other_chains,
            other_themes,
            other_markers,
            other_max_layer,
            bump_layer,
        );
        if !other_decls.is_empty() {
            set.sort_canonical();
            set.compact_exact_single_slots();
        }
    }

    /// Filters only unconditional base concrete declarations in place (`d.is_base() && !d.is_theme_var()`),
    /// leaving all conditional variants (e.g. `md:@container-normal`), pseudo-elements, and markers intact.
    pub fn retain_base_ops(&mut self, keep_op: impl Fn(&StyleOp) -> bool) {
        let decls = self.decls();
        if decls.is_empty() {
            return;
        }
        let all_ok = decls
            .iter()
            .all(|d| !d.is_base() || d.is_theme_var() || keep_op(&d.op));
        if all_ok {
            return;
        }
        let set = self.ensure_owned();
        set.decls
            .retain(|d| !d.is_base() || d.is_theme_var() || keep_op(&d.op));
        set.recompute_summary();
    }

    /// Filters non-pseudo declarations in place (keeping `::before`/`::after`/etc. pseudo-element
    /// declarations and selector markers intact) while avoiding allocation when nothing is removed.
    pub fn retain_ops(
        &mut self,
        keep_op: impl Fn(&StyleOp) -> bool,
        keep_theme: impl Fn(&ThemeVarPayload) -> bool,
    ) {
        let decls = self.decls();
        if decls.is_empty() {
            return;
        }
        let chains = self.chains();
        let themes = self.theme_vars();
        let all_ok = decls.iter().all(|d| {
            let is_pseudo = d.chain_idx != 0
                && chains
                    .get((d.chain_idx - 1) as usize)
                    .is_some_and(SelectorChain::contains_pseudo);
            if is_pseudo {
                return true;
            }
            if d.theme_idx != 0 {
                themes
                    .get((d.theme_idx - 1) as usize)
                    .is_none_or(&keep_theme)
            } else {
                keep_op(&d.op)
            }
        });
        if all_ok {
            return;
        }
        let set = self.ensure_owned();
        let chains = &set.chains;
        let themes = &set.theme_vars;
        set.decls.retain(|d| {
            let is_pseudo = d.chain_idx != 0
                && chains
                    .get((d.chain_idx - 1) as usize)
                    .is_some_and(SelectorChain::contains_pseudo);
            if is_pseudo {
                return true;
            }
            if d.theme_idx != 0 {
                themes
                    .get((d.theme_idx - 1) as usize)
                    .is_none_or(&keep_theme)
            } else {
                keep_op(&d.op)
            }
        });
        set.recompute_summary();
    }
}

/// Interactive state overrides extracted from `hover:*`, `active:*`, `focus:*`, `focus-visible:*`, `disabled:*` entries.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StateStyle {
    pub bg: Option<IssColor>,
    pub bg_color_keyword: Option<BgColorKeyword>,
    pub text_color: Option<IssColor>,
    pub border_color: Option<IssColor>,
    pub border_color_keyword: Option<BorderColorKeyword>,
    /// Per-side border width overrides (`[top, right, bottom, left]`) merged via [`Sides`].
    pub border_widths: Sides<OptF32>,
    /// Per-corner border radius overrides (`[top_left, top_right, bottom_right, bottom_left]`) merged via [`Corners`].
    pub border_radii: Corners<OptF32>,
    pub ring_width: Option<f32>,
    pub ring_color: Option<IssColor>,
    pub ring_color_keyword: Option<BorderColorKeyword>,
    pub outline_width: Option<f32>,
    pub outline_color: Option<OutlineColor>,
    pub outline_style: Option<OutlineStyle>,
    pub outline_offset: Option<f32>,
    pub shadow: Option<ShadowPreset>,
    pub opacity: Option<f32>,
    pub cursor: Option<Cursor>,
    pub accent_color: Option<AccentColor>,
    pub caret_color: Option<CaretColor>,
}

impl StateStyle {
    pub const EMPTY: Self = Self {
        bg: None,
        bg_color_keyword: None,
        text_color: None,
        border_color: None,
        border_color_keyword: None,
        border_widths: Sides::EMPTY,
        border_radii: Corners::EMPTY,
        ring_width: None,
        ring_color: None,
        ring_color_keyword: None,
        outline_width: None,
        outline_color: None,
        outline_style: None,
        outline_offset: None,
        shadow: None,
        opacity: None,
        cursor: None,
        accent_color: None,
        caret_color: None,
    };

    pub const fn is_empty(&self) -> bool {
        self.bg.is_none()
            && self.bg_color_keyword.is_none()
            && self.text_color.is_none()
            && self.border_color.is_none()
            && self.border_color_keyword.is_none()
            && !self.border_widths.any_set()
            && !self.border_radii.any_set()
            && self.ring_width.is_none()
            && self.ring_color.is_none()
            && self.ring_color_keyword.is_none()
            && self.outline_width.is_none()
            && self.outline_color.is_none()
            && self.outline_style.is_none()
            && self.outline_offset.is_none()
            && self.shadow.is_none()
            && self.opacity.is_none()
            && self.cursor.is_none()
            && self.accent_color.is_none()
            && self.caret_color.is_none()
    }

    #[inline]
    pub const fn has_border_width(&self) -> bool {
        self.border_widths.any_set()
    }

    #[inline]
    pub const fn has_border_radius(&self) -> bool {
        self.border_radii.any_set()
    }

    /// Resolves effective authored corner radii by overlaying only the corners explicitly overridden by
    /// this state onto `base`, inheriting all unspecified corners cleanly.
    #[inline]
    pub const fn resolve_border_radius(&self, base: AuthoredCorners) -> AuthoredCorners {
        AuthoredCorners::from_raw_authored(self.border_radii.resolve(base.as_authored_raw()))
    }

    /// Resolves effective per-side border widths by overlaying only the sides explicitly overridden
    /// by this state onto `base`, inheriting all unspecified sides cleanly.
    #[inline]
    pub const fn resolve_border_widths(&self, base: [f32; 4]) -> [f32; 4] {
        self.border_widths.resolve(base)
    }

    /// Resolves a single uniform border width (taking the max side after overlaying onto `base`)
    /// for native Iced controls (`button`, `text_input`) that only support a scalar border width.
    #[inline]
    pub const fn resolve_uniform_border_width(&self, base: f32) -> f32 {
        let [t, r, b, l] = self.border_widths.resolve([base; 4]);
        let m0 = if t >= r { t } else { r };
        let m1 = if b >= l { b } else { l };
        if m0 >= m1 { m0 } else { m1 }
    }

    pub fn merge(&self, overlay: &Self) -> Self {
        let (bg, bg_color_keyword) = if overlay.bg.is_some() {
            (overlay.bg, None)
        } else if overlay.bg_color_keyword.is_some() {
            (None, overlay.bg_color_keyword)
        } else {
            (self.bg, self.bg_color_keyword)
        };
        let (border_color, border_color_keyword) = if overlay.border_color.is_some() {
            (overlay.border_color, None)
        } else if overlay.border_color_keyword.is_some() {
            (None, overlay.border_color_keyword)
        } else {
            (self.border_color, self.border_color_keyword)
        };
        let (ring_color, ring_color_keyword) = if overlay.ring_color.is_some() {
            (overlay.ring_color, None)
        } else if overlay.ring_color_keyword.is_some() {
            (None, overlay.ring_color_keyword)
        } else {
            (self.ring_color, self.ring_color_keyword)
        };
        Self {
            bg,
            bg_color_keyword,
            text_color: overlay.text_color.or(self.text_color),
            border_color,
            border_color_keyword,
            border_widths: self.border_widths.merge(overlay.border_widths),
            border_radii: self.border_radii.merge(overlay.border_radii),
            ring_width: overlay.ring_width.or(self.ring_width),
            ring_color,
            ring_color_keyword,
            outline_width: overlay.outline_width.or(self.outline_width),
            outline_color: overlay.outline_color.or(self.outline_color),
            outline_style: overlay.outline_style.or(self.outline_style),
            outline_offset: overlay.outline_offset.or(self.outline_offset),
            shadow: overlay.shadow.or(self.shadow),
            opacity: overlay.opacity.or(self.opacity),
            cursor: overlay.cursor.or(self.cursor),
            accent_color: overlay.accent_color.or(self.accent_color),
            caret_color: overlay.caret_color.or(self.caret_color),
        }
    }

    /// Projects a compatibility [`StateStyle`] snapshot from an evaluated [`StyleRef`].
    #[inline]
    pub(crate) fn from_style(style: &StyleRef<'_>) -> Self {
        let bw = style.hot().border_width;
        let br = style.hot().border_radius;
        Self {
            bg: style.bg(),
            bg_color_keyword: style.bg_color_keyword(),
            text_color: style.text_color(),
            border_color: style.border_color(),
            border_color_keyword: style.border_color_keyword(),
            border_widths: Sides {
                top: bw[0],
                right: bw[1],
                bottom: bw[2],
                left: bw[3],
            },
            border_radii: Corners {
                top_left: br[0],
                top_right: br[1],
                bottom_right: br[2],
                bottom_left: br[3],
            },
            ring_width: style.ring_width(),
            ring_color: style.ring_color(),
            ring_color_keyword: style.ring_color_keyword(),
            outline_width: style.outline_width(),
            outline_color: style.outline_color(),
            outline_style: style.outline_style(),
            outline_offset: style.outline_offset(),
            shadow: style.shadow(),
            opacity: style.opacity(),
            cursor: style.cursor(),
            accent_color: style.accent_color(),
            caret_color: style.caret_color(),
        }
    }
}
