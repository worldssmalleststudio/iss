//! Single-schema [`StyleOp`], sparse [`VariantEntry`] storage, and extracted [`StateStyle`].

use crate::color::IssColor;
use super::*;

///
/// Replaces the duplicated 87-field `StylePatch` mirror completely.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StyleOp {
    /// Padding sides (`mask`: bit0=top, bit1=right, bit2=bottom, bit3=left).
    Pad { mask: u8, px: f32 },
    /// Logical inline padding (`mask`: bit0=inline-start, bit1=inline-end).
    PadLogical { mask: u8, px: f32 },
    /// Margin sides (`mask`: bit0=top, bit1=right, bit2=bottom, bit3=left, bit4=clear_auto).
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

/// One sparse conditional style override entry (`VariantKey` + [`StyleOp`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VariantEntry {
    pub key: VariantKey,
    pub op: StyleOp,
}

/// Zero-copy out-of-line storage for conditional variant overrides (`sm:`, `md:`, `dark:`, `hover:`,
/// `group-*`, `peer-*`, structural, `*:*`, `**:*`, `has-*`, `not-*`, `in-*`) and `group`/`peer` markers.
///
/// Extended selector payloads are stored behind single-pointer `StaticExt` / `OwnedExt` variants so
/// `size_of::<VariantStorage>()` and `size_of::<IssStyle>()` stay completely unchanged.
#[derive(Debug, Clone, Default)]
pub enum VariantStorage {
    #[default]
    None,
    Static(&'static [VariantEntry]),
    Owned(Vec<VariantEntry>),
    StaticExt(&'static StaticExtendedVariants),
    /// Resolved style retaining only pseudo-element entries from a static `.rodata` bundle
    /// (zero heap allocations on `resolve_with_selector_ctx`).
    StaticPseudoOnly(&'static StaticExtendedVariants),
    /// Resolved style retaining only static selector markers (`@container`, `group`, `peer`)
    /// from a `.rodata` bundle with zero heap allocations.
    StaticMarkersOnly(&'static StaticExtendedVariants),
    OwnedExt(Box<OwnedExtendedVariants>),
}

impl VariantStorage {
    #[inline]
    pub fn as_slice(&self) -> &[VariantEntry] {
        match self {
            Self::None | Self::StaticPseudoOnly(_) | Self::StaticMarkersOnly(_) => &[],
            Self::Static(s) => s,
            Self::Owned(v) => v.as_slice(),
            Self::StaticExt(e) => e.variants,
            Self::OwnedExt(e) => e.variants.as_slice(),
        }
    }

    #[inline]
    pub fn extended_slice(&self) -> &[ExtendedVariantEntry] {
        match self {
            Self::None | Self::Static(_) | Self::Owned(_) | Self::StaticMarkersOnly(_) => &[],
            Self::StaticExt(e) | Self::StaticPseudoOnly(e) => e.extended,
            Self::OwnedExt(e) => e.extended.as_slice(),
        }
    }

    #[inline]
    pub const fn is_static_pseudo_only(&self) -> bool {
        matches!(self, Self::StaticPseudoOnly(_))
    }

    #[inline]
    pub const fn static_ext_ref(&self) -> Option<&'static StaticExtendedVariants> {
        match self {
            Self::StaticExt(e) | Self::StaticPseudoOnly(e) => Some(e),
            _ => None,
        }
    }

    #[inline]
    pub fn markers(&self) -> &SelectorMarkers {
        match self {
            Self::None | Self::Static(_) | Self::Owned(_) => &SelectorMarkers::EMPTY,
            Self::StaticExt(e) | Self::StaticPseudoOnly(e) | Self::StaticMarkersOnly(e) => {
                &e.markers
            }
            Self::OwnedExt(e) => &e.markers,
        }
    }

    #[inline]
    pub fn theme_bindings_slice(&self) -> &[ThemeVarBinding] {
        match self {
            Self::None | Self::Static(_) | Self::Owned(_) | Self::StaticMarkersOnly(_) => &[],
            Self::StaticExt(e) | Self::StaticPseudoOnly(e) => e.theme_bindings,
            Self::OwnedExt(e) => e.theme_bindings.as_slice(),
        }
    }

    #[inline]
    pub fn has_theme_bindings(&self) -> bool {
        !self.theme_bindings_slice().is_empty()
    }

    #[inline]
    pub fn has_extended_or_markers(&self) -> bool {
        !self.extended_slice().is_empty()
            || !self.markers().is_empty()
            || self.has_theme_bindings()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.as_slice().is_empty() && !self.has_extended_or_markers()
    }

    fn ensure_owned_ext(&mut self) -> &mut OwnedExtendedVariants {
        match self {
            Self::None => {
                *self = Self::OwnedExt(Box::default());
            }
            Self::Static(s) => {
                *self = Self::OwnedExt(Box::new(OwnedExtendedVariants {
                    variants: s.to_vec(),
                    extended: Vec::new(),
                    markers: SelectorMarkers::EMPTY,
                    theme_bindings: Vec::new(),
                }));
            }
            Self::Owned(v) => {
                let variants = core::mem::take(v);
                *self = Self::OwnedExt(Box::new(OwnedExtendedVariants {
                    variants,
                    extended: Vec::new(),
                    markers: SelectorMarkers::EMPTY,
                    theme_bindings: Vec::new(),
                }));
            }
            Self::StaticExt(e) => {
                *self = Self::OwnedExt(Box::new(OwnedExtendedVariants {
                    variants: e.variants.to_vec(),
                    extended: e.extended.to_vec(),
                    markers: e.markers,
                    theme_bindings: e.theme_bindings.to_vec(),
                }));
            }
            Self::StaticPseudoOnly(e) => {
                let extended = e
                    .extended
                    .iter()
                    .copied()
                    .filter(|x| x.chain.contains_pseudo())
                    .collect();
                *self = Self::OwnedExt(Box::new(OwnedExtendedVariants {
                    variants: Vec::new(),
                    extended,
                    markers: e.markers,
                    theme_bindings: e.theme_bindings.to_vec(),
                }));
            }
            Self::StaticMarkersOnly(e) => {
                *self = Self::OwnedExt(Box::new(OwnedExtendedVariants {
                    variants: Vec::new(),
                    extended: Vec::new(),
                    markers: e.markers,
                    theme_bindings: Vec::new(),
                }));
            }
            Self::OwnedExt(_) => {}
        }
        match self {
            Self::OwnedExt(e) => e,
            _ => unreachable!(),
        }
    }

    #[inline]
    pub fn from_pseudo_entries(
        variants: Vec<VariantEntry>,
        extended: Vec<ExtendedVariantEntry>,
        markers: SelectorMarkers,
    ) -> Self {
        if extended.is_empty() && markers.is_empty() {
            if variants.is_empty() {
                Self::None
            } else {
                Self::Owned(variants)
            }
        } else {
            Self::OwnedExt(Box::new(OwnedExtendedVariants {
                variants,
                extended,
                markers,
                theme_bindings: Vec::new(),
            }))
        }
    }

    #[inline]
    pub fn replace_extended(&mut self, next: Vec<ExtendedVariantEntry>) {
        if next.is_empty() && self.markers().is_empty() && !self.has_theme_bindings() {
            let vars = self.as_slice().to_vec();
            *self = if vars.is_empty() {
                Self::None
            } else {
                Self::Owned(vars)
            };
        } else {
            self.ensure_owned_ext().extended = next;
        }
    }

    #[inline]
    pub fn push_theme_binding(&mut self, binding: ThemeVarBinding) {
        self.ensure_owned_ext().theme_bindings.push(binding);
    }

    #[inline]
    pub fn extend_theme_bindings(&mut self, bindings: &[ThemeVarBinding]) {
        if bindings.is_empty() {
            return;
        }
        self.ensure_owned_ext()
            .theme_bindings
            .extend_from_slice(bindings);
    }

    #[inline]
    pub fn clear_theme_bindings(&mut self) {
        match self {
            Self::None | Self::Static(_) | Self::Owned(_) | Self::StaticMarkersOnly(_) => {}
            Self::StaticExt(e) => {
                if e.extended.is_empty() && e.markers.is_empty() {
                    *self = if e.variants.is_empty() {
                        Self::None
                    } else {
                        Self::Static(e.variants)
                    };
                } else if !e.theme_bindings.is_empty() {
                    *self = Self::OwnedExt(Box::new(OwnedExtendedVariants {
                        variants: e.variants.to_vec(),
                        extended: e.extended.to_vec(),
                        markers: e.markers,
                        theme_bindings: Vec::new(),
                    }));
                }
            }
            Self::StaticPseudoOnly(e) => {
                if e.extended.is_empty() && e.markers.is_empty() {
                    *self = Self::None;
                } else if !e.theme_bindings.is_empty() {
                    let extended = e
                        .extended
                        .iter()
                        .copied()
                        .filter(|x| x.chain.contains_pseudo())
                        .collect();
                    *self = Self::OwnedExt(Box::new(OwnedExtendedVariants {
                        variants: Vec::new(),
                        extended,
                        markers: e.markers,
                        theme_bindings: Vec::new(),
                    }));
                }
            }
            Self::OwnedExt(ext) => {
                ext.theme_bindings.clear();
                if ext.extended.is_empty() && ext.markers.is_empty() {
                    let vars = core::mem::take(&mut ext.variants);
                    *self = if vars.is_empty() {
                        Self::None
                    } else {
                        Self::Owned(vars)
                    };
                }
            }
        }
    }

    /// Removes unconditional base [`ThemeVarBinding`] entries matching `pred` (e.g. when a later
    /// concrete utility or `via-none` reset overrides an earlier theme-variable binding).
    pub fn remove_base_theme_bindings(&mut self, pred: impl Fn(&ThemeVarBinding) -> bool) {
        if !self.has_theme_bindings() {
            return;
        }
        let any_match = self
            .theme_bindings_slice()
            .iter()
            .any(|b| b.key == VariantKey::BASE && b.chain.is_empty() && pred(b));
        if !any_match {
            return;
        }
        let ext = self.ensure_owned_ext();
        ext.theme_bindings
            .retain(|b| !(b.key == VariantKey::BASE && b.chain.is_empty() && pred(b)));
        if ext.theme_bindings.is_empty() && ext.extended.is_empty() && ext.markers.is_empty() {
            let vars = core::mem::take(&mut ext.variants);
            *self = if vars.is_empty() {
                Self::None
            } else {
                Self::Owned(vars)
            };
        }
    }

    #[inline]
    pub fn push(&mut self, entry: VariantEntry) {
        match self {
            Self::None => *self = Self::Owned(vec![entry]),
            Self::Static(s) => {
                let mut v = Vec::with_capacity(s.len() + 1);
                v.extend_from_slice(s);
                v.push(entry);
                *self = Self::Owned(v);
            }
            Self::Owned(v) => v.push(entry),
            Self::StaticExt(_)
            | Self::StaticPseudoOnly(_)
            | Self::StaticMarkersOnly(_)
            | Self::OwnedExt(_) => {
                self.ensure_owned_ext().variants.push(entry);
            }
        }
    }

    #[inline]
    pub fn extend_from_slice(&mut self, entries: &[VariantEntry]) {
        if entries.is_empty() {
            return;
        }
        match self {
            Self::None => *self = Self::Owned(entries.to_vec()),
            Self::Static(s) => {
                let mut v = Vec::with_capacity(s.len() + entries.len());
                v.extend_from_slice(s);
                v.extend_from_slice(entries);
                *self = Self::Owned(v);
            }
            Self::Owned(v) => v.extend_from_slice(entries),
            Self::StaticExt(_)
            | Self::StaticPseudoOnly(_)
            | Self::StaticMarkersOnly(_)
            | Self::OwnedExt(_) => {
                self.ensure_owned_ext().variants.extend_from_slice(entries);
            }
        }
    }

    #[inline]
    pub fn push_extended(&mut self, entry: ExtendedVariantEntry) {
        self.ensure_owned_ext().extended.push(entry);
    }

    #[inline]
    pub fn extend_extended(&mut self, entries: &[ExtendedVariantEntry]) {
        if entries.is_empty() {
            return;
        }
        self.ensure_owned_ext().extended.extend_from_slice(entries);
    }

    #[inline]
    pub fn markers_mut(&mut self) -> &mut SelectorMarkers {
        &mut self.ensure_owned_ext().markers
    }

    #[inline]
    pub fn merge_markers(&mut self, other: &SelectorMarkers) {
        if other.is_empty() {
            return;
        }
        self.ensure_owned_ext().markers.merge(other);
    }

    /// Filters variant ops, extended selector ops (excluding `::before`/`::after` pseudo-elements),
    /// and theme-variable bindings in place while preserving selector markers (`group`, `peer`,
    /// `@container`) and avoiding allocation when nothing is removed.
    pub fn retain_ops(
        &mut self,
        keep_op: impl Fn(&StyleOp) -> bool,
        keep_theme: impl Fn(&ThemeVarBinding) -> bool,
    ) {
        match self {
            Self::None | Self::StaticMarkersOnly(_) => return,
            Self::Static(s) => {
                if s.iter().all(|e| keep_op(&e.op)) {
                    return;
                }
                let kept: Vec<VariantEntry> =
                    s.iter().copied().filter(|e| keep_op(&e.op)).collect();
                *self = if kept.is_empty() {
                    Self::None
                } else {
                    Self::Owned(kept)
                };
                return;
            }
            Self::Owned(v) => {
                v.retain(|e| keep_op(&e.op));
                if v.is_empty() {
                    *self = Self::None;
                }
                return;
            }
            Self::StaticExt(e) => {
                let all_ok = e.variants.iter().all(|v| keep_op(&v.op))
                    && e.extended
                        .iter()
                        .all(|x| x.chain.contains_pseudo() || keep_op(&x.op))
                    && e.theme_bindings.iter().all(&keep_theme);
                if all_ok {
                    return;
                }
            }
            Self::StaticPseudoOnly(e) => {
                if e.theme_bindings.iter().all(&keep_theme) {
                    return;
                }
            }
            Self::OwnedExt(_) => {}
        }
        let ext = self.ensure_owned_ext();
        ext.variants.retain(|v| keep_op(&v.op));
        ext.extended
            .retain(|x| x.chain.contains_pseudo() || keep_op(&x.op));
        ext.theme_bindings.retain(&keep_theme);
        if ext.extended.is_empty() && ext.markers.is_empty() && ext.theme_bindings.is_empty() {
            let vars = core::mem::take(&mut ext.variants);
            *self = if vars.is_empty() {
                Self::None
            } else {
                Self::Owned(vars)
            };
        }
    }
}

/// Interactive state overrides extracted from `hover:*`, `active:*`, `focus:*`, `focus-visible:*`, `disabled:*` entries.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StateStyle {
    pub bg: Option<IssColor>,
    pub text_color: Option<IssColor>,
    pub border_color: Option<IssColor>,
    pub border_width: Option<f32>,
    /// Bitmask of border sides overridden by `border_width` (`bit0=T, bit1=R, bit2=B, bit3=L`; `0` = all 4 when `border_width` is `Some`).
    pub border_width_mask: u8,
    pub border_radius: Option<[f32; 4]>,
    /// Bitmask of corners overridden by `border_radius` (`bit0=TL, bit1=TR, bit2=BR, bit3=BL`; `0` = all 4 when `border_radius` is `Some`).
    pub border_radius_mask: u8,
    pub ring_width: Option<f32>,
    pub ring_color: Option<IssColor>,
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
        text_color: None,
        border_color: None,
        border_width: None,
        border_width_mask: 0,
        border_radius: None,
        border_radius_mask: 0,
        ring_width: None,
        ring_color: None,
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
            && self.text_color.is_none()
            && self.border_color.is_none()
            && self.border_width.is_none()
            && self.border_radius.is_none()
            && self.ring_width.is_none()
            && self.ring_color.is_none()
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

    /// Resolves effective corner radii by overlaying only the corners explicitly overridden by
    /// this state onto `base`, inheriting all unspecified corners cleanly.
    #[inline]
    pub const fn resolve_border_radius(&self, mut base: [f32; 4]) -> [f32; 4] {
        if let Some(ov) = self.border_radius {
            let mask = if self.border_radius_mask == 0 {
                0b1111
            } else {
                self.border_radius_mask
            };
            if (mask & 1) != 0 { base[0] = ov[0]; }
            if (mask & 2) != 0 { base[1] = ov[1]; }
            if (mask & 4) != 0 { base[2] = ov[2]; }
            if (mask & 8) != 0 { base[3] = ov[3]; }
        }
        base
    }

    /// Resolves effective per-side border widths by overlaying only the sides explicitly overridden
    /// by this state onto `base`, inheriting all unspecified sides cleanly.
    #[inline]
    pub const fn resolve_border_widths(&self, mut base: [f32; 4]) -> [f32; 4] {
        if let Some(w) = self.border_width {
            let mask = if self.border_width_mask == 0 {
                0b1111
            } else {
                self.border_width_mask
            };
            if (mask & 1) != 0 { base[0] = w; }
            if (mask & 2) != 0 { base[1] = w; }
            if (mask & 4) != 0 { base[2] = w; }
            if (mask & 8) != 0 { base[3] = w; }
        }
        base
    }

    pub fn merge(&self, overlay: &Self) -> Self {
        let (border_radius, border_radius_mask) = match (self.border_radius, overlay.border_radius)
        {
            (None, None) => (None, 0),
            (Some(a), None) => (Some(a), self.border_radius_mask),
            (None, Some(b)) => (Some(b), overlay.border_radius_mask),
            (Some(mut a), Some(b)) => {
                let om = if overlay.border_radius_mask == 0 {
                    0b1111
                } else {
                    overlay.border_radius_mask
                };
                if (om & 1) != 0 { a[0] = b[0]; }
                if (om & 2) != 0 { a[1] = b[1]; }
                if (om & 4) != 0 { a[2] = b[2]; }
                if (om & 8) != 0 { a[3] = b[3]; }
                let sm = if self.border_radius_mask == 0 {
                    0b1111
                } else {
                    self.border_radius_mask
                };
                (Some(a), sm | om)
            }
        };
        let (border_width, border_width_mask) = match (self.border_width, overlay.border_width) {
            (None, None) => (None, 0),
            (Some(w), None) => (Some(w), self.border_width_mask),
            (_, Some(w)) => (Some(w), overlay.border_width_mask),
        };
        Self {
            bg: overlay.bg.or(self.bg),
            text_color: overlay.text_color.or(self.text_color),
            border_color: overlay.border_color.or(self.border_color),
            border_width,
            border_width_mask,
            border_radius,
            border_radius_mask,
            ring_width: overlay.ring_width.or(self.ring_width),
            ring_color: overlay.ring_color.or(self.ring_color),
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

    /// Applies a single [`StyleOp`] into this interactive state overlay.
    pub fn apply_op(&mut self, op: StyleOp) {
        match op {
            StyleOp::Bg(c) => self.bg = Some(c),
            StyleOp::TextColor(c) => self.text_color = Some(c),
            StyleOp::BorderColor(c) => self.border_color = Some(c),
            StyleOp::BorderWidth { mask, px } => {
                self.border_width = Some(px);
                self.border_width_mask = mask & 0b1111;
            }
            StyleOp::BorderWidthLogical { mask, px } => {
                self.border_width = Some(px);
                // Logical inline-start (bit0 -> left bit3), inline-end (bit1 -> right bit1) in LTR.
                let mut phys = 0u8;
                if (mask & 1) != 0 { phys |= 8; }
                if (mask & 2) != 0 { phys |= 2; }
                self.border_width_mask = phys;
            }
            StyleOp::BorderRadius { mask, px } | StyleOp::BorderRadiusLogical { mask, px } => {
                let mut cur = self.border_radius.unwrap_or([0.0; 4]);
                if (mask & 1) != 0 { cur[0] = px; }
                if (mask & 2) != 0 { cur[1] = px; }
                if (mask & 4) != 0 { cur[2] = px; }
                if (mask & 8) != 0 { cur[3] = px; }
                self.border_radius = Some(cur);
                self.border_radius_mask |= mask & 0b1111;
            }
            StyleOp::RingWidth(w) => self.ring_width = Some(w),
            StyleOp::RingColor(c) => self.ring_color = Some(c),
            StyleOp::OutlineWidth(w) => self.outline_width = Some(w),
            StyleOp::OutlineColor(c) => self.outline_color = Some(c),
            StyleOp::OutlineStyle(s) => self.outline_style = Some(s),
            StyleOp::OutlineOffset(o) => self.outline_offset = Some(o),
            StyleOp::Shadow(sh) => self.shadow = Some(sh),
            StyleOp::Opacity(op) => self.opacity = Some(op),
            StyleOp::Cursor(c) => self.cursor = Some(c),
            StyleOp::AccentColor(c) => self.accent_color = Some(c),
            StyleOp::CaretColor(c) => self.caret_color = Some(c),
            _ => {}
        }
    }
}
