//! Strict Tailwind CSS v4 utility class parser emitting canonical [`OwnedStyleSpec`] directly
//! over the single [`crate::schema::define_css_properties!`] schema.
//!
//! Zero raw-string pass-through slots; every utility parses into a typed [`PropValue`].
//! Also supports strictly opt-in **ISS Desktop Extensions** (`glass-sheet-dark/light`,
//! `glass-sidebar`, `glass-pane-dark/light`, `glass-card-dark/light`, `glass-input-dark/light`)
//! calibrated for `wgpu` linear-sRGB compositing.

mod arbitrary_props;
mod cursor;
mod filters;
mod helpers;
mod interactivity;
mod keywords_layout;
mod keywords_visual;
pub(crate) mod layout;
mod motion;
mod selectors;
pub(crate) mod spec_ast;
mod theme_vars;
mod transforms;
mod typography;
mod visual;

pub use helpers::{parse_spacing_value, ParseError};

use std::sync::Arc;

use crate::color::IssColor;
use crate::schema::PropValue;
use crate::storage::OwnedStorage;
use crate::style::monoid::{canonicalize_intra_tw, RawTwRule};
use crate::style::spec::{
    DirMask, IntraTier, MediaFlags, OwnedStyleSpec, Predicate, SelectorAtom, SelectorMarkers,
    TokenRule,
};
use crate::style::{
    AlignContent, AlignItems, AlignSelf, AspectRatio, BgAttachment, BgBlendMode, BgClip,
    BgColorKeyword, BgCoord, BgOrigin, BgPositionPreset, BgRepeat, BgSizeDim, BgSizePreset,
    BorderColorKeyword, BorderStyle, BoxDecorationBreak, BoxSizing, BreakEdge, BreakInside,
    Breakpoint, Clear, Columns, CompactShadow, ContainerType, ContentValue, DecorationColor,
    Display, DropShadowPreset, FlexDirection, FlexWrap, Float, FontFamily, FontSmoothing,
    FontStretch, FontStyle, FontVariantNumeric, FontWeight, GradientDirection, GradientInterp,
    GridAutoFlow, GridLine, GridTrack, Hyphens, InsetShadowPreset, Isolation,
    IssLength, IssOffset, JustifyContent, JustifyItems, JustifySelf, LetterSpacing, LineClamp,
    LineHeight, ListStyleImage, ListStylePosition, ListStyleType, MaskClip, MaskComposite,
    MaskMode, MaskOrigin, MaskRepeat, MaskType, MediaPref, MixBlendMode, NodeStateFlags, ObjectFit,
    ObjectPosition, OutlineColor, OutlineStyle, Overflow, OverflowWrap, OverscrollBehavior,
    Position, PropertyOrder, RadialExtent, RadialShape, ShadowColor, ShadowPreset, SimpleState,
    TextAlign, TextColorKeyword, TextDecorationLine, TextDecorationStyle, TextDecorationThickness,
    TextOverflow, TextShadowPreset, TextTransform, TextUnderlineOffset, TextWrap, VerticalAlign,
    Visibility, WhiteSpace, WordBreak, ZIndex,
};
use crate::token::{TokenExpr, TokenRef};
use crate::values::GridTemplateSpec;
use crate::values::{
    BgGradientSlots, BgImageDecl, BoxShadowDecl, BoxShadowSlots, ClipPathSpec, ClipShapeSpec,
    ColorExpr, CompositorHint, ContainerNameSpec, DropShadowOp, FilterChainSpec, FilterDecl,
    FilterOp, FilterSlots, GradientKind, GradientStopSpec, LengthExpr, LinearDirection,
    MaskEdgeStopSpec, MaskGradientSlots, MaskImageDecl, OffsetExpr, RadialSizeSpec, RingDecl,
    TransformDecl, TransformSlots, ViaSlot,
};
use cursor::{ParseBudget, MAX_VARIANT_STEPS};
use helpers::split_variant_colon;
use selectors::ParsedExtendedVariant;
use spec_ast::*;

/// Canonical parser sink emitting typed [`PropValue<OwnedStorage>`] and [`TokenRule<OwnedStorage>`]
/// declarations directly into typed [`PropValue`] entries.
pub(crate) trait StyleSink {
    fn push_prop(&mut self, value: PropValue<OwnedStorage>, dir: DirMask, order: PropertyOrder);

    fn push_variant_prop(
        &mut self,
        predicate: Predicate<OwnedStorage>,
        value: PropValue<OwnedStorage>,
        dir: DirMask,
        order: PropertyOrder,
    );

    fn push_token(&mut self, token: TokenRef<OwnedStorage>, value: TokenExpr<OwnedStorage>);

    #[inline]
    fn push_base(&mut self, value: PropValue<OwnedStorage>) {
        let order = value.prop_id().meta().order;
        self.push_prop(value, DirMask::Both, order);
    }

    #[inline]
    fn push_base_order(&mut self, value: PropValue<OwnedStorage>, order: PropertyOrder) {
        self.push_prop(value, DirMask::Both, order);
    }

    #[inline]
    fn set_pad(&mut self, t: Option<f32>, r: Option<f32>, b: Option<f32>, l: Option<f32>) {
        let count = usize::from(t.is_some())
            + usize::from(r.is_some())
            + usize::from(b.is_some())
            + usize::from(l.is_some());
        let order = match count {
            4 => PropertyOrder::PADDING_ALL,
            2 => PropertyOrder::PADDING_AXIS,
            _ => PropertyOrder::PADDING_SIDE,
        };
        if let Some(v) = t {
            self.push_base_order(PropValue::PaddingTop(LengthExpr::Px(v)), order);
        }
        if let Some(v) = r {
            self.push_base_order(PropValue::PaddingRight(LengthExpr::Px(v)), order);
        }
        if let Some(v) = b {
            self.push_base_order(PropValue::PaddingBottom(LengthExpr::Px(v)), order);
        }
        if let Some(v) = l {
            self.push_base_order(PropValue::PaddingLeft(LengthExpr::Px(v)), order);
        }
    }

    #[inline]
    fn set_pad_logical(&mut self, start: Option<f32>, end: Option<f32>) {
        if let Some(v) = start {
            self.push_prop(
                PropValue::PaddingLeft(LengthExpr::Px(v)),
                DirMask::Ltr,
                PropertyOrder::PADDING_SIDE,
            );
            self.push_prop(
                PropValue::PaddingRight(LengthExpr::Px(v)),
                DirMask::Rtl,
                PropertyOrder::PADDING_SIDE,
            );
        }
        if let Some(v) = end {
            self.push_prop(
                PropValue::PaddingRight(LengthExpr::Px(v)),
                DirMask::Ltr,
                PropertyOrder::PADDING_SIDE,
            );
            self.push_prop(
                PropValue::PaddingLeft(LengthExpr::Px(v)),
                DirMask::Rtl,
                PropertyOrder::PADDING_SIDE,
            );
        }
    }

    #[inline]
    fn set_margin(
        &mut self,
        t: Option<f32>,
        r: Option<f32>,
        b: Option<f32>,
        l: Option<f32>,
        _clear_x_auto: bool,
    ) {
        let count = usize::from(t.is_some())
            + usize::from(r.is_some())
            + usize::from(b.is_some())
            + usize::from(l.is_some());
        let order = match count {
            4 => PropertyOrder::MARGIN_ALL,
            2 => PropertyOrder::MARGIN_AXIS,
            _ => PropertyOrder::MARGIN_SIDE,
        };
        if let Some(v) = t {
            self.push_base_order(
                PropValue::MarginTop(OffsetExpr::Length(LengthExpr::Px(v))),
                order,
            );
        }
        if let Some(v) = r {
            self.push_base_order(
                PropValue::MarginRight(OffsetExpr::Length(LengthExpr::Px(v))),
                order,
            );
        }
        if let Some(v) = b {
            self.push_base_order(
                PropValue::MarginBottom(OffsetExpr::Length(LengthExpr::Px(v))),
                order,
            );
        }
        if let Some(v) = l {
            self.push_base_order(
                PropValue::MarginLeft(OffsetExpr::Length(LengthExpr::Px(v))),
                order,
            );
        }
    }

    #[inline]
    fn set_margin_x_auto(&mut self) {
        self.push_base_order(PropValue::MarginRight(OffsetExpr::Auto), PropertyOrder::MARGIN_AXIS);
        self.push_base_order(PropValue::MarginLeft(OffsetExpr::Auto), PropertyOrder::MARGIN_AXIS);
    }

    #[inline]
    fn set_margin_auto(&mut self, mask: u8) {
        let count = mask.count_ones();
        let order = match count {
            4 => PropertyOrder::MARGIN_ALL,
            2 => PropertyOrder::MARGIN_AXIS,
            _ => PropertyOrder::MARGIN_SIDE,
        };
        if (mask & 0b0001) != 0 {
            self.push_base_order(PropValue::MarginTop(OffsetExpr::Auto), order);
        }
        if (mask & 0b0010) != 0 {
            self.push_base_order(PropValue::MarginRight(OffsetExpr::Auto), order);
        }
        if (mask & 0b0100) != 0 {
            self.push_base_order(PropValue::MarginBottom(OffsetExpr::Auto), order);
        }
        if (mask & 0b1000) != 0 {
            self.push_base_order(PropValue::MarginLeft(OffsetExpr::Auto), order);
        }
    }

    #[inline]
    fn set_margin_auto_logical(&mut self, mask: u8) {
        if (mask & 0b01) != 0 {
            self.push_prop(
                PropValue::MarginLeft(OffsetExpr::Auto),
                DirMask::Ltr,
                PropertyOrder::MARGIN_SIDE,
            );
            self.push_prop(
                PropValue::MarginRight(OffsetExpr::Auto),
                DirMask::Rtl,
                PropertyOrder::MARGIN_SIDE,
            );
        }
        if (mask & 0b10) != 0 {
            self.push_prop(
                PropValue::MarginRight(OffsetExpr::Auto),
                DirMask::Ltr,
                PropertyOrder::MARGIN_SIDE,
            );
            self.push_prop(
                PropValue::MarginLeft(OffsetExpr::Auto),
                DirMask::Rtl,
                PropertyOrder::MARGIN_SIDE,
            );
        }
    }

    #[inline]
    fn set_margin_logical(&mut self, start: Option<f32>, end: Option<f32>, _clear_x_auto: bool) {
        if let Some(v) = start {
            self.push_prop(
                PropValue::MarginLeft(OffsetExpr::Length(LengthExpr::Px(v))),
                DirMask::Ltr,
                PropertyOrder::MARGIN_SIDE,
            );
            self.push_prop(
                PropValue::MarginRight(OffsetExpr::Length(LengthExpr::Px(v))),
                DirMask::Rtl,
                PropertyOrder::MARGIN_SIDE,
            );
        }
        if let Some(v) = end {
            self.push_prop(
                PropValue::MarginRight(OffsetExpr::Length(LengthExpr::Px(v))),
                DirMask::Ltr,
                PropertyOrder::MARGIN_SIDE,
            );
            self.push_prop(
                PropValue::MarginLeft(OffsetExpr::Length(LengthExpr::Px(v))),
                DirMask::Rtl,
                PropertyOrder::MARGIN_SIDE,
            );
        }
    }

    #[inline]
    fn set_space_x(&mut self, px: f32) {
        self.push_base(PropValue::SpaceX(LengthExpr::Px(px)));
    }
    #[inline]
    fn set_space_y(&mut self, px: f32) {
        self.push_base(PropValue::SpaceY(LengthExpr::Px(px)));
    }
    #[inline]
    fn set_space_x_reverse(&mut self) {
        self.push_base(PropValue::SpaceXReverse(true));
    }
    #[inline]
    fn set_space_y_reverse(&mut self) {
        self.push_base(PropValue::SpaceYReverse(true));
    }

    #[inline]
    fn set_gap(&mut self, x: Option<f32>, y: Option<f32>) {
        let order = if x.is_some() && y.is_some() {
            PropertyOrder::GAP_ALL
        } else {
            PropertyOrder::GAP_AXIS
        };
        if let Some(v) = x {
            self.push_base_order(PropValue::GapX(LengthExpr::Px(v)), order);
        }
        if let Some(v) = y {
            self.push_base_order(PropValue::GapY(LengthExpr::Px(v)), order);
        }
    }

    #[inline]
    fn set_size_shorthand(&mut self, len: IssLength) {
        self.push_base_order(
            PropValue::Width(iss_length_to_size_expr(len, false)),
            PropertyOrder::SIZE_SHORTHAND,
        );
        self.push_base_order(
            PropValue::Height(iss_length_to_size_expr(len, true)),
            PropertyOrder::SIZE_SHORTHAND,
        );
    }
    #[inline]
    fn set_width(&mut self, len: IssLength) {
        self.push_base(PropValue::Width(iss_length_to_size_expr(len, false)));
    }
    #[inline]
    fn set_height(&mut self, len: IssLength) {
        self.push_base(PropValue::Height(iss_length_to_size_expr(len, true)));
    }
    #[inline]
    fn set_min_width(&mut self, len: IssLength) {
        self.push_base(PropValue::MinWidth(iss_length_to_size_expr(len, false)));
    }
    #[inline]
    fn set_max_width(&mut self, len: IssLength) {
        self.push_base(PropValue::MaxWidth(iss_length_to_size_expr(len, false)));
    }
    #[inline]
    fn set_min_height(&mut self, len: IssLength) {
        self.push_base(PropValue::MinHeight(iss_length_to_size_expr(len, true)));
    }
    #[inline]
    fn set_max_height(&mut self, len: IssLength) {
        self.push_base(PropValue::MaxHeight(iss_length_to_size_expr(len, true)));
    }
    #[inline]
    fn set_inline_size(&mut self, len: IssLength) {
        self.push_base(PropValue::Width(iss_length_to_size_expr(len, false)));
    }
    #[inline]
    fn set_min_inline_size(&mut self, len: IssLength) {
        self.push_base(PropValue::MinWidth(iss_length_to_size_expr(len, false)));
    }
    #[inline]
    fn set_max_inline_size(&mut self, len: IssLength) {
        self.push_base(PropValue::MaxWidth(iss_length_to_size_expr(len, false)));
    }
    #[inline]
    fn set_block_size(&mut self, len: IssLength) {
        self.push_base(PropValue::Height(iss_length_to_size_expr(len, true)));
    }
    #[inline]
    fn set_min_block_size(&mut self, len: IssLength) {
        self.push_base(PropValue::MinHeight(iss_length_to_size_expr(len, true)));
    }
    #[inline]
    fn set_max_block_size(&mut self, len: IssLength) {
        self.push_base(PropValue::MaxHeight(iss_length_to_size_expr(len, true)));
    }
    #[inline]
    fn set_aspect_ratio(&mut self, ar: AspectRatio) {
        self.push_base(PropValue::AspectRatio(ar));
    }
    #[inline]
    fn set_columns(&mut self, cols: Columns) {
        self.push_base(PropValue::Columns(cols));
    }
    #[inline]
    fn set_break_before(&mut self, b: BreakEdge) {
        self.push_base(PropValue::BreakBefore(b));
    }
    #[inline]
    fn set_break_after(&mut self, b: BreakEdge) {
        self.push_base(PropValue::BreakAfter(b));
    }
    #[inline]
    fn set_break_inside(&mut self, b: BreakInside) {
        self.push_base(PropValue::BreakInside(b));
    }
    #[inline]
    fn set_box_decoration_break(&mut self, b: BoxDecorationBreak) {
        self.push_base(PropValue::BoxDecorationBreak(b));
    }
    #[inline]
    fn set_box_sizing(&mut self, b: BoxSizing) {
        self.push_base(PropValue::BoxSizing(b));
    }
    #[inline]
    fn set_display(&mut self, d: Display) {
        self.push_base(PropValue::Display(d));
    }
    #[inline]
    fn set_visibility(&mut self, v: Visibility) {
        self.push_base(PropValue::Visibility(v));
    }
    #[inline]
    fn set_float(&mut self, f: Float) {
        self.push_base(PropValue::Float(f));
    }
    #[inline]
    fn set_clear(&mut self, c: Clear) {
        self.push_base(PropValue::Clear(c));
    }
    #[inline]
    fn set_isolation(&mut self, i: Isolation) {
        self.push_base(PropValue::Isolation(i));
    }
    #[inline]
    fn set_object_fit(&mut self, f: ObjectFit) {
        self.push_base(PropValue::ObjectFit(f));
    }
    #[inline]
    fn set_object_position(&mut self, p: ObjectPosition) {
        self.push_base(PropValue::ObjectPosition(p));
    }
    #[inline]
    fn set_flex_direction(&mut self, dir: FlexDirection) {
        self.push_base(PropValue::FlexDirection(dir));
    }
    #[inline]
    fn set_flex_wrap(&mut self, wrap: FlexWrap) {
        self.push_base(PropValue::FlexWrap(wrap));
    }
    #[inline]
    fn set_flex_basis(&mut self, basis: IssLength) {
        self.push_base(PropValue::FlexBasis(iss_length_to_size_expr(basis, false)));
    }
    #[inline]
    fn set_flex_grow(&mut self, grow: f32) {
        self.push_base(PropValue::FlexGrow(grow));
    }
    #[inline]
    fn set_flex_shrink(&mut self, shrink: f32) {
        self.push_base(PropValue::FlexShrink(shrink));
    }
    #[inline]
    fn set_flex_shorthand(&mut self, grow: f32, shrink: f32, basis: IssLength) {
        self.push_base_order(PropValue::FlexGrow(grow), PropertyOrder::FLEX_SHORTHAND);
        self.push_base_order(PropValue::FlexShrink(shrink), PropertyOrder::FLEX_SHORTHAND);
        self.push_base_order(
            PropValue::FlexBasis(iss_length_to_size_expr(basis, false)),
            PropertyOrder::FLEX_SHORTHAND,
        );
    }
    #[inline]
    fn set_order(&mut self, order: i32) {
        self.push_base(PropValue::Order(order));
    }
    #[inline]
    fn set_grid_template_columns_spec(&mut self, spec: GridTemplateSpec<OwnedStorage>) {
        self.push_base(PropValue::GridTemplateColumns(spec));
    }
    #[inline]
    fn set_grid_template_rows_spec(&mut self, spec: GridTemplateSpec<OwnedStorage>) {
        self.push_base(PropValue::GridTemplateRows(spec));
    }
    #[inline]
    fn set_grid_col(&mut self, start: Option<GridLine>, end: Option<GridLine>) {
        let order = if start.is_some() && end.is_some() {
            PropertyOrder::GRID_COL_SHORTHAND
        } else {
            PropertyOrder::GRID_COL_LONGHAND
        };
        if let Some(s) = start {
            self.push_base_order(PropValue::GridColumnStart(s), order);
        }
        if let Some(e) = end {
            self.push_base_order(PropValue::GridColumnEnd(e), order);
        }
    }
    #[inline]
    fn set_grid_row(&mut self, start: Option<GridLine>, end: Option<GridLine>) {
        let order = if start.is_some() && end.is_some() {
            PropertyOrder::GRID_ROW_SHORTHAND
        } else {
            PropertyOrder::GRID_ROW_LONGHAND
        };
        if let Some(s) = start {
            self.push_base_order(PropValue::GridRowStart(s), order);
        }
        if let Some(e) = end {
            self.push_base_order(PropValue::GridRowEnd(e), order);
        }
    }
    #[inline]
    fn set_grid_auto_flow(&mut self, flow: GridAutoFlow) {
        self.push_base(PropValue::GridAutoFlow(flow));
    }
    #[inline]
    fn set_grid_auto_columns(&mut self, track: GridTrack) {
        self.push_base(PropValue::GridAutoColumns(crate::storage::RefSpec::new(
            grid_track_to_spec(track),
        )));
    }
    #[inline]
    fn set_grid_auto_rows(&mut self, track: GridTrack) {
        self.push_base(PropValue::GridAutoRows(crate::storage::RefSpec::new(
            grid_track_to_spec(track),
        )));
    }
    #[inline]
    fn set_justify_content(&mut self, j: JustifyContent) {
        self.push_base(PropValue::JustifyContent(j));
    }
    #[inline]
    fn set_justify_items(&mut self, ji: JustifyItems) {
        self.push_base(PropValue::JustifyItems(ji));
    }
    #[inline]
    fn set_justify_self(&mut self, js: JustifySelf) {
        self.push_base(PropValue::JustifySelf(js));
    }
    #[inline]
    fn set_align_content(&mut self, ac: AlignContent) {
        self.push_base(PropValue::AlignContent(ac));
    }
    #[inline]
    fn set_align_items(&mut self, a: AlignItems) {
        self.push_base(PropValue::AlignItems(a));
    }
    #[inline]
    fn set_align_self(&mut self, aself: AlignSelf) {
        self.push_base(PropValue::AlignSelf(aself));
    }
    #[inline]
    fn set_overflow(&mut self, x: Option<Overflow>, y: Option<Overflow>) {
        let order = if x.is_some() && y.is_some() {
            PropertyOrder::OVERFLOW_ALL
        } else {
            PropertyOrder::OVERFLOW_AXIS
        };
        if let Some(v) = x {
            self.push_base_order(PropValue::OverflowX(v), order);
        }
        if let Some(v) = y {
            self.push_base_order(PropValue::OverflowY(v), order);
        }
    }
    #[inline]
    fn set_overscroll(&mut self, x: Option<OverscrollBehavior>, y: Option<OverscrollBehavior>) {
        let order = if x.is_some() && y.is_some() {
            PropertyOrder::OVERSCROLL_ALL
        } else {
            PropertyOrder::OVERSCROLL_AXIS
        };
        if let Some(v) = x {
            self.push_base_order(PropValue::OverscrollX(v), order);
        }
        if let Some(v) = y {
            self.push_base_order(PropValue::OverscrollY(v), order);
        }
    }
    #[inline]
    fn set_position(&mut self, p: Position) {
        self.push_base(PropValue::Position(p));
    }
    #[inline]
    fn set_pos(
        &mut self,
        t: Option<IssOffset>,
        r: Option<IssOffset>,
        b: Option<IssOffset>,
        l: Option<IssOffset>,
    ) {
        let count = usize::from(t.is_some())
            + usize::from(r.is_some())
            + usize::from(b.is_some())
            + usize::from(l.is_some());
        let order = match count {
            4 => PropertyOrder::INSET_ALL,
            2 => PropertyOrder::INSET_AXIS,
            _ => PropertyOrder::INSET_SIDE,
        };
        if let Some(v) = t {
            self.push_base_order(PropValue::InsetTop(iss_offset_to_offset_expr(v)), order);
        }
        if let Some(v) = r {
            self.push_base_order(PropValue::InsetRight(iss_offset_to_offset_expr(v)), order);
        }
        if let Some(v) = b {
            self.push_base_order(PropValue::InsetBottom(iss_offset_to_offset_expr(v)), order);
        }
        if let Some(v) = l {
            self.push_base_order(PropValue::InsetLeft(iss_offset_to_offset_expr(v)), order);
        }
    }
    #[inline]
    fn set_inset_inline_start(&mut self, v: IssOffset) {
        let expr = iss_offset_to_offset_expr(v);
        self.push_prop(
            PropValue::InsetLeft(expr.clone()),
            DirMask::Ltr,
            PropertyOrder::INSET_SIDE,
        );
        self.push_prop(
            PropValue::InsetRight(expr),
            DirMask::Rtl,
            PropertyOrder::INSET_SIDE,
        );
    }
    #[inline]
    fn set_inset_inline_end(&mut self, v: IssOffset) {
        let expr = iss_offset_to_offset_expr(v);
        self.push_prop(
            PropValue::InsetRight(expr.clone()),
            DirMask::Ltr,
            PropertyOrder::INSET_SIDE,
        );
        self.push_prop(
            PropValue::InsetLeft(expr),
            DirMask::Rtl,
            PropertyOrder::INSET_SIDE,
        );
    }
    #[inline]
    fn set_z_index(&mut self, z: ZIndex) {
        self.push_base(PropValue::ZIndex(z));
    }

    // --- Backgrounds & Gradients ---

    #[inline]
    fn set_bg(&mut self, c: IssColor) {
        self.push_base(PropValue::BackgroundColor(ColorExpr::Solid(c)));
    }
    #[inline]
    fn set_bg_color_keyword(&mut self, kw: BgColorKeyword) {
        let expr = match kw {
            BgColorKeyword::Inherit => ColorExpr::Inherit,
            BgColorKeyword::Current => ColorExpr::CurrentColor { alpha: None },
        };
        self.push_base(PropValue::BackgroundColor(expr));
    }
    #[inline]
    fn push_bg_slot(&mut self, slots: BgGradientSlots<OwnedStorage>) {
        self.push_base(PropValue::BackgroundImage(BgImageDecl::slots(slots, false)));
    }
    #[inline]
    fn push_bg_mod_order(&mut self, mods: crate::values::BgModifiers<OwnedStorage>, order: PropertyOrder) {
        self.push_base_order(
            PropValue::BackgroundImage(BgImageDecl::modifiers(mods)),
            order,
        );
    }
    #[inline]
    fn set_bg_attachment(&mut self, a: BgAttachment) {
        let mut m = crate::values::BgModifiers::empty();
        m.attachment = Some(a);
        self.push_bg_mod_order(m, PropertyOrder::BG_MISC);
    }
    #[inline]
    fn set_bg_clip(&mut self, c: BgClip) {
        self.push_base_order(PropValue::BackgroundClip(c), PropertyOrder::BG_MISC);
    }
    #[inline]
    fn set_bg_origin(&mut self, o: BgOrigin) {
        let mut m = crate::values::BgModifiers::empty();
        m.origin = Some(o);
        self.push_bg_mod_order(m, PropertyOrder::BG_MISC);
    }
    #[inline]
    fn set_bg_origin_list(&mut self, list: Vec<BgOrigin>) {
        let mut m = crate::values::BgModifiers::empty();
        m.origin = list.first().copied();
        if list.len() > 1 {
            m.origin_list = Some(std::sync::Arc::from(list));
        }
        self.push_bg_mod_order(m, PropertyOrder::BG_MISC);
    }
    #[inline]
    fn set_bg_position_preset(&mut self, p: BgPositionPreset) {
        let mut m = crate::values::BgModifiers::empty();
        m.position = Some(bg_pos_preset_to_lengths(p));
        self.push_bg_mod_order(m, PropertyOrder::BG_POSITION);
    }
    #[inline]
    fn set_bg_position_exprs(
        &mut self,
        x: crate::values::LengthExpr<OwnedStorage>,
        y: crate::values::LengthExpr<OwnedStorage>,
    ) {
        let mut m = crate::values::BgModifiers::empty();
        m.position = Some((x, y));
        self.push_bg_mod_order(m, PropertyOrder::BG_POSITION);
    }
    #[inline]
    fn set_bg_position_list(
        &mut self,
        list: Vec<(
            crate::values::LengthExpr<OwnedStorage>,
            crate::values::LengthExpr<OwnedStorage>,
        )>,
    ) {
        let mut m = crate::values::BgModifiers::empty();
        m.position = list.first().cloned();
        if list.len() > 1 {
            m.position_list = Some(std::sync::Arc::from(list));
        }
        self.push_bg_mod_order(m, PropertyOrder::BG_POSITION);
    }
    #[inline]
    fn set_bg_repeat(&mut self, r: BgRepeat) {
        let mut m = crate::values::BgModifiers::empty();
        m.repeat = Some(r);
        self.push_bg_mod_order(m, PropertyOrder::BG_MISC);
    }
    #[inline]
    fn set_bg_repeat_list(&mut self, list: Vec<BgRepeat>) {
        let mut m = crate::values::BgModifiers::empty();
        m.repeat = list.first().copied();
        if list.len() > 1 {
            m.repeat_list = Some(std::sync::Arc::from(list));
        }
        self.push_bg_mod_order(m, PropertyOrder::BG_MISC);
    }
    #[inline]
    fn set_bg_size_preset(&mut self, p: BgSizePreset) {
        let mut m = crate::values::BgModifiers::empty();
        m.size = Some(bg_size_preset_to_bg_size(p));
        self.push_bg_mod_order(m, PropertyOrder::BG_SIZE);
    }
    #[inline]
    fn set_bg_size_custom(&mut self, w: BgSizeDim, h: BgSizeDim) {
        let mut m = crate::values::BgModifiers::empty();
        m.size = Some(bg_size_dims_to_bg_size(w, h));
        self.push_bg_mod_order(m, PropertyOrder::BG_SIZE);
    }
    #[inline]
    fn set_bg_size_list(&mut self, list: Vec<crate::BgSize>) {
        let mut m = crate::values::BgModifiers::empty();
        m.size = list.first().copied();
        if list.len() > 1 {
            m.size_list = Some(std::sync::Arc::from(list));
        }
        self.push_bg_mod_order(m, PropertyOrder::BG_SIZE);
    }
    #[inline]
    fn set_bg_image_none(&mut self) {
        self.push_base(PropValue::BackgroundImage(BgImageDecl::none()));
    }
    #[inline]
    fn set_bg_linear_dir(&mut self, d: GradientDirection) {
        let mut s = BgGradientSlots::empty();
        s.kind = Some(GradientKind::Linear {
            direction: LinearDirection::SideOrCorner(d),
        });
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_linear_angle(&mut self, deg: f32) {
        let mut s = BgGradientSlots::empty();
        s.kind = Some(GradientKind::Linear {
            direction: LinearDirection::AngleDeg(deg),
        });
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_radial(&mut self) {
        let mut s = BgGradientSlots::empty();
        s.kind = Some(GradientKind::Radial {
            shape: RadialShape::Ellipse,
            size: RadialSizeSpec::Extent(RadialExtent::FarthestCorner),
            center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)),
        });
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_radial_shape(&mut self, shape: RadialShape) {
        let mut s = BgGradientSlots::empty();
        s.radial_shape = Some(shape);
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_radial_extent(&mut self, extent: RadialExtent) {
        let mut s = BgGradientSlots::empty();
        s.radial_extent = Some(extent);
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_grad_at(&mut self, x: BgCoord, y: BgCoord) {
        let mut s = BgGradientSlots::empty();
        s.grad_at = Some((bg_coord_to_length_expr(x), bg_coord_to_length_expr(y)));
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_conic(&mut self, deg: f32) {
        let mut s = BgGradientSlots::empty();
        s.kind = Some(GradientKind::Conic {
            from_angle_deg: deg,
            center: (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)),
        });
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_interp(&mut self, i: GradientInterp) {
        let mut s = BgGradientSlots::empty();
        s.interp = Some(i);
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_from_color(&mut self, c: IssColor) {
        let mut s = BgGradientSlots::empty();
        s.from = Some(GradientStopSpec {
            color: ColorExpr::Solid(c),
            position: None,
            position_end: None,
            hint: None,
        });
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_from_color_keyword(&mut self, kw: BgColorKeyword) {
        let mut s = BgGradientSlots::empty();
        s.from = Some(GradientStopSpec {
            color: match kw {
                BgColorKeyword::Inherit => ColorExpr::Inherit,
                BgColorKeyword::Current => ColorExpr::CurrentColor { alpha: None },
            },
            position: None,
            position_end: None,
            hint: None,
        });
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_from_pos(&mut self, p: f32) {
        let mut s = BgGradientSlots::empty();
        s.from_pos = Some(LengthExpr::Percent(p));
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_via_color(&mut self, c: IssColor) {
        let mut s = BgGradientSlots::empty();
        s.via = ViaSlot::Set(GradientStopSpec {
            color: ColorExpr::Solid(c),
            position: None,
            position_end: None,
            hint: None,
        });
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_via_color_keyword(&mut self, kw: BgColorKeyword) {
        let mut s = BgGradientSlots::empty();
        s.via = ViaSlot::Set(GradientStopSpec {
            color: match kw {
                BgColorKeyword::Inherit => ColorExpr::Inherit,
                BgColorKeyword::Current => ColorExpr::CurrentColor { alpha: None },
            },
            position: None,
            position_end: None,
            hint: None,
        });
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_via_pos(&mut self, p: f32) {
        let mut s = BgGradientSlots::empty();
        s.via_pos = Some(LengthExpr::Percent(p));
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_via_none(&mut self) {
        let mut s = BgGradientSlots::empty();
        s.via = ViaSlot::Cleared;
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_to_color(&mut self, c: IssColor) {
        let mut s = BgGradientSlots::empty();
        s.to = Some(GradientStopSpec {
            color: ColorExpr::Solid(c),
            position: None,
            position_end: None,
            hint: None,
        });
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_to_color_keyword(&mut self, kw: BgColorKeyword) {
        let mut s = BgGradientSlots::empty();
        s.to = Some(GradientStopSpec {
            color: match kw {
                BgColorKeyword::Inherit => ColorExpr::Inherit,
                BgColorKeyword::Current => ColorExpr::CurrentColor { alpha: None },
            },
            position: None,
            position_end: None,
            hint: None,
        });
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_to_pos(&mut self, p: f32) {
        let mut s = BgGradientSlots::empty();
        s.to_pos = Some(LengthExpr::Percent(p));
        self.push_bg_slot(s);
    }
    #[inline]
    fn set_bg_blend_mode(&mut self, m: BgBlendMode) {
        let mut mods = crate::values::BgModifiers::empty();
        mods.blend = Some(m);
        self.push_bg_mod_order(mods, PropertyOrder::BG_MISC);
    }
    #[inline]
    fn set_bg_image_decl(&mut self, decl: BgImageDecl<OwnedStorage>) {
        self.push_base(PropValue::BackgroundImage(decl));
    }

    // --- Opacity, Borders, Radii, Rings, Dividers, Outlines ---

    #[inline]
    fn set_opacity(&mut self, op: f32) {
        self.push_base(PropValue::Opacity(op));
    }
    #[inline]
    fn set_border_widths(&mut self, t: Option<f32>, r: Option<f32>, b: Option<f32>, l: Option<f32>) {
        let count = usize::from(t.is_some())
            + usize::from(r.is_some())
            + usize::from(b.is_some())
            + usize::from(l.is_some());
        let order = match count {
            4 => PropertyOrder::BORDER_WIDTH_ALL,
            2 => PropertyOrder::BORDER_WIDTH_AXIS,
            _ => PropertyOrder::BORDER_WIDTH_SIDE,
        };
        if let Some(v) = t {
            self.push_base_order(PropValue::BorderTopWidth(LengthExpr::Px(v)), order);
        }
        if let Some(v) = r {
            self.push_base_order(PropValue::BorderRightWidth(LengthExpr::Px(v)), order);
        }
        if let Some(v) = b {
            self.push_base_order(PropValue::BorderBottomWidth(LengthExpr::Px(v)), order);
        }
        if let Some(v) = l {
            self.push_base_order(PropValue::BorderLeftWidth(LengthExpr::Px(v)), order);
        }
    }
    #[inline]
    fn set_border_width_logical(&mut self, mask: u8, px: f32) {
        if (mask & 0b01) != 0 {
            self.push_prop(
                PropValue::BorderLeftWidth(LengthExpr::Px(px)),
                DirMask::Ltr,
                PropertyOrder::BORDER_WIDTH_SIDE,
            );
            self.push_prop(
                PropValue::BorderRightWidth(LengthExpr::Px(px)),
                DirMask::Rtl,
                PropertyOrder::BORDER_WIDTH_SIDE,
            );
        }
        if (mask & 0b10) != 0 {
            self.push_prop(
                PropValue::BorderRightWidth(LengthExpr::Px(px)),
                DirMask::Ltr,
                PropertyOrder::BORDER_WIDTH_SIDE,
            );
            self.push_prop(
                PropValue::BorderLeftWidth(LengthExpr::Px(px)),
                DirMask::Rtl,
                PropertyOrder::BORDER_WIDTH_SIDE,
            );
        }
    }
    #[inline]
    fn set_border_color_expr_sides(&mut self, mask: u8, expr: ColorExpr<OwnedStorage>) {
        let count = mask.count_ones();
        let order = match count {
            4 => PropertyOrder::BORDER_COLOR_ALL,
            2 => PropertyOrder::BORDER_COLOR_AXIS,
            _ => PropertyOrder::BORDER_COLOR_SIDE,
        };
        if (mask & 0b0001) != 0 {
            self.push_base_order(PropValue::BorderTopColor(expr.clone()), order);
        }
        if (mask & 0b0010) != 0 {
            self.push_base_order(PropValue::BorderRightColor(expr.clone()), order);
        }
        if (mask & 0b0100) != 0 {
            self.push_base_order(PropValue::BorderBottomColor(expr.clone()), order);
        }
        if (mask & 0b1000) != 0 {
            self.push_base_order(PropValue::BorderLeftColor(expr), order);
        }
    }
    #[inline]
    fn set_border_color(&mut self, c: IssColor) {
        self.set_border_color_expr_sides(0b1111, ColorExpr::Solid(c));
    }
    #[inline]
    fn set_border_side_color(&mut self, mask: u8, color: IssColor) {
        self.set_border_color_expr_sides(mask, ColorExpr::Solid(color));
    }
    #[inline]
    fn set_border_side_color_logical(&mut self, mask: u8, color: IssColor) {
        self.set_border_color_expr_logical(mask, ColorExpr::Solid(color));
    }
    #[inline]
    fn set_border_color_expr_logical(&mut self, mask: u8, expr: ColorExpr<OwnedStorage>) {
        if (mask & 0b01) != 0 {
            self.push_prop(
                PropValue::BorderLeftColor(expr.clone()),
                DirMask::Ltr,
                PropertyOrder::BORDER_COLOR_SIDE,
            );
            self.push_prop(
                PropValue::BorderRightColor(expr.clone()),
                DirMask::Rtl,
                PropertyOrder::BORDER_COLOR_SIDE,
            );
        }
        if (mask & 0b10) != 0 {
            self.push_prop(
                PropValue::BorderRightColor(expr.clone()),
                DirMask::Ltr,
                PropertyOrder::BORDER_COLOR_SIDE,
            );
            self.push_prop(
                PropValue::BorderLeftColor(expr),
                DirMask::Rtl,
                PropertyOrder::BORDER_COLOR_SIDE,
            );
        }
    }
    #[inline]
    fn set_border_side_color_keyword(&mut self, mask: u8, kw: BorderColorKeyword) {
        self.set_border_color_expr_sides(mask, border_color_kw_to_expr(kw));
    }
    #[inline]
    fn set_border_side_color_keyword_logical(&mut self, mask: u8, kw: BorderColorKeyword) {
        let expr = border_color_kw_to_expr(kw);
        if (mask & 0b01) != 0 {
            self.push_prop(
                PropValue::BorderLeftColor(expr.clone()),
                DirMask::Ltr,
                PropertyOrder::BORDER_COLOR_SIDE,
            );
            self.push_prop(
                PropValue::BorderRightColor(expr.clone()),
                DirMask::Rtl,
                PropertyOrder::BORDER_COLOR_SIDE,
            );
        }
        if (mask & 0b10) != 0 {
            self.push_prop(
                PropValue::BorderRightColor(expr.clone()),
                DirMask::Ltr,
                PropertyOrder::BORDER_COLOR_SIDE,
            );
            self.push_prop(
                PropValue::BorderLeftColor(expr),
                DirMask::Rtl,
                PropertyOrder::BORDER_COLOR_SIDE,
            );
        }
    }
    #[inline]
    fn set_border_color_keyword(&mut self, kw: BorderColorKeyword) {
        self.set_border_color_expr_sides(0b1111, border_color_kw_to_expr(kw));
    }
    #[inline]
    fn set_border_style(&mut self, s: BorderStyle) {
        self.push_base(PropValue::BorderStyle(s));
    }
    #[inline]
    fn set_border_radius_corners(&mut self, corners: [Option<f32>; 4]) {
        let count = corners.iter().filter(|c| c.is_some()).count();
        let order = match count {
            4 => PropertyOrder::RADIUS_ALL,
            2 => PropertyOrder::RADIUS_SIDE,
            _ => PropertyOrder::RADIUS_CORNER,
        };
        let to_len = |v: f32| {
            let l = if v < 0.0 {
                LengthExpr::Percent(-v)
            } else {
                LengthExpr::Px(v)
            };
            crate::values::CornerRadiusExpr::uniform(l)
        };
        if let Some(v) = corners[0] {
            self.push_base_order(PropValue::BorderTopLeftRadius(to_len(v)), order);
        }
        if let Some(v) = corners[1] {
            self.push_base_order(PropValue::BorderTopRightRadius(to_len(v)), order);
        }
        if let Some(v) = corners[2] {
            self.push_base_order(PropValue::BorderBottomRightRadius(to_len(v)), order);
        }
        if let Some(v) = corners[3] {
            self.push_base_order(PropValue::BorderBottomLeftRadius(to_len(v)), order);
        }
    }
    #[inline]
    fn set_border_radius_logical_corners(&mut self, corners: [Option<f32>; 4]) {
        // Logical corners: [ss, se, ee, es] -> LTR: [tl, tr, br, bl], RTL: [tr, tl, bl, br].
        let count = corners.iter().filter(|c| c.is_some()).count();
        let order = match count {
            4 => PropertyOrder::RADIUS_ALL,
            2 => PropertyOrder::RADIUS_SIDE,
            _ => PropertyOrder::RADIUS_CORNER,
        };
        let to_len = |v: f32| {
            let l = if v < 0.0 {
                LengthExpr::Percent(-v)
            } else {
                LengthExpr::Px(v)
            };
            crate::values::CornerRadiusExpr::uniform(l)
        };
        if let Some(v) = corners[0] {
            self.push_prop(PropValue::BorderTopLeftRadius(to_len(v)), DirMask::Ltr, order);
            self.push_prop(PropValue::BorderTopRightRadius(to_len(v)), DirMask::Rtl, order);
        }
        if let Some(v) = corners[1] {
            self.push_prop(PropValue::BorderTopRightRadius(to_len(v)), DirMask::Ltr, order);
            self.push_prop(PropValue::BorderTopLeftRadius(to_len(v)), DirMask::Rtl, order);
        }
        if let Some(v) = corners[2] {
            self.push_prop(PropValue::BorderBottomRightRadius(to_len(v)), DirMask::Ltr, order);
            self.push_prop(PropValue::BorderBottomLeftRadius(to_len(v)), DirMask::Rtl, order);
        }
        if let Some(v) = corners[3] {
            self.push_prop(PropValue::BorderBottomLeftRadius(to_len(v)), DirMask::Ltr, order);
            self.push_prop(PropValue::BorderBottomRightRadius(to_len(v)), DirMask::Rtl, order);
        }
    }
    #[inline]
    fn set_ring_width(&mut self, w: f32) {
        let mut r = RingDecl::empty();
        r.width = Some(LengthExpr::Px(w));
        self.push_base(PropValue::Ring(crate::storage::RefSpec::new(r)));
    }
    #[inline]
    fn set_ring_color(&mut self, c: IssColor) {
        let mut r = RingDecl::empty();
        r.color = Some(ColorExpr::Solid(c));
        self.push_base(PropValue::Ring(crate::storage::RefSpec::new(r)));
    }
    #[inline]
    fn set_ring_inset(&mut self) {
        let mut r = RingDecl::empty();
        r.inset = Some(true);
        self.push_base(PropValue::Ring(crate::storage::RefSpec::new(r)));
    }
    #[inline]
    fn set_ring_color_keyword(&mut self, kw: BorderColorKeyword) {
        let mut r = RingDecl::empty();
        r.color = Some(border_color_kw_to_expr(kw));
        self.push_base(PropValue::Ring(crate::storage::RefSpec::new(r)));
    }
    #[inline]
    fn set_inset_ring_width(&mut self, w: f32) {
        let mut r = RingDecl::empty();
        r.inset_width = Some(LengthExpr::Px(w));
        self.push_base(PropValue::Ring(crate::storage::RefSpec::new(r)));
    }
    #[inline]
    fn set_inset_ring_color(&mut self, c: ShadowColor) {
        let mut r = RingDecl::empty();
        r.inset_color = shadow_color_to_expr(c);
        self.push_base(PropValue::Ring(crate::storage::RefSpec::new(r)));
    }
    #[inline]
    fn set_divide_x(&mut self, w: f32) {
        self.push_base(PropValue::DivideX(Some(LengthExpr::Px(w))));
    }
    #[inline]
    fn set_divide_y(&mut self, w: f32) {
        self.push_base(PropValue::DivideY(Some(LengthExpr::Px(w))));
    }
    #[inline]
    fn set_divide_color(&mut self, c: IssColor) {
        self.push_base(PropValue::DivideColor(ColorExpr::Solid(c)));
    }
    #[inline]
    fn set_divide_color_keyword(&mut self, kw: BorderColorKeyword) {
        self.push_base(PropValue::DivideColor(border_color_kw_to_expr(kw)));
    }
    #[inline]
    fn set_divide_style(&mut self, s: BorderStyle) {
        self.push_base(PropValue::DivideStyle(s));
    }
    #[inline]
    fn set_divide_x_reverse(&mut self) {
        self.push_base(PropValue::DivideXReverse(true));
    }
    #[inline]
    fn set_divide_y_reverse(&mut self) {
        self.push_base(PropValue::DivideYReverse(true));
    }
    #[inline]
    fn set_outline_shorthand(&mut self) {
        self.push_base_order(
            PropValue::OutlineStyle(OutlineStyle::Solid),
            PropertyOrder::OUTLINE_SHORTHAND,
        );
        self.push_base_order(
            PropValue::OutlineWidth(LengthExpr::Px(1.0)),
            PropertyOrder::OUTLINE_SHORTHAND,
        );
    }
    #[inline]
    fn set_outline_width(&mut self, w: f32) {
        self.push_base(PropValue::OutlineWidth(LengthExpr::Px(w)));
    }
    #[inline]
    fn set_outline_color(&mut self, c: OutlineColor) {
        self.push_base(PropValue::OutlineColor(outline_color_to_expr(c)));
    }
    #[inline]
    fn set_outline_style(&mut self, s: OutlineStyle) {
        self.push_base(PropValue::OutlineStyle(s));
    }
    #[inline]
    fn set_outline_offset(&mut self, px: f32) {
        self.push_base(PropValue::OutlineOffset(LengthExpr::Px(px)));
    }

    // --- Typography ---

    #[inline]
    fn set_font_size(&mut self, sz: f32, paired_lh: Option<f32>) {
        self.push_base_order(PropValue::FontSize(LengthExpr::Px(sz)), PropertyOrder::FONT_SIZE);
        if let Some(lh_px) = paired_lh {
            // Paired line-height uses FONT_SIZE order so explicit `leading-*` (LINE_HEIGHT) wins.
            let expr = if lh_px < 0.0 {
                crate::values::LineHeightExpr::Relative(-lh_px)
            } else {
                crate::values::LineHeightExpr::Length(LengthExpr::Px(lh_px))
            };
            self.push_base_order(PropValue::LineHeight(expr), PropertyOrder::FONT_SIZE);
        }
    }
    #[inline]
    fn set_font_size_with_lh(&mut self, sz: f32, lh: LineHeight) {
        self.push_base_order(PropValue::FontSize(LengthExpr::Px(sz)), PropertyOrder::FONT_SIZE);
        self.push_base_order(
            PropValue::LineHeight(line_height_to_expr(lh)),
            PropertyOrder::FONT_SIZE,
        );
    }
    #[inline]
    fn set_line_height(&mut self, lh: LineHeight) {
        self.push_base_order(
            PropValue::LineHeight(line_height_to_expr(lh)),
            PropertyOrder::LINE_HEIGHT,
        );
    }
    #[inline]
    fn set_font_weight(&mut self, fw: FontWeight) {
        self.push_base(PropValue::FontWeight(fw));
    }
    #[inline]
    fn set_font_family(&mut self, ff: FontFamily) {
        self.push_base(PropValue::FontFamily(font_family_to_spec(ff)));
    }
    #[inline]
    fn set_font_style(&mut self, fs: FontStyle) {
        self.push_base(PropValue::FontStyle(fs));
    }
    #[inline]
    fn set_font_smoothing(&mut self, fs: FontSmoothing) {
        self.push_base(PropValue::FontSmoothing(Some(fs)));
    }
    #[inline]
    fn set_font_stretch(&mut self, fs: FontStretch) {
        self.push_base(PropValue::FontStretch(fs));
    }
    #[inline]
    fn set_font_variant_numeric(&mut self, fvn: FontVariantNumeric) {
        self.push_base(PropValue::FontVariantNumeric(fvn));
    }
    #[inline]
    fn set_letter_spacing(&mut self, ls: LetterSpacing) {
        self.push_base(PropValue::LetterSpacing(letter_spacing_to_expr(ls)));
    }
    #[inline]
    fn set_line_clamp(&mut self, lc: LineClamp) {
        self.push_base(PropValue::LineClamp(lc));
    }
    #[inline]
    fn set_list_style_type(&mut self, lst: ListStyleType) {
        self.push_base(PropValue::ListStyleType(list_style_type_to_spec(lst)));
    }
    #[inline]
    fn set_list_style_position(&mut self, lsp: ListStylePosition) {
        self.push_base(PropValue::ListStylePosition(lsp));
    }
    #[inline]
    fn set_list_style_image(&mut self, lsi: ListStyleImage) {
        match lsi {
            ListStyleImage::None => self.push_base(PropValue::ListStyleImage(None)),
            ListStyleImage::Custom => {}
        }
    }
    #[inline]
    fn set_text_color(&mut self, c: IssColor) {
        self.push_base(PropValue::Color(ColorExpr::Solid(c)));
    }
    #[inline]
    fn set_text_color_keyword(&mut self, kw: TextColorKeyword) {
        let expr = match kw {
            TextColorKeyword::Inherit => ColorExpr::Inherit,
            TextColorKeyword::Current => ColorExpr::CurrentColor { alpha: None },
        };
        self.push_base(PropValue::Color(expr));
    }
    #[inline]
    fn set_text_align(&mut self, ta: TextAlign) {
        self.push_base(PropValue::TextAlign(ta));
    }
    #[inline]
    fn set_decoration_line(&mut self, line: TextDecorationLine) {
        self.push_base(PropValue::TextDecorationLine(line));
    }
    #[inline]
    fn set_decoration_color(&mut self, c: DecorationColor) {
        self.push_base(PropValue::TextDecorationColor(decoration_color_to_expr(c)));
    }
    #[inline]
    fn set_decoration_style(&mut self, s: TextDecorationStyle) {
        self.push_base(PropValue::TextDecorationStyle(s));
    }
    #[inline]
    fn set_decoration_thickness(&mut self, t: TextDecorationThickness) {
        self.push_base(PropValue::TextDecorationThickness(t));
    }
    #[inline]
    fn set_underline_offset(&mut self, uo: TextUnderlineOffset) {
        self.push_base(PropValue::TextUnderlineOffset(uo));
    }
    #[inline]
    fn set_text_transform(&mut self, tt: TextTransform) {
        self.push_base(PropValue::TextTransform(tt));
    }
    #[inline]
    fn set_text_overflow(&mut self, to: TextOverflow) {
        self.push_base(PropValue::TextOverflow(to));
    }
    #[inline]
    fn set_text_wrap(&mut self, tw: TextWrap) {
        self.push_base(PropValue::TextWrap(tw));
    }
    #[inline]
    fn set_text_indent(&mut self, px: f32) {
        self.push_base(PropValue::TextIndent(LengthExpr::Px(px)));
    }
    #[inline]
    fn set_tab_size(&mut self, n: u8) {
        self.push_base(PropValue::TabSize(n));
    }
    #[inline]
    fn set_vertical_align(&mut self, va: VerticalAlign) {
        self.push_base(PropValue::VerticalAlign(va));
    }
    #[inline]
    fn set_white_space(&mut self, ws: WhiteSpace) {
        self.push_base(PropValue::WhiteSpace(ws));
    }
    #[inline]
    fn set_truncate(&mut self) {
        self.push_base_order(PropValue::OverflowX(Overflow::Hidden), PropertyOrder::OVERFLOW_ALL);
        self.push_base_order(PropValue::OverflowY(Overflow::Hidden), PropertyOrder::OVERFLOW_ALL);
        self.push_base(PropValue::TextOverflow(TextOverflow::Ellipsis));
        self.push_base(PropValue::WhiteSpace(WhiteSpace::Nowrap));
    }
    #[inline]
    fn set_word_break(&mut self, wb: WordBreak) {
        self.push_base(PropValue::WordBreak(wb));
    }
    #[inline]
    fn set_overflow_wrap(&mut self, ow: OverflowWrap) {
        self.push_base(PropValue::OverflowWrap(ow));
    }
    #[inline]
    fn set_hyphens(&mut self, h: Hyphens) {
        self.push_base(PropValue::Hyphens(h));
    }
    #[inline]
    fn set_content_value(&mut self, cv: ContentValue) {
        let spec = match cv {
            ContentValue::None => crate::values::ContentSpec::None,
            ContentValue::Text => crate::values::ContentSpec::Text(Arc::from("")),
        };
        self.push_base(PropValue::Content(spec));
    }

    // --- Shadows, Blend, Masks ---

    #[inline]
    fn push_box_shadow_slot(&mut self, slots: BoxShadowSlots<OwnedStorage>) {
        self.push_base(PropValue::BoxShadow(BoxShadowDecl::Slots {
            slots: Arc::new(slots),
            resets_prior: false,
        }));
    }
    #[inline]
    fn set_shadow(&mut self, sh: ShadowPreset) {
        if matches!(sh, ShadowPreset::None) {
            self.push_base(PropValue::BoxShadow(BoxShadowDecl::None));
        } else {
            let mut s = BoxShadowSlots::empty();
            s.outer_preset = Some(sh);
            self.push_box_shadow_slot(s);
        }
    }
    #[inline]
    fn set_shadow_color(&mut self, c: ShadowColor) {
        let mut s = BoxShadowSlots::empty();
        s.outer_color = shadow_color_to_expr(c);
        self.push_box_shadow_slot(s);
    }
    #[inline]
    fn set_shadow_alpha(&mut self, a: f32) {
        let mut s = BoxShadowSlots::empty();
        s.outer_alpha = Some(a);
        self.push_box_shadow_slot(s);
    }
    #[inline]
    fn set_inset_shadow(&mut self, sh: InsetShadowPreset) {
        let preset = match sh {
            InsetShadowPreset::None => ShadowPreset::None,
            InsetShadowPreset::TwoXs => ShadowPreset::TwoXs,
            InsetShadowPreset::Xs => ShadowPreset::Xs,
            InsetShadowPreset::Sm => ShadowPreset::Sm,
            InsetShadowPreset::Custom => ShadowPreset::Custom,
        };
        let mut s = BoxShadowSlots::empty();
        s.inset_preset = Some(preset);
        self.push_box_shadow_slot(s);
    }
    #[inline]
    fn set_inset_shadow_color(&mut self, c: ShadowColor) {
        let mut s = BoxShadowSlots::empty();
        s.inset_color = shadow_color_to_expr(c);
        self.push_box_shadow_slot(s);
    }
    #[inline]
    fn set_inset_shadow_alpha(&mut self, a: f32) {
        let mut s = BoxShadowSlots::empty();
        s.inset_alpha = Some(a);
        self.push_box_shadow_slot(s);
    }
    #[inline]
    fn push_text_shadow_slot(&mut self, slots: BoxShadowSlots<OwnedStorage>) {
        self.push_base(PropValue::TextShadow(BoxShadowDecl::Slots {
            slots: Arc::new(slots),
            resets_prior: false,
        }));
    }
    #[inline]
    fn set_text_shadow(&mut self, sh: TextShadowPreset) {
        if matches!(sh, TextShadowPreset::None) {
            self.push_base(PropValue::TextShadow(BoxShadowDecl::None));
        } else {
            let preset = match sh {
                TextShadowPreset::None => ShadowPreset::None,
                TextShadowPreset::TwoXs => ShadowPreset::TwoXs,
                TextShadowPreset::Xs => ShadowPreset::Xs,
                TextShadowPreset::Sm => ShadowPreset::Sm,
                TextShadowPreset::Md => ShadowPreset::Md,
                TextShadowPreset::Lg => ShadowPreset::Lg,
                TextShadowPreset::Custom => ShadowPreset::Custom,
            };
            let mut s = BoxShadowSlots::empty();
            s.outer_preset = Some(preset);
            self.push_text_shadow_slot(s);
        }
    }
    #[inline]
    fn set_text_shadow_color(&mut self, c: ShadowColor) {
        let mut s = BoxShadowSlots::empty();
        s.outer_color = shadow_color_to_expr(c);
        self.push_text_shadow_slot(s);
    }
    #[inline]
    fn set_text_shadow_alpha(&mut self, a: f32) {
        let mut s = BoxShadowSlots::empty();
        s.outer_alpha = Some(a);
        self.push_text_shadow_slot(s);
    }
    #[inline]
    fn set_mix_blend_mode(&mut self, m: MixBlendMode) {
        self.push_base(PropValue::MixBlendMode(m));
    }
    #[inline]
    fn push_mask_mod(&mut self, mods: crate::values::MaskModifiers<OwnedStorage>) {
        self.push_base(PropValue::MaskImage(MaskImageDecl::modifiers(mods)));
    }
    #[inline]
    fn set_mask_clip(&mut self, c: MaskClip) {
        let mut m = crate::values::MaskModifiers::empty();
        m.clip = Some(c);
        self.push_mask_mod(m);
    }
    #[inline]
    fn set_mask_composite(&mut self, c: MaskComposite) {
        let mut m = crate::values::MaskModifiers::empty();
        m.composite = Some(c);
        self.push_mask_mod(m);
    }
    #[inline]
    fn set_mask_composite_list(&mut self, list: Vec<MaskComposite>) {
        let mut m = crate::values::MaskModifiers::empty();
        if list.len() == 1 {
            m.composite = Some(list[0]);
        } else {
            m.composite_list = Some(Arc::from(list));
        }
        self.push_mask_mod(m);
    }
    #[inline]
    fn set_mask_mode(&mut self, mode: MaskMode) {
        let mut m = crate::values::MaskModifiers::empty();
        m.mode = Some(mode);
        self.push_mask_mod(m);
    }
    #[inline]
    fn set_mask_mode_list(&mut self, list: Vec<MaskMode>) {
        let mut m = crate::values::MaskModifiers::empty();
        if list.len() == 1 {
            m.mode = Some(list[0]);
        } else {
            m.mode = list.first().copied();
            m.mode_list = Some(Arc::from(list));
        }
        self.push_mask_mod(m);
    }
    #[inline]
    fn set_mask_origin(&mut self, o: MaskOrigin) {
        let mut m = crate::values::MaskModifiers::empty();
        m.origin = Some(o);
        self.push_mask_mod(m);
    }
    #[inline]
    fn set_mask_origin_list(&mut self, list: Vec<MaskOrigin>) {
        let mut m = crate::values::MaskModifiers::empty();
        if list.len() == 1 {
            m.origin = Some(list[0]);
        } else {
            m.origin = list.first().copied();
            m.origin_list = Some(Arc::from(list));
        }
        self.push_mask_mod(m);
    }
    #[inline]
    fn set_mask_clip_list(&mut self, list: Vec<MaskClip>) {
        let mut m = crate::values::MaskModifiers::empty();
        if list.len() == 1 {
            m.clip = Some(list[0]);
        } else {
            m.clip = list.first().copied();
            m.clip_list = Some(Arc::from(list));
        }
        self.push_mask_mod(m);
    }
    #[inline]
    fn set_mask_pos_preset(&mut self, p: BgPositionPreset) {
        let mut m = crate::values::MaskModifiers::empty();
        m.position = Some(bg_pos_preset_to_lengths(p));
        self.push_mask_mod(m);
    }
    #[inline]
    fn set_mask_pos_exprs(
        &mut self,
        x: crate::values::LengthExpr<OwnedStorage>,
        y: crate::values::LengthExpr<OwnedStorage>,
    ) {
        let mut m = crate::values::MaskModifiers::empty();
        m.position = Some((x, y));
        self.push_mask_mod(m);
    }
    #[inline]
    fn set_mask_position_list(
        &mut self,
        list: Vec<(
            crate::values::LengthExpr<OwnedStorage>,
            crate::values::LengthExpr<OwnedStorage>,
        )>,
    ) {
        let mut m = crate::values::MaskModifiers::empty();
        if list.len() == 1 {
            m.position = list.into_iter().next();
        } else {
            m.position = list.first().cloned();
            m.position_list = Some(Arc::from(list));
        }
        self.push_mask_mod(m);
    }
    #[inline]
    fn set_mask_repeat(&mut self, r: MaskRepeat) {
        let mut m = crate::values::MaskModifiers::empty();
        m.repeat = Some(r);
        self.push_mask_mod(m);
    }
    #[inline]
    fn set_mask_repeat_list(&mut self, list: Vec<MaskRepeat>) {
        let mut m = crate::values::MaskModifiers::empty();
        if list.len() == 1 {
            m.repeat = Some(list[0]);
        } else {
            m.repeat = list.first().copied();
            m.repeat_list = Some(Arc::from(list));
        }
        self.push_mask_mod(m);
    }
    #[inline]
    fn set_mask_size_preset(&mut self, p: BgSizePreset) {
        let mut m = crate::values::MaskModifiers::empty();
        m.size = Some(bg_size_preset_to_bg_size(p));
        self.push_mask_mod(m);
    }
    #[inline]
    fn set_mask_size_custom(&mut self, w: BgSizeDim, h: BgSizeDim) {
        let mut m = crate::values::MaskModifiers::empty();
        m.size = Some(bg_size_dims_to_bg_size(w, h));
        self.push_mask_mod(m);
    }
    #[inline]
    fn set_mask_size_list(&mut self, list: Vec<crate::BgSize>) {
        let mut m = crate::values::MaskModifiers::empty();
        if list.len() == 1 {
            m.size = Some(list[0]);
        } else {
            m.size = list.first().copied();
            m.size_list = Some(Arc::from(list));
        }
        self.push_mask_mod(m);
    }
    #[inline]
    fn set_mask_type(&mut self, t: MaskType) {
        let mut m = crate::values::MaskModifiers::empty();
        m.mask_type = Some(t);
        self.push_mask_mod(m);
    }
    #[inline]
    fn set_mask_none(&mut self) {
        self.push_base_order(PropValue::MaskImage(MaskImageDecl::none()), PropertyOrder::MASK_STOP_AXIS);
    }
    #[inline]
    fn set_mask_linear_angle(&mut self, deg: f32) {
        let mut s = MaskGradientSlots::empty();
        s.linear_angle = Some(deg);
        self.push_base_order(
            PropValue::MaskImage(MaskImageDecl::slots(s, false)),
            PropertyOrder::MASK_STOP_AXIS,
        );
    }
    #[inline]
    fn set_mask_radial(&mut self) {
        let mut s = MaskGradientSlots::empty();
        s.radial_explicit = true;
        self.push_base_order(
            PropValue::MaskImage(MaskImageDecl::slots(s, false)),
            PropertyOrder::MASK_STOP_AXIS,
        );
    }
    #[inline]
    fn set_mask_radial_shape(&mut self, shape: RadialShape) {
        let mut s = MaskGradientSlots::empty();
        s.radial_shape = Some(shape);
        self.push_base_order(
            PropValue::MaskImage(MaskImageDecl::slots(s, false)),
            PropertyOrder::MASK_STOP_AXIS,
        );
    }
    #[inline]
    fn set_mask_radial_extent(&mut self, extent: RadialExtent) {
        let mut s = MaskGradientSlots::empty();
        s.radial_extent = Some(extent);
        self.push_base_order(
            PropValue::MaskImage(MaskImageDecl::slots(s, false)),
            PropertyOrder::MASK_STOP_AXIS,
        );
    }
    #[inline]
    fn set_mask_radial_at(&mut self, x: BgCoord, y: BgCoord) {
        let mut s = MaskGradientSlots::empty();
        s.radial_at = Some((bg_coord_to_length_expr(x), bg_coord_to_length_expr(y)));
        self.push_base_order(
            PropValue::MaskImage(MaskImageDecl::slots(s, false)),
            PropertyOrder::MASK_STOP_AXIS,
        );
    }
    #[inline]
    fn set_mask_conic_angle(&mut self, deg: f32) {
        let mut s = MaskGradientSlots::empty();
        s.conic_angle = Some(deg);
        self.push_base_order(
            PropValue::MaskImage(MaskImageDecl::slots(s, false)),
            PropertyOrder::MASK_STOP_AXIS,
        );
    }
    #[inline]
    fn set_mask_stop_color(&mut self, mask: u8, is_to: bool, color: IssColor) {
        let mut s = MaskGradientSlots::empty();
        let make_stop = || {
            let mut es = MaskEdgeStopSpec::empty();
            if is_to {
                es.to_color = Some(ColorExpr::Solid(color));
            } else {
                es.from_color = Some(ColorExpr::Solid(color));
            }
            es
        };
        let edge_bits = mask & 0x0F;
        if edge_bits != 0 {
            for edge in 0..4usize {
                if (edge_bits & (1 << edge)) != 0 {
                    s.edge_stops[edge] = Some(make_stop());
                }
            }
        } else if (mask & (1 << 5)) != 0 {
            s.radial_stops = Some(make_stop());
        } else if (mask & (1 << 6)) != 0 {
            s.conic_stops = Some(make_stop());
        } else {
            s.linear_stops = Some(make_stop());
        }
        self.push_base_order(
            PropValue::MaskImage(MaskImageDecl::slots(s, false)),
            PropertyOrder::MASK_STOP_AXIS,
        );
    }
    #[inline]
    fn set_mask_stop_pos(&mut self, mask: u8, is_to: bool, is_px: bool, val: f32) {
        let mut s = MaskGradientSlots::empty();
        let pos = if is_px {
            LengthExpr::Px(val)
        } else {
            LengthExpr::Percent(val)
        };
        let make_stop = || {
            let mut es = MaskEdgeStopSpec::empty();
            if is_to {
                es.to_pos = Some(pos.clone());
            } else {
                es.from_pos = Some(pos.clone());
            }
            es
        };
        let edge_bits = mask & 0x0F;
        if edge_bits != 0 {
            for edge in 0..4usize {
                if (edge_bits & (1 << edge)) != 0 {
                    s.edge_stops[edge] = Some(make_stop());
                }
            }
        } else if (mask & (1 << 5)) != 0 {
            s.radial_stops = Some(make_stop());
        } else if (mask & (1 << 6)) != 0 {
            s.conic_stops = Some(make_stop());
        } else {
            s.linear_stops = Some(make_stop());
        }
        self.push_base_order(
            PropValue::MaskImage(MaskImageDecl::slots(s, false)),
            PropertyOrder::MASK_STOP_AXIS,
        );
    }
    #[inline]
    fn set_mask_image_decl(&mut self, decl: MaskImageDecl<OwnedStorage>) {
        self.push_base(PropValue::MaskImage(decl));
    }

    // --- Filters & Backdrop Filters ---

    #[inline]
    fn push_filter_slot(&mut self, slots: FilterSlots<OwnedStorage>, backdrop: bool) {
        let decl = FilterDecl::Slots {
            slots: Arc::new(slots),
            resets_prior: false,
        };
        if backdrop {
            self.push_base(PropValue::BackdropFilter(decl));
        } else {
            self.push_base(PropValue::Filter(decl));
        }
    }
    #[inline]
    fn set_filter_none(&mut self) {
        self.push_base(PropValue::Filter(FilterDecl::Explicit(
            FilterChainSpec::Concrete(Arc::from([] as [FilterOp; 0])),
        )));
    }
    #[inline]
    fn set_filter_blur(&mut self, px: f32) {
        let mut s = FilterSlots::empty();
        s.blur = Some(LengthExpr::Px(px));
        self.push_filter_slot(s, false);
    }
    #[inline]
    fn set_filter_blur_none(&mut self) {
        self.set_filter_blur(0.0);
    }
    #[inline]
    fn set_filter_brightness(&mut self, f: f32) {
        let mut s = FilterSlots::empty();
        s.brightness = Some(f);
        self.push_filter_slot(s, false);
    }
    #[inline]
    fn set_filter_contrast(&mut self, f: f32) {
        let mut s = FilterSlots::empty();
        s.contrast = Some(f);
        self.push_filter_slot(s, false);
    }
    #[inline]
    fn set_filter_drop_shadow(&mut self, p: DropShadowPreset) {
        let mut s = FilterSlots::empty();
        s.drop_shadow_preset = Some(p);
        self.push_filter_slot(s, false);
    }
    #[inline]
    fn set_filter_drop_shadow_color(&mut self, c: ShadowColor) {
        let mut s = FilterSlots::empty();
        s.drop_shadow_color = shadow_color_to_expr(c);
        self.push_filter_slot(s, false);
    }
    #[inline]
    fn set_filter_drop_shadow_alpha(&mut self, a: f32) {
        let mut s = FilterSlots::empty();
        s.drop_shadow_alpha = Some(a);
        self.push_filter_slot(s, false);
    }
    #[inline]
    fn set_filter_drop_shadow_custom(&mut self, cs: CompactShadow) {
        let mut s = FilterSlots::empty();
        s.drop_shadow = Some(DropShadowOp {
            offset_x: cs.dx(),
            offset_y: cs.dy(),
            blur_sigma: cs.blur(),
            color: cs.color,
        });
        self.push_filter_slot(s, false);
    }
    #[inline]
    fn set_filter_grayscale(&mut self, f: f32) {
        let mut s = FilterSlots::empty();
        s.grayscale = Some(f);
        self.push_filter_slot(s, false);
    }
    #[inline]
    fn set_filter_hue_rotate(&mut self, deg: f32) {
        let mut s = FilterSlots::empty();
        s.hue_rotate_deg = Some(deg);
        self.push_filter_slot(s, false);
    }
    #[inline]
    fn set_filter_invert(&mut self, f: f32) {
        let mut s = FilterSlots::empty();
        s.invert = Some(f);
        self.push_filter_slot(s, false);
    }
    #[inline]
    fn set_filter_saturate(&mut self, f: f32) {
        let mut s = FilterSlots::empty();
        s.saturate = Some(f);
        self.push_filter_slot(s, false);
    }
    #[inline]
    fn set_filter_sepia(&mut self, f: f32) {
        let mut s = FilterSlots::empty();
        s.sepia = Some(f);
        self.push_filter_slot(s, false);
    }
    #[inline]
    fn set_backdrop_filter_none(&mut self) {
        self.push_base(PropValue::BackdropFilter(FilterDecl::Explicit(
            FilterChainSpec::Concrete(Arc::from([] as [FilterOp; 0])),
        )));
    }
    #[inline]
    fn set_backdrop_blur(&mut self, px: f32) {
        let mut s = FilterSlots::empty();
        s.blur = Some(LengthExpr::Px(px));
        self.push_filter_slot(s, true);
    }
    #[inline]
    fn set_backdrop_blur_none(&mut self) {
        self.set_backdrop_blur(0.0);
    }
    #[inline]
    fn set_backdrop_brightness(&mut self, f: f32) {
        let mut s = FilterSlots::empty();
        s.brightness = Some(f);
        self.push_filter_slot(s, true);
    }
    #[inline]
    fn set_backdrop_contrast(&mut self, f: f32) {
        let mut s = FilterSlots::empty();
        s.contrast = Some(f);
        self.push_filter_slot(s, true);
    }
    #[inline]
    fn set_backdrop_grayscale(&mut self, f: f32) {
        let mut s = FilterSlots::empty();
        s.grayscale = Some(f);
        self.push_filter_slot(s, true);
    }
    #[inline]
    fn set_backdrop_hue_rotate(&mut self, deg: f32) {
        let mut s = FilterSlots::empty();
        s.hue_rotate_deg = Some(deg);
        self.push_filter_slot(s, true);
    }
    #[inline]
    fn set_backdrop_invert(&mut self, f: f32) {
        let mut s = FilterSlots::empty();
        s.invert = Some(f);
        self.push_filter_slot(s, true);
    }
    #[inline]
    fn set_backdrop_opacity(&mut self, f: f32) {
        let mut s = FilterSlots::empty();
        s.opacity = Some(f);
        self.push_filter_slot(s, true);
    }
    #[inline]
    fn set_backdrop_saturate(&mut self, f: f32) {
        let mut s = FilterSlots::empty();
        s.saturate = Some(f);
        self.push_filter_slot(s, true);
    }
    #[inline]
    fn set_backdrop_sepia(&mut self, f: f32) {
        let mut s = FilterSlots::empty();
        s.sepia = Some(f);
        self.push_filter_slot(s, true);
    }

    // --- Transforms & Compositor Hints ---

    #[inline]
    fn push_transform_slot(&mut self, slots: TransformSlots<OwnedStorage>) {
        self.push_base(PropValue::Transform(TransformDecl::Slots {
            slots: Arc::new(slots),
            resets_prior: false,
        }));
    }
    #[inline]
    fn set_clip_path(&mut self, shape: ClipShapeSpec<OwnedStorage>) {
        self.push_base(PropValue::ClipPath(ClipPathSpec(Arc::new(shape))));
    }
    #[inline]
    fn set_compositor_hint(&mut self, hint: CompositorHint) {
        self.push_base(PropValue::CompositorHint(hint));
    }

    #[inline]
    fn apply_glass(&mut self, preset: &str) -> bool {
        apply_glass_preset_sink(self, preset)
    }
}

/// Per-token canonical collector emitting `PropValue<OwnedStorage>` and `TokenRule<OwnedStorage>`.
struct SpecCollector {
    props: Vec<(PropValue<OwnedStorage>, DirMask, PropertyOrder)>,
    sub_variants: Vec<(Predicate<OwnedStorage>, PropValue<OwnedStorage>, DirMask, PropertyOrder)>,
    tokens: Vec<(TokenRef<OwnedStorage>, TokenExpr<OwnedStorage>)>,
}

impl SpecCollector {
    #[inline]
    fn new() -> Self {
        Self {
            props: Vec::with_capacity(4),
            sub_variants: Vec::new(),
            tokens: Vec::new(),
        }
    }

    #[inline]
    fn clear(&mut self) {
        self.props.clear();
        self.sub_variants.clear();
        self.tokens.clear();
    }
}

impl StyleSink for SpecCollector {
    #[inline]
    fn push_prop(&mut self, value: PropValue<OwnedStorage>, dir: DirMask, order: PropertyOrder) {
        self.props.push((value, dir, order));
    }

    #[inline]
    fn push_variant_prop(
        &mut self,
        predicate: Predicate<OwnedStorage>,
        value: PropValue<OwnedStorage>,
        dir: DirMask,
        order: PropertyOrder,
    ) {
        self.sub_variants.push((predicate, value, dir, order));
    }

    #[inline]
    fn push_token(&mut self, token: TokenRef<OwnedStorage>, value: TokenExpr<OwnedStorage>) {
        self.tokens.push((token, value));
    }
}

/// Category of an intra-string compile-time lint diagnostic emitted for `tw!("...")`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TwLintKind {
    /// Exact duplicate class token within the same `tw!("...")` literal (e.g. `p-4 p-4`).
    DuplicateClass,
    /// Utility whose declarations are completely overwritten by another utility in the same
    /// `tw!("...")` literal (e.g. `p-4 p-6`, `p-4! p-6`, `px-4 py-4 p-6`, `blur-sm blur-md`).
    ShadowedUtility,
}

/// Actionable diagnostic produced by [`parse_classes_spec_with_lints`] / [`lint_classes`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwLintDiagnostic {
    pub kind: TwLintKind,
    pub token: String,
    pub shadowed_by: Option<String>,
    pub message: String,
}

/// Parses a whitespace-separated list of Tailwind CSS v4 utility classes directly into a
/// canonical [`OwnedStyleSpec`].
pub fn parse_classes_spec(input: &str) -> Result<OwnedStyleSpec, ParseError> {
    parse_classes_spec_inner(input, None, false).map(|(spec, _)| spec)
}

/// Parses Tailwind CSS v4 utility classes with `@theme` token resolution directly into a
/// canonical [`OwnedStyleSpec`].
pub fn parse_classes_spec_with_theme(
    input: &str,
    theme: &crate::theme::IssTheme,
) -> Result<OwnedStyleSpec, ParseError> {
    parse_classes_spec_inner(input, Some(theme), false).map(|(spec, _)| spec)
}

/// Parses Tailwind CSS v4 utility classes into a canonical [`OwnedStyleSpec`] while also
/// collecting intra-string duplicate and shadowed/dead utility lint diagnostics.
pub fn parse_classes_spec_with_lints(
    input: &str,
) -> Result<(OwnedStyleSpec, Vec<TwLintDiagnostic>), ParseError> {
    parse_classes_spec_inner(input, None, true)
}

/// Parses Tailwind CSS v4 utility classes with `@theme` token resolution and intra-string
/// duplicate/shadowed utility lint diagnostics.
pub fn parse_classes_spec_with_theme_and_lints(
    input: &str,
    theme: &crate::theme::IssTheme,
) -> Result<(OwnedStyleSpec, Vec<TwLintDiagnostic>), ParseError> {
    parse_classes_spec_inner(input, Some(theme), true)
}

/// Runs intra-string duplicate and shadowed/dead utility lints over a Tailwind class string.
pub fn lint_classes(input: &str) -> Result<Vec<TwLintDiagnostic>, ParseError> {
    parse_classes_spec_with_lints(input).map(|(_, lints)| lints)
}

/// Parses a whitespace-separated list of Tailwind CSS v4 utility classes into an [`crate::IssStyle`].
pub fn parse_classes(input: &str) -> Result<crate::style::IssStyle, ParseError> {
    parse_classes_spec(input).map(crate::style::StyleSpec::from)
}

/// Parses Tailwind CSS v4 utility classes with custom `@theme` tokens into an [`crate::IssStyle`].
pub fn parse_classes_with_theme(
    input: &str,
    theme: &crate::theme::IssTheme,
) -> Result<crate::style::IssStyle, ParseError> {
    parse_classes_spec_with_theme(input, theme).map(crate::style::StyleSpec::from)
}

#[inline]
fn is_supported_runtime_arbitrary_state_or_attr(raw: &str) -> bool {
    let trimmed = raw.trim();
    let cleaned = trimmed.trim_start_matches(':');
    if SimpleState::from_name(cleaned).is_some() {
        return true;
    }
    if let Some(attr_inner) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        return attr_inner.starts_with("data-") || attr_inner.starts_with("aria-");
    }
    false
}

#[inline]
fn is_supported_runtime_arbitrary_variant(raw: &str) -> bool {
    let s = raw.trim();
    if s.contains("::")
        || s.starts_with("&>")
        || s.starts_with("& ")
        || s.starts_with("&~")
        || s.starts_with("&+")
    {
        return false;
    }
    if let Some(attr_rest) = s.strip_prefix("&[").and_then(|r| r.strip_suffix(']')) {
        return attr_rest.starts_with("data-") || attr_rest.starts_with("aria-");
    }
    if let Some(pseudo) = s.strip_prefix("&:") {
        return SimpleState::from_name(pseudo).is_some();
    }
    false
}

/// Audits an [`OwnedStyleSpec`] for arbitrary DOM selector variants that cannot evaluate in
/// Iced's runtime widget tree (e.g. `has-[.active]`, `in-[.dark]`, `not-[.open]`, `[&>div]`,
/// `[&_p]`), returning an actionable diagnostic instead of silently evaluating to `false`.
///
/// Genuinely supported runtime forms such as `has-[:checked]`, `has-[[data-state=open]]`,
/// `[&[data-state=open]]`, `[&:hover]`, `*:`, `**:`, `data-*`, and `aria-*` pass cleanly.
pub fn validate_runtime_selectors(spec: &OwnedStyleSpec) -> Result<(), ParseError> {
    let check_chain = |chain: &[SelectorAtom<OwnedStorage>]| -> Result<(), ParseError> {
        for atom in chain {
            match atom {
                SelectorAtom::HasArbitrary(raw)
                    if !is_supported_runtime_arbitrary_state_or_attr(raw) =>
                {
                    return Err(ParseError::invalid(
                        &format!("has-[{raw}]"),
                        "unsupported arbitrary DOM selector in tw!(): Iced has no CSS class/tag DOM tree (hint: use 'has-checked:', 'has-[:focus]:', 'has-data-[...]:', or 'has-aria-[...]:')",
                    ));
                }
                SelectorAtom::InArbitrary(raw)
                    if !is_supported_runtime_arbitrary_state_or_attr(raw) =>
                {
                    return Err(ParseError::invalid(
                        &format!("in-[{raw}]"),
                        "unsupported arbitrary DOM selector in tw!(): Iced has no CSS class/tag DOM tree (hint: use 'in-dark:', 'in-hover:', 'in-data-[...]:', or 'in-aria-[...]:')",
                    ));
                }
                SelectorAtom::NotArbitrary(raw)
                    if !is_supported_runtime_arbitrary_state_or_attr(raw) =>
                {
                    return Err(ParseError::invalid(
                        &format!("not-[{raw}]"),
                        "unsupported arbitrary DOM selector in tw!(): Iced has no CSS class/tag DOM tree (hint: use 'not-disabled:', 'not-[:checked]:', 'not-data-[...]:', or 'not-aria-[...]:')",
                    ));
                }
                SelectorAtom::GroupHasArbitrary { raw, .. }
                    if !is_supported_runtime_arbitrary_state_or_attr(raw) =>
                {
                    return Err(ParseError::invalid(
                        &format!("group-has-[{raw}]"),
                        "unsupported arbitrary DOM selector in tw!(): Iced has no CSS class/tag DOM tree (hint: use 'group-has-checked:', 'group-has-[:focus]:', or 'group-data-[...]:')",
                    ));
                }
                SelectorAtom::PeerHasArbitrary { raw, .. }
                    if !is_supported_runtime_arbitrary_state_or_attr(raw) =>
                {
                    return Err(ParseError::invalid(
                        &format!("peer-has-[{raw}]"),
                        "unsupported arbitrary DOM selector in tw!(): Iced has no CSS class/tag DOM tree (hint: use 'peer-has-checked:', 'peer-has-[:focus]:', or 'peer-data-[...]:')",
                    ));
                }
                SelectorAtom::Arbitrary(raw)
                    if !is_supported_runtime_arbitrary_variant(raw) =>
                {
                    return Err(ParseError::invalid(
                        &format!("[{raw}]"),
                        "unsupported arbitrary DOM selector variant in tw!(): Iced cannot match arbitrary CSS tag/combinator/pseudo-element selectors at runtime (hint: use '*:', '**:', '[&[data-...]]', '[&[aria-...]]', or standard state variants)",
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    };

    for rule in spec.rules.iter() {
        check_chain(&rule.predicate.chain)?;
    }
    for tok in spec.tokens.iter() {
        check_chain(&tok.predicate.chain)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LintSlotKey {
    Prop(crate::schema::PropId),
    SubSlot(crate::schema::PropId, u8),
    Token(crate::token::TokenId),
}

impl LintSlotKey {
    #[inline]
    fn prop_id(self) -> Option<crate::schema::PropId> {
        match self {
            Self::Prop(p) | Self::SubSlot(p, _) => Some(p),
            Self::Token(_) => None,
        }
    }
}

struct LintEntry {
    tok_idx: usize,
    predicate: Predicate<OwnedStorage>,
    dir: DirMask,
    key: LintSlotKey,
    overwrites_all: bool,
    tier: IntraTier,
    order: PropertyOrder,
}

fn push_prop_lint_slots(
    tok_idx: usize,
    predicate: &Predicate<OwnedStorage>,
    dir: DirMask,
    tier: IntraTier,
    order: PropertyOrder,
    value: &PropValue<OwnedStorage>,
    out: &mut Vec<LintEntry>,
) {
    let prop = value.prop_id();
    let mut emit = |key: LintSlotKey, overwrites_all: bool| {
        out.push(LintEntry {
            tok_idx,
            predicate: predicate.clone(),
            dir,
            key,
            overwrites_all,
            tier,
            order,
        });
    };

    match value {
        PropValue::Filter(decl) | PropValue::BackdropFilter(decl) => match decl {
            FilterDecl::Explicit(_) => emit(LintSlotKey::Prop(prop), true),
            FilterDecl::Slots {
                slots,
                resets_prior,
            } => {
                let flags = [
                    slots.blur.is_some(),
                    slots.brightness.is_some(),
                    slots.contrast.is_some(),
                    slots.grayscale.is_some(),
                    slots.hue_rotate_deg.is_some(),
                    slots.invert.is_some(),
                    slots.saturate.is_some(),
                    slots.sepia.is_some(),
                    slots.drop_shadow.is_some(),
                    slots.opacity.is_some(),
                ];
                let mut any = false;
                for (bit, set) in flags.iter().enumerate() {
                    if *set {
                        any = true;
                        emit(LintSlotKey::SubSlot(prop, bit as u8), *resets_prior);
                    }
                }
                if !any {
                    emit(LintSlotKey::Prop(prop), *resets_prior);
                }
            }
        },
        PropValue::Transform(decl) => match decl {
            TransformDecl::None | TransformDecl::Explicit(_) => {
                emit(LintSlotKey::Prop(prop), true);
            }
            TransformDecl::Slots {
                slots,
                resets_prior,
            } => {
                let flags = [
                    slots.translate_x.is_some(),
                    slots.translate_y.is_some(),
                    slots.translate_z.is_some(),
                    slots.rotate_x_deg.is_some(),
                    slots.rotate_y_deg.is_some(),
                    slots.rotate_z_deg.is_some(),
                    slots.scale_x.is_some(),
                    slots.scale_y.is_some(),
                    slots.scale_z.is_some(),
                    slots.skew_x_deg.is_some(),
                    slots.skew_y_deg.is_some(),
                ];
                let mut any = false;
                for (bit, set) in flags.iter().enumerate() {
                    if *set {
                        any = true;
                        emit(LintSlotKey::SubSlot(prop, bit as u8), *resets_prior);
                    }
                }
                if !any {
                    emit(LintSlotKey::Prop(prop), *resets_prior);
                }
            }
        },
        PropValue::BackgroundImage(decl) => {
            let mut any = false;
            match &decl.source {
                crate::values::BgImageSource::Unset => {}
                crate::values::BgImageSource::None | crate::values::BgImageSource::Explicit(_) => {
                    any = true;
                    emit(LintSlotKey::Prop(prop), true);
                }
                crate::values::BgImageSource::Slots {
                    slots,
                    resets_prior,
                } => {
                    let flags = [
                        slots.kind.is_some(),
                        slots.from.is_some(),
                        !matches!(slots.via, ViaSlot::Unset),
                        slots.to.is_some(),
                        slots.from_pos.is_some(),
                        slots.via_pos.is_some(),
                        slots.to_pos.is_some(),
                        slots.interp.is_some(),
                        slots.radial_shape.is_some(),
                        slots.radial_extent.is_some(),
                        slots.grad_at.is_some(),
                    ];
                    for (bit, set) in flags.iter().enumerate() {
                        if *set {
                            any = true;
                            emit(LintSlotKey::SubSlot(prop, bit as u8), *resets_prior);
                        }
                    }
                }
            }
            if let Some(ref m) = decl.modifiers {
                let mflags = [
                    m.size.is_some() || m.size_list.is_some(),
                    m.position.is_some() || m.position_list.is_some(),
                    m.repeat.is_some() || m.repeat_list.is_some(),
                    m.origin.is_some() || m.origin_list.is_some(),
                    m.attachment.is_some(),
                    m.blend.is_some() || m.blend_list.is_some(),
                ];
                for (bit, set) in mflags.iter().enumerate() {
                    if *set {
                        any = true;
                        emit(LintSlotKey::SubSlot(prop, (16 + bit) as u8), false);
                    }
                }
            }
            if !any {
                emit(LintSlotKey::Prop(prop), false);
            }
        }
        PropValue::MaskImage(decl) => {
            let mut any = false;
            match &decl.source {
                crate::values::MaskImageSource::Unset => {}
                crate::values::MaskImageSource::None
                | crate::values::MaskImageSource::Explicit(_) => {
                    any = true;
                    emit(LintSlotKey::Prop(prop), true);
                }
                crate::values::MaskImageSource::Slots {
                    slots,
                    resets_prior,
                } => {
                    let flags = [
                        slots.linear_angle.is_some(),
                        slots.linear_stops.is_some(),
                        slots.radial_explicit,
                        slots.radial_stops.is_some(),
                        slots.conic_angle.is_some(),
                        slots.conic_stops.is_some(),
                        slots.edge_stops[0].is_some(),
                        slots.edge_stops[1].is_some(),
                        slots.edge_stops[2].is_some(),
                        slots.edge_stops[3].is_some(),
                        slots.radial_shape.is_some(),
                        slots.radial_extent.is_some(),
                        slots.radial_at.is_some(),
                    ];
                    for (bit, set) in flags.iter().enumerate() {
                        if *set {
                            any = true;
                            emit(LintSlotKey::SubSlot(prop, bit as u8), *resets_prior);
                        }
                    }
                }
            }
            if let Some(ref m) = decl.modifiers {
                let mflags = [
                    m.mode.is_some() || m.mode_list.is_some(),
                    m.mask_type.is_some(),
                    m.composite.is_some() || m.composite_list.is_some(),
                    m.size.is_some() || m.size_list.is_some(),
                    m.position.is_some() || m.position_list.is_some(),
                    m.repeat.is_some() || m.repeat_list.is_some(),
                    m.origin.is_some() || m.origin_list.is_some(),
                    m.clip.is_some() || m.clip_list.is_some(),
                ];
                for (bit, set) in mflags.iter().enumerate() {
                    if *set {
                        any = true;
                        emit(LintSlotKey::SubSlot(prop, (16 + bit) as u8), false);
                    }
                }
            }
            if !any {
                emit(LintSlotKey::Prop(prop), false);
            }
        }
        PropValue::BoxShadow(decl) | PropValue::TextShadow(decl) => match decl {
            BoxShadowDecl::None | BoxShadowDecl::Explicit(_) => {
                emit(LintSlotKey::Prop(prop), true);
            }
            BoxShadowDecl::Slots {
                slots,
                resets_prior,
            } => {
                let flags = [
                    slots.outer_preset.is_some(),
                    slots.outer_color.is_some(),
                    slots.outer_alpha.is_some(),
                    slots.inset_preset.is_some(),
                    slots.inset_color.is_some(),
                    slots.inset_alpha.is_some(),
                ];
                let mut any = false;
                for (bit, set) in flags.iter().enumerate() {
                    if *set {
                        any = true;
                        emit(LintSlotKey::SubSlot(prop, bit as u8), *resets_prior);
                    }
                }
                if !any {
                    emit(LintSlotKey::Prop(prop), *resets_prior);
                }
            }
        },
        PropValue::Ring(r) => {
            let flags = [
                r.width.is_some(),
                r.color.is_some(),
                r.inset.is_some(),
                r.inset_width.is_some(),
                r.inset_color.is_some(),
            ];
            let mut any = false;
            for (bit, set) in flags.iter().enumerate() {
                if *set {
                    any = true;
                    emit(LintSlotKey::SubSlot(prop, bit as u8), false);
                }
            }
            if !any {
                emit(LintSlotKey::Prop(prop), false);
            }
        }
        PropValue::ScrollbarColor(sc) => match &**sc {
            crate::values::ScrollbarColorsSpec::Auto => emit(LintSlotKey::Prop(prop), true),
            crate::values::ScrollbarColorsSpec::Custom {
                thumb,
                track,
                resets_prior,
            } => {
                if *resets_prior {
                    emit(LintSlotKey::Prop(prop), true);
                } else {
                    if thumb.is_some() {
                        emit(LintSlotKey::SubSlot(prop, 0), false);
                    }
                    if track.is_some() {
                        emit(LintSlotKey::SubSlot(prop, 1), false);
                    }
                }
            }
        },
        PropValue::FontVariantNumeric(fvn) => {
            if fvn.resets_prior() {
                emit(LintSlotKey::Prop(prop), true);
            } else {
                let raw = fvn.resolved().0;
                for bit in 0..9u8 {
                    if (raw & (1 << bit)) != 0 {
                        emit(LintSlotKey::SubSlot(prop, bit), false);
                    }
                }
            }
        }
        PropValue::TextDecorationLine(_) => {
            emit(LintSlotKey::Prop(prop), true);
        }
        PropValue::TouchAction(ta) => {
            if ta.resets_prior() {
                emit(LintSlotKey::Prop(prop), true);
            } else {
                let raw = ta.resolved().0;
                for bit in 0..5u8 {
                    if (raw & (1 << bit)) != 0 {
                        emit(LintSlotKey::SubSlot(prop, bit), false);
                    }
                }
            }
        }
        _ => emit(LintSlotKey::Prop(prop), true),
    }
}

fn collect_shadowed_lints(
    tokens: &[&str],
    duplicate_indices: &[bool],
    entries: &[LintEntry],
    out: &mut Vec<TwLintDiagnostic>,
) {
    for (tok_idx, &tok_str) in tokens.iter().enumerate() {
        if duplicate_indices[tok_idx] {
            continue;
        }
        let mut emitted_any = false;
        let mut all_overwritten = true;
        let mut last_winner: Option<usize> = None;

        for a in entries.iter().filter(|e| e.tok_idx == tok_idx) {
            emitted_any = true;
            for dir_bit in [DirMask::Ltr as u8, DirMask::Rtl as u8] {
                if (a.dir as u8 & dir_bit) == 0 {
                    continue;
                }
                let mut beaten_by: Option<usize> = None;
                for b in entries {
                    if b.tok_idx == a.tok_idx || tokens[b.tok_idx] == tok_str {
                        continue;
                    }
                    if b.predicate != a.predicate || (b.dir as u8 & dir_bit) == 0 {
                        continue;
                    }
                    let same_slot = b.key == a.key
                        || (b.overwrites_all
                            && b.key.prop_id().is_some()
                            && b.key.prop_id() == a.key.prop_id());
                    if !same_slot {
                        continue;
                    }
                    if (b.tier, b.order, b.tok_idx) > (a.tier, a.order, a.tok_idx) {
                        beaten_by = Some(b.tok_idx);
                    }
                }
                if let Some(winner) = beaten_by {
                    last_winner = Some(winner);
                } else {
                    all_overwritten = false;
                    break;
                }
            }
            if !all_overwritten {
                break;
            }
        }

        if emitted_any && all_overwritten {
            let winner_str = last_winner.map(|i| tokens[i].to_owned());
            let message = match &winner_str {
                Some(w) => format!(
                    "dead/shadowed utility '{tok_str}' in tw!() is completely overwritten by '{w}'"
                ),
                None => format!("dead/shadowed utility '{tok_str}' in tw!()"),
            };
            out.push(TwLintDiagnostic {
                kind: TwLintKind::ShadowedUtility,
                token: tok_str.to_owned(),
                shadowed_by: winner_str,
                message,
            });
        }
    }
}

fn intersect_dir(outer: DirMask, inner: DirMask) -> Option<DirMask> {
    match (outer as u8) & (inner as u8) {
        0b01 => Some(DirMask::Ltr),
        0b10 => Some(DirMask::Rtl),
        0b11 => Some(DirMask::Both),
        _ => None,
    }
}

fn combine_predicates(
    outer: &Predicate<OwnedStorage>,
    inner: &Predicate<OwnedStorage>,
) -> Predicate<OwnedStorage> {
    let mut chain: Vec<SelectorAtom<OwnedStorage>> = outer.chain.iter().cloned().collect();
    chain.extend(inner.chain.iter().cloned());
    Predicate {
        specificity: outer.specificity.saturating_add(inner.specificity),
        vp_min_q: outer.vp_min_q.max(inner.vp_min_q),
        vp_max_q: outer.vp_max_q.max(inner.vp_max_q),
        cq_min_q: outer.cq_min_q.max(inner.cq_min_q),
        cq_max_q: outer.cq_max_q.max(inner.cq_max_q),
        media_flags: outer.media_flags | inner.media_flags,
        state_band: outer.state_band.max(inner.state_band),
        state_subrank: outer.state_subrank.max(inner.state_subrank),
        state_mask: outer.state_mask.union(inner.state_mask),
        chain: Arc::from(chain),
    }
}

fn parse_classes_spec_inner(
    input: &str,
    theme: Option<&crate::theme::IssTheme>,
    collect_lints: bool,
) -> Result<(OwnedStyleSpec, Vec<TwLintDiagnostic>), ParseError> {
    let mut raw_rules: Vec<RawTwRule> = Vec::new();
    let mut raw_tokens: Vec<TokenRule<OwnedStorage>> = Vec::new();
    let mut markers = SelectorMarkers::empty();
    let mut collector = SpecCollector::new();
    let mut lints: Vec<TwLintDiagnostic> = Vec::new();
    let mut seen_tokens: Vec<&str> = Vec::new();
    let mut duplicate_indices: Vec<bool> = Vec::new();
    let mut lint_entries: Vec<LintEntry> = Vec::new();

    for (tok_idx, token) in input.split_whitespace().enumerate() {
        if collect_lints {
            let is_dup = seen_tokens.contains(&token);
            if is_dup {
                lints.push(TwLintDiagnostic {
                    kind: TwLintKind::DuplicateClass,
                    token: token.to_owned(),
                    shadowed_by: Some(token.to_owned()),
                    message: format!("duplicate utility class '{token}' in tw!()"),
                });
            }
            seen_tokens.push(token);
            duplicate_indices.push(is_dup);
        }

        let (predicate, outer_dir, util, tier) = parse_token_header(token)?;

        if predicate.is_base()
            && outer_dir == DirMask::Both
            && tier == IntraTier::Normal
            && selectors::try_apply_selector_marker(&mut markers, util)
        {
            continue;
        }

        collector.clear();
        if let Some(name) = util.strip_prefix("@container/") {
            if !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                collector.push_base(PropValue::ContainerType(ContainerType::InlineSize));
                collector.push_base(PropValue::ContainerName(ContainerNameSpec(Some(Arc::from(
                    name,
                )))));
                if predicate.is_base() {
                    markers.container_type = ContainerType::InlineSize;
                    markers.container_name = Some(Arc::from(name));
                }
            } else {
                return Err(ParseError::unknown(token));
            }
        } else if let Err(err) = apply_base_token(&mut collector, util, token) {
            if let Some(th) = theme {
                collector.clear();
                if !theme_vars::try_apply_named_theme_token(&mut collector, util, token, th)? {
                    return Err(err);
                }
            } else {
                return Err(err);
            }
        }

        if util == "@container" {
            collector.push_base(PropValue::ContainerName(ContainerNameSpec(None)));
            if predicate.is_base() {
                markers.container_type = ContainerType::InlineSize;
                markers.container_name = None;
            }
        } else if util == "@container-normal" {
            collector.push_base(PropValue::ContainerName(ContainerNameSpec(None)));
            if predicate.is_base() {
                markers.container_type = ContainerType::Normal;
                markers.container_name = None;
            }
        }

        for (value, prop_dir, order) in collector.props.drain(..) {
            if let Some(dir) = intersect_dir(outer_dir, prop_dir) {
                if collect_lints {
                    push_prop_lint_slots(
                        tok_idx,
                        &predicate,
                        dir,
                        tier,
                        order,
                        &value,
                        &mut lint_entries,
                    );
                }
                let prop = value.prop_id();
                raw_rules.push(RawTwRule {
                    predicate: predicate.clone(),
                    dir,
                    prop,
                    tier,
                    order,
                    value,
                });
            }
        }
        for (sub_pred, value, prop_dir, order) in collector.sub_variants.drain(..) {
            if let Some(dir) = intersect_dir(outer_dir, prop_dir) {
                let combined = combine_predicates(&predicate, &sub_pred);
                if collect_lints {
                    push_prop_lint_slots(
                        tok_idx,
                        &combined,
                        dir,
                        tier,
                        order,
                        &value,
                        &mut lint_entries,
                    );
                }
                let prop = value.prop_id();
                raw_rules.push(RawTwRule {
                    predicate: combined,
                    dir,
                    prop,
                    tier,
                    order,
                    value,
                });
            }
        }
        for (tok_ref, tok_expr) in collector.tokens.drain(..) {
            if collect_lints {
                lint_entries.push(LintEntry {
                    tok_idx,
                    predicate: predicate.clone(),
                    dir: outer_dir,
                    key: LintSlotKey::Token(tok_ref.id),
                    overwrites_all: true,
                    tier,
                    order: PropertyOrder(0),
                });
            }
            raw_tokens.push(TokenRule {
                predicate: predicate.clone(),
                dir: outer_dir,
                token: tok_ref,
                tier,
                value: tok_expr,
            });
        }
    }

    if collect_lints {
        collect_shadowed_lints(&seen_tokens, &duplicate_indices, &lint_entries, &mut lints);
    }

    Ok((canonicalize_intra_tw(raw_rules, raw_tokens, markers), lints))
}

pub(super) fn is_known_variant_prefix(prefix: &str) -> bool {
    matches!(
        prefix,
        "sm" | "md"
            | "lg"
            | "xl"
            | "2xl"
            | "dark"
            | "hover"
            | "active"
            | "focus"
            | "focus-visible"
            | "disabled"
    ) || selectors::parse_extended_variant_prefix(prefix).is_some()
}

fn parse_token_header(
    raw_token: &str,
) -> Result<(Predicate<OwnedStorage>, DirMask, &str, IntraTier), ParseError> {
    let mut pred = Predicate::base();
    let mut dir = DirMask::Both;
    let mut chain: Vec<SelectorAtom<OwnedStorage>> = Vec::new();
    let mut seen_basic_mask: u16 = 0;
    let mut rest = raw_token;
    let mut variant_budget = ParseBudget::with_fuel(MAX_VARIANT_STEPS);

    while let Some((prefix, next)) = split_variant_colon(rest) {
        if variant_budget.tick().is_none() {
            return Err(ParseError::invalid(
                raw_token,
                "too many stacked variant prefixes",
            ));
        }
        if next.is_empty() {
            return Err(ParseError::unknown(raw_token));
        }

        let after_combinator = chain
            .iter()
            .any(|a| matches!(a, SelectorAtom::DirectChild | SelectorAtom::AllDescendants));

        match prefix {
            "sm" | "md" | "lg" | "xl" | "2xl" => {
                let (bit, px) = match prefix {
                    "sm" => (1u16 << 0, Breakpoint::SM_PX),
                    "md" => (1u16 << 1, Breakpoint::MD_PX),
                    "lg" => (1u16 << 2, Breakpoint::LG_PX),
                    "xl" => (1u16 << 3, Breakpoint::XL_PX),
                    _ => (1u16 << 4, Breakpoint::XXL_PX),
                };
                if (seen_basic_mask & bit) != 0 {
                    return Err(ParseError::unknown(raw_token));
                }
                seen_basic_mask |= bit;
                pred = pred.with_vp_min_px(px);
            }
            "dark" => {
                if after_combinator {
                    chain.push(SelectorAtom::SelfState(SimpleState::Dark));
                    pred.specificity = pred.specificity.saturating_add(1);
                } else {
                    if (seen_basic_mask & (1 << 5)) != 0 {
                        return Err(ParseError::unknown(raw_token));
                    }
                    seen_basic_mask |= 1 << 5;
                    pred = pred.with_dark();
                }
            }
            "hover" | "active" | "focus" | "focus-visible" | "disabled" => {
                if after_combinator {
                    let st = match prefix {
                        "hover" => SimpleState::Hover,
                        "active" => SimpleState::Active,
                        "focus" => SimpleState::Focus,
                        "focus-visible" => SimpleState::FocusVisible,
                        _ => SimpleState::Disabled,
                    };
                    chain.push(SelectorAtom::SelfState(st));
                    pred.specificity = pred.specificity.saturating_add(1);
                } else {
                    let (bit, flag) = match prefix {
                        "hover" => (1u16 << 6, NodeStateFlags::HOVER),
                        "active" => (1u16 << 7, NodeStateFlags::ACTIVE),
                        "focus" => (1u16 << 8, NodeStateFlags::FOCUS),
                        "focus-visible" => (1u16 << 9, NodeStateFlags::FOCUS_VISIBLE),
                        _ => (1u16 << 10, NodeStateFlags::DISABLED),
                    };
                    if (seen_basic_mask & bit) != 0 {
                        return Err(ParseError::unknown(raw_token));
                    }
                    seen_basic_mask |= bit;
                    pred = pred.with_state(flag);
                }
            }
            _ => {
                let Some(ext) = selectors::parse_extended_variant_prefix(prefix) else {
                    return Err(ParseError::unknown(raw_token));
                };
                match ext {
                    ParsedExtendedVariant::VpMin(px) => {
                        pred = pred.with_vp_min_px(px);
                    }
                    ParsedExtendedVariant::VpMax(px) => {
                        pred = pred.with_vp_max_px(px);
                    }
                    ParsedExtendedVariant::CqMin { px, name } => {
                        if name.is_none() {
                            pred = pred.with_cq_min_px(px);
                        } else {
                            let px_q = (px.max(0.0) * 2.0).round() as u16;
                            chain.push(SelectorAtom::ContainerMin { px_q, name });
                        }
                    }
                    ParsedExtendedVariant::CqMax { px, name } => {
                        if name.is_none() {
                            pred = pred.with_cq_max_px(px);
                        } else {
                            let px_q = u16::MAX.saturating_sub((px.max(0.0) * 2.0).round() as u16);
                            chain.push(SelectorAtom::ContainerMax { px_q, name });
                        }
                    }
                    ParsedExtendedVariant::Media(m) => match m {
                        MediaPref::Rtl => dir = DirMask::Rtl,
                        MediaPref::Ltr => dir = DirMask::Ltr,
                        MediaPref::MotionReduce => pred.media_flags |= MediaFlags::MOTION_REDUCE,
                        MediaPref::MotionSafe => pred.media_flags |= MediaFlags::MOTION_SAFE,
                        MediaPref::ContrastMore => pred.media_flags |= MediaFlags::CONTRAST_MORE,
                        MediaPref::ContrastLess => pred.media_flags |= MediaFlags::CONTRAST_LESS,
                        MediaPref::ForcedColors => pred.media_flags |= MediaFlags::FORCED_COLORS,
                        other => chain.push(SelectorAtom::Media(other)),
                    },
                    ParsedExtendedVariant::Atom(atom) => {
                        let tmp = Predicate::base().with_atom(atom.clone());
                        pred.specificity = pred.specificity.saturating_add(tmp.specificity);
                        pred.state_band = pred.state_band.max(tmp.state_band);
                        pred.state_subrank = pred.state_subrank.max(tmp.state_subrank);
                        chain.push(atom);
                    }
                }
            }
        }
        rest = next;
    }

    if !chain.is_empty() {
        pred.chain = Arc::from(chain);
    }

    let (tier, util) = if let Some(stripped) = rest.strip_suffix('!') {
        if stripped.is_empty() || stripped.starts_with('!') || stripped.ends_with('!') {
            return Err(ParseError::unknown(raw_token));
        }
        (IntraTier::Important, stripped)
    } else if let Some(stripped) = rest.strip_prefix('!') {
        if stripped.is_empty() || stripped.starts_with('!') || stripped.ends_with('!') {
            return Err(ParseError::unknown(raw_token));
        }
        (IntraTier::Important, stripped)
    } else {
        (IntraTier::Normal, rest)
    };

    Ok((pred, dir, util, tier))
}

/// Applies ISS Desktop Extension glass presets directly into canonical `PropValue` declarations.
pub(crate) fn apply_glass_preset_sink<T: StyleSink + ?Sized>(sink: &mut T, preset: &str) -> bool {
    let hover = Predicate::base().with_state(NodeStateFlags::HOVER);
    let focus = Predicate::base().with_state(NodeStateFlags::FOCUS);
    let disabled = Predicate::base().with_state(NodeStateFlags::DISABLED);

    match preset {
        "glass-sheet-dark" => {
            sink.set_bg(IssColor::rgba(8, 10, 18, 143));
            true
        }
        "glass-sheet-light" => {
            sink.set_bg(IssColor::rgba(255, 255, 255, 6));
            true
        }
        "glass-sidebar" => {
            sink.set_bg(IssColor::rgba(4, 6, 14, 87));
            sink.set_border_radius_corners([Some(16.0); 4]);
            true
        }
        "glass-pane-dark" => {
            sink.set_bg(IssColor::rgba(220, 228, 255, 8));
            sink.set_border_radius_corners([Some(16.0); 4]);
            true
        }
        "glass-pane-light" => {
            sink.set_bg(IssColor::rgba(255, 255, 255, 29));
            sink.set_border_radius_corners([Some(16.0); 4]);
            true
        }
        "glass-card-dark" => {
            sink.set_bg(IssColor::rgba(220, 228, 255, 10));
            sink.set_border_widths(Some(1.0), Some(1.0), Some(1.0), Some(1.0));
            sink.set_border_color(IssColor::rgba(255, 255, 255, 26));
            sink.set_border_radius_corners([Some(12.0); 4]);
            true
        }
        "glass-card-light" => {
            sink.set_bg(IssColor::rgba(255, 255, 255, 36));
            sink.set_border_widths(Some(1.0), Some(1.0), Some(1.0), Some(1.0));
            sink.set_border_color(IssColor::rgba(20, 20, 26, 23));
            sink.set_border_radius_corners([Some(12.0); 4]);
            true
        }
        "glass-input-dark" => {
            sink.set_bg(IssColor::rgba(6, 8, 14, 87));
            sink.set_border_widths(Some(1.0), Some(1.0), Some(1.0), Some(1.0));
            sink.set_border_color(IssColor::rgba(255, 255, 255, 36));
            sink.set_border_radius_corners([Some(10.0); 4]);
            sink.set_text_color(IssColor::rgba(245, 245, 248, 255));
            push_variant_bg_and_border(
                sink,
                &hover,
                IssColor::rgba(6, 8, 14, 107),
                IssColor::rgba(255, 255, 255, 56),
                None,
            );
            push_variant_bg_and_border(
                sink,
                &focus,
                IssColor::rgba(6, 8, 14, 122),
                IssColor::rgba(245, 224, 39, 166),
                Some(1.25),
            );
            push_variant_bg_and_border(
                sink,
                &disabled,
                IssColor::rgba(6, 8, 14, 56),
                IssColor::rgba(255, 255, 255, 20),
                None,
            );
            true
        }
        "glass-input-light" => {
            sink.set_bg(IssColor::rgba(255, 255, 255, 46));
            sink.set_border_widths(Some(1.0), Some(1.0), Some(1.0), Some(1.0));
            sink.set_border_color(IssColor::rgba(20, 20, 26, 31));
            sink.set_border_radius_corners([Some(10.0); 4]);
            sink.set_text_color(IssColor::rgba(20, 20, 26, 255));
            push_variant_bg_and_border(
                sink,
                &hover,
                IssColor::rgba(255, 255, 255, 71),
                IssColor::rgba(20, 20, 26, 46),
                None,
            );
            push_variant_bg_and_border(
                sink,
                &focus,
                IssColor::rgba(255, 255, 255, 92),
                IssColor::rgba(20, 20, 26, 66),
                None,
            );
            push_variant_bg_and_border(
                sink,
                &disabled,
                IssColor::rgba(255, 255, 255, 31),
                IssColor::rgba(20, 20, 26, 20),
                None,
            );
            true
        }
        _ => false,
    }
}

fn push_variant_bg_and_border<T: StyleSink + ?Sized>(
    sink: &mut T,
    pred: &Predicate<OwnedStorage>,
    bg: IssColor,
    border_col: IssColor,
    border_w: Option<f32>,
) {
    sink.push_variant_prop(
        pred.clone(),
        PropValue::BackgroundColor(ColorExpr::Solid(bg)),
        DirMask::Both,
        PropertyOrder::BG_COLOR,
    );
    let bc = ColorExpr::Solid(border_col);
    for pv in [
        PropValue::BorderTopColor(bc.clone()),
        PropValue::BorderRightColor(bc.clone()),
        PropValue::BorderBottomColor(bc.clone()),
        PropValue::BorderLeftColor(bc),
    ] {
        sink.push_variant_prop(pred.clone(), pv, DirMask::Both, PropertyOrder::BORDER_COLOR_ALL);
    }
    if let Some(w) = border_w {
        for pv in [
            PropValue::BorderTopWidth(LengthExpr::Px(w)),
            PropValue::BorderRightWidth(LengthExpr::Px(w)),
            PropValue::BorderBottomWidth(LengthExpr::Px(w)),
            PropValue::BorderLeftWidth(LengthExpr::Px(w)),
        ] {
            sink.push_variant_prop(pred.clone(), pv, DirMask::Both, PropertyOrder::BORDER_WIDTH_ALL);
        }
    }
}

fn apply_base_token<T: StyleSink>(
    style: &mut T,
    token: &str,
    raw_token: &str,
) -> Result<(), ParseError> {
    if token.starts_with('[')
        && token.ends_with(']')
        && arbitrary_props::try_apply_arbitrary_property(style, token, raw_token)?
    {
        return Ok(());
    }

    if (token.contains("(--")
        || token.contains("var(--")
        || token.contains(":--")
        || token.contains('['))
        && theme_vars::try_apply_theme_var_token(style, token, raw_token)?
    {
        return Ok(());
    }

    if style.apply_glass(token) {
        return Ok(());
    }

    if keywords_layout::try_apply_layout_keyword(style, token) {
        return Ok(());
    }

    if keywords_visual::try_apply_visual_keyword(style, token) {
        return Ok(());
    }

    if layout::try_apply_layout_grid_prefix(style, token, raw_token)? {
        return Ok(());
    }

    let (neg_offset, pos_tok) = match token.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, token),
    };

    if visual::try_apply_signed_effects_and_bg_prefix(style, token, pos_tok, neg_offset, raw_token)?
    {
        return Ok(());
    }

    if layout::try_apply_spacing_sizing_offset_prefix(style, token, pos_tok, neg_offset, raw_token)?
    {
        return Ok(());
    }

    if visual::try_apply_bg_border_outline_prefix(style, token, raw_token)? {
        return Ok(());
    }

    if typography::try_apply_typography_prefix(style, token, raw_token)? {
        return Ok(());
    }

    if filters::try_apply_filter_token(style, token, raw_token)? {
        return Ok(());
    }

    if transforms::try_apply_table_transform_token(style, token, raw_token)? {
        return Ok(());
    }

    if motion::try_apply_motion_svg_a11y_token(style, token, raw_token)? {
        return Ok(());
    }

    if interactivity::try_apply_interactivity_token(style, token, raw_token)? {
        return Ok(());
    }

    Err(ParseError::unknown(raw_token))
}
