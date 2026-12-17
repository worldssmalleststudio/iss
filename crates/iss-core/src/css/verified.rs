//! Verified Tailwind CSS v4 serializer gated by [`crate::schema::VerifiedRuntime`].
//!
//! Enforces Jagrit's Law at compile time:
//! 1. Every public CSS emission entry point requires `R: VerifiedRuntime`, proving that the
//!    runtime handles every registered property across all 5 consumer domains.
//! 2. `emit_prop_value` matches exhaustively on every variant of [`PropValue<S>`] under
//!    `#[deny(clippy::wildcard_enum_match_arm, unreachable_patterns)]` with ZERO raw-string
//!    pass-through.

#![deny(clippy::wildcard_enum_match_arm, unreachable_patterns)]

use core::fmt::Write as _;

use crate::{ShapeOutside, TextOrientation, WritingMode};
use crate::color::IssColor;
use crate::schema::{PropId, PropValue, VerifiedRuntime};
use crate::storage::{OwnedStorage, Storage};
use crate::style::spec::{
    DirMask, IntraTier, MediaFlags, Predicate, Rule, SelectorAtom, StyleSpec, StyleSpecData,
    TokenRule,
};
use crate::token::TokenExpr;
use crate::values::{
    AlphaMod, AnimationSpec, BgImageDecl, BoxShadowDecl, CalcOp, ClipBoxRef, ClipFillRule,
    ClipRadiusSpec, ClipShapeSpec, ColorExpr, ColorOrAuto, CompositorHint, ContainerUnit,
    ContentSpec, CursorSpec, EasingSpec, FilterChainSpec, FilterDecl, FilterOp, FilterOpSpec,
    FontFamilyEntrySpec, GradientKind, GradientSpec, GridTemplateSpec, GridTrackBoundSpec,
    GridTrackSpec, ImageSource, LengthExpr, LetterSpacingExpr, LineHeightExpr, LinearDirection,
    ListStyleTypeSpec, MaskImageDecl, OffsetExpr, PaintImageSpec, PathVerb, RadialSizeSpec,
    RingDecl, ScrollbarColorsSpec, SizeExpr, SvgPaintSpec, TransformDecl, TransformOpSpec,
    TransitionTargetSpec, ViaSlot, ViewportUnit,
};
use crate::{
    AlignContent, AlignItems, AlignSelf, Appearance, AspectRatio, AttrKind, AttrTarget,
    BackfaceVisibility, BgAttachment, BgBlendMode, BgClip, BgOrigin, BgRepeat, BgSize, BgSizeDim,
    BorderCollapse, BorderStyle, BoxDecorationBreak, BoxSizing, BreakEdge, BreakInside,
    CaptionSide, Clear, ColorScheme, ColumnFill, ColumnSpan, Columns, ContainerType, Cursor,
    Display, FieldSizing,
    FlexDirection, FlexWrap, Float, FontSmoothing, FontStretch, FontStyle, FontVariantNumeric,
    FontWeight, ForcedColorAdjust, GradientDirection, GradientInterp, GridAutoFlow, GridLine,
    Hyphens, Isolation, IssDirection, IssThemeMode, JustifyContent, JustifyItems, JustifySelf,
    LineClamp, ListStylePosition, MediaPref, MixBlendMode, NodeStateFlags, ObjectFit,
    ObjectPosition, OutlineStyle, Overflow, OverflowWrap, OverscrollBehavior, PointerEvents, PosAxis,
    Position, PseudoElement, RadialExtent, RadialShape, Resize, ScrollBehavior, ScrollSnapAlign,
    ScrollSnapStop, ScrollSnapStrictness, ScrollSnapType, ScrollbarGutter, ScrollbarWidth,
    SimpleState, StepPosition, TableLayout, TextAlign, TextDecorationLine, TextDecorationSkipInk,
    TextDecorationStyle,
    TextDecorationThickness, TextOverflow, TextTransform, TextUnderlineOffset, TextWrap,
    TransformStyle, TransitionBehavior, UserSelect, VerticalAlign, Visibility,
    WhiteSpace, WordBreak, ZIndex,
};

/// Emits verified inline CSS declarations for all base rules and base custom tokens of `spec`.
///
/// Compile-time gated on `R: VerifiedRuntime` so parity/debug HTML can NEVER emit CSS for a
/// property that the runtime does not consume.
pub fn emit_verified_css<R: VerifiedRuntime>(spec: &StyleSpec) -> String {
    match spec {
        StyleSpec::Static(s) => emit_verified_css_data::<R, _>(s),
        StyleSpec::Owned(o) => emit_verified_css_data::<R, _>(o),
    }
}

/// Emits verified inline CSS declarations from a generic [`StyleSpecData<S>`].
pub fn emit_verified_css_data<R: VerifiedRuntime, S: Storage>(spec: &StyleSpecData<S>) -> String {
    let mut decls: Vec<String> = Vec::new();
    for tr in spec.tokens.as_ref() {
        if tr.predicate.is_base() && tr.dir.has_ltr() {
            let imp = if tr.tier == IntraTier::Important {
                " !important"
            } else {
                ""
            };
            decls.push(format!(
                "{}: {}{}",
                tr.token.name.as_ref(),
                fmt_token_expr(&tr.value),
                imp
            ));
        }
    }
    emit_base_rules_slice(spec.rules.as_ref(), &mut decls);
    decls.join("; ")
}

/// Emits verified CSS stylesheet rules for all non-base conditional predicates scoped to
/// `scope_selector` using default `prefers-color-scheme: dark` mode.
pub fn emit_verified_css_rules<R: VerifiedRuntime>(
    spec: &StyleSpec,
    scope_selector: &str,
) -> Vec<String> {
    emit_verified_css_rules_with_theme_mode::<R>(spec, scope_selector, IssThemeMode::System)
}

/// Emits verified CSS stylesheet rules for all non-base conditional predicates scoped to
/// `scope_selector` under the requested [`IssThemeMode`].
pub fn emit_verified_css_rules_with_theme_mode<R: VerifiedRuntime>(
    spec: &StyleSpec,
    scope_selector: &str,
    theme_mode: IssThemeMode,
) -> Vec<String> {
    match spec {
        StyleSpec::Static(s) => {
            emit_verified_css_rules_data::<R, _>(s, scope_selector, theme_mode)
        }
        StyleSpec::Owned(o) => emit_verified_css_rules_data::<R, _>(o, scope_selector, theme_mode),
    }
}

/// Emits verified CSS stylesheet rules from a generic [`StyleSpecData<S>`].
pub fn emit_verified_css_rules_data<R: VerifiedRuntime, S: Storage>(
    spec: &StyleSpecData<S>,
    scope_selector: &str,
    theme_mode: IssThemeMode,
) -> Vec<String> {
    let mut out = Vec::new();
    type VariantRuleGroup<'a, St> = (
        &'a Predicate<St>,
        DirMask,
        Vec<&'a TokenRule<St>>,
        Vec<&'a Rule<St>>,
    );
    // Group non-base rules and tokens by `(Predicate, DirMask)` preserving canonical order.
    let mut groups: Vec<VariantRuleGroup<'_, S>> = Vec::new();

    for tr in spec.tokens.as_ref() {
        if tr.predicate.is_base() && tr.dir == DirMask::Both {
            continue;
        }
        if let Some(g) = groups
            .iter_mut()
            .find(|(p, d, _, _)| *p == &tr.predicate && *d == tr.dir)
        {
            g.2.push(tr);
        } else {
            groups.push((&tr.predicate, tr.dir, vec![tr], Vec::new()));
        }
    }

    for r in spec.rules.as_ref() {
        if r.predicate.is_base() && r.dir == DirMask::Both {
            continue;
        }
        if let Some(g) = groups
            .iter_mut()
            .find(|(p, d, _, _)| *p == &r.predicate && *d == r.dir)
        {
            g.3.push(r);
        } else {
            groups.push((&r.predicate, r.dir, Vec::new(), vec![r]));
        }
    }

    for (pred, dir, toks, rules) in groups {
        let mut decls = Vec::new();
        for tr in toks {
            let imp = if tr.tier == IntraTier::Important {
                " !important"
            } else {
                ""
            };
            decls.push(format!(
                "{}: {}{}",
                tr.token.name.as_ref(),
                fmt_token_expr(&tr.value),
                imp
            ));
        }
        let is_before_or_after = pred.chain.as_ref().iter().any(|a| {
            matches!(
                a,
                SelectorAtom::Pseudo(PseudoElement::Before | PseudoElement::After)
            )
        });
        if is_before_or_after && !rules.iter().any(|r| r.prop == PropId::Content) {
            decls.push(String::from("content: \"\""));
        }
        let base_border_color: Option<&PropValue<S>> = spec
            .rules
            .as_ref()
            .iter()
            .find(|r| r.predicate.is_base() && r.prop == PropId::BorderTopColor)
            .map(|r| &r.value);
        let owned_group: Vec<Rule<OwnedStorage>> =
            rules.iter().map(|r| {
                let mut o = r.to_owned_rule();
                o.predicate = Predicate::base();
                o.dir = DirMask::Both;
                o
            }).collect();
        let group_has_bw = owned_group.iter().any(|r| {
            matches!(
                r.prop,
                PropId::BorderTopWidth
                    | PropId::BorderRightWidth
                    | PropId::BorderBottomWidth
                    | PropId::BorderLeftWidth
            )
        });
        let group_has_bc = owned_group.iter().any(|r| {
            matches!(
                r.prop,
                PropId::BorderTopColor
                    | PropId::BorderRightColor
                    | PropId::BorderBottomColor
                    | PropId::BorderLeftColor
            )
        });
        emit_base_rules_slice(&owned_group, &mut decls);
        if group_has_bw && !group_has_bc
            && let Some(PropValue::BorderTopColor(c)) = base_border_color
                && let Some(pos) = decls.iter().position(|d| d == "border-color: currentColor") {
                    decls[pos] = format!("border-color: {}", fmt_color_expr(c));
                }
        if decls.is_empty() {
            continue;
        }
        let body = decls.join("; ");
        out.push(format_predicate_rule(
            pred,
            dir,
            scope_selector,
            &body,
            theme_mode,
        ));
    }
    out
}

fn emit_base_rules_slice<S: Storage>(rules: &[Rule<S>], out: &mut Vec<String>) {
    let n = rules.len();
    let mut consumed = vec![false; n];

    // Helper: find an unconsumed base rule matching `prop` and `dir`.
    let find_base = |prop: PropId, dir: DirMask, consumed: &[bool]| -> Option<usize> {
        (0..n).find(|&i| {
            !consumed[i]
                && rules[i].predicate.is_base()
                && rules[i].dir == dir
                && rules[i].prop == prop
        })
    };

    // 1. Collapse 4-side shorthands BEFORE logical pairs so `padding: var(--gap)` precedes
    //    `padding-inline-start: 16px` in CSS output!
    let quad_shorthands: &[([PropId; 4], &str)] = &[
        (
            [
                PropId::PaddingTop,
                PropId::PaddingRight,
                PropId::PaddingBottom,
                PropId::PaddingLeft,
            ],
            "padding",
        ),
        (
            [
                PropId::MarginTop,
                PropId::MarginRight,
                PropId::MarginBottom,
                PropId::MarginLeft,
            ],
            "margin",
        ),
        (
            [
                PropId::BorderTopLeftRadius,
                PropId::BorderTopRightRadius,
                PropId::BorderBottomRightRadius,
                PropId::BorderBottomLeftRadius,
            ],
            "border-radius",
        ),
        (
            [
                PropId::BorderTopWidth,
                PropId::BorderRightWidth,
                PropId::BorderBottomWidth,
                PropId::BorderLeftWidth,
            ],
            "border-width",
        ),
        (
            [
                PropId::BorderTopColor,
                PropId::BorderRightColor,
                PropId::BorderBottomColor,
                PropId::BorderLeftColor,
            ],
            "border-color",
        ),
    ];

    for &(props, css_shorthand) in quad_shorthands {
        let idxs = [
            find_base(props[0], DirMask::Both, &consumed),
            find_base(props[1], DirMask::Both, &consumed),
            find_base(props[2], DirMask::Both, &consumed),
            find_base(props[3], DirMask::Both, &consumed),
        ];
        if let [Some(t), Some(r), Some(b), Some(l)] = idxs {
            let vt = fmt_side_val(&rules[t].value);
            let vr = fmt_side_val(&rules[r].value);
            let vb = fmt_side_val(&rules[b].value);
            let vl = fmt_side_val(&rules[l].value);
            if let Some(ref vt_s) = vt
                && vt == vr
                    && vt == vb
                    && vt == vl
                    && rules[t].tier == rules[r].tier
                    && rules[t].tier == rules[b].tier
                    && rules[t].tier == rules[l].tier
                {
                    consumed[t] = true;
                    consumed[r] = true;
                    consumed[b] = true;
                    consumed[l] = true;
                    let imp = if rules[t].tier == IntraTier::Important {
                        " !important"
                    } else {
                        ""
                    };
                    out.push(format!("{css_shorthand}: {vt_s}{imp}"));
                    continue;
                }
            // Partial `!important` (e.g. `p-4 pl-2!`) OR uniform `border-color` + 1-side override
            // (e.g. `border-red-500 border-t-blue-500`): if 3 sides share the same Normal value,
            // emit the Normal shorthand first and let the differing/Important side emit after!
            let all_vals = [(t, vt), (r, vr), (b, vb), (l, vl)];
            let normals: Vec<(usize, &str)> = all_vals
                .iter()
                .filter_map(|(idx, v)| {
                    (rules[*idx].tier == IntraTier::Normal)
                        .then(|| v.as_deref().map(|s| (*idx, s)))
                        .flatten()
                })
                .collect();
            if normals.len() == 3 && normals.iter().all(|(_, s)| *s == normals[0].1) {
                let val_str = normals[0].1.to_owned();
                for (idx, _) in normals {
                    consumed[idx] = true;
                }
                out.push(format!("{css_shorthand}: {val_str}"));
                continue;
            }
            if css_shorthand == "border-color" && normals.len() == 4 {
                let mut majority: Option<&str> = None;
                for &(_, s) in &normals {
                    if normals.iter().filter(|(_, x)| *x == s).count() == 3 {
                        majority = Some(s);
                        break;
                    }
                }
                if let Some(maj) = majority {
                    let maj_owned = maj.to_owned();
                    for (idx, s) in normals {
                        if s == maj {
                            consumed[idx] = true;
                        }
                    }
                    out.push(format!("border-color: {maj_owned}"));
                    continue;
                }
            }
        }
        // Shorthand + logical override (e.g. `p-(--gap) ps-4` or `rounded-(--r) rounded-ss-lg`):
        if let (Some(t), Some(b)) = (idxs[0], idxs[2]) {
            let vt = fmt_side_val(&rules[t].value);
            let vb = fmt_side_val(&rules[b].value);
            let ltr_r = find_base(props[1], DirMask::Ltr, &consumed);
            let rtl_l = find_base(props[3], DirMask::Rtl, &consumed);
            if let (Some(lr), Some(rl)) = (ltr_r, rtl_l)
                && let Some(ref vt_s) = vt
                    && vt == vb
                        && vt == fmt_side_val(&rules[lr].value)
                        && vt == fmt_side_val(&rules[rl].value)
                        && rules[t].tier == rules[b].tier
                        && rules[t].tier == rules[lr].tier
                        && rules[t].tier == rules[rl].tier
                    {
                        consumed[t] = true;
                        consumed[b] = true;
                        consumed[lr] = true;
                        consumed[rl] = true;
                        let imp = if rules[t].tier == IntraTier::Important {
                            " !important"
                        } else {
                            ""
                        };
                        out.push(format!("{css_shorthand}: {vt_s}{imp}"));
                    }
        }
        // Border-radius shorthand + logical top/bottom corner override (e.g. `rounded-(--r) rounded-ss-lg`):
        // BottomRight(Both) == BottomLeft(Both) == TopLeft(Rtl) == TopRight(Ltr)
        if css_shorthand == "border-radius"
            && let (Some(br), Some(bl)) = (idxs[2], idxs[3]) {
                let vbr = fmt_side_val(&rules[br].value);
                let vbl = fmt_side_val(&rules[bl].value);
                let rtl_tl = find_base(props[0], DirMask::Rtl, &consumed);
                let ltr_tr = find_base(props[1], DirMask::Ltr, &consumed);
                if let (Some(rtl_tl), Some(ltr_tr)) = (rtl_tl, ltr_tr)
                    && let Some(ref vbr_s) = vbr
                        && vbr == vbl
                            && vbr == fmt_side_val(&rules[rtl_tl].value)
                            && vbr == fmt_side_val(&rules[ltr_tr].value)
                            && rules[br].tier == rules[bl].tier
                            && rules[br].tier == rules[rtl_tl].tier
                            && rules[br].tier == rules[ltr_tr].tier
                        {
                            consumed[br] = true;
                            consumed[bl] = true;
                            consumed[rtl_tl] = true;
                            consumed[ltr_tr] = true;
                            let imp = if rules[br].tier == IntraTier::Important {
                                " !important"
                            } else {
                                ""
                            };
                            out.push(format!("border-radius: {vbr_s}{imp}"));
                        }
            }
    }

    // Collapse `gap` when `GapX == GapY` with same tier.
    if let (Some(gx), Some(gy)) = (
        find_base(PropId::GapX, DirMask::Both, &consumed),
        find_base(PropId::GapY, DirMask::Both, &consumed),
    )
        && rules[gx].tier == rules[gy].tier
            && let (PropValue::GapX(vx), PropValue::GapY(vy)) = (&rules[gx].value, &rules[gy].value)
                && vx == vy {
                    consumed[gx] = true;
                    consumed[gy] = true;
                    let imp = if rules[gx].tier == IntraTier::Important {
                        " !important"
                    } else {
                        ""
                    };
                    out.push(format!("gap: {}{imp}", fmt_length_expr(vx)));
                }

    // Collapse `border-spacing` when `BorderSpacingX` and/or `BorderSpacingY` are present.
    if let (Some(bx), Some(by)) = (
        find_base(PropId::BorderSpacingX, DirMask::Both, &consumed),
        find_base(PropId::BorderSpacingY, DirMask::Both, &consumed),
    )
        && rules[bx].tier == rules[by].tier
            && let (PropValue::BorderSpacingX(vx), PropValue::BorderSpacingY(vy)) =
                (&rules[bx].value, &rules[by].value)
            {
                consumed[bx] = true;
                consumed[by] = true;
                let imp = if rules[bx].tier == IntraTier::Important {
                    " !important"
                } else {
                    ""
                };
                out.push(format!(
                    "border-spacing: {} {}{imp}",
                    fmt_length_expr(vx),
                    fmt_length_expr(vy)
                ));
            }

    // Collapse `scroll-snap-type` + `scroll-snap-strictness` into one CSS declaration.
    if let Some(st_idx) = find_base(PropId::ScrollSnapType, DirMask::Both, &consumed)
        && let PropValue::ScrollSnapType(st) = rules[st_idx].value {
            consumed[st_idx] = true;
            let strict_idx = find_base(PropId::ScrollSnapStrictness, DirMask::Both, &consumed);
            let strict_kw = if let Some(si) = strict_idx {
                consumed[si] = true;
                if matches!(
                    rules[si].value,
                    PropValue::ScrollSnapStrictness(ScrollSnapStrictness::Mandatory)
                ) {
                    "mandatory"
                } else {
                    "proximity"
                }
            } else {
                "proximity"
            };
            let imp = if rules[st_idx].tier == IntraTier::Important {
                " !important"
            } else {
                ""
            };
            let val_s = match st {
                ScrollSnapType::None => String::from("none"),
                ScrollSnapType::X => format!("x {strict_kw}"),
                ScrollSnapType::Y => format!("y {strict_kw}"),
                ScrollSnapType::Both => format!("both {strict_kw}"),
            };
            out.push(format!("scroll-snap-type: {val_s}{imp}"));
        }

    // 2. Pair logical `(DirMask::Ltr, left)` + `(DirMask::Rtl, right)` AND unpaired mixed
    //    logical+physical overrides (e.g. `ps-4 pl-2` -> Rtl-only right=16px + Both left=8px;
    //    `border-s-4 border-r-2` -> Ltr-only left=4px + Both right=2px).
    //    Emit unpaired logical declarations BEFORE physical `DirMask::Both` rules so CSS cascade
    //    matches `ps-4 pl-2` (`padding-inline-start: 16px; padding-left: 8px`)!
    let logical_pairs: &[(PropId, PropId, &str)] = &[
        (PropId::PaddingLeft, PropId::PaddingRight, "padding-inline-start"),
        (PropId::PaddingRight, PropId::PaddingLeft, "padding-inline-end"),
        (PropId::MarginLeft, PropId::MarginRight, "margin-inline-start"),
        (PropId::MarginRight, PropId::MarginLeft, "margin-inline-end"),
        (PropId::InsetLeft, PropId::InsetRight, "inset-inline-start"),
        (PropId::InsetRight, PropId::InsetLeft, "inset-inline-end"),
        (PropId::BorderLeftWidth, PropId::BorderRightWidth, "border-inline-start-width"),
        (PropId::BorderRightWidth, PropId::BorderLeftWidth, "border-inline-end-width"),
        (PropId::BorderLeftColor, PropId::BorderRightColor, "border-inline-start-color"),
        (PropId::BorderRightColor, PropId::BorderLeftColor, "border-inline-end-color"),
        (PropId::BorderTopLeftRadius, PropId::BorderTopRightRadius, "border-start-start-radius"),
        (PropId::BorderTopRightRadius, PropId::BorderTopLeftRadius, "border-start-end-radius"),
        (PropId::BorderBottomRightRadius, PropId::BorderBottomLeftRadius, "border-end-end-radius"),
        (PropId::BorderBottomLeftRadius, PropId::BorderBottomRightRadius, "border-end-start-radius"),
        (PropId::ScrollMarginLeft, PropId::ScrollMarginRight, "scroll-margin-inline-start"),
        (PropId::ScrollMarginRight, PropId::ScrollMarginLeft, "scroll-margin-inline-end"),
        (PropId::ScrollPaddingLeft, PropId::ScrollPaddingRight, "scroll-padding-inline-start"),
        (PropId::ScrollPaddingRight, PropId::ScrollPaddingLeft, "scroll-padding-inline-end"),
    ];

    // Collect pure logical pairs first (to emit after physical shorthands) vs unpaired mixed
    // logical remnants (where a physical override overwrote one of the two dir slots, so the
    // logical declaration preceded the physical override).
    let mut pure_logical_decls: Vec<String> = Vec::new();
    for i in 0..n {
        if consumed[i] || !rules[i].predicate.is_base() || rules[i].dir != DirMask::Ltr {
            continue;
        }
        let r_ltr = &rules[i];
        let Some(&(_, rtl_prop, css_prop)) =
            logical_pairs.iter().find(|(lp, _, _)| *lp == r_ltr.prop)
        else {
            continue;
        };
        if let Some(j) = (0..n).find(|&j| {
            i != j
                && !consumed[j]
                && rules[j].predicate.is_base()
                && rules[j].dir == DirMask::Rtl
                && rules[j].tier == r_ltr.tier
                && rules[j].prop == rtl_prop
                && same_side_val(&r_ltr.value, &rules[j].value)
        }) {
            consumed[i] = true;
            consumed[j] = true;
            let imp = if r_ltr.tier == IntraTier::Important {
                " !important"
            } else {
                ""
            };
            if let Some(v_css) = fmt_side_val(&r_ltr.value) {
                pure_logical_decls.push(format!("{css_prop}: {v_css}{imp}"));
            }
        }
    }

    // Any remaining unconsumed `DirMask::Ltr` or `DirMask::Rtl` rule is a mixed logical+physical
    // remnant (e.g. `ps-4 pl-2` leaves `Rtl(PaddingRight, 16px)` because `pl-2` overwrote `Ltr`).
    // Emit it BEFORE `DirMask::Both` physical rules!
    for i in 0..n {
        if consumed[i] || !rules[i].predicate.is_base() || rules[i].dir == DirMask::Both {
            continue;
        }
        let r = &rules[i];
        let css_prop = if r.dir == DirMask::Ltr {
            logical_pairs
                .iter()
                .find(|(lp, _, _)| *lp == r.prop)
                .map(|(_, _, css)| *css)
        } else {
            logical_pairs
                .iter()
                .find(|(_, rp, _)| *rp == r.prop)
                .map(|(_, _, css)| *css)
        };
        if let Some(css_prop) = css_prop {
            consumed[i] = true;
            let imp = if r.tier == IntraTier::Important {
                " !important"
            } else {
                ""
            };
            if let Some(v_css) = fmt_side_val(&r.value) {
                out.push(format!("{css_prop}: {v_css}{imp}"));
            }
        }
    }

    // 3. Emit remaining `DirMask::Both` base rules.
    let mut has_display = false;
    let mut has_flex_dir = false;
    let mut has_border_w = false;
    let mut has_border_c = false;
    let mut has_active_transition = false;
    let mut has_trans_dur = false;
    let mut has_trans_ease = false;

    for r in rules {
        if !r.predicate.is_base() {
            continue;
        }
        if r.prop == PropId::Display {
            has_display = true;
        } else if r.prop == PropId::FlexDirection {
            has_flex_dir = true;
        } else if matches!(
            r.prop,
            PropId::BorderTopWidth
                | PropId::BorderRightWidth
                | PropId::BorderBottomWidth
                | PropId::BorderLeftWidth
        ) {
            has_border_w = true;
        } else if matches!(
            r.prop,
            PropId::BorderTopColor
                | PropId::BorderRightColor
                | PropId::BorderBottomColor
                | PropId::BorderLeftColor
        ) {
            has_border_c = true;
        } else if r.prop == PropId::TransitionProperty {
            if !matches!(
                r.value,
                PropValue::TransitionProperty(TransitionTargetSpec::None)
            ) {
                has_active_transition = true;
            }
        } else if r.prop == PropId::TransitionDuration {
            has_trans_dur = true;
        } else if r.prop == PropId::TransitionTiming {
            has_trans_ease = true;
        }
    }

    if has_flex_dir && !has_display {
        out.push(String::from("display: flex"));
    }

    for i in 0..n {
        if consumed[i] {
            continue;
        }
        let r = &rules[i];
        if !r.predicate.is_base() || r.dir != DirMask::Both {
            continue;
        }
        consumed[i] = true;
        let imp = if r.tier == IntraTier::Important {
            " !important"
        } else {
            ""
        };
        emit_prop_value(&r.value, imp, out);
    }

    out.extend(pure_logical_decls);

    if has_border_w && !has_border_c {
        out.push(String::from("border-color: currentColor"));
    }
    if has_active_transition {
        if !has_trans_dur {
            out.push(String::from("transition-duration: 150ms"));
        }
        if !has_trans_ease {
            out.push(String::from(
                "transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1)",
            ));
        }
    }
}

fn same_side_val<S: Storage>(a: &PropValue<S>, b: &PropValue<S>) -> bool {
    match (a, b) {
        (
            PropValue::PaddingLeft(x) | PropValue::PaddingRight(x),
            PropValue::PaddingLeft(y) | PropValue::PaddingRight(y),
        ) => x == y,
        (
            PropValue::MarginLeft(x) | PropValue::MarginRight(x),
            PropValue::MarginLeft(y) | PropValue::MarginRight(y),
        ) => x == y,
        (
            PropValue::InsetLeft(x) | PropValue::InsetRight(x),
            PropValue::InsetLeft(y) | PropValue::InsetRight(y),
        ) => x == y,
        (
            PropValue::BorderLeftWidth(x) | PropValue::BorderRightWidth(x),
            PropValue::BorderLeftWidth(y) | PropValue::BorderRightWidth(y),
        ) => x == y,
        (
            PropValue::BorderLeftColor(x) | PropValue::BorderRightColor(x),
            PropValue::BorderLeftColor(y) | PropValue::BorderRightColor(y),
        ) => x == y,
        (
            PropValue::BorderTopLeftRadius(x)
            | PropValue::BorderTopRightRadius(x)
            | PropValue::BorderBottomRightRadius(x)
            | PropValue::BorderBottomLeftRadius(x),
            PropValue::BorderTopLeftRadius(y)
            | PropValue::BorderTopRightRadius(y)
            | PropValue::BorderBottomRightRadius(y)
            | PropValue::BorderBottomLeftRadius(y),
        ) => x == y,
        (
            PropValue::ScrollMarginLeft(x) | PropValue::ScrollMarginRight(x),
            PropValue::ScrollMarginLeft(y) | PropValue::ScrollMarginRight(y),
        ) => x == y,
        (
            PropValue::ScrollPaddingLeft(x) | PropValue::ScrollPaddingRight(x),
            PropValue::ScrollPaddingLeft(y) | PropValue::ScrollPaddingRight(y),
        ) => x == y,
        _ => false,
    }
}

fn fmt_corner_radius_expr<S: Storage>(cr: &crate::values::CornerRadiusExpr<S>) -> String {
    match &cr.y {
        Some(y) if **y != cr.x => format!("{} {}", fmt_length_expr(&cr.x), fmt_length_expr(&**y)),
        _ => fmt_length_expr(&cr.x),
    }
}

#[allow(clippy::wildcard_enum_match_arm)]
fn fmt_side_val<S: Storage>(v: &PropValue<S>) -> Option<String> {
    match v {
        PropValue::PaddingTop(l)
        | PropValue::PaddingRight(l)
        | PropValue::PaddingBottom(l)
        | PropValue::PaddingLeft(l)
        | PropValue::BorderTopWidth(l)
        | PropValue::BorderRightWidth(l)
        | PropValue::BorderBottomWidth(l)
        | PropValue::BorderLeftWidth(l)
        | PropValue::ScrollMarginTop(l)
        | PropValue::ScrollMarginRight(l)
        | PropValue::ScrollMarginBottom(l)
        | PropValue::ScrollMarginLeft(l)
        | PropValue::ScrollPaddingTop(l)
        | PropValue::ScrollPaddingRight(l)
        | PropValue::ScrollPaddingBottom(l)
        | PropValue::ScrollPaddingLeft(l) => Some(fmt_length_expr(l)),
        PropValue::BorderTopLeftRadius(cr)
        | PropValue::BorderTopRightRadius(cr)
        | PropValue::BorderBottomRightRadius(cr)
        | PropValue::BorderBottomLeftRadius(cr) => Some(fmt_corner_radius_expr(cr)),
        PropValue::MarginTop(o)
        | PropValue::MarginRight(o)
        | PropValue::MarginBottom(o)
        | PropValue::MarginLeft(o)
        | PropValue::InsetTop(o)
        | PropValue::InsetRight(o)
        | PropValue::InsetBottom(o)
        | PropValue::InsetLeft(o) => Some(fmt_offset_expr(o)),
        PropValue::BorderTopColor(c)
        | PropValue::BorderRightColor(c)
        | PropValue::BorderBottomColor(c)
        | PropValue::BorderLeftColor(c) => Some(fmt_color_expr(c)),
        _ => None,
    }
}

// ============================================================================
// Exhaustive PropValue<S> -> CSS declaration serializer (ZERO wildcard arm)
// ============================================================================

fn emit_prop_value<S: Storage>(value: &PropValue<S>, imp: &str, out: &mut Vec<String>) {
    match value {
        // ---- Band 0: Layout (71 properties) ----
        PropValue::Display(v) => out.push(format!(
            "display: {}{imp}",
            match v {
                Display::Block => "block",
                Display::InlineBlock => "inline-block",
                Display::Inline => "inline",
                Display::Flex => "flex",
                Display::InlineFlex => "inline-flex",
                Display::Grid => "grid",
                Display::InlineGrid => "inline-grid",
                Display::Contents => "contents",
                Display::None => "none",
                Display::FlowRoot => "flow-root",
                Display::Table => "table",
            }
        )),
        PropValue::BoxSizing(v) => out.push(format!(
            "box-sizing: {}{imp}",
            match v {
                BoxSizing::Border => "border-box",
                BoxSizing::Content => "content-box",
            }
        )),
        PropValue::Position(v) => out.push(format!(
            "position: {}{imp}",
            match v {
                Position::Static => "static",
                Position::Relative => "relative",
                Position::Absolute => "absolute",
                Position::Fixed => "fixed",
                Position::Sticky => "sticky",
            }
        )),
        PropValue::InsetTop(v) => out.push(format!("top: {}{imp}", fmt_offset_expr(v))),
        PropValue::InsetRight(v) => out.push(format!("right: {}{imp}", fmt_offset_expr(v))),
        PropValue::InsetBottom(v) => out.push(format!("bottom: {}{imp}", fmt_offset_expr(v))),
        PropValue::InsetLeft(v) => out.push(format!("left: {}{imp}", fmt_offset_expr(v))),
        PropValue::ZIndex(v) => out.push(format!(
            "z-index: {}{imp}",
            match v {
                ZIndex::Auto => String::from("auto"),
                ZIndex::Value(n) => format!("{n}"),
            }
        )),
        PropValue::PaddingTop(v) => out.push(format!("padding-top: {}{imp}", fmt_length_expr(v))),
        PropValue::PaddingRight(v) => {
            out.push(format!("padding-right: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::PaddingBottom(v) => {
            out.push(format!("padding-bottom: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::PaddingLeft(v) => {
            out.push(format!("padding-left: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::MarginTop(v) => out.push(format!("margin-top: {}{imp}", fmt_offset_expr(v))),
        PropValue::MarginRight(v) => {
            out.push(format!("margin-right: {}{imp}", fmt_offset_expr(v)))
        }
        PropValue::MarginBottom(v) => {
            out.push(format!("margin-bottom: {}{imp}", fmt_offset_expr(v)))
        }
        PropValue::MarginLeft(v) => out.push(format!("margin-left: {}{imp}", fmt_offset_expr(v))),
        PropValue::SpaceX(v) => out.push(format!("--tw-space-x: {}{imp}", fmt_length_expr(v))),
        PropValue::SpaceY(v) => out.push(format!("--tw-space-y: {}{imp}", fmt_length_expr(v))),
        PropValue::SpaceXReverse(v) => {
            out.push(format!("--tw-space-x-reverse: {}{imp}", u8::from(*v)))
        }
        PropValue::SpaceYReverse(v) => {
            out.push(format!("--tw-space-y-reverse: {}{imp}", u8::from(*v)))
        }
        PropValue::Width(v) => out.push(format!("width: {}{imp}", fmt_size_expr(v))),
        PropValue::Height(v) => out.push(format!("height: {}{imp}", fmt_size_expr(v))),
        PropValue::MinWidth(v) => out.push(format!("min-width: {}{imp}", fmt_size_expr(v))),
        PropValue::MaxWidth(v) => out.push(format!("max-width: {}{imp}", fmt_size_expr(v))),
        PropValue::MinHeight(v) => out.push(format!("min-height: {}{imp}", fmt_size_expr(v))),
        PropValue::MaxHeight(v) => out.push(format!("max-height: {}{imp}", fmt_size_expr(v))),
        PropValue::AspectRatio(v) => out.push(format!(
            "aspect-ratio: {}{imp}",
            match v {
                AspectRatio::Auto => String::from("auto"),
                AspectRatio::Ratio(w, h) => format!("{} / {}", fmt_num(*w), fmt_num(*h)),
            }
        )),
        PropValue::GapX(v) => out.push(format!("column-gap: {}{imp}", fmt_length_expr(v))),
        PropValue::GapY(v) => out.push(format!("row-gap: {}{imp}", fmt_length_expr(v))),
        PropValue::FlexDirection(v) => out.push(format!(
            "flex-direction: {}{imp}",
            match v {
                FlexDirection::Row => "row",
                FlexDirection::RowReverse => "row-reverse",
                FlexDirection::Col => "column",
                FlexDirection::ColReverse => "column-reverse",
            }
        )),
        PropValue::FlexWrap(v) => out.push(format!(
            "flex-wrap: {}{imp}",
            match v {
                FlexWrap::Nowrap => "nowrap",
                FlexWrap::Wrap => "wrap",
                FlexWrap::WrapReverse => "wrap-reverse",
            }
        )),
        PropValue::FlexBasis(v) => out.push(format!("flex-basis: {}{imp}", fmt_size_expr(v))),
        PropValue::FlexGrow(v) => out.push(format!("flex-grow: {}{imp}", fmt_num(*v))),
        PropValue::FlexShrink(v) => out.push(format!("flex-shrink: {}{imp}", fmt_num(*v))),
        PropValue::Order(v) => out.push(format!("order: {v}{imp}")),
        PropValue::GridTemplateColumns(v) => {
            out.push(format!("grid-template-columns: {}{imp}", fmt_grid_template(v)))
        }
        PropValue::GridTemplateRows(v) => {
            out.push(format!("grid-template-rows: {}{imp}", fmt_grid_template(v)))
        }
        PropValue::GridColumnStart(v) => {
            out.push(format!("grid-column-start: {}{imp}", fmt_grid_line(*v)))
        }
        PropValue::GridColumnEnd(v) => {
            out.push(format!("grid-column-end: {}{imp}", fmt_grid_line(*v)))
        }
        PropValue::GridRowStart(v) => {
            out.push(format!("grid-row-start: {}{imp}", fmt_grid_line(*v)))
        }
        PropValue::GridRowEnd(v) => {
            out.push(format!("grid-row-end: {}{imp}", fmt_grid_line(*v)))
        }
        PropValue::GridAutoFlow(v) => out.push(format!(
            "grid-auto-flow: {}{imp}",
            match v {
                GridAutoFlow::Row => "row",
                GridAutoFlow::Col => "column",
                GridAutoFlow::Dense => "dense",
                GridAutoFlow::RowDense => "row dense",
                GridAutoFlow::ColDense => "column dense",
            }
        )),
        PropValue::GridAutoColumns(v) => {
            out.push(format!("grid-auto-columns: {}{imp}", fmt_grid_track(v)))
        }
        PropValue::GridAutoRows(v) => {
            out.push(format!("grid-auto-rows: {}{imp}", fmt_grid_track(v)))
        }
        PropValue::JustifyContent(v) => out.push(format!(
            "justify-content: {}{imp}",
            match v {
                JustifyContent::Start => "flex-start",
                JustifyContent::End => "flex-end",
                JustifyContent::Center => "center",
                JustifyContent::Between => "space-between",
                JustifyContent::Around => "space-around",
                JustifyContent::Evenly => "space-evenly",
                JustifyContent::Stretch => "stretch",
                JustifyContent::Normal => "normal",
                JustifyContent::EndSafe => "safe flex-end",
                JustifyContent::CenterSafe => "safe center",
            }
        )),
        PropValue::JustifyItems(v) => out.push(format!(
            "justify-items: {}{imp}",
            match v {
                JustifyItems::Start => "start",
                JustifyItems::End => "end",
                JustifyItems::Center => "center",
                JustifyItems::Stretch => "stretch",
                JustifyItems::Normal => "normal",
                JustifyItems::EndSafe => "safe end",
                JustifyItems::CenterSafe => "safe center",
            }
        )),
        PropValue::JustifySelf(v) => out.push(format!(
            "justify-self: {}{imp}",
            match v {
                JustifySelf::Auto => "auto",
                JustifySelf::Start => "start",
                JustifySelf::End => "end",
                JustifySelf::Center => "center",
                JustifySelf::Stretch => "stretch",
                JustifySelf::EndSafe => "safe end",
                JustifySelf::CenterSafe => "safe center",
            }
        )),
        PropValue::AlignContent(v) => out.push(format!(
            "align-content: {}{imp}",
            match v {
                AlignContent::Normal => "normal",
                AlignContent::Center => "center",
                AlignContent::Start => "flex-start",
                AlignContent::End => "flex-end",
                AlignContent::Between => "space-between",
                AlignContent::Around => "space-around",
                AlignContent::Evenly => "space-evenly",
                AlignContent::Baseline => "baseline",
                AlignContent::Stretch => "stretch",
                AlignContent::EndSafe => "safe flex-end",
                AlignContent::CenterSafe => "safe center",
            }
        )),
        PropValue::AlignItems(v) => out.push(format!(
            "align-items: {}{imp}",
            match v {
                AlignItems::Start => "flex-start",
                AlignItems::End => "flex-end",
                AlignItems::Center => "center",
                AlignItems::Baseline => "baseline",
                AlignItems::Stretch => "stretch",
                AlignItems::EndSafe => "safe flex-end",
                AlignItems::CenterSafe => "safe center",
            }
        )),
        PropValue::AlignSelf(v) => out.push(format!(
            "align-self: {}{imp}",
            match v {
                AlignSelf::Auto => "auto",
                AlignSelf::Start => "flex-start",
                AlignSelf::End => "flex-end",
                AlignSelf::Center => "center",
                AlignSelf::Stretch => "stretch",
                AlignSelf::Baseline => "baseline",
                AlignSelf::EndSafe => "safe flex-end",
                AlignSelf::CenterSafe => "safe center",
            }
        )),
        PropValue::OverflowX(v) => out.push(format!("overflow-x: {}{imp}", fmt_overflow(*v))),
        PropValue::OverflowY(v) => out.push(format!("overflow-y: {}{imp}", fmt_overflow(*v))),
        PropValue::OverflowClipMargin(v) => {
            out.push(format!("overflow-clip-margin: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::OverscrollX(v) => {
            out.push(format!("overscroll-behavior-x: {}{imp}", fmt_overscroll(*v)))
        }
        PropValue::OverscrollY(v) => {
            out.push(format!("overscroll-behavior-y: {}{imp}", fmt_overscroll(*v)))
        }
        PropValue::Float(v) => out.push(format!(
            "float: {}{imp}",
            match v {
                Float::Start => "inline-start",
                Float::End => "inline-end",
                Float::Right => "right",
                Float::Left => "left",
                Float::None => "none",
            }
        )),
        PropValue::Clear(v) => out.push(format!(
            "clear: {}{imp}",
            match v {
                Clear::Start => "inline-start",
                Clear::End => "inline-end",
                Clear::Left => "left",
                Clear::Right => "right",
                Clear::Both => "both",
                Clear::None => "none",
            }
        )),
        PropValue::ShapeOutside(v) => out.push(format!(
            "shape-outside: {}{imp}",
            match v {
                ShapeOutside::None => String::from("none"),
                ShapeOutside::Circle(bp) => format!("circle({}%)", f32::from(*bp) / 100.0),
                ShapeOutside::Ellipse => String::from("ellipse()"),
                ShapeOutside::MarginBox => String::from("margin-box"),
            }
        )),
        PropValue::ObjectFit(v) => out.push(format!(
            "object-fit: {}{imp}",
            match v {
                ObjectFit::Contain => "contain",
                ObjectFit::Cover => "cover",
                ObjectFit::Fill => "fill",
                ObjectFit::None => "none",
                ObjectFit::ScaleDown => "scale-down",
            }
        )),
        PropValue::ObjectPosition(v) => {
            let pos_css = if *v == ObjectPosition::TOP_LEFT {
                String::from("top left")
            } else if *v == ObjectPosition::TOP {
                String::from("top")
            } else if *v == ObjectPosition::TOP_RIGHT {
                String::from("top right")
            } else if *v == ObjectPosition::LEFT {
                String::from("left")
            } else if *v == ObjectPosition::CENTER {
                String::from("center")
            } else if *v == ObjectPosition::RIGHT {
                String::from("right")
            } else if *v == ObjectPosition::BOTTOM_LEFT {
                String::from("bottom left")
            } else if *v == ObjectPosition::BOTTOM {
                String::from("bottom")
            } else if *v == ObjectPosition::BOTTOM_RIGHT {
                String::from("bottom right")
            } else {
                let fmt_axis = |a: PosAxis| match a {
                    PosAxis::Percent(p) => format!("{}%", fmt_num(p)),
                    PosAxis::Px(px) => fmt_px(px),
                };
                format!("{} {}", fmt_axis(v.x), fmt_axis(v.y))
            };
            out.push(format!("object-position: {pos_css}{imp}"));
        }
        PropValue::Columns(v) => out.push(format!(
            "columns: {}{imp}",
            match v {
                Columns::Auto => String::from("auto"),
                Columns::Count(n) => format!("{n}"),
                Columns::Width(px) => fmt_px(*px),
                Columns::CountAndWidth(n, px) => format!("{n} {}", fmt_px(*px)),
            }
        )),
        PropValue::ColumnFill(v) => out.push(format!(
            "column-fill: {}{imp}",
            match v {
                ColumnFill::Balance => "balance",
                ColumnFill::Auto => "auto",
            }
        )),
        PropValue::ColumnSpan(v) => out.push(format!(
            "column-span: {}{imp}",
            match v {
                ColumnSpan::None => "none",
                ColumnSpan::All => "all",
            }
        )),
        PropValue::BreakBefore(v) => {
            out.push(format!("break-before: {}{imp}", fmt_break_edge(*v)))
        }
        PropValue::BreakAfter(v) => out.push(format!("break-after: {}{imp}", fmt_break_edge(*v))),
        PropValue::BreakInside(v) => out.push(format!(
            "break-inside: {}{imp}",
            match v {
                BreakInside::Auto => "auto",
                BreakInside::Avoid => "avoid",
                BreakInside::AvoidPage => "avoid-page",
                BreakInside::AvoidColumn => "avoid-column",
            }
        )),
        PropValue::BoxDecorationBreak(v) => {
            let kw = match v {
                BoxDecorationBreak::Clone => "clone",
                BoxDecorationBreak::Slice => "slice",
            };
            out.push(format!("-webkit-box-decoration-break: {kw}{imp}"));
            out.push(format!("box-decoration-break: {kw}{imp}"));
        }
        PropValue::BorderCollapse(v) => out.push(format!(
            "border-collapse: {}{imp}",
            match v {
                BorderCollapse::Collapse => "collapse",
                BorderCollapse::Separate => "separate",
            }
        )),
        PropValue::BorderSpacingX(v) => {
            out.push(format!("--tw-border-spacing-x: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::BorderSpacingY(v) => {
            out.push(format!("--tw-border-spacing-y: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::TableLayout(v) => out.push(format!(
            "table-layout: {}{imp}",
            match v {
                TableLayout::Auto => "auto",
                TableLayout::Fixed => "fixed",
            }
        )),
        PropValue::CaptionSide(v) => out.push(format!(
            "caption-side: {}{imp}",
            match v {
                CaptionSide::Top => "top",
                CaptionSide::Bottom => "bottom",
            }
        )),
        PropValue::ContainerType(v) => out.push(format!(
            "container-type: {}{imp}",
            match v {
                ContainerType::None => "normal",
                ContainerType::InlineSize => "inline-size",
                ContainerType::Normal => "normal",
                ContainerType::Size => "size",
            }
        )),
        PropValue::ContainerName(v) => match &v.0 {
            Some(n) => out.push(format!("container-name: {}{imp}", n.as_ref())),
            None => out.push(format!("container-name: none{imp}")),
        },
        PropValue::Zoom(v) => {
            if (*v - 1.0).abs() < 1e-4 {
                out.push(format!("zoom: normal{imp}"));
            } else {
                out.push(format!("zoom: {}%{imp}", fmt_num(*v * 100.0)));
            }
        }

        // ---- Band 1: Paint (44 properties) ----
        PropValue::BackgroundColor(v) => {
            out.push(format!("background-color: {}{imp}", fmt_color_expr(v)))
        }
        PropValue::BackgroundImage(decl) => emit_bg_image_decl(decl, imp, out),
        PropValue::BackgroundClip(c) => out.push(format!(
            "background-clip: {}{imp}",
            match c {
                BgClip::Border => "border-box",
                BgClip::Padding => "padding-box",
                BgClip::Content => "content-box",
                BgClip::Text => "text",
            }
        )),
        PropValue::BorderTopWidth(v) => {
            out.push(format!("border-top-width: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::BorderRightWidth(v) => {
            out.push(format!("border-right-width: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::BorderBottomWidth(v) => {
            out.push(format!("border-bottom-width: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::BorderLeftWidth(v) => {
            out.push(format!("border-left-width: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::BorderTopColor(v) => {
            out.push(format!("border-top-color: {}{imp}", fmt_color_expr(v)))
        }
        PropValue::BorderRightColor(v) => {
            out.push(format!("border-right-color: {}{imp}", fmt_color_expr(v)))
        }
        PropValue::BorderBottomColor(v) => {
            out.push(format!("border-bottom-color: {}{imp}", fmt_color_expr(v)))
        }
        PropValue::BorderLeftColor(v) => {
            out.push(format!("border-left-color: {}{imp}", fmt_color_expr(v)))
        }
        PropValue::BorderStyle(v) => {
            out.push(format!("border-style: {}{imp}", fmt_border_style(*v)))
        }
        PropValue::BorderTopStyle(v) => {
            out.push(format!("border-top-style: {}{imp}", fmt_border_style(*v)))
        }
        PropValue::BorderRightStyle(v) => {
            out.push(format!("border-right-style: {}{imp}", fmt_border_style(*v)))
        }
        PropValue::BorderBottomStyle(v) => {
            out.push(format!("border-bottom-style: {}{imp}", fmt_border_style(*v)))
        }
        PropValue::BorderLeftStyle(v) => {
            out.push(format!("border-left-style: {}{imp}", fmt_border_style(*v)))
        }
        PropValue::BorderTopLeftRadius(v) => {
            out.push(format!(
                "border-top-left-radius: {}{imp}",
                fmt_corner_radius_expr(v)
            ))
        }
        PropValue::BorderTopRightRadius(v) => {
            out.push(format!(
                "border-top-right-radius: {}{imp}",
                fmt_corner_radius_expr(v)
            ))
        }
        PropValue::BorderBottomRightRadius(v) => out.push(format!(
            "border-bottom-right-radius: {}{imp}",
            fmt_corner_radius_expr(v)
        )),
        PropValue::BorderBottomLeftRadius(v) => out.push(format!(
            "border-bottom-left-radius: {}{imp}",
            fmt_corner_radius_expr(v)
        )),
        PropValue::BorderImageSource(v) => match v {
            crate::values::BorderImageSourceSpec::None => {
                out.push(format!("border-image-source: none{imp}"))
            }
            crate::values::BorderImageSourceSpec::Image(img) => {
                out.push(format!(
                    "border-image-source: {}{imp}",
                    fmt_paint_image(&**img)
                ))
            }
        },
        PropValue::BorderImageSlice(v) => {
            let fmt_dim = |d: crate::values::BorderImageSliceDim| match d {
                crate::values::BorderImageSliceDim::Number(n) => fmt_num(n),
                crate::values::BorderImageSliceDim::Percent(p) => format!("{}%", fmt_num(p)),
            };
            let fill = if v.fill { " fill" } else { "" };
            out.push(format!(
                "border-image-slice: {} {} {} {}{fill}{imp}",
                fmt_dim(v.sides[0]),
                fmt_dim(v.sides[1]),
                fmt_dim(v.sides[2]),
                fmt_dim(v.sides[3])
            ));
        }
        PropValue::BorderImageWidth(v) => {
            let fmt_dim = |d: &crate::values::BorderImageWidthDim<S>| match d {
                crate::values::BorderImageWidthDim::Number(n) => fmt_num(*n),
                crate::values::BorderImageWidthDim::Length(l) => fmt_length_expr(l),
                crate::values::BorderImageWidthDim::Auto => "auto".to_string(),
            };
            out.push(format!(
                "border-image-width: {} {} {} {}{imp}",
                fmt_dim(&v.sides[0]),
                fmt_dim(&v.sides[1]),
                fmt_dim(&v.sides[2]),
                fmt_dim(&v.sides[3])
            ));
        }
        PropValue::BorderImageOutset(v) => {
            let fmt_dim = |d: &crate::values::BorderImageOutsetDim<S>| match d {
                crate::values::BorderImageOutsetDim::Number(n) => fmt_num(*n),
                crate::values::BorderImageOutsetDim::Length(l) => fmt_length_expr(l),
            };
            out.push(format!(
                "border-image-outset: {} {} {} {}{imp}",
                fmt_dim(&v.sides[0]),
                fmt_dim(&v.sides[1]),
                fmt_dim(&v.sides[2]),
                fmt_dim(&v.sides[3])
            ));
        }
        PropValue::BorderImageRepeat(v) => {
            let fmt_m = |m: crate::values::BorderImageRepeatMode| match m {
                crate::values::BorderImageRepeatMode::Stretch => "stretch",
                crate::values::BorderImageRepeatMode::Repeat => "repeat",
                crate::values::BorderImageRepeatMode::Round => "round",
                crate::values::BorderImageRepeatMode::Space => "space",
            };
            if v.x == v.y {
                out.push(format!("border-image-repeat: {}{imp}", fmt_m(v.x)));
            } else {
                out.push(format!(
                    "border-image-repeat: {} {}{imp}",
                    fmt_m(v.x),
                    fmt_m(v.y)
                ));
            }
        }
        PropValue::BoxShadow(decl) => emit_box_shadow_decl("box-shadow", decl, imp, out),
        PropValue::OutlineWidth(v) => {
            out.push(format!("outline-width: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::OutlineStyle(v) => out.push(format!(
            "outline-style: {}{imp}",
            match v {
                OutlineStyle::Solid => "solid",
                OutlineStyle::Dashed => "dashed",
                OutlineStyle::Dotted => "dotted",
                OutlineStyle::Double => "double",
                OutlineStyle::None | OutlineStyle::Hidden => "none",
            }
        )),
        PropValue::OutlineColor(v) => {
            out.push(format!("outline-color: {}{imp}", fmt_color_expr(v)))
        }
        PropValue::OutlineOffset(v) => {
            out.push(format!("outline-offset: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::ColumnRuleWidth(v) => {
            out.push(format!("column-rule-width: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::ColumnRuleStyle(v) => out.push(format!(
            "column-rule-style: {}{imp}",
            fmt_border_style(*v)
        )),
        PropValue::ColumnRuleColor(v) => {
            out.push(format!("column-rule-color: {}{imp}", fmt_color_expr(v)))
        }
        PropValue::Ring(decl) => emit_ring_decl(decl, imp, out),
        PropValue::DivideX(v) => {
            if let Some(l) = v {
                out.push(format!("--tw-divide-x: {}{imp}", fmt_length_expr(l)));
            }
        }
        PropValue::DivideY(v) => {
            if let Some(l) = v {
                out.push(format!("--tw-divide-y: {}{imp}", fmt_length_expr(l)));
            }
        }
        PropValue::DivideColor(v) => {
            out.push(format!("--tw-divide-color: {}{imp}", fmt_color_expr(v)))
        }
        PropValue::DivideStyle(v) => {
            out.push(format!("--tw-divide-style: {}{imp}", fmt_border_style(*v)))
        }
        PropValue::DivideXReverse(v) => {
            out.push(format!("--tw-divide-x-reverse: {}{imp}", u8::from(*v)))
        }
        PropValue::DivideYReverse(v) => {
            out.push(format!("--tw-divide-y-reverse: {}{imp}", u8::from(*v)))
        }
        PropValue::SvgFill(v) => {
            if let Some(s) = fmt_svg_paint(v) {
                out.push(format!("fill: {s}{imp}"));
            }
        }
        PropValue::SvgStroke(v) => {
            if let Some(s) = fmt_svg_paint(v) {
                out.push(format!("stroke: {s}{imp}"));
            }
        }
        PropValue::SvgStrokeWidth(v) => {
            if let Some(l) = v {
                out.push(format!("stroke-width: {}{imp}", fmt_length_expr(l)));
            }
        }
        PropValue::Opacity(v) => out.push(format!("opacity: {}{imp}", fmt_num(*v))),
        PropValue::MixBlendMode(v) => {
            out.push(format!("mix-blend-mode: {}{imp}", fmt_mix_blend(*v)))
        }
        PropValue::Isolation(v) => out.push(format!(
            "isolation: {}{imp}",
            match v {
                Isolation::Isolate => "isolate",
                Isolation::Auto => "auto",
            }
        )),
        PropValue::Filter(decl) => emit_filter_decl("filter", decl, imp, out),
        PropValue::BackdropFilter(decl) => emit_filter_decl("backdrop-filter", decl, imp, out),
        PropValue::ClipPath(cp) => {
            out.push(format!("clip-path: {}{imp}", fmt_clip_shape(&*cp.0)))
        }
        PropValue::MaskImage(decl) => emit_mask_image_decl(decl, imp, out),
        PropValue::Transform(decl) => emit_transform_decl(decl, imp, out),
        PropValue::TransformOrigin(v) => {
            let x = fmt_length_expr(&v[0]);
            let y = fmt_length_expr(&v[1]);
            let is_zero_z = matches!(v[2], LengthExpr::Px(z) if z.abs() < 1e-4);
            if is_zero_z {
                out.push(format!("transform-origin: {x} {y}{imp}"));
            } else {
                out.push(format!(
                    "transform-origin: {x} {y} {}{imp}",
                    fmt_length_expr(&v[2])
                ));
            }
        }
        PropValue::Perspective(v) => match v {
            None => out.push(format!("perspective: none{imp}")),
            Some(l) => out.push(format!("perspective: {}{imp}", fmt_length_expr(l))),
        },
        PropValue::PerspectiveOrigin(v) => out.push(format!(
            "perspective-origin: {} {}{imp}",
            fmt_length_expr(&v[0]),
            fmt_length_expr(&v[1])
        )),
        PropValue::TransformStyle(v) => out.push(format!(
            "transform-style: {}{imp}",
            match v {
                TransformStyle::Flat => "flat",
                TransformStyle::Preserve3d => "preserve-3d",
            }
        )),
        PropValue::BackfaceVisibility(v) => out.push(format!(
            "backface-visibility: {}{imp}",
            match v {
                BackfaceVisibility::Visible => "visible",
                BackfaceVisibility::Hidden => "hidden",
            }
        )),
        PropValue::CompositorHint(h) => {
            let mut parts = Vec::new();
            if (h.0 & CompositorHint::WILL_CHANGE_TRANSFORM.0) != 0 {
                parts.push("transform");
            }
            if (h.0 & CompositorHint::WILL_CHANGE_OPACITY.0) != 0 {
                parts.push("opacity");
            }
            if (h.0 & CompositorHint::WILL_CHANGE_FILTER.0) != 0 {
                parts.push("filter");
            }
            if (h.0 & CompositorHint::WILL_CHANGE_SCROLL.0) != 0 {
                parts.push("scroll-position");
            }
            if (h.0 & CompositorHint::WILL_CHANGE_CONTENTS.0) != 0 {
                parts.push("contents");
            }
            if !parts.is_empty() {
                out.push(format!("will-change: {}{imp}", parts.join(", ")));
            } else if (h.0 & CompositorHint::FORCE_LAYER.0) != 0 {
                out.push(format!("will-change: transform{imp}"));
            } else {
                out.push(format!("will-change: auto{imp}"));
            }
        }

        // ---- Band 2: Animation (6 properties) ----
        PropValue::TransitionProperty(v) => out.push(format!(
            "transition-property: {}{imp}",
            match v {
                TransitionTargetSpec::None => String::from("none"),
                TransitionTargetSpec::All => String::from("all"),
                TransitionTargetSpec::Default => String::from(
                    "color, background-color, border-color, outline-color, text-decoration-color, fill, stroke, opacity, box-shadow, transform, translate, scale, rotate, filter, backdrop-filter"
                ),
                TransitionTargetSpec::Colors => String::from(
                    "color, background-color, border-color, outline-color, text-decoration-color, fill, stroke"
                ),
                TransitionTargetSpec::Opacity => String::from("opacity"),
                TransitionTargetSpec::Shadow => String::from("box-shadow"),
                TransitionTargetSpec::Transform => String::from("transform, translate, scale, rotate"),
                TransitionTargetSpec::Props(ps) => ps
                    .as_ref()
                    .iter()
                    .map(|p| p.meta().css_name)
                    .collect::<Vec<_>>()
                    .join(","),
            }
        )),
        PropValue::TransitionBehavior(v) => out.push(format!(
            "transition-behavior: {}{imp}",
            match v {
                TransitionBehavior::Normal => "normal",
                TransitionBehavior::Discrete => "allow-discrete",
            }
        )),
        PropValue::TransitionDuration(v) => {
            let s = match v {
                crate::values::DurationExpr::Initial => String::from("initial"),
                crate::values::DurationExpr::Ms(ms) => format!("{}ms", fmt_num(*ms)),
                crate::values::DurationExpr::Token { token, fallback_ms } => match fallback_ms {
                    Some(fb) => format!("var({}, {}ms)", token.name.as_ref(), fmt_num(*fb)),
                    None => format!("var({})", token.name.as_ref()),
                },
            };
            out.push(format!("transition-duration: {s}{imp}"));
        }
        PropValue::TransitionDelay(v) => {
            let s = match v {
                crate::values::DurationExpr::Initial => String::from("initial"),
                crate::values::DurationExpr::Ms(ms) => format!("{}ms", fmt_num(*ms)),
                crate::values::DurationExpr::Token { token, fallback_ms } => match fallback_ms {
                    Some(fb) => format!("var({}, {}ms)", token.name.as_ref(), fmt_num(*fb)),
                    None => format!("var({})", token.name.as_ref()),
                },
            };
            out.push(format!("transition-delay: {s}{imp}"));
        }
        PropValue::TransitionTiming(v) => {
            out.push(format!("transition-timing-function: {}{imp}", fmt_easing(*v)))
        }
        PropValue::Animation(v) => out.push(format!(
            "animation: {}{imp}",
            match &**v {
                AnimationSpec::None => String::from("none"),
                AnimationSpec::Spin => String::from("spin 1s linear infinite"),
                AnimationSpec::Ping => String::from("ping 1s cubic-bezier(0, 0, 0.2, 1) infinite"),
                AnimationSpec::Pulse => String::from("pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite"),
                AnimationSpec::Bounce => String::from("bounce 1s infinite"),
                AnimationSpec::Custom {
                    name,
                    duration_ms,
                    delay_ms,
                    timing,
                    iterations,
                } => {
                    let iter_s = if iterations.is_infinite() {
                        String::from("infinite")
                    } else {
                        fmt_num(*iterations)
                    };
                    let dur_s = if *duration_ms >= 1000.0 && (*duration_ms % 1000.0).abs() < 1e-4 {
                        format!("{}s", fmt_num(*duration_ms / 1000.0))
                    } else {
                        format!("{}ms", fmt_num(*duration_ms))
                    };
                    let anim_ease = match *timing {
                        EasingSpec::EaseIn => String::from("ease-in"),
                        EasingSpec::EaseOut => String::from("ease-out"),
                        EasingSpec::EaseInOut => String::from("ease-in-out"),
                        EasingSpec::Linear
                        | EasingSpec::Initial
                        | EasingSpec::CubicBezier(..)
                        | EasingSpec::Steps { .. } => fmt_easing(*timing),
                    };
                    if delay_ms.abs() > 1e-4 {
                        format!(
                            "{} {dur_s} {anim_ease} {}ms {}",
                            name.as_ref(),
                            fmt_num(*delay_ms),
                            iter_s
                        )
                    } else {
                        format!("{} {dur_s} {anim_ease} {}", name.as_ref(), iter_s)
                    }
                }
            }
        )),

        // ---- Band 3A: Text Reset (10 properties) ----
        PropValue::TextDecorationLine(v) => {
            if v.contains(TextDecorationLine::NONE) || v.0 == 0 {
                out.push(format!("text-decoration-line: none{imp}"));
            } else {
                let mut parts = Vec::new();
                if v.contains(TextDecorationLine::UNDERLINE) {
                    parts.push("underline");
                }
                if v.contains(TextDecorationLine::OVERLINE) {
                    parts.push("overline");
                }
                if v.contains(TextDecorationLine::LINE_THROUGH) {
                    parts.push("line-through");
                }
                out.push(format!("text-decoration-line: {}{imp}", parts.join(" ")));
            }
        }
        PropValue::TextDecorationStyle(v) => out.push(format!(
            "text-decoration-style: {}{imp}",
            match v {
                TextDecorationStyle::Solid => "solid",
                TextDecorationStyle::Double => "double",
                TextDecorationStyle::Dotted => "dotted",
                TextDecorationStyle::Dashed => "dashed",
                TextDecorationStyle::Wavy => "wavy",
            }
        )),
        PropValue::TextDecorationColor(v) => {
            out.push(format!("text-decoration-color: {}{imp}", fmt_color_expr(v)))
        }
        PropValue::TextDecorationThickness(v) => out.push(format!(
            "text-decoration-thickness: {}{imp}",
            match v {
                TextDecorationThickness::Auto => String::from("auto"),
                TextDecorationThickness::FromFont => String::from("from-font"),
                TextDecorationThickness::Px(px) => fmt_px(*px),
            }
        )),
        PropValue::TextUnderlineOffset(v) => out.push(format!(
            "text-underline-offset: {}{imp}",
            match v {
                TextUnderlineOffset::Auto => String::from("auto"),
                TextUnderlineOffset::Px(px) => fmt_px(*px),
            }
        )),
        PropValue::TextDecorationSkipInk(v) => out.push(format!(
            "text-decoration-skip-ink: {}{imp}",
            match v {
                TextDecorationSkipInk::Auto => "auto",
                TextDecorationSkipInk::None => "none",
                TextDecorationSkipInk::All => "all",
            }
        )),
        PropValue::TextOverflow(v) => out.push(format!(
            "text-overflow: {}{imp}",
            match v {
                TextOverflow::Clip => "clip",
                TextOverflow::Ellipsis => "ellipsis",
            }
        )),
        PropValue::LineClamp(v) => match v {
            LineClamp::None => out.push(format!("-webkit-line-clamp: unset{imp}")),
            LineClamp::Lines(n) => {
                out.push(format!("overflow: hidden{imp}"));
                out.push(format!("display: -webkit-box{imp}"));
                out.push(format!("-webkit-box-orient: vertical{imp}"));
                out.push(format!("-webkit-line-clamp: {n}{imp}"));
            }
        },
        PropValue::TextShadow(decl) => emit_box_shadow_decl("text-shadow", decl, imp, out),
        PropValue::VerticalAlign(v) => out.push(format!(
            "vertical-align: {}{imp}",
            match v {
                VerticalAlign::Baseline => String::from("baseline"),
                VerticalAlign::Top => String::from("top"),
                VerticalAlign::Middle => String::from("middle"),
                VerticalAlign::Bottom => String::from("bottom"),
                VerticalAlign::TextTop => String::from("text-top"),
                VerticalAlign::TextBottom => String::from("text-bottom"),
                VerticalAlign::Sub => String::from("sub"),
                VerticalAlign::Super => String::from("super"),
                VerticalAlign::Px(px) => fmt_px(*px),
            }
        )),
        PropValue::Content(v) => out.push(format!(
            "content: {}{imp}",
            match v {
                ContentSpec::None => String::from("none"),
                ContentSpec::Normal => String::from("normal"),
                ContentSpec::OpenQuote => String::from("open-quote"),
                ContentSpec::CloseQuote => String::from("close-quote"),
                ContentSpec::Text(t) => {
                    let s = t.as_ref();
                    if s.is_empty() {
                        String::from("\"\"")
                    } else {
                        format!("'{}'", s.replace('\'', "\\'"))
                    }
                }
            }
        )),

        // ---- Band 3B: Text Inherited (25 properties) ----
        PropValue::Direction(v) => out.push(format!(
            "direction: {}{imp}",
            match v {
                IssDirection::Ltr => "ltr",
                IssDirection::Rtl => "rtl",
            }
        )),
        PropValue::WritingMode(v) => out.push(format!(
            "writing-mode: {}{imp}",
            match v {
                WritingMode::HorizontalTb => "horizontal-tb",
                WritingMode::VerticalRl => "vertical-rl",
                WritingMode::VerticalLr => "vertical-lr",
                WritingMode::SidewaysRl => "sideways-rl",
                WritingMode::SidewaysLr => "sideways-lr",
            }
        )),
        PropValue::TextOrientation(v) => out.push(format!(
            "text-orientation: {}{imp}",
            match v {
                TextOrientation::Mixed => "mixed",
                TextOrientation::Upright => "upright",
                TextOrientation::Sideways => "sideways",
            }
        )),
        PropValue::FontSize(v) => out.push(format!("font-size: {}{imp}", fmt_length_expr(v))),
        PropValue::LineHeight(v) => out.push(format!(
            "line-height: {}{imp}",
            match v {
                LineHeightExpr::Normal => String::from("normal"),
                LineHeightExpr::Relative(r) => fmt_num(*r),
                LineHeightExpr::Length(l) => fmt_length_expr(l),
            }
        )),
        PropValue::Color(v) => out.push(format!("color: {}{imp}", fmt_color_expr(v))),
        PropValue::LetterSpacing(v) => out.push(format!(
            "letter-spacing: {}{imp}",
            match v {
                LetterSpacingExpr::Normal => String::from("normal"),
                LetterSpacingExpr::Length(l) => fmt_length_expr(l),
            }
        )),
        PropValue::WordSpacing(v) => {
            out.push(format!("word-spacing: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::FontFamily(v) => {
            let parts: Vec<String> = v
                .0
                .as_ref()
                .iter()
                .map(|e| match e {
                    FontFamilyEntrySpec::Sans => String::from("sans-serif"),
                    FontFamilyEntrySpec::Serif => String::from("serif"),
                    FontFamilyEntrySpec::Mono => String::from("monospace"),
                    FontFamilyEntrySpec::Named(n) => {
                        let s = n.as_ref();
                        if s.starts_with("--") {
                            format!("var({s})")
                        } else if s.contains(' ') {
                            format!("'{s}'")
                        } else {
                            s.to_owned()
                        }
                    }
                })
                .collect();
            if !parts.is_empty() {
                out.push(format!("font-family: {}{imp}", parts.join(", ")));
            }
        }
        PropValue::FontWeight(v) => out.push(format!(
            "font-weight: {}{imp}",
            match v {
                FontWeight::Thin => 100,
                FontWeight::ExtraLight => 200,
                FontWeight::Light => 300,
                FontWeight::Normal => 400,
                FontWeight::Medium => 500,
                FontWeight::Semibold => 600,
                FontWeight::Bold => 700,
                FontWeight::ExtraBold => 800,
                FontWeight::Black => 900,
                FontWeight::Custom(w) => *w,
            }
        )),
        PropValue::FontStyle(v) => out.push(format!(
            "font-style: {}{imp}",
            match v {
                FontStyle::Normal => "normal",
                FontStyle::Italic => "italic",
            }
        )),
        PropValue::FontStretch(v) => {
            let s = match v {
                FontStretch::UltraCondensed => String::from("50%"),
                FontStretch::ExtraCondensed => String::from("62.5%"),
                FontStretch::Condensed => String::from("75%"),
                FontStretch::SemiCondensed => String::from("87.5%"),
                FontStretch::Normal => String::from("100%"),
                FontStretch::SemiExpanded => String::from("112.5%"),
                FontStretch::Expanded => String::from("125%"),
                FontStretch::ExtraExpanded => String::from("150%"),
                FontStretch::UltraExpanded => String::from("200%"),
                FontStretch::Percent(p) => format!("{p}%"),
            };
            out.push(format!("font-stretch: {s}{imp}"));
        }
        PropValue::FontVariantNumeric(v) => {
            let v = v.resolved();
            if v.contains(FontVariantNumeric::NORMAL) || v.0 == 0 {
                out.push(format!("font-variant-numeric: normal{imp}"));
            } else {
                let mut parts = Vec::new();
                if v.contains(FontVariantNumeric::ORDINAL) {
                    parts.push("ordinal");
                }
                if v.contains(FontVariantNumeric::SLASHED_ZERO) {
                    parts.push("slashed-zero");
                }
                if v.contains(FontVariantNumeric::LINING_NUMS) {
                    parts.push("lining-nums");
                }
                if v.contains(FontVariantNumeric::OLDSTYLE_NUMS) {
                    parts.push("oldstyle-nums");
                }
                if v.contains(FontVariantNumeric::PROPORTIONAL_NUMS) {
                    parts.push("proportional-nums");
                }
                if v.contains(FontVariantNumeric::TABULAR_NUMS) {
                    parts.push("tabular-nums");
                }
                if v.contains(FontVariantNumeric::DIAGONAL_FRACTIONS) {
                    parts.push("diagonal-fractions");
                }
                if v.contains(FontVariantNumeric::STACKED_FRACTIONS) {
                    parts.push("stacked-fractions");
                }
                out.push(format!("font-variant-numeric: {}{imp}", parts.join(" ")));
            }
        }
        PropValue::FontFeatures(v) => {
            if v.0.as_ref().is_empty() {
                out.push(format!("font-feature-settings: normal{imp}"));
            } else {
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
                out.push(format!("font-feature-settings: {s}{imp}"));
            }
        }
        PropValue::FontSmoothing(v) => {
            if let Some(fs) = v {
                match fs {
                    FontSmoothing::Antialiased => {
                        out.push(format!("-webkit-font-smoothing: antialiased{imp}"));
                        out.push(format!("-moz-osx-font-smoothing: grayscale{imp}"));
                    }
                    FontSmoothing::Subpixel => {
                        out.push(format!("-webkit-font-smoothing: auto{imp}"));
                        out.push(format!("-moz-osx-font-smoothing: auto{imp}"));
                    }
                }
            }
        }
        PropValue::TextAlign(v) => out.push(format!(
            "text-align: {}{imp}",
            match v {
                TextAlign::Left => "left",
                TextAlign::Center => "center",
                TextAlign::Right => "right",
                TextAlign::Justify => "justify",
                TextAlign::Start => "start",
                TextAlign::End => "end",
            }
        )),
        PropValue::TextTransform(v) => out.push(format!(
            "text-transform: {}{imp}",
            match v {
                TextTransform::None => "none",
                TextTransform::Uppercase => "uppercase",
                TextTransform::Lowercase => "lowercase",
                TextTransform::Capitalize => "capitalize",
            }
        )),
        PropValue::TextWrap(v) => out.push(format!(
            "text-wrap: {}{imp}",
            match v {
                TextWrap::Wrap => "wrap",
                TextWrap::Nowrap => "nowrap",
                TextWrap::Balance => "balance",
                TextWrap::Pretty => "pretty",
            }
        )),
        PropValue::WhiteSpace(v) => out.push(format!(
            "white-space: {}{imp}",
            match v {
                WhiteSpace::Normal => "normal",
                WhiteSpace::Nowrap => "nowrap",
                WhiteSpace::Pre => "pre",
                WhiteSpace::PreLine => "pre-line",
                WhiteSpace::PreWrap => "pre-wrap",
                WhiteSpace::BreakSpaces => "break-spaces",
            }
        )),
        PropValue::WordBreak(v) => out.push(format!(
            "word-break: {}{imp}",
            match v {
                WordBreak::Normal => "normal",
                WordBreak::All => "break-all",
                WordBreak::Keep => "keep-all",
            }
        )),
        PropValue::OverflowWrap(v) => out.push(format!(
            "overflow-wrap: {}{imp}",
            match v {
                OverflowWrap::Normal => "normal",
                OverflowWrap::BreakWord => "break-word",
                OverflowWrap::Anywhere => "anywhere",
            }
        )),
        PropValue::Hyphens(v) => out.push(format!(
            "hyphens: {}{imp}",
            match v {
                Hyphens::None => "none",
                Hyphens::Manual => "manual",
                Hyphens::Auto => "auto",
            }
        )),
        PropValue::TextIndent(v) => out.push(format!("text-indent: {}{imp}", fmt_length_expr(v))),
        PropValue::TabSize(v) => out.push(format!("tab-size: {v}{imp}")),
        PropValue::ListStyleType(v) => out.push(format!(
            "list-style-type: {}{imp}",
            match v {
                ListStyleTypeSpec::None => String::from("none"),
                ListStyleTypeSpec::Disc => String::from("disc"),
                ListStyleTypeSpec::Decimal => String::from("decimal"),
                ListStyleTypeSpec::CounterName(s) => s.as_ref().to_owned(),
                ListStyleTypeSpec::Literal(s) => format!("\"{}\"", s.as_ref()),
            }
        )),
        PropValue::ListStylePosition(v) => out.push(format!(
            "list-style-position: {}{imp}",
            match v {
                ListStylePosition::Inside => "inside",
                ListStylePosition::Outside => "outside",
            }
        )),
        PropValue::ListStyleImage(v) => match v {
            None => out.push(format!("list-style-image: none{imp}")),
            Some(src) => out.push(format!("list-style-image: {}{imp}", fmt_image_source(src))),
        },

        // ---- Band 4A: Interaction Inherited (8 properties) ----
        PropValue::Visibility(v) => out.push(format!(
            "visibility: {}{imp}",
            match v {
                Visibility::Visible => "visible",
                Visibility::Hidden => "hidden",
                Visibility::Collapse => "collapse",
            }
        )),
        PropValue::PointerEvents(v) => out.push(format!(
            "pointer-events: {}{imp}",
            match v {
                PointerEvents::Auto => "auto",
                PointerEvents::None => "none",
            }
        )),
        PropValue::Cursor(v) => out.push(format!(
            "cursor: {}{imp}",
            match v {
                CursorSpec::Keyword(c) => fmt_cursor(*c).to_owned(),
                CursorSpec::Url {
                    src,
                    hotspot,
                    fallback,
                } => {
                    let url_s = if let ImageSource::LocalFile { path, .. } = src {
                        format!("url({})", path.as_ref())
                    } else {
                        fmt_image_source(src)
                    };
                    match hotspot {
                        Some((x, y)) => format!(
                            "{url_s} {} {}, {}",
                            fmt_num(*x),
                            fmt_num(*y),
                            fmt_cursor(*fallback)
                        ),
                        None => format!("{url_s}, {}", fmt_cursor(*fallback)),
                    }
                }
            }
        )),
        PropValue::UserSelect(v) => out.push(format!(
            "user-select: {}{imp}",
            match v {
                UserSelect::None => "none",
                UserSelect::Text => "text",
                UserSelect::All => "all",
                UserSelect::Auto => "auto",
            }
        )),
        PropValue::ColorScheme(v) => out.push(format!(
            "color-scheme: {}{imp}",
            match v {
                ColorScheme::Normal => "normal",
                ColorScheme::Dark => "dark",
                ColorScheme::Light => "light",
                ColorScheme::LightDark => "light dark",
                ColorScheme::OnlyDark => "only dark",
                ColorScheme::OnlyLight => "only light",
            }
        )),
        PropValue::AccentColor(v) => out.push(format!(
            "accent-color: {}{imp}",
            match v {
                ColorOrAuto::Auto => String::from("auto"),
                ColorOrAuto::Color(c) => fmt_color_expr(c),
            }
        )),
        PropValue::CaretColor(v) => out.push(format!(
            "caret-color: {}{imp}",
            match v {
                ColorOrAuto::Auto => String::from("auto"),
                ColorOrAuto::Color(c) => fmt_color_expr(c),
            }
        )),
        PropValue::ForcedColorAdjust(v) => out.push(format!(
            "forced-color-adjust: {}{imp}",
            match v {
                ForcedColorAdjust::Auto => "auto",
                ForcedColorAdjust::None => "none",
            }
        )),

        // ---- Band 4B: Interaction Reset (21 properties) ----
        PropValue::Appearance(v) => out.push(format!(
            "appearance: {}{imp}",
            match v {
                Appearance::None => "none",
                Appearance::Auto => "auto",
            }
        )),
        PropValue::FieldSizing(v) => out.push(format!(
            "field-sizing: {}{imp}",
            match v {
                FieldSizing::Fixed => "fixed",
                FieldSizing::Content => "content",
            }
        )),
        PropValue::Resize(v) => out.push(format!(
            "resize: {}{imp}",
            match v {
                Resize::None => "none",
                Resize::Both => "both",
                Resize::Vertical => "vertical",
                Resize::Horizontal => "horizontal",
            }
        )),
        PropValue::ScrollBehavior(v) => out.push(format!(
            "scroll-behavior: {}{imp}",
            match v {
                ScrollBehavior::Auto => "auto",
                ScrollBehavior::Smooth => "smooth",
            }
        )),
        PropValue::ScrollbarColor(v) => out.push(format!(
            "scrollbar-color: {}{imp}",
            match &**v {
                ScrollbarColorsSpec::Auto => String::from("auto"),
                ScrollbarColorsSpec::Custom { thumb, track, .. } => {
                    if matches!(thumb, Some(ColorExpr::Inherit))
                        || matches!(track, Some(ColorExpr::Inherit))
                    {
                        String::from("inherit")
                    } else {
                        format!(
                            "{} {}",
                            thumb
                                .as_ref()
                                .map_or_else(|| String::from("currentColor"), fmt_color_expr),
                            track
                                .as_ref()
                                .map_or_else(|| String::from("transparent"), fmt_color_expr),
                        )
                    }
                }
            }
        )),
        PropValue::ScrollbarWidth(v) => out.push(format!(
            "scrollbar-width: {}{imp}",
            match v {
                ScrollbarWidth::Auto => "auto",
                ScrollbarWidth::Thin => "thin",
                ScrollbarWidth::None => "none",
            }
        )),
        PropValue::ScrollbarGutter(v) => out.push(format!(
            "scrollbar-gutter: {}{imp}",
            match v {
                ScrollbarGutter::Auto => "auto",
                ScrollbarGutter::Stable => "stable",
                ScrollbarGutter::StableBothEdges => "stable both-edges",
            }
        )),
        PropValue::ScrollMarginTop(v) => {
            out.push(format!("scroll-margin-top: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::ScrollMarginRight(v) => {
            out.push(format!("scroll-margin-right: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::ScrollMarginBottom(v) => {
            out.push(format!("scroll-margin-bottom: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::ScrollMarginLeft(v) => {
            out.push(format!("scroll-margin-left: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::ScrollPaddingTop(v) => {
            out.push(format!("scroll-padding-top: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::ScrollPaddingRight(v) => {
            out.push(format!("scroll-padding-right: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::ScrollPaddingBottom(v) => out.push(format!(
            "scroll-padding-bottom: {}{imp}",
            fmt_length_expr(v)
        )),
        PropValue::ScrollPaddingLeft(v) => {
            out.push(format!("scroll-padding-left: {}{imp}", fmt_length_expr(v)))
        }
        PropValue::ScrollSnapAlign(v) => out.push(format!(
            "scroll-snap-align: {}{imp}",
            match v {
                ScrollSnapAlign::Start => "start",
                ScrollSnapAlign::End => "end",
                ScrollSnapAlign::Center => "center",
                ScrollSnapAlign::None => "none",
            }
        )),
        PropValue::ScrollSnapStop(v) => out.push(format!(
            "scroll-snap-stop: {}{imp}",
            match v {
                ScrollSnapStop::Normal => "normal",
                ScrollSnapStop::Always => "always",
            }
        )),
        PropValue::ScrollSnapType(v) => out.push(format!(
            "scroll-snap-type: {}{imp}",
            match v {
                ScrollSnapType::None => "none",
                ScrollSnapType::X => "x",
                ScrollSnapType::Y => "y",
                ScrollSnapType::Both => "both",
            }
        )),
        PropValue::ScrollSnapStrictness(v) => out.push(format!(
            "--tw-scroll-snap-strictness: {}{imp}",
            match v {
                ScrollSnapStrictness::Proximity => "proximity",
                ScrollSnapStrictness::Mandatory => "mandatory",
            }
        )),
        PropValue::TouchAction(v) => {
            let s = if let Some(ex) = v.exclusive_css() {
                ex.to_owned()
            } else {
                let mut parts: Vec<&str> = Vec::new();
                if let Some(px) = v.pan_x_css() {
                    parts.push(px);
                }
                if let Some(py) = v.pan_y_css() {
                    parts.push(py);
                }
                if v.has_pinch_zoom() {
                    parts.push("pinch-zoom");
                }
                if parts.is_empty() {
                    String::from("auto")
                } else {
                    parts.join(" ")
                }
            };
            out.push(format!("touch-action: {s}{imp}"));
        }
        PropValue::SrOnly(v) => {
            if *v {
                out.push(format!("position: absolute{imp}"));
                out.push(format!("width: 1px{imp}"));
                out.push(format!("height: 1px{imp}"));
                out.push(format!("padding: 0{imp}"));
                out.push(format!("margin: -1px{imp}"));
                out.push(format!("overflow: hidden{imp}"));
                out.push(format!("clip-path: inset(50%){imp}"));
                out.push(format!("white-space: nowrap{imp}"));
                out.push(format!("border-width: 0{imp}"));
            } else {
                out.push(format!("position: static{imp}"));
                out.push(format!("width: auto{imp}"));
                out.push(format!("height: auto{imp}"));
                out.push(format!("padding: 0{imp}"));
                out.push(format!("margin: 0{imp}"));
                out.push(format!("overflow: visible{imp}"));
                out.push(format!("clip-path: none{imp}"));
                out.push(format!("white-space: normal{imp}"));
            }
        }
    }
}

// ============================================================================
// Typed AST -> CSS formatters (strictly zero raw-string pass-through)
// ============================================================================

pub(crate) fn fmt_num(v: f32) -> String {
    if (v - v.round()).abs() < 1e-4 {
        format!("{}", v.round() as i32)
    } else {
        let s = format!("{v:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

fn fmt_px(v: f32) -> String {
    format!("{}px", fmt_num(v))
}

fn fmt_color(c: IssColor) -> String {
    if c.a == 0 && c.r == 0 && c.g == 0 && c.b == 0 {
        String::from("transparent")
    } else if c.a == 255 {
        format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
    } else {
        let a = f32::from(c.a) / 255.0;
        format!("rgba({}, {}, {}, {})", c.r, c.g, c.b, fmt_num(a))
    }
}

fn fmt_color_expr<S: Storage>(expr: &ColorExpr<S>) -> String {
    match expr {
        ColorExpr::Solid(c) => fmt_color(*c),
        ColorExpr::Inherit => String::from("inherit"),
        ColorExpr::LightDark { light, dark } => {
            format!("light-dark({}, {})", fmt_color(*light), fmt_color(*dark))
        }
        ColorExpr::CurrentColor { alpha: None } => String::from("currentColor"),
        ColorExpr::CurrentColor {
            alpha: Some(AlphaMod::Fixed(a)),
        } => format!(
            "color-mix(in oklab, currentColor {}%, transparent)",
            fmt_num(*a * 100.0)
        ),
        ColorExpr::Token {
            token,
            alpha,
            fallback,
        } => {
            let var_str = match fallback {
                Some(fb) => format!("var({}, {})", token.name.as_ref(), fmt_color(*fb)),
                None => format!("var({})", token.name.as_ref()),
            };
            match alpha {
                Some(AlphaMod::Fixed(a)) => format!(
                    "color-mix(in oklab, {var_str} {}%, transparent)",
                    fmt_num(*a * 100.0)
                ),
                None => var_str,
            }
        }
        ColorExpr::TokenChain {
            tokens,
            alpha,
            fallback,
        } => {
            let mut acc = fallback.map(fmt_color);
            for tok in tokens.as_ref().iter().rev() {
                acc = Some(match acc {
                    Some(inner) => format!("var({}, {inner})", tok.name.as_ref()),
                    None => format!("var({})", tok.name.as_ref()),
                });
            }
            let var_str = acc.unwrap_or_else(|| String::from("transparent"));
            match alpha {
                Some(AlphaMod::Fixed(a)) => format!(
                    "color-mix(in oklab, {var_str} {}%, transparent)",
                    fmt_num(*a * 100.0)
                ),
                None => var_str,
            }
        }
    }
}

fn fmt_length_expr<S: Storage>(l: &LengthExpr<S>) -> String {
    match l {
        LengthExpr::Px(v) => fmt_px(*v),
        LengthExpr::Rem(v) => format!("{}rem", fmt_num(*v)),
        LengthExpr::Em(v) => format!("{}em", fmt_num(*v)),
        LengthExpr::Lh(v) => format!("{}lh", fmt_num(*v)),
        LengthExpr::Percent(p) => format!("{}%", fmt_num(*p)),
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
            format!("{}{suf}", fmt_num(*v))
        }
        LengthExpr::Container(u, v) => {
            let suf = match u {
                ContainerUnit::Cqw => "cqw",
                ContainerUnit::Cqh => "cqh",
                ContainerUnit::Cqi => "cqi",
                ContainerUnit::Cqb => "cqb",
                ContainerUnit::Cqmin => "cqmin",
                ContainerUnit::Cqmax => "cqmax",
            };
            format!("{}{suf}", fmt_num(*v))
        }
        LengthExpr::Linear { pct, px } => {
            if *px >= 0.0 {
                format!("calc({}% + {}px)", fmt_num(*pct), fmt_num(*px))
            } else {
                format!("calc({}% - {}px)", fmt_num(*pct), fmt_num(-*px))
            }
        }
        LengthExpr::Token { token, fallback_px } => match fallback_px {
            Some(fb) => format!("var({}, {})", token.name.as_ref(), fmt_px(*fb)),
            None => format!("var({})", token.name.as_ref()),
        },
        LengthExpr::Calc(ops) => {
            let mut stack: Vec<String> = Vec::new();
            for op in ops.as_ref() {
                match op {
                    CalcOp::Px(v) => stack.push(fmt_px(*v)),
                    CalcOp::Rem(v) => stack.push(format!("{}rem", fmt_num(*v))),
                    CalcOp::Em(v) => stack.push(format!("{}em", fmt_num(*v))),
                    CalcOp::Lh(v) => stack.push(format!("{}lh", fmt_num(*v))),
                    CalcOp::Percent(p) => stack.push(format!("{}%", fmt_num(*p))),
                    CalcOp::Viewport(u, v) => {
                        stack.push(fmt_length_expr::<S>(&LengthExpr::Viewport(*u, *v)))
                    }
                    CalcOp::Container(u, v) => {
                        stack.push(fmt_length_expr::<S>(&LengthExpr::Container(*u, *v)))
                    }
                    CalcOp::Token(t) => stack.push(format!("var({})", t.name.as_ref())),
                    CalcOp::Fallback => {
                        if let (Some(fb), Some(primary)) = (stack.pop(), stack.pop()) {
                            if let Some(inner) =
                                primary.strip_prefix("var(").and_then(|s| s.strip_suffix(')'))
                            {
                                stack.push(format!("var({inner}, {fb})"));
                            } else {
                                stack.push(primary);
                            }
                        }
                    }
                    CalcOp::Add => {
                        if let (Some(b), Some(a)) = (stack.pop(), stack.pop()) {
                            stack.push(format!("({a} + {b})"));
                        }
                    }
                    CalcOp::Sub => {
                        if let (Some(b), Some(a)) = (stack.pop(), stack.pop()) {
                            stack.push(format!("({a} - {b})"));
                        }
                    }
                    CalcOp::Mul(k) => {
                        if let Some(a) = stack.pop() {
                            stack.push(format!("({a} * {})", fmt_num(*k)));
                        }
                    }
                    CalcOp::Div(k) => {
                        if let Some(a) = stack.pop() {
                            stack.push(format!("({a} / {})", fmt_num(*k)));
                        }
                    }
                    CalcOp::MulBinary => {
                        if let (Some(b), Some(a)) = (stack.pop(), stack.pop()) {
                            stack.push(format!("({a} * {b})"));
                        }
                    }
                    CalcOp::DivBinary => {
                        if let (Some(b), Some(a)) = (stack.pop(), stack.pop()) {
                            stack.push(format!("({a} / {b})"));
                        }
                    }
                    CalcOp::Min => {
                        if let (Some(b), Some(a)) = (stack.pop(), stack.pop()) {
                            stack.push(format!("min({a}, {b})"));
                        }
                    }
                    CalcOp::Max => {
                        if let (Some(b), Some(a)) = (stack.pop(), stack.pop()) {
                            stack.push(format!("max({a}, {b})"));
                        }
                    }
                    CalcOp::Clamp => {
                        if let (Some(hi), Some(val), Some(lo)) =
                            (stack.pop(), stack.pop(), stack.pop())
                        {
                            stack.push(format!("clamp({lo}, {val}, {hi})"));
                        }
                    }
                    CalcOp::Round(strategy) => {
                        if let (Some(step), Some(val)) = (stack.pop(), stack.pop()) {
                            let kw = match strategy {
                                crate::values::RoundStrategy::Nearest => "nearest",
                                crate::values::RoundStrategy::Up => "up",
                                crate::values::RoundStrategy::Down => "down",
                                crate::values::RoundStrategy::ToZero => "to-zero",
                            };
                            stack.push(format!("round({kw}, {val}, {step})"));
                        }
                    }
                    CalcOp::Abs => {
                        if let Some(a) = stack.pop() {
                            stack.push(format!("abs({a})"));
                        }
                    }
                    CalcOp::Sign => {
                        if let Some(a) = stack.pop() {
                            stack.push(format!("sign({a})"));
                        }
                    }
                    CalcOp::Mod => {
                        if let (Some(b), Some(a)) = (stack.pop(), stack.pop()) {
                            stack.push(format!("mod({a}, {b})"));
                        }
                    }
                    CalcOp::RemOp => {
                        if let (Some(b), Some(a)) = (stack.pop(), stack.pop()) {
                            stack.push(format!("rem({a}, {b})"));
                        }
                    }
                }
            }
            format!(
                "calc({})",
                stack.pop().unwrap_or_else(|| String::from("0px"))
            )
        }
    }
}

fn fmt_size_expr<S: Storage>(s: &SizeExpr<S>) -> String {
    match s {
        SizeExpr::Auto => String::from("auto"),
        SizeExpr::None => String::from("none"),
        SizeExpr::Length(l) => fmt_length_expr(l),
        SizeExpr::MinContent => String::from("min-content"),
        SizeExpr::MaxContent => String::from("max-content"),
        SizeExpr::FitContent => String::from("fit-content"),
        SizeExpr::Ch(c) => format!("{}ch", fmt_num(*c)),
    }
}

fn fmt_offset_expr<S: Storage>(o: &OffsetExpr<S>) -> String {
    match o {
        OffsetExpr::Auto => String::from("auto"),
        OffsetExpr::Length(l) => fmt_length_expr(l),
    }
}

fn fmt_token_expr<S: Storage>(t: &TokenExpr<S>) -> String {
    match t {
        TokenExpr::Color(c) => fmt_color_expr(c),
        TokenExpr::Length(l) => fmt_length_expr(l),
        TokenExpr::Number(n) => fmt_num(*n),
        TokenExpr::FontStack(fs) => fs
            .as_ref()
            .iter()
            .map(|e| match e {
                FontFamilyEntrySpec::Sans => String::from("ui-sans-serif, system-ui, sans-serif"),
                FontFamilyEntrySpec::Serif => String::from("ui-serif, Georgia, serif"),
                FontFamilyEntrySpec::Mono => String::from("ui-monospace, monospace"),
                FontFamilyEntrySpec::Named(n) => format!("\"{}\"", n.as_ref()),
            })
            .collect::<Vec<_>>()
            .join(", "),
        TokenExpr::Shadow(s) => {
            let mut tmp = Vec::new();
            emit_box_shadow_decl("box-shadow", s, "", &mut tmp);
            tmp.into_iter()
                .next()
                .and_then(|d| d.strip_prefix("box-shadow: ").map(str::to_owned))
                .unwrap_or_else(|| String::from("none"))
        }
        TokenExpr::Easing(e) => fmt_easing(*e),
        TokenExpr::Image(img) => fmt_paint_image(img),
        TokenExpr::Filter(f) => {
            let mut tmp = Vec::new();
            emit_filter_decl("filter", f, "", &mut tmp);
            tmp.into_iter()
                .next()
                .and_then(|d| d.strip_prefix("filter: ").map(str::to_owned))
                .unwrap_or_else(|| String::from("none"))
        }
        TokenExpr::Alias { chain } => chain
            .as_ref()
            .first()
            .map_or_else(|| String::from("initial"), |r| format!("var({})", r.name.as_ref())),
    }
}

fn fmt_grid_line(g: GridLine) -> String {
    match g {
        GridLine::Auto => String::from("auto"),
        GridLine::Line(n) => format!("{n}"),
        GridLine::Span(n) => format!("span {n} / span {n}"),
    }
}

fn fmt_grid_track_bound<S: Storage>(b: &GridTrackBoundSpec<S>) -> String {
    match b {
        GridTrackBoundSpec::Auto => String::from("auto"),
        GridTrackBoundSpec::MinContent => String::from("min-content"),
        GridTrackBoundSpec::MaxContent => String::from("max-content"),
        GridTrackBoundSpec::Fr(f) => format!("{}fr", fmt_num(*f)),
        GridTrackBoundSpec::Length(l) => fmt_length_expr(l),
    }
}

fn fmt_grid_track<S: Storage>(t: &GridTrackSpec<S>) -> String {
    match t {
        GridTrackSpec::Auto => String::from("auto"),
        GridTrackSpec::MinContent => String::from("min-content"),
        GridTrackSpec::MaxContent => String::from("max-content"),
        GridTrackSpec::Fr(f) => format!("{}fr", fmt_num(*f)),
        GridTrackSpec::Length(l) => fmt_length_expr(l),
        GridTrackSpec::MinMax { min, max } => {
            format!(
                "minmax({}, {})",
                fmt_grid_track_bound(min),
                fmt_grid_track_bound(max)
            )
        }
    }
}

fn fmt_grid_template<S: Storage>(tpl: &GridTemplateSpec<S>) -> String {
    match tpl {
        GridTemplateSpec::None => String::from("none"),
        GridTemplateSpec::Subgrid => String::from("subgrid"),
        GridTemplateSpec::RepeatEqual(n) => format!("repeat({n}, minmax(0, 1fr))"),
        GridTemplateSpec::Tracks(ts) => ts
            .as_ref()
            .iter()
            .map(fmt_grid_track)
            .collect::<Vec<_>>()
            .join(" "),
        GridTemplateSpec::AutoRepeat { kind, tracks } => {
            let kw = match kind {
                crate::values::GridAutoRepeatKind::AutoFit => "auto-fit",
                crate::values::GridAutoRepeatKind::AutoFill => "auto-fill",
            };
            let inner = tracks
                .as_ref()
                .iter()
                .map(fmt_grid_track)
                .collect::<Vec<_>>()
                .join(" ");
            format!("repeat({kw}, {inner})")
        }
    }
}

fn fmt_overflow(v: Overflow) -> &'static str {
    match v {
        Overflow::Visible => "visible",
        Overflow::Hidden => "hidden",
        Overflow::Clip => "clip",
        Overflow::Scroll => "scroll",
        Overflow::Auto => "auto",
    }
}

fn fmt_overscroll(v: OverscrollBehavior) -> &'static str {
    match v {
        OverscrollBehavior::Auto => "auto",
        OverscrollBehavior::Contain => "contain",
        OverscrollBehavior::None => "none",
    }
}

fn fmt_break_edge(v: BreakEdge) -> &'static str {
    match v {
        BreakEdge::Auto => "auto",
        BreakEdge::Avoid => "avoid",
        BreakEdge::All => "all",
        BreakEdge::AvoidPage => "avoid-page",
        BreakEdge::Page => "page",
        BreakEdge::Left => "left",
        BreakEdge::Right => "right",
        BreakEdge::Column => "column",
    }
}

fn fmt_border_style(v: BorderStyle) -> &'static str {
    match v {
        BorderStyle::Solid => "solid",
        BorderStyle::Dashed => "dashed",
        BorderStyle::Dotted => "dotted",
        BorderStyle::Double => "double",
        BorderStyle::Hidden => "hidden",
        BorderStyle::None => "none",
        BorderStyle::Groove => "groove",
        BorderStyle::Ridge => "ridge",
        BorderStyle::Inset => "inset",
        BorderStyle::Outset => "outset",
    }
}

fn fmt_mix_blend(v: MixBlendMode) -> &'static str {
    match v {
        MixBlendMode::Normal => "normal",
        MixBlendMode::Multiply => "multiply",
        MixBlendMode::Screen => "screen",
        MixBlendMode::Overlay => "overlay",
        MixBlendMode::Darken => "darken",
        MixBlendMode::Lighten => "lighten",
        MixBlendMode::ColorDodge => "color-dodge",
        MixBlendMode::ColorBurn => "color-burn",
        MixBlendMode::HardLight => "hard-light",
        MixBlendMode::SoftLight => "soft-light",
        MixBlendMode::Difference => "difference",
        MixBlendMode::Exclusion => "exclusion",
        MixBlendMode::Hue => "hue",
        MixBlendMode::Saturation => "saturation",
        MixBlendMode::Color => "color",
        MixBlendMode::Luminosity => "luminosity",
        MixBlendMode::PlusDarker => "plus-darker",
        MixBlendMode::PlusLighter => "plus-lighter",
    }
}

fn fmt_bg_blend(v: BgBlendMode) -> &'static str {
    match v {
        BgBlendMode::Normal => "normal",
        BgBlendMode::Multiply => "multiply",
        BgBlendMode::Screen => "screen",
        BgBlendMode::Overlay => "overlay",
        BgBlendMode::Darken => "darken",
        BgBlendMode::Lighten => "lighten",
        BgBlendMode::ColorDodge => "color-dodge",
        BgBlendMode::ColorBurn => "color-burn",
        BgBlendMode::HardLight => "hard-light",
        BgBlendMode::SoftLight => "soft-light",
        BgBlendMode::Difference => "difference",
        BgBlendMode::Exclusion => "exclusion",
        BgBlendMode::Hue => "hue",
        BgBlendMode::Saturation => "saturation",
        BgBlendMode::Color => "color",
        BgBlendMode::Luminosity => "luminosity",
    }
}

fn fmt_bg_size_dim(d: BgSizeDim) -> String {
    match d {
        BgSizeDim::Auto => String::from("auto"),
        BgSizeDim::Px(px) => fmt_px(px),
        BgSizeDim::Percent(p) => format!("{}%", fmt_num(p)),
    }
}

fn fmt_bg_size(sz: BgSize) -> String {
    match sz {
        BgSize::Auto => String::from("auto"),
        BgSize::Cover => String::from("cover"),
        BgSize::Contain => String::from("contain"),
        BgSize::Custom(w, h) => format!("{} {}", fmt_bg_size_dim(w), fmt_bg_size_dim(h)),
    }
}

fn fmt_svg_paint<S: Storage>(p: &SvgPaintSpec<S>) -> Option<String> {
    match p {
        SvgPaintSpec::Unset => None,
        SvgPaintSpec::None => Some(String::from("none")),
        SvgPaintSpec::Inherit => Some(String::from("inherit")),
        SvgPaintSpec::Current => Some(String::from("currentColor")),
        SvgPaintSpec::Color(c) => Some(fmt_color_expr(c)),
    }
}

fn fmt_easing(e: EasingSpec) -> String {
    match e {
        EasingSpec::Initial => String::from("initial"),
        EasingSpec::Linear => String::from("linear"),
        EasingSpec::EaseIn => String::from("cubic-bezier(0.4, 0, 1, 1)"),
        EasingSpec::EaseOut => String::from("cubic-bezier(0, 0, 0.2, 1)"),
        EasingSpec::EaseInOut => String::from("cubic-bezier(0.4, 0, 0.2, 1)"),
        EasingSpec::CubicBezier([x1, y1, x2, y2]) => format!(
            "cubic-bezier({}, {}, {}, {})",
            fmt_num(x1),
            fmt_num(y1),
            fmt_num(x2),
            fmt_num(y2)
        ),
        EasingSpec::Steps { count, pos } => {
            let p = match pos {
                StepPosition::JumpEnd => "jump-end",
                StepPosition::JumpStart => "jump-start",
                StepPosition::JumpNone => "jump-none",
                StepPosition::JumpBoth => "jump-both",
            };
            format!("steps({count}, {p})")
        }
    }
}

fn fmt_cursor(c: Cursor) -> &'static str {
    match c {
        Cursor::Auto | Cursor::Custom => "auto",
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
    }
}

fn fmt_image_source<S: Storage>(src: &ImageSource<S>) -> String {
    match src {
        ImageSource::LocalFile { path, .. } => format!("url('{}')", path.as_ref()),
        ImageSource::InlineSvg { data } => format!("url('data:image/svg+xml,{}')", data.as_ref()),
        ImageSource::InlineBytes { .. } => String::from("url('data:image/png;base64,')"),
    }
}

fn fmt_paint_image<S: Storage>(img: &PaintImageSpec<S>) -> String {
    match img {
        PaintImageSpec::Image(src) => fmt_image_source(src),
        PaintImageSpec::Gradient(g) => fmt_gradient_spec(g),
    }
}

fn fmt_radial_shape(sh: RadialShape) -> &'static str {
    match sh {
        RadialShape::Ellipse => "ellipse",
        RadialShape::Circle => "circle",
    }
}

fn fmt_radial_extent(ex: RadialExtent) -> &'static str {
    match ex {
        RadialExtent::ClosestSide => "closest-side",
        RadialExtent::FarthestSide => "farthest-side",
        RadialExtent::ClosestCorner => "closest-corner",
        RadialExtent::FarthestCorner => "farthest-corner",
    }
}

fn fmt_gradient_spec<S: Storage>(g: &GradientSpec<S>) -> String {
    let rep = if g.repeating { "repeating-" } else { "" };
    let interp = g.interp.to_css();
    let stops = g
        .stops
        .as_ref()
        .iter()
        .map(|s| {
            let mut st = fmt_color_expr(&s.color);
            if let Some(ref p) = s.position {
                let _ = write!(st, " {}", fmt_length_expr(p));
            }
            if let Some(ref pe) = s.position_end {
                let _ = write!(st, " {}", fmt_length_expr(pe));
            }
            st
        })
        .collect::<Vec<_>>()
        .join(", ");
    match &g.kind {
        GradientKind::Linear { direction } => {
            let dir = match direction {
                LinearDirection::AngleDeg(d) => format!("{}deg", fmt_num(*d)),
                LinearDirection::SideOrCorner(d) => d.to_css().to_owned(),
            };
            format!("{rep}linear-gradient({dir} {interp}, {stops})")
        }
        GradientKind::Radial {
            shape,
            size,
            center,
        } => {
            let sz = match size {
                RadialSizeSpec::Extent(e) => fmt_radial_extent(*e).to_owned(),
                RadialSizeSpec::ExplicitCircle(r) => fmt_length_expr(r),
                RadialSizeSpec::ExplicitEllipse(rx, ry) => {
                    format!("{} {}", fmt_length_expr(rx), fmt_length_expr(ry))
                }
            };
            format!(
                "{rep}radial-gradient({} {sz} at {} {} {interp}, {stops})",
                fmt_radial_shape(*shape),
                fmt_length_expr(&center.0),
                fmt_length_expr(&center.1)
            )
        }
        GradientKind::Conic {
            from_angle_deg,
            center,
        } => format!(
            "{rep}conic-gradient(from {}deg at {} {} {interp}, {stops})",
            fmt_num(*from_angle_deg),
            fmt_length_expr(&center.0),
            fmt_length_expr(&center.1)
        ),
    }
}

fn emit_bg_image_decl<S: Storage>(decl: &BgImageDecl<S>, imp: &str, out: &mut Vec<String>) {
    match &decl.source {
        crate::values::BgImageSource::Unset => {}
        crate::values::BgImageSource::None => out.push(format!("background-image: none{imp}")),
        crate::values::BgImageSource::Explicit(layers) => {
            let imgs = layers
                .as_ref()
                .iter()
                .map(|l| fmt_paint_image(&l.source))
                .collect::<Vec<_>>()
                .join(", ");
            if !imgs.is_empty() {
                out.push(format!("background-image: {imgs}{imp}"));
            }
        }
        crate::values::BgImageSource::Slots { slots, .. } => {
            if let Some(ref kind) = slots.kind {
                let interp = slots.interp.unwrap_or(GradientInterp::Oklab).to_css();
                let mut stops = Vec::new();
                if let Some(ref f) = slots.from {
                    let mut s = fmt_color_expr(&f.color);
                    if let Some(p) = slots.from_pos.as_ref().or(f.position.as_ref()) {
                        let _ = write!(s, " {}", fmt_length_expr(p));
                    }
                    stops.push(s);
                }
                if let ViaSlot::Set(ref v) = slots.via {
                    let mut s = fmt_color_expr(&v.color);
                    if let Some(p) = slots.via_pos.as_ref().or(v.position.as_ref()) {
                        let _ = write!(s, " {}", fmt_length_expr(p));
                    }
                    stops.push(s);
                }
                if let Some(ref t) = slots.to {
                    let mut s = fmt_color_expr(&t.color);
                    if let Some(p) = slots.to_pos.as_ref().or(t.position.as_ref()) {
                        let _ = write!(s, " {}", fmt_length_expr(p));
                    }
                    stops.push(s);
                } else if slots.from.is_some() && matches!(slots.via, ViaSlot::Unset | ViaSlot::Cleared) {
                    stops.push(IssColor::TRANSPARENT.to_css());
                }
                let stop_str = stops.join(", ");
                let img = match kind {
                    GradientKind::Linear { direction } => {
                        let dir = match direction {
                            LinearDirection::AngleDeg(d) => format!("{}deg", fmt_num(*d)),
                            LinearDirection::SideOrCorner(d) => d.to_css().to_owned(),
                        };
                        format!("linear-gradient({dir} {interp}, {stop_str})")
                    }
                    GradientKind::Radial {
                        shape,
                        size,
                        center,
                    } => {
                        let sh = slots.radial_shape.unwrap_or(*shape);
                        let ex = match (slots.radial_extent, size) {
                            (Some(e), _) => fmt_radial_extent(e).to_owned(),
                            (None, RadialSizeSpec::Extent(e)) => fmt_radial_extent(*e).to_owned(),
                            (None, RadialSizeSpec::ExplicitCircle(r)) => fmt_length_expr(r),
                            (None, RadialSizeSpec::ExplicitEllipse(rx, ry)) => {
                                format!("{} {}", fmt_length_expr(rx), fmt_length_expr(ry))
                            }
                        };
                        let at = slots.grad_at.as_ref().unwrap_or(center);
                        format!(
                            "radial-gradient({} {ex} at {} {} {interp}, {stop_str})",
                            fmt_radial_shape(sh),
                            fmt_length_expr(&at.0),
                            fmt_length_expr(&at.1)
                        )
                    }
                    GradientKind::Conic {
                        from_angle_deg,
                        center,
                    } => {
                        let at = slots.grad_at.as_ref().unwrap_or(center);
                        format!(
                            "conic-gradient(from {}deg at {} {} {interp}, {stop_str})",
                            fmt_num(*from_angle_deg),
                            fmt_length_expr(&at.0),
                            fmt_length_expr(&at.1)
                        )
                    }
                };
                out.push(format!("background-image: {img}{imp}"));
            }
        }
    }
    if let Some(ref mods) = decl.modifiers {
        let fmt_repeat = |r: BgRepeat| match r {
            BgRepeat::Repeat => "repeat",
            BgRepeat::NoRepeat => "no-repeat",
            BgRepeat::RepeatX => "repeat-x",
            BgRepeat::RepeatY => "repeat-y",
            BgRepeat::Space => "space",
            BgRepeat::Round => "round",
        };
        let fmt_origin = |o: BgOrigin| match o {
            BgOrigin::Border => "border-box",
            BgOrigin::Padding => "padding-box",
            BgOrigin::Content => "content-box",
        };
        if let Some(ref sl) = mods.size_list {
            if !sl.as_ref().is_empty() {
                let joined = sl
                    .as_ref()
                    .iter()
                    .map(|s| fmt_bg_size(*s))
                    .collect::<Vec<_>>()
                    .join(", ");
                out.push(format!("background-size: {joined}{imp}"));
            }
        } else if let Some(sz) = mods.size {
            out.push(format!("background-size: {}{imp}", fmt_bg_size(sz)));
        }
        if let Some(ref pl) = mods.position_list {
            if !pl.as_ref().is_empty() {
                let joined = pl
                    .as_ref()
                    .iter()
                    .map(|(x, y)| format!("{} {}", fmt_length_expr(x), fmt_length_expr(y)))
                    .collect::<Vec<_>>()
                    .join(", ");
                out.push(format!("background-position: {joined}{imp}"));
            }
        } else if let Some((ref x, ref y)) = mods.position {
            if matches!((x, y), (LengthExpr::Percent(px), LengthExpr::Percent(py)) if (*px - 50.0).abs() < 1e-3 && (*py - 50.0).abs() < 1e-3)
            {
                out.push(format!("background-position: center{imp}"));
            } else {
                out.push(format!(
                    "background-position: {} {}{imp}",
                    fmt_length_expr(x),
                    fmt_length_expr(y)
                ));
            }
        }
        if let Some(ref rl) = mods.repeat_list {
            if !rl.as_ref().is_empty() {
                let joined = rl
                    .as_ref()
                    .iter()
                    .map(|r| fmt_repeat(*r))
                    .collect::<Vec<_>>()
                    .join(", ");
                out.push(format!("background-repeat: {joined}{imp}"));
            }
        } else if let Some(r) = mods.repeat {
            out.push(format!("background-repeat: {}{imp}", fmt_repeat(r)));
        }
        if let Some(ref ol) = mods.origin_list {
            if !ol.as_ref().is_empty() {
                let joined = ol
                    .as_ref()
                    .iter()
                    .map(|o| fmt_origin(*o))
                    .collect::<Vec<_>>()
                    .join(", ");
                out.push(format!("background-origin: {joined}{imp}"));
            }
        } else if let Some(o) = mods.origin {
            out.push(format!("background-origin: {}{imp}", fmt_origin(o)));
        }
        if let Some(a) = mods.attachment {
            out.push(format!(
                "background-attachment: {}{imp}",
                match a {
                    BgAttachment::Fixed => "fixed",
                    BgAttachment::Local => "local",
                    BgAttachment::Scroll => "scroll",
                }
            ));
        }
        if let Some(ref bls) = mods.blend_list {
            if !bls.as_ref().is_empty() {
                let joined = bls
                    .as_ref()
                    .iter()
                    .map(|b| fmt_bg_blend(*b))
                    .collect::<Vec<_>>()
                    .join(", ");
                out.push(format!("background-blend-mode: {joined}{imp}"));
            }
        } else if let Some(b) = mods.blend {
            out.push(format!("background-blend-mode: {}{imp}", fmt_bg_blend(b)));
        }
    }
}

fn emit_mask_image_decl<S: Storage>(decl: &MaskImageDecl<S>, imp: &str, out: &mut Vec<String>) {
    match &decl.source {
        crate::values::MaskImageSource::Unset => {}
        crate::values::MaskImageSource::None => out.push(format!("mask-image: none{imp}")),
        crate::values::MaskImageSource::Explicit(layers) => {
            let imgs = layers
                .as_ref()
                .iter()
                .map(|l| fmt_paint_image(&l.source))
                .collect::<Vec<_>>()
                .join(", ");
            if !imgs.is_empty() {
                out.push(format!("mask-image: {imgs}{imp}"));
            }
        }
        crate::values::MaskImageSource::Slots { slots, .. } => {
            let mut imgs = Vec::new();
            let fmt_stops = |es: Option<&crate::values::MaskEdgeStopSpec<S>>| {
                let fc = es
                    .and_then(|s| s.from_color.as_ref())
                    .map_or_else(|| String::from("black"), fmt_color_expr);
                let fp = es
                    .and_then(|s| s.from_pos.as_ref())
                    .map_or_else(|| String::from("0%"), fmt_length_expr);
                let tc = es
                    .and_then(|s| s.to_color.as_ref())
                    .map_or_else(|| String::from("transparent"), fmt_color_expr);
                let tp = es
                    .and_then(|s| s.to_pos.as_ref())
                    .map_or_else(|| String::from("100%"), fmt_length_expr);
                (fc, fp, tc, tp)
            };
            let edge_dirs = [
                GradientDirection::ToT,
                GradientDirection::ToR,
                GradientDirection::ToB,
                GradientDirection::ToL,
            ];
            for (edge, opt_es) in slots.edge_stops.iter().enumerate() {
                if let Some(es) = opt_es {
                    let (fc, fp, tc, tp) = fmt_stops(Some(es));
                    imgs.push(format!(
                        "linear-gradient({}, {fc} {fp}, {tc} {tp})",
                        edge_dirs[edge].to_css()
                    ));
                }
            }
            if slots.linear_angle.is_some() || slots.linear_stops.is_some() {
                let deg = slots.linear_angle.unwrap_or(0.0);
                let (fc, fp, tc, tp) = fmt_stops(slots.linear_stops.as_ref());
                imgs.push(format!(
                    "linear-gradient({}deg, {fc} {fp}, {tc} {tp})",
                    fmt_num(deg)
                ));
            }
            let has_radial = slots.radial_explicit
                || slots.radial_stops.is_some()
                || (slots.linear_angle.is_none()
                    && slots.linear_stops.is_none()
                    && slots.conic_angle.is_none()
                    && slots.conic_stops.is_none()
                    && slots.edge_stops.iter().all(Option::is_none)
                    && (slots.radial_shape.is_some()
                        || slots.radial_extent.is_some()
                        || slots.radial_at.is_some()));
            if has_radial {
                let sh = slots.radial_shape.unwrap_or(RadialShape::Ellipse);
                let ex = fmt_radial_extent(
                    slots.radial_extent.unwrap_or(RadialExtent::FarthestCorner),
                );
                let default_at = (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0));
                let at = slots.radial_at.as_ref().unwrap_or(&default_at);
                let (fc, fp, tc, tp) = fmt_stops(slots.radial_stops.as_ref());
                imgs.push(format!(
                    "radial-gradient({} {ex} at {} {}, {fc} {fp}, {tc} {tp})",
                    fmt_radial_shape(sh),
                    fmt_length_expr(&at.0),
                    fmt_length_expr(&at.1)
                ));
            }
            if slots.conic_angle.is_some() || slots.conic_stops.is_some() {
                let deg = slots.conic_angle.unwrap_or(0.0);
                let default_at = (LengthExpr::Percent(50.0), LengthExpr::Percent(50.0));
                let at = slots.radial_at.as_ref().unwrap_or(&default_at);
                let (fc, fp, tc, tp) = fmt_stops(slots.conic_stops.as_ref());
                imgs.push(format!(
                    "conic-gradient(from {}deg at {} {}, {fc} {fp}, {tc} {tp})",
                    fmt_num(deg),
                    fmt_length_expr(&at.0),
                    fmt_length_expr(&at.1)
                ));
            }
            if !imgs.is_empty() {
                out.push(format!("mask-image: {}{imp}", imgs.join(", ")));
            }
        }
    }
    if let Some(ref mods) = decl.modifiers {
        if let Some(ref list) = mods.mode_list {
            let joined = list
                .as_ref()
                .iter()
                .map(|m| m.to_css())
                .collect::<Vec<_>>()
                .join(", ");
            if !joined.is_empty() {
                out.push(format!("mask-mode: {joined}{imp}"));
            }
        } else if let Some(m) = mods.mode {
            out.push(format!("mask-mode: {}{imp}", m.to_css()));
        }
        if let Some(t) = mods.mask_type {
            out.push(format!("mask-type: {}{imp}", t.to_css()));
        }
        if let Some(ref list) = mods.composite_list {
            let joined = list
                .as_ref()
                .iter()
                .map(|c| c.to_css())
                .collect::<Vec<_>>()
                .join(", ");
            if !joined.is_empty() {
                out.push(format!("mask-composite: {joined}{imp}"));
            }
        } else if let Some(c) = mods.composite {
            out.push(format!("mask-composite: {}{imp}", c.to_css()));
        }
        if let Some(ref list) = mods.repeat_list {
            let joined = list
                .as_ref()
                .iter()
                .map(|r| r.to_css())
                .collect::<Vec<_>>()
                .join(", ");
            if !joined.is_empty() {
                out.push(format!("mask-repeat: {joined}{imp}"));
            }
        } else if let Some(r) = mods.repeat {
            out.push(format!("mask-repeat: {}{imp}", r.to_css()));
        }
        if let Some(ref list) = mods.origin_list {
            let joined = list
                .as_ref()
                .iter()
                .map(|o| o.to_css())
                .collect::<Vec<_>>()
                .join(", ");
            if !joined.is_empty() {
                out.push(format!("mask-origin: {joined}{imp}"));
            }
        } else if let Some(o) = mods.origin {
            out.push(format!("mask-origin: {}{imp}", o.to_css()));
        }
        if let Some(ref list) = mods.clip_list {
            let joined = list
                .as_ref()
                .iter()
                .map(|c| c.to_css())
                .collect::<Vec<_>>()
                .join(", ");
            if !joined.is_empty() {
                out.push(format!("mask-clip: {joined}{imp}"));
            }
        } else if let Some(c) = mods.clip {
            out.push(format!("mask-clip: {}{imp}", c.to_css()));
        }
        if let Some(ref list) = mods.position_list {
            let joined = list
                .as_ref()
                .iter()
                .map(|(x, y)| format!("{} {}", fmt_length_expr(x), fmt_length_expr(y)))
                .collect::<Vec<_>>()
                .join(", ");
            if !joined.is_empty() {
                out.push(format!("mask-position: {joined}{imp}"));
            }
        } else if let Some((ref x, ref y)) = mods.position {
            out.push(format!(
                "mask-position: {} {}{imp}",
                fmt_length_expr(x),
                fmt_length_expr(y)
            ));
        }
        if let Some(ref list) = mods.size_list {
            let joined = list
                .as_ref()
                .iter()
                .map(|sz| fmt_bg_size(*sz))
                .collect::<Vec<_>>()
                .join(", ");
            if !joined.is_empty() {
                out.push(format!("mask-size: {joined}{imp}"));
            }
        } else if let Some(sz) = mods.size {
            out.push(format!("mask-size: {}{imp}", fmt_bg_size(sz)));
        }
    }
}

fn emit_box_shadow_decl<S: Storage>(
    css_prop: &str,
    decl: &BoxShadowDecl<S>,
    imp: &str,
    out: &mut Vec<String>,
) {
    match decl {
        BoxShadowDecl::None => out.push(format!("{css_prop}: none{imp}")),
        BoxShadowDecl::Explicit(items) => {
            let parts: Vec<String> = items
                .as_ref()
                .iter()
                .map(|it| {
                    let ins = if it.inset { "inset " } else { "" };
                    format!(
                        "{ins}{} {} {} {} {}",
                        fmt_length_expr(&it.offset_x),
                        fmt_length_expr(&it.offset_y),
                        fmt_length_expr(&it.blur),
                        fmt_length_expr(&it.spread),
                        fmt_color_expr(&it.color)
                    )
                })
                .collect();
            out.push(format!("{css_prop}: {}{imp}", parts.join(", ")));
        }
        BoxShadowDecl::Slots { slots, .. } => {
            let mut layers = Vec::new();
            if let Some(p) = slots.outer_preset {
                for &(ox, oy, blur, spread, da) in p.layers() {
                    let col = match &slots.outer_color {
                        Some(c) => fmt_color_expr(c),
                        None => fmt_color(IssColor::BLACK.with_opacity(slots.outer_alpha.unwrap_or(da))),
                    };
                    layers.push(format!(
                        "{} {} {} {} {col}",
                        fmt_px(ox),
                        fmt_px(oy),
                        fmt_px(blur),
                        fmt_px(spread)
                    ));
                }
            }
            if let Some(p) = slots.inset_preset {
                let inset_layers = p.inset_layers();
                for &(ox, oy, blur, spread, da) in inset_layers {
                    let col = match &slots.inset_color {
                        Some(c) => fmt_color_expr(c),
                        None => fmt_color(IssColor::BLACK.with_opacity(slots.inset_alpha.unwrap_or(da))),
                    };
                    layers.push(format!(
                        "inset {} {} {} {} {col}",
                        fmt_px(ox),
                        fmt_px(oy),
                        fmt_px(blur),
                        fmt_px(spread)
                    ));
                }
            }
            if layers.is_empty() {
                out.push(format!("{css_prop}: none{imp}"));
            } else {
                out.push(format!("{css_prop}: {}{imp}", layers.join(", ")));
            }
        }
    }
}

fn emit_ring_decl<S: Storage>(decl: &RingDecl<S>, imp: &str, out: &mut Vec<String>) {
    let mut layers = Vec::new();
    if let Some(ref w) = decl.width {
        let ins = if decl.inset.unwrap_or(false) {
            "inset "
        } else {
            ""
        };
        let col = decl
            .color
            .as_ref()
            .map_or_else(|| String::from("currentColor"), fmt_color_expr);
        layers.push(format!("{ins}0 0 0 {} {col}", fmt_length_expr(w)));
    }
    if let Some(ref iw) = decl.inset_width {
        let col = decl
            .inset_color
            .as_ref()
            .map_or_else(|| String::from("currentColor"), fmt_color_expr);
        layers.push(format!("inset 0 0 0 {} {col}", fmt_length_expr(iw)));
    }
    if !layers.is_empty() {
        out.push(format!("--tw-ring-shadow: {}{imp}", layers.join(", ")));
    }
}

fn fmt_filter_op(op: FilterOp) -> String {
    match op {
        FilterOp::Blur(px) => format!("blur({})", fmt_px(px)),
        FilterOp::Brightness(v) => format!("brightness({}%)", fmt_num(v * 100.0)),
        FilterOp::Contrast(v) => format!("contrast({}%)", fmt_num(v * 100.0)),
        FilterOp::Grayscale(v) => format!("grayscale({}%)", fmt_num(v * 100.0)),
        FilterOp::HueRotateDeg(d) => format!("hue-rotate({}deg)", fmt_num(d)),
        FilterOp::Invert(v) => format!("invert({}%)", fmt_num(v * 100.0)),
        FilterOp::Opacity(v) => format!("opacity({}%)", fmt_num(v * 100.0)),
        FilterOp::Saturate(v) => format!("saturate({}%)", fmt_num(v * 100.0)),
        FilterOp::Sepia(v) => format!("sepia({}%)", fmt_num(v * 100.0)),
        FilterOp::DropShadow(ds) => format!(
            "drop-shadow({} {} {} {})",
            fmt_px(ds.offset_x),
            fmt_px(ds.offset_y),
            fmt_px(ds.blur_sigma),
            fmt_color(ds.color)
        ),
    }
}

fn emit_filter_decl<S: Storage>(
    css_prop: &str,
    decl: &FilterDecl<S>,
    imp: &str,
    out: &mut Vec<String>,
) {
    match decl {
        FilterDecl::Explicit(FilterChainSpec::Concrete(ops)) => {
            if ops.as_ref().is_empty() {
                out.push(format!("{css_prop}: none{imp}"));
            } else {
                let s = ops
                    .as_ref()
                    .iter()
                    .map(|op| fmt_filter_op(*op))
                    .collect::<Vec<_>>()
                    .join(" ");
                out.push(format!("{css_prop}: {s}{imp}"));
            }
        }
        FilterDecl::Explicit(FilterChainSpec::Expr(ops)) => {
            if ops.as_ref().is_empty() {
                out.push(format!("{css_prop}: none{imp}"));
            } else {
                let s = ops
                    .as_ref()
                    .iter()
                    .map(|op| match op {
                        FilterOpSpec::Blur(l) => format!("blur({})", fmt_length_expr(l)),
                        FilterOpSpec::Brightness(v) => format!("brightness({}%)", fmt_num(*v * 100.0)),
                        FilterOpSpec::Contrast(v) => format!("contrast({}%)", fmt_num(*v * 100.0)),
                        FilterOpSpec::Grayscale(v) => format!("grayscale({}%)", fmt_num(*v * 100.0)),
                        FilterOpSpec::HueRotateDeg(d) => format!("hue-rotate({}deg)", fmt_num(*d)),
                        FilterOpSpec::Invert(v) => format!("invert({}%)", fmt_num(*v * 100.0)),
                        FilterOpSpec::Opacity(v) => format!("opacity({}%)", fmt_num(*v * 100.0)),
                        FilterOpSpec::Saturate(v) => format!("saturate({}%)", fmt_num(*v * 100.0)),
                        FilterOpSpec::Sepia(v) => format!("sepia({}%)", fmt_num(*v * 100.0)),
                        FilterOpSpec::DropShadow {
                            offset_x,
                            offset_y,
                            blur_sigma,
                            color,
                        } => format!(
                            "drop-shadow({} {} {} {})",
                            fmt_length_expr(offset_x),
                            fmt_length_expr(offset_y),
                            fmt_length_expr(blur_sigma),
                            fmt_color_expr(color)
                        ),
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                out.push(format!("{css_prop}: {s}{imp}"));
            }
        }
        FilterDecl::Slots { slots, .. } => {
            let mut parts = Vec::new();
            if let Some(ref b) = slots.blur {
                parts.push(format!("blur({})", fmt_length_expr(b)));
            }
            if let Some(v) = slots.brightness {
                parts.push(format!("brightness({}%)", fmt_num(v * 100.0)));
            }
            if let Some(v) = slots.contrast {
                parts.push(format!("contrast({}%)", fmt_num(v * 100.0)));
            }
            if let Some(v) = slots.grayscale {
                parts.push(format!("grayscale({}%)", fmt_num(v * 100.0)));
            }
            if let Some(v) = slots.hue_rotate_deg {
                parts.push(format!("hue-rotate({}deg)", fmt_num(v)));
            }
            if let Some(v) = slots.invert {
                parts.push(format!("invert({}%)", fmt_num(v * 100.0)));
            }
            if let Some(v) = slots.opacity {
                parts.push(format!("opacity({}%)", fmt_num(v * 100.0)));
            }
            if let Some(v) = slots.saturate {
                parts.push(format!("saturate({}%)", fmt_num(v * 100.0)));
            }
            if let Some(v) = slots.sepia {
                parts.push(format!("sepia({}%)", fmt_num(v * 100.0)));
            }
            if let Some(ds) = slots.drop_shadow {
                parts.push(fmt_filter_op(FilterOp::DropShadow(ds)));
            } else if let Some(preset) = slots.drop_shadow_preset
                && let Some((ox, oy, blur, da)) = preset.layer() {
                    let col = match &slots.drop_shadow_color {
                        Some(c) => fmt_color_expr(c),
                        None => fmt_color(
                            IssColor::BLACK.with_opacity(slots.drop_shadow_alpha.unwrap_or(da)),
                        ),
                    };
                    parts.push(format!(
                        "drop-shadow({} {} {} {col})",
                        fmt_px(ox),
                        fmt_px(oy),
                        fmt_px(blur)
                    ));
                }
            if parts.is_empty() {
                out.push(format!("{css_prop}: none{imp}"));
            } else {
                out.push(format!("{css_prop}: {}{imp}", parts.join(" ")));
            }
        }
    }
}

fn fmt_clip_radius<S: Storage>(r: &ClipRadiusSpec<S>) -> String {
    match r {
        ClipRadiusSpec::ClosestSide => String::from("closest-side"),
        ClipRadiusSpec::FarthestSide => String::from("farthest-side"),
        ClipRadiusSpec::Length(l) => fmt_length_expr(l),
    }
}

fn fmt_clip_box_ref(b: ClipBoxRef) -> &'static str {
    match b {
        ClipBoxRef::BorderBox => "border-box",
        ClipBoxRef::PaddingBox => "padding-box",
        ClipBoxRef::ContentBox => "content-box",
        ClipBoxRef::MarginBox => "margin-box",
    }
}

fn fmt_clip_shape<S: Storage>(shape: &ClipShapeSpec<S>) -> String {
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
                "inset({} {} {} {}",
                fmt_length_expr(top),
                fmt_length_expr(right),
                fmt_length_expr(bottom),
                fmt_length_expr(left)
            );
            if radius.iter().any(|r| !matches!(r, LengthExpr::Px(v) if *v == 0.0)) {
                let _ = write!(
                    s,
                    " round {} {} {} {}",
                    fmt_length_expr(&radius[0]),
                    fmt_length_expr(&radius[1]),
                    fmt_length_expr(&radius[2]),
                    fmt_length_expr(&radius[3])
                );
            }
            s.push(')');
            if *ref_box != ClipBoxRef::BorderBox {
                let _ = write!(s, " {}", fmt_clip_box_ref(*ref_box));
            }
            s
        }
        ClipShapeSpec::Circle {
            radius,
            center,
            ref_box,
        } => {
            let mut s = format!(
                "circle({} at {} {})",
                fmt_clip_radius(radius),
                fmt_length_expr(&center.0),
                fmt_length_expr(&center.1)
            );
            if *ref_box != ClipBoxRef::BorderBox {
                let _ = write!(s, " {}", fmt_clip_box_ref(*ref_box));
            }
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
                fmt_clip_radius(rx),
                fmt_clip_radius(ry),
                fmt_length_expr(&center.0),
                fmt_length_expr(&center.1)
            );
            if *ref_box != ClipBoxRef::BorderBox {
                let _ = write!(s, " {}", fmt_clip_box_ref(*ref_box));
            }
            s
        }
        ClipShapeSpec::Polygon {
            fill_rule,
            points,
            ref_box,
        } => {
            let fr = match fill_rule {
                ClipFillRule::NonZero => "",
                ClipFillRule::EvenOdd => "evenodd, ",
            };
            let pts = points
                .as_ref()
                .iter()
                .map(|(x, y)| format!("{} {}", fmt_length_expr(x), fmt_length_expr(y)))
                .collect::<Vec<_>>()
                .join(", ");
            let mut s = format!("polygon({fr}{pts})");
            if *ref_box != ClipBoxRef::BorderBox {
                let _ = write!(s, " {}", fmt_clip_box_ref(*ref_box));
            }
            s
        }
        ClipShapeSpec::Path {
            fill_rule,
            verbs,
            ref_box,
        } => {
            let fr = match fill_rule {
                ClipFillRule::NonZero => "",
                ClipFillRule::EvenOdd => "evenodd, ",
            };
            let mut d = String::new();
            for v in verbs.as_ref() {
                match *v {
                    PathVerb::MoveTo(x, y) => {
                        let _ = write!(d, "M{} {} ", fmt_num(x), fmt_num(y));
                    }
                    PathVerb::LineTo(x, y) => {
                        let _ = write!(d, "L{} {} ", fmt_num(x), fmt_num(y));
                    }
                    PathVerb::QuadTo(cx, cy, x, y) => {
                        let _ = write!(
                            d,
                            "Q{} {} {} {} ",
                            fmt_num(cx),
                            fmt_num(cy),
                            fmt_num(x),
                            fmt_num(y)
                        );
                    }
                    PathVerb::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                        let _ = write!(
                            d,
                            "C{} {} {} {} {} {} ",
                            fmt_num(c1x),
                            fmt_num(c1y),
                            fmt_num(c2x),
                            fmt_num(c2y),
                            fmt_num(x),
                            fmt_num(y)
                        );
                    }
                    PathVerb::Close => d.push_str("Z "),
                }
            }
            let mut s = format!("path({fr}\"{}\")", d.trim_end());
            if *ref_box != ClipBoxRef::BorderBox {
                let _ = write!(s, " {}", fmt_clip_box_ref(*ref_box));
            }
            s
        }
    }
}

fn emit_transform_decl<S: Storage>(decl: &TransformDecl<S>, imp: &str, out: &mut Vec<String>) {
    match decl {
        TransformDecl::None => out.push(format!("transform: none{imp}")),
        TransformDecl::Explicit(ops) => {
            let parts: Vec<String> = ops
                .as_ref()
                .iter()
                .map(|op| match op {
                    TransformOpSpec::Translate3d(x, y, z) => format!(
                        "translate3d({}, {}, {})",
                        fmt_length_expr(x),
                        fmt_length_expr(y),
                        fmt_length_expr(z)
                    ),
                    TransformOpSpec::Scale3d(x, y, z) => {
                        format!("scale3d({}, {}, {})", fmt_num(*x), fmt_num(*y), fmt_num(*z))
                    }
                    TransformOpSpec::Rotate3d(x, y, z, deg) => format!(
                        "rotate3d({}, {}, {}, {}deg)",
                        fmt_num(*x),
                        fmt_num(*y),
                        fmt_num(*z),
                        fmt_num(*deg)
                    ),
                    TransformOpSpec::Skew(x, y) => {
                        format!("skew({}deg, {}deg)", fmt_num(*x), fmt_num(*y))
                    }
                    TransformOpSpec::Perspective(l) => {
                        format!("perspective({})", fmt_length_expr(l))
                    }
                    TransformOpSpec::Matrix3d(m) => {
                        let vals = m.iter().map(|v| fmt_num(*v)).collect::<Vec<_>>().join(", ");
                        format!("matrix3d({vals})")
                    }
                })
                .collect();
            out.push(format!("transform: {}{imp}", parts.join(" ")));
        }
        TransformDecl::Slots { slots, .. } => {
            if slots.translate_resets_prior
                && slots.translate_x.is_none()
                && slots.translate_y.is_none()
                && slots.translate_z.is_none()
            {
                out.push(format!("translate: none{imp}"));
            } else if slots.translate_x.is_some()
                || slots.translate_y.is_some()
                || slots.translate_z.is_some()
            {
                let x = slots
                    .translate_x
                    .as_ref()
                    .map_or_else(|| String::from("0px"), fmt_length_expr);
                let y = slots
                    .translate_y
                    .as_ref()
                    .map_or_else(|| String::from("0px"), fmt_length_expr);
                if let Some(ref z) = slots.translate_z {
                    out.push(format!("translate: {x} {y} {}{imp}", fmt_length_expr(z)));
                } else {
                    out.push(format!("translate: {x} {y}{imp}"));
                }
            }
            if slots.scale_resets_prior
                && slots.scale_x.is_none()
                && slots.scale_y.is_none()
                && slots.scale_z.is_none()
            {
                out.push(format!("scale: none{imp}"));
            } else if slots.scale_x.is_some() || slots.scale_y.is_some() || slots.scale_z.is_some()
            {
                let sx = fmt_num(slots.scale_x.unwrap_or(1.0) * 100.0);
                let sy = fmt_num(slots.scale_y.unwrap_or(1.0) * 100.0);
                if let Some(sz) = slots.scale_z {
                    out.push(format!("scale: {sx}% {sy}% {}%{imp}", fmt_num(sz * 100.0)));
                } else {
                    out.push(format!("scale: {sx}% {sy}%{imp}"));
                }
            }
            if slots.rotate_resets_prior
                && slots.rotate_x_deg.is_none()
                && slots.rotate_y_deg.is_none()
                && slots.rotate_z_deg.is_none()
            {
                out.push(format!("rotate: none{imp}"));
            } else {
                let mut tf_parts = Vec::new();
                let has_3d_rot = slots.rotate_x_deg.is_some() && slots.rotate_y_deg.is_some();
                if let Some(rx) = slots.rotate_x_deg {
                    tf_parts.push(format!("rotateX({}deg)", fmt_num(rx)));
                }
                if let Some(ry) = slots.rotate_y_deg {
                    tf_parts.push(format!("rotateY({}deg)", fmt_num(ry)));
                }
                if let Some(rz) = slots.rotate_z_deg {
                    if has_3d_rot {
                        tf_parts.push(format!("rotateZ({}deg)", fmt_num(rz)));
                    } else {
                        out.push(format!("rotate: {}deg{imp}", fmt_num(rz)));
                    }
                }
                if let Some(skx) = slots.skew_x_deg {
                    tf_parts.push(format!("skewX({}deg)", fmt_num(skx)));
                }
                if let Some(sky) = slots.skew_y_deg {
                    tf_parts.push(format!("skewY({}deg)", fmt_num(sky)));
                }
                if !tf_parts.is_empty() {
                    out.push(format!("transform: {}{imp}", tf_parts.join(" ")));
                }
            }
        }
    }
}

// ============================================================================
// Predicate -> CSS selector / @media / @container rule formatter
// ============================================================================

fn format_predicate_rule<S: Storage>(
    pred: &Predicate<S>,
    dir: DirMask,
    scope: &str,
    decls: &str,
    theme_mode: IssThemeMode,
) -> String {
    let mut sel = scope.to_owned();
    let mut wrappers: Vec<String> = Vec::new();

    if dir == DirMask::Rtl {
        sel.push_str(r#":where(:dir(rtl), [dir="rtl"], [dir="rtl"] *)"#);
    } else if dir == DirMask::Ltr {
        sel.push_str(r#":where(:dir(ltr), [dir="ltr"], [dir="ltr"] *)"#);
    }

    if pred.vp_min_q != 0 {
        let px = f32::from(pred.vp_min_q) * 0.5;
        wrappers.push(format!("@media (width >= {})", fmt_px(px)));
    }
    if pred.vp_max_q != 0 {
        let px = f32::from(u16::MAX.saturating_sub(pred.vp_max_q)) * 0.5;
        wrappers.push(format!("@media (width < {})", fmt_px(px)));
    }
    if pred.cq_min_q != 0 {
        let px = f32::from(pred.cq_min_q) * 0.5;
        wrappers.push(format!("@container (width >= {})", fmt_px(px)));
    }
    if pred.cq_max_q != 0 {
        let px = f32::from(u16::MAX.saturating_sub(pred.cq_max_q)) * 0.5;
        wrappers.push(format!("@container (width < {})", fmt_px(px)));
    }

    if (pred.media_flags & MediaFlags::DARK) != 0 {
        match theme_mode {
            IssThemeMode::System => {
                wrappers.push(String::from("@media (prefers-color-scheme: dark)"))
            }
            IssThemeMode::Class => {
                sel.push_str(":where(.dark, .dark *):not(:where(.dark .light, .dark .light *))");
            }
            IssThemeMode::DataAttribute { name, value } => {
                let _ = write!(
                    sel,
                    ":where([data-{name}=\"{value}\"], [data-{name}=\"{value}\"] *):not(:where([data-{name}=\"{value}\"] [data-{name}]:not([data-{name}=\"{value}\"]), [data-{name}=\"{value}\"] [data-{name}]:not([data-{name}=\"{value}\"]) *))"
                );
            }
        }
    }
    if (pred.media_flags & MediaFlags::MOTION_REDUCE) != 0 {
        wrappers.push(String::from("@media (prefers-reduced-motion: reduce)"));
    }
    if (pred.media_flags & MediaFlags::MOTION_SAFE) != 0 {
        wrappers.push(String::from("@media (prefers-reduced-motion: no-preference)"));
    }
    if (pred.media_flags & MediaFlags::CONTRAST_MORE) != 0 {
        wrappers.push(String::from("@media (prefers-contrast: more)"));
    }
    if (pred.media_flags & MediaFlags::CONTRAST_LESS) != 0 {
        wrappers.push(String::from("@media (prefers-contrast: less)"));
    }
    if (pred.media_flags & MediaFlags::FORCED_COLORS) != 0 {
        wrappers.push(String::from("@media (forced-colors: active)"));
    }

    if pred.state_mask.contains(NodeStateFlags::HOVER) {
        sel.push_str(":is(:hover, .iss-hover)");
    }
    if pred.state_mask.contains(NodeStateFlags::FOCUS) {
        sel.push_str(":is(:focus, .iss-focus)");
    }
    if pred.state_mask.contains(NodeStateFlags::FOCUS_VISIBLE) {
        sel.push_str(":is(:focus-visible, .iss-focus-visible)");
    }
    if pred.state_mask.contains(NodeStateFlags::ACTIVE) {
        sel.push_str(":is(:active, .iss-active)");
    }
    if pred.state_mask.contains(NodeStateFlags::DISABLED) {
        sel.push_str(":is(:disabled, .iss-disabled)");
    }

    for atom in pred.chain.as_ref() {
        match atom {
            SelectorAtom::Structural(s) => {
                sel.push_str(fmt_simple_state(*s));
            }
            SelectorAtom::SelfState(s) => {
                if *s == SimpleState::Hover {
                    sel.push_str(":is(:hover, .iss-hover)");
                } else if *s == SimpleState::Focus {
                    sel.push_str(":is(:focus, .iss-focus)");
                } else if *s == SimpleState::FocusVisible {
                    sel.push_str(":is(:focus-visible, .iss-focus-visible)");
                } else if *s == SimpleState::Active {
                    sel.push_str(":is(:active, .iss-active)");
                } else if *s == SimpleState::Disabled {
                    sel.push_str(":is(:disabled, .iss-disabled)");
                } else {
                    sel.push_str(fmt_simple_state(*s));
                }
            }
            SelectorAtom::NotState(s) => {
                let _ = write!(sel, ":not({})", fmt_simple_state(*s));
            }
            SelectorAtom::NthChild(ab) => {
                let _ = write!(sel, ":nth-child({}n+{})", ab.a, ab.b);
            }
            SelectorAtom::NthLastChild(ab) => {
                let _ = write!(sel, ":nth-last-child({}n+{})", ab.a, ab.b);
            }
            SelectorAtom::NthOfType(ab) => {
                let _ = write!(sel, ":nth-of-type({}n+{})", ab.a, ab.b);
            }
            SelectorAtom::NthLastOfType(ab) => {
                let _ = write!(sel, ":nth-last-of-type({}n+{})", ab.a, ab.b);
            }
            SelectorAtom::NotNthChild(ab) => {
                let _ = write!(sel, ":not(:nth-child({}n+{}))", ab.a, ab.b);
            }
            SelectorAtom::NotNthLastChild(ab) => {
                let _ = write!(sel, ":not(:nth-last-child({}n+{}))", ab.a, ab.b);
            }
            SelectorAtom::NotNthOfType(ab) => {
                let _ = write!(sel, ":not(:nth-of-type({}n+{}))", ab.a, ab.b);
            }
            SelectorAtom::NotNthLastOfType(ab) => {
                let _ = write!(sel, ":not(:nth-last-of-type({}n+{}))", ab.a, ab.b);
            }
            SelectorAtom::Group { state, name } => {
                let g = fmt_group_cls("group", name.as_ref().map(AsRef::as_ref));
                sel = format!(":where({g}){} {sel}", fmt_simple_state(*state));
            }
            SelectorAtom::GroupNot { state, name } => {
                let g = fmt_group_cls("group", name.as_ref().map(AsRef::as_ref));
                sel = format!(":where({g}):not({}) {sel}", fmt_simple_state(*state));
            }
            SelectorAtom::NotGroup { state, name } => {
                let g = fmt_group_cls("group", name.as_ref().map(AsRef::as_ref));
                sel = format!(":not(:where({g}){}) {sel}", fmt_simple_state(*state));
            }
            SelectorAtom::Peer { state, name } => {
                let p = fmt_group_cls("peer", name.as_ref().map(AsRef::as_ref));
                sel = format!(":where({p}){} ~ {sel}", fmt_simple_state(*state));
            }
            SelectorAtom::PeerNot { state, name } => {
                let p = fmt_group_cls("peer", name.as_ref().map(AsRef::as_ref));
                sel = format!(":where({p}):not({}) ~ {sel}", fmt_simple_state(*state));
            }
            SelectorAtom::NotPeer { state, name } => {
                let p = fmt_group_cls("peer", name.as_ref().map(AsRef::as_ref));
                sel = format!(":not(:where({p}){}) ~ {sel}", fmt_simple_state(*state));
            }
            SelectorAtom::DirectChild => {
                if let Some(inner) = sel.strip_prefix(":is(").and_then(|s| s.strip_suffix(')')) {
                    sel = format!(":is({inner} > *)");
                } else {
                    sel = format!(":is({sel} > *)");
                }
            }
            SelectorAtom::AllDescendants => {
                if let Some(inner) = sel.strip_prefix(":is(").and_then(|s| s.strip_suffix(')')) {
                    sel = format!(":is({inner} *)");
                } else {
                    sel = format!(":is({sel} *)");
                }
            }
            SelectorAtom::Pseudo(p) => {
                if *p == PseudoElement::Marker {
                    sel = format!("{sel}::marker, {sel} *::marker");
                } else if *p == PseudoElement::Selection {
                    sel = format!("{sel}::selection, {sel} *::selection");
                } else {
                    sel.push_str(fmt_pseudo(*p));
                }
            }
            SelectorAtom::Media(m) => match m {
                MediaPref::Rtl => sel.push_str(r#":where(:dir(rtl), [dir="rtl"], [dir="rtl"] *)"#),
                MediaPref::Ltr => sel.push_str(r#":where(:dir(ltr), [dir="ltr"], [dir="ltr"] *)"#),
                MediaPref::MotionReduce => {
                    wrappers.push(String::from("@media (prefers-reduced-motion: reduce)"))
                }
                MediaPref::MotionSafe => {
                    wrappers.push(String::from("@media (prefers-reduced-motion: no-preference)"))
                }
                MediaPref::ContrastMore => {
                    wrappers.push(String::from("@media (prefers-contrast: more)"))
                }
                MediaPref::ContrastLess => {
                    wrappers.push(String::from("@media (prefers-contrast: less)"))
                }
                MediaPref::ForcedColors => {
                    wrappers.push(String::from("@media (forced-colors: active)"))
                }
                MediaPref::Portrait => {
                    wrappers.push(String::from("@media (orientation: portrait)"))
                }
                MediaPref::Landscape => {
                    wrappers.push(String::from("@media (orientation: landscape)"))
                }
                MediaPref::Print => wrappers.push(String::from("@media print")),
                MediaPref::Noscript => wrappers.push(String::from("@media (scripting: none)")),
                MediaPref::Starting => wrappers.push(String::from("@starting-style")),
                MediaPref::PointerFine => wrappers.push(String::from("@media (pointer: fine)")),
                MediaPref::PointerCoarse => {
                    wrappers.push(String::from("@media (pointer: coarse)"))
                }
                MediaPref::PointerNone => wrappers.push(String::from("@media (pointer: none)")),
                MediaPref::AnyPointerFine => {
                    wrappers.push(String::from("@media (any-pointer: fine)"))
                }
                MediaPref::AnyPointerCoarse => {
                    wrappers.push(String::from("@media (any-pointer: coarse)"))
                }
                MediaPref::AnyPointerNone => {
                    wrappers.push(String::from("@media (any-pointer: none)"))
                }
            },
            SelectorAtom::ContainerMin { px_q, name } => {
                let px = f32::from(*px_q) * 0.5;
                match name {
                    Some(n) => wrappers.push(format!(
                        "@container {} (width >= {})",
                        n.as_ref(),
                        fmt_px(px)
                    )),
                    None => wrappers.push(format!("@container (width >= {})", fmt_px(px))),
                }
            }
            SelectorAtom::ContainerMax { px_q, name } => {
                let px = f32::from(u16::MAX.saturating_sub(*px_q)) * 0.5;
                match name {
                    Some(n) => wrappers.push(format!(
                        "@container {} (width < {})",
                        n.as_ref(),
                        fmt_px(px)
                    )),
                    None => wrappers.push(format!("@container (width < {})", fmt_px(px))),
                }
            }
            SelectorAtom::HasState(s) => {
                let _ = write!(sel, ":has({})", fmt_simple_state(*s));
            }
            SelectorAtom::NotHas(s) => {
                let _ = write!(sel, ":not(:has({}))", fmt_simple_state(*s));
            }
            SelectorAtom::HasArbitrary(r) => {
                let _ = write!(sel, ":has({})", r.as_ref());
            }
            SelectorAtom::InState(s) => {
                sel = format!(":where(*{}) {sel}", fmt_simple_state(*s));
            }
            SelectorAtom::NotIn(s) => {
                sel = format!(":not(:where(*{}) *) {sel}", fmt_simple_state(*s));
            }
            SelectorAtom::InArbitrary(r) => {
                sel = format!(":where({}) {sel}", r.as_ref());
            }
            SelectorAtom::GroupHas { state, name } => {
                let g = fmt_group_cls("group", name.as_ref().map(AsRef::as_ref));
                sel = format!(":where({g}):has({}) {sel}", fmt_simple_state(*state));
            }
            SelectorAtom::GroupHasArbitrary { raw, name } => {
                let g = fmt_group_cls("group", name.as_ref().map(AsRef::as_ref));
                sel = format!(":where({g}):has({}) {sel}", raw.as_ref());
            }
            SelectorAtom::PeerHas { state, name } => {
                let p = fmt_group_cls("peer", name.as_ref().map(AsRef::as_ref));
                sel = format!(":where({p}):has({}) ~ {sel}", fmt_simple_state(*state));
            }
            SelectorAtom::PeerHasArbitrary { raw, name } => {
                let p = fmt_group_cls("peer", name.as_ref().map(AsRef::as_ref));
                sel = format!(":where({p}):has({}) ~ {sel}", raw.as_ref());
            }
            SelectorAtom::NotArbitrary(r) => {
                let _ = write!(sel, ":not({})", r.as_ref());
            }
            SelectorAtom::Arbitrary(r) => {
                sel.push_str(r.as_ref());
            }
            SelectorAtom::Attr {
                kind,
                target,
                key,
                value,
                scope_name,
            } => {
                let pref = match kind {
                    AttrKind::Aria => "aria-",
                    AttrKind::Data => "data-",
                };
                let attr = match value {
                    Some(v) => format!("[{pref}{}=\"{}\"]", key.as_ref(), v.as_ref()),
                    None => format!("[{pref}{}]", key.as_ref()),
                };
                match target {
                    AttrTarget::SelfNode => sel.push_str(&attr),
                    AttrTarget::NotSelf => {
                        let _ = write!(sel, ":not({attr})");
                    }
                    AttrTarget::HasDescendant => {
                        let _ = write!(sel, ":has({attr})");
                    }
                    AttrTarget::NotHasDescendant => {
                        let _ = write!(sel, ":not(:has({attr}))");
                    }
                    AttrTarget::InAncestor => sel = format!(":where({attr}) {sel}"),
                    AttrTarget::NotInAncestor => sel = format!(":not(:where({attr}) *) {sel}"),
                    AttrTarget::Group => {
                        let g = fmt_group_cls("group", scope_name.as_ref().map(AsRef::as_ref));
                        sel = format!(":where({g}){attr} {sel}");
                    }
                    AttrTarget::NotGroup => {
                        let g = fmt_group_cls("group", scope_name.as_ref().map(AsRef::as_ref));
                        sel = format!(":where({g}):not({attr}) {sel}");
                    }
                    AttrTarget::Peer => {
                        let p = fmt_group_cls("peer", scope_name.as_ref().map(AsRef::as_ref));
                        sel = format!(":where({p}){attr} ~ {sel}");
                    }
                    AttrTarget::NotPeer => {
                        let p = fmt_group_cls("peer", scope_name.as_ref().map(AsRef::as_ref));
                        sel = format!(":where({p}):not({attr}) ~ {sel}");
                    }
                }
            }
        }
    }

    let mut rule = format!("{sel} {{ {decls} }}");
    for w in wrappers.into_iter().rev() {
        rule = format!("{w} {{ {rule} }}");
    }
    rule
}

fn fmt_group_cls(base: &str, name: Option<&str>) -> String {
    match name {
        Some(n) => format!(".{base}\\/{n}"),
        None => format!(".{base}"),
    }
}

fn fmt_simple_state(s: SimpleState) -> &'static str {
    match s {
        SimpleState::Hover => ":hover",
        SimpleState::Focus => ":focus",
        SimpleState::FocusVisible => ":focus-visible",
        SimpleState::FocusWithin => ":focus-within",
        SimpleState::Active => ":active",
        SimpleState::Visited => ":visited",
        SimpleState::Target => ":target",
        SimpleState::Disabled => ":disabled",
        SimpleState::Enabled => ":enabled",
        SimpleState::Checked => ":checked",
        SimpleState::Indeterminate => ":indeterminate",
        SimpleState::Default => ":default",
        SimpleState::Required => ":required",
        SimpleState::Valid => ":valid",
        SimpleState::Invalid => ":invalid",
        SimpleState::InRange => ":in-range",
        SimpleState::OutOfRange => ":out-of-range",
        SimpleState::PlaceholderShown => ":placeholder-shown",
        SimpleState::Autofill => ":autofill",
        SimpleState::ReadOnly => ":read-only",
        SimpleState::Open => ":is([open], :popover-open, :open)",
        SimpleState::First => ":first-child",
        SimpleState::Last => ":last-child",
        SimpleState::Only => ":only-child",
        SimpleState::Odd => ":nth-child(odd)",
        SimpleState::Even => ":nth-child(even)",
        SimpleState::FirstOfType => ":first-of-type",
        SimpleState::LastOfType => ":last-of-type",
        SimpleState::OnlyOfType => ":only-of-type",
        SimpleState::Empty => ":empty",
        SimpleState::Inert => ":is([inert], [inert] *)",
        SimpleState::Dark => ".dark",
    }
}

fn fmt_pseudo(p: PseudoElement) -> &'static str {
    match p {
        PseudoElement::Before => "::before",
        PseudoElement::After => "::after",
        PseudoElement::Placeholder => "::placeholder",
        PseudoElement::Selection => "::selection",
        PseudoElement::Marker => "::marker",
        PseudoElement::FirstLetter => "::first-letter",
        PseudoElement::FirstLine => "::first-line",
        PseudoElement::File => "::file-selector-button",
        PseudoElement::Backdrop => "::backdrop",
    }
}
