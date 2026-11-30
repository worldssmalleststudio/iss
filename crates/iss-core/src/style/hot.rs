//! Hot inline style block ([`HotStyle`]), `.rodata` [`CompiledStyle`], 8-byte [`TwStyle`] handle,
//! zero-copy [`StyleRef`], and owned [`IssStyle`].

use crate::color::IssColor;
use super::*;

/// Stylo-style hot style block (`<= 128 bytes` hard memory budget) storing everyday properties.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HotStyle {
    /// `[top, right, bottom, left]` padding in px (`16 B`).
    pub pad: [OptF32; 4],
    /// `[top, right, bottom, left]` margin in px (`16 B`).
    pub margin: [OptF32; 4],
    /// `[gap_x, gap_y]` in px (`8 B`).
    pub gap: [OptF32; 2],
    /// Width (`8 B`).
    pub width: Option<IssLength>,
    /// Height (`8 B`).
    pub height: Option<IssLength>,
    /// `[top, right, bottom, left]` border widths in px (`16 B`).
    pub border_width: [OptF32; 4],
    /// `[top_left, top_right, bottom_right, bottom_left]` border radii in px (`16 B`).
    pub border_radius: [OptF32; 4],
    /// Background color (`4 B`, validity bit in `flags.has_bg()`).
    pub bg: IssColor,
    /// Border color (`4 B`, validity bit in `flags.has_border_color()`).
    pub border_color: IssColor,
    /// Text color (`4 B`, validity bit in `flags.has_text_color()`).
    pub text_color: IssColor,
    /// Font size in px (`4 B`).
    pub font_size: OptF32,
    /// Explicit `leading-*` value (`4 B`, relative/absolute bit in `flags`).
    pub line_height: OptF32,
    /// Opacity `0.0..=1.0` (`4 B`).
    pub opacity: OptF32,
    /// Bitpacked enums, booleans, shadow, paired line-height, and color presence (`12 B`).
    pub flags: StyleFlags,
    /// Precomputed fast-path feature flags (`4 B`).
    pub features: FeatureFlags,
}

impl Default for HotStyle {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl HotStyle {
    pub const EMPTY: Self = Self {
        pad: [OptF32::NONE; 4],
        margin: [OptF32::NONE; 4],
        gap: [OptF32::NONE; 2],
        width: None,
        height: None,
        border_width: [OptF32::NONE; 4],
        border_radius: [OptF32::NONE; 4],
        bg: IssColor::TRANSPARENT,
        border_color: IssColor::TRANSPARENT,
        text_color: IssColor::TRANSPARENT,
        font_size: OptF32::NONE,
        line_height: OptF32::NONE,
        opacity: OptF32::NONE,
        flags: StyleFlags::EMPTY,
        features: FeatureFlags::NONE,
    };

    #[inline]
    pub const fn bg_opt(&self) -> Option<IssColor> {
        if self.flags.has_bg() { Some(self.bg) } else { None }
    }

    #[inline]
    pub const fn border_color_opt(&self) -> Option<IssColor> {
        if self.flags.has_border_color() { Some(self.border_color) } else { None }
    }

    #[inline]
    pub const fn text_color_opt(&self) -> Option<IssColor> {
        if self.flags.has_text_color() { Some(self.text_color) } else { None }
    }

    #[inline]
    pub const fn line_height_opt(&self) -> Option<LineHeight> {
        match self.line_height.get() {
            Some(v) => {
                if self.flags.line_height_is_relative() {
                    Some(LineHeight::Relative(v))
                } else {
                    Some(LineHeight::Absolute(v))
                }
            }
            None => None,
        }
    }

    #[inline]
    pub const fn paired_line_height_opt(&self) -> Option<f32> {
        decode_paired_line_height(self.flags.paired_line_height_idx())
    }

    #[inline]
    pub const fn resolved_line_height(&self) -> Option<LineHeight> {
        if let Some(lh) = self.line_height_opt() {
            Some(lh)
        } else {
            decode_paired_line_height_value(self.flags.paired_line_height_idx())
        }
    }

    #[inline]
    pub const fn resolved_padding(&self) -> [f32; 4] {
        [
            self.pad[0].unwrap_or(0.0),
            self.pad[1].unwrap_or(0.0),
            self.pad[2].unwrap_or(0.0),
            self.pad[3].unwrap_or(0.0),
        ]
    }

    #[inline]
    pub const fn has_padding(&self) -> bool {
        self.pad[0].is_some()
            || self.pad[1].is_some()
            || self.pad[2].is_some()
            || self.pad[3].is_some()
    }

    #[inline]
    pub const fn resolved_margin(&self) -> [f32; 4] {
        [
            self.margin[0].unwrap_or(0.0),
            self.margin[1].unwrap_or(0.0),
            self.margin[2].unwrap_or(0.0),
            self.margin[3].unwrap_or(0.0),
        ]
    }

    #[inline]
    pub const fn has_margin(&self) -> bool {
        self.margin[0].is_some()
            || self.margin[1].is_some()
            || self.margin[2].is_some()
            || self.margin[3].is_some()
    }

    #[inline]
    pub const fn resolved_border_widths(&self) -> [f32; 4] {
        [
            self.border_width[0].unwrap_or(0.0),
            self.border_width[1].unwrap_or(0.0),
            self.border_width[2].unwrap_or(0.0),
            self.border_width[3].unwrap_or(0.0),
        ]
    }

    #[inline]
    pub const fn has_any_border_width_set(&self) -> bool {
        self.border_width[0].is_some()
            || self.border_width[1].is_some()
            || self.border_width[2].is_some()
            || self.border_width[3].is_some()
    }

    #[inline]
    pub const fn has_border(&self) -> bool {
        let [t, r, b, l] = self.resolved_border_widths();
        t > 0.0 || r > 0.0 || b > 0.0 || l > 0.0
    }

    #[inline]
    pub const fn uniform_border_width(&self) -> Option<f32> {
        let [t, r, b, l] = self.resolved_border_widths();
        let tr = if t >= r { t - r } else { r - t };
        let rb = if r >= b { r - b } else { b - r };
        let bl = if b >= l { b - l } else { l - b };
        if tr < 1e-4 && rb < 1e-4 && bl < 1e-4 {
            Some(t)
        } else {
            None
        }
    }

    #[inline]
    pub const fn has_any_border_radius_set(&self) -> bool {
        self.border_radius[0].is_some()
            || self.border_radius[1].is_some()
            || self.border_radius[2].is_some()
            || self.border_radius[3].is_some()
    }

    #[inline]
    pub const fn border_radius_opt(&self) -> Option<[f32; 4]> {
        if self.has_any_border_radius_set() {
            Some(self.resolved_border_radius())
        } else {
            None
        }
    }

    #[inline]
    pub const fn resolved_border_radius(&self) -> [f32; 4] {
        [
            self.border_radius[0].unwrap_or(0.0),
            self.border_radius[1].unwrap_or(0.0),
            self.border_radius[2].unwrap_or(0.0),
            self.border_radius[3].unwrap_or(0.0),
        ]
    }

    #[inline]
    pub const fn has_border_radius(&self) -> bool {
        let [tl, tr, br, bl] = self.resolved_border_radius();
        tl > 0.0 || tr > 0.0 || br > 0.0 || bl > 0.0
    }

    #[inline]
    pub const fn is_scrollable(&self) -> bool {
        matches!(self.flags.overflow_x(), Some(Overflow::Auto | Overflow::Scroll))
            || matches!(self.flags.overflow_y(), Some(Overflow::Auto | Overflow::Scroll))
    }

    #[inline]
    pub const fn is_clipped(&self) -> bool {
        matches!(self.flags.overflow_x(), Some(Overflow::Hidden | Overflow::Clip))
            || matches!(self.flags.overflow_y(), Some(Overflow::Hidden | Overflow::Clip))
            || self.flags.truncate()
    }

    #[inline]
    pub const fn is_hidden(&self) -> bool {
        matches!(self.flags.display(), Some(Display::None))
    }
}


/// Pre-baked `.rodata` compiled style produced by `tw!("...")`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledStyle {
    pub hot: HotStyle,
    pub cold: StaticCold,
    pub typo: StaticTypo,
    pub variants: &'static [VariantEntry],
    pub ext_variants: Option<&'static StaticExtendedVariants>,
    pub features: FeatureFlags,
}

impl CompiledStyle {
    pub const EMPTY: Self = Self {
        hot: HotStyle::EMPTY,
        cold: StaticCold::None,
        typo: StaticTypo::None,
        variants: &[],
        ext_variants: None,
        features: FeatureFlags::NONE,
    };
}

/// Zero-overhead 8-byte `Copy` handle to a pre-baked `.rodata` [`CompiledStyle`] emitted by `tw!("...")`.
#[repr(transparent)]
#[derive(Debug, Clone, Copy)]
pub struct TwStyle(pub &'static CompiledStyle);

impl TwStyle {
    pub const EMPTY: Self = Self(&CompiledStyle::EMPTY);

    #[inline]
    pub const fn compiled(self) -> &'static CompiledStyle {
        self.0
    }

    #[inline]
    pub const fn hot(self) -> &'static HotStyle {
        &self.0.hot
    }

    #[inline]
    pub const fn cold(self) -> Option<&'static ColdLayout> {
        self.0.cold.layout()
    }

    #[inline]
    pub const fn cold_grid(self) -> Option<&'static ColdGrid> {
        self.0.cold.grid()
    }

    #[inline]
    pub const fn cold_bg(self) -> Option<&'static ColdBackground> {
        self.0.cold.bg()
    }

    #[inline]
    pub const fn cold_border(self) -> Option<&'static ColdBorderOutline> {
        self.0.cold.border()
    }

    #[inline]
    pub const fn cold_effects(self) -> Option<&'static ColdEffects> {
        self.0.cold.effects()
    }

    #[inline]
    pub const fn cold_filters(self) -> Option<&'static ColdFilters> {
        self.0.cold.filters()
    }

    #[inline]
    pub const fn cold_transforms(self) -> Option<&'static ColdTransforms> {
        self.0.cold.transforms()
    }

    #[inline]
    pub const fn cold_motion(self) -> Option<&'static ColdMotionSvg> {
        self.0.cold.motion()
    }

    #[inline]
    pub const fn cold_interactivity(self) -> Option<&'static ColdInteractivity> {
        self.0.cold.interactivity()
    }

    #[inline]
    pub const fn typo(self) -> Option<&'static ColdTypography> {
        self.0.typo.typo()
    }

    #[inline]
    pub const fn text_strings(self) -> Option<&'static ColdTextStrings> {
        self.0.typo.strings()
    }

    #[inline]
    pub const fn variants(self) -> &'static [VariantEntry] {
        self.0.variants
    }

    #[inline]
    pub const fn extended_variants(self) -> &'static [ExtendedVariantEntry] {
        match self.0.ext_variants {
            Some(ext) => ext.extended,
            None => &[],
        }
    }

    #[inline]
    pub const fn selector_markers(self) -> &'static SelectorMarkers {
        match self.0.ext_variants {
            Some(ext) => &ext.markers,
            None => &SelectorMarkers::EMPTY,
        }
    }

    #[inline]
    pub const fn features(self) -> FeatureFlags {
        self.0.features
    }

    #[inline]
    pub const fn as_style_ref(self) -> StyleRef<'static> {
        StyleRef::Static(self.0)
    }

    /// Converts into an owned [`IssStyle`] without allocating (cold, typo, and variants stay static pointers).
    #[inline]
    pub const fn to_style(self) -> IssStyle {
        IssStyle {
            hot: self.0.hot,
            cold: match self.0.cold {
                StaticCold::None => ColdStorage::None,
                StaticCold::Layout(c) => ColdStorage::Static(c),
                StaticCold::Grid(g) => ColdStorage::StaticGrid(g),
                StaticCold::Bg(b) => ColdStorage::StaticBg(b),
                StaticCold::Border(bo) => ColdStorage::StaticBorder(bo),
                StaticCold::Effects(e) => ColdStorage::StaticEffects(e),
                StaticCold::Filters(fi) => ColdStorage::StaticFilters(fi),
                StaticCold::Transforms(tr) => ColdStorage::StaticTransforms(tr),
                StaticCold::Motion(m) => ColdStorage::StaticMotion(m),
                StaticCold::Interactivity(ia) => ColdStorage::StaticInteractivity(ia),
                StaticCold::Full(f) => ColdStorage::StaticFull(f),
            },
            typo: match self.0.typo {
                StaticTypo::None => ColdTypoStorage::None,
                StaticTypo::Basic(t) => ColdTypoStorage::Static(t),
                StaticTypo::WithStrings(w) => ColdTypoStorage::StaticWithStrings(w),
            },
            variants: match self.0.ext_variants {
                Some(ext) => VariantStorage::StaticExt(ext),
                None if self.0.variants.is_empty() => VariantStorage::None,
                None => VariantStorage::Static(self.0.variants),
            },
        }
    }

    /// Resolves responsive breakpoints and `dark:` mode in **0 ns** when no responsive/dark variants exist.
    #[inline]
    pub fn resolve(self, viewport_width: f32, is_dark: bool) -> StyleRef<'static> {
        StyleRef::Static(self.0).resolve(viewport_width, is_dark)
    }

    /// Resolves responsive breakpoints, `dark:` mode, and active interactive states (`hover`, `focus`, `focus-visible`, `active`, `disabled`).
    #[inline]
    pub fn resolve_with_states(
        self,
        viewport_width: f32,
        is_dark: bool,
        active_states: VariantKey,
    ) -> StyleRef<'static> {
        StyleRef::Static(self.0).resolve_with_states(viewport_width, is_dark, active_states)
    }

    /// Resolves responsive breakpoints only (`base -> sm -> md -> lg -> xl -> 2xl`).
    #[inline]
    pub fn resolve_for_width(self, viewport_width: f32) -> StyleRef<'static> {
        StyleRef::Static(self.0).resolve_for_width(viewport_width)
    }

    /// Resolves `dark:` overrides only.
    #[inline]
    pub fn resolve_dark(self, is_dark: bool) -> StyleRef<'static> {
        StyleRef::Static(self.0).resolve_dark(is_dark)
    }

    /// Overlays `other` on top of this static style, returning a composed [`IssStyle`].
    #[inline]
    pub fn mix<'a>(self, other: impl Into<StyleRef<'a>>) -> IssStyle {
        self.to_style().mix(other)
    }

    /// Alias for [`Self::mix`].
    #[inline]
    pub fn merge<'a>(self, other: impl Into<StyleRef<'a>>) -> IssStyle {
        self.mix(other)
    }

    /// Emits exact Tailwind CSS v4 inline declarations.
    #[inline]
    pub fn to_inline_css(self) -> String {
        self.as_style_ref().to_inline_css()
    }

    /// Emits exact CSS stylesheet rules for conditional variants scoped to `scope_selector`.
    #[inline]
    pub fn to_css_rules(self, scope_selector: &str) -> Vec<String> {
        self.as_style_ref().to_css_rules(scope_selector)
    }

    /// Emits exact CSS stylesheet rules using the requested [`IssThemeMode`] for `dark:*` variants.
    #[inline]
    pub fn to_css_rules_with_theme_mode(
        self,
        scope_selector: &str,
        theme_mode: IssThemeMode,
    ) -> Vec<String> {
        self.as_style_ref()
            .to_css_rules_with_theme_mode(scope_selector, theme_mode)
    }

    #[inline]
    pub const fn pad_top(self) -> Option<f32> {
        self.0.hot.pad[0].get()
    }

    #[inline]
    pub const fn width(self) -> Option<IssLength> {
        self.0.hot.width
    }

    #[inline]
    pub const fn height(self) -> Option<IssLength> {
        self.0.hot.height
    }

    #[inline]
    pub const fn bg(self) -> Option<IssColor> {
        self.0.hot.bg_opt()
    }
}

/// Zero-copy borrowed or static style reference avoiding kilobyte by-value copies.
#[derive(Debug, Clone)]
pub enum StyleRef<'a> {
    Static(&'static CompiledStyle),
    Borrowed(&'a IssStyle),
    Owned(IssStyle),
}

impl<'a> From<TwStyle> for StyleRef<'a> {
    #[inline]
    fn from(tw: TwStyle) -> Self {
        Self::Static(tw.0)
    }
}

impl<'a> From<&TwStyle> for StyleRef<'a> {
    #[inline]
    fn from(tw: &TwStyle) -> Self {
        Self::Static(tw.0)
    }
}

impl<'a> From<IssStyle> for StyleRef<'a> {
    #[inline]
    fn from(s: IssStyle) -> Self {
        Self::Owned(s)
    }
}

impl<'a> From<&'a IssStyle> for StyleRef<'a> {
    #[inline]
    fn from(s: &'a IssStyle) -> Self {
        Self::Borrowed(s)
    }
}

/// Compact runtime-mutable style (`<= 192 bytes`, Stylo-style hot/cold/typo split + sparse variants).
#[derive(Debug, Clone)]
pub struct IssStyle {
    pub hot: HotStyle,
    pub cold: ColdStorage,
    pub typo: ColdTypoStorage,
    pub variants: VariantStorage,
}

/// Alias representing a resolved [`IssStyle`] after folding active responsive breakpoints / dark mode.
pub type ResolvedStyle = IssStyle;

impl Default for IssStyle {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

fn variants_semantically_equal(a: &[VariantEntry], b: &[VariantEntry]) -> bool {
    if a.is_empty() && b.is_empty() {
        return true;
    }
    if a == b {
        return true;
    }
    let mut keys: Vec<VariantKey> = Vec::with_capacity(8);
    for e in a.iter().chain(b.iter()) {
        if !keys.contains(&e.key) {
            keys.push(e.key);
        }
    }
    for key in keys {
        let mut sa = IssStyle::EMPTY;
        for e in a {
            if e.key == key {
                sa.apply_op(e.op);
            }
        }
        let mut sb = IssStyle::EMPTY;
        for e in b {
            if e.key == key {
                sb.apply_op(e.op);
            }
        }
        if sa.hot != sb.hot || sa.cold != sb.cold || sa.typo != sb.typo {
            return false;
        }
    }
    true
}

fn extended_variants_semantically_equal(
    a: &[ExtendedVariantEntry],
    b: &[ExtendedVariantEntry],
) -> bool {
    if a.is_empty() && b.is_empty() {
        return true;
    }
    if a == b {
        return true;
    }
    let mut keys: Vec<(VariantKey, SelectorChain)> = Vec::with_capacity(8);
    for e in a.iter().chain(b.iter()) {
        let pair = (e.key, e.chain);
        if !keys.contains(&pair) {
            keys.push(pair);
        }
    }
    for (key, chain) in keys {
        let mut sa = IssStyle::EMPTY;
        for e in a {
            if e.key == key && e.chain == chain {
                sa.apply_op_raw(e.op);
            }
        }
        let mut sb = IssStyle::EMPTY;
        for e in b {
            if e.key == key && e.chain == chain {
                sb.apply_op_raw(e.op);
            }
        }
        if sa.hot != sb.hot || sa.cold != sb.cold || sa.typo != sb.typo {
            return false;
        }
    }
    true
}

impl PartialEq for IssStyle {
    fn eq(&self, other: &Self) -> bool {
        self.hot == other.hot
            && self.cold == other.cold
            && self.typo == other.typo
            && self.variants.markers() == other.variants.markers()
            && self.variants.theme_bindings_slice() == other.variants.theme_bindings_slice()
            && variants_semantically_equal(self.variants.as_slice(), other.variants.as_slice())
            && extended_variants_semantically_equal(
                self.variants.extended_slice(),
                other.variants.extended_slice(),
            )
    }
}

impl PartialEq for TwStyle {
    fn eq(&self, other: &Self) -> bool {
        if core::ptr::eq(self.0, other.0) {
            return true;
        }
        self.0.hot == other.0.hot
            && self.0.cold.layout().unwrap_or(&ColdLayout::EMPTY)
                == other.0.cold.layout().unwrap_or(&ColdLayout::EMPTY)
            && self.0.cold.grid().unwrap_or(&ColdGrid::EMPTY)
                == other.0.cold.grid().unwrap_or(&ColdGrid::EMPTY)
            && self.0.cold.bg().unwrap_or(&ColdBackground::EMPTY)
                == other.0.cold.bg().unwrap_or(&ColdBackground::EMPTY)
            && self.0.cold.border().unwrap_or(&ColdBorderOutline::EMPTY)
                == other.0.cold.border().unwrap_or(&ColdBorderOutline::EMPTY)
            && self.0.cold.effects().unwrap_or(&ColdEffects::EMPTY)
                == other.0.cold.effects().unwrap_or(&ColdEffects::EMPTY)
            && self.0.cold.filters().unwrap_or(&ColdFilters::EMPTY)
                == other.0.cold.filters().unwrap_or(&ColdFilters::EMPTY)
            && self.0.cold.transforms().unwrap_or(&ColdTransforms::EMPTY)
                == other.0.cold.transforms().unwrap_or(&ColdTransforms::EMPTY)
            && self.0.cold.motion().unwrap_or(&ColdMotionSvg::EMPTY)
                == other.0.cold.motion().unwrap_or(&ColdMotionSvg::EMPTY)
            && self.0.cold.interactivity().unwrap_or(&ColdInteractivity::EMPTY)
                == other.0.cold.interactivity().unwrap_or(&ColdInteractivity::EMPTY)
            && self.0.typo.typo().unwrap_or(&ColdTypography::EMPTY)
                == other.0.typo.typo().unwrap_or(&ColdTypography::EMPTY)
            && self.0.typo.strings().unwrap_or(&ColdTextStrings::EMPTY)
                == other.0.typo.strings().unwrap_or(&ColdTextStrings::EMPTY)
            && self.selector_markers() == other.selector_markers()
            && self.as_style_ref().theme_bindings() == other.as_style_ref().theme_bindings()
            && variants_semantically_equal(self.variants(), other.variants())
            && extended_variants_semantically_equal(
                self.extended_variants(),
                other.extended_variants(),
            )
    }
}

impl PartialEq<IssStyle> for TwStyle {
    fn eq(&self, other: &IssStyle) -> bool {
        self.0.hot == other.hot
            && self.0.cold.layout().unwrap_or(&ColdLayout::EMPTY)
                == other.cold.as_ref().unwrap_or(&ColdLayout::EMPTY)
            && self.0.cold.grid().unwrap_or(&ColdGrid::EMPTY)
                == other.cold.grid_ref().unwrap_or(&ColdGrid::EMPTY)
            && self.0.cold.bg().unwrap_or(&ColdBackground::EMPTY)
                == other.cold.bg_ref().unwrap_or(&ColdBackground::EMPTY)
            && self.0.cold.border().unwrap_or(&ColdBorderOutline::EMPTY)
                == other.cold.border_ref().unwrap_or(&ColdBorderOutline::EMPTY)
            && self.0.cold.effects().unwrap_or(&ColdEffects::EMPTY)
                == other.cold.effects_ref().unwrap_or(&ColdEffects::EMPTY)
            && self.0.cold.filters().unwrap_or(&ColdFilters::EMPTY)
                == other.cold.filters_ref().unwrap_or(&ColdFilters::EMPTY)
            && self.0.cold.transforms().unwrap_or(&ColdTransforms::EMPTY)
                == other.cold.transforms_ref().unwrap_or(&ColdTransforms::EMPTY)
            && self.0.cold.motion().unwrap_or(&ColdMotionSvg::EMPTY)
                == other.cold.motion_ref().unwrap_or(&ColdMotionSvg::EMPTY)
            && self.0.cold.interactivity().unwrap_or(&ColdInteractivity::EMPTY)
                == other.cold.interactivity_ref().unwrap_or(&ColdInteractivity::EMPTY)
            && self.0.typo.typo().unwrap_or(&ColdTypography::EMPTY)
                == other.typo.as_ref().unwrap_or(&ColdTypography::EMPTY)
            && self.0.typo.strings().unwrap_or(&ColdTextStrings::EMPTY)
                == other.typo.strings_ref().unwrap_or(&ColdTextStrings::EMPTY)
            && self.selector_markers() == other.variants.markers()
            && self.as_style_ref().theme_bindings() == other.variants.theme_bindings_slice()
            && variants_semantically_equal(self.variants(), other.variants.as_slice())
            && extended_variants_semantically_equal(
                self.extended_variants(),
                other.variants.extended_slice(),
            )
    }
}

impl PartialEq<TwStyle> for IssStyle {
    fn eq(&self, other: &TwStyle) -> bool {
        other == self
    }
}

impl<'a> PartialEq<IssStyle> for StyleRef<'a> {
    fn eq(&self, other: &IssStyle) -> bool {
        self.hot() == &other.hot
            && self.cold().unwrap_or(&ColdLayout::EMPTY) == other.cold.as_ref().unwrap_or(&ColdLayout::EMPTY)
            && self.cold_grid().unwrap_or(&ColdGrid::EMPTY)
                == other.cold.grid_ref().unwrap_or(&ColdGrid::EMPTY)
            && self.cold_bg().unwrap_or(&ColdBackground::EMPTY)
                == other.cold.bg_ref().unwrap_or(&ColdBackground::EMPTY)
            && self.cold_border().unwrap_or(&ColdBorderOutline::EMPTY)
                == other.cold.border_ref().unwrap_or(&ColdBorderOutline::EMPTY)
            && self.cold_effects().unwrap_or(&ColdEffects::EMPTY)
                == other.cold.effects_ref().unwrap_or(&ColdEffects::EMPTY)
            && self.cold_filters().unwrap_or(&ColdFilters::EMPTY)
                == other.cold.filters_ref().unwrap_or(&ColdFilters::EMPTY)
            && self.cold_transforms().unwrap_or(&ColdTransforms::EMPTY)
                == other.cold.transforms_ref().unwrap_or(&ColdTransforms::EMPTY)
            && self.cold_motion().unwrap_or(&ColdMotionSvg::EMPTY)
                == other.cold.motion_ref().unwrap_or(&ColdMotionSvg::EMPTY)
            && self.cold_interactivity().unwrap_or(&ColdInteractivity::EMPTY)
                == other.cold.interactivity_ref().unwrap_or(&ColdInteractivity::EMPTY)
            && self.typo().unwrap_or(&ColdTypography::EMPTY)
                == other.typo.as_ref().unwrap_or(&ColdTypography::EMPTY)
            && self.text_strings().unwrap_or(&ColdTextStrings::EMPTY)
                == other.typo.strings_ref().unwrap_or(&ColdTextStrings::EMPTY)
            && self.selector_markers() == other.variants.markers()
            && self.theme_bindings() == other.variants.theme_bindings_slice()
            && variants_semantically_equal(self.variants(), other.variants.as_slice())
            && extended_variants_semantically_equal(
                self.extended_variants(),
                other.variants.extended_slice(),
            )
    }
}

impl<'a> PartialEq<TwStyle> for StyleRef<'a> {
    fn eq(&self, other: &TwStyle) -> bool {
        self.hot() == &other.0.hot
            && self.cold().unwrap_or(&ColdLayout::EMPTY)
                == other.0.cold.layout().unwrap_or(&ColdLayout::EMPTY)
            && self.cold_grid().unwrap_or(&ColdGrid::EMPTY)
                == other.0.cold.grid().unwrap_or(&ColdGrid::EMPTY)
            && self.cold_bg().unwrap_or(&ColdBackground::EMPTY)
                == other.0.cold.bg().unwrap_or(&ColdBackground::EMPTY)
            && self.cold_border().unwrap_or(&ColdBorderOutline::EMPTY)
                == other.0.cold.border().unwrap_or(&ColdBorderOutline::EMPTY)
            && self.cold_effects().unwrap_or(&ColdEffects::EMPTY)
                == other.0.cold.effects().unwrap_or(&ColdEffects::EMPTY)
            && self.cold_filters().unwrap_or(&ColdFilters::EMPTY)
                == other.0.cold.filters().unwrap_or(&ColdFilters::EMPTY)
            && self.cold_transforms().unwrap_or(&ColdTransforms::EMPTY)
                == other.0.cold.transforms().unwrap_or(&ColdTransforms::EMPTY)
            && self.cold_motion().unwrap_or(&ColdMotionSvg::EMPTY)
                == other.0.cold.motion().unwrap_or(&ColdMotionSvg::EMPTY)
            && self.cold_interactivity().unwrap_or(&ColdInteractivity::EMPTY)
                == other.0.cold.interactivity().unwrap_or(&ColdInteractivity::EMPTY)
            && self.typo().unwrap_or(&ColdTypography::EMPTY)
                == other.0.typo.typo().unwrap_or(&ColdTypography::EMPTY)
            && self.text_strings().unwrap_or(&ColdTextStrings::EMPTY)
                == other.0.typo.strings().unwrap_or(&ColdTextStrings::EMPTY)
            && self.selector_markers() == other.selector_markers()
            && self.theme_bindings() == other.as_style_ref().theme_bindings()
            && variants_semantically_equal(self.variants(), other.variants())
            && extended_variants_semantically_equal(
                self.extended_variants(),
                other.extended_variants(),
            )
    }
}

impl<'a, 'b> PartialEq<StyleRef<'b>> for StyleRef<'a> {
    fn eq(&self, other: &StyleRef<'b>) -> bool {
        self.hot() == other.hot()
            && self.cold().unwrap_or(&ColdLayout::EMPTY) == other.cold().unwrap_or(&ColdLayout::EMPTY)
            && self.cold_grid().unwrap_or(&ColdGrid::EMPTY)
                == other.cold_grid().unwrap_or(&ColdGrid::EMPTY)
            && self.cold_bg().unwrap_or(&ColdBackground::EMPTY)
                == other.cold_bg().unwrap_or(&ColdBackground::EMPTY)
            && self.cold_border().unwrap_or(&ColdBorderOutline::EMPTY)
                == other.cold_border().unwrap_or(&ColdBorderOutline::EMPTY)
            && self.cold_effects().unwrap_or(&ColdEffects::EMPTY)
                == other.cold_effects().unwrap_or(&ColdEffects::EMPTY)
            && self.cold_filters().unwrap_or(&ColdFilters::EMPTY)
                == other.cold_filters().unwrap_or(&ColdFilters::EMPTY)
            && self.cold_transforms().unwrap_or(&ColdTransforms::EMPTY)
                == other.cold_transforms().unwrap_or(&ColdTransforms::EMPTY)
            && self.cold_motion().unwrap_or(&ColdMotionSvg::EMPTY)
                == other.cold_motion().unwrap_or(&ColdMotionSvg::EMPTY)
            && self.cold_interactivity().unwrap_or(&ColdInteractivity::EMPTY)
                == other.cold_interactivity().unwrap_or(&ColdInteractivity::EMPTY)
            && self.typo().unwrap_or(&ColdTypography::EMPTY)
                == other.typo().unwrap_or(&ColdTypography::EMPTY)
            && self.text_strings().unwrap_or(&ColdTextStrings::EMPTY)
                == other.text_strings().unwrap_or(&ColdTextStrings::EMPTY)
            && self.selector_markers() == other.selector_markers()
            && self.theme_bindings() == other.theme_bindings()
            && variants_semantically_equal(self.variants(), other.variants())
            && extended_variants_semantically_equal(
                self.extended_variants(),
                other.extended_variants(),
            )
    }
}

impl<'a> StyleRef<'a> {
    #[inline]
    pub fn hot(&self) -> &HotStyle {
        match self {
            Self::Static(c) => &c.hot,
            Self::Borrowed(s) => &s.hot,
            Self::Owned(s) => &s.hot,
        }
    }

    #[inline]
    pub fn cold(&self) -> Option<&ColdLayout> {
        match self {
            Self::Static(c) => c.cold.layout(),
            Self::Borrowed(s) => s.cold.as_ref(),
            Self::Owned(s) => s.cold.as_ref(),
        }
    }

    #[inline]
    pub fn cold_grid(&self) -> Option<&ColdGrid> {
        match self {
            Self::Static(c) => c.cold.grid(),
            Self::Borrowed(s) => s.cold.grid_ref(),
            Self::Owned(s) => s.cold.grid_ref(),
        }
    }

    #[inline]
    pub fn cold_bg(&self) -> Option<&ColdBackground> {
        match self {
            Self::Static(c) => c.cold.bg(),
            Self::Borrowed(s) => s.cold.bg_ref(),
            Self::Owned(s) => s.cold.bg_ref(),
        }
    }

    #[inline]
    pub fn cold_border(&self) -> Option<&ColdBorderOutline> {
        match self {
            Self::Static(c) => c.cold.border(),
            Self::Borrowed(s) => s.cold.border_ref(),
            Self::Owned(s) => s.cold.border_ref(),
        }
    }

    #[inline]
    pub fn cold_effects(&self) -> Option<&ColdEffects> {
        match self {
            Self::Static(c) => c.cold.effects(),
            Self::Borrowed(s) => s.cold.effects_ref(),
            Self::Owned(s) => s.cold.effects_ref(),
        }
    }

    #[inline]
    pub fn cold_filters(&self) -> Option<&ColdFilters> {
        match self {
            Self::Static(c) => c.cold.filters(),
            Self::Borrowed(s) => s.cold.filters_ref(),
            Self::Owned(s) => s.cold.filters_ref(),
        }
    }

    #[inline]
    pub fn cold_transforms(&self) -> Option<&ColdTransforms> {
        match self {
            Self::Static(c) => c.cold.transforms(),
            Self::Borrowed(s) => s.cold.transforms_ref(),
            Self::Owned(s) => s.cold.transforms_ref(),
        }
    }

    #[inline]
    pub fn cold_motion(&self) -> Option<&ColdMotionSvg> {
        match self {
            Self::Static(c) => c.cold.motion(),
            Self::Borrowed(s) => s.cold.motion_ref(),
            Self::Owned(s) => s.cold.motion_ref(),
        }
    }

    #[inline]
    pub fn cold_interactivity(&self) -> Option<&ColdInteractivity> {
        match self {
            Self::Static(c) => c.cold.interactivity(),
            Self::Borrowed(s) => s.cold.interactivity_ref(),
            Self::Owned(s) => s.cold.interactivity_ref(),
        }
    }

    #[inline]
    pub fn typo(&self) -> Option<&ColdTypography> {
        match self {
            Self::Static(c) => c.typo.typo(),
            Self::Borrowed(s) => s.typo.as_ref(),
            Self::Owned(s) => s.typo.as_ref(),
        }
    }

    #[inline]
    pub fn text_strings(&self) -> Option<&ColdTextStrings> {
        match self {
            Self::Static(c) => c.typo.strings(),
            Self::Borrowed(s) => s.typo.strings_ref(),
            Self::Owned(s) => s.typo.strings_ref(),
        }
    }

    #[inline]
    pub fn variants(&self) -> &[VariantEntry] {
        match self {
            Self::Static(c) => match c.ext_variants {
                Some(ext) => ext.variants,
                None => c.variants,
            },
            Self::Borrowed(s) => s.variants.as_slice(),
            Self::Owned(s) => s.variants.as_slice(),
        }
    }

    #[inline]
    pub fn extended_variants(&self) -> &[ExtendedVariantEntry] {
        match self {
            Self::Static(c) => match c.ext_variants {
                Some(ext) => ext.extended,
                None => &[],
            },
            Self::Borrowed(s) => s.variants.extended_slice(),
            Self::Owned(s) => s.variants.extended_slice(),
        }
    }

    #[inline]
    pub fn selector_markers(&self) -> &SelectorMarkers {
        match self {
            Self::Static(c) => match c.ext_variants {
                Some(ext) => &ext.markers,
                None => &SelectorMarkers::EMPTY,
            },
            Self::Borrowed(s) => s.variants.markers(),
            Self::Owned(s) => s.variants.markers(),
        }
    }

    #[inline]
    pub fn has_selector_features(&self) -> bool {
        !self.extended_variants().is_empty()
            || !self.selector_markers().is_empty()
            || self.is_query_container()
    }

    /// Returns `true` when this style still carries unresolved `dark:*` variant entries.
    #[inline]
    pub fn has_unresolved_dark(&self) -> bool {
        self.features().contains(FeatureFlags::HAS_DARK_VARIANT)
    }

    /// Returns `true` when this style carries `@container` query conditional variants.
    #[inline]
    pub fn has_container_query_variants(&self) -> bool {
        if !self.features().contains(FeatureFlags::HAS_SELECTOR_STATE) {
            return false;
        }
        self.extended_variants()
            .iter()
            .any(|e| e.chain.contains_container_query())
    }

    #[inline]
    pub fn features(&self) -> FeatureFlags {
        match self {
            Self::Static(c) => c.features,
            Self::Borrowed(s) => s.hot.features,
            Self::Owned(s) => s.hot.features,
        }
    }

    #[inline]
    pub fn into_owned(self) -> IssStyle {
        match self {
            Self::Static(c) => TwStyle(c).to_style(),
            Self::Borrowed(s) => s.clone(),
            Self::Owned(s) => s,
        }
    }
}

impl IssStyle {
    pub const EMPTY: Self = Self {
        hot: HotStyle::EMPTY,
        cold: ColdStorage::None,
        typo: ColdTypoStorage::None,
        variants: VariantStorage::None,
    };

    #[inline]
    pub const fn as_style_ref(&self) -> StyleRef<'_> {
        StyleRef::Borrowed(self)
    }

    #[inline]
    pub fn extended_variants(&self) -> &[ExtendedVariantEntry] {
        self.variants.extended_slice()
    }

    #[inline]
    pub fn selector_markers(&self) -> &SelectorMarkers {
        self.variants.markers()
    }

    #[inline]
    pub fn has_selector_features(&self) -> bool {
        self.variants.has_extended_or_markers()
    }

    #[inline]
    pub(super) fn clear_text_str_slot(&mut self, slot: TextStrSlot) {
        if self.typo.strings_ref().is_some_and(|s| s.has(slot)) {
            self.typo.make_mut_with_strings().1.clear_slot(slot);
        }
    }

    #[inline]
    pub fn recompute_features(&mut self) {
        let mut f = if self.typo.as_ref().is_none() {
            match &self.cold {
                ColdStorage::None => compute_features_hot_layout(&self.hot, None),
                ColdStorage::Static(l) => compute_features_hot_layout(&self.hot, Some(l)),
                ColdStorage::Owned(l) => compute_features_hot_layout(&self.hot, Some(l)),
                ColdStorage::StaticGrid(g) => {
                    let mut hf = compute_features_hot_layout(&self.hot, None);
                    if g.grid_col_start.is_some()
                        || g.grid_col_end.is_some()
                        || g.grid_row_start.is_some()
                        || g.grid_row_end.is_some()
                    {
                        hf = hf.union(FeatureFlags::HAS_FLEX_GRID_META);
                    }
                    hf
                }
                ColdStorage::OwnedGrid(g) => {
                    let mut hf = compute_features_hot_layout(&self.hot, None);
                    if g.grid_col_start.is_some()
                        || g.grid_col_end.is_some()
                        || g.grid_row_start.is_some()
                        || g.grid_row_end.is_some()
                    {
                        hf = hf.union(FeatureFlags::HAS_FLEX_GRID_META);
                    }
                    hf
                }
                _ => compute_features_all(
                    &self.hot,
                    self.cold.as_ref(),
                    self.cold.grid_ref(),
                    self.cold.bg_ref(),
                    self.cold.border_ref(),
                    self.cold.effects_ref(),
                    self.cold.filters_ref(),
                    self.cold.transforms_ref(),
                    self.cold.motion_ref(),
                    self.cold.interactivity_ref(),
                    None,
                ),
            }
        } else {
            compute_features_all(
                &self.hot,
                self.cold.as_ref(),
                self.cold.grid_ref(),
                self.cold.bg_ref(),
                self.cold.border_ref(),
                self.cold.effects_ref(),
                self.cold.filters_ref(),
                self.cold.transforms_ref(),
                self.cold.motion_ref(),
                self.cold.interactivity_ref(),
                self.typo.as_ref(),
            )
        };
        if self.variants.is_static_pseudo_only() {
            f = f.union(FeatureFlags::HAS_PSEUDO_ELEMENT);
            if !self.variants.markers().is_empty() {
                f = f.union(FeatureFlags::HAS_SELECTOR_STATE);
            }
        } else if !self.variants.extended_slice().is_empty() || !self.variants.markers().is_empty() {
            f = f.union(FeatureFlags::HAS_SELECTOR_STATE);
            if self
                .variants
                .extended_slice()
                .iter()
                .any(|e| e.chain.contains_pseudo())
            {
                f = f.union(FeatureFlags::HAS_PSEUDO_ELEMENT);
            }
        }
        let tb = self.variants.theme_bindings_slice();
        if !tb.is_empty() {
            f = f.union(FeatureFlags::HAS_THEME_TOKENS);
            for b in tb {
                if !b.chain.is_empty() {
                    f = f.union(FeatureFlags::HAS_SELECTOR_STATE);
                    if b.chain.contains_pseudo() {
                        f = f.union(FeatureFlags::HAS_PSEUDO_ELEMENT);
                    }
                }
            }
        }
        if self
            .cold
            .as_ref()
            .is_some_and(|c| c.container_type_override() == ContainerType::InlineSize)
        {
            f = f.union(FeatureFlags::HAS_SELECTOR_STATE);
        }
        if self.variants.as_slice().iter().any(|e| e.key.has_dark())
            || self
                .variants
                .extended_slice()
                .iter()
                .any(|e| e.key.has_dark())
            || tb.iter().any(|b| b.key.has_dark())
        {
            f = f.union(FeatureFlags::HAS_DARK_VARIANT);
        }
        self.hot.features = f;
    }

}
