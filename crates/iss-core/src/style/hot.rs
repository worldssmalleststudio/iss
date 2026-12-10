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
    pub const fn border_radius_opt(&self) -> Option<AuthoredCorners> {
        if self.has_any_border_radius_set() {
            Some(self.authored_border_radius())
        } else {
            None
        }
    }

    #[inline]
    pub const fn authored_border_radius(&self) -> AuthoredCorners {
        AuthoredCorners::from_opt_array(self.border_radius)
    }

    #[inline]
    pub fn resolve_border_radius(&self, width: f32, height: f32) -> ResolvedCorners {
        self.authored_border_radius().resolve(width, height)
    }

    #[inline]
    pub const fn has_border_radius(&self) -> bool {
        !self.authored_border_radius().is_zero()
    }

    #[inline]
    pub const fn has_percent_border_radius(&self) -> bool {
        self.authored_border_radius().has_percent()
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

/// Resolves authored corner radii (`>= 0.0` in px, `< 0.0` as negative percentage `-pct`)
/// against a drawn box's `(width, height)` (`min(w, h) * pct / 100.0`).
#[inline]
pub fn resolve_border_radius_for_size(
    radii: AuthoredCorners,
    width: f32,
    height: f32,
) -> ResolvedCorners {
    radii.resolve(width, height)
}


/// Pre-baked `.rodata` compiled style produced by `tw!("...")`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledStyle {
    pub hot: HotStyle,
    pub cold: StaticCold,
    pub typo: StaticTypo,
    /// Pre-sorted authored declaration stream (`(is_pseudo, CascadeKey)` order) embedded in `.rodata`.
    pub decls: &'static [Decl],
    /// Optional `.rodata` side-table bundle (chains, theme vars, markers, pseudo offsets).
    pub ext: Option<&'static StaticDeclBundle>,
    pub features: FeatureFlags,
    /// Precomputed bitwise union of `d.key.0` across `decls` (packed into trailing alignment padding).
    pub variant_key_union: u16,
    /// Precomputed [`Decl`] summary bitmask (`Decl::FLAG_*`, packed into trailing alignment padding).
    pub decl_flags: u8,
}

impl CompiledStyle {
    pub const EMPTY: Self = Self {
        hot: HotStyle::EMPTY,
        cold: StaticCold::None,
        typo: StaticTypo::None,
        decls: &[],
        ext: None,
        features: FeatureFlags::NONE,
        variant_key_union: 0,
        decl_flags: 0,
    };

    #[inline]
    pub const fn variant_key_union(&self) -> u16 {
        self.variant_key_union
    }

    #[inline]
    pub const fn decl_flags(&self) -> u8 {
        self.decl_flags
    }

    #[inline]
    pub const fn has_selector_chains(&self) -> bool {
        (self.decl_flags & Decl::FLAG_HAS_CHAINS) != 0
    }

    #[inline]
    pub const fn has_has_selector(&self) -> bool {
        (self.decl_flags & Decl::FLAG_HAS_HAS_SELECTOR) != 0
    }

    #[inline]
    pub const fn has_has_attr_selector(&self) -> bool {
        (self.decl_flags & Decl::FLAG_HAS_HAS_ATTR_SELECTOR) != 0
    }

    #[inline]
    pub const fn has_descendant_combinator(&self) -> bool {
        (self.decl_flags & Decl::FLAG_HAS_DESCENDANT_COMBINATOR) != 0
    }

    #[inline]
    pub const fn has_direct_child_combinator(&self) -> bool {
        (self.decl_flags & Decl::FLAG_HAS_DIRECT_CHILD_COMBINATOR) != 0
    }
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
    pub const fn decls(self) -> &'static [Decl] {
        self.0.decls
    }

    #[inline]
    pub const fn chains(self) -> &'static [SelectorChain] {
        match self.0.ext {
            Some(ext) => ext.chains,
            None => &[],
        }
    }

    #[inline]
    pub const fn theme_vars(self) -> &'static [ThemeVarPayload] {
        match self.0.ext {
            Some(ext) => ext.theme_vars,
            None => &[],
        }
    }

    /// Compatibility accessor returning non-base standard variants (plus base `!important`)
    /// reconstructed from the unified `Decl` stream.
    pub fn variants(self) -> Vec<VariantEntry> {
        self.as_style_ref().variants()
    }

    /// Compatibility accessor returning extended selector variants reconstructed from `decls`.
    pub fn extended_variants(self) -> Vec<ExtendedVariantEntry> {
        self.as_style_ref().extended_variants()
    }

    #[inline]
    pub const fn selector_markers(self) -> &'static SelectorMarkers {
        match self.0.ext {
            Some(ext) => &ext.markers,
            None => &SelectorMarkers::EMPTY,
        }
    }

    #[inline]
    pub const fn features(self) -> FeatureFlags {
        self.0.features
    }

    #[inline]
    pub const fn variant_key_union(self) -> u16 {
        self.0.variant_key_union
    }

    #[inline]
    pub const fn decl_flags(self) -> u8 {
        self.0.decl_flags
    }

    #[inline]
    pub const fn has_selector_chains(self) -> bool {
        self.0.has_selector_chains()
    }

    #[inline]
    pub const fn has_has_selector(self) -> bool {
        self.0.has_has_selector()
    }

    #[inline]
    pub const fn has_has_attr_selector(self) -> bool {
        self.0.has_has_attr_selector()
    }

    #[inline]
    pub const fn has_descendant_combinator(self) -> bool {
        self.0.has_descendant_combinator()
    }

    #[inline]
    pub const fn has_direct_child_combinator(self) -> bool {
        self.0.has_direct_child_combinator()
    }

    #[inline]
    pub const fn as_style_ref(self) -> StyleRef<'static> {
        StyleRef::Static(self.0)
    }

    /// Converts into an owned [`IssStyle`] without allocating (cold, typo, and decls stay static pointers).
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
            decls: if self.0.decls.is_empty() && self.0.ext.is_none() {
                DeclStorage::None
            } else {
                DeclStorage::Static(self.0)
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

/// Compact runtime-mutable style (`<= 192 bytes`, Stylo-style hot/cold/typo split + lossless [`DeclStorage`]).
#[derive(Debug, Clone)]
pub struct IssStyle {
    pub hot: HotStyle,
    pub cold: ColdStorage,
    pub typo: ColdTypoStorage,
    pub decls: DeclStorage,
}

/// Alias representing a resolved [`IssStyle`] after folding active responsive breakpoints / dark mode.
pub type ResolvedStyle = IssStyle;

impl Default for IssStyle {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl From<TwStyle> for IssStyle {
    #[inline]
    fn from(tw: TwStyle) -> Self {
        tw.to_style()
    }
}

impl From<&TwStyle> for IssStyle {
    #[inline]
    fn from(tw: &TwStyle) -> Self {
        tw.to_style()
    }
}

#[derive(PartialEq)]
struct SnapshotView<'a> {
    hot: &'a HotStyle,
    cold: ColdSlabRefs<'a>,
    typo: &'a ColdTypography,
    strings: &'a ColdTextStrings,
}

#[inline]
fn snapshot_view<'a>(s: &'a StyleRef<'_>) -> SnapshotView<'a> {
    SnapshotView {
        hot: s.hot(),
        cold: ColdSlabRefs {
            layout: s.cold().unwrap_or(&ColdLayout::EMPTY),
            grid: s.cold_grid().unwrap_or(&ColdGrid::EMPTY),
            bg: s.cold_bg().unwrap_or(&ColdBackground::EMPTY),
            border: s.cold_border().unwrap_or(&ColdBorderOutline::EMPTY),
            effects: s.cold_effects().unwrap_or(&ColdEffects::EMPTY),
            filters: s.cold_filters().unwrap_or(&ColdFilters::EMPTY),
            transforms: s.cold_transforms().unwrap_or(&ColdTransforms::EMPTY),
            motion: s.cold_motion().unwrap_or(&ColdMotionSvg::EMPTY),
            interactivity: s.cold_interactivity().unwrap_or(&ColdInteractivity::EMPTY),
        },
        typo: s.typo().unwrap_or(&ColdTypography::EMPTY),
        strings: s.text_strings().unwrap_or(&ColdTextStrings::EMPTY),
    }
}

#[inline]
fn snapshots_equal(a: &StyleRef<'_>, b: &StyleRef<'_>) -> bool {
    snapshot_view(a) == snapshot_view(b)
}

fn replay_base_subset(
    decls: &[Decl],
    important_only: bool,
    dir: IssDirection,
) -> (HotStyle, ColdStorage, ColdTypoStorage) {
    let mut s = IssStyle::EMPTY;
    for d in decls {
        if d.is_base() && !d.is_theme_var() && (!important_only || d.is_important()) {
            s.apply_op_dir(d.op, dir);
        }
    }
    (s.hot, s.cold, s.typo)
}

fn conditional_decls_semantically_equal(a: &StyleRef<'_>, b: &StyleRef<'_>) -> bool {
    let da = a.decls();
    let db = b.decls();
    let ca = a.chains();
    let cb = b.chains();

    let mut groups: Vec<(VariantKey, SelectorChain)> = Vec::new();
    for (decls, chains) in [(da, ca), (db, cb)] {
        for d in decls {
            if d.is_conditional() && !d.is_theme_var() {
                let ch = if d.chain_idx == 0 {
                    SelectorChain::EMPTY
                } else {
                    chains
                        .get((d.chain_idx - 1) as usize)
                        .copied()
                        .unwrap_or(SelectorChain::EMPTY)
                };
                let pair = (d.key, ch);
                if !groups.contains(&pair) {
                    groups.push(pair);
                }
            }
        }
    }
    for (key, chain) in groups {
        let mut sa_ltr = IssStyle::EMPTY;
        let mut sb_ltr = IssStyle::EMPTY;
        let mut any_logical = false;
        for d in da {
            if d.is_conditional() && !d.is_theme_var() && d.key == key {
                let ch = if d.chain_idx == 0 {
                    SelectorChain::EMPTY
                } else {
                    ca.get((d.chain_idx - 1) as usize)
                        .copied()
                        .unwrap_or(SelectorChain::EMPTY)
                };
                if ch == chain {
                    if d.op.is_logical() {
                        any_logical = true;
                    }
                    sa_ltr.apply_op_dir(d.op, IssDirection::Ltr);
                }
            }
        }
        for d in db {
            if d.is_conditional() && !d.is_theme_var() && d.key == key {
                let ch = if d.chain_idx == 0 {
                    SelectorChain::EMPTY
                } else {
                    cb.get((d.chain_idx - 1) as usize)
                        .copied()
                        .unwrap_or(SelectorChain::EMPTY)
                };
                if ch == chain {
                    if d.op.is_logical() {
                        any_logical = true;
                    }
                    sb_ltr.apply_op_dir(d.op, IssDirection::Ltr);
                }
            }
        }
        if sa_ltr.hot != sb_ltr.hot || sa_ltr.cold != sb_ltr.cold || sa_ltr.typo != sb_ltr.typo {
            return false;
        }
        if any_logical {
            let mut sa_rtl = IssStyle::EMPTY;
            let mut sb_rtl = IssStyle::EMPTY;
            for d in da {
                if d.is_conditional() && !d.is_theme_var() && d.key == key {
                    let ch = if d.chain_idx == 0 {
                        SelectorChain::EMPTY
                    } else {
                        ca.get((d.chain_idx - 1) as usize)
                            .copied()
                            .unwrap_or(SelectorChain::EMPTY)
                    };
                    if ch == chain {
                        sa_rtl.apply_op_dir(d.op, IssDirection::Rtl);
                    }
                }
            }
            for d in db {
                if d.is_conditional() && !d.is_theme_var() && d.key == key {
                    let ch = if d.chain_idx == 0 {
                        SelectorChain::EMPTY
                    } else {
                        cb.get((d.chain_idx - 1) as usize)
                            .copied()
                            .unwrap_or(SelectorChain::EMPTY)
                    };
                    if ch == chain {
                        sb_rtl.apply_op_dir(d.op, IssDirection::Rtl);
                    }
                }
            }
            if sa_rtl.hot != sb_rtl.hot || sa_rtl.cold != sb_rtl.cold || sa_rtl.typo != sb_rtl.typo
            {
                return false;
            }
        }
    }
    true
}

fn theme_bindings_semantically_equal(a: &[ThemeVarBinding], b: &[ThemeVarBinding]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    if a == b {
        return true;
    }
    let mut keys: Vec<(VariantKey, SelectorChain, ThemeVarTarget)> = Vec::with_capacity(a.len());
    for x in a {
        let k = (x.key, x.chain, x.target);
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    for (key, chain, target) in keys {
        let mut ia = a
            .iter()
            .filter(|x| x.key == key && x.chain == chain && x.target == target);
        let mut ib = b
            .iter()
            .filter(|x| x.key == key && x.chain == chain && x.target == target);
        loop {
            match (ia.next(), ib.next()) {
                (Some(x), Some(y)) if x == y => {}
                (None, None) => break,
                _ => return false,
            }
        }
    }
    true
}

fn styles_semantically_equal(a: &StyleRef<'_>, b: &StyleRef<'_>) -> bool {
    if !snapshots_equal(a, b) {
        return false;
    }
    if a.selector_markers() != b.selector_markers() {
        return false;
    }
    if a.rtl_flipped() != b.rtl_flipped() {
        return false;
    }
    let da = a.decls();
    let db = b.decls();
    // If either has unflipped logical base decls, ensure RTL base evaluation matches too.
    if !a.rtl_flipped()
        && (da.iter().any(|d| d.is_base() && !d.is_theme_var() && d.op.is_logical())
            || db.iter().any(|d| d.is_base() && !d.is_theme_var() && d.op.is_logical()))
    {
        let ra = replay_base_subset(da, false, IssDirection::Rtl);
        let rb = replay_base_subset(db, false, IssDirection::Rtl);
        if ra != rb {
            return false;
        }
    }
    // If either has base `!important` decls, ensure base `!important` effects match.
    if da.iter().any(|d| d.is_base() && !d.is_theme_var() && d.is_important())
        || db.iter().any(|d| d.is_base() && !d.is_theme_var() && d.is_important())
    {
        let ia = replay_base_subset(da, true, IssDirection::Ltr);
        let ib = replay_base_subset(db, true, IssDirection::Ltr);
        if ia != ib {
            return false;
        }
    }
    if a.has_theme_tokens() || b.has_theme_tokens() {
        let ta = a.theme_bindings();
        let tb = b.theme_bindings();
        if !theme_bindings_semantically_equal(&ta, &tb) {
            return false;
        }
    }
    conditional_decls_semantically_equal(a, b)
}

impl PartialEq for IssStyle {
    fn eq(&self, other: &Self) -> bool {
        styles_semantically_equal(&self.as_style_ref(), &other.as_style_ref())
    }
}

impl PartialEq for TwStyle {
    fn eq(&self, other: &Self) -> bool {
        if core::ptr::eq(self.0, other.0) {
            return true;
        }
        styles_semantically_equal(&self.as_style_ref(), &other.as_style_ref())
    }
}

impl PartialEq<IssStyle> for TwStyle {
    fn eq(&self, other: &IssStyle) -> bool {
        styles_semantically_equal(&self.as_style_ref(), &other.as_style_ref())
    }
}

impl PartialEq<TwStyle> for IssStyle {
    fn eq(&self, other: &TwStyle) -> bool {
        other == self
    }
}

impl<'a> PartialEq<IssStyle> for StyleRef<'a> {
    fn eq(&self, other: &IssStyle) -> bool {
        styles_semantically_equal(self, &other.as_style_ref())
    }
}

impl<'a> PartialEq<TwStyle> for StyleRef<'a> {
    fn eq(&self, other: &TwStyle) -> bool {
        styles_semantically_equal(self, &other.as_style_ref())
    }
}

impl<'a, 'b> PartialEq<StyleRef<'b>> for StyleRef<'a> {
    fn eq(&self, other: &StyleRef<'b>) -> bool {
        styles_semantically_equal(self, other)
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
    pub fn has_any_cold(&self) -> bool {
        match self {
            Self::Static(c) => !matches!(c.cold, StaticCold::None),
            Self::Borrowed(s) => !matches!(s.cold, ColdStorage::None),
            Self::Owned(s) => !matches!(s.cold, ColdStorage::None),
        }
    }

    #[inline]
    pub fn has_any_typo(&self) -> bool {
        match self {
            Self::Static(c) => !matches!(c.typo, StaticTypo::None),
            Self::Borrowed(s) => !matches!(s.typo, ColdTypoStorage::None),
            Self::Owned(s) => !matches!(s.typo, ColdTypoStorage::None),
        }
    }

    #[inline]
    pub fn has_unbacked_snapshot(&self) -> bool {
        match self {
            Self::Static(_) => false,
            Self::Borrowed(s) => s.decls.has_unbacked_snapshot(),
            Self::Owned(s) => s.decls.has_unbacked_snapshot(),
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
    pub fn decls(&self) -> &[Decl] {
        match self {
            Self::Static(c) => c.decls,
            Self::Borrowed(s) => s.decls.decls(),
            Self::Owned(s) => s.decls.decls(),
        }
    }

    #[inline]
    pub fn non_pseudo_decls(&self) -> &[Decl] {
        match self {
            Self::Static(c) => match c.ext {
                Some(ext) => {
                    let end = (ext.last_non_pseudo as usize).min(c.decls.len());
                    &c.decls[..end]
                }
                None => c.decls,
            },
            Self::Borrowed(s) => s.decls.non_pseudo_decls(),
            Self::Owned(s) => s.decls.non_pseudo_decls(),
        }
    }

    #[inline]
    pub fn pseudo_decls(&self) -> &[Decl] {
        match self {
            Self::Static(c) => match c.ext {
                Some(ext) => {
                    let start = (ext.first_pseudo as usize).min(c.decls.len());
                    &c.decls[start..]
                }
                None => &[],
            },
            Self::Borrowed(s) => s.decls.pseudo_decls(),
            Self::Owned(s) => s.decls.pseudo_decls(),
        }
    }

    #[inline]
    pub fn chains(&self) -> &[SelectorChain] {
        match self {
            Self::Static(c) => match c.ext {
                Some(ext) => ext.chains,
                None => &[],
            },
            Self::Borrowed(s) => s.decls.chains(),
            Self::Owned(s) => s.decls.chains(),
        }
    }

    #[inline]
    pub fn theme_vars(&self) -> &[ThemeVarPayload] {
        match self {
            Self::Static(c) => match c.ext {
                Some(ext) => ext.theme_vars,
                None => &[],
            },
            Self::Borrowed(s) => s.decls.theme_vars(),
            Self::Owned(s) => s.decls.theme_vars(),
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
    pub fn rtl_flipped(&self) -> bool {
        match self {
            Self::Static(_) => false,
            Self::Borrowed(s) => s.decls.resolved_rtl(),
            Self::Owned(s) => s.decls.resolved_rtl(),
        }
    }

    #[inline]
    pub fn variant_key_union(&self) -> u16 {
        match self {
            Self::Static(c) => c.variant_key_union,
            Self::Borrowed(s) => s.decls.variant_key_union(),
            Self::Owned(s) => s.decls.variant_key_union(),
        }
    }

    #[inline]
    pub fn decl_flags(&self) -> u8 {
        match self {
            Self::Static(c) => c.decl_flags,
            Self::Borrowed(s) => s.decls.decl_flags(),
            Self::Owned(s) => s.decls.decl_flags(),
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

    /// Zero-alloc O(1) check for whether this style contains any non-base conditional decls
    /// (responsive, dark, state, extended selector, or pseudo).
    #[inline]
    pub fn has_conditional_decls(&self) -> bool {
        self.has_selector_chains() || (self.variant_key_union() & !VariantKey::IMPORTANT.0) != 0
    }

    /// Zero-alloc check for whether this style contains any interactive state decls (`hover:`,
    /// `focus:`, `focus-visible:`, `active:`, `disabled:`) without extended selector chains.
    #[inline]
    pub fn has_state_variants(&self) -> bool {
        if (self.variant_key_union() & VariantKey::STATE_MASK) == 0 {
            return false;
        }
        if !self.has_selector_chains() {
            return true;
        }
        self.decls()
            .iter()
            .any(|d| d.chain_idx == 0 && d.key.has_states())
    }

    /// Zero-alloc check for whether this style contains any standard (non-chain) non-base decls.
    #[inline]
    pub fn has_standard_variants(&self) -> bool {
        if self.variant_key_union() == 0 {
            return false;
        }
        self.decls()
            .iter()
            .any(|d| d.chain_idx == 0 && d.theme_idx == 0 && d.key != VariantKey::BASE)
    }

    /// Compatibility accessor returning standard conditional variants (plus base `!important`)
    /// reconstructed from the unified `Decl` stream. Prefer `decls()` on hot paths.
    pub fn variants(&self) -> Vec<VariantEntry> {
        self.decls()
            .iter()
            .filter(|d| d.chain_idx == 0 && d.theme_idx == 0 && d.key != VariantKey::BASE)
            .map(|d| VariantEntry {
                key: d.key,
                op: d.op,
            })
            .collect()
    }

    /// Compatibility accessor returning extended selector variants reconstructed from `decls`.
    /// Prefer `decls()` + `chains()` on hot paths.
    pub fn extended_variants(&self) -> Vec<ExtendedVariantEntry> {
        let chains = self.chains();
        self.decls()
            .iter()
            .filter(|d| d.chain_idx != 0 && d.theme_idx == 0)
            .filter_map(|d| {
                let chain = *chains.get((d.chain_idx - 1) as usize)?;
                Some(ExtendedVariantEntry {
                    key: d.key,
                    chain,
                    op: d.op,
                })
            })
            .collect()
    }

    #[inline]
    pub fn selector_markers(&self) -> &SelectorMarkers {
        match self {
            Self::Static(c) => match c.ext {
                Some(ext) => &ext.markers,
                None => &SelectorMarkers::EMPTY,
            },
            Self::Borrowed(s) => s.decls.markers(),
            Self::Owned(s) => s.decls.markers(),
        }
    }

    #[inline]
    pub fn has_selector_features(&self) -> bool {
        self.has_selector_chains()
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
        if !self.has_selector_chains()
            || !self.features().contains(FeatureFlags::HAS_SELECTOR_STATE)
        {
            return false;
        }
        let chains = self.chains();
        self.decls().iter().any(|d| {
            d.chain_idx != 0
                && chains
                    .get((d.chain_idx - 1) as usize)
                    .is_some_and(SelectorChain::contains_container_query)
        })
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
        decls: DeclStorage::None,
    };

    #[inline]
    pub const fn as_style_ref(&self) -> StyleRef<'_> {
        StyleRef::Borrowed(self)
    }

    #[inline]
    pub fn decls(&self) -> &[Decl] {
        self.decls.decls()
    }

    #[inline]
    pub fn chains(&self) -> &[SelectorChain] {
        self.decls.chains()
    }

    #[inline]
    pub fn theme_vars(&self) -> &[ThemeVarPayload] {
        self.decls.theme_vars()
    }

    pub fn variants(&self) -> Vec<VariantEntry> {
        self.as_style_ref().variants()
    }

    pub fn extended_variants(&self) -> Vec<ExtendedVariantEntry> {
        self.as_style_ref().extended_variants()
    }

    #[inline]
    pub fn selector_markers(&self) -> &SelectorMarkers {
        self.decls.markers()
    }

    #[inline]
    pub fn has_selector_features(&self) -> bool {
        self.decls.has_selector_decls() || !self.decls.markers().is_empty()
    }

    #[inline]
    pub fn variant_key_union(&self) -> u16 {
        self.decls.variant_key_union()
    }

    #[inline]
    pub fn decl_flags(&self) -> u8 {
        self.decls.decl_flags()
    }

    #[inline]
    pub fn has_selector_chains(&self) -> bool {
        self.decls.has_selector_chains()
    }

    #[inline]
    pub fn has_has_selector(&self) -> bool {
        self.decls.has_has_selector()
    }

    #[inline]
    pub fn has_has_attr_selector(&self) -> bool {
        self.decls.has_has_attr_selector()
    }

    #[inline]
    pub fn has_descendant_combinator(&self) -> bool {
        self.decls.has_descendant_combinator()
    }

    #[inline]
    pub fn has_direct_child_combinator(&self) -> bool {
        self.decls.has_direct_child_combinator()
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
        if self.decls.is_static_pseudo_or_markers() {
            if !self.decls.pseudo_decls().is_empty() {
                f = f.union(FeatureFlags::HAS_PSEUDO_ELEMENT);
            }
            if !self.decls.markers().is_empty() {
                f = f.union(FeatureFlags::HAS_SELECTOR_STATE);
            }
        } else {
            let chains = self.decls.chains();
            let themes = self.decls.theme_vars();
            for d in self.decls.decls() {
                if d.theme_idx != 0 {
                    f = f.union(FeatureFlags::HAS_THEME_TOKENS);
                    if let Some(payload) = themes.get((d.theme_idx - 1) as usize) {
                        if payload.is_logical() {
                            f = f.union(FeatureFlags::HAS_LOGICAL_PROPS);
                        }
                        if matches!(
                            payload.target,
                            ThemeVarTarget::BorderWidthLogical
                                | ThemeVarTarget::BorderSideColor
                                | ThemeVarTarget::BorderSideColorLogical
                        ) || (payload.target == ThemeVarTarget::BorderWidth
                            && payload.mask != 0b1111)
                        {
                            f = f.union(FeatureFlags::HAS_PER_SIDE_BORDER);
                        }
                    }
                } else {
                    if d.op.is_logical() {
                        f = f.union(FeatureFlags::HAS_LOGICAL_PROPS);
                    }
                    if matches!(
                        d.op,
                        StyleOp::BorderWidthLogical { .. }
                            | StyleOp::BorderSideColor { .. }
                            | StyleOp::BorderSideColorLogical { .. }
                            | StyleOp::BorderSideColorKeyword { .. }
                            | StyleOp::BorderSideColorKeywordLogical { .. }
                    ) || matches!(d.op, StyleOp::BorderWidth { mask, .. } if mask != 0b1111)
                    {
                        f = f.union(FeatureFlags::HAS_PER_SIDE_BORDER);
                    }
                }
                if d.key.has_dark() {
                    f = f.union(FeatureFlags::HAS_DARK_VARIANT);
                }
                if d.chain_idx != 0 {
                    f = f.union(FeatureFlags::HAS_SELECTOR_STATE);
                    if let Some(ch) = chains.get((d.chain_idx - 1) as usize) {
                        if ch.contains_pseudo() {
                            f = f.union(FeatureFlags::HAS_PSEUDO_ELEMENT);
                        }
                        if ch.contains_self_dark() {
                            f = f.union(FeatureFlags::HAS_DARK_VARIANT);
                        }
                    }
                }
            }
            if !self.decls.markers().is_empty() {
                f = f.union(FeatureFlags::HAS_SELECTOR_STATE);
            }
        }
        if self
            .cold
            .as_ref()
            .is_some_and(|c| c.container_type_override() == ContainerType::InlineSize)
        {
            f = f.union(FeatureFlags::HAS_SELECTOR_STATE);
        }
        self.hot.features = f;
    }
}
