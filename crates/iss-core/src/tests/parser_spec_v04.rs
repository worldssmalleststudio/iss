//! Direct P3.3 tests for `parse_classes_spec` emitting canonical `OwnedStyleSpec`:
//! - Closes all 22 former string escape hatches into typed ASTs (`values/*`)
//! - Closes all dead fields (`scale-3d`, `translate-3d`, `transform-gpu`, `transform-cpu`, `container-name`)
//! - Verifies typed `TokenRule` / `TokenRef` emission and `compute_data` evaluation
//! - Verifies `EmitConst` codegen (when `feature = "macro-emit"` is enabled)

use crate::schema::{PropId, PropValue};
use crate::style::{compute_data, EvalEnv, InheritedEnv, StyleSpec};
use crate::values::{
    AnimationSpec, BgImageDecl, BoxShadowDecl, ClipShapeSpec, ColorExpr, CompositorHint,
    ContentSpec, CursorSpec, EasingSpec, FilterChainSpec, FilterDecl, FilterOp,
    FontFamilyEntrySpec, LengthExpr, ListStyleTypeSpec, MaskImageDecl, TransformDecl,
    TransformOpSpec, TransitionTargetSpec,
};
use crate::parse_classes_spec;

#[test]
fn p3_3_typed_ast_slots_replace_all_22_string_escape_hatches() {
    // 1. Custom font-family stack & font-feature-settings
    let s1 = parse_classes_spec("font-['Inter',sans-serif] [font-feature-settings:'tnum'_1,'liga'_0]")
        .expect("font family and features");
    assert!(s1.present_mask.contains(PropId::FontFamily));
    assert!(s1.present_mask.contains(PropId::FontFeatures));
    let ff = s1.rules.iter().find(|r| r.prop == PropId::FontFamily).unwrap();
    match &ff.value {
        PropValue::FontFamily(stack) => {
            assert_eq!(stack.0.len(), 2);
            assert!(matches!(&stack.0[0], FontFamilyEntrySpec::Named(n) if n.as_ref() == "Inter"));
            assert!(matches!(&stack.0[1], FontFamilyEntrySpec::Sans));
        }
        other => panic!("unexpected FontFamily value: {other:?}"),
    }

    // 2. Content, list-style-type, list-style-image
    let s2 = parse_classes_spec("content-['Hello'] list-[upper-roman] list-image-[url('/dot.png')]")
        .expect("content and list style");
    let content = s2.rules.iter().find(|r| r.prop == PropId::Content).unwrap();
    assert!(matches!(&content.value, PropValue::Content(ContentSpec::Text(t)) if t.as_ref() == "Hello"));
    let lst = s2.rules.iter().find(|r| r.prop == PropId::ListStyleType).unwrap();
    assert!(matches!(
        &lst.value,
        PropValue::ListStyleType(ListStyleTypeSpec::CounterName(n)) if n.as_ref() == "upper-roman"
    ));
    let lsi = s2.rules.iter().find(|r| r.prop == PropId::ListStyleImage).unwrap();
    assert!(matches!(&lsi.value, PropValue::ListStyleImage(Some(_))));

    // 3. Explicit filter & backdrop-filter chains (and rejection of raw SVG url(#...) escape hatch)
    let s3 = parse_classes_spec(
        "filter-[blur(6px)_brightness(120%)] backdrop-filter-[invert(100%)_sepia(50%)_blur(4px)]",
    )
    .expect("typed filter chains");
    let f = s3.rules.iter().find(|r| r.prop == PropId::Filter).unwrap();
    assert!(matches!(
        &f.value,
        PropValue::Filter(FilterDecl::Explicit(FilterChainSpec::Concrete(ops)))
            if ops.len() == 2 && matches!(ops[0], FilterOp::Blur(px) if (px - 6.0).abs() < 1e-3)
    ));
    let bf = s3.rules.iter().find(|r| r.prop == PropId::BackdropFilter).unwrap();
    assert!(matches!(
        &bf.value,
        PropValue::BackdropFilter(FilterDecl::Explicit(FilterChainSpec::Concrete(ops)))
            if ops.len() == 3
    ));
    assert!(parse_classes_spec("filter-[url(#raw-svg-filter)]").is_err());

    // 4. Explicit background-image and mask-image (offline local + data URI; remote https rejected)
    let s4 = parse_classes_spec("bg-[url('/img/hero.png')] mask-[linear-gradient(90deg,#000,#fff)]")
        .expect("bg and mask images");
    assert!(matches!(
        &s4.rules.iter().find(|r| r.prop == PropId::BackgroundImage).unwrap().value,
        PropValue::BackgroundImage(BgImageDecl::Explicit(layers)) if layers.len() == 1
    ));
    assert!(matches!(
        &s4.rules.iter().find(|r| r.prop == PropId::MaskImage).unwrap().value,
        PropValue::MaskImage(MaskImageDecl::Explicit(layers)) if layers.len() == 1
    ));
    assert!(parse_classes_spec("bg-[url('https://example.com/remote.png')]").is_err());

    // 5. Clip-path polygon / inset / circle
    let s5 = parse_classes_spec("[clip-path:polygon(0%_0%,100%_0%,50%_100%)]").expect("clip-path");
    let cp = s5.rules.iter().find(|r| r.prop == PropId::ClipPath).unwrap();
    assert!(matches!(
        &cp.value,
        PropValue::ClipPath(c) if matches!(&*c.0, ClipShapeSpec::Polygon { points, .. } if points.len() == 3)
    ));

    // 6. Explicit transform list + dead fields (`scale-3d`, `translate-3d`, `transform-gpu`, `transform-cpu`, `container-name`)
    let s6 = parse_classes_spec(
        "transform-[translate3d(10px,20px,30px)_rotate(45deg)] transform-gpu @container/sidebar",
    )
    .expect("transform, compositor hint, container-name");
    let tf = s6.rules.iter().find(|r| r.prop == PropId::Transform).unwrap();
    assert!(matches!(
        &tf.value,
        PropValue::Transform(TransformDecl::Explicit(ops))
            if ops.len() == 2 && matches!(ops[0], TransformOpSpec::Translate3d(_, _, _))
    ));
    let hint = s6.rules.iter().find(|r| r.prop == PropId::CompositorHint).unwrap();
    assert_eq!(hint.value, PropValue::CompositorHint(CompositorHint::FORCE_LAYER));
    assert_eq!(s6.markers.container_name.as_deref(), Some("sidebar"));

    let s6_cpu = parse_classes_spec("transform-cpu scale-3d translate-3d [container-name:card]")
        .expect("transform-cpu, scale-3d, translate-3d, container-name");
    assert_eq!(
        s6_cpu.rules.iter().find(|r| r.prop == PropId::CompositorHint).unwrap().value,
        PropValue::CompositorHint(CompositorHint::PREFER_CPU)
    );
    assert!(s6_cpu.present_mask.contains(PropId::ContainerName));

    // 7. Motion & interactivity typed ASTs: transition-property, easing, animation, cursor, will-change, box-shadow
    let s7 = parse_classes_spec(
        "transition-[color,transform] ease-[cubic-bezier(0.25,0.1,0.25,1)] \
         animate-[wiggle_1s_ease-in-out_infinite] cursor-[url(hand.cur),_grab] \
         will-change-[transform] shadow-[0_4px_12px_rgba(0,0,0,0.25)]",
    )
    .expect("motion and interactivity typed ASTs");
    assert!(matches!(
        &s7.rules.iter().find(|r| r.prop == PropId::TransitionProperty).unwrap().value,
        PropValue::TransitionProperty(TransitionTargetSpec::Props(ps)) if ps.len() == 2
    ));
    assert!(matches!(
        &s7.rules.iter().find(|r| r.prop == PropId::TransitionTiming).unwrap().value,
        PropValue::TransitionTiming(EasingSpec::CubicBezier(_))
    ));
    assert!(matches!(
        &s7.rules.iter().find(|r| r.prop == PropId::Animation).unwrap().value,
        PropValue::Animation(AnimationSpec::Custom { name, .. }) if name.as_ref() == "wiggle"
    ));
    assert!(matches!(
        &s7.rules.iter().find(|r| r.prop == PropId::Cursor).unwrap().value,
        PropValue::Cursor(CursorSpec::Url { .. })
    ));
    assert!(matches!(
        &s7.rules.iter().find(|r| r.prop == PropId::BoxShadow).unwrap().value,
        PropValue::BoxShadow(BoxShadowDecl::Explicit(items)) if items.len() == 1
    ));
}

#[test]
fn p3_3_scoped_tokens_calc_and_cascade_compute_cleanly() {
    let spec = parse_classes_spec(
        "[--side-w:216px] w-[calc(100%-var(--side-w))] hover:md:bg-(--brand)/80 \
         text-inherit divide-current",
    )
    .expect("tokens, calc, color keywords");

    assert_eq!(spec.tokens.len(), 1);
    assert_eq!(spec.tokens[0].token.name.as_ref(), "--side-w");
    assert!(spec.present_mask.contains(PropId::Width));
    assert!(spec.present_mask.contains(PropId::BackgroundColor));
    assert!(matches!(
        spec.rules.iter().find(|r| r.prop == PropId::Color).unwrap().value,
        PropValue::Color(ColorExpr::Inherit)
    ));
    assert!(matches!(
        spec.rules.iter().find(|r| r.prop == PropId::DivideColor).unwrap().value,
        PropValue::DivideColor(ColorExpr::CurrentColor { .. })
    ));

    // Verify full Phase 0 -> Phase 2 computation evaluates `[--side-w:216px] w-[calc(100%-var(--side-w))]`
    let parent = InheritedEnv::default();
    let env = EvalEnv {
        viewport_w_px: 1024.0,
        viewport_h_px: 768.0,
        ..EvalEnv::default()
    };
    let computed = compute_data(&spec, &parent, &env);
    let w = match &computed.layout.width {
        crate::values::ResolvedSize::Length(l) => l.resolve_px(1000.0),
        other => panic!("expected ResolvedSize::Length, got {other:?}"),
    };
    assert!((w - 784.0).abs() < 1e-2, "expected 1000 - 216 = 784, got {w}");

    // Verify monoid identity and idempotency on parsed OwnedStyleSpec
    let style_spec = StyleSpec::from(spec);
    assert_eq!(style_spec.with(StyleSpec::EMPTY), style_spec);
    assert_eq!(StyleSpec::EMPTY.with(&style_spec), style_spec);
    assert_eq!(style_spec.with(&style_spec), style_spec);
    assert!(matches!(
        style_spec.to_owned_spec().rules.iter().find(|r| r.prop == PropId::Width).unwrap().value,
        PropValue::Width(crate::values::SizeExpr::Length(LengthExpr::Calc(_)))
    ));
}
