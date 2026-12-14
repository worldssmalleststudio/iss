//! Typed Rust builder surface directly over the canonical [`IssStyle`] ([`StyleSpec`]) and
//! [`PropValue`] schema.
//!
//! Both base styles ([`IssStyle`]) and conditional variant closures (`.sm(|s| ...)`,
//! `.md(|s| ...)`, `.dark(|s| ...)`, `.hover(|s| ...)`, etc. via [`VariantBuilder`]) emit
//! typed [`PropValue<OwnedStorage>`] declarations directly into [`StyleSpec`].

use std::sync::Arc;

use crate::color::IssColor;
use crate::schema::PropValue;
use crate::storage::OwnedStorage;
use crate::style::{
    predicate_from_variant_key, DirMask, IntraTier, IssLength, IssOffset, IssStyle, MediaFlags,
    Predicate, Rule, SelectorAtom, StyleSpec, VariantKey,
};
use crate::values::{
    BgGradientSlots, BgImageDecl, BoxShadowDecl, BoxShadowSlots, ColorExpr, FilterDecl,
    FilterSlots, GridTemplateSpec, GridTrackBoundSpec, GridTrackSpec, LengthExpr,
    MaskEdgeStopSpec, MaskGradientSlots, MaskImageDecl, OffsetExpr, RingDecl, SizeExpr,
    TransformDecl, TransformSlots,
};

pub(super) fn iss_length_to_size_expr(len: IssLength) -> SizeExpr<OwnedStorage> {
    match len {
        IssLength::Px(v) => SizeExpr::Length(LengthExpr::Px(v)),
        IssLength::Full => SizeExpr::Length(LengthExpr::Percent(100.0)),
        IssLength::Auto => SizeExpr::Auto,
                IssLength::Fraction(n, d) => {
            if d == 0 {
                SizeExpr::Auto
            } else {
                SizeExpr::Length(LengthExpr::Percent((f32::from(n) / f32::from(d)) * 100.0))
            }
        }
        IssLength::Percent(p) => SizeExpr::Length(LengthExpr::Percent(p)),
        IssLength::MinContent => SizeExpr::MinContent,
        IssLength::MaxContent => SizeExpr::MaxContent,
        IssLength::FitContent => SizeExpr::FitContent,
        IssLength::Screen => {
            SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Vw, 100.0))
        }
        IssLength::Svw => {
            SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Svw, 100.0))
        }
        IssLength::Lvw => {
            SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Lvw, 100.0))
        }
        IssLength::Dvw => {
            SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Dvw, 100.0))
        }
        IssLength::Svh => {
            SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Svh, 100.0))
        }
        IssLength::Lvh => {
            SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Lvh, 100.0))
        }
        IssLength::Dvh => {
            SizeExpr::Length(LengthExpr::Viewport(crate::values::ViewportUnit::Dvh, 100.0))
        }
                        IssLength::Ch(v) => SizeExpr::Ch(v),
        IssLength::CalcLinear(pct, px) => SizeExpr::Length(LengthExpr::Linear {
            pct: f32::from(pct) / 16.0,
            px: f32::from(px) / 16.0,
        }),
    }
}

pub(super) fn iss_offset_to_offset_expr(off: IssOffset) -> OffsetExpr<OwnedStorage> {
    match off {
        IssOffset::Px(v) => OffsetExpr::Length(LengthExpr::Px(v)),
        IssOffset::Auto => OffsetExpr::Auto,
        IssOffset::Fraction(n, d) => {
            if d == 0 {
                OffsetExpr::Auto
            } else {
                OffsetExpr::Length(LengthExpr::Percent((f32::from(n) / f32::from(d)) * 100.0))
            }
        }
            }
}

pub(super) fn grid_track_to_spec(t: crate::style::GridTrack) -> GridTrackSpec<OwnedStorage> {
    use crate::style::{GridTrack, GridTrackBound};
    let bound = |b: GridTrackBound| match b {
        GridTrackBound::Auto => GridTrackBoundSpec::Auto,
        GridTrackBound::MinContent => GridTrackBoundSpec::MinContent,
        GridTrackBound::MaxContent => GridTrackBoundSpec::MaxContent,
        GridTrackBound::Px(v) => GridTrackBoundSpec::Length(LengthExpr::Px(v)),
        GridTrackBound::Percent(v) => GridTrackBoundSpec::Length(LengthExpr::Percent(v)),
        GridTrackBound::Fr(v) => GridTrackBoundSpec::Fr(v),
    };
    match t {
        GridTrack::Auto => GridTrackSpec::Auto,
        GridTrack::MinContent => GridTrackSpec::MinContent,
        GridTrack::MaxContent => GridTrackSpec::MaxContent,
        GridTrack::Px(v) => GridTrackSpec::Length(LengthExpr::Px(v)),
        GridTrack::Percent(v) => GridTrackSpec::Length(LengthExpr::Percent(v)),
        GridTrack::Fr(v) => GridTrackSpec::Fr(v),
        GridTrack::MinMax(a, b) => GridTrackSpec::MinMax {
            min: bound(a),
            max: bound(b),
        },
    }
}

pub(super) fn grid_template_to_spec(tpl: crate::style::GridTemplate) -> GridTemplateSpec<OwnedStorage> {
    match tpl {
        crate::style::GridTemplate::None => GridTemplateSpec::None,
        crate::style::GridTemplate::Subgrid => GridTemplateSpec::Subgrid,
        crate::style::GridTemplate::RepeatEqual(n) => GridTemplateSpec::RepeatEqual(u16::from(n)),
        crate::style::GridTemplate::Tracks { tracks, len } => {
            let v: Vec<GridTrackSpec<OwnedStorage>> = tracks
                .iter()
                .take(len as usize)
                .map(|ct| grid_track_to_spec(ct.to_track()))
                .collect();
            GridTemplateSpec::Tracks(Arc::from(v))
        }
    }
}

pub(super) fn bg_coord_to_len(c: crate::style::BgCoord) -> LengthExpr<OwnedStorage> {
    match c {
        crate::style::BgCoord::Px(v) => LengthExpr::Px(v),
        crate::style::BgCoord::Percent(v) => LengthExpr::Percent(v),
    }
}

pub(super) fn bg_pos_preset_to_lens(
    p: crate::style::BgPositionPreset,
) -> (LengthExpr<OwnedStorage>, LengthExpr<OwnedStorage>) {
    use crate::style::BgPositionPreset;
    match p {
        BgPositionPreset::TopLeft => (LengthExpr::Percent(0.0), LengthExpr::Percent(0.0)),
        BgPositionPreset::Top => (LengthExpr::Percent(50.0), LengthExpr::Percent(0.0)),
        BgPositionPreset::TopRight => (LengthExpr::Percent(100.0), LengthExpr::Percent(0.0)),
        BgPositionPreset::Left => (LengthExpr::Percent(0.0), LengthExpr::Percent(50.0)),
        BgPositionPreset::Center => (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0)),
        BgPositionPreset::Right => (LengthExpr::Percent(100.0), LengthExpr::Percent(50.0)),
        BgPositionPreset::BottomLeft => (LengthExpr::Percent(0.0), LengthExpr::Percent(100.0)),
        BgPositionPreset::Bottom => (LengthExpr::Percent(50.0), LengthExpr::Percent(100.0)),
        BgPositionPreset::BottomRight => (LengthExpr::Percent(100.0), LengthExpr::Percent(100.0)),
    }
}

pub(super) trait SpecBuilderSink {
    fn push_prop(&mut self, value: PropValue<OwnedStorage>);
    fn push_dir_prop(&mut self, dir: DirMask, value: PropValue<OwnedStorage>);
    fn push_variant_prop(&mut self, key: VariantKey, value: PropValue<OwnedStorage>);
    fn push_token_rule(
        &mut self,
        token: crate::token::TokenRef<OwnedStorage>,
        value: crate::token::TokenExpr<OwnedStorage>,
    );

    #[inline]
    fn push_pad(&mut self, mask: u8, px: f32) {
        let l = LengthExpr::Px(px);
        if (mask & 0b0001) != 0 {
            self.push_prop(PropValue::PaddingTop(l.clone()));
        }
        if (mask & 0b0010) != 0 {
            self.push_prop(PropValue::PaddingRight(l.clone()));
        }
        if (mask & 0b0100) != 0 {
            self.push_prop(PropValue::PaddingBottom(l.clone()));
        }
        if (mask & 0b1000) != 0 {
            self.push_prop(PropValue::PaddingLeft(l));
        }
    }

    #[inline]
    fn push_pad_len(&mut self, mask: u8, l: LengthExpr<OwnedStorage>) {
        if (mask & 0b0001) != 0 {
            self.push_prop(PropValue::PaddingTop(l.clone()));
        }
        if (mask & 0b0010) != 0 {
            self.push_prop(PropValue::PaddingRight(l.clone()));
        }
        if (mask & 0b0100) != 0 {
            self.push_prop(PropValue::PaddingBottom(l.clone()));
        }
        if (mask & 0b1000) != 0 {
            self.push_prop(PropValue::PaddingLeft(l));
        }
    }

    #[inline]
    fn push_pad_logical(&mut self, mask: u8, px: f32) {
        let l = LengthExpr::Px(px);
        if (mask & 0b01) != 0 {
            self.push_dir_prop(DirMask::Ltr, PropValue::PaddingLeft(l.clone()));
            self.push_dir_prop(DirMask::Rtl, PropValue::PaddingRight(l.clone()));
        }
        if (mask & 0b10) != 0 {
            self.push_dir_prop(DirMask::Ltr, PropValue::PaddingRight(l.clone()));
            self.push_dir_prop(DirMask::Rtl, PropValue::PaddingLeft(l));
        }
    }

    #[inline]
    fn push_margin(&mut self, mask: u8, val: OffsetExpr<OwnedStorage>) {
        if (mask & 0b0001) != 0 {
            self.push_prop(PropValue::MarginTop(val.clone()));
        }
        if (mask & 0b0010) != 0 {
            self.push_prop(PropValue::MarginRight(val.clone()));
        }
        if (mask & 0b0100) != 0 {
            self.push_prop(PropValue::MarginBottom(val.clone()));
        }
        if (mask & 0b1000) != 0 {
            self.push_prop(PropValue::MarginLeft(val));
        }
    }

    #[inline]
    fn push_margin_logical(&mut self, mask: u8, val: OffsetExpr<OwnedStorage>) {
        if (mask & 0b01) != 0 {
            self.push_dir_prop(DirMask::Ltr, PropValue::MarginLeft(val.clone()));
            self.push_dir_prop(DirMask::Rtl, PropValue::MarginRight(val.clone()));
        }
        if (mask & 0b10) != 0 {
            self.push_dir_prop(DirMask::Ltr, PropValue::MarginRight(val.clone()));
            self.push_dir_prop(DirMask::Rtl, PropValue::MarginLeft(val));
        }
    }

    #[inline]
    fn push_border_width(&mut self, mask: u8, l: LengthExpr<OwnedStorage>) {
        if (mask & 0b0001) != 0 {
            self.push_prop(PropValue::BorderTopWidth(l.clone()));
        }
        if (mask & 0b0010) != 0 {
            self.push_prop(PropValue::BorderRightWidth(l.clone()));
        }
        if (mask & 0b0100) != 0 {
            self.push_prop(PropValue::BorderBottomWidth(l.clone()));
        }
        if (mask & 0b1000) != 0 {
            self.push_prop(PropValue::BorderLeftWidth(l));
        }
    }

    #[inline]
    fn push_border_width_logical(&mut self, mask: u8, l: LengthExpr<OwnedStorage>) {
        if (mask & 0b01) != 0 {
            self.push_dir_prop(DirMask::Ltr, PropValue::BorderLeftWidth(l.clone()));
            self.push_dir_prop(DirMask::Rtl, PropValue::BorderRightWidth(l.clone()));
        }
        if (mask & 0b10) != 0 {
            self.push_dir_prop(DirMask::Ltr, PropValue::BorderRightWidth(l.clone()));
            self.push_dir_prop(DirMask::Rtl, PropValue::BorderLeftWidth(l));
        }
    }

    #[inline]
    fn push_border_color(&mut self, mask: u8, col: ColorExpr<OwnedStorage>) {
        if (mask & 0b0001) != 0 {
            self.push_prop(PropValue::BorderTopColor(col.clone()));
        }
        if (mask & 0b0010) != 0 {
            self.push_prop(PropValue::BorderRightColor(col.clone()));
        }
        if (mask & 0b0100) != 0 {
            self.push_prop(PropValue::BorderBottomColor(col.clone()));
        }
        if (mask & 0b1000) != 0 {
            self.push_prop(PropValue::BorderLeftColor(col));
        }
    }

    #[inline]
    fn push_border_color_logical(&mut self, mask: u8, col: ColorExpr<OwnedStorage>) {
        if (mask & 0b01) != 0 {
            self.push_dir_prop(DirMask::Ltr, PropValue::BorderLeftColor(col.clone()));
            self.push_dir_prop(DirMask::Rtl, PropValue::BorderRightColor(col.clone()));
        }
        if (mask & 0b10) != 0 {
            self.push_dir_prop(DirMask::Ltr, PropValue::BorderRightColor(col.clone()));
            self.push_dir_prop(DirMask::Rtl, PropValue::BorderLeftColor(col));
        }
    }

    #[inline]
    fn push_radius(&mut self, mask: u8, l: LengthExpr<OwnedStorage>) {
        let cr = crate::values::CornerRadiusExpr::uniform(l);
        if (mask & 0b0001) != 0 {
            self.push_prop(PropValue::BorderTopLeftRadius(cr.clone()));
        }
        if (mask & 0b0010) != 0 {
            self.push_prop(PropValue::BorderTopRightRadius(cr.clone()));
        }
        if (mask & 0b0100) != 0 {
            self.push_prop(PropValue::BorderBottomRightRadius(cr.clone()));
        }
        if (mask & 0b1000) != 0 {
            self.push_prop(PropValue::BorderBottomLeftRadius(cr));
        }
    }

    #[inline]
    fn push_radius_logical(&mut self, mask: u8, l: LengthExpr<OwnedStorage>) {
        let cr = crate::values::CornerRadiusExpr::uniform(l);
        // mask bits: 0=ss (TL in LTR, TR in RTL), 1=se (TR in LTR, TL in RTL),
        //            2=ee (BR in LTR, BL in RTL), 3=es (BL in LTR, BR in RTL).
        if (mask & 0b0001) != 0 {
            self.push_dir_prop(DirMask::Ltr, PropValue::BorderTopLeftRadius(cr.clone()));
            self.push_dir_prop(DirMask::Rtl, PropValue::BorderTopRightRadius(cr.clone()));
        }
        if (mask & 0b0010) != 0 {
            self.push_dir_prop(DirMask::Ltr, PropValue::BorderTopRightRadius(cr.clone()));
            self.push_dir_prop(DirMask::Rtl, PropValue::BorderTopLeftRadius(cr.clone()));
        }
        if (mask & 0b0100) != 0 {
            self.push_dir_prop(DirMask::Ltr, PropValue::BorderBottomRightRadius(cr.clone()));
            self.push_dir_prop(DirMask::Rtl, PropValue::BorderBottomLeftRadius(cr.clone()));
        }
        if (mask & 0b1000) != 0 {
            self.push_dir_prop(DirMask::Ltr, PropValue::BorderBottomLeftRadius(cr.clone()));
            self.push_dir_prop(DirMask::Rtl, PropValue::BorderBottomRightRadius(cr));
        }
    }

    #[inline]
    fn push_scroll_margin(&mut self, mask: u8, px: f32) {
        let l = LengthExpr::Px(px);
        if (mask & 0x10) != 0 {
            self.push_dir_prop(DirMask::Ltr, PropValue::ScrollMarginLeft(l.clone()));
            self.push_dir_prop(DirMask::Rtl, PropValue::ScrollMarginRight(l));
            return;
        }
        if (mask & 0x20) != 0 {
            self.push_dir_prop(DirMask::Ltr, PropValue::ScrollMarginRight(l.clone()));
            self.push_dir_prop(DirMask::Rtl, PropValue::ScrollMarginLeft(l));
            return;
        }
        if (mask & 0b0001) != 0 {
            self.push_prop(PropValue::ScrollMarginTop(l.clone()));
        }
        if (mask & 0b0010) != 0 {
            self.push_prop(PropValue::ScrollMarginRight(l.clone()));
        }
        if (mask & 0b0100) != 0 {
            self.push_prop(PropValue::ScrollMarginBottom(l.clone()));
        }
        if (mask & 0b1000) != 0 {
            self.push_prop(PropValue::ScrollMarginLeft(l));
        }
    }

    #[inline]
    fn push_scroll_padding(&mut self, mask: u8, px: f32) {
        let l = LengthExpr::Px(px);
        if (mask & 0x10) != 0 {
            self.push_dir_prop(DirMask::Ltr, PropValue::ScrollPaddingLeft(l.clone()));
            self.push_dir_prop(DirMask::Rtl, PropValue::ScrollPaddingRight(l));
            return;
        }
        if (mask & 0x20) != 0 {
            self.push_dir_prop(DirMask::Ltr, PropValue::ScrollPaddingRight(l.clone()));
            self.push_dir_prop(DirMask::Rtl, PropValue::ScrollPaddingLeft(l));
            return;
        }
        if (mask & 0b0001) != 0 {
            self.push_prop(PropValue::ScrollPaddingTop(l.clone()));
        }
        if (mask & 0b0010) != 0 {
            self.push_prop(PropValue::ScrollPaddingRight(l.clone()));
        }
        if (mask & 0b0100) != 0 {
            self.push_prop(PropValue::ScrollPaddingBottom(l.clone()));
        }
        if (mask & 0b1000) != 0 {
            self.push_prop(PropValue::ScrollPaddingLeft(l));
        }
    }

    #[inline]
    fn push_bg_slot(&mut self, f: impl FnOnce(&mut BgGradientSlots<OwnedStorage>)) {
        let mut slots = BgGradientSlots::empty();
        f(&mut slots);
        self.push_prop(PropValue::BackgroundImage(BgImageDecl::Slots {
            slots: Arc::new(slots),
            resets_prior: false,
        }));
    }

    #[inline]
    fn push_mask_slot(&mut self, f: impl FnOnce(&mut MaskGradientSlots<OwnedStorage>)) {
        let mut slots = MaskGradientSlots::empty();
        f(&mut slots);
        self.push_prop(PropValue::MaskImage(MaskImageDecl::Slots {
            slots: Arc::new(slots),
            resets_prior: false,
        }));
    }

    #[inline]
    fn push_mask_edge_stop(&mut self, mask: u8, f: impl Fn(&mut MaskEdgeStopSpec<OwnedStorage>)) {
        let mut slots = MaskGradientSlots::empty();
        for edge in 0..4usize {
            if (mask & (1u8 << edge)) != 0 {
                let mut st = MaskEdgeStopSpec::empty();
                f(&mut st);
                slots.edge_stops[edge] = Some(st);
            }
        }
        self.push_prop(PropValue::MaskImage(MaskImageDecl::Slots {
            slots: Arc::new(slots),
            resets_prior: false,
        }));
    }

    #[inline]
    fn push_shadow_slot(&mut self, f: impl FnOnce(&mut BoxShadowSlots<OwnedStorage>)) {
        let mut slots = BoxShadowSlots::empty();
        f(&mut slots);
        self.push_prop(PropValue::BoxShadow(BoxShadowDecl::Slots {
            slots: Arc::new(slots),
            resets_prior: false,
        }));
    }

    #[inline]
    fn push_filter_slot(&mut self, backdrop: bool, f: impl FnOnce(&mut FilterSlots<OwnedStorage>)) {
        let mut slots = FilterSlots::empty();
        f(&mut slots);
        let decl = FilterDecl::Slots {
            slots: Arc::new(slots),
            resets_prior: false,
        };
        if backdrop {
            self.push_prop(PropValue::BackdropFilter(decl));
        } else {
            self.push_prop(PropValue::Filter(decl));
        }
    }

    #[inline]
    fn push_transform_slot(&mut self, f: impl FnOnce(&mut TransformSlots<OwnedStorage>)) {
        let mut slots = TransformSlots::empty();
        f(&mut slots);
        self.push_prop(PropValue::Transform(TransformDecl::Slots {
            slots: Arc::new(slots),
            resets_prior: false,
        }));
    }

    #[inline]
    fn push_ring(&mut self, r: RingDecl<OwnedStorage>) {
        self.push_prop(PropValue::Ring(r));
    }
}

impl SpecBuilderSink for IssStyle {
    #[inline]
    fn push_prop(&mut self, value: PropValue<OwnedStorage>) {
        *self = core::mem::take(self).with(StyleSpec::from_single_rule(Rule::base(value)));
    }

    #[inline]
    fn push_dir_prop(&mut self, dir: DirMask, value: PropValue<OwnedStorage>) {
        let prop = value.prop_id();
        let rule = Rule {
            predicate: Predicate::base(),
            dir,
            prop,
            tier: IntraTier::Normal,
            value,
        };
        *self = core::mem::take(self).with(StyleSpec::from_single_rule(rule));
    }

    #[inline]
    fn push_variant_prop(&mut self, key: VariantKey, value: PropValue<OwnedStorage>) {
        let prop = value.prop_id();
        let tier = if key.contains(VariantKey::IMPORTANT) {
            IntraTier::Important
        } else {
            IntraTier::Normal
        };
        let rule = Rule {
            predicate: predicate_from_variant_key(key),
            dir: DirMask::Both,
            prop,
            tier,
            value,
        };
        *self = core::mem::take(self).with(StyleSpec::from_single_rule(rule));
    }

    #[inline]
    fn push_token_rule(
        &mut self,
        token: crate::token::TokenRef<OwnedStorage>,
        value: crate::token::TokenExpr<OwnedStorage>,
    ) {
        let tr = crate::style::spec::TokenRule {
            predicate: Predicate::base(),
            dir: DirMask::Both,
            token,
            tier: IntraTier::Normal,
            value,
        };
        *self = core::mem::take(self).with(StyleSpec::from_single_token(tr));
    }
}

pub(super) fn apply_glass_preset_builder<T: SpecBuilderSink + ?Sized>(
    sink: &mut T,
    preset: &str,
) -> bool {
    match preset {
        "glass-sheet-dark" => {
            sink.push_prop(PropValue::BackgroundColor(ColorExpr::Solid(IssColor::rgba(8, 10, 18, 143))));
            true
        }
        "glass-sheet-light" => {
            sink.push_prop(PropValue::BackgroundColor(ColorExpr::Solid(IssColor::rgba(255, 255, 255, 6))));
            true
        }
        "glass-sidebar" => {
            sink.push_prop(PropValue::BackgroundColor(ColorExpr::Solid(IssColor::rgba(4, 6, 14, 87))));
            sink.push_radius(0b1111, LengthExpr::Px(16.0));
            true
        }
        "glass-pane-dark" => {
            sink.push_prop(PropValue::BackgroundColor(ColorExpr::Solid(IssColor::rgba(220, 228, 255, 8))));
            sink.push_radius(0b1111, LengthExpr::Px(16.0));
            true
        }
        "glass-pane-light" => {
            sink.push_prop(PropValue::BackgroundColor(ColorExpr::Solid(IssColor::rgba(255, 255, 255, 29))));
            sink.push_radius(0b1111, LengthExpr::Px(16.0));
            true
        }
        "glass-card-dark" => {
            sink.push_prop(PropValue::BackgroundColor(ColorExpr::Solid(IssColor::rgba(220, 228, 255, 10))));
            sink.push_border_width(0b1111, LengthExpr::Px(1.0));
            sink.push_border_color(0b1111, ColorExpr::Solid(IssColor::rgba(255, 255, 255, 26)));
            sink.push_radius(0b1111, LengthExpr::Px(12.0));
            true
        }
        "glass-card-light" => {
            sink.push_prop(PropValue::BackgroundColor(ColorExpr::Solid(IssColor::rgba(255, 255, 255, 36))));
            sink.push_border_width(0b1111, LengthExpr::Px(1.0));
            sink.push_border_color(0b1111, ColorExpr::Solid(IssColor::rgba(20, 20, 26, 23)));
            sink.push_radius(0b1111, LengthExpr::Px(12.0));
            true
        }
        "glass-input-dark" => {
            sink.push_prop(PropValue::BackgroundColor(ColorExpr::Solid(IssColor::rgba(6, 8, 14, 87))));
            sink.push_border_width(0b1111, LengthExpr::Px(1.0));
            sink.push_border_color(0b1111, ColorExpr::Solid(IssColor::rgba(255, 255, 255, 36)));
            sink.push_radius(0b1111, LengthExpr::Px(10.0));
            sink.push_prop(PropValue::Color(ColorExpr::Solid(IssColor::rgba(245, 245, 248, 255))));
            sink.push_variant_prop(VariantKey::HOVER, PropValue::BackgroundColor(ColorExpr::Solid(IssColor::rgba(6, 8, 14, 107))));
            for p in [
                PropValue::BorderTopColor(ColorExpr::Solid(IssColor::rgba(255, 255, 255, 56))),
                PropValue::BorderRightColor(ColorExpr::Solid(IssColor::rgba(255, 255, 255, 56))),
                PropValue::BorderBottomColor(ColorExpr::Solid(IssColor::rgba(255, 255, 255, 56))),
                PropValue::BorderLeftColor(ColorExpr::Solid(IssColor::rgba(255, 255, 255, 56))),
            ] {
                sink.push_variant_prop(VariantKey::HOVER, p);
            }
            sink.push_variant_prop(VariantKey::FOCUS, PropValue::BackgroundColor(ColorExpr::Solid(IssColor::rgba(6, 8, 14, 122))));
            for p in [
                PropValue::BorderTopWidth(LengthExpr::Px(1.25)),
                PropValue::BorderRightWidth(LengthExpr::Px(1.25)),
                PropValue::BorderBottomWidth(LengthExpr::Px(1.25)),
                PropValue::BorderLeftWidth(LengthExpr::Px(1.25)),
                PropValue::BorderTopColor(ColorExpr::Solid(IssColor::rgba(245, 224, 39, 166))),
                PropValue::BorderRightColor(ColorExpr::Solid(IssColor::rgba(245, 224, 39, 166))),
                PropValue::BorderBottomColor(ColorExpr::Solid(IssColor::rgba(245, 224, 39, 166))),
                PropValue::BorderLeftColor(ColorExpr::Solid(IssColor::rgba(245, 224, 39, 166))),
            ] {
                sink.push_variant_prop(VariantKey::FOCUS, p);
            }
            sink.push_variant_prop(VariantKey::DISABLED, PropValue::BackgroundColor(ColorExpr::Solid(IssColor::rgba(6, 8, 14, 56))));
            for p in [
                PropValue::BorderTopColor(ColorExpr::Solid(IssColor::rgba(255, 255, 255, 20))),
                PropValue::BorderRightColor(ColorExpr::Solid(IssColor::rgba(255, 255, 255, 20))),
                PropValue::BorderBottomColor(ColorExpr::Solid(IssColor::rgba(255, 255, 255, 20))),
                PropValue::BorderLeftColor(ColorExpr::Solid(IssColor::rgba(255, 255, 255, 20))),
            ] {
                sink.push_variant_prop(VariantKey::DISABLED, p);
            }
            true
        }
        "glass-input-light" => {
            sink.push_prop(PropValue::BackgroundColor(ColorExpr::Solid(IssColor::rgba(255, 255, 255, 46))));
            sink.push_border_width(0b1111, LengthExpr::Px(1.0));
            sink.push_border_color(0b1111, ColorExpr::Solid(IssColor::rgba(20, 20, 26, 31)));
            sink.push_radius(0b1111, LengthExpr::Px(10.0));
            sink.push_prop(PropValue::Color(ColorExpr::Solid(IssColor::rgba(20, 20, 26, 255))));
            sink.push_variant_prop(VariantKey::HOVER, PropValue::BackgroundColor(ColorExpr::Solid(IssColor::rgba(255, 255, 255, 71))));
            for p in [
                PropValue::BorderTopColor(ColorExpr::Solid(IssColor::rgba(20, 20, 26, 46))),
                PropValue::BorderRightColor(ColorExpr::Solid(IssColor::rgba(20, 20, 26, 46))),
                PropValue::BorderBottomColor(ColorExpr::Solid(IssColor::rgba(20, 20, 26, 46))),
                PropValue::BorderLeftColor(ColorExpr::Solid(IssColor::rgba(20, 20, 26, 46))),
            ] {
                sink.push_variant_prop(VariantKey::HOVER, p);
            }
            sink.push_variant_prop(VariantKey::FOCUS, PropValue::BackgroundColor(ColorExpr::Solid(IssColor::rgba(255, 255, 255, 92))));
            for p in [
                PropValue::BorderTopColor(ColorExpr::Solid(IssColor::rgba(20, 20, 26, 66))),
                PropValue::BorderRightColor(ColorExpr::Solid(IssColor::rgba(20, 20, 26, 66))),
                PropValue::BorderBottomColor(ColorExpr::Solid(IssColor::rgba(20, 20, 26, 66))),
                PropValue::BorderLeftColor(ColorExpr::Solid(IssColor::rgba(20, 20, 26, 66))),
            ] {
                sink.push_variant_prop(VariantKey::FOCUS, p);
            }
            sink.push_variant_prop(VariantKey::DISABLED, PropValue::BackgroundColor(ColorExpr::Solid(IssColor::rgba(255, 255, 255, 31))));
            for p in [
                PropValue::BorderTopColor(ColorExpr::Solid(IssColor::rgba(20, 20, 26, 20))),
                PropValue::BorderRightColor(ColorExpr::Solid(IssColor::rgba(20, 20, 26, 20))),
                PropValue::BorderBottomColor(ColorExpr::Solid(IssColor::rgba(20, 20, 26, 20))),
                PropValue::BorderLeftColor(ColorExpr::Solid(IssColor::rgba(20, 20, 26, 20))),
            ] {
                sink.push_variant_prop(VariantKey::DISABLED, p);
            }
            true
        }
        _ => false,
    }
}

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

/// Recorder passed to conditional variant closures (`.sm(|s| ...)`, `.md(|s| ...)`,
/// `.lg(|s| ...)`, `.xl(|s| ...)`, `.dark(|s| ...)`, `.hover(|s| ...)`, `.active(|s| ...)`,
/// `.focus(|s| ...)`, `.disabled(|s| ...)`, `.group_hover(|s| ...)`, `.first(|s| ...)`, etc.).
#[derive(Debug, Clone)]
pub struct VariantBuilder {
    pred: Predicate<OwnedStorage>,
    dir: DirMask,
    tier: IntraTier,
    spec: StyleSpec,
}

fn intersect_dir_mask(a: DirMask, b: DirMask) -> DirMask {
    match (a as u8) & (b as u8) {
        0b01 => DirMask::Ltr,
        0b10 => DirMask::Rtl,
        0b11 => DirMask::Both,
        _ => b,
    }
}

fn combine_predicates(
    outer: &Predicate<OwnedStorage>,
    inner: &Predicate<OwnedStorage>,
) -> Predicate<OwnedStorage> {
    let mut chain: Vec<SelectorAtom<OwnedStorage>> = outer.chain.to_vec();
    for a in inner.chain.iter() {
        if !chain.contains(a) {
            chain.push(a.clone());
        }
    }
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

fn push_atom_to_pred(
    pred: &Predicate<OwnedStorage>,
    atom: SelectorAtom<OwnedStorage>,
) -> Predicate<OwnedStorage> {
    pred.clone().with_atom(atom)
}

impl VariantBuilder {
    #[inline]
    pub fn new(key: VariantKey) -> Self {
        let tier = if key.contains(VariantKey::IMPORTANT) {
            IntraTier::Important
        } else {
            IntraTier::Normal
        };
        Self {
            pred: predicate_from_variant_key(key),
            dir: DirMask::Both,
            tier,
            spec: StyleSpec::EMPTY,
        }
    }

    #[inline]
    pub fn with_predicate(pred: Predicate<OwnedStorage>, dir: DirMask, tier: IntraTier) -> Self {
        Self {
            pred,
            dir,
            tier,
            spec: StyleSpec::EMPTY,
        }
    }

    #[inline]
    pub(crate) fn into_spec(self) -> StyleSpec {
        self.spec
    }

    #[inline]
    pub fn variant(
        mut self,
        key: VariantKey,
        f: impl FnOnce(VariantBuilder) -> VariantBuilder,
    ) -> Self {
        let next_pred = combine_predicates(&self.pred, &predicate_from_variant_key(key));
        let next_tier = if key.contains(VariantKey::IMPORTANT) {
            IntraTier::Important
        } else {
            self.tier
        };
        let child = f(VariantBuilder::with_predicate(next_pred, self.dir, next_tier));
        self.spec = self.spec.with(child.into_spec());
        self
    }

    #[inline]
    pub fn selector(
        mut self,
        atom: SelectorAtom<OwnedStorage>,
        f: impl FnOnce(VariantBuilder) -> VariantBuilder,
    ) -> Self {
        let (next_pred, next_dir) = match atom {
            SelectorAtom::Media(crate::style::MediaPref::Rtl) => (self.pred.clone(), DirMask::Rtl),
            SelectorAtom::Media(crate::style::MediaPref::Ltr) => (self.pred.clone(), DirMask::Ltr),
            SelectorAtom::Media(crate::style::MediaPref::MotionReduce) => {
                let mut p = self.pred.clone();
                p.media_flags |= MediaFlags::MOTION_REDUCE;
                (p, self.dir)
            }
            SelectorAtom::Media(crate::style::MediaPref::MotionSafe) => {
                let mut p = self.pred.clone();
                p.media_flags |= MediaFlags::MOTION_SAFE;
                (p, self.dir)
            }
            SelectorAtom::Media(crate::style::MediaPref::ContrastMore) => {
                let mut p = self.pred.clone();
                p.media_flags |= MediaFlags::CONTRAST_MORE;
                (p, self.dir)
            }
            SelectorAtom::Media(crate::style::MediaPref::ContrastLess) => {
                let mut p = self.pred.clone();
                p.media_flags |= MediaFlags::CONTRAST_LESS;
                (p, self.dir)
            }
            SelectorAtom::Media(crate::style::MediaPref::ForcedColors) => {
                let mut p = self.pred.clone();
                p.media_flags |= MediaFlags::FORCED_COLORS;
                (p, self.dir)
            }
            other => (push_atom_to_pred(&self.pred, other), self.dir),
        };
        let child = f(VariantBuilder::with_predicate(next_pred, next_dir, self.tier));
        self.spec = self.spec.with(child.into_spec());
        self
    }

    #[inline]
    pub fn predicate(
        mut self,
        pred: Predicate<OwnedStorage>,
        f: impl FnOnce(VariantBuilder) -> VariantBuilder,
    ) -> Self {
        let next_pred = combine_predicates(&self.pred, &pred);
        let child = f(VariantBuilder::with_predicate(next_pred, self.dir, self.tier));
        self.spec = self.spec.with(child.into_spec());
        self
    }

    pub(crate) fn dir_variant(
        mut self,
        dir: DirMask,
        f: impl FnOnce(VariantBuilder) -> VariantBuilder,
    ) -> Self {
        let child = f(VariantBuilder::with_predicate(self.pred.clone(), dir, self.tier));
        self.spec = self.spec.with(child.into_spec());
        self
    }

    #[inline]
    fn has_child_combinator(&self) -> bool {
        self.pred
            .chain
            .iter()
            .any(|a| matches!(a, SelectorAtom::DirectChild | SelectorAtom::AllDescendants))
    }

    #[inline]
    pub fn hover(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        if self.has_child_combinator() {
            self.selector(SelectorAtom::SelfState(crate::style::SimpleState::Hover), f)
        } else {
            self.variant(VariantKey::HOVER, f)
        }
    }
    #[inline]
    pub fn active(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        if self.has_child_combinator() {
            self.selector(SelectorAtom::SelfState(crate::style::SimpleState::Active), f)
        } else {
            self.variant(VariantKey::ACTIVE, f)
        }
    }
    #[inline]
    pub fn focus(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        if self.has_child_combinator() {
            self.selector(SelectorAtom::SelfState(crate::style::SimpleState::Focus), f)
        } else {
            self.variant(VariantKey::FOCUS, f)
        }
    }
    #[inline]
    pub fn focus_visible(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        if self.has_child_combinator() {
            self.selector(
                SelectorAtom::SelfState(crate::style::SimpleState::FocusVisible),
                f,
            )
        } else {
            self.variant(VariantKey::FOCUS_VISIBLE, f)
        }
    }
    #[inline]
    pub fn disabled(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        if self.has_child_combinator() {
            self.selector(
                SelectorAtom::SelfState(crate::style::SimpleState::Disabled),
                f,
            )
        } else {
            self.variant(VariantKey::DISABLED, f)
        }
    }
    #[inline] pub fn sm(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::SM, f) }
    #[inline] pub fn md(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::MD, f) }
    #[inline] pub fn lg(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::LG, f) }
    #[inline] pub fn xl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::XL, f) }
    #[inline] pub fn xxl(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::XXL, f) }
    #[inline]
    pub fn dark(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self {
        if self.has_child_combinator() {
            self.selector(SelectorAtom::SelfState(crate::style::SimpleState::Dark), f)
        } else {
            self.variant(VariantKey::DARK, f)
        }
    }
    #[inline] pub fn important(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::IMPORTANT, f) }
}

impl SpecBuilderSink for VariantBuilder {
    #[inline]
    fn push_prop(&mut self, value: PropValue<OwnedStorage>) {
        let prop = value.prop_id();
        let rule = Rule {
            predicate: self.pred.clone(),
            dir: self.dir,
            prop,
            tier: self.tier,
            value,
        };
        self.spec = core::mem::take(&mut self.spec).with(StyleSpec::from_single_rule(rule));
    }

    #[inline]
    fn push_dir_prop(&mut self, dir: DirMask, value: PropValue<OwnedStorage>) {
        let prop = value.prop_id();
        let rule = Rule {
            predicate: self.pred.clone(),
            dir: intersect_dir_mask(self.dir, dir),
            prop,
            tier: self.tier,
            value,
        };
        self.spec = core::mem::take(&mut self.spec).with(StyleSpec::from_single_rule(rule));
    }

    #[inline]
    fn push_variant_prop(&mut self, key: VariantKey, value: PropValue<OwnedStorage>) {
        let prop = value.prop_id();
        let pred = combine_predicates(&self.pred, &predicate_from_variant_key(key));
        let tier = if key.contains(VariantKey::IMPORTANT) {
            IntraTier::Important
        } else {
            self.tier
        };
        let rule = Rule {
            predicate: pred,
            dir: self.dir,
            prop,
            tier,
            value,
        };
        self.spec = core::mem::take(&mut self.spec).with(StyleSpec::from_single_rule(rule));
    }

    #[inline]
    fn push_token_rule(
        &mut self,
        token: crate::token::TokenRef<OwnedStorage>,
        value: crate::token::TokenExpr<OwnedStorage>,
    ) {
        let tr = crate::style::spec::TokenRule {
            predicate: self.pred.clone(),
            dir: self.dir,
            token,
            tier: self.tier,
            value,
        };
        self.spec = core::mem::take(&mut self.spec).with(StyleSpec::from_single_token(tr));
    }
}

macro_rules! prop_fns {
    ($( $name:ident => $val:expr ; )*) => {
        $(
            #[inline]
            pub fn $name(mut self) -> Self {
                self.push_prop($val);
                self
            }
        )*
    };
}

macro_rules! prop2_fns {
    ($( $name:ident => $v1:expr , $v2:expr ; )*) => {
        $(
            #[inline]
            pub fn $name(mut self) -> Self {
                self.push_prop($v1);
                self.push_prop($v2);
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
        #[inline] pub fn $prefix(mut self) -> Self { self.push_radius($mask, crate::values::LengthExpr::Px(4.0)); self }
        #[inline] pub fn $none(mut self) -> Self { self.push_radius($mask, crate::values::LengthExpr::Px(0.0)); self }
        #[inline] pub fn $xs(mut self) -> Self { self.push_radius($mask, crate::values::LengthExpr::Px(2.0)); self }
        #[inline] pub fn $sm(mut self) -> Self { self.push_radius($mask, crate::values::LengthExpr::Px(4.0)); self }
        #[inline] pub fn $md(mut self) -> Self { self.push_radius($mask, crate::values::LengthExpr::Px(6.0)); self }
        #[inline] pub fn $lg(mut self) -> Self { self.push_radius($mask, crate::values::LengthExpr::Px(8.0)); self }
        #[inline] pub fn $xl(mut self) -> Self { self.push_radius($mask, crate::values::LengthExpr::Px(12.0)); self }
        #[inline] pub fn $r2xl(mut self) -> Self { self.push_radius($mask, crate::values::LengthExpr::Px(16.0)); self }
        #[inline] pub fn $r3xl(mut self) -> Self { self.push_radius($mask, crate::values::LengthExpr::Px(24.0)); self }
        #[inline] pub fn $r4xl(mut self) -> Self { self.push_radius($mask, crate::values::LengthExpr::Px(32.0)); self }
        #[inline] pub fn $full(mut self) -> Self { self.push_radius($mask, crate::values::LengthExpr::Px(9999.0)); self }
        #[inline] pub fn $px(mut self, px: impl Px) -> Self { self.push_radius($mask, crate::values::LengthExpr::Px(px.to_px_raw())); self }
    };
}

macro_rules! impl_border_side_group {
    ($base:ident, $b0:ident, $b2:ident, $b4:ident, $b8:ident, $bw:ident, $mask:expr) => {
        #[inline] pub fn $base(mut self) -> Self { self.push_border_width($mask, crate::values::LengthExpr::Px(1.0)); self }
        #[inline] pub fn $b0(mut self) -> Self { self.push_border_width($mask, crate::values::LengthExpr::Px(0.0)); self }
        #[inline] pub fn $b2(mut self) -> Self { self.push_border_width($mask, crate::values::LengthExpr::Px(2.0)); self }
        #[inline] pub fn $b4(mut self) -> Self { self.push_border_width($mask, crate::values::LengthExpr::Px(4.0)); self }
        #[inline] pub fn $b8(mut self) -> Self { self.push_border_width($mask, crate::values::LengthExpr::Px(8.0)); self }
        #[inline] pub fn $bw(mut self, px: impl Px) -> Self { self.push_border_width($mask, crate::values::LengthExpr::Px(px.to_px_raw())); self }
    };
}

macro_rules! impl_corner_radius_logical_group {
    (
        $prefix:ident,
        $none:ident, $xs:ident, $sm:ident, $md:ident, $lg:ident,
        $xl:ident, $r2xl:ident, $r3xl:ident, $r4xl:ident, $full:ident, $px:ident,
        $mask:expr
    ) => {
        #[inline] pub fn $prefix(mut self) -> Self { self.push_radius_logical($mask, crate::values::LengthExpr::Px(4.0)); self }
        #[inline] pub fn $none(mut self) -> Self { self.push_radius_logical($mask, crate::values::LengthExpr::Px(0.0)); self }
        #[inline] pub fn $xs(mut self) -> Self { self.push_radius_logical($mask, crate::values::LengthExpr::Px(2.0)); self }
        #[inline] pub fn $sm(mut self) -> Self { self.push_radius_logical($mask, crate::values::LengthExpr::Px(4.0)); self }
        #[inline] pub fn $md(mut self) -> Self { self.push_radius_logical($mask, crate::values::LengthExpr::Px(6.0)); self }
        #[inline] pub fn $lg(mut self) -> Self { self.push_radius_logical($mask, crate::values::LengthExpr::Px(8.0)); self }
        #[inline] pub fn $xl(mut self) -> Self { self.push_radius_logical($mask, crate::values::LengthExpr::Px(12.0)); self }
        #[inline] pub fn $r2xl(mut self) -> Self { self.push_radius_logical($mask, crate::values::LengthExpr::Px(16.0)); self }
        #[inline] pub fn $r3xl(mut self) -> Self { self.push_radius_logical($mask, crate::values::LengthExpr::Px(24.0)); self }
        #[inline] pub fn $r4xl(mut self) -> Self { self.push_radius_logical($mask, crate::values::LengthExpr::Px(32.0)); self }
        #[inline] pub fn $full(mut self) -> Self { self.push_radius_logical($mask, crate::values::LengthExpr::Px(9999.0)); self }
        #[inline] pub fn $px(mut self, px: impl Px) -> Self { self.push_radius_logical($mask, crate::values::LengthExpr::Px(px.to_px_raw())); self }
    };
}

macro_rules! impl_border_logical_group {
    ($base:ident, $b0:ident, $b2:ident, $b4:ident, $b8:ident, $bw:ident, $mask:expr) => {
        #[inline] pub fn $base(mut self) -> Self { self.push_border_width_logical($mask, crate::values::LengthExpr::Px(1.0)); self }
        #[inline] pub fn $b0(mut self) -> Self { self.push_border_width_logical($mask, crate::values::LengthExpr::Px(0.0)); self }
        #[inline] pub fn $b2(mut self) -> Self { self.push_border_width_logical($mask, crate::values::LengthExpr::Px(2.0)); self }
        #[inline] pub fn $b4(mut self) -> Self { self.push_border_width_logical($mask, crate::values::LengthExpr::Px(4.0)); self }
        #[inline] pub fn $b8(mut self) -> Self { self.push_border_width_logical($mask, crate::values::LengthExpr::Px(8.0)); self }
        #[inline] pub fn $bw(mut self, px: impl Px) -> Self { self.push_border_width_logical($mask, crate::values::LengthExpr::Px(px.to_px_raw())); self }
    };
}

#[macro_use]
mod layout;
#[macro_use]
mod visual;
#[macro_use]
mod typography_motion;
mod selectors;
mod theme_vars;

impl IssStyle {
    /// Applies conditional overrides for any [`VariantKey`] combination (e.g. `VariantKey::SM.union(VariantKey::DARK)`).
    #[inline]
    pub fn variant(
        self,
        key: VariantKey,
        f: impl FnOnce(VariantBuilder) -> VariantBuilder,
    ) -> Self {
        let built = f(VariantBuilder::new(key));
        self.with(built.into_spec())
    }

    #[inline]
    pub fn predicate(
        self,
        pred: Predicate<OwnedStorage>,
        f: impl FnOnce(VariantBuilder) -> VariantBuilder,
    ) -> Self {
        let built = f(VariantBuilder::with_predicate(
            pred,
            DirMask::Both,
            IntraTier::Normal,
        ));
        self.with(built.into_spec())
    }

    pub(crate) fn dir_variant(
        self,
        dir: DirMask,
        f: impl FnOnce(VariantBuilder) -> VariantBuilder,
    ) -> Self {
        let built = f(VariantBuilder::with_predicate(
            Predicate::base(),
            dir,
            IntraTier::Normal,
        ));
        self.with(built.into_spec())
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
    #[inline] pub fn important(self, f: impl FnOnce(VariantBuilder) -> VariantBuilder) -> Self { self.variant(VariantKey::IMPORTANT, f) }
}
