//! Comprehensive P3.2 algebraic law, Reset-Barrier Monoid, and Ladybird 3-phase compute tests.

use std::sync::Arc;

use crate::color::IssColor;
use crate::schema::{PropBitSet, PropId, PropValue};
use crate::storage::{OwnedStorage, SmallCopyCow, StaticStorage};
use crate::style::computed::{EvalEnv, InheritedEnv, TextEnv};
use crate::style::monoid::{canonicalize_intra_tw, canonicalize_rules, RawTwRule};
use crate::style::spec::{
    DirMask, IntraTier, Predicate, PredicateFlags, Rule, SelectorMarkers, StaticStyleSpec,
    StyleSpec, TokenRule, TwStyle,
};
use crate::style::{IssDirection, NodeStateFlags, PropertyOrder, ShadowPreset};
use crate::token::{TokenExpr, TokenId, TokenRef, TokenTable, TokenValue};
use crate::values::{
    AlphaMod, BgGradientSlots, BgImageDecl, BgLayerSpec, BoxShadowDecl, BoxShadowItemSpec,
    BoxShadowSlots, CalcOp, ClipBoxRef, ClipFillRule, ClipPathSpec, ClipShape, ClipShapeSpec,
    ColorExpr, FilterChainSpec, FilterDecl, FilterOp, FilterSlots, GradientKind, GradientSpec,
    GradientStopSpec, LengthExpr, LetterSpacingExpr, LinearDirection, MaskImageDecl, MaskLayerSpec, PaintImageSpec, ResolvedLength, ResolvedSize, SizeExpr,
    TransformDecl, TransformOp, TransformOpSpec, TransformSlots, ViaSlot,
};
use crate::{
    BgAttachment, BgBlendMode, BgClip, BgOrigin, BgRepeat, BgSize, GradientDirection,
    GradientInterp, MaskClip, MaskComposite, MaskMode, MaskOrigin, MaskRepeat,
};

// ============================================================================
// Helpers
// ============================================================================

fn spec_from_rules(rules: Vec<Rule<OwnedStorage>>) -> StyleSpec {
    StyleSpec::from(canonicalize_rules(&rules, &[], SelectorMarkers::empty()))
}

fn spec_from_rule(rule: Rule<OwnedStorage>) -> StyleSpec {
    spec_from_rules(vec![rule])
}

fn spec_padding_all(px: f32) -> StyleSpec {
    spec_from_rules(vec![
        Rule::base(PropValue::PaddingTop(LengthExpr::Px(px))),
        Rule::base(PropValue::PaddingRight(LengthExpr::Px(px))),
        Rule::base(PropValue::PaddingBottom(LengthExpr::Px(px))),
        Rule::base(PropValue::PaddingLeft(LengthExpr::Px(px))),
    ])
}

fn spec_padding_x(px: f32) -> StyleSpec {
    spec_from_rules(vec![
        Rule::base(PropValue::PaddingLeft(LengthExpr::Px(px))),
        Rule::base(PropValue::PaddingRight(LengthExpr::Px(px))),
    ])
}

fn assert_monoid_laws_triple(a: &StyleSpec, b: &StyleSpec, c: &StyleSpec, label: &str) {
    // Identity: EMPTY.with(x) == x == x.with(EMPTY)
    assert_eq!(StyleSpec::EMPTY.with(a), *a, "{label}: left identity");
    assert_eq!(a.with(&StyleSpec::EMPTY), *a, "{label}: right identity");

    // Idempotency: x.with(x) == x
    assert_eq!(a.with(a), *a, "{label}: idempotency (a)");
    assert_eq!(b.with(b), *b, "{label}: idempotency (b)");
    assert_eq!(c.with(c), *c, "{label}: idempotency (c)");

    // Associativity: (a.with(b)).with(c) == a.with(b.with(c))
    let lhs = a.with(b).with(c);
    let rhs = a.with(b.with(c));
    assert_eq!(lhs, rhs, "{label}: associativity failed");
}

// ============================================================================
// 1. Compile-Time `.rodata` Const Promotion & Size Invariants (Zero E0716!)
// ============================================================================

const CONST_CLIP_POLY: ClipShapeSpec<StaticStorage> = ClipShapeSpec::Polygon {
    fill_rule: ClipFillRule::NonZero,
    points: &[
        (LengthExpr::Px(0.0), LengthExpr::Px(0.0)),
        (LengthExpr::Percent(68.0), LengthExpr::Px(0.0)),
        (LengthExpr::Percent(46.0), LengthExpr::Percent(100.0)),
        (LengthExpr::Px(0.0), LengthExpr::Percent(100.0)),
    ],
    ref_box: ClipBoxRef::BorderBox,
};

const CONST_CARD_SPEC: StaticStyleSpec = StaticStyleSpec {
    rules: &[
        Rule {
            predicate: Predicate::BASE,
            dir: DirMask::Both,
            prop: PropId::BackdropFilter,
            tier: IntraTier::Normal,
            order: PropertyOrder::BACKDROP_FILTER,
            value: PropValue::BackdropFilter(FilterDecl::Explicit(
                FilterChainSpec::<StaticStorage>::Concrete(&[
                    FilterOp::Invert(0.9),
                    FilterOp::Sepia(0.85),
                    FilterOp::HueRotateDeg(150.0),
                    FilterOp::Blur(4.0),
                ]),
            )),
        },
        Rule {
            predicate: Predicate::BASE,
            dir: DirMask::Both,
            prop: PropId::ClipPath,
            tier: IntraTier::Normal,
            order: PropertyOrder(0),
            value: PropValue::ClipPath(ClipPathSpec(&CONST_CLIP_POLY)),
        },
        Rule {
            predicate: Predicate::BASE,
            dir: DirMask::Both,
            prop: PropId::Width,
            tier: IntraTier::Normal,
            order: PropertyOrder::SIZE_AXIS,
            value: PropValue::Width(SizeExpr::Length(LengthExpr::<StaticStorage>::Calc(&[
                CalcOp::Percent(100.0),
                CalcOp::Token(TokenRef::new("--side-w")),
                CalcOp::Sub,
            ]))),
        },
    ],
    tokens: &[TokenRule {
        predicate: Predicate::BASE,
        dir: DirMask::Both,
        token: TokenRef::new("--side-w"),
        tier: IntraTier::Normal,
        value: TokenExpr::Length(LengthExpr::Px(216.0)),
    }],
    markers: SelectorMarkers::EMPTY,
    present_mask: PropBitSet::EMPTY
        .with(PropId::BackdropFilter)
        .with(PropId::ClipPath)
        .with(PropId::Width),
    predicate_flags: PredicateFlags::NONE,
};

const CONST_CARD: TwStyle = TwStyle(&CONST_CARD_SPEC);

#[test]
fn static_tw_style_const_promotion_and_zero_alloc_borrow() {
    assert!(!core::mem::needs_drop::<StaticStyleSpec>());
    assert!(!core::mem::needs_drop::<TwStyle>());
    assert_eq!(core::mem::size_of::<TwStyle>(), core::mem::size_of::<usize>());
    #[cfg(target_pointer_width = "64")]
    assert_eq!(core::mem::size_of::<TwStyle>(), 8);

    // Static and Owned representations compare equal on identical canonical content.
    let static_spec = CONST_CARD.as_style_spec();
    let owned_spec = StyleSpec::from(CONST_CARD.spec().to_owned_spec());
    assert_eq!(static_spec, owned_spec);

    // Computing `.rodata` TwStyle borrows `FilterChainSpec::Concrete` into `SmallCopyCow::Static` (0 alloc!).
    let computed = CONST_CARD.compute(&InheritedEnv::default(), &EvalEnv::default());
    let effects = computed.effects.as_ref().expect("effects allocated");
    assert!(matches!(effects.backdrop_filters, SmallCopyCow::Static(_)));
    assert_eq!(effects.backdrop_filters.as_slice().len(), 4);
    assert!(matches!(effects.clip_path, ClipShape::Polygon { .. }));
    assert_eq!(
        computed.layout.width,
        ResolvedSize::Length(ResolvedLength::Linear {
            pct: 100.0,
            px: -216.0
        })
    );
    if let ResolvedSize::Length(ref len) = computed.layout.width {
        assert!((len.resolve_px(1000.0) - 784.0).abs() < 1e-4);
    }
}

// ============================================================================
// 2. Exhaustive Algebraic Monoid Laws Across All 6 Slot Families
// ============================================================================

#[test]
fn monoid_laws_atomic_and_four_edge_box_with_logical_dir_coalescing() {
    // Family 1 (Atomic scalars) & Family 2 (4-edge box with Ltr/Rtl/Both splitting & coalescing)
    let a = spec_from_rules(vec![
        Rule::base(PropValue::BackgroundColor(ColorExpr::Solid(IssColor::hex(0x111111)))),
        Rule::base(PropValue::PaddingLeft(LengthExpr::Px(16.0))),
        Rule::base(PropValue::PaddingRight(LengthExpr::Px(16.0))),
    ]);
    let b = spec_from_rules(vec![
        Rule {
            predicate: Predicate::base(),
            dir: DirMask::Ltr,
            prop: PropId::PaddingLeft,
            tier: IntraTier::Normal,
            order: PropertyOrder::PADDING_SIDE,
            value: PropValue::PaddingLeft(LengthExpr::Px(8.0)),
        },
        Rule {
            predicate: Predicate::base(),
            dir: DirMask::Rtl,
            prop: PropId::PaddingRight,
            tier: IntraTier::Normal,
            order: PropertyOrder::PADDING_SIDE,
            value: PropValue::PaddingRight(LengthExpr::Px(8.0)),
        },
    ]);
    let c = spec_from_rules(vec![
        Rule {
            predicate: Predicate::base(),
            dir: DirMask::Ltr,
            prop: PropId::PaddingLeft,
            tier: IntraTier::Normal,
            order: PropertyOrder::PADDING_SIDE,
            value: PropValue::PaddingLeft(LengthExpr::Px(16.0)),
        },
        Rule::base(PropValue::BackgroundColor(ColorExpr::Solid(IssColor::hex(0x222222)))),
    ]);

    assert_monoid_laws_triple(&a, &b, &c, "atomic+4-edge-box");

    // Verify canonical coalescing: `a.with(b)` splits PaddingLeft into Ltr=8, Rtl=16;
    // then `.with(c)` sets Ltr=16, which equals Rtl=16 and MUST coalesce back to DirMask::Both!
    let merged = a.with(&b).with(&c).to_owned_spec();
    let pl_rules: Vec<_> = merged
        .rules
        .iter()
        .filter(|r| r.prop == PropId::PaddingLeft)
        .collect();
    assert_eq!(pl_rules.len(), 1);
    assert_eq!(pl_rules[0].dir, DirMask::Both);
    assert_eq!(pl_rules[0].value, PropValue::PaddingLeft(LengthExpr::Px(16.0)));

    // Verify LTR vs RTL evaluation of `a.with(b)` (ps-2 over px-4):
    let ab = a.with(&b);
    let ltr = ab.compute(&InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(ltr.layout.padding.left, ResolvedLength::Px(8.0));
    assert_eq!(ltr.layout.padding.right, ResolvedLength::Px(16.0));

    let mut rtl_text = TextEnv::TAILWIND_PREFLIGHT;
    rtl_text.direction = IssDirection::Rtl;
    let rtl_parent = InheritedEnv {
        text: Arc::new(rtl_text),
        ..InheritedEnv::default()
    };
    let rtl = ab.compute(&rtl_parent, &EvalEnv::default());
    assert_eq!(rtl.layout.padding.left, ResolvedLength::Px(16.0));
    assert_eq!(rtl.layout.padding.right, ResolvedLength::Px(8.0));
}

#[test]
fn monoid_laws_exhaustive_27_cases_filter_and_backdrop_chains() {
    let explicit_1 = spec_from_rule(Rule::base(PropValue::Filter(FilterDecl::Explicit(
        FilterChainSpec::Concrete(Arc::from([FilterOp::Invert(0.9), FilterOp::Blur(4.0)])),
    ))));
    let explicit_none = spec_from_rule(Rule::base(PropValue::Filter(FilterDecl::Explicit(
        FilterChainSpec::Concrete(Arc::from([])),
    ))));
    let mut s1 = FilterSlots::empty();
    s1.blur = Some(LengthExpr::Px(4.0));
    let slots_false_1 = spec_from_rule(Rule::base(PropValue::Filter(FilterDecl::Slots {
        slots: Arc::new(s1),
        resets_prior: false,
    })));
    let mut s2 = FilterSlots::empty();
    s2.brightness = Some(1.25);
    let slots_false_2 = spec_from_rule(Rule::base(PropValue::Filter(FilterDecl::Slots {
        slots: Arc::new(s2),
        resets_prior: false,
    })));
    let mut s3 = FilterSlots::empty();
    s3.contrast = Some(1.5);
    let slots_true = spec_from_rule(Rule::base(PropValue::Filter(FilterDecl::Slots {
        slots: Arc::new(s3),
        resets_prior: true,
    })));

    let pool = [&explicit_1, &slots_false_1, &slots_true];
    for (i, a) in pool.iter().enumerate() {
        for (j, b) in pool.iter().enumerate() {
            for (k, c) in pool.iter().enumerate() {
                assert_monoid_laws_triple(a, b, c, &format!("filter[{i},{j},{k}]"));
            }
        }
    }

    // Congruence & `resets_prior` distinction:
    // `blur-sm` (resets_prior=false) MUST NOT compare equal to `[filter:none].with(blur-sm)` (resets_prior=true),
    // because left-composing `brightness-125` produces different results!
    let reset_then_blur = explicit_none.with(&slots_false_1);
    assert_ne!(slots_false_1, reset_then_blur);
    assert_ne!(
        slots_false_2.with(&slots_false_1),
        slots_false_2.with(&reset_then_blur)
    );
    // Whereas composing `brightness-125.with(blur-sm)` preserves both slots in canonical TW order.
    let combined = slots_false_2.with(&slots_false_1);
    let computed = combined.compute(&InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(
        computed.effects.as_ref().unwrap().filters.as_slice(),
        &[FilterOp::Blur(4.0), FilterOp::Brightness(1.25)]
    );

    // Same Reset-Barrier laws on BackdropFilter!
    let bd_exp = spec_from_rule(Rule::base(PropValue::BackdropFilter(FilterDecl::Explicit(
        FilterChainSpec::Concrete(Arc::from([FilterOp::Sepia(0.85)])),
    ))));
    let mut bds = FilterSlots::empty();
    bds.blur = Some(LengthExpr::Px(12.0));
    let bd_slots = spec_from_rule(Rule::base(PropValue::BackdropFilter(FilterDecl::Slots {
        slots: Arc::new(bds),
        resets_prior: false,
    })));
    let mut bds2 = FilterSlots::empty();
    bds2.saturate = Some(1.8);
    let bd_slots_true = spec_from_rule(Rule::base(PropValue::BackdropFilter(FilterDecl::Slots {
        slots: Arc::new(bds2),
        resets_prior: true,
    })));
    assert_monoid_laws_triple(&bd_exp, &bd_slots, &bd_slots_true, "backdrop-filter");
}

#[test]
fn monoid_laws_transform_channels_reset_barrier() {
    let none = spec_from_rule(Rule::base(PropValue::Transform(TransformDecl::None)));
    let explicit = spec_from_rule(Rule::base(PropValue::Transform(TransformDecl::Explicit(
        Arc::from([TransformOpSpec::Scale3d(1.2, 1.2, 1.0)]),
    ))));
    let mut tx = TransformSlots::empty();
    tx.translate_x = Some(LengthExpr::Px(16.0));
    let slot_tx = spec_from_rule(Rule::base(PropValue::Transform(TransformDecl::Slots {
        slots: Arc::new(tx),
        resets_prior: false,
    })));
    let mut ry = TransformSlots::empty();
    ry.rotate_z_deg = Some(45.0);
    let slot_ry = spec_from_rule(Rule::base(PropValue::Transform(TransformDecl::Slots {
        slots: Arc::new(ry),
        resets_prior: false,
    })));
    let mut sz = TransformSlots::empty();
    sz.scale_x = Some(1.5);
    let slot_reset = spec_from_rule(Rule::base(PropValue::Transform(TransformDecl::Slots {
        slots: Arc::new(sz),
        resets_prior: true,
    })));

    let pool = [&none, &explicit, &slot_tx, &slot_ry, &slot_reset];
    for (i, a) in pool.iter().enumerate() {
        for (j, b) in pool.iter().enumerate() {
            for (k, c) in pool.iter().enumerate() {
                assert_monoid_laws_triple(a, b, c, &format!("transform[{i},{j},{k}]"));
            }
        }
    }

    // Channel overlay preserves independent translate-x + rotate-z channels!
    let combined = slot_tx.with(&slot_ry);
    let computed = combined.compute(&InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(
        computed.effects.as_ref().unwrap().transforms.as_slice(),
        &[
            TransformOp::Translate3d(16.0, 0.0, 0.0),
            TransformOp::Rotate3d(0.0, 0.0, 1.0, 45.0),
        ]
    );
}

#[test]
fn monoid_laws_backgrounds_masks_and_shadows_reset_barrier() {
    // 5a. Backgrounds (`bg-linear-to-r`, `from-red`, `via-amber`, `via-none`, `to-blue`, `bg-[...]`)
    let bg_explicit = spec_from_rule(Rule::base(PropValue::BackgroundImage(
        BgImageDecl::explicit(Arc::from([BgLayerSpec {
            source: PaintImageSpec::Gradient(GradientSpec {
                kind: GradientKind::Linear {
                    direction: LinearDirection::AngleDeg(135.0),
                },
                repeating: false,
                interp: GradientInterp::Oklab,
                stops: Arc::from([
                    GradientStopSpec {
                        color: ColorExpr::Solid(IssColor::hex(0x111827)),
                        position: None,
                        position_end: None,
                        hint: None,
                    },
                    GradientStopSpec {
                        color: ColorExpr::Solid(IssColor::hex(0x1e293b)),
                        position: None,
                        position_end: None,
                        hint: None,
                    },
                ]),
            }),
            size: BgSize::Auto,
            position: (LengthExpr::Px(0.0), LengthExpr::Px(0.0)),
            repeat: BgRepeat::Repeat,
            origin: BgOrigin::Padding,
            clip: BgClip::Border,
            attachment: BgAttachment::Scroll,
            blend: BgBlendMode::Normal,
        }])),
    )));

    let mut g1 = BgGradientSlots::empty();
    g1.kind = Some(GradientKind::Linear {
        direction: LinearDirection::SideOrCorner(GradientDirection::ToR),
    });
    g1.from = Some(GradientStopSpec {
        color: ColorExpr::Solid(IssColor::hex(0xef4444)),
        position: None,
        position_end: None,
        hint: None,
    });
    g1.via = ViaSlot::Set(GradientStopSpec {
        color: ColorExpr::Solid(IssColor::hex(0xf59e0b)),
        position: None,
        position_end: None,
        hint: None,
    });
    let bg_slot_1 = spec_from_rule(Rule::base(PropValue::BackgroundImage(BgImageDecl::slots(
        g1, false,
    ))));

    let mut g2 = BgGradientSlots::empty();
    g2.via = ViaSlot::Cleared; // via-none!
    g2.to = Some(GradientStopSpec {
        color: ColorExpr::Solid(IssColor::hex(0x3b82f6)),
        position: None,
        position_end: None,
        hint: None,
    });
    let bg_slot_2 = spec_from_rule(Rule::base(PropValue::BackgroundImage(BgImageDecl::slots(
        g2, false,
    ))));

    let bg_none = spec_from_rule(Rule::base(PropValue::BackgroundImage(BgImageDecl::none())));

    for (i, a) in [&bg_none, &bg_explicit, &bg_slot_1, &bg_slot_2]
        .iter()
        .enumerate()
    {
        for (j, b) in [&bg_none, &bg_explicit, &bg_slot_1, &bg_slot_2]
            .iter()
            .enumerate()
        {
            for (k, c) in [&bg_none, &bg_explicit, &bg_slot_1, &bg_slot_2]
                .iter()
                .enumerate()
            {
                assert_monoid_laws_triple(a, b, c, &format!("bg[{i},{j},{k}]"));
            }
        }
    }

    // Verify `via-none` clears `via` algebraically -> computed gradient has 2 stops (from + to)!
    let bg_cleared = bg_slot_1.with(&bg_slot_2);
    let computed_bg = bg_cleared.compute(&InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(computed_bg.surface.background_layers.len(), 1);
    if let crate::values::PaintImage::Gradient(ref grad) =
        computed_bg.surface.background_layers.get(0).unwrap().source
    {
        assert_eq!(grad.stops.len(), 2);
        assert_eq!(grad.stops.as_slice()[0].color, IssColor::hex(0xef4444));
        assert_eq!(grad.stops.as_slice()[1].color, IssColor::hex(0x3b82f6));
    } else {
        panic!("expected gradient layer");
    }

    // 5b. Masks
    let mask_explicit = spec_from_rule(Rule::base(PropValue::MaskImage(MaskImageDecl::explicit(
        Arc::from([MaskLayerSpec {
            source: PaintImageSpec::Gradient(GradientSpec {
                kind: GradientKind::Linear {
                    direction: LinearDirection::AngleDeg(180.0),
                },
                repeating: false,
                interp: GradientInterp::Srgb,
                stops: Arc::from([
                    GradientStopSpec {
                        color: ColorExpr::Solid(IssColor::TRANSPARENT),
                        position: None,
                        position_end: None,
                        hint: None,
                    },
                    GradientStopSpec {
                        color: ColorExpr::Solid(IssColor::BLACK),
                        position: Some(LengthExpr::Percent(10.0)),
                        position_end: None,
                        hint: None,
                    },
                    GradientStopSpec {
                        color: ColorExpr::Solid(IssColor::BLACK),
                        position: Some(LengthExpr::Percent(90.0)),
                        position_end: None,
                        hint: None,
                    },
                    GradientStopSpec {
                        color: ColorExpr::Solid(IssColor::TRANSPARENT),
                        position: None,
                        position_end: None,
                        hint: None,
                    },
                ]),
            }),
            mode: MaskMode::Alpha,
            composite: MaskComposite::Add,
            size: BgSize::Auto,
            position: (LengthExpr::Px(0.0), LengthExpr::Px(0.0)),
            repeat: MaskRepeat::NoRepeat,
            origin: MaskOrigin::Border,
            clip: MaskClip::Border,
        }]),
    ))));
    let mut mm = crate::values::MaskModifiers::empty();
    mm.mode = Some(MaskMode::Luminance);
    let mask_slots = spec_from_rule(Rule::base(PropValue::MaskImage(MaskImageDecl::modifiers(
        mm,
    ))));
    let mask_none = spec_from_rule(Rule::base(PropValue::MaskImage(MaskImageDecl::none())));
    assert_monoid_laws_triple(&mask_explicit, &mask_slots, &mask_none, "mask");

    // 5c. Box Shadows
    let sh_explicit = spec_from_rule(Rule::base(PropValue::BoxShadow(BoxShadowDecl::Explicit(
        Arc::from([BoxShadowItemSpec {
            inset: false,
            offset_x: LengthExpr::Px(0.0),
            offset_y: LengthExpr::Px(4.0),
            blur: LengthExpr::Px(12.0),
            spread: LengthExpr::Px(0.0),
            color: ColorExpr::Solid(IssColor::rgba(0, 0, 0, 64)),
        }]),
    ))));
    let mut sh1 = BoxShadowSlots::empty();
    sh1.outer_preset = Some(ShadowPreset::Md);
    let sh_slot_1 = spec_from_rule(Rule::base(PropValue::BoxShadow(BoxShadowDecl::Slots {
        slots: Arc::new(sh1),
        resets_prior: false,
    })));
    let mut sh2 = BoxShadowSlots::empty();
    sh2.outer_color = Some(ColorExpr::Solid(IssColor::hex(0xef4444)));
    sh2.outer_alpha = Some(0.5);
    let sh_slot_2 = spec_from_rule(Rule::base(PropValue::BoxShadow(BoxShadowDecl::Slots {
        slots: Arc::new(sh2),
        resets_prior: false,
    })));
    assert_monoid_laws_triple(&sh_explicit, &sh_slot_1, &sh_slot_2, "box-shadow");

    let sh_merged = sh_slot_1.with(&sh_slot_2);
    let sh_computed = sh_merged.compute(&InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(sh_computed.surface.box_shadows.len(), 2); // shadow-md has 2 Tailwind v4 layers
    assert_eq!(
        sh_computed.surface.box_shadows.as_slice()[0].color,
        IssColor::hex(0xef4444).with_opacity(0.5)
    );
}

#[test]
fn monoid_laws_custom_token_bindings() {
    let t_a = StyleSpec::from(canonicalize_rules(
        &[],
        &[TokenRule {
            predicate: Predicate::base(),
            dir: DirMask::Both,
            token: TokenRef::from_owned_name("--side-w"),
            tier: IntraTier::Normal,
            value: TokenExpr::Length(LengthExpr::Px(216.0)),
        }],
        SelectorMarkers::empty(),
    ));
    let t_b = StyleSpec::from(canonicalize_rules(
        &[],
        &[TokenRule {
            predicate: Predicate::base(),
            dir: DirMask::Ltr,
            token: TokenRef::from_owned_name("--side-w"),
            tier: IntraTier::Normal,
            value: TokenExpr::Length(LengthExpr::Px(240.0)),
        }],
        SelectorMarkers::empty(),
    ));
    let t_c = StyleSpec::from(canonicalize_rules(
        &[],
        &[TokenRule {
            predicate: Predicate::base().with_vp_min_px(768.0),
            dir: DirMask::Both,
            token: TokenRef::from_owned_name("--side-w"),
            tier: IntraTier::Normal,
            value: TokenExpr::Length(LengthExpr::Px(280.0)),
        }],
        SelectorMarkers::empty(),
    ));

    assert_monoid_laws_triple(&t_a, &t_b, &t_c, "custom-tokens");
}

// ============================================================================
// 3. Congruence, Intra-tw! PropertyOrder vs Cross-Style `.with()`, `with_override`
// ============================================================================

#[test]
fn congruence_and_px4_p6_intra_vs_cross_style_semantics() {
    // Intra-string `tw!("px-4 p-6")`:
    // `px-4` has PropertyOrder::PADDING_AXIS (101) > `p-6` PropertyOrder::PADDING_ALL (100),
    // so horizontal padding stays 16px while vertical becomes 24px -> [24, 16, 24, 16].
    let intra_px4_p6 = StyleSpec::from(canonicalize_intra_tw(
        vec![
            RawTwRule::base(
                PropValue::PaddingLeft(LengthExpr::Px(16.0)),
                PropertyOrder::PADDING_AXIS,
            ),
            RawTwRule::base(
                PropValue::PaddingRight(LengthExpr::Px(16.0)),
                PropertyOrder::PADDING_AXIS,
            ),
            RawTwRule::base(
                PropValue::PaddingTop(LengthExpr::Px(24.0)),
                PropertyOrder::PADDING_ALL,
            ),
            RawTwRule::base(
                PropValue::PaddingRight(LengthExpr::Px(24.0)),
                PropertyOrder::PADDING_ALL,
            ),
            RawTwRule::base(
                PropValue::PaddingBottom(LengthExpr::Px(24.0)),
                PropertyOrder::PADDING_ALL,
            ),
            RawTwRule::base(
                PropValue::PaddingLeft(LengthExpr::Px(24.0)),
                PropertyOrder::PADDING_ALL,
            ),
        ],
        vec![],
        SelectorMarkers::empty(),
    ));

    let px4 = spec_padding_x(16.0);
    let p6 = spec_padding_all(24.0);

    // Intra-string `tw!("px-4 p-6")` equals `p6.with(px4)`!
    let p6_then_px4 = p6.with(&px4);
    assert_eq!(intra_px4_p6, p6_then_px4);

    // Congruence: since `intra_px4_p6 == p6_then_px4`, composing with any `z` on left or right
    // MUST yield identical specs!
    let z = spec_from_rule(Rule::base(PropValue::PaddingTop(LengthExpr::Px(8.0))));
    assert_eq!(intra_px4_p6.with(&z), p6_then_px4.with(&z));
    assert_eq!(z.with(&intra_px4_p6), z.with(&p6_then_px4));

    let computed_intra = intra_px4_p6.compute(&InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(computed_intra.layout.padding.top, ResolvedLength::Px(24.0));
    assert_eq!(computed_intra.layout.padding.right, ResolvedLength::Px(16.0));
    assert_eq!(computed_intra.layout.padding.bottom, ResolvedLength::Px(24.0));
    assert_eq!(computed_intra.layout.padding.left, ResolvedLength::Px(16.0));

    // Cross-style right-biased monoid `tw!("px-4").with(tw!("p-6"))`:
    // Caller's `p-6` overrides component's `px-4` on all 4 sides -> [24, 24, 24, 24]!
    let cross_px4_with_p6 = px4.with(&p6);
    assert_eq!(cross_px4_with_p6, p6);
    let computed_cross = cross_px4_with_p6.compute(&InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(computed_cross.layout.padding.top, ResolvedLength::Px(24.0));
    assert_eq!(computed_cross.layout.padding.right, ResolvedLength::Px(24.0));
    assert_eq!(computed_cross.layout.padding.bottom, ResolvedLength::Px(24.0));
    assert_eq!(computed_cross.layout.padding.left, ResolvedLength::Px(24.0));

    // Opt-in `concat_tw_cascade` on same-order canonical specs resolves deterministically.
    assert_eq!(px4.concat_tw_cascade(&p6), p6);
}

#[test]
fn with_override_strips_colliding_base_breakpoints() {
    // base = "p-4 md:p-8"
    let md = Predicate::base().with_vp_min_px(768.0);
    let base = spec_from_rules(vec![
        Rule::base(PropValue::PaddingTop(LengthExpr::Px(16.0))),
        Rule::base(PropValue::PaddingRight(LengthExpr::Px(16.0))),
        Rule::base(PropValue::PaddingBottom(LengthExpr::Px(16.0))),
        Rule::base(PropValue::PaddingLeft(LengthExpr::Px(16.0))),
        Rule {
            predicate: md.clone(),
            dir: DirMask::Both,
            prop: PropId::PaddingTop,
            tier: IntraTier::Normal,
            order: PropertyOrder::PADDING_ALL,
            value: PropValue::PaddingTop(LengthExpr::Px(32.0)),
        },
        Rule {
            predicate: md.clone(),
            dir: DirMask::Both,
            prop: PropId::PaddingRight,
            tier: IntraTier::Normal,
            order: PropertyOrder::PADDING_ALL,
            value: PropValue::PaddingRight(LengthExpr::Px(32.0)),
        },
        Rule {
            predicate: md.clone(),
            dir: DirMask::Both,
            prop: PropId::PaddingBottom,
            tier: IntraTier::Normal,
            order: PropertyOrder::PADDING_ALL,
            value: PropValue::PaddingBottom(LengthExpr::Px(32.0)),
        },
        Rule {
            predicate: md,
            dir: DirMask::Both,
            prop: PropId::PaddingLeft,
            tier: IntraTier::Normal,
            order: PropertyOrder::PADDING_ALL,
            value: PropValue::PaddingLeft(LengthExpr::Px(32.0)),
        },
    ]);
    let caller = spec_padding_all(8.0); // "p-2"

    let mobile = EvalEnv::default().with_viewport(375.0, 812.0);
    let desktop = EvalEnv::default().with_viewport(1024.0, 768.0);
    let root = InheritedEnv::default();

    // `.with()` preserves `md:p-8` at desktop while overriding base to `8px`:
    let composed = base.with(&caller);
    assert_eq!(
        composed.compute(&root, &mobile).layout.padding.top,
        ResolvedLength::Px(8.0)
    );
    assert_eq!(
        composed.compute(&root, &desktop).layout.padding.top,
        ResolvedLength::Px(32.0)
    );

    // `.with_override()` strips `md:p-8` without `!important` wars -> `8px` at BOTH viewports:
    let overridden = base.with_override(&caller);
    assert_eq!(
        overridden.compute(&root, &mobile).layout.padding.top,
        ResolvedLength::Px(8.0)
    );
    assert_eq!(
        overridden.compute(&root, &desktop).layout.padding.top,
        ResolvedLength::Px(8.0)
    );
}

// ============================================================================
// 4. Variant Specificity (`hover:md:bg-(--brand)/80`) & Typed Token Calc
// ============================================================================

#[test]
fn variant_specificity_hover_md_bg_brand_alpha() {
    let brand = IssColor::hex(0x7c3aed);
    let slate = IssColor::hex(0x0f172a);
    let blue = IssColor::hex(0x3b82f6);
    let red = IssColor::hex(0xef4444);

    let tokens = TokenTable::from_named_entries([("--brand", TokenValue::Color(brand))]);
    let root = InheritedEnv::root(tokens);

    let md = Predicate::base().with_vp_min_px(768.0);
    let hover = Predicate::base().with_state(NodeStateFlags::HOVER);
    let hover_md = Predicate::base()
        .with_vp_min_px(768.0)
        .with_state(NodeStateFlags::HOVER);

    let spec = spec_from_rules(vec![
        Rule::base(PropValue::BackgroundColor(ColorExpr::Solid(slate))),
        Rule {
            predicate: md,
            dir: DirMask::Both,
            prop: PropId::BackgroundColor,
            tier: IntraTier::Normal,
            order: PropertyOrder::BG_COLOR,
            value: PropValue::BackgroundColor(ColorExpr::Solid(blue)),
        },
        Rule {
            predicate: hover,
            dir: DirMask::Both,
            prop: PropId::BackgroundColor,
            tier: IntraTier::Normal,
            order: PropertyOrder::BG_COLOR,
            value: PropValue::BackgroundColor(ColorExpr::Solid(red)),
        },
        Rule {
            predicate: hover_md,
            dir: DirMask::Both,
            prop: PropId::BackgroundColor,
            tier: IntraTier::Normal,
            order: PropertyOrder::BG_COLOR,
            value: PropValue::BackgroundColor(ColorExpr::Token {
                token: TokenRef::from_owned_name("--brand"),
                alpha: Some(AlphaMod::Fixed(0.8)),
                fallback: None,
            }),
        },
    ]);

    let mobile = EvalEnv::default().with_viewport(375.0, 812.0);
    let desktop = EvalEnv::default().with_viewport(1024.0, 768.0);
    let mobile_hover = mobile.clone().with_states(NodeStateFlags::HOVER);
    let desktop_hover = desktop.clone().with_states(NodeStateFlags::HOVER);

    assert_eq!(
        spec.compute(&root, &mobile).surface.background_color,
        Some(slate)
    );
    assert_eq!(
        spec.compute(&root, &desktop).surface.background_color,
        Some(blue)
    );
    assert_eq!(
        spec.compute(&root, &mobile_hover).surface.background_color,
        Some(red)
    );
    assert_eq!(
        spec.compute(&root, &desktop_hover).surface.background_color,
        Some(brand.with_opacity(0.8))
    );
}

#[test]
fn typed_custom_token_calc_and_responsive_token_override() {
    // `[--side-w:216px] md:[--side-w:280px] w-[calc(100%-var(--side-w))]`
    let spec = StyleSpec::from(canonicalize_rules(
        &[Rule::base(PropValue::Width(SizeExpr::Length(
            LengthExpr::Calc(Arc::from([
                CalcOp::Percent(100.0),
                CalcOp::Token(TokenRef::from_owned_name("--side-w")),
                CalcOp::Sub,
            ])),
        )))],
        &[
            TokenRule {
                predicate: Predicate::base(),
                dir: DirMask::Both,
                token: TokenRef::from_owned_name("--side-w"),
                tier: IntraTier::Normal,
                value: TokenExpr::Length(LengthExpr::Px(216.0)),
            },
            TokenRule {
                predicate: Predicate::base().with_vp_min_px(768.0),
                dir: DirMask::Both,
                token: TokenRef::from_owned_name("--side-w"),
                tier: IntraTier::Normal,
                value: TokenExpr::Length(LengthExpr::Px(280.0)),
            },
        ],
        SelectorMarkers::empty(),
    ));

    let root = InheritedEnv::default();
    let mobile = EvalEnv::default().with_viewport(640.0, 800.0);
    let desktop = EvalEnv::default().with_viewport(1024.0, 800.0);

    let c_mobile = spec.compute(&root, &mobile);
    assert_eq!(
        c_mobile.layout.width,
        ResolvedSize::Length(ResolvedLength::Linear {
            pct: 100.0,
            px: -216.0
        })
    );
    if let ResolvedSize::Length(ref len) = c_mobile.layout.width {
        assert!((len.resolve_px(1000.0) - 784.0).abs() < 1e-4);
    }

    let c_desktop = spec.compute(&root, &desktop);
    assert_eq!(
        c_desktop.layout.width,
        ResolvedSize::Length(ResolvedLength::Linear {
            pct: 100.0,
            px: -280.0
        })
    );
    if let ResolvedSize::Length(ref len) = c_desktop.layout.width {
        assert!((len.resolve_px(1000.0) - 720.0).abs() < 1e-4);
    }

    // Child inherits `--side-w` with O(1) `Arc::ptr_eq` sharing when child defines no tokens!
    let child_env = c_desktop.child_inherited_env();
    let child_spec = spec_from_rule(Rule::base(PropValue::PaddingLeft(LengthExpr::Token {
        token: TokenRef::from_owned_name("--side-w"),
        fallback_px: Some(0.0),
    })));
    let child_computed = child_spec.compute(&child_env, &desktop);
    assert!(Arc::ptr_eq(&child_computed.tokens, &c_desktop.tokens));
    assert_eq!(child_computed.layout.padding.left, ResolvedLength::Px(280.0));
}

// ============================================================================
// 5. Ladybird 3-Phase Compute, Structural Sharing & Alias Cycle Detection
// ============================================================================

#[test]
fn three_phase_compute_structural_sharing_and_phase_one_propagation() {
    let root = InheritedEnv::default();
    let env = EvalEnv::default();

    // Pure layout box: shares parent `Arc<TextEnv>` and `Arc<TokenTable>` with 0 allocs;
    // `effects`, `text.reset`, and `animation` stay `None`!
    let plain_box = spec_padding_all(12.0);
    let computed_plain = plain_box.compute(&root, &env);
    assert!(Arc::ptr_eq(&computed_plain.text.env, &root.text));
    assert!(Arc::ptr_eq(&computed_plain.tokens, &root.tokens));
    assert!(computed_plain.effects.is_none());
    assert!(computed_plain.text.reset.is_none());
    assert!(computed_plain.animation.is_none());

    // Toggling cursor does NOT reallocate `Arc<TextEnv>`!
    let cursor_box = spec_from_rule(Rule::base(PropValue::Cursor(
        crate::values::CursorSpec::Keyword(crate::Cursor::Pointer),
    )));
    let computed_cursor = cursor_box.compute(&root, &env);
    assert!(Arc::ptr_eq(&computed_cursor.text.env, &root.text));
    assert_eq!(computed_cursor.interaction.inherited.cursor, crate::Cursor::Pointer);

    // Phase 1 `font-size: 20px` + `color: #ff2244` feeds Phase 2 `em`, `currentColor`, and `divide-current`!
    let accent = IssColor::hex(0xff2244);
    let typo_box = spec_from_rules(vec![
        Rule::base(PropValue::FontSize(LengthExpr::Px(20.0))),
        Rule::base(PropValue::Color(ColorExpr::Solid(accent))),
        Rule::base(PropValue::LetterSpacing(LetterSpacingExpr::Length(
            LengthExpr::Em(0.1),
        ))),
        Rule::base(PropValue::BorderTopColor(ColorExpr::CurrentColor {
            alpha: None,
        })),
        Rule::base(PropValue::DivideColor(ColorExpr::CurrentColor {
            alpha: Some(AlphaMod::Fixed(0.5)),
        })),
    ]);
    let computed_typo = typo_box.compute(&root, &env);
    assert_eq!(computed_typo.text.env.font_size_px, 20.0);
    assert_eq!(computed_typo.text.env.color, accent);
    // 0.1em * 20px = 2.0px
    assert!((computed_typo.text.env.letter_spacing_px - 2.0).abs() < 1e-4);
    assert_eq!(computed_typo.surface.border_colors.top, accent);
    assert_eq!(computed_typo.surface.divide_color, accent.with_opacity(0.5));

    // Layout-vs-paint equality: changing only `background-color` keeps `layout_inputs_equal == true`.
    let paint_a = spec_from_rule(Rule::base(PropValue::BackgroundColor(ColorExpr::Solid(
        IssColor::hex(0x111111),
    ))));
    let paint_b = spec_from_rule(Rule::base(PropValue::BackgroundColor(ColorExpr::Solid(
        IssColor::hex(0xeeeeee),
    ))));
    assert!(paint_a
        .compute(&root, &env)
        .layout_inputs_equal(&paint_b.compute(&root, &env)));
    assert!(!paint_a
        .compute(&root, &env)
        .layout_inputs_equal(&plain_box.compute(&root, &env)));
}

#[test]
fn token_alias_resolution_and_cycle_safety() {
    let cyclic = StyleSpec::from(canonicalize_rules(
        &[],
        &[
            TokenRule {
                predicate: Predicate::base(),
                dir: DirMask::Both,
                token: TokenRef::from_owned_name("--a"),
                tier: IntraTier::Normal,
                value: TokenExpr::Alias {
                    chain: Arc::from([TokenRef::from_owned_name("--b")]),
                },
            },
            TokenRule {
                predicate: Predicate::base(),
                dir: DirMask::Both,
                token: TokenRef::from_owned_name("--b"),
                tier: IntraTier::Normal,
                value: TokenExpr::Alias {
                    chain: Arc::from([
                        TokenRef::from_owned_name("--a"),
                        TokenRef::from_owned_name("--fallback"),
                    ]),
                },
            },
            TokenRule {
                predicate: Predicate::base(),
                dir: DirMask::Both,
                token: TokenRef::from_owned_name("--fallback"),
                tier: IntraTier::Normal,
                value: TokenExpr::Number(42.0),
            },
        ],
        SelectorMarkers::empty(),
    ));
    let computed = cyclic.compute(&InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(
        computed.tokens.get_number(TokenId::from_name("--b")),
        Some(42.0)
    );
    assert_eq!(
        computed.tokens.get_number(TokenId::from_name("--fallback")),
        Some(42.0)
    );
}

#[test]
fn ergonomic_length_expr_builders_and_operators() {
    use crate::length::*;

    crate::define_tokens! {
        mod layout_tokens {
            pub SIDE_W: ResolvedLength = "--side-w" => ResolvedLength::Px(216.0);
            pub GAP_BASE: ResolvedLength = "--gap-base" => ResolvedLength::Px(12.0);
        }
    }

    let table = layout_tokens::default_table();
    let parent = InheritedEnv::root(table);
    let env = EvalEnv::default().with_viewport(1000.0, 800.0);

    // `pct(100.0) - token(SIDE_W)` and `px(16.0) + rem(1.5)`
    let spec = StyleSpec::new()
        .w_expr(pct(100.0) - token(layout_tokens::SIDE_W))
        .p_expr(px(16.0) + rem(1.5))
        .gap_expr(token(layout_tokens::GAP_BASE) * 2.0)
        .min_w_expr(clamp_len(px(24.0), vw(3.4), px(56.0)))
        .max_w_expr(min_len(pct(50.0), px(400.0)))
        .h_expr(max_len(px(48.0), rem(4.0)))
        .mt_expr(-px(8.0) / 2.0);

    let computed = spec.compute(&parent, &env);
    assert_eq!(
        computed.layout.width,
        ResolvedSize::Length(ResolvedLength::Linear {
            pct: 100.0,
            px: -216.0
        })
    );
    if let ResolvedSize::Length(ref w) = computed.layout.width {
        assert!((w.resolve_px(1200.0) - 984.0).abs() < 1e-4);
    }
    // 16px + 1.5 * 16px = 40px
    assert_eq!(computed.layout.padding.top, ResolvedLength::Px(40.0));
    // 12px * 2 = 24px
    assert_eq!(computed.layout.gap_x, ResolvedLength::Px(24.0));
    assert_eq!(computed.layout.gap_y, ResolvedLength::Px(24.0));
    // clamp(24, 3.4% of 1000 = 34, 56) = 34px
    assert_eq!(
        computed.layout.min_width,
        ResolvedSize::Length(ResolvedLength::Px(34.0))
    );
    // min(50%, 400px) evaluated at 1000px -> 400px; at 600px -> 300px
    if let ResolvedSize::Length(ref mw) = computed.layout.max_width {
        assert!((mw.resolve_px(1000.0) - 400.0).abs() < 1e-4);
        assert!((mw.resolve_px(600.0) - 300.0).abs() < 1e-4);
    } else {
        panic!("expected ResolvedSize::Length for max_width");
    }
    // max(48px, 64px) = 64px
    assert_eq!(
        computed.layout.height,
        ResolvedSize::Length(ResolvedLength::Px(64.0))
    );
    // -8px / 2 = -4px
    assert_eq!(
        computed.layout.margin.top,
        crate::values::ResolvedOffset::Length(ResolvedLength::Px(-4.0))
    );

    // Non-default root font size (20px): `px(16.0) + rem(1.5)` = 16 + 30 = 46px!
    let mut env_big = env.clone();
    env_big.root_font_size_px = 20.0;
    let c_big = spec.compute(&parent, &env_big);
    assert_eq!(c_big.layout.padding.top, ResolvedLength::Px(46.0));

    // Unbound token fallback with `token_or`:
    let fb_spec = StyleSpec::new().w_expr(pct(100.0) - token_or(layout_tokens::SIDE_W, 64.0));
    let c_fb = fb_spec.compute(&InheritedEnv::default(), &env);
    assert_eq!(
        c_fb.layout.width,
        ResolvedSize::Length(ResolvedLength::Linear {
            pct: 100.0,
            px: -64.0
        })
    );
}

// ============================================================================
// Stage H1 Hardening Law & Regression Proofs (Wave 1 + Wave 2 Counterexamples)
// ============================================================================

fn parse_tw(classes: &str) -> StyleSpec {
    crate::parser::parse_classes(classes)
        .unwrap_or_else(|e| panic!("failed to parse `{classes}`: {e:?}"))
}

#[test]
fn stage_h1_cross_predicate_slot_folding_and_bg_clip_split() {
    let parent = InheritedEnv::default();
    let rest = EvalEnv::default();
    let hover = EvalEnv::default().with_states(NodeStateFlags::HOVER);

    // 1. Transform slots: translate-x-4 + hover:scale-110
    let t_spec = parse_tw("translate-x-4 hover:scale-110");
    let t_rest = t_spec.compute(&parent, &rest);
    assert_eq!(
        t_rest.effects.as_ref().unwrap().transforms.as_slice(),
        &[TransformOp::Translate3d(16.0, 0.0, 0.0)]
    );
    let t_hover = t_spec.compute(&parent, &hover);
    assert_eq!(
        t_hover.effects.as_ref().unwrap().transforms.as_slice(),
        &[
            TransformOp::Translate3d(16.0, 0.0, 0.0),
            TransformOp::Scale3d(1.1, 1.1, 1.0),
        ]
    );

    // 2. Filter slots: blur-sm + hover:brightness-125
    let f_spec = parse_tw("blur-sm hover:brightness-125");
    let f_hover = f_spec.compute(&parent, &hover);
    assert_eq!(
        f_hover.effects.as_ref().unwrap().filters.as_slice(),
        &[FilterOp::Blur(8.0), FilterOp::Brightness(1.25)]
    );

    // 3. BoxShadow slots: shadow-lg + hover:shadow-red-500 preserves shadow-lg geometry tinted red
    let s_spec = parse_tw("shadow-lg hover:shadow-red-500");
    let s_rest = s_spec.compute(&parent, &rest);
    let s_hover = s_spec.compute(&parent, &hover);
    assert_eq!(
        s_rest.surface.box_shadows.as_slice().len(),
        s_hover.surface.box_shadows.as_slice().len()
    );
    assert!(!s_hover.surface.box_shadows.as_slice().is_empty());
    let red_500 = crate::color::parse_color_token("red-500").unwrap();
    for (base_layer, hov_layer) in s_rest
        .surface
        .box_shadows
        .as_slice()
        .iter()
        .zip(s_hover.surface.box_shadows.as_slice().iter())
    {
        assert_eq!(base_layer.offset_y, hov_layer.offset_y);
        assert_eq!(base_layer.blur, hov_layer.blur);
        assert_eq!(hov_layer.color.r, red_500.r);
        assert_eq!(hov_layer.color.g, red_500.g);
        assert_eq!(hov_layer.color.b, red_500.b);
    }

    // 4. Ring slots: ring-2 ring-blue-500 hover:ring-red-500 preserves width_px == 2.0
    let r_spec = parse_tw("ring-2 ring-blue-500 hover:ring-red-500");
    let r_hover = r_spec.compute(&parent, &hover);
    let ring = r_hover.surface.ring.expect("ring resolved on hover");
    assert_eq!(ring.width_px, 2.0);
    assert_eq!(ring.color, red_500);

    // 5. BackgroundImage gradient slots: bg-linear-to-r from-blue-500 to-cyan-500 hover:from-red-500
    let g_spec = parse_tw("bg-linear-to-r from-blue-500 to-cyan-500 hover:from-red-500");
    let g_hover = g_spec.compute(&parent, &hover);
    assert_eq!(g_hover.surface.background_layers.len(), 1);
    let cyan_500 = crate::color::parse_color_token("cyan-500").unwrap();
    let g_layer = g_hover.surface.background_layers.iter().next().unwrap();
    match &g_layer.source {
        crate::values::PaintImage::Gradient(grad) => {
            let stops = grad.stops.as_slice();
            assert_eq!(stops.len(), 2);
            assert_eq!(stops[0].color, red_500);
            assert_eq!(stops[1].color, cyan_500);
        }
        other => panic!("expected linear gradient on hover, got {other:?}"),
    }

    // 6. BackgroundClip split into its own PropId: hover:bg-none never wipes bg-clip-padding
    let clip_spec = parse_tw("bg-red-500 bg-clip-padding hover:bg-none");
    assert!(clip_spec.present_mask().contains(PropId::BackgroundClip));
    let clip_hover = clip_spec.compute(&parent, &hover);
    assert_eq!(clip_hover.surface.background_clip, BgClip::Padding);
    assert!(clip_hover.surface.background_layers.is_empty());
}

#[test]
fn stage_h1_monoid_associativity_important_and_bg_mask_modifiers() {
    let parent = InheritedEnv::default();
    let env = EvalEnv::default();

    // 1. IntraTier::Important + resets_prior associativity counterexample
    let a = parse_tw("blur-sm!");
    let b = parse_tw("filter-none");
    let c = parse_tw("contrast-125!");
    assert_monoid_laws_triple(&a, &b, &c, "important-reset-barrier");
    let computed = a.with(&b).with(&c).compute(&parent, &env);
    assert_eq!(
        computed.effects.as_ref().unwrap().filters.as_slice(),
        &[FilterOp::Contrast(1.25)]
    );

    // 2. Right-biased .with() contract (spec.rs:54-56): caller p-8 overrides component p-4!
    let p_imp = parse_tw("p-4!");
    let p_norm = parse_tw("p-8");
    let merged = p_imp.with(&p_norm);
    assert_eq!(
        merged.compute(&parent, &env).layout.padding.top,
        ResolvedLength::Px(32.0)
    );

    // 3. Orthogonal BgImageDecl source + modifiers associativity
    let bg_a = parse_tw("bg-[url(/a.png)]");
    let bg_b = parse_tw("bg-cover");
    let bg_c = parse_tw("bg-linear-to-r from-red-500 to-blue-500");
    assert_monoid_laws_triple(&bg_a, &bg_b, &bg_c, "bg-orthogonal-modifiers");
    let bg_comp = bg_a.with(&bg_b).with(&bg_c).compute(&parent, &env);
    assert_eq!(bg_comp.surface.background_layers.len(), 1);
    assert_eq!(
        bg_comp.surface.background_layers.iter().next().unwrap().size,
        BgSize::Cover
    );

    // 4. Orthogonal MaskImageDecl source + modifiers associativity
    let mask_a = parse_tw("mask-[url(/m.png)]");
    let mask_b = parse_tw("mask-cover");
    let mask_c = parse_tw("mask-linear-from-black mask-linear-to-transparent");
    assert_monoid_laws_triple(&mask_a, &mask_b, &mask_c, "mask-orthogonal-modifiers");
    let mask_comp = mask_a.with(&mask_b).with(&mask_c).compute(&parent, &env);
    let mask_layers = &mask_comp.effects.as_ref().unwrap().mask;
    assert_eq!(mask_layers.len(), 1);
    assert_eq!(mask_layers.iter().next().unwrap().size, BgSize::Cover);

    // 5. FilterSlots::overlay drop-shadow preset vs arbitrary mutual exclusion
    let ds_arb = parse_tw("drop-shadow-[0_4px_4px_rgba(255,0,0,1)]");
    let ds_lg = parse_tw("drop-shadow-lg");
    let ds_none = parse_tw("drop-shadow-none");
    assert_monoid_laws_triple(&ds_arb, &ds_lg, &ds_none, "drop-shadow-exclusion");

    let cleared_by_none = ds_arb.with(&ds_none).compute(&parent, &env);
    assert!(
        cleared_by_none
            .effects
            .as_ref()
            .is_none_or(|e| e.filters.as_slice().is_empty())
    );

    let replaced_by_lg = ds_arb.with(&ds_lg).compute(&parent, &env);
    let lg_only = ds_lg.compute(&parent, &env);
    assert_eq!(
        replaced_by_lg.effects.as_ref().unwrap().filters.as_slice(),
        lg_only.effects.as_ref().unwrap().filters.as_slice()
    );

    let replaced_by_arb = ds_lg.with(&ds_arb).compute(&parent, &env);
    let arb_only = ds_arb.compute(&parent, &env);
    assert_eq!(
        replaced_by_arb.effects.as_ref().unwrap().filters.as_slice(),
        arb_only.effects.as_ref().unwrap().filters.as_slice()
    );
}

#[test]
fn stage_h1_with_override_slots_rtl_and_conditionals() {
    let parent = InheritedEnv::default();
    let rest = EvalEnv::default();
    let hover = EvalEnv::default().with_states(NodeStateFlags::HOVER);
    let red_500 = crate::color::parse_color_token("red-500").unwrap();

    // 1. Per-slot stripping on BoxShadow: shadow-lg + with_override(shadow-red-500) keeps shadow-lg
    let sh = parse_tw("shadow-lg").with_override(parse_tw("shadow-red-500"));
    let sh_c = sh.compute(&parent, &rest);
    assert!(!sh_c.surface.box_shadows.as_slice().is_empty());
    assert_eq!(sh_c.surface.box_shadows.as_slice()[0].color.r, red_500.r);

    // 2. Per-slot stripping on Filter across predicates: blur-sm hover:brightness-125 + contrast-110
    let flt = parse_tw("blur-sm hover:brightness-125").with_override(parse_tw("contrast-110"));
    let flt_hover = flt.compute(&parent, &hover);
    assert_eq!(
        flt_hover.effects.as_ref().unwrap().filters.as_slice(),
        &[
            FilterOp::Blur(8.0),
            FilterOp::Brightness(1.25),
            FilterOp::Contrast(1.1),
        ]
    );

    // 3. Conditional override on Important: hover:p-4! overridden by hover:p-8
    let cond = parse_tw("hover:p-4!").with_override(parse_tw("hover:p-8"));
    assert_eq!(
        cond.compute(&parent, &hover).layout.padding.top,
        ResolvedLength::Px(32.0)
    );

    // 4. Base Important overridden on hover by hover:p-8
    let base_imp = parse_tw("p-4!").with_override(parse_tw("hover:p-8"));
    assert_eq!(
        base_imp.compute(&parent, &rest).layout.padding.top,
        ResolvedLength::Px(16.0)
    );
    assert_eq!(
        base_imp.compute(&parent, &hover).layout.padding.top,
        ResolvedLength::Px(32.0)
    );

    // 5. RTL_RESOLVED marker preservation through with_override
    let mut rtl_resolved = parse_tw("ps-4");
    rtl_resolved.flip_logical_for_rtl();
    assert!(rtl_resolved.predicate_flags().contains(PredicateFlags::RTL_RESOLVED));
    let after_override = rtl_resolved.with_override(parse_tw("text-red-500"));
    assert!(after_override.predicate_flags().contains(PredicateFlags::RTL_RESOLVED));
    let c_ltr_parent = after_override.compute(&parent, &rest);
    assert_eq!(c_ltr_parent.layout.padding.right, ResolvedLength::Px(16.0));
    assert_eq!(c_ltr_parent.layout.padding.left, ResolvedLength::Px(0.0));
}

#[test]
fn stage_h1_concat_tw_cascade_shorthand_order_and_merge_many() {
    let parent = InheritedEnv::default();
    let env = EvalEnv::default();

    // 1. concat_tw_cascade preserves PropertyOrder: px-4 + p-6 == tw!("px-4 p-6")
    let combined = parse_tw("px-4").concat_tw_cascade(parse_tw("p-6"));
    let single = parse_tw("px-4 p-6");
    assert_eq!(combined, single);
    let pad = combined.compute(&parent, &env).layout.padding;
    assert_eq!(pad.top, ResolvedLength::Px(24.0));
    assert_eq!(pad.right, ResolvedLength::Px(16.0));
    assert_eq!(pad.bottom, ResolvedLength::Px(24.0));
    assert_eq!(pad.left, ResolvedLength::Px(16.0));

    // 2. concat_tw_cascade honors CSS !important precedence
    let imp_casc = parse_tw("p-4!").concat_tw_cascade(parse_tw("p-6"));
    assert_eq!(
        imp_casc.compute(&parent, &env).layout.padding.top,
        ResolvedLength::Px(16.0)
    );

    // 3. StyleSpec::merge_many and merge_many_opt match pairwise fold across Static + Owned
    let s1 = CONST_CARD.as_style_spec();
    let s2 = parse_tw("p-4 blur-sm ps-2");
    let s3 = parse_tw("brightness-125 hover:scale-110");
    let s4 = parse_tw("text-red-500 bg-cover");
    let s5 = parse_tw("bg-linear-to-r from-blue-500 to-cyan-500");

    let pairwise = s1.with(&s2).with(&s3).with(&s4).with(&s5);
    let many = StyleSpec::merge_many(&[s1.clone(), s2.clone(), s3.clone(), s4.clone(), s5.clone()]);
    let many_opt = StyleSpec::merge_many_opt(&[
        None,
        Some(s1),
        Some(s2),
        None,
        Some(s3),
        Some(s4),
        Some(s5),
    ]);
    assert_eq!(many, pairwise);
    assert_eq!(many_opt, pairwise);
}

#[test]
fn stage_h1_encoding_drift_and_viewport_units() {
    use crate::style::IssLength;
    use crate::values::ViewportUnit;

    let parent = InheritedEnv::default();
    let env = EvalEnv::default().with_viewport(1200.0, 800.0);

    // 1. CalcLinear decoding divisors (/100.0 for pct_x100, /8.0 for px_x8)
    let lin = IssLength::calc_linear(50.0, -16.0).expect("valid CalcLinear");
    let w_spec = StyleSpec::new().w_len(lin);
    let w_comp = w_spec.compute(&parent, &env);
    assert_eq!(
        w_comp.layout.width,
        ResolvedSize::Length(ResolvedLength::Linear {
            pct: 50.0,
            px: -16.0,
        })
    );

    // 2. Axis-aware IssLength::Screen (Vw on width, Vh on height)
    let h_screen = StyleSpec::new().h_len(IssLength::Screen).compute(&parent, &env);
    assert_eq!(h_screen.layout.height, ResolvedSize::Length(ResolvedLength::Px(800.0)));
    let w_screen = StyleSpec::new().w_len(IssLength::Screen).compute(&parent, &env);
    assert_eq!(w_screen.layout.width, ResolvedSize::Length(ResolvedLength::Px(1200.0)));
    let sz_screen = StyleSpec::new().size_len(IssLength::Screen).compute(&parent, &env);
    assert_eq!(sz_screen.layout.width, ResolvedSize::Length(ResolvedLength::Px(1200.0)));
    assert_eq!(sz_screen.layout.height, ResolvedSize::Length(ResolvedLength::Px(800.0)));

    // 3. Canonical IssLength::to_size_expr preserves dynamic/small/large viewport units
    assert_eq!(
        IssLength::Svw.to_size_expr(false),
        SizeExpr::Length(LengthExpr::Viewport(ViewportUnit::Svw, 100.0))
    );
    assert_eq!(
        IssLength::Dvh.to_size_expr(true),
        SizeExpr::Length(LengthExpr::Viewport(ViewportUnit::Dvh, 100.0))
    );
    assert_eq!(
        IssLength::Lvw.to_size_expr(false),
        SizeExpr::Length(LengthExpr::Viewport(ViewportUnit::Lvw, 100.0))
    );
}

#[test]
fn stage_h1_panic_guards_and_selector_fixes() {
    use crate::style::{NodeAttr, SelectorEvalContext};

    // 1. Non-panicking nth_expr fallback and fallible try_nth_expr
    let safe = StyleSpec::new().nth_expr("not-valid-an-b", |s| s.p(4));
    assert!(safe.is_empty());
    assert!(StyleSpec::new().try_nth_expr("bad", |s| s.p(4)).is_err());
    assert!(StyleSpec::new().try_nth_expr("2n+1", |s| s.p(4)).is_ok());

    // 2. DISABLED clears ENABLED in matches_predicate_with_pseudo
    let enabled_spec = parse_tw("enabled:opacity-50");
    let parent = InheritedEnv::default();
    let env_both = EvalEnv::default().with_states(NodeStateFlags::ENABLED.union(NodeStateFlags::DISABLED));
    let ctx_both = SelectorEvalContext {
        self_states: NodeStateFlags::ENABLED.union(NodeStateFlags::DISABLED),
        ..Default::default()
    };
    let comp_both = enabled_spec.compute_with_ctx(&parent, &env_both, &ctx_both);
    assert!(
        comp_both.effects.as_ref().is_none_or(|e| (e.opacity - 1.0).abs() < 1e-4),
        "enabled:* must NOT match when DISABLED is set"
    );

    let env_en = EvalEnv::default().with_states(NodeStateFlags::ENABLED);
    let ctx_en = SelectorEvalContext {
        self_states: NodeStateFlags::ENABLED,
        ..Default::default()
    };
    let comp_en = enabled_spec.compute_with_ctx(&parent, &env_en, &ctx_en);
    assert!((comp_en.effects.as_ref().unwrap().opacity - 0.5).abs() < 1e-4);

    // 3. Zero-alloc Attr evaluation
    let attr_spec = parse_tw("data-[state=open]:bg-red-500");
    let red_500 = crate::color::parse_color_token("red-500").unwrap();
    let mut ctx_open = SelectorEvalContext::default();
    ctx_open.self_attrs.push(NodeAttr::data("state", "open"));
    assert_eq!(
        attr_spec.compute_with_ctx(&parent, &EvalEnv::default(), &ctx_open).surface.background_color,
        Some(red_500)
    );
    let mut ctx_closed = SelectorEvalContext::default();
    ctx_closed.self_attrs.push(NodeAttr::data("state", "closed"));
    assert_ne!(
        attr_spec.compute_with_ctx(&parent, &EvalEnv::default(), &ctx_closed).surface.background_color,
        Some(red_500)
    );

    // 4. validate_runtime_selectors rejects unsupported arbitrary DOM selectors and accepts supported forms
    for unsupported in [
        "has-[.active]:p-4",
        "in-[.dark]:p-4",
        "not-[.open]:p-4",
        "group-has-[.err]:p-4",
        "peer-has-[.err]:p-4",
        "[&>div]:p-4",
        "[&_p]:p-4",
    ] {
        let parsed = crate::parser::parse_classes(unsupported).unwrap().to_owned_spec();
        assert!(
            crate::parser::validate_runtime_selectors(&parsed).is_err(),
            "expected validate_runtime_selectors to reject `{unsupported}`"
        );
    }
    for supported in [
        "has-[:checked]:p-4",
        "has-[[data-state=open]]:p-4",
        "[&[data-state=open]]:p-4",
        "[&:hover]:p-4",
        "*:p-4",
        "**:p-4",
        "data-[state=open]:p-4",
        "aria-[expanded=true]:p-4",
    ] {
        let parsed = crate::parser::parse_classes(supported).unwrap().to_owned_spec();
        assert!(
            crate::parser::validate_runtime_selectors(&parsed).is_ok(),
            "expected validate_runtime_selectors to accept `{supported}`"
        );
    }
}

#[test]
fn stage_h1_rodata_size_reduction_and_compact_const_constructors() {
    assert!(!core::mem::needs_drop::<StaticStyleSpec>());
    assert!(!core::mem::needs_drop::<TwStyle>());
    #[cfg(target_pointer_width = "64")]
    {
        let pv_size = core::mem::size_of::<PropValue<StaticStorage>>();
        let rule_size = core::mem::size_of::<Rule<StaticStorage>>();
        assert_eq!(core::mem::size_of::<TwStyle>(), 8);
        assert!(
            pv_size <= 48,
            "PropValue<StaticStorage> grew to {pv_size} bytes",
        );
        assert!(
            rule_size <= 88,
            "Rule<StaticStorage> grew to {rule_size} bytes",
        );
    }

    // StaticStyleSpec::from_rules derives identical present_mask & predicate_flags as OwnedStyleSpec::from_canonical
    const COMPACT: StaticStyleSpec = StaticStyleSpec::from_rules(&[
        Rule::co(
            PropertyOrder::PADDING_ALL.0,
            PropValue::PaddingTop(LengthExpr::Px(16.0)),
        ),
        Rule::p(
            Predicate::state(1, 3, 2, NodeStateFlags::HOVER.0),
            PropValue::Opacity(0.5),
        ),
    ]);
    let owned = COMPACT.to_owned_spec();
    let recanon = crate::style::spec::OwnedStyleSpec::from_canonical(
        owned.rules.to_vec(),
        owned.tokens.to_vec(),
        owned.markers.clone(),
    );
    assert_eq!(COMPACT.present_mask, recanon.present_mask);
    assert_eq!(COMPACT.predicate_flags, recanon.predicate_flags);
}

#[test]
fn stage_h5_with_override_narrows_both_dir_on_logical_override() {
    let pl4 = crate::parser::parse_classes("pl-4").unwrap();
    let ps8 = crate::parser::parse_classes("ps-8").unwrap();
    let overridden = pl4.with_override(ps8.clone());

    let ltr = overridden.compute(&InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(ltr.layout.padding.left, ResolvedLength::Px(32.0));
    assert_eq!(ltr.layout.padding.right, ResolvedLength::Px(0.0));

    let mut rtl_text = TextEnv::TAILWIND_PREFLIGHT;
    rtl_text.direction = IssDirection::Rtl;
    let rtl_parent = InheritedEnv {
        text: Arc::new(rtl_text),
        ..InheritedEnv::default()
    };
    let rtl = overridden.compute(&rtl_parent, &EvalEnv::default());
    assert_eq!(
        rtl.layout.padding.left,
        ResolvedLength::Px(16.0),
        "RTL padding-left from pl-4 must survive logical ps-8 override"
    );
    assert_eq!(rtl.layout.padding.right, ResolvedLength::Px(32.0));

    // Conditional `hover:pl-4` overridden by base `ps-8` also preserves RTL hover padding-left.
    let hover_pl4 = crate::parser::parse_classes("hover:pl-4").unwrap();
    let hover_overridden = hover_pl4.with_override(ps8);
    let hover_env = EvalEnv::default().with_states(NodeStateFlags::HOVER);
    let hover_ltr = hover_overridden.compute(&InheritedEnv::default(), &hover_env);
    assert_eq!(hover_ltr.layout.padding.left, ResolvedLength::Px(32.0));
    let hover_rtl = hover_overridden.compute(&rtl_parent, &hover_env);
    assert_eq!(hover_rtl.layout.padding.left, ResolvedLength::Px(16.0));
    assert_eq!(hover_rtl.layout.padding.right, ResolvedLength::Px(32.0));

    // Token rules with `DirMask::Both` narrowed by `DirMask::Ltr` preserve `DirMask::Rtl`.
    let tok_both = StyleSpec::from(canonicalize_rules(
        &[],
        &[TokenRule {
            predicate: Predicate::base(),
            dir: DirMask::Both,
            token: TokenRef::from_owned_name("--pad"),
            tier: IntraTier::Normal,
            value: TokenExpr::Length(LengthExpr::Px(12.0)),
        }],
        SelectorMarkers::empty(),
    ));
    let tok_ltr = StyleSpec::from(canonicalize_rules(
        &[],
        &[TokenRule {
            predicate: Predicate::base(),
            dir: DirMask::Ltr,
            token: TokenRef::from_owned_name("--pad"),
            tier: IntraTier::Normal,
            value: TokenExpr::Length(LengthExpr::Px(24.0)),
        }],
        SelectorMarkers::empty(),
    ));
    let tok_merged = tok_both.with_override(tok_ltr);
    let tok_id = TokenId::from_name("--pad");
    let tok_ltr_res = tok_merged.compute(&InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(tok_ltr_res.tokens.get_length(tok_id), Some(ResolvedLength::Px(24.0)));
    let tok_rtl_res = tok_merged.compute(&rtl_parent, &EvalEnv::default());
    assert_eq!(tok_rtl_res.tokens.get_length(tok_id), Some(ResolvedLength::Px(12.0)));
}

#[test]
fn stage_h5_monoid_associativity_fvn_touch_action_and_scrollbar_color() {
    use crate::values::{ResolvedScrollbarColors, ScrollbarColorsSpec};
    use crate::{FontVariantNumeric, TouchAction};

    // 1. FontVariantNumeric: tabular-nums / normal-nums / slashed-zero
    let fvn_a = crate::parser::parse_classes("tabular-nums").unwrap();
    let fvn_b = crate::parser::parse_classes("normal-nums").unwrap();
    let fvn_c = crate::parser::parse_classes("slashed-zero").unwrap();
    assert_monoid_laws_triple(&fvn_a, &fvn_b, &fvn_c, "font-variant-numeric");
    let fvn_lhs = fvn_a.with(&fvn_b).with(&fvn_c);
    let fvn_rhs = fvn_a.with(fvn_b.with(&fvn_c));
    assert_eq!(fvn_lhs, fvn_rhs);
    assert_eq!(fvn_lhs.font_variant_numeric(), Some(FontVariantNumeric::SLASHED_ZERO));
    let fvn_comp = fvn_lhs.compute(&InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(fvn_comp.text.env.font_variant_numeric, FontVariantNumeric::SLASHED_ZERO);

    // Full pool check including reset-barrier value and mutex flags.
    let fvn_reset = fvn_b.with(&fvn_c);
    let fvn_lining = crate::parser::parse_classes("lining-nums").unwrap();
    let fvn_oldstyle = crate::parser::parse_classes("oldstyle-nums").unwrap();
    let fvn_pool = [&fvn_a, &fvn_b, &fvn_c, &fvn_reset, &fvn_lining, &fvn_oldstyle];
    for (i, a) in fvn_pool.iter().enumerate() {
        for (j, b) in fvn_pool.iter().enumerate() {
            for (k, c) in fvn_pool.iter().enumerate() {
                assert_monoid_laws_triple(a, b, c, &format!("fvn[{i},{j},{k}]"));
            }
        }
    }

    // 2. TouchAction: touch-pan-x / touch-auto (and none, manipulation) / touch-pan-y
    let ta_a = crate::parser::parse_classes("touch-pan-x").unwrap();
    let ta_auto = crate::parser::parse_classes("touch-auto").unwrap();
    let ta_none = crate::parser::parse_classes("touch-none").unwrap();
    let ta_manip = crate::parser::parse_classes("touch-manipulation").unwrap();
    let ta_c = crate::parser::parse_classes("touch-pan-y").unwrap();
    for (label, mid) in [
        ("touch-auto", &ta_auto),
        ("touch-none", &ta_none),
        ("touch-manipulation", &ta_manip),
    ] {
        assert_monoid_laws_triple(&ta_a, mid, &ta_c, label);
        let lhs = ta_a.with(mid).with(&ta_c);
        let rhs = ta_a.with(mid.with(&ta_c));
        assert_eq!(lhs, rhs);
        assert_eq!(lhs.touch_action(), Some(TouchAction::PAN_Y));
        let comp = lhs.compute(&InheritedEnv::default(), &EvalEnv::default());
        assert_eq!(comp.interaction.touch_action, TouchAction::PAN_Y);
    }
    let ta_reset = ta_auto.with(&ta_c);
    let ta_pool = [&ta_a, &ta_auto, &ta_none, &ta_c, &ta_reset];
    for (i, a) in ta_pool.iter().enumerate() {
        for (j, b) in ta_pool.iter().enumerate() {
            for (k, c) in ta_pool.iter().enumerate() {
                assert_monoid_laws_triple(a, b, c, &format!("touch[{i},{j},{k}]"));
            }
        }
    }

    // 3. ScrollbarColor: Custom(thumb=Red) / Auto / Custom(track=Blue)
    let red = IssColor::hex(0xef4444);
    let blue = IssColor::hex(0x3b82f6);
    let sc_a = spec_from_rule(Rule::base(PropValue::ScrollbarColor(
        crate::storage::RefSpec::new(ScrollbarColorsSpec::Custom {
            thumb: Some(ColorExpr::Solid(red)),
            track: None,
            resets_prior: false,
        }),
    )));
    let sc_b = spec_from_rule(Rule::base(PropValue::ScrollbarColor(
        crate::storage::RefSpec::new(ScrollbarColorsSpec::Auto),
    )));
    let sc_c = spec_from_rule(Rule::base(PropValue::ScrollbarColor(
        crate::storage::RefSpec::new(ScrollbarColorsSpec::Custom {
            thumb: None,
            track: Some(ColorExpr::Solid(blue)),
            resets_prior: false,
        }),
    )));
    let sc_reset = sc_b.with(&sc_c);
    let sc_pool = [&sc_a, &sc_b, &sc_c, &sc_reset];
    for (i, a) in sc_pool.iter().enumerate() {
        for (j, b) in sc_pool.iter().enumerate() {
            for (k, c) in sc_pool.iter().enumerate() {
                assert_monoid_laws_triple(a, b, c, &format!("scrollbar_color[{i},{j},{k}]"));
            }
        }
    }
    let sc_comp = sc_a
        .with(&sc_b)
        .with(&sc_c)
        .compute(&InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(
        sc_comp.interaction.scrollbar_color,
        ResolvedScrollbarColors::Custom {
            thumb: TextEnv::TAILWIND_PREFLIGHT.color,
            track: blue,
        }
    );
}

#[test]
fn stage_h5_compute_token_font_stack_line_height_number_and_chained_aliases() {
    use crate::storage::{CowStr, SmallCow};
    use crate::values::{FontFamilyEntry, ResolvedLineHeight};

    // 1. TokenValue::FontStack resolved by PropValue::FontFamily in StyleSpec::compute()
    let tokens = TokenTable::extend(
        &TokenTable::empty(),
        &[
            (
                TokenId::from_name("--font-display"),
                TokenValue::FontStack(SmallCow::from_vec(vec![
                    FontFamilyEntry::Named(CowStr::from_static("Inter")),
                    FontFamilyEntry::Named(CowStr::from_static("sans-serif")),
                ])),
            ),
            (TokenId::from_name("--lh"), TokenValue::Number(1.6)),
        ],
    );
    let parent = InheritedEnv {
        tokens,
        ..InheritedEnv::default()
    };

    let font_spec = crate::parser::parse_classes("font-(--font-display)").unwrap();
    let font_comp = font_spec.compute(&parent, &EvalEnv::default());
    assert_eq!(
        font_comp
            .text
            .env
            .font_family
            .iter()
            .cloned()
            .collect::<Vec<_>>(),
        vec![
            FontFamilyEntry::Named(CowStr::from_static("Inter")),
            FontFamilyEntry::Sans,
        ]
    );

    // 2. TokenValue::Number resolved by PropValue::LineHeight in StyleSpec::compute()
    let lh_spec = crate::parser::parse_classes("leading-(--lh)").unwrap();
    let lh_comp = lh_spec.compute(&parent, &EvalEnv::default());
    assert_eq!(lh_comp.text.env.line_height, ResolvedLineHeight::Relative(1.6));

    // 3. Chained token aliases: `[--c:#ff0000] [--b:var(--c)] [--a:var(--b)] bg-(--a)`
    let chain_spec =
        crate::parser::parse_classes("[--c:#ff0000] [--b:var(--c)] [--a:var(--b)] bg-(--a)")
            .unwrap();
    let chain_comp = chain_spec.compute(&InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(
        chain_comp.surface.background_color,
        Some(IssColor::hex(0xff0000))
    );

    // Reverse declaration order also resolves via fixed-point iteration.
    let rev_spec =
        crate::parser::parse_classes("[--a:var(--b)] [--b:var(--c)] [--c:#00ff00] bg-(--a)")
            .unwrap();
    let rev_comp = rev_spec.compute(&InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(
        rev_comp.surface.background_color,
        Some(IssColor::hex(0x00ff00))
    );

    // Cycle guard terminates cleanly without hanging and leaves cyclic token unresolved.
    let cycle_spec =
        crate::parser::parse_classes("[--x:var(--y)] [--y:var(--x)] bg-(--x)").unwrap();
    let cycle_comp = cycle_spec.compute(&InheritedEnv::default(), &EvalEnv::default());
    assert_eq!(cycle_comp.surface.background_color, None);
}

#[test]
fn stage_h6_p1_1_box_shadow_none_explicit_slots_associativity() {
    let a = crate::parser::parse_classes("shadow-none").unwrap();
    let b = crate::parser::parse_classes("shadow-[0_1px_2px_#000]").unwrap();
    let c = crate::parser::parse_classes("shadow-red-500").unwrap();
    assert_monoid_laws_triple(&a, &b, &c, "box-shadow-none-explicit-slots");

    let left = a.with(&b).with(&c);
    let right = a.with(b.with(&c));
    assert_eq!(left, right);
    assert_eq!(left.shadow(), right.shadow());
    assert_eq!(left.shadow(), None);

    // Exhaustive pool covering None, Explicit, Slots(resets_prior=false), and Slots(resets_prior=true).
    let d = b.with(&c);
    let e = a.with(&c);
    let f = crate::parser::parse_classes("shadow-md").unwrap();
    let pool = [&a, &b, &c, &d, &e, &f];
    for (i, x) in pool.iter().enumerate() {
        for (j, y) in pool.iter().enumerate() {
            for (k, z) in pool.iter().enumerate() {
                assert_monoid_laws_triple(x, y, z, &format!("box-shadow-pool[{i},{j},{k}]"));
            }
        }
    }
}

#[test]
fn stage_h6_p1_2_transform_per_channel_reset_barriers_in_with_override() {
    use crate::values::TransformOp;

    let hover = EvalEnv::default().with_states(NodeStateFlags::HOVER);
    let base_env = EvalEnv::default();
    let root = InheritedEnv::default();

    // 1. `hover:rotate-45` overridden by base `rotate-none` must strip the hover rotation.
    let rot_over = crate::parser::parse_classes("hover:rotate-45")
        .unwrap()
        .with_override(crate::parser::parse_classes("rotate-none").unwrap());
    let rot_hover = rot_over.compute(&root, &hover);
    assert!(
        rot_hover.effects.as_ref().is_none_or(|e| e.transforms.is_empty()),
        "rotate-none override must strip hover:rotate-45, got {:?}",
        rot_hover.effects.as_ref().map(|e| e.transforms.as_slice())
    );

    // Same for translate-none and scale-none.
    let tr_over = crate::parser::parse_classes("hover:translate-x-4")
        .unwrap()
        .with_override(crate::parser::parse_classes("translate-none").unwrap());
    let tr_hover = tr_over.compute(&root, &hover);
    assert!(tr_hover.effects.as_ref().is_none_or(|e| e.transforms.is_empty()));

    let sc_over = crate::parser::parse_classes("hover:scale-110")
        .unwrap()
        .with_override(crate::parser::parse_classes("scale-none").unwrap());
    let sc_hover = sc_over.compute(&root, &hover);
    assert!(sc_hover.effects.as_ref().is_none_or(|e| e.transforms.is_empty()));

    // 2. `hover:rotate-none` overridden by unrelated `scale-110` must preserve `hover:rotate-none`.
    let kept = crate::parser::parse_classes("rotate-45 hover:rotate-none")
        .unwrap()
        .with_override(crate::parser::parse_classes("scale-110").unwrap());
    let kept_base = kept.compute(&root, &base_env);
    let kept_hover = kept.compute(&root, &hover);
    let base_ops = kept_base
        .effects
        .as_ref()
        .expect("base transform should have rotate-45 + scale-110")
        .transforms
        .as_slice();
    assert!(
        base_ops
            .iter()
            .any(|op| matches!(op, TransformOp::Rotate3d(_, _, z, deg) if (*z - 1.0).abs() < 1e-3 && (*deg - 45.0).abs() < 1e-3)),
        "expected rotate-45 in base ops, got {base_ops:?}"
    );
    assert!(
        base_ops
            .iter()
            .any(|op| matches!(op, TransformOp::Scale3d(sx, sy, _) if (*sx - 1.1).abs() < 1e-3 && (*sy - 1.1).abs() < 1e-3)),
        "expected scale-110 in base ops, got {base_ops:?}"
    );
    let hover_ops = kept_hover
        .effects
        .as_ref()
        .expect("hover transform should keep scale-110")
        .transforms
        .as_slice();
    assert!(
        !hover_ops
            .iter()
            .any(|op| matches!(op, TransformOp::Rotate3d(_, _, _, deg) if deg.abs() > 1e-3)),
        "hover:rotate-none must survive scale-110 override, got {hover_ops:?}"
    );
    assert!(
        hover_ops
            .iter()
            .any(|op| matches!(op, TransformOp::Scale3d(sx, sy, _) if (*sx - 1.1).abs() < 1e-3 && (*sy - 1.1).abs() < 1e-3)),
        "scale-110 must remain active on hover, got {hover_ops:?}"
    );

    // Direct standalone `hover:rotate-none` + `scale-110` also retains the hover rule in the spec.
    let standalone = crate::parser::parse_classes("hover:rotate-none")
        .unwrap()
        .with_override(crate::parser::parse_classes("scale-110").unwrap());
    let with_base_rot = crate::parser::parse_classes("rotate-45").unwrap().with(&standalone);
    let with_base_hover = with_base_rot.compute(&root, &hover);
    let ops = with_base_hover
        .effects
        .as_ref()
        .expect("scale-110 remains active")
        .transforms
        .as_slice();
    assert!(
        !ops.iter()
            .any(|op| matches!(op, TransformOp::Rotate3d(_, _, _, deg) if deg.abs() > 1e-3)),
        "standalone hover:rotate-none must survive scale-110 override, got {ops:?}"
    );
    assert!(
        ops.iter()
            .any(|op| matches!(op, TransformOp::Scale3d(sx, sy, _) if (*sx - 1.1).abs() < 1e-3 && (*sy - 1.1).abs() < 1e-3)),
        "scale-110 must remain active, got {ops:?}"
    );
}

#[test]
fn stage_h6_p2_2_strip_prop_value_slots_fvn_and_touch_action() {
    use crate::{FontVariantNumeric, TouchAction};

    let root = InheritedEnv::default();
    let base_env = EvalEnv::default();
    let hover_env = EvalEnv::default().with_states(NodeStateFlags::HOVER);

    // 1. FontVariantNumeric: orthogonal flags preserved, mutually exclusive flags stripped.
    let fvn = crate::parser::parse_classes("tabular-nums")
        .unwrap()
        .with_override(crate::parser::parse_classes("slashed-zero").unwrap());
    let fvn_comp = fvn.compute(&root, &base_env);
    assert!(fvn_comp
        .text
        .env
        .font_variant_numeric
        .contains(FontVariantNumeric::TABULAR_NUMS));
    assert!(fvn_comp
        .text
        .env
        .font_variant_numeric
        .contains(FontVariantNumeric::SLASHED_ZERO));

    let fvn_mutex = crate::parser::parse_classes("hover:tabular-nums")
        .unwrap()
        .with_override(crate::parser::parse_classes("proportional-nums").unwrap());
    let fvn_mutex_comp = fvn_mutex.compute(&root, &hover_env);
    assert_eq!(
        fvn_mutex_comp.text.env.font_variant_numeric,
        FontVariantNumeric::PROPORTIONAL_NUMS
    );

    let fvn_reset = crate::parser::parse_classes("hover:tabular-nums")
        .unwrap()
        .with_override(crate::parser::parse_classes("normal-nums").unwrap());
    assert_eq!(
        fvn_reset.compute(&root, &hover_env).text.env.font_variant_numeric,
        FontVariantNumeric::NORMAL
    );

    // 2. TouchAction: orthogonal axes preserved across base and hover, same-axis/exclusive stripped.
    let ta = crate::parser::parse_classes("touch-pan-x hover:touch-pinch-zoom")
        .unwrap()
        .with_override(crate::parser::parse_classes("touch-pan-y").unwrap());
    let ta_base = ta.compute(&root, &base_env).interaction.touch_action;
    assert_eq!(ta_base.0, TouchAction::PAN_X.0 | TouchAction::PAN_Y.0);
    let ta_hover = ta.compute(&root, &hover_env).interaction.touch_action;
    assert_eq!(
        ta_hover.0,
        TouchAction::PAN_X.0 | TouchAction::PAN_Y.0 | TouchAction::PINCH_ZOOM.0
    );

    let ta_collide = crate::parser::parse_classes("touch-pan-x hover:touch-pan-left")
        .unwrap()
        .with_override(crate::parser::parse_classes("touch-pan-right").unwrap());
    assert_eq!(
        ta_collide.compute(&root, &hover_env).interaction.touch_action,
        TouchAction::PAN_RIGHT
    );

    let ta_reset = crate::parser::parse_classes("touch-pan-x hover:touch-pinch-zoom")
        .unwrap()
        .with_override(crate::parser::parse_classes("touch-none").unwrap());
    assert_eq!(
        ta_reset.compute(&root, &hover_env).interaction.touch_action,
        TouchAction::NONE
    );
}

#[test]
fn stage_h6_p2_3_with_override_demotes_lower_specificity_important_on_tokens() {
    let root = InheritedEnv::default();
    let base_env = EvalEnv::default();
    let hover_env = EvalEnv::default().with_states(NodeStateFlags::HOVER);

    let spec = crate::parser::parse_classes("[--brand:#ff0000]!")
        .unwrap()
        .with_override(crate::parser::parse_classes("hover:[--brand:#0000ff]").unwrap());

    let brand_id = TokenId::from_name("--brand");
    let base_comp = spec.compute(&root, &base_env);
    assert_eq!(
        base_comp.tokens.get_color(brand_id),
        Some(IssColor::hex(0xff0000))
    );
    let hover_comp = spec.compute(&root, &hover_env);
    assert_eq!(
        hover_comp.tokens.get_color(brand_id),
        Some(IssColor::hex(0x0000ff)),
        "hover:[--brand:#0000ff] override must beat demoted base [--brand:#ff0000]!"
    );
}
