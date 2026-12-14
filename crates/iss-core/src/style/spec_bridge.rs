//! Temporary P3.3 bridge translating canonical [`StyleSpecData<S>`] into legacy [`IssStyle`].
//!
//! Used ONLY during Commit P3.3 so `iss-core/src/parser/*` and `iss-macros` (`EmitConst`)
//! run 100% on canonical `OwnedStyleSpec`/`StaticStyleSpec` while `crates/iss` remains green
//! before Commit P3.4 deletes legacy `HotStyle`/`Cold*`/`StyleOp` and this bridge file.

use crate::color::IssColor;
use crate::schema::PropValue;
use crate::storage::Storage;
use crate::style::spec::{
    DirMask, IntraTier, MediaFlags, Predicate, SelectorAtom as SpecAtom, StyleSpecData,
};
use crate::style::*;
use crate::token::TokenExpr;
use crate::values::{
    AlphaMod, AnimationSpec, BgImageDecl, BoxShadowDecl, ClipBoxRef, ClipFillRule, ClipRadiusSpec,
    ClipShapeSpec, ColorExpr, ColorOrAuto, CompositorHint, ContentSpec, CursorSpec, EasingSpec,
    FilterChainSpec, FilterDecl, FilterOp, FilterOpSpec, FontFamilyEntrySpec, GradientKind,
    GradientSpec, GridTemplateSpec, GridTrackBoundSpec, GridTrackSpec, ImageSource, LengthExpr,
    LetterSpacingExpr, LineHeightExpr, LinearDirection, ListStyleTypeSpec, MaskImageDecl,
    OffsetExpr, PaintImageSpec, PathVerb, RadialSizeSpec, ScrollbarColorsSpec, SizeExpr,
    SvgPaintSpec, TransformDecl, TransformOpSpec, ViaSlot, ViewportUnit,
};

pub(crate) fn spec_to_legacy_iss_style<S: Storage>(spec: &StyleSpecData<S>) -> IssStyle {
    let mut style = IssStyle::EMPTY;
    let mut set = OwnedDeclSet::default();

    // 1. Transfer SelectorMarkers
    if spec.markers.is_group {
        set.markers.add_group();
    }
    if spec.markers.is_peer {
        set.markers.add_peer();
    }
    for g in spec.markers.group_names.as_ref() {
        set.markers.add_group_name(g.as_ref());
    }
    for p in spec.markers.peer_names.as_ref() {
        set.markers.add_peer_name(p.as_ref());
    }
    set.markers.container_type = spec.markers.container_type;
    if let Some(ref cn) = spec.markers.container_name {
        set.markers.container_name = InlineStr::<24>::from_str(cn.as_ref());
    }

    // 2. Transfer TokenRules -> ThemeVarPayload::CustomProperty
    for tr in spec.tokens.as_ref() {
        let (key, chain) = predicate_to_legacy(&tr.predicate, tr.dir, tr.tier);
        let chain_idx = set.intern_chain(chain);
        let val_str = format_token_expr(&tr.value);
        let binding = ThemeVarBinding::new(
            ThemeVarTarget::CustomProperty,
            0,
            false,
            OptF32::NONE,
            InlineStr::<40>::from_str(tr.token.name.as_ref()),
            InlineStr::<52>::from_str(&val_str),
        );
        let payload = ThemeVarPayload::from_binding(&binding);
        let theme_idx = set.intern_theme_var(payload);
        let src = set.next_source_order;
        set.next_source_order = src.saturating_add(1);
        let cascade = CascadeKey::from_variant(key, &chain, payload.property_order(), src);
        set.decls.push(Decl::theme_var(key, chain_idx, theme_idx, cascade));
    }

    // 3. Transfer Rules -> Decl (StyleOp or ThemeVarPayload) with logical pairing & side coalescing
    emit_spec_rules_to_decl_set(spec.rules.as_ref(), &mut set);

    set.sort_canonical();
    for d in &set.decls {
        if d.is_base() && !d.is_theme_var() {
            style.apply_op_dir(d.op, IssDirection::Ltr);
        }
    }
    if !set.decls.is_empty() || !set.markers.is_empty() {
        style.decls = DeclStorage::Owned(Box::new(set));
    }
    style.recompute_features();
    style
}

fn push_decl_ops_and_bindings(
    set: &mut OwnedDeclSet,
    key: VariantKey,
    chain: SelectorChain,
    ops: Vec<StyleOp>,
    bindings: Vec<ThemeVarBinding>,
) {
    let chain_idx = set.intern_chain(chain);
    for op in ops {
        let src = set.next_source_order;
        set.next_source_order = src.saturating_add(1);
        let cascade = CascadeKey::from_variant(key, &chain, op.property_order(), src);
        set.decls.push(Decl::concrete(key, chain_idx, cascade, op));
    }
    for binding in bindings {
        let payload = ThemeVarPayload::from_binding(&binding);
        let theme_idx = set.intern_theme_var(payload);
        let src = set.next_source_order;
        set.next_source_order = src.saturating_add(1);
        let cascade = CascadeKey::from_variant(key, &chain, payload.property_order(), src);
        set.decls.push(Decl::theme_var(key, chain_idx, theme_idx, cascade));
    }
}

fn emit_spec_rules_to_decl_set<S: Storage>(
    rules: &[crate::style::spec::Rule<S>],
    set: &mut OwnedDeclSet,
) {
    use crate::schema::PropId;

    let n = rules.len();
    let mut consumed = vec![false; n];

    // Pass A: Pair logical `(DirMask::Ltr, left/tl/bl)` + `(DirMask::Rtl, right/tr/br)` rules
    // in the same `(predicate, tier)` bucket into native legacy logical StyleOps.
    let logical_pairs: &[(PropId, PropId, u8)] = &[
        (PropId::PaddingLeft, PropId::PaddingRight, 0b01),
        (PropId::PaddingRight, PropId::PaddingLeft, 0b10),
        (PropId::MarginLeft, PropId::MarginRight, 0b01),
        (PropId::MarginRight, PropId::MarginLeft, 0b10),
        (PropId::InsetLeft, PropId::InsetRight, 0b01),
        (PropId::InsetRight, PropId::InsetLeft, 0b10),
        (PropId::BorderLeftWidth, PropId::BorderRightWidth, 0b01),
        (PropId::BorderRightWidth, PropId::BorderLeftWidth, 0b10),
        (PropId::BorderLeftColor, PropId::BorderRightColor, 0b01),
        (PropId::BorderRightColor, PropId::BorderLeftColor, 0b10),
        (PropId::BorderTopLeftRadius, PropId::BorderTopRightRadius, 0b0001),
        (PropId::BorderTopRightRadius, PropId::BorderTopLeftRadius, 0b0010),
        (PropId::BorderBottomRightRadius, PropId::BorderBottomLeftRadius, 0b0100),
        (PropId::BorderBottomLeftRadius, PropId::BorderBottomRightRadius, 0b1000),
    ];

    for i in 0..n {
        if consumed[i] || rules[i].dir != DirMask::Ltr {
            continue;
        }
        let r_ltr = &rules[i];
        let Some(&(_, rtl_prop, lmask)) = logical_pairs.iter().find(|(lp, _, _)| *lp == r_ltr.prop)
        else {
            continue;
        };
        // Find matching RTL rule with same predicate, tier, prop == rtl_prop, and equal inner payload.
        let mut match_j = None;
        for j in 0..n {
            if i == j || consumed[j] || rules[j].dir != DirMask::Rtl || rules[j].prop != rtl_prop {
                continue;
            }
            if rules[j].tier != r_ltr.tier || rules[j].predicate != r_ltr.predicate {
                continue;
            }
            if same_logical_payload(&r_ltr.value, &rules[j].value) {
                match_j = Some(j);
                break;
            }
        }
        let Some(j) = match_j else {
            continue;
        };
        consumed[i] = true;
        consumed[j] = true;
        let (key, chain) = predicate_to_legacy(&r_ltr.predicate, DirMask::Both, r_ltr.tier);
        let mut ops = Vec::new();
        let mut bindings = Vec::new();
        emit_logical_prop(&r_ltr.value, lmask, &mut ops, &mut bindings);
        push_decl_ops_and_bindings(set, key, chain, ops, bindings);
    }

    // Pass A2: Recognize `truncate` (`OverflowX(Hidden) + OverflowY(Hidden) + TextOverflow(Ellipsis) + WhiteSpace(Nowrap)`).
    for i in 0..n {
        if consumed[i] || rules[i].prop != PropId::TextOverflow {
            continue;
        }
        if !matches!(rules[i].value, PropValue::TextOverflow(TextOverflow::Ellipsis)) {
            continue;
        }
        let r = &rules[i];
        let mut ox = None;
        let mut oy = None;
        let mut ws = None;
        for j in 0..n {
            if i == j || consumed[j] || rules[j].dir != r.dir || rules[j].tier != r.tier || rules[j].predicate != r.predicate {
                continue;
            }
            match &rules[j].value {
                PropValue::OverflowX(Overflow::Hidden) => ox = Some(j),
                PropValue::OverflowY(Overflow::Hidden) => oy = Some(j),
                PropValue::WhiteSpace(WhiteSpace::Nowrap) => ws = Some(j),
                _ => {}
            }
        }
        if let (Some(j_ox), Some(j_oy), Some(j_ws)) = (ox, oy, ws) {
            consumed[i] = true;
            consumed[j_ox] = true;
            consumed[j_oy] = true;
            consumed[j_ws] = true;
            let (key, chain) = predicate_to_legacy(&r.predicate, r.dir, r.tier);
            push_decl_ops_and_bindings(
                set,
                key,
                chain,
                vec![StyleOp::Truncate, StyleOp::TextOverflow(TextOverflow::Ellipsis)],
                Vec::new(),
            );
        }
    }

    // Pass B: Coalesce multi-side physical properties in the same `(predicate, dir, tier)` bucket
    // so uniform 4-side / 2-axis utilities emit exact shorthand masks (`BorderColor`, `Pad`, `BorderWidth`, etc.).
    let families: &[&[(PropId, u8)]] = &[
        &[
            (PropId::PaddingTop, 0b0001),
            (PropId::PaddingRight, 0b0010),
            (PropId::PaddingBottom, 0b0100),
            (PropId::PaddingLeft, 0b1000),
        ],
        &[
            (PropId::MarginTop, 0b0001),
            (PropId::MarginRight, 0b0010),
            (PropId::MarginBottom, 0b0100),
            (PropId::MarginLeft, 0b1000),
        ],
        &[
            (PropId::InsetTop, 0b0001),
            (PropId::InsetRight, 0b0010),
            (PropId::InsetBottom, 0b0100),
            (PropId::InsetLeft, 0b1000),
        ],
        &[
            (PropId::BorderTopWidth, 0b0001),
            (PropId::BorderRightWidth, 0b0010),
            (PropId::BorderBottomWidth, 0b0100),
            (PropId::BorderLeftWidth, 0b1000),
        ],
        &[
            (PropId::BorderTopColor, 0b0001),
            (PropId::BorderRightColor, 0b0010),
            (PropId::BorderBottomColor, 0b0100),
            (PropId::BorderLeftColor, 0b1000),
        ],
        &[
            (PropId::BorderTopLeftRadius, 0b0001),
            (PropId::BorderTopRightRadius, 0b0010),
            (PropId::BorderBottomRightRadius, 0b0100),
            (PropId::BorderBottomLeftRadius, 0b1000),
        ],
        &[
            (PropId::ScrollMarginTop, 0b0001),
            (PropId::ScrollMarginRight, 0b0010),
            (PropId::ScrollMarginBottom, 0b0100),
            (PropId::ScrollMarginLeft, 0b1000),
        ],
        &[
            (PropId::ScrollPaddingTop, 0b0001),
            (PropId::ScrollPaddingRight, 0b0010),
            (PropId::ScrollPaddingBottom, 0b0100),
            (PropId::ScrollPaddingLeft, 0b1000),
        ],
    ];

    for i in 0..n {
        if consumed[i] {
            continue;
        }
        let r = &rules[i];
        if let Some((fam_idx, &(_, first_bit))) = families.iter().enumerate().find_map(|(fi, f)| {
            f.iter().find(|(p, _)| *p == r.prop).map(|pair| (fi, pair))
        }) {
            let fam = families[fam_idx];
            let mut mask = first_bit;
            consumed[i] = true;
            for j in (i + 1)..n {
                if consumed[j] {
                    continue;
                }
                let r2 = &rules[j];
                if r2.dir != r.dir || r2.tier != r.tier || r2.predicate != r.predicate {
                    continue;
                }
                if let Some(&(_, bit)) = fam.iter().find(|(p, _)| *p == r2.prop) {
                    if same_logical_payload(&r.value, &r2.value) {
                        mask |= bit;
                        consumed[j] = true;
                    }
                }
            }
            let (key, chain) = predicate_to_legacy(&r.predicate, r.dir, r.tier);
            let mut ops = Vec::new();
            let mut bindings = Vec::new();
            emit_coalesced_family_prop(&r.value, mask, &mut ops, &mut bindings);
            push_decl_ops_and_bindings(set, key, chain, ops, bindings);
            continue;
        }

        consumed[i] = true;
        let (key, chain) = predicate_to_legacy(&r.predicate, r.dir, r.tier);
        let mut ops = Vec::new();
        let mut bindings = Vec::new();
        prop_value_to_legacy(&r.value, &mut ops, &mut bindings);
        push_decl_ops_and_bindings(set, key, chain, ops, bindings);
    }
}

fn same_logical_payload<S: Storage>(a: &PropValue<S>, b: &PropValue<S>) -> bool {
    match (a, b) {
        (PropValue::PaddingTop(x) | PropValue::PaddingRight(x) | PropValue::PaddingBottom(x) | PropValue::PaddingLeft(x),
         PropValue::PaddingTop(y) | PropValue::PaddingRight(y) | PropValue::PaddingBottom(y) | PropValue::PaddingLeft(y)) => x == y,
        (PropValue::MarginTop(x) | PropValue::MarginRight(x) | PropValue::MarginBottom(x) | PropValue::MarginLeft(x),
         PropValue::MarginTop(y) | PropValue::MarginRight(y) | PropValue::MarginBottom(y) | PropValue::MarginLeft(y)) => x == y,
        (PropValue::InsetTop(x) | PropValue::InsetRight(x) | PropValue::InsetBottom(x) | PropValue::InsetLeft(x),
         PropValue::InsetTop(y) | PropValue::InsetRight(y) | PropValue::InsetBottom(y) | PropValue::InsetLeft(y)) => x == y,
        (PropValue::BorderTopWidth(x) | PropValue::BorderRightWidth(x) | PropValue::BorderBottomWidth(x) | PropValue::BorderLeftWidth(x),
         PropValue::BorderTopWidth(y) | PropValue::BorderRightWidth(y) | PropValue::BorderBottomWidth(y) | PropValue::BorderLeftWidth(y)) => x == y,
        (PropValue::BorderTopColor(x) | PropValue::BorderRightColor(x) | PropValue::BorderBottomColor(x) | PropValue::BorderLeftColor(x),
         PropValue::BorderTopColor(y) | PropValue::BorderRightColor(y) | PropValue::BorderBottomColor(y) | PropValue::BorderLeftColor(y)) => x == y,
        (PropValue::BorderTopLeftRadius(x) | PropValue::BorderTopRightRadius(x) | PropValue::BorderBottomRightRadius(x) | PropValue::BorderBottomLeftRadius(x),
         PropValue::BorderTopLeftRadius(y) | PropValue::BorderTopRightRadius(y) | PropValue::BorderBottomRightRadius(y) | PropValue::BorderBottomLeftRadius(y)) => x == y,
        (PropValue::ScrollMarginTop(x) | PropValue::ScrollMarginRight(x) | PropValue::ScrollMarginBottom(x) | PropValue::ScrollMarginLeft(x),
         PropValue::ScrollMarginTop(y) | PropValue::ScrollMarginRight(y) | PropValue::ScrollMarginBottom(y) | PropValue::ScrollMarginLeft(y)) => x == y,
        (PropValue::ScrollPaddingTop(x) | PropValue::ScrollPaddingRight(x) | PropValue::ScrollPaddingBottom(x) | PropValue::ScrollPaddingLeft(x),
         PropValue::ScrollPaddingTop(y) | PropValue::ScrollPaddingRight(y) | PropValue::ScrollPaddingBottom(y) | PropValue::ScrollPaddingLeft(y)) => x == y,
        _ => false,
    }
}

fn emit_logical_prop<S: Storage>(
    val: &PropValue<S>,
    mask: u8,
    ops: &mut Vec<StyleOp>,
    bindings: &mut Vec<ThemeVarBinding>,
) {
    match val {
        PropValue::PaddingLeft(l) | PropValue::PaddingRight(l) => match length_to_px_opt(l) {
            Some(px) => ops.push(StyleOp::PadLogical { mask, px }),
            None => push_length_binding(bindings, ThemeVarTarget::PadLogical, mask, l),
        },
        PropValue::MarginLeft(o) | PropValue::MarginRight(o) => match o {
            OffsetExpr::Auto => ops.push(StyleOp::MarginAutoLogical(mask)),
            OffsetExpr::Length(l) => match length_to_px_opt(l) {
                Some(px) => ops.push(StyleOp::MarginLogical { mask, px }),
                None => push_length_binding(bindings, ThemeVarTarget::MarginLogical, mask, l),
            },
        },
        PropValue::InsetLeft(o) | PropValue::InsetRight(o) => match offset_to_iss_offset(o) {
            Some(off) => ops.push(if mask == 0b01 {
                StyleOp::InsetInlineStart(off)
            } else {
                StyleOp::InsetInlineEnd(off)
            }),
            None => {
                if let OffsetExpr::Length(l) = o {
                    push_length_binding(bindings, ThemeVarTarget::PosLogical, mask, l);
                }
            }
        },
        PropValue::BorderLeftWidth(l) | PropValue::BorderRightWidth(l) => match length_to_px_opt(l) {
            Some(px) => ops.push(StyleOp::BorderWidthLogical { mask, px }),
            None => push_length_binding(bindings, ThemeVarTarget::BorderWidthLogical, mask, l),
        },
        PropValue::BorderLeftColor(c) | PropValue::BorderRightColor(c) => match c {
            ColorExpr::Solid(col) => ops.push(StyleOp::BorderSideColorLogical { mask, color: *col }),
            ColorExpr::Inherit => ops.push(StyleOp::BorderSideColorKeywordLogical {
                mask,
                kw: BorderColorKeyword::Inherit,
            }),
            ColorExpr::CurrentColor { .. } => ops.push(StyleOp::BorderSideColorKeywordLogical {
                mask,
                kw: BorderColorKeyword::Current,
            }),
            ColorExpr::Token {
                token,
                alpha,
                fallback,
            } => push_color_binding(
                bindings,
                ThemeVarTarget::BorderSideColorLogical,
                mask,
                token,
                *alpha,
                *fallback,
            ),
        },
        PropValue::BorderTopLeftRadius(l)
        | PropValue::BorderTopRightRadius(l)
        | PropValue::BorderBottomRightRadius(l)
        | PropValue::BorderBottomLeftRadius(l) => match length_to_px_opt(l) {
            Some(px) => ops.push(StyleOp::BorderRadiusLogical { mask, px }),
            None => push_length_binding(bindings, ThemeVarTarget::BorderRadiusLogical, mask, l),
        },
        _ => prop_value_to_legacy(val, ops, bindings),
    }
}

fn emit_coalesced_family_prop<S: Storage>(
    val: &PropValue<S>,
    mask: u8,
    ops: &mut Vec<StyleOp>,
    bindings: &mut Vec<ThemeVarBinding>,
) {
    match val {
        PropValue::PaddingTop(l)
        | PropValue::PaddingRight(l)
        | PropValue::PaddingBottom(l)
        | PropValue::PaddingLeft(l) => match length_to_px_opt(l) {
            Some(px) => ops.push(StyleOp::Pad { mask, px }),
            None => push_length_binding(bindings, ThemeVarTarget::Pad, mask, l),
        },
        PropValue::MarginTop(o)
        | PropValue::MarginRight(o)
        | PropValue::MarginBottom(o)
        | PropValue::MarginLeft(o) => match o {
            OffsetExpr::Auto => ops.push(StyleOp::MarginAuto(mask)),
            OffsetExpr::Length(l) => match length_to_px_opt(l) {
                Some(px) => ops.push(StyleOp::Margin { mask, px }),
                None => push_length_binding(bindings, ThemeVarTarget::Margin, mask, l),
            },
        },
        PropValue::InsetTop(o)
        | PropValue::InsetRight(o)
        | PropValue::InsetBottom(o)
        | PropValue::InsetLeft(o) => match offset_to_iss_offset(o) {
            Some(off) => {
                if (mask & 0b0001) != 0 {
                    ops.push(StyleOp::PosTop(off));
                }
                if (mask & 0b0010) != 0 {
                    ops.push(StyleOp::PosRight(off));
                }
                if (mask & 0b0100) != 0 {
                    ops.push(StyleOp::PosBottom(off));
                }
                if (mask & 0b1000) != 0 {
                    ops.push(StyleOp::PosLeft(off));
                }
            }
            None => {
                if let OffsetExpr::Length(l) = o {
                    push_length_binding(bindings, ThemeVarTarget::PosOffset, mask, l);
                }
            }
        },
        PropValue::BorderTopWidth(l)
        | PropValue::BorderRightWidth(l)
        | PropValue::BorderBottomWidth(l)
        | PropValue::BorderLeftWidth(l) => match length_to_px_opt(l) {
            Some(px) => ops.push(StyleOp::BorderWidth { mask, px }),
            None => push_length_binding(bindings, ThemeVarTarget::BorderWidth, mask, l),
        },
        PropValue::BorderTopColor(c)
        | PropValue::BorderRightColor(c)
        | PropValue::BorderBottomColor(c)
        | PropValue::BorderLeftColor(c) => {
            if mask == 0b1111 || mask.count_ones() == 3 {
                match c {
                    ColorExpr::Solid(col) => ops.push(StyleOp::BorderColor(*col)),
                    ColorExpr::Inherit => {
                        ops.push(StyleOp::BorderColorKeyword(BorderColorKeyword::Inherit))
                    }
                    ColorExpr::CurrentColor { .. } => {
                        ops.push(StyleOp::BorderColorKeyword(BorderColorKeyword::Current))
                    }
                    ColorExpr::Token {
                        token,
                        alpha,
                        fallback,
                    } => push_color_binding(
                        bindings,
                        ThemeVarTarget::BorderColor,
                        0,
                        token,
                        *alpha,
                        *fallback,
                    ),
                }
            } else {
                match c {
                    ColorExpr::Solid(col) => ops.push(StyleOp::BorderSideColor { mask, color: *col }),
                    ColorExpr::Inherit => ops.push(StyleOp::BorderSideColorKeyword {
                        mask,
                        kw: BorderColorKeyword::Inherit,
                    }),
                    ColorExpr::CurrentColor { .. } => ops.push(StyleOp::BorderSideColorKeyword {
                        mask,
                        kw: BorderColorKeyword::Current,
                    }),
                    ColorExpr::Token {
                        token,
                        alpha,
                        fallback,
                    } => push_color_binding(
                        bindings,
                        ThemeVarTarget::BorderSideColor,
                        mask,
                        token,
                        *alpha,
                        *fallback,
                    ),
                }
            }
        }
        PropValue::BorderTopLeftRadius(l)
        | PropValue::BorderTopRightRadius(l)
        | PropValue::BorderBottomRightRadius(l)
        | PropValue::BorderBottomLeftRadius(l) => match length_to_px_opt(l) {
            Some(px) => ops.push(StyleOp::BorderRadius { mask, px }),
            None => push_length_binding(bindings, ThemeVarTarget::BorderRadius, mask, l),
        },
        PropValue::ScrollMarginTop(l)
        | PropValue::ScrollMarginRight(l)
        | PropValue::ScrollMarginBottom(l)
        | PropValue::ScrollMarginLeft(l) => {
            ops.push(StyleOp::ScrollMargin {
                mask,
                px: length_to_px_opt(l).unwrap_or(0.0),
            });
        }
        PropValue::ScrollPaddingTop(l)
        | PropValue::ScrollPaddingRight(l)
        | PropValue::ScrollPaddingBottom(l)
        | PropValue::ScrollPaddingLeft(l) => {
            ops.push(StyleOp::ScrollPadding {
                mask,
                px: length_to_px_opt(l).unwrap_or(0.0),
            });
        }
        _ => prop_value_to_legacy(val, ops, bindings),
    }
}

fn predicate_to_legacy<S: Storage>(
    pred: &Predicate<S>,
    dir: DirMask,
    tier: IntraTier,
) -> (VariantKey, SelectorChain) {
    let mut key = VariantKey::BASE;
    let mut chain = SelectorChain::EMPTY;

    if tier == IntraTier::Important {
        key = key.union(VariantKey::IMPORTANT);
    }
    if pred.vp_min_q != 0 {
        let px = f32::from(pred.vp_min_q) * 0.5;
        if (px - Breakpoint::SM_PX).abs() < 0.25 {
            key = key.union(VariantKey::SM);
        } else if (px - Breakpoint::MD_PX).abs() < 0.25 {
            key = key.union(VariantKey::MD);
        } else if (px - Breakpoint::LG_PX).abs() < 0.25 {
            key = key.union(VariantKey::LG);
        } else if (px - Breakpoint::XL_PX).abs() < 0.25 {
            key = key.union(VariantKey::XL);
        } else if (px - Breakpoint::XXL_PX).abs() < 0.25 {
            key = key.union(VariantKey::XXL);
        } else if let Some(next) = chain.push(SelectorAtom::ViewportMin(px_to_le_bytes(px))) {
            chain = next;
        }
    }
    if pred.vp_max_q != 0 {
        let px = f32::from(u16::MAX.saturating_sub(pred.vp_max_q)) * 0.5;
        if let Some(next) = chain.push(SelectorAtom::ViewportMax(px_to_le_bytes(px))) {
            chain = next;
        }
    }
    if pred.cq_min_q != 0 {
        let px = f32::from(pred.cq_min_q) * 0.5;
        if let Some(next) = chain.push(SelectorAtom::ContainerMin {
            px_le: px_to_le_bytes(px),
            name: InlineStr::EMPTY,
        }) {
            chain = next;
        }
    }
    if pred.cq_max_q != 0 {
        let px = f32::from(u16::MAX.saturating_sub(pred.cq_max_q)) * 0.5;
        if let Some(next) = chain.push(SelectorAtom::ContainerMax {
            px_le: px_to_le_bytes(px),
            name: InlineStr::EMPTY,
        }) {
            chain = next;
        }
    }
    if (pred.media_flags & MediaFlags::DARK) != 0 {
        key = key.union(VariantKey::DARK);
    }
    if (pred.media_flags & MediaFlags::MOTION_REDUCE) != 0 {
        if let Some(next) = chain.push(SelectorAtom::Media(MediaPref::MotionReduce)) {
            chain = next;
        }
    }
    if (pred.media_flags & MediaFlags::MOTION_SAFE) != 0 {
        if let Some(next) = chain.push(SelectorAtom::Media(MediaPref::MotionSafe)) {
            chain = next;
        }
    }
    if (pred.media_flags & MediaFlags::CONTRAST_MORE) != 0 {
        if let Some(next) = chain.push(SelectorAtom::Media(MediaPref::ContrastMore)) {
            chain = next;
        }
    }
    if (pred.media_flags & MediaFlags::CONTRAST_LESS) != 0 {
        if let Some(next) = chain.push(SelectorAtom::Media(MediaPref::ContrastLess)) {
            chain = next;
        }
    }
    if (pred.media_flags & MediaFlags::FORCED_COLORS) != 0 {
        if let Some(next) = chain.push(SelectorAtom::Media(MediaPref::ForcedColors)) {
            chain = next;
        }
    }
    if dir == DirMask::Rtl {
        if let Some(next) = chain.push(SelectorAtom::Media(MediaPref::Rtl)) {
            chain = next;
        }
    } else if dir == DirMask::Ltr {
        if let Some(next) = chain.push(SelectorAtom::Media(MediaPref::Ltr)) {
            chain = next;
        }
    }
    if pred.state_mask.contains(NodeStateFlags::HOVER) {
        key = key.union(VariantKey::HOVER);
    }
    if pred.state_mask.contains(NodeStateFlags::ACTIVE) {
        key = key.union(VariantKey::ACTIVE);
    }
    if pred.state_mask.contains(NodeStateFlags::FOCUS) {
        key = key.union(VariantKey::FOCUS);
    }
    if pred.state_mask.contains(NodeStateFlags::FOCUS_VISIBLE) {
        key = key.union(VariantKey::FOCUS_VISIBLE);
    }
    if pred.state_mask.contains(NodeStateFlags::DISABLED) {
        key = key.union(VariantKey::DISABLED);
    }

    for atom in pred.chain.as_ref() {
        let mapped = match atom {
            SpecAtom::Structural(s) => SelectorAtom::Structural(*s),
            SpecAtom::NthChild(ab) => SelectorAtom::NthChild(*ab),
            SpecAtom::NthLastChild(ab) => SelectorAtom::NthLastChild(*ab),
            SpecAtom::NthOfType(ab) => SelectorAtom::NthOfType(*ab),
            SpecAtom::NthLastOfType(ab) => SelectorAtom::NthLastOfType(*ab),
            SpecAtom::Group { state, name } => SelectorAtom::Group {
                state: *state,
                name: name.as_ref().map_or(InlineStr::EMPTY, |n| InlineStr::from_str(n.as_ref())),
            },
            SpecAtom::GroupNot { state, name } => SelectorAtom::GroupNot {
                state: *state,
                name: name.as_ref().map_or(InlineStr::EMPTY, |n| InlineStr::from_str(n.as_ref())),
            },
            SpecAtom::Peer { state, name } => SelectorAtom::Peer {
                state: *state,
                name: name.as_ref().map_or(InlineStr::EMPTY, |n| InlineStr::from_str(n.as_ref())),
            },
            SpecAtom::PeerNot { state, name } => SelectorAtom::PeerNot {
                state: *state,
                name: name.as_ref().map_or(InlineStr::EMPTY, |n| InlineStr::from_str(n.as_ref())),
            },
            SpecAtom::DirectChild => SelectorAtom::DirectChild,
            SpecAtom::AllDescendants => SelectorAtom::AllDescendants,
            SpecAtom::SelfState(s) => SelectorAtom::SelfState(*s),
            SpecAtom::NotState(s) => SelectorAtom::NotState(*s),
            SpecAtom::Pseudo(p) => SelectorAtom::Pseudo(*p),
            SpecAtom::Media(m) => SelectorAtom::Media(*m),
            SpecAtom::ContainerMin { px_q, name } => SelectorAtom::ContainerMin {
                px_le: px_to_le_bytes(f32::from(*px_q) * 0.5),
                name: name.as_ref().map_or(InlineStr::EMPTY, |n| InlineStr::from_str(n.as_ref())),
            },
            SpecAtom::ContainerMax { px_q, name } => SelectorAtom::ContainerMax {
                px_le: px_to_le_bytes(f32::from(u16::MAX.saturating_sub(*px_q)) * 0.5),
                name: name.as_ref().map_or(InlineStr::EMPTY, |n| InlineStr::from_str(n.as_ref())),
            },
            SpecAtom::HasState(s) => SelectorAtom::HasState(*s),
            SpecAtom::NotHas(s) => SelectorAtom::NotHas(*s),
            SpecAtom::HasArbitrary(s) => SelectorAtom::HasArbitrary(InlineStr::from_str(s.as_ref())),
            SpecAtom::InState(s) => SelectorAtom::InState(*s),
            SpecAtom::NotIn(s) => SelectorAtom::NotIn(*s),
            SpecAtom::InArbitrary(s) => SelectorAtom::InArbitrary(InlineStr::from_str(s.as_ref())),
            SpecAtom::GroupHas { state, name } => SelectorAtom::GroupHas {
                state: *state,
                name: name.as_ref().map_or(InlineStr::EMPTY, |n| InlineStr::from_str(n.as_ref())),
            },
            SpecAtom::GroupHasArbitrary { raw, name } => SelectorAtom::GroupHasArbitrary {
                raw: InlineStr::from_str(raw.as_ref()),
                name: name.as_ref().map_or(InlineStr::EMPTY, |n| InlineStr::from_str(n.as_ref())),
            },
            SpecAtom::PeerHas { state, name } => SelectorAtom::PeerHas {
                state: *state,
                name: name.as_ref().map_or(InlineStr::EMPTY, |n| InlineStr::from_str(n.as_ref())),
            },
            SpecAtom::PeerHasArbitrary { raw, name } => SelectorAtom::PeerHasArbitrary {
                raw: InlineStr::from_str(raw.as_ref()),
                name: name.as_ref().map_or(InlineStr::EMPTY, |n| InlineStr::from_str(n.as_ref())),
            },
            SpecAtom::NotGroup { state, name } => SelectorAtom::NotGroup {
                state: *state,
                name: name.as_ref().map_or(InlineStr::EMPTY, |n| InlineStr::from_str(n.as_ref())),
            },
            SpecAtom::NotPeer { state, name } => SelectorAtom::NotPeer {
                state: *state,
                name: name.as_ref().map_or(InlineStr::EMPTY, |n| InlineStr::from_str(n.as_ref())),
            },
            SpecAtom::NotNthChild(ab) => SelectorAtom::NotNthChild(*ab),
            SpecAtom::NotNthLastChild(ab) => SelectorAtom::NotNthLastChild(*ab),
            SpecAtom::NotNthOfType(ab) => SelectorAtom::NotNthOfType(*ab),
            SpecAtom::NotNthLastOfType(ab) => SelectorAtom::NotNthLastOfType(*ab),
            SpecAtom::NotArbitrary(s) => SelectorAtom::NotArbitrary(InlineStr::from_str(s.as_ref())),
            SpecAtom::Arbitrary(s) => SelectorAtom::Arbitrary(InlineStr::from_str(s.as_ref())),
            SpecAtom::Attr {
                kind,
                target,
                key: k,
                value,
                scope_name,
            } => {
                let expr = match value {
                    Some(v) => format!("{}={}", k.as_ref(), v.as_ref()),
                    None => k.as_ref().to_owned(),
                };
                if let Some(sc) = scope_name {
                    SelectorAtom::named_attr(*kind, *target, &expr, sc.as_ref())
                } else {
                    SelectorAtom::Attr {
                        kind: *kind,
                        target: *target,
                        expr: InlineStr::from_str(&expr),
                    }
                }
            }
        };
        if let Some(next) = chain.push(mapped) {
            chain = next;
        }
    }

    (key, chain)
}

fn push_text_str(ops: &mut Vec<StyleOp>, slot: TextStrSlot, s: &str) {
    ops.push(StyleOp::TextStrReset(slot));
    for chunk in s.as_bytes().chunks(10) {
        let mut bytes = [0u8; 10];
        bytes[..chunk.len()].copy_from_slice(chunk);
        ops.push(StyleOp::TextStrChunk {
            slot,
            len: chunk.len() as u8,
            bytes,
        });
    }
}

fn push_bg_image_str(ops: &mut Vec<StyleOp>, s: &str) {
    ops.push(StyleOp::BgImageStrReset);
    for chunk in s.as_bytes().chunks(10) {
        let mut bytes = [0u8; 10];
        bytes[..chunk.len()].copy_from_slice(chunk);
        ops.push(StyleOp::BgImageStrChunk {
            len: chunk.len() as u8,
            bytes,
        });
    }
}

fn length_to_px_opt<S: Storage>(l: &LengthExpr<S>) -> Option<f32> {
    match l {
        LengthExpr::Px(v) => Some(*v),
        LengthExpr::Rem(v) => Some(*v * 16.0),
        LengthExpr::Em(v) => Some(*v * 16.0),
        LengthExpr::Lh(v) => Some(*v * 24.0),
        _ => None,
    }
}

fn length_to_iss_length<S: Storage>(l: &LengthExpr<S>) -> Option<IssLength> {
    match l {
        LengthExpr::Px(v) => Some(IssLength::Px(*v)),
        LengthExpr::Rem(v) => Some(IssLength::Px(*v * 16.0)),
        LengthExpr::Em(v) => Some(IssLength::Px(*v * 16.0)),
        LengthExpr::Lh(v) => Some(IssLength::Px(*v * 24.0)),
        LengthExpr::Percent(p) => {
            if (*p - 100.0).abs() < 1e-4 {
                Some(IssLength::Full)
            } else {
                Some(IssLength::Percent(*p))
            }
        }
        LengthExpr::Viewport(u, v) if (*v - 100.0).abs() < 1e-4 => Some(match u {
            ViewportUnit::Vw | ViewportUnit::Vh => IssLength::Screen,
            ViewportUnit::Svw => IssLength::Svw,
            ViewportUnit::Lvw => IssLength::Lvw,
            ViewportUnit::Dvw => IssLength::Dvw,
            ViewportUnit::Svh => IssLength::Svh,
            ViewportUnit::Lvh => IssLength::Lvh,
            ViewportUnit::Dvh => IssLength::Dvh,
            _ => return None,
        }),
        LengthExpr::Linear { pct, px } => IssLength::calc_linear(*pct, *px),
        _ => None,
    }
}

fn size_to_iss_length<S: Storage>(s: &SizeExpr<S>) -> Option<IssLength> {
    match s {
        SizeExpr::Auto => Some(IssLength::Auto),
        SizeExpr::None => Some(IssLength::Auto),
        SizeExpr::MinContent => Some(IssLength::MinContent),
        SizeExpr::MaxContent => Some(IssLength::MaxContent),
        SizeExpr::FitContent => Some(IssLength::FitContent),
        SizeExpr::Ch(v) => Some(IssLength::Ch(*v)),
        SizeExpr::Length(l) => length_to_iss_length(l),
    }
}

fn reduce_percent_fraction(p: f32) -> (i16, u16) {
    // Try small denominators 1..=12 first (exact Tailwind fractions 1/2, 1/3, 2/3, 1/4, 1/5, 1/6, 1/12).
    for d in 1u16..=12 {
        let n_f = (p / 100.0) * f32::from(d);
        let n_r = n_f.round();
        if (n_f - n_r).abs() < 1e-3 && n_r >= f32::from(i16::MIN) && n_r <= f32::from(i16::MAX) {
            return (n_r as i16, d);
        }
    }
    fn gcd(mut a: u32, mut b: u32) -> u32 {
        while b != 0 {
            let t = a % b;
            a = b;
            b = t;
        }
        a.max(1)
    }
    let scaled = (p * 10.0).round() as i32;
    let g = gcd(scaled.unsigned_abs(), 1000);
    let num = (scaled / g as i32).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
    let den = (1000 / g).min(u32::from(u16::MAX)) as u16;
    (num, den.max(1))
}

fn offset_to_iss_offset<S: Storage>(o: &OffsetExpr<S>) -> Option<IssOffset> {
    match o {
        OffsetExpr::Auto => Some(IssOffset::Auto),
        OffsetExpr::Length(LengthExpr::Px(px)) => Some(IssOffset::Px(*px)),
        OffsetExpr::Length(LengthExpr::Rem(r)) => Some(IssOffset::Px(*r * 16.0)),
        OffsetExpr::Length(LengthExpr::Percent(p)) => {
            let (n, d) = reduce_percent_fraction(*p);
            Some(IssOffset::Fraction(n, d))
        }
        _ => None,
    }
}

fn length_to_bg_coord<S: Storage>(l: &LengthExpr<S>) -> BgCoord {
    match l {
        LengthExpr::Percent(p) => BgCoord::Percent(*p),
        _ => BgCoord::Px(length_to_px_opt(l).unwrap_or(0.0)),
    }
}

fn format_length_css<S: Storage>(l: &LengthExpr<S>) -> String {
    match l {
        LengthExpr::Px(v) => format!("{v}px"),
        LengthExpr::Rem(v) => format!("{v}rem"),
        LengthExpr::Em(v) => format!("{v}em"),
        LengthExpr::Lh(v) => format!("{v}lh"),
        LengthExpr::Percent(p) => format!("{p}%"),
        LengthExpr::Viewport(u, v) => {
            let suf = match u {
                ViewportUnit::Vw => "vw",
                ViewportUnit::Vh => "vh",
                ViewportUnit::Vmin => "vmin",
                ViewportUnit::Vmax => "vmax",
                ViewportUnit::Dvw => "dvw",
                ViewportUnit::Dvh => "dvh",
                ViewportUnit::Svw => "svw",
                ViewportUnit::Svh => "svh",
                ViewportUnit::Lvw => "lvw",
                ViewportUnit::Lvh => "lvh",
            };
            format!("{v}{suf}")
        }
        LengthExpr::Container(u, v) => {
            let suf = match u {
                crate::values::ContainerUnit::Cqw => "cqw",
                crate::values::ContainerUnit::Cqh => "cqh",
                crate::values::ContainerUnit::Cqi => "cqi",
                crate::values::ContainerUnit::Cqb => "cqb",
                crate::values::ContainerUnit::Cqmin => "cqmin",
                crate::values::ContainerUnit::Cqmax => "cqmax",
            };
            format!("{v}{suf}")
        }
        LengthExpr::Linear { pct, px } => {
            if *px >= 0.0 {
                format!("calc({pct}% + {px}px)")
            } else {
                format!("calc({pct}% - {}px)", -px)
            }
        }
        LengthExpr::Token { token, fallback_px } => match fallback_px {
            Some(fb) => format!("var({}, {fb}px)", token.name.as_ref()),
            None => format!("var({})", token.name.as_ref()),
        },
        LengthExpr::Calc(ops) => format_rpn_calc_css(ops.as_ref()),
    }
}

fn format_rpn_calc_css<S: Storage>(ops: &[crate::values::CalcOp<S>]) -> String {
    use crate::values::CalcOp;
    let mut stack: Vec<String> = Vec::new();
    for op in ops {
        match op {
            CalcOp::Px(v) => stack.push(format!("{v}px")),
            CalcOp::Rem(v) => stack.push(format!("{v}rem")),
            CalcOp::Em(v) => stack.push(format!("{v}em")),
            CalcOp::Lh(v) => stack.push(format!("{v}lh")),
            CalcOp::Percent(p) => stack.push(format!("{p}%")),
            CalcOp::Viewport(u, v) => stack.push(format_length_css(&LengthExpr::<S>::Viewport(*u, *v))),
            CalcOp::Container(u, v) => stack.push(format_length_css(&LengthExpr::<S>::Container(*u, *v))),
            CalcOp::Token(t) => stack.push(format!("var({})", t.name.as_ref())),
            CalcOp::Fallback => {
                if let (Some(fb), Some(prim)) = (stack.pop(), stack.pop()) {
                    if let Some(inner) = prim.strip_prefix("var(").and_then(|s| s.strip_suffix(')')) {
                        stack.push(format!("var({inner}, {fb})"));
                    } else {
                        stack.push(prim);
                    }
                }
            }
            CalcOp::Add => {
                if let (Some(r), Some(l)) = (stack.pop(), stack.pop()) {
                    stack.push(format!("({l} + {r})"));
                }
            }
            CalcOp::Sub => {
                if let (Some(r), Some(l)) = (stack.pop(), stack.pop()) {
                    stack.push(format!("({l} - {r})"));
                }
            }
            CalcOp::Mul(k) => {
                if let Some(l) = stack.pop() {
                    stack.push(format!("({l} * {k})"));
                }
            }
            CalcOp::Div(k) => {
                if let Some(l) = stack.pop() {
                    stack.push(format!("({l} / {k})"));
                }
            }
            CalcOp::Min => {
                if let (Some(r), Some(l)) = (stack.pop(), stack.pop()) {
                    stack.push(format!("min({l}, {r})"));
                }
            }
            CalcOp::Max => {
                if let (Some(r), Some(l)) = (stack.pop(), stack.pop()) {
                    stack.push(format!("max({l}, {r})"));
                }
            }
            CalcOp::Clamp => {
                if let (Some(hi), Some(val), Some(lo)) = (stack.pop(), stack.pop(), stack.pop()) {
                    stack.push(format!("clamp({lo}, {val}, {hi})"));
                }
            }
        }
    }
    let inner = stack.pop().unwrap_or_else(|| String::from("0px"));
    let trimmed = inner
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(&inner);
    if trimmed.starts_with("min(") || trimmed.starts_with("max(") || trimmed.starts_with("clamp(") {
        trimmed.to_owned()
    } else {
        format!("calc({trimmed})")
    }
}

fn format_color_css(c: IssColor) -> String {
    if c.a == 255 {
        format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
    } else {
        format!("#{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a)
    }
}

fn format_color_expr_css<S: Storage>(c: &ColorExpr<S>) -> String {
    match c {
        ColorExpr::Solid(col) => format_color_css(*col),
        ColorExpr::CurrentColor { .. } => String::from("currentColor"),
        ColorExpr::Inherit => String::from("inherit"),
        ColorExpr::Token { token, fallback, .. } => match fallback {
            Some(fb) => format!("var({}, {})", token.name.as_ref(), format_color_css(*fb)),
            None => format!("var({})", token.name.as_ref()),
        },
    }
}

fn format_token_expr<S: Storage>(expr: &TokenExpr<S>) -> String {
    match expr {
        TokenExpr::Color(c) => format_color_expr_css(c),
        TokenExpr::Length(l) => format_length_css(l),
        TokenExpr::Number(n) => format!("{n}"),
        TokenExpr::FontStack(fs) => fs
            .as_ref()
            .iter()
            .map(|e| match e {
                FontFamilyEntrySpec::Sans => "sans-serif",
                FontFamilyEntrySpec::Serif => "serif",
                FontFamilyEntrySpec::Mono => "monospace",
                FontFamilyEntrySpec::Named(n) => n.as_ref(),
            })
            .collect::<Vec<_>>()
            .join(", "),
        TokenExpr::Shadow(_) => String::from("none"),
        TokenExpr::Easing(e) => format_easing_css(*e),
        TokenExpr::Image(img) => format_paint_image_css(img),
        TokenExpr::Filter(_) => String::from("none"),
        TokenExpr::Alias { chain } => {
            if let Some(first) = chain.as_ref().first() {
                format!("var({})", first.name.as_ref())
            } else {
                String::new()
            }
        }
    }
}

fn format_easing_css(e: EasingSpec) -> String {
    match e {
        EasingSpec::Initial => String::from("initial"),
        EasingSpec::Linear => String::from("linear"),
        EasingSpec::EaseIn => String::from("ease-in"),
        EasingSpec::EaseOut => String::from("ease-out"),
        EasingSpec::EaseInOut => String::from("ease-in-out"),
        EasingSpec::CubicBezier([x1, y1, x2, y2]) => format!("cubic-bezier({x1},{y1},{x2},{y2})"),
        EasingSpec::Steps { count, pos } => {
            let pos_css = match pos {
                StepPosition::JumpEnd => "jump-end",
                StepPosition::JumpStart => "jump-start",
                StepPosition::JumpNone => "jump-none",
                StepPosition::JumpBoth => "jump-both",
            };
            format!("steps({count}, {pos_css})")
        }
    }
}

fn format_paint_image_css<S: Storage>(img: &PaintImageSpec<S>) -> String {
    match img {
        PaintImageSpec::Image(src) => match src {
            ImageSource::LocalFile { path, .. } => format!("url('{}')", path.as_ref()),
            ImageSource::InlineSvg { data } => format!("url('data:image/svg+xml,{}')", data.as_ref()),
            ImageSource::InlineBytes { .. } => String::from("url('data:image/png;base64,')"),
        },
        PaintImageSpec::Gradient(g) => format_gradient_css(g),
    }
}

fn format_gradient_css<S: Storage>(g: &GradientSpec<S>) -> String {
    let prefix = if g.repeating { "repeating-" } else { "" };
    let stops: Vec<String> = g
        .stops
        .as_ref()
        .iter()
        .map(|s| {
            let mut out = format_color_expr_css(&s.color);
            if let Some(ref p) = s.position {
                out.push(' ');
                out.push_str(&format_length_css(p));
            }
            if let Some(ref pe) = s.position_end {
                out.push(' ');
                out.push_str(&format_length_css(pe));
            }
            out
        })
        .collect();
    let stops_str = stops.join(", ");
    match &g.kind {
        GradientKind::Linear { direction } => {
            let dir_str = match direction {
                LinearDirection::AngleDeg(d) => format!("{d}deg"),
                LinearDirection::SideOrCorner(d) => format!("{}deg", d.angle_deg()),
            };
            format!("{prefix}linear-gradient({dir_str}, {stops_str})")
        }
        GradientKind::Radial { shape, size, center } => {
            let sh = match shape {
                RadialShape::Circle => "circle",
                RadialShape::Ellipse => "ellipse",
            };
            let sz = match size {
                RadialSizeSpec::Extent(e) => match e {
                    RadialExtent::ClosestSide => "closest-side",
                    RadialExtent::ClosestCorner => "closest-corner",
                    RadialExtent::FarthestSide => "farthest-side",
                    RadialExtent::FarthestCorner => "farthest-corner",
                }
                .to_owned(),
                RadialSizeSpec::ExplicitCircle(r) => format_length_css(r),
                RadialSizeSpec::ExplicitEllipse(rx, ry) => {
                    format!("{} {}", format_length_css(rx), format_length_css(ry))
                }
            };
            format!(
                "{prefix}radial-gradient({sh} {sz} at {} {}, {stops_str})",
                format_length_css(&center.0),
                format_length_css(&center.1)
            )
        }
        GradientKind::Conic { from_angle_deg, center } => format!(
            "{prefix}conic-gradient(from {from_angle_deg}deg at {} {}, {stops_str})",
            format_length_css(&center.0),
            format_length_css(&center.1)
        ),
    }
}

fn format_clip_shape_css<S: Storage>(shape: &ClipShapeSpec<S>) -> String {
    match shape {
        ClipShapeSpec::None => String::from("none"),
        ClipShapeSpec::Inset {
            top,
            right,
            bottom,
            left,
            radius,
            ref_box,
        } => {
            let mut s = format!(
                "inset({} {} {} {} round {} {} {} {})",
                format_length_css(top),
                format_length_css(right),
                format_length_css(bottom),
                format_length_css(left),
                format_length_css(&radius[0]),
                format_length_css(&radius[1]),
                format_length_css(&radius[2]),
                format_length_css(&radius[3]),
            );
            append_box_ref(&mut s, *ref_box);
            s
        }
        ClipShapeSpec::Circle {
            radius,
            center,
            ref_box,
        } => {
            let mut s = format!(
                "circle({} at {} {})",
                format_clip_radius(radius),
                format_length_css(&center.0),
                format_length_css(&center.1)
            );
            append_box_ref(&mut s, *ref_box);
            s
        }
        ClipShapeSpec::Ellipse {
            rx,
            ry,
            center,
            ref_box,
        } => {
            let mut s = format!(
                "ellipse({} {} at {} {})",
                format_clip_radius(rx),
                format_clip_radius(ry),
                format_length_css(&center.0),
                format_length_css(&center.1)
            );
            append_box_ref(&mut s, *ref_box);
            s
        }
        ClipShapeSpec::Polygon {
            fill_rule,
            points,
            ref_box,
        } => {
            let rule = match fill_rule {
                ClipFillRule::NonZero => "",
                ClipFillRule::EvenOdd => "evenodd, ",
            };
            let pts: Vec<String> = points
                .as_ref()
                .iter()
                .map(|(x, y)| format!("{} {}", format_length_css(x), format_length_css(y)))
                .collect();
            let mut s = format!("polygon({rule}{})", pts.join(", "));
            append_box_ref(&mut s, *ref_box);
            s
        }
        ClipShapeSpec::Path {
            fill_rule,
            verbs,
            ref_box,
        } => {
            let rule = match fill_rule {
                ClipFillRule::NonZero => "",
                ClipFillRule::EvenOdd => "evenodd, ",
            };
            let mut d = String::new();
            for v in verbs.as_ref() {
                match *v {
                    PathVerb::MoveTo(x, y) => d.push_str(&format!("M {x} {y} ")),
                    PathVerb::LineTo(x, y) => d.push_str(&format!("L {x} {y} ")),
                    PathVerb::QuadTo(cx, cy, x, y) => d.push_str(&format!("Q {cx} {cy} {x} {y} ")),
                    PathVerb::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                        d.push_str(&format!("C {c1x} {c1y} {c2x} {c2y} {x} {y} "))
                    }
                    PathVerb::Close => d.push_str("Z "),
                }
            }
            let mut s = format!("path({rule}'{}')", d.trim());
            append_box_ref(&mut s, *ref_box);
            s
        }
    }
}

fn format_clip_radius<S: Storage>(r: &ClipRadiusSpec<S>) -> String {
    match r {
        ClipRadiusSpec::Length(l) => format_length_css(l),
        ClipRadiusSpec::ClosestSide => String::from("closest-side"),
        ClipRadiusSpec::FarthestSide => String::from("farthest-side"),
    }
}

fn append_box_ref(s: &mut String, b: ClipBoxRef) {
    match b {
        ClipBoxRef::BorderBox => {}
        ClipBoxRef::PaddingBox => s.push_str(" padding-box"),
        ClipBoxRef::ContentBox => s.push_str(" content-box"),
        ClipBoxRef::MarginBox => s.push_str(" margin-box"),
    }
}

fn format_filter_ops_css(ops: &[FilterOp]) -> String {
    ops.iter()
        .map(|op| match *op {
            FilterOp::Blur(px) => format!("blur({px}px)"),
            FilterOp::Brightness(v) => format!("brightness({v})"),
            FilterOp::Contrast(v) => format!("contrast({v})"),
            FilterOp::Grayscale(v) => format!("grayscale({v})"),
            FilterOp::HueRotateDeg(d) => format!("hue-rotate({d}deg)"),
            FilterOp::Invert(v) => format!("invert({v})"),
            FilterOp::Opacity(v) => format!("opacity({v})"),
            FilterOp::Saturate(v) => format!("saturate({v})"),
            FilterOp::Sepia(v) => format!("sepia({v})"),
            FilterOp::DropShadow(ds) => format!(
                "drop-shadow({}px {}px {}px {})",
                ds.offset_x,
                ds.offset_y,
                ds.blur_sigma,
                format_color_css(ds.color)
            ),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn push_length_binding<S: Storage>(
    bindings: &mut Vec<ThemeVarBinding>,
    target: ThemeVarTarget,
    mask: u8,
    l: &LengthExpr<S>,
) {
    match l {
        LengthExpr::Token { token, fallback_px } => {
            let fb = fallback_px.map(|v| format!("{v}px")).unwrap_or_default();
            bindings.push(ThemeVarBinding::new(
                target,
                mask,
                false,
                OptF32::NONE,
                InlineStr::from_str(token.name.as_ref()),
                InlineStr::from_str(&fb),
            ));
        }
        _ => {
            let css = format_length_css(l);
            bindings.push(ThemeVarBinding::new(
                target,
                mask,
                false,
                OptF32::NONE,
                InlineStr::from_str(ThemeVarPayload::CALC_VAR_SENTINEL),
                InlineStr::from_str(&css),
            ));
        }
    }
}

fn push_color_binding<S: Storage>(
    bindings: &mut Vec<ThemeVarBinding>,
    target: ThemeVarTarget,
    mask: u8,
    token: &crate::token::TokenRef<S>,
    alpha: Option<AlphaMod>,
    fallback: Option<IssColor>,
) {
    let a = match alpha {
        Some(AlphaMod::Fixed(v)) => OptF32::some(v),
        None => OptF32::NONE,
    };
    let fb = fallback.map(format_color_css).unwrap_or_default();
    bindings.push(ThemeVarBinding::new(
        target,
        mask,
        false,
        a,
        InlineStr::from_str(token.name.as_ref()),
        InlineStr::from_str(&fb),
    ));
}

fn prop_value_to_legacy<S: Storage>(
    val: &PropValue<S>,
    ops: &mut Vec<StyleOp>,
    bindings: &mut Vec<ThemeVarBinding>,
) {
    match val {
        PropValue::Display(v) => ops.push(StyleOp::Display(*v)),
        PropValue::BoxSizing(v) => ops.push(StyleOp::BoxSizing(*v)),
        PropValue::Position(v) => ops.push(StyleOp::Position(*v)),
        PropValue::InsetTop(v) => match offset_to_iss_offset(v) {
            Some(o) => ops.push(StyleOp::PosTop(o)),
            None => {
                if let OffsetExpr::Length(l) = v {
                    push_length_binding(bindings, ThemeVarTarget::PosOffset, 0b0001, l);
                }
            }
        },
        PropValue::InsetRight(v) => match offset_to_iss_offset(v) {
            Some(o) => ops.push(StyleOp::PosRight(o)),
            None => {
                if let OffsetExpr::Length(l) = v {
                    push_length_binding(bindings, ThemeVarTarget::PosOffset, 0b0010, l);
                }
            }
        },
        PropValue::InsetBottom(v) => match offset_to_iss_offset(v) {
            Some(o) => ops.push(StyleOp::PosBottom(o)),
            None => {
                if let OffsetExpr::Length(l) = v {
                    push_length_binding(bindings, ThemeVarTarget::PosOffset, 0b0100, l);
                }
            }
        },
        PropValue::InsetLeft(v) => match offset_to_iss_offset(v) {
            Some(o) => ops.push(StyleOp::PosLeft(o)),
            None => {
                if let OffsetExpr::Length(l) = v {
                    push_length_binding(bindings, ThemeVarTarget::PosOffset, 0b1000, l);
                }
            }
        },
        PropValue::ZIndex(v) => ops.push(StyleOp::ZIndex(*v)),
        PropValue::PaddingTop(v) => match length_to_px_opt(v) {
            Some(px) => ops.push(StyleOp::Pad { mask: 0b0001, px }),
            None => push_length_binding(bindings, ThemeVarTarget::Pad, 0b0001, v),
        },
        PropValue::PaddingRight(v) => match length_to_px_opt(v) {
            Some(px) => ops.push(StyleOp::Pad { mask: 0b0010, px }),
            None => push_length_binding(bindings, ThemeVarTarget::Pad, 0b0010, v),
        },
        PropValue::PaddingBottom(v) => match length_to_px_opt(v) {
            Some(px) => ops.push(StyleOp::Pad { mask: 0b0100, px }),
            None => push_length_binding(bindings, ThemeVarTarget::Pad, 0b0100, v),
        },
        PropValue::PaddingLeft(v) => match length_to_px_opt(v) {
            Some(px) => ops.push(StyleOp::Pad { mask: 0b1000, px }),
            None => push_length_binding(bindings, ThemeVarTarget::Pad, 0b1000, v),
        },
        PropValue::MarginTop(v) => match v {
            OffsetExpr::Auto => ops.push(StyleOp::MarginAuto(0b0001)),
            OffsetExpr::Length(l) => match length_to_px_opt(l) {
                Some(px) => ops.push(StyleOp::Margin { mask: 0b0001, px }),
                None => push_length_binding(bindings, ThemeVarTarget::Margin, 0b0001, l),
            },
        },
        PropValue::MarginRight(v) => match v {
            OffsetExpr::Auto => ops.push(StyleOp::MarginAuto(0b0010)),
            OffsetExpr::Length(l) => match length_to_px_opt(l) {
                Some(px) => ops.push(StyleOp::Margin { mask: 0b0010, px }),
                None => push_length_binding(bindings, ThemeVarTarget::Margin, 0b0010, l),
            },
        },
        PropValue::MarginBottom(v) => match v {
            OffsetExpr::Auto => ops.push(StyleOp::MarginAuto(0b0100)),
            OffsetExpr::Length(l) => match length_to_px_opt(l) {
                Some(px) => ops.push(StyleOp::Margin { mask: 0b0100, px }),
                None => push_length_binding(bindings, ThemeVarTarget::Margin, 0b0100, l),
            },
        },
        PropValue::MarginLeft(v) => match v {
            OffsetExpr::Auto => ops.push(StyleOp::MarginAuto(0b1000)),
            OffsetExpr::Length(l) => match length_to_px_opt(l) {
                Some(px) => ops.push(StyleOp::Margin { mask: 0b1000, px }),
                None => push_length_binding(bindings, ThemeVarTarget::Margin, 0b1000, l),
            },
        },
        PropValue::SpaceX(v) => ops.push(StyleOp::SpaceX(length_to_px_opt(v).unwrap_or(0.0))),
        PropValue::SpaceY(v) => ops.push(StyleOp::SpaceY(length_to_px_opt(v).unwrap_or(0.0))),
        PropValue::SpaceXReverse(v) if *v => ops.push(StyleOp::SpaceXReverse),
        PropValue::SpaceYReverse(v) if *v => ops.push(StyleOp::SpaceYReverse),
        PropValue::SpaceXReverse(_) | PropValue::SpaceYReverse(_) => {}
        PropValue::Width(v) => match size_to_iss_length(v) {
            Some(l) => ops.push(StyleOp::Width(l)),
            None => {
                if let SizeExpr::Length(l) = v {
                    push_length_binding(bindings, ThemeVarTarget::Width, 0, l);
                }
            }
        },
        PropValue::Height(v) => match size_to_iss_length(v) {
            Some(l) => ops.push(StyleOp::Height(l)),
            None => {
                if let SizeExpr::Length(l) = v {
                    push_length_binding(bindings, ThemeVarTarget::Height, 0, l);
                }
            }
        },
        PropValue::MinWidth(v) => match size_to_iss_length(v) {
            Some(l) => ops.push(StyleOp::MinWidth(l)),
            None => {
                if let SizeExpr::Length(l) = v {
                    push_length_binding(bindings, ThemeVarTarget::MinWidth, 0, l);
                }
            }
        },
        PropValue::MaxWidth(v) => match size_to_iss_length(v) {
            Some(l) => ops.push(StyleOp::MaxWidth(l)),
            None => {
                if let SizeExpr::Length(l) = v {
                    push_length_binding(bindings, ThemeVarTarget::MaxWidth, 0, l);
                }
            }
        },
        PropValue::MinHeight(v) => match size_to_iss_length(v) {
            Some(l) => ops.push(StyleOp::MinHeight(l)),
            None => {
                if let SizeExpr::Length(l) = v {
                    push_length_binding(bindings, ThemeVarTarget::MinHeight, 0, l);
                }
            }
        },
        PropValue::MaxHeight(v) => match size_to_iss_length(v) {
            Some(l) => ops.push(StyleOp::MaxHeight(l)),
            None => {
                if let SizeExpr::Length(l) = v {
                    push_length_binding(bindings, ThemeVarTarget::MaxHeight, 0, l);
                }
            }
        },
        PropValue::AspectRatio(v) => ops.push(StyleOp::AspectRatio(*v)),
        PropValue::GapX(v) => match length_to_px_opt(v) {
            Some(px) => ops.push(StyleOp::Gap { mask: 0b01, px }),
            None => push_length_binding(bindings, ThemeVarTarget::Gap, 0b01, v),
        },
        PropValue::GapY(v) => match length_to_px_opt(v) {
            Some(px) => ops.push(StyleOp::Gap { mask: 0b10, px }),
            None => push_length_binding(bindings, ThemeVarTarget::Gap, 0b10, v),
        },
        PropValue::FlexDirection(v) => ops.push(StyleOp::FlexDirection(*v)),
        PropValue::FlexWrap(v) => ops.push(StyleOp::FlexWrap(*v)),
        PropValue::FlexBasis(v) => {
            if let Some(l) = size_to_iss_length(v) {
                ops.push(StyleOp::FlexBasis(l));
            }
        }
        PropValue::FlexGrow(v) => ops.push(StyleOp::FlexGrow(*v)),
        PropValue::FlexShrink(v) => ops.push(StyleOp::FlexShrink(*v)),
        PropValue::Order(v) => ops.push(StyleOp::Order(*v)),
        PropValue::GridTemplateColumns(v) => push_grid_template(ops, v, true),
        PropValue::GridTemplateRows(v) => push_grid_template(ops, v, false),
        PropValue::GridColumnStart(v) => ops.push(StyleOp::GridColStart(*v)),
        PropValue::GridColumnEnd(v) => ops.push(StyleOp::GridColEnd(*v)),
        PropValue::GridRowStart(v) => ops.push(StyleOp::GridRowStart(*v)),
        PropValue::GridRowEnd(v) => ops.push(StyleOp::GridRowEnd(*v)),
        PropValue::GridAutoFlow(v) => ops.push(StyleOp::GridAutoFlow(*v)),
        PropValue::GridAutoColumns(v) => {
            ops.push(StyleOp::GridAutoColumns(CompactGridTrack::from_track(
                grid_track_spec_to_legacy(v),
            )));
        }
        PropValue::GridAutoRows(v) => {
            ops.push(StyleOp::GridAutoRows(CompactGridTrack::from_track(
                grid_track_spec_to_legacy(v),
            )));
        }
        PropValue::JustifyContent(v) => ops.push(StyleOp::JustifyContent(*v)),
        PropValue::JustifyItems(v) => ops.push(StyleOp::JustifyItems(*v)),
        PropValue::JustifySelf(v) => ops.push(StyleOp::JustifySelf(*v)),
        PropValue::AlignContent(v) => ops.push(StyleOp::AlignContent(*v)),
        PropValue::AlignItems(v) => ops.push(StyleOp::AlignItems(*v)),
        PropValue::AlignSelf(v) => ops.push(StyleOp::AlignSelf(*v)),
        PropValue::OverflowX(v) => ops.push(StyleOp::OverflowX(*v)),
        PropValue::OverflowY(v) => ops.push(StyleOp::OverflowY(*v)),
        PropValue::OverscrollX(v) => ops.push(StyleOp::OverscrollX(*v)),
        PropValue::OverscrollY(v) => ops.push(StyleOp::OverscrollY(*v)),
        PropValue::Float(v) => ops.push(StyleOp::Float(*v)),
        PropValue::Clear(v) => ops.push(StyleOp::Clear(*v)),
        PropValue::ObjectFit(v) => ops.push(StyleOp::ObjectFit(*v)),
        PropValue::ObjectPosition(v) => ops.push(StyleOp::ObjectPosition(*v)),
        PropValue::Columns(v) => ops.push(StyleOp::Columns(*v)),
        PropValue::BreakBefore(v) => ops.push(StyleOp::BreakBefore(*v)),
        PropValue::BreakAfter(v) => ops.push(StyleOp::BreakAfter(*v)),
        PropValue::BreakInside(v) => ops.push(StyleOp::BreakInside(*v)),
        PropValue::BoxDecorationBreak(v) => ops.push(StyleOp::BoxDecorationBreak(*v)),
        PropValue::BorderCollapse(v) => ops.push(StyleOp::BorderCollapse(*v)),
        PropValue::BorderSpacingX(v) => {
            ops.push(StyleOp::BorderSpacingX(length_to_px_opt(v).unwrap_or(0.0)));
        }
        PropValue::BorderSpacingY(v) => {
            ops.push(StyleOp::BorderSpacingY(length_to_px_opt(v).unwrap_or(0.0)));
        }
        PropValue::TableLayout(v) => ops.push(StyleOp::TableLayout(*v)),
        PropValue::CaptionSide(v) => ops.push(StyleOp::CaptionSide(*v)),
        PropValue::ContainerType(v) => ops.push(StyleOp::ContainerType(*v)),
        PropValue::ContainerName(v) => {
            if let Some(ref name) = v.0 {
                push_text_str(ops, TextStrSlot::ContainerName, name.as_ref());
            }
        }
        PropValue::Zoom(v) => {
            if (*v - 1.0).abs() < 1e-4 {
                ops.push(StyleOp::ZoomNormal);
            } else {
                ops.push(StyleOp::Zoom(*v));
            }
        }
        PropValue::BackgroundColor(v) => match v {
            ColorExpr::Solid(c) => ops.push(StyleOp::Bg(*c)),
            ColorExpr::Inherit => ops.push(StyleOp::BgColorKeyword(BgColorKeyword::Inherit)),
            ColorExpr::CurrentColor { .. } => {
                ops.push(StyleOp::BgColorKeyword(BgColorKeyword::Current))
            }
            ColorExpr::Token { token, alpha, fallback } => {
                push_color_binding(bindings, ThemeVarTarget::Bg, 0, token, *alpha, *fallback);
            }
        },
        PropValue::BackgroundImage(decl) => match decl {
            BgImageDecl::None => ops.push(StyleOp::BgImageNone),
            BgImageDecl::Explicit(layers) => {
                let css = layers
                    .as_ref()
                    .iter()
                    .map(|l| format_paint_image_css(&l.source))
                    .collect::<Vec<_>>()
                    .join(", ");
                push_bg_image_str(ops, &css);
            }
            BgImageDecl::Slots { slots, .. } => {
                if let Some(ref kind) = slots.kind {
                    match kind {
                        GradientKind::Linear { direction } => match direction {
                            LinearDirection::AngleDeg(d) => ops.push(StyleOp::BgLinearAngle(*d)),
                            LinearDirection::SideOrCorner(d) => ops.push(StyleOp::BgLinearDir(*d)),
                        },
                        GradientKind::Radial { center, .. } => {
                            ops.push(StyleOp::BgRadial);
                            let cx = length_to_bg_coord(&center.0);
                            let cy = length_to_bg_coord(&center.1);
                            if cx != BgCoord::Percent(50.0) || cy != BgCoord::Percent(50.0) {
                                ops.push(StyleOp::BgGradAtX(cx));
                                ops.push(StyleOp::BgGradAtY(cy));
                            }
                        }
                        GradientKind::Conic { from_angle_deg, center } => {
                            ops.push(StyleOp::BgConic(*from_angle_deg));
                            let cx = length_to_bg_coord(&center.0);
                            let cy = length_to_bg_coord(&center.1);
                            if cx != BgCoord::Percent(50.0) || cy != BgCoord::Percent(50.0) {
                                ops.push(StyleOp::BgGradAtX(cx));
                                ops.push(StyleOp::BgGradAtY(cy));
                            }
                        }
                    }
                }
                if let Some(sh) = slots.radial_shape {
                    ops.push(StyleOp::BgRadialShape(sh));
                }
                if let Some(ex) = slots.radial_extent {
                    ops.push(StyleOp::BgRadialExtent(ex));
                }
                if let Some((ref gx, ref gy)) = slots.grad_at {
                    ops.push(StyleOp::BgGradAtX(length_to_bg_coord(gx)));
                    ops.push(StyleOp::BgGradAtY(length_to_bg_coord(gy)));
                }
                if let Some(i) = slots.interp {
                    ops.push(StyleOp::BgInterp(i));
                }
                if let Some(ref f) = slots.from {
                    match &f.color {
                        ColorExpr::Solid(c) => ops.push(StyleOp::BgFromColor(*c)),
                        ColorExpr::Inherit => {
                            ops.push(StyleOp::BgFromColorKeyword(BgColorKeyword::Inherit))
                        }
                        ColorExpr::CurrentColor { .. } => {
                            ops.push(StyleOp::BgFromColorKeyword(BgColorKeyword::Current))
                        }
                        ColorExpr::Token { token, alpha, fallback } => push_color_binding(
                            bindings,
                            ThemeVarTarget::BgFromColor,
                            0,
                            token,
                            *alpha,
                            *fallback,
                        ),
                    }
                    if let Some(LengthExpr::Percent(p)) = f.position {
                        ops.push(StyleOp::BgFromPos(p));
                    }
                }
                if let Some(LengthExpr::Percent(p)) = slots.from_pos {
                    ops.push(StyleOp::BgFromPos(p));
                }
                match &slots.via {
                    ViaSlot::Unset => {}
                    ViaSlot::Cleared => ops.push(StyleOp::BgViaNone),
                    ViaSlot::Set(v) => {
                        match &v.color {
                            ColorExpr::Solid(c) => ops.push(StyleOp::BgViaColor(*c)),
                            ColorExpr::Inherit => {
                                ops.push(StyleOp::BgViaColorKeyword(BgColorKeyword::Inherit))
                            }
                            ColorExpr::CurrentColor { .. } => {
                                ops.push(StyleOp::BgViaColorKeyword(BgColorKeyword::Current))
                            }
                            ColorExpr::Token { token, alpha, fallback } => push_color_binding(
                                bindings,
                                ThemeVarTarget::BgViaColor,
                                0,
                                token,
                                *alpha,
                                *fallback,
                            ),
                        }
                        if let Some(LengthExpr::Percent(p)) = v.position {
                            ops.push(StyleOp::BgViaPos(p));
                        }
                    }
                }
                if let Some(LengthExpr::Percent(p)) = slots.via_pos {
                    ops.push(StyleOp::BgViaPos(p));
                }
                if let Some(ref t) = slots.to {
                    match &t.color {
                        ColorExpr::Solid(c) => ops.push(StyleOp::BgToColor(*c)),
                        ColorExpr::Inherit => {
                            ops.push(StyleOp::BgToColorKeyword(BgColorKeyword::Inherit))
                        }
                        ColorExpr::CurrentColor { .. } => {
                            ops.push(StyleOp::BgToColorKeyword(BgColorKeyword::Current))
                        }
                        ColorExpr::Token { token, alpha, fallback } => push_color_binding(
                            bindings,
                            ThemeVarTarget::BgToColor,
                            0,
                            token,
                            *alpha,
                            *fallback,
                        ),
                    }
                    if let Some(LengthExpr::Percent(p)) = t.position {
                        ops.push(StyleOp::BgToPos(p));
                    }
                }
                if let Some(LengthExpr::Percent(p)) = slots.to_pos {
                    ops.push(StyleOp::BgToPos(p));
                }
                if let Some(sz) = slots.size {
                    match sz {
                        BgSize::Auto => ops.push(StyleOp::BgSizePreset(BgSizePreset::Auto)),
                        BgSize::Cover => ops.push(StyleOp::BgSizePreset(BgSizePreset::Cover)),
                        BgSize::Contain => ops.push(StyleOp::BgSizePreset(BgSizePreset::Contain)),
                        BgSize::Custom(w, h) => {
                            ops.push(StyleOp::BgSizeX(w));
                            ops.push(StyleOp::BgSizeY(h));
                        }
                    }
                }
                if let Some((ref x, ref y)) = slots.position {
                    ops.push(StyleOp::BgPosX(length_to_bg_coord(x)));
                    ops.push(StyleOp::BgPosY(length_to_bg_coord(y)));
                }
                if let Some(r) = slots.repeat {
                    ops.push(StyleOp::BgRepeat(r));
                }
                if let Some(o) = slots.origin {
                    ops.push(StyleOp::BgOrigin(o));
                }
                if let Some(c) = slots.clip {
                    ops.push(StyleOp::BgClip(c));
                }
                if let Some(a) = slots.attachment {
                    ops.push(StyleOp::BgAttachment(a));
                }
                if let Some(b) = slots.blend {
                    ops.push(StyleOp::BgBlendMode(b));
                }
            }
        },
        PropValue::BorderTopWidth(v) => match length_to_px_opt(v) {
            Some(px) => ops.push(StyleOp::BorderWidth { mask: 0b0001, px }),
            None => push_length_binding(bindings, ThemeVarTarget::BorderWidth, 0b0001, v),
        },
        PropValue::BorderRightWidth(v) => match length_to_px_opt(v) {
            Some(px) => ops.push(StyleOp::BorderWidth { mask: 0b0010, px }),
            None => push_length_binding(bindings, ThemeVarTarget::BorderWidth, 0b0010, v),
        },
        PropValue::BorderBottomWidth(v) => match length_to_px_opt(v) {
            Some(px) => ops.push(StyleOp::BorderWidth { mask: 0b0100, px }),
            None => push_length_binding(bindings, ThemeVarTarget::BorderWidth, 0b0100, v),
        },
        PropValue::BorderLeftWidth(v) => match length_to_px_opt(v) {
            Some(px) => ops.push(StyleOp::BorderWidth { mask: 0b1000, px }),
            None => push_length_binding(bindings, ThemeVarTarget::BorderWidth, 0b1000, v),
        },
        PropValue::BorderTopColor(v) => push_border_side_color(ops, bindings, 0b0001, v),
        PropValue::BorderRightColor(v) => push_border_side_color(ops, bindings, 0b0010, v),
        PropValue::BorderBottomColor(v) => push_border_side_color(ops, bindings, 0b0100, v),
        PropValue::BorderLeftColor(v) => push_border_side_color(ops, bindings, 0b1000, v),
        PropValue::BorderStyle(v) => ops.push(StyleOp::BorderStyle(*v)),
        PropValue::BorderTopLeftRadius(v) => match length_to_px_opt(v) {
            Some(px) => ops.push(StyleOp::BorderRadius { mask: 0b0001, px }),
            None => push_length_binding(bindings, ThemeVarTarget::BorderRadius, 0b0001, v),
        },
        PropValue::BorderTopRightRadius(v) => match length_to_px_opt(v) {
            Some(px) => ops.push(StyleOp::BorderRadius { mask: 0b0010, px }),
            None => push_length_binding(bindings, ThemeVarTarget::BorderRadius, 0b0010, v),
        },
        PropValue::BorderBottomRightRadius(v) => match length_to_px_opt(v) {
            Some(px) => ops.push(StyleOp::BorderRadius { mask: 0b0100, px }),
            None => push_length_binding(bindings, ThemeVarTarget::BorderRadius, 0b0100, v),
        },
        PropValue::BorderBottomLeftRadius(v) => match length_to_px_opt(v) {
            Some(px) => ops.push(StyleOp::BorderRadius { mask: 0b1000, px }),
            None => push_length_binding(bindings, ThemeVarTarget::BorderRadius, 0b1000, v),
        },
        PropValue::BoxShadow(decl) => match decl {
            BoxShadowDecl::None => ops.push(StyleOp::Shadow(ShadowPreset::None)),
            BoxShadowDecl::Explicit(items) => {
                if let Some(first) = items.as_ref().first() {
                    let cs = CompactShadow::from_px(
                        length_to_px_opt(&first.offset_x).unwrap_or(0.0),
                        length_to_px_opt(&first.offset_y).unwrap_or(0.0),
                        length_to_px_opt(&first.blur).unwrap_or(0.0),
                        length_to_px_opt(&first.spread).unwrap_or(0.0),
                        first.color.resolve_concrete(IssColor::BLACK).unwrap_or(IssColor::BLACK),
                    );
                    if first.inset {
                        ops.push(StyleOp::InsetShadowCustom(cs));
                    } else {
                        ops.push(StyleOp::ShadowCustom(cs));
                    }
                }
            }
            BoxShadowDecl::Slots { slots, .. } => {
                if let Some(p) = slots.outer_preset {
                    ops.push(StyleOp::Shadow(p));
                }
                if let Some(ref c) = slots.outer_color {
                    match c {
                        ColorExpr::Solid(col) => ops.push(StyleOp::ShadowColor(ShadowColor::Color(*col))),
                        ColorExpr::Inherit => ops.push(StyleOp::ShadowColor(ShadowColor::Inherit)),
                        ColorExpr::CurrentColor { .. } => {
                            ops.push(StyleOp::ShadowColor(ShadowColor::Current))
                        }
                        ColorExpr::Token { token, alpha, fallback } => push_color_binding(
                            bindings,
                            ThemeVarTarget::ShadowColor,
                            0,
                            token,
                            *alpha,
                            *fallback,
                        ),
                    }
                }
                if let Some(a) = slots.outer_alpha {
                    ops.push(StyleOp::ShadowAlpha(a));
                }
                if let Some(p) = slots.inset_preset {
                    let ip = match p {
                        ShadowPreset::None => InsetShadowPreset::None,
                        ShadowPreset::TwoXs => InsetShadowPreset::TwoXs,
                        ShadowPreset::Xs => InsetShadowPreset::Xs,
                        _ => InsetShadowPreset::Sm,
                    };
                    ops.push(StyleOp::InsetShadow(ip));
                }
                if let Some(ref c) = slots.inset_color {
                    match c {
                        ColorExpr::Solid(col) => {
                            ops.push(StyleOp::InsetShadowColor(ShadowColor::Color(*col)))
                        }
                        ColorExpr::Inherit => {
                            ops.push(StyleOp::InsetShadowColor(ShadowColor::Inherit))
                        }
                        ColorExpr::CurrentColor { .. } => {
                            ops.push(StyleOp::InsetShadowColor(ShadowColor::Current))
                        }
                        ColorExpr::Token { token, alpha, fallback } => push_color_binding(
                            bindings,
                            ThemeVarTarget::InsetShadowColor,
                            0,
                            token,
                            *alpha,
                            *fallback,
                        ),
                    }
                }
                if let Some(a) = slots.inset_alpha {
                    ops.push(StyleOp::InsetShadowAlpha(a));
                }
            }
        },
        PropValue::OutlineWidth(v) => {
            ops.push(StyleOp::OutlineWidth(length_to_px_opt(v).unwrap_or(0.0)));
        }
        PropValue::OutlineStyle(v) => ops.push(StyleOp::OutlineStyle(*v)),
        PropValue::OutlineColor(v) => match v {
            ColorExpr::Solid(c) => ops.push(StyleOp::OutlineColor(OutlineColor::Color(*c))),
            ColorExpr::Inherit => ops.push(StyleOp::OutlineColor(OutlineColor::Inherit)),
            ColorExpr::CurrentColor { .. } => ops.push(StyleOp::OutlineColor(OutlineColor::Current)),
            ColorExpr::Token { token, alpha, fallback } => push_color_binding(
                bindings,
                ThemeVarTarget::OutlineColor,
                0,
                token,
                *alpha,
                *fallback,
            ),
        },
        PropValue::OutlineOffset(v) => {
            ops.push(StyleOp::OutlineOffset(length_to_px_opt(v).unwrap_or(0.0)));
        }
        PropValue::Ring(r) => {
            if let Some(ref w) = r.width {
                ops.push(StyleOp::RingWidth(length_to_px_opt(w).unwrap_or(0.0)));
            }
            if let Some(ref c) = r.color {
                match c {
                    ColorExpr::Solid(col) => ops.push(StyleOp::RingColor(*col)),
                    ColorExpr::Inherit => {
                        ops.push(StyleOp::RingColorKeyword(BorderColorKeyword::Inherit))
                    }
                    ColorExpr::CurrentColor { .. } => {
                        ops.push(StyleOp::RingColorKeyword(BorderColorKeyword::Current))
                    }
                    ColorExpr::Token { token, alpha, fallback } => push_color_binding(
                        bindings,
                        ThemeVarTarget::RingColor,
                        0,
                        token,
                        *alpha,
                        *fallback,
                    ),
                }
            }
            if r.inset == Some(true) {
                ops.push(StyleOp::RingInset);
            }
            if let Some(ref iw) = r.inset_width {
                ops.push(StyleOp::InsetRingWidth(length_to_px_opt(iw).unwrap_or(0.0)));
            }
            if let Some(ref ic) = r.inset_color {
                match ic {
                    ColorExpr::Solid(col) => {
                        ops.push(StyleOp::InsetRingColor(ShadowColor::Color(*col)))
                    }
                    ColorExpr::Inherit => ops.push(StyleOp::InsetRingColor(ShadowColor::Inherit)),
                    ColorExpr::CurrentColor { .. } => {
                        ops.push(StyleOp::InsetRingColor(ShadowColor::Current))
                    }
                    ColorExpr::Token { token, alpha, fallback } => push_color_binding(
                        bindings,
                        ThemeVarTarget::InsetRingColor,
                        0,
                        token,
                        *alpha,
                        *fallback,
                    ),
                }
            }
        }
        PropValue::DivideX(v) => {
            if let Some(l) = v {
                ops.push(StyleOp::DivideX(length_to_px_opt(l).unwrap_or(0.0)));
            }
        }
        PropValue::DivideY(v) => {
            if let Some(l) = v {
                ops.push(StyleOp::DivideY(length_to_px_opt(l).unwrap_or(0.0)));
            }
        }
        PropValue::DivideColor(v) => match v {
            ColorExpr::Solid(c) => ops.push(StyleOp::DivideColor(*c)),
            ColorExpr::Inherit => {
                ops.push(StyleOp::DivideColorKeyword(BorderColorKeyword::Inherit))
            }
            ColorExpr::CurrentColor { .. } => {
                ops.push(StyleOp::DivideColorKeyword(BorderColorKeyword::Current))
            }
            ColorExpr::Token { token, alpha, fallback } => push_color_binding(
                bindings,
                ThemeVarTarget::DivideColor,
                0,
                token,
                *alpha,
                *fallback,
            ),
        },
        PropValue::DivideStyle(v) => ops.push(StyleOp::DivideStyle(*v)),
        PropValue::DivideXReverse(v) if *v => ops.push(StyleOp::DivideXReverse),
        PropValue::DivideYReverse(v) if *v => ops.push(StyleOp::DivideYReverse),
        PropValue::DivideXReverse(_) | PropValue::DivideYReverse(_) => {}
        PropValue::SvgFill(v) => match v {
            SvgPaintSpec::Unset => {}
            SvgPaintSpec::None => ops.push(StyleOp::SvgFill(SvgPaint::None)),
            SvgPaintSpec::Inherit => ops.push(StyleOp::SvgFill(SvgPaint::Inherit)),
            SvgPaintSpec::Current => ops.push(StyleOp::SvgFill(SvgPaint::Current)),
            SvgPaintSpec::Color(ColorExpr::Solid(c)) => ops.push(StyleOp::SvgFill(SvgPaint::Color(*c))),
            SvgPaintSpec::Color(ColorExpr::Token { token, alpha, fallback }) => push_color_binding(
                bindings,
                ThemeVarTarget::SvgFill,
                0,
                token,
                *alpha,
                *fallback,
            ),
            SvgPaintSpec::Color(_) => ops.push(StyleOp::SvgFill(SvgPaint::Current)),
        },
        PropValue::SvgStroke(v) => match v {
            SvgPaintSpec::Unset => {}
            SvgPaintSpec::None => ops.push(StyleOp::SvgStroke(SvgPaint::None)),
            SvgPaintSpec::Inherit => ops.push(StyleOp::SvgStroke(SvgPaint::Inherit)),
            SvgPaintSpec::Current => ops.push(StyleOp::SvgStroke(SvgPaint::Current)),
            SvgPaintSpec::Color(ColorExpr::Solid(c)) => ops.push(StyleOp::SvgStroke(SvgPaint::Color(*c))),
            SvgPaintSpec::Color(ColorExpr::Token { token, alpha, fallback }) => push_color_binding(
                bindings,
                ThemeVarTarget::SvgStroke,
                0,
                token,
                *alpha,
                *fallback,
            ),
            SvgPaintSpec::Color(_) => ops.push(StyleOp::SvgStroke(SvgPaint::Current)),
        },
        PropValue::SvgStrokeWidth(v) => {
            if let Some(l) = v {
                ops.push(StyleOp::SvgStrokeWidth {
                    val: length_to_px_opt(l).unwrap_or(1.0),
                    is_px: false,
                });
            }
        }
        PropValue::Opacity(v) => ops.push(StyleOp::Opacity(*v)),
        PropValue::MixBlendMode(v) => ops.push(StyleOp::MixBlendMode(*v)),
        PropValue::Isolation(v) => ops.push(StyleOp::Isolation(*v)),
        PropValue::Filter(decl) => push_filter_decl(ops, bindings, decl, false),
        PropValue::BackdropFilter(decl) => push_filter_decl(ops, bindings, decl, true),
        PropValue::ClipPath(cp) => {
            let css = format_clip_shape_css(&*cp.0);
            push_text_str(ops, TextStrSlot::ClipPath, &css);
        }
        PropValue::MaskImage(decl) => match decl {
            MaskImageDecl::None => ops.push(StyleOp::MaskNone),
            MaskImageDecl::Explicit(layers) => {
                let css = layers
                    .as_ref()
                    .iter()
                    .map(|l| format_paint_image_css(&l.source))
                    .collect::<Vec<_>>()
                    .join(", ");
                push_text_str(ops, TextStrSlot::MaskImageCustom, &css);
            }
            MaskImageDecl::Slots { slots, .. } => {
                let mut active_dir_bit: u8 = 0;
                if let Some(ref kind) = slots.kind {
                    match kind {
                        GradientKind::Linear {
                            direction: LinearDirection::AngleDeg(d),
                        } => {
                            active_dir_bit = 1 << 4;
                            ops.push(StyleOp::MaskLinearAngle(*d));
                        }
                        GradientKind::Linear {
                            direction: LinearDirection::SideOrCorner(d),
                        } => {
                            active_dir_bit = 1 << 4;
                            ops.push(StyleOp::MaskLinearAngle(d.angle_deg()));
                        }
                        GradientKind::Radial { .. } => {
                            active_dir_bit = 1 << 5;
                            ops.push(StyleOp::MaskRadial);
                        }
                        GradientKind::Conic { from_angle_deg, .. } => {
                            active_dir_bit = 1 << 6;
                            ops.push(StyleOp::MaskConicAngle(*from_angle_deg));
                        }
                    }
                }
                if let Some(sh) = slots.radial_shape {
                    ops.push(StyleOp::MaskRadialShape(sh));
                }
                if let Some(ex) = slots.radial_extent {
                    ops.push(StyleOp::MaskRadialExtent(ex));
                }
                if let Some((ref rx, ref ry)) = slots.radial_at {
                    ops.push(StyleOp::MaskRadialAtX(length_to_bg_coord(rx)));
                    ops.push(StyleOp::MaskRadialAtY(length_to_bg_coord(ry)));
                }
                if active_dir_bit != 0 {
                    if let Some(ref f) = slots.from {
                        if let ColorExpr::Solid(c) = f.color {
                            ops.push(StyleOp::MaskStopColor {
                                mask: active_dir_bit,
                                is_to: false,
                                color: c,
                            });
                        }
                    }
                    if let Some(ref fp) = slots.from_pos {
                        let (is_px, val) = match fp {
                            LengthExpr::Percent(p) => (false, *p),
                            other => (true, length_to_px_opt(other).unwrap_or(0.0)),
                        };
                        ops.push(StyleOp::MaskStopPos {
                            mask: active_dir_bit,
                            is_to: false,
                            is_px,
                            val,
                        });
                    }
                    if let Some(ref t) = slots.to {
                        if let ColorExpr::Solid(c) = t.color {
                            ops.push(StyleOp::MaskStopColor {
                                mask: active_dir_bit,
                                is_to: true,
                                color: c,
                            });
                        }
                    }
                    if let Some(ref tp) = slots.to_pos {
                        let (is_px, val) = match tp {
                            LengthExpr::Percent(p) => (false, *p),
                            other => (true, length_to_px_opt(other).unwrap_or(0.0)),
                        };
                        ops.push(StyleOp::MaskStopPos {
                            mask: active_dir_bit,
                            is_to: true,
                            is_px,
                            val,
                        });
                    }
                }
                for (edge, opt_es) in slots.edge_stops.iter().enumerate() {
                    if let Some(es) = opt_es {
                        let bit = 1u8 << edge;
                        if let Some(ColorExpr::Solid(c)) = es.from_color {
                            ops.push(StyleOp::MaskStopColor {
                                mask: bit,
                                is_to: false,
                                color: c,
                            });
                        }
                        if let Some(ref fp) = es.from_pos {
                            let (is_px, val) = match fp {
                                LengthExpr::Percent(p) => (false, *p),
                                other => (true, length_to_px_opt(other).unwrap_or(0.0)),
                            };
                            ops.push(StyleOp::MaskStopPos {
                                mask: bit,
                                is_to: false,
                                is_px,
                                val,
                            });
                        }
                        if let Some(ColorExpr::Solid(c)) = es.to_color {
                            ops.push(StyleOp::MaskStopColor {
                                mask: bit,
                                is_to: true,
                                color: c,
                            });
                        }
                        if let Some(ref tp) = es.to_pos {
                            let (is_px, val) = match tp {
                                LengthExpr::Percent(p) => (false, *p),
                                other => (true, length_to_px_opt(other).unwrap_or(0.0)),
                            };
                            ops.push(StyleOp::MaskStopPos {
                                mask: bit,
                                is_to: true,
                                is_px,
                                val,
                            });
                        }
                    }
                }
                if let Some(m) = slots.mode {
                    ops.push(StyleOp::MaskMode(m));
                }
                if let Some(c) = slots.composite {
                    ops.push(StyleOp::MaskComposite(c));
                }
                if let Some(r) = slots.repeat {
                    ops.push(StyleOp::MaskRepeat(r));
                }
                if let Some(o) = slots.origin {
                    ops.push(StyleOp::MaskOrigin(o));
                }
                if let Some(c) = slots.clip {
                    ops.push(StyleOp::MaskClip(c));
                }
                if let Some((ref x, ref y)) = slots.position {
                    ops.push(StyleOp::MaskPosX(length_to_bg_coord(x)));
                    ops.push(StyleOp::MaskPosY(length_to_bg_coord(y)));
                }
                if let Some(sz) = slots.size {
                    match sz {
                        BgSize::Auto => ops.push(StyleOp::MaskSizePreset(BgSizePreset::Auto)),
                        BgSize::Cover => ops.push(StyleOp::MaskSizePreset(BgSizePreset::Cover)),
                        BgSize::Contain => ops.push(StyleOp::MaskSizePreset(BgSizePreset::Contain)),
                        BgSize::Custom(w, h) => {
                            ops.push(StyleOp::MaskSizeX(w));
                            ops.push(StyleOp::MaskSizeY(h));
                        }
                    }
                }
            }
        },
        PropValue::Transform(decl) => match decl {
            TransformDecl::None => ops.push(StyleOp::TransformNone),
            TransformDecl::Explicit(t_ops) => {
                let parts: Vec<String> = t_ops
                    .as_ref()
                    .iter()
                    .map(|op| match op {
                        TransformOpSpec::Translate3d(x, y, z) => format!(
                            "translate3d({}, {}, {})",
                            format_length_css(x),
                            format_length_css(y),
                            format_length_css(z)
                        ),
                        TransformOpSpec::Scale3d(x, y, z) => format!("scale3d({x}, {y}, {z})"),
                        TransformOpSpec::Rotate3d(x, y, z, d) => {
                            format!("rotate3d({x}, {y}, {z}, {d}deg)")
                        }
                        TransformOpSpec::Skew(x, y) => format!("skew({x}deg, {y}deg)"),
                        TransformOpSpec::Perspective(l) => {
                            format!("perspective({})", format_length_css(l))
                        }
                        TransformOpSpec::Matrix3d(m) => {
                            let s = m.iter().map(|v| format!("{v}")).collect::<Vec<_>>().join(",");
                            format!("matrix3d({s})")
                        }
                    })
                    .collect();
                push_text_str(ops, TextStrSlot::TransformCustom, &parts.join(" "));
            }
            TransformDecl::Slots { slots, .. } => {
                if slots.translate_resets_prior
                    && slots.translate_x.is_none()
                    && slots.translate_y.is_none()
                    && slots.translate_z.is_none()
                {
                    ops.push(StyleOp::TranslateNone);
                } else {
                    if let Some(ref x) = slots.translate_x {
                        ops.push(StyleOp::TranslateX(length_to_bg_coord(x)));
                    }
                    if let Some(ref y) = slots.translate_y {
                        ops.push(StyleOp::TranslateY(length_to_bg_coord(y)));
                    }
                    if let Some(ref z) = slots.translate_z {
                        ops.push(StyleOp::TranslateZ(length_to_px_opt(z).unwrap_or(0.0)));
                    }
                }
                if slots.scale_resets_prior
                    && slots.scale_x.is_none()
                    && slots.scale_y.is_none()
                    && slots.scale_z.is_none()
                {
                    ops.push(StyleOp::ScaleNone);
                } else {
                    if let Some(sx) = slots.scale_x {
                        ops.push(StyleOp::ScaleX(sx));
                    }
                    if let Some(sy) = slots.scale_y {
                        ops.push(StyleOp::ScaleY(sy));
                    }
                    if let Some(sz) = slots.scale_z {
                        ops.push(StyleOp::ScaleZ(sz));
                    }
                }
                if slots.rotate_resets_prior
                    && slots.rotate_x_deg.is_none()
                    && slots.rotate_y_deg.is_none()
                    && slots.rotate_z_deg.is_none()
                {
                    ops.push(StyleOp::RotateNone);
                } else {
                    if let Some(rx) = slots.rotate_x_deg {
                        ops.push(StyleOp::RotateX(rx));
                    }
                    if let Some(ry) = slots.rotate_y_deg {
                        ops.push(StyleOp::RotateY(ry));
                    }
                    if let Some(rz) = slots.rotate_z_deg {
                        ops.push(StyleOp::Rotate(rz));
                    }
                }
                if let Some(skx) = slots.skew_x_deg {
                    ops.push(StyleOp::SkewX(skx));
                }
                if let Some(sky) = slots.skew_y_deg {
                    ops.push(StyleOp::SkewY(sky));
                }
            }
        },
        PropValue::TransformOrigin(v) => {
            ops.push(StyleOp::TransformOriginX(length_to_bg_coord(&v[0])));
            ops.push(StyleOp::TransformOriginY(length_to_bg_coord(&v[1])));
            let z = length_to_px_opt(&v[2]).unwrap_or(0.0);
            if z.abs() > 1e-4 {
                ops.push(StyleOp::TransformOriginZ(z));
            } else {
                ops.push(StyleOp::TransformOriginClearZ);
            }
        }
        PropValue::Perspective(v) => match v {
            None => ops.push(StyleOp::PerspectiveNone),
            Some(l) => ops.push(StyleOp::Perspective(length_to_px_opt(l).unwrap_or(0.0))),
        },
        PropValue::PerspectiveOrigin(v) => {
            ops.push(StyleOp::PerspectiveOriginX(length_to_bg_coord(&v[0])));
            ops.push(StyleOp::PerspectiveOriginY(length_to_bg_coord(&v[1])));
        }
        PropValue::TransformStyle(v) => ops.push(StyleOp::TransformStyle(*v)),
        PropValue::BackfaceVisibility(v) => ops.push(StyleOp::BackfaceVisibility(*v)),
        PropValue::CompositorHint(h) => {
            if (h.0 & CompositorHint::FORCE_LAYER.0) != 0 {
                ops.push(StyleOp::TransformGpu);
            } else if (h.0 & CompositorHint::PREFER_CPU.0) != 0 {
                ops.push(StyleOp::TransformCpu);
            } else if (h.0 & CompositorHint::WILL_CHANGE_TRANSFORM.0) != 0 {
                ops.push(StyleOp::WillChange(WillChange::Transform));
            } else if (h.0 & CompositorHint::WILL_CHANGE_CONTENTS.0) != 0 {
                ops.push(StyleOp::WillChange(WillChange::Contents));
            } else {
                ops.push(StyleOp::WillChange(WillChange::Auto));
            }
        }
        PropValue::TransitionProperty(v) => match v {
            crate::values::TransitionTargetSpec::None => {
                ops.push(StyleOp::TransitionProperty(TransitionProperty::None))
            }
            crate::values::TransitionTargetSpec::Default => {
                ops.push(StyleOp::TransitionProperty(TransitionProperty::Default))
            }
            crate::values::TransitionTargetSpec::All => {
                ops.push(StyleOp::TransitionProperty(TransitionProperty::All))
            }
            crate::values::TransitionTargetSpec::Colors => {
                ops.push(StyleOp::TransitionProperty(TransitionProperty::Colors))
            }
            crate::values::TransitionTargetSpec::Opacity => {
                ops.push(StyleOp::TransitionProperty(TransitionProperty::Opacity))
            }
            crate::values::TransitionTargetSpec::Shadow => {
                ops.push(StyleOp::TransitionProperty(TransitionProperty::Shadow))
            }
            crate::values::TransitionTargetSpec::Transform => {
                ops.push(StyleOp::TransitionProperty(TransitionProperty::Transform))
            }
            crate::values::TransitionTargetSpec::Props(ps) => {
                ops.push(StyleOp::TransitionProperty(TransitionProperty::Custom));
                let s = ps
                    .as_ref()
                    .iter()
                    .map(|p| p.meta().css_name)
                    .collect::<Vec<_>>()
                    .join(", ");
                push_text_str(ops, TextStrSlot::TransitionPropertyCustom, &s);
            }
        },
        PropValue::TransitionBehavior(v) => ops.push(StyleOp::TransitionBehavior(*v)),
        PropValue::TransitionDuration(v) => {
            if *v < 0.0 {
                ops.push(StyleOp::TransitionDurationInitial);
            } else {
                ops.push(StyleOp::TransitionDuration(*v));
            }
        }
        PropValue::TransitionDelay(v) => ops.push(StyleOp::TransitionDelay(*v)),
        PropValue::TransitionTiming(v) => match *v {
            EasingSpec::Initial => ops.push(StyleOp::TransitionTiming(TransitionTiming::Initial)),
            EasingSpec::Linear => ops.push(StyleOp::TransitionTiming(TransitionTiming::Linear)),
            EasingSpec::EaseIn => ops.push(StyleOp::TransitionTiming(TransitionTiming::In)),
            EasingSpec::EaseOut => ops.push(StyleOp::TransitionTiming(TransitionTiming::Out)),
            EasingSpec::EaseInOut => ops.push(StyleOp::TransitionTiming(TransitionTiming::InOut)),
            EasingSpec::CubicBezier([x1, y1, x2, y2]) => {
                ops.push(StyleOp::TransitionBezierP1(x1, y1));
                ops.push(StyleOp::TransitionBezierP2(x2, y2));
            }
            EasingSpec::Steps { count, pos } => ops.push(StyleOp::TransitionSteps { count, pos }),
        },
        PropValue::Animation(v) => match v {
            AnimationSpec::None => ops.push(StyleOp::Animation(AnimationPreset::None)),
            AnimationSpec::Spin => ops.push(StyleOp::Animation(AnimationPreset::Spin)),
            AnimationSpec::Ping => ops.push(StyleOp::Animation(AnimationPreset::Ping)),
            AnimationSpec::Pulse => ops.push(StyleOp::Animation(AnimationPreset::Pulse)),
            AnimationSpec::Bounce => ops.push(StyleOp::Animation(AnimationPreset::Bounce)),
            AnimationSpec::Custom {
                name,
                duration_ms,
                timing,
                iterations,
                ..
            } => {
                ops.push(StyleOp::Animation(AnimationPreset::Custom));
                let dur = if (*duration_ms % 1000.0).abs() < 1e-3 {
                    format!("{}s", (*duration_ms / 1000.0).round() as i32)
                } else {
                    format!("{}ms", duration_ms.round() as i32)
                };
                let ease = format_easing_css(*timing);
                let iter_s = if iterations.is_infinite() {
                    String::from("infinite")
                } else {
                    format!("{}", *iterations)
                };
                let full = format!("{} {} {} {}", name.as_ref(), dur, ease, iter_s);
                push_text_str(ops, TextStrSlot::AnimationCustom, &full);
            }
        },
        PropValue::TextDecorationLine(v) => ops.push(StyleOp::TextDecorationLine(*v)),
        PropValue::TextDecorationStyle(v) => ops.push(StyleOp::TextDecorationStyle(*v)),
        PropValue::TextDecorationColor(v) => match v {
            ColorExpr::Solid(c) => ops.push(StyleOp::TextDecorationColor(DecorationColor::Color(*c))),
            ColorExpr::Inherit => ops.push(StyleOp::TextDecorationColor(DecorationColor::Inherit)),
            ColorExpr::CurrentColor { .. } => {
                ops.push(StyleOp::TextDecorationColor(DecorationColor::Current))
            }
            ColorExpr::Token { token, alpha, fallback } => push_color_binding(
                bindings,
                ThemeVarTarget::DecorationColor,
                0,
                token,
                *alpha,
                *fallback,
            ),
        },
        PropValue::TextDecorationThickness(v) => ops.push(StyleOp::TextDecorationThickness(*v)),
        PropValue::TextUnderlineOffset(v) => ops.push(StyleOp::TextUnderlineOffset(*v)),
        PropValue::TextOverflow(v) => ops.push(StyleOp::TextOverflow(*v)),
        PropValue::LineClamp(v) => ops.push(StyleOp::LineClamp(*v)),
        PropValue::TextShadow(decl) => match decl {
            BoxShadowDecl::None => ops.push(StyleOp::TextShadow(TextShadowPreset::None)),
            BoxShadowDecl::Explicit(items) => {
                if let Some(first) = items.as_ref().first() {
                    let cs = CompactShadow::from_px(
                        length_to_px_opt(&first.offset_x).unwrap_or(0.0),
                        length_to_px_opt(&first.offset_y).unwrap_or(0.0),
                        length_to_px_opt(&first.blur).unwrap_or(0.0),
                        0.0,
                        first.color.resolve_concrete(IssColor::BLACK).unwrap_or(IssColor::BLACK),
                    );
                    ops.push(StyleOp::TextShadowCustom(cs));
                }
            }
            BoxShadowDecl::Slots { slots, .. } => {
                if let Some(p) = slots.outer_preset {
                    let tp = match p {
                        ShadowPreset::None => TextShadowPreset::None,
                        ShadowPreset::TwoXs => TextShadowPreset::TwoXs,
                        ShadowPreset::Xs => TextShadowPreset::Xs,
                        ShadowPreset::Sm => TextShadowPreset::Sm,
                        ShadowPreset::Md => TextShadowPreset::Md,
                        _ => TextShadowPreset::Lg,
                    };
                    ops.push(StyleOp::TextShadow(tp));
                }
                if let Some(ref c) = slots.outer_color {
                    match c {
                        ColorExpr::Solid(col) => {
                            ops.push(StyleOp::TextShadowColor(ShadowColor::Color(*col)))
                        }
                        ColorExpr::Inherit => {
                            ops.push(StyleOp::TextShadowColor(ShadowColor::Inherit))
                        }
                        ColorExpr::CurrentColor { .. } => {
                            ops.push(StyleOp::TextShadowColor(ShadowColor::Current))
                        }
                        ColorExpr::Token { token, alpha, fallback } => push_color_binding(
                            bindings,
                            ThemeVarTarget::TextShadowColor,
                            0,
                            token,
                            *alpha,
                            *fallback,
                        ),
                    }
                }
                if let Some(a) = slots.outer_alpha {
                    ops.push(StyleOp::TextShadowAlpha(a));
                }
            }
        },
        PropValue::VerticalAlign(v) => ops.push(StyleOp::VerticalAlign(*v)),
        PropValue::Content(v) => match v {
            ContentSpec::Normal => {}
            ContentSpec::None => ops.push(StyleOp::ContentValue(ContentValue::None)),
            ContentSpec::Text(s) => {
                ops.push(StyleOp::ContentValue(ContentValue::Text));
                if !s.as_ref().is_empty() {
                    push_text_str(ops, TextStrSlot::Content, s.as_ref());
                }
            }
            ContentSpec::OpenQuote => push_text_str(ops, TextStrSlot::Content, "open-quote"),
            ContentSpec::CloseQuote => push_text_str(ops, TextStrSlot::Content, "close-quote"),
        },
        PropValue::Direction(_) => {}
        PropValue::FontSize(v) => match length_to_px_opt(v) {
            Some(px) => ops.push(StyleOp::FontSize {
                px,
                paired_lh_idx: 0,
            }),
            None => push_length_binding(bindings, ThemeVarTarget::FontSize, 0, v),
        },
        PropValue::LineHeight(v) => match v {
            LineHeightExpr::Normal => {}
            LineHeightExpr::Relative(r) => ops.push(StyleOp::LineHeight(LineHeight::Relative(*r))),
            LineHeightExpr::Length(l) => match length_to_px_opt(l) {
                Some(px) => ops.push(StyleOp::LineHeight(LineHeight::Absolute(px))),
                None => push_length_binding(bindings, ThemeVarTarget::LineHeight, 0, l),
            },
        },
        PropValue::Color(v) => match v {
            ColorExpr::Solid(c) => ops.push(StyleOp::TextColor(*c)),
            ColorExpr::Inherit => ops.push(StyleOp::TextColorKeyword(TextColorKeyword::Inherit)),
            ColorExpr::CurrentColor { .. } => {
                ops.push(StyleOp::TextColorKeyword(TextColorKeyword::Current))
            }
            ColorExpr::Token { token, alpha, fallback } => push_color_binding(
                bindings,
                ThemeVarTarget::TextColor,
                0,
                token,
                *alpha,
                *fallback,
            ),
        },
        PropValue::LetterSpacing(v) => match v {
            LetterSpacingExpr::Normal => ops.push(StyleOp::LetterSpacing(LetterSpacing::Em(0.0))),
            LetterSpacingExpr::Length(LengthExpr::Em(e)) => {
                ops.push(StyleOp::LetterSpacing(LetterSpacing::Em(*e)))
            }
            LetterSpacingExpr::Length(l) => match length_to_px_opt(l) {
                Some(px) => ops.push(StyleOp::LetterSpacing(LetterSpacing::Px(px))),
                None => push_length_binding(bindings, ThemeVarTarget::LetterSpacing, 0, l),
            },
        },
        PropValue::WordSpacing(_) => {}
        PropValue::FontFamily(v) => {
            let entries = v.0.as_ref();
            if entries.len() == 1 {
                match &entries[0] {
                    FontFamilyEntrySpec::Sans => ops.push(StyleOp::FontFamily(FontFamily::Sans)),
                    FontFamilyEntrySpec::Serif => ops.push(StyleOp::FontFamily(FontFamily::Serif)),
                    FontFamilyEntrySpec::Mono => ops.push(StyleOp::FontFamily(FontFamily::Mono)),
                    FontFamilyEntrySpec::Named(n) => {
                        let s = n.as_ref();
                        if s.starts_with("--") {
                            bindings.push(ThemeVarBinding::new(
                                ThemeVarTarget::FontFamily,
                                0,
                                false,
                                OptF32::NONE,
                                InlineStr::<40>::from_str(s),
                                InlineStr::<52>::EMPTY,
                            ));
                        } else {
                            push_text_str(ops, TextStrSlot::FontFamilyCustom, s);
                        }
                    }
                }
            } else if !entries.is_empty() {
                let s = entries
                    .iter()
                    .map(|e| match e {
                        FontFamilyEntrySpec::Sans => "sans-serif",
                        FontFamilyEntrySpec::Serif => "serif",
                        FontFamilyEntrySpec::Mono => "monospace",
                        FontFamilyEntrySpec::Named(n) => n.as_ref(),
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                push_text_str(ops, TextStrSlot::FontFamilyCustom, &s);
            }
        }
        PropValue::FontWeight(v) => ops.push(StyleOp::FontWeight(*v)),
        PropValue::FontStyle(v) => ops.push(StyleOp::FontStyle(*v)),
        PropValue::FontStretch(v) => ops.push(StyleOp::FontStretch(*v)),
        PropValue::FontVariantNumeric(v) => ops.push(StyleOp::FontVariantNumeric(*v)),
        PropValue::FontFeatures(v) => {
            let s = v
                .0
                .as_ref()
                .iter()
                .map(|f| {
                    let tag = core::str::from_utf8(&f.tag).unwrap_or("kern");
                    format!("\"{tag}\" {}", f.value)
                })
                .collect::<Vec<_>>()
                .join(", ");
            if !s.is_empty() {
                push_text_str(ops, TextStrSlot::FontFeatureSettings, &s);
            }
        }
        PropValue::FontSmoothing(v) => {
            if let Some(fs) = v {
                ops.push(StyleOp::FontSmoothing(*fs));
            }
        }
        PropValue::TextAlign(v) => ops.push(StyleOp::TextAlign(*v)),
        PropValue::TextTransform(v) => ops.push(StyleOp::TextTransform(*v)),
        PropValue::TextWrap(v) => ops.push(StyleOp::TextWrap(*v)),
        PropValue::WhiteSpace(v) => ops.push(StyleOp::WhiteSpace(*v)),
        PropValue::WordBreak(v) => ops.push(StyleOp::WordBreak(*v)),
        PropValue::OverflowWrap(v) => ops.push(StyleOp::OverflowWrap(*v)),
        PropValue::Hyphens(v) => ops.push(StyleOp::Hyphens(*v)),
        PropValue::TextIndent(v) => {
            ops.push(StyleOp::TextIndent(length_to_px_opt(v).unwrap_or(0.0)));
        }
        PropValue::TabSize(v) => ops.push(StyleOp::TabSize(*v)),
        PropValue::ListStyleType(v) => match v {
            ListStyleTypeSpec::None => ops.push(StyleOp::ListStyleType(ListStyleType::None)),
            ListStyleTypeSpec::Disc => ops.push(StyleOp::ListStyleType(ListStyleType::Disc)),
            ListStyleTypeSpec::Decimal => ops.push(StyleOp::ListStyleType(ListStyleType::Decimal)),
            ListStyleTypeSpec::CounterName(s) | ListStyleTypeSpec::Literal(s) => {
                push_text_str(ops, TextStrSlot::ListStyleTypeCustom, s.as_ref());
            }
        },
        PropValue::ListStylePosition(v) => ops.push(StyleOp::ListStylePosition(*v)),
        PropValue::ListStyleImage(v) => match v {
            None => ops.push(StyleOp::ListStyleImage(ListStyleImage::None)),
            Some(src) => {
                let s = match src {
                    ImageSource::LocalFile { path, .. } => format!("url('{}')", path.as_ref()),
                    ImageSource::InlineSvg { data } => {
                        format!("url('data:image/svg+xml,{}')", data.as_ref())
                    }
                    ImageSource::InlineBytes { .. } => {
                        String::from("url('data:image/png;base64,')")
                    }
                };
                push_text_str(ops, TextStrSlot::ListStyleImage, &s);
            }
        },
        PropValue::Visibility(v) => ops.push(StyleOp::Visibility(*v)),
        PropValue::PointerEvents(v) => ops.push(StyleOp::PointerEvents(*v)),
        PropValue::Cursor(v) => match v {
            CursorSpec::Keyword(c) => ops.push(StyleOp::Cursor(*c)),
            CursorSpec::Url { src, fallback, .. } => {
                let fb = match fallback {
                    Cursor::Auto => "auto",
                    Cursor::Default => "default",
                    Cursor::Pointer => "pointer",
                    Cursor::Wait => "wait",
                    Cursor::Text => "text",
                    Cursor::Move => "move",
                    Cursor::Help => "help",
                    Cursor::NotAllowed => "not-allowed",
                    Cursor::None => "none",
                    Cursor::ContextMenu => "context-menu",
                    Cursor::Progress => "progress",
                    Cursor::Cell => "cell",
                    Cursor::Crosshair => "crosshair",
                    Cursor::VerticalText => "vertical-text",
                    Cursor::Alias => "alias",
                    Cursor::Copy => "copy",
                    Cursor::NoDrop => "no-drop",
                    Cursor::Grab => "grab",
                    Cursor::Grabbing => "grabbing",
                    Cursor::AllScroll => "all-scroll",
                    Cursor::ColResize => "col-resize",
                    Cursor::RowResize => "row-resize",
                    Cursor::NResize => "n-resize",
                    Cursor::EResize => "e-resize",
                    Cursor::SResize => "s-resize",
                    Cursor::WResize => "w-resize",
                    Cursor::NeResize => "ne-resize",
                    Cursor::NwResize => "nw-resize",
                    Cursor::SeResize => "se-resize",
                    Cursor::SwResize => "sw-resize",
                    Cursor::EwResize => "ew-resize",
                    Cursor::NsResize => "ns-resize",
                    Cursor::NeswResize => "nesw-resize",
                    Cursor::NwseResize => "nwse-resize",
                    Cursor::ZoomIn => "zoom-in",
                    Cursor::ZoomOut => "zoom-out",
                    Cursor::Custom => "auto",
                };
                let s = match src {
                    ImageSource::LocalFile { path, .. } => format!("url({}), {fb}", path.as_ref()),
                    _ => fb.to_owned(),
                };
                ops.push(StyleOp::Cursor(Cursor::Custom));
                push_text_str(ops, TextStrSlot::CursorCustom, &s);
            }
        },
        PropValue::UserSelect(v) => ops.push(StyleOp::UserSelect(*v)),
        PropValue::ColorScheme(v) => ops.push(StyleOp::ColorScheme(*v)),
        PropValue::AccentColor(v) => match v {
            ColorOrAuto::Auto => ops.push(StyleOp::AccentColor(AccentColor::Auto)),
            ColorOrAuto::Color(ColorExpr::Solid(c)) => {
                ops.push(StyleOp::AccentColor(AccentColor::Color(*c)))
            }
            ColorOrAuto::Color(ColorExpr::Inherit) => {
                ops.push(StyleOp::AccentColor(AccentColor::Inherit))
            }
            ColorOrAuto::Color(ColorExpr::CurrentColor { .. }) => {
                ops.push(StyleOp::AccentColor(AccentColor::Current))
            }
            ColorOrAuto::Color(ColorExpr::Token { token, alpha, fallback }) => push_color_binding(
                bindings,
                ThemeVarTarget::AccentColor,
                0,
                token,
                *alpha,
                *fallback,
            ),
        },
        PropValue::CaretColor(v) => match v {
            ColorOrAuto::Auto => ops.push(StyleOp::CaretColor(CaretColor::Auto)),
            ColorOrAuto::Color(ColorExpr::Solid(c)) => {
                ops.push(StyleOp::CaretColor(CaretColor::Color(*c)))
            }
            ColorOrAuto::Color(ColorExpr::Inherit) => {
                ops.push(StyleOp::CaretColor(CaretColor::Inherit))
            }
            ColorOrAuto::Color(ColorExpr::CurrentColor { .. }) => {
                ops.push(StyleOp::CaretColor(CaretColor::Current))
            }
            ColorOrAuto::Color(ColorExpr::Token { token, alpha, fallback }) => push_color_binding(
                bindings,
                ThemeVarTarget::CaretColor,
                0,
                token,
                *alpha,
                *fallback,
            ),
        },
        PropValue::ForcedColorAdjust(v) => ops.push(StyleOp::ForcedColorAdjust(*v)),
        PropValue::Appearance(v) => ops.push(StyleOp::Appearance(*v)),
        PropValue::FieldSizing(v) => ops.push(StyleOp::FieldSizing(*v)),
        PropValue::Resize(v) => ops.push(StyleOp::Resize(*v)),
        PropValue::ScrollBehavior(v) => ops.push(StyleOp::ScrollBehavior(*v)),
        PropValue::ScrollbarColor(v) => match v {
            ScrollbarColorsSpec::Auto => ops.push(StyleOp::ScrollbarColorAuto),
            ScrollbarColorsSpec::Custom { thumb, track } => {
                if let Some(th) = thumb {
                    match th {
                        ColorExpr::Solid(c) => {
                            ops.push(StyleOp::ScrollbarThumb(ScrollbarColorPart::Color(*c)))
                        }
                        ColorExpr::Inherit => {
                            ops.push(StyleOp::ScrollbarThumb(ScrollbarColorPart::Inherit))
                        }
                        ColorExpr::CurrentColor { .. } => {
                            ops.push(StyleOp::ScrollbarThumb(ScrollbarColorPart::Current))
                        }
                        ColorExpr::Token { token, alpha, fallback } => push_color_binding(
                            bindings,
                            ThemeVarTarget::ScrollbarThumb,
                            0,
                            token,
                            *alpha,
                            *fallback,
                        ),
                    }
                }
                if let Some(tr) = track {
                    match tr {
                        ColorExpr::Solid(c) => {
                            ops.push(StyleOp::ScrollbarTrack(ScrollbarColorPart::Color(*c)))
                        }
                        ColorExpr::Inherit => {
                            ops.push(StyleOp::ScrollbarTrack(ScrollbarColorPart::Inherit))
                        }
                        ColorExpr::CurrentColor { .. } => {
                            ops.push(StyleOp::ScrollbarTrack(ScrollbarColorPart::Current))
                        }
                        ColorExpr::Token { token, alpha, fallback } => push_color_binding(
                            bindings,
                            ThemeVarTarget::ScrollbarTrack,
                            0,
                            token,
                            *alpha,
                            *fallback,
                        ),
                    }
                }
            }
        },
        PropValue::ScrollbarWidth(v) => ops.push(StyleOp::ScrollbarWidth(*v)),
        PropValue::ScrollbarGutter(v) => ops.push(StyleOp::ScrollbarGutter(*v)),
        PropValue::ScrollMarginTop(v) => ops.push(StyleOp::ScrollMargin {
            mask: 0b0001,
            px: length_to_px_opt(v).unwrap_or(0.0),
        }),
        PropValue::ScrollMarginRight(v) => ops.push(StyleOp::ScrollMargin {
            mask: 0b0010,
            px: length_to_px_opt(v).unwrap_or(0.0),
        }),
        PropValue::ScrollMarginBottom(v) => ops.push(StyleOp::ScrollMargin {
            mask: 0b0100,
            px: length_to_px_opt(v).unwrap_or(0.0),
        }),
        PropValue::ScrollMarginLeft(v) => ops.push(StyleOp::ScrollMargin {
            mask: 0b1000,
            px: length_to_px_opt(v).unwrap_or(0.0),
        }),
        PropValue::ScrollPaddingTop(v) => ops.push(StyleOp::ScrollPadding {
            mask: 0b0001,
            px: length_to_px_opt(v).unwrap_or(0.0),
        }),
        PropValue::ScrollPaddingRight(v) => ops.push(StyleOp::ScrollPadding {
            mask: 0b0010,
            px: length_to_px_opt(v).unwrap_or(0.0),
        }),
        PropValue::ScrollPaddingBottom(v) => ops.push(StyleOp::ScrollPadding {
            mask: 0b0100,
            px: length_to_px_opt(v).unwrap_or(0.0),
        }),
        PropValue::ScrollPaddingLeft(v) => ops.push(StyleOp::ScrollPadding {
            mask: 0b1000,
            px: length_to_px_opt(v).unwrap_or(0.0),
        }),
        PropValue::ScrollSnapAlign(v) => ops.push(StyleOp::ScrollSnapAlign(*v)),
        PropValue::ScrollSnapStop(v) => ops.push(StyleOp::ScrollSnapStop(*v)),
        PropValue::ScrollSnapType(v) => ops.push(StyleOp::ScrollSnapType(*v)),
        PropValue::ScrollSnapStrictness(v) => ops.push(StyleOp::ScrollSnapStrictness(*v)),
        PropValue::TouchAction(v) => ops.push(StyleOp::TouchAction(*v)),
        PropValue::SrOnly(v) => ops.push(StyleOp::SrOnly(*v)),
    }
}

fn push_border_side_color<S: Storage>(
    ops: &mut Vec<StyleOp>,
    bindings: &mut Vec<ThemeVarBinding>,
    mask: u8,
    v: &ColorExpr<S>,
) {
    match v {
        ColorExpr::Solid(c) => ops.push(StyleOp::BorderSideColor { mask, color: *c }),
        ColorExpr::Inherit => ops.push(StyleOp::BorderSideColorKeyword {
            mask,
            kw: BorderColorKeyword::Inherit,
        }),
        ColorExpr::CurrentColor { .. } => ops.push(StyleOp::BorderSideColorKeyword {
            mask,
            kw: BorderColorKeyword::Current,
        }),
        ColorExpr::Token { token, alpha, fallback } => push_color_binding(
            bindings,
            ThemeVarTarget::BorderSideColor,
            mask,
            token,
            *alpha,
            *fallback,
        ),
    }
}

fn push_filter_decl<S: Storage>(
    ops: &mut Vec<StyleOp>,
    bindings: &mut Vec<ThemeVarBinding>,
    decl: &FilterDecl<S>,
    backdrop: bool,
) {
    match decl {
        FilterDecl::Explicit(FilterChainSpec::Concrete(list)) => {
            let slice = list.as_ref();
            ops.push(if backdrop {
                StyleOp::BackdropFilterNone
            } else {
                StyleOp::FilterNone
            });
            for op in slice {
                match *op {
                    FilterOp::Blur(px) => ops.push(if backdrop {
                        StyleOp::BackdropBlur(px)
                    } else {
                        StyleOp::FilterBlur(px)
                    }),
                    FilterOp::Brightness(v) => ops.push(if backdrop {
                        StyleOp::BackdropBrightness(v)
                    } else {
                        StyleOp::FilterBrightness(v)
                    }),
                    FilterOp::Contrast(v) => ops.push(if backdrop {
                        StyleOp::BackdropContrast(v)
                    } else {
                        StyleOp::FilterContrast(v)
                    }),
                    FilterOp::Grayscale(v) => ops.push(if backdrop {
                        StyleOp::BackdropGrayscale(v)
                    } else {
                        StyleOp::FilterGrayscale(v)
                    }),
                    FilterOp::HueRotateDeg(d) => ops.push(if backdrop {
                        StyleOp::BackdropHueRotate(d)
                    } else {
                        StyleOp::FilterHueRotate(d)
                    }),
                    FilterOp::Invert(v) => ops.push(if backdrop {
                        StyleOp::BackdropInvert(v)
                    } else {
                        StyleOp::FilterInvert(v)
                    }),
                    FilterOp::Opacity(v) => {
                        if backdrop {
                            ops.push(StyleOp::BackdropOpacity(v));
                        }
                    }
                    FilterOp::Saturate(v) => ops.push(if backdrop {
                        StyleOp::BackdropSaturate(v)
                    } else {
                        StyleOp::FilterSaturate(v)
                    }),
                    FilterOp::Sepia(v) => ops.push(if backdrop {
                        StyleOp::BackdropSepia(v)
                    } else {
                        StyleOp::FilterSepia(v)
                    }),
                    FilterOp::DropShadow(ds) => {
                        if !backdrop {
                            ops.push(StyleOp::FilterDropShadowCustom(CompactShadow::from_px(
                                ds.offset_x,
                                ds.offset_y,
                                ds.blur_sigma,
                                0.0,
                                ds.color,
                            )));
                        }
                    }
                }
            }
        }
        FilterDecl::Explicit(FilterChainSpec::Expr(list)) => {
            let converted: Vec<FilterOp> = list
                .as_ref()
                .iter()
                .map(|op| match op {
                    FilterOpSpec::Blur(l) => FilterOp::Blur(length_to_px_opt(l).unwrap_or(0.0)),
                    FilterOpSpec::Brightness(v) => FilterOp::Brightness(*v),
                    FilterOpSpec::Contrast(v) => FilterOp::Contrast(*v),
                    FilterOpSpec::Grayscale(v) => FilterOp::Grayscale(*v),
                    FilterOpSpec::HueRotateDeg(v) => FilterOp::HueRotateDeg(*v),
                    FilterOpSpec::Invert(v) => FilterOp::Invert(*v),
                    FilterOpSpec::Opacity(v) => FilterOp::Opacity(*v),
                    FilterOpSpec::Saturate(v) => FilterOp::Saturate(*v),
                    FilterOpSpec::Sepia(v) => FilterOp::Sepia(*v),
                    FilterOpSpec::DropShadow {
                        offset_x,
                        offset_y,
                        blur_sigma,
                        color,
                    } => FilterOp::DropShadow(crate::values::DropShadowOp {
                        offset_x: length_to_px_opt(offset_x).unwrap_or(0.0),
                        offset_y: length_to_px_opt(offset_y).unwrap_or(0.0),
                        blur_sigma: length_to_px_opt(blur_sigma).unwrap_or(0.0),
                        color: color.resolve_concrete(IssColor::BLACK).unwrap_or(IssColor::BLACK),
                    }),
                })
                .collect();
            let css = format_filter_ops_css(&converted);
            push_text_str(
                ops,
                if backdrop {
                    TextStrSlot::BackdropFilterCustom
                } else {
                    TextStrSlot::FilterCustom
                },
                &css,
            );
        }
        FilterDecl::Slots { slots, .. } => {
            if let Some(ref b) = slots.blur {
                match length_to_px_opt(b) {
                    Some(px) => ops.push(if backdrop {
                        StyleOp::BackdropBlur(px)
                    } else {
                        StyleOp::FilterBlur(px)
                    }),
                    None => push_length_binding(
                        bindings,
                        if backdrop {
                            ThemeVarTarget::BackdropBlur
                        } else {
                            ThemeVarTarget::FilterBlur
                        },
                        0,
                        b,
                    ),
                }
            }
            if let Some(v) = slots.brightness {
                ops.push(if backdrop {
                    StyleOp::BackdropBrightness(v)
                } else {
                    StyleOp::FilterBrightness(v)
                });
            }
            if let Some(v) = slots.contrast {
                ops.push(if backdrop {
                    StyleOp::BackdropContrast(v)
                } else {
                    StyleOp::FilterContrast(v)
                });
            }
            if let Some(v) = slots.grayscale {
                ops.push(if backdrop {
                    StyleOp::BackdropGrayscale(v)
                } else {
                    StyleOp::FilterGrayscale(v)
                });
            }
            if let Some(v) = slots.hue_rotate_deg {
                ops.push(if backdrop {
                    StyleOp::BackdropHueRotate(v)
                } else {
                    StyleOp::FilterHueRotate(v)
                });
            }
            if let Some(v) = slots.invert {
                ops.push(if backdrop {
                    StyleOp::BackdropInvert(v)
                } else {
                    StyleOp::FilterInvert(v)
                });
            }
            if let Some(v) = slots.opacity {
                if backdrop {
                    ops.push(StyleOp::BackdropOpacity(v));
                }
            }
            if let Some(v) = slots.saturate {
                ops.push(if backdrop {
                    StyleOp::BackdropSaturate(v)
                } else {
                    StyleOp::FilterSaturate(v)
                });
            }
            if let Some(v) = slots.sepia {
                ops.push(if backdrop {
                    StyleOp::BackdropSepia(v)
                } else {
                    StyleOp::FilterSepia(v)
                });
            }
            if let Some(preset) = slots.drop_shadow_preset {
                if !backdrop {
                    ops.push(StyleOp::FilterDropShadow(preset));
                }
            }
            if let Some(ref col) = slots.drop_shadow_color {
                if !backdrop {
                    match col {
                        ColorExpr::Solid(c) => {
                            ops.push(StyleOp::FilterDropShadowColor(ShadowColor::Color(*c)));
                        }
                        ColorExpr::Inherit => {
                            ops.push(StyleOp::FilterDropShadowColor(ShadowColor::Inherit));
                        }
                        ColorExpr::CurrentColor { .. } => {
                            ops.push(StyleOp::FilterDropShadowColor(ShadowColor::Current));
                        }
                        ColorExpr::Token {
                            token,
                            alpha,
                            fallback,
                        } => push_color_binding(
                            bindings,
                            ThemeVarTarget::DropShadowColor,
                            0,
                            token,
                            *alpha,
                            *fallback,
                        ),
                    }
                }
            }
            if let Some(a) = slots.drop_shadow_alpha {
                if !backdrop {
                    ops.push(StyleOp::FilterDropShadowAlpha(a));
                }
            }
            if let Some(ds) = slots.drop_shadow {
                if !backdrop {
                    ops.push(StyleOp::FilterDropShadowCustom(CompactShadow::from_px(
                        ds.offset_x,
                        ds.offset_y,
                        ds.blur_sigma,
                        0.0,
                        ds.color,
                    )));
                }
            }
        }
    }
}

fn grid_track_bound_spec_to_legacy<S: Storage>(b: &GridTrackBoundSpec<S>) -> GridTrackBound {
    match b {
        GridTrackBoundSpec::Auto => GridTrackBound::Auto,
        GridTrackBoundSpec::MinContent => GridTrackBound::MinContent,
        GridTrackBoundSpec::MaxContent => GridTrackBound::MaxContent,
        GridTrackBoundSpec::Fr(v) => GridTrackBound::Fr(*v),
        GridTrackBoundSpec::Length(LengthExpr::Percent(p)) => GridTrackBound::Percent(*p),
        GridTrackBoundSpec::Length(l) => GridTrackBound::Px(length_to_px_opt(l).unwrap_or(0.0)),
    }
}

fn grid_track_spec_to_legacy<S: Storage>(t: &GridTrackSpec<S>) -> GridTrack {
    match t {
        GridTrackSpec::Auto => GridTrack::Auto,
        GridTrackSpec::MinContent => GridTrack::MinContent,
        GridTrackSpec::MaxContent => GridTrack::MaxContent,
        GridTrackSpec::Fr(v) => GridTrack::Fr(*v),
        GridTrackSpec::Length(LengthExpr::Percent(p)) => GridTrack::Percent(*p),
        GridTrackSpec::Length(l) => GridTrack::Px(length_to_px_opt(l).unwrap_or(0.0)),
        GridTrackSpec::MinMax { min, max } => GridTrack::MinMax(
            grid_track_bound_spec_to_legacy(min),
            grid_track_bound_spec_to_legacy(max),
        ),
    }
}

fn push_grid_template<S: Storage>(ops: &mut Vec<StyleOp>, tpl: &GridTemplateSpec<S>, cols: bool) {
    match tpl {
        GridTemplateSpec::None => ops.push(if cols {
            StyleOp::GridColsNone
        } else {
            StyleOp::GridRowsNone
        }),
        GridTemplateSpec::Subgrid => ops.push(if cols {
            StyleOp::GridColsSubgrid
        } else {
            StyleOp::GridRowsSubgrid
        }),
        GridTemplateSpec::RepeatEqual(n) => {
            let n8 = (*n).min(u8::MAX as u16) as u8;
            ops.push(if cols {
                StyleOp::GridColsRepeat(n8)
            } else {
                StyleOp::GridRowsRepeat(n8)
            });
        }
        GridTemplateSpec::Tracks(ts) => {
            ops.push(if cols {
                StyleOp::GridColsResetTracks
            } else {
                StyleOp::GridRowsResetTracks
            });
            for t in ts.as_ref() {
                let ct = CompactGridTrack::from_track(grid_track_spec_to_legacy(t));
                ops.push(if cols {
                    StyleOp::GridColsPushTrack(ct)
                } else {
                    StyleOp::GridRowsPushTrack(ct)
                });
            }
        }
    }
}

// ============================================================================
// Temporary P3.3 compatibility methods on `spec::TwStyle`
// (deleted cleanly in P3.4 when `IssStyle = StyleSpec` takes over)
// ============================================================================

impl crate::style::spec::TwStyle {
    #[inline]
    pub fn to_style(self) -> IssStyle {
        spec_to_legacy_iss_style(self.0)
    }

    #[inline]
    pub fn as_style_ref(self) -> StyleRef<'static> {
        StyleRef::Owned(self.to_style())
    }

    #[inline]
    pub fn features(self) -> FeatureFlags {
        self.to_style().hot.features
    }

    #[inline]
    pub fn has_theme_tokens(self) -> bool {
        !self.0.tokens.is_empty()
            || self.to_style().hot.features.contains(FeatureFlags::HAS_THEME_TOKENS)
    }

    #[inline]
    pub fn resolve_theme(self, theme: &crate::theme::IssTheme) -> IssStyle {
        self.as_style_ref().resolve_theme(theme)
    }

    #[inline]
    pub fn resolve(self, viewport_width: f32, is_dark: bool) -> StyleRef<'static> {
        self.as_style_ref().resolve(viewport_width, is_dark)
    }

    #[inline]
    pub fn resolve_with_states(
        self,
        viewport_width: f32,
        is_dark: bool,
        active_states: VariantKey,
    ) -> StyleRef<'static> {
        self.as_style_ref()
            .resolve_with_states(viewport_width, is_dark, active_states)
    }

    #[inline]
    pub fn resolve_for_width(self, viewport_width: f32) -> StyleRef<'static> {
        self.as_style_ref().resolve_for_width(viewport_width)
    }

    #[inline]
    pub fn resolve_dark(self, is_dark: bool) -> StyleRef<'static> {
        self.as_style_ref().resolve_dark(is_dark)
    }

    #[inline]
    pub fn mix<'a>(self, other: impl Into<StyleRef<'a>>) -> IssStyle {
        self.to_style().mix(other)
    }

    #[inline]
    pub fn merge<'a>(self, other: impl Into<StyleRef<'a>>) -> IssStyle {
        self.mix(other)
    }

    #[inline]
    pub fn to_inline_css(self) -> String {
        self.as_style_ref().to_inline_css()
    }

    #[inline]
    pub fn to_css_rules(self, scope_selector: &str) -> Vec<String> {
        self.as_style_ref().to_css_rules(scope_selector)
    }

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
    pub fn variants(self) -> Vec<VariantEntry> {
        self.as_style_ref().variants()
    }

    #[inline]
    pub fn extended_variants(self) -> Vec<ExtendedVariantEntry> {
        self.as_style_ref().extended_variants()
    }

    #[inline]
    pub fn pad_top(self) -> Option<f32> {
        self.to_style().hot.pad[0].get()
    }

    #[inline]
    pub fn width(self) -> Option<IssLength> {
        self.to_style().hot.width
    }

    #[inline]
    pub fn height(self) -> Option<IssLength> {
        self.to_style().hot.height
    }

    #[inline]
    pub fn bg(self) -> Option<IssColor> {
        self.to_style().hot.bg_opt()
    }

    #[inline]
    pub fn has_selector_chains(self) -> bool {
        self.to_style().has_selector_chains()
    }

    #[inline]
    pub fn has_has_selector(self) -> bool {
        self.to_style().has_has_selector()
    }

    #[inline]
    pub fn has_has_attr_selector(self) -> bool {
        self.to_style().has_has_attr_selector()
    }

    #[inline]
    pub fn has_descendant_combinator(self) -> bool {
        self.to_style().has_descendant_combinator()
    }

    #[inline]
    pub fn has_direct_child_combinator(self) -> bool {
        self.to_style().has_direct_child_combinator()
    }
}

impl<'a> From<crate::style::spec::TwStyle> for StyleRef<'a> {
    #[inline]
    fn from(tw: crate::style::spec::TwStyle) -> Self {
        tw.as_style_ref()
    }
}

impl<'a> From<&crate::style::spec::TwStyle> for StyleRef<'a> {
    #[inline]
    fn from(tw: &crate::style::spec::TwStyle) -> Self {
        tw.as_style_ref()
    }
}

impl From<crate::style::spec::TwStyle> for IssStyle {
    #[inline]
    fn from(tw: crate::style::spec::TwStyle) -> Self {
        tw.to_style()
    }
}

impl From<&crate::style::spec::TwStyle> for IssStyle {
    #[inline]
    fn from(tw: &crate::style::spec::TwStyle) -> Self {
        tw.to_style()
    }
}

impl PartialEq<IssStyle> for crate::style::spec::TwStyle {
    fn eq(&self, other: &IssStyle) -> bool {
        super::hot::styles_semantically_equal(&self.as_style_ref(), &other.as_style_ref())
    }
}

impl PartialEq<crate::style::spec::TwStyle> for IssStyle {
    fn eq(&self, other: &crate::style::spec::TwStyle) -> bool {
        other == self
    }
}

impl<'a> PartialEq<crate::style::spec::TwStyle> for StyleRef<'a> {
    fn eq(&self, other: &crate::style::spec::TwStyle) -> bool {
        super::hot::styles_semantically_equal(self, &other.as_style_ref())
    }
}
