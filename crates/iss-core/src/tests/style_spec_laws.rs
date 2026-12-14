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
    GradientStopSpec, LengthExpr, LetterSpacingExpr, LinearDirection, MaskGradientSlots,
    MaskImageDecl, MaskLayerSpec, PaintImageSpec, ResolvedLength, ResolvedSize, SizeExpr,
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
            value: PropValue::ClipPath(ClipPathSpec(&CONST_CLIP_POLY)),
        },
        Rule {
            predicate: Predicate::BASE,
            dir: DirMask::Both,
            prop: PropId::Width,
            tier: IntraTier::Normal,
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
            value: PropValue::PaddingLeft(LengthExpr::Px(8.0)),
        },
        Rule {
            predicate: Predicate::base(),
            dir: DirMask::Rtl,
            prop: PropId::PaddingRight,
            tier: IntraTier::Normal,
            value: PropValue::PaddingRight(LengthExpr::Px(8.0)),
        },
    ]);
    let c = spec_from_rules(vec![
        Rule {
            predicate: Predicate::base(),
            dir: DirMask::Ltr,
            prop: PropId::PaddingLeft,
            tier: IntraTier::Normal,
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
        BgImageDecl::Explicit(Arc::from([BgLayerSpec {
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
    let bg_slot_1 = spec_from_rule(Rule::base(PropValue::BackgroundImage(BgImageDecl::Slots {
        slots: Arc::new(g1),
        resets_prior: false,
    })));

    let mut g2 = BgGradientSlots::empty();
    g2.via = ViaSlot::Cleared; // via-none!
    g2.to = Some(GradientStopSpec {
        color: ColorExpr::Solid(IssColor::hex(0x3b82f6)),
        position: None,
        position_end: None,
        hint: None,
    });
    let bg_slot_2 = spec_from_rule(Rule::base(PropValue::BackgroundImage(BgImageDecl::Slots {
        slots: Arc::new(g2),
        resets_prior: false,
    })));

    let bg_none = spec_from_rule(Rule::base(PropValue::BackgroundImage(BgImageDecl::None)));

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
    let mask_explicit = spec_from_rule(Rule::base(PropValue::MaskImage(MaskImageDecl::Explicit(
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
    let mut ms = MaskGradientSlots::empty();
    ms.mode = Some(MaskMode::Luminance);
    let mask_slots = spec_from_rule(Rule::base(PropValue::MaskImage(MaskImageDecl::Slots {
        slots: Arc::new(ms),
        resets_prior: false,
    })));
    let mask_none = spec_from_rule(Rule::base(PropValue::MaskImage(MaskImageDecl::None)));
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
            value: PropValue::PaddingTop(LengthExpr::Px(32.0)),
        },
        Rule {
            predicate: md.clone(),
            dir: DirMask::Both,
            prop: PropId::PaddingRight,
            tier: IntraTier::Normal,
            value: PropValue::PaddingRight(LengthExpr::Px(32.0)),
        },
        Rule {
            predicate: md.clone(),
            dir: DirMask::Both,
            prop: PropId::PaddingBottom,
            tier: IntraTier::Normal,
            value: PropValue::PaddingBottom(LengthExpr::Px(32.0)),
        },
        Rule {
            predicate: md,
            dir: DirMask::Both,
            prop: PropId::PaddingLeft,
            tier: IntraTier::Normal,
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
            value: PropValue::BackgroundColor(ColorExpr::Solid(blue)),
        },
        Rule {
            predicate: hover,
            dir: DirMask::Both,
            prop: PropId::BackgroundColor,
            tier: IntraTier::Normal,
            value: PropValue::BackgroundColor(ColorExpr::Solid(red)),
        },
        Rule {
            predicate: hover_md,
            dir: DirMask::Both,
            prop: PropId::BackgroundColor,
            tier: IntraTier::Normal,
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
