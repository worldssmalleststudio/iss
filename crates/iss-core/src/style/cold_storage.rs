//! Combined [`ColdFull`] bundle, [`StaticCold`], [`ColdStorage`], and compile-time feature flag calculation.

use super::{
    AlignItems, BgClip, BoxSizing, ColdBackground, ColdBorderOutline, ColdEffects, ColdFilters,
    ColdGrid, ColdInteractivity, ColdLayout, ColdMotionSvg, ColdTransforms, ColdTypography,
    FeatureFlags, HotStyle, Isolation, IssLength, JustifyContent, JustifyItems, Overflow, Position,
    ShadowPreset, TextAlign, Visibility, WhiteSpace,
};

/// Presence bitmask wrapper on [`ColdFull`] whose `PartialEq` always returns `true` so
/// [`ColdFull`] derives `PartialEq` automatically over its 9 semantic cold slabs.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, Eq, Default)]
pub struct ColdPresentMask(pub u16);

impl ColdPresentMask {
    #[inline]
    pub const fn has(self, mask: u16) -> bool {
        (self.0 & mask) != 0
    }
}

impl PartialEq for ColdPresentMask {
    #[inline]
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl core::ops::BitOrAssign<u16> for ColdPresentMask {
    #[inline]
    fn bitor_assign(&mut self, rhs: u16) {
        self.0 |= rhs;
    }
}

/// Combined cold bundle allocated only when a widget combines multiple cold families
/// (e.g. cold layout + grid + gradient background + custom border/outline + effects + filters + transforms + motion/svg).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColdFull {
    /// Bitmask of populated sub-structs (`LAYOUT..=INTERACTIVITY`) so `*_ref()` and
    /// `recompute_features()` skip untouched cold families in O(1).
    pub present: ColdPresentMask,
    pub layout: ColdLayout,
    pub grid: ColdGrid,
    pub bg: ColdBackground,
    pub border: ColdBorderOutline,
    pub effects: ColdEffects,
    pub filters: ColdFilters,
    pub transforms: ColdTransforms,
    pub motion: ColdMotionSvg,
    pub interactivity: ColdInteractivity,
}

impl Default for ColdFull {
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl ColdFull {
    pub const LAYOUT: u16 = 1 << 0;
    pub const GRID: u16 = 1 << 1;
    pub const BG: u16 = 1 << 2;
    pub const BORDER: u16 = 1 << 3;
    pub const EFFECTS: u16 = 1 << 4;
    pub const FILTERS: u16 = 1 << 5;
    pub const TRANSFORMS: u16 = 1 << 6;
    pub const MOTION: u16 = 1 << 7;
    pub const INTERACTIVITY: u16 = 1 << 8;

    pub const EMPTY: Self = Self {
        present: ColdPresentMask(0),
        layout: ColdLayout::EMPTY,
        grid: ColdGrid::EMPTY,
        bg: ColdBackground::EMPTY,
        border: ColdBorderOutline::EMPTY,
        effects: ColdEffects::EMPTY,
        filters: ColdFilters::EMPTY,
        transforms: ColdTransforms::EMPTY,
        motion: ColdMotionSvg::EMPTY,
        interactivity: ColdInteractivity::EMPTY,
    };
}

/// Static `.rodata` cold handle stored inside [`super::CompiledStyle`] (`Copy`, `const`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StaticCold {
    None,
    Layout(&'static ColdLayout),
    Grid(&'static ColdGrid),
    Bg(&'static ColdBackground),
    Border(&'static ColdBorderOutline),
    Effects(&'static ColdEffects),
    Filters(&'static ColdFilters),
    Transforms(&'static ColdTransforms),
    Motion(&'static ColdMotionSvg),
    Interactivity(&'static ColdInteractivity),
    Full(&'static ColdFull),
}

impl StaticCold {
    #[inline]
    pub const fn layout(self) -> Option<&'static ColdLayout> {
        match self {
            Self::Layout(l) => Some(l),
            Self::Full(f) if f.present.has(ColdFull::LAYOUT) => Some(&f.layout),
            _ => None,
        }
    }

    #[inline]
    pub const fn grid(self) -> Option<&'static ColdGrid> {
        match self {
            Self::Grid(g) => Some(g),
            Self::Full(f) if f.present.has(ColdFull::GRID) => Some(&f.grid),
            _ => None,
        }
    }

    #[inline]
    pub const fn bg(self) -> Option<&'static ColdBackground> {
        match self {
            Self::Bg(b) => Some(b),
            Self::Full(f) if f.present.has(ColdFull::BG) => Some(&f.bg),
            _ => None,
        }
    }

    #[inline]
    pub const fn border(self) -> Option<&'static ColdBorderOutline> {
        match self {
            Self::Border(bo) => Some(bo),
            Self::Full(f) if f.present.has(ColdFull::BORDER) => Some(&f.border),
            _ => None,
        }
    }

    #[inline]
    pub const fn effects(self) -> Option<&'static ColdEffects> {
        match self {
            Self::Effects(e) => Some(e),
            Self::Full(f) if f.present.has(ColdFull::EFFECTS) => Some(&f.effects),
            _ => None,
        }
    }

    #[inline]
    pub const fn filters(self) -> Option<&'static ColdFilters> {
        match self {
            Self::Filters(fi) => Some(fi),
            Self::Full(f) if f.present.has(ColdFull::FILTERS) => Some(&f.filters),
            _ => None,
        }
    }

    #[inline]
    pub const fn transforms(self) -> Option<&'static ColdTransforms> {
        match self {
            Self::Transforms(tr) => Some(tr),
            Self::Full(f) if f.present.has(ColdFull::TRANSFORMS) => Some(&f.transforms),
            _ => None,
        }
    }

    #[inline]
    pub const fn motion(self) -> Option<&'static ColdMotionSvg> {
        match self {
            Self::Motion(m) => Some(m),
            Self::Full(f) if f.present.has(ColdFull::MOTION) => Some(&f.motion),
            _ => None,
        }
    }

    #[inline]
    pub const fn interactivity(self) -> Option<&'static ColdInteractivity> {
        match self {
            Self::Interactivity(ia) => Some(ia),
            Self::Full(f) if f.present.has(ColdFull::INTERACTIVITY) => Some(&f.interactivity),
            _ => None,
        }
    }
}

/// Computes the exact [`FeatureFlags`] bitmask for a `(HotStyle, Option<&ColdLayout>, Option<&ColdTypography>)` triple.
pub const fn compute_features(
    hot: &HotStyle,
    cold: Option<&ColdLayout>,
    typo: Option<&ColdTypography>,
) -> FeatureFlags {
    compute_features_all(hot, cold, None, None, None, None, None, None, None, None, typo)
}

/// Computes the exact [`FeatureFlags`] bitmask across hot, cold layout, cold background,
/// cold border/outline, cold effects, and cold typography storage.
pub const fn compute_features_full(
    hot: &HotStyle,
    cold: Option<&ColdLayout>,
    bg: Option<&ColdBackground>,
    border: Option<&ColdBorderOutline>,
    effects: Option<&ColdEffects>,
    typo: Option<&ColdTypography>,
) -> FeatureFlags {
    compute_features_all(hot, cold, None, bg, border, effects, None, None, None, None, typo)
}

/// Fast inline [`FeatureFlags`] calculation when only `HotStyle` + optional `ColdLayout` are active
/// (no grid/bg/border/effects/filters/transforms/motion/interactivity/typo cold storage).
#[inline]
pub const fn compute_features_hot_layout(hot: &HotStyle, cold: Option<&ColdLayout>) -> FeatureFlags {
    let mut bits: u32 = 0;

    if hot.has_margin() || hot.flags.margin_auto_mask() != 0 {
        bits |= FeatureFlags::HAS_MARGIN.0;
    }
    if hot.is_clipped() || hot.is_scrollable() {
        bits |= FeatureFlags::HAS_CLIP_OR_SCROLL.0;
        if hot.has_border_radius() {
            bits |= FeatureFlags::HAS_CONCENTRIC_RADIUS_CLIP.0;
        }
    }
    if hot.has_any_border_width_set() && hot.uniform_border_width().is_none() {
        bits |= FeatureFlags::HAS_PER_SIDE_BORDER.0;
    }

    let hot_sized = matches!(
        hot.width,
        Some(IssLength::Fraction(_, _) | IssLength::Percent(_) | IssLength::CalcLinear(_, _))
    ) || matches!(
        hot.height,
        Some(IssLength::Fraction(_, _) | IssLength::Percent(_) | IssLength::CalcLinear(_, _))
    );

    if let Some(c) = cold {
        if hot_sized
            || c.aspect_ratio.is_some()
            || c.min_width.is_some()
            || c.min_height.is_some()
            || c.max_height.is_some()
            || matches!(c.box_sizing(), Some(BoxSizing::Content))
            || matches!(
                c.max_width,
                Some(
                    IssLength::Full
                        | IssLength::Fraction(_, _)
                        | IssLength::Percent(_)
                        | IssLength::CalcLinear(_, _)
                )
            )
        {
            bits |= FeatureFlags::HAS_ASPECT_OR_SIZED.0;
        }
        if c.ring_width.is_some() && c.ring_width.unwrap_or(0.0) > 0.0 {
            bits |= FeatureFlags::HAS_RING.0;
        }
        if c.space_x.is_some()
            || c.space_y.is_some()
            || c.space_x_reverse()
            || c.space_y_reverse()
        {
            bits |= FeatureFlags::HAS_SPACE_BETWEEN.0;
        }
        if matches!(c.visibility(), Some(Visibility::Hidden | Visibility::Collapse)) {
            bits |= FeatureFlags::HAS_VISIBILITY_OR_HIDDEN.0;
        }
        if matches!(c.isolation(), Some(Isolation::Isolate)) {
            bits |= FeatureFlags::HAS_ISOLATION.0;
        }
        if c.float().is_some() || c.clear().is_some() {
            bits |= FeatureFlags::HAS_FLOAT_OR_CLEAR.0;
        }
        if c.break_before().is_some()
            || c.break_after().is_some()
            || c.break_inside().is_some()
            || hot.margin[2].unwrap_or(0.0) > 0.0
        {
            bits |= FeatureFlags::HAS_BREAK_META.0;
        }
        if c.flex_basis.is_some()
            || c.flex_grow.is_some()
            || c.flex_shrink.is_some()
            || c.order().is_some()
            || c.min_width.is_some()
            || c.min_height.is_some()
            || c.max_height.is_some()
            || hot.flags.align_self().is_some()
            || hot.flags.justify_self().is_some()
        {
            bits |= FeatureFlags::HAS_FLEX_GRID_META.0;
        }
        if matches!(c.float(), Some(super::Float::Start | super::Float::End))
            || matches!(c.clear(), Some(super::Clear::Start | super::Clear::End))
            || matches!(
                hot.flags.text_align(),
                Some(TextAlign::Start | TextAlign::End)
            )
        {
            bits |= FeatureFlags::HAS_LOGICAL_PROPS.0;
        }
    } else {
        if hot_sized {
            bits |= FeatureFlags::HAS_ASPECT_OR_SIZED.0;
        }
        if hot.margin[2].unwrap_or(0.0) > 0.0 {
            bits |= FeatureFlags::HAS_BREAK_META.0;
        }
        if hot.flags.align_self().is_some() || hot.flags.justify_self().is_some() {
            bits |= FeatureFlags::HAS_FLEX_GRID_META.0;
        }
        if matches!(
            hot.flags.text_align(),
            Some(TextAlign::Start | TextAlign::End)
        ) {
            bits |= FeatureFlags::HAS_LOGICAL_PROPS.0;
        }
    }

    if hot.is_hidden() {
        bits |= FeatureFlags::HAS_VISIBILITY_OR_HIDDEN.0;
    }

    let has_pos = match hot.flags.position() {
        Some(Position::Absolute | Position::Fixed | Position::Sticky) => true,
        Some(Position::Relative) => match cold {
            Some(c) => {
                c.pos_top.is_some()
                    || c.pos_right.is_some()
                    || c.pos_bottom.is_some()
                    || c.pos_left.is_some()
                    || c.z_index.is_some()
            }
            None => false,
        },
        _ => false,
    };
    if has_pos {
        bits |= FeatureFlags::HAS_POSITION.0;
    }

    if matches!(hot.flags.overflow_x(), Some(Overflow::Visible))
        || matches!(hot.flags.overflow_y(), Some(Overflow::Visible))
    {
        bits |= FeatureFlags::HAS_OVERFLOW_VISIBLE.0;
    }

    if matches!(
        hot.flags.justify_content(),
        Some(
            JustifyContent::Center
                | JustifyContent::End
                | JustifyContent::Around
                | JustifyContent::Evenly
        )
    ) || matches!(
        hot.flags.align_items(),
        Some(AlignItems::Center | AlignItems::End)
    ) || matches!(
        hot.flags.justify_items(),
        Some(JustifyItems::Center | JustifyItems::End)
    ) {
        bits |= FeatureFlags::HAS_ALIGN_SNAP.0;
    }

    if matches!(
        hot.flags.white_space(),
        Some(
            WhiteSpace::Normal
                | WhiteSpace::Pre
                | WhiteSpace::PreLine
                | WhiteSpace::PreWrap
                | WhiteSpace::BreakSpaces
        )
    ) || matches!(hot.flags.text_align(), Some(TextAlign::Justify))
        || hot.flags.content_value().is_some()
    {
        bits |= FeatureFlags::HAS_EXTENDED_TYPOGRAPHY.0;
    }

    if (hot.opacity.is_some() && hot.opacity.unwrap_or(1.0) < 0.999)
        || matches!(
            hot.flags.shadow(),
            Some(
                ShadowPreset::TwoXs
                    | ShadowPreset::Lg
                    | ShadowPreset::Xl
                    | ShadowPreset::TwoXl
                    | ShadowPreset::Custom
            )
        )
    {
        bits |= FeatureFlags::HAS_EFFECTS.0;
    }

    FeatureFlags(bits)
}

/// Computes the exact [`FeatureFlags`] bitmask across hot and ALL cold storage families
/// (layout, grid, background, border/outline, effects, filters, transforms, motion/svg, interactivity, and typography).
#[allow(clippy::too_many_arguments)]
pub const fn compute_features_all(
    hot: &HotStyle,
    cold: Option<&ColdLayout>,
    grid: Option<&ColdGrid>,
    bg: Option<&ColdBackground>,
    border: Option<&ColdBorderOutline>,
    effects: Option<&ColdEffects>,
    filters: Option<&ColdFilters>,
    transforms: Option<&ColdTransforms>,
    motion: Option<&ColdMotionSvg>,
    interactivity: Option<&ColdInteractivity>,
    typo: Option<&ColdTypography>,
) -> FeatureFlags {
    let mut bits: u32 = 0;

    if hot.has_margin() || hot.flags.margin_auto_mask() != 0 {
        bits |= FeatureFlags::HAS_MARGIN.0;
    }
    if hot.is_clipped() || hot.is_scrollable() {
        bits |= FeatureFlags::HAS_CLIP_OR_SCROLL.0;
        if hot.has_border_radius() {
            bits |= FeatureFlags::HAS_CONCENTRIC_RADIUS_CLIP.0;
        }
    }
    if hot.has_any_border_width_set() && hot.uniform_border_width().is_none() {
        bits |= FeatureFlags::HAS_PER_SIDE_BORDER.0;
    }

    let hot_sized = matches!(
        hot.width,
        Some(IssLength::Fraction(_, _) | IssLength::Percent(_) | IssLength::CalcLinear(_, _))
    ) || matches!(
        hot.height,
        Some(IssLength::Fraction(_, _) | IssLength::Percent(_) | IssLength::CalcLinear(_, _))
    );

    let cold_sized = match cold {
        Some(c) => {
            c.aspect_ratio.is_some()
                || c.min_width.is_some()
                || c.min_height.is_some()
                || c.max_height.is_some()
                || matches!(c.box_sizing(), Some(BoxSizing::Content))
                || matches!(
                    c.max_width,
                    Some(
                        IssLength::Full
                            | IssLength::Fraction(_, _)
                            | IssLength::Percent(_)
                            | IssLength::CalcLinear(_, _)
                    )
                )
        }
        None => false,
    };
    if hot_sized || cold_sized {
        bits |= FeatureFlags::HAS_ASPECT_OR_SIZED.0;
    }

    if let Some(c) = cold {
        if c.ring_width.is_some() && c.ring_width.unwrap_or(0.0) > 0.0 {
            bits |= FeatureFlags::HAS_RING.0;
        }
        if c.space_x.is_some()
            || c.space_y.is_some()
            || c.space_x_reverse()
            || c.space_y_reverse()
        {
            bits |= FeatureFlags::HAS_SPACE_BETWEEN.0;
        }
        if matches!(c.visibility(), Some(Visibility::Hidden | Visibility::Collapse)) {
            bits |= FeatureFlags::HAS_VISIBILITY_OR_HIDDEN.0;
        }
        if matches!(c.isolation(), Some(Isolation::Isolate)) {
            bits |= FeatureFlags::HAS_ISOLATION.0;
        }
        if c.float().is_some() || c.clear().is_some() {
            bits |= FeatureFlags::HAS_FLOAT_OR_CLEAR.0;
        }
    }

    if hot.is_hidden() {
        bits |= FeatureFlags::HAS_VISIBILITY_OR_HIDDEN.0;
    }

    if let Some(t) = typo {
        if t.list_style_type.is_some()
            || t.list_style_position.is_some()
            || t.list_style_image.is_some()
        {
            bits |= FeatureFlags::HAS_LIST_STYLE.0;
        }
    }

    let cold_breaks = match cold {
        Some(c) => {
            c.break_before().is_some() || c.break_after().is_some() || c.break_inside().is_some()
        }
        None => false,
    };
    if cold_breaks || hot.margin[2].unwrap_or(0.0) > 0.0 {
        bits |= FeatureFlags::HAS_BREAK_META.0;
    }

    let cold_flex_grid = match cold {
        Some(c) => {
            c.flex_basis.is_some()
                || c.flex_grow.is_some()
                || c.flex_shrink.is_some()
                || c.order().is_some()
                || c.min_width.is_some()
                || c.min_height.is_some()
                || c.max_height.is_some()
        }
        None => false,
    };
    let grid_item_meta = match grid {
        Some(g) => {
            g.grid_col_start.is_some()
                || g.grid_col_end.is_some()
                || g.grid_row_start.is_some()
                || g.grid_row_end.is_some()
        }
        None => false,
    };
    let typo_flex_grid = match typo {
        Some(t) => t.vertical_align.is_some(),
        None => false,
    };
    if cold_flex_grid
        || grid_item_meta
        || typo_flex_grid
        || hot.flags.align_self().is_some()
        || hot.flags.justify_self().is_some()
    {
        bits |= FeatureFlags::HAS_FLEX_GRID_META.0;
    }

    let has_pos = match hot.flags.position() {
        Some(Position::Absolute | Position::Fixed | Position::Sticky) => true,
        Some(Position::Relative) => match cold {
            Some(c) => {
                c.pos_top.is_some()
                    || c.pos_right.is_some()
                    || c.pos_bottom.is_some()
                    || c.pos_left.is_some()
                    || c.z_index.is_some()
            }
            None => false,
        },
        _ => false,
    };
    if has_pos {
        bits |= FeatureFlags::HAS_POSITION.0;
    }

    if matches!(hot.flags.overflow_x(), Some(Overflow::Visible))
        || matches!(hot.flags.overflow_y(), Some(Overflow::Visible))
    {
        bits |= FeatureFlags::HAS_OVERFLOW_VISIBLE.0;
    }

    if matches!(
        hot.flags.justify_content(),
        Some(
            JustifyContent::Center
                | JustifyContent::End
                | JustifyContent::Around
                | JustifyContent::Evenly
        )
    ) || matches!(
        hot.flags.align_items(),
        Some(AlignItems::Center | AlignItems::End)
    ) || matches!(
        hot.flags.justify_items(),
        Some(JustifyItems::Center | JustifyItems::End)
    ) {
        bits |= FeatureFlags::HAS_ALIGN_SNAP.0;
    }

    let hot_ext_typo = matches!(
        hot.flags.white_space(),
        Some(
            WhiteSpace::Normal
                | WhiteSpace::Pre
                | WhiteSpace::PreLine
                | WhiteSpace::PreWrap
                | WhiteSpace::BreakSpaces
        )
    ) || matches!(hot.flags.text_align(), Some(TextAlign::Justify))
        || hot.flags.content_value().is_some();
    let cold_ext_typo = match typo {
        Some(t) => t.needs_extended_text(),
        None => false,
    };
    let bg_clip_text = matches!(bg, Some(b) if matches!(b.clip, Some(BgClip::Text)));
    let has_text_shadow = match effects {
        Some(e) => e.text_shadow().is_some(),
        None => false,
    };
    if hot_ext_typo || cold_ext_typo || bg_clip_text || has_text_shadow {
        bits |= FeatureFlags::HAS_EXTENDED_TYPOGRAPHY.0;
    }

    if let Some(b) = bg {
        if b.needs_bg_effects() {
            bits |= FeatureFlags::HAS_BG_EFFECTS.0;
        }
    }

    if let Some(bo) = border {
        if bo.needs_border_outline() {
            bits |= FeatureFlags::HAS_BORDER_OUTLINE.0;
        }
    }

    let hot_effects = (hot.opacity.is_some() && hot.opacity.unwrap_or(1.0) < 0.999)
        || matches!(
            hot.flags.shadow(),
            Some(
                ShadowPreset::TwoXs
                    | ShadowPreset::Lg
                    | ShadowPreset::Xl
                    | ShadowPreset::TwoXl
                    | ShadowPreset::Custom
            )
        );
    let cold_effects = match effects {
        Some(e) => e.needs_container_effects(),
        None => false,
    };
    if hot_effects || cold_effects {
        bits |= FeatureFlags::HAS_EFFECTS.0;
    }

    if let Some(fi) = filters {
        if fi.needs_container_filters() {
            bits |= FeatureFlags::HAS_FILTERS.0;
        }
    }

    if let Some(tr) = transforms {
        if tr.needs_container_transforms() {
            bits |= FeatureFlags::HAS_TRANSFORMS.0;
        }
    }

    if let Some(m) = motion {
        if m.has_active_animation() {
            bits |= FeatureFlags::HAS_ANIMATION.0;
        }
        if m.is_sr_only() {
            bits |= FeatureFlags::HAS_VISIBILITY_OR_HIDDEN.0;
        }
    }

    if let Some(ia) = interactivity {
        if ia.needs_container_interactivity() {
            bits |= FeatureFlags::HAS_INTERACTIVITY.0;
        }
    }

    let has_logical_hot = matches!(
        hot.flags.text_align(),
        Some(TextAlign::Start | TextAlign::End)
    );
    let has_logical_cold = match cold {
        Some(c) => {
            matches!(c.float(), Some(super::Float::Start | super::Float::End))
                || matches!(c.clear(), Some(super::Clear::Start | super::Clear::End))
        }
        None => false,
    };
    if has_logical_hot || has_logical_cold {
        bits |= FeatureFlags::HAS_LOGICAL_PROPS.0;
    }

    FeatureFlags(bits)
}

/// Zero-copy storage for out-of-line [`ColdLayout`], [`ColdGrid`], [`ColdBackground`], [`ColdBorderOutline`],
/// [`ColdEffects`], [`ColdFilters`], [`ColdTransforms`], [`ColdMotionSvg`], and [`ColdInteractivity`].
/// Single-pointer payload variants keep `size_of::<ColdStorage>() == 16 B` and `size_of::<IssStyle>() <= 192 B`.
#[derive(Debug, Clone, Default)]
pub enum ColdStorage {
    #[default]
    None,
    Static(&'static ColdLayout),
    StaticGrid(&'static ColdGrid),
    StaticBg(&'static ColdBackground),
    StaticBorder(&'static ColdBorderOutline),
    StaticEffects(&'static ColdEffects),
    StaticFilters(&'static ColdFilters),
    StaticTransforms(&'static ColdTransforms),
    StaticMotion(&'static ColdMotionSvg),
    StaticInteractivity(&'static ColdInteractivity),
    StaticFull(&'static ColdFull),
    Owned(Box<ColdLayout>),
    OwnedGrid(Box<ColdGrid>),
    OwnedBg(Box<ColdBackground>),
    OwnedBorder(Box<ColdBorderOutline>),
    OwnedEffects(Box<ColdEffects>),
    OwnedFilters(Box<ColdFilters>),
    OwnedTransforms(Box<ColdTransforms>),
    OwnedMotion(Box<ColdMotionSvg>),
    OwnedInteractivity(Box<ColdInteractivity>),
    OwnedFull(Box<ColdFull>),
}

impl ColdStorage {
    #[inline]
    pub fn as_ref(&self) -> Option<&ColdLayout> {
        match self {
            Self::Static(s) => Some(s),
            Self::Owned(b) => Some(b),
            Self::StaticFull(f) if f.present.has(ColdFull::LAYOUT) => Some(&f.layout),
            Self::OwnedFull(f) if f.present.has(ColdFull::LAYOUT) => Some(&f.layout),
            _ => None,
        }
    }

    #[inline]
    pub fn grid_ref(&self) -> Option<&ColdGrid> {
        match self {
            Self::StaticGrid(g) => Some(g),
            Self::OwnedGrid(g) => Some(g),
            Self::StaticFull(f) if f.present.has(ColdFull::GRID) => Some(&f.grid),
            Self::OwnedFull(f) if f.present.has(ColdFull::GRID) => Some(&f.grid),
            _ => None,
        }
    }

    #[inline]
    pub fn bg_ref(&self) -> Option<&ColdBackground> {
        match self {
            Self::StaticBg(b) => Some(b),
            Self::OwnedBg(b) => Some(b),
            Self::StaticFull(f) if f.present.has(ColdFull::BG) => Some(&f.bg),
            Self::OwnedFull(f) if f.present.has(ColdFull::BG) => Some(&f.bg),
            _ => None,
        }
    }

    #[inline]
    pub fn border_ref(&self) -> Option<&ColdBorderOutline> {
        match self {
            Self::StaticBorder(bo) => Some(bo),
            Self::OwnedBorder(bo) => Some(bo),
            Self::StaticFull(f) if f.present.has(ColdFull::BORDER) => Some(&f.border),
            Self::OwnedFull(f) if f.present.has(ColdFull::BORDER) => Some(&f.border),
            _ => None,
        }
    }

    #[inline]
    pub fn effects_ref(&self) -> Option<&ColdEffects> {
        match self {
            Self::StaticEffects(e) => Some(e),
            Self::OwnedEffects(e) => Some(e),
            Self::StaticFull(f) if f.present.has(ColdFull::EFFECTS) => Some(&f.effects),
            Self::OwnedFull(f) if f.present.has(ColdFull::EFFECTS) => Some(&f.effects),
            _ => None,
        }
    }

    #[inline]
    pub fn filters_ref(&self) -> Option<&ColdFilters> {
        match self {
            Self::StaticFilters(fi) => Some(fi),
            Self::OwnedFilters(fi) => Some(fi),
            Self::StaticFull(f) if f.present.has(ColdFull::FILTERS) => Some(&f.filters),
            Self::OwnedFull(f) if f.present.has(ColdFull::FILTERS) => Some(&f.filters),
            _ => None,
        }
    }

    #[inline]
    pub fn transforms_ref(&self) -> Option<&ColdTransforms> {
        match self {
            Self::StaticTransforms(tr) => Some(tr),
            Self::OwnedTransforms(tr) => Some(tr),
            Self::StaticFull(f) if f.present.has(ColdFull::TRANSFORMS) => Some(&f.transforms),
            Self::OwnedFull(f) if f.present.has(ColdFull::TRANSFORMS) => Some(&f.transforms),
            _ => None,
        }
    }

    #[inline]
    pub fn motion_ref(&self) -> Option<&ColdMotionSvg> {
        match self {
            Self::StaticMotion(m) => Some(m),
            Self::OwnedMotion(m) => Some(m),
            Self::StaticFull(f) if f.present.has(ColdFull::MOTION) => Some(&f.motion),
            Self::OwnedFull(f) if f.present.has(ColdFull::MOTION) => Some(&f.motion),
            _ => None,
        }
    }

    #[inline]
    pub fn interactivity_ref(&self) -> Option<&ColdInteractivity> {
        match self {
            Self::StaticInteractivity(ia) => Some(ia),
            Self::OwnedInteractivity(ia) => Some(ia),
            Self::StaticFull(f) if f.present.has(ColdFull::INTERACTIVITY) => {
                Some(&f.interactivity)
            }
            Self::OwnedFull(f) if f.present.has(ColdFull::INTERACTIVITY) => {
                Some(&f.interactivity)
            }
            _ => None,
        }
    }

    fn promote_to_full(&mut self, add_mask: u16) -> &mut ColdFull {
        if let Self::StaticFull(f) = *self {
            let mut boxed = Box::new(*f);
            boxed.present |= add_mask;
            *self = Self::OwnedFull(boxed);
            return match self {
                Self::OwnedFull(b) => b,
                _ => unreachable!(),
            };
        }
        let mut present = add_mask;
        let layout = match self.as_ref() {
            Some(v) => { present |= ColdFull::LAYOUT; *v }
            None => ColdLayout::EMPTY,
        };
        let grid = match self.grid_ref() {
            Some(v) => { present |= ColdFull::GRID; *v }
            None => ColdGrid::EMPTY,
        };
        let bg = match self.bg_ref() {
            Some(v) => { present |= ColdFull::BG; *v }
            None => ColdBackground::EMPTY,
        };
        let border = match self.border_ref() {
            Some(v) => { present |= ColdFull::BORDER; *v }
            None => ColdBorderOutline::EMPTY,
        };
        let effects = match self.effects_ref() {
            Some(v) => { present |= ColdFull::EFFECTS; *v }
            None => ColdEffects::EMPTY,
        };
        let filters = match self.filters_ref() {
            Some(v) => { present |= ColdFull::FILTERS; *v }
            None => ColdFilters::EMPTY,
        };
        let transforms = match self.transforms_ref() {
            Some(v) => { present |= ColdFull::TRANSFORMS; *v }
            None => ColdTransforms::EMPTY,
        };
        let motion = match self.motion_ref() {
            Some(v) => { present |= ColdFull::MOTION; *v }
            None => ColdMotionSvg::EMPTY,
        };
        let interactivity = match self.interactivity_ref() {
            Some(v) => { present |= ColdFull::INTERACTIVITY; *v }
            None => ColdInteractivity::EMPTY,
        };
        let full = ColdFull {
            present: ColdPresentMask(present),
            layout,
            grid,
            bg,
            border,
            effects,
            filters,
            transforms,
            motion,
            interactivity,
        };
        *self = Self::OwnedFull(Box::new(full));
        match self {
            Self::OwnedFull(f) => f,
            _ => unreachable!(),
        }
    }

    #[inline]
    pub fn make_mut(&mut self) -> &mut ColdLayout {
        match self {
            Self::None => {
                *self = Self::Owned(Box::new(ColdLayout::EMPTY));
                match self {
                    Self::Owned(b) => b,
                    _ => unreachable!(),
                }
            }
            Self::Static(s) => {
                let copy = **s;
                *self = Self::Owned(Box::new(copy));
                match self {
                    Self::Owned(b) => b,
                    _ => unreachable!(),
                }
            }
            Self::Owned(b) => b,
            Self::OwnedFull(f) => {
                f.present |= ColdFull::LAYOUT;
                &mut f.layout
            }
            _ => &mut self.promote_to_full(ColdFull::LAYOUT).layout,
        }
    }

    #[inline]
    pub fn make_mut_grid(&mut self) -> &mut ColdGrid {
        match self {
            Self::None => {
                *self = Self::OwnedGrid(Box::new(ColdGrid::EMPTY));
                match self {
                    Self::OwnedGrid(g) => g,
                    _ => unreachable!(),
                }
            }
            Self::StaticGrid(s) => {
                let copy = **s;
                *self = Self::OwnedGrid(Box::new(copy));
                match self {
                    Self::OwnedGrid(g) => g,
                    _ => unreachable!(),
                }
            }
            Self::OwnedGrid(g) => g,
            Self::OwnedFull(f) => {
                f.present |= ColdFull::GRID;
                &mut f.grid
            }
            _ => &mut self.promote_to_full(ColdFull::GRID).grid,
        }
    }

    #[inline]
    pub fn make_mut_bg(&mut self) -> &mut ColdBackground {
        match self {
            Self::None => {
                *self = Self::OwnedBg(Box::new(ColdBackground::EMPTY));
                match self {
                    Self::OwnedBg(b) => b,
                    _ => unreachable!(),
                }
            }
            Self::StaticBg(s) => {
                let copy = **s;
                *self = Self::OwnedBg(Box::new(copy));
                match self {
                    Self::OwnedBg(b) => b,
                    _ => unreachable!(),
                }
            }
            Self::OwnedBg(b) => b,
            Self::OwnedFull(f) => {
                f.present |= ColdFull::BG;
                &mut f.bg
            }
            _ => &mut self.promote_to_full(ColdFull::BG).bg,
        }
    }

    #[inline]
    pub fn make_mut_border(&mut self) -> &mut ColdBorderOutline {
        match self {
            Self::None => {
                *self = Self::OwnedBorder(Box::new(ColdBorderOutline::EMPTY));
                match self {
                    Self::OwnedBorder(b) => b,
                    _ => unreachable!(),
                }
            }
            Self::StaticBorder(s) => {
                let copy = **s;
                *self = Self::OwnedBorder(Box::new(copy));
                match self {
                    Self::OwnedBorder(b) => b,
                    _ => unreachable!(),
                }
            }
            Self::OwnedBorder(b) => b,
            Self::OwnedFull(f) => {
                f.present |= ColdFull::BORDER;
                &mut f.border
            }
            _ => &mut self.promote_to_full(ColdFull::BORDER).border,
        }
    }

    #[inline]
    pub fn make_mut_effects(&mut self) -> &mut ColdEffects {
        match self {
            Self::None => {
                *self = Self::OwnedEffects(Box::new(ColdEffects::EMPTY));
                match self {
                    Self::OwnedEffects(e) => e,
                    _ => unreachable!(),
                }
            }
            Self::StaticEffects(s) => {
                let copy = **s;
                *self = Self::OwnedEffects(Box::new(copy));
                match self {
                    Self::OwnedEffects(e) => e,
                    _ => unreachable!(),
                }
            }
            Self::OwnedEffects(e) => e,
            Self::OwnedFull(f) => {
                f.present |= ColdFull::EFFECTS;
                &mut f.effects
            }
            _ => &mut self.promote_to_full(ColdFull::EFFECTS).effects,
        }
    }

    #[inline]
    pub fn make_mut_filters(&mut self) -> &mut ColdFilters {
        match self {
            Self::None => {
                *self = Self::OwnedFilters(Box::new(ColdFilters::EMPTY));
                match self {
                    Self::OwnedFilters(fi) => fi,
                    _ => unreachable!(),
                }
            }
            Self::StaticFilters(s) => {
                let copy = **s;
                *self = Self::OwnedFilters(Box::new(copy));
                match self {
                    Self::OwnedFilters(fi) => fi,
                    _ => unreachable!(),
                }
            }
            Self::OwnedFilters(fi) => fi,
            Self::OwnedFull(f) => {
                f.present |= ColdFull::FILTERS;
                &mut f.filters
            }
            _ => &mut self.promote_to_full(ColdFull::FILTERS).filters,
        }
    }

    #[inline]
    pub fn make_mut_transforms(&mut self) -> &mut ColdTransforms {
        match self {
            Self::None => {
                *self = Self::OwnedTransforms(Box::new(ColdTransforms::EMPTY));
                match self {
                    Self::OwnedTransforms(tr) => tr,
                    _ => unreachable!(),
                }
            }
            Self::StaticTransforms(s) => {
                let copy = **s;
                *self = Self::OwnedTransforms(Box::new(copy));
                match self {
                    Self::OwnedTransforms(tr) => tr,
                    _ => unreachable!(),
                }
            }
            Self::OwnedTransforms(tr) => tr,
            Self::OwnedFull(f) => {
                f.present |= ColdFull::TRANSFORMS;
                &mut f.transforms
            }
            _ => &mut self.promote_to_full(ColdFull::TRANSFORMS).transforms,
        }
    }

    #[inline]
    pub fn make_mut_motion(&mut self) -> &mut ColdMotionSvg {
        match self {
            Self::None => {
                *self = Self::OwnedMotion(Box::new(ColdMotionSvg::EMPTY));
                match self {
                    Self::OwnedMotion(m) => m,
                    _ => unreachable!(),
                }
            }
            Self::StaticMotion(s) => {
                let copy = **s;
                *self = Self::OwnedMotion(Box::new(copy));
                match self {
                    Self::OwnedMotion(m) => m,
                    _ => unreachable!(),
                }
            }
            Self::OwnedMotion(m) => m,
            Self::OwnedFull(f) => {
                f.present |= ColdFull::MOTION;
                &mut f.motion
            }
            _ => &mut self.promote_to_full(ColdFull::MOTION).motion,
        }
    }

    #[inline]
    pub fn make_mut_interactivity(&mut self) -> &mut ColdInteractivity {
        match self {
            Self::None => {
                *self = Self::OwnedInteractivity(Box::new(ColdInteractivity::EMPTY));
                match self {
                    Self::OwnedInteractivity(ia) => ia,
                    _ => unreachable!(),
                }
            }
            Self::StaticInteractivity(s) => {
                let copy = **s;
                *self = Self::OwnedInteractivity(Box::new(copy));
                match self {
                    Self::OwnedInteractivity(ia) => ia,
                    _ => unreachable!(),
                }
            }
            Self::OwnedInteractivity(ia) => ia,
            Self::OwnedFull(f) => {
                f.present |= ColdFull::INTERACTIVITY;
                &mut f.interactivity
            }
            _ => &mut self.promote_to_full(ColdFull::INTERACTIVITY).interactivity,
        }
    }
}

/// Derived-`PartialEq` normalized view over all 9 cold slabs, shared by [`ColdStorage::eq`]
/// and `snapshots_equal`.
#[derive(PartialEq)]
pub(crate) struct ColdSlabRefs<'a> {
    pub(crate) layout: &'a ColdLayout,
    pub(crate) grid: &'a ColdGrid,
    pub(crate) bg: &'a ColdBackground,
    pub(crate) border: &'a ColdBorderOutline,
    pub(crate) effects: &'a ColdEffects,
    pub(crate) filters: &'a ColdFilters,
    pub(crate) transforms: &'a ColdTransforms,
    pub(crate) motion: &'a ColdMotionSvg,
    pub(crate) interactivity: &'a ColdInteractivity,
}

impl ColdStorage {
    /// Canonical normalized 9-slab view used for derived semantic equality.
    #[inline]
    pub(crate) fn normalized_slabs(&self) -> ColdSlabRefs<'_> {
        ColdSlabRefs {
            layout: self.as_ref().unwrap_or(&ColdLayout::EMPTY),
            grid: self.grid_ref().unwrap_or(&ColdGrid::EMPTY),
            bg: self.bg_ref().unwrap_or(&ColdBackground::EMPTY),
            border: self.border_ref().unwrap_or(&ColdBorderOutline::EMPTY),
            effects: self.effects_ref().unwrap_or(&ColdEffects::EMPTY),
            filters: self.filters_ref().unwrap_or(&ColdFilters::EMPTY),
            transforms: self.transforms_ref().unwrap_or(&ColdTransforms::EMPTY),
            motion: self.motion_ref().unwrap_or(&ColdMotionSvg::EMPTY),
            interactivity: self.interactivity_ref().unwrap_or(&ColdInteractivity::EMPTY),
        }
    }
}

impl PartialEq for ColdStorage {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.normalized_slabs() == other.normalized_slabs()
    }
}
